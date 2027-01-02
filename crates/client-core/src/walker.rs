//! The own body: moves at once, with the server's own code.

use crate::covers::Covers;
use ff_animals::{Gait, Limits, Reins};
use ff_api::{BodySize, Box3, EntityId, Solids};
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_building::Building;
use ff_building::{Above, Walks};
use ff_content::Knack;
use ff_players::{crawl, walk, Input, Motion};
use ff_terrain::{Cleared, Map};

/// One step in the unit in which time is counted: microseconds times steps per second.
const STEP: u64 = 1_000_000;
/// After a long pause it does not try to catch up on everything.
const MOST_STEPS: u64 = 15;

/// What the player rides or pushes. It moves then, and takes the player along.
#[derive(Clone, Copy)]
pub struct Riding {
    pub entity: EntityId,
    pub gait: Gait,
    pub limits: Limits,
    /// The seat on a cart that goes its round by itself; the player steers nothing.
    pub seat: Option<u16>,
}

#[derive(Default)]
pub struct Walker {
    /// Whether jump is down right now.
    down: bool,
    pub pos: Pos,
    /// One step earlier, to draw in between.
    pub before: Pos,
    pub size: BodySize,
    pub motion: Motion,
    pub riding: Option<Riding>,
    /// It is a clockwork spider that moves, with so many percent of the usual pace. The body stays behind.
    pub crawls: Option<u32>,
    pub input: Input,
    late: u64,
    /// What is drawn is this far from what is right, in millimetres. It fades away, so a
    /// correction is never seen as a jerk.
    offset: [f64; 3],
    /// What the trades and the meal of the player change, as the server told it.
    pub knack: Knack,
    /// How the legs carry the player, as the server told it.
    pub limp: Limp,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Limp {
    /// In percent of the usual speed on foot.
    pub pct: u32,
    pub runs: bool,
}

impl Default for Limp {
    fn default() -> Self {
        Self { pct: 100, runs: true }
    }
}

/// Everything solid, but not what the body is inside of. That never happens on the server: a
/// wall was put up or a door shut there before we came, and we don't know yet that we were
/// stopped. Without this the body would jump on top of it until the server's word is here.
pub struct Around<'a> {
    pub land: Cleared<'a>,
    pub building: &'a Building,
    /// The skins that are walls to this body.
    pub skins: Option<&'a dyn Solids>,
    pub body: Box3,
}

impl Solids for Around<'_> {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        let mut out = |b: &Box3| {
            if !b.overlaps(&self.body) {
                each(b);
            }
        };
        (&self.land, self.building).solids(area, &mut out);
        if let Some(skins) = self.skins {
            skins.solids(area, &mut out);
        }
    }
    fn walking(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        (&self.land, self.building).walking(area, &mut |b| {
            if !b.overlaps(&self.body) {
                each(b);
            }
        });
    }
    fn ladders(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        (&self.land, self.building).ladders(area, each);
    }
    fn belts(&self, area: &Box3, each: &mut dyn FnMut(&Box3, [i32; 2])) {
        (&self.land, self.building).belts(area, each);
    }
}

/// Nobody sees an offset as small as this, also in degrees.
const NOTHING_MM: f64 = 0.01;
/// The difference halves in this time.
const HALF_US: f64 = 150_000.0;
/// Farther off than this, for example after a fall that we didn't know of: no gliding.
const GLIDE_MM: f64 = 5000.0;
/// A rise by more than this in one step of a ride is a kerb or stair, not a slope.
const KERB_MM: i32 = 150;

/// What to add to the right place so that nothing jumps. Nothing if it is too far.
pub fn offset(drawn: [f64; 3], right: [f64; 3]) -> [f64; 3] {
    let off: [f64; 3] = std::array::from_fn(|i| drawn[i] - right[i]);
    let near = off.iter().map(|o| o * o).sum::<f64>() < GLIDE_MM * GLIDE_MM;
    off.map(|o| if near { o } else { 0.0 })
}

