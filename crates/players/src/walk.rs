//! Walking, jumping, falling and swimming, in whole numbers.
//!
//! Every measure here is in millimetres of the body itself. A body of factor 12 is twelve times as big as the measures
//! say, in steps of `Pos`, and walks, jumps and falls twelve times as far in the same time. `Frame` holds the factor.
//!
//! Two things hold after every step: no body shares space with a solid, and none is
//! below the land, or deeper in water than it carries them. Every place a body moves to is checked for both before it goes there.

use crate::Input;
use ff_api::{Box3, Ground, Solids};
use ff_base::{cos, isqrt, sin, wire_struct, Pos, STEPS_PER_SECOND, UNIT};

/// Parts of a millimetre. Without them slow or slanted walks would lose their way.
const PARTS: i64 = 65536;
/// The most an input axis can ask for.
const FULL: i64 = 127;

/// Millimetres a second, walking and running.
pub const WALK_MM_S: i32 = 4000;
pub const SPRINT_MM_S: i32 = 7000;
pub const CREEP_MM_S: i32 = 1700;

/// Starting values, as parts of a millimetre in one step.
const WALK: i64 = per_step(WALK_MM_S as i64);
const SPRINT: i64 = per_step(SPRINT_MM_S as i64);
const CREEP: i64 = per_step(CREEP_MM_S as i64);
/// 6 m/s up against 15 m/s2 down: 1.2 m high, 0.8 s long.
const JUMP: i64 = per_step(6000);
/// The most that sprint greaves throw a body up.
const LEAP: i64 = per_step(10_000);
const GRAVITY: i64 = per_step(15_000) / STEPS_PER_SECOND as i64;
const FASTEST_FALL: i64 = per_step(50_000);

/// Height of a stair that needs no jump.
const STAIR_MM: i32 = 500;
/// Height of a stair that a jumping or falling body still gets onto, or a jump on stairs
/// would end at the front of the next one.
const LEDGE_MM: i32 = 250;
/// Who runs into the end of a wall no deeper than this slides past it, as something round
/// would. Without it the frame of a door catches everyone who isn't right in the middle.
const CORNER_MM: i32 = 200;
/// What moves: how wide and how high it is, and whether it clings to walls.
#[derive(Clone, Copy)]
pub(crate) struct Frame {
    half: i32,
    tall: i32,
    clings: bool,
    factor: i32,
}

pub(crate) const PERSON: Frame = Frame { half: 300, tall: 1800, clings: false, factor: 1 };
/// The clockwork spider goes up whatever a person stops at, and through any gap as big as itself.
pub(crate) const SPIDER: Frame = Frame { half: 250, tall: 400, clings: true, factor: 1 };

impl Frame {
    /// The same body, so many times as big.
    pub(crate) const fn sized(self, factor: i32) -> Self {
        Self { half: self.half * factor, tall: self.tall * factor, factor, ..self }
    }

    /// A length of this body, in steps.
    fn of(&self, mm: i32) -> i32 {
        mm * self.factor
    }

    /// The same for a speed.
    fn pace(&self, parts: i64) -> i64 {
        parts * i64::from(self.factor)
    }

    pub(crate) fn at(&self, pos: Pos) -> Box3 {
        Box3::standing(pos, Pos::new(2 * self.half, self.tall, 2 * self.half), 0)
    }
}

/// More than anyone moves or looks sideways in one step: a step and past a corner.
const REACH_MM: i32 = 120 + CORNER_MM;
/// The slope is measured this far to each side.
const SLOPE_MM: i32 = 100;
/// Up and down a ladder: four rungs of 0.30 m a second.
const CLIMB: i64 = per_step(1200);
/// Who swims has the feet this far under the water: head and neck are out.
const AFLOAT_MM: i32 = 1400;
/// Water up to here doesn't slow anybody, and who swims goes at this part of the usual speed.
const WADES_MM: i32 = 400;
const SWIMS_PCT: i64 = 45;
/// So high above the water somebody in it can pull themselves onto a dock or a steep bank, and how fast.
const OUT_MM: i32 = 700;
const HAUL: i64 = per_step(1600);
/// The bank or dock in front of them is looked for this far ahead, and the water this far behind.
const AHEAD_MM: i32 = 60;
const BEHIND_MM: i32 = 700;
/// So near in front of a ladder a body has hold of it.
const GRIP_MM: i32 = 100;
/// Feet drawn no higher than this above the floor still stand on it.
const FOOT_MM: i32 = 60;

