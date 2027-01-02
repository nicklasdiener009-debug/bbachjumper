//! Two players set off from home into a round on the live server: one takes from a chest and
//! gets out, the other drops out and loses. The same with the server killed on the way.

mod common;
#[path = "common/raw.rs"]
#[allow(dead_code)]
mod raw;

use common::*;
use ff_api::{Event, PlayerCommand, PlayerId, TeamId};
use ff_base::Pos;
use ff_client_core::{key, Client, Fingers, Note, Parting, State, Use};
use ff_protocol::{ClientMessage, LineState, ServerMessage, ANY_TEAM};
use ff_server::{Options, Owner, Server, Wish};
use ff_terrain::{Blocks, Map, Pack, Place, Spot};
use raw::Raw;
use std::sync::Arc;
use std::time::Duration;

/// The test map with two entrances, an exit 3 m from the first, a chest at it, and a guard who stands too far off to
/// notice anybody: on a slow machine he struck Ada down before she was out, and she came home with nothing, as she should.
fn round_map(s: &Stage, guard_mm: i32) -> Arc<Map> {
    let at = s.map.start(TeamId(0));
    let mut pack = Pack::read(&s.map.to_pack()).unwrap();
    let place = |kind: &str, x| Place { kind: kind.into(), x: at.x + x, z: at.z };
    pack.places.extend([place("entrance", 0), place("entrance", 3000), place("exit", 3000)]);
    let spot = |kind: &str, pos| Spot { kind: kind.into(), place: "yard".into(), tier: 1, pos };
    // The guard is far away: these trips are about the ledger, and no exit lets anybody out who is being struck.
    let far = s.map.land().on_ground(at.x, at.z + guard_mm);
    pack.blocks = Blocks::new(vec![], vec![], vec![spot("guard", far), spot("chest", at)]).unwrap();
    Arc::new(Map::from_pack(&s.content, &pack.write()).unwrap())
}

struct Trip {
    s: Stage,
    round_map: Arc<Map>,
    home: u64,
}

impl Trip {
    fn new(name: &str) -> Self {
        Self::with(name, 4)
    }

    /// `body_stays`: seconds of the game, four times as fast as ours, until somebody without a line counts as dead.
    fn with(name: &str, body_stays: i64) -> Self {
        Self::guarded(name, body_stays, 90_000)
    }

    /// `guard_mm`: how far along the land from the entrance the guard stands.
    fn guarded(name: &str, body_stays: i64, guard_mm: i32) -> Self {
        let mut content = easy_content();
        for (number, value) in [("first_exit", 2), ("exit", 2), ("body_stays", body_stays)] {
            content.balance.insert(format!("expedition_{number}_seconds"), value);
        }
        let mut s = Stage::with(name, FAST, content);
        let round_map = round_map(&s, guard_mm);
        s.server.take().unwrap().stop().unwrap();
        s.start(Options { round_maps: vec![round_map.clone()], ..open() });
        Self { s, round_map, home: 0 }
    }

    /// The server dies where it stands, and starts again at the same address.
    fn kill(&mut self) {
        let listen = self.s.server().address();
        self.s.server.take();
        std::thread::sleep(Duration::from_millis(300));
        self.s.start(Options { listen, round_maps: vec![self.round_map.clone()], ..open() });
    }

    fn join(&mut self, name: &str) -> usize {
        self.join_team(name, 0)
    }

    fn join_team(&mut self, name: &str, team: u16) -> usize {
        let address = self.s.invitation();
        let client = self.s.client(&address, name, team).with_round_land(self.round_map.clone());
        self.s.players.push(Player { client, notes: vec![] });
        let n = self.s.players.len() - 1;
        self.s.until(30, "joining", |s| *s.players[n].client.state() == State::Playing);
        self.s.until(30, "a bag", |s| !s.players[n].client.slots().is_empty());
        n
    }

    fn client(&self, who: usize) -> &Client {
        &self.s.players[who].client
    }

    fn at_home(&self, who: usize) -> bool {
        self.client(who).world_id() == Some(self.home) && *self.client(who).state() == State::Playing
    }

    fn away(&self, who: usize) -> bool {
        self.client(who).world_id().is_some_and(|w| w != self.home) && *self.client(who).state() == State::Playing
    }

    fn travellers(&self) -> usize {
        self.s.server().game().world.trips().map_or(0, |t| t.travellers().count())
    }
}

/// One press of the use key, looking ahead. Gives what the hint said it would do.
fn use_key(t: &mut Trip, who: usize) -> Use {
    would_use(t, who, Some(Fingers { held: key::USE, pressed: key::USE, raise: 0 }))
}

/// What the key in front of this player would do, pressing it only if there are fingers.
fn would_use(t: &mut Trip, who: usize, fingers: Option<Fingers>) -> Use {
    let client = &mut t.s.players[who].client;
    let feet = client.me().pos;
    let eye = [f64::from(feet.x), f64::from(feet.y) + 1600.0, f64::from(feet.z)];
    client.handle(eye, [0.0, 0.0, 1.0], fingers, 0.05).0.use_would
}

