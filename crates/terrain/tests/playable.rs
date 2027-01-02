//! Can the land be played on? Nobody may get stuck, everything must be in reach on foot,
//! and every team needs its ore, water and level ground at home.
//!
//! The made-up maps check the checks. The real map is 19 MB and not in git, so its test is
//! asked for by name, after every `world/build_map.py` and every night:
//!
//!     FF_MAP=client/world/maps/world.ffmap cargo test --release -p ff-terrain --test playable -- --ignored
//!
//! The land of the extraction map is checked the same way, with FF_ABBEY for its file.

use ff_api::{Box3, Ground, SiteId, Solids, TeamId};
use ff_base::Pos;
use ff_content::{Content, MachineKind};
use ff_terrain::{Block, Blocks, Land, Map, Pack, PackDeposit, Place, Site, Spot, CELL_MM, TILE_CELLS};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};
use std::path::Path;

/// A body walks up 45 degrees (`ff-players`); a little less, so that no rounding decides.
const STEEPEST: i32 = 1000;
const HALF_BODY_MM: i32 = 300;
/// Deeper water stops a walk: up to the chest.
const WADE_MM: i32 = 1100;
/// What a floor may hang above the land and the land rise above a floor (`ff-building`).
const FLOOR_ROOM_CM: i32 = 350;
/// The ways between neighbouring points: along the three sides of the land's triangles.
const WAYS: [(i32, i32); 6] = [(1, 0), (0, 1), (1, 1), (-1, 0), (0, -1), (-1, -1)];

fn content() -> Content {
    Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap()
}

/// The land as points 2 m apart that a body can go between.
struct Walks<'a> {
    land: &'a Land,
    n: i32,
    /// Something stands here.
    taken: Vec<bool>,
    deep: Vec<bool>,
}

impl<'a> Walks<'a> {
    fn new(land: &'a Land) -> Self {
        let n = land.points() as i32;
        let mut all = Self { land, n, taken: vec![false; (n * n) as usize], deep: vec![] };
        for i in 0..all.taken.len() {
            let (x, z) = all.place(i);
            all.deep.push(land.water(x, z).is_some_and(|w| w - land.height(x, z) > WADE_MM));
        }
        for tile in 0..land.side() * land.side() {
            let (column, row) = (tile % land.side(), tile / land.side());
            for thing in land.things(column, row) {
                let kind = &land.thing_kinds()[usize::from(thing.kind)];
                if kind.half_mm == 0 {
                    continue;
                }
                let half = i32::from(kind.half_mm) * i32::from(thing.size_pct) / 100 + HALF_BODY_MM;
                let at = |tile: usize, cm: u16| (tile * TILE_CELLS) as i32 * CELL_MM + i32::from(cm) * 10;
                let (x, z) = (at(column, thing.x_cm), at(row, thing.z_cm));
                let points = |v: i32| (v - half + CELL_MM - 1).div_euclid(CELL_MM)..=(v + half).div_euclid(CELL_MM);
                for r in points(z).filter(|r| (0..n).contains(r)) {
                    for c in points(x).filter(|c| (0..n).contains(c)) {
                        all.taken[(r * n + c) as usize] = true;
                    }
                }
            }
        }
        all
    }

    fn place(&self, i: usize) -> (i32, i32) {
        let i = i as i32;
        (self.land.corner_mm() + i % self.n * CELL_MM, self.land.corner_mm() + i / self.n * CELL_MM)
    }

    /// The nearest point where nothing stands.
    fn near(&self, x: i32, z: i32) -> usize {
        let to = |v: i32| (v - self.land.corner_mm() + CELL_MM / 2) / CELL_MM;
        let (c, r) = (to(x), to(z));
        let around = (-2..=2).flat_map(|a: i32| (-2..=2).map(move |b: i32| (a * a + b * b, a, b)));
        let mut around: Vec<_> = around.filter_map(|(d, a, b)| Some((d, self.point(c + a, r + b)?))).collect();
        around.sort_unstable();
        around.iter().find(|(_, i)| !self.taken[*i]).expect("nothing but trees").1
    }

    fn point(&self, c: i32, r: i32) -> Option<usize> {
        ((0..self.n).contains(&c) && (0..self.n).contains(&r)).then_some((r * self.n + c) as usize)
    }

    /// Down is always possible. Up, one of the two triangles beside the way must not be too steep.
    fn can_go(&self, from: usize, to: usize) -> bool {
        let heights = self.land.heights();
        if self.taken[from] || self.taken[to] {
            return false;
        }
        if heights[to] <= heights[from] {
            return true;
        }
        let ((x0, z0), (x1, z1)) = (self.place(from), self.place(to));
        let (x, z) = ((x0 + x1) / 2, (z0 + z1) / 2);
        // A step to each side of the middle of the way lies inside the two triangles.
        let beside = match (x1 - x0, z1 - z0) {
            (_, 0) => (0, 100),
            (0, _) => (100, 0),
            _ => (100, -100),
        };
        [1, -1].iter().any(|s| {
            let (x, z) = (x + s * beside.0, z + s * beside.1);
            self.land.inside(x, z) && self.land.slope(x, z) <= STEEPEST
        })
    }

    /// All points that can be reached from `from`, or, `back`, from where it can be reached.
    fn reach(&self, from: &[usize], back: bool, swim: bool) -> Vec<bool> {
        let mut found = vec![false; self.taken.len()];
        let mut next = from.to_vec();
        from.iter().for_each(|i| found[*i] = true);
        while let Some(at) = next.pop() {
            let (c, r) = (at as i32 % self.n, at as i32 / self.n);
            for to in WAYS.iter().filter_map(|(a, b)| self.point(c + a, r + b)) {
                let free = !found[to] && (swim || !self.deep[to]);
                if free && if back { self.can_go(to, at) } else { self.can_go(at, to) } {
                    found[to] = true;
                    next.push(to);
                }
            }
        }
        found
    }

    /// How many millimetres it is from each point to the nearest of `to`, through shallow water at most.
    fn far(&self, to: &[usize]) -> Vec<i64> {
        let mut far = vec![i64::MAX; self.taken.len()];
        let mut next: BinaryHeap<_> = to.iter().map(|i| Reverse((0, *i))).collect();
        while let Some(Reverse((mm, at))) = next.pop() {
            if mm >= far[at] {
                continue;
            }
            far[at] = mm;
            let (c, r) = (at as i32 % self.n, at as i32 / self.n);
            for (a, b) in WAYS {
                let Some(from) = self.point(c + a, r + b) else { continue };
                if !self.deep[from] && self.can_go(from, at) {
                    let side = if a * b == 0 { CELL_MM } else { CELL_MM * 1414 / 1000 };
                    next.push(Reverse((mm + i64::from(side), from)));
                }
            }
            // The other way across a square goes over two triangles: straight, if both ways round are free.
            for (a, b) in [(1, -1), (-1, 1)] {
                let (Some(from), Some(one), Some(two)) =
                    (self.point(c + a, r + b), self.point(c + a, r), self.point(c, r + b))
                else {
                    continue;
                };
                let round = |by: usize| !self.deep[by] && self.can_go(from, by) && self.can_go(by, at);
                if !self.deep[from] && round(one) && round(two) {
                    next.push(Reverse((mm + i64::from(CELL_MM * 1414 / 1000), from)));
                }
            }
        }
        far
    }