/// True for a rise of `x` and `z` across so much that is more than one in one.
fn too_much(x: i64, z: i64, across: i32) -> bool {
    let across = i64::from(across);
    i128::from(x).pow(2) + i128::from(z).pow(2) > i128::from(across + across / 40).pow(2)
}

const fn per_step(mm_per_second: i64) -> i64 {
    mm_per_second * PARTS / STEPS_PER_SECOND as i64
}

wire_struct! {
    /// What a body remembers between steps besides its place.
    #[derive(Copy, Default)]
    pub struct Motion {
        /// Parts of a millimetre beyond `pos`.
        pub x: u16,
        pub y: u16,
        pub z: u16,
        /// Speed upwards, in parts of a millimetre in one step.
        pub up: i32,
    }
}

impl Motion {
    /// For a body of this factor.
    pub fn possible(&self, factor: i32) -> bool {
        let of = |parts: i64| parts * i64::from(factor);
        (of(-FASTEST_FALL)..=of(LEAP)).contains(&i64::from(self.up))
    }

    /// Throws somebody of this factor upwards with so much speed, unless they are in the air already.
    pub(crate) fn leap(&mut self, mm_per_s: i32, factor: i32) -> bool {
        let still = self.up == 0 && self.y == 0;
        if still {
            self.up = per_step(i64::from(mm_per_s)).clamp(0, LEAP) as i32 * factor;
        }
        still
    }
}

/// The land as a body of this factor feels it: where the water is deep enough, it carries them.
pub struct Afloat<'a>(pub &'a dyn Ground, pub i32);

impl Afloat<'_> {
    fn carries(&self, x: i32, z: i32) -> Option<i32> {
        let high = self.0.water(x, z)?.saturating_sub(AFLOAT_MM * self.1);
        (high > self.0.height(x, z)).then_some(high)
    }
}

impl Ground for Afloat<'_> {
    fn scale(&self) -> i32 {
        self.0.scale()
    }
    fn height(&self, x: i32, z: i32) -> i32 {
        self.carries(x, z).unwrap_or_else(|| self.0.height(x, z))
    }
    fn floor(&self, at: Pos) -> i32 {
        match self.0.storey(at) {
            0 => self.height(at.x, at.z),
            _ => self.0.floor(at),
        }
    }
    fn storey(&self, at: Pos) -> u8 {
        self.0.storey(at)
    }
    fn inside(&self, x: i32, z: i32) -> bool {
        self.0.inside(x, z)
    }
    fn water(&self, x: i32, z: i32) -> Option<i32> {
        self.0.water(x, z)
    }
}

/// Does the water carry a body here? Then its hands are busy.
pub fn swims(pos: Pos, factor: i32, ground: &dyn Ground) -> bool {
    Afloat(ground, factor).carries(pos.x, pos.z).is_some_and(|high| pos.y <= high)
}

/// How far around somebody water is within reach of their hands, and how far below or above their feet.
const DIP_MM: i32 = 1200;
const DIP_BELOW_MM: i32 = 1500;

/// Is there open water or a spring here to drink from: at the feet, or a step away?
pub fn at_water(pos: Pos, factor: i32, ground: &dyn Ground) -> bool {
    let (around, below) = ([-DIP_MM, 0, DIP_MM].map(|mm| mm * factor), DIP_BELOW_MM * factor);
    ground.spring(pos, [around[2], below])
        || around.iter().any(|dx| {
            around.iter().any(|dz| {
                let level = ground.water(pos.x.saturating_add(*dx), pos.z.saturating_add(*dz));
                level.is_some_and(|w| (-below..=below).contains(&w.saturating_sub(pos.y)))
            })
        })
}

