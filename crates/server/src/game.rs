//! What is saved: the world, and for each player who they are and which commands were
//! carried out. Both change only by logged entries, so a crash never takes one without
//! the other: a command that was carried out is known by its number ever after.

use crate::invite::{Invite, Rights};
use ff_api::{Command, PlayerCommand, PlayerId, Refusal, ServerCommand, TeamId, TripId};
use ff_base::{hash32, wire_enum, wire_struct, Section, StateHash, Wire};
use ff_content::{Content, ItemId};
use ff_protocol::{Answer, Answered, End, JoinCode, Token};
use ff_save::State;
use ff_terrain::Map;
use ff_world::World;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// Behind all sections of the world.
const PEOPLE: u32 = 100;
/// Only new rounds carry this section. Legacy replays must keep their original hashes.
const DESTINATION: u32 = 31;

/// Only a private home carries this section, so every other world keeps its hashes.
const PRIVATE: u32 = 82;
/// The invitations of a private home and the rights of those who came by one. Only there when there are some.
const INVITED: u32 = 89;
/// As many invitations may wait at once.
const MOST_INVITES: usize = 32;
/// Which land a private home was begun on: the hash of its map pack. Only private homes carry it, as other worlds have
/// always gone on whatever the land became.
const LAND: u32 = 90;
/// Empty: the land is one from the shelf of private lands, and the world opens on no other.
const SHELF: u32 = 96;

/// A world from the shelf whose land this game does not have.
pub(crate) const NO_LAND: &str = "the land this world was made on is not in this game";

/// The land of a private home, and whether it is from the shelf.
pub(crate) fn land_of(sections: &[Section]) -> Result<Option<(StateHash, bool)>, String> {
    let shelf = sections.iter().find(|s| s.id == SHELF);
    if shelf.is_some_and(|s| s.version != 1 || s.instance != 0 || !s.bytes.is_empty()) {
        return Err("unknown kind of shelf land".into());
    }
    let Some(s) = sections.iter().find(|s| s.id == LAND) else { return Ok(None) };
    let hash = s.bytes.as_slice().try_into().ok().filter(|_| s.version == 1 && s.instance == 0);
    Ok(Some((StateHash(hash.ok_or("unknown kind of land")?), shelf.is_some())))
}

/// Of the layout of this section. How to raise it: `tests/saves/README.md`.
const PEOPLE_VERSION: u16 = 1;
/// So many answers of each player are kept. A client never has more commands under way.
pub const KEPT_ANSWERS: usize = 128;
/// Threads that write the state at most.
const MOST_WRITERS: usize = 4;
/// Even where everybody may come, the list of players has an end.
const MOST_PEOPLE: usize = 1000;

wire_enum! {
    /// One entry of the action log.
    pub enum Entry {
        1 Server { command: ServerCommand },
        /// The hash of the token is kept, never the token.
        /// `code` is random, for the case that this founds a team. So a replay gives out
        /// the same one.
        2 Join { name: String, team: TeamId, token: [u8; 32], run: u64, code: Option<JoinCode> },
        3 Act { player: PlayerId, number: u32, command: PlayerCommand },
        /// Movement has no number and no answer.
        4 Move { player: PlayerId, command: PlayerCommand },
        /// A raider of another world comes in, or comes back. `token` is the hash of their
        /// ticket.
        5 Visit { raid: u64, name: String, trip: TripId, goods: BTreeMap<ItemId, u64>, token: [u8; 32], run: u64 },
        /// The owner sends somebody out: nobody has the key to this name any more, and the team gets
        /// another code. Who comes with both is this player from then on.
        6 Vacate { name: String, code: JoinCode },
        /// This token opens the name from now on. The server has checked that it may: at home the name was
        /// vacated and the code was right, and a round goes by what home says.
        7 Key { name: String, token: [u8; 32] },
        /// The owner of a private home invites one person. A new invitation for a name replaces the last one.
        8 Invite { name: String, code: JoinCode, rights: u8, until: u64 },
        /// The owner takes an invitation back.
        9 Revoke { name: String },
        /// The owner changes what somebody may do.
        10 Rights { name: String, rights: u8 },
    }
}

