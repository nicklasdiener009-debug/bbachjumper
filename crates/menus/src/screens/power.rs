//! The force of one shaft network at a look: how it does, what helps, and everything that hangs on it.

use super::glance;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Next, Screen};
use egui::{pos2, vec2, Align, Sense, Ui};
use serde_json::Value;

/// `net` is the answer to `network`. Says too whether the player wants back to what they came from.
pub fn show(ui: &mut Ui, kit: &Kit, net: &Value) -> (Next, bool) {
    let w = kit.window(ui, &kit.say("power.title"), vec2(900.0, 650.0));
    let mut next = if w.closed { Next::Close } else { Next::Stay };
    let mut room = w.room;
    let head = cut_top(&mut room, 34.0);
    let words = kit.say("power.back");
    let back = m::word_button(ui, kit, pos2(head.left(), head.top()), &words, m::ITEM, false, true).clicked();
    scrolled(ui, room, "power", |ui| {
        next = body(ui, kit, net, std::mem::replace(&mut next, Next::Stay));
    });
    (next, back)
}

fn body(ui: &mut Ui, kit: &Kit, net: &Value, mut next: Next) -> Next {
    let state = text_of(&net["state"]);
    if matches!(state, "" | "none") {
        kit.text(ui, kit.say("power.none"), m::SENTENCE, m::BONE, Weight::Medium);
        return next;
    }
    let ink = if matches!(state, "broken" | "still" | "short" | "slips") { BAD } else { m::BONE };
    kit.text(ui, kit.say(&format!("power.state.{state}")), m::NAME, ink, Weight::Title);
    for line in help(kit, net) {
        kit.text(ui, line, m::SENTENCE, m::BONE, Weight::Medium);
        ui.add_space(4.0);
    }
    if let (true, Some(newest)) = (matches!(state, "broken" | "short"), Some(&net["newest"]).filter(|n| n.is_object()))
    {
        let words = kit.words.with("power.newest", &[("name", &named(kit, newest))]);
        next = link(ui, kit, newest, &words, next);
    }
    ui.add_space(12.0);

    kit.heading(ui, &kit.say("power.force"));
    let force = |kw: f64| kit.words.force(kw.abs());
    let mut rows = vec![("power.made", num(&net["made_kw"]))];
    if num(&net["stored_kw"]) > 0.0 {
        rows.push(("power.stored", num(&net["stored_kw"])));
    }
    rows.extend([("power.asked", num(&net["asked_kw"])), ("power.most", num(&net["most_kw"]))]);
    rows.extend([("power.free", num(&net["free_kw"])), ("power.free_at_most", num(&net["free_at_most_kw"]))]);
    for (key, kw) in rows {
        let (key, ink) = if kw < 0.0 { (format!("{key}.lacks"), BAD) } else { (key.to_owned(), m::DIM) };
        row(ui, kit, &kit.say(&key), &force(kw), ink);
    }
    if num(&net["most_charge_kj"]) > 0.0 {
        let amount = |key: &str| kit.words.number(num(&net[key]), 0);
        let gaps = [("now", amount("charge_kj")), ("most", amount("most_charge_kj"))];
        let gaps = gaps.each_ref().map(|(k, v)| (*k, v.as_str()));
        kit.text(ui, kit.words.with("power.charge", &gaps), m::SENTENCE, m::DIM, Weight::Regular);
        if let Some(s) = net["charge_s"].as_f64() {
            let words = kit.words.with("power.charge_lasts", &[("time", &time(kit, s))]);
            kit.text(ui, words, m::SENTENCE, m::DIM, Weight::Regular);
        }
    }
    if let Some(s) = net["fuel_s"].as_f64() {
        let words = kit.words.with("power.fuel", &[("time", &time(kit, s))]);
        kit.text(ui, words, m::SENTENCE, m::BONE, Weight::Medium);
    }
    ui.add_space(12.0);

    let all = num(&net["all_drives"]);
    if all > 0.0 {
        kit.heading(ui, &kit.say("power.drives"));
        for drive in list(&net["drives"]) {
            let force = |key: &str| kit.words.force(num(&drive[key]));
            let gaps = [("now", force("gives_kw")), ("all", force("could_kw"))];
            let gaps = gaps.each_ref().map(|(k, v)| (*k, v.as_str()));
            let mut words = format!("{}: {}", named(kit, drive), kit.words.with("power.gives", &gaps));
            // Water and wind burn nothing and say nothing of fuel.
            if num(&drive["fire_pct"]) > 0.0 {
                let pct = kit.words.number(num(&drive["fire_pct"]), 0);
                words = format!("{words}, {}", kit.words.with("power.fire", &[("n", &pct)]));
            }
            if let Some(s) = drive["lasts_s"].as_f64() {
                words = format!("{words}, {}", kit.words.with("power.lasts", &[("time", &time(kit, s))]));
            }
            next = link(ui, kit, drive, &words, next);
        }
        more(ui, kit, all, list(&net["drives"]).len());
        ui.add_space(12.0);
    }
    let all = num(&net["all_loads"]);
    if all > 0.0 {
        kit.heading(ui, &kit.say("power.machines"));
        let working = num(&net["working"]);
        let gaps =
            [("all", all), ("working", working), ("idle", all - working)].map(|(k, n)| (k, kit.words.number(n, 0)));
        let gaps = gaps.each_ref().map(|(k, v)| (*k, v.as_str()));
        kit.text(ui, kit.words.with("power.count", &gaps), m::SENTENCE, m::DIM, Weight::Regular);
        for load in list(&net["loads"]) {
            let force = |key: &str| kit.words.force(num(&load[key]));
            let gaps = [("now", force("asks_kw")), ("all", force("most_kw"))];
            let gaps = gaps.each_ref().map(|(k, v)| (*k, v.as_str()));
            let words = format!("{}: {}", named(kit, load), kit.words.with("power.asks", &gaps));
            next = link(ui, kit, load, &words, next);
        }
        more(ui, kit, all, list(&net["loads"]).len());
        ui.add_space(12.0);
    }
    if !list(&net["open"]).is_empty() {
        kit.heading(ui, &kit.say("power.open"));
        for clutch in list(&net["open"]) {
            next = link(ui, kit, clutch, &named(kit, clutch), next);
        }
    }
    next
}

