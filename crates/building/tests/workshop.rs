//! What belongs to a workshop, what it keeps of the land, and the skin over it.

use ff_api::{Box3, BuildKind, EntityId, Ground, PortRef, Refusal, SiteId, Solids, TeamId};
use ff_base::{Pos, Rng};
use ff_building::{claims_at, Building, Built, Cover, NoCover, Plan, Shape, Square, Woven, SQUARE_MM};
use ff_content::{Content, Flow, PortKind};
use std::collections::BTreeSet;
use std::path::Path;

/// Rises `pct` percent to the east. Water west of `shore`. Below -10 m lies a mine.
struct Land {
    pct: i32,
    shore: i32,
}
const FLAT: Land = Land { pct: 0, shore: i32::MIN };

impl Ground for Land {
    fn height(&self, x: i32, _: i32) -> i32 {
        (i64::from(x) * i64::from(self.pct) / 100) as i32
    }
    fn inside(&self, x: i32, z: i32) -> bool {
        x.unsigned_abs() <= 500_000 && z.unsigned_abs() <= 500_000
    }
    fn water(&self, x: i32, z: i32) -> Option<i32> {
        (x < self.shore).then(|| self.height(x, z) + 1000)
    }
    fn storey(&self, at: Pos) -> u8 {
        u8::from(at.y < -10_000)
    }
}

/// No trees and no rocks.
struct Bare;
impl Solids for Bare {
    fn solids(&self, _: &Box3, _: &mut dyn FnMut(&Box3)) {}
}

const US: TeamId = TeamId(1);
const THEM: TeamId = TeamId(2);

struct Yard {
    c: Content,
    b: Building,
    land: Land,
    next: u32,
}

impl Yard {
    fn new() -> Self {
        let c = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
        Self { c, b: Building::new(), land: FLAT, next: 1 }
    }
    fn kind(&self, id: &str) -> BuildKind {
        let machine = self.c.find_machine(id).map(|id| BuildKind::Machine { id });
        let structure = self.c.find_structure(id).map(|id| BuildKind::Structure { id });
        machine.or(structure).unwrap_or_else(|| BuildKind::Junction { id: self.c.find_transport(id).unwrap() })
    }
    fn commit(&mut self, plan: Plan) -> EntityId {
        self.next += 1;
        self.b.commit(EntityId(self.next), plan);
        EntityId(self.next)
    }
    fn plan(&self, team: TeamId, id: &str, at: (i32, i32, i32), turn: u8) -> Result<Plan, Refusal> {
        let pos = Pos::new(at.0, at.1, at.2);
        self.b.plan_block(&self.c, &self.land, &[], team, SiteId(0), &self.kind(id), pos, turn)
    }
    fn of(&mut self, team: TeamId, id: &str, at: (i32, i32, i32), turn: u8) -> EntityId {
        let plan = self.plan(team, id, at, turn).unwrap_or_else(|r| panic!("{id} at {at:?}: {r:?}"));
        self.commit(plan)
    }
    fn put(&mut self, id: &str, x: i32, y: i32, z: i32, turn: u8) -> EntityId {
        self.of(US, id, (x, y, z), turn)
    }
    fn belt(&mut self, from: EntityId, to: EntityId, via: &[Pos]) -> Option<EntityId> {
        let port = |entity, flow| {
            let ports = (0..20).map(|port| PortRef { entity, port });
            ports
                .into_iter()
                .find(|p| self.b.port(&self.c, *p).is_some_and(|x| x.kind == PortKind::Belt && x.flow == flow))
        };
        let (out, into) = (port(from, Flow::Out)?, port(to, Flow::In)?);
        let kind = self.c.find_transport("belt_1").unwrap();
        let plan = self.b.plan_line(&self.c, &self.land, US, kind, out, into, via).ok()?;
        Some(self.commit(plan))
    }
    fn things(&self, entity: EntityId) -> Vec<EntityId> {
        self.b.workshop(&self.land, entity).unwrap().things.into_iter().collect()
    }
    fn cover(&self, loom: EntityId) -> Result<Cover, NoCover> {
        self.b.cover(&self.c, &self.land, &Bare, loom, &|_| false)
    }
    fn keeps(&self, team: TeamId, low: (i32, i32, i32), size: i32) -> Option<EntityId> {
        let low = Pos::new(low.0, low.1, low.2);
        let space = Box3 { low, high: low.plus(Pos::new(size, size, size)) };
        self.b.kept_by(&self.c, &self.land, team, &space)
    }
    /// Walls round 12 x 12 m with a flat roof, no floor; `south` is the piece in the middle of the south side.
    fn hall(&mut self, south: &str) -> Vec<EntityId> {
        let mut all = vec![];
        for i in [-4000, 0, 4000] {
            all.push(self.put(if i == 0 { south } else { "timber_wall" }, i, 0, -6000, 0));
            all.push(self.put("timber_wall", i, 0, 6000, 0));
            all.push(self.put("timber_wall", -6000, 0, i, 1));
            all.push(self.put("timber_wall", 6000, 0, i, 1));
        }
        for (x, z) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x * 4000, z * 4000))) {
            all.push(self.put("plank_floor", x, 4000, z, 0));
        }
        all
    }
}

