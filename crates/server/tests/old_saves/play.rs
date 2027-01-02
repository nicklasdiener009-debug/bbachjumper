//! The game that is recorded: two teams on the test map, played by a script through the
//! same entries that a server logs.
//!
//! Hands can make anything out of nothing here, by recipes `~item` that only this script
//! knows. Everything else is the content of the repository: what things cost, what is
//! unlocked and how much power there is. Before the end the world is loaded with the real
//! content, and the last commands are given in that. The raid hour is in `play/war.rs`; for
//! it the numbers of the raids are changed, so that new teams may raid at once.

mod war;
pub use war::{goals, hidden, spiders, web};

use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND, STEPS_PER_TICK};
use ff_content::*;
use ff_protocol::{Answer, JoinCode};
use ff_save::State;
use ff_server::{Entry, Game};
use ff_terrain::{Map, Pack, Place};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The content with one more recipe for each item that can be carried.
fn with_free_hands(mut c: Content) -> Content {
    // These are about saves; benches have their own test.
    c.balance.insert("craft_at_bench".into(), 0);
    let first = c.recipes.len();
    let solid = c.items.iter().enumerate().filter(|(_, i)| i.form == Form::Solid);
    let free = solid.map(|(n, i)| Recipe {
        id: format!("~{}", i.id),
        stage: i.stage,
        machines: vec![],
        inputs: vec![],
        outputs: vec![(ItemId(n as u16), 1)],
        ticks: 0,
        by_hand: true,
        hand_at: None,
        region: None,
        from_mm: None,
        power_w: None,
    });
    let free: Vec<Recipe> = free.collect();
    c.recipes.extend(free);
    let free = (first..c.recipes.len()).map(|n| RecipeId(n as u16));
    c.unlocks.iter_mut().filter(|u| u.how == How::Start).for_each(|u| u.recipes.extend(free.clone()));
    c
}

pub struct Script {
    pub game: Game,
    content: Arc<Content>,
    map: Arc<Map>,
    /// The next number of a command, for each player.
    numbers: BTreeMap<PlayerId, u32>,
}

/// The test land with an old machine where the first team begins.
pub fn land(content: &Content) -> Map {
    let mut pack = Pack::read(&Map::test_map(content).to_pack()).unwrap();
    let at = Map::test_map(content).start(TeamId(0));
    pack.places.push(Place { kind: "ruin".into(), x: at.x, z: at.z });
    Map::new(content, pack).unwrap()
}

/// The same with a road for the king's wagons, for a round of their own.
pub fn road(content: &Content) -> Map {
    let mut pack = Pack::read(&land(content).to_pack()).unwrap();
    pack.places.push(Place { kind: "wagon_halt".into(), x: 0, z: 40_000 });
    pack.roads = vec![(-20..=20).map(|n| (n * 10_000, 40_000)).collect()];
    Map::new(content, pack).unwrap()
}

