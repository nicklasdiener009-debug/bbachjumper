use crate::*;
use ff_api::{EntityId, Refusal, SiteId};
use ff_base::{Pos, Reader, Rng, TICKS_PER_SECOND};
use ff_content::{Content, ItemId};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::OnceLock;

const S: u64 = TICKS_PER_SECOND;
const HERE: Pos = Pos::new(0, 0, 0);
const HOUR: u32 = 48;
const START: u64 = 3600 * S;
const US: TeamId = TeamId(1);
const RAID: RaidId = RaidId(7);
const WALL: EntityId = EntityId(50);

/// The numbers of the tests. The game's own numbers are in `content/`.
const NUMBERS: &str = "length_seconds 3600 sign_up_closes_seconds 300 opens_within_seconds 60 agree_pct 50
    agree_least 2 active_days 14 first_stage 3 first_played_hours 30 suffered_per_day 2 present_seconds 2700
    absent_ban_hours 24 leave_counts_seconds 300 leave_bonus_pct 10 leave_bonus_days 3 half_out_bonus_pct 70
    only_outside_pct 60 base_blows 60 leave_bonus_tier 4 cross_wait_seconds 120
    no_cross_after_hit_seconds 20 defender_out_seconds 600 body_stays_seconds 300 steal_tier 3 parts_per_day 1
    pull_seconds 90 pull_least_pct 30 dropped_returns_seconds 60 bound_days 7 sack_value_stage_1 0
    sack_value_stage_2 0 sack_value_stage_3 9000 sack_value_stage_4 17000 sack_value_stage_5 26000
    ram_health_1 10 ram_health_2 14 ram_health_3 17 ram_health_4 20 ram_pct_stage_1 100 ram_pct_stage_2 100
    ram_pct_stage_3 100 ram_pct_stage_4 133 ram_pct_stage_5 133 wall_fed_pct 20 wall_guarded_pct 30
    wall_hunger_seconds 172800 site_metres 250 upkeep_pct_team_1 50 upkeep_pct_team_2 70 upkeep_pct_team_3 85
    upkeep_pct_team_4 100 upkeep_pct_at_0 60 upkeep_pct_at_5 100 upkeep_pct_at_10 170 upkeep_pct_at_20 285
    upkeep_pct_at_40 480 upkeep_pct_at_80 810 upkeep_pct_at_160 1360 upkeep_pct_at_320 2290
    part_points_tier_3 1 part_points_tier_4 2 part_points_tier_5 3 tools_per_site 3
    alarm_again_seconds 30 beat_tool_seconds 4 smoke_seconds 60 bait_seconds 90 fodder_seconds 600
    portcullis_seconds 120 homing_seconds 20 geese_metres 12 geese_soft_metres 3
    mirror_metres 150";

fn content() -> &'static Content {
    static C: OnceLock<Content> = OnceLock::new();
    C.get_or_init(|| {
        let mut c = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
        c.balance.retain(|name, _| !name.starts_with("raid_"));
        let words: Vec<&str> = NUMBERS.split_whitespace().collect();
        c.balance.extend(words.chunks(2).map(|w| (format!("raid_{}", w[0]), w[1].parse().unwrap())));
        c
    })
}
fn rules() -> &'static Rules {
    static R: OnceLock<Rules> = OnceLock::new();
    R.get_or_init(|| Rules::read(content()).unwrap())
}

/// Four members per team; who is offline stands in the list.
#[derive(Default)]
struct There(BTreeSet<PlayerId>);
impl People for There {
    fn active(&self, _: TeamId) -> u8 {
        4
    }
    fn online(&self, team: TeamId) -> u8 {
        (0..4).filter(|i| self.is_online(member(team, *i), team)).count() as u8
    }
    fn is_online(&self, player: PlayerId, team: TeamId) -> bool {
        (0..4).any(|i| member(team, i) == player) && !self.0.contains(&player)
    }
}
fn all() -> There {
    There::default()
}
fn member(team: TeamId, i: u32) -> PlayerId {
    PlayerId(u32::from(team.0) * 10 + i)
}
/// Raiders are visitors; their numbers belong to no team of this world.
fn raider(i: u32) -> PlayerId {
    PlayerId(900 + i)
}
fn asking() -> Asking {
    Asking { team: US, stage: 3, played_hours: 40, active: 4 }
}
fn part(n: u64) -> KeyPart {
    KeyPart { number: n, item: ItemId(1), tier: 3 }
}
fn machine(e: EntityId) -> Option<KeyPart> {
    (e.0 < 10).then(|| part(e.0.into()))
}
fn wall(fed: bool, guards: u8) -> WallNow {
    WallNow { health: 1500, fed, guards }
}

/// Two members agree, and sign-up closes.
fn signed() -> Raids {
    let mut r = Raids::new();
    r.hour_ahead(0, HOUR, START).unwrap();
    assert_eq!(r.sign_up(rules(), 1, member(US, 0), HOUR, asking()), Ok((1, 2)));
    assert_eq!(r.sign_up(rules(), 2, member(US, 1), HOUR, asking()), Ok((2, 2)));
    let out = r.tick(rules(), START - 300 * S + 1, &all(), &machine);
    assert_eq!(out, [Outcome::SignUpClosed { team: US, hour: HOUR, enough: true }]);
    r
}
/// Every second one tick, up to and with `to`.
fn play(r: &mut Raids, from: u64, to: u64, people: &There) -> Vec<Outcome> {
    (from / S..=to / S).flat_map(|t| r.tick(rules(), t * S, people, &machine)).collect()
}
const END: u64 = START + 3600 * S;
fn opening(raid: RaidId, side: Side) -> Opening {
    Opening { raid, team: US, side, hour: HOUR, raiders: 4, stage: 3 }
}
fn raided() -> Raids {
    let mut r = signed();
    r.open(rules(), START, opening(RAID, Side::Raided {}), &all()).unwrap();
    r
}
/// Raider 0 is inside and holds the key part of machine 1.
fn stolen() -> (Raids, u64) {
    let mut r = raided();
    r.admit(START, RAID, raider(0)).unwrap();
    r.steal(rules(), START, raider(0), EntityId(1), US, machine(EntityId(1)), 100).unwrap();
    assert_eq!(r.tick(rules(), START + 90 * S - 1, &all(), &machine), []);
    let now = START + 90 * S;
    let taken = Outcome::PartPulled { raid: RAID, player: raider(0), machine: EntityId(1), part: part(1) };
    let attacked = Outcome::Attacked { raid: RAID, player: raider(0) };
    assert_eq!(r.tick(rules(), now, &all(), &machine), [taken, attacked]);
    assert_eq!(r.carries(raider(0)), Some(part(1)));
    (r, now)
}
fn back() -> Outcome {
    Outcome::PartBack { raid: RAID, machine: EntityId(1), part: part(1) }
}

#[test]
fn the_games_own_numbers_are_there() {
    let c = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
    let r = Rules::read(&c).unwrap();
    assert!(r.sack_value[2] > 0 && r.pull > 0);
}

#[test]
fn every_number_is_needed() {
    for name in content().balance.keys().filter(|n| n.starts_with("raid_")) {
        let mut c = content().clone();
        c.balance.remove(name);
        assert_eq!(Rules::read(&c), Err(name.clone()));
        c.balance.insert(name.clone(), -1);
        assert!(Rules::read(&c).is_err());
    }
}

#[test]
fn half_of_the_team_must_agree() {
    let q: Vec<u8> = (0..=5).map(|n| rules().quorum(n)).collect();
    assert_eq!(q, [1, 1, 2, 2, 2, 3]);
    // One agrees, or two of whom one has gone offline: not enough.
    for (agree, offline) in [(1, None), (2, Some(member(US, 1)))] {
        let mut r = Raids::new();
        r.hour_ahead(0, HOUR, START).unwrap();
        for i in 0..agree {
            r.sign_up(rules(), 0, member(US, i), HOUR, asking()).unwrap();
        }
        let out = r.tick(rules(), START - 1, &There(offline.into_iter().collect()), &machine);
        assert_eq!(out, [Outcome::SignUpClosed { team: US, hour: HOUR, enough: false }]);
        let o = opening(RAID, Side::Raided {});
        assert_eq!(r.open(rules(), START, o, &all()), Err(Refusal::NotPossibleHere {}));
        assert!(!r.parts_locked(US));
    }
}

