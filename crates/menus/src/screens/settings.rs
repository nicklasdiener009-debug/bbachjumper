//! How the player likes to look around, and which key does what. The values belong to whoever
//! shows the game: it passes in what it has, and hears of each change at once. What it doesn't
//! pass in isn't shown, so nothing here can be moved in vain.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::measured;
use crate::screens::{pad, picture};
use crate::{Next, Screen, Want, ESCAPE};
use egui::{pos2, vec2, Align2, Key, Rect, Sense, Ui};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;

/// One thing to set. Without a range it is on or off.
struct Knob {
    name: &'static str,
    range: Option<Range>,
    /// Chosen from the words that the engine passes in under this name.
    list: Option<&'static str>,
}

struct Range {
    low: f64,
    high: f64,
    step: f64,
    /// The text that the number stands in.
    unit: &'static str,
}

const fn range(name: &'static str, low: f64, high: f64, step: f64, unit: &'static str) -> Knob {
    Knob { name, range: Some(Range { low, high, step, unit }), list: None }
}

const fn on_off(name: &'static str) -> Knob {
    Knob { name, range: None, list: None }
}

const fn choice(name: &'static str, list: &'static str) -> Knob {
    Knob { name, range: None, list: Some(list) }
}

/// The headlines on the left with what stands under them.
const KNOBS: [(&str, &[Knob]); 3] = [
    (
        "settings.look",
        &[
            range("view", 70.0, 120.0, 1.0, "settings.degrees"),
            range("mouse", 20.0, 400.0, 5.0, "settings.percent"),
            on_off("upside_down"),
        ],
    ),
    (
        "settings.hear",
        &[
            range("sound", 0.0, 100.0, 5.0, "settings.percent"),
            range("machines", 0.0, 100.0, 5.0, "settings.percent"),
            range("people", 0.0, 100.0, 5.0, "settings.percent"),
            range("around", 0.0, 100.0, 5.0, "settings.percent"),
            range("interface", 0.0, 100.0, 5.0, "settings.percent"),
            range("music", 0.0, 100.0, 5.0, "settings.percent"),
            range("voices", 0.0, 100.0, 5.0, "settings.percent"),
            on_off("voice_others"),
            choice("speaker", "speakers"),
            choice("microphone", "microphones"),
            on_off("mic_test"),
            range("subtitles", 0.0, 1.0, 1.0, "settings.on_off"),
        ],
    ),
    (
        "settings.calm",
        &[
            range("text", SMALLEST, LARGEST, 5.0, "settings.percent"),
            range("camera", 0.0, 100.0, 5.0, "settings.percent"),
            range("hide_names", 0.0, 1.0, 1.0, "settings.on_off"),
        ],
    ),
];

/// Whose work is in the game, with the words their licences ask for. First the engine, in the words that
/// its own licence asks for (`settings.credits.unreal*`), then these, then everything that
/// `tools/credits/third_party.py` finds.
const CREDITS: [(&str, &str); 3] = [
    ("settings.credits.music", include_str!("../../../sound/data/instruments/NOTICE.txt")),
    ("settings.credits.voices", include_str!("../../../voice/NOTICE.txt")),
    ("settings.credits.text", include_str!("../../art/BarlowCondensed-OFL.txt")),
];
const THIRD_PARTY: &str = include_str!("../../text/third_party.txt");

