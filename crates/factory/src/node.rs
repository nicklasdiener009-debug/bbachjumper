//! What stands at the ends of belts, and what it does at a tick at which it is woken.

use crate::belt::Belt;
use crate::clock::{Clock, NEVER};
use crate::fields::{self, Bed};
use crate::power::Pin;
use crate::share::Share;
use crate::slab::Slab;
use crate::tally::Tally;
use crate::Flows;
use ff_api::{Deposit, EntityId, Filter, PlayerId, Signal, TeamId};
use ff_base::TICKS_PER_SECOND;
use ff_content::{
    Content, Craft, Form, ItemId, Lines, Machine, MachineId, MachineKind, RecipeId, SlotPart, Source, Touch,
    TransportId, Warmth, Yield, BOOST_SLOTS, PART_SLOTS,
};
use std::collections::BTreeMap;

/// No content allows a machine to run faster, in percent.
pub const MOST_SPEED: u32 = 250;
/// What is in the slots of a machine: tool, drive, mount, then three for speed parts.
pub type Slots = [Option<ItemId>; PART_SLOTS + BOOST_SLOTS];

/// The largest share an exit of a splitter can have.
pub const MOST_SHARE: u8 = 8;

/// No junction can have more.
pub const MOST_EXITS: usize = 8;
/// No belt or no network.
pub const NONE: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Machine(MachineId),
    Junction(TransportId),
}

impl Default for Kind {
    fn default() -> Self {
        Self::Machine(MachineId(0))
    }
}

/// A shaft, as the node at one end sees it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Link {
    /// The node at the other end.
    pub to: u32,
    pub shaft: EntityId,
    /// In watts, without slipping: of the weakest of the shaft and the couplings or clutches at its ends.
    pub carries: u32,
}

/// How far a machine has been improved.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Grade {
    /// 0 for the plain machine, else a place in `Machine::tiers` plus 1.
    pub tier: u8,
    /// The key part of this tier is in. Those of the tiers before are built in for good.
    pub part: bool,
}

impl Grade {
    /// The key part that this tier asks for.
    pub fn key_part(self, m: &Machine) -> Option<ItemId> {
        m.tiers.get(usize::from(self.tier).checked_sub(1)?)?.key_part
    }
    pub fn is_missing(self, m: &Machine) -> bool {
        !self.part && self.key_part(m).is_some()
    }
    /// Speed and power in percent of the plain machine. Without its key part it is as fast as
    /// the tier before.
    pub fn percent(self, m: &Machine) -> (u32, u32) {
        let like = usize::from(self.tier) - usize::from(self.is_missing(m));
        like.checked_sub(1).and_then(|i| m.tiers.get(i)).map_or((100, 100), |t| (t.speed_pct, t.power_pct))
    }
}

/// The part, if it fits this machine at all: from which tier on.
pub fn fits(part: &SlotPart, slot: usize, machine: MachineId) -> Option<u8> {
    part.fits
        .iter()
        .find(|(m, _)| *m == machine && usize::from(part.slot) == slot.min(PART_SLOTS))
        .map(|(_, tier)| *tier)
}

/// How many speed parts are in.
pub fn boosts(parts: &Slots) -> u32 {
    parts[PART_SLOTS..].iter().flatten().count() as u32
}

/// What the grade and the parts make of a machine.
pub struct Effects {
    /// Both in percent of the plain machine.
    pub speed: u32,
    pub power: u32,
    /// Every so many runs one takes nothing. 0: never.
    pub free_every: u8,
    /// Every so many runs of a recipe with a by-product one gives its first product twice.
    /// 0: never.
    pub extra_every: u8,
    /// The speed setting can't go above this.
    pub most_setting: u8,
    /// Of what comes out besides the first product, and of the room inside, in percent.
    pub by_product: u32,
    pub buffer: u32,
    /// What its parts use up.
    pub feeds: Vec<Feeding>,
}

/// A part that uses something up while the machine works. In a run without it, it gives
/// nothing and only takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Feeding {
    pub item: ItemId,
    /// At the plain speed.
    pub per_min: u32,
    /// The speed it gives, which a run without it lacks; 100 or more.
    pub speed: u32,
    /// The free runs come from it.
    pub frees: bool,
}

/// The pond of a Mill Dam gives a wheel no more than this, in percent of its river.
pub const MOST_WATER: u8 = 200;

/// What comes from outside the factory: the guild clocks near a machine, and a raid its team went out on.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Aid {
    /// So many percent faster.
    pub speed: u8,
    /// So many percent less force.
    pub force: u8,
}

impl Aid {
    pub const MOST: u8 = 90;

    pub fn is_possible(self) -> bool {
        self.speed <= Self::MOST && self.force <= Self::MOST
    }
}

/// All that somebody can make of one machine, besides what it is told to do.
#[derive(Clone, Copy, Default)]
pub struct Make {
    pub grade: Grade,
    pub parts: Slots,
    pub craft: Option<Craft>,
    pub lines: Lines,
    pub aid: Aid,
    pub muffled: bool,
}

impl Make {
    /// The tier that works, the parts that do anything, and what craft and refining make of it.
    pub fn touch(&self, content: &Content, id: MachineId, m: &Machine) -> Touch {
        if self.craft.is_none() && self.lines.is_plain() {
            return Touch::default();
        }
        let tier = self.grade.tier - u8::from(self.grade.is_missing(m));
        let parts = awake(content, id, m, self.grade, self.parts).count() as u32;
        content.touch(id, self.craft, self.lines, tier, parts)
    }
}

/// The parts of a machine that do anything. One in a slot that its tier doesn't give yet, or whose key part is
/// missing, sleeps.
pub fn awake<'a>(
    content: &'a Content,
    id: MachineId,
    m: &Machine,
    grade: Grade,
    parts: Slots,
) -> impl Iterator<Item = &'a SlotPart> {
    let tier = usize::from(grade.tier) - usize::from(grade.is_missing(m));
    let inside = parts.into_iter().enumerate().filter_map(|(slot, item)| Some((slot, content.part(item?)?)));
    inside.filter(move |(slot, p)| fits(p, *slot, id).is_some_and(|from| usize::from(from) <= tier)).map(|(_, p)| p)
}

pub fn effects(content: &Content, id: MachineId, m: &Machine, make: &Make) -> Effects {
    let (Make { grade, parts, aid, .. }, touch) = (make, make.touch(content, id, m));
    let (speed, power) = grade.percent(m);
    let mut e = Effects {
        speed: percent(speed, touch.speed_pct),
        power: percent(power, touch.power_pct),
        free_every: touch.free_every,
        extra_every: touch.extra_every,
        most_setting: u8::MAX,
        by_product: touch.waste_pct,
        buffer: touch.room_pct,
        feeds: vec![],
    };
    e.speed = percent(e.speed, 100 + u32::from(aid.speed));
    e.power = percent(e.power, 100 - u32::from(aid.force));
    for part in awake(content, id, m, *grade, *parts) {
        e.speed = (u64::from(e.speed) * u64::from(part.speed_pct) / 100).clamp(1, 10_000) as u32;
        e.power = percent(e.power, part.power_pct);
        if part.free_run_every > 0 && (e.free_every == 0 || part.free_run_every < e.free_every) {
            e.free_every = part.free_run_every;
        }
        if part.max_setting_pct > 0 {
            e.most_setting = e.most_setting.min(u8::try_from(part.max_setting_pct).unwrap_or(u8::MAX));
        }
        (e.by_product, e.buffer) = (e.by_product * part.by_product_pct / 100, e.buffer * part.buffer_pct / 100);
        if let Some((item, per_min)) = part.supply {
            let (speed, frees) = (part.speed_pct.max(100), part.free_run_every > 0);
            e.feeds.push(Feeding { item, per_min, speed, frees });
        }
    }
    e
}

