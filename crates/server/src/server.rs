//! The server without a clock: every call of `step` computes one 60th of a second.
//!
//! In each step: take in messages, note each command in the log, carry it out, advance.
//! After each tick the log is flushed, and only then anything about that tick leaves that
//! somebody could rely on. Another thread flushes, so on a slow disk the world goes on, and
//! what is to be told waits (`Held`). Only the lossy messages don't: where bodies and blades
//! are may be wrong after a crash, because everybody comes in anew then.

use crate::abroad::{Abroad, TICKET};
use crate::files;
use crate::game::{token_hash, Entry, Game, No};
use crate::guesses::Guesses;
use crate::guest::Guest;
use crate::hours;
use crate::overview::Overviews;
use crate::owner::Owner;
use crate::place::{Place, ROOM_FOR_PARTS};
use crate::rounds::Rounds;
pub(crate) use crate::say::say;
use crate::talk::Talk;
use ff_api::{Axis, PlayerCommand, PlayerId, ServerCommand, TeamId};
use ff_base::{StateHash, STEPS_PER_SECOND, STEPS_PER_TICK};
use ff_content::Content;
use ff_net::{Channel, ConnectionId, Event, Fingerprint, Limits, Listener};
use ff_protocol::{
    Answer, ClientMessage, Doing, End, JoinCode, Opening, ServerMessage, Stride, TeamCount, Token, ANY_TEAM, EMOTES,
    LONGEST_WORLD_NAME, MOST_TEAMS_TOLD, SWINGS_AT_NOTHING,
};
use ff_save::{Head, Recovery, State, Store};
use ff_terrain::Map;
use std::collections::{BTreeMap, VecDeque};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Whoever hasn't said who they are by then has to go: there are few places for strangers.
const HELLO_WITHIN_STEPS: u64 = 5 * STEPS_PER_SECOND;
/// When the network breaks down, it is opened again, after a failure once a second. After so
/// many failures or new breakdowns without a good minute in between, the server stops.
const MOST_BREAKDOWNS: u32 = 10;
const GOOD_AGAIN_STEPS: u64 = 60 * STEPS_PER_SECOND;
/// A token that somebody could guess proves nothing.
const SHORTEST_TOKEN: usize = 16;
/// Clients that keep breaking the rules of the encoding are not worth more messages.
const BAD_MESSAGE: &str = "Your game sent something that this server can't read.";

/// The first word and the rest of a line that is a command about another player. Such a line is
/// never shown to the team, however it is written.
fn command(text: &str) -> Option<(&str, &str)> {
    let text = text.trim();
    let (word, rest) = text.split_once(' ').unwrap_or((text, ""));
    ["/report", "/mute", "/unmute"].iter().any(|c| word.eq_ignore_ascii_case(c)).then(|| (word, rest.trim()))
}

/// A visitor is kept under their name and their trip; shown is the name.
fn shown(key: &str) -> &str {
    key.split('\u{1}').next().unwrap_or(key)
}

/// Everything that can be chosen.
#[derive(Clone)]
pub struct Options {
    pub listen: SocketAddr,
    /// Starts a new world with this seed in an empty folder.
    pub new: Option<u64>,
    /// The commit this program was built from, written into the logs.
    pub build: [u8; 20],
    /// For players, before they come in.
    pub name: String,
    pub save_every_steps: u64,
    pub hash_every_steps: u64,
    /// A log longer than this is ended early by a save. A log that gets too long can't be
    /// written any more, and even refused commands stand in it.
    pub longest_log: u64,
    /// Play on although the replay of the log came out differently.
    pub accept_difference: bool,
    /// Replay a log that another build or other content wrote.
    pub accept_other_build: bool,
    /// Go back to this step, or to the first damage. See `ff_save::Recovery::up_to`.
    pub recover_to: Option<u64>,
    /// Only to a save made at just that step. See `ff_save::Recovery::only_that_save`.
    pub recover_only_there: bool,
    /// Everybody may join every team with a free place, and there are as many teams as
    /// anybody asks for. For tests, bots and playing at home.
    pub open_teams: bool,
    /// Only the first player founds a team; everybody else needs its join code.
    pub one_team: bool,
    /// With `new`: the home of one team for good, invite only, without raids. The save keeps it, so
    /// a world that is there already stays what it is.
    pub private: bool,
    /// A private home is founded only by somebody who is invited: a server that has no owner of its own.
    pub by_invitation: bool,
    /// Only who has the token with this hash founds the first team. Until then all others wait.
    pub owner: Option<[u8; 32]>,
    /// Where the owner's wishes come from, when they run this in their own program.
    pub desk: Option<Owner>,
    /// Only the owner comes in, until they wish otherwise.
    pub shut: bool,
    /// Destination packs, also carried by the clients.
    pub round_maps: Vec<Arc<Map>>,
    /// The tested lands of private homes, also carried by the clients. A new one takes one by its seed and keeps it.
    pub shelf: Vec<Arc<Map>>,
    /// `ADDRESS#FINGERPRINT` of the lobby, which finds raids with other worlds and keeps
    /// the ledger of the trips there. Without one, the teams here raid each other.
    pub lobby: Option<String>,
    /// Each `host:port` where players find this server from outside: for raiders of other worlds, and
    /// for the lists of its own players. Empty: only at `listen`.
    pub found_at: Vec<String>,
    /// The time since 1970. Tests bring their own.
    pub clock: fn() -> Duration,
    pub limits: Limits,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            listen: SocketAddr::from(([127, 0, 0, 1], 0)),
            new: None,
            build: [0; 20],
            name: String::new(),
            save_every_steps: 300 * STEPS_PER_SECOND,
            hash_every_steps: 10 * STEPS_PER_SECOND,
            longest_log: ff_save::MAX_LOG / 4,
            accept_difference: false,
            accept_other_build: false,
            recover_to: None,
            recover_only_there: false,
            open_teams: false,
            one_team: false,
            private: false,
            by_invitation: false,
            owner: None,
            desk: None,
            shut: false,
            round_maps: vec![],
            shelf: vec![],
            lobby: None,
            found_at: vec![],
            clock: hours::clock,
            limits: Limits::server(),
        }
    }
}

/// Who somebody at the door says they are. It has been checked.
#[derive(Clone)]
pub(crate) struct Waiting {
    pub name: String,
    pub team: TeamId,
    pub token: Token,
    pub run: u64,
    pub code: JoinCode,
}

impl Waiting {
    /// With a ticket, which only says something to `abroad`: never a player of this world.
    pub fn is_visitor(&self) -> bool {
        self.token.0.starts_with(TICKET)
    }
}

/// How far a connection has got.
pub(crate) enum Client {
    New {
        since: u64,
    },
    /// It has the right version and may say who it is.
    Known {
        since: u64,
        /// It knows what world this is.
        asked: bool,
    },
    /// Away on a trip and not yet in its round, or on the way home: asked again each tick.
    Waiting(Box<Waiting>),
    Playing(Box<Guest>),
}

