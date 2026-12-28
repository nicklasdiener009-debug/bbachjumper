//! What a guild, a master work or a step of refining gives, said the same way everywhere: the figure at the left, what it
//! is about beside it, and pictures where it is about certain machines or goods.

use crate::kit::*;
use crate::look::Weight;
use crate::measured as m;
use egui::{pos2, vec2, Align, Color32, Rect, Sense, Ui, Vec2};
use serde_json::Value;

/// How wide the figures stand, and how large the pictures under a line are.
const FIGURE: f32 = 74.0;
const PICTURE: f32 = 40.0;
/// Of these it is better to have less.
const LESS: [&str; 4] = ["power", "noise", "knock", "refine"];

/// What it is about, without the figure.
pub fn about(kit: &Kit, gain: &Value) -> String {
    let mut words = kit.say(&format!("gain.{}", text_of(&gain["of"])));
    let each = text_of(&gain["each"]);
    if !each.is_empty() {
        words = format!("{words} {}", kit.say(&format!("gain.each.{each}")));
    }
    words
}

/// The figure: a difference in percent, or for runs that take nothing or make double one in so many.
pub fn figure(kit: &Kit, gain: &Value) -> String {
    let n = num(&gain["n"]);
    if matches!(text_of(&gain["of"]), "free" | "extra") {
        return kit.words.with("gain.one_in", &[("n", &kit.words.number(n, 0))]);
    }
    format!("{}{}%", if n > 0.0 { "+" } else { "-" }, kit.words.number(n.abs(), 0))
}

/// Whether it is an advantage.
pub fn good(gain: &Value) -> bool {
    LESS.contains(&text_of(&gain["of"])) == (num(&gain["n"]) < 0.0)
}

/// Draws all of them under each other from the top of `on`. `craft` are the machines it is about where none are named.
/// Returns where the last one ends.
pub fn show(ui: &Ui, kit: &Kit, on: Rect, gives: &[Value], craft: &[Value]) -> f32 {
    let p = ui.painter();
    let mut y = on.top();
    // Only what is about machines says how often it counts.
    let of = |gain: &Value| match list(&gain["machines"]) {
        [] if gain["each"].is_string() => craft.to_vec(),
        some => some.to_vec(),
    };
    for (n, gain) in gives.iter().enumerate() {
        if let Some(can) = gain["can"].as_str() {
            let words = kit.say(&format!("gain.can.{can}"));
            y = m::wrapped(p, pos2(on.left(), y), on.width(), &words, m::ITEM, m::BONE, Weight::Medium, false).bottom();
            y += 6.0;
            continue;
        }
        if gain["makes"].is_array() {
            y = by_hand(ui, kit, pos2(on.left(), y), on.width(), "", list(&gain["makes"]), "recipe");
            continue;
        }
        let ink = if good(gain) { m::BONE } else { m::DIM };
        let right = pos2(on.left() + FIGURE - 12.0, y);
        m::words(p, right, Align::Max, &figure(kit, gain), m::NAME, ink, Weight::Title, false);
        let at = pos2(on.left() + FIGURE, y + 4.0);
        let said = m::wrapped(p, at, on.width() - FIGURE, &about(kit, gain), m::SENTENCE, ink, Weight::Medium, false);
        y = said.bottom().max(y + 30.0) + 2.0;
        // Lines about the same machines stand together, over one row of pictures.
        let machines = of(gain);
        if !machines.is_empty() && gives.get(n + 1).map(of).as_ref() != Some(&machines) {
            y = pictures(ui, kit, pos2(on.left() + FIGURE, y), on.width() - FIGURE, "machine", &machines) + 8.0;
        }
    }
    y
}

/// The same in small lines without pictures, where it is clear what it is about. Returns where the last one ends.
pub fn short(ui: &Ui, kit: &Kit, on: Rect, gives: &[Value]) -> f32 {
    const NARROW: f32 = 52.0;
    let p = ui.painter();
    let mut y = on.top();
    for gain in gives {
        let ink = if good(gain) { m::BONE } else { m::DIM };
        let right = pos2(on.left() + NARROW - 8.0, y);
        m::words(p, right, Align::Max, &figure(kit, gain), m::ITEM, ink, Weight::Title, false);
        let at = pos2(on.left() + NARROW, y + 2.0);
        let said = m::wrapped(p, at, on.width() - NARROW, &about(kit, gain), m::SENTENCE, ink, Weight::Medium, false);
        y = said.bottom().max(y + 24.0);
    }
    y
}

/// What is made by hand, with how much faster if that is what it is about.
pub fn by_hand(ui: &Ui, kit: &Kit, at: egui::Pos2, wide: f32, faster: &str, goods: &[Value], kind: &str) -> f32 {
    let p = ui.painter();
    let mut x = at.x;
    if !faster.is_empty() {
        let right = pos2(at.x + FIGURE - 12.0, at.y);
        m::words(p, right, Align::Max, faster, m::NAME, m::BONE, Weight::Title, false);
        x += FIGURE;
    }
    let words = kit.say(if faster.is_empty() { "gain.makes" } else { "gain.hand" });
    let y = if faster.is_empty() { at.y } else { at.y + 4.0 };
    let said = m::wrapped(p, pos2(x, y), wide - (x - at.x), &words, m::SENTENCE, m::BONE, Weight::Medium, false);
    pictures(ui, kit, pos2(x, said.bottom() + 4.0), wide - (x - at.x), kind, goods) + 8.0
}

/// A row of small pictures that goes on below; each says its name when pointed at. Returns where it ends.
pub fn pictures(ui: &Ui, kit: &Kit, at: egui::Pos2, wide: f32, kind: &str, ids: &[Value]) -> f32 {
    let step = PICTURE + 4.0;
    let many = (((wide + 4.0) / step).floor() as usize).max(1);
    for (i, id) in ids.iter().enumerate() {
        let id = text_of(id);
        let corner = at + vec2((i % many) as f32, (i / many) as f32) * step;
        let on = Rect::from_min_size(corner, Vec2::splat(PICTURE));
        let r = ui.interact(on, ui.scope_id().with((kind, id)), Sense::hover());
        let key = match kind {
            // A recipe looks like what it makes.
            "recipe" => format!("item.{}", kit.words.product_of(id)),
            _ => format!("{kind}.{id}"),
        };
        kit.draw_icon(ui.painter(), &key, on, Color32::WHITE);
        kit.tip(r, &kit.words.name(kind, id));
    }
    at.y + ids.len().div_ceil(many) as f32 * step
}
