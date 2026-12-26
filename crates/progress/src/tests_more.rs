//! Lessons and guild clocks.

use crate::tests::*;
use crate::*;
use ff_base::{Pos, Rng};
use ff_content::RecipeId;

const OTHER: TeamId = TeamId(2);

fn recipe(id: &str) -> RecipeId {
    content().find_recipe(id).unwrap()
}
fn machine(id: &str) -> ff_content::MachineId {
    content().find_machine(id).unwrap()
}
fn clock(id: &str) -> ClockId {
    content().find_clock(id).unwrap()
}
fn two_teams() -> Progress {
    let mut p = start();
    p.add_team(content(), OTHER, 100).unwrap();
    p
}
fn mend(p: &mut Progress, team: TeamId, c: ClockId) {
    let all = p.wants(content(), team, Goal::Clock(c)).unwrap();
    assert_eq!(p.give(content(), team, Goal::Clock(c), &all), Ok(Some(Done::Mended(c))));
}
fn choose(p: &mut Progress, team: TeamId, c: ClockId, b: Bonus) -> Result<Option<Done>, Refusal> {
    p.give(content(), team, Goal::Bonus(c, b), &vec![])
}

#[test]
fn a_done_task_stays_done() {
    let (c, mut p, camp) = (content(), start(), unlock("first_camp"));
    let task = |i| Done::Task { unlock: camp, task: i };
    assert_eq!(p.look(c, T, |_| false).unwrap(), []);
    // Only the world knows what lies in the chests. Every condition has to hold at once.
    let axe = |c: &Condition| matches!(c, Condition::Hold { item: i, .. } if *i == item("stone_axe"));
    assert_eq!(p.look(c, T, axe).unwrap(), []);
    assert_eq!(p.look(c, T, |_| true).unwrap(), [task(0)]);
    assert!(p.task_is_done(T, camp, 0) && !p.task_is_done(T, camp, 1) && !p.task_is_done(T, camp, 40));
    assert_eq!(p.look(c, T, |_| true).unwrap(), [], "it is told once");

    p.note(c, T, Work::Hand { recipe: recipe("plank"), runs: 1000 }).unwrap();
    let bar = c.recipe(recipe("iron_bar")).unwrap().outputs[0].1;
    p.note(c, T, Work::Machine { machine: machine("hearth"), recipe: recipe("iron_bar"), runs: 100 }).unwrap();
    assert_eq!(p.look(c, T, |_| true).unwrap(), [], "a machine is not a hand");
    p.note(c, T, Work::Hand { recipe: recipe("iron_bar"), runs: 9 / bar }).unwrap();
    assert_eq!(p.look(c, T, |_| true).unwrap(), []);
    let mut q = reload(c, &p);
    assert_eq!(q, p, "the counts are saved");
    q.note(c, T, Work::Hand { recipe: recipe("iron_bar"), runs: 1 }).unwrap();
    assert_eq!(q.look(c, T, |_| false).unwrap(), [task(1)]);
    assert!(reload(c, &q).task_is_done(T, camp, 0) && reload(c, &q).task_is_done(T, camp, 1));
    let done = q.clone();
    q.note(c, T, Work::Hand { recipe: recipe("iron_bar"), runs: 1 }).unwrap();
    assert_eq!(q, done, "a finished lesson counts nothing");
}

#[test]
fn a_lesson_counts_from_its_unlock() {
    let (c, mut p, u) = (content(), two_teams(), unlock("first_tools"));
    let work = Work::Machine { machine: machine("shaping_bench"), recipe: recipe("plank"), runs: 4 };
    p.note(c, T, work).unwrap();
    complete(&mut p, Goal::Unlock(u));
    assert!(!p.task_is_done(T, u, 2));
    p.note(c, T, work).unwrap();
    p.note(c, OTHER, work).unwrap();
    let ran = Done::Task { unlock: u, task: 2 };
    assert!(!p.look(c, T, |_| false).unwrap().contains(&ran), "4 of 5 runs");
    p.note(c, T, Work::Machine { machine: machine("hearth"), recipe: recipe("plank"), runs: 9 }).unwrap();
    p.note(c, T, Work::Hand { recipe: recipe("plank"), runs: 9 }).unwrap();
    assert!(!p.look(c, T, |_| false).unwrap().contains(&ran), "another machine, and a hand");
    p.note(c, T, work).unwrap();
    assert_eq!(p.look(c, T, |_| false).unwrap(), [ran]);
    let nobody = TeamId(9);
    assert_eq!(p.note(c, nobody, work), Err(Refusal::NoSuchThing {}));
    assert_eq!(p.look(c, nobody, |_| true), Err(Refusal::NoSuchThing {}));
}

