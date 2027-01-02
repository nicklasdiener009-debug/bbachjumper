//! What comes down in bad weather. In a storm old trees fall in the Greatwood, and in heavy rain rocks come down the
//! chutes of the Iron Hills. Both are heard before they come, hurt whoever stays, and knock the safety pin out of
//! what they hit. They destroy nothing, and leave alone what belongs to a team that is away.
//!
//! When something falls follows from the time alone, so nothing of it is saved. Only what is near somebody falls.

use crate::commands::Who;
use crate::woods::Hurt;
use crate::World;
use ff_api::{Audience, Box3, EntityId, Event, PlayerId, SiteChange};
use ff_base::{cos, sin, Pos, Rng, STEPS_PER_SECOND, STEPS_PER_TICK};
use ff_building::Shape;
use ff_terrain::flat_way;
use std::collections::BTreeSet;

const WOOD: &str = "greatwood";
const HILLS: &str = "iron_hills";
/// The wood is looked at in squares of this size. In each at most one tree falls in so many seconds.
const SQUARE_MM: i32 = 48_000;
const TREE_EVERY: u64 = 120;
/// A chute has its turn once in so many seconds.
const ROCKS_EVERY: u64 = 240;
/// Somebody has to be this near for a tree to fall, and for rocks to come loose.
const TREE_NEAR: i32 = SQUARE_MM;
const ROCKS_NEAR: i64 = 200_000;
/// Seconds from the first creak, and from the first pebbles.
const CREAKS: u64 = 5;
const PEBBLES: u64 = 20;
/// Seconds until the crown meets the ground, once the tree goes over.
const LANDS: u64 = 2;
/// A tree is only blown down if it is this tall, and this far to its sides it still hits.
const TALL_MM: i32 = 5_000;
const TREE_WIDE_MM: i64 = 1_200;
/// Rocks come this far with each tick, this wide to each side.
const ROCKS_MM_PER_TICK: i64 = 16_000 / (STEPS_PER_SECOND / STEPS_PER_TICK) as i64;
const ROCKS_WIDE_MM: i64 = 6_000;
/// So far above or below somebody can be and still be hit.
const HIGH_MM: u32 = 4_000;

/// A tree that the wind takes.
#[derive(Clone, Copy, PartialEq)]
enum Over {
    Creaks,
    Goes,
    Lands,
}

/// What a tree can fall on, or rocks can meet.
struct Way {
    points: Vec<Pos>,
    wide: i64,
    /// Steps of a place in one of the land's millimetres.
    scale: i32,
}

impl Way {
    /// How far along the way this place is, if it is on it.
    fn along(&self, at: Pos) -> Option<i64> {
        let mut before = 0;
        for pair in self.points.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let long = flat_way(a, b).max(1);
            let (x, z) = (i64::from(b.x - a.x), i64::from(b.z - a.z));
            let (px, pz) = (i64::from(at.x) - i64::from(a.x), i64::from(at.z) - i64::from(a.z));
            let (on, beside) = ((px * x + pz * z) / long, (px * z - pz * x).abs() / long);
            if (0..=long).contains(&on) && beside <= self.wide {
                let y = i64::from(a.y) + i64::from(b.y - a.y) * on / long;
                if (y - i64::from(at.y)).unsigned_abs() <= u64::from(HIGH_MM) * self.scale as u64 {
                    return Some(before + on);
                }
            }
            before += long;
        }
        None
    }

    fn long(&self) -> i64 {
        self.points.windows(2).map(|p| flat_way(p[0], p[1])).sum()
    }

    /// The boxes along the way, each with how far along it begins.
    fn boxes(&self) -> impl Iterator<Item = (i64, Box3)> + '_ {
        let (wide, high) = (self.wide as i32, 3000 * self.scale);
        self.points.windows(2).scan(0, move |before, p| {
            let from = *before;
            *before += flat_way(p[0], p[1]);
            let low = Pos::new(p[0].x.min(p[1].x) - wide, p[0].y.min(p[1].y), p[0].z.min(p[1].z) - wide);
            let high = Pos::new(p[0].x.max(p[1].x) + wide, p[0].y.max(p[1].y) + high, p[0].z.max(p[1].z) + wide);
            Some((from, Box3 { low, high }))
        })
    }
}

