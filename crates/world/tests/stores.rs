//! Making from the chests in reach.

mod common;

use common::*;
use ff_api::*;
use ff_content::ItemId;

/// A chest beside the start with so many logs in it, and nothing but that.
fn chest(g: &mut Game, east: i32, logs: u32) -> EntityId {
    let (x, z) = (g.pos().x, g.pos().z);
    g.conjure(&["plank", "peg", "oak_log"]);
    let chest = g.place("chest", x + east, z, 0);
    let (item, amount) = (g.item("oak_log"), logs);
    g.act(PlayerCommand::Put { entity: chest, item, amount });
    for id in ["plank", "peg", "oak_log"] {
        let amount = g.has(id);
        if amount > 0 {
            g.act(PlayerCommand::DropItems { item: g.item(id), amount });
        }
    }
    chest
}

fn has(g: &Game, who: PlayerId, id: &str) -> u32 {
    g.w.players().get(who).unwrap().bag.count(g.item(id))
}

fn planks(g: &Game, times: u16) -> PlayerCommand {
    PlayerCommand::CraftByHand { recipe: g.recipe("plank"), times } // 2 logs, 3 planks
}

#[test]
fn what_the_bag_lacks_comes_out_of_the_chests_in_reach() {
    let mut g = Game::new(easy_content(true));
    let mut mirror = Mirror::new(&g.w);
    mirror.start(&g.w);
    let near = chest(&mut g, 2500, 3);
    let far = chest(&mut g, -3500, 10);
    g.w.take_changes();
    mirror.start(&g.w);
    g.act(planks(&g, 2));
    g.run(20);
    // The goods went straight into the work, out of the nearest.
    assert_eq!((g.has("oak_log"), g.inside(near, "oak_log"), g.inside(far, "oak_log")), (0, 1, 10));
    g.assert_balanced();
    // A save in the middle of it goes on the same way.
    let mut again = loaded(&g.w, &g.w.sections()).unwrap();
    let changes = g.w.take_changes();
    mirror.follow(&g.w, changes);
    for _ in 0..60 * 20 {
        g.w.advance();
        again.advance();
    }
    assert!(again.sections() == g.w.sections());
    let changes = g.w.take_changes();
    mirror.follow(&g.w, changes);
    // The second run took the last one there and one from the other chest.
    assert_eq!((g.has("plank"), g.inside(near, "oak_log"), g.inside(far, "oak_log")), (6, 0, 9));
    g.assert_balanced();
}

#[test]
fn the_bag_goes_first_and_room_counts_here_too() {
    let mut g = Game::new(easy_content(true));
    let near = chest(&mut g, 2500, 10);
    g.act(PlayerCommand::Take { entity: near, item: g.item("oak_log"), amount: 1 });
    g.act(planks(&g, 1));
    g.run(60 * 10);
    assert_eq!((g.has("plank"), g.has("oak_log"), g.inside(near, "oak_log")), (3, 0, 8));
    let amount = 3;
    g.act(PlayerCommand::DropItems { item: g.item("plank"), amount });
    while g.w.players().get(g.me).unwrap().bag.slots().iter().any(Option::is_none) {
        g.conjure(&["cut_stone"]);
    }
    g.act(planks(&g, 1));
    g.run(60 * 10);
    assert_eq!((g.has("plank"), g.inside(near, "oak_log")), (0, 8));
    let (item, amount) = (g.item("cut_stone"), g.w.content().item(g.item("cut_stone")).unwrap().stack);
    g.act(PlayerCommand::DropItems { item, amount });
    g.run(60 * 10);
    assert_eq!((g.has("plank"), g.inside(near, "oak_log")), (3, 6));
    g.assert_balanced();
}