#[test]
fn what_touches_is_one_workshop() {
    let mut y = Yard::new();
    let bench = y.put("chest", 0, 0, 0, 0);
    let mut hall = y.hall("timber_door");
    hall.insert(0, bench);
    assert_eq!(y.things(bench), hall, "a bench on bare earth belongs to the hall around it");
    // Somewhere else, until a belt joins them. A post belongs to nobody, and neither does another team.
    let far = y.put("chest", 40_000, 0, 0, 0);
    let post = y.put("timber_post", 60_000, 0, 0, 0);
    y.of(THEM, "shaping_bench", (46_000, 0, 0), 0);
    assert_eq!(y.things(far), [far]);
    assert_eq!(y.things(post), [post]);
    assert_eq!(y.b.workshop(&FLAT, post).unwrap().squares.len(), 4);
    assert_eq!(y.b.workshop(&FLAT, EntityId(999)), None);
}

#[test]
fn a_mine_is_a_workshop_of_its_own() {
    let mut y = Yard::new();
    let above = y.put("shaping_bench", 0, 0, 0, 0);
    let mut built = y.b.get(above).unwrap().clone();
    if let Shape::Block { pos, .. } = &mut built.shape {
        pos.y = -20_000;
    }
    let below = EntityId(50);
    assert!(y.b.show(&y.c, below, built));
    assert_eq!(y.things(above), [above]);
    assert_eq!(y.things(below), [below]);
    assert_eq!(y.cover(below), Err(NoCover::NotHere));
    assert!(y.cover(above).is_ok());
}

/// A long belt joins two chests, and neither it nor a loop of it keeps the meadow in the middle.
#[test]
fn a_belt_keeps_only_its_bed() {
    let mut y = Yard::new();
    let (from, to) = (y.put("splitter", 0, 0, 0, 0), y.put("splitter", 0, 0, 40_000, 0));
    let points = [(0, 0), (30_000, 0), (30_000, 40_000), (0, 40_000)].map(|(x, z)| Pos::new(x, 500, z)).to_vec();
    let (belt, kind) = (EntityId(9), y.c.find_transport("belt_1").unwrap());
    let [a, b] = [from, to].map(|entity| PortRef { entity, port: 0 });
    let shape = Shape::Line { kind, from: a, to: b, points };
    assert!(y.b.show(&y.c, belt, Built { team: US, site: SiteId(0), shape }));
    assert_eq!(y.things(from), [from, to, belt]);
    let shop = y.b.workshop(&FLAT, belt).unwrap();
    assert!(!shop.squares.contains(&(15, 20)), "the meadow");
    assert!(shop.squares.contains(&(29, 20)), "under the belt");
    assert_eq!(y.keeps(THEM, (15_000, 0, 20_000), 2000), None);
    assert_eq!(y.keeps(THEM, (29_500, 0, 20_000), 1000), Some(belt));
    assert_eq!(y.keeps(US, (29_500, 0, 20_000), 1000), None);
    assert_eq!(y.keeps(THEM, (29_500, 5000, 20_000), 1000), None, "a bridge over it");
    assert_eq!(claims_at(&y.b.get(belt).unwrap().shape), None);
    assert_eq!(claims_at(&y.b.get(from).unwrap().shape), None);
}

