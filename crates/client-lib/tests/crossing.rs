//! Two players set off on an expedition, and what is drawn of the factory goes on there.

#[path = "../../server/tests/common/mod.rs"]
mod common;

use common::*;
use ff_api::TeamId;
use ff_client_core::Client;
use ff_game::Drawing;
use ff_server::Options;
use ff_terrain::{Map, Pack, Place};
use std::sync::Arc;

#[test]
fn the_picture_goes_on_in_the_younger_world_of_an_expedition() {
    let mut s = Stage::new("crossing-drawn", FAST);
    let at = s.map.start(TeamId(0));
    let mut pack = Pack::read(&s.map.to_pack()).unwrap();
    let place = |kind: &str, x| Place { kind: kind.into(), x: at.x + x, z: at.z };
    pack.places.extend([place("entrance", 0), place("entrance", 3000), place("exit", 3000)]);
    let round = Arc::new(Map::from_pack(&s.content, &pack.write()).unwrap());
    s.server.take().unwrap().stop().unwrap();
    s.start(Options { round_maps: vec![round.clone()], ..open() });
    for name in ["Ada", "Bob"] {
        let address = s.invitation();
        let client = s.client(&address, name, 0).with_round_land(round.clone());
        s.players.push(Player { client, notes: vec![] });
        let n = s.players.len() - 1;
        s.until(30, "a bag", |s| !s.players[n].client.slots().is_empty());
    }
    let marks = "model belt_1\n";
    let mut drawings = [0, 1].map(|_| Drawing::new(marks).unwrap());
    let mut clocks = |s: &Stage| {
        let clock = |(d, p): (&mut Drawing, &Player)| d.show(&p.client, &[], &[], &[]).clock;
        drawings.iter_mut().zip(&s.players).map(clock).collect::<Vec<_>>()
    };
    s.run(1200);
    let home = s.players[0].client.world_id();
    let before = clocks(&s);
    assert!(before.iter().all(|c| *c > 15.0), "{before:?}");
    for n in 0..2 {
        s.players[n].client.ready(true);
    }
    let away = |c: &Client| c.world_id() != home && !c.slots().is_empty();
    s.until(30, "the round", |s| s.players.iter().all(|p| away(&p.client)));
    s.run(60);
    let there = clocks(&s);
    s.run(120);
    let later = clocks(&s);
    let moved = |(a, b): (&f32, &f32)| (0.5..10.0).contains(&(b - a));
    assert!(there.iter().zip(&later).all(moved), "{there:?} {later:?}");
}
