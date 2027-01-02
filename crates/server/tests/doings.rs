//! Everybody sees what people near them do, and nobody else does.

#[path = "common/clocked.rs"]
mod clocked;
mod common;

use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_client_core::{BodyNews, Doing, Other, State};
use ff_content::{Content, Form, Recipe, RecipeId};
use ff_net::clockwork::Relay;
use ff_net::relay::HOME;
use ff_server::Options;
use std::sync::atomic::Ordering;

/// Beside what is easy, a recipe that keeps the hands busy for ten seconds.
fn slow_content() -> Content {
    let mut c = easy_content();
    let nail = c.find_item("nail").unwrap();
    let mut slow = c.recipe(c.find_recipe("~nail").unwrap()).unwrap().clone();
    (slow.id, slow.ticks, slow.outputs) = ("~~slow".into(), 200, vec![(nail, 1)]);
    let id = RecipeId(c.recipes.len() as u16);
    // And one of two seconds that needs a plank.
    let plank = c.find_item("plank").unwrap();
    let needy = Recipe { id: "~~needy".into(), ticks: 40, inputs: vec![(plank, 1)], ..slow.clone() };
    c.recipes.extend([needy, slow]); // in the order of their names
    c.unlocks.iter_mut().for_each(|u| u.recipes.extend([id, RecipeId(id.0 + 1)]));
    c
}

fn slow(s: &Stage) -> PlayerCommand {
    PlayerCommand::CraftByHand { recipe: s.content.find_recipe("~~slow").unwrap(), times: 1 }
}

/// How one player sees another.
fn sees(s: &Stage, who: usize, whom: usize) -> Option<Other> {
    let player = s.players[whom].client.me().player?;
    s.players[who].client.others().iter().find(|o| o.player == player).copied()
}

/// Runs for so many steps and gives each new thing that one sees another do, with the number of
/// frames for which it was drawn. On the way it checks what must always be so.
fn film(s: &mut Stage, who: usize, whom: usize, steps: u64) -> Vec<(BodyNews, u32)> {
    let mut all: Vec<(BodyNews, u32)> = vec![];
    for _ in 0..steps {
        s.frame();
        let does = sees(s, who, whom).expect("in sight").does;
        assert!(does.since <= s.players[who].client.moment().0, "begins later than now");
        assert!(s.players[whom].client.me().does.since <= s.players[whom].client.moment().0);
        match all.last_mut() {
            Some((last, frames)) if *last == does => *frames += 1,
            _ => all.push((does, 1)),
        }
    }
    all
}

/// The same without what was drawn and for how long.
fn doings(film: &[(BodyNews, u32)]) -> Vec<(Doing, Option<EntityId>)> {
    film.iter().map(|(n, _)| (n.doing, n.at)).collect()
}

const IDLE: (Doing, Option<EntityId>) = (Doing::Idle {}, None);

/// Walks to within reach of an ore place that hands can dig. Gives its number.
fn to_ore(s: &mut Stage, who: usize) -> DepositId {
    let solid = |r| s.content.item(s.content.resource(r).unwrap().item).unwrap().form == Form::Solid;
    let at = s.players[who].client.me().pos;
    let ores = s.map.surface_deposits().filter(|(_, d)| solid(d.resource));
    let (ore, to) = ores.map(|(id, d)| (id, d.pos)).min_by_key(|(_, p)| p.distance2(at)).unwrap();
    for _ in 0..3600 {
        let me = s.players[who].client.me().pos;
        if me.within(to, 4000) {
            s.players[who].client.send(walk(0, 0));
            s.run(30);
            return ore;
        }
        let part = |far: i32| if far.abs() < 500 { 0 } else { 127 * far.signum() as i8 };
        s.players[who].client.send(walk(part(to.x - me.x), part(to.z - me.z)));
        s.run(5);
    }
    panic!("never got there");
}

