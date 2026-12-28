//! Taking down many things at once, and the parcel with what no bag could hold.

mod common;

use common::*;
use ff_api::*;
use ff_base::Section;
use ff_base::{Pos, Rng, Wire};
use std::collections::BTreeMap;

fn many(entities: &[EntityId]) -> PlayerCommand {
    PlayerCommand::RemoveMany { entities: Marked::new(entities).unwrap() }
}

/// Fills the bag with stones.
fn fill(g: &mut Game) {
    while g.w.players().get(g.me).unwrap().bag.slots().iter().any(Option::is_none) {
        g.conjure(&["cut_stone"]);
    }
}

fn take(entity: EntityId, item: ff_content::ItemId, amount: u32) -> PlayerCommand {
    PlayerCommand::Take { entity, item, amount }
}

/// What it costs, out of nothing.
fn afford(g: &mut Game, id: &str) {
    let c = g.w.content().clone();
    let cost = match kind(&c, id) {
        BuildKind::Machine { id } => &c.machine(id).unwrap().build_cost,
        BuildKind::Junction { id } | BuildKind::Vehicle { id } => &c.transport(id).unwrap().build_cost,
        BuildKind::Structure { id } => &c.structure(id).unwrap().build_cost,
    };
    for (item, n) in cost {
        let name = &c.item(*item).unwrap().id;
        while g.has(name) < *n {
            g.conjure(&[name]);
        }
    }
}

fn build(g: &mut Game, id: &str, x: i32, z: i32) -> EntityId {
    afford(g, id);
    g.place(id, x, z, 0)
}

/// Chests and benches in two rows, joined at random by belts and full of goods.
fn factory(seed: u64) -> (Game, Vec<EntityId>) {
    let mut rng = Rng::new(seed, "factory");
    let mut g = Game::new(easy_content(true));
    let (x, z) = (g.pos().x, g.pos().z);
    let mut all = vec![];
    for i in 0..4 {
        g.walk(x + 5000 * i, z);
        let chest = build(&mut g, "chest", x + 5000 * i, z - 4500);
        let id = if rng.below(2) == 0 { "chest" } else { "shaping_bench" };
        let other = build(&mut g, id, x + 5000 * i, z + 4500);
        g.conjure(&["nail", "iron_bar", "plank", "peg", "rope"]);
        g.act(PlayerCommand::Put { entity: chest, item: g.item("nail"), amount: 1 + rng.below(40) as u32 });
        if id == "chest" {
            g.act(PlayerCommand::Put { entity: other, item: g.item("rope"), amount: 1 + rng.below(9) as u32 });
        } else {
            g.act(PlayerCommand::SetRecipe { entity: other, recipe: Some(g.recipe("nail")) });
            g.act(PlayerCommand::Put { entity: other, item: g.item("iron_bar"), amount: 5 });
        }
        if rng.below(3) > 0 {
            g.connect("belt_1", port(chest, 1), port(other, 0));
        }
        all.extend([chest, other]);
        // No begun stacks in the bag, or they would take some of it back.
        let bag: Vec<Stack> = g.w.players().get(g.me).unwrap().bag.slots().iter().flatten().copied().collect();
        for Stack { item, amount } in bag {
            g.act(PlayerCommand::Put { entity: chest, item, amount });
        }
        g.run(rng.below(300) as u32);
    }
    (g, all)
}

