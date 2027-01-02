//! Ways around what stands: walls, buildings, trees. For everything that walks by itself.
//!
//! A way is a function of its two ends and of what stands near them, and nothing else, so it
//! is the same everywhere and nothing of it is saved. Where the straight line is free, which
//! is nearly everywhere, asking costs one look at the solids along it. Where it is not, a
//! search on a fine grid goes round, and is remembered until something there changes.

pub mod climb;

use ff_api::{Box3, Ground, Solids};
use ff_base::Pos;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};
use std::sync::Mutex;

/// Where on the map, east and north in millimetres.
pub type Spot = (i32, i32);

/// Half the width of who walks here.
pub const HALF_MM: i32 = 450;
/// Lower than this is stepped on, higher than this is walked under.
const STEP_MM: i32 = 400;
const TALL_MM: i32 = 1500;
/// Between the points of the search. Less than twice `HALF_MM`, so that no wall slips through.
const CELL_MM: i64 = 500;
/// How far to the side of the straight line a way may go.
const ASIDE_MM: i64 = 10_000;
/// The widest search, in points each way.
const MOST_CELLS: i64 = 180;
/// How many ways are remembered.
const MOST_KEPT: usize = 2048;
/// Ends farther apart than this have no way: not even the straight line is looked along.
pub const LONGEST_MM: u64 = 250_000;

/// The measures above are in millimetres of the land. What walks take account of.
#[derive(Clone, Copy)]
pub struct Land<'a> {
    pub ground: &'a dyn Ground,
    pub solids: &'a dyn Solids,
}

impl Land<'_> {
    /// A length in millimetres of the land, in steps of `Pos`.
    fn of(&self, mm: i32) -> i32 {
        mm * self.ground.scale()
    }

    fn cell(&self) -> i64 {
        CELL_MM * i64::from(self.ground.scale())
    }

    fn longest(&self) -> u64 {
        LONGEST_MM * self.ground.scale() as u64
    }
}

/// Where a body's middle may not be: inside one of these.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Rect {
    low: Spot,
    high: Spot,
}

impl Rect {
    fn holds(&self, p: Spot) -> bool {
        p.0 > self.low.0 && p.0 < self.high.0 && p.1 > self.low.1 && p.1 < self.high.1
    }

    /// Whether the line from `a` to `b` goes through the inside.
    fn crosses(&self, a: Spot, b: Spot) -> bool {
        if a.0.max(b.0) <= self.low.0
            || a.0.min(b.0) >= self.high.0
            || a.1.max(b.1) <= self.low.1
            || a.1.min(b.1) >= self.high.1
        {
            return false;
        }
        let side = |x: i32, z: i32| {
            let (dx, dz) = (i64::from(b.0) - i64::from(a.0), i64::from(b.1) - i64::from(a.1));
            (i128::from(dx) * i128::from(i64::from(z) - i64::from(a.1))
                - i128::from(dz) * i128::from(i64::from(x) - i64::from(a.0)))
            .signum()
        };
        let corners = [
            side(self.low.0, self.low.1),
            side(self.high.0, self.low.1),
            side(self.low.0, self.high.1),
            side(self.high.0, self.high.1),
        ];
        !(corners.iter().all(|s| *s >= 0) || corners.iter().all(|s| *s <= 0))
    }
}

/// What is in the way inside the area from `low` to `high`, grown by half a body.
fn obstacles(land: Land, low: (i64, i64), high: (i64, i64)) -> Vec<Rect> {
    let clamp = |v: i64| v.clamp(i32::MIN.into(), i32::MAX.into()) as i32;
    let wide = land.of(HALF_MM);
    let half = i64::from(wide);
    let area = Box3 {
        low: Pos::new(clamp(low.0 - half), i32::MIN, clamp(low.1 - half)),
        high: Pos::new(clamp(high.0 + half + 1), i32::MAX, clamp(high.1 + half + 1)),
    };
    let mut found = Vec::new();
    land.solids.solids(&area, &mut |b| {
        let middle = |a: i32, b: i32, low: i32, high: i32| (a.max(low) / 2) + (b.min(high) / 2);
        let x = middle(b.low.x, b.high.x, area.low.x, area.high.x);
        let z = middle(b.low.z, b.high.z, area.low.z, area.high.z);
        let ground = land.ground.height(x, z);
        if b.high.y > ground.saturating_add(land.of(STEP_MM)) && b.low.y < ground.saturating_add(land.of(TALL_MM)) {
            found.push(Rect {
                low: (b.low.x.saturating_sub(wide), b.low.z.saturating_sub(wide)),
                high: (b.high.x.saturating_add(wide), b.high.z.saturating_add(wide)),
            });
        }
    });
    found
}

