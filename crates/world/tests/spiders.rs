//! Clockwork spiders: where they get, what stops them, and what whoever catches one has of it. Ada sets them down, Eve
//! of another team keeps her base against them.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_content::{Content, UnlockId};
use ff_world::Spider;

const ON: PlayerCommand = PlayerCommand::SteerSpider { on: true };
const OFF: PlayerCommand = PlayerCommand::SteerSpider { on: false };

/// Ada with two spiders in her bag, and Eve.
fn two(all_unlocked: bool, more: impl FnOnce(&mut Content)) -> (Game, PlayerId) {
    let mut c = easy_content(all_unlocked);
    more(&mut c);
    let mut g = Game::new(c);
    let eve = g.join("Eve", 1);
    g.conjure(&["clockwork_spider"]);
    g.run(60);
    (g, eve)
}

fn set(c: &mut Content, id: &str, value: i64) {
    assert!(c.balance.insert(id.into(), value).is_some(), "{id} is not in the balance files");
}

fn spider(g: &Game) -> Spider {
    g.w.own_spider(g.me).map_or_else(|| g.w.spiders().last().expect("a spider").1.clone(), |(_, s)| s.clone())
}

fn number(g: &Game) -> PlayerId {
    g.w.spiders().last().unwrap().0
}

/// One step of whoever has the keys, straight towards a place.
fn towards(g: &mut Game, from: Pos, x: i32, z: i32, creeps: bool) {
    let (dx, dz) = (x - from.x, z - from.z);
    let most = dx.abs().max(dz.abs()).max(1);
    let part = |d: i32| Axis::new((i64::from(d) * 127 / i64::from(most)) as i8);
    let (right, forward) = (part(dx), part(dz));
    g.act(match creeps {
        true => PlayerCommand::Creep { right, forward, turn: 0 },
        false => PlayerCommand::Move { right, forward, turn: 0, jump: false, sprint: false },
    });
    g.run(1);
}

/// Steers it there. False when it got no nearer than half a metre in so many seconds, or stopped.
fn steer(g: &mut Game, x: i32, z: i32, seconds: u64) -> bool {
    for _ in 0..seconds * STEPS_PER_SECOND {
        let s = spider(g);
        if (s.pos.x - x).abs().max((s.pos.z - z).abs()) < 500 {
            return true;
        }
        if !s.steered {
            return false;
        }
        towards(g, s.pos, x, z, false);
    }
    false
}

fn stopped(g: &mut Game) -> Vec<(Audience, SpiderEnd)> {
    let all = g.w.take_events_with_audience().into_iter();
    all.filter_map(|(to, e)| if let Event::SpiderStopped { why, .. } = e { Some((to, why)) } else { None }).collect()
}

/// The world goes on in the same way after it was saved and loaded here.
fn same_after_loading(g: &mut Game, steps: u32) {
    let mut again = loaded(&g.w, &g.w.sections()).unwrap();
    for _ in 0..steps {
        again.advance();
        g.w.advance();
    }
    assert!(again.sections() == g.w.sections(), "it goes on in another way");
}

fn as_her(g: &mut Game, player: PlayerId, what: impl FnOnce(&mut Game)) {
    let me = std::mem::replace(&mut g.me, player);
    what(g);
    g.me = me;
}

/// Whoever `g.me` is has a stack of all that goes into these.
fn stock(g: &mut Game, structures: &[&str]) {
    let c = g.w.content().clone();
    let costs = structures.iter().flat_map(|id| &c.structure(c.find_structure(id).unwrap()).unwrap().build_cost);
    let goods: std::collections::BTreeSet<&str> = costs.map(|(i, _)| c.item(*i).unwrap().id.as_str()).collect();
    g.conjure(&goods.into_iter().collect::<Vec<_>>());
    g.run(6);
}