#[test]
fn a_full_bag_loses_nothing_and_the_order_does_not_matter() {
    let mut emptied = 0;
    for seed in 0..12 {
        let (mut g, mut all) = factory(seed);
        let lines = |g: &Game| g.w.building().all().count();
        assert!(lines(&g) >= 8);
        let mut mirror = Mirror::new(&g.w);
        mirror.start(&g.w);
        g.w.take_changes();
        fill(&mut g);
        // A belt may be marked together with what it hangs on.
        all.extend(g.w.building().all().map(|(e, _)| e).filter(|e| !all.contains(e)).take(1).collect::<Vec<_>>());
        let mut other = Game { w: g.w.clone(), me: g.me };
        g.act(many(&all));
        let backwards: Vec<EntityId> = all.iter().rev().copied().collect();
        other.act(many(&backwards));
        assert!(g.w.sections() == other.w.sections(), "the order matters");

        assert_eq!((lines(&g), g.w.parcels().len()), (0, 1));
        g.assert_balanced();
        let changes = g.w.take_changes();
        mirror.follow(&g.w, changes);
        let (id, parcel) = g.w.parcels().iter().next().map(|(id, p)| (*id, p.clone())).unwrap();
        assert_eq!((parcel.team, parcel.pos), (TeamId(0), g.pos()));
        assert!(parcel.items.len() > 3, "{:?}", parcel.items);

        // In the save, also in one of many.
        let saved = g.w.sections();
        assert!(saved.iter().any(|s| s.id == 11));
        g.w = loaded(&g.w, &saved).unwrap();
        assert!(g.w.sections() == saved);
        // The bag is still full. Friends help, and the parcel is gone with the last piece.
        let (item, n) = parcel.items.iter().next().map(|(i, n)| (*i, *n)).unwrap();
        assert_eq!(g.attempt(take(id, item, n)), Err(Refusal::NoRoom {}));
        let mut friends = (0..3).map(|i| g.join(&format!("Friend {i}"), 0)).collect::<Vec<_>>();
        let me = g.me;
        for friend in &friends {
            g.me = *friend;
            g.walk(parcel.pos.x, parcel.pos.z);
        }
        g.me = me;
        for (item, mut n) in parcel.items {
            while n > 0 && !friends.is_empty() {
                let part = n.min(g.w.content().item(item).unwrap().stack);
                match g.try_as(friends[0], take(id, item, part)) {
                    Ok(()) => n -= part,
                    Err(why) => {
                        assert_eq!(why, Refusal::NoRoom {});
                        friends.remove(0);
                    }
                }
            }
        }
        g.assert_balanced();
        if friends.is_empty() {
            continue; // too much for all of them
        }
        emptied += 1;
        assert!(g.w.parcels().is_empty());
        // What is heard of the factory (section 62) has its own time to fall silent, and the halls that are still to be
        // looked at (section 81) theirs.
        let count = |sections: &[Section]| sections.iter().filter(|s| s.id != 62 && s.id != 81).count();
        assert_eq!(count(&g.w.sections()), count(&saved) - 1, "without parcels it is a save as before");
        assert_eq!(g.attempt(take(id, item, 1)), Err(Refusal::NoSuchThing {}));
    }
    assert!(emptied > 3, "{emptied}");
}

#[test]
fn two_players_get_the_same_things_once() {
    let mut g = Game::new(easy_content(true));
    let bob = g.join("Bob", 0);
    let (x, z) = (g.pos().x, g.pos().z);
    let all = [0, 4000, 8000].map(|at| build(&mut g, "chest", x + at, z + 4500));
    g.conjure(&["nail"]);
    let nails = g.has("nail");
    g.act(PlayerCommand::Put { entity: all[0], item: g.item("nail"), amount: nails });
    g.act(many(&all[..2]));
    assert_eq!(g.has("nail"), nails);
    assert!(g.w.parcels().is_empty(), "there was room");
    // One of them has gone, so nothing happens at all.
    for command in [many(&all), many(&all[..2])] {
        assert_eq!(g.try_as(bob, command), Err(Refusal::NoSuchThing {}));
    }
    assert!(g.w.building().get(all[2]).is_some());
    assert_eq!(g.try_as(bob, many(&all[2..])), Ok(()));
    g.assert_balanced();
}

#[test]
fn a_refusal_changes_nothing() {
    let mut g = Game::new(easy_content(true));
    let (x, z) = (g.pos().x, g.pos().z);
    let [near, far] = [0, 18_000].map(|at| build(&mut g, "chest", x + at, z + 6000));
    // `attempt` compares the whole state around each refusal.
    assert_eq!(g.attempt(many(&[near, EntityId(999)])), Err(Refusal::NoSuchThing {}));
    let eve = g.join("Eve", 1);
    assert_eq!(g.try_as(eve, many(&[near])), Err(Refusal::NotYours {}));
    g.walk(x - 12_000, z);
    assert_eq!(g.attempt(many(&[near, far])), Err(Refusal::TooFar {}));
    g.walk(x, z);
    g.act(many(&[near, far]));
    g.assert_balanced();
}

