//! What chests, guards and drawings give, on a small map with one way in.

mod common;
use common::*;
use ff_api::*;
use ff_content::{Content, How, ItemId, DRAWING, SURVEY_MAP};
use ff_terrain::{Blocks, Map, Pack, Place, Spot};
use ff_world::World;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const CHESTS: usize = 40;

fn server(w: &mut World, command: ServerCommand) -> Option<PlayerId> {
    w.apply(&Command::Server { command }).unwrap()
}

fn checked(w: &World) -> World {
    let again = loaded(w, &w.sections()).unwrap();
    assert!(again.sections() == w.sections());
    assert_eq!(w.imbalance(), []);
    again
}

/// A round with chests of tier 5 all around the way in. The two teams are in these stages at home.
fn round(seed: u64, stages: [&str; 2], makes: impl Fn(&Content, ItemId) -> bool) -> (World, [PlayerId; 2]) {
    let content = Arc::new(real_content());
    let map = Map::test_map(&content);
    let from = map.start(TeamId(1));
    let mut pack = Pack::read(&map.to_pack()).unwrap();
    pack.places.push(Place { kind: "entrance".into(), x: from.x, z: from.z });
    let spot = |n: i32| Spot {
        kind: "chest".into(),
        place: "yard".into(),
        tier: 5,
        pos: map.land().on_ground(from.x + 200 * (n % 7 - 3), from.z + 200 * (n / 7 - 3)),
    };
    pack.blocks = Blocks::new(vec![], vec![], (0..CHESTS as i32).map(spot).collect()).unwrap();
    let map = Arc::new(Map::from_pack(&content, &pack.write()).unwrap());
    let mut w = World::new(content.clone(), map, seed).unwrap();
    w.apply(&started(1)).unwrap();
    server(&mut w, ServerCommand::OpenRound { size: Size::Solo {} });
    let loot = content.expedition_loot().unwrap();
    let goods: BTreeSet<ItemId> = loot.crates().flat_map(|(.., c)| &c.goods).map(|(i, _)| *i).collect();
    let players = [("Ada", 0u16), ("Bo", 1)].map(|(name, team)| {
        let player = w.apply(&join(name, team)).unwrap().unwrap();
        let stage = content.find_stage(stages[usize::from(team)]).unwrap();
        let makes = goods.iter().copied().filter(|i| makes(&content, *i)).collect();
        server(&mut w, ServerCommand::TeamAhead { team: TeamId(team), stage, makes });
        let trip = TripId { home: 1, epoch: 1, counter: u32::from(team) + 1 };
        server(&mut w, ServerCommand::Admit { group: vec![Arrival { player, trip, goods: Default::default() }] });
        player
    });
    (w, players)
}

fn seen(w: &World, player: PlayerId) -> BTreeMap<EntityId, Vec<Stack>> {
    let mut all: BTreeMap<EntityId, Vec<Stack>> = BTreeMap::new();
    for (id, _, stack) in w.chests(player, u64::MAX) {
        all.entry(id).or_default().push(stack);
    }
    all
}

fn take(w: &mut World, player: PlayerId, entity: EntityId, s: Stack) -> Result<(), Refusal> {
    let command = PlayerCommand::Take { entity, item: s.item, amount: s.amount };
    w.apply(&Command::Player { player, command }).map(|_| ())
}

#[test]
fn a_chest_is_for_the_stage_of_the_team_that_opens_it() {
    let (mut w, [ada, bo]) = round(7, ["settlement", "windows"], |_, _| true);
    let stage = |w: &World, s: &Stack| w.content().stage(w.content().item(s.item).unwrap().stage).unwrap().order;
    let (poor, rich) = (seen(&w, ada), seen(&w, bo));
    assert_eq!((poor.len(), rich.len()), (CHESTS, CHESTS));
    let latest = |w: &World, all: &BTreeMap<_, Vec<Stack>>| all.values().flatten().map(|s| stage(w, s)).max().unwrap();
    // of the later stages the new team finds nothing but a good weapon, which is of the second
    assert_eq!((latest(&w, &poor), latest(&w, &rich)), (2, 3));
    // the best chests nearly always hold more than goods, and not always the same
    let more = rich.values().filter(|c| c.len() > 1).count();
    assert!(more > CHESTS / 2, "{more} of {CHESTS} hold more");
    let drawing = w.content().find_item(DRAWING).unwrap();
    assert!(rich.values().flatten().any(|s| s.item == drawing));
    checked(&w);

    // What Bo leaves is what the others find, whatever their stage.
    let (&chest, inside) = rich.iter().find(|(_, c)| c.len() > 1).unwrap();
    take(&mut w, bo, chest, inside[0]).unwrap();
    w = checked(&w);
    assert_eq!(seen(&w, ada)[&chest], inside[1..]);
    assert_eq!(take(&mut w, ada, chest, inside[0]), Err(Refusal::NotEnoughItems {}));
    for s in &inside[1..] {
        take(&mut w, ada, chest, *s).unwrap();
        w = checked(&w);
    }
    assert!(!seen(&w, bo).contains_key(&chest));
    assert_eq!(take(&mut w, bo, chest, inside[0]), Err(Refusal::NoSuchThing {}));
}

