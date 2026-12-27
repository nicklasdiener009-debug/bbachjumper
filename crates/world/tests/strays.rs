//! The strays that walk at night: they come for who is outside, light keeps them away, and they can be struck down.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND, TICKS_PER_SECOND};
use ff_combat::{maths, Field, POWER};

/// Ada and Bo of one team, in a night that has always been there, with one stray at most and nothing to wait for.
fn night(more: &[(&str, i64)]) -> (Game, PlayerId) {
    let mut c = easy_content(true);
    let ours = [
        ("stray_dark_permille", 0),
        ("stray_first_played_minutes", 0),
        ("stray_every_seconds", 1),
        ("stray_most_per_player", 1),
        ("stray_blocks_of_ten", 0),
    ];
    for (id, value) in ours.iter().chain(more) {
        assert!(c.balance.insert((*id).into(), *value).is_some(), "{id} is not in the balance files");
    }
    let mut g = Game::new(c);
    let bo = g.join("Bo", 0);
    (g, bo)
}

fn strays(g: &Game) -> Vec<(PlayerId, Pos)> {
    g.w.guards().filter(|(id, ..)| (STRAYS..BASE_GUARDS).contains(&id.0)).map(|(id, pos, _)| (id, pos)).collect()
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
    panic!("{what}: {:?} at {:?}", strays(g), g.pos());
}

/// The world goes on in the same way after it was saved and loaded here.
fn same_after_loading(g: &mut Game, steps: u32) {
    let mut again = loaded(&g.w, &g.w.sections()).unwrap();
    for _ in 0..steps {
        again.advance();
        g.w.advance();
    }
    assert_eq!(again.sections(), g.w.sections());
}

#[test]
fn one_comes_out_of_the_dark_and_strikes_down_who_stands_there() {
    let (mut g, _) = night(&[]);
    let (me, home) = (g.me, g.pos());
    let bag = g.w.players().get(me).unwrap().bag.clone();
    until(&mut g, 20, "none comes", |g| !strays(g).is_empty());
    assert!(flat(strays(&g)[0].1, home) >= 30_000.0);
    assert!(g.w.take_events().iter().any(|e| matches!(e, Event::Noticed { .. })));
    same_after_loading(&mut g, 300);
    let hurt = |g: &Game| g.w.fights().hurt(me).is_some();
    until(&mut g, 60, "it never strikes", |g| g.w.fights().fallen().next().is_some() || hurt(g));
    same_after_loading(&mut g, 120);
    until(&mut g, 120, "it never strikes anybody down", |g| g.w.fights().fallen().next().is_some());
    same_after_loading(&mut g, 60);
    until(&mut g, 60, "she never gets up", |g| !g.w.fights().has_fallen(me));
    assert_eq!(g.w.players().get(me).unwrap().bag, bag, "nothing is lost at home");
    g.assert_balanced();
}

#[test]
fn it_can_be_struck_down_and_leaves_something() {
    let (mut g, bo) = night(&[("stray_strike_every_steps", 600)]);
    until(&mut g, 20, "none comes", |g| !strays(g).is_empty());
    let first = strays(&g)[0].0;
    g.act(PlayerCommand::Draw {});
    let before = g.has("cog_wheel");
    for step in 0..180 * STEPS_PER_SECOND {
        if g.w.fights().has_fallen(first) {
            break;
        }
        // she faces it and strikes, over and over
        if let Some((_, at)) = strays(&g).into_iter().find(|(id, _)| *id == first) {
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
        }
        g.run(1);
        assert!(!g.w.fights().has_fallen(g.me), "it wins");
    }
    assert!(g.w.fights().has_fallen(first), "it still stands: {:?}", strays(&g));
    assert_eq!(g.has("cog_wheel"), before + 2, "it leaves something for her");
    same_after_loading(&mut g, 60);
    let _ = g.try_as(bo, stand());
    until(&mut g, 20, "it lies there for good", |g| !g.w.fights().has_fallen(first));
    assert!(strays(&g).iter().all(|(id, _)| *id != first));
    same_after_loading(&mut g, 60);
    g.assert_balanced();
}

