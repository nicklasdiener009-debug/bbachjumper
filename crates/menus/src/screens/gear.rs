//! What to fight with and what to wear: the player as they stand, what there is for one place of the body, and what
//! it does. A change holds at once; the core refuses it while a sword is drawn nearby.

use super::forge::{extras, plies_name, tint, Bench, Making, Suit};
use super::parts::Fitting;
use super::smith::{Looks, Pace, Smithing, Step};
use crate::kit::*;
use crate::look::*;
use crate::{Door, Next, Want};
use egui::{pos2, vec2, Align2, Color32, Painter, Rect, Sense, Stroke, Ui, Vec2};
use serde_json::{json, Value};

/// The weapon and the eight places of armour in the order of the core, with their names in `text/gear.json`.
pub(super) const PLACES: [&str; 9] = ["weapon", "head", "body", "limbs", "shoulders", "arms", "hands", "belt", "feet"];
/// The further places of armour begin here: the code of gear doesn't hold them, their own pieces are put on by tag.
const FURTHER: usize = 4;
/// The second weapon, as a place to open beside those of `PLACES`.
const SECOND: usize = 9;
/// The places as they stand beside the figure, two in a row.
const GRID: [usize; 10] = [0, SECOND, 1, 4, 2, 5, 3, 6, 8, 7];
/// As `ff-combat` counts them: the name here, and the one in the balance data.
pub(super) const WEAPONS: [(&str, &str); 11] = [
    ("longsword", "weapon"),
    ("axe", "axe"),
    ("mace", "mace"),
    ("dagger", "dagger"),
    ("fists", "fists"),
    ("bow", "bow"),
    ("shield", "shield"),
    ("gale", "gale"),
    ("frost", "frost"),
    ("ember", "ember"),
    ("crossbow", "crossbow"),
];
pub(super) const MAKES: [&str; 4] = ["work", "padded", "riveted", "plate"];
/// What there is without making it.
const FREE: [&str; 4] = ["", "arms.work_cap", "arms.work_coat", "arms.work_hose"];
/// Where bare hands stand among the weapons.
const FISTS: u64 = 4;
/// The bit of the weapon that says it is a fine one, as `ff-combat` sets it.
const FINE: u64 = 0x80;

#[derive(Default)]
pub struct Gear {
    /// The weapon and what is worn in each place of `PLACES`: which weapon, or the make of armour.
    worn: [u64; 9],
    /// What the armour of each place from the head on is of, see `Suit`.
    plies: [u32; 8],
    /// The second weapon: its tag, and the own weapons that can be it.
    second: Value,
    /// The weapon in the hand is a made one, and of these parts, see `Way`.
    fine: bool,
    parts: u32,
    /// The weapons and the armour that the player owns, and the goods that new ones take, as the core answered.
    weapons: Vec<Value>,
    pub(super) goods: Value,
    /// What is being put together, while the workshop is open.
    making: Option<Making>,
    /// Components being chosen for what was put together there.
    fitting: Option<Fitting>,
    /// The piece in the fire or under the hammer.
    smith: Option<(Smithing, Looks)>,
    /// What the core has said that pieces of these parts are like, and those that it shall be asked about.
    known: Vec<((u64, u32), Value)>,
    missing: std::cell::RefCell<Vec<(u64, u32)>>,
    /// The same for the weapon in the hand.
    in_hand: Value,
    look: [u8; 9],
    /// How near the figure is looked at.
    close: crate::figure::Close,
    /// What there is of every good that gear is put on from, as the core answered.
    armory: Vec<Value>,
    /// The balance numbers of fights.
    pub(super) numbers: Value,
    /// The place whose choices are shown.
    open: usize,
    /// The choice that was pressed there, which the detail stays on. None: what is worn.
    looked: Option<u64>,
}

/// A weapon to compare: which one, and what it is made of, as the core packs it. None: a plain one.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Way {
    pub weapon: u64,
    pub parts: Option<u32>,
}

/// One line of numbers in the detail: its name, how long its bar is, that of what is worn now, and the number in words.
pub(super) struct Fact {
    pub name: &'static str,
    part: f64,
    now: f64,
    pub words: String,
    bad: bool,
    /// How much more or less than what is worn, with its sign, and whether that is better.
    pub more: Option<(String, bool)>,
}

impl Gear {
    pub fn refresh(&mut self, door: &dyn Door) {
        let missing = self.missing.take();
        let mut answer = door.ask(&json!({"ask": "gear", "show": missing}));
        for (asked, like) in missing.into_iter().zip(answer["shown"].as_array().into_iter().flatten()) {
            self.known.push((asked, like.clone()));
        }
        self.in_hand = answer["held"].take();
        let gear: [u32; 5] = std::array::from_fn(|i| answer["gear"][i].as_u64().unwrap_or(0) as u32);
        self.fine = u64::from(gear[0]) & FINE != 0;
        self.worn = [0; 9];
        self.plies = [0; 8];
        self.worn[0] = u64::from(gear[0]) & !FINE;
        // what a piece of armour is of stands above its make
        for (n, g) in gear.into_iter().enumerate().take(FURTHER).skip(1) {
            (self.worn[n], self.plies[n - 1]) = (u64::from(g) & 3, g >> 2);
        }
        self.parts = gear[4];
        self.second = answer["second"].take();
        self.weapons = answer["weapons"].as_array().cloned().unwrap_or_default();
        self.goods = answer["goods"].take();
        self.armory = answer["armory"].as_array().cloned().unwrap_or_default();
        for one in answer["further"].as_array().into_iter().flatten() {
            let place = num(&one["sets"]) as usize;
            if one["on"] == true && (FURTHER..PLACES.len()).contains(&place) {
                (self.worn[place], self.plies[place - 1]) = (num(&one["choice"]) as u64, num(&one["parts"]) as u32);
            }
            self.armory.push(one.clone());
        }
        self.numbers = answer["numbers"].take();
        let answer = door.ask(&json!({"ask": "character"}));
        self.look = std::array::from_fn(|i| answer["look"][i].as_u64().unwrap_or(0) as u8);
        if let Some(fitting) = &mut self.fitting {
            fitting.refresh(door);
        }
    }

