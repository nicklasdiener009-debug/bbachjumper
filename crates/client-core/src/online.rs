//! A server connection: sends wishes, takes in news, and comes back by itself when the
//! line breaks.

use crate::doings::Doings;
use crate::fights::{at_rest, Fights, Health};
use crate::floating::Drift;
use crate::mirror::Mirror;
use crate::times::Times;
use crate::view::{
    AlarmKind, Animal, Cart, KnownGround, Note, Other, Outline, OwnRod, Parcel, Party, Rockfall, RoundNews, Sized,
    State, TeamMap, Vehicle, View,
};
use crate::voices::VoicePiece;
use crate::walker::{fade, offset, Limp, Riding, Walker};
use ff_animals::{Gait, Rules};
use ff_api::{BodySize, Box3, EntityId, Ground, PlayerCommand, PlayerId, SiteId, Stack, TeamId};
use ff_base::{Pos, StateHash, STEPS_PER_SECOND, STEPS_PER_TICK, TICKS_PER_SECOND};
use ff_building::{Built, Shape};
use ff_combat::Fighter;
use ff_factory::Factory;
use ff_net::{Channel, Connection, Event, Fault, Fingerprint, Limits, Reason};
use ff_players::{Input, Motion};
use ff_protocol::{
    Answer, Answered, Body, CartSeen, ClientMessage, End, GameSeen, GearNews, JoinCode, Mount, MountPlace, Move,
    Numbered, Opening, OwnBody, OwnFighter, Placed, Reply, ServerMessage, Stride, Swing, Token, LAST_MOVES,
    LOOK_UP_DEGREES,
};
use ff_terrain::{Cleared, Map};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::hash::{BuildHasher, RandomState};
use std::net::SocketAddr;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::{Arc, PoisonError};

/// A team has at most 20 around; more than this is a lie.
const MOST_PARCELS: usize = 64;
/// More than a team may set out.
const MOST_OUTLINES: usize = 4096;
/// The server keeps the answers to the last 128 commands. With fewer under way, none that
/// has to be asked for again can be missing.
const MOST_UNDER_WAY: u32 = 64;
/// Between two tries to connect.
const TRY_AGAIN_US: u64 = 250_000;
/// Each failed try doubles the wait, up to this.
const LONGEST_WAIT_US: u64 = 1_000_000;
/// Without news for so long the own body stands still: the server lets it stand after half a second without its
/// movements (`MoveInbox::MOST_HELD`), and running on would only mean being thrown back.
const SILENT_US: u64 = 700_000;
/// A server that lets us in at all answers the first words at once. Without an answer for so long something of them is
/// lost for good, and a new try is faster than waiting until the old one counts as dead.
const NO_ANSWER_US: u64 = 4_000_000;
/// While we come in, a small message goes out so often, and one comes back. A line on which something travels notices
/// at once what got lost; one that is quiet only after seconds.
const KNOCK_US: u64 = 100_000;
/// The server's clock can't be so far from what it said before: 10 minutes.
const MOST_JUMP: u64 = 600 * STEPS_PER_SECOND;
/// The server sends a site again at most every 10 seconds.
const ASK_AGAIN_US: u64 = 11_000_000;
/// Moves that the server hasn't confirmed yet: 5 seconds. More are not worth keeping.
const MOST_MOVES: usize = 300;
/// Bodies remembered for each player, to draw in between.
const MOST_PLACES: usize = 40;
/// A body that wasn't heard of for so many steps is out of sight.
const GONE_AFTER_STEPS: u64 = 120;
/// After a gap this long nobody is taken for gone for as long again: the server names somebody of whom nothing is new
/// only every 24 steps, and it was the line that was silent, not they.
const GAP_STEPS: u64 = 60;
/// A server that has no place for us now is asked again only after so long.
const TURNED_AWAY_US: u64 = 8_000_000;

/// When the line to another world is gone for so long, the game goes home instead.
const GIVE_UP_ABROAD_US: u64 = 30_000_000;

/// How to find a server and to know that it is the right one: `host:port#fingerprint`, or
/// `host:port,host:port#fingerprint` for one that is found in several places, such as at home
/// and over a private network.
pub struct Address {
    /// Each with its port, the one that answered last at the front. All are tried together. A name is
    /// looked up again for each try, because it may move.
    hosts: Vec<String>,
    fingerprint: Fingerprint,
}

impl Address {
    /// This one led to the server.
    fn reached(&mut self, host: &str) {
        if let Some(n) = self.hosts.iter().position(|h| h == host) {
            self.hosts[..=n].rotate_right(1);
        }
    }

    /// The server says where it is found now. The way that led to it stays the first.
    fn learn(&mut self, places: &[String]) {
        self.hosts.truncate(1);
        let new = places
            .iter()
            .filter(|p| !self.hosts.contains(p))
            .take(ff_protocol::MOST_PLACES - self.hosts.len())
            .cloned();
        self.hosts.extend(new.collect::<Vec<_>>());
    }
}

impl std::fmt::Display for Address {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}#{}", self.hosts.join(","), self.fingerprint)
    }
}

impl std::str::FromStr for Address {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let (places, fingerprint) = text.split_once('#').ok_or("the address has no fingerprint behind a #")?;
        let fingerprint = fingerprint.parse().map_err(|_| "the fingerprint in the address is not complete")?;
        let mut hosts = vec![];
        for host in places.split(',').take(ff_protocol::MOST_PLACES) {
            host.rsplit_once(':').and_then(|(_, port)| port.parse::<u16>().ok()).ok_or("the address has no port")?;
            hosts.push(host.to_owned());
        }
        Ok(Self { hosts, fingerprint })
    }
}

/// The hosts that were found, and where.
type Found = Vec<(String, SocketAddr)>;

fn find(hosts: &[String]) -> Found {
    let find = |host: &String| {
        if let Some(friend) = host.rsplit_once(':').and_then(|(name, _)| crate::tunnel::friend_of(name)) {
            return crate::tunnel::near(friend);
        }
        match host.parse() {
            Ok(at) => Some(at),
            Err(_) => std::net::ToSocketAddrs::to_socket_addrs(host).ok()?.next(),
        }
    };
    hosts.iter().filter_map(|h| Some((h.clone(), find(h)?))).collect()
}

/// Asks the system for names in a thread of its own, because the answer can take many seconds.
fn look_up(hosts: Vec<String>) -> Receiver<Found> {
    let (tell, answer) = channel();
    if hosts.iter().all(|h| h.parse::<SocketAddr>().is_ok()) {
        let _ = tell.send(find(&hosts));
        return answer;
    }
    // Nobody may be waiting any more. Without a thread nobody answers, which is the same as names
    // that aren't found.
    let ask = move || drop(tell.send(find(&hosts)));
    let _ = std::thread::Builder::new().name("look up".into()).spawn(ask);
    answer
}

/// How far a new connection has got.
#[derive(PartialEq)]
enum Phase {
    /// Waiting for the server's `Reply`.
    Opening,
    /// Waiting for `Welcome`.
    Hello,
    Playing,
}

/// A wish that hasn't been answered.
struct Wish {
    /// What the engine knows it by.
    ticket: u32,
    /// What the server knows it by, once it was sent.
    number: Option<u32>,
    /// The last movement before it, on this connection.
    after: u32,
    command: PlayerCommand,
    /// Sent on this connection.
    sent: bool,
}

/// A step that was walked before the server said so.
#[derive(Clone)]
struct Ahead {
    input: Stride,
    pos: Pos,
    motion: Motion,
    ride: Option<(EntityId, Gait)>,
    /// With a sword in the hand.
    fighter: Option<Fighter>,
}

/// Something that others move.
trait Moves {
    fn at(&self) -> (Pos, u16);
    /// How far up it looks, as in `Body`.
    fn look_up(&self) -> i8 {
        0
    }
}

impl Moves for Body {
    fn at(&self) -> (Pos, u16) {
        (self.pos, self.turn)
    }
    fn look_up(&self) -> i8 {
        self.look_up
    }
}

impl Moves for MountPlace {
    fn at(&self) -> (Pos, u16) {
        (self.pos, self.heading)
    }
}

/// A body, horse or cart: where it was, and how it is drawn.
struct Seen<T> {
    places: VecDeque<(u64, T)>,
    /// Drawn last at the last place that was known, because news were missing.
    stuck: bool,
    drawn: [f64; 3],
    offset: [f64; 3],
}

/// Where to draw something.
struct Drawn<T> {
    feet: [f64; 3],
    turn: u16,
    /// Degrees.
    look_up: f32,
    /// The nearer of the two places it is between.
    is: T,
}

