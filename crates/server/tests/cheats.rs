//! A client that breaks the rules on purpose. It speaks the protocol by itself and sends
//! what the real client never would.

#[path = "common/clocked.rs"]
mod clocked;
mod common;
#[path = "common/raw.rs"]
mod raw;

use common::*;
use ff_api::*;
use ff_base::{Pos, Wire};
use ff_net::{Channel, Connection, Event, Limits};
use ff_protocol::{Answer, ClientMessage, End, Move, Numbered, ServerMessage};
use ff_server::Options;
use raw::{hello, Raw as Cheat};

/// Ada with a chest full of nails, and all that belongs to her.
fn ada(name: &str) -> (Stage, EntityId) {
    furnish(Stage::new(name, FAST))
}

fn furnish(mut s: Stage) -> (Stage, EntityId) {
    let ada = s.join("Ada", 0);
    s.conjure(ada, &["plank", "peg", "nail", "iron_bar"]);
    let at = s.players[ada].client.me().pos;
    let chest = s.players[ada].placing("chest", at.x + 4000, at.z);
    let chest = s.build(ada, chest);
    let put = s.players[ada].put(chest, "nail", 50);
    s.act(ada, put);
    (s, chest)
}

/// Everything of the world that Eve must not change: all things built with what is in
/// them, and Ada herself.
fn belongings(s: &Stage) -> Belongings {
    let game = s.server().game();
    let ada = game.person("Ada").unwrap();
    let body = game.world.players().get(ada.player).unwrap();
    let inside = |e| game.world.factory().contents(&s.content, e);
    let built = game.world.building().all().map(|(e, _)| (e, inside(e))).collect();
    (built, body.pos, body.bag.slots().to_vec(), (ada.done, ada.token))
}
/// What is built with its contents; Ada's place, bag, last number and token hash.
type Belongings = (Vec<(EntityId, Vec<Stack>)>, Pos, Vec<Option<Stack>>, (u32, [u8; 32]));

#[test]
fn things_of_others_and_far_away() {
    let (mut s, chest) = ada("foreign");
    // Team 2 starts at the same site, near Ada.
    let mut eve = Cheat::join(&mut s, "Eve", 2);
    let before = belongings(&s);
    let (nail, plank) = (s.players[0].item("nail"), s.players[0].item("plank"));
    let me = before.1;
    let far = |x: i32| s.players[0].placing("chest", x, me.z);
    use PlayerCommand::*;
    let list = vec![
        Take { entity: chest, item: nail, amount: 1 },
        Take { entity: chest, item: nail, amount: u32::MAX },
        Put { entity: chest, item: plank, amount: 1 },
        Remove { entity: chest },
        Remove { entity: EntityId(u32::MAX) },
        SetSwitch { entity: chest, on: false },
        SetSpeed { entity: chest, speed: u8::MAX },
        ResetPin { entity: chest },
        SetFilter { entity: chest, port: u8::MAX, filter: Filter::Items { items: [nail, plank].into() } },
        SetRecipe { entity: chest, recipe: None },
        s.players[0].belt(chest, chest),
        far(0),
        far(i32::MAX - 10_000),
        far(i32::MIN + 10_000),
        Place { kind: BuildKind::Machine { id: ff_content::MachineId(u16::MAX) }, pos: me, turn: QuarterTurn::new(3) },
        Mine { deposit: DepositId(0) },
        CraftByHand { recipe: ff_content::RecipeId(u16::MAX), times: u16::MAX },
    ];
    let count = list.len() as u32;
    for (number, command) in (1..).zip(list) {
        eve.command(number, command);
    }
    eve.say(&ClientMessage::RequestSite { site: SiteId(0) });
    eve.say(&ClientMessage::RequestSite { site: SiteId(u16::MAX) });
    eve.until(&mut s, "answers", |c| c.answer(count).is_some());
    for a in eve.answers() {
        assert!(matches!(a.answer, Answer::Refused { .. }), "{a:?}");
    }
    assert_eq!(belongings(&s), before);

    // She sees the chest, but never what is in it, nor what Ada has or does.
    s.run(600);
    eve.poll();
    let mut saw = false;
    for m in &eve.heard {
        match m {
            ServerMessage::SiteSnapshot { .. } | ServerMessage::SiteChanges { .. } | ServerMessage::SiteHash { .. } => {
                panic!("{m:?}")
            }
            ServerMessage::Buildings { placed, .. } => saw |= placed.iter().any(|p| p.entity == chest),
            ServerMessage::Bag { slots } => assert!(slots.iter().all(Option::is_none)),
            _ => {}
        }
    }
    assert!(saw);
}

