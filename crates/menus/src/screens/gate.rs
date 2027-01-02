//! The Expedition Gate: what goes along, who is ready, and setting off.

use crate::kit::*;
use crate::look::*;
use crate::Next;
use egui::{vec2, Color32, Sense, Ui};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// `carried` is the whole bag: all of it goes along.
pub fn show(ui: &mut Ui, kit: &Kit, gate: &Value, carried: &BTreeMap<String, f64>) -> Next {
    let w = kit.window(ui, &kit.words.name("machine", "expedition_gate"), vec2(940.0, 640.0));
    let mut next = if w.closed { Next::Close } else { Next::Stay };
    let mut room = w.room;
    let foot = cut_bottom(&mut room, 44.0);
    let ready = yes(&gate["ready"]);
    let (key, kind) = if ready { ("machine.gate.wait", Kind::Plain) } else { ("machine.gate.ready", Kind::Main) };
    let at = egui::Rect::from_min_size(foot.right_top() - vec2(260.0, 0.0), vec2(260.0, 38.0));
    if kit.button_at(ui, at, &kit.say(key), kind, ready || gate["why"] != "no_land").clicked() {
        next = Next::Wish(json!({"do": "set_off", "on": !ready}));
    }
    scrolled(ui, room, "gate", |ui| {
        kit.text(ui, kit.say("machine.gate.risk"), BODY, TEXT, Weight::Regular);
        if let Some(maps) = gate["destinations"].as_array() {
            ui.horizontal_wrapped(|ui| {
                for (i, map) in maps.iter().enumerate() {
                    let label = match text_of(map) {
                        "sunken_abbey" => kit.say("machine.gate.sunken_abbey"),
                        "abbey" => kit.say("machine.gate.abbey"),
                        "kings_road" => kit.say("machine.gate.kings_road"),
                        "salt_mine" => kit.say("machine.gate.salt_mine"),
                        other => other.to_string(),
                    };
                    let selected = gate["selected"] == i;
                    let kind = if selected { Kind::Chosen } else { Kind::Plain };
                    if kit.button(ui, &label, kind, true, vec2(207.0, 40.0)).clicked() && !selected {
                        next = Next::Wish(json!({"do":"destination", "index":i}));
                    }
                }
            });
        }
        let kinds = list(&gate["kinds"]);
        if !kinds.is_empty() {
            kit.text(ui, kit.say("machine.gate.commission"), BODY, TEXT, Weight::Regular);
            ui.horizontal_wrapped(|ui| {
                for (n, kind) in kinds.iter().enumerate().map(|(i, kind)| (i + 1, text_of(kind))) {
                    let chosen = gate["wants"] == n;
                    let look = if chosen { Kind::Chosen } else { Kind::Plain };
                    let words = kit.say(&format!("machine.gate.commission.{kind}"));
                    if kit.button(ui, &words, look, true, vec2(207.0, 34.0)).clicked() {
                        next = Next::Wish(json!({"do": "commission", "kind": if chosen { 0 } else { n }}));
                    }
                }
            });
            let known: Vec<&str> = list(&gate["known"]).iter().map(text_of).collect();
            if !known.is_empty() {
                let places = known.join(", ");
                let words = kit.words.with("machine.gate.known", &[("places", &places)]);
                kit.text(ui, words, BODY, SOFT, Weight::Regular);
            }
        }
        if yes(&gate["open"]) {
            kit.text(ui, kit.say("machine.gate.open"), BODY, TEXT, Weight::Medium);
        }
        let why = text_of(&gate["why"]);
        if !why.is_empty() {
            kit.text(ui, kit.say(&format!("machine.gate.why.{why}")), BODY, BAD, Weight::Medium);
        }
        let others = num(&gate["others_ready"]);
        if others > 0.0 {
            let n = kit.words.number(others, 0);
            kit.text(ui, kit.words.with("machine.gate.others", &[("n", &n)]), BODY, TEXT, Weight::Regular);
        }
        kit.heading(ui, &kit.say("machine.gate.bag"));
        if carried.is_empty() {
            kit.text(ui, kit.say("machine.gate.empty"), BODY, SOFT, Weight::Regular);
        }
        for (item, amount) in carried {
            ui.horizontal(|ui| {
                let (icon, _) = ui.allocate_exact_size(egui::Vec2::splat(28.0), Sense::hover());
                kit.draw_icon(ui.painter(), &format!("item.{item}"), icon, Color32::WHITE);
                let n = kit.words.number(*amount, 0);
                let words = format!("{n} × {}", kit.words.name("item", item));
                kit.text(ui, words, BODY, TEXT, Weight::Regular);
            });
        }
    });
    next
}
