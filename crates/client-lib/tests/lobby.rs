//! From the main menu into a world, with real servers and a player's own files.

#[path = "../../server/tests/common/mod.rs"]
mod common;

use common::Folder;
use ff_api::{Axis, PlayerCommand};
use ff_client_core::{Client, State};
use ff_game::{Known, Lobby};
use ff_menus::{Door, Menus, Screen};
use ff_terrain::{Map, Pack, Place};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, Instant};

const PICTURE_US: u64 = 5_000;

/// Every new world looks for a port from the same place, so the tests share them. One that counts
/// on getting its port back takes them alone, or another test's world is there first.
static PORTS: RwLock<()> = RwLock::new(());

fn shared_ports() -> RwLockReadGuard<'static, ()> {
    PORTS.read().unwrap_or_else(PoisonError::into_inner)
}

fn all_ports() -> RwLockWriteGuard<'static, ()> {
    PORTS.write().unwrap_or_else(PoisonError::into_inner)
}

/// The computer of one player.
struct Home {
    lobby: Lobby,
    game: Option<Client>,
}

fn lobby(folder: PathBuf) -> Lobby {
    let content = Arc::new(ff_client_core::content().unwrap());
    let land = Arc::new(Map::test_map(&content));
    let mut pack = Pack::read(&land.to_pack()).unwrap();
    let from = land.start(ff_api::TeamId(0));
    pack.places.push(Place { kind: "entrance".into(), x: from.x, z: from.z + 40_000 });
    let shelf = Arc::new(Map::from_pack(&content, &pack.write()).unwrap());
    Lobby::new(folder, content, land).unwrap().with_shelf_land(shelf)
}

impl Home {
    fn new(folder: &Folder, who: &str) -> Self {
        let mut home = Self { lobby: lobby(folder.0.join(who)), game: None };
        assert_eq!(home.send(json!({"do": "rename_player", "name": who})), json!({"ok": true}));
        home
    }

    fn send(&mut self, wish: Value) -> Value {
        self.lobby.send(&wish)
    }

    fn link(&self) -> Value {
        self.lobby.ask(&json!({"ask": "link"}))
    }

    fn worlds(&self) -> Vec<Value> {
        self.lobby.ask(&json!({"ask": "start"}))["worlds"].as_array().unwrap().clone()
    }

    fn picture(&mut self) {
        if let Some(game) = self.lobby.update(PICTURE_US) {
            assert!(self.game.replace(game).is_none());
        }
        if let Some(game) = &mut self.game {
            game.update(PICTURE_US);
        }
    }

    fn game(&self) -> &Client {
        self.game.as_ref().unwrap()
    }

    /// The line that this player gives to friends, as the settings copy it.
    fn invitation(&mut self) -> String {
        let mut known = Known::new("en").unwrap();
        let door = known.door(self.game.as_mut().unwrap());
        door.ask(&json!({"ask": "invite"}))["line"].as_str().unwrap().to_owned()
    }

    /// A private home: invites `who` and gives the line for them alone.
    fn invite(&mut self, who: &str) -> String {
        assert_eq!(self.wish(json!({"do": "invite", "name": who})), json!({"ok": true}));
        let start = Instant::now();
        loop {
            let mut known = Known::new("en").unwrap();
            let about = known.door(self.game.as_mut().unwrap()).ask(&json!({"ask": "invite"}));
            let mine = about["invited"].as_array().into_iter().flatten().find(|i| i["name"] == who);
            if let Some(line) = mine.and_then(|i| i["line"].as_str()) {
                assert_eq!(about["line"], "", "the team's code opens nothing here");
                return line.to_owned();
            }
            assert!(start.elapsed() < Duration::from_secs(30), "no invitation for {who}");
            self.picture();
            std::thread::sleep(Duration::from_micros(PICTURE_US));
        }
    }

    /// Waits until the friends page tells this about somebody who has been here.
    fn until_guest(&mut self, who: &str, right: (bool, bool, bool)) {
        let start = Instant::now();
        loop {
            let mut known = Known::new("en").unwrap();
            let about = known.door(self.game.as_mut().unwrap()).ask(&json!({"ask": "invite"}));
            let one = about["people"].as_array().into_iter().flatten().find(|p| p["name"] == who);
            let told = |key: &str| one.and_then(|p| p[key].as_bool());
            if (told("store"), told("dismantle"), told("trade")) == (Some(right.0), Some(right.1), Some(right.2)) {
                return;
            }
            assert!(start.elapsed() < Duration::from_secs(30), "{who} is not told as {right:?}: {about}");
            self.picture();
            std::thread::sleep(Duration::from_micros(PICTURE_US));
        }
    }

    /// Something for the menus of the running game.
    fn wish(&mut self, wish: Value) -> Value {
        let mut known = Known::new("en").unwrap();
        known.door(self.game.as_mut().unwrap()).send(&wish)
    }

    fn leave(&mut self) {
        self.game = None;
        self.lobby.leave();
    }
}

/// Lets time pass for all until it is so.
#[track_caller]
fn until(homes: &mut [&mut Home], what: &str, so: impl Fn(&[&mut Home]) -> bool) {
    let start = Instant::now();
    while !so(homes) {
        assert!(start.elapsed() < Duration::from_secs(30), "never: {what}. {}", homes[homes.len() - 1].link());
        homes.iter_mut().for_each(|h| h.picture());
        std::thread::sleep(Duration::from_micros(PICTURE_US));
    }
}

/// Where Ada's only world listened last.
fn port(folder: &Folder) -> u16 {
    let book = std::fs::read(folder.0.join("Ada/worlds.json")).unwrap();
    serde_json::from_slice::<Value>(&book).unwrap()["worlds"][0]["port"].as_u64().unwrap() as u16
}

fn new_world(name: &str, open: bool) -> Value {
    json!({"do": "start_world", "name": name, "friends": true, "open": open})
}

/// The host finds this computer in its own network; for a test the way inside is enough.
fn nearby(line: &str) -> String {
    format!("127.0.0.1:{}", line.split_once(':').unwrap().1)
}