/// Uses the key at the exit until the way out has begun.
fn take_the_exit(t: &mut Trip, who: usize) {
    for tries in 0.. {
        assert!(tries < 30, "the exit never opens");
        assert_eq!(use_key(t, who), Use::Leave);
        t.s.run(30);
        if t.client(who).round().is_none_or(|r| r.leaves.is_some()) {
            break;
        }
    }
}

fn goes_out_and_home(name: &str, kill: bool) {
    // Whoever was thrown out with the server needs time to come back, also on a slow machine.
    let mut t = Trip::with(name, if kill { 25 } else { 4 });
    let (ada, bob) = (t.join("Ada"), t.join("Bob"));
    t.home = t.client(ada).world_id().unwrap();
    t.s.conjure(ada, &["plank"]);
    t.s.conjure(bob, &["peg"]);
    // Each takes a piece of their own along.
    t.s.conjure(ada, &["fine_axe"]);
    t.s.conjure(bob, &["padded_jack"]);
    t.s.act(ada, PlayerCommand::Equip { gear: [1, 0, 0, 0].into() });
    t.s.act(bob, PlayerCommand::Equip { gear: [0, 0, 1, 0].into() });
    let pieces = |t: &Trip, id| t.s.server().game().world.pieces(PlayerId(id)).to_vec();
    t.s.until(20, "both wear theirs", |s| {
        let w = &s.server().game().world;
        !w.pieces(PlayerId(1)).is_empty() && !w.pieces(PlayerId(2)).is_empty()
    });
    let (own, jack) = (pieces(&t, 1), pieces(&t, 2));
    assert_eq!((own.len(), jack.len()), (1, 1));
    t.s.run(30);
    let planks = t.s.players[ada].has("plank");

    // Ada hopes for survey maps, and the round hears of it.
    t.s.players[ada].client.want(7);
    // One alone is not the party.
    t.s.players[ada].client.ready(true);
    t.s.until(10, "party", |s| s.players[bob].client.party().is_some_and(|p| p.ready.len() == 1));
    t.s.run(30);
    assert_eq!(t.client(bob).party().unwrap().why, None);
    assert_eq!(t.travellers(), 0);
    let wish = t.s.players[bob].client.send(PlayerCommand::StopCrafting {});
    t.s.players[bob].client.ready(true);
    t.s.until(20, "departure", |s| s.server().game().world.trips().is_some_and(|x| x.travellers().count() == 2));
    if kill {
        t.kill();
    }
    t.s.until(60, "both in the round", |s| {
        s.server().rounds().count() == 1
            && [ada, bob].iter().all(|p| {
                let c = &s.players[*p].client;
                *c.state() == State::Playing && c.round().is_some()
            })
    });
    assert!(t.away(ada) && t.away(bob));
    // Their pieces are with them over there, and on.
    t.s.until(20, "the axe over there", |s| {
        s.players[ada].client.gear().0[0] != 0 && s.players[bob].client.gear().0[2] == 1
    });
    for (_, game) in t.s.server().rounds() {
        let mut there: Vec<_> = game.world.players().all().flat_map(|(id, _)| game.world.pieces(id)).collect();
        there.sort_by_key(|p| p.item);
        assert_eq!(there.len(), 2);
        assert!(there.iter().all(|p| own.iter().chain(&jack).any(|q| (q.item, q.left) == (p.item, p.left))));
    }
    assert_eq!(t.client(ada).world_id(), t.client(bob).world_id());
    // Answered or told that nobody knows, once.
    assert_eq!(
        t.s.players[bob]
            .notes
            .iter()
            .filter(|n| matches!(n, Note::Done { number } | Note::NotKnown { number } if *number == wish))
            .count(),
        1
    );
    assert_eq!((t.s.players[ada].has("plank"), t.s.players[bob].has("peg") > 0), (planks, true));
    assert_ne!(t.client(ada).me().pos, Pos::default());
    if kill {
        let before = t.client(ada).world_id();
        t.kill();
        t.s.until(10, "broken lines", |s| *s.players[ada].client.state() == State::Connecting);
        t.s.until(60, "back in the round", |s| {
            [ada, bob].iter().all(|p| *s.players[*p].client.state() == State::Playing)
        });
        assert_eq!(t.client(ada).world_id(), before);
        assert_eq!(t.s.players[ada].has("plank"), planks);
    }

    assert!(kill || t.s.server().rounds().all(|(_, g)| g.world.sections().iter().any(|s| s.id == 46)));
    // Ada takes what is in the chest.
    t.s.until(20, "a chest", |s| s.players[ada].client.round().is_some_and(|r| !r.chests.is_empty()));
    // The goods in it: papers are read at home.
    let papers = [ff_content::DRAWING, ff_content::SURVEY_MAP].map(|id| t.s.players[ada].item(id));
    let chests = &t.client(ada).round().unwrap().chests;
    let (entity, item, amount) = *chests.iter().find(|c| !papers.contains(&c.1)).unwrap();
    let had = t.s.players[ada].client.bag().get(&item).copied().unwrap_or(0);
    // With the hands, as a player does: the use key on the chest that is within reach.
    assert_eq!(use_key(&mut t, ada), Use::Loot);
    let _ = (entity, amount);
    t.s.until(20, "loot", |s| s.players[ada].client.bag().get(&item) == Some(&(had + amount)));
    // One of it goes into the safe pocket. A plank she lays down is still hers, and she picks it up again.
    t.s.act(ada, PlayerCommand::Pocket { item, amount: 1, out: false });
    t.s.until(20, "a full pocket", |s| s.players[ada].client.round().is_some_and(|r| r.pocket == [(item, 1)]));
    let plank = t.s.players[ada].item("plank");
    t.s.act(ada, PlayerCommand::DropItems { item: plank, amount: 1 });
    t.s.until(20, "a plank on the ground", |s| !s.players[ada].client.parcels().is_empty());
    let entity = *t.client(ada).parcels().keys().next().unwrap();
    t.s.act(ada, PlayerCommand::Take { entity, item: plank, amount: 1 });
    t.s.until(20, "a clean floor", |s| s.players[ada].client.parcels().is_empty());

    // Bob's line breaks for good.
    t.s.players.remove(bob);

    // Ada walks to the exit and waits there.
    let exit = t.round_map.places().iter().find(|p| p.kind == "exit").unwrap().x;
    go(&mut t.s, ada, exit);
    take_the_exit(&mut t, ada);
    if kill {
        // Out of the round, not yet home.
        t.s.until(30, "out", |s| {
            s.server().rounds().any(|(_, g)| g.world.round().is_some_and(|r| r.finished(PlayerId(1))))
        });
        t.kill();
        // What had not reached the disk has not happened: on a slow one she stands at the exit again and has to take
        // it once more.
        t.s.until(10, "a broken line", |s| *s.players[ada].client.state() == State::Connecting);
        t.s.until(60, "an answer", |s| *s.players[ada].client.state() == State::Playing);
        let still_in = |r: &ff_expeditions::Round| r.inside_players().any(|p| p == PlayerId(1));
        if t.s.server().rounds().any(|(_, g)| g.world.round().is_some_and(still_in)) {
            take_the_exit(&mut t, ada);
        }
    }
    t.s.until(60, "home", |s| {
        s.players[ada].client.world_id() == Some(t.home) && *s.players[ada].client.state() == State::Playing
    });
    assert!(t.at_home(ada));
    if !kill {
        let out = |n: &Note| matches!(n, Note::Event(Event::TripOver { out: true }));
        assert_eq!(t.s.players[ada].notes.iter().filter(|n| out(n)).count(), 1);
    }
    // She hears once what it was good for, also when the server died in between.
    let told = |s: &Stage| {
        let notes = s.players[ada].notes.iter();
        let home =
            notes
                .filter_map(|n| if let Note::Event(Event::BroughtHome { goods, .. }) = n { Some(goods) } else { None });
        home.map(|goods| goods.contains(&(item, amount))).collect::<Vec<_>>()
    };
    t.s.until(20, "what she brought", |s| !told(s).is_empty());
    assert_eq!(told(&t.s), [true]);
    // What she brought and what she took, each once.
    let loot_is_plank = item == t.s.players[ada].item("plank");
    t.s.until(20, "the parcel", |s| s.players[ada].has("plank") >= planks);
    assert_eq!(t.s.players[ada].has("plank"), planks + if loot_is_plank { amount } else { 0 });
    assert_eq!(t.client(ada).bag().get(&item).copied().unwrap_or(0), had + amount);

    // Her axe came home, once, with her team's mark.
    assert_eq!(pieces(&t, 1), own);

    // Bob's body counts as dead after a while, and the round is over.
    t.s.until(60, "no round", |s| {
        s.server().rounds().count() == 0 && s.server().game().world.trips().unwrap().travellers().count() == 0
    });
    let lines: Vec<_> = t.s.server().ledger().unwrap().lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|l| matches!(l.state, LineState::Closed { .. })), "{lines:?}");
    let lost = lines.iter().find(|l| l.player == "Bob").unwrap();
    assert_eq!(lost.state, LineState::Closed { home: Default::default() });
    // Another thread deletes its folder.
    t.s.until(20, "no folder", |s| std::fs::read_dir(s.folder.0.join("rounds")).unwrap().count() == 0);
    let bob = t.join("Bob");
    assert!(t.at_home(bob));
    assert_eq!(t.s.players[bob].has("peg"), 0);
    // what he had on is lost with him
    assert_eq!((pieces(&t, 1), pieces(&t, 2)), (own, vec![]));
    assert_eq!(t.s.server().game().world.imbalance(), []);
    assert_eq!(t.travellers(), 0);
}

