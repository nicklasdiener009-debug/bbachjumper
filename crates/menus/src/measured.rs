//! The look of the menus. One rule: what is there is real, what is missing is a thin line of warm light. Big pictures
//! stand directly on the world, on a soft shade without an edge; there are no panels, frames or boxes. What is chosen has
//! light under it. Places are in points, 720 of them high.

use crate::kit::Kit;
use crate::look::{rgb, Weight};
use egui::{pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2};

/// Text.
pub const BONE: Color32 = rgb(0xF6F1E7);
/// Second text: sentences.
pub const DIM: Color32 = rgb(0xCBC6BC);
/// Second text: small words and figures.
pub const FAINT: Color32 = rgb(0xAEA99F);
/// What can't be done now.
pub const OFF: Color32 = rgb(0x8A867E);
/// Warm light: chosen, done so far, the way to go, and the edge of what isn't there yet. Only lines.
pub const LIT: Color32 = rgb(0xFFE2AE);

/// Sizes of letters: the thing, the place, names, sentences and the smallest.
pub const THING: f32 = 58.0;
pub const PLACE: f32 = 34.0;
pub const NAME: f32 = 25.0;
pub const ITEM: f32 = 20.0;
pub const SENTENCE: f32 = 17.0;
pub const LEAST: f32 = 14.0;

/// The outer margin, and the width of the column at the right.
pub const MARGIN: f32 = 60.0;
pub const COLUMN: f32 = 308.0;
/// How thick a line of light is.
pub const STROKE: f32 = 2.5;
/// Seconds in which light is drawn from its start.
pub const DRAWN: f64 = 0.16;

/// The soft shade, `alpha` from 0 to 0.9.
pub fn shade(alpha: f32) -> Color32 {
    let a = alpha.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(17, 14, 11, (a * 255.0).round() as u8)
}

/// `colour` at this strength.
pub fn faded(colour: Color32, strength: f32) -> Color32 {
    colour.gamma_multiply(strength.clamp(0.0, 1.0))
}

fn pixel(p: &Painter) -> f32 {
    1.0 / p.ctx().pixels_per_point()
}

/// On whole pixels, or a line would blur.
fn snap(p: &Painter, v: f32) -> f32 {
    let px = pixel(p);
    (v / px).round() * px
}

/// A straight line, level or upright, `wide` points across, from `a` to `b`. On the world it
/// has a thin dark edge, so that it holds on any ground.
pub fn line(p: &Painter, a: Pos2, b: Pos2, wide: f32, colour: Color32, world: bool) {
    let px = pixel(p);
    let wide = (wide / px).round().max(1.0) * px;
    let level = (a.y - b.y).abs() < (a.x - b.x).abs();
    let on = if level {
        let y = snap(p, a.y - wide / 2.0);
        Rect::from_min_max(pos2(snap(p, a.x.min(b.x)), y), pos2(snap(p, a.x.max(b.x)), y + wide))
    } else {
        let x = snap(p, a.x - wide / 2.0);
        Rect::from_min_max(pos2(x, snap(p, a.y.min(b.y))), pos2(x + wide, snap(p, a.y.max(b.y))))
    };
    if world {
        let edge = Color32::from_rgba_unmultiplied(12, 10, 8, (f32::from(colour.a()) * 0.4) as u8);
        p.rect_filled(on.expand(px), 0.0, edge);
    }
    p.rect_filled(on, 0.0, colour);
}

/// A thin level line, on which something is measured by light.
pub fn rule(p: &Painter, from: Pos2, long: f32, strength: f32, world: bool) {
    line(p, from, from + vec2(long, 0.0), 1.0, faded(BONE, strength), world);
}

/// A line of light from `a` towards `b`, `wide` points across, with a faint shine around it. `drawn` is how much of it is
/// there, 0 to 1.
pub fn lit_line(p: &Painter, a: Pos2, b: Pos2, wide: f32, drawn: f32) {
    glows(p, a, a.lerp(b, drawn.clamp(0.0, 1.0)), wide, LIT);
}

