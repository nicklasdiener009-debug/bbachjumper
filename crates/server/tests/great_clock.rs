//! The great clock with two players of two teams: what one team delivers, both see built.

mod common;

use common::*;
use ff_api::{Aim, Box3, BuildKind, Ground, PlayerCommand, Refusal};
use ff_base::Pos;
use ff_content::How;

#[test]
fn both_teams_see_the_house_grow_and_the_clock_run() {
    let mut content = easy_content();
    let log = content.find_item("oak_log").unwrap();
    content.stages.iter_mut().for_each(|s| s.delivery = vec![(log, 10)]);
    let mut g = Stage::with("great-clock", FAST, content);
    let (ada, bob) = (g.join("Ada", 0), g.join("Bob", 1));
    g.conjure(ada, &["oak_log"]);
    g.conjure(bob, &["oak_log"]);
    g.run(30);
    let seen = |g: &Stage, who: usize| {
        let news = g.players[who].client.progress();
        (news.great_clock, news.great_shares.iter().map(|s| s.pct).collect::<Vec<_>>())
    };
    assert_eq!(seen(&g, ada), (0, vec![0, 0]));
    // A team of one delivers its share of the ten.
    let deliver = |g: &mut Stage, who: usize| {
        let amount = g.players[who].client.progress().delivery[0].missing;
        g.act(who, PlayerCommand::GiveForStage { item: log, amount });
        g.run(30);
    };
    deliver(&mut g, ada);
    assert_eq!(seen(&g, bob), (1, vec![100, 0]));
    deliver(&mut g, bob);
    assert_eq!(seen(&g, ada), (1, vec![50, 50]));
    (0..4).for_each(|_| deliver(&mut g, ada));
    for who in [ada, bob] {
        assert_eq!(seen(&g, who), (5, vec![83, 16]));
    }
    assert!(g.players[ada].client.progress().finished);
    assert!(!g.players[bob].client.progress().finished);
}

#[test]
fn nothing_is_built_into_the_foundations() {
    let mut g = Stage::with("great-clock-ground", FAST, easy_content());
    let ada = g.join("Ada", 0);
    let house = g.players[ada].client.land().great_clock_foundations().expect("the test map has a town");
    let at = g.players[ada].client.land().great_clock().unwrap();
    let land = g.players[ada].client.land();
    let ground = |x, z| land.height(x, z);
    let machine = g.players[ada].client.content().find_machine("chest").unwrap();
    let size = g.players[ada].client.content().machine(machine).unwrap().size;
    let inside = Box3::standing(Pos::new(at.x, ground(at.x, at.z), at.z), size, 0);
    assert!(inside.overlaps(&house) && land.taken(&inside));
    // The same check runs on the server and in the preview of the client.
    let may = |pos| {
        let p = &g.players[ada].client;
        let kind = BuildKind::Machine { id: machine };
        p.building().may_stand(p.content(), &**p.land(), &[], &kind, pos, 0, false)
    };
    assert_eq!(may(Pos::new(at.x, ground(at.x, at.z), at.z)), Err(Refusal::Blocked {}));
    let x = house.high.x + 8000;
    assert_ne!(may(Pos::new(x, ground(x, at.z), at.z)), Err(Refusal::Blocked {}));
}

