//! The trades a player takes up, at most two, and the meal and drink they have had.

use crate::kit::*;
use crate::look::*;
use crate::measured;
use crate::{Door, Next};
use egui::{pos2, vec2, Color32, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Trades {
    about: Value,
    /// The meal that is told about.
    shown: String,
}

impl Trades {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.about = door.ask(&json!({"ask": "trades"}));
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("trades.title"), vec2(1140.0, 676.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let half = room.width() * 0.56;
        let left = cut_left(&mut room, half);
        room.min.x += 20.0;
        if let Some(wish) = self.trades(ui, kit, left) {
            next = Next::Wish(wish);
        }
        if let Some(wish) = self.fare(ui, kit, room) {
            next = Next::Wish(wish);
        }
        next
    }

    /// Eight cards, two beside each other. A press takes a trade up or lays it down.
    fn trades(&self, ui: &mut Ui, kit: &Kit, mut room: Rect) -> Option<Value> {
        let all = list(&self.about["trades"]);
        let mine: Vec<&str> = all.iter().filter(|t| yes(&t["mine"])).map(|t| text_of(&t["id"])).collect();
        let head = cut_top(&mut room, 26.0);
        let words = kit.words.with("trades.taken", &[("n", &mine.len().to_string())]);
        kit.write_in(ui.painter(), head.min, head.width(), &words, measured::ITEM, HEAD, Weight::Title);
        let size = vec2((room.width() - 10.0) / 2.0, (room.height() - 30.0) / 4.0);
        let mut wish = None;
        for (i, trade) in all.iter().enumerate() {
            let at = room.min + vec2((i % 2) as f32 * (size.x + 10.0), (i / 2) as f32 * (size.y + 10.0));
            let on = Rect::from_min_size(at, size);
            let id = text_of(&trade["id"]);
            let own = yes(&trade["mine"]);
            let kind = if own { Card::Chosen } else { Card::Plain };
            let clicked = kit.card(ui, on, ui.scope_id().with(id), text_of(&trade["name"]), kind).clicked();
            let p = ui.painter();
            let inner = on.shrink(10.0);
            let name = text_of(&trade["name"]);
            kit.write_in(p, inner.min, inner.width(), name, BIG, if own { GOLD } else { HEAD }, Weight::Bold);
            let mut y = inner.top() + 28.0;
            for change in list(&trade["changes"]) {
                let (words, good) = said(kit, change);
                let colour = if good { GOLD } else { SOFT };
                kit.write_in(p, egui::pos2(inner.left(), y), inner.width(), &words, SMALL, colour, Weight::Medium);
                y += 19.0;
            }
            if clicked {
                let mut chosen = mine.clone();
                if own {
                    chosen.retain(|t| *t != id);
                } else {
                    // a third one takes the place of the older
                    if chosen.len() == 2 {
                        chosen.remove(0);
                    }
                    chosen.push(id);
                }
                wish = Some(json!({"do": "choose_trades", "trades": chosen}));
            }
        }
        wish
    }

    /// Everything to eat and drink as large pictures, what is carried in full; under them what the chosen one does.
    fn fare(&mut self, ui: &mut Ui, kit: &Kit, mut room: Rect) -> Option<Value> {
        const COLUMNS: usize = 5;
        let all = list(&self.about["fare"]).to_vec();
        if !all.iter().any(|f| f["item"] == self.shown.as_str()) {
            let first = all.iter().find(|f| num(&f["have"]) > 0.0).or(all.first());
            self.shown = first.map_or("", |f| text_of(&f["item"])).to_owned();
        }
        let head = cut_top(&mut room, 26.0);
        kit.write_in(
            ui.painter(),
            head.min,
            head.width(),
            &kit.say("trades.meals"),
            measured::ITEM,
            HEAD,
            Weight::Title,
        );
        let foot = cut_bottom(&mut room, 176.0);
        scrolled(ui, room, "fare", |ui| {
            let step = (ui.available_width() - 10.0) / COLUMNS as f32;
            let size = vec2(step * COLUMNS as f32, all.len().div_ceil(COLUMNS) as f32 * step);
            let place = ui.allocate_exact_size(size, Sense::hover()).0;
            for (i, fare) in all.iter().enumerate() {
                let at = place.min + vec2((i % COLUMNS) as f32, (i / COLUMNS) as f32) * step;
                let on = Rect::from_min_size(at, Vec2::splat(step)).shrink(5.0);
                let item = text_of(&fare["item"]);
                let kind = if item == self.shown { Card::Chosen } else { Card::Plain };
                let r = kit.card(ui, on, ui.scope_id().with(item), &kit.words.name("item", item), kind);
                if r.clicked() {
                    self.shown = item.to_owned();
                }
                let have = num(&fare["have"]);
                let tint = if have > 0.0 || r.hovered() { Color32::WHITE } else { Color32::from_white_alpha(120) };
                let p = ui.painter();
                kit.draw_icon(p, &format!("item.{item}"), on.shrink(2.0), tint);
                if have > 0.0 {
                    kit.count(p, on.right_bottom() - vec2(2.0, 4.0), &kit.words.number(have, 0));
                }
                // How long it still works.
                let left = num(&fare["left"]);
                if left > 0.0 {
                    let words = kit.words.with("trades.left", &[("n", &left.to_string())]);
                    kit.write_in(p, on.min, on.width(), &words, SMALL, GOLD, Weight::Bold);
                }
            }
        });
        let fare = all.iter().find(|f| f["item"] == self.shown.as_str())?;
        let p = ui.painter();
        let name = kit.words.name("item", &self.shown);
        measured::fitted(p, foot.min, foot.width(), &name, measured::NAME, HEAD, Weight::Title);
        let mut y = foot.top() + 34.0;
        let mut lines: Vec<_> = list(&fare["changes"]).iter().map(|c| said(kit, c)).collect();
        if self.shown == "trail_tea" {
            // What the tracker's tea does beside the numbers.
            lines.push((kit.say("trades.tracks"), true));
        }
        for (words, good) in lines {
            let colour = if good { GOLD } else { SOFT };
            kit.write_in(p, pos2(foot.left(), y), foot.width(), &words, BODY, colour, Weight::Medium);
            y += 22.0;
        }
        let eat = Rect::from_min_size(foot.left_bottom() - vec2(0.0, 44.0), vec2(180.0, 40.0));
        let words = kit.say(if yes(&fare["drink"]) { "trades.drink" } else { "trades.eat" });
        let pressed = kit.button_at(ui, eat, &words, Kind::Main, num(&fare["have"]) > 0.0).clicked();
        pressed.then(|| json!({"do": "eat", "item": self.shown}))
    }
}

/// What the eating key takes out of the bag, of the `fare` of the answer: what has nothing of its
/// kind (meal or drink) running comes first, then the one that runs out sooner, a meal before a drink,
/// and of those what is carried the most. None when the bag holds nothing to eat or drink.
pub fn next_fare(fare: &[Value]) -> Option<&Value> {
    let left = |drink: bool| {
        fare.iter().filter(|f| yes(&f["drink"]) == drink).map(|f| num(&f["left"]) as u64).max().unwrap_or(0)
    };
    let carried = fare.iter().filter(|f| num(&f["have"]) > 0.0);
    carried.min_by_key(|f| (left(yes(&f["drink"])), yes(&f["drink"]), std::cmp::Reverse(num(&f["have"]) as u64)))
}

/// One change in words, and whether it is a gain.
pub(super) fn said(kit: &Kit, change: &Value) -> (String, bool) {
    let of = text_of(&change["of"]);
    let n = num(&change["n"]);
    let sign = if n > 0.0 { "+" } else { "-" };
    let number = format!("{sign}{}", kit.words.number(n.abs(), 0));
    (kit.words.with(&format!("trades.{of}"), &[("n", &number)]), (n > 0.0) != (of == "knock"))
}
