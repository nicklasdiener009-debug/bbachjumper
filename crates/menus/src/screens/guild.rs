//! The ten guilds. At the left their names; in the middle the five ranks of the one that is looked at, three master works
//! to choose from in each, and a line of light through those in use; at the right the chosen one large, with what it
//! gives, what it is made of and what makes it.

use super::gains;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{fine, Door, Next};
use egui::{pos2, vec2, Align, Color32, Painter, Pos2, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

/// How wide the names stand, and the word before each rank.
const NAMES: f32 = 158.0;
const STAGE: f32 = 82.0;
/// Seconds in which the light runs through the ranks, and in which a master work comes together.
const RUNS: f64 = 0.7;
const COMES: f64 = 1.6;

#[derive(Default)]
pub struct Guild {
    about: Value,
    /// The guild looked at, and the master work of it that is told about; without one it is the guild itself.
    shown: String,
    work: String,
    /// What waits for a second click because it costs something.
    asked: String,
    /// Since when this guild is looked at.
    since: Option<f64>,
    /// The master work that was made a moment ago, and when it was first seen here.
    made: Option<(String, Option<f64>)>,
}

fn works(about: &Value) -> impl Iterator<Item = &Value> {
    let ranks = list(&about["guilds"]).iter().flat_map(|g| list(&g["ranks"]));
    ranks.flat_map(|r| list(&r["works"]))
}

/// The picture that stands for a guild.
fn stands_for(guild: &Value) -> String {
    match text_of(&guild["id"]) {
        "carters" => "transport.cart".into(),
        "wardens" => "machine.clockwork_guard".into(),
        "alchemists" => "machine.still".into(),
        "clockmakers" => "machine.clockwork_assembler".into(),
        "masons" => "machine.carving_shop".into(),
        _ => format!("machine.{}", text_of(&guild["machines"][0])),
    }
}

impl Guild {
    pub fn refresh(&mut self, door: &dyn Door) {
        let old = std::mem::replace(&mut self.about, door.ask(&json!({"ask": "guild"})));
        if !old.is_null() {
            let had = |id: &Value| works(&old).any(|w| w["id"] == *id && yes(&w["made"]));
            if let Some(new) = works(&self.about).find(|w| yes(&w["made"]) && !had(&w["id"])) {
                self.made = Some((text_of(&new["id"]).to_owned(), None));
            }
        }
        if !list(&self.about["guilds"]).iter().any(|g| g["id"] == self.shown.as_str()) {
            self.shown = text_of(&self.about["guilds"][0]["id"]).to_owned();
        }
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("guild.title"), vec2(1240.0, 690.0));
        let screen = ui.ctx().content_rect();
        let edge = margin(screen);
        let mut room = Rect::from_min_max(
            pos2(screen.left() + edge, screen.top() + 104.0),
            pos2(screen.right() - edge, screen.bottom() - 62.0),
        );
        let now = ui.input(|i| i.time);
        let names = cut_left(&mut room, NAMES);
        let side = cut_right(&mut room, m::COLUMN);
        room.max.x -= 34.0;
        self.names(ui, kit, names, now);
        let guild = list(&self.about["guilds"]).iter().find(|g| g["id"] == self.shown.as_str()).cloned();
        let Some(guild) = guild else { return if w.closed { Next::Close } else { Next::Stay } };
        self.ranks(ui, kit, room, &guild, now);
        let side = Rect::from_min_max(pos2(side.left(), screen.top() + 44.0), side.max);
        let ranks = list(&guild["ranks"]).iter().enumerate();
        let work = ranks.flat_map(|(n, r)| list(&r["works"]).iter().map(move |w| (n, r, w)));
        let chosen = work.into_iter().find(|(.., w)| w["id"] == self.work.as_str());
        let wish = match chosen {
            Some((n, rank, work)) => self.about_work(ui, kit, side, &guild, n, text_of(&rank["why"]), work, now),
            None => self.about_guild(ui, kit, side, &guild),
        };
        match wish {
            Some(wish) => Next::Wish(wish),
            None if w.closed => Next::Close,
            None => Next::Stay,
        }
    }

    /// All ten by their names. Those that the player is in have a mark for every rank, lit as far as they are.
    fn names(&mut self, ui: &Ui, kit: &Kit, on: Rect, now: f64) {
        let guilds = list(&self.about["guilds"]);
        let step = (on.height() / guilds.len().max(1) as f32).min(50.0);
        let mut pressed = None;
        for (i, guild) in guilds.iter().enumerate() {
            let id = text_of(&guild["id"]);
            let at = on.min + vec2(0.0, i as f32 * step);
            let r = m::word_button(ui, kit, at, &kit.words.name("guild", id), m::NAME, id == self.shown, true);
            if r.clicked() {
                pressed = Some(id.to_owned());
            }
            let ranks = match () {
                () if self.about["mine"] == id => list(&guild["ranks"]).len(),
                () if self.about["side"] == id => num(&self.about["side_rank"]) as usize,
                () => 0,
            };
            for n in 0..ranks {
                // Beside the name, one over the other like the rungs of a ladder.
                let y = r.rect.bottom() - 7.0 - n as f32 * 5.0;
                let from = pos2(on.left() + NAMES - 36.0, y);
                let p = ui.painter();
                if n < num(&guild["rank"]) as usize {
                    m::lit_line(p, from, from + vec2(14.0, 0.0), 2.0, 1.0);
                } else {
                    m::rule(p, from, 14.0, 0.45, false);
                }
            }
        }
        if let Some(id) = pressed {
            (self.shown, self.since) = (id, Some(now));
            self.work.clear();
            self.asked.clear();
        }
    }

    /// The ranks from the first one down, each with its three master works: what is made is there, the others are lines.
    fn ranks(&mut self, ui: &mut Ui, kit: &Kit, on: Rect, guild: &Value, now: f64) {
        let since = *self.since.get_or_insert(now);
        let run = ((now - since) / RUNS).clamp(0.0, 1.0) as f32;
        if run < 1.0 {
            ui.ctx().request_repaint();
        }
        let id = text_of(&guild["id"]);
        let member = self.about["mine"] == id || self.about["side"] == id;
        let ranks = list(&guild["ranks"]);
        let tall = on.height() / ranks.len().max(1) as f32;
        let wide = (on.width() - STAGE) / 3.0;
        let side = (tall - 26.0).min(86.0);
        // Where the picture of each stands.
        let place = |rank: usize, n: usize| {
            let left = on.left() + STAGE + n as f32 * wide;
            Rect::from_min_size(pos2(left, on.top() + rank as f32 * tall + (tall - side)), Vec2::splat(side))
        };
        let p = ui.painter().clone();
        // The way so far: from the middle over the first rank to the one in use in each.
        let mut end = place(0, 1).center_top() - vec2(0.0, tall - side);
        let mut way = vec![end];
        for (n, rank) in ranks.iter().enumerate() {
            let next = |to: usize| way_to(end, place(n, to).center_top() + vec2(0.0, 4.0));
            let used = list(&rank["works"]).iter().position(|w| yes(&w["used"]));
            if member && text_of(&rank["why"]).is_empty() {
                for to in (0..3).filter(|to| Some(*to) != used) {
                    let points = fine::rounded(&next(to), 8.0);
                    p.add(egui::Shape::line(points, egui::Stroke::new(1.0, m::faded(m::BONE, 0.32))));
                }
            }
            let Some(used) = used.filter(|_| member) else { break };
            way.extend(next(used));
            end = place(n, used).center_bottom() + vec2(0.0, 2.0);
            way.push(end);
        }
        light(&p, &fine::rounded(&way, 8.0), run);

        let stages = list(&kit.words.catalogue()["stages"]);
        let mut pressed = None;
        for (n, rank) in ranks.iter().enumerate() {
            let why = text_of(&rank["why"]);
            let ink = if why == "stage" { m::OFF } else { m::FAINT };
            let stage = kit.words.name("stage", stages.get(n).map_or("", text_of));
            let stage = p.layout(stage, Weight::Medium.font(m::LEAST + 1.0), ink, STAGE - 16.0);
            p.galley(pos2(on.left(), place(n, 0).center().y - stage.size().y / 2.0), stage, ink);
            for (to, work) in list(&rank["works"]).iter().enumerate() {
                let (key, name) = (text_of(&work["id"]), text_of(&work["name"]));
                let picture = place(n, to);
                let cell = Rect::from_min_size(picture.min, vec2(wide - 8.0, side));
                let r = ui.interact(cell, ui.scope_id().with(key), Sense::click());
                kit.speak(&r, name, true);
                let here = self.work == key;
                let near = here || r.hovered() || r.has_focus();
                let grown = ui.ctx().animate_bool_with_time(r.id.with("size"), near, 0.1);
                if here {
                    fine::glow(&p, picture.center(), Vec2::splat(side * 0.85), m::faded(m::LIT, 0.2));
                }
                let (made, used) = (yes(&work["made"]), yes(&work["used"]));
                let lines = match () {
                    () if yes(&work["can"]) => 1.0,
                    () if member && why.is_empty() => 0.72,
                    () => 0.42,
                };
                let like = format!("item.{}", text_of(&work["like"]));
                let large = picture.expand(5.0 * grown);
                let come = self.coming(key, now);
                match come {
                    Some(share) => comes(kit, &p, &like, large, share),
                    None if made => {
                        kit.draw_icon(&p, &like, large, Color32::from_white_alpha(if used { 255 } else { 150 }))
                    }
                    None => missing(kit, &p, &like, large, (lines + 0.3 * grown).min(1.0)),
                }
                let ink = match () {
                    () if near || used => m::BONE,
                    () if lines > 0.5 => m::DIM,
                    () => m::OFF,
                };
                let left = picture.right() + 10.0;
                beside(&p, pos2(left, picture.center().y), cell.right() - left, name, ink);
                if r.clicked() {
                    pressed = Some(if here { String::new() } else { key.to_owned() });
                }
            }
        }
        if let Some(work) = pressed {
            self.work = work;
            self.asked.clear();
        }
    }

    /// How far this one is put together, if it was made a moment ago.
    fn coming(&mut self, id: &str, now: f64) -> Option<f32> {
        let (_, at) = self.made.as_mut().filter(|(new, _)| new == id)?;
        let share = (now - *at.get_or_insert(now)) / COMES;
        if share >= 1.0 {
            self.made = None;
        }
        (share < 1.0).then_some(share as f32)
    }

    /// A guild: whom of the team it has, what it gives, its machines and what its members make faster by hand.
    fn about_guild(&mut self, ui: &mut Ui, kit: &Kit, on: Rect, guild: &Value) -> Option<Value> {
        let id = text_of(&guild["id"]);
        let p = ui.painter().clone();
        let side = (on.height() * 0.3).min(190.0);
        let middle = pos2(on.center().x, on.top() + side * 0.5);
        m::thing(kit, &p, middle, side, &stands_for(guild), 1.0);
        let mut y = heading(&p, middle.x, on.top() + side + 8.0, on.width(), &kit.words.name("guild", id));
        let (mine, second) = (self.about["mine"] == id, self.about["side"] == id);
        let mates = num(&guild["mates"]);
        let mut line: Vec<String> = vec![];
        if mine || second {
            line.push(kit.say(if mine { "guild.mine" } else { "guild.second" }));
        }
        if mates > 0.0 {
            line.push(kit.words.with("guild.mates", &[("n", &mates.to_string())]));
        }
        if !line.is_empty() {
            let at = pos2(middle.x, y);
            y = m::words(&p, at, Align::Center, &line.join("  ·  "), m::SENTENCE, m::DIM, Weight::Medium, false)
                .bottom();
        }
        y += 14.0;

        // The first one is free, and so is every change while the team is in its first stage.
        let (free, side_free) = (yes(&self.about["free"]), yes(&self.about["side_free"]));
        let none = text_of(&self.about["mine"]).is_empty();
        let can = yes(&self.about["open"]);
        let pays = yes(&guild["can_pay"]);
        let mut ways: Vec<(&str, &str, bool, bool)> = vec![];
        if !mine && !none && !second && yes(&self.about["side_open"]) {
            ways.push(("side_guild", "guild.as_second", side_free, can && (side_free || pays)));
        }
        if !mine {
            ways.push(("choose_guild", if none { "guild.join" } else { "guild.change" }, free, can && (free || pays)));
        }
        let mut wish = None;
        let mut foot = on.bottom();
        if !ways.is_empty() {
            let row = Rect::from_min_max(pos2(on.left(), foot - 46.0), pos2(on.right(), foot));
            let wide = (row.width() + 16.0) / ways.len() as f32 - 16.0;
            for (n, (wants, words, free, can)) in ways.iter().enumerate() {
                let place =
                    Rect::from_min_size(row.min + vec2(n as f32 * (wide + 16.0), 0.0), vec2(wide, row.height()));
                let words = if self.asked == *wants { "guild.confirm" } else { words };
                if m::main_button(ui, kit, place, &kit.say(words), *can).clicked() {
                    if *free || self.asked == *wants {
                        self.asked.clear();
                        wish = Some(json!({"do": wants, "guild": id}));
                    } else {
                        self.asked = (*wants).to_owned();
                    }
                }
            }
            foot = row.top() - 14.0;
            if ways.iter().any(|(_, _, free, _)| !free) {
                m::costs_in(&p, kit, pos2(on.center().x, foot - 28.0), on.width(), list(&guild["cost"]), 1.0);
                foot -= 66.0;
            }
        }

        let place = Rect::from_min_max(pos2(on.left(), y), pos2(on.right(), foot));
        scrolled(ui, place, &format!("guild {id}"), |ui| {
            let from = ui.cursor().min;
            let wide = place.width() - 10.0;
            let of = Rect::from_min_size(from, vec2(wide, 0.0));
            let machines = list(&guild["machines"]);
            let mut y = gains::show(ui, kit, of, list(&guild["gives"]), machines);
            let faster = format!("+{}%", kit.words.number(num(&guild["hand_speed_pct"]) - 100.0, 0));
            y = gains::by_hand(ui, kit, pos2(from.x, y), wide, &faster, list(&guild["hand"]), "item");
            if yes(&guild["every_machine"]) {
                let at = pos2(from.x, y + 4.0);
                let words = kit.say("guild.every_machine");
                y = m::words(ui.painter(), at, Align::Min, &words, m::SENTENCE, m::DIM, Weight::Medium, false).bottom();
            }
            ui.allocate_space(vec2(wide, y - from.y));
        });
        wish
    }

    /// A master work: large, with what it gives and what it takes, and the way to it.
    #[allow(clippy::too_many_arguments)]
    fn about_work(
        &mut self,
        ui: &mut Ui,
        kit: &Kit,
        on: Rect,
        guild: &Value,
        rank: usize,
        why: &str,
        work: &Value,
        now: f64,
    ) -> Option<Value> {
        let p = ui.painter().clone();
        let side = (on.height() * 0.36).min(220.0);
        let middle = pos2(on.center().x, on.top() + side * 0.5);
        let picture = Rect::from_center_size(middle, Vec2::splat(side));
        let like = format!("item.{}", text_of(&work["like"]));
        let (made, used) = (yes(&work["made"]), yes(&work["used"]));
        match self.coming(text_of(&work["id"]), now) {
            Some(share) => comes(kit, &p, &like, picture, share),
            None if made => m::thing(kit, &p, middle, side, &like, 1.0),
            None => {
                if !kit.look.pieces.paint(&p, &like, picture, 0.0, 1.0) {
                    missing(kit, &p, &like, picture, 1.0);
                }
            }
        }
        let y = heading(&p, middle.x, picture.bottom() + 8.0, on.width(), text_of(&work["name"])) + 12.0;

        let foot = Rect::from_min_max(pos2(on.left(), on.bottom() - 46.0), on.max);
        let id = text_of(&guild["id"]);
        let member = self.about["mine"] == id || self.about["side"] == id;
        let stages = list(&kit.words.catalogue()["stages"]);
        let stage = kit.words.name("stage", stages.get(rank).map_or("", text_of));
        let state = match () {
            () if !member => Some(kit.words.with("guild.why.member", &[("guild", &kit.words.name("guild", id))])),
            () if !why.is_empty() => Some(kit.words.with(&format!("guild.why.{why}"), &[("stage", &stage)])),
            () if used => Some(kit.say("guild.in_use")),
            () => None,
        };
        let mut wish = None;
        match state {
            Some(words) => {
                m::words(
                    &p,
                    pos2(middle.x, foot.top() + 14.0),
                    Align::Center,
                    &words,
                    m::SENTENCE,
                    m::DIM,
                    Weight::Medium,
                    false,
                );
            }
            None => {
                let words = kit.say(if made { "guild.use" } else { "guild.make" });
                if m::main_button(ui, kit, foot, &words, yes(&work["can"])).clicked() {
                    wish = Some(json!({"do": "master_work", "work": work["id"]}));
                }
            }
        }
        let mut end = foot.top() - 14.0;
        if !made {
            m::costs_in(&p, kit, pos2(middle.x, end - 28.0), on.width(), list(&work["cost"]), 1.0);
            end -= 66.0;
        }
        let place = Rect::from_min_max(pos2(on.left(), y), pos2(on.right(), end));
        scrolled(ui, place, text_of(&work["id"]), |ui| {
            let of = Rect::from_min_size(ui.cursor().min, vec2(place.width() - 10.0, 0.0));
            let end = gains::show(ui, kit, of, list(&work["gives"]), list(&guild["machines"]));
            ui.allocate_space(vec2(of.width(), end - of.top()));
        });
        wish
    }
}

