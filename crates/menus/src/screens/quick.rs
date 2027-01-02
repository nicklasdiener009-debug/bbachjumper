//! The quick slots: what the number keys and the wheel take in hand. Always at the foot during play, and under the bag,
//! the crafting and the build menu, where things are dragged onto them. The engine keeps them; the server decides what
//! is really held.

use super::fight::{BAR_TO, LEFT};
use super::{actions, hud::icon_of};
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Door, Play};
use egui::{pos2, vec2, Align, Color32, DragAndDrop, Id, Painter, Pos2, Rect, Response, Sense, Ui, Vec2};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// How far the places are apart: as wide as the bars of the body at the left leave room.
const SLOT: [f32; 2] = [44.0, 62.0];
/// From the lower edge of the screen to the foot of the pictures.
pub const FOOT: f32 = 48.0;
/// What a window over the game leaves free at the foot.
pub const ROOM: f32 = 140.0;
/// Seconds that the name of what came into the hand stays.
const NAMED: f64 = 1.8;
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
    /// What makes one small, where players have two sizes: no thing for the hand, its number eats it.
    bite: String,
    /// Everything that is held as a weapon.
    weapons: BTreeSet<String>,
}

/// Whether the hand can hold it.
pub fn handy(kit: &Kit, gear: &Value, item: &str) -> bool {
    kit.words.category(item) == "tool" || actions::wear(gear, item).is_some_and(|(place, _)| place == 0)
}

fn place(screen: Rect, count: usize) -> Rect {
    let wide = ((screen.width() - 2.0 * (LEFT + BAR_TO + 22.0)) / count.max(1) as f32).clamp(SLOT[0], SLOT[1]);
    let long = count as f32 * wide;
    let foot = screen.bottom() - FOOT;
    Rect::from_min_max(
        pos2(screen.center().x - long / 2.0, foot - 62.0),
        pos2(screen.center().x + long / 2.0, foot + 36.0),
    )
}

fn slot(all: Rect, n: usize, count: usize) -> Rect {
    let wide = all.width() / count.max(1) as f32;
    Rect::from_min_size(all.min + vec2(n as f32 * wide, 0.0), vec2(wide, all.height()))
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
        self.bite = text_of(&door.ask(&json!({"ask": "body"}))["bite"]["item"]).to_owned();
        self.tool = text_of(&bag["tool"]).to_owned();
        self.weapon = actions::worn(&gear, 0).unwrap_or_default().to_owned();
        let own = list(&gear["armory"]).iter().filter(|a| num(&a["own"]) > 0.0);
        let weapons = list(&gear["armory"]).iter().filter(|a| a["sets"] == 0);
        self.weapons = weapons.map(|a| text_of(&a["item"]).to_owned()).collect();
        self.have = list(&bag["stacks"]).iter().chain(own).map(|s| text_of(&s["item"]).to_owned()).collect();
    }

    /// Only what one can hold, the bite that makes small, and what can be built.
    pub fn fits(&self, kit: &Kit, thing: &Thing) -> bool {
        match thing.kind.as_str() {
            ITEM => {
                let hand = kit.words.category(&thing.id) == "tool" || self.weapons.contains(&thing.id);
                hand || !self.bite.is_empty() && thing.id == self.bite
            }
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

    /// A picture for each number and nothing around it, the held one larger, with light under its number. `over`: the
    /// place that would take what hangs on the pointer.
    pub fn paint(&self, p: &Painter, kit: &Kit, play: &Play, screen: Rect, over: Option<usize>) {
        let count = play.slots.len();
        let all = place(screen, count);
        let foot = screen.bottom() - FOOT;
        for (i, (kind, id)) in play.slots.iter().enumerate() {
            let on = slot(all, i, count);
            let x = on.center().x;
            let held = self.holds(play, kind, id);
            let near = over == Some(i);
            if id.is_empty() {
                p.circle_stroke(pos2(x, foot - 27.0), 2.2, egui::Stroke::new(1.0, m::faded(m::BONE, 0.4)));
            } else {
                let side = (if held { 1.12 } else { 0.9 }) * on.width().min(60.0);
                let middle = pos2(x, foot - 27.0 - if held { 5.0 } else { 0.0 });
                let picture = Rect::from_center_size(middle, Vec2::splat(side));
                if kind == ITEM && !self.have.contains(id) {
                    kit.draw_icon(p, &icon_of(kind, id), picture, Color32::from_white_alpha(80));
                } else {
                    m::lit(kit, p, &icon_of(kind, id), picture, 30);
                }
            }
            let number = ((i + 1) % 10).to_string();
            let colour = if held || near { m::BONE } else { m::FAINT };
            m::words(p, pos2(x, foot + 7.0), Align::Center, &number, m::LEAST + 1.0, colour, Weight::Medium, true);
            if held || near {
                let y = foot + 28.0;
                m::lit_line(p, pos2(x - 12.0, y), pos2(x + 12.0, y), 2.0, 1.0);
            }
        }
    }

    /// The name over the held one, for a moment after it came into the hand.
    pub fn name(&self, p: &Painter, kit: &Kit, play: &Play, screen: Rect) {
        let held = play.slots.iter().position(|(kind, id)| self.holds(play, kind, id));
        let now = p.ctx().input(|i| i.time);
        let last: Option<(usize, f64)> = p.ctx().data(|d| d.get_temp(Id::unique("held slot"))).flatten();
        let Some(i) = held else {
            p.ctx().data_mut(|d| d.insert_temp(Id::unique("held slot"), None::<(usize, f64)>));
            return;
        };
        let since = last.filter(|(slot, _)| *slot == i).map_or(now, |(_, since)| since);
        p.ctx().data_mut(|d| d.insert_temp(Id::unique("held slot"), Some((i, since))));
        let clear = ((NAMED - (now - since)) / 0.4).clamp(0.0, 1.0) as f32;
        if clear <= 0.0 {
            return;
        }
        let mut p = p.clone();
        p.multiply_opacity(clear);
        let (kind, id) = &play.slots[i];
        let at =
            pos2(slot(place(screen, play.slots.len()), i, play.slots.len()).center().x, screen.bottom() - FOOT - 92.0);
        m::pool(kit, &p, at + vec2(0.0, 12.0), vec2(150.0, 36.0), 0.5);
        m::words(&p, at, Align::Center, &name_of(kit, kind, id), 22.0, m::BONE, Weight::Title, true);
    }

    /// The same under an open window: things are laid into the places, moved, and dragged or right-clicked out again.
    pub fn show(&self, ui: &mut Ui, kit: &Kit, play: &Play) -> Vec<Put> {
        let screen = ui.ctx().content_rect();
        let all = place(screen, play.slots.len());
        m::pool(kit, ui.painter(), all.center(), vec2(all.width() * 0.62, 90.0), 0.7);
        let mut put = vec![];
        let mut dragged = None;
        for (i, (kind, id)) in play.slots.iter().enumerate() {
            let r = ui.interact(slot(all, i, play.slots.len()), Id::unique(("quick", i)), Sense::click_and_drag());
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
        let over = at
            .filter(|_| thing.is_some())
            .and_then(|at| (0..play.slots.len()).find(|i| slot(all, *i, play.slots.len()).contains(at)));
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

/// What the key of a slot with goods wishes for: the weapon drawn or put away, the tool in the hand, or the `bite` eaten.
pub fn wish(item: &str, gear: &Value, bite: &Value, armed: bool) -> Value {
    if *bite == item {
        return json!({"do": "eat", "item": item});
    }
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
