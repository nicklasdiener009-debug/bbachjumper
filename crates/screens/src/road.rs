//! The road through the stages: every step of all of them with what it takes and what the team has brought for it, the
//! great deliveries between them, and the goal that the team has set for itself.

use crate::catalogue::Unlock;
use crate::{line, Screens};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// What `Game::aim` says before the stage whose great delivery is meant.
pub const DELIVERY: &str = "delivery:";

impl Screens {
    /// What the team pays for, in the order of the road.
    fn steps(&self) -> Vec<&Unlock> {
        let mut all: Vec<_> = self.all.unlocks.values().filter(|u| u.how != "found").collect();
        all.sort_by_key(|u| (self.all.stage_order(&u.stage), u.how != "start", u.order, &u.id));
        all
    }

    /// The stages in their order.
    fn chapters(&self) -> Vec<&str> {
        let mut all: Vec<&str> = self.all.stages.keys().map(String::as_str).collect();
        all.sort_by_key(|id| self.all.stage_order(id));
        all
    }

    /// The goods of a step: how many it takes, what the team has brought, what it has and what the player carries.
    fn goods(&self, u: &Unlock) -> Vec<Value> {
        let left = self.game.begun.get(&u.id);
        let one = |a: &crate::Amount| {
            let need = a.amount as u32;
            let brought = left.map_or(0, |l| need.saturating_sub(l.get(&a.item).copied().unwrap_or(0)));
            json!({"item": a.item, "need": need, "brought": brought, "have": self.game.carries(&a.item),
                "stock": self.stock(&a.item)})
        };
        u.cost.iter().map(one).collect()
    }

    /// Those of a stage's great delivery: product, how many the team is asked for and how many are there.
    fn asked(&self, stage: &str) -> Vec<(String, u32, u32)> {
        let now = stage == self.game.stage;
        let past = self.game.finished || self.all.stage_order(stage) < self.all.stage_order(&self.game.stage);
        let pct = self.game.asked_pct.unwrap_or(100);
        let all = self.all.stages.get(stage).into_iter().flat_map(|s| &s.delivery);
        all.map(|d| {
            // Small teams are asked for less; the server says how much for the stage of now.
            let share = (d.amount as u32 * pct).div_ceil(100);
            let need = if now { self.game.asked.get(&d.item).copied().unwrap_or(share) } else { share };
            let done = if past {
                need
            } else if now {
                self.game.delivered.get(&d.item).copied().unwrap_or(0)
            } else {
                0
            };
            (d.item.clone(), need, done)
        })
        .collect()
    }

    pub(crate) fn stage(&self) -> Value {
        let (all, game) = (&self.all, &self.game);
        let now = all.stage_order(&game.stage);
        let makes: BTreeMap<&str, f64> = (game.lines.iter())
            .filter_map(|l| line(all, game, &self.open("now"), &l.id, 1.0).map(|a| (l.product.as_str(), a.makes)))
            .fold(BTreeMap::new(), |mut sum, (item, n)| {
                *sum.entry(item).or_default() += n;
                sum
            });
        let delivery: Vec<Value> = if game.finished { vec![] } else { self.asked(&game.stage) }
            .into_iter()
            .map(|(item, need, done)| {
                json!({"item": item, "need": need, "done": done, "carried": game.carries(&item),
                    "stock": self.stock(&item), "per_min": makes.get(item.as_str()).copied().unwrap_or(0.0)})
            })
            .collect();
        let chapters: Vec<Value> = (self.chapters().into_iter())
            .map(|id| {
                let order = all.stage_order(id);
                let state = match () {
                    () if order < now || game.finished => "done",
                    () if order == now => "open",
                    () => "locked",
                };
                let goods: Vec<Value> = (self.asked(id).into_iter())
                    .map(|(item, need, done)| json!({"item": item, "need": need, "done": done}))
                    .collect();
                let plans = all.unlocks.values().filter(|u| u.how == "found" && u.stage == id);
                let (have, of) =
                    plans.fold((0, 0), |(have, of), u| (have + u32::from(game.unlocked.contains(&u.id)), of + 1));
                json!({"id": id, "state": state, "delivery": goods, "teach": self.teach(id), "plans": have,
                    "plans_of": of})
            })
            .collect();
        let needed = self.needed();
        let steps: Vec<Value> = (self.steps().into_iter())
            .map(|u| {
                let cost = self.goods(u);
                let n = |c: &Value, key: &str| c[key].as_u64().unwrap_or(0);
                let left = |c: &&Value| n(c, "brought") < n(c, "need");
                let state = self.state(u);
                let open = state == "open";
                json!({"id": u.id, "stage": u.stage, "state": state, "needs": u.needs, "like": self.stands_for(u),
                    "optional": !needed.contains(u.id.as_str()), "subject": u.subject,
                    "can_pay": open && cost.iter().all(|c| n(c, "have") + n(c, "brought") >= n(c, "need")),
                    "can_bring": open && cost.iter().filter(left).any(|c| n(c, "have") > 0),
                    "cost": cost,
                    "gives": {"machine": u.gives.machines, "transport": u.gives.transports,
                              "structure": u.gives.structures, "recipe": u.gives.recipes}})
            })
            .collect();
        json!({"stage": game.stage, "order": now, "stages": all.stages.len(),
            "join_code": game.join_code, "mark": game.mark,
            "marks_taken": game.marks_taken, "delivery": delivery, "chapters": chapters, "steps": steps,
            "aim": game.aim, "finished": game.finished, "great_clock": game.great_clock,
            "great_share": game.great_share,
            "guild": game.guild, "guilds_open": self.guilds_open()})
    }

