//! What to do next for the open task of the lesson: one step at a time, worked out from what the
//! player carries and what stands there. The words are in `crates/menus/text/hud.json`.

use crate::map::Ore;
use crate::{Amount, Condition, Screens, Standing};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// A thing made of a thing made of a thing: no chain that is made by hand is longer.
const DEEP: usize = 6;
/// Metres within which a machine covers a place.
const TAKEN_M: f64 = 4.0;
/// So near the place that people speak of there is nothing more to point at.
const THERE_M: f64 = 40.0;

impl Screens {
    /// The next step towards a condition that isn't met yet.
    pub(crate) fn hint(&self, c: &Condition) -> Value {
        match c {
            Condition::Hold { item, amount } => self.get(item, amount.saturating_sub(self.stock(item)), DEEP),
            Condition::ByHand { item, amount } => {
                self.get_by_hand(item, amount.saturating_sub(self.measure(c).0), DEEP)
            }
            Condition::Make { item, amount } => {
                let makes = |m: &&Standing| self.all.recipes.get(&m.work).is_some_and(|r| r.main() == item);
                match self.game.machines.iter().find(makes) {
                    Some(m) => self.at_work(&m.machine, &m.work),
                    None => self.get(item, amount.saturating_sub(self.measure(c).0), DEEP),
                }
            }
            Condition::Build { machine, .. } => self.build(machine),
            Condition::Join { from, to } => {
                let (Some(first), true) = (to.iter().find(|t| self.stands(t)).or(to.first()), self.stands(from)) else {
                    return self.build(from);
                };
                if !self.stands(first) {
                    return self.build(first);
                }
                let force = self.all.machines.get(from).is_some_and(|m| m.kind == "generator");
                json!({"say": "hint.join", "machine": from, "to": first, "tool": self.tool(if force { "shaft" } else { "belt" })})
            }
            Condition::Run { machine, recipe, .. } if self.stands(machine) => self.at_work(machine, recipe),
            Condition::Run { machine, .. } => self.build(machine),
            Condition::Feed { machine, item } if self.stands(machine) => self.feed(machine, item),
            Condition::Feed { machine, .. } => self.build(machine),
            Condition::Drive { like, amount } => {
                if (self.drives().count() as u32) < *amount {
                    return self.build(like);
                }
                let fuels = |m: &Standing| self.all.machines.get(&m.machine).map_or(&[][..], |k| &k.fuels);
                let cold = |m: &&Standing| !fuels(m).is_empty() && m.state == "waiting";
                let Some(m) = self.drives().find(cold).or_else(|| self.drives().find(|m| !fuels(m).is_empty())) else {
                    return self.build(like);
                };
                let carried = fuels(m).iter().find(|f| self.game.carries(&f.item) > 0);
                self.feed(&m.machine, &carried.or(fuels(m).first()).expect("it burns something").item)
            }
            Condition::Driven { machine, like } => {
                if !self.stands(machine) {
                    return self.build(machine);
                }
                let Some(from) = self.drives().next() else { return self.build(like) };
                json!({"say": "hint.join", "machine": from.machine, "to": machine, "tool": self.tool("shaft")})
            }
        }
    }

    /// The next step to `n` more of an item.
    pub(crate) fn step_to(&self, item: &str, n: u32) -> Value {
        self.get(item, n, DEEP)
    }

    /// The engines, mills and wheels of the team that stand.
    pub(crate) fn drives(&self) -> impl Iterator<Item = &Standing> {
        let gives = |m: &&Standing| self.all.machines.get(&m.machine).is_some_and(|k| k.kind == "generator");
        self.game.machines.iter().filter(gives)
    }

    /// What is still to be brought together for a price. Null when all of it is in the bag.
    pub(crate) fn towards(&self, cost: &[Amount]) -> Value {
        self.towards_within(cost, DEEP)
    }

    fn towards_within(&self, cost: &[Amount], deep: usize) -> Value {
        let missing = |a: &&Amount| f64::from(self.game.carries(&a.item)) < a.amount;
        cost.iter()
            .find(missing)
            .map_or(Value::Null, |a| self.get(&a.item, a.amount as u32 - self.game.carries(&a.item), deep))
    }

