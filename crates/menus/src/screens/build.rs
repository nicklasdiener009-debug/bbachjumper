//! Everything the team can build, as a row of large models at the foot of the running game: the groups as words over it,
//! and for the one the pointer is on its name, what it takes and what it makes. A press puts it into the player's hands;
//! dragged onto a number, or with that key pressed, it waits there.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::screens::fight::LEFT;
use crate::screens::quick::{self, Thing};
use crate::{Door, Next, Want};
use egui::{pos2, vec2, Align, Color32, Painter, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

/// How far the models are apart, and how large they are: the others, and the one looked at.
const STEP: f32 = 138.0;
const SIDE: f32 = 100.0;
const NEAR: f32 = 136.0;
/// From the lower edge of the screen: the middle of the models, the groups, and what one takes.
const ROW: f32 = 122.0;
const GROUPS: f32 = 214.0;
const PRICE: f32 = 268.0;
/// So many pictures of what a machine makes are shown.
const MADE: usize = 8;

#[derive(Default)]
pub struct Build {
    groups: Value,
    /// What the player eats first, being too tall to build; else null.
    bite: Value,
    /// Stays, so that the menu opens where the player left it.
    group: String,
    search: String,
    chosen: usize,
    /// How far the row is moved, and where it is on its way to.
    moved: f32,
    to: f32,
}

impl Build {
    pub fn refresh(&mut self, door: &dyn Door) {
        let mut body = door.ask(&json!({"ask": "body"}));
        self.bite = if yes(&body["small"]) { Value::Null } else { body["bite"].take() };
        self.groups = door.ask(&json!({"ask": "build_menu"}))["groups"].take();
        if !list(&self.groups).iter().any(|g| g["id"] == self.group.as_str()) {
            // First the one with something that can be built already.
            let can = |g: &&Value| list(&g["entries"]).iter().any(|e| text_of(&e["locked_by"]).is_empty());
            let first = list(&self.groups).iter().find(can).unwrap_or(&self.groups[0]);
            self.group = text_of(&first["id"]).to_owned();
        }
    }

    pub fn opened(&mut self) {
        self.search.clear();
        self.start();
    }

    /// The row from its beginning.
    fn start(&mut self) {
        (self.chosen, self.moved, self.to) = (0, 0.0, 0.0);
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let screen = ui.ctx().content_rect();
        let foot = screen.bottom();
        m::fade_down(ui.painter(), screen, &[(foot - 340.0, 0.0), (foot - 200.0, 0.62), (foot, 0.92)]);
        let closed = self.head(ui, kit, screen);
        let next = if closed { Next::Close } else { Next::Stay };
        let words = self.search.trim().to_lowercase();
        let entries = if words.is_empty() { self.of_group() } else { self.fitting(kit, &words) };
        if entries.is_empty() {
            let none = kit.words.with("build.none", &[("words", self.search.trim())]);
            let at = pos2(screen.center().x, foot - ROW - 14.0);
            m::words(ui.painter(), at, Align::Center, &none, m::NAME, m::DIM, Weight::Title, true);
            return next;
        }
        self.chosen = self.chosen.min(entries.len() - 1);
        let mut take = self.row(ui, kit, screen, &entries);
        let e = &entries[self.chosen];
        price(ui.painter(), kit, screen, e);
        makes(ui, kit, screen, e);
        if !self.bite.is_null() {
            self.too_tall(ui.painter(), kit, screen);
        }
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            take = true;
        }
        match () {
            () if !take => next,
            () if !text_of(&e["locked_by"]).is_empty() => Next::Refused("not_unlocked".into()),
            () if !self.bite.is_null() => Next::Refused("only_small".into()),
            () if !ready(e) => Next::Refused("not_enough_items".into()),
            () => Next::Want(Want::Hold { kind: text_of(&e["kind"]).into(), id: text_of(&e["id"]).into() }),
        }
    }

    /// Over the price: that only small hands build, with the picture of what makes them small.
    fn too_tall(&self, p: &Painter, kit: &Kit, screen: Rect) {
        let words = kit.say("build.only_small");
        let wide = p.layout_no_wrap(words.clone(), Weight::Title.font(m::ITEM), TEXT).size().x;
        let at = pos2(screen.center().x - (wide + 40.0) / 2.0, screen.bottom() - PRICE - 104.0);
        m::pool(kit, p, pos2(screen.center().x, at.y + 14.0), vec2(wide + 120.0, 60.0), 0.7);
        let on = Rect::from_min_size(at - vec2(0.0, 3.0), Vec2::splat(32.0));
        kit.draw_icon(p, &format!("item.{}", text_of(&self.bite["item"])), on, Color32::WHITE);
        m::words(p, at + vec2(40.0, 0.0), Align::Min, &words, m::ITEM, m::BONE, Weight::Title, true);
    }

    /// The groups as words, one of them open; at the right the search and the way out. Says whether that was pressed.
    fn head(&mut self, ui: &mut Ui, kit: &Kit, screen: Rect) -> bool {
        let y = screen.bottom() - GROUPS;
        let ids: Vec<&str> = list(&self.groups).iter().map(|g| text_of(&g["id"])).collect();
        let open = ids.iter().position(|id| self.search.is_empty() && self.group == *id);
        let names: Vec<String> = ids.iter().map(|id| kit.say(&format!("build.group.{id}"))).collect();
        let top = Rect::from_min_max(pos2(screen.left() + LEFT, y - 4.0), pos2(screen.right() - 420.0, y + 24.0));
        if let Some(i) = kit.tabs(ui, top, &names, open) {
            self.group = ids[i].to_owned();
            self.search.clear();
            self.start();
        }
        let out = kit.say("kit.close");
        let wide = ui.painter().layout_no_wrap(out.clone(), Weight::Medium.font(m::SENTENCE), TEXT).size().x + 48.0;
        let leave = pos2(screen.right() - LEFT - wide, y);
        self.find(ui, kit, Rect::from_min_size(leave - vec2(244.0, 4.0), vec2(214.0, 28.0)));
        m::leave(ui, kit, leave, &out).clicked()
    }

    fn find(&mut self, ui: &mut Ui, kit: &Kit, field: Rect) {
        let under = field.bottom() - 1.0;
        let ink = m::faded(m::BONE, 0.45);
        m::line(ui.painter(), pos2(field.left(), under), pos2(field.right(), under), 1.0, ink, false);
        fine::lens(ui.painter(), field.left_center() + vec2(10.0, 0.0));
        let hint = kit.say("build.search");
        if self.search.is_empty() {
            let at = field.min + vec2(28.0, 4.0);
            m::words(ui.painter(), at, Align::Min, &hint, m::SENTENCE, m::FAINT, Weight::Medium, false);
        }
        let edit = egui::TextEdit::singleline(&mut self.search)
            .char_limit(30)
            .font(Weight::Medium.font(m::SENTENCE))
            .text_color(m::BONE)
            .frame(egui::Frame::NONE)
            .desired_width(field.width() - 30.0);
        let r = ui.put(Rect::from_min_max(field.min + vec2(26.0, 2.0), field.max - vec2(2.0, 2.0)), edit);
        kit.spoken.borrow_mut().push((hint, r.rect, true));
        if r.changed() {
            self.start();
        }
    }

    /// The models beside each other. What the pointer or the controller is on is the chosen one; the wheel moves the
    /// row, and what goes on past an end fades out. Says whether one was pressed.
    fn row(&mut self, ui: &mut Ui, kit: &Kit, screen: Rect, entries: &[Value]) -> bool {
        let band = Rect::from_min_max(
            pos2(screen.left() + LEFT - 14.0, screen.bottom() - ROW - NEAR * 0.5),
            pos2(screen.right() - LEFT + 14.0, screen.bottom() - 6.0),
        );
        let long = entries.len() as f32 * STEP;
        let most = (long - band.width()).max(0.0);
        let (wheel, seconds) = ui.input(|i| (i.smooth_scroll_delta(), i.stable_dt.min(0.1)));
        if ui.rect_contains_pointer(band.expand2(vec2(40.0, 30.0))) {
            self.to -= wheel.x + wheel.y;
        }
        self.to = self.to.clamp(0.0, most);
        self.moved += (self.to - self.moved) * (1.0 - (-14.0 * seconds).exp());
        if (self.to - self.moved).abs() < 0.5 {
            self.moved = self.to;
        }
        // A short row stands in the middle.
        let first = if most > 0.0 { band.left() - self.moved } else { band.center().x - long / 2.0 };
        let y = screen.bottom() - ROW;
        let mut taken = false;
        for (i, e) in entries.iter().enumerate() {
            let x = first + (i as f32 + 0.5) * STEP;
            let place = Rect::from_min_max(pos2(x - STEP / 2.0, band.top()), pos2(x + STEP / 2.0, band.bottom()));
            // Kept a little over the ends, so that a controller finds its way on.
            if !place.intersects(band.expand2(vec2(STEP, 0.0))) {
                continue;
            }
            let (kind, id) = (text_of(&e["kind"]), text_of(&e["id"]));
            let r = ui.interact(place, ui.scope_id().with((kind, id)), Sense::click_and_drag());
            kit.speak(&r, &name(kit, e), true);
            if r.clicked() || r.hovered() || r.gained_focus() {
                self.chosen = i;
            }
            if r.gained_focus() {
                let left = i as f32 * STEP;
                self.to = self.to.clamp((left + 2.0 * STEP - band.width()).max(0.0), (left - STEP).max(0.0));
            }
            taken |= r.clicked();
            quick::drags(ui, kit, &r, || Thing::new(kind, id), &icon(e));
            if i == self.chosen {
                *kit.near.borrow_mut() = Some(Thing::new(kind, id));
            }
        }
        // While one hangs on the pointer the numbers show in the same place.
        let dragged = egui::DragAndDrop::has_payload_of_type::<Thing>(ui.ctx());
        for (i, e) in entries.iter().enumerate() {
            let middle = pos2(first + (i as f32 + 0.5) * STEP, y);
            let over = ((band.left() + STEP * 0.3 - middle.x).max(middle.x - band.right() + STEP * 0.3)).max(0.0);
            let clear = 1.0 - over / (STEP * 0.6);
            if clear > 0.0 {
                let mut p = ui.painter().clone();
                p.multiply_opacity(if dragged { 0.1 } else { clear });
                self.model(ui, &p, kit, middle, i, e);
            }
        }
        // How far the row goes on.
        if most > 0.0 {
            let (y, wide) = (screen.bottom() - 6.0, 160.0);
            let from = screen.center().x - wide / 2.0;
            let p = ui.painter();
            m::line(p, pos2(from, y), pos2(from + wide, y), 1.0, m::faded(m::BONE, 0.25), false);
            let (part, at) = (band.width() / long, self.moved / long);
            m::line(p, pos2(from + wide * at, y), pos2(from + wide * (at + part), y), 2.0, m::BONE, false);
        }
        taken
    }

    fn model(&self, ui: &Ui, p: &Painter, kit: &Kit, middle: egui::Pos2, i: usize, e: &Value) {
        let here = i == self.chosen;
        let id = ui.scope_id().with(("size", i, &self.group));
        let grown = ui.ctx().animate_bool_with_time(id, here, 0.12);
        let side = egui::lerp(SIDE..=NEAR, grown);
        let on = Rect::from_center_size(middle - vec2(0.0, 6.0 * grown), Vec2::splat(side));
        let locked = !text_of(&e["locked_by"]).is_empty();
        match (locked, ready(e)) {
            (true, _) => super::guild::missing(kit, p, &icon(e), on, egui::lerp(0.7..=1.0, grown)),
            (_, false) => kit.draw_icon(p, &icon(e), on, Color32::from_gray(175)),
            _ => kit.draw_icon(p, &icon(e), on, Color32::WHITE),
        }
        if !here {
            return;
        }
        let under = middle.y + NEAR * 0.5 + 2.0;
        m::lit_line(p, pos2(middle.x - 16.0, under), pos2(middle.x + 16.0, under), 2.0, grown);
        let words = name(kit, e);
        let half = p.layout_no_wrap(words.clone(), Weight::Title.font(m::NAME), TEXT).size().x / 2.0;
        let screen = ui.ctx().content_rect();
        let x = middle.x.clamp(screen.left() + LEFT + half, screen.right() - LEFT - half);
        m::words(p, pos2(x, under + 3.0), Align::Center, &words, m::NAME, m::BONE, Weight::Title, true);
    }

    /// What can be built comes first, what is not known yet last.
    fn of_group(&self) -> Vec<Value> {
        let open = list(&self.groups).iter().find(|g| g["id"] == self.group.as_str());
        let mut all = open.map_or(vec![], |g| list(&g["entries"]).to_vec());
        all.sort_by_key(|e| !text_of(&e["locked_by"]).is_empty());
        all
    }

    /// Names that fit come first, then what digs, makes or burns something that fits, then what is built from it.
    fn fitting(&self, kit: &Kit, words: &str) -> Vec<Value> {
        let all = || list(&self.groups).iter().flat_map(|g| list(&g["entries"]));
        let fits = |kind: &str, id: &Value| kit.words.name(kind, text_of(id)).to_lowercase().contains(words);
        let rank = |e: &Value| {
            let facts = &e["facts"];
            let made = [("makes", "recipe"), ("digs", "item"), ("burns", "item")];
            if name(kit, e).to_lowercase().contains(words) {
                Some(0)
            } else if made.iter().any(|(what, kind)| list(&facts[what]).iter().any(|id| fits(kind, id))) {
                Some(1)
            } else {
                list(&e["cost"]).iter().any(|c| fits("item", &c["item"])).then_some(2)
            }
        };
        let mut found: Vec<(usize, Value)> = all().filter_map(|e| Some((rank(e)?, e.clone()))).collect();
        found.sort_by_key(|(rank, _)| *rank);
        found.into_iter().map(|(_, e)| e).collect()
    }
}

