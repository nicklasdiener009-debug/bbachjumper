//! The bag, and making by hand from it or at a station; or a chest with the bag beside it.

use super::actions::{self, About, Act, Actions};
use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Door, Next};
use egui::{pos2, vec2, Align, Align2, Color32, Id, Pos2, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

const SIDE: f32 = 60.0;
const STEP: f32 = SIDE + 7.0;
const BAG_COLUMNS: usize = 5;
/// How far one place on the shelf of the bag reaches.
const SHELF: f32 = 66.0;
/// Beside each other when a chest is open, in both together.
const MOST_COLUMNS: usize = 16;
const FEWEST_COLUMNS: usize = 6;
const MOST_ROWS: usize = 7;
const HEAD_ROOM: f32 = 38.0;

/// What was last asked for all at once, to say when a part of it stayed behind.
#[derive(Clone, Copy, PartialEq, Eq)]
enum All {
    Taken,
    Stored,
}

/// What the player did on the screen of making by hand.
#[derive(Default)]
pub struct Crafted {
    pub next: Option<Next>,
    /// The other one of the two words under the title was pressed, by its place.
    pub side: Option<usize>,
    pub close: bool,
}

/// What can be made by hand, on a bench: the list on a measured line at the left, the chosen
/// thing large on the table, and what it takes at the right. In the bag, and at a station.
#[derive(Default)]
pub struct Crafting {
    recipe: String,
    /// How often the chosen thing is to be made.
    times: u64,
    /// When the chosen thing was laid on the table.
    since: f64,
    /// The list still has to be moved to the chosen thing.
    seek: bool,
    /// Everything that can be made, with the kinds to choose between and a search; not only
    /// what one bench makes.
    whole: bool,
    /// Which kind the list shows: 0 all, 1 what there are the materials for, then `KINDS`.
    only: usize,
    search: String,
}

/// So many wishes wait at most, as `ff-players` has it.
const MOST_QUEUED: usize = 10;
/// The words to choose between, over the list.
const ONLY: [&str; 2] = ["craft.all", "craft.ready"];

impl Crafting {
    /// The one screen for everything that is made by hand, as it is opened.
    pub fn whole(&mut self) {
        (self.whole, self.only, self.seek) = (true, 0, true);
        self.search.clear();
    }

    /// Lays this recipe on the table, as if it had been pressed in the list.
    pub fn choose(&mut self, recipe: &str) {
        *self =
            Self { recipe: recipe.to_owned(), times: 1, since: 0.0, seek: true, whole: self.whole, ..Self::default() };
    }

    /// `title` names the place; `sides` are words to choose between under it, the first number
    /// being the one that shows.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        kit: &Kit,
        title: &str,
        sides: Option<(usize, [String; 2])>,
        all: &[Value],
    ) -> Crafted {
        let mut out = Crafted::default();
        let screen = ui.ctx().content_rect();
        let now = ui.input(|i| i.time);
        let p = ui.painter().clone();
        m::bench(kit, &p, screen);
        // What there are the materials for stands first, then the rest; both by kind.
        let mut shown: Vec<&Value> = all.iter().collect();
        shown.sort_by_key(|r| (num(&r["times"]) < 1.0, kind_of(r), !r["bench"].is_null()));
        let words = self.search.trim().to_lowercase();
        shown.retain(|r| {
            let of_kind = match self.only {
                0 => true,
                1 => num(&r["times"]) >= 1.0,
                n => kind_of(r) == n - 2,
            };
            of_kind
                && (words.is_empty() || kit.words.name("recipe", text_of(&r["recipe"])).to_lowercase().contains(&words))
        });
        if !shown.iter().any(|r| r["recipe"] == self.recipe.as_str()) {
            let first = shown.iter().find(|r| num(&r["times"]) >= 1.0).or(shown.first());
            self.recipe = first.map_or("", |r| text_of(&r["recipe"])).to_owned();
            self.times = 1;
            self.since = now;
        }
        let left = screen.left() + m::MARGIN;
        let right = screen.right() - m::MARGIN - m::COLUMN;
        let at = pos2(left, screen.top() + 44.0);
        m::fitted(&p, at, right - left - 24.0, title, m::PLACE, m::BONE, Weight::Fell);
        let mut top = screen.top() + 108.0;
        if let Some((open, names)) = sides {
            let mut x = left;
            for (n, name) in names.iter().enumerate() {
                let r = m::word_button(ui, kit, pos2(x, top - 14.0), name, m::ITEM, n == open, true);
                if r.clicked() && n != open {
                    out.side = Some(n);
                }
                x = r.rect.right() + 24.0;
            }
            top += 30.0;
        }
        let foot = screen.bottom() - 66.0;
        out.close = m::leave(ui, kit, pos2(left, foot), &kit.say("kit.close")).clicked();

        if self.whole {
            top = self.filters(ui, kit, pos2(left, screen.top() + 88.0));
        }
        let list_at =
            Rect::from_min_max(pos2(screen.left() + 36.0, top), pos2(screen.left() + 390.0, screen.bottom() - 84.0));
        let mut chosen = None;
        if shown.is_empty() {
            let words = kit.say(if all.is_empty() { "bag.no_recipes" } else { "craft.nothing" });
            m::wrapped(&p, pos2(left, top), 300.0, &words, m::SENTENCE, m::DIM, Weight::Medium, false);
        } else {
            chosen = self.list(ui, kit, list_at, &shown, now);
        }
        if let Some(recipe) = chosen {
            if recipe != self.recipe {
                self.recipe = recipe;
                self.times = 1;
                self.since = now;
            }
        }
        if let Some(r) = all.iter().find(|r| r["recipe"] == self.recipe.as_str()) {
            out.next = self.detail(ui, kit, r, right, now);
        }
        if let Some(stop) = making(ui, kit, pos2(screen.center().x, screen.top() + 36.0)) {
            out.next = Some(stop);
        }
        out
    }

    /// The kinds to choose between and the search, from `at` down. Returns where the list begins.
    fn filters(&mut self, ui: &mut Ui, kit: &Kit, at: Pos2) -> f32 {
        let names = ONLY.iter().copied().chain(KINDS.iter().map(|(name, _)| *name));
        let (mut x, mut y) = (at.x, at.y);
        for (n, name) in names.enumerate() {
            let words = kit.say(name);
            let font = Weight::Medium.font(m::SENTENCE);
            let wide = ui.painter().layout_no_wrap(words.clone(), font, m::BONE).size().x;
            if x + wide > at.x + 310.0 {
                (x, y) = (at.x, y + 26.0);
            }
            let r = m::word_button(ui, kit, pos2(x, y), &words, m::SENTENCE, n == self.only, true);
            if r.clicked() {
                (self.only, self.seek) = (n, true);
            }
            x = r.rect.right() + 14.0;
        }
        let place = Rect::from_min_size(pos2(at.x, y + 30.0), vec2(280.0, 30.0));
        let from = place.left_bottom();
        m::line(ui.painter(), from, place.right_bottom(), 1.0, m::faded(m::BONE, 0.45), false);
        if self.search.is_empty() {
            let at = place.min + vec2(4.0, 5.0);
            m::words(
                ui.painter(),
                at,
                Align::Min,
                &kit.say("craft.search"),
                m::SENTENCE,
                m::OFF,
                Weight::Medium,
                false,
            );
        }
        let edit = egui::TextEdit::singleline(&mut self.search)
            .char_limit(30)
            .frame(egui::Frame::NONE)
            .font(Weight::Medium.font(m::SENTENCE))
            .text_color(m::BONE)
            .desired_width(place.width() - 8.0);
        ui.put(place.shrink2(vec2(2.0, 2.0)), edit);
        place.bottom() + 12.0
    }

    /// The names, each with its picture. The line beside them has one tick for each and runs on
    /// where the list does; chalk marks the chosen one.
    fn list(&mut self, ui: &mut Ui, kit: &Kit, on: Rect, shown: &[&Value], now: f64) -> Option<String> {
        let mut chosen = None;
        inside(ui, on, "crafts", |ui| {
            ui.set_clip_rect(on);
            let area = egui::ScrollArea::vertical()
                .id_salt("crafts")
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
            area.show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let x = on.left() + 12.0;
                let mut last = None;
                let mut ends: Option<(f32, f32)> = None;
                for r in shown {
                    let ready = num(&r["times"]) >= 1.0;
                    let group = if ready { "bag.ready" } else { KINDS[kind_of(r)].0 };
                    if last.replace(group) != Some(group) {
                        let (head, _) = ui.allocate_exact_size(vec2(on.width(), 24.0), Sense::hover());
                        let words = kit.say(group);
                        let at = pos2(on.left() + 36.0, head.top() + 5.0);
                        let mut p = ui.painter().clone();
                        p.multiply_opacity(((on.bottom() - head.top()) / 70.0).clamp(0.0, 1.0));
                        m::words(&p, at, Align::Min, &words, m::LEAST, m::FAINT, Weight::Medium, false);
                    }
                    let (row, _) = ui.allocate_exact_size(vec2(on.width(), 46.0), Sense::hover());
                    let id = text_of(&r["recipe"]);
                    let here = id == self.recipe;
                    let press = ui.interact(row, ui.scope_id().with(id), Sense::click());
                    let name = kit.words.name("recipe", id);
                    let near = press.hovered() || press.has_focus();
                    if press.has_focus() || here && std::mem::take(&mut self.seek) {
                        press.scroll_to_me(None);
                    }
                    // What goes on below the foot fades out.
                    let mut p = ui.painter().clone();
                    p.multiply_opacity(((on.bottom() - row.top()) / 70.0).clamp(0.25, 1.0));
                    let middle = row.center().y;
                    let picture = Rect::from_center_size(pos2(on.left() + 56.0, middle), Vec2::splat(40.0));
                    let tint = match (ready, here) {
                        (true, _) => Color32::WHITE,
                        (false, true) => Color32::from_white_alpha(180),
                        (false, false) => Color32::from_white_alpha(97),
                    };
                    let item = format!("item.{}", text_of(&r["outputs"][0]["item"]));
                    kit.draw_icon(&p, &item, picture, tint);
                    let size = if here { m::NAME } else { m::ITEM };
                    let colour = match (ready, here) {
                        (true, _) => m::BONE,
                        (false, true) => m::FAINT,
                        (false, false) => m::OFF,
                    };
                    let bench = r["bench"].as_str();
                    let lift = if bench.is_some() { 7.0 } else { 0.0 };
                    let at = pos2(on.left() + 92.0, middle - size * 0.55 - lift);
                    let words = m::fitted(&p, at, 214.0, &name, size, colour, Weight::Fell);
                    if let Some(bench) = bench {
                        let at = pos2(at.x, middle + 6.0);
                        let at_bench = kit.words.with("bag.bench", &[("machine", &kit.words.name("machine", bench))]);
                        m::words(&p, at, Align::Min, &at_bench, m::LEAST - 1.0, m::FAINT, Weight::Medium, false);
                    }
                    if near && !here {
                        let y = words.bottom();
                        m::line(&p, pos2(words.left(), y), pos2(words.right(), y), 1.0, m::faded(m::BONE, 0.7), false);
                    }
                    if ready {
                        let n = kit.words.number(num(&r["times"]), 0);
                        let at = pos2(on.left() + 336.0, middle - 9.0);
                        m::words(&p, at, Align::Max, &n, m::LEAST, m::FAINT, Weight::Medium, false);
                    }
                    m::line(&p, pos2(x - 6.0, middle), pos2(x, middle), 1.0, m::faded(m::BONE, 0.5), false);
                    ends = Some((ends.map_or(middle, |e| e.0), middle));
                    if here {
                        let drawn = ((now - self.since) / m::DRAWN) as f32;
                        let from = pos2(x + 0.5, middle - 20.0);
                        m::chalk(kit, &p, from, from + vec2(0.0, 40.0), m::STROKE, drawn);
                    }
                    kit.speak(&press, &name, true);
                    if press.clicked() {
                        chosen = Some(id.to_owned());
                    }
                }
                if let Some((first, last)) = ends {
                    let (a, b) = (pos2(x + 0.5, first), pos2(x + 0.5, last));
                    m::line(ui.painter(), a, b, 1.0, m::faded(m::BONE, 0.5), false);
                }
            });
        });
        chosen
    }

    /// The chosen thing on the table, what it is and takes at the right, how many on a line
    /// below it, and the button that does it.
    fn detail(&mut self, ui: &mut Ui, kit: &Kit, r: &Value, x: f32, now: f64) -> Option<Next> {
        let p = ui.painter().clone();
        let screen = ui.ctx().content_rect();
        let w = &kit.words;
        let outputs = list(&r["outputs"]);
        let none = Value::Null;
        let first = outputs.first().unwrap_or(&none);
        let item = text_of(&first["item"]);
        let fade = ((now - self.since) / 0.2).clamp(0.0, 1.0) as f32;
        let middle = pos2(screen.center().x - 8.0, screen.top() + screen.height() * 0.52);
        let side = 350.0f32.min(screen.height() * 0.5);
        m::thing(kit, &p, middle, side, &format!("item.{item}"), fade);

        let name = w.name("recipe", text_of(&r["recipe"]));
        let at = pos2(x, screen.top() + 40.0);
        m::fitted(&p, at, m::COLUMN, &name, m::THING, m::BONE, Weight::Fell);
        let mut y = screen.top() + 112.0;
        let about = w.text("item", item, "description");
        if !about.is_empty() {
            let on = m::wrapped(&p, pos2(x, y), m::COLUMN, about, m::SENTENCE, m::DIM, Weight::Medium, false);
            y += on.height() + 4.0;
        }
        let gives: Vec<String> = outputs
            .iter()
            .map(|o| {
                let key = if yes(&o["by_product"]) { "bag.also" } else { "bag.gives" };
                let name = w.name("item", text_of(&o["item"]));
                w.with(key, &[("n", &w.number(num(&o["amount"]), 0)), ("name", &name)])
            })
            .collect();
        let gives = gives.join("  ·  ");
        let on = m::wrapped(&p, pos2(x, y), m::COLUMN, &gives, m::LEAST + 1.0, m::FAINT, Weight::Regular, false);
        y += on.height();

        let button = Rect::from_min_size(pos2(x, screen.bottom() - 154.0), vec2(m::COLUMN, 60.0));
        // Where its bench is in reach, it is made like anything else.
        let bench = r["bench"].as_str().filter(|_| !yes(&r["near"])).map(|b| w.name("machine", b));
        let most = num(&r["times"]).max(0.0) as u64;
        self.times = self.times.clamp(1, most.max(1));
        let times = self.times as f64;

        // What it takes: each with its picture, and how much of what one has this uses.
        let inputs = list(&r["inputs"]);
        let start = (y + 16.0).max(screen.top() + 196.0);
        let note = if bench.is_some() { 48.0 } else { 0.0 };
        let tall = ((button.top() - 8.0 - note - start) / inputs.len().max(1) as f32).min(100.0);
        let mut short = None;
        for (n, i) in inputs.iter().enumerate() {
            let top = start + n as f32 * tall;
            let id = text_of(&i["item"]);
            let (have, need) = (num(&i["have"]), num(&i["need"]) * times);
            let big = (tall - 14.0).min(80.0);
            let picture = Rect::from_center_size(pos2(x + 34.0, top + tall * 0.34), Vec2::splat(big));
            kit.draw_icon(&p, &format!("item.{id}"), picture, Color32::WHITE);
            let name = w.name("item", id);
            let line = top + (tall * 0.5).min(50.0);
            // How much is at the right, the name takes the room left of it.
            let (strong, weak, colour) = if have >= need {
                (w.amount(id, need), w.with("bag.of_yours", &[("n", &w.amount(id, have))]), m::FAINT)
            } else {
                short.get_or_insert((w.amount(id, need - have), name.clone()));
                (w.amount(id, have), w.with("bag.of_needed", &[("n", &w.amount(id, need))]), m::DIM)
            };
            let end = x + m::COLUMN;
            let on =
                m::words(&p, pos2(end, line - 26.0), Align::Max, &weak, m::LEAST + 1.0, colour, Weight::Medium, false);
            let at = pos2(on.left() - 4.0, line - 32.0);
            let on = m::words(&p, at, Align::Max, &strong, 22.0, m::BONE, Weight::Bold, false);
            let at = pos2(x + 92.0, line - 36.0);
            m::fitted(&p, at, on.left() - at.x - 8.0, &name, 23.0, m::BONE, Weight::Fell);
            let from = pos2(x + 92.0, line);
            let long = m::COLUMN - 92.0;
            m::rule(&p, from, long, 1, 6.0, 0.7, false);
            let part = (have.min(need) / have.max(need).max(1.0)) as f32;
            m::chalk(kit, &p, from, from + vec2(long * part, 0.0), m::STROKE, 1.0);
        }

        // How many: the line is as long as what one has allows; drag it or step it.
        let out = num(&first["amount"]).max(1.0);
        let can = most >= 1;
        let long = (screen.width() - 2.0 * 448.0 - 20.0).clamp(220.0, 364.0);
        let from = pos2(middle.x - long / 2.0, screen.bottom() - 118.0);
        let whole = most.max(1) as usize;
        // One tick for each time, as long as they can be told apart.
        let each = whole.div_ceil(48);
        let parts = (whole / each).max(1);
        let strength = if can { 0.85 } else { 0.4 };
        let colour = m::faded(m::BONE, strength);
        m::line(&p, from, from + vec2(long, 0.0), 1.0, colour, false);
        for i in 0..=parts {
            let at = from.x + (long - 1.0) * i as f32 / parts as f32 + 0.5;
            let high = if parts.is_multiple_of(4) && i.is_multiple_of(parts / 4) { 12.0 } else { 6.0 };
            m::line(&p, pos2(at, from.y - high), pos2(at, from.y), 1.0, colour, false);
        }
        if can {
            let drag = Rect::from_min_max(from - vec2(8.0, 16.0), from + vec2(long + 8.0, 14.0));
            let r = ui.interact(drag, ui.scope_id().with("amount"), Sense::click_and_drag());
            if let Some(at) = r.interact_pointer_pos().filter(|_| r.clicked() || r.dragged()) {
                let part = ((at.x - from.x) / long).clamp(0.0, 1.0);
                self.times = ((part * most as f32).round() as u64).clamp(1, most);
            }
            let end = from + vec2(long * self.times as f32 / most as f32, 0.0);
            let drawn = ((now - self.since) / m::DRAWN) as f32;
            m::chalk(kit, &p, from, end, 5.0, drawn);
        }
        let reach = if can { long * self.times as f32 / most as f32 } else { 0.0 };
        let value = w.number(self.times as f64 * out, 0);
        let at = pos2(from.x + reach.clamp(12.0, long - 62.0), from.y - 56.0);
        let colour = if can { m::BONE } else { m::OFF };
        m::words(&p, at, Align::Center, &value, 35.0, colour, Weight::Fell, false);
        if can {
            // The end of the line: as many as can be.
            let all = w.number(most as f64 * out, 0);
            let at = pos2(from.x + long, from.y - 34.0);
            let on = m::words(&p, at, Align::Max, &all, m::SENTENCE, m::FAINT, Weight::Medium, false);
            let r = ui.interact(on.expand(6.0), ui.scope_id().with("max"), Sense::click());
            if r.hovered() || r.has_focus() {
                m::line(&p, on.left_bottom(), on.right_bottom(), 1.0, m::BONE, false);
            }
            kit.speak(&r, &kit.say("bag.max"), self.times < most);
            if r.clicked() {
                self.times = most;
            }
        }
        for (x, sign, on) in [(from.x - 34.0, "−", self.times > 1), (from.x + long + 34.0, "+", self.times < most)] {
            let middle = pos2(x, from.y - 6.0);
            let sense = if on { Sense::click() } else { Sense::hover() };
            let r = ui.interact(Rect::from_center_size(middle, Vec2::splat(34.0)), ui.scope_id().with(sign), sense);
            let near = on && (r.hovered() || r.has_focus());
            let colour = if near { Color32::WHITE } else { m::faded(m::BONE, if on { 1.0 } else { 0.35 }) };
            let wide = if near { 3.0 } else { 2.0 };
            m::line(&p, middle - vec2(8.0, 0.0), middle + vec2(8.0, 0.0), wide, colour, false);
            if sign == "+" {
                m::line(&p, middle - vec2(0.0, 8.0), middle + vec2(0.0, 8.0), wide, colour, false);
            }
            kit.speak(&r, sign, on);
            if r.clicked() {
                self.times = if sign == "+" { self.times + 1 } else { self.times - 1 };
            }
        }

        let full = kit.making.len() >= MOST_QUEUED;
        let words = match (&bench, &short) {
            (Some(bench), _) => w.with("bag.bench.button", &[("machine", bench)]),
            _ if full => kit.say("craft.queue_full"),
            (None, Some((n, name))) if !can => w.with("bag.short", &[("n", n), ("name", name)]),
            _ => w.with("bag.make", &[("n", &w.number(self.times as f64 * out, 0))]),
        };
        let go = m::main_button(ui, kit, button, &words, can && bench.is_none() && !full);
        if bench.is_some() {
            let about = w.with("bag.bench.about", &[("key", &kit.use_key)]);
            let at = pos2(x, button.top() - 46.0);
            m::wrapped(&p, at, m::COLUMN, &about, m::LEAST + 1.0, m::DIM, Weight::Medium, false);
        }
        let each = num(&r["seconds"]);
        let takes = [
            w.with("bag.takes", &[("n", &w.number(each * self.times as f64, 1))]),
            w.with("bag.seconds", &[("n", &w.number(each, 1))]),
        ]
        .join("  ·  ");
        let at = pos2(x, button.bottom() + 16.0);
        m::words(&p, at, Align::Min, &takes, m::LEAST + 1.0, m::FAINT, Weight::Medium, false);
        go.clicked().then(|| Next::Wish(json!({"do": "craft_by_hand", "recipe": r["recipe"], "times": self.times})))
    }
}