#[test]
fn no_chest_holds_goods_that_the_team_has_yet_to_learn() {
    // of the third stage this team makes nothing yet, so it finds goods of the second
    let old = |c: &Content, i: ItemId| c.stage(c.item(i).unwrap().stage).unwrap().order < 3;
    let (w, [_, bo]) = round(8, ["settlement", "windows"], old);
    let loot = w.content().expedition_loot().unwrap();
    let walls = w.content().find_stage("walls").unwrap();
    let goods = &loot.of(walls, 5).unwrap().goods;
    for (_, chest) in seen(&w, bo) {
        assert!(chest.iter().any(|s| goods.contains(&(s.item, s.amount))), "{chest:?}");
    }
}

#[test]
fn a_chest_with_nothing_left_is_told_as_open() {
    let (mut w, [ada, _]) = round(7, ["settlement", "windows"], |_, _| true);
    let (chest, at, _) = w.chests(ada, u64::MAX).next().unwrap();
    let open = |w: &World| w.emptied_round_chests(at, 100).collect::<Vec<_>>();
    assert!(open(&w).is_empty(), "sealed");
    let inside = seen(&w, ada)[&chest].clone();
    for (n, stack) in inside.iter().enumerate() {
        take(&mut w, ada, chest, *stack).unwrap();
        assert_eq!(open(&w).is_empty(), n + 1 < inside.len(), "shut while something is left");
    }
    assert_eq!(open(&checked(&w)), [at]);
}

#[test]
fn another_round_holds_other_things() {
    let what = |seed| {
        let (w, [ada, _]) = round(seed, ["walls", "walls"], |_, _| true);
        seen(&w, ada)
    };
    assert_eq!(what(1), what(1));
    assert_ne!(what(1), what(2));
}

/// Of a save from before the chests had a section of their own, the goods in the round itself are still there.
#[test]
fn a_round_from_before_keeps_its_chests() {
    use ff_base::Wire;
    let (w, [ada, _]) = round(7, ["walls", "walls"], |_, _| true);
    let peg = w.content().find_item("peg").unwrap();
    let mut sections = w.sections();
    sections.retain(|s| s.id != 43);
    // the round ends with its stock, chests and guards, which are all empty here
    let bytes = &mut sections.iter_mut().find(|s| s.id == 14).unwrap().bytes;
    assert!(bytes.ends_with(&[0, 0, 0]));
    bytes.truncate(bytes.len() - 3);
    let chest = Stack { item: peg, amount: 5 };
    BTreeMap::from([(peg, 5u64)]).put(bytes);
    BTreeMap::from([(EntityId(1), chest)]).put(bytes);
    bytes.push(0);
    let mut old = loaded(&w, &sections).unwrap();
    assert_eq!(seen(&old, ada), [(EntityId(1), vec![chest])].into());
    old = checked(&old);
    take(&mut old, ada, EntityId(1), chest).unwrap();
    assert!(seen(&checked(&old), ada).is_empty());
}

#[test]
fn a_drawing_brought_home_teaches_the_team() {
    let mut w = world(real_content());
    w.apply(&started(1)).unwrap();
    let ada = w.apply(&join("Ada", 0)).unwrap().unwrap();
    let drawing = w.content().find_item(DRAWING).unwrap();
    let found = |w: &World| {
        let known = w.progress().team(TeamId(0)).unwrap().unlocked().iter();
        known.filter(|u| w.content().unlock(**u).unwrap().how == How::Found).count()
    };
    let trip = |w: &mut World, n: u64| {
        server(w, ServerCommand::Depart { player: ada, home: 1, host: 2 });
        let trip = w.trips().unwrap().away(ada).unwrap().trip;
        server(w, ServerCommand::TripOpened { trip });
        let end = ServerCommand::TripEnded { trip, goods: [(drawing, n)].into() };
        server(w, end.clone());
        server(w, end);
        *w = checked(w);
        w.apply(&join("Ada", 0)).unwrap();
    };
    trip(&mut w, 2);
    assert_eq!(found(&w), 2);
    // when there is nothing left to learn it is a key part
    trip(&mut w, 200);
    let learnt = found(&w);
    assert!(learnt > 5 && w.progress().could_find(w.content(), TeamId(0)).next().is_none());
    let bag = &w.players().get(ada).unwrap().bag;
    assert_eq!(bag.count(drawing), 0);
    let parts: u32 = w.content().parts.iter().map(|p| bag.count(p.item)).sum();
    assert_eq!(parts as usize, 202 - learnt);
}

