//! Which pages have a key of their own, and the tabs of pages that belong together. Every page
//! opens alone, without a bar to the others, as [`Kit::window`] lays it out.

use crate::kit::*;
use crate::Screen;
use egui::{Rect, Ui};

pub struct Entry {
    /// The action whose key opens it, as in `FFKeys.cpp`.
    action: &'static str,
    /// The first one opens. More than one are tabs, with these names.
    pages: &'static [(Screen, &'static str)],
}

const fn one(action: &'static str, pages: &'static [(Screen, &'static str)]) -> Entry {
    Entry { action, pages }
}

pub const RAIL: [Entry; 13] = [
    one("bag", &[(Screen::Bag, "")]),
    one("craft", &[(Screen::Craft, "")]),
    one(
        "health",
        &[
            (Screen::Health, "rail.health"),
            (Screen::Gear, "rail.gear"),
            (Screen::Tools, "rail.tools"),
            (Screen::Skills, "rail.skills"),
            (Screen::Trades, "rail.trades"),
            (Screen::Character, "rail.look"),
        ],
    ),
    one("build_menu", &[(Screen::Build, "")]),
    one("planner", &[(Screen::Planner, "")]),
    one("blueprints", &[(Screen::Blueprints, "")]),
    one("map", &[(Screen::Map, "")]),
    one(
        "stage",
        &[
            (Screen::Stage, "rail.unlocks"),
            (Screen::Guild, "rail.guilds"),
            (Screen::Clocks, "rail.clocks"),
            (Screen::Contract, "rail.contract"),
        ],
    ),
    one("team", &[(Screen::Team, "rail.here"), (Screen::Friends, "rail.friends"), (Screen::Deals, "rail.deals")]),
    // The report is the other side of the same page.
    one("raid", &[(Screen::Raid, ""), (Screen::RaidReport, "")]),
    one("overview", &[(Screen::Overview, "")]),
    one("help", &[(Screen::Notebook, "")]),
    one("menu", &[(Screen::Settings, "")]),
];

/// The entry that a page belongs to. None: it is about one thing in the world and has no bar.
pub fn entry(of: Screen) -> Option<&'static Entry> {
    RAIL.iter().find(|e| e.pages.iter().any(|(page, _)| *page == of))
}

/// The page that a key of this action leads to, from the page that is open. The key of the open page closes it.
pub fn by_key(action: &str, open: Screen) -> Option<Option<Screen>> {
    let here = entry(open)?;
    if action == "contract" {
        return Some((open != Screen::Contract).then_some(Screen::Contract));
    }
    let to = RAIL.iter().find(|e| e.action == action)?;
    Some((to.action != here.action).then_some(to.pages[0].0))
}

/// The tab to the right or left of this one, around the ends. None: the page has no tabs.
pub fn beside(of: Screen, right: bool) -> Option<Screen> {
    let pages = entry(of).filter(|e| e.pages.iter().all(|(_, name)| !name.is_empty()))?.pages;
    let now = pages.iter().position(|(page, _)| *page == of)?;
    let step = if right { 1 } else { pages.len() - 1 };
    Some(pages[(now + step) % pages.len()].0)
}

/// Draws the tabs of pages that belong together into `top`. Says which other one was pressed.
pub fn show(ui: &mut Ui, kit: &Kit, open: Screen, top: Rect) -> Option<Screen> {
    let here = entry(open)?;
    if here.pages.iter().all(|(_, name)| name.is_empty()) {
        return None;
    }
    let names: Vec<String> = here.pages.iter().map(|(_, name)| kit.say(name)).collect();
    let now = here.pages.iter().position(|(page, _)| *page == open);
    let pressed = kit.tabs(ui, top, &names, now).filter(|n| Some(*n) != now);
    pressed.map(|n| here.pages[n].0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_uses_the_keys_of_the_engine() {
        let engine = include_str!("../../../../unreal/Source/FFPlayer/Private/FFKeys.cpp");
        for e in &RAIL {
            assert!(engine.contains(&format!("{{TEXT(\"{}\")", e.action)), "the engine has no action {}", e.action);
        }
    }

    #[test]
    fn the_shoulder_buttons_turn_the_tabs() {
        assert_eq!(beside(Screen::Health, true), Some(Screen::Gear));
        assert_eq!(beside(Screen::Health, false), Some(Screen::Character));
        assert_eq!(beside(Screen::Team, true), Some(Screen::Friends));
        assert_eq!(beside(Screen::Map, true), None);
        assert_eq!(beside(Screen::Raid, true), None);
    }

    #[test]
    fn a_key_opens_its_page_and_closes_it_again() {
        assert_eq!(by_key("map", Screen::Bag), Some(Some(Screen::Map)));
        assert_eq!(by_key("map", Screen::Map), Some(None));
        assert_eq!(by_key("stage", Screen::Guild), Some(None));
        assert_eq!(by_key("contract", Screen::Guild), Some(Some(Screen::Contract)));
        assert_eq!(by_key("jump", Screen::Map), None);
        assert_eq!(by_key("map", Screen::Machine(1)), None);
    }
}