#[derive(Default)]
pub struct Bag {
    /// The chest that is open, or none for the bag alone.
    chest_id: Option<u64>,
    bag: Value,
    chest: Value,
    /// The clock and the safe pocket of an expedition, or null at home.
    trip: Value,
    /// The clockwork spider that can be set down or steered on, or null.
    spider: Value,
    item: String,
    /// What can be eaten and drunk.
    fare: Value,
    /// When the chosen thing was chosen.
    since: f64,
    /// The list of what can be done with a thing.
    actions: Option<Actions>,
    /// Everything that is made from the chosen thing is shown, as the book answered.
    uses: Option<Value>,
    /// What that list needs: weapons and armour, and what can be built.
    gear: Value,
    build: Value,
    all: Option<All>,
    /// The cart rounds are shown instead of the yard's load.
    rounds: bool,
    /// The horse or cart shown was asked to go back into the bag.
    gave: bool,
    /// What is open turned out to be a parcel: once it is empty, it is gone, and the screen with it.
    parcel: bool,
    offer: super::rounds::Draft,
    /// What the villages make is shown instead of the chest, with what is searched for there.
    village: Option<String>,
    villages: Value,
    /// The recipes of a Blending Vat are shown instead of its goods, with the one being put together.
    vat: Option<super::vat::Draft>,
    vats: Value,
}

