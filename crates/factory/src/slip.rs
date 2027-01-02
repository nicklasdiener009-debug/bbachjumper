//! Shafts that would have to carry more than they can: they slip, and all machines of the network slow down until the weakest
//! part of it can just be served. So a longer line wants its engines spread, or stronger shafts at its root. Nothing
//! breaks by it.
//!
//! The rule is about parts of a network: what a part asks and doesn't give itself has to come through the shafts around
//! it. So a doubled line slips too, only later. What flows into towers doesn't make a shaft slip: they get only what the
//! shafts have room left for.
//!
//! Ends of lines are folded away first, which settles a network without rings in one pass. The flow of force is only
//! worked out among the nodes that rings of weak shafts leave.

use crate::site::Site;
use ff_api::EntityId;

/// The shaft that slows its network down most.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Slip {
    pub shaft: EntityId,
    /// In watts: what would go through it at full speed, and what it carries.
    pub needs: u64,
    pub carries: u64,
    /// So fast the machines still go, in percent.
    pub pct: u8,
}

impl Site {
    /// `given` is what each of `towers` gives now.
    pub(crate) fn slip(&self, members: &[u32], towers: &[u32], given: &[u64]) -> Option<Slip> {
        let asked: u64 = members.iter().map(|n| self.nodes[*n].weight().demand).sum();
        // No shaft has to carry more than is asked of the whole network: mostly that is the end of it.
        if !members.iter().any(|n| self.nodes[*n].links.iter().any(|l| u64::from(l.carries) < asked)) {
            return None;
        }
        // Looked up once for each node: a large factory has many stores.
        let mut gives: Vec<(u32, u64)> = towers.iter().copied().zip(given.iter().copied()).collect();
        gives.sort_unstable();
        let grid = Grid::new(self, members, asked, &gives);
        let (mut pct, mut worst) = (100, None);
        let none = vec![0; grid.gives.len()];
        while let Some(short) = grid.short(pct, &none) {
            let next = ((short.gives + short.carries) * 100 / short.asks.max(1)).max(1);
            if next >= pct {
                break;
            }
            pct = next;
            // Without a shaft around it there is just too little force, which slows it all anyway.
            worst = short.shaft.map(|shaft| Slip {
                shaft,
                needs: short.asks - short.gives,
                carries: short.carries,
                pct: pct as u8,
            });
        }
        worst
    }

    /// How much of `surplus` gets to each of `towers`, filled one after the other, each with at most what it `wants`,
    /// while the machines run at `pct` percent. `None` where no shaft could be in the way.
    pub(crate) fn arrives(
        &self,
        members: &[u32],
        towers: &[u32],
        wants: &[u64],
        mut surplus: u64,
        pct: u64,
    ) -> Option<Vec<u64>> {
        let asked: u64 = members.iter().map(|n| self.nodes[*n].weight().demand).sum();
        let limit = asked + wants.iter().sum::<u64>();
        if !members.iter().any(|n| self.nodes[*n].links.iter().any(|l| u64::from(l.carries) < limit)) {
            return None;
        }
        let grid = Grid::new(self, members, limit, &[]);
        // The machines first; every tower then gets what can still be brought to it without taking from them.
        let nodes = grid.gives.len();
        let mut flow = Flow::new(nodes);
        for n in 0..nodes {
            let left = (grid.gives[n] * 100) as i64 - (grid.asks[n] * pct) as i64;
            flow.join(flow.source, n, left.max(0) as u64, 0);
            flow.join(n, flow.sink, (-left).max(0) as u64, 0);
        }
        for &(_, a, b, carries) in &grid.shafts {
            flow.join(a, b, carries * 100, carries * 100);
        }
        flow.augment();
        let arrived = towers.iter().zip(wants).map(|(n, want)| {
            let most = (*want).min(surplus) * 100;
            let Some(i) = grid.member(*n).filter(|_| most > 0) else { return 0 };
            // A sink of its own, so that only it takes more.
            flow.sink = flow.node();
            flow.join(grid.place[i], flow.sink, most, 0);
            let take = flow.augment() / 100;
            surplus -= take;
            take
        });
        Some(arrived.collect())
    }
}

/// A part of a network that can't be served.
struct Short {
    /// In watts: what it asks, what gives inside it, and what the shafts around it carry.
    asks: u64,
    gives: u64,
    carries: u64,
    /// The first of those shafts.
    shaft: Option<EntityId>,
}

/// What is known of a node and of all folded into it.
#[derive(Clone, Copy)]
struct Part {
    /// What is left over, or wanted if below nothing, in hundredths of a watt.
    left: i64,
    asks: u64,
    gives: u64,
    /// The shafts by which more is left behind than they bring.
    carries: u64,
    shaft: Option<EntityId>,
}

impl Part {
    fn around(&mut self, shaft: EntityId, carries: u64) {
        self.carries += carries;
        self.shaft = Some(self.shaft.map_or(shaft, |s| s.min(shaft)));
    }

