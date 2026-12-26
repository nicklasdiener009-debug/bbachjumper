//! The mine under a team's home: two players ride the cage down, set a miner on a vein, and the ore comes up a bucket
//! elevator through the shaft, driven by a horse mill on the land.

mod common;

use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_terrain::Mine;

const M: i32 = 1000;

fn mine(g: &Game) -> Mine {
    g.w.map().mines()[0]
}

/// Walks to the cage and takes it once, with the use key.
fn cage(g: &mut Game, who: PlayerId, east: bool) {
    let (me, shaft) = (g.me, mine(g).shaft_at(0));
    g.me = who;
    // In and out along the gallery, between the posts of the frame.
    g.walk(shaft.x + if east { 2 * M } else { -2 * M }, shaft.z);
    g.act(PlayerCommand::Exit {});
    g.me = me;
}

fn set(g: &mut Game, id: &str, x: i32, y: i32, z: i32) -> EntityId {
    let kind = kind(g.w.content(), id);
    g.act(PlayerCommand::Place { kind, pos: Pos::new(x, y, z), turn: QuarterTurn::new(0) });
    g.newest()
}

/// The first port of this entity that goes this way.
fn port_of(g: &Game, entity: EntityId, what: ff_content::PortKind, flow: ff_content::Flow) -> PortRef {
    let fits =
        |n: &u8| g.w.building().port(g.w.content(), port(entity, *n)).filter(|p| p.kind == what && p.flow == flow);
    (0..16).find(|n| fits(n).is_some()).map(|n| port(entity, n)).unwrap_or_else(|| panic!("no such port"))
}

fn level_of(g: &Game, who: PlayerId) -> u8 {
    ff_api::Ground::storey(&**g.w.map(), g.w.players().get(who).unwrap().pos)
}

#[test]
fn ore_comes_up_from_the_mine() {
    use ff_content::{Flow, PortKind};
    let mut content = easy_content(true);
    // Drive is the business of another test; here the miner runs without.
    content.machines.iter_mut().filter(|m| m.id == "mine_head_1").for_each(|m| m.power_w = 0);
    let mut g = Game::new(content);
    let ada = g.me;
    let bob = g.join("Bob", 0);
    let mine = mine(&g);
    let (middle, shaft) = (mine.middle, mine.shaft_at(0));
    let (top, below) = (middle.y, mine.floor_of(1));
    g.conjure(&["plank", "timber_beam", "iron_strap", "rope", "cog_wheel", "iron_axle", "brick", "nail", "iron_bar"]);
    g.conjure(&["iron_bar", "plank", "plank", "timber_beam", "peg"]);

    // On the land: a merger beside the shaft, and a chest behind it.
    g.walk(shaft.x + 3 * M, shaft.z);
    let up = set(&mut g, "merger", shaft.x + 6 * M, top, shaft.z + 2 * M);
    let above = set(&mut g, "gearbox_1", shaft.x + 2 * M, top, shaft.z - 2 * M);

    // On the land a chest takes what comes up.
    let chest = set(&mut g, "chest", shaft.x + 6 * M, top, shaft.z + 7 * M);
    let out = port_of(&g, up, PortKind::Belt, Flow::Out);
    let into = port_of(&g, chest, PortKind::Belt, Flow::In);
    g.connect("belt_1", out, into);

    cage(&mut g, ada, true);
    cage(&mut g, bob, true);
    assert_eq!((level_of(&g, ada), level_of(&g, bob)), (1, 1));
    assert_eq!(g.pos().y, below);
    // Bob goes on down and comes back.
    cage(&mut g, bob, true);
    assert_eq!(level_of(&g, bob), 2);
    cage(&mut g, bob, false);
    assert_eq!(level_of(&g, bob), 1);

    // The copper vein of the first level, a miner on it, and a belt to the shaft.
    let copper = g.item("copper_ore");
    let vein =
        g.w.map()
            .deposits()
            .find(|(_, d)| d.pos.y == below && g.w.content().resource(d.resource).unwrap().item == copper);
    let vein = vein.expect("copper on the first level").1.pos;
    g.walk(shaft.x + 8 * M, middle.z);
    g.walk(vein.x, middle.z);
    g.walk(vein.x, vein.z - 6 * M);
    let miner = set(&mut g, "mine_head_1", vein.x, below, vein.z);
    // Turned about, so that its way out looks at the gallery.
    g.act(PlayerCommand::Remove { entity: miner });
    let kind_of = kind(g.w.content(), "mine_head_1");
    g.act(PlayerCommand::Place { kind: kind_of, pos: vein, turn: QuarterTurn::new(2) });
    let miner = g.newest();
    g.walk(vein.x, middle.z);
    g.walk(shaft.x + 3 * M, middle.z);
    let down = set(&mut g, "merger", shaft.x + 6 * M, below, shaft.z);
    let out = port_of(&g, miner, PortKind::Belt, Flow::Out);
    // The entrance that looks into the gallery.
    let into = port(down, 3);
    // Out of the room of the vein, then along the gallery: a belt does not go through rock.
    g.connect("belt_1", out, into);
    // The bucket elevator: one end below, the other on the land. A belt does not go up a shaft.
    let from = port_of(&g, down, PortKind::Belt, Flow::Out);
    let to = port_of(&g, up, PortKind::Belt, Flow::In);
    let kind = g.line("belt_1");
    let belt = PlayerCommand::PlaceLine { kind, from, to, via: vec![] };
    assert_eq!(g.attempt(belt), Err(Refusal::TooSteep {}));
    g.connect("lift_1", from, to);

    // Drive goes down the shaft too, from a coupling on the land to one below.
    g.walk(shaft.x + 6 * M, middle.z - 3 * M);
    let under = set(&mut g, "gearbox_1", shaft.x + 2 * M, below, shaft.z - 2 * M);
    // The couplings' ports that look at the shaft.
    g.connect("shaft_1", port(above, 1), port(under, 1));

    g.run(120 * 60);
    let sent = g.w.factory().view(g.w.content(), chest).unwrap().inside;
    assert!(sent.iter().any(|s| s.item == copper && s.amount > 0), "no copper came up: {sent:?}");

    cage(&mut g, ada, false);
    assert_eq!(level_of(&g, ada), 0);
    assert_eq!(g.pos().y, ff_api::Ground::height(&**g.w.map(), g.pos().x, g.pos().z));
    g.assert_balanced();
}

#[test]
fn deeper_veins_want_stronger_machines() {
    let mut g = Game::new(easy_content(true));
    let mine = mine(&g);
    let shaft = mine.shaft_at(0);
    g.conjure(&["timber_beam", "iron_strap", "rope", "braced_frame", "steel_bar", "windlass"]);
    let ada = g.me;
    for level in 1..=2 {
        cage(&mut g, ada, true);
        assert_eq!(level_of(&g, ada), level);
    }
    let floor = mine.floor_of(2);
    let vein = g.w.map().deposits().find(|(_, d)| d.pos.y == floor).expect("veins on the second level").1.pos;
    g.walk(shaft.x + 8 * M, shaft.z);
    g.walk(vein.x, shaft.z);
    g.walk(vein.x, vein.z - 6 * M);
    let kind = kind(g.w.content(), "mine_head_1");
    let weak = PlayerCommand::Place { kind, pos: vein, turn: QuarterTurn::new(0) };
    assert_eq!(g.attempt(weak), Err(Refusal::NotPossibleHere {}));
    set(&mut g, "mine_head_2", vein.x, floor, vein.z);
}
