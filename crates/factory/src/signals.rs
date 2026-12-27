//! Levers, watchers and signal gates, and the ropes between them.
//!
//! - A lever, watcher or gate is on or off. A watcher looks at one thing, a gate at up to
//!   [`MOST_INPUTS`] others.
//! - Whatever has a switch can hang on ropes too. Then the signals work that switch: it is on only
//!   while all of them are. Without ropes it stays as it was left.
//! - Four times a second all signals of a site move on by one step at once, from what they were
//!   before. So nothing depends on an order, and a circle of gates blinks instead of hanging.
//! - One that watches nothing, or has no input, is off.

use crate::belt::Belt;
use crate::clock::NEVER;
use crate::node::{stack, Clutch, Job, What};
use crate::site::{Built, Plan, Site};
use crate::Factory;
use ff_api::{EntityId, Refusal, Signal, TeamId, MOST_INPUTS};
use ff_content::{Content, ItemId};
use std::collections::BTreeSet;

/// So many ticks from one step to the next.
const STEP: u64 = 5;

/// The ropes by the places of things in the lists, so that a step looks nothing up. Found anew after any rope
/// has changed, and no part of the state.
#[derive(Clone, Default)]
pub struct Wiring {
    /// The node that something is tied to, and where its part of `from` ends.
    ends: Vec<(u32, usize)>,
    from: Vec<Source>,
}

#[derive(Clone, Copy)]
enum Source {
    Node(u32),
    Belt(u32),
}

/// What the ropes of one thing are, for whoever shows it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Signals {
    /// Of a watcher or gate.
    pub signal: Option<Signal>,
    pub on: bool,
    pub inputs: Vec<EntityId>,
    pub outputs: Vec<EntityId>,
}

impl What {
    pub(crate) fn has_switch(&self) -> bool {
        matches!(self, Self::Works(_) | Self::Engine(_) | Self::Tower(_) | Self::Clutch(_) | Self::Pump(_))
    }
    fn gives_signal(&self) -> bool {
        matches!(self, Self::Lever | Self::Watcher(_) | Self::Gate(_))
    }
}

/// Whether this kind of thing can wait for this signal.
pub fn fits(what: &What, signal: Signal) -> bool {
    use Signal::*;
    match what {
        What::Watcher(_) => matches!(signal, Full {} | Empty {} | Carries { .. } | Works {}),
        What::Gate(_) => matches!(signal, All {} | Any {} | Neither {}),
        _ => false,
    }
}

impl Factory {
    /// The ropes that end at this: from where, and whether each says "on". One from a lever, watcher or gate says
    /// what that says, one to a watcher what the watcher makes of it. Costs no look through the other ropes.
    pub fn inputs(&self, entity: EntityId) -> impl Iterator<Item = (EntityId, bool)> + '_ {
        let site = self.site_of(entity);
        let from = site.and_then(|s| Some((s, s.ropes.get(&entity)?)));
        from.into_iter().flat_map(move |(site, from)| {
            let on = |e: EntityId| site.node(e).ok().map(|n| &site.nodes[n]);
            let target = on(entity).is_some_and(|n| n.on);
            from.iter().map(move |&e| (e, on(e).filter(|n| n.what.gives_signal()).map_or(target, |n| n.on)))
        })
    }

    /// What a watcher or gate waits for.
    pub fn waits_for(&self, entity: EntityId) -> Option<Signal> {
        let site = self.site_of(entity)?;
        match site.nodes[site.node(entity).ok()?].what {
            What::Watcher(s) | What::Gate(s) => Some(s),
            _ => None,
        }
    }

    /// `None` when it neither gives a signal nor can hang on one.
    pub fn signals(&self, entity: EntityId) -> Option<Signals> {
        let site = self.site_of(entity)?;
        let node = &site.nodes[site.node(entity).ok()?];
        let signal = match node.what {
            What::Watcher(s) | What::Gate(s) => Some(s),
            What::Lever => None,
            _ if node.what.has_switch() => None,
            _ => return None,
        };
        let inputs = site.ropes.get(&entity).into_iter().flatten().copied().collect();
        let outputs = site.ropes.iter().filter(|(_, from)| from.contains(&entity)).map(|(to, _)| *to).collect();
        Some(Signals { signal, on: node.on, inputs, outputs })
    }
}