#[test]
fn light_keeps_them_away() {
    let (mut g, _) = night(&[("stray_most_per_player", 3)]);
    g.conjure(&["iron_bar", "plank"]);
    let at = g.pos();
    let lamp = g.place("lamp_post", at.x + 2000, at.z, 0);
    let stands = g.w.building().solid(lamp).unwrap().low;
    let mut most = 0;
    for _ in 0..240 {
        g.run(STEPS_PER_SECOND as u32);
        most = most.max(strays(&g).len());
        for (id, pos) in strays(&g) {
            assert!(flat(pos, stands) > 13_000.0, "{id:?} came into the light: {pos:?}");
        }
    }
    assert!(most >= 2, "they come to its edge: {most}");
    let near = strays(&g).iter().filter(|(_, pos)| flat(*pos, stands) < 18_000.0).count();
    assert!(near > 0, "they wait at its edge: {:?}", strays(&g));
    assert!(g.w.fights().hurt(g.me).is_none());
}

#[test]
fn one_that_reaches_nobody_goes_after_a_while() {
    let (mut g, _) = night(&[("stray_stays_seconds", 30)]);
    g.conjure(&["iron_bar", "plank"]);
    let at = g.pos();
    g.place("lamp_post", at.x + 2000, at.z, 0);
    until(&mut g, 20, "none comes", |g| !strays(g).is_empty());
    let first = strays(&g)[0].0;
    until(&mut g, 31, "it stays", |g| strays(g).iter().all(|(id, _)| *id != first));
}

#[test]
fn none_by_day_nor_for_who_has_just_begun() {
    for more in [("stray_dark_permille", 900), ("stray_first_played_minutes", 90)] {
        let (mut g, _) = night(&[more]);
        g.run(120 * STEPS_PER_SECOND as u32);
        assert_eq!(strays(&g), [], "{more:?}");
    }
}

/// A square of traps of one kind around this place, 5 m to every side and without a gap.
fn ring_of(g: &mut Game, trap: &str, apart: i32) -> usize {
    let at = g.pos();
    let mut placed = 0;
    for n in (-5000..=5000).step_by(apart as usize) {
        for (x, z) in [(n, -5000), (n, 5000), (-5000, n), (5000, n)] {
            placed += usize::from(g.try_place(trap, at.x + x, at.z + z, 0).is_ok());
        }
    }
    placed
}

/// What is left of a stray's life, as the fights count it: a player has a thousand times the rules' number.
fn left(g: &Game, id: PlayerId) -> Option<i64> {
    g.w.fights().hurt(id).map(|h| h.life)
}

/// A blow of nobody against a stray: a trap.
fn sprung(events: &[Event]) -> Option<(PlayerId, u32)> {
    events.iter().find_map(|e| match e {
        Event::Struck { by: PlayerId(0), who, damage, .. } if who.0 >= STRAYS => Some((*who, *damage)),
        _ => None,
    })
}

/// Runs until a trap catches a stray.
fn until_sprung(g: &mut Game) -> (PlayerId, u32) {
    for _ in 0..60 * STEPS_PER_SECOND {
        g.w.advance();
        if let Some(caught) = sprung(&g.w.take_events()) {
            return caught;
        }
    }
    panic!("no trap goes off: {:?} at {:?}", strays(g), g.pos());
}

#[test]
fn a_spike_bed_wounds_a_stray_and_never_takes_the_last_of_it() {
    let (mut g, _) = night(&[("traps_per_site", 100), ("spike_wound_pct", 100), ("stray_blocks_of_ten", 0)]);
    (0..6).for_each(|_| g.conjure(&["plank", "nail", "iron_strap"]));
    assert!(ring_of(&mut g, "spike_bed", 2000) >= 16);
    let before = (g.has("cog_wheel"), g.has("iron_fitting"));
    let (id, damage) = until_sprung(&mut g);
    assert!(damage > 0);
    let worn = g.w.fights().rules().life * 600;
    assert!(left(&g, id).is_some_and(|life| life > 0 && life < worn), "{:?} of {worn}", left(&g, id));
    same_after_loading(&mut g, 120);
    for _ in 0..120 * STEPS_PER_SECOND {
        g.run(1);
        assert!(g.w.fights().fallen().all(|(who, _)| who.0 < STRAYS), "spikes alone strike none down");
    }
    assert_eq!((g.has("cog_wheel"), g.has("iron_fitting")), before, "nothing to farm");
    g.assert_balanced();
}

