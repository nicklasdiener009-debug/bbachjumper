//! A world with easy content, and short words for what tests do in it.
#![allow(dead_code)]

use ff_api::*;
use ff_base::{Pos, Section, STEPS_PER_TICK};
use ff_building::Shape;
use ff_content::*;
use ff_factory::Factory;
use ff_terrain::Map;
use ff_world::World;
use std::path::Path;
use std::sync::Arc;

pub fn real_content() -> Content {
    Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap()
}

/// The real content where plain weapons are free, for tests about something else than making them.
pub fn plain_weapons() -> Content {
    let mut c = real_content();
    c.balance.insert("fight_weapons_are_made".into(), 0);
    // Benches have their own test.
    c.balance.insert("craft_at_bench".into(), 0);
    c
}

/// The real content, but hands make a stack of anything solid out of nothing in one tick,
/// by the recipe `~item`. Unlocks and deliveries cost a hundredth, and every second kind
/// of machine works without power. The conservation of
/// items is checked as strictly as ever: what hands make is counted. Swords wound everywhere.
pub fn easy_content(all_unlocked: bool) -> Content {
    made_easy(plain_weapons(), all_unlocked)
}

/// The real content with plate for the shoulders and the feet.
pub fn with_plate() -> Content {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
    // tests run side by side, so each has a copy of its own
    static COPIES: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = COPIES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let copy = std::env::temp_dir().join(format!("ff-armour-places-{}-{n}", std::process::id()));
    copy_all(&root, &copy);
    let items = copy.join("items/stage_2.json");
    let text = std::fs::read_to_string(&items).unwrap();
    let helm = text.lines().find(|l| l.contains("\"plate_helm\"")).unwrap();
    let more: Vec<String> =
        ["plate_pauldrons", "plate_sabatons"].map(|id| helm.replace("plate_helm", id).replace("Plate Helm", id)).into();
    let text = text.replace(helm, &format!("{helm}\n{}", more.join("\n")));
    std::fs::write(&items, text).unwrap();
    let content = Content::load(&copy).unwrap();
    std::fs::remove_dir_all(&copy).unwrap();
    made_easy(content, true)
}

fn copy_all(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let there = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_all(&entry.path(), &there);
        } else {
            std::fs::copy(entry.path(), there).unwrap();
        }
    }
}

