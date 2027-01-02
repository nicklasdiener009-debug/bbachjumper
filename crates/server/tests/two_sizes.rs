//! Two players of two sizes on a real server: one bites and shrinks, both see it, only the small one builds, and it
//! stays so after a restart.

mod common;

use common::*;
use ff_api::{BuildKind, Marked, PlayerCommand, PlayerId, QuarterTurn, Refusal};
use ff_base::Pos;
use ff_client_core::Use;
use std::sync::Arc;

const SCALE: i32 = 12;

/// A world built on twelve times as finely as the land is drawn. The players have the land as their pack draws it.
fn stage(name: &str) -> Stage {
    let mut s = Stage::new(name, FAST);
    s.server.take();
    std::fs::remove_dir_all(&s.folder.0).unwrap();
    let drawn = s.map.clone();
    s.map = Arc::new(drawn.at_scale(&s.content, SCALE).unwrap());
    s.start(ff_server::Options { new: Some(7), ..open() });
    s.map = drawn;
    s
}

fn factor(s: &Stage, who: usize, of: Option<PlayerId>) -> i32 {
    s.players[who].client.size_of(of.map(|p| p.0)).factor
}

fn provide(s: &mut Stage, who: usize, extra: &[&str]) {
    let bench = s.content.machine(s.content.find_machine("joiner_bench").unwrap()).unwrap();
    let cost: Vec<String> = bench.build_cost.iter().map(|(i, _)| s.content.item(*i).unwrap().id.clone()).collect();
    let all: Vec<&str> = cost.iter().map(String::as_str).chain(extra.iter().copied()).collect();
    s.conjure(who, &all);
}

#[test]
fn only_the_small_one_builds_and_both_see_it() {
    let mut s = stage("two-sizes");
    let ada = s.join("Ada", 0);
    let bob = s.join("Bob", 0);
    let (ada_id, bob_id) = (PlayerId(1), PlayerId(2));
    assert_eq!((factor(&s, ada, None), factor(&s, bob, Some(ada_id))), (SCALE, SCALE));

    provide(&mut s, ada, &["millcap_bite"]);
    provide(&mut s, bob, &[]);
    let bite = s.content.find_item("millcap_bite").unwrap();
    s.act(ada, PlayerCommand::Eat { item: bite });
    s.until(20, "both see it", |s| factor(s, ada, None) == 1 && factor(s, bob, Some(ada_id)) == 1);
    assert_eq!(factor(&s, ada, Some(bob_id)), SCALE);

    // A bench on bare earth, beside the small one.
    let at = s.players[ada].client.me().pos;
    let kind = BuildKind::Machine { id: s.content.find_machine("joiner_bench").unwrap() };
    let place = |pos| PlayerCommand::Place { kind: kind.clone(), pos, turn: QuarterTurn::default() };
    let beside = Pos::new(at.x + 20_000, at.y, at.z + 20_000);
    let bench = s.build(ada, place(beside));
    s.until(20, "Bob sees it", |s| s.players[bob].client.building().get(bench).is_some());

    // Everything the tall one tries at it is refused.
    let entity = bench;
    let far = Pos::new(at.x + 40_000, at.y, at.z);
    let item = s.content.find_item("plank").unwrap();
    for command in [
        place(far),
        PlayerCommand::Remove { entity },
        PlayerCommand::RemoveMany { entities: Marked::new(&[entity]).unwrap() },
        PlayerCommand::SetRecipe { entity, recipe: None },
        PlayerCommand::SetSwitch { entity, on: false },
        PlayerCommand::Put { entity, item, amount: 1 },
        PlayerCommand::Take { entity, item, amount: 1 },
        PlayerCommand::Upgrade { entity },
    ] {
        assert_eq!(s.attempt(bob, command.clone()), Err(Refusal::OnlySmall {}), "{command:?}");
    }
    assert!(s.server().game().world.building().get(bench).is_some());

    // The small one takes it down again and the tall one sees that, too.
    s.act(ada, PlayerCommand::Remove { entity });
    s.until(20, "Bob sees it gone", |s| s.players[bob].client.building().get(bench).is_none());
    // No room to grow beside a chest; without it there is. The tall one steps aside first: nothing is built into a body.
    let there = s.players[bob].client.me().pos;
    // (Their strides are too long for `walk_to`, which wants to stop within a metre.)
    s.players[bob].client.send(walk(0, 127));
    s.until(20, "out of the way", |s| (s.players[bob].client.me().pos.z - there.z).abs() > 40_000);
    s.players[bob].client.send(walk(0, 0));
    let cost = s.content.machine(s.content.find_machine("chest").unwrap()).unwrap().build_cost.clone();
    let names: Vec<String> = cost.iter().map(|(i, _)| s.content.item(*i).unwrap().id.clone()).collect();
    s.conjure(ada, &names.iter().map(String::as_str).collect::<Vec<_>>());
    let chest = BuildKind::Machine { id: s.content.find_machine("chest").unwrap() };
    let near = Pos::new(at.x + 2000, at.y, at.z);
    let chest = s.build(ada, PlayerCommand::Place { kind: chest, pos: near, turn: QuarterTurn::default() });
    let refused = s.attempt(ada, PlayerCommand::Grow {});
    assert!(matches!(refused, Err(Refusal::NoRoomToGrow { clear: Some(_) })), "{refused:?}");
    s.act(ada, PlayerCommand::Remove { entity: chest });
    s.act(ada, PlayerCommand::Grow {});
    s.until(20, "grown for both", |s| factor(s, ada, None) == SCALE && factor(s, bob, Some(ada_id)) == SCALE);

    // Small again, then the server stops and starts.
    s.conjure(ada, &["millcap_bite"]);
    s.act(ada, PlayerCommand::Eat { item: bite });
    s.players.clear();
    s.server.take().unwrap().stop().unwrap();
    s.start(open());
    let ada = s.join("Ada", 0);
    s.until(20, "still small", |s| factor(s, ada, None) == 1);
    assert_eq!(s.players[ada].client.scale(), SCALE);
}

#[test]
fn the_tall_one_is_offered_a_parcel_as_far_off_as_the_server_takes_it() {
    let mut s = stage("tall-reach");
    let bob = s.join("Bob", 0);
    s.conjure(bob, &["plank"]);
    s.run(20);
    let item = s.content.find_item("plank").unwrap();
    s.act(bob, PlayerCommand::DropItems { item, amount: 1 });
    s.until(20, "it lies there", |s| !s.players[bob].client.parcels().is_empty());
    let lies = s.players[bob].client.parcels().values().next().unwrap().pos;
    // Away, beyond a small hand's six metres and well within a tall one's.
    s.players[bob].client.send(walk(0, 127));
    s.until(40, "a few steps off", |s| s.players[bob].client.me().pos.distance(lies) > 15_000);
    s.players[bob].client.send(walk(0, 0));
    s.run(20);
    let at = s.players[bob].client.me().pos;
    let far = lies.distance(at);
    assert!((10_000..60_000).contains(&far), "{far} mm off");
    let eye = [f64::from(at.x), f64::from(at.y) + 1700.0 * f64::from(SCALE), f64::from(at.z)];
    let way = [f64::from(lies.x) - eye[0], f64::from(lies.y) + 300.0 - eye[1], f64::from(lies.z) - eye[2]];
    assert_eq!(s.players[bob].client.look(eye, way).use_would, Use::Open, "{far} mm off");
}
