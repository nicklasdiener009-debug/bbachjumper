//! Food and water: they drain in the own world, faster at work; low they cost breath, empty they cost health, and
//! never more than that. Meals, drinks, open water and a Trencher Table fill them.

mod common;

use common::*;
use ff_api::*;
use ff_base::STEPS_PER_SECOND;
use ff_content::Content;
use ff_terrain::{Land, Map, Pack, Site};
use ff_world::World;
use std::sync::Arc;

const MINUTE: u32 = 60 * STEPS_PER_SECOND as u32;

/// Food lasts two minutes, water one.
fn content() -> Content {
    let mut c = easy_content(true);
    c.balance.insert("needs_food_minutes".into(), 2);
    c.balance.insert("needs_water_minutes".into(), 1);
    c.balance.insert("needs_floor_minutes".into(), 1);
    c
}

fn run_steps() -> PlayerCommand {
    PlayerCommand::Move { right: Axis::default(), forward: Axis::new(127), turn: 0, jump: false, sprint: true }
}

#[test]
fn both_drain_and_hard_work_drains_them_twice_as_fast() {
    let mut g = Game::new(content());
    let bo = g.join("Bo", 0);
    assert_eq!((g.w.needs(g.me), g.w.needs(bo)), ((100, 100), (100, 100)));
    g.act(run_steps());
    g.run(MINUTE / 4);
    assert_eq!(g.w.needs(bo), (88, 75), "at rest");
    assert_eq!(g.w.needs(g.me), (75, 50), "running");
}

#[test]
fn a_lean_belly_is_hungry_later() {
    let mut c = content();
    skilled(&mut c);
    let mut g = Game::new(c);
    let bo = g.join("Bo", 0);
    learns(&mut g.w, g.me, &["lean_belly"]);
    g.run(MINUTE / 2);
    let ((food, water), (theirs, drunk)) = (g.w.needs(g.me), g.w.needs(bo));
    let spent = |all: u8| 100 - u32::from(all);
    assert!(spent(food) * 100 <= spent(theirs) * 76 && spent(water) * 100 <= spent(drunk) * 76, "{food} {theirs}");
}

#[test]
fn hunger_costs_breath_and_health_but_never_kills_and_eating_ends_it() {
    let mut g = Game::new(content());
    g.run(MINUTE / 2);
    assert_eq!(g.w.knack(g.me).breath_pct, 100);
    g.run(MINUTE / 4);
    assert!(g.w.needs(g.me).1 <= 25);
    g.run(MINUTE / 8);
    assert_eq!(g.w.knack(g.me).breath_pct, 70);
    g.run(MINUTE * 4);
    assert_eq!(g.w.needs(g.me), (0, 0));
    let life = |g: &Game| g.w.fights().hurt(g.me).map(|h| h.life);
    let full = g.w.fights().rules().life * 1000;
    assert_eq!(life(&g), Some(full * 30 / 100), "sunk to the floor");
    assert!(!g.w.fights().has_fallen(g.me));
    g.run(MINUTE * 2);
    assert_eq!(life(&g), Some(full * 30 / 100), "and no further, and rest heals nothing");

    g.conjure(&["barley_pottage", "trail_tea"]);
    g.act(PlayerCommand::Eat { item: g.item("barley_pottage") });
    g.act(PlayerCommand::Eat { item: g.item("trail_tea") });
    let (food, water) = g.w.needs(g.me);
    assert!((44..=45).contains(&food) && (53..=55).contains(&water), "{food} {water}");
    g.run(MINUTE / 6);
    assert!(life(&g).is_none_or(|l| l > full * 30 / 100), "rest heals again");
    g.assert_balanced();
}

#[test]
fn needs_are_saved_and_an_old_save_begins_full() {
    let mut g = Game::new(content());
    let bo = g.join("Bo", 0);
    g.run(MINUTE / 2);
    let sections = g.w.sections();
    let again = loaded(&g.w, &sections).unwrap();
    assert!(again.sections() == sections);
    assert_eq!(again.needs(bo), (75, 50));
    // as saved before there was food and water
    let old: Vec<_> = sections.into_iter().filter(|s| s.id != 76).collect();
    let old = loaded(&g.w, &old).unwrap();
    assert_eq!((old.needs(g.me), old.needs(bo)), ((100, 100), (100, 100)));
}

#[test]
fn open_water_is_drunk_by_hand_only_where_there_is_some() {
    let c = Arc::new(content());
    let mut pack = Pack::bare(Land::made_up(24, |_, _| 0));
    pack.land.set_water(|x, _| (x > 3000).then_some(30));
    pack.site_kinds = vec!["start".into()];
    pack.sites = vec![Site { id: "here".into(), kind: 0, region: 0, x: 0, z: 0, radius_m: 600 }];
    pack.starts = vec![0];
    let mut g = Game::on(World::new(c.clone(), Arc::new(Map::new(&c, pack).unwrap()), 7).unwrap());
    g.run(MINUTE / 2);
    g.walk(-10_000, 0);
    assert_eq!(g.attempt(PlayerCommand::DrinkWater {}), Err(Refusal::NotPossibleHere {}));
    g.walk(40_000, 0);
    let before = g.w.needs(g.me).1;
    g.act(PlayerCommand::DrinkWater {});
    assert!(g.w.needs(g.me).1 >= before + 24);
    (0..4).for_each(|_| _ = g.attempt(PlayerCommand::DrinkWater {}));
    assert_eq!(g.attempt(PlayerCommand::DrinkWater {}), Err(Refusal::Invalid {}));
}
