//! cargo test --release -p ff-players --test speed -- --ignored --nocapture

mod common;

use common::*;
use ff_api::{PlayerId, TeamId};
use ff_base::{Pos, Rng};
use ff_players::{Input, Players};
use std::collections::BTreeMap;
use std::time::Instant;

/// 512 x 512 m of hills with 2,000 blocks, most of them near the players.
#[test]
#[ignore = "measures time; run in release"]
fn forty_players_under_a_millisecond() {
    let c = content();
    let mut rng = Rng::new(1, "speed");
    let hills = Hills::new(257, 1500, 1);
    let town = town(&hills, 2000, &mut rng);
    let mut p = Players::new();
    for i in 0..40 {
        let mut any = || rng.below(512_000) as i32;
        p.join(&i.to_string(), TeamId(i / 4), Pos::new(any(), 0, any()), 4).unwrap();
    }
    let mut times = vec![];
    for step in 0..20_000 {
        if step % 30 == 0 {
            for i in 0..40 {
                let turn = rng.next_u64() as u16;
                let input =
                    Input { right: 0, forward: 127, turn, jump: rng.below(3) == 0, sprint: true, crouch: false };
                p.set_input(PlayerId(1 + i), input).unwrap();
            }
        }
        let start = Instant::now();
        p.step(&c, &BTreeMap::new(), &hills, &town, &|_, _, _| 100);
        times.push(start.elapsed().as_nanos() as u64 / 1000);
    }
    times.sort_unstable();
    let at = |pct: usize| times[(times.len() - 1) * pct / 100];
    println!("one step of 40 players: middle {} us, 99% {} us, worst {} us", at(50), at(99), at(100));
    assert!(at(99) < 1000);
}
