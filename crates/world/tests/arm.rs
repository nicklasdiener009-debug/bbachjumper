//! The tool arm on the back, docs/plan/GEAR.md: hook and claw at home. The drill is tried in `raids.rs`.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_content::{Content, Habit, Stat};
use ff_world::World;

fn arm(act: ArmAct) -> PlayerCommand {
    PlayerCommand::Gear { act: GearAct::Arm { act } }
}

/// Ada wears the arm with this head, Bo of the same team looks on.
fn armed(head: &str) -> (Game, PlayerId) {
    armed_in(easy_content(true), head)
}

/// Content in which one use teaches a piece the habit, and that gives this much.
fn quick_habit(habit: Habit, stat: Stat, more: i32) -> Content {
    let mut c = easy_content(true);
    let level = &mut c.gear.habits.get_mut(&habit).unwrap()[0];
    level.at = 1;
    level.gives.stats[stat as usize] = more;
    c
}

fn put_shirt_on(g: &mut Game) {
    g.conjure(&["riveted_shirt"]);
    g.act(PlayerCommand::Equip { gear: GearCode([0, 0, 2, 0, 0]) });
}

fn armed_in(content: Content, head: &str) -> (Game, PlayerId) {
    let mut g = Game::new(content);
    let bo = g.join("Bo", 0);
    g.conjure(&[head]);
    let item = g.item(head);
    g.act(arm(ArmAct::Head { head: Some(item) }));
    assert!(g.has(head) < g.w.content().item(item).unwrap().stack, "the head is on the arm, not in the bag");
    (g, bo)
}

/// A world that was saved now goes on like this one.
fn saved(g: &mut Game) {
    let mut again = loaded(&g.w, &g.w.sections()).unwrap();
    assert!(again.sections() == g.w.sections());
    g.run(120);
    (0..120).for_each(|_| again.advance());
    assert!(again.sections() == g.w.sections(), "a loaded world goes on like the one that was saved");
}

#[test]
fn the_hook_gets_onto_a_wall_and_not_through_it() {
    let (mut g, _) = armed("arm_hook");
    let start = g.pos();
    g.conjure(&["plank", "peg"]);
    let wall = g.place("timber_wall", start.x, start.z + 5000, 0);
    g.conjure(&["riveted_shirt"]);
    g.act(PlayerCommand::Equip { gear: GearCode([0, 0, 2, 0, 0]) });
    let foot =
        floor(&g.w, size(g.w.content(), &kind(g.w.content(), "timber_wall")).unwrap(), start.x, start.z + 5000, 0);
    assert!(g.w.building().get(wall).is_some());

    let behind = Pos::new(start.x, start.y, start.z + 8000);
    assert_eq!(g.attempt(arm(ArmAct::Hook { at: behind })), Err(Refusal::Blocked {}));
    let far = Pos::new(start.x, start.y, start.z - 30_000);
    assert_eq!(g.attempt(arm(ArmAct::Hook { at: far })), Err(Refusal::TooFar {}));

    let top = Pos::new(start.x, foot.y + 3000, start.z + 4900);
    g.act(arm(ArmAct::Hook { at: top }));
    assert_eq!(g.w.arm_shown(g.me).0, 1, "others see it reach out");
    assert_eq!(g.attempt(arm(ArmAct::Head { head: None })), Err(Refusal::Busy {}), "never two things at once");
    g.run(30);
    assert_eq!(g.w.arm_shown(g.me).0, 2);
    saved(&mut g);
    g.run(3 * STEPS_PER_SECOND as u32);
    assert!(g.pos().y >= foot.y + 3900, "on top of the wall: {:?}", g.pos());
    assert_eq!(g.w.arm_shown(g.me).0, 0);
    let habits = g.w.pieces(g.me)[0].works.past.habits;
    assert!(habits.contains(&(Habit::Climbing as u8, 1)), "the shirt has been up a wall: {habits:?}");
    g.assert_balanced();
}

#[test]
fn the_spring_of_the_arm_runs_out_and_comes_back() {
    let (mut g, _) = armed("arm_hook");
    let start = g.pos();
    let shoot = |g: &mut Game| {
        let to = Pos::new(start.x, g.pos().y, g.pos().z.max(start.z - 2000) - 1000);
        let answer = g.attempt(arm(ArmAct::Hook { at: to }));
        g.run(2 * STEPS_PER_SECOND as u32 / 3);
        answer
    };
    for n in 0..6 {
        assert_eq!(shoot(&mut g), Ok(()), "shot {n}");
    }
    assert_eq!(shoot(&mut g), Err(Refusal::Busy {}));
    g.run(10 * STEPS_PER_SECOND as u32);
    assert_eq!(shoot(&mut g), Ok(()));
}

#[test]
fn nobody_swings_onto_the_land_of_another_team() {
    let (mut g, _) = armed("arm_hook");
    g.join("Eve", 1);
    let theirs = g.w.map().start(TeamId(1));
    g.walk(theirs.x, theirs.z);
    let at = Pos::new(theirs.x + 2000, g.pos().y, theirs.z);
    assert_eq!(g.attempt(arm(ArmAct::Hook { at })), Err(Refusal::NotYours {}));
}

