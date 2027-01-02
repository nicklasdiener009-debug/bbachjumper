use ff_api::{Box3, BuildKind, EntityId, Ground, PortRef, Refusal, SiteId, Solids, TeamId};
use ff_base::{Bad, Pos, Reader, Rng};
use ff_building::{Building, Plan, Shape};
use ff_content::{Content, Flow, PortKind};
use std::path::Path;

fn content() -> Content {
    Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap()
}

/// 1 km across. Rises `pct` percent towards the east.
struct Slope(i32);
impl Ground for Slope {
    fn height(&self, x: i32, _: i32) -> i32 {
        (i64::from(x) * i64::from(self.0) / 100) as i32
    }
    fn inside(&self, x: i32, z: i32) -> bool {
        x.unsigned_abs() <= 500_000 && z.unsigned_abs() <= 500_000
    }
}
const FLAT: Slope = Slope(0);
const US: TeamId = TeamId(1);
const HERE: SiteId = SiteId(0);

fn machine(c: &Content, id: &str) -> BuildKind {
    BuildKind::Machine { id: c.find_machine(id).unwrap() }
}
fn junction(c: &Content, id: &str) -> BuildKind {
    BuildKind::Junction { id: c.find_transport(id).unwrap() }
}
fn structure(c: &Content, id: &str) -> BuildKind {
    BuildKind::Structure { id: c.find_structure(id).unwrap() }
}

struct Site {
    c: Content,
    b: Building,
    next: u32,
}

impl Site {
    fn new() -> Self {
        Self { c: content(), b: Building::new(), next: 1 }
    }
    fn plan(&self, kind: &BuildKind, pos: Pos, turn: u8) -> Result<Plan, Refusal> {
        self.b.plan_block(&self.c, &FLAT, &[], US, HERE, kind, pos, turn)
    }
    fn commit(&mut self, plan: Plan) -> EntityId {
        self.next += 1;
        self.b.commit(EntityId(self.next), plan);
        EntityId(self.next)
    }
    fn put(&mut self, kind: BuildKind, x: i32, y: i32, z: i32, turn: u8) -> EntityId {
        let plan = self.plan(&kind, Pos::new(x, y, z), turn).unwrap();
        self.commit(plan)
    }
    fn port(&self, entity: EntityId, kind: PortKind, flow: Flow) -> PortRef {
        let find = |p: &u8| {
            let port = self.b.port(&self.c, PortRef { entity, port: *p });
            port.is_some_and(|x| x.kind == kind && x.flow == flow)
        };
        PortRef { entity, port: (0..20).find(find).unwrap() }
    }
    fn belt(&self, kind: &str, from: EntityId, to: EntityId, via: &[Pos]) -> Result<Plan, Refusal> {
        let ends = (self.port(from, PortKind::Belt, Flow::Out), self.port(to, PortKind::Belt, Flow::In));
        self.line(kind, ends.0, ends.1, via)
    }
    fn line(&self, kind: &str, from: PortRef, to: PortRef, via: &[Pos]) -> Result<Plan, Refusal> {
        let kind = self.c.find_transport(kind).unwrap();
        self.b.plan_line(&self.c, &FLAT, US, kind, from, to, via)
    }
    fn bytes(&self) -> Vec<u8> {
        let mut out = vec![];
        self.b.write(&mut out);
        out
    }
}

fn read(c: &Content, bytes: &[u8]) -> Result<Building, Bad> {
    let mut r = Reader::new(bytes);
    let b = Building::read(c, &mut r)?;
    r.end().map(|()| b)
}

fn boxes(b: &Building, area: &Box3) -> Vec<Box3> {
    let mut found = vec![];
    b.solids(area, &mut |s| found.push(*s));
    found
}

const EVERYWHERE: Box3 =
    Box3 { low: Pos::new(i32::MIN, i32::MIN, i32::MIN), high: Pos::new(i32::MAX, i32::MAX, i32::MAX) };

/// Does the very middle of a line go through a box? Looks every few centimetres.
fn goes_through(points: &[Pos], b: &Box3) -> bool {
    points.windows(2).any(|p| {
        let n = (p[0].distance(p[1]) / 50 + 1) as i64;
        let at = |a: i32, b: i32, i: i64| a + (i64::from(b - a) * i / n) as i32;
        (0..=n).any(|i| {
            let (x, y, z) = (at(p[0].x, p[1].x, i), at(p[0].y, p[1].y, i), at(p[0].z, p[1].z, i));
            (b.low.x + 1..b.high.x).contains(&x)
                && (b.low.y + 1..b.high.y).contains(&y)
                && (b.low.z + 1..b.high.z).contains(&z)
        })
    })
}

#[test]
fn where_blocks_may_stand() {
    let mut s = Site::new();
    let bench = machine(&s.c, "shaping_bench"); // 5 x 5 x 7 m
    let first = s.plan(&bench, Pos::new(0, 0, 0), 0).unwrap();
    assert_eq!(first.cost, s.c.machine(s.c.find_machine("shaping_bench").unwrap()).unwrap().build_cost);
    assert_eq!(first.length_mm, 0);
    s.commit(first);
    let at = |x, y, z, turn| s.plan(&bench, Pos::new(x, y, z), turn).map(|_| ());
    assert_eq!(at(4999, 0, 0, 0), Err(Refusal::Blocked {}));
    assert_eq!(at(5000, 0, 0, 0), Ok(()), "touching is fine");
    assert_eq!(at(5999, 0, 0, 1), Err(Refusal::Blocked {}), "turned, it is 7 m wide");
    assert_eq!(at(6000, 0, 0, 1), Ok(()));
    // Above and below the land.
    assert_eq!(at(20_000, 3000, 0, 0), Ok(()));
    assert_eq!(at(20_000, 3001, 0, 0), Err(Refusal::NotPossibleHere {}));
    assert_eq!(at(20_000, -500, 0, 0), Ok(()));
    assert_eq!(at(20_000, -501, 0, 0), Err(Refusal::TooSteep {}));
    // On top of another block, also half over its edge, but not beside it.
    assert_eq!(at(0, 5000, 0, 0), Ok(()));
    assert_eq!(at(4999, 5000, 0, 0), Ok(()));
    assert_eq!(at(5000, 5000, 0, 0), Err(Refusal::NotPossibleHere {}));
    assert_eq!(at(0, 5001, 0, 0), Err(Refusal::NotPossibleHere {}));
    // The edge of the map, and nonsense.
    assert_eq!(at(497_500, 0, 0, 0), Ok(()));
    assert_eq!(at(497_501, 0, 0, 0), Err(Refusal::NotPossibleHere {}));
    assert_eq!(at(0, 0, 100_000, 4), Err(Refusal::Invalid {}));
    for v in [i32::MIN, i32::MAX] {
        for pos in [Pos::new(v, 0, 0), Pos::new(0, v, 0), Pos::new(0, 0, v), Pos::new(v, v, v)] {
            assert!(s.plan(&bench, pos, 1).is_err());
        }
    }
    let far = BuildKind::Machine { id: ff_content::MachineId(9999) };
    assert_eq!(s.plan(&far, Pos::default(), 0), Err(Refusal::NoSuchThing {}));
    for id in ["belt_1", "cart", "pipe_1"] {
        let kind = junction(&s.c, id);
        assert_eq!(s.plan(&kind, Pos::new(50_000, 0, 0), 0), Err(Refusal::NotPossibleHere {}));
    }
}

