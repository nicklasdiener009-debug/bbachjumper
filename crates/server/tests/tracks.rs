//! A cart wears a track that the team's players see, and another team is not told of.

mod common;

use common::*;

#[test]
fn the_own_team_sees_the_track_and_another_does_not() {
    let mut s = Stage::with("tracks", FAST, easy_content());
    let address = s.invitation();
    let (ada, bo) = (s.join_at(&address, "Ada", 0), s.join_at(&address, "Bo", 0));
    let eve = s.join_at(&address, "Eve", 1);
    s.conjure(ada, &["oak_log", "plank"]);
    let ([mine, _], _) = new_cart(&mut s, ada);
    s.conjure(ada, &["iron_ore"]);
    let has = s.players[ada].has("iron_ore");
    let put = s.players[ada].put(mine, "iron_ore", has);
    s.act(ada, put);
    let seen = |s: &Stage, who: usize| s.players[who].client.tracks().clone();
    s.until(120, "a track", |s| seen(s, ada).len() > 5 && seen(s, bo) == seen(s, ada));
    assert!(seen(&s, eve).is_empty());
}
