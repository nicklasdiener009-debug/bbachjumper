//! The steam wagon with two players: it stands while its bunker is empty, drives with fuel in it,
//! burns it while somebody sits at the helm, and no item is ever copied or lost.

mod common;

use common::*;
use ff_api::*;

/// Ada at the wagon, Ben in her team.
fn wagon() -> (Game, PlayerId, EntityId) {
    let mut g = Game::new(easy_content(true));
    let ben = g.join("Ben", 0);
    let content = g.w.content();
    let cost = content.transport(content.find_transport("steam_wagon").unwrap()).unwrap().build_cost.clone();
    let needed: Vec<String> = cost.into_iter().map(|(i, _)| content.item(i).unwrap().id.clone()).collect();
    needed.iter().for_each(|id| g.conjure(&[id]));
    g.conjure(&["charcoal"]);
    let at = g.pos();
    let kind = kind(g.w.content(), "steam_wagon");
    let pos = floor(&g.w, size(g.w.content(), &kind).unwrap(), at.x, at.z + 2000, 0);
    g.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) });
    let id = g.w.animals().all().next().expect("no wagon").0;
    g.assert_balanced();
    (g, ben, id)
}

fn drive(g: &mut Game, ticks: u32) {
    for n in 0..ticks {
        // In a wide circle, so that it stays near home and runs into nothing.
        let (right, forward, turn) = (Axis::new(0), Axis::new(127), (n * 40) as u16);
        g.act(PlayerCommand::Move { right, forward, turn, jump: false, sprint: true });
        g.run(1);
    }
}

#[test]
fn it_goes_only_with_fire_and_burns_it_while_somebody_drives() {
    let (mut g, ben, id) = wagon();
    g.act(PlayerCommand::Mount { entity: id });
    assert!(g.try_as(ben, PlayerCommand::Mount { entity: id }).is_err(), "one at the helm");
    let stood = g.w.animals().get(id).unwrap().pos;
    drive(&mut g, 100);
    assert_eq!(g.w.animals().get(id).unwrap().pos, stood, "with an empty bunker");

    let item = g.item("charcoal");
    let had = g.has("charcoal").min(20);
    g.act(PlayerCommand::Put { entity: id, item, amount: had });
    let left = |g: &Game| g.w.animals().get(id).unwrap().luggage.count(item);
    drive(&mut g, 600);
    assert!(g.w.animals().get(id).unwrap().pos.distance(stood) > 3_000, "with fire it drives");
    // One piece lasts 30 s: in 2 minutes four of them, give or take the first.
    drive(&mut g, 6600);
    assert!((3..=5).contains(&(had - left(&g))), "{had} {}", left(&g));
    g.assert_balanced();

    g.act(PlayerCommand::Dismount {});
    let kept = left(&g);
    g.run(1500);
    assert_eq!(left(&g), kept, "nobody at the helm, no fire");
    g.assert_balanced();
}
