use ff_api::{Axis, BuildKind, EntityId, Ground, Marked, PlayerCommand, PortRef, QuarterTurn, Refusal};
use ff_base::Pos;
use ff_client_core::*;
use std::sync::Arc;

const FRAME: u64 = 16_667;

fn land() -> Client {
    Client::offline(Arc::new(content().unwrap()))
}

fn walk(c: &mut Client, forward: i8, turn: u16, frames: u32) {
    for _ in 0..frames {
        c.send(PlayerCommand::Move {
            right: Axis::default(),
            forward: Axis::new(forward),
            turn,
            jump: false,
            sprint: false,
        });
        c.update(FRAME);
    }
}

fn chest(c: &Client, east: i32, north: i32) -> PlayerCommand {
    let (me, id) = (c.me().pos, c.content().find_machine("chest").unwrap());
    let (x, z) = (me.x + east, me.z + north);
    let (pos, turn) = (Pos::new(x, c.land().height(x, z), z), QuarterTurn::default());
    PlayerCommand::Place { kind: BuildKind::Machine { id }, pos, turn }
}

fn built(notes: &[Note]) -> Vec<EntityId> {
    let new = |n: &Note| if let Note::Built { entity, .. } = n { Some(*entity) } else { None };
    notes.iter().filter_map(new).collect()
}

#[test]
fn walks_with_the_real_legs() {
    let mut c = land();
    assert_eq!(c.state(), &State::Playing);
    let from = c.me().pos;
    walk(&mut c, 127, 0, 60);
    let far = c.me().pos.z - from.z;
    assert!((3900..=4100).contains(&far), "{far}");
    assert!(c.me().on_ground);
    // Half a step later the feet are drawn half a step further.
    let feet = c.me().feet[2];
    c.update(FRAME / 2);
    assert!(c.me().feet[2] > feet);
    // A short tap on jump counts even if the next frame has let go.
    for jump in [true, false] {
        c.send(PlayerCommand::Move { right: Axis::default(), forward: Axis::default(), turn: 0, jump, sprint: false });
    }
    c.update(FRAME * 3);
    assert!(!c.me().on_ground);
}

#[test]
fn an_act_shows_for_a_second() {
    let mut c = land();
    let mut films = |acts: &[PlayerCommand]| {
        let mut seen: Vec<(Doing, u64, u32)> = vec![];
        for act in acts {
            c.send(act.clone());
            for _ in 0..30 {
                c.update(FRAME);
                let does = c.me().does;
                assert!(does.since <= c.moment().0);
                match seen.last_mut() {
                    Some(last) if (last.0, last.1) == (does.doing, does.since) => last.2 += 1,
                    _ => seen.push((does.doing, does.since, 1)),
                }
            }
        }
        (0..90).for_each(|_| _ = c.update(FRAME));
        assert_eq!(c.me().does.doing, Doing::Idle {});
        (seen, c.building().all().last().map(|(e, _)| e))
    };
    let here = land();
    // Two chests within a second are one go.
    let (seen, last) = films(&[chest(&here, 3000, 0), chest(&here, -3000, 0)]);
    assert_eq!((seen.len(), seen[0].0, seen[0].2), (1, Doing::Building {}, 60));
    let (seen, _) = films(&[PlayerCommand::Remove { entity: last.unwrap() }]);
    assert_eq!((seen.len(), seen[0].0), (1, Doing::TakingAway {}));
    let (seen, _) = films(&[PlayerCommand::Remove { entity: last.unwrap() }]);
    assert_eq!((seen.len(), seen[0].0), (1, Doing::Idle {}), "refused");
}

