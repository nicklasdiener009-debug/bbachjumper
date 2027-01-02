//! A tree that one player fells is down for the other too, and for whoever comes later.

mod common;

use common::*;
use ff_api::{BuildKind, PlayerCommand};
use ff_base::Pos;
use ff_client_core::{key, Choice, Fingers, Leans, Use};
use ff_protocol::Doing;
use ff_terrain::Map;

#[test]
fn a_tree_falls_for_both_players() {
    let content = easy_content();
    let mut map = Map::test_map(&content);
    let start = map.start(ff_api::TeamId(0));
    let at = map.land().on_ground(start.x, start.z + 3000);
    map.plant("dead_tree", at.x, at.z);
    let mut s = Stage::on("woods", FAST, content, map);
    let address = s.invitation();
    let ada = s.join_at(&address, "Ada", 0);
    let bo = s.join_at(&address, "Bo", 0);
    s.run(30);
    assert!(s.players[bo].client.fallen().is_empty());
    s.players[ada].client.send(PlayerCommand::Chop { at });
    let foot = (at.x, at.y, at.z);
    for who in [ada, bo] {
        s.until(60 * 10, "it is down", |s| s.players[who].client.fallen().contains_key(&foot));
    }
    // Nothing is in the way of Bo there any more, neither here nor on the server.
    go(&mut s, bo, at.x);
    s.players[bo].client.send(walk(0, 127));
    s.until(60 * 10, "Bo walks over it", |s| s.players[bo].client.me().pos.z > at.z + 1000);
    s.players[bo].client.send(walk(0, 0));
    let cy = s.join_at(&address, "Cy", 0);
    s.until(60, "Cy knows", |s| s.players[cy].client.fallen().contains_key(&foot));
}

/// One frame in which somebody looks at this foot of a tree, with the fingers on these keys; `None`: a screen is open.
fn frame(s: &mut Stage, who: usize, at: Pos, fingers: Option<(u32, u32)>) -> Use {
    let client = &mut s.players[who].client;
    let [x, y, z] = client.me().feet;
    let eye = [x, y + 1600.0, z];
    let way = [f64::from(at.x) - eye[0], f64::from(at.y) + 1200.0 - eye[1], f64::from(at.z) - eye[2]];
    let fingers = fingers.map(|(held, pressed)| Fingers { held, pressed, raise: 0 });
    let would = client.handle(eye, way, fingers, 1.0 / 60.0).0.use_would;
    s.frame();
    would
}

