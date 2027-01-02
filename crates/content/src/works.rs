//! What a piece of gear is put together from beyond its first parts, what became of it since, and what all of that
//! makes of it. See docs/plan/GEAR.md.
//!
//! The model in five lines: every component gives **traits** (words with a strength) and small numbers. Opposite traits
//! wear each other off. **Reactions** look only at traits, never at components, so a new component meets every old one
//! by itself. A reaction may add traits or use them up, so one can lead to the next; each happens once, in the order of
//! their numbers. What comes out is a [`Sum`]: numbers in percent, and acts that happen at a moment of a fight or of work.
//!
//! All of it is data (`content/source/gear/`). Only the words that the program has to know stand here as lists; new ones
//! go at the end, because messages count them.

use crate::{Ability, Amounts, Content, ItemId, StageId};
use ff_base::{Bad, Reader, Wire};
use std::collections::BTreeMap;

/// A piece has at most so many sockets.
pub const MOST_SOCKETS: usize = 10;
/// It remembers its strongest habits only.
pub const KEPT_HABITS: usize = 3;
/// No armour has more plates.
pub const MOST_PLATES: u8 = 8;

macro_rules! words {
    ($($(#[$m:meta])* $name:ident $all:ident { $($(#[$vm:meta])* $v:ident $id:literal),* $(,)? })*) => {$(
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
        pub enum $name { $($(#[$vm])* $v),* }
        /// All of them in the order of their numbers, with their names in the content.
        pub const $all: &[($name, &str)] = &[$(($name::$v, $id)),*];
        impl $name {
            pub fn id(self) -> &'static str { $all[self as usize].1 }
            pub fn from_id(id: &str) -> Option<Self> { $all.iter().find(|(_, i)| *i == id).map(|(v, _)| *v) }
            pub fn from_number(n: u8) -> Option<Self> { $all.get(usize::from(n)).map(|(v, _)| *v) }
        }
    )*};
}

words! {
    /// A number that gear changes, in percent of the same thing without. Which way is better, and what a percent is
    /// worth, says `works_point_*` in the balance data.
    Stat STATS {
        /// Of a blow, an arrow or a spell.
        Harm "harm",
        /// The time that wind-ups take.
        Pace "pace",
        /// What a strike or shot costs.
        Breath "breath",
        /// How fast it comes back.
        Regain "regain",
        /// Breath that a blow takes from a guard, and that a guard costs.
        Crush "crush",
        Cover "cover",
        Length "length",
        /// Walking with it in a fight.
        Step "step",
        /// How heavy it is to turn.
        Inertia "inertia",
        /// Harm from behind.
        Back "back",
        Draw "draw",
        Reload "reload",
        /// How far blows push its wearer.
        Knock "knock",
        /// What a piece of armour lets through of each kind of blow. Only on the piece itself.
        Cut "cut",
        Blunt "blunt",
        Stab "stab",
        /// Speed and breath it costs its wearer. Only on the piece itself.
        Weight "weight",
        /// How long the piece lasts. Only on the piece itself, as all below that are about the piece.
        Wear "wear",
        /// Turns that a spring holds, the time to wind it by hand, and how long it stays wound.
        Charge "charge",
        Wind "wind",
        Keep "keep",
        Gather "gather",
        Climb "climb",
        Haul "haul",
        Drill "drill",
        /// How far off it is heard and seen.
        Loud "loud",
        Seen "seen",
        /// How fast it takes on habits.
        Learn "learn",
        Radius "radius",
        Lasting "lasting",
        Throw "throw",
        Fuse "fuse",
        /// How strongly a cloud or burst acts on whoever is in it.
        Power "power",
        /// How far off a hound notices somebody.
        Senses "senses",
        /// Running outside of a fight.
        Run "run",
    }
    /// The moment at which something acts.
    When WHENS {
        /// The own blow, arrow or spell takes life.
        Hit "hit",
        /// Somebody else's takes own life.
        Struck "struck",
        Parry "parry",
        /// A guard or shield holds without a parry.
        Block "block",
        Kill "kill",
        Dodge "dodge",
        /// An arrow, bolt or spell leaves.
        Shoot "shoot",
        /// The spring is full.
        Wound "wound",
        /// The spring has run down.
        RunDown "run_down",
        PlateLost "plate_lost",
        /// Comes down from high up.
        Land "land",
        Gather "gather",
        Climb "climb",
        Throw "throw",
        Burst "burst",
        /// Draws the weapon.
        Draw "draw",
    }
    /// What happens then. `amount` is in the unit said here.
    Does DOES {
        /// Own breath, in percent of a full one.
        Breath "breath",
        /// The other one's, less.
        Drain "drain",
        /// The other one is pushed back, in centimetres a second.
        Push "push",
        /// Loses footing, in steps of a 60th of a second.
        Stagger "stagger",
        /// Percent of the blow's harm, once more over `seconds`.
        Burn "burn",
        /// Percent slower for `seconds`.
        Chill "chill",
        /// Percent faster for `seconds`.
        Haste "haste",
        /// Turns onto the own spring.
        Wind "wind",
        /// Turns off the other one's spring.
        Unwind "unwind",
        /// Percent less harm taken for `seconds`.
        Guard "guard",
        /// Percent more harm with the next blow within `seconds`.
        Edge "edge",
        /// The one it is about is seen by the whole own team for `seconds`.
        Mark "mark",
        /// The wearer is seen and heard less, percent for `seconds`.
        Hush "hush",
        /// Light, in metres, for `seconds`.
        Light "light",
        /// Tears so many plates loose.
        Shed "shed",
        /// Wear that comes back to the piece, in blows.
        Mend "mend",
        /// Own wear, in blows: an act that only takes.
        Fray "fray",
        /// Own breath, less: an act that only takes.
        Tire "tire",
        /// Mates within ten metres get so much breath, in percent.
        Rally "rally",
        /// Gathers so many percent faster as long as it goes on without a break of `seconds`, each time more.
        Swing "swing",
    }
    /// What has to be so for a number to count. The world looks a few times a second.
    While WHILES {
        Night "night",
        Rain "rain",
        Winter "winter",
        Wound "wound",
        Unwound "unwound",
        /// Below a third of a whole life.
        LowLife "low_life",
        Alone "alone",
        BesideMate "beside_mate",
        OwnLand "own_land",
        /// On an expedition or a raid.
        Away "away",
        /// Has not walked for two seconds.
        Still "still",
        Running "running",
        /// Has lost at least one plate.
        Bare "bare",
        Smoke "smoke",
    }
    /// What a piece gets used to by being used.
    Habit HABITS {
        Cutting "cutting",
        Crushing "crushing",
        Stabbing "stabbing",
        Shooting "shooting",
        Casting "casting",
        Parrying "parrying",
        /// Armour that takes blows.
        Bearing "bearing",
        Felling "felling",
        Mining "mining",
        Reaping "reaping",
        Climbing "climbing",
        Hauling "hauling",
        Drilling "drilling",
        Winding "winding",
        Throwing "throwing",
        Fetching "fetching",
        Travelling "travelling",
        /// A spade.
        Digging "digging",
        /// A rod.
        Listening "listening",
    }
}

pub const STAT_COUNT: usize = 35;
const _: () = assert!(STATS.len() == STAT_COUNT && WHILES.len() <= 32);
/// In percent over the usual, one for each of [`STATS`]. 0: no change.
pub type Stats = [i32; STAT_COUNT];

/// Something that happens at a moment. It rests for `rest_s` afterwards.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Act {
    pub when: When,
    pub does: Does,
    pub amount: u32,
    pub seconds: u32,
    pub rest_s: u32,
}

/// What a component, a reaction or a habit gives and takes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Gives {
    /// Places in [`Works`' content list of traits](GearRules::traits), and how strong.
    pub traits: Vec<(u8, i32)>,
    pub stats: Stats,
    pub whiles: Vec<(While, Stat, i32)>,
    pub acts: Vec<Act>,
}

impl Default for Gives {
    fn default() -> Self {
        Self { traits: vec![], stats: [0; STAT_COUNT], whiles: vec![], acts: vec![] }
    }
}

#[derive(Clone, Debug)]
pub struct Trait {
    pub id: String,
    /// Its opposite: the weaker of both is gone, and takes as much off the stronger.
    pub against: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct Socket {
    pub id: String,
    /// What fits: components with this `socket`.
    pub takes: String,
    /// Only whoever can do this fills it.
    pub skill: Option<Ability>,
}

/// A kind of piece: its goods, and what can be fitted to it.
#[derive(Clone, Debug)]
pub struct Pattern {
    pub id: String,
    pub goods: Vec<ItemId>,
    /// Where it is worn, see [`PLACES`].
    pub place: Option<u8>,
    /// Plates that can fall off.
    pub plates: u8,
    /// New sockets only at the end: pieces count them.
    pub sockets: Vec<Socket>,
}

/// Where pieces are worn. The first four are what a fight has always known.
pub const PLACES: [&str; 12] =
    ["weapon", "head", "body", "limbs", "hands", "feet", "back", "belt", "tool", "shoulders", "arms", "second"];

/// Something that is fitted to a piece, or a material of its first parts (`socket` "base").
#[derive(Clone, Debug)]
pub struct Component {
    /// How saves and messages call it. Never used again for something else.
    pub number: u16,
    pub id: String,
    pub socket: String,
    /// The patterns it fits. Empty: all that have the socket.
    pub fits: Vec<String>,
    pub stage: StageId,
    pub skill: Option<Ability>,
    pub cost: Amounts,
    pub gives: Gives,
}

#[derive(Clone, Debug)]
pub struct Reaction {
    /// Its place in the order, and how saves call it.
    pub number: u16,
    pub id: String,
    /// Looks at all pieces somebody wears together, not at each by itself.
    pub worn: bool,
    pub needs: Vec<(u8, i32)>,
    pub without: Vec<u8>,
    /// Traits that are used up.
    pub eats: Vec<(u8, i32)>,
    pub gives: Gives,
}

/// What a habit gives from so many uses on. The highest that was reached counts.
#[derive(Clone, Debug)]
pub struct Level {
    pub at: u16,
    pub gives: Gives,
}

/// All of it, in the order of the numbers. Empty in content from before.
#[derive(Clone, Debug, Default)]
pub struct GearRules {
    pub traits: Vec<Trait>,
    pub patterns: Vec<Pattern>,
    pub components: Vec<Component>,
    pub reactions: Vec<Reaction>,
    pub habits: BTreeMap<Habit, Vec<Level>>,
}

/// What became of a piece since it was made.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Past {
    /// What it was used for most, and how often, the strongest first. `(0, 0)`: nothing yet.
    pub habits: [(u8, u16); KEPT_HABITS],
    /// How often it was mended, up to 255.
    pub mends: u8,
    /// How many owners lost it.
    pub hands: u8,
}

impl Past {
    /// Used once more, or `times`. A new habit takes the place of the weakest, which has to be worn off first.
    pub fn used(&mut self, habit: Habit, times: u16) {
        let own = (habit as u8, times);
        if times == 0 {
            return;
        }
        if let Some(h) = self.habits.iter_mut().find(|h| h.1 > 0 && h.0 == own.0) {
            h.1 = h.1.saturating_add(times);
        } else if let Some(free) = self.habits.iter_mut().find(|h| h.1 == 0) {
            *free = own;
        } else if let Some(last) = self.habits.last_mut() {
            *last = if last.1 > times { (last.0, last.1 - times) } else { own };
        }
        // equal ones in a fixed order, so that there is one form for each thing
        self.habits.sort_by_key(|h| (std::cmp::Reverse(h.1), h.0));
    }
}

/// All that a piece is beyond its goods, its first parts and what is left of it. Nothing for one like any other.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Works {
    /// Which of its owner's pieces it is, given by the world. 0: not told apart yet.
    pub tag: u16,
    /// The numbers of the components in the sockets of its pattern. 0: empty.
    pub parts: [u16; MOST_SOCKETS],
    /// The plates that are gone, one bit each.
    pub lost: u8,
    /// Turns on its spring. For flasks: nothing.
    pub charge: u16,
    pub past: Past,
}

impl Works {
    pub fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

/// A byte that says which there are, then those. Whoever reads refuses any other form of the same.
impl Wire for Works {
    fn put(&self, out: &mut Vec<u8>) {
        let filled = (self.parts.iter().enumerate()).fold(0u16, |bits, (n, p)| bits | u16::from(*p > 0) << n);
        let there =
            [self.tag > 0, filled > 0, self.lost > 0, self.charge > 0, self.past.habits[0].1 > 0, self.past.mends > 0];
        let there = there.into_iter().chain([self.past.hands > 0]);
        out.push(there.enumerate().fold(0, |bits, (n, is)| bits | u8::from(is) << n));
        let mut put = |n: u16| {
            if n > 0 {
                n.put(out)
            }
        };
        put(self.tag);
        put(filled);
        self.parts.into_iter().for_each(&mut put);
        put(self.lost.into());
        put(self.charge);
        let habits = self.past.habits.iter().take_while(|h| h.1 > 0);
        if self.past.habits[0].1 > 0 {
            put(habits.clone().count() as u16);
            // 1 more, because the first has the number 0
            habits.for_each(|(habit, n)| {
                put(u16::from(*habit) + 1);
                put(*n);
            });
        }
        put(self.past.mends.into());
        put(self.past.hands.into());
    }

    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let there = r.byte()?;
        if there >> 7 != 0 {
            return Err(Bad::Value);
        }
        let some = |r: &mut Reader| u16::get(r).and_then(|n| if n > 0 { Ok(n) } else { Err(Bad::Value) });
        let is = |n: u8, r: &mut Reader| if there >> n & 1 == 1 { some(r) } else { Ok(0) };
        let small = |n: u16| u8::try_from(n).map_err(|_| Bad::Value);
        let mut new = Self { tag: is(0, r)?, ..Self::default() };
        let filled = is(1, r)?;
        if filled >> MOST_SOCKETS != 0 {
            return Err(Bad::Value);
        }
        for (n, part) in new.parts.iter_mut().enumerate().filter(|(n, _)| filled >> n & 1 == 1) {
            let _ = n;
            *part = some(r)?;
        }
        new.lost = small(is(2, r)?)?;
        new.charge = is(3, r)?;
        let count = usize::from(is(4, r)?);
        if count > KEPT_HABITS {
            return Err(Bad::Value);
        }
        for h in &mut new.past.habits[..count] {
            *h = (small(some(r)? - 1)?, some(r)?);
        }
        let habits = &new.past.habits[..count];
        let falls = habits.windows(2).all(|w| (w[0].1, w[1].0) > (w[1].1, w[0].0));
        let twice = (1..count).any(|n| habits[..n].iter().any(|h| h.0 == habits[n].0));
        if !falls || twice || habits.iter().any(|h| Habit::from_number(h.0).is_none()) {
            return Err(Bad::Value);
        }
        new.past.mends = small(is(5, r)?)?;
        new.past.hands = small(is(6, r)?)?;
        Ok(new)
    }
}

/// One worn piece for [`Content::sum`].
#[derive(Clone, Debug)]
pub struct Worn {
    pub item: ItemId,
    /// Names of the components of its first parts, for example `head_sky`. Unknown ones give nothing.
    pub base: Vec<String>,
    pub works: Works,
}

/// What all the pieces that somebody wears come to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Sum {
    /// For each trait of the content how strong it is over all, after the reactions.
    pub traits: Vec<i32>,
    /// Over all pieces, without the numbers that are only about a piece itself.
    pub stats: Stats,
    /// The numbers of each piece, in the order in which they were given.
    pub each: Vec<Stats>,
    /// What acts, and which piece (`None`: all together).
    pub acts: Vec<(Option<usize>, Act)>,
    /// The numbers of the reactions that happened, rising, and in which piece.
    pub reactions: Vec<(u16, Option<usize>)>,
}

