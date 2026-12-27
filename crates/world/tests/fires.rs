//! Grass fire in the Dyers' Meadow, lit by a Fire Stack.

mod common;

use common::*;
use ff_api::{Event, PlayerId, BURN_MM};
use ff_base::{cos, sin, Pos, TICKS_PER_SECOND};
use ff_terrain::{Land, Map, Pack, PackDeposit, Site};
use ff_world::World;
use std::sync::Arc;

/// The first minute of every world from which on it stays dry and windy for five.
fn windy() -> u64 {
    let fits = |m: u64| {
        (0..30).all(|n| {
            let w = ff_weather::at(0, m * 60 * TICKS_PER_SECOND + n * 10 * TICKS_PER_SECOND);
            w.rain == 0 && w.wind > 150
        })
    };
    (6..2000).find(|m| fits(*m)).unwrap()
}

/// Which way the wind blows then, as a step from square to square.
fn wind(g: &Game) -> (i32, i32) {
    let w = ff_weather::at(0, g.w.tick());
    let turn = (i64::from(w.wind_to) * 65536 / (360 * i64::from(ff_weather::DEGREE))) as u16;
    let (x, z) = (sin(turn), cos(turn));
    if x.abs() > z.abs() {
        (x.signum(), 0)
    } else {
        (0, z.signum())
    }
}

/// Ada and Bob of one team and Eve of another in the meadow, with iron at the start of the first team. It is the middle
/// of a summer, or the spring before.
fn meadow(summer: bool, eves: (i32, i32)) -> (Game, [PlayerId; 3]) {
    let mut c = easy_content(true);
    let minute = windy();
    c.balance.insert("season_minutes".into(), if summer { minute as i64 * 2 / 3 } else { 100_000 });
    let place = c.regions.iter().position(|r| r.id == "dyers_meadow").unwrap() as u8;
    let mut land = Land::made_up(4, |_, _| 0);
    land.split_countries(0, place, place);
    let mut pack = Pack::bare(land);
    pack.regions = c.regions.iter().map(|r| r.id.clone()).collect();
    pack.site_kinds = vec!["ore".into()];
    let site = |(n, (x, z))| Site { id: format!("s{n}"), kind: 0, region: 0, x, z, radius_m: 40 };
    pack.sites = [(0, (0, 0)), (1, eves)].map(site).into();
    pack.starts = vec![0, 1];
    pack.resources = vec!["iron_ore_vein".into()];
    pack.deposits = vec![PackDeposit { resource: 0, site: 0, purity_pct: 100, x: 4000, z: 4000 }];
    let mut w = World::new(Arc::new(c.clone()), Arc::new(Map::new(&c, pack).unwrap()), 1).unwrap();
    w.apply(&started(1)).unwrap();
    let all = [("Ada", 0), ("Bob", 0), ("Eve", 1)].map(|(name, team)| w.apply(&join(name, team)).unwrap().unwrap());
    let mut g = Game { w, me: all[0] };
    g.run(minute as u32 * 3600);
    g.conjure(&["oak_log", "plank", "peg"]);
    (g, all)
}

fn lights(g: &mut Game) -> usize {
    g.w.take_events();
    g.place("fire_stack", 4000, 2000, 0);
    g.w.take_events().iter().filter(|e| matches!(e, Event::GrassFire { .. })).count()
}

fn burnt(g: &Game) -> Vec<((i32, i32), u8)> {
    g.w.burnt_around(Pos::new(0, 0, 0), 500_000).collect()
}

fn life(g: &Game, who: PlayerId) -> i64 {
    g.w.fights().hurt(who).map_or(100, |h| h.life / 1000)
}

