//! A server that lies can end the game, but never freeze or crash it.

use ff_api::{PlayerId, SiteId, TeamId};
use ff_base::{Pos, StateHash, Wire};
use ff_client_core::{Client, State};
use ff_combat::Fighter;
use ff_factory::Factory;
use ff_net::{Channel, Event, Identity, Limits, Listener};
use ff_protocol::{
    Blade, Blob, Body, JoinCode, Moving, Opening, OwnBody, OwnFighter, Reply, ServerMessage, SwordDoing,
};
use ff_terrain::Map;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// The client's state a second after it was told all this.
fn after(step: u64, lies: Vec<ServerMessage>) -> State {
    after_done(step, 0, lies)
}

fn after_done(step: u64, done_before: u32, lies: Vec<ServerMessage>) -> State {
    told(step, done_before, lies).0
}

/// Also the longest time that one update took.
fn told(step: u64, done_before: u32, lies: Vec<ServerMessage>) -> (State, Duration) {
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || {
        let content = Arc::new(ff_client_core::content().unwrap());
        let map = Arc::new(Map::test_map(&content));
        let id = Identity::new().unwrap();
        let mut server = Listener::open("127.0.0.1:0".parse().unwrap(), &id, Limits::server()).unwrap();
        let address = format!("{}#{}", server.address(), id.fingerprint());
        let token = "a token long enough 1";
        let mut client = Client::connect(content, map.clone(), &address, "Ada", TeamId(0), token).unwrap();
        let (begin, mut heard, mut done, mut slowest) = (Instant::now(), 0, None, Duration::ZERO);
        while done.is_none_or(|at: Instant| at.elapsed() < Duration::from_secs(1)) {
            assert!(begin.elapsed() < Duration::from_secs(20), "never got through");
            for (from, event) in server.poll() {
                // A lossy message may overtake the first one, and the real server passes over it too.
                let Event::Message { channel: Channel::Reliable, bytes } = event else { continue };
                heard += 1;
                if heard == 1 {
                    let reply = Reply { server: Opening::decode(&bytes).unwrap(), refusal: None };
                    server.send(from, Channel::Reliable, reply.encode()).unwrap();
                } else if done.is_none() {
                    let map = StateHash::of(&map.to_pack());
                    let (player, team, done_now, same_run) = (PlayerId(1), TeamId(0), done_before, true);
                    let code = JoinCode::default();
                    let welcome = ServerMessage::Welcome {
                        player,
                        team,
                        step,
                        done: done_now,
                        same_run,
                        map,
                        code,
                        world: 1,
                        scale: 1,
                    };
                    for message in std::iter::once(&welcome).chain(&lies) {
                        let (channel, bytes) = message.encode().unwrap();
                        server.send(from, channel, bytes).unwrap();
                        if lies.len() < 100 {
                            std::thread::sleep(Duration::from_millis(30));
                        }
                    }
                    done = Some(Instant::now());
                }
            }
            let update = Instant::now();
            client.update(16_667);
            slowest = slowest.max(update.elapsed());
            std::thread::sleep(Duration::from_millis(5));
        }
        tell.send((client.state().clone(), slowest)).unwrap();
    });
    told.recv_timeout(Duration::from_secs(30)).expect("the client froze or crashed")
}

fn bodies(step: u64, at: i32) -> ServerMessage {
    let pos = Pos::new(at, at, at);
    let list = vec![Body { player: PlayerId(2), team: TeamId(0), pos, turn: 0, moving: Moving::STANDS, look_up: 0 }];
    ServerMessage::Bodies { step, your_move: 0, you: OwnBody { pos, ..OwnBody::default() }, list: list.into() }
}

fn snapshot(tick: u64) -> ServerMessage {
    let mut bytes = vec![];
    Factory::new(&ff_client_core::content().unwrap(), 1).write_site(SiteId(0), &mut bytes);
    ServerMessage::SiteSnapshot { site: SiteId(0), tick, part: 0, parts: 1, bytes: Blob(bytes) }
}

const FAR: u64 = 1 << 45;

#[test]
fn a_site_from_long_ago() {
    assert!(!matches!(after(FAR, vec![snapshot(0), bodies(FAR, 0)]), State::Ended(_)));
}

#[test]
fn a_hash_of_a_far_tick() {
    let hash = ServerMessage::SiteHash { site: SiteId(0), tick: FAR, hash: StateHash::of(&[]) };
    assert!(matches!(after(60, vec![snapshot(20), hash]), State::Ended(_)));
}

/// Each is only a minute on from the one before, but all of them are years.
#[test]
fn many_wrong_hashes() {
    let hash = |n: u64| ServerMessage::SiteHash { site: SiteId(0), tick: 20 + n * 1200, hash: StateHash::of(&[]) };
    let lies = std::iter::once(snapshot(20)).chain((1..9).map(hash)).collect();
    assert!(!matches!(after(60, lies), State::Ended(_)));
}

#[test]
fn a_site_that_the_map_has_not() {
    let ServerMessage::SiteSnapshot { tick, part, parts, bytes, .. } = snapshot(20) else { unreachable!() };
    let far = ServerMessage::SiteSnapshot { site: SiteId(60_000), tick, part, parts, bytes };
    assert!(matches!(after(60, vec![far]), State::Ended(_)));
}

