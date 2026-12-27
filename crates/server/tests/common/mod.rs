//! A server and players in one thread: every call of `frame` lets one step pass for all.
//!
//! `Stage::new` connects through the real network. Its threads run in real time, so there a
//! step takes `pace`, and on a busy machine the game and the line drift apart.
//! `Stage::clocked` (in `clocked.rs`, which a test program takes in by itself) connects
//! through lines that keep the game's clock: every run is the same. Whoever measures time or
//! way takes this one.
#![allow(dead_code)] // each test program uses only a part

use ff_api::*;
use ff_base::{Pos, StateHash, STEPS_PER_SECOND};
use ff_client_core::{Client, Note, State, Vehicle};
use ff_content::*;
use ff_server::{Options, Server};
use ff_terrain::Map;
use std::cell::Cell;
use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const STEP_US: u64 = 16_667;
/// For tests on a line without delay: four times as fast as real time.
pub const FAST: Duration = Duration::from_micros(4_000);
pub const REAL: Duration = Duration::from_micros(STEP_US);

/// The real content, but everything is unlocked, and hands make a stack of anything solid
/// out of nothing in one tick, by the recipe `~item`. Machines run without power.
pub fn easy_content() -> Content {
    let mut c = ff_client_core::content().unwrap();
    // Only the tests of raising raise by hand.
    c.balance.insert("raise_by_hand".into(), 0);
    c.balance.insert("tools_needed".into(), 0);
    // Making weapons has tests of its own.
    c.balance.insert("fight_weapons_are_made".into(), 0);
    // Benches have their own test.
    c.balance.insert("craft_at_bench".into(), 0);
    let first = c.recipes.len();
    let solid = c.items.iter().enumerate().filter(|(_, i)| i.form == Form::Solid);
    let free = solid.map(|(n, i)| Recipe {
        id: format!("~{}", i.id),
        stage: i.stage,
        machines: vec![],
        inputs: vec![],
        outputs: vec![(ItemId(n as u16), i.stack)],
        ticks: 1,
        by_hand: true,
        hand_at: None,
        region: None,
        from_mm: None,
        power_w: None,
    });
    let free: Vec<Recipe> = free.collect();
    c.recipes.extend(free);
    let all: Vec<RecipeId> = (first..c.recipes.len()).map(|n| RecipeId(n as u16)).collect();
    c.machines.iter_mut().for_each(|m| m.power_w = 0);
    for u in &mut c.unlocks {
        u.how = How::Start;
        u.recipes.extend(&all);
    }
    c
}

/// Any number of teams, and everybody may join each. `doors.rs` tests the closed ones.
pub fn open() -> Options {
    Options { open_teams: true, clock: time_of_day, ..Options::default() }
}

/// It is half an hour before a full hour when a stage with a day of its own begins.
pub const CLOCKED_FROM: Duration = Duration::from_secs(500_000 * 3600 - 1800);

thread_local! {
    /// The time of day of the stage in this thread, if it has a day of its own (`Stage::with_its_own_day`).
    pub static CLOCKED: Cell<Option<Duration>> = const { Cell::new(None) };
}

pub fn time_of_day() -> Duration {
    CLOCKED.get().unwrap_or_else(|| (Options::default().clock)())
}

/// An empty folder that goes away with the test.
pub struct Folder(pub PathBuf);

impl Folder {
    /// How much is in it.
    pub fn bytes(&self) -> u64 {
        let files = std::fs::read_dir(&self.0).unwrap().filter_map(|f| f.ok()?.metadata().ok());
        files.filter(|m| m.is_file()).map(|m| m.len()).sum()
    }

