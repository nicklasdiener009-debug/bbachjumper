//! The power and water machines with two players: every one of them can be put up, both see it, and
//! force and water flow between them.

mod common;

use common::*;
use ff_api::*;
use ff_building::Shape;
use ff_content::{Flow, PortKind};

/// A shaft or pipe between two openings, named as the machine names them.
fn line(s: &Stage, transport: &str, from: (EntityId, &str, &str), to: (EntityId, &str, &str)) -> PlayerCommand {
    let c = &s.content;
    let kind = c.find_transport(transport).unwrap();
    let port = |(entity, machine, id): (EntityId, &str, &str)| {
        let ports = &c.machine(c.find_machine(machine).unwrap()).unwrap().ports;
        let found = ports.iter().position(|p| match id {
            "pipe_in" => p.kind == PortKind::Pipe && p.flow == Flow::In,
            "pipe_out" => p.kind == PortKind::Pipe && p.flow == Flow::Out,
            "shaft_east" => p.kind == PortKind::Shaft && p.out.x > 0,
            _ => p.kind == PortKind::Shaft && p.out.x < 0,
        });
        PortRef { entity, port: found.unwrap() as u8 }
    };
    PlayerCommand::PlaceLine { kind, from: port(from), to: port(to), via: vec![] }
}

/// Gets the price of a machine.
fn pay(s: &mut Stage, who: usize, id: &str) {
    let c = s.content.clone();
    for (item, n) in &c.machine(c.find_machine(id).unwrap()).unwrap().build_cost {
        let item = c.item(*item).unwrap().id.as_str();
        while s.players[who].has(item) < *n {
            s.conjure(who, &[item]);
        }
    }
}

/// Builds at the first of these places that is free and flat.
fn put_at(s: &mut Stage, who: usize, id: &str, places: impl Iterator<Item = (i32, i32)>) -> EntityId {
    pay(s, who, id);
    let mut last = None;
    for (x, z) in places {
        let command = s.players[who].placing(id, x, z);
        match s.players[who].client.can(&command) {
            Ok(_) => return s.build(who, command),
            Err(refused) => last = Some(refused),
        }
    }
    panic!("no place for {id}: {last:?}");
}

/// Walks to a place, first east or west and then north or south.
fn walk_to(s: &mut Stage, who: usize, x: i32, z: i32) {
    go(s, who, x);
    let mut last = None;
    for _ in 0..60 * 120 {
        let far = z - s.players[who].client.me().pos.z;
        let step = if far.abs() < 1000 { 0 } else { 127 * far.signum() as i8 };
        if last != Some(step) {
            s.players[who].client.send(walk(0, step));
            last = Some(step);
        }
        s.run(1);
        if step == 0 {
            return;
        }
    }
    panic!("never got to {x} {z}, but to {:?}", s.players[who].client.me().pos);
}

/// Gets the price, then walks east until there is a free flat spot in reach, and builds there.
fn put_up(s: &mut Stage, who: usize, id: &str) -> EntityId {
    let c = s.content.clone();
    pay(s, who, id);
    for _ in 0..60 {
        let at = s.players[who].client.me().pos;
        for dz in (-24..=24).step_by(2) {
            for dx in (0..=30).step_by(2) {
                // never across the path, so that the way on stays open
                let depth = c.machine(c.find_machine(id).unwrap()).unwrap().size.z;
                if (dz * 1000i32).unsigned_abs() < depth.unsigned_abs() / 2 + 3000 {
                    continue;
                }
                let command = s.players[who].placing(id, at.x + dx * 1000, at.z + dz * 1000);
                if s.players[who].client.can(&command).is_ok() {
                    return s.build(who, command);
                }
            }
        }
        println!("walking on for {id} from {:?}", s.players[who].client.me().pos);
        go(s, who, at.x + 10_000);
    }
    panic!("no flat spot for {id}");
}