impl Bag {
    /// Opens on a chest or on the bag alone.
    pub fn turn_to(&mut self, chest_id: Option<u64>) {
        *self = Self { chest_id, ..Self::default() };
    }

    pub fn refresh(&mut self, door: &dyn Door) {
        self.bag = door.ask(&json!({"ask": "bag"}));
        self.trip = door.ask(&json!({"ask": "expedition"}));
        self.spider = door.ask(&json!({"ask": "spider"}));
        if self.chest_id.is_none() {
            self.fare = door.ask(&json!({"ask": "trades"}))["fare"].take();
        }
        if self.actions.is_some() {
            self.gear = door.ask(&json!({"ask": "gear"}));
            self.build = door.ask(&json!({"ask": "build_menu"}));
        }
        if self.uses.is_some() {
            self.uses = Some(door.ask(&json!({"ask": "book", "item": self.item})));
        }
        if let Some(entity) = self.chest_id {
            self.chest = door.ask(&json!({"ask": "chest", "entity": entity}));
            self.parcel |= yes(&self.chest["parcel"]);
            if self.village.is_some() {
                self.villages = door.ask(&json!({"ask": "village", "entity": entity}));
            }
            if let Some(draft) = &self.vat {
                self.vats = door.ask(&json!({"ask": "vat", "entity": entity, "draft": draft.parts}));
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        if self.chest_id.is_none() {
            return self.show_bag(ui, kit);
        }
        if self.parcel && !yes(&self.chest["parcel"]) {
            return Next::Close;
        }
        if self.chest["machine"].is_null() && !self.parcel && !yes(&self.chest["cellar"]) {
            if self.gave {
                return Next::Close;
            }
            let w = kit.window(ui, &kit.say("bag.inside"), vec2(620.0, 220.0));
            kit.write_in(ui.painter(), w.room.min, w.room.width(), &kit.say("bag.gone"), BIG, TEXT, Weight::Medium);
            return if w.closed { Next::Close } else { Next::Stay };
        }
        if self.rounds && !self.chest["rounds"].is_null() {
            let yard = self.chest_id.unwrap_or_default();
            let (next, back) =
                super::rounds::show(ui, kit, yard, &self.chest["rounds"], &self.chest["stacks"], &mut self.offer);
            self.rounds = !back;
            return next;
        }
        if let Some(search) = self.village.as_mut().filter(|_| yes(&self.chest["village"])) {
            let chest = self.chest_id.unwrap_or_default();
            let (next, back) = super::village::show(ui, kit, chest, &self.villages, search);
            if back {
                self.village = None;
            }
            return next;
        }
        if let Some(draft) = self.vat.as_mut().filter(|_| yes(&self.chest["vat"])) {
            let chest = self.chest_id.unwrap_or_default();
            let (next, back) = super::vat::show(ui, kit, chest, &self.vats, draft);
            if back {
                self.vat = None;
            }
            return next;
        }
        if num(&self.chest["slots"]) == 0.0 && !self.parcel {
            return self.show_tank(ui, kit);
        }
        self.show_chest(ui, kit)
    }

    // The bag alone

    fn show_bag(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let trip = !self.trip["pocket"].is_null();
        let screen = ui.ctx().content_rect();
        let now = ui.input(|i| i.time);
        let p = ui.painter().clone();
        m::bench(kit, &p, screen);
        let stacks = list(&self.bag["stacks"]).to_vec();
        if !stacks.iter().any(|s| s["item"] == self.item.as_str()) {
            self.item = stacks.first().map_or("", |s| text_of(&s["item"])).to_owned();
            self.since = now;
            self.uses = None;
        }
        if self.actions.as_ref().is_some_and(|a| !stacks.iter().any(|s| s["item"] == a.item.as_str())) {
            self.actions = None;
        }
        let left = screen.left() + m::MARGIN;
        let x = screen.right() - m::MARGIN - m::COLUMN;
        let title = kit.say("bag.title");
        m::words(&p, pos2(left, screen.top() + 44.0), Align::Min, &title, m::PLACE, m::BONE, Weight::Fell, false);
        let at = pos2(left, screen.top() + 94.0);
        let sort = m::word_button(ui, kit, at, &kit.say("bag.sort"), m::ITEM, false, true);
        let mut spider_next = None;
        let mut to_craft = false;
        // The way to making things: the one solid button at the foot of the column.
        if !trip {
            let place = Rect::from_min_size(pos2(x, screen.bottom() - 118.0), vec2(m::COLUMN, 56.0));
            if m::main_button(ui, kit, place, &kit.say("bag.craft"), true).clicked() {
                to_craft = true;
            }
            if self.spider["waits"].is_boolean() {
                let at = pos2(sort.rect.right() + 24.0, screen.top() + 94.0);
                spider_next = super::spider::button(ui, kit, &self.spider, at);
            }
        }
        let close = m::leave(ui, kit, pos2(left, screen.bottom() - 66.0), &kit.say("kit.close")).clicked();
        let mut next = if close { Next::Close } else { Next::Stay };
        next = spider_next.unwrap_or(next);
        if to_craft {
            next = Next::Open(crate::Screen::Craft);
        }
        if sort.clicked() {
            next = arrange(None, sorted(kit, &stacks));
        }

        // The shelf.
        let shelf_at = Rect::from_min_max(
            pos2(left - 2.0, screen.top() + 128.0),
            pos2(left + BAG_COLUMNS as f32 * SHELF + 12.0, screen.bottom() - 84.0),
        );
        let mut touched = Touched::default();
        inside(ui, shelf_at, "bag slots", |ui| {
            ui.set_clip_rect(shelf_at.expand2(vec2(0.0, 4.0)));
            let area = egui::ScrollArea::vertical().id_salt("bag slots").auto_shrink([false, false]);
            area.show(ui, |ui| {
                let drawn = (now - self.since) / m::DRAWN;
                let tips = self.actions.is_none();
                touched = shelf(ui, kit, "bag.carry", &self.bag, Some(&self.item), true, drawn, tips);
            });
        });
        if let Some((i, _)) = touched.pressed {
            let item = text_of(&stacks[i]["item"]);
            if item != self.item {
                self.item = item.to_owned();
                self.since = now;
                self.uses = None;
            }
            self.actions = Some(Actions::open(item, num(&stacks[i]["amount"]) as u64, touched.at));
            next = Next::Ask;
        }
        if let Some(order) = touched.moved.and_then(|(from, to)| moved(&stacks, from, to)) {
            next = arrange(None, order);
        }

        // How full, one line at the foot.
        let count = slots_of(&self.bag);
        let long = (screen.width() - 2.0 * 448.0 - 20.0).clamp(220.0, 364.0);
        let from = pos2(screen.center().x - long / 2.0, screen.bottom() - 52.0);
        let used = kit.words.with("bag.used", &[("n", &stacks.len().to_string()), ("slots", &count.to_string())]);
        let at = pos2(screen.center().x, from.y - 30.0);
        m::words(&p, at, Align::Center, &used, m::LEAST + 1.0, m::DIM, Weight::Medium, false);
        m::rule(&p, from, long, if count <= 60 { count.max(1) } else { 4 }, 7.0, 0.85, false);
        let full = stacks.len() as f32 / count.max(1) as f32;
        m::chalk(kit, &p, from, from + vec2(long * full.min(1.0), 0.0), m::STROKE, 1.0);

        // The chosen one large on the table, and what it is at the right.
        let lift = if trip { 0.36 } else { 0.5 };
        let middle = pos2(screen.center().x - 8.0, screen.top() + screen.height() * lift);
        let mut y = screen.top() + 40.0;
        let mut used = None;
        if !self.item.is_empty() {
            let side = 350.0f32.min(screen.height() * if trip { 0.42 } else { 0.55 });
            let fade = ((now - self.since) / 0.2).clamp(0.0, 1.0) as f32;
            m::thing(kit, &p, middle, side, &format!("item.{}", self.item), fade);
            let name = kit.words.name("item", &self.item);
            m::fitted(&p, pos2(x, y), m::COLUMN, &name, m::THING, m::BONE, Weight::Fell);
            y += 72.0;
            if let Some(book) = &self.uses {
                let foot = screen.bottom() - if trip { 40.0 } else { 134.0 };
                let on = Rect::from_min_max(pos2(x, y), pos2(x + m::COLUMN, foot));
                let (recipe, close) = actions::uses(ui, kit, on, book);
                used = recipe;
                if close {
                    self.uses = None;
                }
            }
            let about = kit.words.text("item", &self.item, "description");
            if !about.is_empty() && self.uses.is_none() {
                let on = m::wrapped(&p, pos2(x, y), m::COLUMN, about, m::SENTENCE, m::DIM, Weight::Medium, false);
                y += on.height() + 12.0;
            }
            let have = kit.words.amount(&self.item, total(&stacks, &self.item));
            let have = kit.words.with("bag.carried", &[("n", &have)]);
            if self.uses.is_none() {
                m::words(&p, pos2(x, y), Align::Min, &have, m::ITEM, m::BONE, Weight::Fell, false);
            }
            y += 44.0;
            // Out there nothing is eaten: the server takes no such wish from a trip.
            let fare = list(&self.fare)
                .iter()
                .find(|f| f["item"] == self.item.as_str())
                .filter(|_| !trip && self.uses.is_none());
            if let Some(fare) = fare {
                let words = kit.say(if yes(&fare["drink"]) { "trades.drink" } else { "trades.eat" });
                let place = Rect::from_min_size(pos2(x, y), vec2(m::COLUMN, 52.0));
                if m::main_button(ui, kit, place, &words, true).clicked() {
                    next = Next::Wish(json!({"do": "eat", "item": self.item}));
                }
            }
        }
        if trip && self.uses.is_none() {
            next = self.on_a_trip(ui, kit, pos2(x, y.max(screen.top() + 240.0))).unwrap_or(next);
        }
        if let Some(stop) = making(ui, kit, pos2(screen.center().x, screen.top() + 36.0)) {
            next = stop;
        }
        // Over everything else.
        if let Some(mut menu) = self.actions.take() {
            let about = About {
                by_hand: list(&self.bag["by_hand"]),
                fare: &self.fare,
                gear: &self.gear,
                build: &self.build,
                have: total(&stacks, &menu.item) as u64,
                room: (stacks.len() as f64) < num(&self.bag["slots"]),
                trip,
            };
            let (chosen, stays) = menu.show(ui, kit, &about);
            match chosen {
                Some(Act::Make(recipe)) => used = Some(recipe),
                Some(Act::Uses) => {
                    self.uses = Some(Value::Null);
                    next = Next::Ask;
                }
                Some(Act::Treat) => next = Next::Open(crate::Screen::Health),
                Some(Act::Build) => next = Next::Open(crate::Screen::Build),
                Some(act) => next = actions::wish(&act, &menu.item).map_or(next, Next::Wish),
                None => {}
            }
            if stays {
                self.actions = Some(menu);
            }
        }
        if let Some(recipe) = used {
            next = Next::Craft(recipe);
        }
        next
    }

    // On an expedition

    /// The safe pocket under the table, and what can be done with the chosen things at `at`.
    fn on_a_trip(&self, ui: &mut Ui, kit: &Kit, at: Pos2) -> Option<Next> {
        let pocket = &self.trip["pocket"];
        let wish = |what: &str, item: &str, amount: f64| {
            Some(Next::Wish(json!({"do": what, "item": item, "amount": amount as u64})))
        };
        let mut next = None;
        let screen = ui.ctx().content_rect();
        let p = ui.painter().clone();
        let wide = BAG_COLUMNS as f32 * SHELF;
        let mut under =
            Rect::from_min_size(pos2(screen.center().x - wide / 2.0, screen.bottom() - 290.0), vec2(wide + 8.0, 200.0));
        let title = kit.say("bag.pocket");
        let head = pos2(screen.center().x, under.top());
        m::words(&p, head, Align::Center, &title, m::NAME, m::BONE, Weight::Fell, false);
        under.min.y += 34.0;
        let count = slots_of(pocket);
        let rows = count.div_ceil(BAG_COLUMNS).clamp(1, 2);
        let grid = Rect::from_min_size(under.min, vec2(under.width(), rows as f32 * SHELF + 4.0));
        let mut touched = Touched::default();
        inside(ui, grid, "bag.pocket", |ui| {
            let area = egui::ScrollArea::vertical().id_salt("pocket").auto_shrink([false, false]);
            area.show(ui, |ui| touched = shelf(ui, kit, "bag.pocket", pocket, None, false, 1.0, true));
        });
        if let Some((i, half)) = touched.pressed {
            let stack = &pocket["stacks"][i];
            let amount = num(&stack["amount"]);
            next = wish("unpocket", text_of(&stack["item"]), if half { (amount / 2.0).ceil() } else { amount });
        }
        let about = pos2(screen.center().x - 190.0, grid.bottom() + 8.0);
        let words = kit.say("bag.pocket.about");
        m::wrapped(&p, about, 380.0, &words, m::LEAST + 1.0, m::DIM, Weight::Medium, false);
        if self.item.is_empty() {
            return next;
        }
        let have = total(list(&self.bag["stacks"]), &self.item);
        let stack = list(&self.bag["stacks"]).iter().find(|s| s["item"] == self.item.as_str());
        let one = stack.map_or(1.0, |s| num(&s["amount"]));
        let mut y = at.y;
        for (what, words) in [("pocket", "bag.pocket.in"), ("drop", "bag.drop")] {
            for n in [one, have] {
                let amount = kit.words.amount(&self.item, n);
                let words = kit.words.with(words, &[("amount", &amount)]);
                let pressed = if what == "pocket" && n == one {
                    let place = Rect::from_min_size(pos2(at.x, y), vec2(m::COLUMN, 52.0));
                    y += 64.0;
                    m::main_button(ui, kit, place, &words, true).clicked()
                } else {
                    let r = m::word_button(ui, kit, pos2(at.x, y), &words, m::ITEM, false, true);
                    y += 34.0;
                    r.clicked()
                };
                if pressed {
                    next = wish(what, &self.item, n);
                }
                // when the first stack is all there is, one button does
                if have <= one {
                    break;
                }
            }
        }
        let about = kit.say("bag.drop.about");
        m::wrapped(&p, pos2(at.x, y + 6.0), m::COLUMN, &about, m::LEAST + 1.0, m::FAINT, Weight::Regular, false);
        next
    }

    // A chest and the bag

    fn show_chest(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        // With large letters there is room for fewer.
        let both = ((ui.ctx().content_rect().width() - 146.0) / STEP) as usize;
        let both = both.clamp(2 * FEWEST_COLUMNS, MOST_COLUMNS);
        let (columns, rows) = share_columns(slots_of(&self.chest), slots_of(&self.bag), both);
        let size = vec2(both as f32 * STEP + 126.0, HEAD_ROOM + rows as f32 * STEP + 212.0);
        // A horse or a hand cart is no chest, but opens the same way.
        let vehicle = self.chest["of"] == "transport";
        let of = if vehicle { "transport" } else { "machine" };
        let title = match self.parcel {
            true => kit.say("parcel.title"),
            _ if yes(&self.chest["cellar"]) => kit.say("cellar.title"),
            false => kit.words.name(of, text_of(&self.chest["machine"])),
        };
        let w = kit.window(ui, &title, size);
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let hint = cut_bottom(&mut room, 20.0);
        if !self.chest["rounds"].is_null() {
            let button = Rect::from_min_size(hint.left_top() - vec2(0.0, 8.0), vec2(150.0, 28.0));
            if kit
                .button_at(ui, button, &kit.say(super::rounds::title(&self.chest["rounds"])), Kind::Plain, true)
                .clicked()
            {
                self.rounds = true;
            }
        }
        if yes(&self.chest["village"]) {
            let place = Rect::from_min_size(hint.right_top() - vec2(170.0, 8.0), vec2(170.0, 28.0));
            if kit.button_at(ui, place, &kit.say("village.open"), Kind::Plain, true).clicked() {
                self.village = Some(String::new());
            }
        }
        if yes(&self.chest["vat"]) {
            let place = Rect::from_min_size(hint.right_top() - vec2(170.0, 8.0), vec2(170.0, 28.0));
            if kit.button_at(ui, place, &kit.say("vat.open"), Kind::Plain, true).clicked() {
                self.vat = Some(Default::default());
            }
        }
        if vehicle {
            let button = Rect::from_min_size(hint.left_top() - vec2(0.0, 8.0), vec2(150.0, 28.0));
            if kit.button_at(ui, button, &kit.say("bag.give_back"), Kind::Plain, true).clicked() {
                self.gave = true;
                next = Next::Wish(json!({"do": "give_back", "entity": self.chest_id}));
            }
        }
        let gives = &self.chest["gives"];
        let words = match (self.parcel, gives.is_null()) {
            (true, _) => kit.say("parcel.hint"),
            _ if yes(&self.chest["cellar"]) => kit.say("cellar.hint"),
            (_, true) => kit.say("bag.hint"),
            _ => {
                let (worth, each) = (num(&gives["worth"]), num(&gives["each"]).max(1.0));
                let n = |v: f64| kit.words.number(v, 0);
                let (soon, worth_, each_) = (n((worth / each).floor()), n(worth), n(each));
                let item = kit.words.name("item", text_of(&gives["item"]));
                let key = if worth < each { "bag.worth_more" } else { "bag.worth" };
                kit.words.with(key, &[("n", &soon), ("worth", &worth_), ("each", &each_), ("item", &item)])
            }
        };
        kit.write(ui.painter(), hint.center(), Align2::CENTER_CENTER, &words, SMALL, SOFT, Weight::Regular);
        let mut inside_ = cut_left(&mut room, columns as f32 * STEP + 6.0);
        room = cut_right(&mut room, (both - columns) as f32 * STEP + 6.0);

        let mut inside_foot = cut_bottom(&mut inside_, 36.0);
        let mut bag_foot = cut_bottom(&mut room, 36.0);
        // What a parcel or a horse carries lies as it was put in.
        let arranges = !self.parcel && !vehicle;
        for (foot, place, answer) in [(&mut inside_foot, self.chest_id, &self.chest), (&mut bag_foot, None, &self.bag)]
        {
            if !arranges && place.is_some() {
                continue;
            }
            let button = cut_right(foot, 74.0);
            foot.max.x -= 6.0;
            let stacks = list(&answer["stacks"]);
            let id = ui.scope_id().with(("sort", place));
            if ui.push_id(id, |ui| kit.button_at(ui, button, &kit.say("bag.sort"), Kind::Plain, true)).inner.clicked() {
                next = arrange(place, sorted(kit, stacks));
            }
        }
        for (way, title, place, answer, columns) in
            [("take", "bag.inside", inside_, &self.chest, columns), ("put", "bag.bag", room, &self.bag, both - columns)]
        {
            let movable = way == "put" || arranges;
            let touched = slots(ui, kit, place, title, answer, columns, None, movable);
            if let Some(order) = touched.moved.and_then(|(from, to)| moved(list(&answer["stacks"]), from, to)) {
                next = arrange(self.chest_id.filter(|_| way == "take"), order);
            }
            // Nothing can be put into a parcel.
            if let Some((i, half)) = touched.pressed.filter(|_| !(self.parcel && way == "put")) {
                let stack = &answer["stacks"][i];
                let amount = num(&stack["amount"]);
                let amount = if half { (amount / 2.0).ceil() } else { amount };
                next = Next::Wish(
                    json!({"do": way, "entity": self.chest_id, "item": stack["item"], "amount": amount as u64}),
                );
            }
        }

        let held = list(&self.chest["stacks"]);
        let carried = list(&self.bag["stacks"]);
        let shared: Vec<&str> =
            items(carried).into_iter().filter(|item| held.iter().any(|s| s["item"] == *item)).collect();
        // What was asked for all at once and is still there had no room.
        match self.all.take() {
            Some(All::Taken) if !held.is_empty() => {
                next = Next::Say(if self.parcel { "parcel.stayed" } else { "bag.some_stayed" })
            }
            Some(All::Stored) if !shared.is_empty() => next = Next::Say("bag.some_kept"),
            _ => {}
        }
        if kit.button_at(ui, inside_foot, &kit.say("bag.take_all"), Kind::Main, !held.is_empty()).clicked() {
            self.all = Some(All::Taken);
            next = self.each("take", &items(held), held);
        }
        if !self.parcel {
            let store = kit.button_at(ui, bag_foot, &kit.say("bag.store_same"), Kind::Plain, !shared.is_empty());
            if store.clicked() {
                self.all = Some(All::Stored);
                next = self.each("put", &shared, carried);
            } else if shared.is_empty() {
                kit.tip(store, &kit.say("bag.store_same_none"));
            }
        }
        next
    }

    fn each(&self, way: &str, what: &[&str], from: &[Value]) -> Next {
        let wish =
            |item: &&str| json!({"do": way, "entity": self.chest_id, "item": item, "amount": total(from, item) as u64});
        Next::Wishes(what.iter().map(wish).collect())
    }

    fn show_tank(&self, ui: &mut Ui, kit: &Kit) -> Next {
        let title = kit.words.name("machine", text_of(&self.chest["machine"]));
        let w = kit.window(ui, &title, vec2(700.0, 300.0));
        let most = num(&self.chest["tank_l"]);
        inside(ui, w.room, "tank", |ui| {
            let stacks = list(&self.chest["stacks"]);
            if stacks.is_empty() {
                kit.text(ui, kit.say("bag.tank_empty"), BIG, TEXT, Weight::Medium);
            }
            for s in stacks {
                let (item, amount) = (text_of(&s["item"]), num(&s["amount"]));
                let (on, _) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), Sense::hover());
                let p = ui.painter();
                let picture = Rect::from_center_size(on.left_center() + vec2(40.0, 0.0), Vec2::splat(76.0));
                kit.draw_icon(p, &format!("item.{item}"), picture, Color32::WHITE);
                let left = pos2(picture.right() + 16.0, on.top() + 12.0);
                let name = kit.words.name("item", item);
                kit.write(p, left, Align2::LEFT_TOP, &name, BIG, HEAD, Weight::Bold);
                let words = kit.words.with(
                    "bag.tank_of",
                    &[("amount", &kit.words.amount(item, amount)), ("most", &kit.words.amount(item, most))],
                );
                kit.write(p, pos2(on.right(), left.y + 2.0), Align2::RIGHT_TOP, &words, BODY, TEXT, Weight::Bold);
                let bar = Rect::from_min_size(left + vec2(0.0, 34.0), vec2(on.right() - left.x, 20.0));
                kit.bar(p, bar, (amount / most.max(1.0)) as f32, CALM);
            }
            ui.add_space(8.0);
            kit.text(ui, kit.say("bag.tank_hint"), BODY, SOFT, Weight::Regular);
        });
        if w.closed {
            Next::Close
        } else {
            Next::Stay
        }
    }
}

