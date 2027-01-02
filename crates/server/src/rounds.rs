//! Rounds: a team sets off from the home world, plays one round in a world of its own and
//! comes home. The ledger is the judge of what belongs to whom (docs/plan/INTERFACES.md
//! section 8).
//!
//! Everything here follows from what is saved: `pump` reads the home world, the rounds and
//! the ledger, and takes the next step of each trip. So after a crash, at any moment, it
//! goes on from where the disks are. Nothing is told to the ledger before the world it was
//! read from is flushed (`on_disk`), and no step waits for that, for the ledger (`Clerk`) or
//! for a new round (`Making`): `pump` looks again in the next tick.

use crate::clerk::Clerk;
use crate::files;
use crate::game::{is_visitor, Entry, Game};
use crate::guest::Guest;
use crate::place::Place;
use crate::server::{say, Client, Options, Server};
use ff_api::{Arrival, Piece, PlayerId, ServerCommand, Size, TeamId, TripId, Works};
use ff_base::{StateHash, Wire, STEPS_PER_SECOND, TICKS_PER_SECOND};
use ff_content::{Content, ItemId};
use ff_expeditions::{Rules, Settle};
use ff_ledger::{Asker, Book, Ledger};
use ff_protocol::{End, LedgerAnswer, LedgerNo, LedgerRequest, Line, LineState, NamedGoods, ServerMessage};
use ff_save::{Head, LogReport, Recovery, Report, State, Store};
use ff_terrain::Map;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

/// Whoever isn't there by then, or whose group isn't whole, doesn't come in.
const TURN_AWAY_TICKS: u64 = 30 * TICKS_PER_SECOND;

/// What nobody has asked `on_disk` about for so long is forgotten.
const FORGET_STEPS: u64 = 60 * STEPS_PER_SECOND;

/// Something about a trip that the ledger hears only once it is on disk.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Fact {
    Left,
    Ended,
    NeverCame,
}

/// When each world has it on disk, and the step of the home world in which somebody last asked.
pub(crate) struct Noted {
    steps: Vec<(Option<u64>, u64)>,
    asked: u64,
}

/// A round that another thread puts on disk.
struct Making(Option<JoinHandle<Result<Place, String>>>);

impl Making {
    fn is_done(&self) -> bool {
        self.0.as_ref().is_none_or(JoinHandle::is_finished)
    }
}

impl Drop for Making {
    /// Nobody writes into the folder of a server that is gone.
    fn drop(&mut self) {
        if let Some(thread) = self.0.take() {
            let _ = thread.join();
        }
    }
}

/// The rounds of this server and what they need.
pub(crate) struct Rounds {
    folder: PathBuf,
    content: Arc<Content>,
    /// Destination packs by the hash carried by Ready and Welcome.
    maps: BTreeMap<StateHash, Arc<Map>>,
    rules: Option<Rules>,
    /// Connection grace for incomplete groups, always bounded by the saved round's join window.
    waiting_since: BTreeMap<(u64, TeamId), u64>,
    /// What the players of a team on its way have asked for. A server that dies before they arrive forgets it.
    wants: BTreeMap<(u64, TeamId), BTreeSet<u8>>,
    /// By the number of their world.
    pub places: BTreeMap<u64, Place>,
    /// Rounds that were given up.
    voided: BTreeSet<u64>,
    /// Only until the start is over.
    ledger: Option<Ledger>,
    clerk: Option<Clerk>,
    /// By destination.
    making: BTreeMap<StateHash, Making>,
    /// New rounds that no team has set off to yet.
    unused: BTreeSet<u64>,
    /// Rounds that are being shut in the ledger: nobody sets off to them any more.
    closing: BTreeSet<u64>,
    noted: BTreeMap<(Fact, TripId), Noted>,
    /// How much longer each flush takes, for tests.
    slow: Duration,
    build: [u8; 20],
}

fn name_of(id: u64) -> String {
    format!("{id:016x}")
}

pub(crate) fn named(content: &Content, goods: impl IntoIterator<Item = (ItemId, u64)>) -> NamedGoods {
    goods.into_iter().filter_map(|(i, n)| Some((content.item(i)?.id.clone(), n))).collect()
}

/// So many pieces alike may stand in one line of a list.
const MOST_ALIKE: u64 = 16;

/// Pieces of gear stand in the same lists as the goods, as `item@maker.left` with what is left as
/// `Piece::packed` has it, so that the ledger judges both at once. What is fitted to one follows as the bytes of its
/// `Works`, two letters each: `item@maker.left.0a01`.
pub(crate) fn add_pieces(goods: &mut NamedGoods, content: &Content, pieces: &[Piece]) {
    for p in pieces {
        if let Some(item) = content.item(p.item) {
            let mut name = format!("{}@{}.{}", item.id, p.maker.0, p.packed());
            if !p.works.is_plain() {
                name.push('.');
                p.works.to_bytes().iter().for_each(|b| name += &format!("{b:02x}"));
            }
            *goods.entry(name).or_default() += 1;
        }
    }
}

