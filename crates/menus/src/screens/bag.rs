//! The bag with what is worn, in a window over the game; or a chest with the bag beside it. Making things has its own
//! window, `craft.rs`.

use super::actions::{self, About, Act, Actions};
use super::quick::{self, Thing, ITEM};
use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Door, Next};
use egui::{pos2, vec2, Align, Align2, Color32, Pos2, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

/// How large the window of the bag is at most; the columns beside its places: what is worn, and what is chosen.
const SIZE: Vec2 = vec2(940.0, 560.0);
const WORN: f32 = 172.0;
const ABOUT: f32 = 196.0;
const SIDE: f32 = 60.0;
const STEP: f32 = SIDE + 7.0;
/// A place of the pocket.
const SMALL_SIDE: f32 = 50.0;
/// Beside each other when a chest is open, in both together.
const MOST_COLUMNS: usize = 14;
const FEWEST_COLUMNS: usize = 6;
const MOST_ROWS: usize = 7;
const HEAD_ROOM: f32 = 38.0;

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
    vats: Value,
}

impl Bag {
    /// Opens on a chest or on the bag alone.
    pub fn turn_to(&mut self, chest_id: Option<u64>) {
        *self = Self { chest_id, ..Self::default() };
    }

    pub fn refresh(&mut self, door: &dyn Door) {
        self.bag = door.ask(&json!({"ask": "bag"}));
        self.trip = door.ask(&json!({"ask": "expedition"}));
        self.spider = door.ask(&json!({"ask": "spider"}));
        if self.chest_id.is_none() {
            self.gear = door.ask(&json!({"ask": "gear"}));
            self.fare = door.ask(&json!({"ask": "trades"}))["fare"].take();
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
        let w = kit.over(ui, &kit.say("bag.title"), SIZE);
        let p = ui.painter().clone();
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let sort = m::word_button(ui, kit, w.top.min + vec2(0.0, 4.0), &kit.say("bag.sort"), m::ITEM, false, true);
        if sort.clicked() {
            next = arrange(None, sorted(kit, &stacks));
        }
        // The way to making things has a window of its own.
        if !trip {
            let at = pos2(sort.rect.right() + 20.0, w.top.top() + 4.0);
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
        let side = cut_left(&mut room, WORN);
        room.min.x += 22.0;
        let about = cut_right(&mut room, ABOUT);
        room.max.x -= 18.0;
        // How full, one line at the foot.
        let foot = cut_bottom(&mut room, 34.0);
        let count = slots_of(&self.bag);
        let from = foot.left_bottom() - vec2(0.0, 3.0);
        let used = kit.words.with("bag.used", &[("n", &stacks.len().to_string()), ("slots", &count.to_string())]);
        m::words(&p, from - vec2(0.0, 26.0), Align::Min, &used, m::LEAST, m::FAINT, Weight::Medium, false);
        m::rule(&p, from, foot.width(), if count <= 60 { count.max(1) } else { 4 }, 5.0, 0.6, false);
        let full = stacks.len() as f32 / count.max(1) as f32;
        m::chalk(kit, &p, from, from + vec2(foot.width() * full.min(1.0), 0.0), m::STROKE, 1.0);

        let columns = (((room.width() - 8.0) / STEP) as usize).max(4);
        let mut touched = Touched::default();
        inside(ui, room, "bag slots", |ui| {
            ui.set_clip_rect(room.expand(3.0));
            egui::ScrollArea::vertical().id_salt("bag slots").auto_shrink([false, false]).show(ui, |ui| {
                touched = grid_of(ui, kit, "bag.carry", &self.bag, columns, SIDE, Some(&self.item), true);
            });
        });
        if let Some(i) = touched.near {
            *kit.near.borrow_mut() = Some(Thing::new(ITEM, text_of(&stacks[i]["item"])));
        }
        if let Some((i, _)) = touched.pressed {
            let (item, amount) = (text_of(&stacks[i]["item"]), num(&stacks[i]["amount"]) as u64);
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
            }
        }
        if let Some(order) = touched.moved.and_then(|(from, to)| moved(&stacks, from, to)) {
            next = arrange(None, order);
        }

        // Beside it what is worn, or out there the pocket. What is let go of there is put on or in.
        let onto = touched.dropped.map(|(i, at)| (text_of(&stacks[i]["item"]), num(&stacks[i]["amount"]), at));
        next = if trip { self.pocket(ui, kit, side) } else { self.worn(ui, kit, side) }.unwrap_or(next);
        if let Some((item, amount, at)) = onto {
            if side.contains(at) {
                let act = if trip {
                    Some(Act::Pocket(amount as u64))
                } else {
                    actions::wear(&self.gear, item).map(|(_, worn)| Act::Wear(worn))
                };
                next = act.and_then(|act| actions::wish(&act, item)).map_or(next, Next::Wish);
            } else if !w.on.contains(at) && !quick::takes(ui.ctx().content_rect(), at) {
                // Out of the window: down on the ground.
                next = actions::wish(&Act::Drop(amount as u64), item).map_or(next, Next::Wish);
            }
        }

        let mut used = None;
        if !self.item.is_empty() {
            next = self.chosen(ui, kit, about, trip, &stacks, &mut used).unwrap_or(next);
        }
        // Over everything else.
        if let Some(mut menu) = self.actions.take() {
            let about = About {
                by_hand: list(&self.bag["by_hand"]),
                fare: &self.fare,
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

    /// The chosen thing at the right: what it is, and what can be done with it at once.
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
        let side = if trip { 64.0 } else { 116.0 };
        let middle = pos2(on.center().x, on.top() + side / 2.0);
        m::thing(kit, &p, middle, side, &format!("item.{}", self.item), fade);
        let mut y = on.top() + side + 8.0;
        let name = kit.words.name("item", &self.item);
        m::fitted(&p, pos2(on.left(), y), on.width(), &name, 26.0, m::BONE, Weight::Fell);
        y += 32.0;
        let mut next = None;
        if let Some(book) = &self.uses {
            let on = Rect::from_min_max(pos2(on.left(), y), on.max);
            let (recipe, close) = actions::uses(ui, kit, on, book);
            *used = recipe;
            if close {
                self.uses = None;
            }
            return next;
        }
        let have = kit.words.amount(&self.item, total(stacks, &self.item));
        let have = kit.words.with("bag.carried", &[("n", &have)]);
        m::words(&p, pos2(on.left(), y), Align::Min, &have, m::SENTENCE, m::DIM, Weight::Medium, false);
        y += 28.0;
        let about = kit.words.text("item", &self.item, "description");
        if !about.is_empty() && !trip {
            let at = pos2(on.left(), y);
            let on = m::wrapped(&p, at, on.width(), about, m::LEAST + 1.0, m::FAINT, Weight::Medium, false);
            y += on.height() + 12.0;
        }
        if trip {
            return self.on_a_trip(ui, kit, Rect::from_min_max(pos2(on.left(), y), on.max));
        }
        // Out there nothing is eaten: the server takes no such wish from a trip.
        if let Some(fare) = list(&self.fare).iter().find(|f| f["item"] == self.item.as_str()) {
            let words = kit.say(if yes(&fare["drink"]) { "trades.drink" } else { "trades.eat" });
            let place = Rect::from_min_size(pos2(on.left(), y), vec2(on.width(), 44.0));
            if m::main_button(ui, kit, place, &words, true).clicked() {
                next = Some(Next::Wish(json!({"do": "eat", "item": self.item})));
            }
        }
        let hint = kit.say(if kit.pad { "bag.hint.pad" } else { "bag.hint.mouse" });
        let height = 54.0;
        if y + 60.0 < on.bottom() - height {
            let at = pos2(on.left(), on.bottom() - height);
            m::wrapped(&p, at, on.width(), &hint, m::LEAST, m::OFF, Weight::Medium, false);
        }
        next
    }

    /// Weapon and armour as they are worn, each leading to the page about them.
    fn worn(&self, ui: &mut Ui, kit: &Kit, on: Rect) -> Option<Next> {
        let p = ui.painter().clone();
        let title = kit.say("bag.worn");
        m::words(&p, on.min, Align::Min, &title, m::LEAST + 1.0, m::FAINT, Weight::Medium, false);
        let tall = ((on.height() - 26.0) / 4.0).min(92.0);
        let mut pressed = false;
        for (place, key) in ["bag.worn.weapon", "bag.worn.head", "bag.worn.body", "bag.worn.legs"].iter().enumerate() {
            let at = on.min + vec2(0.0, 26.0 + place as f32 * tall);
            let slot = Rect::from_min_size(at, Vec2::splat(tall.min(66.0) - 8.0));
            let row = Rect::from_min_size(at, vec2(on.width(), tall - 6.0));
            let r = ui.interact(row, ui.scope_id().with(("worn", place)), Sense::click());
            let near = r.hovered() || r.has_focus();
            let item = actions::worn(&self.gear, place);
            ground(&p, slot, near);
            kit.look.plate(&p, if item.is_some() { "slot" } else { "slot_empty" }, slot);
            let what = kit.say(key);
            let left = slot.right() + 10.0;
            let wide = on.right() - left;
            m::words(&p, pos2(left, at.y), Align::Min, &what, m::LEAST, m::FAINT, Weight::Medium, false);
            let name = match item {
                Some(item) => {
                    kit.draw_icon(&p, &format!("item.{item}"), slot.shrink(4.0), Color32::WHITE);
                    kit.words.name("item", item)
                }
                None => kit.say("bag.worn.nothing"),
            };
            let colour = if item.is_some() { m::BONE } else { m::OFF };
            m::wrapped(&p, pos2(left, at.y + 18.0), wide, &name, m::LEAST + 1.0, colour, Weight::Medium, false);
            kit.speak(&r, &format!("{what}: {name}"), true);
            pressed |= r.clicked();
        }
        pressed.then_some(Next::Open(crate::Screen::Gear))
    }

    // On an expedition

    /// The safe pocket. A click takes a stack out.
    fn pocket(&self, ui: &mut Ui, kit: &Kit, mut on: Rect) -> Option<Next> {
        let pocket = &self.trip["pocket"];
        let p = ui.painter().clone();
        let title = cut_top(&mut on, 30.0);
        m::words(&p, title.min, Align::Min, &kit.say("bag.pocket"), m::ITEM, m::BONE, Weight::Fell, false);
        let words = kit.say("bag.pocket.about");
        let columns = ((on.width() / (SMALL_SIDE + 7.0)) as usize).max(1);
        let rows = slots_of(pocket).div_ceil(columns).clamp(1, 3);
        let grid = cut_top(&mut on, rows as f32 * (SMALL_SIDE + 7.0) + 4.0);
        let mut touched = Touched::default();
        scrolled(ui, grid, "bag.pocket", |ui| {
            touched = grid_of(ui, kit, "bag.pocket", pocket, columns, SMALL_SIDE, None, false);
        });
        let at = on.min + vec2(0.0, 8.0);
        let cut = p.with_clip_rect(on);
        m::wrapped(&cut, at, on.width(), &words, m::LEAST, m::DIM, Weight::Medium, false);
        let (i, half) = touched.pressed?;
        let stack = &pocket["stacks"][i];
        let amount = num(&stack["amount"]);
        let amount = if half { (amount / 2.0).ceil() } else { amount };
        Some(Next::Wish(json!({"do": "unpocket", "item": stack["item"], "amount": amount as u64})))
    }

    /// What can be done out there with the chosen thing.
    fn on_a_trip(&self, ui: &mut Ui, kit: &Kit, on: Rect) -> Option<Next> {
        let have = total(list(&self.bag["stacks"]), &self.item);
        let stack = list(&self.bag["stacks"]).iter().find(|s| s["item"] == self.item.as_str());
        let one = stack.map_or(1.0, |s| num(&s["amount"]));
        let mut next = None;
        let mut y = on.top();
        for (what, words) in [("pocket", "bag.pocket.in"), ("drop", "bag.drop")] {
            for n in [one, have] {
                let amount = kit.words.amount(&self.item, n);
                let words = kit.words.with(words, &[("amount", &amount)]);
                let pressed = if what == "pocket" && n == one {
                    let place = Rect::from_min_size(pos2(on.left(), y), vec2(on.width(), 42.0));
                    y += 50.0;
                    m::main_button(ui, kit, place, &words, true).clicked()
                } else {
                    let r = m::word_button(ui, kit, pos2(on.left(), y), &words, m::SENTENCE, false, true);
                    y += 27.0;
                    r.clicked()
                };
                if pressed {
                    next = Some(Next::Wish(json!({"do": what, "item": self.item, "amount": n as u64})));
                }
                // when the first stack is all there is, one button does
                if have <= one {
                    break;
                }
            }
        }
        let about = kit.say("bag.drop.about");
        let at = pos2(on.left(), y + 6.0);
        m::wrapped(ui.painter(), at, on.width(), &about, m::LEAST, m::FAINT, Weight::Regular, false);
        next
    }

    // A chest and the bag

    fn show_chest(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        // With large letters there is room for fewer.
        let both = ((ui.ctx().content_rect().width() - 146.0) / STEP) as usize;
        let both = both.clamp(2 * FEWEST_COLUMNS, MOST_COLUMNS);
        let (columns, rows) = share_columns(slots_of(&self.chest), slots_of(&self.bag), both);
        let size = vec2(both as f32 * STEP + 92.0, HEAD_ROOM + rows as f32 * STEP + 142.0);
        // A horse or a hand cart is no chest, but opens the same way.
        let vehicle = self.chest["of"] == "transport";
        let of = if vehicle { "transport" } else { "machine" };
        let title = match self.parcel {
            true => kit.say("parcel.title"),
            _ if yes(&self.chest["cellar"]) => kit.say("cellar.title"),
            false => kit.words.name(of, text_of(&self.chest["machine"])),
        };
        let w = kit.over(ui, &title, size);
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let hint = cut_bottom(&mut room, 20.0);
        if !self.chest["rounds"].is_null() {
            let button = Rect::from_min_size(hint.left_top() - vec2(0.0, 8.0), vec2(150.0, 28.0));
            if kit
                .button_at(ui, button, &kit.say(super::rounds::title(&self.chest["rounds"])), Kind::Plain, true)
                .clicked()
            {
                self.rounds = true;
            }
        }
        if yes(&self.chest["village"]) {
            let place = Rect::from_min_size(hint.right_top() - vec2(170.0, 8.0), vec2(170.0, 28.0));
            if kit.button_at(ui, place, &kit.say("village.open"), Kind::Plain, true).clicked() {
                self.village = Some(String::new());
            }
        }
        if yes(&self.chest["vat"]) {
            let place = Rect::from_min_size(hint.right_top() - vec2(170.0, 8.0), vec2(170.0, 28.0));
            if kit.button_at(ui, place, &kit.say("vat.open"), Kind::Plain, true).clicked() {
                self.vat = Some(Default::default());
            }
        }
        if vehicle {
            let button = Rect::from_min_size(hint.left_top() - vec2(0.0, 8.0), vec2(150.0, 28.0));
            if kit.button_at(ui, button, &kit.say("bag.give_back"), Kind::Plain, true).clicked() {
                self.gave = true;
                next = Next::Wish(json!({"do": "give_back", "entity": self.chest_id}));
            }
        }
        let gives = &self.chest["gives"];
        let words = match (self.parcel, gives.is_null()) {
            (true, _) => kit.say("parcel.hint"),
            _ if yes(&self.chest["cellar"]) => kit.say("cellar.hint"),
            (_, true) => kit.say("bag.hint"),
            _ => {
                let (worth, each) = (num(&gives["worth"]), num(&gives["each"]).max(1.0));
                let n = |v: f64| kit.words.number(v, 0);
                let (soon, worth_, each_) = (n((worth / each).floor()), n(worth), n(each));
                let item = kit.words.name("item", text_of(&gives["item"]));
                let key = if worth < each { "bag.worth_more" } else { "bag.worth" };
                kit.words.with(key, &[("n", &soon), ("worth", &worth_), ("each", &each_), ("item", &item)])
            }
        };
        kit.write(ui.painter(), hint.center(), Align2::CENTER_CENTER, &words, SMALL, SOFT, Weight::Regular);
        let mut inside_ = cut_left(&mut room, columns as f32 * STEP + 6.0);
        room = cut_right(&mut room, (both - columns) as f32 * STEP + 6.0);

        let mut inside_foot = cut_bottom(&mut inside_, 36.0);
        let mut bag_foot = cut_bottom(&mut room, 36.0);
        // What a parcel or a horse carries lies as it was put in.
        let arranges = !self.parcel && !vehicle;
        for (foot, place, answer) in [(&mut inside_foot, self.chest_id, &self.chest), (&mut bag_foot, None, &self.bag)]
        {
            if !arranges && place.is_some() {
                continue;
            }
            let button = cut_right(foot, 74.0);
            foot.max.x -= 6.0;
            let stacks = list(&answer["stacks"]);
            let id = ui.scope_id().with(("sort", place));
            if ui.push_id(id, |ui| kit.button_at(ui, button, &kit.say("bag.sort"), Kind::Plain, true)).inner.clicked() {
                next = arrange(place, sorted(kit, stacks));
            }
        }
        for (way, title, place, answer, columns) in
            [("take", "bag.inside", inside_, &self.chest, columns), ("put", "bag.bag", room, &self.bag, both - columns)]
        {
            let movable = way == "put" || arranges;
            let touched = slots(ui, kit, place, title, answer, columns, None, movable);
            if let Some(order) = touched.moved.and_then(|(from, to)| moved(list(&answer["stacks"]), from, to)) {
                next = arrange(self.chest_id.filter(|_| way == "take"), order);
            }
            // Dragged over to the other side: all of it.
            let to = if way == "take" { room } else { inside_ };
            if let Some((i, _)) = touched.dropped.filter(|(_, at)| to.contains(*at) && !(self.parcel && way == "put")) {
                let stack = &answer["stacks"][i];
                let wish =
                    json!({"do": way, "entity": self.chest_id, "item": stack["item"], "amount": stack["amount"]});
                next = Next::Wish(wish);
            }
            // Nothing can be put into a parcel.
            if let Some((i, half)) = touched.pressed.filter(|_| !(self.parcel && way == "put")) {
                let stack = &answer["stacks"][i];
                let amount = num(&stack["amount"]);
                let amount = if half { (amount / 2.0).ceil() } else { amount };
                next = Next::Wish(
                    json!({"do": way, "entity": self.chest_id, "item": stack["item"], "amount": amount as u64}),
                );
            }
        }

        let held = list(&self.chest["stacks"]);
        let carried = list(&self.bag["stacks"]);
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
        if kit.button_at(ui, inside_foot, &kit.say("bag.take_all"), Kind::Main, !held.is_empty()).clicked() {
            self.all = Some(All::Taken);
            next = self.each("take", &items(held), held);
        }
        if !self.parcel {
            let store = kit.button_at(ui, bag_foot, &kit.say("bag.store_same"), Kind::Plain, !shared.is_empty());
            if store.clicked() {
                self.all = Some(All::Stored);
                next = self.each("put", &shared, carried);
            } else if shared.is_empty() {
                kit.tip(store, &kit.say("bag.store_same_none"));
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
        let title = kit.words.name("machine", text_of(&self.chest["machine"]));
        let w = kit.over(ui, &title, vec2(700.0, 300.0));
        let most = num(&self.chest["tank_l"]);
        inside(ui, w.room, "tank", |ui| {
            let stacks = list(&self.chest["stacks"]);
            if stacks.is_empty() {
                kit.text(ui, kit.say("bag.tank_empty"), BIG, TEXT, Weight::Medium);
            }
            for s in stacks {
                let (item, amount) = (text_of(&s["item"]), num(&s["amount"]));
                let (on, _) = ui.allocate_exact_size(vec2(ui.available_width(), 84.0), Sense::hover());
                let p = ui.painter();
                let picture = Rect::from_center_size(on.left_center() + vec2(40.0, 0.0), Vec2::splat(76.0));
                kit.draw_icon(p, &format!("item.{item}"), picture, Color32::WHITE);
                let left = pos2(picture.right() + 16.0, on.top() + 12.0);
                let name = kit.words.name("item", item);
                kit.write(p, left, Align2::LEFT_TOP, &name, BIG, HEAD, Weight::Bold);
                let words = kit.words.with(
                    "bag.tank_of",
                    &[("amount", &kit.words.amount(item, amount)), ("most", &kit.words.amount(item, most))],
                );
                kit.write(p, pos2(on.right(), left.y + 2.0), Align2::RIGHT_TOP, &words, BODY, TEXT, Weight::Bold);
                let bar = Rect::from_min_size(left + vec2(0.0, 34.0), vec2(on.right() - left.x, 20.0));
                kit.bar(p, bar, (amount / most.max(1.0)) as f32, CALM);
            }
            ui.add_space(8.0);
            kit.text(ui, kit.say("bag.tank_hint"), BODY, SOFT, Weight::Regular);
        });
        if w.closed {
            Next::Close
        } else {
            Next::Stay
        }
    }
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

/// Which filled slot the pointer is over, and which was pressed: with Shift or the right
/// button only half of it is meant.
struct Touched {
    near: Option<usize>,
    pressed: Option<(usize, bool)>,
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
        Self { near: None, pressed: None, moved: None, dropped: None, asks: false, at: Rect::NOTHING }
    }
}

/// Heading, how many slots are used, and the slots: first what is there, then the empty places.
fn slots(
    ui: &mut Ui,
    kit: &Kit,
    mut place: Rect,
    title: &str,
    answer: &Value,
    columns: usize,
    chosen: Option<&str>,
    movable: bool,
) -> Touched {
    let stacks = list(&answer["stacks"]);
    let count = slots_of(answer);
    let head = cut_top(&mut place, HEAD_ROOM - 12.0);
    inside(ui, head, title, |ui| kit.heading(ui, &kit.say(title)));
    let used = kit.words.with("bag.used", &[("n", &stacks.len().to_string()), ("slots", &count.to_string())]);
    // A parcel has no slots to run out of.
    if !yes(&answer["parcel"]) {
        let at = head.right_top() + vec2(-6.0, 5.0);
        kit.write(ui.painter(), at, Align2::RIGHT_TOP, &used, SMALL, SOFT, Weight::Medium);
    }
    let mut touched = Touched::default();
    scrolled(ui, place, &format!("{title} slots"), |ui| {
        touched = grid_of(ui, kit, title, answer, columns, SIDE, chosen, movable);
    });
    touched
}

/// The quiet ground of one place.
fn ground(p: &egui::Painter, on: Rect, lit: bool) {
    p.rect_filled(on, 0.0, m::faded(m::BONE, if lit { 0.1 } else { 0.045 }));
}

/// The slots themselves: first what is there, then the empty places.
#[allow(clippy::too_many_arguments)]
fn grid_of(
    ui: &mut Ui,
    kit: &Kit,
    title: &str,
    answer: &Value,
    columns: usize,
    side: f32,
    chosen: Option<&str>,
    movable: bool,
) -> Touched {
    let stacks = list(&answer["stacks"]);
    let count = slots_of(answer);
    let step = side + 7.0;
    let mut touched = Touched::default();
    let rows = count.div_ceil(columns);
    let all = ui.allocate_exact_size(vec2(columns as f32 * step, rows as f32 * step), Sense::hover()).0;
    for i in 0..count {
        let at = vec2((i % columns) as f32, (i / columns) as f32) * step;
        let on = Rect::from_min_size(all.min + at + vec2(2.0, 2.0), Vec2::splat(side));
        let Some(stack) = stacks.get(i) else {
            ground(ui.painter(), on, false);
            kit.look.plate(ui.painter(), "slot_empty", on);
            continue;
        };
        let item = text_of(&stack["item"]);
        let sense = if movable { Sense::click_and_drag() } else { Sense::click() };
        let r = ui.interact(on, ui.scope_id().with(i), sense);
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
        let p = ui.painter();
        let hot = chosen == Some(item);
        ground(p, on, hot);
        kit.look.plate(p, if hot { "slot_hot" } else { "slot" }, on);
        if r.hovered() || r.has_focus() {
            fine::glow(p, on.center(), Vec2::splat(side * 0.5), EMBER.gamma_multiply(0.25));
            touched.near = Some(i);
        }
        kit.draw_icon(p, &format!("item.{item}"), on.shrink(side * 0.1), Color32::WHITE);
        // The marks of others on what was stolen from them.
        let marked = || list(&answer["signs"]).iter().filter(|s| s["item"] == stack["item"] && !yes(&s["worn"]));
        let small = (side * 0.3).round();
        for (n, sign) in marked().take(3).enumerate() {
            let middle = on.min + Vec2::splat(small * 0.5 + 3.0) + vec2(n as f32 * (small + 2.0), 0.0);
            super::signs::draw(p, middle, sign, small);
        }
        kit.count(p, on.right_bottom() - vec2(6.0, 3.0), &kit.words.amount(item, num(&stack["amount"])));
        let name = kit.words.name("item", item);
        let marks: Vec<String> = marked().map(|s| super::signs::words(kit, "sign.goods", s)).collect();
        kit.speak(&r, &[&[format!("{title} {name}")][..], &marks].concat().join(", "), true);
        if r.clicked() || r.secondary_clicked() {
            touched.pressed = Some((i, r.secondary_clicked() || ui.input(|i| i.modifiers.shift)));
            touched.asks = r.secondary_clicked() || !ui.input(|i| i.pointer.any_released());
            touched.at = on;
        }
        let about = kit.words.text("item", item, "description");
        let mut tip = if about.is_empty() { name } else { format!("{name}. {about}") };
        marks.iter().for_each(|mark| tip = format!("{tip}\n{mark}"));
        kit.tip(r, &tip);
    }
    touched
}

/// Gives the fuller side more columns, so that both end up about as high. The columns of the
/// chest, and how many rows are in sight.
fn share_columns(chest: usize, bag: usize, both: usize) -> (usize, usize) {
    let rows = |c: usize| chest.div_ceil(c).max(bag.div_ceil(both - c));
    let best = (FEWEST_COLUMNS..=both - FEWEST_COLUMNS).min_by_key(|c| rows(*c)).unwrap_or(both / 2);
    (best, rows(best).clamp(3, MOST_ROWS))
}

fn slots_of(answer: &Value) -> usize {
    (num(&answer["slots"]) as usize).max(list(&answer["stacks"]).len())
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
