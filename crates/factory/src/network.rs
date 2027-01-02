//! One shaft network at a look: what it makes, what is asked of it, for how long the fuel lasts, why it broke, and what
//! would become of it if another were joined to it. Only answers: nothing here changes a factory.

use crate::node::{balance, Engine, Job, What, NONE};
use crate::site::Site;
use crate::slip::Slip;
use crate::{Factory, Power};
use ff_api::EntityId;
use ff_base::TICKS_PER_SECOND;
use ff_content::Content;
use std::collections::BTreeSet;

/// How a network does, the worst first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Strength {
    /// The safety pin broke: nothing turns until it is back.
    Broken,
    /// Nothing gives force now, so nothing turns. No pin suffers by it.
    Still,
    /// Less is there than is asked: all are slower, and the pin suffers.
    Short,
    /// There is enough, but a shaft can't carry what has to go through it: all are slower, and no pin suffers.
    Slips,
    /// Enough for what works now, but not if all its machines woke at once.
    Tight,
    Enough,
}

/// An engine, mill or wheel of a network.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Drive {
    pub entity: EntityId,
    /// In watts: what it can give now, and what it could if it were on and had its fuel.
    pub gives: u64,
    pub could: u64,
    /// So many percent of its full fire it burns now. 0 for water and wind.
    pub fire_pct: u8,
    /// Seconds for which the piece in the fire lasts, and those that wait behind it, as it burns now. `None` while it
    /// burns nothing: then what is left of a begun piece stays for later.
    pub piece_s: Option<u64>,
    pub stock_s: Option<u64>,
}

/// A machine, pump or yard that takes force.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Load {
    pub entity: EntityId,
    /// In watts: what it asks for now, and what it asks for when it works as it is set.
    pub asks: u64,
    pub most: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Network {
    pub strength: Strength,
    /// What its engines, mills and wheels can give now, and what stores add to that.
    pub made: u64,
    pub stored: u64,
    /// What is asked now, and if all its machines worked at once.
    pub asked: u64,
    pub most: u64,
    /// Seconds without a break with too little force, and after how many of them the pin breaks.
    pub strained_s: u32,
    pub breaks_after_s: u32,
    /// The shaft that slows it down, if one has to carry too much.
    pub slip: Option<Slip>,
    /// Seconds until the first fire goes out, as they burn now. `None` if none burns.
    pub fuel_s: Option<u64>,
    /// What towers and mill ponds hold, in joules, and for how many seconds that lasts as it is used now.
    pub charge: u64,
    pub most_charge: u64,
    pub charge_s: Option<u64>,
    /// In the order in which they were built.
    pub drives: Vec<Drive>,
    /// Those that ask for most first.
    pub loads: Vec<Load>,
    /// The load that was built last: mostly what was too much.
    pub newest: Option<EntityId>,
    /// Clutches that are open and would join something to it.
    pub open: Vec<EntityId>,
}

/// What a shaft between two things would do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Joined {
    /// Of both together.
    pub power: Power,
    pub strength: Strength,
    /// The pin would break after so many seconds; 0 at once. `None` too if a clutch opens by itself before that.
    pub breaks_in_s: Option<u32>,
}

impl Engine {
    /// Seconds for which what is in the fire, and what waits behind it, lasts at the pace of now.
    fn lasts(&self, now: u64) -> Option<(u64, u64)> {
        let second = self.run.pace * TICKS_PER_SECOND;
        if self.free || second == 0 {
            return None;
        }
        let piece = if self.burning.is_some() { self.run.left(now) } else { 0 };
        let stock: u64 = self.fuels.iter().map(|(p, ticks)| u64::from(p.have) * u64::from(*ticks) * 100).sum();
        Some((piece / second, stock / second))
    }
}

fn strength(power: Power, broken: bool, slips: bool) -> Strength {
    match power {
        _ if broken => Strength::Broken,
        Power { supply: 0, most, .. } if most > 0 => Strength::Still,
        p if p.supply < p.demand => Strength::Short,
        _ if slips => Strength::Slips,
        p if p.supply < p.most => Strength::Tight,
        _ => Strength::Enough,
    }
}

impl Site {
    /// Itself alone if it hangs on nothing.
    fn shafted(&self, entity: EntityId) -> Option<Vec<u32>> {
        let n = self.node(entity).ok()?;
        Some(match self.nodes[n].net {
            NONE => vec![n],
            k if self.nets[k].stale => self.joined(n).into_iter().collect(),
            k => self.nets[k].members.clone(),
        })
    }

