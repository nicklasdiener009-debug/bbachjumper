mod common;

use common::*;
use ff_api::{PlayerId, Refusal, Stack, TeamId};
use ff_base::{Pos, Reader, Rng};
use ff_content::{Content, ItemId, RecipeId};
use ff_players::{Bag, Done, Input, Players, BAG_SLOTS};
use std::collections::BTreeMap;

fn item(c: &Content, id: &str) -> ItemId {
    c.find_item(id).unwrap()
}
fn stack(item: ItemId, amount: u32) -> Stack {
    Stack { item, amount }
}
fn read(c: &Content, bytes: &[u8]) -> Result<Players, ff_base::Bad> {
    let mut r = Reader::new(bytes);
    let p = Players::read(c, 1, &mut r)?;
    r.end().map(|()| p)
}
fn bytes(p: &Players) -> Vec<u8> {
    let mut out = vec![];
    p.write(&mut out);
    out
}
fn steps(p: &mut Players, c: &Content, n: u32) -> Vec<Done> {
    (0..n).flat_map(|_| p.step(c, &BTreeMap::new(), &Slope(0), &(), &|_, _, _| 100)).collect()
}

#[test]
fn joining_and_coming_back() {
    let mut p = Players::new();
    let at = Pos::new(1000, 0, 0);
    let a = p.join("Änne", TeamId(1), at, 4).unwrap();
    assert_eq!(p.join("Änne", TeamId(1), at, 4), Err(Refusal::Busy {}));
    let other = p.join("Änne", TeamId(2), at, 4).unwrap();
    assert_ne!(a, other);
    for name in ["", "a\nb", "\u{7f}", &"x".repeat(25)] {
        assert_eq!(p.join(name, TeamId(1), at, 4), Err(Refusal::Invalid {}));
    }
    for name in ["b", "c", &"ä".repeat(24)] {
        p.join(name, TeamId(1), at, 4).unwrap();
    }
    assert_eq!(p.join("e", TeamId(1), at, 4), Err(Refusal::NoRoom {}));
    p.leave(a).unwrap();
    // Those who left still belong to the team, and can't do anything.
    assert_eq!(p.join("e", TeamId(1), at, 4), Err(Refusal::NoRoom {}));
    assert_eq!(p.leave(a), Err(Refusal::NotInGame {}));
    assert_eq!(p.set_input(a, Input::default()), Err(Refusal::NotInGame {}));
    assert_eq!(p.mine(a, ItemId(0)), Err(Refusal::NotInGame {}));
    assert_eq!(p.leave(PlayerId(99)), Err(Refusal::NotInGame {}));
    assert!(p.get(PlayerId(99)).is_none() && p.bag_mut(PlayerId(99)).is_none());
    assert_eq!(p.join("Änne", TeamId(1), Pos::new(9, 9, 9), 4), Ok(a));
    assert_eq!(p.get(a).unwrap().pos, at, "in the old body");
    assert_eq!(p.all().count(), 5);
}

#[test]
fn bags_take_all_or_nothing() {
    let c = content();
    let (plank, rope) = (item(&c, "plank"), item(&c, "rope"));
    let full = c.item(plank).unwrap().stack;
    let mut bag = Bag::new(3);
    bag.add(&c, &[stack(plank, full + 1), stack(rope, 1)]).unwrap();
    assert_eq!(bag.slots(), [Some(stack(plank, full)), Some(stack(plank, 1)), Some(stack(rope, 1))]);
    let before = bag.clone();
    assert!(bag.fits(&c, &[stack(plank, full - 1)]) && !bag.fits(&c, &[stack(plank, full)]));
    assert_eq!(bag.add(&c, &[stack(rope, 1), stack(plank, full)]), Err(Refusal::NoRoom {}));
    assert_eq!(bag.add(&c, &[stack(plank, u32::MAX)]), Err(Refusal::NoRoom {}));
    assert_eq!(bag.take(&vec![(rope, 1), (plank, full), (plank, 2)]), Err(Refusal::NotEnoughItems {}));
    assert_eq!(bag.take(&vec![(plank, u32::MAX), (plank, u32::MAX)]), Err(Refusal::NotEnoughItems {}));
    assert_eq!(bag, before);
    bag.take(&vec![(plank, 1), (plank, full), (rope, 0)]).unwrap();
    assert_eq!((bag.count(plank), bag.count(rope)), (0, 1));
    assert_eq!(bag.add(&c, &[stack(ItemId(u16::MAX), 1)]), Err(Refusal::NoSuchThing {}));
    let liquid = c.items.iter().position(|i| i.stack == 0).unwrap();
    assert_eq!(bag.add(&c, &[stack(ItemId(liquid as u16), 1)]), Err(Refusal::NotPossibleHere {}));
}