#[test]
fn one_gets_out_and_one_is_lost() {
    goes_out_and_home("expedition", false);
}

#[test]
fn and_nothing_is_doubled_when_the_server_is_killed_on_the_way() {
    goes_out_and_home("expedition-killed", true);
}

/// Both ready, and until both are in the round.
fn set_off(t: &mut Trip) -> (usize, usize) {
    let (ada, bob) = (t.join("Ada"), t.join("Bob"));
    t.home = t.client(ada).world_id().unwrap();
    t.s.conjure(ada, &["plank"]);
    t.s.conjure(bob, &["peg"]);
    t.s.players[ada].client.ready(true);
    t.s.players[bob].client.ready(true);
    (ada, bob)
}

/// The owner sends somebody out who is on a trip. With the new code he goes on in the round, and from then on the name
/// is his at home, too: neither the code nor the end of the trip lets a friend of the team take it.
#[test]
fn whoever_is_sent_out_on_a_trip_keeps_the_name_when_back() {
    let mut t = Trip::with("expedition-sent-out", 120);
    let (ada, bob) = set_off(&mut t);
    t.s.until(60, "both in the round", |s| [ada, bob].iter().all(|p| s.players[*p].client.round().is_some()));
    t.s.run(70);
    let (listen, desk) = (t.s.server().address(), Owner::default());
    t.s.server.take().unwrap().stop().unwrap();
    let owner = Some(ff_base::hash32(b"the token of Ada, long enough"));
    let rounds = vec![t.round_map.clone()];
    t.s.start(Options { listen, round_maps: rounds, desk: Some(desk.clone()), owner, ..Options::default() });
    t.s.until(60, "back in the round", |s| {
        [ada, bob].iter().all(|p| {
            let c = &s.players[*p].client;
            *c.state() == State::Playing && c.world_id() != Some(t.home)
        })
    });
    let code = |s: &Stage| s.players[ada].client.join_code().unwrap_or_default().to_owned();
    let old = code(&t.s);
    desk.wish(Wish::SendOut("Bob".into()));
    t.s.until(10, "the new code", |s| code(s) != old && s.players[bob].client.end().is_some());
    let bobs = desk.people().into_iter().find(|p| p.name == "Bob").unwrap();
    assert_eq!(bobs.back_with.as_ref().map(|c| c.text()), Some(&*code(&t.s)));

    let knock = |t: &mut Trip, token: &str| {
        let (address, code) = (t.s.invitation(), code(&t.s));
        let (content, land) = (t.s.content.clone(), t.s.map.clone());
        let client = Client::connect_with_code(content, land, &address, "Bob", ANY_TEAM, token, &code).unwrap();
        let client = client.with_round_land(t.round_map.clone());
        t.s.players.push(Player { client, notes: vec![] });
        t.s.players.len() - 1
    };
    let back = knock(&mut t, "Bob's new computer, long enough");
    t.s.until(30, "Bob is back in the round", |s| {
        let c = &s.players[back].client;
        c.round().is_some() && *c.state() == State::Playing
    });
    assert!(t.away(back));
    let other = knock(&mut t, "somebody of the team, long enough");
    t.s.until(10, "a no", |s| s.players[other].client.end().is_some());
    assert_eq!(t.client(other).end(), Some(Parting::NotYou {}));
    assert!(t.away(back), "he notices nothing");
    assert_eq!(t.s.server().game().world.imbalance(), []);
}

