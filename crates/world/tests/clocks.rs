//! Guild clocks with two players of one team and one of another: mend, choose a bonus,
//! keep a drawing and switch a machine to the recipe it gives.

mod common;

use common::*;
use ff_api::{Axis, Event, PlayerCommand, PlayerId, Refusal, TeamId};
use ff_content::ClockId;
use ff_factory::Aid;
use ff_terrain::{Kind, Land, Map, Pack, Site};
use ff_world::World;
use std::sync::Arc;

fn afford(g: &mut Game, machine: &str) {
    let id = g.w.content().find_machine(machine).unwrap();
    let cost = g.w.content().machine(id).unwrap().build_cost.clone();
    let cost: Vec<String> = cost.iter().map(|(i, _)| g.w.content().item(*i).unwrap().id.clone()).collect();
    g.conjure(&cost.iter().map(String::as_str).collect::<Vec<_>>());
}

#[test]
fn a_mended_clock_gives_an_alternate_recipe_that_a_machine_can_run() {
    let clock = ClockId(0);
    let mut c = easy_content(false);
    for u in &mut c.unlocks {
        // Everything but the drawings from the start, so that their machines can be built.
        if u.how == ff_content::How::Milestone {
            u.how = ff_content::How::Start;
        }
    }
    let spawn = Game::new(c.clone()).pos();
    (c.clocks[0].x, c.clocks[0].z) = (spawn.x, spawn.z);
    c.clocks[0].goods.iter_mut().for_each(|(_, n)| *n = 1);
    let mut g = Game::new(c);
    let bo = g.join("Bo", 0);
    let eve = g.join("Eve", 1);
    let goods = g.w.content().clocks[0].goods.clone();
    let names: Vec<String> = goods.iter().map(|(i, _)| g.w.content().item(*i).unwrap().id.clone()).collect();
    g.conjure(&names.iter().map(String::as_str).collect::<Vec<_>>());
    g.w.take_events();

    let (item, amount) = goods[0];
    let give = PlayerCommand::GiveForClock { clock, bonus: 0, item, amount };
    let far = PlayerCommand::GiveForClock { clock: ClockId(1), bonus: 0, item, amount };
    assert_eq!(g.attempt(far), Err(Refusal::TooFar {}));
    assert_eq!(g.try_as(bo, give.clone()), Err(Refusal::NotEnoughItems {}));
    for &(item, amount) in &goods {
        g.act(PlayerCommand::GiveForClock { clock, bonus: 0, item, amount });
    }
    assert!(g.w.take_events().contains(&Event::ClockChanged { clock }));
    let choices = g.w.progress().drawings(ff_api::TeamId(0), clock).to_vec();
    assert!(!choices.is_empty());
    let keep = PlayerCommand::KeepDrawing { clock, unlock: choices[0] };
    assert_eq!(g.try_as(eve, keep.clone()), Err(Refusal::TooFar {}));
    // The teammate chooses; the recipe is the whole team's.
    g.try_as(bo, keep.clone()).unwrap();
    assert_eq!(g.try_as(bo, keep), Err(Refusal::NotPossibleHere {}));

    let recipe = g.w.content().unlock(choices[0]).unwrap().recipes[0];
    let machine = g.w.content().recipe(recipe).unwrap().machines[0];
    let team = |g: &Game, t| g.w.progress().team(ff_api::TeamId(t)).unwrap().may_make(recipe);
    assert!(team(&g, 0) && !team(&g, 1));
    let name = g.w.content().machine(machine).unwrap().id.clone();
    afford(&mut g, &name);
    let built = g.place(&name, spawn.x + 5000, spawn.z + 5000, 0);
    g.act(PlayerCommand::SetRecipe { entity: built, recipe: Some(recipe) });

    g.act(PlayerCommand::GiveForClock { clock, bonus: 2, item, amount: 0 });
    let news = g.w.progress().clock_looks(g.w.content(), ff_api::TeamId(0));
    assert_eq!((news.len(), news[0].mended, news[0].bonus, news[0].drawings.len()), (1, true, 2, 0));

    // It is all in the save.
    let again = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(again.progress(), g.w.progress());
}

