//! The running game, as it is handed out to be drawn.

use ff_api::{Axis, BuildKind, EntityId, Event, Ground, PlayerCommand, PortRef, QuarterTurn};
use ff_base::Pos;
use ff_client_core::{content, Client, Note};
use ff_content::{Flow, PortKind};
use ff_drawing::{Kind, Table, Vec3};
use ff_game::{cover, Drawing, FfCover, Hears, Listening};
use ff_terrain::{Block, Blocks, Map, Pack};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A machine at work, whose arm says so: 16 times `Sign::Works` and nothing more.
const WORKS: f32 = 16.0;
const FRAME: u64 = 16_667;
const MARKS: &str = "model belt_1
model chest
model belt_leg
model hearth
port_belt_in_1 0 1 -2.5
way_in_1_1 0 1 -1 wait
way_in_1_2 0 1.1 0 at 0.4 hot 1
port_belt_out_1 0 1 2.5
fire_1 0 1.12 -0.95
model timber_wall
model horse_mill
model shaft_1
model shaft_leg
model riding_horse
model cargo_rope
model timber_door
model pipe_1
model kiln
model cistern
gauge_1 3 1 0 high 4
model gauge
model charcoal_clamp
states banked burning drawn
model machine_foot
model machine_post
model tier_mark_1
model tier_mark_2
model tier_mark_0
model part_mark_tool
model part_mark_mount
";

struct Game {
    client: Client,
    drawing: Drawing,
    /// What an engine has after all batches so far.
    rows: BTreeMap<(u32, u32, i32, i32), Vec<ff_drawing::Row>>,
}

impl Game {
    fn new() -> Self {
        let mut content = content().unwrap();
        // Nobody lays shafts here.
        content.machines.iter_mut().for_each(|m| m.power_w = 0);
        Self::with(content)
    }

    fn with(content: ff_content::Content) -> Self {
        let client = Client::offline(Arc::new(content));
        Self { client, drawing: Drawing::new(MARKS).unwrap(), rows: BTreeMap::new() }
    }

    fn frame(&mut self) -> Vec<EntityId> {
        self.client.update(FRAME);
        let (mut built, mut placed, mut gone) = (vec![], vec![], vec![]);
        for note in self.client.notes() {
            match note {
                Note::Event(Event::Placed { entity, .. }) => placed.push(entity),
                Note::Built { entity, .. } => built.push(entity),
                Note::Gone { entity, .. } => gone.push(entity),
                Note::Refused { .. } => panic!("{note:?}"),
                _ => {}
            }
        }
        let t = self.drawing.show(&self.client, &built, &placed, &gone);
        take(&mut self.rows, t);
        built
    }

    /// Gives what is new.
    fn send(&mut self, command: PlayerCommand) -> Option<EntityId> {
        self.client.send(command);
        self.frame().first().copied()
    }

    fn machine(&mut self, name: &str, north: i32) -> EntityId {
        let (me, id) = (self.client.me().pos, self.client.content().find_machine(name).unwrap());
        let (x, z) = (me.x + 3000, me.z + north);
        let pos = Pos::new(x, self.client.land().height(x, z), z);
        let kind = BuildKind::Machine { id };
        self.send(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) }).expect("it is built")
    }

    fn port(&self, entity: EntityId, name: &str, flow: Flow) -> PortRef {
        let c = self.client.content();
        let ports = &c.machine(c.find_machine(name).unwrap()).unwrap().ports;
        let port = ports.iter().position(|p| p.kind == PortKind::Belt && p.flow == flow).unwrap();
        PortRef { entity, port: port as u8 }
    }

    fn belt(&mut self, from: PortRef, to: PortRef) -> EntityId {
        let kind = self.client.content().find_transport("belt_1").unwrap();
        self.send(PlayerCommand::PlaceLine { kind, from, to, via: vec![] }).expect("it is built")
    }

    fn count(&self, kind: Kind, model: u32) -> usize {
        self.rows.iter().filter(|(k, _)| (k.0, k.1) == (kind as u32, model)).map(|(_, r)| r.len()).sum()
    }
}

fn take(rows: &mut BTreeMap<(u32, u32, i32, i32), Vec<ff_drawing::Row>>, t: &Table) {
    for b in &t.batches {
        let key = (b.kind, b.model, b.east, b.north);
        match &t.rows[b.first as usize..][..b.count as usize] {
            [] => _ = rows.remove(&key),
            new => _ = rows.insert(key, new.to_vec()),
        }
    }
}