#[test]
fn whoever_never_arrives_turns_the_group_back() {
    let mut t = Trip::new("expedition-away");
    let (ada, bob) = set_off(&mut t);
    let planks = t.s.players[ada].has("plank");
    t.s.until(20, "departure", |s| s.server().game().world.trips().is_some_and(|x| x.travellers().count() == 2));
    t.s.players.remove(bob);
    // Nobody is let in alone, and after half a minute of the round both trips are called off.
    t.s.until(90, "home again", |s| {
        s.server().rounds().count() == 0 && *s.players[ada].client.state() == State::Playing
    });
    assert!(t.at_home(ada));
    assert_eq!(t.s.players[ada].has("plank"), planks);
    let lines: Vec<_> = t.s.server().ledger().unwrap().lines().map(|l| l.state.clone()).collect();
    assert_eq!(lines, [LineState::Cancelled {}, LineState::Cancelled {}]);
    let bob = t.join("Bob");
    assert!(t.s.players[bob].has("peg") > 0);
    assert_eq!(t.s.server().game().world.imbalance(), []);
}

#[test]
fn a_missing_round_before_the_ledger_opens_returns_both_bags_on_recovery() {
    let mut t = Trip::new("expedition-missing");
    let (ada, bob) = set_off(&mut t);
    let bags = (t.s.players[ada].has("plank"), t.s.players[bob].has("peg"));
    t.s.until(20, "departure", |s| s.server().game().world.trips().is_some_and(|x| x.travellers().count() == 2));
    assert_eq!(t.s.server().ledger().unwrap().lines().count(), 0);
    t.s.server.take().unwrap().stop().unwrap();
    t.s.players.clear();
    let rounds = t.s.folder.0.join("rounds");
    std::fs::rename(&rounds, t.s.folder.0.join("missing")).unwrap();

    let options = Options { round_maps: vec![t.round_map.clone()], ..open() };
    let why = Server::open(&t.s.folder.0, t.s.content.clone(), t.s.map.clone(), options.clone()).err().unwrap();
    assert!(why.contains("a round with players in it is missing"), "{why}");
    t.s.start(Options { accept_difference: true, ..options });
    t.s.until(10, "both trips returned", |s| s.server().game().world.trips().unwrap().travellers().count() == 0);
    let (ada, bob) = (t.join("Ada"), t.join("Bob"));
    assert_eq!((t.s.players[ada].has("plank"), t.s.players[bob].has("peg")), bags);
    assert_eq!(t.s.server().game().world.imbalance(), []);
}

