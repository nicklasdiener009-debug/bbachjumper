//! Working factories are heard far off: what that is, what muffling does, and what the noise draws.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_content::Content;

/// So loud that the clamp is heard past the other team's start, 256 m away.
const LOUD: u32 = 1500;

/// The charcoal clamp is very loud and works in a moment, so that nothing needs a shaft.
fn content(more: &[(&str, i64)]) -> Content {
    let mut c = easy_content(true);
    let clamp = c.find_machine("charcoal_clamp").unwrap();
    c.machines[usize::from(clamp.0)].loudness = LOUD;
    c.machines[usize::from(clamp.0)].power_w = 0;
    let recipe = c.find_recipe("clamp_charcoal").unwrap();
    c.recipes[usize::from(recipe.0)].ticks = 200;
    for (id, value) in [("noise_every_seconds", 1)].iter().chain(more) {
        assert!(c.balance.insert((*id).into(), *value).is_some(), "{id} is not in the balance files");
    }
    c
}

fn seconds(g: &mut Game, n: u64) {
    g.run((n * STEPS_PER_SECOND) as u32);
}

/// A clamp 6 m east with goods for two runs, at work.
fn clamp(g: &mut Game) -> EntityId {
    let at = g.pos();
    g.conjure(&["wet_brick", "timber_beam"]);
    let entity = g.place("charcoal_clamp", at.x + 6000, at.z, 0);
    let recipe = g.recipe("clamp_charcoal");
    g.act(PlayerCommand::SetRecipe { entity, recipe: Some(recipe) });
    g.conjure(&["oak_log", "clay"]);
    for (item, amount) in [("oak_log", 60), ("clay", 8)] {
        let item = g.item(item);
        g.act(PlayerCommand::Put { entity, item, amount });
    }
    entity
}

fn heard(g: &mut Game) -> Vec<(TeamId, u8, u16)> {
    let events = g.w.take_events_with_audience();
    let heard = events.into_iter().filter_map(|(audience, event)| match (audience, event) {
        (Audience::Team { team }, Event::Heard { level, metres }) => Some((team, level, metres)),
        _ => None,
    });
    heard.collect()
}

fn site(g: &Game, entity: EntityId) -> SiteId {
    g.w.building().get(entity).unwrap().site
}

fn again(g: &mut Game) {
    g.w = loaded(&g.w, &g.w.sections()).unwrap();
}

fn section(g: &Game) -> Option<ff_base::Section> {
    g.w.sections().into_iter().find(|s| s.id == 62)
}

#[test]
fn only_a_machine_at_work_is_heard_and_the_team_is_told_once() {
    let mut g = Game::new(content(&[]));
    let at = g.pos();
    g.conjure(&["wet_brick", "timber_beam"]);
    let idle = g.place("charcoal_clamp", at.x + 6000, at.z, 0);
    seconds(&mut g, 3);
    assert_eq!(g.w.noise(site(&g, idle)), None);
    assert!(section(&g).is_none(), "a silent world says nothing of noise");
    g.act(PlayerCommand::Remove { entity: idle });

    let entity = clamp(&mut g);
    heard(&mut g);
    seconds(&mut g, 3);
    let noisy = g.w.noise(site(&g, entity)).unwrap();
    assert_eq!(noisy.sum, LOUD * 100);
    let metres = g.w.content().heard_metres(noisy.sum.into());
    assert_eq!(metres, 542, "14 m times the root of the loudness");
    assert_eq!(heard(&mut g), [(TeamId(0), 1, 542)]);
    again(&mut g);
    // It runs out of goods, falls silent, and starts anew: nobody is told the same twice.
    seconds(&mut g, 30);
    assert_eq!(g.w.noise(site(&g, entity)).unwrap().sum, 0);
    g.conjure(&["oak_log", "clay"]);
    for (item, amount) in [("oak_log", 30), ("clay", 4)] {
        let item = g.item(item);
        g.act(PlayerCommand::Put { entity, item, amount });
    }
    seconds(&mut g, 3);
    assert_eq!(g.w.noise(site(&g, entity)).unwrap().sum, LOUD * 100);
    assert_eq!(heard(&mut g), []);
    g.assert_balanced();
}