impl<T: Moves + Copy> Seen<T> {
    fn new() -> Self {
        Self { places: VecDeque::new(), stuck: false, drawn: [0.0; 3], offset: [0.0; 3] }
    }

    fn heard(&mut self, step: u64, place: T) {
        if self.places.back().is_none_or(|(at, _)| *at < step) {
            self.places.push_back((step, place));
            if self.places.len() > MOST_PLACES {
                self.places.pop_front();
            }
        }
    }

    /// Brings it to the moment `now`, `microseconds` after the last one.
    fn show(&mut self, now: f64, microseconds: u64) -> Option<Drawn<T>> {
        while self.places.len() > 2 && self.places[1].0 as f64 <= now {
            self.places.pop_front();
        }
        let mut new = between(&self.places, now)?;
        fade(&mut self.offset, microseconds);
        if self.stuck {
            self.offset = offset(self.drawn, new.feet);
        }
        self.stuck = self.places.back().is_some_and(|(at, _)| *at as f64 <= now);
        new.feet.iter_mut().zip(self.offset).for_each(|(f, o)| *f += o);
        self.drawn = new.feet;
        Some(new)
    }
}

/// A horse or hand cart in sight.
struct Known {
    what: Mount,
    seen: Seen<MountPlace>,
}

pub struct Online {
    address: Address,
    /// The names of the server are being looked up.
    lookup: Option<Receiver<Found>>,
    /// What is tried now, in the order in which the line knows it.
    tried: Vec<String>,
    hello: ClientMessage,
    /// Whose voices are wanted, and what this server knows of it.
    pub hears: (bool, bool),
    hears_told: Option<(bool, bool)>,
    /// Where the next crossing leads, when the home server said so: a raid in another world.
    next_world: Option<(Address, Token)>,
    /// The home server and the token there, while we are with another one.
    away_from: Option<(Address, Token)>,
    lost_abroad_us: Option<u64>,
    content: [u8; 32],
    /// The home world's land and its hash, and those of the rounds if the game has them.
    home: (Arc<Map>, StateHash),
    pub rounds: Vec<(Arc<Map>, StateHash)>,
    /// The lands of private homes. That of the home is `home`.
    shelf: Vec<(Arc<Map>, StateHash)>,
    pub selected: usize,
    /// The kind of thing asked for at the gate, see `ClientMessage::Ready`.
    pub wants: u8,
    /// Of the last `Welcome`.
    world: Option<u64>,
    /// The server has sent us to another of its worlds.
    crossing: bool,
    line: Option<Connection>,
    phase: Phase,
    /// Time since the start, and when to try the next connection.
    now_us: u64,
    /// When the server last said where we are.
    heard_us: u64,
    /// Since when the line stands, and whether the server has answered our first words on it.
    greeted_us: Option<u64>,
    answered: bool,
    /// When to knock again.
    knock_us: u64,
    /// On this connection. It is the last of what is there from the beginning.
    bag_came: bool,
    try_at_us: u64,
    wait_us: u64,
    next_ticket: u32,
    last_number: u32,
    wishes: VecDeque<Wish>,
    next_move: u32,
    /// What was held down in the last step.
    held: Input,
    ahead: VecDeque<Ahead>,
    /// The last one of them that the server has seen.
    then: Option<Ahead>,
    fights: Fights,
    /// How often the server spoke of the own fighter, and how often that was not what we thought.
    pub words: (u64, u64),
    times: Times,
    others: BTreeMap<PlayerId, Seen<Body>>,
    /// Until this step nobody is taken for gone.
    all_stay: u64,
    doings: Doings,
    vehicles: BTreeMap<EntityId, Known>,
    carts: BTreeMap<EntityId, CartSeen>,
    /// Each animal as last heard of, and as heard of before that.
    game: BTreeMap<u16, [(u64, GameSeen); 2]>,
    /// The step of the newest list of them: who isn't in it is gone.
    game_told: u64,
    rules: Rules,
    pub mirrors: BTreeMap<SiteId, Mirror>,
    asked: BTreeMap<SiteId, u64>,
    /// Sites that this connection has sent. Copies from before it are out of date.
    sent_sites: BTreeSet<SiteId>,
    /// After coming back: what we knew before and haven't heard of again.
    old: BTreeSet<EntityId>,
    /// How often a copy of a site was wrong. Each one is a bug.
    pub differences: u64,
}

impl Online {
    pub fn new(
        view: &View,
        address: Address,
        name: &str,
        team: TeamId,
        token: &str,
        code: &str,
    ) -> Result<Self, String> {
        // The standard library starts each hasher with random keys of its own.
        let run = RandomState::new().hash_one(());
        let hello = ClientMessage::Hello {
            name: name.into(),
            team,
            token: Token(token.into()),
            run,
            code: JoinCode::typed(code),
        };
        hello.encode().map_err(|_| "the name or the token is too long")?;
        Ok(Self {
            address,
            lookup: None,
            tried: vec![],
            hello,
            next_world: None,
            away_from: None,
            lost_abroad_us: None,
            content: view.content.hash,
            home: (view.land.clone(), StateHash::of(&view.land.to_pack())),
            rounds: vec![],
            shelf: vec![],
            selected: 0,
            wants: 0,
            world: None,
            crossing: false,
            line: None,
            phase: Phase::Opening,
            hears: (true, false),
            hears_told: None,
            now_us: 0,
            heard_us: 0,
            greeted_us: None,
            answered: false,
            knock_us: 0,
            bag_came: false,
            try_at_us: 0,
            wait_us: TRY_AGAIN_US,
            next_ticket: 1,
            last_number: 0,
            wishes: VecDeque::new(),
            next_move: 1,
            held: Input::default(),
            ahead: VecDeque::new(),
            then: None,
            fights: Fights::new(&view.content, view.land.scale())?,
            words: (0, 0),
            times: Times::default(),
            others: BTreeMap::new(),
            all_stay: 0,
            doings: Doings::default(),
            vehicles: BTreeMap::new(),
            carts: BTreeMap::new(),
            game: BTreeMap::new(),
            game_told: 0,
            rules: Rules::new(&view.content, view.land.scale())?,
            mirrors: BTreeMap::new(),
            asked: BTreeMap::new(),
            sent_sites: BTreeSet::new(),
            old: BTreeSet::new(),
            differences: 0,
        })
    }

    /// Says whether this player wants to set off. Lost without a line.
    pub fn ready(&mut self, yes: bool) {
        let map = self.rounds.get(self.selected).map_or(StateHash([0; 16]), |r| r.1);
        if self.phase == Phase::Playing {
            self.put(&ClientMessage::Ready { yes, map, wants: self.wants });
        }
    }

    /// A land that a private home may be on.
    pub fn add_shelf_land(&mut self, land: Arc<Map>) {
        let hash = StateHash::of(&land.to_pack());
        self.shelf.push((land, hash));
    }

    /// The land of the rounds, which the server may send this player into.
    pub fn set_round_land(&mut self, land: Arc<Map>) {
        let hash = StateHash::of(&land.to_pack());
        self.rounds.push((land, hash));
    }

    pub fn has_round_land(&self) -> bool {
        !self.rounds.is_empty()
    }

    /// The number of the world we were let into last.
    pub fn world(&self) -> Option<u64> {
        self.world
    }

    /// How far coming in has got, by what really happened: 0 the computer is looked for, 1 it is
    /// being reached, 2 it answers and we sign in, 3 we are in and what stands around us comes.
    pub fn stage(&self) -> u8 {
        match (&self.line, self.greeted_us, &self.phase) {
            (None, ..) => 0,
            (_, None, _) => 1,
            (_, _, Phase::Opening | Phase::Hello) => 2,
            (_, _, Phase::Playing) => 3,
        }
    }

    /// Seconds until the next try to connect. `None` while one runs or the line stands.
    pub fn wait_s(&self) -> Option<f32> {
        let left = self.try_at_us.checked_sub(self.now_us).filter(|left| *left > 0 && self.line.is_none());
        left.map(|us| us as f32 / 1e6)
    }

    pub fn send(&mut self, view: &mut View, command: PlayerCommand) -> u32 {
        let ticket = self.next_ticket;
        self.next_ticket += 1;
        // Something that no message can hold would leave a gap in the numbers.
        let numbered = Numbered { number: u32::MAX, after: u32::MAX, command: command.clone() };
        if (ClientMessage::Commands { list: vec![numbered] }).encode().is_err() {
            view.notes.push(Note::Refused { number: ticket, why: ff_api::Refusal::Invalid {} });
            return ticket;
        }
        // Whoever stops and gathers at once must have stopped for the server, too.
        let after = if view.walker.input == self.held { self.next_move - 1 } else { self.next_move };
        self.wishes.push_back(Wish { ticket, number: None, after, command, sent: false });
        ticket
    }

