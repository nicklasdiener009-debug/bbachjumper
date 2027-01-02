//! Two players with menus of their own on one real server, looking at the same machine.

#[path = "../../server/tests/common/mod.rs"]
mod common;

use common::*;
use egui::{Event, PointerButton};
use ff_api::{Axis, EntityId, PlayerCommand, Refusal};
use ff_client_core::{key, Choice, Felt, Fingers, Note};
use ff_game::Known;
use ff_menus::{Door, Menus, Screen, Want};
use serde_json::{json, Value};

/// The menus of one player.
struct Desk {
    menus: Menus,
    known: Known,
    now: f64,
    refused: Vec<&'static str>,
    /// What the menus were told has happened.
    told: Vec<Value>,
    /// Notes of the player that were passed on already.
    heard: usize,
}

struct Game {
    stage: Stage,
    desks: Vec<Desk>,
}

fn event_of(note: &Note) -> Option<&ff_api::Event> {
    if let Note::Event(event) = note {
        Some(event)
    } else {
        None
    }
}

fn word(why: &Refusal) -> &'static str {
    match why {
        Refusal::NotEnoughItems {} => "not_enough_items",
        Refusal::NoSuchThing {} => "no_such_thing",
        _ => "other",
    }
}

impl Game {
    fn new(name: &str) -> Self {
        Self::on(Stage::new(name, FAST))
    }

    fn on(mut stage: Stage) -> Self {
        let desks = ["Ada", "Bob"].map(|who| {
            let n = stage.join(who, 0);
            let mut known = Known::new("en").unwrap();
            let menus = Menus::new(&known.door(&mut stage.players[n].client));
            Desk { menus, known, now: 0.0, refused: vec![], told: vec![], heard: 0 }
        });
        Self { stage, desks: desks.into() }
    }

    fn draw(&mut self, who: usize, events: Vec<Event>) {
        let (d, p) = (&mut self.desks[who], &mut self.stage.players[who]);
        for note in &p.notes[d.heard..] {
            if let Some(told) = event_of(note).and_then(|e| ff_game::news(&p.client, e)) {
                d.menus.hear(&told);
                d.told.push(told);
            }
            let (number, why) = match note {
                Note::Done { number } => (*number, None),
                Note::Refused { number, why } => (*number, Some(word(why))),
                _ => continue,
            };
            // What the test sends by itself isn't the menus' business.
            if let (true, Some(why)) = (d.known.sent(number), why) {
                d.menus.refuse(why);
                d.refused.push(why);
            }
        }
        d.heard = p.notes.len();
        d.now += 1.0 / 60.0;
        d.menus.frame(&mut d.known.door(&mut p.client), [1280, 720], d.now, events).textures.clear();
    }

    /// Lets both play on for so many steps, with their menus open.
    fn run(&mut self, steps: usize) {
        for _ in 0..steps {
            self.stage.frame();
            (0..2).for_each(|who| self.draw(who, vec![]));
        }
    }

    /// Runs until it is so: on a busy machine the server's answer can take longer than usual.
    #[track_caller]
    fn until(&mut self, what: &str, mut so: impl FnMut(&mut Self) -> bool) {
        for _ in 0..60 * 20 {
            if so(self) {
                return;
            }
            self.run(1);
        }
        panic!("no {what} after 20 s");
    }

    fn open(&mut self, who: usize, screen: Screen) {
        self.desks[who].menus.open(screen);
        (0..6).for_each(|_| self.draw(who, vec![]));
    }

    /// What comes up when the engine says that something was used.
    fn engine_opens(&mut self, who: usize, name: &str, about: u64) -> Screen {
        let screen = Screen::named(name, about).unwrap();
        screen.of_store(&self.desks[who].known.door(&mut self.stage.players[who].client))
    }

    /// Presses and lets go, before the server hears of it.
    #[track_caller]
    fn click(&mut self, who: usize, words: &str) {
        let mut at = self.place(who, words);
        // Turns the wheel until it is in sight.
        for _ in 0..40 {
            if (150.0..540.0).contains(&at.y) {
                break;
            }
            let delta = egui::vec2(0.0, if at.y > 540.0 { -60.0 } else { 60.0 });
            let (unit, phase) = (egui::MouseWheelUnit::Point, egui::TouchPhase::Move);
            let (source, modifiers) = (egui::MouseWheelSource::Unknown, Default::default());
            self.draw(who, vec![Event::PointerMoved(egui::pos2(at.x, 400.0))]);
            self.draw(who, vec![Event::MouseWheel { unit, delta, phase, source, modifiers }]);
            (0..20).for_each(|_| self.draw(who, vec![]));
            let now = self.place(who, words);
            if now == at {
                break;
            }
            at = now;
        }
        assert!((0.0..720.0).contains(&at.y), "{words} is out of sight at {at}");
        self.draw(who, vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            let modifiers = Default::default();
            self.draw(who, vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers }]);
        }
    }

    #[track_caller]
    fn right_click(&mut self, who: usize, words: &str) {
        let pos = self.place(who, words);
        self.draw(who, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            let (button, modifiers) = (PointerButton::Secondary, Default::default());
            self.draw(who, vec![Event::PointerButton { pos, button, pressed, modifiers }]);
        }
    }

    #[track_caller]
    fn place(&self, who: usize, words: &str) -> egui::Pos2 {
        self.desks[who].menus.place_of(words).unwrap_or_else(|| panic!("nothing says {words}")).center()
    }

    fn sees(&self, who: usize, words: &str) -> bool {
        self.desks[who].menus.place_of(words).is_some()
    }

    fn put_up(&mut self, id: &str, north: i32) -> EntityId {
        let start = self.stage.players[0].client.me().pos;
        let command = self.stage.players[0].placing(id, start.x + 4000, start.z + north);
        self.stage.build(0, command)
    }

    fn total(&self, thing: EntityId, item: &str) -> (u32, u32, u32) {
        let p = &self.stage.players;
        (p[0].has(item), p[1].has(item), p[0].inside(thing, item))
    }
}

const GOODS: [&str; 7] = ["plank", "peg", "rope", "iron_bar", "nail", "iron_strap", "timber_beam"];

#[test]
fn two_players_use_the_same_chest() {
    let mut g = Game::new("menus-chest");
    g.stage.conjure(0, &GOODS);
    let chest = g.put_up("chest", 0);
    let had = g.stage.players[0].has("nail");
    let put = g.stage.players[0].put(chest, "nail", 40);
    g.stage.act(0, put);
    let screen = Screen::Chest(u64::from(chest.0));
    g.run(30);
    (0..2).for_each(|who| g.open(who, screen));
    g.until("goods in the chest for both", |g| (0..2).all(|who| g.sees(who, "Take all")));

    // Both reach for the same nails before either hears of the other.
    (0..2).for_each(|who| g.click(who, "Take all"));
    g.run(120);
    let (ada, bob, inside) = g.total(chest, "nail");
    assert_eq!((ada + bob + inside, inside), (had, 0), "no nail is lost or made");
    assert!(ada == had || bob == 40, "one of them has all: {ada}, {bob}");
    let refused: Vec<usize> = g.desks.iter().map(|d| d.refused.len()).collect();
    assert_eq!(refused.iter().sum::<usize>(), 1, "the other one is told: {refused:?}");
    assert!((0..2).all(|who| !g.sees(who, "Take all")), "both see an empty chest");
}

#[test]
fn the_villages_bring_two_players_what_one_of_them_chose() {
    let mut g = Game::new("menus-village");
    g.stage.conjure(0, &GOODS);
    let chest = g.put_up("chest", 0);
    g.run(30);
    (0..2).for_each(|who| g.open(who, Screen::Chest(u64::from(chest.0))));
    let village = |g: &mut Game| g.ask(1, json!({"ask": "village", "entity": chest.0}));
    let first = village(&mut g);
    let choice = first["choices"][0].clone();
    assert!(first["free"].as_u64() > Some(1) && choice["steps"].as_u64() > Some(1), "{choice}");

    g.click(0, "Ask the villages");
    g.run(30);
    let id = choice["item"].as_str().unwrap().to_owned();
    let name = g.desks[0].known.name("item", &id);
    g.click(0, &format!("{name}: Bring it here"));
    // What saves the most steps takes the villages a while too.
    for _ in 0..40 {
        g.run(600);
        if g.stage.players[1].inside(chest, &id) > 0 {
            break;
        }
    }
    let news = village(&mut g);
    assert_eq!((&news["goods"][0]["item"], &news["goods"][0]["here"]), (&choice["item"], &json!(true)), "{news}");
    assert!(g.stage.players[1].inside(chest, &id) > 0);

    // The other one sends them home again.
    g.click(1, "Ask the villages");
    g.run(30);
    g.click(1, &format!("{name}: Send them home"));
    g.run(120);
    let news = village(&mut g);
    assert_eq!((&news["goods"], news["rests"].as_array().unwrap().len()), (&json!([]), 1));
    assert!(g.desks.iter().all(|d| d.refused.is_empty()));
}

#[test]
fn two_players_open_the_same_saddlebags() {
    let mut g = Game::new("menus-horse");
    let horse = new_vehicle(&mut g.stage, 0, "riding_horse", 0);
    g.stage.conjure(0, &["plank"]);
    let had = g.stage.players[0].has("plank");
    g.run(30);
    let screen = Screen::Chest(u64::from(horse.0));
    (0..2).for_each(|who| g.open(who, screen));
    assert!((0..2).all(|who| g.sees(who, "Give back")));
    let put = json!({"do": "put", "entity": horse.0, "item": "plank", "amount": had});
    assert_eq!(g.send(0, put), json!({"ok": true}));
    g.run(120);

    // Bob sees what Ada stored, and takes it.
    let held = g.ask(1, json!({"ask": "chest", "entity": horse.0}));
    assert_eq!(held["stacks"][0]["item"], "plank", "{held}");
    g.click(1, "Take all");
    g.run(120);
    assert_eq!(g.stage.players[1].has("plank"), had);
    assert_eq!(g.ask(0, json!({"ask": "chest", "entity": horse.0}))["stacks"], json!([]));

    // Ada gives the horse back: her window closes, Bob's says that it is gone.
    g.click(0, "Give back");
    g.run(120);
    assert!(!g.desks[0].menus.is_open());
    assert!(g.stage.players.iter().all(|p| p.client.vehicles().is_empty()));
    assert!(g.desks[1].menus.is_open() && !g.sees(1, "Give back"));
}

#[test]
fn two_players_look_at_the_same_machine() {
    let mut g = Game::new("menus-machine");
    g.stage.conjure(0, &GOODS);
    let bench = g.put_up("shaping_bench", 0);
    g.run(30);
    (0..2).for_each(|who| g.open(who, Screen::Machine(u64::from(bench.0))));
    let recipe = |g: &Game, who: usize| g.stage.players[who].client.machine(bench).unwrap().recipe;
    let content = g.stage.content.clone();
    let name = |g: &Game, r: &str| g.desks[0].known.name("recipe", r);
    let (plank, beam) = (name(&g, "plank"), name(&g, "timber_beam"));

    // A bench opens on making by hand; its own running is the other side.
    (0..2).for_each(|who| g.click(who, "By itself"));
    // The other side comes with the next picture.
    g.run(1);

    // Ada chooses in her window, and Bob's shows it.
    g.click(0, &plank);
    g.run(120);
    assert_eq!(recipe(&g, 1), content.find_recipe("plank"));
    // Then both choose at the same moment: whoever comes last at the server counts, for both.
    g.click(1, &beam);
    g.click(0, &plank);
    g.run(120);
    assert_eq!(recipe(&g, 0), recipe(&g, 1));
    assert!(recipe(&g, 0).is_some());

    // The machine is taken down while Bob looks at it.
    g.stage.act(0, PlayerCommand::Remove { entity: bench });
    g.run(60);
    let gone = g.stage.attempt(1, PlayerCommand::SetSwitch { entity: bench, on: false });
    assert_eq!(gone, Err(Refusal::NoSuchThing {}));
    assert!(g.desks[1].menus.is_open(), "the window says that it is gone");
    g.click(1, "Close");
    assert!(!g.desks[1].menus.is_open());
}

#[test]
fn a_part_and_the_speed_one_sets_show_for_the_other() {
    let mut g = Game::new("menus-slots");
    g.stage.conjure(0, &GOODS);
    g.stage.conjure(0, &["broad_cutter"]);
    let bench = g.put_up("shaping_bench", 0);
    g.run(30);
    let see = |g: &mut Game, who| g.ask(who, json!({"ask": "machine", "entity": bench.0}));
    let recipe = json!({"do": "set_recipe", "entity": bench.0, "recipe": "plank"});
    assert_eq!(g.send(0, recipe), json!({"ok": true}));
    g.run(30);
    let slot = |machine: &Value| machine["slots"][0].clone();

    let bare = see(&mut g, 1);
    assert_eq!(slot(&bare)["slot"], "tool", "{bare}");
    assert_eq!(slot(&bare)["part"], "");
    // Only parts that the game carries out are offered.
    let content = g.stage.content.clone();
    for slot in bare["slots"].as_array().unwrap() {
        for choice in slot["choices"].as_array().unwrap() {
            let item = content.find_item(choice["part"].as_str().unwrap()).unwrap();
            assert!(content.part(item).is_some(), "{choice}");
        }
    }

    let put = |part: &str| json!({"do": "place_part", "entity": bench.0, "slot": "tool", "part": part});
    assert_eq!(g.send(0, put("broad_cutter")), json!({"ok": true}));
    g.run(120);
    assert_eq!(slot(&see(&mut g, 1))["part"], "broad_cutter");
    assert_ne!(see(&mut g, 1)["speed_pct"], bare["speed_pct"], "it works faster");

    // Bea takes it out again, and it comes into her bag.
    assert_eq!(g.send(1, put("")), json!({"ok": true}));
    g.run(120);
    assert_eq!(slot(&see(&mut g, 0))["part"], "");
    let cutter = content.find_item("broad_cutter").unwrap();
    assert_eq!(g.stage.players[1].client.bag().get(&cutter), Some(&1));

    let speed = json!({"do": "set_speed", "entity": bench.0, "speed": 60});
    assert_eq!(g.send(1, speed), json!({"ok": true}));
    g.run(120);
    assert_eq!(see(&mut g, 0)["speed"], 60.0);
}

#[test]
fn the_notebook_shows_the_factory_the_other_built() {
    let mut g = Game::new("menus-factory");
    g.stage.conjure(0, &GOODS);
    let bench = g.put_up("shaping_bench", 0);
    g.run(30);
    let recipe = json!({"do": "set_recipe", "entity": bench.0, "recipe": "peg"});
    assert_eq!(g.send(0, recipe), json!({"ok": true}));
    g.run(120);
    let shown = g.ask(1, json!({"ask": "factory"}));
    assert_eq!((&shown["machines"], &shown["working"]), (&json!(1), &json!(0)), "{shown}");
    assert_eq!(shown["troubles"][0]["about"], "plank", "{shown}");

    g.open(1, Screen::Notebook);
    g.click(1, "Your factory");
    g.run(30);
    assert!(g.sees(1, "1 × Shaping Bench: Waits for Plank"));
}

#[test]
fn what_one_sells_at_the_market_is_the_teams_money() {
    let mut g = Game::new("menus-market");
    g.stage.conjure(0, &["braced_frame", "brick", "linen_cloth", "plank"]);
    let hall = g.put_up("market_hall", 11000);
    g.run(30);
    let see = |g: &mut Game, who| g.ask(who, json!({"ask": "machine", "entity": hall.0}))["market"].clone();
    let planks = g.stage.players[0].has("plank");
    let first = see(&mut g, 1);
    let before = first["coins"].as_u64().unwrap();
    // The other sees the price that moves and when the bell rings next.
    assert!(first["bell"]["next_s"].as_f64().unwrap() > 0.0, "{first}");
    let pieces = g.ask(0, json!({"ask": "machine", "entity": hall.0}))["market"]["sell"].clone();
    let plank = pieces.as_array().unwrap().iter().find(|r| r["item"] == "plank").unwrap().clone();
    assert_eq!(plank["percent"], 100, "{pieces}");

    let sell = json!({"do": "sell", "entity": hall.0, "item": "plank", "amount": 10});
    assert_eq!(g.send(0, sell), json!({"ok": true}));
    g.run(120);
    assert_eq!(g.stage.players[0].has("plank"), planks - 10);
    let shown = see(&mut g, 1);
    assert!(shown["coins"].as_u64().unwrap() > before, "{shown}");

    // Nothing is on sale in the first stage, and the server says no.
    let buy = json!({"do": "buy", "entity": hall.0, "item": "plank", "amount": 1});
    g.send(1, buy);
    g.run(120);
    assert_eq!(see(&mut g, 1)["coins"], shown["coins"]);
    assert_eq!(g.send(1, json!({"do": "stop_crafting"})), json!({"ok": true}));

    // The same in the window.
    let planks = g.stage.players[0].has("plank");
    g.open(0, Screen::Machine(u64::from(hall.0)));
    g.click(0, "Sell 1 Plank");
    g.run(120);
    assert_eq!(g.stage.players[0].has("plank"), planks - 1);
}