/// How far the run under work is, by the clock: the server tells only of each run that is done.
pub(super) fn run_share(making: &Making, now: f64) -> f32 {
    let since = making.since.filter(|_| making.waits.is_none());
    since.map_or(0.0, |since| ((now - since) / making.seconds.max(0.1)).clamp(0.0, 0.96) as f32)
}

/// The thing under the hands: it is lifted and struck down, with a few sparks at each blow.
/// It lies still while nothing goes on.
pub(super) fn struck(kit: &Kit, p: &egui::Painter, middle: Pos2, side: f32, making: &Making, now: f64) {
    let goes = making.waits.is_none();
    let beat = if goes { (now * 2.2).fract() as f32 } else { 0.0 };
    let lift = if beat < 0.75 { beat / 0.75 } else { (1.0 - beat) / 0.25 };
    let item = format!("item.{}", kit.words.product_of(&making.recipe));
    let on = Rect::from_center_size(middle - vec2(0.0, lift * side * 0.22), Vec2::splat(side));
    kit.draw_icon(p, &item, on, Color32::WHITE);
    let under = middle.y + side * 0.5;
    m::line(
        p,
        pos2(middle.x - side * 0.5, under),
        pos2(middle.x + side * 0.5, under),
        1.0,
        m::faded(m::BONE, 0.6),
        false,
    );
    if goes && beat < 0.18 {
        let far = side * (0.55 + beat * 2.0);
        for (x, y) in [(-1.0, -0.25), (-0.8, -0.75), (0.8, -0.75), (1.0, -0.25)] {
            let way = vec2(x, y);
            let from = pos2(middle.x, under) + way * far * 0.8;
            m::chalk(kit, p, from, from + way * side * 0.16, 2.0, 1.0);
        }
    }
}

