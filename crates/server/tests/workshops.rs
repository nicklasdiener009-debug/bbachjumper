//! Every workshop machine, built and fed by two players of one team on a real server, turned by a windmill
//! through a shaft, and with its liquid coming through a pipe.

mod common;

use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_content::{Flow, Form, ItemId, PortKind, Recipe, RecipeId};

fn line(s: &Stage, kind: &str, from: PortRef, to: PortRef) -> PlayerCommand {
    PlayerCommand::PlaceLine { kind: s.content.find_transport(kind).unwrap(), from, to, via: vec![] }
}

/// Ada builds the machine, Bob its windmill, both bring goods, and both see it make some. Of the machine's
/// recipes it is the first that takes a liquid in; failing that, the first that asks for its own drive power;
/// failing that, the first.
fn two_players_work(id: &str) {
    // As `easy_content`, but machines need their power.
    let mut content = easy_content();
    for (easy, real) in content.machines.iter_mut().zip(ff_client_core::content().unwrap().machines) {
        easy.power_w = real.power_w;
    }
    let machine = content.find_machine(id).unwrap();
    let liquid = |c: &ff_content::Content, g: &(ItemId, u32)| c.item(g.0).unwrap().form != Form::Solid;
    let its = |r: &Recipe| r.machines.contains(&machine);
    let first = |f: &dyn Fn(&Recipe) -> bool| content.recipes.iter().position(|r| its(r) && f(r));
    let n = first(&|r| r.inputs.iter().any(|g| liquid(&content, g)))
        .or_else(|| first(&|r| r.power_w.is_some()))
        .or_else(|| first(&|_| true))
        .unwrap();
    let recipe = content.recipes[n].clone();
    let (liquids, solids): (Vec<_>, Vec<_>) = recipe.inputs.iter().copied().partition(|g| liquid(&content, g));
    // A windmill that is strong enough for anything, and vats that make liquids out of nothing.
    let windmill = content.find_machine("windmill").unwrap();
    content.machines[usize::from(windmill.0)].generates_w = 200_000;
    let vat = content.find_machine("boiling_vat").unwrap();
    for (l, &out) in liquids.iter().enumerate() {
        content.recipes.push(Recipe {
            id: format!("~source{l}"),
            machines: vec![vat],
            inputs: vec![],
            outputs: vec![out],
            ticks: 1,
            power_w: Some(0),
            ..recipe.clone()
        });
    }

    let added = content.recipes.len() - liquids.len()..content.recipes.len();
    content.unlocks.iter_mut().for_each(|u| u.recipes.extend(added.clone().map(|r| RecipeId(r as u16))));

    let mut s = Stage::with(id, FAST, content);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let c = s.content.clone();
    let name = |item: ItemId| c.item(item).unwrap().id.clone();
    let at = s.players[ada].client.me().pos;
    // Just beside them: goods are only put in from close by.
    let near = c.machine(machine).unwrap().size.x / 2 + 2_000;
    // The windmill stands east of the machine, its shaft end facing the machine's eastern one.
    let port = |m: &str, kind, flow: Option<Flow>, last: bool| {
        let ports = &c.machine(c.find_machine(m).unwrap()).unwrap().ports;
        let fits = |p: &&ff_content::Port| p.kind == kind && flow.is_none_or(|f| p.flow == f);
        let n = if last { ports.iter().rposition(|p| fits(&p)) } else { ports.iter().position(|p| fits(&p)) };
        (n.unwrap() as u8, ports[n.unwrap()].pos)
    };
    let here = Pos::new(at.x + near, 0, at.z);
    let (into, to) = port(id, PortKind::Shaft, None, true);
    let (out, from) = port("windmill", PortKind::Shaft, None, true);
    let east = here.x + to.x - from.x + 1_500;
    go(&mut s, bob, east - 12_000);
    let wind = build_paid(&mut s, bob, "windmill", east, here.z + to.z - from.z);
    go(&mut s, bob, at.x);
    let built = build_paid(&mut s, ada, id, at.x + near, at.z);
    s.until(20, "Bob's sight of it", |s| s.players[bob].client.machine(built).is_some());
    s.act(bob, PlayerCommand::SetRecipe { entity: built, recipe: Some(RecipeId(n as u16)) });

    s.conjure(bob, &["plank", "peg", "copper_foil"]);
    let shaft = line(&s, "shaft_1", PortRef { entity: wind, port: out }, PortRef { entity: built, port: into });
    s.act(bob, shaft);
    for l in 0..liquids.len() {
        // The vat stands south of the machine, its way out facing the machine's way in.
        let (into, to) = port(id, PortKind::Pipe, Some(Flow::In), false);
        let (out, from) = port("boiling_vat", PortKind::Pipe, Some(Flow::Out), false);
        let source = build_paid(&mut s, ada, "boiling_vat", here.x + to.x - from.x, here.z + to.z - from.z - 4_000);
        // They were added last.
        let set = Some(RecipeId((c.recipes.len() - liquids.len() + l) as u16));
        s.act(ada, PlayerCommand::SetRecipe { entity: source, recipe: set });
        let pipe = line(&s, "pipe_1", PortRef { entity: source, port: out }, PortRef { entity: built, port: into });
        s.act(ada, pipe);
    }

    // The two take turns bringing what one run needs.
    for (turn, &(item, amount)) in solids.iter().enumerate() {
        let who = if turn % 2 == 0 { bob } else { ada };
        let good = name(item);
        while s.players[who].has(&good) < amount {
            let had = s.players[who].has(&good);
            let command = s.players[who].conjuring(&good);
            s.act(who, command);
            s.until(20, "goods", |s| s.players[who].has(&good) > had);
        }
        let put = s.players[who].put(built, &good, amount);
        s.act(who, put);
    }

    let (made, amount) = recipe.outputs[0];
    let made = name(made);
    s.until(120, "goods from the machine", |s| [ada, bob].iter().all(|p| s.players[*p].inside(built, &made) >= amount));
}

