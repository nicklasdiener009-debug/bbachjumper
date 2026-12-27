//! The server tells the world when the next full hour begins, and players sign up for it.

#[path = "common/clocked.rs"]
mod clocked;
mod common;

use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_client_core::{key, Felt, Fingers, Note, RaidLoot, RaidTaker, SignSeen, Use};
use ff_content::ItemId;
use ff_server::Options;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const HOUR: u32 = 500_000;

/// It is always half an hour before the full hour.
fn half_past() -> Duration {
    Duration::from_secs(u64::from(HOUR) * 3600 - 1800)
}

#[test]
fn two_teams_sign_up_and_a_restart_keeps_it() {
    let mut content = easy_content();
    content.balance.insert("raid_first_stage".into(), 1);
    content.balance.insert("raid_first_played_hours".into(), 0);
    let options = || Options { clock: half_past, ..open() };
    // On the game's clock: without waiting, a busy machine used up the 30 s before the real
    // network had let anybody in.
    let mut s = Stage::with("raid-hour", Duration::ZERO, content).on_the_clock();
    s.server.take();
    s.start(options());
    let (ada, eve) = (s.join("Ada", 0), s.join("Eve", 1));
    s.run(120);
    let known = |s: &Stage| s.server().game().world.raids().next_hour().map(|(hour, _)| hour);
    assert_eq!(known(&s), Some(HOUR));
    let sign_up = PlayerCommand::SignUp { hour: HOUR };
    s.act(ada, sign_up.clone());
    s.act(eve, sign_up.clone());
    assert_eq!(s.attempt(eve, PlayerCommand::SignUp { hour: HOUR + 1 }), Err(Refusal::Invalid {}));

    // Saves from before key parts, wall stores and hollow hearts lack the three empty lists
    // at the end of the raids (section 9, version 1). They are brought up on loading.
    let today = ff_save::State::sections(s.server().game());
    let mut old = today.clone();
    let raids = old.iter_mut().find(|section| section.id == 9).unwrap();
    assert_eq!(raids.version, 3);
    assert_eq!(raids.bytes.split_off(raids.bytes.len() - 3), [0, 0, 0]);
    raids.version = 1;
    let file = ff_save::encode(&ff_save::Head::new(1, 1, [0; 32], &old), &old);
    assert_eq!(ff_save::decode(&file).unwrap().1, today);

    // The server is killed. What was agreed comes back out of the log.
    s.players.clear();
    s.server.take();
    s.start(options());
    s.run(120);
    assert_eq!(known(&s), Some(HOUR));
    assert!(s.server().game().world.raids().parts_locked(TeamId(0)));
    let ada = s.join("Ada", 0);
    assert_eq!(s.attempt(ada, sign_up), Err(Refusal::Busy {}));
    s.act(ada, PlayerCommand::CancelSignUp {});
}

/// Milliseconds since 1970, as the test wants them.
static NOW: AtomicU64 = AtomicU64::new(0);
fn set_by_hand() -> Duration {
    Duration::from_millis(NOW.load(Ordering::Relaxed))
}
/// Like `Stage::until`, while this clock goes on with the world.
fn until_by(clock: &AtomicU64, s: &mut Stage, what: &str, so: impl Fn(&Stage) -> bool) {
    for _ in 0..60 * 120 {
        if so(s) {
            return;
        }
        clock.fetch_add(STEP_US / 1000 + 1, Ordering::Relaxed);
        s.frame();
    }
    panic!("no {what} within two minutes");
}
fn until(s: &mut Stage, what: &str, so: impl Fn(&Stage) -> bool) {
    until_by(&NOW, s, what, so);
}
fn structure(s: &Stage, who: usize, id: &str, x: i32, z: i32) -> PlayerCommand {
    let id = s.content.find_structure(id).unwrap();
    let pos = Pos::new(x, s.players[who].client.me().pos.y, z);
    PlayerCommand::Place { kind: BuildKind::Structure { id }, pos, turn: QuarterTurn::default() }
}

