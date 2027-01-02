//! The workshop of the gear screen: a weapon is put together from a head, a handle, what is wound around it and a
//! fitting, a piece of armour from what it is of and a lining. Each is of a material of one's choice, and every material
//! changes something. Each card says what it takes of the bag, and the page beside them what comes of it all: which
//! kind of weapon, how good, and its numbers next to the one in use. Then it is smithed, see `smith`.

use super::gear::{Gear, Way, MAKES, PLACES, WEAPONS};
use super::smith::{Looks, Smithing};
use crate::kit::*;
use crate::look::*;
use egui::{pos2, vec2, Align2, Color32, Rect, Ui, Vec2};

/// As `ff-combat` counts them and the balance data names them.
const HEADS: [&str; 14] = [
    "steel", "oak", "iron", "bronze", "crucible", "damask", "sky", "copper", "brass", "lead", "silver", "gold",
    "birch", "pine",
];
const GRIPS: [&str; 4] = ["plain", "shaped", "long", "short"];
const HAFTS: [&str; 7] = ["oak", "carved", "iron", "steel", "brass", "birch", "pine"];
const WRAPS: [&str; 8] = ["plain", "leather", "rope", "linen", "wool", "silk", "silver", "sky"];
const FITTINGS: [&str; 4] = ["plain", "counterweight", "heavy", "broad"];
const METALS: [&str; 8] = ["iron", "lead", "copper", "bronze", "brass", "steel", "silver", "gold"];
const SHELLS: [&str; 10] =
    ["steel", "iron", "bronze", "crucible", "damask", "sky", "copper", "brass", "silver", "gold"];
const CLOTHS: [&str; 4] = ["linen", "wool", "silk", "leather"];
const LINES: [&str; 6] = ["plain", "leather", "quilted", "strapped", "wool", "silk"];
/// The lists of goods in the core's answer.
const OF_HEADS: usize = 0;
const OF_HAFTS: usize = 1;
const OF_WRAPS: usize = 2;
const OF_METALS: usize = 3;
const OF_STAVES: usize = 4;
const OF_SHELLS: usize = 5;
const OF_CLOTHS: usize = 6;
const OF_LINES: usize = 7;
/// The first weapon that takes salt.
const STAVES: u64 = 7;

/// The colours of the metals on pictures.
fn colour(name: &str) -> Color32 {
    let [r, g, b] = match name {
        "oak" => [205, 155, 100],
        "birch" => [235, 210, 165],
        "pine" => [225, 180, 115],
        "iron" => [175, 172, 178],
        "bronze" => [235, 180, 100],
        "crucible" => [195, 212, 245],
        "damask" => [180, 180, 225],
        "sky" => [150, 222, 245],
        "copper" => [240, 150, 110],
        "brass" => [245, 215, 120],
        "lead" => [135, 138, 150],
        "silver" => [240, 245, 255],
        "gold" => [255, 205, 70],
        "wool" => [200, 190, 175],
        "silk" => [230, 215, 245],
        "leather" => [190, 130, 85],
        _ => [255, 255, 255],
    };
    Color32::from_rgb(r, g, b)
}

/// What a weapon is put together from, as `Parts` of `ff-combat` has it.
#[derive(Clone, Copy, Default)]
struct Parts {
    head: usize,
    grip: usize,
    haft: usize,
    wrap: usize,
    fitting: usize,
    metal: usize,
}

impl Parts {
    /// In 17 bits, as the core packs them.
    fn packed(self) -> u32 {
        // nothing fitted is of no metal
        let metal = if self.fitting > 0 { self.metal } else { 0 };
        let low = self.head & 7 | self.grip << 3 | self.fitting << 5 | (self.head >> 3) << 7;
        (low | self.haft << 8 | self.wrap << 11 | metal << 14) as u32
    }

    fn of(n: u32) -> Self {
        let bits = |from: u32, many: u32| (n >> from & ((1 << many) - 1)) as usize;
        Self {
            head: (bits(0, 3) | bits(7, 1) << 3) % HEADS.len(),
            grip: bits(3, 2),
            haft: bits(8, 3) % HAFTS.len(),
            wrap: bits(11, 3),
            fitting: bits(5, 2),
            metal: bits(14, 3),
        }
    }
}

