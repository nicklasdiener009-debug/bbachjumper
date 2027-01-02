//! Where bodies can go: up stairs, through doorways, around trees, and not up steep slopes.

mod common;

use common::*;
use ff_api::*;
use ff_base::{cos, sin, Pos, UNIT};
use ff_players::{body, walk, Input, Motion};
use ff_terrain::Map;
use ff_world::World;
use std::collections::BTreeMap;
use std::sync::Arc;

const EVERYWHERE: Box3 =
    Box3 { low: Pos::new(i32::MIN, i32::MIN, i32::MIN), high: Pos::new(i32::MAX, i32::MAX, i32::MAX) };

/// A flat place, and a player with everything to build a house of timber.
fn builder() -> Game {
    let mut g = Game::new(easy_content(true));
    g.conjure(&["plank", "plank", "peg", "peg", "timber_beam", "iron_bar"]);
    g
}

impl Game {
    fn build(&mut self, id: &str, x: i32, y: i32, z: i32, turn: u8) {
        self.act(PlayerCommand::Place {
            kind: kind(self.w.content(), id),
            pos: Pos::new(x, y, z),
            turn: ff_api::QuarterTurn::new(turn),
        });
    }

    /// Goes on in one direction for some steps, whatever is in the way.
    fn push(&mut self, turn: u16, steps: u32) -> Pos {
        self.act(PlayerCommand::Move {
            right: ff_api::Axis::new(0),
            forward: ff_api::Axis::new(127),
            turn,
            jump: false,
            sprint: false,
        });
        self.run(steps);
        self.act(stand());
        self.run(1);
        self.pos()
    }
}

const NORTH: u16 = 0;
const EAST: u16 = 16384;
const SOUTH: u16 = 32768;
const WEST: u16 = 49152;

#[test]
fn up_the_stairs_to_the_floor_above() {
    let mut g = builder();
    let Pos { x, y, z } = g.pos();
    // Stairs that rise to the north, and behind them a floor on a wall, 4 m up.
    g.build("timber_stairs", x, y, z + 4000, 0);
    g.build("timber_wall", x, y, z + 6100, 0);
    g.build("plank_floor", x, y + 4000, z + 8000, 0);
    let up = g.push(NORTH, 75);
    assert!(up.y > y && up.y < y + 4000, "on the stairs: {up:?}");
    let up = g.push(NORTH, 60);
    assert!(up.y == y + 4200 && up.z > z + 8000, "{up:?}");
    // And down again.
    let down = g.push(SOUTH, 60 * 3);
    assert!(down.y == y && down.z < z + 2000, "{down:?}");
}

#[test]
fn out_of_a_closed_room_through_the_door() {
    let mut g = builder();
    let Pos { x, y, z } = g.pos();
    // 4 x 4 m inside, and walls much higher than a jump.
    g.build("timber_wall", x, y, z + 2100, 0);
    g.build("timber_wall", x + 2100, y, z, 1);
    g.build("timber_wall", x - 2100, y, z, 1);
    g.build("timber_door", x, y, z - 2300, 0);
    for (turn, end) in [(NORTH, (x, z + 1700)), (EAST, (x + 1700, z)), (WEST, (x - 1700, z))] {
        g.walk(x, z);
        let at = g.push(turn, 100);
        assert!(at.x.abs_diff(end.0) < 100 && at.z.abs_diff(end.1) < 100, "{at:?}");
    }
    // Beside the doorway stands its frame.
    g.walk(x + 1500, z);
    assert_eq!(g.push(SOUTH, 100).z, z - 1700);
    g.walk(x, z);
    let out = g.push(SOUTH, 100);
    assert!(out.z < z - 5000 && out.y == y, "{out:?}");
}

#[test]
fn doors_open_and_shut_for_the_own_team() {
    let mut g = builder();
    let Pos { x, y, z } = g.pos();
    let foe = g.join("Eve", 1);
    g.build("timber_door", x, y, z - 3000, 0);
    let door = g.newest();
    g.build("timber_wall", x, y, z + 3000, 0);
    let wall = g.newest();
    let set = |shut| PlayerCommand::SetDoor { entity: door, shut };
    let moved = |g: &mut Game| {
        let news = g.w.take_events().into_iter().filter(|e| matches!(e, Event::DoorMoved { .. }));
        news.collect::<Vec<_>>()
    };
    moved(&mut g);
    assert_eq!(g.attempt(PlayerCommand::SetDoor { entity: wall, shut: true }), Err(Refusal::NotPossibleHere {}));
    assert_eq!(g.attempt(PlayerCommand::SetDoor { entity: EntityId(999), shut: true }), Err(Refusal::NoSuchThing {}));
    assert_eq!(g.try_as(foe, set(true)), Err(Refusal::NotYours {}));
    assert_eq!(moved(&mut g), []);

    // Said twice, it moves once.
    let event = |shut| Event::DoorMoved { entity: door, shut, by: g.me };
    let (shuts, opens) = (event(true), event(false));
    g.act(set(true));
    assert_eq!(moved(&mut g), [shuts]);
    g.act(set(true));
    assert_eq!(moved(&mut g), []);
    assert_eq!(g.push(SOUTH, 100), Pos::new(x, y, z - 3000 + 50 + 300), "right before the leaf");
    g.act(set(false));
    assert_eq!(moved(&mut g), [opens]);

    // In the doorway nobody is shut in, whoever it is.
    g.push(SOUTH, 6);
    assert!(g.pos().z.abs_diff(z - 3000) < 350, "{:?}", g.pos());
    assert_eq!(g.attempt(set(true)), Err(Refusal::Blocked {}));
    let out = g.push(SOUTH, 30);
    assert!(out.y == y && out.z < z - 3400, "{out:?}");
    g.act(set(true));
    g.push(SOUTH, 100);
    assert_eq!(g.attempt(set(false)), Err(Refusal::TooFar {}));
    assert_eq!(g.w.building().shut(door), Some(true));
}

