//! What players learn by doing.

mod common;

use common::*;
use ff_api::*;
use ff_base::STEPS_PER_SECOND;
use ff_content::Content;
use ff_world::World;
use std::sync::Arc;

const MINUTE: u32 = 60 * STEPS_PER_SECOND as u32;
const FIGHTING: usize = 0;
const BUILDING: usize = 2;

/// One thing done is a rank, and every skill is open from the first stage.
fn quick() -> Content {
    let mut c = easy_content(true);
    for n in 1..=8 {
        c.balance.insert(format!("skill_rank_{n}"), n);
    }
    c.skills.iter_mut().for_each(|s| s.stage = 1);
    c
}

fn number(g: &Game, id: &str) -> u8 {
    g.w.content().skills.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("{id}")).number
}

fn learn(g: &Game, id: &str) -> PlayerCommand {
    PlayerCommand::SetSkill { skill: number(g, id), on: true }
}

fn give_back(g: &Game, id: &str) -> PlayerCommand {
    PlayerCommand::SetSkill { skill: number(g, id), on: false }
}

/// Makes something by hand so many times, one after the other.
fn work(g: &mut Game, times: u32) {
    let recipe = g.recipe("~peg");
    for _ in 0..times {
        g.act(PlayerCommand::CraftByHand { recipe, times: 1 });
        g.run(5);
    }
}

fn practice(g: &Game, branch: usize) -> u32 {
    g.w.learner(g.me).map_or(0, |l| l.practice[branch])
}

#[test]
fn smithing_teaches_like_other_work_by_hand() {
    let mut g = Game::new(easy_content(true));
    let forge = PlayerCommand::Forge { what: 0, parts: 1, work: [0; 6] };
    g.conjure(&["oak_log", "plank"]);
    let before = practice(&g, BUILDING);
    g.run(MINUTE); // no more than so much counts in a minute
    g.act(forge);
    assert_eq!(practice(&g, BUILDING), before + 1);
}

#[test]
fn work_by_hand_gives_a_rank_and_a_skill_that_is_kept_and_given_back() {
    let mut g = Game::new(quick());
    let bo = g.join("Bo", 0);
    assert_eq!(g.attempt(learn(&g, "long_arm")), Err(Refusal::NotPossibleHere {}), "nothing done yet");
    g.w.take_events();
    work(&mut g, 1);
    let told: Vec<_> = g.w.take_events().into_iter().filter(|e| matches!(e, Event::Ranked { .. })).collect();
    let ranked = Event::Ranked { branch: BUILDING as u8, rank: 1 };
    assert_eq!(told, [ranked]);
    assert_eq!(g.attempt(learn(&g, "pocket_bench")), Err(Refusal::NotPossibleHere {}), "the one before it is missing");
    assert_eq!(g.attempt(learn(&g, "answering_blade")), Err(Refusal::NotPossibleHere {}), "another branch");
    assert_eq!(g.attempt(PlayerCommand::SetSkill { skill: 250, on: true }), Err(Refusal::NoSuchThing {}));
    g.act(learn(&g, "long_arm"));
    assert_eq!(g.attempt(learn(&g, "long_arm")), Err(Refusal::Invalid {}));
    assert_eq!(g.attempt(learn(&g, "pocket_bench")), Err(Refusal::NotPossibleHere {}), "one rank, one skill");
    work(&mut g, 1);
    g.act(learn(&g, "pocket_bench"));
    assert!(g.w.able(g.me, ff_content::Ability::LongArm));
    assert_eq!(g.w.knack(bo), Default::default(), "the other has learned nothing");

    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert!(again.sections() == g.w.sections());
    assert_eq!(again.knack(g.me), g.w.knack(g.me));

    assert_eq!(g.attempt(give_back(&g, "long_arm")), Err(Refusal::NotPossibleHere {}), "the other rests on it");
    g.act(give_back(&g, "pocket_bench"));
    g.act(give_back(&g, "long_arm"));
    assert_eq!(g.w.knack(g.me), Default::default());
    assert_eq!(practice(&g, BUILDING), 2, "what was practised stays");
}

