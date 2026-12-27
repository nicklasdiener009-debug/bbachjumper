//! Food and water for two: a Trencher Table that serves both, a drink from the open water, and both hear of their own.

mod common;

use common::*;
use ff_client_core::{key, Fingers, Use};
use ff_protocol::Doing;
use ff_terrain::{Land, Map, Pack, Site};

fn content() -> ff_content::Content {
    let mut c = easy_content();
    // one minute, so that the test need not wait an hour
    c.balance.insert("needs_food_minutes".into(), 1);
    c.balance.insert("needs_water_minutes".into(), 1);
    c
}

#[test]
fn a_table_serves_both_and_they_see_each_other_eat() {
    let mut s = Stage::with("trencher", FAST, content());
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let at = s.players[ada].client.me().pos;
    s.conjure(ada, &["plank", "peg", "barley_bread", "small_beer"]);
    let table = s.players[ada].placing("trencher_table", at.x + 2500, at.z);
    let table = s.build(ada, table);
    for who in [ada, bob] {
        s.until(60, "hungry", |s| s.players[who].client.needs().0 < 60);
    }
    for (good, amount) in [("barley_bread", 20), ("small_beer", 20)] {
        let put = s.players[ada].put(table, good, amount);
        s.act(ada, put);
    }
    // Both are hungry and thirsty at once: the beer helps both at a time, later the bread helps more.
    let taken = |s: &Stage, good| 20 - s.players[bob].inside(table, good);
    let other = s.players[bob].client.me().player.unwrap();
    s.until(30, "Ada sees Bob drink", |s| {
        let others = s.players[ada].client.others();
        others.iter().any(|o| o.player == other && o.does.doing == Doing::Drinking {})
    });
    s.until(30, "a beer each", |s| taken(s, "small_beer") == 2);
    s.until(30, "filled", |s| {
        [ada, bob].iter().all(|p| {
            let (food, water) = s.players[*p].client.needs();
            food > 60 && water > 60
        })
    });
    s.until(60, "bread too", |s| taken(s, "barley_bread") >= 2);
    for who in [ada, bob] {
        s.assert_mirrors(who, 1);
    }
}

#[test]
fn both_drink_from_the_water_with_the_use_key() {
    let content = content();
    let mut pack = Pack::bare(Land::made_up(24, |_, _| 0));
    pack.land.set_water(|_, _| Some(20));
    pack.site_kinds = vec!["start".into()];
    pack.sites = vec![Site { id: "here".into(), kind: 0, region: 0, x: 0, z: 0, radius_m: 600 }];
    pack.starts = vec![0];
    let map = Map::new(&content, pack).unwrap();
    let mut s = Stage::on("drinking", FAST, content, map);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    for (who, other) in [(ada, bob), (bob, ada)] {
        s.until(60, "thirsty", |s| s.players[who].client.needs().1 < 50);
        let before = s.players[who].client.needs().1;
        // the use key, looking level with nothing else to use
        let feet = s.players[who].client.me().feet;
        let fingers = Fingers { held: key::USE, pressed: key::USE, raise: 0 };
        let eye = [feet[0], feet[1] + 1700.0, feet[2]];
        let sight = s.players[who].client.handle(eye, [0.0, -400.0, 2000.0], Some(fingers), 0.0).0;
        assert_eq!(sight.use_would, Use::Drink);
        let player = s.players[who].client.me().player.unwrap();
        s.until(20, "seen drinking", |s| {
            let others = s.players[other].client.others();
            others.iter().any(|o| o.player == player && o.does.doing == Doing::Drinking {})
        });
        s.until(20, "told", |s| s.players[who].client.needs().1 > before + 15);
    }
}
