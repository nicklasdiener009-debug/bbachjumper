//! The tools. At the left the five kinds, each as the one that is in use. In the middle everything that the chosen one can
//! be put together from, as real pictures: heads, the same head of every metal, hafts and what is bound around them, and
//! under that what such a tool gets, and how fast. At the right the tool itself, put together from these parts. What isn't
//! there is a thin line of light. Choosing costs nothing; only making pays.

use super::guild::missing;
use super::parts::Fitting;
use super::smith::{Looks, Pace, Smithing, Step};
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::tool_look::{square, Is, Tool};
use crate::{fine, Door, Next, Want};
use egui::{pos2, vec2, Align, Color32, Painter, Pos2, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

/// How wide the kinds stand, and the tool itself.
const KINDS: f32 = 112.0;
const SIDE: f32 = 344.0;
/// How tall the pictures of heads, metals, hafts and bindings are.
const TALL: [f32; 4] = [84.0, 56.0, 66.0, 54.0];
/// Below this part of what a new one lasts the page offers to mend it.
const WORN: f64 = 0.9;
/// Seconds in which a tool comes together.
const COMES: f64 = 1.3;

#[derive(Default)]
pub struct Tools {
    about: Value,
    /// The balance numbers that the anvil goes by.
    numbers: Value,
    tool: String,
    /// The parts looked at, by their numbers. None: those of the piece, or of the one in use.
    make: Option<[u64; 4]>,
    /// The own piece that is changed, 0: a new one.
    piece: u64,
    /// Whether this kind has been looked at: the first look goes to the one in use.
    seen: bool,
    /// The own ones of this kind before a new one was made. Once it is there it is the one looked at.
    before: Option<Vec<u64>>,
    smith: Option<(Smithing, Looks)>,
    fitting: Option<Fitting>,
    /// Since when the tool at the right comes together.
    comes: Option<Option<f64>>,
}

fn numbers_of(parts: &Value) -> [u64; 4] {
    std::array::from_fn(|n| parts[n].as_u64().unwrap_or(0))
}

fn tag_of(piece: &Value) -> u64 {
    num(&piece["tag"]) as u64
}

/// The parts of the tool that this kind shows: the one in use, or the plain one as lines.
fn at_hand(kind: &Value) -> (Tool, bool) {
    let own = &kind["at_hand"];
    let parts = if own.is_null() { &kind["plain"] } else { &own["parts"] };
    (Tool::read(text_of(&kind["id"]), parts), !own.is_null())
}

impl Tools {
    pub fn refresh(&mut self, door: &dyn Door) {
        if self.numbers.is_null() {
            self.numbers = door.ask(&json!({"ask": "gear"}))["numbers"].take();
        }
        let ask = json!({"ask": "tools", "tool": self.tool, "make": self.make, "piece": self.piece});
        self.about = door.ask(&ask);
        self.tool = text_of(&self.about["tool"]).to_owned();
        let own = list(&self.about["own"]);
        let new = |before: &Vec<u64>| own.iter().find(|t| !before.contains(&tag_of(t)));
        let to = match std::mem::replace(&mut self.seen, true) {
            false => own.iter().find(|t| yes(&t["on"])).or(own.first()),
            true => self.before.as_ref().and_then(new),
        };
        if let Some(to) = to {
            (self.piece, self.make, self.before) = (tag_of(to), Some(numbers_of(&to["make"])), None);
            return self.refresh(door);
        }
        self.make = Some(numbers_of(&self.about["make"]));
        self.piece = num(&self.about["piece"]) as u64;
        if let Some(fitting) = &mut self.fitting {
            fitting.refresh(door);
        }
    }

    /// Before the page is opened again: the same tool is still looked at.
    pub fn again(&mut self) {
        *self = Self { tool: std::mem::take(&mut self.tool), ..Self::default() };
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("tools.title"), vec2(1240.0, 690.0));
        let closed = if w.closed { Next::Close } else { Next::Stay };
        if self.about["tools"].is_null() {
            return closed;
        }
        if self.smith.is_some() {
            return self.at_the_anvil(ui, kit, w.room);
        }
        if let Some(fitting) = &mut self.fitting {
            let (next, back) = fitting.show(ui, kit, w.room, &self.numbers);
            let changed = fitting.changed();
            if back {
                self.fitting = None;
            }
            return if back || changed && matches!(next, Next::Stay) { Next::Ask } else { next };
        }
        let screen = ui.ctx().content_rect();
        let edge = margin(screen);
        let mut room = Rect::from_min_max(
            pos2(screen.left() + edge, screen.top() + 100.0),
            pos2(screen.right() - edge, screen.bottom() - 58.0),
        );
        let kinds = cut_left(&mut room, KINDS);
        let side = cut_right(&mut room, SIDE);
        room.min.x += 14.0;
        room.max.x -= 22.0;
        let about = std::mem::take(&mut self.about);
        let mut asks = self.kinds(ui, kit, kinds, &about);
        asks |= self.choices(ui, kit, room, &about);
        let side = Rect::from_min_max(pos2(side.left(), screen.top() + 40.0), side.max);
        let next = self.told(ui, kit, side, &about);
        self.about = about;
        match next {
            Some(next) => next,
            None if asks => Next::Ask,
            None => closed,
        }
    }

    fn at_the_anvil(&mut self, ui: &mut Ui, kit: &Kit, room: Rect) -> Next {
        let Some((smithing, looks)) = &mut self.smith else { return Next::Stay };
        match smithing.show(ui, kit, room, &Pace::read(&self.numbers), looks) {
            Step::Goes => Next::Stay,
            Step::Sounds(sound) => Next::Want(Want::Sound(sound)),
            Step::Made(work) => {
                let about = std::mem::take(&mut self.about);
                let next = self.wish(&about, json!(work));
                self.about = about;
                next
            }
            Step::Over => {
                (self.smith, self.comes) = (None, Some(None));
                Next::Ask
            }
            Step::Left => {
                self.smith = None;
                Next::Stay
            }
        }
    }

    /// The wish that makes these parts a tool, or puts them into the own one.
    fn wish(&mut self, about: &Value, work: Value) -> Next {
        let (item, base) = (&about["item"], &about["base"]);
        Next::Wishes(vec![match self.piece {
            0 => {
                self.before = Some(list(&about["own"]).iter().map(tag_of).collect());
                json!({"do": "parts_make", "item": item, "base": base, "parts": [], "work": work})
            }
            piece => json!({"do": "parts_refit", "piece": piece, "base": base, "work": work}),
        }])
    }

    /// The five kinds, each with the tool that is in use, or with the lines of a plain one.
    fn kinds(&mut self, ui: &Ui, kit: &Kit, on: Rect, about: &Value) -> bool {
        let kinds = list(&about["tools"]);
        let step = on.height() / kinds.len().max(1) as f32;
        let side = (step - 26.0).min(on.width() - 12.0);
        let mut pressed = None;
        let p = ui.painter();
        for (n, kind) in kinds.iter().enumerate() {
            let id = text_of(&kind["id"]);
            let cell = Rect::from_min_size(on.min + vec2(0.0, n as f32 * step), vec2(on.width(), step - 4.0));
            let name = kit.say(&format!("tools.{id}"));
            let r = ui.interact(cell, ui.scope_id().with(("kind", id)), Sense::click());
            kit.speak(&r, &name, true);
            let here = self.tool == id;
            let near = here || r.hovered() || r.has_focus();
            let picture = square(pos2(cell.center().x, cell.top() + side / 2.0), side);
            if here {
                fine::glow(p, picture.center(), Vec2::splat(side * 0.8), m::faded(m::LIT, 0.2));
            }
            let (tool, there) = at_hand(kind);
            let is = if there { Is::There } else { Is::Missing(if near { 0.8 } else { 0.5 }) };
            let grown = ui.ctx().animate_bool_with_time(r.id.with("size"), near, 0.1);
            kit.look.tools.paint(p, picture.expand(3.0 * grown), &tool, [is; 3], 0.0);
            let ink = if near { m::BONE } else { m::DIM };
            let at = pos2(cell.center().x, picture.bottom() + 3.0);
            m::words(p, at, Align::Center, &name, m::SENTENCE, ink, Weight::Medium, false);
            if r.clicked() && !here {
                pressed = Some(id.to_owned());
            }
        }
        let Some(id) = pressed else { return false };
        *self = Self { tool: id, numbers: self.numbers.take(), ..Self::default() };
        true
    }

    /// Everything that it can be put together from, slot by slot, and under it what such a tool gets.
    fn choices(&mut self, ui: &mut Ui, kit: &Kit, on: Rect, about: &Value) -> bool {
        let chosen = Tool::read(&self.tool, &about["parts"]);
        let make = numbers_of(&about["make"]);
        let mut y = on.top();
        let mut pressed = None;
        for (slot, row) in list(&about["slots"]).iter().enumerate() {
            let place = Rect::from_min_size(pos2(on.left(), y), vec2(on.width(), 20.0 + TALL[slot]));
            if let Some(number) = row_of(ui, kit, place, slot, row, &chosen, make[slot]) {
                pressed = Some((slot, number));
            }
            y = place.bottom() + 12.0;
        }
        gets(ui, kit, Rect::from_min_max(pos2(on.left(), y + 4.0), on.max), about);
        let Some((slot, number)) = pressed else { return false };
        let mut make = make;
        make[slot] = number;
        self.make = Some(make);
        true
    }

    /// The tool itself, what it is good for beside the one it is compared with, the own ones, and what making it takes.
    fn told(&mut self, ui: &mut Ui, kit: &Kit, on: Rect, about: &Value) -> Option<Next> {
        let p = ui.painter().clone();
        let own = list(&about["own"]);
        let why = text_of(&about["why"]);
        let button = Rect::from_min_max(pos2(on.left(), on.bottom() - 46.0), on.max);
        let costs = button.top() - 40.0;
        let row = costs - 92.0;
        let numbers = row - 62.0;
        let side = (numbers - on.top() - 6.0).min(on.width());
        let picture = square(pos2(on.center().x, on.top() + side / 2.0), side);

        // What is already in the own piece is there, and so is what the bag has the goods for.
        let mine = own.iter().find(|t| t["tag"] == self.piece && self.piece > 0);
        let old = mine.map(|t| numbers_of(&t["make"]));
        let now = numbers_of(&about["make"]);
        let is = |slots: &[usize]| {
            let fine = slots.iter().all(|slot| {
                let part =
                    list(&about["slots"][*slot]["parts"]).iter().find(|p| num(&p["number"]) as u64 == now[*slot]);
                let paid = part.is_some_and(|p| num(&p["have"]) >= num(&p["need"]) && text_of(&p["stage"]).is_empty());
                paid || old.is_some_and(|o| slots.iter().all(|s| o[*s] == now[*s]))
            });
            if fine {
                Is::There
            } else {
                Is::Missing(1.0)
            }
        };
        let tool = Tool::read(&self.tool, &about["parts"]);
        let time = ui.input(|i| i.time);
        let apart = match &mut self.comes {
            Some(since) => {
                let gone = (time - *since.get_or_insert(time)) / COMES;
                ui.ctx().request_repaint();
                if gone >= 1.0 {
                    self.comes = None;
                }
                (1.0 - gone).max(0.0) as f32
            }
            None => 0.0,
        };
        m::pool(kit, &p, picture.center() + vec2(0.0, side * 0.1), vec2(side * 0.6, side * 0.5), 0.55);
        kit.look.tools.paint(&p, picture, &tool, [is(&[2]), is(&[3]), is(&[0, 1])], apart);

        let columns = list(&about["numbers"]);
        for (n, one) in columns.iter().enumerate() {
            let wide = on.width() / columns.len().max(1) as f32;
            number(&p, kit, pos2(on.left() + (n as f32 + 0.5) * wide, numbers), one);
        }
        let asks = self.own(ui, kit, Rect::from_min_size(pos2(on.left(), row), vec2(on.width(), 80.0)), own);

        let mut next = None;
        let words = |key: &str| kit.say(&format!("tools.{key}"));
        let held = mine.is_some_and(|t| yes(&t["on"]));
        let worn = mine.is_some_and(|t| num(&t["left"]) < num(&t["full"]) * WORN);
        let mends = mine.map(|t| list(&t["mend"])).filter(|c| held && worn && !c.is_empty());
        let cost = match why {
            "same" => mends,
            "stage" | "full" => None,
            _ => Some(list(&about["cost"])),
        };
        if let Some(cost) = cost {
            m::costs_in(&p, kit, pos2(on.center().x, costs), on.width(), cost, 1.0);
        }
        let press = |key, can| m::main_button(ui, kit, button, &words(key), can).clicked();
        let why_not = match (why, cost) {
            ("stage", _) => {
                let stage = kit.words.name("stage", text_of(&about["stage"]));
                Some(kit.words.with("tools.later", &[("stage", &stage)]))
            }
            ("full", _) => Some(kit.words.with("tools.full", &[("n", &num(&about["most"]).to_string())])),
            ("same", Some(cost)) => {
                if press("mend", cost.iter().all(|c| num(&c["have"]) >= num(&c["need"]))) {
                    next = Some(Next::Wishes(vec![json!({"do": "mend", "item": about["item"]})]));
                }
                None
            }
            ("same", None) => {
                if press(if held { "in_hand" } else { "take" }, !held) {
                    next = Some(Next::Wishes(vec![json!({"do": "parts_wear", "piece": self.piece, "on": true})]));
                }
                None
            }
            _ => {
                if press(if self.piece == 0 { "make" } else { "change" }, why.is_empty()) {
                    next = Some(self.begin(kit, about));
                }
                None
            }
        };
        if let Some(why_not) = why_not {
            let at = pos2(on.center().x, button.top() + 14.0);
            m::words(&p, at, Align::Center, &why_not, m::SENTENCE, m::DIM, Weight::Medium, false);
        }
        // What is set into its sockets has a page of its own.
        if why == "same" || self.piece == 0 && why.is_empty() {
            let at = pos2(on.right() - 70.0, on.top() + side - 20.0);
            if m::word_button(ui, kit, at, &words("fit"), m::SENTENCE, false, true).clicked() {
                let goods = text_of(&about["item"]).to_owned();
                let name = kit.say(&format!("tools.{}", self.tool));
                let picture = format!("item.{goods}");
                let base = num(&about["base"]) as u32;
                self.fitting = Some(Fitting::of(goods, base, self.piece, name, picture));
                next = Some(Next::Ask);
            }
        }
        next.or(asks.then_some(Next::Ask))
    }

    /// Where a head is forged the anvil waits; a haft and what is around it are changed in a moment.
    fn begin(&mut self, kit: &Kit, about: &Value) -> Next {
        if !yes(&about["forge"]) {
            self.comes = Some(None);
            return self.wish(about, json!(vec![0; 6]));
        }
        let looks = Looks {
            name: kit.say(&format!("tools.{}", self.tool)),
            picture: format!("item.{}", text_of(&about["item"])),
            tint: Color32::WHITE,
            parts: list(&about["cost"]).iter().map(|c| text_of(&c["item"]).to_owned()).collect(),
        };
        self.smith = Some((Smithing::new(0, num(&about["base"]) as u32, false), looks));
        Next::Stay
    }

    /// The own ones of this kind and a new one, small. The one that is changed has light under it, the one in use a mark.
    fn own(&mut self, ui: &Ui, kit: &Kit, on: Rect, own: &[Value]) -> bool {
        if own.is_empty() {
            return false;
        }
        const SIDE: f32 = 58.0;
        let step = (on.width() / (own.len() + 1) as f32).min(76.0);
        let left = on.center().x - step * (own.len() + 1) as f32 / 2.0;
        let mut pressed = None;
        let p = ui.painter();
        for (n, piece) in own.iter().map(Some).chain([None]).enumerate() {
            let tag = piece.map_or(0, tag_of);
            let cell = Rect::from_min_size(pos2(left + n as f32 * step, on.top()), vec2(step, 78.0));
            let kind = format!("tools.{}", self.tool);
            let name = kit.say(if piece.is_some() { &kind } else { "tools.new" });
            let r = ui.interact(cell, ui.scope_id().with(("own", tag)), Sense::click());
            kit.speak(&r, &name, true);
            let here = self.piece == tag;
            let near = here || r.hovered() || r.has_focus();
            let picture = square(pos2(cell.center().x, cell.top() + SIDE / 2.0), SIDE);
            if here {
                fine::glow(p, picture.center(), Vec2::splat(SIDE * 0.8), m::faded(m::LIT, 0.24));
            }
            let under = picture.bottom() + 7.0;
            match piece {
                Some(piece) => {
                    let tool = Tool::read(&self.tool, &piece["parts"]);
                    kit.look.tools.paint(p, picture, &tool, [Is::There; 3], 0.0);
                    let part = (num(&piece["left"]) / num(&piece["full"]).max(1.0)).clamp(0.0, 1.0) as f32;
                    let (from, long) = (pos2(picture.left() + 6.0, under), SIDE - 12.0);
                    m::rule(p, from, long, 0.5, false);
                    let ink = if part < 0.25 { BAD } else { m::BONE };
                    m::line(p, from, from + vec2(long * part, 0.0), 2.0, ink, false);
                    if yes(&piece["on"]) {
                        fine::tick(p, picture.right_top() + vec2(-8.0, 8.0), 11.0);
                    }
                }
                None => {
                    let ink = if near { m::LIT } else { m::faded(m::LIT, 0.6) };
                    let c = picture.center();
                    m::line(p, c - vec2(11.0, 0.0), c + vec2(11.0, 0.0), 1.5, ink, false);
                    m::line(p, c - vec2(0.0, 11.0), c + vec2(0.0, 11.0), 1.5, ink, false);
                }
            }
            if r.clicked() && !here {
                pressed = Some((tag, piece.map(|t| numbers_of(&t["make"]))));
            }
        }
        let Some((tag, make)) = pressed else { return false };
        self.piece = tag;
        self.make = make.or(self.make);
        true
    }
}

