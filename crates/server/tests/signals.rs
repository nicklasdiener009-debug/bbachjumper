//! Factory logic with two players of one team and one of another: a full chest stops the machine beside it.

mod common;

use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_client_core::MachineState;

#[test]
fn a_full_chest_stops_a_machine_for_both_players() {
    let mut s = Stage::with("signals", FAST, easy_content());
    let (ada, bob, eve) = (s.join("Ada", 0), s.join("Bob", 0), s.join("Eve", 1));
    let both = [ada, bob];
    let at = s.players[ada].client.me().pos;
    let chest = build_paid(&mut s, ada, "chest", at.x + 3000, at.z);
    let hearth = build_paid(&mut s, ada, "hearth", at.x, at.z + 5000);
    let device = |s: &mut Stage, who: usize, id: &str, x: i32, z: i32| {
        let kind = s.content.find_transport(id).unwrap();
        let cost = s.content.transport(kind).unwrap().build_cost.clone();
        let names: Vec<String> = cost.iter().map(|(i, _)| s.content.item(*i).unwrap().id.clone()).collect();
        s.conjure(who, &names.iter().map(String::as_str).collect::<Vec<_>>());
        let pos = Pos::new(x, s.players[who].client.land().height(x, z), z);
        s.build(who, PlayerCommand::Place { kind: BuildKind::Junction { id: kind }, pos, turn: QuarterTurn::default() })
    };
    let sensor = device(&mut s, ada, "signal_sensor", at.x + 3000, at.z - 3000);
    let gate = device(&mut s, bob, "signal_gate", at.x, at.z - 3000);
    let wire = |from, to, on| PlayerCommand::Wire { from, to, on };

    // The server says no to nonsense, to strangers, and to a rope for nothing.
    assert_eq!(s.attempt(ada, wire(chest, hearth, true)), Err(Refusal::NotPossibleHere {}));
    assert_eq!(s.attempt(ada, wire(sensor, EntityId(9999), true)), Err(Refusal::NoSuchThing {}));
    assert_eq!(s.attempt(eve, wire(chest, sensor, true)), Err(Refusal::NotYours {}));
    let steals = PlayerCommand::SetSignal { entity: gate, signal: Signal::Any {} };
    assert_eq!(s.attempt(eve, steals), Err(Refusal::NotYours {}));

    // One ties the first ropes, the other the last.
    s.act(ada, wire(chest, sensor, true));
    s.act(ada, wire(sensor, gate, true));
    s.act(bob, PlayerCommand::SetSignal { entity: gate, signal: Signal::Neither {} });
    s.act(bob, wire(gate, hearth, true));
    let on = |s: &Stage, who: usize| s.players[who].client.signals(hearth).is_some_and(|x| x.on);
    s.run(60);
    assert!(both.iter().all(|p| on(&s, *p)), "there is room, so it is on");
    for p in both {
        let seen = s.players[p].client.signals(gate).unwrap();
        assert_eq!((seen.signal, seen.inputs, seen.outputs), (Some(Signal::Neither {}), vec![sensor], vec![hearth]));
    }

    let c = s.content.clone();
    let slots = c.machine(c.find_machine("chest").unwrap()).unwrap().slots;
    // One of each kind takes a place for itself.
    let goods: Vec<String> =
        c.items.iter().filter(|i| c.find_recipe(&format!("~{}", i.id)).is_some()).map(|i| i.id.clone()).collect();
    for item in goods.iter().take(usize::from(slots)) {
        s.conjure(bob, &[item]);
        let one = s.players[bob].put(chest, item, 1);
        s.act(bob, one);
        let rest = s.players[bob].has(item);
        s.attempt(bob, PlayerCommand::DropItems { item: c.find_item(item).unwrap(), amount: rest }).ok();
    }
    s.until(10, "the full chest switches the hearth off for both", |s| {
        both.iter().all(|p| {
            !on(s, *p) && s.players[*p].client.machine(hearth).is_some_and(|m| m.state == MachineState::SwitchedOff)
        })
    });
    // By hand it goes on only until the next step.
    s.act(ada, PlayerCommand::SetSwitch { entity: hearth, on: true });
    s.until(10, "the signal is stronger", |s| both.iter().all(|p| !on(s, *p)));
    s.act(ada, PlayerCommand::Take { entity: chest, item: c.find_item(&goods[0]).unwrap(), amount: 1 });
    s.until(10, "a free place switches it on again", |s| both.iter().all(|p| on(s, *p)));
    s.run(120);
    // Both of the team know of the ropes around them, the other team of none.
    let roped = |s: &Stage, p: usize| s.players[p].client.ropes(s.players[p].client.me().feet, 100_000.0).len();
    assert_eq!([ada, bob, eve].map(|p| roped(&s, p)), [3, 3, 0]);
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);

    // Too far to reach either end.
    go(&mut s, ada, at.x - 30_000);
    assert_eq!(s.attempt(ada, wire(sensor, gate, false)), Err(Refusal::TooFar {}));
    s.act(bob, wire(sensor, gate, false));
    s.until(10, "without an input the gate says nothing", |s| !on(s, bob));
}
