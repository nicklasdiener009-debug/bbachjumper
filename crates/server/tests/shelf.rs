//! Two players of a team and one of another on a server: what one puts on the team's shelf of blueprints the mate
//! has, the other team never does, and it is still there after loading.
mod common;
use common::*;
use ff_api::{PlayerCommand as P, Refusal};
use ff_world::World;

#[test]
fn a_mate_gets_what_is_shared_and_others_do_not() {
    let mut s = Stage::with("shelf", REAL, easy_content());
    let (a, b, c) = (s.join("Ada", 0), s.join("Bo", 0), s.join("Cy", 1));
    let text = "factory fighter blueprint 1\nmachine hearth 0 0 0 0 -\n".to_owned();
    let share = |name: &str, text: &str| P::ShareBlueprint { name: name.into(), text: text.into() };
    s.act(a, share("Smelting", &text));
    s.until(10, "the mate has it", |s| s.players[b].client.team_blueprints().get("Smelting") == Some(&text));
    assert!(s.players[c].client.team_blueprints().is_empty());
    assert_eq!(s.attempt(c, P::DropBlueprint { name: "Smelting".into() }), Err(Refusal::NoSuchThing {}));
    assert_eq!(s.attempt(a, share("", &text)), Err(Refusal::Invalid {}));
    assert_eq!(s.attempt(a, share("Long", &"x".repeat(7000))), Err(Refusal::Invalid {}));
    for n in 1..ff_api::MOST_TEAM_BLUEPRINTS {
        s.act(a, share(&format!("{n}"), &text));
    }
    assert_eq!(s.attempt(a, share("One more", &text)), Err(Refusal::NoRoom {}));
    // Over the one of the same name there is always room.
    s.act(b, share("Smelting", &text));
    let world = &s.server().game().world;
    let later = World::from_sections(world.content().clone(), world.map().clone(), &world.sections()).unwrap();
    assert!(later.team_blueprints(ff_api::TeamId(0)).eq(world.team_blueprints(ff_api::TeamId(0))));
    // Anybody of the team may take it down, and the others see it go.
    s.act(b, P::DropBlueprint { name: "Smelting".into() });
    s.until(10, "it is gone for both", |s| {
        [a, b].iter().all(|&p| !s.players[p].client.team_blueprints().contains_key("Smelting"))
    });
}
