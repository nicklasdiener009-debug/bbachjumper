//! The web of skills: for every skill how it stands with the player, what it gives at each of its grades, and the way
//! to it. The rules are those of `ff-world`, `skills.rs`; the server has the last word.

use crate::catalogue::{Skill, BRANCHES};
use crate::Screens;
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// What skills give that waits for the skill key.
const ON_KEY: [&str; 6] = ["cry", "hurl", "raise_wall", "hold_walls", "scan", "reset_traps"];
/// How often a skill gets better while it is worn, `GRADES` in `ff-content`.
const GRADES: usize = 3;

impl Screens {
    fn skill_ring(&self, id: &str) -> u8 {
        self.all.skills.get(id).map_or(0, |s| s.ring)
    }

    /// The skills that are still missing before this one can be learned, the innermost first: where there is a choice,
    /// those that take the fewest.
    fn way_to(&self, skill: &Skill) -> Vec<&str> {
        let mut way: BTreeSet<(u8, &str)> = BTreeSet::new();
        for group in &skill.before {
            if group.iter().any(|o| self.game.skills.contains(o)) {
                continue;
            }
            let ways = group.iter().filter_map(|o| self.all.skills.get(o)).map(|o| {
                let mut way = self.way_to(o);
                way.push(&o.knack.id);
                way
            });
            let new = |w: &Vec<&str>| w.iter().filter(|id| !way.iter().any(|(_, had)| had == *id)).count();
            if let Some(best) = ways.min_by_key(new) {
                way.extend(best.into_iter().map(|id| (self.skill_ring(id), id)));
            }
        }
        way.into_iter().map(|(_, id)| id).collect()
    }

    /// The skills that go when this one is given back, the outermost first and this one last.
    fn hangs_on(&self, id: &str) -> Vec<&str> {
        let mut kept: Vec<&Skill> = self.game.skills.iter().filter_map(|s| self.all.skills.get(s)).collect();
        let mut gone: Vec<&str> = vec![];
        let lost = |kept: &[&Skill], s: &Skill| {
            let there = |o: &String| kept.iter().any(|k| k.knack.id == *o);
            s.knack.id == id || !s.before.iter().all(|group| group.iter().any(there))
        };
        while let Some(at) = kept.iter().position(|s| lost(&kept, s)) {
            gone.push(&kept.remove(at).knack.id);
        }
        gone.sort_by_key(|id| (std::cmp::Reverse(self.skill_ring(id)), *id));
        gone
    }

    /// What a skill gives, each with its number at every grade.
    fn grows(&self, s: &Skill) -> Vec<Value> {
        let knack = s.knack.changes().into_iter().map(|(of, n)| {
            let more = s.grows.get(&format!("{of}_pct")).copied().unwrap_or(0.0);
            let n: Vec<f64> = (0..=GRADES).map(|g| n + more * g as f64).collect();
            json!({"of": of, "unit": "change", "n": n})
        });
        // A percentage that only comes with the grades.
        let later = s.grows.iter().filter_map(|(name, more)| {
            let of = name.strip_suffix("_pct")?;
            let new = !s.knack.changes().iter().any(|(k, _)| *k == of);
            let n: Vec<f64> = (0..=GRADES).map(|g| more * g as f64).collect();
            new.then(|| json!({"of": of, "unit": "change", "n": n}))
        });
        let tuned = s.tunes.iter().filter_map(|(name, (first, more))| {
            let (usual, unit) = self.all.tuned.get(name)?;
            let at = |g: usize| (usual * (100.0 + first + more * g as f64) / 100.0).round();
            Some(json!({"of": name, "unit": unit, "n": (0..=GRADES).map(at).collect::<Vec<_>>()}))
        });
        knack.chain(later).chain(tuned).collect()
    }

