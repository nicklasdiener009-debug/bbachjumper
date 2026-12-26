use crate::*;
use ff_base::Rng;
use std::path::Path;
use std::sync::OnceLock;

pub(crate) const T: TeamId = TeamId(1);

pub(crate) fn content() -> &'static Content {
    static C: OnceLock<Content> = OnceLock::new();
    C.get_or_init(|| Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap())
}
pub(crate) fn start() -> Progress {
    let mut p = Progress::new();
    p.add_team(content(), T, 100).unwrap();
    p
}
pub(crate) fn item(id: &str) -> ItemId {
    content().find_item(id).unwrap()
}
pub(crate) fn unlock(id: &str) -> UnlockId {
    content().find_unlock(id).unwrap()
}
/// Brings everything that is missing.
pub(crate) fn complete(p: &mut Progress, goal: Goal) -> Done {
    let all = p.wants(content(), T, goal).unwrap();
    p.give(content(), T, goal, &all).unwrap().expect("nothing is missing any more")
}
/// The unlocks of this stage that can be bought now.
pub(crate) fn open(p: &Progress) -> Vec<UnlockId> {
    let ids = (0..content().unlocks.len()).map(|i| UnlockId(i as u16));
    ids.filter(|u| p.wants(content(), T, Goal::Unlock(*u)).is_ok()).collect()
}
pub(crate) fn play_stage(p: &mut Progress) -> Done {
    while let Some(u) = open(p).first() {
        assert_eq!(complete(p, Goal::Unlock(*u)), Done::Unlocked(*u));
    }
    complete(p, Goal::Stage)
}

#[test]
fn the_whole_game_can_be_finished() {
    let (c, mut p) = (content(), start());
    let mut reached = vec![p.team(T).unwrap().stage()];
    loop {
        match play_stage(&mut p) {
            Done::StageReached(s) => reached.push(s),
            Done::Finished => break,
            d => panic!("{d:?}"),
        }
    }
    let orders: Vec<u32> = reached.iter().map(|s| c.stage(*s).unwrap().order).collect();
    assert_eq!(orders, [1, 2, 3, 4, 5]);
    let t = p.team(T).unwrap();
    assert!(t.finished());
    // Without one find: everything that is not found is there, and it allows every normal recipe.
    for (i, u) in c.unlocks.iter().enumerate() {
        assert_eq!(t.unlocked().contains(&UnlockId(i as u16)), u.how != How::Found, "{}", u.id);
    }
    assert!((0..c.machines.len()).all(|m| t.may_build_machine(ff_content::MachineId(m as u16))));
    assert_eq!(p.wants(c, T, Goal::Stage), Err(Refusal::Invalid {}));
    assert!(open(&p).is_empty());
}

#[test]
fn the_great_clock_is_as_far_as_the_leading_team_and_counts_each_ones_part() {
    let (c, mut p) = (content(), start());
    let other = TeamId(2);
    p.add_team(c, other, 30).unwrap();
    assert_eq!(p.great_clock(c), GreatClock { built: 0, shares: vec![(T, 0), (other, 0)] });
    play_stage(&mut p);
    assert_eq!(p.great_clock(c), GreatClock { built: 1, shares: vec![(T, 100), (other, 0)] });
    // Half of what the small team has to bring of one thing moves only its own share.
    let (item, n) = p.wants(c, other, Goal::Stage).unwrap()[0];
    p.give(c, other, Goal::Stage, &vec![(item, n / 2)]).unwrap();
    let now = p.great_clock(c);
    assert!(now.built == 1 && now.shares[1].1 > 0 && now.shares[1].1 < 50, "{now:?}");
    while play_stage(&mut p) != Done::Finished {}
    assert_eq!(p.great_clock(c).built, 5);
}

#[test]
fn a_new_team_can_only_do_the_first_things() {
    let (c, p) = (content(), start());
    let t = p.team(T).unwrap();
    assert!(t.may_make(c.find_recipe("plank").unwrap()));
    assert!(!t.may_make(c.find_recipe("nail").unwrap()));
    assert!(!t.may_build_machine(c.find_machine("hearth").unwrap()));
    assert_eq!(open(&p), [unlock("first_tools")]);
    assert_eq!(p.wants(c, T, Goal::Unlock(unlock("coal_and_coke"))), Err(Refusal::NotUnlocked {}));
}