/// The same in a colour of its own.
pub fn glows(p: &Painter, a: Pos2, b: Pos2, wide: f32, colour: Color32) {
    let along = b - a;
    let long = along.length();
    if long < 0.5 {
        return;
    }
    let across = vec2(-along.y, along.x) / long;
    let mut mesh = Mesh::default();
    // The shine, gone at its rim, and the line itself in the middle.
    let reach = wide * 2.6;
    for (n, (off, strength)) in
        [(-reach, 0.0), (-wide / 2.0, 0.22), (wide / 2.0, 0.22), (reach, 0.0)].into_iter().enumerate()
    {
        mesh.colored_vertex(a + across * off, colour.gamma_multiply(strength));
        mesh.colored_vertex(b + across * off, colour.gamma_multiply(strength));
        if n > 0 {
            let i = n as u32 * 2;
            mesh.add_triangle(i - 2, i - 1, i);
            mesh.add_triangle(i, i - 1, i + 1);
        }
    }
    p.add(Shape::mesh(mesh));
    if (a.y - b.y).abs() < 0.01 || (a.x - b.x).abs() < 0.01 {
        line(p, a, b, wide, colour, false);
    } else {
        p.line_segment([a, b], Stroke::new(wide, colour));
    }
}

/// A slim bar with round ends: a thin line around what is missing, `colours` from its left to its right end as far as it
/// is full. What was lost a moment ago, up to `was`, is still white.
pub fn bar(p: &Painter, on: Rect, part: f32, was: f32, colours: [Color32; 2]) {
    let round = on.height() / 2.0;
    p.rect_filled(on, round, shade(0.42));
    p.rect_stroke(on, round, Stroke::new(1.0, faded(BONE, 0.42)), egui::StrokeKind::Outside);
    let up_to =
        |part: f32| Rect::from_min_max(on.min, pos2(on.left() + on.width() * part.clamp(0.0, 1.0), on.bottom()));
    if was > part {
        p.with_clip_rect(up_to(was).intersect(p.clip_rect())).rect_filled(on, round, faded(BONE, 0.9));
    }
    let full = up_to(part);
    if full.width() < 0.5 {
        return;
    }
    let cut = |from: f32, to: f32| {
        let piece = Rect::from_min_max(pos2(from, on.top()), pos2(to.min(full.right()), on.bottom()));
        p.with_clip_rect(piece.intersect(p.clip_rect()))
    };
    // The round ends in one colour each, and what lies between them from one to the other.
    let (a, b) = (on.left() + round, on.right() - round);
    cut(on.left(), a).rect_filled(on, round, colours[0]);
    cut(b, on.right()).rect_filled(on, round, colours[1]);
    let mut mesh = Mesh::default();
    for (x, colour) in [(a, colours[0]), (b, colours[1])] {
        mesh.colored_vertex(pos2(x, on.top()), colour);
        mesh.colored_vertex(pos2(x, on.bottom()), colour);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(2, 1, 3);
    cut(a, b).add(Shape::mesh(mesh));
}

/// A four-cornered shade with its own strength at each corner: left top, right top, right
/// bottom, left bottom.
pub fn fade(p: &Painter, on: Rect, corners: [f32; 4]) {
    let mut mesh = Mesh::default();
    let at = [on.left_top(), on.right_top(), on.right_bottom(), on.left_bottom()];
    for (at, strength) in at.into_iter().zip(corners) {
        mesh.colored_vertex(at, shade(strength));
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));
}

/// A shade that changes from left to right: places and strengths, in order.
pub fn fade_across(p: &Painter, on: Rect, stops: &[(f32, f32)]) {
    for pair in stops.windows(2) {
        let [(x0, a), (x1, b)] = [pair[0], pair[1]];
        fade(p, Rect::from_min_max(pos2(x0, on.top()), pos2(x1, on.bottom())), [a, b, b, a]);
    }
}

/// The same from top to bottom.
pub fn fade_down(p: &Painter, on: Rect, stops: &[(f32, f32)]) {
    for pair in stops.windows(2) {
        let [(y0, a), (y1, b)] = [pair[0], pair[1]];
        fade(p, Rect::from_min_max(pos2(on.left(), y0), pos2(on.right(), y1)), [a, a, b, b]);
    }
}

/// A round soft shade under words that stand on the world.
pub fn pool(kit: &Kit, p: &Painter, middle: Pos2, reach: Vec2, strength: f32) {
    let on = Rect::from_center_size(middle, reach * 2.0);
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    p.image(kit.look.soft.id(), on, uv, shade(strength));
}

/// How far the letters are moved in a line whose top is given.
fn down(size: f32) -> f32 {
    -0.08 * size
}

/// Words with their line's top at `at`; `side` says which side `at.x` is. On the world they
/// have a soft dark ground of their own letters. Returns where they stand.
pub fn words(
    p: &Painter,
    at: Pos2,
    side: egui::Align,
    text: &str,
    size: f32,
    colour: Color32,
    weight: Weight,
    world: bool,
) -> Rect {
    let galley = p.layout_no_wrap(text.to_owned(), weight.font(size), colour);
    lay(p, at, side, galley, size, world)
}