/// Whoever asks for what they cannot see learns nothing of it.
#[test]
fn a_chest_far_away_keeps_its_secret() {
    let (mut w, [ada, _]) = round(7, ["walls", "walls"], |_, _| true);
    let all = seen(&w, ada);
    let nail = w.content().find_item("nail").unwrap();
    let forward =
        PlayerCommand::Move { right: Axis::default(), forward: Axis::new(127), turn: 0, jump: false, sprint: false };
    w.apply(&Command::Player { player: ada, command: forward }).unwrap();
    (0..600).for_each(|_| w.advance());
    for (id, inside) in all {
        for s in [inside[0], Stack { item: nail, amount: 999 }] {
            assert_eq!(take(&mut w, ada, id, s), Err(Refusal::TooFar {}));
        }
    }
}

fn act_in(w: &mut World, player: PlayerId, command: PlayerCommand) -> Result<(), Refusal> {
    w.apply(&Command::Player { player, command }).map(|_| ())
}

#[test]
fn the_pocket_and_the_ground_keep_what_is_put_there() {
    let (mut w, [ada, bo]) = round(7, ["walls", "walls"], |_, _| true);
    let key: BTreeSet<ItemId> = w.content().parts.iter().map(|p| p.item).collect();
    let (chest, s) = seen(&w, ada)
        .into_iter()
        .find_map(|(id, all)| all.into_iter().find(|s| s.amount > 1 && !key.contains(&s.item)).map(|s| (id, s)))
        .unwrap();
    take(&mut w, ada, chest, s).unwrap();
    let Stack { item, amount } = s;
    let bag = |w: &World, id| w.players().get(id).unwrap().bag.count(item);
    let pocket = |w: &World| w.round().unwrap().pocket(ada).unwrap().get(&item).copied().unwrap_or(0);
    let into = |amount, out| PlayerCommand::Pocket { item, amount, out };

    assert_eq!(act_in(&mut w, ada, into(amount + 1, false)), Err(Refusal::NotEnoughItems {}));
    act_in(&mut w, ada, into(amount, false)).unwrap();
    assert_eq!((bag(&w, ada), pocket(&w)), (0, amount));
    w = checked(&w);
    assert_eq!(act_in(&mut w, ada, into(amount + 1, true)), Err(Refusal::NotEnoughItems {}));
    act_in(&mut w, ada, into(amount, true)).unwrap();
    assert_eq!((bag(&w, ada), pocket(&w)), (amount, 0));

    // in two goes at one place, it is one heap, and what was found is for anybody
    act_in(&mut w, ada, PlayerCommand::DropItems { item, amount: 1 }).unwrap();
    act_in(&mut w, ada, PlayerCommand::DropItems { item, amount: amount - 1 }).unwrap();
    assert_eq!(act_in(&mut w, ada, PlayerCommand::DropItems { item, amount: 1 }), Err(Refusal::NotEnoughItems {}));
    w = checked(&w);
    let heaps: Vec<_> = w.heaps(bo).collect();
    assert_eq!((heaps.len(), &heaps[0].2), (1, &BTreeMap::from([(item, amount)])));
    // both reach for it, and only one gets it
    let entity = heaps[0].0;
    take(&mut w, bo, entity, s).unwrap();
    assert_eq!(take(&mut w, ada, entity, s), Err(Refusal::NoSuchThing {}));
    assert_eq!((bag(&w, ada), bag(&w, bo)), (0, amount));
    checked(&w);
}

#[test]
fn a_trip_that_found_something_is_told_once_after_coming_home() {
    let mut w = world(real_content());
    w.apply(&started(1)).unwrap();
    let ada = w.apply(&join("Ada", 0)).unwrap().unwrap();
    let nail = w.content().find_item("nail").unwrap();
    for n in [3u64, 0] {
        server(&mut w, ServerCommand::Depart { player: ada, home: 1, host: 2 });
        let trip = w.trips().unwrap().away(ada).unwrap().trip;
        server(&mut w, ServerCommand::TripOpened { trip });
        let mut goods: BTreeMap<ItemId, u64> = w.trips().unwrap().away(ada).unwrap().goods.clone();
        if n > 0 {
            *goods.entry(nail).or_default() += n;
        }
        w.take_events_with_audience();
        server(&mut w, ServerCommand::TripEnded { trip, goods });
        w = checked(&w);
        let told = |w: &mut World| {
            let all = w.take_events_with_audience().into_iter().map(|e| e.1);
            all.filter(|e| matches!(e, Event::BroughtHome { .. })).collect::<Vec<_>>()
        };
        assert_eq!(told(&mut w), []);
        w.apply(&join("Ada", 0)).unwrap();
        let all = told(&mut w);
        let gain = Event::BroughtHome { goods: vec![(nail, 3)], learnt: vec![], places: 0 };
        assert_eq!(all, if n > 0 { vec![gain] } else { vec![] });
        w.apply(&leave(ada)).unwrap();
        w.apply(&join("Ada", 0)).unwrap();
        assert_eq!(told(&mut w), []);
    }
}