#[test]
fn an_unlock_can_be_paid_in_parts() {
    let (c, mut p) = (content(), start());
    let goal = Goal::Unlock(unlock("first_tools"));
    let all = p.wants(c, T, goal).unwrap();
    let (first, n) = all[0];
    assert_eq!(p.give(c, T, goal, &vec![(first, n - 1)]), Ok(None));
    let before = p.clone();
    for wrong in
        [vec![(first, 2)], vec![(first, 1), (first, 1)], vec![(item("marble"), 1)], vec![(ItemId(u16::MAX), 1)]]
    {
        assert_eq!(p.give(c, T, goal, &wrong), Err(Refusal::Invalid {}), "{wrong:?}");
        assert_eq!(p, before);
    }
    assert_eq!(p.wants(c, T, goal).unwrap()[0], (first, 1));
    assert_eq!(complete(&mut p, goal), Done::Unlocked(unlock("first_tools")));
    assert!(p.team(T).unwrap().may_make(c.find_recipe("nail").unwrap()));
    assert_eq!(p.give(c, T, goal, &vec![]), Err(Refusal::Invalid {}), "bought twice");
}

#[test]
fn giving_nothing_changes_nothing() {
    let (c, mut p) = (content(), start());
    let before = p.clone();
    for goal in [Goal::Stage, Goal::Unlock(unlock("first_tools"))] {
        assert_eq!(p.give(c, T, goal, &vec![]), Ok(None));
        assert_eq!(p.give(c, T, goal, &vec![(p.wants(c, T, goal).unwrap()[0].0, 0)]), Ok(None));
    }
    assert_eq!(p, before);
}

#[test]
fn small_teams_deliver_less() {
    let (c, mut p) = (content(), start());
    let full = p.wants(c, T, Goal::Stage).unwrap();
    p = Progress::new();
    p.add_team(c, T, 30).unwrap();
    let small = p.wants(c, T, Goal::Stage).unwrap();
    for ((i, a), (j, b)) in full.iter().zip(&small) {
        assert_eq!((i, (a * 30).div_ceil(100)), (j, *b));
    }
    // Someone joins after half of it is there: the rest grows, nothing gets lost.
    let half: Amounts = small.iter().map(|(i, n)| (*i, n / 2)).collect();
    p.give(c, T, Goal::Stage, &half).unwrap();
    p.set_delivery_pct(T, 100).unwrap();
    assert_eq!(p.wants(c, T, Goal::Stage).unwrap()[0].1, full[0].1 - small[0].1 / 2);
    // Someone leaves: that counts from the next stage on.
    p.set_delivery_pct(T, 37).unwrap();
    assert_eq!(p.wants(c, T, Goal::Stage).unwrap()[0].1, full[0].1 - small[0].1 / 2);
    let Done::StageReached(second) = complete(&mut p, Goal::Stage) else { panic!() };
    let asked: Amounts = c.stage(second).unwrap().delivery.iter().map(|(i, n)| (*i, (n * 37).div_ceil(100))).collect();
    assert_eq!(p.wants(c, T, Goal::Stage).unwrap(), asked);
    let before = p.clone();
    for pct in [0, 1001, u16::MAX] {
        assert_eq!(p.set_delivery_pct(T, pct), Err(Refusal::Invalid {}));
        assert_eq!(p.add_team(c, TeamId(9), pct), Err(Refusal::Invalid {}));
    }
    assert_eq!(p, before);
    p.set_delivery_pct(T, 1000).unwrap();
}

#[test]
fn a_screen_reads_what_is_brought_and_missing() {
    let (c, mut p) = (content(), start());
    let (item, all) = p.wants(c, T, Goal::Stage).unwrap()[0];
    let u = unlock("first_tools");
    let cost = p.wants(c, T, Goal::Unlock(u)).unwrap();
    assert_eq!(p.team(T).unwrap().delivery(c)[0], (item, all, all));
    assert_eq!(p.team(T).unwrap().begun(c), []);
    p.give(c, T, Goal::Stage, &vec![(item, 2)]).unwrap();
    p.give(c, T, Goal::Unlock(u), &vec![(cost[0].0, 1)]).unwrap();
    assert_eq!(p.team(T).unwrap().delivery(c)[0], (item, all, all - 2));
    assert_eq!(p.team(T).unwrap().begun(c), [(u, p.wants(c, T, Goal::Unlock(u)).unwrap())]);
    complete(&mut p, Goal::Unlock(u));
    assert_eq!(p.team(T).unwrap().begun(c), []);
}