/// These only count on the piece that has them.
pub fn is_of_the_piece(stat: Stat) -> bool {
    use Stat::*;
    matches!(stat, Cut | Blunt | Stab | Weight | Wear | Charge | Wind | Keep | Learn | Radius | Lasting | Fuse | Power)
}

/// Reactions of one place: a piece, or all of them.
struct Pot {
    traits: Vec<i32>,
    stats: Stats,
}

impl GearRules {
    pub fn component(&self, number: u16) -> Option<&Component> {
        self.components.binary_search_by_key(&number, |c| c.number).ok().map(|i| &self.components[i])
    }
    pub fn component_named(&self, id: &str) -> Option<&Component> {
        self.components.iter().find(|c| c.id == id)
    }
    pub fn reaction(&self, number: u16) -> Option<&Reaction> {
        self.reactions.binary_search_by_key(&number, |c| c.number).ok().map(|i| &self.reactions[i])
    }
    pub fn pattern(&self, item: ItemId) -> Option<&Pattern> {
        self.patterns.iter().find(|p| p.goods.contains(&item))
    }

    /// Whether these components fit into the sockets of this piece, whoever puts them there.
    pub fn fits(&self, item: ItemId, works: &Works) -> bool {
        let Some(pattern) = self.pattern(item) else { return works.parts == [0; MOST_SOCKETS] && works.lost == 0 };
        let good = |(n, number): (usize, &u16)| {
            *number == 0
                || pattern.sockets.get(n).zip(self.component(*number)).is_some_and(|(s, c)| c.suits(pattern, s))
        };
        works.parts.iter().enumerate().all(good) && u32::from(works.lost) < 1 << pattern.plates
    }

