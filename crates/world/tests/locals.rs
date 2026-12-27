//! What lives in one country only: geese that give away whoever comes, goats that run uphill, stags that charge in autumn.

mod common;

use common::*;
use ff_animals::wild::{Seen, GOAT, GOOSE, LOCALS, STAG};
use ff_api::{Axis, Command, Event, PlayerCommand, PlayerId, BEASTS};
use ff_base::Pos;
use ff_terrain::{Kind, Land, Map, Pack, Site};
use ff_world::World;
use std::sync::Arc;

/// Ada and Bob of one team on land of this shape that is all one country, covered with this. `minute` of the first day.
fn country(id: &str, cover: Kind, more: &[(&str, i64)], height_cm: impl Fn(i32, i32) -> i32) -> (Game, PlayerId) {
    let mut c = easy_content(true);
    let quiet = [
        ("stray_most_per_player", 0),
        ("wolf_every_seconds", 0),
        ("wild_animals", 0),
        ("boar_charge_mm", 0),
        ("stray_first_played_minutes", 0),
    ];
    for (number, value) in quiet.iter().chain(more) {
        assert!(c.balance.insert((*number).into(), *value).is_some(), "{number} is not in the balance files");
    }
    let place = c.regions.iter().position(|r| r.id == id).unwrap() as u8;
    let mut land = Land::made_up(4, height_cm);
    land.split_countries(0, place, place);
    land.cover_with(cover);
    let mut pack = Pack::bare(land);
    pack.regions = c.regions.iter().map(|r| r.id.clone()).collect();
    pack.site_kinds = vec!["ore".into()];
    pack.sites = vec![Site { id: "s".into(), kind: 0, region: 0, x: 0, z: 0, radius_m: 40 }];
    pack.starts = vec![0];
    let map = Map::new(&c, pack).unwrap();
    let mut w = World::new(Arc::new(c), Arc::new(map), 1).unwrap();
    w.apply(&started(1)).unwrap();
    let all = [("Ada", 0), ("Bob", 0)].map(|(name, team)| w.apply(&join(name, team)).unwrap().unwrap());
    (Game { w, me: all[0] }, all[1])
}

fn all(g: &Game, kind: u8) -> Vec<Seen> {
    g.w.game_near(g.w.step(), &[(0, 0)], 2_000_000).into_iter().filter(|a| a.kind == kind).collect()
}

fn flat(a: &Seen, x: i32, z: i32) -> u64 {
    Pos::new(a.x, 0, a.z).distance(Pos::new(x, 0, z))
}

fn noticed(g: &mut Game, kind: u8) -> Vec<PlayerId> {
    let by = PlayerId(BEASTS + u32::from(kind));
    let told = g.w.take_events().into_iter();
    told.filter_map(|e| match e {
        Event::Noticed { by: b, who, .. } if b == by => Some(who),
        _ => None,
    })
    .collect()
}

/// Ada runs there. Gives who was told of by animals of this kind on the way, and whether this one ever ran.
fn come(g: &mut Game, x: i32, z: i32, one: &Seen) -> (Vec<PlayerId>, bool) {
    let (mut told, mut ran) = (vec![], false);
    for _ in 0..60 * 200 {
        let (dx, dz) = (x - g.pos().x, z - g.pos().z);
        let most = dx.abs().max(dz.abs());
        let part = |d: i32| Axis::new((i64::from(d) * 127 / i64::from(most.max(1))) as i8);
        let go = PlayerCommand::Move { right: part(dx), forward: part(dz), turn: 0, jump: false, sprint: true };
        let command = if most < 200 { stand() } else { go };
        g.w.apply(&Command::Player { player: g.me, command }).unwrap();
        g.w.advance();
        told.extend(noticed(g, one.kind));
        ran |= g.w.game(one.id, g.w.step()).unwrap().fleeing;
        if most < 200 {
            return (told, ran);
        }
    }
    panic!("never there: {:?}", g.pos());
}

