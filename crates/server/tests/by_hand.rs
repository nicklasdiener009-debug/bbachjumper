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

#[test]
fn a_full_bag_loses_nothing_to_making() {
    let mut s = Stage::new("full_bag", FAST);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let plank = s.content.find_recipe("plank").unwrap(); // 2 logs, 3 planks
    let fill = |s: &mut Stage, who: usize| {
        s.conjure(who, &["oak_log"]);
        while s.players[who].client.slots().iter().any(Option::is_none) {
            let more = s.players[who].conjuring("iron_ore");
            s.act(who, more);
            s.run(20);
        }
    };
    fill(&mut s, ada);
    fill(&mut s, bob);
    let logs = s.players[ada].has("oak_log");
    assert!(logs > 2);
    let make = PlayerCommand::CraftByHand { recipe: plank, times: 1 };
    assert_eq!(s.attempt(ada, make.clone()), Err(Refusal::NoRoom {}));
    assert_eq!(s.attempt(bob, make.clone()), Err(Refusal::NoRoom {}));
    s.run(120);
    assert_eq!(s.players[ada].has("oak_log"), logs);

    // Bob makes room and gets his planks; Ada, still full, keeps every log.
    let (item, amount) =
        (s.players[bob].item("iron_ore"), s.content.item(s.players[bob].item("iron_ore")).unwrap().stack);
    s.act(bob, PlayerCommand::DropItems { item, amount });
    s.act(bob, make);
    s.until(20, "planks", |s| s.players[bob].has("plank") == 3);
    assert_eq!(s.players[bob].has("oak_log"), logs - 2);
    assert_eq!((s.players[ada].has("oak_log"), s.players[ada].has("plank")), (logs, 0));
}

#[test]
fn two_make_things_from_one_chest() {
    let mut s = Stage::new("from_chest", FAST);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let at = s.players[ada].client.me().pos;
    let chest = build_paid(&mut s, ada, "chest", at.x + 2500, at.z);
    s.conjure(ada, &["oak_log"]);
    let put = s.players[ada].put(chest, "oak_log", 6);
    s.act(ada, put);
    let rest = PlayerCommand::DropItems { item: s.players[ada].item("oak_log"), amount: s.players[ada].has("oak_log") };
    s.act(ada, rest);
    s.until(20, "logs in both copies", |s| [ada, bob].iter().all(|p| s.players[*p].inside(chest, "oak_log") == 6));
    let log = s.players[bob].item("oak_log");
    assert_eq!(s.players[bob].client.goods_in_reach().get(&log), Some(&6));

    let planks = s.players[ada].has("plank");
    let make = PlayerCommand::CraftByHand { recipe: s.content.find_recipe("plank").unwrap(), times: 2 };
    s.act(ada, make.clone());
    s.act(bob, make);
    // Six logs are enough for three of the four runs.
    let made = |s: &Stage| s.players[ada].has("plank") - planks + s.players[bob].has("plank");
    s.until(40, "nine planks", |s| made(s) == 9);
    s.run(300);
    assert_eq!((made(&s), s.players[bob].inside(chest, "oak_log")), (9, 0));
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);
}
