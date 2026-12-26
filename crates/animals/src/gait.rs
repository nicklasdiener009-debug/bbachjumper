//! How a horse and a hand cart move, in whole numbers.
//!
//! As with walking, two things hold after every step: the body shares no space with a
//! solid, and it is not below the land. Every place is checked before the body goes there.

use ff_api::{Box3, Ground, Solids};
use ff_base::{cos, sin, wire_struct, Pos, STEPS_PER_SECOND, UNIT};

/// Parts of a millimetre.
const PARTS: i32 = 65536;
/// A square, because boxes don't turn by less than a quarter. Wider than a player, and
/// high enough that the rider is always inside it.
const HALF_MM: i32 = 700;
const TALL_MM: i32 = 2400;
/// A kerb that needs no detour. Stairs are higher.
pub(crate) const STAIR_MM: i32 = 300;
/// A step is cut into pieces of at most this, so that nothing thin is jumped over.
const PIECE_MM: i32 = 100;
/// The slope is measured this far to each side.
const SLOPE_MM: i32 = 200;
const GRAVITY: i32 = per_step(15_000) / STEPS_PER_SECOND as i32;
const FASTEST_FALL: i32 = per_step(50_000);
/// The fastest that `Rules` allows.
const FASTEST: i32 = per_step(40_000);
/// The most an axis of the reins can ask for.
const FULL: i32 = 127;

pub(crate) const fn per_step(mm_per_second: u32) -> i32 {
    (mm_per_second as i64 * PARTS as i64 / STEPS_PER_SECOND as i64) as i32
}

/// What the rider holds down: the same as when walking. `turn` is where they look.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Reins {
    pub right: i8,
    pub forward: i8,
    pub turn: u16,
    pub sprint: bool,
    /// Speed that this rider gets out of the horse, in percent. 0 as 100.
    pub pct: u32,
}

/// Speeds in parts of a millimetre in one step, turns in parts of a full turn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Limits {
    /// A rider can get more speed out of it: a horse, not a hand cart.
    pub spurred: bool,
    pub fastest: i32,
    /// The same while water carries it.
    pub afloat: i32,
    /// How deep it lies in the water, in millimetres. `i32::MAX` for what doesn't float.
    pub draught: i32,
    /// How much of the fastest it does without sprinting.
    pub easy_pct: u32,
    pub back: i32,
    pub gain: i32,
    pub brake: i32,
    pub turn_slow: i32,
    /// At its fastest.
    pub turn_fast: i32,
}

impl Limits {
    /// A wagon without fire goes nowhere, and its front wheels stay as they are.
    pub fn cold(self) -> Self {
        Self { fastest: 0, afloat: 0, back: 0, turn_slow: 0, turn_fast: 0, ..self }
    }

    /// The same for a horse with this much of a bought one's speed, on land and in water.
    pub fn paced(self, pct: u8) -> Self {
        let paced = |v: i32| (i64::from(v) * i64::from(pct) / 100).min(i64::from(i32::MAX)) as i32;
        Self { fastest: paced(self.fastest), afloat: paced(self.afloat), ..self }
    }
}

wire_struct! {
    /// What a body remembers between steps besides its place.
    #[derive(Copy, Default)]
    pub struct Gait {
        /// Where its head points.
        pub heading: u16,
        /// Along the heading; below 0 when it goes back.
        pub speed: i32,
        /// Parts of a millimetre beyond `pos`.
        pub x: u16,
        pub y: u16,
        pub z: u16,
        /// Speed upwards. It never jumps, so at most 0.
        pub up: i32,
    }
}

impl Gait {
    pub fn mm_per_s(&self) -> i32 {
        (i64::from(self.speed) * STEPS_PER_SECOND as i64 / i64::from(PARTS)) as i32
    }
    pub fn possible(&self) -> bool {
        (-FASTEST..=FASTEST).contains(&self.speed) && (-FASTEST_FALL..=0).contains(&self.up)
    }
    pub(crate) fn rests(&self) -> bool {
        self.speed == 0 && self.up == 0 && self.y == 0
    }
}

/// The land as something that floats feels it: where the water is deep enough, it is carried
/// as high as that.
pub(crate) struct Afloat<'a> {
    pub ground: &'a dyn Ground,
    pub draught: i32,
}