    /// What the core told of the goods that a choice takes. None: it is free.
    pub(super) fn of(&self, place: usize, choice: u64) -> Option<&Value> {
        self.armory.iter().find(|a| a["sets"] == place as u64 && a["choice"] == choice)
    }

    /// The player has the made piece, worn before or in the bag.
    fn made(&self, place: usize, choice: u64) -> Option<&Value> {
        self.of(place, choice).filter(|of| num(&of["own"]) + num(&of["bag"]) > 0.0)
    }

    /// What the core says that it is like: its class, its tier and its numbers. Null until it has answered.
    fn like(&self, what: u64, parts: u32) -> &Value {
        if let Some((_, like)) = self.known.iter().find(|(of, _)| *of == (what, parts)) {
            return like;
        }
        let mut missing = self.missing.borrow_mut();
        if !missing.contains(&(what, parts)) {
            missing.push((what, parts));
        }
        &Value::Null
    }

    /// Its class and tier, which the core also tells of every own piece.
    fn kind(&self, what: u64, parts: u32) -> (u64, u64) {
        let own = self.weapons.iter().find(|w| w["weapon"] == what && w["parts"] == parts);
        let of = own.unwrap_or_else(|| self.like(what, parts));
        (of["class"].as_u64().unwrap_or(1), of["tier"].as_u64().unwrap_or(0))
    }

    /// "Oak Hatchet", or only "Axe" for a plain one.
    pub(super) fn name_of(&self, kit: &Kit, way: Way) -> String {
        let weapon = WEAPONS[way.weapon as usize % 11].0;
        let Some(parts) = way.parts else { return kit.say(&format!("gear.{weapon}")) };
        let weapon = match self.kind(way.weapon, parts).0 {
            0 => kit.say(&format!("gear.light.{weapon}")),
            2 => kit.say(&format!("gear.heavy.{weapon}")),
            _ => kit.say(&format!("gear.{weapon}")),
        };
        kit.words.with("gear.made", &[("head", &super::forge::head_name(kit, parts)), ("weapon", &weapon)])
    }

    /// "Heavy Bronze Riveted Shirt" of the goods that it counts as.
    pub(super) fn suit_name(&self, kit: &Kit, suit: Suit) -> String {
        let name = self.name(kit, suit.place, suit.make);
        if suit.make == 0 || suit.plies == 0 {
            return name;
        }
        let made = [("head", super::forge::shell_name(kit, suit)), ("weapon", name)];
        let made = kit.words.with("gear.made", &made.each_ref().map(|(gap, words)| (*gap, words.as_str())));
        match self.kind(suit.what(), suit.plies).0 {
            0 => kit.words.with("gear.light", &[("of", &made)]),
            2 => kit.words.with("gear.heavy", &[("of", &made)]),
            _ => made,
        }
    }

    fn number(&self, id: &str) -> Option<f64> {
        self.numbers[format!("fight_{id}")].as_f64()
    }

    /// What there is of the goods it takes, in words. None: nothing is needed, or a plain weapon.
    fn holds(&self, kit: &Kit, place: usize, choice: u64) -> Option<String> {
        let of = self.of(place, choice)?;
        let number = |key: &str| num(&of[key]).to_string();
        if num(&of["own"]) > 1.0 {
            return Some(kit.words.with("gear.several", &[("n", &number("own"))]));
        }
        let gaps = [("left", number("left")), ("n", number("bag")), ("team", number("mark"))];
        let gaps = gaps.each_ref().map(|(gap, words)| (*gap, words.as_str()));
        let key = match (num(&of["own"]) > 0.0, num(&of["mark"]) > 0.0, num(&of["bag"]) > 0.0) {
            (true, true, _) => "gear.theirs",
            (true, false, _) => "gear.own",
            (false, _, true) => "gear.bag",
            _ if place == 0 && self.free() => "gear.plain",
            // Its lines say that it is still to be made.
            _ => return None,
        };
        Some(kit.words.with(key, &gaps))
    }

    /// Plain weapons are for everybody. Else only bare hands are.
    fn free(&self) -> bool {
        self.number("weapons_are_made").unwrap_or(0.0) == 0.0
    }

    /// What is in the hand.
    fn held(&self) -> Way {
        Way { weapon: self.worn[0], parts: self.fine.then_some(self.parts) }
    }

    /// What the core shall be told that is worn: `weapon` in the hand, or as it is.
    fn wish(&self, weapon: Option<Way>) -> [u64; 5] {
        let way = weapon.unwrap_or_else(|| self.held());
        let mut gear = [way.weapon, 0, 0, 0, way.parts.unwrap_or(0).into()];
        gear[0] |= if way.parts.is_some() { FINE } else { 0 };
        for (n, g) in gear.iter_mut().enumerate().take(FURTHER).skip(1) {
            *g = self.worn[n] | u64::from(self.plies[n - 1]) << 2;
        }
        gear
    }

    /// The same for the open place, which is one of armour.
    fn dress(&self, make: u64, plies: u32) -> Next {
        if self.open >= FURTHER {
            return self.put_further(make, plies);
        }
        let mut gear = self.wish(None);
        gear[self.open] = make | u64::from(plies) << 2;
        Next::Wishes(vec![json!({"do": "equip", "gear": gear})])
    }

    /// In a further place an own piece goes on or comes off by its tag. Of those that are alike the most worn one.
    fn put_further(&self, make: u64, plies: u32) -> Next {
        let shown = if make == 0 { self.worn[self.open] } else { make };
        let Some(of) = self.of(self.open, shown) else { return Next::Stay };
        // None of the own: one of the factory's from the bag.
        if make > 0 && num(&of["own"]) == 0.0 {
            return Next::Wishes(vec![json!({"do": "parts_don", "item": of["item"]})]);
        }
        let pieces = of["pieces"].as_array().into_iter().flatten();
        let like = pieces.filter(|p| make > 0 && num(&p["parts"]) as u32 == plies);
        let tag = like
            .min_by_key(|p| num(&p["left"]) as u64)
            .map_or_else(|| num(&of["tag"]) as u64, |p| num(&p["tag"]) as u64);
        Next::Wishes(vec![json!({"do": "parts_wear", "piece": tag, "on": make > 0})])
    }

