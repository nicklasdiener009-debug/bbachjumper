//! Tools that are put together from parts, docs/plan/TOOLS.md: what each head does, which one comes into the hand, how
//! they wear, and how other parts go into them.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_content::Content;
use ff_terrain::Map;
use ff_world::{Piece, World};
use std::sync::Arc;

const SECOND: u32 = STEPS_PER_SECOND as u32;

fn craft(act: CraftAct) -> PlayerCommand {
    PlayerCommand::Gear { act: GearAct::Craft { act } }
}

/// A dead tree and a boulder near the start, and every part known.
fn land(change: impl Fn(&mut Content)) -> (Game, Pos, Pos) {
    let mut content = easy_content(true);
    content.balance.insert("tools_needed".into(), 1);
    all_tool_parts(&mut content);
    change(&mut content);
    let mut map = Map::test_map(&content);
    let start = map.start(TeamId(0));
    let (x, z) = (start.x + 4000, start.z + 4000);
    map.plant("dead_tree", x, z);
    map.plant("boulder", x + 6000, z);
    let (content, map) = (Arc::new(content), Arc::new(map));
    let foot = |x| map.land().on_ground(x, z);
    let (tree, rock) = (foot(x), foot(x + 6000));
    (Game::on(World::new(content, map.clone(), 7).unwrap()), tree, rock)
}

/// Gets what it takes and nothing else, and makes the tool. Gives its tag.
fn make(g: &mut Game, names: [&str; 4]) -> u16 {
    let (item, base) = tool(g.w.content(), names);
    let cost = if base == 0 { vec![(item, 1)] } else { g.w.content().made(item, base).unwrap().cost() };
    let goods: Vec<String> = cost.iter().map(|(i, _)| g.w.content().item(*i).unwrap().id.clone()).collect();
    let had: Vec<u32> = goods.iter().map(|id| g.has(id)).collect();
    g.conjure(&goods.iter().map(String::as_str).collect::<Vec<_>>());
    let stock: Vec<u32> = goods.iter().map(|id| g.has(id)).collect();
    g.act(craft(CraftAct::Make { item, base, parts: vec![], work: WELL }));
    for (n, id) in goods.iter().enumerate() {
        assert_eq!(stock[n] - g.has(id), cost[n].1, "{id}");
        let (item, amount) = (g.item(id), g.has(id) - had[n]);
        if amount > 0 {
            g.act(PlayerCommand::DropItems { item, amount });
        }
    }
    g.w.pieces(g.me).iter().map(|p| p.works.tag).max().unwrap()
}

const WELL: [u8; 6] = [85, 128, 128, 128, 128, 128];

fn piece(g: &Game, tag: u16) -> &Piece {
    g.w.pieces(g.me).iter().find(|p| p.works.tag == tag).unwrap()
}

/// The tag of what is in the hand.
fn held(g: &Game) -> Option<u16> {
    g.w.wears(g.me).into_iter().find(|(place, _)| *place == 8).map(|(_, p)| p.works.tag)
}

fn chop(g: &mut Game, at: Pos, seconds: u32) {
    g.walk(at.x, at.z - 2500);
    g.act(PlayerCommand::Chop { at });
    g.run(seconds * SECOND);
}

/// Goes to where this is, and gathers it for so long.
fn mine(g: &mut Game, id: &str, seconds: u32) -> u32 {
    let (deposit, at) = g.deposit(g.item(id)).unwrap_or_else(|| panic!("no {id} here"));
    let had = g.has(id);
    g.walk(at.x, at.z);
    g.act(PlayerCommand::Mine { deposit });
    g.run(seconds * SECOND);
    g.has(id) - had
}

#[test]
fn axes_fell_split_hew_and_notch() {
    let got = |head: &str| {
        let (mut g, tree, _) = land(|_| {});
        g.conjure(&["oak_log"]);
        let had = g.has("oak_log");
        make(&mut g, [head, "metal_iron", "haft_iron", "bare"]);
        chop(&mut g, tree, 12);
        assert_eq!(g.w.felled_around(tree, 1000).count(), 1, "{head}");
        g.assert_balanced();
        (g.has("oak_log") - had, g.has("plank"))
    };
    // a dead tree has four pieces, and gives half as many more when it falls
    assert_eq!(got("felling"), (6, 0));
    assert_eq!(got("splitting"), (0, 9), "what was in the bag before stays wood");
    assert_eq!(got("hewing"), (4 + 4, 0));
    assert_eq!(got("notching"), (4, 0));

    // but it is down after half the blows
    let falls = |head: &str| {
        let (mut g, tree, _) = land(|_| {});
        make(&mut g, [head, "metal_iron", "haft_iron", "bare"]);
        g.walk(tree.x, tree.z - 2500);
        g.act(PlayerCommand::Chop { at: tree });
        (0..).find(|_| {
            g.run(1);
            g.w.felled_around(tree, 1000).count() == 1
        })
    };
    assert!(falls("notching") < falls("felling").map(|n| n * 2 / 3));
}

