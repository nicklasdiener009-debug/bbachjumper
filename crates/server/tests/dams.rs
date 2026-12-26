//! Two teams on one river: a Mill Dam of one takes water from a wheel of the other, who learns of it, may force
//! it open and learns nothing else. The copies of the sites stay the server's.

#[path = "common/clocked.rs"]
mod clocked;
mod common;

use common::*;
use ff_api::{BuildKind, DamSign, EntityId, Event, PlayerCommand, PortRef, QuarterTurn, Refusal, TeamId};
use ff_base::Pos;
use ff_client_core::{key, Felt, Fingers, Note};
use ff_content::PortKind;
use ff_terrain::{Land, Map, Pack, Site};

/// The middle of a river that runs east over flat land and drops 10 cm every 200 m.
const Z: i32 = 20_000;

fn walk_to(s: &mut Stage, who: usize, to: Pos) {
    let toward = |far: i32| if far.abs() < 1000 { 0 } else { 127 * far.signum() as i8 };
    for _ in 0..60 * 60 {
        let at = s.players[who].client.me().pos;
        let step = [toward(to.x - at.x), toward(to.z - at.z)];
        s.players[who].client.send(walk(step[0], step[1]));
        s.run(5);
        if step == [0, 0] {
            return;
        }
    }
    panic!("never got to {to:?}");
}

/// Puts a coupling on a shaft west of the wheel: a wheel alone turns nothing, so no network would show it.
fn couple(s: &mut Stage, who: usize, wheel: EntityId, x: i32) {
    let content = s.content.clone();
    let coupling = content.find_transport("gearbox_1").unwrap();
    let shaft = content.find_transport("shaft_1").unwrap();
    for (item, _) in
        content.transport(coupling).unwrap().build_cost.iter().chain(&content.transport(shaft).unwrap().build_cost)
    {
        let id = content.item(*item).unwrap().id.clone();
        s.conjure(who, &[&id]);
        s.conjure(who, &[&id]);
    }
    let pos = Pos::new(x - 5000, 0, Z - 4000);
    let place = PlayerCommand::Place { kind: BuildKind::Junction { id: coupling }, pos, turn: QuarterTurn::default() };
    let coupling_at = s.build(who, place);
    let port = |entity, ports: &[ff_content::Port], east: bool| {
        let side = |p: &ff_content::Port| p.kind == PortKind::Shaft && if east { p.out.x > 0 } else { p.out.x < 0 };
        PortRef { entity, port: ports.iter().position(side).unwrap() as u8 }
    };
    let from = port(wheel, &content.machine(content.find_machine("water_wheel").unwrap()).unwrap().ports, false);
    let to = port(coupling_at, &content.transport(coupling).unwrap().ports, true);
    s.act(who, PlayerCommand::PlaceLine { kind: shaft, from, to, via: vec![] });
}

/// Walks to the bank south of this place and builds there.
fn build(s: &mut Stage, who: usize, id: &str, x: i32) -> EntityId {
    walk_to(s, who, Pos::new(x, 0, Z - 9500));
    s.conjure(who, &["timber_frame", "cog_wheel", "iron_axle", "brick", "cut_stone"]);
    s.conjure(who, &["timber_frame", "cog_wheel", "iron_axle", "brick", "cut_stone"]);
    let place = s.players[who].placing(id, x, Z - 4000);
    s.build(who, place)
}

fn told(s: &Stage, who: usize) -> Vec<DamSign> {
    let dam = |n: &Note| match n {
        Note::Event(Event::Dam { sign, .. }) => Some(*sign),
        _ => None,
    };
    s.players[who].notes.iter().filter_map(dam).collect()
}

/// The player, with empty hands, looks at the dam in the north and presses a key.
fn press(s: &mut Stage, who: usize, pressed: u32) -> Vec<Felt> {
    let client = &mut s.players[who].client;
    let at = client.me().feet;
    let fingers = Fingers { held: pressed, pressed, raise: 0 };
    client.handle([at[0], at[1] + 1700.0, at[2]], [0.0, -900.0, 5500.0], Some(fingers), 0.0).1
}