#[test]
fn a_round_that_does_not_recover_is_given_up_only_by_the_operator() {
    let mut t = Trip::new("expedition-void");
    let (ada, bob) = set_off(&mut t);
    let planks = t.s.players[ada].has("plank");
    t.s.until(60, "both in the round", |s| [ada, bob].iter().all(|p| s.players[*p].client.round().is_some()));
    t.s.run(70);
    let listen = t.s.server().address();
    t.s.server.take();
    std::thread::sleep(Duration::from_millis(300));
    let rounds = t.s.folder.0.join("rounds");
    let round = std::fs::read_dir(&rounds).unwrap().next().unwrap().unwrap().path();
    for file in std::fs::read_dir(&round).unwrap() {
        std::fs::remove_file(file.unwrap().path()).unwrap();
    }
    let options = Options { listen, round_maps: vec![t.round_map.clone()], ..open() };
    let why = Server::open(&t.s.folder.0, t.s.content.clone(), t.s.map.clone(), options).err().unwrap();
    assert!(why.contains(&round.display().to_string()), "{why}");
    let options = Options { listen, round_maps: vec![t.round_map.clone()], accept_difference: true, ..open() };
    t.s.start(options);
    t.s.until(10, "broken line", |s| *s.players[ada].client.state() == State::Connecting);
    t.s.until(60, "home", |s| {
        [ada, bob]
            .iter()
            .all(|p| s.players[*p].client.world_id() == Some(t.home) && *s.players[*p].client.state() == State::Playing)
    });
    t.s.run(30);
    assert_eq!(t.s.players[ada].has("plank"), planks);
    assert!(t.s.players[bob].has("peg") > 0);
    assert_eq!(t.travellers(), 0);
    assert!(round.with_extension("void").exists() && !round.exists());
    assert_eq!(t.s.server().game().world.imbalance(), []);
}

/// The game is killed in the middle of an expedition and updated before it starts again, so
/// that the round's log comes out a little differently. Accepted, as for the home world, the
/// round goes on and nothing in it is given up.
#[test]
fn an_update_after_a_crash_keeps_the_round() {
    // Near enough that a guard who sees further finds them.
    let mut t = Trip::guarded("expedition-updated", 4, -20_000);
    let (ada, bob) = (t.join("Ada"), t.join("Bob"));
    t.home = t.client(ada).world_id().unwrap();
    t.s.players[ada].client.ready(true);
    t.s.players[bob].client.ready(true);
    t.s.until(60, "both in the round", |s| [ada, bob].iter().all(|p| s.players[*p].client.round().is_some()));
    // The log notes a hash every ten seconds.
    t.s.run(700);
    let listen = t.s.server().address();
    t.s.server.take();
    std::thread::sleep(Duration::from_millis(300));
    let round = std::fs::read_dir(t.s.folder.0.join("rounds")).unwrap().next().unwrap().unwrap().path();

    // The update: the guard sees further, and comes over.
    let mut content = (*t.s.content).clone();
    content.balance.insert("expedition_guard_notice_mm".into(), 30_000);
    t.s.content = Arc::new(content);

    let options = Options { listen, round_maps: vec![t.round_map.clone()], ..open() };
    let why = Server::open(&t.s.folder.0, t.s.content.clone(), t.s.map.clone(), options).err().unwrap();
    assert!(why.contains("differs"), "{why}");
    let options = Options { listen, round_maps: vec![t.round_map.clone()], accept_difference: true, ..open() };
    t.s.start(options);
    assert!(round.exists() && !round.with_extension("void").exists(), "the round was given up");
    assert_eq!(t.s.server().rounds().count(), 1);
    assert_eq!(t.travellers(), 2);
    assert_eq!(t.s.server().game().world.imbalance(), []);
}

/// The same, but one of the two got out before the crash. The replay by the new rules could
/// still have them inside with what they already took home, so this round is given up.
#[test]
fn an_update_after_somebody_got_out_gives_the_round_up() {
    let mut t = Trip::new("expedition-updated-late");
    let (ada, bob) = set_off(&mut t);
    let planks = t.s.players[ada].has("plank");
    t.s.until(60, "both in the round", |s| [ada, bob].iter().all(|p| s.players[*p].client.round().is_some()));
    let exit = t.round_map.places().iter().find(|p| p.kind == "exit").unwrap().x;
    go(&mut t.s, ada, exit);
    // A chest stands there too, and the use key empties it first.
    assert_eq!(use_key(&mut t, ada), Use::Loot);
    // On a slow machine the chest takes longer to be seen empty, and the key still means it.
    for tries in 0.. {
        t.s.run(30);
        if would_use(&mut t, ada, None) != Use::Loot {
            break;
        }
        assert!(tries < 60, "the chest is never emptied");
    }
    take_the_exit(&mut t, ada);
    t.s.until(60, "home", |s| {
        s.players[ada].client.world_id() == Some(t.home) && *s.players[ada].client.state() == State::Playing
    });
    let listen = t.s.server().address();
    t.s.server.take();
    std::thread::sleep(Duration::from_millis(300));
    let round = std::fs::read_dir(t.s.folder.0.join("rounds")).unwrap().next().unwrap().unwrap().path();
    // Another build than the one that wrote the logs.
    let options = Options {
        listen,
        round_maps: vec![t.round_map.clone()],
        build: [1; 20],
        accept_other_build: true,
        accept_difference: true,
        ..open()
    };
    t.s.start(options);
    assert!(round.with_extension("void").exists() && !round.exists());
    t.s.until(60, "both home", |s| {
        [ada, bob]
            .iter()
            .all(|p| s.players[*p].client.world_id() == Some(t.home) && *s.players[*p].client.state() == State::Playing)
    });
    t.s.run(30);
    assert!(t.s.players[ada].has("plank") >= planks);
    assert!(t.s.players[bob].has("peg") > 0);
    assert_eq!(t.travellers(), 0);
    assert_eq!(t.s.server().game().world.imbalance(), []);
}