#[test]
fn picks_break_two_at_once_or_reach_what_is_too_hard() {
    let (mut g, _, rock) = land(|c| {
        let tin = c.find_item("iron_ore").unwrap();
        c.items[usize::from(tin.0)].by_tool.as_mut().unwrap().level = 3;
    });
    let breaking = make(&mut g, ["breaking", "metal_iron", "haft_iron", "bare"]);
    chop(&mut g, rock, 30);
    assert_eq!(g.has("limestone"), 15, "no boulder has more in it than for others");
    assert_eq!((held(&g), g.w.felled_around(rock, 1000).count()), (Some(breaking), 1));
    assert_eq!(mine(&mut g, "iron_ore", 20), 0, "harder than what it breaks");
    let gad = make(&mut g, ["gad", "metal_iron", "haft_iron", "bare"]);
    let slow = mine(&mut g, "iron_ore", 20);
    assert!((5..=15).contains(&slow), "{slow}");
    assert_eq!(held(&g), Some(gad));
    g.assert_balanced();
}

/// The test map has no field.
fn crop(c: &mut Content) {
    let (ore, flax) = (c.find_item("copper_ore").unwrap(), c.find_item("flax").unwrap());
    c.resources.iter_mut().filter(|r| r.item == ore).for_each(|r| r.item = flax);
}

#[test]
fn the_swing_of_a_scythe_helps_no_axe() {
    let fells = |mows: bool, own: bool| {
        let long = |c: &mut Content| {
            crop(c);
            c.balance.insert("tool_swing_seconds".into(), 600);
        };
        let (mut g, tree, _) = land(long);
        g.conjure(&["steel_axe"]);
        let axe = own.then(|| make(&mut g, ["felling", "metal_iron", "haft_iron", "bare"]));
        make(&mut g, ["scythe", "metal_iron", "haft_iron", "bare"]);
        if mows {
            assert!(mine(&mut g, "flax", 30) > 9);
        }
        axe.into_iter().for_each(|piece| g.act(craft(CraftAct::Wear { piece, on: true })));
        g.walk(tree.x - 3000, tree.z);
        chop(&mut g, tree, 0);
        let mut steps = 0;
        while g.w.felled_around(tree, 1000).count() == 0 {
            g.run(1);
            steps += 1;
            assert!(steps < 60 * SECOND);
        }
        steps
    };
    for own in [true, false] {
        assert_eq!(fells(true, own), fells(false, own), "own: {own}");
    }
}

#[test]
fn a_scythe_gets_into_its_swing_and_loses_it_again() {
    let (mut g, ..) = land(crop);
    make(&mut g, ["scythe", "metal_iron", "haft_iron", "bare"]);
    let first = mine(&mut g, "flax", 10);
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(again.sections(), g.w.sections(), "in full swing");
    g.run(30 * SECOND);
    let had = g.has("flax");
    g.run(10 * SECOND);
    let swinging = g.has("flax") - had;
    assert!(swinging > first * 3 / 2, "{swinging} after {first}");
    let at = g.pos();
    g.walk(at.x + 3000, at.z);
    g.run(8 * SECOND);
    let rested = mine(&mut g, "flax", 10);
    assert!(rested <= first + 1, "{rested} after {first}");

    // a sickle is quick from the start, and slower than a scythe in the end
    let (mut g, ..) = land(crop);
    make(&mut g, ["reaping_head", "metal_iron", "haft_iron", "bare"]);
    let sickle = mine(&mut g, "flax", 10);
    assert!(first < sickle && sickle < swinging, "{first} {sickle} {swinging}");
}

#[test]
fn a_feather_pick_finds_what_hides_in_the_seam() {
    let (mut g, ..) = land(|c| {
        c.balance.insert("tool_over_pct".into(), 50);
        c.balance.insert("gear_wear_pick".into(), 500);
    });
    make(&mut g, ["feather", "metal_sky", "haft_steel", "bare"]);
    let ore = mine(&mut g, "iron_ore", 200);
    let found = g.has("sky_iron");
    assert!(ore > 400 && (ore / 48..ore / 12).contains(&found), "{found} in {ore}");
    g.assert_balanced();
}

#[test]
fn a_spade_makes_bricks_of_clay_and_hands_still_dig() {
    let (mut g, ..) = land(|_| {});
    let by_hand = mine(&mut g, "clay", 12);
    assert_eq!((by_hand, held(&g)), (12, None));
    make(&mut g, ["slane", "metal_steel", "haft_iron", "bare"]);
    let left = mine(&mut g, "clay", 12);
    assert!(g.has("wet_brick") >= 12 && left <= 2, "{} {left}", g.has("wet_brick"));
    g.assert_balanced();
}