#[test]
fn bob_sees_what_ada_does() {
    let mut s = Stage::with("doings", FAST, slow_content()).on_the_clock();
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    s.conjure(ada, &["plank", "peg", "nail"]);
    s.run(60);
    assert_eq!(doings(&film(&mut s, bob, ada, 1)), [IDLE]);

    // She builds. It shows for a second, and Bob knows the thing.
    let at = s.players[ada].client.me().pos;
    let place = s.players[ada].placing("chest", at.x + 4000, at.z);
    s.players[ada].client.send(place.clone());
    let seen = film(&mut s, bob, ada, 150);
    let chest = s.server().game().world.building().all().last().unwrap().0;
    assert_eq!(doings(&seen), [IDLE, (Doing::Building {}, Some(chest)), IDLE]);
    assert!((57..=63).contains(&seen[1].1), "{} frames", seen[1].1);
    assert_eq!(seen[2].0.since - seen[1].0.since, 20);

    // What is refused shows nothing.
    s.players[ada].client.send(place);
    s.players[ada].client.send(PlayerCommand::Remove { entity: EntityId(999) });
    assert_eq!(doings(&film(&mut s, bob, ada, 120)), [IDLE]);

    // She uses two chests, one after the other and again: one go, from the first to the last.
    let second = s.players[ada].placing("chest", at.x - 4000, at.z);
    let second = s.build(ada, second);
    s.run(120);
    let mut seen = vec![];
    for entity in [chest, second, chest] {
        let put = s.players[ada].put(entity, "nail", 1);
        s.players[ada].client.send(put);
        seen.extend(film(&mut s, bob, ada, 40));
    }
    seen.extend(film(&mut s, bob, ada, 120));
    let mut works: Vec<BodyNews> = seen.iter().map(|(n, _)| *n).filter(|n| n.doing == Doing::Handling {}).collect();
    works.dedup();
    assert_eq!(works.iter().map(|n| n.at.unwrap()).collect::<Vec<_>>(), [chest, second, chest]);
    assert!(works.iter().all(|n| n.since == works[0].since), "{works:?}");
    assert_eq!(doings(&seen).last(), Some(&IDLE));
    let frames: u32 = seen.iter().filter(|(n, _)| n.doing == Doing::Handling {}).map(|n| n.1).sum();
    assert!((130..=150).contains(&frames), "{frames} frames");

    // She takes one away. Nobody else can still know it, but Bob did.
    s.players[ada].client.send(PlayerCommand::Remove { entity: second });
    let seen = film(&mut s, bob, ada, 150);
    assert_eq!(doings(&seen), [IDLE, (Doing::TakingAway {}, Some(second)), IDLE]);

    // Work of the hands lasts as long as it lasts, and an act in between is seen.
    let craft = slow(&s);
    s.players[ada].client.send(craft);
    let mut seen = film(&mut s, bob, ada, 200);
    let put = s.players[ada].put(chest, "nail", 1);
    s.players[ada].client.send(put);
    seen.extend(film(&mut s, bob, ada, 600));
    let mut kinds: Vec<Doing> = seen.iter().map(|(n, _)| n.doing).collect();
    kinds.dedup();
    let (crafts, works, rests) = (Doing::Crafting {}, Doing::Handling {}, Doing::Idle {});
    assert_eq!(kinds, [rests, crafts, works, crafts, rests]);
    let busy: u32 = seen.iter().filter(|(n, _)| n.doing != rests).map(|n| n.1).sum();
    assert!((590..=610).contains(&busy), "{busy} frames");

    // She gathers until she walks away.
    let ore = to_ore(&mut s, ada);
    s.act(ada, PlayerCommand::Mine { deposit: ore });
    let seen = film(&mut s, bob, ada, 200);
    assert_eq!(doings(&seen).last(), Some(&(Doing::Gathering {}, None)));
    assert!(seen.last().unwrap().1 > 160, "{seen:?}");
    s.players[ada].client.send(walk(127, 0));
    let seen = film(&mut s, bob, ada, 60);
    assert_eq!(doings(&seen), [(Doing::Gathering {}, None), IDLE]);
    s.players[ada].client.send(walk(0, 0));

    // Everybody hears the same of her, she too, and never what is in her bag.
    s.run(60);
    let does = sees(&s, bob, ada).unwrap().does;
    assert_eq!(s.players[ada].client.me().does, does);
    assert_eq!((does.in_hand, does.worn.0), (None, [None; 7]));
}

/// Who has ordered something but lacks a plank for it isn't seen at work for ever.
#[test]
fn nobody_crafts_without_ingredients() {
    let mut s = Stage::with("doings-needy", FAST, slow_content()).on_the_clock();
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    s.conjure(ada, &["plank", "peg", "nail"]);
    s.run(60);
    let planks = s.players[ada].has("plank");
    let at = s.players[ada].client.me().pos;
    let chest = s.players[ada].placing("chest", at.x + 4000, at.z);
    s.build(ada, chest);
    let left = s.players[ada].has("plank");
    assert!(left < planks);
    // All but one are dropped, so of two only the first can be made. A chest in reach would give them back.
    let item = s.players[ada].item("plank");
    s.act(ada, PlayerCommand::DropItems { item, amount: left - 1 });
    s.run(120);
    let needy = s.content.find_recipe("~~needy").unwrap();
    s.players[ada].client.send(PlayerCommand::CraftByHand { recipe: needy, times: 2 });
    let seen = film(&mut s, bob, ada, 500);
    // The second one has no goods and is given up, so it is not shown.
    assert_eq!(doings(&seen), [IDLE, (Doing::Crafting {}, None), IDLE]);
    assert!((115..=135).contains(&seen[1].1), "{} frames", seen[1].1);
    // The wish for it is given up: no plank that turns up later is taken.
    assert_eq!(s.server().game().world.players().crafting(PlayerId(1)).next(), None);
}

