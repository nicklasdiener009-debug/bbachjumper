//! The road through the stages as it is drawn: one way from left to right, on which every step stands behind what it
//! needs, and at the end of each stage the gate, where the great delivery builds the house of the great clock further.
//! What the team has is there, what it can get now has a ring of light, everything else is only its lines.
//! What no great delivery takes is smaller, on a broken line; the way to the goal of the team is bright, with points.

use super::guild::{comes, light, missing};
use super::stage::{gate, gates, way, DELIVERY};
use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use egui::{pos2, vec2, Align, Color32, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// From one step to the next, across and down, and how large its picture is.
const STEP: Vec2 = vec2(142.0, 128.0);
const PICTURE: f32 = 80.0;
/// And how large that of a step is that no great delivery takes.
const OPTIONAL: f32 = 58.0;
/// How many steps across a gate takes.
const GATE: f32 = 2.0;
/// The most steps below each other.
const LANES: f32 = 4.0;
/// Seconds in which the light runs along the road.
const RUNS: f64 = 0.9;

/// Where the things stand: across in steps from the left, down in steps from the middle.
#[derive(Default)]
pub struct Road {
    pub places: BTreeMap<String, Vec2>,
    /// From an earlier step, or a gate, to a later one.
    ties: Vec<(String, String)>,
    /// Where each stage begins and ends, its gate included.
    pub stages: Vec<(String, f32, f32)>,
}

/// What was pressed, and how the road lies in its window: how far it is moved, and how long it is.
pub struct Shown {
    pub pressed: Option<String>,
    pub moved: f32,
    pub long: f32,
}

impl Road {
    pub fn new(about: &Value) -> Self {
        let mut road = Self::default();
        let steps = list(&about["steps"]);
        let mut from = 0.0;
        let mut before: Option<String> = None;
        for stage in list(&about["chapters"]) {
            let id = text_of(&stage["id"]);
            let own: Vec<&Value> = steps.iter().filter(|s| s["stage"] == id).collect();
            let columns = columns(&own);
            for (n, (column, lanes)) in columns.iter().zip(lanes(&columns)).enumerate() {
                for (step, lane) in column.iter().zip(lanes) {
                    let name = text_of(&step["id"]).to_owned();
                    let near: Vec<&str> = needs(step).filter(|n| own.iter().any(|o| o["id"] == *n)).collect();
                    match &before {
                        Some(gate) if near.is_empty() => road.ties.push((gate.clone(), name.clone())),
                        _ => road.ties.extend(near.iter().map(|n| ((*n).to_owned(), name.clone()))),
                    }
                    road.places.insert(name, vec2(from + n as f32 + 0.5, lane));
                }
            }
            let end = from + columns.len() as f32 + GATE;
            let gate = gate(id);
            road.places.insert(gate.clone(), vec2(end - GATE / 2.0, 0.0));
            // The steps that open the goods of the delivery lead to it.
            for good in list(&stage["delivery"]) {
                let opens = |s: &&&Value| list(&s["gives"]["recipe"]).contains(&good["item"]);
                if let Some(step) = own.iter().find(opens) {
                    road.ties.push((text_of(&step["id"]).to_owned(), gate.clone()));
                }
            }
            road.stages.push((id.to_owned(), from, end));
            (from, before) = (end, Some(gate));
        }
        road
    }

    /// How long all of it is, in points.
    fn long(&self) -> f32 {
        self.stages.last().map_or(0.0, |(_, _, end)| end * STEP.x)
    }

    /// How far the road is moved when this stands in the middle of a window of this width.
    pub fn moved_to(&self, id: &str, wide: f32) -> f32 {
        self.moved_over(self.places.get(id).map_or(0.0, |at| at.x), wide)
    }

    /// The same for a place, in steps from its beginning.
    pub fn moved_over(&self, at: f32, wide: f32) -> f32 {
        (at * STEP.x - wide / 2.0).clamp(0.0, (self.long() - wide).max(0.0))
    }

    /// The road in its window. `move_to`: how far it is to be moved now, if not by the player.
    pub fn show(&self, ui: &mut Ui, kit: &Kit, on: Rect, of: &mut Look, move_to: Option<f32>) -> Shown {
        let mut shown = Shown { pressed: None, moved: 0.0, long: self.long() };
        inside(ui, on, "road", |ui| {
            ui.style_mut().always_scroll_the_only_direction = true;
            let mut area = egui::ScrollArea::horizontal()
                .id_salt("road")
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
            if let Some(to) = move_to {
                area = area.horizontal_scroll_offset(to);
            }
            let out = area.show(ui, |ui| {
                let whole = ui.allocate_exact_size(vec2(self.long(), on.height()), Sense::hover()).0;
                self.draw(ui, kit, whole, on, of, &mut shown.pressed);
            });
            shown.moved = out.state.clamped_offset().x;
        });
        shown
    }

    fn draw(&self, ui: &mut Ui, kit: &Kit, whole: Rect, seen: Rect, of: &mut Look, pressed: &mut Option<String>) {
        let p = ui.painter().clone();
        let down = (whole.height() / LANES).min(STEP.y);
        let at = |id: &str| self.places.get(id).map(|l| whole.left_center() + vec2(l.x * STEP.x, l.y * down));
        let steps = list(&of.about["steps"]);
        let done: BTreeSet<&str> = steps.iter().filter(|s| s["state"] == "done").map(|s| text_of(&s["id"])).collect();
        let open: BTreeSet<&str> = steps.iter().filter(|s| s["state"] == "open").map(|s| text_of(&s["id"])).collect();
        let stages = list(&of.about["chapters"]);
        let passed = |id: &str| match id.strip_prefix(DELIVERY) {
            Some(stage) => stages.iter().any(|s| s["id"] == stage && s["state"] == "done"),
            None => done.contains(id),
        };
        let optional: BTreeSet<&str> =
            steps.iter().filter(|s| yes(&s["optional"])).map(|s| text_of(&s["id"])).collect();
        // What still lies before the goal of the team, and before the chosen one.
        let (to_goal, to_chosen) = (before(of.about, of.aim), before(of.about, of.chosen));
        let leads =
            |on: &BTreeSet<String>, from: &str, to: &str| on.contains(to) && (passed(from) || on.contains(from));

        let size = |id: &str| if optional.contains(id) { OPTIONAL } else { PICTURE };
        let half = |id: &str| if id.starts_with(DELIVERY) { GATE * STEP.x * 0.42 } else { size(id) / 2.0 + 7.0 };
        let window = seen.expand2(vec2(STEP.x * 1.5, 0.0));
        let mut lit = vec![];
        for (from, to) in &self.ties {
            let (Some(a), Some(b)) = (at(from), at(to)) else { continue };
            let (a, b) = (a + vec2(half(from), 0.0), b - vec2(half(to), 0.0));
            if b.x < window.left() || a.x > window.right() {
                continue;
            }
            let line = curve(a, b);
            if passed(from) && (passed(to) || to.starts_with(DELIVERY) && of.now(to)) {
                lit.push(line);
                continue;
            }
            if leads(&to_goal, from, to) {
                // The way to the goal: bright, and it says where it goes.
                p.add(Shape::line(line.clone(), Stroke::new(8.0, m::faded(m::LIT, 0.13))));
                p.add(Shape::line(line.clone(), Stroke::new(2.0, m::LIT)));
                arrow(&p, line[line.len() / 2], b - a);
                continue;
            }
            let (wide, strength) = match () {
                () if leads(&to_chosen, from, to) => (1.6, 0.85),
                () if passed(from) && open.contains(&**to) => (1.2, 0.5),
                () => (1.0, 0.15),
            };
            let stroke = Stroke::new(wide, m::faded(m::LIT, strength));
            if optional.contains(&**to) {
                p.extend(Shape::dashed_line(&line, stroke, 5.0, 5.0));
            } else {
                p.add(Shape::line(line, stroke));
            }
        }
        let run = ((of.time - of.since) / RUNS).clamp(0.0, 1.0) as f32;
        if run < 1.0 {
            ui.ctx().request_repaint();
        }
        lit.iter().for_each(|way| light(&p, way, run));

        for stage in stages {
            let id = gate(text_of(&stage["id"]));
            let Some(middle) = at(&id).filter(|at| (at.x - window.center().x).abs() < window.width() / 2.0 + STEP.x)
            else {
                continue;
            };
            let on = Rect::from_center_size(middle, vec2(GATE * STEP.x * 0.84, down * LANES * 0.9));
            if self.gate(ui, kit, on, stage, &id, of) {
                *pressed = Some(id);
            }
        }
        let mut over = None;
        for step in steps {
            let id = text_of(&step["id"]);
            let Some(middle) = at(id).filter(|at| window.contains(*at)) else { continue };
            let size = size(id);
            let r = ui.interact(
                Rect::from_center_size(middle, Vec2::splat(size + 10.0)),
                ui.scope_id().with(id),
                Sense::click(),
            );
            let name = kit.words.name("unlock", id);
            let mut told = name.clone();
            if optional.contains(id) {
                told = format!("{told}, {}", kit.say("stage.optional"));
            }
            if to_goal.contains(id) {
                told = format!("{told}, {}", kit.say("stage.leads"));
            }
            kit.speak(&r, &told, true);
            if r.gained_focus() {
                r.scroll_to_me(Some(Align::Center));
            }
            let (here, near) = (of.chosen == id, r.hovered() || r.has_focus());
            let grown = ui.ctx().animate_bool_with_time(r.id.with("size"), near || here, 0.1);
            let on = Rect::from_center_size(middle, Vec2::splat(size + 8.0 * grown));
            fine::glow(&p, middle, Vec2::splat(size * 0.95), Color32::from_black_alpha(200));
            if here {
                fine::glow(&p, middle, Vec2::splat(size * 1.1), m::faded(m::LIT, 0.3));
            }
            let key = kit.icon_key(text_of(&step["like"]));
            let state = text_of(&step["state"]);
            let strength = match () {
                () if state == "open" || to_goal.contains(id) || to_chosen.contains(id) => 1.0,
                () if near || here => 0.9,
                () => 0.5,
            };
            match of.coming(id) {
                Some(share) => comes(kit, &p, &key, on, share),
                None if state == "done" => kit.draw_icon(&p, &key, on, Color32::WHITE),
                None => partly(kit, &p, &key, on, brought(step), strength),
            }
            if state == "open" {
                let ring = size / 2.0 + 7.0 + 4.0 * grown;
                let ready = yes(&step["can_pay"]);
                let wide = if ready { 2.4 } else { 1.3 };
                p.circle_stroke(middle, ring, Stroke::new(wide, m::faded(m::LIT, if ready { 1.0 } else { 0.75 })));
                if ready {
                    fine::glow(&p, middle, Vec2::splat(ring * 1.35), m::faded(m::LIT, 0.16));
                }
            }
            // With a subject chosen, the other branches step back.
            if !of.subject.is_empty() && step["subject"] != of.subject {
                p.circle_filled(middle, size * 0.62, Color32::from_black_alpha(175));
            }
            if of.aim == id {
                pennant(&p, on.right_top() + vec2(-8.0, -6.0));
            }
            if state == "open" && !near {
                named(&p, middle, size, &name, if here { m::BONE } else { m::DIM });
            } else if near || here {
                over = Some((middle, size, name));
            }
            if r.clicked() {
                *pressed = Some(id.to_owned());
            }
        }
        if let Some((middle, size, name)) = over {
            named(&p, middle, size, &name, m::BONE);
        }
    }

    /// The gate at the end of a stage: the house of the great clock as far as it stands, and the goods that build it
    /// further. True when it was pressed.
    fn gate(&self, ui: &Ui, kit: &Kit, on: Rect, stage: &Value, id: &str, of: &Look) -> bool {
        let p = ui.painter().clone();
        let r = ui.interact(on, ui.scope_id().with(id), Sense::click());
        let words = kit.words.with("stage.gate", &[("stage", &kit.words.name("stage", text_of(&stage["id"])))]);
        kit.speak(&r, &words, true);
        if r.gained_focus() {
            r.scroll_to_me(Some(Align::Center));
        }
        let near = r.hovered() || r.has_focus();
        let here = of.chosen == id;
        let state = text_of(&stage["state"]);
        let goods = list(&stage["delivery"]);
        let side = on.width().min(on.height() * 0.62);
        let middle = pos2(on.center().x, on.top() + side * 0.5);
        if here || near {
            let strength = if here { 0.26 } else { 0.14 };
            fine::glow(&p, middle, vec2(side * 0.72, side * 0.8), m::faded(m::LIT, strength));
        }
        let picture = Rect::from_center_size(middle, Vec2::splat(side));
        let order = of.about["chapters"].as_array().and_then(|a| a.iter().position(|s| s == stage)).unwrap_or(0) + 1;
        house(kit, &p, picture, order, delivered(goods), if state == "locked" { 0.5 } else { 1.0 });
        if of.aim == id {
            pennant(&p, picture.right_top() + vec2(-side * 0.22, side * 0.08));
        }
        let name = kit.say("stage.delivery");
        let ink = if state == "locked" && !near && !here { m::OFF } else { m::BONE };
        let y = m::words(
            &p,
            pos2(middle.x, picture.bottom() + 4.0),
            Align::Center,
            &name,
            m::ITEM,
            ink,
            Weight::Title,
            false,
        )
        .bottom();
        // Every good as far as it is there.
        let step = (on.width() / goods.len().max(1) as f32).min(62.0);
        let from = middle.x - step * (goods.len() as f32 - 1.0) / 2.0;
        for (n, good) in goods.iter().enumerate() {
            let at = pos2(from + n as f32 * step, y + 8.0 + step * 0.42);
            let place = Rect::from_center_size(at, Vec2::splat(step * 0.84));
            let share = (num(&good["done"]) / num(&good["need"]).max(1.0)) as f32;
            let key = format!("item.{}", text_of(&good["item"]));
            partly(kit, &p, &key, place, share, if state == "locked" { 0.55 } else { 1.0 });
            let line = pos2(place.left() + 5.0, place.bottom() + 5.0);
            m::rule(&p, line, place.width() - 10.0, 0.35, false);
            if share > 0.0 {
                m::lit_line(&p, line, line + vec2(place.width() - 10.0, 0.0), 2.0, share.min(1.0));
            }
        }
        r.clicked()
    }
}

/// What the road is looked at with.
pub struct Look<'a> {
    pub about: &'a Value,
    pub chosen: &'a str,
    pub aim: &'a str,
    /// The subject whose steps stand out, or empty for all alike.
    pub subject: &'a str,
    pub time: f64,
    /// When the page was opened.
    pub since: f64,
    /// The steps that were reached a moment ago, and when that was first seen here.
    pub new: &'a mut Vec<(String, Option<f64>)>,
}