wire_struct! {
    pub struct Person {
        pub player: PlayerId,
        pub token: [u8; 32],
        /// The program that plays now or played last, see `ff_protocol::ClientMessage::Hello`,
        /// and the one that gave the command `done`. The two only become the same with the
        /// next command: a `Welcome` may get lost, and then the next one must say the same.
        pub run: u64,
        pub done_by: u64,
        /// Number of the last command that was carried out or refused.
        pub done: u32,
        /// The last ones, oldest first.
        pub answers: Vec<Answered>,
    }
}

/// The hash of no token: the name waits for whoever comes with the code of its team.
const NOBODY: [u8; 32] = [0; 32];

/// Visitors are noted beside the players of this world under a key that no name can be.
const VISITOR: char = '\u{1}';

pub(crate) fn visitor_key(name: &str, trip: TripId) -> String {
    format!("{name}{VISITOR}{:x}.{}.{}", trip.home, trip.epoch, trip.counter)
}

pub(crate) fn is_visitor(key: &str) -> bool {
    key.contains(VISITOR)
}

pub fn token_hash(token: &Token) -> [u8; 32] {
    hash32(token.0.as_bytes())
}

/// Why somebody can't come in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum No {
    NotYou,
    BadName,
    UnknownTeam,
    NeedsCode,
    WrongCode,
    TeamsTaken,
    TeamFull,
    TooManyPlayers,
}

impl No {
    pub fn end(self) -> End {
        match self {
            No::NotYou => End::NotYou {},
            No::BadName => End::BadName {},
            No::UnknownTeam => End::NoSuchTeam {},
            No::NeedsCode | No::TeamsTaken => End::NeedsCode {},
            No::WrongCode => End::WrongCode {},
            No::TeamFull => End::TeamFull {},
            No::TooManyPlayers => End::WorldFull {},
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            No::NotYou => "This name belongs to somebody else, or your token is not valid.",
            No::BadName => "This name is not possible. It needs 1 to 24 letters and no rude words.",
            No::UnknownTeam => "This team does not exist here.",
            No::NeedsCode => "This team has members already. Ask one of them for the join code.",
            No::WrongCode => "This join code is wrong.",
            No::TeamsTaken => "Every team here has members already. Ask one of them for their join code.",
            No::TeamFull => "This team has no place left.",
            No::TooManyPlayers => "This world has no place for new players.",
        }
    }
}

pub(crate) fn destination(sections: &[Section]) -> Result<Option<StateHash>, String> {
    let Some(s) = sections.iter().find(|s| s.id == DESTINATION) else { return Ok(None) };
    if s.version != 1 || s.instance != 0 {
        return Err("unknown destination section".into());
    }
    Ok(Some(StateHash(s.bytes.as_slice().try_into().map_err(|_| "invalid destination hash")?)))
}

pub struct Game {
    pub world: World,
    pub(crate) destination: Option<StateHash>,
    /// The home of one team for good: no other team is founded here, and nobody raids it or from it.
    private: bool,
    /// The land that a private home was begun on, and whether the map of now is another.
    land: Option<StateHash>,
    land_changed: bool,
    shelf: bool,
    /// Of a private home, by the name of who is invited.
    invites: BTreeMap<String, Invite>,
    /// Of those who came by an invitation, or whose rights the owner changed. Everybody else has all.
    rights: BTreeMap<String, u8>,
    /// By name: a name is used once in a world.
    people: BTreeMap<String, Person>,
    /// Of every team that has been founded.
    codes: BTreeMap<TeamId, JoinCode>,
}

impl Game {
    pub fn new(content: Arc<Content>, map: Arc<Map>, seed: u64) -> Result<Self, String> {
        Ok(Self {
            destination: None,
            private: false,
            land: None,
            land_changed: false,
            shelf: false,
            invites: BTreeMap::new(),
            rights: BTreeMap::new(),
            world: World::new(content, map, seed)?,
            people: BTreeMap::new(),
            codes: BTreeMap::new(),
        })
    }