/// What is made by hand just now, what waits behind it, and the way to stop: around `top`, and
/// nothing when nothing is being made.
pub(super) fn making(ui: &Ui, kit: &Kit, top: Pos2) -> Option<Next> {
    let (first, rest) = kit.making.split_first()?;
    let w = &kit.words;
    let p = ui.painter();
    let now = ui.input(|i| i.time);
    let long = 300.0;
    let from = pos2(top.x - long / 2.0, top.y + 30.0);
    struck(kit, p, pos2(from.x - 34.0, top.y + 22.0), 40.0, first, now);
    let gaps =
        [("name", w.name("recipe", &first.recipe)), ("n", first.done.to_string()), ("of", first.times.to_string())];
    let words = w.with("bag.making", &gaps.each_ref().map(|(gap, words)| (*gap, words.as_str())));
    m::words(p, top, Align::Center, &words, m::ITEM, m::BONE, Weight::Fell, false);
    let parts = (first.times as usize).clamp(1, 40);
    m::rule(p, from, long, parts, 6.0, 0.7, false);
    let part = (first.done as f32 + run_share(first, now)) / first.times.max(1) as f32;
    m::chalk(kit, p, from, from + vec2(long * part.min(1.0), 0.0), m::STROKE, 1.0);
    let mut y = from.y + 8.0;
    let mut say = |words: String| {
        m::words(p, pos2(top.x, y), Align::Center, &words, m::LEAST, m::DIM, Weight::Medium, false);
        y += 20.0;
    };
    if let Some(bench) = &first.waits {
        say(w.with("bag.making.waits", &[("machine", &w.name("machine", bench))]));
    }
    if !rest.is_empty() {
        let then: Vec<String> =
            rest.iter().take(3).map(|m| format!("{} × {}", m.times, w.name("recipe", &m.recipe))).collect();
        say(w.with("bag.making.then", &[("list", &then.join(", "))]));
    }
    let stop = kit.say("bag.stop");
    let r = m::word_button(ui, kit, pos2(top.x - 36.0, y + 2.0), &stop, m::SENTENCE, false, true);
    r.clicked().then(|| Next::Wish(json!({"do": "stop_crafting"})))
}