/// What was pressed beside the workshop.
pub(super) enum Bench {
    Back,
    /// On to the components.
    Fit,
    Make(Smithing),
}

/// What is being put together.
#[derive(Clone, Copy)]
pub(super) enum Making {
    Weapon(Way),
    Armour(Suit),
}

/// A piece of armour: its place from 1, its make, and what it is of, as `Plies` of `ff-combat` packs it.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Suit {
    pub place: usize,
    pub make: u64,
    pub plies: u32,
}

impl Suit {
    /// As the core counts what is made, above the weapons.
    pub fn what(self) -> u64 {
        16 + ((self.place as u64 - 1) << 2) + self.make
    }
    /// The same with the lining of another.
    fn lined(self, other: Self) -> Self {
        Self { plies: self.plies & !7 | other.plies & 7, ..self }
    }
    fn line(self) -> usize {
        (self.plies & 7) as usize % LINES.len()
    }
    fn shell(self) -> usize {
        (self.plies >> 3 & 15) as usize % self.shells().len()
    }
    /// What it can be of, and the list of those goods.
    fn shells(self) -> &'static [&'static str] {
        if self.make == 1 {
            &CLOTHS
        } else {
            &SHELLS
        }
    }
    fn goods(self) -> usize {
        if self.make == 1 {
            OF_CLOTHS
        } else {
            OF_SHELLS
        }
    }
    /// The first of its kind is what the factory makes, and has no colour of its own.
    pub fn tint(self) -> Color32 {
        if self.shell() == 0 {
            Color32::WHITE
        } else {
            colour(self.shells()[self.shell()])
        }
    }
}

/// The goods that a choice takes, how many, and how many there are.
type Takes = Option<(String, f64, f64)>;
const GAP: f32 = 6.0;

fn split(line: Rect, n: usize, of: usize) -> Rect {
    let wide = (line.width() - GAP * (of as f32 - 1.0)) / of as f32;
    Rect::from_min_size(line.min + vec2(n as f32 * (wide + GAP), 0.0), vec2(wide, line.height()))
}

fn title(ui: &Ui, kit: &Kit, room: &mut Rect, key: &str) {
    let head = cut_top(room, 20.0);
    kit.write(ui.painter(), head.min, Align2::LEFT_TOP, &kit.say(key), 17.0, HEAD, Weight::Bold);
}

/// A line of cards that say what they take, or only their name. Says which was pressed and which the pointer is on.
fn cards(
    ui: &Ui,
    kit: &Kit,
    line: Rect,
    of: &str,
    all: &[(String, Takes)],
    chosen: usize,
) -> (Option<usize>, Option<usize>) {
    let p = ui.painter();
    let (mut pressed, mut over) = (None, None);
    let small = if line.width() / (all.len() as f32) < 110.0 { 13.0 } else { BODY };
    let bare = all.iter().all(|(_, takes)| takes.is_none());
    for (n, (words, takes)) in all.iter().enumerate() {
        let on = split(line, n, all.len());
        let card = if chosen == n { Card::Chosen } else { Card::Plain };
        let r = kit.card(ui, on, ui.scope_id().with((of, n)), words, card);
        pressed = r.clicked().then_some(n).or(pressed);
        over = (r.hovered() || r.has_focus()).then_some(n).or(over);
        let inner = on.shrink2(vec2(3.0, 5.0));
        if bare {
            kit.write(p, on.center(), Align2::CENTER_CENTER, words, small, TEXT, Weight::Bold);
            continue;
        }
        let at = inner.center_bottom() - vec2(0.0, 15.0);
        kit.write(p, at, Align2::CENTER_BOTTOM, words, small, TEXT, Weight::Bold);
        let Some((item, need, have)) = takes else { continue };
        let side = (inner.height() - 34.0).clamp(18.0, 64.0);
        let icon = Rect::from_center_size(pos2(on.center().x, inner.top() + side / 2.0), Vec2::splat(side));
        kit.draw_icon(p, &format!("item.{item}"), icon, Color32::WHITE);
        let told = kit.words.with("gear.make.takes", &[("need", &need.to_string()), ("have", &have.to_string())]);
        let ink = if have >= need { SOFT } else { BAD };
        kit.write(p, inner.center_bottom(), Align2::CENTER_BOTTOM, &told, 13.0, ink, Weight::Medium);
    }
    (pressed, over)
}

