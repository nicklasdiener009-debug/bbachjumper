//! Raising machines and walls by hand, and the crane that copies them.

mod common;

use common::*;
use ff_api::*;

fn by_hand() -> Game {
    let mut c = easy_content(true);
    c.balance.insert("raise_by_hand".into(), 1);
    c.balance.insert("tools_needed".into(), 0);
    let mut g = Game::new(c);
    signs(&mut g);
    g
}

fn signs(g: &mut Game) -> Vec<RaiseSign> {
    let raised = |e| match e {
        Event::Raised { sign, .. } => Some(sign),
        _ => None,
    };
    g.w.take_events().into_iter().filter_map(raised).collect()
}

/// The outline of a machine or structure 4 m east.
fn set_out(g: &mut Game, id: &str, x: i32) -> EntityId {
    let at = g.pos();
    let kind = kind(g.w.content(), id);
    let pos = floor(&g.w, size(g.w.content(), &kind).unwrap(), at.x + x, at.z, 0);
    g.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) });
    *g.w.outlines().keys().next_back().expect("an outline")
}

fn again(g: &mut Game) {
    g.w = loaded(&g.w, &g.w.sections()).unwrap();
}

#[test]
fn a_machine_is_raised_by_two_with_goods_and_blows() {
    let mut g = by_hand();
    let ada = g.me;
    let bob = g.join("Bob", 0);
    let eve = g.join("Eve", 1);
    signs(&mut g);
    // Without anything in the bag there is an outline, and nothing is built.
    let bench = set_out(&mut g, "shaping_bench", 4000);
    assert_eq!(signs(&mut g), [RaiseSign::SetOut {}]);
    assert!(g.w.building().get(bench).is_none());
    let raise = PlayerCommand::Raise { outline: bench };
    assert_eq!(g.attempt(raise.clone()), Err(Refusal::NotEnoughItems {}));
    assert_eq!(g.try_as(eve, raise.clone()), Err(Refusal::NotYours {}));

    g.conjure(&["plank"]);
    g.act(raise.clone());
    let plank = g.item("plank");
    assert_eq!(signs(&mut g), [RaiseSign::Fitted { item: plank, amount: 15 }]);
    again(&mut g);
    // The friend brings what Ada lacks.
    assert_eq!(g.attempt(raise.clone()), Err(Refusal::NotEnoughItems {}));
    g.me = bob;
    g.conjure(&["iron_bar"]);
    g.act(raise.clone());
    g.act(raise.clone());
    g.me = ada;
    g.act(raise.clone());
    assert_eq!(signs(&mut g), [RaiseSign::Hammered { left: 1 }]);
    again(&mut g);
    g.assert_balanced();
    g.act(raise.clone());
    assert!(signs(&mut g).contains(&RaiseSign::Stands {}));
    assert!(g.w.building().get(bench).is_some() && g.w.outlines().is_empty());
    assert!(machine_of(&g.w, bench).is_some());
    assert_eq!(g.attempt(raise), Err(Refusal::NoSuchThing {}));
    again(&mut g);
    g.assert_balanced();
    // Its whole price comes back, as for any other.
    g.act(PlayerCommand::Remove { entity: bench });
    g.assert_balanced();
}

#[test]
fn an_outline_gives_back_what_is_in_it() {
    let mut g = by_hand();
    let bench = set_out(&mut g, "shaping_bench", 4000);
    let at = g.pos();
    let same = PlayerCommand::Place {
        kind: kind(g.w.content(), "chest"),
        pos: g.w.outlines()[&bench].pos,
        turn: QuarterTurn::new(0),
    };
    assert_eq!(g.attempt(same), Err(Refusal::Blocked {}));
    g.conjure(&["plank"]);
    let had = g.has("plank");
    g.act(PlayerCommand::Raise { outline: bench });
    assert!(g.has("plank") < had);
    g.act(PlayerCommand::RemoveMany { entities: Marked::new(&[bench]).unwrap() });
    assert_eq!(g.has("plank"), had);
    assert!(g.w.outlines().is_empty());
    g.assert_balanced();
    // Something else was built there meanwhile, or somebody stands there: the last blow doesn't fall.
    let bench = set_out(&mut g, "shaping_bench", 4000);
    g.conjure(&["iron_bar"]);
    let raise = PlayerCommand::Raise { outline: bench };
    (0..4).for_each(|_| g.act(raise.clone()));
    g.walk(at.x + 4000, at.z);
    assert!(g.attempt(raise.clone()).is_err());
    g.walk(at.x, at.z);
    g.act(raise);
    assert!(g.w.building().get(bench).is_some());
    g.assert_balanced();
}

