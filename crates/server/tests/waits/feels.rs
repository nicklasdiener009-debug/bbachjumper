//! Two engines in one fight, through the C interface: keys that are pressed for a single frame, and a moment too
//! early, reach the other player.
#![allow(unsafe_code)] // the C interface

use crate::common::*;
use ff_client_core::c::*;
use ff_net::clockwork::Relay;
use ff_net::relay::{Profile, AWFUL, HOME, MOBILE};

const DRAW: u32 = 36;
const FIGHT: u32 = 38;
const STRIKES: u32 = 2;
const RECOVERS: u32 = 3;

struct Engine(*mut FfClient);

impl Drop for Engine {
    fn drop(&mut self) {
        // SAFETY: opened once, closed here.
        unsafe { ff_close(self.0) }
    }
}

impl Engine {
    fn send(&self, wish: FfWish) {
        // SAFETY: open, and the wish lives until the call is over.
        unsafe { ff_send(self.0, &FfWish { size: size_of::<FfWish>() as u32, ..wish }) };
    }

    fn fights(&self) -> (Vec<FfSword>, Vec<FfBlow>) {
        // SAFETY: open; what the frame points to holds until the next update, and is copied before.
        unsafe {
            let f = &*(*ff_frame(self.0)).fights;
            let swords = (0..f.sword_count).map(|n| *f.swords.add(n)).collect();
            (swords, (0..f.blow_count).map(|n| *f.blows.add(n)).collect())
        }
    }
}

fn frame(s: &mut Stage, engines: &[Engine]) {
    for e in engines {
        // SAFETY: open.
        unsafe { ff_update(e.0, STEP_US) };
    }
    s.frame();
}

#[test]
fn a_tap_that_comes_too_early_still_strikes_the_other() {
    let mut s = Stage::clocked("feels").with_its_own_day();
    let engines = [("Ada", 0), ("Bob", 2)].map(|(name, team)| {
        let address = s.invitation();
        let client = s.client(&address, name, team);
        Engine(Box::into_raw(Box::new(FfClient::running(client))))
    });
    for _ in 0..120 {
        frame(&mut s, &engines);
    }
    // SAFETY: all zero is a wish of nothing.
    let nothing = || unsafe { std::mem::zeroed::<FfWish>() };
    engines.iter().for_each(|e| e.send(FfWish { what: DRAW, ..nothing() }));

    // Ada goes to a sword's length from Bob, taps for one frame, and again for one frame while her arm is not free yet.
    let (mut taps, mut strikes, mut blows, mut was) = (vec![], [0; 2], 0, [0; 2]);
    for n in 0..900 {
        let (swords, _) = engines[0].fights();
        if let [own, other] = swords[..] {
            let (east, north) = (other.feet.x - own.feet.x, other.feet.z - own.feet.z);
            let turn = (east.atan2(north) / std::f64::consts::TAU * 65_536.0).round() as i32 as u16;
            let gap = east.hypot(north);
            let near = (1.0..1.4).contains(&gap);
            let nearly = own.doing == RECOVERS && own.since > 0.15;
            let tap = near && (taps.is_empty() && own.doing == 0 || taps.len() == 1 && nearly);
            if tap {
                taps.push((n, own.doing));
            }
            engines[0].send(FfWish {
                what: FIGHT,
                forward: if near { 0 } else { (gap - 1.2).signum() as i32 * 90 },
                turn: turn.into(),
                yaw: 60.0,
                pitch: 40.0,
                buttons: tap.into(),
                ..nothing()
            });
        }
        frame(&mut s, &engines);
        // Counted where Bob sees it.
        let (swords, met) = engines[1].fights();
        blows += met.iter().filter(|b| b.what == 1).count();
        for sword in &swords {
            let who = usize::from(sword.own == 1);
            let strike = sword.doing == STRIKES;
            strikes[who] += usize::from(strike && was[who] != STRIKES);
            was[who] = sword.doing;
        }
    }
    println!("taps {taps:?}, strikes {strikes:?}, blows {blows}");
    assert_eq!((taps.len(), strikes, blows), (2, [2, 0], 2));
}