/// The goods and the pieces of a list. `None` when the content no longer has one of them.
pub(crate) fn numbered(content: &Content, list: &NamedGoods) -> Option<(BTreeMap<ItemId, u64>, Vec<Piece>)> {
    let (mut goods, mut pieces) = (BTreeMap::new(), vec![]);
    for (name, &n) in list {
        match name.split_once('@') {
            None => drop(goods.insert(content.find_item(name)?, n)),
            Some((id, about)) => {
                let (maker, left) = about.split_once('.')?;
                let maker = TeamId(maker.parse().ok()?);
                let (left, works) = match left.split_once('.') {
                    Some((left, works)) => (left, works_from(works)?),
                    None => (left, Works::default()),
                };
                let piece = Piece { works, ..Piece::unpacked(content.find_item(id)?, maker, left.parse().ok()?) };
                pieces.extend(std::iter::repeat_n(piece, usize::try_from(n).ok().filter(|_| n <= MOST_ALIKE)?));
            }
        }
    }
    Some((goods, pieces))
}

fn works_from(letters: &str) -> Option<Works> {
    let pairs = letters.as_bytes().chunks(2).map(|two| std::str::from_utf8(two).ok());
    let bytes: Option<Vec<u8>> = pairs.map(|two| u8::from_str_radix(two?, 16).ok()).collect();
    Works::from_bytes(&bytes?).ok()
}

/// What a home world does with a trip that has ended: the pieces first, then the goods.
pub(crate) fn coming_home(content: &Content, line: &Line, list: &NamedGoods) -> Option<Vec<ServerCommand>> {
    let (goods, pieces) = numbered(content, list)?;
    let (_, took) = numbered(content, &line.brought)?;
    let trip = line.trip;
    let mut commands = vec![];
    if let LineState::Raided { deeds, .. } = line.state {
        commands.push(ServerCommand::RaidedThere { trip, deeds });
    }
    // Nobody was ever let in over there.
    if line.state == (LineState::Cancelled {}) {
        commands.push(ServerCommand::NeverWent { trip });
    }
    // also when none come back: then those it took are gone
    if !(took.is_empty() && pieces.is_empty()) {
        commands.push(ServerCommand::CarryPieces { trip, pieces });
    }
    commands.push(ServerCommand::TripEnded { trip, goods });
    Some(commands)
}

fn fail(what: &Path, why: impl std::fmt::Display) -> String {
    format!("{}: {why}", what.display())
}

impl Rounds {
    /// Opens the ledger and the rounds that are on disk. `home` has been recovered.
    pub fn open(folder: &Path, content: Arc<Content>, options: &Options, home: &Place) -> Result<Self, String> {
        let maps = options.round_maps.iter().map(|m| (StateHash::of(&m.to_pack()), m.clone())).collect();
        let mut new = Self {
            folder: folder.to_path_buf(),
            rules: if options.round_maps.is_empty() { None } else { Some(Rules::read(&content)?) },
            content,
            waiting_since: BTreeMap::new(),
            wants: BTreeMap::new(),
            maps,
            places: BTreeMap::new(),
            voided: Default::default(),
            ledger: None,
            clerk: None,
            making: BTreeMap::new(),
            unused: BTreeSet::new(),
            closing: BTreeSet::new(),
            noted: BTreeMap::new(),
            slow: Duration::ZERO,
            build: options.build,
        };
        let away: Vec<(u64, TripId)> = home
            .game
            .world
            .trips()
            .map(|t| t.travellers().map(|(_, a)| (a.host, a.trip)).collect())
            .unwrap_or_default();
        let (ids, voided) = new.folders()?;
        new.voided = voided.iter().copied().collect();
        if new.maps.is_empty() {
            // With a lobby, those away with no round here are raiding another world.
            let in_rounds = |a: &(u64, TripId)| options.lobby.is_none() || ids.contains(&a.0);
            if away.iter().any(in_rounds) || !ids.is_empty() {
                return Err("players of this world are in a round: --round-map is missing".into());
            }
            return Ok(new);
        }
        for map in new.maps.values() {
            new.try_map(map)?;
        }
        new.open_ledger(home.world, !away.is_empty() || !ids.is_empty())?;
        for id in voided {
            new.void_in_ledger(id)?;
        }
        let go_back = options.accept_difference || options.recover_to.is_some();
        for id in ids {
            new.recover(id, options, away.iter().any(|a| a.0 == id), go_back)?;
        }
        for (host, trip) in away {
            // Home can have saved the departure before the ledger opened the trip.
            // With a lobby, a trip missing from this ledger may belong to another server.
            let line = new.ledger.as_ref().and_then(|l| l.book().line(trip));
            let pending = options.lobby.is_none() && !new.voided.contains(&host);
            let open = line.map_or(pending, |l| l.state == LineState::Open {});
            if open && !new.places.contains_key(&host) {
                let path = new.path(host);
                if !go_back {
                    return Err(fail(&path, "a round with players in it is missing"));
                }
                new.void_in_ledger(host)?;
            }
        }
        new.clerk = new.ledger.take().map(Clerk::start).transpose()?;
        Ok(new)
    }

