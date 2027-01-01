//! What a guild, its master works and refining make of a machine and of a player: docs/plan/CALLINGS.md. The server, the
//! mirrors of the players and the screens all work it out from here.

use crate::{Ability, Amounts, Content, ItemId, Knack, MachineId, RecipeId};
use ff_base::{wire_enum, wire_struct, Bad, Reader, Wire};

wire_enum! {
    /// The craft a player has chosen. The numbers are in saves and messages.
    #[derive(Copy, PartialOrd, Ord, Hash)]
    pub enum Guild {
        1 Smiths {},
        2 Weavers {},
        3 Millwrights {},
        4 Carters {},
        5 Alchemists {},
        6 Prospectors {},
        7 Masons {},
        8 Clockmakers {},
        9 Growers {},
        10 Wardens {},
    }
}

impl Guild {
    pub const ALL: [Self; 10] = [
        Self::Smiths {},
        Self::Weavers {},
        Self::Millwrights {},
        Self::Carters {},
        Self::Alchemists {},
        Self::Prospectors {},
        Self::Masons {},
        Self::Clockmakers {},
        Self::Growers {},
        Self::Wardens {},
    ];

    /// The id in the content.
    pub fn id(self) -> &'static str {
        match self {
            Self::Smiths {} => "smiths",
            Self::Weavers {} => "weavers",
            Self::Millwrights {} => "millwrights",
            Self::Carters {} => "carters",
            Self::Alchemists {} => "alchemists",
            Self::Prospectors {} => "prospectors",
            Self::Masons {} => "masons",
            Self::Clockmakers {} => "clockmakers",
            Self::Growers {} => "growers",
            Self::Wardens {} => "wardens",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.id() == id)
    }
}

/// The ranks of a guild, each with so many master works of which one is in use.
pub const GUILD_RANKS: u8 = 5;
pub const WORKS_PER_RANK: u8 = 3;

/// Which master work of each rank is in use: two bits for each rank, 0 none, else 1 to 3. The ranks are filled from the
/// first on, so their number is the rank of the member.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Marks(u16);

impl Marks {
    /// The one in use at a rank, which counts from 1.
    pub fn pick(self, rank: u8) -> Option<u8> {
        let at = u32::from(rank).checked_sub(1).filter(|r| *r < GUILD_RANKS.into())?;
        Some((self.0 >> (2 * at)) as u8 & 3).filter(|p| *p > 0)
    }

    /// With this one in use at that rank, if the ranks before it are filled.
    pub fn with(self, rank: u8, pick: u8) -> Option<Self> {
        let possible = (1..=GUILD_RANKS).contains(&rank) && (1..=WORKS_PER_RANK).contains(&pick);
        if !possible || self.rank() + 1 < rank {
            return None;
        }
        let at = 2 * u32::from(rank - 1);
        Some(Self(self.0 & !(3 << at) | u16::from(pick) << at))
    }

    /// 0 to 5.
    pub fn rank(self) -> u8 {
        (1..=GUILD_RANKS).take_while(|r| self.pick(*r).is_some()).count() as u8
    }

    /// Only the first ranks of it.
    pub fn up_to(self, rank: u8) -> Self {
        Self(self.0 & ((1u32 << (2 * u32::from(rank.min(GUILD_RANKS)))) - 1) as u16)
    }

    /// These, and what `old` has in the ranks above them.
    pub fn over(self, old: Self) -> Self {
        Self(self.0 | old.0 & !((1u32 << (2 * u32::from(self.rank()))) - 1) as u16)
    }

    pub fn number(self) -> u16 {
        self.0
    }

    pub fn from_number(number: u16) -> Option<Self> {
        let marks = Self(number);
        (marks.up_to(marks.rank()) == marks).then_some(marks)
    }
}

impl Wire for Marks {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        Self::from_number(u16::get(r)?).ok_or(Bad::Value)
    }
}

/// A line takes no more steps than this.
pub const REFINE_MOST: u8 = 5;
/// The lines there can be.
pub const REFINE_LINES: usize = 7;
/// So many steps more may be in a machine that somebody with [`Ability::ExtraPoint`] refines.
pub const EXTRA_POINTS: u8 = 2;

