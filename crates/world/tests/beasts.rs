//! Wolves and angry boar: two players see them, light keeps wolves off, blades kill them, and whom they strike down
//! loses only the way back.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_combat::{maths, Field, BOW, BRACE, POWER};
use ff_content::Content;

const WOLF: u8 = 3;
const BOAR: u8 = 1;

/// Ada and Bo of one team, in a night that has always been there, with no strays and no wait.
fn night(more: &[(&str, i64)]) -> (Game, PlayerId) {
    night_with(more, |_| {})
}

fn night_with(more: &[(&str, i64)], change: impl Fn(&mut Content)) -> (Game, PlayerId) {
    let mut c = easy_content(true);
    change(&mut c);
    let ours = [("stray_dark_permille", 0), ("stray_first_played_minutes", 0), ("stray_most_per_player", 0)];
    for (id, value) in ours.iter().chain([("wolf_every_seconds", 1), ("boar_charge_mm", 0)].iter()).chain(more) {
        assert!(c.balance.insert((*id).into(), *value).is_some(), "{id} is not in the balance files");
    }
    let mut g = Game::new(c);
    let bo = g.join("Bo", 0);
    (g, bo)
}

/// The beasts of a kind that are told to who stands here.
fn seen(g: &Game, who: PlayerId, kind: u8) -> Vec<(u16, Pos)> {
    let at = g.w.players().get(who).unwrap().pos;
    let near = g.w.game_near(g.w.step(), &[(at.x, at.z)], 100_000);
    let angry = near.into_iter().filter(|a| a.kind == kind && g.w.beasts().get(a.id).is_some());
    angry.map(|a| (a.id, Pos::new(a.x, at.y, a.z))).collect()
}

fn flat(a: Pos, b: Pos) -> f64 {
    f64::from(a.x - b.x).hypot(f64::from(a.z - b.z))
}

fn until(g: &mut Game, seconds: u64, what: &str, mut done: impl FnMut(&Game) -> bool) {
    for _ in 0..seconds * STEPS_PER_SECOND {
        if done(g) {
            return;
        }
        g.run(1);
    }
    panic!("{what}: {:?} at {:?}", g.w.beasts(), g.pos());
}

/// The world goes on in the same way after it was saved and loaded here.
fn same_after_loading(g: &mut Game, steps: u32) {
    let mut again = loaded(&g.w, &g.w.sections()).unwrap();
    for _ in 0..steps {
        again.advance();
        g.w.advance();
    }
    assert!(again.sections() == g.w.sections());
}

#[test]
fn wolves_come_at_night_both_see_them_and_they_strike_down() {
    let (mut g, bo) = night(&[]);
    let (me, home) = (g.me, g.pos());
    let bag = g.w.players().get(me).unwrap().bag.clone();
    g.w.take_events();
    until(&mut g, 30, "none comes", |g| !seen(g, g.me, WOLF).is_empty());
    let first = seen(&g, me, WOLF);
    assert_eq!(first.len(), 2, "two together");
    assert!(first.iter().all(|(_, at)| flat(*at, home) >= 25_000.0), "{first:?}");
    assert_eq!(seen(&g, bo, WOLF), first);
    let wolf = PlayerId(BEASTS + u32::from(WOLF));
    assert!(g.w.take_events().iter().any(|e| matches!(e, Event::Noticed { by, .. } if *by == wolf)));
    same_after_loading(&mut g, 120);
    until(&mut g, 60, "they never bite", |g| g.w.fights().hurt(g.me).is_some() || g.w.fights().hurt(bo).is_some());
    same_after_loading(&mut g, 60);
    until(&mut g, 120, "they never strike anybody down", |g| g.w.fights().fallen().next().is_some());
    let down = g.w.fights().fallen().next().unwrap().0;
    assert!(g.w.take_events().iter().any(|e| matches!(e, Event::Fell { by, .. } if *by == wolf)));
    same_after_loading(&mut g, 60);
    until(&mut g, 60, "never up again", |g| !g.w.fights().has_fallen(down));
    assert_eq!(g.w.players().get(me).unwrap().bag, bag, "nothing is lost at home");
    g.assert_balanced();
}

#[test]
fn wolves_leave_a_friend_of_beasts_alone_and_go_for_their_mate() {
    let (mut g, bo) = night_with(&[], skilled);
    learns(&mut g.w, g.me, &["friend_of_beasts", "night_ear"]);
    until(&mut g, 60, "nobody hears a wolf", |g| {
        g.w.senses(g.me).is_some_and(|(what, at)| what == "a wolf" && flat(at, g.pos()) < 90_000.0)
    });
    until(&mut g, 200, "they never bite", |g| g.w.fights().hurt(bo).is_some() || g.w.fights().has_fallen(bo));
    g.run(60 * STEPS_PER_SECOND as u32);
    assert!(g.w.fights().hurt(g.me).is_none() && !g.w.fights().has_fallen(g.me));
}

