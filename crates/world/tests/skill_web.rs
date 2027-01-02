//! The web of skills: crossings between two branches, choices that exclude each other, skills that grow while they are
//! worn, and what the outer rings let players do. What they do in a fight or a raid is in `fights.rs` and `raids.rs`.

mod common;

use common::*;
use ff_api::*;
use ff_base::STEPS_PER_SECOND;
use ff_content::{Content, Lines, StageId};
use ff_world::World;
use std::collections::BTreeSet;

const MINUTE: u32 = 60 * STEPS_PER_SECOND as u32;
const BUILDING: usize = 2;

/// Everybody who has ever done something has this rank in every branch, and stages open nothing.
fn ranked(rank: u8) -> Content {
    let mut c = easy_content(true);
    for n in 1..=ff_content::RANKS {
        c.balance.insert(format!("skill_rank_{n}"), if n <= rank { 0 } else { 1_000_000 });
    }
    c.skills.iter_mut().for_each(|s| s.stage = 1);
    c
}

fn set(g: &Game, id: &str, on: bool) -> PlayerCommand {
    let skill = g.w.content().skills.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("{id}")).number;
    PlayerCommand::SetSkill { skill, on }
}

/// The player learns these one after the other.
fn learn(g: &mut Game, skills: &[&str]) {
    skills.iter().for_each(|id| g.act(set(g, id, true)));
}

fn refused(g: &mut Game, id: &str, on: bool) {
    assert_eq!(g.attempt(set(g, id, on)), Err(Refusal::NotPossibleHere {}), "{id}");
}

/// Makes a peg by hand, which is practice in building.
fn work(g: &mut Game, times: u32) {
    let recipe = g.recipe("~peg");
    for _ in 0..times {
        g.act(PlayerCommand::CraftByHand { recipe, times: 1 });
        g.run(5);
    }
}

fn game(rank: u8) -> Game {
    let mut g = Game::new(ranked(rank));
    work(&mut g, 1);
    g
}

#[test]
fn a_crossing_needs_both_branches_and_takes_a_point_of_neither() {
    let mut g = game(2);
    learn(&mut g, &["answering_blade", "war_cry", "keen_ear"]);
    refused(&mut g, "rally", true); // nothing of the second branch yet
    learn(&mut g, &["trapper", "rally"]);
    refused(&mut g, "firm_stance", true); // the crossing took no point, but both are used
    refused(&mut g, "trapper", false);
    refused(&mut g, "field_surgeon", true); // needs a higher rank
    g.act(set(&g, "rally", false));
    g.act(set(&g, "trapper", false));
}

#[test]
fn of_two_that_exclude_each_other_there_is_only_one() {
    let mut g = game(8);
    learn(&mut g, &["long_arm", "raise_the_wall", "hod_carrier", "strong_back", "quick_study", "overseer"]);
    let before = g.w.knack(g.me);
    learn(&mut g, &["master_builder"]);
    let after = g.w.knack(g.me);
    assert!(after.hand_pct > before.hand_pct && after.gather_pct < before.gather_pct, "it gives and takes");
    refused(&mut g, "machines_friend", true);
    refused(&mut g, "strong_back", false);
    g.act(set(&g, "master_builder", false));
    learn(&mut g, &["machines_friend"]);
    refused(&mut g, "master_builder", true);
    // whoever has been given both, by an older game or a forged save, keeps one
    let mut c = ranked(8);
    c.skills.iter_mut().for_each(|s| s.not_with = None);
    let mut free = Game::new(c);
    work(&mut free, 1);
    let both = ["long_arm", "raise_the_wall", "hod_carrier", "strong_back", "quick_study", "overseer"];
    learn(&mut free, &both);
    learn(&mut free, &["master_builder", "machines_friend"]);
    let strict = std::sync::Arc::new(ranked(8));
    let back = World::from_sections(strict, free.w.map().clone(), &free.w.sections()).unwrap();
    assert_eq!(back.learner(free.me).unwrap().skills.len(), both.len() + 1);
}

