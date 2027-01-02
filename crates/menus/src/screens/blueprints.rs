//! The player's blueprints: the copy in hand is saved here, a saved one is taken in hand again,
//! and one goes to a friend or comes from one as text.

use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::screens::ground;
use crate::screens::start::field;
use crate::{Door, Next, Want};
use egui::{pos2, vec2, Align2, Rect, Stroke, Ui};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const ROW: f32 = 46.0;
const LONGEST_NAME: usize = 40;

#[derive(Default)]
pub struct Blueprints {
    about: Value,
    chosen: u64,
    /// The name of the chosen one, as it is being written.
    name: String,
    named_for: u64,
    /// The category of the chosen one, as it is being written.
    category: String,
    /// The one that was asked about before the copy in hand replaces it.
    over: u64,
    /// The name for the copy in hand.
    new_name: String,
    /// The one that was asked about before it is deleted.
    sure: u64,
    /// Paste was asked for, so the next text is a blueprint.
    waiting: bool,
    /// A text that came from the clipboard and has not gone to the door yet.
    pasted: Option<String>,
}

impl Blueprints {
    /// What was chosen stays chosen.
    pub fn opened(&mut self) {
        (self.sure, self.over, self.waiting, self.named_for) = (0, 0, false, 0);
    }

    pub fn refresh(&mut self, door: &dyn Door) {
        self.about = door.ask(&json!({"ask": "blueprints", "chosen": self.chosen}));
        let entries = list(&self.about["entries"]);
        if self.chosen != 0 && !entries.iter().any(|e| e["id"] == self.chosen) {
            self.chosen = 0;
        }
        if self.chosen != 0 && self.named_for != self.chosen && self.about["chosen"]["id"] == self.chosen {
            self.name = text_of(&self.about["chosen"]["name"]).to_owned();
            let kept = entries.iter().find(|e| e["id"] == self.chosen);
            self.category = kept.map_or("", |e| text_of(&e["category"])).to_owned();
            self.named_for = self.chosen;
        }
    }

