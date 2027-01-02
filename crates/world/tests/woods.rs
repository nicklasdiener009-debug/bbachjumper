//! Trees fall and rocks break, for everybody, and stand again later.

mod common;

use common::*;
use ff_api::{Box3, Event, PlayerCommand, Refusal, Solids};
use ff_base::Pos;
use ff_terrain::{Map, Pack};
use ff_world::World;
use std::sync::Arc;

fn land() -> (Game, Arc<Map>, Pos) {
    let mut content = easy_content(true);
    content.balance.insert("felled_back_minutes".into(), 5);
    let mut map = Map::test_map(&content);
    let start = map.start(ff_api::TeamId(0));
    let (x, z) = (start.x + 4000, start.z + 4000);
    map.plant("dead_tree", x, z);
    map.plant("boulder", x + 6000, z);
    let (content, map) = (Arc::new(content), Arc::new(map));
    let at = map.land().on_ground(x, z);
    (Game::on(World::new(content, map.clone(), 7).unwrap()), map, at)
}

fn stands(w: &World, at: Pos) -> bool {
    let mut met = false;
    let high = at.plus(Pos::new(0, 3000, 0));
    w.cleared().solids(&Box3 { low: at, high }, &mut |_| met = true);
    met
}

#[test]
fn a_tree_falls_for_everybody_after_its_last_piece() {
    let (mut g, _, at) = land();
    let bo = g.join("Bo", 0);
    g.walk(at.x, at.z - 2000);
    let ada = std::mem::replace(&mut g.me, bo);
    g.walk(at.x + 2000, at.z - 3000);
    g.walk(at.x + 2000, at.z);
    g.me = ada;
    g.act(PlayerCommand::Chop { at });
    g.try_as(bo, PlayerCommand::Chop { at }).unwrap();
    g.w.take_events();
    // Four pieces, two from each of them, and half as many again for the one with the last.
    g.run(60 + 10);
    assert!(stands(&g.w, at));
    g.run(60);
    assert!(!stands(&g.w, at));
    let fell: Vec<_> = g.w.take_events().into_iter().filter(|e| matches!(e, Event::Felled { .. })).collect();
    let [Event::Felled { by, pos, turn }] = fell[..] else { panic!("{fell:?}") };
    assert_eq!(pos, at);
    // Away from who had the last piece: Ada stands south of it, Bo east.
    assert!(if by == bo { (190..=194).contains(&turn) } else { turn <= 2 || turn >= 254 }, "{turn}");
    g.run(60 * 5);
    let log = g.item("oak_log");
    let both: u32 = [bo, g.me].iter().map(|p| g.w.players().get(*p).unwrap().bag.count(log)).sum();
    assert_eq!(both, 6, "nobody goes on at what is down");
    assert_eq!(g.attempt(PlayerCommand::Chop { at }), Err(Refusal::NoSuchThing {}));
    g.assert_balanced();

    // It is kept in the save, also when somebody has only begun on one.
    let rock = g.w.map().land().on_ground(at.x + 6000, at.z);
    g.walk(rock.x, rock.z - 2500);
    g.act(PlayerCommand::Chop { at: rock });
    g.run(60 * 2);
    assert_eq!(g.has("limestone"), 2);
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(again.sections(), g.w.sections());
    assert!(!stands(&again, at) && stands(&again, rock));

    // It stands again when its time has come and nobody is near.
    let minutes = g.w.content().balance["felled_back_minutes"] as u32;
    g.run(60 * 60 * minutes);
    assert!(!stands(&g.w, at), "somebody is near");
    for who in [bo, ada] {
        g.me = who;
        g.walk(at.x, at.z - 40_000);
    }
    g.run(60 * 62);
    assert!(stands(&g.w, at));
}

#[test]
fn a_felled_tree_leaves_its_load_in_the_trunk_until_somebody_saws_it() {
    let (mut g, map, at) = land();
    g.walk(at.x, at.z - 2000);
    g.act(PlayerCommand::Chop { at });
    for _ in 0..60 * 10 {
        g.run(1);
        if g.w.felled_around(at, 1000).count() > 0 {
            break;
        }
    }
    // Four pieces by blows, and no trunk goes into the bag with the fall.
    assert_eq!(g.has("oak_log"), 4);
    assert!(g.w.trunk_lies(at));
    g.act(PlayerCommand::StopGathering {});
    // The trunk is still there after a save, and reached along its length.
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(again.sections(), g.w.sections());
    assert!(again.trunk_lies(at));
    let end = map.land().trunk(at, again.felled_around(at, 1000).next().unwrap().1).unwrap().to;
    g.walk(end.x + 1500, end.z);
    g.act(PlayerCommand::Chop { at });
    g.run(60 * 3);
    assert_eq!(g.has("oak_log"), 6, "half as many again were in the trunk");
    assert!(!g.w.trunk_lies(at));
    assert_eq!(g.attempt(PlayerCommand::Chop { at }), Err(Refusal::NoSuchThing {}));
    g.assert_balanced();
}

/// What is built beside a tree keeps a stump, not the blows on one that still stands.
#[test]
fn a_tree_with_something_beside_it_still_heals() {
    let (mut g, _, at) = land();
    g.conjure(&["plank", "peg", "limestone"]);
    g.walk(at.x, at.z - 4000);
    g.place("chest", at.x + 2100, at.z, 0);
    assert!(stands(&g.w, at));
    g.walk(at.x, at.z - 2000);
    g.act(PlayerCommand::Chop { at });
    g.run(60 + 10);
    g.act(PlayerCommand::StopGathering {});
    g.run(60 * 60 * (g.w.content().balance["felled_back_minutes"] as u32 + 2));
    g.walk(at.x, at.z - 2000);
    let had = g.has("oak_log");
    g.act(PlayerCommand::Chop { at });
    g.run(60 * 10);
    assert_eq!(g.has("oak_log") - had, 6, "four from the tree and two from its trunk");
}