#[derive(Clone, Default)]
pub struct Node {
    pub entity: EntityId,
    pub kind: Kind,
    /// Of a machine.
    pub grade: Grade,
    pub parts: Slots,
    /// The craft it carries, with the master works of its maker: the last player of a fitting guild who built or tuned it.
    pub craft: Option<Craft>,
    /// Who that is, so that it follows when they learn more. Nobody in saves from before there were master works.
    pub maker: Option<PlayerId>,
    /// How far it is refined.
    pub lines: Lines,
    pub aid: Aid,
    /// Of a water wheel or mill pond: how much of its water the river gives it, in percent. 100 but for Mill Dams.
    pub water: u8,
    /// Wrapped in wool and greased: quieter, but slower.
    pub muffled: bool,
    /// The ground of a bed, and the beds and pens beside a bed or pen, in rising order. See `fields.rs`.
    pub bed: Option<Box<Bed>>,
    pub beside: Vec<EntityId>,
    pub team: TeamId,
    /// Index of the power network, or `NONE`.
    pub net: u32,
    /// Of the network as it was before its shafts changed in this tick; else unused and as
    /// new.
    pub pin: Pin,
    pub on: bool,
    /// The belt at each belt port, entrances and exits apart, in the order of the ports.
    pub ins: Vec<u32>,
    pub outs: Vec<u32>,
    /// Its shafts.
    pub links: Vec<Link>,
    /// Items from before the content changed that have no use here any more. They wait for
    /// a player and hinder nothing. Only machines that work and generators have them.
    pub parked: BTreeMap<ItemId, u32>,
    pub what: What,
}

#[derive(Clone, Default)]
pub enum What {
    /// Gearboxes, special machines, and free places in the list.
    #[default]
    Nothing,
    Works(Works),
    Engine(Engine),
    Store(Store),
    Tank(Tank),
    Junction(Junction),
    Tower(Tower),
    Clutch(Clutch),
    Pump(Pump),
    /// These three give signals, and `Node::on` is what they say. See `signals.rs`.
    Lever,
    Watcher(Signal),
    Gate(Signal),
}

/// One kind of item going into or out of a machine.
#[derive(Clone)]
pub struct Part {
    pub item: ItemId,
    /// Goes through pipes, not over belts.
    pub liquid: bool,
    /// Amount for one run.
    pub per: u32,
    pub have: u32,
    /// Inputs in the run being worked on. They are `per`, unless the content has changed
    /// since the run began.
    pub taken: u32,
    /// Most a player can put in, or that products pile up to, with the usual room.
    pub limit: u32,
    /// The most that any recipe of a pattern takes in one run; 0 without a pattern.
    pub most: u32,
    /// How many times the usual room, in percent.
    pub buffer: u32,
}

impl Part {
    pub fn new(content: &Content, item: ItemId, per: u32) -> Self {
        let liquid = content.item(item).is_some_and(|i| i.form == Form::Liquid);
        let limit = stack(content, item).max(per.saturating_mul(2));
        Self { item, liquid, per, have: 0, taken: 0, limit, most: 0, buffer: 100 }
    }
    /// Mains share out once a second, so a machine has room for two seconds of its work.
    /// A run takes `work`, and a tick does `pace` of it.
    pub fn lasting(mut self, work: u64, pace: u64) -> Self {
        if self.liquid {
            let runs = (2 * TICKS_PER_SECOND * pace).div_ceil(work.max(1)) + 1;
            self.limit = self.limit.max(self.per.saturating_mul(u32::try_from(runs).unwrap_or(u32::MAX)));
        }
        self
    }
    fn has_room_for(&self, amount: u32) -> bool {
        u64::from(self.have) + u64::from(amount) <= u64::from(self.holds())
    }
    /// Most that it holds.
    pub fn holds(&self) -> u32 {
        (u64::from(self.limit) * u64::from(self.buffer) / 100).min(u32::MAX.into()) as u32
    }
    /// Belts bring only enough for two runs, and more with more room.
    fn wanted(&self) -> bool {
        self.have < percent(self.per.max(self.most).saturating_mul(2), self.buffer)
    }
    /// Changes the room it has. What is over stays until it is used.
    fn widen(&mut self, buffer: u32) {
        self.buffer = buffer;
    }
}

pub fn stack(content: &Content, item: ItemId) -> u32 {
    content.item(item).map_or(1, |i| i.stack.max(1))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    Idle,
    Working,
    /// Finished, but there is no room for the products. The inputs still count as inside.
    Blocked,
}

/// Work that goes on by itself at `pace` per tick.
#[derive(Clone, Default)]
pub struct Run {
    /// Work left at tick `since`.
    left: u64,
    since: u64,
    pub pace: u64,
    pub done: u64,
}

impl Run {
    pub fn start(&mut self, now: u64, left: u64) {
        (self.left, self.since) = (left, now);
        self.done = if self.pace == 0 { NEVER } else { now + left.div_ceil(self.pace) };
    }
    /// Carries on at another pace. `running` says whether there is work at all.
    pub fn set_pace(&mut self, now: u64, pace: u64, running: bool) {
        let left = if running { self.left(now) } else { 0 };
        self.pace = pace;
        if running {
            self.start(now, left);
        }
    }
    pub fn left(&self, now: u64) -> u64 {
        self.left.saturating_sub(self.pace * (now - self.since))
    }
    fn overshoot(&self, now: u64) -> u64 {
        (self.pace * (now - self.since)).saturating_sub(self.left)
    }
}

/// One recipe of a pattern, with its amounts of every input and output of the pattern.
#[derive(Clone)]
pub struct Turn {
    pub recipe: RecipeId,
    pub takes: Vec<u32>,
    pub makes: Vec<u32>,
    pub work: u64,
}

/// A crafter with its recipe, or an extractor, which is a crafter without inputs.
#[derive(Clone)]
pub struct Works {
    pub recipe: Option<RecipeId>,
    /// The recipes a pattern works through, in their order; empty with fewer than two.
    /// `recipe`, `work` and the amounts of the parts are those of the one at `turn`.
    pub turns: Vec<Turn>,
    pub turn: usize,
    /// The machine can hold a pattern: its save says which recipes follow.
    pub pattern: bool,
    pub deposit: Option<Deposit>,
    pub inputs: Vec<Part>,
    pub outputs: Vec<Part>,
    /// Work of one run; 0 when there is nothing to do. At full power and the speed of 100%
    /// a tick of the plain machine does a million times `rate`.
    pub work: u64,
    pub rate: u64,
    /// How fast its tier is, in percent of the plain machine.
    pub gain: u32,
    /// Of its parts: every so many runs one takes nothing, and how many have begun since.
    pub free_every: u8,
    pub runs: u8,
    /// Of its craft: every so many runs with a by-product one gives more, and how many have
    /// ended since.
    pub extra_every: u8,
    pub extras: u8,
    /// Work of the run that has begun last: more than `work` in a cold oven or without what
    /// its parts use up.
    pub total: u64,
    /// Only with something in it: most machines have none.
    pub care: Option<Box<Care>>,
    /// What it draws while it works, at the speed of 100% and at the one that is set.
    pub watts: u32,
    pub draw: u32,
    /// Set by a player, in percent.
    pub speed: u8,
    pub job: Job,
    pub run: Run,
    pub share: Share,
    /// What it has made of its first product, for showing.
    pub made: Tally,
}

