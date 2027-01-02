//! The very rare finds: they come while somebody plays, go to whoever holds the place, and
//! nothing about them is lost in a save.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_TICK};
use ff_content::{Content, How};
use ff_world::Find;

const MINUTE: u32 = 60 * 60;
const SECOND: u32 = 60;

/// One after a minute of play, down at once or after `warning` minutes, open in six seconds.
fn quick(warning: i64) -> Content {
    let mut c = easy_content(false);
    for (id, value) in [
        ("find_gap_min_minutes", 1),
        ("find_gap_max_minutes", 1),
        ("find_warning_minutes", warning),
        ("find_open_seconds", 6),
        ("find_near_m", 15),
        ("find_far_m", 40),
    ] {
        c.balance.insert(id.into(), value);
    }
    c
}

fn find(g: &Game) -> Find {
    g.w.finds().iter().find(|f| f.opened.is_none()).expect("a find").clone()
}

fn events(g: &mut Game) -> Vec<Event> {
    g.w.take_events()
}

fn lands(g: &mut Game) -> Find {
    g.run(MINUTE + SECOND);
    find(g)
}

/// Walks `who` there.
fn go(g: &mut Game, who: PlayerId, to: Pos) {
    let me = std::mem::replace(&mut g.me, who);
    g.walk(to.x, to.z);
    g.me = me;
}

fn inside(g: &Game, who: PlayerId, f: &Find) -> bool {
    let p = g.w.players().get(who).unwrap().pos;
    let (x, z) = (i64::from(p.x - f.pos.x), i64::from(p.z - f.pos.z));
    x * x + z * z <= 6000 * 6000
}

#[test]
fn it_is_foretold_falls_and_is_gone_and_only_play_counts() {
    let mut g = Game::new(quick(1));
    let me = g.me;
    g.run(MINUTE / 2);
    g.w.apply(&leave(me)).unwrap();
    g.run(10 * MINUTE);
    assert!(g.w.finds().is_empty(), "nobody is here, so no time passes for finds");
    g.w.apply(&join("Ada", 0)).unwrap();
    events(&mut g);

    g.run(MINUTE / 2 + SECOND);
    let f = find(&g);
    assert!(events(&mut g).iter().any(|e| matches!(e, Event::FindForetold { pos, .. } if *pos == f.pos)));
    assert!(g.w.map().land().water(f.pos.x, f.pos.z).is_none());
    assert_eq!(f.lands - g.w.play_ticks(), f.lands.saturating_sub(g.w.play_ticks()));
    g.run(MINUTE + SECOND);
    assert!(events(&mut g).iter().any(|e| matches!(e, Event::FindFell { .. })));

    let stays = f.ends - f.lands;
    g.run(u32::try_from(stays * STEPS_PER_TICK).unwrap());
    assert!(events(&mut g).iter().any(|e| matches!(e, Event::FindGone { .. })));
    assert!(g.w.finds().is_empty());
    // The next one comes all the same.
    assert_eq!(lands(&mut g).number, 2);
}

#[test]
fn two_of_a_team_open_it_and_share_what_is_in_it() {
    let mut c = quick(0);
    // Long enough for Bob to get there before Ada is done.
    c.balance.insert("find_open_seconds".into(), 60);
    let mut g = Game::new(c);
    let ada = g.me;
    let bob = g.join("Bob", 0);
    let f = lands(&mut g);
    events(&mut g);
    go(&mut g, ada, f.pos);
    assert!(inside(&g, ada, &f), "Ada got there");
    let before = find(&g).held;
    g.run(SECOND);
    let alone = find(&g).held - before;
    go(&mut g, bob, f.pos);
    assert!(inside(&g, bob, &f), "Bob got there");
    let before = find(&g).held;
    g.run(SECOND);
    assert_eq!(find(&g).held - before, 2 * alone, "two are twice as fast");

    g.run(30 * SECOND);
    let seen = events(&mut g);
    assert!(seen.iter().any(|e| matches!(e, Event::FindOpened { team, .. } if *team == TeamId(0))));
    let c = g.w.content().clone();
    let kind = c.finds.iter().find(|k| k.id == f.kind).unwrap();
    let plans: Vec<_> =
        seen.iter().filter_map(|e| if let Event::Unlocked { unlock } = e { Some(*unlock) } else { None }).collect();
    assert_eq!(plans.len(), kind.drawings as usize);
    for u in plans {
        assert_eq!(c.unlock(u).unwrap().how, How::Found);
    }

    let parts = |who: PlayerId| {
        let bag = &g.w.players().get(who).unwrap().bag;
        c.parts.iter().map(|p| bag.count(p.item)).sum::<u32>()
    };
    let (mine, theirs) = (parts(ada), parts(bob));
    assert!(mine + theirs >= kind.parts, "{mine} and {theirs} of {}", kind.parts);
    assert!(mine > 0 && theirs > 0, "both have some");
    assert!(g.w.finds().is_empty(), "emptied, so it is gone");
    assert!(g.w.imbalance().is_empty(), "{:?}", g.w.imbalance());
}

#[test]
fn two_teams_hold_each_other_up() {
    let mut g = Game::new(quick(0));
    let ada = g.me;
    let eve = g.join("Eve", 2);
    let f = lands(&mut g);
    go(&mut g, ada, f.pos);
    g.run(SECOND);
    go(&mut g, eve, f.pos);
    let held = find(&g).held;
    g.run(20 * SECOND);
    assert_eq!(find(&g).held, held, "nobody gets on");
    assert!(held > 0);
    g.w.apply(&leave(eve)).unwrap();
    g.run(10 * SECOND);
    assert!(g.w.finds().iter().all(|f| f.opened != Some(TeamId(2))));
    assert!(g.w.players().get(ada).unwrap().bag.slots().iter().any(Option::is_some));
}