#[test]
fn sign_up_ends_in_time_and_binds() {
    let mut r = Raids::new();
    let last = START - 300 * S;
    assert!(r.sign_up(rules(), 0, member(US, 0), HOUR, asking()).is_err());
    r.hour_ahead(0, HOUR, START).unwrap();
    assert!(r.sign_up(rules(), 0, member(US, 0), HOUR + 1, asking()).is_err());
    for early in [Asking { stage: 2, ..asking() }, Asking { played_hours: 29, ..asking() }] {
        assert_eq!(r.sign_up(rules(), 0, member(US, 0), HOUR, early), Err(Refusal::NotUnlocked {}));
    }
    r.sign_up(rules(), last, member(US, 0), HOUR, asking()).unwrap();
    assert!(r.parts_locked(US));
    assert!(r.cancel_sign_up(rules(), last, member(US, 1), US).is_err());
    r.cancel_sign_up(rules(), last, member(US, 0), US).unwrap();
    assert!(!r.parts_locked(US));
    r.sign_up(rules(), last, member(US, 0), HOUR, asking()).unwrap();
    assert!(r.sign_up(rules(), last + 1, member(US, 1), HOUR, asking()).is_err());
    assert!(r.cancel_sign_up(rules(), last + 1, member(US, 0), US).is_err());
}

#[test]
fn a_raid_opens_only_once_and_only_at_its_hour() {
    let o = opening(RAID, Side::Raided {});
    let mut r = signed();
    assert!(r.open(rules(), START - 1, o, &all()).is_err());
    assert!(r.open(rules(), START + 60 * S, o, &all()).is_err());
    assert!(r.open(rules(), START, Opening { hour: HOUR + 1, ..o }, &all()).is_err());
    assert!(r.open(rules(), START, Opening { team: TeamId(2), ..o }, &all()).is_err());
    r.open(rules(), START, o, &all()).unwrap();
    let before = r.clone();
    assert_eq!(r.open(rules(), START, o, &all()), Err(Refusal::Busy {}));
    assert!(r.open(rules(), START, opening(RaidId(8), Side::Raided {}), &all()).is_err());
    assert_eq!(r, before);
    // Raiding somebody else in the same hour is fine.
    r.open(rules(), START, opening(RaidId(8), Side::Raiding {}), &all()).unwrap();
}

#[test]
fn a_part_is_stolen_carried_out_and_only_one_a_day() {
    let (mut r, now) = stolen();
    r.admit(now, RAID, raider(1)).unwrap();
    let other = r.steal(rules(), now, raider(1), EntityId(2), US, machine(EntityId(2)), 100);
    assert_eq!(other, Err(Refusal::Busy {}));
    assert_eq!(r.leave(rules(), now, raider(0)), Ok(Some(part(1))));
    let other = r.steal(rules(), now, raider(1), EntityId(2), US, machine(EntityId(2)), 100);
    assert_eq!(other, Err(Refusal::NotPossibleHere {}));
    // Nothing comes back at the end, because the part is gone for good.
    let end = r.tick(rules(), START + 3600 * S, &all(), &machine);
    let home = Outcome::SentHome { raid: RAID, player: raider(1) };
    assert_eq!(end[0], home);
    assert_eq!(end.len(), 2);
    // For 24 hours nothing more can be taken, whatever the clock says about midnight.
    for (hour, may) in [(HOUR + 2, false), (HOUR + 23, false), (HOUR + 24, true)] {
        let mut r = r.clone();
        let (t, id) = (START * 4, RaidId(9));
        r.hour_ahead(t - START, hour, t).unwrap();
        for i in 0..2 {
            r.sign_up(rules(), t - START, member(US, i), hour, asking()).unwrap();
        }
        r.tick(rules(), t - 1, &all(), &machine);
        r.open(rules(), t, Opening { hour, ..opening(id, Side::Raided {}) }, &all()).unwrap();
        r.admit(t, id, raider(0)).unwrap();
        let try_it = r.steal(rules(), t, raider(0), EntityId(2), US, machine(EntityId(2)), 100);
        assert_eq!(try_it.is_ok(), may);
    }
}

#[test]
fn a_hit_or_a_step_stops_the_pulling() {
    for stop in [|r: &mut Raids| r.hit(START, raider(0)), |r: &mut Raids| r.stop_pulling(raider(0))] {
        let mut r = raided();
        r.admit(START, RAID, raider(0)).unwrap();
        r.steal(rules(), START, raider(0), EntityId(1), US, machine(EntityId(1)), 100).unwrap();
        stop(&mut r);
        assert_eq!(r.tick(rules(), START + 100 * S, &all(), &machine), []);
    }
    // The defenders' machine is gone, or holds another part by now.
    for now_in in [None, Some(part(5))] {
        let mut r = raided();
        r.admit(START, RAID, raider(0)).unwrap();
        r.steal(rules(), START, raider(0), EntityId(1), US, machine(EntityId(1)), 100).unwrap();
        assert_eq!(r.tick(rules(), START + 100 * S, &all(), &|_| now_in), []);
    }
}

#[test]
fn two_who_pull_at_once_get_one_part() {
    let mut r = raided();
    for i in 0..2 {
        r.admit(START, RAID, raider(i)).unwrap();
        r.steal(rules(), START, raider(i), EntityId(i + 1), US, machine(EntityId(i + 1)), 100).unwrap();
    }
    let out = r.tick(rules(), START + 90 * S, &all(), &machine);
    assert_eq!(out.iter().filter(|o| matches!(o, Outcome::PartPulled { .. })).count(), 1);
    assert_eq!((r.carries(raider(0)), r.carries(raider(1))), (Some(part(1)), None));
    // Whoever is through first, also when the tick comes late.
    let mut r = raided();
    for (i, begin) in [(0, 10 * S), (1, 0)] {
        r.admit(START, RAID, raider(i)).unwrap();
        r.steal(rules(), START + begin, raider(i), EntityId(1), US, machine(EntityId(1)), 100).unwrap();
    }
    r.tick(rules(), START + 200 * S, &all(), &machine);
    assert_eq!(r.carries(raider(1)), Some(part(1)));
    // When it is saved, the other one has to begin again.
    r.drop_part(START + 200 * S, raider(1), HERE).unwrap();
    r.rescue_part(US).unwrap();
    assert_eq!(r.tick(rules(), START + 300 * S, &all(), &machine), []);
}

#[test]
fn small_or_foreign_parts_stay() {
    let mut r = raided();
    r.admit(START, RAID, raider(0)).unwrap();
    let mut steal = |team, p| r.steal(rules(), START, raider(0), EntityId(1), team, p, 100);
    assert_eq!(steal(TeamId(2), Some(part(1))), Err(Refusal::NotYours {}));
    assert_eq!(steal(US, Some(KeyPart { tier: 2, ..part(1) })), Err(Refusal::NotPossibleHere {}));
    assert_eq!(steal(US, None), Err(Refusal::NoSuchThing {}));
    // Nobody who isn't a raider can steal at all.
    let own = r.steal(rules(), START, member(US, 0), EntityId(1), US, Some(part(1)), 100);
    assert_eq!(own, Err(Refusal::NotPossibleHere {}));
}

#[test]
fn a_dropped_part_goes_home() {
    let dropped = Outcome::PartDropped { raid: RAID, part: part(1), pos: HERE };
    // It lies too long.
    let (mut r, now) = stolen();
    assert_eq!(r.drop_part(now, raider(0), HERE), Ok(dropped.clone()));
    assert_eq!(r.tick(rules(), now + 60 * S - 1, &all(), &machine), []);
    assert_eq!(r.tick(rules(), now + 60 * S, &all(), &machine), [back()]);
    // A defender touches it.
    let (mut r, now) = stolen();
    assert!(r.rescue_part(US).is_err());
    r.drop_part(now, raider(0), HERE).unwrap();
    assert!(r.rescue_part(TeamId(2)).is_err());
    assert_eq!(r.rescue_part(US), Ok(back()));
    // The carrier dies, and a friend picks it up.
    let (mut r, now) = stolen();
    r.admit(now, RAID, raider(1)).unwrap();
    let mut out = vec![];
    r.died(now, raider(0), HERE, &mut out);
    assert_eq!(out, [dropped.clone(), Outcome::SentHome { raid: RAID, player: raider(0) }]);
    assert!(r.admit(now, RAID, raider(0)).is_err());
    assert_eq!(r.pick_up_part(now, raider(1)), Ok(part(1)));
    assert_eq!(r.leave(rules(), now, raider(1)), Ok(Some(part(1))));
    // The connection of the carrier breaks.
    let (mut r, now) = stolen();
    assert_eq!(r.disconnected(now, raider(0), HERE), Some(dropped));
    assert!(r.leave(rules(), now, raider(0)).is_err());
    assert_eq!(r.tick(rules(), now + 60 * S, &all(), &machine), [back()]);
    let gone = Outcome::SentHome { raid: RAID, player: raider(0) };
    assert_eq!(r.tick(rules(), now + 300 * S, &all(), &machine), [gone]);
}

