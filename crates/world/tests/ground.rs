//! What teams know of the ground: veins that are found by walking past, the rod of a prospector, and lodes.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_content::{Ability, ItemId};

const PROSPECTORS: Guild = Guild::Prospectors {};

fn listen() -> PlayerCommand {
    PlayerCommand::Ground { act: GroundAct::Listen {} }
}

fn seek(ore: Option<ItemId>) -> PlayerCommand {
    PlayerCommand::Ground { act: GroundAct::Seek { ore } }
}

fn flat(a: Pos, b: Pos) -> u64 {
    Pos { y: b.y, ..a }.distance(b)
}

/// The first work of the prospectors also teaches to hear what lies deep, and costs next to nothing.
fn prospector() -> Game {
    let mut c = easy_content(true);
    c.balance.insert("raise_by_hand".into(), 1);
    all_tool_parts(&mut c);
    let guild = c.guilds.iter_mut().find(|g| g.guild == PROSPECTORS).unwrap();
    guild.works[0].gift.ability = Some(Ability::DeepEar);
    guild.works[0].price.truncate(1);
    let mut g = Game::new(c);
    g.act(PlayerCommand::ChooseGuild { guild: PROSPECTORS });
    g
}

/// Listens, and gives what the rod said.
fn hears(g: &mut Game) -> Reading {
    g.act(listen());
    assert!(g.w.listens(g.me).is_some());
    g.w.take_events();
    g.run(4 * STEPS_PER_SECOND as u32);
    assert_eq!(g.w.listens(g.me), None);
    let said = |e| if let Event::Listened { reading, .. } = e { Some(reading) } else { None };
    g.w.take_events().into_iter().find_map(said).unwrap()
}

fn known(g: &Game, team: u16) -> Vec<DepositId> {
    g.w.team_ground(TeamId(team)).map_or(vec![], |t| t.veins.keys().copied().collect())
}

fn site_of(g: &Game, vein: DepositId) -> SiteId {
    g.w.map().deposit(vein).unwrap().site
}

#[test]
fn who_walks_past_a_vein_puts_it_on_the_map_of_the_team() {
    let mut g = Game::new(easy_content(true));
    g.join("Bob", 1);
    g.run(120);
    let (ours, theirs) = (known(&g, 0), known(&g, 1));
    assert!(!ours.is_empty() && ours.iter().all(|v| site_of(&g, *v) == SiteId(0)), "home is known: {ours:?}");
    assert!(!theirs.is_empty() && theirs.iter().all(|v| site_of(&g, *v) == SiteId(1)), "{theirs:?}");
    assert!(g.w.team_ground(TeamId(0)).unwrap().veins.values().all(|rich| *rich));

    // The nearest one of the other site that lies in the ground: a grove is seen from farther off.
    let (vein, at) = {
        let (map, c) = (g.w.map().clone(), g.w.content().clone());
        let hidden = |r| c.resource(r).unwrap().seen_m == 35;
        let far = map.deposits().filter(|(_, d)| d.site == SiteId(1) && hidden(d.resource)).map(|(id, d)| (id, d.pos));
        far.min_by_key(|(_, p)| flat(*p, g.pos())).unwrap()
    };
    let before = g.w.learner(g.me).map_or(0, |l| l.practice[4]);
    g.walk(at.x - 60_000, at.z);
    assert!(!known(&g, 0).contains(&vein), "60 m are too far");
    g.walk(at.x - 25_000, at.z);
    g.run(60);
    assert_eq!(g.w.team_ground(TeamId(0)).unwrap().veins.get(&vein), Some(&false), "found, but how rich is it?");
    g.walk(at.x - 4_000, at.z);
    g.run(60);
    assert_eq!(g.w.team_ground(TeamId(0)).unwrap().veins.get(&vein), Some(&true));
    assert_eq!(known(&g, 1), theirs, "the other team hears nothing of it");
    let after = g.w.learner(g.me).map_or(0, |l| l.practice[4]);
    assert!(after > before, "it is practice in exploring for whoever found it");

    // The same after a save.
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(again.team_ground(TeamId(0)), g.w.team_ground(TeamId(0)));
}

#[test]
fn a_world_from_before_knows_every_vein() {
    let g = {
        let mut g = Game::new(easy_content(true));
        g.run(60);
        g
    };
    let mut old = g.w.sections();
    let all = old.len();
    old.retain(|s| s.id != 78);
    assert_eq!(old.len() + 1, all);
    let again = loaded(&g.w, &old).unwrap();
    let ground = again.team_ground(TeamId(0)).unwrap();
    assert_eq!(ground.veins.len(), g.w.map().deposits().filter(|(_, d)| g.w.map().storey(d.pos) == 0).count());
}