#[test]
fn each_of_two_players_has_a_guild_and_both_see_it() {
    let mut g = Game::new("menus-guild");
    g.reach_the_guild_stage();
    g.open(0, Screen::Guild);
    g.click(0, "Join");
    g.run(60);
    let mine = g.ask(0, json!({"ask": "guild"}))["mine"].as_str().unwrap().to_owned();
    assert!(!mine.is_empty());
    let seen = g.ask(1, json!({"ask": "guild"}));
    assert_eq!(seen["mine"], "", "the other has their own choice to make");
    let mates =
        |v: &Value| v["guilds"].as_array().unwrap().iter().find(|x| x["id"] == mine.as_str()).unwrap()["mates"].clone();
    assert_eq!(mates(&seen), 1, "{seen}");
    assert_eq!(g.send(1, json!({"do": "choose_guild", "guild": "smiths"})), json!({"ok": true}));
    g.run(60);
    assert_eq!(g.ask(1, json!({"ask": "guild"}))["mine"], "smiths");
    // A furnace of the smith carries the craft, for both of them to see.
    g.stage.conjure(1, &["plank", "iron_strap", "limestone"]);
    let start = g.stage.players[1].client.me().pos;
    let command = g.stage.players[1].placing("hearth", start.x - 7000, start.z);
    let hearth = g.stage.build(1, command);
    g.run(60);
    let see = |g: &mut Game, who| g.ask(who, json!({"ask": "machine", "entity": hearth.0}));
    assert_eq!(see(&mut g, 0)["craft"], "smiths");

    // The smith makes a master work, and it goes on in every furnace of theirs.
    g.stage.conjure(1, &["plank", "iron_strap", "woven_belting"]);
    g.open(1, Screen::Guild);
    g.click(1, "Long Bellows");
    g.click(1, "Make");
    g.until("the master work", |g| see(g, 0)["craft_works"][0]["id"] == "long_bellows");
    let page = g.ask(1, json!({"ask": "guild"}));
    assert_eq!(page["guilds"][0]["rank"], 1, "{}", page["guilds"][0]);

    // Anybody of the team refines it, and only a smith can lend it a hand.
    g.stage.conjure(0, &["gear_shaft", "iron_axle"]);
    g.open(0, Screen::Machine(u64::from(hearth.0)));
    // A hearth that goes by itself has no side for one's own hands: that is the Clay Hearth's.
    for words in ["Refine", "Haste"] {
        g.click(0, words);
        g.run(2);
    }
    let steps = |g: &mut Game| see(g, 1)["refine"]["lines"][0]["steps"].clone();
    assert_eq!(steps(&mut g), 0);
    assert_eq!(g.send(0, json!({"do": "refine", "entity": hearth.0, "line": "haste"})), json!({"ok": true}));
    g.until("the step", |g| steps(g) == 1);
    assert_eq!((&see(&mut g, 0)["may_drive"], &see(&mut g, 1)["may_drive"]), (&json!(false), &json!(true)));
    assert_eq!(g.send(1, json!({"do": "lend_hand", "entity": hearth.0})), json!({"ok": true}));
    g.until("the hand", |g| see(g, 0)["aid_speed"].as_f64().is_some_and(|n| n > 0.0));
    assert!(see(&mut g, 1)["hands_rest"].as_f64().is_some_and(|n| n > 0.0), "the hands rest after that");
}

#[test]
fn springs_let_the_speed_lever_go_higher_for_both() {
    let mut g = Game::new("menus-springs");
    g.stage.conjure(0, &GOODS);
    g.stage.conjure(0, &["speed_spring"]);
    let bench = g.put_up("shaping_bench", 0);
    g.run(30);
    let see = |g: &mut Game, who| g.ask(who, json!({"ask": "machine", "entity": bench.0}));
    let fastest = |m: &Value| m["speeds"].as_array().and_then(|all| Some(all.last()?["speed"].clone()));
    let recipe = json!({"do": "set_recipe", "entity": bench.0, "recipe": "peg"});
    assert_eq!(g.send(0, recipe), json!({"ok": true}));
    g.until("usual speed", |g| fastest(&see(g, 1)) == Some(json!(100.0)));

    let spring = json!({"do": "place_part", "entity": bench.0, "slot": "boost2", "part": "speed_spring"});
    assert_eq!(g.send(0, spring), json!({"ok": true}));
    g.until("higher speed", |g| fastest(&see(g, 1)) == Some(json!(150.0)));
    let shown = see(&mut g, 1);
    let second = shown["slots"].as_array().unwrap().iter().find(|s| s["slot"] == "boost2").unwrap();
    assert_eq!(second["part"], "speed_spring");
    let speed = json!({"do": "set_speed", "entity": bench.0, "speed": 150});
    assert_eq!(g.send(1, speed), json!({"ok": true}));
    g.until("speed that the other one set", |g| see(g, 0)["speed"] == 150.0);
}

#[test]
fn the_rule_one_gives_a_sorting_gate_shows_for_the_other() {
    let mut g = Game::new("menus-sorter");
    g.stage.conjure(0, &["gear_pair", "steel_plate", "bronze_bearing", "plank"]);
    let at = g.stage.players[0].client.me().pos;
    let id = g.stage.content.find_transport("sorter").unwrap();
    let pos = ff_base::Pos::new(at.x + 4000, at.y, at.z);
    let kind = ff_api::BuildKind::Junction { id };
    let gate = g.stage.build(0, PlayerCommand::Place { kind, pos, turn: ff_api::QuarterTurn::new(0) });
    g.run(30);
    g.open(0, Screen::Machine(u64::from(gate.0)));
    g.click(0, "1: Products");
    g.run(10);
    g.click(0, "Plank");
    g.run(120);
    let shown = g.ask(1, json!({"ask": "machine", "entity": gate.0}));
    let first = &shown["sorter"]["exits"][0];
    assert_eq!((&first["rule"], &first["items"]), (&json!("items"), &json!(["plank"])), "{shown}");
    let wish = json!({"do": "set_filter", "entity": gate.0, "port": first["port"], "rule": "overflow"});
    assert_eq!(g.send(1, wish), json!({"ok": true}));
    g.run(120);
    assert_eq!(g.ask(0, json!({"ask": "machine", "entity": gate.0}))["sorter"]["exits"][0]["rule"], "overflow");
}

#[test]
fn a_cart_round_one_starts_is_the_others_too() {
    let goods = ["braced_frame", "cut_stone", "gear_shaft", "goods_cart", "rope"];
    rounds_of_two("menus-rounds", &goods, "cart_stop", "Cart rounds", "cart", 11_000);
}

#[test]
fn a_rail_round_one_starts_is_the_others_too() {
    let goods = ["steel_frame", "gearbox", "brick_panel", "goods_cart"];
    rounds_of_two("menus-rail", &goods, "rail_station", "Rail rounds", "rail_cart", 11_000);
}

fn rounds_of_two(name: &str, goods: &[&str], machine: &str, window: &str, vehicle: &str, north: i32) {
    let mut content = easy_content();
    // The hills of the test map have no room for two rail yards: here they are as small as a cart yard.
    let small = content.machine(content.find_machine("cart_stop").unwrap()).unwrap().size;
    let station = usize::from(content.find_machine("rail_station").unwrap().0);
    content.machines[station].size = small;
    let mut g = Game::on(Stage::with(name, FAST, content));
    let stranger = g.stage.join("Cy", 1);
    (0..3).for_each(|_| g.stage.conjure(0, goods));
    let here = g.put_up(machine, north);
    let there = g.put_up(machine, -north - 8000);
    g.run(30);
    g.open(0, Screen::Chest(u64::from(here.0)));
    g.click(0, window);
    g.run(30);
    g.click(0, "Bring to the yard");
    g.run(120);
    let see = |g: &mut Game, who| g.ask(who, json!({"ask": "chest", "entity": here.0}))["rounds"].clone();
    let shown = see(&mut g, 1);
    let route = &shown["routes"][0];
    assert_eq!(route["stops"][1]["yard"], there.0, "{shown}");
    let add = json!({"do": "add_cart", "route": route["route"], "kind": vehicle});
    assert_eq!(g.send(0, add), json!({"ok": true}), "{shown}");
    g.run(120);
    let shown = see(&mut g, 1);
    assert_eq!((&shown["routes"][0]["carts"], &shown["routes"][0]["on"][0]["kind"]), (&json!(1), &json!(vehicle)));
    // It is on the map of its team.
    let map = g.ask(1, json!({"ask": "map"}));
    assert_eq!(map["vehicles"][0]["kind"], vehicle, "{map}");
    assert_eq!(g.ask_stranger(stranger)["vehicles"], json!([]));
    // Bob rides along, and Ada sees him go with it.
    let cart = g.stage.players[1].client.carts()[0].entity;
    g.stage.act(1, PlayerCommand::Mount { entity: cart });
    g.run(60);
    assert_eq!(g.stage.players[1].client.me().riding, Some(cart));
    for who in 0..2 {
        let client = &g.stage.players[who].client;
        let at = if who == 1 { client.me().feet } else { client.others()[0].feet };
        let on = client.carts()[0].feet;
        assert!((at[0] - on[0]).hypot(at[2] - on[2]) < 1500.0 && at[1] - on[1] > 500.0, "{at:?} {on:?}");
    }
    g.stage.act(1, PlayerCommand::Dismount {});
    g.run(60);
    assert_eq!(g.stage.players[1].client.me().riding, None);
    // While it drives, what is done at a stop can still change.
    g.click(0, "1: Change");
    g.run(10);
    g.click(0, "1: Waits a minute");
    g.run(10);
    g.click(0, "Keep the changes");
    g.run(120);
    assert_eq!(see(&mut g, 1)["routes"][0]["stops"][0]["wait"], 0);
    // Another round, put together stop by stop, that takes only one thing.
    g.click(0, "Plan a round");
    g.run(10);
    g.click(0, "+ the yard");
    g.run(10);
    g.click(0, "+ this yard");
    g.run(10);
    g.click(0, "1: All goods");
    g.run(10);
    g.click(0, "Search a product");
    g.draw(0, vec![Event::Text("plank".into())]);
    g.run(10);
    g.click(0, "Plank");
    g.run(10);
    g.click(0, "Start this round");
    g.run(120);
    let shown = see(&mut g, 1);
    let of = |n: usize, key: &str| shown["routes"][1]["stops"][n][key].clone();
    assert_eq!(shown["routes"][1]["stops"].as_array().map(Vec::len), Some(3), "{shown}");
    assert_eq!((of(0, "only"), of(0, "load"), of(1, "load")), (json!("plank"), json!(true), json!(false)));
    let end = json!({"do": "end_round", "route": route["route"]});
    g.send(1, end.clone());
    g.run(60);
    assert_eq!(see(&mut g, 0)["routes"].as_array().unwrap().len(), 2, "a cart is on it");
}

#[test]
fn a_mark_set_on_the_map_is_the_others_too_and_no_strangers() {
    let mut g = Game::new("menus-map");
    let stranger = g.stage.join("Cy", 1);
    g.open(0, Screen::Map);
    g.open(1, Screen::Map);
    let map = |g: &mut Game, who| g.ask(who, json!({"ask": "map"}));
    g.until("both team lists", |g| {
        (0..2).all(|who| map(g, who)["team"].as_array().is_some_and(|team| !team.is_empty()))
    });
    // Each sees the other by name, and only the own team.
    for (who, other) in [(0, "Bob"), (1, "Ada")] {
        let team = map(&mut g, who)["team"].clone();
        assert_eq!(team.as_array().unwrap().len(), 1, "{team}");
        assert_eq!(team[0]["name"], other);
    }
    // A click on the land, beside where they stand, is a mark.
    let me = g.place(0, "Where you stand");
    let at = me + egui::vec2(90.0, 40.0);
    let press = |g: &mut Game, who, at| {
        g.draw(who, vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            let modifiers = Default::default();
            g.draw(who, vec![Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers }]);
        }
    };
    press(&mut g, 0, at);
    // TeamMap reaches the clients independently. Both must see the mark before
    // an empty list can mean that the removal has arrived.
    g.until("mark on both maps", |g| {
        (0..2).all(|who| map(g, who)["marks"].as_array().is_some_and(|marks| !marks.is_empty()))
    });
    let marks = map(&mut g, 1)["marks"].clone();
    assert_eq!(marks.as_array().unwrap().len(), 1, "{marks}");
    assert_eq!(marks[0]["kind"], "meet");
    assert_eq!(map(&mut g, 0)["marks"], marks);
    let theirs = g.ask_stranger(stranger);
    assert_eq!(theirs["marks"], json!([]));
    assert_eq!(theirs["team"], json!([]));
    // The other one takes it away with a click on it, seen from the same place.
    g.open(1, Screen::Map);
    let bob = g.place(1, "Where you stand");
    let (ada, mark) = (map(&mut g, 0)["me"].clone(), marks[0].clone());
    let theirs = map(&mut g, 1)["me"].clone();
    let far = |axis: &str, of: &Value| (of[axis].as_f64().unwrap() - theirs[axis].as_f64().unwrap()) as f32;
    let points_per_metre = 90.0 / (mark["x"].as_f64().unwrap() - ada["x"].as_f64().unwrap()) as f32;
    let on = bob + egui::vec2(far("x", &mark), -far("z", &mark)) * points_per_metre;
    press(&mut g, 1, on);
    g.until("mark removed from both maps", |g| (0..2).all(|who| map(g, who)["marks"] == json!([])));
    assert_eq!(map(&mut g, 0)["marks"], json!([]));
    assert_eq!(map(&mut g, 1)["marks"], json!([]));
    // What the team built is on the map, however it got there.
    ["braced_frame", "cut_stone", "gear_shaft", "rope"].iter().for_each(|i| g.stage.conjure(0, &[i]));
    g.put_up("cart_stop", 11_000);
    g.until("cart stop on the other map", |g| map(g, 1)["built"].as_array().is_some_and(|built| !built.is_empty()));
    assert!(!map(&mut g, 1)["built"].as_array().unwrap().is_empty());
    assert_eq!(g.ask_stranger(stranger)["built"], json!([]));
}

impl Game {
    /// What a player of another team, without menus of their own here, would be shown.
    fn ask_stranger(&mut self, player: usize) -> Value {
        let mut known = Known::new("en").unwrap();
        known.door(&mut self.stage.players[player].client).ask(&json!({"ask": "map"}))
    }

    fn send(&mut self, who: usize, wish: Value) -> Value {
        self.desks[who].known.door(&mut self.stage.players[who].client).send(&wish)
    }

    /// What the menus ask of the engine, without the sounds of the clicks.
    fn wants(&mut self, who: usize) -> Vec<Want> {
        self.desks[who].menus.wants().into_iter().filter(|w| !matches!(w, Want::Sound(_))).collect()
    }

    fn ask(&mut self, who: usize, question: Value) -> Value {
        self.desks[who].known.door(&mut self.stage.players[who].client).ask(&question)
    }
}

