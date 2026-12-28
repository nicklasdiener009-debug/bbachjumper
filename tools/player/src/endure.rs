//! Many days of a growing factory by the rules of the server, without a clock.
//!
//!     ff-endure [--grow DAYS] [--hold DAYS] [--players N] [--modules N]
//!     ff-endure --serve SECONDS [--players N] [--modules N] [--bad-lines]
//!
//! With `--serve` the factory is built once and then measured on the real server, see `serve.rs`.
//!
//! For the first days every player builds more modules a day: a lodge, two benches, a chest and a
//! horse mill, joined by belts and shafts. For the other days the factory keeps its size, while
//! the players do all the rest: they empty chests, feed horses, make things by hand, tear lines
//! and chests down and build them again, leave and come back. So whatever still grows then
//! is something the world doesn't clean up.
//!
//! One JSON object a line for each day. Once a day the world is also written and read again:
//! both must be the same, still so a while later, and no item may be missing.
//!
//! The content is the real one, except that hands make goods out of nothing (and turn pegs into
//! nothing), that fuel lasts longer and that chests hold more, so that a few players can serve a large factory.

use ff_api::{BuildKind, Command, EntityId, PlayerCommand, PlayerId, PortRef, QuarterTurn, ServerCommand, TeamId};
use ff_base::{Pos, STEPS_PER_SECOND, STEPS_PER_TICK};
use ff_building::Shape;
use ff_content::{Content, Form, How, ItemId, Recipe, RecipeId, TransportId};
use ff_player::legs::Legs;
use ff_terrain::{Land, Map, Pack, PackDeposit, Site, TILE_MM};
use ff_world::World;
use serde_json::json;
use std::sync::Arc;
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_millis(50);
const DAY: u64 = 24 * 3600 * STEPS_PER_SECOND;
/// Between two rounds through the factory.
const ROUND: u64 = 2 * 3600 * STEPS_PER_SECOND;
/// Fuel lasts so many times longer, and a chest holds so many times more.
const LASTS: u32 = 10;
/// Room of a module from west to east and from south to north.
const WIDE: i32 = 44_000;
const LONG: i32 = 40_000;
/// The lane between the machines of a module, and where in it a player reaches the lodge, the
/// first bench and the horses, and where the second bench and the chest.
const LANE: i32 = 25_000;
const SOUTH: i32 = 13_000;
const NORTH: i32 = 29_500;
/// What a module is made of, and where.
const PARTS: [(&str, i32, i32); 5] = [
    ("foresters_lodge", 20_000, 7000),
    ("shaping_bench", 20_000, 17_000),
    ("shaping_bench", 20_000, 26_000),
    ("chest", 20_000, 33_000),
    ("horse_mill", 32_500, 8000),
];
const LODGE: usize = 0;
const PLANKS: usize = 1;
const PEGS: usize = 2;
const CHEST: usize = 3;
const MILL: usize = 4;

mod serve;

type Done<T = ()> = Result<T, String>;

fn content() -> Done<Content> {
    let mut c = ff_client_core::content()?;
    // It measures a large factory, not the players who raise it.
    c.balance.insert("raise_by_hand".into(), 0);
    c.balance.insert("tools_needed".into(), 0);
    // Nor how they fare at night: its players stand about for days, and would be struck down and wake elsewhere.
    c.balance.insert("stray_most_per_player".into(), 0);
    c.balance.insert("wolf_every_seconds".into(), 0);
    c.balance.insert("boar_charge_mm".into(), 0);
    c.balance.insert("stag_charge_mm".into(), 0);
    let first = c.recipes.len();
    let solid = |(_, i): &(usize, &ff_content::Item)| i.form == Form::Solid;
    let by_hand = |id: String, inputs, outputs, stage| Recipe {
        id,
        stage,
        machines: vec![],
        inputs,
        outputs,
        ticks: 1,
        by_hand: true,
        hand_at: None,
        power_w: None,
        region: None,
        from_mm: None,
    };
    let mut more: Vec<Recipe> = vec![];
    for (n, i) in c.items.iter().enumerate().filter(solid) {
        more.push(by_hand(format!("~{}", i.id), vec![], vec![(ItemId(n as u16), i.stack)], i.stage));
        more.push(by_hand(format!("~~{}", i.id), vec![(ItemId(n as u16), 100)], vec![], i.stage));
    }
    // They are found by halving the list, so it stays in order.
    more.sort_by(|a, b| a.id.cmp(&b.id));
    c.recipes.extend(more);
    for u in &mut c.unlocks {
        if u.how == How::Start {
            u.recipes.extend((first..c.recipes.len()).map(|r| RecipeId(r as u16)));
        }
        u.how = How::Start;
    }
    c.machines.iter_mut().flat_map(|m| &mut m.fuels).for_each(|f| f.ticks *= LASTS);
    c.machines.iter_mut().filter(|m| m.id == "chest").for_each(|m| m.slots *= LASTS as u16);
    Ok(c)
}