#[test]
fn the_claw_carries_a_chest_home_and_nothing_is_lost() {
    let (mut g, bo) = armed("arm_claw");
    let start = g.pos();
    g.conjure(&["plank", "peg"]);
    let chest = g.place("chest", start.x, start.z + 3500, 0);
    g.conjure(&["nail"]);
    g.act(PlayerCommand::Put { entity: chest, item: g.item("nail"), amount: 30 });
    let walked = |g: &mut Game| {
        let from = g.pos();
        let step = PlayerCommand::Move {
            right: Axis::new(-127),
            forward: Axis::default(),
            turn: 0,
            jump: false,
            sprint: false,
        };
        g.act(step);
        g.run(60);
        g.act(stand());
        g.run(1);
        from.distance(g.pos())
    };
    let free = walked(&mut g);
    g.walk(start.x, start.z);

    let stood_at = Pos::new(start.x, g.pos().y, start.z + 3500);
    let take = arm(ArmAct::Claw { entity: chest });
    g.act(take.clone());
    assert!(g.w.building().get(chest).is_none(), "taken down");
    assert_eq!(g.try_as(bo, take), Err(Refusal::NotPossibleHere {}), "Bo has no arm");
    let (does, at, goods) = g.w.arm_shown(g.me);
    assert_eq!((does, goods), (1, Some(g.item("nail"))));
    assert!(at.distance(stood_at) < 1500, "it reaches to where the chest stood: {at:?}");
    g.assert_balanced();
    saved(&mut g);
    let (does, at, _) = g.w.arm_shown(g.me);
    assert_eq!(does, 2);
    let away = at.distance(g.pos());
    assert!((1..1000).contains(&away), "it holds the chest behind its owner: {away}");
    assert!(walked(&mut g) < free * 4 / 5, "slower with a chest");
    let mut again = loaded(&g.w, &g.w.sections()).unwrap();
    assert!(again.sections() == g.w.sections());
    g.walk(start.x - 4000, start.z);

    g.act(arm(ArmAct::LetGo {}));
    let stood = g.newest();
    assert_eq!(g.inside(stood, "nail"), 30);
    assert_eq!(g.w.arm_shown(g.me).2, None);
    g.assert_balanced();
    again = loaded(&g.w, &g.w.sections()).unwrap();
    assert!(again.sections() == g.w.sections());
}

#[test]
fn a_parcel_in_the_claw_comes_along_and_falls_when_its_carrier_leaves() {
    let (mut g, bo) = armed("arm_claw");
    let start = g.pos();
    g.conjure(&["plank", "peg"]);
    let chest = g.place("chest", start.x, start.z + 3500, 0);
    g.conjure(&["nail"]);
    g.act(PlayerCommand::Put { entity: chest, item: g.item("nail"), amount: g.has("nail") });
    while g.w.players().get(g.me).unwrap().bag.slots().iter().any(Option::is_none) {
        g.conjure(&["cut_stone"]);
    }
    g.act(PlayerCommand::RemoveMany { entities: Marked::new(&[chest]).unwrap() });
    let parcel = *g.w.parcels().keys().next().expect("what no bag could hold");
    let lay = g.w.parcels()[&parcel].pos;
    g.walk(lay.x, lay.z - 1000);
    g.act(arm(ArmAct::Claw { entity: parcel }));
    g.run(30);
    g.walk(start.x - 6000, start.z);
    g.run(1);
    assert!(g.w.parcels()[&parcel].pos.distance(g.pos()) < 1500, "it hangs behind");
    g.assert_balanced();
    saved(&mut g);
    let me = g.me;
    act(&mut g.w, &leave(me)).unwrap();
    g.run(1);
    assert_eq!(g.w.arm_shown(me).2, None);
    assert!(g.w.parcels().contains_key(&parcel), "it stays where its carrier left");
    assert!(g.w.players().get(bo).is_some());
    g.assert_balanced();
}

#[test]
fn a_second_head_changes_only_for_those_with_two_heads() {
    let mut c = easy_content(true);
    skilled(&mut c);
    let mut g = Game::new(c);
    let me = g.me;
    learns(&mut g.w, me, &["read_the_grain", "quick_ratchet", "two_heads"]);
    g.conjure(&["arm_hook", "arm_claw"]);
    let (hook, claw) = (g.item("arm_hook"), g.item("arm_claw"));
    g.act(arm(ArmAct::Head { head: Some(hook) }));
    g.act(arm(ArmAct::Head { head: Some(claw) }));
    g.act(PlayerCommand::Draw {});
    g.act(arm(ArmAct::Head { head: Some(hook) }));
    assert_eq!(g.attempt(arm(ArmAct::Head { head: None })), Err(Refusal::Busy {}), "armed");
    g.assert_balanced();
    saved(&mut g);
}

