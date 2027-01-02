//! The great fair, the plague and the siege: far apart, won by bringing goods, each team
//! for itself, and nothing about them is lost in a save.

mod common;

use common::*;
use ff_api::*;
use ff_content::Content;
use ff_world::Call;

const MINUTE: u32 = 60 * 60;
const SECOND: u32 = 60;

/// The first after a minute, down at once, three crafts of the goods (a hundred each) win it. No finds in between.
fn quick() -> Content {
    let mut c = easy_content(false);
    c.finds.clear();
    for (id, value) in [
        ("call_gap_min_minutes", 1),
        ("call_gap_max_minutes", 1),
        ("call_warning_minutes", 0),
        ("find_near_m", 15),
        ("find_far_m", 40),
    ] {
        c.balance.insert(id.into(), value);
    }
    for call in &mut c.calls {
        call.amount = 300;
    }
    c
}

fn begins(g: &mut Game) -> Call {
    g.run(MINUTE + SECOND);
    g.w.calls().last().expect("a call").clone()
}

fn wanted(g: &Game, call: &Call) -> String {
    let c = g.w.content();
    let kind = c.calls.iter().find(|k| k.id == call.kind).unwrap();
    c.item(kind.wants).unwrap().id.clone()
}

fn go(g: &mut Game, who: PlayerId, call: &Call) {
    let me = std::mem::replace(&mut g.me, who);
    g.walk(call.pos.x, call.pos.z);
    g.me = me;
}

/// Hands over all that is wanted and in the bag.
fn give(g: &mut Game, who: PlayerId, call: &Call) {
    let item = g.item(&wanted(g, call));
    let amount = g.w.players().get(who).unwrap().bag.count(item);
    g.try_as(who, PlayerCommand::GiveToCall { item, amount }).unwrap();
}

fn answered(events: &[Event]) -> Vec<TeamId> {
    events.iter().filter_map(|e| if let Event::CallAnswered { team, .. } = e { Some(*team) } else { None }).collect()
}

#[test]
fn coming_gives_a_gift_and_bringing_the_goods_wins_the_prize() {
    let mut g = Game::new(quick());
    let ada = g.me;
    let call = begins(&mut g);
    assert!(g.w.take_events().iter().any(|e| matches!(e, Event::CallBegan { .. })));
    let coins = g.w.progress().team(TeamId(0)).unwrap().coins();

    let item = wanted(&g, &call);
    g.conjure(&[&item, &item]);
    go(&mut g, ada, &call);
    g.run(2 * SECOND);
    let share = g.w.calls()[0].teams[&TeamId(0)].clone();
    assert_eq!((share.given, g.has(&item)), (0, 200), "standing there takes nothing");
    let some = PlayerCommand::GiveToCall { item: g.item(&item), amount: 50 };
    g.act(some);
    assert_eq!((g.w.calls()[0].teams[&TeamId(0)].given, g.has(&item)), (50, 150), "as much as she says");
    assert!(
        g.try_as(ada, PlayerCommand::GiveToCall { item: g.item(&item), amount: 151 }).is_err(),
        "not what she lacks"
    );
    give(&mut g, ada, &call);
    let share = g.w.calls()[0].teams[&TeamId(0)].clone();
    assert_eq!((share.given, share.answered, g.has(&item)), (200, false, 0), "what she had is handed over");
    let gifted: u32 = g.w.content().parts.iter().map(|p| g.w.players().get(ada).unwrap().bag.count(p.item)).sum();
    assert!(gifted >= g.w.content().calls[0].gift_parts.min(1), "the gift for coming");

    g.conjure(&[&item, &item]);
    give(&mut g, ada, &call);
    g.run(2 * SECOND);
    let seen = g.w.take_events();
    assert_eq!(answered(&seen), [TeamId(0)]);
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    let book = again.book(TeamId(0)).unwrap();
    assert!(book.honours.contains(&call.kind));
    assert_eq!(book.fresh, None, "hand crafting never earns the machine bonus");
    assert_eq!(g.has(&item), 100, "no more than was asked");
    let c = g.w.content().clone();
    let kind = c.calls.iter().find(|k| k.id == call.kind).unwrap();
    assert_eq!(g.w.progress().team(TeamId(0)).unwrap().coins(), coins + u64::from(kind.coins));
    let parts: u32 = c.parts.iter().map(|p| g.w.players().get(ada).unwrap().bag.count(p.item)).sum();
    assert!(parts >= kind.parts + kind.gift_parts, "{parts}");
    assert!(g.w.imbalance().is_empty(), "{:?}", g.w.imbalance());

    g.run(5 * SECOND);
    assert!(answered(&g.w.take_events()).is_empty(), "won once");
}

