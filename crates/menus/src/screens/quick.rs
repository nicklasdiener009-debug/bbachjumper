//! The quick slots: what the number keys and the wheel take in hand. Always at the foot during play, and under the bag,
//! the crafting and the build menu, where things are dragged onto them. The engine keeps them; the server decides what
//! is really held.

use super::{actions, hud::icon_of};
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Door, Play};
use egui::{pos2, vec2, Align, Color32, DragAndDrop, Id, Painter, Pos2, Rect, Response, Sense, Ui, Vec2};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const SLOT: f32 = 58.8;
/// From the lower edge of the screen to the line.
pub const FOOT: f32 = 68.0;
/// What a window over the game leaves free at the foot.
pub const ROOM: f32 = 140.0;
/// The kind of a slot that holds goods from the bag; the other kinds are those of `Want::Hold`.
pub const ITEM: &str = "item";

/// What hangs on the pointer: its kind and id, and the slot it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub kind: String,
    pub id: String,
    pub from: Option<usize>,
}

impl Thing {
    pub fn new(kind: &str, id: &str) -> Self {
        Self { kind: kind.to_owned(), id: id.to_owned(), from: None }
    }
}

/// What the player did with the slots: this one holds that from now on, or nothing.
pub type Put = (usize, Option<Thing>);

/// Which things of the slots are in the hand or gone, as last heard.
#[derive(Default)]
pub struct Quick {
    pub armed: bool,
    tool: String,
    weapon: String,
    have: BTreeSet<String>,
    /// Everything that is held as a weapon.
    weapons: BTreeSet<String>,
}

/// Whether the hand can hold it.
pub fn handy(kit: &Kit, gear: &Value, item: &str) -> bool {
    kit.words.category(item) == "tool" || actions::wear(gear, item).is_some_and(|(place, _)| place == 0)
}

fn place(screen: Rect, count: usize) -> Rect {
    let long = count as f32 * SLOT;
    let line = screen.bottom() - FOOT;
    Rect::from_min_max(
        pos2(screen.center().x - long / 2.0, line - 66.0),
        pos2(screen.center().x + long / 2.0, line + 26.0),
    )
}

fn slot(all: Rect, n: usize) -> Rect {
    Rect::from_min_size(all.min + vec2(n as f32 * SLOT, 0.0), vec2(SLOT, all.height()))
}

/// Lets `r` be dragged as `thing`, whose picture then hangs on the pointer.
pub fn drags(ui: &Ui, kit: &Kit, r: &Response, thing: impl FnOnce() -> Thing, picture: &str) {
    if r.drag_started() {
        DragAndDrop::set_payload(ui.ctx(), thing());
    }
    if let Some(at) = r.interact_pointer_pos().filter(|_| r.dragged()) {
        let layer = egui::LayerId::new(egui::Order::Tooltip, Id::unique("dragged"));
        kit.draw_icon(
            &ui.ctx().layer_painter(layer),
            picture,
            Rect::from_center_size(at, Vec2::splat(52.0)),
            Color32::WHITE,
        );
    }
}

impl Quick {
    /// `open`: a window is open from which things are laid there.
    pub fn refresh(&mut self, door: &dyn Door, play: &Play, open: bool) {
        // With only buildings there nothing has to be asked.
        if !open && !play.slots.iter().any(|(kind, _)| kind == ITEM) {
            return;
        }
        let bag = door.ask(&json!({"ask": "bag"}));
        let gear = door.ask(&json!({"ask": "gear"}));
        self.tool = text_of(&bag["tool"]).to_owned();
        self.weapon = actions::worn(&gear, 0).unwrap_or_default().to_owned();
        let own = list(&gear["armory"]).iter().filter(|a| num(&a["own"]) > 0.0);
        let weapons = list(&gear["armory"]).iter().filter(|a| a["sets"] == 0);
        self.weapons = weapons.map(|a| text_of(&a["item"]).to_owned()).collect();
        self.have = list(&bag["stacks"]).iter().chain(own).map(|s| text_of(&s["item"]).to_owned()).collect();
    }

    /// Only what one can hold, and what can be built.
    pub fn fits(&self, kit: &Kit, thing: &Thing) -> bool {
        match thing.kind.as_str() {
            ITEM => kit.words.category(&thing.id) == "tool" || self.weapons.contains(&thing.id),
            // What the engine takes in hand by a number.
            kind => matches!(kind, "machine" | "structure" | "line" | "junction"),
        }
    }

    fn holds(&self, play: &Play, kind: &str, id: &str) -> bool {
        if kind != ITEM {
            return !kind.is_empty() && play.held.0 == kind && play.held.1 == id;
        }
        play.held.0.is_empty() && !id.is_empty() && if self.armed { self.weapon == id } else { self.tool == id }
    }