#[test]
fn a_team_has_twenty_parcels_and_only_it_can_open_them() {
    let mut g = Game::new(easy_content(true));
    let (ada, bob, eve) = (g.me, g.join("Bob", 0), g.join("Eve", 1));
    let (x, z) = (g.pos().x, g.pos().z);
    fill(&mut g);
    // Bob builds, and Ada, whose bag is full, takes down again.
    let chest = |g: &mut Game| {
        g.me = bob;
        let chest = build(g, "chest", x, z + 4500);
        g.me = ada;
        chest
    };
    for n in 1..=20 {
        let chest = chest(&mut g);
        g.act(many(&[chest]));
        assert_eq!(g.w.parcels().len(), n);
    }
    let last = chest(&mut g);
    assert_eq!(g.attempt(many(&[last])), Err(Refusal::NoRoom {}));
    let (id, item) = g.w.parcels().iter().map(|(id, p)| (*id, *p.items.keys().next().unwrap())).next().unwrap();
    assert_eq!(g.try_as(eve, take(id, item, 1)), Err(Refusal::NotYours {}));
    assert_eq!(g.attempt(take(id, item, 1)), Err(Refusal::NoRoom {}));
    for (item, amount, why) in [
        (item, 0, Refusal::Invalid {}),
        (item, u32::MAX, Refusal::NotEnoughItems {}),
        (g.item("cut_stone"), 1, Refusal::NotEnoughItems {}),
    ] {
        assert_eq!(g.try_as(bob, take(id, item, amount)), Err(why));
    }
    let put = PlayerCommand::Put { entity: id, item: g.item("cut_stone"), amount: 1 };
    assert_eq!(g.attempt(put), Err(Refusal::NoSuchThing {}), "nobody puts anything in");
    // Whoever has room needs no parcel, so for Bob the last one goes too.
    assert_eq!(g.try_as(bob, many(&[last])), Ok(()));
    assert_eq!(g.w.parcels().len(), 20);
    g.me = bob;
    g.walk(x - 9000, z);
    assert_eq!(g.attempt(take(id, item, 1)), Err(Refusal::TooFar {}));
    g.assert_balanced();
}

/// One walks through parcels and builds over them, and still gets at what is inside.
#[test]
fn a_parcel_falls_and_is_never_buried() {
    let mut c = easy_content(true);
    c.balance.insert("away_body_seconds".into(), 1);
    let mut g = Game::new(c);
    let (ada, bob) = (g.me, g.join("Bob", 0));
    let (x, z) = (g.pos().x, g.pos().z);
    fill(&mut g);
    g.me = bob;
    g.walk(x + 9000, z);
    let chest = build(&mut g, "chest", x + 4000, z + 4000);
    // Ada comes back on top of what Bob has built in her place.
    g.w.apply(&leave(ada)).unwrap();
    g.run(120);
    let below = build(&mut g, "chest", x, z);
    g.w.apply(&join("Ada", 0)).unwrap();
    g.me = ada;
    let top = g.w.building().solid(below).unwrap().high.y;
    assert_eq!(g.pos(), Pos::new(x, top, z));
    g.act(many(&[chest]));
    let (id, first) = g.w.parcels().iter().next().map(|(id, p)| (*id, p.clone())).unwrap();
    assert_eq!(first.pos, g.pos());
    g.act(many(&[below]));
    let ground = g.w.map().height(x, z);
    assert!(ground < top);
    assert_eq!(g.w.parcels().values().map(|p| p.pos.y).collect::<Vec<_>>(), [ground; 2]);

    // A hall over them. From its side the middle is too far away.
    g.run(60);
    g.walk(x - 9000, z);
    g.me = bob;
    let item = *first.items.keys().next().unwrap();
    assert_eq!(g.attempt(take(id, item, 1)), Err(Refusal::TooFar {}));
    let hall = build(&mut g, "market_hall", x, z);
    g.act(take(id, item, 1));
    // It holds nothing up, so they stay on the ground when it goes.
    g.act(many(&[hall]));
    assert!(g.w.parcels().values().all(|p| p.pos.y == ground));
    assert_eq!(g.attempt(take(id, item, 1)), Err(Refusal::TooFar {}));
    g.assert_balanced();
}

#[test]
fn horses_and_what_they_carry() {
    let mut g = Game::new(easy_content(true));
    let (x, z) = (g.pos().x, g.pos().z);
    let kind = kind(g.w.content(), "cargo_rope");
    let BuildKind::Vehicle { id } = kind else { panic!() };
    let content = g.w.content().clone();
    for (item, _) in &content.transport(id).unwrap().build_cost {
        g.conjure(&[&content.item(*item).unwrap().id]);
    }
    g.conjure(&["plank", "peg", "rope", "iron_bar", "nail", "timber_beam", "iron_strap"]);
    let pos = floor(&g.w, size(&content, &kind).unwrap(), x, z - 3000, 0);
    g.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) });
    let cart = g.w.animals().all().last().unwrap().0;
    g.act(PlayerCommand::Put { entity: cart, item: g.item("nail"), amount: 7 });
    let chest = g.place("chest", x, z + 6000, 0);
    fill(&mut g);
    g.act(PlayerCommand::Mount { entity: cart });
    assert_eq!(g.attempt(many(&[chest, cart])), Err(Refusal::Busy {}));
    g.act(PlayerCommand::Dismount {});
    g.act(many(&[chest, cart]));
    assert!(g.w.animals().get(cart).is_none() && g.w.building().get(chest).is_none());
    g.assert_balanced();
}