impl Look<'_> {
    /// Whether the team works at this gate now.
    fn now(&self, gate: &str) -> bool {
        gate.strip_prefix(DELIVERY).is_some_and(|stage| self.about["stage"] == stage)
    }

    /// How far a new step is put together.
    pub fn coming(&mut self, id: &str) -> Option<f32> {
        const COMES: f64 = 1.6;
        let n = self.new.iter().position(|(new, _)| new == id)?;
        let share = (self.time - *self.new[n].1.get_or_insert(self.time)) / COMES;
        if share >= 1.0 {
            self.new.remove(n);
        }
        (share < 1.0).then_some(share as f32)
    }
}

/// How much of the price of a step the team has brought.
pub fn brought(step: &Value) -> f32 {
    let sum = |key: &str| list(&step["cost"]).iter().map(|c| num(&c[key])).sum::<f64>();
    (sum("brought") / sum("need").max(1.0)) as f32
}

/// And how much of a great delivery.
pub fn delivered(goods: &[Value]) -> f32 {
    let share = |d: &Value| (num(&d["done"]) / num(&d["need"]).max(1.0)).min(1.0);
    (goods.iter().map(share).sum::<f64>() / goods.len().max(1) as f64) as f32
}

/// A thing that is there from its foot up to `share`; the rest is only its lines.
pub fn partly(kit: &Kit, p: &Painter, key: &str, on: Rect, share: f32, strength: f32) {
    if share < 1.0 {
        missing(kit, p, key, on, strength);
    }
    if share > 0.0 {
        let from = on.bottom() - on.height() * share.min(1.0);
        let part = Rect::from_min_max(pos2(on.left(), from), on.max);
        kit.draw_icon(&p.with_clip_rect(p.clip_rect().intersect(part)), key, on, Color32::WHITE);
    }
}