/// The first tools are slow: more than a second passes between two pieces, and it is one long work all the same.
#[test]
fn slow_tools_are_seen_all_the_time() {
    let mut content = slow_content();
    content.balance.insert("tools_needed".into(), 1);
    let mut s = Stage::with("doings-slow", FAST, content).on_the_clock();
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let ore = to_ore(&mut s, ada);
    s.act(ada, PlayerCommand::Mine { deposit: ore });
    let seen = film(&mut s, bob, ada, 400);
    assert_eq!(doings(&seen).last(), Some(&(Doing::Gathering {}, None)), "{seen:?}");
    assert!(seen.last().unwrap().1 > 300, "{seen:?}");
}

/// A full bag stops the gathering, and then nobody sees any more of it.
#[test]
fn nobody_gathers_into_a_full_bag() {
    let mut content = slow_content();
    // One piece fills a slot.
    content.items.iter_mut().for_each(|i| i.stack = 1);
    content.recipes.iter_mut().flat_map(|r| &mut r.outputs).for_each(|(_, n)| *n = 1);
    let mut s = Stage::with("doings-full", FAST, content).on_the_clock();
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let ore = to_ore(&mut s, ada);
    for _ in 0..36 {
        let nail = s.players[ada].conjuring("nail");
        s.act(ada, nail);
        s.run(3);
    }
    let free = |s: &Stage| s.players[ada].client.slots().iter().filter(|s| s.is_none()).count();
    s.run(60);
    assert!((1..5).contains(&free(&s)), "{}", free(&s));
    s.act(ada, PlayerCommand::Mine { deposit: ore });
    s.until(10, "full bag", |s| free(s) == 0);
    let seen = film(&mut s, bob, ada, 150);
    assert_eq!(doings(&seen), [(Doing::Gathering {}, None), IDLE]);
    // The hands stop with the piece that fills the bag, and the others see it at once.
    assert!(seen[0].1 <= 15, "{} frames", seen[0].1);
}

#[test]
fn others_see_where_somebody_looks() {
    let mut s = Stage::clocked("doings-look");
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 2));
    s.run(60);
    let up = |s: &Stage| sees(s, bob, ada).unwrap().look_up;
    assert_eq!(up(&s), 0.0);
    for (told, seen) in [(46.0, 45.0), (-89.0, -90.0), (1000.0, 90.0), (1.0, 0.0), (-31.0, -30.0)] {
        let before = up(&s);
        assert!(s.players[ada].client.look_up(told));
        assert_eq!(s.players[ada].client.me().look_up, seen, "at once for herself");
        let mut way = vec![before];
        for _ in 0..60 {
            s.frame();
            way.push(up(&s));
        }
        assert_eq!(*way.last().unwrap(), seen);
        // Straight from the one to the other, with something in between.
        assert!(way.windows(2).all(|w| (w[1] - w[0]) * (seen - before) >= 0.0), "{way:?}");
        assert!(way.iter().any(|w| *w != before && *w != seen), "{way:?}");
    }
    for no in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(!s.players[ada].client.look_up(no));
    }
    s.run(60);
    assert_eq!((s.players[ada].client.me().look_up, up(&s)), (-30.0, -30.0));
}

