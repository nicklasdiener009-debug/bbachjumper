//! Setting up machines and walls at once or from an outline, and the crane that lifts the heavy ones.

mod common;

use common::*;
use ff_api::*;

fn by_hand() -> Game {
    let mut c = easy_content(true);
    c.balance.insert("raise_by_hand".into(), 1);
    c.balance.insert("tools_needed".into(), 0);
    // So that a cheap machine is a heavy one here.
    c.balance.insert("raise_heavy_m3".into(), 500);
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
fn a_machine_is_raised_by_two_who_bring_its_goods() {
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
    // With the last goods it stands.
    assert!(signs(&mut g).contains(&RaiseSign::Stands {}));
    g.me = ada;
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
    // Somebody stands there: the goods stay in it, and the next press sets it up or says why not.
    let bench = set_out_unpaid(&mut g);
    g.walk(at.x + 4000, at.z);
    let raise = PlayerCommand::Raise { outline: bench };
    g.act(raise.clone());
    assert!(g.w.building().get(bench).is_none());
    assert!(g.attempt(raise.clone()).is_err());
    again(&mut g);
    g.walk(at.x, at.z);
    g.act(raise);
    assert!(g.w.building().get(bench).is_some());
    g.assert_balanced();
}

/// An outline of a shaping bench, and then everything for it in the bag.
fn set_out_unpaid(g: &mut Game) -> EntityId {
    let bench = set_out(g, "shaping_bench", 4000);
    g.conjure(&["plank", "iron_bar"]);
    bench
}

#[test]
fn what_is_paid_stands_at_once() {
    let mut g = by_hand();
    g.conjure(&["plank", "peg", "iron_bar"]);
    signs(&mut g);
    let built = |g: &Game| g.w.building().all().count();
    g.place("shaping_bench", g.pos().x + 4000, g.pos().z, 0);
    g.place("chest", g.pos().x - 4000, g.pos().z, 0);
    assert_eq!((built(&g), g.w.outlines().len()), (2, 0));
    g.assert_balanced();
}

#[test]
fn a_crane_lifts_the_heavy_ones_at_once() {
    let (mut g, first) = heavy(|_| {});
    // Paid, and still an outline: nobody lifts that alone in one go.
    assert!(g.w.building().get(first).is_none());
    g.act(PlayerCommand::Remove { entity: first });
    g.conjure(&["oak_log", "plank", "nail"]);
    let at = g.pos();
    g.place("raising_crane", at.x - 9000, at.z, 0);
    let before = g.w.building().all().count();
    g.place("joiner_bench", at.x + 7000, at.z, 0);
    assert_eq!((g.w.building().all().count(), g.w.outlines().len()), (before + 1, 0));
    g.assert_balanced();
}

#[test]
fn walls_and_floors_go_up_with_one_press() {
    let mut g = by_hand();
    let floor = set_out(&mut g, "plank_floor", 4000);
    g.conjure(&["plank", "peg", "timber_beam", "iron_strap", "nail", "rope"]);
    g.act(PlayerCommand::Raise { outline: floor });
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
fn a_crane_lifts_at_once() {
    let crane = |g: &mut Game| {
        g.conjure(&["oak_log", "plank", "nail"]);
        let at = g.pos();
        let kind = kind(g.w.content(), "raising_crane");
        let pos = floor(&g.w, size(g.w.content(), &kind).unwrap(), at.x - 9000, at.z, 0);
        g.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) });
    };
    // What waited whole for hands hangs on it with the next press.
    let (mut g, bench) = heavy(|_| {});
    crane(&mut g);
    g.act(PlayerCommand::Raise { outline: bench });
    assert!(g.w.building().get(bench).is_some());
    g.assert_balanced();

    // And with the last goods where it stands already.
    let mut g = by_hand();
    let bench = set_out(&mut g, "joiner_bench", 7000);
    crane(&mut g);
    let BuildKind::Machine { id } = kind(g.w.content(), "joiner_bench") else { panic!() };
    let cost = g.w.content().machine(id).unwrap().build_cost.clone();
    for (item, _) in &cost {
        let name = g.w.content().item(*item).unwrap().id.clone();
        g.conjure(&[&name]);
        assert!(g.w.building().get(bench).is_none());
        while g.w.outlines().get(&bench).is_some_and(|o| !o.fitted.contains_key(item)) {
            g.act(PlayerCommand::Raise { outline: bench });
        }
    }
    assert!(g.w.building().get(bench).is_some());
    g.assert_balanced();
}