#[test]
fn a_minute_teaches_only_so_much() {
    let mut g = Game::new(easy_content(true));
    work(&mut g, 30);
    assert_eq!(practice(&g, BUILDING), 10);
    assert_eq!(practice(&g, FIGHTING), 0);
    g.run(MINUTE);
    work(&mut g, 3);
    assert_eq!(practice(&g, BUILDING), 13);
}

#[test]
fn nobody_has_more_skills_than_they_can_keep_and_later_ones_wait_for_their_stage() {
    let mut c = quick();
    c.balance.insert("skill_most".into(), 2);
    let later = c.skills.iter_mut().find(|s| s.id == "raise_the_wall").unwrap();
    later.stage = 2;
    let mut g = Game::new(c);
    work(&mut g, 5);
    g.act(learn(&g, "long_arm"));
    assert_eq!(g.attempt(learn(&g, "raise_the_wall")), Err(Refusal::NotUnlocked {}));
    g.act(learn(&g, "pocket_bench"));
    assert_eq!(g.attempt(learn(&g, "sure_hands")), Err(Refusal::NotPossibleHere {}));
}

#[test]
fn a_larger_bag_that_is_full_keeps_its_skill_also_when_the_trade_changes() {
    let mut g = Game::new(quick());
    work(&mut g, 3);
    let slots = |g: &Game| g.w.players().get(g.me).unwrap().bag.slots().len();
    let before = slots(&g);
    g.act(learn(&g, "long_arm"));
    g.act(learn(&g, "raise_the_wall"));
    g.act(learn(&g, "hod_carrier"));
    assert_eq!(slots(&g), before * 113 / 100);
    g.act(PlayerCommand::ChooseTrades { first: Some(Trade::Porter {}), second: None });
    let both = slots(&g);
    assert!(both > before * 3 / 2, "{both}: the trade and the skill");
    g.act(PlayerCommand::ChooseTrades { first: None, second: None });
    assert_eq!(slots(&g), before * 113 / 100);

    let solid = g.w.content().items.iter().filter(|i| i.form == ff_content::Form::Solid && i.id != "peg");
    let solid: Vec<String> = solid.map(|i| i.id.clone()).take(before).collect();
    for id in &solid {
        g.conjure(&[id]);
    }
    assert_eq!(g.attempt(give_back(&g, "hod_carrier")), Err(Refusal::NoRoom {}));
}

#[test]
fn an_old_world_opens_with_other_ranks_and_gives_back_what_no_longer_fits() {
    let mut g = Game::new(quick());
    work(&mut g, 3);
    g.act(learn(&g, "long_arm"));
    g.act(learn(&g, "pocket_bench"));
    let mut c = quick();
    c.balance.insert("skill_rank_2".into(), 4);
    let later = World::from_sections(Arc::new(c), g.w.map().clone(), &g.w.sections()).unwrap();
    let learner = later.learner(g.me).unwrap();
    assert_eq!(learner.skills, [number(&g, "long_arm")]);
    assert_eq!(learner.practice[BUILDING], 3);
}

#[test]
fn a_trip_teaches_by_its_length_and_one_that_is_turned_away_nothing() {
    let mut g = Game::new(easy_content(true));
    let bo = g.join("Bo", 0);
    let server = |command| Command::Server { command };
    let trip = |g: &mut Game, steps: u32| {
        act(&mut g.w, &server(ServerCommand::Depart { player: bo, home: 1, host: 2 })).unwrap();
        let trip = g.w.trips().unwrap().away(bo).unwrap().trip;
        g.run(steps);
        g.w = loaded(&g.w, &g.w.sections()).unwrap();
        act(&mut g.w, &server(ServerCommand::TripEnded { trip, goods: Default::default() })).unwrap();
        g.w.apply(&join("Bo", 0)).unwrap();
        g.w.learner(bo).map_or(vec![], |l| l.practice.clone())
    };
    assert_eq!(trip(&mut g, 30 * STEPS_PER_SECOND as u32), Vec::<u32>::new());
    assert_eq!(trip(&mut g, 3 * MINUTE), [8, 0, 0, 0, 16, 0]);
}