#[test]
fn made_counts_hands_and_machines() {
    let (c, mut p) = (content(), start());
    while !p.team(T).unwrap().unlocked().contains(&unlock("joinery")) {
        let next = open(&p)[0];
        complete(&mut p, Goal::Unlock(next));
    }
    let made = Done::Task { unlock: unlock("joinery"), task: 1 };
    let join = |c: &Condition| matches!(c, Condition::Join { .. });
    let each = c.recipe(recipe("cog_wheel")).unwrap().outputs[0].1;
    let half = 25u32.div_ceil(each);
    p.note(c, T, Work::Hand { recipe: recipe("cog_wheel"), runs: half }).unwrap();
    assert!(!p.look(c, T, join).unwrap().contains(&made));
    p.note(c, T, Work::Machine { machine: machine("mill"), recipe: recipe("cog_wheel"), runs: half }).unwrap();
    assert!(p.look(c, T, join).unwrap().contains(&made));
    // Numbers from nowhere, and far too large ones, do no harm.
    p.note(c, T, Work::Hand { recipe: RecipeId(u16::MAX), runs: 1 }).unwrap();
    for _ in 0..3 {
        p.note(c, T, Work::Hand { recipe: recipe("plank"), runs: u32::MAX }).unwrap();
    }
    assert_eq!(reload(c, &p), p);
}

#[test]
fn lessons_survive_new_content() {
    let (old, mut p, camp) = (content(), start(), unlock("first_camp"));
    p.look(old, T, |_| true).unwrap();
    let mut c = old.clone();
    let tasks = &mut c.unlocks[usize::from(camp.0)].tasks;
    let hold = tasks[0].clone();
    tasks.push(hold.clone());
    // One more task: the lesson is open again, what was done stays.
    let mut q = reload(&c, &p);
    assert!(q.task_is_done(T, camp, 0));
    assert_eq!(q.look(&c, T, |_| true).unwrap(), [Done::Task { unlock: camp, task: 2 }]);
    // Fewer tasks: nothing is left of the others.
    let q = reload(old, &q);
    assert!(!q.task_is_done(T, camp, 2));
    c.unlocks[usize::from(camp.0)].tasks.clear();
    assert!(!reload(&c, &p).task_is_done(T, camp, 0));
    // 32 tasks, the most there can be.
    c.unlocks[usize::from(camp.0)].tasks = vec![hold; 32];
    let mut q = reload(&c, &start());
    assert_eq!(q.look(&c, T, |_| true).unwrap().len(), 32);
    assert_eq!(q.look(&c, T, |_| true).unwrap(), []);
}

#[test]
fn a_clock_is_mended_once() {
    let (c, mut p, beacon) = (content(), two_teams(), clock("beacon_clock"));
    let goal = Goal::Clock(beacon);
    let goods = c.clock(beacon).unwrap().goods.clone();
    assert_eq!(p.wants(c, T, goal).unwrap(), goods);
    assert_eq!(choose(&mut p, T, beacon, Bonus::LightHour), Err(Refusal::NotPossibleHere {}));

    // The other team brought a part. It gets coins for it when it comes too late.
    let (i, _) = goods[0];
    p.give(c, OTHER, goal, &vec![(i, 7)]).unwrap();
    p.give(c, T, goal, &vec![(i, 3)]).unwrap();
    assert_eq!(p.wants(c, T, goal).unwrap()[0].1, goods[0].1 - 3);
    assert_eq!(reload(c, &p), p);
    mend(&mut p, T, beacon);
    assert_eq!(p.clock(beacon), Some(Mended { team: T, bonus: None }));
    assert_eq!(p.team(OTHER).unwrap().coins(), 7 * u64::from(c.item(i).unwrap().value));
    assert_eq!(p.team(T).unwrap().coins(), 0);
    for team in [T, OTHER] {
        assert_eq!(p.wants(c, team, goal), Err(Refusal::NotPossibleHere {}));
    }
    assert_eq!(choose(&mut p, OTHER, beacon, Bonus::LightHour), Err(Refusal::NotPossibleHere {}));
    assert_eq!(p.wants(c, T, Goal::Clock(ClockId(u16::MAX))), Err(Refusal::NoSuchThing {}));
}