/// What only some machines have to look after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Care {
    pub feeds: Vec<Feed>,
    /// Of what comes out besides the first product, in percent; and the runs that have
    /// ended, of which each hundred give whole pieces.
    pub by_product: u32,
    pub trays: u8,
    pub warms: Option<Warmth>,
    /// Ticks of warmth in it at `since`.
    pub heat: u32,
    pub since: u64,
}

impl Default for Care {
    fn default() -> Self {
        Self { feeds: vec![], by_product: 100, trays: 0, warms: None, heat: 0, since: 0 }
    }
}

/// What lies ready for a part that uses something up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Feed {
    pub item: ItemId,
    pub have: u32,
    /// Most a player can put in.
    pub limit: u32,
    /// Thousandths of a piece that are taken and not yet used up.
    pub credit: u32,
    /// `None`: its part is gone, and it only waits to be taken out.
    pub to: Option<Feeding>,
}

impl Feed {
    /// Belts bring no more than this.
    const BY_BELT: u32 = 10;

    fn wanted(&self) -> bool {
        self.to.is_some() && self.have < Self::BY_BELT.min(self.limit)
    }
    pub fn room(&self) -> u32 {
        if self.to.is_some() {
            self.limit.saturating_sub(self.have)
        } else {
            0
        }
    }
    /// How many whole pieces a run of so much work takes, and the credit left after it.
    fn price(&self, work: u64, rate: u64) -> Option<(u32, u32)> {
        let per_min = u64::from(self.to?.per_min);
        // Thousandths, at least one: a tick does `rate` times a million.
        let cost = (per_min * work / (rate.max(1) * 1_200_000)).max(1);
        let pieces = cost.saturating_sub(self.credit.into()).div_ceil(1000);
        let left = u64::from(self.credit) + pieces * 1000 - cost;
        Some((u32::try_from(pieces).ok()?, u32::try_from(left).ok()?))
    }
}

impl Care {
    /// Brings its warmth to this tick; `works` is what the machine did since the last time.
    pub fn pass(&mut self, now: u64, works: bool) {
        let gone = u32::try_from(now.saturating_sub(self.since)).unwrap_or(u32::MAX);
        self.since = now;
        let Some(w) = self.warms else { return };
        self.heat = if works { self.heat.saturating_add(gone).min(w.ticks) } else { self.heat.saturating_sub(gone) };
    }
    /// Its speed in percent of the plain machine, from cold to hot.
    fn warm_pct(&self) -> u64 {
        self.warms.map_or(100, |w| {
            let (cold, hot) = (u64::from(w.cold_pct), u64::from(w.hot_pct));
            cold + (hot - cold) * u64::from(self.heat) / u64::from(w.ticks.max(1))
        })
    }
    /// Pieces of a by-product that a run gives now.
    fn left_over(&self, per: u32) -> u32 {
        let after = |runs: u64| u64::from(per) * u64::from(self.by_product) * runs / 100;
        (after(u64::from(self.trays) + 1) - after(self.trays.into())) as u32
    }
    /// The first thing a part lacks for the next run.
    pub fn hungry(&self, work: u64, rate: u64) -> Option<ItemId> {
        let lacks = |f: &&Feed| f.price(work, rate).is_some_and(|(pieces, _)| pieces > f.have);
        self.feeds.iter().find(lacks).map(|f| f.item)
    }
}

/// What a machine that draws `watts` at 100% draws at another speed, rounded up. Between
/// the points of the curve it goes in straight lines, and from nothing to the first one.
fn power_at(curve: &[(u32, u32)], watts: u32, speed: u8) -> u32 {
    let speed = u64::from(speed);
    let mut from = (0, 0);
    for (x, y) in curve.iter().map(|(x, y)| (u64::from(*x), u64::from(*y))) {
        if speed <= x {
            let (wide, high) = (x - from.0, y - from.1);
            let watts = u64::from(watts) * (from.1 * wide + high * (speed - from.0));
            return watts.div_ceil(wide * 100).min(u64::from(u32::MAX)) as u32;
        }
        from = (x, y);
    }
    watts
}

/// The highest speed that can be set, in percent. `None` when there is nothing to set.
pub fn fastest(content: &Content, kind: Kind, boosts: u32) -> Option<u8> {
    let Kind::Machine(id) = kind else { return None };
    let machine = content.machine(id)?;
    if !matches!(machine.kind, MachineKind::Crafter | MachineKind::Extractor) {
        return None;
    }
    let number = |name, without: u32| balance(content, name).unwrap_or(without);
    let most = number("speed_pct_most", 100).min(machine.speed_curve.last()?.0).min(MOST_SPEED);
    let with_parts = number("speed_pct_per_part", 0).saturating_mul(boosts);
    let speed = number("speed_pct_without_parts", 100).saturating_add(with_parts).min(most);
    Some(speed.max(1) as u8)
}

/// A number of the balance files. A rule whose number is missing doesn't exist.
pub fn balance(content: &Content, name: &str) -> Option<u32> {
    content.balance.get(name).and_then(|n| u32::try_from(*n).ok())
}

/// A generator.
#[derive(Clone)]
pub struct Engine {
    pub watts: u32,
    /// How fast its tier burns fuel, in percent of the plain machine.
    pub burns: u32,
    /// Runs on water or wind.
    pub free: bool,
    /// In rising order of items, with the ticks one of each burns.
    pub fuels: Vec<(Part, u32)>,
    /// Liquids that it uses as it burns, with the amount a minute. `per` is for the fuel
    /// that lasts longest.
    pub needs: Vec<(Part, u32)>,
    /// What is burning: place in `fuels`.
    pub burning: Option<u8>,
    pub run: Run,
    /// What is left of the fuels, each item once. Belts take it away.
    pub outputs: Vec<Part>,
    pub leaves: Vec<Leaving>,
}

/// One fuel leaves this behind.
#[derive(Clone)]
pub struct Leaving {
    /// Places in `fuels` and `outputs`.
    pub fuel: u8,
    pub output: u8,
    pub amount: u32,
    pub per_fuel: u32,
    /// Pieces of the fuel that have burnt since the last time.
    pub burnt: u32,
}