    /// Groups of neighbouring points, the largest first.
    fn groups(&self, points: &[bool]) -> Vec<Vec<usize>> {
        let mut left = points.to_vec();
        let mut groups = vec![];
        for first in 0..left.len() {
            if !std::mem::take(&mut left[first]) {
                continue;
            }
            let (mut group, mut done) = (vec![first], 0);
            while done < group.len() {
                let at = group[done] as i32;
                done += 1;
                for to in WAYS.iter().filter_map(|(a, b)| self.point(at % self.n + a, at / self.n + b)) {
                    if std::mem::take(&mut left[to]) {
                        group.push(to);
                    }
                }
            }
            groups.push(group);
        }
        groups.sort_by_key(|g| Reverse(g.len()));
        groups
    }
}

/// What is wrong with a map, each in one line. Nothing when it can be played on.
fn faults(content: &Content, map: &Map) -> Vec<String> {
    let mut faults = vec![];
    let walks = Walks::new(map.land());
    let start = map.start(TeamId(0));
    let start = walks.near(start.x, start.z);

    // Wherever somebody walks, falls or wades to from the first start, they get back.
    let (there, back) = (walks.reach(&[start], false, true), walks.reach(&[start], true, true));
    let stuck: Vec<bool> = there.iter().zip(&back).map(|(there, back)| *there && !back).collect();
    for group in walks.groups(&stuck) {
        let (x, z) = walks.place(group[0]);
        faults.push(format!("nobody gets out of {} points around {} {} m", group.len(), x / 1000, z / 1000));
    }

    // With dry feet to everything that counts, and back.
    let (there, back) = (walks.reach(&[start], false, false), walks.reach(&[start], true, false));
    let mut goals: Vec<(String, i32, i32)> = vec![];
    goals.extend((0..map.starts()).map(|t| map.start(TeamId(t as _))).map(|p| ("start".into(), p.x, p.z)));
    goals.extend((0..map.sites()).filter_map(|i| map.site(SiteId(i))).map(|s| (s.id.clone(), s.x, s.z)));
    goals.extend(
        map.deposits()
            .filter(|(_, d)| map.storey(d.pos) == 0)
            .map(|(_, d)| (content.resource(d.resource).unwrap().id.clone(), d.pos.x, d.pos.z)),
    );
    goals.extend(map.places().iter().map(|p| (p.kind.clone(), p.x, p.z)));
    for (what, x, z) in goals {
        let at = walks.near(x, z);
        if !(there[at] && back[at]) {
            faults.push(format!("no way on foot to {what} at {} {} m and back", x / 1000, z / 1000));
        }
    }

    // On every ore place fits what digs or harvests there, whichever way it is turned.
    for (_, d) in map.deposits().filter(|(_, d)| map.storey(d.pos) == 0) {
        let machines = content.machines.iter().filter(|m| m.extracts.contains(&d.resource));
        let Some(long) = machines.map(|m| m.size.x.max(m.size.z)).max() else { continue };
        if room(map, d.pos.x, d.pos.z, long / 2).is_none_or(|r| r > FLOOR_ROOM_CM) {
            let what = &content.resource(d.resource).unwrap().id;
            faults.push(format!("no level ground on {what} at {} {} m", d.pos.x / 1000, d.pos.z / 1000));
        }
        // Level ground that something stands on looks good and cannot be used.
        let space = Box3::standing(d.pos, Pos::new(long, 4000, long), 0);
        let mut taken = false;
        map.solids(&space, &mut |b| taken |= b.high.y > d.pos.y + STAIR_MM);
        if taken {
            let what = &content.resource(d.resource).unwrap().id;
            faults.push(format!("something stands on {what} at {} {} m", d.pos.x / 1000, d.pos.z / 1000));
        }
    }
    faults
}

/// Difference in centimetres between the highest and lowest land of a square, if it is dry.
fn room(map: &Map, x: i32, z: i32, half: i32) -> Option<i32> {
    let every = |v: i32| (v - half..v + half).step_by(1000).chain([v + half]);
    let mut heights = every(x).flat_map(|x| every(z).map(move |z| (x, z))).map(|(x, z)| {
        let dry = map.inside(x, z) && map.land().water(x, z).is_none();
        dry.then(|| map.height(x, z) / 10)
    });
    let first = heights.next()??;
    let (low, high) = heights.try_fold((first, first), |(a, b), h| h.map(|h| (a.min(h), b.max(h))))?;
    Some(high - low)
}

/// What a team lacks where it begins.
fn lacks(content: &Content, map: &Map) -> Vec<String> {
    let first = content.find_stage("settlement").unwrap();
    let needed: BTreeSet<_> = content
        .machines
        .iter()
        .filter(|m| m.stage == first && m.kind == MachineKind::Extractor)
        .flat_map(|m| m.extracts.iter().copied())
        .filter(|r| content.item(content.resource(*r).unwrap().item).unwrap().stage == first)
        .collect();
    let walks = Walks::new(map.land());
    let mut lacks = vec![];
    for team in 0..map.starts() {
        let start = map.start(TeamId(team as _));
        let site = map.site_at(start.x, start.z);
        let Site { id, radius_m, .. } = map.site(site).unwrap();
        for need in &needed {
            let ore = map.deposits().filter(|(_, d)| map.storey(d.pos) == 0 && d.site == site && d.resource == *need);
            let purity: u32 = ore.map(|(_, d)| u32::from(d.purity_pct)).sum();
            if purity < 100 {
                lacks.push(format!("{id} has {purity}% of {}", content.resource(*need).unwrap().id));
            }
        }
        // Squares of 10 m, as large as most machines, where one could stand.
        let around = |radius: i32| {
            let every = move || (-radius..=radius).step_by(10);
            every()
                .flat_map(move |a| every().map(move |b| (a, b)))
                .filter(move |(a, b)| a * a + b * b <= radius * radius)
        };
        let place = |(a, b): (i32, i32)| (start.x + a * 1000, start.z + b * 1000);
        let level = |at: &(i32, i32)| room(map, place(*at).0, place(*at).1, 5000).is_some_and(|r| r <= FLOOR_ROOM_CM);
        let radius = i32::from(*radius_m);
        let share = around(radius).filter(level).count() * 100 / around(radius).count();
        if share < 80 {
            lacks.push(format!("only {share}% of {id} is level"));
        }
        // Fresh water in reach: a brook, a river or a lake, down to which one can walk.
        let here = walks.reach(&[walks.near(start.x, start.z)], false, false);
        let water = |at: &(i32, i32)| {
            let (x, z) = place(*at);
            map.inside(x, z) && map.land().water(x, z).is_some_and(|w| w > 0) && here[walks.near(x, z)]
        };
        if !around(500).any(|at| water(&at)) {
            lacks.push(format!("no fresh water within 500 m of {id}"));
        }
    }
    lacks
}