/// The south-west corner of the first module: the middle of the land is at 0.
fn corner(players: i32, modules: i32) -> (i32, i32) {
    (-WIDE * players / 2, -LONG * modules / 2)
}

/// Flat land with a grove for each module, four sites for each player and a start for each player.
fn flat_map(c: &Content, players: i32, modules: i32) -> Done<Map> {
    let (wide, long) = (WIDE * players, LONG * modules);
    let side = (wide.max(long) + 2 * LONG) / TILE_MM + 1;
    let mut pack = Pack::bare(Land::made_up(side as usize, |_, _| 0));
    let (x0, z0) = corner(players, modules);
    // Whole modules only, because no line may cross from one site to the next.
    let (w, l) = (WIDE, LONG * ((modules + 3) / 4));
    let site = |i: i32, x, z| Site { id: format!("site_{i}"), kind: 0, region: 0, x, z, radius_m: 500 };
    pack.site_kinds = vec!["ore".into()];
    pack.sites =
        (0..players * 4).map(|n| site(n, x0 + n % players * w + w / 2, z0 + n / players * l + l / 2)).collect();
    pack.starts = vec![0; players as usize];
    pack.resources = vec!["oak_log_grove".into()];
    pack.deposits = (0..players * modules)
        .map(|n| {
            let (x, z) = (n % players * WIDE + 20_000, n / players * LONG + 7000);
            let site = (z / l * players + x / w) as u16;
            PackDeposit { resource: 0, purity_pct: 100, site, x: x0 + x, z: z0 + z }
        })
        .collect();
    Map::new(c, pack).map_err(|e| format!("the map: {e}"))
}

struct Player {
    id: PlayerId,
    /// The parts of each module, and the belt into its chest.
    modules: Vec<([EntityId; 5], EntityId)>,
}

struct Crew {
    world: World,
    corner: (i32, i32),
    all: Vec<Player>,
    /// Computing time of the ticks of this day, and the longest one.
    took: Duration,
    worst: Duration,
    events: u64,
}

impl Crew {
    fn act(&mut self, i: usize, command: PlayerCommand) -> Done {
        let player = self.all[i].id;
        let what = Command::Player { player, command };
        self.world.apply(&what).map(|_| ()).map_err(|e| format!("player {i}: {what:?}: {e:?}"))
    }

    fn run(&mut self, steps: u64) {
        for _ in 0..steps / STEPS_PER_TICK {
            let begin = Instant::now();
            (0..STEPS_PER_TICK).for_each(|_| self.world.advance());
            let took = begin.elapsed();
            self.took += took;
            self.worst = self.worst.max(took);
            // The server sends these away each tick.
            self.events += self.world.take_events_with_audience().len() as u64;
            self.world.take_changes();
        }
    }

    /// Everybody goes to the same place in a module of their own column.
    fn go(&mut self, module: usize, place: i32) -> Done {
        let z = self.corner.1 + module as i32 * LONG + place;
        let x = |i: usize| self.corner.0 + i as i32 * WIDE + LANE;
        let mut legs: Vec<Legs> = (0..self.all.len()).map(|i| Legs::to(f64::from(x(i)), f64::from(z), 500.0)).collect();
        for _ in 0..DAY / STEPS_PER_TICK {
            for (i, legs) in legs.iter_mut().enumerate() {
                let (id, players) = (self.all[i].id, self.world.players());
                let (p, m) = (players.get(id).ok_or("nobody there")?, players.motion(id).ok_or("nobody there")?);
                let keys = legs.step(p.pos, p.input.turn, m.up == 0, TICK);
                self.act(i, keys)?;
            }
            self.run(STEPS_PER_TICK);
            if legs.iter().all(Legs::arrived) {
                return Ok(());
            }
        }
        Err(format!("no way to module {module}"))
    }