#[test]
fn random_bags_count_right() {
    let c = content();
    let mut rng = Rng::new(1, "bags");
    let mut bag = Bag::new(BAG_SLOTS);
    let mut sums: BTreeMap<ItemId, u32> = BTreeMap::new();
    let items: Vec<ItemId> = (0..c.items.len() as u16).map(ItemId).filter(|i| c.item(*i).unwrap().stack > 0).collect();
    let mut refused = 0;
    for _ in 0..50_000 {
        let some: Vec<(ItemId, u32)> =
            (0..rng.below(4)).map(|_| (items[rng.below(20) as usize], rng.below(300) as u32)).collect();
        let before = bag.clone();
        let done = if rng.below(2) == 0 {
            let stacks: Vec<Stack> = some.iter().map(|(i, n)| stack(*i, *n)).collect();
            assert_eq!(bag.fits(&c, &stacks), bag.clone().add(&c, &stacks).is_ok());
            bag.add(&c, &stacks).map(|()| some.iter().for_each(|(i, n)| *sums.entry(*i).or_default() += n))
        } else {
            bag.take(&some).map(|()| some.iter().for_each(|(i, n)| *sums.entry(*i).or_default() -= n))
        };
        if done.is_err() {
            assert_eq!(bag, before);
            refused += 1;
        }
        assert!(items.iter().all(|i| bag.count(*i) == sums.get(i).copied().unwrap_or(0)));
        let good = |s: &Stack| s.amount > 0 && s.amount <= c.item(s.item).unwrap().stack;
        assert!(bag.slots().iter().flatten().all(good));
    }
    assert!((1000..49_000).contains(&refused), "{refused}");
}

#[test]
fn gathering_takes_a_second_for_each() {
    let c = content();
    let ore = item(&c, "iron_ore");
    let mut p = Players::new();
    let a = p.join("a", TeamId(0), Pos::default(), 4).unwrap();
    p.mine(a, ore).unwrap();
    assert_eq!(steps(&mut p, &c, 59), []);
    p.mine(a, ore).unwrap(); // asking again changes nothing
    assert_eq!(steps(&mut p, &c, 1), [Done::Mined { player: a, item: ore, amount: 1 }]);
    assert_eq!(steps(&mut p, &c, 600).len(), 10);
    // Looking around is fine, walking and jumping are not.
    p.set_input(a, Input { turn: 999, ..Input::default() }).unwrap();
    assert_eq!(steps(&mut p, &c, 60).len(), 1);
    for input in [Input { forward: 1, ..Input::default() }, Input { jump: true, ..Input::default() }] {
        p.set_input(a, input).unwrap();
        steps(&mut p, &c, 1);
        assert_eq!(p.mine(a, ore), Err(Refusal::Busy {}));
        p.set_input(a, Input::default()).unwrap();
        assert_eq!(steps(&mut p, &c, 200), []);
        p.mine(a, ore).unwrap();
        assert_eq!(steps(&mut p, &c, 60).len(), 1);
    }
    // A full bag ends it.
    let room = u32::from(BAG_SLOTS) * c.item(ore).unwrap().stack - p.get(a).unwrap().bag.count(ore);
    p.bag_mut(a).unwrap().add(&c, &[stack(ore, room - 1)]).unwrap();
    assert_eq!(steps(&mut p, &c, 300).len(), 1);
    p.bag_mut(a).unwrap().take(&vec![(ore, 5)]).unwrap();
    assert_eq!(steps(&mut p, &c, 300), []);
    p.mine(a, ore).unwrap();
    p.stop_mining(a);
    assert_eq!(steps(&mut p, &c, 300), []);
}

