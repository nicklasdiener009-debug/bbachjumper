//! Water carries, slows and breaks a fall, and lets go again at a bank or a dock.
mod common;

use common::{boxes, solid, Boxes};
use ff_api::{Box3, Ground, Solids};
use ff_base::{Pos, Rng};
use ff_players::{swims, walk, Input, Motion};

/// A river from west to east between z = 10 m and 40 m, its surface at 0, with banks that rise `bank` percent to 3 m.
struct River {
    bank: i32,
}
impl Ground for River {
    fn height(&self, _: i32, z: i32) -> i32 {
        let from_edge = (z - 10_000).min(40_000 - z);
        (-i64::from(from_edge) * i64::from(self.bank) / 100).clamp(-5000, 3000) as i32
    }
    fn inside(&self, x: i32, z: i32) -> bool {
        x.abs() < 100_000 && z.abs() < 100_000
    }
    fn water(&self, x: i32, z: i32) -> Option<i32> {
        (self.height(x, z) < 0).then_some(0)
    }
}

struct One(Pos, Motion);
impl One {
    fn at(x: i32, y: i32, z: i32) -> Self {
        Self(Pos::new(x, y, z), Motion::default())
    }
    /// The fastest landing on the way.
    fn go(&mut self, input: Input, steps: usize, river: &River, b: &Boxes) -> u32 {
        (0..steps).map(|_| walk(1, &mut self.0, &mut self.1, &input, 100, river, b)).max().unwrap()
    }
}

const NORTH: Input = Input { right: 0, forward: 127, turn: 0, jump: false, sprint: false, crouch: false };
const STILL: Input = Input { forward: 0, ..NORTH };

#[test]
fn across_a_river() {
    for (bank, sprint) in [(30, false), (90, true), (110, true), (130, false), (300, true)] {
        let river = River { bank };
        let north = Input { sprint, ..NORTH };
        let mut one = One::at(0, river.height(0, 0), 0);
        let (mut swam, mut deepest) = (0, 0);
        for _ in 0..3000 {
            one.go(north, 1, &river, &boxes(&[]));
            swam += u32::from(swims(one.0, 1, &river));
            deepest = deepest.min(one.0.y);
            assert!(one.1.possible(1));
        }
        // A bank steeper than anybody walks is climbed only near the water, and these go on rising.
        let end = if bank > 100 { 40_300 } else { 50_000 };
        assert!(one.0.z > end || bank == 300 && one.0.z >= 40_000, "{bank}: {:?}", one.0);
        assert_eq!(deepest, -1400, "{bank}");
        assert!(swam > 300, "{bank}: {swam}");
    }
    // Slower than on land, and no jumping out of the deep.
    let mut one = One::at(0, -1400, 25_000);
    one.go(NORTH, 60, &River { bank: 90 }, &boxes(&[]));
    assert!((26_700..26_900).contains(&one.0.z), "{:?}", one.0);
    one.go(Input { jump: true, ..STILL }, 5, &River { bank: 90 }, &boxes(&[]));
    assert_eq!(one.0.y, -1400);
}

#[test]
fn water_breaks_a_fall_and_the_ground_does_not() {
    let river = River { bank: 300 };
    let mut one = One::at(0, 20_000, 25_000);
    assert_eq!(one.go(STILL, 400, &river, &boxes(&[])), 0);
    assert_eq!(one.0.y, -1400);
    // 20 m down against 15 m/s2.
    let mut one = One::at(0, 23_000, 0);
    let speed = one.go(STILL, 400, &river, &boxes(&[]));
    assert!((24_000..25_000).contains(&speed), "{speed}");
    assert_eq!(one.go(STILL, 60, &river, &boxes(&[])), 0, "lands only once");
    // A jump, a stair and a walk down a hill are nothing.
    let mut one = One::at(0, 3000, 0);
    let jump = one.go(Input { jump: true, ..STILL }, 200, &river, &boxes(&[]));
    assert!(jump <= 6300, "{jump}");
}

#[test]
fn out_at_a_dock_but_not_over_a_wall() {
    let river = River { bank: 300 };
    for (top, out) in [(100, true), (700, true), (800, false), (3000, false)] {
        let dock = boxes(&[solid(-3000, -5000, 20_000, 6000, 5000 + top, 5000)]);
        let mut one = One::at(0, -1400, 18_000);
        one.go(NORTH, 180, &river, &dock);
        assert_eq!(one.0.y == top, out, "{top}: {:?}", one.0);
        // Who lets go halfway is back in the water.
        let mut one = One::at(0, -1400, 19_690);
        one.go(NORTH, 30, &river, &dock);
        one.go(STILL, 90, &river, &dock);
        assert_eq!(one.0.y, -1400);
    }
    // With a roof low over it nobody gets up there.
    let roofed = boxes(&[solid(-3000, -5000, 20_000, 6000, 5300, 5000), solid(-3000, 1800, 15_000, 6000, 100, 9000)]);
    let mut one = One::at(0, -1400, 18_000);
    one.go(NORTH, 300, &river, &roofed);
    assert!(one.0.z <= 19_700, "{:?}", one.0);
}

/// Whatever somebody does in a harbour, they are in nothing, never below what carries them, and a save never holds
/// a motion that can't be.
#[test]
fn random_swims_stay_out_of_everything() {
    let mut rng = Rng::new(5, "harbour");
    for world in 0..200 {
        let river = River { bank: [40, 95, 130, 400][world % 4] };
        let mut b = Boxes::default();
        for _ in 0..12 {
            let (x, z) = (rng.below(16_000) as i32 - 8000, 8000 + rng.below(30_000) as i32);
            let y = rng.below(5000) as i32 - 4000;
            let mut size = |least: i32, most: u64| least + rng.below(most) as i32;
            b.add(solid(x, y, z, size(200, 5000), size(100, 2500), size(200, 5000)));
        }
        let mut one = One::at(0, 6000, 9000 + rng.below(20_000) as i32);
        for _ in 0..40 {
            let axis = |n: u64| n as i32 as i8;
            let input = Input {
                right: axis(rng.below(255)).max(-127),
                forward: axis(rng.below(255)).max(-127),
                turn: rng.below(65536) as u16,
                jump: rng.below(3) == 0,
                sprint: rng.below(2) == 0,
                crouch: rng.below(4) == 0,
            };
            for _ in 0..30 {
                one.go(input, 1, &river, &b);
                let body = ff_players::body(one.0, 1);
                assert!(!b.all.iter().any(|s| s.overlaps(&body)), "world {world}: {:?}", one.0);
                assert!(one.0.y >= river.height(one.0.x, one.0.z));
                assert!(river.water(one.0.x, one.0.z).is_none_or(|w| one.0.y >= w - 1400), "{:?}", one.0);
                assert!(one.1.possible(1));
            }
        }
    }
}

/// A ladder down into deep water: beside it one swims, and only above the water one holds it.
struct Dock(Box3);
impl Solids for Dock {
    fn solids(&self, _: &Box3, each: &mut dyn FnMut(&Box3)) {
        each(&self.0);
    }
    fn ladders(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        Some(&self.0).filter(|b| b.overlaps(area)).into_iter().for_each(each);
    }
}

#[test]
fn a_swimmer_holds_no_ladder() {
    let ladder = Box3 { low: Pos::new(-500, -3000, 25_000), high: Pos::new(500, 1000, 25_200) };
    let (river, dock) = (River { bank: 90 }, Dock(ladder));
    let at = |y| ff_players::on_ladder(Pos::new(0, y, 24_700), 1, &river, &dock);
    assert_eq!((at(-1400), at(-1000)), (None, Some(ladder)));
}