impl Site {
    /// Before a tick: the next step of all signals. Says whether it threw a switch.
    pub(crate) fn step_signals(&mut self, content: &Content) -> bool {
        if self.ropes.is_empty() || !(self.floor.clock.now + 1).is_multiple_of(STEP) {
            return false;
        }
        let wiring = self.wiring.take().unwrap_or_else(|| self.find_wiring());
        let says = |from: &Source| matches!(from, Source::Node(n) if self.nodes[*n].on);
        let (mut turned, mut start) = (vec![], 0);
        for &(n, end) in &wiring.ends {
            let from = &wiring.from[start..end];
            start = end;
            let node = &self.nodes[n];
            let on = match node.what {
                What::Watcher(signal) => from.iter().any(|s| self.sees(content, *s, signal)),
                What::Gate(Signal::Any {}) => from.iter().any(says),
                What::Gate(Signal::Neither {}) => !from.iter().any(says),
                _ => from.iter().all(says),
            };
            // A clutch that opened by itself for want of power: only a player closes it again. One that a signal or a
            // hand opened, the signal closes.
            let stays = on && matches!(node.what, What::Clutch(Clutch { tripped: true, .. }));
            if on != node.on && !stays {
                turned.push((n, on));
            }
        }
        self.wiring = Some(wiring);
        let mut threw = false;
        for (n, on) in turned {
            if self.nodes[n].what.gives_signal() {
                self.nodes[n].on = on;
            } else {
                self.apply(content, Plan::Switch(n, on));
                threw = true;
            }
        }
        threw
    }

    fn find_wiring(&self) -> Wiring {
        let mut all = Wiring::default();
        for (to, from) in &self.ropes {
            let Ok(n) = self.node(*to) else { continue };
            all.from.extend(from.iter().filter_map(|e| match self.built.get(e)? {
                Built::Node(n) => Some(Source::Node(*n)),
                Built::Belt { at, .. } => Some(Source::Belt(*at)),
                _ => None,
            }));
            all.ends.push((n, all.from.len()));
        }
        all
    }

    fn sees(&self, content: &Content, from: Source, signal: Signal) -> bool {
        let now = self.floor.clock.now;
        let node = match from {
            Source::Node(n) => &self.nodes[n],
            Source::Belt(at) => return belt_shows(&self.floor.belts[at], now, signal),
        };
        match (signal, &node.what) {
            (Signal::Carries { item }, _) => {
                let mut found = false;
                crate::site::each_held(node, false, &mut |i, _| found |= item.is_none_or(|want| want == i));
                found
            }
            (Signal::Full {}, What::Store(s)) if s.slots > 0 => {
                let used = |&(item, n): &(ItemId, u32)| u64::from(n.div_ceil(stack(content, item)));
                s.items.iter().map(used).sum::<u64>() >= u64::from(s.slots)
            }
            (Signal::Full {}, What::Tank(t)) => t.have >= t.litres,
            (Signal::Full {}, What::Tower(t)) => t.at(now) >= t.most,
            (Signal::Full {}, What::Works(w)) => w.job == Job::Blocked && !w.has_room(),
            (Signal::Empty {}, What::Store(s)) => s.items.is_empty() && s.tank.have == 0,
            (Signal::Empty {}, What::Tank(t)) => t.have == 0,
            (Signal::Empty {}, What::Tower(t)) => t.at(now) == 0,
            (Signal::Empty {}, What::Works(w)) => w.work > 0 && w.job == Job::Idle && !w.supplied(),
            (Signal::Empty {}, What::Engine(e)) => !e.free && e.parts().any(|p| p.have == 0),
            (Signal::Works {}, What::Works(_)) => self.works_now(node),
            (Signal::Works {}, What::Engine(e)) => node.on && (e.free || e.burning.is_some()),
            _ => false,
        }
    }

    fn team_of(&self, entity: EntityId) -> Option<TeamId> {
        match self.built.get(&entity)? {
            Built::Node(n) => Some(self.nodes[*n].team),
            Built::Belt { at, .. } => Some(self.nodes[self.floor.belts[*at].from].team),
            Built::Shaft { .. } | Built::Pipe { .. } => None,
        }
    }