#[test]
fn crafting_by_hand() {
    let c = content();
    let (log, plank) = (item(&c, "oak_log"), item(&c, "plank"));
    let recipe = c.find_recipe("plank").unwrap(); // 2 logs, 4 s, 3 planks
    let long = c.recipe(recipe).unwrap().ticks * 3;
    let mut p = Players::new();
    let a = p.join("a", TeamId(0), Pos::default(), 4).unwrap();
    for times in [0, 101] {
        assert_eq!(p.craft(&c, a, recipe, times, false), Err(Refusal::Invalid {}));
    }
    assert_eq!(p.craft(&c, a, RecipeId(u16::MAX), 1, false), Err(Refusal::NoSuchThing {}));
    let machine_only = c.recipes.iter().position(|r| !r.by_hand).unwrap();
    assert_eq!(p.craft(&c, a, RecipeId(machine_only as u16), 1, false), Err(Refusal::NotPossibleHere {}));

    // Waits for the logs, then takes them only as each run begins.
    p.craft(&c, a, recipe, 3, false).unwrap();
    assert_eq!(steps(&mut p, &c, 100), []);
    p.bag_mut(a).unwrap().add(&c, &[stack(log, 5)]).unwrap();
    assert_eq!(steps(&mut p, &c, 1), []);
    assert_eq!((p.get(a).unwrap().bag.count(log), p.items_in_work()), (3, vec![stack(log, 2)]));
    assert_eq!(steps(&mut p, &c, long - 2), []);
    assert_eq!(
        steps(&mut p, &c, 1),
        [Done::Crafted { player: a, recipe, used: vec![stack(log, 2)], made: vec![stack(plank, 3)] }]
    );
    assert_eq!(p.items_in_work(), []);
    assert_eq!(steps(&mut p, &c, long).len(), 1);
    // The third run lacks a log and waits.
    assert_eq!(steps(&mut p, &c, 1000), []);
    assert_eq!((p.get(a).unwrap().bag.count(log), p.get(a).unwrap().bag.count(plank)), (1, 6));
    assert_eq!(p.crafting(a).collect::<Vec<_>>(), [(recipe, 1)]);

    // Full of something else: the planks wait until there is room, also across a break.
    p.bag_mut(a).unwrap().add(&c, &[stack(log, 1)]).unwrap();
    steps(&mut p, &c, 5);
    p.bag_mut(a).unwrap().take(&vec![(plank, 6)]).unwrap();
    let ore = item(&c, "iron_ore");
    let all = u32::from(BAG_SLOTS) * c.item(ore).unwrap().stack;
    p.bag_mut(a).unwrap().add(&c, &[stack(ore, all)]).unwrap();
    assert_eq!(steps(&mut p, &c, 2 * long), []);
    assert_eq!(p.items_in_work(), [stack(log, 2)]);
    p.bag_mut(a).unwrap().take(&vec![(ore, all)]).unwrap();
    p.leave(a).unwrap();
    assert_eq!(steps(&mut p, &c, 100), []);
    p.join("a", TeamId(0), Pos::default(), 4).unwrap();
    assert_eq!(steps(&mut p, &c, 1).len(), 1);
    assert_eq!(p.crafting(a).count(), 0);

    // Ten entries at most; stopping keeps the run that has begun.
    p.bag_mut(a).unwrap().add(&c, &[stack(log, 50)]).unwrap();
    for _ in 0..10 {
        p.craft(&c, a, recipe, 100, false).unwrap();
    }
    assert_eq!(p.craft(&c, a, recipe, 1, false), Err(Refusal::Busy {}));
    steps(&mut p, &c, 1);
    p.stop_crafting(a);
    assert_eq!(steps(&mut p, &c, 5 * long).len(), 1);
    p.craft(&c, a, recipe, 1, false).unwrap();
    p.stop_crafting(a);
    assert_eq!(steps(&mut p, &c, 5 * long), []);
}

