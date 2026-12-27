//! The lost flock and the wild horses: fodder brings them, and whoever offers it last has them.

mod common;

use common::*;
use ff_animals::wild::{Seen, HORSE, SHEEP};
use ff_api::{Axis, Command, Event, PlayerCommand, PlayerId, Refusal};
use ff_base::Pos;
use ff_terrain::{Kind, Land, Map, Pack, Site};
use ff_world::World;
use std::sync::Arc;

/// Ada of one team and Eve of another on open grass that is all this country. A Stock Pen can stand at the middle.
fn country(id: &str) -> (Game, PlayerId) {
    let mut c = easy_content(true);
    let quiet = ["stray_most_per_player", "wolf_every_seconds", "wild_animals", "stray_first_played_minutes"];
    for number in quiet {
        assert!(c.balance.insert(number.into(), 0).is_some(), "{number}");
    }
    let place = c.regions.iter().position(|r| r.id == id).unwrap() as u8;
    let mut land = Land::made_up(4, |_, _| 0);
    land.split_countries(0, place, place);
    land.cover_with(Kind::Grass);
    let mut pack = Pack::bare(land);
    pack.regions = c.regions.iter().map(|r| r.id.clone()).collect();
    pack.site_kinds = vec!["ore".into()];
    let site = |(n, x)| Site { id: format!("s{n}"), kind: 0, region: 0, x, z: 0, radius_m: 40 };
    pack.sites = [(0, 0), (1, -100_000)].map(site).into();
    pack.starts = vec![0, 1];
    let map = Map::new(&c, pack).unwrap();
    let mut w = World::new(Arc::new(c), Arc::new(map), 1).unwrap();
    w.apply(&started(1)).unwrap();
    let all = [("Ada", 0), ("Eve", 1)].map(|(name, team)| w.apply(&join(name, team)).unwrap().unwrap());
    (Game { w, me: all[0] }, all[1])
}

fn all(g: &Game, kind: u8) -> Vec<Seen> {
    g.w.game_near(g.w.step(), &[(0, 0)], 2_000_000).into_iter().filter(|a| a.kind == kind).collect()
}

fn away(g: &Game, a: &Seen) -> u64 {
    Pos::new(a.x, 0, a.z).distance(Pos::new(g.pos().x, 0, g.pos().z))
}

/// Goes toward an animal, or a place, until this near.
fn go(g: &mut Game, crouch: bool, near: u64, to: impl Fn(&Game) -> (i32, i32)) {
    for _ in 0..60 * 400 {
        let (x, z) = to(g);
        let (dx, dz) = (x - g.pos().x, z - g.pos().z);
        let there = Pos::new(dx, 0, dz).distance(Pos::new(0, 0, 0)) <= near;
        let most = i64::from(dx.abs().max(dz.abs()).max(1));
        let part = |d: i32| Axis::new(if there { 0 } else { (i64::from(d) * 127 / most) as i8 });
        let command = if crouch {
            PlayerCommand::Creep { right: part(dx), forward: part(dz), turn: 0 }
        } else {
            PlayerCommand::Move { right: part(dx), forward: part(dz), turn: 0, jump: false, sprint: false }
        };
        g.w.apply(&Command::Player { player: g.me, command }).unwrap();
        g.w.advance();
        if there {
            return;
        }
    }
    panic!("never got there");
}

fn to_animal(g: &mut Game, crouch: bool, id: u16) {
    go(g, crouch, 2000, |g| g.w.game(id, g.w.step()).map(|a| (a.x, a.z)).unwrap());
}

#[test]
fn a_flock_follows_whoever_fed_it_last_and_gives_its_wool_at_their_pen() {
    let (mut g, eve) = country("stonevale");
    let ada = g.me;
    let flock = all(&g, SHEEP);
    assert_eq!(flock.len(), 12, "a flock for each site");
    g.conjure(&["fodder"]);
    let one = *flock.iter().min_by_key(|a| (away(&g, a), a.id)).unwrap();
    assert_eq!(g.attempt(PlayerCommand::Coax { animal: one.id }), Err(Refusal::TooFar {}));
    to_animal(&mut g, true, one.id);
    let before = g.has("fodder");
    g.w.take_events();
    g.act(PlayerCommand::Coax { animal: one.id });
    assert!(g.w.take_events().iter().any(|e| matches!(e, Event::Coaxed { by, kind: SHEEP, .. } if *by == ada)));
    assert_eq!(g.has("fodder"), before - 1);
    // On foot, upright, for 60 m: they come along, and don't run.
    let to = (g.pos().x - 60_000, g.pos().z);
    go(&mut g, false, 500, |_| to);
    g.run(60 * 12);
    let led = |g: &Game| all(g, SHEEP).into_iter().filter(|a| away(g, a) < 6000).count();
    let many = led(&g);
    assert!(many >= 4, "{many}");
    // It is all in a save.
    let mut again = loaded(&g.w, &g.w.sections()).unwrap();
    g.run(300);
    (0..300).for_each(|_| again.advance());
    assert!(again.sections() == g.w.sections());
    // Eve has fodder, too.
    let at = g.pos();
    g.me = eve;
    g.conjure(&["fodder"]);
    go(&mut g, true, 3000, |_| (at.x, at.z));
    let near = *all(&g, SHEEP).iter().min_by_key(|a| (away(&g, a), a.id)).unwrap();
    to_animal(&mut g, true, near.id);
    g.act(PlayerCommand::Coax { animal: near.id });
    let had = g.has("wool");
    // To a pen of hers, on her own site.
    go(&mut g, false, 500, |_| (-100_000, -9000));
    g.run(60 * 12);
    assert_eq!(led(&g), many);
    assert_eq!(g.has("wool"), had);
    g.conjure(&["timber_frame", "nail", "cut_stone"]);
    g.place("stock_pen", -100_000, -4000, 0);
    g.run(180);
    assert_eq!(g.has("wool"), had + 12 * many as u32);
    assert_eq!(all(&g, SHEEP).len(), 12 - many, "they are back later");
    g.assert_balanced();
}