    pub(crate) fn breath(&self) -> Option<(f32, f32)> {
        self.fights.breath()
    }

    pub(crate) fn take_touches(&mut self) -> Vec<crate::Touch> {
        self.fights.take_touches()
    }

    pub(crate) fn quick_for(&self) -> f32 {
        self.fights.quick_for()
    }

    pub(crate) fn holds(&self) -> (f32, f32) {
        self.fights.holds()
    }

    /// The moment that is drawn, in steps of the server.
    pub fn shown_steps(&self) -> f64 {
        self.times.shown_steps()
    }

    pub fn moment(&self) -> (u64, f32) {
        let ticks = self.times.shown_steps() / STEPS_PER_TICK as f64;
        (ticks as u64, ticks.fract() as f32)
    }

    pub(crate) fn cart_way(&self, cart: EntityId) -> &[(u64, Pos)] {
        self.carts.get(&cart).map_or(&[], |c| &c.way)
    }

    /// The line stands, but for a moment nothing has come through it.
    pub fn is_silent(&self) -> bool {
        self.phase == Phase::Playing && self.now_us > self.heard_us + SILENT_US
    }

    /// The site of something that is mirrored, and the part of the way to its next tick.
    pub fn factory(&self, site: SiteId) -> Option<(&Factory, f32)> {
        let (factory, tick) = self.mirrors.get(&site)?.shown()?;
        Some((factory, (self.times.shown_steps() / STEPS_PER_TICK as f64 - tick as f64).clamp(0.0, 1.0) as f32))
    }

    pub fn update(&mut self, view: &mut View, microseconds: u64) {
        if matches!(view.state, State::Ended(_)) {
            return;
        }
        self.now_us += microseconds;
        self.times.pass(microseconds);
        self.connect(view);
        for event in self.line.as_mut().map(Connection::poll).unwrap_or_default() {
            match event {
                Event::Connected => {
                    (self.greeted_us, self.answered) = (Some(self.now_us), false);
                    if let Some(host) = self.line.as_ref().and_then(|line| self.tried.get(line.reached())) {
                        self.address.reached(host);
                    }
                }
                Event::Message { channel, bytes } => self.message(view, channel, &bytes),
                Event::Disconnected { reason } => self.broken(view, reason),
            }
            if std::mem::take(&mut self.crossing) {
                // At once: the server knows where we belong now.
                self.change_server();
                (self.line, self.try_at_us, self.wait_us) = (None, self.now_us, TRY_AGAIN_US);
                self.greeted_us = None;
                view.state = State::Connecting;
                break;
            }
            if matches!(view.state, State::Ended(_)) {
                self.line = None;
                return;
            }
        }
        if !self.answered && self.greeted_us.is_some_and(|at| self.now_us > at + NO_ANSWER_US) {
            self.broken(view, Reason::Silent);
        }
        let coming_in = self.phase != Phase::Playing || !self.bag_came;
        if self.greeted_us.is_some() && coming_in && self.now_us >= self.knock_us {
            self.knock_us = self.now_us + KNOCK_US;
            self.put(&ClientMessage::Ping { id: 0 });
        }
        // Only now it is known where we stand and what we have.
        if self.line.is_some() && self.phase == Phase::Playing && self.bag_came && self.times.started() {
            view.state = State::Playing;
            view.came_in = true;
        }
        self.walk(view, microseconds);
        if self.phase == Phase::Playing && self.line.is_some() {
            self.send_wishes();
            if self.hears_told != Some(self.hears) {
                let (team, others) = self.hears;
                self.put(&ClientMessage::Hears { team, others });
                self.hears_told = Some(self.hears);
            }
        }
        self.show(view, microseconds);
    }

    fn connect(&mut self, view: &mut View) {
        if self.line.is_some() || self.now_us < self.try_at_us {
            return;
        }
        view.state = State::Connecting;
        self.phase = Phase::Opening;
        let lookup = self.lookup.get_or_insert_with(|| look_up(self.address.hosts.clone()));
        let found = match lookup.try_recv() {
            Err(TryRecvError::Empty) => return,
            found => found.unwrap_or_default(),
        };
        self.lookup = None;
        if found.is_empty() {
            if let ([host], false) = (&self.address.hosts[..], view.came_in) {
                return view.end(End::Other {}, format!("There is no computer called {host}."));
            }
            return self.broken(view, Reason::Lost);
        }
        let ways: Vec<SocketAddr>;
        (self.tried, ways) = found.into_iter().unzip();
        match Connection::open_any(&ways, self.address.fingerprint, Limits::client()) {
            Ok(mut line) => {
                let _ = line.send(Channel::Reliable, Opening::ours(self.content).encode());
                self.line = Some(line);
            }
            Err(e) => view.end(End::Other {}, format!("no connection is possible: {e}")),
        }
    }

    /// To the other world's server, back home, or nowhere else: it depends on what was said.
    fn change_server(&mut self) {
        if let Some((address, token)) = self.next_world.take() {
            let before = (std::mem::replace(&mut self.address, address), self.use_token(token));
            self.away_from.get_or_insert(before);
        } else if let Some((address, token)) = self.away_from.take() {
            self.address = address;
            self.use_token(token);
        }
        (self.lookup, self.lost_abroad_us) = (None, None);
    }

    /// Gives the one that was used until now.
    fn use_token(&mut self, new: Token) -> Token {
        match &mut self.hello {
            ClientMessage::Hello { token, .. } => std::mem::replace(token, new),
            _ => new,
        }
    }

    /// Most breaks heal by themselves.
    fn broken(&mut self, view: &mut View, reason: Reason) {
        (self.line, self.greeted_us) = (None, None);
        // The other world is gone: home knows what becomes of the trip.
        if self.away_from.is_some() {
            let since = *self.lost_abroad_us.get_or_insert(self.now_us);
            if self.now_us >= since + GIVE_UP_ABROAD_US {
                self.change_server();
                (self.try_at_us, self.wait_us) = (self.now_us, TRY_AGAIN_US);
                view.state = State::Connecting;
                return;
            }
        }
        self.try_at_us = self.now_us + self.wait_us;
        self.wait_us = (self.wait_us * 2).min(LONGEST_WAIT_US);
        match reason {
            // Slow for a moment, for example while the computer was asleep.
            Reason::OurFault(Fault::NotReading) => view.state = State::Connecting,
            // Once we were in, it is only somebody else at the old address, perhaps for a while.
            Reason::WrongServer if view.came_in => view.state = State::Connecting,
            Reason::WrongServer => view.end(End::Stranger {}, reason.to_string()),
            Reason::OurFault(_) => view.end(End::Other {}, reason.to_string()),
            _ => view.state = State::Connecting,
        }
    }

    pub(crate) fn put(&mut self, message: &ClientMessage) {
        if let (Some(line), Ok((channel, bytes))) = (&mut self.line, message.encode()) {
            // When the connection is over, `Disconnected` will say so.
            let _ = line.send(channel, bytes);
        }
    }

    fn message(&mut self, view: &mut View, channel: Channel, bytes: &[u8]) {
        if self.phase == Phase::Opening {
            if channel == Channel::Lossy {
                return; // it overtook the reply
            }
            match Reply::decode(bytes) {
                Ok(Reply { refusal: None, .. }) if channel == Channel::Reliable => {
                    self.phase = Phase::Hello;
                    self.put(&ClientMessage::Ask {});
                    let hello = self.hello.clone();
                    self.put(&hello);
                }
                Ok(Reply { server, refusal: Some(why) }) => {
                    let same = server == Opening::ours(self.content);
                    view.end(if same { End::WorldFull {} } else { End::Version {} }, why);
                }
                _ => view.end(End::Version {}, "this server does not speak our language".into()),
            }
            return;
        }
        match ServerMessage::decode(channel, bytes) {
            Ok(message) => self.news(view, message),
            Err(e) => view.end(End::Other {}, format!("the server sent something that can't be read: {e}")),
        }
    }