#[test]
fn two_duos_share_the_ruins_and_return_independently() {
    let mut t = Trip::with("expedition-duos", 40);
    let (ada, bob) = (t.join("Ada"), t.join("Bob"));
    let (eve, kit) = (t.join_team("Eve", 1), t.join_team("Kit", 1));
    t.home = t.client(ada).world_id().unwrap();
    t.s.conjure(eve, &["peg"]);
    for who in [ada, bob] {
        t.s.players[who].client.ready(true);
    }
    t.s.until(30, "open destination", |s| s.players[eve].client.round_open());
    assert!(t.client(eve).party().unwrap().ready.is_empty());
    t.s.until(30, "first duo", |s| s.players[bob].client.round().is_some());
    let host = t.client(bob).world_id().unwrap();
    t.s.players[ada].notes.clear();
    for who in [eve, kit] {
        t.s.players[who].client.ready(true);
    }
    t.s.until(30, "both duos", |s| s.players.iter().all(|p| p.client.round().is_some()));
    assert_eq!(t.s.server().rounds().count(), 1);
    assert!(t.s.players.iter().all(|p| p.client.world_id() == Some(host)));
    let exit = t.round_map.places().iter().find(|p| p.kind == "exit").unwrap().x;
    t.s.until(10, "separate entrances", |s| {
        s.players[ada].client.me().pos.x == exit - 3000 && s.players[eve].client.me().pos.x == exit
    });
    assert!(!t.s.players[ada].notes.iter().any(|n| matches!(n, Note::Event(Event::Joined { team: TeamId(1), .. }))));
    t.s.until(10, "mates", |s| s.players.iter().all(|p| p.client.mates().len() == 1));
    assert_eq!(t.client(ada).mates()[0].name, "Bob");
    assert_eq!(t.client(eve).mates()[0].name, "Kit");
    let client = &mut t.s.players[ada].client;
    let pos = client.me().pos;
    client.handle([pos.x.into(), f64::from(pos.y) + 1600.0, pos.z.into()], [0.0, -1.0, 0.0], None, 0.05);
    assert!(client.point() && client.say("chest"));
    t.s.until(10, "team messages", |s| {
        let c = &s.players[bob].client;
        !c.said().is_empty() && !c.points().is_empty()
    });
    for other in [eve, kit] {
        assert!(t.client(other).said().is_empty() && t.client(other).points().is_empty());
    }
    for (entity, item, amount) in t.client(eve).round().unwrap().chests.clone() {
        t.s.act(ada, PlayerCommand::Take { entity, item, amount });
    }
    t.s.until(10, "empty chest for both", |s| s.players.iter().all(|p| p.client.round().unwrap().chests.is_empty()));

    t.kill();
    t.s.until(10, "broken lines", |s| *s.players[ada].client.state() == State::Connecting);
    t.s.until(60, "everyone back", |s| {
        s.players.iter().all(|p| {
            *p.client.state() == State::Playing && p.client.world_id() == Some(host) && p.client.round().is_some()
        })
    });
    assert!(t.client(eve).round().unwrap().chests.is_empty());
    let attacker = t.client(ada).player().unwrap();
    let victim = t.client(eve).player().unwrap();
    let round = t.s.server().rounds().next().unwrap().1.world.round().unwrap();
    assert!(round.same_group(attacker, t.client(bob).player().unwrap()));
    assert!(!round.same_group(attacker, victim));
    // Kit steps away from Eve. Ada approaches with her sword drawn.
    go(&mut t.s, kit, exit + 6000);
    t.s.act(ada, PlayerCommand::Draw {});
    for n in 0..1800 {
        if !t.client(ada).parcels().is_empty() {
            break;
        }
        let world = &t.s.server().rounds().next().unwrap().1.world;
        let at = |id| world.players().get(id).unwrap().pos;
        let (me, them) = (at(attacker), at(victim));
        let (x, z) = (f64::from(them.x - me.x), f64::from(them.z - me.z));
        let turn = (x.atan2(z) / std::f64::consts::TAU * 65536.0).round() as i32 as u16;
        let forward = if x.hypot(z) > 1150.0 { 127 } else { 0 };
        t.s.players[ada].client.send(PlayerCommand::Fight {
            seen: 0,
            yaw: -60000,
            pitch: 40000,
            turn,
            reach: 0,
            buttons: if n % 130 < 20 { ff_combat::POWER } else { 0 },
            right: ff_api::Axis::new(0),
            forward: ff_api::Axis::new(forward),
        });
        t.s.frame();
    }
    let struck = |who: usize, private: bool| {
        t.s.players[who].notes.iter().any(|n| matches!(n,
        Note::Event(Event::Struck { by, who, damage, .. }) if *by == attacker && *who == victim && (*damage > 0) == private))
    };
    assert!(struck(ada, true) && struck(eve, true) && struck(kit, false));
    let peg = t.s.players[ada].item("peg");
    let (&heap, pile) = t.client(ada).parcels().iter().next().unwrap();
    let count = pile.items.iter().find(|(i, _)| *i == peg).unwrap().1;
    let before = t.s.players[ada].has("peg");
    t.s.players[ada].client.send(walk(0, 0));
    t.s.run(120);
    t.s.act(ada, PlayerCommand::Sheathe {});
    t.s.act(ada, PlayerCommand::Take { entity: heap, item: peg, amount: count });
    go(&mut t.s, kit, exit);
    t.s.run(30);
    t.s.act(kit, PlayerCommand::Exit {});
    let home = t.home;
    let back = |p: &Player| p.client.world_id() == Some(home) && *p.client.state() == State::Playing;
    t.s.until(30, "one team home", |s| back(&s.players[kit]) && back(&s.players[eve]));
    assert_eq!(t.s.players[eve].has("peg"), 0);
    assert!(t.away(ada) && t.away(bob));
    assert!(!t.client(kit).round_open());
    for who in [ada, bob] {
        go(&mut t.s, who, exit);
        t.s.run(30);
        t.s.act(who, PlayerCommand::Exit {});
    }
    t.s.until(30, "all home", |s| s.players.iter().all(back) && s.server().rounds().count() == 0);
    t.s.until(10, "spoils", |s| s.players[ada].has("peg") == before + count);
    assert_eq!(
        t.s.server().ledger().unwrap().lines().filter(|l| matches!(l.state, LineState::Closed { .. })).count(),
        4
    );
    assert_eq!(t.s.server().game().world.imbalance(), []);
}