#[test]
fn a_line_is_built_carries_and_goes_again() {
    let mut c = land();
    assert!(c.can(&chest(&c, 0, 0)) == Err(Refusal::Blocked {}), "not where I stand");
    assert!(!c.can(&chest(&c, 0, 4000)).unwrap().is_empty());
    let numbers = [chest(&c, 0, 4000), chest(&c, 0, 12_000)].map(|w| c.send(w));
    c.update(FRAME);
    let notes = c.notes();
    let ends = built(&notes);
    assert_eq!(ends.len(), 2);
    assert!(numbers.iter().all(|n| notes.contains(&Note::Done { number: *n })));

    let kind = c.content().find_transport("belt_1").unwrap();
    let port = |i: usize, port| PortRef { entity: ends[i], port };
    let belt = PlayerCommand::PlaceLine { kind, from: port(0, 1), to: port(1, 0), via: vec![] };
    let (first, second) = (c.send(belt.clone()), c.send(belt));
    c.update(FRAME);
    let notes = c.notes();
    assert!(notes.contains(&Note::Done { number: first }));
    assert!(notes.contains(&Note::Refused { number: second, why: Refusal::PortTaken {} }));
    let belt = built(&notes)[0];

    let item = c.content().find_item("plank").unwrap();
    c.send(PlayerCommand::Put { entity: ends[0], item, amount: 5 });
    let (mut last, mut most) = (0.0, 0);
    for _ in 0..240 {
        c.update(FRAME);
        let items = c.belt(belt);
        most = most.max(items.len());
        if let (Some(first), 1) = (items.first(), items.len()) {
            assert!(first.along >= last && first.along <= 1.0);
            last = first.along;
        }
    }
    assert!(most >= 2, "{most}");
    for _ in 0..1200 {
        c.update(FRAME);
    }
    let inside = c.machine(ends[1]).unwrap().inside;
    assert_eq!((inside[0].item, inside[0].amount), (item, 5));

    c.notes();
    let marked = PlayerCommand::RemoveMany { entities: Marked::new(&[ends[0], ends[1], belt]).unwrap() };
    assert_eq!(land().can(&marked), Err(Refusal::NoSuchThing {}));
    assert_eq!(c.can(&marked), Ok(vec![]));
    c.send(PlayerCommand::Remove { entity: ends[0] });
    c.update(FRAME);
    let gone: Vec<_> = c.notes().into_iter().filter(|n| matches!(n, Note::Gone { .. })).collect();
    assert_eq!(gone, [Note::Gone { entity: belt }, Note::Gone { entity: ends[0] }]);
    assert!(c.machine(ends[0]).is_none() && c.belt(belt).is_empty());

    // Many at once: a belt and both its ends, or none.
    let ends = {
        c.send(chest(&c, 0, 4000));
        c.update(FRAME);
        [built(&c.notes())[0], ends[1]]
    };
    let port = |i: usize, port| PortRef { entity: ends[i], port };
    c.send(PlayerCommand::PlaceLine { kind, from: port(0, 1), to: port(1, 0), via: vec![] });
    c.update(FRAME);
    let belt = built(&c.notes())[0];
    assert_eq!(c.can(&marked), Err(Refusal::NoSuchThing {}));
    c.send(PlayerCommand::RemoveMany { entities: Marked::new(&[ends[0], ends[1], belt]).unwrap() });
    c.update(FRAME);
    let notes = c.notes();
    assert_eq!(notes.iter().filter(|n| matches!(n, Note::Gone { .. })).count(), 3);
    assert!(notes.iter().any(|n| matches!(n, Note::Done { .. })));
    assert_eq!(c.building().all().count(), 0);
}