#[test]
fn at_the_end_everything_inside_stays_here() {
    let (r, _) = stolen();
    let home = Outcome::SentHome { raid: RAID, player: raider(0) };
    let ended = |counted| Outcome::RaidEnded { raid: RAID, team: US, counted };
    let mut on_time = r.clone();
    assert_eq!(on_time.tick(rules(), START + 3600 * S, &all(), &machine), [back(), home.clone(), ended(true)]);
    assert!(on_time.leave(rules(), START + 3600 * S, raider(0)).is_err());
    let mut off = r.clone();
    let mut close = |now| off.close(rules(), now, RAID, true, &all());
    assert_eq!(close(START + 100 * S), Ok(vec![back(), home, ended(false)]));
    assert!(close(START + 100 * S).is_err());
    // Too late by one tick, also when the raid was not tidied up yet.
    let mut late = r;
    assert!(late.leave(rules(), START + 3600 * S, raider(0)).is_err());
}

#[test]
fn nobody_flees_through_the_portal() {
    let (mut r, now) = stolen();
    r.hit(now, raider(0));
    assert_eq!(r.leave(rules(), now + 20 * S - 1, raider(0)), Err(Refusal::Busy {}));
    assert!(r.leave(rules(), now + 20 * S, raider(0)).is_ok());

    let mut r = signed();
    r.open(rules(), START, opening(RAID, Side::Raiding {}), &all()).unwrap();
    let me = member(US, 0);
    r.hit(START, me);
    assert_eq!(r.cross(rules(), START + 1, RAID, me, US), Err(Refusal::Busy {}));
    assert_eq!(r.cross(rules(), START + 20 * S, RAID, me, TeamId(2)), Err(Refusal::NotYours {}));
    r.cross(rules(), START + 20 * S, RAID, me, US).unwrap();
    assert_eq!(r.cross(rules(), START + 20 * S, RAID, me, US), Err(Refusal::Busy {}));
    let home = START + 60 * S;
    r.home_again(rules(), home, me, true);
    assert_eq!(r.cross(rules(), home + 120 * S - 1, RAID, me, US), Err(Refusal::Busy {}));
    r.cross(rules(), home + 120 * S, RAID, me, US).unwrap();
    r.home_again(rules(), home + 130 * S, me, false);
    assert_eq!(r.cross(rules(), home + 900 * S, RAID, me, US), Err(Refusal::NotPossibleHere {}));
}

/// Seconds until `n` raiders are through a wall of 1,500.
fn time_through(n: u32, state: WallNow, stage: u32) -> u64 {
    let mut r = signed();
    r.open(rules(), START, Opening { stage, ..opening(RAID, Side::Raided {}) }, &all()).unwrap();
    for i in 0..n {
        r.admit(START, RAID, raider(i)).unwrap();
    }
    for second in 0..3000 {
        for i in 0..n {
            if r.strike_wall(rules(), START + second * S, raider(i), WALL, US, state).unwrap().breaks {
                assert!(r.is_broken(WALL));
                return second;
            }
        }
    }
    panic!("the wall never breaks")
}

#[test]
fn walls_hold_as_planned() {
    let alone = time_through(1, wall(true, 0), 3);
    assert_eq!(alone, 749);
    assert_eq!(time_through(1, wall(false, 0), 3), 149);
    // More raiders are faster, but not twice as fast.
    let four = time_through(4, wall(true, 0), 3);
    assert!((370..=376).contains(&four), "{four}");
    // One guard against four holds much longer; four against four hold with the sword alone.
    assert!((1240..=1256).contains(&time_through(4, wall(true, 1), 3)));
    assert_eq!(time_through(4, wall(true, 4), 3), four);
    assert!(time_through(4, wall(true, 0), 4) < four);
}

#[test]
fn quick_clicks_break_no_wall() {
    let mut r = raided();
    r.admit(START, RAID, raider(0)).unwrap();
    let mut strike = |t, team| r.strike_wall(rules(), START + t, raider(0), WALL, team, wall(true, 0));
    assert_eq!(strike(0, US), Ok(Blow { first: true, breaks: false }));
    assert_eq!(strike(S - 1, US), Err(Refusal::Busy {}));
    assert_eq!(strike(S, TeamId(2)), Err(Refusal::NotYours {}));
    assert_eq!(strike(S, US), Ok(Blow { first: false, breaks: false }));
    // The broken wall stands again after the raid.
    let mut r = raided();
    r.admit(START, RAID, raider(0)).unwrap();
    let gone = WallNow { health: 0, fed: false, guards: 0 };
    assert_eq!(r.strike_wall(rules(), START, raider(0), WALL, US, gone), Ok(Blow { first: true, breaks: true }));
    r.tick(rules(), START + 3600 * S, &all(), &machine);
    assert!(!r.is_broken(WALL));
}

#[test]
fn a_sack_has_a_limit() {
    let mut r = raided();
    r.admit(START, RAID, raider(0)).unwrap();
    r.fill_sack(rules(), START, raider(0), US, 6000, true).unwrap();
    assert_eq!(r.fill_sack(rules(), START, raider(0), US, 3001, true), Err(Refusal::NoRoom {}));
    assert_eq!(r.fill_sack(rules(), START, raider(0), US, u64::MAX, true), Err(Refusal::NoRoom {}));
    r.fill_sack(rules(), START, raider(0), US, 3000, true).unwrap();
    // Coming back doesn't make room.
    r.leave(rules(), START, raider(0)).unwrap();
    r.admit(START, RAID, raider(0)).unwrap();
    assert_eq!(r.fill_sack(rules(), START, raider(0), US, 1, true), Err(Refusal::NoRoom {}));
}

#[test]
fn going_out_pays_and_hiding_does_not() {
    let speeds = |r: &Raids| (r.speed_pct(rules(), US, 3), r.speed_pct(rules(), US, 4));
    let out = |went: u32, attacked: u32, home: Option<u64>| {
        let mut r = signed();
        r.open(rules(), START, opening(RAID, Side::Raiding {}), &all()).unwrap();
        for i in 0..went {
            r.cross(rules(), START, RAID, member(US, i), US).unwrap();
            if let Some(after) = home {
                r.home_again(rules(), START + after, member(US, i), true);
            }
        }
        // The word of the other world counts for people who went, and only once.
        (0..attacked).chain(0..attacked).for_each(|i| r.attacked_there(rules(), RAID, member(US, i)));
        play(&mut r, START, END, &all());
        r
    };
    // The share of the team that really went out counts, not one step through the portal.
    // Half the team brings most of it, and only those who attacked the base count fully.
    for (went, attacked, home, pct) in [
        (0, 0, None, 100),
        (0, 4, None, 100),
        (1, 1, None, 103),
        (2, 2, None, 107),
        (4, 4, None, 110),
        (2, 0, None, 104),
        (4, 0, None, 107),
        (4, 4, Some(300 * S), 110),
        (4, 4, Some(299 * S), 100),
    ] {
        let mut r = out(went, attacked, home);
        assert_eq!(speeds(&r), (100, pct));
        (0..3).for_each(|_| r.day_played(US));
        assert_eq!(speeds(&r), (100, 100));
    }
    // Only raided, with nobody to raid: not their fault. With somebody to raid it is, unless
    // that raid was called off. The smaller id ends first, so both orders are tried.
    for (also, called_off, pct) in
        [(None, false, 110), (Some(6), false, 100), (Some(8), false, 100), (Some(8), true, 110)]
    {
        let mut r = raided();
        if let Some(id) = also {
            r.open(rules(), START, opening(RaidId(id), Side::Raiding {}), &all()).unwrap();
            if called_off {
                r.close(rules(), START, RaidId(id), true, &all()).unwrap();
            }
        }
        play(&mut r, START, END, &all());
        assert_eq!(speeds(&r), (100, pct));
    }
}

#[test]
fn an_empty_hour_counts_once_in_a_row() {
    let mut r = signed();
    r.no_raid(rules(), US, HOUR).unwrap();
    assert!(r.no_raid(rules(), US, HOUR).is_err());
    assert_eq!(r.speed_pct(rules(), US, 4), 110);
    assert!(!r.parts_locked(US));
    (0..3).for_each(|_| r.day_played(US));
    let t = START * 3;
    assert_eq!(r.tick(rules(), START + 60 * S, &all(), &machine), []);
    r.hour_ahead(START * 2, HOUR + 2, t).unwrap();
    for i in 0..2 {
        r.sign_up(rules(), START * 2, member(US, i), HOUR + 2, asking()).unwrap();
    }
    r.tick(rules(), t - 1, &all(), &machine);
    r.no_raid(rules(), US, HOUR + 2).unwrap();
    assert_eq!(r.speed_pct(rules(), US, 4), 100);
}

