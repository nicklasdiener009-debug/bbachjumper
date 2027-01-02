//! Which machines hang together on shafts, and how fast their network lets them work.

use crate::node::{balance, Job, Link, Node, What, NONE};
use crate::site::Site;
use crate::{Kind, Power};
use ff_api::EntityId;
use ff_base::TICKS_PER_SECOND;
use ff_content::Content;
use std::collections::BTreeSet;

/// The safety pin of a network. When it breaks, everything stands still until a player puts
/// it back.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Pin {
    /// Seconds in a row with too little power.
    pub strain: u32,
    pub broken: bool,
}

/// Machines and gearboxes joined by shafts.
#[derive(Clone, Default)]
pub struct Net {
    /// Its smallest entity. Decides the tick of each second at which it is weighed.
    pub id: EntityId,
    pub members: Vec<u32>,
    pub pct: u8,
    /// Somebody draws power, so generators burn fuel.
    pub drawn: bool,
    /// So many percent of their full fire the engines that burn something are spared: water and
    /// wind give first, and the fires share the rest. Saves from before this have 0.
    pub spared: u8,
    /// While it is stale the nodes hold this, each for itself: they may be in different
    /// networks when it is settled.
    pub pin: Pin,
    /// Shafts have changed: `settle` weighs it before the next tick. Until then `pct` and
    /// `drawn` are out of date, and they decide nothing.
    pub stale: bool,
    /// Shafts are gone: it may have fallen apart, and some members may no longer exist.
    pub torn: bool,
}

impl Node {
    /// What it alone adds to its network; of a store for force nothing.
    pub(crate) fn weight(&self) -> Power {
        let load = |most: u32, asks: bool| {
            let most = u64::from(most);
            Power { most, demand: if asks { most } else { 0 }, ..Power::default() }
        };
        match &self.what {
            What::Works(w) => load(w.draw, self.on && w.job == Job::Working),
            What::Pump(p) => load(p.watts, self.on),
            What::Store(s) => load(s.draw, self.on),
            What::Engine(e) if self.on && e.fuelled() => Power { supply: e.watts.into(), ..Power::default() },
            _ => Power::default(),
        }
    }
}

impl Site {
    /// Once a second for each network: compares what is drawn with what is supplied.
    pub(crate) fn weigh_due(&mut self, content: &Content) {
        let phase = self.floor.clock.now % TICKS_PER_SECOND;
        for k in 0..self.nets.len() {
            let net = &self.nets[k];
            if u64::from(net.id.0) % TICKS_PER_SECOND == phase
                && !net.members.is_empty()
                && !net.stale
                && self.weigh(content, k, 1)
            {
                self.repace_net(k);
            }
        }
    }