/// What to do about the state it is in, in the order in which it is done.
fn help(kit: &Kit, net: &Value) -> Vec<String> {
    let state = text_of(&net["state"]);
    let mut lines = vec![];
    match state {
        "broken" => {
            lines.push(kit.say("power.help.broken.less"));
            lines.push(kit.say("power.help.broken.pin"));
        }
        "short" => {
            lines.push(kit.say("power.help.short"));
            let left = num(&net["breaks_after_s"]) - num(&net["strained_s"]);
            if num(&net["strained_s"]) > 0.0 && left > 0.0 {
                lines.push(kit.words.with("power.breaks_in", &[("time", &time(kit, left))]));
            }
        }
        "slips" => {
            let slip = &net["slip"];
            let force = |key: &str| kit.words.force(num(&slip[key]));
            let gaps = [("needs", force("needs_kw")), ("carries", force("carries_kw")), ("name", named(kit, slip))];
            let gaps = gaps.each_ref().map(|(k, v)| (*k, v.as_str()));
            lines.push(kit.words.with("power.help.slips", &gaps));
        }
        "still" => lines.push(kit.say("power.help.still")),
        "tight" => {
            let lacks = kit.words.force(num(&net["free_at_most_kw"]).abs());
            lines.push(kit.words.with("power.help.tight", &[("kw", &lacks)]));
        }
        _ => {}
    }
    lines
}

/// The name of what hangs on the shafts, with the way there. Only its number is known of what is out of sight.
fn named(kit: &Kit, thing: &Value) -> String {
    if text_of(&thing["id"]).is_empty() {
        return kit.say("power.far");
    }
    glance::placed(kit, thing)
}

/// A line that turns to the thing when it is pressed. What is out of sight can only be read.
fn link(ui: &mut Ui, kit: &Kit, thing: &Value, words: &str, next: Next) -> Next {
    let seen = !text_of(&thing["id"]).is_empty();
    let sense = if seen { Sense::click() } else { Sense::hover() };
    let (on, r) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 26.0), sense);
    let near = seen && (r.hovered() || r.has_focus());
    let ink = if near { m::BONE } else { m::DIM };
    m::fitted(ui.painter(), pos2(on.left(), on.top() + 4.0), on.width(), words, m::SENTENCE, ink, Weight::Medium);
    kit.speak(&r, words, true);
    match thing["entity"].as_u64() {
        Some(e) if r.clicked() => Next::Open(Screen::Machine(e)),
        _ => next,
    }
}

fn row(ui: &mut Ui, kit: &Kit, name: &str, amount: &str, ink: egui::Color32) {
    let (on, r) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 24.0), Sense::hover());
    let p = ui.painter();
    m::words(p, pos2(on.left(), on.top() + 3.0), Align::Min, name, m::SENTENCE, ink, Weight::Medium, false);
    let at = pos2(on.left() + 330.0, on.top() + 3.0);
    m::words(p, at, Align::Max, amount, m::SENTENCE, m::BONE, Weight::Title, false);
    kit.speak(&r, &format!("{name}: {amount}"), true);
}

/// So many more than are listed.
fn more(ui: &mut Ui, kit: &Kit, all: f64, shown: usize) {
    let rest = all - shown as f64;
    if rest > 0.0 {
        let words = kit.words.with("power.more", &[("n", &kit.words.number(rest, 0))]);
        kit.text(ui, words, m::SENTENCE, m::DIM, Weight::Regular);
    }
}

/// Seconds in the largest unit that still says something.
fn time(kit: &Kit, seconds: f64) -> String {
    let (key, n) = match seconds {
        s if s < 90.0 => ("power.seconds", s),
        s if s < 5400.0 => ("power.minutes", s / 60.0),
        s => ("power.hours", s / 3600.0),
    };
    kit.words.with(key, &[("n", &kit.words.number(n.floor(), 0))])
}