    fn choices(place: usize) -> usize {
        if place == 0 {
            WEAPONS.len()
        } else {
            MAKES.len()
        }
    }

    fn short(kit: &Kit, place: usize, choice: u64) -> String {
        // There are no work clothes for the further places.
        if place >= FURTHER && choice == 0 {
            return kit.say("gear.none");
        }
        let name = if place == 0 { WEAPONS[choice as usize % 11].0 } else { MAKES[choice as usize % 4] };
        kit.say(&format!("gear.{name}"))
    }

    pub(super) fn name(&self, kit: &Kit, place: usize, choice: u64) -> String {
        match self.of(place, choice).filter(|_| place != 0 || self.made(place, choice).is_some()) {
            Some(of) => kit.words.name("item", text_of(&of["item"])),
            None if (1..FURTHER).contains(&place) && choice == 0 => kit.say(&format!("gear.free.{}", PLACES[place])),
            None => Self::short(kit, place, choice),
        }
    }

    pub(super) fn picture(&self, place: usize, choice: u64) -> String {
        match self.of(place, choice).filter(|_| place != 0 || self.made(place, choice).is_some()) {
            Some(of) => format!("item.{}", text_of(&of["item"])),
            // It has no drawing of its own.
            None if place == 0 && choice == 10 => "item.repeating_crossbow".to_owned(),
            None if place == 0 => format!("arms.{}", WEAPONS[choice as usize % 11].0),
            None => FREE.get(place).copied().unwrap_or_default().to_owned(),
        }
    }

    /// The goods of what is being put together, if components can be fitted to them.
    pub(super) fn goods_of(&self, making: Making) -> Option<String> {
        let (place, choice) = match making {
            Making::Weapon(way) => (0, way.weapon),
            Making::Armour(suit) => (suit.place, suit.make),
        };
        let item = text_of(&self.of(place, choice)?["item"]);
        (!item.is_empty()).then(|| item.to_owned())
    }

    fn fit(&self, kit: &Kit, making: Making) -> Option<Fitting> {
        let item = self.goods_of(making)?;
        let base = match making {
            Making::Weapon(way) => way.parts.unwrap_or_default(),
            Making::Armour(suit) => suit.plies,
        };
        let looks = self.looks(kit, making);
        let sewn = matches!(making, Making::Armour(suit) if suit.make == 1);
        Some(Fitting::new(item, base, sewn, looks.name, looks.picture, looks.tint))
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        match self.paint(ui, kit) {
            // something was looked at that the core has to be asked about
            Next::Stay if !self.missing.borrow().is_empty() => Next::Ask,
            Next::Stay if self.fitting.as_ref().is_some_and(Fitting::changed) => Next::Ask,
            next => next,
        }
    }