/// Without a lobby the server lets the teams of its world raid each other. A broken wall and
/// a broken door are the same to the server and to everybody who looks on.
#[test]
fn a_raid_inside_the_world() {
    let mut content = easy_content();
    for (id, value) in [
        ("raid_first_stage", 1),
        ("raid_first_played_hours", 0),
        ("raid_sign_up_closes_seconds", 5),
        ("raid_length_seconds", 90),
        ("raid_present_seconds", 30),
        ("raid_ram_health_1", 400),
        ("raid_sack_value_stage_1", 1_000_000),
    ] {
        content.balance.insert(id.into(), value);
    }
    let mut s = Stage::with("raid-here", FAST, content);
    s.server.take();
    let hour = u64::from(HOUR) * 3_600_000;
    NOW.store(hour - 60_000, Ordering::Relaxed);
    s.start(Options { clock: set_by_hand, ..open() });
    let (ada, eve) = (s.join("Ada", 0), s.join("Eve", 1));
    let world = |s: &Stage| s.server().game().world.raids().next_hour().is_some();
    until(&mut s, "hour ahead", world);
    s.conjure(ada, &["plank", "peg", "iron_bar"]);
    let at = s.players[ada].client.me().pos;
    let wall = structure(&s, ada, "timber_wall", at.x + 2000, at.z + 3000);
    let wall = s.build(ada, wall);
    let door = structure(&s, ada, "timber_door", at.x + 2000, at.z - 3000);
    let door = s.build(ada, door);
    s.act(ada, PlayerCommand::SetDoor { entity: door, shut: true });
    let id = s.content.find_machine("chest").unwrap();
    let pos = Pos::new(at.x, at.y, at.z + 6000);
    let chest =
        s.build(ada, PlayerCommand::Place { kind: BuildKind::Machine { id }, pos, turn: QuarterTurn::default() });
    s.conjure(ada, &["plank"]);
    let item = s.content.find_item("plank").unwrap();
    s.act(ada, PlayerCommand::Put { entity: chest, item, amount: 20 });
    [ada, eve].into_iter().for_each(|p| s.act(p, PlayerCommand::SignUp { hour: HOUR }));

    until(&mut s, "raid", |s| s.server().game().world.raids().is_raided(TeamId(0)));
    let sight = |s: &Stage, who: usize| s.players[who].client.raid_sight().cloned();
    until(&mut s, "sight of it", |s| sight(s, ada).is_some() && sight(s, eve).is_some());
    let seen = sight(&s, eve).unwrap();
    assert_eq!(seen.foes, ["Ada"]);
    assert!(seen.attack.is_some_and(|a| a.land.is_some() && !a.inside));
    s.players[eve].client.send(walk(-127, 0));
    until(&mut s, "way there", |s| s.players[eve].client.me().pos.x < at.x + 2000);
    s.players[eve].client.send(walk(0, 0));
    until(&mut s, "a raider", |s| s.server().game().world.raids().visitors().count() == 1);

    let inside = |s: &Stage, who: Option<usize>| {
        let building = match who {
            Some(who) => s.players[who].client.building(),
            None => s.server().game().world.building(),
        };
        let mut all = vec![];
        let area = Box3::standing(Pos::new(at.x + 2000, at.y, at.z), Pos::new(9000, 6000, 9000), 0);
        building.solids(&area, &mut |b: &Box3| all.push(*b));
        all.sort_unstable_by_key(|b| (b.low.x, b.low.y, b.low.z));
        all
    };
    let whole = inside(&s, None);
    assert_eq!((inside(&s, Some(ada)), whole.len()), (whole.clone(), 5));
    for (thing, left) in [(wall, 4), (door, 3)] {
        while !s.server().game().world.raids().is_broken(thing) {
            s.act(eve, PlayerCommand::Damage { structure: thing });
            let next = NOW.load(Ordering::Relaxed) + 1100;
            until(&mut s, "next blow", |_| NOW.load(Ordering::Relaxed) >= next);
        }
        let now = inside(&s, None);
        assert_eq!(now.len(), left);
        assert_eq!([inside(&s, Some(ada)), inside(&s, Some(eve))], [now.clone(), now]);
    }
    // Eve's client offers to empty the chest, without ever having seen into it, and the sack
    // is hers once she is home.
    s.players[eve].client.send(walk(0, 127));
    until(&mut s, "the chest", |s| s.players[eve].client.me().pos.z > at.z + 4000);
    s.players[eve].client.send(walk(0, 0));
    s.run(30);
    let me = s.players[eve].client.me().pos;
    let eye = [me.x.into(), (me.y + 1600).into(), me.z.into()];
    let way = [(pos.x - me.x).into(), -1000.0, (pos.z - me.z).into()];
    assert_eq!(s.players[eve].client.look(eye, way).use_would, Use::Loot);
    s.act(eve, PlayerCommand::RobStore { store: chest });
    s.run(30);
    assert!(sight(&s, eve).unwrap().attack.is_some_and(|a| a.inside && a.sack > 0 && a.sack <= a.most));
    // Ada's client shows where her walls were struck, Eve's has no alarms of others.
    assert!([wall, door].iter().all(|w| s.players[ada].client.alarms().iter().any(|a| a.thing == *w)));
    assert!(s.players[eve].client.alarms().is_empty());
    s.players[eve].client.send(walk(127, 0));
    until(&mut s, "the sack at home", |s| s.players[eve].has("plank") == 20);
    s.players[eve].client.send(walk(0, 0));
    assert_eq!(s.attempt(ada, PlayerCommand::SetDoor { entity: door, shut: true }), Err(Refusal::NotPossibleHere {}));
    until(&mut s, "end", |s| !s.server().game().world.raids().is_raided(TeamId(0)));
    until(&mut s, "wall that stands", |s| inside(s, None) == whole);
    s.run(30);
    assert_eq!(inside(&s, Some(ada)), whole);
    assert!(s.players[eve].client.me().pos.x > 0, "who stays too long is sent home");
    assert_eq!((sight(&s, ada), sight(&s, eve)), (None, None), "it is over");
    // Both read how it went.
    let report = |who: usize| s.players[who].client.raid_report().unwrap().clone();
    let planks = [RaidLoot { item, amount: 20, part: false, from: None }];
    let (hers, theirs) = (report(ada), report(eve));
    assert_eq!((hers.by, hers.at, hers.walls_broken), (Some(vec!["Eve".into()]), Some(vec!["Eve".into()]), 2));
    assert_eq!((&hers.lost[..], hers.won), (&planks[..], vec![]));
    assert_eq!((&theirs.won[..], theirs.lost), (&planks[..], vec![]));
    assert_eq!((theirs.by, theirs.walls_broken), (Some(vec!["Ada".into()]), 0));
    assert_eq!((hers.walls_there, theirs.walls_there), (0, 2));
}