#[test]
fn a_dam_of_one_team_is_felt_and_forced_by_the_other() {
    let content = easy_content();
    let mut pack = Pack::bare(Land::made_up(24, |_, _| 0));
    pack.land.set_water(|x, z| {
        let down = (x + 1_600_000).div_euclid(200_000) * 10;
        ((z - Z).abs() <= 8000 && x.abs() <= 1_500_000).then_some(300 - down)
    });
    pack.site_kinds = vec!["start".into()];
    let site = |id: &str, x| Site { id: id.into(), kind: 0, region: 0, x, z: 0, radius_m: 60 };
    pack.sites = vec![site("west", -80_000), site("east", 80_000)];
    pack.starts = vec![0, 1];
    let map = Map::new(&content, pack).unwrap();
    let mut s = Stage::on("dams", REAL, content, map).on_the_clock();
    let (ada, eve) = (s.join("Ada", 0), s.join("Eve", 1));

    let pond = build(&mut s, ada, "water_wheel", -70_000);
    let dam = build(&mut s, ada, "mill_dam", -30_000);
    let theirs = build(&mut s, eve, "water_wheel", 60_000);
    couple(&mut s, eve, theirs, 60_000);
    walk_to(&mut s, ada, Pos::new(-70_000, 0, Z - 9500));
    couple(&mut s, ada, pond, -70_000);
    s.run(120);
    let watts = |s: &Stage, who: usize, wheel| s.players[who].client.power(wheel).unwrap().supply;
    let full = watts(&s, ada, pond);
    assert_eq!(full, 40_000);
    assert_eq!(watts(&s, eve, theirs), full);

    // Ada sets it with the keys that raise and lower what is in the hand.
    walk_to(&mut s, ada, Pos::new(-30_000, 0, Z - 9500));
    s.until(10, "the dam", |s| s.players[ada].client.dams().contains_key(&dam));
    assert_eq!(press(&mut s, ada, key::RAISE), [Felt::Ticks]);
    s.until(10, "a step held", |s| s.players[ada].client.dams()[&dam].held == 5);
    assert!(matches!(press(&mut s, ada, key::LOWER)[..], [Felt::Ticks]));
    s.until(10, "open again", |s| s.players[ada].client.dams()[&dam].held == 0);
    assert!(matches!(press(&mut s, ada, key::LOWER)[..], [Felt::Refuses(_)]));
    s.act(ada, PlayerCommand::Sluice { dam, held: 75 });

    s.until(10, "less and more water", |s| watts(s, eve, theirs) < full / 2 && watts(s, ada, pond) == full * 145 / 100);
    s.until(10, "word of it", |s| told(s, eve).iter().any(|t| matches!(t, DamSign::Drier { .. })));
    // Eve sees the dam and what it does to her own wheel, and nothing of Ada's.
    s.until(10, "the dam", |s| s.players[eve].client.dams().get(&dam).is_some_and(|d| d.held == 75));
    let seen = &s.players[eve].client;
    assert_eq!(seen.dams()[&dam].team, TeamId(0));
    assert_eq!(seen.wheels().keys().copied().collect::<Vec<_>>(), [theirs]);
    assert_eq!(seen.wheels()[&theirs].by.iter().map(|t| (t.dam, t.helps)).collect::<Vec<_>>(), [(dam, false)]);
    assert!(seen.machine(pond).is_none() && seen.power(pond).is_none());

    // What the client says before asking is what the server answers.
    walk_to(&mut s, eve, Pos::new(-30_000, 0, Z - 9500));
    s.run(60);
    let ask = |s: &mut Stage, who: usize, held| {
        let command = PlayerCommand::Sluice { dam, held };
        let said = s.players[who].client.can(&command).map(|_| ());
        assert_eq!(said, s.attempt(who, command), "held {held}");
        said
    };
    assert_eq!(ask(&mut s, eve, 30), Err(Refusal::NotYours {}));
    assert_eq!(ask(&mut s, eve, 0), Ok(()));
    let by = DamSign::Forced { by: TeamId(1) };
    s.until(10, "both told", |s| [ada, eve].iter().all(|p| told(s, *p).contains(&by)));
    s.until(10, "the river back", |s| watts(s, eve, theirs) == full && watts(s, ada, pond) == full);
    s.until(10, "it held", |s| s.players[ada].client.dams()[&dam].forced_until != 0);
    walk_to(&mut s, ada, Pos::new(-30_000, 0, Z - 9500));
    assert_eq!(ask(&mut s, ada, 75), Err(Refusal::Busy {}));
    s.run(120);
    assert_eq!([ada, eve].map(|p| s.players[p].client.differences()), [0, 0]);
}
