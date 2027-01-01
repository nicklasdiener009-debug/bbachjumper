//! Chests at the places of the big map, on the test map, which has one between the sites.

mod common;

use common::*;
use ff_api::*;
use ff_base::STEPS_PER_SECOND;
use ff_content::ItemId;

fn goods(g: &Game, player: PlayerId) -> u32 {
    let bag = &g.w.players().get(player).unwrap().bag;
    (0..g.w.content().items.len() as u16).map(|n| bag.count(ItemId(n))).sum()
}

#[test]
fn the_first_of_two_players_gets_the_goods_and_the_chest_fills_again() {
    let mut g = Game::new(real_content());
    let ada = g.me;
    let bo = g.join("Bo", 0);
    let at = g.w.map().blocks().spots[0].pos;
    let before = [goods(&g, ada), goods(&g, bo)];

    let take = PlayerCommand::PickUpFind { at };

    g.walk(at.x, at.z);
    g.run(STEPS_PER_SECOND as u32 * 3);
    assert!(goods(&g, ada) == before[0] && !g.w.cache_is_empty(at), "walking past takes nothing");
    g.act(take.clone());
    assert!(goods(&g, ada) > before[0], "Ada reached for it");
    assert!(g.w.cache_is_empty(at));
    let had = goods(&g, ada);

    // Bo comes too late, also after the world was saved and loaded.
    g.me = bo;
    g.walk(at.x, at.z);
    g.w = loaded(&g.w, &g.w.sections()).unwrap();
    g.run(STEPS_PER_SECOND as u32 * 5);
    assert_eq!(g.attempt(take.clone()), Err(Refusal::NoSuchThing {}));
    assert_eq!((goods(&g, ada), goods(&g, bo)), (had, before[1]));

    // After the time it takes, it is full again for whoever reaches for it.
    let refill = g.w.content().cache_refill_minutes("old_workshop") * 60 * STEPS_PER_SECOND as u32;
    g.run(refill);
    assert!(!g.w.cache_is_empty(at));
    g.act(take);
    assert!(goods(&g, ada) + goods(&g, bo) > had + before[1], "it filled again");
}

/// On the real map: the small finds can be taken, by one of two, and the herds live together. By hand and at night.
#[test]
#[ignore = "needs the map that world/build_map.py makes"]
fn on_the_real_map_finds_are_taken_and_herds_stay_together() {
    let file = std::env::var("FF_MAP").expect("FF_MAP names the map pack");
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file);
    let content = std::sync::Arc::new(real_content());
    let map = ff_terrain::Map::from_pack(&content, &std::fs::read(file).unwrap()).unwrap();
    let w = ff_world::World::new(content.clone(), std::sync::Arc::new(map), 7).unwrap();
    let spots = &w.map().blocks().spots;
    let finds: Vec<_> = spots.iter().filter(|s| s.kind == "forage").collect();
    assert!(finds.len() > 3000, "only {}", finds.len());
    for find in &finds {
        let kind = find.place.rsplit_once('_').unwrap().0;
        assert!(!content.cache_goods(kind).is_empty(), "nothing in {}", find.place);
        assert!(w.map().land().water(find.pos.x, find.pos.z).is_none_or(|level| level < find.pos.y), "{}", find.place);
    }
    for place in w.map().places().iter().filter(|p| p.kind != "visitor_gate" && p.kind != "town" && p.kind != "village")
    {
        assert!(!content.cache_goods(&place.kind).is_empty(), "nothing in the chest of a {}", place.kind);
    }
    let herds = w.game_near(0, &[(0, 0)], u64::MAX);
    assert!(herds.len() > 140, "only {}", herds.len());
    // Each of the first deer has the five others of its herd close by.
    let deer: Vec<_> = herds.iter().filter(|a| a.kind == 0 && a.id < 15).collect();
    assert_eq!(deer.len(), 6);
    for (a, b) in deer.iter().zip(&deer[1..]) {
        assert!((a.x - b.x).abs() < 32_000 && (a.z - b.z).abs() < 32_000, "{a:?} {b:?}");
    }
}

/// Herbs beside the start: one of two players takes them, they stay taken through a save, and grow back sooner than
/// a chest fills.
#[test]
fn what_grows_about_is_taken_once_and_grows_back() {
    let content = std::sync::Arc::new(real_content());
    let mut pack = ff_terrain::Pack::read(&ff_terrain::Map::test_map(&content).to_pack()).unwrap();
    let start = ff_terrain::Map::test_map(&content).start(TeamId(0));
    let at = pack.land.on_ground(start.x + 6000, start.z);
    let herbs = ff_terrain::Spot { kind: "forage".into(), place: "herbs_1".into(), tier: 1, pos: at };
    let old = &pack.blocks;
    let spots = old.spots.iter().cloned().chain([herbs]).collect();
    pack.blocks = ff_terrain::Blocks::new(old.kinds.clone(), old.all().to_vec(), spots).unwrap();
    let map = std::sync::Arc::new(ff_terrain::Map::new(&content, pack).unwrap());
    let mut w = ff_world::World::new(content.clone(), map.clone(), 7).unwrap();
    w.apply(&started(1)).unwrap();
    let me = w.apply(&join("Ada", 0)).unwrap().unwrap();
    let mut g = Game { w, me };
    let bo = g.join("Bo", 0);

    g.walk(at.x, at.z);
    let take = PlayerCommand::PickUpFind { at };
    g.run(STEPS_PER_SECOND as u32);
    assert_eq!(g.has("wild_herb"), 0, "walking past takes nothing");
    g.act(take.clone());
    assert_eq!(g.has("wild_herb"), 3);
    assert!(g.w.cache_is_empty(at));
    g.me = bo;
    g.walk(at.x, at.z);
    g.w = ff_world::World::from_sections(content.clone(), map, &g.w.sections()).unwrap();
    g.run(STEPS_PER_SECOND as u32 * 5);
    assert_eq!(g.attempt(take.clone()), Err(Refusal::NoSuchThing {}), "Bo came too late");

    let grows = content.cache_refill_minutes("herbs");
    assert!(grows < content.cache_refill_minutes("ruin"));
    g.run(grows * 60 * STEPS_PER_SECOND as u32);
    g.act(take);
    let bag = |p| g.w.players().get(p).unwrap().bag.count(g.item("wild_herb"));
    assert_eq!(bag(me) + bag(bo), 6, "they grew back");
}