/// The first places of each team lie close to where it appears, clear of what stands there
/// and apart from each other (`first_places` in the planning map's config). What is wrong,
/// each in one line.
fn far_first_places(content: &Content, map: &Map) -> Vec<String> {
    /// Metres. Farther out than this is the room to build in the middle.
    const BUILD_ROOM: i64 = 40;
    let first: [(i64, &[&str]); 2] = [
        (60, &["iron_ore_vein", "barley_field", "oak_log_grove"]),
        (130, &["copper_ore_vein", "limestone_vein", "clay_vein", "flax_field"]),
    ];
    let mut wrong = vec![];
    for team in 0..map.starts() {
        let start = map.start(TeamId(team as _));
        let site = map.site_at(start.x, start.z);
        let name = &map.site(site).unwrap().id;
        for (reach, resources) in first {
            for id in resources {
                let resource = content.find_resource(id).unwrap();
                let flat = |p: Pos| Pos::new(p.x, 0, p.z).distance2(Pos::new(start.x, 0, start.z));
                let ore =
                    map.deposits().filter(|(_, d)| map.storey(d.pos) == 0 && d.site == site && d.resource == resource);
                let Some((_, ore)) = ore.min_by_key(|(_, d)| flat(d.pos)) else {
                    wrong.push(format!("{name} has no {id}"));
                    continue;
                };
                let far = (flat(ore.pos) as f64).sqrt() as i64 / 1000;
                if !(BUILD_ROOM..=reach).contains(&far) {
                    wrong.push(format!("{id} of {name} is {far} m from the start, not {BUILD_ROOM} to {reach}"));
                }
                // No tree, rock, fence or building where the largest machine for it stands.
                let extractors = content.machines.iter().filter(|m| m.extracts.contains(&resource));
                let long = extractors.map(|m| m.size.x.max(m.size.z)).max().unwrap();
                let space = Box3::standing(ore.pos, Pos::new(long, 4000, long), 0);
                let mut taken = false;
                map.solids(&space, &mut |b| taken |= b.high.y > ore.pos.y + STAIR_MM);
                if taken {
                    wrong.push(format!("something stands on {id} of {name}"));
                }
            }
        }
    }
    wrong
}

/// The land of the first extraction map, by the numbers of `docs/plan/world-art/map/expedition-check.txt`.
#[test]
#[ignore = "needs the map that world/build_abbey.py makes; see above"]
fn the_abbey_is_playable() {
    const RUN_MM: i64 = 5000;
    let file = std::env::var("FF_ABBEY").expect("FF_ABBEY names the map pack");
    let content = content();
    let map = Map::from_pack(&content, &std::fs::read(file).unwrap()).unwrap();
    let walks = Walks::new(map.land());
    let all = |kind: &str| -> Vec<usize> {
        map.places().iter().filter(|p| p.kind == kind).map(|p| walks.near(p.x, p.z)).collect()
    };
    let (entrances, exits, stairs, below) = (all("entrance"), all("exit"), all("stairs"), all("stairs_down"));
    assert_eq!((entrances.len(), exits.len(), stairs.len(), below.len()), (12, 8, 4, 4));
    let hidden = all("deep_exit")[0];

    // Two closed worlds, the valley and the crypt, and in each every point leads everywhere.
    let valley = walks.reach(&entrances[..1], false, true);
    let crypt = walks.reach(&below[..1], false, true);
    for (name, first, there) in [("valley", entrances[0], &valley), ("crypt", below[0], &crypt)] {
        let back = walks.reach(&[first], true, true);
        assert!(there.iter().zip(&back).all(|(there, back)| !there || *back), "somebody is stuck in the {name}");
    }
    assert!(valley.iter().zip(&crypt).all(|(a, b)| !(a & b)), "the crypt is open to the valley");
    let far = (0..valley.len()).filter(|i| valley[*i]).map(|i| walks.place(i)).map(|(x, z)| away(x, z, 0, 0)).max();
    assert!(far < Some(345_000), "somebody climbs out of the valley: {far:?}");
    for place in map.places() {
        let at = walks.near(place.x, place.z);
        assert!(valley[at] || crypt[at], "no way to {}", place.kind);
    }
    assert!(entrances.iter().chain(&exits).chain(&stairs).all(|i| valley[*i]) && crypt[hidden]);

    // The way to the church is about as long for everyone, and two ways out are always near.
    let church = walks.far(&all("abbey_church"));
    let ways: Vec<i64> = entrances.iter().map(|i| church[*i] / RUN_MM).collect();
    let (short, long) = (ways.iter().min().unwrap(), ways.iter().max().unwrap());
    assert!((45..=75).contains(short) && long * 100 <= short * 135, "{ways:?} seconds to the church");
    let out: Vec<Vec<i64>> = exits.iter().map(|i| walks.far(&[*i])).collect();
    let second = |i: usize| {
        let mut each: Vec<i64> = out.iter().map(|o| o[i] / RUN_MM).collect();
        each.sort_unstable();
        each[1]
    };
    let worst = (0..valley.len()).filter(|i| valley[*i]).map(second).max().unwrap();
    assert!(worst <= 80, "{worst} seconds to the second way out");
    println!("{short} to {long} s to the church, at most {worst} s to the second way out");
}

/// Where a body can stand in and on the buildings of a map, on points half a metre apart.
struct Climbs<'a> {
    map: &'a Map,
}

/// A point on the grid and the height that a body stands at, in millimetres.
type Stand = (i32, i32, i32);
const GRID_MM: i32 = 500;
const STAIR_MM: i32 = 500;
/// A jump reaches 1.2 m; what needs all of that is not counted on.
const JUMP_MM: i32 = 1150;
const TALL_MM: i32 = 1800;