    pub fn new(name: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub struct Player {
    pub client: Client,
    pub notes: Vec<Note>,
}

impl Player {
    pub fn item(&self, id: &str) -> ItemId {
        self.client.content().find_item(id).unwrap_or_else(|| panic!("{id}"))
    }
    pub fn has(&self, id: &str) -> u32 {
        self.client.bag().get(&self.item(id)).copied().unwrap_or(0)
    }
    pub fn conjuring(&self, id: &str) -> PlayerCommand {
        let recipe = self.client.content().find_recipe(&format!("~{id}")).unwrap();
        PlayerCommand::CraftByHand { recipe, times: 1 }
    }
    /// Something of 3 m or less on the ground, seen from the place where the team starts.
    pub fn placing(&self, id: &str, x: i32, z: i32) -> PlayerCommand {
        let c = self.client.content();
        let structure =
            || c.structures.iter().position(|s| s.id == id).map(|n| ff_content::StructureId(n as u16)).unwrap();
        let (kind, size) = match c.find_machine(id) {
            Some(id) => (BuildKind::Machine { id }, c.machine(id).unwrap().size),
            None => (BuildKind::Structure { id: structure() }, c.structure(structure()).unwrap().size),
        };
        let space = Box3::standing(Pos::new(x, 0, z), size, 0);
        let (xs, zs) = ([space.low.x, x, space.high.x], [space.low.z, z, space.high.z]);
        let land = self.client.land();
        let y = xs.iter().flat_map(|x| zs.map(|z| land.height(*x, z))).max().unwrap();
        PlayerCommand::Place { kind, pos: Pos::new(x, y, z), turn: QuarterTurn::default() }
    }
    pub fn belt(&self, from: EntityId, to: EntityId) -> PlayerCommand {
        let kind = self.client.content().find_transport("belt_1").unwrap();
        let (from, to) = (PortRef { entity: from, port: 1 }, PortRef { entity: to, port: 0 });
        PlayerCommand::PlaceLine { kind, from, to, via: vec![] }
    }
    pub fn put(&self, entity: EntityId, id: &str, amount: u32) -> PlayerCommand {
        PlayerCommand::Put { entity, item: self.item(id), amount }
    }
    pub fn inside(&self, entity: EntityId, id: &str) -> u32 {
        let (item, view) = (self.item(id), self.client.machine(entity));
        view.map_or(0, |v| v.inside.iter().filter(|s| s.item == item).map(|s| s.amount).sum())
    }
    pub fn answer(&self, ticket: u32) -> Option<Result<(), Refusal>> {
        self.notes.iter().find_map(|n| match n {
            Note::Done { number } if *number == ticket => Some(Ok(())),
            Note::Refused { number, why } if *number == ticket => Some(Err(why.clone())),
            _ => None,
        })
    }
}

pub fn walk(right: i8, forward: i8) -> PlayerCommand {
    let (right, forward) = (Axis::new(right), Axis::new(forward));
    PlayerCommand::Move { right, forward, turn: 0, jump: false, sprint: true }
}

/// Lines that keep the game's clock. This file does not know which, because other crates
/// take it in too.
pub trait Lines {
    /// The address of a new line without loss to the server.
    fn open(&mut self, server: SocketAddr) -> SocketAddr;
    fn pass(&mut self, microseconds: u64);
}

pub struct Stage {
    pub server: Option<Server>,
    pub players: Vec<Player>,
    pub folder: Folder,
    pub content: Arc<Content>,
    pub map: Arc<Map>,
    pub pace: Duration,
    next: Instant,
    /// On the game's clock: the lines of those who come without a bad one.
    pub near: Option<Box<dyn Lines>>,
    /// What the sites really were, tick by tick.
    truth: BTreeMap<(SiteId, u64), StateHash>,
}

impl Stage {
    pub fn new(name: &str, pace: Duration) -> Self {
        Self::with(name, pace, easy_content())
    }

    pub fn with(name: &str, pace: Duration, content: Content) -> Self {
        let map = Map::test_map(&content);
        Self::on(name, pace, content, map)
    }

    /// On a land of its own.
    pub fn on(name: &str, pace: Duration, content: Content, map: Map) -> Self {
        CLOCKED.set(None);
        let content = Arc::new(content);
        let map = Arc::new(map);
        let mut new = Self {
            server: None,
            players: vec![],
            folder: Folder::new(name),
            content,
            map,
            pace,
            next: Instant::now(),
            near: None,
            truth: BTreeMap::new(),
        };
        new.start(Options { new: Some(7), ..open() });
        new
    }

    pub fn start(&mut self, options: Options) {
        self.server = Some(Server::open(&self.folder.0, self.content.clone(), self.map.clone(), options).unwrap());
    }

    pub fn server(&self) -> &Server {
        self.server.as_ref().unwrap()
    }

    pub fn client(&self, address: &str, name: &str, team: u16) -> Client {
        let token = format!("the token of {name}, long enough");
        Client::connect(self.content.clone(), self.map.clone(), address, name, TeamId(team), &token).unwrap()
    }

    /// Where one more comes in without a bad line.
    pub fn invitation(&mut self) -> String {
        let direct = self.server().invitation();
        let at = self.server().address();
        let Some(near) = &mut self.near else { return direct };
        let line = near.open(at);
        let secret = direct.split_once('#').unwrap().1;
        format!("{line}#{secret}")
    }

    /// Lets a player in, and gives the number in `players`.
    pub fn join(&mut self, name: &str, team: u16) -> usize {
        let address = self.invitation();
        self.join_at(&address, name, team)
    }

    pub fn join_at(&mut self, address: &str, name: &str, team: u16) -> usize {
        let client = self.client(address, name, team);
        self.players.push(Player { client, notes: vec![] });
        let n = self.players.len() - 1;
        self.until(30, "joining", |s| *s.players[n].client.state() == State::Playing);
        // The bag is the last to arrive.
        self.until(30, "a bag", |s| !s.players[n].client.slots().is_empty());
        n
    }

    /// One step for everybody.
    pub fn frame(&mut self) {
        if let Some(server) = &mut self.server {
            // In real time as the program does it: a slow disk must not hold up the bodies. On the game's clock
            // everything of a step leaves in it.
            if self.near.is_none() { server.step_ahead() } else { server.step() }.unwrap();
            // The players hear of nothing that is not on disk yet, and the server may run 2 seconds ahead of it. Here
            // it is never more than a tenth, or tests would see a slow disk and not the game.
            if server.game().world.step().is_multiple_of(6) {
                while !server.rest(Duration::from_secs(1)).unwrap() {}
            }
            let world = &server.game().world;
            if world.step().is_multiple_of(ff_base::STEPS_PER_TICK) {
                for site in (0..self.map.sites()).map(SiteId) {
                    let mut bytes = Vec::new();
                    world.factory().write_site(site, &mut bytes);
                    self.truth.insert((site, world.tick()), StateHash::of(&bytes));
                }
            }
        }
        for p in &mut self.players {
            p.client.update(STEP_US);
            p.notes.extend(p.client.notes());
        }
        self.wait();
    }

    /// Until the next step is due.
    pub fn wait(&mut self) {
        if let Some(lines) = &mut self.near {
            CLOCKED.set(CLOCKED.get().map(|now| now + Duration::from_micros(STEP_US)));
            return lines.pass(STEP_US);
        }
        self.next = (self.next + self.pace).max(Instant::now() - Duration::from_millis(50));
        if let Some(server) = &mut self.server {
            server.rest(self.next.saturating_duration_since(Instant::now())).unwrap();
        }
        std::thread::sleep(self.next.saturating_duration_since(Instant::now()));
    }

    pub fn run(&mut self, steps: u64) {
        (0..steps).for_each(|_| self.frame());
    }

    /// Runs until it is so. Fails after so many seconds in the game.
    #[track_caller]
    pub fn until(&mut self, seconds: u64, what: &str, mut so: impl FnMut(&Self) -> bool) {
        for _ in 0..seconds * STEPS_PER_SECOND {
            if so(self) {
                return;
            }
            self.frame();
        }
        let states: Vec<_> = self.players.iter().map(|p| p.client.state()).collect();
        panic!("no {what} after {seconds} s: {states:?}");
    }

    #[track_caller]
    pub fn attempt(&mut self, who: usize, command: PlayerCommand) -> Result<(), Refusal> {
        let ticket = self.players[who].client.send(command);
        self.until(40, "answer", |s| s.players[who].answer(ticket).is_some());
        self.players[who].answer(ticket).unwrap()
    }

    #[track_caller]
    pub fn act(&mut self, who: usize, command: PlayerCommand) {
        let text = format!("{command:?}");
        self.attempt(who, command).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    }

    pub fn conjure(&mut self, who: usize, items: &[&str]) {
        for id in items {
            let command = self.players[who].conjuring(id);
            self.act(who, command);
        }
        self.until(20, "goods", |s| items.iter().all(|id| s.players[who].has(id) > 0));
    }

    /// Builds and gives what is new.
    #[track_caller]
    pub fn build(&mut self, who: usize, command: PlayerCommand) -> EntityId {
        self.act(who, command);
        self.server().game().world.building().all().last().unwrap().0
    }

    /// All copies of this player are the server's sites at the tick they show.
    #[track_caller]
    pub fn assert_mirrors(&self, who: usize, sites: usize) {
        let client = &self.players[who].client;
        assert_eq!(client.mirrors().len(), sites);
        assert_eq!(client.differences(), 0);
        for m in client.mirrors() {
            let (tick, hash) = client.mirror_hash(m.site).expect("a whole copy");
            assert_eq!(Some(&hash), self.truth.get(&(m.site, tick)), "{:?} at tick {tick}", m.site);
            assert!(m.confirmed > 0, "{:?} was never compared", m.site);
        }
    }

    pub fn world_hash(&self) -> StateHash {
        ff_save::hash_sections(&ff_save::State::sections(self.server().game()))
    }
}

/// Gets everything for one and puts it down 2 m beside the player.
pub fn new_vehicle(s: &mut Stage, who: usize, id: &str, north: i32) -> EntityId {
    let c = s.content.clone();
    let kind = c.find_transport(id).unwrap();
    let cost: Vec<&str> =
        c.transport(kind).unwrap().build_cost.iter().map(|(i, _)| c.item(*i).unwrap().id.as_str()).collect();
    s.conjure(who, &cost);
    let at = s.players[who].client.me().pos;
    let (x, z) = (at.x + 2000, at.z + north);
    let corners = [-700, 0, 700].map(|a| [-700, 0, 700].map(|b| s.map.height(x + a, z + b)));
    let y = corners.into_iter().flatten().max().unwrap();
    let command = PlayerCommand::Place {
        kind: BuildKind::Vehicle { id: kind },
        pos: Pos::new(x, y, z),
        turn: QuarterTurn::new(0),
    };
    assert!(s.players[who].client.can(&command).is_ok());
    s.act(who, command);
    let entity = s.server().game().world.animals().all().last().unwrap().0;
    let all: Vec<usize> = (0..s.players.len()).collect();
    s.until(20, "vehicle", |s| all.iter().all(|p| vehicle(s, *p, entity).is_some()));
    entity
}

pub fn vehicle(s: &Stage, who: usize, entity: EntityId) -> Option<&Vehicle> {
    s.players[who].client.vehicles().iter().find(|v| v.entity == entity)
}

/// Gets what this costs and puts it on the ground.
pub fn build_paid(s: &mut Stage, who: usize, id: &str, x: i32, z: i32) -> EntityId {
    let c = s.content.clone();
    let cost = &c.machine(c.find_machine(id).unwrap()).unwrap().build_cost;
    for (item, n) in cost {
        let item = c.item(*item).unwrap().id.as_str();
        while s.players[who].has(item) < *n {
            s.conjure(who, &[item]);
        }
    }
    let command = s.players[who].placing(id, x, z);
    s.build(who, command)
}

pub fn walk_to(s: &mut Stage, who: usize, to: Pos) {
    let toward = |far: i32| if far.abs() < 1000 { 0 } else { 127 * far.signum() as i8 };
    for _ in 0..60 * 30 {
        let at = s.players[who].client.me().pos;
        let step = [toward(to.x - at.x), toward(to.z - at.z)];
        s.players[who].client.send(walk(step[0], step[1]));
        s.run(5);
        if step == [0, 0] {
            return;
        }
    }
    panic!("never got to {to:?}");
}

pub fn go(s: &mut Stage, who: usize, x: i32) {
    let mut last = None;
    for _ in 0..60 * 60 {
        let far = x - s.players[who].client.me().pos.x;
        let step = if far.abs() < 1000 { 0 } else { 127 * far.signum() as i8 };
        if last != Some(step) {
            s.players[who].client.send(walk(step, 0));
            last = Some(step);
        }
        s.run(1);
        if step == 0 {
            return;
        }
    }
    panic!("never got there");
}

/// Two cart yards, 60 m apart. The player ends at the second.
pub fn two_yards(s: &mut Stage, who: usize) -> [EntityId; 2] {
    let at = s.players[who].client.me().pos;
    let first = build_paid(s, who, "cart_stop", at.x - 18_000, at.z + 14_000);
    go(s, who, at.x + 30_000);
    [first, build_paid(s, who, "cart_stop", at.x + 42_000, at.z + 14_000)]
}

pub fn there_and_back(from: EntityId, to: EntityId) -> PlayerCommand {
    let stop = |yard, load| RouteStop { yard, load, only: None, via: vec![], wait: None };
    PlayerCommand::SetRoute { route: None, stops: vec![stop(from, true), stop(to, false)] }
}

/// A route between two yards with one cart on it. The player ends at the first.
pub fn new_cart(s: &mut Stage, who: usize) -> ([EntityId; 2], EntityId) {
    let x = s.players[who].client.me().pos.x;
    let yards = two_yards(s, who);
    s.act(who, there_and_back(yards[0], yards[1]));
    let route = s.server().game().world.carts().routes().last().unwrap().0;
    s.conjure(who, &["goods_cart", "rope"]);
    s.act(who, PlayerCommand::AssignCart { route, kind: s.content.find_transport("cart").unwrap() });
    go(s, who, x - 14_000);
    (yards, s.server().game().world.carts().all().last().unwrap().0)
}
