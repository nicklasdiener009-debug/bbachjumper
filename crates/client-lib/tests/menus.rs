//! The menus on the running game: what they ask and what they send. With two players on a real
//! server this waits until the server is on the main version.

use ff_api::{BuildKind, EntityId, Ground, PlayerCommand, QuarterTurn};
use ff_base::Pos;
use ff_client_core::{content, Client, Note};
use ff_game::Known;
use ff_menus::{Door, Menus, Screen};
use serde_json::{json, Value};
use std::sync::Arc;

struct Game {
    client: Client,
    known: Known,
}

impl Game {
    fn new() -> Self {
        Self::with(content().unwrap())
    }

    fn with(mut content: ff_content::Content) -> Self {
        // Nobody lays shafts here.
        content.machines.iter_mut().for_each(|m| m.power_w = 0);
        let mut client = Client::offline(Arc::new(content));
        client.update(50_000);
        Self { client, known: Known::new("en").unwrap() }
    }

    fn ask(&mut self, question: Value) -> Value {
        self.known.door(&mut self.client).ask(&question)
    }

    fn send(&mut self, wish: Value) -> Value {
        let answer = self.known.door(&mut self.client).send(&wish);
        self.client.update(100_000);
        answer
    }

    fn put_up(&mut self, name: &str, east: i32) -> EntityId {
        self.put_up_at(name, east, 0)
    }

    fn put_up_at(&mut self, name: &str, east: i32, north: i32) -> EntityId {
        let (me, id) = (self.client.me().pos, self.client.content().find_machine(name).unwrap());
        let (x, z) = (me.x + east, me.z + north);
        let pos = Pos::new(x, self.client.land().height(x, z), z);
        self.client.notes();
        self.client.send(PlayerCommand::Place { kind: BuildKind::Machine { id }, pos, turn: QuarterTurn::new(0) });
        self.client.update(20_000);
        let new = |n: Note| if let Note::Built { entity, .. } = n { Some(entity) } else { None };
        self.client.notes().into_iter().find_map(new).expect("it is built")
    }
}

#[test]
fn a_chest_gives_and_takes() {
    let mut g = Game::new();
    let chest = g.put_up("chest", 3000);
    assert_eq!(g.send(json!({"do": "put", "entity": chest.0, "item": "nail", "amount": 40})), json!({"ok": true}));
    let inside = |g: &Game| g.client.machine(chest).unwrap().inside.iter().map(|s| s.amount).sum::<u32>();
    assert_eq!(inside(&g), 40);
    let shown = g.ask(json!({"ask": "chest", "entity": chest.0})).to_string();
    assert!(shown.contains("nail") && shown.contains("40"), "{shown}");
    assert_eq!(g.send(json!({"do": "take", "entity": chest.0, "item": "nail", "amount": 15})), json!({"ok": true}));
    assert_eq!(inside(&g), 25);
    // Out of reach, said at once and in words that the menus know.
    let far = g.put_up("chest", 13_000);
    let answer = g.send(json!({"do": "take", "entity": far.0, "item": "nail", "amount": 1}));
    assert_eq!(answer, json!({"refused": "too_far"}));
    assert_eq!(g.send(json!({"do": "take", "entity": 99_999, "item": "nail"})), json!({"refused": "no_such_thing"}));
}

#[test]
fn a_machine_says_what_it_waits_for() {
    let mut g = Game::new();
    let bench = g.put_up("shaping_bench", 4000);
    let see = |g: &mut Game| g.ask(json!({"ask": "machine", "entity": bench.0}));
    assert_eq!(see(&mut g)["state"], "no_recipe");
    assert_eq!(g.send(json!({"do": "set_recipe", "entity": bench.0, "recipe": "peg"})), json!({"ok": true}));
    let waits = see(&mut g);
    assert_eq!(
        (waits["about"].as_str(), waits["work"]["recipe"].as_str().or(waits["work"].as_str())),
        (Some("plank"), Some("peg")),
        "{waits}"
    );
    assert_eq!(g.send(json!({"do": "set_switch", "entity": bench.0, "on": false})), json!({"ok": true}));
    assert_eq!(see(&mut g)["state"], "off");
    assert_eq!(g.send(json!({"do": "set_speed", "entity": bench.0, "speed": 60})), json!({"ok": true}));
    assert_eq!(see(&mut g)["speed"], 60.0);
    // Without a speed part it goes no faster than usual.
    g.send(json!({"do": "set_speed", "entity": bench.0, "speed": 150}));
    assert_eq!(see(&mut g)["speed"], 60.0);
}

