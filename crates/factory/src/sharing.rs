//! One second of liquid in all that hangs together, also through pumps.
//!
//! Mains that pumps join are one body, and a body carries one liquid. A pump holds nothing:
//! within the second in which it lifts something, that comes from whoever has it and goes to
//! whoever can use it. So no pump ever takes what nobody behind it wants, and what a
//! by-product is stays known however many pumps it goes through.
//!
//! - Whoever gives pushes the liquid up to its reach: `pipe_push_cm` above its opening. What
//!   runs into a mine stands below the opening instead.
//! - A pump sucks from `pump_suck_cm` below itself and brings what it gets up to `lift_mm`
//!   above itself, both by as much as it gets of its force. Liquid that stands higher anyway
//!   runs through it, only one way. A second lets no more through than the pump can lift.
//! - Everybody serves whoever lies no higher than their reach. Who reaches least goes first,
//!   and the lowest takers get it first; what lies equally high shares by need. So the weak
//!   find somebody whom they can reach, and nobody waits for a height that others reach.
//! - Tanks on one main stand equally high where each reaches the next; higher ones run down
//!   into lower ones, and pumps carry on what no machine takes from tank to tank.

use crate::flow::{Stocks, Tree};
use crate::node::{Tank, What};
use crate::site::Site;
use ff_api::PortRef;
use ff_content::ItemId;
use std::collections::BTreeMap;

/// Higher than anything, and no way at all. Heights are millimetres.
const TOP: i64 = i64::MAX / 4;
const NOWHERE: i64 = i64::MIN / 4;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Tank,
    In,
    /// Of `of` openings for liquids that go out, this is number `slot`.
    Out {
        slot: usize,
        of: usize,
    },
}

/// A machine's opening or a whole tank.
#[derive(Clone, Copy)]
pub struct Member {
    pub node: u32,
    pub role: Role,
    /// The place of its main in the body.
    pub zone: usize,
    /// Of its opening, or the lowest one of a tank.
    pub high: i64,
    /// So far below the opening its liquid stands: of what runs into a mine.
    pub deep: Option<i64>,
}

/// A pump between two mains of a body.
#[derive(Clone, Copy)]
pub struct Link {
    pub node: u32,
    pub from: usize,
    pub to: usize,
    pub high: i64,
}

/// Mains that hang together through pumps, in the order of their first openings.
#[derive(Clone)]
pub struct Body {
    pub mains: Vec<u32>,
    pub first: PortRef,
    /// In the order of openings.
    pub members: Vec<Member>,
    pub pumps: Vec<Link>,
    /// Of each main its pipes, and what stands at the places of the tree.
    pub pipes: Vec<(Tree, Vec<End>)>,
}

/// What stands at one end of a pipe: a place in the members or in the pumps.
#[derive(Clone, Copy)]
pub enum End {
    Member(usize),
    Inlet(usize),
    Outlet(usize),
}

/// What moves in one second: what each member gets, gives of by-products and from the ground,
/// how full each tank is afterwards, and what each pump lifts.
struct Moves {
    given: Vec<u64>,
    waste: Vec<u64>,
    fresh: Vec<u64>,
    level: Vec<u64>,
    lifted: Vec<u64>,
}

/// Heights from the content. Without a number height doesn't matter.
#[derive(Clone, Copy)]
pub struct Push {
    pub push: Option<i64>,
    pub suck: i64,
}

/// A pump in this second.
struct Way {
    from: usize,
    to: usize,
    /// It passes on what gets as high as this,
    needs: i64,
    /// and brings it at least up to here.
    gives: i64,
    left: u64,
    passed: u64,
}

/// Those who take, in one main at one height.
struct Tier {
    high: i64,
    room: u64,
    got: u64,
}

/// Of each main its tiers from the lowest up. Those before `next` have no room any more.
struct Takers {
    tiers: Vec<Vec<Tier>>,
    next: Vec<usize>,
    room: u64,
}

/// Those who give, in one main with one reach.
struct Source {
    zone: usize,
    reach: i64,
    left: u64,
    used: u64,
}

/// Tanks of one main in which the liquid stands equally high.
struct Basin {
    zone: usize,
    low: i64,
    reach: i64,
    level: u64,
    size: u64,
    /// Places in the list of members.
    tanks: Vec<usize>,
    /// So full springs and other tanks may make it.
    most: u64,
}

