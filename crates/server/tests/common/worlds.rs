//! Two worlds with a lobby that matches a team of each for the raid hour.

use crate::common::*;
use ff_api::PlayerCommand;
use ff_client_core::State;
use ff_lobby::{service, Book};
use ff_net::relay::{Profile, Relay};
use ff_net::{Identity, Limits, Listener};
use ff_server::Options;
use std::cell::Cell;
use std::time::Duration;

pub const HOUR: u32 = 500_000;

/// Milliseconds since 1970, as the test wants them. The lobby and both servers read it.
fn set_by_hand() -> Duration {
    Duration::from_millis(NOW.get())
}
thread_local! {
    static NOW: Cell<u64> = const { Cell::new(0) };
}

pub struct Worlds {
    /// The home of the raider, and the raided world.
    pub at: [Stage; 2],
    pub lobby: (Book, ff_ledger::Ledger, std::collections::BTreeMap<service::Key, u64>, Listener),
    address: String,
    /// Where raiders are sent to come into the raided world. Empty: straight to its server.
    found_at: Vec<String>,
    pub folder: Folder,
}

impl Worlds {
    pub fn new(name: &str) -> Self {
        Self::with(name, &[])
    }

    /// `balance`: numbers that are other ones than usual.
    pub fn with(name: &str, balance: &[(&str, i64)]) -> Self {
        let folder = Folder::new(&format!("{name}-lobby"));
        let identity = Identity::new().unwrap();
        let listener = Listener::open("127.0.0.1:0".parse().unwrap(), &identity, Limits::server()).unwrap();
        let address = format!("{}#{}", listener.address(), identity.fingerprint());
        let ledger = service::open_ledger(&folder.0, 1).unwrap();
        let mut content = easy_content();
        for (id, value) in [
            ("raid_first_stage", 1),
            ("raid_first_played_hours", 0),
            ("raid_sign_up_closes_seconds", 130),
            ("raid_length_seconds", 600),
            ("raid_present_seconds", 30),
        ] {
            content.balance.insert(id.into(), value);
        }
        content.balance.extend(balance.iter().map(|(id, value)| ((*id).into(), *value)));
        NOW.set(u64::from(HOUR) * 3_600_000 - 150_000);
        let start = |name: &str, content| {
            // Not FAST: over two minutes a client would pass the server's limit of messages a second.
            let mut s = Stage::with(name, Duration::from_micros(7_000), content);
            s.server.take().unwrap().stop().unwrap();
            s.start(Options { lobby: Some(address.clone()), clock: set_by_hand, ..open() });
            s
        };
        let at = [start(&format!("{name}-home"), content.clone()), start(&format!("{name}-raided"), content)];
        let lines: Vec<String> = at.iter().map(|s| s.server().lobby_line().unwrap()).collect();
        let keys = service::read_keys(&lines.join("\n")).unwrap();
        Self { at, lobby: (Book::default(), ledger, keys, listener), address, found_at: vec![], folder }
    }

    /// From now on the way into each world leads over a line of its own. Before anybody joins.
    pub fn over_lines(&mut self, line: Profile, seed: u64) -> [Relay; 2] {
        let lines = [0, 1].map(|w| Relay::start(self.at[w].server().address(), line, seed + w as u64));
        self.found_at = vec![lines[1].address.to_string()];
        self.kill(1);
        lines
    }

    /// The server dies where it stands, and starts again at the same address.
    pub fn kill(&mut self, which: usize) {
        let listen = self.at[which].server().address();
        self.at[which].server.take();
        std::thread::sleep(Duration::from_millis(300));
        let lobby = Some(self.address.clone());
        let found_at = if which == 1 { self.found_at.clone() } else { vec![] };
        self.at[which].start(Options { listen, lobby, found_at, clock: set_by_hand, ..open() });
    }

    pub fn frame(&mut self) {
        NOW.set(NOW.get() + STEP_US / 1000);
        self.at.iter_mut().for_each(Stage::frame);
        let (book, ledger, keys, listener) = &mut self.lobby;
        let now = NOW.get() / 1000;
        service::step(book, ledger, keys, listener, now).unwrap();
    }

    pub fn until(&mut self, what: &str, so: impl Fn(&Self) -> bool) {
        for _ in 0..60 * 240 {
            if so(self) {
                return;
            }
            self.frame();
        }
        let at = |w: usize| {
            let s = &self.at[w];
            let world = &s.server().game().world;
            let players: Vec<_> = s.players.iter().map(|p| (p.client.world_id(), p.client.state().clone())).collect();
            format!("{players:?}, travellers {}, guests {:?}", travellers(s), world.guests())
        };
        panic!("no {what}: home {}; raided {}", at(0), at(1));
    }

    pub fn send(&mut self, which: usize, command: PlayerCommand) {
        let ticket = self.at[which].players[0].client.send(command.clone());
        self.until("an answer", |w| w.at[which].players[0].answer(ticket).is_some());
        assert_eq!(self.at[which].players[0].answer(ticket), Some(Ok(())), "{command:?}");
    }

    pub fn world_of(&self, which: usize) -> Option<u64> {
        self.at[which].players[0].client.world_id()
    }

    pub fn playing_in(&self, world: u64) -> bool {
        let ada = &self.at[0].players[0].client;
        ada.world_id() == Some(world) && *ada.state() == State::Playing && !ada.slots().is_empty()
    }
}

pub fn travellers(s: &Stage) -> usize {
    s.server().game().world.trips().map_or(0, |t| t.travellers().count())
}