/// A chest.
#[derive(Clone, Default)]
pub struct Store {
    pub slots: u16,
    /// In rising order, no zeros.
    pub items: Vec<(ItemId, u32)>,
    /// A rail yard, river dock or animal pen. They held nothing before, so what is inside them is
    /// saved after everything else, and old saves still load.
    pub later: bool,
    /// What it draws all the time: a station that works by force. 0 for a plain store.
    pub draw: u32,
    /// For what comes and goes with wagons and barges. Without room in all others.
    pub tank: Tank,
    /// How the player has arranged the goods, only for showing: these first. `items` stays
    /// in its rising order.
    pub order: Vec<ItemId>,
    /// Set by a player: the most of a good, `None` for all goods without a number of their own.
    /// In rising order, no two of the same.
    pub limits: Vec<(Option<ItemId>, u32)>,
    /// What a player has written on it; nearly always empty.
    pub label: String,
}

/// Stores force: a weight that is wound up with what the others leave, or a mill pond that
/// its river fills. It gives that back when the generators of its network are too weak.
///
/// Its charge is in watt-ticks and follows from `flow` and the time alone, so it may be
/// weighed at any tick.
#[derive(Clone, Default)]
pub struct Tower {
    /// At the tick `since`.
    pub charge: u64,
    /// In watts since then: more than 0 while it fills.
    pub flow: i64,
    pub since: u64,
    pub most: u64,
    /// What it takes from the generators, and what it gives.
    pub max_in: u32,
    pub max_out: u32,
    /// What its river pours in, whatever the network does.
    pub inflow: u32,
}

impl Tower {
    pub fn at(&self, now: u64) -> u64 {
        let past = i64::try_from(now - self.since).unwrap_or(i64::MAX);
        self.charge.saturating_add_signed(self.flow.saturating_mul(past)).min(self.most)
    }
    /// From now on it fills with `flow`.
    pub fn set(&mut self, now: u64, flow: i64) {
        (self.charge, self.since, self.flow) = (self.at(now), now, flow);
    }
    /// What it can give at most, evenly over the next second.
    pub fn can_give(&self, now: u64) -> u64 {
        u64::from(self.max_out).min(u64::from(self.inflow) + self.at(now) / TICKS_PER_SECOND)
    }
    pub fn gives(&self) -> u64 {
        (i64::from(self.inflow) - self.flow).max(0) as u64
    }
}

/// A clutch in a shaft line. Switched off it cuts the line. With a rank it opens by itself
/// before a pin would break, the lowest rank first, and only a player closes it again.
/// One that a player or a signal opened may be closed by a signal.
#[derive(Clone, Copy, Default)]
pub struct Clutch {
    pub rank: u8,
    /// Opened by itself for want of power, and not closed since.
    pub tripped: bool,
}

/// No clutch has a higher rank.
pub const MOST_RANK: u8 = 3;

/// A tank for one liquid at a time.
#[derive(Clone, Default)]
pub struct Tank {
    pub litres: u32,
    /// Says nothing while it is empty.
    pub item: ItemId,
    pub have: u32,
}

impl What {
    /// Machines that work, and wheels and sails: they turn by themselves, better in one place than in another.
    pub fn takes_aid(&self) -> bool {
        matches!(self, What::Works(_)) || matches!(self, What::Engine(e) if e.free)
    }

    /// The tank of a cistern, a cross, or a yard for wagons and barges.
    pub fn tank(&self) -> Option<&Tank> {
        match self {
            What::Tank(t) => Some(t),
            What::Store(s) if s.tank.litres > 0 => Some(&s.tank),
            _ => None,
        }
    }
    pub fn tank_mut(&mut self) -> Option<&mut Tank> {
        match self {
            What::Tank(t) => Some(t),
            What::Store(s) if s.tank.litres > 0 => Some(&mut s.tank),
            _ => None,
        }
    }
}

/// Lifts liquid from the main at its entrance into the one at its exit. It holds nothing, and
/// draws its force as long as it is switched on, like a bellows that goes up and down.
#[derive(Clone, Default)]
pub struct Pump {
    /// The numbers of its openings.
    pub inlet: u8,
    pub outlet: u8,
    /// Litres a second.
    pub most: u32,
    pub watts: u32,
    pub lift_mm: u32,
    /// What went through in the last second, whether something waits before it, and what it
    /// is. For the eye only.
    pub moved: u32,
    pub waits: bool,
    pub item: Option<ItemId>,
}

/// Splitter, merger or sorter. Takes in one item per tick, from the entrances in turn or the
/// first that has one, for the exit that has waited longest.
#[derive(Clone, Default)]
pub struct Junction {
    pub turn_in: u8,
    /// The entrances don't take turns: the first in the order of the ports goes first.
    pub first: bool,
    pub exits: u8,
    /// See `order()`. In here and not in a list of its own, which would lie elsewhere in memory.
    pub order: [u8; MOST_EXITS],
    /// An item for each exit that waits for room on its belt. So a slow belt always finds
    /// its next item, also when goods come in seldom.
    pub held: [Option<ItemId>; MOST_EXITS],
    /// Of each exit of a sorter, and of a splitter with shares; others have none.
    pub filters: Vec<Filter>,
    /// With shares: what each exit has got in this round.
    pub given: [u8; MOST_EXITS],
    /// A post holds no item of its own.
    pub post: bool,
}

/// Everything of a site that nodes touch besides themselves.
#[derive(Clone, Default)]
pub struct Floor {
    pub belts: Slab<Belt>,
    pub clock: Clock,
    pub flows: Vec<Flows>,
    /// The recipe of a run that the node acting now has finished.
    pub finished: Option<RecipeId>,
}

impl Floor {
    pub fn flow(&mut self, item: ItemId) -> &mut Flows {
        let i = usize::from(item.0);
        if i >= self.flows.len() {
            self.flows.resize(i + 1, Flows::default());
        }
        &mut self.flows[i]
    }

    fn is_ready(&self, belt: u32) -> bool {
        belt != NONE && self.belts[belt].ready() <= self.clock.now
    }
    fn is_free(&self, belt: u32) -> bool {
        belt != NONE && self.belts[belt].free() <= self.clock.now
    }
    fn take(&mut self, belt: u32) -> Option<ItemId> {
        let b = &mut self.belts[belt];
        let item = b.pop(self.clock.now);
        b.got.add(self.clock.now, 1);
        if std::mem::take(&mut b.waiting) {
            self.clock.call(b.from, b.free());
        }
        item
    }
    fn put(&mut self, belt: u32, item: ItemId) {
        let b = &mut self.belts[belt];
        let was_empty = b.first().is_none();
        b.push(item, self.clock.now);
        b.sent.add(self.clock.now, 1);
        if was_empty {
            self.clock.call(b.to, b.ready());
        }
    }
    /// When there will be room on this belt. If only its other end can tell, that end
    /// wakes us.
    fn when_free(&mut self, belt: u32) -> u64 {
        if belt == NONE {
            return NEVER;
        }
        let b = &mut self.belts[belt];
        let at = b.free();
        b.waiting |= at == NEVER;
        at
    }

    /// Takes one item from every entrance whose first item `accept` stows away.
    fn collect(&mut self, ins: &[u32], mut accept: impl FnMut(ItemId) -> bool) {
        for &b in ins {
            if self.is_ready(b) {
                if let Some(item) = self.belts[b].first() {
                    if accept(item) {
                        self.take(b);
                    }
                }
            }
        }
    }
    fn next_arrival(&self, ins: &[u32], wants: impl Fn(ItemId) -> bool) -> u64 {
        let wanted = ins.iter().filter(|b| **b != NONE && self.belts[**b].first().is_some_and(&wants));
        wanted.map(|b| self.belts[*b].ready()).min().unwrap_or(NEVER)
    }
}