#[test]
fn room_is_looked_at_before_goods_are_taken() {
    let c = content();
    let (log, plank, ore) = (item(&c, "oak_log"), item(&c, "plank"), item(&c, "iron_ore"));
    let recipe = c.find_recipe("plank").unwrap(); // 2 logs, 3 planks
    let long = c.recipe(recipe).unwrap().ticks * 3;
    let all_but_one = (u32::from(BAG_SLOTS) - 1) * c.item(ore).unwrap().stack;
    let mut p = Players::new();
    let a = p.join("a", TeamId(0), Pos::default(), 4).unwrap();
    p.bag_mut(a).unwrap().add(&c, &[stack(log, 5), stack(ore, all_but_one)]).unwrap();
    // Three logs, and then two, would be left in the last place: no room for planks.
    assert_eq!(p.craft(&c, a, recipe, 1, false), Err(Refusal::NoRoom {}));
    // With two logs the planks take the place of the logs.
    p.bag_mut(a).unwrap().take(&vec![(log, 1)]).unwrap();
    assert_eq!(p.craft(&c, a, recipe, 1, false), Err(Refusal::NoRoom {}));
    p.bag_mut(a).unwrap().take(&vec![(log, 2)]).unwrap();
    p.craft(&c, a, recipe, 2, false).unwrap();
    assert_eq!(steps(&mut p, &c, long).len(), 1);
    assert_eq!(p.get(a).unwrap().bag.count(plank), 3);
    // The second run has its logs but no room: they stay in the bag until there is some.
    let one = c.item(ore).unwrap().stack;
    p.bag_mut(a).unwrap().take(&vec![(ore, one), (plank, 3)]).unwrap();
    p.bag_mut(a).unwrap().add(&c, &[stack(ore, one), stack(log, 3)]).unwrap();
    assert_eq!(steps(&mut p, &c, 2 * long), []);
    assert_eq!((p.get(a).unwrap().bag.count(log), p.items_in_work()), (3, vec![]));
    p.bag_mut(a).unwrap().take(&vec![(ore, one)]).unwrap();
    assert_eq!(steps(&mut p, &c, long).len(), 1);
    assert_eq!((p.get(a).unwrap().bag.count(log), p.get(a).unwrap().bag.count(plank)), (1, 3));
}

#[test]
fn work_that_is_put_off_keeps_its_room() {
    let c = content();
    let (log, peg, ore) = (item(&c, "oak_log"), item(&c, "peg"), item(&c, "iron_ore"));
    let (planks, pegs) = (c.find_recipe("plank").unwrap(), c.find_recipe("peg").unwrap());
    let mut p = Players::new();
    let a = p.join("a", TeamId(0), Pos::default(), 4).unwrap();
    let all_but_one = (u32::from(BAG_SLOTS) - 1) * c.item(ore).unwrap().stack;
    let needs = c.recipe(pegs).unwrap().inputs.clone();
    let bring: Vec<Stack> = needs.iter().map(|(i, n)| stack(*i, *n)).collect();
    p.bag_mut(a).unwrap().add(&c, &[stack(log, 2)]).unwrap();
    p.craft(&c, a, planks, 1, false).unwrap();
    assert_eq!(steps(&mut p, &c, 1), []);
    // The logs are in the work. Now only the other work could go on, but the logs need the last place.
    p.craft(&c, a, pegs, 1, false).unwrap();
    p.bag_mut(a).unwrap().add(&c, &bring).unwrap();
    p.bag_mut(a).unwrap().add(&c, &[stack(ore, all_but_one)]).unwrap();
    let away = |p: &mut Players, n: u32| {
        let pace = |_, r: RecipeId, _: &ff_content::Recipe| if r == planks { 0 } else { 100 };
        (0..n).flat_map(|_| p.step(&c, &BTreeMap::new(), &Slope(0), &(), &pace)).collect::<Vec<_>>()
    };
    assert_eq!(away(&mut p, 2000), []);
    assert_eq!(p.get(a).unwrap().bag.count(needs[0].0), needs[0].1);
    p.bag_mut(a).unwrap().take(&vec![(ore, all_but_one)]).unwrap();
    assert_eq!(away(&mut p, 2000).len(), 1);
    assert!(p.get(a).unwrap().bag.count(peg) > 0 && p.get(a).unwrap().bag.count(log) == 2);
}

#[test]
fn a_run_keeps_what_it_was_given() {
    let mut c = content();
    let (log, plank, rope) = (item(&c, "oak_log"), item(&c, "plank"), item(&c, "rope"));
    let recipe = c.find_recipe("plank").unwrap();
    let mut p = Players::new();
    let a = p.join("a", TeamId(0), Pos::default(), 4).unwrap();
    p.bag_mut(a).unwrap().add(&c, &[stack(log, 2)]).unwrap();
    p.craft(&c, a, recipe, 1, false).unwrap();
    steps(&mut p, &c, 5);
    // The save is read with a content in which planks are made of something else.
    let saved = bytes(&p);
    c.recipes[usize::from(recipe.0)].inputs = vec![(rope, 7)];
    let mut p = read(&c, &saved).unwrap();
    assert_eq!(p.items_in_work(), [stack(log, 2)]);
    let long = c.recipe(recipe).unwrap().ticks * 3;
    let done = steps(&mut p, &c, long);
    assert_eq!(done, [Done::Crafted { player: a, recipe, used: vec![stack(log, 2)], made: vec![stack(plank, 3)] }]);
}