    fn item(&self, id: &str) -> Done<ItemId> {
        self.world.content().find_item(id).ok_or(format!("{id} is unknown"))
    }

    fn has(&self, i: usize, item: ItemId) -> u32 {
        self.world.players().get(self.all[i].id).map_or(0, |p| p.bag.count(item))
    }

    /// Everybody makes this by hand until they have enough.
    fn conjure(&mut self, id: &str, least: u32) -> Done {
        let (item, recipe) = (self.item(id)?, self.world.content().find_recipe(&format!("~{id}")).ok_or("no recipe")?);
        for _ in 0..100 {
            let poor: Vec<usize> = (0..self.all.len()).filter(|i| self.has(*i, item) < least).collect();
            if poor.is_empty() {
                return Ok(());
            }
            for i in poor {
                self.act(i, PlayerCommand::CraftByHand { recipe, times: 1 })?;
            }
            self.run(2 * STEPS_PER_TICK);
        }
        Err(format!("hands can't make enough {id}"))
    }

    fn newest(&self) -> Done<EntityId> {
        self.world.building().last().map(|(e, _)| e).ok_or("nothing stands".into())
    }

    fn place(&mut self, i: usize, module: usize, part: usize) -> Done<EntityId> {
        let (id, x, z) = PARTS[part];
        let id = self.world.content().find_machine(id).ok_or(format!("{id} is unknown"))?;
        let pos = Pos::new(self.corner.0 + i as i32 * WIDE + x, 0, self.corner.1 + module as i32 * LONG + z);
        self.act(i, PlayerCommand::Place { kind: BuildKind::Machine { id }, pos, turn: QuarterTurn::default() })?;
        self.newest()
    }

    fn line(&mut self, i: usize, kind: &str, a: (EntityId, u8), b: (EntityId, u8)) -> Done<EntityId> {
        let kind = self.world.content().find_transport(kind).ok_or(format!("{kind} is unknown"))?;
        let (from, to) = (PortRef { entity: a.0, port: a.1 }, PortRef { entity: b.0, port: b.1 });
        let via = self.way(kind, from, to);
        self.act(i, PlayerCommand::PlaceLine { kind, from, to, via })?;
        self.newest()
    }

    /// Straight out of each port, and around the corners between them.
    fn way(&self, kind: TransportId, from: PortRef, to: PortRef) -> Vec<Pos> {
        let (c, built) = (self.world.content(), self.world.building());
        let (Some(a), Some(b), Some(first)) = (built.port(c, from), built.port(c, to), built.get(from.entity)) else {
            return vec![];
        };
        let p = a.pos.plus(Pos::new(a.out.x * 1000, 0, a.out.z * 1000));
        let q = b.pos.plus(Pos::new(b.out.x * 1000, 0, b.out.z * 1000));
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
        let good = |via: &Vec<Pos>| built.plan_line(c, &**self.world.map(), first.team, kind, from, to, via).is_ok();
        ways.into_iter().find(good).unwrap_or_default()
    }

    fn supplies(&mut self) -> Done {
        for id in ["plank", "peg", "rope", "nail", "iron_strap", "timber_beam", "iron_bar", "fodder"] {
            self.conjure(id, if id == "plank" { 150 } else { 60 })?;
        }
        Ok(())
    }

    fn build(&mut self, module: usize) -> Done {
        self.go(module, SOUTH)?;
        self.supplies()?;
        for i in 0..self.all.len() {
            let mut e = [EntityId(0); 5];
            for (part, e) in e.iter_mut().enumerate() {
                *e = self.place(i, module, part)?;
            }
            self.line(i, "belt_1", (e[LODGE], 0), (e[PLANKS], 0))?;
            self.line(i, "belt_1", (e[PLANKS], 1), (e[PEGS], 0))?;
            let last = self.line(i, "belt_1", (e[PEGS], 1), (e[CHEST], 0))?;
            self.line(i, "shaft_1", (e[MILL], 1), (e[LODGE], 2))?;
            self.line(i, "shaft_1", (e[LODGE], 1), (e[PLANKS], 2))?;
            self.line(i, "shaft_1", (e[PLANKS], 3), (e[PEGS], 3))?;
            self.choose(i, e[PLANKS], "plank")?;
            self.all[i].modules.push((e, last));
        }
        self.feed(module)?;
        self.go(module, NORTH)?;
        for i in 0..self.all.len() {
            self.choose(i, self.all[i].modules[module].0[PEGS], "peg")?;
        }
        Ok(())
    }

