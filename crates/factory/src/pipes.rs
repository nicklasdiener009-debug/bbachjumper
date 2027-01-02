//! Pipes: what hangs together is a main, and once a second it shares out one liquid.
//!
//! A pipe itself holds nothing. Liquid is in the machines, which have room for at least two
//! runs and two seconds of work, and in tanks. All openings of a tank belong to one main,
//! those of a machine don't. A cross is a tank without room. A pump stands between two mains
//! and makes one body of them: see `sharing.rs`, also for heights. So everything about a main
//! follows from the pipes and from what is inside machines and tanks, and nothing of it is
//! saved.
//!
//! - A body carries what is in its tanks. If they are empty, it carries what the first machine
//!   has ready that gets to somebody who wants it or to a tank. Anything else has to wait, so
//!   liquids never mix.
//! - By-products go first, then what comes out of the ground, then what is in tanks. What is
//!   left over fills the tanks. Where by-products get to them, water from a spring fills
//!   them only to half, or the machines could not get rid of their waste and all would stop.
//!   Tanks that are fuller than that are used before the spring.
//! - Whoever lacks more gets more. Tanks on one main stand equally high.

use crate::flow::Tree;
use crate::node::{balance, Kind, Part, What};
use crate::sharing::{Body, End, Link, Member, Push, Role};
use crate::site::{ports_of, Built, Site};
use crate::PipeView;
use ff_api::{EntityId, PortRef};
use ff_base::TICKS_PER_SECOND;
use ff_content::{Content, Flow, ItemId, PortKind};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// All openings of a tank or a cross.
const WHOLE: u8 = u8::MAX;

/// Pipes, machines and tanks that hang together.
#[derive(Clone, Default)]
pub struct Main {
    pub(crate) pipes: Vec<EntityId>,
    /// Openings of machines, and whole tanks.
    pub(crate) spots: Vec<PortRef>,
    /// The lowest of them, also while `stale`.
    first: Option<PortRef>,
    /// The pumps with an opening here.
    pumps: Vec<u32>,
    /// Of the first main of a body.
    body: Option<Box<Body>>,
    stale: bool,
    /// The liquid in its own tanks.
    stored: Option<ItemId>,
    /// What went through in the last second, for the eye only.
    pub moved: Option<(ItemId, u32)>,
}

impl Site {
    pub(crate) fn spot(&self, port: PortRef) -> PortRef {
        let tank = self.node(port.entity).is_ok_and(|n| self.nodes[n].what.tank().is_some());
        PortRef { port: if tank { WHOLE } else { port.port }, ..port }
    }

    pub(crate) fn main_of(&self, port: PortRef) -> Option<&Main> {
        self.mains_at.get(&self.spot(port)).map(|k| &self.mains[*k])
    }

    /// The liquid in the tanks that hang together with this opening, also through pumps.
    pub(crate) fn stored(&self, port: PortRef) -> Option<ItemId> {
        let node = self.node(port.entity).ok()?;
        let mut mains: BTreeSet<u32> = self.mains_at.get(&self.spot(port)).copied().into_iter().collect();
        if matches!(self.nodes[node].what, What::Pump(_)) {
            mains.extend(self.sides(node).into_iter().flatten().map(|s| s.1));
        }
        if mains.is_empty() {
            return self.in_tank(node);
        }
        let bodies = mains.into_iter().map(|k| match self.mains[k].pumps.is_empty() {
            true => BTreeSet::from([k]),
            false => self.body_of(k),
        });
        bodies.flatten().find_map(|k| self.mains[k].stored)
    }

    /// Do the tanks of each body, also through pumps, hold one liquid at most?
    pub(crate) fn one_liquid_each(&self) -> bool {
        let mut seen = BTreeSet::new();
        (0..self.mains.len()).all(|k| {
            if seen.contains(&k) {
                return true;
            }
            let body = self.body_of(k);
            let spots = body.iter().flat_map(|k| &self.mains[*k].spots);
            let mut liquids = spots.filter_map(|s| self.in_tank(self.node(s.entity).ok()?));
            let first = liquids.next();
            let one = liquids.all(|l| Some(l) == first);
            seen.extend(body);
            one
        })
    }

