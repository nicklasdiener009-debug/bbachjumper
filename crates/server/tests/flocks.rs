//! A flock that one player leads off walks beside them for the other player too, who then takes it over.

mod common;

use common::*;
use ff_animals::wild::SHEEP;
use ff_api::{Axis, Event, PlayerCommand, TeamId};
use ff_base::Pos;
use ff_client_core::{Animal, Note};
use ff_terrain::{Kind, Map, Pack};

fn feet(a: &Animal) -> Pos {
    Pos::new(a.feet[0] as i32, a.feet[1] as i32, a.feet[2] as i32)
}

/// The sheep in this player's picture, the nearest first.
fn sheep(s: &Stage, who: usize) -> Vec<(u64, u16)> {
    let me = s.players[who].client.me().pos;
    let all = s.players[who].client.animals().iter().filter(|a| a.kind == SHEEP);
    let mut all: Vec<_> = all.map(|a| (feet(a).distance(me), a.id)).collect();
    all.sort_unstable();
    all
}

/// Creeps up to the nearest sheep and offers it fodder.
fn coax(s: &mut Stage, who: usize) {
    for _ in 0..60 * 60 {
        let (far, animal) = sheep(s, who)[0];
        if far < 2000 {
            return s.act(who, PlayerCommand::Coax { animal });
        }
        let me = s.players[who].client.me().pos;
        let at = s.players[who].client.animals().iter().find(|a| a.id == animal).map(feet).unwrap();
        let toward = |far: i32| Axis::new(if far.abs() < 500 { 0 } else { 127 * far.signum() as i8 });
        let creep = PlayerCommand::Creep { right: toward(at.x - me.x), forward: toward(at.z - me.z), turn: 0 };
        s.players[who].client.send(creep);
        s.run(5);
    }
    panic!("never got near");
}

#[test]
fn one_leads_the_flock_and_the_other_takes_it_over() {
    let mut content = easy_content();
    for quiet in ["stray_most_per_player", "wolf_every_seconds", "wild_animals"] {
        content.balance.insert(quiet.into(), 0);
    }
    let vale = content.regions.iter().position(|r| r.id == "stonevale").unwrap() as u8;
    let old = Map::test_map(&content);
    let mut pack = Pack::read(&old.to_pack()).unwrap();
    pack.regions = content.regions.iter().map(|r| r.id.clone()).collect();
    pack.land.split_countries(0, vale, vale);
    pack.land.cover_with(Kind::Grass);
    let map = Map::from_pack(&content, &pack.write()).unwrap();
    let start = map.start(TeamId(0));
    let mut s = Stage::on("flocks", FAST, content, map);
    let address = s.invitation();
    let (ada, bo) = (s.join_at(&address, "Ada", 0), s.join_at(&address, "Bo", 1));
    for who in [ada, bo] {
        s.conjure(who, &["fodder"]);
    }
    let world = |s: &Stage| {
        let game = &s.server().game().world;
        game.game_near(game.step(), &[(start.x, start.z)], 600_000)
    };
    let near = |a: &ff_animals::wild::Seen| Pos::new(a.x, 0, a.z).distance2(Pos::new(start.x, 0, start.z));
    let first = world(&s).into_iter().filter(|a| a.kind == SHEEP).min_by_key(near).unwrap();
    // Not too near at once, or they run.
    let beside = Pos::new(first.x + (start.x - first.x).signum() * 40_000, 0, first.z);
    for who in [ada, bo] {
        walk_to(&mut s, who, beside);
    }
    coax(&mut s, ada);
    let told = |s: &Stage, who: usize| {
        let coaxed = |n: &&Note| matches!(n, Note::Event(Event::Coaxed { kind: SHEEP, .. }));
        s.players[who].notes.iter().filter(coaxed).count()
    };
    s.until(5, "both hear of it", |s| told(s, ada) == 1 && told(s, bo) == 1);
    let led = |s: &Stage, who: usize| {
        let at = s.players[who].client.me().pos;
        let beside = |a: &&Animal| a.kind == SHEEP && feet(a).within(at, 7000);
        // As the other one sees it.
        s.players[ada + bo - who].client.animals().iter().filter(beside).count()
    };
    walk_to(&mut s, ada, beside);
    s.until(20, "the flock is with Ada", |s| led(s, ada) >= 3);
    coax(&mut s, bo);
    walk_to(&mut s, bo, beside.plus(Pos::new(0, 0, 25_000)));
    s.until(20, "the flock is with Bo", |s| led(s, bo) >= 3 && led(s, ada) == 0);
}