/// The name of what is chosen, in the middle under its picture. Returns where it ends.
pub(super) fn heading(p: &Painter, x: f32, y: f32, wide: f32, name: &str) -> f32 {
    let long = p.layout_no_wrap(name.to_owned(), Weight::Title.font(m::PLACE), m::BONE).size().x;
    let size = if long > wide { (m::PLACE * wide / long).floor() } else { m::PLACE };
    m::words(p, pos2(x, y), Align::Center, name, size, m::BONE, Weight::Title, false).bottom()
}

/// A name beside its picture, in as many lines as it needs, in the middle of its height. No word is ever cut in two.
fn beside(p: &Painter, at: Pos2, wide: f32, name: &str, ink: Color32) {
    const SIZE: f32 = m::SENTENCE + 1.0;
    let long = |words: &str| p.layout_no_wrap(words.to_owned(), Weight::Title.font(SIZE), ink).size().x;
    let words: Vec<&str> = name.split(' ').collect();
    let fits = (wide / words.iter().map(|w| long(w)).fold(1.0, f32::max)).min(1.0);
    let mut lines = vec![String::new()];
    for word in words {
        let line = lines.last_mut().expect("begins with one");
        let more = if line.is_empty() { word.to_owned() } else { format!("{line} {word}") };
        if line.is_empty() || long(&more) * fits <= wide {
            *line = more;
        } else {
            lines.push(word.to_owned());
        }
    }
    let galley = p.layout_no_wrap(lines.join("\n"), Weight::Title.font((SIZE * fits).floor()), ink);
    p.galley(at - vec2(0.0, galley.size().y / 2.0), galley, ink);
}