#[test]
fn people_and_steep_land_are_in_the_way() {
    let s = Site::new();
    let bench = machine(&s.c, "shaping_bench");
    let plan = |ground: &Slope, bodies: &[Box3], y| {
        s.b.plan_block(&s.c, ground, bodies, US, HERE, &bench, Pos::new(0, y, 0), 0).map(|_| ())
    };
    let person = Box3::standing(Pos::new(2700, 0, 0), Pos::new(600, 1800, 600), 0);
    assert_eq!(plan(&FLAT, &[person], 0), Err(Refusal::Blocked {}));
    assert_eq!(plan(&FLAT, &[Box3::standing(Pos::new(2800, 0, 0), Pos::new(600, 1800, 600), 0)], 0), Ok(()));
    // 5 m wide: on a slope of 20% the corners lie 0.5 m above and below the middle.
    assert_eq!(plan(&Slope(20), &[], 0), Ok(()));
    assert_eq!(plan(&Slope(21), &[], 0), Err(Refusal::TooSteep {}));
    assert_eq!(plan(&Slope(70), &[], 1250), Ok(()));
    assert_eq!(plan(&Slope(71), &[], 1275), Err(Refusal::TooSteep {}));
}

#[test]
fn only_a_foundation_sinks_into_a_rise() {
    let s = Site::new();
    let plan = |id: &str, y| s.plan(&structure(&s.c, id), Pos::new(0, y, 0), 0).map(|_| ());
    // The land is 1 m above its underside: up to the top of a foundation, but too much for a floor.
    assert_eq!(plan("stone_foundation", -1000), Ok(()));
    assert_eq!(plan("stone_foundation", -1001), Err(Refusal::TooSteep {}));
    assert_eq!(plan("plank_floor", -1000), Err(Refusal::TooSteep {}));
}

#[test]
fn a_tower_ends_200_m_above_the_land() {
    let mut s = Site::new();
    let lodge = machine(&s.c, "foresters_lodge"); // 6 m high
    let mut y = 0;
    while let Ok(plan) = s.plan(&lodge, Pos::new(0, y, 0), 0) {
        s.commit(plan);
        y += 6000;
    }
    assert_eq!(y, 204_000);
}

#[test]
fn a_factory_on_two_floors() {
    let mut s = Site::new();
    let bench = machine(&s.c, "shaping_bench");
    let floor = structure(&s.c, "gravel_path"); // 4 x 0.1 x 4 m
    let low = s.put(bench.clone(), 0, 0, 0, 0);
    for (x, z) in [(-2000, -2000), (2000, -2000), (-2000, 2000), (2000, 2000)] {
        s.put(floor.clone(), x, 5000, z, 0);
    }
    let up = s.put(bench, 0, 5100, 0, 2);
    let side = [Pos::new(0, 1000, 4500), Pos::new(0, 6100, 4500)];
    assert_eq!(s.belt("belt_1", low, up, &side), Err(Refusal::TooSteep {}), "belts don't climb like that");
    let plan = s.belt("lift_1", low, up, &side).unwrap();
    assert_eq!(plan.length_mm, 1000 + 5100 + 1000);
    // Every started 2 m cost one plank and one rope.
    assert!(plan.cost.iter().all(|(_, n)| *n == 4) && plan.cost.len() == 2);
    let cost = plan.cost.clone();
    let lift = s.commit(plan);
    assert_eq!(s.b.removal(low), [low, lift]);
    assert_eq!(s.b.removal(lift), [lift]);
    assert_eq!(s.b.distance(&s.c, lift, Pos::new(0, 3000, 5500)), Some(1000));
    assert_eq!(s.b.distance(&s.c, low, Pos::new(3500, 100, 0)), Some(1000));
    assert_eq!(s.b.solid(lift), None);
    assert_eq!(s.b.port(&s.c, PortRef { entity: lift, port: 0 }), None);
    // Straight through the floors it doesn't go.
    let inner = [Pos::new(0, 1000, 3600), Pos::new(0, 6100, 3600)];
    assert_eq!(s.belt("lift_2", low, up, &inner), Err(Refusal::Blocked {}));

    let again = read(&s.c, &s.bytes()).unwrap();
    assert!(again.all().eq(s.b.all()));
    assert_eq!(s.b.remove(&s.c, lift), Some(cost));
    assert_eq!(s.b.removal(low), [low]);
    assert_eq!(s.b.remove(&s.c, lift), None);
    assert_eq!(s.b.removal(lift), []);
}

#[test]
fn belts_have_the_right_length_cost_and_ends() {
    let mut s = Site::new();
    let splitter = junction(&s.c, "splitter");
    let bench = machine(&s.c, "shaping_bench");
    let a = s.put(splitter.clone(), 0, 0, 0, 0);
    let b = s.put(bench.clone(), 0, 0, 20_000, 0);
    let out = |port| PortRef { entity: a, port };
    let into = s.port(b, PortKind::Belt, Flow::In);
    // Straight from the northern exit at z = 1 m to the entrance at 16.5 m.
    let straight = s.line("belt_1", out(2), into, &[]).unwrap();
    assert_eq!(straight.length_mm, 15_500);
    assert!(straight.cost.iter().all(|(_, n)| *n == 8));
    // Segments are rounded down one by one: root of 2 * 1000^2 is 1414.2.
    let bent = s.line("belt_1", out(2), into, &[Pos::new(1000, 1000, 2000)]).unwrap();
    assert_eq!(bent.length_mm, 1414 + 14_534);
    // Up at 65% is allowed, a little more is not.
    let hill = |y| s.line("belt_1", out(2), into, &[Pos::new(0, y, 8750)]).map(|_| ());
    assert_eq!(hill(1000 + 5037), Ok(()));
    assert_eq!(hill(1000 + 5038), Err(Refusal::TooSteep {}));
    // 50 m at most.
    let round = |x| s.line("belt_1", out(2), into, &[Pos::new(x, 1000, 8000)]).map(|p| p.length_mm);
    assert!(round(23_000).unwrap() > 47_000);
    assert_eq!(round(26_000), Err(Refusal::TooLong {}));
    // Wrong ends.
    let wrong = Err(Refusal::WrongPort {});
    assert_eq!(s.line("belt_1", into, out(2), &[]), wrong);
    assert_eq!(s.line("belt_1", out(0), into, &[]), wrong);
    assert_eq!(s.line("shaft_1", out(2), into, &[]), wrong);
    assert_eq!(s.line("pipe_1", out(2), into, &[]), wrong);
    assert_eq!(s.line("belt_1", out(9), into, &[]), wrong);
    assert_eq!(s.line("belt_1", out(2), s.port(b, PortKind::Shaft, Flow::In), &[]), wrong);
    // Nonsense.
    let nothing = PortRef { entity: EntityId(999), port: 0 };
    assert_eq!(s.line("belt_1", nothing, into, &[]), Err(Refusal::NoSuchThing {}));
    assert_eq!(s.line("belt_1", out(2), out(2), &[]), Err(Refusal::Invalid {}));
    assert_eq!(s.line("belt_1", out(2), into, &[Pos::new(0, 1000, 1000)]), Err(Refusal::Invalid {}));
    assert_eq!(s.line("belt_1", out(2), into, &[Pos::new(0, 0, 5000); 61]), Err(Refusal::Invalid {}));
    for v in [i32::MIN, i32::MAX] {
        for p in [Pos::new(v, 0, 0), Pos::new(0, v, 0), Pos::new(0, 0, v)] {
            assert_eq!(s.line("belt_1", out(2), into, &[p]), Err(Refusal::NotPossibleHere {}));
        }
    }
    for id in ["cart", "splitter"] {
        assert_eq!(s.line(id, out(2), into, &[]), Err(Refusal::NotPossibleHere {}));
    }
    // Something in the way, and the land.
    let low = [Pos::new(0, -501, 5000), Pos::new(0, -501, 12_000)];
    assert_eq!(s.line("belt_1", out(2), into, &low), Err(Refusal::Blocked {}));
    let c = s.put(splitter, 1500, 0, 8000, 0);
    assert_eq!(s.line("belt_1", out(2), into, &[]), Ok(straight), "1 m wide: it just touches");
    s.b.remove(&s.c, c);
    let near = junction(&s.c, "merger");
    s.put(near, 1499, 0, 8000, 0);
    assert_eq!(s.line("belt_1", out(2), into, &[]), Err(Refusal::Blocked {}));
}

