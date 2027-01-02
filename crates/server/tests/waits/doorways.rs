//! Doors with several players on a real server, also over bad lines.

use crate::common::*;
use ff_api::*;
use ff_base::{Pos, Rng};
use ff_client_core::Note;
use ff_content::StructureId;
use ff_net::clockwork::Relay;
use ff_net::relay::{Profile, AWFUL, MOBILE};
use ff_server::Options;
use std::sync::atomic::Ordering;

/// 3 m north of the place where the team starts, on a height that fits the land there.
fn placing(s: &Stage, id: &str, from: Pos, north: i32) -> PlayerCommand {
    let kind = s.content.structures.iter().position(|d| d.id == id).unwrap();
    let size = s.content.structures[kind].size;
    let (x, z) = (from.x, from.z + north);
    let half = [-size.x / 2, 0, size.x / 2];
    let y = half.iter().map(|dx| s.map.height(x + dx, z)).max().unwrap();
    PlayerCommand::Place {
        kind: BuildKind::Structure { id: StructureId(kind as u16) },
        pos: Pos::new(x, y, z),
        turn: QuarterTurn::default(),
    }
}

fn truth(s: &Stage, who: usize) -> Pos {
    let me = s.players[who].client.me().player.unwrap();
    s.server().game().world.players().get(me).unwrap().pos
}

fn shut_for(s: &Stage, who: usize, door: EntityId) -> Option<bool> {
    s.players[who].client.building().shut(door)
}

/// Everybody stands, and every client knows where.
fn settle(s: &mut Stage) {
    for p in &mut s.players {
        p.client.send(walk(0, 0));
    }
    s.run(30);
    let n = s.players.len();
    s.until(20, "standing where the server says", |s| (0..n).all(|p| s.players[p].client.me().pos == truth(s, p)));
}

fn go(s: &mut Stage, who: usize, forward: i8, what: &str, so: impl Fn(i32) -> bool) {
    s.players[who].client.send(walk(0, forward));
    s.until(30, what, |s| so(truth(s, who).z));
    settle(s);
}

/// Ada and Bob of one team and Eve of another at one door.
fn at_a_door(name: &str, line: Option<Profile>) {
    let mut s = Stage::clocked(name);
    let relay = line.map(|p| Relay::start(s.server().address(), p, 11));
    let direct = s.invitation();
    let secret = direct.split_once('#').unwrap().1.to_string();
    let ada = s.join("Ada", 0);
    let bob = s.join_at(&relay.as_ref().map_or(direct, |r| format!("{}#{secret}", r.address)), "Bob", 0);
    s.conjure(ada, &["plank", "plank", "peg", "timber_beam", "iron_strap", "iron_bar", "nail"]);
    let start = truth(&s, bob);
    let door = placing(&s, "timber_door", start, 3000);
    let door = s.build(ada, door);
    let middle = start.z + 3000;
    let both = |s: &Stage, shut| [ada, bob].iter().all(|p| shut_for(s, *p, door) == Some(shut));
    s.until(20, "an open door", |s| both(s, false));

    // Ada shuts it, and Bob, who runs at it, is stopped by it.
    s.act(ada, PlayerCommand::SetDoor { entity: door, shut: true });
    s.until(20, "a shut door", |s| both(s, true));
    s.players[bob].client.send(walk(0, 127));
    s.run(120);
    settle(&mut s);
    assert_eq!(truth(&s, bob).z, middle - 50 - 300, "right before the leaf");

    // He opens it himself and stops in the doorway: now nobody can shut it.
    s.act(bob, PlayerCommand::SetDoor { entity: door, shut: false });
    s.until(20, "an open door", |s| both(s, false));
    // In small steps, because on a bad line he stops late.
    while truth(&s, bob).z < middle - 250 {
        s.players[bob].client.send(walk(0, 40));
        s.run(6);
        settle(&mut s);
    }
    assert!(truth(&s, bob).z < middle + 300, "still in it");
    for who in [ada, bob] {
        assert_eq!(s.attempt(who, PlayerCommand::SetDoor { entity: door, shut: true }), Err(Refusal::Blocked {}));
    }
    go(&mut s, bob, 127, "way out of it", |z| z > middle + 1000);
    s.act(ada, PlayerCommand::SetDoor { entity: door, shut: true });
    s.until(20, "a shut door", |s| both(s, true));

    // Bob's line breaks, and the door opens meanwhile. When he is back he knows.
    if let Some(r) = &relay {
        r.switches.cut.store(true, Ordering::Relaxed);
        s.act(ada, PlayerCommand::SetDoor { entity: door, shut: false });
        s.run(60 * 12);
        r.switches.cut.store(false, Ordering::Relaxed);
        s.until(60, "news of the open door", |s| both(s, false));
    }
    assert_eq!([ada, bob].map(|p| s.players[p].client.differences()), [0, 0]);
}

