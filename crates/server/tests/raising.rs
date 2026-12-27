//! Two players raise a machine together on a real server, and what hangs on it follows by itself.

#[path = "common/clocked.rs"]
mod clocked;
mod common;

use common::*;
use ff_api::PlayerCommand;

#[test]
fn a_friend_helps_to_raise_a_machine() {
    let mut content = easy_content();
    content.balance.insert("raise_by_hand".into(), 1);
    content.balance.insert("tools_needed".into(), 0);
    let mut s = Stage::with("raising", FAST, content);
    let (ada, bob, eve) = (s.join("Ada", 0), s.join("Bob", 0), s.join("Eve", 1));
    let at = s.players[ada].client.me().pos;
    let place = s.players[ada].placing("shaping_bench", at.x + 4000, at.z);
    s.act(ada, place);
    let outline = |s: &Stage, who: usize| s.players[who].client.outlines().iter().next().map(|(e, o)| (*e, o.clone()));
    s.until(10, "the outline", |s| [ada, bob].iter().all(|p| outline(s, *p).is_some()));
    assert!(outline(&s, eve).is_none());
    let (bench, _) = outline(&s, ada).unwrap();

    let raise = PlayerCommand::Raise { outline: bench };
    assert!(s.players[ada].client.can(&raise).is_err(), "with an empty bag");
    s.conjure(ada, &["plank"]);
    s.act(ada, raise.clone());
    s.until(10, "Bob's sight of the planks", |s| outline(s, bob).is_some_and(|o| o.1.fitted.len() == 1));
    assert_eq!(s.players[bob].client.fitted().count(), 1);
    s.conjure(bob, &["iron_bar"]);
    s.act(bob, raise.clone());
    (0..3).for_each(|n| s.act([ada, bob][n % 2], raise.clone()));
    s.until(10, "the bench", |s| {
        [ada, bob].iter().all(|p| outline(s, *p).is_none() && s.players[*p].client.machine(bench).is_some())
    });
    s.run(120);
    s.assert_mirrors(ada, 1);
}