#[test]
fn a_part_of_a_piece_is_asked_as_a_whole_one() {
    let mut c = content().clone();
    let first = start().team(T).unwrap().stage();
    c.stages[usize::from(first.0)].delivery = vec![(item("plank"), 7), (item("nail"), 1)];
    let mut p = Progress::new();
    p.add_team(&c, T, 15).unwrap();
    assert_eq!(p.wants(&c, T, Goal::Stage).unwrap(), [(item("plank"), 2), (item("nail"), 1)]);
}

#[test]
fn a_team_is_never_started_again() {
    let (c, mut p) = (content(), start());
    complete(&mut p, Goal::Unlock(unlock("first_tools")));
    let before = p.clone();
    assert_eq!(p.add_team(c, T, 100), Err(Refusal::Invalid {}));
    assert_eq!(p, before);
}

/// Each unlock gives exactly what it says, also the found ones, which `the_whole_game` skips.
#[test]
fn unlocks_give_all_they_name() {
    let c = content();
    let mut p = start();
    let mut kinds = [0; 4];
    loop {
        for i in 0..c.unlocks.len() {
            let _ = p.find(c, T, UnlockId(i as u16));
        }
        if play_stage(&mut p) == Done::Finished {
            break;
        }
    }
    let t = p.team(T).unwrap();
    for u in &c.unlocks {
        assert!(u.recipes.iter().all(|r| t.may_make(*r)), "{}", u.id);
        assert!(u.machines.iter().all(|m| t.may_build_machine(*m)), "{}", u.id);
        assert!(u.transports.iter().all(|x| t.may_build_transport(*x)), "{}", u.id);
        assert!(u.structures.iter().all(|x| t.may_build_structure(*x)), "{}", u.id);
        for (sum, n) in
            kinds.iter_mut().zip([u.recipes.len(), u.machines.len(), u.transports.len(), u.structures.len()])
        {
            *sum += n;
        }
    }
    assert_eq!(t.unlocked().len(), c.unlocks.len());
    assert!(kinds.iter().all(|n| *n > 0), "{kinds:?}");
}

#[test]
fn research_is_paid_like_a_milestone() {
    let mut c = content().clone();
    let u = unlock("first_tools");
    c.unlocks[usize::from(u.0)].how = How::Research;
    let mut p = start();
    let all = p.wants(&c, T, Goal::Unlock(u)).unwrap();
    assert_eq!(p.give(&c, T, Goal::Unlock(u), &all), Ok(Some(Done::Unlocked(u))));
}

#[test]
fn found_plans() {
    let (c, mut p) = (content(), start());
    let early = c.unlocks.iter().position(|u| u.how == How::Found && u.stage == p.team(T).unwrap().stage()).unwrap();
    let early = UnlockId(early as u16);
    assert_eq!(p.wants(c, T, Goal::Unlock(early)), Err(Refusal::NotPossibleHere {}), "it can't be bought");
    assert_eq!(p.find(c, T, early), Ok(Done::Unlocked(early)));
    assert_eq!(p.find(c, T, early), Err(Refusal::Invalid {}));
    assert_eq!(p.find(c, T, unlock("plan_alarm_bell")), Err(Refusal::NotUnlocked {}), "a later stage");
    assert_eq!(p.find(c, T, unlock("first_tools")), Err(Refusal::NotPossibleHere {}));
}

#[test]
fn market() {
    let (c, mut p, now) = (content(), start(), 5);
    assert_eq!(p.offers(c, T, now).unwrap(), [], "nothing special is needed yet");
    play_stage(&mut p);
    play_stage(&mut p);
    let offers = p.offers(c, T, now).unwrap();
    let has = |id: &str| offers.iter().find(|o| o.item == item(id)).copied();
    let wool = has("wool").unwrap();
    assert_eq!((wool.price, wool.left), (4 * u64::from(c.item(item("wool")).unwrap().value), 3000));
    assert!(has("barrel_of_rock_oil").is_some() && has("rock_oil").is_none(), "oil comes in barrels");
    assert!(has("iron_ore").is_none() && has("marble").is_none());

    assert_eq!(p.buy(c, T, now, item("wool"), 1), Err(Refusal::NotEnoughItems {}), "no coins");
    let got = p.sell(c, T, &vec![(item("gearbox"), 5000)]).unwrap();
    assert_eq!(p.team(T).unwrap().coins(), got);
    assert_eq!(p.buy(c, T, now, item("wool"), 2990), Ok(2990 * wool.price));
    let before = p.clone();
    assert_eq!(p.buy(c, T, now, item("wool"), 11), Err(Refusal::Busy {}));
    assert_eq!(p.buy(c, T, now, item("wool"), 0), Err(Refusal::Invalid {}));
    assert_eq!(p.buy(c, T, now, item("iron_ore"), 1), Err(Refusal::NotPossibleHere {}));
    assert_eq!(p.sell(c, T, &vec![(item("water"), 1)]), Err(Refusal::NotPossibleHere {}));
    assert_eq!(p.sell(c, T, &vec![]), Err(Refusal::Invalid {}));
    assert_eq!(p, before, "a refusal changes nothing");
    assert_eq!(p.buy(c, T, now, item("wool"), 10), Ok(10 * wool.price));
    assert_eq!(p.buy(c, T, TICKS_PER_DAY - 1, item("wool"), 1), Err(Refusal::Busy {}));
    assert_eq!(p.buy(c, T, TICKS_PER_DAY, item("wool"), 1), Ok(wool.price), "a new day");
}

