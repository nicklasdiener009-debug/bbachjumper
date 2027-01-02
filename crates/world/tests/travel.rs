mod common;
use common::*;
use ff_api::{Command, PlayerCommand, PlayerId, Refusal, ServerCommand::*, Stack};
use ff_base::{Wire, STEPS_PER_TICK};
use ff_world::World;

fn replay(w: &mut World, c: Command) -> Result<Option<PlayerId>, Refusal> {
    assert_eq!(Command::from_bytes(&c.to_bytes()), Ok(c.clone()));
    let answer = act(w, &c);
    assert_eq!(w.imbalance(), []);
    let sections = w.sections();
    *w = loaded(w, &sections).unwrap();
    assert!(sections == w.sections());
    answer
}

#[test]
fn two_bags_across_restarts() {
    let w = &mut world(easy_content(true));
    let server = |command| Command::Server { command };
    replay(w, started(1)).unwrap();
    let a = replay(w, join("red", 0)).unwrap().unwrap();
    let b = replay(w, join("blue", 0)).unwrap().unwrap();
    let item = w.content().find_item("plank").unwrap();
    let stack = u64::from(w.content().item(item).unwrap().stack);
    let recipe = w.content().find_recipe("~plank").unwrap();
    for player in [a, b] {
        replay(w, Command::Player { player, command: PlayerCommand::CraftByHand { recipe, times: 2 } }).unwrap();
        for _ in 0..2 * STEPS_PER_TICK {
            w.advance();
        }
        assert!(replay(w, server(Depart { player, home: 1, host: 1 })).is_err());
        replay(w, server(Depart { player, home: 1, host: 2 })).unwrap();
        let away = w.trips().unwrap().away(player).unwrap();
        assert_eq!(away.goods, [(item, 2 * stack)].into());
        assert_eq!(w.players().get(player).unwrap().bag.count(item), 0);
        assert!(replay(w, Command::Player { player, command: stand() }).is_err());
    }
    assert!(replay(w, join("red", 0)).is_err());
    assert_eq!(w.trips().unwrap().to_open().count(), 2);
    replay(w, started(2)).unwrap();
    for (player, name, n) in [(b, "blue", 0), (a, "red", 3 * stack)] {
        let trip = w.trips().unwrap().away(player).unwrap().trip;
        replay(w, server(TripOpened { trip })).unwrap();
        let goods = if n == 0 { Default::default() } else { [(item, n)].into() };
        let end = server(TripEnded { trip, goods });
        replay(w, end.clone()).unwrap();
        replay(w, end).unwrap();
        assert_eq!(replay(w, join(name, 0)).unwrap(), Some(player));
        assert_eq!(u64::from(w.players().get(player).unwrap().bag.count(item)), n);
    }
    assert!(w.sections().iter().any(|s| s.id == 12));
    replay(w, server(Depart { player: a, home: 1, host: 2 })).unwrap();
    let trip = w.trips().unwrap().away(a).unwrap().trip;
    assert_eq!((trip.epoch, trip.counter), (2, 1));
    replay(w, server(TripEnded { trip, goods: [(item, u64::from(u32::MAX))].into() })).unwrap();
    assert!(w.trips().unwrap().parcel(a).is_some());
}