impl Node {
    pub fn make(&self) -> Make {
        let Self { grade, parts, craft, lines, aid, muffled, .. } = *self;
        Make { grade, parts, craft, lines, aid, muffled }
    }

    /// Makes speed and power fit to the grade. `repace` has to follow.
    /// `now` is the factory tick: what grows and what turns in water or wind follows the season.
    pub fn fit(&mut self, content: &Content, now: u64) {
        let season = content.season(now);
        let Kind::Machine(id) = self.kind else { return };
        let Some(m) = content.machine(id) else { return };
        let make = self.make();
        match &mut self.what {
            What::Works(w) => {
                w.fit(content, id, m, &make, self.bed.as_deref(), now);
                if w.deposit.is_some_and(|d| content.grows(d.item)) {
                    w.gain = percent(w.gain, content.season_pct(season, Yield::Field));
                }
            }
            // One that can't do its work any more has nothing to burn.
            What::Engine(e) if e.free || !e.fuels.is_empty() => {
                let (speed, power) = self.grade.percent(m);
                let touch = make.touch(content, id, m);
                (e.watts, e.burns) = (percent(percent(m.generates_w, speed), touch.force_pct), power);
                // Fuel that lasts longer is burnt more slowly.
                e.burns = (e.burns * 100).div_ceil(touch.fuel_pct);
                e.watts = percent(e.watts, 100 + u32::from(self.aid.speed));
                let inside = self.parts.iter().enumerate();
                let inside = inside.filter_map(|(slot, i)| content.part((*i)?).filter(|p| fits(p, slot, id).is_some()));
                for part in inside {
                    e.watts = percent(e.watts, part.output_pct);
                    e.burns = (e.burns * 100).div_ceil(part.fuel_time_pct);
                }
                let driven = match m.source {
                    Some(Source::Water) => Some(Yield::Water),
                    Some(Source::Wind) => Some(Yield::Wind),
                    _ => None,
                };
                if let Some(driven) = driven {
                    e.watts = percent(e.watts, content.season_pct(season, driven));
                }
                if m.source == Some(Source::Water) {
                    e.watts = percent(e.watts, self.water.into());
                }
                // Of a hand crank `water` above 100 says that somebody holds it.
                if m.source == Some(Source::Hand) && self.water <= 100 {
                    e.watts = 0;
                }
                if self.muffled {
                    e.watts = percent(e.watts, content.muffled_speed_pct());
                }
            }
            // A mill pond fills from its river as a wheel turns in it.
            What::Tower(t) if m.source == Some(Source::Water) => {
                t.inflow = percent(percent(m.generates_w, content.season_pct(season, Yield::Water)), self.water.into());
            }
            _ => {}
        }
    }

    /// A setting above what its speed parts allow comes down to that.
    pub fn slow_down(&mut self, content: &Content) {
        let Kind::Machine(id) = self.kind else { return };
        let most = fastest(content, self.kind, boosts(&self.parts));
        if let (What::Works(w), Some(most), Some(m)) = (&mut self.what, most, content.machine(id)) {
            w.set_speed(&m.speed_curve, w.speed.min(most));
        }
    }

    /// Does everything it can at this tick and gives back when it could do more. Two nodes
    /// that act at the same tick can't notice each other: an item put on a belt can be
    /// taken a tick later at the earliest, and an item taken off makes room at the other
    /// end only after the others moved up. So the order of nodes doesn't matter.
    pub fn act(&mut self, content: &Content, floor: &mut Floor) -> u64 {
        match &mut self.what {
            // Pipes fill and empty tanks: see `pipes.rs`.
            What::Nothing | What::Tank(_) | What::Tower(_) | What::Clutch(_) | What::Pump(_) => NEVER,
            What::Lever | What::Watcher(_) | What::Gate(_) => NEVER,
            What::Works(w) => w.act(self.on && (w.watts == 0 || self.net != NONE), &self.ins, &self.outs, floor),
            What::Engine(e) => e.act(&self.ins, &self.outs, floor),
            What::Store(s) => s.act(content, &self.ins, &self.outs, floor),
            What::Junction(j) => j.act(&self.ins, &self.outs, floor),
        }
    }
}

/// Rounded up.
fn percent(of: u32, pct: u32) -> u32 {
    (u64::from(of) * u64::from(pct)).div_ceil(100).min(u64::from(u32::MAX)) as u32
}