    fn news(&mut self, view: &mut View, message: ServerMessage) {
        match message {
            ServerMessage::Welcome { player, team, step, done, same_run, map, code, world, scale } => {
                if done > u32::MAX / 2 {
                    return self.impossible(view);
                }
                let lands = std::iter::once(&self.home).chain(&self.shelf).chain(&self.rounds);
                let Some(land) = lands.into_iter().find(|l| l.1 == map).map(|l| l.0.clone()) else {
                    view.end(End::Map {}, "this server has another map than your game".into());
                    return;
                };
                // The pack is the same at every scale; the world says how much finer it is built on.
                let Ok((land, fights, rules)) = at_scale(view, land, scale.into()) else {
                    return self.impossible(view);
                };
                if self.world.replace(world).is_some_and(|before| before != world) {
                    self.cross(view);
                }
                (view.land, self.fights, self.rules) = (land, fights, rules);
                (view.player, view.team) = (Some(player), team);
                // The server names the small ones anew.
                view.sizes.clear();
                view.walker.size = BodySize::Tall;
                view.join_code(code);
                self.come_in(view, step, done, same_run);
            }
            ServerMessage::Answers { list } => list.into_iter().for_each(|a| self.answer(view, a)),
            ServerMessage::Events { list } => {
                for event in &list {
                    if let ff_api::Event::Fell { who, by } = event {
                        if Some(*who) == view.player {
                            view.fell_by = Some(*by);
                        }
                    }
                    if let Some((kind, thing)) = alarm(event) {
                        // Raiders hear of the walls they break, too.
                        let own = view.building.get(thing).is_some_and(|b| b.team == view.team);
                        let middle = |b: Box3| {
                            Pos::new(b.low.x.midpoint(b.high.x), b.low.y.midpoint(b.high.y), b.low.z.midpoint(b.high.z))
                        };
                        if let Some(space) = view.building.solid(thing).filter(|_| own) {
                            view.talk.alarm(kind, thing, middle(space));
                        }
                    }
                    if let ff_api::Event::Gear { by, pos, sign } = event {
                        view.kit.sign(*by, *pos, sign.clone());
                    }
                    match *event {
                        ff_api::Event::FloorTried { floor, hollow } => {
                            if hollow {
                                view.solid.remove(&floor)
                            } else {
                                view.solid.insert(floor)
                            };
                        }
                        // Since the last raid somebody may have dug.
                        ff_api::Event::RaidStarted { .. } => view.solid.clear(),
                        ff_api::Event::PartDropped { pos } => view.part_lies = Some(pos),
                        ff_api::Event::PartBack { .. } | ff_api::Event::PartLost { .. } => view.part_lies = None,
                        ff_api::Event::Treating { item, part, until } => {
                            view.treating = (until > 0).then_some((item, part, until));
                        }
                        ff_api::Event::Treated { .. } => view.treating = None,
                        ff_api::Event::TreatingMate { by, mate, item, part, until, .. } if view.player == Some(by) => {
                            view.nursing = (until > 0).then_some((mate, item, part, until));
                        }
                        ff_api::Event::Raised { entity, sign: ff_api::RaiseSign::Heaved { help, .. }, .. } => {
                            view.heaved = Some((entity, help));
                        }
                        ff_api::Event::Falls { pos: top, to, rocks: true, seconds } => {
                            let begins = self.moment().0 + u64::from(seconds) * TICKS_PER_SECOND;
                            // long after they came to rest nobody sees them any more
                            view.rockfalls.retain(|r| r.top != top && r.begins + 120 * TICKS_PER_SECOND > begins);
                            view.rockfalls.push(Rockfall { top, to, begins });
                        }
                        ff_api::Event::SkillUsed { by, skill, pos, rest } if view.player == Some(by) => {
                            view.skill_used(skill, pos, rest);
                        }
                        ff_api::Event::HandLent { by, seconds, .. } if view.player == Some(by) => {
                            view.hand_lent(seconds);
                        }
                        _ => {}
                    }
                }
                view.notes.extend(list.into_iter().map(Note::Event));
            }
            // Another world's server knows nothing of our invitations.
            ServerMessage::WayIn { .. } if self.away_from.is_some() => {}
            ServerMessage::WayIn { code, places } => {
                view.join_code(code);
                if !places.is_empty() {
                    self.address.learn(&places);
                    let found = Some(self.address.to_string());
                    *view.found.lock().unwrap_or_else(PoisonError::into_inner) = found;
                    view.places = places;
                }
            }
            ServerMessage::Unlocks { list } => view.unlocked(&list),
            ServerMessage::Team { news } => view.team_news(news),
            ServerMessage::Finds { mut list } => {
                // The engine looks these up in its tables.
                let kinds = view.content.finds.len();
                list.retain(|f| usize::from(f.kind) < kinds);
                if list.iter().any(|f| !view.in_the_world(f.pos)) {
                    return self.impossible(view);
                }
                view.finds = list;
            }
            ServerMessage::Mates { list } => view.mates = list,
            ServerMessage::Said { player, name, text } => view.talk.said(player, name, text),
            ServerMessage::Voice { player, here, mate, number, name, sound } => {
                view.voices.came(name, VoicePiece { player, here, mate, number, sound });
            }
            ServerMessage::Pointed { player, name, pos } => view.talk.pointed(player, name, pos),
            ServerMessage::TeamMap { marks, found, built } => view.team_map = TeamMap { marks, found, built },
            ServerMessage::Calls { mut list } => {
                let kinds = view.content.calls.len();
                list.retain(|c| usize::from(c.kind) < kinds);
                if list.iter().any(|c| !view.in_the_world(c.pos)) {
                    return self.impossible(view);
                }
                view.calls = list;
            }
            ServerMessage::Bag { slots } => {
                view.slots = slots;
                self.bag_came = true;
                // The first bag comes after everything in sight: the rest is gone.
                std::mem::take(&mut self.old).into_iter().for_each(|e| view.hide(e));
                self.mirrors.retain(|site, _| self.sent_sites.contains(site));
                self.wait_us = TRY_AGAIN_US;
            }
            ServerMessage::Buildings { placed, removed } => {
                removed.into_iter().for_each(|e| view.hide(e));
                placed.into_iter().for_each(|p| self.placed(view, p));
            }
            ServerMessage::Fighters { step, your_move, part, you, list } => {
                if self.phase != Phase::Playing || step.abs_diff(self.times.last()) > MOST_JUMP {
                    return;
                }
                let own = you.iter().map(|y| y.middle);
                if !list.iter().map(|b| b.pos).chain(own).all(|p| view.in_the_world(p)) {
                    return self.impossible(view);
                }
                for b in &list {
                    // Where somebody with a sword is, only this says in every tick.
                    if let Some(seen) = self.others.get_mut(&b.player) {
                        // Also over a `Body` of the same step: on a stair the two differ in height.
                        let Some((at, last)) = seen.places.back_mut() else { continue };
                        let body = Body { pos: b.pos, turn: b.turn, ..*last };
                        if *at == step {
                            *last = body;
                        }
                        seen.heard(step, body);
                    }
                }
                self.fights.heard(step, list.0);
                // the own fighter is only in the first part
                if part == 0 && self.fights.is_news(step) {
                    self.fighter(view, your_move, you);
                }
            }
            ServerMessage::Health { life, parts, lies, wounds, walk_pct, runs } => {
                // the message always has all parts
                let parts = parts.try_into().unwrap_or([life; ff_protocol::PARTS]);
                let wounds = wounds.try_into().unwrap_or_default();
                view.health = Health { life, parts, lies_until: lies, wounds };
                view.walker.limp = Limp { pct: walk_pct.into(), runs };
            }
            ServerMessage::Needs { food, water } => {
                view.needs = (food, water);
                view.refit();
            }
            ServerMessage::Gear { gear } => {
                view.gear = gear;
                self.fights.wear(gear);
            }
            ServerMessage::Pieces { list } => {
                view.pieces = list;
                view.refit();
            }
            ServerMessage::GearNews { news } => {
                if let GearNews::Kit { tuned, .. } = &news {
                    self.fights.tune(*tuned);
                }
                let held = view.held_tool();
                view.kit.hear(news);
                // Whatever own tool comes into the hand waits there from now on.
                if view.held_tool() != held {
                    view.hands.tool = view.held_tool().map(|p| p.item).or(view.hands.tool);
                }
                view.refit();
            }
            ServerMessage::GearSight { sight } => view.kit.see(sight),
            ServerMessage::Party { ready, why, open } => view.party = Some(Party { ready, why, open }),
            ServerMessage::Round { exits_open, ends, leaves, danger, chests, pocket } => {
                view.round = Some(RoundNews { exits_open, ends, leaves, danger, chests, pocket });
            }
            ServerMessage::EmptyChests { at } => view.empty_chests = at,
            ServerMessage::Fallen { list, up } => {
                for p in up {
                    view.fallen.remove(&(p.x, p.y, p.z));
                    view.felled.remove(&(p.x, p.y, p.z));
                    view.trunks.remove(&(p.x, p.y, p.z));
                }
                for f in list {
                    view.fallen.insert((f.at.x, f.at.y, f.at.z), f.turn);
                    view.felled.insert((f.at.x, f.at.y, f.at.z));
                    if f.lies {
                        view.trunks.insert((f.at.x, f.at.y, f.at.z));
                    } else {
                        view.trunks.remove(&(f.at.x, f.at.y, f.at.z));
                    }
                }
            }
            ServerMessage::Hour { hour } => view.hour = hour,
            ServerMessage::Tracks { list } => view.tracks = list.into_iter().map(|t| ((t.x, t.z), t.wear)).collect(),
            ServerMessage::Burnt { list } => {
                let now = self.moment().0;
                let before = std::mem::take(&mut view.burnt);
                let new = list.into_iter().map(|b| {
                    let ends = now + u64::from(b.left) * TICKS_PER_SECOND;
                    // told again each second: a flame doesn't jump by the time a message takes
                    let same = before.get(&(b.x, b.z)).filter(|e| e.abs_diff(ends) <= 2 * TICKS_PER_SECOND);
                    let old = before.get(&(b.x, b.z)).filter(|e| b.left == 0 && **e <= now);
                    ((b.x, b.z), *same.or(old).unwrap_or(&ends))
                });
                view.burnt = new.collect();
            }
            ServerMessage::WallStores { list } => view.wall_stores = list,
            ServerMessage::Hidden { cellars, wound } => {
                view.cellars = cellars.into_iter().collect();
                view.wound = wound.into_iter().collect();
            }
            ServerMessage::GroundSeen { veins, lodes, heard } => {
                view.ground = Some(KnownGround { veins: veins.into_iter().collect(), lodes, heard });
            }
            ServerMessage::Rod { seeks, until } => view.rod = OwnRod { seeks, until },
            ServerMessage::Spider { own } => view.spider = own,
            ServerMessage::Signs { seen, sold, makers } => {
                (view.signs, view.signs_sold) = (seen, sold);
                view.makers = makers.into_iter().collect();
            }
            ServerMessage::RaidReport { report } => view.raid_report = Some(report),
            ServerMessage::RaidSight { sight } => view.raid_sight = sight,
            ServerMessage::Waking { bed, beds } => view.waking = (bed, beds),
            ServerMessage::Deals { list } => view.deals = list,
            ServerMessage::Works { list } => view.works = list,
            ServerMessage::Doors { list } => list.into_iter().for_each(|(e, shut)| view.set_door(e, shut)),
            ServerMessage::Bodies { step, your_move, you, list } => {
                if self.phase != Phase::Playing {
                    return;
                }
                let motion = Motion { x: you.rest.0, y: you.rest.1, z: you.rest.2, up: you.up };
                if step.abs_diff(self.times.last()) > MOST_JUMP {
                    // Perhaps we slept for long. `Welcome` sets the clock anew.
                    return self.broken(view, Reason::Lost);
                }
                let places = list.iter().map(|b| b.pos).chain([you.pos]);
                if !motion.possible(view.land.scale()) || !places.into_iter().all(|p| view.in_the_world(p)) {
                    self.impossible(view);
                } else {
                    self.bodies(view, step, your_move, &you, list.0);
                }
            }
            ServerMessage::Doing { step, list } => {
                if step.saturating_sub(self.times.last()) > MOST_JUMP {
                    return self.impossible(view);
                }
                list.into_iter().for_each(|news| self.doings.heard(step, news, &view.content));
            }
            ServerMessage::Mounts { step, list, gone } => {
                gone.iter().for_each(|e| drop(self.vehicles.remove(e)));
                for what in list {
                    let (entity, place) = (what.place.entity, what.place);
                    let known = self.vehicles.entry(entity);
                    let known = known.or_insert_with(|| Known { what: what.clone(), seen: Seen::new() });
                    known.what = what;
                    known.seen.heard(step, place);
                }
            }
            ServerMessage::Carts { list, gone } => {
                gone.iter().for_each(|e| drop(self.carts.remove(e)));
                let now = self.times.shown_steps() / STEPS_PER_TICK as f64;
                for mut cart in list {
                    if let Some(old) = self.carts.remove(&cart.entity) {
                        keep_way(&mut cart, old, now);
                    }
                    self.carts.insert(cart.entity, cart);
                }
            }
            ServerMessage::TradeOffers { list } => {
                view.offers = list.into_iter().map(|o| (o.yard, o)).collect();
                view.learned += 1;
            }
            ServerMessage::Routes { list, gone } => {
                gone.iter().for_each(|e| drop(view.routes.remove(e)));
                view.routes.extend(list.into_iter().map(|r| (r.entity, r.stops)));
            }
            ServerMessage::OldMachines { searched, at, percent } => {
                view.searched = searched.into_iter().collect();
                view.searching = at.map(|at| (at, percent));
            }
            ServerMessage::Discoveries { clocks, places } => {
                view.clocks_seen = clocks.into_iter().collect();
                view.places_seen = places.into_iter().map(|(x, z, season)| ((x, z), season)).collect();
            }
            ServerMessage::Parcels { list, gone } => {
                gone.iter().for_each(|e| drop(view.parcels.remove(e)));
                for mut parcel in list {
                    // The engine looks these up in its tables.
                    parcel.items.retain(|&(item, n)| n > 0 && view.content.item(item).is_some());
                    if !view.in_the_world(parcel.pos) {
                        return self.impossible(view);
                    }
                    view.parcels.insert(parcel.entity, Parcel { pos: parcel.pos, items: parcel.items });
                }
                if view.parcels.len() > MOST_PARCELS {
                    self.impossible(view);
                }
            }
            ServerMessage::Outlines { list, gone } => {
                gone.iter().for_each(|e| drop(view.outlines.remove(e)));
                for o in list {
                    let known = ff_building::is_raised(&view.content, &o.kind);
                    if !known || !view.in_the_world(o.pos) {
                        return self.impossible(view);
                    }
                    let fitted = o.fitted.into_iter().filter(|(item, _)| view.content.item(*item).is_some()).collect();
                    let new = Outline { kind: o.kind, pos: o.pos, turn: o.turn.get(), fitted };
                    view.outlines.insert(o.entity, new);
                }
                if view.outlines.len() > MOST_OUTLINES {
                    self.impossible(view);
                }
            }
            ServerMessage::Overview { overview } => view.overview = Some(overview),
            ServerMessage::Skyline { list } => {
                let known =
                    |t: &ff_protocol::TallSeen| view.content.machine(t.machine).is_some() && view.in_the_world(t.pos);
                if !list.iter().all(known) {
                    return self.impossible(view);
                }
                view.skyline = list;
            }
            ServerMessage::Drifts { list } => {
                let known = |d: &ff_protocol::DriftSeen| {
                    view.content.item(d.item).is_some() && view.in_the_world(d.from) && view.in_the_world(d.to)
                };
                if !list.iter().all(known) {
                    return self.impossible(view);
                }
                let before = std::mem::take(&mut view.drifts);
                view.drifts = Drift::all(list, &before, &view.land);
            }
            ServerMessage::Dams { dams, wheels } => {
                view.dams = dams.into_iter().map(|d| (d.dam, d)).collect();
                view.wheels = wheels.into_iter().map(|w| (w.wheel, w)).collect();
            }
            ServerMessage::Sizes { step, list } => {
                if step.saturating_sub(self.times.last()) > MOST_JUMP {
                    return self.impossible(view);
                }
                let tick = step / STEPS_PER_TICK + 1;
                for news in list {
                    let was = view.sizes.get(&news.player).is_some_and(|s| s.small);
                    // A bite works after 0.8 s; growing shows at once.
                    let changed = match (news.changed, news.small) {
                        (false, _) => 0,
                        (true, true) => tick + TICKS_PER_SECOND * 4 / 5,
                        (true, false) => tick,
                    };
                    let before = if news.changed { was } else { news.small };
                    view.sizes.insert(news.player, Sized { small: news.small, before, changed });
                    if view.player == Some(news.player) {
                        view.walker.size = if news.small { BodySize::Small } else { BodySize::Tall };
                    }
                }
            }
            ServerMessage::Apprentices { list } => {
                let (tick, mut before) = (self.moment().0, std::mem::take(&mut view.apprentices));
                for a in list {
                    if !view.in_the_world(a.from) || !view.in_the_world(a.to) {
                        return self.impossible(view);
                    }
                    let shown = view.shown_apprentice(before.remove(&a.stand), a, tick);
                    view.apprentices.insert(a.stand, shown);
                }
            }
            ServerMessage::Noises { list } => view.noises = list,
            ServerMessage::Game { step, list } => {
                // It doesn't wait for the others and can be here before `Welcome`.
                if self.phase != Phase::Playing || step.abs_diff(self.times.last()) > MOST_JUMP {
                    return;
                }
                self.game_told = self.game_told.max(step);
                for a in list {
                    let known = self.game.entry(a.id).or_insert([(step, a); 2]);
                    if step > known[1].0 {
                        *known = [known[1], (step, a)];
                    }
                }
            }
            ServerMessage::Rides { step, list } => {
                for place in list {
                    if let Some(known) = self.vehicles.get_mut(&place.entity) {
                        known.seen.heard(step, place);
                    }
                }
            }
            ServerMessage::SiteSnapshot { site, tick, part, parts, bytes } => {
                if site.0 >= view.land.sites() {
                    return self.impossible(view);
                }
                self.sent_sites.insert(site);
                let mirror = self.mirrors.entry(site).or_insert_with(|| Mirror::new(site));
                let good = mirror.part(&view.content, tick, part, parts, bytes);
                self.check(site, good);
            }
            ServerMessage::SiteChanges { site, list } => {
                let good = self.mirrors.get_mut(&site).map_or(Ok(()), |m| m.changes(list));
                self.check(site, good);
            }
            ServerMessage::SiteHash { site, tick, hash } => {
                if tick.saturating_mul(STEPS_PER_TICK).saturating_sub(self.times.last()) > MOST_JUMP {
                    return self.impossible(view);
                }
                let mirror = self.mirrors.get_mut(&site);
                let good = mirror.map_or(Ok(()), |m| m.hash(&view.content, tick, hash));
                self.check(site, good);
            }
            ServerMessage::SiteLeft { site } => {
                self.mirrors.remove(&site);
            }
            ServerMessage::Pong { .. } => {}
            ServerMessage::Abroad { address, ticket } => match address.parse() {
                Ok(address) => self.next_world = Some((address, Token(ticket))),
                Err(_) => self.impossible(view),
            },
            ServerMessage::Bye { end: End::Crossing {}, again: true, .. } => self.crossing = true,
            // Turned away over there: that doesn't end the game, we go home.
            ServerMessage::Bye { again: false, .. } if self.away_from.is_some() => self.crossing = true,
            ServerMessage::Bye { reason, again: false, end } => view.end(end, reason),
            ServerMessage::World { name, teams, private } => {
                self.answered = true;
                (view.world, view.private) = (Some((name, teams)), private);
            }
            ServerMessage::Bye { again: true, end: End::WorldFull {} | End::Other {}, .. } => {
                self.wait_us = TURNED_AWAY_US;
            }
            ServerMessage::Bye { again: true, .. } => {}
        }
    }

