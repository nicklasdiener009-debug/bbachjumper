//! The clockwork hound with two players: it follows, carries, fetches and growls, no item is copied or lost, and on
//! an expedition it comes home with whoever brought it or stays where they fell.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_content::Content;
use ff_expeditions::Settle;
use ff_terrain::{Map, Pack, Place};
use ff_world::World;
use std::collections::BTreeMap;
use std::sync::Arc;

fn set_down(g: &mut Game, x: i32, z: i32) -> Result<EntityId, Refusal> {
    let kind = kind(g.w.content(), "clockwork_hound");
    let pos = floor(&g.w, size(g.w.content(), &kind).unwrap(), x, z, 0);
    g.attempt(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) })?;
    Ok(g.w.animals().all().last().unwrap().0)
}

/// Ada with a hound beside her, Ben in her team and Eve in another.
fn three(more: &[(&str, i64)]) -> (Game, PlayerId, PlayerId, EntityId) {
    let mut c = easy_content(true);
    for (id, value) in more {
        assert!(c.balance.insert((*id).into(), *value).is_some(), "{id} is not in the balance files");
    }
    let mut g = Game::new(c);
    let (ben, eve) = (g.join("Ben", 0), g.join("Eve", 1));
    g.conjure(&["folded_hound"]);
    let at = g.pos();
    let hound = set_down(&mut g, at.x + 1500, at.z).unwrap();
    assert_eq!(g.has("folded_hound"), 0);
    g.assert_balanced();
    (g, ben, eve, hound)
}

fn at(g: &Game, hound: EntityId) -> Pos {
    g.w.animals().get(hound).unwrap().pos
}

fn flat(a: Pos, b: Pos) -> f64 {
    f64::from(a.x - b.x).hypot(f64::from(a.z - b.z))
}

fn same_after_loading(g: &mut Game, steps: u32) {
    let mut again = loaded(&g.w, &g.w.sections()).unwrap();
    for _ in 0..steps {
        again.advance();
        g.w.advance();
    }
    assert_eq!(again.sections(), g.w.sections());
}

fn signs(w: &mut World) -> Vec<HoundSign> {
    w.take_events()
        .into_iter()
        .filter_map(|e| if let Event::Hound { sign, .. } = e { Some(sign) } else { None })
        .collect()
}

#[test]
fn it_follows_and_stays_and_only_the_team_may_use_it() {
    let (mut g, ben, eve, hound) = three(&[]);
    let from = g.pos();
    g.walk(from.x, from.z + 25_000);
    g.run(3 * STEPS_PER_SECOND as u32);
    assert!(flat(at(&g, hound), g.pos()) < 4500.0, "it is {} mm behind", flat(at(&g, hound), g.pos()));
    same_after_loading(&mut g, 90);

    g.conjure(&["plank"]);
    let (plank, had) = (g.item("plank"), g.has("plank"));
    g.act(PlayerCommand::Put { entity: hound, item: plank, amount: 5 });
    let to = PlayerCommand::Take { entity: hound, item: plank, amount: 2 };
    assert!(g.try_as(eve, to).is_err(), "strangers keep their hands off");
    assert_eq!(g.try_as(eve, PlayerCommand::Heel { hound }), Err(Refusal::NotYours {}));
    assert_eq!(g.attempt(PlayerCommand::Mount { entity: hound }), Err(Refusal::NotPossibleHere {}));

    // It stays when it is told to.
    g.act(PlayerCommand::Heel { hound });
    let there = at(&g, hound);
    g.walk(from.x, from.z + 10_000);
    g.run(120);
    assert!(flat(at(&g, hound), there) < 1500.0);
    // Ben takes it over: it follows him from now on.
    while g.w.players().get(ben).unwrap().pos.z < there.z - 2500 {
        let walk =
            PlayerCommand::Move { right: Axis::new(0), forward: Axis::new(127), turn: 0, jump: false, sprint: true };
        g.try_as(ben, walk).unwrap();
        g.run(5);
        assert!(g.w.step() < 60 * 120, "Ben never got there");
    }
    g.try_as(ben, stand()).unwrap();
    g.try_as(ben, PlayerCommand::Heel { hound }).unwrap();
    assert_eq!(g.w.clock_hounds()[&hound].minder, Some(ben));

    // Folded up it is back in the bag with all that it carried.
    g.walk(there.x, there.z - 1500);
    g.act(PlayerCommand::Remove { entity: hound });
    assert_eq!((g.has("folded_hound"), g.has("plank")), (1, had));
    assert!(g.w.clock_hounds().is_empty());
    g.assert_balanced();
}

