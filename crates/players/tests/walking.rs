mod common;

use common::*;
use ff_api::{Box3, Ground, PlayerId, Solids, TeamId};
use ff_base::{Pos, Reader, Rng};
use ff_players::{body, walk, Input, Motion, Players};
use std::collections::BTreeMap;

const NORTH: Input = Input { right: 0, forward: 127, turn: 0, jump: false, sprint: false, crouch: false };
const EAST: Input = Input { turn: 16384, ..NORTH };
const JUMP: Input = Input { right: 0, forward: 0, turn: 0, jump: true, sprint: false, crouch: false };

struct One {
    p: Players,
    id: PlayerId,
    c: ff_content::Content,
}
impl One {
    fn at(x: i32, y: i32, z: i32) -> Self {
        let mut p = Players::new();
        let id = p.join("Al", TeamId(0), Pos::new(x, y, z), 4).unwrap();
        Self { p, id, c: content() }
    }
    fn go(&mut self, input: Input, steps: u32, ground: &dyn Ground, solids: &dyn Solids) -> Pos {
        self.p.set_input(self.id, input).unwrap();
        for _ in 0..steps {
            self.p.step(&self.c, &BTreeMap::new(), ground, solids, &|_, _, _| 100);
        }
        self.p.get(self.id).unwrap().pos
    }
}

#[test]
fn all_directions_are_equally_fast() {
    let mut one = One::at(0, 0, 0);
    let start = one.p.clone();
    let mut walked = |input: Input| {
        one.p = start.clone();
        one.go(input, 300, &Slope(0), &()).distance(Pos::default()) as i64
    };
    let near = |mm: i64, want: i64| (mm - want).abs() * 100 <= want;
    for i in 0..64u16 {
        let turn = i * 1000 + 17;
        for (right, forward) in [(0, 127), (127, 127), (-128, -128), (127, 0), (-128, 3), (90, -90)] {
            let input = Input { right, forward, turn, jump: false, sprint: false, crouch: false };
            let mm = walked(input);
            assert!(near(mm, 20_000), "{input:?}: {mm}");
            let mm = walked(Input { sprint: true, ..input });
            assert!(near(mm, 35_000), "{input:?}: {mm}");
            let mm = walked(Input { sprint: true, crouch: true, ..input });
            assert!(near(mm, 8500), "nobody runs bent low: {input:?}: {mm}");
        }
        assert!(near(walked(Input { right: 0, forward: 64, turn, ..NORTH }), 20_000 * 64 / 127));
        assert_eq!(walked(Input { turn, ..Input::default() }), 0);
    }
    // North is +z, east is +x, right of north is east.
    let mut one = One::at(0, 0, 0);
    let p = one.go(NORTH, 60, &Slope(0), &());
    assert!(p.x == 0 && p.z >= 3999 && p.z <= 4000, "{p:?}");
    let p = one.go(Input { right: 127, forward: 0, ..NORTH }, 60, &Slope(0), &());
    assert!(p.x >= 3999 && p.z <= 4000, "{p:?}");
}

#[test]
fn jumps_are_1200_mm_high_and_end_below_a_ceiling() {
    let mut one = One::at(0, 0, 0);
    let high = |one: &mut One, solids: &dyn Solids| {
        let mut highest = one.go(JUMP, 1, &Slope(0), solids).y;
        for _ in 0..70 {
            highest = highest.max(one.go(Input::default(), 1, &Slope(0), solids).y);
        }
        assert_eq!(one.p.get(one.id).unwrap().pos.y, 0);
        highest
    };
    let free = high(&mut one, &());
    assert!((1190..=1210).contains(&free), "{free}");
    assert_eq!(high(&mut one, &boxes(&[solid(-2000, 2300, -2000, 4000, 100, 4000)])), 500);
    // Nobody jumps in the air.
    let mut top = 0;
    for _ in 0..200 {
        top = top.max(one.go(JUMP, 1, &Slope(0), &()).y);
    }
    assert_eq!(top, free);
}