    fn paint(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("gear.title"), vec2(1140.0, 676.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let whole = room.width();
        let foot = cut_bottom(&mut room, 26.0);
        let p = ui.painter().clone();
        if let Some((smithing, looks)) = &mut self.smith {
            kit.write_in(&p, foot.min + vec2(0.0, 8.0), whole, &kit.say("smith.about"), SMALL, SOFT, Weight::Regular);
            match smithing.show(ui, kit, room, &Pace::read(&self.numbers), looks) {
                Step::Goes => {}
                Step::Sounds(sound) => next = Next::Want(Want::Sound(sound)),
                Step::Made(work) => {
                    let wish = json!({"do": "forge", "weapon": smithing.what, "parts": smithing.parts, "work": work});
                    next = Next::Wishes(vec![wish]);
                }
                Step::Over => (self.smith, self.making) = (None, None),
                Step::Left => self.smith = None,
            }
            return next;
        }
        if let Some(fitting) = &mut self.fitting {
            kit.write_in(
                &p,
                foot.min + vec2(0.0, 8.0),
                whole,
                &kit.say("gear.parts.about"),
                SMALL,
                SOFT,
                Weight::Regular,
            );
            let (next, back) = fitting.show(ui, kit, room, &self.numbers);
            if back {
                self.fitting = None;
            }
            return if back { Next::Stay } else { next };
        }
        if let Some(making) = self.making {
            let detail = cut_right(&mut room, whole * 0.275);
            room.max.x -= 14.0;
            let (making, about) = match making {
                Making::Weapon(way) => {
                    let (way, about) = self.workshop(ui, kit, room, way);
                    (Making::Weapon(way), about)
                }
                Making::Armour(suit) => {
                    let (suit, about) = self.armoury(ui, kit, room, suit);
                    (Making::Armour(suit), about)
                }
            };
            self.making = Some(making);
            kit.write_in(&p, foot.min + vec2(0.0, 8.0), whole, &about, SMALL, SOFT, Weight::Regular);
            match self.bench(ui, kit, detail, making) {
                Some(Bench::Back) => self.making = None,
                Some(Bench::Make(smithing)) => self.smith = Some((smithing, self.looks(kit, making))),
                Some(Bench::Fit) => self.fitting = self.fit(kit, making),
                None => {}
            }
            return next;
        }
        let figure = cut_left(&mut room, whole * 0.17);
        let places = cut_left(&mut room, whole * 0.24);
        let detail = cut_right(&mut room, whole * 0.275);
        self.figure(ui, kit, figure);
        self.places(ui, kit, places);
        room.max.x -= 8.0;
        if self.open == SECOND {
            return self.seconds(ui, kit, room.union(detail)).unwrap_or(next);
        }
        let (pressed, twice) = self.cards(ui, kit, room);
        self.looked = pressed.or(self.looked);
        let shown = self.looked.unwrap_or(self.worn[self.open]);
        if let Some(choice) = twice {
            next = self.take(choice).unwrap_or(next);
        }
        match self.detail(ui, kit, detail, shown) {
            Some(Pressed::Put) => next = self.take(shown).unwrap_or(next),
            Some(Pressed::Mend(item)) => next = Next::Wishes(vec![json!({"do": "mend", "item": item})]),
            Some(Pressed::Take(way)) => {
                next = Next::Wishes(vec![json!({"do": "equip", "gear": self.wish(Some(way))})]);
            }
            Some(Pressed::Dress(make, plies)) => next = self.dress(make, plies),
            Some(Pressed::Workshop(making)) => self.making = Some(making),
            None => {}
        }
        next
    }

    fn figure(&mut self, ui: &Ui, kit: &Kit, room: Rect) {
        let p = ui.painter();
        let mut inner = room.shrink2(vec2(6.0, 10.0));
        let foot = cut_bottom(&mut inner, 26.0);
        let slows: f64 = (1..4).map(|place| self.suit_worn(place).map_or(0.0, |s| self.fact(s, "slows"))).sum();
        if slows > 0.0 {
            let words = kit.words.with("gear.slows", &[("n", &slows.to_string())]);
            kit.write(p, foot.center_bottom(), Align2::CENTER_BOTTOM, &words, SMALL, SOFT, Weight::Medium);
        }
        let window = kit.look.figure.place(inner);
        crate::fine::glow(p, window.center(), window.size() * 0.62, GOLD.gamma_multiply(0.16));
        // The wheel brings the figure nearer, pulling it moves to another part of it.
        let touch = ui.interact(window, ui.scope_id().with("figure"), Sense::click_and_drag());
        if let Some(at) = touch.hover_pos() {
            let turned = ui.input(|i| i.smooth_scroll_delta().y);
            if turned != 0.0 {
                self.close.wheel(window, at, turned / crate::c::NOTCH);
            }
        }
        if touch.dragged() {
            self.close.drag(window, touch.drag_delta());
        }
        let on = self.close.place(window);
        let cut = p.with_clip_rect(window.intersect(p.clip_rect()));
        kit.look.figure.paint(&cut, on, self.look, [self.worn[1], self.worn[2], self.worn[3]], 1.0);
        // A press on the body shows what there is for that part of it.
        if let Some(at) = touch.interact_pointer_pos().filter(|_| touch.clicked()) {
            self.open = match (at.y - on.top()) / on.height() {
                y if y < 0.19 => 1,
                y if y < 0.56 => 2,
                _ => 3,
            };
            self.looked = None;
        }
    }

    /// The three places of old are always there; a further one once the game has goods for it.
    pub(super) fn has_place(&self, place: usize) -> bool {
        place < FURTHER || self.armory.iter().any(|a| a["sets"] == place as u64)
    }

    /// The places, each with what is on it.
    fn places(&mut self, ui: &Ui, kit: &Kit, room: Rect) {
        let room = room.shrink2(vec2(8.0, 0.0));
        let size = vec2((room.width() - 8.0) / 2.0, (room.height() - 32.0) / 5.0);
        let shown: Vec<usize> = GRID.into_iter().filter(|i| *i == SECOND || self.has_place(*i)).collect();
        for (n, i) in shown.into_iter().enumerate() {
            let at = vec2((n % 2) as f32 * (size.x + 8.0), (n / 2) as f32 * (size.y + 8.0));
            let on = Rect::from_min_size(room.min + at, size);
            let kind = if self.open == i { Card::Chosen } else { Card::Plain };
            let name = kit.say(&format!("gear.{}", PLACES.get(i).unwrap_or(&"second")));
            if kit.card(ui, on, ui.scope_id().with(("place", i)), &name, kind).clicked() {
                (self.open, self.looked) = (i, None);
            }
            let p = ui.painter();
            let inner = on.shrink2(vec2(6.0, 5.0));
            kit.write_in(p, inner.min, inner.width(), &name, SMALL, SOFT, Weight::Medium);
            let side = (size.y - 52.0).min(inner.width());
            let picture =
                Rect::from_center_size(pos2(on.center().x, inner.top() + 16.0 + side / 2.0), Vec2::splat(side));
            let foot = pos2(inner.left(), inner.bottom() - 20.0);
            let (key, tint, words, left) = if i == SECOND {
                let Some(way) = self.second_way() else {
                    kit.write_in(p, foot, inner.width(), &kit.say("gear.none"), SMALL, SOFT, Weight::Regular);
                    continue;
                };
                (self.picture_of(way), tint(way), self.name_of(kit, way), None)
            } else if i >= FURTHER && self.worn[i] == 0 {
                kit.write_in(p, foot, inner.width(), &kit.say("gear.none"), SMALL, SOFT, Weight::Regular);
                continue;
            } else {
                let plain = i == 0 && !self.fine;
                let key = if plain {
                    format!("arms.{}", WEAPONS[self.worn[0] as usize % 11].0)
                } else {
                    self.picture(i, self.worn[i])
                };
                let color =
                    if i == 0 { tint(self.held()) } else { self.suit_worn(i).map_or(Color32::WHITE, Suit::tint) };
                let words = match i {
                    0 => self.name_of(kit, self.held()),
                    _ => self.suit_worn(i).map_or_else(|| self.name(kit, i, 0), |suit| self.suit_name(kit, suit)),
                };
                (key, color, words, self.left(i).filter(|_| !plain))
            };
            kit.draw_icon(p, &key, picture, tint);
            kit.write_in(p, foot, inner.width(), &words, SMALL, TEXT, Weight::Bold);
            if let Some(part) = left {
                let bar = Rect::from_min_max(
                    pos2(inner.left(), inner.bottom() - 2.0),
                    pos2(inner.right(), inner.bottom() + 2.0),
                );
                kit.bar(p, bar, part, if part < 0.25 { BAD } else { SOFT });
            }
        }
    }

    /// The own weapon that is the second one, as the screen names and draws it.
    fn second_way(&self) -> Option<Way> {
        let on = num(&self.second["on"]);
        let own = self.second["own"].as_array()?.iter().find(|w| on > 0.0 && num(&w["tag"]) == on)?;
        Some(Way { weapon: num(&own["weapon"]) as u64, parts: Some(num(&own["parts"]) as u32) })
    }

    /// The own weapons that can wait as the second one, and the change to it.
    fn seconds(&self, ui: &Ui, kit: &Kit, mut room: Rect) -> Option<Next> {
        let head = cut_top(&mut room, 30.0);
        let words = kit.say("gear.for.second");
        kit.write(ui.painter(), head.min, Align2::LEFT_TOP, &words, 18.0, HEAD, Weight::Bold);
        room.min.y += 8.0;
        let mut next = None;
        let foot = cut_bottom(&mut room, 38.0);
        let button = Rect::from_min_size(foot.min, vec2(260.0, foot.height()));
        let waits = self.second_way().is_some();
        if kit.button_at(ui, button, &kit.say("gear.change"), Kind::Main, waits).clicked() && waits {
            next = Some(Next::Wishes(vec![json!({"do": "parts_change"})]));
        }
        room.max.y -= 8.0;
        let own: Vec<&Value> = self.second["own"].as_array().into_iter().flatten().collect();
        if own.is_empty() {
            let words = kit.say("gear.second.none");
            kit.write_in(ui.painter(), room.min, room.width(), &words, BODY, SOFT, Weight::Regular);
        }
        let size = vec2((room.width() - 20.0) / 3.0, 62.0);
        for (n, w) in own.into_iter().enumerate().take(18) {
            let at = vec2((n % 3) as f32 * (size.x + 10.0), (n / 3) as f32 * (size.y + 8.0));
            let on = Rect::from_min_size(room.min + at, size);
            let way = Way { weapon: num(&w["weapon"]) as u64, parts: Some(num(&w["parts"]) as u32) };
            let words = self.name_of(kit, way);
            let is = num(&w["tag"]) == num(&self.second["on"]);
            let card = if is { Card::Chosen } else { Card::Plain };
            if kit.card(ui, on, ui.scope_id().with(("second", n)), &words, card).clicked() {
                let wish = json!({"do": "parts_second", "piece": num(&w["tag"]) as u64, "on": !is});
                next = Some(Next::Wishes(vec![wish]));
            }
            let p = ui.painter();
            let inner = on.shrink2(vec2(8.0, 6.0));
            let icon = Rect::from_min_size(inner.min, Vec2::splat(44.0));
            kit.draw_icon(p, &self.picture_of(way), icon, tint(way));
            let text = pos2(icon.right() + 8.0, inner.top());
            kit.write_in(p, text, inner.right() - text.x, &words, SMALL, TEXT, Weight::Bold);
            let bar = Rect::from_min_max(pos2(text.x, inner.bottom() - 5.0), inner.max);
            let part = (num(&w["left"]) / num(&w["full"]).max(1.0)) as f32;
            kit.bar(p, bar, part, if part < 0.25 { BAD } else { SOFT });
        }
        next
    }

    /// What is worn at this place of the body, if that is armour.
    fn suit_worn(&self, place: usize) -> Option<Suit> {
        let make = self.worn[place];
        (make > 0).then(|| Suit { place, make, plies: self.plies[place - 1] })
    }

    fn fact(&self, suit: Suit, name: &str) -> f64 {
        num(&self.like(suit.what(), suit.plies)["facts"][name])
    }

    /// The place of the body that an own piece is for: armour counts from 16, four for each place.
    fn place_of(&self, piece: &Value) -> usize {
        match num(&piece["weapon"]) as usize {
            what @ 16.. => (what - 16) / 4 + 1,
            _ => 0,
        }
    }

    /// How much of the piece in use is left. None: it doesn't wear.
    fn left(&self, place: usize) -> Option<f32> {
        let used = |w: &&Value| w["held"] == true && self.place_of(w) == place;
        if let Some(used) = self.weapons.iter().find(used) {
            return Some((num(&used["left"]) / num(&used["full"]).max(1.0)).clamp(0.0, 1.0) as f32);
        }
        let of = self.of(place, self.worn[place]).filter(|of| num(&of["own"]) > 0.0)?;
        let full = "gear_wear_armour";
        Some((num(&of["left"]) / self.numbers[full].as_f64()?.max(1.0)).clamp(0.0, 1.0) as f32)
    }

    /// Whether this choice of the open place is there to be held or worn, and isn't yet.
    fn ready(&self, choice: u64) -> bool {
        let there = self.of(self.open, choice).is_none() || self.made(self.open, choice).is_some();
        if self.worn[self.open] != choice {
            return there || self.open == 0 && self.free();
        }
        // Taking the plain weapon again takes up a fine one that has come into the bag.
        self.open == 0 && !self.fine && self.made(0, choice).is_some()
    }

    fn take(&self, choice: u64) -> Option<Next> {
        if !self.ready(choice) {
            return None;
        }
        if self.open != 0 {
            return Some(self.dress(choice, self.likely_plies(choice)));
        }
        let gear = self.wish(Some(Way { weapon: choice, parts: None }));
        Some(Next::Wishes(vec![json!({"do": "equip", "gear": gear})]))
    }

    /// What there is for the open place. One press looks at it, two take it. Says which one was pressed
    /// once, and which one twice.
    fn cards(&self, ui: &Ui, kit: &Kit, mut room: Rect) -> (Option<u64>, Option<u64>) {
        let head = cut_top(&mut room, 30.0);
        let p = ui.painter().clone();
        let words = kit.say(&format!("gear.for.{}", PLACES[self.open]));
        kit.write(&p, head.min, Align2::LEFT_TOP, &words, 18.0, HEAD, Weight::Bold);
        room.min.y += 8.0;
        let count = Self::choices(self.open);
        let (across, down) = if self.open == 0 { (3, 4) } else { (2, 2) };
        let gap = 10.0;
        let size = vec2(
            (room.width() - gap * (across as f32 - 1.0)) / across as f32,
            ((room.height() - gap * (down as f32 - 1.0)) / down as f32).min(210.0),
        );
        let (mut pressed, mut twice) = (None, None);
        let shown = self.looked.unwrap_or(self.worn[self.open]);
        for n in 0..count as u64 {
            let (x, y) = ((n as usize % across) as f32, (n as usize / across) as f32);
            let on = Rect::from_min_size(room.min + vec2(x * (size.x + gap), y * (size.y + gap)), size);
            let short = Self::short(kit, self.open, n);
            let worn = self.worn[self.open] == n;
            let kind = if worn { Card::Chosen } else { Card::Plain };
            let r = kit.card(ui, on, ui.scope_id().with(("choice", self.open, n)), &short, kind);
            if r.clicked() {
                pressed = Some(n);
            }
            if r.double_clicked() {
                twice = Some(n);
            }
            let missing = (self.open != 0 || !self.free())
                && self.of(self.open, n).is_some()
                && self.made(self.open, n).is_none();
            let holds =
                self.holds(kit, self.open, n).filter(|_| self.open != 0 || !self.free() || self.made(0, n).is_some());
            let inner = on.shrink2(vec2(8.0, 6.0));
            let under = if holds.is_some() { 38.0 } else { 22.0 };
            let side = (inner.height() - under).min(inner.width());
            let middle = pos2(on.center().x, inner.top() + (inner.height() - under) / 2.0);
            let at = Rect::from_center_size(middle, Vec2::splat(side));
            // What is still to be made is lines, and as good as clear where it has none.
            let lines = self
                .of(self.open, n)
                .filter(|_| missing)
                .is_some_and(|of| kit.look.pieces.outline(&p, &format!("item.{}", text_of(&of["item"])), at, 0.9));
            let clear = if lines {
                25
            } else if missing {
                130
            } else {
                255
            };
            kit.draw_icon(&p, &self.picture(self.open, n), at, Color32::from_white_alpha(clear));
            let name = pos2(on.center().x, inner.bottom() - under + 20.0);
            let ink = if missing { SOFT } else { TEXT };
            let size = if size.x < 100.0 { SMALL } else { BODY };
            kit.write(&p, name, Align2::CENTER_BOTTOM, &short, size, ink, Weight::Bold);
            if let Some(words) = holds {
                kit.write(&p, inner.center_bottom(), Align2::CENTER_BOTTOM, &words, 13.0, SOFT, Weight::Regular);
            }
            if shown == n && !worn {
                p.line_segment([on.left_bottom(), on.right_bottom()], Stroke::new(2.0, TEXT));
            }
            if r.hovered() {
                kit.tip(r, &self.brief(kit, n, &short));
            }
        }
        (pressed, twice)
    }

    /// A choice in a few lines: its name and its first numbers, beside what is worn.
    fn brief(&self, kit: &Kit, choice: u64, name: &str) -> String {
        let (like, now) = if self.open == 0 {
            let way = self.likely(choice);
            (way.parts.map_or(&Value::Null, |parts| self.like(choice, parts)), &self.in_hand)
        } else {
            let suit = Suit { place: self.open, make: choice, plies: self.likely_plies(choice) };
            let like = if choice == 0 { &Value::Null } else { self.like(suit.what(), suit.plies) };
            (like, self.suit_worn(self.open).map_or(&Value::Null, |s| self.like(s.what(), s.plies)))
        };
        let mut lines = vec![name.to_owned()];
        // Walking stands first of a weapon and says least.
        for fact in facts(kit, like, now).iter().filter(|f| f.name != "walking").take(3) {
            let more = fact.more.as_ref().map_or(String::new(), |(n, _)| format!(" ({n})"));
            lines.push(format!("{} {}{more}", kit.say(&format!("gear.fact.{}", fact.name)), fact.words));
        }
        lines.join("\n")
    }

    /// What the shown choice does, beside what is worn now.
    fn detail(&self, ui: &mut Ui, kit: &Kit, place: Rect, shown: u64) -> Option<Pressed> {
        let mut room = kit.hollow(ui.painter(), place);
        let mut pressed = None;
        let worn = shown == self.worn[self.open];
        let ready = self.ready(shown);
        if ready {
            let foot = cut_bottom(&mut room, 38.0);
            let key = match (self.open, shown) {
                (0, FISTS) => "gear.empty_hands",
                (0, _) => "bag.act.hold",
                (_, 0) => "gear.off",
                _ => "bag.act.wear",
            };
            if kit.button_at(ui, foot, &kit.say(key), Kind::Main, true).clicked() {
                pressed = Some(Pressed::Put);
            }
            room.max.y -= 8.0;
        }
        // One thing at a time is the one to do.
        let make = if ready { Kind::Plain } else { Kind::Main };
        if self.open == 0 && (worn || self.of(0, shown).is_some() && !self.free() || self.made(0, shown).is_some()) {
            let foot = cut_bottom(&mut room, 38.0);
            // whoever has bare hands begins with a longsword
            let weapon = if self.of(0, shown).is_some() { shown } else { 0 };
            if kit.button_at(ui, foot, &kit.say("gear.workshop"), make, true).clicked() {
                let way = Way { weapon, parts: Some(self.at_hand(weapon)) };
                pressed = Some(Pressed::Workshop(Making::Weapon(way)));
            }
            room.max.y -= 8.0;
        }
        if self.open != 0 {
            let foot = cut_bottom(&mut room, 38.0);
            if kit.button_at(ui, foot, &kit.say("gear.armoury"), make, true).clicked() {
                let suit = self.suit_at_hand(self.open, shown.max(1));
                pressed = Some(Pressed::Workshop(Making::Armour(suit)));
            }
            room.max.y -= 8.0;
        }
        let on = self.of(self.open, shown).filter(|_| worn && (self.open != 0 || self.fine));
        if let Some((item, cost)) = on.and_then(|of| mending(kit, of)) {
            let foot = cut_bottom(&mut room, 60.0);
            let words = kit.words.with("gear.mend_for", &[("cost", &cost)]);
            kit.write_in(ui.painter(), foot.min, foot.width(), &words, SMALL, SOFT, Weight::Regular);
            let button = Rect::from_min_max(pos2(foot.left(), foot.bottom() - 36.0), foot.max);
            if kit.button_at(ui, button, &kit.say("gear.mend"), Kind::Plain, true).clicked() {
                pressed = Some(Pressed::Mend(item));
            }
            room.max.y -= 6.0;
        }
        if self.open == 0 {
            pressed = self.own(ui, kit, &mut room, shown).or(pressed);
            let way = if worn { self.held() } else { self.likely(shown) };
            let holds = self.holds(kit, 0, shown);
            self.describe(ui, kit, room, way, holds);
            return pressed;
        }
        let plies = if worn { self.plies[self.open - 1] } else { self.likely_plies(shown) };
        let suit = Suit { place: self.open, make: shown, plies };
        if shown != 0 {
            pressed = self.own(ui, kit, &mut room, suit.what()).or(pressed);
        }
        self.describe_armour(ui, kit, room, suit, self.holds(kit, self.open, shown));
        pressed
    }

    /// A piece of armour and what it does, beside what is worn there.
    pub(super) fn describe_armour(&self, ui: &Ui, kit: &Kit, room: Rect, suit: Suit, holds: Option<String>) {
        let words = kit.say(&format!("gear.how.{}", MAKES[suit.make as usize % 4]));
        let picture = (self.picture(suit.place, suit.make), suit.tint());
        let name = self.suit_name(kit, suit);
        let (like, tier) = if suit.make == 0 {
            (&Value::Null, 0)
        } else {
            (self.like(suit.what(), suit.plies), self.kind(suit.what(), suit.plies).1)
        };
        let of = (suit.plies != 0).then(|| plies_name(kit, suit));
        let now = self.suit_worn(suit.place).map_or(&Value::Null, |s| self.like(s.what(), s.plies));
        told(ui, kit, room, picture, &name, tier, [of, holds], words, facts(kit, like, now));
    }

    /// What the most worn own piece of this make for the open place is of. What comes from the bag is as the factory
    /// makes it.
    fn likely_plies(&self, make: u64) -> u32 {
        let what = Suit { place: self.open.max(1), make, plies: 0 }.what();
        let own = self.weapons.iter().filter(|w| w["weapon"] == what);
        own.min_by_key(|w| num(&w["left"]) as u64).map_or(0, |w| num(&w["parts"]) as u32)
    }

    pub(super) fn picture_of(&self, way: Way) -> String {
        let made = way.parts.and_then(|_| self.of(0, way.weapon)).map(|of| format!("item.{}", text_of(&of["item"])));
        made.unwrap_or_else(|| format!("arms.{}", WEAPONS[way.weapon as usize % 11].0))
    }

    /// A weapon and what it does, beside what is in the hand.
    pub(super) fn describe(&self, ui: &Ui, kit: &Kit, room: Rect, way: Way, holds: Option<String>) {
        let kind = WEAPONS[way.weapon as usize % 11].0;
        let picture = (self.picture_of(way), tint(way));
        let words = kit.say(&format!("gear.how.{kind}"));
        let of = way.parts.map(|parts| extras(kit, parts));
        let held = way == self.held();
        let (like, tier) = match way.parts {
            Some(parts) if !held => (self.like(way.weapon, parts), self.kind(way.weapon, parts).1),
            // The core tells of a plain one only while it is held.
            None if !held => (&Value::Null, 0),
            _ => (&self.in_hand, self.in_hand["tier"].as_u64().unwrap_or(0)),
        };
        let facts = facts(kit, like, &self.in_hand);
        told(ui, kit, room, picture, &self.name_of(kit, way), tier, [of, holds], words, facts);
    }

    /// The most worn weapon of this kind that the player has, which is the one that comes to hand. Else one from the
    /// factory, or a plain one.
    fn likely(&self, weapon: u64) -> Way {
        let own = self.weapons.iter().filter(|w| w["weapon"] == weapon);
        let own = own.min_by_key(|w| num(&w["left"]) as u64).map(|w| num(&w["parts"]) as u32);
        let made = self.of(0, weapon).is_some() && (!self.free() || self.made(0, weapon).is_some());
        Way { weapon, parts: own.or(made.then_some(0)) }
    }

    /// The own pieces of this kind at the foot of `room`, to choose from: a weapon, or armour as `Suit::what` has it.
    fn own(&self, ui: &Ui, kit: &Kit, room: &mut Rect, what: u64) -> Option<Pressed> {
        let own: Vec<&Value> = self.weapons.iter().filter(|w| w["weapon"] == what).collect();
        let mut pressed = None;
        if own.len() < 2 {
            return None;
        }
        let mut list = cut_bottom(room, own.len() as f32 * 46.0 + 4.0);
        for (n, w) in own.into_iter().enumerate() {
            let on = cut_top(&mut list, 40.0);
            list.min.y -= 6.0;
            let parts = num(&w["parts"]) as u32;
            let (words, take) = if what < 16 {
                let way = Way { weapon: what, parts: Some(parts) };
                (format!("{}, {}", self.name_of(kit, way), extras(kit, parts)), Pressed::Take(way))
            } else {
                let suit = Suit { place: self.open, make: what & 3, plies: parts };
                (plies_name(kit, suit), Pressed::Dress(what & 3, parts))
            };
            let held = w["held"] == true;
            let kind = if held { Card::Chosen } else { Card::Plain };
            if kit.card(ui, on, ui.scope_id().with(("own", n)), &words, kind).clicked() && !held {
                pressed = Some(take);
            }
            let p = ui.painter();
            let inner = on.shrink2(vec2(8.0, 5.0));
            kit.write_in(p, inner.min, inner.width(), &words, SMALL, TEXT, Weight::Bold);
            let bar = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 5.0), inner.max);
            let part = (num(&w["left"]) / num(&w["full"]).max(1.0)) as f32;
            kit.bar(p, bar, part, if part < 0.25 { BAD } else { SOFT });
        }
        pressed
    }
}

