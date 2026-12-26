//! Over the network: a player leaves, the factory of the team runs on, and on coming back they are told what it
//! made. Both players of the team hear how the season's contest stands once the great clock runs.

mod common;

use common::*;
use ff_api::{Event, PlayerCommand};
use ff_client_core::Note;

fn heard(s: &Stage, who: usize, what: impl Fn(&Event) -> bool) -> bool {
    s.players[who].notes.iter().any(|n| matches!(n, Note::Event(e) if what(e)))
}

#[test]
fn what_the_factory_made_and_how_the_contest_stands() {
    let mut content = easy_content();
    let log = content.find_item("oak_log").unwrap();
    content.stages.iter_mut().for_each(|s| s.delivery = vec![(log, 2)]);
    content.balance.insert("season_minutes".into(), 1);
    content.balance.insert("away_summary_minutes".into(), 0);
    let mut s = Stage::with("season-contests", FAST, content);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let at = s.players[ada].client.me().pos;
    let bench = build_paid(&mut s, ada, "shaping_bench", at.x + 5000, at.z);
    let recipe = s.content.find_recipe("plank");
    s.act(ada, PlayerCommand::SetRecipe { entity: bench, recipe });
    s.conjure(ada, &["oak_log"]);
    while !s.players[ada].client.progress().finished {
        let amount = s.players[ada].client.progress().delivery[0].missing;
        s.act(ada, PlayerCommand::GiveForStage { item: log, amount });
        s.run(30);
    }
    s.until(90, "the contest's standing", |s| {
        [ada, bob].iter().all(|who| heard(s, *who, |e| matches!(e, Event::Contest { .. })))
    });

    let put = s.players[ada].put(bench, "oak_log", 8);
    s.act(ada, put);
    // Ada's game is closed; Bob stays.
    s.players.remove(ada);
    s.until(30, "Ada is gone", |s| s.server().players() == 1);
    let bob = 0;
    s.run(20 * ff_base::STEPS_PER_SECOND);
    let ada = s.join("Ada", 0);
    let plank = s.content.find_item("plank").unwrap();
    s.until(30, "the news", |s| {
        heard(s, ada, |e| matches!(e, Event::WhileAway { made, .. } if made.iter().any(|(i, n)| *i == plank && *n > 0)))
    });
    assert!(!heard(&s, bob, |e| matches!(e, Event::WhileAway { .. })), "Ada's absence is Ada's news");
}