/// One slot: the name of what is chosen, or of what the pointer is on with the one thing to know about it, and all that
/// fits as pictures. Returns the number of the one that was pressed.
fn row_of(ui: &Ui, kit: &Kit, on: Rect, slot: usize, row: &Value, chosen: &Tool, now: u64) -> Option<u64> {
    let parts = list(&row["parts"]);
    let p = ui.painter();
    let wide = (on.width() / parts.len().max(1) as f32).min(TALL[slot] * 1.7);
    let mut pressed = None;
    let mut about = parts.iter().find(|p| num(&p["number"]) as u64 == now);
    let mut over = false;
    for (n, part) in parts.iter().enumerate() {
        let (id, number) = (text_of(&part["id"]), num(&part["number"]) as u64);
        let place = pos2(on.left() + n as f32 * wide, on.top() + 20.0);
        let cell = Rect::from_min_size(place, vec2(wide, TALL[slot]));
        let r = ui.interact(cell, ui.scope_id().with(("part", id)), Sense::click());
        kit.speak(&r, &kit.words.name("tool_part", id), true);
        let here = number == now;
        let near = r.hovered() || r.has_focus();
        if near {
            (about, over) = (Some(part), true);
        }
        let grown = ui.ctx().animate_bool_with_time(r.id.with("size"), near || here, 0.1);
        let picture = cell.shrink2(vec2(5.0, 4.0)).expand(2.0 * grown);
        if here {
            fine::glow(p, picture.center(), vec2(wide * 0.62, TALL[slot] * 0.72), m::faded(m::LIT, 0.22));
        }
        let later = !text_of(&part["stage"]).is_empty();
        let short = num(&part["have"]) < num(&part["need"]);
        let is = match () {
            () if later => Is::Missing(if near || here { 0.7 } else { 0.32 }),
            () if short => Is::Missing(if near || here { 1.0 } else { 0.72 }),
            () => Is::There,
        };
        let mut ids = json!([chosen.head, format!("metal_{}", chosen.metal), format!("haft_{}", chosen.haft), "bare"]);
        ids[slot] = json!(id);
        let kind = if chosen.shape == "scythe" { "sickle" } else { &chosen.shape };
        let tool = Tool::read(kind, &ids);
        match slot {
            0 | 1 => kit.look.tools.part(p, picture, &tool, 2, is),
            2 => kit.look.tools.part(p, picture, &tool, 0, is),
            _ if tool.binding.is_empty() => {
                // Nothing around it: a short piece of the bare haft would say less than this.
                let c = picture.center();
                m::line(p, c - vec2(13.0, 0.0), c + vec2(13.0, 0.0), 1.5, m::faded(m::BONE, 0.7), false);
            }
            _ => kit.look.tools.part(p, picture, &tool, 1, is),
        }
        if r.clicked() && !here {
            pressed = Some(number);
        }
    }
    if let Some(part) = about {
        let id = text_of(&part["id"]);
        let ink = if over { m::BONE } else { m::DIM };
        let name = kit.words.name("tool_part", id);
        let end = m::words(p, on.min, Align::Min, &name, m::SENTENCE, ink, Weight::Title, false);
        if over || slot == 0 {
            let more = match text_of(&part["stage"]) {
                "" => kit.words.text("tool_part", id, "description").to_owned(),
                stage => kit.words.with("tools.later", &[("stage", &kit.words.name("stage", stage))]),
            };
            let at = pos2(end.right() + 12.0, on.top() + 1.0);
            m::words(p, at, Align::Min, &more, m::SENTENCE - 1.0, m::FAINT, Weight::Medium, false);
        }
    }
    pressed
}