/// Somebody of another team is seen up to 80 m away.
#[test]
fn who_comes_back_into_sight_is_seen_as_they_are_now() {
    let mut s = Stage::with("doings-far", FAST, slow_content()).on_the_clock();
    let ada = s.join("Ada", 0);
    // Team 2 starts at the same site.
    let eve = s.join("Eve", 2);
    s.run(60);
    assert_eq!(sees(&s, eve, ada).unwrap().does.doing, Doing::Idle {});
    let x = s.players[ada].client.me().pos.x;
    go(&mut s, ada, x + 95_000);
    s.run(90);
    assert_eq!(sees(&s, eve, ada), None);
    s.conjure(ada, &["nail"]);
    let craft = slow(&s);
    (0..5).for_each(|_| s.act(ada, craft.clone()));
    s.run(60);
    assert_eq!(sees(&s, eve, ada), None);
    let began = s.players[ada].client.me().does;
    assert_eq!(began.doing, Doing::Crafting {});

    s.players[ada].client.send(walk(-127, 0));
    let mut first = None;
    s.until(30, "Ada again", |s| {
        first = sees(s, eve, ada);
        first.is_some()
    });
    s.players[ada].client.send(walk(0, 0));
    s.run(30);
    let now = sees(&s, eve, ada).expect("still there").does;
    assert_eq!(now, began, "with the tick at which it really began");
    assert!(began.since + 60 < s.players[eve].client.moment().0);
}

#[test]
fn after_a_broken_line_everything_is_told_again() {
    let mut s = Stage::with("doings-cut", REAL, slow_content()).on_the_clock();
    let (address, secret) = (s.server().address(), s.server().invitation().split_once('#').unwrap().1.to_string());
    let line = Relay::start(address, HOME, 9);
    let ada = s.join("Ada", 0);
    let bob = s.join_at(&format!("{}#{secret}", line.address), "Bob", 0);
    s.players[ada].client.look_up(30.0);
    let craft = slow(&s);
    (0..10).for_each(|_| s.act(ada, craft.clone()));
    s.until(5, "work", |s| sees(s, bob, ada).is_some_and(|o| o.does.doing == Doing::Crafting {}));
    let before = sees(&s, bob, ada).unwrap().does;

    line.switches.cut.store(true, Ordering::Relaxed);
    s.until(40, "broken line", |s| *s.players[bob].client.state() == State::Connecting);
    line.switches.cut.store(false, Ordering::Relaxed);
    s.until(40, "coming back", |s| *s.players[bob].client.state() == State::Playing);
    s.run(60);
    let again = sees(&s, bob, ada).unwrap();
    assert_eq!((again.does, again.look_up), (before, 30.0));

    // Her own line ends: she stands there and does nothing. Then she comes back to her work.
    s.players.swap(ada, bob);
    let (ada, bob) = (1, 0);
    let her = s.players.pop().unwrap().client.me().player.unwrap();
    let hers = |s: &Stage| s.players[bob].client.others().iter().find(|o| o.player == her).copied();
    s.until(20, "end of Ada", |s| s.server().players() == 1);
    s.run(60);
    let left = hers(&s).unwrap();
    assert_eq!((left.does.doing, left.look_up), (Doing::Idle {}, 0.0));
    assert_eq!(s.join("Ada", 0), ada);
    s.run(60);
    assert_eq!(hers(&s).unwrap().does.doing, Doing::Crafting {});
}

/// What people see is worked out beside the world: a replay of the log, which knows nothing of
/// it, comes to the same world.
#[test]
fn a_replay_gives_the_same_world() {
    let mut s = Stage::with("doings-replay", FAST, slow_content()).on_the_clock();
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 2));
    s.conjure(ada, &["plank", "peg", "nail"]);
    let at: Pos = s.players[ada].client.me().pos;
    let chest = s.players[ada].placing("chest", at.x + 4000, at.z);
    let chest = s.build(ada, chest);
    for n in 0..600 {
        s.players[ada].client.look_up((n % 60) as f32 * 3.0 - 90.0);
        s.players[bob].client.look_up((n % 7) as f32 * 9.0);
        if n % 100 == 0 {
            let list = [s.players[ada].put(chest, "nail", 1), slow(&s)];
            list.into_iter().for_each(|c| _ = s.players[ada].client.send(c));
        }
        s.frame();
    }
    while !s.server().game().world.step().is_multiple_of(60) {
        s.frame();
    }
    let hash = s.world_hash();
    let step = s.server().game().world.step();
    // As after a power cut. Every hash of the log is compared on the way.
    s.players.clear();
    s.server.take();
    let recovered = ff_save::recover(&s.folder.0, &ff_save::Recovery::new([0; 20], s.content.hash), |_, sections| {
        ff_server::Game::from_sections(s.content.clone(), s.map.clone(), sections)
    });
    let recovered = recovered.unwrap();
    assert_eq!(ff_save::State::step(recovered.state()), step);
    assert_eq!(ff_save::hash_sections(&ff_save::State::sections(recovered.state())), hash);
    drop(recovered);
    s.start(Options::default());
}

