//! Raid hours in the world: two teams sign up, are bound, get their raids and what they bring.

mod common;

use common::*;
use ff_api::*;
use ff_base::{STEPS_PER_TICK, TICKS_PER_SECOND};
use ff_combat::BOW;
use ff_content::{Content, StageId};
use ff_world::World;

const HOUR: u32 = 500_000;
const SECOND: u32 = TICKS_PER_SECOND as u32;

/// Ada and Bea in team 0, Eve in team 1. A raid lasts a minute, sign-up closes ten seconds
/// before the hour, and everybody may raid from the start.
fn teams() -> (Game, [PlayerId; 3]) {
    teams_with(|_| {})
}
fn teams_with(change: impl FnOnce(&mut Content)) -> (Game, [PlayerId; 3]) {
    let mut c = easy_content(true);
    change(&mut c);
    for (id, value) in [
        ("raid_length_seconds", 60),
        ("raid_present_seconds", 30),
        ("raid_sign_up_closes_seconds", 10),
        ("raid_opens_within_seconds", 5),
        ("raid_first_stage", 1),
        ("raid_first_played_hours", 0),
        ("away_body_seconds", 5),
    ] {
        assert!(c.balance.insert(id.into(), value).is_some(), "{id} is not in the balance files");
    }
    let mut g = Game::new(c);
    let bea = g.join("Bea", 0);
    let eve = g.join("Eve", 1);
    let ada = g.me;
    seconds(&mut g, 1);
    g.w.take_events();
    (g, [ada, bea, eve])
}

fn server(w: &mut World, command: ServerCommand) -> Result<(), Refusal> {
    act(w, &Command::Server { command }).map(|_| ())
}
fn hour_ahead(g: &mut Game) {
    server(&mut g.w, ServerCommand::HourAhead { hour: HOUR, in_ticks: 20 * SECOND }).unwrap();
}
fn sign_up(g: &mut Game, player: PlayerId) -> Result<(), Refusal> {
    g.try_as(player, PlayerCommand::SignUp { hour: HOUR })
}
fn opens(raid: u64, team: u16, side: RaidSide) -> ServerCommand {
    ServerCommand::RaidOpens { raid, hour: HOUR, team: TeamId(team), side, raiders: 2 }
}
fn seconds(g: &mut Game, n: u32) {
    g.run(n * SECOND * STEPS_PER_TICK as u32);
}
/// What the teams were told since the last time.
fn told(g: &mut Game) -> Vec<(u16, Event)> {
    let team = |(audience, event)| match audience {
        Audience::Team { team } => Some((team.0, event)),
        _ => None,
    };
    g.w.take_events_with_audience().into_iter().filter_map(team).collect()
}
/// Both teams are bound and the hour has begun.
fn at_the_hour(g: &mut Game, [ada, bea, eve]: [PlayerId; 3]) {
    hour_ahead(g);
    [ada, bea, eve].into_iter().for_each(|p| sign_up(g, p).unwrap());
    seconds(g, 20);
    g.w.take_events();
}

const RAIDING: RaidSide = RaidSide::Raiding {};
const RAIDED: RaidSide = RaidSide::Raided {};

#[test]
fn two_teams_have_their_raid_hour() {
    let (mut g, [ada, bea, eve]) = teams();
    hour_ahead(&mut g);
    sign_up(&mut g, ada).unwrap();
    assert_eq!(told(&mut g), [(0, Event::SignedUp { hour: HOUR, agreed: 1, needed: 2 })]);
    assert_eq!(sign_up(&mut g, ada), Err(Refusal::Busy {}), "once is enough");
    sign_up(&mut g, bea).unwrap();
    assert_eq!(told(&mut g), [(0, Event::SignedUp { hour: HOUR, agreed: 2, needed: 2 })]);
    sign_up(&mut g, eve).unwrap();
    assert_eq!(told(&mut g), [(1, Event::SignedUp { hour: HOUR, agreed: 1, needed: 1 })]);

    seconds(&mut g, 11);
    let bound = Event::SignUpClosed { hour: HOUR, enough: true };
    assert_eq!(told(&mut g), [(0, bound.clone()), (1, bound)]);
    assert_eq!(server(&mut g.w, opens(1, 0, RAIDING)), Err(Refusal::Invalid {}), "the hour has not begun");

    // Team 0 raids somebody and is raided itself; team 1 only goes out.
    seconds(&mut g, 9);
    for (raid, team, side) in [(1, 0, RAIDING), (2, 0, RAIDED), (3, 1, RAIDING)] {
        server(&mut g.w, opens(raid, team, side)).unwrap();
        assert_eq!(g.w.take_events(), [Event::RaidStarted { raid, side }]);
        assert_eq!(server(&mut g.w, opens(raid, team, side)), Err(Refusal::Busy {}), "said twice");
    }
    seconds(&mut g, 59);
    assert_eq!(told(&mut g), []);
    seconds(&mut g, 1);
    let ended = |raid, counted| Event::RaidEnded { raid, counted };
    assert_eq!(told(&mut g), [(0, ended(1, true)), (0, ended(2, true)), (1, ended(3, true))]);
    let late = ServerCommand::RaidCloses { raid: 1, called_off: false };
    assert_eq!(server(&mut g.w, late), Err(Refusal::NoSuchThing {}), "it has ended by itself");
}

#[test]
fn only_enough_who_are_there_bind_a_team() {
    let (mut g, [ada, bea, eve]) = teams();
    assert_eq!(sign_up(&mut g, ada), Err(Refusal::Invalid {}), "no hour is ahead");
    hour_ahead(&mut g);
    assert_eq!(g.try_as(ada, PlayerCommand::SignUp { hour: HOUR + 1 }), Err(Refusal::Invalid {}));
    for player in [ada, bea, eve] {
        sign_up(&mut g, player).unwrap();
    }
    told(&mut g);
    // Bea goes, and Eve thinks better of it.
    g.w.apply(&leave(bea)).unwrap();
    g.try_as(eve, PlayerCommand::CancelSignUp {}).unwrap();
    assert_eq!(told(&mut g), [(1, Event::SignedUp { hour: HOUR, agreed: 0, needed: 1 })]);
    assert_eq!(g.try_as(eve, PlayerCommand::CancelSignUp {}), Err(Refusal::NoSuchThing {}));
    seconds(&mut g, 11);
    assert_eq!(told(&mut g), [(0, Event::SignUpClosed { hour: HOUR, enough: false })]);
    assert_eq!(sign_up(&mut g, eve), Err(Refusal::NotPossibleHere {}), "too late");
    seconds(&mut g, 9);
    assert_eq!(server(&mut g.w, opens(1, 0, RAIDING)), Err(Refusal::NotPossibleHere {}));
    assert_eq!(server(&mut g.w, opens(1, 5, RAIDING)), Err(Refusal::NoSuchThing {}), "no such team");
}

/// With the numbers of the game a new team can't raid yet.
#[test]
fn new_teams_are_left_alone() {
    let mut g = Game::new(real_content());
    server(&mut g.w, ServerCommand::HourAhead { hour: HOUR, in_ticks: 1000 * SECOND }).unwrap();
    let me = g.me;
    assert_eq!(sign_up(&mut g, me), Err(Refusal::NotUnlocked {}));
}

#[test]
fn nobody_is_found_or_the_lobby_is_silent() {
    let (mut g, all) = teams();
    at_the_hour(&mut g, all);
    server(&mut g.w, ServerCommand::NoRaid { team: TeamId(0), hour: HOUR }).unwrap();
    assert_eq!(told(&mut g), [(0, Event::NoRaid { hour: HOUR })]);
    let again = ServerCommand::NoRaid { team: TeamId(0), hour: HOUR };
    assert_eq!(server(&mut g.w, again), Err(Refusal::NotPossibleHere {}));
    seconds(&mut g, 6);
    assert_eq!(told(&mut g), [(1, Event::NoRaid { hour: HOUR })]);
    // The next hour can come.
    server(&mut g.w, ServerCommand::HourAhead { hour: HOUR + 1, in_ticks: 20 * SECOND }).unwrap();
}

#[test]
fn a_raid_that_is_called_off_counts_for_nothing() {
    let (mut g, all) = teams();
    at_the_hour(&mut g, all);
    server(&mut g.w, opens(1, 0, RAIDED)).unwrap();
    seconds(&mut g, 40);
    told(&mut g);
    server(&mut g.w, ServerCommand::RaidCloses { raid: 1, called_off: true }).unwrap();
    assert_eq!(told(&mut g), [(0, Event::RaidEnded { raid: 1, counted: false })]);
    assert!(!g.w.raids().is_raided(TeamId(0)));
}

/// A wall that is taken down and built again would be whole at once.
#[test]
fn walls_stay_as_they_are_during_a_raid() {
    let (mut g, all) = teams();
    g.conjure(&["plank", "peg", "rope", "iron_bar", "nail", "timber_beam", "iron_strap"]);
    let (x, z) = (g.pos().x, g.pos().z);
    let wall = g.place("timber_wall", x, z + 6000, 0);
    at_the_hour(&mut g, all);
    server(&mut g.w, opens(1, 0, RAIDED)).unwrap();
    assert_eq!(g.try_place("timber_wall", x, z - 6000, 0), Err(Refusal::Busy {}));
    assert_eq!(g.attempt(PlayerCommand::Remove { entity: wall }), Err(Refusal::Busy {}));
    let chest = g.place("chest", x + 5000, z, 0);
    let both = PlayerCommand::RemoveMany { entities: Marked::new(&[chest, wall]).unwrap() };
    assert_eq!(g.attempt(both), Err(Refusal::Busy {}));
    g.act(PlayerCommand::Remove { entity: chest }); // the factory goes on
    server(&mut g.w, ServerCommand::RaidCloses { raid: 1, called_off: false }).unwrap();
    g.place("timber_wall", x, z - 6000, 0);
    g.act(PlayerCommand::Remove { entity: wall });
    g.assert_balanced();
}

/// Nobody hides a key part from the raiders after signing up.
#[test]
fn key_parts_stay_where_they_are_after_signing_up() {
    let mut part = String::new();
    let (mut g, [ada, ..]) = teams_with(|c| {
        let bench = c.find_machine("shaping_bench").unwrap();
        let first = c.stages.iter().position(|s| s.order == 1).unwrap();
        let tier = &mut c.machines[usize::from(bench.0)].tiers[0];
        tier.stage = StageId(first as u16);
        let item = tier.key_part.unwrap();
        part = c.item(item).unwrap().id.clone();
    });
    g.conjure(&["plank", "iron_bar", "steel_frame", "iron_strap", "brick_panel", &part]);
    let (x, z) = (g.pos().x, g.pos().z);
    let [plain, better, whole] = [-5000, 0, 5000].map(|at| g.place("shaping_bench", x + at, z + 6000, 0));
    let item = g.item(&part);
    let put = |machine| PlayerCommand::PlacePart { machine, item };
    g.act(PlayerCommand::Upgrade { entity: better });
    g.act(PlayerCommand::Upgrade { entity: whole });
    g.act(put(whole));

    hour_ahead(&mut g);
    let team = g.w.players().get(ada).unwrap().team;
    assert_ne!(g.w.raid_news(team).hour, 0);
    sign_up(&mut g, ada).unwrap();
    let news = g.w.raid_news(team);
    assert_eq!((news.agreed, news.closed, news.raided), (vec![ada], false, false));
    for refused in [PlayerCommand::Upgrade { entity: plain }, put(better), PlayerCommand::Remove { entity: whole }] {
        assert_eq!(g.attempt(refused), Err(Refusal::Busy {}));
    }
    let all = PlayerCommand::RemoveMany { entities: Marked::new(&[plain, whole]).unwrap() };
    assert_eq!(g.attempt(all), Err(Refusal::Busy {}));
    g.act(PlayerCommand::Remove { entity: plain }); // there is no part in it, nor a place for one
    g.act(PlayerCommand::CancelSignUp {});
    g.act(put(better));
    g.act(PlayerCommand::Remove { entity: whole });
    g.assert_balanced();
}

/// Leaving the game doesn't save anybody from the raiders.
#[test]
fn bodies_stay_during_a_raid() {
    let (mut g, all) = teams();
    let [_, bea, eve] = all;
    at_the_hour(&mut g, all);
    server(&mut g.w, opens(1, 0, RAIDED)).unwrap();
    [bea, eve].into_iter().for_each(|p| assert!(g.w.apply(&leave(p)).is_ok()));
    let stands = |g: &Game, player| g.w.bodies().any(|(id, _)| id == player);
    seconds(&mut g, 6);
    assert!(stands(&g, bea) && !stands(&g, eve), "only team 0 is raided");
    seconds(&mut g, 55);
    assert!(!stands(&g, bea), "the raid is over");
}

/// Agreeing, being counted and then leaving before the hour doesn't help either.
#[test]
fn bodies_stay_from_the_end_of_sign_up() {
    let (mut g, [ada, bea, _]) = teams();
    hour_ahead(&mut g);
    [ada, bea].into_iter().for_each(|p| sign_up(&mut g, p).unwrap());
    seconds(&mut g, 11);
    g.w.apply(&leave(bea)).unwrap();
    let stands = |g: &Game| g.w.bodies().any(|(id, _)| id == bea);
    seconds(&mut g, 9);
    assert!(stands(&g), "bound, and longer away than bodies usually stay");
    seconds(&mut g, 6);
    assert!(!stands(&g), "no raid came");
}

/// A world that is saved and loaded at any moment goes on like one that never stopped.
#[test]
fn a_raid_hour_lives_through_saves() {
    let script = |w: &mut World, second: u32, [ada, bea, eve]: [PlayerId; 3]| {
        let hour_ahead = ServerCommand::HourAhead { hour: HOUR, in_ticks: 20 * SECOND };
        let sign_up = |player| Command::Player { player, command: PlayerCommand::SignUp { hour: HOUR } };
        let server = |command| Command::Server { command };
        let commands = match second {
            1 => vec![server(hour_ahead)],
            2 => vec![sign_up(ada), sign_up(eve)],
            4 => vec![sign_up(bea)],
            22 => vec![server(opens(1, 0, RAIDING)), server(opens(2, 1, RAIDED))],
            30 => vec![leave(eve)],
            60 => vec![server(ServerCommand::RaidCloses { raid: 2, called_off: false })],
            _ => vec![],
        };
        for command in commands {
            w.apply(&command).unwrap_or_else(|e| panic!("{command:?}: {e:?}"));
        }
        (0..SECOND * STEPS_PER_TICK as u32).for_each(|_| w.advance());
    };
    let (g, all) = teams();
    let mut worlds = [g.w.clone(), g.w];
    for second in 0..90 {
        for w in &mut worlds {
            script(w, second, all);
        }
        worlds[1] = loaded(&worlds[1], &worlds[1].sections()).unwrap();
        assert!(worlds[0].sections() == worlds[1].sections(), "second {second}");
    }
    assert!(!worlds[0].raids().is_raided(TeamId(1)));
}

/// Raids of teams that this world doesn't know.
#[test]
fn forged_saves_are_refused() {
    let (mut g, all) = teams();
    at_the_hour(&mut g, all);
    let raids = g.w.sections().into_iter().find(|s| s.id == 9).unwrap();
    let mut other = world((*g.w.content().clone()).clone());
    other.apply(&started(1)).unwrap();
    let mut forged = other.sections();
    assert!(loaded(&other, &forged).is_ok());
    *forged.iter_mut().find(|s| s.id == 9).unwrap() = raids;
    assert!(loaded(&other, &forged).is_err());
}

/// Raids between teams of this world, with the server saying only which hour begins.
mod here {
    use super::*;
    use ff_animals::carts::Phase;
    use ff_base::Pos;
    use ff_content::{Content, Flow, Habit, ItemId, StageId, Stat};
    use ff_terrain::{Map, Pack};
    use std::sync::Arc;

    /// Ten minutes, walls that a few blows break, and sacks for forty planks.
    fn at_war(names: &[(&str, u16)]) -> (Game, Vec<PlayerId>) {
        at_war_with(names, |_| {})
    }
    fn at_war_with(names: &[(&str, u16)], more: impl FnOnce(&mut Content)) -> (Game, Vec<PlayerId>) {
        at_war_on(names, more, |_| {})
    }
    fn at_war_on(
        names: &[(&str, u16)],
        more: impl FnOnce(&mut Content),
        land: impl FnOnce(&mut Pack),
    ) -> (Game, Vec<PlayerId>) {
        at_war_over(names, more, |c| {
            let mut pack = Pack::read(&with_a_third_home(c).to_pack()).unwrap();
            land(&mut pack);
            Map::new(c, pack).unwrap()
        })
    }
    fn at_war_over(
        names: &[(&str, u16)],
        more: impl FnOnce(&mut Content),
        map: impl FnOnce(&Content) -> Map,
    ) -> (Game, Vec<PlayerId>) {
        let mut c = easy_content(true);
        let plank = c.item(c.find_item("plank").unwrap()).unwrap().value;
        for (id, value) in [
            ("raid_length_seconds", 600),
            ("raid_present_seconds", 30),
            ("raid_sign_up_closes_seconds", 10),
            ("raid_opens_within_seconds", 5),
            ("raid_first_stage", 1),
            ("raid_first_played_hours", 0),
            ("raid_ram_health_1", 400),
            ("raid_cross_wait_seconds", 30),
            ("raid_no_cross_after_hit_seconds", 80),
            ("raid_defender_out_seconds", 30),
            ("raid_sack_value_stage_1", 40 * plank),
        ] {
            assert!(c.balance.insert(id.into(), value.into()).is_some(), "{id} is not in the balance files");
        }
        more(&mut c);
        let map = map(&c);
        let mut w = World::new(Arc::new(c), Arc::new(map), 7).unwrap();
        w.apply(&started(1)).unwrap();
        let me = w.apply(&join("Ada", 0)).unwrap().unwrap();
        let mut g = Game { w, me };
        let mut all = vec![me];
        all.extend(names.iter().map(|(name, team)| g.join(name, *team)));
        seconds(&mut g, 1);
        (g, all)
    }
    fn with_a_third_home(c: &Content) -> Map {
        let mut pack = Pack::read(&Map::test_map(c).to_pack()).unwrap();
        let mut third = pack.sites[0].clone();
        (third.x, third.z) = (0, 60_000);
        pack.sites.push(third);
        pack.starts.push(2);
        let start = pack.sites[usize::from(pack.starts[0])].clone();
        pack.places.push(ff_terrain::Place { kind: "ruin".into(), x: start.x, z: start.z });
        Map::new(c, pack).unwrap()
    }
    fn begin(g: &mut Game, all: &[PlayerId]) {
        hour_ahead(g);
        all.iter().for_each(|p| sign_up(g, *p).unwrap());
        seconds(g, 20);
        assert_eq!(g.w.raids().needs_match(g.w.tick()), Some(HOUR));
        g.w.take_events();
        server(&mut g.w, ServerCommand::MatchHere { hour: HOUR }).unwrap();
        assert_eq!(g.w.raids().needs_match(g.w.tick()), None);
        assert_eq!(server(&mut g.w, ServerCommand::MatchHere { hour: HOUR }), Err(Refusal::Invalid {}));
    }
    fn home(g: &Game, team: u16) -> Pos {
        g.w.map().start(TeamId(team))
    }
    fn go(g: &mut Game, player: PlayerId, x: i32, z: i32) {
        let me = std::mem::replace(&mut g.me, player);
        g.walk(x, z);
        g.me = me;
    }
    fn raiders(g: &Game) -> Vec<PlayerId> {
        g.w.raids().visitors().map(|(player, ..)| player).collect()
    }
    fn count(g: &Game, player: PlayerId, id: &str) -> u32 {
        g.w.players().get(player).unwrap().bag.count(g.item(id))
    }
    fn take(g: &mut Game, player: PlayerId, entity: EntityId, amount: u32) -> Result<(), Refusal> {
        let item = g.item("plank");
        g.try_as(player, PlayerCommand::Take { entity, item, amount })
    }

    /// Runs east until the guest is off the raided land and so gone.
    fn walk_home(g: &mut Game, zed: PlayerId) {
        let east = Axis::new(127);
        let step = PlayerCommand::Move { right: east, forward: Axis::new(0), turn: 0, jump: false, sprint: true };
        g.try_as(zed, step).unwrap();
        for _ in 0..60 * 60 {
            if g.w.players().get(zed).is_none() {
                break;
            }
            g.run(1);
        }
        seconds(g, 1);
    }

    /// A lobby raid on team 0 by people of another world, at the hour.
    fn from_outside(g: &mut Game, all: &[PlayerId], raid: u64) {
        hour_ahead(g);
        all.iter().for_each(|p| sign_up(g, *p).unwrap());
        seconds(g, 20);
        server(&mut g.w, opens(raid, 0, RAIDED)).unwrap();
    }
    fn visits(g: &mut Game, raid: u64, number: u32, planks: u64) -> PlayerId {
        let trip = TripId { home: 9, epoch: 1, counter: number };
        let goods = [(g.item("plank"), planks)].into();
        let command = ServerCommand::VisitRaid { raid, name: "Zed".into(), trip, goods };
        act(&mut g.w, &Command::Server { command }).unwrap().unwrap()
    }

    /// With land that nobody starts on as well, for a second site.
    fn with_free_land(c: &Content) -> Map {
        let mut pack = Pack::read(&with_a_third_home(c).to_pack()).unwrap();
        let mut free = pack.sites[0].clone();
        (free.x, free.z) = (0, -60_000);
        pack.sites.push(free);
        Map::new(c, pack).unwrap()
    }
    /// Three teams at war in which a charcoal clamp is very loud.
    fn at_war_noisy() -> (Game, Vec<PlayerId>) {
        let loud = |c: &mut Content| {
            let clamp = c.find_machine("charcoal_clamp").unwrap();
            c.machines[usize::from(clamp.0)].loudness = 1500;
            c.machines[usize::from(clamp.0)].power_w = 0;
            let recipe = c.find_recipe("clamp_charcoal").unwrap();
            c.recipes[usize::from(recipe.0)].ticks = 40_000;
            c.balance.insert("noise_every_seconds".into(), 1);
        };
        at_war_over(&[("Eve", 1), ("Cid", 2)], loud, with_free_land)
    }
    /// The player builds a clamp there and sets it to work.
    fn noisy_clamp(g: &mut Game, player: PlayerId, x: i32, z: i32) {
        let me = std::mem::replace(&mut g.me, player);
        g.walk(x - 6000, z);
        g.conjure(&["wet_brick", "timber_beam", "oak_log", "clay"]);
        let entity = g.place("charcoal_clamp", x, z, 0);
        let recipe = g.recipe("clamp_charcoal");
        g.act(PlayerCommand::SetRecipe { entity, recipe: Some(recipe) });
        for (item, amount) in [("oak_log", 30), ("clay", 4)] {
            let item = g.item(item);
            g.act(PlayerCommand::Put { entity, item, amount });
        }
        g.me = me;
        seconds(g, 3);
    }

