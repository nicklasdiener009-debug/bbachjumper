//! Gear with parts fitted to it, docs/plan/GEAR.md: making it, wearing it, what it does, and that it is all saved.

mod common;

use common::*;
use ff_api::*;
use ff_combat::{Tuned, DODGE, OPEN, POWER};
use ff_content::{Act, Component, Content, Does, Gives, ItemId, Stat, When};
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

/// The place of the inlay among the sockets of blades and bows.
const INLAY: usize = 5;
const SOUTH: u16 = 32_768;
const LEFT: (i32, i32) = (-70_000, 30_000);

/// A component for the tests that does these things and nothing else.
fn test_part(c: &mut Content, number: u16, acts: &[(When, Does, u32)]) {
    let acts = acts.iter().map(|&(when, does, amount)| Act { when, does, amount, seconds: 5, rest_s: 0 }).collect();
    c.gear.components.push(Component {
        number,
        id: format!("test_{number}"),
        socket: "inlay".into(),
        fits: vec![],
        stage: c.find_stage("settlement").unwrap(),
        skill: None,
        cost: vec![],
        gives: Gives { acts, ..Gives::default() },
    });
    c.gear.components.sort_by_key(|p| p.number);
}

/// A heart for the tests that makes a spring of a piece: springy, and nothing else.
fn test_spring(c: &mut Content, number: u16) {
    test_part(c, number, &[]);
    let springy = c.gear.traits.iter().position(|t| t.id == "springy").unwrap();
    let part = c.gear.components.iter_mut().find(|p| p.number == number).unwrap();
    part.socket = "heart".into();
    part.gives.traits = vec![(springy.try_into().unwrap(), 1)];
}

/// Somebody fights: `a` of one team, `b` of another right north of them, and `cy`, a mate of `a`, a few steps aside.
struct Duel {
    g: Game,
    a: PlayerId,
    b: PlayerId,
    cy: PlayerId,
    events: Vec<Event>,
}

impl Duel {
    /// Both have a made weapon of this kind with a part that acts so. `springs`: turns that are on both weapons.
    fn new(weapon: &str, a: &[(When, Does, u32)], b: &[(When, Does, u32)], springs: u16) -> Self {
        let mut c = easy_content(true);
        c.balance.insert("fight_weapons_are_made".into(), 1);
        c.balance.insert("fight_wounds_at_home".into(), 1);
        test_part(&mut c, 1001, a);
        test_part(&mut c, 1002, b);
        if springs > 0 {
            test_spring(&mut c, 1003);
        }
        let mut g = Game::new(c);
        let first = g.me;
        let second = g.join("Bo", 1);
        let cy = g.join("Cy", 0);
        for (who, part) in [(first, 1001), (second, 1002)] {
            g.me = who;
            let base = u32::from(weapon == "fine_longsword");
            let what = ff_combat::weapon_of(g.w.content(), g.item(weapon)).unwrap();
            let c = g.w.content().clone();
            let cost = ff_combat::forge_cost(&c, what, ff_combat::Parts::from_packed(base).unwrap()).unwrap();
            let goods: Vec<&str> = cost.iter().map(|(item, _)| c.item(*item).unwrap().id.as_str()).collect();
            g.conjure(&goods);
            let mut parts = [0; INLAY + 1];
            parts[INLAY] = part;
            if springs > 0 {
                parts[INLAY - 1] = 1003;
            }
            g.act(make(&g, weapon, base, &parts));
        }
        if springs > 0 {
            for (who, name, team) in [(first, "Ada", 0), (second, "Bo", 1)] {
                give_springs(&mut g.w, who, springs);
                assert_eq!(act(&mut g.w, &join(name, team)), Ok(Some(who)));
            }
        }
        g.me = first;
        let at = g.pos();
        let mut d = Self { g, a: first, b: second, cy, events: vec![] };
        d.walk(second, at.x, at.z + 1100);
        d.walk(cy, at.x + 3000, at.z);
        d.g.w.take_events();
        d
    }

    fn walk(&mut self, player: PlayerId, x: i32, z: i32) {
        for _ in 0..36_000 {
            let at = self.g.w.players().get(player).unwrap().pos;
            let (dx, dz) = (x - at.x, z - at.z);
            let most = dx.abs().max(dz.abs());
            if most < 100 {
                self.send(player, stand());
                self.g.w.advance();
                return;
            }
            let part = |d: i32| Axis::new((i64::from(d) * 127 / i64::from(most)) as i8);
            let command =
                PlayerCommand::Move { right: part(dx), forward: part(dz), turn: 0, jump: false, sprint: most > 500 };
            self.send(player, command);
            self.g.w.advance();
        }
        panic!("stuck");
    }

