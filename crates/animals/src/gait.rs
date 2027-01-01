//! How a horse and a hand cart move, in whole numbers.
//!
//! Every measure here is in millimetres of the land. `Limits::scale` says how many steps of `Pos` one of them is, and
//! the speeds in `Limits` are in those already.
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
    /// Up (1) or down (-1), for what flies: jump and crouch.
    pub climb: i8,
    /// Speed that this rider gets out of the horse, in percent. 0 as 100.
    pub pct: u32,
}

/// Speeds in parts of a step of `Pos` in one step of time, turns in parts of a full turn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Limits {
    /// Steps of `Pos` in one millimetre of the land.
    pub scale: i32,
    /// A rider can get more speed out of it: a horse, not a hand cart.
    pub spurred: bool,
    pub fastest: i32,
    /// The same while water carries it.
    pub afloat: i32,
    /// How deep it lies in the water, in steps of `Pos`. `i32::MAX` for what doesn't float.
    pub draught: i32,
    /// How much of the fastest it does without sprinting.
    pub easy_pct: u32,
    pub back: i32,
    pub gain: i32,
    pub brake: i32,
    pub turn_slow: i32,
    /// At its fastest.
    pub turn_fast: i32,
    /// The rest only for what flies, in parts of a millimetre in one step.
    pub climb: i32,
    /// 0 for all that stays on the ground. What flies comes down this fast when left alone.
    pub sink: i32,
    /// No higher than this above what is under it, in steps of `Pos`.
    pub ceiling: i32,
}

impl Limits {
    /// The same on land of this scale.
    pub(crate) fn at_scale(self, scale: i32) -> Self {
        let of = |v: i32| v.saturating_mul(scale);
        Self {
            scale,
            fastest: of(self.fastest),
            afloat: of(self.afloat),
            draught: of(self.draught),
            back: of(self.back),
            gain: of(self.gain),
            brake: of(self.brake),
            climb: of(self.climb),
            sink: of(self.sink),
            ceiling: of(self.ceiling),
            ..self
        }
    }

    /// A length in millimetres of the land, in steps.
    fn of(&self, mm: i32) -> i32 {
        mm * self.scale
    }

    /// A wagon without fire goes nowhere, and its front wheels stay as they are. An airship
    /// without fire only comes down.
    pub fn cold(self) -> Self {
        Self { fastest: 0, afloat: 0, back: 0, turn_slow: 0, turn_fast: 0, climb: 0, ..self }
    }

    pub fn flies(&self) -> bool {
        self.sink > 0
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
        /// Speed upwards. Above 0 only for what flies.
        pub up: i32,
    }
}