/// Shares out `total` by weight, in whole numbers. What is left over goes to the first ones.
/// Nobody gets more than their weight as long as `total` is not above the sum.
pub fn split(total: u64, weights: &[u64]) -> Vec<u64> {
    let all = weights.iter().map(|w| u128::from(*w)).sum::<u128>().max(1);
    let share = |w: &u64| (u128::from(total) * u128::from(*w) / all) as u64;
    let mut parts: Vec<u64> = weights.iter().map(share).collect();
    let mut left = total - parts.iter().sum::<u64>();
    for (part, _) in parts.iter_mut().zip(weights).filter(|(_, w)| **w > 0) {
        if left == 0 {
            break;
        }
        *part += 1;
        left -= 1;
    }
    parts
}

impl Takers {
    fn new(zones: usize, list: impl Iterator<Item = (usize, i64, u64)>) -> Self {
        let mut all: BTreeMap<(usize, i64), u64> = BTreeMap::new();
        list.for_each(|(zone, high, room)| *all.entry((zone, high)).or_default() += room);
        let mut tiers: Vec<Vec<Tier>> = (0..zones).map(|_| vec![]).collect();
        let room = all.values().sum();
        all.into_iter().for_each(|((zone, high), room)| tiers[zone].push(Tier { high, room, got: 0 }));
        Self { tiers, next: vec![0; zones], room }
    }

    fn open(&mut self, zone: usize, reach: i64) -> Option<&mut Tier> {
        let (tiers, next) = (&mut self.tiers[zone], &mut self.next[zone]);
        while tiers.get(*next).is_some_and(|t| t.room == 0) {
            *next += 1;
        }
        tiers.get_mut(*next).filter(|t| t.high <= reach)
    }

    fn give(&mut self, zone: usize, reach: i64, amount: u64) -> u64 {
        let mut left = amount;
        while left > 0 {
            let Some(tier) = self.open(zone, reach) else { break };
            let n = left.min(tier.room);
            (tier.room, tier.got) = (tier.room - n, tier.got + n);
            left -= n;
        }
        self.room -= amount - left;
        amount - left
    }

    /// Sets the room of one tier anew, which may have been full.
    fn set_room(&mut self, zone: usize, high: i64, room: u64) {
        let Ok(i) = self.tiers[zone].binary_search_by_key(&high, |t| t.high) else { return };
        let old = std::mem::replace(&mut self.tiers[zone][i].room, room);
        self.room = self.room - old + room;
        self.next[zone] = self.next[zone].min(i);
    }

    /// What those at this height have got.
    fn got(&self, zone: usize, high: i64) -> u64 {
        let tiers = &self.tiers[zone];
        tiers.binary_search_by_key(&high, |t| t.high).map_or(0, |i| tiers[i].got)
    }
}

/// The pumps of a body and what went through each main.
struct Ways {
    all: Vec<Way>,
    /// Of each main, the pumps that suck from it.
    out: Vec<Vec<usize>>,
    moved: Vec<u64>,
}

/// A main that was reached: which, how high the liquid gets there, and the way and the place in
/// the list of those found that it came from.
type Found = (usize, i64, Option<(usize, usize)>);

impl Ways {
    /// How high liquid gets behind a pump, if it gets through.
    fn through(way: &Way, reach: i64) -> Option<i64> {
        (reach >= way.needs).then(|| reach.max(way.gives))
    }

    /// Of each main, how high the liquid gets there if it gets so high in some of them.
    fn climb(&self, mut best: Vec<i64>) -> Vec<i64> {
        let mut todo: Vec<usize> = (0..best.len()).filter(|z| best[*z] > NOWHERE).collect();
        while let Some(zone) = todo.pop() {
            // A pump that has done all it can lets nothing more get there.
            for way in self.out[zone].iter().map(|w| &self.all[*w]).filter(|w| w.left > 0) {
                if let Some(reach) = Self::through(way, best[zone]).filter(|r| *r > best[way.to]) {
                    best[way.to] = reach;
                    todo.push(way.to);
                }
            }
        }
        best
    }