    fn send(&mut self, player: PlayerId, command: PlayerCommand) {
        act(&mut self.g.w, &Command::Player { player, command }).unwrap();
    }

    fn wish(&mut self, player: PlayerId, turn: u16, buttons: u8) {
        let command = PlayerCommand::Fight {
            seen: self.g.w.step() + 1,
            yaw: LEFT.0,
            pitch: LEFT.1,
            turn,
            reach: 0,
            buttons,
            right: Axis::new(0),
            forward: Axis::new(0),
        };
        self.send(player, command);
    }

    fn run(&mut self, steps: u32) {
        for _ in 0..steps {
            self.g.w.advance();
            self.events.extend(self.g.w.take_events());
        }
    }

    fn draw(&mut self, player: PlayerId) {
        self.send(player, PlayerCommand::Draw {});
        self.events.extend(self.g.w.take_events());
    }

    /// Everybody draws, and `cy` steps aside once, which takes breath.
    fn ready(&mut self) {
        for who in [self.a, self.b, self.cy] {
            self.draw(who);
        }
        self.run(60);
        self.wish(self.cy, 0, DODGE);
        self.run(2);
        self.wish(self.cy, 0, 0);
    }

    /// `a` strikes once. Stops in the step in which `b` is wounded, and says by how much.
    fn hit(&mut self) -> u32 {
        for n in 0..200 {
            self.wish(self.a, 0, if n < 20 { POWER } else { 0 });
            self.events.clear();
            self.run(1);
            let harm = self.events.iter().find_map(|e| match e {
                Event::Struck { by, who, damage, .. } if (*by, *who) == (self.a, self.b) => Some(*damage),
                _ => None,
            });
            if let Some(harm) = harm {
                return harm;
            }
        }
        panic!("missed");
    }

    fn fighter(&self, who: PlayerId) -> ff_combat::Fighter {
        *self.g.w.fights().fighter(who).unwrap()
    }
    fn tuned(&self, who: PlayerId) -> Tuned {
        self.g.w.fights().gear(who).tuned
    }
    /// What lasts on somebody, as `(does, amount)`.
    fn under(&self, who: PlayerId) -> Vec<(u8, u32)> {
        let kit = self.g.w.fights().kit(who);
        kit.map_or(vec![], |k| k.under.iter().map(|u| (u.does, u.amount)).collect())
    }
    fn left(&self, who: PlayerId) -> u16 {
        self.g.w.wears(who).iter().find(|(place, _)| *place == 0).unwrap().1.left
    }
    fn charge(&self, who: PlayerId) -> u16 {
        self.g.w.wears(who).iter().map(|(_, p)| p.works.charge).sum()
    }
    fn acted(&self, by: PlayerId, does: Does) -> bool {
        self.events.iter().any(|e| {
            matches!(e, Event::Gear { by: who, sign: GearSign::Craft { sign: CraftSign::Acted { does: d, .. } }, .. }
                if *who == by && *d == does as u8)
        })
    }
}

/// Springs are wound by hand in another package: here the pieces come back from a trip with turns on them.
fn give_springs(w: &mut World, player: PlayerId, turns: u16) {
    let server = |w: &mut World, command: ServerCommand| {
        act(w, &Command::Server { command: command.clone() }).unwrap_or_else(|e| panic!("{command:?}: {e:?}"))
    };
    server(w, ServerCommand::Depart { player, home: 1, host: 2 });
    let away = w.trips().unwrap().away(player).unwrap();
    let (trip, goods) = (away.trip, away.goods.clone());
    let mut pieces = w.taken_pieces(trip).to_vec();
    pieces.iter_mut().for_each(|p| p.works.charge = turns);
    server(w, ServerCommand::CarryPieces { trip, pieces });
    server(w, ServerCommand::TripEnded { trip, goods });
}

/// The same fight twice, the second time without what is tried: what one hit leaves.
fn hit_with(a: &[(When, Does, u32)], springs: u16) -> (Duel, Duel, u32, u32) {
    let mut with = Duel::new("fine_longsword", a, &[], springs);
    let mut without = Duel::new("fine_longsword", &[], &[], springs);
    with.ready();
    without.ready();
    let (one, other) = (with.hit(), without.hit());
    (with, without, one, other)
}