    fn add(&mut self, other: Part) {
        self.asks += other.asks;
        self.gives += other.gives;
        self.carries += other.carries;
        self.shaft = self.shaft.into_iter().chain(other.shaft).min();
    }

    fn short(self) -> Short {
        Short { asks: self.asks, gives: self.gives, carries: self.carries, shaft: self.shaft }
    }
}

/// A network as nodes and the weak shafts between them. Nodes joined by shafts that could never be too weak count as one.
struct Grid {
    /// Where each member is in the order of entities, sorted by member, and the node of each place.
    index: Vec<(u32, usize)>,
    place: Vec<usize>,
    gives: Vec<u64>,
    asks: Vec<u64>,
    shafts: Vec<(EntityId, usize, usize, u64)>,
    /// The shafts at each node.
    at: Vec<Vec<usize>>,
}

impl Grid {
    fn member(&self, n: u32) -> Option<usize> {
        self.index.binary_search_by_key(&n, |m| m.0).ok().map(|i| self.index[i].1)
    }

    /// A shaft that carries `limit` or more is never in the way.
    fn new(site: &Site, members: &[u32], limit: u64, towers: &[(u32, u64)]) -> Grid {
        fn top(up: &mut [usize], mut i: usize) -> usize {
            while up[i] != i {
                up[i] = up[up[i]];
                i = up[i];
            }
            i
        }
        // In the order of entities, so that a saved site and a client name the same shaft.
        let mut order = members.to_vec();
        order.sort_unstable_by_key(|n| site.nodes[*n].entity);
        let mut index: Vec<(u32, usize)> = order.iter().copied().zip(0..).collect();
        index.sort_unstable();
        let links = |i: usize| {
            let index = &index;
            site.nodes[order[i]].links.iter().filter_map(move |l| {
                let found = index.binary_search_by_key(&l.to, |m| m.0).ok()?;
                Some((i, index[found].1, *l))
            })
        };
        let mut up: Vec<usize> = (0..order.len()).collect();
        for (i, j, link) in (0..order.len()).flat_map(links) {
            if u64::from(link.carries) >= limit {
                let (a, b) = (top(&mut up, i), top(&mut up, j));
                up[a.max(b)] = a.min(b);
            }
        }
        let mut names = vec![usize::MAX; order.len()];
        let mut count = 0;
        let place: Vec<usize> = (0..order.len())
            .map(|i| {
                let t = top(&mut up, i);
                if names[t] == usize::MAX {
                    (names[t], count) = (count, count + 1);
                }
                names[t]
            })
            .collect();
        let (mut gives, mut asks) = (vec![0; count], vec![0; count]);
        for (i, n) in order.iter().enumerate() {
            let weight = site.nodes[*n].weight();
            let tower = towers.binary_search_by_key(n, |g| g.0).map_or(0, |t| towers[t].1);
            gives[place[i]] += weight.supply + tower;
            asks[place[i]] += weight.demand;
        }
        let (mut shafts, mut at) = (vec![], vec![vec![]; count]);
        // Each shaft is seen from both its ends.
        for (i, j, link) in (0..order.len()).flat_map(links) {
            let (a, b) = (place[i], place[j]);
            if i < j && a != b {
                at[a].push(shafts.len());
                at[b].push(shafts.len());
                shafts.push((link.shaft, a, b, u64::from(link.carries)));
            }
        }
        Grid { index, place, gives, asks, shafts, at }
    }

    /// A part that can't be served with all that asks at `pct` percent and `taken` on top, if there is one.
    fn short(&self, pct: u64, taken: &[u64]) -> Option<Short> {
        let mut parts: Vec<Part> = (0..self.gives.len())
            .map(|n| Part {
                left: (self.gives[n] * 100) as i64 - (self.asks[n] * pct + taken[n] * 100) as i64,
                asks: self.asks[n],
                gives: self.gives[n],
                carries: 0,
                shaft: None,
            })
            .collect();
        let mut ends: Vec<usize> = self.at.iter().map(Vec::len).collect();
        let mut folded = vec![false; self.gives.len()];
        let mut gone = vec![false; self.shafts.len()];
        let mut next: Vec<usize> = (0..self.gives.len()).filter(|n| ends[*n] == 1).collect();
        while let Some(n) = next.pop() {
            // The last of a line has no shaft left.
            let Some(&k) = self.at[n].iter().find(|k| !gone[**k]) else { continue };
            let (shaft, a, b, carries) = self.shafts[k];
            let other = a + b - n;
            let (part, room) = (parts[n], (carries * 100) as i64);
            if part.left < -room {
                let mut part = part;
                part.around(shaft, carries);
                return Some(part.short());
            }
            if part.left > room {
                parts[other].left += room;
                parts[other].around(shaft, carries);
            } else {
                parts[other].left += part.left;
                parts[other].add(part);
            }
            (gone[k], folded[n]) = (true, true);
            ends[other] -= 1;
            if ends[other] == 1 {
                next.push(other);
            }
        }
        // What is left are rings and single nodes.
        let mut flow = Flow::new(self.gives.len());
        for (n, part) in parts.iter().enumerate().filter(|(n, _)| !folded[*n]) {
            flow.join(flow.source, n, part.left.max(0) as u64, 0);
            flow.join(n, flow.sink, (-part.left).max(0) as u64, 0);
        }
        for (k, &(_, a, b, carries)) in self.shafts.iter().enumerate() {
            if !gone[k] {
                flow.join(a, b, carries * 100, carries * 100);
            }
        }
        let wanted: u64 = (0..parts.len()).filter(|n| !folded[*n]).map(|n| (-parts[n].left).max(0) as u64).sum();
        if flow.augment() == wanted {
            return None;
        }
        let short = flow.short_side();
        let mut sum = Part { left: 0, asks: 0, gives: 0, carries: 0, shaft: None };
        for n in (0..parts.len()).filter(|n| !folded[*n] && short[*n]) {
            sum.add(parts[n]);
        }
        for (k, &(shaft, a, b, carries)) in self.shafts.iter().enumerate() {
            if !gone[k] && short[a] != short[b] {
                sum.around(shaft, carries);
            }
        }
        Some(sum.short())
    }
}

