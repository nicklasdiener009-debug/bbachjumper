//! Raids on other servers. The lobby matches, and keeps the ledger of the trips there.
//!
//! What matters follows from what is saved: the raider's trip in the home world, the visitor
//! in the raided one. Matches, tickets and questions are made anew after a restart.
//!
//! The way of a raider: `Cross` in the home world, `Depart`, the home world opens the trip
//! in the ledger, and at its door the raider gets the other server's address and a ticket.
//! There the visit is carried out with what the ledger says they brought. When they leave,
//! that server closes the trip, and home takes what the ledger says comes back.

use crate::files;
use crate::game::{token_hash, visitor_key, Entry};
use crate::matchmaking::Matchmaking;
use crate::rounds::{add_pieces, coming_home, named, numbered, Fact};
use crate::server::{say, Client, Server, Waiting};
use ff_api::{Deeds, PlayerId, ServerCommand, TripId};
use ff_base::Wire;
use ff_net::{Channel, Connection, ConnectionId, Event, Fingerprint, Limits};
use ff_protocol::{
    End, LedgerAnswer, LedgerNo, LedgerRequest, LineState, LobbyAnswer, LobbyRequest, NamedGoods, ServerMessage, Token,
    Visitor, LONGEST_ADDRESS, MOST_PLACES,
};
use ff_raids::{RaidId, Side};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::net::{SocketAddr, ToSocketAddrs};
use std::path::Path;
use std::time::{Duration, Instant};

/// How the token of a visitor begins.
pub(crate) const TICKET: &str = "visit:";
/// Between two questions of the same kind.
const PAUSE: Duration = Duration::from_millis(500);
/// Who is away and not at the door is asked after less often.
const SELDOM: Duration = Duration::from_secs(5);
/// A visitor who can't be let in by then is sent home.
const LOST: Duration = Duration::from_secs(60);
/// The list of visitors is asked for twice a second: whom it doesn't name by then is nobody.
const UNKNOWN: Duration = Duration::from_secs(3);
/// Raids of this number and higher are between teams of one world.
const OWN_RAIDS: u64 = 1 << 63;

/// A question that has no answer yet. Answers come in the order of the questions.
#[derive(Debug)]
enum Asked {
    Match,
    /// Where the running raids lead.
    LookUp,
    /// Who is about to cross, before the trip is opened: the other world cancels a trip
    /// that it knows nothing about.
    Announce(TripId),
    Open(TripId),
    /// With those who stood at the door when it was asked: only they may be sent over.
    Get(TripId, Vec<ConnectionId>),
    Cross(TripId, ConnectionId, String),
    Visitors,
    Close(TripId),
    Cancel(TripId),
}

impl Asked {
    fn about(&self) -> (u8, Option<TripId>) {
        match self {
            Asked::Match => (1, None),
            Asked::LookUp => (9, None),
            Asked::Announce(t) => (8, Some(*t)),
            Asked::Open(t) => (2, Some(*t)),
            Asked::Get(t, _) => (3, Some(*t)),
            Asked::Cross(t, ..) => (4, Some(*t)),
            Asked::Visitors => (5, None),
            Asked::Close(t) => (6, Some(*t)),
            Asked::Cancel(t) => (7, Some(*t)),
        }
    }
}

pub(crate) struct Abroad {
    key: [u8; 32],
    lobby: (SocketAddr, Fingerprint),
    /// Of this server, as it listens.
    address: String,
    line: Option<Connection>,
    retry: Instant,
    asked: VecDeque<Asked>,
    sent: BTreeMap<(u8, Option<TripId>), Instant>,
    matching: Matchmaking,
    /// By raid: the other world and where its server is.
    against: BTreeMap<u64, (u64, String)>,
    visitors: Vec<Visitor>,
    /// The ledger was asked to cancel these, so they must not come in any more.
    cancelled: BTreeSet<TripId>,
    /// Visitors who play here, until the ledger has taken their trip back.
    guests: BTreeMap<ConnectionId, TripId>,
    /// Visitors at the door, and since when.
    door: BTreeMap<ConnectionId, Instant>,
}

