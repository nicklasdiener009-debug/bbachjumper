//! A chest of the big map that somebody emptied stands open for everybody near it.

mod common;

use common::*;
use ff_api::PlayerCommand;

#[test]
fn both_players_are_told_of_the_chest_that_one_of_them_emptied() {
    let mut s = Stage::with("chests", FAST, easy_content());
    let address = s.invitation();
    let ada = s.join_at(&address, "Ada", 0);
    let bo = s.join_at(&address, "Bo", 0);
    let at = s.map.blocks().spots[0].pos;
    assert!(s.players[ada].client.empty_chests().is_empty());

    // Ada walks south to it, Bo stays behind, too far off to be told.
    go(&mut s, ada, at.x);
    s.players[ada].client.send(walk(0, -127));
    s.until(60, "Ada near it", |s| s.players[ada].client.me().pos.z <= at.z + 500);
    s.players[ada].client.send(walk(0, 0));
    s.act(ada, PlayerCommand::PickUpFind { at });
    s.until(60, "Ada has the goods", |s| !s.players[ada].client.empty_chests().is_empty());
    assert!(s.players[bo].client.empty_chests().is_empty());

    // Bo comes into sight of it, stopping well short.
    go(&mut s, bo, at.x - 30_000);
    s.players[bo].client.send(walk(0, -127));
    s.until(60, "Bo hears of it", |s| !s.players[bo].client.empty_chests().is_empty());
    s.players[bo].client.send(walk(0, 0));
    for who in [ada, bo] {
        assert_eq!(s.players[who].client.empty_chests(), [at]);
    }
}

/// One leads goods in, the other takes the keepsakes out and pays with them.
#[test]
fn a_keepsake_house_serves_the_whole_team() {
    let mut content = easy_content();
    content.balance.insert("keepsake_worth".into(), 20);
    let mut s = Stage::with("keepsakes", FAST, content);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let at = s.players[ada].client.me().pos;
    s.conjure(ada, &["braced_frame", "brick", "linen_cloth", "plank"]);
    s.conjure(bob, &["plank", "cut_stone"]);
    let house = s.players[ada].placing("keepsake_house", at.x, at.z + 7000);
    let house = s.build(ada, house);
    for who in [ada, bob] {
        let put = s.players[who].put(house, "plank", 100);
        s.act(who, put);
    }
    s.until(120, "keepsakes", |s| [ada, bob].iter().all(|p| s.players[*p].inside(house, "keepsake") == 10));
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);
    let item = s.players[bob].item("keepsake");
    s.act(bob, PlayerCommand::Take { entity: house, item, amount: 10 });
    let dial = s.players[bob].placing("sundial", at.x + 3000, at.z - 3000);
    s.build(bob, dial);
    // The bag is told a moment after the building.
    s.until(10, "the dial is paid for", |s| s.players[bob].has("keepsake") == 0);
}

