//! What guards know and do: they look where they face and hear who runs, they call each other, no more than two strike
//! at once, they walk round walls, archers shoot, and what two players have found brings hunters after them.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_content::Content;
use ff_terrain::{Block, Blocks, Map, Pack, Place, Spot};
use ff_world::{GuardKind, World};
use std::sync::Arc;

/// An open place with the way in, which is a way out too, these guard spots (tier, east, north of it) and these walls.
struct Yard {
    content: Arc<Content>,
    map: Arc<Map>,
    from: Pos,
}

fn yard(guards: &[(u8, i32, i32)], walls: &[Box3], chests: usize) -> Yard {
    let content = Arc::new(plain_weapons());
    let map = Map::test_map(&content);
    let from = map.start(TeamId(1));
    let mut pack = Pack::read(&map.to_pack()).unwrap();
    pack.places.push(Place { kind: "entrance".into(), x: from.x, z: from.z });
    pack.places.push(Place { kind: "exit".into(), x: from.x, z: from.z });
    let at = |x: i32, z: i32| map.land().on_ground(from.x + x, from.z + z);
    let mut spots: Vec<Spot> = guards
        .iter()
        .enumerate()
        .map(|(n, (tier, x, z))| Spot {
            kind: "guard".into(),
            place: format!("yard {n}"),
            tier: *tier,
            pos: at(*x, *z),
        })
        .collect();
    spots.extend((0..chests).map(|n| Spot {
        kind: "chest".into(),
        place: "yard".into(),
        tier: 3,
        pos: at(1000 * (n as i32 % 3 - 1), 1000),
    }));
    let block = |b: &Box3| Block { kind: 0, low: from.plus(b.low), high: from.plus(b.high) };
    pack.blocks = Blocks::new(vec!["wall".into()], walls.iter().map(block).collect(), spots).unwrap();
    Yard { map: Arc::new(Map::from_pack(&content, &pack.write()).unwrap()), content, from }
}

impl Yard {
    /// Two players of one group stand at the way in.
    fn round(&self) -> (World, PlayerId, PlayerId) {
        let mut w = World::new(self.content.clone(), self.map.clone(), 7).unwrap();
        let server = |command| Command::Server { command };
        w.apply(&started(1)).unwrap();
        w.apply(&server(ServerCommand::OpenRound { size: Size::Duo {} })).unwrap();
        let group: Vec<Arrival> = [("Ada", 0), ("Bo", 1)]
            .map(|(name, n)| {
                let player = w.apply(&join(name, n)).unwrap().unwrap();
                let trip = TripId { home: 1, epoch: 1, counter: u32::from(n) + 1 };
                Arrival { player, trip, goods: Default::default() }
            })
            .into();
        let (ada, bo) = (group[0].player, group[1].player);
        w.apply(&server(ServerCommand::Admit { group })).unwrap();
        (w, ada, bo)
    }
    fn at(&self, x: i32, z: i32) -> Pos {
        self.map.land().on_ground(self.from.x + x, self.from.z + z)
    }
}

fn pos(w: &World, player: PlayerId) -> Pos {
    w.players().get(player).unwrap().pos
}
fn act_as(w: &mut World, player: PlayerId, command: PlayerCommand) {
    w.apply(&Command::Player { player, command }).unwrap();
}
fn walk(w: &mut World, player: PlayerId, to: Pos, sprint: bool) {
    for _ in 0..60 * STEPS_PER_SECOND {
        let (dx, dz) = (to.x - pos(w, player).x, to.z - pos(w, player).z);
        let most = dx.abs().max(dz.abs());
        if most < 200 {
            act_as(w, player, stand());
            return;
        }
        let part = |d: i32| Axis::new((i64::from(d) * 127 / i64::from(most)) as i8);
        act_as(w, player, PlayerCommand::Move { right: part(dx), forward: part(dz), turn: 0, jump: false, sprint });
        w.advance();
    }
    panic!("stuck at {:?}", pos(w, player));
}
fn notices(w: &mut World) -> Vec<(PlayerId, PlayerId)> {
    let events = w.take_events();
    events
        .iter()
        .filter_map(|e| if let Event::Noticed { by, who, .. } = e { Some((*by, *who)) } else { None })
        .collect()
}
fn wall(x: (i32, i32), z: (i32, i32)) -> Box3 {
    Box3 { low: Pos::new(x.0, -2000, z.0), high: Pos::new(x.1, 4000, z.1) }
}