/// A room of timber walls around a place, `high` walls one on top of the other.
fn room(g: &mut Game, x: i32, z: i32, high: i32, roof: bool, one: &str) {
    let size = size(g.w.content(), &kind(g.w.content(), "timber_wall")).unwrap();
    let half = size.x / 2;
    let put = |g: &mut Game, id: &str, pos: Pos, turn: u8| {
        let kind = kind(g.w.content(), id);
        g.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(turn) });
    };
    (0..2).for_each(|_| stock(g, &["timber_wall", "plank_floor", one]));
    let sides = [(0, -half, 0), (0, half, 0), (-half, 0, 1), (half, 0, 1)];
    let y = sides.iter().map(|(dx, dz, _)| g.w.map().height(x + dx, z + dz)).max().unwrap() + 100;
    for level in 0..high {
        for (n, (dx, dz, turn)) in sides.into_iter().enumerate() {
            let id = if n == 0 && level == 0 { one } else { "timber_wall" };
            put(g, id, Pos::new(x + dx, y + level * size.y, z + dz), turn);
        }
    }
    if roof {
        put(g, "plank_floor", Pos::new(x, y + high * size.y, z), 0);
    }
}

fn inside(g: &Game, x: i32, z: i32) -> bool {
    let at = spider(g).pos;
    (at.x - x).abs() < 1500 && (at.z - z).abs() < 1500
}

#[test]
fn it_goes_where_it_is_steered_while_the_body_stays() {
    let (mut g, eve) = two(true, |_| {});
    let (home, had) = (g.pos(), g.has("clockwork_spider"));
    assert_eq!(g.attempt(OFF), Err(Refusal::NotPossibleHere {}));
    g.act(PlayerCommand::Move { right: Axis::new(0), forward: Axis::new(127), turn: 0, jump: false, sprint: false });
    assert_eq!(g.attempt(ON), Err(Refusal::Busy {}), "not while walking");
    g.act(stand());
    g.run(1);
    let home = Pos { z: g.pos().z, ..home };
    g.act(ON);
    assert_eq!((g.has("clockwork_spider"), g.w.eyes_of(g.me)), (had - 1, Some(home)));
    assert!(steer(&mut g, home.x + 12_000, home.z + 5000, 10));
    assert_eq!(g.pos(), home, "her body stands where it was");
    assert!(g.w.eyes_of(g.me).unwrap().distance(home) > 11_000);
    same_after_loading(&mut g, 90);
    g.assert_balanced();

    // Her hands are busy with it. Nobody else has a word in it.
    let plank = g.item("plank");
    let place = PlayerCommand::Place { kind: kind(g.w.content(), "chest"), pos: home, turn: QuarterTurn::new(0) };
    for command in
        [ON, PlayerCommand::Draw {}, place, PlayerCommand::Sell { market: EntityId(1), item: plank, amount: 1 }]
    {
        assert_eq!(g.attempt(command), Err(Refusal::Busy {}));
    }
    assert!(g.try_as(eve, OFF).is_err());
    assert!(g.try_as(eve, ON).is_err(), "she has none");

    // Let go it waits, and goes on where it was with what is left of its spring.
    g.act(OFF);
    let (waits, left) = (spider(&g).pos, spider(&g).left);
    g.walk(home.x - 3000, home.z);
    assert_eq!((spider(&g).pos, spider(&g).left, g.has("clockwork_spider")), (waits, left, had - 1));
    g.act(ON);
    assert_eq!((g.has("clockwork_spider"), spider(&g).steered), (had - 1, true));
    g.w.apply(&leave(g.me)).unwrap();
    assert!(g.w.steers(g.me).is_none());
    same_after_loading(&mut g, 60);
}