#[test]
fn a_hit_gives_and_takes_breath() {
    let (with, without, ..) = hit_with(&[(When::Hit, Does::Breath, 30)], 0);
    assert!(with.fighter(with.a).stamina > without.fighter(without.a).stamina);
    assert!(with.acted(with.a, Does::Breath) && !without.acted(without.a, Does::Breath));
    let (with, without, ..) = hit_with(&[(When::Hit, Does::Tire, 30)], 0);
    assert!(with.fighter(with.a).stamina < without.fighter(without.a).stamina);
    let (with, without, ..) = hit_with(&[(When::Hit, Does::Drain, 40)], 0);
    assert!(with.fighter(with.b).stamina < without.fighter(without.b).stamina);
    let (with, without, ..) = hit_with(&[(When::Hit, Does::Rally, 20)], 0);
    assert!(with.fighter(with.cy).stamina > without.fighter(without.cy).stamina);
}

#[test]
fn a_hit_pushes_and_staggers() {
    let (mut with, mut without, ..) = hit_with(&[(When::Hit, Does::Push, 500)], 0);
    with.run(40);
    without.run(40);
    let at = |d: &Duel| d.g.w.players().get(d.b).unwrap().pos;
    assert!(at(&with).z > at(&without).z + 200, "{:?} {:?}", at(&with), at(&without));
    let (with, without, ..) = hit_with(&[(When::Hit, Does::Stagger, 40)], 0);
    assert_eq!(with.fighter(with.b).phase, OPEN);
    assert_ne!(without.fighter(without.b).phase, OPEN);
}

#[test]
fn a_fire_burns_on_and_goes_out_also_after_loading() {
    let (mut with, mut without, ..) = hit_with(&[(When::Hit, Does::Burn, 100)], 0);
    assert_eq!(with.under(with.b)[0].0, Does::Burn as u8);
    let mut again = loaded(&with.g.w, &with.g.w.sections()).unwrap();
    assert!(again.sections() == with.g.w.sections());
    with.run(330);
    without.run(330);
    (0..330).for_each(|_| again.advance());
    assert!(again.sections() == with.g.w.sections(), "it burns the same after loading");
    let life = |d: &Duel| d.fighter(d.b).life;
    assert!(life(&with) < life(&without));
    assert!(with.under(with.b).is_empty());
}

#[test]
fn a_hit_chills_and_the_chill_passes() {
    let (mut with, without, ..) = hit_with(&[(When::Hit, Does::Chill, 40)], 0);
    assert_eq!(with.under(with.b), [(Does::Chill as u8, 40)]);
    assert_eq!(with.tuned(with.b).get(Stat::Step), without.tuned(without.b).get(Stat::Step) - 40);
    let mut again = loaded(&with.g.w, &with.g.w.sections()).unwrap();
    assert_eq!(again.fights().gear(with.b).tuned, with.tuned(with.b));
    again.advance();
    with.run(330);
    assert_eq!(with.tuned(with.b).get(Stat::Step), without.tuned(without.b).get(Stat::Step));
}

#[test]
fn drawing_brings_haste_an_edge_and_a_guard() {
    let mut d = Duel::new("fine_longsword", &[(When::Draw, Does::Haste, 30)], &[(When::Draw, Does::Guard, 50)], 0);
    // the same acts at a moment that doesn't come: what acts are worth counts against what else gear may give
    let same = (&[(When::Block, Does::Haste, 30)], &[(When::Block, Does::Guard, 50)]);
    let mut plain = Duel::new("fine_longsword", same.0, same.1, 0);
    d.ready();
    plain.ready();
    assert_eq!(d.tuned(d.a).get(Stat::Step), plain.tuned(plain.a).get(Stat::Step) + 30);
    assert!(d.hit() < plain.hit(), "a guard takes from the blow");
    d.run(330);
    plain.run(330);
    assert!(d.under(d.a).is_empty() && d.under(d.b).is_empty());
    assert_eq!((d.tuned(d.a), d.tuned(d.b)), (plain.tuned(plain.a), plain.tuned(plain.b)));

    let mut d = Duel::new("fine_longsword", &[(When::Draw, Does::Edge, 30)], &[], 0);
    let mut plain = Duel::new("fine_longsword", &[(When::Block, Does::Edge, 30)], &[], 0);
    d.ready();
    plain.ready();
    assert!(d.hit() > plain.hit(), "an edge gives to the blow");
    assert!(d.under(d.a).is_empty(), "and is gone with it");
    assert_eq!(d.tuned(d.a), plain.tuned(plain.a));
}