/// Two teams do random things, also forbidden ones. A count kept beside it must agree, a
/// refusal changes nothing, and a saved and loaded state goes on in the same way.
#[test]
fn random_play() {
    let c = content();
    for seed in 0..20 {
        let mut rng = Rng::new(seed, "test");
        let mut p = start();
        p.add_team(c, TeamId(2), 35).unwrap();
        let mut coins = [0u64; 3];
        let mut reached = 0;
        for step in 0..3000u64 {
            let team = TeamId(1 + rng.below(3) as u16); // the third one doesn't exist
            let any = |rng: &mut Rng, n: usize| rng.below(n as u64 + 1) as u16;
            let before = p.clone();
            let now = step * TICKS_PER_DAY / 100;
            let ok = match rng.below(8) {
                0..=4 => {
                    let ids: Vec<_> = (0..=c.unlocks.len()).map(|i| Goal::Unlock(UnlockId(i as u16))).collect();
                    let open: Vec<_> = ids.iter().filter(|g| p.wants(c, team, **g).is_ok()).collect();
                    let goal = if open.is_empty() || rng.below(10) == 0 {
                        Goal::Stage
                    } else {
                        *open[rng.below(open.len() as u64) as usize]
                    };
                    let part = 1 + rng.below(3) as u32;
                    let wants = p.wants(c, team, goal).unwrap_or_default();
                    let items: Amounts =
                        wants.iter().map(|(i, n)| (*i, n.div_ceil(part) + (rng.below(40) == 0) as u32)).collect();
                    let more = items.iter().zip(&wants).any(|(a, b)| a.1 > b.1);
                    let result = p.give(c, team, goal, &items);
                    assert!(!(more && result.is_ok()), "took more than it wanted");
                    reached += matches!(result, Ok(Some(_))) as u32;
                    result.is_ok()
                }
                5 => p.find(c, team, UnlockId(any(&mut rng, c.unlocks.len()))).is_ok(),
                6 => {
                    let got = p.sell(c, team, &vec![(ItemId(any(&mut rng, c.items.len())), rng.below(50) as u32)]);
                    coins[usize::from(team.0) - 1] += got.as_ref().unwrap_or(&0);
                    got.is_ok()
                }
                _ => {
                    let item = ItemId(any(&mut rng, c.items.len()));
                    let paid = p.buy(c, team, now, item, rng.below(4000) as u32);
                    coins[usize::from(team.0) - 1] -= paid.as_ref().unwrap_or(&0);
                    paid.is_ok()
                }
            };
            assert!(ok || p == before, "a refusal changed something");
            for t in [1, 2] {
                assert_eq!(p.team(TeamId(t)).unwrap().coins(), coins[usize::from(t) - 1]);
            }
            if step % 100 == 0 {
                let mut bytes = vec![];
                p.write(&mut bytes);
                let mut r = Reader::new(&bytes);
                let again = Progress::read(c, now, &mut r).unwrap();
                r.end().unwrap();
                assert_eq!(again, p);
                p = again;
            }
        }
        assert!(reached > 50, "seed {seed} hardly got anywhere: {reached}");
    }
}