fn credits(ui: &mut Ui, kit: &Kit, open: egui::Id) -> Next {
    let w = kit.window(ui, &kit.say("settings.credits"), vec2(760.0, 640.0));
    let mut room = w.room;
    let back = Rect::from_min_size(cut_bottom(&mut room, 38.0).min, vec2(96.0, 34.0));
    if kit.button_at(ui, back, &kit.say("machine.back"), Kind::Plain, true).clicked() || w.closed {
        ui.data_mut(|d| d.insert_temp(open, false));
    }
    scrolled(ui, room, "credits", |ui| {
        kit.heading(ui, &kit.say("settings.credits.engine"));
        kit.text(ui, kit.say("settings.credits.unreal"), SMALL, TEXT, Weight::Regular);
        kit.text(ui, kit.say("settings.credits.unreal_copyright"), SMALL, TEXT, Weight::Regular);
        ui.add_space(12.0);
        for (headline, words) in CREDITS {
            kit.heading(ui, &kit.say(headline));
            kit.text(ui, words, SMALL, TEXT, Weight::Regular);
            ui.add_space(12.0);
        }
        // Line by line: one label of all of it would be a great thing to lay out.
        for line in THIRD_PARTY.lines() {
            match line {
                "Surfaces and plants" | "Recordings" | "Code of others" => kit.heading(ui, line),
                "" => ui.add_space(8.0),
                _ => drop(kit.text(ui, line, SMALL, TEXT, Weight::Regular)),
            }
        }
    });
    Next::Stay
}

/// Percent of the usual size of text and menus. Every screen is tested at both ends.
pub const SMALLEST: f64 = 80.0;
pub const LARGEST: f64 = 115.0;

/// The headlines on the right with the actions under them.
const KEYS: [(&str, &[&str]); 3] = [
    (
        "settings.keys_walk",
        &[
            "move_forward",
            "move_left",
            "move_back",
            "move_right",
            "jump",
            "sprint",
            "crouch",
            "view",
            "shoulder",
            "camera_motion",
        ],
    ),
    (
        "settings.keys_build",
        &[
            "build_menu",
            "build_place",
            "build_cancel",
            "build_rotate",
            "build_grid",
            "build_lock",
            "build_raise",
            "build_lower",
            "build_pick",
            "build_remove",
            "build_many",
            "build_copy",
            "build_undo",
            "build_redo",
        ],
    ),
    (
        "settings.keys_open",
        &[
            "interact",
            "weapon",
            "go_home",
            "eat",
            "grow",
            "call_horse",
            "use_skill",
            "throw_flask",
            "wind_spring",
            "tool_arm",
            "photo",
            "bag",
            "craft",
            "map",
            "chat",
            "talk",
            "ping",
            "gestures",
            "planner",
            "blueprints",
            "contract",
            "stage",
            "health",
            "team",
            "raid",
            "overview",
            "help",
            "menu",
        ],
    ),
];