/// Everybody near sees a gesture, of the own team or not. Work goes first, walking ends a dance but no waving, and nobody
/// can send them without end.
#[test]
fn a_gesture_shows_to_all_around() {
    let mut s = Stage::with("gestures", FAST, slow_content()).on_the_clock();
    let (ada, bob, eve) = (s.join("Ada", 0), s.join("Bob", 0), s.join("Eve", 1));
    s.conjure(ada, &["plank"]);
    s.run(60);
    let choice = |g: Doing| 1 + ff_protocol::EMOTES.iter().position(|e| *e == g).unwrap() as u8;
    let (waves, dances, rests) = (Doing::Waves {}, Doing::Dances {}, Doing::Idle {});

    assert!(s.players[ada].client.emote(choice(waves)));
    s.players[ada].client.send(walk(0, 127));
    let seen = film(&mut s, bob, ada, 240);
    assert_eq!(doings(&seen), [IDLE, (waves, None), IDLE]);
    let frames: u32 = seen.iter().filter(|(n, _)| n.doing == waves).map(|n| n.1).sum();
    assert!((140..175).contains(&frames), "{frames}");
    s.players[ada].client.send(walk(0, -127));
    s.run(200);

    // Until she walks off. The same once more begins anew.
    s.players[ada].client.send(walk(0, 0));
    s.run(30);
    assert!(s.players[ada].client.emote(choice(dances)));
    s.until(5, "a dance", |s| sees(s, bob, ada).unwrap().does.doing == dances);
    let first = sees(&s, bob, ada).unwrap().does.since;
    s.run(300);
    assert_eq!(sees(&s, bob, ada).unwrap().does.since, first);
    assert!(s.players[ada].client.emote(choice(dances)));
    s.until(5, "a new dance", |s| sees(s, bob, ada).unwrap().does.since > first);
    if let Some(ada) = sees(&s, eve, ada) {
        assert_eq!(ada.does.doing, dances, "another team sees it, too");
    }
    s.players[ada].client.send(walk(0, 127));
    s.until(5, "walking", |s| sees(s, bob, ada).unwrap().does.doing == rests);
    s.players[ada].client.send(walk(0, 0));
    s.run(60);

    // Hands that craft go first, and the gesture does not come back after them. 0 ends one at once.
    assert!(s.players[ada].client.emote(choice(dances)));
    s.run(60);
    s.act(ada, slow(&s));
    s.until(5, "work", |s| sees(s, bob, ada).unwrap().does.doing == Doing::Crafting {});
    s.until(60, "rest", |s| sees(s, bob, ada).unwrap().does.doing != Doing::Crafting {});
    assert_eq!(sees(&s, bob, ada).unwrap().does.doing, rests);
    assert!(s.players[ada].client.emote(choice(dances)));
    s.until(5, "a dance", |s| sees(s, bob, ada).unwrap().does.doing == dances);
    assert!(s.players[ada].client.emote(0));
    s.until(5, "the end", |s| sees(s, bob, ada).unwrap().does.doing == rests);

    assert!(!s.players[ada].client.emote(9), "there is no such gesture");
    s.run(600);
    (0..50).for_each(|_| assert!(s.players[ada].client.emote(1)));
    let began: std::collections::BTreeSet<u64> = (0..120)
        .map(|_| {
            s.frame();
            sees(&s, bob, ada).unwrap().does.since
        })
        .collect();
    assert!(began.len() < 10, "{began:?}");
}

/// Says 40 ms, and gives back how many of the others' ears got it a moment later.
fn says(s: &mut Stage, who: usize, number: u16) -> Vec<usize> {
    s.players.iter_mut().for_each(|p| drop(p.client.voices()));
    assert!(s.players[who].client.speak(number, vec![7; 80]));
    s.run(30);
    let me = s.players[who].client.player().unwrap();
    let mut got = vec![];
    for (n, p) in s.players.iter_mut().enumerate() {
        for piece in p.client.voices() {
            assert_eq!((piece.player, piece.here, piece.number, piece.sound.len()), (me, true, number, 80));
            got.push(n);
        }
    }
    got
}