#[test]
fn damaged_bytes_are_never_a_panic() {
    let (c, mut p, mut rng) = (content(), start(), Rng::new(7, "test"));
    play_stage(&mut p);
    let u = open(&p)[0];
    let half = p.wants(c, T, Goal::Unlock(u)).unwrap().iter().map(|(i, n)| (*i, n / 2)).collect();
    p.give(c, T, Goal::Unlock(u), &half).unwrap();
    let (mended, other) = (ClockId(1), ClockId(2));
    for goal in [Goal::Clock(mended), Goal::Bonus(mended, Bonus::DeepStrike)] {
        complete(&mut p, goal);
    }
    let (i, _) = p.wants(c, T, Goal::Clock(other)).unwrap()[0];
    p.give(c, T, Goal::Clock(other), &vec![(i, 2)]).unwrap();
    p.note(c, T, Work::Hand { recipe: c.find_recipe("plank").unwrap(), runs: 3 }).unwrap();
    let mut good = vec![];
    p.write(&mut good);
    for cut in 0..good.len() {
        assert!(Progress::read(c, 0, &mut Reader::new(&good[..cut])).is_err());
    }
    for _ in 0..20_000 {
        let mut bytes = good.clone();
        let at = rng.below(bytes.len() as u64) as usize;
        bytes[at] = rng.below(256) as u8;
        // It may still be a possible state. Then using it must work too.
        if let Ok(mut q) = Progress::read(c, 0, &mut Reader::new(&bytes)) {
            for goal in [Goal::Stage, Goal::Unlock(u), Goal::Clock(other), Goal::Bonus(mended, Bonus::LongWatch)] {
                if let Ok(all) = q.wants(c, T, goal) {
                    q.give(c, T, goal, &all).unwrap();
                }
            }
            let _ = (q.offers(c, T, 0), q.sell(c, T, &vec![(item("plank"), 1)]));
        }
    }
}

const DAY: u64 = TICKS_PER_DAY;

/// A team in the third stage, where the market opens, with coins enough.
fn trader() -> Progress {
    let mut p = start();
    play_stage(&mut p);
    play_stage(&mut p);
    p.sell(content(), T, &vec![(item("gearbox"), 1_000_000)]).unwrap();
    p
}

#[test]
fn the_day_limit_holds() {
    let (c, mut p, wool) = (content(), trader(), item("wool"));
    for day in [0, 1, 2, 9] {
        p.buy(c, T, day * DAY, wool, 1000).unwrap();
        p.buy(c, T, day * DAY + 1, wool, 2000).unwrap();
        assert_eq!(p.buy(c, T, (day + 1) * DAY - 1, wool, 1), Err(Refusal::Busy {}), "day {day}");
    }
    // Time never goes back, but if it did, it would not open a new day.
    assert_eq!(p.buy(c, T, 0, wool, 1), Err(Refusal::Busy {}));
    p.buy(c, T, 10 * DAY, wool, 1).unwrap();
    assert_eq!(p.team(T).unwrap().bought.len(), 1);
    // Every stage has its own limit.
    play_stage(&mut p);
    let left = |p: &Progress| p.offers(c, T, 11 * DAY).unwrap().iter().find(|o| o.item == wool).unwrap().left;
    assert_eq!(left(&p), 6000);
    play_stage(&mut p);
    assert_eq!(left(&p), 20000);
}

#[test]
fn market_numbers_at_the_edges() {
    let (mut c, mut p, wool) = (content().clone(), trader(), item("wool"));
    let offer = |c: &Content, p: &Progress| p.offers(c, T, 0).unwrap().iter().find(|o| o.item == wool).copied();
    let sorted = |c: &Content, p: &Progress| p.offers(c, T, 0).unwrap().windows(2).all(|w| w[0].item < w[1].item);
    c.resources.reverse();
    assert!(sorted(&c, &p));
    // The same product from two kinds of ground is one offer.
    c.resources.extend(c.resources.clone());
    assert!(sorted(&c, &p));

    c.items[usize::from(wool.0)].value = 3;
    c.balance.insert("market_special_price_pct".into(), 150);
    assert_eq!(offer(&c, &p).unwrap().price, 5, "rounded up");
    c.items[usize::from(wool.0)].value = 0;
    assert_eq!(offer(&c, &p), None, "nothing is given away");
    c.items[usize::from(wool.0)].value = 3;

    // Less for sale than what is bought already.
    p.buy(&c, T, 0, wool, 10).unwrap();
    c.balance.insert("market_special_per_day_stage_3".into(), 5);
    assert_eq!(offer(&c, &p).unwrap().left, 0);

    // Far too big numbers are refused, and nothing wraps around.
    c.balance.insert("market_special_per_day_stage_3".into(), i64::MAX);
    c.balance.insert("market_special_price_pct".into(), i64::MAX);
    let before = p.clone();
    assert!(offer(&c, &p).unwrap().price > u64::MAX / 200);
    assert_eq!(p.buy(&c, T, 0, wool, 1 << 30), Err(Refusal::Invalid {}));
    c.items[usize::from(wool.0)].value = u32::MAX;
    let much = vec![(wool, u32::MAX); 2];
    assert_eq!(p.sell(&c, T, &much), Err(Refusal::Invalid {}));
    assert_eq!(p, before);
    p.sell(&c, T, &vec![(wool, u32::MAX)]).unwrap();
    let before = p.clone();
    assert_eq!(p.sell(&c, T, &vec![(wool, u32::MAX)]), Err(Refusal::NoRoom {}));
    assert_eq!(p, before);
}