/// How far a machine is refined in each line, four bits for each.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Lines(u32);

impl Lines {
    /// The steps in a line, which counts from 0.
    pub fn steps(self, line: usize) -> u8 {
        if line < REFINE_LINES {
            (self.0 >> (4 * line)) as u8 & 15
        } else {
            0
        }
    }

    pub fn with(self, line: usize, steps: u8) -> Option<Self> {
        if line >= REFINE_LINES || steps > REFINE_MOST {
            return None;
        }
        Some(Self(self.0 & !(15 << (4 * line)) | u32::from(steps) << (4 * line)))
    }

    /// All steps together.
    pub fn points(self) -> u8 {
        (0..REFINE_LINES).map(|l| self.steps(l)).sum()
    }

    pub fn is_plain(self) -> bool {
        self.0 == 0
    }
}

impl Wire for Lines {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let lines = Self(u32::get(r)?);
        let good = lines.0 >> (4 * REFINE_LINES) == 0 && (0..REFINE_LINES).all(|l| lines.steps(l) <= REFINE_MOST);
        good.then_some(lines).ok_or(Bad::Value)
    }
}

/// The strongest a quality of a hall can be.
pub const HALL_MOST: u8 = 4;
/// Somebody who makes this much of a quality gets all of what it gives.
pub const LIKES_MOST: u8 = 3;

/// The light, air and calm that what stands around a machine gives it, each from 0 to [`HALL_MOST`].
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Hall {
    pub light: u8,
    pub air: u8,
    pub calm: u8,
}

impl Hall {
    pub fn new([light, air, calm]: [u8; 3]) -> Option<Self> {
        (light.max(air).max(calm) <= HALL_MOST).then_some(Self { light, air, calm })
    }

    pub fn steps(self) -> [u8; 3] {
        [self.light, self.air, self.calm]
    }

    pub fn is_none(self) -> bool {
        self == Self::default()
    }
}

/// One byte.
impl Wire for Hall {
    fn put(&self, out: &mut Vec<u8>) {
        let each = HALL_MOST + 1;
        out.push(self.light + each * (self.air + each * self.calm));
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let (n, each) = (u8::get(r)?, HALL_MOST + 1);
        Self::new([n % each, n / each % each, n / each / each]).ok_or(Bad::Value)
    }
}

/// Light, air or calm.
#[derive(Clone, Debug)]
pub struct HallQuality {
    pub id: String,
    /// How much of the walls and the roof has to give it for each step, in percent.
    pub from_pct: [u8; 4],
    /// What each step makes of a machine that makes the most of it.
    pub steps: [Touch; 4],
}

wire_struct! {
    /// A guild with the master works in use, as machines and players carry them.
    #[derive(Copy, PartialOrd, Ord)]
    pub struct Craft {
        pub guild: Guild,
        pub marks: Marks,
    }
}

/// How often a [`Touch`] counts.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Each {
    #[default]
    Once,
    /// For every tier above the first.
    Tier,
    /// For every part inside that does anything.
    Part,
    /// For every step that it is refined.
    Point,
    /// Once, and only without any part inside.
    Bare,
}

impl Each {
    pub const ALL: [(&'static str, Self); 5] = [
        ("once", Self::Once),
        ("tier", Self::Tier),
        ("part", Self::Part),
        ("point", Self::Point),
        ("bare", Self::Bare),
    ];
}

/// What something makes of a machine, in percent of the same machine without it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Touch {
    /// Only these machines of the craft, in rising order. None: all of them.
    pub machines: Vec<MachineId>,
    pub each: Each,
    pub speed_pct: u32,
    pub power_pct: u32,
    /// What an engine or wheel gives, and how long its fuel lasts.
    pub force_pct: u32,
    pub fuel_pct: u32,
    /// What comes out besides the first product, and room for goods inside.
    pub waste_pct: u32,
    pub room_pct: u32,
    pub noise_pct: u32,
    /// How long raiders need to pull the key part out.
    pub pull_pct: u32,
    /// Every so many runs one takes nothing. 0: never.
    pub free_every: u8,
    /// Every so many runs of a recipe that leaves something over one gives its first product twice. 0: never.
    pub extra_every: u8,
}