    /// Is this the world of a round, and not another server's world?
    pub fn is_round(&self, id: u64) -> bool {
        self.places.contains_key(&id) || self.voided.contains(&id)
    }

    fn path(&self, id: u64) -> PathBuf {
        self.folder.join("rounds").join(name_of(id))
    }

    /// The rounds on disk, and those that were given up.
    fn folders(&self) -> Result<(Vec<u64>, Vec<u64>), String> {
        let all = self.folder.join("rounds");
        let (mut ids, mut voided) = (vec![], vec![]);
        let entries = match fs::read_dir(&all) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((ids, voided)),
            Err(e) => return Err(fail(&all, e)),
        };
        for entry in entries {
            let name = entry.map_err(|e| fail(&all, e))?.file_name();
            let Some(name) = name.to_str() else { continue };
            let (number, given_up) = match name.split_once('.') {
                Some((number, rest)) => (number, rest.starts_with("void")),
                None => (name, false),
            };
            let Ok(id) = u64::from_str_radix(number, 16) else { continue };
            if name.ends_with(".gone") {
                // It was over, and the server died while deleting it.
                let path = all.join(name);
                fs::remove_dir_all(&path).map_err(|e| fail(&path, e))?;
            } else if given_up {
                voided.push(id);
            } else if !name.contains('.') {
                ids.push(id);
            }
        }
        ids.sort_unstable();
        voided.sort_unstable();
        Ok((ids, voided))
    }

    /// A map on which no round can open is refused at the start, not when a team sets off.
    fn try_map(&self, map: &Arc<Map>) -> Result<(), String> {
        let mut game = Game::new(self.content.clone(), map.clone(), 0)?;
        let command = ServerCommand::OpenRound { size: Size::Solo {} };
        game.carry_out(&Entry::Server { command }).map_err(|w| format!("--round-map: no round can open on it: {w:?}"))
    }

    fn open_ledger(&mut self, home: u64, has_trips: bool) -> Result<(), String> {
        let copies = ["a", "b"].map(|c| self.folder.join("ledger").join(c));
        let disks = copies.each_ref().map(PathBuf::as_path);
        if copies.iter().all(|c| !c.join("ledger.log").exists()) {
            // An empty one would forget who is away with what.
            if has_trips {
                return Err(fail(&self.folder.join("ledger"), "the ledger is missing, and there are trips"));
            }
            for copy in &copies {
                files::make_private(copy)?;
            }
            Ledger::create(disks, home).map_err(|e| format!("the ledger: {e}"))?;
        }
        let (ledger, repaired) = Ledger::open(disks).map_err(|e| format!("the ledger: {e}"))?;
        if repaired != Default::default() {
            say(&format!("the ledger was mended: {repaired:?}"));
        }
        self.ledger = Some(ledger);
        Ok(())
    }

    fn recover(&mut self, id: u64, options: &Options, has_trips: bool, go_back: bool) -> Result<(), String> {
        let path = self.path(id);
        let make = |_: Head, sections: Vec<ff_base::Section>| {
            let map = match crate::game::destination(&sections)? {
                Some(hash) => self.maps.get(&hash),
                // Before destination selection, only the Abbey shipped. A single
                // custom pack still works with the original command line.
                None if self.maps.len() == 1 => self.maps.values().next(),
                None => self.maps.values().find(|m| m.site(ff_api::SiteId(0)).is_some_and(|s| s.id == "sunken_abbey")),
            }
            .ok_or("missing --round-map for saved round")?;
            Game::from_sections(self.content.clone(), map.clone(), sections)
        };
        // As for the home world: a round that comes out differently after an update goes on,
        // as long as nobody has left it yet.
        let how = Recovery {
            accept_other_build: options.accept_other_build,
            accept_difference: options.accept_difference,
            ..Recovery::new(self.build, self.content.hash)
        };
        let why = match ff_save::recover(&path, &how, make) {
            // Its first save was never finished, so nobody has set off to it.
            Err(ff_save::Error::NoSave) if !has_trips => return fs::remove_dir_all(&path).map_err(|e| fail(&path, e)),
            Err(e) => e.to_string(),
            Ok(old) if old.world() != id => "it is the folder of another world".into(),
            // Its goods are home already, but this replay may still have them here.
            Ok(old) if self.ended_elsewhere(id, old.report()) => {
                "it comes out differently, and trips to it have ended".into()
            }
            Ok(old) => match old.start() {
                Ok((game, store)) => {
                    let mut place = Place::new(id, game, store);
                    let epoch = place.store.epoch();
                    place
                        .carry_out(&Entry::Server { command: ServerCommand::Started { epoch } })?
                        .map_err(|w| fail(&path, format!("{w:?}")))?;
                    place.flush()?;
                    self.places.insert(id, place);
                    return Ok(());
                }
                Err(e) => e.to_string(),
            },
        };
        if !go_back {
            return Err(fail(&path, why));
        }
        say(&format!("given up: {}: {why}", path.display()));
        let mut aside = path.with_extension("void");
        let mut n = 1;
        while aside.exists() {
            n += 1;
            aside = path.with_extension(format!("void{n}"));
        }
        // The folder first: after a crash it is still known to be given up.
        fs::rename(&path, &aside).map_err(|e| fail(&path, e))?;
        self.void_in_ledger(id)
    }

    /// Has a replay that may not be what was played (another build, other content, another
    /// state) to do with trips that the ledger has already ended?
    fn ended_elsewhere(&self, host: u64, report: &Report) -> bool {
        let other =
            |l: &LogReport| l.head.as_ref().is_some_and(|h| (h.build, h.content) != (self.build, self.content.hash));
        let changed = report.differs.is_some() || report.logs.iter().any(other);
        let ended = |l: &Line| l.host == host && l.state != (LineState::Open {});
        changed && self.ledger.as_ref().is_some_and(|l| l.book().lines().any(ended))
    }

    fn void_in_ledger(&mut self, id: u64) -> Result<(), String> {
        let Some(ledger) = &mut self.ledger else { return Ok(()) };
        ledger.handle(Asker::Operator {}, &LedgerRequest::Void { host: id }).map_err(|e| format!("the ledger: {e}"))?;
        Ok(())
    }

    /// Starts to make a new round. It is on disk before anybody sets off to it.
    fn begin(&mut self, size: Size, hash: StateHash) -> Result<(), String> {
        let map = self.maps.get(&hash).ok_or("there is no map for rounds")?.clone();
        let id = files::new_world_id(files::random());
        let (path, content, build, slow) = (self.path(id), self.content.clone(), self.build, self.slow);
        let make = move || create(id, &path, content, map, build, size, slow);
        let thread = std::thread::Builder::new().name("ff-round".into()).spawn(make).map_err(|e| e.to_string())?;
        self.making.insert(hash, Making(Some(thread)));
        Ok(())
    }

    /// Takes in the rounds that are ready. The next team that they fit sets off to them.
    fn made(&mut self) -> Result<(), String> {
        let ready: Vec<StateHash> = self.making.iter().filter(|(_, m)| m.is_done()).map(|(hash, _)| *hash).collect();
        for hash in ready {
            let Some(thread) = self.making.remove(&hash).and_then(|mut m| m.0.take()) else { continue };
            let place = thread.join().map_err(|_| "a new round could not be made")??;
            self.unused.insert(place.world);
            self.places.insert(place.world, place);
        }
        Ok(())
    }

    /// Waits until the ledger and new rounds are on disk.
    pub fn wait(&mut self) -> Result<(), String> {
        while !self.making.values().all(Making::is_done) {
            std::thread::sleep(Duration::from_millis(1));
        }
        self.clerk.as_mut().map_or(Ok(()), Clerk::wait)
    }

    /// The same before the end, so that a new round is closed like the others.
    pub fn finish(&mut self) -> Result<(), String> {
        self.wait()?;
        self.made()
    }

    /// For tests.
    pub fn slow_down(&mut self, by: Duration, ledger: bool) {
        self.slow = by;
        self.places.values_mut().for_each(|p| p.store.slow_down(by));
        if let Some(clerk) = self.clerk.as_mut().filter(|_| ledger) {
            clerk.slow_down(by);
        }
    }
}