#[test]
fn the_first_bonus_is_free_and_another_costs_a_tenth() {
    let (c, mut p, beacon) = (content(), start(), clock("beacon_clock"));
    mend(&mut p, T, beacon);
    let spot = c.clock(beacon).unwrap();
    let at = |dx: i32| Pos::new(spot.x + dx, 90_000, spot.z);
    let help = |p: &Progress, b, dx| p.help(c, T, b, at(dx));
    assert_eq!(help(&p, Bonus::DeepStrike, 0), 0, "not chosen yet");
    assert_eq!(choose(&mut p, T, beacon, Bonus::DeepStrike), Ok(Some(Done::BonusSet(beacon))));
    let reach = spot.reach_mm as i32;
    assert_eq!([0, reach, -reach, reach + 1].map(|dx| help(&p, Bonus::DeepStrike, dx)), [10, 10, 10, 0]);
    assert_eq!((help(&p, Bonus::LightHour, 0), p.help(c, OTHER, Bonus::DeepStrike, at(0))), (0, 0));

    assert_eq!(p.wants(c, T, Goal::Bonus(beacon, Bonus::DeepStrike)), Err(Refusal::NotPossibleHere {}));
    let price = p.wants(c, T, Goal::Bonus(beacon, Bonus::RoadHour)).unwrap();
    let tenth: Vec<_> = spot.goods.iter().map(|(i, n)| (*i, n.div_ceil(10))).collect();
    assert_eq!(price, tenth);
    p.give(c, T, Goal::Bonus(beacon, Bonus::RoadHour), &vec![price[0]]).unwrap();
    assert_eq!(help(&p, Bonus::DeepStrike, 0), 10, "it runs on until all is paid");
    let mut p = reload(c, &p);
    // What was brought counts for any other bonus.
    let rest = p.wants(c, T, Goal::Bonus(beacon, Bonus::LongWatch)).unwrap();
    assert_eq!(rest, tenth[1..]);
    p.give(c, T, Goal::Bonus(beacon, Bonus::LongWatch), &rest).unwrap();
    assert_eq!((help(&p, Bonus::LongWatch, 0), help(&p, Bonus::DeepStrike, 0)), (10, 0));
    assert_eq!(p.wants(c, T, Goal::Bonus(beacon, Bonus::RoadHour)).unwrap(), tenth, "and has to be brought again");
}

#[test]
fn two_clocks_never_add_up() {
    let mut c = content().clone();
    let (a, b) = (clock("beacon_clock"), clock("under_mountain_clock"));
    (c.clocks[usize::from(b.0)].x, c.clocks[usize::from(b.0)].z) = (c.clock(a).unwrap().x, c.clock(a).unwrap().z);
    let mut p = start();
    for id in [a, b] {
        mend(&mut p, T, id);
        choose(&mut p, T, id, Bonus::DeepStrike).unwrap();
    }
    let spot = c.clock(a).unwrap();
    assert_eq!(p.help(&c, T, Bonus::DeepStrike, Pos::new(spot.x, 0, spot.z)), 30);
}

#[test]
fn a_mended_clock_gives_one_drawing() {
    let (c, mut p, beacon) = (content(), two_teams(), clock("beacon_clock"));
    assert!(p.drawings(T, beacon).is_empty());
    mend(&mut p, T, beacon);
    let three = p.drawings(T, beacon).to_vec();
    assert_eq!(three.len(), 3);
    assert_eq!(reload(c, &p).drawings(T, beacon), three);
    for u in &three {
        let x = c.unlock(*u).unwrap();
        assert!(x.how == How::Found && x.machines.is_empty() && !x.recipes.is_empty());
        assert!(!p.team(T).unwrap().unlocked().contains(u));
    }
    let refused = Err(Refusal::NotPossibleHere {});
    assert_eq!(p.keep_drawing(c, T, beacon, unlock("first_tools")), refused);
    assert_eq!(p.keep_drawing(c, OTHER, beacon, three[0]), refused);
    // One of the three turns up on an expedition: two are left.
    p.find(c, T, three[1]).unwrap();
    assert_eq!(p.drawings(T, beacon), [three[0], three[2]]);
    assert_eq!(p.keep_drawing(c, T, beacon, three[2]), Ok(Done::Unlocked(three[2])));
    assert!(p.team(T).unwrap().unlocked().contains(&three[2]));
    assert_eq!(p.keep_drawing(c, T, beacon, three[0]), refused, "one is enough");
}