#[test]
fn who_leaves_the_hour_waits_a_day() {
    let nobody = There((0..4).map(|i| member(US, i)).collect());
    let again = |mut r: Raids, hour| {
        r.hour_ahead(END + 60 * S, hour, END + START).unwrap();
        r.sign_up(rules(), END + 60 * S, member(US, 0), hour, asking()).is_ok()
    };
    let ended = |counted| Outcome::RaidEnded { raid: RAID, team: US, counted };
    // The lobby may say that the hour is over just before the last tick. That changes nothing.
    for last in [END, END - 1] {
        let mut r = raided();
        play(&mut r, START, START + 600 * S, &all());
        play(&mut r, START + 601 * S, END - S, &nobody);
        let out = r.close(rules(), last, RAID, last == END, &nobody);
        assert_eq!(out, Ok(vec![ended(false)]));
        assert!(!again(r.clone(), HOUR + 24) && again(r, HOUR + 25));
    }
    // When a server fails, nobody is to blame, and it doesn't use up the day.
    let mut r = raided();
    r.close(rules(), START, RAID, true, &all()).unwrap();
    r.open(rules(), START, opening(RaidId(8), Side::Raided {}), &all()).unwrap();
    r.close(rules(), START, RaidId(8), true, &all()).unwrap();
    r.tick(rules(), START + 60 * S, &all(), &machine);
    assert!(again(r, HOUR + 2));
    // This world stood still for half an hour, and nobody was back at its first tick.
    let mut r = raided();
    play(&mut r, START, START + 600 * S, &all());
    r.tick(rules(), START + 2400 * S, &nobody, &machine);
    assert_eq!(play(&mut r, START + 2401 * S, END, &all()), [ended(true)]);
}

#[test]
fn late_and_repeated_messages() {
    // A copy of the opening arrives after the raid was called off.
    let mut r = raided();
    r.close(rules(), START, RAID, true, &all()).unwrap();
    let before = r.clone();
    assert_eq!(r.open(rules(), START, opening(RAID, Side::Raided {}), &all()), Err(Refusal::Busy {}));
    assert_eq!(r, before);
    // The start is corrected after sign-up closed, in both directions.
    for starts in [START - 3 * S, START + 90 * S] {
        let mut r = signed();
        r.hour_ahead(START - 100 * S, HOUR, starts).unwrap();
        r.open(rules(), starts, opening(RAID, Side::Raided {}), &all()).unwrap();
        assert!(r.hour_ahead(starts, HOUR, starts + S).is_err());
    }
    // The lobby never answers. The team is told and free again.
    let mut r = signed();
    let none = Outcome::NoRaid { team: US, hour: HOUR };
    assert_eq!(r.tick(rules(), START + 60 * S, &all(), &machine), [none]);
    assert!(!r.parts_locked(US));
    assert!(r.hour_ahead(START + 60 * S, HOUR + 1, 2 * START).is_ok());
}

#[test]
fn defenders_who_die_come_back_late() {
    let r = raided();
    assert_eq!(r.back_on_feet(rules(), START, US), START + 600 * S);
    assert_eq!(r.back_on_feet(rules(), START, TeamId(2)), START);
}

#[test]
fn stolen_parts_are_bound_for_a_week() {
    let mut r = Raids::new();
    r.part_arrived(rules(), 5, part(1));
    let week = 7 * 86_400 * S;
    assert!(r.part_is_bound(4 + week, part(1)) && !r.part_is_bound(5 + week, part(1)));
    assert!(!r.part_is_bound(5, part(2)));
}

#[test]
fn upkeep_climbs_with_what_is_inside() {
    let r = rules();
    let pct: Vec<u64> = [0, 1, 5, 15, 40, 320, 5000].iter().map(|p| r.upkeep_pct(*p, 4)).collect();
    assert_eq!(pct, [60, 68, 100, 227, 480, 2290, 2290]);
    assert_eq!((r.upkeep_pct(5, 1), r.upkeep_pct(5, 9)), (50, 100));
    assert!((0..400).all(|p| r.upkeep_pct(p, 4) <= r.upkeep_pct(p + 1, 4)));
    let points: Vec<u64> = (0..8).map(|t| r.points(t)).collect();
    assert_eq!(points, [0, 0, 0, 1, 2, 3, 3, 3]);
    assert!(r.room_for_tool(2) && !r.room_for_tool(3));
}

#[test]
fn walls_eat_what_they_should_and_starve_without() {
    let (store, brick, minute) = (EntityId(60), ItemId(4), 60 * S);
    let day = 24 * 60;
    let mut w = Walls::new();
    let mut eaten = 0;
    // New walls are weak, so building the store anew is no cure.
    w.eat(rules(), store, &vec![(brick, 6)], 200, minute, |_| false);
    assert_eq!(w.health(rules(), Some(store), 1500), 0);
    w.remove(store);
    let mut feed = |w: &mut Walls, minutes: u32, stock: &mut u32| {
        for _ in 0..minutes {
            w.eat(rules(), store, &vec![(brick, 6)], 200, minute, |due| {
                let enough = due.iter().all(|(_, n)| n <= stock);
                if enough {
                    *stock -= due[0].1;
                    eaten += due[0].1;
                }
                enough
            });
        }
    };
    feed(&mut w, 10 * day, &mut 1000);
    // Twelve a day, and the first one at once.
    assert!(w.is_fed(store));
    assert_eq!(w.health(rules(), Some(store), 1500), 1500);
    // An empty store: the wall wears down in two days, and one brick doesn't mend it.
    feed(&mut w, day + 120, &mut 0);
    assert!(!w.is_fed(store));
    let half = w.health(rules(), Some(store), 1500);
    assert!((680..=755).contains(&half), "{half}");
    feed(&mut w, day, &mut 0);
    assert_eq!(w.health(rules(), Some(store), 1500), 0);
    feed(&mut w, 60, &mut 1000);
    assert!(w.is_fed(store) && w.health(rules(), Some(store), 1500) < 40);
    feed(&mut w, 2 * day, &mut 1000);
    assert_eq!(w.health(rules(), Some(store), 1500), 1500);
    assert!((144..=148).contains(&eaten), "{eaten}");
    assert_eq!(w.health(rules(), None, 1500), 0);
    let mut bytes = vec![];
    w.write(&mut bytes);
    assert_eq!(Walls::read(&mut Reader::new(&bytes)), Ok(w.clone()));
    // Newer content made one item of two.
    w.eat(rules(), store, &vec![(brick, 6), (ItemId(5), 1)], 200, minute, |_| true);
    let mut bytes = vec![];
    w.write(&mut bytes);
    let table = ff_base::Renumber([(ItemId::KIND, vec![Some(4); 6])].into());
    let one = Walls::read(&mut Reader::renumbered(&bytes, &table)).unwrap();
    assert!(one.is_fed(store));
}

/// A small world around the crate: machines that hold parts, and a count of what left.
#[derive(Clone, PartialEq, Debug)]
struct Yard {
    raids: Raids,
    inside: BTreeMap<EntityId, KeyPart>,
    parcel: Vec<KeyPart>,
    out: Vec<KeyPart>,
    log: Vec<Outcome>,
}
impl Yard {
    fn apply(&mut self, outcomes: impl IntoIterator<Item = Outcome>) {
        for o in outcomes {
            match &o {
                Outcome::PartPulled { machine, part, .. } => assert_eq!(self.inside.remove(machine), Some(*part)),
                // As the outcome says: never over another part.
                Outcome::PartBack { machine, part, .. } => match self.inside.get(machine) {
                    Some(_) => self.parcel.push(*part),
                    None => assert_eq!(self.inside.insert(*machine, *part), None),
                },
                _ => {}
            }
            self.log.push(o);
        }
    }
    /// Every part is in exactly one place.
    fn check(&self, now: u64) {
        let mut at: Vec<u64> = self.inside.values().chain(&self.out).chain(&self.parcel).map(|p| p.number).collect();
        at.extend(self.raids.raids.values().filter_map(|r| r.loose).map(|l| l.part.number));
        at.sort_unstable();
        assert_eq!(at, (1..10).collect::<Vec<u64>>());
        assert!(self.raids.sound(now));
    }
}

