//! The room around a machine, docs/plan/HALLS.md: a plan of it as light sees it. Closed walls are solid lines, windows let
//! light fall in, louvres let the wind through, and what is still missing is a thin line of warm light. Under it how light,
//! airy and quiet it is, in steps.

use super::gains;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use egui::{pos2, vec2, Align, Color32, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use serde_json::Value;

/// From so many percent on a wall counts as a window or as open to the wind here.
const OPEN: f64 = 40.0;
/// How far the light of a window falls in, in metres.
const FALLS: f32 = 2.6;
/// A square of the floor.
const SQUARE: f32 = 0.5;
/// How high one of the rows is, and how many steps it has.
const ROW: f32 = 74.0;
const STEPS: usize = 4;

/// The plan with north up: which metre lies where.
struct Plan {
    middle: Pos2,
    centre: Vec2,
    scale: f32,
}

impl Plan {
    fn new(plan: &Value, on: Rect, most: f32) -> Self {
        let mut all = Rect::NOTHING;
        for of in ["walls", "machines"] {
            for thing in list(&plan[of]) {
                all = all.union(metres(&thing["at"]));
            }
        }
        for line in list(&plan["openings"]) {
            all = all.union(metres(line));
        }
        if !all.is_positive() {
            all = Rect::from_center_size(Pos2::ZERO, Vec2::splat(4.0));
        }
        let scale = (on.width() / all.width()).min(on.height() / all.height()).min(most);
        Self { middle: on.center(), centre: all.center().to_vec2(), scale }
    }

    fn at(&self, x: f32, z: f32) -> Pos2 {
        self.middle + vec2(x - self.centre.x, self.centre.y - z) * self.scale
    }

    fn rect(&self, of: Rect) -> Rect {
        Rect::from_two_pos(self.at(of.left(), of.top()), self.at(of.right(), of.bottom()))
    }
}

fn metres(at: &Value) -> Rect {
    let n = |i: usize| num(&at[i]) as f32;
    Rect::from_two_pos(pos2(n(0), n(1)), pos2(n(2), n(3)))
}

/// Draws the room into `on`, never larger than `most` points a metre. `own`: with a picture of the machine it is for.
pub fn plan(p: &Painter, kit: &Kit, room: &Value, on: Rect, most: f32, own: bool, time: f64) {
    let plan = &room["plan"];
    let to = Plan::new(plan, on, most);
    let thick = (to.scale * 0.2).clamp(1.5, 5.0);
    let rows = |of: &str| {
        let row = |r: &Value| {
            let n = |i: usize| num(&r[i]) as f32 * SQUARE;
            to.rect(Rect::from_min_size(pos2(n(1), n(0)), vec2(n(2), SQUARE)))
        };
        list(&plan[of]).iter().map(row).collect::<Vec<_>>()
    };
    // As a mesh, for between single shapes the rim of each would show.
    let filled = |rows: &[Rect], colour: Color32| {
        let mut mesh = Mesh::default();
        rows.iter().for_each(|r| mesh.add_colored_rect(*r, colour));
        p.add(Shape::mesh(mesh));
    };
    let floor = rows("floor");
    filled(&floor, m::faded(m::BONE, 0.05));
    // What lies under the open sky breathes slowly.
    let breath = 0.16 + 0.05 * (time * 1.6).sin() as f32;
    filled(&rows("bare"), m::faded(m::LIT, breath));

    let whole = floor.iter().fold(Rect::NOTHING, |all, r| all.union(*r));
    let inside = if whole.is_positive() { whole } else { on };
    for wall in list(&plan["walls"]) {
        let at = to.rect(metres(&wall["at"]));
        let level = at.width() > at.height();
        let [light, air, _] = [0, 1, 2].map(|i| num(&wall["gives"][i]));
        let (a, b) = match level {
            true => (at.left_center(), at.right_center()),
            false => (at.center_top(), at.center_bottom()),
        };
        // Which way the room lies from here.
        let middle = inside.center() - at.center();
        let into = if level { vec2(0.0, middle.y.signum()) } else { vec2(middle.x.signum(), 0.0) };
        if light >= OPEN {
            let strength = 0.30 * (light as f32 / 100.0);
            falls(p, [a, b], into * FALLS * to.scale, strength);
            m::glows(p, a, b, thick * 0.7, m::LIT);
        } else if air >= OPEN {
            louvres(p, [a, b], into, thick, to.scale);
        } else {
            m::line(p, a, b, thick, m::faded(m::BONE, 0.82), false);
        }
    }
    for line in list(&plan["openings"]) {
        let ends = metres(line);
        let (a, b) = (to.at(ends.left(), ends.top()), to.at(ends.right(), ends.bottom()));
        dashed(p, a, b, thick * 0.6, m::faded(m::LIT, 0.65 + 0.3 * (time * 2.4).sin() as f32));
    }
    for machine in list(&plan["machines"]) {
        let at = to.rect(metres(&machine["at"]));
        let ours = yes(&machine["own"]);
        let strength = if ours || yes(&machine["likes"]) { 0.75 } else { 0.35 };
        if ours && own {
            let side = at.width().min(at.height()) * 1.05;
            m::thing(kit, p, at.center(), side, &format!("machine.{}", text_of(&room["machine"])), 1.0);
        }
        let colour = if ours { m::LIT } else { m::BONE };
        let round = (to.scale * 0.3).min(6.0);
        p.rect_stroke(at, round, Stroke::new(1.0, m::faded(colour, strength)), egui::StrokeKind::Inside);
        if ours && !own {
            p.rect_filled(at, round, m::faded(m::LIT, 0.35));
        }
    }
}

/// Light that comes in along a line and fades on its way.
fn falls(p: &Painter, [a, b]: [Pos2; 2], into: Vec2, strength: f32) {
    let mut mesh = Mesh::default();
    let spread = (b - a).normalized() * into.length() * 0.22;
    for (at, part) in [(a, 1.0), (b, 1.0), (a + into - spread, 0.0), (b + into + spread, 0.0)] {
        mesh.colored_vertex(at, m::faded(m::LIT, strength * part));
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(2, 1, 3);
    p.add(Shape::mesh(mesh));
}

/// A wall of slats, and the wind that goes through it.
fn louvres(p: &Painter, [a, b]: [Pos2; 2], into: Vec2, thick: f32, scale: f32) {
    let long = a.distance(b);
    let along = (b - a) / long.max(1.0);
    let count = (long / (thick * 2.4)).round().max(3.0) as usize;
    let step = long / count as f32;
    for i in 0..count {
        let middle = a + along * step * (i as f32 + 0.5);
        let slat = along * step * 0.30 + into * thick * 0.55;
        p.line_segment([middle - slat, middle + slat], Stroke::new((thick * 0.42).max(1.0), m::faded(m::BONE, 0.9)));
    }
    if scale < 9.0 {
        return;
    }
    // Three threads of wind that fade at both ends.
    for part in [0.25_f32, 0.5, 0.75] {
        let at = a.lerp(b, part);
        let bend = |t: f32| at + into * scale * (t * 2.6 - 0.8) + along * (t * 5.0).sin() * scale * 0.10;
        for i in 0..14 {
            let t = i as f32 / 14.0;
            let fade = (t * std::f32::consts::PI).sin() * 0.45;
            p.line_segment([bend(t), bend(t + 1.0 / 14.0)], Stroke::new(1.0, m::faded(m::BONE, fade)));
        }
    }
}

fn dashed(p: &Painter, a: Pos2, b: Pos2, wide: f32, colour: Color32) {
    let long = a.distance(b);
    let count = (long / 9.0).round().max(2.0);
    for i in 0..count as usize {
        let at = |part: f32| a.lerp(b, (i as f32 + part) / count);
        m::glows(p, at(0.15), at(0.85), wide.max(1.5), colour);
    }
}

/// The steps of one quality: those it has are light, those it will have as soon as the room is closed have an edge of
/// light, and the next one fills as far as the walls go.
fn steps(p: &Painter, part: &Value, on: Rect) {
    let (step, promise) = (num(&part["step"]) as usize, num(&part["promise"]) as usize);
    let (share, from) = (num(&part["share"]), list(&part["from"]));
    let reach = |n: usize| if n == 0 { 0.0 } else { from.get(n - 1).map_or(100.0, num) };
    let gap = 5.0;
    let wide = (on.width() - gap * (STEPS - 1) as f32) / STEPS as f32;
    for n in 0..STEPS {
        let at = Rect::from_min_size(on.min + vec2(n as f32 * (wide + gap), 0.0), vec2(wide, on.height()));
        let round = at.height() / 2.0;
        if n < step {
            m::glows(p, at.left_center(), at.right_center(), at.height() * 0.8, m::LIT);
            continue;
        }
        p.rect_filled(at, round, m::shade(0.35));
        let next = n == promise;
        if next {
            let far = ((share - reach(n)) / (reach(n + 1) - reach(n)).max(1.0)).clamp(0.0, 1.0) as f32;
            let full = Rect::from_min_size(at.min, vec2(at.width() * far, at.height()));
            p.rect_filled(full, round, m::faded(m::BONE, 0.45));
        }
        let colour = if n < promise { m::faded(m::LIT, 0.95) } else { m::faded(m::BONE, 0.32) };
        p.rect_stroke(at, round, Stroke::new(1.0, colour), egui::StrokeKind::Inside);
    }
}

/// What is still missing, in a few words, or what the guild makes of the room.
fn missing(kit: &Kit, room: &Value) -> Option<String> {
    let open = !list(&room["plan"]["openings"]).is_empty() || list(&room["plan"]["floor"]).is_empty();
    if yes(&room["closed"]) {
        let kin = text_of(&room["kin"]);
        let words = || kit.words.with("hall.kin", &[("guild", &kit.words.name("guild", kin))]);
        return (!kin.is_empty()).then(words);
    }
    Some(match (open, yes(&room["high"])) {
        (_, true) => kit.say("hall.high"),
        (true, _) => kit.say("hall.walls"),
        _ => kit.words.with("hall.roof", &[("n", &kit.words.number(num(&room["roof_pct"]), 0))]),
    })
}

/// The page: the plan, and under it light, air and calm.
pub fn show(ui: &Ui, kit: &Kit, room: &Value, on: Rect) {
    let p = ui.painter();
    let parts = list(&room["parts"]);
    let mut sky = on;
    let mut told = cut_bottom(&mut sky, ROW * parts.len() as f32);
    if let Some(words) = missing(kit, room) {
        let line = cut_top(&mut sky, 30.0);
        let ink = if yes(&room["closed"]) { m::DIM } else { m::LIT };
        m::words(p, line.min, Align::Min, &words, m::SENTENCE, ink, Weight::Medium, false);
    }
    let time = ui.input(|i| i.time);
    plan(p, kit, room, sky.shrink2(vec2(14.0, 18.0)), 40.0, true, time);
    for part in parts {
        row(ui, kit, part, cut_top(&mut told, ROW));
    }
    if !yes(&room["closed"]) {
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    }
}

fn row(ui: &Ui, kit: &Kit, part: &Value, on: Rect) {
    let p = ui.painter();
    let id = text_of(&part["id"]);
    let likes = num(&part["likes"]) as usize;
    let ink = if likes > 0 { m::BONE } else { m::OFF };
    let name = m::words(p, on.min, Align::Min, &kit.say(&format!("hall.{id}")), m::ITEM, ink, Weight::Title, false);
    // How much the machine makes of it.
    for n in 0..3 {
        let at = pos2(name.right() + 14.0 + n as f32 * 10.0, name.center().y + 1.0);
        if n < likes {
            p.circle_filled(at, 3.0, m::LIT);
        } else {
            p.circle_stroke(at, 2.6, Stroke::new(1.0, m::faded(m::BONE, 0.35)));
        }
    }
    let gives = list(&part["gives"]);
    let said = |gains: &[Value]| {
        let one = |g: &Value| format!("{} {}", gains::figure(kit, g), gains::about(kit, g));
        gains.iter().map(one).collect::<Vec<_>>()
    };
    // The first thing it gives stands beside it, all of it and what comes next under the pointer.
    if let Some(first) = said(gives).first() {
        let lit = num(&part["step"]) > 0.0;
        let left = name.right() + 50.0;
        let (at, wide) = (pos2(left, on.top() + 2.0), on.right() - left);
        let size = m::SENTENCE;
        let ink = if lit { m::BONE } else { m::faded(m::LIT, 0.85) };
        let long = p.layout_no_wrap(first.clone(), Weight::Medium.font(size), ink).size().x;
        m::fitted(p, pos2(at.x + (wide - long).max(0.0), at.y), wide, first, size, ink, Weight::Medium);
    }
    steps(p, part, Rect::from_min_size(pos2(on.left(), on.top() + 33.0), vec2(on.width(), 8.0)));
    let mut tip = vec![kit.say(&format!("hall.{id}.from"))];
    if likes == 0 {
        tip.push(kit.say("hall.nothing"));
    }
    tip.extend(said(gives));
    let (promise, from) = (num(&part["promise"]) as usize, list(&part["from"]));
    if let Some(next) = from.get(promise).filter(|_| likes > 0) {
        let gaps = [("n", &*kit.words.number(num(&part["share"]), 0)), ("of", &*kit.words.number(num(next), 0))];
        let then = said(list(&part["then"])).join(", ");
        tip.push(format!("{}: {then}", kit.words.with("hall.next", &gaps)));
    }
    let r = ui.interact(on.with_max_y(on.top() + ROW - 12.0), ui.scope_id().with(("hall", id)), Sense::hover());
    kit.tip(r, &tip.join("\n"));
}

/// The room as a small picture that can be pressed, for the edge of the page.
pub fn button(ui: &Ui, kit: &Kit, room: &Value, on: Rect, chosen: bool) -> bool {
    let r = ui.interact(on, ui.scope_id().with("hall"), Sense::click());
    let near = r.hovered() || r.has_focus();
    plan(ui.painter(), kit, room, on.shrink(if near { 2.0 } else { 5.0 }), 14.0, false, 0.0);
    if chosen {
        let middle = pos2(on.center().x, on.bottom() + 5.0);
        m::lit_line(ui.painter(), middle - vec2(15.0, 0.0), middle + vec2(15.0, 0.0), 2.0, 1.0);
    }
    kit.speak(&r, &kit.say("hall.title"), true);
    let clicked = r.clicked();
    let mut tip = vec![kit.say("hall.title")];
    tip.extend(missing(kit, room));
    kit.tip(r, &tip.join("\n"));
    clicked
}

/// While a wall or a roof is in hand: the room it is for, small, without anything that is said elsewhere.
pub fn beside_the_world(p: &Painter, kit: &Kit, room: &Value, on: Rect, time: f64) {
    let mut left = on;
    let told = cut_bottom(&mut left, 24.0 * list(&room["parts"]).len() as f32 + 6.0);
    if let Some(words) = missing(kit, room) {
        let line = cut_bottom(&mut left, 32.0);
        let ink = if yes(&room["closed"]) { m::BONE } else { m::LIT };
        m::words(p, line.min + vec2(0.0, 4.0), Align::Min, &words, m::SENTENCE, ink, Weight::Medium, true);
    }
    plan(p, kit, room, left.shrink(6.0), 14.0, true, time);
    for (n, part) in list(&room["parts"]).iter().enumerate() {
        let y = told.top() + 24.0 * n as f32;
        let ink = if num(&part["likes"]) > 0.0 { m::BONE } else { m::FAINT };
        let name = kit.say(&format!("hall.{}", text_of(&part["id"])));
        m::words(p, pos2(told.left(), y), Align::Min, &name, m::SENTENCE, ink, Weight::Medium, true);
        let at = Rect::from_min_max(pos2(told.left() + 64.0, y + 8.0), pos2(told.right(), y + 15.0));
        steps(p, part, at);
    }
}
