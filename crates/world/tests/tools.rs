//! From bare hands to the first tools, by the real rule.

mod common;

use common::*;
use ff_api::{CraftAct, GearAct, PlayerCommand, PlayerId, Refusal};
use ff_base::Pos;
use ff_terrain::Map;
use ff_world::World;
use std::sync::Arc;

/// An oak and a boulder near the start, and hands get only what tools let them.
fn land() -> (Game, Pos, Pos) {
    let mut content = easy_content(true);
    content.balance.insert("tools_needed".into(), 1);
    // The test map has no rarer ore than this, so here it is as hard as tin.
    let ore = content.find_item("iron_ore").unwrap();
    content.items[usize::from(ore.0)].by_tool.as_mut().unwrap().level = 2;
    let mut map = Map::test_map(&content);
    let start = map.start(ff_api::TeamId(0));
    let (x, z) = (start.x + 4000, start.z + 4000);
    map.plant("dead_tree", x, z);
    map.plant("boulder", x + 6000, z);
    let (content, map) = (Arc::new(content), Arc::new(map));
    let foot = |x| map.land().on_ground(x, z);
    let (tree, rock) = (foot(x), foot(x + 6000));
    (Game::on(World::new(content, map.clone(), 7).unwrap()), tree, rock)
}

fn has(g: &Game, who: PlayerId, id: &str) -> u32 {
    g.w.players().get(who).unwrap().bag.count(g.item(id))
}

#[test]
fn bare_hands_make_the_first_tools_and_those_fell_and_break() {
    let (mut g, tree, rock) = land();
    let (ada, bo) = (g.me, g.join("Bo", 0));
    g.walk(tree.x, tree.z - 2000);
    g.act(PlayerCommand::Chop { at: tree });
    g.run(60 * 10 + 5);
    assert_eq!((g.has("stick"), g.has("oak_log")), (10, 0), "more sticks than a tree has logs, and it stands");
    assert_eq!(g.w.felled_around(tree, 1000).count(), 0);
    assert_eq!(g.w.tool_used(ada), None);

    g.walk(rock.x, rock.z - 2500);
    g.act(PlayerCommand::Chop { at: rock });
    g.run(60 * 13 + 5);
    assert_eq!((g.has("loose_stone"), g.has("limestone")), (13, 0));
    for id in ["stone_axe", "stone_pick"] {
        let recipe = g.recipe(id);
        g.act(PlayerCommand::CraftByHand { recipe, times: 1 });
        g.run(60 * 8);
    }
    assert_eq!((g.has("stone_axe"), g.has("stone_pick"), g.has("stick"), g.has("loose_stone")), (1, 1, 0, 0));

    // Stone is slower than a piece a second, and Bo beside her still has only his hands.
    g.act(PlayerCommand::Chop { at: rock });
    g.run(30);
    assert_eq!(g.w.tool_used(ada), Some(g.item("stone_pick")));
    g.run(60 * 5 - 20);
    assert_eq!((g.has("limestone"), g.has("loose_stone")), (3, 0));
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(again.sections(), g.w.sections(), "in the middle of a slow piece");
    g.walk(tree.x, tree.z - 2000);
    g.act(PlayerCommand::Chop { at: tree });
    g.me = bo;
    g.walk(tree.x + 1500, tree.z - 1500);
    g.act(PlayerCommand::Chop { at: tree });
    g.run(60 * 9);
    assert_eq!(g.w.felled_around(tree, 1000).count(), 1);
    assert_eq!((has(&g, ada, "oak_log"), has(&g, bo, "oak_log")), (6, 0));
    assert!(has(&g, bo, "stick") > 0);
    g.assert_balanced();
}

#[test]
fn rarer_ore_wants_a_better_pickaxe_and_the_best_one_is_used() {
    let (mut g, ..) = land();
    let ada = g.me;
    let ore = g.item("iron_ore");
    let (deposit, at) = g.deposit(ore).unwrap();
    g.walk(at.x, at.z);
    g.conjure(&["stone_pick"]);
    let mine = |g: &mut Game| {
        g.act(PlayerCommand::Mine { deposit });
        g.run(60 * 5);
    };
    mine(&mut g);
    assert_eq!(g.has("iron_ore"), 0, "too hard for stone");
    assert!(g.has("loose_stone") > 0);
    g.conjure(&["iron_pick"]);
    mine(&mut g);
    let by_iron = g.has("iron_ore");
    assert_eq!(by_iron, 5);
    g.conjure(&["steel_pick"]);
    mine(&mut g);
    assert_eq!(g.w.tool_used(ada), Some(g.item("steel_pick")));
    assert!(g.has("iron_ore") - by_iron >= 7, "{}", g.has("iron_ore"));

    // Who gives the tools away gets none any more, in the middle of it.
    for id in ["stone_pick", "iron_pick", "steel_pick"] {
        let (item, amount) = (g.item(id), g.has(id));
        g.act(PlayerCommand::DropItems { item, amount });
    }
    let had = g.has("iron_ore");
    mine(&mut g);
    assert_eq!(g.has("iron_ore"), had);
    g.assert_balanced();
}

