use crate::scene::Scene;
use ff_api::Box3;
use ff_base::Pos;

/// A line leaves a port straight for this far before it may bend.
const STRAIGHT: i32 = 1500;

/// So much at an opening never bends.
const MOUTH: i32 = 300;
/// Corners are this wide if there is room.
const ROUND: i32 = 2000;
/// A quarter circle in four pieces: along the old way and beside it, in thousandths.
const ARC: [(i64, i64); 5] = [(0, 0), (383, 76), (707, 293), (924, 617), (1000, 1000)];

/// One end of a line: a place, and the way it must leave there if it hangs on a port.
#[derive(Clone, Copy, Debug)]
pub struct End {
    pub pos: Pos,
    pub out: Option<Pos>,
}

fn times(p: Pos, by: i32) -> Pos {
    Pos::new(p.x * by, p.y * by, p.z * by)
}

/// Step in the direction from `a` to `b`, flat.
fn heading(a: Pos, b: Pos) -> (i32, i32) {
    ((b.x - a.x).signum(), (b.z - a.z).signum())
}

fn flat(a: Pos, b: Pos) -> i64 {
    i64::from((b.x - a.x).abs()) + i64::from((b.z - a.z).abs())
}

/// A route, and whether it can be built: false when it runs back over itself.
pub struct Route {
    pub points: Vec<Pos>,
    pub clean: bool,
    /// Where it first runs back over itself: the corner that cannot be built.
    pub bend: Option<Pos>,
}

/// The points of a line from `from` to `to` over the points the player clicked.
///
/// Between two of them it runs along the axes, with as few corners as it takes to avoid
/// what stands there and never turn back on itself. Height changes evenly over the
/// length; a `lift` goes up in one place instead.
pub fn route(scene: &Scene, from: End, clicked: &[Pos], to: End, lift: bool) -> Route {
    let mut stops = vec![from.pos];
    // Two ports that face each other closely need no straight pieces.
    let short = clicked.is_empty() && faces(from, to);
    if let (Some(out), false) = (from.out, short) {
        stops.push(from.pos.plus(times(out, STRAIGHT)));
    }
    stops.extend(clicked);
    if let (Some(out), false) = (to.out, short) {
        stops.push(to.pos.plus(times(out, STRAIGHT)));
    }
    stops.push(to.pos);
    stops.dedup();

    let mut points = vec![stops[0]];
    for (i, pair) in stops.windows(2).enumerate() {
        let (mut a, b) = (pair[0], pair[1]);
        let before = points.len().checked_sub(2).map(|k| heading(points[k], a)).filter(|h| *h != (0, 0));
        let after = stops.get(i + 2).map(|c| heading(b, *c)).filter(|h| (h.0 == 0) != (h.1 == 0));
        if lift && a.y != b.y {
            a.y = b.y;
            points.push(a);
        }
        // The straight piece at an opening is what it is.
        let fixed = !short && (i == 0 && from.out.is_some() || i + 2 == stops.len() && to.out.is_some());
        let corners = if fixed { vec![vec![]] } else { ways(a, b) }
            .into_iter()
            .min_by_key(|w| cost(scene, before, a, w, b, after))
            .unwrap_or_default();
        let mut leg = vec![a];
        leg.extend(corners);
        leg.push(b);
        let long: i64 = leg.windows(2).map(|w| flat(w[0], w[1])).sum();
        let mut gone = 0;
        for k in 1..leg.len() {
            gone += flat(leg[k - 1], leg[k]);
            leg[k].y = a.y + (i64::from(b.y - a.y) * gone / long.max(1)) as i32;
        }
        // Straight up or down, without any way to climb along.
        if long == 0 {
            leg = vec![a, b];
        }
        points.extend(&leg[1..]);
    }
    points.dedup();
    // A point in the middle of a straight piece says nothing.
    let mut i = 1;
    while i + 1 < points.len() {
        if straight(points[i - 1], points[i], points[i + 1]) {
            points.remove(i);
        } else {
            i += 1;
        }
    }
    let bend = folds(&points);
    if let Some(points) = aside(from, to).filter(|_| bend.is_some() && clicked.is_empty() && !lift) {
        return Route { points, clean: true, bend: None };
    }
    let level = [&stops[..], &points[..1]].concat();
    Route { points: rounded(&points, &level), clean: bend.is_none(), bend }
}

