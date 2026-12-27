//! The maker's marks: their pictures, and the words for goods of others that bear one.

use crate::kit::*;
use crate::look::*;
use egui::{vec2, Color32, Painter, Pos2, Rect, Vec2};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Each maker's mark as 5 by 5, the same as the signs in the world.
pub fn crests() -> &'static [(u64, Vec<String>)] {
    static ALL: OnceLock<Vec<(u64, Vec<String>)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let all: BTreeMap<String, Vec<String>> =
            serde_json::from_str(include_str!("../../../../content/crests.json")).unwrap_or_default();
        let mut all: Vec<_> = all.into_iter().filter_map(|(n, rows)| Some((n.parse().ok()?, rows))).collect();
        all.sort();
        all
    })
}

pub fn crest(p: &Painter, middle: Pos2, rows: &[String], dot: f32, colour: Color32) {
    for (y, line) in rows.iter().enumerate() {
        for x in line.char_indices().filter(|c| c.1 == '#').map(|c| c.0) {
            let at = middle + (vec2(x as f32, y as f32) - Vec2::splat(2.5)) * dot;
            p.rect_filled(Rect::from_min_size(at, Vec2::splat(dot)), 0.0, colour);
        }
    }
}

/// Gold for the own mark, so that it leaps to the eye.
pub fn colour(sign: &Value) -> Color32 {
    if yes(&sign["own"]) {
        GOLD
    } else {
        HEAD
    }
}

/// The mark of these goods, `side` wide, on a dark ground that lifts it off any picture.
pub fn draw(p: &Painter, middle: Pos2, sign: &Value, side: f32) {
    let on = Rect::from_center_size(middle, Vec2::splat(side));
    p.rect_filled(on, 2.0, crate::fine::DEEP);
    if let Some((_, rows)) = crests().iter().find(|c| c.0 == num(&sign["crest"]) as u64) {
        crest(p, middle, rows, (side - 4.0) / 5.0, colour(sign));
    }
}

/// "12 × Peg with your mark", "3 × Peg with the mark of Ada, Bob". `key` is one of `sign.goods`, `sign.worn` and
/// `sign.sold`.
pub fn words(kit: &Kit, key: &str, sign: &Value) -> String {
    let people: Vec<&str> = list(&sign["people"]).iter().map(text_of).collect();
    let mark = match () {
        () if yes(&sign["own"]) => kit.say("sign.own"),
        () if people.is_empty() => kit.say("sign.unknown"),
        () => kit.words.with("sign.of", &[("people", &people.join(", "))]),
    };
    let item = kit.words.name("item", text_of(&sign["item"]));
    let ago = kit.words.number((num(&sign["ago_s"]) / 60.0).floor(), 0);
    let gaps = [
        ("n", &*kit.words.number(num(&sign["n"]), 0)),
        ("item", &item),
        ("mark", &mark),
        ("by", text_of(&sign["by"])),
        ("min", &ago),
    ];
    kit.words.with(key, &gaps)
}