impl Client {
    pub fn name(&self) -> Option<&str> {
        match self {
            Client::Playing(guest) => Some(&guest.name),
            Client::Waiting(w) => Some(&w.name),
            _ => None,
        }
    }
}

/// Something for a client that may leave only once the world `at` is safe up to `step`.
struct Held {
    at: Option<u64>,
    step: u64,
    /// A reliable message, or the end of the connection.
    bytes: Option<Vec<u8>>,
}

pub struct Server {
    /// The world's folder.
    folder: std::path::PathBuf,
    pub(crate) home: Place,
    pub(crate) rounds: Rounds,
    pub(crate) abroad: Option<Abroad>,
    pub(crate) listener: Listener,
    pub(crate) clients: BTreeMap<ConnectionId, Client>,
    /// In their order. Nothing reliable overtakes them.
    held: BTreeMap<ConnectionId, VecDeque<Held>>,
    guesses: Guesses,
    /// Who has reported whom since the start, so that one player can't fill the file.
    reported: std::collections::BTreeSet<(String, String)>,
    /// How much each player may still say. It outlives their connection.
    talk: BTreeMap<String, Talk>,
    overviews: Overviews,
    pub(crate) opening: Opening,
    map: StateHash,
    fingerprint: Fingerprint,
    pub(crate) options: Options,
    /// See `Options::shut`, and the step at which it stops to listen outside.
    pub(crate) shut: bool,
    pub(crate) leaves_at: Option<u64>,
    /// Where others find this server, as far as the owner has said.
    pub(crate) places: Vec<String>,
    /// Counts the changes of what an invitation says.
    pub(crate) way: u64,
    /// How often the network broke down lately, and the step of the last time.
    breakdowns: (u32, u64),
    /// Bytes handed to the network so far, for measurements.
    pub bytes_out: u64,
    /// The time the last flush took, or how long `step` waited for it. Nothing in the game
    /// depends on it.
    pub last_flush: Duration,
}

impl Server {
    /// Opens the world in `folder`: recovers it from save and log, or makes a new one.
    pub fn open(folder: &Path, content: Arc<Content>, map: Arc<Map>, mut options: Options) -> Result<Self, String> {
        if options.found_at.len() > ff_protocol::MOST_PLACES
            || !options.found_at.iter().all(|p| ff_protocol::is_place(p))
        {
            return Err("the places where this server is found are not up to 8 HOST:PORT".into());
        }
        let shelf: Vec<_> = options.shelf.iter().map(|m| (StateHash::of(&m.to_pack()), m.clone())).collect();
        let lacking = std::cell::Cell::new(false);
        let make = |_: Head, sections: Vec<ff_save::Section>| {
            let kept = crate::game::land_of(&sections)?;
            let found = kept.and_then(|(hash, _)| shelf.iter().find(|l| l.0 == hash));
            if found.is_none() && kept.is_some_and(|(hash, shelved)| shelved && hash != StateHash::of(&map.to_pack())) {
                lacking.set(true);
            }
            Game::from_sections(content.clone(), found.map_or_else(|| map.clone(), |l| l.1.clone()), sections)
        };
        let how = Recovery {
            accept_other_build: options.accept_other_build,
            accept_difference: options.accept_difference,
            up_to: options.recover_to,
            only_that_save: options.recover_only_there,
            ..Recovery::new(options.build, content.hash)
        };
        let (game, store, world) = match (ff_save::recover(folder, &how, make), options.new) {
            (Err(ff_save::Error::NoSave), Some(seed)) => {
                let pick = shelf.get((seed % shelf.len().max(1) as u64) as usize).filter(|_| options.private);
                let mut land = pick.map_or_else(|| map.clone(), |l| l.1.clone());
                // A new private home is begun at the finer scale, for bodies of two sizes. The save keeps it.
                if options.private {
                    let scale = content.balance.get("home_scale").map_or(1, |v| (*v).clamp(1, 16) as i32);
                    land = Arc::new(land.at_scale(&content, scale).map_err(|e| format!("scale: {e}"))?);
                }
                let mut game = Game::new(content.clone(), land, seed)?;
                if options.private {
                    game.make_private();
                }
                if pick.is_some() {
                    game.mark_shelf();
                }
                let (world, sections) = (files::new_world_id(seed), game.sections());
                let head = Head::new(game.step(), world, content.hash, &sections);
                files::make_private(folder)?;
                let store = Store::create(folder, options.build, &head, &sections).map_err(|e| e.to_string())?;
                (game, store, world)
            }
            (Err(ff_save::Error::NoSave), None) => return Err("there is no world in this folder yet".into()),
            (Err(_), _) if lacking.get() => return Err(crate::game::NO_LAND.into()),
            (Err(e), _) => return Err(e.to_string()),
            (Ok(_), Some(_)) => return Err("there is a world in this folder already".into()),
            (Ok(old), None) => {
                let report = old.report();
                say(&format!("recovered: save {} and {} logs", report.save, report.logs.len()));
                if report.is_older {
                    say("no newer save could be used: everything that was played after this one is lost");
                }
                report.refused.iter().for_each(|(file, why)| say(&format!("not used: {file}: {why}")));
                report.dropped.iter().for_each(|what| say(&format!("dropped: {what}")));
                if options.recover_to.is_some() {
                    say(&format!("the world goes on from step {}", old.state().step()));
                }
                let world = old.world();
                let (game, store) = old.start().map_err(|e| e.to_string())?;
                (game, store, world)
            }
        };
        if game.is_private() {
            if options.lobby.is_some() {
                return Err("this is a private home: it takes no part in raids between worlds".into());
            }
            (options.one_team, options.open_teams) = (true, false);
        }
        let land_hash = StateHash::of(&game.world.map().to_pack());
        let home = Place::new(world, game, store);
        let identity = files::identity(folder)?;
        let listener = Listener::open(options.listen, &identity, options.limits.clone())
            .map_err(|e| format!("can't listen on {}: {e}", options.listen))?;
        let rounds = Rounds::open(folder, content.clone(), &options, &home)?;
        let invitation = format!("{}#{}", listener.address(), identity.fingerprint());
        let abroad = options.lobby.as_deref().map(|l| Abroad::open(folder, l, invitation)).transpose()?;
        let mut server = Self {
            folder: folder.to_path_buf(),
            home,
            rounds,
            abroad,
            listener,
            clients: BTreeMap::new(),
            held: BTreeMap::new(),
            guesses: Guesses::default(),
            reported: Default::default(),
            talk: BTreeMap::new(),
            overviews: Overviews::default(),
            opening: Opening::ours(content.hash),
            map: land_hash,
            fingerprint: identity.fingerprint(),
            shut: options.shut,
            leaves_at: None,
            places: options.found_at.clone(),
            way: options.found_at.len().min(1) as u64,
            options,
            breakdowns: (0, 0),
            bytes_out: 0,
            last_flush: Duration::ZERO,
        };
        let epoch = server.home.store.epoch();
        server
            .home
            .carry_out(&Entry::Server { command: ServerCommand::Started { epoch } })?
            .map_err(|w| format!("{w:?}"))?;
        server.home.flush()?;
        Ok(server)
    }

