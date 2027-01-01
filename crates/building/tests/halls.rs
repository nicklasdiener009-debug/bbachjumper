//! What walls and a roof around machines make of them. docs/plan/HALLS.md.

use ff_api::{BuildKind, EntityId, Ground, SiteId, TeamId};
use ff_base::{Pos, Reader};
use ff_building::{Building, HallView};
use ff_content::{Content, Guild, Hall};
use std::path::Path;

struct Flat;
impl Ground for Flat {
    fn height(&self, _: i32, _: i32) -> i32 {
        0
    }
    fn inside(&self, _: i32, _: i32) -> bool {
        true
    }
}

const SQUARE: i32 = 4000;

struct Yard {
    c: Content,
    b: Building,
    next: u32,
    /// Everything is built with this many quarter turns around the middle.
    turn: u8,
}

impl Yard {
    fn new() -> Self {
        let c = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
        Self { c, b: Building::new(), next: 0, turn: 0 }
    }

    fn put(&mut self, kind: BuildKind, at: (i32, i32, i32), turn: u8) -> EntityId {
        let pos = Pos::new(at.0, at.1, at.2).quarter_turns(self.turn);
        let turn = (turn + self.turn) % 4;
        let plan = self.b.plan_block(&self.c, &Flat, &[], TeamId(1), SiteId(0), &kind, pos, turn);
        self.next += 1;
        self.b.commit(EntityId(self.next), plan.unwrap_or_else(|e| panic!("{kind:?} at {at:?}: {e:?}")));
        EntityId(self.next)
    }

    fn piece(&mut self, id: &str, at: (i32, i32, i32), turn: u8) -> EntityId {
        self.put(BuildKind::Structure { id: self.c.find_structure(id).unwrap() }, at, turn)
    }

    fn machine(&mut self, id: &str, at: (i32, i32, i32)) -> EntityId {
        self.put(BuildKind::Machine { id: self.c.find_machine(id).unwrap() }, at, 0)
    }

    /// Walls around so many squares from the middle of the world on: those along z first (west, east), then along x.
    fn walls(&mut self, wide: i32, long: i32, y: i32, of: &dyn Fn(usize) -> &'static str) -> Vec<EntityId> {
        let along = |n: i32| (0..n).map(|i| i * SQUARE + SQUARE / 2);
        let sides = along(long).flat_map(|z| [((0, y, z), 1), ((wide * SQUARE, y, z), 1)]);
        let ends = along(wide).flat_map(|x| [((x, y, 0), 0), ((x, y, long * SQUARE), 0)]);
        let all: Vec<_> = sides.chain(ends).collect();
        all.into_iter().enumerate().map(|(n, (at, turn))| self.piece(of(n), at, turn)).collect()
    }

    /// Walls of two storeys and a flat roof on them.
    fn shed(&mut self, wide: i32, long: i32, wall: &'static str, roof: &str) -> (Vec<EntityId>, Vec<EntityId>) {
        let mut walls = self.walls(wide, long, 0, &|_| wall);
        walls.extend(self.walls(wide, long, 4000, &|_| wall));
        (walls, self.cover(wide, long, 8000, roof))
    }

    fn cover(&mut self, wide: i32, long: i32, y: i32, id: &str) -> Vec<EntityId> {
        let at = |i: i32| i * SQUARE + SQUARE / 2;
        let all: Vec<_> = (0..long).flat_map(|k| (0..wide).map(move |i| (at(i), y, at(k)))).collect();
        all.into_iter().map(|p| self.piece(id, p, 0)).collect()
    }

    fn hall(&self, e: EntityId) -> HallView {
        self.b.hall(&self.c, e).unwrap()
    }
}

/// Four by three squares, all of one wall, with a flat roof and a bench in it.
fn shed(wall: &'static str, roof: &str) -> (Yard, EntityId, Vec<EntityId>, Vec<EntityId>) {
    let mut y = Yard::new();
    let (walls, roof) = y.shed(4, 3, wall, roof);
    let bench = y.machine("shaping_bench", (4000, 0, 6000));
    (y, bench, walls, roof)
}