#[test]
fn slopes_up_to_45_degrees() {
    let up = |pct: i32, input: Input| {
        let mut one = One::at(0, 0, 0);
        one.go(input, 600, &Slope(pct), &())
    };
    let (gentle, limit) = (up(30, EAST), up(100, EAST));
    assert!(gentle.x > 39_900 && limit.x > 39_900, "{gentle:?} {limit:?}");
    assert_eq!(limit.y, limit.x);
    assert!(up(110, EAST).x < 200);
    // Not slanted, not by jumping either, but along the slope and down it is fine.
    assert!(up(150, Input { turn: 8192, ..NORTH }).x < 200);
    assert!(up(200, Input { jump: true, sprint: true, ..EAST }).x < 6000);
    assert!(up(150, NORTH).z > 39_900);
    let down = up(150, Input { turn: 49152, ..NORTH });
    assert!(down.x < -39_900 && down.y == Slope(150).height(down.x, 0), "{down:?}");
}

#[test]
fn stairs_walls_and_edges() {
    // Three stairs of 500 mm, up and down again.
    let stairs: Vec<_> = [500, 1000, 1500, 1000, 500]
        .iter()
        .enumerate()
        .map(|(i, h)| solid(2000 + i as i32 * 1000, 0, -1000, 1000, *h, 2000))
        .collect();
    let stairs = boxes(&stairs);
    let mut one = One::at(0, 0, 0);
    let mut highest = 0;
    for _ in 0..200 {
        highest = highest.max(one.go(EAST, 1, &Slope(0), &stairs).y);
    }
    let end = one.p.get(one.id).unwrap().pos;
    assert!(highest == 1500 && end.y == 0 && end.x > 13_000, "{highest} {end:?}");

    // One millimetre more is a wall. Bodies stop exactly at it and slide along.
    let wall = boxes(&[solid(2000, 0, -50_000, 100, 501, 100_000)]);
    let mut one = One::at(0, 0, 0);
    assert_eq!(one.go(EAST, 100, &Slope(0), &wall), Pos::new(1700, 0, 0));
    let slid = one.go(Input { turn: 8192, ..NORTH }, 300, &Slope(0), &wall);
    assert!(slid.x == 1700 && (14_000..14_200).contains(&slid.z), "{slid:?}");
    // But one can jump over it.
    let over = one.go(Input { jump: true, ..EAST }, 60, &Slope(0), &wall);
    assert!(over.x > 3000, "{over:?}");

    // A stair under a low ceiling.
    let low = boxes(&[solid(2000, 0, -1000, 3000, 400, 2000), solid(2000, 2100, -1000, 3000, 100, 2000)]);
    assert_eq!(One::at(0, 0, 0).go(EAST, 100, &Slope(0), &low).x, 1700);
    // The edge of the map.
    let edge = One::at(499_000, 0, 0).go(Input { sprint: true, ..EAST }, 100, &Slope(0), &());
    assert!(edge.x > 499_880 && edge.x <= 500_000, "{edge:?}");
}

#[test]
fn falling_ends_on_the_thinnest_floor() {
    let plate = boxes(&[solid(-1000, 5000, -1000, 2000, 1, 2000)]);
    let p = One::at(0, 200_000, 0).go(Input::default(), 600, &Slope(0), &plate);
    assert_eq!(p, Pos::new(0, 5001, 0));
    let p = One::at(5000, 200_000, 0).go(Input::default(), 600, &Slope(0), &plate);
    assert_eq!(p, Pos::new(5000, 0, 0));
}

#[test]
fn what_appears_around_a_body_pushes_it_up() {
    let mut one = One::at(0, 0, 0);
    let tower = boxes(&[solid(-500, 0, -500, 1000, 900, 1000), solid(-500, 900, -500, 1000, 4000, 1000)]);
    assert_eq!(one.go(Input::default(), 1, &Slope(0), &tower).y, 4900);
    // Below the land as well, also for those who left.
    let mut one = One::at(1000, -300, 0);
    one.p.set_input(one.id, EAST).unwrap();
    one.p.leave(one.id).unwrap();
    one.p.step(&one.c, &BTreeMap::new(), &Slope(10), &(), &|_, _, _| 100);
    assert_eq!(one.p.get(one.id).unwrap().pos, Pos::new(1000, 100, 0));
}