/// The server puts the bag, or the chest `entity`, in this order of items.
fn arrange(entity: Option<u64>, order: Vec<String>) -> Next {
    Next::Wish(json!({"do": "arrange", "entity": entity, "order": order}))
}

/// The items by their names.
fn sorted(kit: &Kit, stacks: &[Value]) -> Vec<String> {
    let mut all: Vec<String> = items(stacks).into_iter().map(str::to_owned).collect();
    all.sort_by_key(|i| kit.words.name("item", i));
    all
}

/// The order once the stack in place `from` was dragged onto the one in `to`, or behind the
/// last. None when nothing changes.
fn moved(stacks: &[Value], from: usize, to: usize) -> Option<Vec<String>> {
    let item = |n: usize| stacks.get(n).map(|s| text_of(&s["item"]));
    let (from, to) = (item(from)?, item(to));
    let mut order: Vec<String> = items(stacks).into_iter().map(str::to_owned).collect();
    let at = to.and_then(|to| order.iter().position(|i| i == to)).unwrap_or(order.len() - 1);
    let had = order.iter().position(|i| i == from)?;
    let taken = order.remove(had);
    order.insert(at.min(order.len()), taken);
    (had != at).then_some(order)
}

/// Which filled slot the pointer is over, and which was pressed: with Shift or the right
/// button only half of it is meant.
struct Touched {
    near: Option<usize>,
    pressed: Option<(usize, bool)>,
    /// A stack was dragged from one place to another.
    moved: Option<(usize, usize)>,
    /// Where the pressed place is, on a shelf.
    at: Rect,
}