/// The house of the great clock with so many deliveries made, the last of them as far as `share`.
pub fn house(kit: &Kit, p: &Painter, on: Rect, order: usize, share: f32, strength: f32) {
    let key = format!("{HOUSE}{order}");
    if share < 1.0 {
        let before = format!("{HOUSE}{}", order - 1);
        kit.draw_icon(p, &before, on, Color32::from_white_alpha((110.0 + 145.0 * strength) as u8));
    }
    partly(kit, p, &key, on, share, strength);
}

/// Everything between the team and a step or a great delivery, this one among it. Nothing when it is reached already.
fn before(about: &Value, to: &str) -> BTreeSet<String> {
    if list(&about["steps"]).iter().any(|s| s["id"] == to && s["state"] == "done") {
        return BTreeSet::new();
    }
    let gates = gates(about, to).map(|c| gate(text_of(&c["id"])));
    way(about, to).into_iter().chain([to]).map(str::to_owned).chain(gates).collect()
}

/// A small point on a line that says which way it goes.
fn arrow(p: &Painter, at: Pos2, to: Vec2) {
    let ahead = to.normalized() * 5.0;
    let side = ahead.rot90();
    p.add(Shape::convex_polygon(vec![at + ahead, at - ahead + side, at - ahead - side], m::LIT, Stroke::NONE));
}