impl Default for Touch {
    fn default() -> Self {
        Self {
            machines: vec![],
            each: Each::Once,
            speed_pct: 100,
            power_pct: 100,
            force_pct: 100,
            fuel_pct: 100,
            waste_pct: 100,
            room_pct: 100,
            noise_pct: 100,
            pull_pct: 100,
            free_every: 0,
            extra_every: 0,
        }
    }
}

impl Touch {
    /// What the content calls the percentages.
    pub const NAMES: [&'static str; 8] =
        ["speed_pct", "power_pct", "force_pct", "fuel_pct", "waste_pct", "room_pct", "noise_pct", "pull_pct"];

    pub fn numbers(&self) -> [u32; 8] {
        let Self { speed_pct, power_pct, force_pct, fuel_pct, waste_pct, room_pct, noise_pct, pull_pct, .. } = *self;
        [speed_pct, power_pct, force_pct, fuel_pct, waste_pct, room_pct, noise_pct, pull_pct]
    }

    pub fn numbers_mut(&mut self) -> [&mut u32; 8] {
        let Self { speed_pct, power_pct, force_pct, fuel_pct, waste_pct, room_pct, noise_pct, pull_pct, .. } = self;
        [speed_pct, power_pct, force_pct, fuel_pct, waste_pct, room_pct, noise_pct, pull_pct]
    }

    pub fn is_nothing(&self) -> bool {
        self.numbers() == Self::default().numbers() && self.free_every == 0 && self.extra_every == 0
    }

    /// The same with only so many parts of `of` left of it.
    pub fn part(&self, part: u8, of: u8) -> Self {
        let (part, of) = (u32::from(part), u32::from(of));
        let mut all = self.clone();
        for pct in all.numbers_mut() {
            *pct = (100 * of + *pct * part - 100 * part) / of;
        }
        for every in [&mut all.free_every, &mut all.extra_every] {
            *every = if part == 0 { 0 } else { (u32::from(*every) * of / part).min(255) as u8 };
        }
        all
    }

    /// Adds another one that counts so many times. Percentages multiply, rounded down; of two that both give a run for
    /// nothing now and then, both give theirs.
    fn add(&mut self, other: &Self, times: u32) {
        if times == 0 {
            return;
        }
        for (own, new) in self.numbers_mut().into_iter().zip(other.numbers()) {
            let new = (100 + (i64::from(new) - 100) * i64::from(times)).max(10) as u32;
            *own = (*own * new / 100).clamp(1, 10_000);
        }
        let more = |every: u8| u32::from(every).div_ceil(times);
        self.free_every = both(self.free_every, more(other.free_every));
        self.extra_every = both(self.extra_every, more(other.extra_every));
    }
}

/// One in `a` runs and one in `b` runs together, 0 being never.
fn both(a: u8, b: u32) -> u8 {
    let a = u32::from(a);
    match (a, b) {
        (0, 0) => 0,
        (0, n) | (n, 0) => n.clamp(2, 255) as u8,
        (a, b) => (a * b).div_ceil(a + b).clamp(2, 255) as u8,
    }
}

/// What a guild or a master work gives.
#[derive(Clone, Default, Debug)]
pub struct Gift {
    /// To machines of the craft that such a player builds or tunes.
    pub touches: Vec<Touch>,
    /// To the player.
    pub knack: Knack,
    pub ability: Option<Ability>,
    /// What such hands can make besides what everybody can. Rising.
    pub by_hand: Vec<RecipeId>,
    /// Room of the carts and saddlebags that this player builds, in percent. 0: no change.
    pub carry_pct: u32,
    /// Ticks between two goods on belts that this player lays, in percent; never below two. 0: no change.
    pub gap_pct: u32,
}

/// One of the three master works of a rank.
#[derive(Clone, Debug)]
pub struct Work {
    pub id: String,
    pub name: String,
    /// The goods it is made of.
    pub price: Amounts,
    pub gift: Gift,
}

/// What a guild gives. Only ever a gain: outside its craft nothing changes.
#[derive(Clone, Debug)]
pub struct GuildRules {
    pub guild: Guild,
    /// The machines of its craft, in rising order. One that such a player builds or tunes carries the craft.
    pub machines: Vec<MachineId>,
    /// Its craft is for every machine: it never takes the place of another.
    pub every_machine: bool,
    /// What every member gets.
    pub gift: Gift,
    /// The master works, three for each rank.
    pub works: Vec<Work>,
    /// What this player makes faster by hand, in rising order, and how fast in percent.
    pub hand: Vec<ItemId>,
    pub hand_speed_pct: u32,
    /// What it takes out of the bag to change over to this guild from another.
    pub change_cost: Amounts,
}

impl GuildRules {
    pub fn has_machine(&self, machine: MachineId) -> bool {
        self.machines.binary_search(&machine).is_ok()
    }