    #[test]
    fn the_louder_team_is_matched_first_and_every_team_still_raids_once() {
        let foes = |loud: bool| {
            let (mut g, all) = at_war_noisy();
            if loud {
                let at = home(&g, 1);
                noisy_clamp(&mut g, all[1], at.x + 6000, at.z);
            }
            begin(&mut g, &all);
            all.iter().map(|p| g.w.raid_sight(*p).unwrap().foes).collect::<Vec<_>>()
        };
        let (quiet, loud) = (foes(false), foes(true));
        assert!(quiet != loud, "{quiet:?}");
        for matched in [quiet, loud] {
            let mut all: Vec<String> = matched.concat();
            all.sort_unstable();
            all.dedup();
            assert_eq!(all.len(), 3, "{matched:?}");
        }
    }

    #[test]
    fn raiders_are_shown_the_way_to_the_loudest_site() {
        let shown = |loud: bool| {
            let (mut g, all) = at_war_noisy();
            let at = home(&g, 0);
            if loud {
                noisy_clamp(&mut g, all[0], at.x + 6000, at.z);
            } else {
                go(&mut g, all[0], at.x, at.z);
                g.conjure(&["plank", "peg", "nail"]);
                g.place("chest", at.x + 6000, at.z, 0);
            }
            go(&mut g, all[0], 0, -60_000);
            g.conjure(&["plank", "peg", "nail"]);
            g.place("chest", 6000, -60_000, 0);
            seconds(&mut g, 3);
            begin(&mut g, &all[..2]);
            g.w.raid_sight(all[1]).unwrap().attack.unwrap().land
        };
        // The new site lies nearer to the other start, but the home is the one that is heard.
        assert_eq!(shown(false), Some(Pos::new(0, 0, -60_000)));
        let (g, _) = at_war_noisy();
        assert_eq!(shown(true), Some(Pos::new(home(&g, 0).x, 0, home(&g, 0).z)));
    }

    #[test]
    fn a_raider_from_another_world_comes_and_goes() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        g.conjure(&["plank", "peg", "nail"]);
        let chest = g.place("chest", home(&g, 0).x - 5000, home(&g, 0).z, 0);
        g.conjure(&["plank"]);
        let item = g.item("plank");
        g.act(PlayerCommand::Put { entity: chest, item, amount: 60 });
        from_outside(&mut g, &all, 700);
        let zed = visits(&mut g, 700, 1, 5);
        assert_eq!(count(&g, zed, "plank"), 5);
        assert_eq!(take(&mut g, zed, chest, 10), Err(Refusal::NotYours {}), "a raider only raids");
        assert!(raiders(&g).is_empty(), "still beside the land");
        let camp = g.w.players().get(zed).unwrap().pos;

        let a = home(&g, 0);
        go(&mut g, zed, a.x, a.z);
        seconds(&mut g, 1);
        assert_eq!(raiders(&g), [zed]);
        assert!(g.w.may_hurt(zed, all[0]) && g.w.may_hurt(all[0], zed));
        assert_eq!(g.try_as(zed, PlayerCommand::Exit {}), Err(Refusal::NotPossibleHere {}), "walk out");
        // Bandages work for them as for everybody: only the part of the body is wrong here.
        let salve = PlayerCommand::Treat { item: g.item("herbal_salve"), part: 7 };
        assert_eq!(g.try_as(zed, salve), Err(Refusal::Invalid {}));
        // A save in the middle of it.
        let saved = loaded(&g.w, &g.w.sections()).unwrap();
        assert_eq!(saved.guests(), g.w.guests());