/// Eve climbs over a wall of Ada's with a hook, and behind it the clockwork guard steps off its post. Both see it.
#[test]
fn a_hook_and_a_clockwork_guard() {
    let mut content = easy_content();
    for (id, value) in [
        ("raid_first_stage", 1),
        ("raid_first_played_hours", 0),
        ("raid_sign_up_closes_seconds", 5),
        ("raid_length_seconds", 90),
        ("raid_present_seconds", 30),
    ] {
        content.balance.insert(id.into(), value);
    }
    let mut s = Stage::with("raid-hook", FAST, content);
    s.server.take();
    let hour = u64::from(HOUR) * 3_600_000;
    HOOK_NOW.store(hour - 60_000, Ordering::Relaxed);
    s.start(Options { clock: hook_clock, ..open() });
    let (ada, eve) = (s.join("Ada", 0), s.join("Eve", 1));
    until_by(&HOOK_NOW, &mut s, "hour ahead", |s| s.server().game().world.raids().next_hour().is_some());
    s.conjure(ada, &["timber_beam", "iron_strap", "guard_body", "bronze_bar"]);
    s.conjure(eve, &["grappling_hook"]);
    let at = s.players[ada].client.me().pos;
    // Across the way from Eve's land.
    let turn = QuarterTurn::new(1);
    let mut wall = structure(&s, ada, "palisade", at.x + 9000, at.z);
    if let PlayerCommand::Place { turn: t, .. } = &mut wall {
        *t = turn;
    }
    let wall = s.build(ada, wall);
    let id = s.content.find_machine("clockwork_guard").unwrap();
    let pos = Pos::new(at.x + 2000, at.y, at.z + 3000);
    let post = s.build(ada, PlayerCommand::Place { kind: BuildKind::Machine { id }, pos, turn });
    [ada, eve].into_iter().for_each(|p| s.act(p, PlayerCommand::SignUp { hour: HOUR }));
    until_by(&HOOK_NOW, &mut s, "raid", |s| s.server().game().world.raids().is_raided(TeamId(0)));

    s.players[eve].client.send(walk(-127, 0));
    until_by(&HOOK_NOW, &mut s, "way there", |s| s.players[eve].client.me().pos.x < at.x + 10_500);
    s.players[eve].client.send(walk(0, 0));
    s.run(30);
    let me = s.players[eve].client.me().pos;
    let eye = [me.x.into(), (me.y + 1600).into(), me.z.into()];
    let mut would = |way| s.players[eve].client.look(eye, way).use_would;
    assert_eq!((would([-1.0, 0.0, 0.0]), would([-1.0, 0.8, 0.0])), (Use::Strike, Use::Climb));
    let item = s.content.find_item("grappling_hook").unwrap();
    s.act(eve, PlayerCommand::BeatTool { structure: wall, item });
    let feet = |s: &Stage, who: usize| match who == eve {
        true => s.players[eve].client.me().feet,
        false => s.players[ada].client.others().iter().find(|o| o.team == TeamId(1)).map_or([0.0; 3], |o| o.feet),
    };
    let up = f64::from(at.y) + 3000.0;
    until_by(&HOOK_NOW, &mut s, "climb", |s| [ada, eve].iter().all(|who| feet(s, *who)[1] > up));

    // Down on the other side, where the guard sees her.
    s.players[eve].client.send(walk(-127, 0));
    until_by(&HOOK_NOW, &mut s, "way down", |s| s.players[eve].client.me().pos.x < at.x + 6000);
    s.players[eve].client.send(walk(0, 0));
    // Eve is told what helps against its post, which she has not brought. Ada's own is no riddle to her.
    let me = s.players[eve].client.me().pos;
    let eye = [me.x.into(), (me.y + 1600).into(), me.z.into()];
    let way = [f64::from(pos.x) - eye[0], f64::from(pos.y + 600) - eye[1], f64::from(pos.z) - eye[2]];
    let key = s.content.find_item("winding_key").unwrap();
    for (who, told) in [(eve, Some((post, key, false))), (ada, None)] {
        let client = &mut s.players[who].client;
        client.handle(eye, way, Some(ff_client_core::Fingers::default()), 0.02);
        assert_eq!((client.looks_at(), client.defence_ahead()), (Some(post), told));
    }
    let guard = PlayerId(BASE_GUARDS + post.0);
    until_by(&HOOK_NOW, &mut s, "a guard that both see", |s| {
        [ada, eve].iter().all(|who| s.players[*who].client.others().iter().any(|o| o.player == guard))
    });
    until_by(&HOOK_NOW, &mut s, "a wound", |s| s.players[eve].client.health().life < 100);
    assert_eq!(s.players[ada].client.health().life, 100);
}