/// The place itself if a body may stand there, else the nearest such within `reach`.
pub fn free_near(land: Land, spot: Spot, reach: i32) -> Option<Spot> {
    free_near_where(land, spot, reach, &|_| true)
}

/// The same, only where `good` says so.
pub fn free_near_where(land: Land, spot: Spot, reach: i32, good: &dyn Fn(Spot) -> bool) -> Option<Spot> {
    let (x, z, r) = (i64::from(spot.0), i64::from(spot.1), i64::from(reach));
    // Nearly always nothing is there, and then nothing more is looked at.
    if !obstacles(land, (x, z), (x, z)).iter().any(|o| o.holds(spot)) && good(spot) {
        return Some(spot);
    }
    let rects = obstacles(land, (x - r, z - r), (x + r, z + r));
    let free = |p: Spot| !rects.iter().any(|o| o.holds(p));
    let cell = land.cell();
    for ring in 1..=r / cell {
        let at = |dx: i64, dz: i64| ((x + dx * cell) as i32, (z + dz * cell) as i32);
        let found = (-ring..=ring)
            .flat_map(|i| [(i, -ring), (i, ring), (-ring, i), (ring, i)])
            .filter(|(dx, dz)| free(at(*dx, *dz)) && good(at(*dx, *dz)))
            .min_by_key(|(dx, dz)| (dx * dx + dz * dz, *dx, *dz));
        if let Some((dx, dz)) = found {
            return Some(at(dx, dz));
        }
    }
    None
}

/// Whether something of `land` stands where the body would be at `spot`.
pub fn blocked(land: Land, spot: Spot) -> bool {
    let at = (i64::from(spot.0), i64::from(spot.1));
    obstacles(land, at, at).iter().any(|o| o.holds(spot))
}

/// Whether nothing of `land` is on the straight line from `from` to `to`.
pub fn clear(land: Land, from: Spot, to: Spot) -> bool {
    let ends = |f: fn(i32, i32) -> i32| (i64::from(f(from.0, to.0)), i64::from(f(from.1, to.1)));
    flat(from, to) <= land.longest()
        && !obstacles(land, ends(i32::min), ends(i32::max)).iter().any(|o| o.crosses(from, to))
}

/// How long a way is.
pub fn length(way: &[Spot]) -> u64 {
    way.windows(2).map(|p| flat(p[0], p[1])).sum()
}

fn flat(a: Spot, b: Spot) -> u64 {
    Pos::new(a.0, 0, a.1).distance(Pos::new(b.0, 0, b.1))
}

/// Where one is who has gone `part` of `whole` along the way, at an even pace.
pub fn along(way: &[Spot], part: u64, whole: u64) -> Spot {
    let Some(&last) = way.last() else { return (0, 0) };
    if part >= whole {
        return last;
    }
    let mut left = u128::from(length(way)) * u128::from(part) / u128::from(whole.max(1));
    for piece in way.windows(2) {
        let long = u128::from(flat(piece[0], piece[1]));
        if left < long {
            let step =
                |a: i32, b: i32| (i128::from(a) + (i128::from(b) - i128::from(a)) * left as i128 / long as i128) as i32;
            return (step(piece[0].0, piece[1].0), step(piece[0].1, piece[1].1));
        }
        left -= long;
    }
    last
}

/// What was found for two ends, and what stood there then.
type Kept = BTreeMap<(Spot, Spot), (Vec<Rect>, Option<Vec<Spot>>)>;

/// Finds ways and remembers those that had to go round. What it remembers never changes an
/// answer, so it is no part of the state: two are always equal, and a copy starts empty.
#[derive(Default)]
pub struct Ways(Mutex<Kept>);

