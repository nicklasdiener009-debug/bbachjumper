//! The whole factory of the team on one page, as the server knows it, also what is out of sight:
//! what is short, and what stands still, why, and where that begins.

use super::glance;
use crate::kit::*;
use crate::look::*;
use crate::{Door, Next};
use egui::{vec2, Color32, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

const ICON: f32 = 32.0;

#[derive(Default)]
pub struct Overview {
    /// Null until the server has answered.
    all: Value,
}

impl Overview {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.all = door.ask(&json!({"ask": "overview"}));
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("overview.title"), vec2(1080.0, 664.0));
        let mut room = w.room;
        let count = |v: &Value| kit.words.number(num(v), 0);
        let head = cut_top(&mut room, 34.0);
        let sum = if self.all.is_null() {
            kit.say("overview.asking")
        } else if num(&self.all["machines"]) < 1.0 {
            kit.say("notebook.no_machines")
        } else {
            let (working, all) = (count(&self.all["working"]), count(&self.all["machines"]));
            kit.words.with("overview.running", &[("working", &working), ("all", &all)])
        };
        inside(ui, head, "sum", |ui| kit.text(ui, sum, BODY, TEXT, Weight::Bold));
        if num(&self.all["machines"]) >= 1.0 {
            let mut left = cut_left(&mut room, 400.0);
            left.max.x -= 20.0;
            self.short(ui, kit, left);
            self.stuck(ui, kit, room);
        }
        if w.closed {
            Next::Close
        } else {
            Next::Stay
        }
    }

    fn short(&self, ui: &mut Ui, kit: &Kit, place: Rect) {
        let count = |v: &Value| kit.words.number(num(v), 0);
        let short = list(&self.all["short"]);
        scrolled(ui, place, "short", |ui| {
            kit.heading(ui, &kit.say("overview.short"));
            if short.is_empty() {
                kit.text(ui, kit.say("overview.nothing_short"), BODY, SOFT, Weight::Regular);
            }
            for s in short {
                let item = text_of(&s["item"]);
                let about = [("n", count(&s["waiting"])), ("stored", count(&s["stored"]))];
                let about = about.each_ref().map(|(k, v)| (*k, v.as_str()));
                let lines = [
                    kit.words.with("overview.waiting", &about),
                    kit.words.with("overview.from", &[("place", &glance::placed(kit, &s["from"]))]),
                ];
                row(ui, kit, &format!("item.{item}"), &kit.words.name("item", item), &lines);
            }
        });
    }

    fn stuck(&self, ui: &mut Ui, kit: &Kit, place: Rect) {
        let stuck = list(&self.all["stuck"]);
        scrolled(ui, place, "stuck", |ui| {
            kit.heading(ui, &kit.say("notebook.roots"));
            if stuck.is_empty() {
                kit.text(ui, kit.say("overview.nothing_stuck"), BODY, SOFT, Weight::Regular);
            }
            for one in stuck {
                let mut lines = vec![glance::state(kit, one), glance::beginning(kit, one)];
                if num(&one["others"]) >= 1.0 {
                    let others = kit.words.number(num(&one["others"]), 0);
                    lines.push(kit.words.with("overview.holds", &[("n", &others)]));
                }
                lines.retain(|l| !l.is_empty());
                row(ui, kit, "ui.warning", &glance::placed(kit, one), &lines);
            }
        });
    }
}

/// A picture, a name, and what there is to say about it.
fn row(ui: &mut Ui, kit: &Kit, icon: &str, name: &str, lines: &[String]) {
    let top = ui.cursor().min;
    ui.horizontal_top(|ui| {
        let (on, r) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
        kit.draw_icon(ui.painter(), icon, on, Color32::WHITE);
        kit.speak(&r, name, true);
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - 14.0).max(80.0));
            ui.spacing_mut().item_spacing.y = 1.0;
            kit.text(ui, name, BODY, HEAD, Weight::Bold);
            for (n, line) in lines.iter().enumerate() {
                kit.text(ui, line, BODY, if n == 0 { BAD } else { TEXT }, Weight::Regular);
            }
        });
    });
    // Never lower than its picture.
    let low = ui.cursor().min.y - top.y;
    ui.add_space((ICON - low).max(0.0) + 8.0);
}
