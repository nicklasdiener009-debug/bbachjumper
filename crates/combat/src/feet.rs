//! What carries a body, and what it can't walk through. The same rules as walking outside of a fight (`ff-players`), so
//! that nobody gets anywhere in a fight where they couldn't have walked, and a fight can end at any place.
use crate::fighter::{Fighter, HZ};
use crate::maths::*;
use crate::numbers::Rules;
use crate::walls::Wall;

/// Height of a stair.
const STEP: i64 = 500 * MM;
/// Height of a stair that a falling body still gets onto.
const LEDGE: i64 = 250 * MM;
const TALL: i64 = 1800 * MM;
/// The slope of the land is measured this far to each side.
const SLOPE: i64 = 100 * MM;
/// A body goes up and down a stair by so much in a step, so that no blade jumps.
const SMOOTH: i64 = 60 * MM;
const GRAVITY: i64 = 15_000 * MM;
const FASTEST_FALL: i64 = 50_000 * MM;

/// How far what somebody does goes with somebody else. The same for a blade, an arrow, a spell and a grab.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reach {
    /// They are no part of it: a blade goes past them as if they were not there.
    Nothing,
    /// It pushes, staggers and breaks off what they do, and takes no life.
    Pushes,
    Wounds,
}

/// What is around a fight, in its own places.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub walls: &'a [Wall],
    /// The height of the land under a place, and whether that is on the map. The height of the place tells the floor
    /// of a mine from the land above it.
    pub land: &'a dyn Fn(V3) -> (i64, bool),
    /// What a blade of the first fighter in the list does to the second one.
    pub reach: &'a dyn Fn(usize, usize) -> Reach,
}
impl<'a> Around<'a> {
    /// Level land with these walls on it.
    pub fn level(walls: &'a [Wall]) -> Self {
        Self { walls, land: &|_| (0, true), reach: &|_, _| Reach::Wounds }
    }
}

/// The solids near one body, and the land.
struct Near<'a> {
    half: i64,
    walls: Vec<Wall>,
    land: &'a dyn Fn(V3) -> (i64, bool),
}
impl Near<'_> {
    fn over(&self, p: V3) -> impl Iterator<Item = &Wall> {
        let h = self.half;
        self.walls.iter().filter(move |w| {
            w.low.x < p.x + h && w.high.x > p.x - h && w.low.z < p.z + h && w.high.z > p.z - h && w.low.y < w.high.y
        })
    }
    fn blocks(p: V3, w: &Wall) -> bool {
        w.low.y < p.y + TALL && w.high.y > p.y
    }
    /// The highest top of all solids in the way of a body at this place.
    fn blocked(&self, p: V3) -> Option<i64> {
        self.over(p).filter(|w| Self::blocks(p, w)).map(|w| w.high.y).max()
    }
    fn floor(&self, p: V3) -> i64 {
        let land = (self.land)(p).0;
        self.over(p).map(|w| w.high.y).filter(|y| *y <= p.y).fold(land, i64::max)
    }
    fn steep(&self, p: V3) -> bool {
        let h = |x: i64, z: i64| (self.land)(p + v(x, 0, z)).0;
        let (x, z) = (h(SLOPE, 0) - h(-SLOPE, 0), h(0, SLOPE) - h(0, -SLOPE));
        i128::from(x).pow(2) + i128::from(z).pow(2) > i128::from(2 * SLOPE + 2 * SLOPE / 40).pow(2)
    }
    /// Where a body ends up that goes from `from` to `to` at the same height, or nothing if it can't.
    fn settle(&self, from: V3, to: V3, standing: bool) -> Option<V3> {
        let (land, inside) = (self.land)(to);
        if !inside || (land > to.y && (land - to.y > STEP || self.steep(to))) {
            return None;
        }
        let there = v(to.x, to.y.max(land), to.z);
        let Some(top) = self.blocked(there) else { return Some(there) };
        let stair = v(to.x, top, to.z);
        let good = top - from.y <= if standing { STEP } else { LEDGE }
            && self.blocked(stair).is_none()
            && self.blocked(v(from.x, top, from.z)).is_none();
        good.then_some(stair)
    }
    /// Goes along one axis, up to what is in the way. Says whether it got all the way.
    fn go(&self, from: V3, way: V3, standing: bool) -> (V3, bool) {
        let to = from + way;
        if (way.x, way.z) == (0, 0) {
            return (from, true);
        }
        if let Some(there) = self.settle(from, to, standing) {
            return (there, true);
        }
        let mut room = way.x.abs() + way.z.abs();
        for w in self.over(to).filter(|w| Self::blocks(to, w)) {
            let gap = match (way.x.signum(), way.z.signum()) {
                (1, _) => w.low.x - from.x,
                (-1, _) => from.x - w.high.x,
                (_, 1) => w.low.z - from.z,
                _ => from.z - w.high.z,
            };
            room = room.min((gap - self.half).max(0))
        }
        let to = from + v(way.x.signum() * room, 0, way.z.signum() * room);
        (self.settle(from, to, standing).unwrap_or(from), false)
    }
}

/// The end of a step: from where a body was, it goes where legs and pushes took it, as far as it can. What was in the
/// way takes its speed, so that pushing against a wall doesn't count as stepping back.
pub(crate) fn carry(r: &Rules, f: &mut Fighter, was: (i64, i64), around: &Around) {
    let half = r.wall.body * MM;
    let reach = half + 1000 * MM;
    let near = |p: i64, low: i64, high: i64| p > low - reach && p < high + reach;
    let walls = around.walls.iter().filter(|w| near(was.0, w.low.x, w.high.x) && near(was.1, w.low.z, w.high.z));
    let near = Near { half, walls: walls.copied().collect(), land: around.land };
    f.sunk -= f.sunk.clamp(-SMOOTH, SMOOTH);
    let start = v(was.0, f.floor, was.1);
    let mut p = start;
    // the land or something built may have come to where the body is: up it goes
    p.y = p.y.max((near.land)(p).0);
    while let Some(top) = near.blocked(p) {
        p.y = top
    }
    if p.y != start.y {
        f.fall = 0
    }
    let standing = f.fall == 0 && p.y == near.floor(p);
    let (to, free) = near.go(p, v(f.x - was.0, 0, 0), standing);
    p = to;
    if !free {
        (f.vx, f.kx) = (0, 0)
    }
    let (to, free) = near.go(p, v(0, 0, f.z - was.1), standing);
    p = to;
    if !free {
        (f.vz, f.kz) = (0, 0)
    }
    let floor = near.floor(p);
    if standing && p.y - floor <= STEP {
        p.y = floor;
    } else {
        let down = (f.fall + GRAVITY / HZ / 2) / HZ;
        f.fall = (f.fall + GRAVITY / HZ).min(FASTEST_FALL);
        p.y -= down;
        if p.y <= floor {
            p.y = floor;
            f.fall = 0
        }
    }
    if standing {
        f.sunk = (f.sunk + p.y - start.y).clamp(-STEP, STEP)
    }
    (f.x, f.floor, f.z) = (p.x, p.y, p.z);
}
