//! The airship with two players: it rises only with fire, hovers, lands where nobody is hurt,
//! lets nobody off in the air, comes down when it is left or runs out, and saves in flight.

mod common;

use common::*;
use ff_api::*;

/// Ada at the airship, Ben in her team.
fn airship() -> (Game, PlayerId, EntityId) {
    let mut g = Game::new(easy_content(true));
    let ben = g.join("Ben", 0);
    let content = g.w.content();
    let cost = content.transport(content.find_transport("airship").unwrap()).unwrap().build_cost.clone();
    let needed: Vec<String> = cost.into_iter().map(|(i, _)| content.item(i).unwrap().id.clone()).collect();
    needed.iter().for_each(|id| g.conjure(&[id]));
    g.conjure(&["charcoal"]);
    let at = g.pos();
    let kind = kind(g.w.content(), "airship");
    let pos = floor(&g.w, size(g.w.content(), &kind).unwrap(), at.x, at.z + 2000, 0);
    g.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) });
    let id = g.w.animals().all().next().expect("no airship").0;
    g.assert_balanced();
    (g, ben, id)
}

fn hold(g: &mut Game, forward: i8, jump: bool, ticks: u32) {
    let (right, forward) = (Axis::new(0), Axis::new(forward));
    g.act(PlayerCommand::Move { right, forward, turn: 0, jump, sprint: false });
    g.run(ticks);
}

fn sink(g: &mut Game, ticks: u32) {
    let none = Axis::new(0);
    g.act(PlayerCommand::Creep { right: none, forward: none, turn: 0 });
    g.run(ticks);
}

fn high(g: &Game, id: EntityId) -> i32 {
    let p = g.w.animals().get(id).unwrap().pos;
    p.y - g.w.map().height(p.x, p.z)
}

#[test]
fn it_flies_on_fire_and_lands_before_anybody_gets_off() {
    let (mut g, ben, id) = airship();
    g.act(PlayerCommand::Mount { entity: id });
    assert!(g.try_as(ben, PlayerCommand::Mount { entity: id }).is_err(), "one at the helm");
    hold(&mut g, 0, true, 100);
    assert!(high(&g, id) < 100, "no fire, no flight");

    let item = g.item("charcoal");
    let had = g.has("charcoal").min(20);
    g.act(PlayerCommand::Put { entity: id, item, amount: had });
    hold(&mut g, 0, true, 600);
    let up = high(&g, id);
    assert!(up > 10_000, "it rises while jump is held: {up}");
    assert!(g.attempt(PlayerCommand::Dismount {}).is_err(), "nobody gets off in the air");
    hold(&mut g, 0, true, 1200);
    assert!((38_000..=43_000).contains(&high(&g, id)), "no higher than its ceiling: {}", high(&g, id));

    let from = g.w.animals().get(id).unwrap().pos;
    hold(&mut g, 127, false, 600);
    let there = g.w.animals().get(id).unwrap().pos;
    assert!(there.distance(from) > 20_000, "it flies on");
    assert!(g.pos().distance(there) < 100, "and takes Ada with it");

    // In flight a world saves and loads as it was.
    let saved = g.w.sections();
    g.w = ff_world::World::from_sections(g.w.content().clone(), g.w.map().clone(), &saved).unwrap();
    assert_eq!(g.w.sections(), saved);

    hold(&mut g, 0, false, 100);
    let hovers = high(&g, id);
    g.run(200);
    assert_eq!(high(&g, id), hovers, "it hovers");
    sink(&mut g, 2400);
    assert!(high(&g, id) < 300, "crouch brings it down: {}", high(&g, id));
    assert_eq!(g.w.animals().health_pct(g.w.content(), id), 100, "landing hurts nothing");
    g.act(PlayerCommand::Dismount {});
    g.assert_balanced();
}

#[test]
fn it_comes_down_without_fuel() {
    let (mut g, _, id) = airship();
    g.act(PlayerCommand::Mount { entity: id });
    let item = g.item("charcoal");
    g.act(PlayerCommand::Put { entity: id, item, amount: 1 });
    hold(&mut g, 0, true, 600);
    assert!(high(&g, id) > 10_000);
    // The piece lasts 20 s.
    hold(&mut g, 0, true, 3000);
    assert!(high(&g, id) < 300, "out of fire it settles: {}", high(&g, id));
    assert_eq!(g.w.animals().health_pct(g.w.content(), id), 100);
    g.assert_balanced();
}