pub fn fade(offset: &mut [f64], microseconds: u64) {
    let part = (-(microseconds as f64) / HALF_US).exp2();
    // Halving alone never ends: whoever stands still would never be drawn exactly where they are.
    offset.iter_mut().for_each(|o| *o = if o.abs() < NOTHING_MM { 0.0 } else { *o * part });
}

pub fn reins(input: &Input) -> Reins {
    Reins {
        right: input.right,
        forward: input.forward,
        turn: input.turn,
        sprint: input.sprint,
        climb: climb(input),
        pct: 100,
    }
}

/// Jump goes up, crouch goes down: only what flies heeds it.
fn climb(input: &Input) -> i8 {
    i8::from(input.jump) - i8::from(input.crouch)
}

impl Walker {
    pub fn at(pos: Pos) -> Self {
        Self { pos, before: pos, ..Self::default() }
    }

    /// Steps of a place in one millimetre of the own body.
    pub fn factor(&self, land: &Map) -> i32 {
        self.size.factor(land.scale())
    }

    /// What the player holds down now. A short tap on jump doesn't get lost between steps.
    pub fn hold(&mut self, input: Input) {
        self.down = input.jump;
        self.input = Input { jump: input.jump || self.input.jump, ..input };
    }

    /// Lets time pass, and says how many steps are due.
    pub fn steps(&mut self, microseconds: u64) -> u64 {
        self.late = (self.late + microseconds.min(STEP) * STEPS_PER_SECOND).min(STEP * MOST_STEPS);
        let due = self.late / STEP;
        self.late %= STEP;
        fade(&mut self.offset, microseconds);
        due
    }

    /// Way to the next step, 0 to 999.
    pub fn part(&self) -> u32 {
        (self.late * 1000 / STEP) as u32
    }

    /// Where to draw the feet.
    pub fn feet(&self) -> [f64; 3] {
        let part = self.late as f64 / STEP as f64;
        let between = |a: i32, b: i32| f64::from(a) + (f64::from(b) - f64::from(a)) * part;
        let (a, b, o) = (self.before, self.pos, self.offset);
        [between(a.x, b.x) + o[0], between(a.y, b.y) + o[1], between(a.z, b.z) + o[2]]
    }

    /// The body is really there, and what is drawn glides over to it.
    pub fn correct(&mut self, right: &Self) {
        self.correct_from(self.feet(), right);
    }

    /// The same if the feet were drawn at `old`.
    pub fn correct_from(&mut self, old: [f64; 3], right: &Self) {
        (self.pos, self.before, self.motion) = (right.pos, right.before, right.motion);
        (self.size, self.riding, self.crawls) = (right.size, right.riding, right.crawls);
        self.offset = [0.0; 3];
        self.offset = offset(old, self.feet());
    }

    /// Somewhere else, on foot. What is drawn glides over.
    pub fn put(&mut self, pos: Pos) {
        self.correct(&Self { size: self.size, ..Self::at(pos) });
    }

    /// A horse or cart takes a kerb at once, which would jolt the eyes: they glide up instead.
    fn climb(&mut self) {
        let rise = self.pos.y - self.before.y;
        if rise > KERB_MM {
            self.before.y = self.pos.y;
            self.offset[1] -= f64::from(rise);
        }
    }

