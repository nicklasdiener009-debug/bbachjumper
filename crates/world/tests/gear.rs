//! Gear with parts fitted to it, docs/plan/GEAR.md: making it, wearing it, what it does, and that it is all saved.

mod common;

use common::*;
use ff_api::*;
use ff_combat::Tuned;
use ff_content::{Content, Stat};
use ff_world::World;

/// The sockets of a blade: origin, process, second process, shape.
const QUENCHED_NEEDLE: [u16; 4] = [0, 20, 0, 50];

fn craft(act: CraftAct) -> PlayerCommand {
    PlayerCommand::Gear { act: GearAct::Craft { act } }
}

fn make(g: &Game, good: &str, base: u32, parts: &[u16]) -> PlayerCommand {
    craft(CraftAct::Make { item: g.item(good), base, parts: parts.to_vec(), work: [85, 128, 128, 128, 128, 128] })
}

fn smithy() -> Game {
    let mut c = easy_content(true);
    c.balance.insert("fight_weapons_are_made".into(), 1);
    let mut g = Game::new(c);
    g.conjure(&["oak_log", "plank", "clay", "sand"]);
    g
}

fn tag(w: &World, player: PlayerId, n: usize) -> u16 {
    w.pieces(player)[n].works.tag
}

#[test]
fn a_fitted_blade_is_made_worn_and_saved() {
    let mut g = smithy();
    let other = g.join("Bo", 0);
    g.act(make(&g, "fine_longsword", 1, &[]));
    let (me, plain) = (g.me, g.w.fights().gear(g.me));
    let clay = g.has("clay");
    g.act(make(&g, "fine_longsword", 1, &QUENCHED_NEEDLE));
    assert_eq!(g.has("clay"), clay - 2, "the parts cost what the content says");
    assert_eq!(g.w.pieces(me).len(), 2);
    assert_ne!(tag(&g.w, me, 0), tag(&g.w, me, 1));
    assert_eq!(g.w.wears(me).iter().map(|(place, p)| (*place, p.works.parts[1])).collect::<Vec<_>>(), [(0, 20)]);
    let fitted = g.w.fights().gear(me).tuned;
    assert!(fitted != plain.tuned && fitted.get(Stat::Harm) > plain.tuned.get(Stat::Harm), "{fitted:?}");
    assert!(g.w.fights().gear(other).tuned == Tuned::default() && g.w.pieces(other).is_empty());
    g.assert_balanced();

    let mut again = loaded(&g.w, &g.w.sections()).unwrap();
    assert!(again.sections() == g.w.sections());
    assert_eq!((again.fights().gear(me), again.fights().sum(me)), (g.w.fights().gear(me), g.w.fights().sum(me)));
    g.run(300);
    (0..300).for_each(|_| again.advance());
    assert!(again.sections() == g.w.sections(), "a loaded world goes on like the one that was saved");

    // both are swords of oak: only their tags tell them apart
    let first = tag(&g.w, me, 0);
    g.act(craft(CraftAct::Wear { piece: first, on: true }));
    assert_eq!(g.w.fights().gear(me).tuned, plain.tuned);
    g.act(craft(CraftAct::Wear { piece: first, on: false }));
    assert!(g.w.wears(me).is_empty() && !g.w.fights().gear(me).fine);
}

#[test]
fn nobody_fits_what_does_not_fit_or_is_not_learned() {
    let mut g = smithy();
    let (sword, me) = (g.item("fine_longsword"), g.me);
    let mut tries = |parts: &[u16]| {
        let command = make(&g, "fine_longsword", 1, parts);
        g.attempt(command)
    };
    assert_eq!(tries(&[20]), Err(Refusal::Invalid {}), "a process is no origin");
    assert_eq!(tries(&[0, 20, 0]), Err(Refusal::Invalid {}), "there is one form of the same");
    assert_eq!(tries(&[0; 40]), Err(Refusal::Invalid {}));
    assert_eq!(tries(&[0, 0, 0, 57]), Err(Refusal::Invalid {}), "limbs of a bow");
    assert_eq!(tries(&[0, 20, 25]), Err(Refusal::NotUnlocked {}), "a second process has to be learned");
    let flaw = g.w.content().gear.components.iter().find(|c| c.socket == "flaw").unwrap().number;
    let command = make(&g, "fine_longsword", 1, &[0, 0, 0, 0, 0, 0, 0, 0, flaw]);
    assert_eq!(g.attempt(command), Err(Refusal::Invalid {}), "nobody chooses a flaw");
    let odd = craft(CraftAct::Make { item: g.item("clay"), base: 0, parts: vec![], work: [0; 6] });
    assert_eq!(g.attempt(odd), Err(Refusal::NotPossibleHere {}));
    assert!(g.w.pieces(me).is_empty());
    // three with parts are never thrown away for a fourth
    for _ in 0..3 {
        g.conjure(&["clay", "sand", "oak_log", "plank"]);
        g.act(make(&g, "fine_longsword", 1, &QUENCHED_NEEDLE));
    }
    assert_eq!(g.attempt(make(&g, "fine_longsword", 1, &QUENCHED_NEEDLE)), Err(Refusal::NoRoom {}));
    assert!(g.w.pieces(me).iter().all(|p| p.item == sword && p.works.parts[1] == 20));
}