impl Works {
    /// See `Node::fit`.
    pub fn fit(&mut self, content: &Content, id: MachineId, m: &Machine, make: &Make, bed: Option<&Bed>, now: u64) {
        let Effects { speed, power, free_every, extra_every, most_setting, by_product, buffer, feeds } =
            effects(content, id, m, make);
        self.inputs.iter_mut().chain(&mut self.outputs).for_each(|p| p.widen(buffer));
        self.look_after(content, m, by_product, feeds);
        self.extra_every = extra_every;
        self.extras = if extra_every == 0 { 0 } else { self.extras.min(extra_every - 1) };
        self.free_every = free_every;
        self.runs = if free_every == 0 { 0 } else { self.runs.min(free_every - 1) };
        // A pattern draws what the machine draws, whichever recipe is on.
        let id = self.recipe.filter(|_| self.turns.is_empty());
        let recipe = id.and_then(|r| content.recipe(r));
        self.gain = speed;
        // A bed keeps its work across a change of season or of its ground.
        if let (Some(bed), Some(recipe)) = (bed, id) {
            self.gain = percent(speed, fields::pace(content, recipe, bed, now));
        }
        if make.muffled {
            self.gain = percent(self.gain, content.muffled_speed_pct());
        }
        self.watts = percent(recipe.and_then(|r| r.power_w).unwrap_or(m.power_w), power);
        self.set_speed(&m.speed_curve, self.speed.min(most_setting));
    }
    /// What stood ready for a part that is gone waits to be taken out.
    fn look_after(&mut self, content: &Content, m: &Machine, by_product: u32, feeds: Vec<Feeding>) {
        if feeds.is_empty() && by_product == 100 && m.warms.is_none() && self.care.is_none() {
            return;
        }
        let mut care = self.care.take().map_or_else(Care::default, |c| *c);
        let mut old = std::mem::take(&mut care.feeds);
        for to in feeds {
            // Two parts may use up the same: the first one gets what is there.
            let was = old.iter().position(|f| f.item == to.item).map(|i| old.remove(i));
            let (have, credit) = was.map_or((0, 0), |f| (f.have, f.credit));
            care.feeds.push(Feed { item: to.item, have, credit, limit: stack(content, to.item), to: Some(to) });
        }
        old.retain(|f| f.have > 0);
        care.feeds.extend(old.into_iter().map(|f| Feed { to: None, credit: 0, ..f }));
        care.trays = if by_product == 100 { 0 } else { care.trays };
        (care.by_product, care.warms) = (by_product, m.warms);
        care.heat = care.heat.min(m.warms.map_or(0, |w| w.ticks));
        let any = !care.feeds.is_empty() || by_product != 100 || m.warms.is_some();
        self.care = any.then(|| Box::new(care));
    }
    /// The longest a run can be: cold, and with nothing for its parts.
    pub fn longest(&self) -> u64 {
        let Some(care) = &self.care else { return self.work };
        let fed = care.feeds.iter().filter_map(|f| f.to).fold(self.work, |w, to| w * u64::from(to.speed) / 100);
        care.warms.map_or(fed, |w| fed * 100 / u64::from(w.cold_pct.min(100)))
    }
    pub fn feeds(&self) -> impl Iterator<Item = &Feed> {
        self.care.iter().flat_map(|c| &c.feeds)
    }
    pub fn feeds_mut(&mut self) -> impl Iterator<Item = &mut Feed> {
        self.care.iter_mut().flat_map(|c| &mut c.feeds)
    }
    pub fn is_working(&self) -> bool {
        self.job == Job::Working && self.run.pace > 0
    }
    /// Before anything changes whether it works.
    pub fn pass(&mut self, now: u64) {
        let works = self.is_working();
        if let Some(care) = &mut self.care {
            care.pass(now, works);
        }
    }
    /// What the run at work gives of the output at this place.
    fn makes(&self, i: usize, per: u32) -> u32 {
        match &self.care {
            _ if i == 0 => per.saturating_mul(if self.gives_more() { 2 } else { 1 }),
            Some(care) => care.left_over(per),
            None => per,
        }
    }
    /// Moves on to the recipe at `turn`.
    pub fn take_turn(&mut self, turn: usize) {
        let Some(next) = self.turns.get(turn) else { return };
        (self.turn, self.recipe, self.work) = (turn, Some(next.recipe), next.work);
        self.inputs.iter_mut().zip(&next.takes).for_each(|(p, per)| p.per = *per);
        self.outputs.iter_mut().zip(&next.makes).for_each(|(p, per)| p.per = *per);
    }
    /// The recipes chosen, the one being worked on first.
    pub fn chosen(&self) -> Vec<RecipeId> {
        if self.turns.is_empty() {
            return self.recipe.into_iter().collect();
        }
        self.turns.iter().cycle().skip(self.turn).take(self.turns.len()).map(|t| t.recipe).collect()
    }
    /// `curve` is that of the machine. Work that is done stays done, but `repace` has to
    /// follow.
    pub fn set_speed(&mut self, curve: &[(u32, u32)], speed: u8) {
        (self.speed, self.draw) = (speed, power_at(curve, self.watts, speed));
    }
    /// A crafter's run for which nothing left its inputs: only a part gives such a run.
    pub fn runs_for_free(&self) -> bool {
        let nothing = !self.inputs.is_empty() && self.inputs.iter().all(|p| p.taken == 0);
        self.deposit.is_none() && self.job != Job::Idle && nothing
    }
    /// After every change of the parts: without the part that gave a free run, that run ends. Nothing goes with it, since nothing was taken.
    pub fn drop_free_run(&mut self, now: u64) {
        self.pass(now);
        if self.free_every == 0 && self.runs_for_free() {
            self.job = Job::Idle;
        }
        // A part that was hungry when the run began no longer holds it up when it is gone.
        self.total = self.total.min(self.longest());
        if self.job == Job::Working && self.run.left(now) > self.total {
            self.run.start(now, self.total);
        }
    }
    pub fn supplied(&self) -> bool {
        self.work > 0 && self.missing().is_none()
    }
    pub fn has_room(&self) -> bool {
        self.too_much().is_none()
    }

    /// The first thing that is missing for the next run.
    pub fn missing(&self) -> Option<ItemId> {
        self.inputs.iter().find(|p| p.have < p.per).map(|p| p.item)
    }
    /// The first product that has no room.
    pub fn too_much(&self) -> Option<ItemId> {
        let full = |(i, p): &(usize, &Part)| !p.has_room_for(self.makes(*i, p.per));
        self.outputs.iter().enumerate().find(full).map(|(_, p)| p.item)
    }
    /// The run at work is one that gives its first product twice.
    pub fn gives_more(&self) -> bool {
        self.extra_every > 0 && self.outputs.len() > 1 && self.extras + 1 >= self.extra_every
    }
    /// After every change of `job` or of the pace.
    pub fn note(&mut self, now: u64) {
        self.share.set(now, self.job == Job::Working && self.run.pace > 0);
    }

    fn act(&mut self, may_start: bool, ins: &[u32], outs: &[u32], floor: &mut Floor) -> u64 {
        let now = floor.clock.now;
        self.pass(now);
        // Work done beyond the end of a run counts for the next one if that starts now.
        let mut extra = 0;
        if self.job == Job::Working && self.run.done <= now {
            extra = self.run.overshoot(now);
            self.job = Job::Blocked;
        }
        if self.job == Job::Blocked && self.has_room() {
            for p in &mut self.inputs {
                let f = floor.flow(p.item);
                f.used = f.used.saturating_add(u64::from(std::mem::take(&mut p.taken)));
            }
            let made: Vec<u32> = self.outputs.iter().enumerate().map(|(i, p)| self.makes(i, p.per)).collect();
            let more = self.gives_more();
            self.made.add(now, made.first().copied().unwrap_or(0));
            if self.extra_every > 0 && self.outputs.len() > 1 {
                self.extras = if more { 0 } else { self.extras + 1 };
            }
            if let Some(care) = self.care.as_mut().filter(|c| c.by_product != 100) {
                care.trays = (care.trays + 1) % 100;
            }
            for (p, made) in self.outputs.iter_mut().zip(made) {
                p.have += made;
                let f = floor.flow(p.item);
                let count = if self.recipe.is_some() { &mut f.made } else { &mut f.extracted };
                *count = count.saturating_add(u64::from(made));
            }
            self.job = Job::Idle;
            floor.finished = self.recipe;
            if !self.turns.is_empty() {
                self.take_turn((self.turn + 1) % self.turns.len());
            }
        }
        if self.job == Job::Idle && may_start && self.supplied() {
            let (mut work, mut frees) = (self.work, true);
            if let Some(care) = &mut self.care {
                for f in &mut care.feeds {
                    let (Some(to), Some((pieces, left))) = (f.to, f.price(self.work, self.rate)) else { continue };
                    if f.have >= pieces {
                        (f.have, f.credit) = (f.have - pieces, left);
                        let flow = floor.flow(f.item);
                        flow.used = flow.used.saturating_add(pieces.into());
                    } else {
                        work = work * u64::from(to.speed) / 100;
                        frees &= !to.frees;
                    }
                }
                work = work * 100 / care.warm_pct().max(1);
            }
            self.total = work.max(1);
            // The run that a part gives for free needs its inputs there, but leaves them.
            let free = self.free_every > 0 && self.runs + 1 >= self.free_every && frees;
            self.runs = if free || self.free_every == 0 { 0 } else { (self.runs + 1).min(self.free_every - 1) };
            for p in &mut self.inputs {
                p.taken = if free { 0 } else { p.per };
                p.have -= p.taken;
            }
            self.run.start(now, self.total.saturating_sub(extra).max(1));
            self.job = Job::Working;
        }
        self.note(now);

        let (inputs, care) = (&mut self.inputs, &mut self.care);
        floor.collect(ins, |item| {
            let have = match inputs.iter_mut().find(|p| p.item == item && p.wanted()) {
                Some(p) => Some(&mut p.have),
                None => {
                    let mut feeds = care.iter_mut().flat_map(|c| &mut c.feeds);
                    feeds.find(|f| f.item == item && f.wanted()).map(|f| &mut f.have)
                }
            };
            have.map(|n| *n += 1).is_some()
        });
        let mut next = NEVER;
        for (port, &belt) in outs.iter().enumerate() {
            let mut waiting = self.outputs.iter_mut().filter(|p| !p.liquid).skip(port).step_by(outs.len());
            let mut waiting = waiting.by_ref().filter(|p| p.have > 0);
            if let Some(p) = waiting.next() {
                if floor.is_free(belt) {
                    floor.put(belt, p.item);
                    p.have -= 1;
                    if p.have == 0 && waiting.next().is_none() {
                        continue;
                    }
                }
                next = next.min(floor.when_free(belt));
            }
        }

        let wants = |i| {
            self.inputs.iter().any(|p| p.item == i && p.wanted()) || self.feeds().any(|f| f.item == i && f.wanted())
        };
        next = next.min(floor.next_arrival(ins, wants));
        next.min(match self.job {
            Job::Working => self.run.done,
            Job::Blocked if self.has_room() => now + 1,
            Job::Idle if may_start && self.supplied() => now + 1,
            _ => NEVER,
        })
    }
}

