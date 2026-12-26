//! What a wall store feeds, how long it lasts, and what else guards the place.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::{Door, Next, Screen};
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

/// Hours under which the time left is said as a warning.
const SOON: f64 = 12.0;

#[derive(Default)]
pub struct WallStore {
    entity: u64,
    store: Value,
}

impl WallStore {
    pub fn about(entity: u64) -> Self {
        Self { entity, store: Value::Null }
    }

    pub fn refresh(&mut self, door: &dyn Door) {
        self.store = door.ask(&json!({"ask": "wall_store", "entity": self.entity}));
    }

    pub fn show(&self, ui: &mut Ui, kit: &Kit) -> Next {
        let s = &self.store;
        if s["eats"].is_null() {
            let w = kit.window(ui, &kit.say("store.title"), vec2(620.0, 220.0));
            kit.write_in(ui.painter(), w.room.min, w.room.width(), &kit.say("store.gone"), BIG, TEXT, Weight::Medium);
            return if w.closed { Next::Close } else { Next::Stay };
        }
        let w = kit.window(ui, &kit.say("store.title"), vec2(1040.0, 640.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let foot = cut_bottom(&mut room, 44.0);
        let look = Rect::from_min_size(foot.min, vec2(170.0, 38.0));
        if kit.button_at(ui, look, &kit.say("store.open"), Kind::Plain, true).clicked() {
            next = Next::Open(Screen::Chest(self.entity));
        }
        let top = cut_top(&mut room, 84.0);
        self.lasts(ui, kit, top);

        let left = cut_left(&mut room, 540.0);
        scrolled(ui, left, "eats", |ui| {
            kit.heading(ui, &kit.say("store.eats"));
            for e in list(&s["eats"]) {
                if self.eats(ui, kit, e) {
                    let put = json!({"do": "put", "entity": self.entity, "item": e["item"], "amount": e["carried"]});
                    next = Next::Wish(put);
                }
            }
        });
        room.min.x += 10.0;
        scrolled(ui, room, "guards", |ui| {
            kit.heading(ui, &kit.say("store.walls"));
            for wall in list(&s["walls"]) {
                let name = kit.words.name("structure", text_of(&wall["structure"]));
                let words = format!("{} × {name}", kit.words.number(num(&wall["count"]), 0));
                let weakest = num(&wall["weakest_pct"]);
                let side = kit.words.with("store.weakest", &[("n", &kit.words.number(weakest, 0))]);
                row(ui, kit, &words, &side, if weakest < 50.0 { BAD } else { SOFT });
            }
            if list(&s["walls"]).iter().any(|w| num(&w["weakest_pct"]) < 100.0) {
                kit.text(ui, kit.say("store.grow"), SMALL, SOFT, Weight::Regular);
            }
            ui.add_space(8.0);
            if !list(&s["parts"]).is_empty() {
                kit.heading(ui, &kit.say("store.guards"));
                for part in list(&s["parts"]) {
                    let words = kit.words.with("store.tier", &[("n", &num(&part["tier"]).to_string())]);
                    row(ui, kit, &words, &kit.words.number(num(&part["count"]), 0), TEXT);
                }
                let pct = kit.words.number(num(&s["pct"]), 0);
                kit.text(ui, kit.words.with("store.pct", &[("n", &pct)]), SMALL, SOFT, Weight::Regular);
                let joined = num(&s["joined"]);
                if joined > 1.0 {
                    let words = kit.words.with("store.joined", &[("n", &kit.words.number(joined, 0))]);
                    kit.text(ui, words, SMALL, SOFT, Weight::Regular);
                }
                ui.add_space(8.0);
            }
            let tools = list(&s["tools"]);
            kit.heading(ui, &kit.say("store.tools"));
            for tool in tools {
                let on = yes(&tool["on"]);
                let name = kit.words.name(text_of(&tool["text"]), text_of(&tool["id"]));
                let state = kit.say(if on { "store.tool_on" } else { "store.tool_off" });
                row(ui, kit, &name, &state, if on { HEAD } else { BAD });
            }
            if tools.is_empty() {
                kit.text(ui, kit.say("store.tools_none"), BODY, SOFT, Weight::Regular);
            }
            let most = num(&s["tools_most"]).to_string();
            let words = kit.words.with("store.tools_count", &[("n", &tools.len().to_string()), ("most", &most)]);
            kit.text(ui, words, SMALL, SOFT, Weight::Regular);
        });
        next
    }

    fn lasts(&self, ui: &Ui, kit: &Kit, on: Rect) {
        let p = ui.painter();
        let on = Rect::from_min_max(on.min, on.max - vec2(0.0, 14.0));
        let left = self.store["lasts_h"].as_f64();
        let hungry = left.is_some_and(|h| h <= 0.0);
        let (icon, words, colour) = match left {
            None => ("ui.tick", kit.say("store.no_walls"), TEXT),
            Some(_) if hungry => ("ui.warning", kit.say("store.hungry"), BAD),
            Some(h) => {
                let words = kit.words.with("store.lasts", &[("time", &time(kit, h))]);
                if h < SOON {
                    ("ui.warning", words, BAD)
                } else {
                    ("ui.clock", words, HEAD)
                }
            }
        };
        let picture = Rect::from_center_size(on.left_center() + vec2(34.0, 0.0), Vec2::splat(34.0));
        match left.filter(|h| *h > 0.0) {
            // A whole turn is two days.
            Some(h) => {
                let light = if h < SOON { fine::WAX } else { GOLD };
                fine::dial(p, picture.center() + vec2(4.0, 0.0), 17.0, 3.5, (h / 48.0) as f32, light);
            }
            None => kit.draw_icon(p, icon, picture, Color32::WHITE),
        }
        let wide =
            kit.write(p, on.left_center() + vec2(78.0, 0.0), Align2::LEFT_CENTER, &words, BIG, colour, Weight::Bold);
        if hungry {
            let x = on.left() + 78.0 + wide + 22.0;
            let why = pos2(x, on.center().y - 9.0);
            kit.write_in(p, why, on.right() - x - 14.0, &kit.say("store.hungry_why"), BODY, TEXT, Weight::Regular);
        }
    }

    /// One thing the walls eat. True when the player puts in what they carry.
    fn eats(&self, ui: &mut Ui, kit: &Kit, e: &Value) -> bool {
        let item = text_of(&e["item"]);
        let (inside, carried) = (num(&e["inside"]), num(&e["carried"]));
        let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 66.0), Sense::hover());
        let p = ui.painter();
        kit.look.plate(p, "card", on.expand(3.0));
        let picture = Rect::from_center_size(on.left_center() + vec2(33.0, 0.0), Vec2::splat(48.0));
        kit.draw_icon(p, &format!("item.{item}"), picture, Color32::WHITE);
        let x = picture.right() + 12.0;
        let room = on.right() - 126.0 - x;
        kit.write_in(p, pos2(x, on.top() + 11.0), room, &kit.words.name("item", item), BODY, TEXT, Weight::Bold);
        let number = |key: &str, n: f64| kit.words.with(key, &[("n", &kit.words.amount(item, n))]);
        let parts = [
            (number("store.a_day", num(&e["per_day"])), SOFT),
            (number("store.inside", inside), if inside > 0.0 { SOFT } else { BAD }),
            (number("store.carried", carried), SOFT),
        ];
        let mut at = pos2(x, on.top() + 44.0);
        for (words, colour) in parts {
            at.x += kit.write(p, at, Align2::LEFT_CENTER, &words, SMALL, colour, Weight::Medium) + 18.0;
        }
        let button = Rect::from_center_size(on.right_center() - vec2(60.0, 0.0), vec2(96.0, 34.0));
        ui.push_id(item, |ui| kit.button_at(ui, button, &kit.say("store.put"), Kind::Main, carried >= 1.0).clicked())
            .inner
    }
}

fn row(ui: &mut Ui, kit: &Kit, words: &str, side: &str, colour: Color32) {
    let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, 22.0), Sense::hover());
    let p = ui.painter();
    let wide = kit.write(p, on.right_center(), Align2::RIGHT_CENTER, side, BODY, colour, Weight::Medium);
    let at = on.left_center() - vec2(0.0, 10.0);
    kit.write_in(p, at, on.width() - wide - 12.0, words, BODY, TEXT, Weight::Regular);
}

fn time(kit: &Kit, hours: f64) -> String {
    let whole = hours.floor() as u64;
    if whole < 48 {
        return kit.words.with("store.hours", &[("h", &whole.max(1).to_string())]);
    }
    kit.words.with("store.days", &[("d", &(whole / 24).to_string()), ("h", &(whole % 24).to_string())])
}