/// Something that isn't there yet: its lines, and a breath of the thing itself.
pub(super) fn missing(kit: &Kit, p: &Painter, key: &str, on: Rect, strength: f32) {
    let lines = kit.look.pieces.outline(p, key, on, strength);
    let rest = if lines { 0.1 } else { 0.3 };
    kit.draw_icon(p, key, on, Color32::from_white_alpha((255.0 * rest * strength) as u8));
}

/// The same while it comes together from its own pieces.
pub(super) fn comes(kit: &Kit, p: &Painter, key: &str, on: Rect, share: f32) {
    p.ctx().request_repaint();
    if !kit.look.pieces.paint(p, key, on, share, 1.0 - share) {
        kit.draw_icon(p, key, on, Color32::from_white_alpha((255.0 * share) as u8));
    }
}

/// The corners of the way from the foot of one picture to the head of another: down, across, down.
fn way_to(from: Pos2, to: Pos2) -> Vec<Pos2> {
    let y = to.y - 13.0;
    if (from.x - to.x).abs() < 1.0 {
        return vec![from, to];
    }
    vec![from, pos2(from.x, y), pos2(to.x, y), to]
}

/// A line of light along a way, as far as it has run.
pub(super) fn light(p: &Painter, way: &[Pos2], run: f32) {
    let long: f32 = way.windows(2).map(|w| w[0].distance(w[1])).sum();
    let mut left = long * run;
    for pair in way.windows(2) {
        let step = pair[0].distance(pair[1]);
        if step < 0.01 {
            continue;
        }
        let part = (left / step).min(1.0);
        if part <= 0.0 {
            return;
        }
        m::glows(p, pair[0], pair[0].lerp(pair[1], part), 2.0, m::LIT);
        left -= step;
    }
}