#[test]
fn a_gift_waits_until_there_is_a_drawing() {
    let (c, mut p, beacon) = (content(), start(), clock("beacon_clock"));
    let left = |p: &Progress| -> Vec<UnlockId> {
        let ids = (0..c.unlocks.len()).map(|i| UnlockId(i as u16));
        ids.filter(|u| p.clone().find(c, T, *u).is_ok()).collect()
    };
    mend(&mut p, T, beacon);
    let first = p.drawings(T, beacon).to_vec();
    for u in first {
        p.find(c, T, u).unwrap();
    }
    assert!(!p.drawings(T, beacon).is_empty(), "new ones instead of those found meanwhile");
    while let Some(u) = left(&p).first() {
        p.find(c, T, *u).unwrap();
    }
    assert!(p.drawings(T, beacon).is_empty());
    assert_eq!(reload(c, &p), p);
    play_stage(&mut p);
    assert_eq!(p.drawings(T, beacon).len(), 3, "the next stage has new ones");
}

#[test]
fn clocks_survive_new_content() {
    let (old, mut p) = (content(), two_teams());
    let (a, b) = (clock("beacon_clock"), clock("masons_clock"));
    let goods = old.clock(b).unwrap().goods.clone();
    let value = |i: ItemId| u64::from(old.item(i).unwrap().value);
    mend(&mut p, T, a);
    choose(&mut p, T, a, Bonus::RoadHour).unwrap();
    let tune = Goal::Bonus(a, Bonus::DeepStrike);
    let part = p.wants(old, T, tune).unwrap()[0];
    p.give(old, T, tune, &vec![part]).unwrap();
    p.give(old, OTHER, Goal::Clock(b), &vec![goods[0]]).unwrap();

    let mut c = old.clone();
    c.clocks[usize::from(b.0)].goods[0].1 -= 2;
    c.balance.insert("clock_new_bonus_pct".into(), 0);
    let q = reload(&c, &p);
    assert_eq!(q.team(OTHER).unwrap().coins(), 2 * value(goods[0].0));
    assert_eq!(q.team(T).unwrap().coins(), u64::from(part.1) * value(part.0));
    assert_eq!(q.wants(&c, T, tune).unwrap(), []);
    assert_eq!(reload(&c, &q), q, "it is paid out once");

    // Two clocks become one: the mended one stays, the other team is paid out.
    let mut names = old.names();
    names.values_mut().flatten().filter(|n| *n == "masons_clock").for_each(|n| *n = "beacon_clock".into());
    let table = old.renumber(&names);
    let q = Progress::read(old, 0, &mut Reader::renumbered(&bytes(&p), &table)).unwrap();
    assert_eq!(q.clock(a), p.clock(a));
    assert_eq!(q.team(OTHER).unwrap().coins(), u64::from(goods[0].1) * value(goods[0].0));
}

#[test]
fn impossible_clocks_are_refused() {
    let (c, beacon) = (content(), clock("beacon_clock"));
    let bad = |change: &dyn Fn(&mut Progress)| {
        let mut p = start();
        mend(&mut p, T, beacon);
        change(&mut p);
        assert_eq!(Progress::read(c, 0, &mut Reader::new(&bytes(&p))), Err(Bad::Value));
    };
    bad(&|p| p.clocks.extend([(ClockId(u16::MAX), Mended { team: T, bonus: None })]));
    bad(&|p| p.clocks.extend([(beacon, Mended { team: OTHER, bonus: None })]));
    let paid = |p: &mut Progress, c, i| drop(p.teams.get_mut(&T).unwrap().clock_paid.insert(c, [(i, 1)].into()));
    bad(&|p| paid(p, ClockId(u16::MAX), item("plank")));
    bad(&|p| paid(p, beacon, ItemId(u16::MAX)));
    for wrong in [0, 5] {
        assert_eq!(Bonus::from_bytes(&[wrong]), Err(Bad::Value));
    }
    for b in Bonus::ALL {
        assert_eq!(Bonus::from_bytes(&b.to_bytes()), Ok(b));
    }
    // A gift for a clock of somebody else is taken away.
    let mut p = two_teams();
    mend(&mut p, T, beacon);
    p.teams.get_mut(&OTHER).unwrap().gifts.insert(beacon, vec![]);
    assert!(reload(c, &p).drawings(OTHER, beacon).is_empty());
}