    pub fn from_sections(content: Arc<Content>, map: Arc<Map>, mut sections: Vec<Section>) -> Result<Self, String> {
        let destination = destination(&sections)?;
        if let Some(hash) = destination {
            if hash != StateHash::of(&map.to_pack()) {
                return Err("wrong destination map".into());
            }
            let at = sections.iter().position(|s| s.id == DESTINATION).ok_or("missing destination")?;
            sections.remove(at);
        }
        let private = sections.iter().position(|s| s.id == PRIVATE).map(|at| sections.remove(at));
        if private.as_ref().is_some_and(|s| s.version != 1 || s.instance != 0 || !s.bytes.is_empty()) {
            return Err("unknown kind of private home".into());
        }
        let invited = sections.iter().position(|s| s.id == INVITED).map(|at| sections.remove(at));
        let (invites, rights) = match invited {
            Some(s) if s.version != 1 || s.instance != 0 => return Err("unknown kind of invitations".into()),
            Some(s) => Wire::from_bytes(&s.bytes).map_err(|e| format!("invitations: {e}"))?,
            None => Default::default(),
        };
        let found = land_of(&sections)?;
        sections.retain(|s| s.id != LAND && s.id != SHELF);
        let (land, shelf) = (found.map(|l| l.0), found.is_some_and(|l| l.1));
        if shelf && land != Some(StateHash::of(&map.to_pack())) {
            return Err(NO_LAND.into());
        }
        let land_changed = land.is_some_and(|land| land != StateHash::of(&map.to_pack()));
        let at = sections.iter().position(|s| s.id == PEOPLE).ok_or("the list of people is missing")?;
        let list = sections.remove(at);
        if list.version != PEOPLE_VERSION {
            return Err(format!("the list of people has the unknown version {}", list.version));
        }
        let (people, codes) = Wire::from_bytes(&list.bytes).map_err(|e| format!("people: {e}"))?;
        let world = World::from_sections(content, map, &sections)?;
        Ok(Self {
            destination,
            private: private.is_some(),
            land,
            land_changed,
            shelf,
            invites,
            rights,
            world,
            people,
            codes,
        })
    }

    /// Only before anything is played here.
    pub fn make_private(&mut self) {
        self.private = true;
        self.land = Some(StateHash::of(&self.world.map().to_pack()));
    }

    /// The land that this private home was just begun on is one from the shelf.
    pub(crate) fn mark_shelf(&mut self) {
        self.shelf = true;
    }

    /// The map of now is not the one that this private home was begun on.
    pub fn land_changed(&self) -> bool {
        self.land_changed
    }

    pub fn is_private(&self) -> bool {
        self.private
    }

    /// Does this name belong to somebody with another token?
    pub fn is_somebody_else(&self, name: &str, token: &[u8; 32]) -> bool {
        self.people.get(name).is_some_and(|p| p.token != *token && p.token != NOBODY)
    }

    /// Is there a player of this name who comes in by their token alone?
    pub fn has_key(&self, name: &str) -> bool {
        self.people.get(name).is_some_and(|p| p.token != NOBODY)
    }

    pub(crate) fn people(&self) -> impl Iterator<Item = (&str, &Person)> {
        self.people.iter().filter(|(name, _)| !is_visitor(name)).map(|(name, p)| (name.as_str(), p))
    }

    fn team_of(&self, name: &str) -> Option<TeamId> {
        Some(self.world.players().get(self.people.get(name)?.player)?.team)
    }

    pub(crate) fn invites(&self) -> impl Iterator<Item = (&String, &Invite)> {
        self.invites.iter()
    }

    /// May a new invitation for this name be written down? Not for who comes in by their token already.
    pub(crate) fn may_invite(&self, name: &str) -> bool {
        self.private
            && ff_players::good_name(name)
            && crate::names::decent(name)
            && !self.has_key(name)
            && (self.invites.len() < MOST_INVITES || self.invites.contains_key(name))
    }

    pub(crate) fn rights_of(&self, name: &str) -> Rights {
        self.rights.get(name).map_or(Rights::ALL, |r| Rights(*r))
    }

    pub(crate) fn rights_of_player(&self, player: PlayerId) -> Rights {
        let name = self.people.iter().find(|(_, p)| p.player == player).map(|(name, _)| name.as_str());
        name.map_or(Rights::ALL, |name| self.rights_of(name))
    }