pub(crate) fn bytes(p: &Progress) -> Vec<u8> {
    let mut out = vec![];
    p.write(&mut out);
    out
}
pub(crate) fn reload(c: &Content, p: &Progress) -> Progress {
    Progress::read(c, 0, &mut Reader::new(&bytes(p))).unwrap()
}
fn stage_of(p: &Progress) -> usize {
    usize::from(p.team(T).unwrap().stage().0)
}

/// Content changes between two versions of the game. Old saves go on, nothing gets lost.
#[test]
fn saves_survive_new_content() {
    let old = content();
    let plank = item("plank");
    let coins = |i: ItemId, n: u32| u64::from(old.item(i).unwrap().value) * u64::from(n);

    // A stage after the last one.
    let mut p = start();
    p.set_delivery_pct(T, 50).unwrap();
    while play_stage(&mut p) != Done::Finished {}
    assert_eq!(reload(old, &p), p);
    let mut c = old.clone();
    let mut more = c.stages[0].clone();
    (more.id, more.order, more.delivery) = ("more".into(), 6, vec![(plank, 10)]);
    c.stages.push(more);
    let q = reload(&c, &p);
    assert!(!q.team(T).unwrap().finished());
    assert_eq!(stage_of(&q), 5);
    assert_eq!(q.wants(&c, T, Goal::Stage).unwrap(), [(plank, 5)]);

    // A cost that goes down, or away: the surplus is paid out.
    let mut p = start();
    let u = unlock("first_tools");
    let (i, n) = p.wants(old, T, Goal::Unlock(u)).unwrap()[0];
    p.give(old, T, Goal::Unlock(u), &vec![(i, n - 1)]).unwrap();
    let mut c = old.clone();
    c.unlocks[usize::from(u.0)].cost = vec![(i, n - 3)];
    let mut q = reload(&c, &p);
    assert_eq!(q.team(T).unwrap().coins(), coins(i, 2));
    assert!(coins(i, 2) > 0);
    assert_eq!(q.wants(&c, T, Goal::Unlock(u)).unwrap(), []);
    assert_eq!(q.give(&c, T, Goal::Unlock(u), &vec![]), Ok(Some(Done::Unlocked(u))));
    c.unlocks[usize::from(u.0)].cost = vec![(plank, 4), (item("nail"), 1)];
    c.unlocks[usize::from(u.0)].cost.retain(|(j, _)| *j != i);
    let q = reload(&c, &p);
    assert_eq!(q.team(T).unwrap().coins(), coins(i, n - 1));
    assert_eq!(reload(&c, &q), q, "it is paid out once");

    // The same for the big delivery.
    let mut p = start();
    let (i, n) = p.wants(old, T, Goal::Stage).unwrap()[0];
    p.give(old, T, Goal::Stage, &vec![(i, n)]).unwrap();
    let mut c = old.clone();
    c.stages[stage_of(&p)].delivery[0].1 = n - 1;
    assert_eq!(reload(&c, &p).team(T).unwrap().coins(), coins(i, 1));
    c.stages[stage_of(&p)].delivery.remove(0);
    assert_eq!(reload(&c, &p).team(T).unwrap().coins(), coins(i, n));

    // Something new that is there from the start, and that the next unlock needs.
    let p = start();
    let mut c = old.clone();
    let mut camp = c.unlocks.iter().find(|x| x.how == How::Start).unwrap().clone();
    camp.id = "zzz".into();
    let recipe = old.find_recipe("nail").unwrap();
    camp.recipes = vec![recipe];
    let added = UnlockId(c.unlocks.len() as u16);
    c.unlocks[usize::from(u.0)].needs.push(added);
    c.unlocks.push(camp);
    let q = reload(&c, &p);
    assert!(q.wants(&c, T, Goal::Unlock(u)).is_ok());
    assert!(q.team(T).unwrap().may_make(recipe));

    // Something paid for in part is there from the start now.
    let mut p = start();
    let (i, _) = p.wants(old, T, Goal::Unlock(u)).unwrap()[0];
    p.give(old, T, Goal::Unlock(u), &vec![(i, 2)]).unwrap();
    let mut c = old.clone();
    c.unlocks[usize::from(u.0)].how = How::Start;
    assert_eq!(reload(&c, &p).team(T).unwrap().coins(), coins(i, 2));
}

