//! What a team does is ticked off in its lessons, and stays so.

mod common;

use common::*;
use ff_api::*;
use ff_world::World;

fn done(w: &World, g: &Game, unlock: &str) -> Vec<bool> {
    let u = g.unlock(unlock);
    let tasks = w.content().unlock(u).unwrap().tasks.len() as u8;
    (0..tasks).map(|t| w.progress().task_is_done(TeamId(0), u, t)).collect()
}

#[test]
fn a_team_learns_what_it_does() {
    let mut g = Game::new(easy_content(true));
    g.run(120);
    assert_eq!(done(&g.w, &g, "first_camp"), [false, false]);

    // Things in the bags of two count together, and so does what their hands make.
    let bob = g.join("Bob", 0);
    g.conjure(&["oak_log", "stone_axe", "plank", "peg"]);
    let recipe = g.recipe("~stone_pick");
    g.try_as(bob, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
    g.run(90);
    assert_eq!(done(&g.w, &g, "first_camp"), [true, false], "no bars yet");
    let recipe = g.recipe("~iron_bar");
    g.try_as(bob, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
    g.run(90);
    assert_eq!(done(&g.w, &g, "first_camp"), [true, true]);

    // A mill with barley, joined to a bench by a shaft, and five runs.
    g.conjure(&["barley", "plank", "peg", "iron_bar", "nail", "iron_strap", "timber_beam", "rope"]);
    let at = g.pos();
    let bench = g.place("shaping_bench", at.x, at.z + 7000, 0);
    let mill = g.place("horse_mill", at.x + 12_000, at.z + 7000, 0);
    let second = g.place("shaping_bench", at.x - 10_000, at.z + 7000, 0);
    g.run(90);
    assert_eq!(done(&g.w, &g, "first_tools"), [false; 3]);
    let shaft = g.connect("shaft_1", port(mill, 1), port(bench, 3));
    let item = g.item("barley");
    g.walk(at.x + 8000, at.z);
    g.act(PlayerCommand::Put { entity: mill, item, amount: 20 });
    g.run(90);
    assert_eq!(done(&g.w, &g, "first_tools"), [true, true, false]);
    g.walk(at.x, at.z);
    let recipe = Some(g.recipe("plank"));
    g.act(PlayerCommand::SetRecipe { entity: bench, recipe });
    let item = g.item("oak_log");
    g.act(PlayerCommand::Put { entity: bench, item, amount: 20 });
    let look =
        |g: &Game| g.w.progress().lessons(g.w.content(), TeamId(0)).find(|l| l.unlock == g.unlock("first_tools"));
    let mut most = 0;
    for _ in 0..60 * 120 {
        g.run(1);
        let l = look(&g).unwrap();
        most = most.max(l.have.last().copied().unwrap_or(0));
        if l.done == 0b111 {
            break;
        }
    }
    assert_eq!((done(&g.w, &g, "first_tools"), most), (vec![true; 3], 5));

    // The same after loading, and when everything is gone again.
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(done(&again, &g, "first_tools"), [true; 3]);
    for entity in [shaft, second, bench, mill] {
        g.act(PlayerCommand::Remove { entity });
    }
    g.run(90);
    assert_eq!(done(&g.w, &g, "first_tools"), [true; 3]);
    g.assert_balanced();
}

/// Force goes on through a machine, goods don't.
#[test]
fn a_shaft_leads_on_through_a_machine() {
    let mut g = Game::new(easy_content(true));
    g.conjure(&[
        "limestone",
        "oak_log",
        "plank",
        "peg",
        "iron_bar",
        "nail",
        "iron_strap",
        "timber_beam",
        "rope",
        "plank",
    ]);
    let at = g.pos();
    let mill = g.place("wood_engine", at.x + 12_000, at.z + 8000, 0);
    let press = g.place("joiner_bench", at.x, at.z + 8000, 0);
    let bench = g.place("shaping_bench", at.x - 12_000, at.z + 8000, 0);
    let ports = |g: &Game, e: EntityId| {
        let m = g.w.content().machine(machine_of(&g.w, e).unwrap()).unwrap();
        let side = |x: i32| m.ports.iter().position(|p| p.kind == ff_content::PortKind::Shaft && p.pos.x.signum() == x);
        (side(-1).unwrap() as u8, side(1).unwrap() as u8)
    };
    let (west, east) = ports(&g, press);
    g.run(90);
    assert_eq!(done(&g.w, &g, "first_tools"), [false; 3], "a cold engine turns nothing");
    g.connect("shaft_1", port(mill, 1), port(press, east));
    let item = g.item("oak_log");
    g.walk(at.x + 8000, at.z);
    g.act(PlayerCommand::Put { entity: mill, item, amount: 20 });
    g.run(90);
    assert_eq!(done(&g.w, &g, "first_tools"), [true, false, false]);
    let shown = g.w.lessons(TeamId(0)).find(|l| l.unlock == g.unlock("first_tools")).unwrap();
    assert_eq!(shown.have, [1, 0, 0], "a bench stands, isn't joined, and has not run");
    let (_, last) = ports(&g, bench);
    g.connect("shaft_1", port(press, west), port(bench, last));
    g.run(90);
    assert_eq!(done(&g.w, &g, "first_tools"), [true, true, false]);
}