    /// How much gets through all of these pumps, one of which may be among them twice.
    fn most(&self, mut through: Vec<usize>, amount: u64) -> u64 {
        through.sort_unstable();
        through.chunk_by(|a, b| a == b).map(|same| self.all[same[0]].left / same.len() as u64).fold(amount, u64::min)
    }

    /// Gives up to `amount` from one main to whoever lacks it, first in the same main, then
    /// through as few pumps as possible. Gives back how much of it found somebody.
    /// From which mains is there a way to somebody with room? Heights are not looked at, so
    /// this may be too many, and it never gets more as liquid is shared out.
    fn useful(&self, takers: &Takers) -> Vec<bool> {
        let mut back: Vec<Vec<usize>> = vec![vec![]; self.out.len()];
        for (from, ways) in self.out.iter().enumerate() {
            ways.iter().filter(|w| self.all[**w].left > 0).for_each(|w| back[self.all[*w].to].push(from));
        }
        let mut useful: Vec<bool> = takers.tiers.iter().map(|t| t.iter().any(|t| t.room > 0)).collect();
        let mut todo: Vec<usize> = (0..useful.len()).filter(|z| useful[*z]).collect();
        while let Some(zone) = todo.pop() {
            for &from in &back[zone] {
                if !std::mem::replace(&mut useful[from], true) {
                    todo.push(from);
                }
            }
        }
        useful
    }

    fn pour(&mut self, zone: usize, reach: i64, amount: u64, takers: &mut Takers, useful: &[bool]) -> u64 {
        if !useful[zone] {
            return 0;
        }
        let mut left = amount;
        loop {
            let mut found: Vec<Found> = vec![(zone, reach, None)];
            let mut best: BTreeMap<usize, i64> = BTreeMap::from([(zone, reach)]);
            let (mut at, mut again) = (0, false);
            while at < found.len() && left > 0 && takers.room > 0 {
                let (here, reach, _) = found[at];
                let back = |found: &[Found], at: usize| found[at].2;
                // The way back is long, so it is only walked when somebody here takes.
                let n = if takers.open(here, reach).is_some() {
                    // A way round can lead through one pump twice, which then carries it twice.
                    let (mut through, mut step) = (vec![], at);
                    while let Some((way, before)) = back(&found, step) {
                        through.push(way);
                        step = before;
                    }
                    takers.give(here, reach, self.most(through, left))
                } else {
                    0
                };
                if n > 0 {
                    left -= n;
                    self.moved[here] += n;
                    let mut step = at;
                    while let Some((way, before)) = back(&found, step) {
                        let w = &mut self.all[way];
                        (w.left, w.passed) = (w.left - n, w.passed + n);
                        again |= w.left == 0;
                        self.moved[found[before].0] += n;
                        step = before;
                    }
                }
                // A pump on the way has done all it can. Perhaps there is another way.
                if again {
                    break;
                }
                for &w in &self.out[here] {
                    let way = &self.all[w];
                    if way.left == 0 || !useful[way.to] {
                        continue;
                    }
                    let known = best.get(&way.to).copied().unwrap_or(NOWHERE);
                    if let Some(reach) = Self::through(way, reach).filter(|r| *r > known) {
                        best.insert(way.to, reach);
                        found.push((way.to, reach, Some((w, at))));
                    }
                }
                at += 1;
            }
            if !again || left == 0 {
                return amount - left;
            }
        }
    }

    /// Lets every source give what it still has, those with the least reach first.
    fn drain(&mut self, sources: &mut [Source], takers: &mut Takers) {
        let useful = self.useful(takers);
        for s in sources.iter_mut().filter(|s| s.left > 0) {
            if takers.room == 0 {
                break;
            }
            let n = self.pour(s.zone, s.reach, s.left, takers, &useful);
            (s.left, s.used) = (s.left - n, s.used + n);
        }
    }
}

/// Adds up who has the same reach, in the order in which they give.
fn sources(list: &[(usize, i64, u64)]) -> Vec<Source> {
    let mut all: BTreeMap<(i64, usize), u64> = BTreeMap::new();
    list.iter().filter(|s| s.2 > 0).for_each(|(zone, reach, n)| *all.entry((*reach, *zone)).or_default() += n);
    all.into_iter().map(|((reach, zone), left)| Source { zone, reach, left, used: 0 }).collect()
}