fn random_input(rng: &mut Rng) -> Input {
    let axis = |rng: &mut Rng| [0, 127, -128, 90, -40][rng.below(5) as usize];
    Input {
        right: axis(rng),
        forward: axis(rng),
        turn: rng.next_u64() as u16,
        jump: rng.below(4) == 0,
        sprint: rng.below(2) == 0,
        crouch: rng.below(4) == 0,
    }
}

/// 36 players wander through a town on hills. `check` sees them after every step.
fn wander(steps: u32, save_at: Option<u32>, mut check: impl FnMut(&Players, &Hills, &Boxes)) -> Vec<u8> {
    let c = content();
    let mut rng = Rng::new(4, "wander");
    let hills = Hills::new(41, 2600, 4);
    let mut town = town(&hills, 700, &mut rng);
    let mut p = Players::new();
    for i in 0..36 {
        let mut any = || rng.below(80_000) as i32;
        p.join(&format!("P{i}"), TeamId(i / 4), Pos::new(any(), 0, any()), 4).unwrap();
    }
    for step in 0..steps {
        for i in 0..36 {
            if rng.below(40) == 0 {
                p.set_input(PlayerId(1 + i), random_input(&mut rng)).unwrap();
            }
        }
        if step % 100 == 0 {
            // Something is built right around somebody.
            let at = p.get(PlayerId(1 + step / 100 % 36)).unwrap().pos;
            town.add(solid(at.x - 100, at.y + 200, at.z - 100, 900, 700, 900));
        }
        p.step(&c, &BTreeMap::new(), &hills, &town, &|_, _, _| 100);
        check(&p, &hills, &town);
        if save_at == Some(step) {
            let mut bytes = vec![];
            p.write(&mut bytes);
            p = Players::read(&c, 1, &mut Reader::new(&bytes)).unwrap();
        }
    }
    let mut out = vec![];
    p.write(&mut out);
    out
}

#[test]
fn random_walks_stay_in_the_map_and_out_of_everything() {
    let mut last: Vec<Pos> = vec![];
    let (mut moved, mut highest) = (0u64, 0);
    wander(8000, None, |p, hills, town| {
        let now: Vec<Pos> = p.all().map(|(_, x)| x.pos).collect();
        for (i, pos) in now.iter().enumerate() {
            assert!(hills.inside(pos.x, pos.z), "{pos:?}");
            assert!(pos.y >= hills.height(pos.x, pos.z), "sunk: {pos:?}");
            town.solids(&body(*pos, 1), &mut |b| panic!("{pos:?} is inside {b:?}"));
            if let Some(old) = last.get(i) {
                let far = pos.distance(Pos { y: pos.y, ..*old });
                assert!(far <= 118, "too fast: {far}");
                moved += far;
            }
            highest = highest.max(pos.y);
        }
        last = now;
    });
    // They really walked, and climbed what stands there.
    assert!(moved > 36 * 100_000 && highest > 4000, "{moved} {highest}");
}

#[test]
fn the_same_inputs_give_the_same_bytes() {
    let once = wander(1500, None, |_, _, _| ());
    assert_eq!(once, wander(1500, None, |_, _, _| ()));
    for at in [0, 700, 1311] {
        assert_eq!(once, wander(1500, Some(at), |_, _, _| ()));
    }
}

struct List(Vec<Box3>);
impl Solids for List {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.0.iter().filter(|b| b.overlaps(area)).for_each(each);
    }
}

