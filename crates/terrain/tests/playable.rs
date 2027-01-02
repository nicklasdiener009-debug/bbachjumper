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
use ff_terrain::{Land, Map, Pack, PackDeposit, Place, Site, CELL_MM, TILE_CELLS};
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};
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

/// The ground of a map as squares half a metre wide that a body can stand on or not. Far
/// quicker than `Climbs` on a map of 2 km, and it knows no stairs and no floors.
struct Floor {
    n: i32,
    height: Vec<i32>,
    closed: Vec<bool>,
}

impl Floor {
    fn new(map: &Map) -> Self {
        let n = (map.land().side() * TILE_CELLS) as i32 * CELL_MM / GRID_MM;
        let middle = |c: i32| (c - n / 2) * GRID_MM + GRID_MM / 2;
        let mut all = Self { n, height: vec![0; (n * n) as usize], closed: vec![false; (n * n) as usize] };
        for i in 0..n * n {
            let (x, z) = (middle(i % n), middle(i / n));
            let height = map.height(x, z);
            all.height[i as usize] = height;
            let body = Box3 {
                low: Pos::new(x - HALF_BODY_MM, height + STAIR_MM, z - HALF_BODY_MM),
                high: Pos::new(x + HALF_BODY_MM, height + TALL_MM, z + HALF_BODY_MM),
            };
            let mut closed = map.land().water(x, z).is_some_and(|w| w - height > WADE_MM);
            map.solids(&body, &mut |b| closed |= body.overlaps(b));
            all.closed[i as usize] = closed;
        }
        all
    }

    fn at(&self, x: i32, z: i32) -> usize {
        let square = |v: i32| (v.div_euclid(GRID_MM) + self.n / 2).clamp(0, self.n - 1);
        (square(z) * self.n + square(x)) as usize
    }

    /// Every square that a body gets to from here, and back: a step rises less than it is long.
    fn reach(&self, from: usize) -> Vec<bool> {
        let n = self.n as usize;
        let mut found = vec![false; n * n];
        found[from] = true;
        let mut next = vec![from];
        while let Some(at) = next.pop() {
            let (column, row) = (at % n, at / n);
            let beside = [
                (column > 0).then(|| at - 1),
                (column + 1 < n).then_some(at + 1),
                (row > 0).then(|| at - n),
                (row + 1 < n).then_some(at + n),
            ];
            for to in beside.into_iter().flatten() {
                if !found[to] && !self.closed[to] && (self.height[to] - self.height[at]).abs() < STAIR_MM {
                    found[to] = true;
                    next.push(to);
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
