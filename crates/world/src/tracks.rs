//! Tracks that carts wear into the ground. Patches of 2 m, worn by passing route carts, filled in again slowly, and
//! faster by rain. A cart leaves a trace only on its own team's ground or on a road of the land, so nobody draws
//! arrows to another's home, and who doesn't own a patch is told of it only on a road. Nothing reads them in the
//! rules: no way, pace or collision depends on them. Numbers: `track_*` in the balance data.

use crate::World;
use ff_animals::carts::Phase;
use ff_api::{TeamId, TRACK_LEVELS, TRACK_MM};
use ff_base::{wire_struct, Pos, STEPS_PER_SECOND, STEPS_PER_TICK, TICKS_PER_SECOND};
use ff_content::TransportKind;
use std::collections::{BTreeMap, BTreeSet};

/// Wear of a way as it gets: what is shown goes from 1 to [`TRACK_LEVELS`] in equal parts of this.
const MOST_WEAR: u16 = 1000;
/// No world keeps more patches, so that a save stays small.
const MOST_PATCHES: usize = 3000;
/// So far from the middle of a road is still the road.
const ROAD_HALF_MM: u64 = 4_000;
/// Rain from here on, of 1000, fills ruts.
const RAIN: i32 = 150;

type Square = (i32, i32);

wire_struct! {
    /// One worn patch.
    #[derive(Copy)]
    pub struct Track {
        /// From 1 to 1000.
        pub wear: u16,
        /// Whose cart wore it first.
        pub team: TeamId,
        /// Whether it lies on a road of the land, where anyone may see it.
        pub road: bool,
    }
}

#[derive(Clone, Default, PartialEq)]
pub(crate) struct Tracks {
    squares: BTreeMap<Square, Track>,
    /// Goes up when a patch comes, goes or looks different. Not part of the state.
    changes: u64,
}

impl Tracks {
    pub fn new(squares: BTreeMap<Square, Track>) -> Self {
        Self { squares, changes: 0 }
    }
    pub fn is_empty(&self) -> bool {
        self.squares.is_empty()
    }
    pub fn squares(&self) -> &BTreeMap<Square, Track> {
        &self.squares
    }
}

fn level(wear: u16) -> u8 {
    wear.div_ceil(MOST_WEAR / u16::from(TRACK_LEVELS)).min(TRACK_LEVELS.into()) as u8
}

fn square(x: i32, z: i32) -> Square {
    (x.div_euclid(TRACK_MM), z.div_euclid(TRACK_MM))
}

fn middle((x, z): Square) -> (i32, i32) {
    (x.saturating_mul(TRACK_MM).saturating_add(TRACK_MM / 2), z.saturating_mul(TRACK_MM).saturating_add(TRACK_MM / 2))
}

/// Whether a place is within `half` of the straight piece from `a` to `b`.
fn beside((px, pz): (i32, i32), a: (i32, i32), b: (i32, i32), half: i64) -> bool {
    let of = |(x, z): (i32, i32)| (i128::from(x) - i128::from(a.0), i128::from(z) - i128::from(a.1));
    let ((x, z), (dx, dz)) = (of((px, pz)), of(b));
    let (along, long2, half2) = (x * dx + z * dz, dx * dx + dz * dz, i128::from(half * half));
    if along <= 0 || long2 == 0 {
        x * x + z * z <= half2
    } else if along >= long2 {
        (x - dx).pow(2) + (z - dz).pow(2) <= half2
    } else {
        (x * dz - z * dx).pow(2) <= half2 * long2
    }
}

impl World {
    /// Goes up when a patch comes, goes or looks different.
    pub fn track_changes(&self) -> u64 {
        self.tracks.changes
    }

