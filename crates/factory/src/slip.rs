//! Shafts that would have to carry more than they can: they slip, and all machines of the network slow down until the weakest
//! of them can just carry what goes through it. So a longer line wants its engines spread, or stronger shafts at its root.
//! Nothing breaks by it.
//!
//! Only a shaft that is the one way between two parts of a network can slip. Where force can go round, it does. What flows
//! into towers doesn't count: they take only what is left over.

use crate::node::Link;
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

/// A node on the walk through a network.
struct Step {
    /// The place in the walk it was reached from, and by which shaft.
    from: usize,
    by: Option<Link>,
    /// The earliest place that can be reached from here and from all behind it without `by`.
    low: usize,
    /// What is asked and given here, and by all behind it.
    asked: u64,
    given: u64,
}

impl Site {
    /// `given` is what each of `towers` gives now.
    pub(crate) fn slip(&self, members: &[u32], towers: &[u32], given: &[u64]) -> Option<Slip> {
        let asked: u64 = members.iter().map(|n| self.nodes[*n].weight().demand).sum();
        // No shaft has to carry more than is asked of the whole network: mostly that is the end of it.
        if !members.iter().any(|n| self.nodes[*n].links.iter().any(|l| u64::from(l.carries) < asked)) {
            return None;
        }
        let mut order: Vec<u32> = members.to_vec();
        order.sort_unstable();
        // Looked up once for each node: a large factory has many stores.
        let mut gives: Vec<(u32, u64)> = towers.iter().copied().zip(given.iter().copied()).collect();
        gives.sort_unstable();
        let mut places = vec![None; order.len()];
        let mut steps: Vec<Step> = vec![];
        let mut next = vec![(*members.first()?, 0, None::<Link>)];
        // Deep first, so that every other shaft leads back to a place on the way here.
        while let Some((node, from, by)) = next.pop() {
            let Ok(i) = order.binary_search(&node) else { continue };
            if let Some(there) = places[i] {
                // Another way round: seen from both its ends, and the later one counts.
                steps[from].low = steps[from].low.min(there);
                continue;
            }
            let here = steps.len();
            places[i] = Some(here);
            let weight = self.nodes[node].weight();
            let tower = gives.binary_search_by_key(&node, |g| g.0).map_or(0, |i| gives[i].1);
            steps.push(Step { from, by, low: here, asked: weight.demand, given: weight.supply + tower });
            let others = self.nodes[node].links.iter().filter(|l| by.is_none_or(|b| b.shaft != l.shaft));
            next.extend(others.map(|l| (l.to, here, Some(*l))));
        }
        let given = steps.iter().map(|s| s.given).sum::<u64>();
        let mut worst: Option<Slip> = None;
        for i in (1..steps.len()).rev() {
            let Step { from, by, low, asked: behind, given: gives, .. } = steps[i];
            let up = &mut steps[from];
            (up.low, up.asked, up.given) = (up.low.min(low), up.asked + behind, up.given + gives);
            let Some(link) = by.filter(|_| low == i) else { continue };
            let carries = u64::from(link.carries);
            for (asks, gives) in [(behind, gives), (asked - behind, given - gives)] {
                let needs = asks.saturating_sub(gives);
                if needs > carries {
                    let pct = ((carries + gives) * 100 / asks).max(1) as u8;
                    let slip = Slip { shaft: link.shaft, needs, carries, pct };
                    // Of two alike the side that needs more, so that the answer does not hang on where the walk began.
                    let first = |w: &Slip| (pct, link.shaft, w.needs) < (w.pct, w.shaft, needs);
                    worst = Some(worst.filter(|w| !first(w)).unwrap_or(slip));
                }
            }
        }
        worst
    }
}