/// Words that wrap at `wide`.
pub fn wrapped(
    p: &Painter,
    at: Pos2,
    wide: f32,
    text: &str,
    size: f32,
    colour: Color32,
    weight: Weight,
    world: bool,
) -> Rect {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), weight.font(size), colour, wide);
    // Sentences stand open: a line and a third from one to the next.
    job.sections[0].format.line_height = Some((size * 1.35).round());
    lay(p, at, egui::Align::Min, p.layout_job(job), size, world)
}

/// Words on one line that are made smaller until they fit `wide`.
pub fn fitted(p: &Painter, at: Pos2, wide: f32, text: &str, size: f32, colour: Color32, weight: Weight) -> Rect {
    let long = p.layout_no_wrap(text.to_owned(), weight.font(size), colour).size().x;
    let fit = if long > wide { (size * wide / long).floor().max(LEAST) } else { size };
    words(p, at + vec2(0.0, (size - fit) * 0.6), egui::Align::Min, text, fit, colour, weight, false)
}

fn lay(p: &Painter, at: Pos2, side: egui::Align, galley: std::sync::Arc<egui::Galley>, size: f32, world: bool) -> Rect {
    let x = match side {
        egui::Align::Min => at.x,
        egui::Align::Center => at.x - galley.size().x / 2.0,
        egui::Align::Max => at.x - galley.size().x,
    };
    let at = pos2(x, at.y + down(size));
    if world {
        let dark = Color32::from_rgba_unmultiplied(10, 9, 8, 90);
        for by in [vec2(-1.0, 0.0), vec2(1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 1.5), vec2(0.0, 2.5)] {
            p.galley_with_override_text_color(at + by, galley.clone(), dark);
        }
    }
    let on = Rect::from_min_size(at, galley.size());
    p.galley(at, galley, BONE);
    on
}

/// A key to press, on a quiet light ground. `at` is its left middle. Returns its width.
pub fn key(p: &Painter, at: Pos2, name: &str, colour: Color32, world: bool) -> f32 {
    let galley = p.layout_no_wrap(name.to_owned(), Weight::Bold.font(LEAST + 1.0), colour);
    let wide = (galley.size().x + 12.0).max(22.0);
    let on = Rect::from_min_size(pos2(snap(p, at.x), snap(p, at.y - 11.0)), vec2(wide, 22.0));
    if world {
        p.rect_filled(on, 4.0, shade(0.35));
    }
    p.rect_filled(on, 4.0, faded(BONE, 0.16));
    p.galley(on.center() - galley.size() / 2.0, galley, colour);
    wide
}

/// What does the work on a screen: large words with light rising under them. When it can't be done there is only the thin
/// line, and its words say what is short.
pub fn main_button(ui: &Ui, kit: &Kit, place: Rect, text: &str, on: bool) -> Response {
    let sense = if on { Sense::click() } else { Sense::hover() };
    let r = ui.interact(place, ui.scope_id().with(("main", text)), sense);
    let p = ui.painter();
    let near = on && (r.hovered() || r.has_focus());
    let down = on && r.is_pointer_button_down_on();
    rising(p, place, on, near, down);
    let size = if text.chars().count() > 18 { ITEM } else { 28.0 };
    let ink = if on { BONE } else { DIM };
    let galley = p.layout_no_wrap(text.to_owned(), Weight::Title.font(size), ink);
    let galley = if galley.size().x > place.width() - 16.0 {
        let fit = (size * (place.width() - 16.0) / galley.size().x).floor();
        p.layout_no_wrap(text.to_owned(), Weight::Title.font(fit), ink)
    } else {
        galley
    };
    p.galley(place.center() - galley.size() / 2.0, galley, ink);
    kit.speak(&r, text, on);
    r
}

/// The light under a button that does the work.
pub fn rising(p: &Painter, place: Rect, on: bool, near: bool, down: bool) {
    let (from, to) = (place.left_bottom(), place.right_bottom());
    if !on {
        line(p, from, to, 1.0, faded(BONE, 0.3), false);
        return;
    }
    let strength = if down {
        0.5
    } else if near {
        0.36
    } else {
        0.2
    };
    let mut mesh = Mesh::default();
    for (at, part) in [
        (place.left_top(), 0.0),
        (place.right_top(), 0.0),
        (place.right_bottom(), strength),
        (place.left_bottom(), strength),
    ] {
        mesh.colored_vertex(at, faded(LIT, part));
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));
    lit_line(p, from, to, STROKE, 1.0);
}

