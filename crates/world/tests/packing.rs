//! Packing lists: saved from the bag, fetched from own chests again, and put back.

mod common;

use common::*;
use ff_api::*;

/// A chest beside the start, and an empty bag.
fn chest(g: &mut Game, east: i32) -> EntityId {
    let (x, z) = (g.pos().x, g.pos().z);
    g.conjure(&["plank", "peg", "oak_log"]);
    let chest = g.place("chest", x + east, z, 0);
    for id in ["plank", "peg", "oak_log"] {
        let amount = g.has(id);
        if amount > 0 {
            g.act(PlayerCommand::DropItems { item: g.item(id), amount });
        }
    }
    chest
}

fn logs(g: &Game, amount: u32) -> Stack {
    Stack { item: g.item("oak_log"), amount }
}

fn has(g: &Game, who: PlayerId) -> u32 {
    g.w.players().get(who).unwrap().bag.count(g.item("oak_log"))
}

/// A list of five logs, and `stock` logs in the chest.
fn with_list(stock: u32) -> (Game, EntityId) {
    let mut g = Game::new(easy_content(true));
    let chest = chest(&mut g, 2500);
    while g.has("oak_log") < 5 {
        g.conjure(&["oak_log"]);
    }
    let more = g.has("oak_log") - 5;
    if more > 0 {
        g.act(PlayerCommand::DropItems { item: g.item("oak_log"), amount: more });
    }
    g.act(PlayerCommand::SavePacking { list: 0 });
    let item = g.item("oak_log");
    g.act(PlayerCommand::Put { entity: chest, item, amount: 5 });
    while g.inside(chest, "oak_log") < stock {
        g.conjure(&["oak_log"]);
        let amount = g.has("oak_log").min(stock - g.inside(chest, "oak_log"));
        g.act(PlayerCommand::Put { entity: chest, item, amount });
    }
    if g.has("oak_log") > 0 {
        g.act(PlayerCommand::DropItems { item, amount: g.has("oak_log") });
    }
    (g, chest)
}

#[test]
fn a_list_is_packed_whole_and_put_back() {
    let (mut g, chest) = with_list(8);
    assert_eq!(g.w.packing_list(g.me, 0), [(g.item("oak_log"), 5)]);
    // More than the list asks for is refused, and so is a list that was never saved.
    let six = vec![logs(&g, 3), logs(&g, 3)];
    assert_eq!(g.attempt(PlayerCommand::Pack { list: 0, take: six }), Err(Refusal::Invalid {}));
    let take = vec![logs(&g, 5)];
    assert_eq!(g.attempt(PlayerCommand::Pack { list: 1, take: take.clone() }), Err(Refusal::Invalid {}));
    assert_eq!((g.has("oak_log"), g.inside(chest, "oak_log")), (0, 8));
    g.act(PlayerCommand::Pack { list: 0, take: take.clone() });
    assert_eq!((g.has("oak_log"), g.inside(chest, "oak_log")), (5, 3));
    // It is all there: nothing more goes in.
    assert_eq!(g.attempt(PlayerCommand::Pack { list: 0, take }), Err(Refusal::Invalid {}));
    g.act(PlayerCommand::Unpack { list: 0, chest });
    assert_eq!((g.has("oak_log"), g.inside(chest, "oak_log")), (0, 8));
    assert_eq!(g.attempt(PlayerCommand::Unpack { list: 0, chest }), Err(Refusal::NoRoom {}));
    g.assert_balanced();
    // Saving an empty bag clears the list.
    g.act(PlayerCommand::SavePacking { list: 0 });
    assert!(g.w.packing_list(g.me, 0).is_empty());
}

#[test]
fn two_players_never_pack_the_same_goods_and_a_list_survives_a_save() {
    let (mut g, near) = with_list(8);
    let ada = g.me;
    let bob = g.join("Bob", 0);
    g.me = bob;
    while g.has("oak_log") < 5 {
        g.conjure(&["oak_log"]);
    }
    g.act(PlayerCommand::SavePacking { list: 2 });
    let (item, amount) = (g.item("oak_log"), g.has("oak_log"));
    g.act(PlayerCommand::DropItems { item, amount });
    // Ada packs first; what Bob was shown is no longer there, and nothing is taken in its place.
    let take = vec![logs(&g, 5)];
    g.try_as(ada, PlayerCommand::Pack { list: 0, take: take.clone() }).unwrap();
    assert_eq!(g.try_as(bob, PlayerCommand::Pack { list: 2, take }), Err(Refusal::NotEnoughItems {}));
    assert_eq!((has(&g, ada), has(&g, bob), g.inside(near, "oak_log")), (5, 0, 3));
    let take = vec![logs(&g, 3)];
    g.try_as(bob, PlayerCommand::Pack { list: 2, take }).unwrap();
    assert_eq!((has(&g, bob), g.inside(near, "oak_log")), (3, 0));
    g.assert_balanced();
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert!(again.sections() == g.w.sections());
    assert_eq!(again.packing_list(ada, 0), g.w.packing_list(ada, 0));
    assert_eq!(again.packing_list(bob, 2).len(), 1);
}

#[test]
fn what_does_not_fit_stays_in_the_bag() {
    let (mut g, near) = with_list(5);
    g.act(PlayerCommand::Pack { list: 0, take: vec![logs(&g, 5)] });
    // Room for two logs only.
    let item = g.item("oak_log");
    g.act(PlayerCommand::SetStoreLimit { entity: near, item: Some(item), most: Some(2) });
    g.act(PlayerCommand::Unpack { list: 0, chest: near });
    assert_eq!((g.has("oak_log"), g.inside(near, "oak_log")), (3, 2));
    assert_eq!(g.attempt(PlayerCommand::Unpack { list: 0, chest: near }), Err(Refusal::NoRoom {}));
    g.assert_balanced();
}

#[test]
fn somebody_of_another_team_gets_nothing_out_of_it() {
    let (mut g, near) = with_list(8);
    let eve = g.join("Eve", 1);
    g.me = eve;
    while g.has("oak_log") < 5 {
        g.conjure(&["oak_log"]);
    }
    g.act(PlayerCommand::SavePacking { list: 0 });
    let (item, amount) = (g.item("oak_log"), g.has("oak_log"));
    g.act(PlayerCommand::DropItems { item, amount });
    let take = vec![logs(&g, 5)];
    assert_eq!(g.attempt(PlayerCommand::Pack { list: 0, take }), Err(Refusal::NotEnoughItems {}));
    assert_eq!(g.attempt(PlayerCommand::Unpack { list: 0, chest: near }), Err(Refusal::NoSuchThing {}));
    assert_eq!(g.inside(near, "oak_log"), 8);
    g.assert_balanced();
}
