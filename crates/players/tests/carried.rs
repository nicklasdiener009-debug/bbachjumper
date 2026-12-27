//! Players whom something else takes along: they don't walk, but their hands still work.

mod common;

use common::*;
use ff_api::TeamId;
use ff_base::Pos;
use ff_players::{Input, Motion, Players};
use std::collections::BTreeMap;

#[test]
fn a_carried_player_is_where_it_says_and_walks_on_from_there() {
    let c = content();
    let mut p = Players::new();
    let (ann, ben) =
        (p.join("Ann", TeamId(1), Pos::default(), 4).unwrap(), p.join("Ben", TeamId(1), Pos::default(), 4).unwrap());
    let input = Input { right: 0, forward: 127, turn: 0, jump: true, sprint: false, crouch: false };
    p.set_input(ann, input).unwrap();
    p.set_input(ben, input).unwrap();
    for z in 0..60 {
        let there = Pos::new(9000, 700, z * 200);
        p.step(&c, &BTreeMap::from([(ann, there)]), &Slope(0), &(), &|_, _, _| 100);
        assert_eq!((p.get(ann).unwrap().pos, p.motion(ann)), (there, Some(Motion::default())));
    }
    assert!(p.get(ben).unwrap().pos.z > 3000);
    p.carry_to(ann, Pos::new(9000, 0, 0));
    p.step(&c, &BTreeMap::new(), &Slope(0), &(), &|_, _, _| 100);
    let pos = p.get(ann).unwrap().pos;
    assert!(pos.y > 0 && (1..200).contains(&pos.z), "{pos:?}");
}
