//! The workshops of the later stages with two players: one builds, the other fills, and both
//! see the product. Liquids come through a real pipe from a vat that makes them from nothing.

mod common;

use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_content::{Content, Flow, Form, ItemId, PortKind, Recipe, RecipeId};
use ff_server::Options;
use ff_terrain::{Land, Map, Pack, Site};
use std::sync::Arc;

/// Every machine, the recipe it makes here.
const MADE: [(&str, &str); 11] = [
    ("still", "vitriol"),
    ("printing_house", "printed_sheet"),
    ("blast_works", "crucible_steel"),
    ("carving_shop", "carved_oak"),
    ("masters_hall", "crowing_cock"),
    ("fractionating_tower", "tower_lamp_oil"),
    ("clockwork_assembler", "asm_strike_train"),
    ("charcoal_clamp", "clamp_charcoal"),
    ("tunnel_oven", "oven_brick"),
    ("waste_heat_forge", "heat_strap"),
    ("glasshouse", "glass_flax"),
];

/// The easy content, and a recipe for a vat that gives each liquid for nothing.
fn content() -> Content {
    let mut c = easy_content();
    // The runs of the assembler and the clamp take minutes; the test does not wait that long.
    c.recipes.iter_mut().filter(|r| r.id.starts_with("asm_") || r.id.starts_with("clamp_")).for_each(|r| r.ticks = 100);
    let vat = c.find_machine("boiling_vat").unwrap();
    for n in 0..c.items.len() {
        let item = &c.items[n];
        if item.form != Form::Liquid {
            continue;
        }
        let id = RecipeId(c.recipes.len() as u16);
        c.recipes.push(Recipe {
            id: format!("~~{}", item.id),
            stage: item.stage,
            machines: vec![vat],
            inputs: vec![],
            outputs: vec![(ItemId(n as u16), 200)],
            ticks: 5,
            by_hand: false,
            hand_at: None,
            region: None,
            from_mm: None,
            power_w: None,
        });
        c.unlocks[0].recipes.push(id);
    }
    c
}

/// A pipe from the vat's way out to the first way in for liquid.
fn pipe(s: &Stage, vat: EntityId, to: EntityId, machine: &str) -> PlayerCommand {
    let c = &s.content;
    let port = |id: &str, flow| {
        let ports = &c.machine(c.find_machine(id).unwrap()).unwrap().ports;
        ports.iter().position(|p| p.kind == PortKind::Pipe && p.flow == flow).unwrap() as u8
    };
    PlayerCommand::PlaceLine {
        kind: c.find_transport("pipe_1").unwrap(),
        from: PortRef { entity: vat, port: port("boiling_vat", Flow::Out) },
        to: PortRef { entity: to, port: port(machine, Flow::In) },
        via: vec![],
    }
}

/// Builds it at the nearest place where the land takes it, paid for.
fn somewhere(s: &mut Stage, who: usize, id: &str) -> (EntityId, Pos) {
    let at = s.players[who].client.me().pos;
    let c = s.content.clone();
    let machine = c.machine(c.find_machine(id).unwrap()).unwrap();
    for (item, n) in &machine.build_cost {
        let item = c.item(*item).unwrap().id.as_str();
        while s.players[who].has(item) < *n {
            s.conjure(who, &[item]);
        }
    }
    let mut refused = std::collections::BTreeSet::new();
    for gap in (1000..30_000).step_by(1000) {
        let (e, n) = (machine.size.x / 2 + gap, machine.size.z / 2 + gap);
        for (x, z) in [(e, 0), (-e, 0), (0, n), (0, -n), (e, n), (-e, n), (e, -n), (-e, -n)] {
            let command = s.players[who].placing(id, at.x + x, at.z + z);
            let PlayerCommand::Place { pos, .. } = command else { unreachable!() };
            match s.attempt(who, command) {
                Ok(()) => return (s.server().game().world.building().all().last().unwrap().0, pos),
                Err(why) => _ = refused.insert(format!("{why:?} {x} {z}").split(' ').next().unwrap().to_string()),
            }
        }
    }
    panic!("no place for {id}: {refused:?}");
}

