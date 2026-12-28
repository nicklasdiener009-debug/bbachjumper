//! The goal that a team sets for itself on the road through the stages.

mod common;

use common::*;
use ff_api::*;
use ff_content::How;

fn at(g: &Game, id: &str) -> PlayerCommand {
    PlayerCommand::Aim { at: Some(Aim::Unlock { unlock: g.unlock(id) }) }
}

#[test]
fn one_sets_the_goal_and_all_of_the_team_are_told() {
    let mut g = Game::new(easy_content(false));
    let (bo, eve) = (g.join("Bo", 0), g.join("Eve", 1));
    g.w.take_events();
    let far = at(&g, "the_portal");
    g.try_as(bo, far.clone()).unwrap();
    let goal = Aim::Unlock { unlock: g.unlock("the_portal") };
    let told = Event::AimSet { player: bo, at: Some(goal) };
    assert_eq!(g.w.take_events(), [told]);
    assert_eq!((g.w.team_aim(TeamId(0)), g.w.team_aim(TeamId(1))), (Some(goal), None));
    // The same again is no news, and the other team has its own.
    g.act(far);
    assert!(g.w.take_events().is_empty());
    let stage = g.w.content().find_stage("heavens").unwrap();
    g.try_as(eve, PlayerCommand::Aim { at: Some(Aim::Delivery { stage }) }).unwrap();
    assert_eq!(g.w.team_aim(TeamId(0)), Some(goal));
    // It is in the save, and anybody may take it away.
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(again.team_aim(TeamId(0)), Some(goal));
    g.act(PlayerCommand::Aim { at: None });
    assert_eq!(g.w.team_aim(TeamId(0)), None);
}

#[test]
fn what_cannot_be_worked_for_is_no_goal() {
    let mut g = Game::new(easy_content(false));
    let found = g.w.content().unlocks.iter().find(|u| u.how == How::Found).unwrap().id.clone();
    for id in ["first_camp", &found] {
        assert_eq!(g.attempt(at(&g, id)), Err(Refusal::Invalid {}), "{id}");
    }
}

#[test]
fn a_goal_that_is_reached_is_gone() {
    let mut g = Game::new(easy_content(false));
    let bo = g.join("Bo", 0);
    g.act(at(&g, "first_tools"));
    let cost = g.w.content().unlock(g.unlock("first_tools")).unwrap().cost.clone();
    // Both bring a part of it.
    for (n, (item, amount)) in cost.iter().enumerate() {
        let who = [g.me, bo][n % 2];
        let recipe = g.recipe(&format!("~{}", g.w.content().item(*item).unwrap().id));
        g.try_as(who, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
        g.run(5);
        assert!(g.w.team_aim(TeamId(0)).is_some());
        let unlock = g.unlock("first_tools");
        g.try_as(who, PlayerCommand::GiveForUnlock { unlock, item: *item, amount: *amount }).unwrap();
    }
    assert_eq!(g.w.team_aim(TeamId(0)), None);
    assert!(!g.w.sections().iter().any(|s| s.id == 80), "nothing is left to save");
}