#[test]
fn forged_parcels_are_refused() {
    let (mut g, all) = factory(1);
    fill(&mut g);
    g.act(many(&all[..2]));
    let good = g.w.sections();
    let (id, parcel) = g.w.parcels().iter().next().map(|(id, p)| (*id, p.clone())).unwrap();
    let forged = |id: EntityId, change: &dyn Fn(&mut ff_world::Parcel)| {
        let mut parcel = parcel.clone();
        change(&mut parcel);
        let mut bad = good.clone();
        bad.iter_mut().find(|s| s.id == 11).unwrap().bytes = BTreeMap::from([(id, parcel)]).to_bytes();
        loaded(&g.w, &bad).is_ok()
    };
    let nail = g.item("nail");
    assert!(forged(id, &|_| ()));
    assert!(!forged(all[3], &|_| ()), "the number of a machine");
    assert!(!forged(EntityId(id.0 + 1), &|_| ()), "not given out yet");
    assert!(!forged(id, &|p| p.items.clear()));
    assert!(!forged(id, &|p| {
        p.items.insert(nail, 0);
    }));
    assert!(!forged(id, &|p| {
        p.items.insert(ff_content::ItemId(u16::MAX), 1);
    }));
    assert!(!forged(id, &|p| p.team = TeamId(5)));
    // Any place is fine, however far away or high up.
    assert!(forged(id, &|p| p.pos = Pos::new(i32::MIN, i32::MAX, i32::MAX)));
    let mut bad = good.clone();
    bad.iter_mut().find(|s| s.id == 11).unwrap().bytes.pop();
    assert!(loaded(&g.w, &bad).is_err());

    // Damaged bytes are refused or do no harm.
    let mut rng = Rng::new(7, "damage");
    let mut survived = 0;
    for _ in 0..1500 {
        let mut bad = good.clone();
        let bytes = &mut bad.iter_mut().find(|s| s.id == 11).unwrap().bytes;
        let at = rng.below(bytes.len() as u64) as usize;
        bytes[at] = rng.below(256) as u8;
        let Ok(w) = loaded(&g.w, &bad) else { continue };
        survived += 1;
        assert!(w.sections() == bad);
        let mut g = Game { w, me: g.me };
        for command in [take(id, nail, 1), many(&all[2..4])] {
            let _ = g.w.apply(&Command::Player { player: g.me, command });
        }
        let _ = (g.w.imbalance(), g.w.sections());
    }
    assert!(survived > 50, "{survived}");
}

fn stacks(g: &Game, item: &str) -> Vec<u32> {
    let item = g.item(item);
    let bag = &g.w.players().get(g.me).unwrap().bag;
    bag.slots().iter().flatten().filter(|s| s.item == item).map(|s| s.amount).collect()
}

#[test]
fn a_split_stack_stays_split_and_nothing_is_made() {
    let mut g = Game::new(easy_content(true));
    g.conjure(&["plank", "nail"]);
    let (plank, all) = (g.item("plank"), stacks(&g, "plank")[0]);
    assert!(all > 4, "{all}");
    let split = |stack, amount| PlayerCommand::SplitStack { item: plank, stack, amount };
    for (command, why) in [
        (split(all, 0), Refusal::Invalid {}),
        (split(all, all), Refusal::Invalid {}),
        (split(all, u32::MAX), Refusal::Invalid {}),
        (split(all + 1, 1), Refusal::NotEnoughItems {}),
    ] {
        assert_eq!(g.attempt(command), Err(why));
    }
    g.act(split(all, 2));
    assert_eq!(stacks(&g, "plank"), [all - 2, 2]);
    g.assert_balanced();
    // Sorted and dragged, the stacks stay two.
    let nail = g.item("nail");
    g.act(PlayerCommand::Arrange { entity: None, order: vec![nail, plank] });
    assert_eq!(stacks(&g, "plank"), [all - 2, 2]);
    // What is picked up later fills them; it does not join them.
    g.act(PlayerCommand::DropItems { item: plank, amount: 1 });
    let id = *g.w.parcels().keys().next().unwrap();
    g.act(take(id, plank, 1));
    assert_eq!(stacks(&g, "plank").len(), 2);
    assert_eq!(stacks(&g, "plank").iter().sum::<u32>(), all);
    // And the save keeps them so.
    let saved = g.w.sections();
    g.w = loaded(&g.w, &saved).unwrap();
    assert_eq!(stacks(&g, "plank").len(), 2);
    // With no free slot there is nowhere to put a second stack.
    fill(&mut g);
    let first = stacks(&g, "plank")[0];
    assert_eq!(g.attempt(split(first, 1)), Err(Refusal::NoRoom {}));
}