/// A raid hour of wild commands. `reload` saves and reads the state every so many steps.
fn wild_hour(seed: u64, reload: Option<u64>) -> Yard {
    let mut rng = Rng::new(seed, "raids test");
    let mut y = Yard {
        raids: raided(),
        inside: (1..10).map(|i| (EntityId(i), part(i.into()))).collect(),
        parcel: vec![],
        out: vec![],
        log: vec![],
    };
    let mut now = START;
    for step in 0.. {
        now += rng.below(15 * S);
        let who = raider(rng.below(5) as u32);
        let before = y.raids.clone();
        let done = match rng.below(20) {
            0 | 1 => y.raids.admit(now, RAID, who).is_ok(),
            2..=4 => {
                let m = EntityId(1 + rng.below(9) as u32);
                let here = y.inside.get(&m).copied();
                y.raids.steal(rules(), now, who, m, US, here, 30).is_ok()
            }
            5 => y.raids.drop_part(now, who, HERE).map(|o| y.apply([o])).is_ok(),
            6 => y.raids.pick_up_part(now, who).is_ok(),
            7 => {
                let r = y.raids.leave(rules(), now, who);
                y.out.extend(r.iter().flatten());
                r.is_ok()
            }
            8 if rng.below(8) == 0 => {
                let mut out = vec![];
                y.raids.died(now, who, HERE, &mut out);
                y.apply(out);
                true
            }
            9 => {
                let o = y.raids.disconnected(now, who, HERE);
                y.apply(o);
                true
            }
            12 | 13 => {
                y.raids.connected(who);
                true
            }
            14 if rng.below(4) == 0 => {
                y.raids.hit(now, who);
                true
            }
            // The world breaks its promise and moves a part of its own to an empty machine.
            15 => {
                let empty = (1..10).map(EntityId).find(|m| !y.inside.contains_key(m));
                if let Some(to) = empty {
                    let (_, p) = y.inside.pop_last().expect("only one part is ever out");
                    y.inside.insert(to, p);
                }
                true
            }
            10 => y.raids.rescue_part(US).map(|o| y.apply([o])).is_ok(),
            11 => y.raids.strike_wall(rules(), now, who, WALL, US, wall(true, 1)).is_ok(),
            16 => {
                let kinds = [
                    (Tool::Dogs {}, Trick::Bait {}),
                    (Tool::Portcullis {}, Trick::Wedge {}),
                    (Tool::RealHeart {}, Trick::Touchstone {}),
                ];
                let (kind, trick) = kinds[rng.below(3) as usize];
                y.raids.beat(rules(), now, Beating { player: who, trick, on: tool(60, kind) }).is_ok()
            }
            17 if rng.below(4) == 0 => y.raids.go_home(rules(), now, who).is_ok(),
            18 => y.raids.steal_false(rules(), now, who, tool(61, Tool::FalseHeart {}), 30).is_ok(),
            19 => y.raids.notice(rules(), now, who, tool(62, Tool::Bell {}), Sign::Blow, None).is_some(),
            _ => true,
        };
        assert!(done || y.raids == before, "a refused command changed something");
        y.check(now);
        let inside = y.inside.clone();
        let out = y.raids.tick(rules(), now, &all(), &|m| inside.get(&m).copied());
        y.apply(out);
        y.check(now);
        if reload.is_some_and(|n| step % n == 0) {
            let mut bytes = vec![];
            y.raids.write(&mut bytes);
            let mut r = Reader::new(&bytes);
            y.raids = Raids::read(now, &mut r).unwrap();
            r.end().unwrap();
        }
        if y.raids.raids.is_empty() {
            return y;
        }
    }
    unreachable!()
}

#[test]
fn no_part_is_ever_copied_or_lost() {
    let (mut left, mut back, mut parcels) = (0, 0, 0);
    for seed in 0..2000 {
        let y = wild_hour(seed, None);
        assert!(y.out.len() <= 1, "more than one part a day");
        assert_eq!(y.inside.len() + y.parcel.len() + y.out.len(), 9);
        parcels += y.parcel.len();
        left += y.out.len();
        back += y.log.iter().filter(|o| matches!(o, Outcome::PartBack { .. })).count();
    }
    assert!(left > 200 && back > 1000 && parcels > 50, "the test hardly tests anything: {left} {back} {parcels}");
}

#[test]
fn saving_and_repeating_change_nothing() {
    for seed in 0..200 {
        let y = wild_hour(seed, None);
        assert_eq!(y, wild_hour(seed, None));
        assert_eq!(y, wild_hour(seed, Some(1 + seed % 5)));
    }
}

#[test]
fn damaged_bytes_never_panic() {
    let (mut r, now) = stolen();
    r.admit(now, RAID, raider(1)).unwrap();
    r.strike_wall(rules(), now, raider(1), WALL, US, wall(true, 0)).unwrap();
    r.fill_sack(rules(), now, raider(1), US, 5, true).unwrap();
    let bait = Beating { player: raider(1), trick: Trick::Bait {}, on: tool(60, Tool::Dogs {}) };
    r.beat(rules(), now, bait).unwrap();
    r.notice(rules(), now, raider(1), tool(61, Tool::Bell {}), Sign::Blow, None).unwrap();
    let mut bytes = vec![];
    r.write(&mut bytes);
    let mut rng = Rng::new(1, "damage");
    let mut read = 0;
    for _ in 0..50_000 {
        let mut b = bytes.clone();
        for _ in 0..1 + rng.below(3) {
            let i = rng.below(b.len() as u64) as usize;
            // Sometimes a whole number becomes as large as it can be.
            if rng.below(3) == 0 {
                b.splice(i..=i, [255, 255, 255, 255, 255, 255, 255, 255, 255, 1]);
            } else {
                b[i] = rng.below(256) as u8;
            }
        }
        if let Ok(mut r) = Raids::read(now, &mut Reader::new(&b)) {
            read += 1;
            r.tick(rules(), now + 1, &all(), &machine);
            let later = now + 30 * S;
            let _ = r.strike_wall(rules(), later, raider(1), WALL, US, wall(true, 0));
            let _ = r.fill_sack(rules(), later, raider(1), US, 5, true);
            let _ = r.beat(rules(), later, bait);
            let _ = r.go_home(rules(), later, raider(1));
            let _ = r.leave(rules(), later, raider(0));
            r.tick(rules(), later, &all(), &machine);
            // Everything ends, whatever the file said.
            let end = now + 8 * 3600 * S;
            r.tick(rules(), end, &all(), &machine);
            assert!(!r.parts_locked(US) && r.raids.is_empty());
            let next = r.over.map_or(1, |hour| hour.wrapping_add(1));
            r.hour_ahead(end, next, end + START).unwrap();
        }
    }
    assert!(read > 1000);
}

#[test]
fn numbers_that_would_overflow_are_refused() {
    let with = |name: &str, value| {
        let mut c = content().clone();
        c.balance.insert(name.into(), value);
        Rules::read(&c)
    };
    for name in ["raid_ram_health_4", "raid_wall_fed_pct", "raid_upkeep_pct_at_320", "raid_pull_least_pct"] {
        assert_eq!(with(name, 10_001), Err(name.into()));
    }
    // A raid that opened a little late could never count.
    assert!(with("raid_present_seconds", 3541).is_err() && with("raid_present_seconds", 3540).is_ok());
    let starved = Rules { hunger: 7_000_000_000, ..rules().clone() };
    let mut w = Walls::new();
    w.eat(&starved, WALL, &vec![(ItemId(1), u32::MAX)], u64::MAX, u64::MAX, |_| true);
    assert_eq!(w.health(&starved, Some(WALL), u32::MAX), u32::MAX);
}

#[test]
fn a_slow_world_is_nobodys_fault() {
    // Everybody is there all the time, but the world only manages 40 of the 60 minutes.
    let mut r = raided();
    let now = START + 2400 * S;
    assert_eq!(play(&mut r, START, now, &all()), []);
    let out = r.close(rules(), now, RAID, false, &all()).unwrap();
    assert_eq!(out, [Outcome::RaidEnded { raid: RAID, team: US, counted: true }]);
}

#[test]
fn a_running_raid_survives_new_numbers() {
    let mut r = raided();
    let now = START + 2400 * S;
    play(&mut r, START, now, &all());
    let mut bytes = Vec::new();
    r.write(&mut bytes);
    // Reading knows nothing of the content, so a change there can't make a save unreadable.
    assert_eq!(Raids::read(now, &mut Reader::new(&bytes)).unwrap(), r);
}

#[test]
fn a_carrier_hit_at_the_very_end_does_not_get_out() {
    let (mut r, _) = stolen();
    r.hit(END - 10 * S, raider(0));
    assert!(r.leave(rules(), END - 5 * S, raider(0)).is_err());
    assert!(r.tick(rules(), END, &all(), &machine).contains(&back()));
}