impl World {
    /// Once every tick.
    pub(crate) fn things_fall(&mut self) {
        if self.expedition.is_some() || !self.step.is_multiple_of(STEPS_PER_TICK) {
            return;
        }
        if self.chutes.is_none() {
            self.chutes = Some(self.map.chutes(HILLS).into());
        }
        self.rocks();
        if self.step.is_multiple_of(STEPS_PER_SECOND) {
            self.trees();
        }
    }

    /// Whether the turn that this second belongs to has something fall, and at which second. The last `rest` seconds
    /// of a turn stay free.
    fn turn(&self, what: &str, place: u64, second: u64, (every, rest): (u64, u64), pct: u64) -> Option<(u64, Rng)> {
        let turn = second / every;
        let mut dice = Rng::new(place ^ turn.wrapping_mul(0x9e37_79b9_7f4a_7c15), what);
        let at = turn * every + dice.below(every - rest);
        (dice.below(100) < pct).then_some((at, dice))
    }

    /// In a storm the wind takes old trees: how likely, of a hundred turns.
    fn wind_takes(&self, second: u64) -> (u64, i32) {
        let weather = self.sky(second * STEPS_PER_SECOND / STEPS_PER_TICK);
        let from = self.number("windfall_from_wind", 600).min(999);
        let over = (weather.wind.max(0) as u64).saturating_sub(from);
        (self.number("windfall_chance_pct", 60) * over / (1000 - from), weather.wind_to)
    }

    fn trees(&mut self) {
        let second = self.step / STEPS_PER_SECOND;
        // the weather changes slowly: still air now is no gale in five seconds
        if [second.saturating_sub(LANDS), second, second + CREAKS].iter().all(|s| self.wind_takes(*s).0 == 0) {
            return;
        }
        let near: BTreeSet<(i32, i32)> = self
            .bodies()
            .flat_map(|(_, p)| {
                let of = |v: i32| {
                    v.saturating_sub(self.far(TREE_NEAR)).div_euclid(self.far(SQUARE_MM))
                        ..=v.saturating_add(self.far(TREE_NEAR)).div_euclid(self.far(SQUARE_MM))
                };
                of(p.pos.z).flat_map(move |z| of(p.pos.x).map(move |x| (x, z)))
            })
            .collect();
        for (x, z) in near {
            for (when, over) in
                [(second + CREAKS, Over::Creaks), (second, Over::Goes), (second.saturating_sub(LANDS), Over::Lands)]
            {
                let (chance, wind_to) = self.wind_takes(when);
                let place = (u64::from(x as u32) << 32) | u64::from(z as u32);
                let turn = self.turn("windfall", place, when, (TREE_EVERY, 0), chance);
                let Some((_, mut dice)) = turn.filter(|(at, _)| *at == when) else { continue };
                // not all quite the same way
                let turn = ((i64::from(wind_to) * 65536 / (360 * i64::from(ff_weather::DEGREE))) as u16)
                    .wrapping_add(dice.below(8192) as u16)
                    .wrapping_sub(4096);
                self.tree_falls((x, z), dice, turn, over);
            }
        }
    }