/// Two splitters 20 m apart, the northern exit of the first towards the second.
fn two_splitters() -> (Site, PortRef, PortRef) {
    let mut s = Site::new();
    let splitter = junction(&s.c, "splitter");
    let a = s.put(splitter.clone(), 0, 0, 0, 0);
    let b = s.put(splitter, 0, 0, 20_000, 0);
    (s, PortRef { entity: a, port: 2 }, PortRef { entity: b, port: 0 })
}

#[test]
fn blocks_and_lines_keep_out_of_each_other() {
    let (mut s, from, to) = two_splitters();
    let bench = machine(&s.c, "shaping_bench");
    let belt = s.line("belt_1", from, to, &[]).unwrap();
    let belt = s.commit(belt);
    // The bench is 5 m wide, the belt 1 m wide and 0.4 m high around y = 1 m.
    let at = |s: &Site, x, y| s.plan(&bench, Pos::new(x, y, 10_000), 0).map(|_| ());
    assert_eq!(at(&s, 2999, 0), Err(Refusal::Blocked {}));
    assert_eq!(at(&s, 3000, 0), Ok(()), "touching is fine");
    assert_eq!(at(&s, 0, 1199), Err(Refusal::Blocked {}));
    assert_eq!(at(&s, 0, 1200), Ok(()), "above it");
    // The same after loading, and no longer once the belt is gone.
    s.b = read(&s.c, &s.bytes()).unwrap();
    assert_eq!(at(&s, 0, 0), Err(Refusal::Blocked {}));
    s.b.remove(&s.c, belt);
    assert_eq!(at(&s, 0, 0), Ok(()));
}

#[test]
fn no_line_passes_a_thin_wall_or_floor() {
    let (mut s, from, to) = two_splitters();
    let wall = structure(&s.c, "timber_wall"); // 4 m wide and high, 20 cm thick
                                               // At every depth, so that no gap between two looks can hide it; turned walls too.
    for z in 9_500..10_100 {
        let wall = s.plan(&wall, Pos::new(0, 0, z), 0).unwrap();
        let wall = s.commit(wall);
        assert_eq!(s.line("belt_1", from, to, &[]), Err(Refusal::Blocked {}), "{z}");
        let aslant = [Pos::new(-1500, 1000, 5000), Pos::new(1500, 1000, 15_000)];
        assert_eq!(s.line("belt_1", from, to, &aslant), Err(Refusal::Blocked {}), "{z}");
        s.b.remove(&s.c, wall);
    }
    s.put(wall, 5000, 0, 10_000, 1);
    let through = [Pos::new(3000, 1000, 10_000), Pos::new(7000, 1000, 10_000), Pos::new(7000, 1000, 15_000)];
    assert_eq!(s.line("belt_1", from, to, &through), Err(Refusal::Blocked {}));
    // Up through a floor of 20 cm, by belt and by shaft.
    let floor = structure(&s.c, "plank_floor");
    s.put(floor, 0, 2500, 10_000, 0);
    let up = [Pos::new(0, 1000, 7000), Pos::new(0, 4000, 13_000)];
    assert_eq!(s.line("belt_1", from, to, &up), Err(Refusal::Blocked {}));
    assert!(s.line("belt_1", from, to, &[]).is_ok(), "below it there is room");
}

#[test]
fn belts_go_through_doorways_but_not_through_door_frames() {
    let (mut s, from, to) = two_splitters();
    let door = structure(&s.c, "timber_door");
    s.put(door.clone(), 0, 0, 10_000, 0);
    let belt = s.line("belt_1", from, to, &[]).unwrap();
    s.commit(belt);
    let door = |s: &Site, x, z| s.plan(&door, Pos::new(x, 0, z), 0).map(|_| ());
    assert_eq!(door(&s, 0, 14_000), Ok(()), "a door around a belt");
    assert_eq!(door(&s, 101, 14_000), Err(Refusal::Blocked {}), "its frame would be in the belt");
    // Nothing else fits into a doorway, however small.
    let post = structure(&s.c, "timber_post");
    assert_eq!(s.plan(&post, Pos::new(0, 1500, 10_000), 0), Err(Refusal::Blocked {}));
}

#[test]
fn lines_do_not_run_back_through_their_own_ends() {
    let (s, from, to) = two_splitters();
    let line = |via: &[Pos]| s.line("belt_1", from, to, via).map(|_| ());
    // Out to the north, back through the splitter and around.
    let back =
        [Pos::new(0, 1000, 2000), Pos::new(0, 1000, -3000), Pos::new(4000, 1000, -3000), Pos::new(4000, 1000, 10_000)];
    assert_eq!(line(&back), Err(Refusal::Blocked {}));
    let into = [Pos::new(4000, 1000, 5000), Pos::new(4000, 1000, 24_000), Pos::new(0, 1000, 24_000)];
    assert_eq!(line(&into), Err(Refusal::Blocked {}), "through the back of the other one");
    let around = [Pos::new(0, 1000, 2000), Pos::new(4000, 1000, 2000), Pos::new(4000, 1000, 18_000)];
    assert_eq!(line(&around), Ok(()));
    // Close to the port it may turn and touch its own block.
    assert_eq!(line(&[Pos::new(1500, 1000, 1200), Pos::new(4000, 1000, 5000)]), Ok(()));
}