#[test]
fn it_runs_with_the_wind_and_hurts_who_stays() {
    let (mut g, [ada, bob, _]) = meadow(true, (0, 400_000));
    let (wx, wz) = wind(&g);
    let middle = |n: i32| n * BURN_MM + BURN_MM / 2;
    g.me = bob;
    g.walk(middle(wx * 3), middle(wz * 3));
    g.me = ada;
    g.walk(4000 - wx * 3000 + wz * 3000, 2000 - wz * 3000 + wx * 3000);
    assert_eq!(lights(&mut g), 1);
    assert_eq!(burnt(&g), [((wx, wz), 20)]);
    g.run(60 * 5);
    assert!(burnt(&g).iter().any(|(s, _)| *s == (wx * 2, wz * 2)), "{:?}", burnt(&g));
    assert_eq!(life(&g, bob), 100);
    g.run(60 * 6);
    let hurt = life(&g, bob);
    assert!((75..100).contains(&hurt), "{hurt}");
    // Saved in the middle of it, it goes on alike.
    let mut again = loaded(&g.w, &g.w.sections()).unwrap();
    g.run(60 * 100);
    (0..60 * 100).for_each(|_| again.advance());
    assert!(again.sections() == g.w.sections());
    let all = burnt(&g);
    assert!((20..=48).contains(&all.len()), "{}", all.len());
    let along = |s: &(i32, i32)| s.0 * wx + s.1 * wz;
    assert!(all.iter().all(|(s, _)| along(s) >= 1) && all.iter().any(|(s, _)| along(s) >= 5), "{all:?}");
    // Black ground doesn't burn. Later it is green again.
    g.run(60 * 60 * 5);
    assert!(burnt(&g).iter().all(|(_, left)| *left == 0) && !burnt(&g).is_empty());
    g.run(60 * 1300);
    assert_eq!(burnt(&g), []);
}

#[test]
fn a_floor_across_its_way_stops_it() {
    let (mut g, _) = meadow(true, (0, 400_000));
    let (wx, wz) = wind(&g);
    // round the square that takes fire first
    for (dx, dz) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
        let (x, z) = ((wx + dx) * BURN_MM + 4000, (wz + dz) * BURN_MM + 4000);
        if (wx + dx, wz + dz) != (0, 0) {
            g.walk(x, z - 3000);
            g.conjure(&["plank", "peg"]);
            g.place("plank_floor", x, z, 0);
        }
    }
    g.walk(4000 - wx * 3000, 2000 - wz * 3000 - 1500);
    assert_eq!(lights(&mut g), 1);
    g.run(60 * 40);
    assert_eq!(burnt(&g), [((wx, wz), 0)]);
}

#[test]
fn it_stays_off_the_land_of_others_and_out_of_the_spring() {
    let (g, _) = meadow(true, (0, 400_000));
    let (wx, wz) = wind(&g);
    let eves = (wx * 60_000 + 4000, wz * 60_000 + 4000);
    let (mut g, _) = meadow(true, eves);
    g.walk(4000 - wx * 3000, 2000 - wz * 3000 - 1500);
    assert_eq!(lights(&mut g), 1);
    g.run(60 * 90);
    let all = burnt(&g);
    let far = all.iter().map(|((x, z), _)| x * wx + z * wz).max().unwrap();
    assert!(
        far >= 2 && all.iter().all(|((x, z), _)| { g.w.map().site_at(x * BURN_MM + 4000, z * BURN_MM + 4000).0 == 0 }),
        "{all:?}"
    );
    let (mut g, _) = meadow(false, eves);
    g.walk(4000, -1500);
    assert_eq!(lights(&mut g), 0);
    assert_eq!(burnt(&g), []);
}

#[test]
fn it_takes_no_life_from_another_team_outside_raids() {
    let (mut g, [ada, bob, eve]) = meadow(true, (0, 100_000));
    let (wx, wz) = wind(&g);
    let middle = (wx * BURN_MM + BURN_MM / 2, wz * BURN_MM + BURN_MM / 2);
    g.me = bob;
    g.walk(middle.0, middle.1);
    g.me = eve;
    g.walk(middle.0 + 1000, middle.1);
    g.me = ada;
    g.walk(4000 - wx * 3000, 2000 - wz * 3000 - 1500);
    assert_eq!(lights(&mut g), 1);
    g.run(60 * 5);
    assert!(life(&g, bob) < 100);
    assert_eq!(life(&g, eve), 100);
}