/// Words that can be pressed, without any box. The chosen one has light under it; the one the
/// pointer or the controller is on has a fine line. `at` is the left of the top of its line.
pub fn word_button(ui: &Ui, kit: &Kit, at: Pos2, text: &str, size: f32, chosen: bool, on: bool) -> Response {
    let weight = if size >= ITEM { Weight::Title } else { Weight::Medium };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), weight.font(size), Color32::PLACEHOLDER);
    let place = Rect::from_min_size(at + vec2(0.0, down(size)), galley.size());
    let sense = if on { Sense::click() } else { Sense::hover() };
    let r = ui.interact(place.expand2(vec2(4.0, 4.0)), ui.scope_id().with(("word", text)), sense);
    let near = on && (r.hovered() || r.has_focus());
    let colour = match (on, chosen || near) {
        (false, _) => OFF,
        (true, true) => BONE,
        (true, false) => DIM,
    };
    let p = ui.painter();
    // A soft edge, since behind it may be the bright sky.
    for (by, dark) in [(vec2(0.0, 1.0), 0.6), (vec2(1.0, 1.5), 0.3), (vec2(-1.0, 1.5), 0.3)] {
        p.galley_with_override_text_color(place.min + by, galley.clone(), shade(dark));
    }
    p.galley_with_override_text_color(place.min, galley, colour);
    let under = place.bottom() + 1.0;
    if chosen {
        lit_line(p, pos2(place.left(), under), pos2(place.right(), under), STROKE, 1.0);
    } else if near {
        line(p, pos2(place.left(), under), pos2(place.right(), under), 1.0, faded(BONE, 0.7), false);
    }
    kit.speak(&r, text, on);
    r
}

/// The key that leads out, with its word, at the foot on the left. Says whether it was pressed.
pub fn leave(ui: &Ui, kit: &Kit, at: Pos2, text: &str) -> Response {
    let wide = key(ui.painter(), at + vec2(0.0, 11.0), if kit.pad { "B" } else { "Esc" }, BONE, false);
    let r = word_button(ui, kit, at + vec2(wide + 10.0, 1.0), text, SENTENCE, false, true);
    let both = Rect::from_min_size(at, vec2(wide, 22.0));
    // The words take the focus of the keyboard; the key beside them is for the pointer only.
    let k = ui.interact(both, ui.scope_id().with("leave key"), Sense::CLICK);
    r | k
}

/// The world under a page, darkened: more at the left, where one begins to read.
pub fn dusk(p: &Painter, screen: Rect) {
    fade(p, screen, [0.93, 0.8, 0.84, 0.95]);
}

/// The thing itself, large, with its shadow.
pub fn thing(kit: &Kit, p: &Painter, middle: Pos2, side: f32, key: &str, strength: f32) {
    pool(kit, p, middle + vec2(side * 0.06, side * 0.27), vec2(side * 0.55, side * 0.2), 0.85 * strength);
    let on = Rect::from_center_size(middle, Vec2::splat(side));
    kit.draw_icon(p, key, on, Color32::from_white_alpha((255.0 * strength) as u8));
}

/// What something takes, around `middle`: each good as its picture with how much is needed, and small under that how much
/// is there. Red is what is short. `times` is how often it is to be made.
pub fn costs(p: &Painter, kit: &Kit, middle: Pos2, goods: &[serde_json::Value], times: f64) -> Vec<Rect> {
    costs_in(p, kit, middle, f32::INFINITY, goods, times)
}

/// The same, closer together where they would be wider than `most`. Returns where each of them stands.
pub fn costs_in(p: &Painter, kit: &Kit, middle: Pos2, most: f32, goods: &[serde_json::Value], times: f64) -> Vec<Rect> {
    use crate::kit::{num, text_of};
    const PICTURE: f32 = 50.0;
    let numbers = |g: &serde_json::Value| {
        let (need, have) = (num(&g["need"]) * times, num(&g["have"]));
        let text =
            |n: f64, size: f32, colour| p.layout_no_wrap(kit.words.number(n, 0), Weight::Title.font(size), colour);
        let short = have < need;
        let need = text(need, 27.0, if short { crate::look::BAD } else { BONE });
        (need, text(have, LEAST + 1.0, if short { crate::look::BAD } else { DIM }))
    };
    let all: Vec<_> = goods.iter().map(|g| (text_of(&g["item"]), numbers(g))).collect();
    let wide = |of: &(std::sync::Arc<egui::Galley>, std::sync::Arc<egui::Galley>)| of.0.size().x.max(of.1.size().x);
    let own: f32 = all.iter().map(|(_, n)| PICTURE + 8.0 + wide(n)).sum();
    let gaps = (all.len().max(2) - 1) as f32;
    let gap = if all.len() > 5 { 24.0 } else { 40.0 };
    let gap = ((most - own) / gaps).clamp(8.0, gap);
    let long = own + gap * (all.len().max(1) - 1) as f32;
    let mut x = middle.x - long / 2.0;
    let mut places = vec![];
    for (item, (need, have)) in all {
        let on = Rect::from_min_size(pos2(x, middle.y - PICTURE / 2.0), Vec2::splat(PICTURE));
        kit.draw_icon(p, &format!("item.{item}"), on, Color32::WHITE);
        let left = on.right() + 8.0;
        let step = wide(&(need.clone(), have.clone()));
        for (galley, y) in [(need, -25.0), (have, 4.0)] {
            lay(p, pos2(left, middle.y + y), egui::Align::Min, galley, 0.0, true);
        }
        places.push(Rect::from_min_max(on.min, pos2(left + step, on.bottom())));
        x = left + step + gap;
    }
    places
}

