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

/// A fight counts in the millimetres of its fighters: the small fight at their own size, and a body doesn't change
/// size with a weapon out.
#[test]
fn a_small_fighter_keeps_their_own_size_and_cannot_grow_with_a_weapon_out() {
    let (mut g, drawn) = game();
    provide(&mut g);
    let eat = bite(&g);
    g.act(eat);
    let start = g.pos();
    g.act(PlayerCommand::Draw {});
    for _ in 0..30 {
        g.w.advance();
    }
    assert_eq!(g.try_as(PlayerId(1), PlayerCommand::Grow {}), Err(Refusal::Busy {}));

    let groups = g.w.fights().groups();
    assert!(groups.iter().any(|group| group.field.scale == 1), "the fight is at the small size");

    // Walking forward for a second with the sword out goes as far as a small body walks, not twelve times that.
    for _ in 0..ff_base::STEPS_PER_SECOND {
        let command = PlayerCommand::Fight {
            seen: g.w.step() + 1,
            yaw: 0,
            pitch: 50_000,
            turn: 0,
            reach: 0,
            buttons: 0,
            right: Axis::new(0),
            forward: Axis::new(127),
        };
        g.act(command);
        g.run(1);
    }
    let gone = g.pos().distance(start);
    assert!(gone > 300 && gone < 6000, "went {gone}");

    let sections = g.w.sections();
    let again = World::from_sections(g.w.content().clone(), drawn, &sections).unwrap();
    assert!(again.sections() == sections);
}
