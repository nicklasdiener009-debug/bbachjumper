//! Grass fire in the Dyers' Meadow. In summer the grass is dry there, and what lights it is always a person: a Fire
//! Stack, or the burst of an ember staff. It goes from square to square, first with the wind, and stops at a road,
//! water, rock, anything built and what is burnt already. Rain puts it out.
//!
//! It hurts whoever stands in it, knocks the safety pin out of what it passes, and its smoke blinds mirror towers.
//! It destroys nothing. The land of another team it only enters while that team is raided.

use crate::World;
use ff_api::{Audience, Box3, EntityId, Event, Ground, PlayerId, SiteChange, TeamId, BURN_MM};
use ff_base::{cos, sin, wire_struct, Pos, STEPS_PER_SECOND, STEPS_PER_TICK};
use ff_terrain::Kind;
use std::collections::{BTreeMap, BTreeSet};

const COUNTRY: &str = "dyers_meadow";
/// Grass this dry burns, of 1000: from the middle of the first quarter of the summer.
const DRY: u16 = 500;
/// Rain from here on, of 1000, puts it out.
const RAIN: i32 = 150;
/// Far more squares than the game ever has. A damaged save may say anything.
const MOST_SAVED: usize = 100_000;
/// Wind from here on, of 1000, drives it. In less it goes to all sides alike.
const WIND: i32 = 80;
/// Seconds until it takes the square before the wind, and those to the sides.
const AHEAD: u64 = 4;
const ASIDE: u64 = 8;
/// So near to a burning square a pin is knocked out, and so high the flames reach.
const TOUCHES_MM: i32 = 2_000;
const FLAMES_MM: i32 = 2_000;

type Square = (i32, i32);

wire_struct! {
    /// A square that burns or is burnt.
    #[derive(Copy)]
    pub struct Burn {
        /// The step at which it took fire.
        pub lit: u64,
        /// The square where this fire began, and the team that lit it.
        pub from: (i32, i32),
        pub team: TeamId,
    }
}

#[derive(Clone, Default, PartialEq)]
pub(crate) struct Fires {
    squares: BTreeMap<Square, Burn>,
    /// Goes up with every change. Not part of the state.
    changes: u64,
}

impl Fires {
    pub fn new(squares: BTreeMap<Square, Burn>) -> Self {
        Self { squares, changes: 0 }
    }
    pub fn is_empty(&self) -> bool {
        self.squares.is_empty()
    }
    pub fn squares(&self) -> &BTreeMap<Square, Burn> {
        &self.squares
    }
}

fn square(at: Pos) -> Square {
    (at.x.div_euclid(BURN_MM), at.z.div_euclid(BURN_MM))
}

fn middle((x, z): Square) -> (i32, i32) {
    (x.saturating_mul(BURN_MM).saturating_add(BURN_MM / 2), z.saturating_mul(BURN_MM).saturating_add(BURN_MM / 2))
}

impl World {
    /// Goes up when a square takes fire, burns out or is green again.
    pub fn burnt_changes(&self) -> u64 {
        self.fires.changes
    }

