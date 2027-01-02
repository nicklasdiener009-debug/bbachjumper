//! The exhibition, beside the blueprints: what the own team shows others, and what other teams have opened. A plan
//! seen from above stands for each; walking round it is drawn by the engine.

use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Door, Next};
use egui::{pos2, vec2, Rect, Sense, Ui};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// So high is the plan of one exhibit.
const PLAN: f32 = 190.0;

#[derive(Default)]
pub struct Exhibit {
    shown: Value,
    near: Value,
    crest: bool,
}

impl Exhibit {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.shown = door.ask(&json!({"ask": "exhibits"}));
        self.near = door.ask(&json!({"ask": "exhibit_near"}));
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, mut room: Rect) -> Next {
        let mut next = Next::Stay;
        let all = list(&self.shown);
        let own = all.iter().find(|s| yes(&s["own"]));
        let left = cut_left(&mut room, 500.0);
        room.min.x += 28.0;

        let mut at = left.min;
        head(ui, kit, &mut at, "exhibit.yours");
        match own {
            None => line(ui, kit, &mut at, &kit.say("exhibit.none"), SOFT),
            Some(own) => {
                plan(ui, Rect::from_min_size(at, vec2(left.width() - 20.0, PLAN)), own);
                at.y += PLAN + 10.0;
                let open = yes(&own["open"]);
                let state = kit.say(if open { "exhibit.is_open" } else { "exhibit.is_closed" });
                line(ui, kit, &mut at, &state, TEXT);
                let words = kit.say(if open { "exhibit.close" } else { "exhibit.open" });
                let r = m::word_button(ui, kit, at, &words, m::ITEM, false, true);
                if r.clicked() {
                    next = Next::Wish(json!({"do": "exhibit_show", "open": !open, "crest": self.crest}));
                }
                let mark = kit.say(if self.crest { "exhibit.signed" } else { "exhibit.unsigned" });
                let signed = m::word_button(ui, kit, pos2(r.rect.right() + 24.0, at.y), &mark, m::ITEM, false, true);
                if signed.clicked() {
                    self.crest = !self.crest;
                    if open {
                        next = Next::Wish(json!({"do": "exhibit_show", "open": true, "crest": self.crest}));
                    }
                }
                let end = pos2(signed.rect.right() + 24.0, at.y);
                if m::word_button(ui, kit, end, &kit.say("exhibit.end"), m::ITEM, false, true).clicked() {
                    next = Next::Wish(json!({"do": "exhibit_end"}));
                }
                at.y += 40.0;
            }
        }

        // What stands round the player, to be shown instead.
        let near = list(&self.near);
        let mut kinds = BTreeMap::<&str, usize>::new();
        for one in near {
            *kinds.entry(text_of(&one["id"])).or_default() += 1;
        }
        let words: Vec<String> =
            kinds.iter().map(|(id, n)| format!("{n} × {}", kit.words.name("machine", id))).collect();
        let what = match words.is_empty() {
            true => kit.say("exhibit.nothing_near"),
            false => kit.words.with("exhibit.near", &[("list", &words.join(", "))]),
        };
        let on = m::wrapped(ui.painter(), at, left.width() - 20.0, &what, BODY, SOFT, Weight::Regular, false);
        at.y += on.height() + 10.0;
        if let Some(first) = near.first() {
            let r = m::word_button(ui, kit, at, &kit.say("exhibit.take"), m::ITEM, false, true);
            if r.clicked() {
                let entities: Vec<&Value> = near.iter().map(|one| &one["entity"]).collect();
                next = Next::Wish(json!({"do": "exhibit_pick", "entities": entities, "detail": first["entity"]}));
            }
        }

        let mut at = room.min;
        head(ui, kit, &mut at, "exhibit.others");
        let others: Vec<&Value> = all.iter().filter(|s| !yes(&s["own"])).collect();
        if others.is_empty() {
            line(ui, kit, &mut at, &kit.say("exhibit.no_others"), SOFT);
        }
        inside(ui, Rect::from_min_max(at, room.max), "exhibits", |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                for other in others {
                    let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, PLAN), Sense::hover());
                    plan(ui, on, other);
                    let whose = match other["crest"].as_u64() {
                        Some(n) => kit.words.with("exhibit.by_mark", &[("n", &n.to_string())]),
                        None => kit.say("exhibit.by_nobody"),
                    };
                    kit.text(ui, whose, BODY, SOFT, Weight::Regular);
                    ui.add_space(10.0);
                }
            });
        });
        next
    }
}

fn head(ui: &Ui, kit: &Kit, at: &mut egui::Pos2, key: &str) {
    m::words(ui.painter(), *at, egui::Align::Min, &kit.say(key), m::ITEM, m::BONE, Weight::Title, false);
    at.y += 34.0;
}

fn line(ui: &Ui, kit: &Kit, at: &mut egui::Pos2, words: &str, colour: egui::Color32) {
    let _ = kit;
    m::words(ui.painter(), *at, egui::Align::Min, words, BODY, colour, Weight::Regular, false);
    at.y += 28.0;
}

/// The pieces seen from above, to scale, the one the maker wants looked at in the colour of what is chosen.
fn plan(ui: &Ui, on: Rect, exhibit: &Value) {
    let p = ui.painter();
    p.rect_filled(on, 0.0, m::shade(0.5));
    let places = |piece: &Value| -> Vec<(f64, f64)> {
        let one = |at: &Value| (num(&at[0]), num(&at[2]));
        match piece["points"].as_array() {
            Some(points) => points.iter().map(one).collect(),
            None => vec![one(&piece["at"])],
        }
    };
    let pieces = list(&exhibit["pieces"]);
    let all: Vec<(f64, f64)> = pieces.iter().flat_map(places).collect();
    let far = all.iter().fold((1.0_f64, 1.0_f64), |a, b| (a.0.max(b.0), a.1.max(b.1)));
    let room = on.shrink(16.0);
    let scale = (f64::from(room.width()) / far.0).min(f64::from(room.height()) / far.1).min(0.03);
    let to = |at: (f64, f64)| {
        // North is up.
        pos2(room.left() + (at.0 * scale) as f32, room.bottom() - (at.1 * scale) as f32)
    };
    let detail = exhibit["detail"].as_u64();
    for (n, piece) in pieces.iter().enumerate() {
        let colour = if detail == Some(n as u64) { HEAD } else { m::BONE };
        let spots: Vec<egui::Pos2> = places(piece).into_iter().map(to).collect();
        if piece["points"].is_array() {
            p.add(egui::Shape::line(spots, egui::Stroke::new(2.0, colour)));
        } else if let Some(&spot) = spots.first() {
            p.rect_filled(Rect::from_center_size(spot, vec2(9.0, 9.0)), 1.0, colour);
        }
    }
}
