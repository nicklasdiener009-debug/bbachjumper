//! Liquid would be lost: a thing is taken down or given another recipe only after the player's yes.

use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Door, Next};
use egui::{pos2, vec2, Align2, Rect, Sense, Ui};
use serde_json::{json, Value};

pub struct Asked {
    /// The wish that was refused, now with the yes.
    wish: Value,
    /// Of each liquid what would be lost, and what joined tanks would take. Null until asked.
    lost: Value,
}

impl Asked {
    pub fn new(mut wish: Value) -> Self {
        wish["spill"] = json!(true);
        Self { wish, lost: Value::Null }
    }

    pub fn refresh(&mut self, door: &dyn Door) {
        if self.lost.is_null() {
            self.lost = door.ask(&json!({"ask": "at_risk", "entity": self.wish["entity"]}));
        }
    }

    /// `Next::Wish` for yes, `Next::Close` for no.
    pub fn show(&self, ui: &mut Ui, kit: &Kit) -> Next {
        let mut next = Next::Stay;
        egui::Modal::new(egui::Id::unique("spill")).frame(egui::Frame::NONE).backdrop_color(m::shade(0.82)).show(
            ui.ctx(),
            |ui| {
                let rows = list(&self.lost);
                let (on, _) = ui.allocate_exact_size(vec2(520.0, 180.0 + 26.0 * rows.len() as f32), Sense::hover());
                let p = ui.painter();
                p.rect_filled(on, 0.0, m::shade(0.96));
                let mut at = pos2(on.center().x, on.top() + 44.0);
                kit.write(p, at, Align2::CENTER_CENTER, &kit.say("spill.title"), m::PLACE, HEAD, Weight::Title);
                for row in rows {
                    at.y += 30.0;
                    let item = kit.words.name("item", text_of(&row["item"]));
                    let litres = |v: &Value| kit.words.number(num(v), 0);
                    let (lost, kept) = (litres(&row["lost"]), litres(&row["kept"]));
                    let key = if num(&row["kept"]) > 0.0 { "spill.some" } else { "spill.all" };
                    let line = kit.words.with(key, &[("item", &item), ("lost", &lost), ("kept", &kept)]);
                    kit.write(p, at, Align2::CENTER_CENTER, &line, BODY, BAD, Weight::Regular);
                }
                let middle = pos2(on.center().x, on.bottom() - 44.0);
                let keep = Rect::from_center_size(middle - vec2(110.0, 0.0), vec2(200.0, 40.0));
                if kit.button_at(ui, keep, &kit.say("spill.keep"), Kind::Main, true).clicked() {
                    next = Next::Close;
                }
                let go = Rect::from_center_size(middle + vec2(110.0, 0.0), vec2(200.0, 40.0));
                if kit.button_at(ui, go, &kit.say("spill.pour"), Kind::Plain, true).clicked() {
                    next = Next::Wish(self.wish.clone());
                }
            },
        );
        next
    }
}