/// Nobody stands far above the others: whatever may be worn at the same time gives together no more than so much, at
/// the highest grade. Most skills give something new to do instead.
#[test]
fn the_skills_that_go_together_stay_within_bounds() {
    let c = real_content();
    let new = c.skills.iter().filter(|s| s.ability.is_some() || !s.by_hand.is_empty()).count();
    assert!(new * 5 >= c.skills.len() * 3, "{new} of {}", c.skills.len());
    for (name, ability) in ff_content::Ability::ALL {
        let skills = c.skills.iter().filter(|s| s.ability == Some(ability)).count();
        let gifts = c.guilds.iter().flat_map(|g| g.works.iter().map(|w| &w.gift).chain([&g.gift]));
        let guilds = gifts.filter(|gift| gift.ability == Some(ability)).count();
        assert!(
            skills == 1 || skills == 0 && guilds > 0,
            "{name}: {skills} skills and {guilds} guilds or works give it"
        );
    }
    // What everybody makes by hand is no gift, unless others need a bench for it: a skill frees the hands of the bench.
    for recipe in c.skills.iter().flat_map(|s| &s.by_hand).map(|(r, _)| c.recipe(*r).unwrap()) {
        let mut all = recipe.inputs.iter().chain(&recipe.outputs);
        assert!(
            (!recipe.by_hand || recipe.hand_at.is_some())
                && all.all(|(i, _)| c.item(*i).unwrap().form == ff_content::Form::Solid),
            "{}",
            recipe.id
        );
    }
    // Each of the two of a choice gives more of one thing than it costs its branch to do without the other one.
    let both = |s: &ff_content::Skill| s.not_with.is_some_and(|o| c.skill(o).unwrap().not_with == Some(s.number));
    let choices: Vec<_> = c.skills.iter().filter(|s| s.not_with.is_some()).collect();
    assert!(choices.len() == 2 * ff_content::BRANCHES.len() && choices.iter().all(|s| both(s) && s.ring == 5));
    let common = |s: &&ff_content::Skill| s.not_with.is_none();
    let all = c.skills.iter().filter(common).fold(ff_content::Knack::default(), |all, s| all.and(&s.knacks[3]));
    let bounds = [
        ("walk", all.walk_pct, 110),
        ("ride", all.ride_pct, 160),
        ("breath", all.breath_pct, 125),
        ("bag", all.bag_pct, 150),
        ("hand", all.hand_pct, 170),
        ("wall", all.wall_pct, 150),
        ("heal", all.heal_pct, 180),
    ];
    let over: Vec<_> = bounds.iter().filter(|(_, pct, most)| pct > most).collect();
    assert!(over.is_empty() && all.knock_pct >= 55, "{over:?} {}", all.knock_pct);
}

/// Two of a team at home, the first with these skills.
fn two(skills: &[&str]) -> (Game, PlayerId) {
    let mut c = easy_content(true);
    skilled(&mut c);
    let mut g = Game::new(c);
    let bo = g.join("Bo", 0);
    learns(&mut g.w, g.me, skills);
    (g, bo)
}

