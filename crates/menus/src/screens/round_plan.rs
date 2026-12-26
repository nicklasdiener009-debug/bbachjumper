//! Putting a round together stop by stop, or changing what is done at the stops of an old one.

use super::start::field;
use crate::kit::*;
use crate::look::*;
use crate::Next;
use egui::{vec2, Sense, Ui};
use serde_json::{json, Value};

/// As `ff-animals` has it.
const MOST_STOPS: usize = 8;
/// Seconds a stop can wait to fill a cart; none is the usual time. The last one is `TILL_FULL`.
const WAITS: [Option<u64>; 6] = [None, Some(0), Some(300), Some(900), Some(3600), Some(TILL_FULL)];
const TILL_FULL: u64 = 65535;

/// The round being put together. Each stop is as it goes to the server.
pub struct Plan {
    route: Option<u64>,
    stops: Vec<Value>,
    was: Vec<Value>,
    /// The stop whose goods are being chosen.
    picking: Option<usize>,
    search: String,
    /// The rounds as they were when this one was sent. Once they change, it is done.
    sent: Option<Vec<Value>>,
}

fn bare(stop: &Value) -> Value {
    json!({"yard": stop["yard"], "load": stop["load"], "only": stop["only"], "wait": stop["wait"]})
}

fn all_stops(rounds: &Value) -> Vec<Value> {
    list(&rounds["routes"]).iter().flat_map(|r| list(&r["stops"])).map(bare).collect()
}

/// How long a stop waits, in words.
pub fn wait(kit: &Kit, stop: &Value) -> String {
    if !yes(&stop["load"]) {
        return kit.say("rounds.wait.empty");
    }
    match stop["wait"].as_u64() {
        None => kit.say("rounds.wait.usual"),
        Some(0) => kit.say("rounds.wait.none"),
        Some(TILL_FULL) => kit.say("rounds.wait.full"),
        Some(s) if s < 60 => kit.words.with("rounds.wait.seconds", &[("n", &s.to_string())]),
        Some(s) => kit.words.with("rounds.wait.minutes", &[("n", &(s / 60).to_string())]),
    }
}

pub fn goods(kit: &Kit, stop: &Value) -> String {
    stop["only"].as_str().map_or_else(
        || kit.say(if yes(&stop["load"]) { "rounds.goods" } else { "rounds.anything" }),
        |item| kit.words.name("item", item),
    )
}

impl Plan {
    pub fn new(yard: u64) -> Self {
        let first = json!({"yard": yard, "load": true, "only": null, "wait": null});
        Self { route: None, stops: vec![first], was: vec![], picking: None, search: String::new(), sent: None }
    }

    pub fn of(route: &Value) -> Self {
        let stops: Vec<Value> = list(&route["stops"]).iter().map(bare).collect();
        Self {
            route: route["route"].as_u64(),
            was: stops.clone(),
            stops,
            picking: None,
            search: String::new(),
            sent: None,
        }
    }

    /// A round needs a stop that loads, one that unloads, and two yards.
    fn complete(&self) -> bool {
        let loads = self.stops.iter().filter(|s| yes(&s["load"])).count();
        let two_yards = self.stops.iter().any(|s| s["yard"] != self.stops[0]["yard"]);
        loads > 0 && loads < self.stops.len() && two_yards && self.stops != self.was
    }

