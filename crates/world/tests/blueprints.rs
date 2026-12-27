//! Old machines: a team stays by one and has its plan.

mod common;

use common::*;
use ff_api::*;
use ff_base::STEPS_PER_SECOND;
use ff_content::How;
use ff_terrain::{Map, Pack, Place};
use ff_world::World;
use std::sync::Arc;

const SEARCH: u64 = 30 * STEPS_PER_SECOND;

/// The test land with an old machine of this kind where each of two teams begins.
fn land(c: &ff_content::Content, kind: &str) -> Map {
    let mut pack = Pack::read(&Map::test_map(c).to_pack()).unwrap();
    for team in 0..2 {
        let at = Map::test_map(c).start(TeamId(team));
        pack.places.push(Place { kind: kind.into(), x: at.x, z: at.z });
    }
    Map::new(c, pack).unwrap()
}

fn game(kind: &str) -> Game {
    let c = Arc::new(easy_content(false));
    let map = Arc::new(land(&c, kind));
    let mut w = World::new(c, map, 7).unwrap();
    w.apply(&started(1)).unwrap();
    let me = w.apply(&join("Ada", 0)).unwrap().unwrap();
    Game { w, me }
}

fn run(g: &mut Game, steps: u64) {
    (0..steps).for_each(|_| g.w.advance());
}

fn plans(g: &Game, team: u16) -> Vec<String> {
    let t = g.w.progress().team(TeamId(team)).unwrap();
    let found = t.unlocked().iter().filter_map(|u| g.w.content().unlock(*u)).filter(|u| u.how == How::Found);
    found.map(|u| u.id.clone()).collect()
}

#[test]
fn staying_by_an_old_machine_gives_its_plan_once() {
    let mut g = game("ruin");
    assert_eq!(g.w.map().old_machines().count(), 2);
    run(&mut g, SEARCH / 2);
    assert!(plans(&g, 0).is_empty());
    let (_, percent) = g.w.searching(g.me).unwrap();
    assert!((40..=60).contains(&percent), "{percent}");
    g.w.take_events();
    run(&mut g, SEARCH);
    let got = plans(&g, 0);
    assert_eq!(got.len(), 1);
    assert!(got[0].starts_with("find_"), "a ruin gives a way of working: {got:?}");
    assert!(g.w.take_events().iter().any(|e| matches!(e, Event::Unlocked { .. })));
    assert_eq!(g.w.searching(g.me), None);
    run(&mut g, 3 * SEARCH);
    assert_eq!(plans(&g, 0), got, "once");
    assert_eq!(g.w.imbalance(), []);
}

#[test]
fn each_team_searches_for_itself_and_more_hands_are_faster() {
    let mut g = game("wreck");
    g.join("Bob", 0);
    g.join("Cid", 1);
    run(&mut g, SEARCH / 2 + 2 * STEPS_PER_SECOND);
    assert_eq!(plans(&g, 0).len(), 1, "two are twice as fast");
    assert!(plans(&g, 1).is_empty());
    run(&mut g, SEARCH);
    assert_eq!(plans(&g, 1).len(), 1);
}

/// Whoever steers a clockwork spider searches where that is, and not where their body stands.
#[test]
fn a_spider_searches_for_who_steers_it() {
    let mut g = game("ruin");
    g.conjure(&["clockwork_spider"]);
    let (at, away) = (g.pos(), g.pos().z + 20_000);
    g.walk(at.x, away);
    run(&mut g, SEARCH);
    assert!(plans(&g, 0).is_empty() && g.w.searching(g.me).is_none());
    g.act(PlayerCommand::SteerSpider { on: true });
    while g.w.eyes_of(g.me).unwrap().z > at.z {
        let back = Axis::new(-127);
        g.act(PlayerCommand::Move { right: Axis::new(0), forward: back, turn: 0, jump: false, sprint: false });
        g.run(1);
    }
    g.act(stand());
    assert!(g.w.searching(g.me).is_some());
    run(&mut g, SEARCH);
    assert_eq!(plans(&g, 0).len(), 1);
}

#[test]
fn a_search_is_saved_and_goes_on() {
    let mut g = game("old_workshop");
    run(&mut g, SEARCH / 2);
    let sections = g.w.sections();
    let mut back = Game { w: loaded(&g.w, &sections).unwrap(), me: g.me };
    assert!(back.w.sections() == sections);
    run(&mut g, SEARCH);
    run(&mut back, SEARCH);
    assert_eq!(plans(&g, 0).len(), 1);
    assert!(g.w.sections() == back.w.sections());
    // And what was learned stays learned.
    let again = loaded(&back.w, &back.w.sections()).unwrap();
    assert!(again.sections() == back.w.sections());
    assert_eq!(again.searching(back.me), None);
}