pub(super) fn tint(way: Way) -> Color32 {
    way.parts.map_or(Color32::WHITE, |n| colour(HEADS[Parts::of(n).head]))
}

fn part_name(kit: &Kit, of: &str, name: &str) -> String {
    kit.say(&format!("gear.{of}.{name}"))
}

pub(super) fn shell_name(kit: &Kit, suit: Suit) -> String {
    part_name(kit, "of", suit.shells()[suit.shell()])
}

/// What the head of a weapon is of.
pub(super) fn head_name(kit: &Kit, parts: u32) -> String {
    part_name(kit, "of", HEADS[Parts::of(parts).head])
}

/// What armour is of in words, with its lining if it has one.
pub(super) fn plies_name(kit: &Kit, suit: Suit) -> String {
    let shell = shell_name(kit, suit);
    if suit.line() == 0 {
        return shell;
    }
    format!("{shell}, {}", part_name(kit, "line", LINES[suit.line()]))
}

/// The handle, its wrap and the fitting in words, without what isn't there.
pub(super) fn extras(kit: &Kit, parts: u32) -> String {
    let p = Parts::of(parts);
    let with = |key: &str, of: &str| kit.words.with(key, &[("of", &part_name(kit, "of", of))]);
    let mut all = vec![with(&format!("gear.grip.{}.of", GRIPS[p.grip]), HAFTS[p.haft])];
    if p.wrap > 0 {
        all.push(with("gear.wrap.of", WRAPS[p.wrap]));
    }
    if p.fitting > 0 {
        all.push(with(&format!("gear.fitting.{}.of", FITTINGS[p.fitting]), METALS[p.metal]));
    }
    all.join(", ")
}

impl Gear {
    fn takes(&self, list: usize, choice: usize, need: &str) -> Takes {
        let good = &self.goods[list][choice];
        Some((good["item"].as_str()?.to_owned(), self.numbers[need].as_f64()?, num(&good["amount"])))
    }

    fn head(&self, weapon: u64, n: usize) -> Takes {
        self.takes(OF_HEADS, n, &format!("forge_{}_head", WEAPONS[weapon as usize % 11].1))
    }

    fn shell(&self, suit: Suit, n: usize) -> Takes {
        self.takes(suit.goods(), n, &format!("forge_{}_{}", MAKES[suit.make as usize % 4], PLACES[suit.place]))
    }

    /// All that it takes, each of the goods once.
    fn cost(&self, making: Making) -> Vec<(String, f64, f64)> {
        let all = match making {
            Making::Weapon(way) => {
                let p = Parts::of(way.parts.unwrap_or_default());
                vec![
                    self.head(way.weapon, p.head),
                    self.takes(OF_HAFTS, p.haft, &format!("forge_grip_{}", GRIPS[p.grip])),
                    self.takes(OF_WRAPS, p.wrap, "forge_wrap"),
                    if p.fitting > 0 { self.takes(OF_METALS, p.metal, "forge_fitting") } else { None },
                    if (STAVES..STAVES + 3).contains(&way.weapon) {
                        self.takes(OF_STAVES, 0, "forge_salt")
                    } else {
                        None
                    },
                ]
            }
            Making::Armour(suit) => {
                vec![self.shell(suit, suit.shell()), self.takes(OF_LINES, suit.line(), "forge_lining")]
            }
        };
        let mut cost: Vec<(String, f64, f64)> = vec![];
        for (item, need, have) in all.into_iter().flatten() {
            match cost.iter_mut().find(|c| c.0 == item) {
                Some(c) => c.1 += need,
                None => cost.push((item, need, have)),
            }
        }
        cost
    }