#[test]
fn everything_asked_for_has_a_value() {
    // Otherwise a refund would pay nothing for it.
    let c = content();
    let asked = c.unlocks.iter().flat_map(|u| &u.cost).chain(c.stages.iter().flat_map(|s| &s.delivery));
    for (i, _) in asked {
        assert!(c.item(*i).unwrap().value > 0, "{}", c.item(*i).unwrap().id);
    }
}

#[test]
fn refunds_add_up() {
    let old = content();
    let (plank, u) = (item("plank"), unlock("first_tools"));
    let value = u64::from(old.item(plank).unwrap().value);
    let mut c = old.clone();
    let first = usize::from(start().team(T).unwrap().stage().0);
    c.stages[first].delivery.push((plank, 50));
    let mut p = start();
    p.sell(&c, T, &vec![(plank, 100)]).unwrap();
    p.give(&c, T, Goal::Unlock(u), &vec![(plank, 3)]).unwrap();
    p.give(&c, T, Goal::Stage, &vec![(plank, 4)]).unwrap();
    // A plan that is found from now on can't be paid for any more, even if a cost is left in.
    c.unlocks[usize::from(u.0)].how = How::Found;
    c.stages[first].delivery.pop();
    let q = reload(&c, &p);
    assert_eq!(q.team(T).unwrap().coins(), 107 * value);
    assert_eq!(q.wants(&c, T, Goal::Unlock(u)), Err(Refusal::NotPossibleHere {}));
}

#[test]
fn a_smaller_team_is_saved() {
    let mut c = content().clone();
    let mut p = start();
    p.set_delivery_pct(T, 40).unwrap();
    assert_eq!(reload(&c, &p), p);
    while play_stage(&mut p) != Done::Finished {}
    p.set_delivery_pct(T, 20).unwrap();
    let mut more = c.stages[0].clone();
    (more.id, more.order, more.delivery) = ("more".into(), 6, vec![(item("plank"), 10)]);
    c.stages.push(more);
    assert_eq!(reload(&c, &p).wants(&c, T, Goal::Stage).unwrap(), [(item("plank"), 2)]);
}

#[test]
fn two_items_that_become_one_are_added_up() {
    let (c, mut p, u) = (content(), start(), unlock("first_tools"));
    let (plank, bar) = (item("plank"), item("iron_bar"));
    p.give(c, T, Goal::Unlock(u), &vec![(plank, 3), (bar, 2)]).unwrap();
    let mut names = c.names();
    names.values_mut().flatten().filter(|n| *n == "iron_bar").for_each(|n| *n = "plank".into());
    let table = c.renumber(&names);
    let q = Progress::read(c, 0, &mut Reader::renumbered(&bytes(&p), &table)).unwrap();
    let left = |p: &Progress, i| p.wants(c, T, Goal::Unlock(u)).unwrap().iter().find(|w| w.0 == i).unwrap().1;
    assert_eq!((left(&q, plank), left(&q, bar)), (left(&p, plank) - 2, left(&p, bar) + 2));
}