    fn cancel(&self, traits: &mut [i32]) {
        for (n, t) in self.traits.iter().enumerate() {
            if let Some(other) = t.against.map(usize::from).filter(|other| *other > n) {
                let less = traits[n].min(traits[other]);
                traits[n] -= less;
                traits[other] -= less;
            }
        }
    }

    fn react(&self, worn: bool, pot: &mut Pot, now: u32, of: Option<usize>, sum: &mut Sum) {
        for r in self.reactions.iter().filter(|r| r.worn == worn) {
            let has = |list: &[(u8, i32)]| list.iter().all(|(t, n)| pot.traits[usize::from(*t)] >= *n);
            if !has(&r.needs) || r.without.iter().any(|t| pot.traits[usize::from(*t)] > 0) {
                continue;
            }
            for (t, n) in &r.eats {
                let left = &mut pot.traits[usize::from(*t)];
                *left = (*left - n).max(0);
            }
            self.add(&r.gives, pot, now, of, sum);
            self.cancel(&mut pot.traits);
            sum.reactions.push((r.number, of));
        }
    }

    fn add(&self, gives: &Gives, pot: &mut Pot, now: u32, of: Option<usize>, sum: &mut Sum) {
        gives.traits.iter().for_each(|(t, n)| pot.traits[usize::from(*t)] += n);
        pot.stats.iter_mut().zip(gives.stats).for_each(|(all, n)| *all += n);
        let so = gives.whiles.iter().filter(|(w, ..)| now >> (*w as u32) & 1 == 1);
        so.for_each(|(_, stat, n)| pot.stats[*stat as usize] += n);
        sum.acts.extend(gives.acts.iter().map(|a| (of, *a)));
    }
}