/// The page of a machine says how far it is heard, and the notebook how far the factory is.
#[test]
fn noise_is_told_on_the_pages() {
    let mut g = Game::new();
    let bench = g.put_up("shaping_bench", 4000);
    assert_eq!(g.send(json!({"do": "set_recipe", "entity": bench.0, "recipe": "peg"})), json!({"ok": true}));
    assert!(g.ask(json!({"ask": "factory"}))["noise"].is_null(), "a silent factory says nothing of noise");
    assert_eq!(g.send(json!({"do": "put", "entity": bench.0, "item": "plank", "amount": 20})), json!({"ok": true}));
    let noise = g.ask(json!({"ask": "machine", "entity": bench.0}))["noise"].clone();
    assert!(noise["heard_m"].as_u64().is_some_and(|m| m > 0), "{noise}");
    assert_eq!((&noise["share_pct"], &noise["site_m"]), (&json!(100), &noise["heard_m"]), "{noise}");
    let factory = g.ask(json!({"ask": "factory"}))["noise"].clone();
    assert_eq!(factory["loudest"], json!([["shaping_bench", noise["heard_m"]]]), "{factory}");
}

/// A bed tells what its crop does to the ground, and which one would like it.
#[test]
fn a_bed_tells_about_its_ground() {
    let mut g = Game::new();
    let bed = g.put_up("seed_field", 12_000);
    let see = |g: &mut Game| g.ask(json!({"ask": "machine", "entity": bed.0}))["field"].clone();
    assert_eq!(see(&mut g)["soil"], json!([50.0, 50.0, 50.0]));
    assert_eq!(g.send(json!({"do": "set_recipe", "entity": bed.0, "recipe": "pea"})), json!({"ok": true}));
    let field = see(&mut g);
    assert_eq!((&field["draws"], &field["gives"]), (&json!("bloom"), &json!("leaf")), "{field}");
    assert_eq!((&field["crop"], &field["best"]), (&json!("pea"), &json!("squash")), "{field}");
}

/// Engines say which of the two they lack, and a mill that nobody uses isn't waiting.
#[test]
fn an_engine_says_what_it_waits_for() {
    let mut g = Game::new();
    let mill = g.put_up("windmill", 12_000);
    let shown = g.ask(json!({"ask": "machine", "entity": mill.0}));
    assert_eq!(shown["state"], "working", "{shown}");
    let engine = g.put_up("coal_engine", -7000);
    let see = |g: &mut Game| {
        let shown = g.ask(json!({"ask": "machine", "entity": engine.0}));
        (shown["state"].as_str().unwrap().to_owned(), shown["about"].as_str().unwrap_or_default().to_owned())
    };
    assert_eq!(see(&mut g), ("waiting".to_owned(), "coal".to_owned()));
    let coal = json!({"do": "put", "entity": engine.0, "item": "coal", "amount": 3});
    assert_eq!(g.send(coal), json!({"ok": true}));
    assert_eq!(see(&mut g), ("waiting".to_owned(), "water".to_owned()));
}

#[test]
fn stage_deliveries_and_unlocks_are_those_of_the_team() {
    let mut g = Game::new();
    let team = g.client.progress().clone();
    let content = g.client.content().clone();
    let stage = content.stage(team.stage).unwrap().id.clone();
    let shown = g.ask(json!({"ask": "stage"}));
    assert_eq!(shown["stage"], stage.as_str(), "{shown}");
    for wrong in [json!({"do": "buy_unlock", "unlock": "nothing"}), json!({"do": "deliver", "item": "nothing"})] {
        assert_eq!(g.send(wrong), json!({"refused": "invalid"}));
    }
}