/// A raider goes home by the team's homing stone: walking breaks it off, keeping still ends
/// beside the stone, and both players see what happened.
#[test]
fn a_raider_goes_home_by_the_homing_stone() {
    let mut content = easy_content();
    for (id, value) in [
        ("raid_first_stage", 1),
        ("raid_first_played_hours", 0),
        ("raid_sign_up_closes_seconds", 5),
        ("raid_length_seconds", 90),
        ("raid_present_seconds", 30),
        ("raid_homing_seconds", 5),
    ] {
        content.balance.insert(id.into(), value);
    }
    let mut s = Stage::with("raid-home", FAST, content);
    s.server.take();
    let hour = u64::from(HOUR) * 3_600_000;
    STONE_NOW.store(hour - 60_000, Ordering::Relaxed);
    s.start(Options { clock: stone_clock, ..open() });
    let (ada, eve) = (s.join("Ada", 0), s.join("Eve", 1));
    let ada_at = s.players[ada].client.me().pos;
    let home = s.players[eve].client.me().pos;
    s.conjure(eve, &["homing_core", "marble_slab", "marble_slab"]);
    let id = s.content.find_machine("homing_stone").unwrap();
    let spot = Pos::new(home.x + 5000, home.y, home.z);
    s.build(eve, PlayerCommand::Place { kind: BuildKind::Machine { id }, pos: spot, turn: QuarterTurn::default() });
    stone_until(&mut s, "hour ahead", |s| s.server().game().world.raids().next_hour().is_some());
    [ada, eve].into_iter().for_each(|p| s.act(p, PlayerCommand::SignUp { hour: HOUR }));
    stone_until(&mut s, "raid", |s| s.server().game().world.raids().is_raided(TeamId(0)));
    s.players[eve].client.send(walk(-127, 0));
    stone_until(&mut s, "way there", |s| s.players[eve].client.me().pos.x < ada_at.x + 2000);
    s.players[eve].client.send(walk(0, 0));
    stone_until(&mut s, "a raider", |s| s.server().game().world.raids().visitors().count() == 1);
    s.run(30);

    let told = |s: &Stage, what: Event| s.players[eve].notes.iter().any(|n| *n == Note::Event(what.clone()));
    s.act(eve, PlayerCommand::UseHomingStone {});
    stone_until(&mut s, "begun", |s| told(s, Event::HomingBegun { ticks: 100 }));
    s.players[eve].client.send(walk(0, 127));
    stone_until(&mut s, "broken off", |s| told(s, Event::HomingBroken {}));
    assert_eq!(s.attempt(eve, PlayerCommand::UseHomingStone {}), Err(Refusal::Busy {}), "still walking");
    s.players[eve].client.send(walk(0, 0));
    s.run(30);

    s.act(eve, PlayerCommand::UseHomingStone {});
    stone_until(&mut s, "home", |s| told(s, Event::CameHome {}));
    // A client keeps somebody it hears nothing more of for 120 steps before they are gone.
    s.run(150);
    assert_eq!(s.server().game().world.raids().visitors().count(), 0);
    let beside = |p: Pos| p.within(spot, 2500);
    assert!(beside(s.players[eve].client.me().pos), "her own client is there");
    let intruder = |p: Pos| p.within(ada_at, 8000);
    assert!(!s.players[ada].client.others().iter().any(|o| intruder(position(o.feet))), "Ada sees her gone");
}

