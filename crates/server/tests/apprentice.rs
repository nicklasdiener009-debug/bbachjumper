//! A clockwork apprentice with two teams on a server: its teacher shows it a round with the keys, it walks the round
//! by itself, and the other team sees it work and learns nothing else.

#[path = "common/clocked.rs"]
mod clocked;
mod common;

use common::*;
use ff_api::{ApprenticeDoes, ApprenticeSign, EntityId, Event, PlayerCommand, Refusal, TeamId};
use ff_base::Pos;
use ff_client_core::{key, Client, Felt, Fingers, Note};

fn walk_to(s: &mut Stage, who: usize, to: Pos) {
    let toward = |far: i32| if far.abs() < 400 { 0 } else { 127 * far.signum() as i8 };
    for _ in 0..60 * 60 {
        let at = s.players[who].client.me().pos;
        let step = [toward(to.x - at.x), toward(to.z - at.z)];
        s.players[who].client.send(walk(step[0], step[1]));
        s.run(3);
        if step == [0, 0] {
            return;
        }
    }
    panic!("never got to {to:?}");
}

/// The player, with empty hands, looks at the stand in the north and presses a key.
fn press(s: &mut Stage, who: usize, pressed: u32) -> Vec<Felt> {
    let client = &mut s.players[who].client;
    let at = client.me().feet;
    let fingers = Fingers { held: pressed, pressed, raise: 0 };
    let felt = client.handle([at[0], at[1] + 1700.0, at[2]], [0.0, -400.0, 2000.0], Some(fingers), 0.0).1;
    s.run(30);
    felt
}

fn learned(s: &Stage, who: usize) -> bool {
    let sign = |n: &Note| matches!(n, Note::Event(Event::Apprentice { sign: ApprenticeSign::Learned { .. }, .. }));
    s.players[who].notes.iter().any(sign)
}

#[test]
fn it_is_taught_with_the_keys_and_seen_by_the_other_team() {
    let mut s = Stage::with("apprentice", REAL, easy_content()).on_the_clock();
    let (ada, eve) = (s.join("Ada", 0), s.join("Eve", 1));
    let at = s.players[ada].client.me().pos;
    let mut build = |id: &str, x: i32, z: i32| {
        s.conjure(
            ada,
            &["timber_frame", "steel_bar", "gear_pair", "bronze_bearing", "plank", "nail", "iron_strap", "peg"],
        );
        let place = s.players[ada].placing(id, x, z);
        s.build(ada, place)
    };
    let stand: EntityId = build("apprentice_stand", at.x, at.z + 3000);
    let (from, to) = (build("chest", at.x + 6000, at.z + 3000), build("chest", at.x - 6000, at.z + 3000));
    walk_to(&mut s, ada, at.plus(Pos::new(6000, 0, 0)));
    let put = s.players[ada].put(from, "plank", 50);
    s.act(ada, put);
    walk_to(&mut s, ada, at);
    walk_to(&mut s, eve, at.plus(Pos::new(0, 0, -8000)));
    let seen = |s: &Stage, who: usize| s.players[who].client.apprentice(stand).copied();
    s.until(10, "its stand", |s| seen(s, ada).is_some() && seen(s, eve).is_some());

    // The use key: watch me. The key that raises winds it. The use key again: that is all.
    press(&mut s, ada, key::USE);
    let watches = ApprenticeDoes::Watches { player: s.players[ada].client.player().unwrap() };
    s.until(10, "it watches", |s| seen(s, ada).unwrap().does == watches);
    assert_eq!(seen(&s, eve).unwrap().does, ApprenticeDoes::Idle {});
    walk_to(&mut s, ada, at.plus(Pos::new(6000, 0, 0)));
    let item = s.players[ada].item("plank");
    s.act(ada, PlayerCommand::Take { entity: from, item, amount: 10 });
    walk_to(&mut s, ada, at.plus(Pos::new(-6000, 0, 0)));
    s.act(ada, PlayerCommand::Put { entity: to, item, amount: 10 });
    walk_to(&mut s, ada, at);
    press(&mut s, ada, key::USE);
    s.until(10, "it has learned", |s| learned(s, ada) && seen(s, ada).unwrap().legs > 2);
    assert!(!learned(&s, eve));
    assert_eq!(press(&mut s, ada, key::RAISE), [Felt::Ticks]);
    s.until(10, "it runs", |s| seen(s, ada).unwrap().minutes == 5);

    let drawn = |c: &Client| c.apprentices_drawn().map(|a| a.feet).next().unwrap();
    let (mut last, mut most, mut far) = (drawn(&s.players[eve].client), 0.0f64, 0.0f64);
    let start = last;
    s.until(60, "ten planks more", |s| {
        let now = drawn(&s.players[eve].client);
        most = most.max((now[0] - last[0]).hypot(now[2] - last[2]));
        far = far.max((now[0] - start[0]).abs());
        last = now;
        s.players[ada].inside(to, "plank") == 20
    });
    // It walks 1.8 m a second, so it never jumps, and Eve sees it go all the way.
    assert!(far > 5000.0, "it went only {far} mm");
    assert!(most < 250.0, "it jumped {most} mm");
    let theirs = seen(&s, eve).unwrap();
    assert_eq!((theirs.team, theirs.legs, theirs.minutes), (TeamId(0), 0, 0));

    // What the client says before asking is what the server answers.
    let ask = |s: &mut Stage, who: usize, command: PlayerCommand| {
        let said = s.players[who].client.can(&command).map(|_| ());
        assert_eq!(said, s.attempt(who, command));
        said
    };
    walk_to(&mut s, eve, at);
    assert_eq!(ask(&mut s, eve, PlayerCommand::Teach { stand, on: true }), Err(Refusal::NotYours {}));
    assert_eq!(ask(&mut s, eve, PlayerCommand::Wind { stand, spring: false }), Err(Refusal::NotYours {}));
    assert_eq!(ask(&mut s, ada, PlayerCommand::Teach { stand, on: false }), Err(Refusal::Invalid {}));
    let spring = PlayerCommand::Wind { stand, spring: true };
    assert_eq!(ask(&mut s, ada, spring.clone()), Err(Refusal::NotEnoughItems {}));
    s.conjure(ada, &["speed_spring"]);
    assert_eq!(ask(&mut s, ada, spring), Ok(()));
    s.until(10, "an hour more", |s| seen(s, ada).unwrap().minutes > 60);
    assert_eq!([ada, eve].map(|p| s.players[p].client.differences()), [0, 0]);
}