/// Whoever holds one direction gets on, or stands still: nobody trembles in one spot.
#[test]
fn nobody_trembles_at_a_corner() {
    let flat = |low: (i32, i32), high: (i32, i32), top| Box3 {
        low: Pos::new(low.0, 0, low.1),
        high: Pos::new(high.0, top, high.1),
    };
    let mut rng = Rng::new(12, "corners");
    let mut spots = 0;
    for world in 0..3000 {
        let mut boxes = vec![flat((0, 0), (4000, 200), 4000)];
        // The end of a wall alone, with a slab beside it, or things at random.
        match world % 3 {
            0 => {}
            1 => boxes.push(flat((-3000, 0), (-300 - rng.below(400) as i32, 3000), 4 + rng.below(300) as i32)),
            _ => {
                for _ in 0..4 {
                    let (x, z) = (rng.below(4000) as i32 - 2500, rng.below(2500) as i32);
                    let (w, d) = (100 + rng.below(1500) as i32, 100 + rng.below(1500) as i32);
                    boxes.push(flat((x, z), (x + w, z + d), 50 + rng.below(900) as i32));
                }
            }
        }
        let boxes = List(boxes);
        let input = Input {
            right: 0,
            forward: [127, 127, 90][world % 3],
            turn: (rng.below(8000) as i32 - 4000) as i16 as u16,
            jump: false,
            sprint: rng.below(2) == 0,
            crouch: rng.below(4) == 0,
        };
        let (mut pos, mut motion) = (Pos::new(-300 + rng.below(240) as i32, 0, -600), Motion::default());
        let mut step = || {
            walk(1, &mut pos, &mut motion, &input, 100, &Slope(0), &boxes);
            pos
        };
        let start = (0..600).map(|_| step()).last().unwrap();
        let (mut way, mut far) = (0, 0);
        let mut before = start;
        for _ in 0..240 {
            let now = step();
            way += before.distance(now);
            before = now;
            far = far.max(start.distance(now));
        }
        // On the way all the time, and yet always here.
        if way > 500 && far < 400 {
            spots += 1;
            println!("world {world}: {way} mm around {start:?}, {input:?} {:?}", boxes.0);
        }
    }
    assert_eq!(spots, 0);
}

/// A ladder across the way north, and boxes around it.
struct Ladders {
    all: List,
    ladders: Vec<Box3>,
}
impl Solids for Ladders {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.all.solids(area, each);
    }
    fn ladders(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.ladders.iter().filter(|b| b.overlaps(area)).for_each(each);
    }
}

#[test]
fn up_and_down_a_ladder() {
    // A storey of 4 m: the ladder, and behind it a floor of 20 cm lying on that height.
    let ladder = Box3 { low: Pos::new(-500, 0, 1000), high: Pos::new(500, 4000, 1200) };
    let floor = Box3 { low: Pos::new(-2000, 4000, 1200), high: Pos::new(2000, 4200, 8000) };
    let mut built = Ladders { all: List(vec![ladder, floor]), ladders: vec![ladder] };
    let input = |forward| Input { right: 0, forward, turn: 0, jump: false, sprint: false, crouch: false };
    let (mut pos, mut motion) = (Pos::new(0, 0, 0), Motion::default());
    let mut go = |built: &Ladders, forward, steps| {
        (0..steps).for_each(|_| {
            walk(1, &mut pos, &mut motion, &input(forward), 100, &Slope(0), built);
        });
        pos
    };
    // To the ladder, then two seconds up it at 1.2 m a second.
    let foot = go(&built, 127, 30);
    assert_eq!((foot.z, foot.y > 0), (700, true), "{foot:?}");
    let higher = go(&built, 127, 120);
    assert_eq!((higher.y - foot.y, higher.z), (2400, 700));
    // Whoever hangs there holds this ladder, for the picture; a step beside it, none.
    assert_eq!(ff_players::on_ladder(higher, 1, &Slope(0), &built), Some(ladder));
    assert_eq!(ff_players::on_ladder(Pos::new(900, higher.y, 700), 1, &Slope(0), &built), None);
    assert_eq!(ff_players::on_ladder(Pos::new(0, higher.y, 0), 1, &Slope(0), &built), None);
    assert_eq!(ff_players::on_ladder(Pos::new(0, 4200, 1600), 1, &Slope(0), &built), None);
    // Who only stands at its foot doesn't hold it.
    assert_eq!(ff_players::on_ladder(Pos::new(0, 0, 700), 1, &Slope(0), &built), None);
    // Who lets go of the keys hangs there; who steps back goes down to the ground.
    assert_eq!(go(&built, 0, 60), higher);
    assert_eq!(go(&built, -127, 60), Pos::new(0, higher.y - 1200, 700));
    // On the ground the step back is a step again.
    let ground = go(&built, -127, 90);
    assert!(ground.y == 0 && ground.z < 700, "{ground:?}");
    // All the way up and on over the floor.
    let top = go(&built, 127, 260);
    assert!(top.y == 4200 && top.z > 1500, "{top:?}");
    // A ladder that is taken away under somebody lets them fall.
    let (mut pos, mut motion) = (Pos::new(0, 0, 700), Motion::default());
    (0..90).for_each(|_| {
        walk(1, &mut pos, &mut motion, &input(127), 100, &Slope(0), &built);
    });
    assert!(pos.y > 1500);
    (built.all, built.ladders) = (List(vec![floor]), vec![]);
    (0..90).for_each(|_| {
        walk(1, &mut pos, &mut motion, &input(0), 100, &Slope(0), &built);
    });
    assert_eq!(pos.y, 0);
}