    pub fn work(&self, rank: u8, pick: u8) -> Option<&Work> {
        let possible = (1..=GUILD_RANKS).contains(&rank) && (1..=WORKS_PER_RANK).contains(&pick);
        self.works.get(usize::from(possible.then(|| (rank - 1) * WORKS_PER_RANK + pick - 1)?))
    }

    /// What a member with these master works has.
    pub fn gifts(&self, marks: Marks) -> impl Iterator<Item = &Gift> {
        let works = (1..=GUILD_RANKS).filter_map(move |r| self.work(r, marks.pick(r)?));
        std::iter::once(&self.gift).chain(works.map(|w| &w.gift))
    }

    /// The gap of a belt of this craft, from the gap of its kind.
    pub fn belt_gap(&self, marks: Marks, gap: u32) -> u32 {
        let less =
            self.gifts(marks).filter(|g| g.gap_pct > 0).fold(u64::from(gap), |n, g| n * u64::from(g.gap_pct) / 100);
        u32::try_from(less).unwrap_or(gap).max(2).min(gap)
    }

    /// Every gap that a belt of this craft can have.
    pub fn belt_gaps(&self, gap: u32) -> Vec<u32> {
        let mut gaps = vec![u64::from(gap)];
        let less = |gaps: &[u64], pct: u32| -> Vec<u64> { gaps.iter().map(|g| g * u64::from(pct) / 100).collect() };
        gaps = less(&gaps, if self.gift.gap_pct > 0 { self.gift.gap_pct } else { 100 });
        for rank in self.works.chunks(WORKS_PER_RANK.into()) {
            for pct in rank.iter().map(|w| w.gift.gap_pct).filter(|p| *p > 0) {
                gaps.extend(less(&gaps, pct));
            }
        }
        gaps.into_iter().map(|g| u32::try_from(g).unwrap_or(gap).max(2).min(gap)).collect()
    }

    /// The room of a cart of this craft, from the room of its kind.
    pub fn room(&self, marks: Marks, slots: u16) -> u16 {
        let more = self.gifts(marks).filter(|g| g.carry_pct > 0);
        let room = more.fold(u32::from(slots) * 100, |n, g| n * g.carry_pct / 100) / 100;
        u16::try_from(room).unwrap_or(u16::MAX).max(slots)
    }

    /// Whether carts are its craft at all.
    pub fn is_for_carts(&self) -> bool {
        self.gift.carry_pct > 0
    }
}

/// One line in which a machine can be refined, step by step.
#[derive(Clone, Debug)]
pub struct Refining {
    pub id: String,
    /// What each step does.
    pub touch: Touch,
    /// What the first step takes on a machine whose tier is of the first stage, the second stage and so on. The second step
    /// takes twice as much, the third three times.
    pub price: Vec<Amounts>,
}

impl Content {
    /// What its craft, its refining and the hall around it make of a machine. `tier` and `parts` are those that work.
    pub fn touch(&self, id: MachineId, craft: Option<Craft>, lines: Lines, hall: Hall, tier: u8, parts: u32) -> Touch {
        let mut all = self.hall_touch(id, hall);
        if craft.is_none() && lines.is_plain() {
            return all;
        }
        let points = u32::from(lines.points());
        let times = |t: &Touch| match t.each {
            Each::Once => 1,
            Each::Tier => u32::from(tier),
            Each::Part => parts,
            Each::Point => points,
            Each::Bare => u32::from(parts == 0),
        };
        if let Some((craft, rules)) = craft.and_then(|c| Some((c, self.guild(c.guild)?))) {
            if rules.has_machine(id) {
                let touches = rules.gifts(craft.marks).flat_map(|g| &g.touches);
                for t in touches.filter(|t| t.machines.is_empty() || t.machines.binary_search(&id).is_ok()) {
                    all.add(t, times(t));
                }
            }
        }
        for (line, r) in self.refining.iter().enumerate() {
            all.add(&r.touch, lines.steps(line).into());
        }
        all
    }

