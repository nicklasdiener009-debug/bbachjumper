//! Two players of a team on a real server who help each other: with a heavy machine and at a wound, with the keys that
//! a player presses.

#[path = "common/clocked.rs"]
mod clocked;
mod common;

use common::*;
use ff_api::*;
use ff_client_core::{key, Fingers, Use};

/// A look of `who` from the eyes at a place, with the use key pressed or not.
fn look_at(s: &mut Stage, who: usize, at: [f64; 3], press: bool) -> Use {
    let feet = s.players[who].client.me().feet;
    let eye = [feet[0], feet[1] + 1600.0, feet[2]];
    let way = [0, 1, 2].map(|i| at[i] - eye[i]);
    let keys = if press { key::USE } else { 0 };
    let fingers = Fingers { held: keys, pressed: keys, raise: 0 };
    s.players[who].client.handle(eye, way, Some(fingers), 1.0).0.use_would
}

/// Holds the key at the outline until it stands, and says how many heaves that took and what the hint was at last.
fn heave(s: &mut Stage, who: &[usize], bench: EntityId) -> (usize, Use) {
    let mut hint = Use::Nothing;
    for n in 0..60 {
        let Some(o) = s.players[who[0]].client.outlines().get(&bench).cloned() else { return (n, hint) };
        let me = who[n % who.len()];
        let at = [f64::from(o.pos.x), f64::from(o.pos.y) + 1500.0, f64::from(o.pos.z)];
        hint = look_at(s, me, at, true);
        s.run(30);
    }
    panic!("it never stands");
}

fn feet(s: &Stage, who: usize) -> [f64; 3] {
    s.players[who].client.me().feet
}

/// The way from one to the other, and how far that is.
fn toward(s: &Stage, who: usize, to: usize) -> (u16, f64) {
    let (me, other) = (feet(s, who), feet(s, to));
    let (east, north) = (other[0] - me[0], other[2] - me[2]);
    ((east.atan2(north) / std::f64::consts::TAU * 65_536.0).round() as i32 as u16, east.hypot(north))
}

fn walk_up(s: &mut Stage, who: usize, to: usize, near: f64) {
    for _ in 0..180 * 60 {
        let (turn, far) = toward(s, who, to);
        if far < near {
            s.players[who].client.send(walk(0, 0));
            return;
        }
        let (right, forward, sprint) = (Axis::new(0), Axis::new(127), far > 5000.0);
        s.players[who].client.send(PlayerCommand::Move { right, forward, turn, jump: false, sprint });
        s.frame();
    }
    panic!("never got there");
}

#[test]
fn a_heavy_machine_goes_up_faster_with_two() {
    let mut content = easy_content();
    content.balance.insert("raise_by_hand".into(), 1);
    // Only the largest are heavy; here a bench counts as one.
    content.balance.insert("raise_heavy_m3".into(), 0);
    let mut took = vec![];
    for together in [false, true] {
        let mut s = Stage::with(&format!("mates_raise_{together}"), REAL, content.clone()).on_the_clock();
        let ada = s.join("Ada", 0);
        let who = if together { vec![ada, s.join("Bob", 0)] } else { vec![ada] };
        let at = s.players[ada].client.me().pos;
        let place = s.players[ada].placing("joiner_bench", at.x + 8000, at.z);
        s.act(ada, place);
        s.until(10, "the outline", |s| who.iter().all(|p| s.players[*p].client.outlines().len() == 1));
        let bench = *s.players[ada].client.outlines().keys().next().unwrap();
        let machine = s.content.find_machine("joiner_bench").unwrap();
        for (item, _) in s.content.machine(machine).unwrap().build_cost.clone() {
            let id = s.content.item(item).unwrap().id.clone();
            s.conjure(ada, &[&id]);
            s.act(ada, PlayerCommand::Raise { outline: bench });
        }
        s.run(60);
        let (n, hint) = heave(&mut s, &who, bench);
        assert_eq!(hint, if together { Use::HeaveTogether } else { Use::Heave });
        s.until(10, "the bench", |s| who.iter().all(|p| s.players[*p].client.machine(bench).is_some()));
        took.push(n);
    }
    assert_eq!(took, [12, 3]);
}

#[test]
fn a_mate_treats_a_wound_with_the_use_key() {
    let mut content = easy_content();
    content.balance.insert("fight_wounds_at_home".into(), 1);
    // Rest alone heals nothing here.
    content.balance.insert("fight_heal_after_s".into(), 100_000);
    let mut s = Stage::with("mates_treat", REAL, content).on_the_clock();
    let (ada, bob, eve) = (s.join("Ada", 0), s.join("Bob", 0), s.join("Eve", 1));
    let id = |s: &Stage, who: usize| s.players[who].client.player().unwrap();
    let chest = |s: &Stage, who: usize| {
        let f = s.players[who].client.me().feet;
        [f[0], f[1] + 1200.0, f[2]]
    };
    let hurt = |s: &Stage| s.server().game().world.fights().hurt(id(s, bob)).cloned();

    // Ada leaves the place where both began, or she would be struck. Eve walks up to Bob and strikes until there is a wound.
    let aside = feet(&s, ada)[0] as i32 - 6000;
    go(&mut s, ada, aside);
    walk_up(&mut s, eve, bob, 1500.0);
    s.act(eve, PlayerCommand::Draw {});
    for n in 0..60 * 60 {
        if hurt(&s).is_some() {
            break;
        }
        let (turn, far) = toward(&s, eve, bob);
        let forward = Axis::new(if far > 1200.0 { 90 } else { 0 });
        let buttons = u8::from(n % 120 < 20);
        let (right, reach) = (Axis::new(0), 0);
        s.players[eve].client.send(PlayerCommand::Fight {
            seen: 0,
            yaw: -60_000,
            pitch: 40_000,
            turn,
            reach,
            buttons,
            right,
            forward,
        });
        s.frame();
    }
    let before = hurt(&s).expect("a wound");
    s.run(120);
    s.attempt(eve, PlayerCommand::Sheathe {}).unwrap();

    // Without a bandage there is nothing to do for Ada.
    walk_up(&mut s, ada, bob, 1800.0);
    s.run(120);
    let at = chest(&s, bob);
    assert_ne!(look_at(&mut s, ada, at, false), Use::Bandage);
    s.conjure(ada, &["herbal_salve"]);
    let had = s.players[ada].has("herbal_salve");
    assert_eq!(look_at(&mut s, ada, at, false), Use::Bandage);
    assert_eq!(look_at(&mut s, ada, at, true), Use::Bandage);
    s.until(5, "Ada at work", |s| s.players[ada].client.nursing().is_some_and(|n| n.0 == id(s, bob)));
    assert_eq!(look_at(&mut s, ada, at, true), Use::Nothing, "both hands are at the wound");
    s.until(10, "the salve", |s| s.players[ada].has("herbal_salve") == had - 1);
    assert!(s.players[ada].client.nursing().is_none());
    let sum = |h: &ff_world::Hurt| h.life + h.parts.iter().sum::<i64>();
    assert!(hurt(&s).is_none_or(|h| sum(&h) > sum(&before)));
}
