//! A great fair, plague or siege with two players on a real server: both learn of it, walk
//! there, get the gift, bring the goods between them and win the prize. A server that is
//! killed halfway changes nothing.
#![allow(unsafe_code)] // the C interface, which other helpers here use

mod common;

use common::*;
use ff_api::{Event, PlayerCommand};
use ff_client_core::Note;

/// One after a minute, down at once, two players' goods to win it. No finds in between.
fn quick() -> ff_content::Content {
    let mut c = easy_content();
    c.finds.clear();
    for (id, value) in [
        ("call_gap_min_minutes", 1),
        ("call_gap_max_minutes", 1),
        ("call_warning_minutes", 0),
        ("find_near_m", 15),
        ("find_far_m", 30),
    ] {
        c.balance.insert(id.into(), value);
    }
    for call in &mut c.calls {
        // One craft brings a hundred.
        call.amount = 200;
    }
    c
}

/// Walks both there.
fn go_to(s: &mut Stage, who: &[usize], x: i32, z: i32) {
    let mut last = vec![None; who.len()];
    for _ in 0..60 * 60 {
        let mut done = true;
        for (n, &p) in who.iter().enumerate() {
            let at = s.players[p].client.me().pos;
            let toward = |far: i32| if far.abs() < 1500 { 0 } else { 127 * far.signum() as i8 };
            let step = (toward(x - at.x), toward(z - at.z));
            done &= step == (0, 0);
            if last[n] != Some(step) {
                s.players[p].client.send(walk(step.0, step.1));
                last[n] = Some(step);
            }
        }
        s.run(1);
        if done {
            return;
        }
    }
    panic!("never got there");
}

/// Hands over what the client offers, as the use key does.
fn give(s: &mut Stage, who: usize) {
    let (item, amount, keeps) = s.players[who].client.call_takes().expect("something to give");
    assert_eq!((amount, keeps), (100, 0));
    s.players[who].client.send(PlayerCommand::GiveToCall { item, amount });
}

fn heard(s: &Stage, who: usize, what: impl Fn(&Event) -> bool) -> bool {
    s.players[who].notes.iter().any(|n| matches!(n, Note::Event(e) if what(e)))
}

#[test]
fn two_players_answer_a_call_together() {
    let mut s = Stage::with("calls", FAST, quick());
    let ada = s.join("Ada", 0);
    let bob = s.join("Bob", 0);
    s.until(90, "a call", |s| [ada, bob].iter().all(|p| !s.players[*p].client.calls().is_empty()));
    let call = s.players[ada].client.calls()[0];
    assert_eq!(s.players[bob].client.calls()[0], call, "both are told the same");
    assert!([ada, bob].iter().all(|p| heard(&s, *p, |e| matches!(e, Event::CallBegan { .. }))));
    let kind = s.content.calls[usize::from(call.kind)].clone();
    let wanted = s.content.item(kind.wants).unwrap().id.clone();

    // Ada brings half.
    s.conjure(ada, &[&wanted]);
    go_to(&mut s, &[ada, bob], call.pos.x, call.pos.z);
    s.run(40);
    assert_eq!((s.players[ada].client.calls()[0].given, s.players[ada].has(&wanted)), (0, 100), "not by itself");
    give(&mut s, ada);
    s.until(10, "half brought", |s| [ada, bob].iter().all(|p| s.players[*p].client.calls()[0].given == 100));
    assert_eq!(s.players[ada].has(&wanted), 0);

    // The server is killed. Both come back, and what was brought still counts.
    s.players.clear();
    s.server.take();
    s.start(open());
    let ada = s.join("Ada", 0);
    let bob = s.join("Bob", 0);
    s.until(10, "as before", |s| s.players[ada].client.calls().first().is_some_and(|c| c.given == 100));

    // The restart can lose the last steps of the walk.
    go_to(&mut s, &[bob], call.pos.x, call.pos.z);
    s.conjure(bob, &[&wanted]);
    assert_eq!(s.players[bob].has(&wanted), 100);
    let here = s.players[bob].client.me().pos;
    assert!((here.x - call.pos.x).abs() < 3000 && (here.z - call.pos.z).abs() < 3000, "still there");
    give(&mut s, bob);
    s.until(30, "the prize", |s| [ada, bob].iter().all(|p| heard(s, *p, |e| matches!(e, Event::CallAnswered { .. }))));
    s.until(20, "all fetched", |s| s.players[ada].client.calls()[0].left == 0);
    assert!(s.players[ada].client.calls()[0].answered);
    assert_eq!(s.players[bob].has(&wanted), 0);
    let book = s.server().game().world.book(ff_api::TeamId(0)).unwrap();
    assert_eq!(book.honours.iter().collect::<Vec<_>>(), [&kind.id]);
    let c = s.content.clone();
    let got = |s: &Stage, who: usize| {
        let ids = c.parts.iter().map(|p| c.item(p.item).unwrap().id.as_str());
        ids.map(|id| s.players[who].has(id)).sum::<u32>()
    };
    // The last parts can still be on their way to a bag when the call says that none are left.
    s.until(10, "every part in a bag", |s| got(s, ada) + got(s, bob) >= kind.parts + kind.gift_parts);
    let (mine, theirs) = (got(&s, ada), got(&s, bob));
    assert!(mine + theirs >= kind.parts + kind.gift_parts, "{mine} and {theirs}");
    assert!(mine > 0 && theirs > 0, "both have some");
    assert!(s.server().game().world.imbalance().is_empty());
}