    /// Somebody who came without a key of their own, by invitation if there is one.
    fn use_invitation(&mut self, name: &str) {
        if let Some(invite) = self.invites.remove(name) {
            self.rights.insert(name.to_owned(), invite.rights);
        }
    }

    /// May this player come in? Asked before anything is noted, so that strangers don't
    /// fill the log. `code` is what they gave, `None` where every team is open to all.
    /// `now` is the time in seconds since 1970, by which invitations end.
    pub fn may_join(
        &self,
        name: &str,
        team: TeamId,
        token: &[u8; 32],
        code: Option<&JoinCode>,
        now: u64,
    ) -> Result<(), No> {
        if self.is_somebody_else(name, token) {
            // A private home doesn't tell a stranger who plays here.
            return Err(match code {
                Some(code) if self.private && !code.is_empty() => No::WrongCode,
                _ if self.private => No::NeedsCode,
                _ => No::NotYou,
            });
        }
        if self.has_key(name) {
            return Ok(());
        }
        // A private home that somebody has begun or is invited to: a new key comes by an invitation, and by nothing else.
        if self.private && !(self.codes.is_empty() && self.invites.is_empty()) {
            let code = code.ok_or(No::NeedsCode)?;
            if code.is_empty() {
                return Err(No::NeedsCode);
            }
            let invited = self.invites.get(name).is_some_and(|i| &i.code == code && now < i.until);
            if !invited {
                return Err(No::WrongCode);
            }
            if !self.people.contains_key(name) {
                if !ff_players::good_name(name) || !crate::names::decent(name) {
                    return Err(No::BadName);
                }
                if team.0 != 0 {
                    return Err(No::UnknownTeam);
                }
                if self.members(team) >= self.world.most_players() {
                    return Err(No::TeamFull);
                }
                if self.people.len() >= MOST_PEOPLE {
                    return Err(No::TooManyPlayers);
                }
            }
            return Ok(());
        }
        if self.people.contains_key(name) {
            // Sent out, or on a new computer. The place in the team is still theirs.
            let right = self.team_of(name).and_then(|team| self.codes.get(&team));
            return match code {
                Some(code) if code.is_empty() => Err(No::NotYou),
                Some(code) if Some(code) != right => Err(No::WrongCode),
                _ => Ok(()),
            };
        }
        if !ff_players::good_name(name) || !crate::names::decent(name) {
            return Err(No::BadName);
        }
        if let Some(code) = code {
            // A map without starts has room for one team, in its middle.
            if team.0 >= self.world.map().starts().max(1) {
                return Err(No::UnknownTeam);
            }
            match self.codes.get(&team) {
                Some(_) if code.is_empty() => return Err(No::NeedsCode),
                Some(right) if code != right => return Err(No::WrongCode),
                _ => {}
            }
        }
        if self.members(team) >= self.world.most_players() {
            return Err(No::TeamFull);
        }
        if self.people.len() >= MOST_PEOPLE {
            return Err(No::TooManyPlayers);
        }
        Ok(())
    }

    /// Whether anybody has an invitation, ended or not.
    pub(crate) fn has_invites(&self) -> bool {
        !self.invites.is_empty()
    }

    /// What lets others into a team. `None` before its first member.
    pub fn code(&self, team: TeamId) -> Option<&JoinCode> {
        self.codes.get(&team)
    }

    /// The team that a new player means who names none: the one of the code, or without a
    /// code one that nobody has founded. With `one_team` only the first can be founded.
    pub fn find_team(&self, code: &JoinCode, one_team: bool) -> Result<TeamId, No> {
        if !code.is_empty() {
            return self.codes.iter().find(|(_, c)| *c == code).map(|(team, _)| *team).ok_or(No::WrongCode);
        }
        let teams = if one_team { 1 } else { self.world.map().starts().max(1) };
        (0..teams).map(TeamId).find(|t| !self.codes.contains_key(t)).ok_or(No::TeamsTaken)
    }

    /// The founded teams, and how many places each has.
    pub fn teams(&self) -> (impl Iterator<Item = TeamId> + '_, usize) {
        (self.codes.keys().copied(), self.world.most_players())
    }