    /// One of the tall trees of a square creaks, goes over or lands. What stands under it decides whether it may.
    fn tree_falls(&mut self, (x, z): (i32, i32), mut dice: Rng, turn: u16, over: Over) {
        let (west, south) = (x.saturating_mul(self.far(SQUARE_MM)), z.saturating_mul(self.far(SQUARE_MM)));
        let area = Box3 {
            low: Pos::new(west, i32::MIN, south),
            high: Pos::new(
                west.saturating_add(self.far(SQUARE_MM)),
                i32::MAX,
                south.saturating_add(self.far(SQUARE_MM)),
            ),
        };
        let mut tall = vec![];
        self.map.land().standing(&area, &mut |kind, foot, solid| {
            let high = solid.high.y - foot.y;
            let inside = (west..west + self.far(SQUARE_MM)).contains(&foot.x)
                && (south..south + self.far(SQUARE_MM)).contains(&foot.z);
            if inside && high >= self.far(TALL_MM) && self.content.felled(&kind.name).is_some() {
                tall.push((foot, high));
            }
        });
        if tall.is_empty() {
            return;
        }
        let (foot, high) = tall[dice.below(tall.len() as u64) as usize];
        let key = (foot.x, foot.y, foot.z);
        let falls = Hurt { taken: 0, down: true, turn: (turn >> 8) as u8, back: self.back_at() };
        // what lands is what went over just now
        let due = match over {
            Over::Lands => self.woods.went_down(&key, falls.back - LANDS * STEPS_PER_SECOND),
            _ => !self.cleared().felled.contains(&key),
        };
        if !due || self.map.country(foot.x, foot.z) != Some(WOOD) {
            return;
        }
        let out = |part: i32| (i64::from(part) * i64::from(high) / i64::from(ff_base::UNIT)) as i32;
        let top = self.map.land().on_ground(foot.x + out(sin(turn)), foot.z + out(cos(turn)));
        let way = Way { points: vec![foot, top], wide: self.far(TREE_WIDE_MM), scale: self.scale() };
        let hit: Vec<EntityId> = self.under(&way).into_iter().map(|(_, e)| e).collect();
        if hit.iter().any(|e| self.is_away(*e)) {
            return;
        }
        if over != Over::Lands {
            let seconds = if over == Over::Creaks { CREAKS as u8 } else { 0 };
            self.events
                .push((Audience::Place { pos: foot }, Event::Falls { pos: foot, to: top, rocks: false, seconds }));
            if over == Over::Goes {
                let left = self.to_fell(foot).map_or(0, |(item, _)| self.left_of(foot, item));
                self.woods.set(key, Some(falls));
                self.stop_chopping(key);
                self.trunk_falls(foot, left);
            }
            return;
        }
        hit.into_iter().for_each(|e| self.knock_pin(e));
        let pct = self.number("windfall_hurt_pct", 25);
        for (who, pos) in self.on_the_way(&way, 0, i64::MAX) {
            // whoever has something solid over the head only hears it
            if !self.has_roof(who, pos) {
                self.hit_by_fall(who, pct);
            }
        }
    }

    fn rocks(&mut self) {
        let second = self.step / STEPS_PER_SECOND;
        let ticks = (self.step / STEPS_PER_TICK) as i64;
        let chutes = self.chutes.clone().unwrap_or_default();
        let near: Vec<Pos> = self.bodies().map(|(_, p)| p.pos).collect();
        for (n, points) in (0u64..).zip(chutes.iter()) {
            let (top, end) = (points[0], points[points.len() - 1]);
            if !near.iter().any(|p| flat_way(*p, top).min(flat_way(*p, end)) < self.far(ROCKS_NEAR)) {
                continue;
            }
            for ahead in [PEBBLES, 0] {
                let pct = self.number("rockfall_chance_pct", 60);
                // the last rock lies still before the next turn begins
                let turn = self.turn("rockfall", n, second + ahead, (ROCKS_EVERY, 30), pct);
                let Some((at, _)) = turn else { continue };
                let rain = self.sky(at * STEPS_PER_SECOND / STEPS_PER_TICK).rain;
                if i64::from(rain) < self.number("rockfall_from_rain", 500) as i64 {
                    continue;
                }
                let begins = self.step.is_multiple_of(STEPS_PER_SECOND) && at == second + ahead;
                let way = Way { points: points.to_vec(), wide: self.far(ROCKS_WIDE_MM), scale: self.scale() };
                if begins {
                    let to = self.rocks_end(&way).1;
                    let event = Event::Falls { pos: top, to, rocks: true, seconds: ahead as u8 };
                    self.events.push((Audience::Place { pos: top }, event));
                }
                let from = (ticks - (at * STEPS_PER_SECOND / STEPS_PER_TICK) as i64) * self.far(ROCKS_MM_PER_TICK);
                if ahead == 0 && (0..way.long()).contains(&from) {
                    self.rocks_come(&way, from, from + self.far(ROCKS_MM_PER_TICK));
                }
            }
        }
    }

