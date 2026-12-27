//! A thing standing on the ground it takes, its width and depth on measured lines, and the page
//! that says what will lie on it while there is nothing yet.

use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use egui::{pos2, vec2, Align, Color32, Painter, Pos2, Rect, Stroke, Vec2};

/// How the pictures of the models show a metre of depth and a metre of width: all are taken from
/// the same place above, a little to the side.
const DEEP: Vec2 = vec2(0.60, 0.375);
const WIDE: Vec2 = vec2(0.80, -0.283);

/// Draws the picture `key` in a square of `side` around `middle`. With the width and depth of the
/// thing in metres it stands on its ground, measured along the two near edges with the words given.
pub fn stand(kit: &Kit, p: &Painter, middle: Pos2, side: f32, key: &str, plan: Option<([f32; 2], [String; 2])>) {
    let on = Rect::from_center_size(middle, Vec2::splat(side));
    let bounds = kit.look.model_bounds(p.ctx(), key);
    let ([wide, deep], words) = match (bounds, plan) {
        (Some(_), Some(plan)) if plan.0[0] > 0.0 && plan.0[1] > 0.0 => plan,
        _ => {
            // A line drawing, or a thing without ground of its own: it lies smaller, on its shadow.
            let side = if bounds.is_some() { side } else { side * 0.55 };
            m::thing(kit, p, middle, side, key, 1.0);
            return;
        }
    };
    let covers = bounds.expect("seen above");
    let x0 = on.left() + covers.left() * on.width();
    let foot = on.top() + covers.bottom() * on.height();
    let scale = covers.width() * on.width() / (deep * DEEP.x + wide * WIDE.x);
    let (a, b) = (DEEP * scale, WIDE * scale);
    let near = pos2(x0 + deep * a.x, foot);
    let left = near - deep * a;
    let at = |w: f32, d: f32| left + w * b + d * a;
    m::pool(kit, p, at(wide / 2.0, deep / 2.0), vec2(side * 0.62, side * 0.3), 0.75);
    // The ground in squares of whole metres.
    let long = wide.max(deep);
    let step = if long <= 8.0 {
        1.0
    } else if long <= 20.0 {
        2.0
    } else {
        5.0
    };
    let ink = |strength: f32| Stroke::new(1.0, m::faded(m::BONE, strength));
    for (size, other, along_width) in [(wide, deep, true), (deep, wide, false)] {
        let mut v = 0.0;
        loop {
            let v_now = f32::min(v, size);
            let edge = v_now <= 0.0 || v_now >= size;
            let ends =
                if along_width { [at(v_now, 0.0), at(v_now, other)] } else { [at(0.0, v_now), at(other, v_now)] };
            p.line_segment(ends, ink(if edge { 0.45 } else { 0.13 }));
            if v >= size {
                break;
            }
            v += step;
        }
    }
    kit.draw_icon(p, key, on, Color32::WHITE);
    // The two measured lines lie in front of the near edges.
    for (from, to, size, unit, text, align) in
        [(left, near, deep, a, &words[1], Align::Max), (near, at(wide, deep), wide, b, &words[0], Align::Min)]
    {
        let along = (to - from).normalized();
        let mut out = vec2(-along.y, along.x);
        if out.y < 0.0 {
            out = -out;
        }
        let shift = out * 24.0;
        let (from, to) = (from + shift, to + shift);
        p.line_segment([from, to], ink(0.85));
        let mut v = 0.0;
        while v < size - 0.01 {
            let tick = from + v * unit;
            p.line_segment(
                [tick, tick - out * if v == 0.0 { 9.0 } else { 4.0 }],
                ink(if v == 0.0 { 0.85 } else { 0.5 }),
            );
            v += step;
        }
        p.line_segment([to, to - out * 9.0], ink(0.85));
        let mid = from.lerp(to, 0.5) + out * 10.0 + vec2(if align == Align::Max { -4.0 } else { 4.0 }, -4.0);
        m::words(p, mid, align, text, m::ITEM, m::BONE, Weight::Fell, false);
    }
}

/// A page on which nothing stands yet: the thing it is about, what will appear here, and the steps
/// to get it, one tick each on a measured line. Returns the room under the steps.
pub fn nothing_yet(kit: &Kit, p: &Painter, room: Rect, picture: &str, what: &str, steps: &[String]) -> Rect {
    let screen = p.ctx().content_rect();
    let left = room.left();
    let side = (screen.width() * 0.3).min(380.0);
    let middle = pos2(left + side / 2.0 + 16.0, screen.center().y - 6.0);
    stand(kit, p, middle, side, picture, None);
    let x = left + side + 110.0;
    let wide = (screen.right() - margin(screen) - x).min(500.0);
    let top = screen.top() + 170.0;
    let head = m::wrapped(p, pos2(x, top), wide, what, m::NAME, m::BONE, Weight::Fell, false);
    let mut y = head.bottom() + 34.0;
    let mut ticks = vec![];
    for (n, step) in steps.iter().enumerate() {
        ticks.push(y + 11.0);
        let number = (n + 1).to_string();
        m::words(p, pos2(x + 24.0, y), Align::Min, &number, m::ITEM, m::FAINT, Weight::Fell, false);
        let said =
            m::wrapped(p, pos2(x + 52.0, y + 1.0), wide - 52.0, step, m::SENTENCE, m::DIM, Weight::Regular, false);
        y = said.bottom().max(y + 24.0) + 22.0;
    }
    if let (Some(&first), Some(&last)) = (ticks.first(), ticks.last()) {
        let rail = x + 0.5;
        let ink = m::faded(m::BONE, 0.55);
        m::line(p, pos2(rail, first), pos2(rail, last), 1.0, ink, false);
        for y in ticks {
            m::line(p, pos2(rail, y), pos2(rail + 10.0, y), 1.0, ink, false);
        }
        m::chalk(kit, p, pos2(rail, first - 9.0), pos2(rail, first + 9.0), m::STROKE, 1.0);
    }
    Rect::from_min_max(pos2(x, y + 6.0), pos2(x + wide, room.bottom()))
}