    fn stands(&self, machine: &str) -> bool {
        self.game.machines.iter().any(|m| m.machine == machine)
    }

    /// The first belt or shaft the team may lay.
    fn tool(&self, kind: &str) -> String {
        let open = self.all.open(&self.game.unlocked).transports;
        let mut may = self.all.transports.values().filter(|t| t.kind == kind);
        may.find(|t| open.contains(&t.id)).map(|t| t.id.clone()).unwrap_or_default()
    }

    fn build(&self, machine: &str) -> Value {
        self.build_within(machine, DEEP)
    }

    /// `deep` bounds the chain: a machine whose parts need a machine whose parts need one.
    fn build_within(&self, machine: &str, deep: usize) -> Value {
        let cost = self.all.machines.get(machine).map_or(&[][..], |m| &m.build_cost);
        match self.towards_within(cost, deep) {
            Value::Null => self.spot(machine),
            mut first => {
                // The nearest thing it is for says most.
                if first["for"].is_null() {
                    first["for"] = json!(machine);
                }
                first
            }
        }
    }

    /// Where to put it. An extractor only stands on a vein, field or grove.
    fn spot(&self, machine: &str) -> Value {
        let plain = json!({"say": "hint.build", "machine": machine});
        let Some(m) = self.all.machines.get(machine).filter(|m| m.kind == "extractor") else { return plain };
        let taken: Vec<&str> =
            m.extracts.iter().filter_map(|r| self.all.resources.get(r)).map(|r| r.item.as_str()).collect();
        // What the lesson asks for comes first, then the first kind that a place is known of: no crop is a must.
        let asked = self.lesson_items();
        let to = |item: &&str| {
            let resource = self.resource_of(item)?;
            Some(self.lead(json!({"say": "hint.build_on", "machine": machine, "resource": resource}), item))
        };
        let ask = taken.iter().find(|i| asked.contains(**i)).and_then(to);
        let known = || taken.iter().filter_map(to).find(|hint| !hint["m"].is_null());
        ask.or_else(known).or_else(|| taken.first().and_then(to)).unwrap_or(plain)
    }

    /// The items the tasks of the lesson of now are about.
    fn lesson_items(&self) -> BTreeSet<&str> {
        let tasks = self.lesson_now().into_iter().flat_map(|(_, l)| &l.tasks);
        tasks
            .flat_map(|t| &t.done_when)
            .filter_map(|c| match c {
                Condition::Hold { item, .. } | Condition::Feed { item, .. } => Some(item.as_str()),
                _ => None,
            })
            .collect()
    }

    fn resource_of(&self, item: &str) -> Option<&str> {
        self.all.resources.values().find(|r| r.item == item).map(|r| r.id.as_str())
    }

    /// Adds how far the nearest place with this item is, and where it is from the way the player
    /// looks: parts of a full turn, clockwise from straight ahead. A place with a machine of the
    /// lesson on it is taken.
    fn lead(&self, mut hint: Value, item: &str) -> Value {
        let me = &self.game.around.me;
        let free = |o: &&Ore| {
            let mut stand = self.game.machines.iter().filter_map(|m| m.at).chain(self.game.stores_at.iter().copied());
            !stand.any(|at| (at[0] - o.x).hypot(at[1] - o.z) < TAKEN_M)
        };
        let ground = &self.game.ground;
        let away = |at: &(f64, f64)| (at.0 - me.x).hypot(at.1 - me.z);
        let nearest = |all: Vec<(f64, f64)>| all.into_iter().min_by(|a, b| away(a).total_cmp(&away(b)));
        // What lies deep is for later than any lesson.
        let near = ground.ore.iter().filter(|o| o.item == item && !o.deep);
        let found = nearest(near.filter(free).map(|o| (o.x, o.z)).collect());
        // Not found yet: to where people say that it is dug. Once there, one has to look for it.
        let said = || nearest(ground.said.iter().filter(|s| s.item == item).map(|s| (s.x, s.z)).collect());
        if let Some(at) = found.or_else(|| said().filter(|at| away(at) > THERE_M)) {
            let from_north = (at.0 - me.x).atan2(at.1 - me.z) / std::f64::consts::TAU;
            hint["m"] = json!(away(&at).round());
            hint["bearing"] = json!((from_north - me.turn).rem_euclid(1.0));
        }
        hint
    }