    /// Where a yard joins tanks with different liquids, the one with the most stays and the
    /// others run out. Only a save from before yards had a tank can hold such a thing.
    pub(crate) fn settle_yards(&mut self) {
        let yards: Vec<PortRef> = (0..self.nodes.len())
            .filter(|n| matches!(self.nodes[*n].what, What::Store(_)) && self.nodes[*n].what.tank().is_some())
            .map(|n| PortRef { entity: self.nodes[n].entity, port: WHOLE })
            .collect();
        for yard in yards {
            let Some(k) = self.mains_at.get(&yard).copied() else { continue };
            let body = self.body_of(k);
            let nodes = |s: &Self, k: u32| -> BTreeSet<u32> {
                s.mains[k].spots.iter().filter_map(|spot| s.node(spot.entity).ok()).collect()
            };
            let all: BTreeSet<u32> = body.iter().flat_map(|k| nodes(self, *k)).collect();
            let mut held = BTreeMap::<ItemId, u64>::new();
            for tank in all.iter().filter_map(|n| self.nodes[*n].what.tank()).filter(|t| t.have > 0) {
                *held.entry(tank.item).or_default() += u64::from(tank.have);
            }
            let Some((stays, _)) = held.iter().max_by_key(|(item, n)| (**n, Reverse(**item))) else { continue };
            if held.len() < 2 {
                continue;
            }
            for n in all {
                let Some(tank) = self.nodes[n].what.tank_mut().filter(|t| t.have > 0 && t.item != *stays) else {
                    continue;
                };
                let (item, litres) = (tank.item, std::mem::take(&mut tank.have));
                self.spill(item, litres);
            }
            for k in body {
                self.mains[k].stored = nodes(self, k).into_iter().find_map(|n| self.in_tank(n));
            }
        }
    }

    /// The same without going through pumps.
    fn stored_here(&self, port: PortRef) -> Option<ItemId> {
        match self.main_of(port) {
            Some(main) => main.stored,
            None => self.in_tank(self.node(port.entity).ok()?),
        }
    }

    fn in_tank(&self, n: u32) -> Option<ItemId> {
        self.nodes[n].what.tank().filter(|t| t.have > 0).map(|t| t.item)
    }

    pub(crate) fn yard_tank(&self, entity: EntityId) -> Option<(Option<(ItemId, u32)>, u32)> {
        let What::Store(s) = &self.nodes[self.node(entity).ok()?].what else { return None };
        let t = Some(&s.tank).filter(|t| t.litres > 0)?;
        Some(((t.have > 0).then_some((t.item, t.have)), t.litres.saturating_sub(t.have)))
    }

    /// The tanks that hang on this one now hold this liquid, until they are looked at again.
    pub(crate) fn poured(&mut self, n: u32, item: ItemId) {
        let spot = PortRef { entity: self.nodes[n].entity, port: WHOLE };
        if let Some(k) = self.mains_at.get(&spot) {
            self.mains[*k].stored = Some(item);
        }
    }

    pub(crate) fn pipe_view(&self, end: PortRef) -> PipeView {
        let main = self.main_of(end);
        let moved = main.and_then(|m| m.moved).filter(|m| m.1 > 0);
        PipeView {
            network: main.and_then(|m| m.first).map_or(end.entity, |s| s.entity),
            liquid: moved.map(|m| m.0).or(main.and_then(|m| m.stored)),
            litres: moved.map_or(0, |m| m.1),
        }
    }

    pub(crate) fn link_pipe(&mut self, pipe: EntityId, a: PortRef, b: PortRef) {
        let ends = [self.spot(a), self.spot(b)];
        let stored = self.stored_here(a).or(self.stored_here(b));
        let found = ends.map(|s| self.mains_at.get(&s).copied());
        let k = match found {
            [None, None] => self.mains.insert(Main::default()),
            [Some(k), None] | [None, Some(k)] => k,
            [Some(k), Some(l)] if k == l => k,
            [Some(k), Some(l)] => {
                let k_is_larger = self.mains[k].spots.len() >= self.mains[l].spots.len();
                let (large, small) = if k_is_larger { (k, l) } else { (l, k) };
                let gone = self.mains.remove(small);
                gone.spots.iter().for_each(|s| _ = self.mains_at.insert(*s, large));
                self.mains[large].spots.extend(gone.spots);
                self.mains[large].pipes.extend(gone.pipes);
                self.mains[large].pumps.extend(gone.pumps);
                self.mains[large].first = self.mains[large].first.into_iter().chain(gone.first).min();
                large
            }
        };
        for spot in ends {
            if self.mains_at.insert(spot, k).is_none() {
                self.mains[k].spots.push(spot);
                if let Ok(n) = self.node(spot.entity) {
                    if matches!(self.nodes[n].what, What::Pump(_)) {
                        self.mains[k].pumps.push(n);
                    }
                }
                self.mains[k].first = Some(self.mains[k].first.map_or(spot, |f| f.min(spot)));
            }
        }
        self.mains[k].pipes.push(pipe);
        self.mains[k].stale = true;
        self.mains[k].stored = stored;
    }