/// Two teams do anything at any time, and save and load all the way. Nothing is lost:
/// goods brought are in the clock, still counted, or paid out.
#[test]
fn random_clocks_and_lessons() {
    let c = content();
    for seed in 0..30 {
        let (mut rng, mut p, mut mended, mut ticked) = (Rng::new(seed, "test"), two_teams(), 0, 0);
        let value = |goods: &Amounts| -> u64 {
            goods.iter().map(|(i, n)| u64::from(c.item(*i).unwrap().value) * u64::from(*n)).sum()
        };
        // Everything brought for clocks, minus what the clocks used up.
        let mut brought = 0;
        for step in 0..1500 {
            let team = TeamId(1 + rng.below(3) as u16);
            let id = ClockId(rng.below(8) as u16 + 23 * (rng.below(20) == 0) as u16);
            let before = p.clone();
            let ok = match rng.below(6) {
                0..=2 => {
                    let goal = match rng.below(3) {
                        0 => Goal::Clock(id),
                        1 => Goal::Bonus(id, Bonus::ALL[rng.below(4) as usize]),
                        _ => open(&p).first().map_or(Goal::Stage, |u| Goal::Unlock(*u)),
                    };
                    let part = 1 + rng.below(3) as u32;
                    let wants = p.wants(c, team, goal).unwrap_or_default();
                    let items = wants.iter().map(|(i, n)| (*i, n.div_ceil(part))).collect();
                    let price = match goal {
                        Goal::Clock(id) => c.clock(id).map_or(0, |k| value(&k.goods)),
                        Goal::Bonus(id, _) if p.clock(id).is_some_and(|m| m.bonus.is_some()) => {
                            c.clock(id).unwrap().goods.iter().map(|(i, n)| value(&vec![(*i, n.div_ceil(10))])).sum()
                        }
                        _ => 0,
                    };
                    let done = p.give(c, team, goal, &items);
                    if done.is_ok() && matches!(goal, Goal::Clock(_) | Goal::Bonus(..)) {
                        brought += value(&items);
                    }
                    if matches!(done, Ok(Some(Done::Mended(_) | Done::BonusSet(_)))) {
                        brought -= price;
                    }
                    mended += matches!(done, Ok(Some(Done::Mended(_)))) as u32;
                    done.is_ok()
                }
                3 => {
                    let pick = p.drawings(team, id).last().copied().unwrap_or_default();
                    p.keep_drawing(c, team, id, pick).is_ok()
                }
                4 => {
                    let (recipe, runs) = (RecipeId(rng.below(500) as u16), rng.below(30) as u32);
                    let work = match rng.below(2) {
                        0 => Work::Hand { recipe, runs },
                        _ => Work::Machine { machine: ff_content::MachineId(rng.below(50) as u16), recipe, runs },
                    };
                    p.note(c, team, work).is_ok()
                }
                _ => {
                    let news = p.look(c, team, |_| rng.below(3) == 0);
                    ticked += news.as_ref().map_or(0, Vec::len);
                    news.is_ok()
                }
            };
            assert!(ok || p == before, "a refusal changed something");
            let held =
                p.teams.values().flat_map(|t| t.clock_paid.values()).map(|m| value(&m.clone().into_iter().collect()));
            let paid_out: u64 = p.teams.values().map(|t| t.coins()).sum();
            assert_eq!(held.sum::<u64>() + paid_out, brought, "goods were lost or made");
            if step % 50 == 0 {
                assert_eq!(reload(c, &p), p);
            }
        }
        assert!(mended >= 5 && ticked > 5, "seed {seed} hardly got anywhere: {mended}, {ticked}");
    }
}