/// The own team hears everybody, others only who is near, and only if both let others in.
#[test]
fn voices_reach_those_who_want_them() {
    let mut s = Stage::with("voices", FAST, slow_content()).on_the_clock();
    let (ada, bob, eve) = (s.join("Ada", 0), s.join("Bob", 0), s.join("Eve", 1));
    s.run(60);
    assert_eq!(says(&mut s, ada, 1), [bob]);
    let heard = &s.players[bob].client.speakers()[0];
    assert!((heard.name.as_str(), heard.mate, heard.here) == ("Ada", true, true));

    // One side alone is not enough, whichever it is.
    s.players[eve].client.hears(true, true);
    s.run(30);
    assert_eq!(says(&mut s, ada, 2), [bob]);
    assert_eq!(says(&mut s, eve, 1), [0; 0]);
    s.players[ada].client.hears(true, true);
    s.run(30);
    let near = |s: &Stage| {
        sees(s, ada, eve).is_some_and(|e| {
            let me = s.players[ada].client.me().feet;
            (e.feet[0] - me[0]).hypot(e.feet[2] - me[2]) < 39_000.0
        })
    };
    assert_eq!(says(&mut s, ada, 3), [bob], "too far away");
    go(&mut s, ada, 95_000);
    assert!(near(&s));
    assert_eq!(says(&mut s, ada, 4), [bob, eve]);
    assert_eq!(says(&mut s, eve, 2), [ada], "Bob lets nobody else in");
    s.players[bob].client.hears(false, false);
    s.run(30);
    assert_eq!(says(&mut s, ada, 5), [eve]);
    s.players[ada].client.mute("Eve", true);
    assert_eq!(says(&mut s, eve, 3), [0; 0]);

    s.players[bob].client.hears(true, false);
    s.players[ada].client.hears(true, false);
    s.run(30);
    assert_eq!(says(&mut s, ada, 6), [bob]);

    // Somebody whose program sends far too much says no more than others.
    for n in 0..400 {
        s.players[ada].client.speak(100 + n, vec![7; 160]);
    }
    s.run(60);
    let got = s.players[bob].client.voices().len();
    assert!((20..=60).contains(&got), "{got}");
}

/// Who climbs a ladder is seen holding it, by herself and by others, also after grabbing it in a jump; who stands at its
/// foot or jumps there is not.
#[test]
fn bob_sees_ada_climb_a_ladder() {
    let mut s = Stage::with("doings-ladder", FAST, slow_content()).on_the_clock();
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    s.conjure(ada, &["timber_beam", "peg"]);
    let at = s.players[ada].client.me().pos;
    let ladder = s.players[ada].placing("timber_ladder", at.x, at.z + 1500);
    let ladder = s.build(ada, ladder);
    let go = |s: &mut Stage, forward, jump| {
        let PlayerCommand::Move { right, turn, sprint, .. } = walk(0, 0) else { unreachable!() };
        let forward = match walk(0, forward) {
            PlayerCommand::Move { forward, .. } => forward,
            _ => unreachable!(),
        };
        s.players[ada].client.send(PlayerCommand::Move { right, forward, turn, jump, sprint });
    };
    let holds = |s: &Stage| {
        let other = sees(s, bob, ada).expect("in sight");
        (s.players[ada].client.own_ladder(), s.players[bob].client.ladder_of(&other))
    };
    s.run(60);
    assert_eq!(holds(&s), (None, None), "stands in front of it");
    for jumps in [false, true] {
        let floor = s.players[ada].client.me().pos.y;
        go(&mut s, 127, jumps);
        s.run(10);
        go(&mut s, 127, false);
        s.run(110);
        assert_eq!(holds(&s), (Some(ladder), Some(ladder)), "climbs, jumps: {jumps}");
        go(&mut s, 0, false);
        s.run(60);
        assert_eq!(holds(&s), (Some(ladder), Some(ladder)), "hangs, jumps: {jumps}");
        go(&mut s, -127, false);
        s.until(20, "she is down", |s| s.players[ada].client.me().pos.y <= floor);
        go(&mut s, 0, false);
        s.run(60);
        assert_eq!(holds(&s), (None, None), "is down again, jumps: {jumps}");
    }
    go(&mut s, 0, true);
    for _ in 0..80 {
        s.run(1);
        assert_eq!(holds(&s), (None, None), "only jumps");
    }
}