    fn impossible(&mut self, view: &mut View) {
        view.end(End::Other {}, "the server sent something impossible".into());
    }

    /// Another world: nothing of the one before holds here. What was wished there and not
    /// answered is not known, and is never sent again.
    fn cross(&mut self, view: &mut View) {
        for wish in self.wishes.drain(..) {
            view.notes.push(Note::NotKnown { number: wish.ticket });
        }
        let built: Vec<EntityId> = view.building.all().map(|(e, _)| e).collect();
        built.into_iter().for_each(|e| view.hide(e));
        self.mirrors.clear();
        self.times = Times::default();
        view.leave_world();
    }

    /// Everything that was not answered is sent again. What the server had carried out
    /// before the line broke keeps its number and is only answered again. But when another
    /// program of this player gave commands meanwhile, the numbers are that one's.
    fn come_in(&mut self, view: &mut View, step: u64, done: u32, same_run: bool) {
        self.phase = Phase::Playing;
        self.bag_came = false;
        self.hears_told = None;
        // The other one has not used our numbers if the first is still free.
        if !same_run && self.wishes.front().is_some_and(|w| w.number.is_some_and(|n| n <= done)) {
            // Those with a number are always the first ones.
            while let Some(w) = self.wishes.pop_front_if(|w| w.number.is_some()) {
                view.notes.push(Note::NotKnown { number: w.ticket });
            }
        }
        // Later ones were not carried out. Usually they get the same numbers once more.
        self.wishes.iter_mut().filter(|w| w.number > Some(done)).for_each(|w| w.number = None);
        self.last_number = done;
        // Movements are counted from 1 again, and those of before are over.
        self.wishes.iter_mut().for_each(|w| (w.sent, w.after) = (false, 0));
        self.next_move = 1;
        self.held = Input::default();
        self.ahead.clear();
        self.then = None;
        self.fights.forget();
        (view.health, view.walker.limp) = (Health::default(), Limp::default());
        view.needs = (100, 100);
        view.gear = <_>::default();
        view.pieces.clear();
        view.kit = <_>::default();
        self.fights.tune(<_>::default());
        // The server broke it off, and its word was lost with the line.
        (view.treating, view.nursing) = (None, None);
        (view.party, view.round) = (None, None);
        view.empty_chests.clear();
        view.stand_again();
        view.wall_stores.clear();
        view.forget_hidden();
        (view.raid_report, view.raid_sight) = (None, None);
        (view.waking, view.fell_by) = Default::default();
        (view.ground, view.rod) = Default::default();
        // The server sends these only when they differ from nothing.
        view.deals.clear();
        view.skyline.clear();
        self.times.start(step);
        self.heard_us = self.now_us;
        self.lost_abroad_us = None;
        self.others.clear();
        self.doings.clear();
        self.vehicles.clear();
        self.carts.clear();
        self.game.clear();
        self.game_told = 0;
        view.routes.clear();
        view.mates.clear();
        view.talk.points.clear();
        view.talk.alarms.clear();
        view.offers.clear();
        view.parcels.clear();
        view.outlines.clear();
        view.drifts.clear();
        view.overview = None;
        view.dams.clear();
        view.wheels.clear();
        view.apprentices.clear();
        view.noises.clear();
        view.finds.clear();
        view.searched.clear();
        view.searching = None;
        view.clocks_seen.clear();
        view.places_seen.clear();
        view.calls.clear();
        self.asked.clear();
        self.sent_sites.clear();
        self.old = view.building.all().map(|(e, _)| e).collect();
    }

