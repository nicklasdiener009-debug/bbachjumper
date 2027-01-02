//! One press by hand makes one piece, also of a recipe that gives several.

mod common;

use common::*;
use ff_api::*;
use ff_content::{ItemId, RecipeId};

/// A recipe by hand from one thing that gives several of another: its number, both, and the two amounts.
fn batch(g: &Game) -> (RecipeId, ItemId, u32, ItemId, u32) {
    let c = g.w.content();
    let found = c.recipes.iter().enumerate().find_map(|(k, r)| {
        let easy = r.by_hand && !r.id.starts_with('~') && r.ticks > 0;
        match (&r.inputs[..], &r.outputs[..]) {
            (&[(from, need)], &[(to, n)]) if easy && n > 2 => Some((RecipeId(k as u16), from, need, to, n)),
            _ => None,
        }
    });
    found.expect("a recipe by hand that gives several")
}

#[test]
fn a_press_makes_one_and_the_rest_of_the_run_is_owed_to_who_paid() {
    let mut g = Game::new(easy_content(true));
    let (ada, bob) = (g.me, g.join("Bob", 0));
    let (recipe, from, need, to, n) = batch(&g);
    let name = |g: &Game, i| g.w.content().item(i).unwrap().id.clone();
    let (from, to) = (name(&g, from), name(&g, to));
    g.conjure(&[&from]);
    let (had, made) = (g.has(&from), g.has(&to));
    let press = |times| PlayerCommand::CraftPieces { recipe, times };
    g.act(press(1));
    g.run(2000);
    assert_eq!((g.has(&from), g.has(&to)), (had - need, made + 1));
    assert_eq!(g.w.players().owed(ada).collect::<Vec<_>>(), [(recipe, n as u16 - 1)]);
    g.assert_balanced();
    // Bob is owed nothing: a press costs him a run of his own.
    g.me = bob;
    assert_eq!(g.has(&to), 0);
    g.act(press(1));
    g.run(2000);
    assert_eq!((g.has(&from), g.has(&to)), (0, 0));
    // What is owed is there after loading, and comes with no goods and no waiting.
    g.me = ada;
    let saved = g.w.sections();
    g.w = loaded(&g.w, &saved).unwrap();
    assert_eq!(g.w.sections(), saved);
    g.act(press(1));
    g.run(1);
    assert_eq!((g.has(&from), g.has(&to)), (had - need, made + 2));
    // Held down: all that is left of the run, and one more run is begun by the press after it.
    for _ in 0..n - 2 {
        g.act(press(1));
    }
    g.run(20);
    assert_eq!((g.has(&from), g.has(&to)), (had - need, made + n));
    g.act(press(1));
    g.run(2000);
    assert_eq!((g.has(&from), g.has(&to)), (had - 2 * need, made + n + 1));
    // A whole run is still a whole run, and leaves what is owed alone.
    g.act(PlayerCommand::CraftByHand { recipe, times: 1 });
    g.run(2000);
    assert_eq!((g.has(&from), g.has(&to)), (had - 3 * need, made + 2 * n + 1));
    g.assert_balanced();
}
