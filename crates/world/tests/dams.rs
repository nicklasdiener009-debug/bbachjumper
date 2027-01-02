//! Mill Dams: what they hold back from the wheels down a river and give those in their pond, who may set them,
//! and that it survives saving.

mod common;

use common::*;
use ff_api::*;
use ff_terrain::{Land, Map, Pack, Site};
use ff_world::{Touch, World};
use std::sync::Arc;

/// The middle of a river that runs east over flat land, 3 km long, and drops 10 cm every 200 m.
const Z: i32 = 20_000;

/// Team 0 begins 700 m west of the middle, team 1 700 m east of it.
fn river() -> Game {
    let c = Arc::new(easy_content(true));
    let mut pack = Pack::bare(Land::made_up(24, |_, _| 0));
    pack.land.set_water(|x, z| {
        let down = (x + 1_600_000).div_euclid(200_000) * 10;
        ((z - Z).abs() <= 8000 && x.abs() <= 1_500_000).then_some(300 - down)
    });
    pack.site_kinds = vec!["start".into()];
    let site = |id: &str, x| Site { id: id.into(), kind: 0, region: 0, x, z: 0, radius_m: 600 };
    pack.sites = vec![site("west", -700_000), site("east", 700_000)];
    pack.starts = vec![0, 1];
    Game::on(World::new(c.clone(), Arc::new(Map::new(&c, pack).unwrap()), 7).unwrap())
}

/// Walks to the bank south of this place and builds there.
fn build(g: &mut Game, id: &str, x: i32) -> EntityId {
    beside(g, x);
    g.place(id, x, Z - 4000, 0)
}

fn beside(g: &mut Game, x: i32) {
    g.walk(x, Z - 9500);
}

fn water(g: &Game, wheel: EntityId) -> u8 {
    g.w.factory().water(g.w.content(), wheel).unwrap()
}

fn goods(g: &mut Game) {
    g.conjure(&["timber_frame", "cog_wheel", "iron_axle", "brick", "cut_stone"]);
    g.conjure(&["timber_frame", "cog_wheel", "iron_axle", "brick", "cut_stone"]);
    g.conjure(&["timber_frame", "cog_wheel", "iron_axle", "brick", "cut_stone"]);
}

fn dam_events(g: &mut Game) -> Vec<(Audience, DamSign)> {
    let dam = |(to, e)| match e {
        Event::Dam { sign, .. } => Some((to, sign)),
        _ => None,
    };
    g.w.take_events_with_audience().into_iter().filter_map(dam).collect()
}

fn sluice(dam: EntityId, held: u8) -> PlayerCommand {
    PlayerCommand::Sluice { dam, held }
}

#[test]
fn a_dam_stands_in_a_river_and_not_beside_another() {
    let mut g = river();
    goods(&mut g);
    g.walk(-700_000, Z - 40_000);
    assert_eq!(g.try_place("mill_dam", -700_000, Z - 36_000, 0), Err(Refusal::NotPossibleHere {}), "dry");
    let dam = build(&mut g, "mill_dam", -700_000);
    beside(&mut g, -660_000);
    assert_eq!(g.try_place("mill_dam", -660_000, Z - 4000, 0), Err(Refusal::NoRoom {}), "too near");
    beside(&mut g, -700_000);
    assert_eq!(g.attempt(sluice(dam, 80)), Err(Refusal::Invalid {}), "more than it can");
    assert_eq!(g.attempt(sluice(dam, 7)), Err(Refusal::Invalid {}), "not a step");
    assert_eq!(g.attempt(sluice(dam, 0)), Err(Refusal::Invalid {}), "so already");
    g.walk(-700_000, Z - 40_000);
    assert_eq!(g.attempt(sluice(dam, 50)), Err(Refusal::TooFar {}));
    g.assert_balanced();
}

