//! The season contests after the great clock runs, and what somebody hears who was away.

mod common;

use common::*;
use ff_api::*;
use ff_content::How;

const MINUTE: u32 = 60 * 60;

#[test]
fn a_contest_is_won_and_who_was_away_hears_of_it() {
    let mut c = easy_content(true);
    let log = c.find_item("oak_log").unwrap();
    c.stages.iter_mut().for_each(|s| s.delivery = vec![(log, 1)]);
    // The easy content gives every unlock from the start: the drawings are to be won here.
    c.unlocks.iter_mut().filter(|u| u.id.starts_with("find_")).for_each(|u| u.how = How::Found);
    c.machines.iter_mut().for_each(|m| m.power_w = 0);
    c.balance.insert("season_minutes".into(), 1);
    c.balance.insert("contest_bar_worth".into(), 1);
    c.balance.insert("away_summary_minutes".into(), 1);
    let mut g = Game::new(c);
    let team = TeamId(0);
    let bob = g.join("Bob", 1);
    while !g.w.progress().team(team).unwrap().finished() {
        g.conjure(&["oak_log"]);
        g.act(PlayerCommand::GiveForStage { item: log, amount: 1 });
    }
    g.conjure(&["plank", "iron_bar"]);
    let at = g.pos();
    let bench = g.place("shaping_bench", at.x + 4000, at.z, 0);
    let plank = g.item("plank");
    let recipe = g.recipe("plank");
    g.act(PlayerCommand::SetRecipe { entity: bench, recipe: Some(recipe) });
    // The bench holds little: it is fed all the time.
    let work = |g: &mut Game, steps: u32| {
        for _ in 0..steps / 240 {
            if g.has("oak_log") < 2 {
                g.conjure(&["oak_log"]);
            }
            let _ = g.attempt(PlayerCommand::Put { entity: bench, item: log, amount: 2 });
            // Or it stands still once it is full.
            let amount = g.inside(bench, "plank");
            if amount > 0 {
                let _ = g.attempt(PlayerCommand::Take { entity: bench, item: plank, amount });
            }
            g.run(240);
        }
    };

    // Each season another good of the market: run until it is the planks' turn.
    let mut seasons = 0;
    let bar = loop {
        g.w.take_events_with_audience();
        work(&mut g, 240);
        let news = g.w.take_events_with_audience().into_iter().rev().find_map(|(_, e)| match e {
            Event::Contest { item, bar, teams, .. } if item == plank => Some((bar, teams)),
            _ => None,
        });
        if let Some((bar, teams)) = news {
            assert_eq!(teams.iter().map(|t| t.0).collect::<Vec<_>>(), vec![team, TeamId(1)]);
            break bar;
        }
        seasons += 1;
        assert!(seasons < 2000, "the planks never had their turn");
    };
    assert!(bar >= 1);
    let saved = g.w.sections();
    assert!(loaded(&g.w, &saved).unwrap().sections() == saved);

    let mut events = vec![];
    while !events.iter().any(|e| matches!(e, Event::ContestWon { .. })) {
        work(&mut g, 240);
        events.extend(g.w.take_events());
        assert!(g.w.tick() < 1_000_000, "the season never ended");
    }
    let won = events.iter().find_map(|e| match e {
        Event::ContestWon { team: t, item, prize } if (*t, *item) == (team, plank) => *prize,
        _ => None,
    });
    let prize = won.expect("a drawing for the winner");
    assert!(g.w.content().unlock(prize).unwrap().id.starts_with("find_"));
    assert!(g.w.progress().team(team).unwrap().unlocked().contains(&prize));
    assert!(!g.w.progress().team(TeamId(1)).unwrap().unlocked().contains(&prize));
    assert_eq!((g.w.contests_won(team), g.w.contests_won(TeamId(1))), (1, 0));

    // Bob goes, Ada stays and works. Bob's team made nothing, so there is nothing to tell them.
    let ada = g.me;
    act(&mut g.w, &leave(bob)).unwrap();
    work(&mut g, 2 * MINUTE);
    g.w.take_events();
    act(&mut g.w, &join("Bob", 1)).unwrap();
    assert!(!g.w.take_events().iter().any(|e| matches!(e, Event::WhileAway { .. })));

    // Ada goes: the bench goes on, and they hear of the planks.
    work(&mut g, MINUTE);
    let _ = g.attempt(PlayerCommand::Put { entity: bench, item: log, amount: 8 });
    act(&mut g.w, &leave(ada)).unwrap();
    g.run(2 * MINUTE);
    let saved = g.w.sections();
    let mut later = loaded(&g.w, &saved).unwrap();
    later.take_events();
    act(&mut later, &join("Ada", 0)).unwrap();
    let told = later.take_events_with_audience().into_iter().find_map(|(to, e)| match e {
        Event::WhileAway { minutes, made, .. } => Some((to, minutes, made)),
        _ => None,
    });
    let (to, minutes, made) = told.expect("told after being away");
    assert_eq!(to, Audience::Player { player: ada });
    assert_eq!(minutes, 2);
    assert!(made.iter().any(|(item, n)| *item == plank && *n > 0), "{made:?}");
    g.assert_balanced();
}
