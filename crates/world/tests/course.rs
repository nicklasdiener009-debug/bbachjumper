//! What snags a walker on buildings: door frames, stairs with a jump on them, roofs. Every
//! run goes straight on, and nobody may be stopped where a person would slip past.

mod common;

use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_players::{body, walk, Input, Motion};

struct Run {
    end: Pos,
    /// Steps that led nowhere.
    stuck: u32,
}

impl Game {
    fn put(&mut self, id: &str, pos: Pos, turn: u8) {
        self.act(PlayerCommand::Place { kind: kind(self.w.content(), id), pos, turn: QuarterTurn::new(turn) });
    }

    fn go(&self, from: Pos, degrees: u32, steps: u32, sprint: bool, jump: bool) -> Run {
        let (mut p, mut motion, mut stuck) = (from, Motion::default(), 0);
        let input = Input { right: 0, forward: 127, turn: (degrees * 65536 / 360) as u16, jump, sprint, crouch: false };
        let (map, building) = (self.w.map().as_ref(), self.w.building());
        for _ in 0..steps {
            let before = p;
            walk(1, &mut p, &mut motion, &input, 100, map, &(map, building));
            building.solids(&body(p, 1), &mut |b| panic!("{p:?} is inside {b:?}"));
            stuck += u32::from(p.distance(Pos { y: p.y, ..before }) < 20);
        }
        Run { end: p, stuck }
    }
}

/// 1.2 m wide, for a body of 60 cm. Who is a little beside the opening slips in; who runs
/// into the wall stands.
#[test]
fn door_frames_catch_nobody() {
    let mut g = Game::new(easy_content(true));
    g.conjure(&["plank", "peg", "iron_bar"]);
    let at = g.pos();
    for (turn, degrees) in [(0, 0), (1, 90), (0, 2), (0, 358)] {
        let ahead = |v: Pos| v.quarter_turns(turn);
        if degrees % 90 == 0 {
            g.put("timber_door", at.plus(ahead(Pos::new(0, 0, 3000))), turn);
        }
        for beside in (-1000..=1000).step_by(50) {
            let run = g.go(at.plus(ahead(Pos::new(beside, 0, 0))), degrees, 90, false, false);
            let far = ahead(Pos::new(run.end.x - at.x, 0, run.end.z - at.z));
            let far = if turn == 0 { far.z } else { -far.z };
            // Two degrees aside are up to 10 cm at the door.
            let aside = if degrees % 90 == 0 { 0 } else { 100 };
            if beside.abs() <= 500 - aside {
                assert!(far > 5400 && run.stuck < 4, "{beside} mm beside: {far}, stuck {}", run.stuck);
            } else if aside == 0 {
                assert_eq!(far, 3000 - 300 - 300, "{beside} mm beside");
            }
        }
    }
}

/// In every direction up and down, walking, running and jumping.
#[test]
fn stairs_and_roofs_flow() {
    let mut g = Game::new(easy_content(true));
    for _ in 0..3 {
        g.conjure(&["plank", "peg", "timber_beam", "iron_bar"]);
    }
    let Pos { x, y, z } = g.pos();
    let at = |dx: i32, dy: i32, dz: i32| Pos::new(x + dx, y + dy, z + dz);
    g.put("timber_stairs", at(0, 0, 4000), 0);
    g.put("timber_wall", at(0, 0, 6100), 0);
    g.put("plank_floor", at(0, 4000, 8000), 0);
    g.put("shingle_roof", at(-4000, 0, 4000), 0);
    for (sprint, jump) in [(false, false), (true, false), (false, true), (true, true)] {
        let how = format!("sprint {sprint}, jump {jump}");
        for start in [0, -4000] {
            for degrees in [0, 10, 350] {
                // Long enough to be on the last steps, too short to fall down behind.
                let run = g.go(at(start, 0, 1000), degrees, if sprint { 42 } else { 72 }, sprint, jump);
                assert!(run.stuck == 0 && run.end.y >= y + 3000, "{how}, {start}, {degrees}: {:?}", run.end);
            }
        }
        let down = g.go(at(0, 4200, 8500), 180, 200, sprint, jump);
        assert!(down.stuck == 0 && down.end.y < y + 1300 && down.end.z < z, "{how}: {:?}", down.end);
    }
}

/// A jump leads onto what is 1.2 m high, and a little ledge more, but over no wall.
#[test]
fn a_ledge_helps_only_a_little() {
    struct Step(i32);
    impl Solids for Step {
        fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
            let step = Box3 { low: Pos::new(-9000, 0, 1000), high: Pos::new(9000, self.0, 9000) };
            if step.overlaps(area) {
                each(&step);
            }
        }
    }
    struct Flat;
    impl Ground for Flat {
        fn height(&self, _: i32, _: i32) -> i32 {
            0
        }
        fn inside(&self, _: i32, _: i32) -> bool {
            true
        }
    }
    for (high, over) in [(1200, true), (1400, true), (1460, false), (2000, false)] {
        for sprint in [false, true] {
            let (mut p, mut motion) = (Pos::new(0, 0, 0), Motion::default());
            let input = Input { right: 0, forward: 127, turn: 0, jump: true, sprint, crouch: false };
            for _ in 0..400 {
                walk(1, &mut p, &mut motion, &input, 100, &Flat, &Step(high));
            }
            assert_eq!(p.z > 1000, over, "{high} mm, sprint {sprint}: {p:?}");
        }
    }
}