    fn answer(&mut self, view: &mut View, a: Answered) {
        let Some(at) = self.wishes.iter().position(|w| w.number == Some(a.number)) else { return };
        let Some(Wish { ticket: number, .. }) = self.wishes.remove(at) else { return };
        view.notes.push(match a.answer {
            Answer::Done {} => Note::Done { number },
            Answer::Refused { why } => Note::Refused { number, why },
            Answer::Forgotten {} => Note::NotKnown { number },
        });
    }

    fn placed(&mut self, view: &mut View, p: Placed) {
        let shape = match p.shape {
            ff_protocol::Shape::Block { kind, pos, turn } => Shape::Block { kind, pos, turn },
            ff_protocol::Shape::Line { kind, from, to, points } => Shape::Line { kind, from, to, points },
        };
        self.old.remove(&p.entity);
        // Nothing built ever changes. But a server that went back to an older save gives
        // the same ids once more.
        let built = Built { team: p.team, site: p.site, shape };
        if view.building.get(p.entity) != Some(&built) {
            view.show(p.entity, built);
        }
    }

    /// A copy that differs is a bug in the game. It is repaired by a new snapshot.
    fn check(&mut self, site: SiteId, good: Result<(), crate::mirror::Differs>) {
        if good.is_ok() || self.asked.get(&site).is_some_and(|at| self.now_us < at + ASK_AGAIN_US) {
            return;
        }
        self.differences += 1;
        self.asked.insert(site, self.now_us);
        self.put(&ClientMessage::RequestSite { site });
    }

    fn bodies(&mut self, view: &mut View, step: u64, your_move: u32, you: &OwnBody, list: Vec<Body>) {
        // with a sword in the hand it is the fight that says where we are
        self.heard_us = self.now_us;
        if step.saturating_sub(self.times.last()) > GAP_STEPS {
            self.all_stay = step.saturating_add(GAP_STEPS);
        }
        let news = self.times.heard(step);
        self.fights.quiet(self.times.last());
        if news && !self.fights.is_armed() {
            self.correct(view, your_move, you);
        }
        for body in list {
            self.others.entry(body.player).or_insert_with(Seen::new).heard(step, body);
        }
    }

