//! The clockwork spider: what the player sees while they steer one, and how the bag sets one down.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::screens::map;
use crate::Next;
use egui::{pos2, vec2, Align2, Painter, Rect, Ui};
use serde_json::{json, Value};

const WIDE: f32 = 420.0;
const TALL: f32 = 58.0;
/// The last part of its spring, in which its bar is red.
const LOW: f64 = 0.2;
/// From this part of its range on the way back is red.
const NEAR: f64 = 0.85;

/// How long its spring lasts, and how far and which way the own body stands. Over what else is at the foot of the
/// picture, whose top is `foot`; gives the new top. `since`: seconds since the answer.
pub fn strip(p: &Painter, kit: &Kit, spider: &Value, screen: Rect, foot: f32, since: f64) -> f32 {
    if !yes(&spider["steered"]) {
        return foot;
    }
    let left = (num(&spider["left_s"]) - since).max(0.0);
    let on = Rect::from_min_size(pos2(screen.center().x - WIDE / 2.0, foot - TALL), vec2(WIDE, TALL));
    kit.look.plate(p, "leaf", on.expand(3.0));
    let seconds = left.ceil() as u64;
    let title = kit.words.with("hud.spider", &[("time", &format!("{}:{:02}", seconds / 60, seconds % 60))]);
    kit.write(p, on.min + vec2(14.0, 14.0), Align2::LEFT_CENTER, &title, SMALL, HEAD, Weight::Bold);
    let to = vec2(num(&spider["dx"]) as f32, num(&spider["dz"]) as f32);
    let body = [("distance", &*map::metres(kit, to.length())), ("way", &*map::way(kit, to))];
    let words = kit.words.with("hud.spider.body", &body);
    // At the edge of its range it stops to obey.
    let colour = if f64::from(to.length()) > NEAR * num(&spider["range_m"]) { BAD } else { SOFT };
    kit.write(p, on.right_top() + vec2(-14.0, 14.0), Align2::RIGHT_CENTER, &words, SMALL, colour, Weight::Medium);
    let share = left / num(&spider["lasts_s"]).max(1.0);
    let bar = Rect::from_min_size(on.min + vec2(14.0, 32.0), vec2(WIDE - 28.0, 13.0));
    kit.bar(p, bar, share.min(1.0) as f32, if share < LOW { BAD } else { fine::BRASS });
    on.top() - 10.0
}

/// The button in the bag, for whoever has one or let go of one nearby. The bag closes with it.
pub fn button(ui: &mut Ui, kit: &Kit, spider: &Value, on: Rect) -> Option<Next> {
    let words = kit.say(if yes(&spider["waits"]) { "bag.spider.on" } else { "bag.spider.set" });
    let button = kit.button_at(ui, on, &words, Kind::Plain, true);
    let clicked = button.clicked();
    kit.tip(button, &kit.say("bag.spider.about"));
    clicked.then(|| Next::Done(json!({"do": "steer_spider"})))
}