#[test]
fn friends_play_in_a_world_of_our_own() {
    let _ports = all_ports();
    let folder = Folder::new("lobby-friends");
    let (mut ada, mut bob) = (Home::new(&folder, "Ada"), Home::new(&folder, "Bob"));
    assert_eq!(ada.send(new_world("Mill valley", false)), json!({"ok": true}));
    assert_eq!((ada.link()["state"].clone(), ada.link()["name"].clone()), (json!("connecting"), json!("Mill valley")));
    // The way in tells each step it has really got to, never one back, and none once in.
    let steps = std::cell::RefCell::new(vec![ada.link()["step"].as_u64().expect("a step while coming in")]);
    until(&mut [&mut ada], "Ada plays", |h| {
        // Once the game has the world, the lobby is asked no more.
        if h[0].game.is_none() {
            steps.borrow_mut().extend(h[0].link()["step"].as_u64());
        }
        h[0].game.is_some()
    });
    let steps = steps.into_inner();
    assert!(steps.windows(2).all(|two| two[0] <= two[1]) && steps.iter().all(|s| *s <= 4), "{steps:?}");
    until(&mut [&mut ada], "a code", |h| h[0].game().join_code().is_some());

    let line = ada.invitation();
    let join = |line: &str| json!({"do": "join_world", "invitation": line});
    // Without the code there is no place in a world for one team.
    let no_code = nearby(line.rsplit_once('/').unwrap().0);
    assert_eq!(bob.send(join(&no_code)), json!({"ok": true}));
    until(&mut [&mut ada, &mut bob], "Bob is told", |h| h[1].link()["state"] == "ended");
    let why = bob.link()["text"].as_str().unwrap().to_owned();
    assert!(why.contains("join code"), "{why}");
    assert_eq!((&bob.link()["why"], &bob.link()["before"]), (&json!("needs_code"), &json!(false)));

    // The whole line lets Bob into the same team, and the world is in the list only once.
    assert_eq!(bob.send(join(&nearby(&line))), json!({"ok": true}));
    until(&mut [&mut ada, &mut bob], "both see each other", |h| {
        h[1].game.is_some() && (0..2).all(|n| h[n].game().others().len() == 1)
    });
    assert_eq!(ada.game().team(), bob.game().team());
    assert_eq!((bob.worlds().len(), &bob.worlds()[0]["name"]), (1, &json!("Mill valley")));
    let teams = bob.game().world().unwrap().1;
    assert_eq!(teams.iter().map(|t| (t.members, t.online)).collect::<Vec<_>>(), [(1, 1)], "before Bob came in");

    // Ada goes home, and so does the world. Bob's game says so and keeps trying.
    ada.leave();
    assert_eq!(ada.link()["state"], "");
    until(&mut [&mut bob], "Bob's line is broken", |h| *h[0].game().state() == State::Connecting);
    until(&mut [&mut bob], "it says when it tries again", |h| h[0].game().next_try_s().is_some());

    assert!(bob.game().came_in() && bob.game().end().is_none());

    // It comes back at the same address, so Bob is in it again without doing anything.
    let id = ada.worlds()[0]["id"].clone();
    assert_eq!(ada.send(json!({"do": "play_world", "world": id})), json!({"ok": true}));
    until(&mut [&mut ada, &mut bob], "both play again", |h| {
        h.iter().all(|h| h.game.as_ref().is_some_and(|g| *g.state() == State::Playing && g.others().len() == 1))
    });
    assert_eq!(ada.invitation(), line);
    assert!(ada.lobby.problem().is_none());

    // After a restart of Bob's computer the list still knows the world and who Bob is in it.
    drop(bob);
    let mut bob = Home { lobby: lobby(folder.0.join("Bob")), game: None };
    let id = bob.worlds()[0]["id"].clone();
    assert_eq!(bob.send(json!({"do": "play_world", "world": id})), json!({"ok": true}));
    until(&mut [&mut ada, &mut bob], "Bob is back", |h| h[1].game.is_some());
    assert_eq!(ada.game().team(), bob.game().team());
}

