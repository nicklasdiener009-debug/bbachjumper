//! The raid hour between two servers: a lobby matches a team of each, a raider crosses over,
//! raids and comes home. Both servers are killed on the way, one while the raider is there. The
//! same over bad lines that break at any moment.

mod common;
#[path = "common/raw.rs"]
#[allow(dead_code)]
mod raw;
#[path = "common/worlds.rs"]
mod worlds;

use common::*;
use ff_api::*;
use ff_net::relay::{Profile, AWFUL, MOBILE};
use ff_protocol::{ClientMessage, LineState, ServerMessage};
use raw::{hello, Raw};
use std::sync::atomic::Ordering::Relaxed;
use worlds::{travellers, Worlds, HOUR};

fn pieces(s: &Stage) -> Vec<(ff_content::ItemId, u16)> {
    let world = &s.server().game().world;
    world.players().all().flat_map(|(id, _)| world.pieces(id)).map(|p| (p.item, p.left)).collect()
}

#[test]
fn a_raider_crosses_to_another_server_and_comes_home() {
    let mut w = Worlds::new("other-worlds");
    w.at[0].join("Ada", 0);
    w.at[1].join("Bea", 0);
    let (home, raided) = (w.world_of(0).unwrap(), w.world_of(1).unwrap());
    assert_ne!(home, raided);
    w.until("an hour to sign up for", |w| w.at.iter().all(|s| s.players[0].client.progress().raid.hour == HOUR));
    (0..2).for_each(|p| w.send(p, PlayerCommand::SignUp { hour: HOUR }));
    let conjure = w.at[0].players[0].conjuring("plank");
    w.send(0, conjure);
    w.until("a plank", |w| w.at[0].players[0].has("plank") > 0);
    let planks = w.at[0].players[0].has("plank");
    // She raids with an axe of her own.
    let conjure = w.at[0].players[0].conjuring("fine_axe");
    w.send(0, conjure);
    w.until("an axe", |w| w.at[0].players[0].has("fine_axe") > 0);
    w.send(0, PlayerCommand::Equip { gear: [1, 0, 0, 0].into() });
    let pieces = |s: &Stage| {
        let world = &s.server().game().world;
        world.players().all().flat_map(|(id, _)| world.pieces(id)).map(|p| (p.item, p.left)).collect::<Vec<_>>()
    };
    w.until("it is hers", |w| pieces(&w.at[0]).len() == 1);
    let own = pieces(&w.at[0]);

    w.until("a raid on the other world", |w| w.at[0].players[0].client.progress().raid.away != 0);
    let raid = w.at[0].players[0].client.progress().raid.away;
    w.send(0, PlayerCommand::Cross { raid });
    w.until("the raider over there", |w| w.playing_in(raided));
    assert_eq!(travellers(&w.at[0]), 1);
    assert_eq!(w.at[1].server().game().world.guests().here.len(), 1);
    assert_eq!(w.at[0].players[0].has("plank"), planks);

    assert_eq!(pieces(&w.at[1]), own);
    // Whoever knows the raider's name, but not the ticket, comes in at neither world.
    let forged = [("Ada", "visit:"), ("Ada", "visit:00000000000000000000000000000000"), ("Bea", "visit:1")];
    let mut strangers: Vec<(usize, Raw)> = vec![];
    for (at, (name, token)) in (0..2).flat_map(|at| forged.map(|f| (at, f))) {
        let mut eve = Raw::new(&mut w.at[at]);
        eve.say(&hello(name, 0, token));
        // Some only wait, and some talk.
        if token.len() < 20 {
            strangers.push((at, eve));
            continue;
        }
        eve.say(&ClientMessage::Ready { yes: true, map: ff_base::StateHash([1; 16]), wants: 0 });
        strangers.push((at, eve));
    }
    for _ in 0..60 * 10 {
        w.frame();
        strangers.iter_mut().for_each(|(_, e)| e.poll());
    }
    for (at, eve) in &strangers {
        assert!(eve.over, "a stranger still waits at world {at}");
        assert!(!eve.heard.iter().any(|m| matches!(m, ServerMessage::Welcome { .. })));
    }
    drop(strangers);
    assert!(w.playing_in(raided));
    // A visitor sets off to nowhere from here.
    w.at[0].players[0].client.ready(true);
    (0..30).for_each(|_| w.frame());
    assert_eq!((travellers(&w.at[0]), travellers(&w.at[1])), (1, 0));
    w.at[0].players[0].client.ready(false);

    // Both servers die and come back; the raider finds the way again.
    w.kill(1);
    w.kill(0);
    w.until("broken line", |w| !w.playing_in(raided));
    w.until("the raider back over there", |w| w.playing_in(raided));
    assert_eq!(w.at[0].players[0].has("plank"), planks);

    // Onto the raided land and off it again: home.
    let camp = w.at[0].players[0].client.me().pos;
    w.at[0].players[0].client.send(walk(-127, 0));
    w.until("on their land", |w| w.at[1].server().game().world.raids().visitors().count() == 1);
    w.at[0].players[0].client.send(walk(127, 0));
    w.until("home again", |w| w.playing_in(home) && travellers(&w.at[0]) == 0);
    assert!(w.at[0].players[0].client.me().pos.x < camp.x, "at home, not at their camp");
    assert_eq!(w.at[0].players[0].has("plank"), planks);
    w.until("nothing open", |w| {
        let guests = w.at[1].server().game().world.guests();
        guests.here.is_empty() && guests.leaving.is_empty()
    });
    // The axe is back, once, and nothing of it stayed over there.
    w.until("the axe at home", |w| pieces(&w.at[0]) == own);
    assert_eq!(pieces(&w.at[1]), []);
    // the host can still be saved and loaded: nothing of the guest is left in its fights
    w.kill(1);
    let lines: Vec<_> = w.lobby.1.book().lines().collect();
    assert_eq!(lines.len(), 1);
    assert!(matches!(lines[0].state, LineState::Closed { .. }), "{lines:?}");
    w.at.iter().for_each(|s| assert_eq!(s.server().game().world.imbalance(), []));
    drop(w.folder);
}

