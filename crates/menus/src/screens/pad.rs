//! What a controller changes on the screens: its buttons are written where the keys stood, a line
//! says what they do on a page, and letters to point at stand in for the keyboard. Which button does
//! which action can be changed in the settings; the engine keeps it and carries it out, see `FFKeys.cpp`.

use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::screens::pages;
use egui::{pos2, vec2, Align2, Context, Id, Rect, Sense, Ui};
use std::collections::BTreeMap;

/// Held with a button, it does its other thing. Never an action itself.
pub const MODIFIER: &str = "Gamepad_FaceButton_Right";
/// Stands before the button of an action that needs the modifier held.
pub const HOLD: &str = "Hold+";
/// Opens a list of bindings, and before the name of the action that waits for its button.
pub const ROW: &str = "pad:";

/// The actions that have a button of their own, with the usual one, as in `FFKeys.cpp`.
pub const USUAL: [(&str, &str); 22] = [
    ("jump", "Gamepad_FaceButton_Bottom"),
    ("sprint", "Gamepad_LeftThumbstick"),
    ("crouch", "Gamepad_RightThumbstick"),
    ("interact", "Gamepad_FaceButton_Left"),
    ("weapon", "Gamepad_FaceButton_Top"),
    ("build_place", "Gamepad_RightTrigger"),
    ("build_cancel", "Gamepad_LeftTrigger"),
    ("build_rotate", "Gamepad_RightShoulder"),
    ("build_remove", "Gamepad_LeftShoulder"),
    ("build_menu", "Gamepad_DPad_Up"),
    ("map", "Gamepad_DPad_Down"),
    ("talk", "Hold+Gamepad_LeftThumbstick"),
    ("build_pick", "Hold+Gamepad_RightThumbstick"),
    ("build_grid", "Hold+Gamepad_LeftTrigger"),
    ("build_lock", "Hold+Gamepad_RightTrigger"),
    ("build_raise", "Hold+Gamepad_DPad_Up"),
    ("build_lower", "Hold+Gamepad_DPad_Down"),
    ("build_copy", "Hold+Gamepad_DPad_Left"),
    ("build_many", "Hold+Gamepad_DPad_Right"),
    ("build_undo", "Hold+Gamepad_LeftShoulder"),
    ("build_redo", "Hold+Gamepad_RightShoulder"),
    ("grow", "Hold+Gamepad_FaceButton_Left"),
];

pub fn usual() -> BTreeMap<String, String> {
    USUAL.iter().map(|(action, button)| ((*action).to_owned(), (*button).to_owned())).collect()
}

/// What is written for a button, by the engine's name for it. None: it can't be given to an action.
fn name(button: &str) -> Option<&'static str> {
    Some(match button.strip_prefix("Gamepad_")? {
        "FaceButton_Bottom" => "A",
        "FaceButton_Right" => "B",
        "FaceButton_Left" => "X",
        "FaceButton_Top" => "Y",
        "LeftShoulder" => "LB",
        "RightShoulder" => "RB",
        "LeftTrigger" => "LT",
        "RightTrigger" => "RT",
        "LeftThumbstick" => "L3",
        "RightThumbstick" => "R3",
        "DPad_Up" => "D-pad up",
        "DPad_Down" => "D-pad down",
        "DPad_Left" => "D-pad left",
        "DPad_Right" => "D-pad right",
        _ => return None,
    })
}

/// What is written for a binding, such as "B+LB".
pub fn written(binding: &str) -> String {
    match binding.strip_prefix(HOLD) {
        Some(button) => format!("{}+{}", name(MODIFIER).unwrap_or_default(), name(button).unwrap_or_default()),
        None => name(binding).unwrap_or_default().to_owned(),
    }
}

/// Whether a button may be given to an action. Alone, left and right of the pad choose the thing in hand.
pub fn may_have(button: &str, held: bool) -> bool {
    let slots = ["Gamepad_DPad_Left", "Gamepad_DPad_Right"];
    button != MODIFIER && name(button).is_some() && (held || !slots.contains(&button))
}

/// The keys as they are written while a controller is in use. What has no button keeps its key:
/// only the keyboard does it.
pub fn labels(keys: &BTreeMap<String, String>, buttons: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let mut all = keys.clone();
    for action in pages::ALL {
        all.insert(action.to_owned(), "hold View".to_owned());
    }
    for (action, binding) in buttons {
        all.insert(action.clone(), written(binding));
    }
    // One stick walks all four ways.
    for (action, button) in [("move_forward", "Left stick"), ("bag", "View"), ("menu", "Menu")] {
        all.insert(action.to_owned(), button.to_owned());
    }
    for action in ["move_left", "move_back", "move_right"] {
        all.insert(action.to_owned(), String::new());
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
    fn the_engine_has_the_same_usual_buttons() {
        let engine = include_str!("../../../../unreal/Source/FFPlayer/Private/FFKeys.cpp");
        let theirs: BTreeMap<String, String> = engine
            .lines()
            .filter_map(|line| {
                let line = line.trim();
                let (how, rest) = line.split_once("(TEXT(\"")?;
                let held = match how {
                    "PadPlain" => "",
                    "PadHeld" => HOLD,
                    _ => return None,
                };
                let (action, button) = rest.split_once("\"), EKeys::")?;
                Some((action.to_owned(), format!("{held}{}", button.split_once(')')?.0)))
            })
            .collect();
        assert_eq!(theirs, usual());
        for (action, binding) in USUAL {
            assert!(engine.contains(&format!("{{TEXT(\"{action}\")")), "the engine has no action {action}");
            let button = binding.trim_start_matches(HOLD);
            assert!(may_have(button, binding != button), "{action}");
        }
        let mut all: Vec<&str> = USUAL.iter().map(|(_, b)| *b).collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), USUAL.len(), "one button does two things");
    }

    #[test]
    fn buttons_stand_where_keys_stood() {
        let keys =
            BTreeMap::from([("interact".to_owned(), "E".to_owned()), ("camera_motion".to_owned(), "C".to_owned())]);
        let pad = labels(&keys, &usual());
        assert_eq!(
            (pad["interact"].as_str(), pad["planner"].as_str(), pad["build_undo"].as_str()),
            ("X", "hold View", "B+LB")
        );
        assert_eq!(pad["camera_motion"], "C");
    }
}