/// How much burning for so long takes, in whole litres.
pub fn needed(per_min: u32, ticks: u32) -> u32 {
    let all = u64::from(per_min) * u64::from(ticks);
    u32::try_from(all.div_ceil(60 * TICKS_PER_SECOND)).unwrap_or(u32::MAX)
}

impl Engine {
    /// Can it give power right now?
    pub fn fuelled(&self) -> bool {
        self.free || self.burning.is_some() || self.ready().is_some()
    }
    /// The first fuel that is there, with enough of everything else to burn all of it.
    fn ready(&self) -> Option<usize> {
        let enough = |ticks| self.needs.iter().all(|(p, per_min)| p.have >= needed(*per_min, ticks));
        let fuels = self.fuels.iter().enumerate();
        fuels.into_iter().position(|(i, (p, ticks))| p.have > 0 && enough(*ticks) && self.has_room(i))
    }
    /// Is there room for all that the next piece of this fuel would leave?
    fn has_room(&self, fuel: usize) -> bool {
        self.leaves.iter().filter(|l| usize::from(l.fuel) == fuel && l.burnt + 1 >= l.per_fuel).all(|l| {
            let p = &self.outputs[usize::from(l.output)];
            p.have.saturating_add(l.amount) <= p.holds()
        })
    }
    pub fn parts(&self) -> impl Iterator<Item = &Part> {
        self.fuels.iter().chain(&self.needs).map(|(p, _)| p)
    }
    pub fn parts_mut(&mut self) -> impl Iterator<Item = &mut Part> {
        self.fuels.iter_mut().chain(&mut self.needs).map(|(p, _)| p)
    }

    fn act(&mut self, ins: &[u32], outs: &[u32], floor: &mut Floor) -> u64 {
        let now = floor.clock.now;
        // What the last piece lacked to the end of its last tick comes from the next ones.
        let mut lacked = 0;
        if self.burning.is_some() && self.run.done <= now {
            lacked = self.run.overshoot(now);
            self.burning = None;
        }
        while self.burning.is_none() && self.run.pace > 0 {
            let Some(i) = self.ready() else { break };
            let (p, ticks) = &mut self.fuels[i];
            for (need, per_min) in &mut self.needs {
                let n = needed(*per_min, *ticks);
                need.have -= n;
                let f = floor.flow(need.item);
                f.used = f.used.saturating_add(n.into());
            }
            p.have -= 1;
            let f = floor.flow(p.item);
            f.burnt = f.burnt.saturating_add(1);
            for l in self.leaves.iter_mut().filter(|l| usize::from(l.fuel) == i) {
                l.burnt += 1;
                if l.burnt >= l.per_fuel {
                    l.burnt = 0;
                    let out = &mut self.outputs[usize::from(l.output)];
                    out.have += l.amount;
                    let f = floor.flow(out.item);
                    f.made = f.made.saturating_add(l.amount.into());
                }
            }
            let heat = u64::from(*ticks) * 100;
            if heat > lacked {
                self.run.start(now, heat - lacked);
                self.burning = Some(i as u8);
            }
            lacked = lacked.saturating_sub(heat);
        }
        let fuels = &mut self.fuels;
        floor.collect(ins, |item| match fuels.iter_mut().find(|(p, _)| p.item == item) {
            Some((p, _)) if p.wanted() => {
                p.have += 1;
                true
            }
            _ => false,
        });
        let mut next = NEVER;
        for (port, &belt) in outs.iter().enumerate() {
            let waiting = self.outputs.iter_mut().skip(port).step_by(outs.len()).find(|p| p.have > 0);
            if let Some(p) = waiting {
                if floor.is_free(belt) {
                    floor.put(belt, p.item);
                    p.have -= 1;
                }
                next = next.min(floor.when_free(belt));
            }
        }
        let arrival = floor.next_arrival(ins, |i| self.fuels.iter().any(|(p, _)| p.item == i && p.wanted()));
        next.min(arrival).min(match self.burning {
            Some(_) => self.run.done,
            None if self.run.pace > 0 && self.fuelled() && !self.free => now + 1,
            None => NEVER,
        })
    }
}

impl Store {
    /// How many more of this item fit.
    pub fn room(&self, content: &Content, item: ItemId) -> u32 {
        let slots = |i: ItemId, n: u32| u64::from(n.div_ceil(stack(content, i)));
        let used: u64 = self.items.iter().filter(|(i, _)| *i != item).map(|(i, n)| slots(*i, *n)).sum();
        let most = u64::from(self.slots).saturating_sub(used) * u64::from(stack(content, item));
        let most = self.limit(item).map_or(most, |l| most.min(l.into()));
        most.min(u64::from(u32::MAX)).saturating_sub(u64::from(self.count(item))) as u32
    }
    /// The limit that holds for this good.
    fn limit(&self, item: ItemId) -> Option<u32> {
        let of = |item| self.limits.binary_search_by_key(&item, |e| e.0).ok().map(|i| self.limits[i].1);
        of(Some(item)).or_else(|| of(None))
    }
    fn count(&self, item: ItemId) -> u32 {
        self.items.binary_search_by_key(&item, |e| e.0).map_or(0, |i| self.items[i].1)
    }
    /// The caller has made sure that they fit.
    pub fn add(&mut self, item: ItemId, amount: u32) {
        match self.items.binary_search_by_key(&item, |e| e.0) {
            Ok(i) => self.items[i].1 = self.items[i].1.saturating_add(amount),
            Err(i) => self.items.insert(i, (item, amount)),
        }
    }