    /// A text from the clipboard. False when it wasn't asked for, so that a line being written
    /// gets it.
    pub fn paste(&mut self, text: &str) -> bool {
        let wanted = self.waiting || text.trim_start().starts_with("factory fighter blueprint");
        if wanted {
            self.waiting = false;
            self.pasted = Some(text.to_owned());
        }
        wanted
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, keys: &BTreeMap<String, String>) -> Next {
        let w = kit.window(ui, &kit.say("blueprints.title"), vec2(1080.0, 664.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        if let Some(text) = self.pasted.take() {
            let name = self.next_name(kit);
            next = Next::Wish(json!({"do": "blueprint_take", "text": text, "name": name}));
        }
        if list(&self.about["entries"]).is_empty() && !self.about["hand"].is_object() {
            self.none(ui, kit, keys, room, &mut next);
            return next;
        }
        let left = cut_left(&mut room, 360.0);
        let x = room.left() - 7.0;
        ui.painter().vline(x, room.y_range(), Stroke::new(1.0, SOFT.gamma_multiply(0.3)));
        room.min.x += 14.0;
        self.shelf(ui, kit, left, &mut next);
        if self.chosen == 0 {
            self.how(ui, kit, keys, room);
        } else {
            self.one(ui, kit, keys, room, &mut next);
        }
        next
    }

    /// Nothing saved and no copy in hand: how one gets here.
    fn none(&mut self, ui: &mut Ui, kit: &Kit, keys: &BTreeMap<String, String>, room: Rect, next: &mut Next) {
        let copy = keys.get("build_copy").map_or("V", String::as_str);
        let steps = [1, 2, 3].map(|n| kit.words.with(&format!("blueprints.first.{n}"), &[("copy", copy)]));
        let what = kit.say("blueprints.nothing");
        let under = ground::nothing_yet(kit, ui.painter(), room, "machine.hearth", &what, &steps);
        let can = yes(&self.about["keeps"]);
        let button = Rect::from_min_size(under.min + vec2(52.0, 0.0), vec2(280.0, 50.0));
        if m::main_button(ui, kit, button, &kit.say("blueprints.paste"), can).clicked() {
            self.waiting = true;
            *next = Next::Want(Want::Paste);
        }
        let wrong = if yes(&self.about["damaged"]) {
            Some("blueprints.damaged")
        } else {
            (!can).then_some("blueprints.cannot_keep")
        };
        if let Some(key) = wrong {
            let at = pos2(button.left(), button.bottom() + 12.0);
            m::wrapped(ui.painter(), at, under.width() - 52.0, &kit.say(key), BODY, BAD, Weight::Medium, false);
        }
    }

    fn next_name(&self, kit: &Kit) -> String {
        let n = (list(&self.about["entries"]).len() + 1).to_string();
        kit.words.with("blueprints.default_name", &[("n", &n)])
    }

    fn shelf(&mut self, ui: &mut Ui, kit: &Kit, mut place: Rect, next: &mut Next) {
        let can = yes(&self.about["keeps"]);
        let hand = &self.about["hand"];
        if hand.is_object() {
            let head = cut_top(&mut place, 22.0);
            let pieces = kit.words.with("blueprints.pieces", &[("n", &kit.words.number(num(&hand["pieces"]), 0))]);
            let words = format!("{}, {pieces}", kit.say("blueprints.hand"));
            kit.write(ui.painter(), head.left_center(), Align2::LEFT_CENTER, &words, BODY, HEAD, Weight::Bold);
            let mut row = cut_top(&mut place, 36.0);
            let save = cut_right(&mut row, 100.0);
            let entered = field(ui, kit, row, &mut self.new_name, "blueprints.new_name", LONGEST_NAME);
            let on = can && !yes(&self.about["full"]);
            if kit.button_at(ui, save, &kit.say("blueprints.save"), Kind::Main, on).clicked() || (entered && on) {
                let name = self.new_name.trim();
                let name = if name.is_empty() { self.next_name(kit) } else { name.to_owned() };
                *next = Next::Wish(json!({"do": "blueprint_save", "name": name}));
                self.new_name.clear();
            }
        }
        let paste = cut_bottom(&mut place, 36.0);
        if kit.button_at(ui, paste, &kit.say("blueprints.paste"), Kind::Plain, can).clicked() {
            self.waiting = true;
            *next = Next::Want(Want::Paste);
        }
        let entries = list(&self.about["entries"]);
        let head = cut_top(&mut place, 22.0);
        kit.write(
            ui.painter(),
            head.left_center(),
            Align2::LEFT_CENTER,
            &kit.say("blueprints.saved"),
            BODY,
            HEAD,
            Weight::Bold,
        );
        let count = kit.words.with("blueprints.count", &[("n", &entries.len().to_string()), ("most", "200")]);
        kit.write(ui.painter(), head.right_center(), Align2::RIGHT_CENTER, &count, SMALL, SOFT, Weight::Regular);
        let mut chosen = None;
        scrolled(ui, place, "blueprints", |ui| {
            if entries.is_empty() {
                kit.text(ui, kit.say("blueprints.empty"), BODY, SOFT, Weight::Regular);
            }
            // By category, those without one last; inside one as they were saved.
            let mut sorted: Vec<&Value> = entries.iter().collect();
            sorted.sort_by_key(|e| {
                let category = text_of(&e["category"]);
                (category.is_empty(), category.to_lowercase())
            });
            let filed = entries.iter().any(|e| !text_of(&e["category"]).is_empty());
            let mut under = None;
            for e in sorted {
                let category = text_of(&e["category"]);
                if filed && under != Some(category.to_lowercase()) {
                    under = Some(category.to_lowercase());
                    let unfiled = kit.say("blueprints.unfiled");
                    kit.heading(ui, if category.is_empty() { &unfiled } else { category });
                }
                let id = e["id"].as_u64().unwrap_or(0);
                let name = text_of(&e["name"]);
                let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, ROW), egui::Sense::hover());
                let kind = if id == self.chosen { Card::Chosen } else { Card::Plain };
                let r = kit.card(ui, on, ui.scope_id().with(id), name, kind);
                let p = ui.painter();
                kit.write_in(p, on.min + vec2(12.0, 5.0), on.width() - 20.0, name, BODY, TEXT, Weight::Bold);
                let mut pieces = kit.words.with("blueprints.pieces", &[("n", &kit.words.number(num(&e["pieces"]), 0))]);
                if yes(&e["team"]) {
                    pieces = format!("{pieces}, {}", kit.say("blueprints.team"));
                }
                kit.write(
                    p,
                    pos2(on.left() + 12.0, on.bottom() - 6.0),
                    Align2::LEFT_BOTTOM,
                    &pieces,
                    SMALL,
                    SOFT,
                    Weight::Regular,
                );
                if r.clicked() {
                    chosen = Some(id);
                }
            }
        });
        if let Some(id) = chosen {
            (self.chosen, self.sure, self.over) = (id, 0, 0);
            *next = Next::Ask;
        }
    }