/// The sign of the team's goal.
pub fn pennant(p: &Painter, foot: Pos2) {
    let mast = foot - vec2(0.0, 24.0);
    p.line_segment([foot, mast], Stroke::new(1.6, m::BONE));
    let cloth = vec![mast, mast + vec2(17.0, 5.5), mast + vec2(0.0, 11.0)];
    p.add(Shape::convex_polygon(cloth, m::LIT, Stroke::NONE));
}

fn named(p: &Painter, middle: Pos2, size: f32, name: &str, ink: Color32) {
    let galley = p.layout(name.to_owned(), Weight::Title.font(m::SENTENCE), ink, STEP.x - 8.0);
    let lines = galley.rows.len();
    let mut y = middle.y + size / 2.0 + 13.0;
    for row in 0..lines {
        // Each line in the middle under the picture.
        let words = galley.rows[row].text();
        let on = m::words(p, pos2(middle.x, y), Align::Center, words.trim(), m::SENTENCE, ink, Weight::Title, true);
        y += on.height() - 3.0;
    }
}

/// From one to the next: it leaves and arrives level.
fn curve(a: Pos2, b: Pos2) -> Vec<Pos2> {
    let pull = ((b.x - a.x) * 0.5).max(18.0);
    let [c, d] = [a + vec2(pull, 0.0), b - vec2(pull, 0.0)];
    let at = |n: usize| {
        let (t, u) = (n as f32 / 16.0, 1.0 - n as f32 / 16.0);
        let part = |v: [f32; 4]| u * u * u * v[0] + 3.0 * u * u * t * v[1] + 3.0 * u * t * t * v[2] + t * t * t * v[3];
        pos2(part([a.x, c.x, d.x, b.x]), part([a.y, c.y, d.y, b.y]))
    };
    (0..=16).map(at).collect()
}