fn position(feet: [f64; 3]) -> Pos {
    Pos::new(feet[0] as i32, feet[1] as i32, feet[2] as i32)
}

/// A clock of its own, because tests run side by side.
static STONE_NOW: AtomicU64 = AtomicU64::new(0);
fn stone_clock() -> Duration {
    Duration::from_millis(STONE_NOW.load(Ordering::Relaxed))
}
fn stone_until(s: &mut Stage, what: &str, so: impl Fn(&Stage) -> bool) {
    until_by(&STONE_NOW, s, what, so);
}

static HOOK_NOW: AtomicU64 = AtomicU64::new(0);
fn hook_clock() -> Duration {
    Duration::from_millis(HOOK_NOW.load(Ordering::Relaxed))
}

static CELLAR_NOW: AtomicU64 = AtomicU64::new(0);
fn cellar_clock() -> Duration {
    Duration::from_millis(CELLAR_NOW.load(Ordering::Relaxed))
}

/// Presses the use key while looking at the middle of this. Gives what the key was said to do.
fn press_at(s: &mut Stage, who: usize, at: Pos) -> (Use, Vec<Felt>) {
    let client = &mut s.players[who].client;
    let me = client.me().pos;
    let eye = [f64::from(me.x), f64::from(me.y) + 1600.0, f64::from(me.z)];
    let way = [f64::from(at.x) - eye[0], f64::from(at.y) - eye[1], f64::from(at.z) - eye[2]];
    let fingers = Fingers { held: key::USE, pressed: key::USE, raise: 0 };
    let (sight, felt) = client.handle(eye, way, Some(fingers), 0.05);
    (sight.use_would, felt)
}

