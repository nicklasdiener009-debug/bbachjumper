//! The recipe book: any thing there is, what makes it and what it goes into.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::Door;
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

const LIST: f32 = 300.0;
const ROW: f32 = 34.0;
const WAY: f32 = 74.0;

#[derive(Default)]
pub struct Book {
    search: String,
    items: Value,
    item: String,
    about: Value,
    /// What `about` answers.
    asked: String,
}

impl Book {
    pub fn refresh(&mut self, door: &dyn Door) {
        if self.items.is_null() {
            self.items = door.ask(&json!({"ask": "book"}))["items"].take();
        }
        if self.item.is_empty() {
            self.item = text_of(&self.items[0]).to_owned();
        }
        if self.asked != self.item {
            self.about = door.ask(&json!({"ask": "book", "item": self.item}));
            self.asked = self.item.clone();
        }
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, mut room: Rect) {
        let mut left = cut_left(&mut room, LIST);
        room.min.x += 18.0;
        let field = cut_top(&mut left, 34.0);
        kit.look.plate(ui.painter(), "field", field);
        fine::lens(ui.painter(), field.left_center() + vec2(18.0, 0.0));
        if self.search.is_empty() {
            let at = field.left_center() + vec2(36.0, 0.0);
            let hint = kit.say("book.search");
            kit.write(ui.painter(), at, Align2::LEFT_CENTER, &hint, BODY, SOFT, Weight::Regular);
        }
        let edit = egui::TextEdit::singleline(&mut self.search)
            .font(Weight::Regular.font(BODY))
            .text_color(TEXT)
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER);
        let inside = Rect::from_min_max(field.min + vec2(34.0, 4.0), field.max - vec2(8.0, 4.0));
        ui.put(inside, edit.desired_width(inside.width()));
        left.min.y += 8.0;

        let words = self.search.trim().to_lowercase();
        let found: Vec<&str> = list(&self.items)
            .iter()
            .map(text_of)
            .filter(|id| words.is_empty() || kit.words.name("item", id).to_lowercase().contains(&words))
            .collect();
        let mut go = None;
        scrolled(ui, left, "book list", |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // Only the rows in sight are drawn: there are hundreds of things.
            let all = ui.allocate_exact_size(vec2(left.width() - 14.0, found.len() as f32 * ROW), Sense::hover()).0;
            let first = ((ui.clip_rect().top() - all.top()) / ROW).max(0.0) as usize;
            let shown = (left.height() / ROW) as usize + 2;
            for (i, id) in found.iter().enumerate().skip(first).take(shown) {
                let on = Rect::from_min_size(all.min + vec2(0.0, i as f32 * ROW), vec2(all.width(), ROW - 3.0));
                let name = kit.words.name("item", id);
                let kind = if *id == self.item { Card::Chosen } else { Card::Plain };
                if kit.card(ui, on, ui.scope_id().with(id), &name, kind).clicked() {
                    go = Some((*id).to_owned());
                }
                let p = ui.painter();
                let picture = Rect::from_center_size(on.left_center() + vec2(19.0, 0.0), Vec2::splat(26.0));
                kit.draw_icon(p, &format!("item.{id}"), picture, Color32::WHITE);
                kit.write_in(p, on.min + vec2(38.0, 6.0), on.width() - 44.0, &name, BODY, TEXT, Weight::Regular);
            }
        });

        let head = cut_top(&mut room, 52.0);
        let p = ui.painter().clone();
        if !self.item.is_empty() {
            let picture = Rect::from_min_size(head.min, Vec2::splat(48.0));
            kit.draw_icon(&p, &format!("item.{}", self.item), picture, Color32::WHITE);
            let name = kit.words.name("item", &self.item);
            kit.write_in(&p, head.min + vec2(60.0, 0.0), head.width() - 60.0, &name, 27.0, HEAD, Weight::Title);
            let text = kit.words.text("item", &self.item, "description");
            kit.write_in(&p, head.min + vec2(60.0, 32.0), head.width() - 60.0, text, SMALL, SOFT, Weight::Regular);
        }
        room.min.y += 8.0;
        scrolled(ui, room, &format!("book {}", self.item), |ui| {
            for (title, key, none) in [("book.made", "made", "book.raw"), ("book.used", "used", "book.unused")] {
                kit.heading(ui, &kit.say(title));
                let ways = list(&self.about[key]);
                if ways.is_empty() {
                    kit.text(ui, kit.say(none), BODY, SOFT, Weight::Regular);
                }
                for r in ways {
                    if let Some(item) = way(ui, kit, r) {
                        go = Some(item);
                    }
                }
                ui.add_space(10.0);
            }
        });
        if let Some(item) = go {
            self.item = item;
        }
    }
}

