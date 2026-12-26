//! Over a real server: another team hears a loud machine, and muffling is predicted and mirrored.

#[path = "common/clocked.rs"]
mod clocked;
mod common;

use common::*;
use ff_api::PlayerCommand;

#[test]
fn a_neighbour_hears_and_muffling_reaches_every_copy() {
    let mut content = easy_content();
    let clamp = content.find_machine("charcoal_clamp").unwrap();
    content.machines[usize::from(clamp.0)].loudness = 1500;
    content.balance.insert("noise_every_seconds".into(), 1);
    let mut s = Stage::with("noise", FAST, content);
    let (ada, eve) = (s.join("Ada", 0), s.join("Eve", 1));
    let at = s.players[ada].client.me().pos;
    s.conjure(ada, &["wet_brick", "timber_beam"]);
    let place = s.players[ada].placing("charcoal_clamp", at.x + 6000, at.z);
    s.act(ada, place);
    let standing = |s: &Stage| {
        let mine = |e: &ff_api::EntityId| s.players[ada].client.machine(*e).is_some();
        s.players[ada].client.building().all().map(|b| b.0).find(mine)
    };
    s.until(10, "the clamp", |s| standing(s).is_some());
    let entity = standing(&s).unwrap();
    let muffle = |on| PlayerCommand::Muffle { machine: entity, on };
    assert!(s.players[ada].client.can(&muffle(false)).is_err(), "nothing to take off");
    let recipe = s.players[ada].client.content().find_recipe("clamp_charcoal");
    s.act(ada, PlayerCommand::SetRecipe { entity, recipe });
    s.conjure(ada, &["oak_log", "clay"]);
    for (item, amount) in [("oak_log", 30), ("clay", 4)] {
        let put = s.players[ada].put(entity, item, amount);
        s.act(ada, put);
    }
    s.until(10, "Eve hearing it", |s| !s.players[eve].client.noises().is_empty());
    assert!(s.players[ada].client.noises().is_empty(), "nobody hears their own");
    let loud = s.players[eve].client.noises()[0];

    for _ in 0..4 {
        s.conjure(ada, &["wool_cloth", "axle_grease"]);
    }
    s.players[ada].client.can(&muffle(true)).unwrap();
    s.act(ada, muffle(true));
    s.until(10, "the wool", |s| s.players[ada].client.muffling(entity).is_some_and(|m| m.0));
    s.until(10, "a fainter noise", |s| {
        s.players[eve].client.noises().first().is_none_or(|n| n.strength < loud.strength)
    });
    assert!(s.players[ada].client.can(&muffle(true)).is_err(), "it is wrapped already");
    s.run(120);
    s.assert_mirrors(ada, 1);
}