    pub fn address(&self) -> SocketAddr {
        self.listener.address()
    }

    /// What a client needs to find this server and to know that it is the right one.
    pub fn invitation(&self) -> String {
        format!("{}#{}", self.address(), self.fingerprint)
    }

    /// The home world.
    pub fn game(&self) -> &Game {
        &self.home.game
    }

    pub fn players(&self) -> usize {
        self.clients.values().filter(|c| matches!(c, Client::Playing(_))).count()
    }

    /// Computes one step and waits until all of it is safe and has left. After an error the
    /// server must stop: the next start recovers everything that anybody was told.
    pub fn step(&mut self) -> Result<(), String> {
        self.step_ahead()?;
        let start = Instant::now();
        while !self.rest(Duration::from_secs(1))? {}
        self.rounds.wait()?;
        self.last_flush = start.elapsed();
        Ok(())
    }

    /// Sends what is safe by now. For at most this long it waits for the disk; it says whether
    /// nothing is left to wait for.
    pub fn rest(&mut self, most: Duration) -> Result<bool, String> {
        let end = Instant::now() + most;
        loop {
            let mut busy = None;
            for place in std::iter::once(&mut self.home).chain(self.rounds.places.values_mut()) {
                if !place.store.wait_flushed(Duration::ZERO).map_err(|e| e.to_string())? {
                    busy = Some(place);
                }
            }
            let left = end.saturating_duration_since(Instant::now());
            let Some(place) = busy else {
                self.release();
                return Ok(true);
            };
            if left.is_zero() {
                self.release();
                return Ok(false);
            }
            // Not longer, because another world may be ready before.
            place.store.wait_flushed(left.min(Duration::from_millis(1))).map_err(|e| e.to_string())?;
            self.release();
        }
    }

    /// Computes one step without waiting for the disk. `rest` must follow, as long as there is
    /// time until the next one.
    pub fn step_ahead(&mut self) -> Result<(), String> {
        self.rest(Duration::ZERO)?;
        for place in std::iter::once(&mut self.home).chain(self.rounds.places.values_mut()) {
            place.safe = place.store.flushed_up_to();
        }
        for (id, event) in self.listener.poll() {
            match event {
                Event::Connected => {
                    self.clients.insert(id, Client::New { since: self.home.game.step() });
                }
                Event::Disconnected { reason } => {
                    self.held.remove(&id);
                    if let Some(name) = self.leave(id)? {
                        say(&format!("{name} left: {reason}"));
                    }
                }
                Event::Message { channel, bytes } => self.message(id, channel, &bytes)?,
            }
        }
        if !self.listener.is_open() {
            self.listen_again()?;
        }
        self.send_away_silent_ones();
        if self.home.game.step().is_multiple_of(STEPS_PER_SECOND) {
            self.tell_the_hour()?;
        }
        let playing: Vec<ConnectionId> = self.clients.keys().copied().collect();
        for id in playing {
            self.act(id)?;
        }
        self.home.advance();
        self.rounds.places.values_mut().for_each(Place::advance);
        let home_tick = self.home.game.step().is_multiple_of(STEPS_PER_TICK);
        if home_tick {
            self.set_off()?;
            self.after_tick(None)?;
        }
        let ids: Vec<u64> = self.rounds.places.keys().copied().collect();
        for id in ids {
            if self.rounds.places.get(&id).is_some_and(|p| p.game.step().is_multiple_of(STEPS_PER_TICK)) {
                self.after_tick(Some(id))?;
            }
        }
        if home_tick {
            for (id, overview) in self.overviews.tick(&self.home.game.world) {
                if matches!(self.clients.get(&id), Some(Client::Playing(g)) if g.at.is_none()) {
                    self.send(id, &overview);
                }
            }
            self.pump()?;
            self.pump_abroad()?;
            self.let_in_the_waiting()?;
            self.serve_owner()?;
            self.tell_way_in();
            self.forget_noted();
        }
        Ok(())
    }

    /// Whoever waits at the door may be able to come in now: home again, or back into a round.
    fn let_in_the_waiting(&mut self) -> Result<(), String> {
        let waiting: Vec<(ConnectionId, Waiting)> = self
            .clients
            .iter()
            .filter_map(|(id, c)| match c {
                Client::Waiting(w) => Some((*id, (**w).clone())),
                _ => None,
            })
            .collect();
        for (id, w) in waiting {
            if matches!(self.clients.get(&id), Some(Client::Waiting(_))) {
                self.hello(id, w.name, w.team, &w.token, w.run, &w.code)?;
            }
        }
        Ok(())
    }

    /// The network broke down, and everybody is gone. The world goes on; players come back by
    /// themselves.
    fn listen_again(&mut self) -> Result<(), String> {
        let (count, last) = self.breakdowns;
        let now = self.home.game.step();
        if count > 0 && now < last + STEPS_PER_SECOND {
            return Ok(());
        }
        let count = if now > last + GOOD_AGAIN_STEPS { 1 } else { count + 1 };
        self.breakdowns = (count, now);
        let error = match self.listener.reopen() {
            Ok(()) => "the network broke down and was opened again".into(),
            Err(e) => format!("the network broke down, and {} can't be opened again: {e}", self.address()),
        };
        if count > MOST_BREAKDOWNS {
            return Err(format!("{error}. This happened {count} times, so the server stops"));
        }
        say(&error);
        Ok(())
    }

    fn tell_the_hour(&mut self) -> Result<(), String> {
        let world = &self.home.game.world;
        if let Some(command) = hours::due((self.options.clock)(), world.tick(), world.raids().next_hour(), |hour| {
            world.raids().is_over(hour)
        }) {
            let _ = self.home.carry_out(&Entry::Server { command })?;
        }
        let world = &self.home.game.world;
        let Some(hour) = world.raids().needs_match(world.tick()) else { return Ok(()) };
        let commands = match &mut self.abroad {
            Some(abroad) => abroad.open_raids((self.options.clock)().as_secs(), hour),
            // Without a lobby nobody else can find an opponent.
            None => vec![ServerCommand::MatchHere { hour }],
        };
        for command in commands {
            let _ = self.home.carry_out(&Entry::Server { command })?;
        }
        Ok(())
    }

