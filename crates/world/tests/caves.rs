//! The caves of the big map: two players walk into each one from outside, the first takes what is in the
//! chest at the far end and the second finds it empty and goes on to another.
//!
//! The map is not in git, so the test is asked for by name:
//!
//!     FF_MAP=client/world/maps/world.ffmap cargo test --release -p ff-world --test caves -- --ignored

mod common;

use common::*;
use ff_api::Box3;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_terrain::{Map, Pack};
use ff_world::World;
use std::collections::{BTreeMap, VecDeque};
use std::path::Path;
use std::sync::Arc;

const GRID: i32 = 400;
/// How far from the place a way may lead round.
const AROUND: i32 = 45_000;

/// Can a body stand on the middle of this square?
fn open(map: &Map, c: i32, r: i32) -> bool {
    let (x, z) = (c * GRID, r * GRID);
    let height = map.height(x, z);
    let body = Box3 { low: Pos::new(x - 350, height + 500, z - 350), high: Pos::new(x + 350, height + 1800, z + 350) };
    let mut free = map.inside(x, z) && map.land().water(x, z).is_none_or(|w| w - height <= 1000);
    map.solids(&body, &mut |b| free &= !body.overlaps(b));
    free
}

/// The squares to walk over from a place to within reach of another, by the fewest steps.
fn way(map: &Map, from: Pos, to: Pos) -> Vec<Pos> {
    let start = (from.x.div_euclid(GRID), from.z.div_euclid(GRID));
    let mut before = BTreeMap::from([(start, start)]);
    let mut next = VecDeque::from([start]);
    while let Some((c, r)) = next.pop_front() {
        if i64::from(c * GRID - to.x).pow(2) + i64::from(r * GRID - to.z).pow(2) < 1300 * 1300 {
            let (mut path, mut now) = (vec![], (c, r));
            while now != start {
                path.push(Pos::new(now.0 * GRID, 0, now.1 * GRID));
                now = before[&now];
            }
            path.reverse();
            return path;
        }
        for (a, b) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let (x, z) = (c + a, r + b);
            let near = (x * GRID - to.x).abs().max((z * GRID - to.z).abs()) < AROUND;
            if near && !before.contains_key(&(x, z)) && open(map, x, z) {
                before.insert((x, z), (c, r));
                next.push_back((x, z));
            }
        }
    }
    panic!("no way from {from:?} to {to:?}");
}

fn reach(w: &mut World, player: PlayerId, at: Pos) -> Result<(), Refusal> {
    w.apply(&Command::Player { player, command: PlayerCommand::PickUpFind { at } }).map(|_| ())
}

/// Walks them all along their ways at once, and then lets them stand for two seconds.
fn walk(w: &mut World, players: &[PlayerId], ways: &[Vec<Pos>]) {
    let mut next = vec![0; players.len()];
    for step in 0.. {
        assert!(step < 300 * STEPS_PER_SECOND, "still walking: {next:?}");
        let mut walking = false;
        for ((&player, way), next) in players.iter().zip(ways).zip(&mut next) {
            let pos = w.players().get(player).unwrap().pos;
            let near = |p: &Pos| (p.x - pos.x).abs().max((p.z - pos.z).abs()) < 180;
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
            let command = PlayerCommand::Move { right, forward, turn: 0, jump: false, sprint: false };
            w.apply(&Command::Player { player, command }).unwrap();
        }
        w.advance();
        if !walking {
            break;
        }
    }
    for _ in 0..2 * STEPS_PER_SECOND {
        w.advance();
    }
}

#[test]
#[ignore = "needs the map that world/build_map.py makes"]
fn two_players_explore_every_cave() {
    let file = std::env::var("FF_MAP").expect("FF_MAP names the map pack");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file);
    let content = Arc::new(real_content());
    let pack = Pack::read(&std::fs::read(file).unwrap()).unwrap();
    let caves: Vec<_> = pack.places.iter().filter(|p| p.kind == "cave").cloned().collect();
    assert!(caves.len() >= 5, "only {} caves", caves.len());
    for cave in caves {
        // Both begin outside, south of the way in.
        let mut pack = pack.clone();
        let start = pack.starts[0];
        let site = &mut pack.sites[usize::from(start)];
        (site.x, site.z) = (cave.x, cave.z - 22_000);
        let map = Arc::new(Map::new(&content, pack).unwrap());
        let mut w = World::new(content.clone(), map.clone(), 3).unwrap();
        w.apply(&started(1)).unwrap();
        let ada = w.apply(&join("Ada", 0)).unwrap().unwrap();
        let bo = w.apply(&join("Bo", 0)).unwrap().unwrap();

        let chests: Vec<_> = map
            .blocks()
            .spots
            .iter()
            .filter(|s| s.kind == "cache" && (s.pos.x - cave.x).abs().max((s.pos.z - cave.z).abs()) < 25_000)
            .collect();
        let deep = chests.iter().find(|s| s.place.starts_with("deepcave_")).expect("a far chest");
        let other = chests.iter().find(|s| s.place.starts_with("cave_")).expect("a near chest");
        let pos = |w: &World, id| w.players().get(id).unwrap().pos;
        let bag = |w: &World, id| -> u32 {
            let bag = &w.players().get(id).unwrap().bag;
            (0..w.content().items.len() as u16).map(|n| bag.count(ff_content::ItemId(n))).sum()
        };
        let had = [bag(&w, ada), bag(&w, bo)];

        let ways = vec![way(&map, pos(&w, ada), deep.pos)];
        walk(&mut w, &[ada], &ways);
        assert!(!w.cache_is_empty(deep.pos), "walking past takes nothing");
        reach(&mut w, ada, deep.pos).unwrap();
        assert!(w.cache_is_empty(deep.pos) && bag(&w, ada) > had[0], "Ada at the far chest of {}", deep.place);
        let before = bag(&w, bo);
        let ways = vec![way(&map, pos(&w, bo), deep.pos)];
        walk(&mut w, &[bo], &ways);
        assert_eq!(reach(&mut w, bo, deep.pos), Err(Refusal::NoSuchThing {}));
        assert_eq!(bag(&w, bo), before, "Bo came too late to {}", deep.place);
        let ways = vec![way(&map, pos(&w, bo), other.pos)];
        walk(&mut w, &[bo], &ways);
        reach(&mut w, bo, other.pos).unwrap();
        assert!(w.cache_is_empty(other.pos) && bag(&w, bo) > had[1], "Bo at the other chest of {}", other.place);
        println!("{}: both in, {} chests", other.place, chests.len());
    }
}
