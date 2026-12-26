//! The measured line, the look of the menus: one fine line with hard ends that counts
//! something, a stroke of red chalk where one is on it, soft shades without an edge instead of
//! panels, and one pale button that does the work. Places are in points, 720 of them high.

use crate::kit::Kit;
use crate::look::{rgb, Weight};
use egui::{pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, StrokeKind, Ui, Vec2};

/// Text, lines and the button.
pub const BONE: Color32 = rgb(0xEFE6D3);
/// Second text: sentences.
pub const DIM: Color32 = rgb(0xD3C8B4);
/// Second text: small words and figures.
pub const FAINT: Color32 = rgb(0xB9AE9B);
/// What can't be done now.
pub const OFF: Color32 = rgb(0x968C7C);
/// Red chalk: chosen, done so far, used up, the way to go. Never an area.
pub const CHALK: Color32 = rgb(0xC4472B);
/// Words on the pale button.
pub const INK: Color32 = rgb(0x1A1613);

/// Sizes of letters: the thing, the place, names, sentences and the smallest.
pub const THING: f32 = 58.0;
pub const PLACE: f32 = 34.0;
pub const NAME: f32 = 25.0;
pub const ITEM: f32 = 20.0;
pub const SENTENCE: f32 = 17.0;
pub const LEAST: f32 = 14.0;

/// The outer margin, and the width of the column at the right.
pub const MARGIN: f32 = 72.0;
pub const COLUMN: f32 = 308.0;
/// How thick the chalk and the line of life are.
pub const STROKE: f32 = 4.0;
/// Seconds in which chalk is drawn from its start.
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

/// A level line with `parts` equal parts, a tick at each end of every one. The ticks stand
/// `tick` above the line, or below it when that is negative.
pub fn rule(p: &Painter, from: Pos2, long: f32, parts: usize, tick: f32, strength: f32, world: bool) {
    let colour = faded(BONE, strength);
    line(p, from, from + vec2(long, 0.0), 1.0, colour, world);
    for i in 0..=parts {
        let x = from.x + long * i as f32 / parts.max(1) as f32;
        let x = x.min(from.x + long - 1.0);
        line(p, pos2(x + 0.5, from.y), pos2(x + 0.5, from.y - tick), 1.0, colour, world);
    }
}

/// A stroke of red chalk from `a` towards `b`, `wide` points across. `drawn` is how much of it
/// is there, 0 to 1.
pub fn chalk(kit: &Kit, p: &Painter, a: Pos2, b: Pos2, wide: f32, drawn: f32) {
    stroke(kit.look.chalk.id(), p, a, b, wide, drawn);
}