#[test]
fn a_find_is_picked_up_from_an_arms_length_by_one_of_two() {
    let mut g = Game::new(real_content());
    let bo = g.join("Bo", 0);
    let at = g.w.map().blocks().spots[0].pos;
    let take = PlayerCommand::PickUpFind { at };
    assert_eq!(g.attempt(take.clone()), Err(Refusal::TooFar {}));
    g.walk(at.x, at.z - 2200);
    assert!(!g.w.cache_is_empty(at), "out of reach of who only walks by");
    assert_eq!(g.attempt(PlayerCommand::PickUpFind { at: at.plus(Pos::new(1, 0, 0)) }), Err(Refusal::NoSuchThing {}));
    g.act(take.clone());
    assert!(g.w.cache_is_empty(at));
    g.me = bo;
    g.walk(at.x, at.z - 2200);
    assert_eq!(g.attempt(take), Err(Refusal::NoSuchThing {}));
    g.assert_balanced();
}

#[test]
fn a_crafted_hatchet_and_pick_count_by_level_and_pace_in_the_bag_and_on() {
    let (mut g, tree, _) = land();
    let ada = g.me;
    let [hatchet, pick] =
        ["felling_hatchet", "miners_pick"].map(|id| g.w.content().item(g.item(id)).unwrap().tool.unwrap());
    let iron = g.w.content().item(g.item("iron_pick")).unwrap().tool.unwrap();
    assert_eq!((hatchet.level, pick.level), (2, 2));
    assert!(hatchet.pace_pct > iron.pace_pct && pick.pace_pct > iron.pace_pct);

    let ore = g.item("iron_ore");
    let (deposit, at) = g.deposit(ore).unwrap();
    g.walk(at.x, at.z);
    g.conjure(&["stone_pick", "miners_pick"]);
    g.act(PlayerCommand::Mine { deposit });
    g.run(60 * 5);
    assert_eq!(g.w.tool_used(ada), Some(g.item("miners_pick")));
    let in_bag = g.has("iron_ore");
    assert!(in_bag >= 6, "{in_bag}");

    // Put on, it is no longer a good in the bag, and counts the same.
    let item = g.item("miners_pick");
    let make = CraftAct::Make { item, base: 0, parts: vec![], work: [128; 6] };
    g.act(PlayerCommand::Gear { act: GearAct::Craft { act: make } });
    assert_eq!(g.w.pieces(ada).len(), 1);
    for id in ["miners_pick", "stone_pick"] {
        let (item, amount) = (g.item(id), g.has(id));
        g.act(PlayerCommand::DropItems { item, amount });
    }
    g.act(PlayerCommand::Mine { deposit });
    g.run(60 * 5);
    assert_eq!(g.w.tool_used(ada), Some(item));
    assert!(g.has("iron_ore") - in_bag >= 6, "{}", g.has("iron_ore"));
    // no axe: the pick fells nothing
    g.walk(tree.x, tree.z - 2000);
    g.act(PlayerCommand::Chop { at: tree });
    g.run(60 * 3);
    assert_eq!(g.has("oak_log"), 0);
}

/// Two at one rock: who lets go stops in the middle of a stroke and gets nothing for it, and the other goes on.
#[test]
fn letting_go_stops_at_once_and_only_the_own_hands() {
    let (mut g, _, rock) = land();
    let (ada, bo) = (g.me, g.join("Bo", 0));
    g.walk(rock.x, rock.z - 2500);
    g.me = bo;
    g.walk(rock.x + 1000, rock.z - 2500);
    for who in [ada, bo] {
        g.try_as(who, PlayerCommand::Chop { at: rock }).unwrap();
    }
    g.run(60 + 30);
    g.try_as(ada, PlayerCommand::StopGathering {}).unwrap();
    g.run(60 * 3);
    assert_eq!((has(&g, ada, "loose_stone"), has(&g, bo, "loose_stone")), (1, 4));
    // Once more, with nothing to stop, and what was begun before doesn't count.
    g.try_as(ada, PlayerCommand::StopGathering {}).unwrap();
    g.try_as(ada, PlayerCommand::Chop { at: rock }).unwrap();
    g.run(50);
    g.try_as(ada, PlayerCommand::StopGathering {}).unwrap();
    g.run(60);
    assert_eq!(has(&g, ada, "loose_stone"), 1);
    g.assert_balanced();
}

#[test]
fn a_full_bag_begins_no_stroke() {
    let (mut g, _, rock) = land();
    let stone = g.item("loose_stone");
    let stack = g.w.content().item(stone).unwrap().stack;
    g.walk(rock.x, rock.z - 2500);
    g.conjure(&["loose_stone"]);
    while g.w.players().get(g.me).unwrap().bag.slots().iter().any(|s| s.is_none()) {
        g.conjure(&["loose_stone"]);
    }
    // Room for one piece, and for no other.
    while g.has("loose_stone") % stack != stack - 1 {
        let amount = (g.has("loose_stone") % stack + 1) % stack;
        g.act(PlayerCommand::DropItems { item: stone, amount: amount.max(1) });
    }
    let had = g.has("loose_stone");
    g.act(PlayerCommand::Chop { at: rock });
    g.run(60 + 1);
    assert_eq!(g.has("loose_stone"), had + 1);
    g.run(2);
    assert_eq!(g.w.players().gathering(g.me), None, "the next stroke would be for nothing");
    assert_eq!(g.attempt(PlayerCommand::Chop { at: rock }), Err(Refusal::NoRoom {}));
}