/// What two who fight feel over a line, and what the server says of it.
#[derive(Default, Debug)]
struct Felt {
    /// Blows between the two that the server told, and those that were shown when they landed.
    told: u32,
    felt: u32,
    /// The same of blows that the one took who feels them.
    told_me: u32,
    felt_me: u32,
    /// All that was shown early, and how many frames before the word on it.
    touches: u32,
    early: Vec<u32>,
}

fn fencers(name: &str, line: Profile, seed: u64) -> Felt {
    let mut s = Stage::clocked(name).with_its_own_day();
    let relay = Relay::start(s.server().address(), line, seed);
    let whole = s.invitation();
    let (_, secret) = whole.split_once('#').unwrap();
    let far = format!("{}#{secret}", relay.address);
    let engines = [("Ada", 0, whole.clone()), ("Bob", 2, far)].map(|(name, team, address)| {
        let client = s.client(&address, name, team);
        Engine(Box::into_raw(Box::new(FfClient::running(client))))
    });
    for _ in 0..180 {
        frame(&mut s, &engines);
    }
    // SAFETY: all zero is a wish of nothing.
    let nothing = || unsafe { std::mem::zeroed::<FfWish>() };
    engines.iter().for_each(|e| e.send(FfWish { what: DRAW, ..nothing() }));
    let (mut all, mut open) = (Felt::default(), [vec![], vec![]]);
    for n in 0..40 * 60_u32 {
        for (me, e) in engines.iter().enumerate() {
            let (swords, blows) = e.fights();
            let [own, other] = swords[..] else { continue };
            for b in blows {
                match b.what {
                    12 => {
                        all.touches += 1;
                        open[me].push((n, b.by, b.who));
                    }
                    1..=3 => {
                        let on_me = b.who == own.player;
                        all.told += 1;
                        all.felt += b.felt;
                        all.told_me += u32::from(on_me);
                        all.felt_me += if on_me { b.felt } else { 0 };
                        if let Some(i) = open[me].iter().position(|o| (o.1, o.2) == (b.by, b.who)) {
                            all.early.push(n - open[me].remove(i).0);
                        }
                    }
                    _ => {}
                }
            }
            open[me].retain(|o| o.0 + 90 > n);
            let (east, north) = (other.feet.x - own.feet.x, other.feet.z - own.feet.z);
            let turn = (east.atan2(north) / std::f64::consts::TAU * 65_536.0).round() as i32 as u16;
            let gap = east.hypot(north);
            // both strike in turn from a side that changes; every other time the guard is where the strike comes from
            let beat = (n + 75 * me as u32) % 150;
            let left = if (n / 150) % 2 == 0 { -1.0 } else { 1.0 };
            let (buttons, side) = match beat {
                0..6 => (1, left),
                60..140 => (2, if (n / 300) % 2 == 0 { -other.side.signum() } else { left }),
                _ => (0, left),
            };
            e.send(FfWish {
                what: FIGHT,
                forward: if (1.0..1.4).contains(&gap) { 0 } else { (gap - 1.2).signum() as i32 * 90 },
                turn: turn.into(),
                yaw: 60.0 * side,
                pitch: 40.0,
                buttons,
                ..nothing()
            });
        }
        frame(&mut s, &engines);
    }
    all.early.sort_unstable();
    println!("{name}: {all:?}");
    all
}

/// Nearly every blow is felt long before the word on it, and what is felt was nearly always a blow.
fn felt_at_once(all: &Felt) {
    assert!(all.told >= 20 && all.felt * 10 >= all.told * 8, "{all:?}");
    assert!(all.felt_me * 10 >= all.told_me * 9, "{all:?}");
    assert!(all.early.len() as u32 * 10 >= all.touches * 8, "{all:?}");
    assert!(all.early[all.early.len() / 2] >= 10, "{all:?}");
}

#[test]
fn a_blow_is_felt_when_it_lands_at_home() {
    felt_at_once(&fencers("felt-home", HOME, 5));
}

#[test]
fn a_blow_is_felt_when_it_lands_on_the_road() {
    felt_at_once(&fencers("felt-mobile", MOBILE, 5));
}

/// There the two see each other too late to agree on much, but each blow still counts once.
#[test]
fn a_blow_is_felt_once_on_an_awful_line() {
    let all = fencers("felt-awful", AWFUL, 5);
    assert!(all.told >= 20 && all.felt <= all.touches && all.felt * 3 >= all.told, "{all:?}");
}