#[test]
fn what_is_built_has_no_tree_in_it() {
    let (mut g, _, at) = land();
    g.conjure(&["plank", "peg", "limestone"]);
    g.walk(at.x, at.z - 4000);
    assert!(stands(&g.w, at));
    g.place("chest", at.x, at.z, 0);
    assert_eq!(g.w.felled_around(at, 1000).count(), 1);
    g.run(60 * 60 * (g.w.content().balance["felled_back_minutes"] as u32 + 2));
    assert_eq!(g.w.felled_around(at, 1000).count(), 1, "nor later");
}

/// A bramble, which unlike a tree has no box.
fn bush() -> (Game, Pos) {
    let mut content = easy_content(true);
    content.balance.insert("felled_back_minutes".into(), 1);
    content.balance.insert("tools_needed".into(), 1);
    let test = Map::test_map(&content);
    let start = test.start(ff_api::TeamId(0));
    let (x, z) = (start.x + 4000, start.z + 4000);
    let mut pack = Pack::read(&test.to_pack()).unwrap();
    pack.land.plant("bramble", 0, 0, x, z);
    let map = Arc::new(Map::new(&content, pack).unwrap());
    let at = map.land().on_ground(x, z);
    (Game::on(World::new(Arc::new(content), map, 7).unwrap()), at)
}

#[test]
fn a_bush_is_picked_bare_for_everybody_with_bare_hands_and_grows_again() {
    let (mut g, at) = bush();
    let (ada, bo) = (g.me, g.join("Bo", 0));
    g.walk(at.x, at.z - 2000);
    g.act(PlayerCommand::Chop { at });
    g.run(60 * 6 + 10);
    let berries = g.item("blackberries");
    // Six pieces, and half as many again.
    assert_eq!(g.w.players().get(ada).unwrap().bag.count(berries), 9);
    assert_eq!(g.w.felled_around(at, 1000).count(), 1);
    g.me = bo;
    g.walk(at.x + 1500, at.z - 1500);
    assert_eq!(g.attempt(PlayerCommand::Chop { at }), Err(Refusal::NoSuchThing {}));
    g.assert_balanced();

    for who in [bo, ada] {
        g.me = who;
        g.walk(at.x, at.z - 40_000);
    }
    g.run(60 * 62);
    assert_eq!(g.w.felled_around(at, 1000).count(), 0);
    g.walk(at.x, at.z - 2000);
    g.act(PlayerCommand::Chop { at });
}

#[test]
fn a_bush_that_is_built_over_gives_nothing() {
    let (mut g, at) = bush();
    g.conjure(&["plank", "peg"]);
    g.walk(at.x, at.z - 4000);
    g.place("chest", at.x, at.z, 0);
    g.walk(at.x, at.z - 2000);
    assert_eq!(g.attempt(PlayerCommand::Chop { at }), Err(Refusal::NoSuchThing {}));
}

#[test]
fn a_big_tree_gives_two_players_more_than_a_small_one() {
    let mut content = easy_content(true);
    content.balance.insert("felled_bonus_pct".into(), 0);
    let mut map = Map::test_map(&content);
    let start = map.start(ff_api::TeamId(0));
    let (x, z) = (start.x + 4000, start.z + 4000);
    map.plant_sized("dead_tree", 50, x, z);
    map.plant_sized("dead_tree", 150, x + 8000, z);
    let (content, map) = (Arc::new(content), Arc::new(map));
    let (small, big) = (map.land().on_ground(x, z), map.land().on_ground(x + 8000, z));
    let mut g = Game::on(World::new(content, map, 7).unwrap());
    let bo = g.join("Bo", 0);
    let ada = g.me;
    let log = g.item("oak_log");
    // A dead tree of the usual size gives four: the small one two, the big one six.
    for (who, tree, gives) in [(ada, small, 2), (bo, big, 6)] {
        g.me = who;
        g.walk(tree.x, tree.z - 2000);
        g.act(PlayerCommand::Chop { at: tree });
        g.run(60 * 10);
        assert_eq!(g.w.players().get(who).unwrap().bag.count(log), gives);
        assert_eq!(g.attempt(PlayerCommand::Chop { at: tree }), Err(Refusal::NoSuchThing {}));
    }
    g.assert_balanced();
}

#[test]
fn a_rock_of_its_usual_size_gives_what_the_content_says() {
    // A boulder is nearly as wide as it is high: its box reaching under the ground must not count.
    let mut content = easy_content(true);
    content.balance.insert("felled_bonus_pct".into(), 0);
    let mut map = Map::test_map(&content);
    let start = map.start(ff_api::TeamId(0));
    let (x, z) = (start.x + 4000, start.z + 4000);
    map.plant("boulder", x, z);
    let (content, map) = (Arc::new(content), Arc::new(map));
    let rock = map.land().on_ground(x, z);
    let mut g = Game::on(World::new(content, map, 7).unwrap());
    g.walk(rock.x, rock.z - 2500);
    g.act(PlayerCommand::Chop { at: rock });
    g.run(60 * 20);
    assert_eq!(g.has("limestone"), 10);
    g.assert_balanced();
}