    pub fn members(&self, team: TeamId) -> usize {
        self.world.players().all().filter(|(_, p)| p.team == team).count()
    }

    pub fn person(&self, name: &str) -> Option<&Person> {
        self.people.get(name)
    }

    /// The key of the visitor with this name and ticket who is still here.
    pub(crate) fn visitor(&self, name: &str, token: &[u8; 32]) -> Option<(String, PlayerId)> {
        let prefix = format!("{name}{VISITOR}");
        let mine = self.people.range(prefix.clone()..).take_while(|(k, _)| k.starts_with(&prefix));
        let there = mine.filter(|(_, p)| p.token == *token && self.world.players().get(p.player).is_some());
        there.map(|(k, p)| (k.clone(), p.player)).next()
    }

    fn of(&mut self, player: PlayerId) -> Option<&mut Person> {
        self.people.values_mut().find(|p| p.player == player)
    }

    /// The only way to change anything.
    pub fn carry_out(&mut self, entry: &Entry) -> Result<(), Refusal> {
        match entry {
            Entry::Server { command } => {
                let done = self.world.apply(&Command::Server { command: command.clone() }).map(|_| ());
                if done.is_ok() && matches!(command, ServerCommand::OpenRound { .. }) {
                    self.destination = Some(StateHash::of(&self.world.map().to_pack()));
                }
                // Visitors who have gone for good are forgotten.
                if matches!(command, ServerCommand::VisitSettled { .. }) {
                    let players = self.world.players();
                    self.people.retain(|key, p| !is_visitor(key) || players.get(p.player).is_some());
                }
                done
            }
            Entry::Visit { .. } if self.private => Err(Refusal::NotPossibleHere {}),
            Entry::Visit { raid, name, trip, goods, token, run } => {
                let visit =
                    ServerCommand::VisitRaid { raid: *raid, name: name.clone(), trip: *trip, goods: goods.clone() };
                let player = self.world.apply(&Command::Server { command: visit })?.ok_or(Refusal::Invalid {})?;
                let new = Person { player, token: *token, run: *run, done_by: *run, done: 0, answers: vec![] };
                let person = self.people.entry(visitor_key(name, *trip)).or_insert(new);
                (person.token, person.run) = (*token, *run);
                Ok(())
            }
            Entry::Join { name, team, token, run, code } => {
                if self.is_somebody_else(name, token) {
                    return Err(Refusal::NotYours {});
                }
                // Whoever is known stays in their team, whatever they ask for.
                let team = self.team_of(name).unwrap_or(*team);
                let comes_anew = !self.has_key(name);
                let join = ServerCommand::Join { name: name.clone(), team };
                let player = self.world.apply(&Command::Server { command: join })?.ok_or(Refusal::Invalid {})?;
                let new = Person { player, token: *token, run: *run, done_by: *run, done: 0, answers: vec![] };
                let person = self.people.entry(name.clone()).or_insert(new);
                (person.token, person.run) = (*token, *run);
                if let Some(code) = code {
                    self.codes.entry(team).or_insert_with(|| code.clone());
                }
                if comes_anew {
                    self.use_invitation(name);
                }
                Ok(())
            }
            Entry::Vacate { name, code } => {
                let team = self.team_of(name);
                self.people.get_mut(name).ok_or(Refusal::Invalid {})?.token = NOBODY;
                self.invites.remove(name);
                self.rights.remove(name);
                if let Some(old) = team.and_then(|team| self.codes.get_mut(&team)) {
                    *old = code.clone();
                }
                Ok(())
            }
            Entry::Key { name, token } => {
                self.people.get_mut(name).ok_or(Refusal::Invalid {})?.token = *token;
                self.use_invitation(name);
                Ok(())
            }
            Entry::Invite { name, code, rights, until } => {
                if !self.may_invite(name) {
                    return Err(Refusal::Invalid {});
                }
                let invite = Invite { code: code.clone(), rights: *rights, until: *until };
                self.invites.insert(name.clone(), invite);
                Ok(())
            }
            Entry::Revoke { name } => self.invites.remove(name).map(|_| ()).ok_or(Refusal::Invalid {}),
            Entry::Rights { name, rights } => {
                if !self.private || !self.people.contains_key(name) {
                    return Err(Refusal::Invalid {});
                }
                self.rights.insert(name.clone(), *rights);
                Ok(())
            }
            Entry::Move { player, command } => self.act(*player, command),
            Entry::Act { player, number, command } => {
                let step = self.world.step();
                let result = self.act(*player, command);
                let answer = result.map_or_else(|why| Answer::Refused { why }, |()| Answer::Done {});
                if let Some(person) = self.of(*player) {
                    (person.done, person.done_by) = (*number, person.run);
                    if person.answers.len() == KEPT_ANSWERS {
                        person.answers.remove(0);
                    }
                    person.answers.push(Answered { number: *number, step, answer });
                }
                Ok(())
            }
        }
    }

