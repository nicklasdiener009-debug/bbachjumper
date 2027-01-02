//! Surplus goods that become keepsakes, and what only keepsakes pay for.

mod common;

use common::*;
use ff_api::*;

const MINUTE: u32 = 60 * 60;

#[test]
fn surplus_becomes_keepsakes_and_they_pay_for_a_sundial() {
    let mut g = Game::new(easy_content(true));
    let worth = u32::try_from(g.w.content().balance["keepsake_worth"]).unwrap();
    g.conjure(&["braced_frame", "brick", "linen_cloth", "plank", "gear_pair", "cut_stone"]);
    let at = g.pos();
    let house = g.place("keepsake_house", at.x + 8000, at.z, 0);
    let pair = g.w.content().item(g.item("gear_pair")).unwrap().value;
    let put = |g: &mut Game, id: &str, amount| {
        let item = g.item(id);
        g.act(PlayerCommand::Put { entity: house, item, amount });
    };

    // Too little stays where it is, however long it lies there.
    put(&mut g, "plank", 100);
    g.run(2 * MINUTE);
    assert_eq!((g.inside(house, "plank"), g.inside(house, "keepsake")), (100, 0));

    // With more, the cheap goods go first and no more than needed.
    let pairs = (2 * worth).div_ceil(pair);
    put(&mut g, "gear_pair", pairs);
    g.run(MINUTE);
    assert_eq!((g.inside(house, "plank"), g.inside(house, "keepsake")), (0, 2));
    assert_eq!(g.inside(house, "gear_pair"), pairs - (2 * worth - 100).div_ceil(pair));
    let saved = g.w.sections();
    assert!(loaded(&g.w, &saved).unwrap().sections() == saved);

    // Keepsakes are never weighed themselves.
    g.run(3 * MINUTE);
    assert_eq!(g.inside(house, "keepsake"), 2);

    assert!(g.try_place("sundial", at.x, at.z + 6000, 0).is_err(), "nothing else pays for it");
    let need = 10 - 2;
    let mut left = (need * worth).div_ceil(pair);
    while left > 0 {
        g.conjure(&["gear_pair"]);
        let now = left.min(g.has("gear_pair"));
        put(&mut g, "gear_pair", now);
        left -= now;
    }
    g.run(MINUTE);
    assert_eq!(g.inside(house, "keepsake"), 10);
    let item = g.item("keepsake");
    // Whoever plays for another team gets none of them.
    let eve = g.join("Eve", 1);
    assert!(g.try_as(eve, PlayerCommand::Take { entity: house, item, amount: 1 }).is_err());
    g.act(PlayerCommand::Take { entity: house, item, amount: 10 });
    g.place("sundial", at.x, at.z + 6000, 0);
    assert_eq!(g.has("keepsake"), 0);
    g.assert_balanced();
}

/// A house that takes only what it is meant to has no room for the keepsake either: then nothing is used up.
#[test]
fn a_house_without_room_for_keepsakes_uses_nothing() {
    let mut g = Game::new(easy_content(true));
    let worth = u32::try_from(g.w.content().balance["keepsake_worth"]).unwrap();
    g.conjure(&["braced_frame", "brick", "linen_cloth", "gear_pair"]);
    let at = g.pos();
    let house = g.place("keepsake_house", at.x + 8000, at.z, 0);
    let pair = g.item("gear_pair");
    let pairs = (2 * worth).div_ceil(g.w.content().item(pair).unwrap().value);
    g.act(PlayerCommand::SetStoreLimit { entity: house, item: Some(pair), most: Some(pairs) });
    g.act(PlayerCommand::SetStoreLimit { entity: house, item: None, most: Some(0) });
    g.act(PlayerCommand::Put { entity: house, item: pair, amount: pairs });
    g.run(3 * MINUTE);
    assert_eq!((g.inside(house, "gear_pair"), g.inside(house, "keepsake")), (pairs, 0));
    g.assert_balanced();
}