/// The ladder that a body holds on to which neither jumps nor falls: the one within its grip, once its feet have left
/// whatever is under them.
pub fn on_ladder(pos: Pos, factor: i32, ground: &dyn Ground, solids: &dyn Solids) -> Option<Box3> {
    let frame = PERSON.sized(factor);
    let (body, grip) = (frame.at(pos), frame.of(GRIP_MM));
    let (mut low, mut high) = (body.low, body.high);
    (low.x, low.z) = (low.x.saturating_sub(grip), low.z.saturating_sub(grip));
    (high.x, high.z) = (high.x.saturating_add(grip), high.z.saturating_add(grip));
    let mut found = None;
    solids.ladders(&Box3 { low, high }, &mut |b| {
        let along_x = b.high.x - b.low.x >= b.high.z - b.low.z;
        let (at, from, to) = if along_x { (pos.x, b.low.x, b.high.x) } else { (pos.z, b.low.z, b.high.z) };
        if at >= from && at <= to && pos.y < b.high.y && pos.y >= b.low.y {
            found.get_or_insert(*b);
        }
    });
    found.filter(|_| {
        // Water carries, too.
        let ground: &dyn Ground = &Afloat(ground, factor);
        let mut near = Near { frame, ground, solids: Vec::new(), belts: Vec::new() };
        near.gather(solids, pos, 0);
        pos.y.saturating_sub(near.floor(pos)) > frame.of(FOOT_MM)
    })
}

/// How much of the usual speed is left in water, in percent.
fn wades(pos: Pos, factor: i32, ground: &dyn Ground) -> i64 {
    let deep = ground.water(pos.x, pos.z).map_or(0, |w| w.saturating_sub(pos.y)) / factor;
    let deep = deep.clamp(WADES_MM, AFLOAT_MM);
    100 - (100 - SWIMS_PCT) * i64::from(deep - WADES_MM) / i64::from(AFLOAT_MM - WADES_MM)
}

/// How much of the usual speed is left on soft ground, in percent. Who runs sinks in deeper, and who
/// hops over it gets on no faster.
fn sinks(pos: Pos, motion: &Motion, input: &Input, ground: &dyn Ground) -> i64 {
    let feet = if motion.up == 0 { pos } else { Pos { y: ground.floor(pos), ..pos } };
    match (ground.soft(feet), input.sprint) {
        (false, _) => 100,
        (true, false) => 75,
        (true, true) => 65,
    }
}

/// The solids near a body.
struct Near<'a> {
    frame: Frame,
    ground: &'a dyn Ground,
    solids: Vec<Box3>,
    /// The pieces of belts, each with the way it moves.
    belts: Vec<(Box3, [i32; 2])>,
}