/// Two private homes and a shared world on one computer, and a friend of one of them: after every restart each
/// has its own people where they were, and stays the kind of world that it is.
#[test]
fn private_homes_and_a_shared_world_stay_apart() {
    let _ports = all_ports();
    let folder = Folder::new("lobby-private");
    let (mut ada, mut bob, mut eve) = (Home::new(&folder, "Ada"), Home::new(&folder, "Bob"), Home::new(&folder, "Eve"));
    let private = |name: &str| json!({"do": "start_world", "name": name, "friends": true, "private": true});
    let join = |line: &str| json!({"do": "join_world", "invitation": line});
    let kind = |home: &Home, id: usize| {
        let world = home.worlds().into_iter().find(|w| w["id"] == id).unwrap();
        (world["name"].clone(), world["private"].clone())
    };
    let mut homes = vec![];
    for (n, wish) in [private("Ours"), private("Mine"), new_world("Shared", true)].into_iter().enumerate() {
        assert_eq!(ada.send(wish), json!({"ok": true}));
        until(&mut [&mut ada], "a code", |h| h[0].game.as_ref().is_some_and(|g| g.join_code().is_some()));
        assert_eq!(ada.game().is_private(), n < 2);
        if n == 0 {
            let line = nearby(&ada.invite("Bob"));
            // Without the code nobody gets in, as there is never a second team.
            assert_eq!(eve.send(join(line.rsplit_once('/').unwrap().0)), json!({"ok": true}));
            until(&mut [&mut ada, &mut eve], "Eve is told", |h| h[1].link()["state"] == "ended");
            assert_eq!(eve.link()["why"], "needs_code");
            assert_eq!(bob.send(join(&line)), json!({"ok": true}));
            until(&mut [&mut ada, &mut bob], "both see each other", |h| {
                h[1].game.is_some() && (0..2).all(|n| h[n].game().others().len() == 1)
            });
            assert_eq!(kind(&bob, 1), (json!("Ours"), json!(true)), "a friend's book learns it at the door");
            // What the guest may do is shown on the friends page, and changed there.
            ada.until_guest("Bob", (true, true, true));
            let set = json!({"do": "set_rights", "name": "Bob", "store": false, "dismantle": false, "trade": true});
            assert_eq!(ada.wish(set), json!({"ok": true}));
            ada.until_guest("Bob", (false, false, true));
            bob.leave();
        }
        // So far in each, as a mark.
        let begin = ada.game().me().pos.z;
        let walk =
            |f| PlayerCommand::Move { right: Axis::new(0), forward: Axis::new(f), turn: 0, jump: false, sprint: false };
        ada.game.as_mut().unwrap().send(walk(127));
        let far = 1500 * (n as i32 + 1);
        until(&mut [&mut ada], "Ada walks", |h| (h[0].game().me().pos.z - begin).abs() > far);
        ada.game.as_mut().unwrap().send(walk(0));
        let from = Instant::now();
        until(&mut [&mut ada], "Ada stands", |_| from.elapsed() > Duration::from_millis(700));
        homes.push((ada.game().world_id(), ada.game().me().pos));
        ada.leave();
    }
    assert!(homes[0].0 != homes[1].0 && homes[1].0 != homes[2].0 && homes[0].0 != homes[2].0);
    drop((ada, bob));

    // A private home is on the land from the shelf. A game without that pack does not open it, and says so.
    let content = Arc::new(ff_client_core::content().unwrap());
    let land = Arc::new(Map::test_map(&content));
    let mut bare = Home { lobby: Lobby::new(folder.0.join("Ada"), content, land).unwrap(), game: None };
    bare.send(json!({"do": "play_world", "world": 1}));
    until(&mut [&mut bare], "the land is missing", |h| h[0].link()["state"] == "ended");
    assert!(bare.link().to_string().contains("not in this game"), "{}", bare.link());
    drop(bare);

    // Whatever the book says: a private home is none for others, and a shared world stays open.
    for file in ["worlds.json", "worlds.second.json"] {
        let path = folder.0.join("Ada").join(file);
        let mut book: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        for (n, private) in [false, true, true].into_iter().enumerate() {
            book["worlds"][n]["private"] = json!(private);
        }
        std::fs::write(path, serde_json::to_vec(&book).unwrap()).unwrap();
    }
    for round in 0..2 {
        let mut ada = Home { lobby: lobby(folder.0.join("Ada")), game: None };
        for n in [2, 0, 1] {
            let saved = ada.lobby.ask(&json!({"ask": "saved", "world": n + 1}));
            assert!(saved["minutes"].as_u64().is_some_and(|m| m < 10), "{saved}");
            assert_eq!(ada.send(json!({"do": "play_world", "world": n + 1})), json!({"ok": true}));
            until(&mut [&mut ada], "Ada is back", |h| h[0].game.as_ref().is_some_and(|g| !g.slots().is_empty()));
            let (id, pos) = homes[n];
            assert_eq!(ada.game().world_id(), id);
            let now = ada.game().me().pos;
            let off = (now.x - pos.x).abs().max((now.z - pos.z).abs());
            assert!(off < 300, "world {n}, round {round}: {now:?}, not {pos:?}");
            assert_eq!(kind(&ada, n + 1), (json!(["Ours", "Mine", "Shared"][n]), json!(n < 2)));
            if n == 0 {
                // Bob goes on as who he was, without the invitation.
                let mut bob = Home { lobby: lobby(folder.0.join("Bob")), game: None };
                assert_eq!(bob.send(json!({"do": "play_world", "world": 1})), json!({"ok": true}));
                until(&mut [&mut ada, &mut bob], "Bob is back", |h| {
                    h[1].game.is_some() && h[0].game().others().len() == 1
                });
                assert_eq!((bob.game().world_id(), bob.game().team()), (id, ada.game().team()));
                assert_eq!(bob.lobby.ask(&json!({"ask": "saved", "world": 1})), json!({"minutes": null}));
            }
            ada.leave();
        }
    }
}

/// The invitation names every way to the host. A friend for whom the first leads nowhere, as the
/// address at home does from another house, comes in by the next one, and comes back that way.
#[test]
fn a_friend_comes_in_by_the_second_address() {
    let _ports = all_ports();
    let folder = Folder::new("lobby-places");
    let (mut ada, mut bob) = (Home::new(&folder, "Ada"), Home::new(&folder, "Bob"));
    ada.send(new_world("Mill valley", false));
    until(&mut [&mut ada], "a code", |h| h[0].game.as_ref().is_some_and(|g| g.join_code().is_some()));
    // Nothing answers at the first one.
    let line = nearby(&ada.invitation()).replacen("127.0.0.1:", "127.0.0.1:9,127.0.0.1:", 1);
    assert_eq!(bob.send(json!({"do": "join_world", "invitation": line})), json!({"ok": true}));
    until(&mut [&mut ada, &mut bob], "Bob is in", |h| h[1].game.is_some() && h[0].game().others().len() == 1);
    assert_eq!(ada.game().team(), bob.game().team());

    ada.leave();
    until(&mut [&mut bob], "Bob's line is broken", |h| *h[0].game().state() == State::Connecting);
    let id = ada.worlds()[0]["id"].clone();
    ada.send(json!({"do": "play_world", "world": id}));
    until(&mut [&mut ada, &mut bob], "Bob is back", |h| {
        h[0].game.is_some() && *h[1].game().state() == State::Playing && h[0].game().others().len() == 1
    });
}

