//! A guild for each player: who may join, what takes on the craft, and what it gives.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_TICK};

const SMITHS: Guild = Guild::Smiths {};
const WEAVERS: Guild = Guild::Weavers {};
const CARTERS: Guild = Guild::Carters {};

fn join_guild(guild: Guild) -> PlayerCommand {
    PlayerCommand::ChooseGuild { guild }
}

/// Delivers until the team is in its second stage.
fn second_stage(g: &mut Game) {
    let c = g.w.content().clone();
    while c.stage(g.w.progress().team(TeamId(0)).unwrap().stage()).unwrap().order < 2 {
        let (item, n) = g.w.progress().wants(&c, TeamId(0), ff_progress::Goal::Stage).unwrap()[0];
        let id = &c.item(item).unwrap().id;
        if g.has(id) == 0 {
            g.conjure(&[id]);
        }
        g.act(PlayerCommand::GiveForStage { item, amount: n.min(g.has(id)) });
    }
}

#[test]
fn the_first_guild_is_free_and_changing_costs_its_price() {
    let mut g = Game::new(easy_content(true));
    assert_eq!(g.attempt(join_guild(SMITHS)), Err(Refusal::NotUnlocked {}), "not before the second stage");
    second_stage(&mut g);
    g.act(join_guild(SMITHS));
    assert_eq!(g.w.guild_of(g.me), Some(SMITHS));
    assert_eq!(g.attempt(join_guild(SMITHS)), Err(Refusal::Invalid {}));
    assert_eq!(g.attempt(join_guild(WEAVERS)), Err(Refusal::NotEnoughItems {}));
    g.conjure(&["steel_plate", "gear_pair", "braced_frame"]);
    let before = ["steel_plate", "gear_pair", "braced_frame"].map(|i| g.has(i));
    g.act(join_guild(WEAVERS));
    let after = ["steel_plate", "gear_pair", "braced_frame"].map(|i| g.has(i));
    assert_eq!(after, [before[0] - 100, before[1] - 50, before[2] - 40]);
    assert_eq!(g.w.guild_of(g.me), Some(WEAVERS));
    g.assert_balanced();
}

/// Two players: each machine shows whose craft it carries, and nobody else takes that away.
#[test]
fn a_machine_takes_the_craft_of_who_builds_or_tunes_it() {
    let mut content = easy_content(true);
    content.balance.insert("raise_by_hand".into(), 1);
    content.balance.insert("tools_needed".into(), 0);
    let mut g = Game::new(content);
    second_stage(&mut g);
    let bea = g.join("Bea", 0);
    g.act(join_guild(SMITHS));
    g.try_as(bea, join_guild(WEAVERS)).unwrap();
    g.conjure(&["plank", "iron_strap", "limestone", "timber_frame", "pulley", "peg"]);
    let (x, z) = (g.pos().x, g.pos().z);
    let hearth = g.place("hearth", x - 7000, z, 0);
    let shed = g.place("weaving_shed", x + 9000, z, 0);
    let craft = |g: &Game, e| g.w.factory().craft(e);
    assert_eq!((craft(&g, hearth), craft(&g, shed)), (Some(SMITHS), None), "a smith has no looms");
    let bars = g.recipe("iron_bar");
    g.try_as(bea, PlayerCommand::SetRecipe { entity: hearth, recipe: Some(bars) }).unwrap();
    assert_eq!(craft(&g, hearth), Some(SMITHS), "a weaver leaves a furnace as it is");
    g.try_as(bea, PlayerCommand::SetRecipe { entity: shed, recipe: Some(g.recipe("linen_cloth")) }).unwrap();
    assert_eq!(craft(&g, shed), Some(WEAVERS));
    // Whoever changes guild leaves the old craft behind them on what stands.
    g.conjure(&["steel_plate", "gear_pair", "braced_frame"]);
    g.act(join_guild(CARTERS));
    assert_eq!(craft(&g, hearth), Some(SMITHS));
    g.assert_balanced();

    // It is all there again after loading, and in the copy that a client keeps.
    let saved = g.w.sections();
    let back = loaded(&g.w, &saved).unwrap();
    assert!(back.sections() == saved);
    assert_eq!((back.guild_of(g.me), back.guild_of(bea)), (Some(CARTERS), Some(WEAVERS)));
    assert_eq!((back.factory().craft(hearth), back.factory().craft(shed)), (Some(SMITHS), Some(WEAVERS)));
}