/// Everybody gathers and crafts at random. Returns the bytes at the end.
fn busy(c: &Content, save_at: Option<u32>) -> Vec<u8> {
    let mut rng = Rng::new(16, "busy");
    let mut p = Players::new();
    let recipes: Vec<RecipeId> =
        (0..c.recipes.len() as u16).map(RecipeId).filter(|r| c.recipe(*r).unwrap().by_hand).collect();
    let raw: Vec<ItemId> = ["iron_ore", "copper_ore", "oak_log", "flax", "clay"].map(|i| item(c, i)).to_vec();
    for i in 0..8 {
        p.join(&i.to_string(), TeamId(i / 4), Pos::default(), 4).unwrap();
    }
    // What should exist: gathered, minus used, plus made.
    let mut sum: BTreeMap<ItemId, i64> = BTreeMap::new();
    let mut made = 0;
    for step in 0..30_000 {
        let who = PlayerId(1 + rng.below(8) as u32);
        match rng.below(60) {
            0..=3 => drop(p.mine(who, raw[rng.below(5) as usize])),
            4 => {
                drop(p.craft(c, who, recipes[rng.below(recipes.len() as u64) as usize], 1 + rng.below(4) as u16, false))
            }
            5 => {
                let some = stack(raw[rng.below(5) as usize], 50);
                if p.bag_mut(who).unwrap().add(c, &[some]).is_ok() {
                    *sum.entry(some.item).or_default() += 50;
                }
            }
            6 if rng.below(4) == 0 => p.stop_crafting(who),
            _ => {}
        }
        for done in p.step(c, &BTreeMap::new(), &Slope(0), &(), &|_, _, _| 100) {
            match done {
                ff_players::Done::Landed { .. } => {}
                Done::Mined { item, amount, .. } => *sum.entry(item).or_default() += i64::from(amount),
                Done::Crafted { used, made: new, .. } => {
                    new.iter().for_each(|s| *sum.entry(s.item).or_default() += i64::from(s.amount));
                    used.iter().for_each(|s| *sum.entry(s.item).or_default() -= i64::from(s.amount));
                    made += 1;
                }
            }
        }
        if step % 50 == 0 {
            let work: BTreeMap<ItemId, u32> = p.items_in_work().iter().map(|s| (s.item, s.amount)).collect();
            for i in (0..c.items.len() as u16).map(ItemId) {
                let inside: u32 = p.all().map(|(_, x)| x.bag.count(i)).sum::<u32>() + work.get(&i).unwrap_or(&0);
                assert_eq!(i64::from(inside), sum.get(&i).copied().unwrap_or(0), "{}", c.item(i).unwrap().id);
            }
        }
        if save_at == Some(step) {
            p = read(c, &bytes(&p)).unwrap();
        }
    }
    assert!(made > 100, "{made}");
    bytes(&p)
}

#[test]
fn nothing_appears_or_vanishes_also_across_a_save() {
    let c = content();
    let once = busy(&c, None);
    assert_eq!(once, busy(&c, Some(9_999)));
    assert_eq!(once, busy(&c, Some(12_345)));
}

fn use_it(c: &Content, mut p: Players) {
    let ids: Vec<PlayerId> = p.all().map(|(id, _)| id).collect();
    let ground = Hills::new(5, 3000, 1);
    let solids = boxes(&[solid(-1000, -1000, -1000, 5000, 3000, 5000)]);
    for id in ids {
        p.items_in_work();
        let _ = p.mine(id, ItemId(0));
        let _ = p.craft(c, id, RecipeId(0), 1, false);
        let _ = p.bag_mut(id).unwrap().add(c, &[stack(ItemId(0), u32::MAX)]);
        let bag = p.bag_mut(id).unwrap();
        let all: u64 = (0..c.items.len() as u16).map(|i| u64::from(bag.count(ItemId(i)))).sum();
        assert!(all <= bag.slots().iter().flatten().map(|s| u64::from(s.amount)).sum());
    }
    (0..3).for_each(|_| drop(p.step(c, &BTreeMap::new(), &ground, &solids, &|_, _, _| 100)));
    let _ = p.join("new", TeamId(0), Pos::new(i32::MAX, i32::MIN, i32::MAX), 4);
    p.step(c, &BTreeMap::new(), &ground, &solids, &|_, _, _| 100);
    assert!(read(c, &bytes(&p)).is_ok(), "what a step leaves behind can be saved");
}

