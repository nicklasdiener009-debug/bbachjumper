//! Making things by hand, beside the running game: everything that can be made as large pictures at the left, the chosen
//! thing hanging at the right as thin lines of light, and a key to hold while it is put together from its own pieces. The
//! same at every bench. What is forged or mixed has its own screen, which is linked from the top.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Door, Next, Screen};
use egui::{pos2, vec2, Align, Color32, Pos2, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

/// So many beside each other, and how high a row is.
const COLUMNS: usize = 4;
const ROW: f32 = 102.0;
/// Seconds that what was just made is seen whole.
const COMES_OUT: f64 = 0.9;
/// So many wishes wait at most, as `ff-players` has it.
const MOST_QUEUED: usize = 10;
/// The key that opened the bench may still be down: until it was let go it makes nothing.
const FRESH: f64 = 0.7;

#[derive(Default)]
pub struct Craft {
    pub crafting: Crafting,
    bag: Value,
    trip: Value,
}

impl Craft {
    pub fn opened(&mut self) {
        self.crafting.whole();
    }

    pub fn refresh(&mut self, door: &dyn Door) {
        self.bag = door.ask(&json!({"ask": "bag"}));
        self.trip = door.ask(&json!({"ask": "expedition"}));
        let lesson = door.ask(&json!({"ask": "lesson"}));
        let open = list(&lesson["tasks"]).iter().find(|t| !yes(&t["done"]));
        let parts = open.map_or(&[][..], |t| list(&t["parts"])).iter();
        let wanted = |r: &Value| {
            let item = format!("item.{}", text_of(&r["outputs"][0]["item"]));
            parts.clone().any(|c| c["icon"] == item.as_str() && num(&c["have"]) < num(&c["need"]))
        };
        for r in self.bag["by_hand"].as_array_mut().into_iter().flatten() {
            r["asked"] = json!(wanted(r));
        }
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let title = kit.say("craft.title");
        let (mut next, top) = if self.trip["pocket"].is_null() {
            let done = self.crafting.show(ui, kit, &title, None, list(&self.bag["by_hand"]));
            (done.next.unwrap_or(if done.close { Next::Close } else { Next::Stay }), done.top)
        } else {
            // Out there nobody makes anything by hand.
            let w = kit.beside(ui, &title);
            let words = kit.say("craft.not_out_there");
            let p = ui.painter();
            m::wrapped(p, w.room.min, w.room.width(), &words, m::ITEM, m::DIM, Weight::Medium, false);
            (if w.closed { Next::Close } else { Next::Stay }, w.top.min)
        };
        let bag = m::word_button(ui, kit, top, &kit.say("bag.title"), m::ITEM, false, true);
        if bag.clicked() {
            next = Next::Open(Screen::Bag);
        }
        let arms = pos2(bag.rect.right() + 20.0, top.y);
        if self.trip["pocket"].is_null()
            && m::word_button(ui, kit, arms, &kit.say("craft.arms"), m::ITEM, false, true).clicked()
        {
            next = Next::Open(Screen::Gear);
        }
        next
    }
}

/// What the player did on the screen of making by hand.
#[derive(Default)]
pub struct Crafted {
    pub next: Option<Next>,
    /// The other one of the two words beside the title was pressed, by its place.
    pub side: Option<usize>,
    pub close: bool,
    /// Where words that lead elsewhere may stand.
    pub top: Pos2,
}

/// What can be made by hand. On its own screen, and at a station.
#[derive(Default)]
pub struct Crafting {
    recipe: String,
    /// When the chosen thing was chosen.
    since: f64,
    /// The list still has to be moved to the chosen thing.
    seek: bool,
    /// Everything that can be made, with the kinds to choose between and a search; not only
    /// what one bench makes.
    whole: bool,
    /// Which kind the list shows: 0 all, then `KINDS`.
    only: usize,
    search: String,
    /// The key is held down, and what became of the last wish that it sent.
    held: Held,
    /// When it was opened, and whether the key was already down then.
    opened: Option<f64>,
    stale: bool,
}

/// Making one after the other while the button is down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Held {
    #[default]
    No,
    /// A run was wished for and is not under work yet.
    Asked,
    Works,
    /// It was refused: nothing more is asked until the button is pressed anew.
    Refused,
}