#[test]
fn forged_numbers() {
    let (mut s, _) = ada("numbers");
    let mut eve = Cheat::join(&mut s, "Eve", 1);
    let nails = |s: &Stage| {
        let game = s.server().game();
        let eve = game.person("Eve").unwrap();
        (game.world.players().get(eve.player).unwrap().bag.count(s.players[0].item("nail")), eve.done)
    };
    let more = s.players[0].conjuring("nail");
    eve.command(1, more.clone());
    eve.until(&mut s, "answer", |c| c.answer(1).is_some());
    s.run(10);
    let one = nails(&s);
    assert!(one.0 > 0 && one.1 == 1);

    // Again with the same number, and with another wish under it: the old answer.
    eve.command(1, more.clone());
    eve.command(1, PlayerCommand::Mine { deposit: DepositId(0) });
    eve.until(&mut s, "old answers", |c| c.answers().len() == 3);
    s.run(10);
    assert_eq!(nails(&s), one);
    let all = eve.answers();
    assert!(all.iter().all(|a| *a == all[0]), "{all:?}");
    // One that nobody can have given, and one that was given too long ago.
    eve.command(0, more.clone());
    eve.until(&mut s, "an answer", |c| c.answer(0) == Some(Answer::Forgotten {}));
    for number in 2..=130 {
        eve.command(number, PlayerCommand::StopCrafting {});
        s.run(2);
        eve.poll();
    }
    eve.until(&mut s, "answers", |c| c.answer(130).is_some());
    eve.heard.clear();
    eve.command(2, more.clone());
    eve.command(3, more.clone());
    eve.until(&mut s, "an answer", |c| c.answer(3) == Some(Answer::Done {}));
    assert_eq!(eve.answer(2), Some(Answer::Forgotten {}));
    s.run(10);
    let one = (one.0, 130);
    assert_eq!(nails(&s), one);

    // A number that is not the next one.
    eve.command(132, more.clone());
    assert!(eve.end(&mut s).contains("follow each other"));
    let mut eve = Cheat::join(&mut s, "Eve", 1);
    eve.command(u32::MAX, more);
    eve.end(&mut s);
    assert_eq!(nails(&s), one);
}

#[test]
fn floods() {
    // The limits count time, so it has to be the game's: by a real clock a slow machine lets
    // a flood trickle in.
    let (mut s, _) = furnish(Stage::clocked("floods"));
    let before = belongings(&s);
    // Far more wishes than anybody may have.
    let mut eve = Cheat::join(&mut s, "Eve", 1);
    let mine = PlayerCommand::Mine { deposit: DepositId(0) };
    let many = |before| (1..=60).map(|i| Numbered { number: before + i, after: 0, command: mine.clone() }).collect();
    for n in 0..80 {
        eve.say(&ClientMessage::Commands { list: many(n * 60) });
    }
    assert!(eve.end(&mut s).contains("too many"));

    // Old ones again and again: answers cost, too.
    let mut eve = Cheat::join(&mut s, "Eve", 1);
    let done = s.server().game().person("Eve").unwrap().done;
    eve.command(done + 1, mine.clone());
    eve.until(&mut s, "answer", |c| c.answer(done + 1).is_some());
    for _ in 0..1000 {
        eve.command(done + 1, mine.clone());
    }
    assert!(eve.end(&mut s).contains("too many"));

    // As many as fit: no more than 40 a second are carried out.
    let mut eve = Cheat::join(&mut s, "Eve", 1);
    let first = s.server().game().person("Eve").unwrap().done;
    for n in 0..2 {
        eve.say(&ClientMessage::Commands { list: many(first + n * 60) });
    }
    eve.until(&mut s, "first answer", |c| c.answer(first + 1).is_some());
    s.run(60);
    let done = s.server().game().person("Eve").unwrap().done - first;
    assert!((35..=85).contains(&done), "{done}");
    eve.until(&mut s, "last answer", |c| c.answer(first + 120).is_some());

    // Requests for a site and pings, as fast as they go.
    for id in 0..5000 {
        eve.say(&ClientMessage::Ping { id });
        eve.say(&ClientMessage::RequestSite { site: SiteId(1) });
    }
    s.run(120);
    assert_eq!(belongings(&s), before);
    // Ada plays on as if nothing had happened.
    let peg = s.players[0].conjuring("peg");
    assert_eq!(s.attempt(0, peg), Ok(()));
}

