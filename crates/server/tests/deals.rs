//! Two clients of two teams trade face to face on the server, each seeing only what it is told.
#[path = "common/clocked.rs"]
mod clocked;
mod common;
use common::*;
use ff_api::{PlayerCommand as P, Refusal};

fn walk_to(s: &mut Stage, who: usize, x: i32, z: i32) {
    for _ in 0..60 * 200 {
        let at = s.players[who].client.me().pos;
        let (dx, dz) = (x - at.x, z - at.z);
        let most = dx.abs().max(dz.abs());
        let part = |d: i32| if most < 500 { 0 } else { (i64::from(d) * 127 / i64::from(most)) as i8 };
        s.players[who].client.send(walk(part(dx), part(dz)));
        s.run(1);
        if most < 500 {
            return;
        }
    }
    panic!("never got there");
}

#[test]
fn two_teams_trade_at_a_market_hall_over_the_network() {
    let mut c = easy_content();
    for machine in &mut c.machines {
        machine.build_cost.clear();
    }
    let mut s = Stage::with("deals", REAL, c).on_the_clock();
    let (a, b) = (s.join("Ada", 0), s.join("Bo", 1));
    let at = s.players[a].client.me().pos;
    s.build(a, s.players[a].placing("market_hall", at.x, at.z - 12_000));
    assert!(s.players[a].client.deals().is_empty(), "nobody of another team is here");
    walk_to(&mut s, b, at.x + 1500, at.z);
    s.until(10, "both told", |s| [a, b].iter().all(|&p| !s.players[p].client.deals().is_empty()));
    let [ada, bo] = [a, b].map(|p| s.players[p].client.player().unwrap());
    assert_eq!(s.players[a].client.deals()[0].name, "Bo");
    s.conjure(a, &["plank"]);
    s.conjure(b, &["peg"]);
    let (planks, pegs) = (s.players[a].has("plank"), s.players[b].has("peg"));
    let (plank, peg) = (s.content.find_item("plank").unwrap(), s.content.find_item("peg").unwrap());
    s.act(a, P::DealOffer { with: bo, goods: [(plank, 10)].into() });
    s.act(b, P::DealOffer { with: ada, goods: [(peg, 5)].into() });
    s.until(10, "both lots seen", |s| {
        [a, b].iter().all(|&p| s.players[p].client.deals().first().is_some_and(|d| d.theirs.is_some()))
    });
    assert_eq!(s.players[b].client.deals()[0].theirs, Some(vec![(plank, 10)]));
    let shown = s.players[b].client.deals()[0].their_number;
    let seen = s.players[a].client.deals()[0].their_number;
    s.act(a, P::DealAgree { with: bo, seen });
    // Ada changes the lot; Bo's yes to the old one comes too late.
    s.act(a, P::DealOffer { with: bo, goods: [(plank, 9)].into() });
    assert_eq!(s.attempt(b, P::DealAgree { with: ada, seen: shown }), Err(Refusal::Invalid {}));
    s.until(10, "the new lot", |s| s.players[b].client.deals().first().is_some_and(|d| d.their_number != shown));
    assert!(!s.players[b].client.deals()[0].they_agreed);
    let seen = s.players[b].client.deals()[0].their_number;
    s.act(b, P::DealAgree { with: ada, seen });
    let seen = s.players[a].client.deals()[0].their_number;
    s.act(a, P::DealAgree { with: bo, seen });
    s.until(10, "the swap", |s| {
        s.players[a].has("plank") == planks - 9
            && s.players[a].has("peg") == 5
            && s.players[b].has("plank") == 9
            && s.players[b].has("peg") == pegs - 5
    });
    assert!(s.server().game().world.imbalance().is_empty());

    s.act(a, P::DealOffer { with: bo, goods: [(peg, 1)].into() });
    s.until(10, "another lot", |s| s.players[b].client.deals().first().is_some_and(|d| d.theirs.is_some()));
    walk_to(&mut s, b, at.x + 20_000, at.z);
    s.until(10, "called off", |s| [a, b].iter().all(|&p| s.players[p].client.deals().is_empty()));
    assert_eq!(s.players[a].has("peg"), 5);
}
