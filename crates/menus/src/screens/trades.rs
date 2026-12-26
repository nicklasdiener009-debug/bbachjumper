//! The trades a player takes up, at most two, and the meal and drink they have had.

use crate::kit::*;
use crate::look::*;
use crate::{Door, Next};
use egui::{vec2, Color32, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

#[derive(Default)]
pub struct Trades {
    about: Value,
}

impl Trades {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.about = door.ask(&json!({"ask": "trades"}));
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("trades.title"), vec2(1140.0, 676.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let top = cut_top(&mut room, 28.0);
        let words = kit.say("trades.about");
        kit.write_in(ui.painter(), top.min, top.width(), &words, BODY, TEXT, Weight::Medium);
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
    fn trades(&self, ui: &mut Ui, kit: &Kit, room: Rect) -> Option<Value> {
        let all = list(&self.about["trades"]);
        let mine: Vec<&str> = all.iter().filter(|t| yes(&t["mine"])).map(|t| text_of(&t["id"])).collect();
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

    fn fare(&self, ui: &mut Ui, kit: &Kit, room: Rect) -> Option<Value> {
        let mut wish = None;
        scrolled(ui, room, "fare", |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            for fare in list(&self.about["fare"]) {
                let item = text_of(&fare["item"]);
                // What the tracker's tea does beside the numbers.
                let tracks = item == "trail_tea";
                let lines = list(&fare["changes"]).len() + usize::from(tracks);
                let tall = 62.0 + 19.0 * lines.max(2) as f32;
                let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, tall), Sense::hover());
                kit.look.plate(ui.painter(), "sunk", on);
                let inner = on.shrink(10.0);
                let icon = Rect::from_min_size(inner.min, Vec2::splat(36.0));
                kit.draw_icon(ui.painter(), &format!("item.{item}"), icon, Color32::WHITE);
                let p = ui.painter();
                let x = inner.left() + 46.0;
                let name = kit.words.name("item", item);
                let wide = inner.right() - 84.0 - x;
                kit.write_in(p, egui::pos2(x, inner.top()), wide, &name, BODY, HEAD, Weight::Bold);
                let left = num(&fare["left"]);
                let state = if left > 0.0 {
                    kit.words.with("trades.left", &[("n", &left.to_string())])
                } else {
                    kit.words.with("trades.have", &[("n", &num(&fare["have"]).to_string())])
                };
                let colour = if left > 0.0 { GOLD } else { SOFT };
                kit.write_in(p, egui::pos2(x, inner.top() + 20.0), wide, &state, SMALL, colour, Weight::Regular);
                let mut y = inner.top() + 42.0;
                for change in list(&fare["changes"]) {
                    let (words, good) = said(kit, change);
                    let colour = if good { GOLD } else { SOFT };
                    kit.write_in(p, egui::pos2(x, y), inner.right() - x, &words, SMALL, colour, Weight::Medium);
                    y += 19.0;
                }
                if tracks {
                    let words = kit.say("trades.tracks");
                    kit.write_in(p, egui::pos2(x, y), inner.right() - x, &words, SMALL, GOLD, Weight::Medium);
                }
                let eat = Rect::from_min_size(egui::pos2(inner.right() - 76.0, inner.top()), vec2(76.0, 34.0));
                let key = if yes(&fare["drink"]) { "trades.drink" } else { "trades.eat" };
                let can = num(&fare["have"]) > 0.0;
                let words = kit.say(key);
                if ui.push_id(item, |ui| kit.button_at(ui, eat, &words, Kind::Plain, can).clicked()).inner {
                    wish = Some(json!({"do": "eat", "item": item}));
                }
            }
        });
        wish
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