    /// Returns the wish, and whether the plan is finished with. `place` says which yard it is.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        kit: &Kit,
        rounds: &Value,
        place: &dyn Fn(&Value) -> String,
    ) -> (Option<Next>, bool) {
        if self.sent.as_ref().is_some_and(|old| *old != all_stops(rounds)) {
            return (None, true);
        }
        if let Some(n) = self.picking.filter(|n| *n < self.stops.len()) {
            self.pick(ui, kit, rounds, n);
            return (None, false);
        }
        let of = |r: &&Value| r["route"].as_u64() == self.route;
        let old = list(&rounds["routes"]).iter().find(of);
        if self.route.is_some() && old.is_none() {
            // Somebody else ended it.
            return (None, true);
        }
        let drives = old.is_some_and(|r| num(&r["carts"]) > 0.0);
        kit.heading(ui, &kit.say(if self.route.is_some() { "rounds.plan.old" } else { "rounds.plan.new" }));
        let note = if drives { "rounds.plan.driving" } else { "rounds.plan.more" };
        kit.text(ui, kit.words.with(note, &[("most", &MOST_STOPS.to_string())]), BODY, SOFT, Weight::Regular);
        ui.add_space(4.0);
        self.rows(ui, kit, rounds, place, drives);
        if !drives {
            kit.heading(ui, &kit.say("rounds.plan.add"));
            let here = json!({"here": true, "yard": rounds["here"]});
            let room = self.stops.len() < MOST_STOPS;
            ui.horizontal_wrapped(|ui| {
                for yard in [&here].into_iter().chain(list(&rounds["yards"])) {
                    let label = place(yard);
                    let button = kit.button(ui, &label, Kind::Plain, room, vec2(280.0, 34.0));
                    kit.speak(&button, &format!("+ {label}"), room);
                    if button.clicked() {
                        let load = self.stops.iter().all(|s| !yes(&s["load"]));
                        self.stops.push(json!({"yard": yard["yard"], "load": load, "only": null, "wait": null}));
                    }
                }
            });
        }
        ui.add_space(12.0);
        let (mut wish, mut done) = (None, false);
        ui.horizontal(|ui| {
            let save = kit.say(if self.route.is_some() { "rounds.plan.keep" } else { "rounds.plan.save" });
            if kit.button(ui, &save, Kind::Main, self.complete(), vec2(220.0, 38.0)).clicked() {
                self.sent = Some(all_stops(rounds));
                wish = Some(Next::Wish(json!({"do": "set_round", "route": self.route, "stops": self.stops})));
            }
            done = kit.button(ui, &kit.say("rounds.plan.leave"), Kind::Plain, true, vec2(220.0, 38.0)).clicked();
        });
        (wish, done)
    }

    fn rows(&mut self, ui: &mut Ui, kit: &Kit, rounds: &Value, place: &dyn Fn(&Value) -> String, drives: bool) {
        let known = |id: &Value| {
            let old = list(&rounds["routes"]).iter().flat_map(|r| list(&r["stops"]));
            let same = list(&rounds["yards"]).iter().chain(list(&rounds["offers"])).chain(old);
            same.into_iter().find(|y| y["yard"] == *id).cloned().unwrap_or_else(|| json!({"here": true}))
        };
        let (count, mut change) = (self.stops.len(), None);
        for (n, stop) in self.stops.iter_mut().enumerate() {
            let yard = known(&stop["yard"]);
            // At another team's yard the offer says what happens.
            let theirs = !yard["team"].is_null();
            let press = |ui: &mut Ui, label: String, on: bool, wide: f32| {
                let button = kit.button(ui, &label, Kind::Plain, on, vec2(wide, 34.0));
                kit.speak(&button, &format!("{}: {label}", n + 1), on);
                button.clicked()
            };
            ui.push_id(n, |ui| {
                ui.horizontal(|ui| {
                    ui.allocate_ui(vec2(238.0, 34.0), |ui| {
                        ui.set_min_width(238.0);
                        kit.line(ui, format!("{}. {}", n + 1, place(&yard)), BODY, TEXT, Weight::Medium);
                    });
                    let loads = yes(&stop["load"]);
                    let what = kit.say(match (theirs, loads) {
                        (true, _) => "rounds.trades_there",
                        (_, true) => "rounds.load",
                        (_, false) => "rounds.unload",
                    });
                    if press(ui, what, !theirs, 104.0) {
                        stop["load"] = json!(!loads);
                        stop["wait"] = Value::Null;
                    }
                    if press(ui, goods(kit, stop), !theirs, 170.0) {
                        (self.picking, self.search) = (Some(n), String::new());
                    }
                    if press(ui, wait(kit, stop), loads && !theirs, 170.0) {
                        let now = WAITS.iter().position(|w| *w == stop["wait"].as_u64()).unwrap_or(0);
                        stop["wait"] = json!(WAITS[(now + 1) % WAITS.len()]);
                    }
                    if !drives {
                        if press(ui, kit.say("rounds.up"), n > 0, 50.0) {
                            change = Some((n, Some(n - 1)));
                        }
                        if press(ui, kit.say("rounds.down"), n + 1 < count, 58.0) {
                            change = Some((n, Some(n + 1)));
                        }
                        if press(ui, kit.say("rounds.drop"), count > 1, 80.0) {
                            change = Some((n, None));
                        }
                    }
                });
            });
        }
        match change {
            Some((n, Some(to))) => self.stops.swap(n, to),
            Some((n, None)) => drop(self.stops.remove(n)),
            None => {}
        }
    }

    fn pick(&mut self, ui: &mut Ui, kit: &Kit, rounds: &Value, n: usize) {
        kit.heading(ui, &kit.words.with("rounds.plan.goods", &[("n", &(n + 1).to_string())]));
        let (place, _) = ui.allocate_exact_size(vec2(430.0, 34.0), Sense::hover());
        field(ui, kit, place, &mut self.search, "planner.search", 40);
        ui.add_space(4.0);
        let sought = self.search.trim().to_lowercase();
        let held = |i: &Value| list(&rounds["held"]).contains(i);
        let mut all: Vec<(bool, String, Value)> = list(&rounds["goods"])
            .iter()
            .map(|i| (!held(i), kit.words.name("item", text_of(i)), i.clone()))
            .filter(|(_, name, _)| name.to_lowercase().contains(&sought))
            .collect();
        // What lies in this yard comes first.
        all.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        if sought.is_empty() {
            all.insert(0, (false, goods(kit, &json!({"load": self.stops[n]["load"]})), Value::Null));
        }
        ui.horizontal_wrapped(|ui| {
            for (_, name, item) in all {
                let kind = if self.stops[n]["only"] == item { Kind::Chosen } else { Kind::Plain };
                if kit.button(ui, &name, kind, true, vec2(210.0, 34.0)).clicked() {
                    self.stops[n]["only"] = item;
                    self.picking = None;
                }
            }
        });
    }
}