fn create(
    id: u64,
    path: &Path,
    content: Arc<Content>,
    map: Arc<Map>,
    build: [u8; 20],
    size: Size,
    slow: Duration,
) -> Result<Place, String> {
    files::make_private(path)?;
    let hash = content.hash;
    let mut game = Game::new(content, map, files::random())?;
    game.carry_out(&Entry::Server { command: ServerCommand::OpenRound { size } })
        .map_err(|w| format!("no round: {w:?}"))?;
    let sections = game.sections();
    let head = Head::new(game.step(), id, hash, &sections);
    let mut store = Store::create(path, build, &head, &sections).map_err(|e| fail(path, e))?;
    store.slow_down(slow);
    let mut place = Place::new(id, game, store);
    let epoch = place.store.epoch();
    place
        .carry_out(&Entry::Server { command: ServerCommand::Started { epoch } })?
        .map_err(|w| fail(path, format!("{w:?}")))?;
    place.flush()?;
    Ok(place)
}

impl Server {
    /// Whether this about a trip is on disk in every world. Whoever hears no asks again in a
    /// later tick, and by then it is flushed. What is asked about must not change any more.
    pub(crate) fn on_disk(&mut self, fact: Fact, trip: TripId) -> bool {
        let now = self.home.game.step();
        if let Some(noted) = self.rounds.noted.get_mut(&(fact, trip)) {
            noted.asked = now;
            return noted.steps.iter().all(|(at, step)| {
                at.map_or(Some(&self.home), |id| self.rounds.places.get(&id)).is_none_or(|p| p.safe >= *step)
            });
        }
        let mut steps = vec![];
        let rounds = self.rounds.places.iter_mut().map(|(id, p)| (Some(*id), p));
        for (at, place) in std::iter::once((None, &mut self.home)).chain(rounds) {
            // Not the step of now: its flush may be under way already, without what came after.
            steps.push((at, place.game.step() + 1));
            place.hurry = true;
        }
        self.rounds.noted.insert((fact, trip), Noted { steps, asked: now });
        false
    }