fn stroke(powder: egui::TextureId, p: &Painter, a: Pos2, b: Pos2, wide: f32, drawn: f32) {
    let b = a.lerp(b, drawn.clamp(0.0, 1.0));
    let along = b - a;
    let long = along.length();
    if long < 0.5 {
        return;
    }
    // The picture is 16 high for 8 points: the powder at its edge lies outside of the stroke.
    let across = vec2(-along.y, along.x) / long * wide;
    let part = (long / 256.0).min(1.0);
    let mut mesh = Mesh::with_texture(powder);
    for (at, u, v) in [(a - across, 0.0, 0.0), (b - across, part, 0.0), (b + across, part, 1.0), (a + across, 0.0, 1.0)]
    {
        mesh.vertices.push(egui::epaint::Vertex { pos: at, uv: pos2(u, v), color: Color32::WHITE });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(Shape::mesh(mesh));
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

/// How far down the letters begin in a line whose top is given, for each face.
fn down(size: f32, weight: Weight) -> f32 {
    if weight == Weight::Fell {
        -0.08 * size
    } else {
        0.08 * size
    }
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
    lay(p, at, side, galley, size, weight, world)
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
    lay(p, at, egui::Align::Min, p.layout_job(job), size, weight, world)
}

/// Words on one line that are made smaller until they fit `wide`.
pub fn fitted(p: &Painter, at: Pos2, wide: f32, text: &str, size: f32, colour: Color32, weight: Weight) -> Rect {
    let long = p.layout_no_wrap(text.to_owned(), weight.font(size), colour).size().x;
    let fit = if long > wide { (size * wide / long).floor().max(LEAST) } else { size };
    words(p, at + vec2(0.0, (size - fit) * 0.6), egui::Align::Min, text, fit, colour, weight, false)
}

fn lay(
    p: &Painter,
    at: Pos2,
    side: egui::Align,
    galley: std::sync::Arc<egui::Galley>,
    size: f32,
    weight: Weight,
    world: bool,
) -> Rect {
    let x = match side {
        egui::Align::Min => at.x,
        egui::Align::Center => at.x - galley.size().x / 2.0,
        egui::Align::Max => at.x - galley.size().x,
    };
    let at = pos2(x, at.y + down(size, weight));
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

/// A key to press, in a fine square. `at` is its left middle. Returns its width.
pub fn key(p: &Painter, at: Pos2, name: &str, colour: Color32, world: bool) -> f32 {
    let galley = p.layout_no_wrap(name.to_owned(), Weight::Bold.font(LEAST), colour);
    let wide = (galley.size().x + 14.0).max(22.0);
    let on = Rect::from_min_size(pos2(snap(p, at.x), snap(p, at.y - 11.0)), vec2(wide, 22.0));
    if world {
        p.rect_filled(on, 2.0, shade(0.45));
    }
    p.rect_stroke(on, 2.0, Stroke::new(1.0, faded(colour, 0.75)), StrokeKind::Inside);
    p.galley(on.center() - galley.size() / 2.0, galley, colour);
    wide
}

/// The one solid thing on a screen: the pale button that does the work. When it can't be done
/// it is only an outline, and its words say what is short.
pub fn main_button(ui: &Ui, kit: &Kit, place: Rect, text: &str, on: bool) -> Response {
    let sense = if on { Sense::click() } else { Sense::hover() };
    let r = ui.interact(place, ui.scope_id().with(("main", text)), sense);
    let p = ui.painter();
    let near = on && (r.hovered() || r.has_focus());
    let down = on && r.is_pointer_button_down_on();
    let size = if text.chars().count() > 18 { ITEM } else { 28.0 };
    if on {
        let (top, bottom) = match (near, down) {
            (_, true) => (rgb(0xD8CCB2), rgb(0xCFC2A6)),
            (true, _) => (rgb(0xFFF8E8), rgb(0xF1E8D3)),
            _ => (BONE, rgb(0xE0D5BE)),
        };
        let mut mesh = Mesh::default();
        for (at, colour) in [
            (place.left_top(), top),
            (place.right_top(), top),
            (place.right_bottom(), bottom),
            (place.left_bottom(), bottom),
        ] {
            mesh.colored_vertex(at, colour);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(Shape::mesh(mesh));
    } else {
        p.rect_stroke(place, 0.0, Stroke::new(1.0, faded(BONE, 0.4)), StrokeKind::Inside);
    }
    let galley = p.layout_no_wrap(text.to_owned(), Weight::Fell.font(size), if on { INK } else { DIM });
    let galley = if galley.size().x > place.width() - 16.0 {
        let fit = (size * (place.width() - 16.0) / galley.size().x).floor();
        p.layout_no_wrap(text.to_owned(), Weight::Fell.font(fit), if on { INK } else { DIM })
    } else {
        galley
    };
    p.galley(place.center() - galley.size() / 2.0, galley, INK);
    kit.speak(&r, text, on);
    r
}

/// Words that can be pressed, without any box. The chosen one has chalk under it; the one the
/// pointer or the controller is on has a fine line. `at` is the left of the top of its line.
pub fn word_button(ui: &Ui, kit: &Kit, at: Pos2, text: &str, size: f32, chosen: bool, on: bool) -> Response {
    let weight = if size >= ITEM { Weight::Fell } else { Weight::Medium };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), weight.font(size), Color32::PLACEHOLDER);
    let place = Rect::from_min_size(at + vec2(0.0, down(size, weight)), galley.size());
    let sense = if on { Sense::click() } else { Sense::hover() };
    let r = ui.interact(place.expand2(vec2(4.0, 4.0)), ui.scope_id().with(("word", text)), sense);
    let near = on && (r.hovered() || r.has_focus());
    let colour = match (on, chosen || near) {
        (false, _) => OFF,
        (true, true) => BONE,
        (true, false) => DIM,
    };
    let p = ui.painter();
    p.galley_with_override_text_color(place.min, galley, colour);
    let under = place.bottom() + 1.0;
    if chosen {
        chalk(kit, p, pos2(place.left(), under), pos2(place.right(), under), STROKE, 1.0);
    } else if near {
        line(p, pos2(place.left(), under), pos2(place.right(), under), 1.0, faded(BONE, 0.7), false);
    }
    kit.speak(&r, text, on);
    r
}

/// The key that leads out, with its word, at the foot on the left. Says whether it was pressed.
pub fn leave(ui: &Ui, kit: &Kit, at: Pos2, text: &str) -> Response {
    let wide = key(ui.painter(), at + vec2(0.0, 11.0), "Esc", BONE, false);
    let r = word_button(ui, kit, at + vec2(wide + 10.0, 1.0), text, SENTENCE, false, true);
    let both = Rect::from_min_size(at, vec2(wide, 22.0));
    // The words take the focus of the keyboard; the key beside them is for the pointer only.
    let k = ui.interact(both, ui.scope_id().with("leave key"), Sense::CLICK);
    r | k
}

/// The bench under a window, painted: where the engine draws none. The shades at the sides and
/// the foot leave the middle clear.
pub fn bench(kit: &Kit, p: &Painter, screen: Rect) {
    let texture = kit.look.bench(p.ctx());
    let size = texture.resolution_vec2();
    // It fills the screen; what is too much on one side is cut off.
    let scale = (screen.width() / size.x).max(screen.height() / size.y);
    let part = screen.size() / (size * scale);
    let uv = Rect::from_center_size(pos2(0.5, 0.5), part);
    p.rect_filled(screen, 0.0, Color32::from_rgb(17, 14, 11));
    p.image(texture.id(), screen, uv, Color32::WHITE);
    let (l, r, b) = (screen.left(), screen.right(), screen.bottom());
    fade_across(p, screen, &[(l, 0.9), (l + 250.0, 0.82), (l + 380.0, 0.45), (l + 540.0, 0.0)]);
    fade_across(p, screen, &[(r - 580.0, 0.0), (r - 450.0, 0.4), (r - 330.0, 0.82), (r, 0.9)]);
    fade_down(p, screen, &[(b - 270.0, 0.0), (b - 120.0, 0.55), (b, 0.88)]);
}

/// The thing itself on the bench, large, with its shadow.
pub fn thing(kit: &Kit, p: &Painter, middle: Pos2, side: f32, key: &str, strength: f32) {
    pool(kit, p, middle + vec2(side * 0.06, side * 0.27), vec2(side * 0.55, side * 0.2), 0.85 * strength);
    let on = Rect::from_center_size(middle, Vec2::splat(side));
    kit.draw_icon(p, key, on, Color32::from_white_alpha((255.0 * strength) as u8));
}

/// A picture that is a little brighter than it was painted: small tools get lost otherwise.
pub fn lit(kit: &Kit, p: &Painter, key: &str, on: Rect, more: u8) {
    kit.draw_icon(p, key, on, Color32::WHITE);
    kit.draw_icon(p, key, on, Color32::from_rgba_premultiplied(more, more, more, 0));
}

/// What a screen stands things on, by the name of the piece: a fine line under it, chalk for the
/// chosen one, a shade without an edge on the world. Never a box around it.
pub fn piece(p: &Painter, powder: egui::TextureId, name: &str, on: Rect) {
    let under = |strength: f32| {
        let y = on.bottom() - 2.0;
        line(p, pos2(on.left() + 3.0, y), pos2(on.right() - 3.0, y), 1.0, faded(BONE, strength), false);
    };
    let chalked = |y: f32| stroke(powder, p, pos2(on.left() + 3.0, y), pos2(on.right() - 3.0, y), STROKE, 1.0);
    // A shade that runs out softly on every side.
    let soft = |strength: f32| {
        let shadow = egui::epaint::Shadow { offset: [0, 0], blur: 36, spread: 4, color: shade(strength) };
        p.add(shadow.as_shape(on, 8.0));
    };
    match name {
        "card" => under(0.22),
        "button" => under(0.4),
        "button_over" => under(0.95),
        "card_over" => under(0.8),
        "card_off" => under(0.1),
        "field" => under(0.45),
        "card_hot" => chalked(on.bottom() - 3.0),
        "slot_hot" => chalked(on.bottom() - 2.0),
        "slot" | "slot_empty" | "slot_bad" | "track" => {
            let strength = if name == "slot_empty" { 0.25 } else { 0.55 };
            let y = on.bottom() - 1.0;
            let colour = faded(if name == "slot_bad" { rgb(0xEC8464) } else { BONE }, strength);
            line(p, pos2(on.left(), y), pos2(on.right(), y), 1.0, colour, false);
            for x in [on.left() + 0.5, on.right() - 0.5] {
                line(p, pos2(x, y - 5.0), pos2(x, y + 1.0), 1.0, colour, false);
            }
        }
        "sunk" => {}
        "leaf" => soft(0.82),
        "ribbon_bad" => {
            soft(0.9);
            chalked(on.bottom() - 4.0);
        }
        _ => unreachable!("there is no piece {name}"),
    }
}

/// A page with its place named at the left, two words to choose between under it, and the way
/// out at the foot, on the bench in shadow. Returns the room for what it holds, whether the
/// player leaves, and which of the other words was pressed.
pub fn page(ui: &Ui, kit: &Kit, title: &str, open: usize, sides: &[String; 2]) -> (Rect, bool, Option<usize>) {
    let screen = ui.ctx().content_rect();
    let p = ui.painter();
    bench(kit, p, screen);
    p.rect_filled(screen, 0.0, shade(0.72));
    let left = screen.left() + MARGIN;
    let at = pos2(left, screen.top() + 44.0);
    fitted(p, at, screen.width() - 2.0 * MARGIN, title, PLACE, BONE, Weight::Fell);
    let mut x = left;
    let mut pressed = None;
    for (n, name) in sides.iter().enumerate() {
        let r = word_button(ui, kit, pos2(x, screen.top() + 94.0), name, ITEM, n == open, true);
        if r.clicked() && n != open {
            pressed = Some(n);
        }
        x = r.rect.right() + 24.0;
    }
    let close = leave(ui, kit, pos2(left, screen.bottom() - 46.0), &kit.say("kit.close")).clicked();
    let room =
        Rect::from_min_max(pos2(left, screen.top() + 134.0), pos2(screen.right() - MARGIN, screen.bottom() - 58.0));
    (room, close, pressed)
}