fn needs(step: &Value) -> impl Iterator<Item = &str> {
    list(&step["needs"]).iter().map(text_of)
}

/// The steps of one stage in columns, each behind all that it needs of the same stage.
fn columns<'a>(steps: &[&'a Value]) -> Vec<Vec<&'a Value>> {
    let mut placed: BTreeMap<&str, usize> = BTreeMap::new();
    let mut columns: Vec<Vec<&Value>> = vec![];
    // Every step comes after what it needs in the order of the road, so one pass is enough.
    for step in steps {
        let column = needs(step).filter_map(|n| placed.get(n)).map(|c| c + 1).max().unwrap_or(0);
        placed.insert(text_of(&step["id"]), column);
        if columns.len() <= column {
            columns.push(vec![]);
        }
        columns[column].push(step);
    }
    columns
}

/// How far below the middle each step of each column stands: near to what it needs and to what needs it, so that few ties
/// cross. Sorts nothing: the places are in the order of the steps in their column.
fn lanes(columns: &[Vec<&Value>]) -> Vec<Vec<f32>> {
    let spread = |n: usize| (0..n).map(|i| i as f32 - (n as f32 - 1.0) / 2.0).collect::<Vec<_>>();
    let mut lanes: Vec<Vec<f32>> = columns.iter().map(|c| spread(c.len())).collect();
    let tied = |a: &Value, b: &Value| needs(b).any(|n| a["id"] == n);
    for _ in 0..12 {
        for at in 0..columns.len() {
            let wished: Vec<f32> = (columns[at].iter().enumerate())
                .map(|(n, step)| {
                    let mut near = vec![];
                    for (other, column) in columns.iter().enumerate() {
                        for (k, one) in column.iter().enumerate() {
                            if tied(one, step) || tied(step, one) {
                                near.push((lanes[other][k], 1.0 / other.abs_diff(at).max(1) as f32));
                            }
                        }
                    }
                    let whole: f32 = near.iter().map(|n| n.1).sum();
                    if whole > 0.0 {
                        near.iter().map(|n| n.0 * n.1).sum::<f32>() / whole
                    } else {
                        lanes[at][n]
                    }
                })
                .collect();
            let mut order: Vec<usize> = (0..wished.len()).collect();
            order.sort_by(|a, b| wished[*a].total_cmp(&wished[*b]).then(a.cmp(b)));
            // Not nearer than one step to each other, and together where most of them want to be.
            let mut places: Vec<f32> = vec![];
            for &n in &order {
                places.push(places.last().map_or(wished[n], |last| wished[n].max(last + 1.0)));
            }
            let off =
                order.iter().zip(&places).map(|(n, at)| wished[*n] - at).sum::<f32>() / places.len().max(1) as f32;
            let most = (LANES - 1.0) / 2.0;
            let (first, last) = (places[0] + off, places[places.len() - 1] + off);
            let back = off + (-most - first).max(0.0) - (last - most).max(0.0);
            for (n, at_) in order.iter().zip(&places) {
                lanes[at][*n] = at_ + back;
            }
        }
    }
    lanes
}