    /// The pipe is gone from `built` already. What still hangs together is found anew.
    pub(crate) fn unlink_pipe(&mut self, a: PortRef) {
        let Some(k) = self.mains_at.get(&self.spot(a)).copied() else { return };
        // What hangs on it through pumps is no longer the same either.
        for (_, main) in self.mains[k].pumps.iter().flat_map(|n| self.sides(*n)).flatten().collect::<Vec<_>>() {
            self.mains[main].stale = true;
        }
        let old = self.mains.remove(k);
        old.spots.iter().for_each(|s| _ = self.mains_at.remove(s));
        for pipe in old.pipes {
            if let Some(Built::Pipe { from, to, .. }) = self.built.get(&pipe) {
                let (from, to) = (*from, *to);
                self.link_pipe(pipe, from, to);
            }
        }
    }

    /// A number for all that hangs together with this opening, also through pumps.
    pub(crate) fn body_at(&self, spot: PortRef) -> Option<u32> {
        let k = self.mains_at.get(&self.spot(spot))?;
        self.body_of(*k).first().copied()
    }

    /// The liquid that the tanks there hold right now.
    pub(crate) fn in_tanks(&self, spot: PortRef) -> Option<ItemId> {
        let body = self.body_of(*self.mains_at.get(&self.spot(spot))?);
        let spots = body.iter().flat_map(|k| &self.mains[*k].spots);
        spots.filter_map(|s| self.in_tank(self.node(s.entity).ok()?)).next()
    }

    /// The mains that hang together with this one through pumps, itself included.
    fn body_of(&self, k: u32) -> BTreeSet<u32> {
        let (mut all, mut todo) = (BTreeSet::from([k]), vec![k]);
        while let Some(k) = todo.pop() {
            for (_, main) in self.mains[k].pumps.iter().flat_map(|n| self.sides(*n)).flatten() {
                if all.insert(main) {
                    todo.push(main);
                }
            }
        }
        all
    }

    /// Of a pump the openings and mains before and behind it.
    fn sides(&self, n: u32) -> [Option<(PortRef, u32)>; 2] {
        let What::Pump(p) = &self.nodes[n].what else { return [None, None] };
        [p.inlet, p.outlet].map(|port| {
            let port = PortRef { entity: self.nodes[n].entity, port };
            Some((port, *self.mains_at.get(&port)?))
        })
    }

    /// Whether a liquid this machine waits for could be brought to it, were it not for its height: there is someone
    /// who gives it, and neither the push of the pipes nor a pump gets it up to the opening.
    pub(crate) fn too_high(&self, content: &Content, entity: EntityId, looks: &mut usize) -> bool {
        let Ok(node) = self.node(entity) else { return false };
        let height = |name| balance(content, name).map(|cm| i64::from(cm) * 10);
        let push = Push { push: height("pipe_push_cm"), suck: height("pump_suck_cm").unwrap_or(0) };
        let openings = PortRef { entity, port: 0 }..=PortRef { entity, port: u8::MAX };
        self.mains_at.range(openings).any(|(_, k)| {
            // The body of all that pumps join is kept by one of its mains.
            let mut bodies = self.body_of(*k).into_iter().filter_map(|k| self.mains[k].body.as_deref());
            bodies.next().is_some_and(|body| {
                *looks += body.members.len();
                self.out_of_reach(body, push, node)
            })
        })
    }

    /// The heights of a pipe here are new.
    pub(crate) fn measure(&mut self, port: PortRef) {
        if let Some(k) = self.mains_at.get(&self.spot(port)).copied() {
            self.mains[k].stale = true;
        }
    }