/// What each of `list` takes or gives of what those with the same key do together.
fn each<K: Ord + Copy>(list: &[(K, u64)], total: impl Fn(K) -> u64) -> Vec<u64> {
    let mut groups: BTreeMap<K, (Vec<usize>, Vec<u64>)> = BTreeMap::new();
    for (i, (key, weight)) in list.iter().enumerate().filter(|(_, l)| l.1 > 0) {
        let group = groups.entry(*key).or_default();
        group.0.push(i);
        group.1.push(*weight);
    }
    let mut parts = vec![0; list.len()];
    for (key, (places, weights)) in groups {
        places.into_iter().zip(split(total(key), &weights)).for_each(|(i, n)| parts[i] = n);
    }
    parts
}

impl Site {
    fn tank_of(&self, m: &Member) -> Option<&Tank> {
        self.nodes[m.node].what.tank().filter(|_| m.role == Role::Tank)
    }

    fn ways(&self, body: &Body, push: Push, always: bool) -> Ways {
        let mut out = vec![vec![]; body.mains.len()];
        let ways = body.pumps.iter().enumerate().map(|(i, l)| {
            out[l.from].push(i);
            let What::Pump(p) = &self.nodes[l.node].what else { unreachable!("only pumps are links") };
            let pct = if always { 100 } else { i64::from(self.force(l.node)) };
            Way {
                from: l.from,
                to: l.to,
                needs: if push.push.is_some() { l.high - push.suck * pct / 100 } else { NOWHERE },
                gives: if pct > 0 { l.high + i64::from(p.lift_mm) * pct / 100 } else { NOWHERE },
                left: p.most.into(),
                passed: 0,
            }
        });
        Ways { all: ways.collect(), out, moved: vec![0; body.mains.len()] }
    }

    /// Whether `node` takes from this body only higher than anything in it gets its liquid.
    pub(crate) fn out_of_reach(&self, body: &Body, push: Push, node: u32) -> bool {
        let mut takes = body.members.iter().filter(|m| m.node == node && m.role == Role::In).peekable();
        if takes.peek().is_none() {
            return false;
        }
        let mut best = vec![NOWHERE; body.mains.len()];
        for m in &body.members {
            let gives = matches!(m.role, Role::Out { .. }) || self.tank_of(m).is_some_and(|t| t.have > 0);
            if gives {
                best[m.zone] = best[m.zone].max(Self::reach(m, push));
            }
        }
        if best.iter().all(|h| *h == NOWHERE) {
            return false;
        }
        let ways = self.ways(body, push, true);
        let mut best = ways.climb(best);
        // A tank that can be filled gives from its own height, also while it is empty.
        let mut raised = true;
        while raised {
            raised = false;
            for m in body.members.iter().filter(|m| m.role == Role::Tank) {
                let reach = Self::reach(m, push);
                if m.high <= best[m.zone] && reach > best[m.zone] {
                    best[m.zone] = reach;
                    raised = true;
                }
            }
            if raised {
                best = ways.climb(best);
            }
        }
        takes.all(|m| m.high > best[m.zone])
    }

    /// Up to which height this one brings what it gives.
    fn reach(m: &Member, push: Push) -> i64 {
        match (push.push, m.deep) {
            (None, _) => TOP,
            (_, Some(deep)) => m.high - deep,
            (Some(push), None) => m.high + push,
        }
    }

    /// The liquid in the tanks. If they are empty, what the first machine has ready that gets
    /// to somebody who wants it or to a tank.
    fn carries(&mut self, body: &Body, push: Push, ways: &Ways) -> Option<ItemId> {
        if let Some(stored) = body.members.iter().find_map(|m| self.tank_of(m).filter(|t| t.have > 0)) {
            return Some(stored.item);
        }
        for (item, best) in self.ready(body, push) {
            let best = ways.climb(best);
            let wants = |m: &Member| match m.role {
                Role::Tank => self.tank_of(m).is_some_and(|t| t.litres > 0),
                Role::In => self.lacks(m.node, item) > 0,
                Role::Out { .. } => false,
            };
            if body.members.iter().any(|m| m.high <= best[m.zone] && wants(m)) {
                return Some(item);
            }
        }
        None
    }