/// What such a tool gets, each with how many times as fast as bare hands, or for a rod how far it hears it; what it can't
/// get is only lines. Under each what comes with it.
fn gets(ui: &Ui, kit: &Kit, on: Rect, about: &Value) {
    let all = list(&about["gets"]);
    let rod = about["tool"] == "rod";
    let p = ui.painter();
    let step = (on.width() / all.len().max(1) as f32).min(84.0);
    let side = step.min(46.0) - 4.0;
    for (n, one) in all.iter().enumerate() {
        let x = on.left() + (n as f32 + 0.5) * step;
        let picture = square(pos2(x, on.top() + side / 2.0), side);
        let key = format!("item.{}", text_of(&one["item"]));
        let cell = Rect::from_min_size(pos2(x - step / 2.0, on.top()), vec2(step, side + 20.0));
        let r = ui.interact(cell, ui.scope_id().with(("gets", n)), Sense::hover());
        kit.tip(r, &kit.words.name("item", text_of(&one["item"])));
        let Some(pace) = one["n"].as_f64() else {
            missing(kit, p, &key, picture, 0.55);
            continue;
        };
        kit.draw_icon(p, &key, picture, Color32::WHITE);
        let words = match rod {
            true => kit.words.number(pace, 0),
            false => format!("{}×", kit.words.number((pace / 10.0).round() / 10.0, 1)),
        };
        let ink = match one["was"].as_f64() {
            Some(was) if was < pace => GOOD,
            Some(was) if was > pace => BAD,
            None if !about["numbers"][0]["was"].is_null() => GOOD,
            _ => m::BONE,
        };
        let at = pos2(x, picture.bottom() + 3.0);
        let end = m::words(p, at, Align::Center, &words, m::LEAST + 1.0, ink, Weight::Bold, false).bottom();
        let (with, into) = (&one["with"], &one["into"]);
        let more = match () {
            () if !with.is_null() => {
                Some((with, kit.words.with("tools.every", &[("n", &num(&with["every"]).to_string())])))
            }
            () if !into.is_null() => {
                let n = num(&into["to"]) / num(&into["from"]).max(1.0);
                Some((into, format!("{}×", kit.words.number(n, 1))))
            }
            () => None,
        };
        if let Some((what, words)) = more {
            let small = square(pos2(x, end + 5.0 + 14.0), 28.0);
            kit.draw_icon(p, &format!("item.{}", text_of(&what["item"])), small, Color32::WHITE);
            let at = pos2(x, small.bottom() + 1.0);
            m::words(p, at, Align::Center, &words, m::LEAST, m::DIM, Weight::Medium, false);
        }
    }
    // What a head does that has no place under one of the goods.
    let trick = &about["trick"];
    let times = |n: &Value| kit.words.number(num(n) / 100.0, 1);
    let words = match text_of(&trick["does"]) {
        "crown" => kit.words.with("tools.crown", &[("n", &num(&trick["pct"]).to_string())]),
        "notch" => kit.words.with("tools.notch", &[("n", &num(&trick["pct"]).to_string())]),
        "swing" => kit.words.with("tools.swing", &[("n", &times(&trick["to"]))]),
        "fine" => kit.words.with("tools.fine", &[("n", &num(&trick["ring"]).to_string())]),
        "twice" => kit.say("tools.twice"),
        _ => return,
    };
    let at = pos2(on.left() + 4.0, on.top() + side + 28.0);
    m::words(p, at, Align::Min, &words, m::SENTENCE, m::LIT, Weight::Medium, false);
}