/// Another bonus is paid for, and each does what it says to what stands nearby. A copy of the
/// factories that gets only the changes stays the same.
#[test]
fn each_bonus_acts_on_what_stands_near_the_clock() {
    let clock = ClockId(0);
    let mut c = easy_content(true);
    let spawn = Game::new(c.clone()).pos();
    (c.clocks[0].x, c.clocks[0].z, c.clocks[0].reach_mm) = (spawn.x, spawn.z, 1_000_000);
    c.clocks[0].strength_pct = 20;
    c.balance.insert("clock_new_bonus_pct".into(), 100);
    let paid: Vec<_> = c.clocks[0].goods.clone();
    let mut g = Game::new(c);
    let names: Vec<String> = paid.iter().map(|(i, _)| g.w.content().item(*i).unwrap().id.clone()).collect();
    let fill = |g: &mut Game, bonus: u8| {
        for ((item, amount), name) in paid.iter().zip(&names) {
            let mut left = *amount;
            while left > 0 {
                g.conjure(&[name]);
                let n = left.min(g.has(name));
                let give = PlayerCommand::GiveForClock { clock, bonus, item: *item, amount: n };
                g.act(give);
                left -= n;
            }
        }
    };
    let bonus = |g: &Game| g.w.progress().clock_looks(g.w.content(), TeamId(0))[0].bonus;
    fill(&mut g, 0);

    afford(&mut g, "joiner_bench");
    let bench = g.place("joiner_bench", spawn.x + 5000, spawn.z + 6000, 0);
    let aid = |g: &Game, entity| g.w.factory().aid(entity).unwrap();
    let mut mirror = Mirror::new(&g.w);
    mirror.start(&g.w);
    g.w.take_changes();
    let after = |g: &mut Game| {
        g.run(61);
        aid(g, bench)
    };
    assert_eq!(after(&mut g), Aid::default());
    let first = (paid[0].0, 0);
    g.act(PlayerCommand::GiveForClock { clock, bonus: 2, item: first.0, amount: first.1 });
    assert_eq!((bonus(&g), after(&mut g)), (2, Aid { speed: 0, force: 20 }));

    // it is all in the save, and loading changes nothing
    let mut again = loaded(&g.w, &g.w.sections()).unwrap();
    (0..61).for_each(|_| again.advance());
    assert_eq!(again.take_changes(), []);

    // for a bench there is nothing to dig up
    fill(&mut g, 1);
    assert_eq!((bonus(&g), after(&mut g)), (1, Aid::default()));
    let (deposit, at) = g.deposit(g.item("iron_ore")).unwrap();
    assert!(at.distance(spawn) < 1_000_000, "{deposit:?} is out of reach");
    g.walk(at.x + 6000, at.z + 6000);
    afford(&mut g, "mine_head_1");
    let mine = g.place("mine_head_1", at.x, at.z, 0);
    after(&mut g);
    assert_eq!(aid(&g, mine), Aid { speed: 20, force: 0 });
    let changes = g.w.take_changes();
    mirror.follow(&g.w, changes);
    g.assert_balanced();
}

/// Two teams on two sites, the first in the iron hills and the second in the marsh, on level ground of this height.
fn two_countries(high_cm: i32, ground: Kind) -> (Game, PlayerId) {
    let mut c = easy_content(true);
    c.transports.iter_mut().filter(|t| t.max_length_mm > 0).for_each(|t| t.max_length_mm = 200_000);
    let place = |id: &str| c.regions.iter().position(|r| r.id == id).unwrap() as u8;
    let mut land = Land::made_up(2, |_, _| high_cm);
    land.lay(ground);
    land.split_countries(0, place("iron_hills"), place("tar_marsh"));
    let mut pack = Pack::bare(land);
    pack.regions = c.regions.iter().map(|r| r.id.clone()).collect();
    pack.site_kinds = vec!["ore".into()];
    let site = |i: i32| Site { id: format!("s{i}"), kind: 0, region: 0, x: i * 120_000 - 60_000, z: 0, radius_m: 40 };
    pack.sites = (0..2).map(site).collect();
    pack.starts = vec![0, 1];
    let map = Map::new(&c, pack).unwrap();
    let mut w = World::new(Arc::new(c), Arc::new(map), 1).unwrap();
    w.apply(&started(1)).unwrap();
    let [me, other] = [("Ada", 0), ("Eve", 1)].map(|(name, team)| w.apply(&join(name, team)).unwrap().unwrap());
    (Game { w, me }, other)
}