#[test]
fn its_spring_runs_down_and_is_wound_up() {
    let (mut g, _, _, hound) = three(&[("clock_hound_spring_seconds", 30)]);
    let from = g.pos();
    let mut ran_down = false;
    for lap in 0..20 {
        g.walk(from.x, from.z + if lap % 2 == 0 { 20_000 } else { 0 });
        ran_down = g.w.clock_hounds()[&hound].wound == 0;
        if ran_down {
            break;
        }
    }
    assert!(ran_down, "{:?}", g.w.clock_hounds());
    let stands = at(&g, hound);
    g.walk(stands.x, stands.z - 8000);
    g.run(60);
    assert!(flat(at(&g, hound), stands) < 600.0, "it walks without a spring");
    g.walk(stands.x, stands.z - 1500);
    g.act(PlayerCommand::Heel { hound });
    assert_eq!(signs(&mut g.w), [HoundSign::Wound {}]);
    let h = &g.w.clock_hounds()[&hound];
    assert_eq!((h.order, g.w.hound_wound_pct(h)), (1, 100), "it still follows");
}

#[test]
fn it_fetches_what_lies_around() {
    let (mut g, _, _, hound) = three(&[]);
    // Two chests taken down with a bag that has no room leave a parcel.
    let start = g.pos();
    g.conjure(&["plank", "peg", "cut_stone", "cut_stone", "cut_stone"]);
    let one = g.place("chest", start.x, start.z + 6000, 0);
    let (stone, half) = (g.item("cut_stone"), g.has("cut_stone"));
    g.act(PlayerCommand::Put { entity: one, item: stone, amount: half });
    while g.w.players().get(g.me).unwrap().bag.slots().iter().any(Option::is_none) {
        g.conjure(&["cut_stone"]);
    }
    g.act(PlayerCommand::RemoveMany { entities: Marked::new(&[one]).unwrap() });
    let lies: BTreeMap<_, _> = g.w.parcels().values().next().expect("no parcel").items.clone();
    g.walk(start.x, start.z - 12_000);
    g.act(PlayerCommand::CallHorse {});
    assert_eq!(g.w.clock_hounds()[&hound].order, 2);
    same_after_loading(&mut g, 30);
    g.run(15 * STEPS_PER_SECOND as u32);
    assert!(g.w.parcels().is_empty(), "{:?}", g.w.clock_hounds());
    assert_eq!(g.w.animals().get(hound).unwrap().luggage.items().collect::<BTreeMap<_, _>>(), lies);
    assert_eq!(g.w.clock_hounds()[&hound].order, 1);
    assert!(flat(at(&g, hound), g.pos()) < 4500.0);
    g.assert_balanced();
}

#[test]
fn it_growls_at_strays() {
    let night = [
        ("stray_dark_permille", 0),
        ("stray_first_played_minutes", 0),
        ("stray_every_seconds", 1),
        ("stray_most_per_player", 1),
        ("stray_blocks_of_ten", 0),
    ];
    let (mut g, ..) = three(&night);
    for _ in 0..60 {
        g.run(60);
        if let Some(HoundSign::Growls { foe }) = signs(&mut g.w).first() {
            return assert!(g.w.guards().any(|(_, pos, _)| flat(pos, *foe) < 6000.0));
        }
    }
    panic!("it said nothing");
}

/// A round with a way out at the start of the first team, and two from different teams with a hound each.
fn round(c: Content) -> (Game, PlayerId) {
    let mut c = c;
    for (key, n) in [("first_exit", 0), ("exit", 1), ("body_stays", 1)] {
        c.balance.insert(format!("expedition_{key}_seconds"), n);
    }
    let map = Map::test_map(&c);
    let pos = map.start(TeamId(0));
    let mut pack = Pack::read(&map.to_pack()).unwrap();
    pack.places.push(Place { kind: "exit".into(), x: pos.x, z: pos.z });
    let map = Map::new(&c, pack).unwrap();
    let mut w = World::new(Arc::new(c), Arc::new(map), 7).unwrap();
    act(&mut w, &started(1)).unwrap();
    act(&mut w, &Command::Server { command: ServerCommand::OpenRound { size: Size::Duo {} } }).unwrap();
    let mut all = vec![];
    for (n, name) in ["Ada", "Eve"].into_iter().enumerate() {
        let player = act(&mut w, &join(name, n as u16)).unwrap().unwrap();
        let goods = [("folded_hound", 2), ("plank", 10)].map(|(id, n)| (w.content().find_item(id).unwrap(), n)).into();
        let group = vec![Arrival { player, trip: TripId { home: 1, epoch: 1, counter: n as u32 + 1 }, goods }];
        act(&mut w, &Command::Server { command: ServerCommand::Admit { group } }).unwrap();
        all.push(player);
    }
    let mut g = Game { w, me: all[0] };
    g.run(1);
    (g, all[1])
}