impl Near<'_> {
    fn gather(&mut self, solids: &dyn Solids, pos: Pos, fall: i32) {
        let (side, stair) = (self.frame.half + self.frame.of(REACH_MM), self.frame.of(STAIR_MM));
        let low = Pos::new(-side, -fall.max(stair) - 2, -side);
        // Up two stairs, one for each axis, with some land and a jump on top.
        let high = Pos::new(side, self.frame.tall + 4 * stair, side);
        self.solids.clear();
        let area = Box3 { low: pos.plus(low), high: pos.plus(high) };
        solids.walking(&area, &mut |b| self.solids.push(*b));
        self.belts.clear();
        solids.belts(&area, &mut |b, moves| self.belts.push((*b, moves)));
    }

    /// The highest belt under the middle of a body at `pos`. One as low as a stair is stepped
    /// onto, which also keeps hold of a steep one; a higher one is walked under. None lifts a
    /// body into what hangs above it.
    fn belt(&self, pos: Pos) -> Option<(i32, [i32; 2])> {
        let under = |b: &Box3| (b.low.x..b.high.x).contains(&pos.x) && (b.low.z..b.high.z).contains(&pos.z);
        let fits = |top: i32| top <= pos.y || self.blocked(Pos { y: top, ..pos }).is_none();
        let reach = pos.y.saturating_add(self.frame.of(STAIR_MM));
        let near = self.belts.iter().filter(|(b, _)| under(b) && b.high.y <= reach && fits(b.high.y));
        near.map(|(b, moves)| (b.high.y, *moves)).max_by_key(|b| b.0)
    }

    /// The highest top of all solids in the way of a body at `pos`.
    fn blocked(&self, pos: Pos) -> Option<i32> {
        let body = self.frame.at(pos);
        self.solids.iter().filter(|b| b.overlaps(&body)).map(|b| b.high.y).max()
    }

    fn above_or_below(&self, pos: Pos) -> impl Iterator<Item = &Box3> {
        let mut column = self.frame.at(pos);
        (column.low.y, column.high.y) = (i32::MIN, i32::MAX);
        self.solids.iter().filter(move |b| b.overlaps(&column))
    }

    /// What carries a body at `pos`: the land or the highest top under its feet.
    fn floor(&self, pos: Pos) -> i32 {
        let tops = self.above_or_below(pos).map(|b| b.high.y).filter(|y| *y <= pos.y);
        let floor = tops.fold(self.ground.floor(pos), i32::max);
        self.belt(pos).map_or(floor, |b| floor.max(b.0))
    }

    /// Steeper than 45 degrees, with a little room for rounded heights.
    fn steep(&self, pos: Pos) -> bool {
        let [x, z] = self.rises(pos);
        too_much(x[0] + x[1], z[0] + z[1], self.frame.of(2 * SLOPE_MM))
    }

    /// As `steep`, but by the gentler side each way. The two differ only where the land
    /// bends sharply, as at the bottom of a gully.
    fn steep_both_sides(&self, pos: Pos) -> bool {
        let [x, z] = self.rises(pos).map(|[back, on]| back.abs().min(on.abs()));
        too_much(2 * x, 2 * z, self.frame.of(2 * SLOPE_MM))
    }

    /// Whether something solid keeps a body from going down: a tree at the foot of a steep fold, say. The land lets
    /// nobody out upwards there, so a jump has to.
    fn wedged(&self, pos: Pos) -> bool {
        let here = self.ground.floor(pos);
        let side = self.frame.of(SLOPE_MM);
        let around = [(side, 0), (-side, 0), (0, side), (0, -side)];
        let mut lower =
            around.iter().map(|(x, z)| pos.plus(Pos::new(*x, 0, *z))).filter(|p| self.ground.floor(*p) < here);
        lower.any(|p| self.blocked(p).is_some())
    }

    /// How much the land rises up to `pos` and on from it, along x and along z.
    fn rises(&self, pos: Pos) -> [[i64; 2]; 2] {
        let h = |x, z| i64::from(self.ground.floor(pos.plus(Pos::new(x, 0, z))));
        let (s, here) = (self.frame.of(SLOPE_MM), h(0, 0));
        [[here - h(-s, 0), h(s, 0) - here], [here - h(0, -s), h(0, s) - here]]
    }

    /// Where a body ends up that wants to go from `from` to `to` at the same height:
    /// there, or higher on the land or on a stair. `None` when it can't go there.
    fn settle(&self, from: Pos, to: Pos, standing: bool) -> Option<Pos> {
        if !self.ground.inside(to.x, to.z) {
            return None;
        }
        let land = self.ground.floor(to);
        if land > to.y {
            // In the fold of a gully every way out rises a little at the foot of something
            // steep. Who is caught there may leave by ground that is gentle on one side.
            let climbs = self.steep(to) && (!self.steep(from) || self.steep_both_sides(to));
            if land.saturating_sub(to.y) > self.frame.of(STAIR_MM) || climbs {
                return None;
            }
        }
        let there = Pos { y: to.y.max(land), ..to };
        let Some(top) = self.blocked(there) else { return Some(there) };
        let stair = Pos { y: top, ..to };
        let good = top.saturating_sub(from.y) <= self.frame.of(climbs(standing))
            && self.blocked(stair).is_none()
            && self.blocked(Pos { y: top, ..from }).is_none();
        good.then_some(stair)
    }

    /// Whether somebody in the water who wants to go `wish` pulls themselves up a dock or a steep bank there.
    fn hauls(&self, p: Pos, wish: (i64, i64), standing: bool) -> bool {
        let (x, z) = (wish.0.signum() as i32, wish.1.signum() as i32);
        let along = |n: i32| if wish.0.abs() > wish.1.abs() { Pos::new(x * n, 0, 0) } else { Pos::new(0, 0, z * n) };
        let behind = p.plus(along(-self.frame.of(BEHIND_MM)));
        let water = self.ground.water(p.x, p.z).max(self.ground.water(behind.x, behind.z));
        let Some(highest) = water.map(|w| w.saturating_add(self.frame.of(OUT_MM))) else { return false };
        // no nearer than the next step goes, or it would stop below what that step can't pass
        let step = (wish.0.abs().max(wish.1.abs()) / PARTS) as i32 + 1;
        let to = p.plus(along(self.frame.of(AHEAD_MM).max(step)));
        if wish == (0, 0) || !self.ground.inside(to.x, to.z) || self.settle(p, to, standing).is_some() {
            return false;
        }
        let mut top = Pos { y: p.y.max(self.ground.floor(Pos { y: p.y, ..to })), ..to };
        while let Some(y) = self.blocked(top).filter(|_| top.y <= highest) {
            top.y = y;
        }
        p.y < top.y && top.y <= highest && self.blocked(Pos { y: top.y, ..p }).is_none()
    }

    /// What clings goes up whatever stops it, and hangs there while it wants nothing. Under something that juts out it
    /// gets no higher.
    fn clings(&self, p: Pos, wish: (i64, i64), standing: bool, held: bool) -> Option<Climb> {
        let stops = |x: i32, z: i32| {
            let to = p.plus(Pos::new(x * self.frame.of(GRIP_MM), 0, z * self.frame.of(GRIP_MM)));
            self.ground.inside(to.x, to.z) && self.settle(p, to, standing).is_none()
        };
        if wish == (0, 0) {
            return (held && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(x, z)| stops(*x, *z)))
                .then_some(Climb::Hang);
        }
        let (x, z) = (wish.0.signum() as i32, wish.1.signum() as i32);
        let up = (wish.0.abs() * 2 >= wish.1.abs() && x != 0 && stops(x, 0))
            || (wish.1.abs() * 2 >= wish.0.abs() && z != 0 && stops(0, z));
        up.then_some(Climb::Up)
    }

    /// Moves along one axis, up to what is in the way. Says whether it got all the way.
    fn go(&self, from: Pos, way: Pos, standing: bool) -> (Pos, bool) {
        if way == Pos::default() {
            return (from, true);
        }
        let to = from.plus(way);
        if let Some(there) = self.settle(from, to, standing) {
            return (there, true);
        }
        let (now, then) = (self.frame.at(from), self.frame.at(to));
        let mut room = way.x.abs() + way.z.abs();
        for b in self.solids.iter().filter(|b| b.overlaps(&then)) {
            let gap = match (way.x.signum(), way.z.signum()) {
                (1, _) => b.low.x.saturating_sub(now.high.x),
                (-1, _) => now.low.x.saturating_sub(b.high.x),
                (_, 1) => b.low.z.saturating_sub(now.high.z),
                _ => now.low.z.saturating_sub(b.high.z),
            };
            room = room.min(gap.max(0));
        }
        let to = from.plus(Pos::new(way.x.signum() * room, 0, way.z.signum() * room));
        (self.settle(from, to, standing).unwrap_or(from), false)
    }

    /// The way sideways past the end of what stops a body that wants to go `way`, if it is
    /// short, free, and leads on. Half as fast as the walk that was stopped, and at most
    /// `most`.
    fn past_corner(&self, from: Pos, way: Pos, most: i32, standing: bool) -> Option<Pos> {
        let (now, then) = (self.frame.at(from), self.frame.at(from.plus(way)));
        let (mut less, mut more) = (0, 0);
        // What the body steps onto is no corner.
        let high = |b: &&Box3| b.overlaps(&then) && b.high.y.saturating_sub(from.y) > self.frame.of(climbs(standing));
        for b in self.solids.iter().filter(high) {
            let (l, m) = if way.x == 0 {
                (now.high.x.saturating_sub(b.low.x), b.high.x.saturating_sub(now.low.x))
            } else {
                (now.high.z.saturating_sub(b.low.z), b.high.z.saturating_sub(now.low.z))
            };
            (less, more) = (less.max(l), more.max(m));
        }
        let (deep, sign) = if less < more { (less, -1) } else { (more, 1) };
        if deep == 0 || deep > self.frame.of(CORNER_MM) || most <= 0 {
            return None;
        }
        let side = |mm: i32| if way.x == 0 { Pos::new(sign * mm, 0, 0) } else { Pos::new(0, 0, sign * mm) };
        let beside = self.settle(from, from.plus(side(deep)), standing)?;
        self.settle(beside, beside.plus(way), standing)?;
        let step = ((way.x.abs() + way.z.abs() + 1) / 2).min(deep).min(most);
        self.settle(from, from.plus(side(step)), standing)
    }
}