/// Whether it can be placed now: what is raised by hand gets its goods later.
fn ready(e: &Value) -> bool {
    yes(&e["can_pay"]) || yes(&e["raised"])
}

fn name(kit: &Kit, e: &Value) -> String {
    kit.words.name(text_of(&e["text"]), text_of(&e["id"]))
}

fn icon(e: &Value) -> String {
    format!("{}.{}", text_of(&e["text"]), text_of(&e["id"]))
}

/// What it takes, in the middle over the groups; for what isn't known yet, what has to be unlocked.
fn price(p: &Painter, kit: &Kit, screen: Rect, e: &Value) {
    let middle = pos2(screen.center().x, screen.bottom() - PRICE);
    let locked = text_of(&e["locked_by"]);
    if !locked.is_empty() {
        let words = kit.words.with("build.locked_card", &[("unlock", &kit.words.name("unlock", locked))]);
        m::words(p, middle - vec2(0.0, 12.0), Align::Center, &words, m::ITEM, m::DIM, Weight::Title, true);
        return;
    }
    m::costs(p, kit, middle, list(&e["cost"]), 1.0);
    let length = num(&e["facts"]["metres_per_price"]);
    if length > 0.0 {
        let words = kit.words.with("build.cost_length", &[("n", &kit.words.number(length, 1))]);
        m::words(p, middle - vec2(0.0, 48.0), Align::Center, &words, m::SENTENCE, m::DIM, Weight::Medium, true);
    }
}