#[test]
fn mill() {
    two_players_work("mill");
}

#[test]
fn kiln() {
    two_players_work("kiln");
}

#[test]
fn joiner_bench() {
    two_players_work("joiner_bench");
}

#[test]
fn weaving_shed() {
    two_players_work("weaving_shed");
}

#[test]
fn crucible() {
    two_players_work("crucible");
}

#[test]
fn boiling_vat() {
    two_players_work("boiling_vat");
}

#[test]
fn cooperage() {
    two_players_work("cooperage");
}

#[test]
fn grand_workshop() {
    two_players_work("grand_workshop");
}

#[test]
fn seed_field() {
    two_players_work("seed_field");
}

/// Two players' beds and hens stand side by side: both see the ground change, also Bob who comes back, and it is still
/// so after a restart.
#[test]
fn a_living_field_is_the_same_for_both() {
    let mut content = easy_content();
    content.balance.insert("field_day_seconds".into(), 5);
    let mut s = Stage::with("living", FAST, content);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let at = s.players[ada].client.me().pos;
    let bed = build_paid(&mut s, ada, "seed_field", at.x + 8_000, at.z);
    build_paid(&mut s, bob, "seed_field", at.x + 8_000, at.z + 13_500);
    build_paid(&mut s, bob, "stock_pen", at.x + 8_000, at.z - 12_500);
    let ground = |s: &Stage, who: usize| s.players[who].client.machine(bed).and_then(|v| v.bed);
    let beside = |s: &Stage, who: usize| ground(s, who).is_some_and(|b| (b.beds, b.pens) == (1, 1));
    s.until(20, "neighbours", |s| beside(s, ada) && beside(s, bob));

    let recipe = s.content.find_recipe("rain_pea");
    s.act(bob, PlayerCommand::SetRecipe { entity: bed, recipe });
    for (who, good, n) in [(ada, "seed_tray", 1), (bob, "compost", 2)] {
        while s.players[who].has(good) < n {
            s.conjure(who, &[good]);
        }
        let put = s.players[who].put(bed, good, n);
        s.act(who, put);
    }
    let fed = |s: &Stage, who: usize| ground(s, who).is_some_and(|b| b.soil[0] > 510);
    s.until(120, "better ground", |s| fed(s, ada) && fed(s, bob));
    s.run(120);
    for who in [ada, bob] {
        s.assert_mirrors(who, 1);
    }
    s.players.clear();
    s.server = None;
    s.start(open());
    let bob = s.join("Bob", 0);
    s.until(20, "the field after a restart", |s| beside(s, bob));
    s.run(120);
    s.assert_mirrors(bob, 1);
}

#[test]
fn kitchen() {
    two_players_work("kitchen");
}