#[test]
fn a_world_without_guilds_is_saved_as_before() {
    let mut g = Game::new(easy_content(true));
    g.run(5);
    assert!(g.w.sections().iter().all(|s| s.id != 16));
}

#[test]
fn carters_lay_fuller_belts_and_build_roomier_carts() {
    let mut g = Game::new(easy_content(true));
    second_stage(&mut g);
    g.conjure(&["plank", "rope", "peg", "iron_strap"]);
    let (x, z) = (g.pos().x, g.pos().z);
    let chests = |g: &mut Game, z: i32| {
        g.conjure(&["plank", "peg"]);
        [g.place("chest", x - 6000, z, 0), g.place("chest", x + 6000, z, 0)]
    };
    let belt = |g: &mut Game, [a, b]: [EntityId; 2]| g.connect("belt_1", port(b, 1), port(a, 0));
    let plain = chests(&mut g, z - 4000);
    let before = belt(&mut g, plain);
    g.act(join_guild(CARTERS));
    let carried = chests(&mut g, z + 4000);
    let after = belt(&mut g, carried);
    let travel = |g: &Game, e| g.w.factory().belt_view(e).unwrap().travel;
    // Two ends the same distance apart: goods are four fifths as long on the way.
    assert!(travel(&g, after).abs_diff(travel(&g, before) * 4 / 5) <= 2, "four fifths of {}", travel(&g, before));
    // A belt of another kind laid in the place of a plain one is a carter's belt too.
    let faster = g.line("belt_2");
    let price = g.w.content().transport(faster).unwrap().build_cost.clone();
    let names: Vec<String> = price.iter().map(|(i, _)| g.w.content().item(*i).unwrap().id.clone()).collect();
    for name in &names {
        g.conjure(&[name]);
    }
    let was = travel(&g, before);
    g.act(PlayerCommand::Replace { entity: before, kind: faster });
    let gaps = ["belt_1", "belt_2"].map(|b| g.w.content().transport(g.line(b)).unwrap().gap_ticks);
    let replaced = g.newest();
    let carters = (gaps[1] * 80 / 100).max(2);
    assert!(travel(&g, replaced).abs_diff(was * carters / gaps[0]) <= 3, "{} {was} {gaps:?}", travel(&g, replaced));
    g.conjure(&["plank", "peg", "iron_strap"]);
    let kind = BuildKind::Vehicle { id: g.line("cargo_rope") };
    let pos = Pos::new(x, g.pos().y, z + 8000);
    g.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) });
    let cart = g.w.animals().all().last().unwrap().0;
    let room = g.w.animals().get(cart).unwrap().luggage.slots();
    let plain_room = g.w.content().transport(g.line("cargo_rope")).unwrap().slots;
    assert_eq!(room, plain_room * 5 / 4);
    let saved = g.w.sections();
    let back = loaded(&g.w, &saved).unwrap();
    assert_eq!(back.animals().get(cart).unwrap().luggage.slots(), room);
    assert!(back.sections() == saved);
    g.assert_balanced();
}

#[test]
fn a_smith_makes_bars_faster_by_hand() {
    let mut g = Game::new(easy_content(true));
    second_stage(&mut g);
    let steps = |g: &mut Game| {
        g.conjure(&["iron_ore"]);
        let had = g.has("iron_bar");
        g.act(PlayerCommand::CraftByHand { recipe: g.recipe("iron_bar"), times: 1 });
        let mut steps = 0;
        while g.has("iron_bar") == had {
            g.run(1);
            steps += 1;
        }
        steps
    };
    let slow = steps(&mut g);
    g.act(join_guild(SMITHS));
    let fast = steps(&mut g);
    let ticks = g.w.content().recipe(g.recipe("iron_bar")).unwrap().ticks;
    assert_eq!((slow, fast), (ticks * STEPS_PER_TICK as u32, ticks * STEPS_PER_TICK as u32 * 100 / 150));
}