#[test]
fn each_team_wins_for_itself_and_the_next_one_is_another() {
    let mut g = Game::new(quick());
    let ada = g.me;
    let eve = g.join("Eve", 2);
    let call = begins(&mut g);
    let item = wanted(&g, &call);
    for who in [ada, eve] {
        let me = std::mem::replace(&mut g.me, who);
        g.conjure(&[&item, &item, &item]);
        g.me = me;
    }
    g.w.take_events();
    for who in [ada, eve] {
        let item = g.item(&item);
        let far = g.try_as(who, PlayerCommand::GiveToCall { item, amount: 1 });
        assert_eq!(far, Err(Refusal::TooFar {}));
        go(&mut g, who, &call);
        give(&mut g, who, &call);
    }
    g.run(2 * SECOND);
    let teams = &g.w.calls()[0].teams;
    assert_eq!([teams[&TeamId(0)].answered, teams[&TeamId(2)].answered], [true, true]);

    let stays = g.w.calls()[0].ends - g.w.call_ticks();
    g.run(u32::try_from(stays * ff_base::STEPS_PER_TICK).unwrap() + 2 * MINUTE);
    assert!(g.w.take_events().iter().any(|e| matches!(e, Event::CallOver { .. })));
    let next = g.w.calls().last().expect("the next").clone();
    assert!(next.number == 2 && next.kind != call.kind);
}

#[test]
fn a_save_keeps_it_halfway() {
    let play = || {
        let mut g = Game::new(quick());
        let call = begins(&mut g);
        let item = wanted(&g, &call);
        g.conjure(&[&item]);
        let ada = g.me;
        go(&mut g, ada, &call);
        give(&mut g, ada, &call);
        g.run(2 * SECOND);
        g
    };
    let (mut a, mut b) = (play(), play());
    assert!(a.w.sections() == b.w.sections());
    assert_eq!(a.w.calls()[0].teams[&TeamId(0)].given, 100);
    let mut c = loaded(&a.w, &a.w.sections()).unwrap();
    assert!(c.sections() == a.w.sections());
    for _ in 0..5 * SECOND {
        a.w.advance();
        b.w.advance();
        c.advance();
    }
    assert!(a.w.sections() == b.w.sections() && a.w.sections() == c.sections());
}

#[test]
fn a_warning_reserves_one_load_and_the_excess_still_sells() {
    let mut c = easy_content(true);
    c.calls.retain(|kind| kind.id == "siege");
    c.calls[0].amount = 5;
    c.balance.insert("call_gap_min_minutes".into(), 1);
    c.balance.insert("call_gap_max_minutes".into(), 1);
    c.balance.insert("call_warning_minutes".into(), 1);
    c.machines.iter_mut().filter(|m| m.id == "shaping_bench").for_each(|m| m.build_cost.clear());
    let mut g = Game::new(c);
    let call = begins(&mut g);
    let at = g.pos();
    let bench = g.place("shaping_bench", at.x - 6000, at.z, 0);
    g.conjure(&["oak_log"]);
    g.act(PlayerCommand::SetRecipe { entity: bench, recipe: Some(g.recipe("plank")) });
    g.act(PlayerCommand::Put { entity: bench, item: g.item("oak_log"), amount: 4 });
    g.run(30 * SECOND);
    let team = TeamId(0);
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(again.book(team).unwrap().fresh, Some((call.number, 5)));
    let plank = g.item("plank");
    assert_eq!(again.market_view(team).goods.iter().find(|g| g.item == plank).unwrap().fresh, 1);
    assert_eq!(again.sections(), g.w.sections());
    g.assert_balanced();
}