#[test]
fn damaged_bytes_never_panic() {
    let c = content();
    let mut p = Players::new();
    let plank = c.find_recipe("plank").unwrap();
    for i in 0..3 {
        let id = p.join(&format!("Al {i}"), TeamId(i % 2), Pos::new(3000, 0, 3000), 4).unwrap();
        p.bag_mut(id).unwrap().add(&c, &[stack(item(&c, "oak_log"), 30), stack(item(&c, "flax"), 7)]).unwrap();
        p.craft(&c, id, plank, 3, false).unwrap();
        p.mine(id, item(&c, "clay")).unwrap();
    }
    steps(&mut p, &c, 10);
    p.set_input(PlayerId(2), Input { right: 5, forward: -128, turn: 7, jump: true, sprint: true, crouch: false })
        .unwrap();
    steps(&mut p, &c, 3);
    p.leave(PlayerId(3)).unwrap();
    let whole = bytes(&p);
    assert_eq!(read(&c, &whole).unwrap(), p);
    // Number 0 stands for the server: nobody has it or can get it.
    assert!(p.all().all(|(id, _)| id.0 > 0));
    assert_eq!(bytes(&Players::new()), [1, 0]);
    assert!(read(&c, &[0, 0]).is_err());
    let mut zero = whole.clone();
    assert_eq!(zero[..3], [4, 3, 1], "the next number, how many there are, the first one");
    zero[2] = 0;
    assert!(read(&c, &zero).is_err());
    for n in 0..whole.len() {
        assert!(read(&c, &whole[..n]).is_err());
    }
    let mut rng = Rng::new(3, "damage");
    let (mut good, mut bad) = (0, 0);
    for _ in 0..60_000 {
        let mut changed = whole.clone();
        for _ in 0..1 + rng.below(3) {
            let at = rng.below(changed.len() as u64) as usize;
            changed[at] = rng.next_u64() as u8;
        }
        match read(&c, &changed) {
            Ok(p) => {
                assert_eq!(bytes(&p), changed);
                use_it(&c, p);
                good += 1;
            }
            Err(_) => bad += 1,
        }
    }
    assert!(good > 1000 && bad > 1000, "{good} {bad}");
    for _ in 0..100_000 {
        let any: Vec<u8> = (0..rng.below(90)).map(|_| [0, 0, 1, 1, 2, 65, 128, 255][rng.below(8) as usize]).collect();
        if let Ok(p) = read(&c, &any) {
            use_it(&c, p);
        }
    }
}

#[test]
fn places_at_the_end_of_all_numbers() {
    let c = content();
    for x in [i32::MIN, 0, i32::MAX] {
        for y in [i32::MIN, 0, i32::MAX] {
            for z in [i32::MIN, 0, i32::MAX] {
                let mut p = Players::new();
                let a = p.join("a", TeamId(0), Pos::new(x, y, z), 4).unwrap();
                p.set_input(a, Input { right: 127, forward: 127, turn: 0, jump: true, sprint: true, crouch: false })
                    .unwrap();
                steps(&mut p, &c, 30);
                p.set_input(a, Input { right: -128, forward: -128, turn: 0, jump: false, sprint: true, crouch: false })
                    .unwrap();
                steps(&mut p, &c, 30);
            }
        }
    }
}

#[test]
fn names_can_be_told_apart() {
    for good in ["A", "Ada", "Ada von Stein", "O'Neil-3", "Зоя", "अर्जुन", "李小龙", "Jean.", &"x".repeat(24)]
    {
        assert!(ff_players::good_name(good), "{good:?}");
    }
    let long = "x".repeat(25);
    for bad in [
        "",
        " ",
        "Ada ",
        " Ada",
        "Ada  B",
        "Ada\t",
        "Ada\u{a0}B",
        "Ada\u{200b}",
        "\u{202e}adA",
        "\u{3164}",
        "\u{feff}Ada",
        "Ad\u{ad}a",
        "Ada\u{fe0f}",
        "Ada\u{e0041}",
        &long,
    ] {
        assert!(!ff_players::good_name(bad), "{bad:?}");
    }
}
