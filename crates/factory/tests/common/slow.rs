//! The rules of a factory once more, written as plainly as possible: every tick moves
//! every item, lets every machine work and asks everybody. It also decides by itself which
//! changes are allowed.

use ff_api::*;
use ff_content::*;
use ff_factory::{Aid, BedView, Flows, Line, Power, State, View};
use std::collections::{BTreeMap, BTreeSet};

type Bag = BTreeMap<ItemId, u32>;

#[derive(Clone)]
struct Belt {
    kind: TransportId,
    from: PortRef,
    to: PortRef,
    travel: u32,
    gap: u32,
    /// First the one nearest to the end.
    items: Vec<(ItemId, u32)>,
}

/// Goods for a part that uses them up; one without its part only lies there.
#[derive(Clone)]
struct Feed {
    item: ItemId,
    have: u32,
    /// Thousandths of a piece already taken.
    credit: i64,
    part: Option<ItemId>,
}

#[derive(Clone, Default)]
struct Node {
    machine: Option<MachineId>,
    transport: Option<TransportId>,
    deposit: Option<Deposit>,
    recipe: Option<RecipeId>,
    on: bool,
    /// In percent.
    speed: u8,
    /// How many tiers have been bought, and whether the key part of the last one is in.
    tier: usize,
    part: bool,
    /// In the slots, and the runs since the last free one.
    parts: [Option<ItemId>; 6],
    runs: u32,
    /// Whose craft it carries, and the runs with a by-product since the last gift.
    craft: Option<Craft>,
    maker: Option<PlayerId>,
    lines: Lines,
    extras: u32,
    aid: Aid,
    /// What a Mill Dam leaves a water wheel of its river, in percent.
    water: u8,
    muffled: bool,
    bed: Bed,
    beside: BTreeSet<EntityId>,
    feeds: Vec<Feed>,
    /// Runs since the by-products last came out even, ticks of warmth, and the work of this run.
    trays: u32,
    heat: u32,
    total: i64,
    /// Pieces of a fuel that have burnt since it last left this.
    burnt_since: BTreeMap<(ItemId, ItemId), u32>,
    input: Bag,
    output: Bag,
    /// Inputs in the run being worked on.
    taken: Bag,
    /// What a change of the content left without a use.
    parked: Bag,
    /// Work still to do on the run or the burning fuel.
    left: Option<i64>,
    burning: Option<ItemId>,
    blocked: bool,
    turn_in: usize,
    /// For each exit: when it got its last item, what waits there, and what it lets through.
    served: Vec<i64>,
    held: Vec<Option<ItemId>>,
    post: bool,
    filters: Vec<Filter>,
    given: Vec<u8>,
    /// Percent of power, and whether anybody draws power; without a network `None`.
    net: Option<(u8, bool)>,
    /// Of its full fire, in percent, if it burns something.
    fire: i64,
    team: TeamId,
    /// Seconds with too little power, and whether the pin is broken; the same in all of a
    /// network.
    strain: u32,
    broken: bool,
    /// Of a clutch.
    rank: u8,
    /// Of a weight tower or mill pond: what it holds, and what goes in a tick.
    charge: i64,
    flow: i64,
    /// Of a pump: litres in the last second, whether something waits before it, and what.
    pumped: (u32, bool, Option<ItemId>),
}

type Bags = BTreeMap<PortRef, u32>;

/// The ground of a bed counted from 500, what is still to be added, and of each crop how much it bears and endures.
#[derive(Clone, Default)]
struct Bed {
    soil: [i32; 3],
    owed: [i32; 3],
    bees: bool,
    grown: BTreeSet<ItemId>,
    lines: BTreeMap<ItemId, (i32, i32)>,
}

struct Tree {
    main: Vec<PortRef>,
    /// From the roots outwards.
    order: Vec<PortRef>,
    behind: BTreeMap<PortRef, Vec<(PortRef, u32)>>,
}

impl Tree {
    fn holds(&self, moving: &BTreeMap<PortRef, (u32, u32)>) -> bool {
        let mut over: BTreeMap<PortRef, i64> = BTreeMap::new();
        for p in self.order.iter().rev() {
            let (out, into) = moving.get(p).copied().unwrap_or_default();
            let mut sum = i64::from(out) - i64::from(into);
            for (b, rate) in self.behind.get(p).into_iter().flatten() {
                if over[b].unsigned_abs() > u64::from(*rate) {
                    return false;
                }
                sum += over[b];
            }
            over.insert(*p, sum);
        }
        true
    }

    /// From those who give to those who take through what is still free; takes away what
    /// went. `net` is what has gone towards the root from each spot.
    fn pass(&self, give: &mut Bags, take: &mut Bags, net: &mut BTreeMap<PortRef, i64>) {
        let of = |bags: &Bags, p: &PortRef| bags.get(p).copied().unwrap_or(0);
        let passes = |can: (u32, u32), rate: u32, used: i64| {
            let met = can.0.min(can.1);
            let free = |used: i64| (i64::from(rate) - used).max(0) as u32;
            ((can.0 - met).min(free(used)), (can.1 - met).min(free(-used)))
        };
        let used = |net: &BTreeMap<PortRef, i64>, p: &PortRef| net.get(p).copied().unwrap_or(0);
        let mut can: BTreeMap<PortRef, (u32, u32)> = BTreeMap::new();
        for p in self.order.iter().rev() {
            let mut sum = (of(give, p), of(take, p));
            for (b, rate) in self.behind.get(p).into_iter().flatten() {
                let up = passes(can[b], *rate, used(net, b));
                sum = (sum.0 + up.0, sum.1 + up.1);
            }
            can.insert(*p, sum);
        }
        let mut asked: BTreeMap<PortRef, (u32, u32)> = BTreeMap::new();
        let mut done: BTreeMap<PortRef, (u32, u32)> = BTreeMap::new();
        for p in &self.order {
            let from_root = asked.get(p).copied().unwrap_or_default();
            let met = can[p].0.min(can[p].1);
            let kids: Vec<_> = self
                .behind
                .get(p)
                .into_iter()
                .flatten()
                .map(|(b, rate)| (*b, passes(can[b], *rate, used(net, b))))
                .collect();
            *net.entry(*p).or_default() += i64::from(from_root.0) - i64::from(from_root.1);
            let shared = |total: u32, mine: u32, theirs: Vec<u32>| -> Vec<u32> {
                let list: Vec<_> = std::iter::once(mine).chain(theirs).map(|w| (EntityId(0), w)).collect();
                by_weight(total, &list).map(|s| s.1).collect()
            };
            let gives = shared(met + from_root.0, of(give, p), kids.iter().map(|k| k.1 .0).collect());
            let takes = shared(met + from_root.1, of(take, p), kids.iter().map(|k| k.1 .1).collect());
            done.insert(*p, (gives[0], takes[0]));
            for (i, kid) in kids.iter().enumerate() {
                asked.insert(kid.0, (gives[i + 1], takes[i + 1]));
            }
        }
        // A second entrance of a machine brings nothing of its own.
        for p in &self.main {
            let went = done.get(p).copied().unwrap_or_default();
            if let Some(n) = give.get_mut(p) {
                *n -= went.0;
            }
            if let Some(n) = take.get_mut(p) {
                *n -= went.1;
            }
        }
    }
}

/// What moves in one second, by spot; and what each pump lifts.
#[derive(Default)]
struct Moves {
    out: Bags,
    into: Bags,
    level: Bags,
    lifted: Vec<u32>,
}

#[derive(Clone)]
pub struct Slow {
    content: Content,
    now: u64,
    nodes: BTreeMap<EntityId, Node>,
    belts: BTreeMap<EntityId, Belt>,
    /// With what each carries: the least of it and the couplings at its ends.
    shafts: BTreeMap<EntityId, (PortRef, PortRef, u64)>,
    /// What each pipe carries in a second.
    rates: BTreeMap<EntityId, u32>,
    /// With the heights of both ends.
    pipes: BTreeMap<EntityId, (PortRef, PortRef, (i32, i32))>,
    /// Ends of shafts that came or went since the last tick.
    touched: BTreeSet<EntityId>,
    online: BTreeSet<TeamId>,
    /// Of each crafter and extractor, for every tick since it has its recipe: did it work?
    worked: BTreeMap<EntityId, Vec<bool>>,
    pub flows: BTreeMap<ItemId, Flows>,
}

fn count(bag: &Bag, item: ItemId) -> u32 {
    bag.get(&item).copied().unwrap_or(0)
}

fn less(bag: &mut Bag, item: ItemId, n: u32) {
    let left = count(bag, item).checked_sub(n).expect("took too much");
    bag.insert(item, left);
    bag.retain(|_, n| *n > 0);
}

fn more(bag: &mut Bag, item: ItemId, n: u32) {
    if n > 0 {
        *bag.entry(item).or_default() += n;
    }
}

/// What hangs together, by pairs that do.
const SOURCE: u64 = u64::MAX;
const SINK: u64 = u64::MAX - 1;
type Rooms = BTreeMap<(u64, u64), u64>;

/// Sends up to `most` from the source to `sink`, one way at a time, whichever is found first.
fn flow(rooms: &mut Rooms, sink: u64, most: u64) -> u64 {
    let mut sent = 0;
    while sent < most {
        let mut from = BTreeMap::new();
        let mut next = vec![SOURCE];
        while let Some(at) = next.pop() {
            for (&(_, to), &room) in rooms.range((at, 0)..=(at, u64::MAX)) {
                if room > 0 && to != SOURCE && !from.contains_key(&to) {
                    from.insert(to, at);
                    next.push(to);
                }
            }
        }
        if !from.contains_key(&sink) {
            break;
        }
        let mut way = vec![sink];
        while *way.last().unwrap() != SOURCE {
            way.push(from[way.last().unwrap()]);
        }
        let room = way.windows(2).map(|w| rooms[&(w[1], w[0])]).min().unwrap().min(most - sent);
        for w in way.windows(2) {
            *rooms.get_mut(&(w[1], w[0])).unwrap() -= room;
            *rooms.entry((w[0], w[1])).or_insert(0) += room;
        }
        sent += room;
    }
    sent
}

fn joined<T: Ord + Copy>(pairs: impl Iterator<Item = [T; 2]>) -> Vec<BTreeSet<T>> {
    let mut groups: Vec<BTreeSet<T>> = vec![];
    for pair in pairs {
        let mut joined = BTreeSet::from(pair);
        groups.retain(|n| {
            let apart = n.is_disjoint(&joined);
            if !apart {
                joined.extend(n);
            }
            apart
        });
        groups.push(joined);
    }
    groups
}

/// Everybody's share by weight, rounded down; then one more for the first ones who have any
/// weight, until nothing is left.
fn by_weight(total: u32, list: &[(EntityId, u32)]) -> impl Iterator<Item = (EntityId, u32)> {
    let all: u64 = list.iter().map(|l| u64::from(l.1)).sum();
    let share = |w: u32| (u64::from(total) * u64::from(w)).checked_div(all).unwrap_or(0) as u32;
    let mut left = total - list.iter().map(|l| share(l.1)).sum::<u32>();
    let mut shares = vec![];
    for (e, w) in list {
        let extra = left.min(1).min(*w);
        left -= extra;
        shares.push((*e, share(*w) + extra));
    }
    shares.into_iter()
}

#[derive(Clone)]
struct Pump {
    entity: EntityId,
    /// Places of its mains.
    from: usize,
    to: usize,
    at: i64,
    force: i64,
    suck: i64,
    lift: i64,
    left: u32,
    passed: u32,
}

struct Taker {
    who: EntityId,
    zone: usize,
    up: i64,
    room: u32,
    got: u32,
}

struct Giver {
    who: EntityId,
    at: PortRef,
    zone: usize,
    reach: i64,
    well: bool,
    there: u32,
}

struct Basin {
    zone: usize,
    low: i64,
    reach: i64,
    level: u32,
    size: u32,
    most: u32,
    tanks: Vec<(EntityId, u32)>,
}

impl Basin {
    fn taker(&self, up_to: u32) -> Taker {
        Taker { who: self.tanks[0].0, zone: self.zone, up: self.low, room: up_to.saturating_sub(self.level), got: 0 }
    }
}

/// A main that a liquid gets to, how high it gets there, and the pumps that it goes through.
struct Reached {
    zone: usize,
    reach: i64,
    through: Vec<usize>,
}

/// Everywhere that a liquid gets, through as few pumps as possible. A longer way counts when
/// it gets higher.
fn ways(pumps: &[Pump], zone: usize, reach: i64) -> Vec<Reached> {
    let mut found = vec![Reached { zone, reach, through: vec![] }];
    let mut at = 0;
    while at < found.len() {
        for (i, p) in pumps.iter().enumerate() {
            let here = &found[at];
            if p.from != here.zone || p.left == 0 || here.reach < p.at - p.suck * p.force / 100 {
                continue;
            }
            let reach = if p.force > 0 { here.reach.max(p.at + p.lift * p.force / 100) } else { here.reach };
            if found.iter().all(|f| f.zone != p.to || f.reach < reach) {
                let through = here.through.iter().copied().chain([i]).collect();
                found.push(Reached { zone: p.to, reach, through });
            }
        }
        at += 1;
    }
    found
}

/// Gives litres from a main to those who can be reached, the nearest main and there the
/// lowest first; those at the same height share by need. Gives back how much went.
fn pour(pumps: &mut [Pump], zone: usize, reach: i64, amount: u32, takers: &mut [Taker]) -> u32 {
    let mut left = amount;
    while left > 0 {
        let mut next = None;
        for way in ways(pumps, zone, reach) {
            let open = takers.iter().filter(|t| t.zone == way.zone && t.up <= way.reach && t.room > 0);
            if let Some(up) = open.map(|t| t.up).min() {
                next = Some((way, up));
                break;
            }
        }
        let Some((way, up)) = next else { break };
        let equal = |t: &&mut Taker| t.zone == way.zone && t.up == up;
        let room = takers.iter_mut().filter(equal).map(|t| t.room).sum::<u32>();
        // A pump that is on the way twice carries it twice.
        let twice = |p: &usize| way.through.iter().filter(|q| *q == p).count() as u32;
        let most = way.through.iter().map(|p| pumps[*p].left / twice(p)).min().unwrap_or(left);
        let mut n = left.min(room).min(most);
        left -= n;
        way.through
            .iter()
            .for_each(|p| (pumps[*p].left, pumps[*p].passed) = (pumps[*p].left - n, pumps[*p].passed + n));
        // Who gets what is only settled at the end: see `settle`.
        for t in takers.iter_mut().filter(equal) {
            let some = n.min(t.room);
            (t.room, t.got) = (t.room - some, t.got + some);
            n -= some;
        }
    }
    amount - left
}

/// Shares out by need what those at the same height have got together.
fn settle(takers: &mut [Taker]) {
    let heights: BTreeSet<(usize, i64)> = takers.iter().map(|t| (t.zone, t.up)).collect();
    for key in heights {
        let mine: Vec<(EntityId, u32)> =
            takers.iter().filter(|t| (t.zone, t.up) == key).map(|t| (t.who, t.room + t.got)).collect();
        let all = takers.iter().filter(|t| (t.zone, t.up) == key).map(|t| t.got).sum();
        for ((who, n), (_, need)) in by_weight(all, &mine).zip(&mine) {
            // Each still lacks as much as before: the pipes are asked for that.
            takers.iter_mut().filter(|t| t.who == who).for_each(|t| (t.got, t.room) = (n, need - n));
        }
    }
}

/// Ticks of a run at 250% in the best tier.
fn quickest(m: &Machine, ticks: i64, rate: i64) -> i64 {
    let best = m.tiers.iter().map(|t| i64::from(t.speed_pct)).max().unwrap_or(100).max(100);
    ticks * 10_000 / (rate * 250 * best)
}

/// The ports of a junction at which goods leave.
fn outs(t: &Transport) -> impl Iterator<Item = u8> + '_ {
    let ports = (0u8..).zip(&t.ports);
    ports.filter(|(_, p)| p.kind == PortKind::Belt && p.flow == Flow::Out).map(|(i, _)| i)
}

impl Slow {
    pub fn new(content: &Content) -> Self {
        Self {
            content: content.clone(),
            now: 0,
            nodes: BTreeMap::new(),
            belts: BTreeMap::new(),
            shafts: BTreeMap::new(),
            pipes: BTreeMap::new(),
            rates: BTreeMap::new(),
            touched: BTreeSet::new(),
            online: BTreeSet::new(),
            worked: BTreeMap::new(),
            flows: BTreeMap::new(),
        }
    }