/// So high a step a body takes without a jump of its own.
fn climbs(standing: bool) -> i32 {
    if standing {
        STAIR_MM
    } else {
        LEDGE_MM
    }
}

/// Splits a sum of parts into whole millimetres and the rest.
fn whole(rest: u16, parts: i64) -> (i32, u16) {
    let sum = i64::from(rest) + parts;
    (sum.div_euclid(PARTS) as i32, sum.rem_euclid(PARTS) as u16)
}

/// The way of one step to the east and to the north. All directions are equally fast,
/// and no input is faster than a full one.
fn wish(input: &Input, pace: i64, frame: &Frame) -> (i64, i64) {
    let (right, forward) = (i64::from(input.right), i64::from(input.forward));
    let (sin, cos) = (i64::from(sin(input.turn)), i64::from(cos(input.turn)));
    let (x, z) = (forward * sin + right * cos, forward * cos - right * sin);
    let long = (isqrt((x * x + z * z) as u128) as i64).max(FULL * i64::from(UNIT));
    let speed = frame.pace(match () {
        () if input.crouch => CREEP,
        () if input.sprint => SPRINT,
        () => WALK,
    }) * pace
        / 100;
    (speed * x / long, speed * z / long)
}

/// What a body at a ladder does there, or in the water at a bank.
enum Climb {
    Haul,
    Up,
    Down,
    Hang,
}