#[test]
fn what_the_walls_are_made_of_says_what_it_is_like_inside() {
    let of = |wall, roof| {
        let (y, bench, ..) = shed(wall, roof);
        let v = y.hall(bench);
        assert_eq!((v.gap, v.walls.len(), v.machines), (None, 28, vec![bench]), "{wall}");
        // half a square less on each side: that is the wall
        assert_eq!(v.floor.len(), 30 * 22, "{wall}");
        (v.shares, v.hall.steps())
    };
    assert_eq!(of("timber_wall", "plank_floor"), ([0, 5, 55], [0, 0, 2]));
    assert_eq!(of("linen_window", "plank_floor"), ([44, 4, 29], [3, 0, 1]));
    assert_eq!(of("slatted_wall", "plank_floor"), ([7, 55, 18], [0, 3, 0]));
    assert_eq!(of("filled_wall", "stone_floor"), ([0, 0, 94], [0, 0, 4]));
}

#[test]
fn a_gap_is_found_and_a_door_is_none() {
    let (mut y, bench, walls, roof) = shed("timber_wall", "plank_floor");
    let whole = y.hall(bench);
    // the second is the first wall along the east side; the others stand on the first ones
    y.b.remove(&y.c, walls[1]).unwrap();
    let v = y.hall(bench);
    let gap = v.gap.unwrap();
    assert_eq!((v.hall, v.shares, v.walls.len()), (Hall::default(), [0; 3], 13));
    assert!((16_000..17_000).contains(&gap.x) && (0..4000).contains(&gap.z) && gap.y == 1200, "{gap:?}");
    let ends = (Pos::new(16_000, 0, 0), Pos::new(16_000, 0, 4000));
    assert_eq!(v.openings(), [ends]);
    let door = y.piece("timber_door", (16_000, 0, 2000), 1);
    let v = y.hall(bench);
    assert_eq!((v.gap, v.hall), (None, whole.hall));
    // open or shut is the same: nobody has to run back to the door
    for shut in [true, false] {
        assert!(y.b.set_door(door, shut) && y.hall(bench) == v);
    }
    // what raiders broke through lets the wind in, on the second storey too
    for wall in [walls[4], walls[14 + 4]] {
        y.b.set_broken(wall, true);
        assert_eq!(y.hall(bench).gap.unwrap().y, if wall == walls[4] { 1200 } else { 5200 });
        y.b.set_broken(wall, false);
        assert_eq!(y.hall(bench), v);
    }
    // one of twelve squares of the roof may be open, two may not
    y.b.remove(&y.c, roof[11]).unwrap();
    let open = y.hall(bench);
    assert_eq!((open.gap, open.hall), (None, v.hall));
    assert!(open.shares[2] < v.shares[2]);
    y.b.remove(&y.c, roof[3]).unwrap();
    let v = y.hall(bench);
    assert!((12_000..16_000).contains(&v.gap.unwrap().x), "{v:?}");
    // the walls are closed, so it is known what they will give
    assert!(v.hall.is_none() && v.promises == open.hall && v.roof_pct == 85 && v.walls.len() == 28, "{v:?}");
    // what lies under the open sky is told square by square
    let (floor, bare) = (v.floor.len(), v.bare.len());
    assert_eq!(((floor - bare) * 100 / floor, v.openings()), (85, vec![]));
    assert!(v.bare.iter().all(|(x, _)| (24..32).contains(x)), "{:?}", v.bare);
    // somebody who stands in the room sees the same, and the part of the gap that is nearest
    let mut seen = y.b.hall_at(&y.c, Pos::new(14_000, 0, 6000));
    assert!((12_000..16_000).contains(&seen.gap.unwrap().x));
    seen.gap = v.gap;
    assert_eq!(seen, v);
}