    /// The server's word on where we are. Usually that is where we thought we were then.
    fn correct(&mut self, view: &mut View, your_move: u32, you: &OwnBody) {
        let motion = Motion { x: you.rest.0, y: you.rest.1, z: you.rest.2, up: you.up };
        let ride = you.ride.map(|r| {
            let (x, y, z) = r.rest;
            (r.entity, Gait { heading: r.heading, speed: r.speed, x, y, z, up: r.up })
        });
        let ride = ride.filter(|(_, gait)| gait.possible(view.land.scale()));
        let then = self.seen_until(your_move).map(|a| (a.pos, a.motion, a.ride));
        let crawls = you.crawls.then(|| view.spider_pace());
        if then == Some((you.pos, motion, ride)) && crawls == view.walker.crawls {
            return;
        }
        // Walk again from there what the server hasn't seen yet.
        let mut again = Walker::at(you.pos);
        (again.motion, again.crawls, again.size) = (motion, crawls, view.walker.size);
        (again.knack, again.limp) = (view.walker.knack, view.walker.limp);
        again.riding = you.ride.zip(ride).map(|(r, (entity, gait))| {
            let pace = self.vehicles.get(&entity).map_or(100, |v| v.what.traits.0);
            let mut limits = self.rules.limits(&view.content, r.kind).paced(pace);
            // With an empty bunker the server's wagon goes nowhere, so ours doesn't either.
            let carried = self.vehicles.get(&entity).and_then(|v| v.what.luggage.as_deref());
            if carried.is_some_and(|c| ff_animals::cold(&view.content, r.kind, c)) {
                limits = limits.cold();
            }
            let seat = ff_animals::carts::is_cart(&view.content, r.kind).then_some(r.rest.0);
            Riding { entity, gait, limits, seat }
        });
        for a in &mut self.ahead {
            again.input = on_foot(&a.input);
            again.step(view.cleared(), &view.building);
            (a.pos, a.motion, a.ride) = (again.pos, again.motion, again.riding.map(|r| (r.entity, r.gait)));
        }
        view.walker.correct(&again);
    }

    /// What we thought after the last step that the server knows of.
    fn seen_until(&mut self, your_move: u32) -> Option<&Ahead> {
        while let Some(a) = self.ahead.pop_front_if(|a| a.input.number() <= your_move) {
            self.then = Some(a);
        }
        self.then.as_ref().filter(|a| a.input.number() == your_move)
    }

    /// The server's word on the own fighter. As with the body, it usually is what we thought.
    fn fighter(&mut self, view: &mut View, your_move: u32, you: Option<OwnFighter>) {
        let part = f64::from(view.walker.part()) / 1000.0;
        let (feet, blade) = (view.walker.feet(), self.fights.drawn(part));
        let then = self.seen_until(your_move).and_then(|a| a.fighter);
        self.words.0 += 1;
        if !self.fights.correct(you, then) {
            return;
        }
        self.words.1 += 1;
        let mut again = Walker::default();
        (again.knack, again.limp) = (view.walker.knack, view.walker.limp);
        for a in &mut self.ahead {
            let swing = with_sword(&a.input);
            self.fights.step(&mut again, (view.cleared(), &view.building), &swing, None);
            (a.pos, a.motion, a.ride, a.fighter) = (again.pos, again.motion, None, self.fights.own().copied());
        }
        if self.ahead.is_empty() {
            (again.before, again.pos) = self.fights.stands().unwrap_or((view.walker.before, view.walker.pos));
        }
        view.walker.correct_from(feet, &again);
        self.fights.glide(blade, part);
    }

    /// The next step of the own body, on foot or with a sword in the hand.
    fn stride(&mut self, view: &mut View) -> Stride {
        let number = self.next_move;
        let (seen, pressed) = (self.times.shown_steps() as u64, std::mem::take(&mut view.pressed));
        let swing = view.swing.map(|s| Swing { number, seen, buttons: s.buttons | pressed, ..s });
        let lies = view.lies();
        let silent = self.is_silent();
        let me = view.player;
        let View { walker, land, felled, building, look_up, .. } = view;
        let land = Cleared { map: land, felled };
        if self.fights.is_armed() {
            let swing = swing.unwrap_or_else(|| {
                let Input { right, forward, turn, .. } = walker.input;
                // a drawn bow goes down instead of shooting when the keys do something else
                let buttons = if self.fights.holds_ready() { ff_combat::BRACE } else { 0 };
                Swing { number, seen, right, forward, turn, buttons, ..at_rest() }
            });
            let swing = if silent { Swing { right: 0, forward: 0, ..swing } } else { swing };
            self.held = walker.input;
            walker.input.jump = false;
            self.fights.step(walker, (land, building), &swing, me);
            return Stride::Fight(swing);
        }
        let wanted = walker.input;
        if lies || silent {
            // whoever lies there goes nowhere, on the server neither
            walker.input = Input { turn: wanted.turn, ..Input::default() };
        }
        let used = walker.step(land, building);
        if lies || silent {
            walker.input = Input { jump: false, ..wanted };
        }
        self.held = used;
        let Input { right, forward, turn, jump, sprint, crouch } = used;
        swing.filter(|_| !lies).map_or(
            Stride::Walk(Move { number, right, forward, turn, jump, sprint, crouch, look_up: *look_up }),
            Stride::Fight,
        )
    }

    fn walk(&mut self, view: &mut View, microseconds: u64) {
        let steps = view.walker.steps(microseconds);
        self.fights.pass(microseconds);
        if self.phase != Phase::Playing || self.line.is_none() || !self.times.started() {
            // Nobody walks on without the server.
            view.walker.before = view.walker.pos;
            return;
        }
        for _ in 0..steps {
            let input = self.stride(view);
            self.next_move += 1;
            let walker = &view.walker;
            let ride = walker.riding.map(|r| (r.entity, r.gait));
            let fighter = self.fights.own().copied();
            self.ahead.push_back(Ahead { input, pos: walker.pos, motion: walker.motion, ride, fighter });
            if self.ahead.len() > MOST_MOVES {
                self.ahead.pop_front();
            }
        }
        if steps > 0 {
            let first = self.ahead.len().saturating_sub(LAST_MOVES);
            // the last ones may be of both kinds, each number in one of the two messages
            let (mut moves, mut swings) = (vec![], vec![]);
            for a in self.ahead.iter().skip(first) {
                match a.input {
                    Stride::Walk(m) => moves.push(m),
                    Stride::Fight(s) => swings.push(s),
                }
            }
            if !moves.is_empty() {
                self.put(&ClientMessage::Moves { list: moves });
            }
            if !swings.is_empty() {
                self.put(&ClientMessage::Swings { list: swings });
            }
        }
    }

    fn send_wishes(&mut self) {
        let oldest = self.wishes.front().and_then(|w| w.number).unwrap_or(self.last_number + 1);
        let mut list = Vec::new();
        for wish in self.wishes.iter_mut().filter(|w| !w.sent) {
            let number = match wish.number {
                Some(number) => number,
                None if self.last_number + 1 >= oldest + MOST_UNDER_WAY => break,
                None => {
                    self.last_number += 1;
                    self.last_number
                }
            };
            (wish.number, wish.sent) = (Some(number), true);
            list.push(Numbered { number, after: wish.after, command: wish.command.clone() });
        }
        for message in ClientMessage::commands(list) {
            self.put(&message);
        }
    }

    /// Brings everything to the moment that is drawn.
    fn show(&mut self, view: &mut View, microseconds: u64) {
        let now = self.times.shown_steps();
        let mut wrong = Vec::new();
        for (site, mirror) in &mut self.mirrors {
            if mirror.show(&view.content, now as u64 / STEPS_PER_TICK).is_err() {
                wrong.push(*site);
            }
        }
        wrong.into_iter().for_each(|site| self.check(site, Err(crate::mirror::Differs)));

        // Whoever hasn't been heard of for a while is out of sight.
        let last = self.times.last();
        let all_stay = last < self.all_stay;
        let there = |at: u64| all_stay || at.saturating_add(GONE_AFTER_STEPS) > last;
        self.others.retain(|_, o| o.places.back().is_some_and(|(at, _)| there(*at)));
        let (me, others) = (view.player, &self.others);
        let there = |player| me == Some(player) || others.contains_key(&player);
        let since = if all_stay { 0 } else { last.saturating_sub(GONE_AFTER_STEPS) };
        self.doings.keep(since, there);
        if let Some(me) = me {
            view.does = self.doings.show(me, now);
        }
        view.others.clear();
        view.spiders.clear();
        let steers = view.walker.crawls.is_some();
        for seen in self.others.values_mut() {
            let Some(d) = seen.show(now, microseconds) else { continue };
            // The own body stands apart from the eyes only while a spider is steered.
            if me == Some(d.is.player) && !steers {
                continue;
            }
            // The guards of an expedition have the numbers from the highest bit on.
            let spider = (ff_api::SPIDERS..1 << 31).contains(&d.is.player.0);
            let list = if spider { &mut view.spiders } else { &mut view.others };
            list.push(Other {
                player: d.is.player,
                team: d.is.team,
                feet: d.feet,
                turn: d.turn,
                moving: d.is.moving,
                look_up: d.look_up,
                does: self.doings.show(d.is.player, now),
            });
        }
        let me = view.player.map(|p| (p, view.team));
        self.fights.show(now, me, &view.walker, &mut view.swords);
        view.armed = self.fights.is_armed();
        view.carts = self.carts.values().map(|c| drive(c, now / STEPS_PER_TICK as f64, &view.land)).collect();
        let told = self.game_told;
        self.game.retain(|_, [_, last]| still_there(last.0, told, now));
        view.animals = self.game.values().map(|[from, to]| animal(from, to, now)).collect();
        // A barge floats on the water, and a train crosses it on trestles.
        for c in &mut view.carts {
            use ff_content::TransportKind::{Boat, Rail};
            if view.content.transport(c.kind).is_some_and(|t| matches!(t.kind, Boat | Rail)) {
                if let Some(water) = view.land.land().water(c.feet[0] as i32, c.feet[2] as i32) {
                    c.feet[1] = c.feet[1].max(f64::from(water));
                }
            }
        }
        view.seat_others();
        view.vehicles.clear();
        for Known { what, seen } in self.vehicles.values_mut() {
            let Some(d) = seen.show(now, microseconds) else { continue };
            let luggage = what.luggage.iter().flatten().map(|&(item, amount)| Stack { item, amount });
            view.add_vehicle(Vehicle {
                entity: d.is.entity,
                kind: what.kind,
                team: what.team,
                feet: d.feet,
                pos: d.is.pos,
                heading: d.turn,
                speed: d.is.speed.into(),
                rider: d.is.rider,
                rider_away: d.is.rider_away,
                health_pct: d.is.health_pct,
                down: d.is.down,
                traits: {
                    let (pace, hardy, load) = what.traits;
                    ff_animals::Traits { pace, hardy, load }
                },
                young: what.young,
                hound: what.hound,
                luggage: what.luggage.is_some().then(|| luggage.collect()),
            });
        }
    }
}

