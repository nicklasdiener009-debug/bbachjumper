//! The team that is furthest with the great clock turns the world's hour: for everybody, and not too often.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND};

fn clock_game() -> (Game, PlayerId, PlayerId) {
    let mut c = easy_content(true);
    let log = c.find_item("oak_log").unwrap();
    c.stages.iter_mut().for_each(|s| s.delivery = vec![(log, 2)]);
    for quiet in ["stray_most_per_player", "wolf_every_seconds", "wild_animals"] {
        c.balance.insert(quiet.into(), 0);
    }
    let mut g = Game::new(c);
    let (ada, bob) = (g.me, g.join("Bob", 1));
    (g, ada, bob)
}

fn deliver(g: &mut Game, who: PlayerId, amount: u32) {
    g.me = who;
    g.conjure(&["oak_log"]);
    let item = g.item("oak_log");
    g.act(PlayerCommand::GiveForStage { item, amount });
}

/// To the south side of the old foundations.
fn to_the_clock(g: &mut Game, who: PlayerId) {
    g.me = who;
    let house = g.w.map().great_clock_foundations().unwrap();
    let to = Pos::new(house.low.x / 2 + house.high.x / 2, 0, house.low.z - 2000);
    for _ in 0..60 * 300 {
        let (dx, dz) = (to.x - g.pos().x, to.z - g.pos().z);
        if house.distance(g.pos()) < 4000 {
            let still =
                PlayerCommand::Move { right: Axis::new(0), forward: Axis::new(0), turn: 0, jump: false, sprint: false };
            return g.act(still);
        }
        let most = i64::from(dx.abs().max(dz.abs()).max(1));
        let part = |d: i32| Axis::new((i64::from(d) * 127 / most) as i8);
        let go = PlayerCommand::Move { right: part(dx), forward: part(dz), turn: 0, jump: false, sprint: false };
        g.w.apply(&Command::Player { player: g.me, command: go }).unwrap();
        g.w.advance();
    }
    panic!("never got there, {:?}", g.pos());
}

const NIGHT: PlayerCommand = PlayerCommand::TurnHour { storm: false };
const STORM: PlayerCommand = PlayerCommand::TurnHour { storm: true };

#[test]
fn only_the_leading_team_turns_the_hour_at_the_clock_and_then_it_rests() {
    let (mut g, ada, bob) = clock_game();
    assert_eq!(g.attempt(NIGHT), Err(Refusal::TooFar {}));
    to_the_clock(&mut g, ada);
    to_the_clock(&mut g, bob);
    assert_eq!(g.attempt(NIGHT), Err(Refusal::NotYours {}), "nobody leads before a first stage");
    deliver(&mut g, ada, 1);
    deliver(&mut g, bob, 1);
    assert_eq!(g.w.leader(), None, "equals");
    deliver(&mut g, ada, 1);
    assert_eq!(g.w.leader(), Some(TeamId(0)));
    g.me = bob;
    assert_eq!(g.attempt(NIGHT), Err(Refusal::NotYours {}));
    g.me = ada;
    g.w.take_events_with_audience();
    let begins = g.w.tick();
    g.act(NIGHT);
    let told = g.w.take_events_with_audience();
    let bell = |(a, e): &(Audience, Event)| {
        *a == Audience::World {} && *e == Event::HourTurned { by: TeamId(0), storm: false, seconds: 120 }
    };
    assert!(told.iter().any(bell), "{told:?}");
    assert_eq!(g.attempt(STORM), Err(Refusal::Busy {}));

    let dark = |g: &Game| g.w.hour().turned.night(g.w.tick());
    let second = STEPS_PER_SECOND as u32;
    g.run(118 * second);
    assert_eq!(dark(&g), 0, "the bell first");
    // In the middle of it, a save.
    g.run(20 * second);
    let mut again = loaded(&g.w, &g.w.sections()).unwrap();
    g.run(30 * second);
    (0..30 * second).for_each(|_| again.advance());
    assert!(again.sections() == g.w.sections());
    assert_eq!(dark(&g), 1000);
    assert_eq!(ff_weather::night(g.w.tick()), 0, "it would still be day");
    assert!(g.w.tick() - begins < 200 * 20);
}

#[test]
fn the_storm_is_felt_by_the_rules_and_passes() {
    let (mut g, ada, _) = clock_game();
    to_the_clock(&mut g, ada);
    deliver(&mut g, ada, 1);
    g.act(STORM);
    let second = STEPS_PER_SECOND as u32;
    g.run(120 * second + 90 * second);
    let sky = |g: &Game| g.w.hour().turned.at(0, g.w.tick());
    assert!(sky(&g).rain >= 900 && sky(&g).wind >= 900, "{:?}", sky(&g));
    g.run(11 * 60 * second);
    assert_eq!(sky(&g).rain, ff_weather::at(0, g.w.tick()).rain);
}