    fn machine(&self, n: &Node) -> Option<&Machine> {
        n.machine.and_then(|m| self.content.machine(m))
    }
    fn stack(&self, item: ItemId) -> u32 {
        self.content.items[usize::from(item.0)].stack
    }
    /// So much of an item fits; `ticks` for a run that needs or makes `per`.
    fn limit(&self, n: &Node, (item, per): (ItemId, u32), ticks: i64) -> u32 {
        let runs = if self.solid(item) { 2 } else { 2.max(1 + 40u32.div_ceil(ticks.max(1) as u32)) };
        self.stack(item).max(runs * per) * self.buffer(n) / 100
    }
    fn buffer(&self, n: &Node) -> u32 {
        self.working_parts(n).iter().fold(self.touch(n).room_pct, |b, p| b * p.buffer_pct / 100)
    }
    fn by_product(&self, n: &Node) -> u32 {
        self.working_parts(n).iter().fold(self.touch(n).waste_pct, |b, p| b * p.by_product_pct / 100)
    }
    /// So many pieces of the product at this place come out of the run at work.
    fn makes(&self, n: &Node, outputs: &Amounts, at: usize) -> u32 {
        let per = outputs[at].1;
        match at {
            0 if self.gives_more(n, outputs) => per * 2,
            0 => per,
            _ => {
                (0..=n.trays)
                    .map(|_| per * self.by_product(n))
                    .fold((0, 0), |(rest, _), p| ((rest + p) % 100, (rest + p) / 100))
                    .1
            }
        }
    }
    /// The parts that use something up and don't sleep.
    fn fed(&self, n: &Node, part: Option<ItemId>) -> Option<&SlotPart> {
        self.working_parts(n).into_iter().find(|p| Some(p.item) == part && p.supply.is_some())
    }
    /// Thousandths of a piece for a run of so much work.
    fn cost(&self, p: &SlotPart, ticks: i64, rate: i64) -> i64 {
        (i64::from(p.supply.unwrap().1) * ticks * 1_000_000 / (rate * 1_200_000)).max(1)
    }
    fn hungry(&self, n: &Node) -> Option<ItemId> {
        let (_, _, ticks, rate, _) = self.job(n)?;
        let lacks = |f: &&Feed| {
            let part = self.fed(n, f.part);
            part.is_some_and(|p| f.credit + i64::from(f.have) * 1000 < self.cost(p, ticks, rate))
        };
        n.feeds.iter().find(lacks).map(|f| f.item)
    }
    fn wants_feed(n: &Node, item: ItemId, most: impl Fn(ItemId) -> u32) -> Option<usize> {
        n.feeds.iter().position(|f| f.item == item && f.part.is_some() && f.have < most(item))
    }
    /// Work of a run in the coldest oven and with nothing for its parts.
    fn longest(&self, n: &Node, work: i64) -> i64 {
        let fed = self.working_parts(n).into_iter().filter(|p| p.supply.is_some());
        let work = fed.fold(work, |w, p| w * i64::from(p.speed_pct.max(100)) / 100);
        let warms = self.machine(n).and_then(|m| m.warms);
        warms.map_or(work, |w| work * 100 / i64::from(w.cold_pct.min(100)))
    }
    /// After every change of parts: each part has its goods, and the rest lies there.
    fn sort_feeds(&self, n: &mut Node) {
        let mut old = std::mem::take(&mut n.feeds);
        let parts: Vec<(ItemId, ItemId)> =
            self.working_parts(n).into_iter().filter_map(|p| Some((p.item, p.supply?.0))).collect();
        for (part, item) in parts {
            let was = old.iter().position(|f| f.item == item).map(|i| old.remove(i));
            let (have, credit) = was.map_or((0, 0), |f| (f.have, f.credit));
            n.feeds.push(Feed { item, have, credit, part: Some(part) });
        }
        n.feeds.extend(old.into_iter().filter(|f| f.have > 0).map(|f| Feed { credit: 0, part: None, ..f }));
        if self.by_product(n) == 100 {
            n.trays = 0;
        }
    }
    fn flow(&mut self, item: ItemId) -> &mut Flows {
        self.flows.entry(item).or_default()
    }

    /// Inputs, outputs, ticks of a run, what a tick counts for at 100%, watts at this speed.
    fn job(&self, n: &Node) -> Option<(Amounts, Amounts, i64, i64, u32)> {
        let m = self.machine(n)?;
        if let Some(d) = n.deposit {
            // Whole pieces of one tick at 250% and of the best tier, rounded up.
            let rate = i64::from(m.extract_per_min) * i64::from(d.purity_pct);
            let best = m.tiers.iter().map(|t| i64::from(t.speed_pct)).max().unwrap_or(100).max(100);
            let pieces = ((rate * 250 * best + 1_199_999_999) / 1_200_000_000).max(1);
            let flood = m.floods.map(|f| (f.item, pieces as u32 * f.litres_per_item));
            return Some((
                vec![],
                [(d.item, pieces as u32)].into_iter().chain(flood).collect(),
                pieces * 1200 * 100,
                rate,
                self.watts(n, m, m.power_w),
            ));
        }
        let r = self.content.recipe(n.recipe?)?;
        let watts = self.watts(n, m, r.power_w.unwrap_or(m.power_w));
        Some((r.inputs.clone(), r.outputs.clone(), i64::from(r.ticks), 1, watts))
    }

    /// Speed and power of its tier. The key part of the last tier may be missing.
    fn percent(&self, n: &Node) -> (u32, u32) {
        let Some(m) = self.machine(n) else { return (100, 100) };
        let mut counts =
            m.tiers[..n.tier].iter().enumerate().filter(|(i, t)| i + 1 < n.tier || n.part || t.key_part.is_none());
        let (mut speed, mut power) = counts.next_back().map_or((100, 100), |(_, t)| (t.speed_pct, t.power_pct));
        if m.kind != MachineKind::Generator {
            let touch = self.touch(n);
            speed = (speed * touch.speed_pct).div_ceil(100);
            power = (power * touch.power_pct).div_ceil(100);
            speed = (speed * (100 + u32::from(n.aid.speed))).div_ceil(100);
            power = (power * (100 - u32::from(n.aid.force))).div_ceil(100);
        }
        for part in self.working_parts(n) {
            speed = (speed * part.speed_pct / 100).max(1);
            power = (power * part.power_pct).div_ceil(100);
        }
        // A muffled engine gives less force at the same fuel: see where its force is summed.
        if n.muffled && m.kind != MachineKind::Generator {
            speed = (speed * self.number("muffle_speed_pct") as u32).div_ceil(100);
        }
        if m.id == "seed_field" {
            speed = (speed * self.grows(n)).div_ceil(100);
        }
        (speed, power)
    }

    fn number(&self, name: &str) -> i32 {
        self.content.balance.get(name).copied().unwrap_or(0) as i32
    }
    fn is_bed(&self, n: &Node) -> bool {
        self.machine(n).is_some_and(|m| m.id == "seed_field")
    }
    /// The crop of a recipe, what it does to the three strengths, and how it likes the season.
    fn crop(&self, recipe: Option<RecipeId>, now: u64) -> Option<(ItemId, [i32; 3], i32)> {
        let item = self.content.recipe(recipe?)?.outputs[0].0;
        let id = &self.content.item(item)?.id;
        let likes = self.number(&format!("grow_{id}_{}_pct", self.content.season(now).id()));
        let does = ["leaf", "root", "bloom"].map(|s| self.number(&format!("soil_{id}_{s}")));
        (likes > 0).then_some((item, does, likes))
    }
    fn grows(&self, n: &Node) -> u32 {
        let up = |a: i32, b: i32| (a * b + 99) / 100;
        let Some((crop, does, mut likes)) = self.crop(n.recipe, self.now) else { return 100 };
        let (bears, endures) = n.bed.lines.get(&crop).copied().unwrap_or_default();
        if likes < 100 {
            likes += (100 - likes) * endures * 2 / 100;
        }
        let (poor, rich) = (self.number("field_poor_pct"), self.number("field_rich_pct"));
        let drawn = does.iter().position(|d| *d < 0).unwrap();
        likes = up(likes, poor + (rich - poor) * (500 + n.bed.soil[drawn]) / 1000);
        up(likes, 100 + bears) as u32
    }
    fn harvested(&mut self, n: &mut Node) {
        let r = self.content.recipe(n.recipe.unwrap()).unwrap().clone();
        let mut add = [0; 3];
        if self.is_bed(n) {
            let Some((crop, does, _)) = self.crop(n.recipe, self.now) else { return };
            let compost = self.content.find_item("compost");
            let compost: u32 = r.inputs.iter().filter(|a| Some(a.0) == compost).map(|a| a.1).sum();
            for (i, d) in does.iter().enumerate() {
                add[i] = d + compost as i32 * self.number("field_compost");
            }
            n.bed.grown.insert(crop);
            (0..3).for_each(|i| n.bed.owed[i] += add[i]);
        } else if self.machine(n).is_some_and(|m| m.id == "stock_pen") {
            let id = self.content.item(r.outputs[0].0).unwrap().id.clone();
            let (dung, bees) = (self.number(&format!("dung_{id}")), self.number(&format!("bees_{id}")) > 0);
            for other in &n.beside {
                let bed = &mut self.nodes.get_mut(other).unwrap().bed;
                bed.owed.iter_mut().for_each(|o| *o += dung);
                bed.bees |= bees;
            }
        }
    }
    /// All beds at once, each from what it and those beside it were.
    fn field_day(&mut self) {
        let old = self.nodes.clone();
        let is = |bed: &Bed, i: usize| (bed.soil[i] + bed.owed[i]).clamp(-500, 500);
        for (e, n) in &old {
            if !self.is_bed(n) {
                continue;
            }
            let beds: Vec<&Bed> = n.beside.iter().map(|b| &old[b]).filter(|b| self.is_bed(b)).map(|b| &b.bed).collect();
            let mut new = Bed { lines: n.bed.lines.clone(), ..Bed::default() };
            for i in 0..3 {
                let was = is(&n.bed, i);
                let mixed: i32 = beds.iter().map(|b| (is(b, i) - was) / 10).sum();
                new.soil[i] = (was + mixed - was / if n.bed.grown.is_empty() { 10 } else { 20 }).clamp(-500, 500);
            }
            for crop in &n.bed.grown {
                let recipe = (0..self.content.recipes.len() as u16).map(RecipeId);
                let does = recipe.filter_map(|r| self.crop(Some(r), self.now - 1)).find(|c| c.0 == *crop);
                let (_, does, likes) = does.unwrap();
                let soil = n.bed.soil[does.iter().position(|d| *d < 0).unwrap()];
                let had = n.bed.lines.get(crop).copied().unwrap_or_default();
                let step = if n.bed.bees { 2 } else { 1 };
                let mut line = had;
                let learn = |(a, b): (i32, i32)| {
                    let a = (a + step).min(30);
                    (a, b.min(30 - a))
                };
                let turned = |(a, b): (i32, i32)| (b, a);
                if soil <= -150 || likes < 70 {
                    line = turned(learn(turned(line)));
                } else if soil >= 150 {
                    line = learn(line);
                }
                let best = beds.iter().filter_map(|b| b.lines.get(crop)).max_by_key(|l| (l.0 + l.1, l.0));
                if let Some(best) = best.filter(|b| b.0 + b.1 > had.0 + had.1) {
                    line = if best.0 >= best.1 { learn(line) } else { turned(learn(turned(line))) };
                }
                if line != (0, 0) {
                    new.lines.insert(*crop, line);
                }
            }
            self.nodes.get_mut(e).unwrap().bed = new;
        }
    }

    /// The parts that don't sleep.
    fn working_parts(&self, n: &Node) -> Vec<&SlotPart> {
        let Some(m) = self.machine(n) else { return vec![] };
        let missing = n.tier > 0 && !n.part && m.tiers.get(n.tier - 1).is_some_and(|t| t.key_part.is_some());
        let tier = n.tier.min(m.tiers.len()) - usize::from(missing);
        let inside = n.parts.iter().flatten().filter_map(|i| self.content.part(*i));
        let awake = |p: &&SlotPart| p.fits.iter().any(|f| Some(f.0) == n.machine && usize::from(f.1) <= tier);
        inside.filter(awake).collect()
    }

    /// What its craft and its refining make of this machine.
    fn touch(&self, n: &Node) -> Touch {
        let (Some(id), Some(m)) = (n.machine, self.machine(n)) else { return Touch::default() };
        let missing = n.tier > 0 && !n.part && m.tiers.get(n.tier - 1).is_some_and(|t| t.key_part.is_some());
        let tier = n.tier.min(m.tiers.len()) - usize::from(missing);
        self.content.touch(id, n.craft, n.lines, tier as u8, self.working_parts(n).len() as u32)
    }