impl Climbs<'_> {
    fn free(&self, (c, r, y): Stand) -> bool {
        let (x, z) = (c * GRID_MM, r * GRID_MM);
        let body = Box3 {
            low: Pos::new(x - HALF_BODY_MM, y, z - HALF_BODY_MM),
            high: Pos::new(x + HALF_BODY_MM, y + TALL_MM, z + HALF_BODY_MM),
        };
        let mut free = true;
        self.map.solids(&body, &mut |_| free = false);
        free
    }

    fn steep(&self, c: i32, r: i32) -> bool {
        self.map.land().slope(c * GRID_MM, r * GRID_MM) > STEEPEST
    }

    /// Where a body from `at` comes to stand on the next point. Nobody walks up a steep place or jumps from it.
    fn stand(&self, at: Stand, c: i32, r: i32, jumps: bool) -> Option<Stand> {
        let (x, z, y) = (c * GRID_MM, r * GRID_MM, at.2);
        let on_land = y == self.map.height(at.0 * GRID_MM, at.1 * GRID_MM);
        let jumps = jumps && !(on_land && self.steep(at.0, at.1));
        let highest = y + if jumps { JUMP_MM } else { STAIR_MM };
        let below = Box3 {
            low: Pos::new(x - HALF_BODY_MM, y - 100_000, z - HALF_BODY_MM),
            high: Pos::new(x + HALF_BODY_MM, highest, z + HALF_BODY_MM),
        };
        let land = self.map.height(x, z);
        let mut floor = land;
        self.map.solids(&below, &mut |b| {
            if b.high.y <= highest {
                floor = floor.max(b.high.y);
            }
        });
        let climbs = land <= y || jumps || !self.steep(c, r);
        (climbs && floor <= highest && self.free((c, r, floor))).then_some((c, r, floor))
    }

    /// Everything reached from `from`, and the ways there and back between all of it.
    fn reach(&self, from: Stand, jumps: bool) -> (BTreeSet<Stand>, Vec<(Stand, Stand)>) {
        let (mut found, mut next, mut ways) = (BTreeSet::from([from]), vec![from], vec![]);
        // The crypt lies south of the valley.
        let middle = if from.1 < -345_000 / GRID_MM { from.1 } else { 0 };
        while let Some(at) = next.pop() {
            for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if let Some(to) = self.stand(at, at.0 + a, at.1 + b, jumps) {
                    ways.push((to, at));
                    let away = to.0.pow(2) + (to.1 - middle).pow(2);
                    assert!(away < (400_000 / GRID_MM).pow(2), "somebody gets out at {to:?}");
                    if found.insert(to) {
                        next.push(to);
                    }
                }
            }
        }
        (found, ways)
    }
}

/// The buildings of the extraction map: a body gets to every chest and guard without a jump, and out again
/// from everywhere it can jump to.
#[test]
#[ignore = "needs the map that world/build_abbey.py makes; see above"]
fn the_abbeys_buildings_are_playable() {
    let file = std::env::var("FF_ABBEY").expect("FF_ABBEY names the map pack");
    let map = Map::from_pack(&content(), &std::fs::read(file).unwrap()).unwrap();
    let (climbs, blocks) = (Climbs { map: &map }, map.blocks());
    let on_grid = |p: &Place| {
        let (c, r) = (p.x / GRID_MM, p.z / GRID_MM);
        (c, r, map.height(c * GRID_MM, r * GRID_MM))
    };
    let first = |kind: &str| map.places().iter().find(|p| p.kind == kind).map(on_grid).unwrap();
    let (mut walked, mut faults) = (BTreeSet::new(), vec![]);
    for start in [first("entrance"), first("stairs_down")] {
        walked.append(&mut climbs.reach(start, false).0);
        let (found, mut ways) = climbs.reach(start, true);
        ways.sort_unstable();
        let (mut back, mut next) = (BTreeSet::from([start]), vec![start]);
        while let Some(at) = next.pop() {
            let i = ways.partition_point(|(to, _)| *to < at);
            for (_, from) in ways[i..].iter().take_while(|(to, _)| *to == at) {
                if back.insert(*from) {
                    next.push(*from);
                }
            }
        }
        faults.extend(found.difference(&back).map(|s| format!("stuck at {s:?}")));
    }
    let near = |x: i32, y: i32, z: i32| {
        let (c, r) = (x / GRID_MM, z / GRID_MM);
        (-3..=3)
            .any(|a| (-3..=3).any(|b| walked.range((c + a, r + b, y - 600)..=(c + a, r + b, y + 600)).next().is_some()))
    };
    for spot in blocks.spots.iter().filter(|s| s.kind != "lamp" && !near(s.pos.x, s.pos.y, s.pos.z)) {
        faults.push(format!("no way to the {} in {} at {:?}", spot.kind, spot.place, spot.pos));
    }
    for place in map.places().iter().filter(|p| p.kind.starts_with("stairs") || p.kind.contains("ex")) {
        if !walked.contains(&on_grid(place)) {
            faults.push(format!("no way to {} at {}, {}", place.kind, place.x, place.z));
        }
    }
    println!("{} boxes, {} spots, {} places to stand", blocks.all().len(), blocks.spots.len(), walked.len());
    assert!(faults.is_empty(), "{} faults: {:#?}", faults.len(), &faults[..faults.len().min(40)]);
}

#[test]
fn a_pit_an_island_and_a_steep_ore_place_are_found() {
    let content = content();
    fn pack(height: impl Fn(i32, i32) -> i32) -> Pack {
        let mut pack = Pack::bare(Land::made_up(2, height));
        pack.site_kinds = vec!["home".into()];
        pack.sites = vec![Site { id: "home".into(), kind: 0, region: 0, x: -60_000, z: 0, radius_m: 40 }];
        pack.starts = vec![0];
        pack
    }
    let all = |pack| faults(&content, &Map::new(&content, pack).unwrap());
    // Centimetres; a hole of 10 m across at 40, 40.
    let hole = |x: i32, z: i32, steep: i32| ((away(x, z, 40_000, 40_000) - 10_000) * steep / 1000).clamp(-600, 0);
    let place = |x, z| Place { kind: "ruin".into(), x, z };

    assert_eq!(all(pack(|_, _| 0)), [""; 0]);
    assert_eq!(all(pack(|x, z| hole(x, z, 80))), [""; 0], "walking out is possible");
    let pit = all(pack(|x, z| hole(x, z, 200)));
    assert!(pit.len() == 1 && pit[0].starts_with("nobody gets out of "), "{pit:?}");

    // A river of 20 m from south to north, once 2 m deep and once to the knee.
    for (deep, faults) in [(200, 1), (50, 0)] {
        let mut river = pack(|x, _| if x.abs() < 10_000 { -200 } else { 0 });
        river.land.set_water(|x, _| (x.abs() <= 16_000).then_some(-200 + deep));
        river.places = vec![place(60_000, 0), place(-60_000, 40_000)];
        assert_eq!(all(river.clone()).len(), faults, "{:?}", all(river));
    }

    for (rise, faults) in [(20, 0), (40, 1)] {
        let mut slope = if rise == 20 { pack(|x, _| x / 50) } else { pack(|x, _| x / 25) };
        slope.resources = vec!["iron_ore_vein".into()];
        slope.deposits = vec![PackDeposit { resource: 0, purity_pct: 100, site: 0, x: 0, z: 0 }];
        assert_eq!(all(slope.clone()).len(), faults, "{:?}", all(slope));
    }
}

