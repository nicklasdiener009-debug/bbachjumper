//! A world on a land that is built on twelve times as finely as it was drawn.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_content::ClockId;
use ff_factory::Aid;
use ff_terrain::Map;
use ff_world::World;
use std::sync::Arc;

const SCALE: i32 = 12;

/// The game, and the land as its pack draws it.
fn game() -> (Game, Arc<Map>) {
    let c = Arc::new(easy_content(true));
    let drawn = Arc::new(Map::test_map(&c));
    let fine = Arc::new(drawn.at_scale(&c, SCALE).unwrap());
    (Game::on(World::new(c, fine, 7).unwrap()), drawn)
}

#[test]
fn a_save_remembers_how_finely_the_land_is_built_on() {
    let (mut g, drawn) = game();
    g.run(20 * STEPS_PER_SECOND as u32);
    let sections = g.w.sections();
    let mut again = World::from_sections(g.w.content().clone(), drawn.clone(), &sections).unwrap();
    assert_eq!(again.map().scale(), SCALE);
    assert!(again.sections() == sections);
    for _ in 0..20 * STEPS_PER_SECOND {
        g.w.advance();
        again.advance();
    }
    assert!(again.sections() == g.w.sections(), "the loaded world goes its own way");
    // Without a word about it, a world is built on as its land is drawn.
    let usual = World::new(g.w.content().clone(), drawn.clone(), 7).unwrap();
    assert!(usual.sections().len() < World::new(g.w.content().clone(), g.w.map().clone(), 7).unwrap().sections().len());
}

#[test]
fn a_hand_reaches_as_far_as_the_body_is_large() {
    let (mut g, _) = game();
    let cost = g.w.content().machine(g.w.content().find_machine("chest").unwrap()).unwrap().build_cost.clone();
    for (item, _) in cost {
        let id = g.w.content().item(item).unwrap().id.clone();
        g.conjure(&[&id]);
    }
    let start = g.pos();
    // Far beyond the small hand, and an arm's length for someone as large as the land: it finds no tree there
    // instead of being too far.
    let at = Pos::new(start.x + 40_000, start.y, start.z);
    assert_ne!(g.try_as(PlayerId(1), PlayerCommand::Chop { at }), Err(Refusal::TooFar {}));
    g.shrink();
    assert_eq!(g.try_place("chest", start.x + 30_000, start.z, 0), Err(Refusal::TooFar {}));
    g.place("chest", start.x + 20_000, start.z, 0);
}

#[test]
fn a_clock_is_mended_where_the_land_has_it() {
    let mut c = easy_content(true);
    let drawn = Map::test_map(&c);
    let spawn = World::new(Arc::new(c.clone()), Arc::new(drawn.at_scale(&c, SCALE).unwrap()), 7)
        .unwrap()
        .map()
        .start(TeamId(0));
    // The content says where a clock stands in millimetres of the land.
    (c.clocks[0].x, c.clocks[0].z) = (spawn.x / SCALE, spawn.z / SCALE);
    c.clocks[0].reach_mm = 100_000;
    c.clocks[0].strength_pct = 20;
    c.clocks[0].goods.iter_mut().for_each(|(_, n)| *n = 1);
    let c = Arc::new(c);
    let fine = Arc::new(drawn.at_scale(&c, SCALE).unwrap());
    let mut g = Game::on(World::new(c, fine, 7).unwrap());
    let goods = g.w.content().clocks[0].goods.clone();
    let clock = ClockId(0);
    let names: Vec<String> = goods.iter().map(|(i, _)| g.w.content().item(*i).unwrap().id.clone()).collect();
    g.conjure(&names.iter().map(String::as_str).collect::<Vec<_>>());
    for &(item, amount) in &goods {
        g.act(PlayerCommand::GiveForClock { clock, bonus: 0, item, amount });
    }
    assert!(g.w.progress().clock_looks(g.w.content(), TeamId(0))[0].mended);

    // A bench beside it, well within its reach as the land measures it, is helped.
    let bench = g.w.content().machine(g.w.content().find_machine("joiner_bench").unwrap()).unwrap();
    let cost: Vec<String> = bench.build_cost.iter().map(|(i, _)| g.w.content().item(*i).unwrap().id.clone()).collect();
    g.conjure(&cost.iter().map(String::as_str).collect::<Vec<_>>());
    g.shrink();
    let built = g.place("joiner_bench", spawn.x + 20_000, spawn.z + 20_000, 0);
    let (item, _) = goods[0];
    g.conjure(&[&names[0]]);
    g.act(PlayerCommand::GiveForClock { clock, bonus: 2, item, amount: 0 });
    g.run(61);
    assert_eq!(g.w.factory().aid(built), Some(Aid { speed: 0, force: 20 }));
}
