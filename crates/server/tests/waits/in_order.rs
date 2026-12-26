//! Who walks to something and uses it at once is there for the server, too, although
//! movements travel apart from commands and get lost.

use crate::common::*;
use ff_api::*;
use ff_client_core::State;
use ff_net::clockwork::Relay;
use ff_net::relay::{Profile, AWFUL, HOME, MOBILE};
use std::sync::atomic::Ordering;

/// How far hands reach, less what a correction of the own body may still move it.
const NEAR_MM: u64 = 5700;

fn far(s: &Stage, who: usize, chest: EntityId) -> u64 {
    let client = &s.players[who].client;
    client.building().distance(client.content(), chest, client.me().pos).unwrap()
}

fn two(name: &str, line: Profile) -> (Stage, [Relay; 2], [usize; 2]) {
    let mut s = Stage::clocked(name);
    let relays = [5, 6].map(|seed| Relay::start(s.server().address(), line, seed));
    let direct = s.server().invitation();
    let secret = direct.split_once('#').unwrap().1;
    let at = |n: usize| format!("{}#{secret}", relays[n].address);
    let all = [s.join_at(&at(0), "Ada", 0), s.join_at(&at(1), "Bob", 0)];
    (s, relays, all)
}

fn send(s: &mut Stage, all: [usize; 2], command: PlayerCommand) {
    for who in all {
        s.players[who].client.send(command.clone());
    }
}

/// Ada and Bob walk to a chest, again and again. The way is long enough that a movement
/// lost at its beginning has been corrected at its end. In the very frame in which it is
/// near enough, each puts something in, without stopping. At most `refused` of the twelve
/// may be too far away.
fn walk_and_use(name: &str, line: Profile, refused: usize) {
    let (mut s, relays, [ada, bob]) = two(name, line);
    for who in [ada, bob] {
        s.conjure(who, &["plank", "peg"]);
    }
    let at = s.players[ada].client.me().pos;
    let chest = s.players[ada].placing("chest", at.x + 8000, at.z);
    let chest = s.build(ada, chest);
    s.until(20, "chest", |s| [ada, bob].iter().all(|p| s.players[*p].client.building().get(chest).is_some()));

    let mut puts = vec![];
    for round in 0..6 {
        if round == 3 {
            // From here on Bob's movements are counted from 1 again.
            relays[1].switches.cut.store(true, Ordering::Relaxed);
            s.until(40, "broken line", |s| *s.players[bob].client.state() == State::Connecting);
            relays[1].switches.cut.store(false, Ordering::Relaxed);
            s.until(40, "good line", |s| *s.players[bob].client.state() == State::Playing);
        }
        send(&mut s, [ada, bob], walk(-127, 0));
        s.until(20, "way back", |s| [ada, bob].iter().all(|p| far(s, *p, chest) > 14_000));
        // Both stand still for long enough that the server knows it.
        send(&mut s, [ada, bob], walk(0, 0));
        s.run(40);
        let mut wishes = [None; 2];
        send(&mut s, [ada, bob], walk(127, 0));
        while wishes.contains(&None) {
            s.frame();
            for who in [ada, bob] {
                if wishes[who].is_none() && far(&s, who, chest) <= NEAR_MM {
                    let put = s.players[who].put(chest, "peg", 1);
                    wishes[who] = Some(s.players[who].client.send(put));
                }
            }
        }
        send(&mut s, [ada, bob], walk(0, 0));
        s.until(40, "answers", |s| [ada, bob].iter().all(|p| s.players[*p].answer(wishes[*p].unwrap()).is_some()));
        puts.extend([ada, bob].map(|p| s.players[p].answer(wishes[p].unwrap()).unwrap()));
    }
    let wrong: Vec<_> = puts.iter().filter_map(|p| p.as_ref().err()).collect();
    assert!(wrong.len() <= refused && wrong.iter().all(|w| **w == Refusal::TooFar {}), "{puts:?}");
}

#[test]
fn over_a_home_line() {
    walk_and_use("order-home", HOME, 0);
}

#[test]
fn over_a_mobile_line() {
    walk_and_use("order-mobile", MOBILE, 0);
}

/// Here movements come so late that the server skips some, and the body is really farther
/// back than its player sees. That refuses about one wish in fifty. Without waiting for the
/// movement it is every second one.
#[test]
fn over_an_awful_line() {
    walk_and_use("order-awful", AWFUL, 2);
}

/// Gathering is only possible for whoever stands still.
#[test]
fn stop_and_gather_at_once() {
    let (mut s, _relays, all) = two("order-gather", MOBILE);
    let start = s.players[0].client.me().pos;
    let ore = |s: &Stage| {
        let solid =
            |r| s.content.resource(r).is_some_and(|r| s.content.item(r.item).unwrap().form == ff_content::Form::Solid);
        let land = s.players[0].client.land().clone();
        let all =
            land.surface_deposits().filter(|(_, d)| solid(d.resource)).map(|(id, d)| (id, d.pos)).collect::<Vec<_>>();
        all.into_iter().min_by_key(|(_, p)| p.distance2(start)).unwrap()
    };
    let (deposit, at) = ore(&s);
    for _ in 0..8 {
        for who in all {
            let here = s.players[who].client.me().pos;
            let to = |from: i32, to: i32| (to - from).clamp(-127, 127) as i8;
            // Straight to it, or past it and back again.
            let (x, z) = (to(here.x, at.x), to(here.z, at.z));
            s.players[who].client.send(walk(x, z));
        }
        s.run(20);
        s.until(60, "way", |s| all.iter().all(|p| s.players[*p].client.me().pos.within(at, 5500)));
        let tickets = all.map(|who| {
            s.players[who].client.send(walk(0, 0));
            let ticket = s.players[who].client.send(PlayerCommand::Mine { deposit });
            // A fast screen: the wish leaves before the next step is due.
            s.players[who].client.update(1);
            ticket
        });
        // And then the screen hangs for a moment.
        for _ in 0..15 {
            s.server.as_mut().unwrap().step().unwrap();
            s.wait();
        }
        s.until(10, "answers", |s| all.iter().all(|p| s.players[*p].answer(tickets[*p]).is_some()));
        assert_eq!(all.map(|p| s.players[p].answer(tickets[p]).unwrap()), [Ok(()), Ok(())]);
    }
}
