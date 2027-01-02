//! The bytes of a site. They hold only what decides the future, by entity and with times
//! counted from now, so equal sites have equal bytes however they came to be.

use crate::belt::LAST_TICK;
use crate::fields::{Bed, Line, MOST_BESIDE};
use crate::node::{
    boosts, fastest, fits, Aid, Feed, Grade, Job, Kind, Node, Part, Slots, What, Works, MOST_RANK, MOST_SHARE,
    MOST_SPEED, MOST_WATER, NONE,
};
use crate::power::Pin;
use crate::signals;
use crate::site::{
    flows_or_lies, idle_machine, is_solid, junction, machine, new_node, pattern, works, Built, Plan, Site,
};
use crate::Flows;
use ff_api::{
    fits_label, Deposit, EntityId, Filter, PlayerId, PortRef, Refusal, Signal, SiteChange, TeamId, MOST_ARRANGED,
    MOST_LIMITS,
};
use ff_base::{Bad, Reader, Wire};
use ff_content::{
    Content, Craft, Guild, ItemId, Lines, MachineId, MachineKind, Marks, RecipeId, TransportId, TransportKind,
    BOOST_SLOTS, PART_SLOTS,
};
use std::collections::{BTreeMap, BTreeSet};

/// Maps have a `get` of their own.
fn read<T: Wire>(r: &mut Reader) -> Result<T, Bad> {
    T::get(r)
}

fn have<'a>(parts: impl Iterator<Item = &'a Part>) -> BTreeMap<ItemId, u32> {
    parts.filter(|p| p.have > 0).map(|p| (p.item, p.have)).collect()
}

fn taken<'a>(parts: impl Iterator<Item = &'a Part>) -> BTreeMap<ItemId, u32> {
    parts.filter(|p| p.taken > 0).map(|p| (p.item, p.taken)).collect()
}

/// Amounts by item. None is 0.
fn read_amounts(content: &Content, r: &mut Reader) -> Result<BTreeMap<ItemId, u32>, Bad> {
    let amounts = read::<BTreeMap<ItemId, u32>>(r)?;
    check(amounts.iter().all(|(i, n)| *n > 0 && flows_or_lies(content, *i)))?;
    Ok(amounts)
}

/// The same for what a player can carry.
fn read_solids(content: &Content, r: &mut Reader) -> Result<BTreeMap<ItemId, u32>, Bad> {
    let amounts = read_amounts(content, r)?;
    check(amounts.keys().all(|i| is_solid(content, *i)))?;
    Ok(amounts)
}

/// Is every item among these parts?
fn all_in(amounts: &BTreeMap<ItemId, u32>, parts: &[Part]) -> bool {
    amounts.keys().all(|i| parts.iter().any(|p| p.item == *i))
}

fn park(parked: &mut BTreeMap<ItemId, u32>, amounts: BTreeMap<ItemId, u32>) -> Result<(), Bad> {
    for (item, n) in amounts {
        let have = parked.entry(item).or_default();
        *have = have.checked_add(n).ok_or(Bad::Value)?;
    }
    Ok(())
}

fn check(ok: bool) -> Result<(), Bad> {
    if ok {
        Ok(())
    } else {
        Err(Bad::Value)
    }
}

/// Entities are written in rising order, so there is only one way to write them.
fn rising(last: &mut Option<EntityId>, entity: EntityId) -> Result<(), Bad> {
    check(*last < Some(entity))?;
    *last = Some(entity);
    Ok(())
}

/// A machine with its maker, their master works in use, how far it is refined, and its counts to gifts.
type Wrought = (EntityId, Option<PlayerId>, (Marks, Lines), (u8, u8, u8));
/// A bed or pen, what stands beside it, and its ground if anything ever happened there.
type Bedded = (EntityId, Vec<EntityId>, Option<BedBytes>);

struct BedBytes(Bed);

/// In the saved rank of a clutch.
const TRIPPED: u8 = 0x80;

impl Wire for BedBytes {
    fn put(&self, out: &mut Vec<u8>) {
        let bed = &self.0;
        (bed.soil[0], bed.soil[1], bed.soil[2]).put(out);
        (bed.owed[0], bed.owed[1], bed.owed[2]).put(out);
        (bed.bees, bed.grown.clone()).put(out);
        bed.lines.iter().map(|(crop, l)| (*crop, (l.bounty, l.hardy))).collect::<BTreeMap<_, _>>().put(out);
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let (a, b, c) = Wire::get(r)?;
        let (x, y, z) = Wire::get(r)?;
        let (bees, grown) = Wire::get(r)?;
        let lines = read::<BTreeMap<ItemId, (u8, u8)>>(r)?;
        let lines = lines.into_iter().map(|(crop, (bounty, hardy))| (crop, Line { bounty, hardy })).collect();
        Ok(Self(Bed { soil: [a, b, c], owed: [x, y, z], bees, grown, lines }))
    }
}