#[test]
fn it_climbs_an_open_yard_and_no_shut_room() {
    let (mut g, _) = two(true, |_| {});
    let a = g.pos();
    let (x, z) = (a.x, a.z + 12_000);
    room(&mut g, x, z, 2, false, "timber_wall");
    g.act(ON);
    assert!(steer(&mut g, x, z, 30) && inside(&g, x, z), "over the wall: {:?}", spider(&g).pos);
    let ground = g.w.map().height(x, z);
    g.act(stand());
    g.run(120);
    assert!((spider(&g).pos.y - ground).abs() < 700, "it comes down inside");
    assert!(steer(&mut g, x, z + 6000, 30), "and out again");
    g.act(OFF);

    let (mut g, _) = two(true, |_| {});
    room(&mut g, x, z, 1, true, "timber_door");
    let door = g.w.building().all().map(|(e, _)| e).find(|e| g.w.building().is_door(*e)).unwrap();
    let wide = |g: &mut Game| {
        // From every side and at every corner, straight and aslant.
        for (dx, dz) in [(0, -4000), (900, -4000), (-4000, 0), (-4000, -4000), (0, 4000), (4000, 700), (4000, 4000)] {
            steer(g, x + dx, z + dz, 20);
            steer(g, x, z, 12);
            let at = spider(g).pos;
            let roof = at.y > g.w.map().height(x, z) + 2000;
            assert!(roof || !inside(g, x, z), "{at:?} from {dx} {dz}");
        }
    };
    g.walk(x + 2500, z - 4500);
    g.act(PlayerCommand::SetDoor { entity: door, shut: true });
    g.act(ON);
    wide(&mut g);
    // Through an open door it gets, like anybody.
    steer(&mut g, x, z - 5000, 20);
    g.act(OFF);
    g.act(PlayerCommand::SetDoor { entity: door, shut: false });
    g.act(ON);
    assert!(steer(&mut g, x, z, 12) && inside(&g, x, z), "{:?}", spider(&g).pos);
    assert!(spider(&g).pos.y < g.w.map().height(x, z) + 1000);
}

/// Where a belt goes through a wall there is a gap that no person fits through.
#[test]
fn it_gets_in_where_a_belt_does() {
    let (mut g, _) = two(true, |_| {});
    let a = g.pos();
    let (x, z) = (a.x, a.z + 12_000);
    room(&mut g, x, z, 1, true, "timber_belt_wall");
    g.act(ON);
    assert!(steer(&mut g, x, z, 20) && inside(&g, x, z), "{:?}", spider(&g).pos);
    assert!(spider(&g).pos.y < g.w.map().height(x, z) + 1500);
}

/// Whoever stands in a door that shuts would be lifted onto what is above it. A spider is caught by it instead.
#[test]
fn a_door_shut_on_it_catches_it() {
    let (mut g, _) = two(true, |_| {});
    let a = g.pos();
    let (x, z) = (a.x, a.z + 8000);
    room(&mut g, x, z, 1, true, "timber_door");
    let door = g.w.building().all().map(|(e, _)| e).find(|e| g.w.building().is_door(*e)).unwrap();
    g.act(PlayerCommand::SetDoor { entity: door, shut: false });
    g.act(ON);
    while spider(&g).pos.z < z - 2000 {
        let at = spider(&g).pos;
        towards(&mut g, at, x, z, false);
    }
    // It goes on into the frame until the door would shut on it.
    let mate = g.join("Bo", 0);
    let mut caught = false;
    for _ in 0..90 {
        let (at, before) = (spider(&g).pos, g.w.building().shut(door));
        g.try_as(mate, PlayerCommand::SetDoor { entity: door, shut: true }).unwrap();
        g.run(1);
        if spider(&g).lies() {
            assert_eq!(spider(&g).pos, at, "it lies where it was");
            caught = true;
            break;
        }
        assert_eq!(before, Some(false));
        g.try_as(mate, PlayerCommand::SetDoor { entity: door, shut: false }).unwrap();
        towards(&mut g, at, x, z, false);
    }
    assert!(caught && g.w.steers(g.me).is_none());
    assert_eq!(stopped(&mut g), [(Audience::Player { player: g.me }, SpiderEnd::Crushed {})]);
    same_after_loading(&mut g, 60);
}