    /// One of the team's shelf: build it, keep a copy of it, or take it down.
    fn of_team(&mut self, ui: &mut Ui, kit: &Kit, keys: &BTreeMap<String, String>, mut place: Rect, next: &mut Next) {
        let about = self.about["chosen"].clone();
        kit.write(ui.painter(), place.left_top(), Align2::LEFT_TOP, text_of(&about["name"]), BODY, HEAD, Weight::Bold);
        let mut foot = cut_bottom(&mut place, 40.0);
        let build = cut_right(&mut foot, 180.0);
        let readable = !yes(&about["unreadable"]);
        if kit.button_at(ui, build, &kit.say("blueprints.build"), Kind::Main, readable).clicked() {
            let turn = keys.get("build_rotate").map_or("R", String::as_str);
            let words = kit.words.with("blueprints.built", &[("turn", turn)]);
            *next = Next::Then(json!({"do": "blueprint_hold", "id": self.chosen}), words);
        }
        let keep = cut_left(&mut foot, 160.0);
        let on = yes(&self.about["keeps"]) && readable;
        if kit.button_at(ui, keep, &kit.say("blueprints.keep"), Kind::Plain, on).clicked() {
            *next = Next::Wish(json!({"do": "blueprint_take", "text": about["text"]}));
        }
        let down = cut_left(&mut foot, 170.0);
        if kit.button_at(ui, down, &kit.say("blueprints.take_down"), Kind::Plain, true).clicked() {
            *next = Next::Wish(json!({"do": "blueprint_unshare", "id": self.chosen}));
            (self.chosen, self.sure, self.named_for) = (0, 0, 0);
        }
    }

    /// The category of the chosen one, and the copy in hand in its place.
    fn filing(&mut self, ui: &mut Ui, kit: &Kit, mut row: Rect, can: bool, next: &mut Next) {
        if self.about["hand"].is_object() {
            let over = cut_right(&mut row, 220.0);
            let sure = self.over == self.chosen;
            let label = kit.say(if sure { "blueprints.over_sure" } else { "blueprints.save_over" });
            if kit.button_at(ui, over, &label, Kind::Plain, can).clicked() {
                if sure {
                    *next = Next::Wish(json!({"do": "blueprint_save_over", "id": self.chosen}));
                    self.over = 0;
                } else {
                    self.over = self.chosen;
                }
            }
        }
        let file = cut_right(&mut row, 110.0);
        let entered = field(ui, kit, row, &mut self.category, "blueprints.category", LONGEST_NAME);
        let kept = list(&self.about["entries"]).iter().find(|e| e["id"] == self.chosen);
        let other = can && self.category.trim() != kept.map_or("", |e| text_of(&e["category"]));
        if (kit.button_at(ui, file, &kit.say("blueprints.file"), Kind::Plain, other).clicked() || entered) && other {
            let category = self.category.trim();
            *next = Next::Wish(json!({"do": "blueprint_file", "id": self.chosen, "category": category}));
        }
    }

    fn how(&self, ui: &mut Ui, kit: &Kit, keys: &BTreeMap<String, String>, place: Rect) {
        inside(ui, place, "how", |ui| {
            if yes(&self.about["damaged"]) {
                kit.text(ui, kit.say("blueprints.damaged"), BODY, BAD, Weight::Bold);
            } else if !yes(&self.about["keeps"]) {
                kit.text(ui, kit.say("blueprints.cannot_keep"), BODY, BAD, Weight::Bold);
            }
            if !list(&self.about["entries"]).is_empty() {
                kit.text(ui, kit.say("blueprints.choose"), BODY, TEXT, Weight::Regular);
                ui.add_space(10.0);
            }
            let copy = keys.get("build_copy").map_or("V", String::as_str);
            let how = kit.words.with("blueprints.how", &[("copy", copy)]);
            kit.text(ui, how, BODY, SOFT, Weight::Regular);
        });
    }