/// A guest from another world has what was fitted to their gear, and it comes home.
#[test]
fn fitted_gear_travels_and_comes_home() {
    let mut g = smithy();
    g.act(make(&g, "fine_longsword", 1, &QUENCHED_NEEDLE));
    let (me, before, tuned) = (g.me, g.w.pieces(g.me).to_vec(), g.w.fights().gear(g.me).tuned);
    let server = |w: &mut World, command| act(w, &Command::Server { command }).unwrap();
    server(&mut g.w, ServerCommand::Depart { player: me, home: 1, host: 2 });
    let away = g.w.trips().unwrap().away(me).unwrap();
    let (trip, goods) = (away.trip, away.goods.clone());
    assert!(g.w.pieces(me).is_empty() && g.w.fights().gear(me).tuned == Tuned::default());
    let took = g.w.taken_pieces(trip).to_vec();
    assert_eq!(took[0].works, before[0].works);
    server(&mut g.w, ServerCommand::CarryPieces { trip, pieces: took });
    // long enough to have been far
    g.run(3600);
    server(&mut g.w, ServerCommand::TripEnded { trip, goods });
    // it has been far now, which a piece remembers
    let mut home = before.clone();
    home[0].works.past.used(ff_content::Habit::Travelling, 1);
    assert_eq!((g.w.pieces(me), g.w.fights().gear(me).tuned), (&home[..], tuned));
    assert!(loaded(&g.w, &g.w.sections()).unwrap().sections() == g.w.sections());
}

/// What a team has seen happen in its gear stays known to all of it.
#[test]
fn a_reaction_is_found_once_for_the_team() {
    let mut g = smithy();
    // the first that a blade can have by its parts alone
    let c: Content = (**g.w.content()).clone();
    let sockets = &c.gear.patterns.iter().find(|p| p.id == "blade").unwrap().sockets;
    let first = c.find_stage("settlement").unwrap();
    let of = |n: usize| {
        let early = |c: &ff_content::Component| c.skill.is_none() && c.stage == first;
        let all = c.gear.components.iter().filter(move |c| c.socket == sockets[n].takes && early(c));
        all.filter(|c| c.fits.is_empty() || c.fits.iter().any(|f| f == "blade")).map(|c| c.number)
    };
    let sword = g.item("fine_longsword");
    let mut found = None;
    for (a, b) in of(1).flat_map(|a| of(3).map(move |b| (a, b))) {
        let mut works = ff_content::Works::default();
        (works.parts[1], works.parts[3]) = (a, b);
        let base = ff_combat::base_names(&c, sword, 1);
        let sum = c.sum(&[ff_content::Worn { item: sword, base, works }], 0);
        if let Some((n, _)) = sum.reactions.first() {
            found = Some((a, b, *n));
            break;
        }
    }
    let (a, b, reaction) = found.expect("two parts that react");
    let costs: Vec<String> = [a, b]
        .iter()
        .flat_map(|n| c.gear.component(*n).unwrap().cost.clone())
        .map(|(item, _)| c.item(item).unwrap().id.clone())
        .collect();
    let mut finds = 0;
    for _ in 0..2 {
        g.conjure(&costs.iter().map(String::as_str).collect::<Vec<_>>());
        g.conjure(&["oak_log", "plank"]);
        g.w.take_events();
        g.act(make(&g, "fine_longsword", 1, &[0, a, 0, b]));
        let sign = |e: &Event| match e {
            Event::Gear { sign: GearSign::Craft { sign: CraftSign::Found { reaction: n } }, .. } => *n == reaction,
            _ => false,
        };
        finds += g.w.take_events().iter().filter(|e| sign(e)).count();
    }
    assert_eq!(finds, 1);
    assert!(g.w.found_reactions(TeamId(0)).contains(&reaction) && g.w.found_reactions(TeamId(1)).is_empty());
}