/// Ada begins alone, lets friends in while playing, sends Bob out and back in, and shuts the world.
#[test]
fn a_world_is_opened_and_shut_while_it_is_played() {
    let _ports = all_ports();
    let folder = Folder::new("lobby-while");
    let (mut ada, mut bob) = (Home::new(&folder, "Ada"), Home::new(&folder, "Bob"));
    ada.send(json!({"do": "start_world", "name": "Mill valley", "friends": false, "open": false}));
    until(&mut [&mut ada], "a code", |h| h[0].game.as_ref().is_some_and(|g| g.join_code().is_some()));
    assert_eq!(ada.invitation(), "", "nobody may come in yet");
    assert_eq!(ada.wish(json!({"do": "let_friends_in", "friends": true})), json!({"ok": true}));
    let line = ada.invitation();
    let join = |line: &str| json!({"do": "join_world", "invitation": nearby(line)});
    bob.send(join(&line));
    until(&mut [&mut ada, &mut bob], "Bob is in", |h| {
        assert_eq!(*h[0].game().state(), State::Playing, "Ada notices nothing");
        h[1].game.is_some() && h[0].game().others().len() == 1
    });
    let who = bob.game().player();
    // Bob's list knows every way to Ada from now on, the one that led there first.
    until(&mut [&mut ada, &mut bob], "Bob's game is told", |h| h[1].game().address() == h[0].game().address());
    assert!(bob.lobby.problem().is_none());
    let book: Value = serde_json::from_slice(&std::fs::read(folder.0.join("Bob/worlds.json")).unwrap()).unwrap();
    let kept = book["worlds"][0]["address"].as_str().unwrap().to_owned();
    assert!(kept.starts_with("127.0.0.1:") && kept.ends_with(&bob.game().address()), "{kept}");

    assert_eq!(bob.wish(json!({"do": "send_out", "name": "Ada"})), json!({"refused": "not_possible_here"}));
    assert_eq!(ada.wish(json!({"do": "send_out", "name": "Bob"})), json!({"ok": true}));
    until(&mut [&mut ada, &mut bob], "Bob is out", |h| h[1].game().end().is_some());
    bob.leave();
    until(&mut [&mut ada], "a new code", |h| !line.ends_with(h[0].game().join_code().unwrap()));
    bob.send(join(&line));
    until(&mut [&mut ada, &mut bob], "the old invitation is no good", |h| h[1].link()["state"] == "ended");
    assert_eq!(bob.link()["why"], "code");
    // Bob has another computer now, which knows nothing.
    let mut bob = Home { lobby: lobby(folder.0.join("Bob's new one")), game: None };
    bob.send(json!({"do": "rename_player", "name": "Bob"}));
    std::thread::sleep(Duration::from_secs(1)); // a wrong code costs that
    bob.send(join(&ada.invitation()));
    until(&mut [&mut ada, &mut bob], "Bob is back", |h| h[1].game.is_some());
    assert_eq!(bob.game().player(), who);

    ada.wish(json!({"do": "let_friends_in", "friends": false}));
    until(&mut [&mut ada, &mut bob], "Bob's line ends", |h| *h[1].game().state() == State::Connecting);
    assert_eq!(ada.invitation(), "");
    ada.leave();
    assert_eq!(ada.worlds()[0]["friends"], false, "the list keeps it");
}

#[test]
fn others_found_a_team_in_an_open_world() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-open");
    let (mut ada, mut eve) = (Home::new(&folder, "Ada"), Home::new(&folder, "Eve"));
    ada.send(new_world("Fair", true));
    until(&mut [&mut ada], "a code", |h| h[0].game.as_ref().is_some_and(|g| g.join_code().is_some()));
    let line = nearby(&ada.invitation());
    eve.send(json!({"do": "join_world", "invitation": line.rsplit_once('/').unwrap().0}));
    until(&mut [&mut ada, &mut eve], "Eve plays", |h| h[1].game.is_some());
    assert_ne!(ada.game().team(), eve.game().team());
}

#[test]
fn a_way_in_can_be_given_up() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-stop");
    let mut ada = Home::new(&folder, "Ada");
    // Nobody listens there.
    let line = format!("127.0.0.1:9#{}", "ab".repeat(32));
    assert_eq!(ada.send(json!({"do": "join_world", "invitation": line})), json!({"ok": true}));
    until(&mut [&mut ada], "it waits for the next try", |h| h[0].link()["wait_s"].as_f64() > Some(0.0));
    assert_eq!(ada.send(json!({"do": "stop_joining"})), json!({"ok": true}));
    assert_eq!(ada.link()["state"], "");
    // Our own as well, even while it opens; and it is there afterwards.
    ada.send(new_world("Mill", false));
    ada.send(json!({"do": "stop_joining"}));
    let id = ada.worlds().iter().find(|w| w["name"] == "Mill").unwrap()["id"].clone();
    ada.send(json!({"do": "play_world", "world": id}));
    until(&mut [&mut ada], "Ada plays", |h| h[0].game.is_some());
}

#[test]
fn damaged_files_are_told_and_kept() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-damage");
    let mut ada = Home::new(&folder, "Ada");
    ada.send(new_world("Mill", false));
    until(&mut [&mut ada], "Ada plays", |h| h[0].game.is_some());
    ada.leave();
    // It is still being saved when Ada comes back at once, and waits for that.
    let again = json!({"do": "play_world", "world": ada.worlds()[0]["id"]});
    ada.send(again.clone());
    until(&mut [&mut ada], "Ada plays again", |h| h[0].game.is_some());
    ada.leave();
    drop(ada);
    let mut ada = Home { lobby: lobby(folder.0.join("Ada")), game: None };
    let world = folder.0.join("Ada/worlds").join(ada.worlds()[0]["id"].to_string());
    for file in std::fs::read_dir(&world).unwrap().map(|f| f.unwrap().path()).filter(|f| f.is_file()) {
        std::fs::write(file, b"nothing").unwrap();
    }
    ada.send(again);
    until(&mut [&mut ada], "it is told", |h| h[0].link()["state"] == "ended");
    assert_ne!(ada.link()["text"], "");

    let book = folder.0.join("Ada/worlds.json");
    drop(ada);
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&book.metadata().unwrap().permissions()) & 0o777, 0o600);
    let second = folder.0.join("Ada/worlds.second.json");
    let good = std::fs::read(&book).unwrap();
    #[cfg(unix)]
    assert_eq!(std::os::unix::fs::PermissionsExt::mode(&second.metadata().unwrap().permissions()) & 0o777, 0o600);
    std::fs::write(&book, b"{").unwrap();
    let mut ada = Home { lobby: lobby(folder.0.join("Ada")), game: None };
    assert_eq!(ada.worlds()[0]["name"], "Mill", "the second book serves");
    assert_eq!(std::fs::read(folder.0.join("Ada/worlds.damaged.json")).unwrap(), b"{");
    assert_eq!(ada.send(json!({"do": "rename_player", "name": "Ada"}))["ok"], true);
    drop(ada);
    assert_eq!(std::fs::read(&book).unwrap(), good, "both are whole again");

    // One that only can't be read now is left alone.
    let content = Arc::new(ff_client_core::content().unwrap());
    let land = Arc::new(Map::test_map(&content));
    std::fs::remove_file(&book).unwrap();
    std::fs::create_dir(&book).unwrap();
    assert!(Lobby::new(folder.0.join("Ada"), content.clone(), land.clone()).is_err());
    std::fs::remove_dir(&book).unwrap();

    std::fs::write(&book, b"{").unwrap();
    std::fs::write(&second, b"{").unwrap();
    assert!(Lobby::new(folder.0.join("Ada"), content, land).is_err());
    assert_eq!(std::fs::read(&book).unwrap(), b"{", "nobody wrote over it");
}

