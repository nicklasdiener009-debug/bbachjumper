//! Swimming and falling with two players: the own steps and those the server counts are the same, a team mate sees
//! them, and a long fall takes life.
use crate::common::*;
use ff_api::{Axis, PlayerCommand, Refusal, TeamId};
use ff_terrain::{Land, Map, Pack};

fn north(turn: u16) -> PlayerCommand {
    PlayerCommand::Move { right: Axis::new(0), forward: Axis::new(127), turn, jump: false, sprint: true }
}

/// The land of the tests with a river 12 to 32 m north of the first start, and a drop of 10 m 14 m south of it.
fn land(content: &ff_content::Content) -> Map {
    let old = Map::test_map(content);
    let start = old.start(TeamId(0));
    let mut pack = Pack::read(&old.to_pack()).unwrap();
    let tiles = pack.land.side();
    let before = pack.land.clone();
    pack.land = Land::made_up(tiles, |x, z| {
        let near = (x - start.x).abs() < 40_000;
        let deep = match z - start.z {
            12_000..32_000 if near => 3000,
            -40_000..-14_000 if near => 10_000,
            _ => 0,
        };
        (before.height(x, z) - deep) / 10
    });
    let wet = |x: i32, z: i32| (x - start.x).abs() < 36_000 && (8000..36_000).contains(&(z - start.z));
    pack.land.set_water(|x, z| wet(x, z).then_some(start.y / 10 - 30));
    Map::from_pack(content, &pack.write()).unwrap()
}

#[test]
fn one_swims_and_falls_and_the_other_sees_it() {
    let content = easy_content();
    let map = land(&content);
    let mut s = Stage::on("water", FAST, content, map);
    let (ada, bo) = (s.join("Ada", 0), s.join("Bo", 0));
    let id = |s: &Stage, who: usize| s.players[who].client.player().unwrap();
    let real = |s: &Stage, who| s.server().game().world.players().get(id(s, who)).unwrap().pos;
    let start = s.map.start(TeamId(0));

    s.players[ada].client.send(north(0));
    s.until(20, "deep water", |s| ff_players::swims(real(s, ada), 1, &*s.map));
    s.run(60);
    assert_eq!(s.attempt(ada, PlayerCommand::Draw {}), Err(Refusal::NotPossibleHere {}));
    s.players[ada].client.send(walk(0, 0));
    s.run(120);
    let there = real(&s, ada);
    let far = |feet: [f64; 3]| {
        (feet[0] - f64::from(there.x)).hypot(feet[2] - f64::from(there.z)).max((feet[1] - f64::from(there.y)).abs())
    };
    assert!(ff_players::swims(there, 1, &*s.map), "{there:?}");
    assert!(far(s.players[ada].client.me().feet) < 1.0);
    let seen = s.players[bo].client.others().first().expect("a team mate").feet;
    assert!(far(seen) < 50.0, "{seen:?} {there:?}");
    // Out on the far bank, which is steep.
    s.players[ada].client.send(north(0));
    s.until(30, "the far bank", |s| real(s, ada).z > start.z + 37_000);
    s.players[ada].client.send(walk(0, 0));

    // Off the cliff.
    // Holding a guard doesn't keep the weapon in the hand in the water.
    let armed = |s: &Stage, who| s.server().game().world.fights().is_armed(id(s, who));
    s.attempt(ada, PlayerCommand::Draw {}).unwrap();
    assert!(armed(&s, ada));
    let (yaw, pitch, turn) = (0, 50_000, 32_768);
    let (right, forward) = (Axis::new(0), Axis::new(127));
    let guard = PlayerCommand::Fight { seen: 0, yaw, pitch, turn, reach: 0, buttons: 2, right, forward };
    s.players[ada].client.send(guard);
    s.until(30, "deep water again", |s| ff_players::swims(real(s, ada), 1, &*s.map));
    s.until(2, "the weapon put away", |s| !armed(s, ada));

    let life = |s: &Stage| s.server().game().world.fights().hurt(id(s, bo)).map(|h| h.life);
    assert_eq!(life(&s), None);
    s.players[bo].client.send(north(32_768));
    s.until(20, "a fall", |s| real(s, bo).y < start.y - 4000);
    // A weapon drawn on the way down would begin the fall anew.
    assert_eq!(s.attempt(bo, PlayerCommand::Draw {}), Err(Refusal::NotPossibleHere {}));
    s.until(20, "a hard landing", |s| life(s).is_some());
    assert!(real(&s, bo).y < start.y - 8000);
    // 10 m take a good third of a life.
    assert!((55_000..75_000).contains(&life(&s).unwrap()), "{:?}", life(&s));
}