/// The same for other content.
pub fn made_easy(mut c: Content, all_unlocked: bool) -> Content {
    c.balance.insert("fight_weapons_are_made".into(), 0);
    c.balance.insert("craft_at_bench".into(), 0);
    c.balance.insert("fight_wounds_at_home".into(), 1);
    // Only the tests of raising raise by hand.
    c.balance.insert("raise_by_hand".into(), 0);
    c.balance.insert("tools_needed".into(), 0);
    let first = c.recipes.len() as u16;
    let solid = |(_, i): &(usize, &Item)| i.form == Form::Solid;
    let free = c.items.iter().enumerate().filter(solid).map(|(n, i)| Recipe {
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
    // Later machines are left out, so that the others keep their place in this draw.
    c.machines
        .iter_mut()
        .filter(|m| {
            ![
                "millpond_wheel",
                "deep_shaft",
                "fractionating_tower",
                "pattern_loom",
                "clockwork_assembler",
                "stud_fold",
                "trencher_table",
            ]
            .contains(&m.id.as_str())
        })
        .step_by(2)
        .for_each(|m| m.power_w = 0);
    // Tests work the shaping bench without drive, wherever it stands in the list.
    c.machines.iter_mut().filter(|m| m.id == "shaping_bench").for_each(|m| m.power_w = 0);
    // So that shaft networks are soon overloaded.
    c.machines.iter_mut().for_each(|m| m.generates_w /= 10);
    let all = first..c.recipes.len() as u16;
    for u in &mut c.unlocks {
        if u.how == How::Start {
            u.recipes.extend(all.clone().map(RecipeId));
        }
        if all_unlocked {
            u.how = How::Start;
        }
        u.cost.iter_mut().for_each(|(_, n)| *n = n.div_ceil(100));
    }
    c.stages.iter_mut().flat_map(|s| &mut s.delivery).for_each(|(_, n)| *n = n.div_ceil(100));
    c
}

pub fn world(c: Content) -> World {
    let c = Arc::new(c);
    let map = Arc::new(Map::test_map(&c));
    World::new(c, map, 7).unwrap()
}

pub fn loaded(w: &World, sections: &[Section]) -> Result<World, String> {
    World::from_sections(w.content().clone(), w.map().clone(), sections)
}

pub fn started(epoch: u32) -> Command {
    Command::Server { command: ServerCommand::Started { epoch } }
}
pub fn join(name: &str, team: u16) -> Command {
    Command::Server { command: ServerCommand::Join { name: name.into(), team: TeamId(team) } }
}
pub fn leave(player: PlayerId) -> Command {
    Command::Server { command: ServerCommand::Leave { player } }
}
pub fn stand() -> PlayerCommand {
    PlayerCommand::Move { right: Axis::default(), forward: Axis::default(), turn: 0, jump: false, sprint: false }
}

pub fn port(entity: EntityId, port: u8) -> PortRef {
    PortRef { entity, port }
}

pub fn kind(c: &Content, id: &str) -> BuildKind {
    let machine = c.find_machine(id).map(|id| BuildKind::Machine { id });
    let junction = c.find_transport(id).map(|id| {
        if ff_animals::is_mount(c, id) {
            BuildKind::Vehicle { id }
        } else {
            BuildKind::Junction { id }
        }
    });
    machine
        .or(junction)
        .or(c.find_structure(id).map(|id| BuildKind::Structure { id }))
        .unwrap_or_else(|| panic!("{id}"))
}

pub fn size(c: &Content, kind: &BuildKind) -> Option<Pos> {
    match *kind {
        BuildKind::Machine { id } => c.machine(id).map(|m| m.size),
        BuildKind::Junction { id } => c.transport(id).map(|t| t.size),
        BuildKind::Structure { id } => c.structure(id).map(|s| s.size),
        BuildKind::Vehicle { .. } => Some(Pos::new(1400, 2400, 1400)),
    }
}

/// The points for a line that leaves each port straight ahead and goes around the machines
/// it joins, as a player would draw it. When nothing works, the straight way.
pub fn way(w: &World, kind: TransportId, from: PortRef, to: PortRef) -> Vec<Pos> {
    let c = w.content();
    let end = |p| w.building().port(c, p);
    let (Some(a), Some(b), Some(built)) = (end(from), end(to), w.building().get(from.entity)) else { return vec![] };
    let ahead = |p: Port| p.pos.plus(Pos::new(p.out.x * 1000, 0, p.out.z * 1000));
    let (p, q) = (ahead(a), ahead(b));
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
    let good = |via: &Vec<Pos>| w.building().plan_line(c, &**w.map(), built.team, kind, from, to, via).is_ok();
    ways.into_iter().find(good).unwrap_or_default()
}

/// The lowest floor on which something can stand here without the land coming through.
pub fn floor(w: &World, size: Pos, x: i32, z: i32, turn: u8) -> Pos {
    let space = Box3::standing(Pos::new(x, 0, z), size, turn);
    let every = |low: i32, high: i32| (low..high).step_by(500).chain([high]);
    let places = every(space.low.x, space.high.x).flat_map(|x| every(space.low.z, space.high.z).map(move |z| (x, z)));
    let heights = places.map(|(x, z)| w.map().height(x, z));
    Pos::new(x, heights.max().unwrap(), z)
}

/// Every command goes through here. A refused one must leave no trace.
pub fn act(w: &mut World, command: &Command) -> Result<Option<PlayerId>, Refusal> {
    let before = w.sections();
    w.take_events();
    w.take_changes();
    let answer = w.apply(command);
    if let Err(why) = &answer {
        assert!(w.sections() == before, "{command:?} was refused with {why:?}, but changed something");
        assert!(w.take_events().is_empty() && w.take_changes().is_empty(), "{command:?}");
    }
    answer
}

pub struct Game {
    pub w: World,
    pub me: PlayerId,
}

impl Game {
    pub fn new(c: Content) -> Self {
        Self::on(world(c))
    }

    pub fn on(mut w: World) -> Self {
        w.apply(&started(1)).unwrap();
        let me = w.apply(&join("Ada", 0)).unwrap().unwrap();
        Self { w, me }
    }
    pub fn join(&mut self, name: &str, team: u16) -> PlayerId {
        self.w.apply(&join(name, team)).unwrap().unwrap()
    }

    pub fn item(&self, id: &str) -> ItemId {
        self.w.content().find_item(id).unwrap_or_else(|| panic!("{id}"))
    }
    pub fn recipe(&self, id: &str) -> RecipeId {
        self.w.content().find_recipe(id).unwrap_or_else(|| panic!("{id}"))
    }
    pub fn line(&self, id: &str) -> TransportId {
        self.w.content().find_transport(id).unwrap_or_else(|| panic!("{id}"))
    }
    pub fn unlock(&self, id: &str) -> UnlockId {
        self.w.content().find_unlock(id).unwrap_or_else(|| panic!("{id}"))
    }
    pub fn pos(&self) -> Pos {
        self.w.players().get(self.me).unwrap().pos
    }
    pub fn has(&self, id: &str) -> u32 {
        self.w.players().get(self.me).unwrap().bag.count(self.item(id))
    }
    pub fn inside(&self, entity: EntityId, id: &str) -> u32 {
        let (view, item) = (self.w.factory().view(self.w.content(), entity).unwrap(), self.item(id));
        view.inside.iter().find(|s| s.item == item).map_or(0, |s| s.amount)
    }

    pub fn run(&mut self, steps: u32) {
        (0..steps).for_each(|_| self.w.advance());
    }
    pub fn try_as(&mut self, player: PlayerId, command: PlayerCommand) -> Result<(), Refusal> {
        act(&mut self.w, &Command::Player { player, command }).map(|_| ())
    }
    pub fn attempt(&mut self, command: PlayerCommand) -> Result<(), Refusal> {
        self.try_as(self.me, command)
    }
    pub fn act(&mut self, command: PlayerCommand) {
        let text = format!("{command:?}");
        self.attempt(command).unwrap_or_else(|e| panic!("{text}: {e:?} at {:?}", self.pos()));
    }

    /// With easy content: gets a stack of each.
    pub fn conjure(&mut self, items: &[&str]) {
        for id in items {
            let recipe = self.recipe(&format!("~{id}"));
            self.act(PlayerCommand::CraftByHand { recipe, times: 1 });
            self.run(STEPS_PER_TICK as u32);
        }
    }

    /// Makes a Millcap Bite and eats it: only the small build where the sizes differ.
    pub fn shrink(&mut self) {
        self.conjure(&["millcap_bite"]);
        let item = self.w.content().find_item("millcap_bite").unwrap();
        self.act(PlayerCommand::Eat { item });
    }

    pub fn try_place(&mut self, id: &str, x: i32, z: i32, turn: u8) -> Result<EntityId, Refusal> {
        let kind = kind(self.w.content(), id);
        let pos = floor(&self.w, size(self.w.content(), &kind).unwrap(), x, z, turn);
        self.attempt(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(turn) })?;
        // Where things are raised by hand, this player does all of it.
        let Some(&outline) = self.w.outlines().keys().next_back() else { return Ok(self.newest()) };
        let from = self.pos();
        while self.w.outlines().contains_key(&outline) {
            match self.attempt(PlayerCommand::Raise { outline }) {
                Err(Refusal::TooFar {}) => {
                    let (at, step) = (self.pos(), |far: i32| far.clamp(-1000, 1000));
                    self.walk(at.x + step(x - at.x), at.z + step(z - at.z));
                }
                answer => answer?,
            }
        }
        self.walk(from.x, from.z);
        Ok(outline)
    }
    pub fn place(&mut self, id: &str, x: i32, z: i32, turn: u8) -> EntityId {
        self.try_place(id, x, z, turn).unwrap_or_else(|e| panic!("{id}: {e:?}"))
    }
    pub fn connect(&mut self, id: &str, from: PortRef, to: PortRef) -> EntityId {
        let kind = self.line(id);
        let via = way(&self.w, kind, from, to);
        self.act(PlayerCommand::PlaceLine { kind, from, to, via });
        self.newest()
    }
    pub fn newest(&self) -> EntityId {
        self.w.building().all().last().unwrap().0
    }

    /// Walks straight there, to within a few centimetres, and stands still.
    pub fn walk(&mut self, x: i32, z: i32) {
        for _ in 0..60 * 200 {
            let (dx, dz) = (x - self.pos().x, z - self.pos().z);
            let most = dx.abs().max(dz.abs());
            if most < 100 {
                self.act(stand());
                self.run(1);
                return;
            }
            let part = |d: i32| Axis::new((i64::from(d) * 127 / i64::from(most)) as i8);
            let command =
                PlayerCommand::Move { right: part(dx), forward: part(dz), turn: 0, jump: false, sprint: true };
            self.w.apply(&Command::Player { player: self.me, command }).unwrap();
            self.run(1);
        }
        let mut near = vec![];
        ff_api::Solids::solids(self.w.building(), &ff_players::body(self.pos(), 3), &mut |b| near.push(*b));
        panic!("stuck at {:?} on the way to {x}, {z}: {near:?}", self.pos());
    }

    /// The nearest place in the ground with this item, not counting the mines.
    pub fn deposit(&self, item: ItemId) -> Option<(DepositId, Pos)> {
        let c = self.w.content();
        let fits = |r: ResourceId| c.resource(r).unwrap().item == item;
        let above = |p: Pos| ff_api::Ground::storey(&**self.w.map(), p) == 0;
        let all = self.w.map().deposits().filter(|(_, d)| fits(d.resource) && above(d.pos)).map(|(id, d)| (id, d.pos));
        all.min_by_key(|(_, pos)| pos.distance2(self.pos()))
    }

    pub fn assert_balanced(&self) {
        assert_eq!(self.w.imbalance(), []);
    }
}

/// Copies of all sites, fed only with what a client gets.
pub struct Mirror {
    copy: Factory,
    ticks: Vec<u64>,
}

impl Mirror {
    pub fn new(w: &World) -> Self {
        let sites = w.map().sites();
        Self { copy: Factory::new(w.content(), sites), ticks: vec![0; sites.into()] }
    }
    /// Begins with the sites as they are now.
    pub fn start(&mut self, w: &World) {
        for site in (0..w.map().sites()).map(SiteId) {
            let mut bytes = vec![];
            w.factory().write_site(site, &mut bytes);
            self.copy.read_site(w.content(), site, &mut ff_base::Reader::new(&bytes)).unwrap();
            self.ticks[usize::from(site.0)] = w.tick();
        }
    }
    fn run_to(&mut self, c: &Content, site: SiteId, tick: u64) {
        let now = &mut self.ticks[usize::from(site.0)];
        assert!(*now <= tick, "a change comes too late");
        while *now < tick {
            self.copy.tick_site(c, site);
            *now += 1;
        }
    }
    /// Carries out the changes, catches up with the world and compares.
    pub fn follow(&mut self, w: &World, changes: Vec<(SiteId, u64, SiteChange)>) {
        for (site, tick, change) in changes {
            self.run_to(w.content(), site, tick);
            self.copy.change(w.content(), site, &change).unwrap_or_else(|e| panic!("{change:?}: {e:?}"));
        }
        for site in (0..w.map().sites()).map(SiteId) {
            self.run_to(w.content(), site, w.tick());
            let (mut mine, mut theirs) = (vec![], vec![]);
            self.copy.write_site(site, &mut mine);
            w.factory().write_site(site, &mut theirs);
            assert!(mine == theirs, "the copy of {site:?} differs at tick {}", w.tick());
        }
    }
}

pub fn machine_of(w: &World, entity: EntityId) -> Option<MachineId> {
    match &w.building().get(entity)?.shape {
        Shape::Block { kind: BuildKind::Machine { id }, .. } => Some(*id),
        _ => None,
    }
}

/// Every skill can be learned at once, after having made one thing.
pub fn skilled(c: &mut Content) {
    (1..=ff_content::RANKS).for_each(|n| _ = c.balance.insert(format!("skill_rank_{n}"), 0));
    c.skills.iter_mut().for_each(|s| (s.stage, s.rank, s.needs) = (1, 1, vec![]));
}
/// Somebody at home makes a thing and learns these skills.
pub fn learns(w: &mut World, player: PlayerId, skills: &[&str]) {
    let recipe = w.content().find_recipe("~peg").unwrap();
    act(w, &Command::Player { player, command: PlayerCommand::CraftByHand { recipe, times: 1 } }).unwrap();
    (0..STEPS_PER_TICK).for_each(|_| w.advance());
    for id in skills {
        let skill = w.content().skills.iter().find(|s| s.id == *id).unwrap_or_else(|| panic!("{id}")).number;
        act(w, &Command::Player { player, command: PlayerCommand::SetSkill { skill, on: true } }).unwrap();
    }
}

pub fn tool_part<'a>(c: &'a Content, id: &str) -> &'a ToolPart {
    c.tool_parts.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("{id}"))
}

/// The goods and first parts of a tool of a head, metal, haft and binding with these names.
pub fn tool(c: &Content, names: [&str; 4]) -> (ItemId, u32) {
    let kind = tool_part(c, names[0]).tools[0];
    (c.tool_goods(kind).unwrap(), ToolMake(names.map(|n| tool_part(c, n).number)).packed())
}

/// Every part of a tool can be had from the start.
pub fn all_tool_parts(c: &mut Content) {
    let first = c.stages.iter().min_by_key(|s| s.order).unwrap().id.clone();
    let first = c.find_stage(&first).unwrap();
    c.tool_parts.iter_mut().for_each(|p| p.stage = first);
}