/// All with the use key: Ada, who plays alone, digs a cellar and winds her guard up. Eve is told of neither, knocks on
/// one floor after the other, and Ada reads who took what.
#[test]
fn a_hidden_cellar_and_a_wound_guard() {
    let until = |s: &mut Stage, what: &str, so: &dyn Fn(&Stage) -> bool| until_by(&CELLAR_NOW, s, what, so);
    let mut content = easy_content();
    for (id, value) in [
        ("raid_first_stage", 1),
        ("raid_first_played_hours", 0),
        ("raid_sign_up_closes_seconds", 5),
        ("raid_length_seconds", 90),
        ("raid_present_seconds", 30),
        ("raid_sack_value_stage_1", 1_000_000),
        ("cellar_costs_floors", 1),
    ] {
        content.balance.insert(id.into(), value);
    }
    let mut s = Stage::with("raid-cellar", FAST, content);
    s.server.take();
    CELLAR_NOW.store(u64::from(HOUR) * 3_600_000 - 60_000, Ordering::Relaxed);
    s.start(Options { clock: cellar_clock, ..open() });
    let (ada, eve) = (s.join("Ada", 0), s.join("Eve", 1));
    until(&mut s, "hour ahead", &|s| s.server().game().world.raids().next_hour().is_some());
    s.conjure(ada, &["plank", "peg", "guard_body", "bronze_bar", "winding_key"]);
    let at = s.players[ada].client.me().pos;
    let spots = [Pos::new(at.x + 3000, at.y, at.z), Pos::new(at.x + 3000, at.y, at.z + 4000)];
    let [solid, hollow] = spots.map(|p| {
        let floor = structure(&s, ada, "plank_floor", p.x, p.z);
        s.build(ada, floor)
    });
    let id = s.content.find_machine("clockwork_guard").unwrap();
    let post_at = Pos::new(at.x - 3000, at.y, at.z);
    let turn = QuarterTurn::new(1);
    let post = s.build(ada, PlayerCommand::Place { kind: BuildKind::Machine { id }, pos: post_at, turn });
    s.run(30);

    // Standing, the key does nothing at a floor. Crouching, it digs, once and for as much as it costs.
    let bed = Pos::new(0, 100, 0);
    assert_eq!(press_at(&mut s, ada, spots[1].plus(bed)).0, Use::Nothing);
    let creep = |forward| PlayerCommand::Creep { right: Axis::new(0), forward: Axis::new(forward), turn: 0 };
    s.players[ada].client.send(creep(0));
    let planks = s.players[ada].has("plank");
    assert_eq!(press_at(&mut s, ada, spots[1].plus(bed)), (Use::Dig, vec![]));
    until(&mut s, "cellar", &|s| {
        s.players[ada].client.cellars().contains_key(&hollow) && s.players[ada].has("plank") < planks
    });
    assert!(s.players[ada].has("plank") < planks);
    assert_eq!(press_at(&mut s, ada, spots[0].plus(bed)).0, Use::Nothing, "a team has one");
    s.players[ada].client.send(walk(0, 0));
    assert_eq!(press_at(&mut s, ada, spots[1].plus(bed)), (Use::Open, vec![Felt::Uses(hollow)]));
    let item = s.content.find_item("plank").unwrap();
    s.conjure(ada, &["plank"]);
    s.act(ada, PlayerCommand::Put { entity: hollow, item, amount: 20 });
    s.run(30);
    assert_eq!(s.players[ada].client.cellars()[&hollow], [(item, 20)]);

    let keys = s.players[ada].has("winding_key");
    assert_eq!(press_at(&mut s, ada, post_at.plus(Pos::new(0, 600, 0))), (Use::WindGuard, vec![]));
    // The guard and the bag come in messages of their own, so both are waited for.
    until(&mut s, "a wound guard", &|s| {
        s.players[ada].client.wound().contains(&post) && s.players[ada].has("winding_key") < keys
    });
    assert_eq!(s.players[ada].has("winding_key"), keys - 1);
    assert_eq!(press_at(&mut s, ada, post_at.plus(Pos::new(0, 600, 0))).0, Use::Open);

    [ada, eve].into_iter().for_each(|p| s.act(p, PlayerCommand::SignUp { hour: HOUR }));
    until(&mut s, "raid", &|s| s.server().game().world.raids().is_raided(TeamId(0)));
    s.players[eve].client.send(walk(-127, 0));
    until(&mut s, "way there", &|s| s.players[eve].client.me().pos.x < at.x + 6500);
    s.players[eve].client.send(walk(0, 0));
    s.run(30);
    // Her client knows both floors, and nothing by which to tell them apart.
    let told = &s.players[eve].client;
    assert!([solid, hollow].iter().all(|floor| told.building().get(*floor).is_some()));
    assert!(told.cellars().is_empty() && told.wound().is_empty());
    let look = |at: Pos| at.plus(bed).plus(Pos::new(1000, 0, 0));
    let heard =
        |s: &Stage, floor, hollow| s.players[eve].notes.contains(&Note::Event(Event::FloorTried { floor, hollow }));
    assert_eq!(press_at(&mut s, eve, look(spots[0])).0, Use::Knock);
    until(&mut s, "a solid floor", &|s| heard(s, solid, false));
    let next = CELLAR_NOW.load(Ordering::Relaxed) + 3200;
    until(&mut s, "the next knock", &|_| CELLAR_NOW.load(Ordering::Relaxed) >= next);
    assert_eq!(press_at(&mut s, eve, look(spots[1])).0, Use::Knock);
    until(&mut s, "a hollow floor", &|s| heard(s, hollow, true));
    until(&mut s, "an empty cellar", &|s| s.players[ada].client.cellars()[&hollow].is_empty());
    // What sounded solid is only a floor to break from now on.
    assert_eq!(press_at(&mut s, eve, look(spots[0])).0, Use::Strike);
    let of_eve = |n: &Note| matches!(n, Note::Event(Event::FloorTried { .. }));
    assert!(!s.players[ada].notes.iter().any(of_eve), "whose floor it is hears nothing of it");

    s.players[eve].client.send(walk(127, 0));
    until(&mut s, "the sack at home", &|s| s.players[eve].has("plank") == 20);
    s.players[eve].client.send(walk(0, 0));
    until(&mut s, "end", &|s| s.players[ada].client.raid_report().is_some());
    let report = s.players[ada].client.raid_report().unwrap();
    let planks = vec![RaidLoot { item, amount: 20, part: false, from: None }];
    assert_eq!(report.takers, [RaidTaker { name: "Eve".into(), goods: planks }]);
    assert!(s.players[eve].client.raid_report().is_none_or(|r| r.takers.is_empty()));
    known_by_their_mark(&mut s, [ada, eve], (item, 20));
}