impl Afloat<'_> {
    /// How high the water carries it here, where it is too deep to stand.
    pub fn carries(&self, x: i32, z: i32) -> Option<i32> {
        if self.draught == i32::MAX {
            return None;
        }
        let high = self.ground.water(x, z)?.saturating_sub(self.draught);
        (high > self.ground.height(x, z)).then_some(high)
    }
}

impl Ground for Afloat<'_> {
    fn height(&self, x: i32, z: i32) -> i32 {
        self.carries(x, z).unwrap_or_else(|| self.ground.height(x, z))
    }
    fn inside(&self, x: i32, z: i32) -> bool {
        self.ground.inside(x, z)
    }
}

pub fn body(pos: Pos) -> Box3 {
    Box3::standing(pos, Pos::new(2 * HALF_MM, TALL_MM, 2 * HALF_MM), 0)
}

fn person(pos: Pos) -> Box3 {
    Box3::standing(pos, Pos::new(600, 1800, 600), 0)
}

fn free(space: &Box3, solids: &dyn Solids) -> bool {
    let mut free = true;
    solids.solids(space, &mut |b| free &= !b.overlaps(space));
    free
}

/// Whether a horse has room here.
pub(crate) fn room(pos: Pos, solids: &dyn Solids) -> bool {
    free(&body(pos), solids)
}

pub(crate) fn person_fits(pos: Pos, solids: &dyn Solids) -> bool {
    free(&person(pos), solids)
}

pub(crate) fn fits(pos: Pos, ground: &dyn Ground, solids: &dyn Solids) -> bool {
    ground.inside(pos.x, pos.z) && pos.y >= ground.height(pos.x, pos.z) && free(&body(pos), solids)
}

/// Whether something carries it here: a new one is never put into the air.
pub(crate) fn carried(pos: Pos, ground: &dyn Ground, solids: &dyn Solids) -> bool {
    let near = pos.y.saturating_sub(STAIR_MM);
    let sides = [-HALF_MM, 0, HALF_MM];
    let mut under = body(pos);
    (under.low.y, under.high.y) = (near.saturating_sub(1), pos.y);
    let land = |x: i32, z: i32| {
        let p = pos.plus(Pos::new(x, 0, z));
        ground.height(p.x, p.z) >= near
    };
    sides.iter().any(|x| sides.iter().any(|z| land(*x, *z))) || !free(&under, solids)
}

/// The nearest place above, or this one, where no solid is in the way.
pub(crate) fn raised(mut pos: Pos, solids: &dyn Solids) -> Pos {
    loop {
        let (space, mut top) = (body(pos), None);
        solids.solids(&space, &mut |b| top = top.max(b.overlaps(&space).then_some(b.high.y)));
        let Some(top) = top else { return pos };
        pos.y = top;
    }
}

/// Whether a person gets from one place to the other without passing through a solid.
/// Looks above kerbs and steps. For places within reach of each other.
pub fn free_way(from: Pos, to: Pos, solids: &dyn Solids) -> bool {
    let far = i64::from(from.x.abs_diff(to.x).max(from.y.abs_diff(to.y)).max(from.z.abs_diff(to.z)));
    // Half the width of a person, so that one place overlaps the next.
    let pieces = (far + 299) / 300 + i64::from(far == 0);
    let between = |a: i32, b: i32, k: i64| (i64::from(a) + (i64::from(b) - i64::from(a)) * k / pieces) as i32;
    (0..=pieces).all(|k| {
        let mut space = person(Pos::new(between(from.x, to.x, k), between(from.y, to.y, k), between(from.z, to.z, k)));
        space.low.y = space.low.y.saturating_add(600);
        free(&space, solids)
    })
}

struct Near<'a> {
    ground: &'a dyn Ground,
    solids: Vec<Box3>,
}