impl Clone for Ways {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl PartialEq for Ways {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Ways {}

impl std::fmt::Debug for Ways {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Ways")
    }
}

impl Ways {
    /// The corners of a way from `from` to `to`, both included. `None` if there is none
    /// near. Who starts inside something, because it was just built there, walks out of it.
    pub fn find(&self, land: Land, from: Spot, to: Spot) -> Option<Vec<Spot>> {
        if flat(from, to) > land.longest() {
            return None;
        }
        let ends = |f: fn(i32, i32) -> i32| (i64::from(f(from.0, to.0)), i64::from(f(from.1, to.1)));
        let (low, high) = (ends(i32::min), ends(i32::max));
        let straight = obstacles(land, low, high);
        if !straight.iter().any(|o| !o.holds(from) && o.crosses(from, to)) {
            return Some(vec![from, to]);
        }
        let (aside, most) = (ASIDE_MM * i64::from(land.ground.scale()), MOST_CELLS * land.cell());
        let low = (low.0 - aside, low.1 - aside);
        let high = (high.0 + aside, high.1 + aside);
        if high.0 - low.0 >= most || high.1 - low.1 >= most {
            return None;
        }
        let rects = obstacles(land, low, high);
        let mut kept = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, way)) = kept.get(&(from, to)).filter(|(then, _)| *then == rects) {
            return way.clone();
        }
        let way = search(&rects, land.ground, low, high, from, to);
        if kept.len() >= MOST_KEPT {
            kept.clear();
        }
        kept.insert((from, to), (rects, way.clone()));
        way
    }
}