#[test]
fn two_players_put_up_every_power_and_water_machine() {
    // The made-up map only has what the first stage draws from the ground, so water and rock oil
    // count as first-stage things here, to get springs and seeps on it.
    let mut content = easy_content();
    let settlement = content.find_stage("settlement").unwrap();
    for id in ["water_intake", "oil_well"] {
        let machine = content.find_machine(id).unwrap();
        content.machines[usize::from(machine.0)].stage = settlement;
    }
    // Free power would hide a shaft that does nothing.
    let intake = content.find_machine("water_intake").unwrap();
    content.machines[usize::from(intake.0)].power_w = 15_000;
    for id in ["water", "rock_oil"] {
        let item = content.find_item(id).unwrap();
        content.items[usize::from(item.0)].stage = settlement;
    }
    let mut s = Stage::with("power_machines", FAST, content);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let at = s.players[ada].client.me().pos;
    // First the two that draw from the ground, while the way there is still clear.
    let mut built = Vec::new();
    for (id, who) in [("water_intake", ada), ("oil_well", bob)] {
        let c = s.content.clone();
        let wanted = &c.machine(c.find_machine(id).unwrap()).unwrap().extracts;
        let spot = s.map.surface_deposits().filter(|(_, d)| wanted.contains(&d.resource)).map(|(_, d)| d.pos);
        let spot = spot.min_by_key(|p| p.distance2(at)).unwrap_or_else(|| panic!("no deposit for {id}"));
        walk_to(&mut s, who, spot.x, spot.z - 18_000);
        built.push((id, build_paid(&mut s, who, id, spot.x, spot.z)));
        if id == "water_intake" {
            // A windmill beside it turns it, and it fills a cistern.
            let intake = built.last().unwrap().1;
            let mill = put_at(&mut s, who, "windmill", (12..24).map(|east| (spot.x + east * 1000, spot.z)));
            let cistern = put_at(&mut s, who, "cistern", (10..22).map(|north| (spot.x - 1000, spot.z + north * 1000)));
            built.extend([("windmill", mill), ("cistern", cistern)]);
            s.conjure(who, &["plank", "peg", "copper_foil"]);
            let shaft = line(&s, "shaft_1", (mill, "windmill", "shaft_west"), (intake, "water_intake", "shaft_east"));
            s.act(who, shaft);
            let pipe = line(&s, "pipe_1", (intake, "water_intake", "pipe_out"), (cistern, "cistern", "pipe_in"));
            s.act(who, pipe);
            s.until(120, "water in the cistern", |s| {
                [ada, bob].iter().all(|p| s.players[*p].inside(cistern, "water") > 0)
            });
            for player in [ada, bob] {
                let power = s.players[player].client.power(mill).unwrap();
                assert!(power.supply > 0 && power.demand > 0, "{power:?}");
            }
            // Taking it down would lose the water, as no other tank is joined. The intake keeps giving more, so the
            // yes goes with the taking down itself and nothing can run in between.
            let refused = Err(Refusal::WouldSpill {});
            assert_eq!(s.attempt(who, PlayerCommand::Remove { entity: cistern }), refused);
            s.act(who, PlayerCommand::RemoveSpilling { entity: cistern });
            s.until(40, "gone for both", |s| {
                [ada, bob].iter().all(|p| s.players[*p].client.machine(cistern).is_none())
            });
            built.retain(|(id, _)| *id != "cistern");
            let cistern = put_at(&mut s, who, "cistern", (10..22).map(|north| (spot.x - 1000, spot.z + north * 1000)));
            built.push(("cistern", cistern));
            s.conjure(who, &["plank", "peg", "copper_foil"]);
            let pipe = line(&s, "pipe_1", (intake, "water_intake", "pipe_out"), (cistern, "cistern", "pipe_in"));
            s.act(who, pipe);
            // The cistern waters a coal engine, and it gives force once it has coal.
            // Walk round the windmill to get nearer first.
            let z = s.players[who].client.me().pos.z;
            walk_to(&mut s, who, spot.x - 18_000, z);
            walk_to(&mut s, who, spot.x - 18_000, spot.z + 18_000);
            let north = (32..56).map(|north| (spot.x, spot.z + north * 1000));
            let engine = put_at(&mut s, who, "coal_engine", north);
            let Some(Shape::Block { pos, .. }) = s.server().game().world.building().get(engine).map(|b| &b.shape)
            else {
                unreachable!()
            };
            let south = pos.z - 12_000;
            built.push(("coal_engine", engine));
            s.conjure(who, &["copper_foil"]);
            let pipe = line(&s, "pipe_1", (cistern, "cistern", "pipe_out"), (engine, "coal_engine", "pipe_in"));
            s.act(who, pipe);
            assert_eq!(s.players[who].client.power(engine).map_or(0, |p| p.supply), 0);
            s.conjure(who, &["coal"]);
            let coal = s.players[who].has("coal").min(20);
            walk_to(&mut s, who, spot.x, south - 3_000);
            // Its force goes to a weight tower west of it.
            let west = (10..22).map(|west| (spot.x - west * 1000, south + 12_000));
            let tower = put_at(&mut s, who, "weight_tower", west);
            built.push(("weight_tower", tower));
            s.conjure(who, &["plank", "peg"]);
            let shaft =
                line(&s, "shaft_1", (engine, "coal_engine", "shaft_west"), (tower, "weight_tower", "shaft_east"));
            s.act(who, shaft);
            let put = s.players[who].put(engine, "coal", coal);
            s.act(who, put);
            s.until(60, "force from the engine", |s| {
                [ada, bob].iter().all(|p| s.players[*p].client.power(engine).is_some_and(|p| p.supply == 140_000))
            });
        }
        // Back beside what was just built.
        let z = s.players[who].client.me().pos.z;
        walk_to(&mut s, who, at.x + 20_000, z);
        walk_to(&mut s, who, at.x + 20_000, at.z);
        go(&mut s, who, at.x);
    }
    // The land is rough, so each of the dry ones goes to the first free flat spot on the way east.
    let dry = ["horse_mill", "great_cistern", "oil_engine", "great_engine"];
    for (n, id) in dry.into_iter().enumerate() {
        built.push((id, put_up(&mut s, [ada, bob][n % 2], id)));
    }
    s.run(200);
    for (id, entity) in &built {
        for player in [ada, bob] {
            assert!(s.players[player].client.machine(*entity).is_some(), "{id} is not seen");
        }
    }
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);
}