        // Home at the first step off the land.
        walk_home(&mut g, zed);
        assert!(camp.x > a.x);
        let trip = TripId { home: 9, epoch: 1, counter: 1 };
        let goods: u64 = g.w.guests().leaving[&trip].values().sum();
        assert_eq!(goods, 5);
        assert!(g.w.guests().here.is_empty() && g.w.players().get(zed).is_none());
        loaded(&g.w, &g.w.sections()).unwrap();
        assert!(g.w.imbalance().is_empty(), "{:?}", g.w.imbalance());
        server(&mut g.w, ServerCommand::VisitSettled { trip }).unwrap();
        assert!(g.w.guests().leaving.is_empty());
        let saved = loaded(&g.w, &g.w.sections()).unwrap();
        assert!(saved.imbalance().is_empty(), "{:?}", saved.imbalance());
    }

    #[test]
    fn guest_places_are_free_again() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        from_outside(&mut g, &all, 700);
        for number in 1..8 {
            let zed = visits(&mut g, 700, number, 1);
            g.try_as(zed, PlayerCommand::Exit {}).unwrap();
        }
    }

    fn trip_of_zed(number: u32) -> TripId {
        TripId { home: 9, epoch: 1, counter: number }
    }

    /// Zed's own world is not here to see it, so this one writes down what he does, for the ledger.
    #[test]
    fn what_a_visitor_does_waits_for_their_own_world() {
        let hard = |c: &mut Content| {
            c.balance.insert("raid_base_blows".into(), 8);
            c.balance.insert("raid_ram_health_1".into(), 10);
        };
        let (mut g, all) = at_war_with(&[("Eve", 1)], hard);
        g.conjure(&["plank", "peg", "rope", "iron_bar", "nail", "timber_beam", "iron_strap"]);
        let a = home(&g, 0);
        let wall = g.place("timber_wall", a.x + 5000, a.z, 1);
        from_outside(&mut g, &all, 700);
        let blows = |g: &mut Game, zed, times: u32| {
            for _ in 0..times {
                g.try_as(zed, PlayerCommand::Damage { structure: wall }).unwrap();
                seconds(g, 1);
            }
        };
        // Five blows and home: that is no attack yet.
        let zed = visits(&mut g, 700, 1, 1);
        go(&mut g, zed, a.x + 8000, a.z);
        blows(&mut g, zed, 5);
        walk_home(&mut g, zed);
        assert_eq!(g.w.deeds(trip_of_zed(1)), Deeds::default());
        server(&mut g.w, ServerCommand::VisitSettled { trip: trip_of_zed(1) }).unwrap();
        // Back under another number, also after loading: three more are enough.
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        let again = visits(&mut g, 700, 2, 1);
        assert_ne!(again, zed);
        go(&mut g, again, a.x + 8000, a.z);
        blows(&mut g, again, 2);
        assert_eq!(g.w.deeds(trip_of_zed(2)), Deeds::default());
        blows(&mut g, again, 1);
        let mut deeds = Deeds { attacked: true, ..Deeds::default() };
        assert_eq!(g.w.deeds(trip_of_zed(2)), deeds);
        while !g.w.raids().is_broken(wall) {
            blows(&mut g, again, 1);
        }
        deeds.walls = 1;
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        assert_eq!(g.w.deeds(trip_of_zed(2)), deeds);
        // Ada strikes him down.
        strike(&mut g, all[0], again, |g| g.w.players().get(again).is_none());
        assert!(g.w.guests().leaving.contains_key(&trip_of_zed(2)));
        assert_eq!(g.w.deeds(trip_of_zed(2)), Deeds { fell: true, ..deeds });
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        assert_eq!(g.w.deeds(trip_of_zed(2)), Deeds { fell: true, ..deeds });
        server(&mut g.w, ServerCommand::VisitSettled { trip: trip_of_zed(2) }).unwrap();
        assert_eq!(g.w.deeds(trip_of_zed(2)), Deeds::default());
        // Who is only inside when time is up has not fallen.
        visits(&mut g, 700, 3, 1);
        raid_is_over(&mut g);
        seconds(&mut g, 1);
        assert_eq!(g.w.deeds(trip_of_zed(3)), Deeds::default());
        assert!(g.w.sections().iter().all(|s| s.id != 55), "nothing is left to say");
    }

    /// A raid as the lobby numbers it: the hour is in it.
    const THEIRS: u64 = (HOUR as u64) << 16 | 700;

    /// Ada crosses to a world far away for so many seconds. The trip is open.
    fn ada_is_away(g: &mut Game, for_seconds: u32) -> TripId {
        let ada = g.me;
        g.act(PlayerCommand::Cross { raid: THEIRS });
        server(&mut g.w, ServerCommand::Depart { player: ada, home: 1, host: 9 }).unwrap();
        let trip = g.w.trips().unwrap().away(ada).unwrap().trip;
        server(&mut g.w, ServerCommand::TripOpened { trip }).unwrap();
        seconds(g, for_seconds);
        trip
    }

    #[test]
    fn home_learns_what_a_raider_did_far_away() {
        let ends = |trip| ServerCommand::TripEnded { trip, goods: [].into() };
        let tells = |trip, deeds| ServerCommand::RaidedThere { trip, deeds };
        let deeds = Deeds { attacked: true, fell: false, walls: 2 };
        // (told, only once the raid is over, the bonus)
        for (deeds, late, pct) in
            [(Deeds::default(), false, 7), (deeds, false, 10), (Deeds::default(), true, 7), (deeds, true, 10)]
        {
            let (mut g, all) = at_war(&[]);
            hour_ahead(&mut g);
            all.iter().for_each(|p| sign_up(&mut g, *p).unwrap());
            seconds(&mut g, 20);
            server(&mut g.w, opens(THEIRS, 0, RAIDING)).unwrap();
            let over = |g: &mut Game| {
                while g.w.raids().is_raiding(TeamId(0)) {
                    g.run(1);
                }
            };
            let trip = ada_is_away(&mut g, 320);
            if late {
                over(&mut g);
                assert_eq!(g.w.raids().bonus_left(TeamId(0)), Some((7, 3)));
                g.w = loaded(&g.w, &g.w.sections()).unwrap();
            }
            // Of somebody else's trip nothing is kept.
            let before = g.w.sections();
            server(&mut g.w, tells(TripId { counter: 99, ..trip }, deeds)).unwrap();
            assert_eq!(g.w.sections(), before);
            // The server dies between the two commands, and says both again.
            server(&mut g.w, tells(trip, deeds)).unwrap();
            g.w = loaded(&g.w, &g.w.sections()).unwrap();
            assert_eq!(g.w.walls_broken_there(TeamId(0)), 0);
            for _ in 0..2 {
                server(&mut g.w, tells(trip, deeds)).unwrap();
                server(&mut g.w, ends(trip)).unwrap();
            }
            over(&mut g);
            g.w = loaded(&g.w, &g.w.sections()).unwrap();
            assert_eq!(g.w.raids().bonus_left(TeamId(0)), Some((pct, 3)), "{deeds:?}, late: {late}");
            assert_eq!(g.w.walls_broken_there(TeamId(0)), deeds.walls);
        }
    }

    #[test]
    fn who_fell_far_away_is_out_of_the_raid() {
        let (mut g, all) = at_war(&[]);
        hour_ahead(&mut g);
        all.iter().for_each(|p| sign_up(&mut g, *p).unwrap());
        seconds(&mut g, 20);
        server(&mut g.w, opens(THEIRS, 0, RAIDING)).unwrap();
        for fell in [false, true] {
            let trip = ada_is_away(&mut g, 5);
            let deeds = Deeds { attacked: true, fell, walls: 0 };
            server(&mut g.w, ServerCommand::RaidedThere { trip, deeds }).unwrap();
            server(&mut g.w, ServerCommand::TripEnded { trip, goods: [].into() }).unwrap();
            g.w.apply(&join("Ada", 0)).unwrap();
            seconds(&mut g, 31);
            assert_eq!(g.w.raids().fell_in(ff_raids::RaidId(THEIRS), all[0]), fell);
        }
        assert_eq!(g.try_as(all[0], PlayerCommand::Cross { raid: THEIRS }), Err(Refusal::NotPossibleHere {}));
    }

    #[test]
    fn one_who_is_left_inside_leaves_their_things() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        from_outside(&mut g, &all, 700);
        let zed = visits(&mut g, 700, 2, 5);
        let a = home(&g, 0);
        go(&mut g, zed, a.x, a.z);
        seconds(&mut g, 600);
        let trip = TripId { home: 9, epoch: 1, counter: 2 };
        assert_eq!(g.w.guests().leaving[&trip].len(), 0);
        assert!(g.w.players().get(zed).is_none());
        assert!(g.w.imbalance().is_empty(), "{:?}", g.w.imbalance());
    }

    /// A raider's client never sees into a chest, so it asks for what is in it, and one from
    /// another world may do that like one from here.
    #[test]
    fn a_raider_from_another_world_empties_a_chest_into_the_sack() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        g.conjure(&["plank", "peg", "nail"]);
        let a = home(&g, 0);
        let chest = g.place("chest", a.x - 3000, a.z, 0);
        g.conjure(&["plank"]);
        let item = g.item("plank");
        g.act(PlayerCommand::Put { entity: chest, item, amount: 60 });
        // One keepsake weighs as much as the goods that were given for it: more than this sack holds.
        g.conjure(&["keepsake"]);
        let keepsake = g.item("keepsake");
        g.act(PlayerCommand::Put { entity: chest, item: keepsake, amount: 1 });
        from_outside(&mut g, &all, 700);
        let zed = visits(&mut g, 700, 1, 5);
        let rob = PlayerCommand::RobStore { store: chest };
        assert_eq!(g.try_as(zed, rob.clone()), Err(Refusal::NotPossibleHere {}), "not on the land yet");
        // A bow, which nobody but the raided world remembers.
        g.try_as(zed, PlayerCommand::Equip { gear: [BOW, 0, 0, 0].into() }).unwrap();
        go(&mut g, zed, a.x, a.z);
        seconds(&mut g, 1);
        g.try_as(zed, rob.clone()).unwrap();
        // The sack holds forty planks.
        assert_eq!((g.inside(chest, "plank"), g.inside(chest, "keepsake")), (20, 1));
        assert_eq!(g.try_as(zed, rob), Err(Refusal::NoRoom {}));
        g.assert_balanced();

        walk_home(&mut g, zed);
        let trip = TripId { home: 9, epoch: 1, counter: 1 };
        assert_eq!(g.w.guests().leaving[&trip][&item], 45);
        g.assert_balanced();
        loaded(&g.w, &g.w.sections()).unwrap();
    }

    /// A chest behind a wall is out of reach until the wall is broken, however near it is.
    #[test]
    fn nobody_is_robbed_through_a_wall() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let eve = all[1];
        g.conjure(&["plank", "peg", "rope", "iron_bar", "nail", "timber_beam", "iron_strap"]);
        let a = home(&g, 0);
        let wall = g.place("timber_wall", a.x, a.z + 5000, 0);
        let chest = g.place("chest", a.x, a.z + 3000, 0);
        g.conjure(&["plank"]);
        let item = g.item("plank");
        g.act(PlayerCommand::Put { entity: chest, item, amount: 30 });
        begin(&mut g, &all);
        go(&mut g, eve, a.x, a.z + 7000);
        let rob = PlayerCommand::RobStore { store: chest };
        assert_eq!(g.try_as(eve, rob.clone()), Err(Refusal::Blocked {}));
        assert_eq!(take(&mut g, eve, chest, 10), Err(Refusal::Blocked {}));
        while !g.w.raids().is_broken(wall) {
            g.try_as(eve, PlayerCommand::Damage { structure: wall }).unwrap();
            seconds(&mut g, 1);
        }
        g.try_as(eve, rob).unwrap();
        assert_eq!(g.inside(chest, "plank"), 0);
        g.assert_balanced();
    }

    /// Whatever a visitor did, a save of any moment after it can be read, and what they wore out
    /// or struck down is still somebody's.
    #[test]
    fn a_save_survives_every_visitor() {
        for dies in [false, true] {
            let (mut g, all) = at_war(&[("Eve", 1)]);
            let ada = all[0];
            g.conjure(&["padded_jack"]);
            g.act(PlayerCommand::Equip { gear: [0, 0, 1, 0].into() });
            assert_eq!(g.w.pieces(ada).len(), 1);
            from_outside(&mut g, &all, 700);
            let zed = visits(&mut g, 700, 1, 5);
            let reads = |g: &Game, when: &str| {
                loaded(&g.w, &g.w.sections()).unwrap_or_else(|e| panic!("dies {dies}, {when}: {e}"));
            };
            let a = home(&g, 0);
            go(&mut g, zed, a.x, a.z);
            seconds(&mut g, 2);
            reads(&g, "on the land");
            act(&mut g.w, &Command::Server { command: ServerCommand::Leave { player: zed } }).unwrap();
            reads(&g, "without a line");
            assert_eq!(visits(&mut g, 700, 1, 5), zed);
            reads(&g, "back again");
            let (by, who) = if dies { (ada, zed) } else { (zed, ada) };
            let struck = g.w.players().get(who).map(|p| p.pos).unwrap();
            go(&mut g, by, struck.x, struck.z - 1500);
            strike(&mut g, by, who, |g| g.w.players().get(who).is_none() || g.w.fights().has_fallen(who));
            assert_eq!(g.w.players().get(who).is_none(), dies);
            for second in 0..20 {
                reads(&g, &format!("{second} s after the blow"));
                seconds(&mut g, 1);
            }
            if !dies {
                g.try_as(zed, PlayerCommand::Sheathe {}).unwrap();
                let right = Axis::new(127);
                let step = PlayerCommand::Move { right, forward: Axis::new(0), turn: 0, jump: false, sprint: true };
                g.try_as(zed, step).unwrap();
                seconds(&mut g, 90);
                assert!(g.w.players().get(zed).is_none());
            }
            reads(&g, "gone");
            assert_eq!(g.w.pieces(ada).len(), 1, "nobody else owns what a visitor struck off");
            seconds(&mut g, 700);
            reads(&g, "after the raid");
            g.assert_balanced();
        }
    }

    /// A porter's bag is bigger than others', and all of it crosses.
    #[test]
    fn a_porter_comes_with_a_full_bag() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        from_outside(&mut g, &all, 700);
        let plank = g.item("plank");
        let stack = g.w.content().item(plank).unwrap().stack;
        let zed = visits(&mut g, 700, 1, u64::from(stack) * 45);
        assert_eq!(count(&g, zed, "plank"), stack * 45);
        loaded(&g.w, &g.w.sections()).unwrap();
        g.assert_balanced();
    }

    /// Once its team is signed up, an apprentice carries nothing out of a chest any more, so nothing hides from
    /// raiders in an apron.
    #[test]
    fn an_apprentice_hides_nothing_from_raiders() {
        let (mut g, all) = at_war_on(&[("Eve", 1)], |_| {}, |_| {});
        g.conjure(&["timber_frame", "steel_bar", "gear_pair", "bronze_bearing", "plank", "nail", "iron_strap", "peg"]);
        let a = g.pos();
        let stand = g.place("apprentice_stand", a.x + 3000, a.z + 3000, 0);
        let chest = g.place("chest", a.x, a.z + 3000, 0);
        g.conjure(&["plank"]);
        let item = g.item("plank");
        g.act(PlayerCommand::Put { entity: chest, item, amount: 40 });
        g.act(PlayerCommand::Teach { stand, on: true });
        g.act(PlayerCommand::Take { entity: chest, item, amount: 10 });
        g.act(PlayerCommand::Teach { stand, on: false });
        hour_ahead(&mut g);
        sign_up(&mut g, all[0]).unwrap();
        g.act(PlayerCommand::Wind { stand, spring: false });
        assert!(g.w.raids().parts_locked(TeamId(0)));
        seconds(&mut g, 20);
        assert_eq!(g.inside(chest, "plank"), 30);
        assert_eq!(g.w.apprentice_views()[0].does, ApprenticeDoes::Hides {});
    }

    /// A broken Mill Dam holds nothing until it stands again, and both teams hear of it. While its team is raided
    /// it can be opened but not closed further.
    #[test]
    fn a_raider_breaks_a_mill_dam() {
        let river = |pack: &mut Pack| {
            let c = easy_content(true);
            let a = Map::new(&c, pack.clone()).unwrap().start(TeamId(0));
            let level = a.y / 10 + 100;
            pack.land
                .set_water(|x, z| ((z - a.z - 10_000).abs() <= 10_000 && (x - a.x).abs() <= 30_000).then_some(level));
        };
        let (mut g, all) = at_war_on(&[("Eve", 1)], |_| {}, river);
        let eve = all[1];
        g.conjure(&["timber_frame", "cog_wheel", "iron_axle", "brick", "cut_stone"]);
        let a = home(&g, 0);
        let dam = g.place("mill_dam", a.x - 6000, a.z + 8000, 0);
        let wheel = g.place("water_wheel", a.x + 4000, a.z + 8000, 0);
        let at = g.pos().x;
        g.walk(at, a.z);
        g.walk(a.x - 6000, a.z);
        g.walk(a.x - 6000, a.z + 3000);
        g.act(PlayerCommand::Sluice { dam, held: 50 });
        let water = |g: &Game| g.w.factory().water(g.w.content(), wheel).unwrap();
        seconds(&mut g, 2);
        assert_eq!(water(&g), 130, "in its pond");

        begin(&mut g, &all);
        let set = |held| PlayerCommand::Sluice { dam, held };
        assert_eq!(g.attempt(set(75)), Err(Refusal::Busy {}), "not closed while raided");
        g.act(set(40));
        go(&mut g, eve, a.x - 6000, a.z + 3000);
        g.w.take_events();
        let mut heard = vec![];
        for _ in 0..500 {
            if g.w.raids().is_broken(dam) {
                break;
            }
            g.try_as(eve, PlayerCommand::Damage { structure: dam }).unwrap();
            heard.extend(told(&mut g));
            seconds(&mut g, 1);
        }
        let broken = Event::Dam { dam, owner: TeamId(0), sign: DamSign::Broken {} };
        assert_eq!(heard.iter().filter(|e| e.1 == broken).map(|e| e.0).collect::<Vec<_>>(), [0, 1]);
        seconds(&mut g, 2);
        assert_eq!((water(&g), g.w.dam_holds(dam)), (100, 0));
        assert_eq!(g.attempt(set(20)), Err(Refusal::NotPossibleHere {}), "broken");
        g.assert_balanced();
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        seconds(&mut g, 2);
        assert_eq!(water(&g), 100);
        let b = home(&g, 1);
        go(&mut g, eve, b.x, b.z);
        seconds(&mut g, 700);
        assert_eq!((water(&g), g.w.dam_holds(dam)), (124, 40), "it stands again and holds what it held");
    }

    /// Eve breaks a wall, fills her sack and walks home with it.
    #[test]
    fn a_raider_breaks_in_and_carries_goods_home() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let (ada, eve) = (all[0], all[1]);
        g.conjure(&["plank", "peg", "rope", "iron_bar", "nail", "timber_beam", "iron_strap"]);
        let a = home(&g, 0);
        let wall = g.place("timber_wall", a.x, a.z + 5000, 0);
        let chest = g.place("chest", a.x - 5000, a.z, 0);
        g.conjure(&["plank"]);
        let plank = g.item("plank");
        g.act(PlayerCommand::Put { entity: chest, item: plank, amount: 60 });

        let strike = PlayerCommand::Damage { structure: wall };
        assert!(take(&mut g, eve, chest, 10).is_err() && g.try_as(eve, strike.clone()).is_err(), "no raid yet");
        begin(&mut g, &all);
        assert!(g.w.raids().is_raided(TeamId(0)) && g.w.raids().is_raided(TeamId(1)));
        assert!(!g.w.may_hurt(eve, ada));
        assert!(g.try_as(eve, strike.clone()).is_err(), "still at home");

        go(&mut g, eve, a.x, a.z + 8000);
        assert_eq!(raiders(&g), [eve]);
        assert!(g.w.may_hurt(eve, ada) && g.w.may_hurt(ada, eve));
        g.w.take_events();
        let mut heard = vec![];
        while !g.w.raids().is_broken(wall) {
            g.try_as(eve, strike.clone()).unwrap();
            heard.extend(g.w.take_events());
            assert_eq!(
                g.try_as(eve, strike.clone()),
                Err(if g.w.raids().is_broken(wall) { Refusal::NotPossibleHere {} } else { Refusal::Busy {} })
            );
            seconds(&mut g, 1);
        }
        assert_eq!(heard.iter().filter(|e| **e == Event::WallAttacked { structure: wall }).count(), 1);
        assert!(heard.contains(&Event::WallBroken { structure: wall }));
        assert_eq!(g.w.building().shut(wall), Some(false));

        // Through the wall to the chest.
        go(&mut g, eve, a.x, a.z);
        take(&mut g, eve, chest, 30).unwrap();
        assert!(g.w.take_events().contains(&Event::InSack {
            item: plank,
            amount: 30,
            room: g.w.content().item(plank).unwrap().value as u64 * 10
        }));
        assert_eq!(take(&mut g, eve, chest, 11), Err(Refusal::NoRoom {}), "the sack is full");
        take(&mut g, eve, chest, 10).unwrap();
        assert_eq!((g.inside(chest, "plank"), count(&g, eve, "plank")), (20, 0));
        g.assert_balanced();

        // Saved with a full sack and a broken wall.
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        assert_eq!(g.w.building().shut(wall), Some(false));
        let b = home(&g, 1);
        go(&mut g, eve, b.x, b.z);
        seconds(&mut g, 2);
        assert_eq!((raiders(&g), count(&g, eve, "plank")), (vec![], 40));
        g.assert_balanced();

        // The wall stands again when the raid is over, but in nobody.
        assert_eq!(g.w.building().shut(wall), Some(false));
        go(&mut g, ada, a.x, a.z + 5000);
        while g.w.raids().is_raided(TeamId(0)) {
            seconds(&mut g, 1);
        }
        seconds(&mut g, 50);
        assert_eq!(g.w.building().shut(wall), Some(false), "she stands in it");
        g.w.take_events();
        let back = Axis::new(-127);
        g.act(PlayerCommand::Move { right: Axis::default(), forward: back, turn: 0, jump: false, sprint: false });
        seconds(&mut g, 4);
        assert!(g.w.take_events().contains(&Event::WallStands { structure: wall }));
        assert_eq!(g.w.building().shut(wall), None);
        assert!(!g.w.may_hurt(eve, ada));

        // How it went, for both, also after loading.
        let again = loaded(&g.w, &g.w.sections()).unwrap();
        let of = |team| again.raid_report(TeamId(team)).unwrap().clone();
        assert_eq!(Some(&of(0)), g.w.raid_report(TeamId(0)));
        let planks = [ff_world::Taken { item: plank, amount: 40, part: false, from: None }];
        assert_eq!((of(0).by, of(0).walls_broken, of(0).won), (Some(vec!["Eve".into()]), 1, vec![]));
        assert_eq!((of(1).at, of(1).walls_broken, of(1).lost), (Some(vec!["Ada".into()]), 0, vec![]));
        assert_eq!((of(0).lost, of(1).won), (planks.to_vec(), planks.to_vec()));
        assert_eq!([0, 1].map(|t| again.walls_broken_there(TeamId(t))), [0, 1]);
        // Those who were raided read who took what. Those who did it know.
        let eves = [ff_world::Taker { name: "Eve".into(), goods: planks.to_vec() }];
        assert_eq!((again.raid_takers(TeamId(0)), again.raid_takers(TeamId(1))), (&eves[..], &[][..]));
    }

    /// What this player sees of the signs of others: on what, how many, whose.
    fn signs(g: &Game, player: PlayerId) -> Vec<(SignedOn, u32, u16)> {
        g.w.signs_in_sight(player).into_iter().map(|s| (s.on, s.amount, s.maker.0)).collect()
    }
    /// A chest of this team, 5 m south of its start, with so many planks of its own.
    fn chest_with(g: &mut Game, player: PlayerId, team: u16, planks: u32) -> EntityId {
        let at = home(g, team);
        as_player(g, player, |g| {
            g.walk(at.x, at.z);
            g.conjure(&["plank", "peg", "nail", "iron_strap", "plank"]);
            let chest = g.place("chest", at.x, at.z - 5000, 0);
            if planks > 0 {
                let item = g.item("plank");
                g.act(PlayerCommand::Put { entity: chest, item, amount: planks });
            }
            chest
        })
    }
    /// Eve takes all that fits into her sack from there, and walks home with it.
    fn robbed(g: &mut Game, eve: PlayerId, team: u16, chest: EntityId, amount: u32) {
        let (a, b) = (home(g, team), home(g, 1));
        go(g, eve, a.x, a.z);
        seconds(g, 1);
        take(g, eve, chest, amount).unwrap();
        go(g, eve, b.x, b.z);
        seconds(g, 2);
        assert!(raiders(g).is_empty());
    }

    #[test]
    fn stolen_goods_keep_the_sign_of_their_makers() {
        let (mut g, all) = at_war(&[("Eve", 1), ("Cid", 2)]);
        let (ada, eve, cid) = (all[0], all[1], all[2]);
        let (a, b, plank) = (home(&g, 0), home(&g, 1), g.item("plank"));
        let (hers, eves) = (chest_with(&mut g, ada, 0, 60), chest_with(&mut g, eve, 1, 30));
        as_player(&mut g, eve, |g| {
            g.conjure(&["plank", "peg", "rope", "iron_bar", "nail", "timber_beam"]);
            // Behind the chest, seen from her start.
            g.place("timber_wall", b.x, b.z - 7500, 0);
        });
        begin(&mut g, &all[..2]);
        assert!(g.w.signs().lots.is_empty() && !g.w.sections().iter().any(|s| s.id == 69), "nothing is stolen yet");
        let had = count(&g, eve, "plank");
        robbed(&mut g, eve, 0, hers, 40);
        assert_eq!(count(&g, eve, "plank"), had + 40);
        assert!(g.w.sections().iter().any(|s| s.id == 69));
        let bag = SignedOn::Bag { player: eve };
        assert_eq!((signs(&g, eve), signs(&g, ada)), (vec![(bag, 40, 0)], vec![]), "far away nobody sees it");

        // Into her chest and out again: her own planks are counted as going first, so a sign can't be mixed away.
        let put = |entity, amount| PlayerCommand::Put { entity, item: plank, amount };
        g.try_as(eve, put(eves, had)).unwrap();
        assert_eq!(signs(&g, eve), [(bag, 40, 0)]);
        g.try_as(eve, put(eves, 40)).unwrap();
        let chest = SignedOn::Thing { entity: eves };
        assert_eq!(signs(&g, eve), [(chest, 40, 0)]);
        take(&mut g, eve, eves, had + 30).unwrap();
        assert_eq!(signs(&g, eve), [(chest, 40, 0)]);
        take(&mut g, eve, eves, 15).unwrap();
        assert_eq!(signs(&g, eve), [(chest, 25, 0), (bag, 15, 0)]);
        g.try_as(eve, put(eves, 5)).unwrap();
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        assert_eq!(signs(&g, eve), [(chest, 25, 0), (bag, 15, 0)]);

        // Whoever comes by sees them, a third team too, and nobody through a wall.
        go(&mut g, cid, b.x - 1000, b.z);
        assert!(signs(&g, cid).contains(&(chest, 25, 0)) && signs(&g, cid).contains(&(bag, 15, 0)));
        go(&mut g, cid, b.x + 9000, b.z - 9500);
        go(&mut g, cid, b.x, b.z - 9500);
        assert_eq!(signs(&g, cid), []);

        // Ada in turn finds her own among them, first of all, and at home they are only planks.
        go(&mut g, ada, b.x, b.z);
        seconds(&mut g, 1);
        assert_eq!(raiders(&g), [ada]);
        assert_eq!(signs(&g, ada), [(chest, 25, 0), (bag, 15, 0)]);
        g.w.take_events();
        take(&mut g, ada, eves, 10).unwrap();
        assert!(g.w.take_events().contains(&Event::SignBack { item: plank, amount: 10 }));
        assert_eq!(signs(&g, eve), [(chest, 15, 0), (bag, 15, 0)]);
        take(&mut g, ada, eves, 20).unwrap();
        assert!(g.w.take_events().contains(&Event::SignBack { item: plank, amount: 15 }));
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        go(&mut g, ada, a.x, a.z);
        seconds(&mut g, 2);
        // Five of the thirty were Eve's own.
        assert_eq!(signs(&g, ada), [(SignedOn::Bag { player: ada }, 5, 1)]);
        g.assert_balanced();
    }

    /// Nobody gets rid of a sign by letting an apprentice carry the goods from one chest to another.
    #[test]
    fn an_apprentice_carries_the_signs_along() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let (ada, eve) = (all[0], all[1]);
        let (hers, eves) = (chest_with(&mut g, ada, 0, 60), chest_with(&mut g, eve, 1, 0));
        let (b, item) = (home(&g, 1), g.item("plank"));
        begin(&mut g, &all);
        robbed(&mut g, eve, 0, hers, 40);
        seconds(&mut g, 700);
        assert!(!g.w.raids().parts_locked(TeamId(1)));
        as_player(&mut g, eve, |g| {
            g.conjure(&[
                "timber_frame",
                "steel_bar",
                "gear_pair",
                "bronze_bearing",
                "nail",
                "iron_strap",
                "peg",
                "plank",
            ]);
            let other = g.place("chest", b.x + 3000, b.z - 2000, 0);
            let stand = g.place("apprentice_stand", b.x + 4000, b.z + 3000, 0);
            g.act(PlayerCommand::Put { entity: eves, item, amount: g.has("plank") });
            assert_eq!(signs(g, eve), [(SignedOn::Thing { entity: eves }, 40, 0)]);
            let all = g.inside(eves, "plank");
            g.act(PlayerCommand::Teach { stand, on: true });
            g.act(PlayerCommand::Take { entity: eves, item, amount: all });
            g.act(PlayerCommand::Put { entity: other, item, amount: all });
            g.act(PlayerCommand::Teach { stand, on: false });
            g.act(PlayerCommand::Take { entity: other, item, amount: all });
            g.act(PlayerCommand::Put { entity: eves, item, amount: all });
            assert_eq!(signs(g, eve), [(SignedOn::Thing { entity: eves }, 40, 0)]);
            g.act(PlayerCommand::Wind { stand, spring: false });
            let mut carried = false;
            for _ in 0..60 {
                seconds(g, 1);
                carried |= signs(g, eve) == [(SignedOn::Thing { entity: stand }, 40, 0)];
                g.w = loaded(&g.w, &g.w.sections()).unwrap();
            }
            assert!(carried, "in its apron");
            assert_eq!(signs(g, eve), [(SignedOn::Thing { entity: other }, 40, 0)]);
        });
        g.assert_balanced();
    }

    /// Who doesn't get home takes no sign home, and the goods come back without any.
    #[test]
    fn nothing_is_signed_before_it_is_stolen() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let hers = chest_with(&mut g, all[0], 0, 60);
        begin(&mut g, &all);
        let a = home(&g, 0);
        go(&mut g, all[1], a.x, a.z);
        seconds(&mut g, 1);
        take(&mut g, all[1], hers, 20).unwrap();
        assert!(g.w.signs().lots.is_empty());
        raid_is_over(&mut g);
        seconds(&mut g, 2);
        assert!(g.w.signs().lots.is_empty());

        // Nor do raiders from another world leave numbers behind that mean somebody else there.
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let hers = chest_with(&mut g, all[0], 0, 60);
        from_outside(&mut g, &all, 700);
        let zed = visits(&mut g, 700, 1, 1);
        go(&mut g, zed, a.x, a.z);
        seconds(&mut g, 1);
        take(&mut g, zed, hers, 20).unwrap();
        walk_home(&mut g, zed);
        assert!(g.w.signs().lots.is_empty() && g.w.imbalance().is_empty());
        loaded(&g.w, &g.w.sections()).unwrap();
    }

    /// Sold at a hall, everybody with a hall reads whose they were, and the makers hear of it at once.
    #[test]
    fn signed_goods_at_the_market_are_on_its_board() {
        let (mut g, all) = at_war_with(&[("Eve", 1)], |c| {
            c.machines.iter_mut().filter(|m| m.id == "market_hall").for_each(|m| m.build_cost.clear());
        });
        let (eve, plank, b) = (all[1], g.item("plank"), home(&g, 1));
        let hers = chest_with(&mut g, all[0], 0, 60);
        let hall = as_player(&mut g, eve, |g| g.place("market_hall", b.x, b.z + 12_000, 0));
        begin(&mut g, &all);
        robbed(&mut g, eve, 0, hers, 40);
        let had = count(&g, eve, "plank") - 40;
        go(&mut g, eve, b.x, b.z + 4500);
        g.w.take_events();
        let sell = |g: &mut Game, amount| {
            g.try_as(eve, PlayerCommand::Sell { market: hall, item: plank, amount }).unwrap();
            let all = g.w.take_events_with_audience();
            all.into_iter().filter(|(_, e)| matches!(e, Event::SignSold { .. })).collect::<Vec<_>>()
        };
        if had > 0 {
            assert_eq!(sell(&mut g, had), [], "her own");
        }
        let heard = |amount| [(Audience::Team { team: TeamId(0) }, Event::SignSold { item: plank, amount, by: eve })];
        assert_eq!(sell(&mut g, 25), heard(25));
        assert_eq!(sell(&mut g, 15), heard(15));
        for w in [&g.w, &loaded(&g.w, &g.w.sections()).unwrap()] {
            let sold = &w.signs().sold;
            assert_eq!(sold.len(), 1);
            assert_eq!((sold[0].item, sold[0].amount, sold[0].maker, sold[0].by), (plank, 40, TeamId(0), eve));
            assert!(w.signs().lots.is_empty());
        }
    }

    /// Goods that Eve stole from Ada and barters away reach Cid's yard with Ada's sign on them.
    #[test]
    fn a_caravan_carries_the_sign_to_a_third_team() {
        let (mut g, all) = at_war(&[("Eve", 1), ("Cid", 2)]);
        let (ada, eve, cid) = (all[0], all[1], all[2]);
        let hers = chest_with(&mut g, ada, 0, 60);
        begin(&mut g, &all[..2]);
        robbed(&mut g, eve, 0, hers, 40);
        raid_is_over(&mut g);
        let (b, c) = (home(&g, 1), home(&g, 2));
        let theirs = yard_at(&mut g, eve, b.x, b.z + 14_000);
        let mine = yard_at(&mut g, cid, c.x + 14_000, c.z);
        store(&mut g, cid, mine, "iron_ore", 40);
        let (plank, ore) = (g.item("plank"), g.item("iron_ore"));
        as_player(&mut g, eve, |g| {
            // Only what is Ada's: the rest goes first.
            let own = g.has("plank") - 40;
            if own > 0 {
                g.act(PlayerCommand::Put { entity: theirs, item: plank, amount: own });
                g.act(PlayerCommand::Take { entity: theirs, item: plank, amount: own });
            }
            g.act(PlayerCommand::Put { entity: theirs, item: plank, amount: g.has("plank") });
        });
        let all_of_it = g.inside(theirs, "plank");
        let barter = Barter { give: Stack { item: plank, amount: all_of_it }, want: Stack { item: ore, amount: 40 } };
        g.try_as(eve, PlayerCommand::OfferTrade { yard: theirs, offer: Some(barter) }).unwrap();
        let stop = |yard, load, only| RouteStop { yard, load, only, via: vec![], wait: None };
        let stops = vec![stop(mine, true, Some(ore)), stop(theirs, false, None), stop(mine, false, Some(plank))];
        let kind = g.line("cart");
        as_player(&mut g, cid, |g| {
            g.act(PlayerCommand::SetRoute { route: None, stops });
            let route = g.w.carts().routes().next().unwrap().0;
            for (item, n) in g.w.content().transport(kind).unwrap().build_cost.clone() {
                let id = g.w.content().item(item).unwrap().id.clone();
                while g.has(&id) < n {
                    g.conjure(&[&id]);
                }
            }
            g.act(PlayerCommand::AssignCart { route, kind });
        });
        let cart = g.w.carts().all().next().unwrap().0;
        let of = |g: &Game, entity| {
            let lots = g.w.signs().lots.get(&ff_world::Keeper::Thing { entity }).cloned().unwrap_or_default();
            lots.values().sum::<u64>()
        };
        until(&mut g, 20_000, "no planks on the cart", |g| of(g, cart) == 40);
        assert_eq!(of(&g, theirs), 0);
        until(&mut g, 20_000, "no planks come home", |g| of(g, mine) == 40);
        assert_eq!(of(&g, cart), 0);
        loaded(&g.w, &g.w.sections()).unwrap();
        assert!(signs(&g, cid).contains(&(SignedOn::Thing { entity: mine }, 40, 0)));
    }

    /// A stolen key part shows its sign until it is built in: from outside nobody may learn which part is a real one.
    #[test]
    fn a_key_part_shows_its_sign_only_outside_of_machines() {
        let mut eves = EntityId::default();
        let (mut g, all, bench, item, _) = with_a_part_and(|g, _| {
            let (b, eve) = (home(g, 1), PlayerId(g.me.0 + 1));
            eves = as_player(g, eve, |g| {
                g.walk(b.x, b.z);
                g.conjure(&["plank", "iron_bar", "steel_frame", "iron_strap", "brick_panel"]);
                let bench = g.place("shaping_bench", b.x, b.z - 5000, 0);
                g.act(PlayerCommand::Upgrade { entity: bench });
                bench
            });
        });
        let (ada, eve, b) = (all[0], all[1], home(&g, 1));
        pull(&mut g, eve, bench);
        go(&mut g, eve, b.x, b.z);
        seconds(&mut g, 2);
        assert_eq!(held(&g, eve, item), 1);
        raid_is_over(&mut g);
        go(&mut g, ada, b.x - 1000, b.z);
        assert_eq!(signs(&g, ada), [(SignedOn::Bag { player: eve }, 1, 0)]);
        g.try_as(eve, PlayerCommand::PlacePart { machine: eves, item }).unwrap();
        seconds(&mut g, 1);
        assert_eq!(signs(&g, ada), []);
        assert_eq!(signs(&g, eve), [(SignedOn::Thing { entity: eves }, 1, 0)]);
        // Taken down it comes out again, sign and all.
        g.try_as(eve, PlayerCommand::Remove { entity: eves }).unwrap();
        seconds(&mut g, 1);
        assert_eq!(signs(&g, ada), [(SignedOn::Bag { player: eve }, 1, 0)]);
        g.assert_balanced();
    }

    /// Armour from a stolen crate keeps its makers' mark on the body of the thief.
    #[test]
    fn stolen_gear_is_known_on_the_body() {
        let (mut g, all) = at_war_with(&[("Eve", 1)], |c| {
            c.balance.insert("raid_sack_value_stage_1".into(), 1_000_000);
        });
        let (ada, eve) = (all[0], all[1]);
        let hers = chest_with(&mut g, ada, 0, 0);
        let id = ff_combat::armour_item(1, 2).unwrap();
        g.conjure(&[id]);
        let item = g.item(id);
        g.act(PlayerCommand::Put { entity: hers, item, amount: 1 });
        begin(&mut g, &all);
        let (a, b) = (home(&g, 0), home(&g, 1));
        go(&mut g, eve, a.x, a.z);
        seconds(&mut g, 1);
        g.try_as(eve, PlayerCommand::Take { entity: hers, item, amount: 1 }).unwrap();
        go(&mut g, eve, b.x, b.z);
        seconds(&mut g, 2);
        g.try_as(eve, PlayerCommand::Equip { gear: [0, 0, 2, 0].into() }).unwrap();
        assert_eq!(g.w.pieces(eve)[0].maker, TeamId(0));
        seconds(&mut g, 1);
        assert_eq!(signs(&g, eve), [], "it is no goods any more");
        go(&mut g, ada, b.x + 2000, b.z);
        assert_eq!(signs(&g, ada), [(SignedOn::Worn { player: eve }, 1, 0)]);
        g.assert_balanced();
    }

    /// Two plain floors, and a cellar with goods under the first.
    fn with_a_cellar(g: &mut Game) -> [EntityId; 2] {
        g.conjure(&["plank", "peg", "plank", "peg", "plank", "peg"]);
        let a = home(g, 0);
        let floors = [-5000, 5000].map(|x| g.place("plank_floor", a.x + x, a.z, 0));
        g.act(PlayerCommand::DigCellar { floor: floors[0] });
        floors
    }

    #[test]
    fn a_cellar_is_a_chest_that_only_its_team_knows() {
        let (mut g, all) = at_war(&[("Bea", 0), ("Eve", 1)]);
        let (bea, eve) = (all[1], all[2]);
        g.conjure(&["plank", "peg", "plank", "peg", "plank", "peg", "nail"]);
        let a = home(&g, 0);
        let [floor, other] = [-5000, 5000].map(|x| g.place("plank_floor", a.x + x, a.z, 0));
        let chest = g.place("chest", a.x, a.z + 6000, 0);
        let top = |s: &ff_building::Shape| match *s {
            ff_building::Shape::Block { pos, .. } => pos.plus(Pos::new(0, 3000, 0)),
            _ => unreachable!(),
        };
        let pos = top(&g.w.building().get(chest).unwrap().shape);
        let kind = kind(g.w.content(), "plank_floor");
        g.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) });
        let high = g.newest();
        let dig = |floor| PlayerCommand::DigCellar { floor };
        let (plank, peg) = (count(&g, all[0], "plank"), count(&g, all[0], "peg"));
        let seen = |g: &Game| -> Vec<_> { g.w.sections().into_iter().filter(|s| matches!(s.id, 5 | 6)).collect() };
        g.w.take_events();
        let before = seen(&g);
        assert_eq!(g.attempt(dig(chest)), Err(Refusal::NotPossibleHere {}));
        assert_eq!(g.attempt(dig(high)), Err(Refusal::NotPossibleHere {}), "too high above the land");
        assert_eq!(g.try_as(eve, dig(floor)), Err(Refusal::NotYours {}));
        g.act(dig(floor));
        assert_eq!((count(&g, all[0], "plank"), count(&g, all[0], "peg")), (plank - 40, peg - 40));
        assert_eq!(g.attempt(dig(floor)), Err(Refusal::NotPossibleHere {}), "there is one");
        assert_eq!(g.try_as(bea, dig(other)), Err(Refusal::NoRoom {}), "one for each team");

        let (item, nail) = (g.item("plank"), g.item("nail"));
        let put = |entity, item, amount| PlayerCommand::Put { entity, item, amount };
        let take = |entity, item, amount| PlayerCommand::Take { entity, item, amount };
        g.act(put(floor, item, 30));
        g.act(put(floor, nail, 7));
        assert_eq!(g.attempt(put(floor, item, 0)), Err(Refusal::Invalid {}));
        assert_eq!(g.attempt(take(floor, item, 31)), Err(Refusal::NotEnoughItems {}));
        // No event and no change of a factory gives it away, and to anybody else it is like the other floor.
        assert!(g.w.take_events().iter().all(|e| matches!(e, Event::Crafted { .. })), "somebody was told");
        assert!(before == seen(&g), "the building or a factory shows it");
        for one in [floor, other] {
            assert_eq!(g.try_as(eve, take(one, item, 1)), Err(Refusal::NotYours {}));
            assert_eq!(g.try_as(eve, put(one, item, 1)), Err(Refusal::NotYours {}));
        }
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        g.try_as(bea, take(floor, item, 10)).unwrap();
        assert_eq!(g.w.cellar(floor).unwrap().clone(), [(item, 20), (nail, 7)].into());
        assert_eq!((g.w.cellars_of(TeamId(0)).count(), g.w.cellars_of(TeamId(1)).count()), (1, 0));
        g.assert_balanced();
        // It holds as much as a chest does.
        let stack = g.w.content().item(item).unwrap().stack;
        let mut puts = 0;
        while g.attempt(put(floor, item, stack)).is_ok() {
            (0..3).for_each(|_| g.conjure(&["plank"]));
            puts += 1;
        }
        assert!((15..20).contains(&puts), "{puts} stacks");
        // Taken down it gives everything back, or nothing goes.
        let there = g.w.cellar(floor).unwrap()[&item];
        g.act(PlayerCommand::RemoveMany { entities: Marked::new(&[floor]).unwrap() });
        assert_eq!(g.w.cellars_of(TeamId(0)).count(), 0);
        assert!(there > 20 && g.w.imbalance().is_empty(), "{:?}", g.w.imbalance());
        loaded(&g.w, &g.w.sections()).unwrap();
    }

    #[test]
    fn raiders_find_a_cellar_only_by_knocking() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let (ada, eve) = (all[0], all[1]);
        let [floor, other] = with_a_cellar(&mut g);
        let item = g.item("plank");
        let knock = |store| PlayerCommand::RobStore { store };
        g.act(PlayerCommand::Put { entity: floor, item, amount: 30 });
        assert_eq!(g.try_as(eve, knock(floor)), Err(Refusal::NotPossibleHere {}), "no raid yet");
        begin(&mut g, &all);
        assert_eq!(g.try_as(ada, PlayerCommand::DigCellar { floor: other }), Err(Refusal::Busy {}), "not in a raid");
        let a = home(&g, 0);
        go(&mut g, eve, a.x, a.z + 5000);
        go(&mut g, eve, a.x, a.z);
        seconds(&mut g, 1);
        // All else that a raider may ask gives the same answer at both.
        for one in [floor, other] {
            let take = PlayerCommand::Take { entity: one, item, amount: 1 };
            assert_eq!(g.try_as(eve, take), Err(Refusal::NoSuchThing {}));
            assert_eq!(g.try_as(eve, PlayerCommand::DigCellar { floor: one }), Err(Refusal::NotYours {}));
        }
        g.w.take_events();
        g.try_as(eve, knock(other)).unwrap();
        assert_eq!(g.w.take_events(), [Event::FloorTried { floor: other, hollow: false }]);
        for one in [floor, other] {
            assert_eq!(g.try_as(eve, knock(one)), Err(Refusal::Busy {}), "each knock takes its time");
        }
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        seconds(&mut g, 3);
        g.w.take_events();
        g.try_as(eve, knock(floor)).unwrap();
        let heard = g.w.take_events_with_audience();
        assert!(heard.iter().all(|(to, _)| *to == Audience::Player { player: eve }), "{heard:?}");
        let found = Event::FloorTried { floor, hollow: true };
        assert!(heard[0].1 == found && matches!(heard[1].1, Event::InSack { amount: 30, .. }), "{heard:?}");
        assert!(g.w.cellar(floor).unwrap().is_empty());
        g.assert_balanced();
        // An empty one sounds like any floor.
        seconds(&mut g, 3);
        g.w.take_events();
        g.try_as(eve, knock(floor)).unwrap();
        assert_eq!(g.w.take_events(), [Event::FloorTried { floor, hollow: false }]);
        let b = home(&g, 1);
        go(&mut g, eve, b.x, b.z);
        seconds(&mut g, 2);
        assert_eq!(count(&g, eve, "plank"), 30);
        assert_eq!(g.w.raid_takers(TeamId(0))[0].name, "Eve");
        g.assert_balanced();
    }

    /// Whoever comes from another world has a name too.
    #[test]
    fn it_is_told_who_of_another_world_took_what() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let [floor, _] = with_a_cellar(&mut g);
        let item = g.item("plank");
        g.act(PlayerCommand::Put { entity: floor, item, amount: 30 });
        from_outside(&mut g, &all, 700);
        let zed = visits(&mut g, 700, 1, 5);
        let a = home(&g, 0);
        go(&mut g, zed, a.x, a.z);
        seconds(&mut g, 1);
        g.try_as(zed, PlayerCommand::RobStore { store: floor }).unwrap();
        walk_home(&mut g, zed);
        let planks = ff_world::Taken { item, amount: 30, part: false, from: None };
        assert_eq!(g.w.raid_takers(TeamId(0)), [ff_world::Taker { name: "Zed".into(), goods: vec![planks] }]);
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        assert_eq!(g.w.raid_takers(TeamId(0)).len(), 1);
        g.assert_balanced();
    }

    /// A chest behind a whole wall is out of a raider's reach, however near it is.
    #[test]
    fn nobody_reaches_through_a_wall() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let (ada, eve) = (all[0], all[1]);
        g.conjure(&["plank", "peg", "rope", "iron_bar", "nail", "timber_beam", "iron_strap"]);
        let a = home(&g, 0);
        let wall = g.place("timber_wall", a.x, a.z + 5000, 0);
        let chest = g.place("chest", a.x, a.z + 3000, 0);
        g.conjure(&["plank"]);
        let item = g.item("plank");
        g.act(PlayerCommand::Put { entity: chest, item, amount: 60 });
        begin(&mut g, &all);
        go(&mut g, eve, a.x, a.z + 7000);
        assert_eq!(raiders(&g), [eve]);
        assert_eq!(take(&mut g, eve, chest, 10), Err(Refusal::Blocked {}));
        // The owners reach their own things as before.
        go(&mut g, ada, a.x + 9000, a.z + 7000);
        go(&mut g, ada, a.x + 1000, a.z + 7000);
        take(&mut g, ada, chest, 10).unwrap();
        while !g.w.raids().is_broken(wall) {
            g.try_as(eve, PlayerCommand::Damage { structure: wall }).unwrap();
            seconds(&mut g, 1);
        }
        take(&mut g, eve, chest, 10).unwrap();
        g.assert_balanced();
    }

    /// A visitor's trip belongs to their own world. Setting off from here would copy the bag
    /// and leave the trip without a traveller.
    #[test]
    fn a_visitor_does_not_set_off_from_here() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        from_outside(&mut g, &all, 700);
        let zed = visits(&mut g, 700, 1, 5);
        let depart = ServerCommand::Depart { player: zed, home: 1, host: 2 };
        assert!(g.w.may_depart(zed).is_err());
        assert!(server(&mut g.w, depart).is_err());
        g.assert_balanced();
    }

    /// `by` strikes at `who`, who does nothing, until `enough`.
    fn strike(g: &mut Game, by: PlayerId, who: PlayerId, enough: impl Fn(&Game) -> bool) {
        let me = std::mem::replace(&mut g.me, by);
        if !g.w.fights().is_armed(by) {
            g.act(PlayerCommand::Draw {});
        }
        for n in 0..6000 {
            if enough(g) {
                break;
            }
            let from = g.w.players().get(by).unwrap().pos;
            let guard = |g: &Game| g.w.guards().find(|(id, ..)| *id == who).unwrap().1;
            let to = g.w.players().get(who).map_or_else(|| guard(g), |p| p.pos);
            let (x, z) = (i64::from(to.x - from.x), i64::from(to.z - from.z));
            let strike = PlayerCommand::Fight {
                seen: g.w.step() + 1,
                yaw: -70_000,
                pitch: 30_000,
                turn: ff_combat::Field::looks(ff_combat::maths::atan2(-x, z)),
                reach: 0,
                buttons: u8::from(n % 90 < 20),
                right: Axis::default(),
                forward: Axis::new(if x * x + z * z > 1200 * 1200 { 127 } else { 0 }),
            };
            g.act(strike);
            g.w.advance();
        }
        g.me = me;
        assert!(enough(g));
    }
    fn strike_down(g: &mut Game, by: PlayerId, who: PlayerId) {
        strike(g, by, who, |g| g.w.fights().has_fallen(who));
    }

    /// A raider who was just hit can't slip out with the sack, and doesn't heal over there.
    #[test]
    fn a_hurt_raider_stays_hurt_and_cannot_leave_at_once() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let (ada, eve) = (all[0], all[1]);
        begin(&mut g, &all);
        let a = home(&g, 0);
        go(&mut g, eve, a.x, a.z);
        go(&mut g, ada, a.x, a.z - 1100);
        let hurt = |g: &Game| g.w.fights().hurt(eve).is_some_and(|h| h.life < 100_000);
        strike(&mut g, ada, eve, hurt);
        let life = g.w.fights().hurt(eve).unwrap().life;
        let me = std::mem::replace(&mut g.me, ada);
        g.run(600);
        g.act(PlayerCommand::Sheathe {});
        g.me = me;
        let b = home(&g, 1);
        go(&mut g, eve, b.x, b.z);
        assert_eq!(raiders(&g), [eve], "the walk home takes less than the wait after a hit");
        seconds(&mut g, 80);
        assert!(g.w.fights().hurt(eve).is_none_or(|h| h.life > life), "at home wounds close");
    }

    /// Who defends and falls is out for longer than usual, but not out of the raid.
    #[test]
    fn a_defender_who_falls_lies_longer() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let (ada, eve) = (all[0], all[1]);
        begin(&mut g, &all);
        let a = home(&g, 0);
        go(&mut g, eve, a.x, a.z - 1100);
        strike_down(&mut g, eve, ada);
        // Ada plays alone, so half of the usual 30 seconds.
        seconds(&mut g, 13);
        assert!(g.w.fights().has_fallen(ada) && raiders(&g) == [eve]);
        seconds(&mut g, 4);
        assert!(!g.w.fights().has_fallen(ada) && g.w.may_hurt(ada, eve));
    }

    /// Whoever is struck down during a raid is out of it at once, and what they took stays.
    #[test]
    fn a_raider_who_falls_loses_the_sack() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let (ada, eve) = (all[0], all[1]);
        g.conjure(&["plank", "peg"]);
        let a = home(&g, 0);
        let chest = g.place("chest", a.x - 5000, a.z, 0);
        g.conjure(&["plank"]);
        let plank = g.item("plank");
        g.act(PlayerCommand::Put { entity: chest, item: plank, amount: 40 });
        begin(&mut g, &all);
        go(&mut g, eve, a.x, a.z);
        take(&mut g, eve, chest, 30).unwrap();
        let at = g.w.players().get(eve).unwrap().pos;
        go(&mut g, ada, at.x, at.z - 1100);
        strike_down(&mut g, ada, eve);
        assert!(g.w.fights().has_fallen(eve));
        assert!(raiders(&g).is_empty() && !g.w.may_hurt(ada, eve));
        assert_eq!(g.inside(chest, "plank"), 10);
        g.assert_balanced();
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        let before = count(&g, ada, "plank");
        while g.w.raids().is_raided(TeamId(0)) {
            seconds(&mut g, 1);
        }
        seconds(&mut g, 2);
        assert_eq!((count(&g, ada, "plank"), count(&g, eve, "plank")), (before + 30, 0));
        g.assert_balanced();
    }

    /// A raider with a drawn sword who is sent home at the end stays there.
    #[test]
    fn who_is_sent_home_takes_no_fight_along() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let eve = all[1];
        begin(&mut g, &all);
        let a = home(&g, 0);
        go(&mut g, eve, a.x, a.z + 8000);
        g.try_as(eve, PlayerCommand::Draw {}).unwrap();
        while g.w.raids().is_raided(TeamId(0)) {
            seconds(&mut g, 1);
        }
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        let there = g.w.players().get(eve).unwrap().pos;
        seconds(&mut g, 2);
        assert_eq!(g.w.players().get(eve).unwrap().pos, there);
        assert!(raiders(&g).is_empty() && !g.w.fights().is_armed(eve));
    }

    /// Whoever is still there at the end stands at home without the sack, and it goes back.
    #[test]
    fn who_is_late_loses_the_sack() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let (ada, eve) = (all[0], all[1]);
        g.conjure(&["plank", "peg", "nail"]);
        let a = home(&g, 0);
        let chest = g.place("chest", a.x - 5000, a.z, 0);
        g.conjure(&["plank"]);
        let item = g.item("plank");
        g.act(PlayerCommand::Put { entity: chest, item, amount: 40 });
        let had = count(&g, ada, "plank");
        begin(&mut g, &all);
        go(&mut g, eve, a.x, a.z);
        take(&mut g, eve, chest, 25).unwrap();
        while g.w.raids().is_raided(TeamId(0)) {
            seconds(&mut g, 1);
        }
        seconds(&mut g, 2);
        let (at, b) = (g.w.players().get(eve).unwrap().pos, home(&g, 1));
        assert!(at.distance2(b) < 10_000 * 10_000, "{at:?} is not her home");
        assert_eq!((count(&g, eve, "plank"), count(&g, ada, "plank")), (0, had + 25));
        g.assert_balanced();
    }

    /// Never more raiders than defenders, and the third team stays a third team.
    #[test]
    fn three_teams_raid_in_a_ring() {
        let (mut g, all) = at_war(&[("Eve", 1), ("Fay", 1), ("Gus", 2)]);
        begin(&mut g, &all);
        // Whom team 1 raids depends on the hour.
        let a = home(&g, 0);
        let c = home(&g, 2);
        let (eve, fay) = (all[1], all[2]);
        go(&mut g, eve, a.x + 1000, a.z);
        let raided = if raiders(&g).is_empty() { c } else { a };
        go(&mut g, eve, raided.x + 1000, raided.z);
        assert_eq!(raiders(&g), [eve]);
        go(&mut g, fay, raided.x - 1000, raided.z);
        assert_eq!(raiders(&g), [eve], "one defender, one raider");
        let other = if raided == a { c } else { a };
        go(&mut g, fay, other.x + 1000, other.z);
        assert_eq!(raiders(&g), [eve], "they are raided by somebody else");
    }

    /// The connection breaks in the middle: the body stays, then the sack is lost.
    #[test]
    fn a_raider_whose_connection_breaks_loses_the_sack() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let eve = all[1];
        g.conjure(&["plank", "peg", "nail"]);
        let a = home(&g, 0);
        let chest = g.place("chest", a.x - 5000, a.z, 0);
        g.conjure(&["plank"]);
        let item = g.item("plank");
        g.act(PlayerCommand::Put { entity: chest, item, amount: 40 });
        begin(&mut g, &all);
        go(&mut g, eve, a.x, a.z);
        take(&mut g, eve, chest, 25).unwrap();
        g.w.apply(&leave(eve)).unwrap();
        seconds(&mut g, 2);
        assert_eq!(raiders(&g), [eve]);
        // Back in time, everything is as it was.
        g.join("Eve", 1);
        seconds(&mut g, 2);
        assert_eq!(raiders(&g), [eve]);
        g.w.apply(&leave(eve)).unwrap();
        seconds(&mut g, 300);
        assert_eq!(raiders(&g), []);
        g.join("Eve", 1);
        seconds(&mut g, 400);
        assert_eq!((count(&g, eve, "plank"), g.inside(chest, "plank")), (0, 15));
        g.assert_balanced();
    }

    #[test]
    fn a_team_alone_gets_no_raid() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        hour_ahead(&mut g);
        sign_up(&mut g, all[0]).unwrap();
        seconds(&mut g, 20);
        g.w.take_events();
        server(&mut g.w, ServerCommand::MatchHere { hour: HOUR }).unwrap();
        assert_eq!(told(&mut g), [(0, Event::NoRaid { hour: HOUR })]);
    }

    /// Eve stands before a broken wall of Ada's, 5 m north of Ada.
    fn breach() -> (Game, Vec<PlayerId>, EntityId, Pos) {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        g.conjure(&["plank", "peg", "rope", "iron_bar", "nail", "timber_beam", "iron_strap"]);
        let a = home(&g, 0);
        let wall = g.place("timber_wall", a.x, a.z + 5000, 0);
        begin(&mut g, &all);
        go(&mut g, all[1], a.x, a.z + 8000);
        while !g.w.raids().is_broken(wall) {
            g.try_as(all[1], PlayerCommand::Damage { structure: wall }).unwrap();
            seconds(&mut g, 1);
        }
        (g, all, wall, a)
    }
    /// Ada knows these skills, and Eve breaks her wall.
    fn breach_of(skills: &[&str]) -> (Game, Vec<PlayerId>, EntityId, Pos) {
        let (mut g, all) = at_war_with(&[("Eve", 1)], skilled);
        learns(&mut g.w, all[0], skills);
        g.conjure(&["plank", "peg", "rope", "iron_bar", "nail", "timber_beam", "iron_strap"]);
        let a = home(&g, 0);
        let wall = g.place("timber_wall", a.x, a.z + 5000, 0);
        begin(&mut g, &all);
        go(&mut g, all[1], a.x, a.z + 8000);
        (g, all, wall, a)
    }

    #[test]
    fn walls_that_are_braced_take_no_harm_and_a_broken_one_is_raised_again() {
        let (mut g, all, wall, a) = breach_of(&["hold_fast", "raise_the_wall", "keen_ear"]);
        let strike = PlayerCommand::Damage { structure: wall };
        go(&mut g, all[0], a.x, a.z);
        let heard: Vec<_> = (0..12)
            .filter_map(|_| {
                seconds(&mut g, 1);
                g.w.senses(all[0])
            })
            .collect();
        assert!(heard.iter().all(|(what, _)| what == "a raider") && !heard.is_empty(), "{heard:?}");
        assert_eq!(g.w.senses(all[1]), None);
        g.act(PlayerCommand::UseSkill {});
        assert_eq!(g.try_as(all[1], strike.clone()), Err(Refusal::Blocked {}));
        seconds(&mut g, 11);
        while !g.w.raids().is_broken(wall) {
            g.try_as(all[1], strike.clone()).unwrap();
            seconds(&mut g, 1);
        }
        let had = g.has("plank") + g.has("timber_beam");
        g.act(PlayerCommand::UseSkill {});
        assert!(!g.w.raids().is_broken(wall) && !g.w.building().is_broken(wall));
        assert!(g.has("plank") + g.has("timber_beam") < had, "it is paid for");
        let again = loaded(&g.w, &g.w.sections()).unwrap();
        assert!(again.sections() == g.w.sections());
        assert!(g.attempt(PlayerCommand::UseSkill {}).is_err(), "both rest");
        g.try_as(all[1], strike).unwrap();
        raid_is_over(&mut g);
        seconds(&mut g, 70);
        assert!(!g.w.building().is_broken(wall));
        g.assert_balanced();
    }

    #[test]
    fn a_menders_round_mends_the_walls_around_too() {
        let (mut g, all) = at_war_with(&[("Eve", 1)], skilled);
        learns(&mut g.w, all[0], &["menders_round"]);
        g.conjure(&["plank", "peg", "rope", "iron_bar", "nail", "timber_beam", "iron_strap"]);
        let a = home(&g, 0);
        let walls = [0, 4000].map(|x| g.place("timber_wall", a.x + x, a.z + 5000, 0));
        begin(&mut g, &all);
        go(&mut g, all[1], a.x + 2000, a.z + 8000);
        for structure in walls {
            g.try_as(all[1], PlayerCommand::Damage { structure }).unwrap();
            seconds(&mut g, 2);
        }
        go(&mut g, all[0], a.x, a.z);
        seconds(&mut g, 60);
        assert_eq!(g.w.raids().damaged().count(), 2);
        g.act(PlayerCommand::Repair { structure: walls[0] });
        assert_eq!(g.w.raids().damaged().count(), 0);
        g.assert_balanced();
    }

    #[test]
    fn traps_are_set_again_and_who_strikes_a_raider_down_rests_from_nothing() {
        let (mut g, all) = at_war_with(&[("Eve", 1)], skilled);
        learns(&mut g.w, all[0], &["set_again", "out_of_the_gate"]);
        g.conjure(&["tripwire_set"]);
        let a = home(&g, 0);
        let wire = g.place("tripwire", a.x - 6000, a.z + 8000, 0);
        let again = PlayerCommand::UseSkill {};
        begin(&mut g, &all);
        assert_eq!(g.attempt(again.clone()), Err(Refusal::NotPossibleHere {}), "all is in order");
        let eve = all[1];
        let cutters = give(&mut g, eve, "wire_cutters");
        let beaten = |g: &mut Game| {
            go(g, eve, a.x - 6000, a.z + 5200);
            g.try_as(eve, PlayerCommand::BeatTool { structure: wire, item: cutters }).unwrap();
            g.w.take_events();
            seconds(g, 5);
            assert!(g.w.take_events().contains(&Event::ToolBeaten { tool: wire }));
        };
        beaten(&mut g);
        go(&mut g, all[0], a.x, a.z + 2000);
        g.act(again.clone());
        go(&mut g, eve, a.x - 6000, a.z + 8000);
        seconds(&mut g, 31); // it may still rest from when Eve came
        assert!(rang(&g.w.take_events(), wire) > 0, "it rings again");
        beaten(&mut g);
        assert_eq!(g.attempt(again.clone()), Err(Refusal::Busy {}), "it rests");
        strike_down(&mut g, all[0], eve);
        let back = loaded(&g.w, &g.w.sections()).unwrap();
        assert!(back.sections() == g.w.sections());
        seconds(&mut g, 2);
        g.act(PlayerCommand::Sheathe {});
        go(&mut g, all[0], a.x, a.z + 2000);
        g.act(again);
        g.assert_balanced();
    }

    /// Three damaged walls in a raid: what mending one by hand has taken, and how many are left after a minute.
    fn mended_with(skills: &[&str]) -> (u32, usize) {
        let (mut g, all) = at_war_with(&[("Eve", 1)], skilled);
        learns(&mut g.w, all[0], skills);
        g.conjure(&["plank", "peg", "rope", "iron_bar", "nail", "timber_beam", "iron_strap"]);
        let a = home(&g, 0);
        let walls = [-4000, 0, 4000].map(|x| (x, g.place("timber_wall", a.x + x, a.z + 5000, 0)));
        begin(&mut g, &all);
        for (x, structure) in walls {
            go(&mut g, all[1], a.x + x, a.z + 8000);
            for _ in 0..4 {
                g.try_as(all[1], PlayerCommand::Damage { structure }).unwrap();
                seconds(&mut g, 2);
            }
        }
        go(&mut g, all[0], a.x, a.z);
        assert_eq!(g.w.raids().damaged().count(), 3);
        let bag = |g: &Game| {
            let bag = &g.w.players().get(g.me).unwrap().bag;
            bag.slots().iter().flatten().map(|s| s.amount).sum::<u32>()
        };
        let before = bag(&g);
        g.act(PlayerCommand::Repair { structure: walls[0].1 });
        let cost = before - bag(&g);
        seconds(&mut g, 75);
        g.assert_balanced();
        (cost, g.w.raids().damaged().count())
    }

    #[test]
    fn walls_mend_by_themselves_and_for_less() {
        let (usual, left) = mended_with(&[]);
        assert_eq!(left, 2);
        let (less, none) = mended_with(&["thin_mortar", "quiet_mortar"]);
        assert!(less < usual && less > 0 && none == 0, "{less} of {usual}, {none}");
    }

    #[test]
    fn the_drill_of_the_tool_arm_breaks_a_wall_and_empties_a_chest() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let eve = all[1];
        g.me = eve;
        g.conjure(&["arm_drill"]);
        let head = Some(g.item("arm_drill"));
        g.act(PlayerCommand::Gear { act: GearAct::Arm { act: ArmAct::Head { head } } });
        g.me = all[0];
        g.conjure(&["plank", "peg", "nail"]);
        let a = home(&g, 0);
        let chest = g.place("chest", a.x - 3000, a.z, 0);
        g.conjure(&["plank"]);
        g.act(PlayerCommand::Put { entity: chest, item: g.item("plank"), amount: 10 });
        let wall = g.place("timber_wall", a.x, a.z + 5000, 0);
        let drill = |entity| PlayerCommand::Gear { act: GearAct::Arm { act: ArmAct::Drill { entity } } };
        assert_eq!(g.try_as(eve, drill(wall)), Err(Refusal::NotPossibleHere {}), "not in peace");
        begin(&mut g, &all);
        go(&mut g, eve, a.x, a.z + 7000);
        g.try_as(eve, drill(wall)).unwrap();
        assert_eq!(g.try_as(eve, drill(wall)), Err(Refusal::Busy {}));
        g.run(60);
        let mut again = loaded(&g.w, &g.w.sections()).unwrap();
        assert!(again.sections() == g.w.sections());
        (0..120).for_each(|_| again.advance());
        g.run(120);
        assert!(again.sections() == g.w.sections());
        seconds(&mut g, 10);
        assert!(g.w.raids().is_broken(wall), "the drill broke through");
        assert_eq!(g.w.arm_shown(eve).0, 0, "and came back");

        // the spring fills up again while the arm rests
        seconds(&mut g, 60);
        go(&mut g, eve, a.x, a.z + 2500);
        go(&mut g, eve, a.x - 3000, a.z + 2500);
        g.try_as(eve, drill(chest)).unwrap();
        seconds(&mut g, 5);
        assert_eq!(g.inside(chest, "plank"), 10, "not through yet");
        seconds(&mut g, 5);
        assert_eq!(g.inside(chest, "plank"), 0);
        g.assert_balanced();
        loaded(&g.w, &g.w.sections()).unwrap();
    }

    #[test]
    fn what_a_piece_learned_drilling_makes_the_drill_bite_harder() {
        // the steps until the wall is broken, and what is left in the chest after seven seconds at it, of the eight that it takes
        let drilled = |more: i32| {
            let (mut g, all) = at_war_with(&[("Eve", 1)], |c| {
                let level = &mut c.gear.habits.get_mut(&Habit::Drilling).unwrap()[0];
                level.at = 1;
                level.gives.stats[Stat::Drill as usize] = more;
            });
            let eve = all[1];
            g.me = eve;
            g.conjure(&["arm_drill", "riveted_shirt"]);
            g.act(PlayerCommand::Equip { gear: GearCode([0, 0, 2, 0, 0]) });
            let head = Some(g.item("arm_drill"));
            g.act(PlayerCommand::Gear { act: GearAct::Arm { act: ArmAct::Head { head } } });
            g.me = all[0];
            g.conjure(&["plank", "peg", "nail"]);
            let a = home(&g, 0);
            let chest = g.place("chest", a.x - 3000, a.z, 0);
            g.conjure(&["plank"]);
            g.act(PlayerCommand::Put { entity: chest, item: g.item("plank"), amount: 10 });
            let wall = g.place("timber_wall", a.x, a.z + 5000, 0);
            let drill = |entity| PlayerCommand::Gear { act: GearAct::Arm { act: ArmAct::Drill { entity } } };
            begin(&mut g, &all);
            go(&mut g, eve, a.x, a.z + 7000);
            g.try_as(eve, drill(wall)).unwrap();
            let mut steps = 0;
            while !g.w.raids().is_broken(wall) {
                assert!(steps < 3000, "the drill never gets through");
                g.run(1);
                steps += 1;
            }
            seconds(&mut g, 60);
            go(&mut g, eve, a.x, a.z + 2500);
            go(&mut g, eve, a.x - 3000, a.z + 2500);
            g.try_as(eve, drill(chest)).unwrap();
            seconds(&mut g, 7);
            (steps, g.inside(chest, "plank"))
        };
        let (plain, learned) = (drilled(0), drilled(100));
        assert!(learned.0 < plain.0, "the wall: {learned:?} against {plain:?}");
        assert_eq!((plain.1, learned.1), (10, 0), "the chest");
    }

    #[test]
    fn the_claw_of_the_tool_arm_carries_a_fallen_mate() {
        let (mut g, all) = at_war_with(&[("Eve", 1), ("Bo", 0)], |c| {
            c.balance.insert("fight_lie_s".into(), 120);
        });
        let [ada, eve, bo] = [all[0], all[1], all[2]];
        g.me = bo;
        g.conjure(&["arm_claw"]);
        let head = Some(g.item("arm_claw"));
        g.act(PlayerCommand::Gear { act: GearAct::Arm { act: ArmAct::Head { head } } });
        g.me = ada;
        let mate = EntityId(CARRIED_MATES + ada.0);
        let claw = PlayerCommand::Gear { act: GearAct::Arm { act: ArmAct::Claw { entity: mate } } };
        assert_eq!(g.try_as(bo, claw.clone()), Err(Refusal::NotPossibleHere {}), "Ada stands");
        begin(&mut g, &all);
        let a = home(&g, 0);
        // Bo stands clear of the fight
        go(&mut g, bo, a.x - 12_000, a.z);
        go(&mut g, eve, a.x, a.z + 2000);
        strike_down(&mut g, eve, ada);
        let lay = g.w.players().get(ada).unwrap().pos;
        go(&mut g, bo, lay.x + 1500, lay.z);
        g.try_as(bo, claw).unwrap();
        go(&mut g, bo, lay.x + 8000, lay.z);
        g.run(1);
        let carrier = g.w.players().get(bo).unwrap().pos;
        assert!(g.w.players().get(ada).unwrap().pos.distance(carrier) < 1500, "Ada comes along");
        let mut again = loaded(&g.w, &g.w.sections()).unwrap();
        assert!(again.sections() == g.w.sections());
        (0..120).for_each(|_| again.advance());
        g.run(120);
        assert!(again.sections() == g.w.sections());
        g.try_as(bo, PlayerCommand::Gear { act: GearAct::Arm { act: ArmAct::LetGo {} } }).unwrap();
        g.assert_balanced();
    }

    fn raid_is_over(g: &mut Game) {
        while g.w.raids().is_raided(TeamId(0)) {
            g.run(1);
        }
    }

    /// Who goes out on a raid has faster high tiers for some days. A plain machine is tier 1.
    #[test]
    fn going_out_makes_the_high_tiers_faster() {
        let (mut g, all, bench, _, a) = with_a_part_and(|g, a| {
            g.place("shaping_bench", a.x - 5000, a.z - 9000, 0);
        });
        let b = home(&g, 1);
        go(&mut g, all[0], b.x, b.z);
        seconds(&mut g, 320);
        go(&mut g, all[0], a.x, a.z);
        raid_is_over(&mut g);
        seconds(&mut g, 2);
        let speeds = |g: &Game| -> Vec<_> {
            let all = g.w.building().all().filter_map(|(id, _)| Some((id, g.w.factory().aid(id)?.speed)));
            all.collect()
        };
        let speeds = speeds(&g);
        assert_eq!(speeds.len(), 2);
        // She only went out and didn't attack: that earns most of the 10% but not all.
        assert!(speeds.iter().all(|(id, speed)| *speed == if *id == bench { 7 } else { 0 }), "{speeds:?}");
    }

    /// Nobody keeps a wall open for ever by standing in it.
    #[test]
    fn a_wall_waits_a_minute_and_then_lifts_people_out() {
        let (mut g, all, wall, a) = breach();
        let ada = all[0];
        go(&mut g, ada, a.x, a.z + 5000);
        raid_is_over(&mut g);
        seconds(&mut g, 58);
        assert!(g.w.building().is_broken(wall));
        seconds(&mut g, 4);
        assert!(!g.w.building().is_broken(wall));
        let feet = g.pos().y;
        let top = g.w.building().solid(wall).unwrap().high.y;
        assert!(feet >= top - 10, "{feet} is not above {top}");
        go(&mut g, ada, a.x, a.z);
    }

    /// A broken wall may be taken down once the raid is over, and every save in between loads.
    #[test]
    fn a_broken_wall_is_taken_down() {
        let (mut g, _, wall, a) = breach();
        g.walk(a.x, a.z + 5000); // so that it can't stand again
        raid_is_over(&mut g);
        assert_eq!(g.w.building().shut(wall), Some(false));
        g.act(PlayerCommand::Remove { entity: wall });
        for _ in 0..130 {
            let same = loaded(&g.w, &g.w.sections()).unwrap();
            assert!(same.sections() == g.w.sections());
            g.w = same;
            g.run(1);
        }
        g.assert_balanced();
    }

    /// Raiders break a burning stack at a vein: it stays broken, and every save loads, until the raid is over.
    #[test]
    fn a_fire_that_raiders_broke_waits_for_the_end_of_the_raid() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        g.conjure(&["oak_log", "plank"]);
        let map = g.w.map();
        let mine = |p: &Pos| map.site_at(p.x, p.z) == map.site_at(home(&g, 0).x, home(&g, 0).z);
        let works = |p: &Pos| map.vein_to_work(g.w.content(), ff_terrain::VeinWork::Fire, *p).is_some();
        let vein = map.deposits().map(|(_, d)| d.pos).find(|p| mine(p) && works(p)).unwrap();
        g.walk(vein.x, vein.z - 6000);
        hour_ahead(&mut g);
        let fire = g.place("fire_stack", vein.x, vein.z - 3000, 0);
        // As `begin`, but the hour is already near.
        all.iter().for_each(|p| sign_up(&mut g, *p).unwrap());
        seconds(&mut g, 20);
        server(&mut g.w, ServerCommand::MatchHere { hour: HOUR }).unwrap();
        go(&mut g, all[1], vein.x, vein.z - 6000);
        for _ in 0..100 {
            if g.w.raids().is_broken(fire) {
                break;
            }
            g.try_as(all[1], PlayerCommand::Damage { structure: fire }).unwrap();
            seconds(&mut g, 1);
        }
        assert!(g.w.raids().is_broken(fire));
        for _ in 0..15 {
            seconds(&mut g, 10);
            loaded(&g.w, &g.w.sections()).unwrap();
        }
        assert!(g.w.parcels().is_empty(), "nothing is put where raiders can't get at it");
        raid_is_over(&mut g);
        for _ in 0..10 {
            seconds(&mut g, 60);
            loaded(&g.w, &g.w.sections()).unwrap();
        }
        assert!(g.w.building().get(fire).is_none());
        assert_eq!(g.w.parcels().len(), 1);
        g.assert_balanced();
    }

    /// The wall stands again, so no belt may lead through where it was.
    #[test]
    fn no_belt_through_a_breach() {
        let (mut g, all, wall, a) = breach();
        go(&mut g, all[1], a.x + 9000, a.z + 8000);
        g.conjure(&["plank", "peg", "nail", "leather", "iron_bar", "rope"]);
        let near = g.place("chest", a.x, a.z + 2000, 0);
        let far = g.place("chest", a.x, a.z + 8000, 0);
        let (c, belt) = (g.w.content().clone(), g.line("belt_1"));
        let find = |entity, flow| {
            let mut all = (0..8).map(|p| port(entity, p));
            all.find(|p| g.w.building().port(&c, *p).is_some_and(|q| q.flow == flow)).unwrap()
        };
        let (from, to) = (find(near, Flow::Out), find(far, Flow::In));
        let ahead = |p| {
            let p = g.w.building().port(&c, p).unwrap();
            p.pos.plus(Pos::new(p.out.x * 1000, 0, p.out.z * 1000))
        };
        let (p, q) = (ahead(from), ahead(to));
        let side = a.x + 1000;
        let via = [p, Pos::new(side, p.y, p.z), Pos::new(side, p.y, q.z), q];
        let plan = |w: &World| w.building().plan_line(&c, &**w.map(), TeamId(0), belt, from, to, &via).map(|_| ());
        assert_eq!(plan(&g.w), Err(Refusal::Blocked {}));
        raid_is_over(&mut g);
        seconds(&mut g, 3);
        assert_eq!(plan(&g.w), Err(Refusal::Blocked {}));
        g.act(PlayerCommand::Remove { entity: wall });
        assert_eq!(plan(&g.w), Ok(()), "nothing else was in the way");
    }

    /// Two defenders let in two raiders, also when one of them was gone as the raid began.
    #[test]
    fn more_raiders_when_more_defenders_come() {
        let (mut g, all) = at_war(&[("Bea", 0), ("Eve", 1), ("Fay", 1)]);
        let (bea, eve, fay) = (all[1], all[2], all[3]);
        hour_ahead(&mut g);
        all.iter().for_each(|p| sign_up(&mut g, *p).unwrap());
        seconds(&mut g, 19);
        g.w.apply(&leave(bea)).unwrap();
        seconds(&mut g, 1);
        server(&mut g.w, ServerCommand::MatchHere { hour: HOUR }).unwrap();
        let a = home(&g, 0);
        go(&mut g, eve, a.x + 1000, a.z);
        go(&mut g, fay, a.x - 1000, a.z);
        assert_eq!(raiders(&g), [eve]);
        let full = |g: &Game, who| g.w.raid_sight(who).unwrap().attack.unwrap().full;
        assert_eq!((full(&g, eve), full(&g, fay)), (false, true));
        g.join("Bea", 0);
        seconds(&mut g, 2);
        assert!(!full(&g, fay));
        assert_eq!(raiders(&g), [eve, fay]);
        g.w.apply(&leave(bea)).unwrap();
        seconds(&mut g, 2);
        assert_eq!(raiders(&g), [eve, fay], "nobody is thrown out");
    }

    /// Fay waits at the edge and comes in as soon as Eve has gone.
    #[test]
    fn a_free_place_is_free_at_once() {
        let (mut g, all) = at_war(&[("Eve", 1), ("Fay", 1)]);
        let (eve, fay) = (all[1], all[2]);
        begin(&mut g, &all);
        let a = home(&g, 0);
        go(&mut g, eve, a.x, a.z);
        go(&mut g, fay, a.x + 1000, a.z);
        assert_eq!(raiders(&g), [eve]);
        let west = Axis::new(127);
        g.try_as(
            eve,
            PlayerCommand::Move { right: west, forward: Axis::default(), turn: 0, jump: false, sprint: true },
        )
        .unwrap();
        while raiders(&g).contains(&eve) {
            g.run(1);
        }
        g.run(2 * STEPS_PER_TICK as u32);
        assert_eq!(raiders(&g), [fay]);
    }

    #[test]
    fn a_tripwire_rings_for_a_raider() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        g.conjure(&["tripwire_set"]);
        let a = home(&g, 0);
        let wire = g.place("tripwire", a.x - 6000, a.z + 8000, 0);
        begin(&mut g, &all);
        let rang = |g: &mut Game| {
            let events = g.w.take_events();
            events.into_iter().filter(|e| matches!(e, Event::AlarmRang { tool, .. } if *tool == wire)).count()
        };
        go(&mut g, all[1], a.x + 6000, a.z);
        seconds(&mut g, 2);
        assert_eq!(rang(&mut g), 0);
        go(&mut g, all[1], a.x - 6000, a.z + 8000);
        g.w.take_events();
        seconds(&mut g, 31);
        assert_eq!(rang(&mut g), 1, "again after it has rested, and only once");
    }

    /// Ada's team has a shaping bench with its key part, and the raid has begun.
    fn with_a_part() -> (Game, Vec<PlayerId>, EntityId, ItemId, Pos) {
        with_a_part_and(|_, _| {})
    }
    /// `more` builds further things on Ada's land before the raid.
    fn with_a_part_and(more: impl FnOnce(&mut Game, Pos)) -> (Game, Vec<PlayerId>, EntityId, ItemId, Pos) {
        let mut name = String::new();
        let (mut g, all) = at_war_with(&[("Eve", 1)], |c| {
            let bench = c.find_machine("shaping_bench").unwrap();
            let first = c.stages.iter().position(|s| s.order == 1).unwrap();
            let tier = &mut c.machines[usize::from(bench.0)].tiers[0];
            tier.stage = StageId(first as u16);
            let item = tier.key_part.unwrap();
            name = c.item(item).unwrap().id.clone();
            for part in c.parts.iter_mut().filter(|p| p.slot == 2) {
                part.fits.iter_mut().filter(|f| f.0 == bench).for_each(|f| f.1 = 1);
            }
            c.balance.insert("raid_steal_tier".into(), 2);
            c.balance.insert("raid_pull_seconds".into(), 3);
            c.balance.insert("raid_leave_bonus_tier".into(), 2);
        });
        g.conjure(&["plank", "iron_bar", "steel_frame", "iron_strap", "brick_panel", &name]);
        let a = home(&g, 0);
        let bench = g.place("shaping_bench", a.x - 5000, a.z, 0);
        g.act(PlayerCommand::Upgrade { entity: bench });
        let item = g.item(&name);
        g.act(PlayerCommand::PlacePart { machine: bench, item });
        more(&mut g, a);
        begin(&mut g, &all);
        go(&mut g, all[1], a.x - 1000, a.z);
        (g, all, bench, item, a)
    }
    fn has_part(g: &Game, bench: EntityId) -> bool {
        !g.w.factory().view(g.w.content(), bench).unwrap().part_missing
    }
    fn held(g: &Game, player: PlayerId, item: ItemId) -> u32 {
        g.w.players().get(player).unwrap().bag.count(item)
    }
    fn pull(g: &mut Game, eve: PlayerId, bench: EntityId) {
        g.try_as(eve, PlayerCommand::Steal { machine: bench }).unwrap();
        seconds(g, 5);
    }

    /// The hub makes it last twice as long, and the bell tells the owners when it begins, but not at every try.
    #[test]
    fn a_hub_holds_the_key_part_and_a_bell_tells() {
        for (part, slow, bell) in [("locked_hub", true, false), ("hub_bell", false, true)] {
            let (mut g, all, bench, _, _) = with_a_part_and(|g, _| {
                g.conjure(&[part]);
                let item = Some(g.item(part));
                g.act(PlayerCommand::SetPart { machine: g.w.building().all().last().unwrap().0, slot: 2, item });
            });
            let eve = all[1];
            g.w.take_events();
            g.try_as(eve, PlayerCommand::Steal { machine: bench }).unwrap();
            assert_eq!(rang(&g.w.take_events(), bench), usize::from(bell), "{part}");
            seconds(&mut g, 4);
            assert_eq!(has_part(&g, bench), slow, "{part}");
            seconds(&mut g, 3);
            assert!(!has_part(&g, bench), "{part}");
        }
    }

    /// Looking through a spider takes hands and eyes away from the pull.
    #[test]
    fn whoever_sets_off_a_spider_lets_go_of_the_part() {
        let (mut g, all, bench, _, _) = with_a_part();
        let eve = all[1];
        let me = std::mem::replace(&mut g.me, eve);
        g.conjure(&["clockwork_spider"]);
        g.me = me;
        g.try_as(eve, PlayerCommand::Steal { machine: bench }).unwrap();
        g.try_as(eve, PlayerCommand::SteerSpider { on: true }).unwrap();
        seconds(&mut g, 8);
        assert!(has_part(&g, bench));
    }

    #[test]
    fn a_key_part_is_carried_home() {
        let (mut g, all, bench, item, _) = with_a_part();
        let eve = all[1];
        g.try_as(eve, PlayerCommand::Steal { machine: bench }).unwrap();
        let step =
            PlayerCommand::Move { right: Axis::new(10), forward: Axis::default(), turn: 0, jump: false, sprint: false };
        g.try_as(eve, step).unwrap();
        g.try_as(eve, stand()).unwrap();
        seconds(&mut g, 5);
        assert!(has_part(&g, bench), "moving stops the pull");
        pull(&mut g, eve, bench);
        assert!(!has_part(&g, bench));
        g.assert_balanced();
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        let b = home(&g, 1);
        go(&mut g, eve, b.x, b.z);
        seconds(&mut g, 2);
        assert_eq!(held(&g, eve, item), 1);
        assert!(!has_part(&g, bench));
        let machine = g.w.content().find_machine("shaping_bench").unwrap();
        let taken = |from| [ff_world::Taken { item, amount: 1, part: true, from }];
        assert_eq!(g.w.raid_report(TeamId(0)).unwrap().lost, taken(Some((machine, 1))));
        assert_eq!(g.w.raid_report(TeamId(1)).unwrap().won, taken(None));
        g.assert_balanced();
    }

    /// Each sees on the screen what is theirs to know: the raider the way there, the pull and the sack,
    /// the owner what was taken, and both where the part lies. Nobody else sees anything.
    #[test]
    fn a_raid_is_seen_by_both_sides() {
        let (mut g, all) = at_war(&[("Eve", 1), ("Cid", 2)]);
        assert!(all.iter().all(|p| g.w.raid_sight(*p).is_none()), "no raid, nothing to see");
        begin(&mut g, &all[..2]);
        assert_eq!(g.w.raid_sight(all[2]), None);
        let (a, sight) = (home(&g, 0), g.w.raid_sight(all[1]).unwrap());
        let attack = sight.attack.unwrap();
        assert_eq!((sight.foes, attack.land), (vec!["Ada".to_string()], Some(Pos::new(a.x, 0, a.z))));
        assert!(!attack.inside && attack.from <= g.w.tick() && sight.ends > g.w.tick());

        let (mut g, all, bench, item, a) = with_a_part();
        let (ada, eve) = (all[0], all[1]);
        let attack = |g: &Game| g.w.raid_sight(eve).unwrap().attack.unwrap();
        g.try_as(eve, PlayerCommand::Steal { machine: bench }).unwrap();
        assert!(attack(&g).inside && attack(&g).pulled.is_some_and(|at| at > g.w.tick()));
        let seen = g.w.raid_sight(ada).unwrap();
        assert!(seen.raided && seen.stolen.is_none(), "only an alarm tells the owner before it is out");
        seconds(&mut g, 5);
        assert_eq!((attack(&g).pulled, attack(&g).carries), (None, Some(item)));
        assert_eq!(g.w.raid_sight(ada).unwrap().stolen, Some(item));
        assert!(g.w.raid_sight(ada).unwrap().lying.is_empty(), "nobody is told where the thief is");
        g.try_as(eve, PlayerCommand::DropPart {}).unwrap();
        let lying = g.w.raid_sight(ada).unwrap().lying;
        assert!(lying.len() == 1 && lying[0].0.within(a, 3000) && lying[0].1 > g.w.tick());
        assert_eq!(g.w.raid_sight(eve).unwrap().lying, lying);
        strike_down(&mut g, ada, eve);
        assert!(attack(&g).fell && !attack(&g).inside);
        raid_is_over(&mut g);
        seconds(&mut g, 1);
        assert!(all.iter().all(|p| g.w.raid_sight(*p).is_none()));
    }

    /// Whoever is near sees how much of a wall is left, and it only gets less until it breaks.
    #[test]
    fn a_wall_shows_how_much_is_left() {
        let (mut g, all) = at_war_with(&[("Eve", 1)], |c| {
            c.balance.insert("raid_ram_health_1".into(), 40);
        });
        g.conjure(&["plank", "peg", "iron_bar"]);
        let a = home(&g, 0);
        let wall = g.place("timber_wall", a.x, a.z + 5000, 0);
        begin(&mut g, &all);
        go(&mut g, all[1], a.x, a.z + 8000);
        let mut last = 101;
        while !g.w.raids().is_broken(wall) {
            g.try_as(all[1], PlayerCommand::Damage { structure: wall }).unwrap();
            let walls = |who: usize| g.w.raid_sight(all[who]).unwrap().walls;
            assert_eq!(walls(0), walls(1));
            if let [(seen, left)] = walls(0)[..] {
                assert!(seen == wall && (1..last).contains(&left), "{left} after {last}");
                last = left;
            }
            seconds(&mut g, 1);
        }
        assert!(last < 101, "it took more than one blow");
        assert!(g.w.raid_sight(all[0]).unwrap().walls.is_empty(), "what is broken is seen anyway");
        assert_eq!(g.w.raid_sight(all[1]).unwrap().attack.unwrap().sack, 0);
    }

    #[test]
    fn no_part_is_handed_through_a_wall() {
        let (mut g, all, bench, _, a) = with_a_part_and(|g, a| {
            g.conjure(&["plank", "peg", "rope", "nail", "timber_beam", "iron_strap"]);
            g.place("timber_wall", a.x, a.z + 5000, 0);
        });
        let eve = all[1];
        pull(&mut g, eve, bench);
        go(&mut g, eve, a.x, a.z + 3000);
        g.try_as(eve, PlayerCommand::DropPart {}).unwrap();
        go(&mut g, eve, a.x + 5000, a.z + 2000);
        go(&mut g, eve, a.x + 5000, a.z + 7000);
        go(&mut g, eve, a.x, a.z + 7000);
        assert_eq!(g.try_as(eve, PlayerCommand::PickUpPart {}), Err(Refusal::Blocked {}));
        go(&mut g, eve, a.x + 5000, a.z + 7000);
        go(&mut g, eve, a.x + 5000, a.z + 2000);
        go(&mut g, eve, a.x + 1000, a.z + 2000);
        g.try_as(eve, PlayerCommand::PickUpPart {}).unwrap();
        assert!(!has_part(&g, bench));
        g.assert_balanced();
    }

    #[test]
    fn a_dropped_part_goes_back_when_a_defender_touches_it() {
        let (mut g, all, bench, item, a) = with_a_part();
        let (ada, eve) = (all[0], all[1]);
        pull(&mut g, eve, bench);
        g.try_as(eve, PlayerCommand::DropPart {}).unwrap();
        g.assert_balanced();
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        go(&mut g, ada, a.x + 9000, a.z);
        assert_eq!(g.try_as(ada, PlayerCommand::PickUpPart {}), Err(Refusal::TooFar {}));
        go(&mut g, ada, a.x - 1500, a.z);
        g.try_as(ada, PlayerCommand::PickUpPart {}).unwrap();
        assert!(has_part(&g, bench));
        assert_eq!(held(&g, eve, item), 0);
        g.assert_balanced();
    }

    #[test]
    fn drawing_a_sword_drops_the_part() {
        let (mut g, all, bench, item, _) = with_a_part();
        let eve = all[1];
        pull(&mut g, eve, bench);
        g.try_as(eve, PlayerCommand::Draw {}).unwrap();
        assert!(g.w.raids().carries(eve).is_none());
        assert_eq!(held(&g, eve, item), 0);
        g.assert_balanced();
    }

    #[test]
    fn a_part_goes_back_when_the_raid_ends() {
        let (mut g, all, bench, _, _) = with_a_part();
        pull(&mut g, all[1], bench);
        raid_is_over(&mut g);
        assert!(has_part(&g, bench));
        g.assert_balanced();
    }

    #[test]
    fn a_wall_is_mended_by_hand_once_the_raider_has_left_it_alone() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        g.conjure(&["plank", "peg", "rope", "iron_bar", "nail", "timber_beam", "iron_strap"]);
        let (ada, eve, a) = (all[0], all[1], home(&g, 0));
        let wall = g.place("timber_wall", a.x, a.z + 5000, 0);
        let mend = PlayerCommand::Repair { structure: wall };
        assert_eq!(g.try_as(ada, mend.clone()), Err(Refusal::NotPossibleHere {}), "nothing is damaged");
        begin(&mut g, &all);
        go(&mut g, eve, a.x, a.z + 8000);
        go(&mut g, ada, a.x, a.z + 3500);
        g.try_as(eve, PlayerCommand::Damage { structure: wall }).unwrap();
        assert_eq!(g.try_as(ada, mend.clone()), Err(Refusal::Busy {}), "the raider is at it");
        assert_eq!(g.try_as(eve, mend.clone()), Err(Refusal::NotYours {}));
        seconds(&mut g, 11);
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        let bag =
            |g: &Game| g.w.players().get(ada).unwrap().bag.slots().iter().flatten().map(|s| s.amount).sum::<u32>();
        let before = bag(&g);
        g.try_as(ada, mend.clone()).unwrap();
        assert!(bag(&g) < before, "mending costs goods");
        g.assert_balanced();
    }

    #[test]
    fn walls_eat_from_their_store_and_crumble_without_it() {
        for fill in [true, false] {
            let (mut g, all) = at_war_with(&[("Eve", 1)], |c| {
                c.balance.insert("raid_wall_hunger_seconds".into(), 60);
            });
            g.conjure(&["brick_panel", "iron_fitting", "cut_stone", "timber_beam", "iron_strap"]);
            let a = home(&g, 0);
            let store = g.place("wall_store", a.x - 6000, a.z, 0);
            let wall = g.place("palisade", a.x - 6000, a.z + 8000, 0);
            let beam = g.item("timber_beam");
            let held = |g: &Game| {
                let view = g.w.factory().view(g.w.content(), store).unwrap();
                view.inside.iter().filter(|s| s.item == beam).map(|s| s.amount).sum::<u32>()
            };
            if fill {
                g.act(PlayerCommand::Put { entity: store, item: beam, amount: 10 });
            }
            seconds(&mut g, 75);
            assert_eq!(held(&g), if fill { 9 } else { 0 }, "the first piece is due at once");
            g.assert_balanced();
            let looks: Vec<_> = g.w.store_looks(TeamId(0)).cloned().collect();
            let [look] = &looks[..] else { panic!("one store") };
            assert_eq!((look.store, look.joined, look.walls.values().sum::<u32>()), (store, 1, 1));
            assert_eq!(look.health_pct > 50, fill, "{look:?}");
            assert!(look.eats[&beam] > 0 && look.tools.is_empty() && look.parts.is_empty());
            g.w = loaded(&g.w, &g.w.sections()).unwrap();
            seconds(&mut g, 1);
            assert!(g.w.store_looks(TeamId(0)).eq(&looks), "worked out anew");
            begin(&mut g, &all);
            go(&mut g, all[1], a.x - 6000, a.z + 9200);
            g.w.take_events();
            g.try_as(all[1], PlayerCommand::Damage { structure: wall }).unwrap();
            let broke = g.w.take_events().contains(&Event::WallBroken { structure: wall });
            assert_eq!(broke, !fill, "fed: {fill}");
        }
    }

    fn give(g: &mut Game, player: PlayerId, item: &str) -> ItemId {
        let me = std::mem::replace(&mut g.me, player);
        g.conjure(&[item]);
        g.me = me;
        g.item(item)
    }
    fn rang(events: &[Event], tool: EntityId) -> usize {
        events.iter().filter(|e| matches!(e, Event::AlarmRang { tool: t, .. } if *t == tool)).count()
    }

    #[test]
    fn a_beaten_tripwire_stays_quiet_and_the_cutters_are_used_up() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        g.conjure(&["tripwire_set"]);
        let a = home(&g, 0);
        let wire = g.place("tripwire", a.x - 6000, a.z + 8000, 0);
        begin(&mut g, &all);
        let eve = all[1];
        let cutters = give(&mut g, eve, "wire_cutters");
        let felt = give(&mut g, eve, "clapper_felt");
        go(&mut g, eve, a.x - 6000, a.z + 5200);
        let beat = |item| PlayerCommand::BeatTool { structure: wire, item };
        assert_eq!(g.try_as(eve, beat(felt)), Err(Refusal::NotPossibleHere {}), "the wrong thing for a wire");
        g.try_as(eve, beat(cutters)).unwrap();
        assert_eq!(held(&g, eve, cutters), 19, "one of a stack of 20");
        assert_eq!(held(&g, eve, felt), 20);
        g.w.take_events();
        seconds(&mut g, 5);
        let events = g.w.take_events();
        assert!(events.contains(&Event::ToolBeaten { tool: wire }));
        go(&mut g, eve, a.x - 6000, a.z + 8000);
        seconds(&mut g, 2);
        assert_eq!(rang(&g.w.take_events(), wire), 0);
        g.assert_balanced();
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
    }

    /// How much of a whole life is left, in percent.
    fn life(g: &Game, player: PlayerId) -> i64 {
        let whole = g.w.fights().rules().life * 1000;
        g.w.fights().hurt(player).map_or(100, |h| h.life * 100 / whole)
    }

    /// Walks north for so many steps, without reading what the world tells meanwhile.
    fn north(g: &mut Game, player: PlayerId, steps: u32) -> Vec<Event> {
        let (right, forward) = (Axis::default(), Axis::new(127));
        g.try_as(player, PlayerCommand::Move { right, forward, turn: 0, jump: false, sprint: false }).unwrap();
        (0..steps).for_each(|_| g.w.advance());
        let events = g.w.take_events();
        let (right, forward) = (Axis::default(), Axis::default());
        g.try_as(player, PlayerCommand::Move { right, forward, turn: 0, jump: false, sprint: false }).unwrap();
        events
    }

    #[test]
    fn a_spike_bed_wounds_a_raider_and_a_plank_makes_it_harmless() {
        for planked in [false, true] {
            let (mut g, all) = at_war(&[("Eve", 1)]);
            g.conjure(&["plank", "nail", "iron_strap"]);
            let a = home(&g, 0);
            let (x, z) = (a.x - 6000, a.z + 8000);
            let bed = g.place("spike_bed", x, z, 0);
            g.run(1);
            assert_eq!(life(&g, all[0]), 100, "its owners know the way");
            begin(&mut g, &all);
            let eve = all[1];
            let plank = give(&mut g, eve, "plank");
            go(&mut g, eve, x, z - 2000);
            if planked {
                g.try_as(eve, PlayerCommand::BeatTool { structure: bed, item: plank }).unwrap();
                seconds(&mut g, 5);
            }
            g.w.take_events();
            let events = north(&mut g, eve, 60);
            // a fifth of a life at once, and a bleeding leg that has taken a little more by now
            let hurt = |g: &Game| (life(g, eve), g.w.fights().wounds(eve).map_or(0, |w| w.bleeds[5]));
            assert_eq!(hurt(&g), if planked { (100, 0) } else { (79, ff_world::BLEEDS) });
            assert_eq!(rang(&events, bed), usize::from(!planked));
            let stung = |e: &Event| matches!(e, Event::Struck { who, damage, .. } if *who == eve && *damage > 0);
            assert_eq!(events.iter().any(stung), !planked);
            g.w = loaded(&g.w, &g.w.sections()).unwrap();
            assert_eq!(hurt(&g), if planked { (100, 0) } else { (79, ff_world::BLEEDS) });
        }
    }

    #[test]
    fn a_snare_holds_a_raider_for_a_moment() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        g.conjure(&["rope", "iron_strap"]);
        let a = home(&g, 0);
        let (x, z) = (a.x - 6000, a.z + 8000);
        g.place("snare", x, z, 0);
        begin(&mut g, &all);
        let eve = all[1];
        go(&mut g, eve, x, z - 2000);
        north(&mut g, eve, 40);
        let on = |g: &Game| g.w.players().get(eve).unwrap().pos;
        let (caught, back) = (on(&g), Axis::new(-127));
        let leave = PlayerCommand::Move { right: Axis::default(), forward: back, turn: 0, jump: true, sprint: true };
        for _ in 0..4 {
            g.try_as(eve, leave.clone()).unwrap();
            seconds(&mut g, 1);
            assert_eq!(on(&g), caught);
        }
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        seconds(&mut g, 2);
        g.try_as(eve, leave).unwrap();
        seconds(&mut g, 2);
        assert!(on(&g).z < caught.z - 1000, "let go after five seconds");
    }

    #[test]
    fn a_site_holds_only_so_many_traps() {
        let (mut g, _) = at_war(&[("Eve", 1)]);
        g.conjure(&["rope", "iron_strap", "plank", "nail"]);
        let a = home(&g, 0);
        for (i, id) in ["snare", "spike_bed", "snare", "spike_bed"].iter().enumerate() {
            g.place(id, a.x - 9000 + 3000 * i as i32, a.z + 8000, 0);
        }
        assert_eq!(g.try_place("snare", a.x + 6000, a.z + 8000, 0), Err(Refusal::NotPossibleHere {}));
    }

    #[test]
    fn geese_hear_a_raider_and_soft_boots_get_closer() {
        for (boots, fed, heard) in [(false, true, 1), (true, true, 0), (false, false, 0)] {
            let (mut g, all) = at_war(&[("Eve", 1)]);
            g.conjure(&["timber_frame", "iron_wire", "fodder"]);
            let a = home(&g, 0);
            let pen = g.place("goose_pen", a.x - 6000, a.z + 14_000, 0);
            if fed {
                feed(&mut g, pen, a.x - 6000, a.z + 9500);
            }
            begin(&mut g, &all);
            if boots {
                give(&mut g, all[1], "soft_boots");
            }
            g.w.take_events();
            // About 8 metres from the pen. Standing there, geese call every 30 seconds.
            go(&mut g, all[1], a.x - 6000, a.z + 6000);
            g.w.take_events();
            seconds(&mut g, 31);
            assert_eq!(rang(&g.w.take_events(), pen), heard, "soft boots: {boots}");
        }
    }

    /// Walks there and puts one fodder into the pen or kennel.
    fn feed(g: &mut Game, home: EntityId, x: i32, z: i32) {
        g.conjure(&["fodder"]);
        g.walk(x, z);
        g.act(PlayerCommand::Put { entity: home, item: g.item("fodder"), amount: 1 });
    }

    #[test]
    fn dogs_tell_where_the_thief_of_a_key_part_is() {
        let mut kennel = None;
        let (mut g, all, bench, _, _) = with_a_part_and(|g, a| {
            g.conjure(&["carved_oak", "iron_grate", "leather"]);
            let id = g.place("kennel", a.x - 6000, a.z + 14_000, 0);
            feed(g, id, a.x - 6000, a.z + 9500);
            kennel = Some(id);
        });
        let kennel = kennel.unwrap();
        g.w.take_events();
        seconds(&mut g, 31);
        assert_eq!(rang(&g.w.take_events(), kennel), 0, "nothing to smell yet");
        let take = PlayerCommand::Take { entity: kennel, item: g.item("fodder"), amount: 1 };
        let a = home(&g, 0);
        go(&mut g, all[1], a.x - 6000, a.z + 9500);
        assert_eq!(g.try_as(all[1], take), Err(Refusal::NotPossibleHere {}), "the dogs' food stays");
        go(&mut g, all[1], a.x - 1000, a.z);
        pull(&mut g, all[1], bench);
        let barked = |e: &Event| matches!(e, Event::AlarmRang { tool, site: Some(_), .. } if *tool == kennel);
        assert!(g.w.take_events().iter().any(barked));
    }

    #[test]
    fn a_kennel_eats_its_fodder_and_keeps_it_over_a_save() {
        let (mut g, _) = at_war_with(&[("Eve", 1)], |c| {
            c.balance.insert("raid_fodder_seconds".into(), 10);
        });
        g.conjure(&["carved_oak", "iron_grate", "leather"]);
        let a = home(&g, 0);
        let kennel = g.place("kennel", a.x - 6000, a.z + 14_000, 0);
        feed(&mut g, kennel, a.x - 6000, a.z + 9500);
        let inside = |g: &Game| g.w.factory().view(g.w.content(), kennel).unwrap().inside.len();
        assert_eq!(inside(&g), 1);
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        assert_eq!(inside(&g), 1);
        seconds(&mut g, 11);
        assert_eq!(inside(&g), 0);
        g.assert_balanced();
    }

    /// Ada's fed kennel north of her start, and Eve on her land, not yet near it.
    fn with_hounds(more: &[(&str, i64)]) -> (Game, Vec<PlayerId>, EntityId, Pos) {
        with_hounds_and(&[("Eve", 1)], more)
    }
    fn with_hounds_and(names: &[(&str, u16)], more: &[(&str, i64)]) -> (Game, Vec<PlayerId>, EntityId, Pos) {
        let (mut g, all) = at_war_with(names, |c| {
            for (id, value) in more {
                assert!(c.balance.insert((*id).into(), *value).is_some(), "{id} is not in the balance files");
            }
        });
        g.conjure(&["carved_oak", "iron_grate", "leather"]);
        let a = home(&g, 0);
        let kennel = g.place("kennel", a.x - 6000, a.z + 14_000, 0);
        feed(&mut g, kennel, a.x - 6000, a.z + 9500);
        begin(&mut g, &all);
        go(&mut g, all[1], a.x - 6000, a.z - 6000);
        assert!(g.w.hounds().is_empty(), "too far off to smell anybody");
        (g, all, kennel, a)
    }

    /// Lets the world go on for so long, and counts how often this raider is taken hold of.
    fn holds(g: &mut Game, raider: PlayerId, seconds: u32) -> usize {
        let mut times = 0;
        for _ in 0..seconds {
            self::seconds(g, 1);
            let grip = |e: &Event| {
                let hound = PlayerId(BEASTS + 4);
                matches!(e, Event::Struck { by, who, damage: 0, .. } if *by == hound && *who == raider)
            };
            times += g.w.take_events().iter().filter(|e| grip(e)).count();
        }
        times
    }

    #[test]
    fn hounds_hold_a_raider_a_few_times_and_never_wound() {
        let (mut g, all, _, a) = with_hounds(&[]);
        let eve = all[1];
        // Their own people may stand beside them.
        go(&mut g, all[0], a.x - 6000, a.z + 8500);
        assert!(g.w.hounds().is_empty());
        let run =
            PlayerCommand::Move { right: Axis::default(), forward: Axis::new(127), turn: 0, jump: false, sprint: true };
        g.try_as(eve, run.clone()).unwrap();
        let mut held = None;
        for _ in 0..10 * 60 {
            g.run(1);
            let gripped =
                |e: &Event| matches!(e, Event::Struck { by: PlayerId(by), who, .. } if *by > BEASTS && *who == eve);
            if g.w.take_events().iter().any(gripped) {
                held = Some(g.w.players().get(eve).unwrap().pos);
                break;
            }
        }
        let held = held.expect("nobody took hold of her");
        assert_eq!(g.w.hounds().all().count(), 2);
        let near = g.w.game_near(g.w.step(), &[(held.x, held.z)], 30_000);
        assert_eq!(near.iter().filter(|s| s.kind == 4).count(), 2, "everybody near is told of them");
        // Saved while one holds her, it holds her all the same, and all goes on alike.
        let mut again = loaded(&g.w, &g.w.sections()).unwrap();
        for _ in 0..90 {
            g.try_as(eve, run.clone()).unwrap();
            again.apply(&Command::Player { player: eve, command: run.clone() }).unwrap();
            g.w.advance();
            again.advance();
        }
        assert!(again.sections() == g.w.sections());
        assert_eq!(g.w.players().get(eve).unwrap().pos, held);
        g.run(60);
        g.try_as(eve, run).unwrap();
        g.run(30);
        assert_ne!(g.w.players().get(eve).unwrap().pos, held, "let go");
        let stand = PlayerCommand::Move {
            right: Axis::default(),
            forward: Axis::default(),
            turn: 0,
            jump: false,
            sprint: false,
        };
        g.try_as(eve, stand).unwrap();
        g.w.take_events();
        assert_eq!(holds(&mut g, eve, 90), 3, "four times in a raid and no more");
        assert_eq!(life(&g, eve), 100);
        assert_eq!(life(&g, all[0]), 100);
        // Away from the kennel they give up and go in again.
        go(&mut g, eve, a.x - 6000, a.z - 48_000);
        seconds(&mut g, 40);
        assert_eq!(g.w.hounds().all().count(), 0);
        g.assert_balanced();
    }

    #[test]
    fn a_hound_that_is_struck_goes_home_and_stays_there() {
        let (mut g, all, _, a) = with_hounds(&[("hound_holds_per_raid", 0), ("hound_pack", 1)]);
        let eve = all[1];
        go(&mut g, eve, a.x - 6000, a.z + 8500);
        seconds(&mut g, 2);
        let first = g.w.hounds().all().next().expect("none came out").0;
        g.try_as(eve, PlayerCommand::Draw {}).unwrap();
        let swing = |g: &Game, step: u64| {
            let at = g.w.players().get(eve).unwrap().pos;
            let (_, h) = g.w.hounds().all().find(|(id, _)| *id == first)?;
            h.prey?;
            let (x, z) = (i64::from(h.x - at.x), i64::from(h.z - at.z));
            Some(PlayerCommand::Fight {
                seen: g.w.step() + 1,
                yaw: if (step / 90).is_multiple_of(2) { -70_000 } else { 70_000 },
                pitch: 30_000,
                turn: ff_combat::Field::looks(ff_combat::maths::atan2(-x, z)),
                reach: 0,
                buttons: if step % 90 < 40 { ff_combat::POWER } else { 0 },
                right: Axis::new(0),
                forward: Axis::new(0),
            })
        };
        let mut step = 0;
        while let Some(wish) = swing(&g, step) {
            let _ = g.try_as(eve, wish);
            g.run(1);
            step += 1;
            assert!(step < 60 * 60, "never struck: {:?}", g.w.hounds());
        }
        // The blade comes to rest first.
        seconds(&mut g, 15);
        seconds(&mut g, 8);
        g.try_as(eve, PlayerCommand::Sheathe {}).unwrap();
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        seconds(&mut g, 5);
        assert_eq!(g.w.hounds().all().count(), 0, "it stays in, though she stands before the kennel");
        g.assert_balanced();
    }

    #[test]
    fn bait_can_be_laid_among_hounds_and_calls_them_back() {
        let (mut g, all, kennel, a) = with_hounds(&[("hound_rest_seconds", 5), ("hound_holds_per_raid", 50)]);
        let eve = all[1];
        let bait = give(&mut g, eve, "drowsy_bait");
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        // They do not hold whoever is at it.
        let mut laid = false;
        for _ in 0..60 * 60 {
            let (x, z) = (a.x - 6000, a.z + 9500);
            let at = g.w.players().get(eve).unwrap().pos;
            let there = (at.x - x).abs() < 600 && (at.z - z).abs() < 600;
            let forward = Axis::new(if there { 0 } else { 127 });
            let walk = PlayerCommand::Move { right: Axis::new(0), forward, turn: 0, jump: false, sprint: false };
            g.try_as(eve, walk).unwrap();
            g.run(1);
            laid = there && g.try_as(eve, PlayerCommand::BeatTool { structure: kennel, item: bait }).is_ok();
            if laid {
                break;
            }
        }
        assert!(laid);
        assert_eq!(g.w.hounds().all().count(), 2);
        g.w.take_events();
        assert_eq!(holds(&mut g, eve, 4), 0);
        seconds(&mut g, 15);
        assert_eq!(g.w.hounds().all().count(), 0, "asleep");
        g.assert_balanced();
    }

    #[test]
    fn hounds_leave_one_they_have_held_enough_for_another() {
        // The longest rests and the largest pack are saved and loaded, too.
        let slow = [("hound_rest_seconds", 50), ("hound_pack", 6)];
        let (mut g, all, ..) = with_hounds(&slow);
        let a = home(&g, 0);
        go(&mut g, all[1], a.x - 6000, a.z + 1000);
        g.run(30);
        assert_eq!(g.w.hounds().all().count(), 6);
        loaded(&g.w, &g.w.sections()).unwrap();

        let (mut g, all, _, a) = with_hounds_and(&[("Eve", 1), ("Zoe", 1), ("Bea", 0)], &[]);
        let (eve, zoe) = (all[1], all[2]);
        go(&mut g, zoe, a.x - 9000, a.z - 6000);
        assert!(g.w.hounds().is_empty());
        go(&mut g, eve, a.x - 6000, a.z + 1000);
        g.w.take_events();
        let mut held = [0, 0];
        for _ in 0..150 {
            seconds(&mut g, 1);
            for e in g.w.take_events() {
                if let Event::Struck { by: PlayerId(by), who, .. } = e {
                    assert_eq!(by, BEASTS + 4);
                    held[usize::from(who == zoe)] += 1;
                }
            }
        }
        // Eve may have been held on her way there.
        assert!(held[0] >= 3 && held[1] == 4, "Eve is no decoy: {held:?}");
    }

    #[test]
    fn hungry_hounds_stay_in_and_soft_boots_get_closer() {
        for (boots, z, out) in [(false, 1000, 2), (true, 1000, 0), (true, 8500, 2)] {
            let (mut g, all, _, a) = with_hounds(&[]);
            if boots {
                give(&mut g, all[1], "soft_boots");
            }
            go(&mut g, all[1], a.x - 6000, a.z + z);
            seconds(&mut g, 1);
            assert_eq!(g.w.hounds().all().count(), out, "soft boots: {boots}, {z}");
        }
        let (mut g, all) = at_war(&[("Eve", 1)]);
        g.conjure(&["carved_oak", "iron_grate", "leather"]);
        let a = home(&g, 0);
        g.place("kennel", a.x - 6000, a.z + 14_000, 0);
        begin(&mut g, &all);
        go(&mut g, all[1], a.x - 6000, a.z + 8500);
        seconds(&mut g, 2);
        assert!(g.w.hounds().is_empty());
    }

    #[test]
    fn the_homing_stone_takes_a_raider_home() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let (eve, a, b) = (all[1], home(&g, 0), home(&g, 1));
        begin(&mut g, &all);
        go(&mut g, eve, a.x - 1000, a.z);
        assert_eq!(g.try_as(eve, PlayerCommand::UseHomingStone {}), Err(Refusal::NoSuchThing {}), "no stone yet");

        let (mut g, all) = at_war(&[("Eve", 1)]);
        let me = std::mem::replace(&mut g.me, all[1]);
        g.conjure(&["homing_core", "marble_slab"]);
        g.walk(b.x, b.z);
        g.place("homing_stone", b.x + 4000, b.z, 0);
        g.me = me;
        begin(&mut g, &all);
        go(&mut g, eve, a.x - 1000, a.z);
        assert_eq!(raiders(&g), [eve]);
        g.try_as(eve, PlayerCommand::UseHomingStone {}).unwrap();
        seconds(&mut g, 25);
        assert!(raiders(&g).is_empty());
        let stone = Pos::new(b.x + 4000, b.y, b.z);
        assert!(g.w.players().get(eve).unwrap().pos.within(stone, 2000), "beside the stone");
        g.assert_balanced();
    }

    /// A portcullis two metres from Ada's bench.
    fn with_a_gate() -> (Game, Vec<PlayerId>, EntityId, EntityId, ItemId, Pos) {
        let mut gate = None;
        let (g, all, bench, item, a) = with_a_part_and(|g, a| {
            g.conjure(&["iron_grate", "gearbox", "iron_chain"]);
            gate = Some(g.place("portcullis", a.x - 5000, a.z + 8000, 0));
        });
        (g, all, bench, gate.unwrap(), item, a)
    }
    fn down(g: &Game, gate: EntityId) -> bool {
        g.w.building().shut(gate) == Some(true)
    }

    #[test]
    fn a_portcullis_falls_when_a_part_is_pulled_and_rises_by_itself() {
        let (mut g, all, bench, gate, _, _) = with_a_gate();
        assert!(!down(&g, gate));
        pull(&mut g, all[1], bench);
        assert!(down(&g, gate));
        let open = PlayerCommand::SetDoor { entity: gate, shut: false };
        let near = home(&g, 0);
        go(&mut g, all[0], near.x - 5000, near.z + 6500);
        assert_eq!(g.try_as(all[0], open), Err(Refusal::Busy {}), "not even the owners");
        seconds(&mut g, 125);
        assert!(!down(&g, gate));
    }

    #[test]
    fn a_wedge_or_the_part_coming_back_raises_a_portcullis() {
        let (mut g, all, bench, gate, _, a) = with_a_gate();
        let eve = all[1];
        let wedge = give(&mut g, eve, "iron_wedge");
        pull(&mut g, eve, bench);
        go(&mut g, eve, a.x - 5000, a.z + 4000);
        g.try_as(eve, PlayerCommand::BeatTool { structure: gate, item: wedge }).unwrap();
        seconds(&mut g, 5);
        assert!(!down(&g, gate), "wedged");
        g.assert_balanced();

        let (mut g, all, bench, gate, _, _) = with_a_gate();
        pull(&mut g, all[1], bench);
        g.try_as(all[1], PlayerCommand::DropPart {}).unwrap();
        let ada = all[0];
        let near = home(&g, 0);
        go(&mut g, ada, near.x - 1500, near.z);
        g.try_as(ada, PlayerCommand::PickUpPart {}).unwrap();
        seconds(&mut g, 1);
        assert!(!down(&g, gate), "the part is back");
    }

    #[test]
    fn a_touchstone_tells_a_real_machine_and_a_false_one_gives_nothing() {
        let mut heart = None;
        let (mut g, all, bench, _, a) = with_a_part_and(|g, a| {
            g.conjure(&["plank", "iron_bar", "steel_frame", "iron_strap", "brick_panel", "hollow_heart"]);
            let decoy = g.place("shaping_bench", a.x - 5000, a.z + 8000, 0);
            g.act(PlayerCommand::Upgrade { entity: decoy });
            let hollow = g.item("hollow_heart");
            let put = PlayerCommand::PlacePart { machine: decoy, item: hollow };
            assert_eq!(g.attempt(put.clone()), Err(Refusal::NotPossibleHere {}), "switch it off first");
            g.act(PlayerCommand::SetSwitch { entity: decoy, on: false });
            g.act(put);
            heart = Some(decoy);
            g.assert_balanced();
        });
        let (ada, eve, heart) = (all[0], all[1], heart.unwrap());
        let look = |g: &Game, id| {
            let view = g.w.factory().view(g.w.content(), id).unwrap();
            (view.tier, view.key_part, view.part_missing)
        };
        assert_eq!(look(&g, heart), look(&g, bench), "to a client it has its part");
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        let stone = give(&mut g, eve, "touchstone");
        g.try_as(eve, PlayerCommand::BeatTool { structure: bench, item: stone }).unwrap();
        g.w.take_events();
        seconds(&mut g, 5);
        assert!(g.w.take_events().contains(&Event::WasReal { machine: bench }));
        go(&mut g, eve, a.x - 5000, a.z + 4000);
        g.try_as(eve, PlayerCommand::Steal { machine: heart }).unwrap();
        g.w.take_events();
        seconds(&mut g, 5);
        assert!(g.w.take_events().contains(&Event::WasFalse { machine: heart }));
        g.assert_balanced();
        // After the raid the owners take it out by switching the machine on.
        raid_is_over(&mut g);
        go(&mut g, ada, a.x - 5000, a.z + 4000);
        let hollow = g.item("hollow_heart");
        let had = held(&g, ada, hollow);
        g.try_as(ada, PlayerCommand::SetSwitch { entity: heart, on: true }).unwrap();
        assert_eq!(held(&g, ada, hollow), had + 1);
        assert!(look(&g, heart).2, "the part is missing again");
        g.assert_balanced();
    }

    fn as_player<T>(g: &mut Game, player: PlayerId, f: impl FnOnce(&mut Game) -> T) -> T {
        let me = std::mem::replace(&mut g.me, player);
        let out = f(g);
        g.me = me;
        out
    }
    fn yard_at(g: &mut Game, player: PlayerId, x: i32, z: i32) -> EntityId {
        as_player(g, player, |g| {
            let c = g.w.content().clone();
            for (item, n) in &c.machine(c.find_machine("cart_stop").unwrap()).unwrap().build_cost {
                let id = c.item(*item).unwrap().id.clone();
                while g.has(&id) < *n {
                    g.conjure(&[&id]);
                }
            }
            g.walk(x, z - 9000);
            g.place("cart_stop", x, z, 0)
        })
    }
    fn store(g: &mut Game, player: PlayerId, yard: EntityId, id: &str, amount: u32) {
        as_player(g, player, |g| {
            while g.has(id) < amount {
                g.conjure(&[id]);
            }
            let item = g.item(id);
            g.act(PlayerCommand::Put { entity: yard, item, amount });
        });
    }
    fn until(g: &mut Game, most: u64, what: &str, good: impl Fn(&Game) -> bool) {
        let start = g.w.tick();
        while !good(g) {
            assert!(g.w.tick() < start + most, "{what}");
            g.run(3);
            g.assert_balanced();
        }
    }

    /// A yard that may hold no more than so much of what is wanted swaps only that much, and a
    /// limit below what lies there of the goods on offer loses nothing.
    #[test]
    fn a_limit_on_a_yard_stops_a_swap_and_loses_nothing() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let (ada, eve) = (all[0], all[1]);
        let (a, b) = (home(&g, 0), home(&g, 1));
        let mine = yard_at(&mut g, ada, a.x, a.z + 14_000);
        let theirs = yard_at(&mut g, eve, b.x, b.z + 14_000);
        store(&mut g, eve, theirs, "plank", 100);
        store(&mut g, ada, mine, "iron_ore", 200);
        let (plank, ore) = (g.item("plank"), g.item("iron_ore"));
        for (item, most) in [(plank, 10), (ore, 50)] {
            let limit = PlayerCommand::SetStoreLimit { entity: theirs, item: Some(item), most: Some(most) };
            g.try_as(eve, limit).unwrap();
        }
        let barter = Barter { give: Stack { item: plank, amount: 10 }, want: Stack { item: ore, amount: 20 } };
        g.try_as(eve, PlayerCommand::OfferTrade { yard: theirs, offer: Some(barter) }).unwrap();
        let stop = |yard, load, only| RouteStop { yard, load, only, via: vec![], wait: None };
        let stops = vec![stop(mine, true, Some(ore)), stop(theirs, false, None), stop(mine, false, Some(plank))];
        go(&mut g, ada, a.x, a.z + 2000);
        g.try_as(ada, PlayerCommand::SetRoute { route: None, stops }).unwrap();
        let route = g.w.carts().routes().next().unwrap().0;
        let kind = g.line("cart");
        as_player(&mut g, ada, |g| {
            for (item, n) in g.w.content().transport(kind).unwrap().build_cost.clone() {
                let id = g.w.content().item(item).unwrap().id.clone();
                while g.has(&id) < n {
                    g.conjure(&[&id]);
                }
            }
        });
        g.try_as(ada, PlayerCommand::AssignCart { route, kind }).unwrap();
        until(&mut g, 20_000, "no planks come home", |g| g.inside(mine, "plank") == 20);
        g.run(2000);
        g.assert_balanced();
        assert_eq!((g.inside(theirs, "iron_ore"), g.inside(theirs, "plank")), (40, 80));
        assert_eq!(g.inside(mine, "plank"), 20);
    }

    /// Eve offers planks for iron ore. Ada's cart swaps them there and brings them home; in the
    /// raid hour Eve holds it up on the road.
    #[test]
    fn a_caravan_trades_between_teams_and_can_be_robbed_on_the_road() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        let (ada, eve) = (all[0], all[1]);
        let (a, b) = (home(&g, 0), home(&g, 1));
        let mine = yard_at(&mut g, ada, a.x, a.z + 14_000);
        let theirs = yard_at(&mut g, eve, b.x, b.z + 14_000);
        store(&mut g, eve, theirs, "plank", 100);
        store(&mut g, ada, mine, "iron_ore", 200);
        let (plank, ore) = (g.item("plank"), g.item("iron_ore"));
        let barter = Barter { give: Stack { item: plank, amount: 10 }, want: Stack { item: ore, amount: 20 } };
        let offer = |yard| PlayerCommand::OfferTrade { yard, offer: Some(barter) };
        assert_eq!(g.try_as(ada, offer(theirs)), Err(Refusal::NotPossibleHere {}), "not her yard");

        let part = g.w.content().machines.iter().flat_map(|m| &m.tiers).find_map(|t| t.key_part).unwrap();
        let heart = Barter { give: Stack { item: part, amount: 1 }, ..barter };
        let barter_heart = PlayerCommand::OfferTrade { yard: theirs, offer: Some(heart) };
        assert_eq!(g.try_as(eve, barter_heart), Err(Refusal::Invalid {}), "a key part is not for trade");
        let stop = |yard, load, only| RouteStop { yard, load, only, via: vec![], wait: None };
        let stops = vec![stop(mine, true, Some(ore)), stop(theirs, false, None), stop(mine, false, Some(plank))];
        let set = PlayerCommand::SetRoute { route: None, stops: stops.clone() };
        assert_eq!(g.try_as(ada, set.clone()), Err(Refusal::NotYours {}), "no offer there yet");
        g.try_as(eve, offer(theirs)).unwrap();
        go(&mut g, ada, a.x, a.z + 2000);
        g.try_as(ada, set).unwrap();
        let route = g.w.carts().routes().next().unwrap().0;
        let kind = g.line("cart");
        as_player(&mut g, ada, |g| {
            for (item, n) in g.w.content().transport(kind).unwrap().build_cost.clone() {
                let id = g.w.content().item(item).unwrap().id.clone();
                while g.has(&id) < n {
                    g.conjure(&[&id]);
                }
            }
        });
        g.try_as(ada, PlayerCommand::AssignCart { route, kind }).unwrap();
        let cart = g.w.carts().all().next().unwrap().0;

        // There with ore, back with planks: ten lots for two hundred ore.
        until(&mut g, 20_000, "no planks come home", |g| g.inside(mine, "plank") == 100);
        assert_eq!((g.inside(theirs, "iron_ore"), g.inside(theirs, "plank")), (200, 0));
        assert_eq!(g.inside(mine, "iron_ore"), 0);

        // Eve asks more. Ada changes how long her cart waits at home: that agrees to nothing.
        let dear = Barter { give: Stack { item: plank, amount: 1 }, ..barter };
        g.try_as(eve, PlayerCommand::OfferTrade { yard: theirs, offer: Some(dear) }).unwrap();
        let mut stops = stops;
        stops[1].wait = Some(TILL_FULL);
        let change = |stops: &[RouteStop]| PlayerCommand::SetRoute { route: Some(route), stops: stops.to_vec() };
        assert_eq!(g.try_as(ada, change(&stops)), Err(Refusal::Invalid {}), "that yard isn't hers");
        (stops[0].wait, stops[1].wait) = (Some(30), None);
        g.try_as(ada, change(&stops)).unwrap();
        assert_eq!(g.w.carts().terms(route, 1), Some(barter));
        g.try_as(eve, offer(theirs)).unwrap();

        // Another load, and this time Eve lies in wait.
        store(&mut g, eve, theirs, "plank", 100);
        store(&mut g, ada, mine, "iron_ore", 200);
        let rob = PlayerCommand::RobCart { cart };
        assert_eq!(g.try_as(eve, rob.clone()), Err(Refusal::NotPossibleHere {}), "no raid");
        until(&mut g, 3000, "it doesn't set out", |g| {
            let c = g.w.carts().get(cart).unwrap();
            c.stop == 1 && matches!(c.phase, Phase::Road { .. })
        });
        let place = |g: &Game| g.w.carts().place(g.w.carts().get(cart).unwrap(), g.w.tick(), &**g.w.map());
        // She walks to the road, and then the raid hour begins.
        let road = g.w.carts().route(route).unwrap().roads[0].clone();
        go(&mut g, eve, (road[0].x + road[1].x) / 2, (road[0].z + road[1].z) / 2);
        begin(&mut g, &all);
        until(&mut g, 6000, "it doesn't pass", |g| place(g).within(g.w.players().get(eve).unwrap().pos, 2500));
        assert_eq!(raiders(&g), [eve], "near the caravan she is in the raid");
        let load = g.w.carts().get(cart).unwrap().luggage.items().next().unwrap();
        g.w.take_events();
        g.try_as(eve, rob.clone()).unwrap();
        let heard = g.w.take_events();
        assert!(heard.iter().any(|e| matches!(e, Event::CartRobbed { cart: c, .. } if *c == cart)));
        assert!(heard.iter().any(|e| matches!(e, Event::InSack { item, .. } if *item == load.0)));
        assert!(matches!(g.w.carts().get(cart).unwrap().phase, Phase::Held { .. }));
        assert!(g.w.carts().get(cart).unwrap().luggage.count(load.0) < load.1);
        g.assert_balanced();

        // It stands where it was, also after saving and loading, and drives on later.
        let stands = place(&g);
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        seconds(&mut g, 20);
        assert_eq!(place(&g), stands);
        seconds(&mut g, 15);
        assert!(matches!(g.w.carts().get(cart).unwrap().phase, Phase::Road { .. }));
        // What she took counts once she is away from the carts and home.
        go(&mut g, eve, b.x, b.z - 20_000);
        until(&mut g, 4000, "she doesn't get home", |g| {
            raiders(g).is_empty() && count(g, eve, "iron_ore") + count(g, eve, "plank") > 0
        });
    }

    /// Ada's clockwork guard 8 m north of her, looking north, and the raid has begun.
    fn guarded(lazy: bool) -> (Game, Vec<PlayerId>, EntityId, Pos) {
        let (mut g, all) = at_war_with(&[("Eve", 1)], |c| {
            if lazy {
                c.balance.insert("clockwork_guard_strike_every_steps".into(), 1_000_000);
                c.balance.insert("clockwork_guard_blocks_of_ten".into(), 0);
            }
        });
        g.conjure(&["guard_body", "bronze_bar"]);
        let a = home(&g, 0);
        let post = g.place("clockwork_guard", a.x, a.z + 8000, 0);
        begin(&mut g, &all);
        (g, all, post, Pos::new(a.x, 0, a.z + 8000))
    }
    /// The guards of a base that have stepped off.
    fn out(g: &Game) -> Vec<(PlayerId, Pos)> {
        g.w.guards().filter(|(id, ..)| id.0 >= BASE_GUARDS).map(|(id, pos, _)| (id, pos)).collect()
    }
    fn flat(a: Pos, b: Pos) -> f64 {
        f64::from(a.x - b.x).hypot(f64::from(a.z - b.z))
    }

    #[test]
    fn a_clockwork_guard_steps_off_fights_and_goes_back() {
        let (mut g, all, _, at) = guarded(false);
        let (ada, eve) = (all[0], all[1]);
        go(&mut g, ada, at.x + 5000, at.z);
        go(&mut g, ada, at.x + 5000, at.z + 6000);
        seconds(&mut g, 2);
        assert_eq!(out(&g), [], "its own people it leaves alone");
        go(&mut g, ada, at.x + 5000, at.z - 8000);
        go(&mut g, eve, at.x, at.z + 24_000);
        seconds(&mut g, 2);
        assert_eq!(out(&g), [], "too far to see");
        go(&mut g, eve, at.x, at.z + 11_000);
        while life(&g, eve) == 100 {
            assert!(g.w.raids().is_raided(TeamId(0)), "it never strikes her: {:?}", out(&g));
            g.run(1);
        }
        let [(_, there)] = out(&g)[..] else { panic!("one is out") };
        assert!(flat(there, at) > 5000.0, "it came to her: {there:?}");
        // It goes on in the same way after loading.
        let mut again = loaded(&g.w, &g.w.sections()).unwrap();
        for _ in 0..300 {
            again.advance();
            g.w.advance();
        }
        assert_eq!(again.sections(), g.w.sections());
        // She runs, and it only follows as far as its leash.
        g.w.take_events();
        go(&mut g, eve, at.x, at.z + 40_000);
        seconds(&mut g, 20);
        assert!(raiders(&g) == [eve] && out(&g).is_empty(), "back at its post: {:?}", out(&g));
        // Nor does it stay out when the raid ends.
        go(&mut g, eve, at.x, at.z + 11_000);
        seconds(&mut g, 2);
        assert_eq!(out(&g).len(), 1);
        raid_is_over(&mut g);
        g.run(6);
        assert_eq!(out(&g), []);
        loaded(&g.w, &g.w.sections()).unwrap();
        g.assert_balanced();
    }

    #[test]
    fn a_clockwork_guard_struck_down_stays_down_until_the_raid_is_over() {
        let (mut g, all, post, at) = guarded(true);
        let (ada, eve) = (all[0], all[1]);
        assert_eq!(g.try_as(ada, PlayerCommand::Remove { entity: post }), Err(Refusal::Busy {}), "not in a raid");
        go(&mut g, eve, at.x, at.z + 8000);
        seconds(&mut g, 3);
        let guard = out(&g)[0].0;
        strike(&mut g, eve, guard, |g| !g.w.raids().works(g.w.tick(), post));
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        seconds(&mut g, 40);
        assert_eq!(out(&g), [], "she stands before its post and nothing comes");
        assert!(!g.w.raids().works(g.w.tick(), post));
        raid_is_over(&mut g);
        assert!(g.w.raids().works(g.w.tick(), post));
        g.try_as(ada, PlayerCommand::Remove { entity: post }).unwrap();
        g.assert_balanced();
    }

    /// Whoever plays alone has wound it up: once it comes again, and then it is as with any other.
    #[test]
    fn a_wound_up_guard_gets_up_once_for_who_plays_alone() {
        let (mut g, all) = at_war_with(&[("Eve", 1)], |c| {
            c.balance.insert("clockwork_guard_strike_every_steps".into(), 1_000_000);
            c.balance.insert("clockwork_guard_blocks_of_ten".into(), 0);
        });
        let (ada, eve) = (all[0], all[1]);
        g.conjure(&["guard_body", "bronze_bar"]);
        let a = home(&g, 0);
        let (post, at) = (g.place("clockwork_guard", a.x, a.z + 8000, 0), Pos::new(a.x, 0, a.z + 8000));
        let key = g.item("winding_key");
        let wind = PlayerCommand::PlacePart { machine: post, item: key };
        go(&mut g, ada, at.x + 3000, at.z);
        assert_eq!(g.attempt(wind.clone()), Err(Refusal::NotEnoughItems {}));
        g.conjure(&["winding_key"]);
        let had = count(&g, ada, "winding_key");
        g.act(wind.clone());
        assert_eq!((count(&g, ada, "winding_key"), g.w.wound_up(TeamId(0)).count()), (had - 1, 1));
        assert_eq!(g.attempt(wind.clone()), Err(Refusal::NotPossibleHere {}), "it is wound up");
        // Taken down it gives the key back.
        g.act(PlayerCommand::Remove { entity: post });
        assert_eq!(count(&g, ada, "winding_key"), had);
        let post = g.place("clockwork_guard", a.x, a.z + 8000, 0);
        let wind = PlayerCommand::PlacePart { machine: post, item: key };
        g.act(wind.clone());
        g.assert_balanced();

        go(&mut g, ada, a.x, a.z);
        begin(&mut g, &all);
        assert!(g.attempt(wind).is_err(), "not in a raid");
        go(&mut g, eve, at.x, at.z + 8000);
        seconds(&mut g, 3);
        let guard = out(&g)[0].0;
        g.w.take_events();
        strike(&mut g, eve, guard, |g| g.w.fights().has_fallen(guard));
        assert!(told(&mut g).contains(&(0, Event::GuardRises { post })));
        assert!(g.w.raids().works(g.w.tick(), post) && g.w.wound_up(TeamId(0)).count() == 0);
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        while g.w.fights().has_fallen(guard) || out(&g).is_empty() {
            assert!(g.w.raids().is_raided(TeamId(0)), "it never comes again");
            seconds(&mut g, 1);
        }
        strike(&mut g, eve, guard, |g| !g.w.raids().works(g.w.tick(), post));
        seconds(&mut g, 40);
        assert_eq!(out(&g), [], "once, and not for ever");
        g.assert_balanced();
    }

    #[test]
    fn a_guard_is_wound_up_by_nobody_who_has_mates() {
        let (mut g, _) = at_war(&[("Bea", 0), ("Eve", 1)]);
        g.conjure(&["guard_body", "bronze_bar", "winding_key"]);
        let a = home(&g, 0);
        let post = g.place("clockwork_guard", a.x, a.z + 3000, 0);
        let wind = PlayerCommand::PlacePart { machine: post, item: g.item("winding_key") };
        assert_eq!(g.attempt(wind), Err(Refusal::NotPossibleHere {}));
    }

    /// A raider's key winds back all of it, so it stays the short way.
    #[test]
    fn a_key_beats_a_wound_up_guard_at_once() {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        g.conjure(&["guard_body", "bronze_bar", "winding_key"]);
        let a = home(&g, 0);
        let post = g.place("clockwork_guard", a.x, a.z + 3000, 0);
        let key = g.item("winding_key");
        g.act(PlayerCommand::PlacePart { machine: post, item: key });
        for id in ["winding_key", "soft_boots"] {
            give(&mut g, all[1], id);
        }
        begin(&mut g, &all);
        go(&mut g, all[1], a.x + 20_000, a.z - 11_000);
        go(&mut g, all[1], a.x, a.z - 11_000);
        go(&mut g, all[1], a.x + 1500, a.z + 1000);
        g.try_as(all[1], PlayerCommand::BeatTool { structure: post, item: key }).unwrap();
        seconds(&mut g, 5);
        assert!(!g.w.raids().works(g.w.tick(), post) && g.w.wound_up(TeamId(0)).count() == 0);
        g.assert_balanced();
    }

    #[test]
    fn soft_boots_and_a_key_get_past_a_clockwork_guard_from_behind() {
        for boots in [false, true] {
            let (mut g, all, post, at) = guarded(true);
            let eve = all[1];
            let key = give(&mut g, eve, "winding_key");
            if boots {
                give(&mut g, eve, "soft_boots");
            }
            // Round it, out of its sight.
            go(&mut g, eve, at.x + 20_000, at.z - 6000);
            go(&mut g, eve, at.x, at.z - 6000);
            go(&mut g, eve, at.x, at.z - 2000);
            seconds(&mut g, 1);
            assert_eq!(out(&g).is_empty(), boots, "it feels a heavy step behind it");
            if !boots {
                continue;
            }
            g.try_as(eve, PlayerCommand::BeatTool { structure: post, item: key }).unwrap();
            seconds(&mut g, 5);
            assert!(!g.w.raids().works(g.w.tick(), post), "wound back");
            go(&mut g, eve, at.x + 3000, at.z - 2000);
            go(&mut g, eve, at.x + 3000, at.z + 5000);
            seconds(&mut g, 3);
            assert_eq!(out(&g), []);
            g.w = loaded(&g.w, &g.w.sections()).unwrap();
            g.assert_balanced();
        }
    }

    /// A row of one kind of wall north of Ada; Eve is before it with hooks in her bag.
    fn before_a_wall(kind: &str, more: impl FnOnce(&mut Game, Pos)) -> (Game, PlayerId, EntityId, ItemId, Pos) {
        let (mut g, all) = at_war(&[("Eve", 1)]);
        g.conjure(&["plank", "peg", "timber_beam", "iron_strap", "alarm_works", "steel_frame", "nail"]);
        let a = home(&g, 0);
        let at = Pos::new(a.x, 0, a.z + 6000);
        let wall = g.place(kind, at.x, at.z, 0);
        more(&mut g, at);
        begin(&mut g, &all);
        let eve = all[1];
        let hook = give(&mut g, eve, "grappling_hook");
        go(&mut g, eve, at.x + 12_000, at.z + 1500);
        go(&mut g, eve, at.x, at.z + 1500);
        (g, eve, wall, hook, at)
    }

    #[test]
    fn a_hook_takes_a_raider_over_a_wall_without_a_sound() {
        let mut bell = EntityId(0);
        let (mut g, eve, wall, hook, at) = before_a_wall("palisade", |g, at| {
            bell = g.place("alarm_bell", at.x - 9000, at.z - 2000, 0);
        });
        let had = held(&g, eve, hook);
        g.w.take_events();
        let climb = PlayerCommand::BeatTool { structure: wall, item: hook };
        g.try_as(eve, climb.clone()).unwrap();
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        seconds(&mut g, 7);
        let up = g.w.players().get(eve).unwrap().pos;
        assert!(up.y >= g.w.map().height(at.x, at.z) + 3500, "she stands on top: {up:?}");
        assert_eq!(rang(&g.w.take_events(), bell), 0);
        assert_eq!(held(&g, eve, hook), had - 1);
        go(&mut g, eve, at.x, at.z - 3000);
        seconds(&mut g, 1);
        assert!(g.w.players().get(eve).unwrap().pos.y < up.y - 3000, "and jumps down inside");
        // The wall is as good as it was, for a second hook as well.
        assert!(!g.w.raids().is_broken(wall));
        g.try_as(eve, climb).unwrap();
        g.assert_balanced();
    }

    #[test]
    fn a_hook_only_reaches_so_far() {
        // Three walls on each other are 12 m.
        let (mut g, eve, wall, hook, _) = before_a_wall("palisade", |g, at| {
            let kind = kind(g.w.content(), "palisade");
            let low = floor(&g.w, size(g.w.content(), &kind).unwrap(), at.x, at.z, 0).y;
            for n in 1..3 {
                let pos = Pos::new(at.x, low + 4000 * n, at.z);
                g.try_as(g.me, PlayerCommand::Place { kind: kind.clone(), pos, turn: QuarterTurn::new(0) }).unwrap();
            }
        });
        let climb = |item| PlayerCommand::BeatTool { structure: wall, item };
        assert_eq!(g.try_as(eve, climb(hook)), Err(Refusal::Blocked {}));
        let felt = give(&mut g, eve, "clapper_felt");
        assert!(g.try_as(eve, climb(felt)).is_err());
    }

    #[test]
    fn a_hook_reaches_nothing_behind_a_wall() {
        let mut behind = vec![];
        let (mut g, eve, _, hook, _) = before_a_wall("palisade", |g, at| {
            let palisade = kind(g.w.content(), "palisade");
            let low = floor(&g.w, size(g.w.content(), &palisade).unwrap(), at.x, at.z, 0).y;
            for n in 1..3 {
                g.conjure(&["timber_beam", "iron_strap"]);
                let pos = Pos::new(at.x, low + 4000 * n, at.z);
                let place = PlayerCommand::Place { kind: palisade.clone(), pos, turn: QuarterTurn::new(0) };
                g.try_as(g.me, place).unwrap();
            }
            g.conjure(&["timber_beam", "iron_strap", "plank", "peg", "nail"]);
            behind.push(g.place("timber_stairs", at.x, at.z - 2310, 2));
        });
        for structure in behind {
            let climb = PlayerCommand::BeatTool { structure, item: hook };
            assert_eq!(g.try_as(eve, climb), Err(Refusal::Blocked {}));
        }
    }

    #[test]
    fn who_walks_on_climbs_nothing() {
        let (mut g, eve, wall, hook, _) = before_a_wall("palisade", |_, _| {});
        let climb = PlayerCommand::BeatTool { structure: wall, item: hook };
        let step = |forward| PlayerCommand::Move {
            right: Axis::new(0),
            forward: Axis::new(forward),
            turn: 0,
            jump: false,
            sprint: true,
        };
        g.try_as(eve, step(127)).unwrap();
        assert_eq!(g.try_as(eve, climb.clone()), Err(Refusal::Busy {}));
        g.try_as(eve, step(0)).unwrap();
        g.try_as(eve, climb).unwrap();
    }

    #[test]
    fn nobody_steals_a_key_part_from_the_saddle() {
        let (mut g, all, bench, _, _) = with_a_part_and(|_, _| {});
        let eve = all[1];
        let me = std::mem::replace(&mut g.me, eve);
        g.conjure(&["plank", "timber_beam", "iron_bar", "rope", "leather", "iron_strap", "linen_cloth", "fodder"]);
        let kind = kind(g.w.content(), "riding_horse");
        let pos = g.pos().plus(Pos::new(0, 0, 2500));
        g.attempt(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) }).unwrap();
        let horse = g.w.animals().all().last().unwrap().0;
        let steal = PlayerCommand::Steal { machine: bench };
        // Getting on lets go of the part.
        g.attempt(steal.clone()).unwrap();
        g.attempt(PlayerCommand::Mount { entity: horse }).unwrap();
        seconds(&mut g, 10);
        assert!(has_part(&g, bench));
        assert_eq!(g.attempt(steal), Err(Refusal::Busy {}));
        g.me = me;
    }

    #[test]
    fn nobody_climbs_or_rides_with_a_key_part() {
        let mut wall = EntityId(0);
        let (mut g, all, bench, _, a) = with_a_part_and(|g, a| {
            g.conjure(&["timber_beam", "iron_strap"]);
            wall = g.place("palisade", a.x, a.z + 6000, 0);
        });
        let eve = all[1];
        let hook = give(&mut g, eve, "grappling_hook");
        pull(&mut g, eve, bench);
        assert!(!has_part(&g, bench));
        go(&mut g, eve, a.x, a.z + 4500);
        let climb = PlayerCommand::BeatTool { structure: wall, item: hook };
        assert_eq!(g.try_as(eve, climb.clone()), Err(Refusal::Busy {}));
        g.try_as(eve, PlayerCommand::DropPart {}).unwrap();
        g.try_as(eve, climb).unwrap();
        g.assert_balanced();
    }

    #[test]
    fn a_mirror_tower_does_not_see_through_walls() {
        for hidden in [false, true] {
            let (mut g, all) = at_war(&[("Eve", 1), ("Kim", 1), ("Lea", 1)]);
            g.conjure(&["brass_mirror", "steel_frame", "oil_lantern", "timber_beam", "iron_strap"]);
            let a = home(&g, 0);
            let tower = g.place("mirror_tower", a.x - 12_000, a.z, 0);
            if hidden {
                let kind = kind(g.w.content(), "palisade");
                for (n, x) in
                    [(0, -4000), (0, 0), (0, 4000), (1, -4000), (1, 0), (1, 4000), (2, -4000), (2, 0), (2, 4000)]
                {
                    let (at, turn) = (Pos::new(a.x + 6000, 0, a.z + 6000 + x), QuarterTurn::new(1));
                    let y = g.w.map().height(at.x, at.z).max(g.w.map().height(a.x, a.z)) + 4000 * n;
                    let place = PlayerCommand::Place { kind: kind.clone(), pos: Pos::new(at.x, y, at.z), turn };
                    while g.has("timber_beam") < 6 || g.has("iron_strap") < 4 {
                        g.conjure(&["timber_beam", "iron_strap"]);
                    }
                    g.try_as(g.me, place).unwrap();
                }
            }
            begin(&mut g, &all);
            for (n, raider) in all[1..].iter().enumerate() {
                go(&mut g, *raider, a.x + 26_000, a.z + 6000);
                go(&mut g, *raider, a.x + 7500, a.z + 5000 + n as i32 * 900);
            }
            seconds(&mut g, 40);
            g.w.take_events();
            seconds(&mut g, 40);
            let seen = rang(&g.w.take_events(), tower);
            assert_eq!(seen == 0, hidden, "rang {seen} times");
        }
    }
}