impl Site {
    pub fn write(&self, out: &mut Vec<u8>) {
        let now = self.floor.clock.now;
        now.put(out);
        self.online.put(out);
        let count = |f: fn(&Built) -> bool| self.built.values().filter(|b| f(b)).count() as u64;

        count(|b| matches!(b, Built::Node(_))).put(out);
        for (entity, b) in &self.built {
            if let Built::Node(n) = b {
                entity.put(out);
                self.write_node(&self.nodes[*n], out);
            }
        }
        count(|b| matches!(b, Built::Belt { .. })).put(out);
        for (entity, b) in &self.built {
            if let Built::Belt { at, kind, from, to } = b {
                let belt = &self.floor.belts[*at];
                (*entity, *kind).put(out);
                (*from, *to, belt.travel, belt.gap).put(out);
                (belt.items(now).count() as u64).put(out);
                // How far each item is behind the furthest place it could be at.
                let mut limit = belt.travel;
                for (item, travelled) in belt.items(now) {
                    (item, limit - travelled).put(out);
                    limit = travelled.saturating_sub(belt.gap);
                }
            }
        }
        count(|b| matches!(b, Built::Shaft { .. })).put(out);
        for (entity, b) in &self.built {
            if let Built::Shaft { kind, a, b } = b {
                (*entity, *kind, *a, *b).put(out);
            }
        }
        // Networks that the next tick finds and weighs anew are left out.
        let nets = (0..self.nets.len()).map(|k| &self.nets[k]).filter(|n| !n.members.is_empty() && !n.stale);
        nets.map(|n| (n.id, (n.pct, n.drawn, n.pin))).collect::<BTreeMap<_, _>>().put(out);
        // Only their pins are kept, of each node by itself.
        let nodes = (0..self.nodes.len()).map(|n| &self.nodes[n]);
        let pins = nodes.filter(|n| n.pin != Pin::default()).map(|n| (n.entity, n.pin));
        pins.collect::<BTreeMap<_, _>>().put(out);
        self.flows().map(|(i, f)| (i, FlowBytes(f.clone()))).collect::<BTreeMap<_, _>>().put(out);
        // Sites from before there were pipes end here.
        count(|b| matches!(b, Built::Pipe { .. })).put(out);
        let mut heights: Vec<(EntityId, (i32, i32))> = vec![];
        for (entity, b) in &self.built {
            if let Built::Pipe { kind, from, to, heights: h } = b {
                (*entity, *kind, *from, *to).put(out);
                // Sites from before heights counted have none: they stand at the very end.
                if *h != (0, 0) {
                    heights.push((*entity, *h));
                }
            }
        }
        // Then what is in the slots, only where there is something: sites without end here.
        let slotted: Vec<_> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let node = &self.nodes[*n];
                let runs = if let What::Works(w) = &node.what { w.runs } else { 0 };
                node.parts[..PART_SLOTS].iter().any(Option::is_some).then_some((*entity, node.parts, runs))
            })
            .collect();
        let counting: Vec<_> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let What::Engine(e) = &self.nodes[*n].what else { return None };
                e.leaves
                    .iter()
                    .any(|l| l.burnt > 0)
                    .then_some((*entity, e.leaves.iter().map(|l| l.burnt).collect::<Vec<_>>()))
            })
            .collect();
        let boosted: Vec<_> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let parts = &self.nodes[*n].parts;
                (boosts(parts) > 0).then_some((*entity, *parts))
            })
            .collect();
        let yards: Vec<_> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let What::Store(s) = &self.nodes[*n].what else { return None };
                (s.later && !s.items.is_empty())
                    .then_some((*entity, s.items.iter().copied().collect::<BTreeMap<_, _>>()))
            })
            .collect();
        // Then the towers that hold something, fill or are switched off.
        let towers: Vec<_> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let node = &self.nodes[*n];
                let What::Tower(t) = &node.what else { return None };
                // One that has just come to hang on nothing is written as the next tick has it.
                let lone = if node.on { t.inflow.into() } else { 0 };
                let held = (t.at(now), if self.lone(*n) { lone } else { t.flow });
                (held != (0, 0) || !node.on).then_some((*entity, node.on, held))
            })
            .collect();
        let crafted: Vec<_> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let node = &self.nodes[*n];
                let (runs, extras) = if let What::Works(w) = &node.what { (w.runs, w.extras) } else { (0, 0) };
                node.craft.map(|craft| (*entity, craft.guild, runs, extras))
            })
            .collect();
        let aided: Vec<_> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let aid = self.nodes[*n].aid;
                (aid != Aid::default()).then_some((*entity, (aid.speed, aid.force)))
            })
            .collect();
        let tanks: Vec<_> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let What::Store(s) = &self.nodes[*n].what else { return None };
                (s.tank.have > 0).then_some((*entity, (s.tank.item, s.tank.have)))
            })
            .collect();
        let cared: Vec<_> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let What::Works(w) = &self.nodes[*n].what else { return None };
                let total = if w.job == Job::Working && w.total != w.work { w.total } else { 0 };
                let (mut trays, mut heat, mut feeds) = (0, 0, vec![]);
                if let Some(care) = &w.care {
                    let mut care = care.clone();
                    care.pass(now, w.is_working());
                    (trays, heat) = (care.trays, care.heat);
                    let some = care.feeds.iter().filter(|f| f.have > 0 || f.credit > 0);
                    feeds = some.map(|f| (f.item, f.have, f.credit)).collect();
                }
                let any = trays > 0 || heat > 0 || total > 0 || !feeds.is_empty();
                any.then_some((*entity, (trays, heat, total), feeds))
            })
            .collect();
        let beds: Vec<Bedded> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let node = &self.nodes[*n];
                let bed = node.bed.as_deref().filter(|b| **b != Bed::default());
                let bed = bed.map(|b| BedBytes(b.clone()));
                (bed.is_some() || !node.beside.is_empty()).then(|| (*entity, node.beside.clone(), bed))
            })
            .collect();
        // Stores that the players have arranged.
        let orders: Vec<_> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let What::Store(s) = &self.nodes[*n].what else { return None };
                (!s.order.is_empty()).then(|| (*entity, s.order.clone()))
            })
            .collect();
        // Water wheels and mill ponds that a Mill Dam takes from or helps.
        let watered: Vec<(EntityId, u8)> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let water = self.nodes[*n].water;
                (water != 100).then_some((*entity, water))
            })
            .collect();
        let muffled: Vec<EntityId> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                self.nodes[*n].muffled.then_some(*entity)
            })
            .collect();
        // The master works of whoever made a machine, and how far it is refined.
        let wrought: Vec<Wrought> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let node = &self.nodes[*n];
                let marks = node.craft.map_or(Marks::default(), |c| c.marks);
                let counts = match &node.what {
                    What::Works(w) => (w.runs, w.extras, w.care.as_ref().map_or(0, |c| c.trays)),
                    _ => (0, 0, 0),
                };
                let any = node.maker.is_some() || !node.lines.is_plain();
                any.then_some((*entity, node.maker, (marks, node.lines), counts))
            })
            .collect();
        // Networks whose fires burn lower than they could.
        let nets = (0..self.nets.len()).map(|k| &self.nets[k]).filter(|n| !n.members.is_empty() && !n.stale);
        let spared: BTreeMap<_, _> = nets.filter(|n| n.spared > 0).map(|n| (n.id, n.spared)).collect();
        let limited: BTreeMap<EntityId, Vec<(Option<ItemId>, u32)>> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let What::Store(s) = &self.nodes[*n].what else { return None };
                (!s.limits.is_empty()).then(|| (*entity, s.limits.clone()))
            })
            .collect();
        let labelled: BTreeMap<EntityId, String> = self
            .built
            .iter()
            .filter_map(|(entity, b)| {
                let Built::Node(n) = b else { return None };
                let What::Store(s) = &self.nodes[*n].what else { return None };
                (!s.label.is_empty()).then(|| (*entity, s.label.clone()))
            })
            .collect();
        // Each of these lists stands after the ones before it, if need be empty ones.
        let after_limits = !labelled.is_empty();
        let after_spared = !limited.is_empty() || after_limits;
        let after_wrought = !spared.is_empty() || after_spared;
        let after_ropes = !wrought.is_empty() || after_wrought;
        let after_muffled = !self.ropes.is_empty() || after_ropes;
        let after_water = !muffled.is_empty() || after_muffled;
        let after_orders = !watered.is_empty() || after_water;
        let after_beds = !orders.is_empty() || after_orders;
        let after_cares = !beds.is_empty() || after_beds;
        let after_tanks = !cared.is_empty() || after_cares;
        let after_aids = !tanks.is_empty() || after_tanks;
        let after_crafts = !aided.is_empty() || after_aids;
        let after_heights = !crafted.is_empty() || after_crafts;
        let after_towers = !heights.is_empty() || after_heights;
        let after_yards = !towers.is_empty() || after_towers;
        let after_boosts = !yards.is_empty() || after_yards;
        let after_counts = !boosted.is_empty() || after_boosts;
        if !slotted.is_empty() || !counting.is_empty() || after_counts {
            (slotted.len() as u64).put(out);
            for (entity, parts, runs) in slotted {
                entity.put(out);
                parts[..PART_SLOTS].iter().for_each(|p| p.put(out));
                runs.put(out);
            }
        }
        if !counting.is_empty() || after_counts {
            counting.put(out);
        }
        if after_counts {
            (boosted.len() as u64).put(out);
            for (entity, parts) in boosted {
                entity.put(out);
                parts[PART_SLOTS..].iter().for_each(|p| p.put(out));
            }
        }
        if after_boosts {
            yards.put(out);
        }
        if after_yards {
            (towers.len() as u64).put(out);
            for (entity, on, (charge, flow)) in towers {
                (entity, on, charge).put(out);
                (flow as u64).put(out);
            }
        }
        if after_towers {
            heights.put(out);
        }
        if after_heights {
            (crafted.len() as u64).put(out);
            for (entity, guild, runs, extras) in crafted {
                (entity, guild).put(out);
                (runs, extras).put(out);
            }
        }
        if after_crafts {
            aided.put(out);
        }
        if after_aids {
            tanks.put(out);
        }
        if after_tanks {
            cared.put(out);
        }
        if after_cares {
            beds.put(out);
        }
        if after_beds {
            orders.put(out);
        }
        if after_orders {
            watered.put(out);
        }
        if after_water {
            muffled.put(out);
        }
        if after_muffled {
            self.ropes.put(out);
        }
        if after_ropes {
            wrought.put(out);
        }
        if after_wrought {
            spared.put(out);
        }
        if after_spared {
            limited.put(out);
        }
        if after_limits {
            labelled.put(out);
        }
    }

    fn write_node(&self, node: &Node, out: &mut Vec<u8>) {
        let now = self.floor.clock.now;
        match node.kind {
            Kind::Machine(id) => (false, id).put(out),
            Kind::Junction(id) => (true, id).put(out),
        }
        node.team.put(out);
        if let Kind::Machine(_) = node.kind {
            (node.grade.tier, node.grade.part).put(out);
        }
        match &node.what {
            // What a tower holds stands at the end, for saves from before it held anything.
            What::Nothing | What::Tower(_) => {}
            // The highest bit of the rank says that it opened by itself; saves from before have it not.
            What::Clutch(c) => (node.on, c.rank | if c.tripped { TRIPPED } else { 0 }).put(out),
            What::Pump(_) | What::Lever => node.on.put(out),
            What::Watcher(signal) | What::Gate(signal) => (node.on, *signal).put(out),
            What::Works(w) => {
                match w.deposit {
                    Some(d) => d.put(out),
                    None => w.recipe.put(out),
                }
                // Only a machine that can hold a pattern writes one.
                if w.pattern && w.recipe.is_some() {
                    w.chosen().into_iter().skip(1).collect::<Vec<_>>().put(out);
                }
                (node.on, w.speed).put(out);
                have(w.inputs.iter()).put(out);
                have(w.outputs.iter()).put(out);
                node.parked.put(out);
                match w.job {
                    Job::Idle => 0u8.put(out),
                    Job::Working => (1u8, taken(w.inputs.iter()), w.run.left(now)).put(out),
                    Job::Blocked => (2u8, taken(w.inputs.iter())).put(out),
                }
            }
            What::Engine(e) => {
                node.on.put(out);
                have(e.parts().chain(&e.outputs)).put(out);
                node.parked.put(out);
                let burning = e.burning.and_then(|i| e.fuels.get(usize::from(i)));
                burning.map(|(p, _)| (p.item, e.run.left(now))).put(out);
            }
            What::Store(s) if s.later => {}
            What::Store(s) => s.items.iter().copied().collect::<BTreeMap<_, _>>().put(out),
            What::Tank(t) => (t.have > 0).then_some((t.item, t.have)).into_iter().collect::<BTreeMap<_, _>>().put(out),
            What::Junction(j) => {
                (j.turn_in, j.order().to_vec()).put(out);
                (j.held[..usize::from(j.exits)].to_vec(), j.filters.clone()).put(out);
                if j.has_shares() {
                    j.given[..usize::from(j.exits)].to_vec().put(out);
                }
            }
        }
    }

    pub fn flows(&self) -> impl Iterator<Item = (ItemId, &Flows)> {
        let all = self.floor.flows.iter().enumerate();
        all.filter(|(_, f)| **f != Flows::default()).map(|(i, f)| (ItemId(i as u16), f))
    }

    /// Builds the site anew with the same checks that a player's changes go through.
    pub fn read(content: &Content, r: &mut Reader) -> Result<Self, Bad> {
        let mut site = Site::default();
        let now = u64::get(r)?;
        check(now <= LAST_TICK / 2)?;
        site.floor.clock.now = now;
        site.online = Wire::get(r)?;

        let mut last = None;
        let mut spilt = BTreeMap::new();
        for _ in 0..r.length()? {
            let entity = EntityId::get(r)?;
            rising(&mut last, entity)?;
            site.read_node(content, entity, r, &mut spilt)?;
        }
        let mut last = None;
        for _ in 0..r.length()? {
            let (entity, kind) = <(EntityId, TransportId)>::get(r)?;
            rising(&mut last, entity)?;
            let (from, to, travel, gap) = <(PortRef, PortRef, u32, u32)>::get(r)?;
            let plan = site.belt(content, entity, kind, [from, to], travel, gap).map_err(|_| Bad::Value)?;
            site.apply(content, plan);
            let Some(Built::Belt { at, .. }) = site.built.get(&entity) else { return Err(Bad::Value) };
            let belt = &mut site.floor.belts[*at];
            let mut limit = Some(travel);
            for _ in 0..r.length()? {
                let (item, behind) = <(ItemId, u32)>::get(r)?;
                check(is_solid(content, item))?;
                let travelled = limit.and_then(|l| l.checked_sub(behind)).ok_or(Bad::Value)?;
                check(belt.restore(item, travelled, now))?;
                limit = travelled.checked_sub(gap);
            }
        }
        let mut last = None;
        for _ in 0..r.length()? {
            let (entity, kind, a, b) = <(EntityId, TransportId, PortRef, PortRef)>::get(r)?;
            rising(&mut last, entity)?;
            let plan = site.plan(content, &SiteChange::AddShaft { entity, kind, a, b }).map_err(|_| Bad::Value)?;
            site.apply(content, plan);
        }

        // Which networks there are follows from the shafts.
        let mut nets = read::<BTreeMap<EntityId, (u8, bool, Pin)>>(r)?;
        for k in 0..site.nets.len() {
            let net = &mut site.nets[k];
            // Free places have an id too: that of entity 0.
            if net.members.is_empty() {
                continue;
            }
            if let Some((pct, drawn, pin)) = nets.remove(&net.id) {
                check(pct <= 100 && !(pin.broken && (pct > 0 || drawn)))?;
                (net.pct, net.drawn, net.pin, net.stale) = (pct, drawn, pin, false);
            }
        }
        check(nets.is_empty())?;
        for (entity, pin) in read::<BTreeMap<EntityId, Pin>>(r)? {
            let n = site.node(entity).map_err(|_| Bad::Value)?;
            let k = site.nodes[n].net;
            check(pin != Pin::default() && k != NONE && site.nets[k].stale)?;
            site.nodes[n].pin = pin;
        }
        for n in 0..site.nodes.len() {
            site.repace(n);
            site.floor.clock.call(n, now + 1);
        }

        for (item, FlowBytes(f)) in read::<BTreeMap<ItemId, FlowBytes>>(r)? {
            check(content.item(item).is_some() && f != Flows::default())?;
            *site.floor.flow(item) = f;
        }
        spilt.into_iter().for_each(|(item, n)| site.spill(item, n));
        // Sites from before there were pipes end here, and those without parts after them.
        if r.left() > 0 {
            let mut last = None;
            site.loading = true;
            for _ in 0..r.length()? {
                let (entity, kind, from, to) = <(EntityId, TransportId, PortRef, PortRef)>::get(r)?;
                rising(&mut last, entity)?;
                let add = SiteChange::AddPipe { entity, kind, from, to, heights: (0, 0) };
                let plan = site.plan(content, &add).map_err(|_| Bad::Value)?;
                site.apply(content, plan);
            }
            site.loading = false;
            // Before yards had a tank, each of their pipe ports was for itself.
            site.settle_yards();
            check(site.one_liquid_each())?;
        }
        let mut slotted_nodes = vec![];
        if r.left() > 0 {
            let slotted = site.read_parts(content, r, &mut slotted_nodes)?;
            check(slotted > 0 || r.left() > 0)?;
        }
        if r.left() > 0 {
            let counted = site.read_counts(r)?;
            check(counted > 0 || r.left() > 0)?;
        }
        if r.left() > 0 {
            let boosted = site.read_boosts(content, r)?;
            check(boosted > 0 || r.left() > 0)?;
        }
        if r.left() > 0 {
            site.read_yards(content, r)?;
        }
        // Towers were put up alone, as new ones are. What they held stands below, and nothing
        // where they held nothing.
        for n in 0..site.nodes.len() {
            if let What::Tower(t) = &mut site.nodes[n].what {
                (t.charge, t.flow, t.since) = (0, 0, now);
            }
        }
        if r.left() > 0 {
            let stored = site.read_towers(r)?;
            check(stored > 0 || r.left() > 0)?;
        }
        if r.left() > 0 {
            let list = Vec::<(EntityId, (i32, i32))>::get(r)?;
            check(!list.is_empty() || r.left() > 0)?;
            let mut last = None;
            for (entity, high) in list {
                rising(&mut last, entity)?;
                match site.built.get_mut(&entity) {
                    Some(Built::Pipe { heights, .. }) if high != (0, 0) => *heights = high,
                    _ => return Err(Bad::Value),
                }
            }
        }
        if r.left() > 0 {
            let crafted = site.read_crafts(content, r)?;
            check(crafted > 0 || r.left() > 0)?;
        }
        if r.left() > 0 {
            site.read_aids(content, r)?;
        }
        if r.left() > 0 {
            site.read_tanks(content, r)?;
        }
        if r.left() > 0 {
            site.read_cares(content, r)?;
        }
        if r.left() > 0 {
            site.read_beds(content, r)?;
        }
        if r.left() > 0 {
            site.read_orders(content, r)?;
        }
        if r.left() > 0 {
            site.read_water(content, r)?;
        }
        if r.left() > 0 {
            site.read_muffled(content, r)?;
        }
        if r.left() > 0 {
            site.read_ropes(r)?;
        }
        if r.left() > 0 {
            site.read_wrought(content, r)?;
        }
        if r.left() > 0 {
            site.read_spared(r)?;
        }
        if r.left() > 0 {
            site.read_limits(content, r)?;
        }
        if r.left() > 0 {
            site.read_labels(r)?;
        }
        // The content may have taken the last rope of one that was on.
        for n in 0..site.nodes.len() {
            let node = &mut site.nodes[n];
            node.on &= !matches!(node.what, What::Watcher(_) | What::Gate(_)) || site.ropes.contains_key(&node.entity);
        }
        // Only now is it known which of the slotted machines still give a free run.
        for n in slotted_nodes {
            if let What::Works(w) = &mut site.nodes[n].what {
                w.drop_free_run(now);
            }
        }
        // Only now is it known how fast each may be set: the content may allow less than
        // before.
        for n in 0..site.nodes.len() {
            site.nodes[n].slow_down(content);
            // The work of a run, which the content may have made shorter since.
            if let What::Works(w) = &mut site.nodes[n].what {
                w.total = w.total.min(w.longest());
                if w.job == Job::Working {
                    let left = w.run.left(now).min(w.total);
                    w.run.start(now, left);
                }
            }
            site.repace(n);
        }
        // Only now is it known which runs a part may have given for free.
        for node in (0..site.nodes.len()).map(|n| &site.nodes[n]) {
            if let What::Works(w) = &node.what {
                check(w.free_every > 0 || !w.runs_for_free())?;
            }
        }
        Ok(site)
    }

    fn read_towers(&mut self, r: &mut Reader) -> Result<usize, Bad> {
        let count = r.length()?;
        let mut last = None;
        for _ in 0..count {
            let (entity, on, charge) = <(EntityId, bool, u64)>::get(r)?;
            let flow = u64::get(r)? as i64;
            rising(&mut last, entity)?;
            let n = self.node(entity).map_err(|_| Bad::Value)?;
            let now = self.floor.clock.now;
            // The content may have made a tower of it no longer, or a smaller one.
            if let What::Tower(t) = &mut self.nodes[n].what {
                let most_flow = i64::from(t.inflow) + i64::from(t.max_in);
                (t.charge, t.since) = (charge.min(t.most), now);
                t.flow = flow.clamp(-i64::from(t.max_out), most_flow);
                self.nodes[n].on = on;
            }
        }
        Ok(count)
    }

    /// A part that the content no longer lets this machine have is parked.
    fn read_parts(&mut self, content: &Content, r: &mut Reader, seen: &mut Vec<u32>) -> Result<usize, Bad> {
        let count = r.length()?;
        let mut last = None;
        for _ in 0..count {
            let entity = EntityId::get(r)?;
            rising(&mut last, entity)?;
            let n = self.node(entity).map_err(|_| Bad::Value)?;
            let Kind::Machine(id) = self.nodes[n].kind else { return Err(Bad::Value) };
            // The content may have made another kind of machine of it.
            let works = matches!(self.nodes[n].what, What::Works(_) | What::Engine(_));
            let mut slots = Slots::default();
            self.read_slots(content, r, (n, id), works, &mut slots[..PART_SLOTS], 0)?;
            let runs = u8::get(r)?;
            let node = &mut self.nodes[n];
            node.parts = slots;
            if let What::Works(w) = &mut node.what {
                w.runs = runs;
            }
            node.fit(content, self.floor.clock.now);
            seen.push(n);
            self.repace(n);
        }
        Ok(count)
    }

    /// What is in some slots of a machine. What has no place there any more is parked.
    fn read_slots(
        &mut self,
        content: &Content,
        r: &mut Reader,
        (n, id): (u32, MachineId),
        works: bool,
        slots: &mut [Option<ItemId>],
        first: usize,
    ) -> Result<bool, Bad> {
        let mut found = false;
        for (slot, inside) in (first..).zip(slots) {
            let Some(item) = Option::<ItemId>::get(r)? else { continue };
            found = true;
            check(is_solid(content, item))?;
            match content.part(item).filter(|_| works).and_then(|p| fits(p, slot, id)) {
                Some(_) => *inside = Some(item),
                None => {
                    let parked = self.nodes[n].parked.entry(item).or_default();
                    *parked = parked.checked_add(1).ok_or(Bad::Value)?;
                }
            }
        }
        Ok(found)
    }

    /// What lies in rail yards, river docks and animal pens.
    fn read_yards(&mut self, content: &Content, r: &mut Reader) -> Result<(), Bad> {
        let count = r.length()?;
        check(count > 0 || r.left() > 0)?;
        let mut last = None;
        for _ in 0..count {
            let entity = EntityId::get(r)?;
            rising(&mut last, entity)?;
            let n = self.node(entity).map_err(|_| Bad::Value)?;
            let inside = read_amounts(content, r)?;
            let What::Store(s) = &mut self.nodes[n].what else { return Err(Bad::Value) };
            check(s.later && !inside.is_empty() && inside.keys().all(|i| is_solid(content, *i)))?;
            inside.into_iter().for_each(|(item, amount)| s.add(item, amount));
        }
        Ok(())
    }

    fn read_boosts(&mut self, content: &Content, r: &mut Reader) -> Result<usize, Bad> {
        let count = r.length()?;
        let mut last = None;
        for _ in 0..count {
            let entity = EntityId::get(r)?;
            rising(&mut last, entity)?;
            let n = self.node(entity).map_err(|_| Bad::Value)?;
            let Kind::Machine(id) = self.nodes[n].kind else { return Err(Bad::Value) };
            let works = matches!(self.nodes[n].what, What::Works(_));
            let mut slots = self.nodes[n].parts;
            let found = self.read_slots(content, r, (n, id), works, &mut slots[PART_SLOTS..], PART_SLOTS)?;
            // One with nothing in them is never written.
            check(found)?;
            self.nodes[n].parts = slots;
        }
        Ok(count)
    }

    /// Whose craft each of some machines carries, and its two counts to a gift.
    fn read_crafts(&mut self, content: &Content, r: &mut Reader) -> Result<usize, Bad> {
        let count = r.length()?;
        let mut last = None;
        for _ in 0..count {
            let (entity, guild) = <(EntityId, Guild)>::get(r)?;
            let (runs, extras) = <(u8, u8)>::get(r)?;
            rising(&mut last, entity)?;
            let n = self.node(entity).map_err(|_| Bad::Value)?;
            check(matches!(self.nodes[n].kind, Kind::Machine(_)))?;
            let node = &mut self.nodes[n];
            node.craft = Some(Craft { guild, marks: Marks::default() });
            if let What::Works(w) = &mut node.what {
                (w.runs, w.extras) = (runs, extras);
            }
            node.fit(content, self.floor.clock.now);
            self.repace(n);
        }
        Ok(count)
    }

    /// What comes to some machines from outside.
    fn read_aids(&mut self, content: &Content, r: &mut Reader) -> Result<(), Bad> {
        let list = Vec::<(EntityId, (u8, u8))>::get(r)?;
        check(!list.is_empty() || r.left() > 0)?;
        let mut last = None;
        for (entity, (speed, force)) in list {
            rising(&mut last, entity)?;
            let n = self.node(entity).map_err(|_| Bad::Value)?;
            let aid = Aid { speed, force };
            check(aid != Aid::default() && aid.is_possible())?;
            let node = &mut self.nodes[n];
            // A machine that the content has made into something else no longer has any.
            if node.what.takes_aid() {
                node.aid = aid;
                node.fit(content, self.floor.clock.now);
                self.repace(n);
            }
        }
        Ok(())
    }

    fn read_water(&mut self, content: &Content, r: &mut Reader) -> Result<(), Bad> {
        let list = Vec::<(EntityId, u8)>::get(r)?;
        // Empty where only a later list has something.
        check(!list.is_empty() || r.left() > 0)?;
        let mut last = None;
        for (entity, water) in list {
            rising(&mut last, entity)?;
            let n = self.node(entity).map_err(|_| Bad::Value)?;
            check(water != 100 && water <= MOST_WATER)?;
            // A machine that the content has made into something that no water turns has all of it again.
            if self.water_of(content, n).is_some() {
                self.nodes[n].water = water;
                self.nodes[n].fit(content, self.floor.clock.now);
                self.repace(n);
            }
        }
        Ok(())
    }

    /// The warmth of ovens, and what lies ready for parts that use something up.
    fn read_cares(&mut self, content: &Content, r: &mut Reader) -> Result<(), Bad> {
        type Cared = (EntityId, (u8, u32, u64), Vec<(ItemId, u32, u32)>);
        let list = Vec::<Cared>::get(r)?;
        check(!list.is_empty() || r.left() > 0)?;
        let (mut last, now) = (None, self.floor.clock.now);
        for (entity, (trays, heat, total), feeds) in list {
            rising(&mut last, entity)?;
            let n = self.node(entity).map_err(|_| Bad::Value)?;
            check(trays < 100 && (trays > 0 || heat > 0 || total > 0 || !feeds.is_empty()))?;
            check(feeds.iter().all(|f| is_solid(content, f.0) && (f.1 > 0 || f.2 > 0) && f.2 < 1000))?;
            let node = &mut self.nodes[n];
            let What::Works(w) = &mut node.what else {
                // The content made something else of it.
                for (item, have, _) in feeds.into_iter().filter(|f| f.1 > 0) {
                    let parked = node.parked.entry(item).or_default();
                    *parked = parked.checked_add(have).ok_or(Bad::Value)?;
                }
                continue;
            };
            if total > 0 {
                w.total = total;
            }
            let care = w.care.get_or_insert_default();
            (care.trays, care.heat, care.since) = (trays, heat, now);
            for (item, have, credit) in feeds {
                match care.feeds.iter_mut().find(|f| f.item == item && (f.have, f.credit) == (0, 0)) {
                    Some(f) => (f.have, f.credit) = (have, credit),
                    None => care.feeds.push(Feed { item, have, limit: have, credit, to: None }),
                }
            }
            // What has no use here any more only waits to be taken out.
            node.fit(content, now);
        }
        Ok(())
    }

    /// Signal ropes. One that the content no longer allows is gone.
    fn read_ropes(&mut self, r: &mut Reader) -> Result<(), Bad> {
        let ropes = read::<BTreeMap<EntityId, BTreeSet<EntityId>>>(r)?;
        check(!ropes.is_empty() || r.left() > 0)?;
        for (to, inputs) in ropes {
            check(!inputs.is_empty())?;
            for from in inputs {
                match self.may_wire(from, to, true) {
                    Ok(()) => self.wire(from, to, true),
                    Err(Refusal::NotPossibleHere {}) => {}
                    Err(_) => return Err(Bad::Value),
                }
            }
        }
        Ok(())
    }

    /// How far the fires of each network are turned down.
    fn read_spared(&mut self, r: &mut Reader) -> Result<(), Bad> {
        let mut list = read::<BTreeMap<EntityId, u8>>(r)?;
        check(!list.is_empty() || r.left() > 0)?;
        for k in 0..self.nets.len() {
            let net = &mut self.nets[k];
            // Free places have an id too: that of entity 0.
            if net.members.is_empty() || net.stale {
                continue;
            }
            if let Some(spared) = list.remove(&net.id) {
                check((1..=100).contains(&spared) && spared % 5 == 0)?;
                net.spared = spared;
            }
        }
        check(list.is_empty())
    }

    fn read_limits(&mut self, content: &Content, r: &mut Reader) -> Result<(), Bad> {
        let list = read::<BTreeMap<EntityId, Vec<(Option<ItemId>, u32)>>>(r)?;
        check(!list.is_empty() || r.left() > 0)?;
        for (entity, mut limits) in list {
            let n = match self.built.get(&entity) {
                Some(Built::Node(n)) => *n,
                _ => return Err(Bad::Value),
            };
            let What::Store(s) = &mut self.nodes[n].what else { return Err(Bad::Value) };
            let rising = limits.windows(2).all(|w| w[0].0 < w[1].0);
            check(s.slots > 0 && !limits.is_empty() && limits.len() <= MOST_LIMITS && rising)?;
            // A limit on a good that the content no longer has means nothing.
            limits.retain(|l| l.0.is_none_or(|i| content.item(i).is_some()));
            s.limits = limits;
        }
        Ok(())
    }

    fn read_labels(&mut self, r: &mut Reader) -> Result<(), Bad> {
        let list = read::<BTreeMap<EntityId, String>>(r)?;
        check(!list.is_empty() || r.left() > 0)?;
        for (entity, label) in list {
            let n = match self.built.get(&entity) {
                Some(Built::Node(n)) => *n,
                _ => return Err(Bad::Value),
            };
            let What::Store(s) = &mut self.nodes[n].what else { return Err(Bad::Value) };
            check(s.slots > 0 && !label.is_empty() && fits_label(&label))?;
            s.label = label;
        }
        Ok(())
    }

    /// Who made some machines with which master works, and how far they are refined.
    fn read_wrought(&mut self, content: &Content, r: &mut Reader) -> Result<(), Bad> {
        let list = Vec::<Wrought>::get(r)?;
        check(!list.is_empty() || r.left() > 0)?;
        let mut last = None;
        for (entity, maker, (marks, lines), (runs, extras, trays)) in list {
            rising(&mut last, entity)?;
            let n = self.node(entity).map_err(|_| Bad::Value)?;
            let node = &mut self.nodes[n];
            check(maker.is_some() || !lines.is_plain() && marks == Marks::default())?;
            check(maker.is_none() || node.craft.is_some())?;
            (node.maker, node.lines) = (maker, lines);
            if let Some(craft) = &mut node.craft {
                craft.marks = marks;
            }
            // Without all this known the counts to a gift began anew.
            if let What::Works(w) = &mut node.what {
                (w.runs, w.extras) = (runs, extras);
                if trays > 0 {
                    w.care.get_or_insert_default().trays = trays;
                }
            }
            node.fit(content, self.floor.clock.now);
            self.repace(n);
        }
        Ok(())
    }

    /// How stores are arranged. What the content no longer knows drops out.
    fn read_orders(&mut self, content: &Content, r: &mut Reader) -> Result<(), Bad> {
        let list = Vec::<(EntityId, Vec<ItemId>)>::get(r)?;
        check(!list.is_empty() || r.left() > 0)?;
        let mut last = None;
        for (entity, mut order) in list {
            rising(&mut last, entity)?;
            let n = self.node(entity).map_err(|_| Bad::Value)?;
            check(!order.is_empty() && order.len() <= MOST_ARRANGED)?;
            order.retain(|i| content.item(*i).is_some());
            if let What::Store(s) = &mut self.nodes[n].what {
                s.order = order;
            }
        }
        Ok(())
    }

    /// The ground of beds, and what stands beside them.
    fn read_beds(&mut self, content: &Content, r: &mut Reader) -> Result<(), Bad> {
        let list = Vec::<Bedded>::get(r)?;
        check(!list.is_empty() || r.left() > 0)?;
        let mut last = None;
        let mut pairs = vec![];
        for (entity, beside, bed) in list {
            rising(&mut last, entity)?;
            let n = self.node(entity).map_err(|_| Bad::Value)?;
            check((bed.is_some() || !beside.is_empty()) && beside.len() <= MOST_BESIDE)?;
            check(beside.is_sorted_by(|a, b| a < b))?;
            pairs.extend(beside.into_iter().map(|other| (entity, other)));
            if let Some(BedBytes(bed)) = bed {
                check(bed.is_possible() && bed != Bed::default())?;
                let known = |i: &ItemId| content.item(*i).is_some();
                check(bed.grown.iter().chain(bed.lines.keys()).all(known))?;
                let node = &mut self.nodes[n];
                // The content may have made something else of it.
                if node.bed.is_some() {
                    node.bed = Some(Box::new(bed));
                    node.fit(content, self.floor.clock.now);
                    self.repace(n);
                }
            }
        }
        // Each pair is written at both ends.
        let all: BTreeSet<(EntityId, EntityId)> = pairs.iter().copied().collect();
        check(pairs.iter().all(|(a, b)| a != b && all.contains(&(*b, *a))))?;
        for (a, b) in pairs.into_iter().filter(|(a, b)| a < b) {
            if self.may_stand_beside(content, a, &[b]).is_ok() {
                self.stand_beside(a, &[b]);
            }
        }
        Ok(())
    }

    /// The machines that are muffled.
    fn read_muffled(&mut self, content: &Content, r: &mut Reader) -> Result<(), Bad> {
        let list = Vec::<EntityId>::get(r)?;
        // Empty where only a later list has something.
        check(!list.is_empty() || r.left() > 0)?;
        let mut last = None;
        for entity in list {
            rising(&mut last, entity)?;
            let n = self.node(entity).map_err(|_| Bad::Value)?;
            let node = &mut self.nodes[n];
            check(matches!(node.kind, Kind::Machine(_)))?;
            // The content may have made something else of it.
            if matches!(node.what, What::Works(_) | What::Engine(_)) {
                node.muffled = true;
                node.fit(content, self.floor.clock.now);
                self.repace(n);
            }
        }
        Ok(())
    }

    /// The liquid in the tanks of yards for wagons and barges.
    fn read_tanks(&mut self, content: &Content, r: &mut Reader) -> Result<(), Bad> {
        let list = Vec::<(EntityId, (ItemId, u32))>::get(r)?;
        // Empty where only a later list has something.
        check(!list.is_empty() || r.left() > 0)?;
        let mut last = None;
        for (entity, (item, have)) in list {
            rising(&mut last, entity)?;
            check(have > 0 && flows_or_lies(content, item) && !is_solid(content, item))?;
            let n = self.node(entity).map_err(|_| Bad::Value)?;
            let What::Store(s) = &mut self.nodes[n].what else { return Err(Bad::Value) };
            // The tank may have become smaller since.
            (s.tank.item, s.tank.have) = (item, have.min(s.tank.litres));
            if have > s.tank.litres {
                let more = have - s.tank.litres;
                self.spill(item, more);
            }
            if self.nodes[n].what.tank().is_some_and(|t| t.have > 0) {
                self.poured(n, item);
            }
        }
        check(self.one_liquid_each())
    }

    /// For engines that leave something: how many of each fuel since the last time.
    fn read_counts(&mut self, r: &mut Reader) -> Result<usize, Bad> {
        let count = r.length()?;
        let mut last = None;
        for _ in 0..count {
            let (entity, burnt) = <(EntityId, Vec<u32>)>::get(r)?;
            rising(&mut last, entity)?;
            let n = self.node(entity).map_err(|_| Bad::Value)?;
            // The content may leave other things now: then the counts start anew.
            if let What::Engine(e) = &mut self.nodes[n].what {
                if e.leaves.len() == burnt.len() {
                    e.leaves.iter_mut().zip(burnt).for_each(|(l, b)| l.burnt = b.min(l.per_fuel - 1));
                }
            }
            self.floor.clock.call(n, self.floor.clock.now + 1);
        }
        Ok(count)
    }

    /// The content may have changed since the bytes were written. A machine that can't go on
    /// with what it did loses its recipe, and everything inside is parked. Nobody could take
    /// out liquids, so they go to `spilt`.
    fn read_node(
        &mut self,
        content: &Content,
        entity: EntityId,
        r: &mut Reader,
        spilt: &mut BTreeMap<ItemId, u32>,
    ) -> Result<(), Bad> {
        let mut park = |parked: &mut BTreeMap<ItemId, u32>, mut amounts: BTreeMap<ItemId, u32>| {
            let liquids = amounts.extract_if(.., |i, _| !is_solid(content, *i)).collect();
            park(spilt, liquids)?;
            park(parked, amounts)
        };
        let now = self.floor.clock.now;
        let mut node = if bool::get(r)? {
            let id = TransportId::get(r)?;
            let what = content.transport(id).and_then(junction).ok_or(Bad::Value)?;
            new_node(content, entity, Kind::Junction(id), TeamId::get(r)?, what)
        } else {
            let id = MachineId::get(r)?;
            let (m, kind) = (content.machine(id).ok_or(Bad::Value)?, Kind::Machine(id));
            let team = TeamId::get(r)?;
            let (tier, part) = <(u8, bool)>::get(r)?;
            // The content may have fewer tiers than before.
            let most = m.tiers.len().min(usize::from(u8::MAX)) as u8;
            let grade = if tier > most { Grade { tier: most, part: true } } else { Grade { tier, part } };
            // A part is only in where the content has a place for one.
            let grade = Grade { part: grade.part && grade.key_part(m).is_some(), ..grade };
            let deposit = if m.kind == MachineKind::Extractor { Some(Deposit::get(r)?) } else { None };
            let what = match machine(content, m, kind, deposit) {
                Err(Refusal::NotPossibleHere {}) => idle_machine(m, deposit),
                other => other.map_err(|_| Bad::Value)?,
            };
            Node { grade, ..new_node(content, entity, kind, team, what) }
        };
        match &mut node.what {
            What::Nothing | What::Tower(_) => {}
            What::Clutch(c) => {
                let rank;
                (node.on, rank) = <(bool, u8)>::get(r)?;
                (c.rank, c.tripped) = (rank & !TRIPPED, rank & TRIPPED != 0);
                check(c.rank <= MOST_RANK && !(node.on && c.tripped))?;
            }
            What::Pump(_) | What::Lever => node.on = bool::get(r)?,
            what @ (What::Watcher(_) | What::Gate(_)) => {
                let signal;
                (node.on, signal) = <(bool, Signal)>::get(r)?;
                check(signals::fits(what, signal))?;
                if let What::Watcher(s) | What::Gate(s) = what {
                    *s = signal;
                }
            }
            What::Works(w) => {
                let mut fits = w.work > 0;
                let mut had_work = w.deposit.is_some();
                if let (None, Kind::Machine(id)) = (w.deposit, node.kind) {
                    if let Some(number) = Option::<u16>::get(r)? {
                        had_work = true;
                        let m = content.machine(id).ok_or(Bad::Value)?;
                        let recipe = r.content_id(RecipeId::KIND, number).ok().map(RecipeId);
                        let then = if m.pattern > 1 { Vec::<u16>::get(r)? } else { vec![] };
                        // Never more than a pattern holds, nor one twice.
                        check(then.len() < 3 && (0..then.len()).all(|i| !then[..i].contains(&then[i])))?;
                        check(then.iter().all(|n| *n != number))?;
                        let then = then.into_iter().filter_map(|n| r.content_id(RecipeId::KIND, n).ok().map(RecipeId));
                        let then: Vec<RecipeId> = then.take(usize::from(m.pattern.max(1)) - 1).collect();
                        // A recipe can also be gone altogether.
                        if let Some(recipe) = recipe {
                            let chosen: Vec<RecipeId> = [recipe].into_iter().chain(then).collect();
                            match pattern(content, m, node.kind, &chosen) {
                                Ok(new) => (*w, fits) = (new, true),
                                Err(Refusal::NotPossibleHere {}) => {}
                                Err(_) => return Err(Bad::Value),
                            }
                        }
                    }
                }
                let speed;
                (node.on, speed) = <(bool, u8)>::get(r)?;
                check((1..=MOST_SPEED).contains(&u32::from(speed)))?;
                let (inputs, mut outputs) = (read_amounts(content, r)?, read_amounts(content, r)?);
                node.parked = read_solids(content, r)?;
                let job = match r.byte()? {
                    0 => Job::Idle,
                    1 => Job::Working,
                    2 => Job::Blocked,
                    _ => return Err(Bad::Value),
                };
                let taken = if job == Job::Idle { BTreeMap::new() } else { read_amounts(content, r)? };
                let left = if job == Job::Working { u64::get(r)? } else { 1 };
                check(left > 0)?;
                // Only a crafter with a recipe takes anything, and its runs always do.
                check(had_work || (inputs.is_empty() && outputs.is_empty() && job == Job::Idle))?;
                // Whether a run may have taken nothing is checked once the parts are read.
                if let Some(d) = w.deposit {
                    let dug = |i: &ItemId| *i == d.item || !is_solid(content, *i);
                    check(inputs.is_empty() && taken.is_empty() && outputs.keys().all(dug))?;
                    // Another liquid may run in since an update, or none.
                    let parts = &w.outputs;
                    let gone = outputs.extract_if(.., |i, _| !parts.iter().any(|p| p.item == *i)).collect();
                    park(&mut node.parked, gone)?;
                }
                if fits && all_in(&inputs, &w.inputs) && all_in(&taken, &w.inputs) && all_in(&outputs, &w.outputs) {
                    let amount = |from: &BTreeMap<ItemId, u32>, p: &Part| from.get(&p.item).copied().unwrap_or(0);
                    w.inputs.iter_mut().for_each(|p| (p.have, p.taken) = (amount(&inputs, p), amount(&taken, p)));
                    w.outputs.iter_mut().for_each(|p| p.have = amount(&outputs, p));
                    w.job = job;
                    if job == Job::Working {
                        // How long it can be at most is known once its parts are.
                        w.total = w.work;
                        w.run.start(now, left.min(w.work.saturating_mul(1000)));
                    }
                } else {
                    let watts = if let Kind::Machine(id) = node.kind { content.machine(id) } else { None };
                    *w = Works { deposit: w.deposit, ..works(watts.map_or(0, |m| m.power_w)) };
                    for amounts in [inputs, taken, outputs] {
                        park(&mut node.parked, amounts)?;
                    }
                }
                // What its speed parts allow is checked once they are read.
                if let (Some(most), Kind::Machine(id)) = (fastest(content, node.kind, BOOST_SLOTS as u32), node.kind) {
                    let curve = content.machine(id).map_or(&[][..], |m| &m.speed_curve);
                    w.set_speed(curve, speed.min(most));
                }
            }
            What::Engine(e) => {
                node.on = bool::get(r)?;
                let mut inside = read_amounts(content, r)?;
                node.parked = read_solids(content, r)?;
                e.parts_mut().for_each(|p| p.have = inside.remove(&p.item).unwrap_or(0));
                e.outputs.iter_mut().for_each(|p| p.have = inside.remove(&p.item).unwrap_or(0));
                park(&mut node.parked, inside)?;
                if let Some(item) = Option::<ItemId>::get(r)? {
                    check(content.item(item).is_some())?;
                    let left = u64::get(r)?;
                    check(left > 0)?;
                    // What burns is no longer inside: if it is no fuel any more, it goes out.
                    if let Some(i) = e.fuels.iter().position(|(p, _)| p.item == item) {
                        e.burning = Some(i as u8);
                        e.run.start(now, left.min(u64::from(e.fuels[i].1) * 100));
                    }
                }
            }
            What::Tank(t) => {
                let mut inside = read_amounts(content, r)?.into_iter();
                if let Some((item, n)) = inside.next() {
                    check(!is_solid(content, item) && inside.next().is_none())?;
                    (t.item, t.have) = (item, n.min(t.litres));
                    // The tank may have become smaller since.
                    if n > t.have {
                        park(&mut BTreeMap::new(), BTreeMap::from([(item, n - t.have)]))?;
                    }
                }
            }
            What::Store(s) if s.later => {}
            What::Store(s) => {
                let mut inside = read_amounts(content, r)?;
                // It was a tank before an update.
                park(&mut BTreeMap::new(), inside.extract_if(.., |i, _| !is_solid(content, *i)).collect())?;
                inside.into_iter().for_each(|(item, n)| s.add(item, n));
            }
            What::Junction(j) => {
                let (exits, sorts) = (usize::from(j.exits), !j.filters.is_empty());
                let (turn_in, order) = <(u8, Vec<u8>)>::get(r)?;
                let (held, filters) = <(Vec<Option<ItemId>>, Vec<Filter>)>::get(r)?;
                check(usize::from(turn_in) < node.ins.len().max(1))?;
                let mut sorted = order.clone();
                sorted.sort_unstable();
                check(sorted == j.order() && held.len() == exits)?;
                let shares = filters.iter().any(|f| matches!(f, Filter::Share { .. }));
                if shares {
                    let splits = matches!(node.kind, Kind::Junction(id) if
                        content.transport(id).is_some_and(|t| t.kind == TransportKind::Splitter));
                    let fit = |f: &Filter| match f {
                        Filter::Share { parts } => (1..=MOST_SHARE).contains(parts),
                        f => *f == Filter::Anything {},
                    };
                    check(splits && filters.len() == exits && filters.iter().all(fit))?;
                } else {
                    check(filters.len() == if sorts { exits } else { 0 })?;
                }
                j.order[..exits].copy_from_slice(&order);
                j.held[..exits].copy_from_slice(&held);
                (j.turn_in, j.filters) = (turn_in, filters);
                if shares {
                    let given = Vec::<u8>::get(r)?;
                    check(given.len() == exits && given.iter().enumerate().all(|(o, g)| *g <= j.share(o)))?;
                    j.given[..exits].copy_from_slice(&given);
                }
                let named =
                    j.filters.iter().filter_map(|f| if let Filter::Items { items } = f { Some(items) } else { None });
                let solid = |i: &ItemId| is_solid(content, *i);
                // More than may be named today is fine: the content may have changed.
                check(
                    j.held.iter().flatten().all(solid) && named.clone().all(|n| !n.is_empty() && n.iter().all(solid)),
                )?;
            }
        }
        node.fit(content, self.floor.clock.now);
        self.apply(content, Plan::Node(entity, Box::new(node)));
        Ok(())
    }
}

impl Wire for Pin {
    fn put(&self, out: &mut Vec<u8>) {
        (self.strain, self.broken).put(out);
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let (strain, broken): (u32, bool) = Wire::get(r)?;
        check(strain == 0 || !broken)?;
        Ok(Self { strain, broken })
    }
}

struct FlowBytes(Flows);

impl Wire for FlowBytes {
    fn put(&self, out: &mut Vec<u8>) {
        let f = &self.0;
        [f.extracted, f.made, f.used, f.burnt, f.put, f.taken].iter().for_each(|n| n.put(out));
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let mut next = || u64::get(r);
        Ok(Self(Flows {
            extracted: next()?,
            made: next()?,
            used: next()?,
            burnt: next()?,
            put: next()?,
            taken: next()?,
        }))
    }
}