    /// How far rocks come, and where that is: to the end of their way, or to the first wall that
    /// holds them. What belongs to a team that is away stops them as well: nothing of it is touched.
    fn rocks_end(&self, way: &Way) -> (i64, Pos) {
        let strong = self.number("rockfall_stopped_by_health", 700);
        let holds = |e: &EntityId| {
            let Some(Shape::Block { kind: ff_api::BuildKind::Structure { id }, .. }) =
                self.building.get(*e).map(|b| &b.shape)
            else {
                return false;
            };
            self.content.structure(*id).is_some_and(|s| u64::from(s.health) >= strong && s.size.y >= 2000)
        };
        let stop = self.under(way).into_iter().filter(|(_, e)| holds(e) || self.is_away(*e)).map(|(far, _)| far).min();
        let whole = way.long();
        let far = stop.unwrap_or(whole).min(whole);
        let mut left = far;
        for p in way.points.windows(2) {
            let long = flat_way(p[0], p[1]);
            if left <= long {
                let part = |a: i32, b: i32| a + (i64::from(b - a) * left / long.max(1)) as i32;
                return (far, self.map.land().on_ground(part(p[0].x, p[1].x), part(p[0].z, p[1].z)));
            }
            left -= long;
        }
        (far, way.points[way.points.len() - 1])
    }

    /// Everything on one stretch of the way is hit.
    fn rocks_come(&mut self, way: &Way, from: i64, to: i64) {
        let far = self.rocks_end(way).0;
        if from >= far {
            return;
        }
        let to = to.min(far);
        for (at, entity) in self.under(way) {
            if (from..to).contains(&at) {
                self.knock_pin(entity);
            }
        }
        let pct = self.number("rockfall_hurt_pct", 35);
        for (who, _) in self.on_the_way(way, from, to) {
            self.hit_by_fall(who, pct);
        }
    }

    /// Everything built that stands on the way, with how far along.
    fn under(&self, way: &Way) -> Vec<(i64, EntityId)> {
        let mut out: Vec<(i64, EntityId)> = vec![];
        for (_, area) in way.boxes() {
            for entity in self.building.blocks_near(&area) {
                if out.iter().any(|(_, e)| *e == entity) {
                    continue;
                }
                let Some(solid) = self.building.solid(entity) else { continue };
                if let Some(at) = first_met(way, &solid) {
                    out.push((at, entity));
                }
            }
        }
        out.sort_unstable();
        out
    }

    fn on_the_way(&self, way: &Way, from: i64, to: i64) -> Vec<(PlayerId, Pos)> {
        let here = self.bodies().filter(|(id, p)| p.here && !self.fights.has_fallen(*id));
        here.filter(|(_, p)| way.along(p.pos).is_some_and(|at| (from..to).contains(&at)))
            .map(|(id, p)| (id, p.pos))
            .collect()
    }

    fn is_away(&self, entity: EntityId) -> bool {
        self.building.get(entity).is_some_and(|b| !self.is_online(b.team))
    }

    fn has_roof(&self, who: PlayerId, at: Pos) -> bool {
        let half = self.arm(who, 100);
        let over = Box3 {
            low: at.plus(Pos::new(-half, self.arm(who, 2000), -half)),
            high: at.plus(Pos::new(half, self.far(8000), half)),
        };
        let mut met = false;
        ff_api::Solids::solids(&self.building, &over, &mut |_| met = true);
        met
    }

    fn knock_pin(&mut self, entity: EntityId) {
        let Some(site) = self.building.get(entity).map(|b| b.site) else { return };
        self.change(site, SiteChange::BreakPin { entity });
    }

    fn hit_by_fall(&mut self, id: PlayerId, pct: u64) {
        if let Some((team, pos)) = self.players.get(id).map(|p| (p.team, p.pos)) {
            // nobody stays in the saddle; who sits on nothing is refused
            let _ = self.dismount(Who { id, team, pos });
        }
        self.wounded_by_land(id, pct.min(100) as i64);
    }
}

/// How far along a way it first meets a box, looked at once every metre.
fn first_met(way: &Way, solid: &Box3) -> Option<i64> {
    let wide = way.wide.min(2_000 * i64::from(way.scale)) as i32;
    let mut before = 0;
    for p in way.points.windows(2) {
        let long = flat_way(p[0], p[1]);
        for at in (0..=long).step_by(1000 * way.scale as usize) {
            let part = |a: i32, b: i32| a + (i64::from(b - a) * at / long.max(1)) as i32;
            let (x, y, z) = (part(p[0].x, p[1].x), part(p[0].y, p[1].y), part(p[0].z, p[1].z));
            let area = Box3 {
                low: Pos::new(x - wide, y - 1000 * way.scale, z - wide),
                high: Pos::new(x + wide, y + 3000 * way.scale, z + wide),
            };
            if solid.overlaps(&area) {
                return Some(before + at);
            }
        }
        before += long;
    }
    None
}