/// The hands work only while the key is down. Whatever ends it, a key that is still down begins nothing else.
#[test]
fn hands_gather_only_while_the_key_is_held() {
    let content = easy_content();
    let mut map = Map::test_map(&content);
    let start = map.start(ff_api::TeamId(0));
    let [at, next] = [1500, -1500].map(|x| map.land().on_ground(start.x + x, start.z + 2000));
    for tree in [at, next] {
        map.plant("dead_tree", tree.x, tree.z);
    }
    let mut s = Stage::on("woods-held", FAST, content, map);
    let address = s.invitation();
    let (ada, bo) = (s.join_at(&address, "Ada", 0), s.join_at(&address, "Bo", 0));
    s.run(30);
    let works = |s: &Stage| s.players[ada].client.me().does.doing == Doing::Gathering {};
    let logs = |s: &Stage| s.players[ada].has("oak_log");
    for key in [key::USE, key::PLACE] {
        // A tap begins a stroke, and no more.
        assert_eq!(frame(&mut s, ada, at, Some((key, key))), Use::Gather);
        (0..150).for_each(|_| _ = frame(&mut s, ada, at, Some((0, 0))));
        assert_eq!((logs(&s), works(&s)), (0, false));
    }
    // Let go and pressed again before the news of the end is here: the new press counts.
    for short in [1, 4, 7, 10] {
        frame(&mut s, ada, at, Some((key::USE, key::USE)));
        (0..35).for_each(|_| _ = frame(&mut s, ada, at, Some((key::USE, 0))));
        assert!(works(&s));
        (0..short).for_each(|_| _ = frame(&mut s, ada, at, Some((0, 0))));
        frame(&mut s, ada, at, Some((key::USE, key::USE)));
        (0..35).for_each(|_| _ = frame(&mut s, ada, at, Some((key::USE, 0))));
        assert_eq!((logs(&s), works(&s)), (0, true), "again after {short} frames");
        (0..60).for_each(|_| _ = frame(&mut s, ada, at, Some((0, 0))));
    }
    // Held, it goes on from one piece to the next, until a screen opens.
    frame(&mut s, ada, at, Some((key::USE, key::USE)));
    for n in 0.. {
        assert!(n < 600, "two pieces");
        frame(&mut s, ada, at, Some((key::USE, 0)));
        if logs(&s) == 2 {
            break;
        }
    }
    assert!(works(&s));
    (0..90).for_each(|_| _ = frame(&mut s, ada, at, None));
    assert_eq!((logs(&s), works(&s)), (2, false));
    (0..90).for_each(|_| _ = frame(&mut s, ada, at, Some((key::USE, 0))));
    assert_eq!((logs(&s), works(&s)), (2, false), "the key was down all the time, and counts for nothing");
    // Looking away ends it, too, and looking back does not begin it.
    frame(&mut s, ada, at, Some((key::USE, key::USE)));
    (0..30).for_each(|_| _ = frame(&mut s, ada, at, Some((key::USE, 0))));
    assert!(works(&s));
    (0..90).for_each(|_| _ = frame(&mut s, ada, next, Some((key::USE, 0))));
    assert_eq!((logs(&s), works(&s)), (2, false));
    // The last piece fells it. The key is still down, and the other tree stays as it is.
    frame(&mut s, ada, at, Some((key::USE, key::USE)));
    let foot = (at.x, at.y, at.z);
    for n in 0..600 {
        assert!(n < 599, "it is down");
        frame(&mut s, ada, at, Some((key::USE, 0)));
        if [ada, bo].iter().all(|who| s.players[*who].client.fallen().contains_key(&foot)) {
            break;
        }
    }
    s.run(10);
    let had = logs(&s);
    (0..150).for_each(|_| _ = frame(&mut s, ada, next, Some((key::USE, 0))));
    assert_eq!((logs(&s), works(&s)), (had, false));
    // Its trunk lies there for both, and is sawn up: the key again, as long as there is something in it.
    for who in [ada, bo] {
        assert!(s.players[who].client.trunk_lies(foot));
        assert_eq!(frame(&mut s, who, at, Some((0, 0))), Use::Gather);
    }
    frame(&mut s, ada, at, Some((key::USE, key::USE)));
    for n in 0.. {
        assert!(n < 600, "sawn up");
        frame(&mut s, ada, at, Some((key::USE, 0)));
        if [ada, bo].iter().all(|who| !s.players[*who].client.trunk_lies(foot)) {
            break;
        }
    }
    assert!(logs(&s) > had);
    (0..60).for_each(|_| _ = frame(&mut s, ada, at, Some((0, 0))));
    for who in [ada, bo] {
        assert_eq!(frame(&mut s, who, at, Some((0, 0))), Use::Nothing, "nothing is left to gather there");
    }
}

/// Before a piece goes where a tree stands, or against one, the outline says so.
#[test]
fn the_builder_is_warned_before_a_tree_is_built_against() {
    let content = easy_content();
    let mut map = Map::test_map(&content);
    let start = map.start(ff_api::TeamId(0));
    let at = map.land().on_ground(start.x, start.z + 7000);
    map.plant("dead_tree", at.x, at.z);
    let mut s = Stage::on("woods-lean", FAST, content, map);
    let address = s.invitation();
    let ada = s.join_at(&address, "Ada", 0);
    s.run(30);
    let client = &mut s.players[ada].client;
    let id = client.content().find_structure("timber_foundation").unwrap();
    client.hold(Some(Choice::Block(BuildKind::Structure { id })));
    // Looked at from above, ever further east of the tree.
    let mut seen = Vec::new();
    for east in (0..9000).step_by(250) {
        let spot = [f64::from(at.x + east), f64::from(at.y), f64::from(at.z)];
        let eye = [spot[0], spot[1] + 6000.0, spot[2] - 4000.0];
        let (sight, _) = client.handle(eye, [0.0, -6.0, 4.0], Some(Fingers::default()), 1.0 / 60.0);
        let leans = client.leaning(&sight.ghost.expect("an outline"));
        if seen.last() != Some(&leans) {
            seen.push(leans);
        }
    }
    assert_eq!(seen, [Some(Leans::Through(at)), Some(Leans::Beside(at)), None]);
}
