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

fn jump() -> PlayerCommand {
    let (right, forward) = (Axis::default(), Axis::default());
    PlayerCommand::Move { right, forward, turn: 0, jump: true, sprint: false }
}

#[test]
fn nobody_changes_size_in_mid_air() {
    let (mut g, _) = game();
    provide(&mut g);
    for change in [bite(&g), PlayerCommand::Grow {}] {
        let floor = g.pos().y;
        g.act(jump());
        g.run(2);
        assert!(g.pos().y > floor, "in the air");
        assert_eq!(g.try_as(PlayerId(1), change.clone()), Err(Refusal::NotPossibleHere {}));
        g.act(stand());
        g.run(200);
        assert_eq!(g.pos().y, floor, "landed");
        g.act(change);
    }
    assert_eq!(size(&g), BodySize::Tall);
}

#[test]
fn whoever_grows_lets_go_of_the_crank() {
    let (mut g, _) = game();
    provide(&mut g);
    let crank = g.w.content().machine(g.w.content().find_machine("hand_crank").unwrap()).unwrap();
    let cost: Vec<String> = crank.build_cost.iter().map(|(i, _)| g.w.content().item(*i).unwrap().id.clone()).collect();
    g.conjure(&cost.iter().map(String::as_str).collect::<Vec<_>>());
    let eat = bite(&g);
    g.act(eat);
    let start = g.pos();
    // Beyond where a full body stands, and within reach of the small one.
    let crank = g.place("hand_crank", start.x + 5000, start.z, 0);
    let take = |g: &mut Game| {
        let refused = g.try_as(PlayerId(1), PlayerCommand::Crank { machine: crank, on: true });
        assert_eq!(refused, Ok(()));
    };
    take(&mut g);
    g.act(PlayerCommand::Grow {});
    // Another takes hold at once, so the first holds it no longer.
    let bo = g.join("Bo", 0);
    g.me = bo;
    g.conjure(&["millcap_bite"]);
    let eat = bite(&g);
    g.act(eat);
    g.act(PlayerCommand::Crank { machine: crank, on: true });
}

#[test]
fn growing_moves_nobody_else() {
    let (mut g, _) = game();
    provide(&mut g);
    let first = g.me;
    let bo = g.join("Bo", 0);
    let eat = bite(&g);
    g.act(eat);
    g.me = bo;
    g.conjure(&["millcap_bite"]);
    let eat = bite(&g);
    g.act(eat);
    let stood = g.pos();
    g.me = first;
    g.act(PlayerCommand::Grow {});
    g.run(40);
    g.me = bo;
    assert_eq!(g.pos(), stood);
}