#[test]
fn a_mark_is_told_to_the_team_and_hush_and_light_stay_on_the_wearer() {
    let (mut with, ..) = hit_with(&[(When::Hit, Does::Mark, 1)], 0);
    with.events.clear();
    with.run(330);
    let seen = with.events.iter().filter(|e| matches!(e, Event::Gear { by, .. } if *by == with.b)).count();
    assert_eq!(seen, 5, "once a second for five seconds");
    let (with, ..) = hit_with(&[(When::Hit, Does::Hush, 40)], 0);
    assert_eq!((with.g.w.hush_pct(with.a), with.g.w.hush_pct(with.b)), (40, 0));
    let (with, ..) = hit_with(&[(When::Hit, Does::Light, 8)], 0);
    assert_eq!(with.under(with.a), [(Does::Light as u8, 8)]);
}

#[test]
fn a_hit_turns_springs_and_tears_plates_and_mends_the_blade() {
    let (with, ..) = hit_with(&[(When::Hit, Does::Wind, 3)], 5);
    assert_eq!((with.charge(with.a), with.charge(with.b)), (8, 5));
    let (with, ..) = hit_with(&[(When::Hit, Does::Unwind, 3)], 5);
    assert_eq!((with.charge(with.a), with.charge(with.b)), (5, 2));

    let fray = [(When::Draw, Does::Fray, 10)];
    let (worn, ..) = hit_with(&fray, 0);
    let (mended, ..) = hit_with(&[fray[0], (When::Hit, Does::Mend, 2)], 0);
    assert_eq!(mended.left(mended.a), worn.left(worn.a) + 2);

    let mut d = Duel::new("fine_longsword", &[(When::Hit, Does::Shed, 2)], &[], 0);
    d.g.me = d.b;
    d.g.conjure(&["plate_breast"]);
    d.send(d.b, PlayerCommand::Equip { gear: [ff_combat::FISTS, 0, 3, 0].into() });
    d.ready();
    d.hit();
    let coat = d.g.w.wears(d.b).into_iter().find(|(place, _)| *place == 2).unwrap().1.works.lost;
    assert_eq!(coat, 0b11);
    let fallen =
        d.events.iter().filter(|e| matches!(e, Event::Gear { sign: GearSign::Keep { .. }, by, .. } if *by == d.b));
    assert_eq!(fallen.count(), 2);
    assert!(loaded(&d.g.w, &d.g.w.sections()).unwrap().sections() == d.g.w.sections());
}

#[test]
fn stepping_aside_and_shooting_are_moments() {
    let mut d = Duel::new("fine_longsword", &[(When::Dodge, Does::Hush, 30)], &[], 0);
    d.draw(d.a);
    d.draw(d.b);
    d.run(60);
    assert_eq!(d.g.w.hush_pct(d.a), 0);
    d.wish(d.a, 0, DODGE);
    d.run(2);
    assert_eq!((d.g.w.hush_pct(d.a), d.g.w.hush_pct(d.b)), (30, 0));

    let mut d = Duel::new("fine_bow", &[(When::Shoot, Does::Hush, 30)], &[], 0);
    d.g.conjure(&["arrow"]);
    d.draw(d.a);
    d.run(150);
    for n in 0..150 {
        d.wish(d.a, SOUTH, if n < 100 { POWER } else { 0 });
        d.run(1);
    }
    assert!(d.events.iter().any(|e| matches!(e, Event::Loosed { .. })));
    assert_eq!(d.g.w.hush_pct(d.a), 30);
}

const PERFECT: [u8; 6] = [85, 128, 128, 128, 128, 128];

fn made(g: &mut Game, work: [u8; 6], parts: &[u16]) -> u16 {
    for good in ["oak_log", "plank", "clay", "sand"] {
        if g.has(good) < 20 {
            g.conjure(&[good]);
        }
    }
    let item = g.item("fine_longsword");
    g.w.take_events();
    g.act(craft(CraftAct::Make { item, base: 1, parts: parts.to_vec(), work }));
    g.w.take_events()
        .iter()
        .find_map(|e| match e {
            Event::Gear { sign: GearSign::Craft { sign: CraftSign::Made { flaw, .. } }, .. } => Some(*flaw),
            _ => None,
        })
        .unwrap()
}