    /// The patches around a place that this team may know of: by their numbers, and how worn, 1 to [`TRACK_LEVELS`].
    pub fn tracks_around(&self, at: Pos, reach_mm: i32, team: TeamId) -> impl Iterator<Item = (Square, u8)> + '_ {
        let (x, z) = square(at.x, at.z);
        let far = reach_mm / TRACK_MM;
        let near = self.tracks.squares.range((x.saturating_sub(far), i32::MIN)..=(x.saturating_add(far), i32::MAX));
        near.filter(move |((_, sz), t)| sz.abs_diff(z) <= far.unsigned_abs() && (t.road || t.team == team))
            .map(|(s, t)| (*s, level(t.wear)))
    }

    /// Once every step: once a second the carts that drove wear the ground, and once a minute the ground recovers.
    pub(crate) fn wear_tracks(&mut self) {
        if !self.step.is_multiple_of(STEPS_PER_SECOND) || self.expedition.is_some() {
            return;
        }
        self.carts_wear();
        if self.step.is_multiple_of(60 * STEPS_PER_SECOND) {
            self.tracks_fade();
        }
    }

    fn carts_wear(&mut self) {
        let now = self.step / STEPS_PER_TICK;
        let mut passed = Vec::new();
        for (_, cart) in self.carts.all() {
            let Phase::Road { left, .. } = cart.phase else { continue };
            let Some(route) = self.carts.route(cart.route) else { continue };
            // Boats leave no rut, and on rails nothing is worn.
            let kind = self.content.transport(cart.kind).map(|t| t.kind);
            if matches!(kind, Some(TransportKind::Boat | TransportKind::Rail) | None) {
                continue;
            }
            let before = self.carts.place(cart, now.saturating_sub(TICKS_PER_SECOND).max(left), &*self.map);
            let at = self.carts.place(cart, now, &*self.map);
            // Every patch it came into since a second ago, each once.
            let (dx, dz) = (i64::from(at.x) - i64::from(before.x), i64::from(at.z) - i64::from(before.z));
            let steps = (dx.abs().max(dz.abs()) / i64::from(TRACK_MM / 4) + 1).min(256);
            let mut seen = BTreeSet::from([square(before.x, before.z)]);
            for n in 1..=steps {
                let part = |from: i32, d: i64| (i64::from(from) + d * n / steps) as i32;
                let s = square(part(before.x, dx), part(before.z, dz));
                if seen.insert(s) {
                    passed.push((s, route.team));
                }
            }
        }
        let more = self.number("track_wear_per_pass", 40).min(MOST_WEAR.into()) as u16;
        for (s, team) in passed {
            self.wear_patch(s, team, more);
        }
    }

    fn wear_patch(&mut self, s: Square, team: TeamId, more: u16) {
        let (x, z) = middle(s);
        let own = || self.owner(self.map.site_at(x, z)) == Some(team);
        let old = self.tracks.squares.get(&s).copied();
        let road = match old {
            Some(t) => t.road,
            None => self.by_a_road(x, z),
        };
        if more == 0 || !(road || own()) || (old.is_none() && self.tracks.squares.len() >= MOST_PATCHES) {
            return;
        }
        let was = old.map_or(0, |t| t.wear);
        let wear = was.saturating_add(more).min(MOST_WEAR);
        let first = old.map_or(team, |t| t.team);
        self.tracks.squares.insert(s, Track { wear, team: first, road });
        if level(wear) != level(was) {
            self.tracks.changes += 1;
        }
    }

    fn by_a_road(&self, x: i32, z: i32) -> bool {
        let half = self.map.far(ROAD_HALF_MM) as i64;
        self.map.roads().iter().any(|road| road.windows(2).any(|p| beside((x, z), p[0], p[1], half)))
    }

    fn tracks_fade(&mut self) {
        if self.tracks.is_empty() {
            return;
        }
        let rain = self.sky(self.step / STEPS_PER_TICK).rain >= RAIN;
        let less = match rain {
            true => self.number("track_rain_fade_per_minute", 20),
            false => self.number("track_fade_per_minute", 2),
        };
        let less = less.min(MOST_WEAR.into()) as u16;
        let mut changed = false;
        self.tracks.squares.retain(|_, t| {
            let was = level(t.wear);
            t.wear = t.wear.saturating_sub(less);
            changed |= level(t.wear) != was;
            t.wear > 0
        });
        self.tracks.changes += u64::from(changed);
    }

    pub(crate) fn tracks_fit(&self) -> bool {
        let fits = |t: &Track| (1..=MOST_WEAR).contains(&t.wear) && self.progress.team(t.team).is_some();
        self.tracks.squares.len() <= MOST_PATCHES && self.tracks.squares.values().all(fits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_and_the_road() {
        assert_eq!([1, 250, 251, 1000].map(level), [1, 1, 2, 4]);
        let road = |p| beside(p, (0, 0), (10_000, 0), 4_000);
        assert!(road((5_000, 4_000)) && road((-4_000, 0)) && road((13_000, 2_000)));
        assert!(!road((5_000, 4_001)) && !road((-4_001, 0)) && !road((14_000, 2_000)));
    }
}