impl Component {
    pub fn suits(&self, pattern: &Pattern, socket: &Socket) -> bool {
        self.socket == socket.takes && (self.fits.is_empty() || self.fits.contains(&pattern.id))
    }
}

impl Content {
    /// What these pieces come to together. `now` has a bit for each of [`WHILES`] that is so. No number is ever changed
    /// by more than `works_most_pct`, however much is heaped up.
    pub fn sum(&self, pieces: &[Worn], now: u32) -> Sum {
        let rules = &self.gear;
        let count = rules.traits.len();
        let mut sum =
            Sum { traits: vec![0; count], stats: [0; STAT_COUNT], each: vec![], acts: vec![], reactions: vec![] };
        let most = self.balance.get("works_most_pct").map_or(30, |n| (*n).clamp(0, 60) as i32);
        for (i, piece) in pieces.iter().enumerate() {
            let mut pot = Pot { traits: vec![0; count], stats: [0; STAT_COUNT] };
            let base = piece.base.iter().filter_map(|id| rules.component_named(id));
            let fitted = piece.works.parts.iter().filter_map(|n| rules.component(*n));
            for c in base.chain(fitted) {
                rules.add(&c.gives, &mut pot, now, Some(i), &mut sum);
            }
            for (habit, uses) in piece.works.past.habits.iter().filter(|h| h.1 > 0) {
                let levels = Habit::from_number(*habit).and_then(|h| rules.habits.get(&h));
                if let Some(level) = levels.and_then(|l| l.iter().rev().find(|l| l.at <= *uses)) {
                    rules.add(&level.gives, &mut pot, now, Some(i), &mut sum);
                }
            }
            rules.cancel(&mut pot.traits);
            rules.react(false, &mut pot, now, Some(i), &mut sum);
            sum.traits.iter_mut().zip(&pot.traits).for_each(|(all, n)| *all += n);
            for (stat, _) in STATS.iter().filter(|(s, _)| !is_of_the_piece(*s)) {
                sum.stats[*stat as usize] += pot.stats[*stat as usize];
            }
            let mut own = [0; STAT_COUNT];
            STATS
                .iter()
                .filter(|(s, _)| is_of_the_piece(*s))
                .for_each(|(s, _)| own[*s as usize] = pot.stats[*s as usize]);
            sum.each.push(self.bounded(own.map(|n| n.clamp(-most, most)), 0, "works_most_piece"));
        }
        let mut pot = Pot { traits: std::mem::take(&mut sum.traits), stats: sum.stats };
        rules.cancel(&mut pot.traits);
        rules.react(true, &mut pot, now, None, &mut sum);
        let acts = Gives { acts: sum.acts.iter().map(|(_, a)| *a).collect(), ..Gives::default() };
        sum.stats = self.bounded(pot.stats.map(|n| n.clamp(-most, most)), self.worth_of(&acts), "works_most_worth");
        sum.traits = pot.traits;
        sum
    }

