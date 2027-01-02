//! What can be done with a thing in the bag: a short list beside it, and everything that is made
//! from it. Every entry sends a command that there is already, or leads to another screen.

use super::quick::handy;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use egui::{pos2, vec2, Id, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

const WIDE: f32 = 250.0;
const ROW: f32 = 30.0;
const HEAD: f32 = 34.0;
/// So many of the recipes that take a thing stand in its list; the rest are in "what it makes".
const MOST_MAKES: usize = 4;

/// The list that is open, beside the place `by`.
pub struct Actions {
    pub item: String,
    /// How many are in the stack that was pressed.
    stack: u64,
    by: Rect,
    /// Just opened: the first entry takes the keyboard.
    fresh: bool,
}

/// One entry of the list.
pub enum Act {
    Make(String),
    Eat,
    /// What shall be held and worn from now on, as the command takes it.
    Wear(Vec<u64>),
    Treat,
    Build,
    /// Factory armour of one of the further places goes on from the bag.
    Don,
    /// On the first free quick slot.
    Quick,
    Uses,
    Pocket(u64),
    Drop(u64),
    /// So many off the pressed stack, which has so many.
    Split(u64, u64),
    /// A favourite, locked or neither, as the command takes it.
    Keep(&'static str),
}

/// What the list is put together from, as the core answered.
pub struct About<'a> {
    pub by_hand: &'a [Value],
    pub fare: &'a Value,
    /// What makes a tall player small, or empty where that can't be done now.
    pub bite: &'a str,
    pub gear: &'a Value,
    pub build: &'a Value,
    /// How much of the thing is carried.
    pub have: u64,
    /// Whether there is a free slot.
    pub room: bool,
    /// The player is on an expedition.
    pub trip: bool,
    /// "favourite", "locked" or empty.
    pub mark: &'a str,
}

/// Where gear is worn that is put on from `item`, and all that is worn then, as the command takes it.
pub fn wear(gear: &Value, item: &str) -> Option<(usize, Vec<u64>)> {
    let one = list(&gear["armory"]).iter().find(|a| a["item"] == item)?;
    let place = num(&one["sets"]) as usize;
    let mut worn: Vec<u64> = list(&gear["gear"]).iter().map(|g| g.as_u64().unwrap_or(0)).collect();
    if place >= worn.len() || worn.len() != 5 {
        return None;
    }
    worn[place] = num(&one["choice"]) as u64;
    // A weapon as it comes: the core fits the parts of the own piece.
    if place == 0 {
        worn[4] = 0;
    }
    Some((place, worn))
}

/// `item` is armour of a further place, which goes on by its name and not by the code of gear.
pub fn dons(gear: &Value, item: &str) -> bool {
    list(&gear["further"]).iter().any(|a| a["item"] == item && num(&a["bag"]) > 0.0)
}

/// The goods that the own piece worn at this place counts as; none for bare hands and plain clothes.
pub fn worn(gear: &Value, place: usize) -> Option<&str> {
    let now = gear["gear"][place].as_u64()?;
    // A smithed weapon has one bit more, smithed armour its parts above its make.
    let now = if place == 0 { now & 0x7f } else { now & 3 };
    let of = |a: &&Value| a["sets"] == place as u64 && a["choice"] == now && num(&a["own"]) > 0.0;
    list(&gear["armory"]).iter().find(of).map(|a| text_of(&a["item"]))
}

/// The entries for `item`, with their words.
fn entries(kit: &Kit, item: &str, stack: u64, about: &About) -> Vec<(String, Act)> {
    let w = &kit.words;
    let mut all = vec![];
    // Out there nobody makes, eats or builds.
    if !about.trip {
        let takes = |r: &&Value| list(&r["inputs"]).iter().any(|i| i["item"] == item);
        let mut makes: Vec<&Value> = about.by_hand.iter().filter(takes).collect();
        makes.sort_by_key(|r| num(&r["times"]) < 1.0);
        for r in makes.into_iter().take(MOST_MAKES) {
            let id = text_of(&r["recipe"]);
            all.push((w.with("bag.act.make", &[("name", &w.name("recipe", id))]), Act::Make(id.to_owned())));
        }
        if let Some(fare) = list(about.fare).iter().find(|f| f["item"] == item) {
            let key = if yes(&fare["drink"]) { "trades.drink" } else { "trades.eat" };
            all.push((kit.say(key), Act::Eat));
        }
        if item == about.bite {
            all.push((kit.say("trades.eat"), Act::Eat));
        }
        if w.category(item) == "treatment" {
            all.push((kit.say("bag.act.treat"), Act::Treat));
        }
    }
    if let Some((place, worn)) = wear(about.gear, item) {
        let key = if place == 0 { "bag.act.hold" } else { "bag.act.wear" };
        all.push((kit.say(key), Act::Wear(worn)));
    }
    if dons(about.gear, item) {
        all.push((kit.say("bag.act.wear"), Act::Don));
    }
    if handy(kit, about.gear, item) || item == about.bite {
        all.push((kit.say("bag.act.quick"), Act::Quick));
    }
    let built_of = |e: &Value| e["locked_by"] == "" && list(&e["cost"]).iter().any(|c| c["item"] == item);
    let builds = list(&about.build["groups"]).iter().any(|g| list(&g["entries"]).iter().any(built_of));
    if builds && !about.trip {
        all.push((kit.say("bag.act.build"), Act::Build));
    }
    all.push((kit.say("bag.act.uses"), Act::Uses));
    let have = about.have;
    let mut amounts = vec![("one", 1), ("half", have.div_ceil(2)), ("all", have)];
    amounts.dedup_by_key(|a| a.1);
    if about.trip {
        for (which, n) in [("one", 1), ("all", have)].into_iter().take(if have > 1 { 2 } else { 1 }) {
            all.push((kit.say(&format!("bag.act.pocket_{which}")), Act::Pocket(n)));
        }
    }
    if stack > 1 && about.room {
        let mut parts = vec![("half", stack / 2), ("one", 1)];
        parts.dedup_by_key(|a| a.1);
        for (which, n) in parts {
            all.push((kit.say(&format!("bag.act.split_{which}")), Act::Split(n, stack)));
        }
    }
    let favourite = about.mark == "favourite";
    let (key, mark) = if favourite { ("bag.act.unfavourite", "") } else { ("bag.act.favourite", "favourite") };
    all.push((kit.say(key), Act::Keep(mark)));
    let locked = about.mark == "locked";
    let (key, mark) = if locked { ("bag.act.unlock", "") } else { ("bag.act.lock", "locked") };
    all.push((kit.say(key), Act::Keep(mark)));
    // A locked thing stays where it is.
    for (which, n) in amounts.into_iter().filter(|_| !locked) {
        all.push((kit.say(&format!("bag.act.drop_{which}")), Act::Drop(n)));
    }
    all
}

impl Actions {
    pub fn open(item: &str, stack: u64, by: Rect) -> Self {
        Self { item: item.to_owned(), stack, by, fresh: true }
    }

    /// Draws the list over the screen. What was chosen, and whether it stays open.
    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, about: &About) -> (Option<Act>, bool) {
        let all = entries(kit, &self.item, self.stack, about);
        let screen = ui.ctx().content_rect();
        let size = vec2(WIDE, HEAD + all.len() as f32 * ROW + 10.0);
        let at = pos2(
            (self.by.right() + 4.0).min(screen.right() - size.x - 8.0),
            self.by.top().min(screen.bottom() - size.y - 8.0).max(8.0),
        );
        let on = Rect::from_min_size(at, size);
        // Whatever lies under it is out of reach.
        ui.interact(on, Id::unique("actions"), Sense::click_and_drag());
        let p = ui.painter().clone();
        p.rect_filled(on, 0.0, m::shade(0.96));
        m::line(&p, on.left_top(), on.right_top(), 1.0, m::BONE, false);
        let name = kit.words.name("item", &self.item);
        m::fitted(&p, at + vec2(14.0, 8.0), WIDE - 28.0, &name, m::ITEM, m::FAINT, Weight::Title);
        let mut chosen = None;
        for (n, (words, act)) in all.into_iter().enumerate() {
            let at = at + vec2(14.0, HEAD + n as f32 * ROW + 4.0);
            let r = m::word_button(ui, kit, at, &words, m::SENTENCE, false, true);
            if n == 0 && self.fresh {
                r.request_focus();
            }
            if r.clicked() {
                chosen = Some(act);
            }
        }
        self.fresh = false;
        let pressed =
            ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| !on.contains(p)));
        let escape = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let stays = chosen.is_none() && !pressed && !escape;
        (chosen, stays)
    }
}