/// Frames of 7 ms: more than the 10 s after which a silent line is given up.
const LONG: u64 = 1600;

/// The raider's lines to both worlds break again and again, on the way there, over there and on the way home.
/// What she has comes home with her, once.
fn over_bad_lines(line: Profile, seed: u64) {
    let mut w = Worlds::new(&format!("other-lines-{}", line.name));
    let lines = w.over_lines(line, seed);
    let secret = w.at[0].server().invitation().split_once('#').unwrap().1.to_string();
    w.at[0].join_at(&format!("{}#{secret}", lines[0].address), "Ada", 0);
    w.at[1].join("Bea", 0);
    let (home, raided) = (w.world_of(0).unwrap(), w.world_of(1).unwrap());
    w.until("an hour to sign up for", |w| w.at.iter().all(|s| s.players[0].client.progress().raid.hour == HOUR));
    (0..2).for_each(|p| w.send(p, PlayerCommand::SignUp { hour: HOUR }));
    for id in ["plank", "fine_axe"] {
        let conjure = w.at[0].players[0].conjuring(id);
        w.send(0, conjure);
        w.until("it", |w| w.at[0].players[0].has(id) > 0);
    }
    let planks = w.at[0].players[0].has("plank");
    w.send(0, PlayerCommand::Equip { gear: [1, 0, 0, 0].into() });
    w.until("it is hers", |w| pieces(&w.at[0]).len() == 1);
    let own = pieces(&w.at[0]);
    w.until("a raid on the other world", |w| w.at[0].players[0].client.progress().raid.away != 0);
    let raid = w.at[0].players[0].client.progress().raid.away;
    w.send(0, PlayerCommand::Cross { raid });

    let mut rng = ff_base::Rng::new(seed, "cuts");
    let mut next = rng.below(60);
    let mut until = 0;
    let (mut there, mut on_land, mut cuts, mut lost) = (0, false, 0, 0);
    for n in 0.. {
        assert!(n < 60 * 280, "never home: {:?}", w.at[0].players[0].client.state());
        // Then the line stays, or the test would take minutes.
        if n == next && cuts < 8 {
            until = n + 20 + rng.below(420);
            next = until + 60 + rng.below(400);
            cuts += 1;
        }
        // Once so long that the line is given up while she is over there, and a new one brings her back.
        if there == 60 && until < n + LONG {
            (until, next, there) = (n + LONG, n + LONG + 60, 61);
        }
        let state = w.at[0].players[0].client.state();
        lost += u32::from(there > 0 && w.world_of(0) == Some(raided) && *state != ff_client_core::State::Playing);
        lines.iter().for_each(|l| l.switches.cut.store(n < until, Relaxed));
        on_land |= w.at[1].server().game().world.raids().visitors().count() == 1;
        if w.playing_in(raided) {
            there += 1;
            if n % 30 == 0 {
                w.at[0].players[0].client.send(walk(if on_land { 127 } else { -127 }, 0));
            }
        }
        if there > 0 && w.playing_in(home) && travellers(&w.at[0]) == 0 {
            break;
        }
        w.frame();
    }
    lines.iter().for_each(|l| l.switches.cut.store(false, Relaxed));
    println!(
        "{}: {cuts} cuts, {lost} frames without a line, {there} frames over there, on their land: {on_land}",
        line.name
    );
    assert!(cuts > 0 && lost > 0 && on_land);
    w.until("nothing open", |w| {
        let guests = w.at[1].server().game().world.guests();
        guests.here.is_empty() && guests.leaving.is_empty() && pieces(&w.at[0]) == own
    });
    w.until("her planks", |w| w.at[0].players[0].has("plank") >= planks);
    assert_eq!(w.at[0].players[0].has("plank"), planks);
    assert_eq!(pieces(&w.at[1]), []);
    w.at.iter().for_each(|s| assert_eq!(s.server().game().world.imbalance(), []));
}

