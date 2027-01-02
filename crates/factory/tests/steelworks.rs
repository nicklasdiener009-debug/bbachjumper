//! Pig iron and steel in one crucible: a full slag tray holds the next batch without losing anything, and changing
//! the recipe back and forth gives nothing for free.

mod common;

use common::assert_conserved;
use common::lab::Lab;
use ff_api::*;
use ff_content::*;
use ff_factory::{Factory, State};

const IT: EntityId = EntityId(1);

/// The crucible with more than enough power, and a tray that holds three batches of slag but not four.
fn works() -> Lab {
    let mut l = Lab::new();
    let wheel = l.c.find_machine("water_wheel").unwrap();
    l.c.machines[usize::from(wheel.0)].generates_w = 1_000_000;
    let slag = l.item("slag");
    l.c.items[usize::from(slag.0)].stack = 7;
    l.f = Factory::new(&l.c, 1);
    l.machine(1, "crucible");
    l.recipe(1, "pig_iron").unwrap();
    l.machine(2, "water_wheel");
    l.shaft(3, (1, 5), (2, 0)).unwrap();
    l
}

fn state(l: &Lab) -> (State, Option<ItemId>) {
    let view = l.f.view(&l.c, IT).unwrap();
    (view.state, view.about)
}

#[test]
fn a_full_slag_tray_holds_the_batch_and_loses_nothing() {
    let mut l = works();
    for (item, n) in [("iron_ore", 24), ("coke", 8), ("limestone", 4)] {
        l.put(1, item, n).unwrap();
    }
    l.run(1200);
    assert_eq!(state(&l), (State::OutputFull, Some(l.item("slag"))));
    let held = ["pig_iron", "slag", "iron_ore", "coke", "limestone"].map(|i| l.count(1, i));
    // The fourth batch is in the crucible, done, and waits for room.
    assert_eq!(held, [15, 6, 0, 0, 0]);
    l.run(1200);
    assert_eq!(["pig_iron", "slag", "iron_ore", "coke", "limestone"].map(|i| l.count(1, i)), held);
    assert_conserved(&l.f, "while it waits");
    l.take(1, "slag", 6).unwrap();
    l.run(1200);
    assert_eq!(["pig_iron", "slag", "iron_ore"].map(|i| l.count(1, i)), [20, 2, 0]);
    assert_conserved(&l.f, "after the tray was emptied");
}

#[test]
fn changing_the_recipe_returns_what_is_inside_and_no_more() {
    let mut l = works();
    for (item, n) in [("iron_ore", 12), ("coke", 4), ("limestone", 2)] {
        l.put(1, item, n).unwrap();
    }
    // In the middle of the first batch.
    l.run(20);
    assert!(l.progress(1).is_some_and(|p| p > 0));
    for _ in 0..3 {
        let back = l.recipe(1, "steel_bar").unwrap();
        l.recipe(1, "pig_iron").unwrap();
        for stack in back {
            l.change(SiteChange::Put { entity: IT, item: stack.item, amount: stack.amount });
        }
        assert_eq!(["iron_ore", "coke", "limestone", "pig_iron"].map(|i| l.count(1, i)), [12, 4, 2, 0]);
        l.run(20);
    }
    l.run(1200);
    assert_eq!(["pig_iron", "slag"].map(|i| l.count(1, i)), [10, 4]);
    assert_conserved(&l.f, "after the changes");
}