    /// Gear can only carry so much good: what is worth more than `most` points in all, acts included, has everything
    /// good about it made smaller, all by the same share. What is bad about it stays.
    fn bounded(&self, mut stats: Stats, acts: i64, most: &str) -> Stats {
        let most = self.balance.get(most).copied().unwrap_or(i64::MAX);
        let point = |id: &str| self.balance.get(&format!("works_point_{id}")).copied().unwrap_or(0);
        let worth: [i64; STAT_COUNT] = std::array::from_fn(|s| i64::from(stats[s]) * point(STATS[s].1));
        let (all, good) = (worth.iter().sum::<i64>() + acts, worth.iter().filter(|w| **w > 0).sum::<i64>());
        if all > most && good > 0 {
            let left = (good - (all - most)).max(0);
            for (stat, _) in stats.iter_mut().zip(worth).filter(|(_, w)| *w > 0) {
                *stat = (i64::from(*stat) * left / good) as i32;
            }
        }
        stats
    }

    /// What a [`Gives`] is worth in points, for the check that nothing is simply best: numbers by `works_point_*`, those
    /// that count only at times by half, acts by `works_point_act_*` for ten of their unit, less the longer they rest.
    pub fn worth_of(&self, gives: &Gives) -> i64 {
        let point = |id: &str| self.balance.get(&format!("works_point_{id}")).copied().unwrap_or(0);
        let always: i64 = STATS.iter().map(|(s, id)| i64::from(gives.stats[*s as usize]) * point(id) * 100).sum();
        let at_times: i64 = gives.whiles.iter().map(|(_, s, n)| i64::from(*n) * point(s.id()) * 50).sum();
        let act = |a: &Act| {
            let does = i64::from(a.amount) * point(&format!("act_{}", a.does.id())) * 10;
            does * 10 / (10 + i64::from(a.rest_s))
        };
        (always + at_times + gives.acts.iter().map(act).sum::<i64>()) / 100
    }