/// The three decisions of docs/decisions/building.md.
#[test]
fn things_stay_in_the_air() {
    let mut s = Site::new();
    let (bench, floor) = (machine(&s.c, "shaping_bench"), structure(&s.c, "plank_floor"));
    let low = s.put(bench.clone(), 0, 0, 0, 0);
    let plate = s.put(floor.clone(), 0, 5000, 0, 0);
    s.b.remove(&s.c, low).unwrap();
    assert_eq!(s.b.all().map(|(e, _)| e).collect::<Vec<_>>(), [plate]);
    // It still carries, also after loading, and gives back its cost.
    s.b = read(&s.c, &s.bytes()).unwrap();
    s.put(bench, 0, 5200, 0, 0);
    assert_eq!(s.b.remove(&s.c, plate), Some(s.plan(&floor, Pos::default(), 0).unwrap().cost));
}

#[test]
fn lines_may_cross_each_other() {
    let (mut s, from, to) = two_splitters();
    let first = s.line("belt_1", from, to, &[]).unwrap();
    s.commit(first);
    let splitter = junction(&s.c, "splitter");
    let west = s.put(splitter.clone(), -8000, 0, 10_000, 1);
    let east = s.put(splitter, 8000, 0, 10_000, 1);
    let across = s.line("belt_1", PortRef { entity: west, port: 2 }, PortRef { entity: east, port: 0 }, &[]);
    s.commit(across.unwrap());
    assert_eq!(s.b.all().count(), 6);
}

#[test]
fn removing_gives_todays_price() {
    let (mut s, from, to) = two_splitters();
    let plan = s.line("belt_1", from, to, &[]).unwrap();
    let (paid, belt) = (plan.cost.clone(), s.commit(plan));
    let wall = s.put(structure(&s.c, "timber_wall"), 9000, 0, 0, 0);
    let old = s.b.cost(&s.c, wall).unwrap();
    assert_eq!(s.b.cost(&s.c, belt), Some(paid.clone()));
    // A newer content makes everything dearer.
    s.c.transports.iter_mut().for_each(|t| t.build_cost.iter_mut().for_each(|(_, n)| *n += 1));
    s.c.structures.iter_mut().for_each(|t| t.build_cost.iter_mut().for_each(|(_, n)| *n *= 2));
    let pieces = 9; // 18 m, each started 2 m
    assert_eq!(s.b.cost(&s.c, belt), Some(paid.iter().map(|(i, n)| (*i, n + pieces)).collect()));
    for (entity, cost) in [(belt, s.b.cost(&s.c, belt)), (wall, Some(old.iter().map(|(i, n)| (*i, n * 2)).collect()))] {
        assert_eq!(s.b.remove(&s.c, entity), cost);
        assert_eq!(s.b.cost(&s.c, entity), None);
    }
}

/// Flat but for one place 2 m around.
struct Bump(i32, i32, i32);
impl Ground for Bump {
    fn height(&self, x: i32, z: i32) -> i32 {
        if (x - self.0).abs() <= 1000 && (z - self.1).abs() <= 1000 {
            self.2
        } else {
            0
        }
    }
    fn inside(&self, _: i32, _: i32) -> bool {
        true
    }
}

#[test]
fn the_land_under_the_whole_floor_counts() {
    let s = Site::new();
    let mill = machine(&s.c, "horse_mill"); // 10 x 10 m
    let on = |ground: &Bump| s.b.plan_block(&s.c, ground, &[], US, HERE, &mill, Pos::default(), 0).map(|_| ());
    for x in -4..=4 {
        for z in -4..=4 {
            assert_eq!(on(&Bump(x * 1000, z * 1000, 501)), Err(Refusal::TooSteep {}), "a hill at {x} {z}");
            assert_eq!(on(&Bump(x * 1000, z * 1000, -3001)), Err(Refusal::TooSteep {}), "a hole at {x} {z}");
        }
    }
    assert_eq!(on(&Bump(2500, 2500, 500)), Ok(()));
    assert_eq!(on(&Bump(6500, 0, 5000)), Ok(()), "beside it");
}

#[test]
fn bodies_meet_only_the_solid_parts() {
    let mut s = Site::new();
    let door = structure(&s.c, "timber_door");
    let person = |x, z| Box3::standing(Pos::new(x, 0, z), Pos::new(600, 1800, 600), 0);
    let plan = |body| s.b.plan_block(&s.c, &FLAT, &[body], US, HERE, &door, Pos::default(), 1).map(|_| ());
    assert_eq!(plan(person(0, 0)), Ok(()), "somebody in the doorway");
    assert_eq!(plan(person(0, 1000)), Err(Refusal::Blocked {}));
    // Stairs rise to the north, and turned once to the east.
    let stairs = structure(&s.c, "timber_stairs");
    s.put(stairs, 0, 0, 0, 1);
    let top =
        |x| boxes(&s.b, &Box3::standing(Pos::new(x, 0, 0), Pos::new(2, 9000, 2), 0)).iter().map(|b| b.high.y).max();
    for (i, x) in (-1750..2000).step_by(500).enumerate() {
        assert_eq!(top(x), Some((i as i32 + 1) * 500), "{x}");
    }
    assert_eq!(s.b.solid(EntityId(2)).unwrap().high, Pos::new(2000, 4000, 2000));
}

/// A pipe runs from an exit to an entrance, and to and from a cross either way.
#[test]
fn a_pipe_cross_joins_pipes_either_way() {
    let mut s = Site::new();
    let cross = junction(&s.c, "pipe_cross");
    let a = s.put(cross.clone(), 0, 0, 0, 0);
    let b = s.put(cross, 0, 0, 10_000, 0);
    let vat = s.put(machine(&s.c, "boiling_vat"), 0, 0, 30_000, 0);
    let port = |entity, port| PortRef { entity, port };
    let length = |s: &Site, from, to| s.line("pipe_1", from, to, &[]).map(|p| p.length_mm);
    assert_eq!(length(&s, port(a, 2), port(b, 0)), Ok(8000));
    assert_eq!(length(&s, port(b, 0), port(a, 2)), Ok(8000));
    let (into, out) = (s.port(vat, PortKind::Pipe, Flow::In), s.port(vat, PortKind::Pipe, Flow::Out));
    let wrong = Some(Refusal::WrongPort {});
    assert_ne!(length(&s, port(b, 2), into).err(), wrong);
    assert_eq!(length(&s, into, port(b, 2)).err(), wrong);
    assert_ne!(length(&s, out, port(b, 2)).err(), wrong);
    assert_eq!(length(&s, port(b, 2), out).err(), wrong);
    assert_eq!(s.line("belt_1", port(a, 2), port(b, 0), &[]).err(), wrong);
}