#[test]
fn the_build_menu_counts_the_real_bag() {
    let mut g = Game::new("menus-build");
    g.stage.conjure(0, &GOODS);
    let chest = |g: &mut Game, who: usize| {
        let menu = g.ask(who, json!({"ask": "build_menu"}));
        let groups = menu["groups"].as_array().unwrap().clone();
        let all = groups.iter().flat_map(|g| g["entries"].as_array().unwrap());
        all.clone().find(|e| e["kind"] == "machine" && e["id"] == "chest").unwrap().clone()
    };
    assert_eq!((chest(&mut g, 0)["can_pay"].clone(), chest(&mut g, 1)["can_pay"].clone()), (json!(true), json!(false)));

    // Chosen in the menu, then paid for on the server.
    g.open(0, Screen::Build);
    g.click(0, "Store");
    let name = g.desks[0].known.name("machine", "chest");
    g.click(0, &name);
    let hold = Want::Hold { kind: "machine".into(), id: "chest".into() };
    assert_eq!(g.wants(0), vec![hold]);
    let before = g.ask(0, json!({"ask": "bag"}));
    g.put_up("chest", 0);
    g.run(30);
    assert_ne!(g.ask(0, json!({"ask": "bag"})), before);
}

#[test]
fn things_made_by_hand_in_the_bag() {
    let mut g = Game::new("menus-bag");
    g.stage.conjure(0, &GOODS);
    let bench = g.put_up("shaping_bench", 0);
    g.run(30);
    g.open(0, Screen::Machine(u64::from(bench.0)));
    let (planks, pegs) = (g.stage.players[0].has("plank"), g.stage.players[0].has("peg"));
    let name = g.desks[0].known.name("recipe", "peg");
    g.click(0, &name);
    // One press of the key is one piece, though a run gives eight.
    g.click(0, "Craft 1");
    g.stage.until(60, "pegs", |s| s.players[0].has("peg") > pegs);
    g.run(60);
    let (left, made) = (g.stage.players[0].has("plank"), g.stage.players[0].has("peg"));
    assert_eq!((planks - left, made - pegs), (2, 1));
}

#[test]
fn a_thing_in_the_bag_lists_what_can_be_done_with_it() {
    let mut g = Game::new("menus-actions");
    g.stage.conjure(0, &["oak_log", "plank"]);
    g.run(30);
    g.open(0, Screen::Bag);
    let carried = |g: &mut Game, item: &str| format!("bag.carry {}", g.desks[0].known.name("item", item));
    let (plank, peg) = (g.desks[0].known.name("recipe", "plank"), g.desks[0].known.name("recipe", "peg"));

    // From the log to the planks: its list leads to the recipe, the key makes them.
    let had = g.stage.players[0].has("plank");
    let log = carried(&mut g, "oak_log");
    g.right_click(0, &log);
    g.run(6);
    g.click(0, &format!("Make {plank}"));
    g.run(6);
    g.click(0, "Craft 1");
    g.stage.until(60, "planks", |s| s.players[0].has("plank") > had);

    // What needs a bench is shown, says where, and can't be made from here.
    g.click(0, "Bag");
    g.run(6);
    let planks = carried(&mut g, "plank");
    g.right_click(0, &planks);
    g.run(6);
    g.click(0, "Show what it makes");
    g.until("the book", |g| g.sees(0, "Back to the thing"));
    g.click(0, &peg);
    g.run(6);
    // This world has the bench rule switched off (`craft_at_bench`), so it is made from here.
    assert!(g.sees(0, "Craft "), "made anywhere, as the server has it");
}

#[test]
fn a_stack_is_split_and_dropped_and_the_other_picks_it_up() {
    let mut g = Game::new("menus-split");
    g.stage.conjure(0, &["plank"]);
    g.run(30);
    let had = g.stage.players[0].has("plank");
    assert!(had > 3, "{had}");
    let item = g.stage.content.find_item("plank").unwrap();
    let held = |s: &Stage, who: usize| -> Vec<u32> {
        s.players[who].client.slots().iter().flatten().filter(|s| s.item == item).map(|s| s.amount).collect()
    };
    g.open(0, Screen::Bag);
    let planks = format!("bag.carry {}", g.desks[0].known.name("item", "plank"));
    g.right_click(0, &planks);
    g.run(6);
    g.click(0, "Split in half");
    g.stage.until(30, "two stacks", |s| held(s, 0) == [had - had / 2, had / 2]);
    g.run(30);
    g.right_click(0, &planks);
    g.run(6);
    g.click(0, "Drop all");
    g.stage.until(30, "the parcel at both", |s| held(s, 0).is_empty() && !s.players[1].client.parcels().is_empty());
    let (entity, there) = {
        let parcel = g.stage.players[1].client.parcels().iter().next().unwrap();
        (*parcel.0, parcel.1.items.clone())
    };
    assert_eq!(there, [(item, had)]);
    let before = held(&g.stage, 1).iter().sum::<u32>();
    g.stage.act(1, PlayerCommand::Take { entity, item, amount: had });
    g.stage.until(30, "picked up", |s| {
        held(s, 1).iter().sum::<u32>() == before + had && s.players.iter().all(|p| p.client.parcels().is_empty())
    });
}

#[test]
fn what_is_dropped_from_the_bag_on_an_expedition_lies_there() {
    let mut s = Stage::new("menus-drop", FAST);
    let at = s.map.start(ff_api::TeamId(0));
    let mut pack = ff_terrain::Pack::read(&s.map.to_pack()).unwrap();
    let place = |kind: &str, x| ff_terrain::Place { kind: kind.into(), x: at.x + x, z: at.z };
    pack.places.extend([place("entrance", 0), place("entrance", 3000), place("exit", 3000)]);
    let round = std::sync::Arc::new(ff_terrain::Map::from_pack(&s.content, &pack.write()).unwrap());
    s.server.take().unwrap().stop().unwrap();
    s.start(ff_server::Options { round_maps: vec![round.clone()], ..open() });
    let mut desks = vec![];
    for name in ["Ada", "Bob"] {
        let address = s.invitation();
        let client = s.client(&address, name, 0).with_round_land(round.clone());
        s.players.push(Player { client, notes: vec![] });
        let n = s.players.len() - 1;
        s.until(30, "a bag", |s| !s.players[n].client.slots().is_empty());
        let mut known = Known::new("en").unwrap();
        let menus = Menus::new(&known.door(&mut s.players[n].client));
        desks.push(Desk { menus, known, now: 0.0, refused: vec![], told: vec![], heard: 0 });
    }
    let mut g = Game { stage: s, desks };
    g.stage.conjure(0, &["plank"]);
    g.run(30);
    let home = g.stage.players[0].client.world_id();
    (0..2).for_each(|n| g.stage.players[n].client.ready(true));
    let away = |c: &ff_client_core::Client| c.world_id() != home && !c.slots().is_empty();
    g.stage.until(30, "the round", |s| s.players.iter().all(|p| away(&p.client)));
    g.run(60);
    g.desks.iter_mut().for_each(|d| d.heard = 0);
    g.open(0, Screen::Bag);
    let had = g.stage.players[0].has("plank");
    assert!(had > 1, "the planks came along: {had}");
    let planks = format!("bag.carry {}", g.desks[0].known.name("item", "plank"));
    g.right_click(0, &planks);
    g.run(6);
    g.click(0, "Drop one");
    g.stage.until(30, "one less", |s| s.players[0].has("plank") == had - 1);
    g.run(30);
    g.right_click(0, &planks);
    g.run(6);
    g.click(0, "Drop all");
    g.stage.until(30, "none left", |s| s.players[0].has("plank") == 0);
}

#[test]
fn a_machine_says_what_it_waits_for() {
    let mut g = Game::new("menus-states");
    g.stage.conjure(0, &GOODS);
    let bench = g.put_up("shaping_bench", 0);
    let see = |g: &mut Game, who| g.ask(who, json!({"ask": "machine", "entity": bench.0}));
    g.until("bench without a recipe", |g| see(g, 1)["state"] == "no_recipe");
    let recipe = g.stage.content.find_recipe("peg");
    g.stage.act(0, PlayerCommand::SetRecipe { entity: bench, recipe });
    g.until("recipe that the other sees", |g| see(g, 1)["state"] != "no_recipe");
    let waits = see(&mut g, 1);
    assert_eq!((waits["state"].as_str(), waits["about"].as_str()), (Some("waiting"), Some("plank")));

    let put = g.stage.players[0].put(bench, "plank", 20);
    g.stage.act(0, put);
    g.until("bench at work", |g| see(g, 1)["state"] == "working");
    g.stage.act(1, PlayerCommand::SetSwitch { entity: bench, on: false });
    g.until("bench switched off", |g| see(g, 0)["state"] == "off");

    // Far away nothing is made up.
    assert_eq!(g.ask(0, json!({"ask": "machine", "entity": 99999})).get("state"), None);
    let wish = json!({"do": "set_speed", "entity": bench.0, "speed": 150});
    assert_eq!(g.send(0, wish), json!({"ok": true}));
    g.run(30);
    assert_eq!(see(&mut g, 1)["speed"], 100.0, "without a speed part it goes no faster");
    let lever = see(&mut g, 0)["speeds"].as_array().unwrap().clone();
    assert_eq!(lever.last().unwrap()["speed"], 100.0, "and the lever says so");
}

/// Who may know it, and that nobody gets in without it, is tested at the server.
#[test]
fn the_stage_shows_the_code_for_friends() {
    let mut g = Game::new("menus-code");
    let code = g.stage.players[0].client.join_code().expect("a code").to_owned();
    assert_eq!(code.len(), 8);
    for who in 0..2 {
        assert_eq!(g.ask(who, json!({"ask": "stage"}))["join_code"], code, "both are in the same team");
    }
}

#[test]
fn each_is_told_who_came_and_what_they_made() {
    let mut g = Game::new("menus-news");
    let heard = |g: &mut Game, who: usize, what: &str| {
        g.draw(who, vec![]);
        g.desks[who].told.iter().rfind(|n| n["what"] == what).cloned()
    };
    g.until("word that the other came", |g| heard(g, 0, "joined").is_some_and(|n| n["name"] == "Bob"));
    g.stage.conjure(0, &["plank"]);
    g.until("word of what was made", |g| heard(g, 0, "crafted").is_some_and(|n| n["item"] == "plank"));
    assert!(heard(&mut g, 1, "crafted").is_none(), "that goes to whoever made it");
}

#[test]
fn the_sound_knows_friends_from_strangers() {
    let mut g = Stage::new("sound-teams", FAST);
    let (ada, _bob, carl) = (g.join("Ada", 0), g.join("Bob", 0), g.join("Carl", 1));
    let friends = |g: &Stage, who: usize| {
        let all = ff_game::walkers(&g.players[who].client);
        assert!(all[0].own && all[1..].iter().all(|w| !w.own));
        all[1..].iter().map(|w| w.friend).collect::<Vec<_>>()
    };
    g.until(20, "a friend in sight", |g| friends(g, ada) == [true]);
    // Carl's team starts 256 m further east, and strangers are seen from 80 m.
    let west =
        PlayerCommand::Move { right: Axis::new(0), forward: Axis::new(127), turn: 49152, jump: false, sprint: true };
    g.players[carl].client.send(west);
    g.until(40, "a stranger in sight", |g| friends(g, ada).len() == 2);
    assert_eq!(friends(&g, ada).iter().filter(|f| **f).count(), 1);
    assert!(friends(&g, carl).iter().all(|f| !f));
}