#[test]
fn the_tool_for_it_comes_into_the_hand_and_the_chosen_one_goes_first() {
    let (mut g, tree, rock) = land(|_| {});
    let fast = make(&mut g, ["felling", "metal_steel", "haft_iron", "bare"]);
    let pick = make(&mut g, ["mining", "metal_iron", "haft_iron", "bare"]);
    assert_eq!(held(&g), Some(pick), "whoever makes one holds it");
    chop(&mut g, tree, 1);
    assert_eq!(held(&g), Some(fast));
    let split = make(&mut g, ["splitting", "metal_iron", "haft_iron", "bare"]);
    chop(&mut g, rock, 1);
    assert_eq!(held(&g), Some(pick));
    chop(&mut g, tree, 1);
    assert_eq!(held(&g), Some(split), "the axe that was made last, although it is slower");
    chop(&mut g, rock, 1);
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(again.sections(), g.w.sections(), "which one is chosen is saved");

    // Laid aside, also while another tool is in the hand, the faster one comes again.
    g.act(craft(CraftAct::Wear { piece: split, on: false }));
    assert_eq!(held(&g), Some(pick));
    assert_eq!(g.attempt(craft(CraftAct::Wear { piece: split, on: false })), Err(Refusal::Invalid {}));
    chop(&mut g, tree, 1);
    assert_eq!(held(&g), Some(fast));
    g.act(craft(CraftAct::Wear { piece: split, on: true }));
    chop(&mut g, tree, 1);
    assert_eq!(held(&g), Some(split));

    // Four of a kind have room, one for every head, and none of them goes to make room.
    for head in ["hewing", "notching"] {
        make(&mut g, [head, "metal_iron", "haft_iron", "bare"]);
    }
    let (item, base) = tool(g.w.content(), ["felling", "metal_steel", "haft_iron", "bind_rope"]);
    g.conjure(&["steel_bar", "iron_bar", "rope"]);
    let fifth = craft(CraftAct::Make { item, base, parts: vec![], work: WELL });
    assert_eq!(g.attempt(fifth), Err(Refusal::NoRoom {}));
}

#[test]
fn other_parts_go_into_a_tool_for_what_is_new() {
    let (mut g, _, rock) = land(|_| {});
    let tag = make(&mut g, ["mining", "metal_iron", "haft_iron", "bare"]);
    chop(&mut g, rock, 8);
    let habits = piece(&g, tag).works.past.habits;
    assert!(habits[0].1 > 5, "{habits:?}");
    g.conjure(&["steel_bar", "plank", "rope"]);
    let had = ["steel_bar", "plank", "rope", "iron_bar"].map(|i| g.has(i));
    let refit = |g: &mut Game, tag: u16, names: [&str; 4]| {
        let (_, base) = tool(g.w.content(), names);
        g.attempt(craft(CraftAct::Refit { piece: tag, base, work: WELL }))
    };
    refit(&mut g, tag, ["breaking", "metal_steel", "haft_iron", "bind_rope"]).unwrap();
    let now = ["steel_bar", "plank", "rope", "iron_bar"].map(|i| g.has(i));
    assert_eq!([had[0] - now[0], had[1] - now[1], had[2] - now[2], had[3] - now[3]], [6, 0, 1, 0]);
    assert_eq!((piece(&g, tag).works.past.habits, held(&g)), (habits, Some(tag)), "it remembers");

    // A new haft leaves the head as worn as it is; a new head is whole.
    chop(&mut g, rock, 1);
    let ore = mine(&mut g, "limestone", 60);
    let worn = piece(&g, tag).left;
    assert!(ore > 40 && worn < 495, "{ore} {worn}");
    refit(&mut g, tag, ["breaking", "metal_steel", "haft_oak", "bind_rope"]).unwrap();
    assert_eq!(piece(&g, tag).left, worn);
    refit(&mut g, tag, ["mining", "metal_steel", "haft_oak", "bind_rope"]).unwrap();
    assert!(piece(&g, tag).left > worn);

    let same = refit(&mut g, tag, ["mining", "metal_steel", "haft_oak", "bind_rope"]);
    assert_eq!(same, Err(Refusal::Invalid {}));
    assert_eq!(refit(&mut g, tag + 40, ["mining", "metal_iron", "haft_oak", "bare"]), Err(Refusal::NoSuchThing {}));
    let nothing = craft(CraftAct::Refit { piece: tag, base: 5, work: WELL });
    assert_eq!(g.attempt(nothing), Err(Refusal::Invalid {}), "a pick has no such head");
    let gold = refit(&mut g, tag, ["mining", "metal_gold", "haft_oak", "bind_rope"]);
    assert!(matches!(gold, Err(Refusal::NotEnoughItems {})), "{gold:?}");
    g.assert_balanced();
}