#[test]
fn the_main_menu_draws_with_it() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-menu");
    let mut ada = Home::new(&folder, "Ada");
    ada.send(new_world("Mill valley", false));
    ada.send(json!({"do": "stop_joining"}));
    let mut menus = Menus::new(&ada.lobby);
    menus.open(Screen::Start);
    let mut draw = |menus: &mut Menus, events| menus.frame(&mut ada.lobby, [1280, 720], 1.0, events).textures.clear();
    (0..6).for_each(|_| draw(&mut menus, vec![]));
    let pos = menus.place_of("My worlds").unwrap().center();
    draw(&mut menus, vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        let (button, modifiers) = (egui::PointerButton::Primary, egui::Modifiers::NONE);
        draw(&mut menus, vec![egui::Event::PointerButton { pos, button, pressed, modifiers }]);
    }
    (0..6).for_each(|_| draw(&mut menus, vec![]));
    assert!(menus.place_of("Mill valley").is_some());
}

/// The way in without a click, for the engine's runs by themselves.
#[test]
fn the_first_world_opens_by_itself_and_again() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-first");
    let mut ada = Home { lobby: lobby(folder.0.join("Ada")), game: None };
    assert!(ada.lobby.first());
    until(&mut [&mut ada], "a new world", |h| h[0].game.is_some());
    ada.leave();
    assert!(ada.lobby.first());
    until(&mut [&mut ada], "the same world", |h| h[0].game.is_some());
    assert_eq!(ada.worlds().len(), 1);
}

#[test]
fn a_new_name_counts_for_new_worlds() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-name");
    let mut ada = Home::new(&folder, "Ada");
    ada.send(new_world("Mill", false));
    until(&mut [&mut ada], "Ada plays", |h| h[0].game.is_some());
    ada.leave();
    ada.send(json!({"do": "rename_player", "name": "Ada of the hill"}));
    let id = ada.worlds()[0]["id"].clone();
    ada.send(json!({"do": "play_world", "world": id}));
    until(&mut [&mut ada], "Ada is known in the old world", |h| h[0].game.is_some());
}

#[test]
fn a_start_that_was_cut_off_is_no_world_yet() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-cut");
    let mut ada = Home::new(&folder, "Ada");
    let world = folder.0.join("Ada/worlds/1");
    std::fs::create_dir_all(&world).unwrap();
    std::fs::write(world.join("lock"), b"").unwrap();
    ada.send(new_world("Mill", false));
    until(&mut [&mut ada], "Ada plays", |h| h[0].game.is_some());
}

#[test]
fn a_lost_book_never_mixes_two_worlds() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-lost");
    let mut ada = Home::new(&folder, "Ada");
    ada.send(new_world("Mill", false));
    until(&mut [&mut ada], "Ada plays", |h| h[0].game.is_some());
    ada.leave();
    drop(ada);
    // There are two, and one is enough.
    std::fs::remove_file(folder.0.join("Ada/worlds.json")).unwrap();
    let ada = Home { lobby: lobby(folder.0.join("Ada")), game: None };
    assert_eq!(ada.worlds()[0]["name"], "Mill");
    drop(ada);
    std::fs::remove_file(folder.0.join("Ada/worlds.second.json")).unwrap();
    let mut ada = Home::new(&folder, "Ada");
    ada.send(new_world("Second", false));
    until(&mut [&mut ada], "Ada plays in a new one", |h| h[0].game.is_some());
    assert_eq!(ada.worlds()[0]["id"], 2);
}

#[test]
fn only_one_game_at_a_time_keeps_the_book() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-twice");
    let ada = Home::new(&folder, "Ada");
    let content = Arc::new(ff_client_core::content().unwrap());
    let land = Arc::new(Map::test_map(&content));
    let second = Lobby::new(folder.0.join("Ada"), content, land);
    assert_eq!(second.err().unwrap(), "The game is running already.");
    drop(ada);
    lobby(folder.0.join("Ada"));
}

#[test]
fn leaving_never_holds_up_the_picture() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-quick");
    let (mut ada, mut bob) = (Home::new(&folder, "Ada"), Home::new(&folder, "Bob"));
    ada.send(new_world("Mill", false));
    until(&mut [&mut ada], "a code", |h| h[0].game.as_ref().is_some_and(|g| g.join_code().is_some()));
    bob.send(json!({"do": "join_world", "invitation": nearby(&ada.invitation())}));
    until(&mut [&mut ada, &mut bob], "Bob plays", |h| h[1].game.is_some());
    // Bob's game hangs, so it never answers the goodbye.
    let quick = |what: &str, work: &mut dyn FnMut()| {
        let start = Instant::now();
        work();
        assert!(start.elapsed() < Duration::from_millis(100), "{what} took {:?}", start.elapsed());
    };
    quick("leaving", &mut || ada.leave());
    // Neither does a name that has to be looked up.
    let line = format!("nobody.invalid:4020#{}", "ab".repeat(32));
    quick("a name", &mut || drop(ada.send(json!({"do": "join_world", "invitation": line}))));
    until(&mut [&mut ada], "it is told", |h| h[0].link()["state"] == "ended");
    assert!(ada.link()["text"].as_str().unwrap().contains("nobody.invalid"));
}