    /// Each liquid that machines have ready, and how high they push it in each main.
    fn ready(&mut self, body: &Body, push: Push) -> Vec<(ItemId, Vec<i64>)> {
        let mut ready: Vec<(ItemId, Vec<i64>)> = vec![];
        for m in &body.members {
            let Role::Out { slot, of } = m.role else { continue };
            let reach = Self::reach(m, push);
            for p in self.made(m.node, slot, of).filter(|p| p.have > 0) {
                let i = ready.iter().position(|r| r.0 == p.item).unwrap_or_else(|| {
                    ready.push((p.item, vec![NOWHERE; body.mains.len()]));
                    ready.len() - 1
                });
                let best = &mut ready[i].1[m.zone];
                *best = reach.max(*best);
            }
        }
        ready
    }

    /// Two mains of a body can lead into one machine. It drinks at the first opening that
    /// the liquid gets to, or it would get twice what it lacks.
    fn thirst(&mut self, body: &Body, push: Push, ways: &Ways, item: ItemId) -> Vec<u64> {
        let mut wants: Vec<u64> = vec![0; body.members.len()];
        let twins = |a: &Member, b: &Member| a.node == b.node && a.role == Role::In && b.role == Role::In;
        let mut near = vec![];
        if body.members.windows(2).any(|w| twins(&w[0], &w[1])) {
            near =
                self.ready(body, push).into_iter().find(|r| r.0 == item).map_or(vec![NOWHERE; ways.out.len()], |r| r.1);
            for m in body.members.iter().filter(|m| self.tank_of(m).is_some_and(|t| t.have > 0)) {
                near[m.zone] = near[m.zone].max(Self::reach(m, push));
            }
            near = ways.climb(near);
        }
        let mut served = None;
        for (i, m) in body.members.iter().enumerate().filter(|(_, m)| m.role == Role::In) {
            if near.get(m.zone).is_none_or(|n| m.high <= *n && served != Some(m.node)) {
                wants[i] = self.lacks(m.node, item);
                served = Some(m.node);
            }
        }
        wants
    }