#[test]
fn geese_rise_calling_and_name_nobody() {
    let (mut g, _) = country("tar_marsh", Kind::Marsh, &[], |_, _| 0);
    let geese = all(&g, GOOSE);
    assert_eq!(geese.len(), 7);
    assert!(geese.iter().all(|a| a.id >= LOCALS && a.up == 0));
    let first = geese[0];
    let (told, _) = come(&mut g, first.x - 25_000, first.z, &first);
    assert!(!told.is_empty() && told.len() < 7, "one call for all that rise together: {told:?}");
    assert!(told.iter().all(|who| *who == PlayerId(0)), "it says of nobody who it was");
    g.run(150);
    let up = all(&g, GOOSE);
    assert!(up.iter().any(|a| a.fleeing && a.up > 3000), "{up:?}");
    // The whole flock goes, though the first may be down again far away.
    let gone = geese.iter().filter(|was| up.iter().any(|a| a.id == was.id && flat(a, was.x, was.z) > 60_000));
    assert!(gone.count() >= 5, "{up:?}");
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert!(again.sections() == g.w.sections());
    // They come down again, and in the end they walk home.
    let calm = |g: &Game| all(g, GOOSE).iter().all(|a| a.up == 0 && !a.fleeing);
    assert!((0..60).any(|_| {
        g.run(60);
        calm(&g)
    }));
}

#[test]
fn goats_live_on_the_slope_and_run_up_it() {
    let (mut g, _) = country("iron_hills", Kind::Grass, &[], |x, _| (x + 520_000) / 25);
    let goats = all(&g, GOAT);
    assert_eq!(goats.len(), 5);
    let first = goats[0];
    // From above: others would run down.
    g.walk(first.x, first.z + 14_000);
    g.run(200);
    let now = g.w.game(first.id, g.w.step()).unwrap();
    assert!(now.x > first.x + 10_000, "{first:?} {now:?}");
}

/// The first half light of every world, in minutes, and seasons that make it autumn or not.
fn half_light() -> (i64, i64) {
    let first = (1..200).find(|m| (1..1000).contains(&ff_weather::night(m * 1200)));
    let minute = first.unwrap() as i64;
    (minute, minute / 2)
}

#[test]
fn a_stag_guards_his_ground_in_autumn_at_dusk() {
    let (minute, season) = half_light();
    let (mut g, bob) = country("greatwood", Kind::Forest, &[("season_minutes", season)], |_, _| 0);
    g.run(minute as u32 * 3600 + 600);
    assert!(all(&g, STAG).len() == 1 && g.w.beasts().is_empty());
    let stag = all(&g, STAG)[0];
    let (told, ran) = come(&mut g, stag.x - 18_000, stag.z, &stag);
    assert_eq!((told, ran), (vec![g.me], false), "he roars at the one who came, not at {bob:?}");
    let roared = g.w.step();
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert!(again.sections() == g.w.sections());
    while g.w.fights().hurt(g.me).is_none() {
        g.run(1);
        assert!(g.w.step() < roared + 60 * 9, "he never comes: {:?}", g.w.beasts());
    }
    assert!(g.w.step() >= roared + 120, "no time to step back");
    // One charge, then he goes his way.
    g.run(120);
    assert!(g.w.beasts().get(stag.id).is_none());
}

#[test]
fn in_other_seasons_a_stag_runs_from_people() {
    let (minute, _) = half_light();
    let (mut g, _) = country("greatwood", Kind::Forest, &[("season_minutes", 600)], |_, _| 0);
    g.run(minute as u32 * 3600 + 600);
    let stag = all(&g, STAG)[0];
    let (told, ran) = come(&mut g, stag.x - 10_000, stag.z, &stag);
    assert!(told.is_empty() && ran);
}

/// FF_MAP=.../w.ffmap cargo test --release -p ff-world --test locals -- --ignored
#[test]
#[ignore = "needs the real map"]
fn every_country_of_the_real_map_has_its_own() {
    let file = std::env::var("FF_MAP").expect("FF_MAP names the map pack");
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(file);
    let content = Arc::new(real_content());
    let map = Map::from_pack(&content, &std::fs::read(file).unwrap()).unwrap();
    let w = World::new(content, Arc::new(map), 7).unwrap();
    let there = w.game_near(w.step(), &[(0, 0)], 20_000_000);
    let many = |kind| there.iter().filter(|a| a.kind == kind).count();
    println!("{} geese, {} goats, {} stags of {}", many(GOOSE), many(GOAT), many(STAG), there.len());
    assert!(many(GOOSE) >= 14 && many(GOAT) >= 10 && many(STAG) >= 2);
}