/// One recipe: what goes in, what comes out, and where. A thing that was pressed.
fn way(ui: &mut Ui, kit: &Kit, r: &Value) -> Option<String> {
    let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, WAY - 6.0), Sense::hover());
    let p = ui.painter().clone();
    kit.look.plate(&p, if yes(&r["locked"]) { "card_off" } else { "card" }, on);
    let id = text_of(&r["recipe"]);
    let mut pressed = None;
    let mut x = on.left() + 10.0;
    let mut things = |ui: &mut Ui, x: &mut f32, key: &str| {
        for part in list(&r[key]) {
            let item = text_of(&part["item"]);
            let at = Rect::from_min_size(pos2(*x, on.top() + 8.0), Vec2::splat(38.0));
            let response = ui.interact(at, ui.scope_id().with((id, key, item)), Sense::click());
            kit.draw_icon(ui.painter(), &format!("item.{item}"), at, Color32::WHITE);
            let n = kit.words.number(num(&part["amount"]), 0);
            kit.count(ui.painter(), at.right_bottom() + vec2(2.0, 6.0), &n);
            let name = kit.words.name("item", item);
            kit.speak(&response, &name, true);
            if response.clicked() {
                pressed = Some(item.to_owned());
            }
            kit.tip(response, &name);
            *x += 52.0;
        }
    };
    things(ui, &mut x, "inputs");
    // The font has no arrow: one is drawn.
    let (from, to) = (pos2(x, on.center().y), pos2(x + 20.0, on.center().y));
    p.line_segment([from, to], egui::Stroke::new(2.0, GOLD));
    let head = vec![to + vec2(6.0, 0.0), to + vec2(-1.0, -5.0), to + vec2(-1.0, 5.0)];
    p.add(egui::Shape::convex_polygon(head, GOLD, egui::Stroke::NONE));
    x += 38.0;
    things(ui, &mut x, "outputs");

    let mut places: Vec<String> = list(&r["machines"]).iter().map(|m| kit.words.name("machine", text_of(m))).collect();
    if yes(&r["by_hand"]) {
        places.push(match r["hand_at"].as_str() {
            Some(bench) => kit.words.with("book.hand_at", &[("bench", &kit.words.name("machine", bench))]),
            None => kit.say("book.hand"),
        });
    }
    places.extend(kit.only_at(r));
    let seconds = kit.words.with("bag.seconds", &[("n", &kit.words.number(num(&r["seconds"]), 1))]);
    let under = if yes(&r["locked"]) { kit.say("book.locked") } else { seconds };
    let right = on.right() - 12.0;
    let room = (right - x - 8.0).max(60.0);
    for (y, words, colour) in [(on.top() + 15.0, places.join(", "), TEXT), (on.top() + 40.0, under, SOFT)] {
        let mut job = egui::text::LayoutJob::simple_singleline(words, Weight::Regular.font(SMALL), colour);
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        let galley = p.layout_job(job);
        p.galley(pos2(right - galley.size().x, y), galley, colour);
    }
    pressed
}