#[test]
fn a_hand_catches_it_and_takes_it_apart() {
    let (mut g, eve) = two(true, |_| {});
    let e = g.w.players().get(eve).unwrap().pos;
    let had = g.has("clockwork_spider");
    g.walk(e.x + 30_000, e.z);
    g.act(ON);
    let one = number(&g);
    let take = PlayerCommand::TakeSpider { spider: one };
    assert_eq!(g.try_as(eve, take.clone()), Err(Refusal::TooFar {}));
    assert_eq!(g.attempt(take.clone()), Err(Refusal::Busy {}));
    assert!(steer(&mut g, e.x + 1500, e.z, 20));
    g.w.take_events();
    for (spider, why) in [(PlayerId(one.0 + 1), Refusal::NoSuchThing {}), (eve, Refusal::NoSuchThing {})] {
        assert_eq!(g.try_as(eve, PlayerCommand::TakeSpider { spider }), Err(why));
    }
    g.try_as(eve, take.clone()).unwrap();
    let why = SpiderEnd::Caught { by: eve };
    let to_both = [(Audience::Player { player: g.me }, why), (Audience::Team { team: TeamId(1) }, why)];
    assert_eq!(stopped(&mut g), to_both);
    assert!(spider(&g).lies() && g.w.steers(g.me).is_none());
    // She can't go on with it, however hard she tries: that takes another one.
    let lies = spider(&g).pos;
    g.act(stand());
    g.run(30);
    assert_eq!(g.w.spiders().find(|(n, _)| *n == one).unwrap().1.pos, lies);
    same_after_loading(&mut g, 60);

    let springs = |g: &Game| g.w.players().get(eve).unwrap().bag.count(g.item("steel_spring"));
    assert_eq!(springs(&g), 0);
    g.try_as(eve, take.clone()).unwrap();
    assert_eq!((springs(&g), g.w.spiders().count()), (2, 0));
    let apart = |e: &Event| matches!(e, Event::SpiderApart { by, team: TeamId(0), learned: None } if *by == eve);
    assert_eq!(g.w.take_events().iter().filter(|e| apart(e)).count(), 2, "both teams are told");
    assert_eq!(g.try_as(eve, take), Err(Refusal::NoSuchThing {}), "once");
    g.assert_balanced();
    assert_eq!(g.has("clockwork_spider"), had - 1);
}

/// No hand reaches through a wall for one.
#[test]
fn a_wall_keeps_hands_off_it() {
    let (mut g, eve) = two(true, |_| {});
    let e = g.w.players().get(eve).unwrap().pos;
    as_her(&mut g, eve, |g| {
        stock(g, &["timber_wall"]);
        g.place("timber_wall", e.x, e.z + 1500, 0);
    });
    g.walk(e.x, e.z + 12_000);
    g.act(ON);
    assert!(steer(&mut g, e.x, e.z + 2300, 20), "{:?}", spider(&g).pos);
    let take = PlayerCommand::TakeSpider { spider: number(&g) };
    assert_eq!(g.try_as(eve, take), Err(Refusal::Blocked {}));
}