#[test]
fn nobody_runs_faster() {
    let (mut s, _) = ada("faster");
    let mut eve = Cheat::join(&mut s, "Eve", 2);
    let pos = |s: &Stage| {
        let game = s.server().game();
        game.world.players().get(game.person("Eve").unwrap().player).unwrap().pos
    };
    let from = pos(&s);
    // Ten steps' worth of moves in each step, with numbers that run ahead.
    let mut number = 0;
    for _ in 0..120 {
        for _ in 0..10 {
            number += 1;
            let step =
                Move { number, right: 0, forward: -127, turn: 0, jump: false, sprint: true, crouch: false, look_up: 0 };
            eve.say(&ClientMessage::Moves { list: vec![step] });
        }
        s.frame();
        eve.poll();
    }
    let way = pos(&s).distance2(from).isqrt();
    // The honest way of two seconds, and a little for the moves that wait.
    assert!((5_000..16_000).contains(&way), "{way} mm");
}

/// Nobody can look farther up than straight up. Whoever says so is sent away.
#[test]
fn a_forged_look() {
    let (mut s, _) = ada("look");
    let step = |number, look_up| Move {
        number,
        right: 0,
        forward: 0,
        turn: 0,
        jump: false,
        sprint: false,
        crouch: false,
        look_up,
    };
    let up = |s: &Stage| s.players[0].client.others().first().map(|o| o.look_up);
    for look_up in [31, -31, i8::MAX, i8::MIN] {
        let mut eve = Cheat::join(&mut s, "Eve", 2);
        eve.say(&ClientMessage::Moves { list: vec![step(1, 30)] });
        s.until(5, "a look", |s| up(s) == Some(90.0));
        let forged = ClientMessage::Moves { list: vec![step(2, look_up)] };
        assert!(forged.encode().is_err());
        eve.line.send(Channel::Lossy, forged.to_bytes()).unwrap();
        assert!(eve.end(&mut s).contains("can't read"));
        s.until(5, "nothing of it", |s| up(s) == Some(0.0));
    }
}

/// A command waits for the movement it names, but not for ever, and later ones wait behind it.
#[test]
fn a_command_after_a_movement_that_never_comes() {
    let (mut s, _) = ada("never");
    let mut eve = Cheat::join(&mut s, "Eve", 2);
    let more = s.players[0].conjuring("nail");
    let step =
        |number| Move { number, right: 0, forward: 0, turn: 0, jump: false, sprint: false, crouch: false, look_up: 0 };
    let list = |first, after| {
        let new = |number, after| Numbered { number, after, command: more.clone() };
        ClientMessage::Commands { list: vec![new(first, after), new(first + 1, 0)] }
    };
    let sent = s.server().game().world.step();
    eve.say(&list(1, u32::MAX));
    eve.until(&mut s, "answers", |c| c.answer(2).is_some());
    let waited = eve.answers()[0].step - sent;
    assert!((30..45).contains(&waited), "{waited} steps");

    // Named and there: carried out in the step after the movement.
    eve.say(&ClientMessage::Moves { list: vec![step(1), step(2)] });
    s.run(20);
    let sent = s.server().game().world.step();
    eve.say(&list(3, 2));
    eve.until(&mut s, "answers", |c| c.answer(4).is_some());
    assert!(eve.answers()[2].step - sent < 15);

    // A new connection counts its movements from 1 again.
    let mut eve = Cheat::join(&mut s, "Eve", 2);
    eve.say(&list(5, 1));
    s.run(10);
    eve.poll();
    assert_eq!(eve.answer(5), None);
    eve.say(&ClientMessage::Moves { list: vec![step(1)] });
    let sent = s.server().game().world.step();
    eve.until(&mut s, "answers", |c| c.answer(6).is_some());
    assert!(eve.answers()[0].step - sent < 15);

    // Gone before the movement came: what was wished before is done all the same.
    eve.say(&list(7, u32::MAX));
    s.run(8);
    assert_eq!(s.server().game().person("Eve").unwrap().done, 6);
    let sent = s.server().game().world.step();
    drop(eve);
    s.until(5, "end of Eve", |s| s.server().players() == 1);
    assert!(s.server().game().world.step() - sent < 15);
    assert_eq!(s.server().game().person("Eve").unwrap().done, 8);
}