    /// What such a hall makes of a machine.
    pub fn hall_touch(&self, id: MachineId, hall: Hall) -> Touch {
        let mut all = Touch::default();
        let Some(m) = self.machine(id).filter(|_| !hall.is_none()) else { return all };
        for ((quality, step), likes) in self.halls.iter().zip(hall.steps()).zip(m.hall) {
            if let Some(touch) = usize::from(step).checked_sub(1).and_then(|s| quality.steps.get(s)) {
                all.add(&touch.part(likes, LIKES_MOST), 1);
            }
        }
        all
    }

    /// Whether this line does anything for a machine of this kind.
    pub fn may_refine(&self, id: MachineId, line: usize) -> bool {
        let (Some(m), Some(r)) = (self.machine(id), self.refining.get(line)) else { return false };
        let t = &r.touch;
        let makes_force = m.kind == crate::MachineKind::Generator;
        let feeds = |r: &&crate::Recipe| r.machines.contains(&id);
        let runs = self.recipes.iter().filter(feeds).any(|r| !r.inputs.is_empty());
        let leaves = self.recipes.iter().filter(feeds).any(|r| r.outputs.len() > 1);
        let at_work = runs || m.kind == crate::MachineKind::Extractor;
        (t.speed_pct > 100 && at_work)
            || (t.power_pct < 100 && at_work && m.power_w > 0)
            || (t.force_pct > 100 && makes_force)
            || (t.fuel_pct > 100 && makes_force && m.source == Some(crate::Source::Fuel))
            || (t.waste_pct > 100 && leaves)
            || (t.room_pct > 100 && at_work)
            || (t.noise_pct < 100 && m.loudness > 0 && (at_work || makes_force))
            || (t.pull_pct > 100 && m.tiers.iter().any(|t| t.key_part.is_some()))
            || (t.free_every > 0 && runs)
            || (t.extra_every > 0 && leaves)
    }

    /// How many steps a machine of this kind and tier takes in all lines together. 0: it can't be refined.
    pub fn refine_points(&self, id: MachineId, tier: u8) -> u8 {
        let Some(m) = self.machine(id) else { return 0 };
        if !(0..self.refining.len()).any(|l| self.may_refine(id, l)) {
            return 0;
        }
        if m.tiers.is_empty() {
            4
        } else {
            2 * (tier.min(m.tiers.len() as u8) + 1)
        }
    }