#[test]
fn whoever_takes_one_apart_learns_what_its_owners_can_make() {
    let (mut g, eve) = two(false, |c| {
        set(c, "spider_spring_seconds", 20);
        let first = ff_content::StageId(c.stages.iter().position(|s| s.order == 1).unwrap() as u16);
        let nail = c.find_recipe("nail").unwrap();
        for id in ["plan_clockwork_spider", "plan_open_hub", "plan_storm_sails"] {
            let n = c.find_unlock(id).unwrap();
            let u = &mut c.unlocks[usize::from(n.0)];
            (u.stage, u.needs) = (first, vec![]);
            if id == "plan_open_hub" {
                u.recipes = vec![nail];
            }
        }
    });
    let nails =
        g.w.content()
            .unlocks
            .iter()
            .position(|u| u.how == ff_content::How::Milestone && u.recipes.contains(&g.recipe("nail")));
    let nails = UnlockId(nails.unwrap() as u16);
    g.conjure(&["plank", "iron_bar"]);
    for (item, amount) in g.w.content().unlock(nails).unwrap().cost.clone() {
        g.act(PlayerCommand::GiveForUnlock { unlock: nails, item, amount });
    }
    assert!(g.w.progress().team(TeamId(0)).unwrap().unlocked().contains(&nails));
    let e = g.w.players().get(eve).unwrap().pos;
    g.walk(e.x + 10_000, e.z);
    let known = |g: &Game| g.w.progress().team(TeamId(1)).unwrap().unlocked().clone();
    // First how the spider itself is made, then what Ada's team can make. What neither knows, nobody learns from it.
    for expected in [Some("plan_clockwork_spider"), Some("plan_open_hub"), None] {
        let before = known(&g);
        g.act(ON);
        assert!(steer(&mut g, e.x + 1000, e.z, 10));
        g.w.take_events();
        let take = PlayerCommand::TakeSpider { spider: number(&g) };
        g.try_as(eve, take.clone()).unwrap();
        g.try_as(eve, take).unwrap();
        let expected = expected.map(|id| g.unlock(id));
        let told = g.w.take_events().into_iter().find_map(|e| match e {
            Event::SpiderApart { learned, .. } => Some(learned),
            _ => None,
        });
        assert_eq!(told, Some(expected));
        let new: Vec<UnlockId> = known(&g).difference(&before).copied().collect();
        assert_eq!(new, expected.into_iter().collect::<Vec<_>>());
    }
    assert!(!known(&g).contains(&g.unlock("plan_storm_sails")));
    loaded(&g.w, &g.w.sections()).unwrap();
}

/// Nobody has to be there: this is what helps a team that is away, or somebody who plays alone.
#[test]
fn a_base_catches_it_by_itself() {
    let (mut g, eve) = two(true, |_| {});
    let e = g.w.players().get(eve).unwrap().pos;
    let mut post = EntityId(0);
    as_her(&mut g, eve, |g| {
        g.conjure(&["guard_body", "gilt_brass"]);
        stock(g, &["snare"]);
        g.place("snare", e.x + 10_000, e.z, 0);
        post = g.place("clockwork_guard", e.x, e.z + 10_000, 0);
    });
    g.walk(e.x + 24_000, e.z + 10_000);
    g.w.apply(&leave(eve)).unwrap();

    g.act(ON);
    g.w.take_events();
    assert!(!steer(&mut g, e.x, e.z + 10_000, 20), "the guard feels it");
    let far = spider(&g).pos.distance(Pos::new(e.x, spider(&g).pos.y, e.z + 10_000));
    assert!((3500..=4600).contains(&far), "{far}");
    let to_both = [
        (Audience::Player { player: g.me }, SpiderEnd::Trapped {}),
        (Audience::Team { team: TeamId(1) }, SpiderEnd::Trapped {}),
    ];
    assert_eq!(stopped(&mut g), to_both);

    // Creeping it gets nearer before it is felt.
    g.act(ON);
    while spider(&g).steered {
        let at = spider(&g).pos;
        towards(&mut g, at, e.x, e.z + 10_000, true);
    }
    let far = spider(&g).pos.distance(Pos::new(e.x, spider(&g).pos.y, e.z + 10_000));
    assert!(far < 2400, "{far}");
    stopped(&mut g);

    g.act(ON);
    steer(&mut g, e.x + 14_000, e.z, 20);
    assert!(!steer(&mut g, e.x + 4000, e.z, 20), "the snare has it");
    assert_eq!(stopped(&mut g), to_both);
    assert_eq!(g.w.spiders().filter(|(_, s)| s.lies()).count(), 3);
    same_after_loading(&mut g, 60);
    // Of one player no more than three lie around.
    g.act(ON);
    assert_eq!(g.w.spiders().count(), 3);
    g.assert_balanced();
}