#[test]
fn more_commands_done_than_anybody_can_give() {
    assert!(matches!(after_done(60, u32::MAX, vec![]), State::Ended(_)));
}

#[test]
fn a_clock_that_starts_at_the_very_end() {
    after(u64::MAX, vec![snapshot(u64::MAX), bodies(u64::MAX, 0)]);
}

#[test]
fn a_clock_that_jumps() {
    // It could be us who slept, so we only come in again.
    assert!(!matches!(after(60, vec![bodies(u64::MAX, 0)]), State::Ended(_)));
}

#[test]
fn bodies_outside_the_world() {
    assert!(matches!(after(60, vec![bodies(61, i32::MIN)]), State::Ended(_)));
    assert!(matches!(after(60, vec![bodies(61, i32::MAX)]), State::Ended(_)));
}

#[test]
fn a_fall_faster_than_any() {
    let you = OwnBody { up: i32::MIN, ..OwnBody::default() };
    let fall = ServerMessage::Bodies { step: 61, your_move: 0, you, list: Default::default() };
    assert!(matches!(after(60, vec![fall]), State::Ended(_)));
}

/// Fighters whose numbers are all as large as a message can hold, near and far.
#[test]
fn impossible_fighters() {
    let mut bytes = vec![];
    Fighter::extremes(&mut bytes);
    let large = Fighter::from_bytes(&bytes).unwrap();
    let near = Fighter { x: 0, z: 0, floor: 0, ..large };
    let blade = |pos, n: i16, m: i16| Blade {
        player: PlayerId(2),
        team: TeamId(1),
        pos,
        turn: u16::MAX,
        going: (n, n),
        yaw: n,
        pitch: n,
        yaw_speed: m,
        pitch_speed: m,
        reach: n,
        lift: n,
        doing: SwordDoing::Strikes { stab: false, spent: false },
        since: u16::MAX,
        side: n,
        gear: <_>::default(),
    };
    let here = Pos::new(0, 5000, 0);
    let mut lies = vec![bodies(63, 0)];
    let armed = |fighter| Some(OwnFighter { middle: here, fighter: Fighter { bare: false, ..fighter } });
    for (n, own) in (0..).zip([armed(near), armed(large), armed(Fighter { alive: false, ..near }), None]) {
        let list = vec![blade(here, i16::MIN, i16::MIN), blade(here, i16::MAX, i16::MAX)];
        for m in ServerMessage::fighters(66 + n * 3, 0, own, list) {
            lies.push(m);
        }
        lies.push(bodies(67 + n * 3, 0));
    }
    assert_eq!(after(60, lies), State::Connecting);
    let far = Pos::new(i32::MAX, i32::MIN, i32::MAX);
    let ends = |you, list| {
        let mut all = vec![bodies(63, 0)];
        all.extend(ServerMessage::fighters(66, 0, you, list));
        matches!(after(60, all), State::Ended(_))
    };
    assert!(ends(Some(OwnFighter { middle: far, fighter: near }), vec![]));
    assert!(ends(None, vec![blade(far, 0, 0)]));
}

fn blade_of(n: u32, pos: Pos) -> Blade {
    Blade {
        player: PlayerId(n),
        team: TeamId(1),
        pos,
        turn: 0,
        going: (0, 0),
        yaw: 0,
        pitch: 0,
        yaw_speed: 0,
        pitch_speed: 0,
        reach: 0,
        lift: 0,
        doing: SwordDoing::Nothing {},
        since: 0,
        side: 0,
        gear: <_>::default(),
    }
}

#[test]
fn a_fight_at_the_very_end_of_the_clock() {
    let here = Pos::new(0, 5000, 0);
    let fighter = Fighter { bare: false, alive: true, ..Fighter::default() };
    for (step, own) in [(u64::MAX, None), (u64::MAX - 40, Some(OwnFighter { middle: here, fighter }))] {
        let mut lies = vec![bodies(step, 0)];
        lies.extend(ServerMessage::fighters(step, 0, own, vec![blade_of(2, here)]));
        after(step, lies);
    }
}

/// Swords of more people than there can be, all in one place, while the own fighter is put right again and again.
#[test]
fn a_crowd_of_swords() {
    let here = Pos::new(0, 5000, 0);
    let fighter = Fighter { bare: false, alive: true, ..Fighter::default() };
    let own = |fighter| Some(OwnFighter { middle: here, fighter });
    let mut lies = vec![bodies(63, 0)];
    lies.extend(ServerMessage::fighters(66, 0, own(fighter), vec![]));
    for n in 0..1500 {
        let list = (0..15).map(|i| blade_of(10 + n * 15 + i, here)).collect();
        lies.push(ServerMessage::Fighters { step: 66, your_move: 0, part: 1, you: None, list });
    }
    for n in 0..100 {
        let wrong = Fighter { t: n as i64 * 7, rest: n as i64, ..fighter };
        lies.extend(ServerMessage::fighters(69 + n / 10, 0, own(wrong), vec![]));
    }
    let (_, slowest) = told(60, 0, lies);
    assert!(slowest < Duration::from_millis(250), "{slowest:?} for one picture");
}
