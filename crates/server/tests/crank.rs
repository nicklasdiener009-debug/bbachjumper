//! The hand crank with two players: it turns the bench only while one of them holds it.

mod common;

use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_server::Options;
use std::time::Duration;

#[test]
fn one_cranks_and_the_other_sees_the_bench_work() {
    let mut s = Stage::new("crank", FAST);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let at = s.players[ada].client.me().pos;
    let crank = build_paid(&mut s, ada, "hand_crank", at.x + 1500, at.z + 5500);
    // Held at once, before anything else has happened to it: it stays held.
    s.act(ada, PlayerCommand::Crank { machine: crank, on: true });
    s.run(40);
    assert_eq!(s.server().game().world.factory().water(&s.content, crank), Some(101));
    s.act(ada, PlayerCommand::Crank { machine: crank, on: false });
    // A bench beside it, joined by a shaft.
    let bench = build_paid(&mut s, ada, "shaping_bench", at.x - 3000, at.z + 5500);
    let kind = s.content.find_transport("shaft_1").unwrap();
    for (item, n) in s.content.transport(kind).unwrap().build_cost.clone() {
        let item = s.content.item(item).unwrap().id.clone();
        while s.players[ada].has(&item) < 3 * n {
            s.conjure(ada, &[&item]);
        }
    }
    let (from, to) = (PortRef { entity: crank, port: 0 }, PortRef { entity: bench, port: 3 });
    s.build(ada, PlayerCommand::PlaceLine { kind, from, to, via: vec![] });
    let recipe = s.content.find_recipe("plank").unwrap();
    s.act(ada, PlayerCommand::SetRecipe { entity: bench, recipe: Some(recipe) });
    s.conjure(ada, &["oak_log"]);
    let put = s.players[ada].put(bench, "oak_log", s.players[ada].has("oak_log").min(4));
    s.act(ada, put);
    let planks = |s: &Stage| s.players[bob].inside(bench, "plank");
    s.run(200);
    assert_eq!(planks(&s), 0, "nothing turns it yet");
    assert_eq!(s.attempt(ada, PlayerCommand::Crank { machine: crank, on: true }), Ok(()));
    s.run(20);
    // The other player can't take it over, and what they let go is not theirs.
    assert_eq!(s.attempt(bob, PlayerCommand::Crank { machine: crank, on: true }), Err(Refusal::Busy {}));
    assert_eq!(s.attempt(bob, PlayerCommand::Crank { machine: crank, on: false }), Ok(()));
    s.run(400);
    let made = planks(&s);
    assert!(made > 0, "the bench works while the crank is held");
    s.act(ada, PlayerCommand::Crank { machine: crank, on: false });
    s.run(20);
    let stopped = planks(&s);
    s.run(400);
    assert_eq!(planks(&s), stopped, "let go, it stops");
    // Walking off lets it go.
    s.act(ada, PlayerCommand::Crank { machine: crank, on: true });
    walk_to(&mut s, ada, Pos::new(at.x - 12_000, at.y, at.z + 9000));
    s.run(20);
    let stopped = planks(&s);
    s.run(400);
    assert_eq!(planks(&s), stopped, "walking off lets it go");
    assert_eq!(s.attempt(ada, PlayerCommand::Crank { machine: crank, on: true }), Err(Refusal::TooFar {}));
    // A hand that is gone holds nothing, also after the server has stood still meanwhile.
    walk_to(&mut s, ada, Pos::new(at.x, at.y, at.z));
    s.act(ada, PlayerCommand::Crank { machine: crank, on: true });
    let address = s.server().address();
    s.server.take();
    std::thread::sleep(Duration::from_millis(300));
    s.start(Options { listen: address, ..open() });
    s.run(200);
    let stopped = planks(&s);
    s.run(400);
    assert_eq!(planks(&s), stopped, "nobody is back to hold it for the one who left");
    assert_eq!(s.attempt(bob, PlayerCommand::Crank { machine: crank, on: true }), Ok(()));
    s.act(bob, PlayerCommand::Crank { machine: crank, on: false });
    // A copy of the site stays the server's.
    s.run(100);
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);
}