/// What she eats and drinks shows in her hand, and a door is opened, each for as long as its movement takes.
#[test]
fn bob_sees_ada_eat_drink_and_open_a_door() {
    let mut s = Stage::with("doings-acts", FAST, slow_content()).on_the_clock();
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    s.conjure(ada, &["barley_bread", "small_beer", "plank", "peg", "iron_bar"]);
    let at = s.players[ada].client.me().pos;
    let door = s.players[ada].placing("timber_door", at.x, at.z + 3000);
    let door = s.build(ada, door);
    s.run(120);
    let item = |s: &Stage, id: &str| s.content.find_item(id).unwrap();
    let (bread, beer) = (item(&s, "barley_bread"), item(&s, "small_beer"));
    for (command, doing, held, thing) in [
        (PlayerCommand::Eat { item: bread }, Doing::Eating {}, Some(bread), None),
        (PlayerCommand::Eat { item: beer }, Doing::Drinking {}, Some(beer), None),
        (PlayerCommand::SetDoor { entity: door, shut: true }, Doing::Opening {}, None, Some(door)),
    ] {
        s.players[ada].client.send(command);
        let seen = film(&mut s, bob, ada, 240);
        assert_eq!(doings(&seen), [IDLE, (doing, thing), IDLE], "{doing:?}");
        assert_eq!(seen[1].0.in_hand, held, "{doing:?}");
        let frames = doing.takes() as u32 * 3;
        assert!(seen[1].1.abs_diff(frames) <= 3, "{doing:?}: {} frames", seen[1].1);
        assert_eq!(seen[2].0.in_hand, None, "the hands are empty again");
    }
    // Opened and shut again at once: the second movement begins anew.
    s.players[ada].client.send(PlayerCommand::SetDoor { entity: door, shut: false });
    s.run(30);
    s.players[ada].client.send(PlayerCommand::SetDoor { entity: door, shut: true });
    let seen = film(&mut s, bob, ada, 240);
    let opens: Vec<u64> = seen.iter().filter(|(n, _)| n.doing == Doing::Opening {}).map(|(n, _)| n.since).collect();
    assert!(opens.len() == 2 && opens[0] < opens[1], "{opens:?}");
}

/// A click where nothing is: Ada's hand strikes at once, Bob sees it a moment later, and once for each click. With a tool
/// in the bag it is in her hand. Whoever keeps the button down strikes again and again.
#[test]
fn bob_sees_ada_strike_at_nothing() {
    use ff_client_core::{key, Fingers};
    let mut s = Stage::with("doings-swings", FAST, slow_content()).on_the_clock();
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    s.run(60);
    let click = |s: &mut Stage, pressed: u32| {
        let client = &mut s.players[ada].client;
        let [x, y, z] = client.me().feet;
        let fingers = Fingers { held: key::PLACE, pressed, raise: 0 };
        client.handle([x, y + 1650.0, z], [0.0, 1.0, 0.1], Some(fingers), 1.0 / 60.0);
    };
    let swings = |film: &[(BodyNews, u32)]| -> Vec<(u64, Option<ff_content::ItemId>)> {
        film.iter().filter(|(n, _)| n.doing == Doing::Swinging {}).map(|(n, _)| (n.since, n.in_hand)).collect()
    };
    click(&mut s, key::PLACE);
    let me = s.players[ada].client.me().does;
    assert_eq!((me.doing, me.in_hand), (Doing::Swinging {}, None), "at once, with the bare fist");
    let seen = film(&mut s, bob, ada, 120);
    assert_eq!(doings(&seen), [IDLE, (Doing::Swinging {}, None), IDLE]);
    assert_eq!(s.players[ada].client.me().does.doing, Doing::Idle {}, "not a second time when the server tells her");
    s.conjure(ada, &["stone_axe"]);
    s.run(30);
    let axe = s.content.find_item("stone_axe");
    let mut held = vec![];
    for n in 0..40 {
        click(&mut s, if n == 0 { key::PLACE } else { 0 });
        assert_eq!(s.players[ada].client.me().does.in_hand, axe);
        held.extend(film(&mut s, bob, ada, 3));
    }
    let mut all = swings(&held);
    all.dedup();
    assert!((3..=5).contains(&all.len()) && all.iter().all(|(_, tool)| *tool == axe), "{all:?}");
    // Whoever tells the server more often than a hand can strike is seen no more often.
    s.run(60);
    let mut hasty = vec![];
    for _ in 0..40 {
        s.players[ada].client.emote(ff_protocol::SWINGS_AT_NOTHING);
        hasty.extend(film(&mut s, bob, ada, 3));
    }
    let mut all = swings(&hasty);
    all.dedup();
    assert!((3..=5).contains(&all.len()), "{all:?}");
    // What is crafted waits for a blow and goes on.
    let craft = slow(&s);
    s.players[ada].client.send(craft);
    s.run(30);
    assert_eq!(s.players[ada].client.me().does.doing, Doing::Crafting {});
    click(&mut s, key::PLACE);
    let crafts = (Doing::Crafting {}, None);
    assert_eq!(doings(&film(&mut s, bob, ada, 120)), [crafts, (Doing::Swinging {}, None), crafts]);
}

