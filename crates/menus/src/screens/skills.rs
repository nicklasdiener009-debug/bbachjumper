//! What the player has learned by doing. Each trade is one line with a step for every rank, red
//! chalk as far as it is learned and the next step named beside it; the skills of the open trade
//! stand in a list at the right.

use super::trades::said;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Door, Next};
use egui::{pos2, vec2, Align, Rect, Ui};
use serde_json::{json, Value};

/// No branch goes further.
const TOP_RANK: f64 = 5.0;

#[derive(Default)]
pub struct Skills {
    about: Value,
    open: usize,
    /// The skill that is told about under the list.
    shown: String,
}

impl Skills {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.about = door.ask(&json!({"ask": "skills"}));
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, key: &str) -> Next {
        let w = kit.window(ui, &kit.say("skills.title"), vec2(1140.0, 676.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let screen = ui.ctx().content_rect();
        let edge = margin(screen);
        let mut room = Rect::from_min_max(
            pos2(screen.left() + edge, screen.top() + 100.0),
            pos2(screen.right() - edge, screen.bottom() - 62.0),
        );
        let side = cut_right(&mut room, m::COLUMN);
        room.max.x -= 42.0;
        let p = ui.painter().clone();
        let about =
            m::wrapped(&p, room.min, room.width(), &kit.say("skills.about"), SMALL, m::DIM, Weight::Regular, false);
        let gaps = [("n", &*num(&self.about["have"]).to_string()), ("of", &*num(&self.about["most"]).to_string())];
        let have = kit.words.with("skills.have", &gaps);
        let at = pos2(room.left(), about.bottom() + 8.0);
        let have = m::words(&p, at, Align::Min, &have, m::ITEM, m::BONE, Weight::Fell, false);
        room.min.y = have.bottom() + 16.0;
        let branches = list(&self.about["branches"]);
        let tall = (room.height() / branches.len().max(1) as f32).min(96.0);
        let mut pressed = None;
        for (i, branch) in branches.iter().enumerate() {
            let from = room.min + vec2(0.0, i as f32 * tall);
            let on = Rect::from_min_size(from, vec2(room.width(), tall - 8.0));
            if trade(ui, kit, on, branch, i == self.open) {
                pressed = Some(i);
            }
        }
        if let Some(branch) = branches.get(self.open).cloned() {
            if let Some(wish) = self.of_trade(ui, kit, side, &branch, key) {
                next = Next::Wish(wish);
            }
        }
        self.open = pressed.unwrap_or(self.open);
        next
    }

    /// Every skill of the open trade by its name and how it stands, and under them what the one
    /// that is pointed at does. A press learns it or gives it back.
    fn of_trade(&mut self, ui: &mut Ui, kit: &Kit, room: Rect, branch: &Value, key: &str) -> Option<Value> {
        const ROW: f32 = 32.0;
        let all = list(&branch["skills"]);
        if !all.iter().any(|s| s["id"] == self.shown.as_str()) {
            let first = all.iter().find(|s| learnable(s)).or(all.first());
            self.shown = first.map_or("", |s| text_of(&s["id"])).to_owned();
        }
        let p = ui.painter().clone();
        let name = kit.say(&format!("skills.{}", text_of(&branch["id"])));
        m::words(&p, room.min - vec2(0.0, 4.0), Align::Min, &name, m::NAME, m::BONE, Weight::Fell, false);
        let by = kit.say(&format!("skills.by.{}", text_of(&branch["id"])));
        let at = room.min + vec2(0.0, 30.0);
        let by = m::wrapped(&p, at, room.width(), &by, SMALL, m::FAINT, Weight::Regular, false);
        let mut y = by.bottom() + 14.0;
        let mut wish = None;
        for skill in all {
            let (id, name, why) = (text_of(&skill["id"]), text_of(&skill["name"]), text_of(&skill["why"]));
            let mine = yes(&skill["mine"]);
            let kind = match (mine, why) {
                (true, _) => Card::Chosen,
                (false, "") => Card::Plain,
                _ => Card::Off,
            };
            let on = Rect::from_min_size(pos2(room.left() - 12.0, y), vec2(room.width() + 12.0, ROW - 2.0));
            let row = kit.entry(ui, on, ui.scope_id().with(id), name, kind);
            if row.hovered() || row.has_focus() {
                self.shown = id.to_owned();
            }
            if row.clicked() && why.is_empty() {
                wish = Some(json!({"do": "set_skill", "skill": id, "on": !mine}));
            }
            let ink = match kind {
                Card::Off => m::OFF,
                _ if self.shown == id => m::BONE,
                _ => m::DIM,
            };
            let state = match (mine, why) {
                (true, _) => kit.say("skills.learned"),
                (false, "") => kit.say("skills.free"),
                _ => String::new(),
            };
            let right = pos2(room.right(), y + 7.0);
            let state = m::words(&p, right, Align::Max, &state, SMALL, m::FAINT, Weight::Medium, false);
            let wide = state.left() - room.left() - 8.0;
            let said = m::fitted(&p, pos2(room.left(), y + 3.0), wide, name, m::ITEM, ink, Weight::Fell);
            if self.shown == id {
                let under = said.bottom();
                m::line(&p, pos2(said.left(), under), pos2(said.right(), under), 1.0, m::faded(m::BONE, 0.7), false);
            }
            y += ROW;
        }
        if let Some(skill) = all.iter().find(|s| s["id"] == self.shown.as_str()) {
            let place = Rect::from_min_max(pos2(room.left(), y + 16.0), room.max);
            scrolled(ui, place, "skill", |ui| told(ui, kit, skill, key));
        }
        wish
    }
}

/// Whether it can be learned now.
fn learnable(skill: &Value) -> bool {
    !yes(&skill["mine"]) && text_of(&skill["why"]).is_empty()
}

/// What the next rank of a trade brings, or what is there to choose now. True: it is to choose now.
fn next_step(kit: &Kit, branch: &Value) -> (String, bool) {
    let all = list(&branch["skills"]);
    let names = |fits: &dyn Fn(&Value) -> bool| {
        let found: Vec<&str> = all.iter().filter(|s| fits(s)).map(|s| text_of(&s["name"])).collect();
        found.join(&kit.say("skills.or"))
    };
    let now = names(&learnable);
    if !now.is_empty() {
        return (kit.words.with("skills.next.now", &[("names", &now)]), true);
    }
    let rank = num(&branch["rank"]);
    let later = names(&|s| !yes(&s["mine"]) && s["why"] == "rank");
    if !later.is_empty() && rank < TOP_RANK {
        let n = (rank + 1.0).to_string();
        return (kit.words.with("skills.next.rank", &[("n", &n), ("names", &later)]), false);
    }
    let waits = all.iter().find(|s| !yes(&s["mine"]) && !text_of(&s["why"]).is_empty());
    let words = match waits {
        None => kit.say("skills.next.all"),
        Some(s) => {
            let gaps = [("stage", text_of(&s["stage"])), ("needs", text_of(&s["needs_name"]))];
            kit.words.with(&format!("skills.why.{}", text_of(&s["why"])), &gaps)
        }
    };
    (words, false)
}

/// One trade: its name and rank, one line with a step for every rank, chalk as far as it is
/// learned, and the next step named. True when it was pressed.
fn trade(ui: &Ui, kit: &Kit, on: Rect, branch: &Value, here: bool) -> bool {
    let (id, rank) = (text_of(&branch["id"]), num(&branch["rank"]));
    let name = kit.say(&format!("skills.{id}"));
    let kind = if here { Card::Chosen } else { Card::Plain };
    let place = on.translate(vec2(-14.0, 0.0));
    let entry = kit.entry(ui, place, ui.scope_id().with(("branch", id)), &name, kind);
    let p = ui.painter();
    let ink = if here || entry.hovered() { m::BONE } else { m::DIM };
    m::words(p, on.min, Align::Min, &name, m::NAME, ink, Weight::Fell, false);
    let last = rank >= TOP_RANK;
    let words = kit.words.with(if last { "skills.top" } else { "skills.rank" }, &[("n", &rank.to_string())]);
    m::words(p, on.min + vec2(0.0, 34.0), Align::Min, &words, SMALL, m::FAINT, Weight::Regular, false);
    let from = on.min + vec2(170.0, 24.0);
    let long = on.right() - from.x;
    m::rule(p, from, long, TOP_RANK as usize, 8.0, 0.6, false);
    let tenths = if last { 0.0 } else { num(&branch["tenths"]) / 10.0 };
    let part = ((rank + tenths) / TOP_RANK).clamp(0.0, 1.0) as f32;
    m::chalk(kit, p, from, from + vec2(long * part, 0.0), m::STROKE, 1.0);
    let (next, now) = next_step(kit, branch);
    let at = pos2(from.x, from.y + 12.0);
    let ink = if now { m::BONE } else { m::FAINT };
    let size = if now { m::ITEM - 2.0 } else { SMALL };
    let weight = if now { Weight::Fell } else { Weight::Regular };
    m::fitted(p, at, long, &next, size, ink, weight);
    entry.clicked()
}

/// What a skill does, and whether a press changes anything.
fn told(ui: &mut Ui, kit: &Kit, skill: &Value, key: &str) {
    let why = text_of(&skill["why"]);
    let line = |ui: &mut Ui, words: String, ink| {
        kit.text(ui, words, SMALL, ink, Weight::Regular);
    };
    ui.set_max_width(ui.available_width() - 8.0);
    ui.spacing_mut().item_spacing.y = 5.0;
    kit.text(ui, text_of(&skill["description"]), m::SENTENCE, m::BONE, Weight::Regular);
    // What it is: a number, or how it is used.
    let rests = num(&skill["rests"]);
    let short: Vec<String> = list(&skill["changes"]).iter().map(|c| said(kit, c).0).collect();
    let foot = match () {
        () if rests > 0.0 => kit.words.with("skills.rests", &[("n", &kit.words.number(rests, 0))]),
        () if yes(&skill["key"]) => kit.words.with("skills.key", &[("key", key)]),
        () if yes(&skill["new"]) => kit.say("skills.always"),
        () => short.join(", "),
    };
    line(ui, foot, if rests > 0.0 { m::FAINT } else { GOOD });
    let makes: Vec<String> = list(&skill["makes"]).iter().map(|r| kit.words.name("recipe", text_of(r))).collect();
    if !makes.is_empty() {
        line(ui, makes.join(", "), m::DIM);
    }
    let state = match (yes(&skill["mine"]), why) {
        (true, "") => kit.say("skills.give"),
        (false, "") => kit.say("skills.learn"),
        _ => {
            let gaps = [("stage", text_of(&skill["stage"])), ("needs", text_of(&skill["needs_name"]))];
            kit.words.with(&format!("skills.why.{why}"), &gaps)
        }
    };
    line(ui, state, m::FAINT);
}