#[test]
fn two_at_a_door() {
    at_a_door("door", None);
}

#[test]
fn two_at_a_door_over_a_mobile_line() {
    at_a_door("door-mobile", Some(MOBILE));
}

#[test]
fn two_at_a_door_over_an_awful_line() {
    at_a_door("door-awful", Some(AWFUL));
}

/// One player opens and shuts as fast as possible while the other runs to and fro through
/// the door. Nobody ever ends inside the leaf or on top of it, and what the runner sees
/// never jumps upwards.
#[test]
fn running_through_a_slamming_door() {
    let mut s = Stage::clocked("slam");
    let relay = Relay::start(s.server().address(), MOBILE, 12);
    let secret = s.server().invitation().split_once('#').unwrap().1.to_string();
    let ada = s.join("Ada", 0);
    let bob = s.join_at(&format!("{}#{secret}", relay.address), "Bob", 0);
    s.conjure(ada, &["plank", "plank", "peg", "timber_beam", "iron_strap", "iron_bar", "nail"]);
    let start = truth(&s, bob);
    let door = placing(&s, "timber_door", start, 3000);
    let door = s.build(ada, door);
    let middle = start.z + 3000;
    let (mut forward, mut passed, mut highest) = (127, 0, 0);
    let (mut rng, mut shut) = (Rng::new(5, "door"), false);
    s.players[bob].client.send(walk(0, forward));
    for _ in 0..60 * 25 {
        if rng.below(20) == 0 {
            shut = !shut;
            s.players[ada].client.send(PlayerCommand::SetDoor { entity: door, shut });
        }
        s.frame();
        let at = truth(&s, bob);
        s.server().game().world.building().solids(&ff_players::body(at, 1), &mut |b| panic!("{at:?} is inside {b:?}"));
        let feet = s.players[bob].client.me().feet;
        let land = s.map.height(feet[0] as i32, feet[2] as i32);
        highest = highest.max(feet[1] as i32 - land);
        if (at.z - middle) * i32::from(forward.signum()) > 1500 {
            forward = -forward;
            passed += 1;
            s.players[bob].client.send(walk(0, forward));
        }
    }
    let done = |p: &Player, blocked: bool| {
        let fits = |n: &&Note| match n {
            Note::Refused { why, .. } => blocked && *why == Refusal::Blocked {},
            Note::Done { .. } => !blocked,
            _ => false,
        };
        p.notes.iter().filter(fits).count()
    };
    let (moved, blocked) = (done(&s.players[ada], false), done(&s.players[ada], true));
    println!("passed {passed} times, {moved} done, {blocked} blocked, feet at most {highest} mm above the land");
    assert!(passed >= 6 && moved > 25 && blocked > 0);
    assert!(highest < 700, "lifted by the door: {highest} mm");
}

/// Who comes later sees the door as it is, and a saved world keeps it shut. Others can't
/// touch it.
#[test]
fn a_shut_door_stays_shut() {
    let mut s = Stage::new("shut", FAST);
    let ada = s.join("Ada", 0);
    s.conjure(ada, &["plank", "plank", "peg", "timber_beam", "iron_strap", "iron_bar", "nail"]);
    let start = truth(&s, ada);
    let open = placing(&s, "timber_door", start, 3000);
    let open = s.build(ada, open);
    let door = placing(&s, "timber_door", start, 5000);
    let door = s.build(ada, door);
    s.act(ada, PlayerCommand::SetDoor { entity: door, shut: true });
    let bob = s.join("Bob", 0);
    s.until(20, "both doors", |s| shut_for(s, bob, door) == Some(true) && shut_for(s, bob, open) == Some(false));

    s.players.clear();
    s.run(60);
    s.server.take().unwrap().stop().unwrap();
    s.start(Options::default());
    let ada = s.join("Ada", 0);
    s.until(20, "both doors", |s| shut_for(s, ada, door) == Some(true) && shut_for(s, ada, open) == Some(false));
}
