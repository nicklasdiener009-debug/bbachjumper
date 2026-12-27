//! A round on the extraction map of 2 km: two players come in at two ways in, each walks to a
//! chest, takes what is in it, walks to a way out and gets home with it.
//!
//! The map is not in git, so the test is asked for by name:
//!
//!     FF_EXTRACTION=abbey.ffmap cargo test --release -p ff-world --test extraction -- --ignored

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_expeditions::Settle;
use ff_terrain::Map;
use ff_world::World;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::Arc;

const GRID: i32 = 500;

/// About as steep as nobody walks on, whichever way they go: along a bank, too.
fn steep(map: &Map, x: i32, z: i32) -> bool {
    let along_x = i64::from(map.height(x + 100, z) - map.height(x - 100, z));
    let along_z = i64::from(map.height(x, z + 100) - map.height(x, z - 100));
    along_x.pow(2) + along_z.pow(2) > 180 * 180
}

/// Can a body stand on the middle of this square of half a metre?
fn open(map: &Map, c: i32, r: i32) -> bool {
    let (x, z) = (c * GRID, r * GRID);
    let height = map.height(x, z);
    let body = Box3 { low: Pos::new(x - 350, height + 500, z - 350), high: Pos::new(x + 350, height + 1800, z + 350) };
    let mut free = map.inside(x, z) && map.land().water(x, z).is_none_or(|w| w - height <= 1000);
    map.solids(&body, &mut |b| free &= !body.overlaps(b));
    free && !steep(map, x, z)
}

/// The squares to walk over from a place to the nearest that will do, by the fewest steps.
fn way(map: &Map, from: Pos, done: impl Fn(Pos) -> bool) -> Vec<Pos> {
    let half = map.land().side() as i32 * 64 * 2000 / GRID / 2;
    let n = 2 * half;
    let at = |c: i32, r: i32| ((r + half) * n + c + half) as usize;
    let place = |c: i32, r: i32| Pos::new(c * GRID, map.height(c * GRID, r * GRID), r * GRID);
    let start = (from.x.div_euclid(GRID), from.z.div_euclid(GRID));
    let mut before = vec![None; (n * n) as usize];
    before[at(start.0, start.1)] = Some(start);
    let mut next = VecDeque::from([start]);
    while let Some((c, r)) = next.pop_front() {
        if done(place(c, r)) {
            let (mut path, mut now) = (vec![], (c, r));
            while now != start {
                path.push(place(now.0, now.1));
                now = before[at(now.0, now.1)].unwrap();
            }
            path.reverse();
            return path;
        }
        for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (x, z) = (c + a, r + b);
            let inside = x.abs() < half && z.abs() < half;
            if inside && before[at(x, z)].is_none() {
                // A little less than 45 degrees, so that nobody hangs on a slope.
                if (place(x, z).y - place(c, r).y).abs() < 420 && open(map, x, z) {
                    before[at(x, z)] = Some((c, r));
                    next.push_back((x, z));
                }
            }
        }
    }
    panic!("no way from {from:?}");
}

fn act_as(w: &mut World, player: PlayerId, command: PlayerCommand) {
    w.apply(&Command::Player { player, command }).unwrap();
}

/// Walks them all along their ways at once.
fn walk(w: &mut World, players: &[PlayerId], ways: &[Vec<Pos>]) {
    let mut next = vec![0; players.len()];
    for step in 0.. {
        assert!(step < 900 * STEPS_PER_SECOND, "still walking: {next:?}");
        let mut walking = false;
        for ((&player, way), next) in players.iter().zip(ways).zip(&mut next) {
            let pos = w.players().get(player).unwrap().pos;
            let near = |p: &Pos| (p.x - pos.x).abs().max((p.z - pos.z).abs()) < 200;
            while way.get(*next).is_some_and(near) {
                *next += 1;
            }
            let (right, forward) = match way.get(*next) {
                Some(p) => {
                    let (x, z) = (p.x - pos.x, p.z - pos.z);
                    let far = x.abs().max(z.abs());
                    walking = true;
                    ((x * 127 / far) as i8, (z * 127 / far) as i8)
                }
                None => (0, 0),
            };
            let (right, forward) = (Axis::new(right), Axis::new(forward));
            act_as(w, player, PlayerCommand::Move { right, forward, turn: 0, jump: false, sprint: false });
        }
        w.advance();
        if !walking {
            return;
        }
    }
}