#[test]
fn a_raider_comes_home_over_a_mobile_line_that_breaks() {
    over_bad_lines(MOBILE, 1);
}

#[test]
fn a_raider_comes_home_over_an_awful_line_that_breaks() {
    over_bad_lines(AWFUL, 2);
}

/// Ada only breaks a wall of Bea's and takes nothing. `stays`: until the raid is over, so that home hears of it when
/// its own raid is over too. Otherwise both servers die while she is there, and hers once more while the word is on
/// its way.
fn only_a_wall(name: &str, stays: bool) {
    let mut w = Worlds::with(
        name,
        &[
            ("raid_length_seconds", 100),
            ("raid_leave_counts_seconds", 5),
            ("raid_base_blows", 3),
            ("raid_ram_health_1", 400),
        ],
    );
    w.at[0].join("Ada", 0);
    w.at[1].join("Bea", 0);
    let (home, raided) = (w.world_of(0).unwrap(), w.world_of(1).unwrap());
    let bea = &mut w.at[1];
    bea.conjure(0, &["plank", "peg"]);
    let at = bea.players[0].client.me().pos;
    let id = bea.content.find_structure("timber_wall").unwrap();
    let (kind, pos) = (BuildKind::Structure { id }, at.plus(ff_base::Pos::new(3000, 0, 3000)));
    let wall = bea.build(0, PlayerCommand::Place { kind, pos, turn: QuarterTurn::default() });
    w.until("an hour to sign up for", |w| w.at.iter().all(|s| s.players[0].client.progress().raid.hour == HOUR));
    (0..2).for_each(|p| w.send(p, PlayerCommand::SignUp { hour: HOUR }));
    w.until("a raid on the other world", |w| w.at[0].players[0].client.progress().raid.away != 0);
    let raid = w.at[0].players[0].client.progress().raid.away;
    w.send(0, PlayerCommand::Cross { raid });
    w.until("the raider over there", |w| w.playing_in(raided));
    let walks = |w: &mut Worlds, right| {
        w.at[0].players[0].client.send(walk(right, 0));
    };
    walks(&mut w, -127);
    w.until("the wall", |w| w.at[0].players[0].client.me().pos.x < pos.x + 1000);
    walks(&mut w, 0);
    let broken = |w: &Worlds| w.at[1].server().game().world.raids().is_broken(wall);
    let mut blows = 0;
    while !broken(&w) || blows < 3 {
        assert!(!broken(&w), "too soft for this test: {blows} blows");
        w.send(0, PlayerCommand::Damage { structure: wall });
        blows += 1;
        (0..66).for_each(|_| w.frame());
    }
    if stays {
        w.until("the end over there", |w| !w.at[1].server().game().world.raids().is_running(ff_raids::RaidId(raid)));
    } else {
        w.kill(1);
        w.kill(0);
        w.until("the raider back over there", |w| w.playing_in(raided));
        walks(&mut w, 127);
        w.until("a trip to close", |w| !w.at[1].server().game().world.guests().leaving.is_empty());
        w.kill(0);
    }
    w.until("home again", |w| w.playing_in(home) && travellers(&w.at[0]) == 0);
    w.until("the end", |w| {
        let report = w.at[0].players[0].client.raid_report();
        report.is_some_and(|r| r.walls_there == 1) && !w.at[0].server().game().world.raids().is_raiding(TeamId(0))
    });
    // The whole bonus, not the 60% of somebody who only stood outside.
    let report = w.at[0].players[0].client.raid_report().unwrap();
    assert_eq!((report.bonus_pct, report.walls_broken, report.won.len()), (10, 0, 0));
    let lines: Vec<_> = w.lobby.1.book().lines().collect();
    let deeds = Deeds { attacked: true, fell: false, walls: 1 };
    assert!(
        matches!(&lines[..], [l] if matches!(l.state, LineState::Raided { deeds: d, .. } if d == deeds)),
        "{lines:?}"
    );
    // All of it is still so after another start of both.
    w.until("nothing open", |w| w.at[1].server().game().world.guests().leaving.is_empty());
    (0..120).for_each(|_| w.frame());
    (0..2).for_each(|at| w.kill(at));
    let world = &w.at[0].server().game().world;
    assert_eq!((world.raids().bonus_left(TeamId(0)).unwrap().0, world.walls_broken_there(TeamId(0))), (10, 1));
    w.at.iter().for_each(|s| assert_eq!(s.server().game().world.imbalance(), []));
}

#[test]
fn home_learns_that_a_raider_broke_a_wall_over_there() {
    only_a_wall("other-wall", false);
}

#[test]
fn home_learns_of_a_wall_when_the_raid_is_over_already() {
    only_a_wall("other-wall-late", true);
}