/// Who leaves in a doorway keeps it open only as long as others see them there.
#[test]
fn nobody_who_is_away_blocks_a_door() {
    let mut c = easy_content(true);
    c.balance.insert("away_body_seconds".into(), 5);
    let mut g = Game::new(c);
    g.conjure(&["plank", "peg", "iron_bar"]);
    let Pos { x, y, z } = g.pos();
    g.build("timber_door", x, y, z - 1000, 0);
    let door = g.newest();
    let eve = g.join("Eve", 0);
    g.push(SOUTH, 12);
    let at = g.pos();
    assert!(at.z.abs_diff(z - 1000) < 350, "{at:?}");
    g.w.apply(&leave(g.me)).unwrap();
    let shut = PlayerCommand::SetDoor { entity: door, shut: true };
    assert_eq!(g.try_as(eve, shut.clone()), Err(Refusal::Blocked {}));
    g.run(60 * 6);
    assert_eq!(g.try_as(eve, shut), Ok(()));
    // Back again, they are not inside the leaf.
    g.w.apply(&join("Ada", 0)).unwrap();
    g.run(60);
    g.w.building().solids(&body(g.pos(), 1), &mut |b| {
        panic!("{:?} is inside {b:?}", g.w.players().get(PlayerId(1)).unwrap().pos)
    });
}

#[test]
fn trees_and_rocks_stop_players() {
    let c = Arc::new(easy_content(true));
    let map = Arc::new(Map::from_pack(&c, include_bytes!("../../terrain/tests/golden.ffmap")).unwrap());
    let mut w = World::new(c, map.clone(), 7).unwrap();
    w.apply(&started(1)).unwrap();
    let me = w.apply(&join("Ada", 0)).unwrap().unwrap();
    let mut trees = vec![];
    map.solids(&EVERYWHERE, &mut |b| trees.push(*b));
    let mut touched = 0;
    for step in 0..6000u32 {
        // Straight on, with a new direction every five seconds.
        let turn = (step / 300 * 9973) as u16;
        let command = PlayerCommand::Move {
            right: ff_api::Axis::new(0),
            forward: ff_api::Axis::new(127),
            turn,
            jump: false,
            sprint: true,
        };
        w.apply(&Command::Player { player: me, command }).unwrap();
        w.advance();
        let at = w.players().get(me).unwrap().pos;
        map.solids(&body(at, 1), &mut |b| panic!("{at:?} is inside {b:?}"));
        let near = body(at, 1);
        let around = Box3 { low: near.low.plus(Pos::new(-1, 0, -1)), high: near.high.plus(Pos::new(1, 0, 1)) };
        map.solids(&around, &mut |_| touched += 1);
    }
    assert!(trees.len() > 100 && touched > 20, "{} trees, touched {touched}", trees.len());
}

/// Flat up to x = 0, then up by so many percent.
struct Rise(i32);
impl Ground for Rise {
    fn height(&self, x: i32, _: i32) -> i32 {
        (i64::from(x.max(0)) * i64::from(self.0) / 100) as i32
    }
    fn inside(&self, _: i32, _: i32) -> bool {
        true
    }
}

/// Looks for a way up as a stubborn player would: from the best places so far it tries all
/// directions, with and without jumps, and goes on from the highest. Gives every place on
/// the ground where it stood.
fn climb(ground: &dyn Ground, start: Pos, rounds: usize) -> Vec<Pos> {
    let mut now = vec![(start, Motion::default())];
    let mut stood = vec![];
    for _ in 0..rounds {
        let mut next: BTreeMap<(i32, i32), (Pos, Motion)> = BTreeMap::new();
        for (from, motion) in &now {
            for turn in (0..16).map(|i| i * 4096) {
                for (jump, steps) in [(true, 10), (true, 50), (false, 20)] {
                    let (mut pos, mut motion) = (*from, *motion);
                    let input = Input { right: 0, forward: 127, turn, jump, sprint: true, crouch: false };
                    (0..steps).for_each(|_| {
                        walk(1, &mut pos, &mut motion, &input, 100, ground, &());
                    });
                    let best = next.entry((pos.x.div_euclid(300), pos.z.div_euclid(300))).or_insert((pos, motion));
                    if pos.y > best.0.y {
                        *best = (pos, motion);
                    }
                }
            }
        }
        now = next.into_values().collect();
        stood.extend(now.iter().map(|(p, _)| *p).filter(|p| p.y == ground.height(p.x, p.z)));
        now.sort_by_key(|(p, _)| std::cmp::Reverse(ground.height(p.x, p.z)));
        now.truncate(24);
    }
    stood
}