/// Nobody is caught by a ladder they only jump or fall past, and at its foot one can jump.
#[test]
fn a_ladder_catches_nobody() {
    let ladder = Box3 { low: Pos::new(-500, 0, 1000), high: Pos::new(500, 4000, 1200) };
    let built = Ladders { all: List(vec![ladder]), ladders: vec![ladder] };
    let input = |forward, jump| Input { right: 0, forward, turn: 0, jump, sprint: false, crouch: false };
    let mut motion = Motion::default();
    let mut go = |pos: &mut Pos, forward, jump, steps| {
        (0..steps).fold(0, |highest, _| {
            walk(1, pos, &mut motion, &input(forward, jump), 100, &Slope(0), &built);
            pos.y.max(highest)
        })
    };
    let mut pos = Pos::new(0, 0, 700);
    go(&mut pos, 0, true, 1);
    go(&mut pos, 0, false, 90);
    assert_eq!(pos.y, 0);
    // Up, down again in uneven steps, and a jump.
    go(&mut pos, 127, false, 7);
    go(&mut pos, -127, false, 30);
    go(&mut pos, 0, false, 1);
    assert!(go(&mut pos, 0, true, 60) > 500);
}

/// Walking along the front of a ladder is walking.
#[test]
fn past_a_ladder() {
    let ladder = Box3 { low: Pos::new(-500, 0, 1000), high: Pos::new(500, 4000, 1200) };
    let built = Ladders { all: List(vec![ladder]), ladders: vec![ladder] };
    let input = Input { right: 127, forward: 0, turn: 0, jump: false, sprint: false, crouch: false };
    let (mut pos, mut motion) = (Pos::new(-2000, 0, 700), Motion::default());
    (0..120).for_each(|_| {
        walk(1, &mut pos, &mut motion, &input, 100, &Slope(0), &built);
    });
    assert!(pos.y == 0 && pos.x > 1000, "{pos:?}");
}

/// A belt along x, moving east at 2 m/s, with its top `.0` above the land.
struct Belt(i32);
impl Solids for Belt {
    fn solids(&self, _: &Box3, _: &mut dyn FnMut(&Box3)) {}
    fn belts(&self, _: &Box3, each: &mut dyn FnMut(&Box3, [i32; 2])) {
        let piece = Box3 { low: Pos::new(-10_000, self.0 - 400, -500), high: Pos::new(10_000, self.0, 500) };
        each(&piece, [2000, 0]);
    }
}

#[test]
fn a_belt_carries_who_stands_on_it_and_stops_nobody() {
    // Dropped onto it, and left alone for a second.
    let mut one = One::at(0, 1500, 0);
    let p = one.go(Input::default(), 60, &Slope(0), &Belt(1200));
    assert!(p.y == 1200 && p.x > 1000, "{p:?}");
    let q = one.go(Input::default(), 60, &Slope(0), &Belt(1200));
    assert!((q.x - p.x - 2000).abs() <= 1 && q.y == 1200 && q.z == 0, "{p:?} {q:?}");
    // Underneath, the way is free.
    let mut one = One::at(0, 0, -3000);
    let p = one.go(NORTH, 120, &Slope(0), &Belt(2400));
    assert!(p.y == 0 && p.x == 0 && p.z > 4000, "{p:?}");
    // A low one is stepped onto, like a stair.
    let mut one = One::at(0, 0, -3000);
    let p = one.go(NORTH, 30, &Slope(0), &Belt(200));
    let q = one.go(NORTH, 15, &Slope(0), &Belt(200));
    assert!(p.z < q.z && q.y == 200, "{p:?} {q:?}");
}

