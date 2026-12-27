//! The whole factory of the team on one page, as the server knows it, also what is out of sight:
//! what is short, and what stands still, why, and where that begins.

use super::{glance, ground};
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Door, Next};
use egui::{pos2, vec2, Align, Color32, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

const ICON: f32 = 44.0;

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
        let w = kit.window(ui, &kit.say("overview.title"), vec2(1212.0, 720.0));
        let next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        if self.all.is_null() {
            let words = kit.say("overview.asking");
            m::words(ui.painter(), room.min, Align::Min, &words, m::SENTENCE, m::DIM, Weight::Regular, false);
            return next;
        }
        let machines = num(&self.all["machines"]);
        if machines < 1.0 {
            let steps = [1, 2, 3].map(|n| kit.say(&format!("overview.how.{n}")));
            let what = kit.say("overview.none");
            ground::nothing_yet(kit, ui.painter(), w.room, "machine.horse_mill", &what, &steps);
            return next;
        }
        // All machines on one line, a tick each, and chalk as far as they run.
        let head = cut_top(&mut room, 72.0);
        let working = num(&self.all["working"]);
        let count = |n: f64| kit.words.number(n, 0);
        let sum = kit.words.with("overview.running", &[("working", &count(working)), ("all", &count(machines))]);
        let p = ui.painter();
        m::words(p, head.min, Align::Min, &sum, m::NAME, m::BONE, Weight::Fell, false);
        let from = head.min + vec2(0.0, 48.0);
        let long = head.width().min(540.0);
        // So many that the ticks would run together: then the line has its two ends only.
        let parts = if machines <= 90.0 { machines as usize } else { 1 };
        m::rule(p, from, long, parts, 6.0, 0.55, false);
        let run = long * (working / machines) as f32;
        m::chalk(kit, p, from, from + vec2(run, 0.0), m::STROKE, 1.0);

        let wide = (room.width() * 0.42).floor();
        let mut left = cut_left(&mut room, wide);
        left.max.x -= 28.0;
        room.min.x += 14.0;
        self.short(ui, kit, left);
        self.stuck(ui, kit, room);
        next
    }

    fn short(&self, ui: &mut Ui, kit: &Kit, mut place: Rect) {
        let count = |v: &Value| kit.words.number(num(v), 0);
        let short = list(&self.all["short"]);
        head(ui, &mut place, &kit.say("overview.short"));
        scrolled(ui, place, "short", |ui| {
            if short.is_empty() {
                kit.text(ui, kit.say("overview.nothing_short"), m::SENTENCE, m::DIM, Weight::Regular);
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

    fn stuck(&self, ui: &mut Ui, kit: &Kit, mut place: Rect) {
        let stuck = list(&self.all["stuck"]);
        head(ui, &mut place, &kit.say("notebook.roots"));
        scrolled(ui, place, "stuck", |ui| {
            if stuck.is_empty() {
                kit.text(ui, kit.say("overview.nothing_stuck"), m::SENTENCE, m::DIM, Weight::Regular);
            }
            for one in stuck {
                let mut lines = vec![glance::state(kit, one), glance::beginning(kit, one)];
                if num(&one["others"]) >= 1.0 {
                    let others = kit.words.number(num(&one["others"]), 0);
                    lines.push(kit.words.with("overview.holds", &[("n", &others)]));
                }
                lines.retain(|l| !l.is_empty());
                let icon = format!("{}.{}", text_of(&one["kind"]), text_of(&one["id"]));
                row(ui, kit, &icon, &glance::placed(kit, one), &lines);
            }
        });
    }
}

/// The name of a column on its line. Takes its room from the top of `place`.
fn head(ui: &Ui, place: &mut Rect, name: &str) {
    let top = cut_top(place, 34.0);
    let p = ui.painter();
    m::fitted(p, top.min, top.width(), name, m::ITEM, m::BONE, Weight::Fell);
    let y = top.top() + 30.0;
    m::rule(p, pos2(top.left(), y), top.width(), 1, 5.0, 0.55, false);
}

/// A picture, a name, what there is to say about it, and a fine line to the next.
fn row(ui: &mut Ui, kit: &Kit, icon: &str, name: &str, lines: &[String]) {
    let top = ui.cursor().min;
    let wide = ui.available_width() - 14.0;
    ui.horizontal_top(|ui| {
        let (on, r) = ui.allocate_exact_size(Vec2::splat(ICON), Sense::hover());
        kit.draw_icon(ui.painter(), icon, on, Color32::WHITE);
        kit.speak(&r, name, true);
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - 14.0).max(80.0));
            ui.spacing_mut().item_spacing.y = 1.0;
            kit.text(ui, name, m::ITEM, m::BONE, Weight::Fell);
            for (n, line) in lines.iter().enumerate() {
                let colour = if n == 0 { m::DIM } else { m::FAINT };
                kit.text(ui, line, m::SENTENCE, colour, Weight::Regular);
            }
        });
    });
    // Never lower than its picture.
    let low = ui.cursor().min.y - top.y;
    ui.add_space((ICON - low).max(0.0) + 6.0);
    let y = ui.cursor().min.y;
    m::line(ui.painter(), pos2(top.x, y), pos2(top.x + wide, y), 1.0, m::faded(m::BONE, 0.2), false);
    ui.add_space(8.0);
}