/// A vat straight south of the machine's first way in for liquid, so that the pipe runs free.
fn vat_south_of(s: &mut Stage, who: usize, at: Pos, machine: &str) -> EntityId {
    let c = s.content.clone();
    let port = |id: &str, flow| {
        let ports = &c.machine(c.find_machine(id).unwrap()).unwrap().ports;
        ports.iter().find(|p| p.kind == PortKind::Pipe && p.flow == flow).unwrap().pos
    };
    let (into, out) = (port(machine, Flow::In), port("boiling_vat", Flow::Out));
    for (item, n) in &c.machine(c.find_machine("boiling_vat").unwrap()).unwrap().build_cost {
        let item = c.item(*item).unwrap().id.as_str();
        while s.players[who].has(item) < *n {
            s.conjure(who, &[item]);
        }
    }
    for gap in (1000..20_000).step_by(1000) {
        let command = s.players[who].placing("boiling_vat", at.x + into.x - out.x, at.z + into.z - out.z - gap);
        if s.attempt(who, command).is_ok() {
            return s.server().game().world.building().all().last().unwrap().0;
        }
    }
    panic!("no place for a vat south of {machine}");
}

/// Flat land, because the Masters' Hall is wider than any level spot of the test map.
fn flat(name: &str) -> Stage {
    let mut s = Stage::with(name, FAST, content());
    let mut pack = Pack::bare(Land::made_up(35, |_, _| 0));
    pack.site_kinds = vec!["ore".into()];
    pack.starts = vec![0];
    pack.sites.push(Site { id: "ore_0".into(), kind: 0, region: 0, x: 0, z: 0, radius_m: 800 });
    s.server = None;
    s.map = Arc::new(Map::new(&s.content, pack).unwrap());
    s.folder = Folder::new(&format!("{name}_flat"));
    s.start(Options { new: Some(7), ..open() });
    s
}

fn workshop(n: usize) {
    let (machine, recipe) = MADE[n];
    let mut s = flat(machine);
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let (made, stands) = somewhere(&mut s, ada, machine);
    let id = s.content.find_recipe(recipe).unwrap();
    let r = s.content.recipe(id).unwrap().clone();
    s.act(ada, PlayerCommand::SetRecipe { entity: made, recipe: Some(id) });

    let name = |s: &Stage, item| s.content.item(item).unwrap().id.clone();
    for (item, amount) in &r.inputs {
        let item_id = name(&s, *item);
        if s.content.item(*item).unwrap().form == Form::Liquid {
            let vat = vat_south_of(&mut s, ada, stands, machine);
            let free = s.content.find_recipe(&format!("~~{item_id}"));
            s.act(ada, PlayerCommand::SetRecipe { entity: vat, recipe: free });
            let line = pipe(&s, vat, made, machine);
            s.act(ada, line);
            continue;
        }
        while s.players[bob].has(&item_id) < *amount {
            s.conjure(bob, &[&item_id]);
        }
        let put = s.players[bob].put(made, &item_id, *amount);
        s.act(bob, put);
    }

    let out = name(&s, r.outputs[0].0);
    s.until(600, &format!("{machine} makes {out}"), |s| {
        [ada, bob].iter().all(|p| s.players[*p].inside(made, &out) > 0)
    });
    s.run(200);
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);
}

#[test]
fn the_still() {
    workshop(0);
}

#[test]
fn the_printing_house() {
    workshop(1);
}

#[test]
fn the_great_blast_works() {
    workshop(2);
}

#[test]
fn the_carving_shop() {
    workshop(3);
}

#[test]
fn the_masters_hall() {
    workshop(4);
}

#[test]
fn the_fractionating_tower() {
    workshop(5);
}

#[test]
fn the_clockwork_assembler() {
    workshop(6);
}

#[test]
fn the_charcoal_clamp() {
    workshop(7);
}

#[test]
fn the_tunnel_oven() {
    workshop(8);
}

#[test]
fn the_waste_heat_forge() {
    workshop(9);
}

#[test]
fn the_glasshouse() {
    workshop(10);
}