#[test]
fn alone_nobody_finds_our_world() {
    let _ports = all_ports();
    let folder = Folder::new("lobby-alone");
    let mut ada = Home::new(&folder, "Ada");
    ada.send(json!({"do": "start_world", "name": "Mill"}));
    until(&mut [&mut ada], "a code", |h| h[0].game.as_ref().is_some_and(|g| g.join_code().is_some()));
    assert_eq!(ada.invitation(), "");
    let first = port(&folder);
    // If it listened for others, too, nobody else could have this port there. Where a system lets
    // both have it, this says nothing.
    let elsewhere = std::net::Ipv4Addr::new(127, 0, 0, 2);
    #[cfg(target_os = "linux")]
    assert!(std::net::UdpSocket::bind((elsewhere, first)).is_ok());
    ada.leave();

    // Ada thinks again, and the way in is there.
    let id = ada.worlds()[0]["id"].clone();
    assert_eq!(ada.send(json!({"do": "let_friends_in", "world": id, "friends": true})), json!({"ok": true}));
    ada.send(json!({"do": "play_world", "world": id}));
    until(&mut [&mut ada], "a code", |h| h[0].game.as_ref().is_some_and(|g| g.join_code().is_some()));
    assert_ne!(ada.invitation(), "");
    #[cfg(target_os = "linux")]
    assert!(std::net::UdpSocket::bind((elsewhere, port(&folder))).is_err());
}

fn copy(from: &std::path::Path, to: &std::path::Path) {
    let _ = std::fs::remove_dir_all(to);
    std::fs::create_dir_all(to).unwrap();
    for file in std::fs::read_dir(from).unwrap().map(|f| f.unwrap().path()).filter(|f| f.is_file()) {
        std::fs::copy(&file, to.join(file.file_name().unwrap())).unwrap();
    }
}

#[test]
fn a_world_opens_after_a_crash_and_an_update() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-update");
    let mut ada = Home::new(&folder, "Ada");
    ada.send(new_world("Mill", false));
    until(&mut [&mut ada], "a code", |h| h[0].game.as_ref().is_some_and(|g| g.join_code().is_some()));
    let (worlds, crashed) = (folder.0.join("Ada/worlds"), folder.0.join("crashed"));
    copy(&worlds.join("1"), &crashed);
    ada.leave();
    drop(ada);
    copy(&crashed, &worlds.join("1"));

    // The same game goes on without a word.
    let play = json!({"do": "play_world", "world": 1});
    let mut ada = Home { lobby: lobby(folder.0.join("Ada")), game: None };
    ada.send(play.clone());
    until(&mut [&mut ada], "Ada plays", |h| h[0].game.is_some());
    assert_eq!(ada.game.as_mut().unwrap().take_remark(), None);
    assert!(!worlds.join("1.before").exists());
    ada.leave();
    drop(ada);
    copy(&crashed, &worlds.join("1"));

    // An updated one says so, and keeps what was there, also in the folders inside.
    let inside = std::path::Path::new("ledger/a/ledger.log");
    std::fs::create_dir_all(worlds.join("1/ledger/a")).unwrap();
    std::fs::write(worlds.join("1").join(inside), b"who is away with what").unwrap();
    let mut content = ff_client_core::content().unwrap();
    let land = Arc::new(Map::test_map(&content));
    content.hash[0] ^= 1;
    let mut ada = Home { lobby: Lobby::new(folder.0.join("Ada"), Arc::new(content), land).unwrap(), game: None };
    ada.send(play.clone());
    until(&mut [&mut ada], "Ada plays after the update", |h| h[0].game.is_some());
    assert_eq!(ada.game.as_mut().unwrap().take_remark(), Some("updated"));
    // Each try to open it counts in the file `epoch`, and only there.
    for file in std::fs::read_dir(&crashed).unwrap().map(|f| f.unwrap().file_name()).filter(|f| f != "epoch") {
        let [now, then] = [worlds.join("1.before"), crashed.clone()].map(|f| std::fs::read(f.join(&file)).unwrap());
        assert!(now == then, "{} has changed", file.display());
    }
    assert!(!worlds.join("1.new").exists());
    assert_eq!(std::fs::read(worlds.join("1.before").join(inside)).unwrap(), b"who is away with what");
    let why = std::fs::read_to_string(worlds.join("1.before/why.txt")).unwrap();
    assert!(why.contains("other content"), "{why}");
    // Afterwards it is a world like all others.
    ada.leave();
    ada.send(play);
    until(&mut [&mut ada], "Ada plays again", |h| h[0].game.is_some());
    assert_eq!(ada.game.as_mut().unwrap().take_remark(), None);
}

#[test]
fn a_damaged_world_goes_back_to_its_last_good_moment() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-mend");
    let mut ada = Home::new(&folder, "Ada");
    ada.send(new_world("Mill", false));
    until(&mut [&mut ada], "a code", |h| h[0].game.as_ref().is_some_and(|g| g.join_code().is_some()));
    let world = folder.0.join("Ada/worlds/1");
    let crashed = folder.0.join("crashed");
    // Damage at the very end is taken for a crash while writing, so more has to follow.
    // Each start has a log of its own, and it starts again when another test took its port.
    let logs = std::fs::read_dir(&world).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap());
    let newest = logs.filter(|f| f.ends_with(".log")).max().unwrap();
    let length = || std::fs::metadata(world.join(&newest)).unwrap().len();
    let first = length();
    for forward in [127, -127] {
        let (right, forward) = (Axis::new(0), Axis::new(forward));
        let from = ada.game().me().pos.z;
        ada.game.as_mut().unwrap().send(PlayerCommand::Move { right, forward, turn: 0, jump: false, sprint: false });
        until(&mut [&mut ada], "Ada walks", |h| (h[0].game().me().pos.z - from).abs() > 1000);
    }
    assert!(length() > first);
    copy(&world, &crashed);
    ada.leave();
    drop(ada);
    // Ada had come in, and after that a few bytes went bad on the disk.
    let log = crashed.join(&newest);
    let mut bytes = std::fs::read(&log).unwrap();
    let middle = usize::try_from(first).unwrap() - 1;
    bytes[middle] ^= 0xff;
    std::fs::write(&log, &bytes).unwrap();
    copy(&crashed, &world);

    let mut ada = Home { lobby: lobby(folder.0.join("Ada")), game: None };
    ada.send(json!({"do": "play_world", "world": 1}));
    until(&mut [&mut ada], "it is told", |h| h[0].link()["state"] == "ended");
    let link = ada.link();
    assert_eq!((&link["mend"], &link["world"], &link["before"]), (&json!(true), &json!(1), &Value::Null));
    assert!(link["text"].as_str().unwrap().contains("damaged"), "{link}");
    assert!(!folder.0.join("Ada/worlds/1.before").exists());
    assert_eq!(std::fs::read(world.join(&newest)).unwrap(), bytes, "nothing happens by itself");

    ada.send(json!({"do": "play_world", "world": 1, "mend": true}));
    until(&mut [&mut ada], "Ada plays", |h| h[0].game.is_some());
    assert_eq!(ada.game.as_mut().unwrap().take_remark(), Some("mended"));
    assert_eq!(std::fs::read(folder.0.join("Ada/worlds/1.before").join(&newest)).unwrap(), bytes);
}