    pub(crate) fn forget_noted(&mut self) {
        let now = self.home.game.step();
        self.rounds.noted.retain(|_, n| n.asked + FORGET_STEPS > now);
    }

    /// Home trips reserve places immediately, even before the clients reconnect or the ledger answers.
    fn open_rounds(&self, team: TeamId, members: usize) -> BTreeMap<StateHash, u64> {
        let mut open = BTreeMap::new();
        let Some(rules) = &self.rounds.rules else { return open };
        let home = &self.home.game.world;
        for (&id, place) in &self.rounds.places {
            let world = &place.game.world;
            let Some(round) = world.round() else { continue };
            if place.game.members(team) != 0 || self.rounds.closing.contains(&id) {
                continue;
            }
            let mut pending = 0;
            let mut pending_teams = BTreeSet::new();
            for (player, away) in home.trips().into_iter().flat_map(|t| t.travellers()) {
                if away.host == id && !round.knows(away.trip) {
                    pending += 1;
                    if let Some(p) = home.players().get(player) {
                        pending_teams.insert(p.team);
                    }
                }
            }
            if pending_teams.contains(&team) || !round.fits(rules, world.tick(), members, pending) {
                continue;
            }
            // Each group needs its own entrance, including those still on the way.
            let entrances = world.map().places().iter().filter(|p| p.kind == "entrance").count();
            if round.groups() as usize + pending_teams.len() >= entrances {
                continue;
            }
            // Old saves have no hash section, but recovery uses the same configured pack.
            if let Some(hash) = place.game.destination.or_else(|| {
                self.rounds.maps.iter().find_map(|(&hash, map)| Arc::ptr_eq(map, world.map()).then_some(hash))
            }) {
                open.entry(hash).or_insert(id);
            }
        }
        open
    }

    /// At home: a team whose members who are online all want to, sets off together.
    pub(crate) fn set_off(&mut self) -> Result<(), String> {
        let mut teams: BTreeMap<TeamId, Vec<(PlayerId, Option<StateHash>, u8)>> = BTreeMap::new();
        for client in self.clients.values() {
            if let Client::Playing(g) = client {
                if g.at.is_none() {
                    teams.entry(g.team).or_default().push((g.player, g.ready, g.wants));
                }
            }
        }
        self.rounds.made()?;
        for (team, members) in teams {
            let open = self.open_rounds(team, members.len());
            let ready: Vec<PlayerId> = members.iter().filter(|m| m.1.is_some()).map(|m| m.0).collect();
            let destination = members.iter().find_map(|m| m.1);
            let why = destination.and_then(|hash| {
                if self.rounds.maps.is_empty() {
                    Some(ff_api::Refusal::NotPossibleHere {})
                } else if self.rounds.rules.as_ref().is_some_and(|r| members.len() > r.most_players) {
                    Some(ff_api::Refusal::NoRoom {})
                } else if !self.rounds.maps.contains_key(&hash) || members.iter().filter_map(|m| m.1).any(|h| h != hash)
                {
                    Some(ff_api::Refusal::Invalid {})
                } else {
                    members.iter().find_map(|m| self.home.game.world.may_depart(m.0).err())
                }
            });
            let size = match members.len() {
                1 => Some(Size::Solo {}),
                2 => Some(Size::Duo {}),
                3 | 4 => Some(Size::Squad {}),
                _ => None,
            };
            if let Some((size, hash)) = size.zip(destination).filter(|_| ready.len() == members.len() && why.is_none())
            {
                if let Some(&host) = open.get(&hash) {
                    self.rounds.unused.remove(&host);
                    let home = self.home.world;
                    // A client may say anything.
                    let kinds = self.rounds.content.expedition_loot().map_or(0, |l| l.kinds().len());
                    let wants = members.iter().map(|m| m.2).filter(|w| (1..=kinds).contains(&usize::from(*w)));
                    // Mates of theirs may still be on the way there.
                    self.rounds.wants.entry((host, team)).or_default().extend(wants);
                    for (player, ..) in members {
                        let command = ServerCommand::Depart { player, home, host };
                        if let Err(why) = self.home.carry_out(&Entry::Server { command })? {
                            say(&format!("could not set off: {why:?}"));
                        }
                    }
                    continue;
                }
                // Another team may join the one that is being made.
                if !self.rounds.making.contains_key(&hash) {
                    self.rounds.begin(size, hash)?;
                }
            }
            let told = !ready.is_empty() || !open.is_empty();
            let party = ServerMessage::Party { ready, why, open: open.into_keys().collect() };
            for client in self.clients.values_mut() {
                if let Client::Playing(g) = client {
                    if g.at.is_none() && g.team == team && (told || g.party.is_some()) {
                        g.party = Some(party.clone());
                    }
                }
            }
        }
        Ok(())
    }

