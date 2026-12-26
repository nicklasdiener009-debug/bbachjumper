//! Two players of a team crack a rock together, while a stranger only sees that something happened there.

#[path = "common/clocked.rs"]
mod clocked;
mod common;

use common::*;
use ff_api::{Event, PlayerCommand, VeinSign};
use ff_base::Pos;
use ff_client_core::Note;
use ff_terrain::{Map, Pack};

fn heard(s: &Stage, who: usize) -> Vec<VeinSign> {
    let vein = |n: &Note| match n {
        Note::Event(Event::Vein { sign, .. }) => Some(*sign),
        _ => None,
    };
    s.players[who].notes.iter().filter_map(vein).collect()
}

fn walk_to(s: &mut Stage, who: usize, to: Pos) {
    let toward = |far: i32| if far.abs() < 1000 { 0 } else { 127 * far.signum() as i8 };
    for _ in 0..60 * 30 {
        let at = s.players[who].client.me().pos;
        let step = [toward(to.x - at.x), toward(to.z - at.z)];
        s.players[who].client.send(walk(step[0], step[1]));
        s.run(5);
        if step == [0, 0] {
            return;
        }
    }
    panic!("never got to {to:?}");
}

#[test]
fn one_builds_the_fire_and_the_other_throws_the_water() {
    let mut s = Stage::clocked("veins");
    let (ada, bob, eve) = (s.join("Ada", 0), s.join("Bob", 0), s.join("Eve", 1));
    let iron = s.players[ada].item("iron_ore");
    let start = s.players[ada].client.me().pos;
    let content = s.content.clone();
    let ore = |d: &ff_terrain::OrePlace| content.resource(d.resource).unwrap().item == iron;
    let places = s.map.surface_deposits().filter(|(_, d)| ore(d)).map(|(_, d)| d.pos);
    let vein = places.min_by_key(|p| p.distance2(start)).unwrap();

    s.conjure(ada, &["oak_log", "plank"]);
    for who in [ada, bob] {
        walk_to(&mut s, who, vein.plus(Pos::new(0, 0, -4000)));
    }
    let place = s.players[ada].placing("fire_stack", vein.x, vein.z - 1500);
    let fire = s.build(ada, place);
    s.until(80, "the glow", |s| [ada, bob].iter().all(|p| heard(s, *p) == [VeinSign::Lit {}, VeinSign::Glows {}]));
    s.act(bob, PlayerCommand::Quench { fire });
    s.until(10, "the ore", |s| [ada, bob].iter().all(|p| s.players[*p].client.parcels().len() == 1));
    let cracked = heard(&s, ada).pop().unwrap();
    assert!(matches!(cracked, VeinSign::Cracked { item, amount } if item == iron && amount >= 30), "{cracked:?}");
    assert!(heard(&s, eve).is_empty());
    assert!(s.players[eve].client.parcels().is_empty());

    // The ore is as good as any other, and the stack is gone for both.
    let (&id, parcel) = s.players[ada].client.parcels().iter().next().unwrap();
    let amount = parcel.items[0].1;
    s.act(ada, PlayerCommand::Take { entity: id, item: iron, amount });
    s.until(10, "it in the bag", |s| s.players[ada].has("iron_ore") == amount);
    assert!(s.attempt(bob, PlayerCommand::Quench { fire }).is_err());
}

/// One opens the gate at the clay that the other built, and lets logs go to the boom that the other waits at.
#[test]
fn water_works_for_two() {
    let mut content = easy_content();
    content.balance.insert("flood_fills_seconds".into(), 12);
    let start = Map::test_map(&content).start(ff_api::TeamId(0));
    let mut pack = Pack::read(&Map::test_map(&content).to_pack()).unwrap();
    let river = |x: i32, z: i32| (z - start.z + 20_000).abs() <= 6000 && (x - start.x).abs() <= 60_000;
    pack.land.set_water(|x, z| river(x, z).then_some(start.y / 10 + 40));
    let map = Map::new(&content, pack).unwrap();
    let mut s = Stage::on("water", REAL, content, map).on_the_clock();
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));

    s.conjure(ada, &["oak_log", "plank", "nail"]);
    s.conjure(bob, &["oak_log", "nail"]);
    let bank = start.z - 32_000;
    walk_to(&mut s, bob, Pos::new(start.x + 24_000, start.y, bank + 26_000));
    walk_to(&mut s, ada, Pos::new(start.x, start.y, bank + 26_000));
    let boom = s.players[bob].placing("log_boom", start.x + 24_000, bank + 21_000);
    s.build(bob, boom);
    let slide = s.players[ada].placing("log_slide", start.x, bank + 20_000);
    let slide = s.build(ada, slide);
    let logs = s.players[ada].has("oak_log");
    assert!(logs > 0);
    s.act(ada, PlayerCommand::Release { entity: slide });
    // Both see them come down the river, on the water.
    s.until(10, "floating logs", |s| [ada, bob].iter().all(|p| s.players[*p].client.floating().count() > 1));
    let ([x, y, z], item) = s.players[bob].client.floating().next().unwrap();
    assert_eq!(item, s.players[bob].item("oak_log"));
    assert!((y - start.y as f32 / 1000.0 - 0.4).abs() < 0.4 && river((x * 1000.0) as i32, (z * 1000.0) as i32));
    // Without the slide they float on where they are.
    let before = s.players[bob].client.floating().next().unwrap().0;
    s.act(ada, PlayerCommand::Remove { entity: slide });
    s.until(10, "no slide", |s| s.players[bob].client.building().get(slide).is_none());
    let after = s.players[bob].client.floating().next().unwrap().0;
    assert!((after[0] - before[0]).hypot(after[2] - before[2]) < 5.0, "{before:?} {after:?}");
    s.until(60, "the logs at the boom", |s| s.players[bob].client.parcels().len() == 1);
    assert_eq!(s.players[bob].client.parcels().values().next().unwrap().items[0].1, logs);
    s.until(5, "an empty river", |s| [ada, bob].iter().all(|p| s.players[*p].client.floating().count() == 0));
    let landed = |s: &Stage, who| heard(s, who).iter().any(|v| matches!(v, VeinSign::Landed { .. }));
    s.until(10, "word of it", |s| landed(s, ada) && landed(s, bob));

    let clay = s.players[ada].item("clay");
    let found = s.content.clone();
    let of_clay = |d: &ff_terrain::OrePlace| found.resource(d.resource).unwrap().item == clay;
    let places = s.map.surface_deposits().filter(|(_, d)| of_clay(d)).map(|(_, d)| d.pos);
    let vein = places.min_by_key(|p| p.distance2(start)).unwrap();
    for who in [ada, bob] {
        walk_to(&mut s, who, vein.plus(Pos::new(0, 0, -5000)));
    }
    s.conjure(ada, &["oak_log"]);
    let gate = s.players[ada].placing("flood_gate", vein.x, vein.z - 1500);
    let gate = s.build(ada, gate);
    s.until(20, "a full gate", |s| heard(s, bob).contains(&VeinSign::Full {}));
    s.act(bob, PlayerCommand::Release { entity: gate });
    s.until(10, "the clay", |s| [ada, bob].iter().all(|p| s.players[*p].client.parcels().len() == 2));
}