/// Reads a save as if one id had been renamed to another that exists too.
fn after_merging(p: &Progress, c: &Content, gone: &str, into: &str) -> Progress {
    let mut names = content().names();
    names.values_mut().flatten().filter(|n| *n == gone).for_each(|n| *n = into.into());
    let table = c.renumber(&names);
    Progress::read(c, 0, &mut Reader::renumbered(&bytes(p), &table)).unwrap()
}

#[test]
fn two_mended_clocks_become_one() {
    let (c, a, b) = (content(), clock("beacon_clock"), clock("masons_clock"));
    let worth = |id| -> u64 {
        let goods = &c.clock(id).unwrap().goods;
        goods.iter().map(|(i, n)| u64::from(c.item(*i).unwrap().value) * u64::from(*n)).sum()
    };
    // Different teams, both without a bonus: the first keeps it, the other is paid.
    let mut p = two_teams();
    mend(&mut p, T, a);
    mend(&mut p, OTHER, b);
    let q = after_merging(&p, c, "masons_clock", "beacon_clock");
    assert_eq!(q.clock(a), Some(Mended { team: T, bonus: None }));
    assert_eq!((q.team(T).unwrap().coins(), q.team(OTHER).unwrap().coins()), (0, worth(a)));
    assert!(q.drawings(OTHER, a).is_empty() && q.drawings(T, a).len() == 3);
    // A chosen bonus is never lost, whichever comes first.
    for (with, without) in [(a, b), (b, a)] {
        let mut p = two_teams();
        mend(&mut p, T, with);
        mend(&mut p, T, without);
        choose(&mut p, T, with, Bonus::LongWatch).unwrap();
        let q = after_merging(&p, c, "masons_clock", "beacon_clock");
        assert_eq!(q.clock(a), Some(Mended { team: T, bonus: Some(Bonus::LongWatch) }));
        assert_eq!(q.team(T).unwrap().coins(), worth(a));
    }
    // Parts brought for both are added up.
    let mut p = two_teams();
    let (i, _) = c.clock(a).unwrap().goods[0];
    for id in [a, b] {
        p.give(c, T, Goal::Clock(id), &vec![(i, 5)]).unwrap();
    }
    let q = after_merging(&p, c, "masons_clock", "beacon_clock");
    assert_eq!(q.wants(c, T, Goal::Clock(a)).unwrap()[0].1, c.clock(a).unwrap().goods[0].1 - 10);
}

#[test]
fn counts_of_things_that_become_one_are_added_up() {
    let old = content();
    let mut c = old.clone();
    let camp = unlock("first_camp");
    let (plank, bar) = (item("plank"), item("iron_bar"));
    let bench = |r: &str| Condition::Run { machine: machine("shaping_bench"), recipe: recipe(r), runs: 9 };
    let hand = |item| Condition::ByHand { item, amount: u32::MAX };
    let make = |item| Condition::Make { item, amount: u32::MAX };
    let tasks = vec![vec![hand(plank), hand(bar)], vec![make(plank), make(bar)], vec![bench("plank"), bench("nail")]];
    c.unlocks[usize::from(camp.0)].tasks = tasks;
    let mut p = reload(&c, &start());
    for r in ["plank", "nail"] {
        p.note(&c, T, Work::Machine { machine: machine("shaping_bench"), recipe: recipe(r), runs: 5 }).unwrap();
    }
    for r in ["plank", "iron_bar"] {
        p.note(&c, T, Work::Hand { recipe: recipe(r), runs: u32::MAX }).unwrap();
        p.note(&c, T, Work::Hand { recipe: recipe(r), runs: 0 }).unwrap();
    }
    assert_eq!(reload(&c, &p), p);
    // Two items with as many pieces as can be: the save still opens.
    let q = after_merging(&p, &c, "iron_bar", "plank");
    assert_ne!(q, p);
    c.unlocks[usize::from(camp.0)].tasks[0] = vec![hand(plank)];
    c.unlocks[usize::from(camp.0)].tasks[1] = vec![make(plank)];
    c.unlocks[usize::from(camp.0)].tasks[2] = vec![bench("plank")];
    let mut q = after_merging(&p, &c, "nail", "plank");
    assert_eq!(q.look(&c, T, |_| false).unwrap().len(), 3);
}