#[test]
fn round_admission_exit_and_disconnect() {
    use ff_api::{Arrival, Size, TeamId, TripId};
    use ff_terrain::{Map, Pack, Place};
    use std::sync::Arc;
    let mut c = real_content();
    for (key, n) in [("first_exit", 0), ("exit", 1), ("body_stays", 1)] {
        c.balance.insert(format!("expedition_{key}_seconds"), n);
    }
    let item = c.find_item("plank").unwrap();
    let map = Map::test_map(&c);
    let pos = map.start(TeamId(0));
    let mut pack = Pack::read(&map.to_pack()).unwrap();
    pack.places.push(Place { kind: "exit".into(), x: pos.x, z: pos.z });
    let map = Map::new(&c, pack).unwrap();
    let w = &mut World::new(Arc::new(c), Arc::new(map), 7).unwrap();
    let server = |command| Command::Server { command };
    replay(w, started(1)).unwrap();
    replay(w, server(OpenRound { size: Size::Duo {} })).unwrap();
    let a = replay(w, join("red", 0)).unwrap().unwrap();
    let b = replay(w, join("blue", 1)).unwrap().unwrap();
    let player = |player, command| Command::Player { player, command };
    assert!(replay(w, player(a, stand())).is_err());
    let trip = |counter| TripId { home: 1, epoch: 1, counter };
    let helm = w.content().find_item("plate_helm").unwrap();
    let arrival = |player, counter| Arrival { player, trip: trip(counter), goods: [(item, 1), (helm, 1)].into() };
    assert!(replay(w, server(Admit { group: vec![arrival(a, 1), arrival(a, 2)] })).is_err());
    let group = vec![arrival(a, 1), arrival(b, 2)];
    replay(w, server(Admit { group })).unwrap();
    // what lies in the pocket can be worn, and is no piece: it stays goods
    replay(w, player(a, PlayerCommand::Equip { gear: [ff_combat::FISTS, 3, 0, 0].into() })).unwrap();
    assert_eq!((w.fights().gear(a).armour, w.pieces(a).len()), ([3, 0, 0], 0));
    assert_eq!(w.players().get(a).unwrap().bag.count(helm), 1);
    assert!(replay(w, player(a, PlayerCommand::StopCrafting {})).is_err());
    assert!(replay(w, player(b, PlayerCommand::Exit {})).is_err());
    replay(w, player(a, PlayerCommand::Exit {})).unwrap();
    // A restart interrupts extraction, leaves both bodies and starts the
    // disconnect countdown. Reconnecting cancels it for only one of them.
    replay(w, started(2)).unwrap();
    assert_eq!(w.bodies().count(), 2);
    assert_eq!(replay(w, join("red", 0)).unwrap(), Some(a));
    replay(w, player(a, PlayerCommand::Exit {})).unwrap();
    replay(
        w,
        player(
            a,
            PlayerCommand::Move {
                right: ff_api::Axis::new(127),
                forward: Default::default(),
                turn: 0,
                jump: false,
                sprint: false,
            },
        ),
    )
    .unwrap();
    w.advance();
    replay(w, player(a, stand())).unwrap();
    for _ in 0..ff_base::STEPS_PER_SECOND {
        w.advance();
    }
    assert_eq!(w.bodies().count(), 1);
    replay(w, player(a, PlayerCommand::Exit {})).unwrap();
    for _ in 0..ff_base::STEPS_PER_SECOND {
        w.advance();
    }
    assert_eq!(w.bodies().count(), 0);
    // gone with the pocket
    assert_eq!(w.fights().gear(a).armour, [0; 3]);
    assert_eq!(w.round().unwrap().piles().next().unwrap().1.amount, 1);
    replay(w, server(TurnAway { trip: trip(3) })).unwrap();
    assert_eq!(w.round().unwrap().to_settle().count(), 3);
    for counter in 1..=3 {
        replay(w, server(Settled { trip: trip(counter) })).unwrap();
    }
    assert!(replay(w, join("blue", 1)).is_err());
}

#[test]
fn the_pack_places_players_and_loot() {
    use ff_api::{Arrival, Size, TeamId, TripId};
    use ff_terrain::{Blocks, Map, Pack, Place, Spot};
    use std::sync::Arc;
    let c = real_content();
    let map = Map::test_map(&c);
    let pos = map.start(TeamId(1));
    let mut pack = Pack::read(&map.to_pack()).unwrap();
    pack.places.push(Place { kind: "entrance".into(), x: pos.x, z: pos.z });
    let spot = |kind: &str| Spot { kind: kind.into(), place: "yard".into(), tier: 1, pos };
    pack.blocks = Blocks::new(vec![], vec![], vec![spot("guard"), spot("chest")]).unwrap();
    let map = Map::from_pack(&c, &pack.write()).unwrap();
    let w = &mut World::new(Arc::new(c), Arc::new(map), 7).unwrap();
    let server = |command| Command::Server { command };
    replay(w, started(1)).unwrap();
    replay(w, server(OpenRound { size: Size::Solo {} })).unwrap();
    let player = replay(w, join("red", 0)).unwrap().unwrap();
    let trip = TripId { home: 1, epoch: 1, counter: 1 };
    replay(w, server(Admit { group: vec![Arrival { player, trip, goods: Default::default() }] })).unwrap();
    assert_eq!(w.players().get(player).unwrap().pos, pos);
    assert_eq!(w.guard_spots().count(), 1);
    let inside: Vec<_> = w.chests(player, u64::MAX).map(|(id, _, stack)| (id, stack)).collect();
    let (entity, stack) = inside[0];
    let take =
        Command::Player { player, command: PlayerCommand::Take { entity, item: stack.item, amount: stack.amount } };
    replay(w, take.clone()).unwrap();
    assert!(replay(w, take).is_err());
    for &(entity, Stack { item, amount }) in &inside[1..] {
        replay(w, Command::Player { player, command: PlayerCommand::Take { entity, item, amount } }).unwrap();
    }
    assert_eq!(w.chests(player, u64::MAX).count(), 0);
    assert_eq!(w.players().get(player).unwrap().bag.count(stack.item), stack.amount);
}

#[test]
fn a_departure_says_why_not() {
    let mut g = Game::new(plain_weapons());
    assert_eq!(g.w.may_depart(g.me), Ok(()));
    g.act(PlayerCommand::Draw {});
    g.run(120);
    assert_eq!(g.w.may_depart(g.me), Err(Refusal::NotWhileFighting {}));
}