    pub(crate) fn may_wire(&self, from: EntityId, to: EntityId, on: bool) -> Result<(), Refusal> {
        let known = |e| if self.built.contains_key(&e) { Ok(()) } else { Err(Refusal::NoSuchThing {}) };
        known(from)?;
        known(to)?;
        let inputs = self.ropes.get(&to);
        if from == to || inputs.is_some_and(|i| i.contains(&from)) == on {
            return Err(Refusal::Invalid {});
        }
        if !on {
            return Ok(());
        }
        let target = &self.nodes[self.node(to)?].what;
        let source = match self.built.get(&from) {
            Some(Built::Node(n)) => Some(&self.nodes[*n].what),
            Some(Built::Belt { .. }) => None,
            _ => return Err(Refusal::NotPossibleHere {}),
        };
        let fits = match target {
            What::Watcher(_) => match source {
                None | Some(What::Store(_) | What::Works(_) | What::Engine(_) | What::Tower(_)) => true,
                // Not the crossing of pipes, which holds nothing.
                Some(What::Tank(t)) => t.litres > 0,
                _ => false,
            },
            t => (matches!(t, What::Gate(_)) || t.has_switch()) && source.is_some_and(What::gives_signal),
        };
        if !fits {
            return Err(Refusal::NotPossibleHere {});
        }
        if self.team_of(from) != self.team_of(to) {
            return Err(Refusal::NotYours {});
        }
        // A watcher lets go of what it watched before.
        if !matches!(target, What::Watcher(_)) && inputs.is_some_and(|i| i.len() >= MOST_INPUTS) {
            return Err(Refusal::NoRoom {});
        }
        Ok(())
    }

    pub(crate) fn wire(&mut self, from: EntityId, to: EntityId, on: bool) {
        if !on {
            return self.cut(from, to);
        }
        self.wiring = None;
        let watches = self.node(to).is_ok_and(|n| matches!(self.nodes[n].what, What::Watcher(_)));
        let inputs = self.ropes.entry(to).or_default();
        if watches {
            inputs.clear();
        }
        inputs.insert(from);
    }

    fn cut(&mut self, from: EntityId, to: EntityId) {
        self.wiring = None;
        let Some(inputs) = self.ropes.get_mut(&to) else { return };
        if inputs.remove(&from) && inputs.is_empty() {
            self.ropes.remove(&to);
            self.silence(to);
        }
    }

    /// Without an input it says nothing.
    fn silence(&mut self, entity: EntityId) {
        if let Ok(n) = self.node(entity) {
            if self.nodes[n].what.gives_signal() {
                self.nodes[n].on = false;
            }
        }
    }

    /// Something goes, and with it all its ropes. `heir`: what is watched in its place, as the new belt is
    /// where an old one lay.
    pub(crate) fn untie(&mut self, entity: EntityId, heir: Option<EntityId>) {
        if self.ropes.is_empty() {
            return;
        }
        if self.ropes.remove(&entity).is_some() {
            self.wiring = None;
        }
        let has = |from: &BTreeSet<EntityId>| from.contains(&entity);
        let hang: Vec<EntityId> = self.ropes.iter().filter(|(_, from)| has(from)).map(|(to, _)| *to).collect();
        for to in hang {
            self.wiring = None;
            match (heir, self.ropes.get_mut(&to)) {
                (Some(heir), Some(from)) => {
                    from.remove(&entity);
                    from.insert(heir);
                }
                _ => self.cut(entity, to),
            }
        }
    }
}

fn belt_shows(belt: &Belt, now: u64, signal: Signal) -> bool {
    match signal {
        // One that is only busy has as many goods on it, but its first is never kept waiting.
        Signal::Full {} => belt.free() == NEVER && belt.ready() <= now,
        Signal::Empty {} => belt.first().is_none(),
        Signal::Carries { item: None } => belt.first().is_some(),
        Signal::Carries { item: Some(item) } => belt.items(now).any(|(i, _)| i == item),
        _ => false,
    }
}