    fn sum<'a>(&self, members: impl Iterator<Item = &'a u32>) -> Power {
        members.fold(Power::default(), |sum, n| {
            let one = self.nodes[*n].weight();
            Power { supply: sum.supply + one.supply, demand: sum.demand + one.demand, most: sum.most + one.most }
        })
    }

    /// Whether a store that works by force has all of it. A plain one always has.
    pub(crate) fn powered(&self, entity: EntityId) -> bool {
        let Ok(n) = self.node(entity) else { return false };
        match &self.nodes[n].what {
            What::Store(s) if s.draw > 0 => {
                let net = self.nodes[n].net;
                net != NONE && self.nets[net].pct == 100 && self.nets[net].drawn
            }
            _ => true,
        }
    }

    pub(crate) fn power(&self, entity: EntityId) -> Option<Power> {
        let n = self.node(entity).ok()?;
        match self.nodes[n].net {
            NONE => None,
            // Its list can be out of date.
            // One that hangs on nothing any more is in no network, though not yet taken out.
            k if self.nets[k].stale => {
                let joined = self.joined(n);
                (joined.len() > 1).then(|| self.with_stores(joined.iter()))
            }
            k => Some(self.with_stores(self.nets[k].members.iter())),
        }
    }

    pub(crate) fn with_stores<'a>(&self, members: impl Iterator<Item = &'a u32> + Clone) -> Power {
        let mut sum = self.sum(members.clone());
        sum.supply += members
            .map(|&n| match &self.nodes[n].what {
                What::Tower(t) => t.gives(),
                _ => 0,
            })
            .sum::<u64>();
        sum
    }

    /// The towers of a network, the mill ponds first, each kind in the order of entities.
    fn towers(&self, k: u32) -> Vec<u32> {
        let members = self.nets[k].members.iter().copied();
        let mut towers: Vec<u32> = members.filter(|&n| matches!(self.nodes[n].what, What::Tower(_))).collect();
        towers.sort_by_key(|&n| {
            let pond = matches!(&self.nodes[n].what, What::Tower(t) if t.inflow > 0);
            (!pond, self.nodes[n].entity)
        });
        towers
    }

    /// What each tower gives for this shortage, and what they give together.
    fn draw_on(&self, towers: &[u32], short: u64) -> (Vec<u64>, u64) {
        let now = self.floor.clock.now;
        let mut left = short;
        let given = towers.iter().map(|&n| {
            let give = match &self.nodes[n].what {
                What::Tower(t) if self.nodes[n].on => t.can_give(now).min(left),
                _ => 0,
            };
            left -= give;
            give
        });
        let given = given.collect();
        (given, short - left)
    }

    /// Sets how fast each tower fills or empties until the next weighing. Gives back how much
    /// they take from the generators.
    fn move_towers(
        &mut self,
        towers: &[u32],
        given: &[u64],
        arrives: Option<&[u64]>,
        mut surplus: u64,
        broken: bool,
    ) -> u64 {
        let now = self.floor.clock.now;
        let mut taken = 0;
        for (i, (&n, &give)) in towers.iter().zip(given).enumerate() {
            let want = if broken { 0 } else { arrives.map_or_else(|| self.wants(n), |a| a[i]) };
            let node = &mut self.nodes[n];
            let on = node.on;
            let What::Tower(t) = &mut node.what else { continue };
            let take = want.min(surplus);
            surplus -= take;
            taken += take;
            let inflow = if on { i64::from(t.inflow) } else { 0 };
            let give = if broken { 0 } else { give as i64 };
            t.set(now, inflow + take as i64 - give);
        }
        taken
    }

    /// What a tower would take in now.
    fn wants(&self, n: u32) -> u64 {
        match &self.nodes[n].what {
            What::Tower(t) if self.nodes[n].on && t.at(self.floor.clock.now) < t.most => t.max_in.into(),
            _ => 0,
        }
    }

    /// The closed clutch of a network that has to open next.
    fn first_to_open(&self, k: u32) -> Option<u32> {
        let ranked = self.nets[k].members.iter().filter_map(|&n| match self.nodes[n].what {
            What::Clutch(c) if c.rank > 0 && self.nodes[n].on => Some((c.rank, self.nodes[n].entity, n)),
            _ => None,
        });
        ranked.min().map(|(.., n)| n)
    }

    /// Gives back whether anything changed for its machines. `seconds` have passed since the
    /// last time.
    fn weigh(&mut self, content: &Content, k: u32, seconds: u32) -> bool {
        let Power { supply: made, demand, .. } = self.sum(self.nets[k].members.iter());
        let towers = self.towers(k);
        let (given, stored) = self.draw_on(&towers, demand.saturating_sub(made));
        let supply = made + stored;
        let mut pin = self.nets[k].pin;
        // A ranked clutch drops its part of the network before the pin suffers. While the team
        // is away no pin suffers, so none opens.
        let team = self.nets[k].members.first().map(|n| self.nodes[*n].team);
        let online = team.is_some_and(|t| self.online.contains(&t));
        let short = !pin.broken && supply > 0 && supply < demand;
        let open = if short && online { self.first_to_open(k) } else { None };
        // A shaft that would have to carry too much slips. That wears no pin.
        let slip = if supply > 0 && !pin.broken { self.slip(&self.nets[k].members, &towers, &given) } else { None };
        let slip = slip.map_or(100, |s| u64::from(s.pct));
        let mut pct = 0;
        if !pin.broken {
            // Without any supply nothing turns, so nothing strains.
            if supply == 0 || supply >= demand {
                pin.strain = 0;
                pct = if supply == 0 { 0 } else { slip };
            } else {
                pct = supply * 100 / demand;
                if open.is_none() && online {
                    pin.strain = pin.strain.saturating_add(seconds);
                    let far_too_little = balance(content, "pin_breaks_below_pct").is_some_and(|p| pct < u64::from(p));
                    let too_long = balance(content, "pin_breaks_after_seconds").is_some_and(|s| pin.strain > s);
                    pin.broken = far_too_little || too_long;
                } else {
                    pin.strain = 0;
                }
                pct = pct.min(slip).max(1);
            }
        }
        if pin.broken {
            (pin.strain, pct) = (0, 0);
        }
        // A tower gets no more than its shafts have room for.
        let surplus = made.saturating_sub(demand);
        let arrives = if surplus > 0 && !pin.broken {
            let wants: Vec<u64> = towers.iter().map(|&n| self.wants(n)).collect();
            self.arrives(&self.nets[k].members, &towers, &wants, surplus, slip)
        } else {
            None
        };
        let charging = self.move_towers(&towers, &given, arrives.as_deref(), surplus, pin.broken);
        let new = (pct as u8, (demand > 0 || charging > 0) && !pin.broken);
        let spared = self.spared(k, made, (demand * slip).div_ceil(100) + charging);
        let net = &mut self.nets[k];
        let changed = (net.pct, net.drawn) != new;
        (net.pct, net.drawn) = new;
        net.pin = pin;
        if std::mem::replace(&mut net.spared, spared) != spared && !changed {
            self.repace_fires(k);
        }
        if let Some(n) = open {
            self.nodes[n].on = false;
            if let What::Clutch(c) = &mut self.nodes[n].what {
                c.tripped = true;
            }
            self.coupled(n, false);
        }
        changed
    }

    /// How much less than at full fire the engines with fuel have to burn, in steps of 5 percent,
    /// so that they don't change with every small machine.
    fn spared(&self, k: u32, made: u64, asked: u64) -> u8 {
        let nodes = self.nets[k].members.iter().map(|&n| &self.nodes[n]);
        let fires = nodes.filter_map(|node| match &node.what {
            What::Engine(e) if node.on && !e.free && e.fuelled() => Some(u64::from(e.watts)),
            _ => None,
        });
        let fires: u64 = fires.sum();
        if fires == 0 || asked == 0 {
            return 0;
        }
        let asked = asked.saturating_sub(made.saturating_sub(fires)).min(fires);
        100 - (asked * 20).div_ceil(fires) as u8 * 5
    }

    fn repace_fires(&mut self, k: u32) {
        let members = std::mem::take(&mut self.nets[k].members);
        for &n in &members {
            if matches!(&self.nodes[n].what, What::Engine(e) if !e.free) {
                self.repace(n);
            }
        }
        self.nets[k].members = members;
    }

    /// How much of its force gets to a node, in percent.
    pub(crate) fn force(&self, n: u32) -> u8 {
        match self.nodes[n].net {
            NONE => 0,
            k if self.nodes[n].on => self.nets[k].pct,
            _ => 0,
        }
    }

    /// Before the shafts of a network change, or when a switch has: weighed before the next tick.
    pub(crate) fn touch(&mut self, k: u32) {
        let net = &mut self.nets[k];
        if !std::mem::replace(&mut net.stale, true) && net.pin != Pin::default() {
            net.members.iter().for_each(|n| self.nodes[*n].pin = net.pin);
        }
    }

    /// Of the network of a node.
    pub(crate) fn pin(&self, node: &Node) -> Pin {
        match node.net {
            NONE => Pin::default(),
            k if self.nets[k].stale => node.pin,
            k => self.nets[k].pin,
        }
    }

    pub(crate) fn pin_is_broken(&self, n: u32) -> bool {
        match self.nodes[n].net {
            NONE => false,
            k if self.nets[k].stale => self.joined(n).iter().any(|n| self.nodes[*n].pin.broken),
            k => self.nets[k].pin.broken,
        }
    }

    /// The next tick weighs the network, so with a load that is still too high it can break
    /// again at once.
    pub(crate) fn reset_pin(&mut self, n: u32) {
        let k = self.nodes[n].net;
        if k != NONE {
            self.touch(k);
            self.joined(n).into_iter().for_each(|n| self.nodes[n].pin = Pin::default());
        }
    }

    /// Whether a player can put a pin back here.
    pub(crate) fn holds_pin(&self, n: u32) -> bool {
        matches!(self.nodes[n].kind, Kind::Junction(_)) || matches!(self.nodes[n].what, What::Engine(_))
    }

    pub(crate) fn break_pin(&mut self, n: u32) {
        let k = self.nodes[n].net;
        if k != NONE {
            self.touch(k);
            let broken = Pin { strain: 0, broken: true };
            self.joined(n).into_iter().for_each(|n| self.nodes[n].pin = broken);
        }
    }

    /// All nodes that hang together with this one, also before the network is settled.
    pub(crate) fn joined(&self, n: u32) -> BTreeSet<u32> {
        let mut found = BTreeSet::from([n]);
        let mut open = vec![n];
        while let Some(n) = open.pop() {
            if !self.is_open(n) {
                open.extend(self.nodes[n].links.iter().map(|l| l.to).filter(|l| !self.is_open(*l) && found.insert(*l)));
            }
        }
        found
    }

    pub(crate) fn repace_net(&mut self, k: u32) {
        let members = std::mem::take(&mut self.nets[k].members);
        members.iter().for_each(|n| self.repace(*n));
        self.nets[k].members = members;
    }

    /// Lets a machine go on at the pace that its switch and its network now allow.
    pub(crate) fn repace(&mut self, n: u32) {
        let node = &mut self.nodes[n];
        let (pct, drawn, load) = match node.net {
            NONE => (0, false, 0),
            k => (self.nets[k].pct, self.nets[k].drawn, 100 - u64::from(self.nets[k].spared)),
        };
        let now = self.floor.clock.now;
        match &mut node.what {
            What::Works(w) => {
                let pct = if w.watts == 0 { 100 } else { u64::from(pct) };
                let pace = if node.on { pct * u64::from(w.speed) * u64::from(w.gain) * w.rate } else { 0 };
                if pace != w.run.pace {
                    w.pass(now);
                    let running = w.job == Job::Working;
                    w.run.set_pace(now, pace, running);
                    if running {
                        self.floor.clock.call(n, w.run.done);
                    }
                    w.note(now);
                }
            }
            What::Engine(e) => {
                let pace = if node.on && drawn && !e.free { (u64::from(e.burns) * load).div_ceil(100) } else { 0 };
                if pace != e.run.pace {
                    e.run.set_pace(now, pace, e.burning.is_some());
                    self.floor.clock.call(n, now + 1);
                }
            }
            // In a network it is weighed with it; alone only its river fills it.
            What::Tower(t) if node.net == NONE => t.set(now, if node.on { t.inflow.into() } else { 0 }),
            _ => {}
        }
    }

    /// Hangs on nothing that force goes through, whether or not it has been taken out of its
    /// network yet.
    pub(crate) fn lone(&self, n: u32) -> bool {
        self.is_open(n) || self.nodes[n].links.iter().all(|l| l.to == n || self.is_open(l.to))
    }

    /// Is it a clutch that is open, so that no force goes through it?
    fn is_open(&self, n: u32) -> bool {
        matches!(self.nodes[n].what, What::Clutch(_)) && !self.nodes[n].on
    }

    /// A clutch has just been closed or opened.
    pub(crate) fn coupled(&mut self, n: u32, closed: bool) {
        if closed {
            for other in self.nodes[n].links.clone() {
                self.join(n, other.to);
            }
        } else {
            let k = self.nodes[n].net;
            if k != NONE {
                self.touch(k);
                self.nets[k].torn = true;
            }
            // Neither it nor what hung on it alone has a network now, and so no pin.
            for e in self.nodes[n].links.clone().into_iter().map(|l| l.to).chain([n]) {
                if self.lone(e) {
                    self.nodes[e].pin = Pin::default();
                }
            }
        }
    }

    /// Joins the networks of two nodes that got a shaft between them. The smaller one moves
    /// into the larger one.
    pub(crate) fn link(&mut self, shaft: EntityId, carries: u32, a: u32, b: u32) {
        self.nodes[a].links.push(Link { to: b, shaft, carries });
        self.nodes[b].links.push(Link { to: a, shaft, carries });
        self.join(a, b);
    }

    /// Makes one network of two nodes with a shaft between them, unless an open clutch is one.
    fn join(&mut self, a: u32, b: u32) {
        for k in [self.nodes[a].net, self.nodes[b].net] {
            if k != NONE {
                self.touch(k);
            }
        }
        if self.is_open(a) || self.is_open(b) {
            return;
        }
        let k = match (self.nodes[a].net, self.nodes[b].net) {
            (NONE, NONE) if a == b => return,
            (NONE, NONE) => {
                let k = self.nets.insert(Net { id: self.nodes[a].entity, ..Net::default() });
                self.enter(a, k);
                self.enter(b, k);
                k
            }
            (NONE, k) => {
                self.enter(a, k);
                k
            }
            (k, NONE) => {
                self.enter(b, k);
                k
            }
            (k, l) if k == l => k,
            (k, l) => {
                let k_is_larger = self.nets[k].members.len() >= self.nets[l].members.len();
                let (large, small) = if k_is_larger { (k, l) } else { (l, k) };
                let gone = self.nets.remove(small);
                for m in &gone.members {
                    // A torn network may still list nodes that are gone.
                    if self.nodes[*m].net == small {
                        self.nodes[*m].net = large;
                        self.nets[large].members.push(*m);
                    }
                }
                let net = &mut self.nets[large];
                net.id = net.id.min(gone.id);
                net.torn |= gone.torn;
                large
            }
        };
        self.nets[k].stale = true;
    }

    fn enter(&mut self, n: u32, k: u32) {
        self.nodes[n].net = k;
        let net = &mut self.nets[k];
        net.members.push(n);
        net.id = net.id.min(self.nodes[n].entity);
        // It may have waited for a network.
        self.floor.clock.call(n, self.floor.clock.now + 1);
    }

    /// A shaft between two nodes went away. What still hangs together is found by `settle`.
    pub(crate) fn unlink(&mut self, shaft: EntityId, a: u32, b: u32) {
        let k = self.nodes[a].net;
        if k != NONE {
            self.touch(k);
            self.nets[k].torn = true;
        }
        // An open clutch has no network: what is at its other side is still weighed anew.
        if self.nodes[b].net != NONE {
            self.touch(self.nodes[b].net);
        }
        for n in [a, b] {
            self.nodes[n].links.retain(|l| l.shaft != shaft);
        }
        // Alone it has no network, and so no pin.
        for n in [a, b] {
            if self.lone(n) {
                self.nodes[n].pin = Pin::default();
            }
        }
    }

    /// The first thing in every tick: finds torn networks anew and weighs all whose shafts
    /// have changed since the last tick. However many shafts change, each network is looked
    /// at once, and no tick ever sees force go through a shaft that is gone.
    pub(crate) fn settle(&mut self, content: &Content) {
        let stale: Vec<u32> = (0..self.nets.len()).filter(|k| self.nets[*k].stale).collect();
        for k in stale {
            let whole = if self.nets[k].torn { self.rebuild(k) } else { vec![k] };
            for k in whole {
                let mut pin = Pin::default();
                for n in &self.nets[k].members {
                    let one = std::mem::take(&mut self.nodes[*n].pin);
                    pin = Pin { strain: pin.strain.max(one.strain), broken: pin.broken || one.broken };
                }
                (self.nets[k].stale, self.nets[k].pin) = (false, pin);
                self.weigh(content, k, 0);
                self.repace_net(k);
            }
        }
    }

    /// Takes a network apart and gives back those that its nodes make now.
    fn rebuild(&mut self, k: u32) -> Vec<u32> {
        let mut nodes = self.nets.remove(k).members;
        // Nodes that are gone don't count, and one that was gone for a while counts once. The
        // place of one may belong to a new node, which can be in another network.
        nodes.retain(|n| {
            let net = &mut self.nodes[*n].net;
            let here = *net == k;
            if here {
                *net = NONE;
            }
            here
        });
        let mut found = vec![];
        for start in nodes {
            if self.nodes[start].net != NONE {
                continue;
            }
            if self.lone(start) {
                // Alone it has no network, and so no pin.
                self.nodes[start].pin = Pin::default();
                self.repace(start);
                continue;
            }
            let k = self.nets.insert(Net::default());
            let mut members = vec![start];
            self.nodes[start].net = k;
            let mut i = 0;
            while i < members.len() {
                for l in 0..self.nodes[members[i]].links.len() {
                    let n = self.nodes[members[i]].links[l].to;
                    if self.nodes[n].net == NONE && !self.is_open(n) {
                        self.nodes[n].net = k;
                        members.push(n);
                    }
                }
                i += 1;
            }
            self.nets[k].id = members.iter().map(|n| self.nodes[*n].entity).min().unwrap_or_default();
            self.nets[k].members = members;
            found.push(k);
        }
        found
    }
}