thread_local! {
    /// For `again.rs`: after every so many ticks the game is saved and loaded, as after a
    /// restart, and the hash of each second is noted.
    pub static RELOAD: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    pub static HASHES: std::cell::RefCell<Vec<(u64, ff_base::StateHash)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What is placed stands at once here; raising by hand has its own tests.
fn at_once(mut content: Content) -> Content {
    content.balance.insert("raise_by_hand".into(), 0);
    content.balance.insert("tools_needed".into(), 0);
    content
}

impl Script {
    fn new(content: Content) -> Self {
        let content = Arc::new(at_once(war::with_early_raids(with_free_hands(content))));
        let map = Arc::new(land(&content));
        let game = Game::new(content.clone(), map.clone(), 7).unwrap();
        Self { game, content, map, numbers: BTreeMap::new() }
    }

    /// From here on nobody makes anything out of nothing.
    fn go_on_with(&mut self, mut content: Content) {
        content.balance.insert("craft_at_bench".into(), 0);
        self.content = Arc::new(at_once(content));
        self.map = Arc::new(land(&self.content));
        self.game = Game::from_sections(self.content.clone(), self.map.clone(), self.game.sections()).unwrap();
    }

    // Numbers of things.
    fn item(&self, id: &str) -> ItemId {
        self.content.find_item(id).unwrap_or_else(|| panic!("no item {id}"))
    }
    fn recipe(&self, id: &str) -> RecipeId {
        self.content.find_recipe(id).unwrap_or_else(|| panic!("no recipe {id}"))
    }
    fn transport(&self, id: &str) -> TransportId {
        self.content.find_transport(id).unwrap_or_else(|| panic!("no transport {id}"))
    }
    fn unlock(&self, id: &str) -> UnlockId {
        self.content.find_unlock(id).unwrap_or_else(|| panic!("no unlock {id}"))
    }

    // Commands.
    fn server(&mut self, command: ServerCommand) {
        self.game.carry_out(&Entry::Server { command }).unwrap();
    }
    fn join(&mut self, name: &str, team: u16) -> PlayerId {
        let run = 100 + name.len() as u64;
        let code = Some(JoinCode::from_random(u64::from(team) + 12_345));
        let token = ff_base::hash32(format!("the token of {name}").as_bytes());
        self.game.carry_out(&Entry::Join { name: name.into(), team: TeamId(team), token, run, code }).unwrap();
        self.game.person(name).unwrap().player
    }
    fn attempt(&mut self, player: PlayerId, command: PlayerCommand) -> Result<(), Refusal> {
        let number = self.numbers.entry(player).or_insert(0);
        *number += 1;
        let number = *number;
        self.game.carry_out(&Entry::Act { player, number, command }).unwrap();
        let name = &self.game.world.players().get(player).unwrap().name;
        match &self.game.person(name).unwrap().answer(number).unwrap().answer {
            Answer::Done {} => Ok(()),
            Answer::Refused { why } => Err(why.clone()),
            Answer::Forgotten {} => unreachable!("it was just given"),
        }
    }
    #[track_caller]
    fn act(&mut self, player: PlayerId, command: PlayerCommand) {
        let text = format!("{command:?}");
        let at = self.pos(player);
        self.attempt(player, command).unwrap_or_else(|e| panic!("{text}: {e:?}, by a player at {at:?}"));
    }
    fn steer(&mut self, player: PlayerId, right: i8, forward: i8, jump: bool) {
        let (right, forward) = (Axis::new(right), Axis::new(forward));
        let command = PlayerCommand::Move { right, forward, turn: 0, jump, sprint: true };
        self.game.carry_out(&Entry::Move { player, command }).unwrap();
    }

    // Time and places.
    fn run(&mut self, steps: u64) {
        let every = RELOAD.get() * STEPS_PER_TICK;
        for _ in 0..steps {
            self.game.advance();
            let step = self.game.step();
            if step.is_multiple_of(STEPS_PER_SECOND) {
                let hash = ff_save::hash_sections(&self.game.sections());
                HASHES.with_borrow_mut(|h| h.push((step, hash)));
            }
            if every > 0 && step.is_multiple_of(every) {
                let sections = self.game.sections();
                self.game = Game::from_sections(self.content.clone(), self.map.clone(), sections).unwrap();
            }
        }
    }
    #[track_caller]
    fn until(&mut self, seconds: u64, what: &str, so: impl Fn(&Self) -> bool) {
        for _ in 0..seconds * STEPS_PER_SECOND {
            if so(self) {
                return;
            }
            self.run(1);
        }
        panic!("no {what} after {seconds} s");
    }
    fn pos(&self, player: PlayerId) -> Pos {
        self.game.world.players().get(player).unwrap().pos
    }
    /// Straight there, and stands still.
    #[track_caller]
    fn walk(&mut self, player: PlayerId, x: i32, z: i32) {
        for _ in 0..200 * STEPS_PER_SECOND {
            let at = self.pos(player);
            let (dx, dz) = (x - at.x, z - at.z);
            let most = dx.abs().max(dz.abs());
            if most < 100 {
                self.steer(player, 0, 0, false);
                self.run(1);
                return;
            }
            let part = |d: i32| (i64::from(d) * 127 / i64::from(most)) as i8;
            self.steer(player, part(dx), part(dz), false);
            self.run(1);
        }
        panic!("stuck at {:?} on the way to {x}, {z}", self.pos(player));
    }

    // Goods.
    fn has(&self, player: PlayerId, item: ItemId) -> u32 {
        self.game.world.players().get(player).unwrap().bag.count(item)
    }
    /// Until there are at least so many in the bag.
    fn get(&mut self, player: PlayerId, item: ItemId, amount: u32) {
        loop {
            let missing = amount.saturating_sub(self.has(player, item)).min(100);
            if missing == 0 {
                return;
            }
            let recipe = self.recipe(&format!("~{}", self.content.item(item).unwrap().id));
            self.act(player, PlayerCommand::CraftByHand { recipe, times: missing as u16 });
            self.run(missing.into());
        }
    }
    fn get_all(&mut self, player: PlayerId, items: &Amounts) {
        items.iter().for_each(|(item, n)| self.get(player, *item, *n));
    }
    fn put(&mut self, player: PlayerId, entity: EntityId, id: &str, amount: u32) {
        let item = self.item(id);
        self.get(player, item, amount);
        self.act(player, PlayerCommand::Put { entity, item, amount });
    }

    // Progress.
    fn has_unlocked(&self, team: u16, unlock: UnlockId) -> bool {
        self.game.world.progress().team(TeamId(team)).unwrap().unlocked().contains(&unlock)
    }
    /// Pays for everything that can be bought in the stage where the team is, but for this one
    /// only a part.
    fn buy_unlocks(&mut self, player: PlayerId, team: u16, begun: Option<&str>) {
        let begun = begun.map(|id| self.unlock(id));
        loop {
            let progress = self.game.world.progress().team(TeamId(team)).unwrap();
            let c = &self.content;
            let next = (0..c.unlocks.len() as u16).map(UnlockId).find(|u| {
                let unlock = c.unlock(*u).unwrap();
                let open =
                    progress.reached(c, unlock.stage) && unlock.needs.iter().all(|n| self.has_unlocked(team, *n));
                unlock.is_bought() && open && !self.has_unlocked(team, *u) && Some(*u) != begun
            });
            let Some(unlock) = next else { break };
            for (item, all) in c.unlock(unlock).unwrap().cost.clone() {
                self.in_parts(player, item, all, |amount| PlayerCommand::GiveForUnlock { unlock, item, amount });
            }
            assert!(self.has_unlocked(team, unlock));
        }
        if let Some(unlock) = begun {
            let (item, _) = self.content.unlock(unlock).unwrap().cost[0];
            self.get(player, item, 9);
            self.act(player, PlayerCommand::GiveForUnlock { unlock, item, amount: 9 });
        }
    }
    fn end_stage(&mut self, player: PlayerId, team: u16) {
        let c = self.content.clone();
        for (item, _, missing) in self.game.world.progress().team(TeamId(team)).unwrap().delivery(&c) {
            self.in_parts(player, item, missing, |amount| PlayerCommand::GiveForStage { item, amount });
        }
    }
    fn in_parts(&mut self, player: PlayerId, item: ItemId, all: u32, give: impl Fn(u32) -> PlayerCommand) {
        let mut left = all;
        while left > 0 {
            let part = left.min(100);
            self.get(player, item, part);
            self.act(player, give(part));
            left -= part;
        }
    }

    // Building.
    fn newest(&self) -> EntityId {
        self.game.world.building().all().last().unwrap().0
    }
    /// The lowest floor on which something can stand here without the land coming through.
    fn floor(&self, size: Pos, x: i32, z: i32, turn: u8) -> Pos {
        let space = Box3::standing(Pos::new(x, 0, z), size, turn);
        let every = |low: i32, high: i32| (low..high).step_by(500).chain([high]);
        let zs = || every(space.low.z, space.high.z);
        let heights = every(space.low.x, space.high.x).flat_map(|x| zs().map(move |z| self.map.height(x, z)));
        Pos::new(x, heights.max().unwrap(), z)
    }
    #[track_caller]
    fn place(&mut self, player: PlayerId, kind: BuildKind, x: i32, z: i32, turn: u8) {
        let c = self.content.clone();
        let (size, cost) = match kind {
            BuildKind::Machine { id } => c.machine(id).map(|m| (m.size, &m.build_cost)),
            BuildKind::Junction { id } => c.transport(id).map(|t| (t.size, &t.build_cost)),
            BuildKind::Vehicle { id } => c.transport(id).map(|t| (Pos::new(1400, 2400, 1400), &t.build_cost)),
            BuildKind::Structure { id } => c.structure(id).map(|s| (s.size, &s.build_cost)),
        }
        .unwrap();
        self.get_all(player, cost);
        let pos = self.floor(size, x, z, turn);
        self.act(player, PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(turn) });
    }
    #[track_caller]
    fn machine(&mut self, player: PlayerId, id: &str, (x, z): (i32, i32), turn: u8) -> EntityId {
        let id = self.content.find_machine(id).unwrap_or_else(|| panic!("no machine {id}"));
        self.place(player, BuildKind::Machine { id }, x, z, turn);
        self.newest()
    }
    #[track_caller]
    fn junction(&mut self, player: PlayerId, id: &str, (x, z): (i32, i32)) -> EntityId {
        let id = self.transport(id);
        self.place(player, BuildKind::Junction { id }, x, z, 0);
        self.newest()
    }
    #[track_caller]
    fn structure(&mut self, player: PlayerId, id: &str, (x, z): (i32, i32), turn: u8) -> EntityId {
        let id = self.content.find_structure(id).unwrap_or_else(|| panic!("no structure {id}"));
        self.place(player, BuildKind::Structure { id }, x, z, turn);
        self.newest()
    }
    #[track_caller]
    fn vehicle(&mut self, player: PlayerId, id: &str, (x, z): (i32, i32)) -> EntityId {
        let id = self.transport(id);
        self.place(player, BuildKind::Vehicle { id }, x, z, 0);
        self.game.world.animals().all().last().unwrap().0
    }
    /// Leaves each port straight ahead and goes around the machines it joins, as a player
    /// would draw it.
    #[track_caller]
    fn line(&mut self, player: PlayerId, id: &str, from: (EntityId, u8), to: (EntityId, u8)) -> EntityId {
        let c = self.content.clone();
        let kind = self.transport(id);
        let [from, to] = [from, to].map(|(entity, port)| PortRef { entity, port });
        let building = self.game.world.building();
        let team = building.get(from.entity).unwrap().team;
        let [p, q] = [from, to].map(|end| {
            let port = building.port(&c, end).unwrap();
            port.pos.plus(Pos::new(port.out.x * 1000, 0, port.out.z * 1000))
        });
        let (x, z) = (p.x.midpoint(q.x), p.z.midpoint(q.z));
        let corner = |x, z| Pos::new(x, p.y, z);
        let ways = [
            vec![],
            vec![p, q],
            vec![p, corner(p.x, q.z), q],
            vec![p, corner(q.x, p.z), q],
            vec![p, corner(x, p.z), corner(x, q.z), q],
            vec![p, corner(p.x, z), corner(q.x, z), q],
        ];
        let plan = |via: &Vec<Pos>| building.plan_line(&c, &*self.map, team, kind, from, to, via);
        let good = ways.iter().find(|via| plan(via).is_ok());
        let via = good.unwrap_or_else(|| panic!("no way for {id}: {:?}", plan(&ways[0]).err())).clone();
        let cost = plan(&via).unwrap().cost;
        self.get_all(player, &cost);
        self.act(player, PlayerCommand::PlaceLine { kind, from, to, via });
        self.newest()
    }
    /// The place of a machine's opening in its list, counted among those of its kind.
    fn port(&self, machine: &str, kind: PortKind, flow: Flow) -> u8 {
        let ports = &self.content.machine(self.content.find_machine(machine).unwrap()).unwrap().ports;
        ports.iter().position(|p| p.kind == kind && p.flow == flow).unwrap() as u8
    }
    pub fn state(&self, entity: EntityId) -> String {
        format!("{:?}", self.game.world.factory().view(&self.content, entity).unwrap().state)
    }
}