#[test]
fn a_very_long_raid_can_be_saved() {
    let long = Rules { length: 14_400 * S, present: 10_800 * S, ..rules().clone() };
    let mut r = signed();
    r.open(&long, START, opening(RAID, Side::Raided {}), &all()).unwrap();
    let now = START + 10_800 * S;
    (START..=now).step_by(S as usize).for_each(|t| drop(r.tick(&long, t, &all(), &machine)));
    let mut bytes = Vec::new();
    r.write(&mut bytes);
    assert_eq!(Raids::read(now, &mut Reader::new(&bytes)).unwrap(), r);
}

#[test]
fn who_attacks_the_base_is_told_once() {
    let told = |out: Vec<Outcome>| out.iter().filter(|o| matches!(o, Outcome::Attacked { .. })).count();
    // Sixty blows, also with a trip home in between.
    let mut r = raided();
    r.admit(START, RAID, raider(0)).unwrap();
    let strong = WallNow { health: 1_000_000, fed: true, guards: 0 };
    for n in 1..=60 {
        if n == 30 {
            r.leave(rules(), START + n * S, raider(0)).unwrap();
            r.admit(START + n * S, RAID, raider(0)).unwrap();
        }
        assert_eq!(told(r.tick(rules(), START + n * S, &all(), &machine)), 0);
        r.strike_wall(rules(), START + n * S, raider(0), WALL, US, strong).unwrap();
    }
    assert_eq!(told(r.tick(rules(), START + 60 * S, &all(), &machine)), 1);
    assert_eq!(told(r.tick(rules(), START + 61 * S, &all(), &machine)), 0);
    // A base without walls: half a sack counts, a handful doesn't.
    for (value, times) in [(4499, 0), (4500, 1)] {
        let mut r = raided();
        r.admit(START, RAID, raider(0)).unwrap();
        r.fill_sack(rules(), START, raider(0), US, value, true).unwrap();
        assert_eq!(told(r.tick(rules(), START + 1, &all(), &machine)), times);
    }
}

#[test]
fn a_wall_is_climbed_again_and_again_but_not_with_a_key_part() {
    let climb = |n| Beating { player: raider(n), trick: Trick::Hook {}, on: tool(60, Tool::Wall {}) };
    let (mut r, now) = stolen();
    assert_eq!(r.beat(rules(), now, climb(0)), Err(Refusal::Busy {}), "both arms are full");
    let mut r2 = raided();
    r2.admit(START, RAID, raider(1)).unwrap();
    for start in [START, START + 6 * S] {
        r2.beat(rules(), start, climb(1)).unwrap();
        assert_eq!(r2.tick(rules(), start + 6 * S - 1, &all(), &machine), []);
        let up = Outcome::ToolBeaten { raid: RAID, player: raider(1), tool: EntityId(60), until: start + 6 * S };
        assert_eq!(r2.tick(rules(), start + 6 * S, &all(), &machine), [up]);
        assert!(r2.works(start + 6 * S, EntityId(60)));
    }
}

#[test]
fn a_tool_that_is_struck_down_works_again_after_the_raid() {
    let mut r = raided();
    r.struck_down(Standing { owner: TeamId(US.0 + 1), ..tool(60, Tool::Clockwork {}) });
    assert!(r.works(START, EntityId(60)), "only in a raid on its team");
    r.struck_down(tool(60, Tool::Clockwork {}));
    assert!(!r.works(END - 1, EntityId(60)));
    r.tick(rules(), END, &all(), &machine);
    assert!(r.works(END, EntityId(60)));
}

fn tool(id: u32, tool: Tool) -> Standing {
    Standing { id: EntityId(id), tool, site: SiteId(4), owner: US }
}
const SEEN: fn(u64) -> Sign = |m| Sign::Seen { mm: m * 1000, raiders: 2 };
const NEAR: fn(u64) -> Sign = |m| Sign::Near { mm: m * 1000, soft: false };

#[test]
fn every_alarm_notices_its_own_thing() {
    let bell = tool(60, Tool::Bell {});
    let all = [tool(61, Tool::Tripwire {}), tool(62, Tool::Geese {}), bell, tool(63, Tool::Mirror {})];
    let soft = |m: u64| Sign::Near { mm: m * 1000, soft: true };
    for (sign, who) in [
        (Sign::Through, vec![61]),
        (Sign::Blow, vec![60]),
        (NEAR(12), vec![62]),
        (NEAR(13), vec![]),
        (soft(4), vec![]),
        (soft(3), vec![62]),
        (SEEN(150), vec![63]),
        (SEEN(151), vec![]),
    ] {
        let mut r = raided();
        // Nobody hears what is no raider here.
        assert!(all.iter().all(|t| r.notice(rules(), START, raider(0), *t, sign, None).is_none()));
        r.admit(START, RAID, raider(0)).unwrap();
        let rang: Vec<_> =
            all.iter().filter_map(|t| r.notice(rules(), START, raider(0), *t, sign, None)).map(|a| a.tool.0).collect();
        assert_eq!(rang, who, "{sign:?}");
    }
    // Only the bell carries to another world, and with it what the mirror sees.
    let mut r = raided();
    r.admit(START, RAID, raider(0)).unwrap();
    let mut mirror = |now, bell| r.notice(rules(), now, raider(0), all[3], SEEN(100), bell);
    let seen = Alarm { tool: EntityId(63), site: Some(SiteId(4)), raiders: Some(2), across: false };
    assert_eq!(mirror(START, None), Some(seen));
    assert_eq!(mirror(START + 30 * S - 1, None), None);
    assert_eq!(mirror(START + 30 * S, Some(bell.id)), Some(Alarm { across: true, ..seen }));
    // Another team's tools are none of this raid's business.
    let theirs = Standing { owner: TeamId(9), ..bell };
    assert_eq!(r.notice(rules(), START, raider(0), theirs, Sign::Blow, None), None);
}

#[test]
fn every_tool_can_be_beaten_once_the_work_is_done() {
    let kinds = [
        (Tool::Tripwire {}, Trick::Cutters {}, None),
        (Tool::Bell {}, Trick::Felt {}, None),
        (Tool::Mirror {}, Trick::Smoke {}, Some(60)),
        (Tool::Dogs {}, Trick::Bait {}, Some(90)),
        (Tool::Portcullis {}, Trick::Wedge {}, None),
        (Tool::Clockwork {}, Trick::Key {}, None),
        (Tool::FalseHeart {}, Trick::Touchstone {}, None),
    ];
    for (kind, trick, lasts) in kinds {
        let on = tool(60, kind);
        let by = Beating { player: raider(0), trick, on };
        let mut r = raided();
        assert!(r.beat(rules(), START, by).is_err());
        r.admit(START, RAID, raider(0)).unwrap();
        for (other, ..) in kinds.iter().filter(|(k, ..)| *k != kind) {
            let wrong = Beating { on: tool(60, *other), ..by };
            assert_eq!(r.beat(rules(), START, wrong), Err(Refusal::NotPossibleHere {}));
        }
        // A hit breaks it off.
        r.beat(rules(), START, by).unwrap();
        assert_eq!(r.beat(rules(), START, by), Err(Refusal::Busy {}));
        r.hit(START + 1, raider(0));
        assert_eq!(r.tick(rules(), START + 4 * S, &all(), &machine), []);
        r.beat(rules(), START + 4 * S, by).unwrap();
        assert_eq!(r.tick(rules(), START + 8 * S - 1, &all(), &machine), []);
        let done = START + 8 * S;
        let until = lasts.map_or(END, |l| done + l * S);
        let beaten = Outcome::ToolBeaten { raid: RAID, player: raider(0), tool: on.id, until };
        assert_eq!(r.tick(rules(), done, &all(), &machine), [beaten]);
        assert!(!r.works(until - 1, on.id) && r.works(until, on.id));
        for sign in [Sign::Through, Sign::Blow, NEAR(1), SEEN(1)] {
            assert_eq!(r.notice(rules(), done, raider(0), on, sign, None), None);
        }
        // It is remembered in a save, and over when the raid is.
        let mut bytes = Vec::new();
        r.write(&mut bytes);
        assert_eq!(Raids::read(done, &mut Reader::new(&bytes)).unwrap(), r);
        r.tick(rules(), END, &all(), &machine);
        assert!(r.works(done, on.id));
    }
}