impl Default for Touched {
    fn default() -> Self {
        Self { near: None, pressed: None, moved: None, at: Rect::NOTHING }
    }
}

/// Goods in rows on lines, like a shelf, one place between two ticks. Chalk under the chosen
/// one, drawn as far as `drawn` says.
fn shelf(
    ui: &mut Ui,
    kit: &Kit,
    title: &str,
    answer: &Value,
    chosen: Option<&str>,
    movable: bool,
    drawn: f64,
    tips: bool,
) -> Touched {
    let stacks = list(&answer["stacks"]);
    let count = slots_of(answer);
    let mut touched = Touched::default();
    let rows = count.div_ceil(BAG_COLUMNS);
    let size = vec2(BAG_COLUMNS as f32 * SHELF, rows as f32 * SHELF);
    let all = ui.allocate_exact_size(size + vec2(0.0, 6.0), Sense::hover()).0;
    for row in 0..rows {
        let places = (count - row * BAG_COLUMNS).min(BAG_COLUMNS);
        let from = all.min + vec2(2.0, (row + 1) as f32 * SHELF - 6.0);
        m::rule(ui.painter(), from, places as f32 * SHELF, places, -5.0, 0.65, false);
    }
    let mut mark = None;
    for i in 0..count {
        let Some(stack) = stacks.get(i) else { continue };
        let at = vec2((i % BAG_COLUMNS) as f32, (i / BAG_COLUMNS) as f32) * SHELF;
        let on = Rect::from_min_size(all.min + at + vec2(2.0, 0.0), Vec2::splat(SHELF));
        let item = text_of(&stack["item"]);
        let sense = if movable { Sense::click_and_drag() } else { Sense::click() };
        let r = ui.interact(on.shrink(1.0), ui.scope_id().with(i), sense);
        if let Some(at) = r.interact_pointer_pos().filter(|_| movable && r.drag_stopped()) {
            let within = at - all.min;
            let (column, row) = ((within.x / SHELF).floor(), (within.y / SHELF).floor());
            if column >= 0.0 && row >= 0.0 && (column as usize) < BAG_COLUMNS {
                touched.moved = Some((i, row as usize * BAG_COLUMNS + column as usize));
            }
        }
        // What is being dragged hangs on the pointer.
        if let Some(at) = r.interact_pointer_pos().filter(|_| movable && r.dragged()) {
            let layer = egui::LayerId::new(egui::Order::Tooltip, Id::unique("dragged"));
            let held = Rect::from_center_size(at, Vec2::splat(SHELF - 14.0));
            kit.draw_icon(&ui.ctx().layer_painter(layer), &format!("item.{item}"), held, Color32::WHITE);
        }
        let p = ui.painter();
        let near = r.hovered() || r.has_focus();
        if near {
            touched.near = Some(i);
        }
        let line = on.bottom() - 6.0;
        let picture =
            Rect::from_center_size(pos2(on.center().x, line - 29.0), Vec2::splat(if near { 58.0 } else { 54.0 }));
        m::lit(kit, p, &format!("item.{item}"), picture, 25);
        let amount = kit.words.amount(item, num(&stack["amount"]));
        let at = pos2(on.right() - 4.0, line - 19.0);
        m::words(p, at, Align::Max, &amount, m::LEAST, m::BONE, Weight::Bold, true);
        let ends = (pos2(on.left() + 1.0, line), pos2(on.right() - 1.0, line));
        // One stroke of chalk, on the first place that holds the chosen thing.
        if chosen == Some(item) && mark.is_none() {
            mark = Some(ends);
        } else if near {
            m::line(p, ends.0, ends.1, 2.0, m::BONE, false);
        }
        let name = kit.words.name("item", item);
        kit.speak(&r, &format!("{title} {name}"), true);
        if r.clicked() || r.secondary_clicked() {
            touched.pressed = Some((i, r.secondary_clicked() || ui.input(|i| i.modifiers.shift)));
            touched.at = on;
        }
        if tips {
            let about = kit.words.text("item", item, "description");
            kit.tip(r, &if about.is_empty() { name } else { format!("{name}. {about}") });
        }
    }
    if let Some((a, b)) = mark {
        m::chalk(kit, ui.painter(), a, b, m::STROKE, drawn as f32);
    }
    touched
}