/// Pieces of a belt along x that rises `.0` with each half metre, under a slab at `.1`.
struct Steep(i32, i32);
impl Solids for Steep {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        let slab = Box3 { low: Pos::new(-10_000, self.1, -2000), high: Pos::new(10_000, self.1 + 300, 2000) };
        if slab.overlaps(area) {
            each(&slab);
        }
    }
    fn belts(&self, area: &Box3, each: &mut dyn FnMut(&Box3, [i32; 2])) {
        for i in 0..20 {
            let top = 200 + i * self.0;
            let piece = Box3 { low: Pos::new(i * 500, top - 400, -500), high: Pos::new(i * 500 + 500, top, 500) };
            if piece.overlaps(area) {
                each(&piece, [2000, 0]);
            }
        }
    }
}

#[test]
fn a_steep_belt_keeps_hold_and_lifts_nobody_through_a_floor() {
    let mut one = One::at(100, 200, 0);
    let p = one.go(Input::default(), 90, &Slope(0), &Steep(275, 100_000));
    assert!(p.y >= 1300, "{p:?}");
    let mut one = One::at(100, 200, 0);
    for _ in 0..400 {
        let p = one.go(Input::default(), 1, &Slope(0), &Steep(200, 3200));
        assert!(p.y + 1800 <= 3200, "{p:?}");
    }
}

/// A gully as it lies on the real land: steep to the west, and the way down is slantwise,
/// so that a step east or north alone rises a few millimetres beside a steep drop.
struct Gully;
impl Ground for Gully {
    fn height(&self, x: i32, z: i32) -> i32 {
        let (x, z) = (i64::from(x), i64::from(z));
        let west = (-x).max(0) * 3;
        let across = if z >= 0 { z * 3 / 2 } else { -z * 5 / 4 };
        let fold = if x > 0 && z > 0 { -(x.min(z) * 14 / 5) } else { 0 };
        (west + across + fold + x.max(0) / 12) as i32
    }
    fn inside(&self, _: i32, _: i32) -> bool {
        true
    }
}

#[test]
fn nobody_is_caught_for_good_in_the_fold_of_a_gully() {
    let farthest = (0..8u16).map(|i| {
        let mut one = One::at(0, 0, 0);
        let p = one.go(Input { turn: i * 8192, sprint: true, ..NORTH }, 120, &Gully, &());
        p.distance(Pos::new(0, p.y, 0))
    });
    assert!(farthest.max().unwrap() > 3000);
}

/// Land that rises 1119 in 1000 to the north and a little to the east, as below a crag.
struct Crag;
impl Ground for Crag {
    fn height(&self, x: i32, z: i32) -> i32 {
        (i64::from(z) * 1119 / 1000 + i64::from(x) / 7) as i32
    }
    fn inside(&self, _: i32, _: i32) -> bool {
        true
    }
}

/// Who slid down against a tree can't go on, nor up or aside over the steep land: a jump brings them round it.
#[test]
fn a_tree_on_a_steep_slope_holds_nobody() {
    let tree = List(vec![Box3 { low: Pos::new(-400, -3000, -900), high: Pos::new(400, 6000, -300) }]);
    let farthest = (0..16u16).map(|i| {
        let mut one = One::at(0, 0, 0);
        one.go(Input { turn: i * 4096, jump: true, sprint: true, ..NORTH }, 180, &Crag, &tree).z
    });
    assert!(farthest.min().unwrap() < -3000);
    // Without anything in the way nobody jumps up a slope this steep.
    let mut one = One::at(0, 0, 0);
    assert_eq!(one.go(Input { jump: true, sprint: true, ..NORTH }, 180, &Crag, &()), Pos::new(0, 0, 0));
}

