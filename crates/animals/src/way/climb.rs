//! For those who climb: a way over stairs and floors, searched square by square. A search looks only at the squares
//! near it and gives up after a while, so it costs a step of the server little however large the map is. Where the
//! ground is flat and the way long, `Ways` of the module above is cheaper.

use super::Land;
use ff_api::Box3;
use ff_base::Pos;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// The side of a square of the search, in millimetres of the land as the next ones.
const SQUARE: i32 = 500;
/// Straight and slanting, in thousandths of a square.
const STRAIGHT: u32 = 1000;
const SLANTING: u32 = 1414;
/// Two floors above each other are never in the same storey.
const STOREY: i32 = 1800;

/// A square to the east and north of the start, and the storey of its floor.
type Square = (i32, i32, i32);

/// Who walks, where, and how hard to look.
#[derive(Clone, Copy)]
pub struct Climb<'a> {
    pub land: Land<'a>,
    /// Where nobody goes, whatever stands there: deep water.
    pub closed: &'a dyn Fn(i32, i32) -> bool,
    /// Half as wide as the body, and how tall it is.
    pub half: i32,
    pub tall: i32,
    /// Up a stair, and down one.
    pub stair: i32,
    /// So many squares are looked at before a search gives up.
    pub most_squares: usize,
    /// No way has more corners than this.
    pub most_corners: usize,
}

impl Climb<'_> {
    /// The height at which a body stands at x and z that comes from beside it at height `y`, if it can.
    fn stands_at(&self, x: i32, z: i32, y: i32) -> Option<i32> {
        if !self.land.ground.inside(x, z) || (self.closed)(x, z) {
            return None;
        }
        let land = self.land.ground.height(x, z);
        let (half, tall, stair) = (self.half, self.tall, self.stair);
        let column = Box3 {
            low: Pos::new(x - half, y - 2 * stair, z - half),
            high: Pos::new(x + half, y + stair + tall, z + half),
        };
        let mut near = vec![];
        self.land.solids.solids(&column, &mut |b| near.push((b.low.y, b.high.y)));
        let floor = near.iter().map(|b| b.1).filter(|top| *top <= y + stair).fold(land, i32::max);
        let free = near.iter().all(|(low, high)| *low >= floor + tall || *high <= floor);
        (free && (floor - y).abs() <= stair).then_some(floor)
    }

    /// Does a body get so many squares away to some side, going square by square? For the small grid that `way` is too
    /// coarse for, the square is given. Nobody climbs a ladder or jumps in this.
    pub fn gets_out(&self, from: Pos, square: i32, squares: i32) -> bool {
        let storey = |y: i32| y.div_euclid(STOREY);
        let mut seen = BTreeSet::from([(0, 0, storey(from.y))]);
        let mut next = vec![(0_i32, 0_i32, from.y)];
        while let Some((c, r, y)) = next.pop() {
            if c.abs().max(r.abs()) >= squares {
                return true;
            }
            for (a, b) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let (c, r) = (c + a, r + b);
                let Some(y) = self.stands_at(from.x + c * square, from.z + r * square, y) else { continue };
                if seen.insert((c, r, storey(y))) {
                    next.push((c, r, y));
                }
            }
        }
        false
    }

    /// Can a body walk from one place to the other without turning, and not only to below or above it?
    pub fn walks_straight(&self, from: Pos, to: Pos) -> bool {
        let (dx, dz) = (i64::from(to.x) - i64::from(from.x), i64::from(to.z) - i64::from(from.z));
        let parts = (dx.abs().max(dz.abs()) / i64::from(350 * self.land.ground.scale())).max(1);
        let mut y = from.y;
        let all = (1..=parts).all(|n| {
            let at = |a: i32, d: i64| (i64::from(a) + d * n / parts) as i32;
            match self.stands_at(at(from.x, dx), at(from.z, dz), y) {
                Some(floor) => {
                    y = floor;
                    true
                }
                None => false,
            }
        });
        all && y.abs_diff(to.y) <= 2 * self.stair as u32
    }

    /// The corners of a way from one place to the other. Where none is found: of one that ends nearer to it, or nothing.
    pub fn way(&self, from: Pos, to: Pos) -> Vec<Pos> {
        let scale = self.land.ground.scale();
        let square = SQUARE * scale;
        let place = |(c, r, _): Square| (from.x + c * square, from.z + r * square);
        let storey = |y: i32| y.div_euclid(STOREY * scale);
        let apart = |a: i32, b: i32| a.abs_diff(b) / scale.unsigned_abs();
        let far = |s: Square, y: i32| {
            let (x, z) = place(s);
            // a millimetre is two thousandths of a square
            let (x, z) = (apart(x, to.x) * 2, apart(z, to.z) * 2);
            let (short, long) = (x.min(z), x.max(z));
            // nobody climbs more than they walk
            (short / 1000 * SLANTING + (long - short)).max(apart(y, to.y) * 2)
        };
        let start = (0, 0, storey(from.y));
        // the height, the cost from the start, and the square before
        let mut seen: BTreeMap<Square, (i32, u32, Square)> = BTreeMap::from([(start, (from.y, 0, start))]);
        let mut next = BinaryHeap::from([Reverse((far(start, from.y), 0, start))]);
        let mut best = (far(start, from.y), start);
        for _ in 0..self.most_squares {
            let Some(Reverse((_, cost, at))) = next.pop() else { break };
            let (y, least, _) = seen[&at];
            if cost > least {
                continue;
            }
            if far(at, y) < best.0 {
                best = (far(at, y), at);
            }
            let (x, z) = place(at);
            if x.abs_diff(to.x).max(z.abs_diff(to.z)) <= square as u32 && y.abs_diff(to.y) <= 2 * self.stair as u32 {
                best.1 = at;
                break;
            }
            let step = |(c, r): (i32, i32), y: i32| {
                let (x, z) = place((at.0 + c, at.1 + r, 0));
                self.stands_at(x, z, y)
            };
            let sides = [(1, 0), (0, 1), (-1, 0), (0, -1)].map(|way| (way, step(way, y)));
            let mut go = |(c, r): (i32, i32), y: i32, more: u32| {
                let (to, cost) = ((at.0 + c, at.1 + r, storey(y)), cost + more);
                if seen.get(&to).is_none_or(|(_, old, _)| cost < *old) {
                    seen.insert(to, (y, cost, at));
                    next.push(Reverse((cost + far(to, y), cost, to)));
                }
            };
            for (way, y) in sides {
                if let Some(y) = y {
                    go(way, y, STRAIGHT);
                }
            }
            // slanting only where both squares beside it are free, so nobody scrapes along a corner
            for n in 0..4 {
                let ((a, one), (b, other)) = (sides[n], sides[(n + 1) % 4]);
                if let (Some(y), Some(_)) = (one, other) {
                    let way = (a.0 + b.0, a.1 + b.1);
                    if let Some(y) = step(way, y) {
                        go(way, y, SLANTING);
                    }
                }
            }
        }
        let (mut corners, mut at, mut before) = (vec![], best.1, None);
        while at != start {
            let (y, _, from) = seen[&at];
            let way = (at.0 - from.0, at.1 - from.1);
            // only where the way turns
            if before != Some(way) {
                let (x, z) = place(at);
                corners.push(Pos::new(x, y, z));
            }
            (at, before) = (from, Some(way));
        }
        corners.reverse();
        corners.truncate(self.most_corners);
        corners
    }
}