#[test]
fn what_is_dropped_at_home_is_there_once_for_the_team() {
    let mut g = Game::new(easy_content(true));
    let (bob, eve) = (g.join("Bob", 0), g.join("Eve", 1));
    g.conjure(&["plank", "nail"]);
    let (plank, nail) = (g.item("plank"), g.item("nail"));
    let had = g.has("plank");
    let drop = |item, amount| PlayerCommand::DropItems { item, amount };
    assert_eq!(g.attempt(drop(plank, 0)), Err(Refusal::Invalid {}));
    assert_eq!(g.attempt(drop(plank, had + 1)), Err(Refusal::NotEnoughItems {}));
    assert_eq!(g.attempt(drop(plank, u32::MAX)), Err(Refusal::NotEnoughItems {}));
    g.act(drop(plank, 1));
    g.act(drop(plank, 2));
    g.act(drop(nail, 1));
    // One spot, one parcel.
    assert_eq!(g.w.parcels().len(), 1);
    let (id, parcel) = g.w.parcels().iter().next().map(|(id, p)| (*id, p.clone())).unwrap();
    assert_eq!((parcel.team, parcel.items.get(&plank)), (TeamId(0), Some(&3)));
    assert_eq!(g.has("plank"), had - 3);
    g.assert_balanced();
    let saved = g.w.sections();
    g.w = loaded(&g.w, &saved).unwrap();
    assert!(g.w.sections() == saved);
    assert_eq!(g.try_as(eve, take(id, plank, 1)), Err(Refusal::NotYours {}));
    assert_eq!(g.try_as(bob, take(id, plank, 4)), Err(Refusal::NotEnoughItems {}));
    assert_eq!(g.try_as(bob, take(id, plank, 3)), Ok(()));
    assert_eq!(g.try_as(bob, take(id, plank, 1)), Err(Refusal::NotEnoughItems {}));
    g.assert_balanced();
    // Twenty spots and no more: then nothing leaves the bag.
    let (x, z) = (g.pos().x, g.pos().z);
    for n in 1..20 {
        g.walk(x + 8000 * n, z);
        g.act(drop(plank, 1));
    }
    assert_eq!(g.w.parcels().len(), 20);
    g.walk(x, z + 12_000);
    let had = g.has("plank");
    assert_eq!(g.attempt(drop(plank, 1)), Err(Refusal::NoRoom {}));
    assert_eq!(g.has("plank"), had);
}

#[test]
fn a_team_lays_down_no_more_than_one_bag_holds() {
    let mut g = Game::new(easy_content(true));
    let (bob, eve) = (g.join("Bob", 0), g.join("Eve", 1));
    let stone = g.item("cut_stone");
    let size = g.w.content().item(stone).unwrap().stack;
    let slots = g.w.players().get(g.me).unwrap().bag.slots().len() as u32;
    let drop = |amount| PlayerCommand::DropItems { item: stone, amount };
    let more = |g: &mut Game, n| {
        while g.has("cut_stone") < n {
            g.conjure(&["cut_stone"]);
        }
    };
    for _ in 0..slots {
        more(&mut g, size);
        g.act(drop(size));
    }
    more(&mut g, 1);
    // Neither on the same spot nor on another one.
    assert_eq!(g.attempt(drop(1)), Err(Refusal::NoRoom {}));
    let (x, z) = (g.pos().x, g.pos().z);
    g.walk(x, z + 12_000);
    assert_eq!(g.attempt(drop(1)), Err(Refusal::NoRoom {}));
    assert_eq!(g.w.parcels().len(), 1);
    g.walk(x, z);
    // The other team has a bag of its own.
    let me = g.me;
    g.me = eve;
    g.conjure(&["cut_stone"]);
    g.act(drop(1));
    g.me = me;
    // What a full bag cannot hold still waits in a parcel.
    fill(&mut g);
    g.me = bob;
    let chest = build(&mut g, "chest", x, z + 4500);
    g.me = me;
    g.act(many(&[chest]));
    // With a stack picked up again there is room for as much.
    let id = *g.w.parcels().keys().next().unwrap();
    assert_eq!(g.try_as(bob, take(id, stone, size)), Ok(()));
    g.assert_balanced();
}