#[test]
fn on_an_expedition_it_comes_home_with_whoever_brought_it() {
    let (mut g, eve) = round(real_content());
    let start = g.pos();
    // A whistle brings it out of the bag.
    g.act(PlayerCommand::CallHorse {});
    let hound = *g.w.clock_hounds().keys().next().unwrap();
    assert_eq!(set_down(&mut g, start.x - 1500, start.z), Err(Refusal::NoRoom {}), "one each");
    let (plank, folded) = (g.item("plank"), g.item("folded_hound"));
    g.act(PlayerCommand::Put { entity: hound, item: plank, amount: 4 });
    // What Ada lays down it brings along.
    g.act(PlayerCommand::DropItems { item: plank, amount: 6 });
    g.act(PlayerCommand::CallHorse {});
    g.run(5 * STEPS_PER_SECOND as u32);
    assert_eq!(g.w.dropped().count(), 0, "{:?}", g.w.clock_hounds());
    assert_eq!(g.w.animals().get(hound).unwrap().luggage.count(plank), 10);
    assert_eq!(g.try_as(eve, PlayerCommand::Remove { entity: hound }), Err(Refusal::NotYours {}));
    same_after_loading(&mut g, 30);
    g.assert_balanced();

    g.act(PlayerCommand::Exit {});
    g.run(3 * STEPS_PER_SECOND as u32);
    let home = g.w.round().unwrap().to_settle().find_map(|(_, s)| match s {
        Settle::Close { home } => Some(home.clone()),
        _ => None,
    });
    assert_eq!(home, Some([(plank, 10), (folded, 2)].into()));
    assert!(g.w.clock_hounds().is_empty() && g.w.animals().all().next().is_none());
    g.assert_balanced();
}

#[test]
fn on_an_expedition_it_lies_where_its_minder_was_lost() {
    let (mut g, eve) = round(real_content());
    let start = g.pos();
    let hound = set_down(&mut g, start.x + 1500, start.z).unwrap();
    let (plank, folded) = (g.item("plank"), g.item("folded_hound"));
    g.act(PlayerCommand::Put { entity: hound, item: plank, amount: 4 });
    // She is gone for too long, and with that lost.
    act(&mut g.w, &leave(g.me)).unwrap();
    g.run(5 * STEPS_PER_SECOND as u32);
    let mut lies = BTreeMap::new();
    g.w.dropped().for_each(|(_, p)| *lies.entry(p.item).or_insert(0) += p.amount);
    assert_eq!(lies, [(plank, 10), (folded, 2)].into());
    assert!(g.w.clock_hounds().is_empty());
    assert_eq!(g.w.heaps(eve).count(), 0, "nobody has it before the ledger has said so");
    g.assert_balanced();
}

#[test]
fn on_an_expedition_it_blocks_no_chest_and_hides_nothing_from_the_ledger() {
    let (mut g, eve) = round(real_content());
    let start = g.pos();
    let hound = set_down(&mut g, start.x + 1500, start.z).unwrap();
    assert!(hound.0 as usize > g.w.map().blocks().spots.len(), "chests have the numbers up to there");
    // What Ada brought is hers until her trip is over, also when it was on the hound in between.
    let plank = g.item("plank");
    g.act(PlayerCommand::Put { entity: hound, item: plank, amount: 9 });
    assert_eq!(g.attempt(PlayerCommand::DropItems { item: plank, amount: 2 }), Err(Refusal::NotEnoughItems {}));
    g.act(PlayerCommand::DropItems { item: plank, amount: 1 });
    g.act(PlayerCommand::Take { entity: hound, item: plank, amount: 9 });
    g.act(PlayerCommand::DropItems { item: plank, amount: 9 });
    assert_eq!(g.w.heaps(eve).count(), 0);
    let lies: u32 = g.w.dropped().map(|(_, p)| p.amount).sum();
    assert_eq!((g.has("plank"), lies), (0, 10));
    g.assert_balanced();
}

#[test]
fn it_comes_after_whoever_is_too_far_for_a_way() {
    let mut c = easy_content(true);
    let slow = c.transports.iter_mut().find(|t| t.id == "clockwork_hound").unwrap();
    slow.speed_mm_per_s = 1500;
    let mut g = Game::new(c);
    g.conjure(&["folded_hound"]);
    let home = g.pos();
    g.walk(home.x, home.z - 200_000);
    let start = g.pos();
    let hound = set_down(&mut g, start.x + 1500, start.z).unwrap();
    let mut n = 0;
    while flat(at(&g, hound), g.pos()) < 252_000.0 {
        n += 1;
        g.walk(start.x, start.z + 34_000 * n);
    }
    let from = at(&g, hound);
    g.run(10 * STEPS_PER_SECOND as u32);
    assert!(flat(at(&g, hound), from) > 8_000.0, "{:?}", g.w.clock_hounds());
    same_after_loading(&mut g, 200);
}