#[test]
fn a_rival_sees_from_far_how_far_a_team_is_and_its_tall_buildings() {
    let mut content = easy_content();
    let log = content.find_item("oak_log").unwrap();
    content.stages.iter_mut().for_each(|s| s.delivery = vec![(log, 10)]);
    let mut g = Stage::with("great-clock-far", FAST, content);
    let (ada, bob) = (g.join("Ada", 0), g.join("Bob", 1));
    g.conjure(ada, &["oak_log"]);
    g.run(30);
    let amount = g.players[ada].client.progress().delivery[0].missing;
    g.act(ada, PlayerCommand::GiveForStage { item: log, amount });
    g.run(30);
    let built = |g: &Stage, who: usize| {
        g.players[who].client.progress().great_shares.iter().map(|s| s.built).collect::<Vec<_>>()
    };
    assert_eq!(built(&g, bob), [1, 0]);

    let content = g.players[ada].client.content().clone();
    let windmill = content.find_machine("windmill").unwrap();
    let chest = content.find_machine("chest").unwrap();
    for (item, n) in [windmill, chest].iter().flat_map(|m| content.machine(*m).unwrap().build_cost.clone()) {
        let item = content.item(item).unwrap().id.clone();
        while g.players[ada].has(&item) < n {
            g.conjure(ada, &[&item]);
        }
    }
    let at = g.players[ada].client.me().pos;
    let grid = |v: i32| v.div_euclid(500) * 500;
    let (x, z) = (grid(at.x), grid(at.z));
    let command = g.players[ada].placing("windmill", x + 9000, z);
    let tall = g.build(ada, command);
    let command = g.players[ada].placing("chest", x - 4000, z);
    let low = g.build(ada, command);
    g.run(400);
    let bobs = &g.players[bob].client;
    let apart = bobs.me().pos.distance(g.players[ada].client.me().pos);
    assert!(apart > 100_000, "the teams start only {apart} mm apart");
    assert!(bobs.building().get(tall).is_none() && bobs.building().get(low).is_none(), "out of sight");
    // Only the tall one, and only which kind stands where.
    assert_eq!(bobs.skyline().iter().map(|t| (t.entity, t.machine)).collect::<Vec<_>>(), [(tall, windmill)]);
    g.act(ada, PlayerCommand::Remove { entity: tall });
    g.run(400);
    assert!(g.players[bob].client.skyline().is_empty());
}

#[test]
fn two_players_work_for_the_goal_that_one_of_them_set() {
    let mut content = easy_content();
    let tools = content.find_unlock("first_tools").unwrap();
    content.unlocks[usize::from(tools.0)].how = How::Milestone;
    let mut g = Stage::with("goal", FAST, content);
    let (ada, bob, eve) = (g.join("Ada", 0), g.join("Bob", 0), g.join("Eve", 1));
    let content = g.players[ada].client.content().clone();
    let aim = Aim::Unlock { unlock: tools };
    g.act(ada, PlayerCommand::Aim { at: Some(aim) });
    g.until(10, "both know the goal", |g| [ada, bob].iter().all(|p| g.players[*p].client.progress().aim == Some(aim)));
    assert_eq!(g.players[eve].client.progress().aim, None, "no other team is told");

    // Each brings a part of the same good, and both see how much there is.
    let (item, amount) = content.unlock(tools).unwrap().cost[0];
    let id = content.item(item).unwrap().id.clone();
    for (who, part) in [(ada, 2), (bob, 3)] {
        g.conjure(who, &[&id]);
        g.act(who, PlayerCommand::GiveForUnlock { unlock: tools, item, amount: part });
    }
    let missing = (item, amount - 5);
    g.until(10, "both see what is still missing", |g| {
        [ada, bob].iter().all(|p| {
            let begun = &g.players[*p].client.progress().begun;
            begun.iter().any(|(unlock, left)| *unlock == tools && left.contains(&missing))
        })
    });

    // The rest from both: the goal is reached and gone.
    for (n, (item, amount)) in content.unlock(tools).unwrap().cost.iter().enumerate() {
        let (who, id) = ([ada, bob][n % 2], content.item(*item).unwrap().id.clone());
        while g.players[who].has(&id) < *amount {
            g.conjure(who, &[&id]);
        }
        let amount = if n == 0 { amount - 5 } else { *amount };
        g.act(who, PlayerCommand::GiveForUnlock { unlock: tools, item: *item, amount });
    }
    g.until(10, "unlocked for both, and the goal is gone", |g| {
        [ada, bob].iter().all(|p| {
            let client = &g.players[*p].client;
            client.unlocks().contains(&tools) && client.progress().aim.is_none()
        })
    });
}
