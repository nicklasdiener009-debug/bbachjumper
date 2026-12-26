//! What the player has learned by doing: the branches on the left, and the skills of the open one growing to the right.

use super::trades::said;
use crate::kit::*;
use crate::look::*;
use crate::measured;
use crate::{Door, Next};
use egui::{pos2, vec2, Align2, Pos2, Rect, Ui};
use serde_json::{json, Value};

const GAP: f32 = 10.0;
/// A branch, left of its skills.
const HEAD_WIDE: f32 = 252.0;
/// Between a skill and the one behind it.
const REACH: f32 = 34.0;
/// Cards are no taller than this, however few there are.
const TALLEST: f32 = 158.0;
/// From this height on a card has room to say all that it knows.
const ROOMY: f32 = 110.0;
/// No branch goes further.
const TOP_RANK: f64 = 5.0;

#[derive(Default)]
pub struct Skills {
    about: Value,
    open: usize,
}

impl Skills {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.about = door.ask(&json!({"ask": "skills"}));
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, key: &str) -> Next {
        let w = kit.window(ui, &kit.say("skills.title"), vec2(1140.0, 676.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let mut top = cut_top(&mut room, 32.0);
        let gaps = [("n", &*num(&self.about["have"]).to_string()), ("of", &*num(&self.about["most"]).to_string())];
        let have = cut_right(&mut top, 130.0);
        let words = kit.words.with("skills.have", &gaps);
        kit.write(ui.painter(), have.right_top(), Align2::RIGHT_TOP, &words, BODY, GOLD, Weight::Bold);
        kit.write_in(ui.painter(), top.min, top.width(), &kit.say("skills.about"), BODY, TEXT, Weight::Medium);
        let branches = list(&self.about["branches"]);
        let column = cut_left(&mut room, HEAD_WIDE);
        let tall = (column.height() + GAP) / branches.len().max(1) as f32 - GAP;
        let mut pressed = None;
        for (i, branch) in branches.iter().enumerate() {
            let from = column.min + vec2(0.0, i as f32 * (tall + GAP));
            let on = Rect::from_min_size(from, vec2(column.width(), tall));
            if self.head(ui, kit, on, branch, i == self.open) {
                pressed = Some(i);
            }
        }
        room.min.x += 14.0;
        let inner = kit.hollow(ui.painter(), room);
        if let Some(branch) = branches.get(self.open) {
            if let Some(wish) = tree(ui, kit, inner, list(&branch["skills"]), key) {
                next = Next::Wish(wish);
            }
        }
        self.open = pressed.unwrap_or(self.open);
        next
    }

    /// The name of a branch, the rank with the way to the next, and what teaches it. True when it was pressed.
    fn head(&self, ui: &Ui, kit: &Kit, on: Rect, branch: &Value, here: bool) -> bool {
        let (id, rank, open) = (text_of(&branch["id"]), num(&branch["rank"]), num(&branch["open"]));
        let name = kit.say(&format!("skills.{id}"));
        let kind = if here { Card::Chosen } else { Card::Plain };
        let card = kit.entry(ui, on, ui.scope_id().with(("branch", id)), &name, kind);
        let on = on.shrink2(vec2(14.0, 9.0));
        let p = ui.painter();
        let ink = if here { measured::BONE } else { measured::DIM };
        kit.write_in(p, on.min - vec2(0.0, 2.0), on.width(), &name, measured::ITEM, ink, Weight::Fell);
        let last = rank >= TOP_RANK;
        let words = kit.words.with(if last { "skills.top" } else { "skills.rank" }, &[("n", &rank.to_string())]);
        let words = if open > 0.0 { kit.words.with("skills.open", &[("n", &open.to_string())]) } else { words };
        let ink = if open > 0.0 { GOLD } else { SOFT };
        let right = pos2(on.right(), on.top() + 4.0);
        kit.write(p, right, Align2::RIGHT_TOP, &words, SMALL, ink, Weight::Medium);
        // One line for the trade, a tick for every rank, and chalk as far as it is learned.
        let from = on.min + vec2(0.0, 34.0);
        measured::rule(p, from, on.width(), TOP_RANK as usize, 5.0, 0.55, false);
        let tenths = if last { 0.0 } else { num(&branch["tenths"]) / 10.0 };
        let part = ((rank + tenths) / TOP_RANK).clamp(0.0, 1.0) as f32;
        measured::chalk(kit, p, from, from + vec2(on.width() * part, 0.0), measured::STROKE, 1.0);
        let by = kit.say(&format!("skills.by.{id}"));
        let by = p.layout(by, Weight::Regular.font(SMALL), SOFT, on.width());
        p.galley(on.min + vec2(0.0, 44.0), by, SOFT);
        card.clicked()
    }
}

/// How many skills come before this one.
fn depth(all: &[Value], skill: &Value) -> usize {
    let before = all.iter().find(|s| s["id"] == skill["needs"]);
    before.map_or(0, |s| 1 + depth(all, s))
}

/// The skills of one branch, each to the right of the one it needs. A press learns one or gives it back.
fn tree(ui: &Ui, kit: &Kit, room: Rect, all: &[Value], key: &str) -> Option<Value> {
    let depths: Vec<usize> = all.iter().map(|s| depth(all, s)).collect();
    let columns = depths.iter().max().map_or(1, |d| d + 1);
    let wide = (room.width() - REACH * (columns as f32 - 1.0)) / columns as f32;
    let beside = |d: usize| depths.iter().filter(|o| **o == d).count();
    let most = (0..columns).map(beside).max().unwrap_or(1).max(1) as f32;
    let tall = ((room.height() + GAP) / most - GAP).min(TALLEST);
    let places: Vec<Rect> = (0..all.len())
        .map(|i| {
            let nth = depths[..i].iter().filter(|d| **d == depths[i]).count() as f32;
            // each in the middle of its share of the height
            let y = room.top() + room.height() * (nth + 0.5) / beside(depths[i]) as f32;
            let x = room.left() + depths[i] as f32 * (wide + REACH);
            Rect::from_min_size(pos2(x, y - tall / 2.0), vec2(wide, tall))
        })
        .collect();
    for (skill, on) in all.iter().zip(&places) {
        if let Some(before) = all.iter().position(|s| s["id"] == skill["needs"]) {
            way(ui, places[before].right_center(), on.left_center(), yes(&all[before]["mine"]));
        }
    }
    let mut wish = None;
    for (skill, on) in all.iter().zip(&places) {
        let (id, name, why) = (text_of(&skill["id"]), text_of(&skill["name"]), text_of(&skill["why"]));
        let mine = yes(&skill["mine"]);
        let kind = match (mine, why) {
            (true, _) => Card::Chosen,
            (false, "") => Card::Plain,
            _ => Card::Off,
        };
        let card = kit.entry(ui, *on, ui.scope_id().with(id), name, kind);
        let p = ui.painter().with_clip_rect(on.shrink(3.0));
        let ink = match (mine, why) {
            (true, _) => GOLD,
            (_, "") => HEAD,
            _ => SOFT,
        };
        let mut inner = on.shrink2(vec2(12.0, 9.0));
        kit.write_in(&p, inner.min, inner.width(), name, BODY, ink, Weight::Bold);
        // At the foot what it is: a number, or how it is used.
        let rests = num(&skill["rests"]);
        let short: Vec<String> = list(&skill["changes"]).iter().map(|c| said(kit, c).0).collect();
        let foot = match () {
            () if rests > 0.0 => Some(kit.words.with("skills.rests", &[("n", &kit.words.number(rests, 0))])),
            () if yes(&skill["key"]) => Some(kit.words.with("skills.key", &[("key", key)])),
            // that needs no words where the cards are small: it is the usual
            () if yes(&skill["new"]) => Some(kit.say("skills.always")).filter(|_| on.height() >= ROOMY),
            () => Some(short.join(", ")),
        };
        if let Some(foot) = foot {
            let line = cut_bottom(&mut inner, 19.0);
            inner.max.y += 8.0;
            let ink = if rests > 0.0 || kind == Card::Off { SOFT } else { GOOD };
            kit.write_in(&p, line.min, line.width(), &foot, SMALL, ink, Weight::Medium);
        }
        // As many lines of what it does as there is room for, never over the foot. All of it is in the tip.
        let ink = if kind == Card::Off { SOFT } else { TEXT };
        let words = text_of(&skill["description"]).to_string();
        let mut job = egui::text::LayoutJob::simple(words, Weight::Regular.font(SMALL), ink, inner.width());
        let line = p.layout_no_wrap("A".into(), Weight::Regular.font(SMALL), ink).size().y;
        job.wrap.max_rows = ((inner.height() - 18.0) / line).max(1.0) as usize;
        let about = p.layout_job(job);
        p.galley(inner.min + vec2(0.0, 24.0), about, ink);
        let state = match (mine, why) {
            (true, "") => kit.say("skills.give"),
            (false, "") => kit.say("skills.learn"),
            _ => {
                let gaps = [("stage", text_of(&skill["stage"])), ("needs", text_of(&skill["needs_name"]))];
                kit.words.with(&format!("skills.why.{why}"), &gaps)
            }
        };
        if card.clicked() && why.is_empty() {
            wish = Some(json!({"do": "set_skill", "skill": id, "on": !mine}));
        }
        let makes: Vec<String> = list(&skill["makes"]).iter().map(|r| kit.words.name("recipe", text_of(r))).collect();
        let makes = if makes.is_empty() { String::new() } else { format!("\n{}", makes.join(", ")) };
        kit.tip(card, &format!("{}{makes}\n{state}", text_of(&skill["description"])));
    }
    wish
}

/// The way from a skill to the one behind it, bright once it is open.
fn way(ui: &Ui, from: Pos2, to: Pos2, open: bool) {
    let middle = (from.x + to.x) / 2.0;
    let points = [from, pos2(middle, from.y), pos2(middle, to.y), to - vec2(6.0, 0.0)];
    let ink = measured::faded(measured::BONE, if open { 0.85 } else { 0.25 });
    for two in points.windows(2) {
        measured::line(ui.painter(), two[0], two[1], 1.0, ink, false);
    }
}
