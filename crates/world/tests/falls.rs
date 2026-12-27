//! Trees that the wind takes in the Greatwood, and rocks that come down in the Iron Hills.

mod common;

use common::*;
use ff_api::{EntityId, Event, PlayerCommand, PlayerId, SiteChange};
use ff_base::Pos;
use ff_terrain::{Land, Map, Pack, Site};
use ff_world::World;
use std::sync::Arc;

/// Ada and Bob of one team and Eve of another, on land of this shape that is all one country. In a storm a tree falls and rocks
/// come in every turn.
fn country(id: &str, height_cm: impl Fn(i32, i32) -> i32) -> (Game, [PlayerId; 3]) {
    let mut c = easy_content(true);
    c.transports.iter_mut().filter(|t| t.max_length_mm > 0).for_each(|t| t.max_length_mm = 200_000);
    for (number, value) in [
        ("windfall_from_wind", 600),
        ("windfall_chance_pct", 1_000_000),
        ("rockfall_chance_pct", 100),
        // Hours pass until a storm: nobody is to go hungry in them.
        ("needs_food_minutes", 100_000),
        ("needs_water_minutes", 100_000),
    ] {
        c.balance.insert(number.into(), value);
    }
    let place = c.regions.iter().position(|r| r.id == id).unwrap() as u8;
    let mut land = Land::made_up(2, height_cm);
    land.split_countries(0, place, place);
    let mut pack = Pack::bare(land);
    pack.regions = c.regions.iter().map(|r| r.id.clone()).collect();
    pack.site_kinds = vec!["ore".into()];
    let site =
        |i: i32| Site { id: format!("s{i}"), kind: 0, region: 0, x: 60_000, z: i * 120_000 - 60_000, radius_m: 40 };
    pack.sites = (0..2).map(site).collect();
    pack.starts = vec![0, 1];
    let mut map = Map::new(&c, pack).unwrap();
    if id == "greatwood" {
        map.plant("oak", TREE.0, TREE.1);
    }
    let mut w = World::new(Arc::new(c), Arc::new(map), 1).unwrap();
    w.apply(&started(1)).unwrap();
    let all = [("Ada", 0), ("Bob", 0), ("Eve", 1)].map(|(name, team)| w.apply(&join(name, team)).unwrap().unwrap());
    (Game { w, me: all[0] }, all)
}

const TREE: (i32, i32) = (70_000, -58_000);

/// In minutes: before the first storm of every world.
const STORM: u32 = 60 * 12;

/// Runs until something is told to come down, and gives how soon, where from and where to.
fn next_fall(g: &mut Game, seconds: u32) -> Option<(u8, Pos, Pos)> {
    for _ in 0..seconds * 60 {
        g.run(1);
        let fall = g.w.take_events().into_iter().find_map(|e| match e {
            Event::Falls { pos, to, seconds, .. } => Some((seconds, pos, to)),
            _ => None,
        });
        if fall.is_some() {
            return fall;
        }
    }
    None
}

fn life(g: &Game, who: PlayerId) -> i64 {
    g.w.fights().hurt(who).map_or(100, |h| h.life / 1000)
}

fn build(g: &mut Game, id: &str, x: i32, z: i32) -> EntityId {
    let c = g.w.content().clone();
    let cost = match kind(&c, id) {
        ff_api::BuildKind::Machine { id } => &c.machine(id).unwrap().build_cost,
        ff_api::BuildKind::Junction { id } => &c.transport(id).unwrap().build_cost,
        ff_api::BuildKind::Structure { id } => &c.structure(id).unwrap().build_cost,
        other => panic!("{other:?}"),
    };
    let items: Vec<&str> = cost.iter().map(|(i, _)| c.item(*i).unwrap().id.as_str()).collect();
    g.conjure(&items);
    g.place(id, x, z, 0)
}

fn turns(g: &Game, entity: EntityId) -> bool {
    let site = g.w.building().get(entity).unwrap().site;
    let c = g.w.content();
    g.w.factory().check(c, site, &SiteChange::ResetPin { entity }).is_err()
}