    /// Takes the next step of every trip. Called after the clients' messages of this
    /// tick were made, so they hear of what happens here only with the next ones.
    pub(crate) fn pump(&mut self) -> Result<(), String> {
        let Some(clerk) = &mut self.rounds.clerk else { return Ok(()) };
        clerk.collect()?;
        self.open_trips()?;
        self.follow_lines()?;
        self.settle_trips()?;
        self.admit()?;
        self.delete_done()
    }

    /// `None`: ask again in a later tick.
    fn ask(&mut self, asker: u64, request: &LedgerRequest) -> Result<Option<LedgerAnswer>, String> {
        let clerk = self.rounds.clerk.as_mut().ok_or("there is no ledger")?;
        clerk.ask(Asker::World { id: asker }, request)
    }

    pub(crate) fn at_home(&mut self, command: ServerCommand) -> Result<(), String> {
        if let Err(why) = self.home.carry_out(&Entry::Server { command: command.clone() })? {
            say(&format!("refused at home: {command:?}: {why:?}"));
        }
        Ok(())
    }

    fn open_trips(&mut self) -> Result<(), String> {
        let world = &self.home.game.world;
        let content = world.content().clone();
        let abroad = |host| self.options.lobby.is_some() && !self.rounds.is_round(host);
        let opens: Vec<_> = world
            .trips()
            .into_iter()
            .flat_map(|t| t.to_open())
            .filter(|(_, a)| !abroad(a.host))
            .filter_map(|(player, a)| {
                Some((world.players().get(player)?.name.clone(), a.clone(), world.taken_pieces(a.trip).to_vec()))
            })
            .collect();
        let home = self.home.world;
        for (player, away, pieces) in opens {
            if !self.on_disk(Fact::Left, away.trip) {
                continue;
            }
            let mut goods = named(&content, away.goods.iter().map(|(i, n)| (*i, *n)));
            add_pieces(&mut goods, &content, &pieces);
            let request =
                LedgerRequest::Open { trip: away.trip, player, host: away.host, content: content.hash, goods };
            let Some(answer) = self.ask(home, &request)? else { continue };
            match answer {
                LedgerAnswer::Now { .. } => {}
                // It was never opened and never will be.
                LedgerAnswer::No { why: LedgerNo::HostGone {} } => {
                    self.at_home(ServerCommand::TripEnded { trip: away.trip, goods: away.goods })?;
                }
                other => say(&format!("trip {:?} is not opened: {other:?}", away.trip)),
            }
        }
        Ok(())
    }

    /// What the ledger says of those who are away, taken home.
    fn follow_lines(&mut self) -> Result<(), String> {
        let Some(ledger) = &self.rounds.clerk else { return Ok(()) };
        let content = self.home.game.world.content();
        let mut commands = vec![];
        for (_, away) in self.home.game.world.trips().into_iter().flat_map(|t| t.travellers()) {
            let trip = away.trip;
            let Some(line) = ledger.book().line(trip) else { continue };
            let goods = match &line.state {
                LineState::Open {} => {
                    if away.stage == (ff_trips::Stage::Departing {}) {
                        commands.push(ServerCommand::TripOpened { trip });
                    }
                    continue;
                }
                LineState::Closed { home } | LineState::Raided { home, .. } => home,
                LineState::Cancelled {} => &line.brought,
                LineState::Void {} => &line.owns,
            };
            match coming_home(content, line, goods) {
                Some(more) => commands.extend(more),
                None => say(&format!("trip {trip:?} brings goods that this content does not know")),
            }
        }
        commands.into_iter().try_for_each(|c| self.at_home(c))
    }

    fn settle_trips(&mut self) -> Result<(), String> {
        let content = self.home.game.world.content().clone();
        let settles: Vec<(u64, TripId, Settle)> = self
            .rounds
            .places
            .iter()
            .filter_map(|(id, p)| Some((*id, p.game.world.round()?)))
            .flat_map(|(id, r)| r.to_settle().map(move |(t, s)| (id, t, s.clone())))
            .collect();
        for (host, trip, settle) in settles {
            if !self.on_disk(Fact::Ended, trip) {
                continue;
            }
            let request = match settle {
                Settle::Close { home } => {
                    let mut goods = named(&content, home.into_iter().map(|(i, n)| (i, u64::from(n))));
                    if let Some(place) = self.rounds.places.get(&host) {
                        add_pieces(&mut goods, &content, place.game.world.carried_pieces(trip));
                    }
                    LedgerRequest::Close { trip, home: goods }
                }
                Settle::Cancel {} => LedgerRequest::Cancel { trip },
            };
            let Some(answer) = self.ask(host, &request)? else { continue };
            let done = match answer {
                LedgerAnswer::Now { line } => line.state != (LineState::Open {}),
                // It ended in another way, and the line says how.
                LedgerAnswer::No { why: LedgerNo::Different {} } => true,
                // Never opened. Done once home no longer waits for it.
                LedgerAnswer::No { why: LedgerNo::Unknown {} } => {
                    !self.home.game.world.trips().is_some_and(|t| t.travellers().any(|(_, a)| a.trip == trip))
                }
                other => {
                    say(&format!("trip {trip:?} is not settled: {other:?}"));
                    false
                }
            };
            if done {
                let Some(place) = self.rounds.places.get_mut(&host) else { continue };
                let command = ServerCommand::Settled { trip };
                if let Err(why) = place.carry_out(&Entry::Server { command })? {
                    say(&format!("not settled: {why:?}"));
                }
            }
        }
        Ok(())
    }