/// The walls stand on the edges of a square of 4 m, as thick as they are.
#[test]
fn walls_meet_at_corners() {
    let mut s = Site::new();
    let [wall, door, bench] = [structure(&s.c, "timber_wall"), structure(&s.c, "timber_door"), machine(&s.c, "chest")];
    s.put(wall.clone(), 0, 0, 2000, 0);
    s.put(wall.clone(), 2000, 0, 0, 1);
    s.put(door.clone(), 0, 0, -2000, 0);
    s.put(door.clone(), -2000, 0, 0, 1);
    let may = |kind: &BuildKind, x, z, turn| s.plan(kind, Pos::new(x, 0, z), turn).map(|_| ());
    let no = Err(Refusal::Blocked {});
    // Another room beside it, and a wall that ends in the middle of one.
    assert_eq!((may(&wall, 4000, 2000, 0), may(&wall, 0, 4000, 1)), (Ok(()), Ok(())));
    // Deeper than half the thickness (20 cm), crosswise, or twice the same: no.
    assert_eq!(
        (may(&wall, 0, 3999, 1), may(&wall, 0, 2000, 1), may(&wall, 0, 2000, 0)),
        (no.clone(), no.clone(), no.clone())
    );
    // A gable stands on the edge of a roof, and a roof fits in after its gable.
    for (roof, gable) in [("shingle_roof", "timber_gable_half"), ("tile_ridge", "stone_gable")] {
        let mut s = Site::new();
        let (roof, gable) = (structure(&s.c, roof), structure(&s.c, gable));
        s.put(gable.clone(), 2000, 0, 0, 1);
        s.put(roof, 0, 0, 0, 0);
        s.put(gable.clone(), -2000, 0, 0, 1);
        assert_eq!(s.plan(&gable, Pos::new(-1899, 0, 0), 1).map(|_| ()), Err(Refusal::Blocked {}));
    }
    // Nothing stands in a doorway, whichever comes first, and no post inside a thick wall.
    let [post, thick] = [structure(&s.c, "timber_post"), structure(&s.c, "bastion_wall")];
    assert_eq!(may(&post, 0, -2200, 0), no);
    assert_eq!(may(&post, 0, -2500, 0), Ok(()), "before it");
    let mut t = Site::new();
    t.put(post.clone(), 0, 0, 200, 0);
    t.put(thick, 20_000, 0, 0, 0);
    let on = |kind: &BuildKind, x, z| t.plan(kind, Pos::new(x, 0, z), 0).map(|_| ());
    assert_eq!((on(&door, 0, 0), on(&door, 0, 500)), (no.clone(), no.clone()));
    assert_eq!(
        (on(&post, 20_000, 0), on(&post, 20_000, 1000), on(&post, 20_000, 799)),
        (no.clone(), Ok(()), no.clone())
    );
    // What is not a wall touches at most.
    let half = s.c.machine(s.c.find_machine("chest").unwrap()).unwrap().size.x / 2;
    assert_eq!((may(&bench, 1900 - half, 0, 0), may(&bench, 1901 - half, 0, 0)), (Ok(()), no));
}

/// The written form is kept in pieces. A copy keeps none, so it writes everything anew.
#[test]
fn what_is_written_follows_every_change() {
    let mut s = Site::new();
    let (chest, door) = (machine(&s.c, "chest"), structure(&s.c, "timber_door"));
    let same = |s: &Site| {
        let mut anew = vec![];
        s.b.clone().write(&mut anew);
        assert_eq!(s.bytes(), anew);
    };
    same(&s);
    let mut standing = vec![];
    for i in 0..12 {
        // Some in each of several pieces, and some at their edges.
        s.next = [1, 1022, 5000, u32::MAX - 20][i / 3].max(s.next);
        let kind = if i % 3 == 1 { door.clone() } else { chest.clone() };
        standing.push(s.put(kind, 4000 * i as i32, 0, 0, 0));
        same(&s);
    }
    for (i, entity) in standing.iter().enumerate() {
        if i % 3 == 1 {
            assert!(s.b.set_door(*entity, true));
            same(&s);
        }
    }
    for entity in standing {
        s.b.remove(&s.c, entity).unwrap();
        same(&s);
    }
}

#[test]
fn doors_open_and_shut() {
    let mut s = Site::new();
    let (door, wall) = (structure(&s.c, "timber_door"), structure(&s.c, "timber_wall"));
    let (door, wall) = (s.put(door, 0, 0, 0, 1), s.put(wall, 0, 0, 9000, 0));
    let person = |x, z| Box3::standing(Pos::new(x, 0, z), Pos::new(600, 1800, 600), 0);
    let middle = person(0, 0);
    let old = s.bytes();
    assert_eq!((s.b.shut(door), s.b.shut(wall), s.b.shut(EntityId(99))), (Some(false), None, None));
    assert_eq!(s.b.may_set_door(EntityId(99), true, &[]), Err(Refusal::NoSuchThing {}));
    assert_eq!(s.b.may_set_door(wall, true, &[]), Err(Refusal::NotPossibleHere {}));
    // The leaf is 10 cm thick, turned with the door. Touching it is not being in it.
    for (x, z, free) in [(0, 0, false), (349, 0, false), (350, 0, true), (-350, 0, true), (0, 300, false)] {
        let may = s.b.may_set_door(door, true, &[person(9000, 0), person(x, z)]);
        assert_eq!(may, if free { Ok(true) } else { Err(Refusal::Blocked {}) }, "{x} {z}");
    }
    assert_eq!(s.b.may_set_door(door, false, &[middle]), Ok(false), "it is open already");
    assert!(boxes(&s.b, &middle).is_empty());

    assert!(s.b.set_door(door, true) && !s.b.set_door(door, true) && !s.b.set_door(wall, true));
    assert_eq!(boxes(&s.b, &middle), [Box3 { low: Pos::new(-50, 0, -600), high: Pos::new(50, 2500, 600) }]);
    assert_eq!((s.b.may_set_door(door, true, &[]), s.b.may_set_door(door, false, &[])), (Ok(false), Ok(true)));
    let shut = s.bytes();
    s.b = read(&s.c, &shut).unwrap();
    assert_eq!((s.b.shut(door), s.bytes()), (Some(true), shut));
    assert_eq!(boxes(&s.b, &middle).len(), 1);
    // Opened again it is saved exactly as doors were before they could move.
    s.b.set_door(door, false);
    assert!(boxes(&s.b, &middle).is_empty() && s.bytes() == old);
}

#[test]
fn a_door_does_not_shut_on_a_belt() {
    let (mut s, from, to) = two_splitters();
    let kind = structure(&s.c, "timber_door");
    let door = s.put(kind, 0, 0, 10_000, 0);
    let belt = s.line("belt_1", from, to, &[]).unwrap();
    let belt = s.commit(belt);
    assert_eq!(s.b.may_set_door(door, true, &[]), Err(Refusal::Blocked {}));
    s.b.remove(&s.c, belt).unwrap();
    assert_eq!(s.b.may_set_door(door, true, &[]), Ok(true));
    // And no belt goes through a shut one.
    s.b.set_door(door, true);
    assert_eq!(s.line("belt_1", from, to, &[]).map(|_| ()), Err(Refusal::Blocked {}));
}