    /// The next movement and the next commands of one player.
    fn act(&mut self, id: ConnectionId) -> Result<(), String> {
        let Some(Client::Playing(guest)) = self.clients.get_mut(&id) else { return Ok(()) };
        guest.refill();
        let Some(place) = guest.at.map_or(Some(&mut self.home), |id| self.rounds.places.get_mut(&id)) else {
            return Ok(());
        };
        let (player, step) = (guest.player, place.game.step());
        // The body goes there at the end of the step, so a movement taken out now comes
        // after the commands.
        let walked = guest.moves.done();
        let armed = place.game.world.fights().is_armed(player);
        if let Some(next) = guest.moves.next_step() {
            // who holds a sword says nothing about looking up
            if let Stride::Walk(m) = next {
                place.news.doings.looks_up(player, m.look_up);
            }
            let command = next.command(armed);
            // An input holds until the next one, so only a new one has to be noted. That of a
            // fight is always new: it says what the player has seen.
            let new = |p: &ff_players::Player| p.here && !same_input(&p.input, &command);
            if place.game.world.players().get(player).is_some_and(new) {
                let entry = Entry::Move { player, command: command.clone() };
                if place.carry_out(&entry)?.is_ok() {
                    place.news.doings.did(player, &command, step);
                }
            }
        } else if guest.moves.fell_silent() {
            if let Some(command) = standing(&place.game.world, player) {
                let _ = place.carry_out(&Entry::Move { player, command })?;
            }
        }
        self.obey(id, walked)
    }

    /// Carries out the commands of a player that don't have to wait any more.
    fn obey(&mut self, id: ConnectionId, walked: u32) -> Result<(), String> {
        loop {
            let Some(Client::Playing(guest)) = self.clients.get_mut(&id) else { return Ok(()) };
            let Some(place) = guest.at.map_or(Some(&mut self.home), |id| self.rounds.places.get_mut(&id)) else {
                return Ok(());
            };
            let step = place.game.step();
            // A lot is taken down at once: the world is saved first, which it can be only between two ticks.
            let (building, team) = (place.game.world.building(), guest.team);
            let is_ours = |e| building.get(e).is_some_and(|b| b.team == team);
            let big = guest.at.is_none() && place.needs_point() && guest.takes_down_many(is_ours);
            if big && !step.is_multiple_of(STEPS_PER_TICK) {
                return Ok(());
            }
            let Some((number, command)) = guest.next_command(step, walked) else { return Ok(()) };
            if big && matches!(command, PlayerCommand::RemoveMany { .. }) {
                place.save_point(self.opening.content)?;
            }
            let (player, name) = (guest.player, guest.name.clone());
            // Before it is carried out: an emptied parcel is gone afterwards.
            let world = &place.game.world;
            let floor = match command {
                PlayerCommand::Take { entity, item, .. } => {
                    let lies = world.parcels().contains_key(&entity) || world.dropped().any(|(pile, _)| pile == entity);
                    lies.then_some(Some(item))
                }
                PlayerCommand::PickUpFind { at } => Some(world.goods_at(at)),
                _ => None,
            };
            let _ = place.carry_out(&Entry::Act { player, number, command: command.clone() })?;
            let answer = place.game.person(&name).and_then(|p| p.answer(number)).cloned();
            if answer.as_ref().is_some_and(|a| a.answer == Answer::Done {}) {
                place.news.doings.did(player, &command, step);
                // A bite is not a meal to those who look: one bites and shrinks.
                if let PlayerCommand::Eat { item } = command {
                    if place.game.world.content().find_item("millcap_bite") == Some(item) {
                        place.news.doings.bit(player, item, step);
                    }
                }
                if let Some(thing) = floor {
                    place.news.doings.stooped(player, thing);
                }
            }
            if let (Some(answer), Some(Client::Playing(guest))) = (answer, self.clients.get_mut(&id)) {
                guest.answered(answer);
            }
        }
    }

    /// `at`: the round, `None` for the home world.
    fn after_tick(&mut self, at: Option<u64>) -> Result<(), String> {
        let guests: Vec<_> = self
            .clients
            .iter_mut()
            .filter_map(|(id, c)| match c {
                Client::Playing(guest) if guest.at == at => Some((*id, &mut **guest)),
                _ => None,
            })
            .collect();
        let players = guests.len();
        let Some(place) = at.map_or(Some(&mut self.home), |id| self.rounds.places.get_mut(&id)) else { return Ok(()) };
        let (listener, held) = (&self.listener, &self.held);
        let waits = |id| held.get(&id).into_iter().flatten().flat_map(|h| &h.bytes).map(Vec::len).sum::<usize>();
        let room = |id| listener.waiting(id) + waits(id) < ROOM_FOR_PARTS;
        let out = place.after_tick(&self.options, self.opening.content, players, guests.into_iter(), room)?;
        place.news.forget();
        self.last_flush = place.store.last_flush();
        let step = place.game.step();
        for (id, messages) in out {
            messages.iter().for_each(|m| self.tell(id, m, Some((at, step))));
        }
        self.cross_over(at);
        Ok(())
    }

    /// Something that is not about what happened in a world.
    pub(crate) fn send(&mut self, id: ConnectionId, message: &ServerMessage) {
        self.tell(id, message, None);
    }

    /// `of`: the world and the step that the message is about.
    pub(crate) fn tell(&mut self, id: ConnectionId, message: &ServerMessage, of: Option<(Option<u64>, u64)>) {
        match message.encode() {
            Ok((Channel::Lossy, bytes)) => self.put_out(id, Channel::Lossy, bytes),
            Ok((channel, bytes)) => {
                let of = of.filter(|(at, step)| !self.is_safe(*at, *step));
                match of.or_else(|| self.held.get(&id)?.back().map(|h| (h.at, h.step))) {
                    None => self.put_out(id, channel, bytes),
                    Some((at, step)) => self.hold(id, Held { at, step, bytes: Some(bytes) }),
                }
            }
            Err(e) => say(&format!("a mistake in this program: {e}")),
        }
    }

    fn put_out(&mut self, id: ConnectionId, channel: Channel, bytes: Vec<u8>) {
        self.bytes_out += bytes.len() as u64;
        // If the connection is over, `Disconnected` says so.
        let _ = self.listener.send(id, channel, bytes);
    }

    fn hold(&mut self, id: ConnectionId, held: Held) {
        self.held.entry(id).or_default().push_back(held);
    }

    /// A round that is gone was over, and its last goods are in the ledger.
    fn is_safe(&self, at: Option<u64>, step: u64) -> bool {
        at.map_or(Some(&self.home), |id| self.rounds.places.get(&id)).is_none_or(|place| place.is_safe(step))
    }

    fn release(&mut self) {
        let mut held = std::mem::take(&mut self.held);
        held.retain(|id, list| {
            while list.front().is_some_and(|h| self.is_safe(h.at, h.step)) {
                match list.pop_front().and_then(|h| h.bytes) {
                    Some(bytes) => self.put_out(*id, Channel::Reliable, bytes),
                    None => self.listener.disconnect(*id),
                }
            }
            !list.is_empty()
        });
        self.held = held;
    }

    /// From now on every flush of the worlds that are open takes this much longer. For tests.
    pub fn slow_disk(&mut self, by: Duration) {
        self.home.store.slow_down(by);
        self.rounds.slow_down(by, true);
    }

    /// The same, but the disks of the ledger stay fast. For tests.
    pub fn slow_worlds(&mut self, by: Duration) {
        self.home.store.slow_down(by);
        self.rounds.slow_down(by, false);
    }