#[test]
fn every_screen_draws_with_the_running_game() {
    let mut g = Game::new();
    let (bench, chest) = (g.put_up("shaping_bench", 4000), g.put_up("chest", -3000));
    let mut menus = Menus::new(&g.known.door(&mut g.client));
    let about = |e: EntityId| u64::from(e.0);
    let names = [
        "build_menu",
        "bag",
        "stage",
        "deals",
        "health",
        "notebook",
        "map",
        "planner",
        "settings",
        "raid",
        "raid_report",
    ];
    let screens = names.map(|n| (n, 0)).into_iter().chain([("machine", about(bench)), ("chest", about(chest))]);
    let mut now = 0.0;
    for (name, about) in screens {
        menus.open(Screen::named(name, about).unwrap());
        let mut shapes = 0;
        for _ in 0..5 {
            now += 1.0 / 60.0;
            let mut picture = menus.frame(&mut g.known.door(&mut g.client), [1280, 720], now, vec![]);
            shapes = picture.shapes.len();
            picture.textures.clear();
        }
        assert!(shapes > 0 && menus.is_open(), "{name}");
    }
}

#[test]
fn the_map_shows_the_running_game() {
    let mut g = Game::new();
    let land = g.ask(json!({"ask": "land"}));
    let map = g.client.land().clone();
    // The veins of the mines lie under the sites and are not on the map. Without a server nothing has to be found.
    let above = map.deposits().filter(|(_, d)| ff_api::Ground::storey(&*map, d.pos) == 0);
    let ground = g.ask(json!({"ask": "ground"}));
    assert_eq!(ground["ore"].as_array().unwrap().len(), above.count());
    // What is there to be discovered is kept from the player.
    let hidden = ["cave", "old_workshop", "ruin", "shrine", "watchtower", "wreck"];
    assert!(land["places"].as_array().unwrap().iter().all(|p| !hidden.contains(&p["kind"].as_str().unwrap())));

    assert_eq!(g.ask(json!({"ask": "map"}))["built"], json!([]));
    g.put_up("chest", 3000);
    let around = g.ask(json!({"ask": "map"}));
    let me = g.client.me();
    let near = |v: &Value, mm: f64| (v.as_f64().unwrap() - mm / 1000.0).abs();
    assert!(near(&around["me"]["x"], me.feet[0]) < 0.01 && near(&around["me"]["z"], me.feet[2]) < 0.01, "{around}");
    let built = around["built"].as_array().unwrap();
    assert_eq!(built.len(), 1, "{around}");
    assert!(near(&built[0][0], me.feet[0] + 3000.0) <= 4.0 && near(&built[0][1], me.feet[2]) <= 4.0, "{around}");

    let shape = g.known.door(&mut g.client).land().unwrap();
    let (x, z) = (me.pos.x as f32 / 1000.0, me.pos.z as f32 / 1000.0);
    let high = map.height(me.pos.x, me.pos.z) as f32 / 1000.0;
    assert!(((shape.at)(x, z).height - high).abs() < 0.05);
}

/// The stores are counted all at once, because there may be thousands of them.
#[test]
fn what_lies_in_all_stores_is_counted_together() {
    let mut g = Game::new();
    let (a, b) = (g.put_up("chest", 3000), g.put_up("chest", -3000));
    let name = g.ask(json!({"ask": "stage"}))["delivery"][0]["item"].as_str().unwrap().to_owned();
    let item = g.client.content().find_item(&name).unwrap();
    for (chest, amount) in [(a, 3), (b, 4)] {
        assert_eq!(
            g.send(json!({"do": "put", "entity": chest.0, "item": name, "amount": amount})),
            json!({"ok": true})
        );
    }
    assert_eq!(g.client.inside([a, b, a, EntityId(9999)]), [(item, 7)].into());
    let told = g.ask(json!({"ask": "stage"}));
    let one = told["delivery"].as_array().unwrap().iter().find(|d| d["item"] == name.as_str()).unwrap();
    assert_eq!(one["stock"].as_f64().unwrap() - one["carried"].as_f64().unwrap(), 7.0, "{one}");
    // The goal in the display counts the same goods.
    assert!(g.ask(json!({"ask": "goal"})).is_null());
    let at = format!("delivery:{}", told["stage"].as_str().unwrap());
    assert_eq!(g.send(json!({"do": "aim", "at": at})), json!({"ok": true}));
    let goal = g.ask(json!({"ask": "goal"}));
    let same = goal["goods"].as_array().unwrap().iter().find(|d| d["item"] == name.as_str()).unwrap();
    assert_eq!(same["have"].as_f64().unwrap(), one["done"].as_f64().unwrap() + one["stock"].as_f64().unwrap());
}