/// `online`: there is a server.
/// `names` holds the actions whose key can change, `waiting` is the action that gets the next key that is pressed.
pub fn show(
    ui: &mut Ui,
    kit: &Kit,
    values: &mut Map<String, Value>,
    keys: &BTreeMap<String, String>,
    pad: Option<&BTreeMap<String, String>>,
    names: &BTreeMap<String, String>,
    waiting: &mut Option<String>,
    online: bool,
) -> Next {
    let open = egui::Id::unique("credits");
    if ui.data(|d| d.get_temp(open)) == Some(true) {
        return credits(ui, kit, open);
    }
    let graphics = egui::Id::unique("graphics");
    if ui.data(|d| d.get_temp(graphics)) == Some(true) {
        return picture::show(ui, kit, values, graphics);
    }
    let w = kit.window(ui, &kit.say("settings.title"), vec2(1212.0, 690.0));
    let mut room = w.room;
    // Two columns, a name and its line: on the left all there is to set, on the right the keys.
    let part = (room.width() - 88.0) / 2.0;
    let foot = cut_bottom(&mut room, 32.0);
    let mut left = cut_left(&mut room, part);
    room.min.x += 74.0;
    left.min.y += 4.0;
    let mut next = if w.closed { Next::Close } else { Next::Stay };
    scrolled(ui, left, "knobs", |ui| {
        for group in [0, 2, 1] {
            knob_group(ui, kit, &KNOBS[group], values, &mut next);
        }
    });
    // Along the foot, what leads elsewhere.
    let mut x = foot.left();
    let mut word = |ui: &mut Ui, key: &str| {
        let words = kit.say(key);
        let r = measured::word_button(ui, kit, pos2(x, foot.top() + 4.0), &words, measured::SENTENCE, false, true);
        x = r.rect.right() + 22.0;
        r.clicked()
    };
    if picture::has(values) && word(ui, "settings.graphics") {
        ui.data_mut(|d| d.insert_temp(graphics, true));
    }
    if online && word(ui, "friends.title") {
        next = Next::Open(Screen::Friends);
    }
    if word(ui, "settings.credits") {
        ui.data_mut(|d| d.insert_temp(open, true));
    }
    if online && word(ui, "settings.home") {
        next = Next::Want(Want::Home);
    }
    if word(ui, "settings.leave") {
        next = Next::Want(Want::Leave);
    }
    // On the right half, clear of the words above.
    let at = pos2(foot.left() + part + 240.0, foot.top() + 4.0);
    let report = kit.say("settings.report");
    if measured::word_button(ui, kit, at, &report, measured::SENTENCE, false, true).clicked() {
        next = Next::Report;
    }
    let corner = foot.right_center();
    kit.write(ui.painter(), corner, Align2::RIGHT_CENTER, &kit.version(), SMALL, SOFT, Weight::Regular);
    if !names.is_empty() {
        let under = cut_bottom(&mut room, 24.0);
        let usual = Rect::from_min_size(pos2(room.left(), foot.top()), vec2(130.0, foot.height()));
        let hint = kit.say(if waiting.is_some() { "settings.keep_key" } else { "settings.change_key" });
        kit.write_in(ui.painter(), under.min + vec2(0.0, 6.0), under.width(), &hint, SMALL, SOFT, Weight::Regular);
        if kit.button_at(ui, usual, &kit.say("settings.usual_keys"), Kind::Plain, true).clicked() {
            next = Next::Want(Want::UsualKeys);
        }
    }
    room.min.y += 4.0;
    scrolled(ui, room, "keys", |ui| {
        if let Some(buttons) = pad {
            controller(ui, kit, buttons, waiting);
        }
        for (headline, actions) in KEYS {
            if !actions.iter().any(|a| keys.contains_key(*a)) {
                continue;
            }
            kit.heading(ui, &kit.say(headline));
            ui.spacing_mut().item_spacing.y = 0.0;
            for action in actions {
                let Some(key) = keys.get(*action) else { continue };
                let here = waiting.as_deref() == Some(*action);
                if key_row(ui, kit, action, key, here, names.get(*action).is_some_and(|key| key != ESCAPE)) {
                    *waiting = Some((*action).to_owned());
                }
            }
            ui.add_space(10.0);
        }
    });
    next
}

/// What the buttons of a controller do. A click on an action waits for its button.
fn controller(ui: &mut Ui, kit: &Kit, buttons: &BTreeMap<String, String>, waiting: &mut Option<String>) {
    kit.heading(ui, &kit.say("settings.controller"));
    kit.text(ui, kit.say("settings.controller_change"), SMALL, SOFT, Weight::Regular);
    ui.spacing_mut().item_spacing.y = 0.0;
    let row = |ui: &mut Ui, what: &str, button: &str| {
        let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, 29.0), Sense::hover());
        let p = ui.painter();
        kit.write(p, on.left_center(), Align2::LEFT_CENTER, &kit.say(what), BODY, measured::DIM, Weight::Regular);
        kit.write(p, on.right_center(), Align2::RIGHT_CENTER, button, BODY, HEAD, Weight::Bold);
    };
    row(ui, "settings.pad_walk", "Left stick");
    row(ui, "settings.pad_look", "Right stick");
    for (action, _) in pad::USUAL {
        let Some(binding) = buttons.get(action) else { continue };
        let waits = waiting.as_deref().and_then(|w| w.strip_prefix(pad::ROW));
        let here = waits.filter(|w| w.trim_start_matches(pad::HOLD) == action);
        let label = match here {
            Some(w) if w.starts_with(pad::HOLD) => format!("{}+", pad::written(pad::MODIFIER)),
            Some(_) => kit.say("settings.press_button"),
            None => pad::written(binding),
        };
        if key_row(ui, kit, action, &label, false, true) && here.is_none() {
            *waiting = Some(format!("{}{action}", pad::ROW));
        }
    }
    row(ui, "settings.key.bag", "View");
    row(ui, "settings.key.menu", "Menu");
    row(ui, "settings.pad_things", "D-pad left and right");
    row(ui, "rail.pages", "hold View");
    ui.add_space(10.0);
}

