//! Rail yards and river docks with two players: a rail cart and a barge bring goods from
//! one yard to the next, and each only goes between yards of its own kind.

mod common;

use common::*;
use ff_api::*;
use ff_content::{Flow, PortKind, Recipe, RecipeId};
use ff_terrain::{Land, Map, Pack, Site};
use std::sync::Arc;

/// Where the two yards of a pair stand along the way, and the water between the docks.
const WEST: i32 = 20_000;
const EAST: i32 = 80_000;

#[test]
fn a_rail_cart_brings_goods_to_the_next_rail_yard() {
    bring("rail_cart", "rail_station", -21_000);
}

#[test]
fn a_barge_brings_goods_to_the_next_river_dock() {
    bring("boat", "river_dock", 19_000);
}

/// Flat land with a river across it, and two yards of one kind there, north or south of the way.
/// Then a cart yard. Both players are at the first.
fn two_yards_at_the_river(vehicle: &str, yard: &str, north: i32) -> (Stage, [EntityId; 3]) {
    // Force for the yards is tried in crates/world/tests/vehicles.rs.
    let mut content = easy_content();
    content.machines.iter_mut().filter(|m| m.id == yard).for_each(|m| m.power_w = 0);
    // Oil from nothing, for the test with liquids.
    let made = vec![(content.find_item("lamp_oil").unwrap(), 200)];
    let brew = Recipe {
        id: "~~oil".into(),
        stage: content.recipes[0].stage,
        machines: vec![content.find_machine("boiling_vat").unwrap()],
        inputs: vec![],
        outputs: made,
        ticks: 5,
        by_hand: false,
        hand_at: None,
        region: None,
        from_mm: None,
        power_w: None,
    };
    content.unlocks[0].recipes.push(RecipeId(content.recipes.len() as u16));
    content.recipes.push(brew);
    let mut s = Stage::with(vehicle, FAST, content);
    s.server.take().unwrap().stop().unwrap();

    // Flat land with a river across it, north of the way that runs east.
    let c = s.content.clone();
    let mut pack = Pack::bare(Land::made_up(8, |_, _| 0));
    pack.land.set_water(|x, z| (z > 0 && (26_000..74_000).contains(&x)).then_some(50));
    pack.site_kinds = vec!["start".into()];
    pack.sites = vec![Site { id: "yards".into(), kind: 0, region: 0, x: 0, z: 0, radius_m: 250 }];
    pack.starts = vec![0];
    s.map = Arc::new(Map::new(&c, pack).unwrap());
    s.folder = Folder::new(&format!("{vehicle}-river"));
    s.start(ff_server::Options { new: Some(7), ..open() });

    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let way = s.players[ada].client.me().pos.z;
    go(&mut s, ada, WEST);
    let from = build_paid(&mut s, ada, yard, WEST, way + north);
    go(&mut s, ada, EAST);
    let to = build_paid(&mut s, ada, yard, EAST, way + north);
    let cart_yard = build_paid(&mut s, ada, "cart_stop", EAST, way - north);
    go(&mut s, ada, WEST);
    go(&mut s, bob, WEST);
    (s, [from, to, cart_yard])
}

/// A vehicle on this round, paid for.
fn send_out(s: &mut Stage, who: usize, route: EntityId, vehicle: &str) {
    let c = s.content.clone();
    let kind = c.find_transport(vehicle).unwrap();
    for (item, n) in &c.transport(kind).unwrap().build_cost {
        let item = c.item(*item).unwrap().id.as_str();
        while s.players[who].has(item) < *n {
            s.conjure(who, &[item]);
        }
    }
    s.act(who, PlayerCommand::AssignCart { route, kind });
}

fn stop(yard: EntityId, load: bool) -> RouteStop {
    RouteStop { yard, load, only: None, via: vec![], wait: None }
}