    /// Ends a connection and says why.
    pub(crate) fn part(&mut self, id: ConnectionId, reason: &str, again: bool, end: End) {
        self.part_after(id, reason, again, end, None);
    }

    /// The same, once that step of the home world is on disk.
    pub(crate) fn part_after(&mut self, id: ConnectionId, reason: &str, again: bool, end: End, step: Option<u64>) {
        let bye = ServerMessage::Bye { reason: reason.into(), again, end };
        self.tell(id, &bye, step.map(|step| (None, step)));
        match self.held.get(&id).and_then(|list| list.back()).map(|h| (h.at, h.step)) {
            Some((at, step)) => self.hold(id, Held { at, step, bytes: None }),
            None => self.listener.disconnect(id),
        }
        self.clients.remove(&id);
    }

    /// The connection is over: the body stays and stands still. Commands that waited for a
    /// movement wait in vain now. Whoever put something away and quit has still done it.
    pub(crate) fn leave(&mut self, id: ConnectionId) -> Result<Option<String>, String> {
        self.obey(id, u32::MAX)?;
        let Some(Client::Playing(guest)) = self.clients.remove(&id) else { return Ok(None) };
        if let Some(place) = guest.at.map_or(Some(&mut self.home), |id| self.rounds.places.get_mut(&id)) {
            // Who has set off or got out has left the world already.
            if place.game.world.players().get(guest.player).is_some_and(|p| p.here) {
                let _ = place.carry_out(&Entry::Server { command: ServerCommand::Leave { player: guest.player } })?;
            }
            place.news.doings.left(guest.player);
        }
        Ok(Some(guest.name))
    }

    /// Ends the connection of somebody who broke the rules.
    pub(crate) fn throw_out(&mut self, id: ConnectionId, reason: &str) -> Result<(), String> {
        if let Some(name) = self.leave(id)? {
            say(&format!("{name} was sent away: {reason}"));
        }
        self.part(id, reason, false, End::SentAway {});
        Ok(())
    }

    fn send_away_silent_ones(&mut self) {
        let now = self.home.game.step();
        let late = |c: &Client| match c {
            Client::New { since } | Client::Known { since, .. } => now > since + HELLO_WITHIN_STEPS,
            Client::Waiting(_) | Client::Playing(_) => false,
        };
        let gone: Vec<ConnectionId> = self.clients.iter().filter(|(_, c)| late(c)).map(|(id, _)| *id).collect();
        for id in gone {
            self.listener.disconnect(id);
            self.clients.remove(&id);
        }
    }

    fn message(&mut self, id: ConnectionId, channel: Channel, bytes: &[u8]) -> Result<(), String> {
        let since = match self.clients.get(&id) {
            None => return Ok(()),
            Some(Client::New { since }) => {
                let since = *since;
                self.open_up(id, channel, bytes, since);
                return Ok(());
            }
            Some(Client::Known { since, asked }) => Some((*since, *asked)),
            Some(Client::Waiting(_)) => {
                return match ClientMessage::decode(channel, bytes) {
                    Ok(ClientMessage::Moves { .. } | ClientMessage::Swings { .. } | ClientMessage::Voice { .. }) => {
                        Ok(())
                    }
                    Ok(ClientMessage::Ping { id: ping }) => {
                        self.pong(id, ping);
                        Ok(())
                    }
                    Ok(ClientMessage::Bye {}) => {
                        self.listener.disconnect(id);
                        self.clients.remove(&id);
                        Ok(())
                    }
                    _ => self.throw_out(id, BAD_MESSAGE),
                };
            }
            Some(Client::Playing(_)) => None,
        };
        let Ok(message) = ClientMessage::decode(channel, bytes) else { return self.throw_out(id, BAD_MESSAGE) };
        if let Some((since, asked)) = since {
            return match message {
                ClientMessage::Ask {} if !asked => {
                    self.clients.insert(id, Client::Known { since, asked: true });
                    // A private home tells nothing of itself to who has not got in.
                    let world = self.about(!self.home.game.is_private());
                    self.send(id, &world);
                    Ok(())
                }
                ClientMessage::Hello { name, team, token, run, code } => self.hello(id, name, team, &token, run, &code),
                // The lossy ones may overtake the first message.
                ClientMessage::Moves { .. } | ClientMessage::Swings { .. } | ClientMessage::Voice { .. } => Ok(()),
                ClientMessage::Ping { id: ping } => {
                    self.pong(id, ping);
                    Ok(())
                }
                _ => self.throw_out(id, BAD_MESSAGE),
            };
        }
        // One clock for how much may be said, wherever the player is.
        let now = self.home.game.step();
        let Some(Client::Playing(guest)) = self.clients.get_mut(&id) else { return Ok(()) };
        let Some(place) = guest.at.map_or(Some(&mut self.home), |id| self.rounds.places.get_mut(&id)) else {
            return Ok(());
        };
        match message {
            ClientMessage::Hello { .. } | ClientMessage::Ask {} => return self.throw_out(id, BAD_MESSAGE),
            ClientMessage::Commands { list } => {
                if let Err(why) = guest.receive(&place.game, list) {
                    return self.throw_out(id, why);
                }
            }
            ClientMessage::Moves { list } => guest.moves.receive(&list),
            ClientMessage::Swings { list } => guest.moves.receive(&list),
            ClientMessage::RequestSite { site } => {
                if guest.ask_again(site, place.game.step()) {
                    // The same changes must give the same site, so this is a bug to look into.
                    say(&format!("site {} differs for {}", site.0, guest.name));
                }
            }
            ClientMessage::Ping { id: ping } => {
                let step = place.game.step();
                self.send(id, &ServerMessage::Pong { id: ping, step });
            }
            ClientMessage::Ready { yes, map, wants } => {
                (guest.ready, guest.wants) = (yes.then_some(map), wants);
            }
            ClientMessage::Bye {} => {
                self.leave(id)?;
                self.held.remove(&id);
                self.listener.disconnect(id);
            }
            ClientMessage::Say { text } if command(&text).is_some() => {
                let (by, team) = (guest.name.clone(), guest.team);
                let of = command(&text).filter(|(word, _)| word.eq_ignore_ascii_case("/report"));
                if let Some((_, of)) = of {
                    if self.talk.entry(by.clone()).or_default().may(now) {
                        self.report(id, team, &by, of);
                    }
                }
            }
            ClientMessage::Say { text } => {
                let said = self.talk.entry(guest.name.clone()).or_default().said(now, guest.player, &guest.name, &text);
                let team = guest.team;
                if let Some(said) = said {
                    // Wherever they are, at home or away in a round.
                    self.tell_team(team, None, &said);
                }
            }
            ClientMessage::Point { pos } => {
                let talk = self.talk.entry(guest.name.clone()).or_default();
                let pointed = talk.pointed(now, &place.game, guest.player, &guest.name, pos);
                let (team, at) = (guest.team, guest.at);
                if let Some(pointed) = pointed {
                    place.news.doings.gestures(guest.player, Some(Doing::Points {}), place.game.step());
                    // A place means something only to those on the same map.
                    self.tell_team(team, Some(at), &pointed);
                }
            }
            ClientMessage::Voice { number, sound } => self.speaks(id, number, &sound, now),
            // Away in a round the places at home would mean nothing.
            ClientMessage::LookOver {} if guest.at.is_none() => self.overviews.ask(guest.team, id),
            ClientMessage::LookOver {} => {}
            ClientMessage::Hears { team, others } => guest.voice.hears(team, others),
            ClientMessage::Emote { kind: SWINGS_AT_NOTHING } => {
                place.news.doings.swings(&place.game.world, guest.player, place.game.step());
            }
            ClientMessage::Holds { tool } => place.news.doings.holds(&place.game.world, guest.player, tool),
            ClientMessage::Emote { kind } => {
                let gesture = kind.checked_sub(1).and_then(|n| EMOTES.get(usize::from(n))).copied();
                if gesture.is_none() || self.talk.entry(guest.name.clone()).or_default().may(now) {
                    place.news.doings.gestures(guest.player, gesture, place.game.step());
                }
            }
        }
        Ok(())
    }

