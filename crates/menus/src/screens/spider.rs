//! The clockwork spider: what the player sees while they steer one, and how the bag sets one down.

use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::screens::map;
use crate::Next;
use egui::{pos2, vec2, Align, Painter, Pos2, Rect, Ui};
use serde_json::{json, Value};

const WIDE: f32 = 420.0;
/// So far above the lower edge lies its line.
const HEIGHT: f32 = 190.0;
/// The last part of its spring, in which its bar is red.
const LOW: f64 = 0.2;
/// From this part of its range on the way back is red.
const NEAR: f64 = 0.85;

/// How long its spring lasts, and how far and which way the own body stands, above the things in the hands.
/// `since`: seconds since the answer.
pub fn strip(p: &Painter, kit: &Kit, spider: &Value, screen: Rect, since: f64) {
    if !yes(&spider["steered"]) {
        return;
    }
    let left = (num(&spider["left_s"]) - since).max(0.0);
    let from = pos2(screen.center().x - WIDE / 2.0, screen.bottom() - HEIGHT);
    m::pool(kit, p, from + vec2(WIDE / 2.0, -12.0), vec2(WIDE * 0.75, 44.0), 0.7);
    let seconds = left.ceil() as u64;
    let title = kit.words.with("hud.spider", &[("time", &format!("{}:{:02}", seconds / 60, seconds % 60))]);
    let top = from - vec2(0.0, 30.0);
    m::words(p, top, Align::Min, &title, m::SENTENCE, m::BONE, Weight::Fell, true);
    let to = vec2(num(&spider["dx"]) as f32, num(&spider["dz"]) as f32);
    let body = [("distance", &*map::metres(kit, to.length())), ("way", &*map::way(kit, to))];
    let words = kit.words.with("hud.spider.body", &body);
    // At the edge of its range it stops to obey.
    let colour = if f64::from(to.length()) > NEAR * num(&spider["range_m"]) { BAD } else { m::DIM };
    m::words(p, top + vec2(WIDE, 0.0), Align::Max, &words, m::LEAST, colour, Weight::Medium, true);
    let share = (left / num(&spider["lasts_s"]).max(1.0)).min(1.0);
    m::rule(p, from, WIDE, 4, 6.0, 0.8, true);
    let end = from + vec2(WIDE * share as f32, 0.0);
    if share < LOW {
        m::line(p, from, end, m::STROKE / 2.0, BAD, true);
    } else {
        m::chalk(kit, p, from, end, m::STROKE, 1.0);
    }
}

/// The word in the bag, for whoever has one or let go of one nearby. The bag closes with it.
pub fn button(ui: &mut Ui, kit: &Kit, spider: &Value, at: Pos2) -> Option<Next> {
    let words = kit.say(if yes(&spider["waits"]) { "bag.spider.on" } else { "bag.spider.set" });
    let button = m::word_button(ui, kit, at, &words, m::ITEM, false, true);
    let clicked = button.clicked();
    kit.tip(button, &kit.say("bag.spider.about"));
    clicked.then(|| Next::Done(json!({"do": "steer_spider"})))
}