/// Behind a wall it sees nobody, but it hears who runs there, comes round the wall and finds them.
#[test]
fn a_guard_hears_a_runner_and_walks_round_the_wall() {
    let y = yard(&[(1, 0, 14_000)], &[wall((-5000, 5000), (8000, 8500))], 0);
    let (mut w, ada, _) = y.round();
    for _ in 0..15 * STEPS_PER_SECOND {
        w.advance();
    }
    assert!(notices(&mut w).is_empty(), "nobody is seen through a wall");
    let guard = w.guards().next().unwrap().0;
    assert_eq!(w.guard_after(guard), None);
    walk(&mut w, ada, y.at(0, 6500), true);
    let found = (0..20 * STEPS_PER_SECOND).any(|_| {
        w.advance();
        !notices(&mut w).is_empty()
    });
    assert!(found, "it never came: {:?}", w.guards().next());
    for _ in 0..15 * STEPS_PER_SECOND {
        w.advance();
        if w.guards().next().unwrap().1.z < y.from.z + 8000 {
            return;
        }
    }
    panic!("it stays behind the wall: {:?} from {:?}", w.guards().next(), y.from);
}

/// Bent low nobody is heard behind the wall, and in the open they come nearer before a guard sees them.
#[test]
fn a_guard_overlooks_who_crouches() {
    let creep = |w: &mut World, player, forward| {
        act_as(w, player, PlayerCommand::Creep { right: Axis::new(0), forward: Axis::new(forward), turn: 0 });
        w.advance();
    };
    let behind = yard(&[(1, 0, 14_000)], &[wall((-5000, 5000), (8000, 8500))], 0);
    let open = yard(&[(1, 0, 14_000)], &[], 0);
    for (y, far) in [(behind, 6500), (open, 4000)] {
        let (mut w, ada, bo) = y.round();
        // Out of sight, so that only one of them counts.
        walk(&mut w, bo, y.at(0, -14_000), true);
        creep(&mut w, ada, 0);
        w.take_events();
        while pos(&w, ada).z < y.from.z + far {
            creep(&mut w, ada, 127);
        }
        for _ in 0..20 * STEPS_PER_SECOND {
            creep(&mut w, ada, 0);
        }
        assert!(notices(&mut w).is_empty(), "noticed at {far}");
        assert!(w.players().get(ada).unwrap().input.crouch);
        assert_eq!(loaded(&w, &w.sections()).unwrap().players(), w.players());
        if far == 4000 {
            act_as(&mut w, ada, stand());
            let seen = (0..20 * STEPS_PER_SECOND).any(|_| {
                w.advance();
                !notices(&mut w).is_empty()
            });
            assert!(seen, "nobody sees who stands up 10 m ahead");
        }
    }
}

/// One that notices calls the others. All come, but no more than two strike at the same time, and both players are told.
#[test]
fn guards_call_each_other_and_two_strike_at_a_time() {
    let y = yard(&[(1, 0, 9000), (1, -9000, 15_000), (1, 9000, 15_000), (1, 0, 20_000)], &[], 0);
    let (mut w, ada, _) = y.round();
    let (mut most, mut most_after) = (0, 0);
    for _ in 0..60 * STEPS_PER_SECOND {
        w.advance();
        if w.round().unwrap().pocket(ada).is_none() {
            break;
        }
        let ids: Vec<PlayerId> = w.guards().map(|(id, ..)| id).collect();
        let fighters = ids.iter().filter_map(|id| w.fights().fighter(*id));
        most = most.max(fighters.filter(|f| f.phase == ff_combat::WIND).count());
        most_after = most_after.max(ids.iter().filter(|id| w.guard_after(**id).is_some()).count());
    }
    assert!(most_after >= 3, "only {most_after} came");
    assert!((1..=2).contains(&most), "{most} struck at once");
}