#[test]
fn what_a_piece_learned_climbing_lets_the_hook_reach_farther() {
    let (mut g, _) = armed_in(quick_habit(Habit::Climbing, Stat::Climb, 50), "arm_hook");
    put_shirt_on(&mut g);
    let start = g.pos();
    let far = Pos::new(start.x, start.y, start.z - 16_000);
    assert_eq!(g.attempt(arm(ArmAct::Hook { at: far })), Err(Refusal::TooFar {}));
    g.act(arm(ArmAct::Hook { at: Pos::new(start.x, start.y, start.z - 1000) }));
    g.run(2 * STEPS_PER_SECOND as u32);
    let far = Pos::new(start.x, g.pos().y, g.pos().z - 16_000);
    assert_eq!(g.attempt(arm(ArmAct::Hook { at: far })), Ok(()));
}

#[test]
fn what_a_piece_learned_hauling_makes_the_load_lighter() {
    // the same shirt, whose habit gives so much
    let carried = |more: i32| {
        let (mut g, _) = armed_in(quick_habit(Habit::Hauling, Stat::Haul, more), "arm_claw");
        put_shirt_on(&mut g);
        let start = g.pos();
        g.conjure(&["plank", "peg"]);
        let chest = g.place("chest", start.x, start.z + 3500, 0);
        g.act(arm(ArmAct::Claw { entity: chest }));
        g.run(60);
        let from = g.pos();
        g.act(PlayerCommand::Move {
            right: Axis::new(-127),
            forward: Axis::default(),
            turn: 0,
            jump: false,
            sprint: false,
        });
        g.run(60);
        from.distance(g.pos())
    };
    let (plain, learned) = (carried(0), carried(100));
    assert!(learned > plain * 105 / 100, "{learned} against {plain}");
}

/// Whoever has nothing on or about them any more is in no save, also one that is made before the next step.
#[test]
fn a_save_right_after_the_last_head_came_off_loads() {
    let (mut g, _) = armed("arm_hook");
    g.act(arm(ArmAct::Head { head: None }));
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert!(again.sections() == g.w.sections());
}

/// Nobody walls in what everybody may come for, also not with a chest out of the claw.
#[test]
fn no_chest_is_set_down_on_a_find() {
    let mut c = easy_content(true);
    for (id, value) in [
        ("find_gap_min_minutes", 1),
        ("find_gap_max_minutes", 1),
        ("find_warning_minutes", 0),
        ("find_near_m", 15),
        ("find_far_m", 40),
    ] {
        c.balance.insert(id.into(), value);
    }
    let (mut g, _) = armed_in(c, "arm_claw");
    let start = g.pos();
    g.conjure(&["plank", "peg"]);
    let chest = g.place("chest", start.x, start.z + 3500, 0);
    g.act(arm(ArmAct::Claw { entity: chest }));
    g.run(61 * STEPS_PER_SECOND as u32);
    let find = g.w.finds().first().expect("a find").pos;
    g.walk(find.x, find.z - 1500);
    assert_eq!(g.attempt(arm(ArmAct::LetGo {})), Err(Refusal::Blocked {}));
    g.assert_balanced();
}

#[test]
fn the_arm_goes_to_another_world_and_comes_home_once() {
    let (mut g, _) = armed("arm_hook");
    let (me, head) = (g.me, g.item("arm_hook"));
    let bag = g.has("arm_hook");
    let server = |w: &mut World, command| act(w, &Command::Server { command }).unwrap();
    server(&mut g.w, ServerCommand::Depart { player: me, home: 1, host: 2 });
    let away = g.w.trips().unwrap().away(me).unwrap();
    let (trip, goods) = (away.trip, away.goods.clone());
    assert_eq!(g.w.fights().kit(me).and_then(|k| k.arm.head), None, "it is not in two worlds");
    g.assert_balanced();
    let took = g.w.taken_pieces(trip).to_vec();
    assert_eq!(took.iter().map(|p| p.item).collect::<Vec<_>>(), [head]);

    // in a round over there it is on the arm
    let mut there = World::new(g.w.content().clone(), g.w.map().clone(), 7).unwrap();
    server(&mut there, ServerCommand::Started { epoch: 1 });
    server(&mut there, ServerCommand::OpenRound { size: Size::Solo {} });
    let guest = act(&mut there, &join("Ada", 0)).unwrap().unwrap();
    server(&mut there, ServerCommand::CarryPieces { trip, pieces: took.clone() });
    let group = vec![Arrival { player: guest, trip, goods: Default::default() }];
    server(&mut there, ServerCommand::Admit { group });
    assert_eq!(there.fights().kit(guest).unwrap().arm.head, Some(head));
    assert_eq!(there.imbalance(), []);

    server(&mut g.w, ServerCommand::CarryPieces { trip, pieces: took });
    server(&mut g.w, ServerCommand::TripEnded { trip, goods });
    assert_eq!(g.w.fights().kit(me).unwrap().arm.head, Some(head));
    g.assert_balanced();
    assert_eq!(g.has("arm_hook"), bag);
}