/// In a world with a scale a horse is as large as the land and a chest twelve times smaller: each is in its own list.
#[test]
fn the_land_and_what_is_built_are_told_apart_by_their_size() {
    let mut g = Game::new();
    let me = g.client.me().pos;
    let id = g.client.content().find_transport("riding_horse").unwrap();
    let chest = g.machine("chest", -4000);
    let pos = Pos::new(me.x - 3000, g.client.land().height(me.x - 3000, me.z), me.z);
    g.send(PlayerCommand::Place { kind: BuildKind::Vehicle { id }, pos, turn: QuarterTurn::new(0) });
    let stands = g.client.building().get(chest).map(|b| b.shape.clone());
    let Some(ff_client_core::Shape::Block { pos: stands, .. }) = stands else { panic!("{stands:?}") };

    let mut large = Drawing::new(MARKS).unwrap();
    large.show_at(&g.client, 12, &[], &[], &[]);
    let [east, north] = large.origin();
    assert_eq!((large.scale(), large.table.moved.len(), large.land_table.moved.len()), (12, 0, 1));
    let near = |a: f64, b: i32| (a - f64::from(b)).abs() < 1.0;
    let row = large.table.rows.iter().find(|r| {
        let from = |n: i32, at: f32| f64::from(n) * 64_000.0 + f64::from(at) * 1000.0;
        near(from(east, r.at.x), stands.x) && near(from(north, r.at.z), stands.z)
    });
    assert!(row.is_some(), "{:?}", large.table.rows);
    let horse = g.client.vehicles()[0].feet;
    let drawn = large.land_table.moved[0].at;
    assert!((f64::from(drawn.x) * 12_000.0 - horse[0]).abs() < 12.0, "{drawn:?} {horse:?}");
    // Whoever sits on it is told its place in the steps of the world.
    let (_, feet, ..) = large.carts().next().unwrap();
    assert!((feet[0] - horse[0]).abs() < 12.0 && (feet[2] - horse[2]).abs() < 12.0, "{feet:?} {horse:?}");

    // From there into a world without one: all comes anew, in one list.
    large.show_at(&g.client, 1, &[], &[], &[]);
    assert_eq!(
        (large.scale(), large.origin(), large.table.moved.len(), large.land_table.moved.len()),
        (1, [0, 0], 1, 0)
    );
    assert!(large.table.batches.iter().any(|b| b.kind == Kind::Machine as u32));
}

/// Ore from a chest, through a hearth, and as bars into another chest. In no picture does
/// anything jump, and whatever moves was there in the picture before.
#[test]
fn goods_ride_through_a_hearth() {
    let mut g = Game::new();
    let (a, hearth, b) = (g.machine("chest", -4000), g.machine("hearth", 4000), g.machine("chest", 13_000));
    let (from, to) = (g.port(a, "chest", Flow::Out), g.port(hearth, "hearth", Flow::In));
    let first = g.belt(from, to);
    let (from, to) = (g.port(hearth, "hearth", Flow::Out), g.port(b, "chest", Flow::In));
    g.belt(from, to);
    let recipe = g.client.content().find_recipe("iron_bar");
    g.send(PlayerCommand::SetRecipe { entity: hearth, recipe });
    let find = |g: &Game, name: &str| g.client.content().find_item(name).unwrap();
    let bar = u32::from(find(&g, "iron_bar").0);
    let item = find(&g, "iron_ore");
    g.send(PlayerCommand::Put { entity: a, item, amount: 12 });
    assert_eq!((g.count(Kind::Machine, 1), g.count(Kind::Machine, 3)), (2, 1));
    assert!(g.count(Kind::Belt, 0) >= 8 && g.count(Kind::Leg, 2) >= 2);

    let mut last: BTreeMap<u32, Vec<Vec3>> = BTreeMap::new();
    let (mut most, mut bars, mut hot, mut ran) = (0.0f32, 0, 0, false);
    for _ in 0..60 * 60 {
        g.frame();
        let t = &g.drawing.table;
        let mut now = BTreeMap::new();
        for pile in &t.piles {
            let goods = &t.goods[pile.first as usize..][..pile.count as usize];
            let old = last.remove(&pile.item).unwrap_or_default();
            let far = |a: Vec3, b: Vec3| (a - b).length();
            for good in goods {
                let (at, before) = (good.at, good.before);
                most = most.max(far(at, before));
                let known = old.iter().any(|&o| far(o, before) < 1e-3);
                assert!(known || far(at, before) < 1e-3, "it came from nowhere: {good:?}");
                hot += u32::from(good.hot > 0.5);
            }
            if pile.item == bar {
                bars += goods.len();
            }
            now.insert(pile.item, goods.iter().map(|g| g.at).collect());
        }
        last = now;
        ran |= g.rows.iter().any(|(k, r)| (k.0, k.1) == (Kind::Machine as u32, 3) && r[0].data[2] == WORKS);
    }
    assert!(most > 0.005 && most < 0.12, "{most} m in one picture");
    assert!(bars > 100 && hot > 100 && ran, "{bars} {hot} {ran}");

    g.send(PlayerCommand::Remove { entity: first });
    let belts = g.count(Kind::Belt, 0);
    g.send(PlayerCommand::Remove { entity: hearth });
    assert!(g.count(Kind::Machine, 3) == 0 && g.count(Kind::Belt, 0) < belts);
}