#[test]
fn who_they_are_not() {
    let (mut s, chest) = ada("names");
    let before = belongings(&s);
    for (name, token) in [("Ada", "a guess that is long enough"), ("Eve", "short"), ("Eve", "")] {
        let mut eve = Cheat::new(&mut s);
        eve.say(&hello(name, 0, token));
        eve.end(&mut s);
    }
    for name in ["", "a name that is much too long to be written over a head"] {
        let mut eve = Cheat::new(&mut s);
        eve.say(&hello(name, 0, "a secret that is long enough"));
        eve.end(&mut s);
    }
    let mut eve = Cheat::new(&mut s);
    eve.say(&hello("Eve", 60_000, "a secret that is long enough"));
    s.run(30);
    eve.poll();

    // Before saying who one is, and what can't be read.
    let mut early = Cheat::new(&mut s);
    early.command(1, PlayerCommand::Remove { entity: chest });
    early.end(&mut s);
    let mut twice = Cheat::join(&mut s, "Mallory", 1);
    twice.say(&hello("Mallory", 0, "a secret that is long enough"));
    twice.end(&mut s);
    let first = |command| Numbered { number: 1, after: 0, command };
    // A wish to move has a way of its own, and no wish is that fast.
    for bytes in [
        ClientMessage::Commands { list: vec![first(walk(1, 1))] }.to_bytes(),
        ClientMessage::Commands { list: vec![first(PlayerCommand::Mine { deposit: DepositId(0) }); 1000] }.to_bytes(),
        vec![2; 30_000],
        // A chest that stands turned by four quarters.
        vec![2, 1, 1, 2, 1, 3, 0, 0, 0, 4],
    ] {
        let mut eve = Cheat::join(&mut s, "Mallory", 1);
        eve.line.send(Channel::Reliable, bytes).unwrap();
        eve.end(&mut s);
    }
    // Somebody who is known stays in their team.
    let mut other = Cheat::join(&mut s, "Mallory", 0);
    let team = other.heard.iter().find_map(|m| match m {
        ServerMessage::Welcome { team, .. } => Some(*team),
        _ => None,
    });
    assert_eq!(team, Some(TeamId(1)));
    let peg = s.players[0].conjuring("peg");
    other.command(1, peg);
    other.until(&mut s, "answer", |c| c.answer(1) == Some(Answer::Done {}));
    let mut rng = ff_base::Rng::new(3, "garbage");
    for _ in 0..20 {
        let mut noisy = Cheat::join(&mut s, "Mallory", 1);
        let bytes = (0..1 + rng.below(200)).map(|_| rng.next_u64() as u8).collect();
        noisy.line.send(Channel::Reliable, bytes).unwrap();
        s.run(5);
        noisy.poll();
    }
    assert_eq!(belongings(&s), before);
    assert_eq!(s.players[0].client.state(), &ff_client_core::State::Playing);
}

/// The same player from a second place: the newer connection stays, with all numbers.
#[test]
fn the_newer_connection_wins() {
    let mut s = Stage::new("takeover", FAST);
    let old = s.join("Ada", 0);
    s.conjure(old, &["plank", "peg"]);
    let new = s.join("Ada", 0);
    let why = |s: &Stage| s.players[old].client.state().clone();
    s.until(10, "end", |s| matches!(why(s), ff_client_core::State::Ended(_)));
    assert_eq!(why(&s), ff_client_core::State::Ended("You are now playing from another place.".into()));
    assert_eq!(s.server().players(), 1);
    assert!(s.players[new].has("plank") > 0);
    // The old one left, but somebody of the team is still there.
    let online = |s: &Stage, online| {
        let (world, news) = (&s.server().game().world, SiteChange::Online { team: TeamId(0), online });
        (0..world.map().sites()).all(|site| world.factory().check(world.content(), SiteId(site), &news).is_err())
    };
    assert!(online(&s, true) && !online(&s, false));
    s.conjure(new, &["nail"]);
    assert_eq!(s.server().game().person("Ada").unwrap().done, 3);
}