    /// The line with one place for each number, the held one in chalk. `over`: the place that would take what hangs on
    /// the pointer.
    pub fn paint(&self, p: &Painter, kit: &Kit, play: &Play, screen: Rect, over: Option<usize>) {
        let all = place(screen, play.slots.len());
        let line = screen.bottom() - FOOT;
        m::rule(p, pos2(all.left(), line), all.width(), play.slots.len(), -6.0, 0.8, true);
        for (i, (kind, id)) in play.slots.iter().enumerate() {
            let x = all.left() + i as f32 * SLOT;
            let held = self.holds(play, kind, id);
            if !id.is_empty() {
                let side = if held { 62.0 } else { 52.0 };
                let lift = if held { 5.0 } else { 3.0 };
                let on = Rect::from_min_size(pos2(x + (SLOT - side) / 2.0, line - side - lift), Vec2::splat(side));
                if kind == ITEM && !self.have.contains(id) {
                    kit.draw_icon(p, &icon_of(kind, id), on, Color32::from_white_alpha(80));
                } else {
                    m::lit(kit, p, &icon_of(kind, id), on, 40);
                }
            }
            let number = ((i + 1) % 10).to_string();
            let at = pos2(x + SLOT / 2.0, line + 8.0);
            let colour = if held { m::BONE } else { m::FAINT };
            m::words(p, at, Align::Center, &number, m::LEAST, colour, Weight::Medium, true);
            let ends = (pos2(x + 1.0, line), pos2(x + SLOT - 1.0, line));
            if held {
                m::chalk(kit, p, ends.0, ends.1, m::STROKE, 1.0);
            } else if over == Some(i) {
                m::line(p, ends.0, ends.1, 3.0, m::BONE, true);
            }
        }
    }

    /// The name over the held one, during play.
    pub fn name(&self, p: &Painter, kit: &Kit, play: &Play, screen: Rect) {
        let held = play.slots.iter().position(|(kind, id)| self.holds(play, kind, id));
        let Some(i) = held else { return };
        let (kind, id) = &play.slots[i];
        let (x, line) = (place(screen, play.slots.len()).left() + i as f32 * SLOT, screen.bottom() - FOOT);
        m::pool(kit, p, pos2(x + SLOT / 2.0, line - 88.0), vec2(150.0, 36.0), 0.6);
        let at = pos2(x + 2.0, line - 100.0);
        m::words(p, at, Align::Min, &name_of(kit, kind, id), 22.0, m::BONE, Weight::Fell, true);
    }

    /// The same under an open window: things are laid into the places, moved, and dragged or right-clicked out again.
    pub fn show(&self, ui: &mut Ui, kit: &Kit, play: &Play) -> Vec<Put> {
        let screen = ui.ctx().content_rect();
        let all = place(screen, play.slots.len());
        let b = screen.bottom();
        m::fade_down(ui.painter(), screen, &[(b - 200.0, 0.0), (b - 90.0, 0.6), (b, 0.8)]);
        let mut put = vec![];
        let mut dragged = None;
        for (i, (kind, id)) in play.slots.iter().enumerate() {
            let r = ui.interact(slot(all, i), Id::unique(("quick", i)), Sense::click_and_drag());
            kit.speak(&r, &format!("quick {}", (i + 1) % 10), true);
            if id.is_empty() {
                continue;
            }
            drags(ui, kit, &r, || Thing { from: Some(i), ..Thing::new(kind, id) }, &icon_of(kind, id));
            if r.secondary_clicked() {
                put.push((i, None));
            }
            dragged = dragged.or(r.drag_stopped().then_some(i));
            kit.tip(r, &name_of(kit, kind, id));
        }
        let at = ui.input(|i| i.pointer.latest_pos());
        let thing = DragAndDrop::payload::<Thing>(ui.ctx());
        let over =
            at.filter(|_| thing.is_some()).and_then(|at| (0..play.slots.len()).find(|i| slot(all, *i).contains(at)));
        self.paint(ui.painter(), kit, play, screen, over);
        if let (Some(thing), true) = (thing, ui.input(|i| i.pointer.primary_released())) {
            match (over, thing.from) {
                (Some(to), Some(from)) if to != from => {
                    let (kind, id) = &play.slots[to];
                    put.push((from, (!id.is_empty()).then(|| Thing::new(kind, id))));
                    put.push((to, Some(Thing::clone(&thing))));
                }
                (Some(to), None) => put.push((to, Some(Thing::clone(&thing)))),
                // Dragged off the line: the place is free again.
                (None, Some(from)) if dragged == Some(from) => put.push((from, None)),
                _ => {}
            }
        }
        put
    }
}

/// Whether something let go of here falls onto the slots.
pub fn takes(screen: Rect, at: Pos2) -> bool {
    at.y > screen.bottom() - ROOM
}

fn name_of(kit: &Kit, kind: &str, id: &str) -> String {
    let what = match kind {
        ITEM => "item",
        "structure" => "structure",
        "line" | "junction" | "vehicle" | "transport" => "transport",
        _ => "machine",
    };
    kit.words.name(what, id)
}

/// What the key of a slot with goods wishes for: the weapon drawn or put away, or the tool in the hand.
pub fn wish(item: &str, gear: &Value, armed: bool) -> Value {
    match actions::wear(gear, item) {
        Some((0, _)) if actions::worn(gear, 0) == Some(item) => {
            if armed {
                json!({"do": "sheathe"})
            } else {
                json!({"do": "take_weapon"})
            }
        }
        Some((0, worn)) => json!({"do": "take_weapon", "gear": worn}),
        _ => json!({"do": "hold_tool", "item": item}),
    }
}