fn away(x: i32, z: i32, to_x: i32, to_z: i32) -> i32 {
    let (x, z) = (i64::from(x - to_x), i64::from(z - to_z));
    ff_base::isqrt((x * x + z * z) as u128) as i32
}

#[test]
fn a_poor_start_is_found() {
    let content = content();
    let mut pack = Map::test_map(&content).to_pack();
    let map = Map::from_pack(&content, &pack).unwrap();
    assert_eq!(faults(&content, &map), [""; 0]);
    // Pipes can be tried there: every site has a spring and an oil seep.
    for id in ["water_spring", "rock_oil_seep"] {
        let resource = content.find_resource(id).unwrap();
        let sites: BTreeSet<_> = map
            .deposits()
            .filter(|(_, d)| map.storey(d.pos) == 0 && d.resource == resource)
            .map(|(_, d)| d.site)
            .collect();
        assert_eq!(sites.len(), usize::from(map.sites()), "{id}");
    }
    // The little map is dry; its ground and its ore are enough.
    let lacks = lacks(&content, &map);
    assert!(lacks.iter().all(|l| l.contains("water")) && lacks.len() == 2, "{lacks:?}");
    let mut poor = Pack::read(&pack).unwrap();
    let gone = poor.deposits.remove(0);
    pack = poor.write();
    let more = self::lacks(&content, &Map::from_pack(&content, &pack).unwrap());
    let what = format!("has 0% of {}", poor.resources[usize::from(gone.resource)]);
    assert!(more.iter().any(|l| l.contains(&what)), "{more:?}");
}

#[test]
#[ignore = "needs the real map, which is not in git; see above"]
fn the_real_map_is_playable() {
    let file = std::env::var("FF_MAP").expect("FF_MAP names the map pack");
    let content = content();
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file);
    let map = Map::from_pack(&content, &std::fs::read(file).unwrap()).unwrap();
    let mut wrong = faults(&content, &map);
    wrong.extend(lacks(&content, &map));
    wrong.extend(far_first_places(&content, &map));
    assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
}

/// The ground of a map, or of a square of it, as squares half a metre wide that a body can stand
/// on or not. Far quicker than `Climbs` on a map of 2 km, and it knows no stairs and no floors.
struct Floor {
    n: i32,
    /// The grid square in the corner with the lowest numbers.
    low: (i32, i32),
    height: Vec<i32>,
    closed: Vec<bool>,
}

impl Floor {
    fn new(map: &Map) -> Self {
        let n = (map.land().side() * TILE_CELLS) as i32 * CELL_MM / GRID_MM;
        Self::squares(map, (-(n / 2), -(n / 2)), n, 1)
    }

    /// The square around `middle`, `reach` millimetres to each side, for a body `times` as large
    /// as one that builds.
    fn around(map: &Map, middle: (i32, i32), reach: i32, times: i32) -> Self {
        let low = ((middle.0 - reach).div_euclid(GRID_MM), (middle.1 - reach).div_euclid(GRID_MM));
        Self::squares(map, low, 2 * reach / GRID_MM + 1, times)
    }

    fn squares(map: &Map, low: (i32, i32), n: i32, times: i32) -> Self {
        let mut all = Self { n, low, height: vec![0; (n * n) as usize], closed: vec![false; (n * n) as usize] };
        for i in 0..n * n {
            let (x, z) = all.middle(i as usize);
            if !map.inside(x, z) {
                all.closed[i as usize] = true;
                continue;
            }
            let height = map.height(x, z);
            all.height[i as usize] = height;
            let half = HALF_BODY_MM * times;
            let body = Box3 {
                low: Pos::new(x - half, height + STAIR_MM * times, z - half),
                high: Pos::new(x + half, height + TALL_MM * times, z + half),
            };
            let mut closed = map.land().water(x, z).is_some_and(|w| w - height > WADE_MM * times);
            map.solids(&body, &mut |b| closed |= body.overlaps(b));
            all.closed[i as usize] = closed;
        }
        all
    }

    fn middle(&self, i: usize) -> (i32, i32) {
        let (c, r) = (i as i32 % self.n, i as i32 / self.n);
        ((self.low.0 + c) * GRID_MM + GRID_MM / 2, (self.low.1 + r) * GRID_MM + GRID_MM / 2)
    }

    fn at(&self, x: i32, z: i32) -> usize {
        let square = |v: i32, low: i32| (v.div_euclid(GRID_MM) - low).clamp(0, self.n - 1);
        (square(z, self.low.1) * self.n + square(x, self.low.0)) as usize
    }

    /// Every square that a body gets to from here, and back: a step rises less than it is long.
    fn reach(&self, from: usize) -> Vec<bool> {
        self.ways(&[from]).iter().map(|from| from.is_some()).collect()
    }

    /// The same from any of `from`, and for each square the one it was first reached from.
    fn ways(&self, from: &[usize]) -> Vec<Option<usize>> {
        let n = self.n as usize;
        let mut found = vec![None; n * n];
        from.iter().for_each(|at| found[*at] = Some(*at));
        let mut next: VecDeque<usize> = from.iter().copied().collect();
        while let Some(at) = next.pop_front() {
            let (column, row) = (at % n, at / n);
            let beside = [
                (column > 0).then(|| at - 1),
                (column + 1 < n).then_some(at + 1),
                (row > 0).then(|| at - n),
                (row + 1 < n).then_some(at + n),
            ];
            for to in beside.into_iter().flatten() {
                if found[to].is_none() && !self.closed[to] && (self.height[to] - self.height[at]).abs() < GRID_MM {
                    found[to] = Some(at);
                    next.push_back(to);
                }
            }
        }
        found
    }
}