    /// A group comes into its round when all of it is waiting at the door.
    fn admit(&mut self) -> Result<(), String> {
        let Some(rules) = &self.rounds.rules else { return Ok(()) };
        let world = &self.home.game.world;
        let mut groups = BTreeMap::new();
        for (player, away) in world.trips().into_iter().flat_map(|t| t.travellers()) {
            let Some(place) = self.rounds.places.get(&away.host) else { continue };
            let Some(round) = place.game.world.round() else { continue };
            let Some(p) = world.players().get(player) else { continue };
            if !round.knows(away.trip) {
                let now = place.game.world.tick();
                let since = self.rounds.waiting_since.entry((away.host, p.team)).or_insert(now);
                let expired = !round.open(rules, now) || now.saturating_sub(*since) >= TURN_AWAY_TICKS;
                groups
                    .entry((away.host, p.team))
                    .or_insert_with(|| (expired, vec![]))
                    .1
                    .push((p.name.clone(), away.trip));
            }
        }
        self.rounds.waiting_since.retain(|key, _| groups.contains_key(key));
        self.rounds.wants.retain(|key, _| groups.contains_key(key));
        for ((id, team), (expired, group)) in groups {
            if expired {
                for (_, trip) in &group {
                    self.turn_away(id, *trip)?;
                }
                continue;
            }
            let at_door = |name: &str| {
                self.clients.iter().find_map(|(c, client)| match client {
                    Client::Waiting(w) if w.name == name && !w.is_visitor() => Some((*c, w.clone())),
                    _ => None,
                })
            };
            let line = |trip| self.rounds.clerk.as_ref().and_then(|l| l.book().line(trip));
            let ready: Option<Vec<_>> = group
                .iter()
                .map(|(name, trip)| {
                    let line = line(*trip).filter(|l| l.state == LineState::Open {})?;
                    let (goods, pieces) = numbered(&self.rounds.content, &line.brought)?;
                    let goods: Option<BTreeMap<ItemId, u32>> =
                        goods.into_iter().map(|(i, n)| Some((i, u32::try_from(n).ok()?))).collect();
                    Some((at_door(name)?, *trip, goods?, pieces))
                })
                .collect();
            let Some(ready) = ready else { continue };
            let mut arrivals = vec![];
            for ((client, waiting), trip, goods, _) in &ready {
                if let Some(player) = self.join_round(id, waiting, team)? {
                    arrivals.push((*client, waiting.clone(), Arrival { trip: *trip, player, goods: goods.clone() }));
                }
            }
            let whole = arrivals.len() == ready.len();
            let ahead = self.home.game.world.ahead(team);
            let group = arrivals.iter().map(|a| a.2.clone()).collect();
            let Some(place) = self.rounds.places.get_mut(&id) else { continue };
            if let Some(kinds) = self.rounds.wants.get(&(id, team)).filter(|k| !k.is_empty()) {
                let command = ServerCommand::TeamWants { team, kinds: kinds.iter().copied().collect() };
                place.carry_out(&Entry::Server { command })?.map_err(|why| format!("a team's wishes: {why:?}"))?;
            }
            for (_, trip, _, pieces) in ready.iter().filter(|r| !r.3.is_empty()) {
                let command = ServerCommand::CarryPieces { trip: *trip, pieces: pieces.clone() };
                place.carry_out(&Entry::Server { command })?.map_err(|why| format!("pieces: {why:?}"))?;
            }
            let admitted =
                whole && place.carry_out(&Entry::Server { command: ServerCommand::Admit { group } })?.is_ok();
            if !admitted {
                for (_, trip, ..) in &ready {
                    self.turn_away(id, *trip)?;
                }
                continue;
            }
            // only a team that came in may set the level of the round
            if let Some(command) = ahead {
                let place = self.rounds.places.get_mut(&id).expect("admitted there");
                place.carry_out(&Entry::Server { command })?.map_err(|why| format!("a team's stage: {why:?}"))?;
            }
            for (client, waiting, _) in arrivals {
                self.welcome(client, Some(id), &waiting, team);
            }
        }
        Ok(())
    }

