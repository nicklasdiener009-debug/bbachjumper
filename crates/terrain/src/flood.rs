//! Halls that fill with water while an expedition lasts. Two places of a map, `flood_from` and
//! `flood_to`, are opposite corners of such a part; the first pair floods first. How high the
//! water stands follows from the time alone, so the server and every player know it.

use crate::Map;
use ff_api::Ground;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_content::Content;

/// When the parts flood and how high, in steps of the round.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FloodRules {
    pub first: u64,
    pub next: u64,
    pub rises: u64,
    /// In millimetres of the landscape.
    pub deep_mm: i32,
}

/// A part that floods.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Flood {
    /// The south-west and the north-east corner, both on the ground.
    pub low: Pos,
    pub high: Pos,
    pub scale: i32,
    /// The step of the round at which the first water comes.
    pub from: u64,
}

impl FloodRules {
    pub fn of(content: &Content) -> Self {
        let number = |id: &str, else_: i64| content.balance.get(id).map_or(else_, |v| *v).clamp(0, 1 << 20);
        let steps = |id: &str, else_| number(id, else_) as u64 * STEPS_PER_SECOND;
        Self {
            first: steps("expedition_flood_first_seconds", 1440),
            next: steps("expedition_flood_next_seconds", 600),
            rises: steps("expedition_flood_rises_seconds", 240).max(1),
            deep_mm: number("expedition_flood_deep_mm", 2600) as i32,
        }
    }
}

impl Flood {
    pub fn holds(&self, x: i32, z: i32) -> bool {
        (self.low.x..=self.high.x).contains(&x) && (self.low.z..=self.high.z).contains(&z)
    }

    /// How high the water stands so many steps into the round, `None` before it comes.
    pub fn level(&self, step: u64, rules: &FloodRules) -> Option<i32> {
        let since = step.checked_sub(self.from)?.min(rules.rises);
        let deep = u64::from(rules.deep_mm.unsigned_abs()) * u64::from(self.scale.unsigned_abs()) * since / rules.rises;
        Some(self.low.y.saturating_add(deep as i32))
    }
}

impl Map {
    /// The parts that flood, the first first.
    pub fn floods(&self, rules: &FloodRules) -> Vec<Flood> {
        let of = |kind: &'static str| self.places().iter().filter(move |p| p.kind == kind);
        let pairs = (0u64..).zip(of("flood_from").zip(of("flood_to")));
        let flood = |(n, (a, b)): (u64, (&crate::Place, &crate::Place))| {
            let floor = self.height(a.x, a.z).min(self.height(b.x, b.z));
            Flood {
                low: Pos::new(a.x.min(b.x), floor, a.z.min(b.z)),
                high: Pos::new(a.x.max(b.x), floor, a.z.max(b.z)),
                scale: self.scale(),
                from: rules.first + n * rules.next,
            }
        };
        pairs.map(flood).collect()
    }

    /// The water at this place so many steps into a round: a flood, or what is there anyway.
    pub fn water_at(&self, x: i32, z: i32, step: u64, rules: &FloodRules) -> Option<i32> {
        let floods = self.floods(rules).into_iter().filter(|f| f.holds(x, z));
        floods.filter_map(|f| f.level(step, rules)).chain(self.land().water(x, z)).max()
    }
}
