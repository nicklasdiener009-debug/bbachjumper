//! The power grid with two players: a weight tower keeps a bench going that its horse cannot,
//! and a clutch with a rank cuts the bench off before the pin breaks. A mill pond wants water.

mod common;

use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_content::{Flow, PortKind, RecipeId};

/// A shaft that leaves the west side of one and enters the east side of the other.
fn shaft(s: &Stage, from: (EntityId, &str), to: (EntityId, &str)) -> PlayerCommand {
    let c = &s.content;
    let port = |(entity, id): (EntityId, &str), east: bool| {
        let ports = match c.find_machine(id) {
            Some(m) => &c.machine(m).unwrap().ports,
            None => &c.transport(c.find_transport(id).unwrap()).unwrap().ports,
        };
        let side = |p: &ff_content::Port| p.kind == PortKind::Shaft && if east { p.out.x > 0 } else { p.out.x < 0 };
        let found = ports.iter().position(|p| side(p) && (p.flow == Flow::Out || p.flow == Flow::In));
        PortRef { entity, port: found.unwrap() as u8 }
    };
    let kind = c.find_transport("shaft_1").unwrap();
    PlayerCommand::PlaceLine { kind, from: port(from, false), to: port(to, true), via: vec![] }
}

/// Gets the price and builds at the first free spot west of `x`.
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
    for dz in [0, 1, -1, 2, -2, 3, -3] {
        for dx in 0..8 {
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
fn a_tower_carries_a_bench_and_a_clutch_saves_the_pin() {
    let mut content = easy_content();
    let bench = content.find_machine("shaping_bench").unwrap();
    // More than the horse gives.
    content.machines[usize::from(bench.0)].power_w = 36_000;
    let recipe = content.recipes.iter().position(|r| r.machines.contains(&bench)).unwrap();
    let recipe = RecipeId(recipe as u16);
    let inputs = content.recipe(recipe).unwrap().inputs.clone();
    let mut s = Stage::with("power_grid", FAST, content);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let both = [ada, bob];
    let at = s.players[ada].client.me().pos;

    let pond = s.players[ada].placing("millpond_wheel", at.x, at.z + 6000);
    assert_eq!(s.players[ada].client.can(&pond).map(|_| ()), Err(Refusal::NotPossibleHere {}));

    let mill = put_up(&mut s, ada, "horse_mill", at.x + 13000, at.z + 7000);
    let tower = put_up(&mut s, bob, "weight_tower", at.x + 2000, at.z + 7000);
    let clutch = put_up(&mut s, ada, "clutch", at.x - 5000, at.z + 7000);
    let table = put_up(&mut s, bob, "shaping_bench", at.x - 11000, at.z + 7000);
    s.conjure(ada, &["plank", "peg"]);
    let lines = [
        shaft(&s, (mill, "horse_mill"), (tower, "weight_tower")),
        shaft(&s, (tower, "weight_tower"), (clutch, "clutch")),
        shaft(&s, (clutch, "clutch"), (table, "shaping_bench")),
    ];
    for line in lines {
        s.act(ada, line);
    }
    s.conjure(ada, &["barley"]);
    let barley = s.players[ada].has("barley");
    walk_to(&mut s, ada, at.x + 10_000, at.z + 1000);
    let feed = s.players[ada].put(mill, "barley", barley);
    s.act(ada, feed);

    // Nothing else draws, so the weight goes up.
    let full = |s: &Stage, p: usize| s.players[p].client.machine(tower).and_then(|v| v.progress).unwrap_or(0);
    s.until(120, "the weight rises", |s| both.iter().all(|p| full(s, *p) >= 2));

    walk_to(&mut s, bob, at.x - 10_000, at.z + 2000);
    s.act(bob, PlayerCommand::SetRecipe { entity: table, recipe: Some(recipe) });
    for (item, per) in inputs {
        let id = s.content.item(item).unwrap().id.clone();
        s.conjure(bob, &[&id]);
        let amount = s.players[bob].has(&id).min(per * 10);
        let put = s.players[bob].put(table, &id, amount);
        s.act(bob, put);
    }
    s.until(30, "the tower helps", |s| {
        both.iter().all(|p| {
            let power = s.players[*p].client.power(table);
            power.is_some_and(|p| p.demand == 36_000 && p.supply == 36_000)
        })
    });

    walk_to(&mut s, ada, at.x - 4000, at.z + 2000);
    s.act(ada, PlayerCommand::SetRank { entity: clutch, rank: 1 });
    let closed = |s: &Stage, p: usize| s.players[p].client.machine(clutch).is_some_and(|v| v.on);
    s.until(120, "the clutch opens", |s| both.iter().all(|p| !closed(s, *p)));
    for p in both {
        let power = s.players[p].client.power(mill).unwrap();
        assert_eq!((power.supply, power.demand), (24_000, 0));
    }
    // A signal doesn't close what opened for want of power.
    let lever = put_up(&mut s, ada, "signal_lever", at.x - 5000, at.z + 3000);
    walk_to(&mut s, ada, at.x - 4000, at.z + 2000);
    s.act(ada, PlayerCommand::Wire { from: lever, to: clutch, on: true });
    for on in [false, true] {
        s.act(ada, PlayerCommand::SetSwitch { entity: lever, on });
        s.run(20);
        assert!(both.iter().all(|p| !closed(&s, *p)));
    }
    walk_to(&mut s, bob, at.x - 6000, at.z + 2000);
    s.act(bob, PlayerCommand::SetSwitch { entity: clutch, on: true });
    s.until(10, "the clutch is closed", |s| both.iter().all(|p| closed(s, *p)));
    s.run(40);
    // After a player has closed it, the signal opens it and closes it again.
    s.act(ada, PlayerCommand::SetSwitch { entity: lever, on: false });
    s.until(10, "the lever opens it", |s| both.iter().all(|p| !closed(s, *p)));
    s.act(ada, PlayerCommand::SetSwitch { entity: lever, on: true });
    s.until(10, "and closes it", |s| both.iter().all(|p| closed(s, *p)));
    s.run(120);
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);
}