#[test]
fn two_players_never_use_the_same_goods() {
    let mut g = Game::new(easy_content(true));
    let bob = g.join("Bob", 0);
    let near = chest(&mut g, 2500, 3);
    g.act(planks(&g, 1));
    g.try_as(bob, planks(&g, 1)).unwrap();
    g.run(60 * 10);
    assert_eq!((has(&g, g.me, "plank") + has(&g, bob, "plank"), g.inside(near, "oak_log")), (3, 1));
    g.assert_balanced();
    // One more log, brought by whoever was first, and the other one gets theirs.
    let ada = g.me;
    if has(&g, bob, "plank") > 0 {
        g.me = bob;
    }
    g.conjure(&["oak_log"]);
    g.act(PlayerCommand::Put { entity: near, item: g.item("oak_log"), amount: 1 });
    g.run(60 * 10);
    assert_eq!((has(&g, ada, "plank"), has(&g, bob, "plank"), g.inside(near, "oak_log")), (3, 3, 0));
    g.assert_balanced();
}

#[test]
fn only_own_chests_and_only_in_reach() {
    let mut g = Game::new(easy_content(true));
    let near = chest(&mut g, 2500, 10);
    let (x, z) = (g.pos().x, g.pos().z);
    g.walk(x, z - 12_000);
    g.act(planks(&g, 1));
    g.run(60 * 10);
    assert_eq!((g.has("plank"), g.inside(near, "oak_log")), (0, 10));
    // Somebody of another team stands right beside it.
    let (ada, eve) = (g.me, g.join("Eve", 1));
    g.me = eve;
    g.walk(x + 6000, z);
    g.act(planks(&g, 1));
    g.run(60 * 10);
    assert_eq!((has(&g, eve, "plank"), g.inside(near, "oak_log")), (0, 10));
    // It still waited for her who owns it.
    g.me = ada;
    g.walk(x, z - 1000);
    g.run(60 * 10);
    assert_eq!((g.has("plank"), g.inside(near, "oak_log")), (3, 8));
    g.assert_balanced();
}

#[test]
fn a_sword_is_smithed_from_bag_and_chest() {
    let mut g = Game::new(easy_content(true));
    let (x, z) = (g.pos().x, g.pos().z);
    let steel = g.item("steel_bar");
    let what = ff_combat::Smithed::from_number(0).unwrap();
    let cost = what.cost(g.w.content(), 0).unwrap();
    g.conjure(&["plank", "peg"]);
    let near = g.place("chest", x + 2500, z, 0);
    for (item, _) in &cost {
        let id = g.w.content().item(*item).unwrap().id.clone();
        if g.has(&id) == 0 {
            g.conjure(&[&id]);
        }
    }
    let forge = PlayerCommand::Forge { what: 0, parts: 0, work: [0; 6] };
    let need = |item: ItemId| cost.iter().find(|(i, _)| *i == item).map_or(0, |(_, n)| *n);
    assert!(need(steel) > 1);
    // All the steel but one bar lies in the chest, and there one is missing.
    let amount = g.has("steel_bar") - 1;
    g.act(PlayerCommand::Put { entity: near, item: steel, amount });
    g.act(PlayerCommand::Take { entity: near, item: steel, amount: amount - (need(steel) - 2) });
    let rest = g.has("steel_bar") - 1;
    g.act(PlayerCommand::DropItems { item: steel, amount: rest });
    assert_eq!(g.attempt(forge.clone()), Err(Refusal::NotEnoughItems {}));
    g.conjure(&["steel_bar"]);
    g.act(PlayerCommand::Put { entity: near, item: steel, amount: 1 });
    let rest = g.has("steel_bar") - 1;
    g.act(PlayerCommand::DropItems { item: steel, amount: rest });
    g.act(forge);
    assert_eq!((g.has("steel_bar"), g.inside(near, "steel_bar"), g.w.pieces(g.me).len()), (0, 0, 1));
    g.assert_balanced();
}