#[test]
fn a_tree_creaks_and_falls_on_who_stays_and_on_the_shafts() {
    // Where it falls to follows from the time alone, so a first world tells the second.
    let (mut g, [_, bob, _]) = country("greatwood", |_, _| 0);
    let (ahead, foot, top) = next_fall(&mut g, 60 * STORM).expect("one tree in every turn");
    assert_eq!((ahead, foot), (5, Pos::new(TREE.0, 0, TREE.1)));
    let at = g.w.tick();
    // Bob stands under it, Ada beside it.
    let half = Pos::new((foot.x + top.x) / 2, 0, (foot.z + top.z) / 2);
    let mill = |g: &mut Game| {
        g.walk(top.x + 3000, top.z - 9000);
        let mill = build(g, "windmill", top.x + 12_000, top.z);
        let gearbox = build(g, "gearbox_1", top.x, top.z);
        let c = g.w.content().clone();
        let ports = &c.transport(c.find_transport("gearbox_1").unwrap()).unwrap().ports;
        let east = ports.iter().position(|p| p.out.x > 0).unwrap();
        g.conjure(&["plank", "peg"]);
        g.connect("shaft_1", port(mill, 0), port(gearbox, east as u8));
        (mill, gearbox)
    };
    let (mut g, _) = country("greatwood", |_, _| 0);
    let (_, gearbox) = mill(&mut g);
    let ada = std::mem::replace(&mut g.me, bob);
    g.walk(half.x, half.z);
    g.me = ada;
    g.walk(half.x + 4000, half.z - 6000);
    assert!(g.w.tick() < at, "too slow");
    let creaks = next_fall(&mut g, 60 * STORM).unwrap();
    assert_eq!((creaks, g.w.tick()), ((5, foot, top), at));
    assert!(turns(&g, gearbox) && life(&g, bob) == 100, "{:?}", life(&g, bob));
    let mut mirror = Mirror::new(&g.w);
    mirror.start(&g.w);
    g.w.take_changes();
    assert_eq!(next_fall(&mut g, 6), Some((0, foot, top)));
    assert_eq!(life(&g, bob), 100, "it takes a moment until it is down");
    g.run(60 * 2);
    assert_eq!((life(&g, ada), life(&g, bob)), (100, 75));
    assert_eq!(g.w.felled_around(foot, 1000).count(), 1);
    // The network stands still for the whole team until one of them puts the pin back.
    assert!(!turns(&g, gearbox));
    let changes = g.w.take_changes();
    mirror.follow(&g.w, changes);
    g.act(PlayerCommand::ResetPin { entity: gearbox });
    assert!(turns(&g, gearbox));
    // It lies there for good: nothing falls twice.
    assert_eq!(next_fall(&mut g, 300), None);
    g.assert_balanced();
    assert_eq!(loaded(&g.w, &g.w.sections()).unwrap().sections(), g.w.sections());
}

#[test]
fn a_team_that_is_away_is_spared() {
    let (mut g, _) = country("greatwood", |_, _| 0);
    let (_, foot, top) = next_fall(&mut g, 60 * STORM).unwrap();
    let at = g.w.tick();
    let (mut g, [ada, bob, eve]) = country("greatwood", |_, _| 0);
    g.walk(top.x - 4000, top.z - 4000);
    build(&mut g, "gearbox_1", top.x, top.z);
    g.w.apply(&leave(ada)).unwrap();
    g.w.apply(&leave(bob)).unwrap();
    g.me = eve;
    g.walk(foot.x, foot.z + 20_000);
    let left = (at - g.w.tick()) / 20 + 10;
    assert_eq!(next_fall(&mut g, left as u32), None);
}

/// A slope of 45 degrees from the west, 40 m high, with flat land in front of it.
fn slope(x: i32, _: i32) -> i32 {
    (-x / 10).clamp(0, 4000)
}

#[test]
fn rocks_come_down_a_chute_and_a_strong_wall_holds_them() {
    let (mut g, [ada, bob, _]) = country("iron_hills", slope);
    let (ahead, top, end) = next_fall(&mut g, 60 * STORM).expect("every chute has its turn");
    assert_eq!(ahead, 20);
    assert!(top.y > 14_000 && end.y == 0 && end.x > 20_000, "{top:?} {end:?}");
    // Bob goes and stands in the way, Ada far beside it.
    let stand = |g: &mut Game| {
        g.me = bob;
        g.walk(end.x - 8000, end.z);
        g.me = ada;
        g.walk(end.x - 8000, end.z - 14_000);
    };
    let fell = |g: &mut Game| {
        while next_fall(g, 60 * STORM).unwrap().1 != top {}
        g.w.take_events();
        g.run(60 * 35);
        [ada, bob].map(|p| life(g, p))
    };
    stand(&mut g);
    let [beside, under] = fell(&mut g);
    assert_eq!(beside, 100);
    assert!((65..70).contains(&under), "{under}: a wound heals a little meanwhile");
    // With a brick wall across the way nobody behind it is hurt.
    let (mut g, _) = country("iron_hills", slope);
    g.walk(end.x - 16_000, end.z + 4000);
    build(&mut g, "brick_wall", end.x - 18_000, end.z);
    stand(&mut g);
    assert_eq!(fell(&mut g), [100, 100]);
}
