//! The two sizes: only the small build, the bite shrinks, growing needs room, and it is saved.

mod common;

use common::*;
use ff_api::*;
use ff_terrain::Map;
use ff_world::World;
use std::sync::Arc;

const SCALE: i32 = 12;

fn game() -> (Game, Arc<Map>) {
    let c = Arc::new(easy_content(true));
    let drawn = Arc::new(Map::test_map(&c));
    let fine = Arc::new(drawn.at_scale(&c, SCALE).unwrap());
    (Game::on(World::new(c, fine, 7).unwrap()), drawn)
}

fn size(g: &Game) -> BodySize {
    g.w.players().get(PlayerId(1)).unwrap().size
}

fn bite(g: &Game) -> PlayerCommand {
    PlayerCommand::Eat { item: g.w.content().find_item("millcap_bite").unwrap() }
}

/// Goods for a chest and a bite, made while still tall: hands make things at any size.
fn provide(g: &mut Game) {
    let chest = g.w.content().machine(g.w.content().find_machine("chest").unwrap()).unwrap();
    let cost: Vec<String> = chest.build_cost.iter().map(|(i, _)| g.w.content().item(*i).unwrap().id.clone()).collect();
    g.conjure(&cost.iter().map(String::as_str).chain(["millcap_bite"]).collect::<Vec<_>>());
}

#[test]
fn only_the_small_build_and_growing_needs_room() {
    let (mut g, _) = game();
    provide(&mut g);
    let start = g.pos();
    assert_eq!(g.try_place("chest", start.x + 30_000, start.z, 0), Err(Refusal::OnlySmall {}));
    assert_eq!(g.try_as(PlayerId(1), PlayerCommand::Grow {}), Err(Refusal::NotPossibleHere {}));

    let eat = bite(&g);
    g.act(eat.clone());
    assert_eq!(size(&g), BodySize::Small);
    // A bite is a bite only once, and what was refused costs nothing.
    assert_eq!(g.try_as(PlayerId(1), eat), Err(Refusal::AlreadySmall {}));
    let chest = g.place("chest", start.x + 2000, start.z, 0);

    // Beside the chest a body as large as the land would stand in it.
    let refused = g.try_as(PlayerId(1), PlayerCommand::Grow {});
    let Err(Refusal::NoRoomToGrow { clear: Some(clear) }) = refused else { panic!("{refused:?}") };
    assert!(clear.distance(g.pos()) > 0);
    assert_eq!(size(&g), BodySize::Small);

    g.act(PlayerCommand::Remove { entity: chest });
    g.act(PlayerCommand::Grow {});
    assert_eq!(size(&g), BodySize::Tall);
    assert_eq!(g.try_place("chest", start.x + 30_000, start.z, 0), Err(Refusal::OnlySmall {}));
}

#[test]
fn a_save_keeps_who_is_small() {
    let (mut g, drawn) = game();
    provide(&mut g);
    let eat = bite(&g);
    g.act(eat);
    let sections = g.w.sections();
    let again = World::from_sections(g.w.content().clone(), drawn, &sections).unwrap();
    assert_eq!(again.players().get(PlayerId(1)).unwrap().size, BodySize::Small);
    assert!(again.sections() == sections);
}

#[test]
fn where_the_land_is_built_on_as_drawn_both_sizes_build() {
    let c = Arc::new(easy_content(true));
    let drawn = Arc::new(Map::test_map(&c));
    let mut g = Game::on(World::new(c, drawn, 7).unwrap());
    provide(&mut g);
    let start = g.pos();
    g.place("chest", start.x + 3000, start.z, 0);
}

#[test]
fn nobody_is_built_in() {
    let (mut g, _) = game();
    let chest = g.w.content().machine(g.w.content().find_machine("chest").unwrap()).unwrap();
    let (wide, cost) = (chest.size.x, chest.build_cost.clone());
    let cost: Vec<String> = cost.iter().map(|(i, _)| g.w.content().item(*i).unwrap().id.clone()).collect();
    for _ in 0..4 {
        g.conjure(&cost.iter().map(String::as_str).collect::<Vec<_>>());
    }
    g.conjure(&["millcap_bite"]);
    let eat = bite(&g);
    g.act(eat);
    let stood = g.pos();
    // A chest on each side leaves a room of one chest, which the last would shut.
    for (x, z) in [(1, 0), (-1, 0), (0, 1)] {
        g.place("chest", stood.x + x * wide, stood.z + z * wide, 0);
    }
    assert_eq!(g.try_place("chest", stood.x, stood.z - wide, 0), Err(Refusal::Blocked {}));
    // A step farther out there is a way round it.
    g.place("chest", stood.x, stood.z - wide - 1000, 0);
}