#[test]
fn a_rod_answers_only_to_prospectors_who_stand_still() {
    let mut g = Game::new(easy_content(true));
    g.conjure(&["hazel_rod"]);
    assert_eq!(g.attempt(listen()), Err(Refusal::NotPossibleHere {}), "a branch, nothing more");
    g.act(PlayerCommand::ChooseGuild { guild: PROSPECTORS });
    let tin = g.item("tin_ore");
    g.act(seek(Some(tin)));
    assert_eq!(g.attempt(listen()), Err(Refusal::NotUnlocked {}), "hazel doesn't hear tin");
    g.act(seek(None));
    g.act(listen());
    assert_eq!(g.attempt(listen()), Err(Refusal::Busy {}));
    let from = g.pos();
    g.walk(from.x + 5_000, from.z);
    g.run(4 * STEPS_PER_SECOND as u32);
    assert!(g.w.team_ground(TeamId(0)).unwrap().heard.is_empty(), "whoever walks off hears nothing");
    let stranger = g.join("Bob", 0);
    assert_eq!(g.try_as(stranger, listen()), Err(Refusal::NotPossibleHere {}));
}

#[test]
fn three_rings_show_where_a_vein_lies() {
    let mut g = prospector();
    g.conjure(&["copper_rod"]);
    // Only what lies at the other site is unknown.
    let iron = g.item("iron_ore");
    g.act(seek(Some(iron)));
    let map = g.w.map().clone();
    let (vein, at) = {
        let c = g.w.content();
        let fits = |d: &ff_terrain::OrePlace| c.resource(d.resource).unwrap().item == iron && d.site == SiteId(1);
        let mut all = map.deposits().filter(|(_, d)| fits(d)).map(|(id, d)| (id, d.pos));
        all.next().unwrap()
    };
    // The site north of its row is the vein's, the walk stays 70 m away from it.
    let mut places = vec![];
    for (x, z) in [(-100_000, 0), (-10_000, -90_000), (0, 30_000)] {
        let spot = Pos::new(at.x + x, 0, at.z + z);
        if spot.x.abs() < 240_000 && spot.z.abs() < 240_000 {
            places.push(spot);
        }
    }
    let mut readings = vec![];
    for spot in &places {
        g.walk(spot.x, spot.z);
        if known(&g, 0).contains(&vein) {
            break;
        }
        let r = hears(&mut g);
        let far = flat(at, g.pos());
        assert!(!r.is_quiet() && u64::from(r.near_mm) <= far && far <= u64::from(r.far_mm), "{far} is in {r:?}");
        readings.push(r);
    }
    assert!(readings.len() >= 2, "{readings:?}");
    assert!(known(&g, 0).contains(&vein), "it is on the map: {readings:?}");
    let own = g.w.team_ground(TeamId(0)).unwrap();
    assert!(own.heard.iter().all(|h| h.of != Some(ff_world::Under::Vein { vein })), "its rings are of no more use");
}

#[test]
fn a_lode_is_there_only_for_the_team_that_found_it() {
    let mut g = prospector();
    g.conjure(&["star_rod"]);
    g.run(60);
    let lodes: Vec<_> = (0..).map_while(|n| g.w.lode(n).cloned()).collect();
    assert!(!lodes.is_empty(), "the ground has room for one");
    for (n, d) in lodes.iter().enumerate() {
        assert!((300..=400).contains(&d.purity_pct), "{d:?}");
        let others = lodes.iter().enumerate().filter(|(m, _)| *m != n).map(|(_, o)| o.pos);
        let veins = g.w.map().deposits().map(|(_, v)| v.pos);
        assert!(others.chain(veins).all(|p| flat(p, d.pos) >= 60_000), "{d:?} lies by itself");
    }
    let mine = |g: &mut Game, d: &ff_terrain::OrePlace| {
        g.walk(d.pos.x - 9_000, d.pos.z);
        let machine = "mine_head_2";
        g.try_place(machine, d.pos.x, d.pos.z, 0)
    };
    let d = lodes[0].clone();
    assert_eq!(mine(&mut g, &d), Err(Refusal::NotPossibleHere {}), "nobody knows of anything there");
    // Without the ear for it the rod says nothing of what lies deep.
    let item = g.w.content().resource(d.resource).unwrap().item;
    g.act(seek(Some(item)));
    assert!(!hears(&mut g).deep);
    let c = g.w.content().clone();
    let head = c.machines.iter().find(|m| m.id == "mine_head_2").unwrap();
    for (good, n) in c.guild(PROSPECTORS).unwrap().work(1, 1).unwrap().price.iter().chain(&head.build_cost) {
        let id = &c.item(*good).unwrap().id;
        while g.has(id) < *n {
            g.conjure(&[id]);
        }
    }
    g.act(PlayerCommand::Guild { act: GuildAct::Work { guild: PROSPECTORS, rank: 1, pick: 1 } });
    // Right above it one time is enough.
    let r = hears(&mut g);
    assert!(r.deep, "{r:?}");
    assert_eq!(g.w.team_ground(TeamId(0)).unwrap().lodes.len(), 1);
    let head = mine(&mut g, &d).unwrap();
    assert!(g.w.building().get(head).is_some());

    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(again.team_ground(TeamId(0)), g.w.team_ground(TeamId(0)));
    assert_eq!(again.lode(0), Some(&d));
}

