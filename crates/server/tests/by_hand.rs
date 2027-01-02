//! Goods taken off a belt with two players: both copies of the site stay the server's.

mod common;

use common::*;
use ff_api::*;
use ff_content::{Flow, PortKind};

#[test]
fn one_lays_a_belt_and_the_other_takes_the_goods_off_it() {
    let mut s = Stage::new("by_hand", FAST);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let at = s.players[ada].client.me().pos;
    let chest = build_paid(&mut s, ada, "chest", at.x + 3000, at.z + 3000);
    s.conjure(ada, &["cog_wheel", "plank"]);
    let splitter = {
        let id = s.content.find_transport("splitter").unwrap();
        let PlayerCommand::Place { pos, turn, .. } = s.players[ada].placing("chest", at.x + 3000, at.z + 9000) else {
            unreachable!()
        };
        s.build(ada, PlayerCommand::Place { kind: BuildKind::Junction { id }, pos, turn })
    };
    let chest_ports = &s.content.machine(s.content.find_machine("chest").unwrap()).unwrap().ports;
    let out = chest_ports.iter().position(|p| p.kind == PortKind::Belt && p.flow == Flow::Out).unwrap();
    let (from, to) = (PortRef { entity: chest, port: out as u8 }, PortRef { entity: splitter, port: 0 });
    let kind = s.content.find_transport("belt_1").unwrap();
    // The belt's own price, for every started metre.
    for (item, _) in s.content.transport(kind).unwrap().build_cost.clone() {
        let id = s.content.item(item).unwrap().id.clone();
        for _ in 0..3 {
            let more = s.players[ada].conjuring(&id);
            s.act(ada, more);
        }
    }
    s.run(20);
    s.conjure(ada, &["plank"]);
    let belt = s.build(ada, PlayerCommand::PlaceLine { kind, from, to, via: vec![] });
    let planks = s.players[ada].has("plank").min(8);
    let put = s.players[ada].put(chest, "plank", planks);
    s.act(ada, put);
    s.run(200);

    let item = s.players[bob].item("plank");
    let before = s.players[bob].has("plank");
    s.act(bob, PlayerCommand::Take { entity: belt, item, amount: 2 });
    s.until(20, "planks in the hand", |s| s.players[bob].has("plank") == before + 2);
    s.run(200);
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);
}

/// One grid step between two facing openings is enough for a belt, whichever way they look, and
/// goods cross it.
#[test]
fn a_belt_of_one_grid_step_joins_two_facing_openings() {
    let mut s = Stage::new("short_belt", FAST);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let at = s.players[ada].client.me().pos;
    let c = s.content.clone();
    let chest = c.find_machine("chest").unwrap();
    let ports = &c.machine(chest).unwrap().ports;
    let out = ports.iter().position(|p| p.kind == PortKind::Belt && p.flow == Flow::Out).unwrap();
    let kind = c.find_transport("belt_1").unwrap();
    // Chests of 3 m with 500 mm between them: the second one lies this way from the first.
    let shifts = [(0, 3500), (3500, 0), (0, -3500), (-3500, 0)];
    let spots = [(5000, 5000), (-5000, 5000), (-5000, -5000), (5000, -5000)];
    for (turn, (shift, spot)) in shifts.into_iter().zip(spots).enumerate() {
        let place = |s: &mut Stage, x: i32, z: i32| {
            for (item, n) in &c.machine(chest).unwrap().build_cost {
                let item = c.item(*item).unwrap().id.as_str();
                while s.players[ada].has(item) < *n {
                    s.conjure(ada, &[item]);
                }
            }
            let PlayerCommand::Place { kind, pos, .. } = s.players[ada].placing("chest", x, z) else { unreachable!() };
            s.build(ada, PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(turn as u8) })
        };
        let first = place(&mut s, at.x + spot.0, at.z + spot.1);
        let second = place(&mut s, at.x + spot.0 + shift.0, at.z + spot.1 + shift.1);
        for (item, n) in &c.transport(kind).unwrap().build_cost {
            let item = c.item(*item).unwrap().id.as_str();
            while s.players[ada].has(item) < *n {
                s.conjure(ada, &[item]);
            }
        }
        let (from, to) = (PortRef { entity: first, port: out as u8 }, PortRef { entity: second, port: 0 });
        let belt = s.build(ada, PlayerCommand::PlaceLine { kind, from, to, via: vec![] });
        assert!(belt != second, "turn {turn}: no belt between the chests");
        s.conjure(ada, &["plank"]);
        let put = s.players[ada].put(first, "plank", 1);
        s.act(ada, put);
        s.until(20, "the plank in the second chest", |s| s.players[bob].inside(second, "plank") == 1);
    }
    s.run(200);
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);
}