#[test]
fn a_machine_keeps_the_room_to_work_at_it_and_a_roof_what_is_under_it() {
    let mut y = Yard::new();
    let bench = y.put("shaping_bench", 0, 0, 0, 0); // 5 x 7 m
    assert_eq!(claims_at(&y.b.get(bench).unwrap().shape), Some(Pos::new(0, 0, 0)));
    assert_eq!(y.keeps(THEM, (3499, 0, 0), 1000), Some(bench));
    assert_eq!(y.keeps(THEM, (3500, 0, 0), 1000), None);
    let mut y = Yard::new();
    y.put("timber_post", 0, 0, 0, 0);
    let top = y.b.solid(EntityId(2)).unwrap().high.y;
    let roof = y.put("shingle_ridge", 0, top, 0, 0);
    assert_eq!(y.keeps(THEM, (1000, 0, 1000), 900), Some(roof));
    assert_eq!(y.keeps(THEM, (2000, 0, 1000), 900), None, "beside it");
}

/// The same answer, whoever asks and in whatever order the things came.
#[test]
fn a_client_reckons_the_same() {
    let mut y = Yard::new();
    let loom = y.put("chest", 0, 0, 0, 0);
    y.hall("timber_door");
    let mut seen = Building::new();
    for (entity, built) in y.b.all().collect::<Vec<_>>().into_iter().rev() {
        assert!(seen.show(&y.c, entity, built.clone()));
    }
    assert_eq!(seen.workshop(&FLAT, loom), y.b.workshop(&FLAT, loom));
    assert_eq!(seen.cover(&y.c, &FLAT, &Bare, loom, &|_| false), y.cover(loom));
}

/// What holds for every skin.
fn check(y: &Yard, loom: EntityId, cover: &Cover) {
    let top = |at: Square| match cover.squares.get(&at) {
        Some(Woven::Skin { top }) => Some(*top),
        _ => None,
    };
    for &(i, k) in cover.squares.keys() {
        let Some(height) = top((i, k)) else { continue };
        for next in [(i + 1, k), (i, k + 1)] {
            assert!(top(next).is_none_or(|other| height.abs_diff(other) <= 1500), "{i} {k}");
        }
        assert!(height >= y.land.height(i * SQUARE_MM, k * SQUARE_MM) + 2500);
        for (x, z) in [(0, 0), (999, 1), (1, 999), (500, 500), (700, 200)] {
            let surface = cover.surface(&y.land, i * SQUARE_MM + x, k * SQUARE_MM + z).unwrap();
            assert!(surface >= height);
        }
    }
    let shop = y.b.workshop(&y.land, loom).unwrap();
    let all: BTreeSet<EntityId> = cover.hidden.union(&cover.bare).copied().collect();
    assert_eq!(all, shop.things);
    assert!(cover.hidden.is_disjoint(&cover.bare));
    for thing in &cover.hidden {
        let Some(whole) = y.b.solid(*thing) else { continue };
        for (x, z) in [(whole.low.x, whole.low.z), (whole.high.x - 1, whole.high.z - 1)] {
            assert!(cover.hides(&y.land, Pos::new(x, whole.low.y, z)));
        }
        let mut parts = vec![];
        y.b.solids(&whole, &mut |part| parts.push(*part));
        // Walls of others may reach into it.
        parts.retain(|p| whole.distance(p.low) == 0 && whole.distance(p.high) == 0);
        for part in parts {
            let middle = Pos::new(part.low.x.midpoint(part.high.x), part.high.y, part.low.z.midpoint(part.high.z));
            assert!(cover.hides(&y.land, middle), "{middle:?}");
        }
    }
    assert!(cover.squares.contains_key(&cover.passage));
    let order = cover.order(Pos::default());
    assert_eq!(order.iter().copied().collect::<BTreeSet<_>>().len(), cover.squares.len());
}