#[test]
fn the_settings_copy_an_invitation() {
    let mut g = Game::new("menus-invite");
    g.run(30);
    g.open(1, Screen::Settings);
    g.click(1, "Playing together");
    (0..3).for_each(|_| g.draw(1, vec![]));
    g.click(1, "Copy an invitation");
    let line = match &g.wants(1)[..] {
        [Want::Copy(line)] => line.parse::<ff_screens::start::Invitation>().unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(line.address, g.stage.server.as_ref().unwrap().invitation());
    assert_eq!(Some(line.code.as_str()), g.stage.players[0].client.join_code());
    g.open(1, Screen::Settings);
    g.click(1, "Main menu");
    assert_eq!(g.wants(1), vec![], "asked first");
    (0..3).for_each(|_| g.draw(1, vec![]));
    g.click(1, "Yes, to the menu");
    assert_eq!(g.wants(1), vec![Want::Home]);
}

/// The lobby brings a player in before the engine has a handle.
#[test]
#[allow(unsafe_code)]
fn a_client_that_ran_before_tells_what_stands_there() {
    use ff_client_core::c::{ff_close, ff_frame, ff_update, FfClient};
    let mut g = Game::new("menus-early");
    g.stage.conjure(0, &GOODS);
    g.put_up("chest", 0);
    let (content, land, address) = (g.stage.content.clone(), g.stage.map.clone(), g.stage.server().invitation());
    let team = g.stage.players[0].client.team();
    let secret = "the secret of the third one";
    let mut cid = ff_client_core::Client::connect(content, land, &address, "Cid", team, secret).unwrap();
    for _ in 0..2000 {
        if cid.came_in() {
            break;
        }
        g.stage.frame();
        cid.update(STEP_US);
    }
    assert!(cid.came_in());
    let handle = Box::into_raw(Box::new(FfClient::running(cid)));
    // SAFETY: the handle is open until `ff_close`.
    unsafe {
        ff_update(handle, STEP_US);
        assert_eq!((*ff_frame(handle)).built_count, 1);
        ff_update(handle, STEP_US);
        assert_eq!((*ff_frame(handle)).built_count, 0, "only once");
        ff_close(handle);
    }
}

/// What Ada does counts for Bob, too.
#[test]
fn a_team_learns_together() {
    let mut g = Game::new("menus-lesson");
    g.run(90);
    // The joiner's lesson: a bench that makes cogs, and fifty of them.
    let cogs = |g: &Game| {
        let joinery = g.stage.content.unlocks.iter().position(|u| u.id == "joinery").unwrap();
        let lessons = &g.stage.players[1].client.progress().lessons;
        let lesson = lessons.iter().find(|l| usize::from(l.unlock.0) == joinery).unwrap();
        // Building, running, joining, making.
        lesson.have[3]
    };
    assert_eq!(cogs(&g), 0);
    g.stage.conjure(0, &["cog_wheel"]);
    g.run(90);
    assert!(cogs(&g) > 0);
    // Under the lesson each of the two gets the same tip.
    let tips = [0, 1].map(|who| g.lesson(who)["tip"].as_str().unwrap().to_owned());
    assert!(tips[0].starts_with("tip."), "{tips:?}");
    assert_eq!(tips[0], tips[1]);

    g.stage.conjure(0, &["plank", "peg", "rope", "iron_bar", "nail", "iron_strap", "timber_beam", "cog_wheel"]);
    g.stage.conjure(0, &["stone_axe", "stone_pick"]);
    g.run(90);
    let lessons = &g.stage.players[1].client.progress().lessons;
    let first = g.stage.content.unlocks.iter().position(|u| u.id == "first_camp").unwrap();
    let first = lessons.iter().find(|l| usize::from(l.unlock.0) == first).unwrap();
    assert_eq!(first.done, 0b11, "an axe, a pickaxe, planks and bars");

    // A lesson of a later stage: the raid gate's first task is a wall store.
    let gate = |g: &Game| {
        let gate = g.stage.content.unlocks.iter().position(|u| u.id == "the_raid_gate").unwrap();
        let lessons = &g.stage.players[1].client.progress().lessons;
        lessons.iter().find(|l| usize::from(l.unlock.0) == gate).unwrap().done
    };
    assert_eq!(gate(&g), 0);
    g.stage.conjure(0, &["brick_panel", "iron_fitting", "cut_stone"]);
    let store = g.put_up("wall_store", 0);
    g.run(90);
    assert_eq!(gate(&g), 0b1);

    // Both read there what it feeds.
    let start = g.stage.players[0].client.me().pos;
    let id = g.stage.content.find_structure("palisade").unwrap();
    let pos = ff_base::Pos::new(start.x, start.y, start.z + 5000);
    let kind = ff_api::BuildKind::Structure { id };
    g.stage.build(0, PlayerCommand::Place { kind, pos, turn: ff_api::QuarterTurn::new(0) });
    // The walls eat every 10 seconds.
    g.run(660);
    for who in 0..2 {
        let seen = g.ask(who, json!({"ask": "wall_store", "entity": store.0}));
        assert_eq!((&seen["walls"][0]["structure"], &seen["walls"][0]["count"]), (&json!("palisade"), &json!(1)));
        assert!(seen["eats"][0]["per_day"].as_f64().is_some_and(|n| n > 0.0), "{seen}");
        assert!(seen["lasts_h"] == 0.0 && seen["tools_most"] == 3 && seen["joined"] == 1, "{seen}");
        // To the engine it is a store like others.
        let screen = g.engine_opens(who, "chest", store.0.into());
        assert_eq!(screen, Screen::WallStore(store.0.into()));
    }
}

#[test]
fn what_no_bag_can_hold_lies_there_for_the_team() {
    let mut g = Game::new("menus-parcel");
    // Bob builds a chest and puts rope into it. Ada carries nothing of either.
    g.stage.conjure(1, &GOODS);
    let at = g.stage.players[0].client.me().pos;
    let command = g.stage.players[1].placing("chest", at.x + 4000, at.z);
    let chest = g.stage.build(1, command);
    let put = g.stage.players[1].put(chest, "rope", 5);
    g.stage.act(1, put);
    // Ada's bag is full to the last slot.
    while g.stage.players[0].client.slots().iter().any(Option::is_none) {
        let more = g.stage.players[0].conjuring("nail");
        let had = g.stage.players[0].has("nail");
        g.stage.act(0, more);
        g.stage.until(10, "nails", |s| s.players[0].has("nail") > had);
    }
    g.run(30);

    // She takes the chest down with her hands, looking at it.
    let eye = |g: &Game, who: usize| {
        let [x, y, z] = g.stage.players[who].client.me().feet;
        [x, y + 1700.0, z]
    };
    let towards = |from: [f64; 3], to: ff_base::Pos, up: f64| {
        [f64::from(to.x) - from[0], f64::from(to.y) + up - from[1], f64::from(to.z) - from[2]]
    };
    let at = g.stage.players[0].client.building().solid(chest).unwrap();
    let middle = ff_base::Pos::new((at.low.x + at.high.x) / 2, (at.low.y + at.high.y) / 2, (at.low.z + at.high.z) / 2);
    g.stage.players[0].client.hold(Some(Choice::Remove));
    for held in std::iter::once(0).chain([key::PLACE; 90]).chain([0; 30]) {
        g.stage.frame();
        let from = eye(&g, 0);
        let fingers = Fingers { held, pressed: 0, raise: 0 };
        g.stage.players[0].client.handle(from, towards(from, middle, 0.0), Some(fingers), 1.0 / 60.0);
    }
    g.stage.players[0].client.hold(None);
    g.stage.until(10, "the parcel", |s| (0..2).all(|p| s.players[p].client.parcels().len() == 1));
    assert!(g.stage.players[0].client.building().get(chest).is_none(), "the chest is gone");
    let (&parcel, lies) = g.stage.players[0].client.parcels().iter().next().unwrap();
    let pos = lies.pos;

    // Bob looks at it and presses the key to open things.
    g.stage.frame();
    let from = eye(&g, 1);
    let fingers = Fingers { held: key::USE, pressed: key::USE, raise: 0 };
    let (_, felt) = g.stage.players[1].client.handle(from, towards(from, pos, 200.0), Some(fingers), 1.0 / 60.0);
    assert!(felt.contains(&Felt::Uses(parcel)), "{felt:?}");

    let screen = Screen::Chest(u64::from(parcel.0));
    g.run(30);
    (0..2).for_each(|who| g.open(who, screen));
    assert!((0..2).all(|who| g.sees(who, "Take all")));
    assert!(!g.sees(1, "Store what the chest already has"), "nothing goes into a parcel");

    let had = g.stage.players[1].has("rope");
    g.click(1, "Take all");
    g.run(120);
    assert!(g.stage.players[1].has("rope") >= had + 5, "the rope of the chest came along");
    assert!((0..2).all(|who| g.stage.players[who].client.parcels().is_empty()), "nothing is left");
    assert!(g.desks.iter().all(|d| !d.menus.is_open()), "the screens close with it");
    assert!(g.desks.iter().all(|d| d.refused.is_empty()));
}

#[test]
fn a_belt_one_swaps_is_the_faster_one_for_the_other_too() {
    let mut g = Game::new("menus-swap");
    (0..2).for_each(|_| g.stage.conjure(0, &GOODS));
    (0..2).for_each(|_| g.stage.conjure(0, &["belt_roller", "woven_belting"]));
    let (a, b) = (g.put_up("chest", 0), g.put_up("chest", 6000));
    g.run(30);
    let content = g.stage.players[0].client.content().clone();
    let [slow, fast] = ["belt_1", "belt_2"].map(|id| content.find_transport(id).unwrap());
    let port = |entity, port| ff_api::PortRef { entity, port };
    let lay = ff_api::PlayerCommand::PlaceLine { kind: slow, from: port(a, 1), to: port(b, 0), via: vec![] };
    let belt = g.stage.build(0, lay);
    g.run(30);
    g.stage.players[0].client.send(ff_api::PlayerCommand::Replace { entity: belt, kind: fast });
    g.run(120);
    for who in 0..2 {
        let kinds: Vec<_> = g.stage.players[who]
            .client
            .building()
            .all()
            .filter_map(|(_, built)| match built.shape {
                ff_client_core::Shape::Line { kind, .. } => Some(kind),
                _ => None,
            })
            .collect();
        assert_eq!(kinds, vec![fast], "player {who}: {:?}", g.stage.players[0].notes.last());
    }
}

#[test]
fn both_see_the_raid_hour_and_why_they_can_not_sign_up_yet() {
    let mut g = Game::new("menus-raid");
    g.run(90);
    for who in 0..2 {
        let raid = g.ask(who, json!({"ask": "raid"}));
        assert!(raid["starts_s"].as_f64().is_some_and(|s| s > 0.0 && s <= 3600.0), "{raid}");
        assert!(raid["members"][0]["me"] == true && raid["refused"] == "stage", "{raid}");
    }
    let wish = json!({"do": "raid_agree", "yes": true});
    assert_eq!(g.send(0, wish), json!({"ok": true}));
    g.until("no from the server before stage 3", |g| {
        g.stage.players[0].notes.iter().any(|n| matches!(n, Note::Refused { .. }))
    });
}

#[test]
fn the_makers_mark_one_chooses_is_the_others_too() {
    let mut g = Game::new("menus-mark");
    let team = g.stage.players[0].client.team();
    assert_eq!(g.stage.players[1].client.crest(team), 1, "a team begins with the mark of its number");
    g.open(0, Screen::Team);
    g.open(1, Screen::Team);
    g.click(0, "Maker's mark 9");
    for who in 0..2 {
        g.until("new mark", |g| g.stage.players[who].client.crest(team) == 9);
        g.until("word of the other", |g| g.ask(who, json!({"ask": "team"}))["members"][1]["seen"] == true);
        let about = g.ask(who, json!({"ask": "team"}));
        assert_eq!(about["mark"], 9);
        // Each sees itself first and then the other, with their name and looks.
        let members = about["members"].as_array().unwrap();
        assert_eq!(members.len(), 2, "{members:?}");
        assert!(members[0]["me"] == true && members[1]["me"] == false, "{members:?}");
        assert_eq!(members[1]["name"], ["Bob", "Ada"][who]);
    }
    assert_eq!(g.desks[0].refused, Vec::<&str>::new());
}

#[test]
fn both_see_the_guild_clocks_and_one_far_off_takes_nothing() {
    let mut g = Game::new("menus-clocks");
    (0..2).for_each(|_| g.stage.conjure(0, &["cog_wheel", "rope"]));
    g.run(60);
    let clocks = |g: &mut Game, who| g.ask(who, json!({"ask": "clocks"}))["clocks"].clone();
    let nearest = clocks(&mut g, 0)[0].clone();
    assert_eq!(clocks(&mut g, 1)[0]["id"], nearest["id"]);
    assert!(nearest["here"] == false && nearest["away_m"].as_f64().is_some_and(|m| m > 20.0), "{nearest}");
    assert!(!nearest["missing"].as_array().unwrap().is_empty(), "{nearest}");
    let wish = json!({"do": "clock_bring", "clock": "wreckers_clock"});
    assert_eq!(g.send(0, wish), json!({"ok": true}));
    g.until("refusal: too far from it", |g| g.stage.players[0].notes.iter().any(|n| matches!(n, Note::Refused { .. })));
    g.open(0, Screen::Stage);
    g.click(0, "Clocks");
    g.run(30);
    assert!(g.sees(0, nearest["name"].as_str().unwrap()));
}

/// Only a prospector hears the rod. What it says and what is found with it is on the map of both.
#[test]
fn what_the_rod_tells_one_is_on_the_map_of_both() {
    let mut g = Game::new("menus-ground");
    let ground = |g: &mut Game, who| g.ask(who, json!({"ask": "ground"}));
    assert_eq!(ground(&mut g, 0)["rod"], Value::Null);
    g.reach_the_guild_stage();
    assert_eq!(g.send(0, json!({"do": "choose_guild", "guild": "prospectors"})), json!({"ok": true}));
    g.until("the rod on the map", |g| ground(g, 0)["rod"].is_object());
    assert_eq!(ground(&mut g, 1)["rod"], Value::Null, "the other is no prospector");
    g.stage.conjure(0, &["hazel_rod"]);
    g.run(30);
    g.open(0, Screen::Map);
    g.run(30);
    g.click(0, "Listen");
    g.until("the rod in the hands", |g| ground(g, 0)["rod"]["listens"].is_number());
    g.until("an answer for both", |g| [0, 1].iter().all(|who| ground(g, *who)["heard"][0].is_object()));
    let [mine, theirs] = [0, 1].map(|who| ground(&mut g, who));
    assert_eq!(mine["heard"], theirs["heard"]);
    assert!(mine["heard"][0]["far"].as_f64().is_some_and(|m| m > 0.0), "{mine}");
    // The news itself can come a moment after the map has it.
    g.until("the news for the other", |g| {
        g.stage.players[1].notes.iter().any(|n| matches!(n, Note::Event(ff_api::Event::Listened { .. })))
    });
}

/// One puts an axe together and gives it another haft on the page of tools. The other sees just that axe in the hand.
#[test]
fn the_tool_one_puts_together_is_what_the_other_sees() {
    let mut g = Game::new("menus-tools");
    (0..2).for_each(|_| g.stage.conjure(0, &["iron_bar", "birch_log", "plank"]));
    g.run(30);
    let axe = |make: [u8; 4], piece: u64| json!({"ask": "tools", "tool": "axe", "make": make, "piece": piece});
    g.open(0, Screen::Tools);
    g.click(0, "Splitting Head");
    g.click(0, "Birch");
    assert!(g.sees(0, "Make it"));
    // The blows on the anvil are a game of their own.
    let about = g.ask(0, axe([1, 0, 1, 0], 0));
    assert_eq!((&about["why"], &about["forge"]), (&json!(""), &json!(true)), "{about}");
    let work = [80, 80, 80, 80, 80, 80];
    let wish = json!({"do": "parts_make", "item": about["item"], "base": about["base"], "parts": [], "work": work});
    assert_eq!(g.send(0, wish), json!({"ok": true}));
    g.until("the new axe", |g| g.ask(0, axe([1, 0, 1, 0], 0))["own"][0]["on"] == true);
    let content = g.stage.players[1].client.content().clone();
    let (ada, item) = (g.stage.players[0].client.player().unwrap(), content.find_item("felling_hatchet").unwrap());
    let seen = |g: &Game| g.stage.players[1].client.own_gear().1.make_of(&content, ada, item);
    g.until("the axe in the other's eyes", |g| seen(g) == Some([2, 1, 2, 1]));
    // The page opens with the axe that is in the hand. A new haft needs no anvil.
    g.open(0, Screen::Bag);
    g.open(0, Screen::Tools);
    g.click(0, "Oak");
    g.run(2);
    g.click(0, "Change it");
    g.until("the other haft", |g| seen(g) == Some([2, 1, 1, 1]));
    assert_eq!(g.desks[0].refused, Vec::<&str>::new());
    assert_eq!(g.ask(1, axe([0, 0, 0, 0], 0))["own"], json!([]), "it is Ada's alone");
}

impl Game {
    /// Delivers until the team is far enough for guilds.
    fn reach_the_guild_stage(&mut self) {
        for _ in 0..200 {
            let team = self.stage.players[0].client.progress().clone();
            if self.ask(0, json!({"ask": "guild"}))["open"] == true {
                return;
            }
            let content = self.stage.players[0].client.content().clone();
            let Some(next) = team.delivery.iter().find(|d| d.missing > 0) else { return };
            let id = content.item(next.item).unwrap().id.clone();
            if self.stage.players[0].has(&id) == 0 {
                self.stage.conjure(0, &[&id]);
            }
            assert_eq!(self.send(0, json!({"do": "deliver", "item": id})), json!({"ok": true}));
            self.run(20);
        }
    }

    fn lesson(&mut self, who: usize) -> Value {
        let (d, p) = (&mut self.desks[who], &mut self.stage.players[who]);
        d.known.door(&mut p.client).ask(&json!({"ask": "lesson"}))
    }

    /// Turns to where the arrow of the hint points and walks, until the hint says one is there.
    fn follow_the_arrow(&mut self, who: usize) {
        for _ in 0..600 {
            let hint = self.lesson(who)["hint"].clone();
            let (Some(far), Some(bearing)) = (hint["m"].as_f64(), hint["bearing"].as_f64()) else {
                panic!("no way is shown: {hint}");
            };
            let there = far <= 1.0;
            let turn = self.stage.players[who].client.me().turn;
            let turn = turn.wrapping_add((bearing * 65536.0).round() as u32 as u16);
            let forward = Axis::new(if there { 0 } else { 127 });
            let walk = PlayerCommand::Move { right: Axis::new(0), forward, turn, jump: false, sprint: far > 8.0 };
            self.stage.players[who].client.send(walk);
            self.run(6);
            if there {
                return;
            }
        }
        panic!("never got there: {}", self.lesson(who)["hint"]);
    }

    /// Walks to the nearest place with this item, as someone does who sees it.
    fn walk_to(&mut self, who: usize, item: &str) {
        let content = self.stage.content.clone();
        let wanted = content.find_item(item).unwrap();
        for _ in 0..600 {
            let client = &self.stage.players[who].client;
            let at = client.me().pos;
            let gives = |r| content.resource(r).is_some_and(|r| r.item == wanted);
            let places = client.land().surface_deposits().filter(|(_, d)| gives(d.resource));
            let (_, place) = places.min_by_key(|(_, d)| d.pos.distance2(at)).unwrap();
            let (dx, dz) = (f64::from(place.pos.x - at.x), f64::from(place.pos.z - at.z));
            let far = dx.hypot(dz) / 1000.0;
            let turn = (dx.atan2(dz) / std::f64::consts::TAU).rem_euclid(1.0) * 65536.0;
            let forward = Axis::new(if far <= 1.0 { 0 } else { 127 });
            let walk =
                PlayerCommand::Move { right: Axis::new(0), forward, turn: turn as u16, jump: false, sprint: far > 8.0 };
            self.stage.players[who].client.send(walk);
            self.run(6);
            if far <= 1.0 {
                return;
            }
        }
        panic!("never got to the {item}");
    }

    /// Gathers at the nearest place with `from` until the bag holds so many of `item`.
    fn gather(&mut self, who: usize, from: &str, item: &str, amount: u32) {
        let content = self.stage.content.clone();
        let wanted = content.find_item(from).unwrap();
        let client = &self.stage.players[who].client;
        let at = client.me().pos;
        let gives = |r| content.resource(r).is_some_and(|r| r.item == wanted);
        let places = client.land().surface_deposits().filter(|(_, d)| gives(d.resource));
        let (deposit, _) = places.min_by_key(|(_, d)| d.pos.distance2(at)).unwrap();
        self.stage.act(who, PlayerCommand::Mine { deposit });
        self.stage.until(60, item, |s| s.players[who].has(item) >= amount);
        // A step ends the gathering.
        for right in [127, 0] {
            self.stage.players[who].client.send(walk(right, 0));
            self.run(6);
        }
    }
}

/// A new team is told what bare hands get first, and once a tool is made of it, follows the arrow
/// to the logs its second task needs.
#[test]
fn a_new_team_is_led_to_what_it_has_to_gather() {
    // The real content: nothing is unlocked yet.
    let mut g = Game::on(Stage::with("menus-first-task", FAST, ff_client_core::content().unwrap()));
    g.run(30);
    let first = g.lesson(0);
    assert_eq!((&first["unlock"], &first["hint"]["say"]), (&json!("first_camp"), &json!("hint.sticks")), "{first}");
    assert_eq!(first["hint"]["item"], "stick");
    // Bare hands get sticks off the oaks and stones off the ore.
    g.walk_to(0, "oak_log");
    g.gather(0, "oak_log", "stick", 10);
    g.walk_to(0, "iron_ore");
    g.gather(0, "iron_ore", "loose_stone", 13);
    for tool in ["stone_axe", "stone_pick"] {
        let recipe = g.stage.content.find_recipe(tool).unwrap();
        g.stage.act(0, PlayerCommand::CraftByHand { recipe, times: 1 });
        g.stage.until(60, tool, |s| s.players[0].has(tool) == 1);
    }
    g.run(90);
    let then = g.lesson(0);
    assert_eq!(then["tasks"][0]["done"], true, "{then}");
    assert_eq!((&then["hint"]["say"], &then["hint"]["item"]), (&json!("hint.gather_at"), &json!("oak_log")), "{then}");
    g.follow_the_arrow(0);
    g.gather(0, "oak_log", "oak_log", 20);
    g.run(90);
    assert_eq!(g.lesson(0)["hint"]["say"], "hint.by_hand", "{}", g.lesson(0));
    // Bob carries no axe yet, so he is sent for sticks, for one of his own.
    assert_eq!(g.lesson(1)["hint"]["item"], "stick", "{}", g.lesson(1));
}

/// With the sword or the fists up, planks can still be made: the page puts them away first.
#[test]
fn making_by_hand_puts_the_sword_away() {
    let mut g = Game::new("menus-craft-armed");
    g.run(90);
    g.stage.conjure(0, &["oak_log"]);
    g.stage.act(0, PlayerCommand::Draw {});
    g.run(90);
    assert!(g.stage.players[0].client.can(&PlayerCommand::Sheathe {}).is_ok(), "the sword is out");
    let before = g.stage.players[0].has("plank");
    let said = g.send(0, json!({"do": "craft_by_hand", "recipe": "plank", "times": 1}));
    assert_eq!(said, json!({"ok": true}));
    g.stage.until(30, "planks", |s| s.players[0].has("plank") > before);
}

/// One press on the crafting screen is one run: none follows by itself.
#[test]
fn one_press_makes_one_run_of_planks() {
    let mut g = Game::new("menus-hold");
    g.stage.conjure(0, &["oak_log"]);
    g.run(30);
    g.open(0, Screen::Craft);
    let name = g.desks[0].known.name("recipe", "plank");
    g.click(0, &name);
    let made = |g: &Game| g.desks[0].told.iter().filter(|n| n["what"] == "crafted" && n["item"] == "plank").count();
    let before = made(&g);
    g.click(0, "Craft ");
    g.until("the run", |g| made(g) > before);
    g.run(60 * 10);
    assert_eq!(made(&g), before + 1, "nothing more is made");
    assert_eq!(g.desks[0].refused, Vec::<&str>::new());
}

/// A tool and a weapon go from the bag onto a number and from there into the hand, and the other player sees the tool.
#[test]
fn a_number_brings_the_tool_and_the_weapon_into_the_hand() {
    let mut g = Game::new("menus-numbers");
    g.stage.conjure(0, &["stone_pick", "stone_axe", "fine_axe"]);
    g.run(30);
    g.desks[0].menus.play.slots = vec![Default::default(); 10];
    g.open(0, Screen::Bag);
    for (item, slot) in [("stone_axe", "quick 1"), ("fine_axe", "quick 2"), ("stone_pick", "quick 3")] {
        let from = g.place(0, &format!("bag.carry {}", g.desks[0].known.name("item", item)));
        let to = g.place(0, slot);
        for (pos, pressed) in [(from, true), (to, false)] {
            let (button, modifiers) = (PointerButton::Primary, Default::default());
            g.draw(0, vec![Event::PointerMoved(pos)]);
            g.draw(0, vec![Event::PointerButton { pos, button, pressed, modifiers }]);
        }
        g.run(2);
    }
    let put: Vec<Want> = g.desks[0].menus.wants().into_iter().filter(|w| matches!(w, Want::Slot { .. })).collect();
    let want = |slot, id: &str| Want::Slot { slot, kind: "item".into(), id: id.into() };
    assert_eq!(put, vec![want(0, "stone_axe"), want(1, "fine_axe"), want(2, "stone_pick")]);
    g.desks[0].menus.close();
    let press = |g: &mut Game, slot| {
        let (d, p) = (&mut g.desks[0], &mut g.stage.players[0]);
        d.menus.use_slot(slot, &mut d.known.door(&mut p.client));
    };
    for (slot, tool) in [(0, "stone_axe"), (2, "stone_pick")] {
        press(&mut g, slot);
        g.until(tool, |g| g.ask(0, json!({"ask": "bag"}))["tool"] == tool);
    }
    let armed = |g: &Game| g.stage.players[0].client.can(&PlayerCommand::Sheathe {}).is_ok();
    press(&mut g, 1);
    g.until("the axe drawn", |g| armed(g));
    let gear = g.ask(0, json!({"ask": "gear"})).to_string();
    assert!(gear.contains("fine_axe"), "{gear}");
    // Drawing it takes a moment, and only then it can be put away.
    g.run(90);
    press(&mut g, 0);
    g.until("the tool again", |g| !armed(g) && g.ask(0, json!({"ask": "bag"}))["tool"] == "stone_axe");
    assert_eq!(g.desks[0].refused, Vec::<&str>::new());
    // A weapon that is gone brings nothing into the hand, not the one before either.
    let all = g.ask(0, json!({"ask": "gear"}));
    let mace = all["armory"].as_array().unwrap().iter().find(|a| a["item"] == "fine_mace").unwrap();
    let mut worn = all["gear"].clone();
    worn[0] = mace["choice"].clone();
    assert_eq!(g.send(0, json!({"do": "take_weapon", "gear": worn})), json!({"refused": "not_enough_items"}));
    g.run(90);
    assert!(!armed(&g) && g.ask(0, json!({"ask": "bag"}))["tool"] == "stone_axe");
}

/// Bob hears Ada draw, strike and put the sword away.
#[test]
fn the_sword_of_another_is_heard() {
    let mut g = Stage::new("sound-sword", FAST);
    let (ada, bob) = (g.join("Ada", 0), g.join("Bob", 0));
    let (mut sound, _speaker) = ff_game::Listening::new().unwrap();
    let mut heard = vec![];
    let mut listen = |g: &mut Stage, steps: usize| {
        for _ in 0..steps {
            g.frame();
            let client = &g.players[bob].client;
            let at = client.me().feet.map(|mm| (mm / 1000.0) as f32);
            let head = ff_sound::Head { at, turn: 0.0 };
            sound.hear(client, None, &[], &[], &ff_game::Hears { seconds: 0.05, head, ..Default::default() });
            heard.extend_from_slice(sound.events());
        }
    };
    listen(&mut g, 40);
    g.players[ada].client.send(PlayerCommand::Draw {});
    listen(&mut g, 40);
    let strike = PlayerCommand::Fight {
        seen: 0,
        yaw: 0,
        pitch: 50_000,
        turn: 0,
        reach: 0,
        buttons: 1,
        right: Axis::new(0),
        forward: Axis::new(0),
    };
    g.players[ada].client.send(strike.clone());
    listen(&mut g, 10);
    // Letting go strikes.
    if let PlayerCommand::Fight { seen, yaw, pitch, turn, reach, right, forward, .. } = strike {
        g.players[ada].client.send(PlayerCommand::Fight { seen, yaw, pitch, turn, reach, buttons: 0, right, forward });
    }
    listen(&mut g, 40);
    // On foot again, or the sword stays in the hand.
    let still = Axis::new(0);
    g.players[ada].client.send(PlayerCommand::Move {
        right: still,
        forward: still,
        turn: 0,
        jump: false,
        sprint: false,
    });
    listen(&mut g, 40);
    g.players[ada].client.send(PlayerCommand::Sheathe {});
    listen(&mut g, 80);
    for name in ["PlayerCommand.Draw", "swing_sword", "PlayerCommand.Sheathe"] {
        assert!(heard.iter().any(|h| h == name), "{name} is missing in {heard:?}");
    }
}

/// Ada hears what her own wish did, and Bob nothing of it. What she says is heard by Bob alone.
#[test]
fn news_and_own_deeds_are_heard() {
    let mut g = Game::new("sound-news");
    g.stage.conjure(0, &GOODS);
    let chest = g.put_up("chest", 0);
    let mut ears: Vec<_> = (0..2).map(|_| ff_game::Listening::new().unwrap()).collect();
    let mut heard = [vec![], vec![]];
    let mut listen = |g: &mut Game, steps: usize, heard: &mut [Vec<String>; 2]| {
        for _ in 0..steps {
            g.run(1);
            for who in 0..2 {
                let hears = ff_game::Hears { seconds: 0.05, ..Default::default() };
                ears[who].0.hear(&g.stage.players[who].client, None, &[], &[], &hears);
                heard[who].extend_from_slice(ears[who].0.events());
            }
        }
    };
    listen(&mut g, 40, &mut heard);
    let put = g.stage.players[0].put(chest, "nail", 40);
    g.stage.players[0].client.send(put);
    listen(&mut g, 40, &mut heard);
    assert!(g.stage.players[0].client.say("To the mill"));
    // The line runs in real time: a busy machine may need longer than a few steps.
    for _ in 0..30 {
        listen(&mut g, 40, &mut heard);
        if heard[1].iter().any(|h| h == "ServerMessage.Said") {
            break;
        }
    }
    let count = |who: usize, name: &str| heard[who].iter().filter(|h| *h == name).count();
    assert_eq!((count(0, "SiteChange.Put"), count(1, "SiteChange.Put")), (1, 0), "{heard:?}");
    assert_eq!((count(0, "ServerMessage.Said"), count(1, "ServerMessage.Said")), (0, 1), "{heard:?}");
}

#[test]
fn the_look_one_chooses_is_the_one_the_other_sees() {
    let mut g = Game::new("menus-look");
    g.open(0, Screen::Character);
    for words in ["Skin 3", "Clothes 2", "Face 2", "Broad", "Hair 3", "Hair colour 3", "Smith", "Millwright"] {
        g.click(0, words);
        g.run(20);
    }
    assert!(g.desks[0].refused.is_empty());
    g.run(20);
    let ada = g.stage.players[0].client.player().expect("in the game");
    g.until("look of Ada's choice in Bob's sight", |g| {
        g.stage.players[1]
            .client
            .others()
            .iter()
            .any(|o| o.player == ada && o.does.look.choices() == [2, 1, 1, 1, 2, 2, 2, 0, 2])
    });
    assert_eq!(g.ask(0, json!({"ask": "character"}))["look"], json!([2, 1, 1, 1, 2, 2, 2, 0, 2]));
}

/// Ada copies a sorting gate with its rule and a slow bench, saves them, and Bob builds them
/// from the text that she copies for him.
#[test]
fn a_blueprint_goes_from_one_player_to_the_other() {
    let mut g = Game::new("menus-blueprints");
    let folder = std::env::temp_dir().join(format!("ff-blueprints-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    for (who, p) in g.stage.players.iter_mut().enumerate() {
        _ = std::fs::remove_file(folder.join(format!("{who}.json")));
        p.client.keep_blueprints_in(folder.join(format!("{who}.json")));
    }
    let goods = [
        "plank",
        "peg",
        "rope",
        "iron_bar",
        "nail",
        "iron_strap",
        "timber_beam",
        "gear_pair",
        "steel_plate",
        "bronze_bearing",
    ];
    (0..2).for_each(|who| g.stage.conjure(who, &goods));
    let bench = g.put_up("shaping_bench", 0);
    let at = g.stage.players[0].client.me().pos;
    let id = g.stage.content.find_transport("sorter").unwrap();
    let pos = ff_base::Pos::new(at.x - 4000, at.y, at.z);
    let kind = ff_api::BuildKind::Junction { id };
    let gate = g.stage.build(0, PlayerCommand::Place { kind, pos, turn: ff_api::QuarterTurn::new(1) });
    g.run(30);
    let recipe = g.stage.content.find_recipe("peg");
    g.stage.act(0, PlayerCommand::SetRecipe { entity: bench, recipe });
    g.stage.act(0, PlayerCommand::SetSpeed { entity: bench, speed: 60 });
    let port = g.stage.players[0].client.machine(gate).unwrap().filters[0].0;
    let plank = g.stage.content.find_item("plank").unwrap();
    let filter = ff_api::Filter::Items { items: [plank].into() };
    g.stage.act(0, PlayerCommand::SetFilter { entity: gate, port, filter: filter.clone() });
    g.run(60);

    // What stands, as a copy in Ada's hand.
    let text = {
        let c = &g.stage.players[0].client;
        let set = |e: EntityId| {
            let m = c.machine(e).unwrap();
            format!("{} {}", if m.speed == 100 { String::new() } else { format!("speed={}", m.speed) }, m.filters.len())
        };
        assert_eq!(set(bench), "speed=60 0");
        let place = |e: EntityId| match c.building().get(e).unwrap().shape {
            ff_client_core::Shape::Block { pos, turn, .. } => (pos.x - at.x, pos.z - at.z, turn),
            _ => unreachable!(),
        };
        let (bx, bz, bt) = place(bench);
        let (gx, gz, gt) = place(gate);
        format!(
            "factory fighter blueprint 1\nmachine shaping_bench {bx} 0 {bz} {bt} peg speed=60\njunction sorter {gx} 0 {gz} {gt} - f{port}=items:plank\n"
        )
    };
    g.stage.players[0].client.hold_blueprint(&text).unwrap();
    g.open(0, Screen::Blueprints);
    g.click(0, "Save");
    g.run(10);
    g.click(0, "Blueprint 1");
    g.run(10);
    g.click(0, "Copy as text");
    let wants = g.desks[0].menus.wants();
    let Some(Want::Copy(shared)) = wants.last() else { panic!("{wants:?}") };
    let shared = shared.clone();
    assert!(shared.contains("name Blueprint 1"), "{shared}");

    // Bob pastes it on his screen, and builds it a little to the north.
    g.stage.act(0, PlayerCommand::Remove { entity: bench });
    g.stage.act(0, PlayerCommand::Remove { entity: gate });
    g.run(60);
    g.open(1, Screen::Blueprints);
    g.click(1, "Paste from clipboard");
    assert_eq!(g.wants(1), vec![Want::Paste]);
    g.desks[1].menus.paste(&shared);
    g.run(30);
    g.click(1, "Blueprint 1");
    g.run(10);
    g.click(1, "Build this");
    assert!(!g.desks[1].menus.is_open(), "the screen closes with it in hand");
    let held = g.stage.players[1].client.blueprint().unwrap();
    assert!(held.contains("peg speed=60") && held.contains("items:plank"), "{held}");

    // He clicks on the ground in front of him, and both see it grow with its settings.
    let feet = g.stage.players[1].client.me().feet;
    let spot = [feet[0], feet[1] + 12_000.0, feet[2] + 9_000.0];
    g.stage.players[1].client.look(spot, [0.0, -12_000.0, 100.0]);
    g.stage.players[1].client.click();
    g.run(240);
    for who in 0..2 {
        let c = &g.stage.players[who].client;
        let kinds: Vec<_> = c.building().all().filter_map(|(e, _)| c.machine(e)).collect();
        let bench = kinds.iter().find(|m| m.recipe.is_some()).unwrap_or_else(|| panic!("no bench for {who}"));
        assert_eq!((bench.recipe, bench.speed), (recipe, 60));
        let gate = kinds.iter().find(|m| !m.filters.is_empty()).unwrap_or_else(|| panic!("no gate for {who}"));
        assert_eq!(gate.filters[0].1, filter, "{who}");
    }
    let _ = std::fs::remove_dir_all(&folder);

    // A step of the planner comes into the hands as a row with its recipe.
    let row = json!({"do": "blueprint_row", "recipe": "peg", "machine": "shaping_bench", "count": 2});
    assert_eq!(g.send(0, row), json!({"ok": true}));
    let held = g.stage.players[0].client.blueprint().unwrap();
    assert_eq!(held.matches("machine shaping_bench").count(), 2, "{held}");
    assert!(held.contains("splitter") && held.contains("merger"), "{held}");
}

/// One builds an engine and a hearth, and both read what a shaft between them would do, and then how they stand.
#[test]
fn both_read_how_the_shafts_stand() {
    let mut content = easy_content();
    content.machines.iter_mut().filter(|m| m.id == "hearth").for_each(|m| m.power_w = 5000);
    let mut g = Game::on(Stage::with("menus-force", FAST, content));
    (0..3).for_each(|_| g.stage.conjure(0, &[&GOODS[..], &["limestone"]].concat()));
    // Side by side from west to east, for their openings look that way.
    let start = g.stage.players[0].client.me().pos;
    let mut put = |id, east| {
        let command = g.stage.players[0].placing(id, start.x + east, start.z + 6000);
        g.stage.build(0, command)
    };
    let (engine, hearth) = (put("wood_engine", 3000), put("hearth", -4000));
    let content = g.stage.players[0].client.content().clone();
    let recipe = content.find_recipe("iron_bar");
    g.stage.act(0, PlayerCommand::SetRecipe { entity: hearth, recipe });
    let of = |g: &mut Game, who| g.ask(who, json!({"ask": "network", "entity": engine.0, "with": hearth.0}));
    g.until("word of a shaft that isn't there", |g| (0..2).all(|who| of(g, who)["joined"]["state"] == "still"));
    for who in 0..2 {
        let n = of(&mut g, who);
        assert_eq!(
            (&n["all_drives"], &n["all_loads"], &n["drives"][0]["could_kw"]),
            (&json!(1), &json!(0), &json!(15.0))
        );
        assert_eq!(n["joined"]["most_kw"], json!(5.0), "{n}");
    }
    let port = |machine: &str, entity, east: bool| {
        let ports = &content.machine(content.find_machine(machine).unwrap()).unwrap().ports;
        let side = |p: &ff_content::Port| {
            p.kind == ff_content::PortKind::Shaft && if east { p.out.x > 0 } else { p.out.x < 0 }
        };
        ff_api::PortRef { entity, port: ports.iter().position(side).unwrap() as u8 }
    };
    let (from, to) = (port("wood_engine", engine, false), port("hearth", hearth, true));
    let kind = content.find_transport("shaft_1").unwrap();
    g.stage.build(0, PlayerCommand::PlaceLine { kind, from, to, via: vec![] });
    g.stage.conjure(1, &["charcoal"]);
    let put = g.stage.players[1].put(engine, "charcoal", 10);
    g.stage.act(1, put);
    // An engine with nothing to do burns nothing: the hearth has to work.
    g.stage.conjure(1, &["iron_ore"]);
    let put = g.stage.players[1].put(hearth, "iron_ore", 20);
    g.stage.act(1, put);
    g.until("the fire", |g| (0..2).all(|who| of(g, who)["state"] == "enough" && !of(g, who)["fuel_s"].is_null()));
    for who in 0..2 {
        let n = of(&mut g, who);
        assert_eq!((&n["made_kw"], &n["most_kw"], &n["asked_kw"]), (&json!(15.0), &json!(5.0), &json!(5.0)), "{n}");
        assert_eq!((&n["joined"], &n["working"]), (&Value::Null, &json!(1)), "{n}");
        assert_eq!((&n["newest"]["entity"], &n["drives"][0]["id"]), (&json!(hearth.0), &json!("wood_engine")), "{n}");
    }
    // The page of the shafts stands at the engine and at what it turns.
    for (who, machine) in [(0, engine), (1, hearth)] {
        g.open(who, Screen::Machine(u64::from(machine.0)));
        g.run(6);
        if g.desks[who].menus.place_of("By itself").is_some() {
            g.click(who, "By itself");
        }
        g.click(who, "Power");
        g.run(6);
        assert!(g.desks[who].menus.place_of("Made now: 15 kW").is_some(), "what the engine gives");
    }
}

/// One builds and the other breaks the chain: both read where the trouble begins.
#[test]
fn both_read_where_the_trouble_begins() {
    let mut g = Game::new("menus-why");
    (0..3).for_each(|_| g.stage.conjure(0, &GOODS));
    let store = g.put_up("chest", -7000);
    let [saw, bench] = [-1000, 8000].map(|north| g.put_up("shaping_bench", north));
    g.run(30);
    let content = g.stage.players[0].client.content().clone();
    for (entity, recipe) in [(saw, "plank"), (bench, "peg")] {
        g.stage.act(0, PlayerCommand::SetRecipe { entity, recipe: content.find_recipe(recipe) });
    }
    let port = |machine: &str, flow, entity| {
        let ports = &content.machine(content.find_machine(machine).unwrap()).unwrap().ports;
        let fits = |p: &ff_content::Port| p.kind == ff_content::PortKind::Belt && p.flow == flow;
        ff_api::PortRef { entity, port: ports.iter().position(fits).unwrap() as u8 }
    };
    let kind = content.find_transport("belt_1").unwrap();
    use ff_content::Flow::{In, Out};
    let ends = [
        (port("chest", Out, store), port("shaping_bench", In, saw)),
        (port("shaping_bench", Out, saw), port("shaping_bench", In, bench)),
    ];
    let belts = ends.map(|(from, to)| g.stage.build(0, PlayerCommand::PlaceLine { kind, from, to, via: vec![] }));
    let why = |g: &mut Game, who| g.ask(who, json!({"ask": "machine", "entity": bench.0}))["why"].clone();
    g.until("word that the saw holds up the bench", |g| (0..2).all(|who| why(g, who)["steps"] == 2));

    // The peg bench waits for planks, because the saw waits for wood that nobody puts in the chest.
    for who in 0..2 {
        let w = why(&mut g, who);
        assert_eq!((&w["entity"], &w["steps"]), (&json!(saw.0), &json!(2)), "{w}");
        assert_eq!((&w["state"], &w["beginning"]), (&json!("waiting"), &json!("nobody_brings")), "{w}");
        // What helps is told for where it begins, not for the bench that was asked about.
        let steps = g.ask(who, json!({"ask": "machine", "entity": bench.0}))["steps"].clone();
        assert_eq!((&steps[0]["do"], &steps[0]["at"]["entity"]), (&json!("bring"), &json!(saw.0)), "{steps}");
        g.open(who, Screen::Machine(u64::from(bench.0)));
        g.run(6);
        g.click(who, "By itself");
        g.click(who, "Flow");
        g.run(6);
        assert!(g.desks[who].menus.place_of("Plank: about").is_some(), "what it got of what it could use");
    }
    // The friend switches the saw off: now that is where it begins, and the page counts what it holds up.
    g.stage.act(1, PlayerCommand::SetSwitch { entity: saw, on: false });
    g.until("saw switched off", |g| (0..2).all(|who| why(g, who)["state"] == "off"));
    for who in 0..2 {
        let w = why(&mut g, who);
        assert_eq!((&w["entity"], &w["state"], &w["beginning"]), (&json!(saw.0), &json!("off"), &json!("")), "{w}");
        let steps = g.ask(who, json!({"ask": "machine", "entity": bench.0}))["steps"].clone();
        assert_eq!((&steps[0]["do"], &steps[0]["at"]["entity"]), (&json!("switch_on"), &json!(saw.0)), "{steps}");
        let roots = g.ask(who, json!({"ask": "factory"}))["roots"].clone();
        assert_eq!((roots.as_array().unwrap().len(), &roots[0]["others"]), (1, &json!(1)), "{roots}");
    }
    // The page of the whole factory comes from the server: both read the same there.
    let over = |g: &mut Game, who| g.ask(who, json!({"ask": "overview"}));
    g.until("the overview of the factory", |g| {
        (0..2).all(|who| over(g, who)["stuck"][0]["state"] == "off" && over(g, who)["short"][0]["item"] == "plank")
    });
    for who in 0..2 {
        let o = over(&mut g, who);
        let (stuck, short) = (&o["stuck"][0], &o["short"][0]);
        assert_eq!((&stuck["entity"], &stuck["others"]), (&json!(saw.0), &json!(1)), "{o}");
        assert_eq!((&short["waiting"], &short["from"]["entity"]), (&json!(1), &json!(saw.0)), "{o}");
        assert_eq!((&o["machines"], &o["working"]), (&json!(2), &json!(0)), "{o}");
        assert!(stuck["m"].as_f64().unwrap() < 100.0, "{o}");
        g.open(who, Screen::Overview);
        g.run(30);
        assert!(
            g.desks[who].menus.place_of("Plank").is_some() && g.desks[who].menus.place_of("Shaping Bench").is_some()
        );
    }
    g.open(1, Screen::Machine(u64::from(bench.0)));
    assert!(g.desks[1].menus.place_of("Switch off").is_some());

    // Planks by hand get the bench going, and once its products pile up nothing takes them away.
    let put = g.stage.players[0].put(bench, "plank", 20);
    g.stage.act(0, put);
    g.run(30);
    assert_eq!(why(&mut g, 1), Value::Null);

    // Looking at the bench with empty hands tells the same, and at the belt what runs on it.
    let glance = |g: &mut Game, who: usize, at: ff_base::Pos| {
        let client = &mut g.stage.players[who].client;
        let to = [at.x, at.y, at.z].map(f64::from);
        let eye = [to[0], to[1] + 6000.0, to[2] - 100.0];
        client.handle(eye, std::array::from_fn(|i| to[i] - eye[i]), Some(Fingers::default()), 1.0 / 60.0);
        g.ask(who, json!({"ask": "glance"}))
    };
    let middle = |g: &Game, e| {
        let b = g.stage.players[0].client.building().solid(e).unwrap();
        ff_base::Pos::new((b.low.x + b.high.x) / 2, (b.low.y + b.high.y) / 2, (b.low.z + b.high.z) / 2)
    };
    let at = middle(&g, saw);
    for who in 0..2 {
        let a = glance(&mut g, who, at);
        assert_eq!((&a["id"], &a["state"]), (&json!("shaping_bench"), &json!("off")), "{a}");
    }
    let points = match &g.stage.players[0].client.building().get(belts[1]).unwrap().shape {
        ff_client_core::Shape::Line { points, .. } => points.clone(),
        other => panic!("{other:?}"),
    };
    let (a, b) = (points[0], points[points.len() - 1]);
    let between = ff_base::Pos::new((a.x + b.x) / 2, a.y, (a.z + b.z) / 2);
    let belt = glance(&mut g, 1, between);
    assert_eq!((&belt["id"], &belt["belt"]["most"]), (&json!("belt_1"), &json!(60)), "{belt}");
    g.run(30);
}

/// Both who look at a machine that waits read how many are still missing, and that more is on its belt.
#[test]
fn both_read_how_many_are_missing_and_what_is_on_its_way() {
    let mut g = Game::new("menus-lacks");
    (0..2).for_each(|_| g.stage.conjure(0, &GOODS));
    let store = g.put_up("chest", -3000);
    let bench = g.put_up("shaping_bench", 3500);
    g.run(30);
    let content = g.stage.players[0].client.content().clone();
    g.stage.act(0, PlayerCommand::SetRecipe { entity: bench, recipe: content.find_recipe("iron_strap") });
    let port = |machine: &str, flow, entity| {
        let ports = &content.machine(content.find_machine(machine).unwrap()).unwrap().ports;
        let fits = |p: &ff_content::Port| p.kind == ff_content::PortKind::Belt && p.flow == flow;
        ff_api::PortRef { entity, port: ports.iter().position(fits).unwrap() as u8 }
    };
    let (from, to) = (port("chest", ff_content::Flow::Out, store), port("shaping_bench", ff_content::Flow::In, bench));
    let kind = content.find_transport("belt_1").unwrap();
    g.stage.build(0, PlayerCommand::PlaceLine { kind, from, to, via: vec![] });
    let glance = |g: &mut Game, who: usize| {
        let b = g.stage.players[who].client.building().solid(bench).unwrap();
        let to = [(b.low.x, b.high.x), (b.low.y, b.high.y), (b.low.z, b.high.z)].map(|(a, b)| f64::from((a + b) / 2));
        let eye = [to[0], to[1] + 6000.0, to[2] - 100.0];
        let way = std::array::from_fn(|i| to[i] - eye[i]);
        g.stage.players[who].client.handle(eye, way, Some(Fingers::default()), 1.0 / 60.0);
        g.ask(who, json!({"ask": "glance"}))
    };
    let missing = |g: &mut Game, n: u32| (0..2).all(|who| glance(g, who)["lacks"] == n);
    g.until("all three missing", |g| missing(g, 3));
    // One put in by hand, and one sent from the chest.
    let put = g.stage.players[0].put(bench, "iron_bar", 1);
    g.stage.act(0, put);
    g.until("two missing", |g| missing(g, 2));
    for who in 0..2 {
        let a = glance(&mut g, who);
        assert_eq!((&a["about"], &a["on_way"]), (&json!("iron_bar"), &Value::Null), "{a}");
    }
    let put = g.stage.players[0].put(store, "iron_bar", 1);
    g.stage.act(0, put);
    g.until("one on its way", |g| (0..2).all(|who| glance(g, who)["on_way"] == true));
    g.until("it has come in", |g| missing(g, 1));
    for who in 0..2 {
        assert_eq!(glance(&mut g, who)["on_way"], Value::Null);
    }
}

/// One sets a splitter into the belt of the other, by looking at it, and takes it out again.
#[test]
fn a_splitter_one_sets_into_a_belt_shows_for_the_other() {
    let mut g = Game::new("menus-cut");
    (0..3).for_each(|_| g.stage.conjure(0, &GOODS));
    (0..2).for_each(|_| g.stage.conjure(1, &["cog_wheel", "plank", "belt_roller", "rope"]));
    let (a, b) = (g.put_up("chest", 0), g.put_up("chest", 9000));
    g.run(30);
    let content = g.stage.players[0].client.content().clone();
    let port = |entity, port| ff_api::PortRef { entity, port };
    let kind = content.find_transport("belt_1").unwrap();
    g.stage.build(0, PlayerCommand::PlaceLine { kind, from: port(a, 1), to: port(b, 0), via: vec![] });
    g.run(30);
    let what = |g: &Game, who: usize| {
        let all = g.stage.players[who].client.building().all();
        let lines = all.filter(|(_, b)| matches!(b.shape, ff_client_core::Shape::Line { .. })).count();
        (lines, g.stage.players[who].client.building().all().count())
    };
    let splitter = content.find_transport("splitter").unwrap();
    let start = g.stage.players[0].client.me().pos;
    let press = |g: &mut Game, key: u32| {
        for keys in [0, key, 0] {
            let client = &mut g.stage.players[1].client;
            let feet = client.me().feet;
            let eye = [feet[0], feet[1] + 1700.0, feet[2]];
            let at = [f64::from(start.x + 4000), f64::from(start.y) + 1000.0, f64::from(start.z) + 4500.0];
            let fingers = Fingers { held: keys, pressed: keys, raise: 0 };
            let way = std::array::from_fn(|i| at[i] - eye[i]);
            client.handle(eye, way, Some(fingers), 1.0 / 60.0);
        }
        g.run(120);
    };
    let choice = g.stage.players[1].client.choice_of(splitter);
    assert!(g.stage.players[1].client.hold(Some(choice)));
    for (pressed, want) in [(key::PLACE, (2, 5)), (key::UNDO, (1, 3)), (key::REDO, (2, 5)), (key::UNDO, (1, 3))] {
        press(&mut g, pressed);
        for who in 0..2 {
            assert_eq!(what(&g, who), want, "player {who}: {:?}", g.stage.players[1].notes);
        }
    }
}

#[test]
fn each_of_two_players_learns_skills_by_what_they_do() {
    let mut content = easy_content();
    let easy = [("skill_rank_1", 1), ("skill_grade_1", 1), ("skill_grade_2", 100_000), ("skill_grade_3", 100_000)];
    easy.into_iter().for_each(|(name, n)| _ = content.balance.insert(name.into(), n));
    let mut g = Game::on(Stage::with("menus-skills", FAST, content));
    let building = |g: &mut Game, who| g.ask(who, json!({"ask": "skills"}))["branches"][2].clone();
    let skill = |g: &mut Game, who, id: &str| {
        let seen = g.ask(who, json!({"ask": "skills"}));
        seen["skills"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap().clone()
    };
    assert_eq!((&building(&mut g, 0)["id"], &building(&mut g, 0)["rank"]), (&json!("building"), &json!(0)));
    assert_eq!(skill(&mut g, 0, "long_arm")["why"], "rank");
    g.stage.conjure(0, &["plank"]);
    g.until("the first rank", |g| building(g, 0)["rank"] == 1);
    let heard = |g: &mut Game, who: usize, what: &str| {
        g.draw(who, vec![]);
        g.desks[who].told.iter().rfind(|n| n["what"] == what).cloned()
    };
    // The news can come a moment after the page has what it tells of.
    g.until("told of the rank", |g| heard(g, 0, "ranked_building").is_some());
    assert!(heard(&mut g, 1, "ranked_building").is_none(), "the other has done nothing");
    assert_eq!(skill(&mut g, 0, "long_arm")["why"], "");
    g.open(0, Screen::Skills);
    g.click(0, "Long Arm");
    g.draw(0, vec![]);
    g.click(0, "Learn");
    g.until("the skill", |g| skill(g, 0, "long_arm")["mine"] == true);
    let (mine, theirs) = (skill(&mut g, 0, "long_arm"), skill(&mut g, 1, "long_arm"));
    assert_eq!((&mine["grade"], &theirs["mine"], &theirs["why"]), (&json!(0), &json!(false), &json!("rank")));
    // It gets better while they build on, and they alone hear of it.
    g.stage.conjure(0, &["plank"]);
    g.until("the first grade", |g| skill(g, 0, "long_arm")["grade"] == 1);
    g.until("told of the growth", |g| heard(g, 0, "skill_grew").is_some());
    assert_eq!(heard(&mut g, 0, "skill_grew").unwrap()["skill"], "long_arm");
    assert!(heard(&mut g, 1, "skill_grew").is_none());
    // The page asks anew when it is opened, and still shows the skill it showed.
    g.open(0, Screen::Skills);
    g.click(0, "Give back");
    g.until("given back", |g| skill(g, 0, "long_arm")["mine"] == false);
    assert_eq!(skill(&mut g, 0, "long_arm")["grade"], 1, "what has grown stays");
}

/// One learns to share a meal, and the other is fed by it; a cry on the skill key is told to both and rests.
#[test]
fn a_skill_of_one_of_two_players_reaches_the_other() {
    let mut content = easy_content();
    (1..=5).for_each(|n| _ = content.balance.insert(format!("skill_rank_{n}"), 1));
    for s in content.skills.iter_mut().filter(|s| ["shared_table", "war_cry"].contains(&&*s.id)) {
        (s.needs, s.branch, s.stage) = (vec![], 1, 1);
    }
    let mut g = Game::on(Stage::with("menus-shared", FAST, content));
    g.stage.conjure(0, &["barley_bread", "barley_pottage"]);
    let fed = |g: &mut Game, who: usize, item: &str| {
        let seen = g.ask(who, json!({"ask": "trades"}));
        let one = seen["fare"].as_array().unwrap().iter().find(|f| f["item"] == item).unwrap().clone();
        one["left"].as_u64().unwrap() > 0
    };
    assert_eq!(g.send(0, json!({"do": "eat", "item": "barley_bread"})), json!({"ok": true}));
    g.until("bread eaten", |g| fed(g, 0, "barley_bread"));
    assert!(!fed(&mut g, 1, "barley_bread"));
    let mine = |g: &mut Game| g.ask(0, json!({"ask": "skills"}))["have"].as_u64().unwrap();
    for (n, skill) in ["shared_table", "war_cry"].into_iter().enumerate() {
        assert_eq!(g.send(0, json!({"do": "set_skill", "skill": skill, "on": true})), json!({"ok": true}));
        g.until("the skill", |g| mine(g) == n as u64 + 1);
    }
    assert_eq!(g.send(0, json!({"do": "eat", "item": "barley_pottage"})), json!({"ok": true}));
    g.until("both are fed", |g| fed(g, 0, "barley_pottage") && fed(g, 1, "barley_pottage"));

    g.stage.players[0].client.send(PlayerCommand::Draw {});
    g.run(30);
    g.stage.players[0].client.send(PlayerCommand::UseSkill {});
    g.until("it rests", |g| !g.stage.players[0].client.rests().is_empty());
    assert!(g.stage.players[1].client.rests().is_empty());
    // the word to the other may arrive after the rest has
    for who in 0..2 {
        g.until("both are told of the cry", |g| {
            g.draw(who, vec![]);
            g.desks[who].told.iter().any(|n| n["what"] == "skill" && n["skill"] == "war_cry")
        });
    }
    let rests = g.ask(0, json!({"ask": "skills"}))["skills"].clone();
    let cry = rests.as_array().unwrap().iter().find(|s| s["id"] == "war_cry").unwrap();
    assert!(cry["rests"].as_u64().unwrap() > 60 && cry["key"] == true);
}

#[test]
fn each_of_two_players_takes_up_trades_and_eats_for_themselves() {
    let mut g = Game::new("menus-trades");
    g.stage.conjure(0, &["barley_bread"]);
    g.run(30);
    g.open(1, Screen::Trades);
    g.click(1, "Scout");
    let mine = |g: &mut Game, who| {
        let seen = g.ask(who, json!({"ask": "trades"}));
        let all = seen["trades"].as_array().unwrap().iter();
        all.filter(|t| t["mine"] == true).map(|t| t["id"].as_str().unwrap().to_owned()).collect::<Vec<_>>()
    };
    g.until("trade of the second player", |g| mine(g, 1) == ["scout"]);
    assert_eq!(mine(&mut g, 0), Vec::<String>::new(), "the other has their own choice to make");

    let bread = |g: &mut Game| {
        let seen = g.ask(0, json!({"ask": "trades"}));
        let one = seen["fare"].as_array().unwrap().iter().find(|f| f["item"] == "barley_bread").unwrap().clone();
        (one["have"].as_u64().unwrap(), one["left"].as_u64().unwrap())
    };
    let had = bread(&mut g).0;
    assert_eq!(g.send(0, json!({"do": "eat", "item": "barley_bread"})), json!({"ok": true}));
    g.until("bread eaten", |g| bread(g) == (had - 1, 30));

    // The scout walks faster, and their own screen knows it without being pulled back.
    let at = |g: &Game| [0, 1].map(|who| g.stage.players[who].client.me().pos.z);
    for player in &mut g.stage.players {
        player.client.send(PlayerCommand::Move {
            right: Axis::default(),
            forward: Axis::new(127),
            turn: 0,
            jump: false,
            sprint: false,
        });
    }
    // On a busy machine the first steps reach the server late and are set right: the stretch begins behind them.
    g.run(30);
    let start = at(&g);
    g.run(90);
    let end = at(&g);
    let gone = [0, 1].map(|who| end[who] - start[who]);
    assert!(gone[1] * 100 > gone[0] * 108, "{gone:?}");
}

/// Chosen with the number of its card. The page is gone at once, and everybody sees it, she too.
#[test]
fn a_gesture_is_chosen_with_its_number() {
    let mut g = Game::new("menus-gesture");
    g.run(30);
    g.open(0, Screen::Gestures);
    let four = |pressed| Event::Key {
        key: egui::Key::Num4,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Default::default(),
    };
    g.draw(0, vec![four(true), four(false)]);
    let claps = |does: ff_client_core::BodyNews| does.doing == ff_client_core::Doing::Claps {};
    g.until("clap for both of them", |g| {
        claps(g.stage.players[0].client.me().does) && g.stage.players[1].client.others().iter().any(|o| claps(o.does))
    });
}

#[test]
fn what_one_says_and_points_at_reaches_the_team_and_no_strangers() {
    let mut g = Game::new("menus-chat");
    let stranger = g.stage.join("Cy", 1);
    g.run(30);
    // Written in the chat screen and sent with Enter.
    g.open(0, Screen::Chat);
    let enter = |pressed| Event::Key {
        key: egui::Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Default::default(),
    };
    g.draw(0, vec![Event::Text("to the mine".into())]);
    g.draw(0, vec![enter(true), enter(false)]);
    g.run(30);
    for who in [0, 1] {
        let lines = g.ask(who, json!({"ask": "talk"}))["lines"].clone();
        assert_eq!(lines.as_array().unwrap().len(), 1, "{lines}");
        assert_eq!((&lines[0]["name"], &lines[0]["text"]), (&json!("Ada"), &json!("to the mine")));
    }
    assert!(g.stage.players[stranger].client.said().is_empty());
    // Ada looks down at the land in front and points there.
    let eye = g.stage.players[0].client.me().feet;
    let eye = [eye[0], eye[1] + 1600.0, eye[2]];
    g.stage.players[0].client.look(eye, [0.0, -0.2, 1.0]);
    g.desks[0].menus.close();
    g.desks[0].menus.point();
    g.run(30);
    // The line runs in real time: a busy machine may need longer than these steps.
    g.stage.until(20, "the point reaches Bob", |s| s.players[1].client.points().len() == 1);
    let items = g.ask(1, json!({"ask": "sights"}))["items"].clone();
    // Bob has not looked anywhere yet, so there is nothing to draw on.
    assert_eq!(items, Value::Null);
    let points = g.stage.players[1].client.points();
    assert_eq!(points.len(), 1);
    assert_eq!(points[0].name, "Ada");
    let ahead = f64::from(points[0].pos.z) - eye[2];
    assert!((5000.0..12_000.0).contains(&ahead), "{ahead}");
    assert!(g.stage.players[stranger].client.points().is_empty());
    // It goes away by itself.
    g.run(60 * 14);
    assert!(g.stage.players[1].client.points().is_empty());
}

/// Eve wounds Bob, who treats himself on the health screen. Ada, who is well, has nothing to treat.
#[test]
fn a_wounded_player_treats_themselves_on_the_health_screen() {
    let mut content = easy_content();
    content.balance.insert("fight_wounds_at_home".into(), 1);
    content.balance.insert("fight_weapons_are_made".into(), 0);
    let mut g = Game::on(Stage::with("menus-health", FAST, content));
    let eve = g.stage.join("Eve", 2);
    // Ada stands aside, so that Eve comes past her.
    let away = g.stage.players[0].client.me().pos.x - 15_000;
    go(&mut g.stage, 0, away);
    g.stage.conjure(1, &["herbal_salve"]);
    let had = g.stage.players[1].has("herbal_salve");
    let life = |g: &mut Game, who| g.ask(who, json!({"ask": "body"}))["life"].as_f64().unwrap();
    assert_eq!((life(&mut g, 0), life(&mut g, 1)), (100.0, 100.0));

    g.stage.act(eve, PlayerCommand::Draw {});
    for n in 0..9000 {
        let (from, to) = (g.stage.players[eve].client.me().pos, g.stage.players[1].client.me().pos);
        let (x, z) = (f64::from(to.x - from.x), f64::from(to.z - from.z));
        let turn = (x.atan2(z) / std::f64::consts::TAU * 65_536.0).round() as i32 as u16;
        let near = x.hypot(z) <= 1150.0;
        let (right, forward) = (Axis::new(0), Axis::new(if near { 0 } else { 127 }));
        let buttons = u8::from(near && n % 60 < 20);
        let strike =
            PlayerCommand::Fight { seen: 0, yaw: -60_000, pitch: 40_000, turn, reach: 0, buttons, right, forward };
        g.stage.players[eve].client.send(strike);
        g.stage.frame();
        if g.stage.players[1].client.health().life < 100 {
            break;
        }
    }
    // Eve lowers the sword and puts it away.
    let (right, forward) = (Axis::new(0), Axis::new(0));
    let rest = PlayerCommand::Fight { seen: 0, yaw: 0, pitch: 50_000, turn: 0, reach: 0, buttons: 0, right, forward };
    g.stage.players[eve].client.send(rest);
    g.run(150);
    g.stage.act(eve, PlayerCommand::Sheathe {});
    let hurt = life(&mut g, 1);
    assert_eq!((hurt < 100.0, life(&mut g, 0)), (true, 100.0));

    g.open(1, Screen::Health);
    g.click(1, "Use");
    g.stage.until(20, "a treatment begins", |s| s.players[1].client.treating().is_some());
    assert_eq!(g.ask(1, json!({"ask": "body"}))["treating"]["item"], "herbal_salve");
    g.stage.until(60, "it is over", |s| s.players[1].client.treating().is_none());
    g.run(30);
    assert!(g.ask(1, json!({"ask": "body"}))["treating"].is_null());
    assert!(life(&mut g, 1) > hurt);
    assert_eq!(g.stage.players[1].has("herbal_salve"), had - 1);
    assert_eq!(g.send(0, json!({"do": "treat", "part": "head", "item": "herbal_salve"}))["ok"], Value::Null);
}

/// A world where something rare comes after a minute, close by.
fn soon(warning: i64) -> ff_content::Content {
    let mut c = easy_content();
    for (id, value) in [
        ("find_gap_min_minutes", 1),
        ("find_gap_max_minutes", 1),
        ("find_warning_minutes", warning),
        ("find_open_seconds", 12),
        ("call_gap_min_minutes", 1),
        ("call_gap_max_minutes", 1),
        ("call_warning_minutes", 0),
        ("find_near_m", 15),
        ("find_far_m", 30),
    ] {
        c.balance.insert(id.into(), value);
    }
    c
}

/// Walks one of the stage straight there.
fn walk_to(s: &mut Stage, who: usize, x: f64, z: f64) {
    let (x, z) = ((x * 1000.0) as i32, (z * 1000.0) as i32);
    let mut last = None;
    for _ in 0..60 * 60 {
        let at = s.players[who].client.me().pos;
        let toward = |far: i32| if far.abs() < 1500 { 0 } else { 127 * far.signum() as i8 };
        let step = (toward(x - at.x), toward(z - at.z));
        if last != Some(step) {
            s.players[who].client.send(walk(step.0, step.1));
            last = Some(step);
        }
        s.run(1);
        if step == (0, 0) {
            return;
        }
    }
    panic!("never got there");
}

fn told(g: &Game, who: usize, what: &str) -> Option<Value> {
    g.desks[who].told.iter().find(|t| t["what"] == what).cloned()
}

#[test]
fn both_learn_of_a_find_see_its_sign_and_that_it_is_fought_over() {
    let mut c = soon(0);
    c.calls.clear();
    let mut g = Game::on(Stage::with("menus-find", FAST, c));
    let cy = g.stage.join("Cy", 1);
    g.stage.until(90, "a find", |s| s.players.iter().all(|p| !p.client.finds().is_empty()));
    let find = |g: &mut Game, who| g.ask(who, json!({"ask": "finds"}))["list"][0].clone();
    let f = find(&mut g, 0);
    g.until("news of it", |g| (0..2).all(|who| told(g, who, "find_fell").is_some()));
    let news = told(&g, 1, "find_fell").unwrap();
    assert!(news["find"] == f["id"] && news["at"]["m"].as_f64().is_some_and(|m| m > 1.0), "{news}");

    // A sign stands over it for whoever looks round.
    let feet = g.stage.players[0].client.me().feet;
    g.stage.players[0].client.look([feet[0], feet[1] + 1600.0, feet[2]], [0.0, -0.2, 1.0]);
    let signs = g.ask(0, json!({"ask": "sights"}))["items"].clone();
    let sign = signs.as_array().unwrap().iter().find(|s| s["kind"] == "find").expect("a sign");
    assert!(sign["id"] == f["id"] && sign["at"][0] == f["x"] && sign["at"][2] == f["z"], "{sign}");

    let (x, z) = (f["x"].as_f64().unwrap(), f["z"].as_f64().unwrap());
    walk_to(&mut g.stage, cy, x + 12.0, z);
    walk_to(&mut g.stage, 0, x, z);
    g.until("Ada opening it", |g| find(g, 0)["holder"] == "us" && find(g, 1)["holder"] == "us");
    assert_eq!(find(&mut g, 0)["contested"], false);
    walk_to(&mut g.stage, cy, x, z);
    g.until("both at it", |g| find(g, 0)["contested"] == true);
    // Bob is not there and only sees that it is not getting on.
    assert_eq!(find(&mut g, 1)["contested"], false);
    let held = find(&mut g, 0)["percent"].clone();
    g.run(60);
    assert_eq!(find(&mut g, 0)["percent"], held, "nobody gets on with it");

    walk_to(&mut g.stage, cy, x + 12.0, z);
    g.until("Ada has it", |g| (0..2).all(|who| told(g, who, "find_ours").is_some()));
    assert!(told(&g, 0, "find_theirs").is_none());
}

#[test]
fn both_learn_of_the_plague_and_that_nobody_raids() {
    let mut c = soon(0);
    c.finds.clear();
    c.calls.retain(|k| k.pauses_raids);
    let mut g = Game::on(Stage::with("menus-plague", FAST, c));
    g.stage.until(90, "the plague", |s| s.players.iter().all(|p| !p.client.calls().is_empty()));
    g.until("news of it", |g| (0..2).all(|who| told(g, who, "call_began").is_some()));
    for who in 0..2 {
        assert_eq!(told(&g, who, "call_began").unwrap()["call"], "plague");
        assert_eq!(g.ask(who, json!({"ask": "finds"}))["calls"][0]["no_raids"], true);
        let raid = g.ask(who, json!({"ask": "raid"}));
        assert_eq!(raid["paused"], "plague", "{raid}");
        g.open(who, Screen::Raid);
    }
}

#[test]
fn both_see_a_stray_in_the_night_and_it_is_told_to_whom_it_comes_for() {
    let mut c = soon(0);
    c.finds.clear();
    for (id, value) in [("stray_dark_permille", 0), ("stray_first_played_minutes", 0), ("stray_every_seconds", 1)] {
        assert!(c.balance.insert(id.into(), value).is_some(), "{id}");
    }
    let mut g = Game::on(Stage::with("menus-stray", FAST, c));
    let strays = |g: &Game, who: usize| {
        let near = g.stage.players[who].client.others();
        near.iter().filter(|b| (ff_api::STRAYS..ff_api::BASE_GUARDS).contains(&b.player.0)).count()
    };
    g.until("news of a stray", |g| (0..2).any(|who| told(g, who, "stray").is_some()));
    g.until("both see one", |g| (0..2).all(|who| strays(g, who) > 0));
    // It wanders from up to 55 m away before it notices them.
    g.stage.until(90, "a blow", |s| s.players.iter().any(|p| p.client.health().life < 100));
}

#[test]
fn who_is_struck_down_wakes_beside_a_bedroll_that_the_other_sees() {
    let mut c = soon(0);
    c.finds.clear();
    for (id, value) in [("stray_dark_permille", 0), ("stray_first_played_minutes", 0), ("stray_every_seconds", 1)] {
        c.balance.insert(id.into(), value);
    }
    let mut g = Game::on(Stage::with("menus-fallen", FAST, c));
    for who in 0..2 {
        while g.stage.players[who].has("flax_fibre") < 10 {
            g.stage.conjure(who, &["flax_fibre", "linen_thread"]);
        }
        let at = g.stage.players[who].client.me().pos;
        let kind = ff_api::BuildKind::Structure { id: g.stage.content.find_structure("bedroll").unwrap() };
        let pos = ff_base::Pos::new(at.x + 3000, at.y, at.z + 3000 * who as i32);
        g.stage.build(who, PlayerCommand::Place { kind, pos, turn: ff_api::QuarterTurn::new(0) });
    }
    assert!(g.ask(0, json!({"ask": "fallen"})).is_null(), "nobody lies there");
    let mut down = None;
    for _ in 0..180 {
        g.run(60);
        down = (0..2).find(|who| !g.ask(*who, json!({"ask": "fallen"})).is_null());
        if down.is_some() {
            break;
        }
    }
    let who = down.expect("somebody is struck down");
    let told = g.ask(who, json!({"ask": "fallen"}));
    let beds = told["beds"].as_array().unwrap();
    assert_eq!((&told["by"], beds.len()), (&json!("stray"), 2), "both bedrolls: {told}");
    let other = beds.iter().find(|b| b["entity"] != told["chosen"]).unwrap()["entity"].clone();
    assert!(told["lies_s"].as_f64().unwrap() < 9.0 && told["start"]["m"].is_number(), "{told}");
    g.open(who, Screen::Fallen);
    // The bedroll of the other one will do as well.
    g.send(who, json!({"do": "wake_at", "entity": other}));
    g.until("the other bedroll", |g| g.ask(who, json!({"ask": "fallen"}))["chosen"] == other);
    g.until("standing again", |g| g.ask(who, json!({"ask": "fallen"})).is_null());
    let bed = ff_api::EntityId(other.as_u64().unwrap() as u32);
    let bed = g.stage.players[who].client.waking().1.iter().find(|b| b.0 == bed).unwrap().1;
    g.until("beside it", |g| g.stage.players[who].client.me().pos.within(bed, 4000));
}

/// From one microphone to the other sound card, with who speaks on the screen, and mute.
#[test]
fn what_one_says_is_heard_by_the_other() {
    let mut g = Game::new("menus-voice");
    let (mut ada, _hers) = ff_game::Listening::new().unwrap();
    let (mut bob, mut card) = ff_game::Listening::new().unwrap();
    let hears = ff_game::Hears { seconds: 0.016, voices: 1.0, ..Default::default() };
    g.run(60);
    // A hum of 0.4 s, and as long a pause.
    let mut spoken = 0;
    let mut second = |g: &mut Game, talks: bool| {
        let (mut loud, mut seen) = (0.0f32, false);
        for frame in 0..60 {
            let hum = |n: usize| {
                let t = (spoken + n) as f32 / 48_000.0;
                (1..8).map(|h| (t * 140.0 * h as f32 * std::f32::consts::TAU).sin() * 0.05).sum::<f32>()
            };
            let sound: Vec<f32> = (0..800).map(hum).collect();
            spoken += 800;
            let says = talks && frame < 24;
            assert!(ada.speak(&mut g.stage.players[0].client, &sound, 1, 48_000, says));
            g.run(1);
            bob.voices(&mut g.stage.players[1].client, &hears);
            // Nothing else makes a sound: this card was never told of anything but voices.
            let mut out = [0.0; 1600];
            card.fill(&mut out);
            loud = out.iter().fold(loud, |most, x| most.max(x.abs()));
            seen |= g.ask(1, json!({"ask": "voices"}))["who"][0]["name"] == "Ada";
            if says && frame > 5 {
                assert_eq!(g.ask(0, json!({"ask": "voices"}))["own"], "yes");
            }
        }
        (loud, seen)
    };
    let (quiet, seen) = second(&mut g, false);
    assert!(!seen);
    let (loud, seen) = second(&mut g, true);
    assert!(seen && loud > quiet + 0.1, "{quiet} and then {loud}");
    assert_eq!(g.ask(0, json!({"ask": "voices"}))["own"], Value::Null, "the key is up");

    // Bob has enough of it.
    let who = g.ask(1, json!({"ask": "talk"}))["speakers"][0].clone();
    assert_eq!((&who["name"], &who["muted"]), (&json!("Ada"), &json!(false)));
    let desk = &mut g.desks[1];
    let wish = json!({"do": "mute", "name": who["name"], "yes": true});
    desk.known.door(&mut g.stage.players[1].client).send(&wish);
    second(&mut g, false);
    let (still, seen) = second(&mut g, true);
    assert!(!seen && still < quiet + 0.1, "{still}");
    assert_eq!(g.ask(1, json!({"ask": "talk"}))["speakers"][0]["muted"], true);

    let desk = &mut g.desks[1];
    let wish = json!({"do": "mute", "name": "Ada", "yes": false});
    desk.known.door(&mut g.stage.players[1].client).send(&wish);
    // The microphone test: Ada hears themself, and nothing of it reaches Bob.
    let (mut ada_test, mut own_card) = ff_game::Listening::new().unwrap();
    let (mut own, mut there) = (0.0f32, 0.0f32);
    for frame in 0..60 {
        let sound: Vec<f32> = (0..800).map(|n| ((frame * 800 + n) as f32 * 0.02).sin() * 0.2).collect();
        assert!(ada_test.try_out(&mut g.stage.players[0].client, &sound, 1, 48_000));
        g.run(1);
        ada_test.voices(&mut g.stage.players[0].client, &hears);
        bob.voices(&mut g.stage.players[1].client, &hears);
        for (card, most) in [(&mut own_card, &mut own), (&mut card, &mut there)] {
            let mut out = [0.0; 1600];
            card.fill(&mut out);
            *most = out.iter().fold(*most, |most, x| most.max(x.abs()));
        }
    }
    assert!(own > 0.05 && there < quiet + 0.1, "{own} and {there}");
}

#[test]
fn a_blade_fitted_with_parts_is_seen_to_be_another_one() {
    let mut g = Game::new("fitted-blade");
    g.run(30);
    let goods = ["fine_longsword", "clay", "sand", "iron_bar", "plank", "steel_bar", "leather"];
    g.stage.conjure(0, &goods);
    g.run(30);
    g.open(0, Screen::Gear);
    g.click(0, "Make a weapon");
    (0..30).for_each(|_| g.run(1));
    g.click(0, "Fit parts");
    g.until("the sockets", |g| g.sees(0, "Worked by"));
    g.click(0, "Worked by");
    g.run(2);
    g.click(0, "Water Quench");
    g.run(10);
    g.click(0, "Make it");
    let space = |pressed| Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Default::default(),
    };
    for n in 0..600 {
        g.stage.frame();
        let events = if n % 17 == 3 { vec![space(true)] } else { vec![space(false)] };
        g.draw(0, events);
        g.draw(1, vec![]);
    }
    g.until("the new blade", |g| {
        let pieces = g.stage.players[0].client.own_gear().0;
        pieces.iter().any(|p| p.works.parts[1] == 20)
    });
    assert!(g.desks[0].refused.is_empty(), "{:?}", g.desks[0].refused);
}

/// One writes a flask's recipe on the vat's screen, the other has it mixed, fills and throws one.
#[test]
fn two_players_brew_a_flask_and_throw_it() {
    let mut content = easy_content();
    let first = content.find_stage("settlement").unwrap();
    content.gear.components.iter_mut().for_each(|c| c.stage = first);
    let mut g = Game::on(Stage::with("menus-vat", FAST, content));
    g.stage.conjure(0, &["braced_frame", "copper_foil", "brick_panel", "charcoal", "sawdust", "linen_thread"]);
    g.stage.conjure(0, &["clay", "flask"]);
    let vat = g.put_up("blending_vat", 0);
    for (item, n) in [("charcoal", 4), ("sawdust", 4), ("linen_thread", 2), ("clay", 2), ("flask", 2)] {
        let put = g.stage.players[0].put(vat, item, n);
        g.stage.act(0, put);
    }
    g.run(30);
    (0..2).for_each(|who| g.open(who, Screen::Chest(u64::from(vat.0))));
    g.until("the recipes of the vat", |g| (0..2).all(|who| g.sees(who, "Recipes")));
    (0..2).for_each(|who| g.click(who, "Recipes"));
    g.run(10);
    for part in ["Smoke", "Quick Match", "Clay Pot", "Write into the book"] {
        g.click(0, part);
        g.run(10);
    }
    g.until("Ada's recipe for Bob", |g| g.sees(1, "Mix this"));
    g.click(1, "Mix this");
    let ready = |g: &mut Game| g.ask(1, json!({"ask": "vat", "entity": vat.0}))["made"].as_u64();
    g.until("two flasks in the vat", |g| ready(g) == Some(2));
    // the screen asks anew a few times a second
    g.run(90);
    g.click(1, "Fill your flasks");
    g.until("Bob's flasks", |g| g.stage.players[1].client.flasks().any(|f| f.left == 2));

    let piece = g.stage.players[1].client.flask().unwrap().works.tag;
    let throw = ff_api::BrewAct::Throw { piece, yaw: 0, pitch: -40_000 };
    g.stage.act(1, PlayerCommand::Gear { act: ff_api::GearAct::Brew { act: throw } });
    g.until("the cloud on Ada's screen", |g| {
        g.run(1);
        g.stage.players[0].client.clouds().iter().any(|c| c.state == 2 && c.radius_mm > 0)
    });
}

/// A watcher that one ties by its window works for the other: the lever window and the ropes it shows are the same.
#[test]
fn ropes_that_one_ties_show_for_the_other() {
    let mut g = Game::new("menus-signals");
    let goods = ["cog_wheel", "copper_foil", "rope", "plank", "iron_strap", "nail"];
    g.stage.conjure(0, &goods);
    let at = g.stage.players[0].client.me().pos;
    let chest = common::build_paid(&mut g.stage, 0, "chest", at.x + 4000, at.z);
    let device = |g: &mut Game, id: &str, north: i32| {
        let id = g.stage.content.find_transport(id).unwrap();
        let pos = ff_base::Pos::new(at.x + 3000, at.y, at.z + north);
        let kind = ff_api::BuildKind::Junction { id };
        g.stage.build(0, PlayerCommand::Place { kind, pos, turn: ff_api::QuarterTurn::new(0) })
    };
    let (sensor, gate) = (device(&mut g, "signal_sensor", 3000), device(&mut g, "signal_gate", -3000));
    g.run(30);
    g.open(0, Screen::Machine(u64::from(sensor.0)));
    g.click(0, "Tie a rope");
    g.run(60);
    g.click(0, "On when empty");
    let see = |g: &mut Game, who: usize, e: ff_api::EntityId| g.ask(who, json!({"ask": "machine", "entity": e.0}));
    g.until("the empty chest is seen by the other", |g| {
        let shown = see(g, 1, sensor);
        let first = &shown["signal"]["inputs"][0];
        shown["signal"]["on"] == true && (&first["entity"], &first["tied"]) == (&json!(chest.0), &json!(true))
    });
    let wish = json!({"do": "wire", "entity": sensor.0, "with": gate.0, "out": true, "on": true});
    assert_eq!(g.send(1, wish), json!({"ok": true}));
    g.until("the gate follows", |g| see(g, 0, gate)["signal"]["on"] == true);
    let wish = json!({"do": "set_signal", "entity": sensor.0, "signal": "carries", "item": "nail"});
    assert_eq!(g.send(1, wish), json!({"ok": true}));
    g.until("no nails are there", |g| {
        let shown = see(g, 0, sensor);
        shown["signal"]["item"] == "nail" && shown["signal"]["on"] == false
    });
    g.until("the gate a step later", |g| see(g, 0, gate)["signal"]["on"] == false);
}

#[test]
fn a_lock_on_a_thing_holds_for_the_own_bag_only() {
    let mut g = Game::new("menus-keep");
    g.stage.conjure(0, &["plank"]);
    g.stage.conjure(1, &["plank"]);
    g.run(30);
    g.open(0, Screen::Bag);
    let plank = format!("bag.carry {}", g.desks[0].known.name("item", "plank"));
    g.right_click(0, &plank);
    g.run(6);
    g.click(0, "Lock it");
    g.until("the lock", |g| g.sees(0, &format!("{plank}, locked")));
    assert_eq!(g.ask(0, json!({"ask": "bag"}))["marks"]["plank"], "locked");
    assert!(g.ask(1, json!({"ask": "bag"}))["marks"]["plank"].is_null());
    g.right_click(0, &format!("{plank}, locked"));
    g.run(6);
    assert!(!g.sees(0, "Drop one"));
    // What the gear screen takes beside the three old places is there for both. The content has no goods for the
    // further places yet, so none is shown.
    for who in 0..2 {
        let gear = g.ask(who, json!({"ask": "gear"}));
        assert_eq!(gear["further"], json!([]));
        assert_eq!(gear["second"]["on"], 0);
    }
    g.open(0, Screen::Gear);
    assert!(g.sees(0, "Second weapon") && !g.sees(0, "Feet"));
}