/// At the right what it makes, digs or burns, as pictures, and the force it takes or gives.
fn makes(ui: &Ui, kit: &Kit, screen: Rect, e: &Value) {
    let (p, facts, w) = (ui.painter(), &e["facts"], &kit.words);
    let right = screen.right() - LEFT;
    let y = screen.bottom() - PRICE;
    let mut lines: Vec<String> = vec![];
    for (what, key) in [("power_kw", "build.uses"), ("gives_kw", "build.gives")] {
        if num(&facts[what]) > 0.0 {
            lines.push(format!("{} {}", kit.say(key), w.force(num(&facts[what]))));
        }
    }
    lines.extend(carries(kit, facts));
    if num(&facts["slots"]) > 0.0 {
        lines.push(w.with("build.short.slots", &[("n", &w.number(num(&facts["slots"]), 0))]));
    }
    let made: Vec<(&str, &str)> = [("makes", "recipe"), ("digs", "item"), ("burns", "item")]
        .iter()
        .flat_map(|(what, kind)| list(&facts[*what]).iter().map(move |id| (*kind, text_of(id))))
        .collect();
    const SMALL_ONE: f32 = 34.0;
    for (n, (kind, id)) in made.iter().take(MADE).rev().enumerate() {
        let on = Rect::from_center_size(pos2(right - (n as f32 + 0.5) * (SMALL_ONE + 6.0), y), Vec2::splat(SMALL_ONE));
        let item = if *kind == "recipe" { w.product_of(id) } else { id };
        kit.draw_icon(p, &format!("item.{item}"), on, Color32::WHITE);
        kit.tip(ui.interact(on, ui.scope_id().with(("made", n)), Sense::hover()), &w.name(kind, id));
    }
    if !lines.is_empty() {
        let at = pos2(right, y - if made.is_empty() { 12.0 } else { 42.0 });
        m::words(p, at, Align::Max, &lines.join("  ·  "), m::SENTENCE, m::DIM, Weight::Medium, true);
    }
}

fn carries(kit: &Kit, facts: &Value) -> Option<String> {
    let w = &kit.words;
    if num(&facts["carries_kw"]) > 0.0 {
        Some(w.force(num(&facts["carries_kw"])))
    } else if num(&facts["litres_per_min"]) > 0.0 {
        Some(w.with("number.litres_per_min", &[("n", &w.number(num(&facts["litres_per_min"]), 1))]))
    } else if num(&facts["per_min"]) > 0.0 {
        Some(w.with("number.per_min", &[("n", &w.number(num(&facts["per_min"]), 1))]))
    } else {
        None
    }
}