    /// Notes it for whoever runs the world, and shows the line to nobody but the one who
    /// reports and the owner. The one who is reported learns nothing.
    fn report(&mut self, id: ConnectionId, team: TeamId, by: &str, of: &str) {
        let Some(player) = self.home.game.person(by).map(|p| p.player) else { return };
        // Everybody who has played here, and whoever visits right now.
        let known = self.home.game.people().map(|(name, _)| name);
        let all: Vec<&str> = known.chain(self.clients.values().filter_map(Client::name)).filter(|n| *n != by).collect();
        let exact = all.iter().find(|n| shown(n) == of);
        let like = || all.iter().find(|n| shown(n).to_lowercase() == of.to_lowercase());
        let Some(of) = exact.or_else(like).map(|n| (*n).to_owned()) else { return };
        let (by_name, of_name) = (shown(by), shown(&of));
        // Once for each pair is enough; the answer comes all the same.
        if !self.reported.contains(&(by.to_owned(), of.clone())) {
            let lately = self.talk.get(&of).into_iter().flat_map(Talk::lately);
            if let Err(e) = crate::reports::add(&self.folder, by_name, of_name, lately) {
                say(&format!("a report could not be noted: {e}"));
                return;
            }
            self.reported.insert((by.to_owned(), of.clone()));
            say(&format!("{by_name} reports {of_name} (team {})", team.0 + 1));
        }
        let line = ServerMessage::Said { player, name: by_name.into(), text: format!("/report {of_name}") };
        let owners = self
            .clients
            .iter()
            .filter(|(c, one)| **c != id && one.name().is_some_and(|name| name != of && self.is_owner(name)));
        let mut to: Vec<ConnectionId> = owners.map(|(c, _)| *c).collect();
        to.push(id);
        for id in to {
            self.send(id, &line);
        }
    }

    /// For somebody who is not in yet.
    fn pong(&mut self, id: ConnectionId, ping: u64) {
        let step = self.home.game.step();
        self.send(id, &ServerMessage::Pong { id: ping, step });
    }

    /// To everybody of the team who is in, and to nobody else. `at`: only to those there.
    fn tell_team(&mut self, team: TeamId, at: Option<Option<u64>>, message: &ServerMessage) {
        let theirs = |(id, c): (&ConnectionId, &Client)| {
            matches!(c, Client::Playing(g) if g.team == team && at.is_none_or(|at| g.at == at)).then_some(*id)
        };
        let all: Vec<ConnectionId> = self.clients.iter().filter_map(theirs).collect();
        for id in all {
            self.send(id, message);
        }
    }

    /// What anybody may know who has found this server.
    fn about(&self, all: bool) -> ServerMessage {
        let (teams, places) = self.home.game.teams();
        let few = |n: usize| n.try_into().unwrap_or(u8::MAX);
        let online = |team| self.clients.values().filter(|c| matches!(c, Client::Playing(g) if g.team == team)).count();
        let count = |team| TeamCount {
            members: few(self.home.game.members(team)),
            online: few(online(team)),
            places: few(places),
        };
        let mut name = self.options.name.clone();
        name.truncate(name.floor_char_boundary(LONGEST_WORLD_NAME));
        let teams = teams.take(MOST_TEAMS_TOLD).map(count).collect();
        let private = self.home.game.is_private();
        let (name, teams) = if all { (name, teams) } else { (String::new(), vec![]) };
        ServerMessage::World { name, teams, private }
    }

    /// The first message: compares versions and content.
    fn open_up(&mut self, id: ConnectionId, channel: Channel, bytes: &[u8], since: u64) {
        let opening = Opening::decode(bytes).ok().filter(|_| channel == Channel::Reliable);
        let reply = opening.map(|theirs| self.opening.answer(&theirs));
        let go_on = reply.as_ref().is_some_and(|r| r.refusal.is_none());
        if let Some(reply) = reply {
            let _ = self.listener.send(id, Channel::Reliable, reply.encode());
        } else if channel == Channel::Lossy {
            return; // it overtook the opening
        }
        if go_on {
            self.clients.insert(id, Client::Known { since, asked: false });
        } else {
            self.listener.disconnect(id);
            self.clients.remove(&id);
        }
    }