    /// Of each main what went through it.
    pub(crate) fn share_one(&mut self, body: &Body, push: Push) -> Option<(ItemId, Vec<u64>)> {
        let mut ways = self.ways(body, push, false);
        let zones = body.mains.len();
        let Some(item) = self.carries(body, push, &ways) else {
            let ready = self.ready(body, push);
            let left = ready.iter().flat_map(|r| r.1.iter().copied().enumerate()).collect::<Vec<_>>();
            self.tell_pumps(body, ready.first().map(|r| r.0), &ways, &left);
            return None;
        };

        // What everybody has or lacks, each in the order of the members.
        let (mut wants, mut waste, mut fresh) = (vec![], vec![], vec![]);
        // How high waste gets in each main when all pumps have their force: a mill that stands
        // still for a moment must not let the spring fill the tank.
        let mut fed = vec![NOWHERE; zones];
        for (m, want) in body.members.iter().zip(self.thirst(body, push, &ways, item)) {
            let (mut by_product, mut dug) = (0, 0);
            let reach = Self::reach(m, push);
            if let Role::Out { slot, of } = m.role {
                let works = &self.nodes[m.node].what;
                let from_ground = m.deep.is_none() && matches!(works, What::Works(w) if w.deposit.is_some());
                for p in self.made(m.node, slot, of).filter(|p| p.item == item) {
                    *(if from_ground { &mut dug } else { &mut by_product }) += u64::from(p.have);
                    if !from_ground {
                        fed[m.zone] = fed[m.zone].max(reach);
                    }
                }
            }
            wants.push(((m.zone, m.high), want));
            waste.push((m.zone, reach, by_product));
            fresh.push((m.zone, reach, dug));
        }
        let fed = self.ways(body, push, true).climb(fed);
        let mut basins = self.basins(body, push, &fed);

        let mut thirst = Takers::new(zones, wants.iter().map(|((zone, high), n)| (*zone, *high, *n)));
        let (mut from_waste, mut from_fresh) = (sources(&waste), sources(&fresh));
        // By-products first, then what tanks have too much of, then springs, then tanks.
        ways.drain(&mut from_waste, &mut thirst);
        let useful = ways.useful(&thirst);
        for b in &mut basins {
            let spare = b.level.saturating_sub(b.most);
            b.level -= ways.pour(b.zone, b.reach, spare, &mut thirst, &useful);
        }
        ways.drain(&mut from_fresh, &mut thirst);
        let useful = ways.useful(&thirst);
        for b in &mut basins {
            b.level -= ways.pour(b.zone, b.reach, b.level, &mut thirst, &useful);
        }

        // The rest goes into tanks: by-products up to the top, springs only as far as they may.
        let mut fill = |ways: &mut Ways, from: &mut [Source], up_to: fn(&Basin) -> u64| {
            let rooms = basins.iter().map(|b| (b.zone, b.low, up_to(b).saturating_sub(b.level)));
            let mut rooms = Takers::new(zones, rooms);
            ways.drain(from, &mut rooms);
            basins.iter_mut().for_each(|b| b.level += rooms.got(b.zone, b.low));
        };
        fill(&mut ways, &mut from_waste, |b| b.size);
        fill(&mut ways, &mut from_fresh, |b| b.most);
        // And from tank to tank, down or through pumps.
        if basins.len() > 1 {
            let rooms = basins.iter().map(|b| (b.zone, b.low, b.most.saturating_sub(b.level)));
            let mut rooms = Takers::new(zones, rooms);
            let useful = ways.useful(&rooms);
            for b in basins.iter_mut() {
                let Basin { zone, low, reach, level, most, .. } = *b;
                // What others have poured in before stays here for this second.
                rooms.set_room(zone, low, 0);
                let level = level - ways.pour(zone, reach, level, &mut rooms, &useful);
                b.level = level;
                let got = rooms.got(zone, low);
                rooms.set_room(zone, low, most.saturating_sub(level + got));
            }
            basins.iter_mut().for_each(|b| b.level += rooms.got(b.zone, b.low));
        }

        let next = self.floor.clock.now + 1;
        let given = each(&wants, |(zone, high)| thirst.got(zone, high));
        let used = |list: &[(usize, i64, u64)], from: &[Source]| {
            let weights: Vec<((i64, usize), u64)> = list.iter().map(|(z, r, n)| ((*r, *z), *n)).collect();
            each(&weights, |key| from.binary_search_by_key(&key, |s| (s.reach, s.zone)).map_or(0, |i| from[i].used))
        };
        let (waste_used, fresh_used) = (used(&waste, &from_waste), used(&fresh, &from_fresh));
        let mut level = vec![0; body.members.len()];
        for b in &basins {
            let sizes: Vec<u64> =
                b.tanks.iter().map(|i| self.tank_of(&body.members[*i]).map_or(0, |t| t.litres.into())).collect();
            b.tanks.iter().zip(split(b.level, &sizes)).for_each(|(i, n)| level[*i] = n);
        }
        let lifted = ways.all.iter().map(|w| w.passed).collect();
        let mut moves = Moves { given, waste: waste_used, fresh: fresh_used, level, lifted };
        let amounts = |list: &[(usize, i64, u64)]| list.iter().map(|l| l.2).collect::<Vec<_>>();
        let have = [wants.iter().map(|w| w.1).collect(), amounts(&waste), amounts(&fresh)];
        let most = basins.iter().map(|b| b.most).sum();
        if self.through_pipes(body, push, &have, most, &mut moves) {
            // What went into machines and tanks of each main, and on through pumps.
            ways.moved.iter_mut().for_each(|n| *n = 0);
            for (i, m) in body.members.iter().enumerate() {
                let gained =
                    if m.role == Role::Tank { moves.level[i].saturating_sub(self.filled(m)) } else { moves.given[i] };
                ways.moved[m.zone] += gained;
            }
            body.pumps.iter().zip(&moves.lifted).for_each(|(l, n)| ways.moved[l.from] += n);
            ways.all.iter_mut().zip(&moves.lifted).for_each(|(w, n)| w.passed = *n);
        }
        let Moves { given, waste, fresh, level, .. } = moves;
        for (i, m) in body.members.iter().enumerate() {
            let moved = match m.role {
                Role::Tank => 0,
                Role::In => {
                    if let Some(p) = self.used(m.node, item) {
                        p.have += given[i] as u32;
                    }
                    given[i]
                }
                Role::Out { slot, of } => {
                    let mut left = waste[i] + fresh[i];
                    for p in self.made(m.node, slot, of).filter(|p| p.item == item) {
                        let some = left.min(p.have.into());
                        p.have -= some as u32;
                        left -= some;
                    }
                    waste[i] + fresh[i]
                }
            };
            if moved > 0 {
                self.floor.clock.call(m.node, next);
            }
        }
        for (m, level) in body.members.iter().zip(level) {
            if let Some(t) = self.nodes[m.node].what.tank_mut() {
                if m.role == Role::Tank && t.litres > 0 {
                    (t.item, t.have) = (item, level as u32);
                }
            }
        }
        self.tell_pumps(body, Some(item), &ways, &{
            let left = from_waste.iter().chain(&from_fresh).filter(|s| s.left > 0).map(|s| (s.zone, s.reach));
            left.chain(basins.iter().filter(|b| b.level > 0).map(|b| (b.zone, b.reach))).collect::<Vec<_>>()
        });

        Some((item, ways.moved))
    }