/// A headline with its knobs, or nothing if none of them is passed in.
fn knob_group(ui: &mut Ui, kit: &Kit, group: &(&str, &[Knob]), values: &mut Map<String, Value>, next: &mut Next) {
    let (headline, knobs) = group;
    if !knobs.iter().any(|k| values.contains_key(k.name)) {
        return;
    }
    kit.heading(ui, &kit.say(headline));
    ui.spacing_mut().item_spacing.y = 2.0;
    for knob in *knobs {
        let list = knob.list.and_then(|name| values.get(name).cloned());
        let Some(now) = values.get_mut(knob.name) else { continue };
        let turned = match knob.list {
            Some(_) => picture::chooser(ui, kit, knob.name, list.as_ref(), now),
            None => turn(ui, kit, knob, now),
        };
        if turned {
            *next = Next::Want(Want::Set { what: knob.name.into(), to: now.clone() });
        }
    }
    ui.add_space(10.0);
}

/// One action with what is written on its key. Says whether the player wants another key for it.
fn key_row(ui: &mut Ui, kit: &Kit, action: &str, key: &str, waiting: bool, can_change: bool) -> bool {
    let words = kit.say(&format!("settings.key.{action}"));
    let sense = if can_change { Sense::click() } else { Sense::hover() };
    let (on, r) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, 29.0), sense);
    let near = can_change && (r.hovered() || r.has_focus());
    let p = ui.painter();
    let colour = if near || waiting { measured::BONE } else { measured::DIM };
    kit.write(p, on.left_center(), Align2::LEFT_CENTER, &words, BODY, colour, Weight::Regular);
    let press = kit.say("settings.press_key");
    let (label, ink) = if waiting { (press.as_str(), measured::BONE) } else { (key, HEAD) };
    let wide = kit.write(p, on.right_center(), Align2::RIGHT_CENTER, label, BODY, ink, Weight::Bold);
    // Chalk under the one that waits for its key, a fine line under the one the pointer is on.
    let (from, to) = (on.right_bottom() - vec2(wide.max(30.0), 3.0), on.right_bottom() - vec2(0.0, 3.0));
    if waiting {
        measured::lit_line(p, from, to, measured::STROKE, 1.0);
    } else {
        measured::line(p, from, to, 1.0, measured::faded(measured::BONE, if near { 0.9 } else { 0.2 }), false);
    }
    if can_change {
        kit.speak(&r, &words, true);
    }
    r.clicked() && !waiting
}

/// Shows one knob, and says whether it was turned.
fn turn(ui: &mut Ui, kit: &Kit, knob: &Knob, now: &mut Value) -> bool {
    let words = kit.say(&format!("settings.{}", knob.name));
    let Some(range) = &knob.range else {
        let on = yes(now);
        let clicked = kit.check(ui, &words, on).clicked();
        if clicked {
            *now = json!(!on);
        }
        return clicked;
    };
    let old = num(now);
    let (on, r) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, 29.0), Sense::click_and_drag());
    // The name at the left, the amount rule beside it, the number at the right.
    let track = Rect::from_min_max(pos2(on.left() + on.width() * 0.56, on.top()), pos2(on.right() - 70.0, on.bottom()));
    let rail = track.shrink2(vec2(2.0, 0.0));
    let mut new = old;
    if let Some(at) = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on()) {
        let part = f64::from(((at.x - rail.left()) / rail.width()).clamp(0.0, 1.0));
        new = range.low + part * (range.high - range.low);
    }
    if r.has_focus() {
        let arrows = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(r.id, arrows));
        let steps = ui.input(|i| i.num_presses(Key::ArrowRight) as f64 - i.num_presses(Key::ArrowLeft) as f64);
        new += steps * range.step;
    }
    if new != old {
        new = ((new / range.step).round() * range.step).clamp(range.low, range.high);
    }
    let p = ui.painter();
    let near = r.hovered() || r.has_focus() || r.is_pointer_button_down_on();
    let ink = if near { measured::BONE } else { measured::DIM };
    let at = on.left_center();
    kit.write_in(p, at - vec2(0.0, 11.0), track.left() - at.x - 10.0, &words, BODY, ink, Weight::Regular);
    // Numbers with a name of their own, such as the kinds of quality.
    let named = format!("{}.{}", range.unit, new as i64);
    let number = if kit.words.knows(&named) {
        kit.say(&named)
    } else {
        kit.words.with(range.unit, &[("n", &kit.words.number(new, 0))])
    };
    kit.write(p, on.right_center(), Align2::RIGHT_CENTER, &number, BODY, HEAD, Weight::Bold);
    let part = (((new - range.low) / (range.high - range.low)) as f32).clamp(0.0, 1.0);
    fine::lever(p, rail, part, 1.0, near);
    kit.speak(&r, &words, true);
    if new != old {
        *now = json!(new);
    }
    new != old
}

