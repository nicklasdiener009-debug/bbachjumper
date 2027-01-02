//! Armour for the further places. The goods are data that may not be there yet, so the test adds them to a copy.

mod common;

use common::*;
use ff_api::*;
use ff_combat::{worn_as, Smithed};

#[test]
fn plate_for_shoulders_and_feet_is_smithed_worn_and_saved() {
    let mut g = Game::new(with_plate());
    let bob = g.join("Bob", 0);
    let shoulders = Smithed::Armour { part: 3, make: 3 };
    let feet = Smithed::Armour { part: 7, make: 3 };
    assert_eq!((shoulders.number(), feet.number()), (31, 47));
    for who in [g.me, bob] {
        g.me = who;
        for what in [shoulders, feet] {
            for (item, _) in what.cost(g.w.content(), 0).unwrap() {
                let id = g.w.content().item(item).unwrap().id.clone();
                if g.has(&id) == 0 {
                    g.conjure(&[&id]);
                }
            }
            g.act(PlayerCommand::Forge { what: what.number(), parts: 0, work: [0; 6] });
        }
        let gear = g.w.fights().gear(who);
        assert_eq!((gear.armour, gear.worn(3), gear.worn(7)), ([0; 3], worn_as(3, 0), worn_as(3, 0)));
        assert_eq!(g.w.wears(who).iter().map(|(place, _)| *place).collect::<Vec<_>>(), [5, 9]);
    }
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(again.sections(), g.w.sections());
    assert_eq!(again.fights().gear(bob), g.w.fights().gear(bob));
    // Taken off, it stays theirs and counts no longer.
    let tag = g.w.wears(bob).iter().find(|(place, _)| *place == 9).unwrap().1.works.tag;
    g.me = bob;
    g.act(PlayerCommand::Gear { act: GearAct::Craft { act: CraftAct::Wear { piece: tag, on: false } } });
    assert_eq!(
        (g.w.fights().gear(bob).worn(3), g.w.fights().gear(bob).worn(7), g.w.pieces(bob).len()),
        (0, worn_as(3, 0), 2)
    );
    g.assert_balanced();
}

#[test]
fn armour_for_a_further_place_goes_on_as_it_comes_from_the_bag() {
    let mut g = Game::new(with_plate());
    let bob = g.join("Bob", 0);
    let don = |item| PlayerCommand::Gear { act: GearAct::Craft { act: CraftAct::Don { item } } };
    let shoes = g.item("plate_sabatons");
    assert_eq!(g.attempt(don(shoes)), Err(Refusal::NotEnoughItems {}));
    g.conjure(&["plate_sabatons"]);
    let had = g.has("plate_sabatons");
    g.act(PlayerCommand::Keep { item: shoes, mark: 2 });
    assert_eq!(g.attempt(don(shoes)), Err(Refusal::Locked {}));
    g.act(PlayerCommand::Keep { item: shoes, mark: 0 });
    g.act(don(shoes));
    assert_eq!((g.has("plate_sabatons"), g.w.fights().gear(g.me).worn(7)), (had - 1, worn_as(3, 0)));
    assert_eq!((g.w.pieces(bob).len(), g.w.fights().gear(bob).worn(7)), (0, 0));
    let saved = g.w.sections();
    g.w = loaded(&g.w, &saved).unwrap();
    assert_eq!((g.w.sections(), g.w.fights().gear(g.me).worn(7)), (saved, worn_as(3, 0)));
    g.assert_balanced();
}
