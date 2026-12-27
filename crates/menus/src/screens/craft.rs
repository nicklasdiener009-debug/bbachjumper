//! Making things by hand, in a window over the game: the list with its kinds and a search at the left, the chosen
//! thing with what it takes at the right, and the button that makes one after the other as long as it is held. The same
//! at every bench. What is forged or mixed has its own screen, which is linked from the foot.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Door, Next, Screen};
use egui::{pos2, vec2, Align, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use serde_json::{json, Value};

/// How large the window is at most, and how wide its list.
const SIZE: Vec2 = vec2(960.0, 560.0);
const LIST: f32 = 300.0;
/// Seconds that what was just made is seen to come out.
const COMES_OUT: f64 = 0.9;
/// So many wishes wait at most, as `ff-players` has it.
const MOST_QUEUED: usize = 10;
/// The words to choose between, over the list.
const ONLY: [&str; 2] = ["craft.all", "craft.ready"];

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
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let title = kit.say("craft.title");
        let (mut next, foot) = if self.trip["pocket"].is_null() {
            let done = self.crafting.show(ui, kit, &title, None, list(&self.bag["by_hand"]));
            (done.next.unwrap_or(if done.close { Next::Close } else { Next::Stay }), done.foot)
        } else {
            // Out there nobody makes anything by hand.
            let w = kit.over(ui, &title, vec2(560.0, 220.0));
            let words = kit.say("craft.not_out_there");
            let p = ui.painter();
            m::wrapped(p, w.room.min, w.room.width(), &words, m::SENTENCE, m::DIM, Weight::Medium, false);
            (if w.closed { Next::Close } else { Next::Stay }, w.room.left_bottom() - vec2(0.0, 20.0))
        };
        let mut x = foot.x;
        for (words, to) in [("bag.back", Screen::Bag), ("craft.arms", Screen::Gear)] {
            let r = m::word_button(ui, kit, pos2(x, foot.y), &kit.say(words), m::LEAST + 1.0, false, true);
            if r.clicked() {
                next = Next::Open(to);
            }
            x = r.rect.right() + 18.0;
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
    pub foot: Pos2,
}

/// What can be made by hand. On its own screen, and at a station.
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
    /// The button is held down, and what became of the last wish that it sent.
    held: Held,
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
    }

    /// Lays this recipe on the table, as if it had been pressed in the list.
    pub fn choose(&mut self, recipe: &str) {
        *self = Self { recipe: recipe.to_owned(), times: 1, seek: true, whole: self.whole, ..Self::default() };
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
        shown.sort_by_key(|r| (num(&r["times"]) < 1.0, kind_of(r), !r["bench"].is_null()));
        let words = self.search.trim().to_lowercase();
        shown.retain(|r| {
            let of_kind = match self.only {
                0 => true,
                1 => num(&r["times"]) >= 1.0,
                n => kind_of(r) == n - 2,
            };
            // What is just being made stays while its last goods go into it.
            let held = self.held != Held::No && r["recipe"] == self.recipe.as_str();
            held || of_kind
                && (words.is_empty() || kit.words.name("recipe", text_of(&r["recipe"])).to_lowercase().contains(&words))
        });
        if !shown.iter().any(|r| r["recipe"] == self.recipe.as_str()) {
            let first = shown.iter().find(|r| num(&r["times"]) >= 1.0).or(shown.first());
            self.recipe = first.map_or("", |r| text_of(&r["recipe"])).to_owned();
            self.times = 1;
            self.since = now;
        }
        let w = kit.over(ui, title, SIZE);
        let mut out = Crafted { close: w.closed, foot: w.room.left_bottom() - vec2(0.0, 14.0), ..Crafted::default() };
        if let Some((open, names)) = sides {
            out.side = kit.tabs(ui, w.top, &names, Some(open)).filter(|n| *n != open);
        }
        let p = ui.painter().clone();
        let mut left = Rect::from_min_size(w.room.min, vec2(LIST, w.room.height() - 26.0));
        if self.whole {
            left.min.y = self.filters(ui, kit, left.min, LIST);
        }
        if shown.is_empty() {
            let words = kit.say(if all.is_empty() { "bag.no_recipes" } else { "craft.nothing" });
            m::wrapped(&p, left.min, LIST, &words, m::SENTENCE, m::DIM, Weight::Medium, false);
        } else if let Some(recipe) = self.list(ui, kit, left, &shown, now).filter(|r| *r != self.recipe) {
            self.recipe = recipe;
            self.times = 1;
            self.since = now;
            self.held = Held::No;
        }
        let right = Rect::from_min_max(pos2(left.right() + 34.0, w.room.top()), w.room.max - vec2(0.0, 26.0));
        if let Some(r) = all.iter().find(|r| r["recipe"] == self.recipe.as_str()) {
            out.next = self.detail(ui, kit, r, right, now);
        }
        let foot = Rect::from_min_max(pos2(right.left(), w.room.bottom() - 18.0), w.room.max);
        if let Some(stop) = making(ui, kit, foot) {
            out.next = Some(stop);
        }
        out
    }

    /// The search and the kinds to choose between, from `at` down. Returns where the list begins.
    fn filters(&mut self, ui: &mut Ui, kit: &Kit, at: Pos2, wide: f32) -> f32 {
        let place = Rect::from_min_size(at, vec2(wide, 28.0));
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
            .desired_width(wide - 28.0);
        let r = ui.put(Rect::from_min_max(place.min + vec2(24.0, 2.0), place.max - vec2(2.0, 2.0)), edit);
        kit.spoken.borrow_mut().push((hint, r.rect, true));
        let names = ONLY.iter().copied().chain(KINDS.iter().map(|(name, _)| *name));
        let (mut x, mut y) = (at.x, place.bottom() + 10.0);
        for (n, name) in names.enumerate() {
            let words = kit.say(name);
            let font = Weight::Medium.font(m::LEAST + 1.0);
            let long = ui.painter().layout_no_wrap(words.clone(), font, m::BONE).size().x;
            if x + long > at.x + wide {
                (x, y) = (at.x, y + 24.0);
            }
            let r = m::word_button(ui, kit, pos2(x, y), &words, m::LEAST + 1.0, n == self.only, true);
            if r.clicked() {
                (self.only, self.seek) = (n, true);
            }
            x = r.rect.right() + 10.0;
        }
        y + 30.0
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
                let x = on.left() + 6.5;
                let mut last = None;
                let mut ends: Option<(f32, f32)> = None;
                for r in shown {
                    let ready = num(&r["times"]) >= 1.0;
                    let group = if ready { "bag.ready" } else { KINDS[kind_of(r)].0 };
                    if last.replace(group) != Some(group) {
                        let (head, _) = ui.allocate_exact_size(vec2(on.width(), 24.0), Sense::hover());
                        let words = kit.say(group);
                        let at = pos2(on.left() + 22.0, head.top() + 5.0);
                        let mut p = ui.painter().clone();
                        p.multiply_opacity(((on.bottom() - head.top()) / 70.0).clamp(0.0, 1.0));
                        m::words(&p, at, Align::Min, &words, m::LEAST, m::FAINT, Weight::Medium, false);
                    }
                    let (row, _) = ui.allocate_exact_size(vec2(on.width(), 42.0), Sense::hover());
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
                    let picture = Rect::from_center_size(pos2(on.left() + 40.0, middle), Vec2::splat(36.0));
                    let tint = match (ready, here) {
                        (true, _) => Color32::WHITE,
                        (false, true) => Color32::from_white_alpha(180),
                        (false, false) => Color32::from_white_alpha(97),
                    };
                    let item = format!("item.{}", text_of(&r["outputs"][0]["item"]));
                    kit.draw_icon(&p, &item, picture, tint);
                    let size = m::ITEM;
                    let colour = match (ready, here) {
                        (true, _) => m::BONE,
                        (false, true) => m::FAINT,
                        (false, false) => m::OFF,
                    };
                    let bench = r["bench"].as_str();
                    let lift = if bench.is_some() { 7.0 } else { 0.0 };
                    let at = pos2(on.left() + 70.0, middle - size * 0.55 - lift);
                    let words = m::fitted(&p, at, on.width() - 134.0, &name, size, colour, Weight::Fell);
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
                        let at = pos2(on.right() - 12.0, middle - 9.0);
                        m::words(&p, at, Align::Max, &n, m::LEAST, m::FAINT, Weight::Medium, false);
                    }
                    m::line(&p, pos2(x - 6.0, middle), pos2(x, middle), 1.0, m::faded(m::BONE, 0.5), false);
                    ends = Some((ends.map_or(middle, |e| e.0), middle));
                    if here {
                        let drawn = ((now - self.since) / m::DRAWN) as f32;
                        let from = pos2(x + 0.5, middle - 18.0);
                        m::chalk(kit, &p, from, from + vec2(0.0, 36.0), m::STROKE, drawn);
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

    /// The chosen thing, what it takes, how many, and the button that makes it.
    fn detail(&mut self, ui: &mut Ui, kit: &Kit, r: &Value, on: Rect, now: f64) -> Option<Next> {
        let p = ui.painter().clone();
        let w = &kit.words;
        let outputs = list(&r["outputs"]);
        let none = Value::Null;
        let first = outputs.first().unwrap_or(&none);
        let item = text_of(&first["item"]);
        let recipe = text_of(&r["recipe"]);
        let fade = ((now - self.since) / 0.2).clamp(0.0, 1.0) as f32;

        // Under work it goes up and down under the hands; what is done rises out of it.
        let side = (on.height() * 0.3).min(136.0);
        let middle = on.min + Vec2::splat(side / 2.0);
        let works = kit.making.first().filter(|m| m.recipe == recipe);
        match works {
            Some(making) => struck(kit, &p, middle + vec2(0.0, side * 0.06), side * 0.8, making, now),
            None => m::thing(kit, &p, middle, side, &format!("item.{item}"), fade),
        }
        let x = on.left() + side + 22.0;
        let wide = on.right() - x;
        let name = w.name("recipe", recipe);
        m::fitted(&p, pos2(x, on.top() - 4.0), wide, &name, 32.0, m::BONE, Weight::Fell);
        let mut y = on.top() + 36.0;
        let gives: Vec<String> = outputs
            .iter()
            .map(|o| {
                let key = if yes(&o["by_product"]) { "bag.also" } else { "bag.gives" };
                let name = w.name("item", text_of(&o["item"]));
                w.with(key, &[("n", &w.number(num(&o["amount"]), 0)), ("name", &name)])
            })
            .collect();
        let gives = gives.join("  ·  ");
        y += m::wrapped(&p, pos2(x, y), wide, &gives, m::LEAST + 1.0, m::FAINT, Weight::Regular, false).height() + 4.0;
        let about = w.text("item", item, "description");
        let cut = p.with_clip_rect(Rect::from_min_max(pos2(x, y), pos2(on.right(), on.top() + side + 8.0)));
        m::wrapped(&cut, pos2(x, y), wide, about, m::LEAST + 1.0, m::DIM, Weight::Medium, false);
        if let Some((_, at)) = kit.made.as_ref().filter(|(of, at)| of == recipe && now - at < COMES_OUT) {
            let part = ((now - at) / COMES_OUT) as f32;
            let words = format!("+{}", w.number(num(&first["amount"]).max(1.0), 0));
            let at = middle + vec2(side * 0.36, -side * (0.1 + 0.35 * part));
            let mut p = p.clone();
            p.multiply_opacity(1.0 - part * part);
            m::words(&p, at, Align::Center, &words, m::NAME, m::BONE, Weight::Fell, true);
        }

        // Where its bench is in reach, it is made like anything else.
        let bench = r["bench"].as_str().filter(|_| !yes(&r["near"])).map(|b| w.name("machine", b));
        let most = num(&r["times"]).max(0.0) as u64;
        self.times = self.times.clamp(1, most.max(1));
        let button = Rect::from_min_max(pos2(on.left(), on.bottom() - 50.0), on.max);
        let amount = Rect::from_min_max(pos2(on.left(), button.top() - 58.0), pos2(on.right(), button.top() - 10.0));
        let goods = Rect::from_min_max(pos2(on.left(), on.top() + side + 14.0), pos2(on.right(), amount.top() - 6.0));
        let short = self.takes(&p, kit, list(&r["inputs"]), goods);

        // How many come of it at once, for whoever doesn't want to stand by.
        let gives = num(&first["amount"]).max(1.0);
        let full = kit.making.len() >= MOST_QUEUED;
        let can = most >= 1 && bench.is_none();
        let mut next = None;
        if bench.is_some() {
            let about = w.with("bag.bench.about", &[("key", &kit.use_key)]);
            m::wrapped(&p, amount.min, on.width(), &about, m::LEAST + 1.0, m::DIM, Weight::Medium, false);
        } else if most >= 1 {
            let queue = Rect::from_min_max(pos2(amount.right() - 170.0, amount.top() + 6.0), amount.max);
            let line = Rect::from_min_max(amount.min, pos2(queue.left() - 24.0, amount.bottom()));
            self.amount(ui, kit, line, most, gives, now);
            let words = w.with("bag.make", &[("n", &w.number(self.times as f64 * gives, 0))]);
            let words = if full { kit.say("craft.queue_full") } else { words };
            if kit.button_at(ui, queue, &words, Kind::Plain, !full).clicked() {
                next = Some(self.times);
            }
        }
        let words = match (&bench, &short) {
            (Some(bench), _) => w.with("bag.bench.button", &[("machine", bench)]),
            // The last goods are under work: what is missing for one more is said once it is done.
            (None, Some((n, name))) if most < 1 && works.is_none() => w.with("bag.short", &[("n", n), ("name", name)]),
            _ => kit.say("craft.hold"),
        };
        let (down, pressed) = hold_button(ui, kit, button, &words, can && !full, works.map(|m| run_share(m, now)));
        let (held, more) = self.held.next(down, can && !full, kit.making.is_empty());
        self.held = held;
        if more || pressed {
            next = Some(1);
        }
        let each = w.with("bag.seconds", &[("n", &w.number(num(&r["seconds"]), 1))]);
        let at = button.right_center() - vec2(14.0, 9.0);
        let colour = if can && works.is_none() { m::INK } else { m::FAINT };
        m::words(&p, at, Align::Max, &each, m::LEAST, colour, Weight::Medium, false);
        next.map(|times| Next::Wish(json!({"do": "craft_by_hand", "recipe": recipe, "times": times})))
    }

    /// What it takes, in two columns: each with its picture, what one has and what is needed. Says what is missing.
    fn takes(&self, p: &egui::Painter, kit: &Kit, inputs: &[Value], on: Rect) -> Option<(String, String)> {
        let w = &kit.words;
        let rows = inputs.len().div_ceil(2).max(1);
        let tall = (on.height() / rows as f32).min(58.0);
        let wide = (on.width() - 28.0) / 2.0;
        let mut short = None;
        for (n, i) in inputs.iter().enumerate() {
            let at = on.min + vec2((n % 2) as f32 * (wide + 28.0), (n / 2) as f32 * tall);
            let id = text_of(&i["item"]);
            let (have, need) = (num(&i["have"]), num(&i["need"]) * self.times as f64);
            let side = (tall - 8.0).min(46.0);
            let picture = Rect::from_min_size(at, Vec2::splat(side));
            kit.draw_icon(p, &format!("item.{id}"), picture, Color32::WHITE);
            let name = w.name("item", id);
            let enough = have >= need;
            if !enough {
                short.get_or_insert((w.amount(id, need - have), name.clone()));
            }
            let line = at.y + side - 4.0;
            let (from, end) = (at.x + side + 10.0, at.x + wide);
            let words = w.have_of_need(have, need);
            let colour = if enough { m::BONE } else { BAD };
            let on = m::words(p, pos2(end, line - 25.0), Align::Max, &words, m::SENTENCE, colour, Weight::Bold, false);
            m::fitted(p, pos2(from, line - 27.0), on.left() - from - 8.0, &name, m::ITEM, m::BONE, Weight::Fell);
            let long = end - from;
            m::rule(p, pos2(from, line), long, 1, 5.0, 0.6, false);
            let part = (have / need.max(1.0)).min(1.0) as f32;
            m::chalk(kit, p, pos2(from, line), pos2(from + long * part, line), m::STROKE, 1.0);
        }
        short
    }

    /// The line is as long as what one has allows; drag it or step it.
    fn amount(&mut self, ui: &mut Ui, kit: &Kit, on: Rect, most: u64, gives: f64, now: f64) {
        let p = ui.painter().clone();
        let long = on.width() - 60.0;
        let from = pos2(on.left() + 30.0, on.bottom() - 10.0);
        // One tick for each time, as long as they can be told apart.
        let each = (most as usize).div_ceil(24);
        let parts = (most as usize / each).max(1);
        m::rule(&p, from, long, parts, 6.0, 0.7, false);
        let drag = Rect::from_min_max(from - vec2(8.0, 16.0), from + vec2(long + 8.0, 12.0));
        let r = ui.interact(drag, ui.scope_id().with("amount"), Sense::click_and_drag());
        if let Some(at) = r.interact_pointer_pos().filter(|_| r.clicked() || r.dragged()) {
            let part = ((at.x - from.x) / long).clamp(0.0, 1.0);
            self.times = ((part * most as f32).round() as u64).clamp(1, most);
        }
        let reach = long * self.times as f32 / most as f32;
        m::chalk(kit, &p, from, from + vec2(reach, 0.0), m::STROKE, ((now - self.since) / m::DRAWN) as f32);
        let value = kit.words.number(self.times as f64 * gives, 0);
        let at = pos2(from.x + reach.clamp(12.0, long - 50.0), from.y - 34.0);
        m::words(&p, at, Align::Center, &value, 24.0, m::BONE, Weight::Fell, false);
        // The end of the line: as many as can be.
        let all = kit.words.number(most as f64 * gives, 0);
        let end = m::words(&p, from + vec2(long, -28.0), Align::Max, &all, m::LEAST, m::FAINT, Weight::Medium, false);
        let r = ui.interact(end.expand(6.0), ui.scope_id().with("max"), Sense::click());
        if r.hovered() || r.has_focus() {
            m::line(&p, end.left_bottom(), end.right_bottom(), 1.0, m::BONE, false);
        }
        kit.speak(&r, &kit.say("bag.max"), self.times < most);
        if r.clicked() {
            self.times = most;
        }
        for (x, sign, can) in [(on.left() + 9.0, "−", self.times > 1), (on.right() - 9.0, "+", self.times < most)] {
            let middle = pos2(x, from.y - 2.0);
            let sense = if can { Sense::click() } else { Sense::hover() };
            let r = ui.interact(Rect::from_center_size(middle, Vec2::splat(30.0)), ui.scope_id().with(sign), sense);
            let near = can && (r.hovered() || r.has_focus());
            let colour = if near { Color32::WHITE } else { m::faded(m::BONE, if can { 1.0 } else { 0.35 }) };
            let wide = if near { 3.0 } else { 2.0 };
            m::line(&p, middle - vec2(7.0, 0.0), middle + vec2(7.0, 0.0), wide, colour, false);
            if sign == "+" {
                m::line(&p, middle - vec2(0.0, 7.0), middle + vec2(0.0, 7.0), wide, colour, false);
            }
            kit.speak(&r, sign, can);
            if r.clicked() {
                self.times = if sign == "+" { self.times + 1 } else { self.times - 1 };
            }
        }
    }
}

/// The pale button that works as long as it is held: it empties and fills again with each run. Says whether it is held
/// down, and whether it was pressed by a key, which can't be held.
fn hold_button(ui: &Ui, kit: &Kit, place: Rect, text: &str, on: bool, share: Option<f32>) -> (bool, bool) {
    // As a drag: a press alone ends after a second.
    let sense = if on { Sense::click_and_drag() } else { Sense::hover() };
    let r = ui.interact(place, ui.scope_id().with("hold"), sense);
    let p = ui.painter();
    let down = on && r.is_pointer_button_down_on();
    let near = on && (r.hovered() || r.has_focus());
    let full = if near { Color32::from_rgb(255, 248, 232) } else { m::BONE };
    let part = share.unwrap_or(if on { 1.0 } else { 0.0 });
    let filled = Rect::from_min_size(place.min, vec2(place.width() * part, place.height()));
    p.rect_filled(filled, 0.0, full);
    let edge = m::faded(m::BONE, if down { 1.0 } else { 0.45 });
    p.rect_stroke(place, 0.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    if share.is_some() {
        m::chalk(kit, p, place.left_bottom(), filled.right_bottom(), m::STROKE, 1.0);
    }
    // Dark on what is filled, pale on the rest.
    let rest = Rect::from_min_max(filled.right_top(), place.max);
    for (on, colour) in [(filled, m::INK), (rest, m::BONE)] {
        let galley = p.layout_no_wrap(text.to_owned(), Weight::Fell.font(m::NAME), colour);
        p.with_clip_rect(on.intersect(p.clip_rect())).galley(place.center() - galley.size() / 2.0, galley, colour);
    }
    kit.speak(&r, text, on);
    (down, r.clicked() && !ui.input(|i| i.pointer.primary_released()))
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

/// What is made by hand just now and what waits behind it on one line, and the way to stop. Nothing when nothing is made.
fn making(ui: &Ui, kit: &Kit, on: Rect) -> Option<Next> {
    let (first, rest) = kit.making.split_first()?;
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