/// The hint of the lesson follows what the player does in the running game.
#[test]
fn the_lesson_says_what_to_do_next() {
    // Offline everything is unlocked, and the newest lesson is shown. Under other names the
    // screens don't know the unlocks after the joiner's, so that its lesson is the newest.
    let mut content = content().unwrap();
    let joinery = content.unlocks.iter().find(|u| u.id == "joinery").unwrap().order;
    let stage = content.find_stage("settlement");
    let later = content.unlocks.iter_mut().filter(|u| Some(u.stage) != stage || u.order > joinery);
    later.for_each(|u| u.id.insert_str(0, "later_"));
    let mut g = Game::with(content);
    let hint = |g: &mut Game| g.ask(json!({"ask": "lesson"}))["hint"].clone();
    // A joiner's bench makes cogs.
    assert_eq!(hint(&mut g), json!({"say": "hint.build", "machine": "joiner_bench", "task": 0}));
    let bench = g.put_up("joiner_bench", 6000);
    let choose = json!({"say": "hint.choose", "machine": "joiner_bench", "recipe": "cog_wheel", "task": 0});
    assert_eq!(hint(&mut g), choose);
    let set = json!({"do": "set_recipe", "entity": bench.0, "recipe": "cog_wheel"});
    assert_eq!(g.send(set), json!({"ok": true}));
    g.client.update(20_000);
    let feed = json!({"say": "hint.feed", "machine": "joiner_bench", "item": "plank", "task": 0});
    assert_eq!(hint(&mut g), feed);
    assert_eq!(g.send(json!({"do": "set_switch", "entity": bench.0, "on": false})), json!({"ok": true}));
    g.client.update(20_000);
    assert_eq!(hint(&mut g)["say"], "hint.off");
}

/// The page of tools works out what a tool would be by itself. Here it says the same as the rules, for every tool there is.
#[test]
fn the_page_of_tools_says_what_the_rules_say() {
    use ff_content::{ToolKind, ToolMake, ToolSlot};
    let g = Game::new();
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let screens =
        ff_screens::Screens::new(ff_screens::Catalogue::load(&folder, "en").unwrap(), ff_screens::Game::default());
    let c = g.client.content();
    let id = |item: ff_content::ItemId| c.item(item).unwrap().id.clone();
    let usual = c.balance["dowse_reach_mm"] as u32 / 1000;
    let kinds = [ToolKind::Axe, ToolKind::Pick, ToolKind::Spade, ToolKind::Sickle, ToolKind::Rod];
    let mut seen = 0;
    for (kind, name) in kinds.into_iter().zip(["axe", "pick", "spade", "sickle", "rod"]) {
        let goods = c.tool_goods(kind).unwrap();
        let numbers = |slot| (0..16).filter(move |n| c.tool_part(kind, slot, *n).is_some());
        for (head, metal) in numbers(ToolSlot::Head).flat_map(|h| numbers(ToolSlot::Metal).map(move |m| (h, m))) {
            for (haft, binding) in numbers(ToolSlot::Haft).flat_map(|h| numbers(ToolSlot::Binding).map(move |b| (h, b)))
            {
                let make = ToolMake([head, metal, haft, binding]);
                let told = screens.ask(&json!({"ask": "tools", "tool": name, "make": make.0}));
                let made = c.made(goods, make.packed()).unwrap();
                assert_eq!(told["base"], make.packed(), "{name} {make:?}");
                let own = [ff_content::OwnTool { n: 0, item: goods, parts: make.packed(), chosen: true }];
                let rod = c.best_rod(None, std::iter::empty(), &own);
                for one in told["gets"].as_array().unwrap() {
                    let item = c.find_item(one["item"].as_str().unwrap()).unwrap();
                    let n = match &rod {
                        Some(rod) => rod.reach(item, c.rod_for(item)).map(|pct| usual * pct / 100),
                        None => made.pace_at(c, item),
                    };
                    assert_eq!(one["n"], json!(n), "{name} {make:?} {one}");
                    let with = made.finds(c, item).filter(|_| n.is_some()).map(|(every, found)| (id(found), every));
                    assert_eq!(
                        one["with"],
                        with.map_or(Value::Null, |(item, every)| json!({"item": item, "every": every}))
                    );
                    if let Some(into) = one["into"]["item"].as_str() {
                        assert!(c.makes(item, c.find_item(into).unwrap()).is_some());
                    }
                }
                let number = |id: &str| {
                    told["numbers"].as_array().unwrap().iter().find(|n| n["id"] == id).map(|n| n["n"].clone())
                };
                match &rod {
                    Some(rod) => assert_eq!(number("time"), Some(json!(rod.time_pct))),
                    None => {
                        assert_eq!(number("pace"), Some(json!(made.pace_pct())));
                        assert_eq!(number("luck"), Some(json!(made.luck_pct())));
                        assert_eq!(number("learns"), Some(json!(made.learn_pct())));
                    }
                }
                if make.0 != [0; 4] {
                    let cost: Vec<_> = made.cost().into_iter().map(|(i, n)| (json!(id(i)), json!(n))).collect();
                    let asked = told["cost"].as_array().unwrap().iter();
                    assert_eq!(asked.map(|c| (c["item"].clone(), c["need"].clone())).collect::<Vec<_>>(), cost);
                }
                seen += 1;
            }
        }
    }
    assert!(seen > 9000, "{seen}");
}