impl Gait {
    /// In millimetres of a land of this scale.
    pub fn mm_per_s(&self, scale: i32) -> i32 {
        (i64::from(self.speed) * STEPS_PER_SECOND as i64 / i64::from(PARTS) / i64::from(scale)) as i32
    }
    /// On land of this scale.
    pub fn possible(&self, scale: i32) -> bool {
        let (fast, fall) = (FASTEST * scale, FASTEST_FALL * scale);
        (-fast..=fast).contains(&self.speed) && (-fall..=fast).contains(&self.up)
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
    fn scale(&self) -> i32 {
        self.ground.scale()
    }
    fn height(&self, x: i32, z: i32) -> i32 {
        self.carries(x, z).unwrap_or_else(|| self.ground.height(x, z))
    }
    fn inside(&self, x: i32, z: i32) -> bool {
        self.ground.inside(x, z)
    }
}

/// The space of a horse or a hand cart on land of this scale.
pub fn body(pos: Pos, scale: i32) -> Box3 {
    let wide = 2 * HALF_MM * scale;
    Box3::standing(pos, Pos::new(wide, TALL_MM * scale, wide), 0)
}

fn person(pos: Pos, factor: i32) -> Box3 {
    Box3::standing(pos, Pos::new(600 * factor, 1800 * factor, 600 * factor), 0)
}

fn free(space: &Box3, solids: &dyn Solids) -> bool {
    let mut free = true;
    solids.solids(space, &mut |b| free &= !b.overlaps(space));
    free
}

/// Whether a cart on a route has room here: it is as small as what is built.
pub(crate) fn room(pos: Pos, solids: &dyn Solids) -> bool {
    free(&body(pos, 1), solids)
}

pub(crate) fn person_fits(pos: Pos, factor: i32, solids: &dyn Solids) -> bool {
    free(&person(pos, factor), solids)
}

pub(crate) fn fits(pos: Pos, ground: &dyn Ground, solids: &dyn Solids) -> bool {
    ground.inside(pos.x, pos.z) && pos.y >= ground.height(pos.x, pos.z) && free(&body(pos, ground.scale()), solids)
}

/// Whether something carries it here: a new one is never put into the air.
pub(crate) fn carried(pos: Pos, ground: &dyn Ground, solids: &dyn Solids) -> bool {
    let scale = ground.scale();
    let near = pos.y.saturating_sub(STAIR_MM * scale);
    let sides = [-HALF_MM * scale, 0, HALF_MM * scale];
    let mut under = body(pos, scale);
    (under.low.y, under.high.y) = (near.saturating_sub(1), pos.y);
    let land = |x: i32, z: i32| {
        let p = pos.plus(Pos::new(x, 0, z));
        ground.height(p.x, p.z) >= near
    };
    sides.iter().any(|x| sides.iter().any(|z| land(*x, *z))) || !free(&under, solids)
}

/// So far above its ceiling it may stay before it is brought down.
const CEILING_PLAY_MM: i32 = 3000;
/// The room that an airship takes, envelope and all, when it moves.
const AIR_WIDE_MM: i32 = 3200;
const AIR_TALL_MM: i32 = 6600;

/// The room that one of these needs.
pub(crate) fn space(pos: Pos, limits: &Limits) -> Box3 {
    match limits.flies() {
        true => {
            let wide = limits.of(AIR_WIDE_MM);
            Box3::standing(pos, Pos::new(wide, limits.of(AIR_TALL_MM), wide), 0)
        }
        false => body(pos, limits.scale),
    }
}

/// Whether what flies has room here.
pub(crate) fn clear(pos: Pos, limits: &Limits, solids: &dyn Solids) -> bool {
    free(&space(pos, limits), solids)
}

/// Whether what flies has come to rest: on the land, the water or something that any part of
/// it can stand on, as it does when it sinks.
pub(crate) fn landed(pos: Pos, limits: &Limits, ground: &dyn Ground, solids: &dyn Solids) -> bool {
    let room = space(pos, limits);
    let (half, tall) = ((room.high.x - room.low.x) / 2, room.high.y - room.low.y);
    let mut near = Near { ground, solids: Vec::new(), half, tall, scale: limits.scale };
    near.gather(solids, pos, 0, 0);
    pos.y.saturating_sub(near.floor(pos)) <= limits.of(STAIR_MM)
}

/// The nearest place above, or this one, where no solid is in the way.
pub(crate) fn raised(mut pos: Pos, scale: i32, solids: &dyn Solids) -> Pos {
    loop {
        let (space, mut top) = (body(pos, scale), None);
        solids.solids(&space, &mut |b| top = top.max(b.overlaps(&space).then_some(b.high.y)));
        let Some(top) = top else { return pos };
        pos.y = top;
    }
}

/// Whether a person of this factor gets from one place to the other without passing through a solid.
/// Looks above kerbs and steps. For places within reach of each other.
pub fn free_way(from: Pos, to: Pos, factor: i32, solids: &dyn Solids) -> bool {
    let far = i64::from(from.x.abs_diff(to.x).max(from.y.abs_diff(to.y)).max(from.z.abs_diff(to.z)));
    // Half the width of a person, so that one place overlaps the next.
    let half = 300 * i64::from(factor);
    let pieces = (far + half - 1) / half + i64::from(far == 0);
    let between = |a: i32, b: i32, k: i64| (i64::from(a) + (i64::from(b) - i64::from(a)) * k / pieces) as i32;
    (0..=pieces).all(|k| {
        let at = Pos::new(between(from.x, to.x, k), between(from.y, to.y, k), between(from.z, to.z, k));
        let mut space = person(at, factor);
        space.low.y = space.low.y.saturating_add(600 * factor);
        free(&space, solids)
    })
}

struct Near<'a> {
    ground: &'a dyn Ground,
    solids: Vec<Box3>,
    half: i32,
    tall: i32,
    scale: i32,
}