impl Held {
    /// The next state, and whether one more run is to be asked for.
    fn next(self, down: bool, may: bool, idle: bool) -> (Self, bool) {
        match self {
            _ if !down => (Self::No, false),
            Self::No if may => (Self::Asked, true),
            Self::Asked if idle => (Self::Refused, false),
            Self::Asked => (Self::Works, false),
            Self::Works if idle && may => (Self::Asked, true),
            other => (other, false),
        }
    }
}

impl Crafting {
    /// The one screen for everything that is made by hand, as it is opened.
    pub fn whole(&mut self) {
        (self.whole, self.only, self.seek) = (true, 0, true);
        self.search.clear();
        self.opened = None;
    }

    /// Lays this recipe on the table, as if it had been pressed in the list.
    pub fn choose(&mut self, recipe: &str) {
        *self = Self { recipe: recipe.to_owned(), seek: true, whole: self.whole, ..Self::default() };
    }

    /// `title` names the place; `sides` are words to choose between beside it, the first number
    /// being the one that shows.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        kit: &Kit,
        title: &str,
        sides: Option<(usize, [String; 2])>,
        all: &[Value],
    ) -> Crafted {
        let now = ui.input(|i| i.time);
        // What there are the materials for stands first, then the rest; both by kind.
        let mut shown: Vec<&Value> = all.iter().collect();
        // What the lesson asks for comes first, so that a beginner opens on it.
        shown.sort_by_key(|r| (!yes(&r["asked"]), num(&r["times"]) < 1.0, kind_of(r), !r["bench"].is_null()));
        let words = self.search.trim().to_lowercase();
        shown.retain(|r| {
            let of_kind = self.only == 0 || kind_of(r) == self.only - 1;
            // What is just being made stays while its last goods go into it.
            let held = self.held != Held::No && r["recipe"] == self.recipe.as_str();
            held || of_kind
                && (words.is_empty() || kit.words.name("recipe", text_of(&r["recipe"])).to_lowercase().contains(&words))
        });
        if !shown.iter().any(|r| r["recipe"] == self.recipe.as_str()) {
            let first = shown.iter().find(|r| num(&r["times"]) >= 1.0).or(shown.first());
            self.recipe = first.map_or("", |r| text_of(&r["recipe"])).to_owned();
            self.since = now;
        }
        let w = kit.beside(ui, title);
        let mut out = Crafted { close: w.closed, top: w.top.min, ..Crafted::default() };
        if let Some((open, names)) = sides {
            for (n, name) in names.iter().enumerate() {
                let r = m::word_button(ui, kit, out.top, name, m::ITEM, n == open, true);
                if r.clicked() && n != open {
                    out.side = Some(n);
                }
                out.top.x = r.rect.right() + 20.0;
            }
        }
        let mut things = w.room;
        if self.whole {
            things.min.y = self.filters(ui, kit, things.min, things.width());
        }
        if shown.is_empty() {
            let words = kit.say(if all.is_empty() { "bag.no_recipes" } else { "craft.nothing" });
            m::wrapped(ui.painter(), things.min, things.width(), &words, m::ITEM, m::DIM, Weight::Medium, false);
        } else if let Some(recipe) = self.things(ui, kit, things, &shown).filter(|r| *r != self.recipe) {
            self.recipe = recipe;
            self.since = now;
            self.held = Held::No;
        }
        if let Some(r) = all.iter().find(|r| r["recipe"] == self.recipe.as_str()) {
            out.next = self.detail(ui, kit, r, w.on, now);
        }
        let foot = Rect::from_min_max(pos2(w.on.right() - 380.0, w.on.bottom() - 46.0), w.on.max - vec2(40.0, 20.0));
        if let Some(stop) = making(ui, kit, foot) {
            out.next = Some(stop);
        }
        out
    }

    /// The kinds to choose between, and a search, on one line from `at`. Returns where the things begin.
    fn filters(&mut self, ui: &mut Ui, kit: &Kit, at: Pos2, wide: f32) -> f32 {
        let mut x = at.x;
        for (n, name) in ["craft.all"].into_iter().chain(KINDS.iter().map(|(name, _)| *name)).enumerate() {
            let r = m::word_button(ui, kit, pos2(x, at.y), &kit.say(name), m::SENTENCE, n == self.only, true);
            if r.clicked() {
                (self.only, self.seek) = (n, true);
            }
            x = r.rect.right() + 14.0;
        }
        let place = Rect::from_min_max(pos2(x + 6.0, at.y - 4.0), pos2((at.x + wide).max(x + 120.0), at.y + 24.0));
        m::line(ui.painter(), place.left_bottom(), place.right_bottom(), 1.0, m::faded(m::BONE, 0.45), false);
        fine::lens(ui.painter(), place.left_center() + vec2(9.0, 0.0));
        let hint = kit.say("craft.search");
        if self.search.is_empty() {
            let at = place.min + vec2(26.0, 4.0);
            m::words(ui.painter(), at, Align::Min, &hint, m::SENTENCE, m::OFF, Weight::Medium, false);
        }
        let edit = egui::TextEdit::singleline(&mut self.search)
            .char_limit(30)
            .frame(egui::Frame::NONE)
            .font(Weight::Medium.font(m::SENTENCE))
            .text_color(m::BONE)
            .desired_width(place.width() - 28.0);
        let r = ui.put(Rect::from_min_max(place.min + vec2(24.0, 2.0), place.max - vec2(2.0, 2.0)), edit);
        kit.spoken.borrow_mut().push((hint, r.rect, true));
        place.bottom() + 16.0
    }

    /// Everything as pictures: bright what there are the materials for, dark the rest, light under the chosen one.
    fn things(&mut self, ui: &mut Ui, kit: &Kit, on: Rect, shown: &[&Value]) -> Option<String> {
        let mut chosen = None;
        inside(ui, on, "crafts", |ui| {
            ui.set_clip_rect(on.expand2(vec2(12.0, 0.0)));
            let area = egui::ScrollArea::vertical()
                .id_salt("crafts")
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
            area.show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let step = on.width() / COLUMNS as f32;
                let rows = shown.len().div_ceil(COLUMNS) as f32;
                let all = ui.allocate_exact_size(vec2(on.width(), rows * ROW), Sense::hover()).0;
                for (i, r) in shown.iter().enumerate() {
                    let corner = vec2((i % COLUMNS) as f32 * step, (i / COLUMNS) as f32 * ROW);
                    let cell = Rect::from_min_size(all.min + corner, vec2(step, ROW));
                    let id = text_of(&r["recipe"]);
                    let here = id == self.recipe;
                    let press = ui.interact(cell, ui.scope_id().with(id), Sense::click());
                    if press.gained_focus() || here && std::mem::take(&mut self.seek) {
                        press.scroll_to_me(None);
                    }
                    let near = press.hovered() || press.has_focus();
                    let grown = ui.ctx().animate_bool_with_time(press.id.with("size"), here || near, 0.1);
                    // What goes on above or below fades out.
                    let clear =
                        ((on.bottom() - cell.top()) / ROW).min((cell.bottom() - on.top()) / ROW).clamp(0.0, 1.0);
                    let mut p = ui.painter().clone();
                    p.multiply_opacity(clear * clear);
                    let picture =
                        Rect::from_center_size(cell.center() - vec2(0.0, 6.0), Vec2::splat(74.0 + 12.0 * grown));
                    let ready = num(&r["times"]) >= 1.0;
                    let tint = if ready { Color32::WHITE } else { Color32::from_gray(140) };
                    let item = format!("item.{}", text_of(&r["outputs"][0]["item"]));
                    kit.draw_icon(&p, &item, picture, tint);
                    if here {
                        let y = cell.bottom() - 7.0;
                        let half = vec2(15.0, 0.0);
                        let middle = pos2(cell.center().x, y);
                        m::lit_line(&p, middle - half, middle + half, 2.0, 1.0);
                    }
                    let name = kit.words.name("recipe", id);
                    kit.speak(&press, &name, true);
                    if press.clicked() {
                        chosen = Some(id.to_owned());
                    }
                    kit.tip(press, &name);
                }
            });
        });
        chosen
    }

    /// The chosen thing, what it takes, and the key that makes it.
    fn detail(&mut self, ui: &mut Ui, kit: &Kit, r: &Value, on: Rect, now: f64) -> Option<Next> {
        let p = ui.painter().clone();
        let w = &kit.words;
        let outputs = list(&r["outputs"]);
        let none = Value::Null;
        let first = outputs.first().unwrap_or(&none);
        let item = format!("item.{}", text_of(&first["item"]));
        let recipe = text_of(&r["recipe"]);
        let most = num(&r["times"]).max(0.0) as u64;
        // Where its bench is in reach, it is made like anything else.
        let bench = r["bench"].as_str().filter(|_| !yes(&r["near"])).map(|b| w.name("machine", b));
        let can = most >= 1 && bench.is_none();
        let works = kit.making.first().filter(|m| m.recipe == recipe);
        let made = kit.made.as_ref().filter(|(of, at)| of == recipe && now - at < COMES_OUT);

        let x = on.center().x;
        let side = (on.width() * 0.62).min(on.height() * 0.5);
        let middle = pos2(x, on.top() + on.height() * 0.4);
        let place = Rect::from_center_size(middle, Vec2::splat(side));
        let come = ((now - self.since) / 0.25).clamp(0.0, 1.0) as f32;
        let mut hung = p.clone();
        hung.multiply_opacity(come);
        match works {
            Some(making) => {
                if !kit.look.pieces.paint(&hung, &item, place, run_share(making, now), 1.0) {
                    fills(kit, &hung, &item, place, run_share(making, now));
                }
            }
            None => {
                // Whole for a moment once it is made, then lines again for the next one.
                let whole = made.map_or(0.0, |(_, at)| (((COMES_OUT - (now - at)) / 0.35).min(1.0)) as f32);
                let strength = if can { 1.0 } else { 0.8 };
                m::pool(kit, &hung, middle, Vec2::splat(side * 0.75), 0.55);
                let lines = kit.look.pieces.paint(&hung, &item, place, 0.0, strength * (1.0 - whole));
                let rest = if lines { 0.16 } else { 0.4 };
                let alpha = whole.max(rest * strength);
                kit.draw_icon(&hung, &item, place, Color32::from_white_alpha((255.0 * alpha) as u8));
            }
        }
        if let Some((_, at)) = made {
            let part = ((now - at) / COMES_OUT) as f32;
            let words = format!("+{}", w.number(num(&first["amount"]).max(1.0), 0));
            let at = middle + vec2(side * 0.42, -side * (0.1 + 0.3 * part));
            let mut p = p.clone();
            p.multiply_opacity(1.0 - part * part);
            m::words(&p, at, Align::Center, &words, m::PLACE, m::BONE, Weight::Title, true);
        }

        let y = middle.y + side * 0.5 + 14.0;
        let gives = num(&first["amount"]).max(1.0);
        let mut name = w.name("recipe", recipe);
        if gives > 1.0 {
            name = format!("{name} × {}", w.number(gives, 0));
        }
        m::words(&p, pos2(x, y), Align::Center, &name, 31.0, m::BONE, Weight::Title, true);
        let also: Vec<String> = (outputs.iter().filter(|o| yes(&o["by_product"])))
            .map(|o| {
                let name = w.name("item", text_of(&o["item"]));
                w.with("bag.also", &[("n", &w.number(num(&o["amount"]), 0)), ("name", &name)])
            })
            .collect();
        if !also.is_empty() {
            let at = pos2(x, y + 38.0);
            m::words(&p, at, Align::Center, &also.join("  ·  "), m::LEAST + 1.0, m::DIM, Weight::Medium, true);
        }
        m::costs(&p, kit, pos2(x, y + 82.0), list(&r["inputs"]), 1.0);

        let foot = pos2(x, y + 144.0);
        if let Some(bench) = &bench {
            let words = w.with("bag.bench", &[("machine", bench)]);
            m::words(&p, foot - vec2(0.0, 13.0), Align::Center, &words, m::ITEM, m::DIM, Weight::Title, true);
            self.held = Held::No;
            return None;
        }
        // As many as there are goods for, for whoever doesn't want to stand by.
        let full = kit.making.len() >= MOST_QUEUED;
        let words = if full {
            kit.say("craft.queue_full")
        } else {
            w.with("bag.make", &[("n", &w.number(most as f64 * gives, 0))])
        };
        let all = (most > 1).then_some(words);
        let hold = kit.say("craft.hold");
        let long = |words: &str| p.layout_no_wrap(words.to_owned(), Weight::Title.font(m::ITEM), m::BONE).size().x;
        let wide = 44.0 + long(&hold) + all.as_ref().map_or(0.0, |a| 40.0 + long(a));
        let from = pos2(foot.x - wide / 2.0, foot.y);
        let (down, pressed) = self.hold(ui, kit, from, place, &hold, can && !full, works.map(|m| run_share(m, now)));
        let (held, more) = self.held.next(down, can && !full, kit.making.is_empty());
        self.held = held;
        let mut next = (more || pressed).then_some(1);
        if let Some(words) = all {
            let at = pos2(from.x + 44.0 + long(&hold) + 40.0, foot.y - m::ITEM * 0.62);
            if m::word_button(ui, kit, at, &words, m::ITEM, false, !full).clicked() {
                next = Some(most);
            }
        }
        next.map(|times| Next::Wish(json!({"do": "craft_by_hand", "recipe": recipe, "times": times})))
    }

    /// The key to hold, with a ring around it that closes with each run. The mouse holds it there or on the thing itself.
    /// Says whether it is held down, and whether it was pressed by something that can't hold.
    #[allow(clippy::too_many_arguments)]
    fn hold(
        &mut self,
        ui: &Ui,
        kit: &Kit,
        at: Pos2,
        thing: Rect,
        text: &str,
        on: bool,
        share: Option<f32>,
    ) -> (bool, bool) {
        let p = ui.painter();
        let ink = if on || share.is_some() { m::BONE } else { m::OFF };
        let galley = p.layout_no_wrap(text.to_owned(), Weight::Title.font(m::ITEM), ink);
        let place = Rect::from_min_size(at - vec2(4.0, 20.0), vec2(48.0 + galley.size().x, 40.0));
        // As a drag: a press alone ends after a second.
        let sense = if on { Sense::click_and_drag() } else { Sense::hover() };
        let r = ui.interact(place, ui.scope_id().with("hold"), sense);
        let on_it =
            ui.interact(thing, ui.scope_id().with("hold thing"), if on { Sense::drag() } else { Sense::hover() });
        let middle = at + vec2(17.0, 0.0);
        let near = on && (r.hovered() || r.has_focus() || on_it.hovered());
        p.circle_filled(middle, 17.0, m::shade(0.45));
        p.circle_stroke(middle, 17.0, egui::Stroke::new(2.0, m::faded(ink, if near { 0.8 } else { 0.35 })));
        if let Some(share) = share {
            let arc = |part: f32| {
                let (sin, cos) = (part * std::f32::consts::TAU).sin_cos();
                middle + vec2(sin, -cos) * 17.0
            };
            let points = (0..=48).map(|i| arc(share * i as f32 / 48.0)).collect();
            p.add(egui::Shape::line(points, egui::Stroke::new(3.0, m::LIT)));
        }
        let key = if kit.pad { "A" } else { kit.use_key.as_str() };
        let size = if key.chars().count() > 2 { 11.0 } else { m::SENTENCE };
        let letter = p.layout_no_wrap(key.to_owned(), Weight::Title.font(size), ink);
        p.galley(middle - letter.size() / 2.0, letter, ink);
        let words = pos2(at.x + 44.0, at.y - m::ITEM * 0.62);
        m::words(p, words, Align::Min, text, m::ITEM, ink, Weight::Title, true);
        kit.speak(&r, text, on);
        let mouse = on && (r.is_pointer_button_down_on() || on_it.is_pointer_button_down_on());
        let key = !kit.pad && on && self.key_down(ui, kit);
        (mouse || key, r.clicked() && !ui.input(|i| i.pointer.primary_released()))
    }

    /// The use key, unless somebody is writing or it still is down from opening the bench.
    fn key_down(&mut self, ui: &Ui, kit: &Kit) -> bool {
        let now = ui.input(|i| i.time);
        let opened = *self.opened.get_or_insert(now);
        let key = egui::Key::from_name(&kit.use_key);
        let down = key.is_some_and(|key| ui.input(|i| i.key_down(key))) && !ui.ctx().egui_wants_keyboard_input();
        self.stale = down && (self.stale || now - opened < FRESH);
        down && !self.stale
    }
}

