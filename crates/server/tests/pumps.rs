//! Pumps with two players: a Deep Shaft floods and stops until a pump that gets force lifts
//! its water into a cistern.

mod common;

use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_client_core::MachineState;
use ff_content::{Flow, Port, PortKind};

/// The opening of a machine or junction that `wanted` picks.
fn port(s: &Stage, (entity, id): (EntityId, &str), wanted: impl Fn(&Port) -> bool) -> PortRef {
    let c = &s.content;
    let ports = match c.find_machine(id) {
        Some(m) => &c.machine(m).unwrap().ports,
        None => &c.transport(c.find_transport(id).unwrap()).unwrap().ports,
    };
    PortRef { entity, port: ports.iter().position(wanted).unwrap() as u8 }
}

fn pipe(s: &Stage, from: (EntityId, &str), to: (EntityId, &str)) -> PlayerCommand {
    let opening = |end, flow| port(s, end, |p| p.kind == PortKind::Pipe && p.flow == flow);
    let kind = s.content.find_transport("pipe_1").unwrap();
    PlayerCommand::PlaceLine { kind, from: opening(from, Flow::Out), to: opening(to, Flow::In), via: vec![] }
}

/// Gets the price and builds at the first free spot from `x` on, going west.
fn put_up(s: &mut Stage, who: usize, id: &str, x: i32, z: i32) -> EntityId {
    let c = s.content.clone();
    let (kind, cost) = match c.find_machine(id) {
        Some(m) => (BuildKind::Machine { id: m }, c.machine(m).unwrap().build_cost.clone()),
        None => {
            let t = c.find_transport(id).unwrap();
            (BuildKind::Junction { id: t }, c.transport(t).unwrap().build_cost.clone())
        }
    };
    for (item, n) in cost {
        let item = c.item(item).unwrap().id.as_str();
        while s.players[who].has(item) < n {
            s.conjure(who, &[item]);
        }
    }
    let mut last = None;
    for dz in [0, 1, -1, 2, -2, 3, -3, 4, -4] {
        for dx in 0..10 {
            let (x, z) = (x - dx * 1000, z + dz * 1000);
            let pos = Pos::new(x, s.players[who].client.land().height(x, z), z);
            let command = PlayerCommand::Place { kind: kind.clone(), pos, turn: QuarterTurn::default() };
            match s.players[who].client.can(&command) {
                Ok(_) => return s.build(who, command),
                Err(refused) => last = Some(refused),
            }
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

#[test]
fn a_deep_shaft_digs_only_while_its_water_is_pumped_out() {
    let mut s = Stage::with("pumps", FAST, easy_content());
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let both = [ada, bob];
    let at = s.players[ada].client.me().pos;
    let c = s.content.clone();
    let wanted = &c.machine(c.find_machine("deep_shaft").unwrap()).unwrap().extracts;
    let spots = s.map.surface_deposits().filter(|(_, d)| wanted.contains(&d.resource)).map(|(_, d)| d.pos);
    let spot = spots.min_by_key(|p| p.distance2(at)).unwrap();

    walk_to(&mut s, ada, spot.x, spot.z - 18_000);
    let shaft = build_paid(&mut s, ada, "deep_shaft", spot.x, spot.z);
    walk_to(&mut s, bob, spot.x - 14_000, spot.z - 10_000);
    walk_to(&mut s, bob, spot.x - 14_000, spot.z + 10_000);
    let pump = put_up(&mut s, bob, "pump_1", spot.x - 2000, spot.z + 9000);
    let cistern = put_up(&mut s, bob, "cistern", spot.x - 3000, spot.z + 18_000);
    s.conjure(bob, &["copper_foil"]);
    for line in [pipe(&s, (shaft, "deep_shaft"), (pump, "pump_1")), pipe(&s, (pump, "pump_1"), (cistern, "cistern"))] {
        s.act(bob, line);
    }

    // The pump has no force yet: the shaft fills with water and stands.
    let water_item = c.find_item("water");
    let ore = |s: &Stage, p: usize| {
        s.players[p]
            .client
            .machine(shaft)
            .map_or(0, |v| v.inside.iter().filter(|i| Some(i.item) != water_item).map(|i| i.amount).sum::<u32>())
    };
    let water = |s: &Stage, p: usize| s.players[p].inside(cistern, "water");
    let flooded = |s: &Stage, p: usize| {
        s.players[p].client.machine(shaft).is_some_and(|v| v.state == MachineState::OutputFull && v.about == water_item)
    };
    s.until(120, "the shaft floods", |s| both.iter().all(|p| flooded(s, *p)));
    let stuck = ore(&s, ada);
    s.run(600);
    assert_eq!((ore(&s, ada), water(&s, ada)), (stuck, 0), "no water left without a pump");

    walk_to(&mut s, ada, spot.x + 12_000, spot.z - 10_000);
    walk_to(&mut s, ada, spot.x + 12_000, spot.z + 4_000);
    let mill = put_up(&mut s, ada, "horse_mill", spot.x + 14_000, spot.z + 10_000);
    s.conjure(ada, &["plank", "peg", "barley"]);
    let drive = PlayerCommand::PlaceLine {
        kind: c.find_transport("shaft_1").unwrap(),
        from: port(&s, (mill, "horse_mill"), |p| p.kind == PortKind::Shaft && p.out.x < 0),
        to: port(&s, (pump, "pump_1"), |p| p.kind == PortKind::Shaft && p.out.x > 0),
        via: vec![],
    };
    s.act(ada, drive);
    let barley = s.players[ada].has("barley");
    let feed = s.players[ada].put(mill, "barley", barley);
    s.act(ada, feed);
    s.until(120, "water is lifted and ore comes again", |s| {
        both.iter().all(|p| water(s, *p) > 0 && ore(s, *p) > stuck)
    });
    s.run(120);
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);
}