/// An archer shoots at whoever it sees, and is hurt by arrows and blades like the others.
#[test]
fn an_archer_keeps_away_and_hits() {
    // the second spot of a building of tier 3 is an archer's
    let mut y = yard(&[(3, 0, 60_000), (3, 0, 12_000)], &[], 0);
    let mut pack = Pack::read(&y.map.to_pack()).unwrap();
    pack.blocks.spots.iter_mut().for_each(|s| s.place = "yard".into());
    y.map = Arc::new(Map::from_pack(&y.content, &pack.write()).unwrap());
    let (mut w, ada, bo) = y.round();
    let archer = w.guards().find(|(id, ..)| w.guard_kind(*id) == GuardKind::Archer).unwrap().0;
    let (mut shot, mut hit) = (0, 0);
    for n in 0..60 * STEPS_PER_SECOND {
        w.advance();
        for e in w.take_events() {
            shot += usize::from(matches!(e, Event::Loosed { by, .. } if by == archer));
            hit += usize::from(matches!(e, Event::Struck { by, who, damage, .. }
                if by == archer && [ada, bo].contains(&who) && damage > 0));
        }
        if n == 6 * STEPS_PER_SECOND {
            let again = loaded(&w, &w.sections()).unwrap();
            assert_eq!(again.sections(), w.sections());
        }
        if hit >= 2 {
            assert!(shot <= 6, "{shot} shots for two hits on somebody who stands still");
            return;
        }
    }
    panic!("{shot} shots, {hit} hits");
}

/// What the two have found brings danger: they are told, and hunters come from afar.
#[test]
fn a_full_bag_brings_hunters() {
    let far = [(1, 0, 60_000), (1, 6000, 62_000), (1, -6000, 64_000)];
    let y = yard(&far, &[wall((-9000, 9000), (45_000, 45_500))], 12);
    let (mut w, ada, bo) = y.round();
    w.advance();
    assert_eq!(w.danger(ada), 0);
    walk(&mut w, ada, y.at(0, 200), false);
    let chests: Vec<(EntityId, Stack)> = w.chests(ada, u64::MAX).map(|(id, _, s)| (id, s)).collect();
    for (entity, s) in chests.iter().take(8) {
        act_as(&mut w, ada, PlayerCommand::Take { entity: *entity, item: s.item, amount: s.amount });
    }
    w.take_events();
    let (mut warned, mut hunted) = (None, None);
    let mut near = false;
    for n in 0..80 * STEPS_PER_SECOND {
        w.advance();
        for (to, e) in w.take_events_with_audience() {
            if let Event::Danger { level, hunted: comes } = e {
                assert!(level >= 2 && [ada, bo].map(|player| Audience::Player { player }).contains(&to));
                *(if comes { &mut hunted } else { &mut warned }) = Some(n);
            }
        }
        if n == 40 * STEPS_PER_SECOND {
            let again = loaded(&w, &w.sections()).unwrap();
            assert_eq!(again.sections(), w.sections());
        }
        near |= w.guards().any(|(_, at, _)| at.distance(pos(&w, ada)) < 5000);
        if near {
            break;
        }
    }
    let (warned, hunted) = (warned.expect("a warning"), hunted.expect("a hunt"));
    assert!(hunted >= warned + 15 * STEPS_PER_SECOND, "warned at {warned}, hunted at {hunted}");
    assert!(near, "hunters come: {:?}", w.guards().collect::<Vec<_>>());
    assert_eq!(w.danger(bo), w.danger(ada));
    assert!(w.imbalance().is_empty());
}

/// The same start and the same wishes always lead to the same world.
#[test]
fn guards_do_the_same_every_time() {
    let y = yard(&[(3, 0, 9000), (4, -9000, 15_000), (2, 9000, 15_000), (4, 0, 20_000)], &[], 0);
    let run = || {
        let (mut w, ada, _) = y.round();
        walk(&mut w, ada, y.at(0, 3000), true);
        for _ in 0..20 * STEPS_PER_SECOND {
            w.advance();
        }
        w
    };
    let (one, mut two) = (run(), run());
    assert_eq!(one.sections(), two.sections());
    // and a world that was saved and loaded goes on like the one that was not
    let mut loaded = loaded(&two, &two.sections()).unwrap();
    for _ in 0..10 * STEPS_PER_SECOND {
        two.advance();
        loaded.advance();
    }
    assert_eq!(loaded.sections(), two.sections());
}