#[test]
fn done_tasks_of_lessons_that_become_one_are_kept() {
    let c = content();
    let (mut p, camp, tools) = (start(), unlock("first_camp"), unlock("first_tools"));
    complete(&mut p, Goal::Unlock(tools));
    p.look(c, T, |c| matches!(c, Condition::Hold { .. })).unwrap();
    assert!(p.task_is_done(T, camp, 0) && !p.task_is_done(T, tools, 0));
    let q = after_merging(&p, c, "first_tools", "first_camp");
    assert!(q.task_is_done(T, camp, 0));
    p.note(c, T, Work::Hand { recipe: recipe("plank"), runs: 50 }).unwrap();
    p.note(c, T, Work::Hand { recipe: recipe("iron_bar"), runs: 50 }).unwrap();
    p.look(c, T, |_| false).unwrap();
    let q = after_merging(&p, c, "first_tools", "first_camp");
    assert!(q.task_is_done(T, camp, 0) && q.task_is_done(T, camp, 1));
}

#[test]
fn a_team_gets_lessons_that_are_new() {
    // Saved while the unlock had no tasks. Now it has: the lesson begins.
    let c = content();
    let (mut old, camp) = (c.clone(), unlock("first_camp"));
    old.unlocks.iter_mut().for_each(|u| u.tasks.clear());
    let mut p = Progress::new();
    p.add_team(&old, T, 100).unwrap();
    assert_eq!(p.look(&old, T, |_| true).unwrap(), []);
    let mut q = reload(c, &p);
    assert_eq!(q.look(c, T, |_| true).unwrap(), [Done::Task { unlock: camp, task: 0 }]);
}

#[test]
fn drawings_fit_new_content() {
    let (old, beacon, mut p) = (content(), clock("beacon_clock"), start());
    mend(&mut p, T, beacon);
    let three = p.drawings(T, beacon).to_vec();
    let mut sorted = three.clone();
    sorted.sort();
    assert_eq!(three, sorted);
    let name = |u: UnlockId| old.unlock(u).unwrap().id.clone();
    let q = after_merging(&p, old, &name(three[0]), &name(three[1]));
    assert_eq!(q.drawings(T, beacon), &three[1..]);
    // One of them gives more than recipes now, or is no find any more.
    let changes: [fn(&mut ff_content::Unlock); 4] = [
        |u| u.machines.push(ff_content::MachineId(0)),
        |u| u.transports.push(ff_content::TransportId(0)),
        |u| u.structures.push(ff_content::StructureId(0)),
        |u| u.how = How::Research,
    ];
    for change in changes {
        let mut c = old.clone();
        change(&mut c.unlocks[usize::from(three[0].0)]);
        assert_eq!(reload(&c, &p).drawings(T, beacon), &three[1..]);
        for u in &three[1..] {
            change(&mut c.unlocks[usize::from(u.0)]);
        }
        let q = reload(&c, &p);
        assert!(!q.drawings(T, beacon).is_empty() && three.iter().all(|u| !q.drawings(T, beacon).contains(u)));
    }
    // Another clock offers something else.
    let other = clock("wreckers_clock");
    mend(&mut p, T, other);
    assert_ne!(p.drawings(T, other), three);
}

#[test]
fn a_waiting_gift_sees_what_is_new_from_the_start() {
    let (old, beacon) = (content(), clock("beacon_clock"));
    let mut p = start();
    while play_stage(&mut p) != Done::Finished {}
    mend(&mut p, T, beacon);
    for i in 0..old.unlocks.len() {
        let _ = p.find(old, T, UnlockId(i as u16));
    }
    assert!(p.drawings(T, beacon).is_empty());
    // A new stage, something new from the start, and finds that need it.
    let mut c = old.clone();
    let mut stage = c.stages[0].clone();
    (stage.id, stage.order) = ("more".into(), 6);
    c.stages.push(stage);
    let mut camp = c.unlock(unlock("first_camp")).unwrap().clone();
    camp.id = "zz0".into();
    let base = UnlockId(c.unlocks.len() as u16);
    c.unlocks.push(camp);
    let find = c.unlocks.iter().find(|u| u.how == How::Found && u.machines.is_empty()).unwrap().clone();
    for (n, needs) in [(1, vec![]), (2, vec![base]), (3, vec![base]), (4, vec![base])] {
        c.unlocks.push(ff_content::Unlock { id: format!("zz{n}"), needs, ..find.clone() });
    }
    assert_eq!(reload(&c, &p).drawings(T, beacon).len(), 3);
}