/// The world is as it was at the end of the first evening, and nothing of the second is thrown away.
#[test]
fn a_healthy_world_goes_back_when_the_player_chooses() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-back");
    let mut ada = Home::new(&folder, "Ada");
    ada.send(new_world("Mill", false));
    until(&mut [&mut ada], "Ada plays", |h| h[0].game.is_some());
    let world = folder.0.join("Ada/worlds/1");
    let begin = ada.game().me().pos.z;
    ada.leave();
    drop(ada);
    let evening = ff_save::moments(&world)[0].step;

    let mut ada = Home { lobby: lobby(folder.0.join("Ada")), game: None };
    ada.send(json!({"do": "play_world", "world": 1}));
    until(&mut [&mut ada], "Ada plays again", |h| h[0].game.is_some());
    let (right, forward) = (Axis::new(0), Axis::new(127));
    ada.game.as_mut().unwrap().send(PlayerCommand::Move { right, forward, turn: 0, jump: false, sprint: false });
    until(&mut [&mut ada], "Ada walks", |h| (h[0].game().me().pos.z - begin).abs() > 2000);
    ada.leave();
    drop(ada);
    let later = ff_save::moments(&world)[0].step;
    assert!(later > evening);

    let mut ada = Home { lobby: lobby(folder.0.join("Ada")), game: None };
    // Less than a minute ago counts, too: it may be the save of just before a mistake. Not where the world is now.
    let older = ada.lobby.ask(&json!({"ask": "older", "world": 1}));
    let older = older.as_array().unwrap();
    assert!(older.iter().any(|m| m["step"] == evening && m["minutes"] == 0), "{older:?}");
    assert!(older.iter().all(|m| m["step"] != later), "{older:?}");
    // A moment that isn't there: the world stays, and is not called damaged.
    ada.send(json!({"do": "play_world", "world": 1, "back_to": evening + 3}));
    until(&mut [&mut ada], "it is told", |h| h[0].link()["state"] == "ended");
    assert_eq!(ada.link()["mend"], false);
    assert!(ada.link()["text"].as_str().unwrap().starts_with("Your world is as it was."), "{}", ada.link());
    assert!(!folder.0.join("Ada/worlds/1.new").exists() && ff_save::moments(&world)[0].step == later);
    ada.send(json!({"do": "play_world", "world": 1, "back_to": evening}));
    until(&mut [&mut ada], "Ada plays as before", |h| h[0].game.is_some());
    assert_eq!(ada.game.as_mut().unwrap().take_remark(), Some("went_back"));
    assert!((ada.game().me().pos.z - begin).abs() < 1000);
    assert_eq!(ff_save::moments(&folder.0.join("Ada/worlds/1.before"))[0].step, later);
    // Only once: afterwards it is a world like all others.
    ada.leave();
    ada.send(json!({"do": "play_world", "world": 1}));
    until(&mut [&mut ada], "Ada plays on", |h| h[0].game.is_some());
    assert_eq!(ada.game.as_mut().unwrap().take_remark(), None);
}

/// None of the newest saves can be read any more: an older one still brings the world back.
#[test]
fn a_world_comes_back_from_an_older_save() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-older");
    let mut ada = Home::new(&folder, "Ada");
    ada.send(new_world("Mill", false));
    until(&mut [&mut ada], "Ada plays", |h| h[0].game.is_some());
    ada.leave();
    drop(ada);
    let world = folder.0.join("Ada/worlds/1");
    let all = || std::fs::read_dir(&world).unwrap().map(|f| f.unwrap().path());
    let mut saves: Vec<_> = all().filter(|f| f.extension().is_some_and(|e| e == "save")).collect();
    saves.sort();
    // As the store names one after half an hour of play.
    let bytes = std::fs::read(saves.last().unwrap()).unwrap();
    let step = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
    let number = saves.last().unwrap().file_stem().unwrap().to_str().unwrap().to_owned();
    std::fs::write(world.join(format!("{number}.{step:012}.older")), bytes).unwrap();
    saves.iter().for_each(|save| std::fs::write(save, b"nothing").unwrap());

    let mut ada = Home { lobby: lobby(folder.0.join("Ada")), game: None };
    ada.send(json!({"do": "play_world", "world": 1}));
    until(&mut [&mut ada], "it is told", |h| h[0].link()["state"] == "ended");
    assert_eq!(ada.link()["mend"], true, "nothing happens by itself");
    ada.send(json!({"do": "play_world", "world": 1, "mend": true}));
    until(&mut [&mut ada], "Ada plays", |h| h[0].game.is_some());
    assert_eq!(ada.game.as_mut().unwrap().take_remark(), Some("mended"));
}

/// Where nothing is left to go back to, it says so and doesn't offer it again.
#[test]
fn a_world_beyond_help_is_not_offered_twice() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-gone");
    let mut ada = Home::new(&folder, "Ada");
    ada.send(new_world("Mill", false));
    until(&mut [&mut ada], "Ada plays", |h| h[0].game.is_some());
    ada.leave();
    drop(ada);
    let mut ada = Home { lobby: lobby(folder.0.join("Ada")), game: None };
    let world = folder.0.join("Ada/worlds/1");
    for file in std::fs::read_dir(&world).unwrap().map(|f| f.unwrap().path()).filter(|f| f.is_file()) {
        std::fs::write(file, b"nothing").unwrap();
    }
    for (mend, offered) in [(false, true), (true, false)] {
        ada.send(json!({"do": "play_world", "world": 1, "mend": mend}));
        until(&mut [&mut ada], "it is told", |h| h[0].link()["state"] == "ended");
        assert_eq!(ada.link()["mend"], offered);
    }
    assert!(!folder.0.join("Ada/worlds/1.before").exists() && !folder.0.join("Ada/worlds/1.new").exists());
}