#[test]
fn a_cart_stop_is_no_chest() {
    let mut g = Game::new(easy_content(true));
    let (x, z) = (g.pos().x, g.pos().z);
    g.conjure(&["braced_frame", "cut_stone", "gear_shaft", "oak_log"]);
    let stop = g.place("cart_stop", x + 7000, z, 0);
    g.act(PlayerCommand::Put { entity: stop, item: g.item("oak_log"), amount: 4 });
    let amount = g.has("oak_log");
    g.act(PlayerCommand::DropItems { item: g.item("oak_log"), amount });
    g.act(planks(&g, 1));
    g.run(60 * 10);
    assert_eq!((g.has("plank"), g.inside(stop, "oak_log")), (0, 4));
}

#[test]
fn jobs_keep_their_order() {
    let mut g = Game::new(easy_content(true));
    let near = chest(&mut g, 2500, 7);
    g.act(planks(&g, 3));
    g.act(PlayerCommand::CraftByHand { recipe: g.recipe("peg"), times: 1 });
    // Pegs could be made of the first planks by then, but they come last.
    for _ in 0..60 * 30 {
        g.run(1);
        if g.has("peg") == 0 && g.inside(near, "oak_log") > 1 {
            assert_eq!(
                g.w.players().crafting(g.me).next(),
                Some((g.recipe("plank"), g.w.players().crafting(g.me).next().unwrap().1))
            );
        }
    }
    assert_eq!((g.has("plank"), g.has("peg"), g.inside(near, "oak_log")), (7, 8, 1));
    g.assert_balanced();
}

#[test]
fn nothing_comes_out_of_a_chest_with_a_weapon_in_hand() {
    let mut g = Game::new(easy_content(true));
    let bob = g.join("Bob", 0);
    let near = chest(&mut g, 2500, 1);
    g.act(planks(&g, 1));
    g.act(PlayerCommand::Draw {});
    // The second log arrives while she stands ready.
    let ada = g.me;
    g.me = bob;
    g.conjure(&["oak_log"]);
    g.act(PlayerCommand::Put { entity: near, item: g.item("oak_log"), amount: 1 });
    g.me = ada;
    g.run(60 * 10);
    assert_eq!((g.has("plank"), g.inside(near, "oak_log")), (0, 2));
    g.act(PlayerCommand::Sheathe {});
    g.run(60 * 10);
    assert_eq!((g.has("plank"), g.inside(near, "oak_log")), (3, 0));
}

/// Chests that stand side by side work as one: what lies in the far one of a row is there for whoever reaches the
/// first. A chest that stands apart is not.
#[test]
fn chests_side_by_side_work_as_one() {
    let mut g = Game::new(easy_content(true));
    g.conjure(&["plank", "peg", "oak_log"]);
    let (x, z) = (g.pos().x, g.pos().z);
    // A row a little north of the way; each chest is three metres wide. Hands reach six metres, so only the
    // first two of the row, and the third is 7.5 m off.
    let mut row = vec![];
    for east in [0, 4500, 9000, 17_000] {
        g.walk(x + east, z);
        g.conjure(&["plank", "peg", "oak_log"]);
        row.push(g.place("chest", x + east, z + 3000, 0));
    }
    let (far, apart) = (row[2], row[3]);
    for (store, stand, amount) in [(apart, 17_000, 6), (far, 9000, 4)] {
        g.walk(x + stand, z);
        g.act(PlayerCommand::Put { entity: store, item: g.item("oak_log"), amount });
    }
    for id in ["plank", "peg", "oak_log"] {
        let amount = g.has(id);
        if amount > 0 {
            g.act(PlayerCommand::DropItems { item: g.item(id), amount });
        }
    }
    g.walk(x, z);
    g.act(planks(&g, 3)); // 6 logs, of which the row has 4
    g.run(60 * 20);
    assert_eq!((g.has("plank"), g.inside(far, "oak_log")), (6, 0));
    assert_eq!(g.inside(apart, "oak_log"), 6);
    g.assert_balanced();
}
