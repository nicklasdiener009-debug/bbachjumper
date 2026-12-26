//! The small drawings of the menus in the measured line (`measured.rs`): signs, soft light, and
//! scales that fill. Fine lines on the bench in shadow, bone for what is there and red chalk for
//! what is done. The models are the only other thing with colour and light.

use crate::look::*;
use crate::measured;
use egui::epaint::PathShape;
use egui::{pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};
use std::f32::consts::TAU;

pub const DEEP: Color32 = rgb(0x110E0B);
/// Under everything, where something scrolls away.
pub const PLATE: Color32 = rgb(0x15110D);
/// Names, brighter than text.
pub const NAME: Color32 = rgb(0xF6EEDC);
/// What the pointer is on.
pub const OPEN: Color32 = rgb(0xFFF8E8);
pub const WAX: Color32 = rgb(0xC4472B);

/// One pixel of the screen, in points.
pub fn hair(p: &Painter) -> f32 {
    1.0 / p.ctx().pixels_per_point()
}

pub fn line(p: &Painter, strength: f32) -> Stroke {
    Stroke::new(hair(p), TEXT.gamma_multiply(strength * 0.7))
}

/// The middle of the pixel that lies here.
fn mid(p: &Painter, v: f32) -> f32 {
    let px = hair(p);
    (v / px).round() * px + px / 2.0
}