/// A hearth that is improved gets a post with a band by it, and it goes when the hearth goes.
#[test]
fn an_improved_machine_has_its_post() {
    let mut content = content().unwrap();
    content.machines.iter_mut().for_each(|m| {
        m.power_w = 0;
        let stage = m.stage;
        m.tiers.iter_mut().for_each(|t| {
            t.stage = stage;
            t.build_cost.clear();
            t.key_part = None;
        });
    });
    let mut g = Game::with(content);
    let hearth = g.machine("hearth", 4000);
    let posts = |g: &Game| {
        let of = |name: &str| MARKS.lines().filter_map(|l| l.strip_prefix("model ")).position(|m| m == name).unwrap();
        let [one, two] = ["tier_mark_1", "tier_mark_2"].map(|n| g.count(Kind::Machine, of(n) as u32));
        (one, two)
    };
    (0..60).for_each(|_| _ = g.frame());
    assert_eq!(posts(&g), (0, 0));

    g.send(PlayerCommand::Upgrade { entity: hearth });
    (0..600).for_each(|_| _ = g.frame());
    assert_eq!(posts(&g), (1, 0));
    g.send(PlayerCommand::Upgrade { entity: hearth });
    (0..600).for_each(|_| _ = g.frame());
    assert_eq!(posts(&g), (0, 1));

    g.send(PlayerCommand::Remove { entity: hearth });
    assert_eq!(posts(&g), (0, 0));
}

#[test]
fn what_is_fitted_hangs_on_the_post() {
    let mut content = content().unwrap();
    content.machines.iter_mut().for_each(|m| m.power_w = 0);
    // Made by hand from nothing, so that the test need not gather its goods.
    let id = content.find_recipe("broad_cutter").unwrap();
    let recipe = &mut content.recipes[usize::from(id.0)];
    (recipe.by_hand, recipe.hand_at, recipe.inputs, recipe.ticks) = (true, None, Default::default(), 1);
    let item = content.find_item("broad_cutter").unwrap();
    let mut g = Game::with(content);
    let bench = g.machine("shaping_bench", 4000);
    let marks = |g: &Game| {
        let of = |name: &str| MARKS.lines().filter_map(|l| l.strip_prefix("model ")).position(|m| m == name).unwrap();
        ["tier_mark_0", "part_mark_tool", "part_mark_mount"].map(|n| g.count(Kind::Machine, of(n) as u32))
    };
    g.send(PlayerCommand::CraftByHand { recipe: id, times: 1 });
    (0..60).for_each(|_| _ = g.frame());
    assert_eq!(marks(&g), [0, 0, 0]);

    g.send(PlayerCommand::SetPart { machine: bench, slot: 0, item: Some(item) });
    (0..600).for_each(|_| _ = g.frame());
    assert_eq!(marks(&g), [1, 1, 0]);
    g.send(PlayerCommand::SetPart { machine: bench, slot: 0, item: None });
    (0..600).for_each(|_| _ = g.frame());
    assert_eq!(marks(&g), [0, 0, 0]);
    g.send(PlayerCommand::SetPart { machine: bench, slot: 0, item: Some(item) });
    (0..600).for_each(|_| _ = g.frame());
    g.send(PlayerCommand::Remove { entity: bench });
    assert_eq!(marks(&g), [0, 0, 0]);
}