#[test]
fn dogs_follow_whoever_carries_the_part() {
    let dogs = tool(60, Tool::Dogs {});
    let (mut r, now) = stolen();
    assert_eq!(r.scent(now, dogs), Some(raider(0)));
    assert_eq!(r.scent(now, Standing { owner: TeamId(9), ..dogs }), None);
    r.beat(rules(), now, Beating { player: raider(0), trick: Trick::Bait {}, on: dogs }).unwrap();
    r.tick(rules(), now + 4 * S, &all(), &machine);
    assert_eq!((r.scent(now + 94 * S - 1, dogs), r.scent(now + 94 * S, dogs)), (None, Some(raider(0))));
    r.drop_part(now, raider(0), HERE).unwrap();
    assert_eq!(r.scent(now + 94 * S, dogs), None);
}

#[test]
fn hands_do_one_thing_at_a_time() {
    let mut r = raided();
    r.admit(START, RAID, raider(0)).unwrap();
    let by = Beating { player: raider(0), trick: Trick::Felt {}, on: tool(60, Tool::Bell {}) };
    let pull = |r: &mut Raids| r.steal(rules(), START, raider(0), EntityId(1), US, machine(EntityId(1)), 100);
    r.beat(rules(), START, by).unwrap();
    pull(&mut r).unwrap();
    assert_eq!(r.beat(rules(), START, by), Err(Refusal::Busy {}));
    assert_eq!(r.tick(rules(), START + 5 * S, &all(), &machine), []);
    assert!(r.works(START + 5 * S, EntityId(60)));
}

#[test]
fn a_false_heart_costs_time_and_tells_nothing_before() {
    let heart = tool(60, Tool::FalseHeart {});
    let mut r = raided();
    r.admit(START, RAID, raider(0)).unwrap();
    r.admit(START, RAID, raider(1)).unwrap();
    let real = r.steal(rules(), START, raider(1), EntityId(1), US, machine(EntityId(1)), 100);
    let begun = r.steal_false(rules(), START, raider(0), heart, 100);
    assert_eq!((real, begun), (Ok(()), Ok(())));
    assert_eq!(r.steal_false(rules(), START, raider(0), heart, 100), Err(Refusal::Busy {}));
    r.stop_pulling(raider(1));
    assert_eq!(r.tick(rules(), START + 90 * S - 1, &all(), &machine), []);
    let attacked = Outcome::Attacked { raid: RAID, player: raider(0) };
    let was = Outcome::WasFalse { raid: RAID, player: raider(0), machine: heart.id };
    assert_eq!(r.tick(rules(), START + 90 * S, &all(), &machine), [was, attacked]);
    assert_eq!(r.carries(raider(0)), None);
    // Everybody knows it now, and nothing is lost.
    assert_eq!(r.steal_false(rules(), START + 91 * S, raider(1), heart, 100), Err(Refusal::NoSuchThing {}));
    r.steal(rules(), START + 91 * S, raider(1), EntityId(1), US, machine(EntityId(1)), 100).unwrap();
    // While a part is out, or none may leave, a false heart refuses like a real machine.
    let (mut r, now) = stolen();
    r.admit(now, RAID, raider(1)).ok();
    let fake = r.steal_false(rules(), now, raider(1), heart, 100);
    assert_eq!(fake, r.steal(rules(), now, raider(1), EntityId(1), US, machine(EntityId(1)), 100));
    assert!(fake.is_err());
}

#[test]
fn a_portcullis_falls_when_a_part_is_pulled_at_its_site() {
    let gate = tool(60, Tool::Portcullis {});
    let here = |_| SiteId(4);
    let elsewhere = |_| SiteId(5);
    assert!(!raided().is_shut(START, gate, &here));
    let (mut r, now) = stolen();
    assert!(r.is_shut(now, gate, &here) && !r.is_shut(now, gate, &elsewhere));
    assert!(!r.is_shut(now, tool(60, Tool::Bell {}), &here));
    assert!(r.is_shut(now + 119 * S, gate, &here) && !r.is_shut(now + 121 * S, gate, &here));
    // Dropping the part and picking it up again doesn't shut it anew.
    r.drop_part(now + S, raider(0), HERE).unwrap();
    r.pick_up_part(now + 50 * S, raider(0)).unwrap();
    assert!(!r.is_shut(now + 121 * S, gate, &here));
    // A wedge opens it.
    r.beat(rules(), now + 50 * S, Beating { player: raider(0), trick: Trick::Wedge {}, on: gate }).unwrap();
    r.tick(rules(), now + 54 * S, &all(), &machine);
    assert!(!r.is_shut(now + 55 * S, gate, &here));
}

#[test]
fn the_homing_stone_takes_one_raider_home_and_no_loot() {
    let mut r = raided();
    for i in 0..2 {
        r.admit(START, RAID, raider(i)).unwrap();
    }
    r.go_home(rules(), START, raider(0)).unwrap();
    assert_eq!(r.go_home(rules(), START, raider(0)), Err(Refusal::Busy {}));
    // Any hit breaks it.
    r.hit(START + 5 * S, raider(0));
    assert_eq!(r.tick(rules(), START + 25 * S, &all(), &machine), []);
    r.go_home(rules(), START + 25 * S, raider(0)).unwrap();
    r.go_home(rules(), START + 25 * S, raider(1)).unwrap();
    let home = Outcome::WentHome { raid: RAID, player: raider(0) };
    assert_eq!(r.tick(rules(), START + 45 * S, &all(), &machine), [home]);
    // Once in a raid, and only one of them.
    assert_eq!(r.tick(rules(), START + 60 * S, &all(), &machine), []);
    assert_eq!(r.go_home(rules(), START + 60 * S, raider(1)), Err(Refusal::NotPossibleHere {}));
    // They live, so they may come back.
    r.admit(START + 200 * S, RAID, raider(0)).unwrap();
    // Not with a key part.
    let (mut r, now) = stolen();
    assert_eq!(r.go_home(rules(), now, raider(0)), Err(Refusal::NotPossibleHere {}));
}

#[test]
fn a_late_word_about_a_short_trip_still_counts() {
    // Out for a minute, attacks, comes home, goes out again for long. The other world tells
    // about an attack only once, and the word is on its way while the raider is at home.
    let mut r = signed();
    r.open(rules(), START, opening(RAID, Side::Raiding {}), &all()).unwrap();
    for i in 0..4 {
        r.cross(rules(), START, RAID, member(US, i), US).unwrap();
        r.home_again(rules(), START + 60 * S, member(US, i), true);
        r.attacked_there(rules(), RAID, member(US, i));
        r.cross(rules(), START + 180 * S, RAID, member(US, i), US).unwrap();
    }
    play(&mut r, START, END, &all());
    assert_eq!(r.speed_pct(rules(), US, 4), 110);
}

/// All four of a team are over there until the raid is over, and home hears of what they did only when they are back.
#[test]
fn news_that_comes_after_the_raid_still_counts() {
    let over = || {
        let mut r = signed();
        r.open(rules(), START, opening(RAID, Side::Raiding {}), &all()).unwrap();
        (0..4).for_each(|i| r.cross(rules(), START, RAID, member(US, i), US).unwrap());
        play(&mut r, START, END, &all());
        assert_eq!((r.bonus_left(US), r.late().len()), (Some((7, 3)), 1));
        r
    };
    let back = |r: &mut Raids, i: u32, attacked: bool| {
        if attacked {
            r.attacked_there(rules(), RAID, member(US, i));
        }
        r.home_again(rules(), END + 5 * S, member(US, i), true);
    };
    let mut r = over();
    (0..4).for_each(|i| back(&mut r, i, true));
    assert_eq!(r.bonus_left(US), Some((10, 3)));
    assert!(r.late().is_empty(), "nobody is left of whom there could be news");
    // Hearing it again or from a stranger changes nothing.
    let same = r.clone();
    r.attacked_there(rules(), RAID, member(US, 0));
    assert_eq!(r, same);
    // Nor does it bring anything when they only stood there.
    let mut r = over();
    (0..4).for_each(|i| back(&mut r, i, false));
    assert_eq!((r.bonus_left(US), r.late().len()), (Some((7, 3)), 0));

    // The other server was down for a day of play: the bonus is worth more, but lasts no longer.
    let mut r = over();
    r.day_played(US);
    let mut bytes = Vec::new();
    r.write(&mut bytes);
    let mut again = Raids::read(END, &mut Reader::new(&bytes)).unwrap();
    again.set_late(r.late().clone());
    assert_eq!(again, r);
    (0..4).for_each(|i| back(&mut again, i, true));
    assert_eq!(again.bonus_left(US), Some((10, 2)));
    // When it is over, it is over.
    let mut r = over();
    (0..3).for_each(|_| r.day_played(US));
    (0..4).for_each(|i| back(&mut r, i, true));
    assert_eq!(r.bonus_left(US), None);
}