/// Own traps and guards know their own.
#[test]
fn the_own_base_lets_it_pass_and_mates_pick_it_up() {
    let (mut g, _) = two(true, |_| {});
    let bo = g.join("Bo", 0);
    let a = g.pos();
    g.conjure(&["guard_body", "gilt_brass"]);
    g.place("clockwork_guard", a.x + 3000, a.z + 3000, 0);
    g.act(ON);
    assert!(steer(&mut g, a.x + 1000, a.z + 3000, 10));
    let take = PlayerCommand::TakeSpider { spider: number(&g) };
    assert_eq!(g.try_as(bo, take.clone()), Err(Refusal::Busy {}), "she steers it");
    g.act(OFF);
    let had = |g: &Game| g.w.players().get(bo).unwrap().bag.count(g.item("clockwork_spider"));
    g.try_as(bo, take).unwrap();
    assert_eq!((had(&g), g.w.spiders().count()), (1, 0));
    g.assert_balanced();
}

#[test]
fn its_spring_runs_down_and_it_rusts_away() {
    let (mut g, _) = two(true, |c| {
        set(c, "spider_spring_seconds", 3);
        set(c, "spider_lies_hours", 1);
    });
    g.act(ON);
    g.w.take_events();
    g.run(3 * STEPS_PER_SECOND as u32 - 1);
    assert!(spider(&g).steered);
    g.run(1);
    assert_eq!(stopped(&mut g), [(Audience::Player { player: g.me }, SpiderEnd::Spent {})]);
    assert!(spider(&g).lies());
    g.run(3600 * STEPS_PER_SECOND as u32 - 60);
    assert_eq!(g.w.spiders().count(), 1);
    g.run(120);
    assert_eq!(g.w.spiders().count(), 0);
    g.assert_balanced();
}

#[test]
fn it_obeys_no_further_than_its_range_and_nobody_who_is_struck() {
    let (mut g, eve) = two(true, |c| set(c, "spider_range_mm", 10_000));
    let a = g.pos();
    g.act(ON);
    g.w.take_events();
    assert!(!steer(&mut g, a.x, a.z + 20_000, 20));
    assert_eq!(stopped(&mut g), [(Audience::Player { player: g.me }, SpiderEnd::Far {})]);
    let far = spider(&g).pos.distance(Pos { y: spider(&g).pos.y, ..a });
    assert!((10_000..10_100).contains(&far) && !spider(&g).lies(), "{far}");
    // Nearer to it she goes on with the same one. Too far off she takes another, and has given that one up.
    let had = g.has("clockwork_spider");
    g.walk(a.x, a.z + 3000);
    g.act(ON);
    assert_eq!((g.has("clockwork_spider"), g.w.spiders().count()), (had, 1));
    g.act(OFF);
    g.walk(a.x, a.z - 8000);
    g.act(ON);
    assert_eq!((g.has("clockwork_spider"), g.w.spiders().filter(|(_, s)| s.lies()).count()), (had - 1, 1));

    // Eve comes to where her body stands.
    let at = g.pos();
    as_her(&mut g, eve, |g| g.walk(at.x, at.z - 1500));
    g.try_as(eve, PlayerCommand::Draw {}).unwrap();
    g.w.take_events();
    for step in 0..20 * STEPS_PER_SECOND {
        let wish = PlayerCommand::Fight {
            seen: g.w.step() + 1,
            yaw: if step / 90 % 2 == 0 { -70_000 } else { 70_000 },
            pitch: 30_000,
            turn: 0,
            reach: 0,
            buttons: if step % 90 < 40 { ff_combat::POWER } else { 0 },
            right: Axis::new(0),
            forward: Axis::new(0),
        };
        let _ = g.try_as(eve, wish);
        g.run(1);
        if g.w.steers(g.me).is_none() {
            break;
        }
    }
    assert_eq!(stopped(&mut g), [(Audience::Player { player: g.me }, SpiderEnd::Hurt {})]);
    assert!(!spider(&g).lies(), "it waits for her");
}