    /// What it takes to bring a machine from one state of refining to another, for hands with this `refine_pct`. Steps that
    /// are taken out give nothing back. However good the hands, it never takes less than `refine_least_pct`.
    pub fn refine_cost(&self, id: MachineId, tier: u8, from: Lines, to: Lines, pct: u32) -> Amounts {
        let Some(m) = self.machine(id) else { return vec![] };
        let of = tier.checked_sub(1).and_then(|t| m.tiers.get(usize::from(t))).map_or(m.stage, |t| t.stage);
        let stage = self.stage(of).map_or(1, |s| s.order).max(1) as usize;
        let least = self.balance.get("refine_least_pct").copied().unwrap_or(1).clamp(1, 100) as u32;
        let (mut all, pct) = (Amounts::new(), pct.max(least));
        for (line, r) in self.refining.iter().enumerate() {
            let Some(price) = r.price.get(stage.min(r.price.len()) - 1) else { continue };
            let steps: u32 = (from.steps(line) + 1..=to.steps(line)).map(u32::from).sum();
            for (item, n) in price.iter().filter(|_| steps > 0) {
                let n = (n * steps * pct).div_ceil(100).max(1);
                match all.iter_mut().find(|(i, _)| i == item) {
                    Some((_, had)) => *had += n,
                    None => all.push((*item, n)),
                }
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> Content {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
        Content::load(&folder).unwrap()
    }

    fn marks(picks: &[u8]) -> Marks {
        picks.iter().zip(1..).fold(Marks::default(), |m, (pick, rank)| m.with(rank, *pick).unwrap())
    }

    #[test]
    fn marks_fill_up_from_the_first_rank() {
        let m = marks(&[2, 3]);
        assert_eq!((m.rank(), m.pick(1), m.pick(2), m.pick(3)), (2, Some(2), Some(3), None));
        assert_eq!((m.with(4, 1), m.with(3, 4), m.with(0, 1)), (None, None, None));
        assert_eq!(m.with(1, 1), Some(marks(&[1, 3])));
        assert_eq!((m.up_to(1), Marks::from_number(m.number())), (marks(&[2]), Some(m)));
        // the second rank without the first
        assert_eq!(Marks::from_number(0b0100), None);
    }

    #[test]
    fn what_a_craft_makes_of_a_machine() {
        let c = content();
        let hearth = c.find_machine("hearth").unwrap();
        let of = |m: &[u8], tier, parts| {
            let craft = Craft { guild: Guild::Smiths {}, marks: marks(m) };
            let t = c.touch(hearth, Some(craft), Lines::default(), Hall::default(), tier, parts);
            (t.speed_pct, t.power_pct, t.free_every)
        };
        assert_eq!(of(&[], 0, 0), (125, 100, 0));
        // long bellows; twin tuyeres count for each tier; trip hammer for each part
        assert_eq!(of(&[1], 0, 0), (137, 108, 0));
        assert_eq!(of(&[1, 1], 3, 0), (153, 108, 0));
        assert_eq!(of(&[2, 2, 1], 0, 2), (140, 82, 24));
        // hot blast is not for a hearth
        assert_eq!(of(&[2, 2, 2, 1], 0, 0), of(&[2, 2, 2], 0, 0));
        // and none of it for a loom
        let loom = c.find_machine("weaving_shed").unwrap();
        let craft = Some(Craft { guild: Guild::Smiths {}, marks: marks(&[1]) });
        assert!(c.touch(loom, craft, Lines::default(), Hall::default(), 0, 0).is_nothing());
        // two crafts of free runs add up: one in six and one in thirty is one in five
        let craft = Some(Craft { guild: Guild::Weavers {}, marks: marks(&[1]) });
        assert_eq!(c.touch(loom, craft, Lines::default(), Hall::default(), 0, 0).free_every, 5);
    }

    #[test]
    fn what_a_hall_makes_of_a_machine() {
        let c = content();
        let of = |id: &str, hall| c.hall_touch(c.find_machine(id).unwrap(), Hall::new(hall).unwrap());
        // a hearth makes the most of air and little of the others
        let t = of("hearth", [0, 4, 0]);
        assert_eq!((t.speed_pct, t.fuel_pct, t.power_pct, t.noise_pct, t.free_every), (112, 116, 100, 100, 0));
        let t = of("hearth", [4, 0, 4]);
        assert_eq!((t.speed_pct, t.power_pct, t.noise_pct, t.free_every), (100, 94, 86, 66));
        // a loom wants light
        assert_eq!(of("weaving_shed", [4, 1, 0]).free_every, 22);
        // a windmill stands outdoors, and nothing is nothing
        assert!(of("windmill", [4, 4, 4]).is_nothing() && of("hearth", [0, 0, 0]).is_nothing());
        // with a craft they multiply
        let craft = Some(Craft { guild: Guild::Smiths {}, marks: marks(&[]) });
        let hearth = c.find_machine("hearth").unwrap();
        let hall = Hall { light: 0, air: 2, calm: 0 };
        assert_eq!(c.touch(hearth, craft, Lines::default(), hall, 0, 0).speed_pct, 132);
        // more is never worse, and no machine that likes nothing says that it does
        for (m, id) in c.machines.iter().zip(0..).filter(|(m, _)| m.hall != [0; 3]) {
            for quality in 0..3 {
                let at = |step| {
                    let mut hall = [0; 3];
                    hall[quality] = step;
                    c.hall_touch(MachineId(id), Hall::new(hall).unwrap())
                };
                for step in 1..=HALL_MOST {
                    let (a, b) = (at(step - 1), at(step));
                    assert_eq!(a == b, m.hall[quality] == 0, "{} {quality} {step}", m.id);
                    assert!(b.speed_pct >= a.speed_pct && b.power_pct <= a.power_pct && b.noise_pct <= a.noise_pct);
                    assert!(a.free_every == 0 || b.free_every < a.free_every || a == b);
                }
            }
        }
        for n in 0..=255u8 {
            let hall = Hall::from_bytes(&[n]);
            assert_eq!(hall.is_ok(), n < 125);
            assert!(hall.is_err() || hall.unwrap().to_bytes() == [n]);
        }
    }

    #[test]
    fn refining_costs_more_with_every_step() {
        let c = content();
        let hearth = c.find_machine("hearth").unwrap();
        let none = Lines::default();
        let (one, three) = (none.with(0, 1).unwrap(), none.with(0, 3).unwrap());
        let sum = |a: &Amounts| a.iter().map(|(_, n)| n).sum::<u32>();
        let first = sum(&c.refine_cost(hearth, 0, none, one, 100));
        assert_eq!(sum(&c.refine_cost(hearth, 0, none, three, 100)), 6 * first);
        assert_eq!(sum(&c.refine_cost(hearth, 0, one, three, 100)), 5 * first);
        assert!(c.refine_cost(hearth, 0, three, one, 100).is_empty());
        assert_eq!((c.refine_points(hearth, 0), c.refine_points(hearth, 4)), (2, 10));
        assert_eq!(c.touch(hearth, None, three, Hall::default(), 0, 0).speed_pct, 124);
        let chest = c.find_machine("chest").unwrap();
        assert_eq!(c.refine_points(chest, 0), 0);
        // a charcoal clamp draws no force, so there is none to save
        assert!(!c.may_refine(c.find_machine("charcoal_clamp").unwrap(), 1));
    }

    #[test]
    fn every_work_and_line_does_something() {
        let c = content();
        assert_eq!((c.guilds.len(), c.refining.len()), (Guild::ALL.len(), REFINE_LINES));
        for g in &c.guilds {
            // what touches machines has machines to touch, and the names differ
            for (w, at) in g.works.iter().zip(0u8..) {
                let marks = Marks::default();
                let marks = (1..at / 3 + 1).fold(marks, |m, r| m.with(r, 1).unwrap()).with(at / 3 + 1, at % 3 + 1);
                assert!(marks.is_some_and(|m| g.gifts(m).count() == usize::from(at / 3 + 2)), "{}", w.id);
                assert!(w.gift.touches.is_empty() || !g.machines.is_empty(), "{} touches nothing", w.id);
            }
        }
        for m in 0..c.machines.len() as u16 {
            let lines = (0..REFINE_LINES).filter(|l| c.may_refine(MachineId(m), *l)).count();
            let kind = c.machines[usize::from(m)].kind;
            let plain = !matches!(
                kind,
                crate::MachineKind::Crafter | crate::MachineKind::Extractor | crate::MachineKind::Generator
            );
            assert!(lines >= 2 || plain && lines == 0, "{} has {lines} lines", c.machines[usize::from(m)].id);
        }
    }

    /// What is taken out of a refined machine never gives back more than the best hands have paid for it.
    #[test]
    fn nobody_gets_more_out_of_a_refined_machine_than_went_in() {
        let c = content();
        let least = c.balance["refine_least_pct"];
        let all: Vec<u8> = c.skills.iter().map(|s| s.number).collect();
        let skills = all.iter().filter_map(|n| c.skill(*n));
        let most =
            Content::tuned(skills, |_| crate::GRADES, "skill_salvage_pct", c.balance["skill_salvage_pct"] as u64);
        assert!(most > 0 && (most as i64) < least, "{most} of {least}");
        let hearth = c.find_machine("hearth").unwrap();
        let sum = |a: &Amounts| a.iter().map(|(_, n)| u64::from(*n)).sum::<u64>();
        let one = Lines::default().with(0, 1).unwrap();
        let cost = |pct| sum(&c.refine_cost(hearth, 0, Lines::default(), one, pct));
        assert!(cost(1) == cost(least as u32) && cost(1) < cost(100));
    }
}