/// How far the run under work is, by the clock: the server tells only of each run that is done.
pub(super) fn run_share(making: &Making, now: f64) -> f32 {
    let since = making.since.filter(|_| making.waits.is_none());
    since.map_or(0.0, |since| ((now - since) / making.seconds.max(0.1)).clamp(0.0, 0.96) as f32)
}

/// A thing that comes into being in a small picture: dark, and lit from its foot up as far as it is made.
pub(super) fn fills(kit: &Kit, p: &egui::Painter, item: &str, on: Rect, share: f32) {
    kit.draw_icon(p, item, on, Color32::from_white_alpha(70));
    let y = on.bottom() - on.height() * share.clamp(0.0, 1.0);
    let made = Rect::from_min_max(pos2(on.left(), y), on.max);
    kit.draw_icon(&p.with_clip_rect(made.intersect(p.clip_rect())), item, on, Color32::WHITE);
}

/// What is made by hand just now and what waits behind it on one line, and the way to stop. Nothing when nothing is made.
fn making(ui: &Ui, kit: &Kit, on: Rect) -> Option<Next> {
    let (first, rest) = kit.making.split_first()?;
    // One alone is seen in the making.
    if first.times <= 1 && rest.is_empty() && first.waits.is_none() {
        return None;
    }
    let w = &kit.words;
    let gaps =
        [("name", w.name("recipe", &first.recipe)), ("n", first.done.to_string()), ("of", first.times.to_string())];
    let mut words = w.with("bag.making", &gaps.each_ref().map(|(gap, words)| (*gap, words.as_str())));
    if let Some(bench) = &first.waits {
        words = w.with("bag.making.waits", &[("machine", &w.name("machine", bench))]);
    }
    if !rest.is_empty() {
        let then: Vec<String> =
            rest.iter().take(3).map(|m| format!("{} × {}", m.times, w.name("recipe", &m.recipe))).collect();
        words = format!("{words}  ·  {}", w.with("bag.making.then", &[("list", &then.join(", "))]));
    }
    let stop = kit.say("bag.stop");
    let size = m::LEAST + 1.0;
    let long = ui.painter().layout_no_wrap(stop.clone(), Weight::Medium.font(size), m::BONE).size().x;
    let r = m::word_button(ui, kit, pos2(on.right() - long, on.top() + 4.0), &stop, size, false, true);
    let room = Rect::from_min_max(on.min, pos2(r.rect.left() - 16.0, on.bottom() + 6.0));
    let p = ui.painter().with_clip_rect(room);
    m::fitted(&p, on.min + vec2(0.0, 4.0), room.width(), &words, size, m::DIM, Weight::Medium);
    r.clicked().then(|| Next::Wish(json!({"do": "stop_crafting"})))
}