    fn one(&mut self, ui: &mut Ui, kit: &Kit, keys: &BTreeMap<String, String>, mut place: Rect, next: &mut Next) {
        let about = &self.about["chosen"].clone();
        if about["id"] != self.chosen {
            return;
        }
        let can = yes(&self.about["keeps"]);
        if yes(&about["team"]) {
            self.of_team(ui, kit, keys, place, next);
            return;
        }
        let mut row = cut_top(&mut place, 36.0);
        let rename = cut_right(&mut row, 110.0);
        let entered = field(ui, kit, row, &mut self.name, "blueprints.name", LONGEST_NAME);
        let new = self.name.trim();
        let other = can && !new.is_empty() && new != text_of(&about["name"]);
        if (kit.button_at(ui, rename, &kit.say("blueprints.rename"), Kind::Plain, other).clicked() || entered) && other
        {
            *next = Next::Wish(json!({"do": "blueprint_rename", "id": self.chosen, "name": new}));
        }
        cut_top(&mut place, 4.0);
        self.filing(ui, kit, cut_top(&mut place, 36.0), can, next);

        let mut foot = cut_bottom(&mut place, 40.0);
        let build = cut_right(&mut foot, 180.0);
        let readable = !yes(&about["unreadable"]);
        if kit.button_at(ui, build, &kit.say("blueprints.build"), Kind::Main, readable).clicked() {
            let turn = keys.get("build_rotate").map_or("R", String::as_str);
            let words = kit.words.with("blueprints.built", &[("turn", turn)]);
            *next = Next::Then(json!({"do": "blueprint_hold", "id": self.chosen}), words);
        }
        let share = cut_left(&mut foot, 160.0);
        if kit.button_at(ui, share, &kit.say("blueprints.share"), Kind::Plain, true).clicked() {
            *next = Next::Want(Want::Copy(text_of(&about["text"]).to_owned()));
        }
        let mut above = cut_bottom(&mut place, 40.0);
        let give = cut_left(&mut above, 220.0);
        if kit.button_at(ui, give, &kit.say("blueprints.give"), Kind::Plain, readable).clicked() {
            *next = Next::Wish(json!({"do": "blueprint_share", "id": self.chosen}));
        }
        let delete = cut_left(&mut foot, 170.0);
        let sure = self.sure == self.chosen;
        let label = kit.say(if sure { "blueprints.sure" } else { "blueprints.delete" });
        if kit.button_at(ui, delete, &label, Kind::Plain, can).clicked() {
            if sure {
                *next = Next::Wish(json!({"do": "blueprint_delete", "id": self.chosen}));
                (self.chosen, self.sure, self.named_for) = (0, 0, 0);
            } else {
                self.sure = self.chosen;
            }
        }

        if !readable {
            inside(ui, place, "unreadable", |ui| {
                kit.text(ui, kit.say("blueprints.unreadable"), BODY, BAD, Weight::Regular);
            });
            return;
        }
        let size = list(&about["size"]);
        let metres = |n: usize| kit.words.number(size.get(n).map_or(0.0, num), 1);
        let size =
            kit.words.with("blueprints.size", &[("wide", &metres(0)), ("deep", &metres(1)), ("high", &metres(2))]);
        let pieces = kit.words.with("blueprints.pieces", &[("n", &kit.words.number(num(&about["pieces"]), 0))]);
        let line = cut_top(&mut place, 20.0);
        let words = format!("{pieces}, {size}");
        kit.write(ui.painter(), line.left_center(), Align2::LEFT_CENTER, &words, BODY, SOFT, Weight::Regular);
        let locked: Vec<String> = list(&about["locked"]).iter().map(|u| kit.words.name("unlock", text_of(u))).collect();
        if !locked.is_empty() {
            let words = kit.words.with("blueprints.locked", &[("what", &locked.join(", "))]);
            let line = cut_top(&mut place, 20.0);
            kit.write_in(ui.painter(), line.min, line.width(), &words, BODY, BAD, Weight::Bold);
        }
        let half = place.width() / 2.0 - 7.0;
        let made = cut_left(&mut place, half);
        scrolled(ui, made, "made_of", |ui| {
            kit.heading(ui, &kit.say("blueprints.made_of"));
            for m in list(&about["made_of"]) {
                let (kind, id) = (text_of(&m["kind"]), text_of(&m["id"]));
                let (on, r) = ui.allocate_exact_size(vec2(ui.available_width() - 6.0, 27.0), egui::Sense::hover());
                let p = ui.painter();
                let icon = Rect::from_min_size(on.min + vec2(0.0, 2.0), egui::Vec2::splat(23.0));
                kit.draw_icon(p, &format!("{kind}.{id}"), icon, egui::Color32::WHITE);
                let count = kit.words.number(num(&m["count"]), 0);
                let words = kit.words.with("blueprints.times", &[("n", &count), ("name", &kit.words.name(kind, id))]);
                kit.write_in(p, on.min + vec2(32.0, 3.0), on.width() - 34.0, &words, BODY, TEXT, Weight::Regular);
                kit.speak(&r, &words, false);
            }
        });
        scrolled(ui, place, "cost", |ui| {
            kit.heading(ui, &kit.say("blueprints.cost"));
            for cost in list(&about["cost"]) {
                kit.price_line(ui, cost);
            }
        });
    }
}