    fn hello(
        &mut self,
        id: ConnectionId,
        name: String,
        team: TeamId,
        token: &Token,
        run: u64,
        code: &JoinCode,
    ) -> Result<(), String> {
        let hash = token_hash(token);
        if token.0.starts_with(TICKET) {
            return self.visitor_hello(id, Waiting { name, team, token: token.clone(), run, code: code.clone() });
        }
        if token.0.len() < SHORTEST_TOKEN {
            self.part(id, No::NotYou.text(), false, End::NotYou {});
            return Ok(());
        }
        if self.shut && self.options.owner != Some(hash) {
            return self.shut_out(id);
        }
        let game = &self.home.game;
        if self.options.by_invitation && game.is_private() && game.teams().0.next().is_none() && !game.has_invites() {
            self.part(id, "Nobody has been invited to this home yet.", true, End::Other {});
            return Ok(());
        }
        if self.options.owner.is_some_and(|owner| owner != hash) && self.home.game.teams().0.next().is_none() {
            self.part(id, "The owner of this world has not begun yet.", true, End::Other {});
            return Ok(());
        }
        // Whoever has guessed wrong waits, whether the next one would be right or not. A
        // player who is known needs no code.
        let (from, step) = (self.listener.from(id), self.home.game.step());
        // In a private home also who takes a name of somebody here: or the count would tell the names.
        let own_key = self.home.game.has_key(&name)
            && !(self.home.game.is_private() && self.home.game.is_somebody_else(&name, &hash));
        let guesses = !self.options.open_teams && !code.is_empty() && !own_key;
        if let Some(seconds) = from.filter(|_| guesses).and_then(|from| self.guesses.wait(from, step)) {
            self.part(id, &format!("Too many wrong join codes. Try again in {seconds} seconds."), false, End::Other {});
            return Ok(());
        }
        let known = self.home.game.person(&name).is_some();
        let team = match team {
            // One team for good. Whatever is asked for, and also of who is not known: the answer tells no names.
            _ if self.home.game.is_private() => Ok(TeamId(0)),
            // Whoever is known stays in their team.
            _ if known || self.options.open_teams && team != ANY_TEAM => Ok(team),
            ANY_TEAM if self.options.open_teams => Ok(TeamId(0)),
            ANY_TEAM => self.home.game.find_team(code, self.options.one_team),
            _ if self.options.one_team && team.0 != 0 => Err(No::UnknownTeam),
            _ => Ok(team),
        };
        let asked = (!self.options.open_teams).then_some(code);
        let may = team
            .and_then(|team| self.home.game.may_join(&name, team, &hash, asked, crate::owner::now()).map(|()| team));
        let team = may.as_ref().copied().unwrap_or(ANY_TEAM);
        if let Err(no) = may {
            if let (No::WrongCode, Some(from)) = (no, from) {
                self.guesses.wrong(from, step);
            }
            self.part(id, no.text(), false, no.end());
            return Ok(());
        }
        let same = |(other, c): &(&ConnectionId, &Client)| **other != id && c.name() == Some(&name);
        let older = self.clients.iter().find(same).map(|(id, _)| *id);
        if !self.listener.admit(id, older) {
            self.part(id, "This server is full.", true, End::WorldFull {});
            return Ok(());
        }
        if let Some(older) = older {
            self.leave(older)?;
            self.part(older, "You are now playing from another place.", false, End::Elsewhere {});
        }
        // Before anything else, also for somebody who is on a trip: from here on nobody else gets the name.
        let key = Entry::Key { name: name.clone(), token: hash };
        if known && !self.home.game.has_key(&name) {
            let _ = self.home.carry_out(&key)?;
        }
        let waiting = Waiting { name, team, token: token.clone(), run, code: code.clone() };
        // Home is the door: where somebody is, the home world says.
        let world = &self.home.game.world;
        let away = self
            .home
            .game
            .person(&waiting.name)
            .and_then(|p| Some((world.trips()?.away(p.player)?.host, world.players().get(p.player)?.team)));
        if let Some((host, team)) = away {
            // A round has its own list, which may be behind: after a new key, or when the server died between the two.
            let round = self.rounds.places.get_mut(&host);
            if let Some(round) = round.filter(|p| p.game.person(&waiting.name).is_some_and(|p| p.token != hash)) {
                let _ = round.carry_out(&key)?;
            }
            let inside = self.rounds.places.get(&host).is_some_and(|p| {
                let player = p.game.person(&waiting.name).map(|p| p.player);
                player.is_some_and(|id| p.game.world.round().is_some_and(|r| r.pocket(id).is_some()))
            });
            if inside && self.join_round(host, &waiting, team)?.is_some() {
                self.welcome(id, Some(host), &waiting, team);
            } else {
                self.clients.insert(id, Client::Waiting(Box::new(waiting)));
            }
            return Ok(());
        }
        let new = self.home.game.code(team).is_none().then(|| JoinCode::from_random(files::random()));
        let join = Entry::Join { name: waiting.name.clone(), team, token: hash, run, code: new };
        if self.home.carry_out(&join)?.is_err() {
            self.part(id, "You can't join now.", false, End::Other {});
            return Ok(());
        }
        let Some(person) = self.home.game.person(&waiting.name) else { return Ok(()) };
        let team = self.home.game.world.players().get(person.player).map_or(team, |p| p.team);
        say(&format!("{} joined team {}", waiting.name, team.0));
        self.welcome(id, None, &waiting, team);
        Ok(())
    }

    /// Notes in a round that somebody is there, and gives their number in it.
    pub(crate) fn join_round(&mut self, round: u64, who: &Waiting, team: TeamId) -> Result<Option<PlayerId>, String> {
        let Some(place) = self.rounds.places.get_mut(&round) else { return Ok(None) };
        let join =
            Entry::Join { name: who.name.clone(), team, token: token_hash(&who.token), run: who.run, code: None };
        if place.carry_out(&join)?.is_err() {
            return Ok(None);
        }
        Ok(place.game.person(&who.name).map(|p| p.player))
    }

    /// Somebody who has joined the home world (`at: None`) or a round plays from now on.
    pub(crate) fn welcome(&mut self, id: ConnectionId, at: Option<u64>, who: &Waiting, team: TeamId) {
        let (place, map) = match at {
            None => (&self.home, self.map),
            Some(round) => match self.rounds.places.get(&round) {
                Some(place) => {
                    (place, place.game.destination.unwrap_or_else(|| StateHash::of(&place.game.world.map().to_pack())))
                }
                _ => return,
            },
        };
        let Some(person) = place.game.person(&who.name) else { return };
        let (player, done, same_run) = (person.player, person.done, person.done_by == person.run);
        let code = self.home.game.code(team).cloned().unwrap_or_default();
        let step = place.game.step();
        let scale = u8::try_from(place.game.world.map().scale()).unwrap_or(u8::MAX);
        let welcome =
            ServerMessage::Welcome { player, team, step, done, same_run, map, code, world: place.world, scale };
        let mut guest = Guest::new(&place.game, who.name.clone(), player, team, welcome);
        guest.at = at;
        if self.home.game.is_private() {
            let world = self.about(true);
            self.send(id, &world);
        }
        self.clients.insert(id, Client::Playing(Box::new(guest)));
    }

    pub fn is_private(&self) -> bool {
        self.home.game.is_private()
    }

    /// See `Game::land_changed`.
    pub fn land_changed(&self) -> bool {
        self.home.game.land_changed()
    }

    /// Stops in good order: everybody leaves, a last save is written, and the log is closed.
    pub fn stop(mut self) -> Result<(), String> {
        while !self.rest(Duration::from_secs(1))? {}
        self.rounds.finish()?;
        let all: Vec<ConnectionId> = self.clients.keys().copied().collect();
        for id in all {
            if matches!(self.clients.get(&id), Some(Client::New { .. })) {
                // It waits for a `Reply` and would take any other message for a fault. When the
                // line just ends, it tries again.
                continue;
            }
            self.leave(id)?;
            self.part(id, "The server stops.", true, End::Closed {});
        }
        self.listener.close();
        for place in std::mem::take(&mut self.rounds.places).into_values() {
            place.close(self.opening.content)?;
        }
        self.home.close(self.opening.content)
    }
}

/// What somebody does whose line went dead: the same as before, but their feet stand still. Whoever holds a guard
/// still holds it. None if they stand already.
fn standing(world: &ff_world::World, player: PlayerId) -> Option<PlayerCommand> {
    let still = Axis::new(0);
    if world.fights().is_armed(player) {
        let (_, w) = world.fights().wishes().find(|(id, _)| *id == player)?;
        let ff_world::Wish { seen, yaw, pitch, turn, reach, buttons, right, forward } = *w;
        let goes = (right, forward) != (still, still);
        return goes.then_some(PlayerCommand::Fight {
            seen,
            yaw,
            pitch,
            turn,
            reach,
            buttons,
            right: still,
            forward: still,
        });
    }
    let p = world.players().get(player).filter(|p| p.here)?;
    let command = PlayerCommand::Move { right: still, forward: still, turn: p.input.turn, jump: false, sprint: false };
    (!same_input(&p.input, &command)).then_some(command)
}

