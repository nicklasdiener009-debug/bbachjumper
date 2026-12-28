//! A guild for each player: who may join, what takes on the craft and what it gives. The second guild, the master works,
//! the hand lent to a machine and how machines are refined.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND, STEPS_PER_TICK};
use ff_content::{Ability, Craft, Lines, Marks};

const SMITHS: Guild = Guild::Smiths {};
const WEAVERS: Guild = Guild::Weavers {};
const CARTERS: Guild = Guild::Carters {};

fn join_guild(guild: Guild) -> PlayerCommand {
    PlayerCommand::ChooseGuild { guild }
}

fn work(guild: Guild, rank: u8, pick: u8) -> PlayerCommand {
    PlayerCommand::Guild { act: GuildAct::Work { guild, rank, pick } }
}

fn side(guild: Option<Guild>) -> PlayerCommand {
    PlayerCommand::Guild { act: GuildAct::Side { guild } }
}

fn lend(machine: EntityId) -> PlayerCommand {
    PlayerCommand::Guild { act: GuildAct::LendHand { machine } }
}

fn marks(picks: &[u8]) -> Marks {
    (1..).zip(picks).fold(Marks::default(), |m, (rank, pick)| m.with(rank, *pick).unwrap())
}

/// Gets what a master work takes, and makes it.
fn makes(g: &mut Game, guild: Guild, rank: u8, pick: u8) {
    let c = g.w.content().clone();
    let price = &c.guild(guild).unwrap().work(rank, pick).unwrap().price;
    for (item, n) in price {
        let id = &c.item(*item).unwrap().id;
        while g.has(id) < *n {
            g.conjure(&[id]);
        }
    }
    let before: Vec<u32> = price.iter().map(|(i, _)| g.has(&c.item(*i).unwrap().id)).collect();
    g.act(work(guild, rank, pick));
    for ((item, n), had) in price.iter().zip(before) {
        assert_eq!(g.has(&c.item(*item).unwrap().id), had - n, "it takes its goods");
    }
}

/// Everything is raised with one press and by bare hands.
fn quick_building() -> ff_content::Content {
    let mut content = easy_content(true);
    content.balance.insert("raise_by_hand".into(), 1);
    // The goods for all works would not fit in one bag.
    content.guilds.iter_mut().flat_map(|g| &mut g.works).for_each(|w| w.price.truncate(1));
    content
}

/// The copies that clients keep hear of what the last command changed, and stay equal.
fn follows(g: &mut Game, command: PlayerCommand) {
    let mut mirror = Mirror::new(&g.w);
    g.run(1);
    g.w.take_changes();
    mirror.start(&g.w);
    g.act(command);
    let at_once = g.w.take_changes();
    let some = at_once.len();
    mirror.follow(&g.w, at_once);
    g.run(200);
    let later = g.w.take_changes();
    assert!(some + later.len() > 0);
    mirror.follow(&g.w, later);
}

fn second_stage(g: &mut Game) {
    stage(g, 2);
}