#[test]
fn a_blade_kills_a_wolf_and_it_leaves_a_hide() {
    let (mut g, _) = night(&[("wolf_pack", 1), ("wolf_bite_pct", 0)]);
    until(&mut g, 30, "none comes", |g| !seen(g, g.me, WOLF).is_empty());
    let first = seen(&g, g.me, WOLF)[0].0;
    g.act(PlayerCommand::Draw {});
    let before = g.has("hide");
    // What screen and ears answer a hit with: the same word as for a blow on a person.
    let (me, mut hits) = (g.me, 0);
    for step in 0..180 * STEPS_PER_SECOND {
        let Some(at) = seen(&g, g.me, WOLF).into_iter().find(|(id, _)| *id == first).map(|(_, at)| at) else { break };
        let (x, z) = (i64::from(at.x - g.pos().x), i64::from(at.z - g.pos().z));
        let near = maths::hyp(x, z) < 2400;
        let wish = PlayerCommand::Fight {
            seen: g.w.step() + 1,
            yaw: if step / 90 % 2 == 0 { -70_000 } else { 70_000 },
            pitch: 30_000,
            turn: Field::looks(maths::atan2(-x, z)),
            reach: 0,
            buttons: if near && step % 90 < 40 { POWER } else { 0 },
            right: Axis::new(0),
            forward: Axis::new(0),
        };
        let _ = g.attempt(wish);
        g.run(1);
        let struck = |e: &Event| matches!(e, Event::Struck { by, who, damage, .. } if *by == me && who.0 == BEASTS + u32::from(WOLF) && *damage > 0);
        hits += g.w.take_events().iter().filter(|e| struck(e)).count();
    }
    assert!(g.w.beasts().get(first).is_none(), "it still stands: {:?}", g.w.beasts());
    assert_eq!(g.has("hide"), before + 2);
    assert_eq!(hits, 4, "one word for each of the four hits");
    g.assert_balanced();
}

#[test]
fn a_wolf_crouches_before_it_bites_and_a_guard_that_faces_it_stops_it() {
    let (mut g, _) = night(&[("wolf_pack", 1)]);
    until(&mut g, 30, "none comes", |g| !seen(g, g.me, WOLF).is_empty());
    let id = seen(&g, g.me, WOLF)[0].0;
    g.w.take_events();
    let wolf = PlayerId(BEASTS + u32::from(WOLF));
    let me = g.me;
    let (mut snarled, mut stopped) = (None, 0);
    g.act(PlayerCommand::Draw {});
    for step in 0..60 * STEPS_PER_SECOND {
        let Some(at) = seen(&g, me, WOLF).into_iter().find(|(w, _)| *w == id).map(|(_, at)| at) else { break };
        let (x, z) = (i64::from(at.x - g.pos().x), i64::from(at.z - g.pos().z));
        let _ = g.attempt(PlayerCommand::Fight {
            seen: g.w.step() + 1,
            yaw: 0,
            pitch: 0,
            turn: Field::looks(maths::atan2(-x, z)),
            reach: 0,
            buttons: BRACE,
            right: Axis::new(0),
            forward: Axis::new(0),
        });
        g.run(1);
        for e in g.w.take_events() {
            match e {
                Event::Noticed { by, pos, .. } if by == wolf && flat(pos, g.pos()) < 4000.0 => {
                    snarled.get_or_insert(step);
                }
                Event::Blocked { by, who, .. } if by == wolf && who == me => {
                    let since = step - snarled.expect("bitten without a snarl first");
                    assert!(since >= 30, "only {since} steps of warning");
                    stopped += 1;
                }
                _ => {}
            }
        }
        if stopped >= 3 {
            break;
        }
    }
    assert!(stopped >= 3, "{stopped} bites stopped: {:?}", g.w.beasts());
    assert!(g.w.fights().hurt(me).is_none_or(|h| h.life == g.w.fights().rules().life * 1000), "bitten through a guard");
    same_after_loading(&mut g, 120);
    g.assert_balanced();
}

#[test]
fn light_keeps_wolves_off() {
    let (mut g, _) = night(&[]);
    g.conjure(&["iron_bar", "plank"]);
    let at = g.pos();
    let lamp = g.place("lamp_post", at.x + 2000, at.z, 0);
    let stands = g.w.building().solid(lamp).unwrap().low;
    let mut came = false;
    for _ in 0..180 {
        g.run(STEPS_PER_SECOND as u32);
        for (_, pos) in seen(&g, g.me, WOLF) {
            came = true;
            assert!(flat(pos, stands) > 13_000.0, "into the light: {pos:?}");
        }
    }
    assert!(came);
    assert!(g.w.fights().hurt(g.me).is_none());
}