/// Riding and loading on the made-up land, with the real horse.
#[test]
fn rides_a_horse() {
    let mut c = land();
    c.update(FRAME);
    let (me, id) = (c.me().pos, c.content().find_transport("riding_horse").unwrap());
    let (x, z) = (me.x + 1500, me.z);
    let y = [-700, 0, 700].map(|a| [-700, 0, 700].map(|b| c.land().height(x + a, z + b)));
    let pos = Pos::new(x, y.into_iter().flatten().max().unwrap(), z);
    let place = PlayerCommand::Place { kind: BuildKind::Vehicle { id }, pos, turn: QuarterTurn::new(1) };
    assert!(!c.can(&place).unwrap().is_empty());
    c.send(place.clone());
    c.update(FRAME);
    assert_eq!(c.can(&place), Err(Refusal::Blocked {}));
    let horse = c.vehicles()[0].entity;
    let item = c.content().find_item("plank").unwrap();
    let (put, mount) = (PlayerCommand::Put { entity: horse, item, amount: 5 }, PlayerCommand::Mount { entity: horse });
    assert_eq!(c.can(&PlayerCommand::Dismount {}), Err(Refusal::NotPossibleHere {}));
    for command in [put, mount.clone()] {
        assert_eq!(c.can(&command), Ok(vec![]));
        c.send(command);
        c.update(FRAME);
    }
    assert_eq!((c.me().riding, c.can(&mount)), (Some(horse), Err(Refusal::Busy {})));
    let from = c.me().pos;
    for _ in 0..300 {
        c.send(PlayerCommand::Move {
            right: Axis::new(0),
            forward: Axis::new(127),
            turn: 0,
            jump: false,
            sprint: true,
        });
        c.update(FRAME);
        assert_eq!((c.vehicles()[0].pos, c.vehicles()[0].feet), (c.me().pos, c.me().feet));
    }
    assert!(c.me().pos.within(from, 100_000) && !c.me().pos.within(from, 20_000), "{:?}", c.me().pos);
    c.send(PlayerCommand::Move { right: Axis::new(0), forward: Axis::new(0), turn: 0, jump: false, sprint: false });
    for _ in 0..180 {
        c.update(FRAME);
    }
    c.send(PlayerCommand::Dismount {});
    c.update(FRAME);
    assert_eq!((c.me().riding, c.vehicles()[0].rider), (None, None));
    assert_eq!(c.vehicles()[0].luggage, Some(vec![ff_api::Stack { item, amount: 5 }]));
    assert!(c.can(&PlayerCommand::Remove { entity: horse }).is_ok());
    c.send(PlayerCommand::Remove { entity: horse });
    c.update(FRAME);
    assert!(c.vehicles().is_empty());
    assert!(!c.notes().iter().any(|n| matches!(n, Note::Refused { .. })));
}

#[test]
fn an_apprentice_goes_its_round_beside_its_stand() {
    let mut c = land();
    let id = c.content().find_structure("apprentice_stand").unwrap();
    let me = c.me().pos;
    let (x, z) = (me.x, me.z + 6000);
    let pos = Pos::new(x, c.land().height(x, z), z);
    c.send(PlayerCommand::Place { kind: BuildKind::Structure { id }, pos, turn: QuarterTurn::default() });
    let (mut walked, mut acts) = (0.0, std::collections::BTreeSet::new());
    let mut last: Option<[f64; 3]> = None;
    for _ in 0..60 * 32 {
        c.update(FRAME);
        let Some(a) = c.apprentices_drawn().next() else { continue };
        if let Some(l) = last {
            let step = (a.feet[0] - l[0]).hypot(a.feet[2] - l[2]);
            assert!(step < 100.0, "it jumps {step} mm in one picture");
            walked += step;
        }
        (last, _) = (Some(a.feet), acts.insert(a.doing));
    }
    assert!(walked > 15_000.0 && acts.len() >= 3, "{walked} mm, {acts:?}");
}

/// The films are made without a server, and one of them goes down the mine.
#[test]
fn rides_the_cage_without_a_server() {
    let mut c = land();
    let shaft = c.land().mines()[0].shaft_at(0);
    for _ in 0..600 {
        let at = c.me().pos;
        let (east, north) = (f64::from(shaft.x + 2000 - at.x), f64::from(shaft.z - at.z));
        if east.hypot(north) < 1000.0 {
            break;
        }
        let turn = (east.atan2(north) / std::f64::consts::TAU * 65536.0) as i32 as u16;
        walk(&mut c, 127, turn, 1);
    }
    walk(&mut c, 0, 0, 30);
    c.send(PlayerCommand::Exit {});
    walk(&mut c, 0, 0, 30);
    assert_eq!(c.me().pos.y, c.land().mines()[0].floor_of(1), "{:?}", c.me().pos);
}
