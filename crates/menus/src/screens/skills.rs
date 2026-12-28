//! The web of skills. Six branches around the middle, from the first skill of each outwards to a choice between two; where
//! two branches meet lie the crossings that need both. What is learned is there and tied to the middle by light, what can
//! be learned now has a ring of light, everything else is only its lines. Around each runs how far it has grown. At the
//! right the chosen one large, with what it gives now and with every grade, and the way to it.

use super::guild::{comes, heading, light, missing};
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{fine, Door, Next};
use egui::{pos2, vec2, Align, Color32, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;

/// The branches in the order in which they lie around the middle; crossings are between neighbours.
const AROUND: [&str; 6] = ["fighting", "defending", "building", "tinkering", "farming", "exploring"];
/// How far out each ring lies, of the way to the last.
const FAR: [f32; 5] = [0.19, 0.39, 0.62, 0.815, 1.0];
/// How large a skill is, and one of the last ring, of the way from the middle to the last.
const SMALL_ONE: f32 = 0.125;
const LAST_ONE: f32 = 0.175;
/// Seconds in which the light runs along the web, and in which a new skill comes together.
const RUNS: f64 = 0.9;
const COMES: f64 = 1.6;
/// How often a skill gets better.
const GRADES: usize = 3;

/// Where a skill lies: its angle from the top, clockwise, and its ring from 0.
#[derive(Clone, Copy)]
struct Place {
    turn: f32,
    ring: usize,
}

#[derive(Default)]
pub struct Skills {
    about: Value,
    /// Where each skill lies, the middle of each branch, and the ties between them from the inner to the outer one.
    places: BTreeMap<String, Place>,
    middles: Vec<(String, f32)>,
    ties: Vec<(String, String)>,
    /// The skill that is told about.
    shown: String,
    since: Option<f64>,
    /// The skills that were learned a moment ago, and when that was first seen here.
    new: Vec<(String, Option<f64>)>,
}

impl Skills {
    pub fn refresh(&mut self, door: &dyn Door) {
        let old = std::mem::replace(&mut self.about, door.ask(&json!({"ask": "skills"})));
        let all = list(&self.about["skills"]);
        if self.places.len() != all.len() {
            (self.places, self.middles) = lay_out(all);
            let ties = |s: &Value| {
                let groups = list(&s["before"]).iter().flat_map(list);
                groups.map(|o| (text_of(o).to_owned(), text_of(&s["id"]).to_owned())).collect::<Vec<_>>()
            };
            self.ties = all.iter().flat_map(ties).collect();
        }
        if !old.is_null() {
            let had: BTreeSet<&str> = mine(list(&old["skills"])).collect();
            let new = mine(all).filter(|id| !had.contains(id)).map(|id| (id.to_owned(), None));
            self.new.extend(new.collect::<Vec<_>>());
        }
        if !self.places.contains_key(&self.shown) {
            // What can be learned now, or else the first of all.
            let now = all.iter().find(|s| !yes(&s["mine"]) && text_of(&s["why"]).is_empty());
            self.shown = now.or(all.first()).map_or(String::new(), |s| text_of(&s["id"]).to_owned());
        }
    }

    /// Before the page is opened again: the same skill is still looked at.
    pub fn again(&mut self) {
        *self = Self { shown: std::mem::take(&mut self.shown), ..Self::default() };
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, key: &str) -> Next {
        let w = kit.window(ui, &kit.say("skills.title"), vec2(1240.0, 690.0));
        let screen = ui.ctx().content_rect();
        let edge = margin(screen);
        let mut room = Rect::from_min_max(
            pos2(screen.left() + edge, screen.top() + 88.0),
            pos2(screen.right() - edge, screen.bottom() - 8.0),
        );
        let side = cut_right(&mut room, m::COLUMN);
        room.max.x -= 40.0;
        let now = ui.input(|i| i.time);
        let shown = std::mem::take(&mut self.about);
        self.web(ui, kit, room, &shown, now);
        let side =
            Rect::from_min_max(pos2(side.left(), screen.top() + 44.0), pos2(side.right(), screen.bottom() - 62.0));
        let chosen = list(&shown["skills"]).iter().find(|s| s["id"] == self.shown.as_str());
        let next = chosen.and_then(|skill| self.told(ui, kit, side, &shown, skill, key, now));
        self.about = shown;
        next.unwrap_or(if w.closed { Next::Close } else { Next::Stay })
    }

    fn web(&mut self, ui: &mut Ui, kit: &Kit, on: Rect, about: &Value, now: f64) {
        let p = ui.painter().clone();
        let all = list(&about["skills"]);
        let since = *self.since.get_or_insert(now);
        let run = ((now - since) / RUNS).clamp(0.0, 1.0) as f32;
        if run < 1.0 {
            ui.ctx().request_repaint();
        }
        // Wider than tall, as the screen is; the names at the sides stand outside.
        let reach =
            vec2(((on.width() - 110.0) / 2.0).min(on.height() * 0.72), on.height() / 2.0 / (1.0 + LAST_ONE / 2.0));
        let at = |far: f32, turn: f32| on.center() + vec2(turn.sin() * reach.x, -turn.cos() * reach.y) * far;
        let places = std::mem::take(&mut self.places);
        let place = |id: &str| places.get(id).map(|l| at(FAR[l.ring], l.turn));
        // From one skill to the next: outwards and around at the same time.
        let tie = |from: &str, to: &str| -> Vec<Pos2> {
            let (Some(a), Some(b)) = (places.get(from), places.get(to)) else { return vec![] };
            let around = (b.turn - a.turn + TAU * 1.5).rem_euclid(TAU) - TAU / 2.0;
            let step = |n: usize| {
                let t = n as f32 / 12.0;
                let eased = t * t * (3.0 - 2.0 * t);
                at(FAR[a.ring] + (FAR[b.ring] - FAR[a.ring]) * t, a.turn + around * eased)
            };
            (0..=12).map(step).collect()
        };
        let had: BTreeSet<&str> = mine(all).collect();
        let chosen = all.iter().find(|s| s["id"] == self.shown.as_str());
        let of = |field: &str| -> BTreeSet<&str> {
            chosen
                .map_or(&[][..], |s| list(&s[field]))
                .iter()
                .map(text_of)
                .chain(chosen.map(|s| text_of(&s["id"])))
                .collect()
        };
        let (way, back) = (of("way"), of("back"));
        let wants = chosen.is_some_and(|s| !yes(&s["mine"]));

        fine::glow(&p, on.center(), reach * 0.3, m::faded(m::LIT, 0.07));
        for id in had.iter().filter(|id| places.get(**id).is_some_and(|l| l.ring == 0)) {
            let to = place(id).unwrap_or(on.center());
            light(&p, &[on.center() + (to - on.center()).normalized() * reach.y * 0.11, to], run);
        }
        let mut lit = vec![];
        for (from, to) in &self.ties {
            let (a, b) = (had.contains(&**from), had.contains(&**to));
            if a && b {
                lit.push(tie(from, to));
                continue;
            }
            let on_the_way = wants && way.contains(&**to) && (a || way.contains(&**from));
            let open = a && all.iter().any(|s| s["id"] == to.as_str() && text_of(&s["why"]).is_empty());
            let (wide, strength) = match () {
                () if on_the_way => (1.6, 0.85),
                () if open => (1.0, 0.45),
                () => (1.0, 0.13),
            };
            p.add(Shape::line(tie(from, to), Stroke::new(wide, m::faded(m::LIT, strength))));
        }
        lit.iter().for_each(|way| light(&p, way, run));

        for (branch, turn) in &self.middles {
            self.branch(kit, &p, at(1.0, *turn), turn.sin(), branch, about);
        }
        let count = format!("{} / {}", num(&about["have"]), num(&about["most"]));
        let galley = p.layout_no_wrap(count, Weight::Title.font((reach.y * 0.085).round()), m::BONE);
        p.galley(on.center() - galley.size() / 2.0, galley, m::BONE);

        let mut pressed = None;
        let mut over = None;
        for skill in all {
            let (id, why) = (text_of(&skill["id"]), text_of(&skill["why"]));
            let (Some(middle), Some(lies)) = (place(id), places.get(id).copied()) else { continue };
            let side = reach.y * if lies.ring == 4 { LAST_ONE } else { SMALL_ONE };
            let cell = Rect::from_center_size(middle, Vec2::splat(side + 4.0));
            let r = ui.interact(cell, ui.scope_id().with(id), Sense::click());
            kit.speak(&r, text_of(&skill["name"]), true);
            let (here, own) = (self.shown == id, yes(&skill["mine"]));
            let near = r.hovered() || r.has_focus();
            let grown = ui.ctx().animate_bool_with_time(r.id.with("size"), near || here, 0.1);
            let on = Rect::from_center_size(middle, Vec2::splat(side + 9.0 * grown));
            let can = !own && why.is_empty();
            let like = kit.icon_key(text_of(&skill["like"]));
            // Its own dark ground, so that no tie runs through a picture.
            fine::glow(&p, middle, Vec2::splat(side * 0.95), Color32::from_black_alpha(210));
            if here {
                fine::glow(&p, middle, Vec2::splat(side * 1.1), m::faded(m::LIT, 0.3));
            }
            let strength = match () {
                () if can || wants && way.contains(id) => 1.0,
                () if near || here => 0.9,
                () if why == "other" => 0.3,
                () => 0.55,
            };
            match self.coming(id, now) {
                Some(share) => comes(kit, &p, &like, on, share),
                None if own => kit.draw_icon(&p, &like, on, Color32::WHITE),
                None => missing(kit, &p, &like, on, strength),
            }
            let ring = side / 2.0 + 5.0 + 4.0 * grown;
            if can {
                p.circle_stroke(middle, ring, Stroke::new(1.4, m::faded(m::LIT, 0.9)));
            }
            if own || num(&skill["grade"]) + num(&skill["tenths"]) > 0.0 {
                grades(&p, middle, ring, skill, if own { 1.0 } else { 0.4 });
            }
            if own && back.len() > 1 && back.contains(id) && !here {
                p.circle_stroke(middle, ring + 3.0, Stroke::new(1.2, m::faded(BAD, 0.8)));
            }
            if near {
                over = Some((middle, ring, text_of(&skill["name"])));
            }
            if r.clicked() {
                pressed = Some(id.to_owned());
            }
        }
        self.places = places;
        if let Some((middle, ring, name)) = over {
            let below = middle.y < on.top() + 60.0;
            let y = if below { middle.y + ring + 2.0 } else { middle.y - ring - 24.0 };
            m::words(&p, pos2(middle.x, y), Align::Center, name, m::SENTENCE, m::BONE, Weight::Title, true);
        }
        if let Some(id) = pressed {
            self.shown = id;
        }
    }

    /// The name of a branch between its last two skills, with a mark for every rank, lit as far as the player is.
    fn branch(&self, kit: &Kit, p: &Painter, at: Pos2, out: f32, id: &str, about: &Value) {
        const MARK: f32 = 9.0;
        let all = list(&about["branches"]);
        let Some(branch) = all.iter().find(|b| b["id"] == id) else { return };
        let (rank, ranks) = (num(&branch["rank"]) as usize, num(&branch["ranks"]) as usize);
        let name = p.layout_no_wrap(kit.say(&format!("skills.{id}")), Weight::Title.font(m::ITEM), m::BONE);
        let wide = name.size().x.max(ranks as f32 * (MARK + 3.0));
        // At the sides outside of the web, above and below in its line.
        let middle = at + vec2(out * (wide * 0.42 + 12.0), 0.0);
        p.galley(middle - vec2(name.size().x / 2.0, 22.0), name, m::BONE);
        let from = middle + vec2(-(ranks as f32 * (MARK + 3.0) - 3.0) / 2.0, 9.0);
        for n in 0..ranks {
            let a = from + vec2(n as f32 * (MARK + 3.0), 0.0);
            m::rule(p, a, MARK, 0.4, false);
            let part = if n < rank { 1.0 } else { num(&branch["tenths"]) as f32 / 10.0 };
            if n <= rank && part > 0.0 {
                m::lit_line(p, a, a + vec2(MARK, 0.0), 2.0, part);
            }
        }
        let open = num(&branch["open"]) as usize;
        for n in 0..open.min(ranks) {
            // A point for every skill that is still to be chosen.
            let x = middle.x + (n as f32 - (open as f32 - 1.0) / 2.0) * 9.0;
            p.circle_filled(pos2(x, middle.y + 18.0), 2.4, m::LIT);
        }
    }

    /// How far this one is put together, if it was learned a moment ago.
    fn coming(&mut self, id: &str, now: f64) -> Option<f32> {
        let n = self.new.iter().position(|(new, _)| new == id)?;
        let share = (now - *self.new[n].1.get_or_insert(now)) / COMES;
        if share >= 1.0 {
            self.new.remove(n);
        }
        (share < 1.0).then_some(share as f32)
    }

    /// The chosen skill: large, in one sentence, with what it gives at each grade and what is missing for it.
    #[allow(clippy::too_many_arguments)]
    fn told(
        &mut self,
        ui: &mut Ui,
        kit: &Kit,
        on: Rect,
        about: &Value,
        skill: &Value,
        key: &str,
        now: f64,
    ) -> Option<Next> {
        let p = ui.painter().clone();
        let (id, why, own) = (text_of(&skill["id"]), text_of(&skill["why"]), yes(&skill["mine"]));
        let all = list(&about["skills"]);
        let named = |id: &str| all.iter().find(|s| s["id"] == id);
        let side = (on.height() * 0.24).min(180.0);
        let middle = pos2(on.center().x, on.top() + side * 0.5);
        let picture = Rect::from_center_size(middle, Vec2::splat(side));
        let like = kit.icon_key(text_of(&skill["like"]));
        match self.coming(id, now) {
            Some(share) => comes(kit, &p, &like, picture, share),
            None if own => m::thing(kit, &p, middle, side, &like, 1.0),
            None => missing(kit, &p, &like, picture, 1.0),
        }
        let mut y = heading(&p, middle.x, picture.bottom() + 6.0, on.width(), text_of(&skill["name"]));
        let branches = [&skill["branch"], &skill["with"]].map(text_of).into_iter().filter(|b| !b.is_empty());
        let branches: Vec<String> = branches.map(|b| kit.say(&format!("skills.{b}"))).collect();
        let at = pos2(middle.x, y);
        y = m::words(&p, at, Align::Center, &branches.join("  ×  "), m::SENTENCE, m::DIM, Weight::Medium, false)
            .bottom();

        // At the foot what can be done now, and above it what it takes.
        let foot = Rect::from_min_max(pos2(on.left(), on.bottom() - 46.0), on.max);
        let mut next = None;
        let wish = |id: &Value, on: bool| json!({"do": "set_skill", "skill": id, "on": on});
        let whole = yes(&skill["whole"]);
        let way = list(&skill["way"]);
        if own || why.is_empty() || whole {
            let back = list(&skill["back"]);
            let n = if own { back.len() } else { way.len() + 1 };
            let words = match (own, n) {
                (true, 1) => kit.say("skills.give"),
                (true, _) => kit.words.with("skills.give_all", &[("n", &n.to_string())]),
                (false, 1) => kit.say("skills.learn"),
                (false, _) => kit.words.with("skills.learn_all", &[("n", &n.to_string())]),
            };
            if m::main_button(ui, kit, foot, &words, true).clicked() {
                let steps = if own { back } else { way }.iter().map(|id| wish(id, !own));
                let last = (!own).then(|| wish(&skill["id"], true));
                next = Some(Next::Wishes(steps.chain(last).collect()));
            }
        } else {
            let rank = num(&skill["rank"]).to_string();
            let other = named(text_of(&skill["not_with"])).map_or("", |s| text_of(&s["name"]));
            let gaps = [
                ("stage", text_of(&skill["stage"])),
                ("n", &*rank),
                ("branch", &branches.join(&kit.say("skills.and"))),
                ("other", other),
            ];
            let words = kit.words.with(&format!("skills.why.{why}"), &gaps);
            let at = pos2(middle.x, foot.top() + 14.0);
            m::words(&p, at, Align::Center, &words, m::SENTENCE, m::DIM, Weight::Medium, false);
        }
        let mut end = foot.top() - 12.0;
        // The way to it, or what goes with it: pictures to press.
        let row: Vec<&str> = if own { vec![] } else { way.iter().map(text_of).collect() };
        if !row.is_empty() {
            let step = (on.width() / row.len() as f32).min(54.0);
            let from = middle.x - step * (row.len() as f32 - 1.0) / 2.0;
            for (n, id) in row.iter().enumerate() {
                let Some(one) = named(id) else { continue };
                let at = pos2(from + n as f32 * step, end - 20.0);
                if n > 0 {
                    m::line(&p, at - vec2(step / 2.0 + 4.0, 0.0), at - vec2(step / 2.0 - 4.0, 0.0), 1.5, m::DIM, false);
                }
                if self.small(ui, kit, at, one, "way") {
                    self.shown = (*id).to_owned();
                }
            }
            end -= 52.0;
        }
        let place = Rect::from_min_max(pos2(on.left(), y + 10.0), pos2(on.right(), end));
        scrolled(ui, place, &format!("skill {id}"), |ui| {
            let from = ui.cursor().min;
            let wide = place.width() - 8.0;
            let p = ui.painter().clone();
            let sentence = text_of(&skill["description"]);
            let mut y =
                m::wrapped(&p, from, wide, sentence, m::SENTENCE, m::BONE, Weight::Regular, false).bottom() + 10.0;
            let rests = num(&skill["rests"]);
            if yes(&skill["key"]) || rests > 0.0 {
                let words = match rests > 0.0 {
                    true => kit.words.with("skills.rests", &[("n", &kit.words.number(rests, 0))]),
                    false => kit.words.with("skills.key", &[("key", key)]),
                };
                y = m::words(&p, pos2(from.x, y), Align::Min, &words, m::SENTENCE, m::DIM, Weight::Medium, false)
                    .bottom()
                    + 8.0;
            }
            y = values(kit, &p, pos2(from.x, y), wide, skill);
            y = makes(ui, kit, pos2(from.x, y), wide, skill);
            if let Some(other) = named(text_of(&skill["not_with"])) {
                let at = pos2(from.x + 20.0, y + 24.0);
                let words = kit.words.with("skills.or", &[("other", text_of(&other["name"]))]);
                m::fitted(&p, at + vec2(30.0, -12.0), wide - 50.0, &words, m::SENTENCE, m::DIM, Weight::Medium);
                if self.small(ui, kit, at, other, "or") {
                    self.shown = text_of(&other["id"]).to_owned();
                }
                y += 48.0;
            }
            ui.allocate_space(vec2(wide, y - from.y));
        });
        next
    }

    /// Another skill, small beside the chosen one. True when it was pressed.
    fn small(&self, ui: &Ui, kit: &Kit, at: Pos2, skill: &Value, what: &str) -> bool {
        let on = Rect::from_center_size(at, Vec2::splat(38.0));
        let r = ui.interact(on, ui.scope_id().with((what, text_of(&skill["id"]))), Sense::click());
        let r = kit.tip(r, text_of(&skill["name"]));
        let like = kit.icon_key(text_of(&skill["like"]));
        let near = if r.hovered() || r.has_focus() { 1.0 } else { 0.8 };
        match yes(&skill["mine"]) {
            true => kit.draw_icon(ui.painter(), &like, on, Color32::WHITE),
            false => missing(kit, ui.painter(), &like, on, near),
        }
        r.clicked()
    }
}

fn mine(all: &[Value]) -> impl Iterator<Item = &str> {
    all.iter().filter(|s| yes(&s["mine"])).map(|s| text_of(&s["id"]))
}

/// How far a skill has grown: an arc for every grade around it, lit as far as it is.
fn grades(p: &Painter, middle: Pos2, radius: f32, skill: &Value, strength: f32) {
    let done = num(&skill["grade"]) as f32 + num(&skill["tenths"]) as f32 / 10.0;
    let each = TAU / GRADES as f32;
    for n in 0..GRADES {
        let from = -TAU / 4.0 + n as f32 * each + 0.14;
        let arc = |part: f32| -> Vec<Pos2> {
            (0..=10).map(|i| middle + Vec2::angled(from + (each - 0.28) * part * i as f32 / 10.0) * radius).collect()
        };
        p.add(Shape::line(arc(1.0), Stroke::new(1.0, m::faded(m::BONE, 0.28 * strength))));
        let part = (done - n as f32).clamp(0.0, 1.0);
        if part > 0.0 {
            p.add(Shape::line(arc(part), Stroke::new(2.2, m::faded(m::LIT, strength))));
        }
    }
}

/// What a skill gives, a line for each: its name, and the number now and at every grade. Under the numbers the light that
/// runs to the next one while the skill is worn.
fn values(kit: &Kit, p: &Painter, at: Pos2, wide: f32, skill: &Value) -> f32 {
    const COLUMN: f32 = 45.0;
    let all = list(&skill["values"]);
    let mut y = at.y;
    if all.is_empty() {
        return y;
    }
    let (own, grade) = (yes(&skill["mine"]), num(&skill["grade"]) as usize);
    let first = at.x + wide - COLUMN * (GRADES as f32 + 1.0);
    for value in all {
        let numbers: Vec<String> =
            list(&value["n"]).iter().map(|n| number(kit, num(n), text_of(&value["unit"]))).collect();
        let label = kit.say(&format!("skills.of.{}", text_of(&value["of"])));
        // One that stays the same needs only one number.
        let same = numbers.iter().all(|n| *n == numbers[0]);
        let room = if same { wide - COLUMN * 1.4 } else { first - at.x - 6.0 };
        m::fitted(p, pos2(at.x, y), room, &label, m::SENTENCE, m::DIM, Weight::Medium);
        for (n, words) in numbers.iter().enumerate() {
            let now = n == grade || same;
            if same && n < GRADES {
                continue;
            }
            let ink = if now { m::BONE } else { m::OFF };
            let right = pos2(first + (n as f32 + 1.0) * COLUMN, y);
            let size = if now { m::SENTENCE + 1.0 } else { m::SENTENCE - 1.0 };
            m::words(p, right, Align::Max, words, size, ink, Weight::Title, false);
        }
        y += 24.0;
    }
    if all.iter().any(|v| list(&v["n"]).windows(2).any(|w| w[0] != w[1])) {
        let from = pos2(first + 14.0, y + 4.0);
        let long = COLUMN * (GRADES as f32 + 1.0) - 14.0;
        m::rule(p, from, long, 0.35, false);
        let done = (grade as f32 + num(&skill["tenths"]) as f32 / 10.0) / GRADES as f32;
        let lit = (0.25 + 0.75 * done) * long;
        m::glows(p, from, from + vec2(lit, 0.0), 2.0, m::faded(m::LIT, if own { 1.0 } else { 0.45 }));
        y += 14.0;
    }
    y + 4.0
}

/// A number with the shortest unit that says what it is.
fn number(kit: &Kit, n: f64, unit: &str) -> String {
    let tenths = |n: f64, end: &str| {
        let whole = n >= 10.0 || (n - n.round()).abs() < 0.05;
        format!("{}{end}", kit.words.number(n, if whole { 0 } else { 1 }))
    };
    match unit {
        "change" if n > 0.0 => format!("+{}%", kit.words.number(n, 0)),
        "change" if n < 0.0 => format!("−{}%", kit.words.number(-n, 0)),
        "change" | "percent" | "percent_of_life" => tenths(n, "%"),
        "mm" if n >= 1_000_000.0 => tenths(n / 1_000_000.0, " km"),
        "mm" => tenths(n / 1000.0, " m"),
        "mm_per_second" | "mm_per_s" => tenths(n / 1000.0, " m/s"),
        "ms" => tenths(n / 1000.0, " s"),
        "seconds" if n >= 120.0 => tenths(n / 60.0, " min"),
        "seconds" => tenths(n, " s"),
        _ => kit.words.number(n, 0),
    }
}

/// What such hands make without a machine: what comes with a later grade is still only its lines.
fn makes(ui: &Ui, kit: &Kit, at: Pos2, wide: f32, skill: &Value) -> f32 {
    const PICTURE: f32 = 37.0;
    let all = list(&skill["makes"]);
    if all.is_empty() {
        return at.y;
    }
    let step = PICTURE + 8.0;
    let row = ((wide + 8.0) / step).floor().max(1.0) as usize;
    let grade = num(&skill["grade"]);
    for (n, one) in all.iter().enumerate() {
        let from = at + vec2((n % row) as f32 * step, (n / row) as f32 * step);
        let on = Rect::from_min_size(from, Vec2::splat(PICTURE));
        let recipe = text_of(&one["recipe"]);
        let r = ui.interact(on, ui.scope_id().with(("makes", recipe)), Sense::hover());
        let name = kit.words.name("recipe", recipe);
        kit.tip(r, &name);
        let key = format!("item.{recipe}");
        match num(&one["grade"]) <= grade {
            true => kit.draw_icon(ui.painter(), &key, on, Color32::WHITE),
            false => missing(kit, ui.painter(), &key, on, 0.7),
        }
    }
    at.y + all.len().div_ceil(row) as f32 * step + 4.0
}

/// Where every skill lies. Each branch takes as much of the way around as its fullest ring needs, the crossings lie on the
/// border to its neighbour, and in every ring they stand in the order of what they come after, so that few ties cross.
fn lay_out(all: &[Value]) -> (BTreeMap<String, Place>, Vec<(String, f32)>) {
    let mut places: BTreeMap<String, Place> = BTreeMap::new();
    let mut middles = vec![];
    let ring = |s: &Value| (num(&s["ring"]) as usize).clamp(1, FAR.len()) - 1;
    let own = |b: &str, r: usize| {
        let b = b.to_owned();
        all.iter().filter(move |s| s["branch"] == b.as_str() && text_of(&s["with"]).is_empty() && ring(s) == r)
    };
    let needs = |b: &str| (0..FAR.len() - 1).map(|r| own(b, r).count()).max().unwrap_or(0) as f32 + 1.0;
    let whole: f32 = AROUND.iter().map(|b| needs(b)).sum();
    let widths: Vec<f32> = AROUND.iter().map(|b| needs(b) / whole * TAU).collect();
    // The first branch stands at the top.
    let mut from = -widths[0] / 2.0;
    let mut borders = vec![];
    for (branch, wide) in AROUND.iter().zip(&widths) {
        middles.push(((*branch).to_owned(), from + wide / 2.0));
        for r in 0..FAR.len() {
            let mut here: Vec<&Value> = own(branch, r).collect();
            let after = |s: &Value| {
                let before = list(&s["before"]).iter().flat_map(list);
                let turns: Vec<f32> = before.filter_map(|o| places.get(text_of(o)).map(|l| l.turn)).collect();
                turns.iter().sum::<f32>() / turns.len().max(1) as f32
            };
            here.sort_by(|a, b| after(a).total_cmp(&after(b)).then(num(&a["number"]).total_cmp(&num(&b["number"]))));
            let turns: Vec<f32> = match r {
                4 => vec![0.17, 0.83],
                _ => (1..=here.len()).map(|n| n as f32 / (here.len() as f32 + 1.0)).collect(),
            };
            for (s, part) in here.into_iter().zip(turns) {
                places.insert(text_of(&s["id"]).to_owned(), Place { turn: from + part * wide, ring: r });
            }
        }
        from += wide;
        borders.push(from);
    }
    for s in all.iter().filter(|s| !text_of(&s["with"]).is_empty()) {
        let of = |b: &Value| AROUND.iter().position(|o| *b == *o);
        let (Some(a), Some(b)) = (of(&s["branch"]), of(&s["with"])) else { continue };
        let first = if (a + 1) % AROUND.len() == b { a } else { b };
        places.insert(text_of(&s["id"]).to_owned(), Place { turn: borders[first], ring: ring(s) });
    }
    (places, middles)
}