    /// Whether it gives something and whether it takes something.
    pub fn gives_and_takes(&self, gives: &Gives) -> (bool, bool) {
        let point = |id: &str| self.balance.get(&format!("works_point_{id}")).copied().unwrap_or(0);
        let stats = STATS.iter().map(|(s, id)| i64::from(gives.stats[*s as usize]) * point(id));
        let whiles = gives.whiles.iter().map(|(_, s, n)| i64::from(*n) * point(s.id()));
        let acts = gives.acts.iter().map(|a| point(&format!("act_{}", a.does.id())));
        stats.chain(whiles).chain(acts).fold((false, false), |(g, t), n| (g || n > 0, t || n < 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> Content {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
        Content::load(&root).unwrap()
    }

    #[test]
    fn works_come_back_in_one_form() {
        let mut full = Works { tag: 300, lost: 5, charge: 40, ..Works::default() };
        (full.parts[0], full.parts[9]) = (7, 260);
        full.past.used(Habit::Cutting, 3);
        full.past.used(Habit::Parrying, 9);
        (full.past.mends, full.past.hands) = (2, 1);
        for works in [Works::default(), full] {
            assert_eq!(Works::from_bytes(&works.to_bytes()), Ok(works));
        }
        assert_eq!(Works::default().to_bytes(), [0]);
        assert_eq!(full.past.habits[0].0, Habit::Parrying as u8);
        // whatever is accepted has one form
        let mut rng = ff_base::Rng::new(3, "works");
        for _ in 0..200_000 {
            let bytes: Vec<u8> =
                (0..rng.below(12)).map(|_| [0, 1, 2, 3, 5, 16, 31, 127][rng.below(8) as usize]).collect();
            if let Ok(works) = Works::from_bytes(&bytes) {
                assert_eq!(works.to_bytes(), bytes);
            }
        }
    }

    #[test]
    fn a_new_habit_first_wears_off_the_weakest() {
        let mut past = Past::default();
        for (habit, n) in [(Habit::Cutting, 50), (Habit::Parrying, 20), (Habit::Felling, 2)] {
            past.used(habit, n);
        }
        past.used(Habit::Stabbing, 1);
        assert_eq!(past.habits[2], (Habit::Felling as u8, 1));
        past.used(Habit::Stabbing, 1);
        assert_eq!(past.habits[2], (Habit::Stabbing as u8, 1));
        assert_eq!(past.habits[0], (Habit::Cutting as u8, 50));
    }

    #[test]
    fn traits_react_and_lead_to_the_next_reaction() {
        let mut c = content();
        c.balance.insert("works_most_worth".into(), 1000);
        let gives = |traits: &[(u8, i32)], harm| {
            let mut g = Gives { traits: traits.to_vec(), ..Gives::default() };
            g.stats[Stat::Harm as usize] = harm;
            g
        };
        let named = |id: &str, against| Trait { id: id.into(), against };
        c.gear = GearRules {
            traits: vec![named("cold", Some(1)), named("hot", Some(0)), named("ringing", None)],
            ..Default::default()
        };
        let part = |number, gives| Component {
            number,
            id: format!("c{number}"),
            socket: "process".into(),
            fits: vec![],
            stage: StageId(0),
            skill: None,
            cost: vec![],
            gives,
        };
        c.gear.components = vec![part(1, gives(&[(0, 1)], 0)), part(2, gives(&[(1, 3)], 4))];
        let react = |number, worn, needs: &[(u8, i32)], eats: &[(u8, i32)], gives| Reaction {
            number,
            id: format!("r{number}"),
            worn,
            needs: needs.to_vec(),
            without: vec![],
            eats: eats.to_vec(),
            gives,
        };
        c.gear.reactions = vec![
            react(1, false, &[(1, 2)], &[(1, 2)], gives(&[(2, 1)], 5)),
            react(2, false, &[(1, 1)], &[], gives(&[], 50)),
            react(3, true, &[(2, 2)], &[], gives(&[], 50)),
        ];
        let worn = |parts: &[u16]| {
            let mut works = Works::default();
            works.parts[..parts.len()].copy_from_slice(parts);
            Worn { item: ItemId(0), base: vec![], works }
        };
        // hot 3 less cold 1 is hot 2: rings, and is used up before the second one can happen
        let one = c.sum(&[worn(&[1, 2])], 0);
        assert_eq!((one.traits, one.reactions), (vec![0, 0, 1], vec![(1, Some(0))]));
        assert_eq!(one.stats[Stat::Harm as usize], 9);
        // two of them ring together, and nothing goes beyond the most
        let two = c.sum(&[worn(&[1, 2]), worn(&[1, 2])], 0);
        assert_eq!(two.reactions, [(1, Some(0)), (1, Some(1)), (3, None)]);
        assert_eq!(i64::from(two.stats[Stat::Harm as usize]), c.balance["works_most_pct"]);
    }

    /// Prints what everything is worth. The loader refuses what lies outside of the budget.
    #[test]
    #[ignore = "a table to look at"]
    fn worth_table() {
        let c = content();
        for r in &c.gear.reactions {
            println!("{:4} {:4} {}", c.worth_of(&r.gives), r.number, r.id);
        }
        for p in &c.gear.components {
            println!("{:4} {:4} {} ({})", c.worth_of(&p.gives), p.number, p.id, p.socket);
        }
    }

    #[test]
    fn many_builds_differ_and_none_is_best() {
        let c = content();
        let sword = c.find_item("fine_longsword").unwrap();
        let pattern = c.gear.pattern(sword).unwrap();
        // every socket gets each of its components once, in step, so that all come up together with others
        let lists: Vec<Vec<u16>> = (pattern.sockets.iter())
            .map(|s| c.gear.components.iter().filter(|p| p.suits(pattern, s)).map(|p| p.number).collect())
            .collect();
        let mut rng = ff_base::Rng::new(5, "builds");
        let (mut seen, mut happened) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
        let (mut one_sided, mut least, mut most) = (0, 0, 0);
        for _ in 0..4000 {
            let mut works = Works::default();
            for (part, list) in works.parts.iter_mut().zip(&lists) {
                *part = if list.is_empty() { 0 } else { list[rng.below(list.len() as u64) as usize] };
            }
            let head = ["head_steel", "head_sky", "head_bronze", "head_oak"][rng.below(4) as usize];
            let sum = c.sum(&[Worn { item: sword, base: vec![head.into()], works }], 0);
            let stats = std::array::from_fn(|s| sum.stats[s] + sum.each[0][s]);
            let gives = Gives { stats, acts: sum.acts.iter().map(|a| a.1).collect(), ..Gives::default() };
            let (good, bad) = c.gives_and_takes(&gives);
            one_sided += u32::from(!(good && bad));
            let worth = c.worth_of(&gives);
            (least, most) = (least.min(worth), most.max(worth));
            happened.extend(sum.reactions.iter().map(|r| r.0));
            seen.insert((sum.stats, sum.reactions));
        }
        println!(
            "worth {least} to {most}, {one_sided} one-sided, {} different, {} reactions",
            seen.len(),
            happened.len()
        );
        assert!(one_sided <= 40, "{one_sided} of 4000 are only better or only worse");
        // a flaw alone may take 20
        assert!(
            least >= -70 && most <= c.balance["works_most_worth"] + c.balance["works_most_piece"],
            "worth from {least} to {most}"
        );
        assert!(seen.len() > 3000, "only {} different ones", seen.len());
        assert!(happened.len() >= 8, "only {} reactions", happened.len());
    }
}