/// The kinds of things made by hand, with the categories of the content that each holds.
const KINDS: [(&str, &[&str]); 4] = [
    ("bag.kind.material", &["metal", "material", "textile", "ore", "wood", "liquid", "alchemy", "reagent"]),
    ("bag.kind.part", &["part", "assembly", "barrel", "masterwork"]),
    ("bag.kind.food", &["crop", "food", "treatment"]),
    ("bag.kind.gear", &["tool", "gear", "ammunition"]),
];

/// A category that is in none of the lists counts as a part.
fn kind_of(r: &Value) -> usize {
    let category = text_of(&r["category"]);
    KINDS.iter().position(|(_, of)| of.contains(&category)).unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::Held::*;

    #[test]
    fn holding_makes_one_after_the_other_and_a_refusal_ends_it() {
        assert_eq!(No.next(true, true, true), (Asked, true));
        assert_eq!(Asked.next(true, true, false), (Works, false));
        assert_eq!(Works.next(true, true, false), (Works, false), "one at a time");
        assert_eq!(Works.next(true, true, true), (Asked, true));
        assert_eq!(Asked.next(true, true, true), (Refused, false));
        assert_eq!(Refused.next(true, true, true), (Refused, false), "not again and again");
        assert_eq!(Works.next(true, false, true), (Works, false), "the goods are used up");
        for held in [No, Asked, Works, Refused] {
            assert_eq!(held.next(false, true, true), (No, false));
        }
    }
}