    /// `n` more of an item: from a chest, from a machine, by hand or from the land.
    fn get(&self, item: &str, n: u32, deep: usize) -> Value {
        if self.stock(item) - self.game.carries(item) >= n.max(1) {
            return json!({"say": "hint.fetch", "item": item, "n": n});
        }
        self.get_by_hand(item, n, deep)
    }

    /// A tool of this kind, of at least this level, is in the bag.
    fn has_tool(&self, kind: &str, level: u8) -> bool {
        self.all
            .items
            .values()
            .filter(|i| i.tool.as_ref().is_some_and(|t| t.kind == kind && t.level >= level))
            .any(|i| self.game.carries(&i.id) > 0)
    }

    /// Sticks and loose stones: bare hands get them off whatever they are too weak for.
    fn loose(&self, item: &str, n: u32) -> Option<Value> {
        let kind = self.all.items.values().filter_map(|i| i.by_tool.as_ref()).find(|t| t.without == item)?;
        // With the tool, the same tree gives a log instead: then they are made from that.
        if !self.all.tools_needed || self.has_tool(&kind.kind, 1) {
            return None;
        }
        let say = if kind.kind == "axe" { "hint.sticks" } else { "hint.stones" };
        Some(json!({"say": say, "item": item, "n": n}))
    }

    /// The first step towards the tool that an item asks for, if the bag has none that does.
    fn tool_first(&self, item: &str, deep: usize) -> Option<Value> {
        let needs = self.all.items.get(item)?.by_tool.as_ref()?;
        if !self.all.tools_needed || self.has_tool(&needs.kind, needs.level) || deep == 0 {
            return None;
        }
        let simplest = self
            .all
            .items
            .values()
            .filter_map(|i| Some((i.tool.as_ref()?, &i.id)))
            .filter(|(t, _)| t.kind == needs.kind && t.level >= needs.level)
            .min_by_key(|(t, _)| t.level)?
            .1;
        let mut first = self.get(simplest, 1, deep - 1);
        if first["for_item"].is_null() {
            first["for_item"] = json!(item);
        }
        Some(first)
    }

    fn get_by_hand(&self, item: &str, n: u32, deep: usize) -> Value {
        if let Some(hint) = self.loose(item, n).or_else(|| self.tool_first(item, deep)) {
            return hint;
        }
        let raw = self.all.items.get(item).is_some_and(|i| i.raw);
        let open = self.all.open(&self.game.unlocked).recipes;
        let recipe = self.all.recipes.values().find(|r| r.by_hand && r.main() == item && open.contains(&r.id));
        let (Some(recipe), false, true) = (recipe, raw, deep > 0) else {
            // Not for the hands: a new player is told which machine makes it.
            let made = self.all.recipes.values().find(|r| !r.alternate && r.main() == item && open.contains(&r.id));
            if let (false, Some(recipe), true) = (raw, made, deep > 0) {
                if let Some(machine) = recipe.machines.first() {
                    return self.in_machine(recipe.id.as_str(), machine, item, n, deep - 1);
                }
            }
            let plain = json!({"say": if raw { "hint.gather" } else { "hint.missing" }, "item": item, "n": n});
            let Some(resource) = self.resource_of(item).filter(|_| raw) else { return plain };
            return self.lead(json!({"say": "hint.gather_at", "item": item, "n": n, "resource": resource}), item);
        };
        let each = recipe.outputs.iter().find(|o| o.item == item).map_or(1.0, |o| o.amount.max(1.0));
        let times = (f64::from(n) / each).ceil();
        for i in &recipe.inputs {
            let (need, have) = ((i.amount * times) as u32, self.game.carries(&i.item));
            if have < need {
                return self.get(&i.item, need - have, deep - 1);
            }
        }
        match &recipe.hand_at {
            None => json!({"say": "hint.by_hand", "item": item, "n": n}),
            Some(bench) if self.stands(bench) => {
                json!({"say": "hint.at_bench", "item": item, "n": n, "machine": bench})
            }
            Some(bench) => self.build_within(bench, deep - 1),
        }
    }