#[test]
fn a_flock_that_is_left_behind_goes_home() {
    let (mut g, _) = country("stonevale");
    g.conjure(&["fodder"]);
    let one = *all(&g, SHEEP).iter().min_by_key(|a| (away(&g, a), a.id)).unwrap();
    to_animal(&mut g, true, one.id);
    g.act(PlayerCommand::Coax { animal: one.id });
    let ada = g.me;
    g.w.apply(&leave(ada)).unwrap();
    g.run(60 * 60);
    let home = g.w.game(one.id, g.w.step()).unwrap();
    let far = Pos::new(home.x, 0, home.z).distance(Pos::new(one.x, 0, one.z));
    assert!(far < 25_000, "{far}");
}

#[test]
fn a_wild_horse_is_for_whoever_creeps_up_with_fodder_first() {
    let (mut g, _) = country("dyers_meadow");
    let herd = all(&g, HORSE);
    assert_eq!(herd.len(), 10, "a herd for each site");
    let one = *herd.iter().min_by_key(|a| (away(&g, a), a.id)).unwrap();
    // Without fodder it runs, however softly one comes.
    go(&mut g, true, 25_000, |_| (one.x, one.z));
    let mut ran = false;
    for _ in 0..60 * 60 {
        let a = g.w.game(one.id, g.w.step()).unwrap();
        ran |= a.fleeing;
        if ran {
            break;
        }
        let part = |d: i32| Axis::new(d.signum() as i8 * 127);
        let creep = PlayerCommand::Creep { right: part(a.x - g.pos().x), forward: part(a.z - g.pos().z), turn: 0 };
        g.act(creep);
        g.w.advance();
    }
    assert!(ran);
    g.conjure(&["fodder"]);
    g.run(60 * 90);
    to_animal(&mut g, true, one.id);
    let mounts = g.w.animals().all().count();
    let had = g.has("fodder");
    g.act(PlayerCommand::Coax { animal: one.id });
    assert_eq!((g.has("fodder"), g.w.animals().all().count()), (had - 5, mounts + 1));
    let (mine, _) = g.w.animals().all().last().unwrap();
    let t = g.w.animals().traits(mine);
    let over = [t.pace, t.hardy, t.load].map(|n| n - 100);
    assert!(over.iter().filter(|n| **n > 0).count() == 1 && (5..=15).contains(&over.iter().sum::<u8>()), "{over:?}");
    assert!(g.w.animals().is_bred(mine), "giving it back brings nothing");
    assert_eq!(g.attempt(PlayerCommand::Coax { animal: one.id }), Err(Refusal::NoSuchThing {}));
    assert!(g.w.game(one.id, g.w.step()).is_none());
    g.act(PlayerCommand::Mount { entity: mine });
    assert!(loaded(&g.w, &g.w.sections()).unwrap().sections() == g.w.sections());
    g.assert_balanced();
}

#[test]
fn one_that_is_left_too_far_from_home_is_back_there_later() {
    let (mut g, _) = country("stonevale");
    g.conjure(&["fodder"]);
    let one = *all(&g, SHEEP).iter().min_by_key(|a| (away(&g, a), a.id)).unwrap();
    to_animal(&mut g, true, one.id);
    g.act(PlayerCommand::Coax { animal: one.id });
    // Away from its home, further than any way leads back.
    let to = (-one.x.signum() * 210_000, -one.z.signum() * 210_000);
    go(&mut g, false, 1000, |_| to);
    g.run(60 * 10);
    let left = g.w.game(one.id, g.w.step()).unwrap();
    assert!(away(&g, &left) < 6000, "{left:?} {:?}", g.pos());
    let ada = g.me;
    g.w.apply(&leave(ada)).unwrap();
    g.run(60);
    assert_eq!(g.w.game(one.id, g.w.step()), None);
    let mut again = loaded(&g.w, &g.w.sections()).unwrap();
    g.run(60 * 320);
    (0..60 * 320).for_each(|_| again.advance());
    assert!(again.sections() == g.w.sections());
    let home = g.w.game(one.id, g.w.step()).unwrap();
    assert!(Pos::new(home.x, 0, home.z).distance(Pos::new(one.x, 0, one.z)) < 25_000);
}
