//! Grass that one player sets alight burns for the other too, and is black for whoever comes later.

mod common;

use common::*;
use ff_api::{Event, TeamId, BURN_MM};
use ff_base::Pos;
use ff_client_core::Note;
use ff_terrain::{Map, Pack};

#[test]
fn both_players_and_a_late_one_see_the_same_fire() {
    let mut content = easy_content();
    content.balance.insert("season_minutes".into(), 1);
    let meadow = content.regions.iter().position(|r| r.id == "dyers_meadow").unwrap() as u8;
    let old = Map::test_map(&content);
    let mut pack = Pack::read(&old.to_pack()).unwrap();
    pack.regions = content.regions.iter().map(|r| r.id.clone()).collect();
    pack.land.split_countries(0, meadow, meadow);
    let map = Map::from_pack(&content, &pack.write()).unwrap();
    let start = map.start(TeamId(0));
    let mut s = Stage::on("grass-fire", FAST, content, map);
    let address = s.invitation();
    let (ada, bo) = (s.join_at(&address, "Ada", 0), s.join_at(&address, "Bo", 0));
    s.conjure(ada, &["oak_log", "plank"]);
    let now = |s: &Stage| s.server().game().world.tick();
    // The weather of every world is the same: the first summer is dry.
    s.until(120, "summer", |s| s.content.season_look(now(s))[0] > 600);
    let iron = s.map.surface_deposits().map(|(_, d)| d.pos).min_by_key(|p| p.distance2(start)).unwrap();
    walk_to(&mut s, ada, iron.plus(Pos::new(0, 0, -5000)));
    let place = s.players[ada].placing("fire_stack", iron.x, iron.z - 1500);
    s.build(ada, place);
    let seen = |s: &Stage, who: usize| s.players[who].client.burnt().keys().copied().collect::<Vec<_>>();
    s.until(10, "the fire", |s| [ada, bo].iter().all(|p| !seen(s, *p).is_empty()));
    for who in [ada, bo] {
        assert!(s.players[who].notes.iter().any(|n| matches!(n, Note::Event(Event::GrassFire { .. }))));
    }
    s.until(90, "the end of the fire", |s| {
        s.server().game().world.burnt_around(start, 400_000).all(|(_, left)| left == 0)
    });
    s.run(120);
    let real: Vec<_> = s.server().game().world.burnt_around(start, 400_000).map(|(at, _)| at).collect();
    assert!(real.iter().all(|(x, z)| (x * BURN_MM - iron.x).abs() < 200_000 && (z * BURN_MM - iron.z).abs() < 200_000));
    assert!(!real.is_empty());
    let cy = s.join_at(&address, "Cy", 0);
    s.until(20, "Cy knows", |s| [ada, bo, cy].iter().all(|p| seen(s, *p) == real));
}