/// The forge of one lives on the oven of the other, and a part that one puts in is fed by the other. Both see it.
#[test]
fn shared_heat_and_a_part_that_eats() {
    let mut s = flat("care");
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let (oven, at) = somewhere(&mut s, ada, "tunnel_oven");
    let c = s.content.clone();
    let size = |id: &str| c.machine(c.find_machine(id).unwrap()).unwrap().size;
    for (item, n) in &c.machine(c.find_machine("waste_heat_forge").unwrap()).unwrap().build_cost {
        let item = c.item(*item).unwrap().id.as_str();
        while s.players[bob].has(item) < *n {
            s.conjure(bob, &[item]);
        }
    }
    // Wall to wall one metre, on the side where neither has a way in.
    let beside = (size("tunnel_oven").x + size("waste_heat_forge").x) / 2 + 1000;
    let forge = [beside, -beside].into_iter().find_map(|x| {
        let command = s.players[bob].placing("waste_heat_forge", at.x + x, at.z);
        s.attempt(bob, command).ok().map(|()| s.server().game().world.building().all().last().unwrap().0)
    });
    let forge = forge.expect("room for the forge");
    let there = |s: &Stage, e| [ada, bob].iter().all(|p| s.players[*p].client.machine(e).is_some());
    let seen = |s: &Stage, e| [ada, bob].map(|p| s.players[p].client.machine(e).unwrap());
    s.until(30, "both see the forge", |s| there(s, forge) && there(s, oven));
    assert!(seen(&s, forge).iter().all(|m| m.aid.speed == 0), "the oven is cold");

    let recipe = c.find_recipe("oven_brick");
    s.act(ada, PlayerCommand::SetRecipe { entity: oven, recipe });
    for (item, amount) in [("wet_brick", 32), ("charcoal", 2)] {
        while s.players[bob].has(item) < amount {
            s.conjure(bob, &[item]);
        }
        let put = s.players[bob].put(oven, item, amount);
        s.act(bob, put);
    }
    s.until(60, "the forge feels the oven", |s| seen(s, forge).iter().all(|m| m.aid.speed == 30));
    s.until(60, "the oven warms up", |s| seen(s, oven).iter().all(|m| m.warm_pct > Some(2)));

    let (vat, _) = somewhere(&mut s, ada, "boiling_vat");
    let recipe = c.find_recipe("~~water");
    s.act(ada, PlayerCommand::SetRecipe { entity: vat, recipe });
    s.conjure(ada, &["cooling_coil"]);
    let coil = c.find_item("cooling_coil");
    s.act(ada, PlayerCommand::SetPart { machine: vat, slot: 0, item: coil });
    s.until(30, "both see the vat", |s| there(s, vat));
    let salt = c.find_item("casting_salt");
    s.until(30, "both see what the coil lacks", |s| seen(s, vat).iter().all(|m| m.hungry == salt));
    s.conjure(bob, &["casting_salt"]);
    let put = s.players[bob].put(vat, "casting_salt", 4);
    s.act(bob, put);
    s.until(30, "both see that it has it", |s| {
        seen(s, vat).iter().all(|m| m.hungry.is_none() && m.inside.iter().any(|i| Some(i.item) == salt))
    });
    s.until(400, "the oven is out of bricks", |s| seen(s, forge).iter().all(|m| m.aid.speed == 0));
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);
}

/// One chooses the cloths, the other fills the loom, and it weaves each of them in turn.
#[test]
fn the_pattern_loom() {
    let mut s = flat("pattern_loom");
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let (loom, _) = somewhere(&mut s, ada, "pattern_loom");
    let chosen = ["linen_cloth", "woven_belting", "wool_cloth"].map(|r| s.content.find_recipe(r).unwrap());
    for recipe in chosen {
        s.act(ada, PlayerCommand::SetRecipe { entity: loom, recipe: Some(recipe) });
    }
    // Both see all three on the loom's screen, and choosing one again takes it out.
    s.until(30, "both see the three cloths", |s| {
        [ada, bob].iter().all(|p| s.players[*p].client.machine(loom).is_some_and(|m| m.pattern.len() == 3))
    });
    s.act(bob, PlayerCommand::SetRecipe { entity: loom, recipe: Some(chosen[2]) });
    s.until(30, "one is out", |s| s.players[ada].client.machine(loom).is_some_and(|m| m.pattern == chosen[..2]));
    s.act(bob, PlayerCommand::SetRecipe { entity: loom, recipe: Some(chosen[2]) });
    let recipes = chosen.map(|r| s.content.recipe(r).unwrap().clone());
    for (item, amount) in recipes.iter().flat_map(|r| &r.inputs) {
        let item = s.content.item(*item).unwrap().id.clone();
        // Linen cloth goes into the belting as well: it is brought, not woven for itself.
        while s.players[bob].has(&item) < *amount {
            s.conjure(bob, &[&item]);
        }
        let put = s.players[bob].put(loom, &item, *amount);
        s.act(bob, put);
    }
    let made = recipes.map(|r| s.content.item(r.outputs[0].0).unwrap().id.clone());
    s.until(600, "the loom weaves all three cloths", |s| {
        [ada, bob].iter().all(|p| made.iter().all(|m| s.players[*p].inside(loom, m) > 0))
    });
    s.run(200);
    s.assert_mirrors(ada, 1);
    s.assert_mirrors(bob, 1);
}