#[test]
fn one_bowl_feeds_the_whole_table_but_takes_nobodys_own_meal() {
    let (mut g, bo) = two(&["shared_table"]);
    let cy = g.join("Cy", 0);
    g.conjure(&["barley_bread", "barley_pottage"]);
    let (bread, pottage) = (g.item("barley_bread"), g.item("barley_pottage"));
    let meal = |g: &Game, p: PlayerId| g.w.folk(p).and_then(|f| f.meal).map(|m| m.0);
    let recipe = g.recipe("~barley_pottage");
    g.try_as(cy, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
    g.run(5);
    g.try_as(cy, PlayerCommand::Eat { item: pottage }).unwrap();
    assert_eq!(meal(&g, bo), None, "Cy eats alone");
    g.act(PlayerCommand::Eat { item: bread });
    assert_eq!([g.me, bo, cy].map(|p| meal(&g, p)), [Some(bread), Some(bread), Some(pottage)]);
}

#[test]
fn skilled_hands_make_what_others_need_a_bench_for() {
    let (mut g, bo) = two(&["pocket_bench"]);
    g.conjure(&["pulley", "gear_shaft"]);
    let recipe = g.recipe("windlass");
    let make = PlayerCommand::CraftByHand { recipe, times: 1 };
    assert_eq!(g.try_as(bo, make.clone()), Err(Refusal::NotPossibleHere {}));
    let before = g.has("windlass");
    g.act(make);
    assert_eq!(g.attempt(give_back(&g, "pocket_bench")), Err(Refusal::Busy {}), "it is still at work");
    g.run(MINUTE);
    assert!(g.has("windlass") > before);
    g.assert_balanced();
}

#[test]
fn a_long_arm_builds_from_further_off() {
    let (mut g, bo) = two(&["long_arm"]);
    g.conjure(&["plank", "peg", "timber_beam", "nail", "iron_strap"]);
    let at = g.pos();
    let me = std::mem::replace(&mut g.me, bo);
    g.conjure(&["plank", "peg", "timber_beam", "nail", "iron_strap"]);
    assert_eq!(g.try_place("chest", at.x, at.z + 35_000, 0), Err(Refusal::TooFar {}));
    g.me = me;
    assert_ne!(g.try_place("chest", at.x, at.z + 35_000, 0), Err(Refusal::TooFar {}));
    assert_eq!(g.try_place("chest", at.x, at.z + 60_000, 0), Err(Refusal::TooFar {}));
}

#[test]
fn looking_around_points_at_an_old_machine_and_then_rests_also_after_a_save() {
    let (mut g, bo) = two(&["lay_of_the_land"]);
    let look = PlayerCommand::UseSkill {};
    assert_eq!(g.try_as(bo, look.clone()), Err(Refusal::NotPossibleHere {}));
    g.w.take_events();
    assert_eq!(g.attempt(look.clone()), Err(Refusal::NoSuchThing {}), "none on this land");
    let mut pack = ff_terrain::Pack::read(&g.w.map().to_pack()).unwrap();
    let at = g.pos();
    pack.places.push(ff_terrain::Place { kind: "ruin".into(), x: at.x + 3000, z: at.z + 30_000 });
    let map = ff_terrain::Map::new(g.w.content(), pack).unwrap();
    g.w = World::from_sections(g.w.content().clone(), Arc::new(map), &g.w.sections()).unwrap();
    g.act(look.clone());
    let told = g.w.take_events();
    let found = told.iter().find_map(|e| if let Event::SkillUsed { pos, .. } = e { Some(*pos) } else { None }).unwrap();
    assert!(g.w.map().old_machines().any(|m| (m.x, m.z) == (found.x, found.z)));
    g.w = World::from_sections(g.w.content().clone(), g.w.map().clone(), &g.w.sections()).unwrap();
    assert_eq!(g.attempt(look.clone()), Err(Refusal::Busy {}));
    // giving it back and learning it anew is no way around the pause
    g.act(give_back(&g, "lay_of_the_land"));
    g.act(learn(&g, "lay_of_the_land"));
    assert_eq!(g.attempt(look.clone()), Err(Refusal::Busy {}));
    g.run(MINUTE);
    g.act(look);
}

#[test]
fn a_nose_for_treasure_points_at_a_full_chest_and_finds_more_in_it() {
    let (mut g, bo) = two(&["treasure_nose", "false_bottom"]);
    let me = g.me;
    let at = g.w.map().blocks().spots[0].pos;
    g.walk(at.x + 9000, at.z);
    let sensed = |g: &mut Game, who: PlayerId| {
        let all = (0..10).filter_map(|_| {
            g.run(STEPS_PER_SECOND as u32);
            g.w.senses(who)
        });
        all.last()
    };
    assert_eq!(sensed(&mut g, bo), None);
    assert_eq!(sensed(&mut g, me), Some(("a chest".to_string(), at)));
    g.w.take_events();
    g.walk(at.x, at.z);
    g.act(PlayerCommand::PickUpFind { at });
    assert!(g.w.cache_is_empty(at));
    assert_eq!(sensed(&mut g, me), None);
}