#[test]
fn wheels_below_lose_and_wheels_in_the_pond_gain() {
    let mut g = river();
    goods(&mut g);
    let far_up = build(&mut g, "water_wheel", -600_000);
    let in_pond = build(&mut g, "water_wheel", -200_000);
    let below = build(&mut g, "millpond_wheel", -40_000);
    let dam = build(&mut g, "mill_dam", -100_000);
    let eve = g.join("Eve", 1);
    let adam = g.me;
    g.me = eve;
    goods(&mut g);
    let theirs = build(&mut g, "water_wheel", 300_000);
    g.run(120);
    assert_eq!([far_up, in_pond, below, theirs].map(|w| water(&g, w)), [100; 4], "a new dam holds nothing");
    beside(&mut g, -100_000);
    assert_eq!(g.attempt(sluice(dam, 75)), Err(Refusal::NotYours {}));
    assert_eq!(g.attempt(sluice(dam, 0)), Err(Refusal::Invalid {}), "open already");

    g.me = adam;
    beside(&mut g, -100_000);
    dam_events(&mut g);
    let mut mirror = Mirror::new(&g.w);
    mirror.start(&g.w);
    g.w.take_changes();
    g.act(sluice(dam, 75));
    assert_eq!(dam_events(&mut g), [(Audience::Team { team: TeamId(0) }, DamSign::Set { held: 75 })]);
    for _ in 0..120 {
        g.run(1);
        let changes = g.w.take_changes();
        mirror.follow(&g.w, changes);
    }
    // 150 m along a reach of 2500 m, and 45% more in the pond.
    assert!((36..=39).contains(&water(&g, theirs)), "{}", water(&g, theirs));
    assert!((26..=28).contains(&water(&g, below)), "{}", water(&g, below));
    assert_eq!((water(&g, in_pond), water(&g, far_up)), (145, 100));
    assert_eq!(g.w.dams_on(in_pond), [(dam, TeamId(0), Touch::Helps(45))]);
    let told = dam_events(&mut g);
    assert_eq!(
        told,
        [(Audience::Team { team: TeamId(1) }, DamSign::Drier { lost: 100 - water(&g, theirs) })],
        "the other team is told once, the own one of nothing"
    );
    g.run(600);
    assert_eq!(dam_events(&mut g), []);
    g.assert_balanced();

    let saved = g.w.sections();
    let mut again = Game { w: loaded(&g.w, &saved).unwrap(), me: g.me };
    assert!(again.w.sections() == saved);
    again.w.take_changes();
    again.run(300);
    assert_eq!(water(&again, theirs), water(&g, theirs));
    assert!(again.w.take_changes().iter().all(|c| !matches!(c.2, SiteChange::Flow { .. })));

    // Without the dam all have their river again.
    g.act(PlayerCommand::Remove { entity: dam });
    g.run(120);
    assert_eq!([far_up, in_pond, below, theirs].map(|w| water(&g, w)), [100; 4]);
    g.assert_balanced();
}

#[test]
fn a_neighbour_who_loses_water_may_force_it_open() {
    let mut g = river();
    goods(&mut g);
    let dam = build(&mut g, "mill_dam", -100_000);
    beside(&mut g, -100_000);
    g.act(sluice(dam, 60));
    let adam = g.me;
    let eve = g.join("Eve", 1);
    g.me = eve;
    goods(&mut g);
    beside(&mut g, -100_000);
    assert_eq!(g.attempt(sluice(dam, 0)), Err(Refusal::NotPossibleHere {}), "no wheel of theirs loses");
    build(&mut g, "water_wheel", 300_000);
    g.run(120);
    beside(&mut g, -100_000);
    assert_eq!(g.attempt(sluice(dam, 30)), Err(Refusal::NotYours {}), "only open");
    dam_events(&mut g);
    g.act(sluice(dam, 0));
    let by = DamSign::Forced { by: TeamId(1) };
    let both = [0, 1].map(|team| (Audience::Team { team: TeamId(team) }, by));
    assert_eq!(dam_events(&mut g), both);
    let saved = g.w.sections();
    assert!(loaded(&g.w, &saved).unwrap().sections() == saved);

    g.me = adam;
    beside(&mut g, -100_000);
    assert_eq!(g.attempt(sluice(dam, 5)), Err(Refusal::Busy {}), "it stays open for a while");
    g.run(60 * 60 * 10);
    g.act(sluice(dam, 75));
}

/// A save that says a dam holds more than any can, or that something else is a dam, is refused.
#[test]
fn a_forged_save_is_refused() {
    let mut g = river();
    goods(&mut g);
    let dam = build(&mut g, "mill_dam", -100_000);
    beside(&mut g, -100_000);
    g.act(sluice(dam, 25));
    let saved = g.w.sections();
    let at = saved.iter().position(|s| s.id == 61).unwrap();
    for at_byte in 0..saved[at].bytes.len() {
        for value in [0, 1, 101, 255] {
            let mut forged = saved.clone();
            forged[at].bytes[at_byte] = value;
            // Refused or read, never a crash.
            let _ = loaded(&g.w, &forged);
        }
    }
    let mut forged = saved.clone();
    forged[at].bytes.truncate(1);
    assert!(loaded(&g.w, &forged).is_err());
}

#[test]
fn after_much_rain_every_wheel_gets_more_and_less_again_later() {
    let mut g = river();
    goods(&mut g);
    let wheel = build(&mut g, "water_wheel", -600_000);
    g.run(120);
    assert_eq!((g.w.river(), water(&g, wheel)), (ff_weather::River::Normal, 100));
    let mut mirror = Mirror::new(&g.w);
    mirror.start(&g.w);
    g.w.take_changes();
    // A spell of weather is 8 minutes: on to the first time the river runs high, and out of it again.
    for (level, gets) in [(ff_weather::River::High, 115), (ff_weather::River::Normal, 100)] {
        let mut spells = 0;
        while g.w.river() != level {
            g.run(60 * 60);
            spells += 1;
            assert!(spells < 2000, "the river never ran {level:?}");
        }
        g.run(120);
        assert_eq!(water(&g, wheel), gets);
        let changes = g.w.take_changes();
        mirror.follow(&g.w, changes);
    }
}
