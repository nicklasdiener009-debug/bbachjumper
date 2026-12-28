//! A Blending Vat: the own flasks, what the vat mixes, the team's recipe book and a new recipe.

use crate::kit::*;
use crate::look::*;
use crate::Next;
use egui::{vec2, Rect, Ui};
use serde_json::{json, Value};

/// What the player is putting together: a component number for each socket, 0 for none.
#[derive(Default)]
pub struct Draft {
    pub parts: Vec<u64>,
}

fn part_names(kit: &Kit, parts: &Value) -> String {
    let named = list(parts).iter().map(text_of).filter(|id| !id.is_empty());
    named.map(|id| kit.say(&format!("vat.part.{id}"))).collect::<Vec<_>>().join(", ")
}

fn press(ui: &mut Ui, kit: &Kit, words: &str, kind: Kind, on: bool) -> bool {
    kit.button(ui, words, kind, on, vec2(190.0, 30.0)).clicked()
}

/// Returns the wish, and whether to go back to the chest.
pub fn show(ui: &mut Ui, kit: &Kit, entity: u64, vat: &Value, draft: &mut Draft) -> (Next, bool) {
    let w = kit.window(ui, &kit.say("vat.title"), vec2(940.0, 640.0));
    let mut next = if w.closed { Next::Close } else { Next::Stay };
    let mut room = w.room;
    let head = cut_top(&mut room, 42.0);
    let back = Rect::from_min_size(head.min, vec2(96.0, 34.0));
    let left = kit.button_at(ui, back, &kit.say("machine.back"), Kind::Plain, true).clicked();
    let sockets = list(&vat["sockets"]);
    draft.parts.resize(sockets.len(), 0);

    scrolled(ui, room, "vat", |ui| {
        kit.text(ui, kit.say("vat.about"), BODY, TEXT, Weight::Regular);

        kit.heading(ui, &kit.say("vat.mine"));
        for flask in list(&vat["flasks"]) {
            ui.horizontal(|ui| {
                let left = kit.words.number(num(&flask["left"]), 0);
                kit.text(ui, format!("{left} × {}", part_names(kit, &flask["parts"])), BODY, TEXT, Weight::Medium);
                let chosen = yes(&flask["chosen"]);
                let words = kit.say(if chosen { "vat.chosen" } else { "vat.choose" });
                if press(ui, kit, &words, Kind::Plain, !chosen) {
                    next = Next::Wish(json!({"do": "brew_pick", "tag": flask["tag"]}));
                }
            });
        }

        kit.heading(ui, &kit.say("vat.holds"));
        let made = num(&vat["made"]);
        let ready = [("n", kit.words.number(made, 0))];
        kit.text(ui, kit.words.with("vat.ready", &[("n", &ready[0].1)]), BODY, TEXT, Weight::Regular);
        let amount = made.min(num(&vat["most"]));
        if press(ui, kit, &kit.say("vat.fill"), Kind::Plain, amount > 0.0) {
            next = Next::Wish(json!({"do": "brew_fill", "entity": entity, "amount": amount as u64}));
        }

        kit.heading(ui, &kit.say("vat.book"));
        for recipe in list(&vat["book"]) {
            let line = format!("{}: {}", text_of(&recipe["name"]), part_names(kit, &recipe["parts"]));
            kit.text(ui, line, BODY, TEXT, Weight::Medium);
            ui.horizontal(|ui| {
                let mixing = vat["page"] == recipe["page"];
                let words = kit.say(if mixing { "vat.mixing" } else { "vat.mix" });
                if press(ui, kit, &words, Kind::Plain, !mixing) {
                    next = Next::Wish(json!({"do": "brew_set", "entity": entity, "page": recipe["page"]}));
                }
                if press(ui, kit, &kit.say("vat.tear"), Kind::Plain, true) {
                    next = Next::Wish(json!({"do": "brew_tear", "page": recipe["page"]}));
                }
            });
        }

        kit.heading(ui, &kit.say("vat.new"));
        let mut complete = true;
        for (n, socket) in sockets.iter().enumerate() {
            kit.text(ui, kit.say(&format!("vat.socket.{}", text_of(&socket["socket"]))), SMALL, SOFT, Weight::Medium);
            ui.horizontal_wrapped(|ui| {
                for choice in list(&socket["choices"]) {
                    let number = num(&choice["number"]) as u64;
                    let picked = draft.parts[n] == number;
                    let words = kit.say(&format!("vat.part.{}", text_of(&choice["id"])));
                    let kind = if picked { Kind::Main } else { Kind::Plain };
                    if press(ui, kit, &words, kind, true) {
                        draft.parts[n] = if picked { 0 } else { number };
                    }
                }
            });
            complete &= draft.parts[n] > 0 || !yes(&socket["needed"]);
        }
        for reaction in list(&vat["reactions"]) {
            let words = kit.say(&format!("vat.reaction.{}", text_of(reaction)));
            kit.text(ui, words, BODY, TEXT, Weight::Medium);
        }
        let cost: Vec<String> = list(&vat["cost"])
            .iter()
            .map(|c| format!("{} {}", kit.words.number(num(&c["n"]), 0), kit.words.name("item", text_of(&c["item"]))))
            .collect();
        kit.text(ui, kit.words.with("vat.costs", &[("goods", &cost.join(", "))]), SMALL, SOFT, Weight::Regular);
        if press(ui, kit, &kit.say("vat.write"), Kind::Main, complete) {
            let first = list(&sockets.first().map_or(Value::Null, |s| s["choices"].clone()))
                .iter()
                .find(|c| num(&c["number"]) as u64 == draft.parts[0])
                .map_or(String::new(), |c| kit.say(&format!("vat.part.{}", text_of(&c["id"]))));
            next = Next::Wish(json!({"do": "brew_write", "name": first, "parts": draft.parts}));
        }
    });
    (next, left)
}