/// Good work leaves no flaw, bad work nearly always one, and which follows from what went wrong.
#[test]
fn a_flaw_follows_from_the_work_and_is_saved() {
    let mut g = smithy();
    assert_eq!(made(&mut g, PERFECT, &[]), 0);
    let name = |g: &Game, n: u16| g.w.content().gear.component(n).map(|c| c.id.clone()).unwrap_or_default();
    for (work, flaw) in [
        ([150, 128, 128, 128, 128, 128], "burnt_edge"),
        ([55, 128, 128, 128, 128, 128], "cold_shut"),
        ([85, 100, 160, 100, 160, 100], "warp"),
    ] {
        let mut got = std::collections::BTreeSet::new();
        for _ in 0..60 {
            let me = g.me;
            let n = made(&mut g, work, &[]);
            g.run(1);
            got.insert(name(&g, n));
            let tag = tag(&g.w, me, g.w.pieces(me).len() - 1);
            g.act(craft(CraftAct::Wear { piece: tag, on: false }));
        }
        got.remove("");
        assert_eq!(got.into_iter().collect::<Vec<_>>(), [flaw], "{work:?}");
    }
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert!(again.sections() == g.w.sections());
    assert_eq!(again.pieces(g.me), g.w.pieces(g.me));
    assert!(g.w.pieces(g.me).iter().any(|p| p.works.parts[6] > 0));
}

/// The tinkerer changes a part of a finished sword, pays once, and reads what it lacks. Their mate can do neither.
#[test]
fn a_part_is_swapped_and_the_grain_is_read() {
    let mut c = easy_content(true);
    c.balance.insert("fight_weapons_are_made".into(), 1);
    skilled(&mut c);
    let mut g = Game::new(c);
    let bo = g.join("Bo", 0);
    let me = g.me;
    made(&mut g, PERFECT, &QUENCHED_NEEDLE);
    let sword = tag(&g.w, me, 0);
    let swap = |piece, socket, part| craft(CraftAct::Swap { piece, socket, part });
    assert_eq!(g.attempt(swap(sword, 3, 0)), Err(Refusal::NotUnlocked {}));
    assert!(g.w.lacking(me, sword).is_empty());
    learns(&mut g.w, me, &["read_the_grain", "second_nature", "good_mistake"]);
    assert!(!g.w.lacking(me, sword).is_empty());
    assert!(g.w.lacking(bo, sword).is_empty());
    assert_eq!(g.try_as(bo, swap(sword, 3, 0)), Err(Refusal::NotUnlocked {}));

    assert_eq!(g.attempt(swap(sword, 1, 20)), Err(Refusal::Invalid {}), "it has that already");
    assert_eq!(g.attempt(swap(sword, 3, 20)), Err(Refusal::Invalid {}), "a process is no shape");
    assert_eq!(g.attempt(swap(sword, 40, 50)), Err(Refusal::Invalid {}));
    g.act(swap(sword, 3, 0));
    assert_eq!(g.w.pieces(me)[0].works.parts[3], 0);
    g.conjure(&["clay", "sand"]);
    let cost = g.w.content().gear.component(50).unwrap().cost.clone();
    let item = |g: &Game, n: ItemId| g.w.content().item(n).unwrap().id.clone();
    let before: Vec<u32> = cost.iter().map(|(i, _)| g.has(&item(&g, *i))).collect();
    g.act(swap(sword, 3, 50));
    for ((i, n), had) in cost.iter().zip(before) {
        assert_eq!(g.has(&item(&g, *i)), had - n, "paid once");
    }
    assert_eq!((g.w.pieces(me)[0].works.parts[3], tag(&g.w, me, 0)), (50, sword));
    g.assert_balanced();

    // a good mistake is chosen, and is there however well the work was done
    let flaw = g.w.content().gear.component_named("warp").unwrap().number;
    assert_eq!(made(&mut g, PERFECT, &[0, 0, 0, 0, 0, 0, 0, 0, flaw]), flaw);
    assert_eq!(g.attempt(swap(tag(&g.w, me, 1), 8, 0)), Err(Refusal::Invalid {}), "a flaw is not taken out");
    assert!(loaded(&g.w, &g.w.sections()).unwrap().sections() == g.w.sections());
}