/// So long an animal of which nothing more is heard is still shown.
const GAME_KEPT_STEPS: f64 = 30.0;

/// Whether an animal is drawn: who isn't in the newest list goes when the picture gets there, and
/// without any news everything goes after a while.
fn still_there(last: u64, told: u64, now: f64) -> bool {
    now <= last as f64 + GAME_KEPT_STEPS && (last >= told || now < told as f64)
}

/// Where an animal is drawn at `now`, between the last two things heard of it.
fn animal(from: &(u64, GameSeen), to: &(u64, GameSeen), now: f64) -> Animal {
    let span = to.0.saturating_sub(from.0);
    let part = if span == 0 || span > 30 { 1.0 } else { ((now - from.0 as f64) / span as f64).clamp(0.0, 1.0) };
    let at = |a: i32, b: i32| f64::from(a) + (f64::from(b) - f64::from(a)) * part;
    let (a, b) = (from.1.pos, to.1.pos);
    let feet = [at(a.x, b.x), at(a.y, b.y), at(a.z, b.z)];
    Animal { id: to.1.id, kind: to.1.kind, feet, heading: to.1.heading, fleeing: to.1.fleeing }
}

/// A step of somebody without a sword in the hand.
fn on_foot(stride: &Stride) -> Input {
    match *stride {
        Stride::Walk(Move { right, forward, turn, jump, sprint, crouch, .. }) => {
            Input { right, forward, turn, jump, sprint, crouch }
        }
        Stride::Fight(Swing { right, forward, turn, .. }) => Input { right, forward, turn, ..Input::default() },
    }
}

/// A step of somebody who has one, also if they didn't know it yet.
fn with_sword(stride: &Stride) -> Swing {
    match *stride {
        Stride::Walk(Move { number, right, forward, turn, .. }) => Swing { number, right, forward, turn, ..at_rest() },
        Stride::Fight(swing) => swing,
    }
}

/// News is ahead of what is drawn. Until the drawing gets there, the old way counts, with
/// one point before it to know which way the cart looks.
fn keep_way(new: &mut CartSeen, old: CartSeen, now: f64) {
    let begins = new.way.first().map_or(0, |w| w.0);
    let mut way: Vec<_> = old.way.into_iter().filter(|(at, _)| *at < begins).collect();
    let past = way.iter().take_while(|(at, _)| *at as f64 <= now).count();
    way.drain(..past.saturating_sub(2));
    way.append(&mut new.way);
    new.way = way;
}

/// A cart at a moment, in ticks: on the straight line between two points of its way.
/// The land at this scale, and what is worked out from it.
fn at_scale(view: &View, land: Arc<Map>, scale: i32) -> Result<(Arc<Map>, Fights, Rules), ff_base::Bad> {
    let land = match land.scale() == scale {
        true => land,
        false => Arc::new(land.at_scale(&view.content, scale)?),
    };
    let bad = |_| ff_base::Bad::Value;
    let fights = Fights::new(&view.content, scale).map_err(bad)?;
    let rules = Rules::new(&view.content, scale).map_err(bad)?;
    Ok((land, fights, rules))
}

fn drive(seen: &CartSeen, now: f64, land: &ff_terrain::Map) -> Cart {
    let next = seen.way.iter().position(|(at, _)| *at as f64 > now);
    let last = seen.way.len().saturating_sub(1);
    let start = seen.way.first().map_or(Pos::default(), |w| w.1);
    let (from, to) = match next {
        Some(0) => (seen.way.first(), seen.way.get(1)),
        Some(n) => (seen.way.get(n - 1), seen.way.get(n)),
        None => (seen.way.get(last.saturating_sub(1)), seen.way.get(last)),
    };
    let ((from, a), (to, b)) = (from.copied().unwrap_or((0, start)), to.copied().unwrap_or((0, start)));
    let ticks = to.saturating_sub(from) as f64;
    let part = if ticks > 0.0 { ((now - from as f64) / ticks).clamp(0.0, 1.0) } else { 1.0 };
    let (dx, dz) = (f64::from(b.x) - f64::from(a.x), f64::from(b.z) - f64::from(a.z));
    let (x, z) = (f64::from(a.x) + dx * part, f64::from(a.z) + dz * part);
    // Standing, it looks the way it came.
    let points = &seen.way[..next.unwrap_or(seen.way.len())];
    let came = points.windows(2).rev().map(|w| (w[0].1, w[1].1)).find(|(a, b)| (a.x, a.z) != (b.x, b.z));
    let (a, b) = if dx == 0.0 && dz == 0.0 { came.unwrap_or((a, b)) } else { (a, b) };
    let (lx, lz) = (f64::from(b.x) - f64::from(a.x), f64::from(b.z) - f64::from(a.z));
    let drives = part > 0.0 && part < 1.0;
    Cart {
        entity: seen.entity,
        kind: seen.kind,
        team: seen.team,
        feet: [x, f64::from(land.height(x as i32, z as i32)), z],
        heading: (lx.atan2(lz) / std::f64::consts::TAU * 65536.0) as i32 as u16,
        speed: if drives { dx.hypot(dz) / ticks * TICKS_PER_SECOND as f64 } else { 0.0 },
        waits: seen.waits,
        trip: seen.trip.clone(),
    }
}

/// Something at a moment between two known places.
fn between<T: Moves + Copy>(places: &VecDeque<(u64, T)>, now: f64) -> Option<Drawn<T>> {
    let (from, a) = places.front()?;
    let (to, b) = places.get(1).unwrap_or(&places[0]);
    let part = if to > from { ((now - *from as f64) / (to - from) as f64).clamp(0.0, 1.0) } else { 0.0 };
    let ((from, turn), (to, last)) = (a.at(), b.at());
    let mix = |a: i32, b: i32| f64::from(a) + (f64::from(b) - f64::from(a)) * part;
    // The short way round.
    let look_up = mix(a.look_up().into(), b.look_up().into()) as f32 * f32::from(LOOK_UP_DEGREES);
    let turned = f64::from(last.wrapping_sub(turn) as i16) * part;
    Some(Drawn {
        feet: [mix(from.x, to.x), mix(from.y, to.y), mix(from.z, to.z)],
        turn: turn.wrapping_add(turned as i16 as u16),
        look_up,
        is: if part < 0.5 { *a } else { *b },
    })
}
/// What of the news is an alarm at a thing.
fn alarm(event: &ff_api::Event) -> Option<(AlarmKind, EntityId)> {
    use ff_api::Event::{AlarmRang, PartStolen, WallAttacked, WallBroken};
    Some(match *event {
        WallAttacked { structure } => (AlarmKind::Wall, structure),
        WallBroken { structure } => (AlarmKind::Breach, structure),
        AlarmRang { tool, .. } => (AlarmKind::Rang, tool),
        PartStolen { machine, .. } => (AlarmKind::Stolen, machine),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_animal_goes_with_the_first_list_without_it() {
        assert!(still_there(100, 100, 120.0));
        assert!(still_there(100, 106, 105.9), "the picture is not there yet");
        assert!(!still_there(100, 106, 106.0));
        assert!(!still_there(100, 100, 131.0), "no news at all");
    }
}