#[test]
fn a_visitor_under_a_new_number_goes_on_where_they_were() {
    let mut r = raided();
    let strong = WallNow { health: 1_000_000, fed: true, guards: 0 };
    let blow = |r: &mut Raids, n: u64, who| r.strike_wall(rules(), START + n * S, who, WALL, US, strong).unwrap();
    r.admit(START, RAID, raider(0)).unwrap();
    for n in 0..40 {
        blow(&mut r, n, raider(0));
    }
    r.fill_sack(rules(), START, raider(0), US, 4000, false).unwrap();
    r.leave(rules(), START + 40 * S, raider(0)).unwrap();
    r.same_raider(RAID, raider(0), raider(1));
    r.admit(START + 200 * S, RAID, raider(1)).unwrap();
    assert_eq!(r.room_in_sack(rules(), raider(1)), 5000);
    for n in 200..219 {
        blow(&mut r, n, raider(1));
    }
    assert!(!r.has_attacked(rules(), RAID, raider(1)));
    blow(&mut r, 219, raider(1));
    assert!(r.has_attacked(rules(), RAID, raider(1)) && !r.has_attacked(rules(), RAID, raider(0)));
}

#[test]
fn the_bonus_never_falls_when_more_people_do_more() {
    for active in 1..=5u8 {
        for out in 0..=6u64 {
            for attacked in 0..=6u64 {
                let b = rules().bonus(active, out, attacked);
                assert!(b <= 10 && b <= rules().bonus(active, out + 1, attacked));
                assert!(b <= rules().bonus(active, out, attacked + 1));
            }
        }
    }
}

#[test]
fn a_touchstone_tells_only_when_the_work_is_done() {
    let real = Beating { player: raider(0), trick: Trick::Touchstone {}, on: tool(1, Tool::RealHeart {}) };
    let mut r = raided();
    r.admit(START, RAID, raider(0)).unwrap();
    for now in [START, START + 10 * S] {
        // The same answers as at a false heart, and no machine is out of order afterwards.
        assert_eq!(r.beat(rules(), now, real), Ok(()));
        assert_eq!(r.tick(rules(), now + 4 * S - 1, &all(), &machine), []);
        let was = Outcome::WasReal { raid: RAID, player: raider(0), machine: EntityId(1) };
        assert_eq!(r.tick(rules(), now + 4 * S, &all(), &machine), [was]);
        assert!(r.works(now + 4 * S, EntityId(1)));
    }
}

#[test]
fn a_pulled_part_leaves_the_work_of_others_alone() {
    let mut r = raided();
    for i in 0..3 {
        r.admit(START, RAID, raider(i)).unwrap();
    }
    let gate = tool(60, Tool::Portcullis {});
    r.steal(rules(), START, raider(0), EntityId(1), US, machine(EntityId(1)), 100).unwrap();
    r.go_home(rules(), START + 70 * S, raider(2)).unwrap();
    r.beat(rules(), START + 86 * S, Beating { player: raider(1), trick: Trick::Wedge {}, on: gate }).unwrap();
    // All three are done in the same tick.
    let out = r.tick(rules(), START + 90 * S, &all(), &machine);
    assert!(out.contains(&Outcome::WentHome { raid: RAID, player: raider(2) }));
    assert!(out.contains(&Outcome::ToolBeaten { raid: RAID, player: raider(1), tool: gate.id, until: END }));
    assert_eq!(r.carries(raider(0)), Some(part(1)));
}

#[test]
fn the_gate_stays_shut_when_the_part_is_gone_and_opens_when_it_is_back() {
    let gate = tool(60, Tool::Portcullis {});
    let here = |_| SiteId(4);
    let (mut r, now) = stolen();
    assert_eq!(r.leave(rules(), now + S, raider(0)), Ok(Some(part(1))));
    assert!(r.is_shut(now + 119 * S, gate, &here) && !r.is_shut(now + 120 * S, gate, &here));
    let (mut r, now) = stolen();
    r.drop_part(now, raider(0), HERE).unwrap();
    r.rescue_part(US).unwrap();
    assert!(!r.is_shut(now + S, gate, &here));
}

#[test]
fn goods_from_an_open_mine_are_no_attack_on_the_base() {
    for at_base in [false, true] {
        let mut r = raided();
        r.admit(START, RAID, raider(0)).unwrap();
        r.fill_sack(rules(), START, raider(0), US, 9000, at_base).unwrap();
        assert_eq!(r.tick(rules(), START + 1, &all(), &machine).len(), usize::from(at_base));
    }
}

/// The server was down for hours. What was agreed before is void, and the next hour comes.
#[test]
fn an_hour_that_was_slept_through() {
    let mut r = Raids::new();
    r.hour_ahead(0, HOUR, START).unwrap();
    r.sign_up(rules(), 0, member(US, 0), HOUR, asking()).unwrap();
    assert_eq!(r.hour_ahead(10, HOUR + 5, 10 + START), Ok(vec![Outcome::NoRaid { team: US, hour: HOUR }]));
    assert_eq!(r.next_hour(), Some((HOUR + 5, 10 + START)));
    assert!(!r.parts_locked(US));
    assert_eq!(r.hour_ahead(10, HOUR, 10 + START), Err(Refusal::Invalid {}), "the clock was set back");
}

/// The hour has passed, the world has forgotten it, and then somebody sets the clock back.
#[test]
fn no_hour_comes_twice() {
    let mut r = Raids::new();
    r.hour_ahead(0, HOUR, START).unwrap();
    let late = START + rules().opens_within;
    r.tick(rules(), late, &all(), &|_| None);
    assert_eq!((r.next_hour(), r.is_over(HOUR)), (None, true));
    assert_eq!(r.hour_ahead(late, HOUR, late + S), Err(Refusal::Invalid {}));
    assert_eq!(r.hour_ahead(late, HOUR - 24, late + S), Err(Refusal::Invalid {}));
    let mut wrong = r.clone();
    wrong.over = Some(HOUR + 25);
    assert_eq!(wrong.hour_ahead(late, HOUR, late + S), Ok(vec![]), "a clock that was days ahead");
    assert_eq!(r.hour_ahead(late, HOUR + 1, late + START), Ok(vec![]));
}

#[test]
fn whoever_was_never_let_in_over_there_earns_nothing_for_their_team() {
    let mut r = signed();
    r.open(rules(), START, opening(RAID, Side::Raiding {}), &all()).unwrap();
    (0..4).for_each(|i| r.cross(rules(), START, RAID, member(US, i), US).unwrap());
    play(&mut r, START, END, &all());
    assert_eq!(r.bonus_left(US), Some((7, 3)));
    r.never_went(rules(), END + S, member(US, 0));
    let three = r.bonus_left(US);
    assert!(three < Some((7, 3)), "{three:?}");
    r.never_went(rules(), END + S, member(US, 0));
    assert_eq!(r.bonus_left(US), three, "hearing it again changes nothing");
    (1..4).for_each(|i| r.never_went(rules(), END + 2 * S, member(US, i)));
    assert_eq!(r.bonus_left(US), None);
    assert!(r.late().is_empty());
}

/// Somebody who plays alone.
struct Alone;
impl People for Alone {
    fn active(&self, _: TeamId) -> u8 {
        1
    }
    fn online(&self, _: TeamId) -> u8 {
        1
    }
    fn is_online(&self, player: PlayerId, team: TeamId) -> bool {
        member(team, 0) == player
    }
}

#[test]
fn a_bigger_team_carries_no_more_from_somebody_alone_and_they_are_back_sooner() {
    let mut r = signed();
    r.open(rules(), START, opening(RAID, Side::Raided {}), &Alone).unwrap();
    let sack = rules().sack_value[2];
    r.admit(START, RAID, raider(0)).unwrap();
    r.fill_sack(rules(), START, raider(0), US, sack - 10, true).unwrap();
    r.leave(rules(), START, raider(0)).unwrap();
    // One at a time may be there, so they take turns. Together it is one sackful.
    r.admit(START, RAID, raider(1)).unwrap();
    assert_eq!(r.room_in_sack(rules(), raider(1)), 10);
    assert_eq!(r.fill_sack(rules(), START, raider(1), US, 11, true), Err(Refusal::NoRoom {}));
    r.fill_sack(rules(), START, raider(1), US, 10, true).unwrap();
    assert_eq!(r.back_on_feet(rules(), START, US), START + rules().defender_out / 2);
    assert_eq!(raided().back_on_feet(rules(), START, US), START + rules().defender_out);
}