/// Makes a rod of its own from these parts, and lays the others aside.
fn tuned(g: &mut Game, names: [&str; 4]) -> u16 {
    let (item, base) = tool(g.w.content(), names);
    let cost = g.w.content().made(item, base).unwrap().cost();
    for (item, _) in cost {
        let id = g.w.content().item(item).unwrap().id.clone();
        g.conjure(&[&id]);
    }
    let make = CraftAct::Make { item, base, parts: vec![], work: [85, 128, 128, 128, 128, 128] };
    g.act(PlayerCommand::Gear { act: GearAct::Craft { act: make } });
    g.w.pieces(g.me).last().unwrap().works.tag
}

/// How many blows older a rod is after so many answers.
fn wears(g: &mut Game, names: [&str; 4], answers: u32) -> u16 {
    let tag = tuned(g, names);
    let left = |g: &Game| g.w.pieces(g.me).iter().find(|p| p.works.tag == tag).unwrap().left;
    let new = left(g);
    for _ in 0..answers {
        g.act(listen());
        while g.w.listens(g.me).is_some() {
            g.run(1);
        }
    }
    new - left(g)
}

#[test]
fn soft_tips_wear_off_sooner_and_nobody_changes_the_rod_halfway() {
    let mut g = prospector();
    g.walk(0, 30_000);
    let iron = wears(&mut g, ["forked", "metal_iron", "haft_oak", "bare"], 10);
    let gold = wears(&mut g, ["forked", "metal_gold", "haft_oak", "bare"], 10);
    assert_eq!(iron, 10);
    assert!((22..=28).contains(&gold), "{gold}");

    // Begun with a quick rod, no answer comes with the ring of a slow one.
    let quick = tuned(&mut g, ["forked", "metal_copper", "haft_oak", "bare"]);
    let fine = tuned(&mut g, ["pendulum", "metal_copper", "haft_oak", "bare"]);
    let wear = |piece| PlayerCommand::Gear { act: GearAct::Craft { act: CraftAct::Wear { piece, on: true } } };
    g.act(wear(quick));
    g.act(listen());
    g.act(wear(fine));
    assert_eq!(g.w.listens(g.me), None);
    g.act(wear(quick));
    g.act(listen());
    g.act(PlayerCommand::StopCrafting {});
    assert!(g.w.listens(g.me).is_some(), "anything else may go on");
}

#[test]
fn a_rod_from_parts_hears_by_its_head_and_its_metal() {
    let mut g = prospector();
    let [iron, copper] = ["iron_ore", "copper_ore"].map(|i| g.item(i));
    g.walk(0, 30_000);

    // A needle hears what its tip calls, and says of each of these alone that it isn't near.
    tuned(&mut g, ["needle", "metal_copper", "haft_iron", "bare"]);
    g.act(seek(Some(iron)));
    assert_eq!(g.attempt(listen()), Err(Refusal::NotUnlocked {}));
    g.act(seek(None));
    let r = hears(&mut g);
    assert!(r.ore.is_some() || !r.is_quiet(), "{r:?}");
    g.act(seek(Some(copper)));
    hears(&mut g);
    let far = |g: &mut Game| {
        let heard = &g.w.team_ground(TeamId(0)).unwrap().heard;
        heard.iter().map(|h| h.reading.far_mm).max().unwrap()
    };
    let needle = far(&mut g);

    // A pendulum takes twice as long, and its ring is half as wide.
    g.act(seek(Some(iron)));
    let mut widths = vec![];
    for (head, seconds) in [("forked", 4), ("pendulum", 8)] {
        let tag = tuned(&mut g, [head, "metal_copper", "haft_oak", "bare"]);
        g.act(listen());
        g.run(seconds * STEPS_PER_SECOND as u32 / 2);
        assert!(g.w.listens(g.me).is_some(), "{head} still swings");
        g.w.take_events();
        g.run(seconds * STEPS_PER_SECOND as u32 / 2);
        let said = |e| if let Event::Listened { reading, .. } = e { Some(reading) } else { None };
        let r = g.w.take_events().into_iter().find_map(said).unwrap();
        assert!(!r.is_quiet(), "{r:?}");
        widths.push((r.far_mm - r.near_mm, r.far_mm));
        let on = g.w.wears(g.me).into_iter().find(|(place, _)| *place == 8).unwrap().1;
        assert!(on.works.tag == tag && on.works.past.habits[0].1 > 0, "it is in the hand and gets used to it");
    }
    let [(fork, at), (swing, _)] = widths[..] else { panic!() };
    assert!(swing * 10 < fork * 7, "{widths:?}");
    assert!(u64::from(needle) > 0 && at > 0);

    // What it is of wears off.
    let tag = g.w.pieces(g.me).last().unwrap().works.tag;
    let left = |g: &Game| g.w.pieces(g.me).iter().find(|p| p.works.tag == tag).unwrap().left;
    let new = left(&g);
    for _ in 0..12 {
        g.act(listen());
        g.run(8 * STEPS_PER_SECOND as u32);
    }
    assert!(left(&g) < new, "{new}");
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(again.sections(), g.w.sections());
    g.assert_balanced();
}
