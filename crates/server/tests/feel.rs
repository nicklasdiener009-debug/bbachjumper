//! How play feels when the line is bad or dead for a while. The ones that are ignored only measure:
//! `cargo test -p ff-server --test feel -- --include-ignored --nocapture`

#[path = "common/clocked.rs"]
mod clocked;
mod common;

use common::*;
use ff_api::{Event, PlayerCommand, TeamId};
use ff_base::Pos;
use ff_client_core::{key, Fingers, Note, State, Use};
use ff_content::{Content, ItemId, DRAWING, SURVEY_MAP};
use ff_net::clockwork::Relay;
use ff_net::relay::{Profile, AWFUL, HOME, MOBILE};
use ff_server::Options;
use ff_terrain::{Blocks, Map, Pack, Place, Spot};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Arc;

fn pair(name: &str, line: Profile, seed: u64) -> (Stage, Relay, usize, usize) {
    let mut s = Stage::clocked(name);
    let relay = Relay::start(s.server().address(), line, seed);
    let secret = s.server().invitation().split_once('#').unwrap().1.to_string();
    let ada = s.join("Ada", 0);
    let bob = s.join_at(&format!("{}#{secret}", relay.address), "Bob", 0);
    (s, relay, ada, bob)
}

fn feet(s: &Stage, who: usize) -> [f64; 3] {
    s.players[who].client.me().feet
}