    fn act(&mut self, player: PlayerId, command: &PlayerCommand) -> Result<(), Refusal> {
        // Whoever wants to be raided and to raid plays in a shared world.
        if self.private && matches!(command, PlayerCommand::SignUp { .. } | PlayerCommand::Cross { .. }) {
            return Err(Refusal::NotPossibleHere {});
        }
        if self.private && !self.rights_of_player(player).allow(command) {
            return Err(Refusal::NotYours {});
        }
        self.world.apply(&Command::Player { player, command: command.clone() }).map(|_| ())
    }
}

impl Person {
    /// The answer to a command that was carried out before.
    pub fn answer(&self, number: u32) -> Option<&Answered> {
        self.answers.iter().rfind(|a| a.number == number)
    }
}

impl State for Game {
    fn step(&self) -> u64 {
        self.world.step()
    }

    /// Several threads write it, because the world stands still meanwhile. The order, and so
    /// the hash, doesn't depend on them.
    fn sections(&self) -> Vec<Section> {
        let (world, count) = (&self.world, self.world.section_count());
        let next = AtomicUsize::new(0);
        let write = || {
            let places = std::iter::repeat_with(|| next.fetch_add(1, Ordering::Relaxed)).take_while(|n| *n < count);
            places.map(|n| (n, world.section(n))).collect::<Vec<_>>()
        };
        let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).min(MOST_WRITERS);
        let mut all = std::thread::scope(|scope| {
            let others: Vec<_> = (1..threads).map(|_| scope.spawn(write)).collect();
            let mut all = write();
            for other in others {
                all.extend(other.join().unwrap_or_else(|why| std::panic::resume_unwind(why)));
            }
            all
        });
        all.sort_unstable_by_key(|(n, _)| *n);
        let mut all: Vec<Section> = all.into_iter().map(|(_, section)| section).collect();
        let mut bytes = Vec::new();
        self.people.put(&mut bytes);
        self.codes.put(&mut bytes);
        if let Some(hash) = self.destination {
            all.push(Section { id: DESTINATION, instance: 0, version: 1, bytes: hash.0.to_vec() });
        }
        if self.private {
            all.push(Section { id: PRIVATE, instance: 0, version: 1, bytes: vec![] });
        }
        if let Some(land) = self.land {
            all.push(Section { id: LAND, instance: 0, version: 1, bytes: land.0.to_vec() });
        }
        if self.shelf {
            all.push(Section { id: SHELF, instance: 0, version: 1, bytes: vec![] });
        }
        if !self.invites.is_empty() || !self.rights.is_empty() {
            let invited = (self.invites.clone(), self.rights.clone());
            all.push(Section { id: INVITED, instance: 0, version: 1, bytes: invited.to_bytes() });
        }
        all.push(Section { id: PEOPLE, instance: 0, version: PEOPLE_VERSION, bytes });
        all
    }

    /// Bytes that can't be read change nothing. The next hash in the log then tells that
    /// the replay differs, and the server doesn't start.
    fn apply(&mut self, bytes: &[u8]) {
        if let Ok(entry) = Entry::from_bytes(bytes) {
            let _ = self.carry_out(&entry);
            self.forget_news();
        }
    }

    fn advance(&mut self) {
        self.world.advance();
        self.forget_news();
    }
}

impl Game {
    /// A replay has nobody to tell what happened.
    fn forget_news(&mut self) {
        self.world.take_events_with_audience();
        self.world.take_changes();
    }
}