#[test]
fn a_missing_duo_does_not_hold_up_another_team() {
    let mut t = Trip::with("expedition-waiting", 50);
    let ada = t.join("Ada");
    let (eve, kit) = (t.join_team("Eve", 1), t.join_team("Kit", 1));
    let bob = t.join("Bob");
    t.home = t.client(ada).world_id().unwrap();
    for who in [ada, bob] {
        t.s.players[who].client.ready(true);
    }
    t.s.until(20, "two reserved places", |s| {
        s.server().game().world.trips().is_some_and(|x| x.travellers().count() == 2)
    });
    t.s.players.remove(bob);
    for who in [eve, kit] {
        t.s.players[who].client.ready(true);
    }
    t.s.until(20, "second team admitted", |s| [eve, kit].iter().all(|&i| s.players[i].client.round().is_some()));
    assert_eq!(t.travellers(), 4);
    assert_eq!(t.s.server().rounds().count(), 1);
    assert_eq!(t.s.server().rounds().next().unwrap().1.world.round().unwrap().groups(), 1);
    let home = t.home;
    t.s.until(45, "incomplete team back", |s| {
        s.players[ada].client.world_id() == Some(home) && *s.players[ada].client.state() == State::Playing
    });
    assert_eq!(t.travellers(), 2);
    assert!(t.away(eve) && t.away(kit));
    // A group which never entered can still join in the second half of the minute.
    t.s.players[ada].client.ready(true);
    t.s.until(20, "late arrival", |s| s.players[ada].client.round().is_some());
    assert_eq!(t.client(ada).world_id(), t.client(eve).world_id());
}

/// Eve sets off again and again, wishes for things while she goes, and breaks her line at once
/// or stays and talks on. She has no more than one round at a time, and neither gains nor
/// loses anything. The server serves Ada all the while.
#[test]
fn whoever_sets_off_again_and_again_gains_nothing() {
    let mut t = Trip::new("expedition-loop");
    t.join("Ada");
    let map = ff_base::StateHash::of(&t.round_map.to_pack());
    let mut bag = None;
    for turn in 0..4 {
        let mut eve = Raw::join(&mut t.s, "Eve", 1);
        let person = |t: &Trip| t.s.server().game().person("Eve").map(|p| (p.player, p.done)).unwrap();
        let (id, mut number) = person(&t);
        let peg = t.s.players[0].conjuring("peg");
        if turn == 0 {
            number += 1;
            eve.command(number, peg.clone());
            t.s.run(60);
            // A map that is not the server's, and a wish that is taken back.
            eve.say(&ClientMessage::Ready { yes: true, map: ff_base::StateHash([7; 16]), wants: 0 });
            t.s.run(5);
            eve.say(&ClientMessage::Ready { yes: false, map, wants: 0 });
            t.s.run(5);
            assert_eq!((t.travellers(), t.s.server().rounds().count()), (0, 0));
        }
        let slots = |t: &Trip| t.s.server().game().world.players().get(id).unwrap().bag.slots().to_vec();
        let before = bag.get_or_insert_with(|| slots(&t)).clone();
        assert_eq!(slots(&t), before, "{turn}");
        eve.say(&ClientMessage::Ready { yes: true, map, wants: 200 });
        for _ in 0..200 {
            eve.say(&ClientMessage::Ready { yes: true, map, wants: 200 });
        }
        t.s.until(20, "departure", |s| s.server().game().world.trips().is_some_and(|x| x.travellers().count() == 1));
        if turn % 2 == 0 {
            for _ in 0..40 {
                number += 1;
                eve.command(number, peg.clone());
            }
            for _ in 0..60 {
                t.s.frame();
                eve.poll();
                assert!(t.s.server().rounds().count() <= 1);
            }
            // What comes after the departure on the old line changes nothing.
            assert!(eve.over);
            assert_eq!(eve.heard.iter().filter(|m| matches!(m, ServerMessage::Welcome { .. })).count(), 1);
        }
        drop(eve);
        t.s.until(90, "home again", |s| {
            assert!(s.server().rounds().count() <= 1);
            s.server().rounds().count() == 0 && s.server().game().world.trips().unwrap().travellers().count() == 0
        });
        assert_eq!(t.s.server().game().world.imbalance(), []);
    }
    let plank = t.s.players[0].conjuring("plank");
    assert_eq!(t.s.attempt(0, plank), Ok(()));
}