#[test]
fn a_boar_warns_charges_who_comes_too_near_and_runs_off() {
    let (mut g, bo) = night(&[("wolf_every_seconds", 0), ("boar_charge_mm", 8000)]);
    let step = g.w.step();
    let me = g.pos();
    let boar = g.w.game_near(step, &[(me.x, me.z)], 2_000_000).into_iter().filter(|a| a.kind == BOAR);
    let boar = boar.min_by_key(|a| (flat(Pos::new(a.x, 0, a.z), Pos::new(me.x, 0, me.z)) as u64, a.id)).unwrap();
    g.walk(boar.x, boar.z);
    until(&mut g, 120, "no charge", |g| !seen(g, g.me, BOAR).is_empty());
    let angry = seen(&g, g.me, BOAR)[0].0;
    assert!(seen(&g, bo, BOAR).iter().all(|(id, _)| *id == angry));
    same_after_loading(&mut g, 30);
    until(&mut g, 20, "it never hits", |g| g.w.fights().hurt(g.me).is_some());
    assert!(g.w.beasts().get(angry).is_none(), "after its charge it is calm");
    let at = g.w.game(angry, g.w.step()).unwrap();
    assert!(at.fleeing);
    same_after_loading(&mut g, 600);
    g.assert_balanced();
}

#[test]
fn an_arrow_turns_a_boar_on_the_archer() {
    let (mut g, _) = night(&[("wolf_every_seconds", 0), ("boar_charge_pct", 5)]);
    g.conjure(&["arrow"]);
    g.act(PlayerCommand::Equip { gear: [BOW, 0, 0, 0].into() });
    let me = g.pos();
    let near = g.w.game_near(g.w.step(), &[(me.x, me.z)], 2_000_000).into_iter().filter(|a| a.kind == BOAR);
    let boar = near.min_by_key(|a| (flat(Pos::new(a.x, 0, a.z), Pos::new(me.x, 0, me.z)) as u64, a.id)).unwrap().id;
    let at = g.w.game(boar, g.w.step()).unwrap();
    g.walk(at.x, at.z - 12_000);
    g.act(PlayerCommand::Draw {});
    g.run(150);
    for (shot, pitch) in [0, -4000, 4000, -8000, 8000, -12_000, 12_000, 0, -4000, 4000].into_iter().enumerate() {
        for n in 0..150 {
            if g.w.beasts().get(boar).is_some() {
                same_after_loading(&mut g, 30);
                until(&mut g, 20, "it never comes", |g| g.w.fights().hurt(g.me).is_some());
                g.assert_balanced();
                return;
            }
            let Some(a) = g.w.game(boar, g.w.step()) else { panic!("gone after {shot} shots") };
            let wish = PlayerCommand::Fight {
                seen: g.w.step() + 1,
                yaw: 0,
                pitch,
                turn: Field::looks(maths::atan2(-i64::from(a.x - g.pos().x), i64::from(a.z - g.pos().z))),
                reach: 0,
                buttons: if n < 100 { POWER } else { 0 },
                right: Axis::new(0),
                forward: Axis::new(0),
            };
            let _ = g.attempt(wish);
            g.run(1);
        }
    }
    panic!("never hit: {:?}", g.w.game(boar, g.w.step()));
}

#[test]
fn a_beast_takes_no_armour_and_the_world_still_loads() {
    let (mut g, _) = night(&[("wolf_bite_pct", 100)]);
    g.conjure(&["plate_helm", "plate_legs"]);
    g.act(PlayerCommand::Equip { gear: [0, 3, 0, 3].into() });
    let worn = g.w.pieces(g.me).to_vec();
    assert_eq!(worn.len(), 2);
    until(&mut g, 120, "never struck down", |g| g.w.fights().has_fallen(g.me));
    assert_eq!(g.w.pieces(g.me).len(), 2);
    same_after_loading(&mut g, 30);
}

#[test]
fn a_wolf_that_is_done_runs_off_before_it_is_gone() {
    let (mut g, bo) = night(&[("wolf_pack", 1), ("wolf_bite_pct", 0), ("wolf_stays_seconds", 5)]);
    until(&mut g, 30, "none comes", |g| !seen(g, g.me, WOLF).is_empty());
    let first = seen(&g, g.me, WOLF)[0].0;
    until(&mut g, 30, "it never turns", |g| g.w.beasts().get(first).is_none_or(|b| b.leaves));
    same_after_loading(&mut g, 30);
    let nearest = |g: &Game, at: Pos| {
        let both = [g.me, bo].map(|who| flat(at, g.w.players().get(who).unwrap().pos));
        both[0].min(both[1])
    };
    let mut last = 0.0;
    for _ in 0..60 * STEPS_PER_SECOND {
        let Some(b) = g.w.beasts().get(first) else { break };
        last = nearest(&g, Pos::new(b.x, 0, b.z));
        g.run(1);
    }
    assert!(g.w.beasts().get(first).is_none(), "still here: {:?}", g.w.beasts());
    assert!(last > 65_000.0, "gone at {last} mm, where it would fall over in front of them");
}