#[test]
fn no_tool_goes_to_make_room_and_the_chosen_one_comes_home() {
    let (mut g, tree, _) = land(|_| {});
    let plain = make(&mut g, ["felling", "metal_iron", "haft_oak", "bare"]);
    make(&mut g, ["felling", "metal_steel", "haft_iron", "bare"]);
    make(&mut g, ["notching", "metal_iron", "haft_iron", "bare"]);
    let split = make(&mut g, ["splitting", "metal_iron", "haft_iron", "bare"]);
    let (item, base) = tool(g.w.content(), ["hewing", "metal_iron", "haft_iron", "bare"]);
    g.conjure(&["iron_bar"]);
    let fifth = craft(CraftAct::Make { item, base, parts: vec![], work: WELL });
    assert_eq!(g.attempt(fifth), Err(Refusal::NoRoom {}));
    assert_eq!(piece(&g, plain).parts, 0);

    // It goes along in the hand, and at home it still goes before the faster one.
    let (me, home) = (g.me, g.w.pieces(g.me).len());
    let server = |g: &mut Game, command| act(&mut g.w, &Command::Server { command }).unwrap();
    server(&mut g, ServerCommand::Depart { player: me, home: 1, host: 2 });
    let away = g.w.trips().unwrap().away(me).unwrap();
    let (trip, goods) = (away.trip, away.goods.clone());
    let pieces = g.w.taken_pieces(trip).to_vec();
    assert_eq!((pieces.len(), g.w.pieces(me).len()), (1, home - 1));
    loaded(&g.w, &g.w.sections()).unwrap();
    server(&mut g, ServerCommand::CarryPieces { trip, pieces });
    server(&mut g, ServerCommand::TripEnded { trip, goods });
    act(&mut g.w, &join("Ada", 0)).unwrap();
    assert_eq!(held(&g), Some(split));
    make(&mut g, ["mining", "metal_iron", "haft_iron", "bare"]);
    chop(&mut g, tree, 1);
    assert_eq!(held(&g), Some(split));
}

#[test]
fn a_plain_tool_comes_from_the_factory_or_of_its_parts() {
    let (mut g, _, _) = land(|_| {});
    let plain = ["mining", "metal_iron", "haft_oak", "bare"];
    let (item, base) = tool(g.w.content(), plain);
    assert_eq!(base, 0);
    let make_it = craft(CraftAct::Make { item, base, parts: vec![], work: WELL });
    g.conjure(&["iron_bar", "plank"]);
    let had = ["iron_bar", "plank"].map(|i| g.has(i));
    g.act(make_it.clone());
    assert_eq!(["iron_bar", "plank"].map(|i| g.has(i)), [had[0] - 4, had[1] - 1]);
    make(&mut g, plain);
    assert_eq!(["iron_bar", "plank"].map(|i| g.has(i)), [had[0] - 4, had[1] - 1], "one out of the bag");
    assert_eq!(g.w.pieces(g.me).len(), 2);
    g.assert_balanced();
}

#[test]
fn later_parts_wait_for_their_stage() {
    let (mut g, ..) = land(|c| {
        let last = tool_part(&real_content(), "metal_sky").stage;
        c.tool_parts.iter_mut().filter(|p| p.id == "metal_sky").for_each(|p| p.stage = last);
    });
    g.conjure(&["sky_steel", "plank", "iron_bar"]);
    let (item, base) = tool(g.w.content(), ["mining", "metal_sky", "haft_oak", "bare"]);
    let sky = craft(CraftAct::Make { item, base, parts: vec![], work: WELL });
    assert_eq!(g.attempt(sky), Err(Refusal::NotUnlocked {}));
    let tag = make(&mut g, ["mining", "metal_iron", "haft_iron", "bare"]);
    let refit = craft(CraftAct::Refit { piece: tag, base, work: WELL });
    assert_eq!(g.attempt(refit), Err(Refusal::NotUnlocked {}));
}

#[test]
fn tools_wear_by_what_they_are_of() {
    let lasts = |metal: &str| {
        let (mut g, ..) = land(|c| _ = c.balance.insert("gear_wear_pick".into(), 8));
        make(&mut g, ["mining", metal, "haft_oak", "bare"]);
        mine(&mut g, "limestone", 1);
        let mut got = 0;
        while !g.w.pieces(g.me).is_empty() {
            g.run(SECOND);
            got += 1;
            assert!(got < 400, "{metal} never breaks");
        }
        g.has("limestone")
    };
    // by hand it goes on without, but only loose stones come off
    let (copper, bronze) = (lasts("metal_copper"), lasts("metal_bronze"));
    assert!(copper > 8 && bronze > copper * 2, "{copper} {bronze}");
}