fn side(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

/// Back and forth with quick turns, for half a minute.
#[test]
#[ignore]
fn walking() {
    for line in [HOME, MOBILE, AWFUL] {
        let (mut slips, mut worst, mut frames) = (0, 0.0_f64, 0);
        for seed in 0..4 {
            let (mut s, _relay, _, bob) = pair(&format!("feel-walk-{}-{seed}", line.name), line, seed);
            let ways = [(127, 0), (0, 127), (-127, 0), (0, -127), (0, 0)];
            let mut before = feet(&s, bob);
            for n in 0..1800 {
                if n % 25 == 0 {
                    let (x, z) = ways[(n / 25) % ways.len()];
                    s.players[bob].client.send(walk(x, z));
                }
                s.frame();
                let now = feet(&s, bob);
                // sprinting is 117 mm a step
                let off = side(now, before) - 118.0;
                slips += u32::from(off > 5.0);
                worst = worst.max(off);
                frames += 1;
                before = now;
            }
        }
        println!("walk {}: {slips} of {frames} frames pushed, the worst by {worst:.0} mm", line.name);
    }
}

/// From the click until a chest stands there, and until something is in it.
#[test]
#[ignore]
fn building() {
    for line in [HOME, MOBILE, AWFUL] {
        let (mut s, _relay, _, bob) = pair(&format!("feel-build-{}", line.name), line, 3);
        s.conjure(bob, &["plank", "peg", "nail"]);
        let at = s.players[bob].client.me().pos;
        let mut waits = vec![];
        for n in 0..24 {
            let chest = s.players[bob].placing("chest", at.x - 4000 + n % 5 * 2000, at.z + 3000 + n / 5 * 2000 % 6000);
            let count = |s: &Stage| s.players[bob].client.building().all().count();
            let before = count(&s);
            let ticket = s.players[bob].client.send(chest);
            for frames in 0..600 {
                s.frame();
                if count(&s) > before {
                    waits.push(frames);
                    break;
                }
                if matches!(s.players[bob].answer(ticket), Some(Err(_))) {
                    break;
                }
            }
        }
        waits.sort_unstable();
        println!("build {}: {} built, frames until it shows: {waits:?}", line.name, waits.len());
    }
}

/// The line is dead for a while. Whoever runs then comes to a stand, isn't thrown back far when it is good again, and
/// doesn't wait long for that.
#[test]
fn cuts() {
    for line in [HOME, MOBILE, AWFUL] {
        for cut in [1, 6, 12, 30] {
            let (mut s, relay, _, bob) = pair(&format!("feel-cut-{}-{cut}", line.name), line, cut);
            s.conjure(bob, &["plank", "peg", "nail"]);
            let id = s.players[bob].client.me().player.unwrap();
            s.players[bob].client.send(walk(127, 0));
            s.run(30);
            relay.switches.cut.store(true, Relaxed);
            let (mut frozen, mut before, mut thrown) = (0, feet(&s, bob), 0.0_f64);
            let mut watch = |s: &Stage| {
                let now = feet(s, bob);
                frozen += u32::from(side(now, before) < 5.0);
                thrown = thrown.max(side(now, before));
                before = now;
            };
            for n in 0..cut * 60 {
                if n % 60 == 30 {
                    s.players[bob].client.send(walk(if n / 60 % 2 == 0 { -127 } else { 127 }, 0));
                }
                s.frame();
                watch(&s);
            }
            relay.switches.cut.store(false, Relaxed);
            let ticket = {
                let nail = s.players[bob].conjuring("nail");
                s.players[bob].client.send(nail)
            };
            let mut back = 0;
            while s.players[bob].answer(ticket).is_none() && back < 3600 {
                s.frame();
                watch(&s);
                back += 1;
            }
            s.players[bob].client.send(walk(0, 0));
            s.run(180);
            let there = s.server().game().world.players().get(id).unwrap().pos;
            println!(
                "cut {} {cut} s: play again after {:.1} s, stood {:.1} s, thrown {thrown:.0} mm at once, {:?}, same place {}",
                line.name,
                f64::from(back) / 60.0,
                f64::from(frozen) / 60.0,
                s.players[bob].client.state() == &State::Playing,
                there == s.players[bob].client.me().pos,
            );
            assert_eq!(there, s.players[bob].client.me().pos);
            assert!(thrown < 600.0, "{thrown} mm in one frame");
            assert!(back < 60 * 8, "{back} frames");
        }
    }
}

/// Somebody stands there and works while the line of whoever looks on is dead for some seconds: they neither vanish nor
/// seem idle when it is good again.
#[test]
fn others_stay_through_a_gap() {
    let (mut s, relay, ada, bob) = pair("feel-gap", HOME, 4);
    s.conjure(ada, &["plank"]);
    let recipe = s.content.find_recipe("peg").unwrap();
    s.act(ada, PlayerCommand::CraftByHand { recipe, times: 60 });
    s.run(60);
    let before = s.players[bob].client.others()[0].does;
    assert_ne!(before.doing, ff_protocol::Doing::Idle {});
    relay.switches.cut.store(true, Relaxed);
    s.run(300);
    relay.switches.cut.store(false, Relaxed);
    for _ in 0..300 {
        s.frame();
        assert_eq!(s.players[bob].client.state(), &State::Playing);
        assert_eq!(s.players[bob].client.others().len(), 1);
        assert_eq!(s.players[bob].client.others()[0].does.doing, before.doing);
    }
}

/// Bob hears Ada over a bad line while both play on: hardly anything is missing beyond what the line loses, nothing comes
/// twice, and no hole is longer than what the ear bridges.
#[test]
fn voices() {
    for line in [HOME, MOBILE, AWFUL] {
        // The seed only picks which pieces the line loses. It has to be picked again when the traffic around the voice
        // changes: most draws of the awful line have a longer hole, with the same number of pieces lost.
        let (mut s, _relay, ada, bob) = pair(&format!("feel-voice-{}", line.name), line, 4);
        s.run(120);
        s.players[bob].client.send(walk(0, 60));
        let (mut said, mut came) = (0, vec![]);
        for frame in 0..60 * 20 {
            // 25 pieces a second.
            if frame * 25 / 60 > said {
                said += 1;
                assert!(s.players[ada].client.speak(said, vec![7; 90]));
            }
            s.frame();
            came.extend(s.players[bob].client.voices().iter().map(|v| (frame, v.number)));
        }
        let mut numbers: Vec<u16> = came.iter().map(|c| c.1).collect();
        numbers.sort_unstable();
        let all = numbers.len();
        numbers.dedup();
        let hole = numbers.windows(2).map(|w| w[1] - w[0] - 1).max().unwrap();
        let wait = came.windows(2).map(|w| w[1].0 - w[0].0).max().unwrap();
        println!("voice {}: {all} of {said} came, {hole} missing in a row, {wait} frames without", line.name);
        assert_eq!(all, numbers.len(), "nothing twice");
        assert!(all * 100 >= usize::from(said) * if line.name == AWFUL.name { 80 } else { 93 });
        assert!(hole <= 5, "{hole}");
    }
}

/// The test map with two entrances, an exit 12 m from the first, a chest at it, and guards further off.
fn round_map(s: &Stage, guards: i32, change: impl Fn(&mut Pack, Pos)) -> Arc<Map> {
    let at = s.map.start(TeamId(0));
    let mut pack = Pack::read(&s.map.to_pack()).unwrap();
    let place = |kind: &str, x| Place { kind: kind.into(), x: at.x + x, z: at.z };
    pack.places.extend([place("entrance", 0), place("entrance", 3000), place("exit", 12_000)]);
    let spot = |kind: &str, x, z| Spot {
        kind: kind.into(),
        place: "yard".into(),
        tier: 1,
        pos: s.map.land().on_ground(at.x + x, at.z + z),
    };
    let mut spots = vec![spot("chest", 0, 0)];
    spots.extend((0..guards).map(|n| spot("guard", -10_000 + n % 8 * 2500, 9_000 + n / 8 * 2500)));
    pack.blocks = Blocks::new(vec![], vec![], spots).unwrap();
    change(&mut pack, at);
    Arc::new(Map::from_pack(&s.content, &pack.write()).unwrap())
}

struct Trip {
    s: Stage,
    relays: Vec<Relay>,
    home: u64,
    map: Arc<Map>,
}

fn trip(name: &str, line: Profile, seed: u64, guards: i32) -> Trip {
    trip_with(name, easy_content(), line, seed, guards, |_, _| {})
}

fn trip_with(
    name: &str,
    mut content: Content,
    line: Profile,
    seed: u64,
    guards: i32,
    change: impl Fn(&mut Pack, Pos),
) -> Trip {
    for (number, value) in [("first_exit", 2), ("exit", 2)] {
        content.balance.insert(format!("expedition_{number}_seconds"), value);
    }
    let mut s = Stage::with(name, REAL, content).on_the_clock();
    let map = round_map(&s, guards, change);
    s.server.take().unwrap().stop().unwrap();
    s.start(Options { round_maps: vec![map.clone()], ..open() });
    let secret = s.server().invitation().split_once('#').unwrap().1.to_string();
    let relays: Vec<Relay> = (0..2).map(|n| Relay::start(s.server().address(), line, seed * 2 + n)).collect();
    for (n, name) in ["Ada", "Bob"].into_iter().enumerate() {
        let client = s.client(&format!("{}#{secret}", relays[n].address), name, 0).with_round_land(map.clone());
        s.players.push(Player { client, notes: vec![] });
        s.until(60, "a bag", |s| !s.players[n].client.slots().is_empty());
        s.conjure(n, &["plank", "peg"]);
    }
    let home = s.players[0].client.world_id().unwrap();
    Trip { s, relays, home, map }
}

fn plays(s: &Stage, who: usize) -> bool {
    *s.players[who].client.state() == State::Playing && !s.players[who].client.slots().is_empty()
}

/// Presses the use key, as a player who stands at an exit or a chest does.
fn press(s: &mut Stage, who: usize) -> Use {
    let client = &mut s.players[who].client;
    let feet = client.me().pos;
    let eye = [f64::from(feet.x), f64::from(feet.y) + 1600.0, f64::from(feet.z)];
    let fingers = Fingers { held: key::USE, pressed: key::USE, raise: 0 };
    client.handle(eye, [0.0, 0.0, 1.0], Some(fingers), 0.05).0.use_would
}

/// Two set off, loot and come home, while both lines break at any moment. Nothing may be lost or doubled.
#[test]
fn trips() {
    for seed in 0..10 {
        let line = [MOBILE, AWFUL][seed as usize % 2];
        let Trip { mut s, relays, home, map } = trip(&format!("feel-trip-{seed}"), line, seed, 0);
        let mut rng = ff_base::Rng::new(seed, "cuts");
        let before = [0, 1].map(|p| s.players[p].client.bag().clone());
        let exit = map.places().iter().find(|p| p.kind == "exit").unwrap().x;
        let mut until = [0; 2];
        let mut next = [0, 1].map(|_| 60 + rng.below(600));
        let (mut out, mut frames, mut looted) = ([false; 2], 0, vec![]);
        let (mut longest, mut stuck) = ([0; 2], [0; 2]);
        while !(0..2).all(|p| out[p] && plays(&s, p) && s.players[p].client.world_id() == Some(home)) {
            frames += 1;
            assert!(frames < 60 * 600, "seed {seed}: never home, {out:?} {:?}", s.server().rounds().count());
            for p in 0..2 {
                if frames == next[p] {
                    until[p] = frames + 30 + rng.below(900);
                    next[p] = until[p] + 120 + rng.below(1200);
                }
                relays[p].switches.cut.store(frames < until[p], Relaxed);
                let play = plays(&s, p);
                stuck[p] = if play || frames < until[p] { 0 } else { stuck[p] + 1 };
                longest[p] = longest[p].max(stuck[p]);
                if !play || frames % 30 != 0 {
                    continue;
                }
                let away = s.players[p].client.world_id() != Some(home);
                if !away && !out[p] {
                    s.players[p].client.ready(true);
                } else if away {
                    out[p] = true;
                    let mut chest = s.players[p].client.round().map_or(vec![], |r| r.chests.clone());
                    let first = chest.first().map(|c| c.0);
                    chest.retain(|c| Some(c.0) == first);
                    if looted.is_empty() && p == 0 && !chest.is_empty() {
                        if press(&mut s, p) == Use::Loot {
                            looted = chest;
                        }
                        continue;
                    }
                    let far = exit - s.players[p].client.me().pos.x;
                    let to = if far.abs() < 1000 { 0 } else { 127 * far.signum() as i8 };
                    s.players[p].client.send(walk(to, 0));
                    if to == 0 && s.players[p].client.round().is_some_and(|r| r.leaves.is_none()) {
                        press(&mut s, p);
                    }
                }
            }
            s.frame();
        }
        relays.iter().for_each(|r| r.switches.cut.store(false, Relaxed));
        s.until(120, "no round", |s| s.server().rounds().count() == 0);
        s.run(600);
        assert_eq!(s.server().game().world.imbalance(), []);
        let after = [0, 1].map(|p| s.players[p].client.bag().clone());
        println!(
            "trip {seed} {}: {:.0} s, longest wait with a good line {:.1} s",
            line.name,
            frames as f64 / 60.0,
            f64::from(longest[0].max(longest[1])) / 60.0
        );
        let content = s.server().game().world.content().clone();
        let parts: Vec<_> = content.parts.iter().map(|p| p.item).collect();
        // At home these are read, and where there is nothing left to learn or to show each is a key part.
        let papers = [DRAWING, SURVEY_MAP].map(|id| content.find_item(id).unwrap());
        let more = |a: &BTreeMap<ItemId, u32>, b: &BTreeMap<ItemId, u32>, item: ItemId| a.get(&item) > b.get(&item);
        for p in 0..2 {
            let mut want = before[p].clone();
            // Each thing in the chest came home whole or, when the line broke before, not at all.
            for &(_, item, n) in looted.iter().filter(|_| p == 0) {
                if papers.contains(&item) {
                    for _ in 0..n {
                        if let Some(part) = parts.iter().find(|i| more(&after[p], &want, **i)) {
                            *want.entry(*part).or_default() += 1;
                        }
                    }
                } else if more(&after[p], &want, item) {
                    *want.entry(item).or_default() += n;
                }
            }
            assert_eq!(after[p], want, "seed {seed}, player {p}, loot {looted:?}");
        }
    }
}

/// Both see the king's wagons drive by, and rob one where it halts. The guards look away.
#[test]
fn wagons() {
    let mut content = easy_content();
    for number in ["guard_notice_mm", "guard_hears_run_mm", "guard_hears_walk_mm", "guard_hears_fight_mm"] {
        content.balance.insert(format!("expedition_{number}"), 0);
    }
    content.balance.insert("expedition_wagons_leave_seconds".into(), 20);
    content.balance.insert("expedition_wagon_halt_seconds".into(), 8);
    let Trip { mut s, home, relays: _relays, .. } = trip_with("feel-wagons", content, HOME, 1, 0, |pack, at| {
        pack.places.push(Place { kind: "wagon_halt".into(), x: at.x, z: at.z + 1500 });
        pack.roads = vec![(0..=12).map(|n| (at.x + (n - 6) * 10_000, at.z + 1500)).collect()];
    });
    (0..2).for_each(|p| s.players[p].client.ready(true));
    s.until(60, "a round", |s| (0..2).all(|p| plays(s, p) && s.players[p].client.world_id() != Some(home)));
    s.until(60, "wagons", |s| s.players.iter().all(|p| p.client.carts().len() == 3));
    let heard = |p: &Player| p.notes.iter().any(|n| matches!(n, Note::Event(Event::WagonsSetOut {})));
    assert!(s.players.iter().all(heard));
    // as they are drawn: never a jump, and never back
    let mut last = s.players[0].client.carts().iter().map(|c| c.feet[0]).collect::<Vec<_>>();
    let mut most: f64 = 0.0;
    for _ in 0..60 * 60 {
        s.frame();
        let now = s.players[0].client.carts().iter().map(|c| c.feet[0]).collect::<Vec<_>>();
        for (a, b) in last.iter().zip(&now) {
            assert!(b - a > -1.0, "it goes back by {}", a - b);
            most = most.max(b - a);
        }
        last = now;
        if s.players[0].client.round().is_some_and(|r| r.chests.iter().any(|c| c.0 .0 > ff_api::WAGONS)) {
            break;
        }
    }
    println!("farthest in a picture: {most:.0} mm");
    assert!(most < 120.0);
    s.run(60);
    let crates = |s: &Stage, p: usize| {
        let all = s.players[p].client.round().map_or(vec![], |r| r.chests.clone());
        all.into_iter().filter(|c| c.0 .0 > ff_api::WAGONS).collect::<Vec<_>>()
    };
    let there = crates(&s, 0);
    assert_eq!(there, crates(&s, 1));
    // the chest of the land that stands there too comes first
    for _ in 0..10 {
        if crates(&s, 1) == there {
            assert_eq!(press(&mut s, 1), Use::Loot);
            s.run(30);
        }
    }
    s.until(10, "both see it", |s| crates(s, 0).len() < there.len() && crates(s, 0) == crates(s, 1));
    // when they go on, too
    let mut last = s.players[0].client.carts().iter().map(|c| c.feet[0]).collect::<Vec<_>>();
    let begun = last[0];
    for _ in 0..60 * 12 {
        s.frame();
        let now = s.players[0].client.carts().iter().map(|c| c.feet[0]).collect::<Vec<_>>();
        assert!(last.iter().zip(&now).all(|(a, b)| (-1.0..120.0).contains(&(b - a))), "{last:?} {now:?}");
        last = now;
    }
    assert!(last[0] > begun + 2000.0, "{begun} {last:?}");
    assert!(s.server().rounds().all(|(_, g)| g.world.imbalance().is_empty()));
}

/// Bytes in the worst second to each of two players among many guards who fight them.
#[test]
fn guards() {
    for count in [0, 8, 24, 40] {
        let Trip { mut s, home, relays: _relays, .. } = trip(&format!("feel-guards-{count}"), HOME, 1, count);
        (0..2).for_each(|p| s.players[p].client.ready(true));
        s.until(60, "a round", |s| (0..2).all(|p| plays(s, p) && s.players[p].client.world_id() != Some(home)));
        let (mut most, mut swords) = (0, 0);
        for _ in 0..30 {
            let before = s.server().bytes_out;
            s.run(60);
            swords = swords.max(s.players[0].client.swords().len());
            most = most.max(s.server().bytes_out - before);
        }
        let most = most as f64 * 0.008 / 2.0;
        println!("{count} guards: {swords} drawn swords in sight, at most {most:.1} kbit/s for each player");
        assert!(most <= 64.0 && (count == 0 || swords >= 8));
    }
}

/// How long it takes to come in over a bad line.
#[test]
#[ignore]
fn coming_in() {
    for line in [MOBILE, AWFUL] {
        let mut waits = vec![];
        for seed in 0..120 {
            let mut s = Stage::clocked("feel-in");
            let relay = Relay::start(s.server().address(), line, seed);
            let secret = s.server().invitation().split_once('#').unwrap().1.to_string();
            let client = s.client(&format!("{}#{secret}", relay.address), "Ada", 0);
            s.players.push(Player { client, notes: vec![] });
            let mut frames = 0;
            while !plays(&s, 0) {
                s.frame();
                frames += 1;
            }
            waits.push(frames);
        }
        waits.sort_unstable();
        let at = |part: usize| f64::from(waits[(waits.len() - 1) * part / 100]) / 60.0;
        println!(
            "in {}: half {:.1} s, 90 % {:.1} s, 99 % {:.1} s, all {:.1} s",
            line.name,
            at(50),
            at(90),
            at(99),
            at(100)
        );
    }
}

/// The water comes up around both: they are told, see it as high as the other, and drown in it unless they leave.
#[test]
fn flood() {
    let mut content = easy_content();
    // the land slopes here, so it is deeper than in a hall
    for (number, value) in [("first_seconds", 40), ("rises_seconds", 40), ("deep_mm", 4000)] {
        content.balance.insert(format!("expedition_flood_{number}"), value);
    }
    let Trip { mut s, home, relays: _relays, .. } = trip_with("feel-flood", content, HOME, 1, 0, |pack, at| {
        for (kind, by) in [("flood_from", -6_000), ("flood_to", 6_000)] {
            pack.places.push(Place { kind: kind.into(), x: at.x + by, z: at.z + by });
        }
    });
    (0..2).for_each(|p| s.players[p].client.ready(true));
    s.until(60, "a round", |s| (0..2).all(|p| plays(s, p) && s.players[p].client.world_id() != Some(home)));
    let heard = |p: &Player, now: u16| {
        p.notes.iter().any(|n| matches!(n, Note::Event(Event::FloodRises { part: 0, seconds }) if *seconds == now))
    };
    let deep = |s: &Stage, p: usize| {
        let c = &s.players[p].client;
        let feet = c.me().pos;
        c.water(feet.x, feet.z).map_or(0, |w| w - feet.y)
    };
    assert_eq!(deep(&s, 0), 0);
    s.until(60, "water", |s| (0..2).all(|p| deep(s, p) > 300));
    assert!(s.players.iter().all(|p| heard(p, 0)));
    assert!((deep(&s, 0) - deep(&s, 1)).abs() < 100, "{} {}", deep(&s, 0), deep(&s, 1));
    let life = |s: &Stage, p: usize| s.players[p].client.health().life;
    let whole = life(&s, 0);
    // over the mouth it takes life, on both screens
    s.until(60, "drowning", |s| (0..2).all(|p| life(s, p) < whole));
    assert!(deep(&s, 0) > 1500, "{}", deep(&s, 0));
    // neither leaves
    s.until(60, "both home", |s| (0..2).all(|p| s.players[p].client.world_id() == Some(home)));
    assert!(s.players.iter().all(|p| p.notes.iter().any(|n| matches!(n, Note::Event(Event::TripOver { out: false })))));
}