/// Each stands in the other's way, but not for ever: the find goes, nobody has it, and the next one comes.
#[test]
fn two_teams_do_not_keep_it_there_for_ever() {
    let mut c = quick(0);
    c.finds.iter_mut().for_each(|k| k.stays_minutes = 1);
    let mut g = Game::new(c);
    let ada = g.me;
    let eve = g.join("Eve", 2);
    let f = lands(&mut g);
    go(&mut g, ada, f.pos);
    go(&mut g, eve, f.pos);
    assert!(g.w.play_ticks() < f.ends && inside(&g, ada, &f) && inside(&g, eve, &f), "both are there in time");
    events(&mut g);
    while g.w.play_ticks() < f.ends + 1 {
        g.w.advance();
    }
    assert_eq!(find(&g).number, f.number, "who has begun may finish");
    g.run(7 * SECOND);
    assert!(inside(&g, ada, &f) && inside(&g, eve, &f));
    let seen = events(&mut g);
    assert_eq!(seen.iter().filter(|e| matches!(e, Event::FindGone { .. })).count(), 1);
    assert!(!seen.iter().any(|e| matches!(e, Event::FindOpened { .. })));
    assert!(g.w.finds().is_empty());
    for who in [ada, eve] {
        let parts: u32 = g.w.players().get(who).unwrap().bag.slots().iter().flatten().map(|s| s.amount).sum();
        assert_eq!(parts, 1, "a draw leaves one key part");
    }
    assert!(g.w.imbalance().is_empty(), "{:?}", g.w.imbalance());
    assert_eq!(lands(&mut g).number, f.number + 1);
}

#[test]
fn a_team_alone_that_has_begun_finishes_after_the_end() {
    let mut c = quick(0);
    c.finds.iter_mut().for_each(|k| k.stays_minutes = 1);
    c.balance.insert("find_open_seconds".into(), 30);
    let mut g = Game::new(c);
    let ada = g.me;
    let f = lands(&mut g);
    while g.w.play_ticks() + u64::from(20 * SECOND) / STEPS_PER_TICK < f.ends {
        g.w.advance();
    }
    go(&mut g, ada, f.pos);
    assert!(g.w.play_ticks() < f.ends && inside(&g, ada, &f));
    events(&mut g);
    g.run(31 * SECOND);
    assert!(g.w.play_ticks() > f.ends);
    assert!(events(&mut g).iter().any(|e| matches!(e, Event::FindOpened { team, .. } if *team == TeamId(0))));
}

#[test]
fn what_no_bag_holds_waits_in_it_and_nobody_else_gets_it() {
    let mut g = Game::new(quick(0));
    let f = lands(&mut g);
    let ada = g.me;
    while g.w.players().get(ada).unwrap().bag.slots().iter().any(Option::is_none) {
        g.conjure(&["cut_stone"]);
    }
    go(&mut g, ada, f.pos);
    g.run(10 * SECOND);
    let waits = g.w.finds().iter().find(|w| w.number == f.number).expect("it stays").clone();
    assert_eq!(waits.opened, Some(TeamId(0)));
    let count: u32 = waits.left.values().sum();
    assert!(count > 0);

    let eve = g.join("Eve", 2);
    go(&mut g, eve, f.pos);
    g.run(3 * SECOND);
    assert!(g.w.players().get(eve).unwrap().bag.slots().iter().all(Option::is_none), "not theirs");

    let bea = g.join("Bea", 0);
    go(&mut g, bea, f.pos);
    g.run(3 * SECOND);
    assert!(g.w.finds().iter().all(|w| w.number != f.number), "a teammate takes the rest");
    assert!(g.w.imbalance().is_empty());
}

#[test]
fn nobody_walls_it_in() {
    let mut g = Game::new(quick(0));
    let f = lands(&mut g);
    let ada = g.me;
    go(&mut g, ada, Pos::new(f.pos.x + 8000, f.pos.y, f.pos.z));
    g.conjure(&["plank", "plank", "peg"]);
    let c = g.w.content().clone();
    let pos = floor(&g.w, size(&c, &kind(&c, "chest")).unwrap(), f.pos.x + 8000, f.pos.z + 1000, 0);
    let place = PlayerCommand::Place { kind: kind(&c, "chest"), pos, turn: QuarterTurn::default() };
    assert_eq!(g.attempt(place), Err(Refusal::Blocked {}));
}

#[test]
fn the_same_world_gives_the_same_finds_and_a_save_keeps_them() {
    let play = || {
        let mut g = Game::new(quick(0));
        let f = lands(&mut g);
        let ada = g.me;
        go(&mut g, ada, f.pos);
        g.run(2 * SECOND);
        g
    };
    let (mut a, mut b) = (play(), play());
    assert!(a.w.sections() == b.w.sections());
    let f = find(&a);
    assert!(f.held > 0 && f.holder == Some(TeamId(0)), "halfway");

    let mut c = loaded(&a.w, &a.w.sections()).unwrap();
    assert!(c.sections() == a.w.sections());
    for _ in 0..10 * SECOND {
        a.w.advance();
        b.w.advance();
        c.advance();
    }
    assert!(a.w.sections() == b.w.sections() && a.w.sections() == c.sections());
    assert!(a.w.finds().is_empty());
}