#[test]
fn a_shared_supper_and_a_private_trail() {
    let mut s = Stage::new("pasties", FAST);
    let (a, b) = (s.join("Ada", 0), s.join("Bob", 0));
    let at = s.players[a].client.me().pos;
    let kitchen = build_paid(&mut s, a, "kitchen", at.x + 6500, at.z);
    let recipe = s.content.find_recipe("game_pasties").unwrap();
    s.act(b, PlayerCommand::SetRecipe { entity: kitchen, recipe: Some(recipe) });
    for (who, good, n) in [(a, "smoked_meat", 2), (b, "turnip", 1), (a, "egg", 1)] {
        s.conjure(who, &[good]);
        let put = s.players[who].put(kitchen, good, n);
        s.act(who, put);
    }
    s.until(30, "pasties", |s| [a, b].iter().all(|p| s.players[*p].inside(kitchen, "game_pasties") == 4));
    let item = s.players[b].item("game_pasties");
    s.act(b, PlayerCommand::Take { entity: kitchen, item, amount: 1 });
    s.act(b, PlayerCommand::Eat { item });
    s.conjure(b, &["trail_tea"]);
    let tea = s.players[b].item("trail_tea");
    s.act(b, PlayerCommand::Eat { item: tea });
    let signs = |s: &Stage, p: usize| s.players[p].client.points().iter().any(|point| point.name.ends_with(" tracks"));
    s.until(20, "fresh tracks", |s| signs(s, b));
    assert!(!signs(&s, a));
    s.run(120);
    for who in [a, b] {
        s.assert_mirrors(who, 1);
    }
    s.players.clear();
    s.server = None;
    s.start(open());
    let b = s.join("Bob", 0);
    s.until(20, "supper and tracking after restart", |s| {
        signs(s, b) && s.players[b].inside(kitchen, "game_pasties") == 3
    });
    s.conjure(b, &["small_beer"]);
    let beer = s.players[b].item("small_beer");
    s.act(b, PlayerCommand::Eat { item: beer });
    s.run(60 * 15);
    assert!(!signs(&s, b));
}

/// A dug patch needs no shaft and no power: one sows it, and both see the harvest that gives the seed back many times.
#[test]
fn a_garden_plot_grows_without_power() {
    let mut content = easy_content();
    let recipe = content.find_recipe("barley_patch").unwrap();
    assert_eq!(content.machine(content.find_machine("garden_plot").unwrap()).unwrap().power_w, 0);
    assert_eq!(content.recipes[usize::from(recipe.0)].ticks, 600 * 20);
    content.recipes[usize::from(recipe.0)].ticks = 40; // ten minutes of growing are not waited for here
    let mut s = Stage::with("garden_plot", FAST, content);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let at = s.players[ada].client.me().pos;
    let plot = build_paid(&mut s, ada, "garden_plot", at.x + 5_000, at.z);
    s.until(20, "Bob's sight of it", |s| s.players[bob].client.machine(plot).is_some());
    s.act(bob, PlayerCommand::SetRecipe { entity: plot, recipe: Some(recipe) });
    for (good, n) in [("barley", 3), ("stick", 2)] {
        while s.players[bob].has(good) < n {
            s.conjure(bob, &[good]);
        }
        let put = s.players[bob].put(plot, good, n);
        s.act(bob, put);
    }
    s.until(120, "the harvest", |s| [ada, bob].iter().all(|p| s.players[*p].inside(plot, "barley") >= 12));
}

/// A horse at the mill takes cut grass: one player builds the mill, the other feeds it, and both see it in the trough.
#[test]
fn a_horse_mill_runs_on_meadow_grass() {
    let mut s = Stage::with("meadow_grass", FAST, easy_content());
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let at = s.players[ada].client.me().pos;
    let mill = build_paid(&mut s, ada, "horse_mill", at.x + 7_000, at.z);
    s.until(20, "Bob's sight of it", |s| s.players[bob].client.machine(mill).is_some());
    while s.players[bob].has("meadow_grass") < 8 {
        s.conjure(bob, &["meadow_grass"]);
    }
    let put = s.players[bob].put(mill, "meadow_grass", 8);
    s.act(bob, put);
    s.until(20, "grass in the mill", |s| [ada, bob].iter().all(|p| s.players[*p].inside(mill, "meadow_grass") == 8));
}