#[test]
fn a_signed_up_team_cannot_hide_its_goods_in_a_parcel() {
    let (mut g, [ada, bea, _]) = teams();
    let chest = {
        let c = g.w.content().clone();
        let BuildKind::Machine { id } = kind(&c, "chest") else { panic!("a chest is a machine") };
        for (item, n) in &c.machine(id).unwrap().build_cost {
            while g.has(&c.item(*item).unwrap().id) < *n {
                g.conjure(&[&c.item(*item).unwrap().id]);
            }
        }
        let (x, z) = (g.pos().x, g.pos().z);
        g.place("chest", x, z - 4500, 0)
    };
    // No begun stacks in the bag, or they would take some of it back.
    g.conjure(&["nail"]);
    let bag: Vec<Stack> = g.w.players().get(g.me).unwrap().bag.slots().iter().flatten().copied().collect();
    for Stack { item, amount } in bag {
        g.act(PlayerCommand::Put { entity: chest, item, amount });
    }
    while g.w.players().get(g.me).unwrap().bag.slots().iter().any(Option::is_none) {
        g.conjure(&["cut_stone"]);
    }
    hour_ahead(&mut g);
    [ada, bea].into_iter().for_each(|p| sign_up(&mut g, p).unwrap());
    let all = PlayerCommand::RemoveMany { entities: Marked::new(&[chest]).unwrap() };
    assert_eq!(g.try_as(ada, all), Err(Refusal::Busy {}));
    assert!(g.w.parcels().is_empty());
    g.assert_balanced();
}