/// Strangers who say nothing, or only half of what they must, take all places at the door.
#[test]
fn silent_strangers_lock_nobody_out() {
    let mut s = Stage::new("silent", REAL);
    s.server = None;
    let limits = Limits { newcomers: 6, per_address: 100, ..Limits::server() };
    s.start(Options { limits, ..open() });
    let half: Vec<_> = (0..3).map(|_| Cheat::new(&mut s)).collect();
    let address = s.server().invitation();
    let (at, fingerprint) = address.split_once('#').unwrap();
    let open = || Connection::open(at.parse().unwrap(), fingerprint.parse().unwrap(), Limits::client()).unwrap();
    let mut silent: Vec<_> = (0..3).map(|_| open()).collect();
    // Each says it once, and not all in the same moment.
    let mut there = [false; 3];
    s.until(5, "silent ones", |_| {
        there.iter_mut().zip(&mut silent).for_each(|(t, c)| *t |= c.poll().contains(&Event::Connected));
        there == [true; 3]
    });
    let start = std::time::Instant::now();
    let ada = s.join("Ada", 0);
    assert!(start.elapsed().as_secs() < 10);
    // She came only when they had to go.
    s.run(120);
    for mut cheat in half {
        cheat.poll();
        assert!(cheat.over);
    }
    assert_eq!(s.players[ada].client.state(), &ff_client_core::State::Playing);
}

/// A full server says so, and has room again when somebody goes. Whoever plays already may
/// change the place all the same.
#[test]
fn a_full_server() {
    use ff_client_core::State::*;
    let mut s = Stage::new("full", FAST);
    s.server = None;
    let limits = Limits { connections: 1, ..Limits::server() };
    s.start(Options { limits, ..open() });
    s.join("Ada", 0);
    let mut bob = Cheat::new(&mut s);
    bob.say(&hello("Bob", 0, "a secret that is long enough"));
    bob.until(&mut s, "end", |c| c.over);
    let full = ServerMessage::Bye { reason: "This server is full.".into(), again: true, end: End::WorldFull {} };
    assert!(bob.heard.contains(&full), "{:?}", bob.heard);
    let ada = s.join("Ada", 0);
    s.until(10, "end", |s| matches!(s.players[0].client.state(), Ended(_)));
    assert_eq!((s.server().players(), s.players[ada].client.state()), (1, &Playing));
    s.players.clear();
    s.join("Bob", 0);
}

/// Whoever knows the address may ask what is there, once, and hears no names.
#[test]
fn strangers_learn_little_and_only_once() {
    let mut s = Stage::new("cheat-ask", FAST);
    s.server.take().unwrap().stop().unwrap();
    s.start(Options { name: "Mühle ".repeat(40), ..open() });
    s.join("Ada", 0);
    let mut eve = Cheat::new(&mut s);
    eve.say(&ClientMessage::Ask {});
    eve.until(&mut s, "answer", |c| !c.heard.is_empty());
    let ServerMessage::World { name, teams, private: false } = &eve.heard[0] else { panic!("{:?}", eve.heard) };
    assert!(name.starts_with("Mühle Mühle") && name.len() <= ff_protocol::LONGEST_WORLD_NAME);
    assert!(teams.iter().all(|t| (t.members, t.online) == (1, 1) && t.places > 1), "{teams:?}");
    eve.say(&ClientMessage::Ask {});
    eve.end(&mut s);
    assert_eq!(eve.heard.iter().filter(|m| matches!(m, ServerMessage::World { .. })).count(), 1);

    // Nor during the game.
    let mut eve = Cheat::join(&mut s, "Eve", 0);
    eve.say(&ClientMessage::Ask {});
    eve.end(&mut s);
}