#[test]
fn a_crane_copies_what_stands() {
    let mut g = by_hand();
    g.conjure(&["plank", "plank", "peg", "peg", "oak_log", "nail"]);
    let built = |g: &Game| g.w.building().all().count();
    // Things that are no machine and no part of a house stand at once.
    g.place("raising_crane", g.pos().x, g.pos().z + 6000, 0);
    assert_eq!(built(&g), 1);
    // The first of its kind is raised by hand, also near a crane.
    let first = set_out(&mut g, "chest", 4000);
    for _ in 0..5 {
        g.act(PlayerCommand::Raise { outline: first });
    }
    assert_eq!(built(&g), 2);
    g.place("chest", g.pos().x - 4000, g.pos().z, 0);
    assert_eq!((built(&g), g.w.outlines().len()), (3, 0));
    // Out of its reach by hand again, and near it too when the goods are missing.
    let at = g.pos();
    g.walk(at.x, at.z - 75_000);
    set_out(&mut g, "chest", 4000);
    g.walk(at.x, at.z);
    while g.has("peg") > 0 {
        let (item, amount) = (g.item("peg"), g.has("peg").min(10));
        g.act(PlayerCommand::Put { entity: first, item, amount });
    }
    set_out(&mut g, "chest", -8000);
    assert_eq!((built(&g), g.w.outlines().len()), (3, 2));
    g.assert_balanced();
}

#[test]
fn walls_and_floors_go_up_with_one_blow() {
    let mut g = by_hand();
    g.conjure(&["plank", "peg", "timber_beam", "iron_strap", "nail", "rope"]);
    let floor = set_out(&mut g, "plank_floor", 4000);
    let price = g.w.content().structures.iter().find(|s| s.id == "plank_floor").unwrap().build_cost.len();
    (0..=price).for_each(|_| g.act(PlayerCommand::Raise { outline: floor }));
    assert!(g.w.building().get(floor).is_some());
    g.assert_balanced();
}

/// As with walls that stand: at a corner each reaches half its thickness into the other.
#[test]
fn walls_that_meet_at_a_corner_are_set_out_together() {
    let mut g = by_hand();
    let (at, wall) = (g.pos(), kind(g.w.content(), "timber_wall"));
    let long = size(g.w.content(), &wall).unwrap().x;
    let mut set = |x: i32, z: i32, turn: u8| {
        let pos = floor(&g.w, size(g.w.content(), &wall).unwrap(), at.x + x, at.z + z, turn);
        let pos = ff_base::Pos { y: at.y, ..pos };
        g.attempt(PlayerCommand::Place { kind: wall.clone(), pos, turn: QuarterTurn::new(turn) })
    };
    assert_eq!(set(4000, 4000, 0), Ok(()));
    assert_eq!(set(4000 + long / 2, 4000 + long / 2, 1), Ok(()));
    assert_eq!(set(4000, 4000, 0), Err(Refusal::Blocked {}));
}