/// Where a recipe is made, in words.
pub(super) fn made_at(kit: &Kit, r: &Value) -> String {
    let w = &kit.words;
    let at = |key: &str, machine: &str| w.with(key, &[("machine", &w.name("machine", machine))]);
    match (yes(&r["by_hand"]), r["hand_at"].as_str(), list(&r["machines"]).first().and_then(Value::as_str)) {
        (true, Some(bench), _) => at("bag.uses.bench", bench),
        (true, None, _) | (false, _, None) => kit.say("bag.uses.hand"),
        (false, _, Some(machine)) => at("bag.uses.machine", machine),
    }
}

/// Every recipe that the team knows and that takes `item`, in `on`. The one made by hand that was
/// pressed, and whether the player closed the list.
pub fn uses(ui: &mut Ui, kit: &Kit, on: Rect, book: &Value) -> (Option<String>, bool) {
    let p = ui.painter().clone();
    let close = m::word_button(ui, kit, on.left_top(), &kit.say("bag.uses.close"), m::SENTENCE, false, true).clicked();
    let room = Rect::from_min_max(on.min + vec2(0.0, 34.0), on.max);
    let mut known: Vec<&Value> = list(&book["used"]).iter().filter(|r| !yes(&r["locked"])).collect();
    known.sort_by_key(|r| !yes(&r["by_hand"]));
    if known.is_empty() && book["used"].is_array() {
        let words = kit.say("bag.uses.none");
        m::wrapped(&p, room.min, room.width(), &words, m::SENTENCE, m::DIM, Weight::Medium, false);
    }
    let mut chosen = None;
    inside(ui, room, "uses", |ui| {
        ui.set_clip_rect(room);
        egui::ScrollArea::vertical().id_salt("uses").auto_shrink([false, false]).show(ui, |ui| {
            for r in known {
                let id = text_of(&r["recipe"]);
                let hand = yes(&r["by_hand"]);
                let (row, _) = ui.allocate_exact_size(vec2(room.width(), 46.0), Sense::hover());
                let sense = if hand { Sense::click() } else { Sense::hover() };
                let press = ui.interact(row, ui.scope_id().with(id), sense);
                let picture = Rect::from_center_size(pos2(row.left() + 18.0, row.center().y), Vec2::splat(34.0));
                let p = ui.painter();
                let made = text_of(&r["outputs"][0]["item"]);
                kit.draw_icon(p, &format!("item.{made}"), picture, egui::Color32::WHITE);
                let name = kit.words.name("recipe", id);
                let at = pos2(row.left() + 46.0, row.top() + 3.0);
                let colour = if hand { m::BONE } else { m::DIM };
                let words = m::fitted(p, at, room.width() - 50.0, &name, m::ITEM, colour, Weight::Title);
                let at = pos2(at.x, row.top() + 27.0);
                let place = made_at(kit, r);
                kit.write_in(p, at, room.width() - 52.0, &place, m::LEAST, m::FAINT, Weight::Medium);
                if hand && (press.hovered() || press.has_focus()) {
                    m::line(p, words.left_bottom(), words.right_bottom(), 1.0, m::BONE, false);
                }
                kit.speak(&press, &format!("{name}: {place}"), hand);
                if press.clicked() {
                    chosen = Some(id.to_owned());
                }
            }
        });
    });
    (chosen, close)
}

/// The wish that an entry sends, for those that are no more than that.
pub fn wish(act: &Act, item: &str) -> Option<Value> {
    Some(match act {
        Act::Eat => json!({"do": "eat", "item": item}),
        Act::Wear(gear) => json!({"do": "equip", "gear": gear}),
        Act::Don => json!({"do": "parts_don", "item": item}),
        Act::Keep(mark) => json!({"do": "keep", "item": item, "mark": mark}),
        Act::Pocket(n) => json!({"do": "pocket", "item": item, "amount": n}),
        Act::Drop(n) => json!({"do": "drop", "item": item, "amount": n}),
        Act::Split(n, stack) => json!({"do": "split", "item": item, "stack": stack, "amount": n}),
        Act::Make(_) | Act::Treat | Act::Build | Act::Quick | Act::Uses => return None,
    })
}
