//! The bag with what is worn, in a window over the game; or a chest with the bag beside it. Making things has its own
//! window, `craft.rs`.

use super::actions::{self, About, Act, Actions};
use super::quick::{self, Thing, ITEM};
use super::{craft, gear};
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Door, Next};
use egui::{pos2, vec2, Align, Color32, Pos2, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

/// So wide is one place at least; as many stand beside each other as fit.
const STEP: f32 = 80.0;
/// Free at the foot for the quick slots.
const QUICK: f32 = 72.0;
/// How high a line of numbers of the chosen thing is.
const FACT: f32 = 21.0;
/// How large what is worn is drawn, in a column at the right edge.
const WORN: f32 = 72.0;

/// What was last asked for all at once, to say when a part of it stayed behind.
#[derive(Clone, Copy, PartialEq, Eq)]
enum All {
    Taken,
    Stored,
}

#[derive(Default)]
pub struct Bag {
    /// The chest that is open, or none for the bag alone.
    chest_id: Option<u64>,
    bag: Value,
    chest: Value,
    /// The clock and the safe pocket of an expedition, or null at home.
    trip: Value,
    /// What makes a tall player small; empty for who is small, and where nobody is.
    bite: String,
    /// The clockwork spider that can be set down or steered on, or null.
    spider: Value,
    item: String,
    /// What can be eaten and drunk.
    fare: Value,
    /// When the chosen thing was chosen.
    since: f64,
    /// The list of what can be done with a thing.
    actions: Option<Actions>,
    /// Everything that is made from the chosen thing is shown, as the book answered.
    uses: Option<Value>,
    /// What that list needs: weapons and armour, and what can be built.
    gear: Value,
    build: Value,
    all: Option<All>,
    /// Which kind is shown: 0 all, then those of the crafting window. And what is searched for, here or in a chest.
    only: usize,
    search: String,
    /// The chosen thing, if it is held or worn: which one it is, what it is like, what is there now, and where it is
    /// made.
    closer: Option<(String, Value, Value, Value)>,
    /// The cart rounds are shown instead of the yard's load.
    rounds: bool,
    /// The horse or cart shown was asked to go back into the bag.
    gave: bool,
    /// What is open turned out to be a parcel: once it is empty, it is gone, and the screen with it.
    parcel: bool,
    offer: super::rounds::Draft,
    /// What the villages make is shown instead of the chest, with what is searched for there.
    village: Option<String>,
    villages: Value,
    /// The recipes of a Blending Vat are shown instead of its goods, with the one being put together.
    vat: Option<super::vat::Draft>,
    /// The limits of the store are open.
    limits: bool,
    vats: Value,
}

impl Bag {
    /// Opens on a chest or on the bag alone.
    pub fn turn_to(&mut self, chest_id: Option<u64>) {
        *self = Self { chest_id, ..Self::default() };
    }

    /// Lays this thing out, as if it had been pressed.
    pub fn choose(&mut self, item: &str) {
        self.item = item.to_owned();
    }

    pub fn refresh(&mut self, door: &dyn Door) {
        self.bag = door.ask(&json!({"ask": "bag"}));
        self.trip = door.ask(&json!({"ask": "expedition"}));
        let body = door.ask(&json!({"ask": "body"}));
        self.bite = if yes(&body["small"]) { "" } else { text_of(&body["bite"]["item"]) }.to_owned();
        self.spider = door.ask(&json!({"ask": "spider"}));
        if self.chest_id.is_none() {
            self.gear = door.ask(&json!({"ask": "gear"}));
            self.fare = door.ask(&json!({"ask": "trades"}))["fare"].take();
            self.closer = self.look_closer(door);
        }
        if self.actions.is_some() {
            self.build = door.ask(&json!({"ask": "build_menu"}));
        }
        if self.uses.is_some() {
            self.uses = Some(door.ask(&json!({"ask": "book", "item": self.item})));
        }
        if let Some(entity) = self.chest_id {
            self.chest = door.ask(&json!({"ask": "chest", "entity": entity}));
            self.parcel |= yes(&self.chest["parcel"]);
            if self.village.is_some() {
                self.villages = door.ask(&json!({"ask": "village", "entity": entity}));
            }
            if let Some(draft) = &self.vat {
                self.vats = door.ask(&json!({"ask": "vat", "entity": entity, "draft": draft.parts}));
            }
        }
    }

    fn look_closer(&self, door: &dyn Door) -> Option<(String, Value, Value, Value)> {
        let (place, _) = actions::wear(&self.gear, &self.item)?;
        let one = list(&self.gear["armory"]).iter().find(|a| a["item"] == self.item.as_str())?;
        let armour = |make: u64| 16 | (place as u64 - 1) << 2 | make;
        let choice = num(&one["choice"]) as u64;
        // What lies in the bag is as the factory makes it.
        let mut show = vec![(if place == 0 { choice } else { armour(choice) }, 0)];
        let worn = self.gear["gear"][place].as_u64().unwrap_or(0);
        if place != 0 && worn & 3 != 0 {
            show.push((armour(worn & 3), worn >> 2));
        }
        let answer = door.ask(&json!({"ask": "gear", "show": show}));
        let now = if place == 0 { answer["held"].clone() } else { answer["shown"].get(1).cloned().unwrap_or_default() };
        let made = door.ask(&json!({"ask": "source", "item": self.item}))["made"].take();
        let made = list(&made).iter().find(|r| !yes(&r["locked"])).cloned().unwrap_or_default();
        Some((self.item.clone(), answer["shown"].get(0).cloned().unwrap_or_default(), now, made))
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        if self.chest_id.is_none() {
            return self.show_bag(ui, kit);
        }
        if self.parcel && !yes(&self.chest["parcel"]) {
            return Next::Close;
        }
        if self.chest["machine"].is_null() && !self.parcel && !yes(&self.chest["cellar"]) {
            if self.gave {
                return Next::Close;
            }
            let w = kit.over(ui, &kit.say("bag.inside"), vec2(620.0, 220.0));
            kit.write_in(ui.painter(), w.room.min, w.room.width(), &kit.say("bag.gone"), BIG, TEXT, Weight::Medium);
            return if w.closed { Next::Close } else { Next::Stay };
        }
        if self.rounds && !self.chest["rounds"].is_null() {
            let yard = self.chest_id.unwrap_or_default();
            let (next, back) =
                super::rounds::show(ui, kit, yard, &self.chest["rounds"], &self.chest["stacks"], &mut self.offer);
            self.rounds = !back;
            return next;
        }
        if let Some(search) = self.village.as_mut().filter(|_| yes(&self.chest["village"])) {
            let chest = self.chest_id.unwrap_or_default();
            let (next, back) = super::village::show(ui, kit, chest, &self.villages, search);
            if back {
                self.village = None;
            }
            return next;
        }
        if let Some(draft) = self.vat.as_mut().filter(|_| yes(&self.chest["vat"])) {
            let chest = self.chest_id.unwrap_or_default();
            let (next, back) = super::vat::show(ui, kit, chest, &self.vats, draft);
            if back {
                self.vat = None;
            }
            return next;
        }
        if num(&self.chest["slots"]) == 0.0 && !self.parcel {
            return self.show_tank(ui, kit);
        }
        self.show_chest(ui, kit)
    }

    // The bag alone

    fn show_bag(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let trip = !self.trip["pocket"].is_null();
        let now = ui.input(|i| i.time);
        let stacks = list(&self.bag["stacks"]).to_vec();
        if !stacks.iter().any(|s| s["item"] == self.item.as_str()) {
            self.item = stacks.first().map_or("", |s| text_of(&s["item"])).to_owned();
            self.since = now;
            self.uses = None;
        }
        if self.actions.as_ref().is_some_and(|a| !stacks.iter().any(|s| s["item"] == a.item.as_str())) {
            self.actions = None;
        }
        let w = kit.beside(ui, &kit.say("bag.title"));
        let p = ui.painter().clone();
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        // How full it is stands small behind the name.
        let count = slots_of(&self.bag);
        let used = format!("{} / {count}", stacks.len());
        let colour = if stacks.len() < count { m::DIM } else { BAD };
        let used = m::words(&p, w.top.min - vec2(14.0, 0.0), Align::Min, &used, m::ITEM, colour, Weight::Medium, false);
        let sort =
            m::word_button(ui, kit, pos2(used.right() + 26.0, w.top.top()), &kit.say("bag.sort"), m::ITEM, false, true);
        if sort.clicked() {
            next = arrange(None, sorted(kit, &stacks));
        }
        // The way to making things has a window of its own.
        if !trip {
            let at = pos2(sort.rect.right() + 20.0, w.top.top());
            let craft = m::word_button(ui, kit, at, &kit.say("bag.craft"), m::ITEM, false, true);
            if craft.clicked() {
                next = Next::Open(crate::Screen::Craft);
            }
            if self.spider["waits"].is_boolean() {
                let at = pos2(craft.rect.right() + 20.0, at.y);
                next = super::spider::button(ui, kit, &self.spider, at).unwrap_or(next);
            }
        }

        let mut room = w.room;
        room.max.y -= QUICK;
        room.min.y = craft::sift(ui, kit, room.min, room.width(), &mut self.only, &mut self.search).0;
        let all = self.only == 0 && self.search.trim().is_empty();
        let sifted = (!all).then(|| sifted(kit, &self.bag, self.only, &self.search));
        let bag = sifted.as_ref().unwrap_or(&self.bag);
        let seen = list(&bag["stacks"]).to_vec();
        let mut about = w.on;
        about.max.y -= QUICK + 50.0;
        let mut side = cut_right(&mut about, if trip { 2.0 * WORN + 40.0 } else { WORN + 40.0 });
        side.max.x -= 40.0;
        side.min.y += 104.0;

        let mut touched = Touched::default();
        inside(ui, room, "bag slots", |ui| {
            touched = grid_of(ui, kit, "bag.carry", bag, room, Some(&self.item), true);
        });
        if seen.is_empty() && !stacks.is_empty() {
            let words = kit.say("bag.none_such");
            m::words(&p, room.min, Align::Min, &words, m::ITEM, m::DIM, Weight::Medium, false);
        }
        if let Some(i) = touched.near {
            *kit.near.borrow_mut() = Some(Thing::new(ITEM, text_of(&seen[i]["item"])));
        }
        if let Some((i, _)) = touched.pressed {
            let (item, amount) = (text_of(&seen[i]["item"]), num(&seen[i]["amount"]) as u64);
            if item != self.item {
                self.item = item.to_owned();
                self.since = now;
                self.uses = None;
            }
            if touched.asks {
                self.actions = Some(Actions::open(item, amount, touched.at));
                next = Next::Ask;
            } else if ui.input(|i| i.modifiers.shift) && amount > 1 && stacks.len() < count {
                next = actions::wish(&Act::Split(amount / 2, amount), item).map_or(next, Next::Wish);
            } else if let Some((_, worn)) = actions::wear(&self.gear, item).filter(|_| touched.twice) {
                next = actions::wish(&Act::Wear(worn), item).map_or(next, Next::Wish);
            }
        }
        if let Some(order) = touched.moved.filter(|_| all).and_then(|(from, to)| moved(&stacks, from, to)) {
            next = arrange(None, order);
        }

        // Beside it what is worn, or out there the pocket. What is let go of there is put on or in.
        let onto = touched.dropped.map(|(i, at)| (text_of(&seen[i]["item"]), num(&seen[i]["amount"]), at));
        next = if trip { self.pocket(ui, kit, side) } else { self.worn(ui, kit, side) }.unwrap_or(next);
        if let Some((item, amount, at)) = onto {
            if side.contains(at) {
                let act = if trip {
                    Some(Act::Pocket(amount as u64))
                } else {
                    actions::wear(&self.gear, item).map(|(_, worn)| Act::Wear(worn))
                };
                next = act.and_then(|act| actions::wish(&act, item)).map_or(next, Next::Wish);
            } else if at.x > w.room.right() + 40.0 && !quick::takes(ui.ctx().content_rect(), at) {
                // Out of the bag: down on the ground.
                next = actions::wish(&Act::Drop(amount as u64), item).map_or(next, Next::Wish);
            }
        }

        let mut used = None;
        if !self.item.is_empty() {
            next = self.chosen(ui, kit, about, trip, &stacks, &mut used).unwrap_or(next);
            let known = self.closer.as_ref().is_some_and(|(of, ..)| *of == self.item);
            if next == Next::Stay && !known && actions::wear(&self.gear, &self.item).is_some() {
                next = Next::Ask;
            }
        }
        // Over everything else.
        if let Some(mut menu) = self.actions.take() {
            let about = About {
                by_hand: list(&self.bag["by_hand"]),
                fare: &self.fare,
                bite: &self.bite,
                gear: &self.gear,
                build: &self.build,
                have: total(&stacks, &menu.item) as u64,
                room: (stacks.len() as f64) < num(&self.bag["slots"]),
                trip,
            };
            let (chosen, stays) = menu.show(ui, kit, &about);
            match chosen {
                Some(Act::Make(recipe)) => used = Some(recipe),
                Some(Act::Uses) => {
                    self.uses = Some(Value::Null);
                    next = Next::Ask;
                }
                Some(Act::Treat) => next = Next::Open(crate::Screen::Health),
                Some(Act::Build) => next = Next::Open(crate::Screen::Build),
                Some(Act::Quick) => next = Next::Quick(Thing::new(ITEM, &menu.item)),
                Some(act) => next = actions::wish(&act, &menu.item).map_or(next, Next::Wish),
                None => {}
            }
            if stays {
                self.actions = Some(menu);
            }
        }
        if let Some(recipe) = used {
            next = Next::Craft(recipe);
        }
        next
    }

    /// The chosen thing large at the right, and what is done with it most.
    #[allow(clippy::too_many_arguments)]
    fn chosen(
        &mut self,
        ui: &mut Ui,
        kit: &Kit,
        on: Rect,
        trip: bool,
        stacks: &[Value],
        used: &mut Option<String>,
    ) -> Option<Next> {
        let p = ui.painter().clone();
        let fade = ((ui.input(|i| i.time) - self.since) / 0.2).clamp(0.0, 1.0) as f32;
        let x = on.center().x;
        let key = format!("item.{}", self.item);
        let have = total(stacks, &self.item);
        let mut name = kit.words.name("item", &self.item);
        if have > 1.0 {
            name = format!("{name} × {}", kit.words.amount(&self.item, have));
        }
        if let Some(book) = &self.uses {
            kit.draw_icon(
                &p,
                &key,
                Rect::from_center_size(pos2(x, on.top() + 120.0), Vec2::splat(150.0)),
                Color32::WHITE,
            );
            m::words(&p, pos2(x, on.top() + 206.0), Align::Center, &name, 28.0, m::BONE, Weight::Title, true);
            let on = Rect::from_min_max(pos2(x - 170.0, on.top() + 256.0), pos2(x + 170.0, on.bottom()));
            let (recipe, close) = actions::uses(ui, kit, on, book);
            *used = recipe;
            if close {
                self.uses = None;
            }
            return None;
        }
        // What is held or worn is looked at closer: its numbers stand under it, and the picture makes room.
        let closer = self.closer.as_ref().filter(|(of, ..)| *of == self.item);
        let facts = closer.map_or(vec![], |(_, like, now, _)| gear::facts(kit, like, now));
        let (mut side, mut middle) = ((on.width() * 0.72).min(on.height() * 0.62), on.top() + on.height() * 0.48);
        if !facts.is_empty() {
            let left = on.height() - 150.0 - FACT * facts.len() as f32;
            side = side.min(left.max(90.0));
            middle = on.top() + side * 0.5;
        }
        let middle = pos2(x, middle);
        // It comes a little nearer when it is chosen.
        let grown = side * (0.94 + 0.06 * (1.0 - (1.0 - fade).powi(3)));
        m::thing(kit, &p, middle, grown, &key, fade);
        let y = middle.y + side * 0.5 + 12.0;
        m::words(&p, pos2(x, y), Align::Center, &name, 31.0, m::BONE, Weight::Title, true);
        // What one of them weighs, and all that are carried.
        let each = stacks.iter().find(|s| s["item"] == self.item.as_str()).map_or(0.0, |s| num(&s["weight_g"]));
        if each > 0.0 {
            let gaps = [("each", weight(kit, each)), ("all", weight(kit, each * have))];
            let gaps = gaps.each_ref().map(|(k, v)| (*k, v.as_str()));
            let key = if have > 1.0 { "bag.weight" } else { "bag.weight_one" };
            let words = kit.words.with(key, &gaps);
            let r = m::words(&p, pos2(x, y + 28.0), Align::Center, &words, m::LEAST, m::FAINT, Weight::Medium, false);
            let r = ui.interact(r, ui.scope_id().with("weight"), Sense::hover());
            kit.speak(&r, &words, true);
        }

        // What is done with it most, and the list of all the rest.
        let fare = list(&self.fare).iter().find(|f| f["item"] == self.item.as_str());
        let stack = stacks.iter().find(|s| s["item"] == self.item.as_str());
        let most = match fare {
            _ if trip => {
                let amount = stack.map_or(1.0, |s| num(&s["amount"])) as u64;
                let words =
                    kit.words.with("bag.pocket.in", &[("amount", &kit.words.amount(&self.item, amount as f64))]);
                Some((words, json!({"do": "pocket", "item": self.item, "amount": amount})))
            }
            _ if self.item == self.bite => Some((kit.say("trades.eat"), json!({"do": "eat", "item": self.item}))),
            // Out there nothing is eaten: the server takes no such wish from a trip.
            Some(fare) => {
                let words = kit.say(if yes(&fare["drink"]) { "trades.drink" } else { "trades.eat" });
                Some((words, json!({"do": "eat", "item": self.item})))
            }
            None => actions::wear(&self.gear, &self.item).and_then(|(place, worn)| {
                let words = kit.say(if place == 0 { "bag.act.hold" } else { "bag.act.wear" });
                Some((words, actions::wish(&Act::Wear(worn), &self.item)?))
            }),
        };
        let more = kit.say("bag.more");
        let long = |words: &str| p.layout_no_wrap(words.to_owned(), Weight::Title.font(m::ITEM), m::BONE).size().x;
        let gap = 28.0;
        let wide = long(&more) + most.as_ref().map_or(0.0, |(words, _)| long(words) + gap);
        let mut at = pos2(x - wide / 2.0, y + 48.0);
        let mut next = None;
        if let Some((words, wish)) = most {
            let r = m::word_button(ui, kit, at, &words, m::ITEM, true, true);
            if r.clicked() {
                next = Some(Next::Wish(wish));
            }
            at.x = r.rect.right() + gap;
        }
        let r = m::word_button(ui, kit, at, &more, m::ITEM, false, true);
        if r.clicked() {
            let amount = stack.map_or(1.0, |s| num(&s["amount"])) as u64;
            self.actions = Some(Actions::open(&self.item, amount, r.rect));
            next = Some(Next::Ask);
        }
        if let Some((.., made)) = closer.filter(|_| !facts.is_empty()) {
            let wide = on.width().min(340.0);
            let mut at = pos2(x - wide / 2.0, y + 88.0);
            for fact in &facts {
                let name = kit.say(&format!("gear.fact.{}", fact.name));
                m::words(&p, at, Align::Min, &name, m::SENTENCE, m::DIM, Weight::Medium, false);
                let end = pos2(at.x + wide, at.y);
                m::words(&p, end, Align::Max, &fact.words, m::SENTENCE, m::BONE, Weight::Medium, false);
                if let Some((more, better)) = &fact.more {
                    let end = end - vec2(70.0, 0.0);
                    let colour = if *better { GOOD } else { BAD };
                    let r = m::words(&p, end, Align::Max, more, m::SENTENCE, colour, Weight::Medium, false);
                    let r = ui.interact(r, ui.scope_id().with(("more", fact.name)), Sense::hover());
                    kit.speak(&r, &format!("{name} {more}"), true);
                }
                at.y += FACT;
            }
            if !made["recipe"].is_null() {
                let words = actions::made_at(kit, made);
                m::words(&p, at + vec2(0.0, 6.0), Align::Min, &words, m::LEAST, m::FAINT, Weight::Medium, false);
            }
        }
        next
    }

    /// Weapon and armour as they are worn, each leading to the page about them.
    fn worn(&self, ui: &mut Ui, kit: &Kit, on: Rect) -> Option<Next> {
        let p = ui.painter().clone();
        let mut pressed = false;
        for (place, key) in ["bag.worn.weapon", "bag.worn.head", "bag.worn.body", "bag.worn.legs"].iter().enumerate() {
            let slot = Rect::from_min_size(on.min + vec2(0.0, place as f32 * (WORN + 14.0)), Vec2::splat(WORN));
            let r = ui.interact(slot, ui.scope_id().with(("worn", place)), Sense::click());
            let near = r.hovered() || r.has_focus();
            let what = kit.say(key);
            let name = match actions::worn(&self.gear, place) {
                Some(item) => {
                    let more = if near { 4.0 } else { 0.0 };
                    kit.draw_icon(&p, &format!("item.{item}"), slot.expand(more), Color32::WHITE);
                    kit.words.name("item", item)
                }
                None => {
                    empty(&p, slot, near);
                    kit.say("bag.worn.nothing")
                }
            };
            kit.speak(&r, &format!("{what}: {name}"), true);
            pressed |= r.clicked();
            kit.tip(r, &format!("{what}: {name}"));
        }
        pressed.then_some(Next::Open(crate::Screen::Gear))
    }

    // On an expedition

    /// The safe pocket. A click takes a stack out.
    fn pocket(&self, ui: &mut Ui, kit: &Kit, on: Rect) -> Option<Next> {
        let pocket = &self.trip["pocket"];
        let title = kit.say("bag.pocket");
        let title = m::words(ui.painter(), on.min, Align::Min, &title, m::ITEM, m::BONE, Weight::Title, true);
        let r = ui.interact(title, ui.scope_id().with("about the pocket"), Sense::hover());
        kit.tip(r, &kit.say("bag.pocket.about"));
        let mut touched = Touched::default();
        let grid = Rect::from_min_max(on.min + vec2(0.0, 34.0), on.max);
        inside(ui, grid, "bag.pocket", |ui| {
            touched = grid_of(ui, kit, "bag.pocket", pocket, grid, None, false);
        });
        let (i, half) = touched.pressed?;
        let stack = &pocket["stacks"][i];
        let amount = num(&stack["amount"]);
        let amount = if half { (amount / 2.0).ceil() } else { amount };
        Some(Next::Wish(json!({"do": "unpocket", "item": stack["item"], "amount": amount as u64})))
    }

    // A chest and the bag

    /// What is inside at the left, the bag at the right, and the chest itself between them.
    fn show_chest(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let screen = ui.ctx().content_rect();
        let columns = ((screen.width() * 0.33) / STEP).floor().clamp(3.0, 5.0);
        let wide = columns * STEP;
        let p = ui.painter().clone();
        let left = Rect::from_min_max(
            screen.min + vec2(60.0, 36.0),
            pos2(screen.left() + 60.0 + wide, screen.bottom() - 58.0 - QUICK),
        );
        let right = Rect::from_min_max(
            pos2(screen.right() - 60.0 - wide, left.top()),
            pos2(screen.right() - 60.0, left.bottom()),
        );
        let clear = 0.22;
        let stops = [
            (screen.left(), 0.94),
            (left.right() - 60.0, 0.82),
            (screen.center().x - 60.0, clear),
            (screen.center().x + 60.0, clear),
            (right.left() + 60.0, 0.82),
            (screen.right(), 0.94),
        ];
        m::fade_across(&p, screen, &stops);
        // A horse or a hand cart is no chest, but opens the same way.
        let vehicle = self.chest["of"] == "transport";
        let of = if vehicle { "transport" } else { "machine" };
        let id = text_of(&self.chest["machine"]);
        let title = match self.parcel {
            true => kit.say("parcel.title"),
            _ if yes(&self.chest["cellar"]) => kit.say("cellar.title"),
            false => kit.words.name(of, id),
        };
        let leaves = m::leave(ui, kit, pos2(left.left(), screen.bottom() - 42.0), &kit.say("kit.close"));
        let mut next = if leaves.clicked() { Next::Close } else { Next::Stay };

        // The chest, and what else it can do.
        let between =
            Rect::from_min_max(pos2(left.right() + 16.0, left.top()), pos2(right.left() - 16.0, left.bottom()));
        let middle = pos2(between.center().x, screen.top() + screen.height() * 0.42);
        let side = between.width().min(300.0);
        if !id.is_empty() {
            m::thing(kit, &p, middle, side, &format!("{of}.{id}"), 1.0);
        }
        let mut y = middle.y + side * 0.5 + 16.0;
        let gives = &self.chest["gives"];
        if !gives.is_null() {
            let (worth, each) = (num(&gives["worth"]), num(&gives["each"]).max(1.0));
            let n = |v: f64| kit.words.number(v, 0);
            let (soon, worth_, each_) = (n((worth / each).floor()), n(worth), n(each));
            let item = kit.words.name("item", text_of(&gives["item"]));
            let key = if worth < each { "bag.worth_more" } else { "bag.worth" };
            let words = kit.words.with(key, &[("n", &soon), ("worth", &worth_), ("each", &each_), ("item", &item)]);
            m::words(&p, pos2(middle.x, y), Align::Center, &words, m::ITEM, m::BONE, Weight::Title, true);
            y += 36.0;
        }
        let mut word = |ui: &mut Ui, key: &str| {
            let words = kit.say(key);
            let long = p.layout_no_wrap(words.clone(), Weight::Title.font(m::ITEM), m::BONE).size().x;
            let r = m::word_button(ui, kit, pos2(middle.x - long / 2.0, y), &words, m::ITEM, false, true);
            y += 34.0;
            r.clicked()
        };
        if !self.chest["rounds"].is_null() && word(ui, super::rounds::title(&self.chest["rounds"])) {
            self.rounds = true;
        }
        if yes(&self.chest["village"]) && word(ui, "village.open") {
            self.village = Some(String::new());
        }
        if yes(&self.chest["vat"]) && word(ui, "vat.open") {
            self.vat = Some(Default::default());
        }
        if vehicle && word(ui, "bag.give_back") {
            self.gave = true;
            next = Next::Wish(json!({"do": "give_back", "entity": self.chest_id}));
        }

        if self.chest["limits"].is_array() && word(ui, if self.limits { "bag.limit.done" } else { "bag.limit" }) {
            self.limits = !self.limits;
        }
        if self.limits && self.chest["limits"].is_array() {
            let place = Rect::from_min_max(pos2(between.left(), y + 4.0), pos2(between.right(), between.bottom()));
            if let Some(wish) = limits(ui, kit, place, &self.chest, self.chest_id) {
                next = Next::Wish(wish);
            }
            y = between.bottom();
        }

        // One search for both sides; what is asked for all at once is then only what it found.
        let place = Rect::from_min_size(pos2(middle.x - 80.0, y + 10.0), vec2(160.0, 28.0));
        craft::seek(ui, kit, place, &mut self.search);
        let all = self.search.trim().is_empty();
        let sift = |of: &Value| if all { of.clone() } else { sifted(kit, of, 0, &self.search) };
        let (chest, bag) = (sift(&self.chest), sift(&self.bag));
        let held = list(&chest["stacks"]);
        let carried = list(&bag["stacks"]);
        let shared: Vec<&str> =
            items(carried).into_iter().filter(|item| held.iter().any(|s| s["item"] == *item)).collect();
        // What was asked for all at once and is still there had no room.
        match self.all.take() {
            Some(All::Taken) if !held.is_empty() => {
                next = Next::Say(if self.parcel { "parcel.stayed" } else { "bag.some_stayed" })
            }
            Some(All::Stored) if !shared.is_empty() => next = Next::Say("bag.some_kept"),
            _ => {}
        }
        // What a parcel or a horse carries lies as it was put in.
        let arranges = !self.parcel && !vehicle;
        for (way, title, on, place, answer) in [
            ("take", title.as_str(), left, self.chest_id, &self.chest),
            ("put", &*kit.say("bag.title"), right, None, &self.bag),
        ] {
            let movable = way == "put" || arranges;
            let sorts = list(&answer["stacks"]);
            let seen = if way == "take" { &chest } else { &bag };
            let stacks = list(&seen["stacks"]);
            kit.title_at(&p, on.min, on.width() - 80.0, title);
            // A parcel has no slots to run out of.
            if !yes(&answer["parcel"]) {
                let count = slots_of(answer);
                let used = format!("{} / {count}", sorts.len());
                let colour = if sorts.len() < count { m::DIM } else { BAD };
                m::words(
                    &p,
                    on.right_top() + vec2(-8.0, 13.0),
                    Align::Max,
                    &used,
                    m::ITEM,
                    colour,
                    Weight::Medium,
                    false,
                );
            }
            let at = on.min + vec2(0.0, 56.0);
            let mut sort = at;
            if way == "take" {
                let r = m::word_button(ui, kit, at, &kit.say("bag.take_all"), m::ITEM, false, !held.is_empty());
                if r.clicked() {
                    self.all = Some(All::Taken);
                    next = self.each("take", &items(held), held);
                }
                sort.x = r.rect.right() + 24.0;
            } else if !self.parcel {
                let r = m::word_button(ui, kit, at, &kit.say("bag.store_same"), m::ITEM, false, !shared.is_empty());
                if r.clicked() {
                    self.all = Some(All::Stored);
                    next = self.each("put", &shared, carried);
                }
                sort.x = r.rect.right() + 24.0;
                kit.tip(r, &kit.say(if shared.is_empty() { "bag.store_same_none" } else { "bag.store_same.about" }));
            }
            let words = kit.say("bag.sort");
            if movable
                && ui.push_id(way, |ui| m::word_button(ui, kit, sort, &words, m::ITEM, false, true)).inner.clicked()
            {
                next = arrange(place, sorted(kit, sorts));
            }

            let grid = Rect::from_min_max(on.min + vec2(0.0, 98.0), on.max);
            let named = if way == "take" { "bag.inside" } else { "bag.bag" };
            let mut touched = Touched::default();
            inside(ui, grid, named, |ui| touched = grid_of(ui, kit, named, seen, grid, None, movable));
            if let Some(order) = touched.moved.filter(|_| all).and_then(|(from, to)| moved(stacks, from, to)) {
                next = arrange(self.chest_id.filter(|_| way == "take"), order);
            }
            // Dragged over to the other side: all of it. Nothing can be put into a parcel.
            let over = |at: Pos2| if way == "take" { at.x > middle.x } else { at.x < middle.x };
            let dragged = touched.dropped.filter(|(_, at)| over(*at)).map(|(i, _)| (i, false));
            if let Some((i, half)) = touched.pressed.or(dragged).filter(|_| !(self.parcel && way == "put")) {
                let stack = &stacks[i];
                let amount = num(&stack["amount"]);
                let amount = if half { (amount / 2.0).ceil() } else { amount };
                next = Next::Wish(
                    json!({"do": way, "entity": self.chest_id, "item": stack["item"], "amount": amount as u64}),
                );
            }
        }
        next
    }

    fn each(&self, way: &str, what: &[&str], from: &[Value]) -> Next {
        let wish =
            |item: &&str| json!({"do": way, "entity": self.chest_id, "item": item, "amount": total(from, item) as u64});
        Next::Wishes(what.iter().map(wish).collect())
    }

    fn show_tank(&self, ui: &mut Ui, kit: &Kit) -> Next {
        let machine = text_of(&self.chest["machine"]);
        let w = kit.beside(ui, &kit.words.name("machine", machine));
        let p = ui.painter();
        let side = (w.on.width() * 0.62).min(w.on.height() * 0.55);
        m::thing(
            kit,
            p,
            pos2(w.on.center().x, w.on.top() + w.on.height() * 0.45),
            side,
            &format!("machine.{machine}"),
            1.0,
        );
        let most = num(&self.chest["tank_l"]);
        let stacks = list(&self.chest["stacks"]);
        if stacks.is_empty() {
            let words = kit.say("bag.tank_empty");
            m::words(p, w.room.min, Align::Min, &words, m::ITEM, m::DIM, Weight::Medium, false);
        }
        for (n, s) in stacks.iter().enumerate() {
            let (item, amount) = (text_of(&s["item"]), num(&s["amount"]));
            let row = Rect::from_min_size(w.room.min + vec2(0.0, n as f32 * 104.0), vec2(w.room.width(), 92.0));
            let picture = Rect::from_min_size(row.min, Vec2::splat(86.0));
            kit.draw_icon(p, &format!("item.{item}"), picture, Color32::WHITE);
            let left = pos2(picture.right() + 18.0, row.top() + 14.0);
            m::words(p, left, Align::Min, &kit.words.name("item", item), m::PLACE, m::BONE, Weight::Title, false);
            let words = kit.words.with(
                "bag.tank_of",
                &[("amount", &kit.words.amount(item, amount)), ("most", &kit.words.amount(item, most))],
            );
            let at = pos2(row.right(), left.y + 4.0);
            m::words(p, at, Align::Max, &words, m::ITEM, m::DIM, Weight::Medium, false);
            let bar = Rect::from_min_size(left + vec2(0.0, 40.0), vec2(row.right() - left.x, 7.0));
            let part = (amount / most.max(1.0)) as f32;
            m::bar(p, bar, part, part, [m::faded(m::LIT, 0.75), m::LIT]);
        }
        if w.closed {
            Next::Close
        } else {
            Next::Stay
        }
    }
}

/// Of a bag or a chest only what is of this kind (0: of any) and has `search` in its name, without free places.
fn sifted(kit: &Kit, of: &Value, only: usize, search: &str) -> Value {
    let words = search.trim().to_lowercase();
    let fits = |s: &&Value| {
        let item = text_of(&s["item"]);
        (only == 0 || craft::kind_of(kit.words.category(item)) == only - 1)
            && kit.words.name("item", item).to_lowercase().contains(&words)
    };
    let stacks: Vec<&Value> = list(&of["stacks"]).iter().filter(fits).collect();
    json!({"stacks": stacks, "slots": stacks.len(), "signs": of["signs"]})
}

/// The server puts the bag, or the chest `entity`, in this order of items.
fn arrange(entity: Option<u64>, order: Vec<String>) -> Next {
    Next::Wish(json!({"do": "arrange", "entity": entity, "order": order}))
}

/// The items by their names.
fn sorted(kit: &Kit, stacks: &[Value]) -> Vec<String> {
    let mut all: Vec<String> = items(stacks).into_iter().map(str::to_owned).collect();
    all.sort_by_key(|i| kit.words.name("item", i));
    all
}

/// The order once the stack in place `from` was dragged onto the one in `to`, or behind the
/// last. None when nothing changes.
fn moved(stacks: &[Value], from: usize, to: usize) -> Option<Vec<String>> {
    let item = |n: usize| stacks.get(n).map(|s| text_of(&s["item"]));
    let (from, to) = (item(from)?, item(to));
    let mut order: Vec<String> = items(stacks).into_iter().map(str::to_owned).collect();
    let at = to.and_then(|to| order.iter().position(|i| i == to)).unwrap_or(order.len() - 1);
    let had = order.iter().position(|i| i == from)?;
    let taken = order.remove(had);
    order.insert(at.min(order.len()), taken);
    (had != at).then_some(order)
}

/// Which filled slot the pointer is over, and which was pressed: with the right button only half
/// of it is meant.
struct Touched {
    near: Option<usize>,
    pressed: Option<(usize, bool)>,
    /// It was the second press in a row, without Shift.
    twice: bool,
    /// A stack was dragged from one place to another.
    moved: Option<(usize, usize)>,
    /// A stack was let go of beside its own places, and where.
    dropped: Option<(usize, Pos2)>,
    /// It was pressed for the list of what can be done: with the right button, or by a key.
    asks: bool,
    /// Where the pressed place is.
    at: Rect,
}

impl Default for Touched {
    fn default() -> Self {
        Self { near: None, pressed: None, twice: false, moved: None, dropped: None, asks: false, at: Rect::NOTHING }
    }
}

/// A place where nothing lies: a small dot, larger under the pointer.
fn empty(p: &egui::Painter, on: Rect, near: bool) {
    p.circle_filled(on.center(), if near { 3.0 } else { 1.8 }, m::faded(m::BONE, if near { 0.6 } else { 0.22 }));
}

/// The places on `room`, which can be scrolled: first what is there, as large pictures, then the empty ones.
fn grid_of(
    ui: &mut Ui,
    kit: &Kit,
    title: &str,
    answer: &Value,
    room: Rect,
    chosen: Option<&str>,
    movable: bool,
) -> Touched {
    ui.set_clip_rect(room.expand2(vec2(10.0, 0.0)));
    let area = egui::ScrollArea::vertical()
        .id_salt(title)
        .auto_shrink([false, false])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
    area.show(ui, |ui| places(ui, kit, title, answer, room, chosen, movable)).inner
}

fn places(
    ui: &mut Ui,
    kit: &Kit,
    title: &str,
    answer: &Value,
    room: Rect,
    chosen: Option<&str>,
    movable: bool,
) -> Touched {
    let stacks = list(&answer["stacks"]);
    let count = slots_of(answer);
    let columns = ((room.width() / STEP) as usize).max(1);
    let step = room.width() / columns as f32;
    let mut touched = Touched::default();
    let rows = count.div_ceil(columns);
    ui.spacing_mut().item_spacing = Vec2::ZERO;
    let all = ui.allocate_exact_size(vec2(room.width(), rows as f32 * step), Sense::hover()).0;
    for i in 0..count {
        let at = vec2((i % columns) as f32, (i / columns) as f32) * step;
        let on = Rect::from_min_size(all.min + at, Vec2::splat(step)).shrink(3.0);
        if !on.intersects(ui.clip_rect()) && stacks.get(i).is_none() {
            continue;
        }
        // What goes on above or below fades out.
        let mut p = ui.painter().clone();
        let clear = ((room.bottom() - on.top()) / step).min((on.bottom() - room.top()) / step).clamp(0.0, 1.0);
        p.multiply_opacity(clear * clear);
        let Some(stack) = stacks.get(i) else {
            empty(&p, on, false);
            continue;
        };
        let item = text_of(&stack["item"]);
        let sense = if movable { Sense::click_and_drag() } else { Sense::click() };
        let r = ui.interact(on, ui.scope_id().with(i), sense);
        if r.gained_focus() {
            r.scroll_to_me(None);
        }
        if let Some(at) = r.interact_pointer_pos().filter(|_| movable && r.drag_stopped()) {
            if all.intersect(ui.clip_rect()).contains(at) {
                let within = (at - all.min) / step;
                touched.moved = Some((i, within.y as usize * columns + (within.x as usize).min(columns - 1)));
            } else {
                touched.dropped = Some((i, at));
            }
        }
        if movable {
            quick::drags(ui, kit, &r, || Thing::new(ITEM, item), &format!("item.{item}"));
        }
        let hot = chosen == Some(item);
        let near = r.hovered() || r.has_focus();
        if near {
            touched.near = Some(i);
        }
        let grown = ui.ctx().animate_bool_with_time(r.id.with("size"), hot || near, 0.1);
        let picture = Rect::from_center_size(on.center() - vec2(0.0, 2.0), Vec2::splat(step * (0.76 + 0.1 * grown)));
        let tint = Color32::from_white_alpha(if r.dragged() { 60 } else { 255 });
        kit.draw_icon(&p, &format!("item.{item}"), picture, tint);
        if hot {
            let middle = pos2(on.center().x, on.bottom() + 1.0);
            m::lit_line(&p, middle - vec2(13.0, 0.0), middle + vec2(13.0, 0.0), 2.0, 1.0);
        }
        // The marks of others on what was stolen from them.
        let marked = || list(&answer["signs"]).iter().filter(|s| s["item"] == stack["item"] && !yes(&s["worn"]));
        let small = (step * 0.26).round();
        for (n, sign) in marked().take(3).enumerate() {
            let middle = on.min + Vec2::splat(small * 0.5 + 3.0) + vec2(n as f32 * (small + 2.0), 0.0);
            super::signs::draw(&p, middle, sign, small);
        }
        if num(&stack["amount"]) != 1.0 {
            let amount = kit.words.amount(item, num(&stack["amount"]));
            let at = on.right_bottom() - vec2(2.0, 21.0);
            m::words(&p, at, Align::Max, &amount, m::SENTENCE + 1.0, m::BONE, Weight::Title, true);
        }
        let name = kit.words.name("item", item);
        let marks: Vec<String> = marked().map(|s| super::signs::words(kit, "sign.goods", s)).collect();
        kit.speak(&r, &[&[format!("{title} {name}")][..], &marks].concat().join(", "), true);
        if r.clicked() || r.secondary_clicked() {
            touched.pressed = Some((i, r.secondary_clicked()));
            touched.twice = r.double_clicked() && !ui.input(|i| i.modifiers.shift);
            touched.asks = r.secondary_clicked() || !ui.input(|i| i.pointer.any_released());
            touched.at = on;
        }
        kit.tip(r, &[&[name][..], &marks].concat().join("\n"));
    }
    touched
}

/// The most a store takes: of each thing in it or with a number of its own, and of every other thing together
/// under one number. Pressing a number up or down steps by ten.
fn limits(ui: &mut Ui, kit: &Kit, on: Rect, chest: &Value, entity: Option<u64>) -> Option<Value> {
    const STEP_OF: u64 = 10;
    let set = list(&chest["limits"]);
    let held = list(&chest["stacks"]);
    let mut items: Vec<&str> = held.iter().chain(set).filter_map(|s| s["item"].as_str()).collect();
    items.sort_unstable();
    items.dedup();
    let mut wish = None;
    inside(ui, on, "limits", |ui| {
        ui.set_clip_rect(on);
        egui::ScrollArea::vertical().id_salt("limits").auto_shrink([false, false]).show(ui, |ui| {
            for item in items.iter().map(|i| Some(*i)).chain([None]) {
                let most = set.iter().find(|l| l["item"].as_str() == item).map(|l| num(&l["most"]) as u64);
                let name = match item {
                    Some(item) => kit.words.name("item", item),
                    None => kit.say("bag.limit.other"),
                };
                let (row, _) = ui.allocate_exact_size(vec2(on.width() - 8.0, 44.0), Sense::hover());
                let p = ui.painter().clone();
                m::fitted(&p, row.min, row.width(), &name, m::SENTENCE, m::BONE, Weight::Title);
                let words = match most {
                    Some(n) => kit.words.with("bag.limit.most", &[("n", &n.to_string())]),
                    None => kit.say("bag.limit.none"),
                };
                let at = pos2(row.left(), row.top() + 22.0);
                let r = m::words(&p, at, Align::Min, &words, m::LEAST, m::DIM, Weight::Medium, false);
                // Beginning at what lies there, in tens.
                let count: u64 =
                    held.iter().filter(|s| s["item"].as_str() == item).map(|s| num(&s["amount"]) as u64).sum();
                let from = most.unwrap_or_else(|| count.div_ceil(STEP_OF) * STEP_OF);
                let mut x = r.right().max(row.left() + 110.0) + 14.0;
                let lift = most.map(|_| ("bag.limit.lift", None));
                let steps = [
                    ("bag.limit.less", Some(from.saturating_sub(STEP_OF))),
                    ("bag.limit.more", Some(if most.is_none() { from.max(STEP_OF) } else { from + STEP_OF })),
                ];
                for (key, to) in steps.into_iter().chain(lift) {
                    let label = kit.say(key);
                    let b = m::word_button(ui, kit, pos2(x, at.y - 3.0), &label, m::SENTENCE, false, true);
                    // Each row says whose it is.
                    kit.speak(&b, &format!("{label} {name}"), true);
                    if b.clicked() {
                        wish = Some(json!({"do": "limit", "entity": entity, "item": item, "most": to}));
                    }
                    x = b.rect.right() + 14.0;
                }
            }
        });
    });
    wish
}

fn slots_of(answer: &Value) -> usize {
    (num(&answer["slots"]) as usize).max(list(&answer["stacks"]).len())
}

/// Grams, in the unit that reads best.
fn weight(kit: &Kit, grams: f64) -> String {
    let (key, n) = if grams < 1000.0 { ("bag.grams", grams) } else { ("bag.kilos", grams / 1000.0) };
    kit.words.with(key, &[("n", &kit.words.number(n, 1))])
}

fn total(stacks: &[Value], item: &str) -> f64 {
    stacks.iter().filter(|s| s["item"] == item).map(|s| num(&s["amount"])).sum()
}

/// Every item once, in their order.
fn items(stacks: &[Value]) -> Vec<&str> {
    let mut found = vec![];
    for s in stacks {
        let item = text_of(&s["item"]);
        if !found.contains(&item) {
            found.push(item);
        }
    }
    found
}