#[test]
fn wool_and_grease_make_a_machine_quieter_and_slower() {
    let mut g = Game::new(content(&[]));
    let eve = g.join("Eve", 1);
    let entity = clamp(&mut g);
    g.conjure(&["plank", "peg"]);
    let chest = g.place("chest", g.pos().x - 6000, g.pos().z, 0);
    let muffle = |machine, on| PlayerCommand::Muffle { machine, on };
    assert_eq!(g.attempt(muffle(entity, true)), Err(Refusal::NotEnoughItems {}));
    assert_eq!(g.attempt(muffle(chest, true)), Err(Refusal::NotPossibleHere {}));
    assert_eq!(g.attempt(muffle(entity, false)), Err(Refusal::Invalid {}));
    assert_eq!(g.try_as(eve, muffle(entity, true)), Err(Refusal::NotYours {}));
    g.conjure(&["wool_cloth", "axle_grease"]);
    g.conjure(&["wool_cloth"]);
    let (wool, grease) = (g.has("wool_cloth"), g.has("axle_grease"));
    g.act(muffle(entity, true));
    // One cloth for 10 of loudness, one grease for 20.
    assert_eq!((wool - g.has("wool_cloth"), grease - g.has("axle_grease")), (150, 75));
    assert_eq!(g.attempt(muffle(entity, true)), Err(Refusal::Invalid {}));
    g.assert_balanced();
    seconds(&mut g, 3);
    assert_eq!(g.w.noise(site(&g, entity)).unwrap().sum, LOUD * 25);
    again(&mut g);
    assert!(g.w.factory().view(g.w.content(), entity).unwrap().muffled);
    // An arranged chest is saved in the list before that of the muffled machines.
    let order = vec![g.item("plank")];
    g.act(PlayerCommand::Arrange { entity: Some(chest), order: order.clone() });
    again(&mut g);
    assert!(g.w.factory().view(g.w.content(), entity).unwrap().muffled);
    assert_eq!(g.w.factory().order(chest), order);
    g.assert_balanced();
    g.act(muffle(entity, false));
    assert_eq!((g.has("wool_cloth"), g.has("axle_grease")), (wool, grease));
    g.assert_balanced();
    // Taken down while muffled, all comes back.
    g.act(muffle(entity, true));
    g.act(PlayerCommand::Remove { entity });
    assert_eq!((g.has("wool_cloth"), g.has("axle_grease")), (wool, grease));
    g.assert_balanced();
}

#[test]
fn a_muffled_machine_works_at_four_fifths() {
    let run = |muffled: bool| {
        let mut g = Game::new(content(&[]));
        g.conjure(&["wool_cloth", "axle_grease"]);
        g.conjure(&["wool_cloth"]);
        let entity = clamp(&mut g);
        if muffled {
            g.act(PlayerCommand::Muffle { machine: entity, on: true });
        }
        // A run takes 200 ticks.
        seconds(&mut g, 4);
        g.w.factory().view(g.w.content(), entity).unwrap().progress.unwrap()
    };
    let (loud, quiet) = (run(false), run(true));
    assert!((i32::from(quiet) - i32::from(loud) * 4 / 5).abs() <= 8, "{loud} {quiet}");
}