/// A bench that wants more planks than the saw before it makes: the page says by how much, and what helps.
#[test]
fn too_little_says_what_helps() {
    let mut g = Game::new();
    let [saw, bench] = [-4000, 5000].map(|north| g.put_up_at("shaping_bench", 4000, north));
    let content = g.client.content().clone();
    for (entity, recipe) in [(saw, "plank"), (bench, "peg")] {
        assert_eq!(g.send(json!({"do": "set_recipe", "entity": entity.0, "recipe": recipe})), json!({"ok": true}));
    }
    let port = |entity, flow| {
        let ports = &content.machine(content.find_machine("shaping_bench").unwrap()).unwrap().ports;
        let fits = |p: &ff_content::Port| p.kind == ff_content::PortKind::Belt && p.flow == flow;
        ff_api::PortRef { entity, port: ports.iter().position(fits).unwrap() as u8 }
    };
    let (from, to) = (port(saw, ff_content::Flow::Out), port(bench, ff_content::Flow::In));
    let kind = content.find_transport("belt_1").unwrap();
    g.client.notes();
    g.client.send(PlayerCommand::PlaceLine { kind, from, to, via: vec![] });
    g.client.update(20_000);
    let notes = g.client.notes();
    assert!(notes.iter().any(|n| matches!(n, Note::Built { .. })), "{notes:?}");
    assert_eq!(g.send(json!({"do": "set_speed", "entity": saw.0, "speed": 25})), json!({"ok": true}));
    assert_eq!(g.send(json!({"do": "put", "entity": saw.0, "item": "oak_log", "amount": 60})), json!({"ok": true}));
    let see = |g: &mut Game, of: EntityId| g.ask(json!({"ask": "machine", "entity": of.0}));
    let mut waits = Value::Null;
    for _ in 0..2400 {
        g.client.update(50_000);
        waits = see(&mut g, bench);
        if waits["steps"][0]["do"] == "faster" {
            break;
        }
    }
    let (first, second) = (&waits["steps"][0], &waits["steps"][1]);
    assert_eq!((&first["do"], &first["at"]["entity"]), (&json!("faster"), &json!(saw.0)), "{waits}");
    assert_eq!(second["do"], "another", "{waits}");
    let n = |v: &Value| v.as_f64().unwrap();
    assert!(n(&first["makes"]) < n(&first["needs"]) && n(&second["n"]) >= 1.0, "{waits}");
    let got = &waits["flows"]["inputs"][0];
    assert!(n(&got["measured"]) < n(&got["rated"]), "{got}");
}