#[test]
#[ignore = "needs the map that `world/build_extraction.py --pack` makes"]
fn two_players_loot_the_extraction_map_and_get_out() {
    let file = std::env::var("FF_EXTRACTION").expect("FF_EXTRACTION names the map pack");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file);
    let content = Arc::new(real_content());
    let map = Arc::new(Map::from_pack(&content, &std::fs::read(file).unwrap()).unwrap());
    let mut w = World::new(content.clone(), map.clone(), 3).unwrap();
    w.apply(&started(1)).unwrap();
    w.apply(&Command::Server { command: ServerCommand::OpenRound { size: Size::Solo {} } }).unwrap();

    let mut players = vec![];
    for (team, name) in [(0u16, "Ada"), (1, "Bo")] {
        let player = w.apply(&join(name, team)).unwrap().unwrap();
        let trip = TripId { home: 1, epoch: 1, counter: u32::from(team) + 1 };
        let group = vec![Arrival { trip, player, goods: Default::default() }];
        w.apply(&Command::Server { command: ServerCommand::Admit { group } }).unwrap();
        players.push(player);
    }
    let pos = |w: &World, id| w.players().get(id).unwrap().pos;
    assert!(pos(&w, players[0]).distance(pos(&w, players[1])) > 100_000, "both came in at one place");

    // Stairs, where a map has them, lead down and back.
    let stairs: Vec<Pos> =
        map.places().iter().filter(|p| p.kind == "stairs").map(|p| map.land().on_ground(p.x, p.z)).collect();
    if !stairs.is_empty() {
        let ways = vec![way(&map, pos(&w, players[0]), |q| stairs.iter().any(|s| s.distance(q) < 900))];
        walk(&mut w, &players[..1], &ways);
        let up = pos(&w, players[0]);
        act_as(&mut w, players[0], PlayerCommand::Exit {});
        assert!(pos(&w, players[0]).distance(up) > 100_000, "the stairs led nowhere");
        act_as(&mut w, players[0], PlayerCommand::Exit {});
        assert!(pos(&w, players[0]).distance(up) < 3000, "the stairs led back somewhere else");
    }

    // Each to the chest that is nearest on foot and still free.
    let chests: Vec<_> = w.chests(players[0], u64::MAX).collect();
    let (mut ways, mut mine) = (vec![], vec![]);
    for &player in &players {
        let free =
            |p: Pos| chests.iter().find(|(id, at, _)| !mine.iter().any(|(m, _)| m == id) && at.distance(p) < 900);
        let way_there = way(&map, pos(&w, player), |p| free(p).is_some());
        let (id, _, stack) = *free(*way_there.last().unwrap()).unwrap();
        mine.push((id, stack));
        ways.push(way_there);
    }
    walk(&mut w, &players, &ways);
    for (&player, &(entity, stack)) in players.iter().zip(&mine) {
        act_as(&mut w, player, PlayerCommand::Take { entity, item: stack.item, amount: stack.amount });
    }

    let exits: Vec<Pos> =
        map.places().iter().filter(|p| p.kind == "exit").map(|p| map.land().on_ground(p.x, p.z)).collect();
    let ways: Vec<_> =
        players.iter().map(|&p| way(&map, pos(&w, p), |q| exits.iter().any(|e| e.distance(q) < 900))).collect();
    walk(&mut w, &players, &ways);
    // The exits stay shut for the first minutes of a round.
    while w.tick() < 4000 {
        w.advance();
    }
    for &player in &players {
        act_as(&mut w, player, PlayerCommand::Exit {});
    }
    for _ in 0..30 * STEPS_PER_SECOND {
        w.advance();
    }
    let home: Vec<_> = w.round().unwrap().to_settle().map(|(_, settle)| settle.clone()).collect();
    assert_eq!(home.len(), 2, "not both are out: {home:?}");
    for ((_, stack), settle) in mine.iter().zip(&home) {
        let Settle::Close { home } = settle else { panic!("{settle:?}") };
        assert!(home.get(&stack.item).is_some_and(|n| *n >= stack.amount), "{home:?} without {stack:?}");
    }
    println!("in, looted and out after {} s", w.step() / STEPS_PER_SECOND);
}