/// One of two houses with a router each, which `tools/netsim/two_houses.py` builds: nothing stands in for the router
/// or the way between the houses. The two know of each other only what one friend would send the other.
#[test]
#[ignore = "started by tools/netsim/two_houses.py"]
fn one_of_two_houses() {
    let told = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"));
    let (between, door) = (PathBuf::from(told("FF_BETWEEN")), told("FF_DOOR"));
    let folder = Folder::new(&format!("houses-{}", told("FF_HOUSE")));
    let exists = |name: &str| between.join(name).exists();
    let say = |name: &str, text: &str| {
        std::fs::write(between.join("new"), text).unwrap();
        std::fs::rename(between.join("new"), between.join(name)).unwrap();
    };
    if told("FF_HOUSE") == "ada" {
        let mut ada = Home::new(&folder, "Ada");
        ada.send(json!({"do": "start_world", "name": "Mill valley", "friends": true, "far": true, "open": false}));
        until(&mut [&mut ada], "a code", |h| h[0].game.as_ref().is_some_and(|g| g.join_code().is_some()));
        let of_the_door = |home: &mut Home| {
            let mut known = Known::new("en").unwrap();
            known.door(home.game.as_mut().unwrap()).ask(&json!({"ask": "invite"}))["door"].clone()
        };
        let start = Instant::now();
        while of_the_door(&mut ada) == "asking" {
            assert!(start.elapsed() < Duration::from_secs(30), "the router never answers");
            ada.picture();
            std::thread::sleep(Duration::from_micros(PICTURE_US));
        }
        assert_eq!(of_the_door(&mut ada), door);
        if door != "open" {
            return;
        }
        // The address outside comes with the next message of the server.
        let start = Instant::now();
        while !ada.invitation().contains(&told("FF_OUTSIDE")) {
            assert!(start.elapsed() < Duration::from_secs(5), "{}", ada.invitation());
            ada.picture();
            std::thread::sleep(Duration::from_micros(PICTURE_US));
        }
        say("invitation", &ada.invitation());
        until(&mut [&mut ada], "Bob is in", |h| h[0].game().others().len() == 1);
        until(&mut [&mut ada], "Bob has seen Ada", |_| exists("bob-is-in"));
        ada.leave();
        assert!(ada.lobby.problem().is_none());
        // The way in is closed by a thread of its own.
        std::thread::sleep(Duration::from_secs(4));
    } else {
        let mut bob = Home::new(&folder, "Bob");
        until(&mut [&mut bob], "an invitation", |_| exists("invitation"));
        let line = std::fs::read_to_string(between.join("invitation")).unwrap();
        let start = Instant::now();
        assert_eq!(bob.send(json!({"do": "join_world", "invitation": line})), json!({"ok": true}));
        until(&mut [&mut bob], "Bob sees Ada", |h| h[0].game.as_ref().is_some_and(|g| g.others().len() == 1));
        println!("Bob was in after {} ms", start.elapsed().as_millis());
        say("bob-is-in", "");
        until(&mut [&mut bob], "Ada's world is gone", |h| *h[0].game().state() == State::Connecting);
    }
}

/// Deleted, brought back, and gone for good with all that belongs to it. The other world stays.
#[test]
fn a_world_is_deleted_brought_back_and_removed() {
    let _ports = shared_ports();
    let folder = Folder::new("lobby-delete");
    let mut ada = Home::new(&folder, "Ada");
    for name in ["Mill", "Brook"] {
        ada.send(new_world(name, false));
        until(&mut [&mut ada], "Ada plays", |h| h[0].game.is_some());
        ada.leave();
    }
    let place = |name: &str| folder.0.join("Ada/worlds").join(name);
    std::fs::create_dir(place("1.before")).unwrap();
    std::fs::write(place("1.before").join("why.txt"), "test").unwrap();
    let about = |home: &Home| home.lobby.ask(&json!({"ask": "start"}))["worlds"].clone();

    ada.send(json!({"do": "rename_world", "world": 1, "name": "Old mill"}));
    ada.send(json!({"do": "delete_world", "world": 1}));
    assert_eq!(ada.lobby.send(&json!({"do": "play_world", "world": 1})), json!({"refused": "no_such_thing"}));
    drop(ada);
    let mut ada = Home { lobby: lobby(folder.0.join("Ada")), game: None };
    assert_eq!((&about(&ada)[1]["name"], &about(&ada)[1]["deleted"]), (&json!("Old mill"), &json!(7)));
    ada.send(json!({"do": "restore_world", "world": 1}));
    ada.send(json!({"do": "play_world", "world": 1}));
    until(&mut [&mut ada], "Ada plays again", |h| h[0].game.is_some());
    assert_eq!(ada.game().world().unwrap().0, "Old mill");

    // What can't be written has not happened.
    let in_the_way = folder.0.join("Ada/worlds.tmp");
    std::fs::create_dir(&in_the_way).unwrap();
    assert_eq!(ada.lobby.send(&json!({"do": "delete_world", "world": 2})), json!({"refused": "not_kept"}));
    assert!(about(&ada)[0]["deleted"].is_null() && about(&ada)[1]["deleted"].is_null());
    std::fs::remove_dir(&in_the_way).unwrap();

    // Straight from the game: it is still being saved.
    ada.leave();
    ada.send(json!({"do": "delete_world", "world": 1}));
    ada.send(json!({"do": "delete_world", "world": 1, "for_good": true}));
    assert_eq!(about(&ada).as_array().unwrap().len(), 1);
    until(&mut [&mut ada], "it is removed", |_| !place("1").exists());
    assert!(!place("1.before").exists() && ff_save::has_world(&place("2")));
    drop(ada);
    let mut ada = Home { lobby: lobby(folder.0.join("Ada")), game: None };
    assert_eq!(about(&ada).as_array().unwrap().len(), 1);
    ada.send(new_world("Third", false));
    until(&mut [&mut ada], "Ada plays", |h| h[0].game.is_some());
    assert!(place("3").exists() && !place("1").exists());
}