    fn state(&self, u: &Unlock) -> &'static str {
        let reached = self.all.stage_order(&u.stage) <= self.all.stage_order(&self.game.stage);
        match () {
            () if self.game.unlocked.contains(&u.id) => "done",
            () if reached && u.needs.iter().all(|n| self.game.unlocked.contains(n)) => "open",
            () => "locked",
        }
    }

    /// The picture that stands for a step, one of the things it gives.
    fn stands_for(&self, u: &Unlock) -> String {
        let one = |id: &String| {
            let made = self.all.recipes.get(id).map_or(id.as_str(), |r| r.main());
            let has = |all: &[String]| all.contains(id);
            match () {
                () if has(&u.gives.machines) => format!("machine.{id}"),
                () if has(&u.gives.transports) => format!("transport.{id}"),
                () if has(&u.gives.structures) => format!("structure.{id}"),
                () => format!("item.{made}"),
            }
        };
        let gives = &u.gives;
        let first =
            || [&gives.machines, &gives.transports, &gives.structures, &gives.recipes].into_iter().flatten().next();
        u.like.as_ref().or_else(first).map(one).unwrap_or_default()
    }

    /// The steps that teach how the goods of a great delivery are made.
    fn teach(&self, stage: &str) -> Vec<&str> {
        let goods = self.all.stages.get(stage).map_or(&[][..], |s| &s.delivery);
        let gives = |u: &&Unlock| goods.iter().any(|d| u.gives.recipes.contains(&d.item));
        self.steps().into_iter().filter(gives).map(|u| u.id.as_str()).collect()
    }

    /// The steps that the great deliveries of all stages take, with everything before them. All others are optional.
    fn needed(&self) -> BTreeSet<&str> {
        let mut needed = BTreeSet::new();
        let mut open: Vec<&str> = self.chapters().into_iter().flat_map(|stage| self.teach(stage)).collect();
        while let Some(u) = open.pop().and_then(|id| self.all.unlocks.get(id)) {
            if needed.insert(u.id.as_str()) {
                open.extend(u.needs.iter().map(String::as_str));
            }
        }
        needed
    }

    /// The steps that are still missing before this one.
    fn before<'a>(&'a self, u: &'a Unlock, found: &mut BTreeSet<&'a str>) {
        for need in u.needs.iter().filter(|n| !self.game.unlocked.contains(*n)) {
            if let Some(u) = self.all.unlocks.get(need) {
                if found.insert(&u.id) {
                    self.before(u, found);
                }
            }
        }
    }

    /// The goal of the team, with the next thing to do for it: a step that is open now, or the great delivery where no
    /// other step leads on. The great deliveries on the way need steps of their own. Null without a goal.
    pub(crate) fn goal(&self) -> Value {
        let game = &self.game;
        let stage = |id: &str| self.all.stage_order(id);
        let (to, aimed) = match game.aim.strip_prefix(DELIVERY) {
            Some(id) if self.all.stages.contains_key(id) => (id, None),
            _ => match self.all.unlocks.get(&game.aim) {
                Some(u) => (u.stage.as_str(), Some(u)),
                None => return Value::Null,
            },
        };
        // Those of the stages from now on, up to the goal.
        let last = stage(to) + u32::from(aimed.is_none());
        let deliveries = (self.chapters().into_iter()).filter(|s| (stage(&game.stage)..last).contains(&stage(s)));
        let deliveries: Vec<&str> = deliveries.collect();
        let teach = deliveries.iter().flat_map(|s| self.teach(s)).filter_map(|id| self.all.unlocks.get(id));
        let mut way = BTreeSet::new();
        for u in aimed.into_iter().chain(teach).filter(|u| !game.unlocked.contains(&u.id)) {
            way.insert(u.id.as_str());
            self.before(u, &mut way);
        }
        let next = self.steps().into_iter().find(|u| way.contains(u.id.as_str()) && self.state(u) == "open");
        let n = |c: &Value, key: &str| c[key].as_u64().unwrap_or(0);
        let goods: Vec<Value> = match next {
            Some(u) => (self.goods(u).iter())
                .map(|c| json!({"item": c["item"], "need": c["need"], "have": n(c, "brought") + n(c, "stock")}))
                .collect(),
            None => (self.asked(&game.stage).into_iter())
                .map(|(item, need, done)| json!({"item": item, "need": need, "have": done + self.stock(&item)}))
                .collect(),
        };
        json!({"unlock": aimed.map_or("", |u| &u.id), "stage": to, "next": next.map_or("", |u| &u.id),
            "now": game.stage, "goods": goods, "left": way.len() + deliveries.len()})
    }
}