    /// How full this member's tank is.
    fn filled(&self, m: &Member) -> u64 {
        self.tank_of(m).map_or(0, |t| t.have.into())
    }

    /// Cuts the second down to what the pipes carry. `have` is what each member lacks, has of
    /// by-products and has from the ground. Says whether anything had to be cut.
    fn through_pipes(&self, body: &Body, push: Push, have: &[Vec<u64>; 3], most: u64, moves: &mut Moves) -> bool {
        // What leaves and enters each place of each tree.
        let ends = |moves: &Moves, end: &End| match *end {
            End::Member(i) => {
                let m = &body.members[i];
                if m.role == Role::Tank {
                    let (was, is) = (self.filled(m), moves.level[i]);
                    (was.saturating_sub(is), is.saturating_sub(was))
                } else {
                    (moves.waste[i] + moves.fresh[i], moves.given[i])
                }
            }
            End::Inlet(j) => (0, moves.lifted[j]),
            End::Outlet(j) => (moves.lifted[j], 0),
        };
        let of = |moves: &Moves, list: &[End]| -> (Vec<u64>, Vec<u64>) { list.iter().map(|e| ends(moves, e)).unzip() };
        if body.pipes.iter().all(|(tree, list)| {
            let (out, into) = of(moves, list);
            tree.holds(&out, &into)
        }) {
            return false;
        }

        // One main where everybody gets up to everybody: what a thin pipe holds back is made
        // up from whoever can still get there.
        let [want, waste, fresh] = have;
        if let ([(tree, list)], true) = (body.pipes.as_slice(), body.pumps.is_empty()) {
            let members = &body.members;
            let gives = |i: &usize| waste[*i] + fresh[*i] + self.filled(&members[*i]) > 0;
            let reaches = (0..members.len()).filter(gives).map(|i| Self::reach(&members[i], push));
            let (low, top) = (reaches.clone().min(), reaches.max());
            // What nobody gets up to takes no part.
            let within = |i: usize| top.is_some_and(|top| members[i].high <= top);
            let high = (0..members.len())
                .filter(|i| (want[*i] > 0 || members[*i].role == Role::Tank) && within(*i))
                .map(|i| members[i].high)
                .max();
            if high <= low {
                let pick = |v: &[u64]| -> Vec<u64> {
                    list.iter().map(|e| if let End::Member(i) = e { v[*i] } else { 0 }).collect()
                };
                let want: Vec<u64> = (0..members.len()).map(|i| if within(i) { want[i] } else { 0 }).collect();
                let level: Vec<u64> = members.iter().map(|m| self.filled(m)).collect();
                let room: Vec<u64> = (0..members.len())
                    .map(|i| self.tank_of(&members[i]).filter(|_| within(i)).map_or(0, |t| t.litres.into()))
                    .collect();
                let [want, waste, fresh, level, room] = [&want, waste, fresh, &level, &room].map(|v| pick(v));
                let stocks = Stocks { want: &want, waste: &waste, fresh: &fresh, level: &level, room: &room };
                let (given, waste, fresh, level) = tree.squeeze(&stocks, most);
                for (v, end) in list.iter().enumerate() {
                    if let End::Member(i) = *end {
                        (moves.given[i], moves.waste[i]) = (given[v], waste[v]);
                        (moves.fresh[i], moves.level[i]) = (fresh[v], level[v]);
                    }
                }
                return true;
            }
        }

        // With pumps or heights: cut until every pipe holds. What a main can't pass on, the
        // pumps don't lift either. Everything only ever gets less, so this ends.
        // Back and forth, so that a cut gets along a line of pumps in one sweep either way.
        let (mut changed, mut back) = (true, false);
        while changed {
            (changed, back) = (false, !back);
            for k in 0..body.pipes.len() {
                let (tree, list) = &body.pipes[if back { body.pipes.len() - 1 - k } else { k }];
                let (mut out, mut into) = of(moves, list);
                let was = (out.clone(), into.clone());
                tree.pass(&mut out, &mut into, &mut vec![0; list.len()]);
                if was == (out.clone(), into.clone()) {
                    continue;
                }
                changed = true;
                for (v, end) in list.iter().enumerate() {
                    match *end {
                        End::Member(i) if body.members[i].role == Role::Tank => {
                            moves.level[i] = self.filled(&body.members[i]) + into[v] - out[v];
                        }
                        End::Member(i) => {
                            moves.given[i] = into[v];
                            moves.waste[i] = moves.waste[i].min(out[v]);
                            moves.fresh[i] = out[v] - moves.waste[i];
                        }
                        End::Inlet(j) => moves.lifted[j] = into[v],
                        End::Outlet(j) => moves.lifted[j] = out[v],
                    }
                }
            }
        }
        true
    }

