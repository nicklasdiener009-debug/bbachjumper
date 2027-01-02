//! Things that are marked in a bag: a locked one is not dropped, used up or put away.

mod common;

use common::*;
use ff_api::*;
use ff_content::Form;
use ff_terrain::Map;
use ff_world::World;
use std::sync::Arc;

fn keep(item: ff_content::ItemId, mark: u8) -> PlayerCommand {
    PlayerCommand::Keep { item, mark }
}

#[test]
fn a_locked_thing_stays_where_it_is_and_only_for_who_locked_it() {
    let mut g = Game::new(easy_content(true));
    let (ada, bob) = (g.me, g.join("Bob", 0));
    let plank = g.item("plank");
    g.conjure(&["plank", "peg"]);
    let at = g.pos();
    let chest = g.place("chest", at.x + 4000, at.z, 0);
    g.conjure(&["plank"]);
    let had = g.has("plank");
    assert_eq!(g.attempt(keep(plank, 3)), Err(Refusal::Invalid {}));
    g.act(keep(plank, 1));
    // A favourite is only shown: it can still go.
    g.act(PlayerCommand::DropItems { item: plank, amount: 1 });
    g.act(keep(plank, 2));
    assert_eq!(g.attempt(PlayerCommand::DropItems { item: plank, amount: 1 }), Err(Refusal::Locked {}));
    let put = PlayerCommand::Put { entity: chest, item: plank, amount: 1 };
    assert_eq!(g.attempt(put.clone()), Err(Refusal::Locked {}));
    assert_eq!(g.has("plank"), had - 1);
    // Nor is it offered to somebody in a trade.
    let offer = PlayerCommand::DealOffer { with: bob, goods: [(plank, 1)].into() };
    assert_eq!(g.attempt(offer), Err(Refusal::Locked {}));
    // A job by hand that needs it waits, and takes nothing.
    let solid = |i| g.w.content().item(i).is_some_and(|i| i.form == Form::Solid);
    let (id, recipe) =
        g.w.content()
            .recipes
            .iter()
            .enumerate()
            .find(|(_, r)| {
                r.by_hand
                    && matches!(r.inputs[..], [(item, n)] if item == plank && n < had)
                    && r.outputs.iter().all(|o| solid(o.0))
            })
            .map(|(k, r)| (ff_content::RecipeId(k as u16), r.clone()))
            .expect("a recipe from planks");
    let made = g.w.content().item(recipe.outputs[0].0).unwrap().id.clone();
    let before = g.has(&made);
    g.act(PlayerCommand::CraftByHand { recipe: id, times: 1 });
    g.run(2000);
    assert_eq!((g.has("plank"), g.has(&made)), (had - 1, before));
    // Bob's planks are not locked, and Bob does not see Ada's marks.
    g.me = bob;
    assert_eq!(g.w.marks(bob).count(), 0);
    g.conjure(&["plank"]);
    g.act(put);
    // The lock is still there after loading.
    let saved = g.w.sections();
    g.w = loaded(&g.w, &saved).unwrap();
    assert_eq!(g.w.sections(), saved);
    g.me = ada;
    assert_eq!(g.attempt(PlayerCommand::DropItems { item: plank, amount: 1 }), Err(Refusal::Locked {}));
    // Unlocked, the waiting job goes on, and nothing is kept for the mark.
    g.act(keep(plank, 0));
    g.run(2000);
    assert!(g.has(&made) > before);
    assert_eq!(g.w.marks(g.me).count(), 0);
    g.assert_balanced();
}

#[test]
fn on_an_expedition_a_locked_thing_is_not_dropped_but_may_be_pocketed() {
    let c = real_content();
    let map = Arc::new(Map::test_map(&c));
    let mut w = World::new(Arc::new(c), map, 7).unwrap();
    act(&mut w, &started(1)).unwrap();
    act(&mut w, &Command::Server { command: ServerCommand::OpenRound { size: Size::Duo {} } }).unwrap();
    let mut all = vec![];
    for (n, name) in ["Ada", "Eve"].into_iter().enumerate() {
        let player = act(&mut w, &join(name, n as u16)).unwrap().unwrap();
        let plank = w.content().find_item("plank").unwrap();
        let group = vec![Arrival {
            player,
            trip: TripId { home: 1, epoch: 1, counter: n as u32 + 1 },
            goods: [(plank, 10)].into(),
        }];
        act(&mut w, &Command::Server { command: ServerCommand::Admit { group } }).unwrap();
        all.push(player);
    }
    let mut g = Game { w, me: all[0] };
    g.run(1);
    let plank = g.item("plank");
    g.act(keep(plank, 2));
    assert_eq!(g.attempt(PlayerCommand::DropItems { item: plank, amount: 3 }), Err(Refusal::Locked {}));
    assert_eq!((g.has("plank"), g.w.dropped().count()), (10, 0));
    g.act(PlayerCommand::Pocket { item: plank, amount: 1, out: false });
    assert_eq!(g.has("plank"), 9);
    // Eve has not locked hers.
    g.me = all[1];
    g.act(PlayerCommand::DropItems { item: plank, amount: 3 });
    g.me = all[0];
    assert_eq!(g.attempt(PlayerCommand::DropItems { item: plank, amount: 1 }), Err(Refusal::Locked {}));
    g.assert_balanced();
}