/// Light that fades to nothing at the rim of an ellipse.
pub fn glow(p: &Painter, middle: Pos2, radius: Vec2, colour: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(middle, colour);
    for ring in 1..=3 {
        let far = ring as f32 / 3.0;
        let faint = colour.gamma_multiply((1.0 - far) * (1.0 - far * 0.5));
        for i in 0..32 {
            mesh.colored_vertex(middle + Vec2::angled(i as f32 / 32.0 * TAU) * radius * far, faint);
        }
    }
    for i in 0..32u32 {
        let next = (i + 1) % 32;
        mesh.add_triangle(0, 1 + i, 1 + next);
        for ring in 0..2 {
            let (a, b) = (1 + ring * 32, 33 + ring * 32);
            mesh.add_triangle(a + i, a + next, b + i);
            mesh.add_triangle(a + next, b + i, b + next);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// The corners of a toothed wheel.
fn teeth(middle: Pos2, radius: f32, count: usize) -> Vec<Pos2> {
    (0..=count * 4)
        .map(|i| {
            let far = if i % 4 < 2 { radius } else { radius * 0.78 };
            middle + Vec2::angled(TAU * i as f32 / (count * 4) as f32) * far
        })
        .collect()
}

/// The guild's sign: a gear wheel with a hole in the colour of what lies under it.
pub fn gear(p: &Painter, middle: Pos2, radius: f32, colour: Color32, under: Color32) {
    let rim = teeth(middle, radius, 10);
    let mut mesh = Mesh::default();
    mesh.colored_vertex(middle, colour);
    rim.iter().for_each(|q| mesh.colored_vertex(*q, colour));
    (1..rim.len() as u32).for_each(|i| mesh.add_triangle(0, i, i + 1));
    p.add(Shape::mesh(mesh));
    p.add(Shape::line(rim, Stroke::new(hair(p), colour)));
    p.circle_filled(middle, radius * 0.34, under);
}

/// Points of a circle's arc from one point to another, clockwise on the screen.
fn arc(a: (f32, f32), b: (f32, f32), radius: f32) -> Vec<(f32, f32)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = dx.hypot(dy);
    let away = (radius * radius - long * long / 4.0).max(0.0).sqrt();
    let middle = ((a.0 + b.0) / 2.0 - dy / long * away, (a.1 + b.1) / 2.0 + dx / long * away);
    let angle = |q: (f32, f32)| (q.1 - middle.1).atan2(q.0 - middle.0);
    let from = angle(a);
    let turn = (angle(b) - from).rem_euclid(TAU);
    (0..=14)
        .map(|i| from + turn * i as f32 / 14.0)
        .map(|t| (middle.0 + radius * t.cos(), middle.1 + radius * t.sin()))
        .collect()
}

/// A graduated line, as on a measuring rod: a small mark every `step`, every `major`th one long.
pub fn marks(p: &Painter, from: Pos2, wide: f32, step: f32, major: usize) {
    let y = mid(p, from.y);
    p.line_segment([pos2(from.x, y), pos2(from.x + wide, y)], line(p, 0.9));
    for i in 0..=((wide + 0.1) / step) as usize {
        let x = mid(p, from.x + i as f32 * step);
        let long = if i % major == 0 { 6.0 } else { 2.6 };
        p.line_segment([pos2(x, y), pos2(x, y + long)], line(p, 0.6));
    }
}

/// The ground the chosen thing will stand on: a soft shadow, and under it a measured line as wide
/// as the thing really is, with a tick every metre. Returns where its picture stands.
pub fn niche(p: &Painter, room: Rect, metres: f32) -> Rect {
    let (x, foot) = (room.center().x, room.bottom() - 9.0);
    let wide = 206.0f32.min(room.width() - 8.0);
    let size = 142.0f32.min(wide * 0.69).min(foot - room.top() - 6.0);
    glow(p, pos2(x, foot - 16.0), vec2(wide * 0.55, 30.0), Color32::from_black_alpha(150));
    if metres > 0.0 {
        // Small things in half metres, great ones in whole metres only.
        let halves = if metres <= 16.0 { 2 } else { 1 };
        marks(p, pos2(x - wide / 2.0, foot), wide, wide / (metres * halves as f32), halves);
    }
    Rect::from_min_size(pos2(x - size / 2.0, foot - 6.0 - size), Vec2::splat(size))
}

/// What is missing or stands still: a cross of red chalk.
pub fn seal(p: &Painter, middle: Pos2, size: f32) {
    let r = size * 0.32;
    let stroke = Stroke::new((size * 0.16).max(2.0), WAX);
    for way in [vec2(1.0, 1.0), vec2(1.0, -1.0)] {
        p.line_segment([middle - way * r, middle + way * r], stroke);
    }
}

/// That something is there.
pub fn tick(p: &Painter, middle: Pos2, size: f32) {
    let at = |x: f32, y: f32| middle + vec2(x - 7.0, y - 7.0) * size / 14.0;
    let way = vec![at(2.0, 7.5), at(5.2, 10.8), at(12.0, 3.2)];
    p.add(Shape::line(way, Stroke::new((size / 9.0).max(1.2), TEXT)));
}

pub fn lens(p: &Painter, middle: Pos2) {
    let stroke = Stroke::new(1.2, SOFT);
    p.circle_stroke(middle - vec2(2.0, 2.0), 5.0, stroke);
    p.line_segment([middle + vec2(1.7, 1.7), middle + vec2(6.7, 6.7)], stroke);
}

/// How far something has come: a measured line with a tick at every quarter, filled from the left.
/// It lies under `middle`, `radius` to both sides, so that a number can stand above it.
pub fn dial(p: &Painter, middle: Pos2, radius: f32, thick: f32, part: f32, colour: Color32) {
    let y = middle.y + radius * 0.72;
    let from = pos2(middle.x - radius, y);
    measured::rule(p, from, 2.0 * radius, 4, 4.0, 0.55, false);
    let to = from + vec2(2.0 * radius * part.clamp(0.0, 1.0), 0.0);
    measured::line(p, from, to, thick.min(measured::STROKE), colour, false);
}

/// Force over time: filled up to `now`, with a tall tick at `peak`.
pub fn gauge(p: &Painter, middle: Pos2, radius: f32, now: f32, peak: f32) {
    let from = pos2(middle.x - radius, middle.y);
    let at = |v: f32| from + vec2(2.0 * radius * v.clamp(0.0, 1.0), 0.0);
    measured::rule(p, from, 2.0 * radius, 10, 4.0, 0.55, false);
    measured::line(p, from, at(now), measured::STROKE, WAX, false);
    measured::line(p, at(peak), at(peak) - vec2(0.0, 14.0), 2.0, TEXT, false);
}

/// A scale with a mark for something the player sets: filled up to the mark, brighter red where it
/// lies beyond `usual`.
pub fn lever(p: &Painter, rail: Rect, part: f32, usual: f32, near: bool) {
    let y = rail.center().y;
    let x_of = |part: f32| rail.left() + rail.width() * part.clamp(0.0, 1.0);
    let x = x_of(part);
    measured::rule(p, pos2(rail.left(), y), rail.width(), 10, 4.0, 0.55, false);
    for (from, to, colour) in [(0.0, part.min(usual), WAX), (usual, part, BAD)] {
        if to > from {
            measured::line(p, pos2(x_of(from), y), pos2(x_of(to), y), measured::STROKE, colour, false);
        }
    }
    let high = if near { 11.0 } else { 9.0 };
    let on = Rect::from_center_size(pos2(x, y - 1.0), vec2(3.0, 2.0 * high));
    p.rect_filled(on, 0.0, TEXT);
}

/// Faint dots that move with what lies on them.
pub fn dots(p: &Painter, room: Rect, shift: Vec2, step: f32) {
    let mut mesh = Mesh::default();
    let size = Vec2::splat(hair(p).max(0.8));
    let first = |from: f32, shift: f32| from + (shift - from).rem_euclid(step);
    let mut y = first(room.top(), shift.y);
    while y < room.bottom() {
        let mut x = first(room.left(), shift.x);
        while x < room.right() {
            mesh.add_colored_rect(Rect::from_center_size(pos2(x, y), size), TEXT.gamma_multiply(0.14));
            x += step;
        }
        y += step;
    }
    p.add(Shape::mesh(mesh));
}

/// The same way with round corners.
pub fn rounded(way: &[Pos2], radius: f32) -> Vec<Pos2> {
    let mut out = vec![way[0]];
    for w in way.windows(3) {
        let (a, b, c) = (w[0], w[1], w[2]);
        let near = |to: Pos2| {
            let long = b.distance(to);
            b + (to - b) * (radius.min(long / 2.0) / long.max(0.001))
        };
        let (from, to) = (near(a), near(c));
        out.extend((0..=6).map(|i| {
            let t = i as f32 / 6.0;
            from.lerp(b, t).lerp(b.lerp(to, t), t)
        }));
    }
    out.push(way[way.len() - 1]);
    out
}

/// Short light strokes along a way, `shift` further on.
pub fn stitches(p: &Painter, way: &[Pos2], every: f32, long: f32, thick: f32, shift: f32, colour: Color32) {
    let mut mesh = Mesh::default();
    let mut next = shift.rem_euclid(every);
    let mut gone = 0.0;
    for w in way.windows(2) {
        let far = w[0].distance(w[1]);
        let along = (w[1] - w[0]) / far.max(0.001);
        let side = vec2(-along.y, along.x) * thick / 2.0;
        while next < gone + far {
            let a = w[0] + along * (next - gone);
            let b = a + along * long;
            let n = mesh.vertices.len() as u32;
            [a + side, a - side, b + side, b - side].iter().for_each(|q| mesh.colored_vertex(*q, colour));
            mesh.add_triangle(n, n + 1, n + 2);
            mesh.add_triangle(n + 1, n + 2, n + 3);
            next += every;
        }
        gone += far;
    }
    p.add(Shape::mesh(mesh));
}

/// The signs of the menus by their names. False: there is none.
pub fn sign(p: &Painter, name: &str, on: Rect, tint: Color32) -> bool {
    let (middle, size) = (on.center(), on.width());
    let seen = f32::from(tint.a()) / 255.0;
    let at = |x: f32, y: f32| middle + vec2(x, y) * size;
    let brass = TEXT.gamma_multiply(seen);
    let stroke = Stroke::new((size * 0.075).max(1.3), brass);
    let way = |points: &[(f32, f32)], stroke: Stroke| {
        p.add(Shape::line(points.iter().map(|(x, y)| at(*x, *y)).collect(), stroke));
    };
    match name {
        "tick" => tick(p, middle, size * 0.9),
        "cross" => seal(p, middle, size * 0.95),
        "warning" => {
            let red = Stroke::new(stroke.width, BAD.gamma_multiply(seen));
            let around = [at(0.0, -0.42), at(0.46, 0.38), at(-0.46, 0.38)];
            p.add(Shape::closed_line(around.to_vec(), red));
            way(&[(0.0, -0.13), (0.0, 0.12)], red);
            p.circle_filled(at(0.0, 0.25), red.width * 0.65, red.color);
        }
        "clock" => {
            p.circle_stroke(middle, size * 0.42, stroke);
            way(&[(0.0, -0.27), (0.0, 0.0), (0.18, 0.12)], stroke);
        }
        "power" => {
            // A cog on its shaft.
            let teeth = (0..32).map(|i| {
                let far = if (i / 2) % 2 == 0 { 0.46 } else { 0.35 };
                middle + Vec2::angled((i as f32 - 0.5) / 32.0 * TAU) * size * far
            });
            p.add(Shape::closed_line(teeth.collect(), stroke));
            p.circle_stroke(middle, size * 0.13, stroke);
        }
        "lock" => {
            p.rect_stroke(Rect::from_min_max(at(-0.3, -0.04), at(0.3, 0.42)), 0.0, stroke, StrokeKind::Middle);
            let bow = arc((-0.19, -0.2), (0.19, -0.2), 0.19);
            let mut all = vec![(-0.19, -0.04)];
            all.extend(bow);
            all.push((0.19, -0.04));
            way(&all, stroke);
            way(&[(0.0, 0.12), (0.0, 0.26)], stroke);
        }
        "plus" => {
            let amber = Stroke::new(stroke.width, GOLD.gamma_multiply(seen));
            way(&[(-0.34, 0.0), (0.34, 0.0)], amber);
            way(&[(0.0, -0.34), (0.0, 0.34)], amber);
        }
        "minus" => way(&[(-0.34, 0.0), (0.34, 0.0)], stroke),
        "belt" => {
            for x in [-0.27, 0.27] {
                p.circle_stroke(at(x, 0.0), size * 0.17, stroke);
                p.circle_filled(at(x, 0.0), stroke.width * 0.7, brass);
            }
            way(&[(-0.27, -0.17), (0.27, -0.17)], stroke);
            way(&[(-0.27, 0.17), (0.27, 0.17)], stroke);
        }
        "hammer" => {
            way(&[(-0.32, 0.4), (0.1, -0.14)], Stroke::new(stroke.width * 1.3, brass));
            let head = [at(-0.12, -0.32), at(0.02, -0.44), at(0.38, -0.12), at(0.27, 0.02)];
            p.add(Shape::closed_line(head.to_vec(), stroke));
        }
        "bag" => {
            let side = [(-0.13, -0.2), (-0.36, 0.1), (-0.34, 0.38), (0.34, 0.38), (0.36, 0.1), (0.13, -0.2)];
            p.add(Shape::closed_line(side.map(|(x, y)| at(x, y)).to_vec(), stroke));
            way(&[(-0.17, -0.4), (-0.13, -0.2), (0.13, -0.2), (0.17, -0.4)], stroke);
        }
        "player" => {
            p.circle_stroke(at(0.0, -0.22), size * 0.18, stroke);
            way(&[(-0.34, 0.42), (-0.3, 0.2), (-0.16, 0.08), (0.16, 0.08), (0.3, 0.2), (0.34, 0.42)], stroke);
            way(&[(-0.34, 0.42), (0.34, 0.42)], stroke);
        }
        "team" => {
            for x in [-0.2, 0.2] {
                p.circle_stroke(at(x, -0.2), size * 0.14, stroke);
                way(&[(x - 0.24, 0.34), (x - 0.2, 0.12), (x, 0.04), (x + 0.2, 0.12), (x + 0.24, 0.34)], stroke);
            }
        }
        "planner" => {
            // A pair of compasses over the line it draws.
            p.circle_stroke(at(0.0, -0.34), size * 0.08, stroke);
            way(&[(-0.04, -0.27), (-0.28, 0.3)], stroke);
            way(&[(0.04, -0.27), (0.28, 0.3)], stroke);
            way(&[(-0.17, 0.04), (0.17, 0.04)], stroke);
            way(&[(-0.42, 0.42), (0.42, 0.42)], stroke);
        }
        "scroll" => {
            p.rect_stroke(Rect::from_min_max(at(-0.28, -0.42), at(0.28, 0.42)), 0.0, stroke, StrokeKind::Middle);
            p.rect_stroke(Rect::from_min_max(at(-0.14, -0.24), at(0.14, 0.0)), 0.0, stroke, StrokeKind::Middle);
            way(&[(-0.14, 0.14), (0.14, 0.14)], stroke);
            way(&[(-0.14, 0.27), (0.04, 0.27)], stroke);
        }
        "map" => {
            let sheet = [(-0.44, -0.28), (-0.15, -0.38), (0.15, -0.28), (0.44, -0.38)];
            let foot = sheet.map(|(x, y)| (x, y + 0.66));
            let around: Vec<Pos2> = sheet.iter().chain(foot.iter().rev()).map(|(x, y)| at(*x, *y)).collect();
            p.add(Shape::closed_line(around, stroke));
            way(&[sheet[1], foot[1]], stroke);
            way(&[sheet[2], foot[2]], stroke);
        }
        "path" => {
            // Three steps up to a pennant.
            way(&[(-0.44, 0.4), (-0.18, 0.4), (-0.18, 0.2), (0.06, 0.2), (0.06, 0.0), (0.4, 0.0)], stroke);
            way(&[(0.24, 0.0), (0.24, -0.42), (0.44, -0.31), (0.24, -0.2)], stroke);
        }
        "raid" => {
            // Two crossed blades.
            for side in [-1.0, 1.0] {
                way(&[(-0.38 * side, -0.42), (0.26 * side, 0.26)], stroke);
                way(&[(0.1 * side, 0.32), (0.34 * side, 0.1)], stroke);
                way(&[(0.26 * side, 0.26), (0.4 * side, 0.4)], Stroke::new(stroke.width * 1.6, brass));
            }
        }
        "book" => {
            for side in [-1.0, 1.0] {
                let leaf = [(0.0, -0.28), (0.18 * side, -0.38), (0.44 * side, -0.34)];
                way(&[leaf[0], leaf[1], leaf[2], (0.44 * side, 0.3), (0.18 * side, 0.26), (0.0, 0.38)], stroke);
            }
            way(&[(0.0, -0.28), (0.0, 0.38)], stroke);
        }
        "bleed" => {
            let mut drop = vec![at(0.0, -0.44)];
            drop.extend((0..=16).map(|i| {
                let a = (0.12 + 0.76 * i as f32 / 16.0) * TAU;
                at(0.0, 0.13) + vec2(a.sin(), -a.cos()) * size * 0.29
            }));
            let edge = Stroke::new(stroke.width * 0.7, BAD.gamma_multiply(seen));
            p.add(PathShape { points: drop, closed: true, fill: WAX.gamma_multiply(seen), stroke: edge.into() });
        }
        "break" => {
            let red = Stroke::new(stroke.width * 1.5, BAD.gamma_multiply(seen));
            way(&[(-0.4, 0.34), (-0.1, 0.12), (-0.14, -0.02)], red);
            way(&[(0.12, 0.04), (0.08, -0.1), (0.4, -0.34)], red);
        }
        "pain" => {
            let amber = Stroke::new(stroke.width, GOLD.gamma_multiply(seen));
            for i in 0..8 {
                let a = Vec2::angled(i as f32 / 8.0 * TAU) * size;
                p.line_segment([middle + a * 0.2, middle + a * if i % 2 == 0 { 0.44 } else { 0.32 }], amber);
            }
        }
        "search" => {
            p.circle_stroke(at(-0.1, -0.1), size * 0.27, stroke);
            way(&[(0.1, 0.1), (0.38, 0.38)], stroke);
        }
        _ => return false,
    }
    true
}