impl Near<'_> {
    fn stair(&self) -> i32 {
        STAIR_MM * self.scale
    }

    /// Everything that a step of `far` can reach: each piece goes down by at most a stair,
    /// and up by at most one for each of its two directions.
    fn gather(&mut self, solids: &dyn Solids, pos: Pos, far: i32, fall: i32) {
        let side = self.half + far + 1;
        let stairs = (far / (PIECE_MM * self.scale) + 1) * self.stair();
        let low = Pos::new(-side, -fall - stairs - 2, -side);
        let high = Pos::new(side, self.tall + 2 * stairs, side);
        self.solids.clear();
        solids.solids(&Box3 { low: pos.plus(low), high: pos.plus(high) }, &mut |b| self.solids.push(*b));
    }

    fn body(&self, pos: Pos) -> Box3 {
        Box3::standing(pos, Pos::new(2 * self.half, self.tall, 2 * self.half), 0)
    }

    fn blocked(&self, pos: Pos) -> Option<i32> {
        self.blocked_in(&self.body(pos))
    }

    fn blocked_in(&self, body: &Box3) -> Option<i32> {
        self.solids.iter().filter(|b| b.overlaps(body)).map(|b| b.high.y).max()
    }

    /// What carries a body at `pos`: the land, or the highest top under its feet.
    fn floor(&self, pos: Pos) -> i32 {
        let mut column = self.body(pos);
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
        let side = SLOPE_MM * self.scale;
        let (x, z) = (h(side, 0) - h(-side, 0), h(0, side) - h(0, -side));
        let most = i128::from(2 * side) * 84 / 100;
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
        if land > to.y && (land.saturating_sub(to.y) > self.stair() || self.steep(to)) {
            return None;
        }
        let there = Pos { y: to.y.max(land), ..to };
        let Some(top) = self.blocked(there) else { return Some(there) };
        let kerb = Pos { y: top, ..to };
        let good = standing
            && top.saturating_sub(from.y) <= self.stair()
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
        return ((i64::from(limits.back) * i64::from(forward) / i64::from(FULL)) as i32, heading);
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

/// The rest of a step of what flies. It stops at whatever it meets, and never hits the
/// ground hard.
fn fly(near: &mut Near, p: &mut Pos, gait: &mut Gait, reins: &Reins, limits: &Limits) {
    // What already reaches into the envelope doesn't hold it: else it could never leave.
    let all = near.solids.clone();
    let there = near.body(*p);
    near.solids.retain(|b| !b.overlaps(&there));
    let near = &*near;
    let mut want = match reins.climb.signum() {
        _ if limits.climb == 0 => -limits.sink, // no fire: down
        1 => limits.climb,
        -1 => -limits.sink,
        _ => 0,
    };
    let over = p.y.saturating_sub(near.floor(*p));
    if limits.climb > 0 && over > limits.ceiling.saturating_add(limits.of(CEILING_PLAY_MM)) {
        want = -limits.sink; // the land fell away under it
    } else if want > 0 && over >= limits.ceiling {
        want = 0;
    }
    gait.up += (want - gait.up).clamp(-limits.gain, limits.gain);

    let along = |v: i32| i64::from(gait.speed) * i64::from(v) / i64::from(UNIT);
    let (dx, x) = whole(gait.x, along(sin(gait.heading)));
    let (dz, z) = whole(gait.z, along(cos(gait.heading)));
    let (dy, y) = whole(gait.y, i64::from(gait.up));
    (gait.x, gait.y, gait.z) = (x, y, z);
    let longest = dx.abs().max(dz.abs()).max(dy.abs());
    let piece = limits.of(PIECE_MM);
    let pieces = (longest + piece - 1).max(piece) / piece;
    let part = |all: i32, k: i32| all * (k + 1) / pieces - all * k / pieces;
    let gondola = |to: Pos| all.iter().all(|b| !b.overlaps(&body(to, limits.scale)));
    let room = |to: Pos| near.ground.inside(to.x, to.z) && near.blocked(to).is_none() && gondola(to);
    let mut hits = 0;
    for k in 0..pieces {
        for way in [Pos::new(part(dx, k), 0, 0), Pos::new(0, 0, part(dz, k))] {
            if way == Pos::default() {
                continue;
            }
            let mut to = p.plus(way);
            let land = near.ground.height(to.x, to.z);
            // A gentle rise lifts it, a wall or a hillside stops it.
            if land > to.y && land - to.y <= near.stair() {
                to.y = land;
            }
            if land <= to.y && room(to) {
                *p = to;
            } else {
                hits += 1;
            }
        }
        let to = Pos { y: p.y.saturating_add(part(dy, k)), ..*p };
        let floor = near.floor(*p);
        if dy < 0 && to.y <= floor {
            p.y = floor;
            (gait.y, gait.up) = (0, 0);
        } else if dy != 0 {
            if near.blocked(to).is_none() && gondola(to) {
                *p = to;
            } else {
                (gait.y, gait.up) = (0, 0);
            }
        }
    }
    if hits > 0 {
        gait.speed = if hits >= pieces { 0 } else { gait.speed - gait.speed / 8 };
    }
}

/// One step of one body. Gives the speed in millimetres of the land a second at which it has just hit the ground, 0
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
    let floats =
        |p: Pos| water.carries(p.x, p.z).is_some_and(|high| p.y.saturating_sub(high) <= STAIR_MM * limits.scale);
    if floats(*pos) {
        limits.fastest = limits.afloat;
    }
    if limits.spurred && reins.pct > 0 {
        let fast = i64::from(limits.fastest) * i64::from(reins.pct) / 100;
        limits.fastest = fast.min(i64::from(FASTEST) * i64::from(limits.scale)) as i32;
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

    let (half, tall) = if limits.flies() { (AIR_WIDE_MM / 2, AIR_TALL_MM) } else { (HALF_MM, TALL_MM) };
    let scale = limits.scale;
    let mut near = Near { ground, solids: Vec::new(), half: half * scale, tall: tall * scale, scale };
    let mut p = *pos;
    // The land or a solid may have come to where the body is: up it goes.
    p.y = p.y.max(ground.height(p.x, p.z));
    let far = gait.speed.abs() / PARTS + 2;
    let fall = gait.up.abs() / PARTS + 2;
    near.gather(solids, p, far, fall);
    // What flies is only lifted out of what its gondola is in: whatever is built into the
    // room of its envelope leaves it where it is.
    let lift = |near: &Near, p: Pos| match limits.flies() {
        true => near.blocked_in(&body(p, limits.scale)),
        false => near.blocked(p),
    };
    while let Some(top) = lift(&near, p) {
        p.y = top;
        near.gather(solids, p, far, fall);
    }
    if p.y != pos.y {
        (gait.y, gait.up) = (0, 0);
    }
    if limits.flies() {
        fly(&mut near, &mut p, gait, reins, limits);
        *pos = p;
        return 0;
    }
    let mut standing = gait.up == 0 && gait.y == 0 && p.y == near.floor(p);

    let along = |v: i32| i64::from(gait.speed) * i64::from(v) / i64::from(UNIT);
    let (dx, x) = whole(gait.x, along(sin(gait.heading)));
    let (dz, z) = whole(gait.z, along(cos(gait.heading)));
    (gait.x, gait.z) = (x, z);
    let piece = limits.of(PIECE_MM);
    let pieces = (dx.abs().max(dz.abs()) + piece - 1).max(piece) / piece;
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
        if standing && p.y.saturating_sub(floor) <= near.stair() {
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
        let (dy, rest) = whole(gait.y, i64::from(gait.up) - i64::from(GRAVITY * scale / 2));
        (gait.y, gait.up) = (rest, (gait.up - GRAVITY * scale).max(-FASTEST_FALL * scale));
        p.y = p.y.saturating_add(dy);
        if p.y <= floor {
            p.y = floor;
            landed = (i64::from(-gait.up) * STEPS_PER_SECOND as i64 / i64::from(PARTS) / i64::from(scale)) as u32;
            (gait.y, gait.up) = (0, 0);
            if floats(p) {
                landed = 0;
            }
        }
    }
    *pos = p;
    landed
}