#[test]
fn a_snare_holds_a_stray_for_a_moment() {
    let (mut g, _) = night(&[("traps_per_site", 100)]);
    (0..6).for_each(|_| g.conjure(&["rope", "iron_strap"]));
    assert!(ring_of(&mut g, "snare", 1000) >= 32);
    let (id, damage) = until_sprung(&mut g);
    assert_eq!(damage, 0);
    let at = |g: &Game| strays(g).into_iter().find(|(who, _)| *who == id).unwrap().1;
    g.run(10);
    let caught = at(&g);
    same_after_loading(&mut g, 60);
    g.run(3 * STEPS_PER_SECOND as u32);
    assert!(flat(at(&g), caught) < 100.0, "held: {caught:?} {:?}", at(&g));
    g.run(4 * STEPS_PER_SECOND as u32);
    assert!(flat(at(&g), caught) > 1000.0, "let go after five seconds: {caught:?} {:?}", at(&g));
}

#[test]
fn a_clockwork_guard_keeps_strays_off_and_goes_back_to_its_post() {
    let (mut g, _) = night(&[("stray_every_seconds", 1)]);
    g.conjure(&["guard_body", "bronze_bar"]);
    let at = g.pos();
    let post = g.place("clockwork_guard", at.x + 2000, at.z, 0);
    let out = |g: &Game| g.w.guards().filter(|(id, ..)| id.0 >= BASE_GUARDS).count();
    let before = (g.has("cog_wheel"), g.has("iron_fitting"));
    assert_eq!(out(&g), 0);
    until(&mut g, 60, "it never steps off", |g| out(g) == 1);
    same_after_loading(&mut g, 120);
    until(&mut g, 120, "it never strikes the stray down", |g| g.w.fights().fallen().any(|(id, _)| id.0 >= STRAYS));
    assert!(!g.w.fights().has_fallen(g.me));
    assert_eq!((g.has("cog_wheel"), g.has("iron_fitting")), before, "what it strikes down leaves nothing");
    same_after_loading(&mut g, 60);
    assert!(g.w.building().solid(post).is_some());
    g.assert_balanced();
}

#[test]
fn it_is_back_at_its_post_and_whole_when_the_morning_has_come() {
    // Strays that stay only a moment, so there is a time without any.
    let (mut g, _) = night(&[("stray_stays_seconds", 45), ("stray_every_seconds", 60)]);
    g.conjure(&["guard_body", "bronze_bar"]);
    let at = g.pos();
    let post = g.place("clockwork_guard", at.x + 2000, at.z, 0);
    let out = |g: &Game| g.w.guards().filter(|(id, ..)| id.0 >= BASE_GUARDS).count();
    until(&mut g, 300, "it never steps off", |g| out(g) == 1);
    until(&mut g, 300, "it stays out", |g| out(g) == 0 && strays(g).is_empty());
    assert!(g.w.fights().hurt(PlayerId(BASE_GUARDS + post.0)).is_none());
    same_after_loading(&mut g, 120);
}

#[test]
fn a_guard_that_strays_have_wounded_starts_a_raid_whole() {
    let (mut g, bo) = night(&[
        ("stray_every_seconds", 1),
        // Wolves have their own tests, and would take turns with the stray here.
        ("wolf_every_seconds", 0),
        ("stray_life_pct", 100),
        ("stray_blocks_of_ten", 10),
        ("stray_strike_every_steps", 30),
        ("raid_first_stage", 1),
        ("raid_first_played_hours", 0),
        ("raid_sign_up_closes_seconds", 10),
        ("raid_opens_within_seconds", 5),
    ]);
    g.conjure(&["guard_body", "bronze_bar"]);
    let at = g.pos();
    let post = g.place("clockwork_guard", at.x + 2000, at.z, 0);
    let guard = PlayerId(BASE_GUARDS + post.0);
    until(&mut g, 600, "the stray never hurts it", |g| g.w.fights().hurt(guard).is_some());
    let team = g.w.players().get(g.me).unwrap().team;
    let server = |g: &mut Game, command| act(&mut g.w, &Command::Server { command }).unwrap();
    server(&mut g, ServerCommand::HourAhead { hour: 500_000, in_ticks: 20 * TICKS_PER_SECOND as u32 });
    for player in [g.me, bo] {
        g.try_as(player, PlayerCommand::SignUp { hour: 500_000 }).unwrap();
    }
    g.run(20 * STEPS_PER_SECOND as u32);
    assert!(g.w.fights().hurt(guard).is_some(), "still wounded when the hour begins");
    let opens = ServerCommand::RaidOpens { raid: 1, hour: 500_000, team, side: RaidSide::Raided {}, raiders: 2 };
    server(&mut g, opens);
    assert!(g.w.fights().hurt(guard).is_none());
}