/// What Eve took from Ada bears Ada's mark: in Eve's bag and chest for whoever stands near, and on the board of the
/// Market Halls once it is sold.
fn known_by_their_mark(s: &mut Stage, [ada, eve]: [usize; 2], (item, amount): (ItemId, u32)) {
    let until = |s: &mut Stage, what: &str, so: &dyn Fn(&Stage) -> bool| until_by(&CELLAR_NOW, s, what, so);
    let robber = s.players[eve].client.player().unwrap();
    let seen = |on, amount| SignSeen { on, item, amount, maker: TeamId(0) };
    let told = |s: &Stage, who: usize| s.players[who].client.signs().to_vec();
    let bag = SignedOn::Bag { player: robber };
    until(s, "the marks in her own bag", &|s| told(s, eve) == [seen(bag, amount)]);
    assert_eq!(s.players[eve].client.people_of(TeamId(0)), ["Ada"]);
    assert!(told(s, ada).is_empty(), "too far off to see");

    let marked = |s: &Stage, on, amount| {
        let news = Note::Event(Event::SignSeen { item, amount, on });
        s.players[ada].notes.iter().filter(|n| **n == news).count()
    };
    // Eve stands where she got home, and the great clock may be between them.
    // Faster than this, such a long way is more on the line than one second may bring.
    s.pace = REAL / 2;
    let there = s.players[eve].client.me().pos;
    let gap = move |s: &Stage| there.x - s.players[ada].client.me().pos.x;
    type Far = Box<dyn Fn(&Stage) -> bool>;
    let mut ways: Vec<(_, Far)> = vec![(walk(127, 0), Box::new(move |s| gap(s) < 4000))];
    if there.x > -8000 {
        let z = move |s: &Stage| s.players[ada].client.me().pos.z;
        ways.insert(0, (walk(127, 0), Box::new(move |s| s.players[ada].client.me().pos.x > -10_000)));
        ways.insert(1, (walk(0, 127), Box::new(move |s| z(s) > 9000)));
        ways.push((walk(0, -127), Box::new(move |s| z(s) < 5000)));
    }
    for (way, far) in ways {
        s.players[ada].client.send(way);
        until(s, "Ada beside her", &*far);
    }
    s.pace = FAST;
    s.players[ada].client.send(walk(0, 0));
    until(s, "the mark in the bag of the thief", &|s| told(s, ada) == [seen(bag, amount)]);
    assert_eq!(marked(s, bag, amount), 1);

    s.conjure(eve, &["plank", "peg", "nail", "iron_strap"]);
    let at = s.players[eve].client.me().pos;
    let place = s.players[eve].placing("chest", at.x, at.z + 3000);
    let chest = s.build(eve, place);
    let planks = s.players[eve].has("plank");
    s.act(eve, PlayerCommand::Put { entity: chest, item, amount: planks });
    let stored = SignedOn::Thing { entity: chest };
    until(s, "the mark in the chest of the thief", &|s| told(s, ada) == [seen(stored, amount)]);
    assert_eq!(marked(s, stored, amount), 1);

    // A sale is told at once, with the name of who sold it.
    s.act(eve, PlayerCommand::Take { entity: chest, item, amount: planks });
    let hall = s.content.find_machine("market_hall").unwrap();
    let cost: Vec<ItemId> = s.content.machine(hall).unwrap().build_cost.iter().map(|c| c.0).collect();
    let cost: Vec<String> = cost.into_iter().map(|i| s.content.item(i).unwrap().id.clone()).collect();
    s.conjure(eve, &cost.iter().map(String::as_str).collect::<Vec<_>>());
    let place = s.players[eve].placing("market_hall", at.x, at.z - 9000);
    let market = s.build(eve, place);
    let planks = s.players[eve].has("plank");
    s.act(eve, PlayerCommand::Sell { market, item, amount: planks });
    let sold = Note::Event(Event::SignSold { item, amount, by: robber });
    until(s, "the sale", &|s| s.players[ada].notes.contains(&sold));
    until(s, "nothing marked is left", &|s| told(s, ada).is_empty() && told(s, eve).is_empty());
    let board = |who: usize| {
        let lines = s.players[who].client.signs_sold().iter();
        lines.map(|l| (l.item, l.amount, l.maker, l.by.clone())).collect::<Vec<_>>()
    };
    assert_eq!([board(ada), board(eve)], [(); 2].map(|()| vec![(item, amount.into(), TeamId(0), "Eve".to_owned())]));
}