/// Turns of the first shaft in a second, by its engine: 0 while nothing works.
#[test]
fn a_shaft_turns_while_it_carries_power() {
    let mut g = Game::with(content().unwrap());
    let me = g.client.me().pos;
    let mut place = |name: &str, east: i32| {
        let id = g.client.content().find_machine(name).unwrap();
        let (x, z) = (me.x + east, me.z + 3000);
        let kind = BuildKind::Machine { id };
        let pos = Pos::new(x, g.client.land().height(x, z), z);
        g.send(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) }).expect("it is built")
    };
    let (hearth, mill) = (place("hearth", -5500), place("horse_mill", 7500));
    let port = |g: &Game, entity, name: &str, east: bool| {
        let c = g.client.content();
        let ports = &c.machine(c.find_machine(name).unwrap()).unwrap().ports;
        PortRef {
            entity,
            port: ports.iter().position(|p| p.kind == PortKind::Shaft && (p.pos.x > 0) == east).unwrap() as u8,
        }
    };
    let (from, to) = (port(&g, hearth, "hearth", true), port(&g, mill, "horse_mill", false));
    let kind = g.client.content().find_transport("shaft_1").unwrap();
    let shaft = g.send(PlayerCommand::PlaceLine { kind, from, to, via: vec![] }).expect("it is built");
    let rate = |g: &Game| {
        let rows: Vec<_> = g.rows.iter().filter(|(k, _)| k.1 == 6).flat_map(|(_, r)| r.clone()).collect();
        assert!(rows.len() >= 4 && rows.iter().all(|r| r.data == rows[0].data), "it turns as one");
        rows[0].data[1] * ff_drawing::TURNS as f32
    };
    assert!(g.count(Kind::Leg, 7) >= 1);
    (0..120).for_each(|_| _ = g.frame());
    assert_eq!(rate(&g), 0.0);

    let find = |g: &Game, name: &str| g.client.content().find_item(name).unwrap();
    let (fodder, ore) = (find(&g, "fodder"), find(&g, "iron_ore"));
    let recipe = g.client.content().find_recipe("iron_bar");
    g.send(PlayerCommand::SetRecipe { entity: hearth, recipe });
    g.send(PlayerCommand::Put { entity: mill, item: fodder, amount: 5 });
    g.send(PlayerCommand::Put { entity: hearth, item: ore, amount: 4 });
    let mut most = 0.0f32;
    let mut least = 0.0f32;
    for _ in 0..60 * 60 {
        g.frame();
        (least, most) = (least.min(rate(&g)), most.max(rate(&g)));
    }
    // It was laid towards the engine, so it turns the other way round. At the end the ore is gone.
    assert!((least + 0.5).abs() < 0.01 && most == 0.0 && rate(&g) == 0.0, "{least} {most} {}", rate(&g));

    g.send(PlayerCommand::Remove { entity: shaft });
    assert_eq!((g.count(Kind::Belt, 6), g.count(Kind::Leg, 7)), (0, 0));
}

#[test]
fn a_door_shuts_and_opens() {
    let mut g = Game::new();
    let (me, id) = (g.client.me().pos, g.client.content().find_structure("timber_door").unwrap());
    let (x, z) = (me.x, me.z + 1500);
    let pos = Pos::new(x, g.client.land().height(x, z), z);
    let kind = BuildKind::Structure { id };
    let door = g.send(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) }).expect("it is built");
    let data = |g: &Game| g.rows.iter().find(|(k, _)| k.1 == 10).unwrap().1[0].data;
    assert!(data(&g)[2] == 4.0 && data(&g)[3] < -1.5, "new ones stand open and build themselves");
    for (shut, state) in [(true, 5.0), (false, 4.0)] {
        g.send(PlayerCommand::SetDoor { entity: door, shut });
        (0..6).for_each(|_| _ = g.frame());
        let [_, _, now, since] = data(&g);
        assert!(now == state && since > 0.0, "it moves: {now} {since}");
    }
    let mut later = Drawing::new(MARKS).unwrap();
    let mut rows = BTreeMap::new();
    take(&mut rows, later.show(&g.client, &[], &[], &[]));
    assert!(rows.values().flatten().any(|r| r.data[2..] == [4.0, -1.0]), "who comes later sees it rest");
    g.send(PlayerCommand::Remove { entity: door });
    assert!(g.rows.keys().all(|k| k.1 != 10));
}