/// A way for force in one direction; the way back is the one next to it, and the room of one grows as the other is used.
struct Arc {
    to: usize,
    room: u64,
}

/// A flow of force, in hundredths of a watt: from a source to what has some left over, through the shafts, to a sink
/// behind what wants some.
struct Flow {
    arcs: Vec<Arc>,
    from: Vec<Vec<usize>>,
    source: usize,
    sink: usize,
}

impl Flow {
    fn new(nodes: usize) -> Flow {
        Flow { arcs: vec![], from: vec![vec![]; nodes + 2], source: nodes, sink: nodes + 1 }
    }

    fn join(&mut self, a: usize, b: usize, there: u64, back: u64) {
        if there == 0 && back == 0 {
            return;
        }
        self.from[a].push(self.arcs.len());
        self.arcs.push(Arc { to: b, room: there });
        self.from[b].push(self.arcs.len());
        self.arcs.push(Arc { to: a, room: back });
    }

    fn node(&mut self) -> usize {
        self.from.push(vec![]);
        self.from.len() - 1
    }

    /// How many arcs with room each node is from the source, as far as the sink.
    fn levels(&self) -> Vec<usize> {
        let mut level = vec![usize::MAX; self.from.len()];
        level[self.source] = 0;
        let mut next = vec![self.source];
        let mut i = 0;
        while i < next.len() && level[self.sink] == usize::MAX {
            let at = next[i];
            for &a in &self.from[at] {
                let Arc { to, room } = self.arcs[a];
                if room > 0 && level[to] == usize::MAX {
                    level[to] = level[at] + 1;
                    next.push(to);
                }
            }
            i += 1;
        }
        level
    }

    /// Fills all shortest ways at once, then the next longer ones, until nothing more gets to the sink.
    fn augment(&mut self) -> u64 {
        let mut sent = 0;
        loop {
            let mut level = self.levels();
            if level[self.sink] == usize::MAX {
                return sent;
            }
            // The first arc of each node that may still lead to the sink.
            let mut tried = vec![0; self.from.len()];
            let mut way: Vec<usize> = vec![];
            loop {
                let at = way.last().map_or(self.source, |&a| self.arcs[a].to);
                if at == self.sink {
                    let room = way.iter().map(|&a| self.arcs[a].room).min().unwrap_or(0);
                    for &a in &way {
                        self.arcs[a].room -= room;
                        self.arcs[a ^ 1].room += room;
                    }
                    sent += room;
                    let full = way.iter().position(|&a| self.arcs[a].room == 0).unwrap_or(0);
                    way.truncate(full);
                    continue;
                }
                let on = |a: &usize| {
                    let Arc { to, room } = self.arcs[*a];
                    room > 0 && level[to] == level[at] + 1
                };
                match self.from[at][tried[at]..].iter().position(on) {
                    Some(k) => {
                        tried[at] += k;
                        way.push(self.from[at][tried[at]]);
                    }
                    None => {
                        level[at] = usize::MAX;
                        if way.pop().is_none() {
                            break;
                        }
                    }
                }
            }
        }
    }

    /// The nodes from which the sink can still be reached: the smallest part that is short.
    fn short_side(&self) -> Vec<bool> {
        let mut short = vec![false; self.from.len()];
        short[self.sink] = true;
        let mut next = vec![self.sink];
        while let Some(at) = next.pop() {
            for &a in &self.from[at] {
                let back = self.arcs[a].to;
                if !short[back] && self.arcs[a ^ 1].room > 0 {
                    short[back] = true;
                    next.push(back);
                }
            }
        }
        short
    }
}