/// Delivers until the team is in this stage.
fn stage(g: &mut Game, order: u32) {
    let c = g.w.content().clone();
    while c.stage(g.w.progress().team(TeamId(0)).unwrap().stage()).unwrap().order < order {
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
    g.act(join_guild(WEAVERS));
    g.act(join_guild(SMITHS));
    assert_eq!(g.w.guild_of(g.me), Some(SMITHS), "in the first stage everybody may try them all");
    second_stage(&mut g);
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
    let mut g = Game::new(quick_building());
    second_stage(&mut g);
    let bea = g.join("Bea", 0);
    g.act(join_guild(SMITHS));
    g.try_as(bea, join_guild(WEAVERS)).unwrap();
    g.conjure(&["plank", "iron_strap", "limestone", "timber_frame", "pulley", "peg"]);
    let (x, z) = (g.pos().x, g.pos().z);
    let hearth = g.place("hearth", x - 7000, z, 0);
    let shed = g.place("weaving_shed", x + 9000, z, 0);
    let craft = |g: &Game, e| g.w.factory().craft(e).map(|(c, _)| c.guild);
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
    let plain = |guild, maker| Some((Craft { guild, marks: Marks::default() }, Some(maker)));
    assert_eq!((back.factory().craft(hearth), back.factory().craft(shed)), (plain(SMITHS, g.me), plain(WEAVERS, bea)));
}

#[test]
fn a_world_without_guilds_is_saved_as_before() {
    let mut g = Game::new(easy_content(true));
    g.run(5);
    assert!(g.w.sections().iter().all(|s| s.id != 16 && s.id != 77));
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

/// Two players: what one of them makes shows on their machines wherever they stand, and on nobody else's.
#[test]
fn a_master_work_changes_every_machine_of_its_maker() {
    let mut g = Game::new(quick_building());
    let bea = g.join("Bea", 0);
    g.act(join_guild(SMITHS));
    g.try_as(bea, join_guild(SMITHS)).unwrap();
    g.conjure(&["limestone", "plank", "iron_strap", "timber_frame", "peg"]);
    let (x, z) = (g.pos().x, g.pos().z);
    let (mine, hers) = (g.place("hearth", x - 7000, z, 0), g.place("hearth", x + 9000, z, 0));
    let bars = g.recipe("iron_bar");
    let carries = |g: &Game, e| g.w.factory().craft(e).unwrap();
    g.try_as(bea, PlayerCommand::SetRecipe { entity: hers, recipe: Some(bars) }).unwrap();
    assert_eq!(carries(&g, hers).1, Some(bea));

    // One after the other, each in its stage.
    assert_eq!(g.attempt(work(SMITHS, 2, 1)), Err(Refusal::NotUnlocked {}));
    assert_eq!(g.attempt(work(WEAVERS, 1, 1)), Err(Refusal::NotPossibleHere {}));
    assert_eq!(g.attempt(work(SMITHS, 1, 4)), Err(Refusal::NoSuchThing {}));
    assert_eq!(g.attempt(work(SMITHS, 1, 2)), Err(Refusal::NotEnoughItems {}));
    makes(&mut g, SMITHS, 1, 1);
    let of = |guild, picks: &[u8]| Craft { guild, marks: marks(picks) };
    assert_eq!((carries(&g, mine).0, carries(&g, hers).0), (of(SMITHS, &[1]), of(SMITHS, &[])));
    assert_eq!(g.attempt(work(SMITHS, 1, 1)), Err(Refusal::Invalid {}));
    makes(&mut g, SMITHS, 1, 2);
    assert_eq!(carries(&g, mine).0, of(SMITHS, &[2]));
    // What was made once stays theirs, also in another guild.
    follows(&mut g, work(SMITHS, 1, 1));
    g.act(join_guild(WEAVERS));
    assert_eq!(carries(&g, mine).0, of(SMITHS, &[1]));
    g.act(join_guild(SMITHS));
    second_stage(&mut g);
    makes(&mut g, SMITHS, 2, 3);
    assert_eq!(carries(&g, mine).0, of(SMITHS, &[1, 3]));
    let steel = g.recipe("steel_bar");
    assert!(g.w.able(g.me, Ability::KeepFlaw) && !g.w.able(bea, Ability::KeepFlaw));
    g.conjure(&["iron_bar", "charcoal", "coke", "pig_iron", "limestone"]);
    assert_eq!(g.attempt(PlayerCommand::CraftByHand { recipe: steel, times: 1 }).err(), None);
    assert_eq!(g.attempt(join_guild(WEAVERS)), Err(Refusal::Busy {}), "first they finish what only a smith can");
    // The work of a lesser hand doesn't replace a better one.
    g.try_as(bea, PlayerCommand::SetRecipe { entity: mine, recipe: Some(bars) }).unwrap();
    assert_eq!(carries(&g, mine), (of(SMITHS, &[1, 3]), Some(g.me)));
    g.act(PlayerCommand::SetRecipe { entity: hers, recipe: None });
    assert_eq!(carries(&g, hers), (of(SMITHS, &[1, 3]), Some(g.me)));
    g.assert_balanced();
    let saved = g.w.sections();
    let back = loaded(&g.w, &saved).unwrap();
    assert!(back.sections() == saved);
    assert_eq!(back.calling(g.me), g.w.calling(g.me));
    assert_eq!(back.knack(g.me), g.w.knack(g.me));
}

#[test]
fn a_second_guild_counts_to_the_third_rank() {
    let mut g = Game::new(quick_building());
    assert_eq!(g.attempt(side(Some(SMITHS))), Err(Refusal::NotPossibleHere {}), "a first one comes before it");
    g.act(join_guild(CARTERS));
    assert_eq!(g.attempt(side(Some(CARTERS))), Err(Refusal::Invalid {}));
    // Whoever is alone has one from the start.
    g.act(side(Some(SMITHS)));
    g.act(side(None));
    let bea = g.join("Bea", 0);
    assert_eq!(g.attempt(side(Some(SMITHS))), Err(Refusal::NotUnlocked {}));
    stage(&mut g, 4);
    // Only the first one was free, and letting go of it doesn't make the next one free.
    assert_eq!(g.attempt(side(Some(SMITHS))), Err(Refusal::NotEnoughItems {}));
    g.conjure(&["steel_plate", "gear_pair", "braced_frame"]);
    g.act(side(Some(SMITHS)));
    for rank in 1..=3 {
        makes(&mut g, SMITHS, rank, 1);
    }
    assert_eq!(g.attempt(work(SMITHS, 4, 1)), Err(Refusal::NotUnlocked {}));
    g.conjure(&["limestone", "plank", "iron_strap", "timber_frame", "peg"]);
    let (x, z) = (g.pos().x, g.pos().z);
    let hearth = g.place("hearth", x - 7000, z, 0);
    let carries = |g: &Game| g.w.factory().craft(hearth).unwrap();
    assert_eq!(carries(&g), (Craft { guild: SMITHS, marks: marks(&[1, 1, 1]) }, Some(g.me)));
    // The two change places, and the main one goes on to the fourth rank.
    g.conjure(&["steel_plate", "gear_pair", "braced_frame"]);
    g.act(join_guild(SMITHS));
    assert_eq!(g.w.calling(g.me).unwrap().side, Some(CARTERS));
    makes(&mut g, SMITHS, 4, 2);
    assert_eq!(carries(&g).0.marks, marks(&[1, 1, 1, 2]));
    // At the side again it takes nothing away from what stands.
    g.conjure(&["steel_plate", "gear_pair", "braced_frame"]);
    g.act(join_guild(CARTERS));
    makes(&mut g, SMITHS, 1, 2);
    assert_eq!(carries(&g).0.marks, marks(&[2, 1, 1, 2]));
    // Nor does the hand of the same player, once they are of another guild with less to show for it.
    let smiths = carries(&g);
    g.act(PlayerCommand::SetSpeed { entity: hearth, speed: 50 });
    assert_eq!(carries(&g), smiths);
    assert_eq!(g.w.calling(bea), None);
    g.assert_balanced();
}

/// Two players: a hand makes a machine faster for a while. Not two at once, and then it rests.
#[test]
fn a_hand_lent_to_a_machine_makes_it_faster_for_a_while() {
    let mut g = Game::new(quick_building());
    let (bea, foe) = (g.join("Bea", 0), g.join("Cid", 1));
    g.conjure(&["limestone", "plank", "iron_strap", "timber_frame", "peg"]);
    let (x, z) = (g.pos().x, g.pos().z);
    let hearth = g.place("hearth", x + 4000, z, 0);
    assert_eq!(g.attempt(lend(hearth)), Err(Refusal::NotPossibleHere {}), "it is nobody's craft");
    g.act(join_guild(SMITHS));
    g.try_as(bea, join_guild(SMITHS)).unwrap();
    g.try_as(foe, join_guild(SMITHS)).unwrap();
    assert_eq!(g.try_as(foe, lend(hearth)), Err(Refusal::NotYours {}));
    let second = STEPS_PER_SECOND as u32;
    let aid = |g: &Game| g.w.factory().aid(hearth).unwrap().speed;
    g.act(lend(hearth));
    let events = g.w.take_events();
    let told = |e: &Event| matches!(e, Event::HandLent { entity, percent: 25, seconds: 60, .. } if *entity == hearth);
    assert!(events.iter().any(told), "{events:?}");
    assert_eq!(g.attempt(lend(hearth)), Err(Refusal::Busy {}));
    assert_eq!(g.try_as(bea, lend(hearth)), Err(Refusal::Busy {}));
    g.run(3 * second);
    assert_eq!(aid(&g), 25);
    let saved = g.w.sections();
    let mut back = loaded(&g.w, &saved).unwrap();
    assert!(back.sections() == saved);
    g.run(59 * second);
    (0..59 * second).for_each(|_| back.advance());
    assert_eq!(aid(&g), 0);
    assert!(back.sections() == g.w.sections());
    assert_eq!(g.attempt(lend(hearth)), Err(Refusal::Busy {}), "the hands rest");
    g.try_as(bea, lend(hearth)).unwrap();
    g.run(3 * second);
    assert_eq!(aid(&g), 25);
    // With the key for skills, too: it finds the machine by itself.
    g.run(90 * second);
    follows(&mut g, PlayerCommand::UseSkill {});
    g.run(3 * second);
    assert_eq!((aid(&g), g.attempt(PlayerCommand::UseSkill {})), (25, Err(Refusal::NotPossibleHere {})));
}

#[test]
fn a_machine_is_refined_step_by_step() {
    let mut g = Game::new(quick_building());
    let foe = g.join("Cid", 1);
    g.conjure(&["limestone", "plank", "iron_strap", "timber_frame", "peg"]);
    let (x, z) = (g.pos().x, g.pos().z);
    let hearth = g.place("hearth", x + 4000, z, 0);
    let c = g.w.content().clone();
    let id = machine_of(&g.w, hearth).unwrap();
    let points = c.refine_points(id, 0);
    assert_eq!(points, 2);
    let steps = |all: &[(usize, u8)]| all.iter().fold(Lines::default(), |l, (line, n)| l.with(*line, *n).unwrap());
    let refine = |lines| PlayerCommand::Refine { machine: hearth, lines };
    assert_eq!(g.attempt(refine(Lines::default())), Err(Refusal::Invalid {}));
    let price = |from, to| c.refine_cost(id, 0, from, to, 100);
    let (one, two) = (steps(&[(0, 1)]), steps(&[(0, 1), (4, 1)]));
    let (first, second) = (price(Lines::default(), one), price(one, two));
    let stock = |g: &mut Game, price: &ff_content::Amounts| {
        for (item, _) in price {
            g.conjure(&[&c.item(*item).unwrap().id]);
        }
    };
    assert_eq!(g.attempt(refine(one)), Err(Refusal::NotEnoughItems {}));
    stock(&mut g, &first);
    let had: Vec<u32> = first.iter().map(|(i, _)| g.has(&c.item(*i).unwrap().id)).collect();
    g.act(refine(one));
    for ((item, n), had) in first.iter().zip(had) {
        assert_eq!(g.has(&c.item(*item).unwrap().id), had - n);
    }
    stock(&mut g, &second);
    follows(&mut g, refine(two));
    assert_eq!(g.w.factory().lines(hearth), two);
    let three = steps(&[(0, 2), (4, 1)]);
    stock(&mut g, &price(two, three));
    assert_eq!(g.attempt(refine(three)), Err(Refusal::NotUnlocked {}), "this tier takes no more");
    assert_eq!(g.try_as(foe, refine(one)), Err(Refusal::NotYours {}));
    // What is taken out gives nothing back, and makes room for something else.
    g.act(refine(one));
    g.assert_balanced();
    let saved = g.w.sections();
    let back = loaded(&g.w, &saved).unwrap();
    assert!(back.sections() == saved);
    assert_eq!(back.factory().lines(hearth), one);
}

/// What a guild gives with a rest of its own works like the skill of that name, and a grower needs no skill for it.
#[test]
fn a_full_basket_brings_a_whole_armful_and_then_rests() {
    let mut g = Game::new(quick_building());
    let flax = g.item("flax");
    let (deposit, at) = g.deposit(flax).unwrap();
    g.act(join_guild(Guild::Growers {}));
    makes(&mut g, Guild::Growers {}, 1, 2);
    g.walk(at.x, at.z);
    let (had, armful) = (g.has("flax"), g.w.content().balance["skill_armful"] as u32);
    g.act(PlayerCommand::Mine { deposit });
    let mut jumps = 0;
    let mut before = had;
    for _ in 0..600 {
        g.run(1);
        let now = g.has("flax");
        jumps += u32::from(now - before > armful);
        before = now;
    }
    assert_eq!(jumps, 1, "one armful in ten seconds");
    g.assert_balanced();
}
