//! A world on a land that is built on twelve times as finely as it was drawn.

mod common;

use common::*;
use ff_api::Refusal;
use ff_base::STEPS_PER_SECOND;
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
fn a_tall_one_reaches_as_far_as_their_arm() {
    let (mut g, _) = game();
    let cost = g.w.content().machine(g.w.content().find_machine("chest").unwrap()).unwrap().build_cost.clone();
    for (item, _) in cost {
        let id = g.w.content().item(item).unwrap().id.clone();
        g.conjure(&[&id]);
    }
    let start = g.pos();
    // Far beyond what the small could reach, and an arm's length for someone as big as the land.
    g.place("chest", start.x + 60_000, start.z, 0);
    let far = g.try_place("chest", start.x + 30_000 * SCALE, start.z, 0);
    assert_eq!(far, Err(Refusal::TooFar {}));
}
