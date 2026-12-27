//! Two players who can reach each other only through a store's network: what the store would carry is
//! handed over here. A file of its own, because the way to the store is one for the whole program.

#[path = "../../server/tests/common/mod.rs"]
mod common;

use common::Folder;
use ff_client_core::{tunnel, Client, State};
use ff_game::{Known, Lobby};
use ff_menus::Door;
use ff_terrain::Map;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

const PICTURE_US: u64 = 5_000;
const ADA: u64 = 1001;
const BOB: u64 = 1002;

struct Home {
    lobby: Lobby,
    game: Option<Client>,
}

impl Home {
    fn new(folder: &Folder, who: &str) -> Self {
        let content = Arc::new(ff_client_core::content().unwrap());
        let land = Arc::new(Map::test_map(&content));
        let lobby = Lobby::new(folder.0.join(who), content, land).unwrap();
        let mut home = Self { lobby, game: None };
        home.lobby.send(&json!({"do": "rename_player", "name": who}));
        home
    }

    fn picture(&mut self) {
        if let Some(game) = self.lobby.update(PICTURE_US) {
            self.game = Some(game);
        }
        if let Some(game) = &mut self.game {
            game.update(PICTURE_US);
        }
    }

    fn invitation(&mut self) -> String {
        let mut known = Known::new("en").unwrap();
        let door = known.door(self.game.as_mut().unwrap());
        door.ask(&json!({"ask": "invite"}))["line"].as_str().unwrap().to_owned()
    }

    fn playing_with(&self, others: usize) -> bool {
        self.game.as_ref().is_some_and(|g| *g.state() == State::Playing && g.others().len() == others)
    }
}

/// What the store does, between the two who are in this one program. Ada's friends see Bob, and Bob's
/// friends see Ada.
fn carry(carried: &mut usize) {
    let mut datagram = [0; 2048];
    while let Some((to, size)) = tunnel::take(&mut datagram) {
        tunnel::arrived(if to == ADA { BOB } else { ADA }, &datagram[..size]);
        *carried += 1;
    }
}

#[track_caller]
fn until(homes: &mut [&mut Home], carried: &mut usize, what: &str, so: impl Fn(&[&mut Home]) -> bool) {
    let start = Instant::now();
    while !so(homes) {
        let link: Value = homes[homes.len() - 1].lobby.ask(&json!({"ask": "link"}));
        assert!(start.elapsed() < Duration::from_secs(30), "never: {what}. {link}");
        homes.iter_mut().for_each(|h| h.picture());
        carry(carried);
        std::thread::sleep(Duration::from_micros(PICTURE_US));
    }
}

#[test]
fn a_friend_joins_and_comes_back_through_the_store() {
    // One program plays both sides: it is Bob's number, so that Bob's way to Ada is open.
    tunnel::open(BOB);
    let folder = Folder::new("steam");
    let (mut ada, mut bob) = (Home::new(&folder, "Ada"), Home::new(&folder, "Bob"));
    let mut carried = 0;
    let world = json!({"do": "start_world", "name": "Mill valley", "friends": true, "open": false});
    assert_eq!(ada.lobby.send(&world), json!({"ok": true}));
    until(&mut [&mut ada], &mut carried, "Ada's code", |h| h[0].game.as_ref().is_some_and(|g| g.join_code().is_some()));

    // The line names the way through the store, here with Bob's own number: Ada would have hers.
    let line = ada.invitation();
    assert!(line.contains(&format!("steam-{BOB}:1")), "{line}");
    // Only that way is left, as between two houses that no router lets through.
    let line = format!("steam-{ADA}:1#{}", line.split_once('#').unwrap().1);
    assert!(bob.lobby.join(&line));
    until(&mut [&mut ada, &mut bob], &mut carried, "both see each other", |h| h.iter().all(|h| h.playing_with(1)));
    assert!(carried > 10, "the game went another way: {carried}");

    // Bob leaves and comes back from the list, on a new socket of his game.
    bob.game = None;
    bob.lobby.leave();
    for _ in 0..100 {
        ada.picture();
        carry(&mut carried);
        std::thread::sleep(Duration::from_micros(PICTURE_US));
    }
    let id = bob.lobby.ask(&json!({"ask": "start"}))["worlds"][0]["id"].clone();
    assert_eq!(bob.lobby.send(&json!({"do": "play_world", "world": id})), json!({"ok": true}));
    until(&mut [&mut ada, &mut bob], &mut carried, "Bob is back", |h| h.iter().all(|h| h.playing_with(1)));
}