#[test]
fn a_skill_grows_while_it_is_worn_and_never_forgets() {
    let mut c = ranked(8);
    for (n, worn) in [(1, 3), (2, 6), (3, 9)] {
        c.balance.insert(format!("skill_grade_{n}"), worn);
    }
    let mut g = Game::new(c);
    work(&mut g, 1);
    learn(&mut g, &["long_arm", "pocket_bench", "sure_hands"]);
    let number = |g: &Game, id: &str| g.w.content().skills.iter().find(|s| s.id == id).unwrap().number;
    let sure = number(&g, "sure_hands");
    assert_eq!(g.w.grade(g.me, sure), 0, "what was done before counts for nothing");
    let (first, belt) = (g.w.knack(g.me).hand_pct, g.recipe("brick_panel"));
    g.w.take_events();
    assert_eq!(g.attempt(PlayerCommand::CraftByHand { recipe: belt, times: 1 }), Err(Refusal::NotPossibleHere {}));
    work(&mut g, 3);
    let grew = |e| if let Event::SkillGrew { skill, grade } = e { Some((skill, grade)) } else { None };
    let grown: BTreeSet<(u8, u8)> = g.w.take_events().into_iter().filter_map(grew).collect();
    assert_eq!(grown, ["long_arm", "pocket_bench", "sure_hands"].map(|id| (number(&g, id), 1)).into());
    assert!(g.w.knack(g.me).hand_pct > first);
    assert_ne!(
        g.attempt(PlayerCommand::CraftByHand { recipe: belt, times: 1 }),
        Err(Refusal::NotPossibleHere {}),
        "the bench in the pocket holds more now"
    );
    // given back and learned again it is as good as it was, also after a save
    g.act(set(&g, "sure_hands", false));
    work(&mut g, 2);
    let back = loaded(&g.w, &g.w.sections()).unwrap();
    assert!(back.sections() == g.w.sections());
    assert_eq!(back.worn_for(g.me, sure), 3);
    assert_eq!(back.worn_for(g.me, number(&g, "long_arm")), 5);
    assert_eq!(back.grown_skills(g.me), g.w.grown_skills(g.me));
    learn(&mut g, &["sure_hands"]);
    g.run(MINUTE);
    work(&mut g, 7);
    assert_eq!(g.w.grade(g.me, sure), 3, "{:?}", g.w.learner(g.me).unwrap().practice[BUILDING]);
}

/// The player has these skills, a mate has none.
fn with(skills: &[&str]) -> (Game, PlayerId) {
    with_and(skills, |_| ())
}

fn with_and(skills: &[&str], change: impl FnOnce(&mut Content)) -> (Game, PlayerId) {
    let mut c = easy_content(true);
    skilled(&mut c);
    change(&mut c);
    let mut g = Game::new(c);
    let bo = g.join("Bo", 0);
    learns(&mut g.w, g.me, skills);
    (g, bo)
}

#[test]
fn one_round_fills_all_benches_and_the_overseer_feels_which_one_stands_still() {
    let (mut g, bo) = with(&["one_round", "overseer"]);
    let me = g.me;
    g.conjure(&["plank", "iron_bar"]);
    let at = g.pos();
    let benches = [-6000, 0, 6000].map(|x| g.place("shaping_bench", at.x + x, at.z + 6000, 0));
    let recipe = Some(g.recipe("plank"));
    for entity in benches {
        g.act(PlayerCommand::SetRecipe { entity, recipe });
    }
    g.conjure(&["oak_log"]);
    let oak = g.item("oak_log");
    let hold = |g: &Game| benches.map(|b| g.inside(b, "oak_log"));
    g.act(PlayerCommand::Put { entity: benches[1], item: oak, amount: 4 });
    assert_eq!(hold(&g), [4, 4, 4]);
    g.assert_balanced();
    // a mate who can't do it fills one
    g.me = bo;
    g.conjure(&["oak_log"]);
    let [left, middle, right] = hold(&g);
    g.act(PlayerCommand::Put { entity: benches[1], item: oak, amount: 2 });
    assert_eq!(hold(&g), [left, middle + 2, right]);
    g.me = me;
    // once they have used up what they got
    let felt = (0..60).find_map(|_| {
        g.run(STEPS_PER_SECOND as u32);
        g.w.senses(me)
    });
    let (what, place) = felt.expect("they have nothing to do");
    assert_eq!(what, "a machine that stands still");
    assert!(place.within(at, 12_000));
    assert_eq!(g.w.senses(bo), None);
}

#[test]
fn the_friend_of_machines_lends_any_of_them_a_hand_and_a_field_hand_only_farms() {
    let lend = |machine| PlayerCommand::Guild { act: GuildAct::LendHand { machine } };
    for (skill, bench_too) in [("machines_friend", true), ("field_hand", false)] {
        let (mut g, bo) = with(&[skill]);
        let at = g.pos();
        let [bench, farm] = ["shaping_bench", "seed_field"].map(|id| {
            let c = g.w.content().clone();
            let cost = &c.machines.iter().find(|m| m.id == id).unwrap().build_cost;
            for (item, _) in cost {
                g.conjure(&[&c.item(*item).unwrap().id]);
                g.run(10);
            }
            let around = [(0, 6000), (0, -8000), (8000, 0), (-8000, 0), (8000, -8000), (-8000, -8000)];
            around.into_iter().find_map(|(x, z)| g.try_place(id, at.x + x, at.z + z, 0).ok()).expect(id)
        });
        g.act(lend(farm));
        g.run(3 * MINUTE);
        assert_eq!(g.try_as(bo, lend(bench)), Err(Refusal::NotPossibleHere {}));
        assert_eq!(g.attempt(lend(bench)).is_ok(), bench_too, "{skill}");
    }
}

