//! Steep gullies down which rocks come. Where they are follows from the shape of the land alone, so the server and
//! every player know the same ones.

use crate::Map;
use ff_base::{isqrt, Pos};

/// The land is looked at in squares of this size, and each has one chute at the most.
const SQUARE_MM: i32 = 128_000;
/// Between two looks inside a square.
const LOOK_MM: i32 = 16_000;
/// A chute begins where the land falls this much over a metre, and has to come down this far.
const STEEP: i32 = 600;
const DROP_MM: i32 = 14_000;
/// Rocks run on over flat land until, from where they came loose, they have come down only so much for every metre
/// of their way. They don't go uphill. A chute has no more points than this.
const REACH: i64 = 420;
const POINTS: usize = 48;
/// The sixteen ways down from a point, each about 4 m long.
const WAYS: [(i32, i32); 16] = {
    let (a, b, c, d) = (4000, 3696, 2828, 1531);
    [
        (0, a),
        (d, b),
        (c, c),
        (b, d),
        (a, 0),
        (b, -d),
        (c, -c),
        (d, -b),
        (0, -a),
        (-d, -b),
        (-c, -c),
        (-b, -d),
        (-a, 0),
        (-b, d),
        (-c, c),
        (-d, b),
    ]
};

/// How far it is from one point to another over the ground, seen from above.
pub fn flat_way(a: Pos, b: Pos) -> i64 {
    let (x, z) = (i64::from(a.x) - i64::from(b.x), i64::from(a.z) - i64::from(b.z));
    isqrt((x * x + z * z) as u128) as i64
}

impl Map {
    /// The way of a rock that comes loose here, point by point down to where it lies still. It never turns sharply.
    pub fn way_down(&self, x: i32, z: i32) -> Vec<Pos> {
        let (land, scale) = (self.land(), self.scale());
        let mut way = vec![land.on_ground(x, z)];
        let mut last: Option<usize> = None;
        while let Some(&at) = way.last().filter(|_| way.len() < POINTS) {
            let ahead = (0..WAYS.len()).filter(|n| last.is_none_or(|l| matches!((n + 16 - l) % 16, 0..=2 | 14..)));
            let lowest = ahead
                .map(|n| {
                    (land.on_ground(at.x.saturating_add(WAYS[n].0 * scale), at.z.saturating_add(WAYS[n].1 * scale)), n)
                })
                // straight on where it is all the same
                .min_by_key(|(p, n)| (p.y, last.map_or(0, |l| (n + 24 - l) % 16).abs_diff(8), *n));
            let Some((next, n)) = lowest else { break };
            let long = way.len() as i64 * i64::from(WAYS[0].1 * scale);
            if next.y > at.y || i64::from(way[0].y - next.y) * 1000 < REACH * long {
                break;
            }
            way.push(next);
            last = Some(n);
        }
        way
    }

    /// The chutes in one country, from south to north and west to east.
    pub fn chutes(&self, country: &str) -> Vec<Vec<Pos>> {
        let (land, scale) = (self.land(), self.scale());
        let corner = -land.edge();
        let squares = (land.side() as i32 * crate::TILE_MM) / SQUARE_MM;
        let (looks, side, look) = (SQUARE_MM / LOOK_MM, SQUARE_MM * scale, LOOK_MM * scale);
        let mut out = vec![];
        for square in 0..squares * squares {
            let (south, west) = (corner + square / squares * side, corner + square % squares * side);
            let spots = (0..looks * looks).map(|n| (west + n % looks * look, south + n / looks * look));
            let steep = spots.filter(|(x, z)| self.country(*x, *z) == Some(country) && land.slope(*x, *z) >= STEEP);
            let Some((_, x, z)) = steep.map(|(x, z)| (land.height(x, z), x, z)).max() else { continue };
            let way = self.way_down(x, z);
            if way.last().is_some_and(|end| way[0].y - end.y >= DROP_MM * scale) {
                out.push(way);
            }
        }
        out
    }
}