impl Near<'_> {
    /// Everything that a step of `far` can reach: each piece goes down by at most a stair,
    /// and up by at most one for each of its two directions.
    fn gather(&mut self, solids: &dyn Solids, pos: Pos, far: i32, fall: i32) {
        let side = HALF_MM + far + 1;
        let stairs = (far / PIECE_MM + 1) * STAIR_MM;
        let low = Pos::new(-side, -fall - stairs - 2, -side);
        let high = Pos::new(side, TALL_MM + 2 * stairs, side);
        self.solids.clear();
        solids.solids(&Box3 { low: pos.plus(low), high: pos.plus(high) }, &mut |b| self.solids.push(*b));
    }

    fn blocked(&self, pos: Pos) -> Option<i32> {
        let body = body(pos);
        self.solids.iter().filter(|b| b.overlaps(&body)).map(|b| b.high.y).max()
    }

    /// What carries a body at `pos`: the land, or the highest top under its feet.
    fn floor(&self, pos: Pos) -> i32 {
        let mut column = body(pos);
        (column.low.y, column.high.y) = (i32::MIN, i32::MAX);
        let tops = self.solids.iter().filter(|b| b.overlaps(&column)).map(|b| b.high.y).filter(|y| *y <= pos.y);
        tops.fold(self.ground.height(pos.x, pos.z), i32::max)
    }

    /// Steeper than about 40 degrees.
    fn steep(&self, pos: Pos) -> bool {
        let h = |x, z| {
            let p = pos.plus(Pos::new(x, 0, z));
            i64::from(self.ground.height(p.x, p.z))
        };
        let (x, z) = (h(SLOPE_MM, 0) - h(-SLOPE_MM, 0), h(0, SLOPE_MM) - h(0, -SLOPE_MM));
        let most = i128::from(2 * SLOPE_MM) * 84 / 100;
        i128::from(x).pow(2) + i128::from(z).pow(2) > most * most
    }

    /// Where it ends up when it goes one piece from `from`, or `None`.
    fn go(&self, from: Pos, way: Pos, standing: bool) -> Option<Pos> {
        let to = from.plus(way);
        if way == Pos::default() {
            return Some(from);
        }
        if !self.ground.inside(to.x, to.z) {
            return None;
        }
        let land = self.ground.height(to.x, to.z);
        if land > to.y && (land.saturating_sub(to.y) > STAIR_MM || self.steep(to)) {
            return None;
        }
        let there = Pos { y: to.y.max(land), ..to };
        let Some(top) = self.blocked(there) else { return Some(there) };
        let kerb = Pos { y: top, ..to };
        let good = standing
            && top.saturating_sub(from.y) <= STAIR_MM
            && self.blocked(kerb).is_none()
            && self.blocked(Pos { y: top, ..from }).is_none();
        good.then_some(kerb)
    }
}

/// Splits a sum of parts into whole millimetres and the rest.
fn whole(rest: u16, parts: i64) -> (i32, u16) {
    let sum = i64::from(rest) + parts;
    (sum.div_euclid(PARTS.into()) as i32, sum.rem_euclid(PARTS.into()) as u16)
}

/// The speed and the direction that the rider asks for.
fn wish(reins: &Reins, heading: u16, limits: &Limits) -> (i32, u16) {
    let (right, forward) = (i32::from(reins.right).clamp(-FULL, FULL), i32::from(reins.forward).clamp(-FULL, FULL));
    if forward < 0 {
        return (limits.back * forward / FULL, heading);
    }
    if right == 0 && forward == 0 {
        return (0, heading);
    }
    // Sideways keys bend the way: half a right angle while going, a whole one from a stand.
    let bend = right * if forward > 0 { 8192 } else { 16384 } / FULL;
    let way = reins.turn.wrapping_add(bend as u16);
    let pct = if reins.sprint { 100 } else { i64::from(limits.easy_pct) };
    let asked = i64::from(forward.max(right.abs())) * pct;
    ((i64::from(limits.fastest) * asked / i64::from(FULL * 100)) as i32, way)
}