/// What is made is between the hands of whoever makes it, and what was dropped comes up from the ground in the hand.
#[test]
fn bob_sees_what_ada_makes_and_picks_up() {
    let mut s = Stage::with("doings-things", FAST, slow_content()).on_the_clock();
    let (ada, bob, eve) = (s.join("Ada", 0), s.join("Bob", 0), s.join("Eve", 2));
    s.conjure(ada, &["plank"]);
    s.run(60);
    let [nail, plank] = ["nail", "plank"].map(|i| s.content.find_item(i).unwrap());
    let craft = slow(&s);
    s.players[ada].client.send(craft);
    let seen = film(&mut s, bob, ada, 60);
    assert_eq!(seen.last().map(|(n, _)| (n.doing, n.in_hand)), Some((Doing::Crafting {}, Some(nail))));
    s.players[ada].client.send(PlayerCommand::StopCrafting {});
    s.players[ada].client.send(PlayerCommand::DropItems { item: plank, amount: 1 });
    let seen = film(&mut s, bob, ada, 180);
    assert!(seen.iter().any(|(n, _)| (n.doing, n.in_hand) == (Doing::Stooping {}, None)), "puts it down: {seen:?}");
    let pile = *s.players[bob].client.parcels().keys().next().expect("it lies there");
    s.players[ada].client.send(PlayerCommand::Take { entity: pile, item: plank, amount: 1 });
    let mut held = [false; 2];
    for _ in 0..180 {
        s.frame();
        for (who, held) in [bob, eve].into_iter().zip(&mut held) {
            let does = sees(&s, who, ada).expect("in sight").does;
            *held |= (does.doing, does.in_hand) == (Doing::Stooping {}, Some(plank));
        }
    }
    assert_eq!(held, [true, false], "what is in a parcel is for the own team to know");
}

/// The tool chosen from a quick slot waits in the hand, and others see it in the next blow. What isn't carried changes
/// nothing, whatever a client says.
#[test]
fn a_chosen_tool_waits_in_the_hand() {
    use ff_client_core::{key, Fingers};
    let mut s = Stage::with("doings-holds", FAST, slow_content()).on_the_clock();
    let (ada, bob) = (s.join("Ada", 0), s.join("Bob", 0));
    let [axe, pick, better] = ["stone_axe", "stone_pick", "steel_pick"].map(|i| s.content.find_item(i).unwrap());
    s.conjure(ada, &["stone_axe", "stone_pick"]);
    s.run(60);
    let strike = |s: &mut Stage| {
        let client = &mut s.players[ada].client;
        let [x, y, z] = client.me().feet;
        let fingers = Fingers { held: key::PLACE, pressed: key::PLACE, raise: 0 };
        client.handle([x, y + 1650.0, z], [0.0, 1.0, 0.1], Some(fingers), 1.0 / 60.0);
        let seen = film(s, bob, ada, 120);
        seen.iter().find(|(n, _)| n.doing == Doing::Swinging {}).and_then(|(n, _)| n.in_hand)
    };
    for tool in [pick, axe, pick] {
        assert!(s.players[ada].client.hold_tool(tool));
        assert_eq!(s.players[ada].client.tool_in_hand(), Some(tool));
        assert_eq!(strike(&mut s), Some(tool));
        assert_eq!(s.players[ada].client.tool_in_hand(), Some(tool), "it stays");
    }
    assert!(!s.players[ada].client.hold_tool(better), "she has none");
    assert_eq!(strike(&mut s), Some(pick));
}

/// While the line is made anew the server takes no word about a tool, and would end the line for one.
#[test]
fn a_tool_chosen_on_a_broken_line_ends_nothing() {
    let mut s = Stage::with("doings-holds-cut", REAL, slow_content()).on_the_clock();
    let (address, secret) = (s.server().address(), s.server().invitation().split_once('#').unwrap().1.to_string());
    let line = Relay::start(address, HOME, 9);
    let bob = s.join_at(&format!("{}#{secret}", line.address), "Bob", 0);
    s.conjure(bob, &["stone_axe"]);
    let axe = s.content.find_item("stone_axe").unwrap();
    line.switches.cut.store(true, Ordering::Relaxed);
    s.until(40, "broken line", |s| *s.players[bob].client.state() == State::Connecting);
    line.switches.cut.store(false, Ordering::Relaxed);
    for _ in 0..60 * 40 {
        if *s.players[bob].client.state() != State::Connecting {
            break;
        }
        assert!(!s.players[bob].client.hold_tool(axe));
        s.frame();
    }
    s.run(120);
    assert_eq!(*s.players[bob].client.state(), State::Playing);
    assert!(s.players[bob].client.hold_tool(axe));
}