/// The numbers that the core tells of a piece, each beside the one of what is in use. How long a bar is says how far the
/// number is towards the most that there is.
pub(super) fn facts(kit: &Kit, like: &Value, now: &Value) -> Vec<Fact> {
    const ALL: [(&str, f64, &str); 22] = [
        ("damage", 34.0, ""),
        ("reach", 1100.0, "gear.metres"),
        ("fast", 180.0, "gear.percent"),
        ("draw", 120.0, "gear.seconds"),
        ("again", 120.0, "gear.seconds"),
        ("arrow", 60_000.0, "gear.speed"),
        ("call", 120.0, "gear.seconds"),
        ("steady", 120.0, "gear.seconds"),
        ("wide", 6000.0, "gear.metres"),
        ("breath", 40.0, ""),
        ("holding", 20.0, ""),
        ("salt", 4.0, ""),
        ("tires", 200.0, "gear.percent"),
        ("walking", 180.0, "gear.percent"),
        ("back", 200.0, "gear.percent"),
        ("crush", 300.0, "gear.percent"),
        ("cover", 200.0, "gear.percent"),
        ("cut", 65.0, "gear.percent"),
        ("stab", 65.0, "gear.percent"),
        ("blunt", 65.0, "gear.percent"),
        ("slows", 10.0, "gear.percent"),
        ("lasts", 170.0, ""),
    ];
    /// Of these, less is better.
    const LESS: [&str; 10] =
        ["draw", "again", "call", "steady", "breath", "holding", "salt", "tires", "cover", "slows"];
    let of = |from: &Value, name: &str| from["facts"][name].as_f64();
    let one = |(name, most, unit): (&'static str, f64, &str)| {
        let n = of(like, name)?;
        let bare = now["facts"].is_null();
        // A bow and a sword have few numbers in common: only those are set against each other.
        let beside = of(now, name).or(bare.then_some(0.0));
        let now = beside.unwrap_or(0.0);
        // what is as it is with a plain sword needs no line
        if n == 100.0 && now == 100.0 && ["tires", "walking", "back", "crush", "cover"].contains(&name) {
            return None;
        }
        let digits = |n: f64| match unit {
            "gear.metres" => kit.words.number(n / 1000.0, 2),
            "gear.speed" => kit.words.number(n / 1000.0, 0),
            "gear.seconds" => kit.words.number(n / 60.0, 1),
            _ => kit.words.number(n, 0),
        };
        let whole = |n: String| if unit.is_empty() { n } else { kit.words.with(unit, &[("n", &n)]) };
        let more = beside.map(|now| n - now).and_then(|more| {
            let size = digits(more.abs());
            // What rounds to nothing is no difference.
            let some = size.chars().any(|c| ('1'..='9').contains(&c));
            let sign = if more > 0.0 { '+' } else { '−' };
            some.then(|| (format!("{sign}{}", whole(size)), (more > 0.0) != LESS.contains(&name)))
        });
        let words = whole(digits(n));
        Some(Fact { name, part: n / most, now: now / most, words, bad: n < 0.0, more })
    };
    ALL.into_iter().filter_map(one).collect()
}