#[test]
fn a_horse_is_drawn_where_it_gallops() {
    ride("riding_horse", 8);
}

#[test]
fn a_hand_cart_is_drawn_with_its_load() {
    ride("cargo_rope", 9);
}

/// It is where the simulation has it, and moves away with its player.
fn ride(name: &str, model: u32) {
    let mut g = Game::new();
    let (me, id) = (g.client.me().pos, g.client.content().find_transport(name).unwrap());
    let (x, z) = (me.x + 1500, me.z);
    let y = [-700, 0, 700].map(|a| [-700, 0, 700].map(|b| g.client.land().height(x + a, z + b)));
    let pos = Pos::new(x, y.into_iter().flatten().max().unwrap(), z);
    assert!(g.drawing.table.moved.is_empty());
    g.send(PlayerCommand::Place { kind: BuildKind::Vehicle { id }, pos, turn: QuarterTurn::new(1) });
    let horse = g.client.vehicles()[0].entity;
    g.frame();
    let shown = |g: &Game| {
        let [one] = g.drawing.table.moved[..] else { panic!("one horse: {:?}", g.drawing.table.moved) };
        let [x, y, z] = g.client.vehicles()[0].feet.map(|mm| (mm / 1000.0) as f32);
        assert!((one.at - Vec3::new(x, y, z)).length() < 0.01, "{one:?}");
        assert_eq!((one.entity, one.model), (horse.0, model));
        one
    };
    assert_eq!(shown(&g).data[2], 0.0);
    let item = g.client.content().find_item("plank").unwrap();
    g.send(PlayerCommand::Put { entity: horse, item, amount: 5 });
    (0..30).for_each(|_| _ = g.frame());
    let table = &g.drawing.table;
    let load = |t: &Table| t.piles.iter().find(|p| p.item == u32::from(item.0)).map_or(0, |p| p.count);
    // A horse has bags, and nothing lies on its back.
    assert_eq!(load(table) > 0, model == 9);

    g.send(PlayerCommand::Mount { entity: horse });
    let (right, forward) = (Axis::new(0), Axis::new(127));
    g.client.send(PlayerCommand::Move { right, forward, turn: 0, jump: false, sprint: true });
    let start = shown(&g).at;
    let mut fastest = 0.0f32;
    for _ in 0..180 {
        g.frame();
        let one = shown(&g);
        fastest = fastest.max((one.at - one.before).length() * 60.0);
    }
    let (far, last) = ((shown(&g).at - start).length(), shown(&g));
    assert!(far > 5.0 && fastest < 20.0 && last.data[1] > 0.0, "{far} m, at most {fastest} m/s: {last:?}");
    assert!(g.drawing.missing().is_none());
}

/// What an engine sees doesn't depend on when it began to look.
#[test]
fn it_can_begin_later() {
    let mut g = Game::new();
    let (a, b) = (g.machine("chest", -6000), g.machine("chest", 6000));
    let (from, to) = (g.port(a, "chest", Flow::Out), g.port(b, "chest", Flow::In));
    g.belt(from, to);
    let mut later = Drawing::new(MARKS).unwrap();
    let mut rows = BTreeMap::new();
    take(&mut rows, later.show(&g.client, &[], &[], &[]));
    let places = |rows: &BTreeMap<_, Vec<ff_drawing::Row>>| -> Vec<_> {
        rows.iter()
            .map(|(k, r): (&(u32, u32, i32, i32), _)| (*k, r.iter().map(|r| (r.at, r.length)).collect::<Vec<_>>()))
            .collect()
    };
    assert!(!rows.is_empty());
    assert_eq!(places(&rows), places(&g.rows));
    assert!(later.show(&g.client, &[a, b], &[], &[]).batches.is_empty(), "told twice");
}