    fn choose(&mut self, i: usize, entity: EntityId, recipe: &str) -> Done {
        let recipe = self.world.content().find_recipe(recipe);
        self.act(i, PlayerCommand::SetRecipe { entity, recipe })
    }

    fn feed(&mut self, module: usize) -> Done {
        let item = self.item("fodder")?;
        self.conjure("fodder", 50)?;
        for i in 0..self.all.len() {
            let entity = self.all[i].modules[module].0[MILL];
            let there = self.inside(entity, item);
            if there < 50 {
                self.act(i, PlayerCommand::Put { entity, item, amount: 50 - there })?;
            }
        }
        Ok(())
    }

    fn inside(&self, entity: EntityId, item: ItemId) -> u32 {
        let all = self.world.factory().contents(self.world.content(), entity);
        all.iter().filter(|s| s.item == item).map(|s| s.amount).sum()
    }

    /// Everybody empties the chest, throws the pegs away and feeds the horses. In every
    /// `renew`th module the chest and its belt are torn down and built again.
    fn serve(&mut self, module: usize, renew: bool) -> Done {
        self.go(module, SOUTH)?;
        self.feed(module)?;
        self.go(module, NORTH)?;
        let peg = self.item("peg")?;
        let away = self.world.content().find_recipe("~~peg").ok_or("no recipe")?;
        for i in 0..self.all.len() {
            let entity = self.all[i].modules[module].0[CHEST];
            while self.inside(entity, peg) > 0 {
                let amount = self.inside(entity, peg).min(1000);
                self.act(i, PlayerCommand::Take { entity, item: peg, amount })?;
                let times = u16::try_from(self.has(i, peg) / 100).unwrap_or(1);
                if times > 0 {
                    self.act(i, PlayerCommand::CraftByHand { recipe: away, times })?;
                    self.run((u64::from(times) + 2) * STEPS_PER_TICK);
                }
            }
        }
        if renew {
            self.supplies()?;
            for i in 0..self.all.len() {
                let (mut e, last) = self.all[i].modules[module];
                self.act(i, PlayerCommand::Remove { entity: last })?;
                self.act(i, PlayerCommand::Remove { entity: e[CHEST] })?;
                e[CHEST] = self.place(i, module, CHEST)?;
                let last = self.line(i, "belt_1", (e[PEGS], 1), (e[CHEST], 0))?;
                self.all[i].modules[module] = (e, last);
            }
        }
        Ok(())
    }

    /// Writes the world as the server does and reads it again. Gives the size and the time to write it.
    fn save(&mut self) -> Done<(usize, Duration)> {
        let begin = Instant::now();
        let sections = self.world.sections();
        let took = begin.elapsed();
        let bytes = sections.iter().map(|s| s.bytes.len()).sum();
        let (content, map) = (self.world.content().clone(), self.world.map().clone());
        let mut copy = World::from_sections(content, map, &sections).map_err(|e| format!("the save: {e:?}"))?;
        // Ten seconds later both are still the same.
        for _ in 0..10 * STEPS_PER_SECOND {
            copy.advance();
        }
        self.run(10 * STEPS_PER_SECOND);
        if copy.sections() != self.world.sections() {
            return Err("the world goes on differently after loading".into());
        }
        let wrong = self.world.imbalance();
        if wrong.is_empty() {
            Ok((bytes, took))
        } else {
            Err(format!("items are wrong: {wrong:?}"))
        }
    }