/// What was pressed beside the choices.
enum Pressed {
    /// The shown choice goes into the hand or on the body.
    Put,
    Mend(String),
    Take(Way),
    /// Armour of this make and of this.
    Dress(u64, u32),
    Workshop(Making),
}

/// A choice in full: its picture, its name, how good it is, what it is of and what there is of it, how it is and its numbers.
fn told(
    ui: &Ui,
    kit: &Kit,
    mut room: Rect,
    picture: (String, Color32),
    name: &str,
    tier: u64,
    holds: [Option<String>; 2],
    words: String,
    facts: Vec<Fact>,
) {
    let p = ui.painter().clone();
    // The picture gives way where many numbers meet large letters.
    let below = 116.0 + 34.0 * facts.len() as f32;
    let tall = (room.height() - below).clamp(44.0, 190.0);
    let on = cut_top(&mut room, tall);
    // How one fights with it is told to whoever points at it.
    kit.tip(ui.interact(on, ui.scope_id().with("told"), Sense::hover()), &words);
    kit.draw_icon(&p, &picture.0, Rect::from_center_size(on.center(), Vec2::splat(tall - 4.0)), picture.1);
    let head = cut_top(&mut room, 30.0);
    kit.write_in(&p, head.min, head.width(), name, 24.0, HEAD, Weight::Title);
    if tier > 0 {
        let line = cut_top(&mut room, 21.0);
        let ink = [SOFT, SOFT, TEXT, GOOD, CALM, GOLD][tier.min(5) as usize];
        let wide =
            kit.write(&p, line.min, Align2::LEFT_TOP, &kit.say(&format!("gear.tier.{tier}")), SMALL, ink, Weight::Bold);
        for n in 0..5 {
            let at = pos2(line.left() + wide + 14.0 + n as f32 * 13.0, line.top() + 10.0);
            p.circle(at, 4.0, if n < tier { ink } else { COAL }, Stroke::new(1.0, SOFT));
        }
    }
    for words in holds.into_iter().flatten() {
        let words = p.layout(words, Weight::Medium.font(SMALL), SOFT, room.width());
        let line = cut_top(&mut room, words.size().y);
        p.galley(line.min, words, SOFT);
    }
    room.min.y += 8.0;
    // Each strip is followed by a gap of 12.
    let step = (room.height() / facts.len().max(1) as f32 - 12.0).clamp(16.0, 34.0);
    for fact in facts {
        if room.height() < 20.0 {
            break;
        }
        let line = cut_top(&mut room, step);
        row(&p, kit, line, &fact);
    }
}