#[test]
fn lines_stay_in_one_site_and_team() {
    let mut s = Site::new();
    let kind = junction(&s.c, "gearbox_1");
    let mut put = |team, site, x| {
        let pos = Pos::new(x, 0, 0);
        let plan = s.b.plan_block(&s.c, &FLAT, &[], team, site, &kind, pos, 0).unwrap();
        s.commit(plan)
    };
    let mine = put(US, HERE, 0);
    let there = put(US, SiteId(1), 10_000);
    let theirs = put(TeamId(2), HERE, -10_000);
    let next = put(US, HERE, 100_000);
    let port = |entity, port| PortRef { entity, port };
    assert_eq!(s.line("shaft_1", port(mine, 3), port(there, 1), &[]), Err(Refusal::AcrossSites {}));
    assert_eq!(s.line("shaft_1", port(mine, 1), port(theirs, 3), &[]), Err(Refusal::NotYours {}));
    // Shafts have no longest length in the content. They go around what is in the way.
    let round = [Pos::new(2000, 1000, 3000), Pos::new(98_000, 1000, 3000)];
    assert_eq!(s.line("shaft_1", port(mine, 3), port(next, 1), &[]), Err(Refusal::Blocked {}));
    let shaft = s.line("shaft_1", port(mine, 3), port(next, 1), &round).unwrap();
    assert_eq!(shaft.length_mm, 96_000 + 2 * 3162);
    assert_eq!(shaft.cost[0].1, 2 * 26, "2 planks for every started 4 m");
}

/// The points a player would choose: a metre straight out of each port.
fn way(s: &Site, from: PortRef, to: PortRef) -> Vec<Pos> {
    let ahead = |p| s.b.port(&s.c, p).map(|p| p.pos.plus(Pos::new(p.out.x * 1000, 0, p.out.z * 1000)));
    [from, to].into_iter().filter_map(ahead).collect()
}

fn random_kind(c: &Content, rng: &mut Rng) -> BuildKind {
    let all = ["splitter", "merger", "gearbox_1", "pipe_cross"];
    match rng.below(4) {
        0 => {
            // Newer machines are left out: one more would change this draw.
            let machines: Vec<usize> = (0..c.machines.len())
                .filter(|i| !["stock_pen", "stud_fold"].contains(&c.machines[*i].id.as_str()))
                .collect();
            BuildKind::Machine { id: ff_content::MachineId(machines[rng.below(machines.len() as u64) as usize] as u16) }
        }
        1 => junction(c, all[rng.below(4) as usize]),
        _ => BuildKind::Structure { id: ff_content::StructureId(rng.below(c.structures.len() as u64) as u16) },
    }
}

/// Fills a place with blocks and lines, taking some away again.
fn random_site(seed: u64, tries: u32) -> Site {
    let mut s = Site::new();
    let mut rng = Rng::new(seed, "random site");
    let ground = Slope(8);
    let mut last = EntityId(0);
    for i in 0..tries {
        let kind = random_kind(&s.c, &mut rng);
        let mut mm = |n: u64| (rng.below(n) as i32 - n as i32 / 2) * 500;
        let (x, z) = (mm(160), mm(160));
        let mut pos = Pos::new(x, ground.height(x, z) + 1000 + mm(4), z);
        if let Some(b) = s.b.solid(last).filter(|_| i % 3 == 0) {
            pos = Pos::new(b.low.x + mm(4), b.high.y, b.low.z);
        }
        let turn = rng.below(4) as u8;
        if let Ok(plan) = s.b.plan_block(&s.c, &ground, &[], US, HERE, &kind, pos, turn) {
            last = s.commit(plan);
            if i % 2 == 0 && s.b.may_set_door(last, true, &[]) == Ok(true) {
                s.b.set_door(last, true);
            }
        }
        let newest = u64::from(s.next);
        let any = |rng: &mut Rng| PortRef { entity: EntityId(rng.below(newest) as u32 + 1), port: rng.below(4) as u8 };
        for _ in 0..300 {
            // The clutch and what gives signals are left out: they are no lines, and more would change this draw.
            let drawn = |i: &usize| s.c.transports[*i].id != "clutch" && !s.c.transports[*i].kind.is_signal();
            let lines: Vec<usize> = (0..s.c.transports.len()).filter(drawn).collect();
            let kind = ff_content::TransportId(lines[rng.below(lines.len() as u64) as usize] as u16);
            let (from, to) = (any(&mut rng), any(&mut rng));
            if let Ok(plan) = s.b.plan_line(&s.c, &ground, US, kind, from, to, &way(&s, from, to)) {
                s.commit(plan);
            }
        }
        if i % 17 == 0 {
            for e in s.b.removal(EntityId(rng.below(u64::from(s.next)) as u32)) {
                assert!(s.b.remove(&s.c, e).is_some());
            }
        }
    }
    s
}

fn is_structure(shape: &Shape) -> bool {
    matches!(shape, Shape::Block { kind: BuildKind::Structure { .. }, .. })
}

#[test]
fn random_building_never_overlaps_and_the_grid_misses_nothing() {
    let s = random_site(5, 3000);
    let blocks: Vec<(Box3, bool)> =
        s.b.all().filter_map(|(e, b)| Some((s.b.solid(e)?, is_structure(&b.shape)))).collect();
    let solid: Vec<Box3> = blocks.iter().map(|(b, _)| *b).collect();
    let lines = s.b.all().filter(|(_, b)| matches!(b.shape, Shape::Line { .. })).count();
    assert!(solid.len() > 250 && lines > 20, "{} blocks, {lines} lines", solid.len());
    // Only structures reach into each other, and no deeper than half of the thickest wall.
    let deep = |a: &Box3, b: &Box3| {
        (a.high.x.min(b.high.x) - a.low.x.max(b.low.x)).min(a.high.z.min(b.high.z) - a.low.z.max(b.low.z))
    };
    for (i, (a, structure)) in blocks.iter().enumerate() {
        let fine = |(b, other): &(Box3, bool)| !a.overlaps(b) || (*structure && *other && deep(a, b) <= 1000);
        assert!(blocks[..i].iter().all(fine), "{a:?}");
    }
    // No line goes through anything solid, whichever of the two came first. Through a doorway
    // or under a roof it may.
    // Blocks don't overlap, so what is in the space of one are its own parts.
    let parts: Vec<(Box3, Vec<Box3>)> = solid.iter().map(|whole| (*whole, boxes(&s.b, whole))).collect();
    for (line, built) in s.b.all() {
        let Shape::Line { from, to, points, .. } = &built.shape else { continue };
        let ends = [from, to].map(|p| s.b.solid(p.entity).unwrap());
        for part in parts.iter().filter(|(whole, _)| !ends.contains(whole)).flat_map(|(_, parts)| parts) {
            assert!(!goes_through(points, part), "{line:?} {part:?}");
        }
    }
    let mut rng = Rng::new(6, "areas");
    let again = read(&s.c, &s.bytes()).unwrap();
    let parts = boxes(&s.b, &EVERYWHERE);
    for _ in 0..3000 {
        let mut p = || (rng.below(100_000) as i32 - 50_000) / [1, 1, 4][rng.below(3) as usize];
        let (a, b) = (Pos::new(p(), p() / 4, p()), Pos::new(p(), p() / 4, p()));
        let area = Box3 {
            low: Pos::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)),
            high: Pos::new(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)),
        };
        // `parts` is in the order of the ids, so this checks order and "once each" too.
        let slow: Vec<Box3> = parts.iter().filter(|b| b.overlaps(&area)).copied().collect();
        assert_eq!(boxes(&s.b, &area), slow);
        assert_eq!(boxes(&again, &area), slow);
    }
    assert!(parts.len() > solid.len(), "stairs and doors have several parts");
}