/// What a team asks for at the gate lies in more of its chests, and nothing else changes for the other team.
#[test]
fn a_commission_makes_its_kind_likelier() {
    let content = real_content();
    let loot = content.expedition_loot().unwrap();
    let paper = 1 + loot.kinds().iter().position(|k| k == "paper").unwrap() as u8;
    let map = content.find_item(SURVEY_MAP).unwrap();
    let maps = |w: &World, id| seen(w, id).values().flatten().filter(|s| s.item == map).count();
    let mut found = [0; 3];
    for seed in 0..20 {
        let (mut w, [ada, bo]) = round(seed, ["walls", "walls"], |_, _| true);
        found[0] += maps(&w, ada);
        let others = seen(&w, bo);
        let wants = |kinds| ServerCommand::TeamWants { team: TeamId(0), kinds };
        assert!(w.apply(&Command::Server { command: wants(vec![9]) }).is_err());
        server(&mut w, wants(vec![paper]));
        w = checked(&w);
        found[1] += maps(&w, ada);
        found[2] += 1;
        assert_eq!(seen(&w, bo), others);
    }
    // 30% of the best chests, and half as much again
    let all = found[2] * CHESTS;
    assert!((all / 4..all * 35 / 100).contains(&found[0]) && found[1] > found[0] * 13 / 10, "{found:?}");
}

#[test]
fn a_survey_map_shows_places_nobody_has_been_to() {
    let content = Arc::new(real_content());
    let map = Map::test_map(&content);
    let home = map.start(TeamId(0));
    let mut pack = Pack::read(&map.to_pack()).unwrap();
    pack.places.retain(|p| !["ruin", "village"].contains(&p.kind.as_str()));
    let ruins = (1..=6).map(|n| Place { kind: "ruin".into(), x: home.x, z: home.z + 1000 * n });
    pack.places.extend(ruins);
    let map = Arc::new(Map::from_pack(&content, &pack.write()).unwrap());
    let survey = content.find_item(SURVEY_MAP).unwrap();
    let mut w = World::new(content.clone(), map, 5).unwrap();
    w.apply(&started(1)).unwrap();
    let ada = w.apply(&join("Ada", 0)).unwrap().unwrap();
    let all = w.map().places().iter().filter(|p| !["town", "visitor_gate", "raid_camp"].contains(&p.kind.as_str()));
    let all = all.map(|p| (p.x, p.z)).collect::<BTreeSet<_>>().len();
    let mut shown = 0;
    let mut learnt = 0;
    while learnt == 0 {
        server(&mut w, ServerCommand::Depart { player: ada, home: 1, host: 2 });
        let trip = w.trips().unwrap().away(ada).unwrap().trip;
        server(&mut w, ServerCommand::TripOpened { trip });
        server(&mut w, ServerCommand::TripEnded { trip, goods: [(survey, 1)].into() });
        w = checked(&w);
        w.take_events_with_audience();
        w.apply(&join("Ada", 0)).unwrap();
        let home = w.take_events_with_audience().into_iter().find_map(|(_, e)| match e {
            Event::BroughtHome { goods, learnt, places } => Some((goods, learnt, places)),
            _ => None,
        });
        let (goods, new, places) = home.unwrap();
        assert_eq!(goods, []);
        assert!(places <= 4 && (places == 0) != new.is_empty());
        (shown, learnt) = (shown + usize::from(places), new.len());
    }
    assert_eq!(shown, all);
    assert_eq!(w.team_marks(TeamId(0)).unwrap().found.len(), all);
}

#[test]
fn a_mate_can_be_treated_in_a_round() {
    let (mut w, [ada, _]) = round(7, ["settlement", "settlement"], |_, _| true);
    let command = PlayerCommand::TreatMate { mate: PlayerId(99) };
    // Not "not possible here": the command gets as far as looking for the mate.
    assert_eq!(w.apply(&Command::Player { player: ada, command }).map(|_| ()), Err(Refusal::NoSuchThing {}));
}