    fn day(&mut self, day: u64, new: usize) -> Done {
        let end = self.world.step() + DAY;
        (self.took, self.worst, self.events) = (Duration::ZERO, Duration::ZERO, 0);
        for _ in 0..new {
            self.build(self.all[0].modules.len())?;
        }
        let mut rounds = 0;
        while self.world.step() + ROUND <= end {
            let next = self.world.step() + ROUND;
            for module in 0..self.all[0].modules.len() {
                self.serve(module, (module as u64 + day + rounds).is_multiple_of(5))?;
            }
            // Somebody leaves and comes back.
            let i = (rounds as usize) % self.all.len();
            let player = self.all[i].id;
            for command in [ServerCommand::Leave { player }, join(i)] {
                self.world.apply(&Command::Server { command }).map_err(|e| format!("{e:?}"))?;
            }
            rounds += 1;
            self.run(next.saturating_sub(self.world.step()));
        }
        self.run(end.saturating_sub(self.world.step()));
        let (bytes, writing) = self.save()?;
        let c = self.world.content();
        let machines: Vec<EntityId> = {
            let all = self.world.building().all();
            all.filter(|(_, b)| matches!(b.shape, Shape::Block { .. })).map(|(e, _)| e).collect()
        };
        let running = machines.iter().filter_map(|e| self.world.factory().view(c, *e));
        let running = running.filter(|v| v.progress.is_some_and(|p| p < 1000)).count();
        let ticks = DAY / STEPS_PER_TICK;
        println!(
            "{}",
            json!({
                "day": day, "machines": machines.len(), "running": running, "things": self.world.building().all().count(),
                "rounds": rounds, "newest thing": self.newest()?.0, "events": self.events,
                "memory_kb": memory()?, "save_bytes": bytes, "save_ms": writing.as_secs_f64() * 1000.0,
                "tick_us": self.took.as_secs_f64() * 1e6 / ticks as f64, "worst_tick_ms": self.worst.as_secs_f64() * 1000.0,
            })
        );
        Ok(())
    }
}

/// What this program holds in memory now, in kB.
fn memory() -> Done<u64> {
    let all = std::fs::read_to_string("/proc/self/status").map_err(|e| e.to_string())?;
    let line = all.lines().find_map(|l| l.strip_prefix("VmRSS:")).ok_or("no memory line")?;
    line.split_whitespace().next().and_then(|n| n.parse().ok()).ok_or("no number".into())
}

fn join(i: usize) -> ServerCommand {
    // Teams have at most four players.
    ServerCommand::Join { name: format!("p{i}"), team: TeamId(i as u16) }
}

fn play() -> Done {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let count = |key: &str, else_: u64| match words.iter().position(|w| w == key) {
        Some(i) => words.get(i + 1).and_then(|w| w.parse().ok()).ok_or(format!("{key} needs a number")),
        None => Ok(else_),
    };
    let (grow, hold, players) = (count("--grow", 5)?, count("--hold", 5)?, count("--players", 5)?);
    let modules = count("--modules", 10)?;
    let c = content()?;
    // With `--serve SECONDS` the factory is only built, and then played on the real server.
    let seconds = count("--serve", 0)?;
    let days = if seconds > 0 { 1 } else { grow };
    let size = (players as i32, (days * modules).max(4) as i32);
    let map = flat_map(&c, size.0, size.1)?;
    let mut world = World::new(Arc::new(c), Arc::new(map), 1)?;
    let begin = Command::Server { command: ServerCommand::Started { epoch: 1 } };
    world.apply(&begin).map_err(|e| format!("{e:?}"))?;
    let mut all = vec![];
    for i in 0..players as usize {
        let id =
            world.apply(&Command::Server { command: join(i) }).map_err(|e| format!("{e:?}"))?.ok_or("no player")?;
        all.push(Player { id, modules: vec![] });
    }
    let mut crew =
        Crew { world, corner: corner(size.0, size.1), all, took: Duration::ZERO, worst: Duration::ZERO, events: 0 };
    if seconds > 0 {
        for module in 0..modules as usize {
            crew.build(module)?;
        }
        let bad_lines = words.iter().any(|w| w == "--bad-lines");
        return serve::serve(crew.world, players as usize, seconds, bad_lines);
    }
    for day in 1..=grow + hold {
        crew.day(day, if day <= grow { modules as usize } else { 0 })?;
    }
    Ok(())
}

fn main() {
    if let Err(e) = play() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