    /// How a skill stands: "" when it can be learned or given back now, or else why not.
    fn skill_waits(&self, s: &Skill, open: &[i64]) -> &'static str {
        let game = &self.game;
        let have = |id: &String| game.skills.contains(id);
        let order = |stage: &str| self.all.stages.get(stage).map_or(0, |s| s.order);
        let branches = || [&s.branch, &s.with].into_iter().filter_map(|b| BRANCHES.iter().position(|o| o == b));
        let rank = |b: usize| game.ranks.get(b).map_or(0, |r| r.0);
        match () {
            () if have(&s.knack.id) => "",
            () if have(&s.not_with) => "other",
            () if order(&game.stage) < order(&s.stage) => "stage",
            () if branches().any(|b| rank(b) < s.rank) => "rank",
            () if s.with.is_empty() && branches().any(|b| open[b] < 1) => "rank",
            () if game.skills.len() >= game.skills_most as usize => "full",
            () if !s.before.iter().all(|group| group.iter().any(have)) => "needs",
            () => "",
        }
    }

    /// Whether a skill can be learned at once together with all that is missing before it.
    fn whole_way(&self, s: &Skill, way: &[&str], open: &[i64]) -> bool {
        let mut open = open.to_vec();
        let steps = way.iter().filter_map(|id| self.all.skills.get(*id)).chain([s]);
        for (n, step) in steps.enumerate() {
            let room = self.game.skills.len() + n < self.game.skills_most as usize;
            if !room || !["", "needs"].contains(&self.skill_waits(step, &open)) {
                return false;
            }
            if let Some(b) = BRANCHES.iter().position(|b| *b == step.branch && step.with.is_empty()) {
                open[b] -= 1;
            }
        }
        !way.is_empty()
    }

    /// The branches with the player's rank in each, and all skills.
    pub(crate) fn skills(&self) -> Value {
        let (all, game) = (&self.all, &self.game);
        let used = |b: &str| {
            let mine = game.skills.iter().filter_map(|s| all.skills.get(s));
            mine.filter(|s| s.branch == b && s.with.is_empty()).count() as i64
        };
        let ranks = |b: usize| game.ranks.get(b).copied().unwrap_or_default();
        let open: Vec<i64> = BRANCHES.iter().enumerate().map(|(b, id)| i64::from(ranks(b).0) - used(id)).collect();
        let branches: Vec<Value> = (BRANCHES.iter().enumerate())
            .map(|(b, id)| {
                json!({"id": id, "rank": ranks(b).0, "ranks": all.skill_ranks, "tenths": ranks(b).1,
                    "open": open[b].max(0)})
            })
            .collect();
        let mut skills: Vec<&Skill> = all.skills.values().collect();
        skills.sort_by_key(|s| s.number);
        let skills: Vec<Value> = (skills.into_iter())
            .map(|s| {
                let id = &s.knack.id;
                let mine = game.skills.contains(id);
                let kind = if all.items.contains_key(&s.like) { "item" } else { "machine" };
                let grown = game.grown.get(id).copied().unwrap_or(0);
                let place = |b: &String| BRANCHES.iter().position(|o| o == b);
                // The rank to get to: that of the skill, or the next one of a branch without a point left.
                let rank = place(&s.branch).map_or(s.rank, |b| match s.with.is_empty() && open[b] < 1 {
                    true => s.rank.max(ranks(b).0 + 1),
                    false => s.rank,
                });
                let makes: Vec<Value> = (std::iter::once(&s.by_hand).chain(&s.later).enumerate())
                    .flat_map(|(grade, list)| list.iter().map(move |r| json!({"recipe": r, "grade": grade})))
                    .collect();
                let way = if mine { vec![] } else { self.way_to(s) };
                json!({"id": id, "name": s.knack.name, "description": s.knack.description, "branch": s.branch,
                    "with": s.with, "ring": s.ring, "like": format!("{kind}.{}", s.like), "mine": mine, "why": self.skill_waits(s, &open),
                    "before": s.before, "not_with": s.not_with, "rank": rank,
                    "stage": all.stages.get(&s.stage).map(|n| &n.name),
                    "grade": grown / 10, "tenths": grown % 10, "key": ON_KEY.contains(&&*s.ability),
                    "rests": game.rests.get(id), "values": self.grows(s), "makes": makes,
                    "whole": self.whole_way(s, &way, &open), "way": way,
                    "back": if mine { self.hangs_on(id) } else { vec![] }})
            })
            .collect();
        json!({"have": game.skills.len(), "most": game.skills_most, "branches": branches, "skills": skills})
    }
}