#[cfg(test)]
mod tests {
    use super::{KEYS, THIRD_PARTY};

    /// Epic's licence gives the words.
    #[test]
    fn the_engine_is_named_as_its_licence_asks() {
        let words: serde_json::Value = serde_json::from_str(include_str!("../../text/settings.json")).unwrap();
        let notice = words["settings.credits.unreal"].as_str().unwrap();
        assert!(notice.starts_with("Factory fighter uses Unreal® Engine. Unreal® is a trademark or registered"));
        assert!(notice.ends_with("Epic Games, Inc. in the United States of America and elsewhere."));
        let copyright = words["settings.credits.unreal_copyright"].as_str().unwrap();
        assert!(copyright.starts_with("Unreal® Engine, Copyright 1998 – 20"));
        assert!(copyright.ends_with(", Epic Games, Inc. All rights reserved."));
        for needed in ["egui ", "rustls ", "Licence: MIT", "Licence: Apache-2.0", "zstd"] {
            assert!(THIRD_PARTY.contains(needed), "{needed} is missing: run tools/credits/third_party.py");
        }
    }

    /// An action of the engine that has no row can't be given another key, and it still moves
    /// when another action takes its key.
    #[test]
    fn every_action_of_the_engine_has_its_row() {
        let engine = include_str!("../../../../unreal/Source/FFPlayer/Private/FFKeys.cpp");
        let words = include_str!("../../text/settings.json");
        let actions: Vec<&str> = engine
            .lines()
            .filter_map(|line| line.trim().strip_prefix("{TEXT(\"")?.split_once("\"), EKeys::"))
            .map(|(name, _)| name)
            .collect();
        assert!(actions.len() > 20, "the list in FFKeys.cpp isn't read any more: {actions:?}");
        for action in actions {
            assert!(KEYS.iter().any(|(_, rows)| rows.contains(&action)), "no row for {action}");
            assert!(words.contains(&format!("\"settings.key.{action}\"")), "no words for {action}");
        }
    }

    /// Two actions on one key would both happen.
    #[test]
    fn no_key_does_two_things() {
        let engine = include_str!("../../../../unreal/Source/FFPlayer/Private/FFKeys.cpp");
        let mut keys: Vec<&str> = engine
            .lines()
            .filter_map(|line| line.trim().strip_prefix("{TEXT(\"")?.split_once("\"), EKeys::"))
            .map(|(_, rest)| rest.split([',', '}']).next().unwrap())
            .collect();
        assert!(keys.len() > 20, "the list in FFKeys.cpp isn't read any more: {keys:?}");
        keys.sort_unstable();
        let twice: Vec<_> = keys.windows(2).filter(|two| two[0] == two[1]).map(|two| two[0]).collect();
        assert!(twice.is_empty(), "keys with two actions: {twice:?}");
    }
}
