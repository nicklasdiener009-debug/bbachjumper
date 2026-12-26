//! What a controller changes on the screens: its buttons are written where the keys stood, a line
//! says what they do on a page, and letters to point at stand in for the keyboard. Which button does
//! what in the world is fixed, in `FFPlayerController.cpp`; this is what is written on them.

use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::screens::pages;
use egui::{pos2, vec2, Align2, Context, Id, Rect, Sense, Ui};
use std::collections::BTreeMap;

/// The actions of `FFKeys.cpp` that have a button of their own.
pub const BUTTONS: [(&str, &str); 15] = [
    ("move_forward", "Left stick"),
    ("jump", "A"),
    ("sprint", "L3"),
    ("crouch", "R3"),
    ("interact", "X"),
    ("weapon", "Y"),
    ("build_place", "RT"),
    ("build_cancel", "LT"),
    ("build_rotate", "RB"),
    ("build_remove", "LB"),
    ("build_menu", "D-pad up"),
    ("map", "D-pad down"),
    ("bag", "View"),
    ("menu", "Menu"),
    ("build_pick", "R3"),
];

/// The keys as they are written while a controller is in use. What has no button keeps its key:
/// only the keyboard does it.
pub fn labels(keys: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut all = keys.clone();
    for (action, button) in BUTTONS {
        all.insert(action.to_owned(), button.to_owned());
    }
    // One stick walks all four ways.
    for action in ["move_left", "move_back", "move_right"] {
        all.insert(action.to_owned(), String::new());
    }
    for action in pages::ALL {
        all.insert(action.to_owned(), "hold View".to_owned());
    }
    all
}

/// The line at the foot of an open page: what the buttons do here.
pub fn prompts(ui: &Ui, kit: &Kit, tabs: bool, typing: bool) {
    let mut says = vec!["pad.press", "pad.back", "pad.scroll", "pad.other"];
    if tabs {
        says.push("pad.tabs");
    }
    if typing {
        says.push("pad.letters");
    }
    let words: Vec<String> = says.iter().map(|k| kit.say(k)).collect();
    let layer = egui::LayerId::new(egui::Order::Foreground, Id::unique("prompts"));
    let p = ui.ctx().layer_painter(layer);
    let at = ui.ctx().content_rect().right_bottom() - vec2(24.0, 4.0);
    kit.write(&p, at, Align2::RIGHT_BOTTOM, &words.join("   "), m::LEAST, m::FAINT, Weight::Regular);
}

const ROWS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl'", "zxcvbnm-.#"];
const KEY: f32 = 46.0;

/// What was pressed on the letters.
#[derive(Debug, PartialEq, Eq)]
pub enum Typed {
    Letter(char),
    Rubout,
    Done,
}

#[derive(Default)]
pub struct Letters {
    /// The field that is written in while the letters are up.
    pub field: Option<Id>,
    big: bool,
}

/// The field that has the keyboard now, if it is one to write in.
pub fn focused_field(ctx: &Context) -> Option<Id> {
    let id = ctx.memory(|m| m.focused())?;
    egui::text_edit::TextEditState::load(ctx, id).map(|_| id)
}

impl Letters {
    pub fn show(&mut self, ctx: &Context, kit: &Kit) -> Option<Typed> {
        let field = self.field?;
        let screen = ctx.content_rect();
        let size = vec2(10.0 * KEY + 24.0, 5.0 * KEY + 24.0);
        // Never over the field it writes in.
        let low = ctx.read_response(field).is_none_or(|r| r.rect.center().y < screen.center().y);
        let top = if low { screen.bottom() - size.y - 28.0 } else { screen.top() + 28.0 };
        let on = Rect::from_min_size(pos2(screen.center().x - size.x / 2.0, top), size);
        let mut typed = None;
        egui::Area::new(Id::unique("letters")).order(egui::Order::Foreground).fixed_pos(on.min).show(ctx, |ui| {
            ui.allocate_exact_size(size, Sense::click());
            ui.painter().rect_filled(on, 0.0, m::shade(0.96));
            let key = |ui: &mut Ui, words: &str, x: f32, y: usize, wide: f32| {
                let at = on.min + vec2(12.0 + x * KEY, 12.0 + y as f32 * KEY);
                let place = Rect::from_min_size(at, vec2(wide * KEY - 4.0, KEY - 4.0));
                kit.button_at(ui, place, words, Kind::Plain, true).clicked()
            };
            for (y, row) in ROWS.iter().enumerate() {
                for (x, c) in row.chars().enumerate() {
                    let c = if self.big { c.to_ascii_uppercase() } else { c };
                    if key(ui, &c.to_string(), x as f32, y, 1.0) {
                        typed = Some(Typed::Letter(c));
                    }
                }
            }
            if key(ui, &kit.say("pad.capitals"), 0.0, 4, 2.0) {
                self.big = !self.big;
            }
            if key(ui, &kit.say("pad.space"), 2.0, 4, 4.0) {
                typed = Some(Typed::Letter(' '));
            }
            if key(ui, &kit.say("pad.rubout"), 6.0, 4, 2.0) {
                typed = Some(Typed::Rubout);
            }
            if key(ui, &kit.say("pad.done"), 8.0, 4, 2.0) {
                typed = Some(Typed::Done);
            }
        });
        typed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is written here is what the engine does with these buttons.
    #[test]
    fn the_engine_has_an_action_for_every_button_named() {
        let engine = include_str!("../../../../unreal/Source/FFPlayer/Private/FFKeys.cpp");
        for (action, _) in BUTTONS {
            assert!(engine.contains(&format!("{{TEXT(\"{action}\")")), "the engine has no action {action}");
        }
        let player = include_str!("../../../../unreal/Source/FFPlayer/Private/FFPlayerController.cpp");
        for button in ["Top", "Bottom", "Left", "Right"] {
            assert!(player.contains(&format!("Gamepad_FaceButton_{button}")));
        }
        assert!(player.contains("Key(EKeys::Gamepad_FaceButton_Left, FF_KEY_USE)"), "X no longer uses");
    }

    #[test]
    fn buttons_stand_where_keys_stood() {
        let keys = BTreeMap::from([("interact".to_owned(), "E".to_owned()), ("talk".to_owned(), "T".to_owned())]);
        let pad = labels(&keys);
        assert_eq!((pad["interact"].as_str(), pad["planner"].as_str(), pad["talk"].as_str()), ("X", "hold View", "T"));
    }
}