    fn act(&mut self, content: &Content, ins: &[u32], outs: &[u32], floor: &mut Floor) -> u64 {
        floor.collect(ins, |item| {
            let fits = self.room(content, item) > 0;
            if fits {
                self.add(item, 1);
            }
            fits
        });
        let mut next = NEVER;
        for &belt in outs {
            let Some((item, n)) = self.items.first_mut() else { break };
            if floor.is_free(belt) {
                floor.put(belt, *item);
                *n -= 1;
                if *n == 0 {
                    self.items.remove(0);
                }
            }
        }
        if !self.items.is_empty() {
            next = outs.iter().map(|b| floor.when_free(*b)).min().unwrap_or(NEVER);
        }
        next.min(floor.next_arrival(ins, |i| self.room(content, i) > 0))
    }
}

impl Junction {
    /// With at most `MOST_EXITS`.
    pub fn new(exits: usize, sorts: bool, first: bool) -> Self {
        Self {
            first,
            exits: exits as u8,
            turn_in: 0,
            order: std::array::from_fn(|i| i as u8),
            held: [None; MOST_EXITS],
            filters: vec![Filter::Anything {}; if sorts { exits } else { 0 }],
            given: [0; MOST_EXITS],
            post: false,
        }
    }

    /// All exits, first the one that has got nothing for the longest time.
    pub fn order(&self) -> &[u8] {
        &self.order[..usize::from(self.exits)]
    }

    pub fn has_shares(&self) -> bool {
        self.filters.iter().any(|f| matches!(f, Filter::Share { .. }))
    }

    /// How many items this exit gets in each round.
    pub fn share(&self, exit: usize) -> u8 {
        match self.filters.get(exit) {
            Some(Filter::Share { parts }) => *parts,
            _ => 1,
        }
    }

    /// The first exit in `order` that is `open` and lets this item through. Those that are
    /// `soon` out of goods come before the others, and those for overflow after all.
    fn exit_for(&self, item: ItemId, open: impl Fn(usize) -> bool, soon: impl Fn(usize) -> bool) -> Option<usize> {
        if self.filters.is_empty() {
            let mut all = self.order().iter().map(|o| usize::from(*o)).filter(|o| open(*o));
            let first = all.next()?;
            // Mostly there is nothing to choose.
            let good = self.exits == 1 || soon(first);
            return if good { Some(first) } else { all.find(|o| soon(*o)).or(Some(first)) };
        }
        if self.has_shares() {
            // One that still has something to get in this round; if none that is open has,
            // the next round begins.
            let rank = |o: &usize| (self.given[*o] >= self.share(*o), !soon(*o));
            return self.order().iter().map(|o| usize::from(*o)).filter(|o| open(*o)).min_by_key(rank);
        }
        let names = |f: &Filter| matches!(f, Filter::Items { items } if items.contains(&item));
        let named = self.filters.iter().any(names);
        let mut best = None;
        for o in self.order().iter().map(|o| usize::from(*o)).filter(|o| open(*o)) {
            let fits = match self.filters.get(o) {
                None | Some(Filter::Anything {} | Filter::Overflow {} | Filter::Share { .. }) => true,
                Some(Filter::Nothing {}) => false,
                Some(f @ Filter::Items { .. }) => names(f),
                Some(Filter::Unnamed {}) => !named,
            };
            if !fits {
                continue;
            }
            let rank = (self.filters.get(o) == Some(&Filter::Overflow {}), !soon(o));
            if rank == (false, false) {
                return Some(o);
            }
            if best.is_none_or(|(r, _)| rank < r) {
                best = Some((rank, o));
            }
        }
        best.map(|(_, o)| o)
    }

    /// Would no exit with a belt ever take this item?
    pub fn is_lost(&self, item: ItemId, outs: &[u32]) -> bool {
        self.exit_for(item, |o| outs[o] != NONE, |_| true).is_none()
    }

    fn act(&mut self, ins: &[u32], outs: &[u32], floor: &mut Floor) -> u64 {
        for (held, &belt) in self.held.iter_mut().zip(outs) {
            if held.is_some() && floor.is_free(belt) {
                held.take().into_iter().for_each(|item| floor.put(belt, item));
            }
        }
        let mut turn = if self.first { 0 } else { usize::from(self.turn_in) };
        for _ in ins {
            let entrance = ins[turn];
            turn = if turn + 1 == ins.len() { 0 } else { turn + 1 };
            if !floor.is_ready(entrance) {
                continue;
            }
            let from = &floor.belts[entrance];
            // The next item comes a gap later at the earliest: too late for some exits.
            let soon = |o: usize| floor.belts[outs[o]].free_within(from.gap, floor.clock.now);
            let Some(item) = from.first() else { continue };
            let open = |o| self.is_open(o, outs) && (!self.post || floor.is_free(outs[o]));
            let Some(o) = self.exit_for(item, open, soon) else { continue };
            floor.take(entrance);
            if self.has_shares() {
                if self.given[o] >= self.share(o) {
                    self.given = [0; MOST_EXITS];
                }
                self.given[o] += 1;
            }
            if floor.is_free(outs[o]) {
                floor.put(outs[o], item);
            } else {
                self.held[o] = Some(item);
            }
            if !self.first {
                self.turn_in = turn as u8;
            }
            let mut served = self.order().iter().position(|x| usize::from(*x) == o).unwrap_or(0) + 1;
            while served < usize::from(self.exits) {
                self.order.swap(served - 1, served);
                served += 1;
            }
            break;
        }
        let (mut next, mut open) = (NEVER, false);
        for (held, &belt) in self.held.iter().zip(outs) {
            if held.is_some() {
                next = next.min(floor.when_free(belt));
            } else {
                open |= belt != NONE;
            }
        }
        // A post waits for the belt behind it.
        if self.post && open && !floor.is_free(outs[0]) {
            next = next.min(floor.when_free(outs[0]));
            open = false;
        }
        // What comes next can only go on if there is a place for it.
        if open {
            let goes =
                |item| self.filters.is_empty() || self.exit_for(item, |o| self.is_open(o, outs), |_| true).is_some();
            next = next.min(floor.next_arrival(ins, goes).max(floor.clock.now + 1));
        }
        next
    }

    fn is_open(&self, exit: usize, outs: &[u32]) -> bool {
        outs[exit] != NONE && self.held[exit].is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// So that parts only need to be counted later.
    #[test]
    fn parts_allow_more_speed() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
        let c = Content::load(&folder).unwrap();
        let kind = |name| Kind::Machine(c.find_machine(name).unwrap());
        assert_eq!(
            [0, 1, 2, 3, 9].map(|parts| fastest(&c, kind("hearth"), parts)),
            [100, 150, 200, 250, 250].map(Some)
        );
        assert_eq!([kind("water_wheel"), kind("chest")].map(|k| fastest(&c, k, 0)), [None, None]);
    }

    #[test]
    fn power_is_rounded_up() {
        let curve = [(25, 20), (100, 100)];
        let at = |speed| power_at(&curve, 1000, speed);
        // From nothing to the first point: 8 W for each percent. Then 10.67 W.
        assert_eq!([1, 25, 26, 99, 100].map(at), [8, 200, 211, 990, 1000]);
        assert_eq!((power_at(&curve, 1, 1), power_at(&curve, 0, 1), power_at(&[], 7, 100)), (1, 0, 7));
    }
}