/// The same hearth of two teams in two countries: in the hills it is a tenth faster, for whoever looks at it.
#[test]
fn a_country_favours_its_own_craft() {
    let (mut g, other) = two_countries(0, Kind::Grass);
    let hearths = [(g.me, -60_000), (other, 60_000)].map(|(player, x)| {
        g.me = player;
        g.walk(x, -8000);
        afford(&mut g, "hearth");
        g.place("hearth", x, 0, 0)
    });
    let mut mirror = Mirror::new(&g.w);
    mirror.start(&g.w);
    g.w.take_changes();
    g.run(61);
    let aid = |entity| g.w.factory().aid(entity).unwrap();
    assert_eq!(hearths.map(aid), [Aid { speed: 10, force: 0 }, Aid::default()]);
    let changes = g.w.take_changes();
    mirror.follow(&g.w, changes);
}

/// Hone stone ripens in the iron hills and bog oak in the marsh, but whoever gets one can use it anywhere.
/// Steel sets cold only from 200 m up.
#[test]
fn goods_ripen_only_in_their_own_country() {
    for (high_cm, sets) in [(19_900, false), (20_000, true)] {
        let (mut g, other) = two_countries(high_cm, Kind::Grass);
        for (player, x, ripens, not) in
            [(g.me, -60_000, "hone_stone", "bog_oak"), (other, 60_000, "bog_oak", "hone_stone")]
        {
            g.me = player;
            g.walk(x, -12_000);
            afford(&mut g, "weathering_yard");
            let yard = g.place("weathering_yard", x, 0, 0);
            let set = |g: &Game, id: &str| PlayerCommand::SetRecipe { entity: yard, recipe: Some(g.recipe(id)) };
            assert_eq!(g.attempt(set(&g, not)), Err(Refusal::NotPossibleHere {}));
            assert_eq!(g.attempt(set(&g, "cold_set_steel")).is_ok(), sets);
            g.act(set(&g, ripens));

            afford(&mut g, "joiner_bench");
            let bench = g.place("joiner_bench", x, -20_000, 0);
            for uses in ["honed_gear", "bog_oak_roller"] {
                g.act(PlayerCommand::SetRecipe { entity: bench, recipe: Some(g.recipe(uses)) });
            }
        }
    }
}

#[test]
fn a_windmill_turns_better_up_on_the_hills() {
    for (high_cm, more) in [(19_900, 0), (20_000, 25)] {
        let (mut g, _) = two_countries(high_cm, Kind::Grass);
        g.walk(-60_000, -20_000);
        afford(&mut g, "windmill");
        let mill = g.place("windmill", -60_000, 0, 0);
        g.conjure(&["plank", "peg", "iron_bar"]);
        let bench = g.place("shaping_bench", -80_000, 0, 0);
        g.connect("shaft_1", port(mill, 0), port(bench, 3));
        let mut mirror = Mirror::new(&g.w);
        mirror.start(&g.w);
        g.w.take_changes();
        let gives = |g: &Game| g.w.factory().power(mill).unwrap().supply;
        assert!(gives(&g) > 0);
        let before = gives(&g);
        g.run(61);
        assert_eq!(g.w.factory().aid(mill).unwrap(), Aid { speed: more, force: 0 });
        assert_eq!(gives(&g) * 100, before * (100 + u64::from(more)));
        let changes = g.w.take_changes();
        mirror.follow(&g.w, changes);
        let again = loaded(&g.w, &g.w.sections()).unwrap();
        assert_eq!(again.factory().aid(mill), g.w.factory().aid(mill));
    }
}

/// Out on the marsh both teams sink in, but not where one begins, and not on boards.
#[test]
fn a_marsh_slows_everybody_but_not_at_home() {
    let (mut g, other) = two_countries(0, Kind::Marsh);
    let me = g.me;
    let walked = |g: &mut Game, who: PlayerId, z: i32| {
        g.me = who;
        let x = g.pos().x.signum() * 60_000;
        g.walk(x, z);
        g.act(PlayerCommand::Move {
            right: Axis::new(127),
            forward: Axis::new(0),
            turn: 0,
            jump: false,
            sprint: false,
        });
        let from = g.pos().x;
        g.run(20);
        g.pos().x - from
    };
    let home = [me, other].map(|who| walked(&mut g, who, -10_000));
    let marsh = [me, other].map(|who| walked(&mut g, who, -80_000));
    assert_eq!((home[0], marsh[0]), (home[1], marsh[1]));
    assert!((marsh[0] * 100 / home[0] - 75).abs() <= 1, "{marsh:?} of {home:?}");
    g.me = me;
    g.conjure(&["plank", "peg"]);
    g.walk(-57_000, -80_000);
    g.place("boardwalk", -60_000, -80_000, 0);
    let boards = walked(&mut g, me, -80_000);
    assert!((boards - home[0]).abs() <= 1, "{boards} on boards, {home:?} at home");
}