fn same_input(now: &ff_players::Input, new: &PlayerCommand) -> bool {
    let ff_players::Input { right, forward, turn, jump, sprint, crouch } = *now;
    if crouch {
        return *new == PlayerCommand::Creep { right: Axis::new(right), forward: Axis::new(forward), turn };
    }
    *new == PlayerCommand::Move { right: Axis::new(right), forward: Axis::new(forward), turn, jump, sprint }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_client_core::{Client as Player, State as Shown};
    use std::net::UdpSocket;
    use std::time::Instant;

    struct Folder(std::path::PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn server(name: &str) -> (Server, Arc<Content>, Arc<Map>, Folder) {
        let folder = Folder(std::env::temp_dir().join(format!("ff-server-{name}-{}", std::process::id())));
        let content = Arc::new(ff_client_core::content().unwrap());
        let map = Arc::new(Map::test_map(&content));
        let options = Options { new: Some(1), ..Options::default() };
        let server = Server::open(&folder.0, content.clone(), map.clone(), options).unwrap();
        (server, content, map, folder)
    }

    fn wait_for_the_end(server: &Server) {
        while server.listener.is_open() {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_broken_network_is_opened_again() {
        let (mut server, content, map, _folder) = server("breakdown");
        let (address, token) = (server.invitation(), "a secret that is long enough");
        let mut ada = Player::connect(content, map, &address, "Ada", ff_api::TeamId(0), token).unwrap();
        let mut play = |server: &mut Server, until: &dyn Fn(&Server, &Player) -> bool| {
            // The client only notices after 10 s without a sign of life.
            for _ in 0..60 * 25 {
                if until(server, &ada) {
                    return;
                }
                server.step().unwrap();
                ada.update(16_667);
                std::thread::sleep(Duration::from_millis(16));
            }
            panic!("{:?}", ada.state());
        };
        play(&mut server, &|_, ada| *ada.state() == Shown::Playing);
        server.listener.break_down();
        wait_for_the_end(&server);
        server.step().unwrap();
        assert_eq!((server.players(), server.invitation()), (0, address.clone()));
        assert!(server.listener.is_open());
        play(&mut server, &|server, ada| server.players() == 1 && *ada.state() == Shown::Playing);
        server.stop().unwrap();
    }

    #[test]
    fn who_comes_while_the_server_stops_tries_again() {
        let (mut server, content, map, _folder) = server("late");
        let (address, token) = (server.invitation(), "a secret that is long enough");
        let mut ada = Player::connect(content, map, &address, "Ada", ff_api::TeamId(0), token).unwrap();
        let started = Instant::now();
        while server.clients.is_empty() {
            assert!(started.elapsed() < Duration::from_secs(20));
            ada.update(16_667);
            // What `step` does first. Her opening is not read any more.
            for (id, event) in server.listener.poll() {
                if matches!(event, Event::Connected) {
                    server.clients.insert(id, Client::New { since: 0 });
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        server.stop().unwrap();
        for _ in 0..200 {
            ada.update(16_667);
            assert!(!matches!(ada.state(), Shown::Ended(_)), "{:?}", ada.state());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Others see it, and nothing is written about it.
    #[test]
    fn looking_up_is_not_in_the_log() {
        let (mut server, content, map, _folder) = server("look-up");
        // A clock that runs as fast as the world: a real one would be told again in between.
        static STEPS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        use std::sync::atomic::Ordering::Relaxed;
        server.options.clock = || Duration::from_micros(STEPS.load(Relaxed) * 1_000_000 / STEPS_PER_SECOND);
        let (address, token) = (server.invitation(), "a secret that is long enough");
        let mut ada = Player::connect(content, map, &address, "Ada", ff_api::TeamId(0), token).unwrap();
        let mut play = |server: &mut Server, look_up: f32| {
            ada.look_up(look_up);
            STEPS.fetch_add(1, Relaxed);
            server.step().unwrap();
            ada.update(16_667);
            std::thread::sleep(Duration::from_millis(4));
            *ada.state() == Shown::Playing
        };
        while !play(&mut server, 0.0) || !server.home.game.step().is_multiple_of(60) {}
        (0..60).for_each(|_| _ = play(&mut server, 0.0));
        let written = |server: &mut Server, looks: &mut dyn FnMut(&mut Server, u32)| {
            let before = server.home.store.log_bytes();
            (0..120).for_each(|n| looks(server, n));
            server.home.store.log_bytes() - before
        };
        let still = written(&mut server, &mut |s, _| _ = play(s, 0.0));
        let mut seen = std::collections::BTreeSet::new();
        let looks = written(&mut server, &mut |s, n| {
            play(s, (n % 30) as f32 * 6.0 - 90.0);
            seen.insert(s.home.news.doings.look_up(ff_api::PlayerId(1)));
        });
        assert!(seen.len() > 20, "{seen:?}");
        assert_eq!(looks, still);
        server.stop().unwrap();
    }

    #[test]
    fn a_long_log_is_ended_by_a_save() {
        let (mut server, content, map, folder) = server("long-log");
        assert!(server.options.save_every_steps > 6000, "no other save comes in between");
        let long = 1000;
        server.options.longest_log = long;
        let (mut shorter, mut before) = (0, server.home.store.log_bytes());
        for _ in 0..6000 {
            server.step().unwrap();
            if server.home.store.log_bytes() < before {
                shorter += 1;
                assert!(before > long);
            }
            before = server.home.store.log_bytes();
            assert!(before < 2 * long, "{before}");
            if server.home.store.is_saving() {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        assert!(shorter >= 2, "{shorter}");
        // As after a power cut. The replay compares every hash on its way.
        let step = server.home.game.step();
        drop(server);
        let again = Server::open(&folder.0, content, map, Options::default()).unwrap();
        assert!(again.home.game.step() >= step - STEPS_PER_TICK && again.home.game.step() <= step);
    }

    #[test]
    fn a_server_that_nobody_can_reach_stops_and_says_why() {
        let (mut server, .., _folder) = server("unreachable");
        server.listener.break_down();
        wait_for_the_end(&server);
        let thief = loop {
            if let Ok(socket) = UdpSocket::bind(server.address()) {
                break socket;
            }
        };
        let mut good = 0;
        let why = loop {
            match server.step() {
                Ok(()) => good += 1,
                Err(why) => break why,
            }
        };
        assert_eq!(good / STEPS_PER_SECOND, u64::from(MOST_BREAKDOWNS));
        assert!(why.contains(&server.address().to_string()) && why.contains("stops"), "{why}");
        drop(thief);
    }
}