/// Marsh on level ground, deep enough to sink in.
struct Bog;
impl Ground for Bog {
    fn height(&self, _: i32, _: i32) -> i32 {
        0
    }
    fn inside(&self, _: i32, _: i32) -> bool {
        true
    }
    fn soft(&self, at: Pos) -> bool {
        at.y < 60
    }
}

#[test]
fn a_marsh_slows_feet_and_boards_carry_them() {
    let far =
        |input, ground: &dyn Ground, solids: &dyn Solids, high| One::at(0, high, 0).go(input, 300, ground, solids).x;
    let run = Input { sprint: true, ..EAST };
    let hop = Input { jump: true, ..EAST };
    let (none, boards) = (boxes(&[]), boxes(&[solid(-1000, 0, -1000, 80_000, 200, 2000)]));
    // In percent, to the nearest one.
    let part = |input| {
        let plain = far(input, &Slope(0), &none, 0);
        (far(input, &Bog, &none, 0) * 100 + plain / 2) / plain
    };
    assert_eq!([EAST, run].map(part), [75, 65]);
    // Hopping is no way round it, and on a boardwalk nobody sinks.
    assert!(part(hop) <= 76, "{}", part(hop));
    assert_eq!(far(EAST, &Bog, &boards, 200), far(EAST, &Slope(0), &boards, 200));
}

/// A body twelve times as big on land and among walls twelve times as big goes the same way, twelve times as far.
#[test]
fn a_big_body_moves_like_a_small_one() {
    const N: i32 = 12;
    struct Big(i32);
    impl Ground for Big {
        fn scale(&self) -> i32 {
            N
        }
        fn height(&self, x: i32, _: i32) -> i32 {
            (i64::from(x) * i64::from(self.0) / 100) as i32
        }
        fn inside(&self, _: i32, _: i32) -> bool {
            true
        }
    }
    let wall = |n: i32, x: i32, high: i32| {
        Box3::standing(Pos::new(x * n, -3000 * n, 900 * n), Pos::new(400 * n, (3000 + high) * n, 1900 * n), 0)
    };
    for slope in [0, 30] {
        let (mut one, mut big) = (Boxes::default(), Boxes::default());
        for (x, high) in [(4000, 400), (9000, 2200), (-5000, 900)] {
            one.add(wall(1, x, high));
            big.add(wall(N, x, high));
        }
        let (mut a, mut b) = ((Pos::default(), Motion::default()), (Pos::default(), Motion::default()));
        let (mut fell, mut highest) = (0, 0);
        for step in 0..1500u32 {
            let leg = step / 300;
            let forward = [127, 127, -127, 90, 127][leg as usize];
            let turn = [16384, 15000, 16384, 2000, 50_000][leg as usize];
            let input = Input { forward, turn, jump: step % 200 < 3, sprint: leg != 1, ..Input::default() };
            let land = walk(1, &mut a.0, &mut a.1, &input, 100, &Slope(slope), &one);
            let hard = walk(N, &mut b.0, &mut b.1, &input, 100, &Big(slope), &big);
            assert!(b.1.possible(N) && hard.abs_diff(land) < 300, "{step}: {land} {hard}");
            fell += land;
            highest = highest.max(a.0.y);
            let far = Pos::new(a.0.x * N, a.0.y * N, a.0.z * N).distance(b.0);
            assert!(far < 100 * N as u64, "{slope} {step}: {:?} {:?}", a.0, b.0);
        }
        assert!(fell > 10_000 && highest > 900, "{fell} {highest}");
        // And a small one goes one twelfth of the way there.
        let (mut small, mut tall) = ((Pos::default(), Motion::default()), (Pos::default(), Motion::default()));
        for _ in 0..30 {
            let input = Input { forward: 127, turn: 32768, ..Input::default() };
            walk(1, &mut small.0, &mut small.1, &input, 100, &Big(slope), &());
            walk(N, &mut tall.0, &mut tall.1, &input, 100, &Big(slope), &());
        }
        assert_eq!((small.0.z, tall.0.z), (-2000, -2000 * N));
    }
}