/// Both arrange one chest and their own bags while goods go in and out: nothing comes or goes by
/// it, both see the same order, and it is still there after the server has come back.
#[test]
fn an_arranged_chest_and_bag_lose_nothing_and_stay_arranged() {
    let mut s = Stage::new("arranging", FAST);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    s.conjure(ada, &["plank", "peg", "brick"]);
    let at = s.players[ada].client.me().pos;
    let place = s.players[ada].placing("chest", at.x + 4000, at.z);
    let chest = s.build(ada, place);
    for (item, amount) in [("plank", 5), ("peg", 4), ("brick", 3)] {
        let put = s.players[ada].put(chest, item, amount);
        s.act(ada, put);
    }
    let ids: Vec<_> = ["brick", "peg", "plank"].iter().map(|i| s.players[ada].item(i)).collect();
    s.run(30);
    let kept: Vec<_> = ids.iter().map(|i| s.players[ada].client.bag().get(i).copied()).collect();

    // Bob takes pegs as Ada arranges: both wishes are on their way at once.
    let order = vec![ids[2], ids[0], ids[1]];
    let mine = s.players[ada].client.send(PlayerCommand::Arrange { entity: Some(chest), order: order.clone() });
    let peg = s.players[bob].item("peg");
    let his = s.players[bob].client.send(PlayerCommand::Take { entity: chest, item: peg, amount: 4 });
    s.until(30, "both answered", |s| {
        s.players[ada].answer(mine) == Some(Ok(())) && s.players[bob].answer(his) == Some(Ok(()))
    });
    s.act(ada, PlayerCommand::Arrange { entity: None, order: order.clone() });
    s.run(150);
    for who in [ada, bob] {
        assert_eq!(s.players[who].client.order(chest), order);
        let p = &s.players[who];
        assert_eq!((p.inside(chest, "plank"), p.inside(chest, "peg"), p.inside(chest, "brick")), (5, 0, 3));
    }
    assert_eq!(s.players[bob].has("peg"), 4);
    let now: Vec<_> = ids.iter().map(|i| s.players[ada].client.bag().get(i).copied()).collect();
    assert_eq!(now, kept);
    let slots = |s: &Stage, who: usize| s.players[who].client.slots().to_vec();
    let arranged = slots(&s, ada);
    let filled: Vec<_> = arranged.iter().flatten().map(|stack| stack.item).collect();
    let mut sorted = filled.clone();
    sorted.sort_by_key(|i| order.iter().position(|o| o == i).unwrap_or(order.len()));
    assert_eq!(filled, sorted);
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);

    // A name twice is no order.
    let twice = PlayerCommand::Arrange { entity: Some(chest), order: vec![ids[0], ids[0]] };
    assert!(s.attempt(ada, twice).is_err());

    s.players.clear();
    s.server.take();
    std::thread::sleep(std::time::Duration::from_millis(300));
    s.start(open());
    let ada = s.join("Ada", 0);
    s.until(30, "the chest", |s| s.players[ada].client.machine(chest).is_some());
    assert_eq!(s.players[ada].client.order(chest), order);
    assert_eq!(slots(&s, ada), arranged);
}

/// One limits a chest, the other is stopped by it: both see the same limit, and it is still there
/// after the server has come back.
#[test]
fn a_limit_on_a_chest_holds_for_both_players() {
    let mut s = Stage::new("store_limit", FAST);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    s.conjure(ada, &["plank", "peg", "brick"]);
    let at = s.players[ada].client.me().pos;
    let place = s.players[ada].placing("chest", at.x + 4000, at.z);
    let chest = s.build(ada, place);
    let plank = s.players[ada].item("plank");
    s.act(ada, PlayerCommand::SetStoreLimit { entity: chest, item: Some(plank), most: Some(3) });
    s.until(10, "Bob sees the limit", |s| s.players[bob].client.store_limits(chest) == [(Some(plank), 3)]);
    s.conjure(bob, &["plank"]);
    let put = s.players[bob].put(chest, "plank", 4);
    s.players[bob].client.send(put);
    let put = s.players[bob].put(chest, "plank", 3);
    s.act(bob, put);
    s.until(10, "three of them", |s| [ada, bob].iter().all(|p| s.players[*p].inside(chest, "plank") == 3));
    // The copies are compared with the server once a second.
    s.run(180);
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);
    s.players.clear();
    s.server.take();
    std::thread::sleep(std::time::Duration::from_millis(300));
    s.start(open());
    let cy = s.join("Ada", 0);
    s.until(30, "the limit is kept", |s| s.players[cy].client.store_limits(chest) == [(Some(plank), 3)]);
}

/// One writes on a chest, the other reads it, and it is still there after the server has come back.
#[test]
fn a_label_on_a_chest_is_read_by_both_players() {
    let mut s = Stage::new("store_label", FAST);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    s.conjure(ada, &["plank", "peg", "brick"]);
    let at = s.players[ada].client.me().pos;
    let place = s.players[ada].placing("chest", at.x + 4000, at.z);
    let chest = s.build(ada, place);
    s.act(ada, PlayerCommand::SetStoreLabel { entity: chest, label: "Nails".into() });
    s.until(10, "Bob reads it", |s| s.players[bob].client.store_label(chest) == "Nails");
    let broken = PlayerCommand::SetStoreLabel { entity: chest, label: "two\nlines".into() };
    assert!(s.attempt(bob, broken).is_err());
    // The copies are compared with the server once a second.
    s.run(180);
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);
    s.players.clear();
    s.server.take();
    std::thread::sleep(std::time::Duration::from_millis(300));
    s.start(open());
    let cy = s.join("Ada", 0);
    s.until(30, "the label is kept", |s| s.players[cy].client.store_label(chest) == "Nails");
}