/// Heading, how many slots are used, and the slots: first what is there, then the empty places.
fn slots(
    ui: &mut Ui,
    kit: &Kit,
    mut place: Rect,
    title: &str,
    answer: &Value,
    columns: usize,
    chosen: Option<&str>,
    movable: bool,
) -> Touched {
    let stacks = list(&answer["stacks"]);
    let count = slots_of(answer);
    let head = cut_top(&mut place, HEAD_ROOM - 12.0);
    inside(ui, head, title, |ui| kit.heading(ui, &kit.say(title)));
    let used = kit.words.with("bag.used", &[("n", &stacks.len().to_string()), ("slots", &count.to_string())]);
    // A parcel has no slots to run out of.
    if !yes(&answer["parcel"]) {
        let at = head.right_top() + vec2(-6.0, 5.0);
        kit.write(ui.painter(), at, Align2::RIGHT_TOP, &used, SMALL, SOFT, Weight::Medium);
    }
    let mut touched = Touched::default();
    scrolled(ui, place, &format!("{title} slots"), |ui| {
        touched = grid_of(ui, kit, title, answer, columns, SIDE, chosen, movable);
    });
    touched
}

/// The slots themselves: first what is there, then the empty places.
#[allow(clippy::too_many_arguments)]
fn grid_of(
    ui: &mut Ui,
    kit: &Kit,
    title: &str,
    answer: &Value,
    columns: usize,
    side: f32,
    chosen: Option<&str>,
    movable: bool,
) -> Touched {
    let stacks = list(&answer["stacks"]);
    let count = slots_of(answer);
    let step = side + 7.0;
    let mut touched = Touched::default();
    let rows = count.div_ceil(columns);
    let all = ui.allocate_exact_size(vec2(columns as f32 * step, rows as f32 * step), Sense::hover()).0;
    for i in 0..count {
        let at = vec2((i % columns) as f32, (i / columns) as f32) * step;
        let on = Rect::from_min_size(all.min + at + vec2(2.0, 2.0), Vec2::splat(side));
        let Some(stack) = stacks.get(i) else {
            kit.look.plate(ui.painter(), "slot_empty", on);
            continue;
        };
        let item = text_of(&stack["item"]);
        let sense = if movable { Sense::click_and_drag() } else { Sense::click() };
        let r = ui.interact(on, ui.scope_id().with(i), sense);
        if let Some(at) = r.interact_pointer_pos().filter(|_| movable && r.drag_stopped()) {
            let within = at - all.min;
            let (column, row) = ((within.x / step).floor(), (within.y / step).floor());
            if column >= 0.0 && row >= 0.0 && (column as usize) < columns {
                touched.moved = Some((i, row as usize * columns + column as usize));
            }
        }
        // What is being dragged hangs on the pointer.
        if let Some(at) = r.interact_pointer_pos().filter(|_| movable && r.dragged()) {
            let layer = egui::LayerId::new(egui::Order::Tooltip, Id::unique("dragged"));
            let held = Rect::from_center_size(at, Vec2::splat(side - 8.0));
            kit.draw_icon(&ui.ctx().layer_painter(layer), &format!("item.{item}"), held, Color32::WHITE);
        }
        let p = ui.painter();
        let hot = chosen == Some(item);
        kit.look.plate(p, if hot { "slot_hot" } else { "slot" }, on);
        if r.hovered() || r.has_focus() {
            fine::glow(p, on.center(), Vec2::splat(side * 0.5), EMBER.gamma_multiply(0.25));
            touched.near = Some(i);
        }
        kit.draw_icon(p, &format!("item.{item}"), on.shrink(side * 0.1), Color32::WHITE);
        // The marks of others on what was stolen from them.
        let marked = || list(&answer["signs"]).iter().filter(|s| s["item"] == stack["item"] && !yes(&s["worn"]));
        let small = (side * 0.3).round();
        for (n, sign) in marked().take(3).enumerate() {
            let middle = on.min + Vec2::splat(small * 0.5 + 3.0) + vec2(n as f32 * (small + 2.0), 0.0);
            super::signs::draw(p, middle, sign, small);
        }
        kit.count(p, on.right_bottom() - vec2(6.0, 3.0), &kit.words.amount(item, num(&stack["amount"])));
        let name = kit.words.name("item", item);
        let marks: Vec<String> = marked().map(|s| super::signs::words(kit, "sign.goods", s)).collect();
        kit.speak(&r, &[&[format!("{title} {name}")][..], &marks].concat().join(", "), true);
        if r.clicked() || r.secondary_clicked() {
            touched.pressed = Some((i, r.secondary_clicked() || ui.input(|i| i.modifiers.shift)));
        }
        let about = kit.words.text("item", item, "description");
        let mut tip = if about.is_empty() { name } else { format!("{name}. {about}") };
        marks.iter().for_each(|mark| tip = format!("{tip}\n{mark}"));
        kit.tip(r, &tip);
    }
    touched
}

/// The kinds of things made by hand, with the categories of the content that each holds.
const KINDS: [(&str, &[&str]); 4] = [
    ("bag.kind.material", &["metal", "material", "textile", "ore", "raw", "liquid"]),
    ("bag.kind.part", &["part", "frame", "mechanism"]),
    ("bag.kind.food", &["crop", "food", "drink", "treatment", "medicine"]),
    ("bag.kind.gear", &["tool", "weapon", "armour", "ammunition"]),
];

/// A category that is in none of the lists counts as a part.
fn kind_of(r: &Value) -> usize {
    let category = text_of(&r["category"]);
    KINDS.iter().position(|(_, of)| of.contains(&category)).unwrap_or(1)
}

/// Gives the fuller side more columns, so that both end up about as high. The columns of the
/// chest, and how many rows are in sight.
fn share_columns(chest: usize, bag: usize, both: usize) -> (usize, usize) {
    let rows = |c: usize| chest.div_ceil(c).max(bag.div_ceil(both - c));
    let best = (FEWEST_COLUMNS..=both - FEWEST_COLUMNS).min_by_key(|c| rows(*c)).unwrap_or(both / 2);
    (best, rows(best).clamp(3, MOST_ROWS))
}

fn slots_of(answer: &Value) -> usize {
    (num(&answer["slots"]) as usize).max(list(&answer["stacks"]).len())
}

fn total(stacks: &[Value], item: &str) -> f64 {
    stacks.iter().filter(|s| s["item"] == item).map(|s| num(&s["amount"])).sum()
}

/// Every item once, in their order.
fn items(stacks: &[Value]) -> Vec<&str> {
    let mut found = vec![];
    for s in stacks {
        let item = text_of(&s["item"]);
        if !found.contains(&item) {
            found.push(item);
        }
    }
    found
}