/// The land of an extraction map of 2 km: from every way in a body gets to every way out and
/// within reach of every chest.
#[test]
#[ignore = "needs the map that `world/build_extraction.py --pack` makes"]
fn the_extraction_map_is_playable() {
    let file = std::env::var("FF_EXTRACTION").expect("FF_EXTRACTION names the map pack");
    let map = Map::from_pack(&content(), &std::fs::read(file).unwrap()).unwrap();
    let floor = Floor::new(&map);
    let places = |kind: &str| -> Vec<&Place> { map.places().iter().filter(|p| p.kind == kind).collect() };
    let (entrances, exits) = (places("entrance"), places("exit"));
    assert!(entrances.len() >= 2 && !exits.is_empty(), "{} ways in, {} out", entrances.len(), exits.len());
    let mut there = floor.reach(floor.at(entrances[0].x, entrances[0].z));
    // What lies under the land lies beside the map, over stairs: number n goes down to number n.
    let (stairs, below) = (places("stairs"), places("stairs_down"));
    assert_eq!(stairs.len(), below.len());
    for _ in 0..stairs.len() {
        for (up, down) in stairs.iter().zip(&below) {
            let (up, down) = (floor.at(up.x, up.z), floor.at(down.x, down.z));
            if there[up] != there[down] {
                let more = floor.reach(if there[up] { down } else { up });
                there.iter_mut().zip(more).for_each(|(a, b)| *a |= b);
            }
        }
    }
    let near = |x: i32, z: i32| {
        let steps = [-1000, -500, 0, 500, 1000];
        steps.iter().any(|a| steps.iter().any(|b| there[floor.at(x + a, z + b)]))
    };
    for place in entrances.iter().chain(&exits).chain(&stairs).chain(&below).chain(&places("deep_exit")) {
        assert!(there[floor.at(place.x, place.z)], "no way to the {} at {} {}", place.kind, place.x, place.z);
    }
    let lost: Vec<_> = map
        .blocks()
        .spots
        .iter()
        .filter(|s| matches!(s.kind.as_str(), "chest" | "guard") && !near(s.pos.x, s.pos.z))
        .map(|s| &s.place)
        .collect();
    assert!(lost.is_empty(), "{} spots out of reach, in {lost:?}", lost.len());
}

/// What stands at the places of the big map: a body that comes from outside
/// gets to every chest without a jump.
#[test]
#[ignore = "needs the real map, which is not in git; see above"]
fn the_places_of_the_real_map_can_be_walked() {
    /// Farther than anything that is built reaches.
    const OUT_MM: i32 = 48_000;
    let file = std::env::var("FF_MAP").expect("FF_MAP names the map pack");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file);
    let map = Map::from_pack(&content(), &std::fs::read(file).unwrap()).unwrap();
    let climbs = Climbs { map: &map };
    let mut chests: Vec<_> = map.blocks().spots.iter().filter(|s| s.kind == "cache").collect();
    assert!(chests.len() > 80, "only {} chests", chests.len());
    let mut faults: Vec<String> = vec![];
    for place in map.places() {
        // From all round it, outside whatever stands there.
        let from: Vec<Stand> = (-2..=2)
            .flat_map(|a| (-2..=2).map(move |b| (a, b)))
            .filter(|(a, b): &(i32, i32)| a.abs() == 2 || b.abs() == 2)
            .map(|(a, b)| ((place.x + a * 13_000) / GRID_MM, (place.z + b * 13_000) / GRID_MM))
            .map(|(c, r)| (c, r, map.height(c * GRID_MM, r * GRID_MM)))
            .filter(|at| climbs.free(*at))
            .collect();
        let (mut found, mut next) = (from.iter().copied().collect::<BTreeSet<_>>(), from);
        while let Some(at) = next.pop() {
            for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let Some(to) = climbs.stand(at, at.0 + a, at.1 + b, false) else { continue };
                if away(to.0 * GRID_MM, to.1 * GRID_MM, place.x, place.z) <= OUT_MM && found.insert(to) {
                    next.push(to);
                }
            }
        }
        chests.retain(|chest| {
            let near = |&(c, r, y): &Stand| {
                away(c * GRID_MM, r * GRID_MM, chest.pos.x, chest.pos.z) <= 1400 && (y - chest.pos.y).abs() <= 700
            };
            !found.iter().any(near)
        });
    }
    faults.extend(chests.iter().map(|c| format!("no way to the chest of {} at {:?}", c.place, c.pos)));
    assert!(faults.is_empty(), "{} faults: {:#?}", faults.len(), &faults[..faults.len().min(30)]);
}

/// Why a body does not get from one spot to another, for the report and for a person to look at.
#[derive(Debug)]
struct Lost {
    what: String,
    from: (i32, i32),
    to: (i32, i32),
    /// The reached spot nearest to the goal, and the way there.
    way: Vec<(i32, i32)>,
    reason: String,
}

impl Lost {
    fn line(&self, map: &str, scale: i32) -> String {
        let m = |p: (i32, i32)| format!("{} {}", p.0 / 1000, p.1 / 1000);
        let last = *self.way.last().unwrap_or(&self.from);
        let walked: i32 = self.way.windows(2).map(|w| away(w[0].0, w[0].1, w[1].0, w[1].1)).sum();
        format!(
            "{map}\tscale {scale}\t{}\tfrom {} to {}\tlast {}\twalked {} m\t{}",
            self.what,
            m(self.from),
            m(self.to),
            m(last),
            walked / 1000,
            self.reason
        )
    }

    /// The way seen from above: start green, goal red, the way black.
    fn drawing(&self) -> String {
        let all = self.way.iter().copied().chain([self.from, self.to]);
        let (mut low, mut high) = (self.from, self.from);
        for (x, z) in all {
            low = (low.0.min(x), low.1.min(z));
            high = (high.0.max(x), high.1.max(z));
        }
        let size = (high.0 - low.0).max(high.1 - low.1).max(1000);
        // North is up.
        let at = |(x, z): (i32, i32)| {
            let to = |v: i32| 20 + i64::from(v) * 560 / i64::from(size);
            (to(x - low.0), 600 - to(z - low.1))
        };
        let way: Vec<_> = self.way.iter().map(|p| format!("{},{}", at(*p).0, at(*p).1)).collect();
        let dot = |p, colour| format!("<circle cx=\"{}\" cy=\"{}\" r=\"6\" fill=\"{colour}\"/>", at(p).0, at(p).1);
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"600\" height=\"620\">\
             <polyline fill=\"none\" stroke=\"black\" points=\"{}\"/>{}{}</svg>\n",
            way.join(" "),
            dot(self.from, "green"),
            dot(self.to, "red")
        )
    }
}

/// Writes what was lost into the folder FF_REPORT names, if it names one.
fn report(lost: &[Lost], map: &str, scale: i32) {
    let Ok(folder) = std::env::var("FF_REPORT") else { return };
    std::fs::create_dir_all(&folder).unwrap();
    let lines: String = lost.iter().map(|l| l.line(map, scale) + "\n").collect();
    std::fs::write(Path::new(&folder).join(format!("lost-{scale}.tsv")), lines).unwrap();
    for (i, one) in lost.iter().enumerate() {
        std::fs::write(Path::new(&folder).join(format!("lost-{scale}-{i}.svg")), one.drawing()).unwrap();
    }
}