/// Whoever stands on a gallery is not safe there: a guard below finds the stairs at its side.
#[test]
fn a_guard_climbs_to_whom_it_is_after() {
    let floor = |x: (i32, i32), top: i32, thick: i32| Box3 {
        low: Pos::new(x.0, top - thick, 4000),
        high: Pos::new(x.1, top, 7000),
    };
    let mut solids = vec![floor((-3000, 3000), 2400, 200)];
    solids.extend((0..6).map(|n| floor((3000 + 600 * n, 3600 + 600 * n), 2400 - 400 * n, 400)));
    let y = yard(&[(1, 0, 14_000)], &solids, 0);
    let (mut w, ada, _) = y.round();
    walk(&mut w, ada, y.at(7500, 5500), false);
    walk(&mut w, ada, y.at(0, 5500), false);
    let up = pos(&w, ada).y;
    assert!(up > y.at(0, 5500).y + 1500, "she is up there");
    for _ in 0..60 * STEPS_PER_SECOND {
        w.advance();
        if w.guards().any(|(_, at, _)| at.y.abs_diff(up) < 500) {
            return;
        }
    }
    panic!("it stays below: {:?}", w.guards().next());
}

/// A shot is heard behind a wall like a strike.
#[test]
fn a_guard_hears_a_bow() {
    let y = yard(&[(1, 0, 14_000)], &[wall((-5000, 5000), (8000, 8500))], 0);
    let (mut w, ada, _) = y.round();
    let bow = ff_combat::WEAPONS.iter().position(|w| *w == "bow").unwrap() as u8;
    w.apply(&Command::Player { player: ada, command: PlayerCommand::Equip { gear: [bow, 0, 0, 0].into() } }).unwrap();
    act_as(&mut w, ada, PlayerCommand::Draw {});
    for n in 0..20 * STEPS_PER_SECOND {
        let command = PlayerCommand::Fight {
            seen: w.step() + 1,
            yaw: 0,
            pitch: 40_000,
            // away from the guard, into the sky
            turn: 32_768,
            reach: 0,
            buttons: if n % 200 < 100 { ff_combat::POWER } else { 0 },
            right: Axis::new(0),
            forward: Axis::new(0),
        };
        act_as(&mut w, ada, command);
        w.advance();
        if w.guards().next().unwrap().1.distance(y.at(0, 14_000)) > 1500 {
            return;
        }
    }
    panic!("it never heard a shot");
}

/// Two guards hear that somebody leaves. Breaking off and beginning again, or a mate who begins as well, brings no more.
#[test]
fn a_way_out_calls_two_guards_however_often_one_begins() {
    let posts: Vec<_> = (0..6).map(|n| (1, 4000 * (n - 3), 26_000)).collect();
    let mut y = yard(&posts, &[], 0);
    let content = Arc::make_mut(&mut y.content);
    // Open at once. Guards don't call each other here, so that only the way out does.
    for id in ["expedition_first_exit_seconds", "expedition_guard_call_mm", "expedition_guard_hears_fight_mm"] {
        content.balance.insert(id.into(), 0);
    }
    let (mut w, ada, bo) = y.round();
    let spots: Vec<_> = w.guards().map(|(id, at, _)| (id, at)).collect();
    assert_eq!(spots.len(), 6);
    let (mut came, mut began, mut met) = (std::collections::BTreeSet::new(), [0, 0], false);
    for n in 0..20 * STEPS_PER_SECOND {
        for (who, player) in [ada, bo].into_iter().enumerate() {
            if w.round().unwrap().pocket(player).is_none() {
                continue;
            }
            // A step to and fro every second breaks it off.
            let forward = match n % 120 {
                0..3 => 127,
                60..63 => -127,
                _ => 0,
            };
            let (right, forward) = (Axis::new(0), Axis::new(forward));
            act_as(&mut w, player, PlayerCommand::Move { right, forward, turn: 0, jump: false, sprint: false });
            if n % 60 == 30 {
                began[who] += u32::from(w.apply(&Command::Player { player, command: PlayerCommand::Exit {} }).is_ok());
            }
        }
        w.advance();
        for (id, at, _) in w.guards() {
            if spots.iter().any(|(s, from)| *s == id && from.distance(at) > 3000) {
                came.insert(id);
            }
            met |= w.guard_after(id).is_some();
        }
    }
    assert!(began.iter().all(|n| *n >= 5), "both began again and again: {began:?}");
    assert!(met, "they found somebody");
    assert_eq!(came.len(), 2, "{came:?}");
}