/// A line of numbers: a small mark on its bar stands where the piece in use is.
fn row(p: &Painter, kit: &Kit, line: Rect, fact: &Fact) {
    let name = kit.say(&format!("gear.fact.{}", fact.name));
    let ink = if fact.bad { BAD } else { TEXT };
    kit.write(p, line.min, Align2::LEFT_TOP, &name, SMALL, SOFT, Weight::Medium);
    let wide = kit.write(p, line.right_top(), Align2::RIGHT_TOP, &fact.words, SMALL, ink, Weight::Bold);
    if let Some((more, better)) = &fact.more {
        let at = line.right_top() - vec2(wide + 10.0, 0.0);
        kit.write(p, at, Align2::RIGHT_TOP, more, SMALL, if *better { GOOD } else { BAD }, Weight::Bold);
    }
    let bar = Rect::from_min_size(line.min + vec2(0.0, 20.0), vec2(line.width(), 6.0));
    kit.bar(p, bar, fact.part.clamp(0.0, 1.0) as f32, SOFT);
    if (fact.now - fact.part).abs() > 0.004 {
        let x = bar.left() + bar.width() * fact.now.clamp(0.0, 1.0) as f32;
        p.line_segment([pos2(x, bar.top() - 3.0), pos2(x, bar.bottom() + 3.0)], Stroke::new(2.0, TEXT));
    }
}

/// The goods of a piece that can be mended, and what that costs, in words.
fn mending(kit: &Kit, of: &Value) -> Option<(String, String)> {
    let cost = of["cost"].as_array()?.iter().filter_map(|s| {
        let item = s["item"].as_str()?;
        let amount = s["amount"].as_u64()?;
        Some(format!("{amount} {}", kit.words.name("item", item)))
    });
    let cost = cost.collect::<Vec<_>>().join(", ");
    (!cost.is_empty()).then_some((of["item"].as_str()?.to_owned(), cost))
}