/// What stands within a body of a spot, by name, or what else could stop there.
fn stops(map: &Map, x: i32, z: i32, times: i32) -> String {
    let y = map.height(x, z);
    let half = HALF_BODY_MM * times + 2 * GRID_MM;
    let near = Box3 {
        low: Pos::new(x - half, y + STAIR_MM * times, z - half),
        high: Pos::new(x + half, y + TALL_MM * times, z + half),
    };
    let blocks = map.blocks();
    if let Some(b) = blocks.all().iter().find(|b| near.overlaps(&Box3 { low: b.low, high: b.high })) {
        return format!("{} stands in the way", blocks.kinds[usize::from(b.kind)]);
    }
    let mut thing = false;
    map.solids(&near, &mut |_| thing = true);
    if thing { "a tree or rock stands in the way" } else { "steep land or deep water" }.into()
}

/// Walks from `from` to within a body and a metre of `to`, in the square that holds both.
fn approach(map: &Map, what: &str, from: (i32, i32), to: (i32, i32), times: i32, round: i32) -> Result<(), Lost> {
    let middle = ((from.0 + to.0) / 2, (from.1 + to.1) / 2);
    let reach = (from.0 - to.0).abs().max((from.1 - to.1).abs()) / 2 + round;
    let floor = Floor::around(map, middle, reach, times);
    // Who begins on a taken square steps aside first.
    let start = (0..floor.closed.len())
        .filter(|i| !floor.closed[*i])
        .min_by_key(|i| away(floor.middle(*i).0, floor.middle(*i).1, from.0, from.1));
    let found = floor.ways(start.as_slice());
    let near = HALF_BODY_MM * times + 1000;
    let best = (0..found.len())
        .filter(|i| found[*i].is_some())
        .min_by_key(|i| away(floor.middle(*i).0, floor.middle(*i).1, to.0, to.1));
    if best.is_some_and(|i| away(floor.middle(i).0, floor.middle(i).1, to.0, to.1) <= near) {
        return Ok(());
    }
    let mut way = vec![];
    let mut at = best;
    while let Some(i) = at {
        way.push(floor.middle(i));
        at = found[i].filter(|from| *from != i);
    }
    way.reverse();
    let last = *way.last().unwrap_or(&from);
    let reason = stops(map, last.0, last.1, times);
    Err(Lost { what: what.into(), from, to, way, reason })
}

/// Whether a body comes from outside, from any open square on the rim of the square around `to`, to
/// where it is at most `near` from it both east and north.
fn from_outside(map: &Map, to: (i32, i32), reach: i32, near: i32, times: i32) -> bool {
    let floor = Floor::around(map, to, reach, times);
    let n = floor.n as usize;
    let rim = (0..n * n).filter(|i| i % n == 0 || i % n == n - 1 || i / n == 0 || i / n == n - 1);
    let found = floor.ways(&rim.filter(|i| !floor.closed[*i]).collect::<Vec<_>>());
    (0..found.len()).filter(|i| found[*i].is_some()).any(|i| {
        let (x, z) = floor.middle(i);
        (x - to.0).abs() <= near && (z - to.1).abs() <= near
    })
}

/// The springs and wells that one of the two sizes does not get to, each in one line. `scale`:
/// how much larger a full body is than a small one on this map.
fn wells_of_one_size(map: &Map, scale: i32) -> Vec<String> {
    let mut wrong = vec![];
    for spot in map.blocks().spots.iter().filter(|s| s.kind == "spring") {
        let to = (spot.pos.x, spot.pos.z);
        let [small, full] = [1, scale].map(|times| from_outside(map, to, 5000 * scale, DIP_MM * times, times));
        if !(small && full) {
            let who = match (small, full) {
                (true, _) => "only by the small",
                (_, true) => "only by the full-size",
                _ => "by nobody",
            };
            let (x, z) = (spot.pos.x / 1000, spot.pos.z / 1000);
            wrong.push(format!("{} at {x} {z} m is reached {who}", spot.place));
        }
    }
    wrong
}

const SCALE: i32 = 12;
/// How far east and north of a spring somebody drinks from it (`ff-players`), for each size's measure.
const DIP_MM: i32 = 1200;

/// Flat land of a few hundred metres with these buildings on it, as large as in a private home.
fn flat_with(content: &Content, blocks: Vec<Block>, spots: Vec<Spot>) -> Map {
    let mut pack = Pack::bare(Land::made_up(2, |_, _| 0));
    pack.site_kinds = vec!["home".into()];
    pack.sites = vec![Site { id: "home".into(), kind: 0, region: 0, x: 0, z: 0, radius_m: 40 }];
    pack.starts = vec![0];
    pack.blocks = Blocks::new(vec!["hedge".into()], blocks, spots).unwrap();
    Map::new(content, pack).unwrap().at_scale(content, SCALE).unwrap()
}

/// Four hedges 3 m from the middle, with a way in of this width in the south.
fn hedged(gap: i32) -> Vec<Block> {
    let hedge = |x0, z0, x1, z1| Block { kind: 0, low: Pos::new(x0, 0, z0), high: Pos::new(x1, 1200, z1) };
    vec![
        hedge(-3000, 3000, 3000, 3200),
        hedge(-3200, -3200, -3000, 3200),
        hedge(3000, -3200, 3200, 3200),
        hedge(-3000, -3200, -gap / 2, -3000),
        hedge(gap / 2, -3200, 3000, -3000),
    ]
}

#[test]
fn a_well_that_only_one_size_reaches_is_found() {
    let content = content();
    let well = || vec![Spot { kind: "spring".into(), place: "well_1".into(), tier: 1, pos: Pos::new(0, 0, 0) }];
    // A gap of 2 m on the land is 24 m for the small and wide enough for a full body of 7 m.
    assert_eq!(wells_of_one_size(&flat_with(&content, hedged(2000), well()), SCALE), [""; 0]);
    // One of 30 cm lets a small body through and not a full one.
    let narrow = wells_of_one_size(&flat_with(&content, hedged(300), well()), SCALE);
    assert_eq!(narrow, ["well_1 at 0 0 m is reached only by the small"]);
}

#[test]
fn a_hedge_that_looks_open_is_found_and_named() {
    let content = content();
    // South of the hedges to their middle, in the steps of the scaled land.
    let (from, to) = ((0, -8000 * SCALE), (0, 0));
    let open = flat_with(&content, hedged(2000), vec![]);
    assert!(approach(&open, "ruin", from, to, 1, 40_000).is_ok());
    // Closed by 5 cm less than the small body is wide.
    let shut = flat_with(&content, hedged(40), vec![]);
    let lost = approach(&shut, "ruin", from, to, 1, 40_000).unwrap_err();
    assert_eq!(lost.reason, "hedge stands in the way");
    assert!(lost.way.len() > 1 && lost.line("test", SCALE).contains("walked"), "{lost:?}");
    assert!(lost.drawing().contains("polyline"));
}