/// Millimetres.
const M: i32 = 1000;

/// What the recorder looks for in the end.
pub struct Things {
    pub broken: EntityId,
    pub slowed: EntityId,
    pub touched: EntityId,
    pub geared: EntityId,
    pub helped: EntityId,
    pub without_part: EntityId,
    pub full: EntityId,
    pub cistern: EntityId,
    pub sorter: EntityId,
}

/// Decimetres from the place where a team starts. In the middle of it a street from west to
/// east stays free.
type Near<'a> = &'a dyn Fn(i32, i32) -> (i32, i32);

impl Script {
    /// Along the street, then north or south.
    #[track_caller]
    fn visit(&mut self, player: PlayerId, at: Near, x: i32, z: i32) {
        let street = at(0, 0).1;
        let x_now = self.pos(player).x;
        self.walk(player, x_now, street);
        self.walk(player, at(x, 0).0, street);
        self.walk(player, at(x, 0).0, at(0, z).1);
    }
    /// Everything in the bag goes into a new chest beside the street, 3 m wide.
    #[track_caller]
    fn empty_hands(&mut self, player: PlayerId, at: Near, x: i32) {
        self.visit(player, at, x, 0);
        let chest = self.machine(player, "chest", at(x, -45), 0);
        let mut all = BTreeMap::<ItemId, u32>::new();
        for s in self.game.world.players().get(player).unwrap().bag.slots().iter().flatten() {
            *all.entry(s.item).or_default() += s.amount;
        }
        for (item, amount) in all {
            self.act(player, PlayerCommand::Put { entity: chest, item, amount });
        }
    }
    fn stop(yard: EntityId, load: bool, only: Option<ItemId>, via: Vec<Pos>) -> RouteStop {
        RouteStop { yard, load, only, via, wait: None }
    }
}

const SHAFT_OUT: u8 = 1;

/// An engine and a crucible that needs more than it gives.
struct Weak {
    mill: EntityId,
    crucible: EntityId,
    /// The one that ends at the crucible.
    shaft: EntityId,
    gearbox: Option<EntityId>,
    /// Where to stand to fill the crucible.
    side: (i32, i32),
}