/// The numbers in a save are places in sorted lists. New content moves them.
#[test]
fn saves_are_renumbered() {
    let (old, mut p) = (content(), trader());
    p.buy(old, T, 0, item("wool"), 7).unwrap();
    let u = open(&p)[0];
    let half: Amounts = p.wants(old, T, Goal::Unlock(u)).unwrap().iter().map(|(i, n)| (*i, n.div_ceil(2))).collect();
    p.give(old, T, Goal::Unlock(u), &half).unwrap();
    let (first, _) = p.wants(old, T, Goal::Stage).unwrap()[0];
    p.give(old, T, Goal::Stage, &vec![(first, 3)]).unwrap();

    // Something new at the front of every list: all numbers go up by one.
    let mut c = old.clone();
    c.items.insert(0, c.items[0].clone());
    c.unlocks.insert(0, c.unlocks.iter().find(|u| u.how == How::Research || u.how == How::Milestone).unwrap().clone());
    c.stages.insert(0, c.stages[0].clone());
    c.items[0].id = "0".into();
    c.unlocks[0].id = "0".into();
    c.stages[0].id = "0".into();
    for u in &mut c.unlocks {
        u.cost.iter_mut().for_each(|(i, _)| i.0 += 1);
        u.needs.iter_mut().for_each(|n| n.0 += 1);
    }
    for s in &mut c.stages {
        s.delivery.iter_mut().for_each(|(i, _)| i.0 += 1);
    }
    let table = c.renumber(&old.names());
    let q = Progress::read(&c, 0, &mut Reader::renumbered(&bytes(&p), &table)).unwrap();
    let (a, b) = (p.team(T).unwrap(), q.team(T).unwrap());
    assert_eq!(b.stage().0, a.stage().0 + 1);
    assert_eq!(b.coins(), a.coins());
    assert!(a.unlocked().iter().all(|u| b.unlocked().contains(&UnlockId(u.0 + 1))));
    assert_eq!(b.unlocked().len(), a.unlocked().len());
    assert_eq!(b.bought.get(&ItemId(item("wool").0 + 1)), Some(&7));
    for (goal, new) in [(Goal::Unlock(u), Goal::Unlock(UnlockId(u.0 + 1))), (Goal::Stage, Goal::Stage)] {
        let up: Amounts = p.wants(old, T, goal).unwrap().iter().map(|(i, n)| (ItemId(i.0 + 1), *n)).collect();
        assert_eq!(q.wants(&c, T, new).unwrap(), up);
    }
}

/// What no content could explain is refused.
#[test]
fn impossible_saves_are_refused() {
    let c = content();
    type Damage = fn(&mut TeamProgress);
    let none = u16::MAX;
    let damages: [Damage; 7] = [
        |t| t.stage = StageId(u16::MAX),
        |t| t.delivery_pct = 0,
        |t| t.delivery_pct = 1001,
        |t| t.next_pct = 0,
        |t| t.next_pct = 1001,
        |t| t.bought = [(ItemId(u16::MAX), 1)].into(),
        |t| t.damage(UnlockId(u16::MAX), ItemId(u16::MAX), 0),
    ];
    for (i, damage) in damages.iter().enumerate() {
        let mut p = start();
        damage(p.teams.get_mut(&T).unwrap());
        assert_eq!(Progress::read(c, 0, &mut Reader::new(&bytes(&p))), Err(Bad::Value), "damage {i}");
    }
    let u = unlock("first_tools");
    for (which, unlock, item) in [(1, UnlockId(none), item("plank")), (1, u, ItemId(none)), (2, u, ItemId(none))] {
        let mut p = start();
        p.teams.get_mut(&T).unwrap().damage(unlock, item, which);
        assert_eq!(Progress::read(c, 0, &mut Reader::new(&bytes(&p))), Err(Bad::Value));
    }
    // The same team twice. Teams out of order can't be either.
    let one = bytes(&start());
    let twice = [&[2], &one[1..], &one[1..]].concat();
    assert_eq!(Progress::read(c, 0, &mut Reader::new(&twice)), Err(Bad::Value));
}

#[test]
fn a_day_to_come_does_not_close_the_market() {
    let (c, mut p, wool) = (content(), trader(), item("wool"));
    p.buy(c, T, 900 * DAY, wool, 3000).unwrap();
    let mut q = Progress::read(c, 2 * DAY, &mut Reader::new(&bytes(&p))).unwrap();
    assert_eq!(q.buy(c, T, 2 * DAY, wool, 1), Err(Refusal::Busy {}));
    q.buy(c, T, 3 * DAY, wool, 1).unwrap();
}

#[test]
fn a_prize_is_won_at_any_stage_once_and_nothing_else_is_given_so() {
    let (c, mut p) = (content(), start());
    let id = |name: &str| (0..).map(UnlockId).zip(&c.unlocks).find(|(_, u)| u.id == name).unwrap().0;
    let prize = id("prize_champions_banner");
    assert!(p.could_find(c, T).all(|u| u != prize), "never found");
    assert_eq!(p.find(c, T, prize), Err(Refusal::NotUnlocked {}), "its stage is the last");
    assert_eq!(p.award(c, T, prize), Ok(()));
    assert!(p.team(T).unwrap().unlocked().contains(&prize));
    assert_eq!(p.award(c, T, prize), Err(Refusal::Invalid {}));
    assert_eq!(p.award(c, T, id("plan_false_heart")), Err(Refusal::NoSuchThing {}));
}