    fn members(
        &self,
        content: &Content,
        zone: usize,
        main: &Main,
        high: &BTreeMap<PortRef, i64>,
        same: &mut BTreeMap<PortRef, PortRef>,
    ) -> Vec<(PortRef, Member)> {
        let mut spots = main.spots.clone();
        spots.sort_unstable();
        let mut all: Vec<(PortRef, Member)> = Vec::with_capacity(spots.len());
        for spot in spots {
            let Ok(node) = self.node(spot.entity) else { continue };
            if matches!(self.nodes[node].what, What::Pump(_)) {
                continue;
            }
            let ports = ports_of(content, self.nodes[node].kind);
            let outs = || (0u8..).zip(ports).filter(|(_, p)| p.kind == PortKind::Pipe && p.flow == Flow::Out);
            let role = match ports.get(usize::from(spot.port)) {
                _ if spot.port == WHOLE => Role::Tank,
                Some(p) if p.flow == Flow::Out => {
                    Role::Out { slot: outs().take_while(|(i, _)| *i < spot.port).count(), of: outs().count() }
                }
                _ => Role::In,
            };
            let deep = match self.nodes[node].kind {
                Kind::Machine(id) if role != Role::In => content.machine(id).and_then(|m| m.floods),
                _ => None,
            };
            let high = high.get(&spot).copied().unwrap_or(0);
            // Two entrances of one machine on the same main bring no more than one.
            let twin = all.iter_mut().rev().take_while(|m| m.1.node == node).find(|m| m.1.role == Role::In);
            match twin.filter(|_| role == Role::In) {
                Some((first, twin)) => {
                    same.insert(spot, *first);
                    twin.high = twin.high.min(high);
                }
                None => all.push((spot, Member { node, role, zone, high, deep: deep.map(|f| f.deep_mm.into()) })),
            }
        }
        all
    }

    /// Finds anew what hangs together with this main. The first of its mains keeps it.
    fn gather(&mut self, content: &Content, k: u32) {
        let all = self.body_of(k);
        let mut mains: Vec<(PortRef, u32)> = all.iter().filter_map(|k| Some((self.mains[*k].first?, *k))).collect();
        mains.sort_unstable();
        let Some((first, keeper)) = mains.first().copied() else { return };
        let mut links: BTreeSet<u32> = BTreeSet::new();
        let mut heights: BTreeMap<PortRef, i64> = BTreeMap::new();
        for (_, k) in &mains {
            for pipe in &self.mains[*k].pipes {
                let Some(Built::Pipe { from, to, heights: (a, b), .. }) = self.built.get(pipe) else { continue };
                for (port, high) in [(*from, i64::from(*a)), (*to, i64::from(*b))] {
                    heights.entry(self.spot(port)).and_modify(|h| *h = high.min(*h)).or_insert(high);
                }
            }
            links.extend(&self.mains[*k].pumps);
        }
        let (mut members, mut same) = (vec![], BTreeMap::new());
        for (zone, (_, k)) in mains.iter().enumerate() {
            members.extend(self.members(content, zone, &self.mains[*k], &heights, &mut same));
        }
        // In the order of openings, also over several mains.
        members.sort_unstable_by_key(|m| m.0);
        let place = |main: u32| mains.iter().position(|m| m.1 == main);
        let mut pumps: Vec<(EntityId, Link)> = vec![];
        for n in links {
            let [Some((inlet, from)), Some((_, to))] = self.sides(n) else { continue };
            // One that gives back to where it takes from lifts nothing.
            if let (Some(from), Some(to)) = (place(from), place(to)) {
                if from != to {
                    let high = heights.get(&inlet).copied().unwrap_or(0);
                    pumps.push((inlet.entity, Link { node: n, from, to, high }));
                }
            }
        }
        pumps.sort_by_key(|p| p.0);
        // Each main's pipes as a tree over what stands on them: members and ends of pumps.
        let pipes = mains.iter().enumerate().map(|(zone, (_, k))| {
            let mut here: Vec<(PortRef, End)> = vec![];
            for (i, (spot, _)) in members.iter().enumerate().filter(|(_, m)| m.1.zone == zone) {
                here.push((*spot, End::Member(i)));
            }
            for (j, (entity, link)) in pumps.iter().enumerate() {
                let What::Pump(p) = &self.nodes[link.node].what else { continue };
                for (port, at, end) in [(p.inlet, link.from, End::Inlet(j)), (p.outlet, link.to, End::Outlet(j))] {
                    if at == zone {
                        here.push((PortRef { entity: *entity, port }, end));
                    }
                }
            }
            here.sort_unstable_by_key(|h| h.0);
            let places: BTreeMap<PortRef, usize> = here.iter().enumerate().map(|(v, h)| (h.0, v)).collect();
            let ends: Vec<End> = here.into_iter().map(|h| h.1).collect();
            let place = |port: PortRef| {
                let spot = self.spot(port);
                places.get(same.get(&spot).unwrap_or(&spot)).copied()
            };
            let lines = self.mains[*k].pipes.iter().filter_map(|pipe| match self.built.get(pipe) {
                Some(Built::Pipe { kind, from, to, .. }) => {
                    let a_second = content.transport(*kind).map_or(0, |t| u64::from(t.litres_per_min / 60));
                    Some((place(*from)?, place(*to)?, a_second))
                }
                _ => None,
            });
            let tree = Tree::new(ends.len(), &lines.collect::<Vec<_>>());
            (tree, ends)
        });
        let pipes = pipes.collect();
        let body = Body {
            mains: mains.iter().map(|m| m.1).collect(),
            first,
            members: members.into_iter().map(|m| m.1).collect(),
            pumps: pumps.into_iter().map(|p| p.1).collect(),
            pipes,
        };
        for k in &all {
            (self.mains[*k].stale, self.mains[*k].body) = (false, None);
        }
        self.mains[keeper].body = Some(Box::new(body));
    }

