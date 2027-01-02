//! Two teams on a server bring goods to one public work: both see it grow, only what fits is taken, and it pays once.
mod common;
use common::*;
use ff_api::{PlayerCommand as P, Refusal};
use ff_world::World;

#[test]
fn two_teams_build_one_work_and_only_what_fits_is_taken() {
    let mut c = easy_content();
    for machine in &mut c.machines {
        machine.build_cost.clear();
    }
    let mut s = Stage::with("works", REAL, c);
    let (a, b) = (s.join("Ada", 0), s.join("Bo", 1));
    let hall = |s: &mut Stage, p: usize| {
        let at = s.players[p].client.me().pos;
        s.build(p, s.players[p].placing("market_hall", at.x + 10_000, at.z))
    };
    let halls = [hall(&mut s, a), hall(&mut s, b)];
    for p in [a, b] {
        s.conjure(p, &["plank", "nail"]);
    }
    let plank = s.content.find_item("plank").unwrap();
    let give = |p: usize, item, amount| P::GiveForWork { market: halls[p], work: 0, item, amount };
    assert_eq!(s.attempt(a, give(a, s.content.find_item("nail").unwrap(), 5)), Err(Refusal::Invalid {}));
    assert_eq!(s.attempt(a, give(b, plank, 5)), Err(Refusal::NotYours {}));
    let (held_a, held_b) = (s.players[a].has("plank"), s.players[b].has("plank"));
    s.act(a, give(a, plank, 40));
    // Bo offers far more than the eight that are still wanted.
    s.act(b, give(b, plank, 30));
    s.until(10, "the first stage stands for both", |s| {
        [a, b].iter().all(|&p| s.players[p].client.works().first().is_some_and(|w| w.stage == 1))
    });
    assert_eq!((s.players[a].has("plank"), s.players[b].has("plank")), (held_a - 40, held_b - 8));
    // A plank is worth one coin, and a work pays a fifth more for it.
    s.until(10, "both are paid", |s| {
        [(a, 48), (b, 9)].iter().all(|&(p, coins)| s.players[p].client.progress().coins == coins)
    });
    assert_eq!(s.attempt(b, give(b, plank, 1)), Err(Refusal::Invalid {}));
    let world = &s.server().game().world;
    assert_eq!(world.money(), (57, 0));
    assert!(world.imbalance().is_empty());
    // A save keeps what was built, and is the same again after loading.
    let later = World::from_sections(world.content().clone(), world.map().clone(), &world.sections()).unwrap();
    assert_eq!(later.works_view(), world.works_view());
    assert_eq!(later.works_view()[0].stage, 1);
}