#[cfg(test)]
mod tests {
    use crate::{Catalogue, Screens};
    use serde_json::{json, Value};
    use std::collections::BTreeSet;

    fn screens(game: Value) -> Screens {
        let content = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content");
        let game = serde_json::from_value(game).unwrap();
        Screens::new(Catalogue::load(std::path::Path::new(content), "en").unwrap(), game)
    }

    fn step<'a>(all: &'a Value, id: &str) -> &'a Value {
        all["steps"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap()
    }

    #[test]
    fn the_road_shows_every_step_and_what_was_brought() {
        let s = screens(json!({"stage": "settlement", "unlocked": ["first_camp"],
            "bag": [{"item": "plank", "amount": 5}], "begun": {"first_tools": {"plank": 5, "iron_bar": 10}}}));
        let all = s.stage();
        let bought = s.all.unlocks.values().filter(|u| u.how != "found").count();
        assert_eq!(all["steps"].as_array().unwrap().len(), bought);
        assert_eq!(all["chapters"].as_array().unwrap().len(), 5);
        let first = step(&all, "first_tools");
        assert_eq!(
            (&first["state"], &first["can_pay"], &first["can_bring"]),
            (&json!("open"), &json!(false), &json!(true))
        );
        let need = first["cost"][0]["need"].as_u64().unwrap();
        assert_eq!(first["cost"][0]["brought"].as_u64().unwrap(), need - 5);
        assert_eq!(first["like"], "machine.shaping_bench");
        assert_eq!(step(&all, "the_portal")["state"], "locked");
        assert_eq!(step(&all, "strong_frames")["like"], "item.braced_frame");
    }

    #[test]
    fn without_the_optional_steps_everything_asked_for_can_be_made() {
        let s = screens(json!({"stage": "settlement"}));
        let (all, needed) = (&s.all, s.needed());
        let steps = s.steps();
        let optional: Vec<&str> = steps.iter().map(|u| u.id.as_str()).filter(|id| !needed.contains(id)).collect();
        assert!(optional.contains(&"faster_belts") && !optional.contains(&"first_camp"), "{optional:?}");
        assert_eq!(step(&s.stage(), "faster_belts")["optional"], true);
        assert_eq!(step(&s.stage(), "first_tools")["optional"], false);
        // What comes out of the recipes and machines of the other steps, beginning with what lies about.
        let taken = || steps.iter().filter(|u| needed.contains(u.id.as_str()));
        let mut have: BTreeSet<&str> = all.items.values().filter(|i| i.raw).map(|i| i.id.as_str()).collect();
        loop {
            let before = have.len();
            let there = |goods: &[crate::Amount]| goods.iter().all(|a| have.contains(a.item.as_str()));
            let stands = |id: &String| {
                taken().any(|u| u.gives.machines.contains(id))
                    && all.machines.get(id).is_some_and(|m| there(&m.build_cost))
            };
            let recipes = taken().flat_map(|u| &u.gives.recipes).filter_map(|id| all.recipes.get(id));
            let made = recipes.filter(|r| there(&r.inputs) && (r.by_hand || r.machines.iter().any(stands)));
            let new: Vec<&str> = made.flat_map(|r| &r.outputs).map(|o| o.item.as_str()).collect();
            have.extend(new);
            if have.len() == before {
                break;
            }
        }
        let asked = s.chapters().into_iter().flat_map(|stage| &all.stages[stage].delivery);
        for a in asked.chain(taken().flat_map(|u| &u.cost)) {
            assert!(have.contains(a.item.as_str()), "{} takes an optional step", a.item);
        }
    }

    #[test]
    fn a_small_team_sees_what_it_is_asked_for() {
        let s = screens(json!({"stage": "settlement", "asked": {"foundation_course": 120},
            "delivered": {"foundation_course": 30}}));
        let all = s.stage();
        assert_eq!((&all["delivery"][0]["need"], &all["delivery"][0]["done"]), (&json!(120), &json!(30)));
        let later = |s: &Screens| s.stage()["chapters"][1]["delivery"][0]["need"].as_u64().unwrap();
        let full = later(&s);
        let s = screens(json!({"stage": "settlement", "asked_pct": 30}));
        assert_eq!(later(&s), (full * 30).div_ceil(100), "those of the later stages too");
    }

    #[test]
    fn a_great_delivery_leads_over_what_its_goods_take() {
        let s = screens(json!({"stage": "settlement", "unlocked": ["first_camp"], "aim": "delivery:settlement"}));
        let goal = s.goal();
        assert_eq!((&goal["unlock"], &goal["next"]), (&json!(""), &json!("first_tools")));
        assert!(goal["left"].as_u64().unwrap() > 5, "{goal}");
        // What a delivery on the way needs is on the way too, also when no later step needs it.
        let mut s = screens(json!({"stage": "windows", "aim": "damask_steel"}));
        let all = s.all.unlocks.values().filter(|u| u.stage != "heavens" && u.id != "windows_and_libraries");
        s.game.unlocked = all.map(|u| u.id.clone()).collect();
        assert_eq!(s.goal()["next"], "windows_and_libraries");
        // Every great delivery can be learned for.
        for stage in s.chapters() {
            assert!(!s.teach(stage).is_empty(), "{stage}");
        }
    }

    #[test]
    fn a_far_goal_names_the_next_step_to_it() {
        let mut s = screens(json!({"stage": "settlement", "unlocked": ["first_camp"], "aim": "silk_and_lanterns"}));
        let goal = s.goal();
        assert_eq!((&goal["unlock"], &goal["next"]), (&json!("silk_and_lanterns"), &json!("first_tools")));
        assert!(goal["left"].as_u64().unwrap() > 20, "{goal}");
        // With everything of this stage learned only the great delivery leads on.
        let here: Vec<String> =
            s.all.unlocks.values().filter(|u| u.stage == "settlement").map(|u| u.id.clone()).collect();
        s.game.unlocked.extend(here);
        let goal = s.goal();
        assert_eq!((&goal["next"], &goal["goods"][0]["item"]), (&json!(""), &json!("foundation_course")));
        let walls: Vec<String> = s.all.unlocks.values().filter(|u| u.stage == "walls").map(|u| u.id.clone()).collect();
        s.game.unlocked.extend(walls);
        s.game.aim = "delivery:walls".into();
        assert_eq!((&s.goal()["unlock"], &s.goal()["left"]), (&json!(""), &json!(2)));
        s.game.aim.clear();
        assert!(s.goal().is_null());
    }
}
