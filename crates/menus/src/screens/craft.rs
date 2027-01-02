//! Making things by hand, beside the running game: everything that can be made as large pictures at the left, the chosen
//! thing hanging at the right as thin lines of light, and a key that puts it together from its own pieces: one press, one
//! run. The same at every bench. What is forged or mixed has its own screen, which is linked from the top.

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
/// And so many runs in one wish.
const MOST_TIMES: u64 = 100;
/// So many ways to a missing thing are shown.
const MOST_WAYS: usize = 4;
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

    pub fn refresh(&mut self, door: &dyn Door, followed: &Value) {
        self.crafting.refresh(door, followed);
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
    /// How many runs the key makes: one, until the player asks for more. Each thing begins with one again.
    times: u64,
    /// The thing it takes that was pressed, with how many are needed, and where that comes from.
    missing: Option<(String, u64)>,
    source: Value,
    /// The recipe that stays in sight during play, as the display asks for it.
    followed: Value,
    /// The key was down on the frame before.
    down: bool,
    /// When it was opened, and whether the key was already down then.
    opened: Option<f64>,
    stale: bool,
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

    pub fn refresh(&mut self, door: &dyn Door, followed: &Value) {
        self.followed.clone_from(followed);
        if let Some((item, need)) = &self.missing {
            self.source = door.ask(&json!({"ask": "source", "item": item, "need": need}));
        }
    }

    fn take(&mut self, recipe: &str, now: f64) {
        self.recipe = recipe.to_owned();
        (self.since, self.times, self.missing) = (now, 1, None);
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
        shown.sort_by_key(|r| {
            (!yes(&r["asked"]), num(&r["times"]) < 1.0, kind_of(text_of(&r["category"])), !r["bench"].is_null())
        });
        let words = self.search.trim().to_lowercase();
        shown.retain(|r| {
            let of_kind = self.only == 0 || kind_of(text_of(&r["category"])) == self.only - 1;
            let named = |kind: &str, id: &Value| kit.words.name(kind, text_of(id)).to_lowercase().contains(&words);
            of_kind && (words.is_empty() || named("recipe", &r["recipe"]) || named("item", &r["outputs"][0]["item"]))
        });
        if !shown.iter().any(|r| r["recipe"] == self.recipe.as_str()) {
            let first = shown.iter().find(|r| num(&r["times"]) >= 1.0).or(shown.first());
            self.take(first.map_or("", |r| text_of(&r["recipe"])), now);
        }
        // Several ways to one thing are one picture; which way is chosen beside it.
        let mut grouped: Vec<Vec<&Value>> = vec![];
        for r in shown {
            match grouped.iter_mut().find(|ways| ways[0]["outputs"][0]["item"] == r["outputs"][0]["item"]) {
                Some(ways) => ways.push(r),
                None => grouped.push(vec![r]),
            }
        }
        let shown = grouped;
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
            let (foot, other) = sift(ui, kit, things.min, things.width(), &mut self.only, &mut self.search);
            things.min.y = foot;
            self.seek |= other;
        }
        if shown.is_empty() {
            let words = kit.say(if all.is_empty() { "bag.no_recipes" } else { "craft.nothing" });
            m::wrapped(ui.painter(), things.min, things.width(), &words, m::ITEM, m::DIM, Weight::Medium, false);
        } else if let Some(recipe) = self.things(ui, kit, things, &shown).filter(|r| *r != self.recipe) {
            self.take(&recipe, now);
        }
        if self.missing.is_some() {
            out.next = self.origin(ui, kit, all, w.on, now);
        } else if let Some(r) = all.iter().find(|r| r["recipe"] == self.recipe.as_str()) {
            let mut ways: Vec<&Value> =
                all.iter().filter(|o| o["outputs"][0]["item"] == r["outputs"][0]["item"]).collect();
            // In an order of their own: the one that can be made now may be another each time.
            ways.sort_by_key(|r| text_of(&r["recipe"]));
            out.next = self.detail(ui, kit, r, &ways, w.on, now);
        }
        let foot = Rect::from_min_max(pos2(w.on.right() - 380.0, w.on.bottom() - 46.0), w.on.max - vec2(40.0, 20.0));
        if let Some(stop) = making(ui, kit, foot) {
            out.next = Some(stop);
        }
        out
    }

    /// Everything as pictures: bright what there are the materials for, dark the rest, light under the chosen one.
    fn things(&mut self, ui: &mut Ui, kit: &Kit, on: Rect, shown: &[Vec<&Value>]) -> Option<String> {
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
                for (i, ways) in shown.iter().enumerate() {
                    let r = ways[0];
                    let corner = vec2((i % COLUMNS) as f32 * step, (i / COLUMNS) as f32 * ROW);
                    let cell = Rect::from_min_size(all.min + corner, vec2(step, ROW));
                    let id = text_of(&r["recipe"]);
                    let here = ways.iter().any(|r| r["recipe"] == self.recipe.as_str());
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
                    let name = if ways.len() > 1 {
                        kit.words.name("item", text_of(&r["outputs"][0]["item"]))
                    } else {
                        kit.words.name("recipe", id)
                    };
                    kit.speak(&press, &name, true);
                    // The way that was chosen stays chosen.
                    if press.clicked() && !here {
                        chosen = Some(id.to_owned());
                    }
                    kit.tip(press, &name);
                }
            });
        });
        chosen
    }

    /// The chosen thing, what it takes, and the key that makes it. `ways` are all recipes of it that the hands know.
    fn detail(&mut self, ui: &mut Ui, kit: &Kit, r: &Value, ways: &[&Value], on: Rect, now: f64) -> Option<Next> {
        let p = ui.painter().clone();
        let w = &kit.words;
        let outputs = list(&r["outputs"]);
        let none = Value::Null;
        let first = outputs.first().unwrap_or(&none);
        let item = format!("item.{}", text_of(&first["item"]));
        let recipe = text_of(&r["recipe"]);
        // Runs that there are goods for. One press makes one piece, and what a run gave beyond is owed and waits.
        let runs = num(&r["times"]).max(0.0) as u64;
        let each = num(&first["amount"]).max(1.0) as u64;
        let owed = num(&r["owed"]).max(0.0) as u64;
        let most = runs * each + owed;
        // Where its bench is in reach, it is made like anything else.
        let bench = r["bench"].as_str().filter(|_| !yes(&r["near"])).map(|b| w.name("machine", b));
        let room = r["room"] != false;
        let can = most >= 1 && bench.is_none() && room;
        let mut next = None;
        let works = kit.making.first().filter(|m| m.recipe == recipe);
        let made = kit.made.as_ref().filter(|(of, at)| of == recipe && now - at < COMES_OUT);

        let x = on.center().x;
        let many = ways.len() > 1;
        let side = (on.width() * 0.62).min(on.height() * if many { 0.38 } else { 0.44 });
        let middle = pos2(x, on.top() + on.height() * if many { 0.31 } else { 0.35 });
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

        let mut y = middle.y + side * 0.5 + 14.0;
        let gives = num(&first["amount"]).max(1.0);
        let mut name = if many { w.name("item", text_of(&first["item"])) } else { w.name("recipe", recipe) };
        if gives > 1.0 {
            name = format!("{name} × {}", w.number(gives, 0));
        }
        m::words(&p, pos2(x, y), Align::Center, &name, 31.0, m::BONE, Weight::Title, true);
        y += 42.0;
        // How long it takes, what comes with it, and how many there are already, which leads to them in the bag.
        let size = m::SENTENCE;
        let long = |words: &str, weight: Weight, size: f32| {
            p.layout_no_wrap(words.to_owned(), weight.font(size), m::BONE).size().x
        };
        let mut facts = vec![w.with("craft.seconds", &[("n", &w.number(num(&r["seconds"]), 0))])];
        facts.extend(outputs.iter().filter(|o| yes(&o["by_product"])).map(|o| {
            let name = w.name("item", text_of(&o["item"]));
            w.with("bag.also", &[("n", &w.number(num(&o["amount"]), 0)), ("name", &name)])
        }));
        let facts = facts.join("  ·  ");
        let have = num(&r["have"]);
        let held = (have > 0.0).then(|| w.with("craft.in_bag", &[("n", &w.number(have, 0))]));
        let wide =
            long(&facts, Weight::Medium, size) + held.as_ref().map_or(0.0, |h| 24.0 + long(h, Weight::Medium, size));
        let from = pos2(x - wide / 2.0, y);
        m::words(&p, from, Align::Min, &facts, size, m::DIM, Weight::Medium, true);
        if let Some(held) = held {
            let at = from + vec2(wide - long(&held, Weight::Medium, size), 0.0);
            if m::word_button(ui, kit, at, &held, size, false, true).clicked() {
                next = Some(Next::Bag(text_of(&first["item"]).to_owned()));
            }
        }
        y += 34.0;
        if many {
            self.ways(ui, kit, ways, pos2(x, y + 20.0), now);
            y += 50.0;
        }
        // More than one only when asked for, and never more than there are goods for.
        self.times = self.times.clamp(1, most.clamp(1, MOST_TIMES));
        let wanted = self.times.saturating_sub(owed).div_ceil(each).max(1);
        let inputs = list(&r["inputs"]);
        let places = m::costs_in(&p, kit, pos2(x, y + 28.0), on.width() - 80.0, inputs, wanted as f64);
        for (i, place) in inputs.iter().zip(places) {
            let item = text_of(&i["item"]);
            let press = ui.interact(place.expand(4.0), ui.scope_id().with(("takes", item)), Sense::click());
            let name = w.name("item", item);
            kit.speak(&press, &w.with("craft.takes", &[("name", &name)]), true);
            if press.hovered() || press.has_focus() {
                let (a, b) = (place.left_bottom() + vec2(0.0, 6.0), place.right_bottom() + vec2(0.0, 6.0));
                m::line(&p, a, b, 1.0, m::faded(m::BONE, 0.7), false);
            }
            if press.clicked() {
                self.missing = Some((item.to_owned(), (num(&i["need"]) * wanted as f64) as u64));
                self.source = Value::Null;
                next = Some(Next::Ask);
            }
            kit.tip(press, &name);
        }

        let foot = pos2(x, y + 94.0);
        let question = json!({"ask": "pinned", "recipe": recipe, "times": wanted});
        let pinned = self.followed["ask"] == "pinned" && self.followed["recipe"] == recipe;
        let pin = kit.say(if pinned { "craft.unpin" } else { "craft.pin" });
        let at = pos2(x - long(&pin, Weight::Medium, size) / 2.0, foot.y + 30.0);
        if m::word_button(ui, kit, at, &pin, size, pinned, true).clicked() {
            next = Some(Next::Follow(if pinned { self.followed.clone() } else { question }));
        }
        let full = kit.making.len() >= MOST_QUEUED;
        let why = match &bench {
            Some(bench) => Some(w.with("bag.bench", &[("machine", bench)])),
            None if most >= 1 && !room => Some(kit.say("craft.no_room")),
            None if full => Some(kit.say("craft.queue_full")),
            None => None,
        };
        let down = self.key_down(ui, kit);
        let pressed = down && !std::mem::replace(&mut self.down, down);
        if let Some(why) = why {
            m::words(&p, foot - vec2(0.0, 13.0), Align::Center, &why, m::ITEM, m::DIM, Weight::Title, true);
            return next;
        }
        let text = w.with("craft.make", &[("n", &w.number(self.times as f64, 0))]);
        let more = most > 1;
        let all = kit.say("craft.most");
        let wide = 44.0 + long(&text, Weight::Title, m::ITEM);
        let steps = if more { 100.0 + long(&all, Weight::Medium, size) } else { 0.0 };
        let from = pos2(foot.x - (wide + steps) / 2.0, foot.y);
        let clicked = self.key(ui, kit, from, &text, can, works.map(|m| run_share(m, now)));
        if more {
            let top = foot.y - m::ITEM * 0.62;
            let mut at = pos2(from.x + wide + 32.0, top);
            for (sign, on, to) in
                [("-", self.times > 1, self.times - 1), ("+", self.times < most.min(MOST_TIMES), self.times + 1)]
            {
                let r = m::word_button(ui, kit, at, sign, m::ITEM, false, on);
                if r.clicked() {
                    self.times = to;
                }
                at.x += 28.0;
            }
            if m::word_button(ui, kit, pos2(at.x + 8.0, top + 3.0), &all, size, false, true).clicked() {
                self.times = most.min(MOST_TIMES);
            }
        }
        if can && (clicked || pressed) {
            let times = std::mem::replace(&mut self.times, 1);
            next = Some(Next::Wish(json!({"do": "craft_by_hand", "recipe": recipe, "times": times, "pieces": true})));
        }
        next
    }

    /// The ways to one thing, each as the goods that the others don't take.
    fn ways(&mut self, ui: &Ui, kit: &Kit, ways: &[&Value], middle: Pos2, now: f64) {
        const SIDE: f32 = 40.0;
        let takes = |r: &Value, item: &Value| list(&r["inputs"]).iter().any(|i| i["item"] == *item);
        let mut x = middle.x - (ways.len() as f32 * (SIDE + 14.0) - 14.0) / 2.0;
        for r in ways {
            let id = text_of(&r["recipe"]);
            let own = list(&r["inputs"]).iter().find(|i| !ways.iter().all(|o| takes(o, &i["item"])));
            let item = text_of(&own.unwrap_or(&r["inputs"][0])["item"]);
            let on = Rect::from_min_size(pos2(x, middle.y - SIDE / 2.0), Vec2::splat(SIDE));
            let press = ui.interact(on.expand(5.0), ui.scope_id().with(("way", id)), Sense::click());
            let tint = if num(&r["times"]) >= 1.0 { Color32::WHITE } else { Color32::from_gray(120) };
            kit.draw_icon(ui.painter(), &format!("item.{item}"), on, tint);
            let under = on.bottom() + 5.0;
            if id == self.recipe {
                m::lit_line(ui.painter(), pos2(on.left() + 6.0, under), pos2(on.right() - 6.0, under), 2.0, 1.0);
            }
            let name = kit.words.with("craft.way", &[("name", &kit.words.name("item", item))]);
            kit.speak(&press, &name, true);
            if press.clicked() && id != self.recipe {
                self.take(id, now);
            }
            kit.tip(press, &name);
            x += SIDE + 14.0;
        }
    }

    /// Where the thing that was pressed comes from: the next step to it, and every way to make it.
    fn origin(&mut self, ui: &mut Ui, kit: &Kit, by_hand: &[Value], on: Rect, now: f64) -> Option<Next> {
        let p = ui.painter().clone();
        let (w, about) = (&kit.words, self.source.clone());
        let (item, need) = self.missing.clone()?;
        let left = on.center().x - 190.0;
        let mut y = on.top() + 104.0;
        if m::word_button(ui, kit, pos2(left, y), &kit.say("craft.back"), m::ITEM, false, true).clicked() {
            self.missing = None;
            return None;
        }
        y += 44.0;
        let picture = Rect::from_min_size(pos2(left, y), Vec2::splat(84.0));
        m::pool(kit, &p, picture.center(), Vec2::splat(130.0), 0.5);
        kit.draw_icon(&p, &format!("item.{item}"), picture, Color32::WHITE);
        m::fitted(&p, pos2(left + 100.0, y + 10.0), 300.0, &w.name("item", &item), 31.0, m::BONE, Weight::Title);
        if about.is_null() {
            return None;
        }
        let have = num(&about["have"]);
        let colour = if have < need as f64 { BAD } else { m::DIM };
        let words = if have < need as f64 {
            w.have_of_need(have, need as f64)
        } else {
            w.with("craft.in_bag", &[("n", &w.number(have, 0))])
        };
        m::words(&p, pos2(left + 100.0, y + 50.0), Align::Min, &words, m::ITEM, colour, Weight::Title, true);
        y += 104.0;
        super::hud::step(kit, &kit.keys, &p, left, &mut y, &about["step"]);
        y += 22.0;
        let hands = |way: &Value| by_hand.iter().any(|r| r["recipe"] == way["recipe"]);
        let mut made: Vec<&Value> = list(&about["made"]).iter().collect();
        // One's own hands are always there.
        made.sort_by_key(|way| (yes(&way["locked"]), !hands(way)));
        for way in made.into_iter().take(MOST_WAYS) {
            let recipe = text_of(&way["recipe"]);
            let hands = hands(way);
            let machine = text_of(&way["machines"][0]);
            let (icon, mut words) = if hands || machine.is_empty() {
                (format!("item.{item}"), kit.say("craft.from.hand"))
            } else {
                (format!("machine.{machine}"), w.name("machine", machine))
            };
            let locked = yes(&way["locked"]);
            if locked {
                let unlock = text_of(&way["unlock"]);
                words = w.with("craft.from.locked", &[("way", &words), ("unlock", &w.name("unlock", unlock))]);
            }
            let row = Rect::from_min_size(pos2(left, y), vec2(380.0, 44.0));
            let tint = if locked { Color32::from_gray(110) } else { Color32::WHITE };
            kit.draw_icon(&p, &icon, Rect::from_min_size(row.min, Vec2::splat(40.0)), tint);
            let at = row.min + vec2(52.0, 0.0);
            if hands {
                if m::word_button(ui, kit, at, &words, m::SENTENCE, false, true).clicked() {
                    self.take(recipe, now);
                    self.seek = true;
                }
            } else {
                m::fitted(&p, at, 320.0, &words, m::SENTENCE, if locked { m::FAINT } else { m::BONE }, Weight::Medium);
            }
            let goods = list(&way["inputs"])
                .iter()
                .map(|i| format!("{} {}", w.number(num(&i["amount"]), 0), w.name("item", text_of(&i["item"]))));
            let goods = goods.collect::<Vec<_>>().join(", ");
            m::fitted(&p, at + vec2(0.0, 22.0), 320.0, &goods, m::LEAST, m::FAINT, Weight::Medium);
            y += 54.0;
        }
        None
    }

    /// The key that makes it, with a ring around it that closes with each run. Says whether it was clicked.
    fn key(&self, ui: &Ui, kit: &Kit, at: Pos2, text: &str, on: bool, share: Option<f32>) -> bool {
        let p = ui.painter();
        let ink = if on || share.is_some() { m::BONE } else { m::OFF };
        let galley = p.layout_no_wrap(text.to_owned(), Weight::Title.font(m::ITEM), ink);
        let place = Rect::from_min_size(at - vec2(4.0, 20.0), vec2(48.0 + galley.size().x, 40.0));
        let sense = if on { Sense::click() } else { Sense::hover() };
        let r = ui.interact(place, ui.scope_id().with("make"), sense);
        let middle = at + vec2(17.0, 0.0);
        let near = on && (r.hovered() || r.has_focus());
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
        r.clicked()
    }

    /// The use key, unless somebody is writing or it still is down from opening the bench.
    fn key_down(&mut self, ui: &Ui, kit: &Kit) -> bool {
        if kit.pad {
            return false;
        }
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

/// The kinds to choose between, and a search, on one line from `at`. Returns where the things begin, and whether another
/// kind was chosen.
pub(super) fn sift(ui: &mut Ui, kit: &Kit, at: Pos2, wide: f32, only: &mut usize, search: &mut String) -> (f32, bool) {
    let (mut x, mut other) = (at.x, false);
    for (n, name) in ["craft.all"].into_iter().chain(KINDS.iter().map(|(name, _)| *name)).enumerate() {
        let r = m::word_button(ui, kit, pos2(x, at.y), &kit.say(name), m::SENTENCE, n == *only, true);
        if r.clicked() {
            (*only, other) = (n, true);
        }
        x = r.rect.right() + 14.0;
    }
    let place = Rect::from_min_max(pos2(x + 6.0, at.y - 4.0), pos2((at.x + wide).max(x + 120.0), at.y + 24.0));
    seek(ui, kit, place, search);
    (place.bottom() + 16.0, other)
}

/// A line to write on what is looked for.
pub(super) fn seek(ui: &mut Ui, kit: &Kit, place: Rect, search: &mut String) {
    m::line(ui.painter(), place.left_bottom(), place.right_bottom(), 1.0, m::faded(m::BONE, 0.45), false);
    fine::lens(ui.painter(), place.left_center() + vec2(9.0, 0.0));
    let hint = kit.say("craft.search");
    if search.is_empty() {
        let at = place.min + vec2(26.0, 4.0);
        m::words(ui.painter(), at, Align::Min, &hint, m::SENTENCE, m::OFF, Weight::Medium, false);
    }
    let edit = egui::TextEdit::singleline(search)
        .char_limit(30)
        .frame(egui::Frame::NONE)
        .font(Weight::Medium.font(m::SENTENCE))
        .text_color(m::BONE)
        .desired_width(place.width() - 28.0);
    let r = ui.put(Rect::from_min_max(place.min + vec2(24.0, 2.0), place.max - vec2(2.0, 2.0)), edit);
    kit.spoken.borrow_mut().push((hint, r.rect, true));
}

/// The kinds of things made by hand, with the categories of the content that each holds.
const KINDS: [(&str, &[&str]); 4] = [
    ("bag.kind.material", &["metal", "material", "textile", "ore", "wood", "liquid", "alchemy", "reagent"]),
    ("bag.kind.part", &["part", "assembly", "barrel", "masterwork"]),
    ("bag.kind.food", &["crop", "food", "treatment"]),
    ("bag.kind.gear", &["tool", "gear", "ammunition"]),
];

/// A category that is in none of the lists counts as a part.
pub(super) fn kind_of(category: &str) -> usize {
    KINDS.iter().position(|(_, of)| of.contains(&category)).unwrap_or(1)
}