#[test]
fn no_raid_opens_while_the_plague_is_about() {
    let (mut g, [ada, bea, eve]) = teams_with(|c| {
        c.finds.clear();
        c.calls.retain(|k| k.pauses_raids);
        for (id, value) in [("call_gap_min_minutes", 1), ("call_gap_max_minutes", 1), ("call_warning_minutes", 5)] {
            c.balance.insert(id.into(), value);
        }
    });
    // Agreed before anybody has heard of it.
    seconds(&mut g, 50);
    assert!(g.w.calls().is_empty());
    hour_ahead(&mut g);
    [ada, bea, eve].into_iter().for_each(|p| sign_up(&mut g, p).unwrap());
    seconds(&mut g, 21);
    assert!(!g.w.calls().is_empty(), "foretold");
    g.w.take_events();
    server(&mut g.w, ServerCommand::MatchHere { hour: HOUR }).unwrap();
    let none = Event::NoRaid { hour: HOUR };
    assert_eq!(told(&mut g), [(0, none.clone()), (1, none)]);
}

#[test]
fn a_site_holds_three_defence_tools() {
    let mut g = Game::new(easy_content(true));
    g.conjure(&["tripwire_set"; 4]);
    let at = g.pos();
    let place = |g: &mut Game, n: i32| g.try_place("tripwire", at.x - 9000 + n * 5000, at.z + 4000, 0).map(|_| ());
    for n in 0..3 {
        place(&mut g, n).unwrap();
    }
    assert_eq!(place(&mut g, 3), Err(Refusal::NoRoom {}));
}

#[test]
fn nothing_is_laid_down_from_signing_up_on() {
    let (mut g, [ada, _, _]) = teams();
    g.conjure(&["plank"]);
    let item = g.item("plank");
    let drop = PlayerCommand::DropItems { item, amount: 1 };
    hour_ahead(&mut g);
    sign_up(&mut g, ada).unwrap();
    let had = g.has("plank");
    assert_eq!(g.attempt(drop.clone()), Err(Refusal::Busy {}));
    assert_eq!((g.has("plank"), g.w.parcels().len()), (had, 0));
    g.try_as(ada, PlayerCommand::CancelSignUp {}).unwrap();
    g.act(drop);
    assert_eq!(g.w.parcels().len(), 1);
}