/// The world stops in good order and opens again: as it is, or as it was at this step.
fn again(t: &mut Trip, recover_to: Option<u64>) {
    let listen = t.s.server().address();
    t.s.server.take().unwrap().stop().unwrap();
    let round_maps = vec![t.round_map.clone()];
    t.s.start(Options { listen, round_maps, recover_to, recover_only_there: recover_to.is_some(), ..open() });
    t.s.run(60);
    t.s.until(60, "an answer", |s| s.players.iter().all(|p| *p.client.state() == State::Playing));
}

fn newest(t: &Trip) -> u64 {
    ff_save::moments(&t.s.folder.0)[0].step
}

/// Whoever goes back to an older save of their home has what they had then, and the trips since then
/// bring nothing on top: neither one that is still under way nor one that is over.
#[test]
fn going_back_behind_a_trip_gives_nothing_twice() {
    let mut t = Trip::with("expedition-back", 4);
    let ada = t.join("Ada");
    t.home = t.client(ada).world_id().unwrap();
    t.s.conjure(ada, &["plank"]);
    again(&mut t, None);
    let (before, planks) = (newest(&t), t.s.players[ada].has("plank"));
    let all = |t: &Trip| t.client(ada).bag().values().map(|n| u64::from(*n)).sum::<u64>();
    let bag = all(&t);
    let go_there = |t: &mut Trip| {
        t.s.players[ada].client.ready(true);
        t.s.until(60, "a round", |s| s.players[ada].client.round().is_some());
    };
    let over = |s: &Stage| s.server().ledger().unwrap().lines().all(|l| l.state != (LineState::Open {}));

    // She is over there with the planks.
    go_there(&mut t);
    assert_eq!(t.s.players[ada].has("plank"), planks);
    again(&mut t, Some(before));
    assert!(t.at_home(ada));
    assert_eq!((all(&t), t.travellers()), (bag, 0));
    t.s.until(90, "the end of the trip", over);
    t.s.run(120);
    assert_eq!(all(&t), bag, "what she took along on a trip that never was");

    // Now she gets out with something from the chest.
    go_there(&mut t);
    again(&mut t, None);
    let on_the_way = newest(&t);
    assert!(t.away(ada));
    t.s.until(20, "a chest", |s| s.players[ada].client.round().is_some_and(|r| !r.chests.is_empty()));
    assert_eq!(use_key(&mut t, ada), Use::Loot);
    t.s.until(20, "loot", |s| s.players[ada].client.bag().values().map(|n| u64::from(*n)).sum::<u64>() > bag);
    let exit = t.round_map.places().iter().find(|p| p.kind == "exit").unwrap().x;
    go(&mut t.s, ada, exit);
    take_the_exit(&mut t, ada);
    t.s.until(60, "home", |s| {
        s.players[ada].client.world_id() == Some(t.home) && *s.players[ada].client.state() == State::Playing
    });
    t.s.until(60, "the end of the trip", over);
    t.s.run(60);
    let rich = all(&t);
    assert!(rich > bag);

    // Back to when she was away: the ledger knows how it ended, and she gets that once.
    again(&mut t, Some(on_the_way));
    t.s.until(60, "home", |s| {
        s.players[ada].client.world_id() == Some(t.home) && *s.players[ada].client.state() == State::Playing
    });
    t.s.run(120);
    assert_eq!((all(&t), t.travellers()), (rich, 0));
    // And back to before all of it, further than the last time: nothing of it is left.
    again(&mut t, None);
    let before = ff_save::moments(&t.s.folder.0).into_iter().map(|m| m.step).find(|s| *s <= before).unwrap();
    again(&mut t, Some(before));
    t.s.run(120);
    assert!(all(&t) <= bag && t.travellers() == 0);
    assert_eq!(t.s.server().game().world.imbalance(), []);
}
