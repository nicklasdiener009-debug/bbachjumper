//! Two teams on a server: an exhibit stays with its team until it is opened, tells only kinds and relative places, and
//! is gone for the others when it is closed.
mod common;
use common::*;
use ff_api::{Marked, PlayerCommand as P, Refusal, ShowPiece};
use ff_base::Pos;
use ff_world::World;

#[test]
fn an_exhibit_is_seen_by_others_only_while_it_is_open() {
    let mut c = easy_content();
    for machine in &mut c.machines {
        machine.build_cost.clear();
    }
    let mut s = Stage::with("exhibit", REAL, c);
    let (a, b) = (s.join("Ada", 0), s.join("Bo", 1));
    let hall = |s: &mut Stage, p: usize| {
        let at = s.players[p].client.me().pos;
        s.build(p, s.players[p].placing("market_hall", at.x + 10_000, at.z))
    };
    let (mine, theirs) = (hall(&mut s, a), hall(&mut s, b));
    let pick = |e| P::Exhibit { pieces: Marked::new(&[e]).unwrap(), detail: e };
    assert_eq!(s.attempt(a, pick(theirs)), Err(Refusal::NotYours {}));
    let show = |open| P::ShowExhibit { open, crest: false };
    assert_eq!(s.attempt(a, show(true)), Err(Refusal::NoSuchThing {}));
    s.act(a, pick(mine));
    s.until(10, "the team sees it", |s| s.players[a].client.exhibits().len() == 1);
    let seen = s.players[a].client.exhibits()[0].clone();
    assert!(seen.own && !seen.open && seen.crest.is_none());
    // One piece lies at its own low corner, wherever it was built.
    assert!(matches!(seen.pieces[..], [ShowPiece::Block { at, .. }] if at == Pos::new(0, 0, 0)));
    assert!(s.players[b].client.exhibits().is_empty());

    s.act(a, show(true));
    s.until(10, "the other team sees it", |s| !s.players[b].client.exhibits().is_empty());
    let there = s.players[b].client.exhibits()[0].clone();
    assert!(!there.own && there.crest.is_none());
    assert_eq!(there.pieces, seen.pieces);

    // A save keeps it.
    let world = &s.server().game().world;
    let later = World::from_sections(world.content().clone(), world.map().clone(), &world.sections()).unwrap();
    assert_eq!(later.exhibits(world.players().all().next().unwrap().1.team).len(), 1);

    s.act(a, show(false));
    s.until(10, "closed again", |s| s.players[b].client.exhibits().is_empty());
    s.act(a, P::EndExhibit {});
    s.until(10, "gone", |s| s.players[a].client.exhibits().is_empty());
}
