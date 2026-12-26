//! A new game on the real map: two players of every team walk from where they appear to the
//! ore and the wood, and have what the first lesson asks for within a minute.
//!
//! The map is not in git, so the test is asked for by name, as `ff-terrain`'s `playable` is:
//!
//!     FF_MAP=client/world/maps/world.ffmap cargo test --release -p ff-world --test first_minute -- --ignored

mod common;

use common::*;
use ff_api::*;
use ff_base::{cos, sin, Pos, STEPS_PER_SECOND};
use ff_terrain::Map;
use ff_world::World;
use std::path::Path;
use std::sync::Arc;

/// The nearest place of this kind that a team finds on its own site.
fn nearest(w: &World, from: Pos, kind: &str) -> (DepositId, Pos) {
    let resource = w.content().find_resource(kind).unwrap();
    let ore = w.map().deposits().filter(|(_, d)| d.resource == resource);
    let (id, ore) = ore.min_by_key(|(_, d)| d.pos.distance(from)).unwrap();
    (id, ore.pos)
}

fn walk(w: &mut World, player: PlayerId, turn: u16, forward: i8) {
    let (right, forward) = (Axis::new(0), Axis::new(forward));
    let command = PlayerCommand::Move { right, forward, turn, jump: false, sprint: false };
    w.apply(&Command::Player { player, command }).unwrap();
}

/// The direction to look in to walk from one place to the other.
fn towards(from: Pos, to: Pos) -> u16 {
    let (x, z) = (i64::from(to.x - from.x), i64::from(to.z - from.z));
    let ahead = |turn: &u16| x * i64::from(sin(*turn)) + z * i64::from(cos(*turn));
    (0..=u16::MAX).step_by(64).max_by_key(ahead).unwrap()
}

#[test]
#[ignore = "needs the map that world/build_map.py makes; see above"]
fn two_players_of_every_team_get_their_first_ore_and_wood_within_a_minute() {
    let file = std::env::var("FF_MAP").expect("FF_MAP names the map pack");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file);
    let content = Arc::new(real_content());
    let map = Arc::new(Map::from_pack(&content, &std::fs::read(file).unwrap()).unwrap());
    let mut w = World::new(content.clone(), map.clone(), 7).unwrap();
    w.apply(&started(1)).unwrap();
    // Who goes where, for what, and how much the first tools take.
    let tasks = [("Ada", "iron_ore_vein", "loose_stone", 13), ("Bo", "oak_log_grove", "stick", 10)];

    for team in 0..map.starts() {
        let mut players = vec![];
        for (name, place, item, wanted) in tasks {
            let player = w.apply(&join(&format!("{name}{team}"), team)).unwrap().unwrap();
            let start = w.players().get(player).unwrap().pos;
            let (deposit, ore) = nearest(&w, start, place);
            players.push((player, deposit, ore, content.find_item(item).unwrap(), wanted, false));
        }
        let mut seconds = 0;
        while players.iter().any(|&(p, .., item, wanted, _)| w.players().get(p).unwrap().bag.count(item) < wanted) {
            assert!(seconds < 60, "team {team}: still short after {seconds} seconds");
            for step in 0..STEPS_PER_SECOND {
                for (player, deposit, ore, _, _, mining) in &mut players {
                    let pos = w.players().get(*player).unwrap().pos;
                    let command = PlayerCommand::Mine { deposit: *deposit };
                    let mine = Command::Player { player: *player, command };
                    if *mining {
                        continue;
                    }
                    // Two metres short of the middle, then stand and gather.
                    if pos.distance(*ore) > 2000 {
                        if step % 6 == 0 {
                            walk(&mut w, *player, towards(pos, *ore), 127);
                        }
                    } else {
                        walk(&mut w, *player, 0, 0);
                        *mining = w.apply(&mine).is_ok();
                    }
                }
                w.advance();
            }
            seconds += 1;
        }
        println!("team {team}: both have theirs after {seconds} seconds");
    }
}