#[test]
fn a_level_field_that_something_stands_on_is_found() {
    let content = content();
    let mut pack = Pack::bare(Land::made_up(2, |_, _| 0));
    pack.site_kinds = vec!["home".into()];
    pack.sites = vec![Site { id: "home".into(), kind: 0, region: 0, x: -60_000, z: 0, radius_m: 40 }];
    pack.starts = vec![0];
    pack.resources = vec!["barley_field".into()];
    pack.deposits = vec![PackDeposit { resource: 0, purity_pct: 100, site: 0, x: 0, z: 0 }];
    assert_eq!(faults(&content, &Map::new(&content, pack.clone()).unwrap()), [""; 0]);
    // A low wall across it: the ground under it is as level as before.
    let wall = Block { kind: 0, low: Pos::new(-2000, 0, -100), high: Pos::new(2000, 900, 100) };
    pack.blocks = Blocks::new(vec!["wall".into()], vec![wall], vec![]).unwrap();
    let wrong = faults(&content, &Map::new(&content, pack).unwrap());
    assert_eq!(wrong, ["something stands on barley_field at 0 0 m"]);
}

/// What a map holds, by the numbers that saves and players' commands name.
fn census(map: &Map) -> BTreeMap<String, Vec<(i32, i32)>> {
    let mut all: BTreeMap<String, Vec<(i32, i32)>> = BTreeMap::new();
    // What lies under the ground keeps its measures.
    for (id, d) in map.deposits().filter(|(_, d)| map.storey(d.pos) == 0) {
        all.entry(format!("deposit {id:?} of {:?}", d.resource)).or_default().push((d.pos.x, d.pos.z));
    }
    for p in map.places() {
        all.entry(format!("place {}", p.kind)).or_default().push((p.x, p.z));
    }
    for s in &map.blocks().spots {
        all.entry(format!("{} {}", s.kind, s.place)).or_default().push((s.pos.x, s.pos.z));
    }
    all
}

#[test]
#[ignore = "needs the real map, which is not in git; see above"]
fn the_real_map_loads_alike_and_can_be_walked_from_every_start() {
    let name = std::env::var("FF_MAP").expect("FF_MAP names the map pack");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(&name);
    let content = content();
    // The server and each client read the file for themselves: the same numbers, the same spots.
    let [one, other] = [0, 1].map(|_| Map::from_pack(&content, &std::fs::read(&file).unwrap()).unwrap());
    assert!(census(&one) == census(&other), "two loads of one file differ");
    let scaled = one.at_scale(&content, SCALE).unwrap();
    let grown: BTreeMap<_, Vec<_>> =
        census(&one).into_iter().map(|(k, v)| (k, v.iter().map(|(x, z)| (x * SCALE, z * SCALE)).collect())).collect();
    assert!(census(&scaled) == grown, "the grown land holds other things");

    // From every start to what is nearest of each kind of ore and place of its home.
    let (mut lost, mut walked) = (vec![], 0);
    for team in 0..one.starts() {
        let start = one.start(TeamId(team as _));
        let (from, site) = ((start.x, start.z), one.site_at(start.x, start.z));
        let mut nearest: BTreeMap<String, (i32, (i32, i32))> = BTreeMap::new();
        let ore = one.deposits().filter(|(_, d)| d.site == site && one.storey(d.pos) == 0);
        let ore = ore.map(|(_, d)| (content.resource(d.resource).unwrap().id.clone(), (d.pos.x, d.pos.z)));
        let places = one.places().iter().map(|p| (p.kind.clone(), (p.x, p.z)));
        for (what, at) in ore.chain(places) {
            let far = away(from.0, from.1, at.0, at.1);
            let best = nearest.entry(what).or_insert((far, at));
            *best = (*best).min((far, at));
        }
        let mut near: Vec<_> = nearest.into_iter().filter(|(_, (far, _))| *far <= 400_000).collect();
        near.sort_by_key(|(_, (far, _))| *far);
        for (what, (_, to)) in near.into_iter().take(8) {
            walked += 1;
            // What is built at a place or on ore may stand on the very spot: half its size around will do.
            if let Err(one_lost) = approach(&one, &format!("team {team} to {what}"), from, to, 1, 100_000) {
                if !from_outside(&one, to, 12_000, 2000, 1) || away(from.0, from.1, to.0, to.1) < 130_000 {
                    lost.push(one_lost);
                }
            }
        }
    }
    report(&lost, &name, 1);
    assert!(walked >= 20, "only {walked} approaches");
    let lost: Vec<_> = lost.iter().map(|l| l.line(&name, 1)).collect();
    assert!(lost.is_empty(), "{} of {walked} ways lost:\n{}", lost.len(), lost.join("\n"));
}

#[test]
#[ignore = "needs the real map, which is not in git; see above"]
fn both_sizes_get_to_every_spring_of_the_real_map() {
    let file = std::env::var("FF_MAP").expect("FF_MAP names the map pack");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file);
    let content = content();
    let map = Map::from_pack(&content, &std::fs::read(file).unwrap()).unwrap();
    let wrong = wells_of_one_size(&map.at_scale(&content, SCALE).unwrap(), SCALE);
    let springs = map.blocks().spots.iter().filter(|s| s.kind == "spring").count();
    assert!(wrong.is_empty(), "{} of {springs} springs:\n{}", wrong.len(), wrong.join("\n"));
}

/// The dry chambers under the quarry arches: somebody small walks in by the mouth, a full-size body does not.
#[test]
#[ignore = "needs the real map, which is not in git; see above"]
fn every_quarry_chamber_takes_the_small_in_and_no_tall_body() {
    let file = std::env::var("FF_MAP").expect("FF_MAP names the map pack");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file);
    let content = content();
    let map = Map::from_pack(&content, &std::fs::read(file).unwrap()).unwrap().at_scale(&content, SCALE).unwrap();
    let lamps: Vec<_> = map.blocks().spots.iter().filter(|s| s.place == "quarry_arch").collect();
    assert_eq!(lamps.len(), usize::from(map.starts()), "one for each home");
    for lamp in lamps {
        // The lamp hangs by the west wall, north of the middle of the room.
        let middle = (lamp.pos.x + 1600 * SCALE, lamp.pos.z - 1200 * SCALE);
        let reach = 8000 * SCALE;
        assert!(from_outside(&map, middle, reach, 2000, 1), "no way in at {middle:?}");
        assert!(!from_outside(&map, middle, reach, 2000, SCALE), "a tall body gets in at {middle:?}");
    }
}