/// Two squares wide, with a roof that rises to the middle.
#[test]
fn a_pitched_roof_wants_its_gables() {
    let mut y = Yard::new();
    y.walls(2, 3, 0, &|_| "timber_wall");
    let bench = y.machine("shaping_bench", (4000, 0, 6000));
    assert_eq!(y.hall(bench).gap.unwrap().y, 1200);
    y.walls(2, 3, 4000, &|_| "timber_wall");
    for z in [2000, 6000, 10_000] {
        // up to the east and up to the west
        y.piece("shingle_roof", (2000, 8000, z), 1);
        y.piece("shingle_roof", (6000, 8000, z), 3);
    }
    let v = y.hall(bench);
    assert_eq!(v.gap.unwrap().y, 9200, "{v:?}");
    for z in [0, 12_000] {
        for (x, turn) in [(2000, 0), (6000, 2)] {
            y.piece("timber_gable_half", (x, 8000, z), turn);
        }
    }
    let v = y.hall(bench);
    assert_eq!((v.gap, v.hall.steps(), v.walls.len()), (None, [0, 0, 2], 24));
}

/// A kiln is nine metres tall: it may stand under a high roof or reach through a low one.
#[test]
fn a_tall_machine_reaches_through_the_roof() {
    let mut y = Yard::new();
    y.walls(5, 5, 0, &|_| "slatted_wall");
    let kiln = y.machine("kiln", (10_000, 0, 10_000));
    assert!(y.hall(kiln).gap.is_some());
    for (i, k) in (0..5).flat_map(|k| (0..5).map(move |i| (i, k))).filter(|(i, k)| (*i, *k) != (2, 2)) {
        let at = |i: i32| i * SQUARE + SQUARE / 2;
        let near = (1..4).contains(&i) && (1..4).contains(&k);
        if !near {
            y.piece("shingle_roof", (at(i), 4000, at(k)), 0);
        }
    }
    // nine squares are open and the machine fills one of them, with two metres around it
    assert!(y.hall(kiln).gap.is_some());
    let mut y = Yard::new();
    y.walls(5, 5, 0, &|_| "slatted_wall");
    // on the lines, so that its six metres need only two by two squares
    let kiln = y.machine("kiln", (8000, 0, 8000));
    let at = |i: i32| i * SQUARE + SQUARE / 2;
    for (i, k) in (0..5).flat_map(|k| (0..5).map(move |i| (i, k))) {
        if !((1..3).contains(&i) && (1..3).contains(&k)) {
            y.piece("plank_floor", (at(i), 4000, at(k)), 0);
        }
    }
    let v = y.hall(kiln);
    assert_eq!((v.gap, v.hall.steps()), (None, [0, 2, 1]));
}

#[test]
fn light_comes_from_outdoors() {
    let (mut y, bench, walls, _) = shed("linen_window", "plank_floor");
    let bright = y.hall(bench);
    // windows in the middle of the room bring nothing
    let inside = y.piece("linen_window", (12_000, 0, 2000), 1);
    let v = y.hall(bench);
    assert_eq!((v.shares[0], v.walls.len()), (bright.shares[0], 28));
    y.b.remove(&y.c, inside).unwrap();
    // nor do those behind which there is a wall
    for z in [2000, 6000, 10_000] {
        y.piece("brick_wall", (17_000, 0, z), 1);
    }
    let v = y.hall(bench);
    assert!(v.shares[0] < bright.shares[0] && v.shares[2] == bright.shares[2]);
    let behind = |e: EntityId| v.walls.iter().find(|w| w.entity == e).unwrap().gives;
    assert_eq!((behind(walls[1]), behind(walls[0])), ([0, 0, 20], [62, 6, 20]));
}

