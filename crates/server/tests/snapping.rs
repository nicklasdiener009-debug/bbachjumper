//! Two players put up a base with their own hands on a real server: what one looks at decides
//! where the piece goes, and the server takes it for both.

#[path = "common/clocked.rs"]
mod clocked;
mod common;

use common::*;
use ff_api::{BuildKind, EntityId, Ground, PlayerCommand, QuarterTurn};
use ff_base::Pos;
use ff_client_core::{key, Choice, Fingers, Shape};

/// Holds `id`, looks from above and a little south at `at`, and clicks.
fn put(s: &mut Stage, who: usize, id: &str, at: [f64; 3]) -> (EntityId, Pos, u8) {
    let client = &mut s.players[who].client;
    let id = client.content().find_structure(id).unwrap();
    client.hold(Some(Choice::Block(BuildKind::Structure { id })));
    let before = client.building().all().count();
    let eye = [at[0], at[1] + 6000.0, at[2] - 4000.0];
    for held in [0, key::PLACE, 0] {
        let fingers = Fingers { held, pressed: held, raise: 0 };
        s.players[who].client.handle(eye, [0.0, -6.0, 4.0], Some(fingers), 1.0 / 60.0);
        s.frame();
    }
    s.until(10, "the piece, for both", |s| s.players.iter().all(|p| p.client.building().all().count() > before));
    match s.players[who].client.building().all().last().map(|(e, b)| (e, b.shape.clone())) {
        Some((e, Shape::Block { pos, turn, .. })) => (e, pos, turn),
        other => panic!("{other:?}"),
    }
}

#[test]
fn two_players_snap_a_base_together() {
    let mut s = Stage::with("snapping", FAST, easy_content());
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    for who in [ada, bob] {
        s.conjure(who, &["plank", "timber_beam", "peg"]);
    }
    let start = s.players[ada].client.me().pos;
    let ground = |s: &Stage, x, z| f64::from(s.players[ada].client.land().height(x, z));
    let (x, z) = (start.x, start.z + 7000);
    let at = [f64::from(x), ground(&s, x, z), f64::from(z)];
    let (_, first, _) = put(&mut s, ada, "timber_foundation", at);
    let top = f64::from(first.y + 1000);
    // Bob looks near the east edge of Ada's foundation, Ada near the far edge for a wall.
    let east = [f64::from(first.x + 1700), top, f64::from(first.z)];
    let (_, second, _) = put(&mut s, bob, "timber_foundation", east);
    assert_eq!(second, first.plus(Pos::new(4000, 0, 0)));
    let far = [f64::from(first.x), top, f64::from(first.z + 1700)];
    let (_, wall, turn) = put(&mut s, ada, "timber_wall", far);
    assert_eq!((wall, turn % 2), (first.plus(Pos::new(0, 1000, 2000)), 0));
    s.run(60);
    let server: Vec<_> = s.server().game().world.building().all().map(|(e, b)| (e, b.shape.clone())).collect();
    assert_eq!(server.len(), 3);
    for who in [ada, bob] {
        let seen: Vec<_> = s.players[who].client.building().all().map(|(e, b)| (e, b.shape.clone())).collect();
        assert_eq!(seen, server);
    }
}

/// A machine that hangs over the land stands on the same feet for both.
#[test]
fn both_see_the_same_feet_under_a_machine() {
    let mut s = Stage::with("feet", FAST, easy_content());
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    for item in ["plank", "timber_beam", "peg", "nail"] {
        s.conjure(ada, &[item]);
    }
    let (start, content) = (s.players[ada].client.me().pos, s.players[ada].client.content().clone());
    let (x, z) = (start.x, start.z + 5000);
    let land = s.players[ada].client.land().height(x, z);
    let kind = BuildKind::Machine { id: content.find_machine("chest").unwrap() };
    s.act(ada, PlayerCommand::Place { kind, pos: Pos::new(x, land + 700, z), turn: QuarterTurn::new(0) });
    let stands = |s: &Stage, who: usize, n| s.players[who].client.building().all().count() == n;
    s.until(10, "the chest, for both", |s| [ada, bob].iter().all(|who| stands(s, *who, 1)));
    let chest = s.players[bob].client.building().all().next().unwrap().0;
    let feet = [ada, bob].map(|who| s.players[who].client.feet_of(chest));
    assert!(!feet[0].is_empty() && feet[0] == feet[1], "{feet:?}");
    assert!(feet[0].iter().all(|f| f.at.y + f.high_mm == land + 700 && f.high_mm > 300), "{feet:?}");
}