    /// The last thing in every tick: each body has one tick in every second.
    pub(crate) fn share_out(&mut self, content: &Content) {
        let phase = self.floor.clock.now % TICKS_PER_SECOND;
        for k in 0..self.mains.len() {
            if self.mains[k].stale {
                self.gather(content, k);
            }
        }
        let is_due = |b: &Body| u64::from(b.first.entity.0) % TICKS_PER_SECOND == phase;
        let bodies = (0..self.mains.len()).filter_map(|k| Some((self.mains[k].body.as_ref()?.first, k)));
        let mut due: Vec<(PortRef, u32)> =
            bodies.filter(|(_, k)| self.mains[*k].body.as_ref().is_some_and(|b| is_due(b))).collect();
        // Two bodies can lead into one machine.
        due.sort_unstable();
        let height = |name| balance(content, name).map(|cm| i64::from(cm) * 10);
        let push = Push { push: height("pipe_push_cm"), suck: height("pump_suck_cm").unwrap_or(0) };
        for (_, k) in due {
            let Some(body) = self.mains[k].body.take() else { continue };
            let moved = self.share_one(&body, push);
            for (zone, k) in body.mains.iter().enumerate() {
                self.mains[*k].stored = None;
                let litres = |all: &Vec<u64>| u32::try_from(all[zone]).unwrap_or(u32::MAX);
                self.mains[*k].moved = moved.as_ref().map(|(item, all)| (*item, litres(all)));
            }
            for m in &body.members {
                if let Some(item) = self.in_tank(m.node).filter(|_| m.role == Role::Tank) {
                    self.mains[body.mains[m.zone]].stored = Some(item);
                }
            }
            self.mains[k].body = Some(body);
        }
    }

    /// What this machine makes for this opening.
    pub(crate) fn made(&mut self, n: u32, slot: usize, of: usize) -> impl Iterator<Item = &mut Part> {
        let outputs = match &mut self.nodes[n].what {
            What::Works(w) => w.outputs.as_mut_slice(),
            _ => &mut [],
        };
        outputs.iter_mut().filter(|p| p.liquid).skip(slot).step_by(of.max(1))
    }

    pub(crate) fn used(&mut self, n: u32, item: ItemId) -> Option<&mut Part> {
        match &mut self.nodes[n].what {
            What::Works(w) => w.inputs.iter_mut().find(|p| p.item == item),
            What::Engine(e) => e.parts_mut().find(|p| p.item == item),
            _ => None,
        }
    }

    pub(crate) fn lacks(&self, n: u32, item: ItemId) -> u64 {
        let part = match &self.nodes[n].what {
            What::Works(w) => w.inputs.iter().find(|p| p.item == item),
            What::Engine(e) => e.parts().find(|p| p.item == item),
            _ => None,
        };
        part.map_or(0, |p| p.holds().saturating_sub(p.have).into())
    }
}

#[cfg(feature = "campaign-test")]
impl crate::Factory {
    /// Bulk supply for server tests. Only a real empty tank, before connecting the pipe.
    pub fn stock_tank(&mut self, entity: EntityId, item: ItemId) {
        let site = self.sites.iter_mut().find(|s| s.built.contains_key(&entity)).unwrap();
        let n = site.node(entity).unwrap();
        let What::Tank(tank) = &mut site.nodes[n].what else { panic!("expected a tank") };
        assert_eq!(tank.have, 0);
        tank.item = item;
        tank.have = tank.litres;
    }
}