#[test]
fn what_is_paid_comes_back_exactly() {
    let mut s = Site::new();
    let mut rng = Rng::new(8, "cost");
    let mut paid = vec![];
    for _ in 0..400 {
        let kind = random_kind(&s.c, &mut rng);
        let pos = Pos::new(rng.below(300_000) as i32 - 150_000, 0, rng.below(300_000) as i32 - 150_000);
        if let Ok(plan) = s.plan(&kind, pos, 0) {
            let cost = plan.cost.clone();
            paid.push((s.commit(plan), cost));
        }
    }
    assert!(paid.len() > 100);
    for (e, cost) in paid {
        assert_eq!(s.b.remove(&s.c, e), Some(cost));
    }
    assert_eq!(s.bytes(), [0]);
    assert!(boxes(&s.b, &EVERYWHERE).is_empty());
}

/// Asking by area finds what going through everything finds, also after things went.
#[test]
fn around_a_place_nothing_is_missing() {
    let mut s = random_site(4, 400);
    let mut rng = Rng::new(8, "places");
    let mut found = 0;
    for round in 0..300 {
        if round % 3 == 0 {
            let all: Vec<EntityId> = s.b.all().map(|(e, _)| e).collect();
            s.b.remove(&s.c, all[rng.below(all.len() as u64) as usize]);
        }
        let mut any = |wide: u64| rng.below(2 * wide) as i32 - wide as i32;
        let (from, reach) = (Pos::new(any(90_000), any(30_000), any(90_000)), any(40_000).unsigned_abs().into());
        let mut near = std::collections::BTreeSet::<EntityId>::new();
        for patch in s.b.around(from, reach) {
            assert!(!patch.things.is_empty() && patch.space.distance(from) <= patch.farthest(from));
            near.extend(&patch.things);
        }
        for (e, _) in s.b.all() {
            let far = s.b.distance(&s.c, e, from).unwrap();
            assert!(far > reach || near.contains(&e), "{e:?} is {far} mm away");
            found += u32::from(far <= reach);
            // Its nearest point lies in one of its patches, so one of them is as near.
            let patches = s.b.around(from, 300_000).filter(|p| p.things.contains(&e));
            assert!(patches.map(|p| p.space.distance(from)).min().unwrap() <= far);
        }
    }
    assert!(found > 1000, "{found}");
}

/// Does everything one can do with buildings from an unknown source.
fn use_it(c: &Content, mut b: Building) {
    let area = Box3::standing(Pos::new(0, 0, 0), Pos::new(50_000, 50_000, 50_000), 0);
    boxes(&b, &area);
    let ids: Vec<EntityId> = b.all().map(|(e, _)| e).collect();
    let end = PortRef { entity: ids.first().copied().unwrap_or_default(), port: 1 };
    for &entity in &ids {
        for port in [0, 1, 255] {
            b.port(c, PortRef { entity, port });
        }
        b.distance(c, entity, Pos::new(i32::MAX, i32::MIN, 0)).unwrap();
        if let Ok(moves) = b.may_set_door(entity, true, &[]) {
            assert_eq!(b.set_door(entity, true), moves);
        }
        for kind in ["belt_1", "lift_1", "shaft_1"].map(|k| c.find_transport(k).unwrap()) {
            let _ = b.plan_line(c, &FLAT, US, kind, end, PortRef { entity, port: 0 }, &[]);
        }
    }
    let _ = b.plan_block(c, &FLAT, &[], US, HERE, &machine(c, "hearth"), Pos::new(0, 0, 0), 0);
    for e in ids {
        assert!(b.removal(e).len() <= 1 + b.all().count());
        b.remove(c, e).unwrap();
    }
}

#[test]
fn damaged_bytes_never_panic() {
    let s = random_site(11, 90);
    let whole = s.bytes();
    assert!(s.b.all().any(|(_, b)| matches!(b.shape, Shape::Line { .. })));
    assert!(s.b.all().any(|(e, _)| s.b.shut(e) == Some(true)));
    for n in 0..whole.len() {
        assert!(read(&s.c, &whole[..n]).is_err());
    }
    let mut rng = Rng::new(3, "damage");
    let (mut good, mut bad) = (0, 0);
    for _ in 0..8000 {
        let mut bytes = whole.clone();
        for _ in 0..1 + rng.below(3) {
            let at = rng.below(bytes.len() as u64) as usize;
            bytes[at] = rng.next_u64() as u8;
        }
        match read(&s.c, &bytes) {
            Ok(b) => {
                let mut out = vec![];
                b.write(&mut out);
                assert_eq!(out, bytes);
                use_it(&s.c, b);
                good += 1;
            }
            Err(_) => bad += 1,
        }
    }
    assert!(good > 100 && bad > 100, "{good} {bad}");
    for _ in 0..100_000 {
        let bytes: Vec<u8> = (0..rng.below(40)).map(|_| [0, 1, 1, 2, 3, 9, 200, 255][rng.below(8) as usize]).collect();
        if let Ok(b) = read(&s.c, &bytes) {
            use_it(&s.c, b);
        }
    }
}

/// A ladder is solid like any piece, and the walk hears that it is one.
#[test]
fn a_ladder_is_named_as_one() {
    let mut s = Site::new();
    let ladder = structure(&s.c, "timber_ladder");
    let wall = structure(&s.c, "timber_wall");
    s.put(wall, 0, 0, 0, 0);
    let entity = s.put(ladder, 0, 0, -200, 0);
    let all = Box3 { low: Pos::new(-10_000, 0, -10_000), high: Pos::new(10_000, 10_000, 10_000) };
    let mut found = vec![];
    ff_api::Solids::ladders(&s.b, &all, &mut |b| found.push(*b));
    assert_eq!(found, [s.b.solid(entity).unwrap()]);
}