/// A number of the tool over its name, with a mark that says whether it is better than that of the one beside it.
fn number(p: &Painter, kit: &Kit, at: Pos2, one: &Value) {
    let id = text_of(&one["id"]);
    let (now, was) = (num(&one["n"]), one["was"].as_f64());
    let words = match id {
        "lasts" => kit.words.number(now, 0),
        _ => format!("{}%", kit.words.number(now, 0)),
    };
    let better = was.map(|was| if yes(&one["less"]) { was - now } else { now - was }).unwrap_or(0.0);
    let ink = match () {
        () if better > 0.0 => GOOD,
        () if better < 0.0 => BAD,
        () => m::BONE,
    };
    let on = m::words(p, at, Align::Center, &words, m::NAME, ink, Weight::Title, false);
    let name = kit.say(&format!("tools.number.{id}"));
    m::words(p, pos2(at.x, on.bottom() + 1.0), Align::Center, &name, m::LEAST, m::FAINT, Weight::Medium, false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A player with these axes, of which the first is in the hand.
    struct Owns(RefCell<Vec<u64>>);

    impl Door for Owns {
        fn send(&mut self, _: &Value) -> Value {
            unreachable!("the page asks for it with `Next`")
        }

        fn ask(&self, ask: &Value) -> Value {
            let own = |(n, tag): (usize, &u64)| json!({"tag": tag, "make": [tag % 4, 1, 1, 1], "on": n == 0});
            let own: Vec<Value> = self.0.borrow().iter().enumerate().map(own).collect();
            json!({"tool": "axe", "make": ask["make"], "piece": ask["piece"], "own": own})
        }
    }

    #[test]
    fn the_page_goes_on_to_what_was_made() {
        let door = Owns(RefCell::new(vec![5, 9]));
        let mut page = Tools { tool: "axe".into(), ..Tools::default() };
        page.refresh(&door);
        assert_eq!((page.piece, page.make), (5, Some([1, 1, 1, 1])), "first the one in the hand");
        (page.piece, page.make) = (0, Some([2, 1, 1, 1]));
        let about = door.ask(&json!({"make": page.make, "piece": 0}));
        assert!(matches!(page.wish(&about, json!([])), Next::Wishes(_)));
        page.refresh(&door);
        assert_eq!(page.piece, 0, "it isn't there yet");
        door.0.borrow_mut().push(14);
        page.refresh(&door);
        assert_eq!((page.piece, page.make), (14, Some([2, 1, 1, 1])));
        (page.piece, page.make) = (0, Some([3, 1, 1, 1]));
        page.refresh(&door);
        assert_eq!(page.piece, 0, "and then it stays where one looks");
    }
}