/// The key by which the lobby knows this world. Made at the first start with a lobby.
fn key(folder: &Path) -> Result<[u8; 32], String> {
    let path = folder.join("lobby_key");
    let wrong = |e: std::io::Error| format!("{}: {e}", path.display());
    match fs::read(&path) {
        Ok(bytes) => bytes.try_into().map_err(|_| format!("{} is damaged", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let mut new = [0; 32];
            new.chunks_mut(8).for_each(|c| c.copy_from_slice(&files::random().to_le_bytes()));
            files::write_private(&path, &new).map_err(wrong)?;
            Ok(new)
        }
        Err(e) => Err(wrong(e)),
    }
}

/// What the lobby gives to the other server: where players find this one, as many places as fit.
fn found_at(places: &[String], own: &str) -> String {
    let (listens, fingerprint) = own.split_once('#').unwrap_or((own, ""));
    let mut all = String::new();
    for place in places.iter().take(MOST_PLACES) {
        if all.len() + place.len() + fingerprint.len() + 2 <= LONGEST_ADDRESS {
            all += if all.is_empty() { "" } else { "," };
            all += place;
        }
    }
    format!("{}#{fingerprint}", if all.is_empty() { listens } else { &all })
}

impl Abroad {
    pub fn open(folder: &Path, lobby: &str, address: String) -> Result<Self, String> {
        let wrong = || format!("--lobby: `{lobby}` is not ADDRESS#FINGERPRINT");
        let (at, fingerprint) = lobby.split_once('#').ok_or_else(wrong)?;
        let mut found = at.to_socket_addrs().map_err(|e| match e.kind() {
            std::io::ErrorKind::InvalidInput => wrong(),
            _ => format!("can't find the lobby {at}: {e}"),
        })?;
        let at = found.next().ok_or_else(wrong)?;
        let lobby = (at, fingerprint.parse().map_err(|_| wrong())?);
        Ok(Self {
            key: key(folder)?,
            lobby,
            address,
            line: None,
            retry: Instant::now(),
            asked: VecDeque::new(),
            sent: BTreeMap::new(),
            matching: Matchmaking::default(),
            against: BTreeMap::new(),
            visitors: Vec::new(),
            cancelled: BTreeSet::new(),
            guests: BTreeMap::new(),
            door: BTreeMap::new(),
        })
    }

    /// What the world is told when its bound teams wait for an opponent. Empty while the
    /// lobby may still answer.
    pub fn open_raids(&mut self, now: u64, hour: u32) -> Vec<ServerCommand> {
        self.note_matches();
        self.matching.open(now, hour)
    }

    fn note_matches(&mut self) {
        for m in self.matching.matches() {
            self.against.insert(m.raid, (m.world, m.address.clone()));
        }
    }

    /// May a question of this kind go out now?
    fn due(&self, about: (u8, Option<TripId>), pause: Duration) -> bool {
        !self.asked.iter().any(|a| a.about() == about) && self.sent.get(&about).is_none_or(|at| at.elapsed() >= pause)
    }

    fn ask(&mut self, asked: Asked, request: &LobbyRequest) {
        let Some(line) = &mut self.line else { return };
        let mut bytes = self.key.to_vec();
        request.put(&mut bytes);
        if line.send(Channel::Reliable, bytes).is_ok() {
            self.sent.insert(asked.about(), Instant::now());
            self.asked.push_back(asked);
        }
    }

    fn ledger(&mut self, asked: Asked, request: LedgerRequest) {
        self.ask(asked, &LobbyRequest::Ledger { request });
    }

    /// The answers that have come, each with its question.
    fn answers(&mut self) -> Vec<(Asked, LobbyAnswer)> {
        if self.line.is_none() && Instant::now() >= self.retry {
            self.retry = Instant::now() + PAUSE;
            self.line = Connection::open(self.lobby.0, self.lobby.1, Limits::client()).ok();
        }
        let mut out = Vec::new();
        let mut lost = false;
        for event in self.line.as_mut().map(Connection::poll).unwrap_or_default() {
            match event {
                Event::Message { bytes, .. } => match (LobbyAnswer::from_bytes(&bytes), self.asked.pop_front()) {
                    (Ok(answer), Some(asked)) => out.push((asked, answer)),
                    _ => lost = true,
                },
                Event::Disconnected { .. } => lost = true,
                Event::Connected => {}
            }
        }
        if lost {
            (self.line, self.asked) = (None, VecDeque::new());
        }
        out
    }
}

impl Server {
    /// What the lobby's `worlds` file needs for this world.
    pub fn lobby_line(&self) -> Option<String> {
        let key = self.abroad.as_ref()?.key;
        let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
        Some(format!("{} {hex}", self.home.world))
    }

    /// Takes the next step of every raid on or from another server.
    pub(crate) fn pump_abroad(&mut self) -> Result<(), String> {
        let Some(mut abroad) = self.abroad.take() else { return Ok(()) };
        let done = self.abroad_tick(&mut abroad);
        self.abroad = Some(abroad);
        done
    }

    fn abroad_tick(&mut self, a: &mut Abroad) -> Result<(), String> {
        for (asked, answer) in a.answers() {
            self.answered(a, asked, answer)?;
        }
        let now = (self.options.clock)().as_secs();
        if a.due((1, None), Duration::ZERO) {
            let bound = self.home.game.world.bound_for_raids();
            let address = found_at(&self.places, &a.address);
            if let Some(request) = a.matching.ask(now, bound, self.opening.content, &address) {
                a.ask(Asked::Match, &request);
            }
        }
        self.look_up_raids(a);
        self.depart_raiders(a)?;
        self.ask_after_travellers(a)?;
        if a.due((5, None), PAUSE) {
            a.ask(Asked::Visitors, &LobbyRequest::Visitors {});
        }
        let leaving: Vec<(TripId, NamedGoods, Deeds)> = {
            let world = &self.home.game.world;
            let goods = |t, g: &BTreeMap<_, u64>| {
                let mut goods = named(world.content(), g.iter().map(|(i, n)| (*i, *n)));
                add_pieces(&mut goods, world.content(), world.carried_pieces(t));
                goods
            };
            world.guests().leaving.iter().map(|(t, g)| (*t, goods(*t, g), world.deeds(*t))).collect()
        };
        for (trip, home, deeds) in leaving {
            if a.due((6, Some(trip)), PAUSE) && self.on_disk(Fact::Ended, trip) {
                let request = match deeds == Deeds::default() {
                    true => LedgerRequest::Close { trip, home },
                    false => LedgerRequest::CloseRaid { trip, home, deeds },
                };
                a.ledger(Asked::Close(trip), request);
            }
        }
        a.guests.retain(|c, _| self.clients.contains_key(c));
        a.door.retain(|c, _| self.clients.contains_key(c));
        Ok(())
    }

    /// After a restart the raids go on, and where they lead has to be asked again.
    fn look_up_raids(&mut self, a: &mut Abroad) {
        let world = &self.home.game.world;
        let raids = world.raids();
        let unknown = world
            .players()
            .all()
            .filter_map(|(_, p)| raids.raid_by(p.team))
            .find(|raid| raid.0 < OWN_RAIDS && !a.against.contains_key(&raid.0));
        if let Some(raid) = unknown.filter(|_| a.due((9, None), SELDOM)) {
            let hour = u32::try_from(raid.0 >> 16).unwrap_or(u32::MAX);
            a.ask(Asked::LookUp, &LobbyRequest::Matches { hour });
        }
    }

    /// Those who have crossed leave this world.
    fn depart_raiders(&mut self, a: &Abroad) -> Result<(), String> {
        let world = &self.home.game.world;
        let gone: Vec<(PlayerId, u64)> = world
            .players()
            .all()
            .filter(|(id, p)| p.here && world.trips().is_none_or(|t| t.away(*id).is_none()))
            .filter_map(|(id, _)| Some((id, world.raids().away_in(id)?.0)))
            .filter(|(_, raid)| *raid < OWN_RAIDS)
            .filter_map(|(id, raid)| Some((id, a.against.get(&raid)?.0)))
            .collect();
        let home = self.home.world;
        for (player, host) in gone {
            self.at_home(ServerCommand::Depart { player, home, host })?;
        }
        Ok(())
    }

    fn ask_after_travellers(&mut self, a: &mut Abroad) -> Result<(), String> {
        let world = &self.home.game.world;
        let content = world.content();
        let abroad: Vec<_> = world
            .trips()
            .into_iter()
            .flat_map(|t| t.travellers())
            .filter(|(_, away)| !self.rounds.is_round(away.host))
            .filter_map(|(p, away)| Some((world.players().get(p)?.name.clone(), away)))
            .map(|(name, away)| {
                let mut goods = named(content, away.goods.iter().map(|(i, n)| (*i, *n)));
                add_pieces(&mut goods, content, world.taken_pieces(away.trip));
                (name, away.trip, away.host, away.stage == (ff_trips::Stage::Departing {}), goods)
            })
            .collect();
        for (player, trip, host, departing, goods) in abroad {
            if departing {
                if a.due((2, Some(trip)), PAUSE) && self.on_disk(Fact::Left, trip) {
                    if let Some(raid) = self.raid_against(a, host) {
                        let request = LobbyRequest::Cross { trip, raid, name: player.clone(), ticket: [0; 32] };
                        a.ask(Asked::Announce(trip), &request);
                    }
                    let content = self.opening.content;
                    a.ledger(Asked::Open(trip), LedgerRequest::Open { trip, player, host, content, goods });
                }
                continue;
            }
            let at_door: Vec<ConnectionId> = self
                .clients
                .iter()
                .filter(|(_, c)| matches!(c, Client::Waiting(w) if w.name == player && !w.is_visitor()))
                .map(|(c, _)| *c)
                .collect();
            let pause = if at_door.is_empty() { SELDOM } else { PAUSE };
            if a.due((3, Some(trip)), pause) && a.due((4, Some(trip)), Duration::ZERO) {
                a.ledger(Asked::Get(trip, at_door), LedgerRequest::Get { trip });
            }
        }
        Ok(())
    }

    fn answered(&mut self, a: &mut Abroad, asked: Asked, answer: LobbyAnswer) -> Result<(), String> {
        match (asked, answer) {
            (Asked::Announce(_), LobbyAnswer::Noted {}) => {}
            (Asked::LookUp, LobbyAnswer::Matches { matches }) => {
                a.against.extend(matches.into_iter().map(|m| (m.raid, (m.world, m.address))));
            }
            // The lobby was restarted as well and knows nothing any more.
            (Asked::LookUp, _) => {}
            (Asked::Match, answer) => {
                a.matching.answer(answer);
                a.note_matches();
            }
            (Asked::Open(trip), LobbyAnswer::Ledger { answer }) => match answer {
                LedgerAnswer::Now { .. } => self.at_home(ServerCommand::TripOpened { trip })?,
                // It was never opened and never will be.
                LedgerAnswer::No { why: LedgerNo::HostGone {} } => {
                    let world = &self.home.game.world;
                    let sent = world.trips().and_then(|t| t.travellers().find(|(_, a)| a.trip == trip));
                    if let Some(goods) = sent.map(|(_, a)| a.goods.clone()) {
                        self.at_home(ServerCommand::NeverWent { trip })?;
                        self.at_home(ServerCommand::TripEnded { trip, goods })?;
                    }
                }
                other => say(&format!("trip {trip:?} is not opened: {other:?}")),
            },
            (Asked::Get(trip, at_door), LobbyAnswer::Ledger { answer: LedgerAnswer::Now { line } }) => {
                let goods = match &line.state {
                    LineState::Open {} => {
                        self.send_over(a, trip, &line.player, line.host, at_door);
                        return Ok(());
                    }
                    LineState::Closed { home } | LineState::Raided { home, .. } => home,
                    LineState::Cancelled {} => &line.brought,
                    LineState::Void {} => &line.owns,
                };
                match coming_home(self.home.game.world.content(), &line, goods) {
                    Some(commands) => commands.into_iter().try_for_each(|c| self.at_home(c))?,
                    None => say(&format!("trip {trip:?} brings goods that this content does not know")),
                }
            }
            (Asked::Cross(trip, client, ticket), LobbyAnswer::Noted {}) => {
                let world = &self.home.game.world;
                let host =
                    world.trips().and_then(|t| t.travellers().find(|(_, a)| a.trip == trip)).map(|(_, a)| a.host);
                let address = a.against.values().rev().find(|(w, _)| Some(*w) == host).map(|(_, at)| at.clone());
                if let (Some(address), true) = (address, matches!(self.clients.get(&client), Some(Client::Waiting(_))))
                {
                    self.send(client, &ServerMessage::Abroad { address, ticket });
                    self.part(client, "You cross over.", true, End::Crossing {});
                }
            }
            (Asked::Visitors, LobbyAnswer::Visitors { list }) => {
                a.visitors = list;
                a.cancelled.retain(|t| a.visitors.iter().any(|v| v.trip == *t));
                let world = &self.home.game.world;
                let here = |t| world.guests().here.values().any(|g| g.trip == t);
                let over = |raid: u64| {
                    let hour = u32::try_from(raid >> 16).unwrap_or(u32::MAX);
                    !world.raids().is_running(RaidId(raid)) && world.raids().is_over(hour)
                };
                // Nobody will ever be let in on these.
                let never: Vec<TripId> = a
                    .visitors
                    .iter()
                    .filter(|v| !here(v.trip) && !world.guests().leaving.contains_key(&v.trip))
                    .filter(|v| v.raid == 0 || v.content != self.opening.content || over(v.raid))
                    .map(|v| v.trip)
                    .collect();
                for trip in never {
                    self.cancel(a, trip)?;
                }
            }
            (Asked::Close(trip), LobbyAnswer::Ledger { answer }) => {
                let done = match answer {
                    LedgerAnswer::Now { line } => line.state != (LineState::Open {}),
                    // It ended in another way, or the lobby has lost its ledger.
                    LedgerAnswer::No { why: LedgerNo::Different {} | LedgerNo::Unknown {} } => true,
                    other => {
                        say(&format!("trip {trip:?} is not settled: {other:?}"));
                        false
                    }
                };
                if done {
                    // What they brought is home. The old list would let them in with it again.
                    a.visitors.retain(|v| v.trip != trip);
                    self.at_home(ServerCommand::VisitSettled { trip })?;
                    self.home.hurry = true;
                    self.send_back(a, trip, Some(self.home.game.world.step() + 1));
                }
            }
            (Asked::Cancel(trip), LobbyAnswer::Ledger { answer: LedgerAnswer::Now { .. } }) => {
                a.visitors.retain(|v| v.trip != trip);
                self.send_back(a, trip, None);
            }
            (asked, other) => say(&format!("the lobby to {asked:?}: {other:?}")),
        }
        Ok(())
    }

    /// Never to be let in: written down here before the ledger hears of it.
    fn cancel(&mut self, a: &mut Abroad, trip: TripId) -> Result<(), String> {
        let guests = self.home.game.world.guests();
        let came = guests.leaving.contains_key(&trip) || guests.here.values().any(|g| g.trip == trip);
        if !came && a.due((7, Some(trip)), PAUSE) && self.on_disk(Fact::NeverCame, trip) {
            a.cancelled.insert(trip);
            a.ledger(Asked::Cancel(trip), LedgerRequest::Cancel { trip });
        }
        Ok(())
    }

    /// `after`: the step of this world that has to be on disk before.
    fn send_back(&mut self, a: &mut Abroad, trip: TripId, after: Option<u64>) {
        let theirs: Vec<ConnectionId> = a.guests.iter().filter(|(_, t)| **t == trip).map(|(c, _)| *c).collect();
        for client in theirs {
            a.guests.remove(&client);
            self.part_after(client, "You go home.", true, End::Crossing {}, after);
        }
    }

    /// The newest raid against that world which is still running here.
    fn raid_against(&self, a: &Abroad, host: u64) -> Option<u64> {
        let raids = self.home.game.world.raids();
        let against = |raid: u64| raids.raid_of(RaidId(raid)).is_some_and(|r| r.1 == Side::Raiding {});
        a.against.iter().rev().find(|(raid, (world, _))| *world == host && against(**raid)).map(|(raid, _)| *raid)
    }

    /// The trip is open: tell the lobby who crosses, and then the raider where to.
    fn send_over(&mut self, a: &mut Abroad, trip: TripId, player: &str, host: u64, at_door: Vec<ConnectionId>) {
        let Some(client) = at_door.into_iter().find(|c| matches!(self.clients.get(c), Some(Client::Waiting(_)))) else {
            return;
        };
        let Some(raid) = self.raid_against(a, host) else { return };
        let ticket = format!("{TICKET}{:016x}{:016x}", files::random(), files::random());
        let hash = token_hash(&Token(ticket.clone()));
        let request = LobbyRequest::Cross { trip, raid, name: player.into(), ticket: hash };
        a.ask(Asked::Cross(trip, client, ticket), &request);
    }

    /// Somebody with a ticket: a raider of another world, who comes or comes back.
    pub(crate) fn visitor_hello(&mut self, id: ConnectionId, who: Waiting) -> Result<(), String> {
        let Some(mut a) = self.abroad.take() else {
            self.part(id, "This world takes no visitors.", true, End::Crossing {});
            return Ok(());
        };
        let done = self.visitor_at_door(&mut a, id, who);
        self.abroad = Some(a);
        done
    }

    fn visitor_at_door(&mut self, a: &mut Abroad, id: ConnectionId, who: Waiting) -> Result<(), String> {
        let hash = token_hash(&who.token);
        let listed = a.visitors.iter().find(|v| v.name == who.name && v.ticket == hash).cloned();
        let before = self.home.game.visitor(&who.name, &hash);
        let key = match (&before, &listed) {
            (Some((key, _)), _) => Some(key.clone()),
            (None, Some(v)) => Some(visitor_key(&v.name, v.trip)),
            (None, None) => None,
        };
        // Nobody who has not shown a ticket takes a place. The list may be a moment old.
        if key.is_none() {
            if a.door.entry(id).or_insert_with(Instant::now).elapsed() > UNKNOWN {
                self.part(id, "Nobody expects you here.", true, End::Crossing {});
            } else {
                self.clients.insert(id, Client::Waiting(Box::new(who)));
            }
            return Ok(());
        }
        let older = key.as_ref().and_then(|key| {
            let mut others = self.clients.iter().filter(|(c, _)| **c != id);
            others.find(|(_, c)| matches!(c, Client::Playing(g) if g.name == *key)).map(|(c, _)| *c)
        });
        if !self.listener.admit(id, older) {
            self.part(id, "This server is full.", true, End::WorldFull {});
            return Ok(());
        }
        if let Some(older) = older {
            a.guests.remove(&older);
            self.leave(older)?;
            self.part(older, "You are now playing from another place.", false, End::Elsewhere {});
        }
        // Gone already: they hear so once the ledger has taken the trip back.
        let left = self.home.game.world.guests();
        if let Some(v) = listed.as_ref().filter(|v| left.leaving.contains_key(&v.trip)) {
            a.guests.insert(id, v.trip);
            self.clients.insert(id, Client::Waiting(Box::new(who)));
            return Ok(());
        }
        let raids = self.home.game.world.raids();
        let cancelled = &a.cancelled;
        let running = |v: &&Visitor| {
            raids.raid_of(RaidId(v.raid)).is_some_and(|r| r.1 == Side::Raided {})
                && v.content == self.opening.content
                && !cancelled.contains(&v.trip)
        };
        if let (Some(v), Some(key)) = (listed.as_ref().filter(running), key) {
            let (goods, pieces) = numbered(self.home.game.world.content(), &v.goods).unwrap_or_default();
            let (raid, name, trip, run) = (v.raid, v.name.clone(), v.trip, who.run);
            let visit = Entry::Visit { raid, name, trip, goods, token: hash, run };
            if !pieces.is_empty() {
                let command = ServerCommand::CarryPieces { trip, pieces };
                self.home.carry_out(&Entry::Server { command })?.map_err(|why| format!("pieces: {why:?}"))?;
            }
            match self.home.carry_out(&visit)? {
                Ok(()) => {
                    let player = self.home.game.person(&key).map(|p| p.player);
                    let Some(team) = player.and_then(|p| self.home.game.world.players().get(p)).map(|p| p.team) else {
                        return Ok(());
                    };
                    a.door.remove(&id);
                    a.guests.insert(id, trip);
                    say(&format!("{} came over to raid", who.name));
                    self.welcome(id, None, &Waiting { name: key, ..who }, team);
                    return Ok(());
                }
                Err(why) => {
                    say(&format!("{} can't come in: {why:?}", who.name));
                    // their pieces go home with the ledger, so none are kept here
                    let command = ServerCommand::CarryPieces { trip, pieces: vec![] };
                    self.home.carry_out(&Entry::Server { command })?.map_err(|why| format!("pieces: {why:?}"))?;
                    if before.is_none() {
                        self.cancel(a, trip)?;
                    }
                }
            }
        }
        if a.door.entry(id).or_insert_with(Instant::now).elapsed() > LOST {
            self.part(id, "Nobody expects you here.", true, End::Crossing {});
        } else {
            self.clients.insert(id, Client::Waiting(Box::new(who)));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server::Options;
    use ff_protocol::Line;

    #[test]
    fn raiders_are_sent_where_the_server_is_found() {
        let own = format!("0.0.0.0:7000#{}", "a".repeat(64));
        assert_eq!(found_at(&[], &own), own);
        let two = ["play.example.org:7000".to_string(), "192.0.2.1:7000".into()];
        assert_eq!(found_at(&two, &own), format!("play.example.org:7000,192.0.2.1:7000#{}", "a".repeat(64)));
        let long = ["b".repeat(150) + ":1", "c".repeat(100) + ":1", "d:1".into()];
        let all = found_at(&long, &own);
        assert!(all.len() <= LONGEST_ADDRESS && all.contains(",d:1#") && !all.contains('c'));
    }

    /// A visitor whose trip is over could come in with the same ticket and the same goods until the
    /// lobby sent its next list.
    #[test]
    fn a_ticket_is_worth_nothing_once_the_trip_is_over() {
        let folder = std::env::temp_dir().join(format!("ff-server-ticket-{}", std::process::id()));
        let content = std::sync::Arc::new(ff_client_core::content().unwrap());
        let map = std::sync::Arc::new(ff_terrain::Map::test_map(&content));
        let lobby = Some(format!("127.0.0.1:9#{}", ff_net::Identity::new().unwrap().fingerprint()));
        let options = Options { new: Some(1), lobby, ..Options::default() };
        let mut server = Server::open(&folder, content, map, options).unwrap();
        let mut a = server.abroad.take().unwrap();
        let visitor = |counter| Visitor {
            trip: TripId { home: 7, epoch: 1, counter },
            raid: 1,
            name: "Ada".into(),
            ticket: [1; 32],
            content: server.opening.content,
            goods: NamedGoods::default(),
        };
        let (over, other) = (visitor(1), visitor(2));
        a.visitors = vec![over.clone(), other.clone()];
        let line = Line {
            trip: over.trip,
            player: "Ada".into(),
            host: server.home.world,
            content: over.content,
            brought: NamedGoods::default(),
            owns: NamedGoods::default(),
            state: LineState::Closed { home: NamedGoods::default() },
            changed: 1,
        };
        let answer = LobbyAnswer::Ledger { answer: LedgerAnswer::Now { line } };
        server.answered(&mut a, Asked::Close(over.trip), answer).unwrap();
        assert_eq!(a.visitors.iter().map(|v| v.trip).collect::<Vec<_>>(), [other.trip]);
        server.stop().unwrap();
        let _ = std::fs::remove_dir_all(&folder);
    }
}