    /// Goes one step and gives the input that was used for it.
    pub fn step(&mut self, land: Cleared, building: &Building, covers: &Covers) -> Input {
        if self.riding.is_none() {
            self.input.sprint &= self.limp.runs;
        }
        let used = self.input;
        self.before = self.pos;
        // Trees and rocks belong to the land, exactly as in the world.
        let body = match (&self.riding, self.crawls) {
            (Some(_), _) => ff_animals::body(self.pos, land.map.scale()),
            (None, Some(_)) => ff_players::spider(self.pos),
            (None, None) => ff_players::body(self.pos, self.factor(land.map)),
        };
        // Only somebody small who walks gets under a skin or stands on one, see `Skins::walks`.
        let on_foot = self.riding.is_none() && self.crawls.is_none();
        let small = on_foot && land.map.scale() > 1 && self.factor(land.map) == 1;
        let walks = covers.walks(self.pos, ff_api::Ground::floor(land.map, self.pos), small);
        // A clockwork spider under a skin goes on under it, and meets the others as walls.
        let outside = covers.skins().from(self.pos);
        let skins: Option<&dyn Solids> = match self.crawls {
            Some(_) => Some(&outside),
            None => (walks == Walks::Against).then_some(covers.skins() as &dyn Solids),
        };
        let above = Above { land: land.map, skins: covers.skins() };
        let map = land.map;
        let solids = Around { land, building, skins, body };
        match &mut self.riding {
            Some(r) if r.seat.is_some() => {}
            Some(r) => {
                let reins = Reins { pct: self.knack.ride_pct, ..reins(&used) };
                ff_animals::ride(&mut self.pos, &mut r.gait, &reins, &r.limits, map, &solids);
            }
            None if self.crawls.is_some() => {
                let pace = self.crawls.unwrap_or(100);
                crawl(&mut self.pos, &mut self.motion, &used, pace, map, &solids);
            }
            None => {
                walk(
                    self.factor(map),
                    &mut self.pos,
                    &mut self.motion,
                    &used,
                    self.knack.walk_pct * self.limp.pct / 100,
                    if walks == Walks::On { &above } else { map },
                    &solids,
                );
            }
        }
        if self.riding.is_some() {
            self.climb();
        }
        // At the helm of what flies, jump counts for as long as it is held, not once.
        self.input.jump = self.down && self.riding.is_some_and(|r| r.limits.flies());
        used
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// A player who stands still is drawn exactly there soon after any correction.
    #[test]
    fn a_correction_ends() {
        let mut off = [200.0, -3040.0, 0.3];
        (0..240).for_each(|_| fade(&mut off, 16_667));
        assert_eq!(off, [0.0; 3]);
    }

    #[test]
    fn a_ride_up_a_kerb_does_not_jolt() {
        let mut w = Walker::at(Pos::new(0, 0, 0));
        w.pos = Pos::new(200, 300, 0);
        w.climb();
        assert!(w.feet()[1].abs() < 1.0, "{:?}", w.feet());
        let mut last = w.feet()[1];
        for _ in 0..120 {
            w.steps(16_667);
            w.before = w.pos;
            assert!((0.0..40.0).contains(&(w.feet()[1] - last)), "{:?}", w.feet());
            last = w.feet()[1];
        }
        assert!((last - 300.0).abs() < 1.0, "{last}");
    }

    #[test]
    fn trees_stop_the_own_body() {
        let content = Arc::new(crate::content().unwrap());
        let map = Map::from_pack(&content, include_bytes!("../../terrain/tests/golden.ffmap")).unwrap();
        let mut trees = vec![];
        let all = Box3 { low: Pos::new(-100_000, -99_000, -100_000), high: Pos::new(100_000, 99_000, 100_000) };
        map.solids(&all, &mut |b| trees.push(*b));
        let building = Building::new();
        let mut stopped = 0;
        for tree in trees.iter().take(50) {
            // From 3 m south straight to its middle.
            let (x, z) = (tree.low.x.midpoint(tree.high.x), tree.low.z - 3000);
            let mut w = Walker::at(map.land().on_ground(x, z));
            w.hold(Input { forward: 127, ..Input::default() });
            for _ in 0..200 {
                w.step(Cleared { map: &map, felled: &Default::default() }, &building, &Default::default());
                map.solids(&ff_players::body(w.pos, 1), &mut |b| panic!("{:?} is inside {b:?}", w.pos));
            }
            stopped += u32::from(w.pos.z == tree.low.z - 300);
        }
        assert!(stopped > 10, "{stopped}");
    }
}
