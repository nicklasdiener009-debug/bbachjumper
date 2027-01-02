//! What a team has seen with its own eyes, with two players of two teams: only whoever comes close has looked, and it
//! is still there after saving and loading.

mod common;

use common::*;
use ff_api::TeamId;
use ff_content::ClockId;

#[test]
fn only_who_comes_close_has_seen_it_and_a_save_keeps_it() {
    let mut c = easy_content(false);
    let spawn = Game::new(c.clone()).pos();
    (c.clocks[0].x, c.clocks[0].z) = (spawn.x, spawn.z);
    (c.clocks[1].x, c.clocks[1].z) = (spawn.x + 60_000, spawn.z);
    let mut g = Game::new(c);
    g.join("Bo", 0);
    g.join("Eve", 1);
    g.run(2 * ff_base::STEPS_PER_SECOND as u32);

    let seen = g.w.team_traces(TeamId(0)).unwrap().clocks.clone();
    assert!(seen.contains(&(ClockId(0), false)));
    assert!(!seen.iter().any(|(clock, _)| *clock == ClockId(1)), "too far to have looked");

    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(again.team_traces(TeamId(0)).unwrap().clocks, seen);
}