#[test]
fn others_hear_from_which_way_and_how_strongly_and_nothing_else() {
    let mut c = content(&[]);
    let recipe = c.find_recipe("clamp_charcoal").unwrap();
    // It is still at work when she has walked there.
    c.recipes[usize::from(recipe.0)].ticks = 20_000;
    let mut g = Game::new(c);
    let ada = g.me;
    let bea = g.join("Bea", 0);
    let eve = g.join("Eve", 1);
    let entity = clamp(&mut g);
    assert_eq!(g.w.noises_heard(eve), []);
    seconds(&mut g, 3);
    // Eve's start is 256 m east of Ada's, and the clamp stands 6 m east of Ada: it is west of Eve, well within half of
    // the 542 m it is heard.
    assert_eq!(g.w.noises_heard(eve), [(6, 2)]);
    // Nobody hears their own factory.
    assert_eq!(g.w.noises_heard(ada), []);
    assert_eq!(g.w.noises_heard(bea), []);
    g.me = eve;
    let at = g.w.noise(site(&g, entity)).unwrap().at;
    // Round the dip between the two.
    g.walk(at.x + 30_000, at.z + 40_000);
    g.walk(at.x, at.z - 30_000);
    assert_eq!(g.w.noises_heard(eve), [(0, 3)], "north of her, and loud");
    g.assert_balanced();
}

#[test]
fn a_quiet_factory_is_not_heard_at_the_other_start() {
    let mut g = Game::new(content(&[]));
    let eve = g.join("Eve", 1);
    g.conjure(&["wool_cloth", "axle_grease"]);
    g.conjure(&["wool_cloth"]);
    let entity = clamp(&mut g);
    g.act(PlayerCommand::Muffle { machine: entity, on: true });
    seconds(&mut g, 3);
    // 14 m times the root of 375 is 271 m.
    assert_eq!(g.w.noises_heard(eve), [(6, 1)]);
    let mut c = content(&[]);
    c.balance.insert("noise_most_metres".into(), 200);
    let mut g = Game::new(c);
    let eve = g.join("Eve", 1);
    clamp(&mut g);
    seconds(&mut g, 3);
    assert_eq!(g.w.noises_heard(eve), []);
}

fn strays(g: &Game) -> Vec<Pos> {
    g.w.guards().filter(|(id, ..)| (STRAYS..BASE_GUARDS).contains(&id.0)).map(|(_, pos, _)| pos).collect()
}

/// A night that has always been there, with one stray at most where all is quiet. A run of the clamp takes long.
fn night() -> Content {
    let mut c = content(&[
        ("stray_dark_permille", 0),
        ("stray_first_played_minutes", 0),
        ("stray_every_seconds", 1),
        ("stray_most_per_player", 1),
        ("stray_strike_every_steps", 100_000),
    ]);
    let recipe = c.find_recipe("clamp_charcoal").unwrap();
    c.recipes[usize::from(recipe.0)].ticks = 20_000;
    c
}

#[test]
fn a_loud_factory_draws_more_strays_at_night() {
    let most = |loud: bool| {
        let mut g = Game::new(night());
        if loud {
            clamp(&mut g);
        }
        let mut most = 0;
        for _ in 0..40 {
            seconds(&mut g, 1);
            most = most.max(strays(&g).len());
        }
        most
    };
    assert_eq!(most(false), 1);
    let loud = most(true);
    assert!((2..=3).contains(&loud), "{loud}");
}

#[test]
fn what_is_heard_lives_through_saves_and_forged_ones_are_refused() {
    let mut g = Game::new(night());
    clamp(&mut g);
    seconds(&mut g, 5);
    let mut other = loaded(&g.w, &g.w.sections()).unwrap();
    for _ in 0..20 * STEPS_PER_SECOND {
        g.w.advance();
        other.advance();
    }
    assert!(g.w.sections() == other.sections(), "a world that was read goes on like the one that was written");
    let good = section(&g).expect("noise is saved");
    for bytes in [vec![0], vec![1, 200, 1, 1, 0, 0, 0, 0], good.bytes[..good.bytes.len() - 1].to_vec()] {
        let mut forged = g.w.sections();
        forged.iter_mut().find(|s| s.id == 62).unwrap().bytes = bytes.clone();
        assert!(loaded(&g.w, &forged).is_err(), "{bytes:?}");
    }
}