#[test]
fn a_hall_gets_one_skin_with_a_fringe() {
    let mut y = Yard::new();
    let loom = y.put("chest", 0, 0, 0, 0);
    y.hall("timber_door");
    let cover = y.cover(loom).unwrap();
    check(&y, loom, &cover);
    assert!(cover.bare.is_empty());
    assert!(cover.passage.1 < -6 && cover.passage.0.abs() < 5, "out by the door: {:?}", cover.passage);
    let ring = |at: Square| cover.squares.get(&at).map(|w| *w == Woven::Fringe {});
    assert_eq!(ring((0, 0)), Some(false));
    let edge = (7..12).map(|i| ring((i, 0))).collect::<Vec<_>>();
    assert_eq!(edge, [Some(true), Some(true), None, None, None]);
    let down = (6..10).map(|i| cover.corner(&FLAT, (i, 0))).collect::<Vec<_>>();
    assert!(down[0] >= down[1]);
    assert_eq!(down[2..], [down[1] * 9 / 20, 0], "down to the land");
    let halfway = cover.surface(&FLAT, 7500, 500).unwrap();
    assert_eq!(halfway, down[1].midpoint(down[2]));
    assert_eq!(cover.surface(&FLAT, 9000, 500), None);
    assert_eq!(cover.order(Pos::default())[0], (0, 0));
}

#[test]
fn nobody_is_shut_in() {
    let mut y = Yard::new();
    let loom = y.put("chest", 0, 0, 0, 0);
    let hall = y.hall("timber_wall");
    let Err(NoCover::NoWayOut(at)) = y.cover(loom) else { panic!("a hall without a door") };
    assert!(at.x.abs() < 6000 && at.z.abs() < 6000);
    // The wall in the middle of the south side goes, and something else is put before the hole.
    y.b.remove(&y.c, hall[4]).unwrap();
    let open = y.cover(loom).unwrap();
    assert!(open.passage.1 < -6);
    for x in [-3000, 0, 3000] {
        y.put("chest", x, 0, -8500, 0);
    }
    check(&y, loom, &y.cover(loom).unwrap());
}

/// Two rooms on posts: down the ladder or the stairs, or not at all.
#[test]
fn one_gets_down_from_upstairs() {
    for down in ["timber_ladder", "timber_stairs", "nothing"] {
        let mut y = Yard::new();
        for (x, z) in [(-1800, -1800), (1800, -1800), (-1800, 1800), (1800, 1800)] {
            y.put("timber_post", x, 0, z, 0);
        }
        let post = y.b.solid(EntityId(2)).unwrap();
        y.put("plank_floor", 0, post.high.y, 0, 0);
        let floor = y.b.solid(EntityId(6)).unwrap().high.y;
        let loom = y.put("chest", 0, floor, 0, 0);
        let mut ways = 0;
        for (side, turn) in (0..4).flat_map(|side| (0..4).map(move |turn| (side, turn))) {
            let Some(id) = y.c.find_structure(down) else { continue };
            let out = 2000 + y.c.structure(id).unwrap().size.z / 2;
            let at = [(0, out), (out, 0), (0, -out), (-out, 0)][side];
            let mut with = Yard { c: y.c.clone(), b: y.b.clone(), land: FLAT, next: 20 };
            let Ok(plan) = with.plan(US, down, (at.0, 0, at.1), turn) else { continue };
            with.commit(plan);
            if let Ok(cover) = with.cover(loom) {
                check(&with, loom, &cover);
                ways += 1;
            }
        }
        // Stairs help unless their low end is at the floor; a ladder has a front and a back.
        assert_eq!(
            ways,
            [("timber_ladder", 8), ("timber_stairs", 12), ("nothing", 0)].into_iter().find(|w| w.0 == down).unwrap().1,
            "{down}"
        );
        if down == "nothing" {
            assert!(matches!(y.cover(loom), Err(NoCover::NoWayOut(_))));
        }
    }
}