/// A picture that is a little brighter than it was painted: small tools get lost otherwise.
pub fn lit(kit: &Kit, p: &Painter, key: &str, on: Rect, more: u8) {
    kit.draw_icon(p, key, on, Color32::WHITE);
    kit.draw_icon(p, key, on, Color32::from_rgba_premultiplied(more, more, more, 0));
}

/// What marks a thing on a screen, by the name of the piece: light under the chosen one, a thin line under what can be
/// pressed alone, a shade without an edge on the world. Things in a row or a grid have nothing around them.
pub fn piece(p: &Painter, name: &str, on: Rect) {
    let under = |strength: f32| {
        let y = on.bottom() - 2.0;
        line(p, pos2(on.left() + 3.0, y), pos2(on.right() - 3.0, y), 1.0, faded(BONE, strength), false);
    };
    let lit = |y: f32| lit_line(p, pos2(on.left() + 3.0, y), pos2(on.right() - 3.0, y), STROKE, 1.0);
    // A shade, or a shine, that runs out softly on every side.
    let soft = |color: Color32, blur: u8| {
        let shadow = egui::epaint::Shadow { offset: [0, 0], blur, spread: 4, color };
        p.add(shadow.as_shape(on, 8.0));
    };
    match name {
        "card" | "card_off" | "slot" => {}
        "slot_empty" => {
            let y = on.bottom() - 2.0;
            let half = on.width() * 0.16;
            line(p, pos2(on.center().x - half, y), pos2(on.center().x + half, y), 1.0, faded(BONE, 0.3), false);
        }
        "slot_bad" => {
            let y = on.bottom() - 2.0;
            glows(p, pos2(on.left() + 6.0, y), pos2(on.right() - 6.0, y), 1.5, crate::look::BAD);
        }
        "button" | "field" => under(0.35),
        "button_over" => under(0.95),
        "card_over" => {
            p.rect_filled(on, 6.0, faded(LIT, 0.07));
        }
        "card_hot" => {
            p.rect_filled(on, 6.0, faded(LIT, 0.07));
            lit(on.bottom() - 2.0);
        }
        "slot_hot" => lit(on.bottom() - 2.0),
        "leaf" => soft(shade(0.82), 36),
        "ribbon_bad" => {
            soft(shade(0.9), 36);
            let y = on.bottom() - 4.0;
            glows(p, pos2(on.left() + 3.0, y), pos2(on.right() - 3.0, y), STROKE, crate::look::BAD);
        }
        _ => unreachable!("there is no piece {name}"),
    }
}

/// A page with its place named at the left, two words to choose between under it, and the way
/// out at the foot, on the darkened world. Returns the room for what it holds, whether the
/// player leaves, and which of the other words was pressed.
pub fn page(ui: &Ui, kit: &Kit, title: &str, open: usize, sides: &[String; 2]) -> (Rect, bool, Option<usize>) {
    let screen = ui.ctx().content_rect();
    let p = ui.painter();
    dusk(p, screen);
    let left = screen.left() + MARGIN;
    kit.title_at(p, pos2(left, screen.top() + 36.0), screen.width() - 2.0 * MARGIN, title);
    let mut x = left;
    let mut pressed = None;
    for (n, name) in sides.iter().enumerate() {
        let r = word_button(ui, kit, pos2(x, screen.top() + 94.0), name, ITEM, n == open, true);
        if r.clicked() && n != open {
            pressed = Some(n);
        }
        x = r.rect.right() + 24.0;
    }
    let close = leave(ui, kit, pos2(left, screen.bottom() - 42.0), &kit.say("kit.close")).clicked();
    let room =
        Rect::from_min_max(pos2(left, screen.top() + 134.0), pos2(screen.right() - MARGIN, screen.bottom() - 58.0));
    (room, close, pressed)
}