    /// A part that hands cannot make: first the machine, then its recipe, then the wait.
    fn in_machine(&self, recipe: &str, machine: &str, item: &str, n: u32, deep: usize) -> Value {
        if !self.stands(machine) {
            return self.build_within(machine, deep);
        }
        if !self.game.machines.iter().any(|m| m.machine == machine && m.work == recipe) {
            return json!({"say": "hint.choose", "machine": machine, "recipe": recipe});
        }
        json!({"say": "hint.in_machine", "item": item, "n": n, "machine": machine})
    }

    fn feed(&self, machine: &str, item: &str) -> Value {
        if self.game.carries(item) == 0 {
            return self.get(item, 1, DEEP);
        }
        json!({"say": "hint.feed", "machine": machine, "item": item})
    }

    /// What keeps a machine from a recipe, or that it runs.
    fn at_work(&self, machine: &str, recipe: &str) -> Value {
        let mut set: Vec<_> = self.game.machines.iter().filter(|m| m.machine == machine && m.work == recipe).collect();
        // The one that runs already says most, then the one that needs least.
        let order = ["working", "blocked", "waiting", "off", "no_power"];
        set.sort_by_key(|m| order.iter().position(|o| *o == m.state));
        let Some(m) = set.first() else {
            return json!({"say": "hint.choose", "machine": machine, "recipe": recipe});
        };
        match m.state.as_str() {
            "waiting" if !m.about.is_empty() => self.feed(machine, &m.about),
            "blocked" => json!({"say": "hint.full", "machine": machine, "item": m.about}),
            "no_power" => json!({"say": "hint.no_power", "machine": machine, "tool": self.tool("shaft")}),
            "off" => json!({"say": "hint.off", "machine": machine}),
            _ => json!({"say": "hint.runs", "machine": machine}),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::{Catalogue, Condition, Game, Screens};
    use serde_json::{json, Value};
    use std::path::Path;

    fn hint(bag: Value, machines: Value, condition: Value) -> Value {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let game: Game = serde_json::from_value(json!({"stage": "settlement", "bag_slots": 32, "bag": bag,
            "unlocked": ["first_camp", "first_tools"], "machines": machines}))
        .unwrap();
        let condition: Condition = serde_json::from_value(condition).unwrap();
        Screens::new(Catalogue::load(&content, "en").unwrap(), game).hint(&condition)
    }

    fn bench(state: &str, about: &str) -> Value {
        json!([{"entity": 1, "machine": "shaping_bench", "work": "plank", "state": state, "about": about}])
    }

    #[test]
    fn it_goes_back_to_what_has_to_be_gathered() {
        let planks = json!({"kind": "by_hand", "item": "plank", "amount": 20});
        let axe = json!([{"item": "stone_axe", "amount": 1}]);
        let first = hint(axe, json!([]), planks.clone());
        assert_eq!((&first["say"], &first["item"]), (&json!("hint.gather_at"), &json!("oak_log")));
        let then = hint(json!([{"item": "oak_log", "amount": 60}]), json!([]), planks.clone());
        assert_eq!((&then["say"], &then["item"], &then["n"]), (&json!("hint.by_hand"), &json!("plank"), &json!(20)));
    }

    #[test]
    fn bare_hands_are_led_to_sticks_stones_and_then_a_tool() {
        let axe = json!({"kind": "by_hand", "item": "stone_axe", "amount": 1});
        let first = hint(json!([]), json!([]), axe.clone());
        assert_eq!((&first["say"], &first["item"]), (&json!("hint.sticks"), &json!("stick")));
        let then = hint(json!([{"item": "stick", "amount": 5}]), json!([]), axe.clone());
        assert_eq!((&then["say"], &then["item"]), (&json!("hint.stones"), &json!("loose_stone")));
        let both = json!([{"item": "stick", "amount": 5}, {"item": "loose_stone", "amount": 5}]);
        assert_eq!(hint(both, json!([]), axe)["say"], "hint.by_hand");
        // Planks need logs, and logs need the axe: the way starts at the sticks, and says what for.
        let planks = hint(json!([]), json!([]), json!({"kind": "by_hand", "item": "plank", "amount": 20}));
        assert_eq!((&planks["say"], &planks["for_item"]), (&json!("hint.sticks"), &json!("oak_log")));
    }

    #[test]
    fn it_points_at_the_nearest_vein_from_the_way_the_player_looks() {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        // Looking east, at 10 m east and 30 m north of the middle.
        let game: Game = serde_json::from_value(json!({"stage": "settlement", "unlocked": ["first_camp"],
            "around": {"me": {"x": 10.0, "z": 30.0, "turn": 0.25}},
            "ground": {"ore": [{"item": "oak_log", "purity": 100, "x": 10.0, "z": 70.0}, {"item": "oak_log", "purity": 100, "x": 10.0, "z": 500.0},
                {"item": "iron_ore", "purity": 100, "x": 13.0, "z": 30.0}]}}))
        .unwrap();
        let s = Screens::new(Catalogue::load(&content, "en").unwrap(), game);
        let mut s = s;
        s.game.bag = serde_json::from_value(json!([{"item": "stone_axe", "amount": 1}])).unwrap();
        let first = s.hint(&serde_json::from_value(json!({"kind": "hold", "item": "oak_log", "amount": 20})).unwrap());
        assert_eq!((&first["say"], &first["resource"]), (&json!("hint.gather_at"), &json!("oak_log_grove")));
        // The grove is north, which is to the left of someone who looks east.
        assert_eq!((&first["m"], &first["bearing"]), (&json!(40.0), &json!(0.75)));
    }

    #[test]
    fn a_farm_goes_on_whatever_field_is_known() {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let all = Catalogue::load(&content, "en").unwrap();
        let bag: Vec<Value> = all.machines["farmstead"]
            .build_cost
            .iter()
            .map(|a| json!({"item": a.item, "amount": a.amount as u32}))
            .collect();
        let barley = json!({"item": "barley", "purity": 100, "x": 0.0, "z": -60.0});
        let flax = json!({"item": "flax", "purity": 100, "x": 5.0, "z": 0.0});
        for (fields, resource, far, bearing) in
            [(json!([barley, flax]), "flax_field", 5.0, 0.25), (json!([barley]), "barley_field", 60.0, 0.5)]
        {
            let game: Game = serde_json::from_value(json!({"stage": "settlement", "bag": bag,
                "unlocked": ["first_camp", "first_tools", "the_first_field"], "ground": {"ore": fields}}))
            .unwrap();
            let s = Screens::new(all.clone(), game);
            let farm =
                s.hint(&serde_json::from_value(json!({"kind": "build", "machine": "farmstead", "amount": 1})).unwrap());
            assert_eq!((&farm["say"], &farm["resource"]), (&json!("hint.build_on"), &json!(resource)));
            assert_eq!((&farm["m"], &farm["bearing"]), (&json!(far), &json!(bearing)));
        }
    }

    #[test]
    fn a_building_asks_for_its_materials_first() {
        let mill = json!({"kind": "build", "machine": "horse_mill", "amount": 1});
        let poor = hint(json!([]), json!([]), mill.clone());
        assert_eq!(poor["for"], "horse_mill");
        assert_ne!(poor["say"], "hint.build");
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let all = Catalogue::load(&content, "en").unwrap();
        let bag: Vec<Value> = all.machines["horse_mill"]
            .build_cost
            .iter()
            .map(|a| json!({"item": a.item, "amount": a.amount as u32}))
            .collect();
        assert_eq!(hint(json!(bag), json!([]), mill), json!({"say": "hint.build", "machine": "horse_mill"}));
    }

    #[test]
    fn it_fetches_from_a_chest_what_lies_there() {
        let chest = json!([{"entity": 1, "machine": "chest", "holds": [{"item": "barley", "amount": 9}]},
            {"entity": 2, "machine": "horse_mill"}]);
        let feed = json!({"kind": "feed", "machine": "horse_mill", "item": "barley"});
        assert_eq!(hint(json!([]), chest.clone(), feed.clone())["say"], "hint.fetch");
        assert_eq!(hint(json!([{"item": "barley", "amount": 1}]), chest, feed)["say"], "hint.feed");
    }

    #[test]
    fn it_says_what_keeps_a_machine_from_working() {
        let logs = json!([{"item": "oak_log", "amount": 5}]);
        let say = |machines: Value| {
            let run = json!({"kind": "run", "machine": "shaping_bench", "recipe": "plank", "runs": 5});
            hint(logs.clone(), machines, run)["say"].as_str().unwrap().to_owned()
        };
        assert_eq!(say(json!([{"entity": 1, "machine": "shaping_bench", "state": "no_recipe"}])), "hint.choose");
        assert_eq!(say(bench("no_power", "")), "hint.no_power");
        assert_eq!(say(bench("waiting", "oak_log")), "hint.feed");
        assert_eq!(say(bench("blocked", "plank")), "hint.full");
        assert_eq!(say(bench("off", "")), "hint.off");
        assert_eq!(say(bench("working", "")), "hint.runs");
    }

    #[test]
    fn a_mill_is_joined_by_a_shaft_once_both_stand() {
        let join = json!({"kind": "join", "from": "horse_mill", "to": ["shaping_bench"]});
        let both = json!([{"entity": 1, "machine": "horse_mill"}, {"entity": 2, "machine": "shaping_bench"}]);
        let line = hint(json!([]), both, join.clone());
        assert_eq!(
            (&line["say"], &line["tool"], &line["to"]),
            (&json!("hint.join"), &json!("shaft_1"), &json!("shaping_bench"))
        );
        assert_eq!(hint(json!([]), json!([{"entity": 1, "machine": "horse_mill"}]), join)["for"], "shaping_bench");
    }

    #[test]
    fn what_hands_cannot_make_leads_to_its_machine() {
        let frame = |machines: Value| {
            let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
            let game: Game = serde_json::from_value(json!({"stage": "settlement", "machines": machines,
                "unlocked": ["first_camp", "first_tools", "the_first_field", "fire_and_iron", "first_mine",
                    "moving_goods", "flax_and_copper", "stone_and_lime", "joinery"]}))
            .unwrap();
            let condition = json!({"kind": "make", "item": "timber_frame", "amount": 4});
            Screens::new(Catalogue::load(&content, "en").unwrap(), game)
                .hint(&serde_json::from_value(condition).unwrap())
        };
        // No bench yet: towards building one.
        assert_eq!(frame(json!([]))["for"], "joiner_bench");
        let idle = json!([{"entity": 1, "machine": "joiner_bench"}]);
        assert_eq!(frame(idle)["say"], "hint.choose");
    }

    /// In the order of the path, with every lesson so far open: nothing is just "missing".
    #[test]
    fn no_early_lesson_ends_in_missing() {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let lessons = Catalogue::load(&content, "en").unwrap().lessons;
        let mut open = vec![];
        for l in lessons.iter().take(16) {
            open.push(l.unlock.clone());
            let game: Game = serde_json::from_value(json!({"stage": "settlement", "unlocked": open})).unwrap();
            let s = Screens::new(Catalogue::load(&content, "en").unwrap(), game);
            for c in l.tasks.iter().flat_map(|t| &t.done_when) {
                let h = s.hint(c);
                assert_ne!(h["say"], "hint.missing", "{}: {h}", l.unlock);
            }
        }
    }

    /// Whatever the lessons ask, there is a step for it from the very beginning.
    #[test]
    fn every_condition_of_every_lesson_has_a_hint() {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let s = Screens::new(Catalogue::load(&content, "en").unwrap(), Game::default());
        let words: Value = serde_json::from_str(include_str!("../../menus/text/hud.json")).unwrap();
        for c in s.all.lessons.iter().flat_map(|l| &l.tasks).flat_map(|t| &t.done_when) {
            let say = s.hint(c)["say"].as_str().unwrap().to_owned();
            assert!(words[&say].is_string(), "{say}");
        }
    }
}