/// One step of one body. Gives the speed in mm/s at which it has just hit the ground, 0
/// otherwise. Clients use it, too, to show their own steps without waiting.
pub fn ride(
    pos: &mut Pos,
    gait: &mut Gait,
    reins: &Reins,
    limits: &Limits,
    ground: &dyn Ground,
    solids: &dyn Solids,
) -> u32 {
    let mut limits = *limits;
    if ground.soft(*pos) {
        limits.fastest /= 2;
    }
    let water = Afloat { ground, draught: limits.draught };
    let ground: &dyn Ground = &water;
    // Just above the water it is still in it, and falls no harder than that.
    let floats = |p: Pos| water.carries(p.x, p.z).is_some_and(|high| p.y.saturating_sub(high) <= STAIR_MM);
    if floats(*pos) {
        limits.fastest = limits.afloat;
    }
    if limits.spurred && reins.pct > 0 {
        let fast = i64::from(limits.fastest) * i64::from(reins.pct) / 100;
        limits.fastest = fast.min(i64::from(FASTEST)) as i32;
    }
    let limits = &limits;
    let (asked, way) = wish(reins, gait.heading, limits);
    // Turning: slower the faster it goes. A sharp bend takes the speed out first.
    let off = i32::from(way.wrapping_sub(gait.heading) as i16);
    let share = i64::from(gait.speed.abs()).min(i64::from(limits.fastest));
    let less = i64::from(limits.turn_slow - limits.turn_fast) * share / i64::from(limits.fastest.max(1));
    let most = (limits.turn_slow - less as i32).max(0);
    gait.heading = gait.heading.wrapping_add(off.clamp(-most, most) as u16);
    let asked = if off.abs() > 8192 && asked > 0 { asked.min(limits.fastest / 4) } else { asked };
    let slower = asked.abs() < gait.speed.abs() || (asked < 0) != (gait.speed < 0) && gait.speed != 0;
    let change = if slower { limits.brake } else { limits.gain };
    gait.speed += (asked - gait.speed).clamp(-change, change);

    let mut near = Near { ground, solids: Vec::new() };
    let mut p = *pos;
    // The land or a solid may have come to where the body is: up it goes.
    p.y = p.y.max(ground.height(p.x, p.z));
    let far = gait.speed.abs() / PARTS + 2;
    let fall = -gait.up / PARTS + 2;
    near.gather(solids, p, far, fall);
    while let Some(top) = near.blocked(p) {
        p.y = top;
        near.gather(solids, p, far, fall);
    }
    if p.y != pos.y {
        (gait.y, gait.up) = (0, 0);
    }
    let mut standing = gait.up == 0 && gait.y == 0 && p.y == near.floor(p);

    let along = |v: i32| i64::from(gait.speed) * i64::from(v) / i64::from(UNIT);
    let (dx, x) = whole(gait.x, along(sin(gait.heading)));
    let (dz, z) = whole(gait.z, along(cos(gait.heading)));
    (gait.x, gait.z) = (x, z);
    let pieces = (dx.abs().max(dz.abs()) + PIECE_MM - 1).max(PIECE_MM) / PIECE_MM;
    let part = |all: i32, k: i32| all * (k + 1) / pieces - all * k / pieces;
    let mut hits = 0;
    for k in 0..pieces {
        for way in [Pos::new(part(dx, k), 0, 0), Pos::new(0, 0, part(dz, k))] {
            match near.go(p, way, standing) {
                Some(to) => p = to,
                None => hits += 1,
            }
        }
        let floor = near.floor(p);
        if standing && p.y.saturating_sub(floor) <= STAIR_MM {
            p.y = floor;
        } else {
            standing = false;
        }
    }
    if hits > 0 {
        // Along a wall it slows down; straight into one it stops.
        let least = dx.abs().min(dz.abs());
        gait.speed = if hits > pieces || least == 0 { 0 } else { gait.speed - gait.speed / 8 };
    }

    let mut landed = 0;
    if !standing {
        let floor = near.floor(p);
        let (dy, rest) = whole(gait.y, i64::from(gait.up) - i64::from(GRAVITY / 2));
        (gait.y, gait.up) = (rest, (gait.up - GRAVITY).max(-FASTEST_FALL));
        p.y = p.y.saturating_add(dy);
        if p.y <= floor {
            p.y = floor;
            landed = (i64::from(-gait.up) * STEPS_PER_SECOND as i64 / i64::from(PARTS)) as u32;
            (gait.y, gait.up) = (0, 0);
            if floats(p) {
                landed = 0;
            }
        }
    }
    *pos = p;
    landed
}