/// The ladder in front of a body at `p`, and what its input means there. `None`: it walks or
/// falls as anywhere else.
fn ladder(
    near: &Near,
    solids: &dyn Solids,
    p: Pos,
    input: &Input,
    wish: (i64, i64),
    still: Option<bool>,
) -> Option<Climb> {
    // `still`: in the air without any speed, as only somebody who holds on is.
    let held = still == Some(true);
    let (body, grip) = (near.frame.at(p), near.frame.of(GRIP_MM));
    let (mut low, mut high) = (body.low, body.high);
    (low.x, low.z) = (low.x.saturating_sub(grip), low.z.saturating_sub(grip));
    (high.x, high.z) = (high.x.saturating_add(grip), high.z.saturating_add(grip));
    let mut climb = None;
    solids.ladders(&Box3 { low, high }, &mut |b| {
        // The ladder is climbed from its broad sides: `n` points from the body to it.
        let along_x = b.high.x - b.low.x >= b.high.z - b.low.z;
        let (at, from, to) = if along_x { (p.x, b.low.x, b.high.x) } else { (p.z, b.low.z, b.high.z) };
        let (side, near_edge, far_edge) = if along_x { (p.z, b.low.z, b.high.z) } else { (p.x, b.low.x, b.high.x) };
        let n: i64 = if side < near_edge { 1 } else { -1 };
        if climb.is_some() || at < from || at > to || (side >= near_edge && side <= far_edge) || p.y >= b.high.y {
            return;
        }
        let (toward, across) = if along_x { (wish.1 * n, wish.0) } else { (wish.0 * n, wish.1) };
        let facing = i64::from(if along_x { cos(input.turn) } else { sin(input.turn) }) * n > 0;
        climb = if input.forward < 0 && facing && held {
            Some(Climb::Down)
        } else if toward > 0 && toward * 2 >= across.abs() {
            Some(Climb::Up)
        } else {
            (wish == (0, 0) && held).then_some(Climb::Hang)
        };
    });
    // Going down ends on whatever is under the feet.
    climb.filter(|c| !matches!(c, Climb::Down) || p.y > near.floor(p))
}