/// The same line with round corners, as wide as there is room for. It passes the `known`
/// heights where it did before and climbs evenly in between.
fn rounded(points: &[Pos], known: &[Pos]) -> Vec<Pos> {
    // Half a corner needs this much of the piece on either side of it.
    let long = |a: Pos, b: Pos| flat(a, b) as i32;
    let corner = |i: usize| {
        i > 0 && i + 1 < points.len() && {
            let (a, b) = (heading(points[i - 1], points[i]), heading(points[i], points[i + 1]));
            a != (0, 0) && b != (0, 0) && a.0 * b.0 + a.1 * b.1 == 0
        }
    };
    // The last bit at an opening stays straight.
    let room = |i: usize, k: usize| {
        let whole = long(points[i], points[k]);
        if corner(k) {
            whole / 2
        } else {
            (whole - MOUTH).max(whole / 2)
        }
    };
    // A place on the line, and its height if that is certain.
    let mut out: Vec<(Pos, bool)> = vec![];
    for (i, p) in points.iter().enumerate() {
        let sure = known.contains(p) || i == 0 || i + 1 == points.len() || long(points[i - 1], *p) == 0;
        if !corner(i) {
            out.push((*p, sure || long(*p, points[i + 1]) == 0));
            continue;
        }
        let r = room(i, i - 1).min(room(i, i + 1)).min(ROUND);
        let (a, b) = (heading(points[i - 1], *p), heading(*p, points[i + 1]));
        for (n, (along, aside)) in ARC.into_iter().enumerate() {
            let along = r - (i64::from(r) * along / 1000) as i32;
            let aside = (i64::from(r) * aside / 1000) as i32;
            let q = Pos::new(p.x - a.0 * along + b.0 * aside, p.y, p.z - a.1 * along + b.1 * aside);
            out.push((q, sure && n == 2));
        }
    }
    let mut from = 0;
    while let Some(to) = (from + 1..out.len()).find(|k| out[*k].1) {
        let whole: u64 = (from..to).map(|k| level(out[k].0, out[k + 1].0)).sum();
        let (low, high, mut gone) = (out[from].0.y, out[to].0.y, 0);
        for k in from + 1..to {
            gone += level(out[k - 1].0, out[k].0);
            out[k].0.y = low + (i64::from(high - low) * gone as i64 / whole.max(1) as i64) as i32;
        }
        from = to;
    }
    let mut out: Vec<Pos> = out.into_iter().map(|p| p.0).collect();
    out.dedup();
    out
}

/// Length seen from above.
fn level(a: Pos, b: Pos) -> u64 {
    a.distance(Pos { y: a.y, ..b })
}

/// Possible corners between two places: none, one, or two with a piece between them that
/// may also lie outside, to get around something. Heights are filled in later.
fn ways(a: Pos, b: Pos) -> Vec<Vec<Pos>> {
    let mut all = vec![];
    if a.x == b.x || a.z == b.z {
        all.push(vec![]);
    } else {
        all.push(vec![Pos { x: b.x, ..a }]);
        all.push(vec![Pos { z: b.z, ..a }]);
    }
    let between = |p: i32, q: i32| {
        let (low, high) = (p.min(q), p.max(q));
        let middle = (low + (high - low) / 2).div_euclid(500) * 500;
        let mut lanes = vec![middle];
        lanes.extend([2000, 4000, 6000, 8000].into_iter().flat_map(|d| [low - d, high + d]));
        lanes
    };
    all.extend(between(a.x, b.x).into_iter().map(|x| vec![Pos { x, ..a }, Pos { x, z: b.z, ..a }]));
    all.extend(between(a.z, b.z).into_iter().map(|z| vec![Pos { z, ..a }, Pos { z, x: b.x, ..a }]));
    all
}

/// How far around the aimed end another one is looked for, in steps of the grid.
const AROUND: i32 = 4;

/// The nearest place around `end` where the line can end without running back over itself.
pub fn nearest_end(scene: &Scene, from: End, clicked: &[Pos], end: Pos, lift: bool) -> Option<Pos> {
    let mut near: Vec<(i32, i32)> = (-AROUND..=AROUND).flat_map(|x| (-AROUND..=AROUND).map(move |z| (x, z))).collect();
    near.sort_by_key(|(x, z)| (x * x + z * z, *x, *z));
    let last = clicked.last().copied().unwrap_or(from.pos);
    near.into_iter().skip(1).map(|(x, z)| end.plus(Pos::new(x * crate::tool::GRID, 0, z * crate::tool::GRID))).find(
        |at| {
            flat(last, *at) >= i64::from(crate::tool::GRID)
                && route(scene, from, clicked, End { pos: *at, out: None }, lift).clean
        },
    )
}