#[test]
fn walls_stand_still_and_what_has_no_model_is_told_once() {
    let mut g = Game::new();
    let me = g.client.me().pos;
    let mut place = |name: &str, east: i32| {
        let id = g.client.content().find_structure(name).unwrap();
        let (x, z) = (me.x + east, me.z);
        let pos = Pos::new(x, g.client.land().height(x, z), z);
        let kind = BuildKind::Structure { id };
        g.send(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(1) }).expect("it is built")
    };
    let wall = place("timber_wall", 3000);
    place("plank_floor", -4000);
    place("plank_floor", -12_000);
    let rows: Vec<_> = g.rows.values().flatten().collect();
    let [row] = rows[..] else { panic!("{rows:?}") };
    assert_eq!(row.data[1], 0.0, "no part of it turns");
    assert!((row.facing.turn - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
    assert_eq!((g.drawing.missing().map(String::from), g.drawing.missing()), (Some("plank_floor".to_owned()), None));
    g.send(PlayerCommand::Remove { entity: wall });
    assert!(g.rows.is_empty());
}

/// Loudness of each second, in thousandths, while `before` and then the game goes on.
fn listen(before: impl FnOnce(&mut Game), seconds: usize) -> Vec<f32> {
    let mut g = Game::new();
    let (mut sound, mut speaker) = Listening::new().unwrap();
    let mut out = vec![0.0; 1600];
    let mut hear = |g: &Game, built: &[EntityId]| {
        let feet = g.client.me().feet.map(|mm| (mm / 1000.0) as f32);
        let head = ff_sound::Head { at: [feet[0], feet[1] + 1.7, feet[2]], turn: 0.0 };
        let now = Hears { seconds: 1.0 / 60.0, head, ..Hears::default() };
        sound.hear(&g.client, Some(&g.drawing), built, &[], &now);
        speaker.fill(&mut out);
        out.iter().map(|x| x * x).sum::<f32>()
    };
    before(&mut g);
    (0..seconds)
        .map(|_| {
            let all: f32 = (0..60)
                .map(|_| {
                    let built = g.frame();
                    hear(&g, &built)
                })
                .sum();
            (all / 96_000.0).sqrt() * 1000.0
        })
        .collect()
}

#[test]
fn a_hearth_is_heard_while_it_works() {
    let hearth = |ore: u32| {
        move |g: &mut Game| {
            let (a, hearth) = (g.machine("chest", -4000), g.machine("hearth", 4000));
            let (from, to) = (g.port(a, "chest", Flow::Out), g.port(hearth, "hearth", Flow::In));
            g.belt(from, to);
            let recipe = g.client.content().find_recipe("iron_bar");
            g.send(PlayerCommand::SetRecipe { entity: hearth, recipe });
            let item = g.client.content().find_item("iron_ore").unwrap();
            if ore > 0 {
                g.send(PlayerCommand::Put { entity: a, item, amount: ore });
            }
        }
    };
    let quiet: f32 = listen(|_| (), 20)[2..].iter().sum();
    let waits: f32 = listen(hearth(0), 20)[10..].iter().sum();
    let works: f32 = listen(hearth(40), 20)[10..].iter().sum();
    println!("nothing {quiet}, waits {waits}, works {works}");
    assert!(works > waits * 1.5 && waits > quiet * 2.0, "nothing {quiet}, waits {waits}, works {works}");
}

#[test]
fn rain_stops_at_what_was_built() {
    let mut g = Game::new();
    let look = |g: &Game, cell: i32, east: i32, north: i32| {
        let me = g.client.me().pos;
        let mut about = FfCover { size: 0, east: me.x + east, north: me.z + north, cell, cells: 64, trees: -1.0 };
        let mut heights = vec![0.0; 64 * 64];
        cover(&g.drawing, &g.client, &mut about, &mut heights);
        assert!((0.0..=1.0).contains(&about.trees));
        heights
    };
    let bare = look(&g, 250, -5000, -8000);
    let chest = g.machine("chest", 0);
    let solid = g.client.building().solid(chest).unwrap();
    let me = g.client.me().pos;
    let with = look(&g, 250, -5000, -8000);
    let mut under = 0;
    for (i, (&now, &before)) in with.iter().zip(&bare).enumerate() {
        let (x, z) = (me.x - 5000 + 125 + 250 * (i % 64) as i32, me.z - 8000 + 125 + 250 * (i / 64) as i32);
        let on = (solid.low.x..=solid.high.x).contains(&x) && (solid.low.z..=solid.high.z).contains(&z);
        under += usize::from(on);
        assert_eq!(now, if on { before.max(solid.high.y as f32 / 1000.0) } else { before }, "{x} {z}");
    }
    assert!(under >= 4, "{under}");
    // Cut off at every side of the chest, and far outside.
    for (east, north) in [(3000, 0), (3000 - 63 * 250, 0), (3000, -63 * 250), (90_000, 90_000)] {
        look(&g, 250, east, north);
    }
    g.send(PlayerCommand::Remove { entity: chest });
    assert_eq!(look(&g, 250, -5000, -8000), bare);
}

/// It is made anew a few times a second while it rains, so it must not be felt.
#[test]
fn rain_stops_at_the_roofs_of_the_land_itself() {
    let content = Arc::new(content().unwrap());
    let mut pack = Pack::read(&Map::test_map(&content).to_pack()).unwrap();
    let me = Client::offline(content.clone()).me().pos;
    let (low, high) = (me.plus(Pos::new(-4000, 5000, -4000)), me.plus(Pos::new(4000, 5200, 4000)));
    pack.blocks = Blocks::new(vec!["roof".into()], vec![Block { kind: 0, low, high }], vec![]).unwrap();
    let land = Arc::new(Map::from_pack(&content, &pack.write()).unwrap());
    let client = Client::offline_on(content, land);
    let mut about = FfCover { size: 0, east: me.x - 8000, north: me.z - 8000, cell: 250, cells: 64, trees: 0.0 };
    let mut heights = vec![0.0; 64 * 64];
    cover(&Drawing::new(MARKS).unwrap(), &client, &mut about, &mut heights);
    assert_eq!(heights.iter().filter(|h| **h == high.y as f32 / 1000.0).count(), 32 * 32);
}

#[test]
fn looking_for_roofs_takes_no_time() {
    let mut g = Game::new();
    for north in -2..=2 {
        g.machine("chest", north * 6000);
    }
    let me = g.client.me().pos;
    let mut heights = vec![0.0; 64 * 64];
    let mut about = FfCover { size: 0, east: me.x - 16_000, north: me.z - 16_000, cell: 500, cells: 64, trees: 0.0 };
    let start = std::time::Instant::now();
    for _ in 0..200 {
        cover(&g.drawing, &g.client, &mut about, &mut heights);
    }
    let each = start.elapsed().as_secs_f64() * 1000.0 / 200.0;
    println!("{each:.3} ms");
    assert!(each < 20.0, "{each} ms");
}

/// A kiln burns coke, and its tar runs through a pipe into a cistern.
#[test]
fn tar_runs_through_a_pipe() {
    const TAR: f32 = 0x17_120f as f32;
    let mut g = Game::new();
    let (kiln, cistern) = (g.machine("kiln", 6000), g.machine("cistern", 14_000));
    let port = |g: &Game, entity, name, flow| {
        let c = g.client.content();
        let ports = &c.machine(c.find_machine(name).unwrap()).unwrap().ports;
        let port = ports.iter().position(|p| p.kind == PortKind::Pipe && p.flow == flow).unwrap();
        PortRef { entity, port: port as u8 }
    };
    let (from, to) = (port(&g, kiln, "kiln", Flow::Out), port(&g, cistern, "cistern", Flow::In));
    let kind = g.client.content().find_transport("pipe_1").unwrap();
    g.send(PlayerCommand::PlaceLine { kind, from, to, via: vec![] }).expect("it is built");
    let recipe = g.client.content().find_recipe("coke");
    g.send(PlayerCommand::SetRecipe { entity: kiln, recipe });
    let model = |name: &str| MARKS.lines().filter(|l| l.starts_with("model")).position(|l| l == name).unwrap() as u32;
    let (pipe, gauge) = (model("model pipe_1"), model("model gauge"));
    let seen = |g: &Game, kind: Kind, model: u32| -> Vec<[f32; 4]> {
        g.rows.iter().filter(|(k, _)| (k.0, k.1) == (kind as u32, model)).flat_map(|(_, r)| r).map(|r| r.data).collect()
    };
    let empty = seen(&g, Kind::Belt, pipe);
    assert!(!empty.is_empty() && empty.iter().all(|d| d[1] == 0.0 && d[3] == 0.0), "{empty:?}");
    let item = g.client.content().find_item("coal").unwrap();
    g.send(PlayerCommand::Put { entity: kiln, item, amount: 12 });
    let mut ran = false;
    for _ in 0..60 * 60 {
        g.frame();
        ran |= seen(&g, Kind::Belt, pipe).iter().all(|d| d[1] > 0.0 && d[3] == TAR);
    }
    assert!(ran, "nothing ran");
    let glass = seen(&g, Kind::Leg, gauge);
    assert!(glass.len() == 1 && glass[0][3] == TAR, "{glass:?}");
}

#[test]
fn a_clamp_shows_how_far_its_batch_is() {
    let mut content = content().unwrap();
    // Ten seconds instead of minutes.
    let recipe = content.find_recipe("clamp_quicklime").unwrap();
    content.recipes[usize::from(recipe.0)].ticks = 200;
    let inputs = content.recipes[usize::from(recipe.0)].inputs.clone();
    let mut g = Game::with(content);
    let clamp = g.machine("charcoal_clamp", 9000);
    g.send(PlayerCommand::SetRecipe { entity: clamp, recipe: Some(recipe) });
    let look = |g: &Game| g.rows.iter().find(|(k, _)| k.1 == 15).unwrap().1[0].data[2] as i32 % 16 - 4;
    (0..60).for_each(|_| _ = g.frame());
    assert_eq!(look(&g), 0);
    for (item, amount) in inputs {
        g.send(PlayerCommand::Put { entity: clamp, item, amount });
    }
    let mut seen = vec![look(&g)];
    for _ in 0..60 * 14 {
        g.frame();
        if seen.last() != Some(&look(&g)) {
            seen.push(look(&g));
        }
    }
    assert_eq!(seen, [0, 1, 2, 0], "closed, burning, opened, closed again");
}

/// What is placed says since when it builds itself, until it stands.
#[test]
fn a_placed_machine_builds_itself() {
    let mut g = Game::new();
    g.frame();
    g.machine("hearth", 6000);
    let rising = |g: &Game| {
        g.rows.iter().filter(|(k, r)| k.0 == Kind::Machine as u32 && r.iter().any(|r| r.data[3] < -1.5)).count()
    };
    assert_eq!(rising(&g), 1);
    (0..100).for_each(|_| _ = g.frame());
    assert_eq!(rising(&g), 1);
    (0..400).for_each(|_| _ = g.frame());
    assert_eq!(rising(&g), 0);
}

/// A chest over uneven land stands on feet of the right height, and they go with it. On the land itself it has none.
#[test]
fn what_hangs_over_the_land_gets_feet() {
    let mut g = Game::new();
    let id = g.client.content().find_machine("chest").unwrap();
    let me = g.client.me().pos;
    let put = |g: &mut Game, east: i32, up: i32| {
        let (x, z) = (me.x + east, me.z + 3000);
        let pos = Pos::new(x, g.client.land().height(x, z) + up, z);
        g.send(PlayerCommand::Place { kind: BuildKind::Machine { id }, pos, turn: QuarterTurn::new(0) }).unwrap()
    };
    let model = |name| MARKS.lines().filter(|l| l.starts_with("model ")).position(|l| l == format!("model {name}"));
    let [foot, post] = ["machine_foot", "machine_post"].map(|name| model(name).unwrap() as u32);
    put(&mut g, -3000, 0);
    assert_eq!((g.count(Kind::Leg, foot), g.count(Kind::Leg, post)), (0, 0));
    let low = put(&mut g, 0, 200);
    let feet = g.client.feet_of(low);
    assert_eq!((g.count(Kind::Leg, foot), g.count(Kind::Leg, post)), (feet.len(), 0));
    assert!(!feet.is_empty());
    let rows = g.rows.iter().filter(|(key, _)| key.0 == Kind::Leg as u32).flat_map(|(_, rows)| rows);
    for (row, f) in rows.zip(&feet) {
        assert!(
            (row.at.y - f.at.y as f32 / 1000.0).abs() < 0.001 && (row.length * 250.0 - f.high_mm as f32).abs() < 0.1
        );
    }
    let high = put(&mut g, 3000, 900);
    assert_eq!(g.count(Kind::Leg, post), g.client.feet_of(high).len());
    for entity in [low, high] {
        g.send(PlayerCommand::Remove { entity });
    }
    assert_eq!((g.count(Kind::Leg, foot), g.count(Kind::Leg, post)), (0, 0));
}