    /// The squares around a place that burn or are burnt: by their numbers, and the seconds that each still burns.
    pub fn burnt_around(&self, at: Pos, reach_mm: i32) -> impl Iterator<Item = (Square, u8)> + '_ {
        let (x, z) = square(at);
        let far = reach_mm / BURN_MM;
        let near = self.fires.squares.range((x.saturating_sub(far), i32::MIN)..=(x.saturating_add(far), i32::MAX));
        near.filter(move |((_, sz), _)| sz.abs_diff(z) <= far.unsigned_abs()).map(|(s, b)| {
            let left = self.burns_for().saturating_sub(self.step.saturating_sub(b.lit)).div_ceil(STEPS_PER_SECOND);
            (*s, left.min(255) as u8)
        })
    }

    /// In steps.
    fn burns_for(&self) -> u64 {
        self.number("grass_fire_seconds", 20) * STEPS_PER_SECOND
    }

    fn is_alight(&self, burn: &Burn) -> bool {
        self.step.saturating_sub(burn.lit) < self.burns_for()
    }

    /// Something hot meets the ground here. Whether anything takes fire is up to the grass.
    pub(crate) fn sets_alight(&mut self, at: Pos, by: PlayerId) {
        let Some(team) = self.players.get(by).map(|p| p.team) else { return };
        let on_land = self.map.land().on_ground(at.x, at.z).y.abs_diff(at.y) < FLAMES_MM as u32;
        let from = square(at);
        let going: BTreeSet<Square> =
            self.fires.squares.values().filter(|b| self.is_alight(b)).map(|b| b.from).collect();
        let most = self.number("grass_fire_most", 2) as usize;
        if on_land && going.len() < most && self.season_is_dry() && !self.rains() && self.may_burn(from, team) {
            self.takes_fire(from, Burn { lit: self.step, from, team });
            self.events.push((Audience::Place { pos: at }, Event::GrassFire { pos: at }));
        }
    }

    /// A Fire Stack is lit: what stands beside it before the wind takes fire, or else what is to its sides.
    pub(crate) fn sparks_fly(&mut self, stack: EntityId, by: PlayerId) {
        let Some(solid) = self.building.solid(stack) else { return };
        let (mx, mz) = (solid.low.x.midpoint(solid.high.x), solid.low.z.midpoint(solid.high.z));
        // One in a mine sets nothing alight above it.
        if self.map.land().on_ground(mx, mz).y.abs_diff(solid.low.y) > FLAMES_MM as u32 {
            return;
        }
        let (x, z) = square(Pos::new(mx, 0, mz));
        let wind = self.wind_goes();
        let mut beside = [(0, 1), (1, 0), (0, -1), (-1, 0)];
        beside.sort_by_key(|way| Some(*way) != wind);
        for (dx, dz) in beside {
            let (mx, mz) = middle((x + dx, z + dz));
            let before = self.fires.changes;
            self.sets_alight(self.map.land().on_ground(mx, mz), by);
            if self.fires.changes != before {
                return;
            }
        }
    }

    fn season_is_dry(&self) -> bool {
        true
    }

    fn weather_now(&self) -> ff_weather::Weather {
        ff_weather::at(0, self.step / STEPS_PER_TICK)
    }

    fn rains(&self) -> bool {
        false
    }

    /// The neighbour that the wind blows to. None when it is still.
    fn wind_goes(&self) -> Option<Square> {
        let weather = self.weather_now();
        if weather.wind < WIND {
            return None;
        }
        let turn = (i64::from(weather.wind_to) * 65536 / (360 * i64::from(ff_weather::DEGREE))) as u16;
        let (x, z) = (sin(turn), cos(turn));
        Some(if x.abs() > z.abs() { (x.signum(), 0) } else { (0, z.signum()) })
    }

    /// Whether this square has only dry grass, and a fire of this team may go there.
    fn may_burn(&self, at: Square, team: TeamId) -> bool {
        let (x, z) = middle(at);
        if self.fires.squares.contains_key(&at) || !self.map.inside(x, z) {
            return false;
        }
        if !self.enters(x, z, team) {
            return false;
        }
        let half = BURN_MM / 2;
        let land = self.map.land();
        // every two metres, so that no road slips through
        let spots = (0..16).map(|n| (x - half + 1000 + n % 4 * 2000, z - half + 1000 + n / 4 * 2000));
        let dry = |(x, z): (i32, i32)| {
            matches!(land.ground(x, z), Kind::Grass | Kind::Heath | Kind::Flowers) && land.water(x, z).is_none()
        };
        let ground = land.on_ground(x, z).y;
        let low = Pos::new(x - half, ground.saturating_sub(BURN_MM), z - half);
        let high = Pos::new(x + half, ground.saturating_add(BURN_MM), z + half);
        spots.into_iter().all(dry) && self.building.blocks_near(&Box3 { low, high }).next().is_none()
    }

    /// Whether a fire of this team may go here: the land of others is closed to it while they aren't raided.
    fn enters(&self, x: i32, z: i32, team: TeamId) -> bool {
        let owner = self.owner(self.map.site_at(x, z));
        owner.is_none_or(|o| o == team || self.hours.raids.is_on(o, ff_raids::Side::Raided {}))
    }

    fn takes_fire(&mut self, at: Square, burn: Burn) {
        self.fires.squares.insert(at, burn);
        self.fires.changes += 1;
        let (x, z) = middle(at);
        let far = BURN_MM / 2 + TOUCHES_MM;
        let ground = self.map.land().on_ground(x, z).y;
        let area = Box3 {
            low: Pos::new(x - far, ground.saturating_sub(FLAMES_MM), z - far),
            high: Pos::new(x + far, ground.saturating_add(2 * FLAMES_MM), z + far),
        };
        let near: Vec<EntityId> = self.building.blocks_near(&area).collect();
        for entity in near {
            let Some((team, site)) = self.building.get(entity).map(|b| (b.team, b.site)) else { continue };
            let solid = self.building.solid(entity).is_some_and(|s| s.overlaps(&area));
            // Teams that are away are spared, and so are others beside the fire that nobody raids.
            let raided = self.hours.raids.is_on(team, ff_raids::Side::Raided {});
            if solid && self.is_online(team) && (team == burn.team || raided) {
                self.change(site, SiteChange::BreakPin { entity });
            }
        }
    }

    /// Once a second.
    pub(crate) fn grass_burns(&mut self) {
        // ONLY TO LOOK AT IT, never for main: a fire takes hold by itself near whoever is there.
        if self.step % (45 * STEPS_PER_SECOND) == 10 * STEPS_PER_SECOND {
            let who: Vec<_> = self.bodies().filter(|(_, p)| p.here).map(|(id, p)| (id, p.pos, p.team)).collect();
            for (id, pos, team) in who {
                let (x, z) = square(pos);
                let mut near: Vec<Square> = (-8..=8).flat_map(|a| (-8..=8).map(move |b| (x + a, z + b))).collect();
                near.retain(|(a, b)| (a - x).pow(2) + (b - z).pow(2) >= 5 && self.may_burn((*a, *b), team));
                near.sort_by_key(|(a, b)| ((a - x).pow(2) + (b - z).pow(2), *a, *b));
                if let Some(at) = near.first() {
                    let (mx, mz) = middle(*at);
                    self.sets_alight(self.map.land().on_ground(mx, mz), id);
                }
            }
        }

        if self.fires.is_empty() || !self.step.is_multiple_of(STEPS_PER_SECOND) {
            return;
        }
        let (rains, wind, burns) = (self.rains(), self.wind_goes(), self.burns_for());
        let green = burns + self.number("grass_fire_regrows_seconds", 1200) * STEPS_PER_SECOND;
        let step = self.step;
        let age = |b: &Burn| step.saturating_sub(b.lit);
        let there = self.fires.squares.len();
        self.fires.squares.retain(|_, b| age(b) < green);
        let mut changed = self.fires.squares.len() != there;
        if rains {
            for burn in self.fires.squares.values_mut().filter(|b| age(b) < burns) {
                burn.lit = step.saturating_sub(burns);
                changed = true;
            }
        }
        changed |= self.fires.squares.values().any(|b| (burns..burns + STEPS_PER_SECOND).contains(&age(b)));
        self.fires.changes += u64::from(changed);
        let alight: Vec<(Square, Burn)> =
            self.fires.squares.iter().filter(|(_, b)| age(b) < burns).map(|(s, b)| (*s, *b)).collect();
        if alight.is_empty() {
            return;
        }
        let most = self.number("grass_fire_squares", 48) as usize;
        for ((x, z), burn) in &alight {
            let seconds = age(burn) / STEPS_PER_SECOND;
            for way in [(0, 1), (1, 0), (0, -1), (-1, 0)] {
                let due = match wind {
                    Some(to) if to == way => AHEAD,
                    // not against the wind
                    Some((wx, wz)) if way == (-wx, -wz) => continue,
                    _ => ASIDE,
                };
                let next = (x + way.0, z + way.1);
                if seconds != due || !self.season_is_dry() || !self.may_burn(next, burn.team) {
                    continue;
                }
                let size = self.fires.squares.values().filter(|b| b.from == burn.from && b.team == burn.team).count();
                if size < most {
                    self.takes_fire(next, Burn { lit: step, ..*burn });
                }
            }
        }
        let pct = self.number("grass_fire_hurt_pct", 4).min(100) as i64;
        let land = self.map.land();
        // Not whoever is in a mine beneath it.
        let in_it = |p: Pos| {
            let flames = p.y.abs_diff(land.on_ground(p.x, p.z).y) < FLAMES_MM as u32;
            alight.iter().find(|(s, _)| flames && *s == square(p)).map(|(_, b)| b.team)
        };
        let burnt: Vec<PlayerId> = self
            .bodies()
            .filter(|(id, p)| p.here && !self.fights.has_fallen(*id))
            .filter(|(id, p)| in_it(p.pos).is_some_and(|team| self.fire_hurts(team, *id)))
            .map(|(id, _)| id)
            .collect();
        burnt.into_iter().for_each(|id| self.wounded_by_land(id, pct));
    }

    /// As with every weapon: outside raids nobody takes life from another team.
    fn fire_hurts(&self, team: TeamId, who: PlayerId) -> bool {
        self.players.get(who).is_some_and(|p| p.team == team)
            || self.players.all().any(|(by, p)| p.team == team && self.may_hurt(by, who))
    }

    /// Whether smoke hides everything from a tower here.
    pub(crate) fn in_smoke(&self, at: Pos) -> bool {
        let reach = self.number("grass_fire_smoke_mm", 60_000);
        self.fires.squares.iter().filter(|(_, b)| self.is_alight(b)).any(|(s, _)| {
            let (x, z) = middle(*s);
            Pos::new(x, at.y, z).within(at, reach)
        })
    }

    /// After loading.
    pub(crate) fn fires_fit(&self) -> bool {
        self.fires.squares.len() <= MOST_SAVED
            && self.fires.squares.iter().all(|(s, b)| {
                let (x, z) = middle(*s);
                self.map.inside(x, z)
                    && b.lit <= self.step
                    && b.from.0.abs_diff(s.0) < 1000
                    && b.from.1.abs_diff(s.1) < 1000
            })
    }
}