/// Whoever falls to death lies there, keeps what they wear, and stands at the start again.
#[test]
fn a_deadly_fall_ends_at_the_start() {
    let mut content = easy_content();
    content.balance.insert("fall_wound_pct".into(), 100);
    let map = land(&content);
    let mut s = Stage::on("deadly", FAST, content, map);
    let ada = s.join("Ada", 0);
    let id = s.players[ada].client.player().unwrap();
    s.players[ada].client.send(north(32_768));
    let lies = |s: &Stage| s.server().game().world.fights().fallen().any(|(who, _)| who == id);
    s.until(20, "a deadly landing", lies);
    s.players[ada].client.send(walk(0, 0));
    s.until(20, "getting up", |s| !lies(s));
    let (pos, start) = (s.server().game().world.players().get(id).unwrap().pos, s.map.start(TeamId(0)));
    assert!(pos.within(start, 3000), "{pos:?} {start:?}");
    assert!(s.server().game().world.fights().hurt(id).is_none());
}

/// A fall of 10 m breaks Bo's leg. His own client and the server agree on how he limps, a splint lets him run again,
/// and Ada, who watches, is well and hears nothing of her friend's wounds.
#[test]
fn a_broken_leg_limps_on_both_screens_until_it_is_set() {
    use ff_protocol::wound::{BROKEN, LIMPS, SPLINTED};
    let mut content = easy_content();
    // nothing heals by itself while this goes on
    content.balance.insert("fight_heal_after_s".into(), 3600);
    let map = land(&content);
    // on the clock of the steps: how far he gets must not depend on how busy the machine is
    let mut s = Stage::on("limps", FAST, content, map).on_the_clock().with_its_own_day();
    let (ada, bo) = (s.join("Ada", 0), s.join("Bo", 0));
    s.conjure(bo, &["splint"]);
    let id = s.players[bo].client.player().unwrap();
    let real = |s: &Stage| s.server().game().world.players().get(id).unwrap().pos;
    let leg = |s: &Stage, who: usize| s.players[who].client.health().wounds[6];
    let start = real(&s);
    s.players[bo].client.send(north(32_768));
    s.until(20, "a broken leg", |s| leg(s, bo) & BROKEN > 0);
    assert!(real(&s).y < start.y - 8000);
    assert_eq!(leg(&s, bo), BROKEN | LIMPS);

    // He holds the key to run for 100 steps, from rest to rest. His own eyes never jump, neither back nor ahead, and
    // end where the server has him.
    let far = |s: &mut Stage| {
        let feet = |s: &Stage| s.players[bo].client.me().feet[2];
        s.players[bo].client.send(walk(0, 0));
        s.run(60);
        let from = feet(s);
        s.players[bo].client.send(north(32_768));
        for _ in 0..100 {
            let before = feet(s);
            s.run(1);
            assert!((-1.0..130.0).contains(&(before - feet(s))), "a jump from {before} to {}", feet(s));
        }
        s.players[bo].client.send(walk(0, 0));
        s.run(60);
        s.until(20, "the server to agree", |s| (feet(s) - f64::from(real(s).z)).abs() < 1.0);
        from - feet(s)
    };
    // 60% of walking, 4 m a second
    let limps = far(&mut s);
    assert!((3900.0..4100.0).contains(&limps), "{limps}");

    let item = s.content.find_item("splint").unwrap();
    s.act(bo, PlayerCommand::Treat { item, part: 6 });
    s.until(20, "a splint", |s| leg(s, bo) == SPLINTED | LIMPS);
    // 85% of running, 7 m a second
    let runs = far(&mut s);
    assert!((9750.0..10_100.0).contains(&runs), "{runs}");
    let well = s.players[ada].client.health();
    assert_eq!((well.life, well.wounds), (100, [0; 7]));
}
