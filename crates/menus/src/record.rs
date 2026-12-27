//! What the factory did in the last minutes, looked at every few seconds while the game runs:
//! the force it took and was given, and how often each machine was at work. Only what is in
//! sight is counted, and nothing of it is saved.

use crate::kit::{list, num, text_of};
use crate::Door;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Seconds between two looks.
pub const PACE: f64 = 5.0;
/// A look is taken in so many parts, one a picture. In one piece it was felt in a large factory.
pub const PARTS: u32 = 16;
/// How many looks are kept: ten minutes.
pub const KEPT: usize = 120;

#[derive(Default)]
pub struct Record {
    pub at: f64,
    /// Force taken and given at each look, in kW, the newest last.
    pub force: VecDeque<(f32, f32)>,
    /// Of each machine that is switched on: whether it was at work, the newest last.
    machines: BTreeMap<u64, VecDeque<bool>>,
    /// What was earned at the last look; none before the first, so that an old game is quiet.
    earned: Option<BTreeSet<String>>,
    /// The look under way: the next part, and what the parts before it gave.
    part: u32,
    gathered: Option<Value>,
}

impl Record {
    /// Asks for one part of a look when one is due. True when it was the last one, and the look is taken in.
    pub fn look(&mut self, door: &dyn Door, now: f64) -> bool {
        if self.gathered.is_none() {
            if now - self.at < PACE {
                return false;
            }
            (self.at, self.part) = (now, 0);
        }
        let question = json!({"ask": "factory", "for": "record", "part": self.part, "parts": PARTS});
        let answer = door.ask(&question);
        // Only a door that says which part it answered gave no more than that part.
        let whole = answer["part"].is_null();
        match &mut self.gathered {
            None => self.gathered = Some(answer),
            Some(sum) => add(sum, &answer),
        }
        self.part += 1;
        if !whole && self.part < PARTS {
            return false;
        }
        let gathered = self.gathered.take().unwrap_or_default();
        self.take(&gathered);
        true
    }

    /// Takes in one look: the answer to `{"ask":"factory"}`.
    pub fn take(&mut self, factory: &Value) {
        if factory["each"].is_null() {
            return;
        }
        self.force.push_back((num(&factory["force_used_kw"]) as f32, num(&factory["force_given_kw"]) as f32));
        if self.force.len() > KEPT {
            self.force.pop_front();
        }
        let mut now = BTreeMap::new();
        for one in list(&factory["each"]) {
            let entity = num(&one[0]) as u64;
            let mut seen = self.machines.remove(&entity).unwrap_or_default();
            seen.push_back(one[1] == true);
            if seen.len() > KEPT {
                seen.pop_front();
            }
            now.insert(entity, seen);
        }
        // What is gone or switched off starts anew when it is back.
        self.machines = now;
    }

    /// Takes in the awards, as `{"ask":"notebook"}` gives them. Says which one is new.
    pub fn earn(&mut self, awards: &Value) -> Option<String> {
        if awards.is_null() {
            return None;
        }
        let done: BTreeSet<String> =
            list(awards).iter().filter(|a| a["have"] == a["need"]).map(|a| text_of(&a["id"]).to_owned()).collect();
        let new = self.earned.as_ref().and_then(|old| done.difference(old).next().cloned());
        self.earned = Some(done);
        new
    }

    /// The share of the looks at which these machines were at work, of 100.
    pub fn uptime(&self, entities: impl IntoIterator<Item = u64>) -> Option<u32> {
        let (mut working, mut all) = (0, 0);
        for seen in entities.into_iter().filter_map(|e| self.machines.get(&e)) {
            working += seen.iter().filter(|w| **w).count();
            all += seen.len();
        }
        (all > 0).then(|| (working * 100 / all) as u32)
    }
}

/// Puts one part of a look to the parts before it.
fn add(sum: &mut Value, part: &Value) {
    if let (Some(all), Some(more)) = (sum["each"].as_array_mut(), part["each"].as_array()) {
        all.extend(more.iter().cloned());
    }
    for force in ["force_used_kw", "force_given_kw"] {
        sum[force] = json!(num(&sum[force]) + num(&part[force]));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct InParts;

    impl Door for InParts {
        fn ask(&self, question: &Value) -> Value {
            let part = question["part"].as_u64().unwrap();
            json!({"part": part, "each": [[part, true]], "force_used_kw": 1.0, "force_given_kw": 2.0})
        }

        fn send(&mut self, _: &Value) -> Value {
            Value::Null
        }
    }

    #[test]
    fn a_look_taken_in_parts_counts_like_one() {
        let mut record = Record::default();
        let pictures: Vec<bool> = (0..PARTS).map(|_| record.look(&InParts, PACE)).collect();
        assert_eq!(pictures.iter().filter(|done| **done).count(), 1);
        assert_eq!(pictures.last(), Some(&true));
        assert_eq!(record.force.back(), Some(&(PARTS as f32, 2.0 * PARTS as f32)));
        assert_eq!(record.uptime((0..u64::from(PARTS)).collect::<Vec<_>>()), Some(100));
        assert!(!record.look(&InParts, PACE + 0.1), "the next one is due later");
    }

    #[test]
    fn an_award_is_told_once_and_not_for_an_old_game() {
        let mut record = Record::default();
        let one = |have| json!([{"id": "a", "have": 1, "need": 1}, {"id": "b", "have": have, "need": 2}]);
        assert_eq!(record.earn(&one(1)), None, "what was there before is no news");
        assert_eq!(record.earn(&one(2)).as_deref(), Some("b"));
        assert_eq!(record.earn(&one(2)), None);
    }

    #[test]
    fn up_time_is_the_share_of_looks_at_work() {
        let mut record = Record::default();
        for working in [true, true, false, true] {
            record.take(&json!({"each": [[7, working], [8, false]], "force_used_kw": 3.0, "force_given_kw": 5.0}));
        }
        assert_eq!((record.uptime([7]), record.uptime([8]), record.uptime([7, 8])), (Some(75), Some(0), Some(37)));
        assert_eq!((record.uptime([9]), record.force.len()), (None, 4));
    }
}