#[test]
fn jumping_leads_up_no_steep_slope() {
    for pct in [105, 120, 150, 200, 300] {
        // One jump from the flat land is 1.2 m high, and it may end on the slope.
        let highest = climb(&Rise(pct), Pos::new(-1000, 0, 0), 12).iter().map(|p| p.y).max().unwrap();
        assert!((1..1400).contains(&highest), "{pct}%: {highest}");
    }
    // The search does find a way where there is one.
    assert!(climb(&Rise(95), Pos::new(-1000, 0, 0), 12).iter().any(|p| p.y > 5000));
}

#[test]
fn nobody_gets_up_the_steep_hill() {
    let map = Map::test_map(&real_content());
    // It rises from 35 m to 5 m around this place, 4 m up for every 3 m.
    let top = Pos::new(0, 0, -200_000);
    for turn in (0..8).map(|i| i * 8192) {
        let out = |v: i32| (i64::from(v) * 36_000 / i64::from(UNIT)) as i32;
        let (x, z) = (top.x + out(sin(turn)), top.z + out(cos(turn)));
        for p in climb(&map, Pos::new(x, map.height(x, z), z), 8) {
            assert!(p.distance(Pos { y: p.y, ..top }) > 31_000, "{p:?}");
        }
    }
}

#[test]
fn hands_can_stop() {
    let mut content = real_content();
    content.balance.insert("tools_needed".into(), 0);
    let mut g = Game::new(content);
    let (item, plank) = (g.item("oak_log"), g.recipe("plank"));
    // Logs are gathered at the nearest grove.
    let (deposit, at) = g.deposit(item).unwrap();
    g.walk(at.x + 3000, at.z);
    g.act(PlayerCommand::Mine { deposit });
    g.run(60 * 6 + 1);
    assert_eq!(g.has("oak_log"), 6);
    g.act(PlayerCommand::CraftByHand { recipe: plank, times: 3 });
    g.act(PlayerCommand::CraftByHand { recipe: plank, times: 100 });
    g.act(PlayerCommand::Mine { deposit });
    g.run(10);
    g.act(PlayerCommand::StopCrafting {});
    // The run that has begun ends, no other begins, and gathering goes on.
    let left: Vec<_> = g.w.players().crafting(g.me).collect();
    assert_eq!(left, [(plank, 1)]);
    g.run(60 * 20);
    assert_eq!((g.has("plank"), g.w.players().crafting(g.me).count()), (3, 0));
    assert_eq!(g.has("oak_log"), 6 - 2 + 20);
    g.act(PlayerCommand::StopCrafting {}); // nothing to stop is fine
    g.assert_balanced();
    g.w.apply(&leave(g.me)).unwrap();
    assert_eq!(g.attempt(PlayerCommand::StopCrafting {}), Err(Refusal::NotInGame {}));
}

/// What belongs to a bench waits while its maker is away from it, but not the work behind it.
#[test]
fn work_at_a_bench_does_not_hold_up_the_rest() {
    let mut content = easy_content(true);
    content.balance.insert("craft_at_bench".into(), 1);
    let (nail, bench) = (content.find_recipe("nail").unwrap(), content.find_machine("work_bench").unwrap());
    let slow = &mut content.recipes[usize::from(nail.0)];
    assert_eq!(slow.hand_at, Some(bench));
    slow.ticks = 100;
    let mut g = Game::new(content);
    g.conjure(&["oak_log", "plank", "peg", "nail", "iron_bar", "timber_beam", "cut_stone"]);
    let at = g.pos();
    g.place("work_bench", at.x + 2000, at.z + 2000, 0);
    let (nails, planks, bars) = (g.has("nail"), g.has("plank"), g.has("iron_bar"));
    g.act(PlayerCommand::CraftByHand { recipe: nail, times: 1 });
    g.run(60);
    g.walk(at.x - 20_000, at.z);
    // One that lacks its goods holds nothing up either.
    let (lacking, plank) = (g.recipe("wet_brick"), g.recipe("plank"));
    for recipe in [lacking, plank] {
        g.act(PlayerCommand::CraftByHand { recipe, times: 1 });
    }
    g.run(60 * 5);
    // The bar that was already in the nails is back, and the work behind them is done.
    assert_eq!(g.has("iron_bar"), bars);
    assert!(g.has("plank") > planks, "{} of {planks}", g.has("plank"));
    assert_eq!(g.has("nail"), nails, "the bench is far");
    g.walk(at.x, at.z);
    g.run(60 * 6);
    assert!(g.has("nail") > nails, "back at the bench it goes on");
    g.assert_balanced();
}