impl Weak {
    fn build(s: &mut Script, who: PlayerId, at: Near, z: i32, with_gearbox: bool) -> Self {
        let east = if with_gearbox { 30 } else { 0 };
        s.visit(who, at, 90, 0);
        let mill = s.machine(who, "wood_engine", at(30, z), 2);
        let crucible = s.machine(who, "crucible", at(160 + east, z), 0);
        let drive = s.port("crucible", PortKind::Shaft, Flow::In);
        assert_eq!(s.port("wood_engine", PortKind::Shaft, Flow::Out), SHAFT_OUT);
        let gearbox = with_gearbox.then(|| s.junction(who, "gearbox_1", at(105, z)));
        let mut from = (mill, SHAFT_OUT);
        if let Some(gearbox) = gearbox {
            s.line(who, "shaft_1", from, (gearbox, 1));
            from = (gearbox, 3);
        }
        let shaft = s.line(who, "shaft_1", from, (crucible, drive));
        s.visit(who, at, -30, z);
        s.put(who, mill, "charcoal", 60);
        let side = (230 + east, z);
        s.visit(who, at, side.0, side.1);
        let recipe = Some(s.recipe("pig_iron"));
        s.act(who, PlayerCommand::SetRecipe { entity: crucible, recipe });
        Self { mill, crucible, shaft, gearbox, side }
    }
    const FOOD: [(&'static str, u32); 3] = [("iron_ore", 18), ("coke", 6), ("limestone", 3)];
    fn carry(s: &mut Script, who: PlayerId) {
        Self::FOOD.iter().for_each(|(id, n)| s.get(who, s.item(id), *n));
    }
    fn feed(&self, s: &mut Script, who: PlayerId) {
        Self::FOOD.iter().for_each(|(id, n)| s.put(who, self.crucible, id, *n));
    }
}

/// Logs from the grove become planks in a chest. Gives a place where the grove is in reach.
fn saw_mill(s: &mut Script, who: PlayerId) -> (DepositId, (i32, i32)) {
    let log = s.item("oak_log");
    let here = s.pos(who);
    let groves = s.map.surface_deposits().filter(|(_, d)| s.content.resource(d.resource).unwrap().item == log);
    let (deposit, grove) = groves.map(|(id, d)| (id, d.pos)).min_by_key(|(_, p)| p.distance2(here)).unwrap();
    let (x, z) = (grove.x, grove.z - 4 * M);
    s.walk(who, x + 9 * M, z + 8 * M);
    let lodge = s.machine(who, "foresters_lodge", (x, z), 0);
    let bench = s.machine(who, "shaping_bench", (x, z + 12 * M), 0);
    let chest = s.machine(who, "chest", (x, z + 19 * M), 0);
    let mill = s.machine(who, "horse_mill", (x + 12_500, z), 0);
    s.line(who, "belt_1", (lodge, 0), (bench, 0));
    s.line(who, "belt_1", (bench, 1), (chest, 0));
    s.line(who, "shaft_1", (mill, SHAFT_OUT), (lodge, 2));
    s.line(who, "shaft_1", (lodge, 1), (bench, 2));
    s.walk(who, x + 7 * M, z + 8 * M);
    let recipe = Some(s.recipe("plank"));
    s.act(who, PlayerCommand::SetRecipe { entity: bench, recipe });
    s.put(who, mill, "fodder", 60);
    (deposit, (grove.x - 5500, grove.z))
}

/// One chest whose goods are sorted into three, and one whose goods part, meet again and get stuck.
fn belts(s: &mut Script, who: PlayerId, at: Near) -> EntityId {
    s.visit(who, at, -180, 0);
    let first = s.machine(who, "chest", at(-220, 45), 0);
    let sorter = s.junction(who, "programmable_sorter", at(-220, 100));
    s.line(who, "belt_1", (first, 1), (sorter, 0));
    for (port, x) in [(1, -260), (2, -220), (3, -180)] {
        let chest = s.machine(who, "chest", at(x, 160), 0);
        s.line(who, "belt_2", (sorter, port), (chest, 0));
    }
    s.visit(who, at, -190, 80);
    let named = Filter::Items { items: [s.item("plank"), s.item("nail")].into() };
    for (port, filter) in [(1, named), (2, Filter::Unnamed {}), (3, Filter::Overflow {})] {
        s.act(who, PlayerCommand::SetFilter { entity: sorter, port, filter });
    }
    s.visit(who, at, -190, 0);
    for id in ["plank", "rope", "nail", "peg"] {
        for _ in 0..4 {
            s.put(who, first, id, 100);
        }
    }

    s.visit(who, at, -110, 0);
    let second = s.machine(who, "chest", at(-80, 45), 0);
    let splitter = s.junction(who, "splitter", at(-80, 100));
    let merger = s.junction(who, "merger", at(-80, 160));
    // It has no recipe and takes nothing, so the belts fill up and goods wait at the exits.
    let last = s.machine(who, "shaping_bench", at(-80, 225), 0);
    s.line(who, "belt_1", (second, 1), (splitter, 0));
    (1..=3).for_each(|side| _ = s.line(who, "belt_1", (splitter, side), (merger, side)));
    s.line(who, "belt_2", (merger, 0), (last, 0));
    for _ in 0..8 {
        s.put(who, second, "iron_bar", 100);
    }
    let too_many = PlayerCommand::Take { entity: second, item: s.item("iron_bar"), amount: 9999 };
    assert!(s.attempt(who, too_many).is_err());
    s.act(who, PlayerCommand::Take { entity: second, item: s.item("iron_bar"), amount: 5 });
    sorter
}

/// Coal becomes coke and tar in a kiln of the second tier. The tar flows into a cistern.
fn coke(s: &mut Script, who: PlayerId, at: Near) -> (EntityId, EntityId) {
    s.visit(who, at, -160, 0);
    let coal = s.machine(who, "chest", at(-200, -45), 2);
    let kiln = s.machine(who, "kiln", at(-200, -130), 2);
    let cistern = s.machine(who, "cistern", at(-200, -220), 2);
    let chest = s.machine(who, "chest", at(-148, -220), 2);
    let mill = s.machine(who, "horse_mill", at(-90, -130), 0);
    s.line(who, "belt_1", (coal, 1), (kiln, 0));
    s.line(who, "belt_1", (kiln, s.port("kiln", PortKind::Belt, Flow::Out)), (chest, 0));
    let tar = s.port("kiln", PortKind::Pipe, Flow::Out);
    s.line(who, "pipe_1", (kiln, tar), (cistern, s.port("cistern", PortKind::Pipe, Flow::In)));
    // Turned around, its west side points east.
    s.line(who, "shaft_1", (mill, SHAFT_OUT), (kiln, s.port("kiln", PortKind::Shaft, Flow::In)));
    s.visit(who, at, -160, -60);
    let recipe = Some(s.recipe("coke"));
    s.act(who, PlayerCommand::SetRecipe { entity: kiln, recipe });
    s.act(who, PlayerCommand::SetSpeed { entity: kiln, speed: 80 });
    s.improve(who, kiln, "kiln");
    let part = s.game.world.factory().key_part(&s.content, kiln).unwrap();
    s.get(who, part, 1);
    s.act(who, PlayerCommand::PlacePart { machine: kiln, item: part });
    for _ in 0..6 {
        s.put(who, coal, "coal", 100);
    }
    s.visit(who, at, -90, -40);
    s.put(who, mill, "fodder", 60);
    (kiln, cistern)
}

/// A first and a second guild, a master work of each and a machine that is refined.
fn callings(s: &mut Script, who: PlayerId, at: Near, kiln: EntityId) {
    let (first, second) = (Guild::Smiths {}, Guild::Weavers {});
    s.visit(who, at, -160, -60);
    s.act(who, PlayerCommand::ChooseGuild { guild: first });
    s.act(who, PlayerCommand::Guild { act: GuildAct::Side { guild: Some(second) } });
    for (guild, pick) in [(first, 2), (second, 1)] {
        let price = s.content.guild(guild).unwrap().work(1, pick).unwrap().price.clone();
        s.get_all(who, &price);
        s.act(who, PlayerCommand::Guild { act: GuildAct::Work { guild, rank: 1, pick } });
    }
    let kind = s.content.find_machine("kiln").unwrap();
    let (plain, lines) = (Lines::default(), Lines::default().with(0, 1).unwrap());
    let price = s.content.refine_cost(kind, 1, plain, lines, 100);
    s.get_all(who, &price);
    s.act(who, PlayerCommand::Refine { machine: kiln, lines });
}

impl Script {
    /// Pays for the second tier.
    fn improve(&mut self, who: PlayerId, entity: EntityId, id: &str) {
        let c = self.content.clone();
        self.get_all(who, &c.machine(c.find_machine(id).unwrap()).unwrap().tiers[0].build_cost);
        self.act(who, PlayerCommand::Upgrade { entity });
    }
}

fn market(s: &mut Script, who: PlayerId, at: Near) {
    s.visit(who, at, 100, 0);
    let market = s.machine(who, "market_hall", at(100, 120), 0);
    s.visit(who, at, 100, 20);
    let goods = s.item("roof_truss");
    s.get(who, goods, 100);
    s.act(who, PlayerCommand::Sell { market, item: goods, amount: 100 });
    let rare = s.item("brimstone");
    s.act(who, PlayerCommand::Buy { market, item: rare, amount: 3 });
}

/// Two yards 60 m apart and a round between them. Ends at the first yard.
fn carts(s: &mut Script, who: PlayerId, at: Near) -> EntityId {
    s.visit(who, at, -140, 0);
    let mine = s.machine(who, "cart_stop", at(-180, 140), 0);
    s.visit(who, at, 300, 0);
    let home = s.machine(who, "cart_stop", at(420, 140), 0);
    s.visit(who, at, -140, 0);
    let (ore, (x, z)) = (s.item("iron_ore"), at(120, 250));
    let via = vec![Pos::new(x, 0, z)];
    let mut stops = vec![Script::stop(mine, true, Some(ore), via), Script::stop(home, false, None, vec![])];
    stops[0].wait = Some(45);
    s.act(who, PlayerCommand::SetRoute { route: None, stops });
    for _ in 0..6 {
        s.put(who, mine, "iron_ore", 100);
    }
    s.put(who, mine, "rope", 30);
    s.game.world.carts().routes().last().unwrap().0
}

fn doors(s: &mut Script, who: PlayerId, at: Near) {
    s.visit(who, at, 60, 0);
    let door = s.structure(who, "timber_door", at(60, 50), 0);
    s.structure(who, "stone_wall", at(20, 50), 1);
    s.structure(who, "timber_stairs", at(100, 60), 0);
    s.act(who, PlayerCommand::SetDoor { entity: door, shut: true });
    s.act(who, PlayerCommand::SetLook { look: ff_api::Look::of([2, 1, 4, 0, 0, 0, 0, 0, 0]).unwrap() });
    s.structure(who, "timber_door", at(60, 90), 0);
    let wall = s.structure(who, "timber_wall", at(140, 50), 0);
    s.structure(who, "bedroll", at(200, 90), 0);
    s.act(who, PlayerCommand::Remove { entity: wall });
}

/// The villages make two goods for somebody alone, and are sent home with one of them.
fn villages(s: &mut Script, who: PlayerId, team: u16, at: Near) {
    s.buy_unlocks(who, team, None);
    let known = s.game.world.progress().team(TeamId(team)).unwrap();
    let good = |i: &ItemId| {
        let id = &s.content.item(*i).unwrap().id;
        s.content.village_recipe(*i).is_some() && known.may_make(s.content.find_recipe(id).unwrap())
    };
    let goods: Vec<ItemId> = (0..s.content.items.len() as u16).map(ItemId).filter(good).take(2).collect();
    let chests = [30, -30].map(|x| s.machine(who, "chest", at(x, 0), 0));
    for (store, item) in chests.into_iter().zip(goods) {
        s.act(who, PlayerCommand::AskVillage { store, item: Some(item) });
    }
    let team = TeamId(team);
    s.until(120, "goods from the villages", |s| s.game.world.village_view(team).goods.iter().all(|g| g.begun));
    s.act(who, PlayerCommand::AskVillage { store: chests[0], item: None });
}

/// With every place in the bag taken, what a taken down chest held waits in a parcel.
fn parcel(s: &mut Script, who: PlayerId, at: Near) {
    s.visit(who, at, 200, 0);
    let chest = s.machine(who, "chest", at(200, -45), 0);
    s.put(who, chest, "plank", 100);
    let plank = s.item("plank");
    let solid: Vec<ItemId> = (0..s.content.items.len() as u16)
        .map(ItemId)
        .filter(|i| *i != plank && s.content.item(*i).unwrap().form == Form::Solid)
        .collect();
    for item in solid {
        if s.game.world.players().get(who).unwrap().bag.slots().iter().all(Option::is_some) {
            break;
        }
        s.get(who, item, 1);
    }
    let entities = Marked::new(&[chest]).unwrap();
    s.act(who, PlayerCommand::RemoveMany { entities });
}

/// Plays until everything that commands can bring into a save is there. The last step is a
/// whole tick.
pub fn play(content: impl Fn() -> Content) -> (Script, Things) {
    let mut s = Script::new(content());
    s.server(ServerCommand::Started { epoch: 1 });
    let cleo = s.join("Cleo", 0);
    s.run(30);
    // She finds the chest between the sites.
    s.visit(cleo, &|x, z| (x * M / 10, z * M / 10), 0, -1000);
    s.run(60);
    s.server(ServerCommand::Leave { player: cleo });
    let player = s.join("traveller", 0);
    s.server(ServerCommand::Depart { player, home: 1, host: 2 });
    // Another is home with something new and has not heard of it yet.
    let player = s.join("finder", 1);
    s.server(ServerCommand::Depart { player, home: 1, host: 2 });
    let trip = s.game.world.trips().unwrap().away(player).unwrap().trip;
    s.server(ServerCommand::TripOpened { trip });
    let goods = [(s.item("nail"), 3)].into();
    s.server(ServerCommand::TripEnded { trip, goods });
    s.server(ServerCommand::Started { epoch: 2 });
    let (ada, ben) = (s.join("Ada", 0), s.join("Ben", 0));
    let (dora, emil, fay) = (s.join("Dora", 1), s.join("Emil", 1), s.join("Fay", 1));
    let near = |start: Pos| move |x: i32, z: i32| (start.x + x * M / 10, start.z + z * M / 10);
    let (red, blue) = (near(s.map.start(TeamId(0))), near(s.map.start(TeamId(1))));

    // The first team gets to the third stage, the second one to the second.
    for (who, team, stages, begun) in [(ada, 0, 2, "windows_and_libraries"), (dora, 1, 1, "heart_of_the_works")] {
        for _ in 0..stages {
            s.buy_unlocks(who, team, None);
            s.end_stage(who, team);
        }
        s.buy_unlocks(who, team, Some(begun));
        let (item, ..) = s.game.world.progress().team(TeamId(team)).unwrap().delivery(&s.content)[0];
        s.get(who, item, 7);
        s.act(who, PlayerCommand::GiveForStage { item, amount: 7 });
    }

    let lou = s.join("Lou", 1);
    parcel(&mut s, lou, &blue);
    let (deposit, grove) = saw_mill(&mut s, ben);
    let sorter = belts(&mut s, ada, &red);
    let (geared, cistern) = coke(&mut s, ada, &red);
    market(&mut s, ada, &red);
    s.empty_hands(ada, &red, -270);
    let broken = Weak::build(&mut s, ada, &red, -90, false);
    broken.feed(&mut s, ada);
    let slowed = Weak::build(&mut s, ada, &red, -205, false);

    let route = carts(&mut s, fay, &blue);
    doors(&mut s, dora, &blue);
    s.visit(dora, &blue, -100, 0);
    let hearth = s.machine(dora, "hearth", blue(-100, -70), 0);
    let recipe = Some(s.recipe("iron_bar"));
    s.act(dora, PlayerCommand::SetRecipe { entity: hearth, recipe });
    s.put(dora, hearth, "iron_ore", 6);
    s.act(dora, PlayerCommand::SetSwitch { entity: hearth, on: false });
    s.improve(dora, hearth, "hearth");
    let touched = Weak::build(&mut s, emil, &blue, -90, true);
    let bench = s.machine(emil, "shaping_bench", blue(50, -200), 0);
    let recipe = Some(s.recipe("nail"));
    s.line(emil, "shaft_1", (touched.gearbox.unwrap(), 0), (bench, 3));
    s.visit(emil, &blue, -30, -200);
    s.act(emil, PlayerCommand::SetRecipe { entity: bench, recipe });
    s.put(emil, bench, "iron_bar", 2);
    // It makes nails until there is no room for more.
    let bar = s.item("iron_bar");
    for second in 0.. {
        if s.state(bench) == "OutputFull" {
            break;
        }
        assert!(second < 1200, "the bench is {}", s.state(bench));
        s.get(emil, bar, 1);
        let _ = s.attempt(emil, PlayerCommand::Put { entity: bench, item: bar, amount: 1 });
        s.run(60);
    }

    callings(&mut s, ada, &red, geared);
    s.until(400, "body put away", |s| s.game.world.players().get(cleo).unwrap().put_away);
    s.until(60, "broken pin", |s| s.state(broken.crucible) == "PinBroken");

    // Building all this has taught her something.
    s.act(ada, PlayerCommand::SetSkill { skill: 21, on: true });

    let war = war::begin(&mut s, &blue, &[ada, dora]);

    // Everybody goes to their place, with what they need.
    s.empty_hands(emil, &blue, -270);
    s.visit(emil, &blue, touched.side.0, touched.side.1);
    let rope = s.vehicle(emil, "cargo_rope", blue(touched.side.0 + 20, touched.side.1));
    s.put(emil, rope, "plank", 12);
    s.visit(dora, &blue, 0, 0);
    let horse = s.vehicle(dora, "riding_horse", blue(20, 0));
    s.put(dora, horse, "barley", 25);
    s.vehicle(dora, "riding_horse", blue(-20, 0));
    s.visit(lou, &blue, -180, 30);
    s.walk(ben, s.pos(ben).x, grove.1 + 12 * M);
    s.walk(ben, grove.0, grove.1 + 12 * M);
    s.walk(ben, grove.0, grove.1);
    s.visit(ada, &red, slowed.side.0, slowed.side.1);
    [ada, emil].iter().for_each(|who| Weak::carry(&mut s, *who));
    for (who, id, amount) in [(ada, "plank", 20), (ada, "peg", 40), (ada, "iron_bar", 6), (fay, "oak_log", 9)] {
        s.get(who, s.item(id), amount);
    }
    let kind = s.transport("cart");
    // For two carts, one now and one with the real content.
    let twice = s.content.transport(kind).unwrap().build_cost.iter().map(|(item, n)| (*item, n * 2)).collect();
    s.get_all(fay, &twice);
    s.act(fay, PlayerCommand::AssignCart { route, kind });
    s.until(90, "cart on the road", |s| {
        s.game.world.carts().all().any(|(_, c)| format!("{:?}", c.phase).starts_with("Road"))
    });

    // The end, with the real content.
    s.go_on_with(content());
    let cart = s.content.transport(kind).unwrap().build_cost.clone();
    assert!(cart.iter().all(|(item, n)| s.has(fay, *item) >= *n));
    s.act(fay, PlayerCommand::AssignCart { route, kind });
    let newest = s.game.world.carts().all().last().unwrap().0;
    s.act(lou, PlayerCommand::Mount { entity: newest });
    let nail = s.recipe("nail");
    s.act(ada, PlayerCommand::CraftByHand { recipe: nail, times: 1 });
    s.until(30, "nail made by hand", |s| s.game.world.players().crafting(ada).count() == 0);
    slowed.feed(&mut s, ada);
    touched.feed(&mut s, emil);
    // Tuned by him the crucible takes on his craft, and he lends it a hand.
    let helped = touched.crucible;
    s.act(emil, PlayerCommand::ChooseGuild { guild: Guild::Smiths {} });
    s.act(emil, PlayerCommand::SetSpeed { entity: helped, speed: 90 });
    s.act(emil, PlayerCommand::Guild { act: GuildAct::LendHand { machine: helped } });
    s.act(emil, PlayerCommand::Mount { entity: rope });
    s.act(dora, PlayerCommand::Mount { entity: horse });
    s.run(120);
    war.last_blows(&mut s);
    for (who, id, times) in [(ada, "cog_wheel", 2), (ada, "nail", 3), (fay, "plank", 2)] {
        let recipe = s.recipe(id);
        s.act(who, PlayerCommand::CraftByHand { recipe, times });
    }
    s.steer(dora, 20, 127, false);
    s.act(ben, PlayerCommand::Mine { deposit });
    s.run(80);
    s.server(ServerCommand::Leave { player: fay });
    s.act(emil, PlayerCommand::Dismount {});
    s.act(emil, PlayerCommand::CallHorse {});
    s.steer(emil, 0, -100, true);
    s.run(10);
    while !s.game.step().is_multiple_of(STEPS_PER_TICK) {
        s.run(1);
    }
    s.act(emil, PlayerCommand::Remove { entity: touched.shaft });
    war.loose(&mut s);
    let things = Things {
        broken: broken.crucible,
        slowed: slowed.crucible,
        touched: touched.mill,
        geared,
        helped,
        without_part: hearth,
        full: bench,
        cistern,
        sorter,
    };
    (s, things)
}

/// The other kind of world has no factory game to play first.
pub fn expedition(content: Content) -> Script {
    let mut s = Script::new(content.clone());
    s.go_on_with(content);
    round(s)
}

fn round(mut s: Script) -> Script {
    use ff_api::{Arrival, Size, TripId};
    s.server(ServerCommand::Started { epoch: 1 });
    s.server(ServerCommand::OpenRound { size: Size::Duo {} });
    let item = s.content.find_item("plank").unwrap();
    let mut group = vec![];
    for (team, name) in [(0, "red"), (1, "blue")] {
        let player = s.join(name, team);
        let trip = TripId { home: 2, epoch: 1, counter: player.0 };
        group.push(Arrival { player, trip, goods: [(item, 4)].into() });
    }
    s.server(ServerCommand::TeamWants { team: TeamId(1), kinds: vec![2, 7] });
    let red = group[0].player;
    s.server(ServerCommand::Admit { group });
    assert_eq!(s.game.world.bodies().count(), 2);
    s.act(red, PlayerCommand::Pocket { item, amount: 2, out: false });
    s.act(red, PlayerCommand::DropItems { item, amount: 1 });
    assert_eq!(s.game.world.dropped().count(), 1);
    s
}

/// The same with the king's wagons on the road.
pub fn wagons(content: Content) -> Script {
    let mut s = Script::new(content.clone());
    s.content = Arc::new(content);
    s.map = Arc::new(road(&s.content));
    s.game = Game::new(s.content.clone(), s.map.clone(), 7).unwrap();
    let mut s = round(s);
    s.run(200 * STEPS_PER_SECOND);
    assert_eq!(s.game.world.wagons().len(), 3);
    s
}

/// A cart that has worn its way between two yards, and nothing else.
pub fn tracks(content: Content) -> Script {
    let mut s = Script::new(content.clone());
    s.server(ServerCommand::Started { epoch: 1 });
    let ada = s.join("Ada", 0);
    // Carts come in the second stage.
    s.buy_unlocks(ada, 0, None);
    s.end_stage(ada, 0);
    s.buy_unlocks(ada, 0, None);
    let start = s.map.start(TeamId(0));
    let at = move |x: i32, z: i32| (start.x + x * 100, start.z + z * 100);
    let route = carts(&mut s, ada, &at);
    let kind = s.transport("cart");
    let cost = s.content.transport(kind).unwrap().build_cost.clone();
    s.get_all(ada, &cost);
    s.act(ada, PlayerCommand::AssignCart { route, kind });
    // something of the most common goods, as in every kept world
    s.get(ada, s.item("plank"), 5);
    s.go_on_with(content);
    s.run(150 * STEPS_PER_SECOND);
    assert!(s.game.world.tracks_around(start, 200_000, TeamId(0)).next().is_some());
    s
}

/// The home of one team, which nobody raids.
/// A blueprint on a team's shelf.
pub fn shelf(content: Content) -> Script {
    let mut s = Script::new(content.clone());
    s.server(ServerCommand::Started { epoch: 1 });
    let ada = s.join("Ada", 0);
    let text = "factory fighter blueprint 1\nstructure timber_wall 0 0 0 0\n".to_owned();
    s.act(ada, PlayerCommand::ShareBlueprint { name: "Wall".into(), text });
    // something of the most common goods, as in every kept world
    s.get(ada, s.item("plank"), 5);
    s.go_on_with(content);
    s.run(STEPS_PER_TICK);
    assert!(s.game.world.team_blueprints(TeamId(0)).next().is_some());
    s
}

pub fn private(content: Content) -> Script {
    let mut s = Script::new(content.clone());
    s.game.make_private();
    s.server(ServerCommand::Started { epoch: 1 });
    let ada = s.join("Ada", 0);
    s.join("Bob", 0);
    let plank = s.item("plank");
    s.get(ada, plank, 5);
    s.go_on_with(content);
    s.run(STEPS_PER_TICK);
    assert_eq!(s.has(ada, plank), 5);
    let code = JoinCode::from_random(4);
    for (name, rights) in [("Cy", ff_server::Rights::ALL), ("Dee", ff_server::Rights(0))] {
        let invite = Entry::Invite { name: name.into(), code: code.clone(), rights: rights.0, until: 2_000_000_000 };
        s.game.carry_out(&invite).unwrap();
    }
    s.game
        .carry_out(&Entry::Rights { name: "Bob".into(), rights: ff_server::Rights::new(true, false, true).0 })
        .unwrap();
    assert!(s.game.is_private());
    s
}

/// One tree is down and somebody is at another. The land of the tests has none, so these are planted for this only:
/// a world remembers them by their place, whatever stands there.
pub fn woods(content: Content) -> Script {
    let mut s = Script::new(content.clone());
    s.go_on_with(content);
    s.server(ServerCommand::Started { epoch: 1 });
    let ada = s.join("Ada", 0);
    s.join("Bea", 1);
    let mut map = land(&s.content);
    let here = s.pos(ada);
    let feet = [-2000, 2000].map(|x| map.land().on_ground(here.x + x, here.z));
    feet.iter().for_each(|foot| map.plant("dead_tree", foot.x, foot.z));
    s.map = Arc::new(map);
    s.game = Game::from_sections(s.content.clone(), s.map.clone(), s.game.sections()).unwrap();
    s.act(ada, PlayerCommand::Chop { at: feet[0] });
    s.run(5 * STEPS_PER_SECOND);
    let recipe = s.recipe("plank");
    s.act(ada, PlayerCommand::CraftByHand { recipe, times: 1 });
    s.run(20 * STEPS_PER_SECOND);
    s.act(ada, PlayerCommand::Chop { at: feet[1] });
    s.run(100);
    assert_eq!(s.game.world.felled_around(here, 5000).count(), 1);
    s
}

/// A raid from another world with its raider in it, and one of this world who is still on the way back from a raid
/// that is over. The content lets a new team raid.
pub fn guests(content: Content) -> Script {
    use ff_api::{RaidSide, TripId};
    let mut s = Script::new(content.clone());
    s.server(ServerCommand::Started { epoch: 1 });
    let (ada, bea) = (s.join("Ada", 0), s.join("Bea", 0));
    let cy = s.join("Cy", 1);
    let start = s.map.start(TeamId(1));
    villages(&mut s, cy, 1, &|x, z| (start.x + x * M / 10, start.z + z * M / 10));
    s.go_on_with(content);
    s.server(ServerCommand::HourAhead { hour: 500_000, in_ticks: 400 * 20 });
    for player in [ada, bea] {
        s.act(player, PlayerCommand::SignUp { hour: 500_000 });
    }
    s.run(400 * STEPS_PER_SECOND);
    let (side, raiders) = (RaidSide::Raided {}, 2);
    s.server(ServerCommand::RaidOpens { raid: 7, hour: 500_000, team: TeamId(0), side, raiders });
    let item = s.content.find_item("plank").unwrap();
    for (counter, name) in [(1, "stays"), (2, "goes")] {
        let trip = TripId { home: 2, epoch: 1, counter };
        let goods = [(item, 5)].into();
        s.server(ServerCommand::VisitRaid { raid: 7, name: name.into(), trip, goods });
    }
    assert_eq!(s.game.world.guests().here.len(), 2);
    // Bea raids a third world, and home has just heard what she did there.
    let side = RaidSide::Raiding {};
    s.server(ServerCommand::RaidOpens { raid: 8, hour: 500_000, team: TeamId(0), side, raiders });
    s.act(bea, PlayerCommand::Cross { raid: 8 });
    s.server(ServerCommand::Depart { player: bea, home: 1, host: 3 });
    let trip = s.game.world.trips().unwrap().away(bea).unwrap().trip;
    s.server(ServerCommand::TripOpened { trip });
    s.run(300 * STEPS_PER_SECOND);
    s.server(ServerCommand::RaidCloses { raid: 8, called_off: false });
    let deeds = ff_api::Deeds { attacked: true, fell: false, walls: 3 };
    s.server(ServerCommand::RaidedThere { trip, deeds });
    assert_eq!(s.game.world.raids().late().len(), 1);
    let help = s.game.world.village_view(TeamId(1));
    assert!(help.goods.iter().any(|g| g.begun) && !help.rest.is_empty(), "goods made for a small team");
    s.run(3);
    s
}

/// A prospector who has found a lode, has heard of a vein from two places and listens again. The other team knows no
/// more than its home.
pub fn ground(content: Content) -> Script {
    // The first master work of the guild teaches to hear what lies deep, so that the team need not get far for it.
    let mut c = content.clone();
    let guild = Guild::Prospectors {};
    let work = &mut c.guilds.iter_mut().find(|g| g.guild == guild).unwrap().works[0];
    work.gift.ability = Some(Ability::DeepEar);
    let price = work.price.clone();
    let mut s = Script::new(c);
    s.server(ServerCommand::Started { epoch: 1 });
    let (ada, _) = (s.join("Ada", 0), s.join("Bea", 1));
    s.run(STEPS_PER_SECOND);
    s.act(ada, PlayerCommand::ChooseGuild { guild });
    s.get_all(ada, &price);
    s.act(ada, PlayerCommand::Guild { act: GuildAct::Work { guild, rank: 1, pick: 1 } });
    s.get(ada, s.item("star_rod"), 1);
    // something of the most common goods, as in every kept world
    s.get(ada, s.item("plank"), 5);
    let act = |act: GroundAct| PlayerCommand::Ground { act };
    let here = s.pos(ada);
    let lodes = (0..).map_while(|n| s.game.world.lode(n)).map(|d| (d.pos, d.resource));
    let (lode, resource) = lodes.min_by_key(|(p, _)| p.distance2(here)).unwrap();
    let ore = s.content.resource(resource).unwrap().item;
    s.act(ada, act(GroundAct::Seek { ore: Some(ore) }));
    s.walk(ada, lode.x + 5 * M, lode.z);
    s.act(ada, act(GroundAct::Listen {}));
    s.run(4 * STEPS_PER_SECOND);
    s.act(ada, act(GroundAct::Seek { ore: None }));
    for x in [40, 80] {
        s.walk(ada, lode.x + x * M, lode.z);
        s.act(ada, act(GroundAct::Listen {}));
        s.run(4 * STEPS_PER_SECOND);
    }
    s.act(ada, act(GroundAct::Seek { ore: Some(s.item("iron_ore")) }));
    s.go_on_with(content);
    s.act(ada, act(GroundAct::Listen {}));
    s.run(STEPS_PER_TICK);
    let w = &s.game.world;
    let known = w.team_ground(TeamId(0)).unwrap();
    assert!(known.lodes.len() == 1 && known.heard.len() > 1 && known.veins.len() > 1);
    assert!(w.listens(ada).is_some() && w.seeks(ada).is_some());
    s
}

/// Tools that were put together from parts: one that is worn and remembers, one that goes before faster ones, one whose
/// haft was changed, and the plain one of the bench.
pub fn tools(content: Content) -> Script {
    let mut s = Script::new(content.clone());
    s.server(ServerCommand::Started { epoch: 1 });
    let (ada, ben) = (s.join("Ada", 0), s.join("Ben", 0));
    s.join("Cleo", 1);
    let act = |act: CraftAct| PlayerCommand::Gear { act: GearAct::Craft { act } };
    let work = [90, 128, 128, 128, 128, 128];
    let base = |s: &Script, names: [&str; 4]| {
        let number = |id: &str| s.content.tool_parts.iter().find(|p| p.id == id).unwrap().number;
        ToolMake(names.map(number)).packed()
    };
    let make = |s: &mut Script, who, goods: &str, names: [&str; 4]| {
        let (item, base) = (s.item(goods), base(s, names));
        let cost = if base == 0 { vec![(item, 1)] } else { s.content.made(item, base).unwrap().cost() };
        s.get_all(who, &cost);
        s.act(who, act(CraftAct::Make { item, base, parts: vec![], work }));
        s.game.world.pieces(who).iter().map(|p| p.works.tag).max().unwrap()
    };
    make(&mut s, ada, "felling_hatchet", ["felling", "metal_iron", "haft_iron", "bare"]);
    let split = make(&mut s, ada, "felling_hatchet", ["splitting", "metal_copper", "haft_birch", "bind_rope"]);
    make(&mut s, ada, "miners_pick", ["breaking", "metal_iron", "haft_pine", "bare"]);
    let sickle = make(&mut s, ben, "field_sickle", ["reaping_head", "metal_copper", "haft_oak", "bind_linen"]);
    make(&mut s, ben, "digging_spade", ["digging_head", "metal_iron", "haft_oak", "bare"]);
    // The haft of the sickle is another one now, and the slower axe goes first.
    let (oak, new) = (s.item("birch_log"), base(&s, ["reaping_head", "metal_copper", "haft_birch", "bind_linen"]));
    s.get(ben, oak, 1);
    s.act(ben, act(CraftAct::Refit { piece: sickle, base: new, work }));
    s.act(ada, act(CraftAct::Wear { piece: split, on: true }));
    // something of the most common goods, as in every kept world
    let plank = s.item("plank");
    s.get(ada, plank, 5);
    s.go_on_with(content);
    s
}

/// Gear with parts, docs/plan/GEAR.md: a fitted coat that lacks a plate, a wound gauntlet, a Blending Vat with a
/// recipe and a cloud of it in the air or on the ground. Both players who had a hand in it are in the world.
pub fn gear(content: Content) -> Script {
    // The team of this script has only just begun, so every component is one of the first stage and the vat stands open.
    let mut c = content.clone();
    let first = c.find_stage("settlement").unwrap();
    c.gear.components.iter_mut().for_each(|p| p.stage = first);
    let vat = c.find_machine("blending_vat").unwrap();
    c.unlocks.iter_mut().filter(|u| u.how == How::Start).for_each(|u| u.machines.push(vat));
    let mut s = Script::new(c);
    s.server(ServerCommand::Started { epoch: 1 });
    let (ada, ben) = (s.join("Ada", 0), s.join("Ben", 0));
    // there is a second team, as in every kept world
    s.join("Cleo", 1);
    let act = |act: CraftAct| PlayerCommand::Gear { act: GearAct::Craft { act } };

    // A coat and a gauntlet with a part fitted to each: cold hammered.
    let hammered = s.content.gear.component_named("cold_hammering").unwrap().number;
    for name in ["padded_jack", "spring_gauntlet"] {
        let item = s.item(name);
        // armour is made of what it is put together from, the rest of its own goods
        match ff_combat::armour_of(&s.content, item) {
            Some((part, make)) => {
                let cost = ff_combat::Smithed::Armour { part, make }.cost(&s.content, 0).unwrap();
                s.get_all(ada, &cost);
            }
            None => s.get(ada, item, 1),
        }
        let cost = s.content.gear.component(hammered).unwrap().cost.clone();
        s.get_all(ada, &cost);
        let parts = vec![0, hammered];
        s.act(ada, act(CraftAct::Make { item, base: 0, parts, work: [90, 128, 128, 128, 128, 128] }));
    }
    let tag = |s: &Script, name: &str| {
        let item = s.item(name);
        s.game.world.pieces(ada).iter().find(|p| p.item == item).unwrap().works.tag
    };
    let gauntlet = tag(&s, "spring_gauntlet");
    for piece in [tag(&s, "padded_jack"), gauntlet] {
        s.act(ada, act(CraftAct::Wear { piece, on: true }));
    }

    // A plate of the coat stayed behind on a trip.
    s.server(ServerCommand::Depart { player: ada, home: 1, host: 2 });
    let away = s.game.world.trips().unwrap().away(ada).unwrap();
    let (trip, goods) = (away.trip, away.goods.clone());
    let mut pieces = s.game.world.taken_pieces(trip).to_vec();
    let coat = s.item("padded_jack");
    pieces.iter_mut().filter(|p| p.item == coat).for_each(|p| p.works.lost = 1);
    s.server(ServerCommand::TripOpened { trip });
    s.server(ServerCommand::CarryPieces { trip, pieces });
    s.server(ServerCommand::TripEnded { trip, goods });
    s.server(ServerCommand::Started { epoch: 2 });
    assert_eq!(s.join("Ada", 0), ada);
    assert_eq!(s.join("Ben", 0), ben);

    // Ben writes a recipe of fire, the vat makes it and Ben fills his flasks.
    let start = s.map.start(TeamId(0));
    s.machine(ben, "blending_vat", (start.x - 8000, start.z), 0);
    let vat = s.newest();
    let parts = vec![302, 0, 0, 0, 320, 330];
    let brew = |act: BrewAct| PlayerCommand::Gear { act: GearAct::Brew { act } };
    let mix = Some(Mix { parts: parts.clone() });
    s.act(ben, brew(BrewAct::Write { page: 0, name: "Ben's own".into(), mix }));
    s.act(ben, brew(BrewAct::Set { vat, page: Some(0) }));
    let mut cost = vec![(s.item("flask"), 1)];
    for part in parts.iter().filter_map(|n| s.content.gear.component(*n)) {
        cost.extend(part.cost.clone());
    }
    for (item, n) in cost {
        s.get(ben, item, n * 3);
        s.act(ben, PlayerCommand::Put { entity: vat, item, amount: n * 3 });
    }
    s.until(120, "the vat has made flasks", |s| s.game.world.brews().vats[&vat].made >= 2);
    s.act(ben, brew(BrewAct::Fill { vat, amount: 2 }));
    let flask = s.item("flask");
    let filled = s.game.world.pieces(ben).iter().find(|p| p.item == flask).unwrap().works.tag;

    // Ada winds the gauntlet, then Ben throws.
    let wind = |act: WindAct| PlayerCommand::Gear { act: GearAct::Wind { act } };
    s.act(ada, wind(WindAct::Begin { piece: gauntlet }));
    s.run(4 * STEPS_PER_SECOND);
    s.act(ben, brew(BrewAct::Throw { piece: filled, yaw: 0, pitch: -40_000 }));
    s.run(2 * STEPS_PER_SECOND);
    // something of the most common goods, as in every kept world
    let plank = s.item("plank");
    s.get(ada, plank, 5);
    s.go_on_with(content);
    s
}