    /// The tanks, those with the least reach first.
    fn basins(&self, body: &Body, push: Push, fed: &[i64]) -> Vec<Basin> {
        let mut tanks: Vec<(usize, i64, usize)> = vec![];
        for (i, m) in body.members.iter().enumerate() {
            if self.tank_of(m).is_some_and(|t| t.litres > 0) {
                tanks.push((m.zone, m.high, i));
            }
        }
        tanks.sort_unstable();
        let mut basins: Vec<Basin> = vec![];
        for (zone, high, i) in tanks {
            let m = &body.members[i];
            let Some(tank) = self.tank_of(m) else { continue };
            let reach = Self::reach(m, push);
            if !basins.last().is_some_and(|b| b.zone == zone && b.reach >= high) {
                basins.push(Basin { zone, low: high, reach, level: 0, size: 0, tanks: vec![], most: 0 });
            }
            let Some(b) = basins.last_mut() else { continue };
            (b.reach, b.level, b.size) = (reach, b.level + u64::from(tank.have), b.size + u64::from(tank.litres));
            b.tanks.push(i);
        }
        for b in &mut basins {
            b.tanks.sort_unstable();
            b.most = if fed[b.zone] >= b.low { b.size / 2 } else { b.size };
        }
        basins.sort_by_key(|b| (b.reach, b.zone));
        basins
    }

    /// For the eye only: what each pump has done, and whether something waits before it.
    fn tell_pumps(&mut self, body: &Body, item: Option<ItemId>, ways: &Ways, left: &[(usize, i64)]) {
        if body.pumps.is_empty() {
            return;
        }
        let mut best = vec![NOWHERE; body.mains.len()];
        left.iter().for_each(|(zone, reach)| best[*zone] = best[*zone].max(*reach));
        let best = ways.climb(best);
        for (link, way) in body.pumps.iter().zip(&ways.all) {
            if let What::Pump(p) = &mut self.nodes[link.node].what {
                p.item = item;
                (p.moved, p.waits) = (way.passed as u32, best[way.from] >= way.needs && best[way.from] > NOWHERE);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::split;

    #[test]
    fn nothing_gets_lost_in_sharing() {
        for total in 0..200u64 {
            for weights in [vec![1, 1, 1], vec![0, 7, 0, 100, 93], vec![200], vec![67, 66, 67], vec![0, 0, 1000]] {
                let parts = split(total.min(weights.iter().sum()), &weights);
                assert_eq!(parts.iter().sum::<u64>(), total.min(weights.iter().sum()));
                assert!(parts.iter().zip(&weights).all(|(p, w)| p <= w), "{total} by {weights:?}: {parts:?}");
            }
        }
        assert_eq!(split(0, &[0, 0]), [0, 0]);
        assert_eq!(split(10, &[u64::from(u32::MAX), u64::from(u32::MAX)]), [5, 5]);
    }
}