#[test]
fn nothing_is_lost_of_what_is_taken_out_of_a_refined_machine() {
    // The price of a tier is that of its stage. Here the second is the cheaper one, as the team can't have a later one yet.
    let (mut g, _) = with_and(&["nothing_lost"], |c| {
        let hearth = c.find_machine("hearth").unwrap();
        let by_order = |order| StageId(c.stages.iter().position(|s| s.order == order).unwrap() as u16);
        let (first, second) = (by_order(1), by_order(2));
        let m = &mut c.machines[usize::from(hearth.0)];
        (m.stage, m.tiers[0].stage) = (second, first);
    });
    g.conjure(&["limestone", "plank", "iron_strap", "timber_frame", "peg"]);
    let at = g.pos();
    let hearth = g.place("hearth", at.x + 4000, at.z, 0);
    let c = g.w.content().clone();
    let id = machine_of(&g.w, hearth).unwrap();
    let one = Lines::default().with(0, 1).unwrap();
    let price = c.refine_cost(id, 0, Lines::default(), one, 100);
    for (item, _) in &price {
        g.conjure(&[&c.item(*item).unwrap().id]);
    }
    let count = |g: &Game| price.iter().map(|(i, _)| g.has(&c.item(*i).unwrap().id)).collect::<Vec<u32>>();
    let had = count(&g);
    g.act(PlayerCommand::Refine { machine: hearth, lines: one });
    g.act(PlayerCommand::Refine { machine: hearth, lines: Lines::default() });
    let lost: Vec<u32> = had.iter().zip(count(&g)).map(|(had, has)| had - has).collect();
    let pct = c.balance["skill_salvage_pct"] as u32;
    let back: Vec<u32> = price.iter().map(|(_, n)| n * pct / 100).collect();
    assert!(back.iter().any(|n| *n > 0));
    assert_eq!(lost, price.iter().zip(&back).map(|((_, n), back)| n - back).collect::<Vec<_>>());

    // Steps in a machine that is better by now don't turn into goods of another age.
    g.act(PlayerCommand::Refine { machine: hearth, lines: one });
    for (item, _) in &c.machine(id).unwrap().tiers[0].build_cost {
        g.conjure(&[&c.item(*item).unwrap().id]);
    }
    g.act(PlayerCommand::Upgrade { entity: hearth });
    g.run(STEPS_PER_SECOND as u32);
    let other = c.refine_cost(id, 1, Lines::default(), one, 100);
    assert_ne!(other, price);
    let had: Vec<u32> = other.iter().map(|(i, _)| g.has(&c.item(*i).unwrap().id)).collect();
    let before = count(&g);
    g.act(PlayerCommand::Refine { machine: hearth, lines: Lines::default() });
    let has: Vec<u32> = other.iter().map(|(i, _)| g.has(&c.item(*i).unwrap().id)).collect();
    assert_eq!((has, count(&g)), (had, before.iter().zip(&back).map(|(n, back)| n + back).collect()));
    g.assert_balanced();
}

#[test]
fn a_bite_of_every_crop_keeps_who_lives_off_the_land_fed() {
    let (mut g, bo) = with(&["off_the_land"]);
    let flax = g.item("flax");
    let (deposit, at) = g.deposit(flax).unwrap();
    g.run(5 * MINUTE);
    let fed = |g: &Game, who| g.w.needs(who).0;
    let before = (fed(&g, g.me), fed(&g, bo));
    g.walk(at.x, at.z);
    g.act(PlayerCommand::Mine { deposit });
    g.run(20 * STEPS_PER_SECOND as u32);
    assert!(fed(&g, g.me) > before.0, "{before:?}, {}", fed(&g, g.me));
    assert!(fed(&g, bo) <= before.1);
}

#[test]
fn a_chest_holds_a_map_of_the_nearest_unknown_vein() {
    let (mut g, bo) = with(&["old_maps"]);
    let at = g.w.map().blocks().spots[0].pos;
    let known = |g: &Game| g.w.team_ground(TeamId(0)).map_or(0, |t| t.veins.len());
    let before = known(&g);
    g.walk(at.x, at.z);
    g.w.take_events();
    g.act(PlayerCommand::PickUpFind { at });
    assert!(g.w.cache_is_empty(at));
    assert_eq!(known(&g), before + 1);
    let _ = bo;
}