/// A* over the points of a grid that lies the same for everybody.
fn search(
    rects: &[Rect],
    ground: &dyn Ground,
    low: (i64, i64),
    high: (i64, i64),
    from: Spot,
    to: Spot,
) -> Option<Vec<Spot>> {
    let cell = CELL_MM * i64::from(ground.scale());
    let first = (low.0.div_euclid(cell), low.1.div_euclid(cell));
    let wide = high.0.div_euclid(cell) - first.0 + 2;
    let deep = high.1.div_euclid(cell) - first.1 + 2;
    let spot = |i: i64| (((first.0 + i % wide) * cell) as i32, ((first.1 + i / wide) * cell) as i32);
    let mut shut = vec![false; (wide * deep) as usize];
    for r in rects {
        // The points strictly inside.
        let span = |low: i32, high: i32, first: i64, many: i64| {
            let a = (i64::from(low).div_euclid(cell) + 1 - first).max(0);
            let b = ((i64::from(high) - 1).div_euclid(cell) - first).min(many - 1);
            a..=b
        };
        for z in span(r.low.1, r.high.1, first.1, deep) {
            for x in span(r.low.0, r.high.0, first.0, wide) {
                shut[(z * wide + x) as usize] = true;
            }
        }
    }
    for (i, shut) in shut.iter_mut().enumerate() {
        let p = spot(i as i64);
        *shut |= !ground.inside(p.0, p.1);
    }
    let open = |x: i64, z: i64| x >= 0 && z >= 0 && x < wide && z < deep && !shut[(z * wide + x) as usize];
    // The open point nearest an end that can be reached from it in a straight line.
    let beside = |end: Spot| {
        let at = (i64::from(end.0).div_euclid(cell) - first.0, i64::from(end.1).div_euclid(cell) - first.1);
        (-3..=4)
            .flat_map(|dx| (-3..=4).map(move |dz| (at.0 + dx, at.1 + dz)))
            .filter(|(x, z)| open(*x, *z))
            .map(|(x, z)| z * wide + x)
            .filter(|i| !rects.iter().any(|o| !o.holds(end) && o.crosses(end, spot(*i))))
            .min_by_key(|i| (flat(end, spot(*i)), *i))
    };
    let (start, goal) = (beside(from)?, beside(to)?);
    let guess = |i: i64| {
        let (dx, dz) = ((i % wide - goal % wide).abs(), (i / wide - goal / wide).abs());
        10 * dx.max(dz) + 4 * dx.min(dz)
    };
    // For each point: how far from the start, and from where.
    let mut known = vec![(i64::MAX, start); shut.len()];
    known[start as usize].0 = 0;
    let mut todo = BinaryHeap::from([Reverse((guess(start), 0, start))]);
    loop {
        let Reverse((_, gone, here)) = todo.pop()?;
        if here == goal {
            break;
        }
        if gone > known[here as usize].0 {
            continue;
        }
        let (x, z) = (here % wide, here / wide);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            // Across a corner only where both sides are open, too.
            if !open(x + dx, z + dz) || !open(x + dx, z) || !open(x, z + dz) {
                continue;
            }
            let next = here + dz * wide + dx;
            let far = gone + if dx != 0 && dz != 0 { 14 } else { 10 };
            if far < known[next as usize].0 {
                known[next as usize] = (far, here);
                todo.push(Reverse((far + guess(next), far, next)));
            }
        }
    }
    let mut points = vec![to];
    let mut here = goal;
    while here != start {
        points.push(spot(here));
        here = known[here as usize].1;
    }
    points.push(spot(start));
    points.push(from);
    points.reverse();
    // Only the corners stay.
    let free = |a: Spot, b: Spot| !rects.iter().any(|o| !o.holds(from) && o.crosses(a, b));
    let mut way = vec![from];
    let mut at = 0;
    while at + 1 < points.len() {
        let mut next = at + 1;
        while next + 1 < points.len() && free(points[at], points[next + 1]) {
            next += 1;
        }
        way.push(points[next]);
        at = next;
    }
    Some(way)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat;

    impl Ground for Flat {
        fn height(&self, _: i32, _: i32) -> i32 {
            0
        }
        fn inside(&self, _: i32, _: i32) -> bool {
            true
        }
    }

    struct Walls(Vec<Box3>);

    impl Solids for Walls {
        fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
            self.0.iter().filter(|b| b.overlaps(area)).for_each(each);
        }
    }

    fn wall(x0: i32, z0: i32, x1: i32, z1: i32) -> Box3 {
        Box3 { low: Pos::new(x0, 0, z0), high: Pos::new(x1, 3000, z1) }
    }

    /// Every part of the way, looked at closely, stays out of every wall.
    fn clear(way: &[Spot], walls: &Walls) {
        for k in 0..=2000 {
            let p = along(way, k, 2000);
            let inside = |b: &Box3| p.0 > b.low.x && p.0 < b.high.x && p.1 > b.low.z && p.1 < b.high.z;
            assert!(!walls.0.iter().any(inside), "{p:?} of {way:?}");
        }
    }

    #[test]
    fn straight_where_nothing_stands() {
        let walls = Walls(vec![wall(0, 5000, 1000, 6000)]);
        let land = Land { ground: &Flat, solids: &walls };
        assert_eq!(Ways::default().find(land, (-4000, 0), (4000, 0)), Some(vec![(-4000, 0), (4000, 0)]));
    }

    #[test]
    fn round_a_thin_wall_and_through_a_door() {
        // A long wall of thin pieces with a gap of 2 m at the far end.
        let walls = Walls(vec![wall(-100, -6000, 100, 3000), wall(-100, 5000, 100, 9000)]);
        let land = Land { ground: &Flat, solids: &walls };
        let ways = Ways::default();
        let way = ways.find(land, (-4000, 0), (4000, 0)).expect("a way");
        clear(&way, &walls);
        assert!(way.len() > 2 && length(&way) < 14_000, "through the gap: {way:?}");
        assert_eq!(ways.find(land, (-4000, 0), (4000, 0)), Some(way), "remembered");
    }

    #[test]
    fn a_new_wall_changes_the_way_and_a_closed_room_has_none() {
        let ways = Ways::default();
        let mut walls = Walls(vec![wall(-100, -2000, 100, 2000)]);
        let first = ways.find(Land { ground: &Flat, solids: &walls }, (-3000, 0), (3000, 0)).unwrap();
        walls.0.extend([wall(1900, -1500, 2100, 1500), wall(2000, 1300, 4500, 1500)]);
        let land = Land { ground: &Flat, solids: &walls };
        let second = ways.find(land, (-3000, 0), (3000, 0)).unwrap();
        assert_ne!(first, second);
        clear(&second, &walls);
        walls.0.extend([wall(2000, -1500, 4500, -1300), wall(4300, -1500, 4500, 1500)]);
        let land = Land { ground: &Flat, solids: &walls };
        assert_eq!(ways.find(land, (-3000, 0), (3000, 0)), None);
    }

    #[test]
    fn what_is_built_over_is_left() {
        let walls = Walls(vec![wall(-1000, -1000, 1000, 1000)]);
        let land = Land { ground: &Flat, solids: &walls };
        let spot = free_near(land, (0, 0), 3000).unwrap();
        assert!(spot.0.abs().max(spot.1.abs()) >= 1450, "{spot:?}");
        assert_eq!(free_near(land, (0, 0), 1000), None);
        assert!(blocked(land, (0, 0)) && !blocked(land, spot));
        let way = Ways::default().find(land, (0, 0), (5000, 0)).unwrap();
        assert_eq!(way.last(), Some(&(5000, 0)));
    }
}