    /// The machines of this player's craft that carry other master works than these, and what they carry then.
    fn follow(&self, maker: PlayerId, craft: Craft) -> impl Iterator<Item = (EntityId, Craft)> + '_ {
        self.nodes.iter().filter_map(move |(e, n)| {
            let had = n.craft.filter(|c| n.maker == Some(maker) && c.guild == craft.guild)?;
            let picks = (1..=GUILD_RANKS).map(|rank| (rank, craft.marks.pick(rank)));
            let marks = picks.fold(had.marks, |m, (rank, pick)| pick.map_or(m, |p| m.with(rank, p).unwrap()));
            (marks != had.marks).then_some((*e, Craft { marks, ..had }))
        })
    }

    fn free_every(&self, n: &Node) -> u32 {
        let each = self.working_parts(n).into_iter().map(|p| u32::from(p.free_run_every));
        each.chain([u32::from(self.touch(n).free_every)]).filter(|e| *e > 0).min().unwrap_or(0)
    }

    fn extra_every(&self, n: &Node) -> u32 {
        self.touch(n).extra_every.into()
    }

    /// The run at work is one that gives its first product twice.
    fn gives_more(&self, n: &Node, outputs: &Amounts) -> bool {
        let every = self.extra_every(n);
        every > 0 && outputs.len() > 1 && n.extras + 1 >= every
    }

    /// Is there room for all that the run at work gives?
    fn room_for(&self, n: &Node, outputs: &Amounts, quickest: i64, at: usize) -> bool {
        let o = outputs[at];
        count(&n.output, o.0) + self.makes(n, outputs, at) <= self.limit(n, o, quickest)
    }

    /// What a generator gives in watts.
    fn gives(&self, n: &Node, m: &Machine) -> u64 {
        let force = self.touch(n).force_pct;
        let plain = u64::from((m.generates_w * self.percent(n).0).div_ceil(100) * force).div_ceil(100);
        let plain = (plain * (100 + u64::from(n.aid.speed))).div_ceil(100);
        let force = self.working_parts(n).into_iter().fold(plain, |w, p| (w * u64::from(p.output_pct)).div_ceil(100));
        let force = if m.source == Some(Source::Water) { (force * u64::from(n.water)).div_ceil(100) } else { force };
        // A hand crank that nobody holds gives nothing.
        let force = if m.source == Some(Source::Hand) && n.water <= 100 { 0 } else { force };
        let quiet = if n.muffled { self.number("muffle_speed_pct") as u64 } else { 100 };
        (force * quiet).div_ceil(100)
    }

    /// What a new grade or new parts make of the setting and of the count of runs.
    fn refit(&mut self, entity: EntityId) {
        let mut n = self.nodes[&entity].clone();
        if let Some(most) = self.fastest(&n) {
            n.speed = n.speed.min(most);
        }
        let every = self.free_every(&n);
        n.runs = if every == 0 { 0 } else { n.runs.min(every - 1) };
        let extra = self.extra_every(&n);
        n.extras = if extra == 0 { 0 } else { n.extras.min(extra - 1) };
        let has_inputs = n.recipe.and_then(|r| self.content.recipe(r)).is_some_and(|r| !r.inputs.is_empty());
        if every == 0 && n.deposit.is_none() && has_inputs && n.taken.is_empty() {
            (n.left, n.blocked) = (None, false);
        }
        self.sort_feeds(&mut n);
        if let Some(job) = self.job(&n) {
            n.total = n.total.min(self.longest(&n, job.2 * 1_000_000));
            n.left = n.left.map(|l| l.min(n.total));
        }
        self.nodes.insert(entity, n);
    }

    /// The line through the two points of the curve around this speed.
    fn watts(&self, n: &Node, m: &Machine, plain: u32) -> u32 {
        let speed = n.speed;
        let watts = (plain * self.percent(n).1).div_ceil(100);
        let points: Vec<(i64, i64)> = m.speed_curve.iter().map(|(x, y)| (i64::from(*x), i64::from(*y))).collect();
        let x = i64::from(speed);
        let Some(&(x1, y1)) = points.iter().find(|p| p.0 >= x) else { return watts };
        let (x0, y0) = points.iter().copied().rfind(|p| p.0 < x).unwrap_or((0, 0));
        let top = i64::from(watts) * (y0 * (x1 - x) + y1 * (x - x0));
        let bottom = 100 * (x1 - x0);
        ((top + bottom - 1) / bottom) as u32
    }

    /// The highest speed of a machine that has a speed at all.
    fn fastest(&self, n: &Node) -> Option<u8> {
        let m = self.machine(n)?;
        let works = matches!(m.kind, MachineKind::Crafter | MachineKind::Extractor) && !m.speed_curve.is_empty();
        let parts = self.working_parts(n).into_iter().map(|p| p.max_setting_pct).filter(|p| *p > 0).min();
        // The last three slots hold speed parts.
        let number = |name: &str| self.content.balance[name] as u32;
        let springs = n.parts[3..].iter().flatten().count() as u32;
        let top = m.speed_curve.last().map_or(0, |p| p.0).min(number("speed_pct_most")).min(250);
        let without = (number("speed_pct_without_parts") + number("speed_pct_per_part") * springs).min(top).max(1);
        works.then(|| parts.map_or(without, |p| without.min(p)) as u8)
    }

    fn belt_at(&self, port: PortRef) -> Option<EntityId> {
        self.belts.iter().find(|(_, b)| b.from == port || b.to == port).map(|(e, _)| *e)
    }
    /// The belt at every belt port of one direction.
    fn sides(&self, entity: EntityId, flow: Flow) -> Vec<Option<EntityId>> {
        let n = &self.nodes[&entity];
        let ports = match n.transport {
            Some(t) => &self.content.transport(t).unwrap().ports,
            None => &self.machine(n).unwrap().ports,
        };
        let belts = ports.iter().enumerate().filter(|(_, p)| p.kind == PortKind::Belt && p.flow == flow);
        belts.map(|(i, _)| self.belt_at(PortRef { entity, port: i as u8 })).collect()
    }
    fn arrived(&self, belt: Option<EntityId>) -> Option<ItemId> {
        let b = &self.belts[&belt?];
        b.items.first().filter(|(_, at)| *at == b.travel).map(|(i, _)| *i)
    }
    fn free(&self, belt: Option<EntityId>) -> bool {
        belt.is_some_and(|b| self.belts[&b].items.last().is_none_or(|(_, at)| *at >= self.belts[&b].gap))
    }
    fn pop(&mut self, belt: Option<EntityId>) {
        self.belts.get_mut(&belt.unwrap()).unwrap().items.remove(0);
    }
    fn push(&mut self, belt: Option<EntityId>, item: ItemId) {
        self.belts.get_mut(&belt.unwrap()).unwrap().items.push((item, 0));
    }

    pub fn tick(&mut self) {
        self.reweigh_touched();
        self.now += 1;
        let day = self.number("field_day_seconds") as u64 * 20;
        if day > 0 && self.now.is_multiple_of(day) {
            self.field_day();
        }
        for e in self.nodes.keys().copied().collect::<Vec<_>>() {
            if let Some((.., most)) = self.store(&self.nodes[&e]) {
                let n = self.nodes.get_mut(&e).unwrap();
                n.charge = (n.charge + n.flow).clamp(0, most);
            }
        }
        for b in self.belts.values_mut() {
            let mut before: Option<u32> = None;
            for (_, at) in &mut b.items {
                let limit = before.map_or(b.travel, |p| p - b.gap);
                *at = (*at + 1).min(limit);
                before = Some(*at);
            }
        }
        let all: Vec<EntityId> = self.nodes.keys().copied().collect();
        for e in &all {
            let n = &self.nodes[e];
            let job = self.job(n);
            let pace = match &job {
                _ if !n.on => 0,
                Some((.., rate, watts)) => {
                    let gain = i64::from(self.percent(n).0);
                    rate * gain
                        * i64::from(n.speed)
                        * if *watts == 0 { 100 } else { i64::from(n.net.map_or(0, |x| x.0)) }
                }
                None if n.burning.is_some() && n.net.is_some_and(|x| x.1) && n.fire > 0 => {
                    let slower = |b: i64, p: &SlotPart| {
                        let t = i64::from(p.fuel_time_pct);
                        (b * 100 + t - 1) / t
                    };
                    let t = i64::from(self.touch(n).fuel_pct);
                    let burns = (i64::from(self.percent(n).1) * 100 + t - 1) / t;
                    (self.working_parts(n).into_iter().fold(burns, slower) * n.fire + 99) / 100
                }
                None => 0,
            };
            if job.is_some() {
                self.worked.entry(*e).or_default().push(n.left.is_some() && pace > 0);
            }
            let hottest = self.machine(n).and_then(|m| m.warms).map_or(0, |w| w.ticks);
            let n = self.nodes.get_mut(e).unwrap();
            n.heat = if n.left.is_some() && pace > 0 { hottest.min(n.heat + 1) } else { n.heat.saturating_sub(1) };
            if let Some(left) = &mut n.left {
                *left -= pace;
            }
        }
        for e in &all {
            let mut n = self.nodes.remove(e).unwrap();
            self.nodes.insert(*e, n.clone());
            self.act(*e, &mut n);
            self.nodes.insert(*e, n);
        }
        for net in self.nets() {
            // One that lost a clutch in this tick is weighed in the next.
            if u64::from(net.first().unwrap().0) % 20 == self.now % 20 && net.is_disjoint(&self.touched) {
                self.weigh(&net, 1);
            }
        }
        let mut bodies = self.bodies();
        bodies.sort();
        for body in bodies {
            if u64::from(body[0].first().unwrap().entity.0) % 20 == self.now % 20 {
                self.share_out(&body);
            }
        }
    }

    /// What pipes join, and of that what pumps join.
    fn bodies(&self) -> Vec<Vec<BTreeSet<PortRef>>> {
        let ends = || self.pipes.values().map(|(a, b, _)| [self.spot(*a), self.spot(*b)]);
        let used: BTreeSet<PortRef> = ends().flatten().collect();
        let mut mains = joined(ends());
        mains.sort();
        let pumps = self
            .nodes
            .iter()
            .filter(|(_, n)| self.is_pump(n))
            .map(|(e, _)| [0, 1].map(|port| PortRef { entity: *e, port }));
        let through = joined(ends().chain(pumps.filter(|p| p.iter().all(|p| used.contains(p)))));
        let of = |body: &BTreeSet<PortRef>| mains.iter().filter(|m| m.is_subset(body)).cloned().collect();
        through.iter().map(of).collect()
    }

    fn is_pump(&self, n: &Node) -> bool {
        n.transport.is_some_and(|t| self.content.transport(t).unwrap().kind == TransportKind::Pump)
    }

    fn is_tank(&self, n: &Node) -> bool {
        self.machine(n).is_some_and(|m| m.kind == MachineKind::Storage && m.tank_l > 0)
    }

    fn is_cross(&self, n: &Node) -> bool {
        n.transport.is_some_and(|t| self.content.transport(t).unwrap().kind == TransportKind::PipeCross)
    }

    /// All openings of a tank are one, and those of a cross.
    fn spot(&self, p: PortRef) -> PortRef {
        let n = &self.nodes[&p.entity];
        PortRef { port: if self.is_tank(n) || self.is_cross(n) { 0 } else { p.port }, ..p }
    }

    /// The liquid that comes out of this opening.
    fn comes_out(&self, p: PortRef) -> Option<ItemId> {
        let n = &self.nodes[&p.entity];
        let ports = &self.machine(n)?.ports;
        let outs = (0..ports.len()).filter(|i| ports[*i].kind == PortKind::Pipe && ports[*i].flow == Flow::Out);
        let mine = outs.clone().position(|i| i == usize::from(p.port))?;
        let mut liquids = self.job(n)?.1.into_iter().filter(|(i, _)| !self.solid(*i));
        assert!(liquids.clone().count() <= outs.count(), "this test knows one liquid per opening");
        liquids.nth(mine).map(|l| l.0)
    }

    /// The liquid in the tanks that hang together with this opening.
    fn stored(&self, p: PortRef) -> Option<ItemId> {
        let spot = self.spot(p);
        // Of a pump without a pipe here also what is on its other side.
        let ends = if self.is_pump(&self.nodes[&p.entity]) { [0, 1] } else { [spot.port; 2] };
        let ends = ends.map(|port| PortRef { port, ..spot });
        let bodies = self.bodies().into_iter().map(|b| b.into_iter().flatten().collect::<BTreeSet<_>>());
        let near = bodies.filter(|b| ends.iter().any(|e| b.contains(e))).chain([BTreeSet::from([spot])]);
        let found: BTreeSet<ItemId> = near.flat_map(|b| self.in_tanks(&b).map(|t| t.0).collect::<Vec<_>>()).collect();
        assert!(found.len() < 2, "two liquids hang together");
        found.first().copied()
    }

    fn in_tanks<'a>(&'a self, main: &'a BTreeSet<PortRef>) -> impl Iterator<Item = (ItemId, u32)> + 'a {
        let tanks = main.iter().map(|p| &self.nodes[&p.entity]).filter(|n| self.is_tank(n));
        tanks.flat_map(|n| n.input.iter().filter(|(i, _)| !self.solid(**i)).map(|(i, c)| (*i, *c)))
    }

    /// What goes with one piece of this fuel.
    fn with_fuel(m: &Machine, f: &Fuel) -> Amounts {
        m.needs.iter().map(|(i, per_min)| (*i, (per_min * f.ticks).div_ceil(1200))).collect()
    }

    /// The fuel that a generator can burn next.
    fn next_fuel<'a>(&self, m: &'a Machine, n: &Node) -> Option<&'a Fuel> {
        let enough = |f: &&Fuel| Self::with_fuel(m, f).iter().all(|a| count(&n.input, a.0) >= a.1);
        let room = |f: &&Fuel| {
            f.leaves.iter().all(|l| {
                let due = n.burnt_since.get(&(f.item, l.item)).copied().unwrap_or(0) + 1 >= l.per_fuel;
                !due || count(&n.output, l.item) + l.amount <= self.stack(l.item).max(l.amount * 2)
            })
        };
        m.fuels.iter().filter(|f| count(&n.input, f.item) > 0).filter(enough).filter(room).min_by_key(|f| f.item)
    }

    /// Room for this liquid.
    fn lacks(&self, e: EntityId, item: ItemId) -> u32 {
        let n = &self.nodes[&e];
        let m = self.machine(n).unwrap();
        let hungriest = m.tiers.iter().map(|t| i64::from(t.power_pct)).max().unwrap_or(100).max(100);
        let limit = match m.kind {
            MachineKind::Generator => {
                // Room for two seconds of the hungriest tier, or a stack.
                let room = |(item, per): (ItemId, u32), ticks: u32| {
                    let runs = 2.max(1 + (40 * hungriest as u32).div_ceil(ticks * 100));
                    let runs = if self.solid(item) { 2 } else { runs };
                    self.stack(item).max(runs * per)
                };
                let need = || {
                    let most = m.fuels.iter().flat_map(|f| Self::with_fuel(m, f)).filter(|a| a.0 == item).max()?;
                    Some(room(most, m.fuels.iter().map(|f| f.ticks).min()?))
                };
                let fuel = m.fuels.iter().find(|f| f.item == item);
                fuel.map(|f| room((item, 1), f.ticks)).or_else(need)
            }
            _ => self
                .job(n)
                .and_then(|j| j.0.iter().find(|i| i.0 == item).map(|i| self.limit(n, *i, quickest(m, j.2, j.3)))),
        };
        limit.unwrap_or(0).saturating_sub(count(&n.input, item))
    }

    /// One second of everything that hangs together, also through pumps: each of `mains` is
    /// what pipes alone join.
    fn share_out(&mut self, mains: &[BTreeSet<PortRef>]) {
        let zone_of = |p: PortRef| mains.iter().position(|m| m.contains(&p));
        let in_pump = |s: &Self, p: PortRef| s.is_pump(&s.nodes[&p.entity]);
        let high = |s: &Self, p: PortRef| {
            let ends = s.pipes.values().flat_map(|(a, b, h)| [(*a, h.0), (*b, h.1)]);
            i64::from(ends.filter(|e| s.spot(e.0) == p).map(|e| e.1).min().unwrap())
        };
        let number = |s: &Self, name: &str| s.content.balance[name] * 10;
        let mut spots: Vec<PortRef> = mains.iter().flatten().copied().filter(|p| !in_pump(self, *p)).collect();
        spots.sort();

        let mut pumps = vec![];
        for (e, n) in self.nodes.iter().filter(|(_, n)| self.is_pump(n)) {
            let t = self.content.transport(n.transport.unwrap()).unwrap();
            let side = |flow| PortRef {
                entity: *e,
                port: t.ports.iter().position(|p| p.kind == PortKind::Pipe && p.flow == flow).unwrap() as u8,
            };
            let (Some(from), Some(to)) = (zone_of(side(Flow::In)), zone_of(side(Flow::Out))) else { continue };
            if from != to {
                let force = if n.on { i64::from(n.net.map_or(0, |x| x.0)) } else { 0 };
                let (at, left) = (high(self, side(Flow::In)), t.litres_per_min / 60);
                let suck = number(self, "pump_suck_cm");
                pumps.push(Pump { entity: *e, from, to, at, force, suck, lift: i64::from(t.lift_mm), left, passed: 0 });
            }
        }
        let strong: Vec<Pump> = pumps.iter().map(|p| Pump { force: 100, ..p.clone() }).collect();

        // How high this opening gives, and whether a well lies under it.
        let gives = |s: &Self, p: PortRef| {
            let n = &s.nodes[&p.entity];
            let flood = s.machine(n).and_then(|m| m.floods);
            match flood {
                Some(f) => (high(s, p) - i64::from(f.deep_mm), false),
                None => (high(s, p) + number(s, "pipe_push_cm"), n.deposit.is_some()),
            }
        };
        let is_tank = |s: &Self, p: &PortRef| s.is_tank(&s.nodes[&p.entity]);
        let ready = |s: &Self, p: PortRef| {
            let item = if is_tank(s, &p) { None } else { s.comes_out(p) };
            item.map(|i| (i, count(&s.nodes[&p.entity].output, i))).filter(|r| r.1 > 0)
        };
        let is_in = |s: &Self, p: PortRef| {
            let m = s.machine(&s.nodes[&p.entity]);
            m.is_some_and(|m| !is_tank(s, &p) && m.ports[usize::from(p.port)].flow == Flow::In)
        };
        let reaches = |list: &[(usize, i64)], pumps: &[Pump], zone: usize, up: i64| {
            list.iter().any(|(z, r)| ways(pumps, *z, *r).iter().any(|w| w.zone == zone && w.reach >= up))
        };

        // What is in the tanks, or the first liquid that is there and gets to somebody.
        let mut item = self.in_tanks(&spots.iter().copied().collect()).next().map(|t| t.0);
        let outs: Vec<PortRef> = spots.iter().copied().filter(|p| ready(self, *p).is_some()).collect();
        for first in &outs {
            let liquid = ready(self, *first).unwrap().0;
            let from: Vec<_> = outs.iter().filter(|p| ready(self, **p).unwrap().0 == liquid).collect();
            let from: Vec<_> = from.iter().map(|p| (zone_of(**p).unwrap(), gives(self, **p).0)).collect();
            let wants = |p: &&PortRef| is_tank(self, p) || is_in(self, **p) && self.lacks(p.entity, liquid) > 0;
            let mut takers = spots.iter().filter(wants);
            if item.is_none() && takers.any(|p| reaches(&from, &pumps, zone_of(*p).unwrap(), high(self, *p))) {
                item = Some(liquid);
            }
        }
        let Some(item) = item else {
            let left: Vec<_> = outs.iter().map(|p| (zone_of(*p).unwrap(), gives(self, *p).0)).collect();
            self.tell(&pumps, &left, outs.first().map(|p| ready(self, *p).unwrap().0));
            return;
        };

        // Tanks of one main that reach each other from below upwards are one basin.
        let mut tanks: Vec<_> = spots.iter().filter(|p| is_tank(self, p)).collect();
        tanks.sort_by_key(|p| (zone_of(**p), high(self, **p)));
        let mut basins: Vec<Basin> = vec![];
        for p in tanks {
            let (zone, up) = (zone_of(*p).unwrap(), high(self, *p));
            let n = &self.nodes[&p.entity];
            let (litres, reach) = (self.machine(n).unwrap().tank_l, up + number(self, "pipe_push_cm"));
            match basins.last_mut().filter(|b| b.zone == zone && b.reach >= up) {
                Some(b) => b.reach = reach,
                None => basins.push(Basin { zone, low: up, reach, level: 0, size: 0, most: 0, tanks: vec![] }),
            }
            let b = basins.last_mut().unwrap();
            (b.level, b.size) = (b.level + count(&n.input, item), b.size + litres);
            b.tanks.push((p.entity, litres));
        }
        let made_here = |p: &&PortRef| !is_tank(self, p) && self.comes_out(**p) == Some(item) && !gives(self, **p).1;
        let back: Vec<_> = spots.iter().filter(made_here).collect();
        let back: Vec<_> = back.iter().map(|p| (zone_of(**p).unwrap(), gives(self, **p).0)).collect();
        for b in &mut basins {
            b.most = if reaches(&back, &strong, b.zone, b.low) { b.size / 2 } else { b.size };
            b.tanks.sort();
        }
        basins.sort_by_key(|b| (b.reach, b.zone));

        // A machine drinks at the first opening that the liquid gets to.
        let mut all: Vec<_> = outs.iter().filter(|p| ready(self, **p).unwrap().0 == item).copied().collect();
        let filled = |p: &&PortRef| self.in_tanks(&BTreeSet::from([**p])).next().is_some();
        all.extend(spots.iter().filter(|p| is_tank(self, p)).filter(filled));
        let all: Vec<_> = all.iter().map(|p| (zone_of(*p).unwrap(), gives(self, *p).0)).collect();
        let mut takers: Vec<Taker> = vec![];
        for p in spots.iter().filter(|p| is_in(self, **p)) {
            let zone = zone_of(*p).unwrap();
            let twins = spots.iter().filter(|q| q.entity == p.entity && zone_of(**q) == Some(zone) && is_in(self, **q));
            let up = twins.map(|q| high(self, *q)).min().unwrap();
            let served = takers.iter().any(|t| t.who == p.entity);
            if !served && reaches(&all, &pumps, zone, up) {
                takers.push(Taker { who: p.entity, zone, up, room: self.lacks(p.entity, item), got: 0 });
            }
        }

        let mut givers: Vec<Giver> = vec![];
        for p in spots.iter().filter(|p| ready(self, **p).is_some_and(|r| r.0 == item)) {
            let (reach, well) = gives(self, *p);
            let there = ready(self, *p).unwrap().1;
            givers.push(Giver { who: p.entity, at: *p, zone: zone_of(*p).unwrap(), reach, well, there });
        }
        let groups: BTreeSet<(bool, i64, usize)> = givers.iter().map(|g| (g.well, g.reach, g.zone)).collect();
        let left_of = |givers: &[Giver], key| {
            let mine = givers.iter().filter(|g| (g.well, g.reach, g.zone) == key);
            mine.map(|g| g.there).sum::<u32>()
        };
        let mut left: BTreeMap<(bool, i64, usize), u32> = groups.iter().map(|k| (*k, left_of(&givers, *k))).collect();

        // Takers get waste first, then what tanks have too much of, then from wells, then from
        // tanks. The rest goes into tanks, and from tank to tank.
        let drink =
            |left: &mut BTreeMap<(bool, i64, usize), u32>, well, pumps: &mut Vec<Pump>, takers: &mut Vec<Taker>| {
                for (key, n) in left.iter_mut().filter(|l| l.0 .0 == well) {
                    *n -= pour(pumps, key.2, key.1, *n, takers);
                }
            };
        drink(&mut left, false, &mut pumps, &mut takers);
        for b in &mut basins {
            b.level -= pour(&mut pumps, b.zone, b.reach, b.level.saturating_sub(b.most), &mut takers);
        }
        drink(&mut left, true, &mut pumps, &mut takers);
        for b in &mut basins {
            b.level -= pour(&mut pumps, b.zone, b.reach, b.level, &mut takers);
        }
        for well in [false, true] {
            let up_to = |b: &Basin| if well { b.most } else { b.size };
            let mut rooms: Vec<Taker> = basins.iter().map(|b| b.taker(up_to(b))).collect();
            drink(&mut left, well, &mut pumps, &mut rooms);
            basins.iter_mut().zip(&rooms).for_each(|(b, r)| b.level += r.got);
        }
        let mut came = vec![0; basins.len()];
        for i in 0..basins.len() {
            let mut rooms: Vec<Taker> = vec![];
            for (o, b) in basins.iter().enumerate() {
                rooms.push(Taker { room: b.most.saturating_sub(b.level + came[o]), ..b.taker(0) });
            }
            rooms[i].room = 0;
            let (zone, reach, level) = (basins[i].zone, basins[i].reach, basins[i].level);
            basins[i].level -= pour(&mut pumps, zone, reach, level, &mut rooms);
            came.iter_mut().zip(&rooms).for_each(|(c, r)| *c += r.got);
        }
        basins.iter_mut().zip(came).for_each(|(b, c)| b.level += c);

        let mut rest: Vec<(usize, i64)> = left.iter().filter(|l| *l.1 > 0).map(|l| (l.0 .2, l.0 .1)).collect();
        rest.extend(basins.iter().filter(|b| b.level > 0).map(|b| (b.zone, b.reach)));
        settle(&mut takers);

        // By spot, and what the pipes can't take of it.
        let spot_of =
            |e: EntityId, zone: usize| *mains[zone].iter().find(|p| p.entity == e && is_in(self, **p)).unwrap();
        let mut moves = Moves { lifted: pumps.iter().map(|p| p.passed).collect(), ..Moves::default() };
        let mut want = Bags::new();
        for t in &takers {
            let spot = spot_of(t.who, t.zone);
            moves.into.insert(spot, t.got);
            want.insert(spot, t.room + t.got);
        }
        let (mut waste, mut fresh) = (Bags::new(), Bags::new());
        for (key, left) in &left {
            let mine: Vec<_> = givers.iter().filter(|g| (g.well, g.reach, g.zone) == *key).collect();
            let list: Vec<_> = mine.iter().map(|g| (g.who, g.there)).collect();
            let all = list.iter().map(|m| m.1).sum::<u32>();
            for (g, (_, n)) in mine.iter().zip(by_weight(all - left, &list)) {
                moves.out.insert(g.at, n);
                if g.well { &mut fresh } else { &mut waste }.insert(g.at, g.there);
            }
        }
        let (mut tank_at, mut room, mut most) = (BTreeMap::new(), Bags::new(), 0);
        for b in &basins {
            most += b.most;
            for ((e, litres), (_, n)) in b.tanks.iter().zip(by_weight(b.level, &b.tanks)) {
                let spot = *mains[b.zone].iter().find(|p| p.entity == *e).unwrap();
                tank_at.insert(spot, count(&self.nodes[e].input, item));
                room.insert(spot, *litres);
                moves.level.insert(spot, n);
            }
        }

        // The places of each main, with the ends of pumps.
        let pump_end = |i: usize, flow: Flow| {
            let t = self.content.transport(self.nodes[&pumps[i].entity].transport.unwrap()).unwrap();
            let port = t.ports.iter().position(|p| p.kind == PortKind::Pipe && p.flow == flow).unwrap() as u8;
            PortRef { entity: pumps[i].entity, port }
        };
        // An end of a pump that lifts nothing takes no part.
        let linked: BTreeSet<PortRef> =
            (0..pumps.len()).flat_map(|i| [pump_end(i, Flow::In), pump_end(i, Flow::Out)]).collect();
        let trees: Vec<Tree> = mains
            .iter()
            .map(|main| {
                let part = |p: &&PortRef| !self.is_pump(&self.nodes[&p.entity]) || linked.contains(*p);
                self.tree(&main.iter().filter(part).copied().collect())
            })
            .collect();
        let moving = |moves: &Moves, zone: usize| -> BTreeMap<PortRef, (u32, u32)> {
            let mut all = BTreeMap::new();
            for p in &mains[zone] {
                let of = |bags: &Bags| bags.get(p).copied().unwrap_or(0);
                let mut ends = (of(&moves.out), of(&moves.into));
                if let Some(new) = moves.level.get(p) {
                    let was = tank_at[p];
                    ends = (was.saturating_sub(*new), new.saturating_sub(was));
                }
                for (i, pump) in pumps.iter().enumerate() {
                    if pump.from == zone && *p == pump_end(i, Flow::In) {
                        ends = (0, moves.lifted[i]);
                    }
                    if pump.to == zone && *p == pump_end(i, Flow::Out) {
                        ends = (moves.lifted[i], 0);
                    }
                }
                all.insert(*p, ends);
            }
            all
        };
        if (0..mains.len()).any(|z| !trees[z].holds(&moving(&moves, z))) {
            let reaches: Vec<i64> = givers
                .iter()
                .map(|g| (g.there, g.reach))
                .chain(tank_at.iter().map(|t| (*t.1, gives(self, *t.0).0)))
                .filter(|g| g.0 > 0)
                .map(|g| g.1)
                .collect();
            let (low, top) = (reaches.iter().min().copied(), reaches.iter().max().copied());
            // What nobody gets up to takes no part.
            let within = |p: &PortRef| top.is_some_and(|top| high(self, *p) <= top);
            let high = mains[0]
                .iter()
                .filter(|p| {
                    let cross = self.nodes[&p.entity].transport.is_some() && !self.is_pump(&self.nodes[&p.entity]);
                    (want.get(p).is_some_and(|n| *n > 0) || is_tank(self, p) || cross) && within(p)
                })
                .map(|p| high(self, *p))
                .max();
            want.retain(|p, _| within(p));
            for (p, n) in room.iter_mut() {
                if !within(p) {
                    *n = 0;
                }
            }
            if mains.len() == 1 && pumps.is_empty() && high <= low {
                self.one_after_another(&trees[0], &mut moves, [&want, &waste, &fresh, &tank_at, &room], most);
            } else {
                let (mut changed, mut back) = (true, false);
                while changed {
                    (changed, back) = (false, !back);
                    for k in 0..mains.len() {
                        let zone = if back { mains.len() - 1 - k } else { k };
                        let was = moving(&moves, zone);
                        let mut give: Bags = was.iter().map(|(p, m)| (*p, m.0)).collect();
                        let mut take: Bags = was.iter().map(|(p, m)| (*p, m.1)).collect();
                        let (all_give, all_take) = (give.clone(), take.clone());
                        trees[zone].pass(&mut give, &mut take, &mut BTreeMap::new());
                        for p in &mains[zone] {
                            // `pass` leaves what did not go.
                            let went = (all_give[p] - give[p], all_take[p] - take[p]);
                            if went == was[p] {
                                continue;
                            }
                            changed = true;
                            let pump = (0..pumps.len()).find(|i| pumps[*i].entity == p.entity);
                            if let Some(i) = pump {
                                moves.lifted[i] = if *p == pump_end(i, Flow::In) { went.1 } else { went.0 };
                            } else if moves.level.contains_key(p) {
                                moves.level.insert(*p, tank_at[p] + went.1 - went.0);
                            } else {
                                moves.out.insert(*p, went.0);
                                moves.into.insert(*p, went.1);
                            }
                        }
                    }
                }
            }
        }
        for (pump, n) in pumps.iter_mut().zip(&moves.lifted) {
            pump.passed = *n;
        }
        self.tell(&pumps, &rest, Some(item));

        for (p, n) in &moves.into {
            more(&mut self.nodes.get_mut(&p.entity).unwrap().input, item, *n);
        }
        for (p, n) in &moves.out {
            less(&mut self.nodes.get_mut(&p.entity).unwrap().output, item, *n);
        }
        for (p, n) in moves.level {
            let input = &mut self.nodes.get_mut(&p.entity).unwrap().input;
            input.remove(&item);
            more(input, item, n);
            input.retain(|_, n| *n > 0);
        }
    }

    /// One main where everybody gets up to everybody: one kind after the other through what
    /// is still free.
    fn one_after_another(&self, tree: &Tree, moves: &mut Moves, have: [&Bags; 5], most: u32) {
        let [want, waste, fresh, was, room] = have;
        let spread = |total: u32| -> Bags {
            let list: Vec<_> = room.iter().map(|(p, n)| (p.entity, *n)).collect();
            room.keys().copied().zip(by_weight(total, &list).map(|s| s.1)).collect()
        };
        let part = spread(most);
        let over = |a: &Bags, b: &Bags| -> Bags {
            a.iter().map(|(p, n)| (*p, n.saturating_sub(b.get(p).copied().unwrap_or(0)))).collect()
        };
        let (mut lacks, mut used, mut dug, mut level) = (want.clone(), waste.clone(), fresh.clone(), was.clone());
        let mut net = BTreeMap::new();

        tree.pass(&mut used, &mut lacks, &mut net);
        let mut too_full = over(&level, &part);
        let before = too_full.clone();
        tree.pass(&mut too_full, &mut lacks, &mut net);
        level = over(&level, &over(&before, &too_full));
        tree.pass(&mut dug, &mut lacks, &mut net);
        tree.pass(&mut level, &mut lacks, &mut net);
        for (from, up_to) in [(&mut used, room), (&mut dug, &part)] {
            let mut space = over(up_to, &level);
            let before = space.clone();
            tree.pass(from, &mut space, &mut net);
            for (p, n) in over(&before, &space) {
                *level.get_mut(&p).unwrap() += n;
            }
        }
        let even = spread(level.values().sum());
        let (mut high, mut low) = (over(&level, &even), over(&even, &level));
        let before = (high.clone(), low.clone());
        tree.pass(&mut high, &mut low, &mut net);
        for (p, n) in over(&before.0, &high) {
            *level.get_mut(&p).unwrap() -= n;
        }
        for (p, n) in over(&before.1, &low) {
            *level.get_mut(&p).unwrap() += n;
        }

        moves.into = over(want, &lacks);
        moves.out = over(waste, &used);
        moves.out.extend(over(fresh, &dug));
        moves.level = level;
    }

    /// What there is to see of pumps: what went through, and whether something waits.
    fn tell(&mut self, pumps: &[Pump], left: &[(usize, i64)], item: Option<ItemId>) {
        for p in pumps {
            let waits = left.iter().any(|(z, r)| {
                ways(pumps, *z, *r).iter().any(|w| w.zone == p.from && w.reach >= p.at - p.suck * p.force / 100)
            });
            self.nodes.get_mut(&p.entity).unwrap().pumped = (p.passed, waits, item);
        }
    }

    /// The pipes of a main as a tree: the widest first, rooted where the most of them meet.
    fn tree(&self, main: &BTreeSet<PortRef>) -> Tree {
        // Entrances of one machine are one spot.
        let way_in = |p: &PortRef| {
            let n = &self.nodes[&p.entity];
            !self.is_tank(n) && self.machine(n).is_some_and(|m| m.ports[usize::from(p.port)].flow == Flow::In)
        };
        let one = |p: PortRef| {
            if way_in(&p) {
                *main.iter().find(|q| q.entity == p.entity && way_in(q)).unwrap()
            } else {
                p
            }
        };
        let mut pipes: BTreeMap<(PortRef, PortRef), u32> = BTreeMap::new();
        for (pipe, (a, b, _)) in &self.pipes {
            let (a, b) = (self.spot(*a), self.spot(*b));
            if main.contains(&a) && main.contains(&b) && one(a) != one(b) {
                *pipes.entry((one(a).min(one(b)), one(a).max(one(b)))).or_default() += self.rates[pipe];
            }
        }
        let mut pipes: Vec<_> = pipes.into_iter().collect();
        pipes.sort_by_key(|(ends, rate)| (u32::MAX - rate, *ends));
        let mut next: BTreeMap<PortRef, BTreeMap<PortRef, u32>> =
            main.iter().map(|p| (one(*p), BTreeMap::new())).collect();
        let mut used = vec![];
        for ((a, b), rate) in pipes {
            let apart = joined(used.iter().copied()).iter().all(|g| !(g.contains(&a) && g.contains(&b)));
            if apart {
                used.push([a, b]);
                next.get_mut(&a).unwrap().insert(b, rate);
                next.get_mut(&b).unwrap().insert(a, rate);
            }
        }
        let mut roots: Vec<PortRef> = next.keys().copied().collect();
        roots.sort_by_key(|p| usize::MAX - next[p].len());
        let mut tree = Tree { main: main.iter().copied().collect(), order: vec![], behind: BTreeMap::new() };
        for root in roots {
            if tree.order.contains(&root) {
                continue;
            }
            let mut at = tree.order.len();
            tree.order.push(root);
            while at < tree.order.len() {
                for (to, rate) in &next[&tree.order[at]] {
                    if !tree.order.contains(to) {
                        tree.order.push(*to);
                        tree.behind.entry(tree.order[at]).or_default().push((*to, *rate));
                    }
                }
                at += 1;
            }
        }
        tree
    }

    fn act(&mut self, e: EntityId, n: &mut Node) {
        let (ins, outs) = (self.sides(e, Flow::In), self.sides(e, Flow::Out));
        if n.transport.is_some() {
            // Everything goes through the places at the exits: before and after one item comes in.
            self.let_out(n, &outs);
            let first = n.transport.and_then(|t| self.content.transport(t)).is_some_and(|t| t.priority);
            let from = if first { 0 } else { n.turn_in };
            for i in (from..ins.len()).chain(0..from) {
                let Some(item) = self.arrived(ins[i]) else { continue };
                let open: Vec<usize> = (0..outs.len())
                    .filter(|o| outs[*o].is_some() && n.held[*o].is_none() && (!n.post || self.free(outs[*o])))
                    .collect();
                let gap = self.belts[&ins[i].unwrap()].gap;
                let soon: Vec<usize> = open.iter().copied().filter(|o| self.free_within(outs[*o], gap)).collect();
                if let Some(o) = Self::exit(n, item, &open, &soon) {
                    self.pop(ins[i]);
                    if n.filters.iter().any(|f| matches!(f, Filter::Share { .. })) {
                        n.given.resize(outs.len(), 0);
                        if n.given[o] >= Self::share(n, o) {
                            n.given = vec![0; outs.len()];
                        }
                        n.given[o] += 1;
                    }
                    n.held[o] = Some(item);
                    n.served[o] = self.now as i64;
                    n.turn_in = if first { 0 } else { (i + 1) % ins.len() };
                    break;
                }
            }
            self.let_out(n, &outs);
            return;
        }
        let m = self.machine(n).unwrap().clone();
        match m.kind {
            MachineKind::Storage => {
                for b in ins {
                    if let Some(item) = self.arrived(b).filter(|i| self.room(n, *i) > 0) {
                        self.pop(b);
                        more(&mut n.input, item, 1);
                    }
                }
                for b in outs {
                    if let Some(item) = n.input.keys().copied().find(|i| self.solid(*i)).filter(|_| self.free(b)) {
                        self.push(b, item);
                        less(&mut n.input, item, 1);
                    }
                }
            }
            MachineKind::Generator => {
                let wanted = n.on && n.net.is_some_and(|x| x.1) && n.fire > 0;
                let mut left = n.left.unwrap_or(0);
                while left <= 0 {
                    (n.left, n.burning) = (None, None);
                    let Some(fuel) = self.next_fuel(&m, n).filter(|_| wanted) else { break };
                    less(&mut n.input, fuel.item, 1);
                    self.flow(fuel.item).burnt += 1;
                    for l in &fuel.leaves {
                        let since = n.burnt_since.entry((fuel.item, l.item)).or_default();
                        *since += 1;
                        if *since >= l.per_fuel {
                            *since = 0;
                            more(&mut n.output, l.item, l.amount);
                            self.flow(l.item).made += u64::from(l.amount);
                        }
                    }
                    for (item, amount) in Self::with_fuel(&m, fuel) {
                        less(&mut n.input, item, amount);
                        self.flow(item).used += u64::from(amount);
                    }
                    left += i64::from(fuel.ticks) * 100;
                    (n.left, n.burning) = (Some(left), Some(fuel.item));
                }
                for b in ins {
                    if let Some(item) = self.arrived(b) {
                        if m.fuels.iter().any(|f| f.item == item) && count(&n.input, item) < 2 {
                            self.pop(b);
                            more(&mut n.input, item, 1);
                        }
                    }
                }
                for b in outs {
                    if let Some(item) = n.output.keys().next().copied().filter(|_| self.free(b)) {
                        self.push(b, item);
                        less(&mut n.output, item, 1);
                    }
                }
            }
            MachineKind::Extractor | MachineKind::Crafter => {
                let Some((inputs, outputs, ticks, rate, watts)) = self.job(n) else { return };
                let mut extra = 0;
                if let Some(left) = n.left.filter(|l| *l <= 0) {
                    extra = -left;
                    n.left = None;
                    n.blocked = true;
                }
                if n.blocked && (0..outputs.len()).all(|i| self.room_for(n, &outputs, quickest(&m, ticks, rate), i)) {
                    std::mem::take(&mut n.taken).iter().for_each(|(i, c)| self.flow(*i).used += u64::from(*c));
                    let gift = self.gives_more(n, &outputs);
                    let made: Vec<u32> = (0..outputs.len()).map(|i| self.makes(n, &outputs, i)).collect();
                    if self.by_product(n) != 100 {
                        n.trays = (n.trays + 1) % 100;
                    }
                    if self.extra_every(n) > 0 && outputs.len() > 1 {
                        n.extras = if gift { 0 } else { n.extras + 1 };
                    }
                    for ((i, _), made) in outputs.iter().zip(made) {
                        more(&mut n.output, *i, made);
                        let f = self.flow(*i);
                        *if n.deposit.is_some() { &mut f.extracted } else { &mut f.made } += u64::from(made);
                    }
                    n.blocked = false;
                    if n.recipe.is_some() {
                        self.harvested(n);
                    }
                }
                let ready = n.on && (watts == 0 || n.net.is_some());
                if ready && !n.blocked && n.left.is_none() && inputs.iter().all(|(i, per)| count(&n.input, *i) >= *per)
                {
                    let mut work = ticks * 1_000_000;
                    let mut feeds = std::mem::take(&mut n.feeds);
                    let mut starved = false;
                    for f in &mut feeds {
                        let Some(p) = self.fed(n, f.part).cloned() else { continue };
                        let cost = self.cost(&p, ticks, rate);
                        if f.credit + i64::from(f.have) * 1000 >= cost {
                            while f.credit < cost {
                                (f.have, f.credit) = (f.have - 1, f.credit + 1000);
                                self.flow(f.item).used += 1;
                            }
                            f.credit -= cost;
                        } else {
                            work = work * i64::from(p.speed_pct.max(100)) / 100;
                            starved |= p.free_run_every > 0;
                        }
                    }
                    n.feeds = feeds;
                    if let Some(w) = m.warms {
                        let more = i64::from(w.hot_pct - w.cold_pct) * i64::from(n.heat) / i64::from(w.ticks);
                        work = work * 100 / (i64::from(w.cold_pct) + more);
                    }
                    n.total = work;
                    let every = self.free_every(n);
                    let free = every > 0 && n.runs + 1 >= every && !starved;
                    n.runs = if free || every == 0 { 0 } else { (n.runs + 1).min(every - 1) };
                    n.taken = if free { Bag::new() } else { inputs.iter().copied().collect() };
                    n.taken.iter().for_each(|(i, per)| less(&mut n.input, *i, *per));
                    n.left = Some((work - extra).max(1));
                }
                for b in ins {
                    if let Some(item) = self.arrived(b) {
                        let enough = |per: u32| (2 * per * self.buffer(n)).div_ceil(100);
                        if inputs.iter().any(|(i, per)| *i == item && count(&n.input, item) < enough(*per)) {
                            self.pop(b);
                            more(&mut n.input, item, 1);
                        } else if let Some(f) = Self::wants_feed(n, item, |i| self.stack(i).min(10)) {
                            self.pop(b);
                            n.feeds[f].have += 1;
                        }
                    }
                }
                for (k, b) in outs.iter().enumerate() {
                    let solids = outputs.iter().filter(|o| self.solid(o.0));
                    let mine = solids.enumerate().filter(|(i, _)| i % outs.len() == k).map(|(_, o)| o.0);
                    if let Some(item) = mine.into_iter().find(|i| count(&n.output, *i) > 0) {
                        if self.free(*b) {
                            self.push(*b, item);
                            less(&mut n.output, item, 1);
                        }
                    }
                }
            }
            MachineKind::Special | MachineKind::PowerStorage => {}
        }
    }

    fn let_out(&mut self, n: &mut Node, outs: &[Option<EntityId>]) {
        for (held, belt) in n.held.iter_mut().zip(outs) {
            if self.free(*belt) {
                held.take().into_iter().for_each(|item| self.push(*belt, item));
            }
        }
    }

    fn free_within(&self, belt: Option<EntityId>, ticks: u32) -> bool {
        let b = &self.belts[&belt.unwrap()];
        b.items.last().is_none_or(|(_, at)| at + ticks >= b.gap)
    }

    /// Of the open exits the one that this item goes to. An exit that would soon have
    /// nothing goes first.
    fn exit(n: &Node, item: ItemId, open: &[usize], soon: &[usize]) -> Option<usize> {
        let longest = |lets: &dyn Fn(usize) -> bool| {
            open.iter().copied().filter(|o| lets(*o)).min_by_key(|o| (!soon.contains(o), n.served[*o]))
        };
        if n.filters.is_empty() {
            return longest(&|_| true);
        }
        if n.filters.iter().any(|f| matches!(f, Filter::Share { .. })) {
            let done = |o: usize| n.given.get(o).copied().unwrap_or(0) >= Self::share(n, o);
            return longest(&|o| !done(o)).or_else(|| longest(&|_| true));
        }
        let names = |o: usize| matches!(&n.filters[o], Filter::Items { items } if items.contains(&item));
        let named = (0..n.filters.len()).any(names);
        longest(&|o| match n.filters[o] {
            Filter::Items { .. } => names(o),
            Filter::Unnamed {} => !named,
            _ => n.filters[o] == Filter::Anything {},
        })
        .or(longest(&|o| n.filters[o] == Filter::Overflow {}))
    }

    fn share(n: &Node, exit: usize) -> u8 {
        match n.filters.get(exit) {
            Some(Filter::Share { parts }) => *parts,
            _ => 1,
        }
    }

    fn room(&self, n: &Node, item: ItemId) -> u32 {
        if self.machine(n).is_some_and(|m| m.slots == 0) {
            return 0;
        }
        let full = n
            .input
            .iter()
            .filter(|(i, _)| **i != item && self.solid(**i))
            .map(|(i, c)| c.div_ceil(self.stack(*i)))
            .sum::<u32>();
        (u32::from(self.machine(n).unwrap().slots) - full) * self.stack(item) - count(&n.input, item)
    }

    /// Without a network only its river does anything for a store.
    fn fill(&mut self, e: EntityId) {
        if let Some((_, _, inflow, _)) = self.nodes.get(&e).and_then(|n| self.store(n)) {
            let n = self.nodes.get_mut(&e).unwrap();
            n.flow = if n.on { inflow } else { 0 };
        }
    }

    /// What a store takes and gives at most, what its river pours in and what it holds.
    fn store(&self, n: &Node) -> Option<(u64, u64, i64, i64)> {
        let m = self.machine(n).filter(|m| m.kind == MachineKind::PowerStorage)?;
        let most = i64::from(m.stores_kj) * 1000 * 20;
        let inflow = match m.source {
            Some(Source::Water) => (u64::from(m.generates_w) * u64::from(n.water)).div_ceil(100) as i64,
            _ => m.generates_w.into(),
        };
        Some((m.max_in_w.into(), m.max_out_w.into(), inflow, most))
    }

    fn open(&self, e: EntityId) -> bool {
        let n = &self.nodes[&e];
        !n.on && n.transport.is_some_and(|t| self.content.transport(t).unwrap().kind == TransportKind::Clutch)
    }

    /// Every group of nodes joined by shafts.
    fn nets(&self) -> Vec<BTreeSet<EntityId>> {
        let shafts = self.shafts.values().map(|(a, b, _)| [a.entity, b.entity]);
        let mut nets = joined(shafts.filter(|ends| !ends.iter().any(|e| self.open(*e))));
        nets.retain(|n| n.len() > 1);
        nets
    }

    fn has_fuel(&self, n: &Node, m: &Machine) -> bool {
        m.source != Some(Source::Fuel) || n.burning.is_some() || self.next_fuel(m, n).is_some()
    }

    /// The force that can still get somewhere in this network, as room from one place to the next. `SOURCE` gives to
    /// what supplies and what asks at `pct` percent goes into `SINK`, all in hundredths of a watt.
    fn rooms(&self, net: &BTreeSet<EntityId>, loads: &BTreeMap<EntityId, (u64, u64)>, pct: u64) -> Rooms {
        let mut rooms = Rooms::new();
        for (e, (asks, gives)) in loads {
            *rooms.entry((SOURCE, e.0.into())).or_insert(0) += gives * 100;
            *rooms.entry((e.0.into(), SINK)).or_insert(0) += asks * pct;
        }
        for (a, b, carries) in self.shafts.values() {
            if [a, b].iter().all(|p| net.contains(&p.entity) && !self.open(p.entity)) {
                let (a, b) = (u64::from(a.entity.0), u64::from(b.entity.0));
                *rooms.entry((a, b)).or_insert(0) += carries * 100;
                *rooms.entry((b, a)).or_insert(0) += carries * 100;
            }
        }
        rooms
    }

    /// How fast a network may go, in percent, so that no shaft carries too much: as fast as all that is asked can
    /// still flow to where it is asked.
    fn slip(&self, net: &BTreeSet<EntityId>, loads: &BTreeMap<EntityId, (u64, u64)>) -> u64 {
        let asked: u64 = loads.values().map(|l| l.0).sum();
        let gives: u64 = loads.values().map(|l| l.1).sum();
        let all = |pct| flow(&mut self.rooms(net, loads, pct), SINK, u64::MAX) == asked * pct;
        let pct = (2..=100).rev().find(|&p| all(p)).unwrap_or(1);
        // Too little force for all is no matter of the shafts.
        if asked > 0 && pct == (gives * 100 / asked).max(1) {
            100
        } else {
            pct
        }
    }

    /// What a node asks for and gives now, and whether it gives by fire. Stores of force aside.
    fn load(&self, n: &Node) -> (u64, u64, bool) {
        if n.on && self.is_pump(n) {
            return (self.content.transport(n.transport.unwrap()).unwrap().power_w.into(), 0, false);
        }
        let Some(m) = self.machine(n).filter(|_| n.on) else { return (0, 0, false) };
        match m.kind {
            MachineKind::Generator => {
                let gives = if self.has_fuel(n, m) { self.gives(n, m) } else { 0 };
                (0, gives, m.source == Some(Source::Fuel))
            }
            // A station that works by force draws it all the time.
            MachineKind::Storage if m.slots > 0 => (m.power_w.into(), 0, false),
            MachineKind::PowerStorage => (0, 0, false),
            _ if n.left.is_some() => (self.job(n).unwrap().4.into(), 0, false),
            _ => (0, 0, false),
        }
    }

    fn weigh(&mut self, net: &BTreeSet<EntityId>, seconds: u32) {
        let mut loads = BTreeMap::new();
        let (mut supply, mut demand, mut fires) = (0u64, 0u64, 0u64);
        for e in net {
            let (asks, gives, fire) = self.load(&self.nodes[e]);
            loads.insert(*e, (asks, gives));
            (supply, demand, fires) = (supply + gives, demand + asks, fires + if fire { gives } else { 0 });
        }
        // Mill ponds give first, then towers, each in the order of entities.
        let mut stores: Vec<(bool, EntityId)> =
            net.iter().filter_map(|e| self.store(&self.nodes[e]).map(|s| (s.2 == 0, *e))).collect();
        stores.sort();
        let made = supply;
        let mut short = demand.saturating_sub(made);
        let mut gives = vec![];
        for &(_, e) in &stores {
            let n = &self.nodes[&e];
            let (_, max_out, inflow, _) = self.store(n).unwrap();
            let can = if n.on { max_out.min(inflow as u64 + n.charge as u64 / 20) } else { 0 };
            gives.push(can.min(short));
            short -= can.min(short);
        }
        supply += gives.iter().sum::<u64>();
        for (&(_, e), give) in stores.iter().zip(&gives) {
            loads.get_mut(&e).unwrap().1 += give;
        }
        let slip = if supply == 0 { 100 } else { self.slip(net, &loads) };
        // What was apart a moment ago shares the worst of it.
        let broken = net.iter().any(|e| self.nodes[e].broken);
        let strain = net.iter().map(|e| self.nodes[e].strain).max().unwrap();
        let watched = net.iter().all(|e| self.online.contains(&self.nodes[e].team));
        let ranked = net.iter().filter(|e| self.nodes[*e].on && self.nodes[*e].rank > 0);
        let clutch = ranked.min_by_key(|e| (self.nodes[*e].rank, **e)).copied();
        let open = clutch.filter(|_| watched && !broken && supply > 0 && supply < demand);
        let share = if supply == 0 { 0 } else { (supply * 100 / demand.max(1)).min(100) };
        let slip = if broken { 100 } else { slip };
        let (pct, strain, broken) = if broken {
            (0, 0, true)
        } else if supply == 0 || supply >= demand {
            (share.min(slip), 0, false)
        } else if !watched || open.is_some() {
            (share.min(slip).max(1), 0, false)
        } else if share < 20 || strain + seconds > 15 {
            (0, 0, true)
        } else {
            (share.min(slip), strain + seconds, false)
        };
        // What the generators have left over goes into the towers that have room.
        let mut surplus = made.saturating_sub(demand);
        let mut charging = 0;
        // Only as much gets into a tower as the shafts have room for beside what the machines use.
        let mut rooms = self.rooms(net, &loads, slip);
        flow(&mut rooms, SINK, u64::MAX);
        for (&(_, e), give) in stores.iter().zip(gives) {
            let (max_in, _, inflow, most) = self.store(&self.nodes[&e]).unwrap();
            let n = &self.nodes[&e];
            let want = if n.on && !broken && n.charge < most { max_in.min(surplus) } else { 0 };
            let tower = SINK - 1 - u64::from(e.0);
            rooms.insert((e.0.into(), tower), want * 100);
            let take = if want > 0 { flow(&mut rooms, tower, want * 100) / 100 } else { 0 };
            let n = self.nodes.get_mut(&e).unwrap();
            surplus -= take;
            charging += take;
            let inflow = if n.on { inflow } else { 0 };
            n.flow = inflow + take as i64 - if broken { 0 } else { give as i64 };
        }
        // Water and wind give first. What is left to ask of the fires counts in twentieths.
        let asked = ((demand * slip).div_ceil(100) + charging).saturating_sub(made - fires).min(fires);
        let fire = if fires == 0 { 100 } else { (1..=20).find(|k| asked * 20 <= fires * k).unwrap() * 5 };
        let fire = if fires > 0 && asked == 0 { 0 } else { fire as i64 };
        for e in net {
            let n = self.nodes.get_mut(e).unwrap();
            n.net = Some((pct as u8, (demand > 0 || charging > 0) && !broken));
            n.fire = fire;
            // A clutch that opens takes the strain of the moment before with it.
            (n.strain, n.broken) = (strain, broken);
        }
        if let Some(e) = open {
            self.nodes.get_mut(&e).unwrap().on = false;
            let n = self.nodes.get_mut(&e).unwrap();
            (n.strain, n.broken, n.net) = (0, false, None);
            self.touched.insert(e);
            self.touched.extend(net.iter().copied());
        }
    }

    fn joined(&self, entity: EntityId) -> Option<BTreeSet<EntityId>> {
        self.nets().into_iter().find(|n| n.contains(&entity))
    }

    fn reweigh_touched(&mut self) {
        let ends = std::mem::take(&mut self.touched);
        for e in &ends {
            if let Some(n) = self.nodes.get_mut(e) {
                n.net = None;
            }
        }
        let nets = self.nets();
        for e in &ends {
            if !nets.iter().any(|n| n.contains(e)) {
                if let Some(n) = self.nodes.get_mut(e) {
                    (n.strain, n.broken) = (0, false);
                }
                self.fill(*e);
            }
        }
        for net in self.nets().iter().filter(|n| !n.is_disjoint(&ends)) {
            self.weigh(net, 0);
        }
    }

    fn solid(&self, item: ItemId) -> bool {
        self.content.item(item).is_some_and(|i| i.form == Form::Solid)
    }

    fn gas(&self, item: ItemId) -> bool {
        self.content.item(item).is_none_or(|i| i.form == Form::Gas)
    }

    /// Can a new line of this kind end here?
    fn is_open(&self, port: PortRef, kind: PortKind, flow: Option<Flow>) -> bool {
        let Some(n) = self.nodes.get(&port.entity) else { return false };
        let ports = match n.transport {
            Some(t) => &self.content.transport(t).unwrap().ports,
            None => &self.machine(n).unwrap().ports,
        };
        let right =
            ports.get(usize::from(port.port)).is_some_and(|p| p.kind == kind && flow.is_none_or(|f| p.flow.fits(f)));
        let pipes = self.pipes.values().map(|p| (p.0, p.1));
        let mut lines = self.shafts.values().map(|(a, b, _)| (*a, *b)).chain(pipes);
        right && self.belt_at(port).is_none() && !lines.any(|(a, b)| a == port || b == port)
    }

    /// Is this change allowed right now?
    pub fn allows(&self, change: &SiteChange) -> bool {
        let c = &self.content;
        let new = |e: &EntityId| !self.entities().contains(e);
        match change {
            SiteChange::AddMachine { entity, kind, deposit, .. } => {
                let Some(m) = c.machine(*kind) else { return false };
                let place = match deposit {
                    None => m.kind != MachineKind::Extractor,
                    Some(d) => {
                        m.kind == MachineKind::Extractor
                            && (1..=1000).contains(&d.purity_pct)
                            && !self.gas(d.item)
                            && m.extracts.iter().any(|r| c.resource(*r).unwrap().item == d.item)
                    }
                };
                let needs =
                    m.needs.is_empty() || m.kind == MachineKind::Generator && m.needs.iter().all(|a| !self.solid(a.0));
                new(entity) && place && needs && {
                    let out = m.ports.iter().any(|p| p.kind == PortKind::Belt && p.flow == Flow::Out);
                    let burnt = |i: ItemId| m.fuels.iter().any(|f| f.item == i) || m.needs.iter().any(|a| a.0 == i);
                    m.fuels.iter().flat_map(|f| &f.leaves).all(|l| out && self.solid(l.item) && !burnt(l.item))
                }
            }
            SiteChange::AddJunction { entity, kind, .. } => {
                use TransportKind::*;
                let known = |t: &Transport| {
                    matches!(t.kind, Splitter | Merger | Sorter | Post | Gearbox | Clutch | PipeCross | Pump)
                        || t.kind.is_signal()
                };
                new(entity) && c.transport(*kind).is_some_and(known)
            }
            SiteChange::AddBelt { entity, kind, from, to, travel, gap } => {
                let is_belt = |t: &Transport| matches!(t.kind, TransportKind::Belt | TransportKind::Lift);
                new(entity)
                    && c.transport(*kind).is_some_and(|t| is_belt(t) && carried_gap(c, t, *gap))
                    && (*gap..=100_000).contains(travel)
                    && self.is_open(*from, PortKind::Belt, Some(Flow::Out))
                    && self.is_open(*to, PortKind::Belt, Some(Flow::In))
            }
            SiteChange::Relay { entity, new: id, kind, travel, gap } => {
                new(id)
                    && self.belts.get(entity).is_some_and(|b| {
                        let t = c.transport(*kind);
                        let old = c.transport(b.kind).unwrap().kind;
                        t.is_some_and(|t| t.kind == old && carried_gap(c, t, *gap))
                            && (*gap..=100_000).contains(travel)
                            && (b.items.len().saturating_sub(1) as u64) * u64::from(*gap) <= u64::from(*travel)
                    })
            }
            SiteChange::AddShaft { entity, kind, a, b } => {
                new(entity)
                    && c.transport(*kind).is_some_and(|t| t.kind == TransportKind::Shaft)
                    && a != b
                    && [a, b].iter().all(|p| self.is_open(**p, PortKind::Shaft, None))
                    && self.nodes[&a.entity].team == self.nodes[&b.entity].team
            }
            SiteChange::AddPipe { entity, kind, from, to, .. } => {
                new(entity)
                    && c.transport(*kind).is_some_and(|t| t.kind == TransportKind::Pipe)
                    && self.is_open(*from, PortKind::Pipe, Some(Flow::Out))
                    && self.is_open(*to, PortKind::Pipe, Some(Flow::In))
                    && from != to
                    && self.stored(*from).zip(self.stored(*to)).is_none_or(|(a, b)| a == b)
            }
            SiteChange::Remove { entity } => {
                let belts = self.belts.values().map(|b| (b.from, b.to));
                let pipes = self.pipes.values().map(|p| (p.0, p.1));
                let mut lines = belts.chain(self.shafts.values().map(|(a, b, _)| (*a, *b))).chain(pipes);
                !new(entity) && !lines.any(|(a, b)| a.entity == *entity || b.entity == *entity)
            }
            SiteChange::SetRecipe { entity, recipe } => {
                let Some(n) = self.nodes.get(entity) else { return false };
                let crafter = self.machine(n).is_some_and(|m| m.kind == MachineKind::Crafter && m.needs.is_empty());
                let fits = |r: &Recipe| {
                    r.machines.contains(&n.machine.unwrap())
                        && r.inputs.iter().chain(&r.outputs).all(|(i, _)| !self.gas(*i))
                };
                crafter && recipe.is_none_or(|r| c.recipe(r).is_some_and(fits))
            }
            SiteChange::SetSwitch { entity, .. } => {
                use MachineKind::*;
                let kind = self.nodes.get(entity).and_then(|n| self.machine(n)).map(|m| m.kind);
                let clutch = self.nodes.get(entity).and_then(|n| c.transport(n.transport?));
                matches!(kind, Some(Extractor | Crafter | Generator | PowerStorage))
                    || clutch.is_some_and(|t| {
                        matches!(t.kind, TransportKind::Clutch | TransportKind::Pump | TransportKind::Lever)
                    })
            }
            // Only for showing: the two are never compared with it.
            SiteChange::Arrange { .. } => unreachable!("no run makes it"),
            // Limits of stores have a test of their own.
            SiteChange::SetStoreLimit { .. } => unreachable!("no run makes it"),
            SiteChange::SetStoreLabel { .. } | SiteChange::Drain { .. } => unreachable!("no run makes it"),
            // Ropes have a test of their own.
            SiteChange::Wire { .. } | SiteChange::SetSignal { .. } => unreachable!("no run makes it"),
            SiteChange::SetRank { entity, rank } => {
                let n = self.nodes.get(entity);
                let clutch = n.and_then(|n| c.transport(n.transport?)).is_some_and(|t| t.kind == TransportKind::Clutch);
                clutch && *rank <= 3 && n.is_some_and(|n| n.rank != *rank)
            }
            SiteChange::SetSpeed { entity, speed } => {
                let most = self.nodes.get(entity).and_then(|n| self.fastest(n));
                most.is_some_and(|most| (1..=most).contains(speed))
            }
            SiteChange::Split { entity, junction, kind, inlet, outlet, first, second, travel_first, travel_second } => {
                let (Some(b), Some(t)) = (self.belts.get(entity), c.transport(*kind)) else { return false };
                let port = |i: u8, flow| {
                    t.ports.get(usize::from(i)).is_some_and(|p| p.kind == PortKind::Belt && p.flow == flow)
                };
                use TransportKind::*;
                matches!(t.kind, Splitter | Merger | Sorter | Post)
                    && new(junction)
                    && new(first)
                    && new(second)
                    && junction != first
                    && junction != second
                    && first != second
                    && [travel_first, travel_second].iter().all(|x| (b.gap..=100_000).contains(x))
                    && port(*inlet, Flow::In)
                    && port(*outlet, Flow::Out)
            }
            SiteChange::Refit { entity, kind } => {
                let Some(n) = self.nodes.get(entity) else { return false };
                let (Some(m), Some(new), Some(d)) = (self.machine(n), c.machine(*kind), n.deposit) else {
                    return false;
                };
                let sides = |m: &Machine| m.ports.iter().map(|p| (p.kind, p.flow)).collect::<Vec<_>>();
                n.machine != Some(*kind)
                    && new.kind == MachineKind::Extractor
                    && sides(m) == sides(new)
                    && new.extracts.iter().any(|r| c.resource(*r).unwrap().item == d.item)
            }
            SiteChange::Upgrade { entity } => {
                let Some(n) = self.nodes.get(entity) else { return false };
                let Some(m) = self.machine(n) else { return false };
                n.tier < m.tiers.len() && (n.tier == 0 || n.part || m.tiers[n.tier - 1].key_part.is_none())
            }
            SiteChange::KeyPart { entity, inside } => {
                let Some(n) = self.nodes.get(entity) else { return false };
                let Some(m) = self.machine(n) else { return false };
                n.tier > 0 && m.tiers[n.tier - 1].key_part.is_some() && n.part != *inside
            }
            SiteChange::Craft { entity, craft, maker } => {
                let Some(n) = self.nodes.get(entity) else { return false };
                let ours =
                    |g: Craft| c.guild(g.guild).is_some_and(|r| n.machine.is_some_and(|m| r.machines.contains(&m)));
                let whose = craft.is_some() == maker.is_some();
                n.machine.is_some() && (n.craft, n.maker) != (*craft, *maker) && craft.is_none_or(ours) && whose
            }
            SiteChange::Learnt { maker, craft } => self.follow(*maker, *craft).next().is_some(),
            SiteChange::Refine { entity, lines } => {
                let Some(n) = self.nodes.get(entity) else { return false };
                let Some((id, m)) = n.machine.zip(self.machine(n)) else { return false };
                let points = c.refine_points(id, n.tier.min(m.tiers.len()) as u8);
                let useful = (0..REFINE_LINES).all(|l| lines.steps(l) == 0 || c.may_refine(id, l));
                points > 0 && useful && n.lines != *lines && lines.points() <= points + EXTRA_POINTS
            }
            SiteChange::Aid { entity, speed, force } => {
                let Some(n) = self.nodes.get(entity) else { return false };
                let takes = self.machine(n).is_some_and(|m| match m.kind {
                    MachineKind::Extractor | MachineKind::Crafter => true,
                    MachineKind::Generator => matches!(m.source, Some(Source::Water | Source::Wind | Source::Hand)),
                    _ => false,
                });
                takes && n.aid != Aid { speed: *speed, force: *force } && *speed <= 90 && *force <= 90
            }
            SiteChange::Flow { entity, percent } => {
                let Some(n) = self.nodes.get(entity) else { return false };
                let turned = self.machine(n).is_some_and(|m| matches!(m.source, Some(Source::Water | Source::Hand)));
                turned && n.water != *percent && *percent <= 200
            }
            SiteChange::Muffle { entity, on } => {
                let Some(n) = self.nodes.get(entity) else { return false };
                let works = self.machine(n).is_some_and(|m| m.loudness > 0 && m.kind != MachineKind::Storage);
                works && n.muffled != *on
            }
            SiteChange::SetPart { entity, slot, item } => {
                let Some(n) = self.nodes.get(entity) else { return false };
                let Some(m) = self.machine(n) else { return false };
                let slot = usize::from(*slot);
                let engine = MachineKind::Generator;
                if !(matches!(m.kind, MachineKind::Extractor | MachineKind::Crafter) || m.kind == engine)
                    || slot > 5
                    || n.parts[slot] == *item
                {
                    return false;
                }
                let missing = n.tier > 0 && !n.part && m.tiers[n.tier - 1].key_part.is_some();
                let tier = n.tier - usize::from(missing);
                item.is_none_or(|i| {
                    c.part(i).is_some_and(|p| {
                        usize::from(p.slot) == slot.min(3)
                            && p.fits.iter().any(|f| Some(f.0) == n.machine && usize::from(f.1) <= tier)
                    })
                })
            }
            SiteChange::ResetPin { entity } => {
                let Some(n) = self.nodes.get(entity) else { return false };
                let here = n.transport.is_some() || self.machine(n).unwrap().kind == MachineKind::Generator;
                here && self.joined(*entity).is_some_and(|net| net.iter().any(|e| self.nodes[e].broken))
            }
            SiteChange::BreakPin { entity } => {
                let holds = |e: &EntityId| {
                    let n = &self.nodes[e];
                    n.transport.is_some() || self.machine(n).unwrap().kind == MachineKind::Generator
                };
                let net = self.nodes.get(entity).and_then(|_| self.joined(*entity));
                net.is_some_and(|net| net.iter().any(holds) && net.iter().all(|e| !self.nodes[e].broken))
            }
            SiteChange::Online { team, online } => self.online.contains(team) != *online,
            SiteChange::SetFilter { entity, port, filter } => {
                let Some(t) = self.nodes.get(entity).and_then(|n| c.transport(n.transport?)) else { return false };
                let exit = t.ports.get(usize::from(*port)).is_some_and(|p| p.flow == Flow::Out);
                let fits = match filter {
                    Filter::Share { parts } => {
                        return t.kind == TransportKind::Splitter && exit && (1..=8).contains(parts)
                    }
                    Filter::Anything {} if t.kind == TransportKind::Splitter => return exit,
                    Filter::Items { items } => {
                        let known = |i: &ItemId| c.item(*i).is_some_and(|i| i.form == Form::Solid);
                        !items.is_empty() && items.len() <= t.rules_per_exit as usize && items.iter().all(known)
                    }
                    _ => true,
                };
                t.kind == TransportKind::Sorter && exit && fits
            }
            SiteChange::Take { entity, item, amount } => {
                if let Some(b) = self.belts.get(entity) {
                    let riding = b.items.iter().filter(|i| i.0 == *item).count() as u32;
                    return self.solid(*item) && (1..=riding).contains(amount);
                }
                let Some(n) = self.nodes.get(entity) else { return false };
                let have: u32 = [&n.parked, &n.output, &n.input].iter().map(|b| count(b, *item)).sum();
                let have = have + n.held.iter().filter(|h| **h == Some(*item)).count() as u32;
                self.solid(*item) && (1..=have).contains(amount)
            }
            SiteChange::Put { entity, item, amount } => {
                let Some(n) = self.nodes.get(entity) else { return false };
                let Some(m) = self.machine(n).filter(|_| self.solid(*item)) else { return false };
                let per = match m.kind {
                    MachineKind::Storage => return (1..=self.room(n, *item)).contains(amount),
                    MachineKind::Generator => m.fuels.iter().find(|f| f.item == *item).map(|_| 1),
                    _ => self.job(n).and_then(|j| j.0.iter().find(|i| i.0 == *item).map(|i| i.1)),
                };
                let limit = per.map_or(0, |per| self.stack(*item).max(2 * per) * self.buffer(n) / 100);
                let ready = n.feeds.iter().filter(|f| f.item == *item && f.part.is_some());
                let ready: u32 = ready.map(|f| self.stack(*item).saturating_sub(f.have)).sum();
                (1..=limit.saturating_sub(count(&n.input, *item)) + ready).contains(amount)
            }
            SiteChange::Beside { entity, others } => {
                let field = |e: &EntityId| {
                    let n = self.nodes.get(e).filter(|n| self.machine(n).is_some())?;
                    (self.is_bed(n) || self.machine(n).unwrap().id == "stock_pen").then_some(n)
                };
                let Some(own) = field(entity) else { return false };
                let distinct: BTreeSet<_> = others.iter().collect();
                !others.is_empty()
                    && distinct.len() == others.len()
                    && own.beside.len() + others.len() <= 8
                    && others.iter().all(|o| {
                        o != entity
                            && !own.beside.contains(o)
                            && field(o).is_some_and(|n| {
                                n.beside.len() < 8 && n.team == own.team && (self.is_bed(n) || self.is_bed(own))
                            })
                    })
            }
            SiteChange::Pour { entity, item, litres, out } => {
                let Some(n) = self.nodes.get(entity).filter(|n| self.is_tank(n)) else { return false };
                let m = self.machine(n).unwrap();
                let (have, there) = (count(&n.input, *item), self.stored(PortRef { entity: *entity, port: 0 }));
                let room = if *out { have } else { m.tank_l - have };
                m.slots > 0
                    && !self.solid(*item)
                    && (*out || there.is_none_or(|t| t == *item))
                    && (1..=room).contains(litres)
            }
        }
    }

    /// The content changes under a running factory. Belts stay as they were built.
    pub fn new_content(&mut self, content: &Content) {
        let works = |s: &Self| -> BTreeMap<EntityId, i64> {
            s.nodes.iter().filter_map(|(e, n)| Some((*e, s.job(n)?.2 * 1_000_000))).collect()
        };
        let before = works(self);
        self.content = content.clone();
        self.worked.clear();
        // Only for the eye, so no save has it.
        self.nodes.values_mut().for_each(|n| n.pumped = (0, false, None));
        for (e, mut n) in self.nodes.clone() {
            n.speed = n.speed.min(self.fastest(&n).unwrap_or(100));
            let Some(m) = self.machine(&n) else { continue };
            if n.tier > m.tiers.len() {
                (n.tier, n.part) = (m.tiers.len(), true);
            }
            n.part &= n.tier > 0 && m.tiers[n.tier - 1].key_part.is_some();
            if m.kind == MachineKind::Generator {
                let time = |i: ItemId| m.fuels.iter().find(|f| f.item == i).map(|f| i64::from(f.ticks) * 100);
                n.burning = n.burning.filter(|i| time(*i).is_some());
                n.left = n.burning.and_then(time).zip(n.left).map(|(all, left)| left.min(all));
                let needed = |i: ItemId| time(i).is_some() || m.needs.iter().any(|a| a.0 == i);
                let (keep, park): (Bag, Bag) = n.input.iter().partition(|(i, _)| needed(**i));
                n.input = keep;
                self.park(&mut n.parked, park);
            }
            if n.deposit.is_some() {
                // Other tiers, other pieces of a run.
                n.left = n.left.filter(|_| self.job(&n).is_some());
            }
            if let Some(r) = n.recipe {
                let r = content.recipe(r).unwrap();
                let known = |bag: &Bag, list: &Amounts| bag.keys().all(|i| list.iter().any(|a| a.0 == *i));
                if r.machines.contains(&n.machine.unwrap())
                    && known(&n.input, &r.inputs)
                    && known(&n.taken, &r.inputs)
                    && known(&n.output, &r.outputs)
                {
                } else {
                    let mut parked = n.parked.clone();
                    [n.input, n.taken, n.output].into_iter().for_each(|bag| self.park(&mut parked, bag));
                    n = Node {
                        machine: n.machine,
                        on: n.on,
                        speed: n.speed,
                        tier: n.tier,
                        part: n.part,
                        parts: n.parts,
                        runs: n.runs,
                        craft: n.craft,
                        maker: n.maker,
                        lines: n.lines,
                        extras: n.extras,
                        aid: n.aid,
                        water: n.water,
                        muffled: n.muffled,
                        bed: n.bed,
                        beside: n.beside,
                        feeds: n.feeds,
                        trays: n.trays,
                        heat: n.heat,
                        burnt_since: n.burnt_since,
                        net: n.net,
                        team: n.team,
                        strain: n.strain,
                        broken: n.broken,
                        parked,
                        ..Node::default()
                    };
                }
            }
            self.sort_feeds(&mut n);
            if let (Some(job), Some(old)) = (self.job(&n), before.get(&e)) {
                let work = job.2 * 1_000_000;
                n.total = if n.total == *old { work } else { n.total }.min(self.longest(&n, work));
                n.left = n.left.map(|l| l.min(n.total));
            }
            self.nodes.insert(e, n);
        }
    }

    /// Nobody could take liquids out, so they are lost.
    fn park(&mut self, parked: &mut Bag, bag: Bag) {
        for (i, c) in bag {
            if self.solid(i) {
                more(parked, i, c);
            } else {
                self.flow(i).used += u64::from(c);
            }
        }
    }

    /// How many pieces are parked, and how many runs go on with other amounts than now.
    pub fn leftovers(&self) -> (u64, u64) {
        let parked = self.nodes.values().flat_map(|n| n.parked.values()).map(|c| u64::from(*c)).sum();
        let old = |n: &&Node| !n.taken.is_empty() && self.job(n).is_some_and(|j| n.taken != j.0.into_iter().collect());
        (parked, self.nodes.values().filter(old).count() as u64)
    }

    pub fn change(&mut self, change: &SiteChange) -> Vec<Stack> {
        let out = self.change_only(change);
        // What had no network and gets none by this fills from its river at once.
        if let SiteChange::AddMachine { entity, .. }
        | SiteChange::SetSwitch { entity, .. }
        | SiteChange::Flow { entity, .. } = change
        {
            let shafts = self.shafts.values().map(|(a, b, _)| [a.entity, b.entity]);
            let lone = shafts.filter(|ends| ends.contains(entity)).all(|ends| ends.iter().any(|e| self.open(*e)));
            let n = &self.nodes[entity];
            if lone && n.net.is_none() {
                self.fill(*entity);
            }
        }
        out
    }

    fn change_only(&mut self, change: &SiteChange) -> Vec<Stack> {
        let new = Node { on: true, speed: 100, water: 100, ..Node::default() };
        let mut out = vec![];
        match change.clone() {
            SiteChange::AddMachine { entity, kind, deposit, team } => {
                self.nodes.insert(entity, Node { machine: Some(kind), deposit, team, ..new });
            }
            SiteChange::AddJunction { entity, kind, team } => {
                let t = self.content.transport(kind).unwrap();
                let exits =
                    if matches!(t.kind, TransportKind::Gearbox | TransportKind::Clutch) { 0 } else { outs(t).count() };
                let filters = if t.kind == TransportKind::Sorter { exits } else { 0 };
                let junction = Node {
                    // At first the exits come in order.
                    served: (0..exits as i64).map(|o| o - 100).collect(),
                    held: vec![None; exits],
                    post: t.kind == TransportKind::Post,
                    filters: vec![Filter::Anything {}; filters],
                    on: !matches!(t.kind, TransportKind::Sensor | TransportKind::Gate),
                    ..new
                };
                self.nodes.insert(entity, Node { transport: Some(kind), team, ..junction });
            }
            SiteChange::AddBelt { entity, kind, from, to, travel, gap } => {
                self.belts.insert(entity, Belt { kind, from, to, travel, gap, items: vec![] });
            }
            SiteChange::AddShaft { entity, kind, a, b } => {
                let junctions = [a, b].into_iter().filter_map(|p| self.nodes[&p.entity].transport);
                let all = junctions.chain([kind]).map(|t| self.content.transport(t).unwrap().max_power_w);
                let carries = all.filter(|w| *w > 0).min().unwrap().into();
                self.shafts.insert(entity, (a, b, carries));
                self.touched.extend([a.entity, b.entity]);
            }
            SiteChange::AddPipe { entity, kind, from, to, heights } => {
                self.pipes.insert(entity, (from, to, heights));
                self.rates.insert(entity, self.content.transport(kind).unwrap().litres_per_min / 60);
            }
            SiteChange::Relay { entity, new, kind, travel, gap } => {
                let mut b = self.belts.remove(&entity).unwrap();
                let mut most = travel;
                let count = b.items.len();
                for (n, item) in b.items.iter_mut().enumerate() {
                    let scaled = u64::from(item.1) * u64::from(travel) / u64::from(b.travel);
                    let least = (count - 1 - n) as u32 * gap;
                    // Nothing has travelled for longer than the world is old.
                    item.1 = (scaled as u32).max(least).min(most).min(self.now as u32);
                    most = item.1.saturating_sub(gap);
                }
                (b.kind, b.travel, b.gap) = (kind, travel, gap);
                self.belts.insert(new, b);
            }
            SiteChange::Remove { entity } => {
                out = self.empty(entity);
                self.pipes.remove(&entity);
                self.nodes.remove(&entity);
                self.nodes.values_mut().for_each(|n| _ = n.beside.remove(&entity));
                self.belts.remove(&entity);
                if let Some((a, b, _)) = self.shafts.remove(&entity) {
                    self.touched.extend([a.entity, b.entity]);
                    for e in [a.entity, b.entity] {
                        if self.joined(e).is_none() {
                            let n = self.nodes.get_mut(&e).unwrap();
                            (n.strain, n.broken) = (0, false);
                        }
                    }
                }
            }
            SiteChange::SetRecipe { entity, recipe } => {
                self.worked.remove(&entity);
                out = self.empty(entity);
                let n = self.nodes.get_mut(&entity).unwrap();
                *n = Node {
                    recipe,
                    runs: 0,
                    extras: 0,
                    input: Bag::new(),
                    output: Bag::new(),
                    taken: Bag::new(),
                    parked: Bag::new(),
                    left: None,
                    blocked: false,
                    feeds: vec![],
                    trays: 0,
                    heat: 0,
                    ..n.clone()
                };
                self.refit(entity);
            }
            // A clutch that is so already stays as it is.
            SiteChange::SetSwitch { entity, on }
                if self.nodes[&entity].on == on
                    && self.nodes[&entity].transport.is_some()
                    && !self.is_pump(&self.nodes[&entity]) => {}
            SiteChange::SetSwitch { entity, on } => {
                // What hung on it has to be weighed again, and what hangs on it now.
                self.touched.extend(self.joined(entity).into_iter().flatten());
                self.nodes.get_mut(&entity).unwrap().on = on;
                if self.open(entity) {
                    let n = self.nodes.get_mut(&entity).unwrap();
                    (n.strain, n.broken) = (0, false);
                }
                self.touched.insert(entity);
            }
            // Only for showing: the two are never compared with it.
            SiteChange::Arrange { .. } => unreachable!("no run makes it"),
            // Limits of stores have a test of their own.
            SiteChange::SetStoreLimit { .. } => unreachable!("no run makes it"),
            SiteChange::SetStoreLabel { .. } | SiteChange::Drain { .. } => unreachable!("no run makes it"),
            // Ropes have a test of their own.
            SiteChange::Wire { .. } | SiteChange::SetSignal { .. } => unreachable!("no run makes it"),
            SiteChange::SetRank { entity, rank } => {
                self.nodes.get_mut(&entity).unwrap().rank = rank;
                self.touched.insert(entity);
            }
            SiteChange::SetSpeed { entity, speed } => self.nodes.get_mut(&entity).unwrap().speed = speed,
            SiteChange::Split { entity, junction, kind, inlet, outlet, first, second, travel_first, travel_second } => {
                let old = self.belts.remove(&entity).unwrap();
                let team = self.nodes[&old.from.entity].team;
                self.change(&SiteChange::AddJunction { entity: junction, kind, team });
                let cut = old.travel.saturating_sub(travel_second);
                let (ahead, behind): (Vec<_>, Vec<_>) = old.items.iter().copied().partition(|i| i.1 >= cut);
                let ahead: Vec<_> = ahead.into_iter().map(|(i, p)| (i, p - cut)).collect();
                for (id, from, to, travel, goods) in [
                    (second, PortRef { entity: junction, port: outlet }, old.to, travel_second, ahead),
                    (first, old.from, PortRef { entity: junction, port: inlet }, travel_first, behind),
                ] {
                    let mut most = Some(travel);
                    let mut items = vec![];
                    for (item, p) in goods {
                        match most {
                            Some(room) => {
                                let p = p.min(room).min(self.now as u32);
                                items.push((item, p));
                                most = p.checked_sub(old.gap);
                            }
                            None => out.push(Stack { item, amount: 1 }),
                        }
                    }
                    self.belts.insert(id, Belt { kind: old.kind, from, to, travel, gap: old.gap, items });
                }
            }
            SiteChange::Refit { entity, kind } => {
                self.worked.remove(&entity);
                let mut n = self.nodes[&entity].clone();
                (n.machine, n.tier, n.part, n.runs, n.left, n.blocked) = (Some(kind), 0, false, 0, None, false);
                n.muffled = false;
                for (slot, item) in n.parts.iter_mut().enumerate() {
                    let stays = item.and_then(|i| self.content.part(i)).is_some_and(|p| {
                        usize::from(p.slot) == slot.min(3) && p.fits.iter().any(|f| f.0 == kind && f.1 == 0)
                    });
                    if !stays {
                        *item = None;
                    }
                }
                let (_, outputs, ticks, _, _) = self.job(&n).unwrap();
                for (item, have) in std::mem::take(&mut n.output) {
                    let per = outputs.iter().find(|o| o.0 == item).unwrap().1;
                    let kept = have.min(self.limit(&n, (item, per), ticks));
                    n.output.insert(item, kept);
                    if have > kept {
                        out.push(Stack { item, amount: have - kept });
                    }
                }
                self.nodes.insert(entity, n);
                self.refit(entity);
            }
            SiteChange::Upgrade { entity } => {
                let mut n = self.nodes[&entity].clone();
                (n.tier, n.part) = (n.tier + 1, false);
                self.nodes.insert(entity, n);
                self.refit(entity);
            }
            SiteChange::KeyPart { entity, inside } => {
                self.nodes.get_mut(&entity).unwrap().part = inside;
                self.refit(entity);
            }
            SiteChange::Craft { entity, craft, maker } => {
                let n = self.nodes.get_mut(&entity).unwrap();
                (n.craft, n.maker, n.runs, n.extras) = (craft, maker, 0, 0);
                self.refit(entity);
            }
            SiteChange::Learnt { maker, craft } => {
                for (entity, craft) in self.follow(maker, craft).collect::<Vec<_>>() {
                    let n = self.nodes.get_mut(&entity).unwrap();
                    (n.craft, n.runs, n.extras) = (Some(craft), 0, 0);
                    self.refit(entity);
                }
            }
            SiteChange::Refine { entity, lines } => {
                self.nodes.get_mut(&entity).unwrap().lines = lines;
                self.refit(entity);
            }
            SiteChange::Flow { entity, percent } => {
                self.nodes.get_mut(&entity).unwrap().water = percent;
                // Its force has changed.
                self.touched.insert(entity);
            }
            SiteChange::Aid { entity, speed, force } => {
                self.nodes.get_mut(&entity).unwrap().aid = Aid { speed, force };
                self.refit(entity);
            }
            SiteChange::Muffle { entity, on } => {
                self.nodes.get_mut(&entity).unwrap().muffled = on;
                self.refit(entity);
            }
            SiteChange::SetPart { entity, slot, item } => {
                let n = self.nodes.get_mut(&entity).unwrap();
                (n.parts[usize::from(slot)], n.runs) = (item, 0);
                self.refit(entity);
            }
            SiteChange::ResetPin { entity } => {
                for e in self.joined(entity).unwrap() {
                    let n = self.nodes.get_mut(&e).unwrap();
                    (n.strain, n.broken) = (0, false);
                }
                self.touched.insert(entity);
            }
            SiteChange::BreakPin { entity } => {
                for e in self.joined(entity).unwrap() {
                    let n = self.nodes.get_mut(&e).unwrap();
                    (n.strain, n.broken) = (0, true);
                }
                self.touched.insert(entity);
            }
            SiteChange::SetFilter { entity, port, filter } => {
                let n = self.nodes.get_mut(&entity).unwrap();
                let t = self.content.transport(n.transport.unwrap()).unwrap();
                n.filters.resize(outs(t).count(), Filter::Anything {});
                n.filters[outs(t).position(|p| p == port).unwrap()] = filter;
                n.given.clear();
                if t.kind == TransportKind::Splitter && n.filters.iter().all(|f| *f == Filter::Anything {}) {
                    n.filters.clear();
                }
            }
            SiteChange::Online { team, online: true } => drop(self.online.insert(team)),
            SiteChange::Online { team, online: false } => drop(self.online.remove(&team)),
            SiteChange::Take { entity, item, amount } if self.belts.contains_key(&entity) => {
                let mut left = amount;
                self.belts.get_mut(&entity).unwrap().items.retain(|i| {
                    let goes = i.0 == item && left > 0;
                    left -= u32::from(goes);
                    !goes
                });
                out = vec![Stack { item, amount }];
            }
            SiteChange::Take { entity, item, amount } => {
                let n = self.nodes.get_mut(&entity).unwrap();
                let mut left = amount;
                for bag in [&mut n.parked, &mut n.output, &mut n.input] {
                    let here = left.min(count(bag, item));
                    if here > 0 {
                        less(bag, item, here);
                    }
                    left -= here;
                }
                for f in n.feeds.iter_mut().filter(|f| f.item == item) {
                    let here = left.min(f.have);
                    (f.have, left) = (f.have - here, left - here);
                }
                for held in n.held.iter_mut().filter(|h| **h == Some(item)).take(left as usize) {
                    *held = None;
                    left -= 1;
                }
                assert_eq!(left, 0);
                out = vec![Stack { item, amount }];
            }
            SiteChange::Put { entity, item, amount } => {
                let mut n = self.nodes[&entity].clone();
                let own = self.job(&n).and_then(|j| j.0.iter().find(|i| i.0 == item).copied());
                let mut left = amount;
                if self.machine(&n).is_some_and(|m| m.kind == MachineKind::Crafter || m.kind == MachineKind::Extractor)
                {
                    let room = own.map_or(0, |o| self.limit(&n, o, i64::MAX).saturating_sub(count(&n.input, item)));
                    let here = left.min(room);
                    more(&mut n.input, item, here);
                    left -= here;
                    for f in n.feeds.iter_mut().filter(|f| f.item == item && f.part.is_some()) {
                        let here = left.min(self.stack(item).saturating_sub(f.have));
                        (f.have, left) = (f.have + here, left - here);
                    }
                }
                more(&mut n.input, item, left);
                self.nodes.insert(entity, n);
                self.flow(item).put += u64::from(amount);
            }
            SiteChange::Beside { entity, others } => {
                for other in others {
                    self.nodes.get_mut(&entity).unwrap().beside.insert(other);
                    self.nodes.get_mut(&other).unwrap().beside.insert(entity);
                }
            }
            SiteChange::Pour { entity, item, litres, out } => {
                let tank = &mut self.nodes.get_mut(&entity).unwrap().input;
                if out {
                    less(tank, item, litres);
                    self.flow(item).taken += u64::from(litres);
                } else {
                    more(tank, item, litres);
                    self.flow(item).put += u64::from(litres);
                }
            }
        }
        for s in &out {
            self.flow(s.item).taken += u64::from(s.amount);
        }
        out
    }

    /// What a player gets out of it. Liquids are lost.
    fn empty(&mut self, entity: EntityId) -> Vec<Stack> {
        for s in self.everything(entity).into_iter().filter(|s| !self.solid(s.item)).collect::<Vec<_>>() {
            self.flow(s.item).used += u64::from(s.amount);
        }
        self.contents(entity)
    }

    pub fn contents(&self, entity: EntityId) -> Vec<Stack> {
        self.everything(entity).into_iter().filter(|s| self.solid(s.item)).collect()
    }

    fn everything(&self, entity: EntityId) -> Vec<Stack> {
        let mut bag = Bag::new();
        if let Some(b) = self.belts.get(&entity) {
            b.items.iter().for_each(|(i, _)| more(&mut bag, *i, 1));
        }
        if let Some(n) = self.nodes.get(&entity) {
            let all = n.input.iter().chain(&n.output).chain(&n.parked).chain(&n.taken);
            all.for_each(|(i, c)| more(&mut bag, *i, *c));
            n.feeds.iter().for_each(|f| more(&mut bag, f.item, f.have));
            n.held.iter().flatten().for_each(|i| more(&mut bag, *i, 1));
        }
        bag.into_iter().map(|(item, amount)| Stack { item, amount }).collect()
    }

    pub fn belt_items(&self, entity: EntityId) -> Vec<(ItemId, u32)> {
        self.belts.get(&entity).map_or(vec![], |b| b.items.clone())
    }

    pub fn entities(&self) -> Vec<EntityId> {
        let lines = self.shafts.keys().chain(self.pipes.keys());
        self.nodes.keys().chain(self.belts.keys()).chain(lines).copied().collect()
    }

    /// Is this an engine that needs more than its fuel?
    pub fn needs_more(&self, entity: EntityId) -> bool {
        self.nodes.get(&entity).and_then(|n| self.machine(n)).is_some_and(|m| !m.needs.is_empty())
    }

    pub fn view(&self, entity: EntityId) -> Option<View> {
        let n = self.nodes.get(&entity)?;
        let mut bag = n.input.clone();
        n.output.iter().chain(&n.parked).for_each(|(i, c)| more(&mut bag, *i, *c));
        n.feeds.iter().for_each(|f| more(&mut bag, f.item, f.have));
        n.held.iter().flatten().for_each(|i| more(&mut bag, *i, 1));
        let transport = n.transport.and_then(|t| self.content.transport(t));
        let job = self.job(n);
        let all = match (&job, n.burning) {
            (Some(_), _) => n.total.max(1),
            (None, Some(item)) => {
                i64::from(self.machine(n).unwrap().fuels.iter().find(|f| f.item == item).unwrap().ticks) * 100
            }
            _ => 1,
        };
        let full = self.store(n).map(|(.., most)| (n.charge * 1000 / most) as u16);
        let progress = if full.is_some() {
            full
        } else if n.blocked {
            Some(1000)
        } else {
            n.left.map(|l| ((all - l) * 1000 / all) as u16)
        };
        let own = transport.map_or(0, |t| t.power_w);
        let watts = job.as_ref().map_or(self.machine(n).map_or(own, |m| self.watts(n, m, m.power_w)), |j| j.4);
        let power_pct = if watts == 0 { 100 } else { n.net.map_or(0, |x| x.0) };
        let last = self.machine(n).and_then(|m| m.tiers.get(n.tier.checked_sub(1)?));
        let (state, about) = match self.stuck(entity, n) {
            Some(item) => (State::NoExit, Some(item)),
            None => self.state(n, power_pct),
        };
        Some(View {
            pattern: vec![],
            bed: self.is_bed(n).then(|| {
                let crop = self.crop(n.recipe, self.now);
                let place = |up: bool| crop?.1.iter().position(|d| if up { *d > 0 } else { *d < 0 }).map(|i| i as u8);
                let line = crop.and_then(|c| n.bed.lines.get(&c.0)).copied().unwrap_or_default();
                let beds = n.beside.iter().filter(|b| self.is_bed(&self.nodes[b])).count();
                BedView {
                    soil: n.bed.soil.map(|s| (s + 500) as u16),
                    pace: self.grows(n),
                    draws: place(false),
                    gives: place(true),
                    line: Line { bounty: line.0 as u8, hardy: line.1 as u8 },
                    beds: beds as u8,
                    pens: (n.beside.len() - beds) as u8,
                }
            }),
            warm_pct: self.machine(n).and_then(|m| m.warms).map(|w| (n.heat * 100 / w.ticks) as u8),
            hungry: self.hungry(n),
            tier: n.tier as u8,
            tiers: self.machine(n).map_or(0, |m| m.tiers.len() as u8),
            key_part: last.and_then(|t| t.key_part),
            part_missing: !n.part && last.is_some_and(|t| t.key_part.is_some()),
            recipe: n.recipe,
            on: n.on,
            rank: n.rank,
            inside: bag.into_iter().map(|(item, amount)| Stack { item, amount }).collect(),
            progress,
            power_pct,
            speed: n.speed,
            parts: n.parts,
            craft: n.craft,
            lines: n.lines,
            aid: n.aid,
            muffled: n.muffled,
            fastest: self.fastest(n),
            watts,
            state,
            about,
            filters: transport.map_or(vec![], |t| outs(t).zip(n.filters.iter().cloned()).collect()),
            most_items: transport.map_or(0, |t| t.rules_per_exit),
        })
    }

    /// How much of the last minute it has worked, with what has begun of the next 10 seconds.
    pub fn worked(&self, entity: EntityId) -> Option<u8> {
        // A machine that a new content left without its work has no share of it any more.
        self.job(self.nodes.get(&entity)?)?;
        let all = self.worked.get(&entity)?;
        let recent = &all[all.len().saturating_sub(1200 + self.now as usize % 200)..];
        Some((recent.iter().filter(|w| **w).count() * 100 / recent.len()) as u8)
    }

    pub fn power(&self, entity: EntityId) -> Option<Power> {
        let mut sum = Power::default();
        for e in self.joined(entity)? {
            let (n, watts) = (&self.nodes[&e], u64::from(self.view(e).unwrap().watts));
            if self.is_pump(n) {
                (sum.most, sum.demand) = (sum.most + watts, sum.demand + if n.on { watts } else { 0 });
            }
            let Some(m) = self.machine(n) else { continue };
            match m.kind {
                MachineKind::Crafter | MachineKind::Extractor => {
                    sum.most += watts;
                    sum.demand += if n.on && n.left.is_some() { watts } else { 0 };
                }
                MachineKind::PowerStorage => sum.supply += (self.store(n).unwrap().2 - n.flow).max(0) as u64,
                MachineKind::Storage if m.slots > 0 => {
                    sum.most += u64::from(m.power_w);
                    sum.demand += if n.on { u64::from(m.power_w) } else { 0 };
                }
                MachineKind::Generator if n.on && self.has_fuel(n, m) => {
                    sum.supply += self.gives(n, m);
                }
                _ => {}
            }
        }
        Some(sum)
    }

    /// Nothing but another filter or another belt helps.
    fn stuck(&self, entity: EntityId, n: &Node) -> Option<ItemId> {
        if n.filters.is_empty() {
            return None;
        }
        let outs = self.sides(entity, Flow::Out);
        let open: Vec<usize> = (0..outs.len()).filter(|o| outs[*o].is_some()).collect();
        let first = self.sides(entity, Flow::In).into_iter().filter_map(|b| self.arrived(b));
        first.into_iter().find(|item| Self::exit(n, *item, &open, &[]).is_none())
    }

    /// What it does, and the product it is about.
    fn state(&self, n: &Node, power_pct: u8) -> (State, Option<ItemId>) {
        let rests = if n.broken { State::PinBroken } else { State::Rests };
        if self.is_pump(n) {
            let (litres, waits, item) = n.pumped;
            return match power_pct {
                _ if !n.on => (State::SwitchedOff, None),
                _ if n.broken => (State::PinBroken, None),
                _ if n.net.is_none() => (State::NotConnected, None),
                0 => (State::NoPower, None),
                pct if litres > 0 => (if pct == 100 { State::Runs } else { State::Slowed }, None),
                _ if waits => (State::OutputFull, item),
                _ => (State::WaitsForInput, None),
            };
        }
        let Some(m) = self.machine(n) else {
            let kind = n.transport.map(|t| self.content.transport(t).unwrap().kind);
            let clutch = kind.is_some_and(|k| k == TransportKind::Clutch || k.is_signal());
            return (if clutch && !n.on { State::SwitchedOff } else { rests }, None);
        };
        let busy = n.left.is_some() || n.blocked;
        let plain = match m.kind {
            MachineKind::Crafter | MachineKind::Extractor => {
                if !n.on {
                    return (State::SwitchedOff, None);
                }
                let Some((inputs, outputs, ticks, rate, watts)) = self.job(n) else { return (State::NoRecipe, None) };
                let full = (0..outputs.len()).find(|i| !self.room_for(n, &outputs, quickest(m, ticks, rate), *i));
                let full = full.map(|i| &outputs[i]).filter(|_| n.blocked);
                let lacks = inputs.iter().find(|(i, per)| count(&n.input, *i) < *per).filter(|_| !busy);
                if let Some(o) = full {
                    return (State::OutputFull, Some(o.0));
                } else if n.broken && watts > 0 {
                    State::PinBroken
                } else if watts > 0 && n.net.is_none() {
                    State::NotConnected
                } else if power_pct == 0 {
                    State::NoPower
                } else if let Some(i) = lacks {
                    return (State::WaitsForInput, Some(i.0));
                } else if power_pct < 100 {
                    State::Slowed
                } else {
                    State::Runs
                }
            }
            MachineKind::PowerStorage if !n.on => State::SwitchedOff,
            MachineKind::PowerStorage if n.broken => State::PinBroken,
            MachineKind::PowerStorage if n.flow != 0 || self.store(n).unwrap().2 > n.flow => State::Runs,
            MachineKind::Generator if !n.on => State::SwitchedOff,
            MachineKind::Generator if n.broken => State::PinBroken,
            MachineKind::Generator if m.fuels.is_empty() => State::Runs,
            MachineKind::Generator if !busy && !m.fuels.iter().any(|f| count(&n.input, f.item) > 0) => State::NoFuel,
            MachineKind::Generator if !busy && self.next_fuel(m, n).is_none() => State::WaitsForInput,
            MachineKind::Generator if n.net.is_some_and(|x| x.1) && (n.fire > 0 || m.source != Some(Source::Fuel)) => {
                State::Runs
            }
            _ => rests,
        };
        (plain, None)
    }
}

fn carried_gap(c: &Content, kind: &ff_content::Transport, gap: u32) -> bool {
    let carters = c.guild(ff_api::Guild::Carters {});
    let marks = || (0..1024).filter_map(Marks::from_number);
    kind.gap_ticks == gap || carters.is_some_and(|g| marks().any(|m| g.belt_gap(m, kind.gap_ticks) == gap))
}
