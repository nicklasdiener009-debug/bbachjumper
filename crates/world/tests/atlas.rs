//! Acceptance of the land by the rules of the game itself: what the map check of `ff-terrain`
//! calls good ground must be good for the real building check, and a cart road that a walker
//! could take is refused where a cart does not get round. The test of the real map is asked for
//! by name:
//!
//!     FF_MAP=client/world/maps/world.ffmap cargo test --release -p ff-world --test atlas -- --ignored

mod common;

use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_terrain::{Block, Blocks, Land, Map, Pack, Site};
use ff_world::World;
use std::path::Path;
use std::sync::Arc;

const SCALE: i32 = 12;

/// Whether the land under a square of this half width is dry, level to a hand and nothing stands on it.
fn looks_good(map: &Map, x: i32, z: i32, half: i32) -> bool {
    let (mut low, mut high) = (i32::MAX, i32::MIN);
    for a in -4..=4 {
        for b in -4..=4 {
            let (x, z) = (x + a * half / 4, z + b * half / 4);
            if !map.inside(x, z) || map.land().water(x, z).is_some() {
                return false;
            }
            let h = map.height(x, z);
            (low, high) = (low.min(h), high.max(h));
        }
    }
    let space = Box3::standing(Pos::new(x, high, z), Pos::new(2 * half, 4000, 2 * half), 0);
    let mut free = high - low <= 300;
    map.solids(&space, &mut |_| free = false);
    free
}

#[test]
#[ignore = "needs the map that world/build_map.py makes; see above"]
fn the_building_check_accepts_what_the_land_check_calls_good() {
    let file = std::env::var("FF_MAP").expect("FF_MAP names the map pack");
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file);
    let content = Arc::new(real_content());
    let map = Map::from_pack(&content, &std::fs::read(file).unwrap()).unwrap();
    let map = Arc::new(map.at_scale(&content, SCALE).unwrap());
    let w = World::new(content.clone(), map.clone(), 7).unwrap();
    let chest = kind(&content, "chest");
    let big = size(&content, &chest).unwrap();
    let half = big.x.max(big.z) / 2 + 100;
    let stands = |x, z| {
        let pos = floor(&w, big, x, z, 0);
        w.building().may_stand(&content, map.as_ref(), &[], &chest, pos, 0, false)
    };

    // Round every home, on rings out to the edge of what a team builds first.
    for team in 0..map.starts() {
        let start = map.start(TeamId(team as _));
        let (mut good, mut refused) = (0, vec![]);
        for a in -10..=10 {
            for b in -10..=10 {
                let (x, z) = (start.x + a * 12_000, start.z + b * 12_000);
                if looks_good(&map, x, z, half) {
                    good += 1;
                    if let Err(why) = stands(x, z) {
                        refused.push((x, z, why));
                    }
                }
            }
        }
        assert!(good >= 100, "team {team}: only {good} good spots");
        assert!(refused.is_empty(), "team {team}: {} of {good} refused, first {:?}", refused.len(), refused.first());
    }

    // In each quarry chamber there is room for a line of four such things along the back.
    let lamps: Vec<_> = map.blocks().spots.iter().filter(|s| s.place == "quarry_arch").collect();
    assert_eq!(lamps.len(), usize::from(map.starts()));
    for lamp in lamps {
        let (x, z) = (lamp.pos.x + 1600 * SCALE, lamp.pos.z - 1200 * SCALE);
        for k in -2..2 {
            let x = x + k * (big.x + 1000) + big.x / 2;
            assert_eq!(stands(x, z + 600 * SCALE), Ok(()), "in the chamber at {x} {z}");
        }
    }
}

fn afford(g: &mut Game, id: &str) {
    let c = g.w.content().clone();
    let cost = match kind(&c, id) {
        BuildKind::Machine { id } => c.machine(id).unwrap().build_cost.clone(),
        _ => unreachable!("only machines"),
    };
    for (item, n) in cost {
        let id = c.item(item).unwrap().id.clone();
        while g.has(&id) < n {
            g.conjure(&[&id]);
        }
    }
}

/// Two cart stops, and between them a wall across the whole land with one way through. The road
/// turns into it and turns again: what the game answers to that road.
fn road_through(gap: i32) -> (Game, Result<(), Refusal>) {
    let c = Arc::new(easy_content(true));
    let land = Land::made_up(3, |_, _| 0);
    let edge = -land.corner_mm();
    let mut pack = Pack::bare(land);
    pack.site_kinds = vec!["start".into()];
    pack.sites = vec![Site { id: "here".into(), kind: 0, region: 0, x: 0, z: 0, radius_m: 300 }];
    pack.starts = vec![0];
    let wall = |x0, x1| Block { kind: 0, low: Pos::new(x0, -400, 20_000), high: Pos::new(x1, 3000, 20_400) };
    pack.blocks =
        Blocks::new(vec!["wall".into()], vec![wall(-edge, 10_000), wall(10_000 + gap, edge)], vec![]).unwrap();
    let map = Map::new(&c, pack).unwrap();
    let mut g = Game::on(World::new(c, Arc::new(map), 7).unwrap());
    let stop = |g: &mut Game, x, z| {
        g.walk(x, z - 12_000);
        afford(g, "cart_stop");
        g.place("cart_stop", x, z, 0)
    };
    let near = stop(&mut g, -10_000, 6000);
    g.walk(10_000 + gap / 2, 12_000);
    g.walk(10_000 + gap / 2, 30_000);
    let far = stop(&mut g, 30_000, 38_000);
    let middle = 10_000 + gap / 2;
    let via = vec![Pos::new(middle, 0, 16_000), Pos::new(middle, 0, 25_000)];
    let back = via.iter().rev().copied().collect();
    let stops = vec![
        RouteStop { yard: near, load: true, only: None, via, wait: None },
        // The round comes back the same way.
        RouteStop { yard: far, load: false, only: None, via: back, wait: None },
    ];
    let answer = g.attempt(PlayerCommand::SetRoute { route: None, stops });
    (g, answer)
}

#[test]
fn a_turn_that_a_walker_takes_and_a_cart_does_not_is_refused() {
    // The walker has been through both: 2.4 m takes a cart of 1.4 m, 1 m does not.
    assert_eq!(road_through(2400).1, Ok(()));
    let (g, answer) = road_through(1000);
    assert!(g.pos().z > 20_400, "the walker did not get through");
    assert_eq!(answer, Err(Refusal::Blocked {}));
}