#[test]
fn machines_of_one_craft_make_a_guild_hall() {
    let mut y = Yard::new();
    y.shed(10, 4, "timber_wall", "plank_floor");
    let mut looms = vec![y.machine("weaving_shed", (6000, 0, 8000)), y.machine("weaving_shed", (16_000, 0, 8000))];
    assert_eq!((y.hall(looms[0]).kin, y.hall(looms[0]).hall.steps()), (None, [0, 0, 2]));
    looms.push(y.machine("weaving_shed", (26_000, 0, 8000)));
    let v = y.hall(looms[0]);
    assert_eq!((v.kin, v.hall.steps()), (Some(Guild::Weavers {}), [0, 0, 3]));
    assert_eq!(v.machines, looms);
    // all of them see the same room
    assert!(looms.iter().all(|e| y.hall(*e) == v));
    // a chest is no machine that works
    y.machine("chest", (33_000, 0, 2000));
    assert_eq!(y.hall(looms[0]).kin, v.kin);
    y.machine("shaping_bench", (35_000, 0, 10_000));
    assert_eq!((y.hall(looms[0]).kin, y.hall(looms[0]).hall.calm), (None, 2));
}

#[test]
fn whichever_way_it_faces_and_after_loading() {
    let all = [0, 1, 2, 3].map(|turn| {
        let mut y = Yard { turn, ..Yard::new() };
        for storey in [0, 4000] {
            y.walls(4, 3, storey, &|n| if n % 3 == 0 { "slatted_wall" } else { "leaded_window" });
        }
        y.cover(4, 3, 8000, "plank_floor");
        let bench = y.machine("shaping_bench", (4000, 0, 6000));
        let v = y.hall(bench);
        let mut bytes = vec![];
        y.b.write(&mut bytes);
        let again = Building::read(&y.c, &mut Reader::new(&bytes)).unwrap();
        assert_eq!(again.hall(&y.c, bench).as_ref(), Some(&v));
        (v.shares, v.hall, v.floor.len(), v.walls.len())
    });
    assert!(all.iter().all(|v| *v == all[0]), "{all:?}");
    assert_eq!((all[0].1.steps(), all[0].3), ([3, 1, 1], 28));
}

#[test]
fn storeys_have_halls_of_their_own_and_none_is_endless() {
    let (mut y, bench, ..) = shed("timber_wall", "plank_floor");
    let below = y.hall(bench);
    y.walls(4, 3, 8200, &|_| "leaded_window");
    y.walls(4, 3, 12_200, &|_| "leaded_window");
    y.cover(4, 3, 16_200, "plank_floor");
    let above = y.machine("shaping_bench", (4000, 8200, 6000));
    assert_eq!(y.hall(bench), below);
    assert_eq!((y.hall(above).hall.steps(), y.hall(above).machines), ([4, 0, 1], vec![above]));
    // a machine that belongs outdoors has none
    let wheel = y.machine("windmill", (40_000, 0, 40_000));
    assert_eq!(y.b.hall(&y.c, wheel), None);

    for (long, closed) in [(15, true), (16, false)] {
        let mut y = Yard::new();
        y.shed(long, 2, "timber_wall", "plank_floor");
        let bench = y.machine("shaping_bench", (4000, 0, 4000));
        assert_eq!(y.hall(bench).gap.is_none(), closed, "{long}");
    }
}

/// cargo test --release -p ff-building --test halls -- --ignored --nocapture
#[test]
#[ignore = "measures time; run in release"]
fn how_long_a_look_takes() {
    let (y, shed, ..) = shed("timber_wall", "plank_floor");
    let mut open = Yard::new();
    let bench = open.machine("shaping_bench", (0, 0, 0));
    for i in 0..60 {
        for k in 0..20 {
            open.machine("shaping_bench", (i * 5000 - 150_000, 0, k * 7000 + 7000));
        }
    }
    let mut large = Yard::new();
    large.shed(14, 14, "stone_wall", "stone_floor");
    let mill = large.machine("mill", (30_000, 0, 30_000));
    for (what, y, e) in [("a shed", &y, shed), ("outdoors", &open, bench), ("56 m wide", &large, mill)] {
        let start = std::time::Instant::now();
        for _ in 0..200 {
            std::hint::black_box(y.hall(e));
        }
        println!("{what}: {:.0} us", start.elapsed().as_secs_f64() * 1e6 / 200.0);
    }
}