    /// What there is enough for in the bag, to begin with.
    pub(super) fn at_hand(&self, weapon: u64) -> u32 {
        let enough = |takes: Takes| takes.is_some_and(|(_, need, have)| have >= need);
        // what the woods give, when there is nothing yet
        let head = (0..HEADS.len()).find(|n| enough(self.head(weapon, *n))).unwrap_or(1);
        Parts { head, ..Parts::default() }.packed()
    }

    /// The same for armour.
    pub(super) fn suit_at_hand(&self, place: usize, make: u64) -> Suit {
        let suit = Suit { place, make, plies: 0 };
        let enough = |n: &usize| self.shell(suit, *n).is_some_and(|(_, need, have)| have >= need);
        let shell = (0..suit.shells().len()).find(enough).unwrap_or(0) as u32;
        Suit { plies: shell << 3, ..suit }
    }

    /// The cards. Gives what is chosen, and a line about what the pointer is on.
    pub(super) fn workshop(&self, ui: &Ui, kit: &Kit, mut room: Rect, mut way: Way) -> (Way, String) {
        let p = ui.painter().clone();
        let mut parts = Parts::of(way.parts.unwrap_or_default());
        let mut about = format!("gear.of.{}.how", HEADS[parts.head]);
        title(ui, kit, &mut room, "gear.make.weapon");
        let line = cut_top(&mut room, 70.0);
        let kinds: Vec<u64> = (0..WEAPONS.len() as u64).filter(|w| self.of(0, *w).is_some()).collect();
        for (n, &weapon) in kinds.iter().enumerate() {
            let on = split(line, n, kinds.len());
            let kind = WEAPONS[weapon as usize].0;
            let name = kit.say(&format!("gear.{kind}"));
            let card = if way.weapon == weapon { Card::Chosen } else { Card::Plain };
            let r = kit.card(ui, on, ui.scope_id().with(("kind", weapon)), &name, card);
            if r.clicked() {
                way.weapon = weapon;
            }
            if r.hovered() || r.has_focus() {
                about = format!("gear.how.{kind}");
            }
            let inner = on.shrink2(vec2(4.0, 5.0));
            let icon = Rect::from_center_size(pos2(on.center().x, inner.top() + 21.0), Vec2::splat(42.0));
            kit.draw_icon(&p, &format!("arms.{kind}"), icon, Color32::WHITE);
            kit.write(&p, inner.center_bottom(), Align2::CENTER_BOTTOM, &name, SMALL, TEXT, Weight::Bold);
        }
        let tall = ((room.height() - 4.0 * 32.0 - 3.0 * 10.0) / 4.0).clamp(56.0, 92.0);
        let of = |of: &str, names: &[&str], takes: &dyn Fn(usize) -> Takes| -> Vec<(String, Takes)> {
            names.iter().enumerate().map(|(n, name)| (part_name(kit, of, name), takes(n))).collect()
        };
        // Four lines, two of them with a shape before the material.
        let mut line = |key: &str| {
            title(ui, kit, &mut room, key);
            let line = cut_top(&mut room, tall);
            room.min.y -= 2.0;
            line
        };
        let shape = |line: Rect| {
            let left = line.with_max_x(line.left() + line.width() * 0.4);
            (left, line.with_min_x(left.right() + 14.0))
        };
        let mut set = |on: Rect, id: &str, all: &[(String, Takes)], now: &mut usize, how: &dyn Fn(usize) -> String| {
            let (pressed, over) = cards(ui, kit, on, id, all, *now);
            *now = pressed.unwrap_or(*now);
            if let Some(n) = over {
                about = how(n);
            }
        };
        let how_of = |names: &'static [&'static str]| move |n: usize| format!("gear.of.{}.how", names[n]);
        let heads = of("of", &HEADS, &|n| self.head(way.weapon, n));
        set(line("gear.make.head"), "head", &heads, &mut parts.head, &how_of(&HEADS));
        let (left, right) = shape(line("gear.make.grip"));
        let how = |n: usize| format!("gear.grip.{}.how", GRIPS[n]);
        set(left, "grip", &of("grip", &GRIPS, &|_| None), &mut parts.grip, &how);
        let need = format!("forge_grip_{}", GRIPS[parts.grip]);
        let hafts = of("of", &HAFTS, &|n| self.takes(OF_HAFTS, n, &need));
        set(right, "haft", &hafts, &mut parts.haft, &|n| format!("gear.haft.{}.how", HAFTS[n]));
        let wraps = of("wrap", &WRAPS, &|n| self.takes(OF_WRAPS, n, "forge_wrap"));
        set(line("gear.make.wrap"), "wrap", &wraps, &mut parts.wrap, &|n| format!("gear.wrap.{}.how", WRAPS[n]));
        let (left, right) = shape(line("gear.make.fitting"));
        let how = |n: usize| format!("gear.fitting.{}.how", FITTINGS[n]);
        set(left, "fitting", &of("fitting", &FITTINGS, &|_| None), &mut parts.fitting, &how);
        if parts.fitting > 0 {
            let metals = of("of", &METALS, &|n| self.takes(OF_METALS, n, "forge_fitting"));
            set(right, "metal", &metals, &mut parts.metal, &|n| format!("gear.metal.{}.how", METALS[n]));
        }
        way.parts = Some(parts.packed());
        (way, kit.say(&about))
    }

    /// The same for armour: its place, its make, what it is of and its lining.
    pub(super) fn armoury(&self, ui: &Ui, kit: &Kit, mut room: Rect, mut suit: Suit) -> (Suit, String) {
        let p = ui.painter().clone();
        let mut about = format!("gear.how.{}", MAKES[suit.make as usize % 4]);
        title(ui, kit, &mut room, "gear.make.place");
        // first where it is worn, then how it is made
        let places = cut_top(&mut room, 62.0);
        let there: Vec<usize> = (0..8).filter(|n| self.has_place(n + 1)).collect();
        for (at, &n) in there.iter().enumerate() {
            let on = split(places, at, there.len());
            let name = kit.say(&format!("gear.{}", PLACES[n + 1]));
            let card = if suit.place == n + 1 { Card::Chosen } else { Card::Plain };
            let r = kit.card(ui, on, ui.scope_id().with(("suit_place", n)), &name, card);
            if r.clicked() {
                suit.place = n + 1;
            }
            let inner = on.shrink2(vec2(2.0, 4.0));
            let icon = Rect::from_center_size(pos2(on.center().x, inner.top() + 20.0), Vec2::splat(38.0));
            kit.draw_icon(&p, &self.picture(n + 1, suit.make), icon, Color32::WHITE);
            kit.write(&p, inner.center_bottom(), Align2::CENTER_BOTTOM, &name, 12.0, TEXT, Weight::Bold);
        }
        let line = cut_top(&mut room, 84.0).shrink2(vec2(0.0, 4.0));
        for n in 0..3 {
            let on = split(line, n, 3);
            let key = MAKES[n + 1];
            let make = n as u64 + 1;
            let name = kit.say(&format!("gear.{key}"));
            let card = if suit.make == make { Card::Chosen } else { Card::Plain };
            let r = kit.card(ui, on, ui.scope_id().with(("suit_make", n)), &name, card);
            if r.clicked() {
                // cloth is no metal
                suit = self.suit_at_hand(suit.place, make).lined(suit);
            }
            if r.hovered() {
                about = format!("gear.how.{key}");
            }
            let inner = on.shrink2(vec2(4.0, 5.0));
            let icon = Rect::from_center_size(pos2(on.center().x, inner.top() + 26.0), Vec2::splat(50.0));
            kit.draw_icon(&p, &self.picture(suit.place, make), icon, Color32::WHITE);
            kit.write(&p, inner.center_bottom(), Align2::CENTER_BOTTOM, &name, SMALL, TEXT, Weight::Bold);
        }
        title(ui, kit, &mut room, "gear.make.make");
        let line = cut_top(&mut room, 118.0);
        let names = suit.shells();
        let one = |n: usize| (part_name(kit, "of", names[n]), self.shell(suit, n));
        let all: Vec<_> = (0..names.len()).map(one).collect();
        let (pressed, over) = cards(ui, kit, line, "shell", &all, suit.shell());
        if let Some(n) = over {
            about = format!("gear.shell.{}.how", names[n]);
        }
        let shell = pressed.unwrap_or(suit.shell());
        title(ui, kit, &mut room, "gear.make.line");
        let line = cut_top(&mut room, 118.0);
        let one = |n: usize| (part_name(kit, "line", LINES[n]), self.takes(OF_LINES, n, "forge_lining"));
        let all: Vec<_> = (0..LINES.len()).map(one).collect();
        let (lined, over) = cards(ui, kit, line, "line", &all, suit.line());
        if let Some(n) = over {
            about = format!("gear.line.{}.how", LINES[n]);
        }
        suit.plies = (lined.unwrap_or(suit.line()) | shell << 3) as u32;
        (suit, kit.say(&about))
    }

    /// How the piece looks on the anvil, and what is put to it at the end.
    pub(super) fn looks(&self, kit: &Kit, making: Making) -> Looks {
        // the first of the goods is what is hammered
        let parts = self.cost(making).into_iter().skip(1).map(|(item, ..)| item).collect();
        match making {
            Making::Weapon(way) => {
                Looks { name: self.name_of(kit, way), picture: self.picture_of(way), tint: tint(way), parts }
            }
            Making::Armour(suit) => Looks {
                name: self.suit_name(kit, suit),
                picture: self.picture(suit.place, suit.make),
                tint: suit.tint(),
                parts,
            },
        }
    }

    /// The page beside the cards: what it will be and do, what it takes in all, and the two buttons.
    pub(super) fn bench(&self, ui: &Ui, kit: &Kit, place: Rect, making: Making) -> Option<Bench> {
        let mut room = kit.hollow(ui.painter(), place);
        let foot = cut_bottom(&mut room, 38.0);
        let mut pressed = None;
        let (left, right) = (foot.with_max_x(foot.left() + foot.width() * 0.36), foot);
        if kit.button_at(ui, left, &kit.say("gear.make.back"), Kind::Plain, true).clicked() {
            pressed = Some(Bench::Back);
        }
        if self.goods_of(making).is_some() {
            let line = cut_bottom(&mut room, 34.0);
            if kit.button_at(ui, line, &kit.say("gear.parts.fit"), Kind::Plain, true).clicked() {
                pressed = Some(Bench::Fit);
            }
        }
        let cost = self.cost(making);
        let short = cost.iter().any(|(_, need, have)| have < need);
        let right = right.with_min_x(left.right() + 8.0);
        if kit.button_at(ui, right, &kit.say("gear.make.now"), Kind::Main, !short && !cost.is_empty()).clicked() {
            pressed = Some(Bench::Make(match making {
                Making::Weapon(way) => Smithing::new(way.weapon, way.parts.unwrap_or_default(), false),
                // the first make is sewn
                Making::Armour(suit) => Smithing::new(suit.what(), suit.plies, suit.make == 1),
            }));
        }
        let all = cost.iter().map(|(item, need, _)| format!("{need} {}", kit.words.name("item", item)));
        let all = all.collect::<Vec<_>>().join(", ");
        let words = kit.words.with(if short { "gear.make.short" } else { "gear.make.all" }, &[("cost", &all)]);
        let ink = if short { BAD } else { SOFT };
        let p = ui.painter();
        let words = p.layout(words, Weight::Medium.font(SMALL), ink, room.width());
        let line = cut_bottom(&mut room, words.size().y + 10.0);
        p.galley(line.min + vec2(0.0, 2.0), words, ink);
        match making {
            Making::Weapon(way) => self.describe(ui, kit, room, way, None),
            Making::Armour(suit) => self.describe_armour(ui, kit, room, suit, None),
        }
        pressed
    }
}
