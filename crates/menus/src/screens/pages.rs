//! Everything that has a key of its own, in one place: for a controller, which has fewer buttons
//! than there are things to do. Holding its View button opens it; see `FFPlayerController.cpp`.

use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Next, Screen, Want};
use egui::{pos2, vec2, Align, Ui};

/// The actions of `FFKeys.cpp` that stand here, row by row. Their words are those of the settings.
pub const ALL: [&str; 18] = [
    "craft",
    "planner",
    "overview",
    "stage",
    "contract",
    "blueprints",
    "health",
    "team",
    "raid",
    "help",
    "chat",
    "ping",
    "gestures",
    "eat",
    "call_horse",
    "use_skill",
    "go_home",
    "photo",
];
const COLUMNS: usize = 4;

/// What an action leads to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Does {
    Open(Screen),
    Point,
    Eat,
    /// The engine carries it out, as its key would.
    Engine,
}

pub fn does(action: &str) -> Does {
    match action {
        "ping" => Does::Point,
        "eat" => Does::Eat,
        "call_horse" | "use_skill" | "go_home" | "photo" => Does::Engine,
        "help" => Does::Open(Screen::Notebook),
        page => Screen::named(page, 0).map_or(Does::Engine, Does::Open),
    }
}

/// The action that was pressed, or what else happens.
pub fn show(ui: &mut Ui, kit: &Kit) -> (Option<&'static str>, Next) {
    let screen = ui.ctx().content_rect();
    let p = ui.painter().clone();
    m::dusk(&p, screen);
    let (wide, high) = (250.0, 62.0);
    let left = screen.left() + margin(screen);
    let top = screen.center().y - high * ALL.len().div_ceil(COLUMNS) as f32 / 2.0;
    let title = kit.say("rail.pages");
    m::words(&p, pos2(left, top - 74.0), Align::Min, &title, m::PLACE, m::BONE, Weight::Title, false);
    let mut pressed = None;
    for (n, action) in ALL.iter().enumerate() {
        let at = pos2(left, top) + vec2((n % COLUMNS) as f32 * wide, (n / COLUMNS) as f32 * high);
        let words = kit.say(&format!("settings.key.{action}"));
        // Long words are set smaller, so that no two run into each other.
        let long = p.layout_no_wrap(words.clone(), Weight::Title.font(m::ITEM), m::BONE).size().x;
        let size = if long > wide - 18.0 { m::SENTENCE - 2.0 } else { m::ITEM };
        if m::word_button(ui, kit, at, &words, size, false, true).clicked() {
            pressed = Some(*action);
        }
    }
    let close = m::leave(ui, kit, pos2(left, screen.bottom() - 66.0), &kit.say("kit.close")).clicked();
    (pressed, if close { Next::Close } else { Next::Stay })
}

/// What the menus do when `action` was pressed, apart from pointing and eating.
pub fn next(action: &'static str) -> Next {
    match does(action) {
        Does::Open(screen) => Next::Open(screen),
        Does::Engine => Next::Want(Want::Act(action)),
        Does::Point | Does::Eat => Next::Close,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::pad;

    /// A controller reaches every page and action of the engine: by a button, or from here.
    #[test]
    fn a_controller_reaches_everything_with_a_key() {
        let engine = include_str!("../../../../unreal/Source/FFPlayer/Private/FFKeys.cpp");
        let player = include_str!("../../../../unreal/Source/FFPlayer/Private/FFPlayerController.cpp");
        let has_button = |action| ["bag", "menu"].contains(&action) || pad::USUAL.iter().any(|(a, _)| *a == action);
        let pages = engine.lines().filter(|l| l.contains("TEXT(\"") && l.matches("TEXT(").count() == 2);
        for line in pages {
            let action = line.split('"').nth(1).unwrap();
            assert!(has_button(action) || ALL.contains(&action), "no way to {action} with a controller");
        }
        for action in ["call_horse", "use_skill", "go_home", "photo"] {
            assert!(ALL.contains(&action), "no way to {action} with a controller");
        }
        for action in ALL {
            assert!(engine.contains(&format!("{{TEXT(\"{action}\")")), "the engine has no action {action}");
            let engine_does = does(action) == Does::Engine;
            assert!(!engine_does || player.contains(&format!("Action == TEXT(\"{action}\")")), "{action} is lost");
        }
        assert!(player.contains("TEXT(\"pages\")"), "no button opens the list");
    }
}