    fn turn_away(&mut self, round: u64, trip: TripId) -> Result<(), String> {
        let Some(place) = self.rounds.places.get_mut(&round) else { return Ok(()) };
        if let Err(why) = place.carry_out(&Entry::Server { command: ServerCommand::TurnAway { trip } })? {
            say(&format!("not turned away: {why:?}"));
        }
        Ok(())
    }

    /// A round that nobody is in, comes to or waits for is shut in the ledger and deleted.
    fn delete_done(&mut self) -> Result<(), String> {
        let trips = self.home.game.world.trips();
        // One that nobody has set off to stays while it lets teams in, or whoever says ready and not ready all the
        // time would have a new one made each time.
        let is_new = |id, r: &ff_expeditions::Round, now| {
            self.rounds.unused.contains(id) && self.rounds.rules.as_ref().is_some_and(|rules| r.open(rules, now))
        };
        let done: Vec<u64> = self
            .rounds
            .places
            .iter()
            .filter(|(id, p)| {
                p.game.world.round().is_none_or(|r| {
                    let empty = r.inside_players().next().is_none() && r.to_settle().next().is_none();
                    empty && !is_new(id, r, p.game.world.tick())
                }) && !trips.is_some_and(|t| t.travellers().any(|(_, a)| a.host == **id))
            })
            .map(|(id, _)| *id)
            .collect();
        for id in done {
            self.rounds.closing.insert(id);
            if self.ask(id, &LedgerRequest::Shut {})? != Some(LedgerAnswer::Shut { open: 0 }) {
                continue;
            }
            let there = |c: &Client| matches!(c, Client::Playing(g) if g.at == Some(id));
            let guests: Vec<_> = self.clients.iter().filter(|(_, c)| there(c)).map(|(c, _)| *c).collect();
            guests.into_iter().for_each(|c| self.part(c, "The round is over.", true, End::Crossing {}));
            let path = self.rounds.path(id);
            self.rounds.closing.remove(&id);
            self.rounds.unused.remove(&id);
            if let (Some(place), Some(clerk)) = (self.rounds.places.remove(&id), &mut self.rounds.clerk) {
                clerk.bury(place, path)?;
            }
        }
        Ok(())
    }

    /// The players of this server who are inside a round.
    pub fn rounds(&self) -> impl Iterator<Item = (u64, &Game)> {
        self.rounds.places.iter().map(|(id, p)| (*id, &p.game))
    }

    /// The ledger of the trips, on a server with rounds.
    pub fn ledger(&self) -> Option<&Book> {
        self.rounds.clerk.as_ref().map(Clerk::book)
    }

    /// Guests who are no longer in the world they play in have crossed over: home into a
    /// round, or out of a round. They have been told everything of this tick.
    pub(crate) fn cross_over(&mut self, at: Option<u64>) {
        let Some(place) = at.map_or(Some(&mut self.home), |id| self.rounds.places.get_mut(&id)) else { return };
        // Visitors from another world are told once the ledger has taken their trip back.
        let gone = |g: &Guest| {
            g.at == at && !is_visitor(&g.name) && place.game.world.players().get(g.player).is_none_or(|p| !p.here)
        };
        let gone: Vec<_> = self
            .clients
            .iter()
            .filter_map(|(id, c)| match c {
                Client::Playing(g) if gone(g) => Some((*id, g.player)),
                _ => None,
            })
            .collect();
        for (_, player) in &gone {
            place.news.doings.left(*player);
        }
        for (id, _) in gone {
            self.part(id, "You cross over.", true, End::Crossing {});
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_content::{Habit, MOST_SOCKETS};

    /// What is fitted to a piece crosses with it, and no name gets longer than the ledger takes.
    #[test]
    fn pieces_come_back_from_the_lists_of_the_ledger() {
        let content = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
        let item = content.find_item("fine_longsword").unwrap();
        let mut works =
            Works { tag: u16::MAX, parts: [u16::MAX; MOST_SOCKETS], lost: 255, charge: u16::MAX, ..Works::default() };
        for habit in [Habit::Cutting, Habit::Parrying, Habit::Travelling] {
            works.past.used(habit, u16::MAX);
        }
        (works.past.mends, works.past.hands) = (255, 255);
        let maker = TeamId(u16::MAX);
        let plain = Piece { item, maker, left: 60, parts: 9, works: Works::default() };
        let full = Piece { left: 500, works, ..plain };
        let mut goods = NamedGoods::new();
        add_pieces(&mut goods, &content, &[plain, full, plain]);
        let longest = goods.keys().map(String::len).max().unwrap();
        assert!(longest + 48 <= ff_protocol::LONGEST_ID + "fine_longsword".len(), "{longest}");
        let mut back = numbered(&content, &goods).unwrap().1;
        back.sort_by_key(|p| p.left);
        assert_eq!(back, [plain, plain, full]);
        assert_eq!(numbered(&content, &NamedGoods::from([("fine_longsword@1.60.0g".into(), 1)])), None);
    }
}