/// One step of one body. Clients use it, too, to show their own steps without waiting.
///
/// `factor` is how big the body is, see above. `pace` is how fast it walks, in percent of the usual. Gives how fast it
/// came down on something hard in this step, in its own millimetres a second.
pub fn step(
    factor: i32,
    pos: &mut Pos,
    motion: &mut Motion,
    input: &Input,
    pace: u32,
    ground: &dyn Ground,
    solids: &dyn Solids,
) -> u32 {
    go_on(PERSON.sized(factor), pos, motion, input, pace, ground, solids)
}

/// One step of a clockwork spider. It neither jumps nor runs, and no fall harms it.
pub fn crawl(pos: &mut Pos, motion: &mut Motion, input: &Input, pace: u32, ground: &dyn Ground, solids: &dyn Solids) {
    let input = Input { jump: false, sprint: false, ..*input };
    go_on(SPIDER, pos, motion, &input, pace, ground, solids);
}

fn go_on(
    frame: Frame,
    pos: &mut Pos,
    motion: &mut Motion,
    input: &Input,
    pace: u32,
    ground: &dyn Ground,
    solids: &dyn Solids,
) -> u32 {
    let mut landed = 0;
    let pace = i64::from(pace) * wades(*pos, frame.factor, ground).min(sinks(*pos, motion, input, ground)) / 100;
    let water = Afloat(ground, frame.factor);
    let gravity = frame.pace(GRAVITY);
    let ground: &dyn Ground = &water;
    let mut near = Near { frame, ground, solids: Vec::new(), belts: Vec::new() };
    let mut p = *pos;
    // The land or a solid may have come to where the body is: up it goes.
    p.y = p.y.max(ground.floor(p));
    let fall = whole(0, i64::from(-motion.up.min(0)) + gravity).0 + 1;
    near.gather(solids, p, fall);
    while let Some(top) = near.blocked(p) {
        p.y = top;
        near.gather(solids, p, fall);
    }
    if p.y != pos.y {
        (motion.y, motion.up) = (0, 0);
    }

    let mut standing = motion.up <= 0 && motion.y == 0 && p.y == near.floor(p);
    if standing {
        motion.up = 0;
        let on_land = p.y == ground.floor(p);
        if input.jump && !(on_land && near.steep(p) && !near.wedged(p)) && !swims(p, frame.factor, water.0) {
            motion.up = frame.pace(JUMP) as i32;
            standing = false;
        }
    }

    let (mut east, mut north) = wish(input, pace, &frame);
    // Who stands on a belt moves with it, besides their own steps.
    if let Some((_, [x, z])) = near.belt(p).filter(|b| standing && b.0 == p.y) {
        (east, north) = (east + per_step(x.into()), north + per_step(z.into()));
    }
    let climb = if motion.up > 0 {
        None
    } else {
        ladder(&near, solids, p, input, (east, north), (!standing).then_some(motion.up == 0))
            .or_else(|| near.hauls(p, (east, north), standing).then_some(Climb::Haul))
            .or_else(|| near.clings(p, (east, north), standing, !standing && motion.up == 0).filter(|_| frame.clings))
    };
    // Down a ladder the back step is no step away from it.
    let (east, north) = if matches!(climb, Some(Climb::Down)) { (0, 0) } else { (east, north) };
    let ((dx, rest_x), (dz, rest_z)) = (whole(motion.x, east), whole(motion.z, north));
    let long = isqrt((i64::from(dx).pow(2) + i64::from(dz).pow(2)) as u128) as i32;
    // Past a corner, but not against the player's own clear will, and never faster than walking.
    // What is clear is measured in parts, so it stays the same from step to step.
    let (across, along) = (north.abs(), east.abs());
    let corner = |before: Pos, p: Pos, way: Pos, own: i32| {
        let gone = (p.x - before.x).abs() + (p.z - before.z).abs();
        let there = near.past_corner(p, way, long - own.abs() - gone, standing);
        let mild = if way.x == 0 { along * 4 <= across } else { across * 4 <= along };
        there.filter(|q| mild || (q.x - p.x + q.z - p.z) * own >= 0).unwrap_or(p)
    };
    for (way, own, rest, kept) in
        [(Pos::new(dx, 0, 0), dz, rest_x, &mut motion.x), (Pos::new(0, 0, dz), dx, rest_z, &mut motion.z)]
    {
        let from = p;
        let (to, free) = near.go(from, way, standing);
        p = if free { to } else { corner(from, to, way, own) };
        let aside = p.x - to.x + p.z - to.z;
        if !free && i64::from(aside) * i64::from(own) < 0 && aside.abs() <= own.abs() {
            // Walking a little aslant leads back into the corner with every step. Out of it
            // again, the body goes on at once, or it would stand there for ever.
            let left = Pos::new(way.x - (to.x - from.x), 0, way.z - (to.z - from.z));
            p = near.go(p, left, standing).0;
        }
        *kept = if free { rest } else { 0 };
    }

    let floor = near.floor(p);
    if let Some(climb) = climb {
        let (dy, rest) = whole(
            motion.y,
            match climb {
                Climb::Haul => frame.pace(HAUL),
                Climb::Up => frame.pace(CLIMB),
                Climb::Down => -frame.pace(CLIMB),
                Climb::Hang => 0,
            },
        );
        let head = p.y.saturating_add(frame.tall);
        let ceiling = near.above_or_below(p).map(|b| b.low.y).filter(|y| *y >= head).min();
        let highest = ceiling.map_or(i32::MAX, |y| y - frame.tall);
        p.y = p.y.saturating_add(dy).clamp(floor, highest.max(floor));
        // Down on the floor again nothing is left over, or nobody there could jump.
        (motion.y, motion.up) = (if p.y == floor { 0 } else { rest }, 0);
    } else if standing && p.y.saturating_sub(floor) <= frame.of(STAIR_MM) {
        p.y = floor;
    } else {
        let up = i64::from(motion.up);
        let (dy, rest) = whole(motion.y, up - gravity / 2);
        (motion.y, motion.up) = (rest, (up - gravity).max(-frame.pace(FASTEST_FALL)) as i32);
        let head = p.y.saturating_add(frame.tall);
        let ceiling = near.above_or_below(p).map(|b| b.low.y).filter(|y| *y >= head).min();
        let highest = ceiling.map_or(i32::MAX, |y| y - frame.tall);
        let to = p.y.saturating_add(dy);
        p.y = to.clamp(floor, highest.max(floor));
        if to <= floor && water.carries(p.x, p.z) != Some(floor) {
            landed = (-up).max(0) * STEPS_PER_SECOND as i64 / PARTS / i64::from(frame.factor);
        }
        if to <= floor || to > highest {
            (motion.y, motion.up) = (0, 0);
        }
    }
    *pos = p;
    landed as u32
}