    fn network(&self, content: &Content, entity: EntityId) -> Option<Network> {
        let now = self.floor.clock.now;
        let members = self.shafted(entity)?;
        let (mut drives, mut loads, mut open) = (vec![], vec![], BTreeSet::new());
        let (mut charge, mut most_charge, mut falls) = (0, 0, 0);
        for &n in &members {
            let node = &self.nodes[n];
            let entity = node.entity;
            let mut load = |asks: bool, most: u32| {
                let most = u64::from(most);
                loads.push(Load { entity, asks: if asks && node.on { most } else { 0 }, most });
            };
            match &node.what {
                What::Engine(e) => {
                    let lasts = e.lasts(now);
                    let fire = if node.net == NONE || lasts.is_none() { 0 } else { 100 - self.nets[node.net].spared };
                    drives.push(Drive {
                        entity,
                        gives: if node.on && e.fuelled() { e.watts.into() } else { 0 },
                        could: e.watts.into(),
                        fire_pct: if e.fuelled() { fire } else { 0 },
                        piece_s: lasts.map(|l| l.0),
                        stock_s: lasts.map(|l| l.1),
                    });
                }
                What::Works(w) if w.draw > 0 => load(w.job == Job::Working, w.draw),
                What::Pump(p) => load(true, p.watts),
                What::Store(s) if s.draw > 0 => load(true, s.draw),
                What::Tower(t) => {
                    charge += t.at(now) / TICKS_PER_SECOND;
                    most_charge += t.most / TICKS_PER_SECOND;
                    falls += t.flow;
                }
                _ => {}
            }
            for other in self.nodes[n].links.iter().map(|l| l.to) {
                if matches!(self.nodes[other].what, What::Clutch(_)) && !self.nodes[other].on {
                    open.insert(self.nodes[other].entity);
                }
            }
        }
        if drives.is_empty() && loads.is_empty() && most_charge == 0 && members.len() < 2 {
            return None;
        }
        drives.sort_unstable_by_key(|d| d.entity);
        loads.sort_unstable_by_key(|l| (std::cmp::Reverse((l.asks, l.most)), l.entity));
        let power = self.with_stores(members.iter());
        let made = drives.iter().map(|d| d.gives).sum();
        let pins = members.iter().map(|n| self.pin(&self.nodes[*n]));
        let (broken, strained_s) = pins.fold((false, 0), |(b, s), pin| (b || pin.broken, s.max(pin.strain)));
        let towers = members.iter().copied().filter_map(|n| match &self.nodes[n].what {
            What::Tower(t) if t.gives() > 0 => Some((n, t.gives())),
            _ => None,
        });
        let (towers, given): (Vec<u32>, Vec<u64>) = towers.unzip();
        let slip = self.slip(&members, &towers, &given).filter(|_| power.supply > 0 && !broken);
        Some(Network {
            strength: strength(power, broken, slip.is_some()),
            slip,
            made,
            stored: power.supply - made,
            asked: power.demand,
            most: power.most,
            strained_s,
            breaks_after_s: balance(content, "pin_breaks_after_seconds").unwrap_or(0),
            fuel_s: drives.iter().filter_map(|d| Some(d.piece_s? + d.stock_s?)).min(),
            charge,
            most_charge,
            charge_s: (falls < 0).then(|| charge / falls.unsigned_abs()),
            newest: loads.iter().map(|l| l.entity).max(),
            drives,
            loads,
            open: open.into_iter().collect(),
        })
    }
}

impl Factory {
    /// The network that something hangs on, or what it is alone. `None` for what has to do with no force. Walks through the
    /// whole network, so it is for one window, not for each picture.
    pub fn network(&self, content: &Content, entity: EntityId) -> Option<Network> {
        self.site_of(entity)?.network(content, entity)
    }

    /// What a shaft between these two would do, before it is laid. `None` if they hang together already, or are on two
    /// sites. It doesn't tell whether a shaft would slip.
    pub fn if_joined(&self, content: &Content, a: EntityId, b: EntityId) -> Option<Joined> {
        let site = self.site_of(a)?;
        let (one, other) = (site.shafted(a)?, site.shafted(b)?);
        if one.contains(&site.node(b).ok()?) {
            return None;
        }
        let both = || one.iter().chain(&other);
        let mut power = site.with_stores(both());
        // Towers give as much as is missing.
        let now = site.floor.clock.now;
        let spare = both().filter(|n| site.nodes[**n].on).map(|n| match &site.nodes[*n].what {
            What::Tower(t) => t.can_give(now).saturating_sub(t.gives()),
            _ => 0,
        });
        power.supply += spare.sum::<u64>().min(power.demand.saturating_sub(power.supply));
        let pin =
            both().map(|n| site.pin(&site.nodes[*n])).fold((false, 0), |(b, s), p| (b || p.broken, s.max(p.strain)));
        let strength = strength(power, pin.0, false);
        let opens = both().any(|n| site.nodes[*n].on && matches!(&site.nodes[*n].what, What::Clutch(c) if c.rank > 0));
        let breaks_in_s = (strength == Strength::Short && !opens).then(|| {
            let far_too_little = balance(content, "pin_breaks_below_pct").unwrap_or(0);
            if power.supply * 100 / power.demand < u64::from(far_too_little) {
                return 0;
            }
            (balance(content, "pin_breaks_after_seconds").unwrap_or(0) + 1).saturating_sub(pin.1)
        });
        Some(Joined { power, strength, breaks_in_s })
    }
}