/// A vehicle takes goods from one yard to the next.
fn bring(vehicle: &str, yard: &str, north: i32) {
    let (mut s, [from, to, cart_yard]) = two_yards_at_the_river(vehicle, yard, north);
    let (ada, bob, c) = (0, 1, s.content.clone());
    let mixed = PlayerCommand::SetRoute { route: None, stops: vec![stop(from, true), stop(cart_yard, false)] };
    assert_eq!(s.attempt(ada, mixed), Err(Refusal::NotPossibleHere {}));

    s.conjure(ada, &["plank"]);
    let amount = s.players[ada].has("plank").min(30);
    let put = s.players[ada].put(from, "plank", amount);
    s.act(ada, put);
    s.act(ada, PlayerCommand::SetRoute { route: None, stops: vec![stop(from, true), stop(to, false)] });
    let route = s.server().game().world.carts().routes().last().unwrap().0;

    let horse = PlayerCommand::AssignCart { route, kind: c.find_transport("cart").unwrap() };
    assert_eq!(s.attempt(ada, horse), Err(Refusal::NotPossibleHere {}), "{vehicle}");

    send_out(&mut s, ada, route, vehicle);
    let kind = c.find_transport(vehicle).unwrap();
    s.until(20, vehicle, |s| s.players[bob].client.carts().iter().any(|c| c.kind == kind));
    s.until(120, vehicle, |s| s.players[bob].inside(to, "plank") == amount);

    // What lies in the yard is still there after the server has been away.
    let held = |s: &Stage| {
        let mut bytes = Vec::new();
        s.server().game().world.factory().write_site(ff_api::SiteId(0), &mut bytes);
        bytes
    };
    let before = held(&s);
    s.server.take().unwrap().stop().unwrap();
    s.start(open());
    // The clock of the site is at its start; all the rest must be as it was.
    assert!(held(&s).ends_with(&before[before.len() - 24..]));
}

/// A pipe fills the tank of the first dock, a barge takes the oil and planks over, and the oil is still there
/// after the server has been away. Both players see it, on board and in the dock.
#[test]
fn a_barge_brings_oil_to_the_next_river_dock() {
    let (mut s, [from, to, _]) = two_yards_at_the_river("boat-oil", "river_dock", 19_000);
    let (ada, bob, c) = (0, 1, s.content.clone());
    // The barge leaves with whatever there is, so that the test isn't long.
    // At the first dock it takes oil and then all goods.
    let mut stops = vec![stop(from, true), stop(from, true), stop(to, false)];
    (stops[0].only, stops[0].wait, stops[1].wait) = (c.find_item("lamp_oil"), Some(0), Some(0));
    s.act(ada, PlayerCommand::SetRoute { route: None, stops });
    let route = s.server().game().world.carts().routes().last().unwrap().0;

    // The vat stands right south of the dock's pipe, on the way.
    go(&mut s, ada, WEST + 6000);
    go(&mut s, bob, WEST + 6000);
    let way = s.players[ada].client.me().pos.z;
    let vat = build_paid(&mut s, ada, "boiling_vat", WEST - 6000 + 2500, way + 4000 - 8000 - 5000);
    s.act(ada, PlayerCommand::SetRecipe { entity: vat, recipe: c.find_recipe("~~oil") });
    let port = |id: &str, flow| {
        let ports = &c.machine(c.find_machine(id).unwrap()).unwrap().ports;
        ports.iter().position(|p| p.kind == PortKind::Pipe && p.flow == flow).unwrap() as u8
    };
    let pipe = PlayerCommand::PlaceLine {
        kind: c.find_transport("pipe_1").unwrap(),
        from: PortRef { entity: vat, port: port("boiling_vat", Flow::Out) },
        to: PortRef { entity: from, port: port("river_dock", Flow::In) },
        via: vec![],
    };
    let cost = &c.transport(c.find_transport("pipe_1").unwrap()).unwrap().build_cost;
    cost.iter().for_each(|(item, _)| s.conjure(ada, &[&c.item(*item).unwrap().id]));
    s.act(ada, pipe);
    s.conjure(ada, &["plank"]);
    let amount = s.players[ada].has("plank").min(30);
    let put = s.players[ada].put(from, "plank", amount);
    s.act(ada, put);
    s.until(60, "oil in the first dock", |s| s.players[bob].inside(from, "lamp_oil") > 1000);
    send_out(&mut s, ada, route, "boat");
    let oil = c.find_item("lamp_oil").unwrap();
    s.until(60, "oil on board", |s| {
        let mut trips = s.players[bob].client.carts().iter().filter_map(|c| c.trip.as_ref());
        trips.any(|t| t.luggage.iter().any(|(item, n)| *item == oil && *n > 1000))
    });
    s.until(120, "oil in the second dock", |s| s.players[bob].inside(to, "lamp_oil") > 1000);
    // One trip has brought the planks too: the oil in the docks is in nobody's way.
    s.until(20, "planks beside the oil", |s| s.players[bob].inside(to, "plank") == amount);

    let there = |s: &Stage| s.server().game().world.factory().yard_tank(to).unwrap().0.unwrap();
    let before = there(&s);
    s.server.take().unwrap().stop().unwrap();
    s.start(open());
    let after = there(&s);
    assert!(after.0 == oil && after.1 >= before.1, "{before:?} {after:?}");
}