#[test]
fn roads_water_and_neighbours_stay_free() {
    let mut y = Yard::new();
    let loom = y.put("shaping_bench", 0, 0, 0, 0);
    let chest = y.put("chest", 4500, 0, 0, 0);
    assert_eq!(y.things(loom), [loom, chest]);
    // A road right under the chest: it stays in sight, and the skin ends there.
    let road = |at: Square| (4..=7).contains(&at.0);
    let cover = y.b.cover(&y.c, &FLAT, &Bare, loom, &road).unwrap();
    check(&y, loom, &cover);
    assert!(cover.squares.keys().all(|at| !road(*at)));
    assert_eq!(cover.bare, BTreeSet::from([chest]));
    assert_eq!(y.b.cover(&y.c, &FLAT, &Bare, loom, &|at| at == (0, 0)), Err(NoCover::NotHere));
    // A neighbour close by keeps the room around their own bench.
    y.of(THEM, "shaping_bench", (0, 0, 10_000), 0);
    let cover = y.cover(loom).unwrap();
    check(&y, loom, &cover);
    assert!(cover.squares.keys().all(|at| at.0.abs() > 2 || at.1 < 5), "their room begins at 5.5 m");
    // Water close by.
    y.land.shore = -4000;
    let cover = y.cover(loom).unwrap();
    assert!(cover.squares.keys().all(|at| at.0 >= -4));
    assert!(cover.squares.contains_key(&(-4, 0)));
}

#[test]
fn a_wheel_in_the_wind_stays_bare() {
    let mut y = Yard::new();
    let mill = y.put("windmill", 0, 0, 0, 0);
    let side = y.b.solid(mill).unwrap().high.x;
    let loom = y.put("chest", side + 2000, 0, 0, 0);
    let cover = y.cover(loom).unwrap();
    check(&y, loom, &cover);
    assert_eq!(cover.bare, BTreeSet::from([mill]));
    assert_eq!(y.cover(mill), Err(NoCover::NotHere));
}

/// A small yard within the workshop is covered too. A meadow with buildings all around it is not.
#[test]
fn only_small_gaps_are_closed() {
    for (half, closed) in [(1_i32, true), (3, false)] {
        let mut y = Yard::new();
        for (x, z) in (-half..=half).flat_map(|x: i32| (-half..=half).map(move |z: i32| (x, z))) {
            if i32::max(x.abs(), z.abs()) == half {
                y.put("timber_foundation", x * 4000, -600, z * 4000, 0);
            }
        }
        let loom = y.put("chest", half * 4000, 400, 0, 0);
        assert!(!y.b.workshop(&FLAT, loom).unwrap().squares.contains(&(0, 0)));
        let cover = y.cover(loom).unwrap();
        check(&y, loom, &cover);
        assert_eq!(cover.squares.contains_key(&(0, 0)), closed);
    }
}

#[test]
fn a_hundred_workshops_are_covered() {
    let parts = [
        "shaping_bench",
        "chest",
        "timber_wall",
        "timber_door",
        "plank_floor",
        "timber_foundation",
        "shingle_roof",
        "splitter",
        "timber_post",
    ];
    let mut rng = Rng::new(22, "workshops");
    let mut results = [0; 2];
    for round in 0..100 {
        let mut y = Yard::new();
        y.land.pct = [0, 5, 10][round % 3];
        y.land.shore = if round % 4 == 0 { -9000 } else { i32::MIN };
        let loom = y.put("chest", 0, 0, 0, 0);
        for _ in 0..150 {
            let id = parts[rng.below(parts.len() as u64) as usize];
            let mut near = || (rng.below(41) as i32 - 20) * 500;
            let (x, z) = (near(), near());
            let team = if rng.below(6) == 0 && x.abs() > 6000 { THEM } else { US };
            let on = (rng.below(3) as i32) * 4000;
            let y0 = y.land.height(x, z) + on + 500;
            let turn = rng.below(4) as u8;
            if let Ok(plan) = y.plan(team, id, (x, y0, z), turn) {
                y.commit(plan);
            }
        }
        let chests: Vec<EntityId> = y.b.all().map(|(e, _)| e).collect();
        for _ in 0..20 {
            let mut one = || chests[rng.below(chests.len() as u64) as usize];
            let (from, to) = (one(), one());
            y.belt(from, to, &[]);
        }
        let mut before = vec![];
        y.b.write(&mut before);
        match y.cover(loom) {
            Ok(cover) => {
                check(&y, loom, &cover);
                results[0] += 1;
            }
            Err(NoCover::NoWayOut(_)) => results[1] += 1,
            Err(other) => panic!("{other:?}"),
        }
        let mut after = vec![];
        y.b.write(&mut after);
        assert_eq!(before, after);
    }
    println!("{results:?}");
    assert!(results[0] >= 50, "{results:?}");
}