/// A heavy machine 7 m east with all its goods in it.
fn heavy(ready: impl FnOnce(&mut Game)) -> (Game, EntityId) {
    let mut g = by_hand();
    ready(&mut g);
    let kind = kind(g.w.content(), "joiner_bench");
    let BuildKind::Machine { id } = kind else { panic!() };
    let cost = g.w.content().machine(id).unwrap().build_cost.clone();
    let bench = set_out(&mut g, "joiner_bench", 7000);
    for (item, _) in &cost {
        let name = g.w.content().item(*item).unwrap().id.clone();
        g.conjure(&[&name]);
        while g.w.outlines()[&bench].fitted.get(item) != cost.iter().find(|c| c.0 == *item).map(|c| &c.1) {
            g.act(PlayerCommand::Raise { outline: bench });
        }
    }
    signs(&mut g);
    (g, bench)
}

/// How often `who` in turn have to heave until it stands, and what helped at the first time.
fn heaves(g: &mut Game, bench: EntityId, who: &[PlayerId]) -> (usize, Help) {
    let mut first = None;
    for n in 0..100 {
        if g.w.building().get(bench).is_some() {
            g.assert_balanced();
            return (n, first.unwrap());
        }
        g.try_as(who[n % who.len()], PlayerCommand::Raise { outline: bench }).unwrap();
        for sign in signs(g) {
            if let RaiseSign::Heaved { help, .. } = sign {
                first = first.or(Some(help));
            }
        }
        again(g);
    }
    panic!("it never stands");
}

#[test]
fn a_heavy_machine_is_raised_alone_and_faster_with_help() {
    let (mut g, bench) = heavy(|_| {});
    let ada = g.me;
    assert_eq!(heaves(&mut g, bench, &[ada]), (12, Help::Nobody {}));

    // A horse beside it pulls, and a hand cart does as much.
    for id in ["riding_horse", "cargo_rope"] {
        let (mut g, bench) = heavy(|g| {
            let c = g.w.content().clone();
            let cost = &c.transport(c.find_transport(id).unwrap()).unwrap().build_cost;
            let names: Vec<_> = cost.iter().map(|(i, _)| c.item(*i).unwrap().id.clone()).collect();
            names.iter().for_each(|n| g.conjure(&[n]));
            let (pos, kind) = (g.pos(), kind(&c, id));
            let pos = ff_base::Pos { z: pos.z + 2000, ..pos };
            g.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) });
        });
        assert_eq!(heaves(&mut g, bench, &[ada]), (6, Help::Beast {}), "{id}");
    }

    // Two together: each heaves less than a sixth of what one alone does.
    let (mut g, bench) = heavy(|_| {});
    let bob = g.join("Bob", 0);
    assert_eq!(heaves(&mut g, bench, &[ada, bob]), (3, Help::Mate {}));

    // A stranger beside it is no help, and a mate far off neither.
    let (mut g, bench) = heavy(|_| {});
    g.join("Eve", 1);
    let bob = g.join("Bob", 0);
    (g.me, _) = (bob, g.me);
    let at = g.pos();
    g.walk(at.x - 12_000, at.z);
    g.me = ada;
    assert_eq!(heaves(&mut g, bench, &[ada]), (12, Help::Nobody {}));
}

#[test]
fn a_crane_lifts_with_its_counterweight_and_better_with_two() {
    let crane = |g: &mut Game| {
        g.conjure(&["oak_log", "plank", "nail"]);
        let at = g.pos();
        g.place("raising_crane", at.x - 9000, at.z, 0);
    };
    let (mut g, bench) = heavy(crane);
    let ada = g.me;
    assert_eq!(heaves(&mut g, bench, &[ada]), (4, Help::Crane {}));

    // The other one works the crane, out of reach of the machine.
    let (mut g, bench) = heavy(crane);
    let bob = g.join("Bob", 0);
    g.me = bob;
    let at = g.pos();
    g.walk(at.x - 6000, at.z);
    assert_eq!(g.attempt(PlayerCommand::Raise { outline: bench }), Err(Refusal::TooFar {}));
    g.me = ada;
    assert_eq!(heaves(&mut g, bench, &[ada]), (2, Help::CraneAndMate {}));
}