#[test]
fn floors_reach_out_from_floors_and_belts_pass_through_openings() {
    let mut s = Site::new();
    let (floor, post) = (structure(&s.c, "plank_floor"), structure(&s.c, "timber_post"));
    s.put(post, 0, 0, 0, 0);
    s.put(floor.clone(), 0, 4000, 0, 0);
    // Beside it, again and again, with nothing under it. A corner or a gap holds nothing.
    let at = |s: &Site, x, y, z| s.plan(&floor, Pos::new(x, y, z), 0).map(|_| ());
    assert_eq!(at(&s, 4000, 4000, 4000), Err(Refusal::NotPossibleHere {}));
    assert_eq!(at(&s, 4500, 4000, 0), Err(Refusal::NotPossibleHere {}));
    assert_eq!(at(&s, 4000, 4500, 0), Err(Refusal::NotPossibleHere {}));
    s.put(floor.clone(), 4000, 4000, 0, 0);
    assert_eq!(at(&s, 8000, 4000, 1000), Ok(()));
    // Only floors reach out.
    let wall = structure(&s.c, "timber_wall");
    assert_eq!(s.plan(&wall, Pos::new(8000, 4000, 0), 0), Err(Refusal::NotPossibleHere {}));

    // A belt passes a wall only where an opening was made for it.
    let (chest, open) = (junction(&s.c, "splitter"), structure(&s.c, "timber_belt_wall"));
    let through = |wall: &BuildKind| {
        let mut s = Site::new();
        let from = s.put(chest.clone(), 0, 0, -6000, 0);
        let to = s.put(chest.clone(), -1000, 0, 6000, 0);
        // The way out of the first lies a metre to the side of its middle.
        s.put(wall.clone(), -1000, 0, 0, 0);
        s.belt("belt_1", from, to, &[]).map(|_| ())
    };
    assert_eq!(through(&wall), Err(Refusal::Blocked {}));
    assert_eq!(through(&open), Ok(()));
}

#[test]
fn the_squares_of_a_team_are_what_a_walk_through_everything_finds() {
    let mut s = random_site(8, 1500);
    let walk = |b: &Building| {
        let square = |v: i32| v.div_euclid(ff_building::MARK_M * 1000) as i16;
        let mut all = std::collections::BTreeSet::new();
        for (_, built) in b.all().filter(|(_, built)| built.team == US) {
            match &built.shape {
                Shape::Block { pos, .. } => drop(all.insert((square(pos.x), square(pos.z)))),
                Shape::Line { points, .. } => all.extend(points.iter().map(|p| (square(p.x), square(p.z)))),
            }
        }
        all.into_iter().collect::<Vec<_>>()
    };
    let marks = |b: &Building| b.marks(US).collect::<Vec<_>>();
    assert!(marks(&s.b).len() > 20);
    assert_eq!(marks(&s.b), walk(&s.b));
    assert_eq!(marks(&read(&s.c, &s.bytes()).unwrap()), walk(&s.b));
    let things: Vec<EntityId> = s.b.all().map(|(e, _)| e).collect();
    for (i, e) in things.into_iter().enumerate() {
        for e in s.b.removal(e) {
            s.b.remove(&s.c, e);
        }
        if i % 50 == 0 {
            assert_eq!(marks(&s.b), walk(&s.b));
        }
    }
    assert_eq!(marks(&s.b), []);
}

#[test]
fn feet_go_where_the_land_falls_away() {
    let mut s = Site::new();
    let bench = machine(&s.c, "shaping_bench");
    let feet = |s: &Site, ground: &dyn Ground, kind: &BuildKind, y| s.b.feet(&s.c, ground, kind, Pos::new(0, y, 0), 0);
    assert_eq!(feet(&s, &FLAT, &bench, 0), [], "level land needs none");
    assert_eq!(feet(&s, &FLAT, &bench, 39), []);
    // On a slope of 20%, upon its highest corner: none there, and the longer the lower the land lies.
    let slope = Slope(20);
    let found = feet(&s, &slope, &bench, 500);
    assert!(found.iter().all(|f| f.at.y + f.high_mm == 500 && f.at.y == slope.height(f.at.x, f.at.z)), "{found:?}");
    assert!(found.iter().map(|f| f.high_mm).max() == Some(950) && found.len() >= 4, "{found:?}");
    assert!(s.b.plan_block(&s.c, &slope, &[], US, HERE, &bench, Pos::new(0, 500, 0), 0).is_ok());
    // A floor in place of the land carries it, and what rests on walls gets no posts through the room.
    let path = structure(&s.c, "gravel_path"); // 4 x 0.1 x 4 m
    for (x, z) in [(-2000, -2000), (2000, -2000), (-2000, 2000), (2000, 2000)] {
        s.put(path.clone(), x, 0, z, 0);
    }
    assert_eq!(feet(&s, &FLAT, &bench, 100), []);
    assert!(feet(&s, &FLAT, &bench, 600).iter().all(|f| f.high_mm == 500 && f.at.y == 100));
    assert_eq!(feet(&s, &FLAT, &structure(&s.c, "plank_floor"), 3000), [], "a storey");
    // A machine under the floor above it is no matter: the feet stand on the floor.
    let mut s = Site::new();
    s.put(bench.clone(), 0, 0, 0, 0);
    let top = s.b.solid(EntityId(2)).unwrap().high.y;
    for (x, z) in [(-2000, -2000), (2000, -2000), (-2000, 2000), (2000, 2000)] {
        s.put(path.clone(), x, top, z, 0);
    }
    let found = feet(&s, &FLAT, &bench, top + 600);
    assert!(found.len() >= 4 && found.iter().all(|f| f.at.y == top + 100), "{found:?}");
}

#[test]
fn the_worst_place_says_why_it_is_too_steep() {
    let s = Site::new();
    let bench = machine(&s.c, "shaping_bench");
    let steep = |slope, y| s.b.steep(&s.c, &Slope(slope), &bench, Pos::new(0, y, 0), 0);
    assert_eq!(steep(20, 0), None);
    let high = steep(40, 0).unwrap();
    assert_eq!((high.at.x, high.at.y, high.rises_mm, high.most_mm), (2500, 1000, 1000, 500));
    let low = steep(100, 2500).unwrap();
    assert_eq!((low.at.x, low.rises_mm, low.most_mm), (-2500, -5000, -3000));
}

fn walked(b: &Building, area: &Box3) -> Vec<Box3> {
    let mut found = vec![];
    b.walking(area, &mut |s| found.push(*s));
    found
}

/// A body is stopped only where the model is; the room it takes for building stays whole.
#[test]
fn a_body_passes_the_open_corner_of_a_machine() {
    let mut s = Site::new();
    // 5 by 7 m, with open corners.
    let bench = machine(&s.c, "shaping_bench");
    let entity = s.put(bench.clone(), 2500, 0, 3500, 0);
    let small = |x, z| Box3 { low: Pos::new(x - 10, 100, z - 10), high: Pos::new(x + 10, 120, z + 10) };
    // The middle stops, the corner to the south-east doesn't.
    assert!(!walked(&s.b, &small(2500, 3500)).is_empty());
    assert!(walked(&s.b, &small(4500, 500)).is_empty());
    assert!(s.b.solid(entity).unwrap().overlaps(&small(4500, 500)));
    // Only walking gets in there; a shot does not.
    assert!(!boxes(&s.b, &small(4500, 500)).is_empty());
    // Turned half round the open corner is on the other side.
    let turned = s.put(bench, 12_500, 0, 3500, 2);
    assert!(walked(&s.b, &small(10_500, 6500)).is_empty() && s.b.solid(turned).is_some());
}