/// Where a line first lies on or crosses an earlier piece of itself at the same height.
fn folds(points: &[Pos]) -> Option<Pos> {
    let pieces: Vec<(Pos, Pos)> = points.windows(2).map(|w| (w[0], w[1])).collect();
    let body = |(a, b): (Pos, Pos)| {
        let edge = 300;
        Box3 {
            low: Pos::new(a.x.min(b.x) - edge, a.y.min(b.y) - edge, a.z.min(b.z) - edge),
            high: Pos::new(a.x.max(b.x) + edge, a.y.max(b.y) + edge, a.z.max(b.z) + edge),
        }
    };
    pieces.iter().enumerate().find_map(|(i, p)| {
        let h = heading(p.0, p.1);
        let met = pieces.iter().enumerate().skip(i + 1).any(|(k, q)| {
            let g = heading(q.0, q.1);
            if h == (0, 0) || g == (0, 0) {
                return false;
            }
            let turn = h.0 * g.0 + h.1 * g.1;
            // Neighbours always touch at their corner; pieces in the same direction follow
            // each other.
            if k == i + 1 {
                turn < 0
            } else {
                turn <= 0 && body(*p).overlaps(&body(*q))
            }
        });
        met.then_some(p.1)
    })
}

/// Two openings that look at each other a little beside each other, too close for two corners: one
/// flowing curve from the one to the other.
fn aside(from: End, to: End) -> Option<Vec<Pos>> {
    let (out, back) = (from.out?, to.out?);
    if out != times(back, -1) || out.y != 0 {
        return None;
    }
    let d = Pos::new(to.pos.x - from.pos.x, to.pos.y - from.pos.y, to.pos.z - from.pos.z);
    let far = d.x * out.x + d.z * out.z;
    let beside = Pos::new(d.x - out.x * far, 0, d.z - out.z * far);
    if far < MOUTH * 4 || beside.x.abs().max(beside.z.abs()) > far * 4 / 5 {
        return None;
    }
    // Both ends run straight, and in between the way aside is 3t² - 2t³.
    let part = |whole: i32, n: i64| (i64::from(whole) * n * n * (3 * PIECES - 2 * n) / PIECES.pow(3)) as i32;
    let at = |n: i64| {
        let along = MOUTH + (i64::from(far - 2 * MOUTH) * n / PIECES) as i32;
        let up = (i64::from(d.y) * i64::from(along) / i64::from(far)) as i32;
        from.pos.plus(times(out, along)).plus(Pos::new(part(beside.x, n), up, part(beside.z, n)))
    };
    Some(std::iter::once(from.pos).chain((0..=PIECES).map(at)).chain([to.pos]).collect())
}

/// Of so many pieces such a curve is made.
const PIECES: i64 = 8;

fn faces(a: End, b: End) -> bool {
    let (Some(out), Some(back)) = (a.out, b.out) else { return false };
    let way = heading(a.pos, b.pos);
    out == times(back, -1) && way == (out.x, out.z)
}

fn straight(a: Pos, b: Pos, c: Pos) -> bool {
    let d = |p: Pos, q: Pos| [q.x - p.x, q.y - p.y, q.z - p.z].map(i64::from);
    let (u, v) = (d(a, b), d(b, c));
    let cross = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    cross == [0, 0, 0] && u[0] * v[0] + u[1] * v[1] + u[2] * v[2] > 0
}

fn cost(scene: &Scene, before: Option<(i32, i32)>, a: Pos, corners: &[Pos], b: Pos, after: Option<(i32, i32)>) -> i64 {
    let mut stops = vec![a];
    stops.extend(corners);
    stops.push(b);
    let (mut sum, mut last) = (0, before);
    for w in stops.windows(2) {
        let h = heading(w[0], w[1]);
        if h == (0, 0) {
            continue;
        }
        sum += bend(last, h)
            + flat(w[0], w[1])
            + 50_000 * i64::from(blocked(scene, w[0], w[1], a.y.min(b.y), a.y.max(b.y)));
        last = Some(h);
    }
    sum + after.map_or(0, |h| bend(last, h))
}

/// What a corner is worth in millimetres of way; turning back is out of the question.
fn bend(from: Option<(i32, i32)>, to: (i32, i32)) -> i64 {
    match from.map(|f| f.0 * to.0 + f.1 * to.1) {
        None | Some(1) => 0,
        Some(0) => 3000,
        _ => 10_000_000,
    }
}

/// How many blocks stand in the way of a piece between two heights.
fn blocked(scene: &Scene, a: Pos, b: Pos, low: i32, high: i32) -> i32 {
    let area = Box3 {
        low: Pos::new(a.x.min(b.x) - 400, low - 200, a.z.min(b.z) - 400),
        high: Pos::new(a.x.max(b.x) + 400, high + 500, a.z.max(b.z) + 400),
    };
    let hit = |e: &ff_api::EntityId| {
        scene.get(*e).is_some_and(|t| matches!(t.what, crate::What::Block { .. }) && t.bounds.overlaps(&area))
    };
    scene.near(&area).iter().filter(|e| hit(e)).count() as i32
}
