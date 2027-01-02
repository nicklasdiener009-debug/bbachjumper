//! Uses the screens as a player does: with the mouse and the keyboard, on the sample game.

use egui::{pos2, vec2, Event, Key, PointerButton, Pos2};
use ff_menus::relief::{Shape, Spot};
use ff_menus::{Door, Keys, Menus, Screen, Want};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;

/// The last are answers that the game gives, not the screens.
struct Sample(ff_screens::Screens, std::collections::BTreeMap<&'static str, Value>);

fn hills() -> Shape {
    let at = |x: f32, z: f32| Spot {
        height: 60.0 + (x / 90.0).sin() * (z / 70.0).cos() * 20.0,
        ground: 0,
        water: x > 2500.0,
    };
    Shape { side: 8192.0, at: Box::new(at) }
}

impl Door for Sample {
    fn ask(&self, q: &Value) -> Value {
        if q["ask"] == "overview" {
            let mill = json!({"entity": 4, "kind": "machine", "id": "horse_mill", "m": 212.0, "eighth": 2});
            let mut stuck = mill.clone();
            stuck.as_object_mut().unwrap().extend([
                ("state".into(), json!("waiting")),
                ("about".into(), json!("barley")),
                ("beginning".into(), json!("nobody_brings")),
                ("others".into(), json!(5)),
            ]);
            return json!({"machines": 12, "working": 6, "stuck": vec![stuck; 12],
                "short": vec![json!({"item": "iron_ore", "waiting": 3, "stored": 40, "from": mill}); 12]});
        }
        if q["ask"] == "machine" && (900..903).contains(&q["entity"].as_u64().unwrap_or(0)) {
            let near = |tied: bool| json!({"entity": 4, "kind": "machine", "id": "chest", "m": 3.0, "eighth": 2, "tied": tied});
            let rows = vec![near(true), near(false), near(false)];
            let (id, set, sets) = match q["entity"].as_u64() {
                Some(900) => ("signal_lever", "", vec![]),
                Some(901) => ("signal_sensor", "carries", vec!["full", "empty", "carries", "works"]),
                _ => ("signal_gate", "all", vec!["all", "any", "neither"]),
            };
            return json!({"machine": id, "signal": {"on": true, "set": set, "sets": sets, "item": "iron_ore",
                "choices": ["iron_ore", "plank"], "inputs": rows, "outputs": rows}});
        }
        if q["ask"] == "network" && q["entity"] == 106 {
            let thing = |e: u32, id: &str| json!({"entity": e, "kind": "machine", "id": id, "m": 4.0, "eighth": 2});
            let mut engine = thing(101, "wood_engine");
            let mut works = thing(106, "bloomery");
            for (key, value) in [("gives_kw", 15), ("could_kw", 15), ("fire_pct", 100), ("lasts_s", 240)] {
                engine[key] = json!(value);
            }
            (works["asks_kw"], works["most_kw"]) = (json!(20), json!(20));
            return json!({"state": "short", "made_kw": 15, "stored_kw": 0, "asked_kw": 20, "most_kw": 20,
                "free_kw": -5, "free_at_most_kw": -5, "strained_s": 10, "breaks_after_s": 60, "fuel_s": 240,
                "most_charge_kj": 0, "all_drives": 1, "all_loads": 3, "working": 1, "drives": [engine],
                "loads": [works, {"entity": 77, "asks_kw": 0, "most_kw": 5}], "newest": thing(106, "bloomery"),
                "open": [], "slip": null, "joined": null});
        }
        let own = q["ask"].as_str().and_then(|a| self.1.get(a));
        own.cloned().unwrap_or_else(|| self.0.ask(q))
    }
    fn land(&self) -> Option<Arc<Shape>> {
        Some(Arc::new(hills()))
    }
    fn send(&mut self, w: &Value) -> Value {
        if w["do"] == "steer_spider" {
            return json!({"ok": true});
        }
        self.0.send(w)
    }
}

struct Player {
    menus: Menus,
    door: Sample,
    now: f64,
    size: [u32; 2],
}

impl Player {
    fn new() -> Self {
        Self::in_game("game")
    }

    /// One of the games in `crates/screens/sample`.
    fn in_game(name: &str) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let game = std::fs::read_to_string(root.join(format!("crates/screens/sample/{name}.json"))).unwrap();
        let all = ff_screens::Catalogue::load(&root.join("content"), "en").unwrap();
        let mut door = Sample(ff_screens::Screens::new(all, serde_json::from_str(&game).unwrap()), Default::default());
        let map = std::fs::read_to_string(root.join("crates/screens/sample/map.json")).unwrap();
        let mut map: Value = serde_json::from_str(&map).unwrap();
        door.0.game.land = serde_json::from_value(map["land"].take()).unwrap();
        door.0.game.ground = serde_json::from_value(map["ground"].take()).unwrap();
        door.0.game.around = serde_json::from_value(map["around"].take()).unwrap();
        Self { menus: Menus::new(&door), door, now: 0.0, size: [1280, 720] }
    }

    /// Returns how many triangles were painted.
    fn frame(&mut self, events: Vec<Event>) -> usize {
        self.now += 1.0 / 60.0;
        let mut out = self.menus.frame(&mut self.door, self.size, self.now, events);
        out.textures.clear();
        let corners = |s: &egui::ClippedPrimitive| match &s.primitive {
            egui::epaint::Primitive::Mesh(m) => m.indices.len(),
            _ => 0,
        };
        out.shapes.iter().map(corners).sum::<usize>() / 3
    }

    /// What the menus ask of the engine, without the sounds of the clicks.
    fn wants(&mut self) -> Vec<Want> {
        self.menus.wants().into_iter().filter(|w| !matches!(w, Want::Sound(_))).collect()
    }

    fn open(&mut self, screen: Screen) {
        self.menus.open(screen);
        self.rest();
    }

    fn rest(&mut self) {
        for _ in 0..6 {
            self.frame(vec![]);
        }
    }

    fn mouse(&mut self, at: Pos2, pressed: bool) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        }]);
    }

    fn click(&mut self, words: &str) {
        let at = self.menus.place_of(words).unwrap_or_else(|| panic!("nothing says {words}")).center();
        assert!(at.y < 690.0, "{words} is out of sight, scroll first");
        self.mouse(at, true);
        self.mouse(at, false);
        self.rest();
    }

    fn right_click(&mut self, words: &str) {
        let pos = self.menus.place_of(words).unwrap_or_else(|| panic!("nothing says {words}")).center();
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            let (button, modifiers) = (PointerButton::Secondary, Default::default());
            self.frame(vec![Event::PointerButton { pos, button, pressed, modifiers }]);
        }
        self.rest();
    }

    /// Drags what says `words` onto a number. In the build menu the numbers only show while something is dragged.
    fn put(&mut self, words: &str, slot: usize) {
        let from = self.menus.place_of(words).unwrap_or_else(|| panic!("nothing says {words}")).center();
        self.mouse(from, true);
        self.frame(vec![Event::PointerMoved(from - vec2(0.0, 40.0))]);
        self.frame(vec![]);
        let to = self.slot(slot);
        self.frame(vec![Event::PointerMoved(to)]);
        self.mouse(to, false);
        self.rest();
    }

    /// Drags what says `words` onto a place.
    fn drag(&mut self, words: &str, to: Pos2) {
        let from = self.menus.place_of(words).unwrap_or_else(|| panic!("nothing says {words}")).center();
        self.mouse(from, true);
        self.frame(vec![Event::PointerMoved(from.lerp(to, 0.5))]);
        self.mouse(to, false);
        self.rest();
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            let modifiers = Default::default();
            self.frame(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
        }
        self.rest();
    }

    fn slot(&self, n: usize) -> Pos2 {
        self.menus.place_of(&format!("quick {n}")).unwrap().center()
    }

    /// Takes the piece out at this part of white heat, strikes five times, each this many seconds after the beat, and
    /// waits until it has been shown.
    fn smith(&mut self, heat: f64, late: f64) {
        let press = |p: &mut Self| {
            for pressed in [true, false] {
                let modifiers = Default::default();
                p.frame(vec![Event::Key { key: Key::Space, physical_key: None, pressed, repeat: false, modifiers }]);
            }
        };
        let wait = |p: &mut Self, seconds: f64| {
            for _ in 0..(seconds * 60.0) as usize {
                p.frame(vec![]);
            }
        };
        wait(self, heat * 2.5 - 0.1);
        press(self);
        wait(self, 1.05 + late);
        for _ in 0..5 {
            press(self);
            wait(self, 0.7);
        }
        wait(self, 2.5);
    }

    fn machine(&self, entity: u64) -> Value {
        self.door.ask(&json!({"ask": "machine", "entity": entity}))
    }
}

#[test]
fn a_building_comes_from_the_menu_into_the_hands() {
    let mut p = Player::new();
    p.open(Screen::Build);
    p.click("Farmstead");
    assert_eq!(p.wants(), vec![Want::Hold { kind: "machine".into(), id: "farmstead".into() }]);
    assert!(!p.menus.is_open());
}

/// Each screen names its line in the list of sounds, once when it opens and once when it closes.
#[test]
fn a_screen_is_heard_when_it_opens_and_closes() {
    let events = include_str!("../../sound/data/events.json");
    let events: Value = serde_json::from_str(events).unwrap();
    let mut p = Player::new();
    for (screen, shuts) in [
        (Screen::Map, "menu_close"),
        (Screen::Notebook, "book_shuts"),
        (Screen::Chest(105), "chest_shuts"),
        (Screen::Bag, "menu_close"),
    ] {
        p.menus.wants();
        p.menus.open(screen);
        p.menus.open(screen);
        let wants = p.menus.wants();
        let [Want::Sound(name)] = wants[..] else { panic!("{wants:?}") };
        assert!(events["Screen"][name.strip_prefix("Screen.").unwrap()].is_string(), "{name}");
        p.menus.close();
        p.menus.close();
        assert_eq!(p.menus.wants(), vec![Want::Sound(shuts)]);
    }
}

#[test]
fn a_press_is_heard_once() {
    let mut p = Player::new();
    p.open(Screen::Build);
    p.rest();
    p.menus.wants();
    p.click("Store");
    assert_eq!(p.menus.wants(), vec![Want::Sound("menu_press")]);
    p.rest();
    assert_eq!(p.menus.wants(), vec![]);
}

#[test]
fn what_is_too_dear_stays_in_the_menu() {
    let mut p = Player::new();
    p.open(Screen::Build);
    p.click("Forester's Lodge");
    assert!(p.menus.is_open());
    assert_eq!(p.wants(), vec![]);
    p.frame(vec![Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }]);
    assert!(p.menus.is_open());
    assert_eq!(p.wants(), vec![]);
}

#[test]
fn the_search_finds_a_building_by_what_it_makes() {
    let mut p = Player::new();
    p.open(Screen::Build);
    p.click("Search");
    p.frame(vec![Event::Text("steel bar".into())]);
    p.rest();
    assert!(p.menus.place_of("Crucible Furnace").is_some());
    assert!(p.menus.place_of("Farmstead").is_none());
}

#[test]
fn a_recipe_a_part_and_the_switch() {
    let mut p = Player::new();
    p.open(Screen::Machine(106));
    p.click("Slag Block");
    assert_eq!(p.machine(106)["work"], "slag_block");
    p.click("Drive");
    p.click("Put it in");
    assert_eq!(p.machine(106)["slots"][1]["part"], "brisk_gears");
    p.click("Switch off");
    assert_eq!(p.machine(106)["on"], false);
    p.click("Close");
    assert!(!p.menus.is_open());
}

#[test]
fn a_machine_shows_its_flow_and_the_recipes_again() {
    let mut p = Player::new();
    p.door.0.game.machines.iter_mut().find(|m| m.entity == 106).unwrap().worked = Some(50);
    p.open(Screen::Machine(106));
    // All the sides have room before the switch.
    let (last, switch) = (p.menus.place_of("Refine").unwrap(), p.menus.place_of("Switch off").unwrap());
    assert!(last.right() < switch.left(), "{last} {switch}");
    p.click("Flow");
    let flows = p.machine(106)["flows"].clone();
    let n = |v: &Value| v.as_f64().unwrap();
    assert_eq!(n(&flows["outputs"][0]["measured"]) * 2.0, n(&flows["outputs"][0]["rated"]), "{flows}");
    assert!(p.menus.place_of("Steel Bar: about").is_some());
    p.click("Flow");
    assert!(p.menus.place_of("Steel Bar: about").is_none());
}

#[test]
fn the_power_page_tells_what_is_lacking_and_leads_to_the_engine() {
    let mut p = Player::new();
    p.open(Screen::Machine(106));
    p.click("Power");
    assert!(p.menus.place_of("Too little force").is_none(), "a headline is only read");
    for words in ["Made now: 15", "Lacking now: 5", "Something out of sight", "Wood Fire Engine, 4 m east: gives 15"] {
        assert!(p.menus.place_of(words).is_some(), "{words}");
    }
    p.click("Back to the machine");
    assert!(p.menus.place_of("Made now: 15").is_none());
    p.click("Power");
    p.click("Wood Fire Engine, 4 m east: gives 15");
    p.rest();
    assert!(p.menus.place_of("Made now: 15").is_none(), "the engine's own window");
}

#[test]
fn the_lever_sets_the_speed_when_it_is_let_go() {
    let mut p = Player::new();
    p.open(Screen::Machine(106));
    let track = p.menus.place_of("speed").unwrap();
    p.mouse(track.center(), true);
    p.frame(vec![Event::PointerMoved(track.right_center())]);
    p.rest();
    assert_eq!(p.machine(106)["speed"], 130.0, "not while it moves");
    p.mouse(track.right_center(), false);
    p.rest();
    assert_eq!(p.machine(106)["speed"], 250.0);
}

#[test]
fn a_press_takes_goods_out_and_a_stolen_heart_is_replaced() {
    let mut p = Player::new();
    p.open(Screen::Machine(106));
    p.click("inside steel_bar");
    let left = p.machine(106)["holds"].to_string();
    assert!(!left.contains("steel_bar"), "{left}");
    p.open(Screen::Machine(128));
    p.click("Place it");
    assert_eq!(p.machine(128)["key_part_gone"], false);
}

#[test]
fn every_machine_of_the_sample_has_a_window_and_the_display_shows() {
    let mut p = Player::new();
    p.open(Screen::Machine(9999));
    let empty = p.frame(vec![]);
    for entity in 101..=129 {
        p.open(Screen::Machine(entity));
        let drawn = p.frame(vec![]);
        // A bench opens on hand work, which has no window: its two sides show instead.
        let bench = p.menus.place_of("By itself").is_some() && p.menus.place_of("Close").is_some();
        assert!(bench || drawn > empty, "machine {entity}");
    }
    p.open(Screen::Machine(9999));
    p.click("Close");
    p.rest();
    assert!(p.frame(vec![]) > 0, "the display");
}

impl Player {
    fn scroll(&mut self, at: Pos2, by: f32) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, by),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Default::default(),
        }]);
        for _ in 0..10 {
            self.rest();
        }
    }

    fn carries(&self, item: &str) -> f64 {
        let bag = self.door.ask(&json!({"ask": "bag"}));
        let of = |s: &&Value| s["item"] == item;
        bag["stacks"].as_array().unwrap().iter().filter(of).map(|s| s["amount"].as_f64().unwrap()).sum()
    }
}

#[test]
fn a_bench_and_the_bag_make_things_by_hand() {
    let mut p = Player::new();
    // Pegs are made at their bench; charcoal anywhere.
    p.open(Screen::Machine(127));
    let (planks, pegs) = (p.carries("plank"), p.carries("peg"));
    p.click("Oak Peg");
    // The key makes one peg of the eight that the goods give; more only after asking for more.
    p.click("Craft 1");
    assert_eq!((p.carries("plank"), p.carries("peg")), (planks - 2.0, pegs + 1.0));
    p.click("+");
    p.click("-");
    p.click("Most");
    p.click("Craft ");
    // At most a hundred pieces a press: the seven owed and twelve more runs.
    assert_eq!((p.carries("plank"), p.carries("peg")), (planks - 26.0, pegs + 101.0));
    p.open(Screen::Bag);
    p.click("Craft");
    // Its wheel is turned until the name is in the list.
    for _ in 0..40 {
        match p.menus.place_of("Charcoal").map(|r| r.center().y) {
            Some(y) if y > 620.0 => p.scroll(pos2(200.0, 400.0), -100.0),
            Some(y) if y < 130.0 => p.scroll(pos2(200.0, 400.0), 100.0),
            _ => break,
        }
    }
    p.click("Charcoal");
    assert!(p.menus.place_of("Craft ").is_none(), "its wood is missing");
}

#[test]
fn a_chest_gives_and_takes() {
    let mut p = Player::new();
    p.open(Screen::Chest(126));
    let rope = p.carries("rope");
    p.click("bag.inside Laid Rope");
    assert_eq!(p.carries("rope"), rope + 41.0);
    p.click("bag.bag Laid Rope");
    assert_eq!(p.carries("rope"), 0.0, "what lies in two stacks goes in two presses, or was one");
}

#[test]
fn goods_are_dragged_between_the_chest_and_the_bag() {
    let mut p = Player::new();
    p.open(Screen::Chest(126));
    let rope = p.carries("rope");
    let bag = p.menus.place_of("bag.bag Plank").unwrap().center();
    p.drag("bag.inside Laid Rope", bag);
    assert_eq!(p.carries("rope"), rope + 41.0);
    let chest = p.menus.place_of("bag.inside Plank").unwrap().center();
    p.drag("bag.bag Laid Rope", chest);
    assert_eq!(p.carries("rope"), 0.0);
}

#[test]
fn storing_what_a_chest_already_has_leaves_the_rest() {
    let mut p = Player::new();
    p.open(Screen::Chest(126));
    let salve = p.carries("herbal_salve");
    p.click("Store the same");
    assert_eq!((p.carries("plank"), p.carries("herbal_salve")), (0.0, salve));
}

#[test]
fn goods_go_to_the_great_delivery() {
    let mut p = Player::new();
    p.open(Screen::Stage);
    let done = |p: &Player| p.door.ask(&json!({"ask": "stage"}))["delivery"][0]["done"].as_f64().unwrap();
    let before = done(&p);
    // The line over the road is its handle: right before the next stage stands the gate of this one.
    let next = p.menus.place_of("Windows and Books").unwrap().left_bottom();
    p.mouse(next + vec2(-14.0, 2.0), true);
    p.mouse(next + vec2(-14.0, 2.0), false);
    (0..10).for_each(|_| p.rest());
    p.click("Walls and Workshops: great delivery");
    p.click("Deliver");
    assert_eq!(done(&p), before + 135.0);
}

#[test]
fn a_goal_is_set_and_what_is_carried_is_brought() {
    let mut p = Player::new();
    p.open(Screen::Stage);
    let step = |p: &Player, id: &str| {
        let all = p.door.ask(&json!({"ask": "stage"}));
        all["steps"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap().clone()
    };
    p.click("Walls and Workshops");
    (0..10).for_each(|_| p.rest());
    p.click("Tanning");
    p.click("Set as goal");
    assert_eq!(p.door.ask(&json!({"ask": "goal"}))["unlock"], "tanning");
    let brought = |p: &Player| -> f64 {
        step(p, "tanning")["cost"].as_array().unwrap().iter().map(|c| c["brought"].as_f64().unwrap()).sum()
    };
    assert_eq!(brought(&p), 0.0);
    p.click("Bring");
    assert_eq!(step(&p, "tanning")["state"], "open", "it costs more than the player carries");
    assert!(brought(&p) > 0.0);
    p.click("Our goal");
    assert!(p.door.ask(&json!({"ask": "goal"})).is_null());
}

#[test]
fn optional_steps_and_those_before_the_goal_say_so() {
    let mut p = Player::new();
    p.open(Screen::Stage);
    let all = p.door.ask(&json!({"ask": "stage"}));
    let step = |id: &str| all["steps"].as_array().unwrap().iter().find(|s| s["id"] == id).unwrap();
    assert_eq!((&step("fire_and_sieve")["optional"], &step("tanning")["optional"]), (&json!(true), &json!(false)));
    p.click("Walls and Workshops");
    (0..10).for_each(|_| p.rest());
    assert!(p.menus.place_of("Tanning").is_some());
    assert!(p.menus.place_of("Tanning, On the way to our goal").is_none());
    p.click("Tanning");
    p.click("Set as goal");
    assert!(p.menus.place_of("Tanning, On the way to our goal").is_some());
    assert!(p.menus.place_of("Fire and Sieve, Optional").is_some());
}

#[test]
fn a_wound_is_treated_by_pressing_the_figure() {
    let mut p = Player::new();
    p.open(Screen::Health);
    let bleeds = |p: &Player| p.door.ask(&json!({"ask": "body"}))["parts"][1]["wounds"].to_string();
    assert!(bleeds(&p).contains("bleeding"));
    // The chest of the figure, away from its card.
    p.mouse(pos2(388.0, 320.0), true);
    p.mouse(pos2(388.0, 320.0), false);
    p.rest();
    p.click("Use");
    assert!(!bleeds(&p).contains("bleeding"));
}

#[test]
fn weapon_and_armour_are_chosen() {
    let mut p = Player::new();
    p.open(Screen::Health);
    p.click("Weapons");
    // nobody is given a mace: it is made, of whatever there is enough of
    p.click("Mace");
    p.click("Make a weapon");
    p.click("Bronze");
    p.click("Shaped");
    p.click("Crucible");
    let made = |p: &Player| p.door.ask(&json!({"ask": "gear"}))["gear"].to_string();
    assert!(p.menus.place_of("Make it").is_none(), "there is no crucible steel");
    p.click("Bronze");
    p.click("Heavy");
    let before = made(&p);
    p.click("Make it");
    p.click("Leave it");
    assert_eq!(made(&p), before, "nothing is taken before the last blow");
    p.click("Make it");
    p.smith(0.85, 0.0);
    assert_eq!(made(&p), "[130,48,17,0,75]");
    assert!(p.menus.place_of("Mace").is_some(), "it goes on by itself");
    p.click("Head");
    p.click("Plate");
    assert_eq!(made(&p), "[130,48,17,0,75]", "one press only looks at it");
    p.click("Wear it");
    assert_eq!(made(&p), "[130,3,17,0,75]", "the mace stays in the hand");
    p.click("Body");
    p.click("Plate");
    p.click("Make armour");
    p.click("Iron");
    p.click("Leather");
    p.click("Make it");
    p.smith(0.5, 0.2);
    assert_eq!(made(&p), "[130,3,39,0,75]", "the chosen parts of the mace stay as they were");
}

#[test]
fn a_new_line_is_planned_and_changed() {
    let mut p = Player::new();
    p.open(Screen::Planner);
    p.click("Foundation Course");
    p.click("+");
    p.click("List");
    for step in ["Brick Panel", "Lime Mortar", "Quicklime"] {
        assert!(p.menus.place_of(step).is_some(), "the plan has {step}");
    }
    p.click("Lime Mortar");
    p.click("Bring it");
    assert!(p.menus.place_of("Quicklime").is_none(), "nothing makes mortar any more");
    // Later looks at the core keep the plan as the player left it.
    for _ in 0..60 {
        p.rest();
    }
    assert!(p.menus.place_of("Quicklime").is_none());
    p.scroll(pos2(1066.0, 400.0), -400.0);
    p.click("Make it here");
    assert!(p.menus.place_of("Quicklime").is_some());
}

#[test]
fn the_drawing_can_be_pressed_and_a_typed_amount_counts() {
    let mut p = Player::new();
    p.open(Screen::Planner);
    p.click("Foundation Course");
    p.click("Brick Panel");
    p.click("Back to");
    p.click("amount");
    let all = egui::Modifiers { command: true, ctrl: true, ..Default::default() };
    p.frame(vec![Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: all }]);
    p.frame(vec![Event::Text("400".into())]);
    p.frame(vec![Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    }]);
    p.rest();
    p.click("List");
    p.click("Foundation Course");
    p.click("Check a line");
    p.click("Foundation yard");
    p.click("Plan a new");
    assert!(p.menus.place_of("Brick Panel").is_some(), "the plan is still there");
}

#[test]
fn the_notebook_opens_any_page() {
    let mut p = Player::new();
    p.open(Screen::Notebook);
    p.click("First Tools");
    p.click("Close");
    assert!(!p.menus.is_open());
}

/// What is written on the keys, and their names in the engine.
fn some_keys() -> Keys {
    let all = |keys: [&str; 4]| {
        ["bag", "jump", "sprint", "menu"].iter().zip(keys).map(|(a, k)| (a.to_string(), k.to_owned())).collect()
    };
    Keys {
        labels: all(["Tab", "Space Bar", "Left Shift", "Esc"]),
        names: all(["Tab", "SpaceBar", "LeftShift", "Escape"]),
        taken: vec!["One".into()],
        pad: Default::default(),
    }
}

fn changed<const N: usize>(keys: [(&str, &str); N]) -> Vec<Want> {
    vec![Want::Keys(keys.map(|(action, key)| (action.to_owned(), key.to_owned())).into())]
}

fn escape() -> Event {
    Event::Key { key: Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }
}

#[test]
fn an_action_gets_the_next_key() {
    let mut p = Player::new();
    p.menus.set(Default::default(), some_keys());
    p.open(Screen::Settings);
    assert!(!p.menus.pressed("K"), "nothing waits for it");
    p.click("Bag");
    assert!(p.menus.pressed("K"));
    assert_eq!(p.wants(), changed([("bag", "K")]));
    assert!(!p.menus.pressed("K"), "only the first one");
    // Any mouse button too, also the one that chose the action.
    p.click("Jump");
    assert!(p.menus.pressed("LeftMouseButton"));
    assert_eq!(p.wants(), changed([("jump", "LeftMouseButton")]));
    assert!(p.menus.is_open());
}

#[test]
fn two_actions_swap_their_keys() {
    let mut p = Player::new();
    p.menus.set(Default::default(), some_keys());
    p.open(Screen::Settings);
    p.click("Bag");
    assert!(p.menus.pressed("SpaceBar"));
    assert_eq!(p.wants(), changed([("bag", "SpaceBar"), ("jump", "Tab")]));
    // Its own key again changes nothing, but is used up.
    p.click("Bag");
    assert!(p.menus.pressed("SpaceBar"));
    assert_eq!(p.wants(), vec![]);
    // Whatever is pressed, no two actions ever have the same key and none is lost.
    let mut keys = some_keys().names;
    p.menus.set(Default::default(), some_keys());
    p.rest();
    let pool = ["Tab", "SpaceBar", "LeftShift", "K", "One", "Escape", "RightMouseButton"];
    for turn in 0..200_usize {
        p.click(["Bag", "Jump", "Run"][turn % 3]);
        p.menus.pressed(pool[turn * turn % 11 % pool.len()]);
        for want in p.wants() {
            let Want::Keys(new) = want else { panic!("{want:?}") };
            keys.extend(new);
        }
        let different: std::collections::BTreeSet<_> = keys.values().collect();
        assert_eq!((keys.len(), different.len()), (4, 4), "turn {turn}: {keys:?}");
        assert_eq!(keys["menu"], "Escape");
        // The answer of the engine ends the waiting, also after a key that can't be had.
        p.menus.set(Default::default(), Keys { names: keys.clone(), ..some_keys() });
        p.rest();
    }
}

#[test]
fn some_keys_stay_what_they_are() {
    let mut p = Player::new();
    p.menus.set(Default::default(), Keys { names: Default::default(), ..some_keys() });
    p.open(Screen::Settings);
    assert!(p.menus.place_of("Jump").is_none(), "nobody would carry it out");
    assert!(p.menus.place_of("Usual keys").is_none());

    p.menus.set(Default::default(), some_keys());
    p.rest();
    assert!(p.menus.place_of("Close, or").is_none(), "Escape stays");
    assert!(!p.menus.change_key("menu"));
    // A number takes something in hand. It goes on waiting for a better one.
    p.click("Bag");
    assert!(p.menus.pressed("One"));
    assert_eq!(p.wants(), vec![]);
    assert!(p.menus.pressed("K"));
    assert_eq!(p.wants(), changed([("bag", "K")]));

    // Escape keeps the old key, and only the next one closes.
    p.click("Bag");
    assert!(!p.menus.pressed("Escape"), "the menus see it themselves");
    p.frame(vec![escape()]);
    assert!(p.menus.is_open());
    assert!(!p.menus.pressed("K"), "nothing waits any more");
    p.click("Usual keys");
    assert_eq!(p.wants(), vec![Want::UsualKeys]);
    p.click("Bag");
    p.menus.close();
    assert!(!p.menus.pressed("K"), "closed is over");
    p.open(Screen::Settings);
    assert!(!p.menus.pressed("J"), "it was closed in between");
    p.frame(vec![escape()]);
    assert!(!p.menus.is_open());
    assert_eq!(p.wants(), vec![]);
}

/// The player before any world, with those of `crates/screens/sample/start.json`.
fn at_the_start(known: bool) -> Player {
    let mut p = Player::new();
    if known {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../screens/sample/start.json");
        p.door.0.start = serde_json::from_str(&std::fs::read_to_string(root).unwrap()).unwrap();
    }
    p.open(Screen::Start);
    p
}

const FRIENDS: &str = "friends.example:4020#fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

impl Player {
    fn line(&mut self, state: &str, before: bool, why: &str) {
        let wait = if state == "connecting" { 3.0 } else { 0.0 };
        self.door.0.start.link =
            serde_json::from_value(json!({"state": state, "before": before, "why": why, "wait_s": wait})).unwrap();
        self.wait(0.3);
    }

    fn wait(&mut self, seconds: f64) {
        (0..(seconds * 60.0) as usize).for_each(|_| {
            self.frame(vec![]);
        });
    }
}

#[test]
fn a_new_player_starts_a_world() {
    let mut p = at_the_start(false);
    assert!(p.menus.is_open());
    assert!(p.menus.place_of("Play on").is_none(), "there is none yet");
    p.click("Start a world");
    // Nobody comes in without a name, and nothing is lost by trying.
    p.click("Such as Copper Valley");
    p.frame(vec![Event::Text("Mill Brook".into())]);
    assert!(p.menus.place_of("Other teams").is_none(), "nobody comes in yet");
    p.click("Friends may come in");
    p.click("Other teams may begin here too");
    p.click("Begin");
    assert_eq!(p.door.0.start.book.worlds.len(), 0);
    p.click("How friends see you");
    p.frame(vec![Event::Text("Ada".into())]);
    p.click("Begin");
    p.wait(0.3);
    let start = &p.door.0.start;
    let world = &start.book.worlds[0];
    assert_eq!((start.book.name.as_str(), world.name.as_str(), world.open), ("Ada", "Mill Brook", true));
    assert_eq!((start.link.state.as_str(), start.link.name.as_str()), ("connecting", "Mill Brook"));
    p.click("Stop");
    assert_eq!(p.door.0.start.link.state, "");
    assert!(p.menus.place_of("Join friends").is_some());
}

#[test]
fn into_a_private_world_one_is_invited_by_name() {
    let mut p = Player::new();
    p.door.1.insert(
        "invite",
        json!({"mine": true, "private": true, "friends": true, "line": "", "people": [
            {"name": "Ada", "me": true, "online": true, "team": 0},
            {"name": "Bo", "online": true, "team": 0, "store": true, "dismantle": false, "trade": false},
        ], "invited": [{"name": "Cy", "line": "here#1", "hours_left": 3.5}]}),
    );
    p.open(Screen::Friends);
    assert!(p.menus.place_of("Invite only, home protected").is_some() || p.menus.place_of("Their name").is_some());
    p.click("Their name");
    p.frame(vec![Event::Text("Dee".into())]);
    p.click("May trade");
    p.click("Make the invitation");
    assert!(p.menus.place_of("Cy, 4 h left").is_some() || p.menus.place_of("Copy").is_some());
    p.click("Call off");
}

#[test]
fn a_private_world_is_begun_resumed_and_joined() {
    // Somebody new finds no old one there, and begins alone.
    let mut p = at_the_start(false);
    p.click("Private team world");
    assert!(p.menus.place_of("Resume").is_none(), "there is none yet");
    p.click("How friends see you");
    p.frame(vec![Event::Text("Ada".into())]);
    p.click("Such as Copper Valley");
    p.frame(vec![Event::Text("Hollow Oak".into())]);
    assert!(p.menus.place_of("Other teams").is_none(), "nobody else ever begins there");
    p.click("Begin");
    p.wait(0.3);
    let world = &p.door.0.start.book.worlds[0];
    assert!(world.private && world.mine && !world.friends && !world.open);
    assert_eq!(world.name, "Hollow Oak");

    // The three ways of before are where they were, and the new one comes after them.
    let mut p = at_the_start(true);
    let places = ["My worlds", "Start a world", "Join friends", "Private team world", "Settings"];
    let heights = places.map(|words| p.menus.place_of(words).unwrap().top());
    assert!(heights.is_sorted(), "{heights:?}");
    p.click("Private team world");
    assert!(p.menus.place_of("Copper Valley").is_none(), "that one is shared");
    p.click("Friends may come in by invitation");
    assert!(!p.door.0.start.book.worlds[3].friends);
    p.click("Ash and Ada");
    assert!(p.menus.place_of("Friends may come in").is_none(), "its host says who comes in");
    p.click("Hollow Oak");
    p.click("Play");
    p.wait(0.3);
    assert_eq!(p.door.0.start.link.name, "Hollow Oak");

    let mut p = at_the_start(true);
    p.click("Private team world");
    p.click("Join by invitation");
    p.menus.paste(&format!("{FRIENDS}/ABCDEFGH"));
    p.rest();
    p.click("Join them");
    assert_eq!(p.door.0.start.book.worlds.last().unwrap().address, FRIENDS);
}

#[test]
fn nothing_tells_who_plays_while_others_watch() {
    let mut p = at_the_start(true);
    p.click("My worlds");
    assert!(p.menus.place_of("Copper Valley").is_some());
    p.menus.set(json!({"hide_names": 1.0}).as_object().unwrap().clone(), Default::default());
    p.rest();
    assert!(p.menus.place_of("Copper Valley").is_none());
}

/// With few pictures a second a whole click, the way to the next place and some typing come in one picture.
#[test]
fn a_click_counts_although_the_mouse_is_gone_again() {
    let mut p = at_the_start(false);
    p.rest();
    let quick = |p: &mut Player, words: &str, then: &str| {
        let pos = p.menus.place_of(words).unwrap_or_else(|| panic!("nothing says {words}")).center();
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let away = Event::PointerMoved(pos + egui::vec2(5.0, 60.0));
        let mut events = vec![Event::PointerMoved(pos), button(true), button(false), away];
        events.extend((!then.is_empty()).then(|| Event::Text(then.into())));
        p.frame(events);
        p.rest();
    };
    quick(&mut p, "Start a world", "");
    quick(&mut p, "How friends see you", "Ada");
    quick(&mut p, "Such as Copper Valley", "Mill Brook");
    quick(&mut p, "Begin", "");
    p.wait(0.3);
    let start = &p.door.0.start;
    assert_eq!((start.book.name.as_str(), start.link.name.as_str()), ("Ada", "Mill Brook"));
}

#[test]
fn an_invitation_brings_the_player_to_friends() {
    let mut p = at_the_start(true);
    p.click("Join friends");
    assert!(p.menus.place_of("Join them").is_none(), "without an invitation");
    p.click("Paste");
    assert_eq!(p.wants(), vec![Want::Paste]);
    p.menus.paste("nothing useful");
    p.rest();
    assert!(p.menus.place_of("Join them").is_none());
    p.frame(vec![escape()]);
    assert!(p.menus.is_open(), "there is nothing behind the main menu");
    p.click("Join friends");
    p.menus.paste(&format!("Come and play!\n{FRIENDS}/ABCDEFGH"));
    p.rest();
    p.click("Join them");
    p.wait(0.3);
    let world = p.door.0.start.book.worlds.last().unwrap();
    assert_eq!((world.address.as_str(), world.code.as_str()), (FRIENDS, "ABCDEFGH"));

    p.line("ended", false, "code");
    p.click("Back");
    assert_eq!(p.door.0.start.link.state, "");
}

#[test]
fn a_damaged_world_goes_back_only_when_asked() {
    let mut p = at_the_start(true);
    let link = json!({"state": "ended", "text": "7.log is damaged.", "world": 1, "mend": true});
    p.door.0.start.link = serde_json::from_value(link.clone()).unwrap();
    p.wait(0.3);
    p.click("Back");
    assert_eq!(p.door.0.start.link.state, "");
    p.door.0.start.link = serde_json::from_value(link).unwrap();
    p.wait(0.3);
    p.click("Rescue the world");
    assert_eq!(p.door.0.start.link.name, "Copper Valley");
    // Nobody else's world offers that.
    p.line("ended", false, "closed");
    assert!(p.menus.place_of("Rescue the world").is_none());
}

#[test]
fn a_world_goes_back_to_a_chosen_moment() {
    let mut p = at_the_start(true);
    p.click("My worlds");
    p.click("World of friends");
    assert!(p.menus.place_of("Manage").is_none(), "only our own");
    p.click("Copper Valley");
    p.click("Manage");
    p.click("Older saves");
    p.rest();
    assert!(p.menus.place_of("Go back to then").is_none(), "nothing is chosen yet");
    p.click("1 h 20 min of play ago");
    p.click("Go back to then");
    assert_eq!(p.door.0.start.link.state, "", "asks first");
    p.wait(0.7);
    p.click("Really go back");
    assert_eq!(p.door.0.start.link.name, "Copper Valley");
    p.click("Stop");
    p.door.0.start.older.clear();
    p.click("My worlds");
    p.click("Manage");
    p.click("Older saves");
    p.rest();
    p.click("Leave it");
    p.click("Back");
    assert!(p.menus.place_of("Play").is_some());
}

#[test]
fn our_own_world_is_renamed_deleted_and_brought_back() {
    let mut p = at_the_start(true);
    p.click("My worlds");
    p.click("Copper Valley");
    p.click("Manage");
    assert!(p.menus.place_of("Rename").is_none(), "it has that name");
    let field = p.menus.place_of("Such as Copper Valley").unwrap().center();
    p.mouse(field, true);
    p.mouse(field, false);
    p.frame(vec![Event::Text(" Two".into())]);
    p.click("Rename");
    assert_eq!(p.door.0.start.book.worlds[0].name, "Copper Valley Two");
    p.click("Delete");
    assert_eq!(p.door.0.start.book.worlds[0].deleted, None, "asks first");
    p.wait(0.7);
    p.click("Really delete");
    p.rest();
    assert!(p.door.0.start.book.worlds[0].deleted.is_some());
    // It can't be played by mistake, and comes back whole.
    p.click("Copper Valley Two");
    assert!(p.menus.place_of("Manage").is_none());
    p.click("Bring back");
    p.rest();
    assert_eq!(p.door.0.start.book.worlds[0].deleted, None);
    p.click("Manage");
    p.click("Delete");
    p.wait(0.7);
    p.click("Really delete");
    p.rest();
    p.click("Copper Valley Two");
    p.click("Delete for good");
    assert_ne!(p.door.0.start.book.worlds[0].deleted, Some(0), "asks first");
    p.click("Never bring back");
    assert_ne!(p.door.0.start.book.worlds[0].deleted, Some(0), "a double click is one");
    p.wait(0.7);
    p.click("Never bring back");
    p.rest();
    assert_eq!(p.door.0.start.book.worlds[0].deleted, Some(0));
    assert!(p.menus.place_of("Copper Valley Two").is_none());
}

#[test]
fn worlds_are_played_again_and_only_those_of_friends_forgotten() {
    let mut p = at_the_start(true);
    p.click("Play on");
    assert_eq!(p.door.0.start.link.name, "Copper Valley");
    p.click("Stop");
    p.click("My worlds");
    assert!(p.menus.place_of("Forget").is_none(), "our own work");
    p.click("Friends may come in");
    assert!(p.door.0.start.book.worlds[0].friends);
    p.click("Friends may come in");
    assert!(!p.door.0.start.book.worlds[0].friends);
    p.click("World of friends");
    p.click("Forget");
    assert_eq!(p.door.0.start.book.worlds.len(), 5, "asks first");
    p.wait(0.7);
    p.click("Really forget");
    assert_eq!(p.door.0.start.book.worlds.len(), 4);
    p.click("The old mill");
    // Other settings than the world's are changed from here too, and lead back.
    p.click("Settings");
    p.click("Close");
    assert!(p.menus.place_of("The old mill").is_some());
    p.click("Leave");
    assert_eq!(p.wants(), vec![], "asked first");
    p.click("Yes, leave");
    assert_eq!(p.wants(), vec![Want::Leave]);
    assert!(p.menus.is_open());
}

#[test]
fn a_lost_line_is_told_and_takes_nothing_away() {
    let mut p = Player::new();
    p.open(Screen::Bag);
    p.line("playing", true, "");
    let calm = p.frame(vec![]);
    // A hiccup says nothing.
    p.line("connecting", true, "");
    assert_eq!(p.frame(vec![]), calm);
    p.line("playing", true, "");
    assert_eq!(p.frame(vec![]), calm);
    p.line("connecting", true, "");
    p.wait(1.5);
    assert!(p.frame(vec![]) > calm);
    assert!(p.menus.place_of("Close").is_some(), "the bag stays open");
    p.line("playing", true, "");
    assert!(p.frame(vec![]) > calm, "it is back");
    p.wait(3.5);
    assert_eq!(p.frame(vec![]), calm);

    // Over is over, whatever is open, and also while walking.
    p.menus.close();
    p.line("ended", true, "closed");
    assert!(p.menus.is_open());
    p.frame(vec![escape()]);
    assert!(p.menus.is_open());
    assert!(p.menus.place_of("Close").is_none());
    p.click("To the main menu");
    assert_eq!(p.wants(), vec![Want::Home]);
}

#[test]
fn the_map_moves_zooms_and_finds() {
    let mut p = Player::new();
    p.open(Screen::Map);
    let spot = |p: &Player| p.menus.place_of("Coal at").map(|r| r.center());
    // Close by there is none, so one has to look for it.
    let sees = |p: &Player| p.menus.place_of("Where you stand").map(|r| r.center());
    let first = sees(&p).expect("the player is in the middle");
    assert!(spot(&p).is_none());
    p.click("Coal");
    assert!(spot(&p).is_some(), "the nearest coal is in sight");
    let stood = sees(&p).expect("together with the player");

    // The land follows the mouse.
    let from = pos2(500.0, 600.0);
    p.mouse(from, true);
    p.frame(vec![Event::PointerMoved(from - egui::vec2(40.0, 30.0))]);
    p.mouse(from - egui::vec2(40.0, 30.0), false);
    p.rest();
    let moved = sees(&p).unwrap() - stood;
    assert!((moved - egui::vec2(-40.0, -30.0)).length() < 8.0, "{moved:?}");

    p.click("Where you are");
    assert!((sees(&p).unwrap() - first).length() < 2.0);
    p.click("Whole land");
    assert!(sees(&p).unwrap().y < first.y, "home lies in the north");
    // A second click ends the search.
    p.click("Coal");
    assert!(spot(&p).is_none());
}

#[test]
fn everything_stays_in_sight_at_every_size_of_text() {
    let mut p = Player::new();
    p.door.1.insert("works", json!({"bag": [], "works": [{"work": 0, "stage": 0, "stages": 3, "goods": []}]}));
    p.door.1.insert(
        "invite",
        json!({"mine": true, "private": true, "friends": true, "line": "x", "people": [], "invited": []}),
    );
    for (size, text) in [([1280, 720], 115), ([1280, 720], 80), ([1024, 768], 115), ([2560, 1080], 115)] {
        p.size = size;
        p.menus.settings.insert("text".into(), json!(text));
        for (screen, words) in [
            (Screen::Build, vec!["Close", "Walls"]),
            (Screen::Planner, vec!["Close", "Check a line"]),
            (Screen::Map, vec!["Close", "Whole land", "Where you are", "Meet", "Dig", "Barley"]),
            (Screen::Bag, vec!["Close", "Sort", "Craft"]),
            (Screen::Chest(126), vec!["Close", "Take all", "Store the same"]),
            (Screen::Machine(101), vec!["Close", "Switch off", "speed", "Tool"]),
            (Screen::Machine(900), vec!["Close", "Switch off", "Cut the rope", "Tie a rope"]),
            (Screen::Machine(901), vec!["Close", "On while it works", "Any goods", "Cut the rope", "Tie a rope"]),
            (Screen::Machine(902), vec!["Close", "On when none is on", "Cut the rope", "Tie a rope"]),
            (Screen::Settings, vec!["Close", "Leave", "Size of text"]),
            (Screen::Stage, vec!["Close"]),
            (Screen::Health, vec!["Close", "Weapons"]),
            (Screen::Gear, vec!["Close", "Longsword", "Fists", "Ember Staff", "Arms and legs"]),
            (Screen::Team, vec!["Close", "Maker's mark 12"]),
            (Screen::Notebook, vec!["Close"]),
            (Screen::Overview, vec!["Close", "Iron Ore", "Horse Mill"]),
            (Screen::Contract, vec!["Close", "Order", "Public works"]),
            (Screen::Friends, vec!["Close", "Copy an invitation", "Their name", "May trade", "Ends after a day"]),
            (Screen::Machine(106), vec!["Close", "Switch off", "Flow", "Refine"]),
        ] {
            p.open(screen);
            let points = p.menus.points();
            let seen = egui::Rect::from_min_size(Pos2::ZERO, points);
            for word in words {
                let on = p.menus.place_of(word).unwrap_or_else(|| panic!("{word} on {screen:?} at {text}"));
                assert!(seen.contains_rect(on), "{word} on {screen:?} at {size:?}, {text}%: {on:?} in {points:?}");
            }
        }
        // The bench for hand work, from the bag: its button, the way back and out.
        p.open(Screen::Bag);
        let at = p.menus.place_of("Craft").unwrap().center();
        p.mouse(at, true);
        p.mouse(at, false);
        p.rest();
        for word in ["Close", "Bag", "Weapons and armour", "Craft ", "Most", "Keep in sight"] {
            let on = p.menus.place_of(word).unwrap_or_else(|| panic!("{word} by hand at {text}"));
            let seen = egui::Rect::from_min_size(Pos2::ZERO, p.menus.points());
            assert!(seen.contains_rect(on), "{word} by hand at {size:?}, {text}%: {on:?} in {seen:?}");
        }
    }
}

#[test]
fn the_start_fits_at_every_size_of_text() {
    for (size, text) in [([1280, 720], 115), ([1280, 720], 80), ([1024, 768], 115), ([2560, 1080], 115)] {
        let mut p = at_the_start(true);
        p.size = size;
        p.menus.settings.insert("text".into(), json!(text));
        p.rest();
        for (page, words) in [
            ("My worlds", vec!["Play on", "Play", "Leave"]),
            ("Manage", vec!["Back", "Older saves", "Delete"]),
            ("Older saves", vec!["Leave it", "5 min of play ago"]),
            ("Start a world", vec!["Begin"]),
            ("Join friends", vec!["Paste"]),
        ] {
            let at = p.menus.place_of(page).unwrap().center();
            p.mouse(at, true);
            p.mouse(at, false);
            p.rest();
            let seen = egui::Rect::from_min_size(Pos2::ZERO, p.menus.points());
            for word in words {
                let on = p.menus.place_of(word).unwrap_or_else(|| panic!("{word} on {page} at {text}"));
                assert!(seen.contains_rect(on), "{word} on {page} at {size:?}, {text}%: {on:?} in {seen:?}");
            }
        }
    }
}

#[test]
fn settings_change_at_once_and_show_only_what_works() {
    let mut p = Player::new();
    p.menus.settings.insert("view".into(), json!(94));
    p.menus.settings.insert("upside_down".into(), json!(false));
    p.menus.play.keys.insert("bag".into(), "I".into());
    p.open(Screen::Settings);
    assert!(p.menus.place_of("Mouse speed").is_none(), "nobody passed it in");
    p.click("Turn mouse");
    assert_eq!(p.wants(), vec![Want::Set { what: "upside_down".into(), to: json!(true) }]);
    assert!(p.menus.is_open());

    let bar = p.menus.place_of("Width of view").unwrap();
    p.mouse(bar.right_center(), true);
    // On beyond the end, still held.
    p.frame(vec![Event::PointerMoved(bar.right_center() + egui::vec2(200.0, 0.0))]);
    p.mouse(bar.right_center(), false);
    assert_eq!(p.wants().last(), Some(&Want::Set { what: "view".into(), to: json!(120.0) }));

    // The keyboard reaches it too.
    let press =
        |key| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
    // First "Close", then the first bar.
    for key in [Key::Tab, Key::Tab, Key::ArrowLeft] {
        p.frame(vec![press(key)]);
        p.rest();
    }
    assert_eq!(p.wants(), vec![Want::Set { what: "view".into(), to: json!(119.0) }]);

    p.click("Leave the game");
    p.click("Yes, leave");
    assert_eq!(p.wants(), vec![Want::Leave]);
}

#[test]
fn a_microphone_and_speakers_are_chosen_and_the_test_ends_with_the_page() {
    let mut p = Player::new();
    for (name, value) in [
        ("microphone", json!("")),
        ("microphones", json!(["", "A headset with a very long name indeed"])),
        ("speaker", json!("Desk")),
        ("speakers", json!(["", "Desk"])),
        ("mic_test", json!(false)),
    ] {
        p.menus.settings.insert(name.into(), value);
    }
    p.open(Screen::Settings);
    assert!(p.menus.place_of("Microphone System default").is_some());
    p.click("Microphone: on");
    let chosen = json!("A headset with a very long name indeed");
    assert_eq!(p.wants(), vec![Want::Set { what: "microphone".into(), to: chosen }]);
    assert!(p.menus.place_of("Microphone A headset with a very…").is_some());
    p.click("Speakers: back");
    assert_eq!(p.wants(), vec![Want::Set { what: "speaker".into(), to: json!("") }]);
    p.click("Test microphone");
    assert_eq!(p.wants(), vec![Want::Set { what: "mic_test".into(), to: json!(true) }]);
    p.click("Close");
    assert_eq!(p.wants(), vec![Want::Set { what: "mic_test".into(), to: json!(false) }]);
}

#[test]
fn a_member_agrees_to_the_raid_hour_and_takes_it_back() {
    let mut p = Player::in_game("raid");
    p.open(Screen::Raid);
    let agrees = |p: &Player| p.door.ask(&json!({"ask": "raid"}))["members"][0]["agrees"].clone();
    p.click("Agree");
    assert_eq!(agrees(&p), true);
    p.click("Take it back");
    assert_eq!(agrees(&p), false);
    p.door.0.game.raid.refused = "stage".into();
    p.open(Screen::Raid);
    assert!(p.menus.place_of("Agree").is_none(), "a team that may not sign up has no button");
    p.click("The last raid hour");
    p.click("Next raid hour");
    p.click("Close");
    assert!(!p.menus.is_open());
}

#[test]
fn walls_are_fed_from_the_bag() {
    let mut p = Player::in_game("raid");
    p.open(Screen::WallStore(301));
    let brick = |p: &Player| p.door.ask(&json!({"ask": "wall_store", "entity": 301}))["eats"][0].clone();
    assert_eq!((brick(&p)["inside"].clone(), brick(&p)["carried"].clone()), (json!(340), json!(100)));
    p.click("Put in");
    assert_eq!((brick(&p)["inside"].clone(), brick(&p)["carried"].clone()), (json!(440), json!(0)));
    p.click("Look inside");
    assert!(p.menus.place_of("Take all").is_some(), "the store opens as a chest");
}

#[test]
fn a_cellar_opens_as_a_chest() {
    let mut p = Player::in_game("raid");
    p.open(Screen::Chest(401));
    assert!(["Take all", "Store the same"].iter().all(|words| p.menus.place_of(words).is_some()));
    p.click("Close");
    assert!(!p.menus.is_open());
}

#[test]
fn without_a_server_nobody_can_be_invited() {
    let mut p = at_the_start(true);
    p.open(Screen::Settings);
    assert!(p.menus.place_of("Playing together").is_none());
}

/// Our own world with two friends who were in it.
#[derive(Default)]
struct Hosting(std::cell::RefCell<Vec<Value>>);

impl Door for Hosting {
    fn ask(&self, _: &Value) -> Value {
        json!({
            "online": true, "mine": true, "line": "the line", "friends": true, "far": true, "door": "shared",
            "people": [
                {"name": "Ada", "team": 0, "online": true, "me": true},
                {"name": "Bob", "team": 0, "online": true, "me": false},
                {"name": "A name of twenty-4 signs", "team": 1, "online": false, "me": false},
                {"name": "Cid", "team": 1, "online": false, "me": false, "out": true, "line": "the way back"},
            ],
        })
    }
    fn send(&mut self, wish: &Value) -> Value {
        self.0.borrow_mut().push(wish.clone());
        json!({"ok": true})
    }
}

#[test]
fn the_owner_lets_friends_in_and_sends_one_out() {
    for (size, text) in [([1280, 720], 115), ([1280, 720], 80), ([1024, 768], 115)] {
        let mut door = Hosting::default();
        let mut menus = Menus::new(&Player::new().door);
        menus.settings.insert("text".into(), json!(text));
        menus.open(Screen::Friends);
        let mut now = 0.0;
        let mut frame = |menus: &mut Menus, door: &mut Hosting, events| {
            now += 0.1;
            menus.frame(door, size, now, events).textures.clear();
        };
        (0..5).for_each(|_| frame(&mut menus, &mut door, vec![]));
        for word in ["Copy invitation", "Also from other houses", "Send out", "Really send out", "Friends may come in"]
        {
            let pos = menus.place_of(word).unwrap_or_else(|| panic!("{word} at {size:?}, {text}")).center();
            assert!(egui::Rect::from_min_size(Pos2::ZERO, menus.points()).contains(pos));
            frame(&mut menus, &mut door, vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let (button, modifiers) = (egui::PointerButton::Primary, egui::Modifiers::NONE);
                frame(&mut menus, &mut door, vec![Event::PointerButton { pos, button, pressed, modifiers }]);
            }
            (0..3).for_each(|_| frame(&mut menus, &mut door, vec![]));
        }
        assert!(menus.wants().contains(&Want::Copy("the way back".into())));
        let wishes = door.0.into_inner();
        assert_eq!(wishes.len(), 3, "{wishes:?}");
        assert_eq!(wishes[0], json!({"do": "let_friends_in", "far": false}));
        assert_eq!(wishes[1]["do"], "send_out");
        assert_ne!(wishes[1]["name"], "Ada");
        assert_eq!(wishes[2], json!({"do": "let_friends_in", "friends": false}));
    }
}

#[test]
fn a_plan_kept_on_the_screen_stays_during_play() {
    let mut p = Player::new();
    p.open(Screen::Planner);
    p.rest();
    p.click("Iron Bar");
    p.rest();
    p.click("Keep on screen");
    p.rest();
    assert!(p.menus.place_of("Take off the screen").is_some());
    p.menus.close();
    p.rest();
    let with = p.frame(vec![]);
    p.open(Screen::Planner);
    p.rest();
    p.click("Take off the screen");
    p.menus.close();
    p.rest();
    assert!(p.frame(vec![]) < with, "the list is gone from the screen");
}

#[test]
fn a_public_work_is_given_what_one_carries() {
    let mut p = Player::new();
    p.door.1.insert(
        "works",
        json!({"bag": [{"item": "plank", "amount": 30}], "works": [
            {"work": 0, "stage": 0, "stages": 3, "goods": [{"item": "plank", "need": 40, "have": 25, "pay": 1.2}]},
            {"work": 3, "stage": 2, "stages": 2, "goods": []},
        ]}),
    );
    p.open(Screen::Contract);
    p.click("Public works");
    assert!(p.menus.place_of("Plank: 25 of 40 · 1.2 coins each").is_some());
    assert!(p.menus.place_of("Give 15 Plank").is_some(), "only what still fits");
    p.click("Order");
    assert!(p.menus.place_of("Plank: 25 of 40").is_none());
}

#[test]
fn a_trade_contract_is_taken_and_handed_over() {
    let mut p = Player::new();
    p.door.0.game.contract = serde_json::from_value(json!({
        "item": "plank", "need": 37, "first": 19, "coins": 48, "ready": 25, "have": 30,
        "half_s": 500, "accept_s": 200, "at_market": true,
    }))
    .unwrap();
    p.open(Screen::Contract);
    p.click("Take the order");
    p.click("Hand over 19");
    let c = p.door.ask(&json!({"ask": "contract"}));
    assert_eq!((c["delivered"].as_f64(), c["have"].as_f64()), (Some(19.0), Some(11.0)));
    p.click("Close");
    assert!(!p.menus.is_open());
}

#[test]
fn a_trade_with_another_team_is_laid_out_and_agreed_to() {
    let mut p = Player::new();
    p.door.0.game.bag = serde_json::from_value(json!([{"item": "plank", "amount": 30}])).unwrap();
    p.door.0.game.deals = serde_json::from_value(json!([{
        "with": 2, "name": "Bo", "theirs": [{"item": "peg", "amount": 5}], "their_number": 7,
    }]))
    .unwrap();
    p.open(Screen::Deals);
    p.click("Adding 1 each time");
    assert!(p.menus.place_of("Adding 10 each time").is_some());
    p.click("Add Plank");
    p.click("Agree and swap");
    p.click("Call off");
    p.click("Close");
    assert!(!p.menus.is_open());
}

#[test]
fn full_screen_and_picture_quality_stand_on_the_graphics_page() {
    let mut p = Player::new();
    p.menus.settings.insert("quality".into(), json!(-1));
    p.menus.settings.insert("fullscreen".into(), json!(true));
    p.open(Screen::Settings);
    p.click("Graphics");
    p.click("Full screen");
    assert_eq!(p.wants(), vec![Want::Set { what: "fullscreen".into(), to: json!(false) }]);
    p.click("Quality: Low");
    assert_eq!(p.wants(), vec![Want::Set { what: "quality".into(), to: json!(0) }]);
}

#[test]
fn tabs_and_keys_turn_from_page_to_page() {
    let mut p = Player::new();
    let names = [("bag", "I"), ("map", "M")].map(|(a, k)| (a.to_owned(), k.to_owned())).into();
    p.menus.set(Default::default(), Keys { names, ..some_keys() });
    p.open(Screen::Bag);
    assert!(p.menus.place_of("Planner").is_none(), "no bar leads to other pages");
    p.open(Screen::Planner);
    p.rest();
    assert!(p.menus.place_of("Check a line").is_some());
    let close = p.menus.place_of("Close").unwrap();
    p.open(Screen::Health);
    p.rest();
    assert_eq!(p.menus.place_of("Close").unwrap(), close, "nothing jumps");
    p.click("Trades and meals");
    assert!(p.menus.place_of("Eat").is_some() || p.menus.place_of("Looks").is_some());
    assert!(p.menus.pressed("M"));
    p.rest();
    assert!(p.menus.place_of("Whole land").is_some());
    assert!(p.menus.pressed("M"), "its own key closes it");
    assert!(!p.menus.is_open());
    assert!(!p.menus.pressed("M"), "the hands open it");
}

#[test]
fn the_team_page_shows_who_is_here_and_lets_a_friend_in() {
    let mut p = Player::new();
    p.open(Screen::Team);
    p.click("Maker's mark 9");
    assert_eq!(p.door.ask(&json!({"ask": "team"}))["mark"], 9);
    assert!(p.menus.place_of("Copy an invitation").is_none(), "nobody can come in yet");
    let members = p.door.ask(&json!({"ask": "team"}))["members"].clone();
    assert_eq!(members[1]["trades"], json!(["Porter", "Rider"]), "by their names");
}

/// Somebody on the ground, with two bedrolls to choose from.
struct Down {
    lies: bool,
    chosen: Value,
}

impl Door for Down {
    fn ask(&self, q: &Value) -> Value {
        if q["ask"] != "fallen" || !self.lies {
            return Value::Null;
        }
        let bed = |entity: u64, m: f64| json!({"entity": entity, "m": m, "eighth": 2});
        json!({"lies_s": 8.0, "by": "stray", "chosen": self.chosen, "start": {"m": 210.0, "eighth": 0},
            "beds": [bed(7, 12.0), bed(9, 80.0)]})
    }
    fn send(&mut self, w: &Value) -> Value {
        assert_eq!(w["do"], "wake_at");
        self.chosen = w["entity"].clone();
        json!({})
    }
    fn fight(&mut self) -> Option<ff_menus::Fight> {
        Some(ff_menus::Fight { lies: self.lies, gets_up_in: 7.2, ..Default::default() })
    }
}

#[test]
fn who_is_struck_down_chooses_where_to_wake() {
    let mut door = Down { lies: false, chosen: json!(7) };
    let mut menus = Menus::new(&Player::new().door);
    let mut now = 0.0;
    let mut frames = |menus: &mut Menus, door: &mut Down, events: Vec<Event>| {
        for events in std::iter::once(events).chain((0..40).map(|_| vec![])) {
            now += 1.0 / 60.0;
            menus.frame(door, [1280, 720], now, events).textures.clear();
        }
    };
    menus.open(Screen::Bag);
    frames(&mut menus, &mut door, vec![]);
    door.lies = true;
    frames(&mut menus, &mut door, vec![]);
    assert!(menus.is_open());
    let mut click = |menus: &mut Menus, door: &mut Down, words: &str| {
        let at = menus.place_of(words).unwrap_or_else(|| panic!("no {words}")).center();
        for pressed in [true, false] {
            let button = Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            frames(menus, door, vec![Event::PointerMoved(at), button]);
        }
    };
    click(&mut menus, &mut door, "Where your team began");
    assert_eq!(door.chosen, Value::Null);
    click(&mut menus, &mut door, "Bedroll");
    assert_eq!(door.chosen, 7);
    door.lies = false;
    click(&mut menus, &mut door, "Bedroll");
    assert!(!menus.is_open(), "it goes when they stand again");
}

#[test]
fn the_graphics_page_turns_one_thing_at_a_time() {
    let mut p = Player::new();
    for (what, to) in [("fullscreen", json!(false)), ("window", json!("1600 x 900")), ("vsync", json!(true))] {
        p.menus.settings.insert(what.into(), to);
    }
    p.menus.settings.insert("windows".into(), json!(["1280 x 720", "1600 x 900", "1920 x 1080"]));
    for (what, to) in [("quality", -1), ("shadows", -1), ("drawn", 0), ("cap", 60)] {
        p.menus.settings.insert(what.into(), json!(to));
    }
    p.open(Screen::Settings);
    p.click("Graphics");
    assert!(p.menus.place_of("Plants").is_none(), "nobody passed it in");
    let mut set = |words: &str, what: &str, to: serde_json::Value| {
        p.click(words);
        assert_eq!(p.wants(), vec![Want::Set { what: what.into(), to }]);
    };
    set("Window size: 1920 x 1080", "window", json!("1920 x 1080"));
    set("Shadows: Low", "shadows", json!(0));
    set("Shadows: Middle", "shadows", json!(1));
    set("Render scale: on", "drawn", json!(30));
    set("Render scale: back", "drawn", json!(0));
    set("Frame limit: on", "cap", json!(75));
    set("VSync", "vsync", json!(false));
    set("Usual picture", "usual_picture", json!(true));
    p.click("Back");
    assert!(p.menus.place_of("Leave the game").is_some());
}

/// The page gives a broken limb no health before it is set.
#[test]
fn a_broken_arm_is_set_before_it_heals() {
    let p = Player::new();
    let arm = p.door.ask(&json!({"ask": "body"}))["parts"][3].clone();
    let helps: Vec<&str> = arm["treatments"].as_array().unwrap().iter().filter_map(|t| t["item"].as_str()).collect();
    assert_eq!(helps, ["tourniquet", "splint"], "and no salve");
}

/// Goods of others bear a mark: where they lie, and on the board of the market once they are sold.
#[test]
fn stolen_goods_are_known_by_their_mark() {
    let mut p = Player::new();
    let own = json!({"item": "peg", "n": 12, "crest": 3, "own": true, "people": ["Ada", "Bob"], "worn": false});
    let other = json!({"item": "peg", "n": 5, "crest": 7, "own": false, "people": ["Eve"], "worn": false});
    let nobody = json!({"item": "plank", "n": 1, "crest": 9, "own": false, "people": [], "worn": false});
    let stacks = json!([{"item": "peg", "amount": 40}, {"item": "plank", "amount": 60}]);
    let chest = json!({"machine": "chest", "slots": 20, "stacks": stacks, "signs": [own, other, nobody]});
    p.door.1.insert("chest", chest);
    p.open(Screen::Chest(1));
    for words in [
        "bag.inside Oak Peg, 12 × Oak Peg with your mark, 5 × Oak Peg with the mark of Eve",
        "bag.inside Plank, 1 × Plank with the mark of another team",
    ] {
        assert!(p.menus.place_of(words).is_some(), "{words}");
    }
    assert!(p.menus.place_of("bag.bag Oak Peg,").is_none(), "none in the own bag");

    p.menus.close();
    let sold = json!({"item": "peg", "n": 12, "crest": 3, "own": true, "people": ["Ada"], "by": "Eve", "ago_s": 130});
    let market = json!({"coins": 40, "sell": [], "buy": [], "signs": [sold]});
    p.door.1.insert("machine", json!({"entity": 2, "machine": "market_hall", "state": "working", "market": market}));
    p.open(Screen::Machine(2));
    assert!(p.menus.place_of("12 × Oak Peg with your mark, sold by Eve, 2 min ago").is_some());
}

/// Whoever has a clockwork spider sets it down out of the bag, which closes, and then sees how long its spring lasts.
#[test]
fn a_clockwork_spider_is_set_down_from_the_bag() {
    let mut p = Player::new();
    p.open(Screen::Bag);
    assert!(p.menus.place_of("Set a clockwork spider down").is_none(), "nobody has one");
    p.menus.close();
    p.rest();
    let plain = p.frame(vec![]);

    p.door.1.insert("spider", json!({"steered": false, "waits": false}));
    p.open(Screen::Bag);
    p.click("Set a clockwork spider down");
    assert!(p.menus.place_of("Sort").is_none(), "the bag is shut");
    p.door.1.insert("spider", json!({"steered": false, "waits": true}));
    p.open(Screen::Bag);
    p.click("Steer your clockwork spider on");

    let steered = json!({"steered": true, "waits": false, "left_s": 200.0, "lasts_s": 240.0, "range_m": 250.0,
        "dx": 30.0, "dz": -40.0});
    p.door.1.insert("spider", steered);
    p.now += 2.0;
    p.rest();
    assert!(p.frame(vec![]) > plain, "the strip over the hands");
}

/// Food is eaten from the bag, and with its key, which takes a drink next while the meal still works.
#[test]
fn food_is_eaten_from_the_bag_and_by_its_key() {
    let mut p = Player::new();
    for (item, amount) in [("small_beer", 1), ("barley_bread", 2)] {
        p.door.0.game.bag.insert(0, ff_screens::Stack { item: item.into(), amount });
    }
    let have = |p: &Player, item: &str| p.door.0.game.carries(item);
    p.open(Screen::Bag);
    p.click("Eat");
    assert_eq!((have(&p, "barley_bread"), have(&p, "small_beer")), (1, 1));
    p.menus.close();
    p.menus.eat(&mut p.door);
    assert_eq!((have(&p, "barley_bread"), have(&p, "small_beer")), (1, 0), "the meal runs, so the drink is next");
    p.menus.eat(&mut p.door);
    p.menus.eat(&mut p.door);
    assert_eq!(have(&p, "barley_bread"), 0, "both run: the meal is renewed, and then there is nothing");
}

/// Where players have two sizes, a tall one builds nothing and is shown what helps; the bite is eaten from the bag or by
/// its number, never by the eating key, and the way back costs nothing.
#[test]
fn a_bite_makes_small_and_only_the_small_build() {
    let mut p = Player::new();
    p.door.0.game.bag.insert(0, ff_screens::Stack { item: "millcap_bite".into(), amount: 2 });
    let have = |p: &Player| p.door.0.game.carries("millcap_bite");
    p.open(Screen::Build);
    assert!(p.menus.place_of("Only small hands build").is_none(), "nothing is said where all have one size");
    p.door.0.game.two_sizes = true;
    p.menus.close();
    p.open(Screen::Build);
    p.click("Dig");
    p.wants();
    p.click("Farmstead");
    assert_eq!(p.wants(), vec![], "too tall");
    assert!(p.menus.is_open());
    p.menus.close();
    for _ in 0..3 {
        p.menus.eat(&mut p.door);
    }
    assert_eq!((have(&p), p.door.0.game.small), (2, false));
    p.open(Screen::Bag);
    // By its id, until the content names it.
    let named = ["bag.carry Millcap Bite", "bag.carry millcap bite"];
    p.click(named.iter().find(|n| p.menus.place_of(n).is_some()).unwrap());
    p.click("Eat");
    assert_eq!((have(&p), p.door.0.game.small), (1, true));
    p.menus.close();
    p.open(Screen::Build);
    p.click("Farmstead");
    assert_eq!(p.wants().len(), 1, "small hands build");
    p.menus.close();
    p.menus.grow(&mut p.door);
    assert!(!p.door.0.game.small);
    p.menus.play.slots = vec![("item".to_owned(), "millcap_bite".to_owned())];
    p.rest();
    p.menus.use_slot(0, &mut p.door);
    assert_eq!((have(&p), p.door.0.game.small), (0, true));
}

/// The list that a controller's View button opens: a page, an action of the engine and eating.
#[test]
fn the_list_for_a_controller_leads_everywhere() {
    let mut p = Player::new();
    p.door.0.game.bag.insert(0, ff_screens::Stack { item: "barley_bread".into(), amount: 1 });
    p.open(Screen::Pages);
    p.click("Factory planner");
    assert!(p.menus.place_of("Factory planner").is_none() && p.menus.is_open());
    p.open(Screen::Pages);
    p.click("Whistle: horse or hound");
    assert_eq!(p.wants(), vec![Want::Act("call_horse")]);
    assert!(!p.menus.is_open());
    p.open(Screen::Pages);
    p.click("Eat or drink");
    assert!(!p.menus.is_open());
    assert_eq!(p.door.0.game.carries("barley_bread"), 0);
}

/// Sorting is asked of the game, so the order is still there when the bag is opened again.
#[test]
fn gear_in_the_bag_is_compared_and_two_presses_put_it_on() {
    let mut p = Player::new();
    p.door.0.game.bag.truncate(4);
    for item in ["fine_shield", "plate_helm"] {
        let one = serde_json::from_value(json!({"item": item, "amount": 1})).unwrap();
        p.door.0.game.bag.push(one);
    }
    p.open(Screen::Bag);
    let worn = |p: &Player| p.door.ask(&json!({"ask": "gear"}))["gear"].clone();
    let before = worn(&p);
    let helm = "bag.carry Plate Helm";
    p.click(helm);
    p.now += 1.0;
    assert_eq!(worn(&p), before, "one press only looks at it");
    assert!(p.menus.place_of("Stops cuts +").is_some(), "nothing is on the head yet");
    let at = p.menus.place_of(helm).unwrap().center();
    p.now += 1.0;
    for pressed in [true, false, true, false] {
        p.mouse(at, pressed);
    }
    p.rest();
    assert_eq!(worn(&p)[1], 3);
    // The same by the word beside it.
    p.now += 1.0;
    p.click("bag.carry Fine Shield");
    p.click("Hold it");
    assert_eq!(worn(&p)[0].as_u64().unwrap() & 0x7f, 6);
}

#[test]
fn the_bag_and_a_chest_are_searched() {
    let mut p = Player::new();
    p.open(Screen::Bag);
    p.click("Food");
    assert!(p.menus.place_of("bag.carry Plank").is_none());
    assert!(p.menus.place_of("bag.carry Linen Bandage").is_some());
    p.click("All");
    assert!(p.menus.place_of("bag.carry Plank").is_some());
    p.open(Screen::Chest(126));
    let plank = p.carries("plank");
    p.click("Search");
    p.frame(vec![Event::Text("rope".into())]);
    p.rest();
    assert!(p.menus.place_of("bag.inside Plank").is_none() && p.menus.place_of("bag.bag Plank").is_none());
    p.click("Take all");
    assert_eq!(p.carries("plank"), plank, "only what was found is taken");
    assert_eq!(p.carries("rope"), 63.0);
}

#[test]
fn a_sorted_bag_and_chest_stay_sorted() {
    let mut p = Player::new();
    let names = |stacks: &Value| -> Vec<String> {
        stacks["stacks"].as_array().unwrap().iter().map(|s| s["item"].to_string()).collect()
    };
    let bag = |p: &Player| names(&p.door.ask(&json!({"ask": "bag"})));
    let before = bag(&p);
    p.open(Screen::Bag);
    p.click("Sort");
    let after = bag(&p);
    assert_ne!(before, after);
    assert_eq!(after.len(), before.len());
    p.menus.close();
    p.open(Screen::Bag);
    assert_eq!(bag(&p), after);
    let chest = |p: &Player| names(&p.door.ask(&json!({"ask": "chest", "entity": 126})));
    let before = chest(&p);
    p.open(Screen::Chest(126));
    p.click("Sort");
    let (mut now, mut all) = (chest(&p), before.clone());
    assert_ne!(before, now);
    all.sort();
    now.sort();
    assert_eq!(all, now);
}

#[test]
fn subtitles_show_only_for_who_asked_and_only_what_has_words() {
    let mut p = Player::new();
    p.rest();
    let shown = |p: &mut Player, what: &str, on: u8| {
        p.menus.settings.insert("subtitles".into(), json!(f64::from(on)));
        p.menus.hear(&json!({ "what": what }));
        p.open(Screen::Pages);
        p.menus.close();
        p.frame(vec![])
    };
    let quiet = shown(&mut p, "caption_wolf_growl", 0);
    assert_eq!(shown(&mut p, "caption_step_grass", 1), quiet);
    assert!(shown(&mut p, "caption_wolf_growl", 1) > quiet);
}

#[test]
fn the_list_of_a_thing_takes_the_keyboard_and_closes_by_itself() {
    let mut p = Player::new();
    p.open(Screen::Bag);
    let key = |p: &mut Player, key: Key| {
        for pressed in [true, false] {
            let modifiers = Default::default();
            p.frame(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
        }
        p.rest();
    };
    // A press only looks at it; the right button has the list.
    p.click("bag.carry Plank");
    assert!(p.menus.place_of("Show what it makes").is_none());
    p.right_click("bag.carry Plank");
    assert!(p.menus.place_of("Show what it makes").is_some());
    // Escape closes the list only.
    key(&mut p, Key::Escape);
    assert!(p.menus.place_of("Show what it makes").is_none() && p.menus.is_open());
    // The first entry has the keyboard: it makes something from the thing.
    p.right_click("bag.carry Plank");
    key(&mut p, Key::Enter);
    assert!(p.menus.place_of("Materials").is_some(), "at the recipe");
    // A press beside the list closes it.
    p.click("Bag");
    p.right_click("bag.carry Plank");
    p.mouse(pos2(640.0, 60.0), true);
    p.mouse(pos2(640.0, 60.0), false);
    p.rest();
    assert!(p.menus.place_of("Show what it makes").is_none());
}

/// What the start screen and the settings show: players name it when something is wrong.
#[test]
fn the_version_has_words() {
    let p = Player::new();
    let words = ff_menus::words::Words::new(p.door.ask(&json!({"ask": "catalogue"})));
    assert!(words.with("kit.version", &[("n", "1.2.3")]).ends_with("1.2.3"));
}

#[test]
fn leaving_waits_for_a_yes() {
    let mut p = Player::new();
    p.open(Screen::Settings);
    // Escape and the button say no, and the settings are still there.
    p.click("Leave the game");
    assert!(p.menus.place_of("Stay here").is_some());
    p.frame(vec![escape()]);
    p.rest();
    assert!(p.menus.place_of("Stay here").is_none());
    p.click("Leave the game");
    p.click("Stay here");
    assert_eq!(p.wants(), vec![]);
    // What lies under the question takes nothing.
    p.click("Leave the game");
    p.click("Credits");
    assert!(p.menus.place_of("Back").is_none());
    p.click("Yes, leave");
    assert_eq!(p.wants(), vec![Want::Leave]);
}

#[test]
fn a_controller_turns_tabs_and_closes_pages() {
    let mut p = Player::new();
    p.open(Screen::Health);
    p.menus.wants();
    for (button, page) in [("Gamepad_RightShoulder", "Screen.Gear"), ("Gamepad_LeftShoulder", "Screen.Health")] {
        assert!(p.menus.pressed(button));
        assert!(p.menus.wants().contains(&Want::Sound(page)), "{button}");
        p.rest();
    }
    assert!(p.menus.pressed("Gamepad_Special_Right"));
    assert!(!p.menus.is_open());
    // During play nothing of it is for the menus.
    assert!(!p.menus.pressed("Gamepad_RightShoulder"));
}

#[test]
fn a_controller_writes_with_letters_to_point_at() {
    let mut p = at_the_start(false);
    p.menus.set_pad(true);
    p.click("Start a world");
    assert!(p.menus.place_of("Capitals").is_none());
    p.click("Such as Copper Valley");
    assert!(p.menus.place_of("Capitals").is_some(), "a press on a field brings them up");
    for letter in ["Capitals", "M", "I", "L", "X", "Delete", "Space"] {
        p.click(letter);
    }
    // Another field takes them along.
    p.click("How friends see you");
    p.click("A");
    // Back puts only the letters away.
    p.frame(vec![escape()]);
    p.rest();
    assert!(p.menus.place_of("Capitals").is_none());
    assert!(p.menus.place_of("Begin").is_some(), "the page is still there");
    p.click("Begin");
    assert_eq!(p.door.0.start.book.worlds.first().map(|w| w.name.clone()).as_deref(), Some("MIL"));
}

#[test]
fn no_key_moves_onto_the_controller() {
    let mut p = Player::new();
    p.menus.set(Default::default(), some_keys());
    p.open(Screen::Settings);
    assert!(p.menus.change_key("jump"));
    assert!(p.menus.pressed("Gamepad_FaceButton_Left"));
    p.rest();
    assert_eq!(p.wants(), vec![]);
}

#[test]
fn controller_buttons_can_be_changed_and_prompts_follow() {
    let mut p = Player::new();
    p.menus.set(Default::default(), some_keys());
    p.open(Screen::Settings);
    p.menus.set_pad(true);
    p.rest();
    let buttons = |all: &[(&str, &str)]| {
        vec![Want::PadButtons(all.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect())]
    };
    // The button of another action: the two change places.
    p.click("Jump");
    assert!(p.menus.pressed("Gamepad_FaceButton_Left"));
    p.rest();
    let swapped = [("jump", "Gamepad_FaceButton_Left"), ("interact", "Gamepad_FaceButton_Bottom")];
    assert_eq!(p.wants(), buttons(&swapped));
    assert_eq!((p.menus.play.keys["jump"].as_str(), p.menus.play.keys["interact"].as_str()), ("X", "A"));
    // With B first it is the button held with B.
    p.click("Jump");
    assert!(p.menus.pressed("Gamepad_FaceButton_Right"));
    assert!(p.menus.pressed("Gamepad_FaceButton_Top"));
    p.rest();
    assert_eq!(p.wants(), buttons(&[("jump", "Hold+Gamepad_FaceButton_Top")]));
    assert_eq!(p.menus.play.keys["jump"], "B+Y");
    // B twice keeps the old one, and left of the pad alone stays with the things in hand.
    p.click("Jump");
    assert!(p.menus.pressed("Gamepad_FaceButton_Right"));
    assert!(p.menus.pressed("Gamepad_FaceButton_Right"));
    assert!(!p.menus.pressed("Gamepad_FaceButton_Bottom"));
    p.click("Jump");
    assert!(p.menus.pressed("Gamepad_DPad_Left"));
    p.rest();
    assert_eq!(p.wants(), vec![]);
    // Keyboard and mouse again: nothing waits, and the keys are written.
    p.menus.set_pad(false);
    assert_eq!(p.menus.play.keys["jump"], "Space Bar");
}

#[test]
fn closing_the_window_asks_once() {
    let mut p = Player::new();
    assert!(p.menus.ask_leave(&p.door));
    p.rest();
    assert!(p.menus.place_of("Yes, leave").is_some());
    // A second time closes.
    assert!(!p.menus.ask_leave(&p.door));
    p.click("Yes, leave");
    assert_eq!(p.wants(), vec![Want::Leave]);
}

#[test]
fn one_screen_has_everything_that_is_made_by_hand() {
    let mut p = Player::new();
    // From the bag, and from a bench.
    p.open(Screen::Bag);
    p.click("Craft");
    assert!(p.menus.place_of("Materials").is_some());
    p.open(Screen::Machine(127));
    p.click("All recipes");
    assert!(p.menus.place_of("Materials").is_some());
    // What was searched for stays alone in the list, and a kind narrows it.
    let at = p.menus.place_of("Weapons and armour").expect("the way to what is forged");
    assert!(at.width() > 0.0);
    assert!(p.menus.place_of("Oak Peg").is_some());
    p.click("Search");
    p.frame(vec![Event::Text("charc".into())]);
    p.rest();
    assert!(p.menus.place_of("Charcoal").is_some());
    assert!(p.menus.place_of("Oak Peg").is_none(), "the search hides the rest");
    p.click("Weapons and armour");
    assert!(p.menus.place_of("Longsword").is_some());
}

#[test]
fn a_bench_recipe_is_made_only_where_its_bench_is_near() {
    for near in [false, true] {
        let mut p = Player::new();
        let mut bag = p.door.ask(&json!({"ask": "bag"}));
        let all = bag["by_hand"].as_array_mut().unwrap();
        all.retain(|r| r["recipe"] == "nail");
        all[0]["near"] = json!(near);
        (all[0]["room"], all[0]["times"]) = (json!(true), json!(3)); // whatever else the bag of the sample holds
        p.door.1.insert("bag", bag);
        p.open(Screen::Craft);
        assert_eq!(p.menus.place_of("Craft ").is_some(), near);
    }
}

#[test]
fn what_is_under_work_shows_with_the_menus_closed_and_the_queue_has_an_end() {
    let mut p = Player::new();
    let empty = {
        p.rest();
        p.frame(vec![])
    };
    p.door.0.game.bag.push(serde_json::from_value(json!({"item": "plank", "amount": 900})).unwrap());
    p.open(Screen::Machine(127));
    p.click("Oak Peg");
    // The most is a hundred pieces, which no further press on the same thing fits into.
    for _ in 0..10 {
        // what was made would fill the bag
        p.door.0.game.bag.retain(|s| s.item != "peg");
        p.rest();
        p.click("Most");
        p.click("Craft 100");
    }
    assert!(p.menus.place_of("Craft ").is_none(), "a full queue takes nothing more");
    p.menus.close();
    p.rest();
    assert!(p.frame(vec![]) > empty, "the work is shown during play");
}

#[test]
fn food_and_water_stand_beside_the_life_only_when_told() {
    let painted = |body: Value| {
        let mut p = Player::new();
        p.door.1.insert("body", body);
        p.rest();
        p.frame(vec![])
    };
    let mut body = Player::new().door.ask(&json!({"ask": "body"}));
    let without = painted(body.clone());
    assert!(without > 0, "the line of life is always there");
    (body["food"], body["water"]) = (json!(60), json!(10));
    assert!(painted(body) > without);
}

/// A tool, a weapon and a building are dragged onto numbers, changed about and taken off again.
#[test]
fn things_are_dragged_onto_the_numbers() {
    let mut p = Player::new();
    p.menus.play.slots = vec![Default::default(); 10];
    p.door.0.game.bag.push(serde_json::from_value(json!({"item": "stone_axe", "amount": 1})).unwrap());
    let put = |slot, kind: &str, id: &str| Want::Slot { slot, kind: kind.into(), id: id.into() };
    p.open(Screen::Bag);
    // It lies in the last row, so the tools are picked out first.
    p.click("Tools");
    p.drag("bag.carry Stone Axe", p.slot(3));
    assert_eq!(p.wants(), vec![put(2, "item", "stone_axe")]);
    assert_eq!(p.menus.play.slots[2].1, "stone_axe");
    p.click("All");
    // What one can't hold stays in the bag.
    p.drag("bag.carry Plank", p.slot(4));
    assert_eq!(p.wants(), vec![]);
    p.open(Screen::Build);
    p.wants();
    // Nor does a cart go on a number, which the engine couldn't keep.
    p.click("Search");
    p.frame(vec![Event::Text("horse cart".into())]);
    p.rest();
    p.put("Horse Cart", 4);
    assert_eq!((p.wants(), p.menus.play.slots[3].1.as_str()), (vec![], ""));
    p.click("Dig");
    p.put("Farmstead", 1);
    assert_eq!(p.wants(), vec![put(0, "machine", "farmstead")]);
    assert!(p.menus.is_open(), "dragged, not built");
    // Pointed at, a number key puts it there.
    let lodge = p.menus.place_of("Forester's Lodge").unwrap().center();
    p.frame(vec![Event::PointerMoved(lodge)]);
    p.key(Key::Num5);
    assert_eq!(p.wants(), vec![put(4, "machine", "foresters_lodge")]);
    p.open(Screen::Bag);
    p.wants();
    p.drag("quick 1", p.slot(3));
    assert_eq!(p.wants(), vec![put(0, "item", "stone_axe"), put(2, "machine", "farmstead")]);
    p.right_click("quick 5");
    p.drag("quick 3", pos2(60.0, 300.0));
    assert_eq!(p.wants(), vec![put(4, "", ""), put(2, "", "")]);
}

#[test]
fn a_number_takes_the_tool_and_the_weapon() {
    let mut p = Player::new();
    p.door.0.game.bag.push(serde_json::from_value(json!({"item": "stone_axe", "amount": 1})).unwrap());
    let thing = |id: &str| ("item".to_owned(), id.to_owned());
    p.menus.play.slots = vec![thing("stone_axe"), thing("fine_axe"), Default::default()];
    p.rest();
    p.menus.use_slot(0, &mut p.door);
    assert_eq!(p.door.ask(&json!({"ask": "bag"}))["tool"], "stone_axe");
    for slot in [1, 2, 9] {
        p.menus.use_slot(slot, &mut p.door);
    }
    // While a window is open the numbers are for putting things there.
    p.open(Screen::Bag);
    p.menus.use_slot(0, &mut p.door);
}

/// One press makes one, however long it lasts, and a number asked for once doesn't stay.
#[test]
fn one_press_makes_one() {
    let mut p = Player::new();
    p.open(Screen::Craft);
    p.click("Rope Pulley");
    let (had, made) = (p.carries("rope"), p.carries("pulley"));
    let done = json!({"what": "crafted", "item": "pulley", "n": 1});
    let at = p.menus.place_of("Craft 1").unwrap().center();
    p.mouse(at, true);
    p.mouse(at, false);
    assert_eq!(p.carries("rope"), had - 2.0);
    p.menus.hear(&done);
    // The key, held down: the keyboard sends it again and again.
    let key = |pressed, repeat| Event::Key {
        key: Key::E,
        physical_key: None,
        pressed,
        repeat,
        modifiers: Default::default(),
    };
    for _ in 0..60 {
        p.frame(vec![]);
    }
    p.frame(vec![key(true, false)]);
    for _ in 0..90 {
        p.frame(vec![key(true, true)]);
        p.menus.hear(&done);
    }
    p.frame(vec![key(false, false)]);
    assert_eq!(
        (p.carries("rope"), p.carries("pulley")),
        (had - 2.0, made + 2.0),
        "held, and made once; the second was owed"
    );
    p.rest();
    p.click("+");
    p.click("Craft 2");
    assert_eq!((p.carries("rope"), p.carries("pulley")), (had - 4.0, made + 4.0));
    assert!(p.menus.place_of("Craft 1").is_some(), "the next is one again");
}

/// A thing that is missing tells where it comes from, and what is kept in sight shows during play.
#[test]
fn a_missing_thing_tells_where_it_comes_from() {
    let mut p = Player::new();
    p.open(Screen::Craft);
    p.click("Rope Pulley");
    p.click("takes Laid Rope");
    p.click("By hand");
    assert!(p.menus.place_of("takes Linen Thread").is_some(), "it leads to the way to make it");
    p.click("Keep in sight");
    p.menus.close();
    p.rest();
    let with = p.frame(vec![]);
    p.open(Screen::Craft);
    p.click("No longer in sight");
    p.menus.close();
    p.rest();
    assert!(p.frame(vec![]) < with);
}

/// Several ways to one thing are one picture, and the way is chosen beside it.
#[test]
fn several_ways_to_a_thing_are_one_picture() {
    let mut p = Player::new();
    let mut bag = p.door.ask(&json!({"ask": "bag"}));
    let all = bag["by_hand"].as_array_mut().unwrap();
    all.retain(|r| r["recipe"] == "peg");
    all[0]["bench"] = Value::Null;
    let mut way = all[0].clone();
    way["recipe"] = json!("stick_peg");
    way["inputs"][0]["item"] = json!("stick");
    way["times"] = json!(0.0);
    all.push(way);
    p.door.1.insert("bag", bag);
    p.open(Screen::Craft);
    assert!(p.menus.place_of("Craft 1").is_some());
    p.click("With Stick");
    assert!(p.menus.place_of("takes Stick").is_some() && p.menus.place_of("Craft ").is_none());
}

/// The three windows of the bag lie over the game: at the sides nothing is painted over it.
#[test]
fn the_windows_leave_the_game_in_sight() {
    for screen in [Screen::Bag, Screen::Craft, Screen::Build] {
        let mut p = Player::new();
        p.open(screen);
        let out = p.menus.frame(&mut p.door, p.size, 9.0, vec![]);
        for part in &out.shapes {
            let egui::epaint::Primitive::Mesh(mesh) = &part.primitive else { continue };
            let wide = |f: fn(f32, f32) -> f32, from| mesh.vertices.iter().map(|v| v.pos.x).fold(from, f);
            let whole = wide(f32::min, f32::MAX) <= 1.0 && wide(f32::max, 0.0) >= 1279.0;
            let top = mesh.vertices.iter().map(|v| v.pos.y).fold(f32::MAX, f32::min);
            let clearest = mesh.vertices.iter().filter(|v| v.pos.y <= 1.0).map(|v| v.color.a()).min();
            assert!(!(whole && top <= 1.0 && clearest > Some(60)), "a page over everything");
        }
    }
}

/// A game whose wishes are only written down.
struct Written(Player, Vec<Value>);

impl Door for Written {
    fn ask(&self, question: &Value) -> Value {
        self.0.door.ask(question)
    }
    fn send(&mut self, wish: &Value) -> Value {
        self.1.push(wish.clone());
        json!({"ok": true})
    }
}

impl Written {
    fn press(&mut self, words: &str, button: PointerButton) {
        let pos = self.0.menus.place_of(words).unwrap_or_else(|| panic!("nothing says {words}")).center();
        let mut events = vec![vec![Event::PointerMoved(pos)]];
        for pressed in [true, false] {
            events.push(vec![Event::PointerButton { pos, button, pressed, modifiers: Default::default() }]);
        }
        events.extend(std::iter::repeat_n(vec![], 6));
        for events in events {
            self.rest_one(events);
        }
    }

    fn rest_one(&mut self, events: Vec<Event>) {
        self.0.now += 1.0 / 60.0;
        let (mut menus, size, now) =
            (std::mem::replace(&mut self.0.menus, Menus::new(&self.0.door)), self.0.size, self.0.now);
        menus.frame(self, size, now, events).textures.clear();
        self.0.menus = menus;
    }
}

#[test]
fn own_pieces_go_to_the_further_places_and_a_second_weapon_waits() {
    let mut p = Player::new();
    let mut gear = p.door.ask(&json!({"ask": "gear"}));
    let pieces = json!([{"tag": 7, "parts": 0, "left": 20}]);
    gear["further"] = json!([{"sets": 8, "choice": 3, "item": "plate_sabatons", "bag": 0, "own": 1, "left": 20,
        "mark": 0, "tag": 7, "parts": 0, "on": false, "pieces": pieces}]);
    gear["second"] = json!({"on": 0, "own": [{"tag": 9, "weapon": 2, "parts": 0, "left": 10, "full": 30}]});
    p.door.1.insert("gear", gear);
    p.open(Screen::Gear);
    let mut p = Written(p, vec![]);
    for _ in 0..6 {
        p.rest_one(vec![]);
    }
    p.press("Feet", PointerButton::Primary);
    p.press("Plate", PointerButton::Primary);
    p.press("Wear it", PointerButton::Primary);
    assert_eq!(p.1, [json!({"do": "parts_wear", "piece": 7, "on": true})]);
    p.press("Second weapon", PointerButton::Primary);
    assert!(p.0.menus.place_of("Change weapons").is_none(), "nothing waits yet");
    p.press("Steel Mace", PointerButton::Primary);
    assert_eq!(p.1[1], json!({"do": "parts_second", "piece": 9, "on": true}));
}

#[test]
fn a_thing_in_the_bag_is_marked_and_locked() {
    let mut p = Player::new();
    let mut bag = p.door.ask(&json!({"ask": "bag"}));
    let item = bag["stacks"][0]["item"].as_str().unwrap().to_owned();
    bag["marks"] = json!({ item.clone(): "locked" });
    p.door.1.insert("bag", bag);
    p.open(Screen::Bag);
    let name = p.door.ask(&json!({"ask": "catalogue"}))["texts"][format!("item.{item}.name")].clone();
    let words = format!("bag.carry {}, locked", name.as_str().unwrap());
    let mut p = Written(p, vec![]);
    for _ in 0..6 {
        p.rest_one(vec![]);
    }
    p.press(&words, PointerButton::Secondary);
    assert!(p.0.menus.place_of("Drop one").is_none(), "a locked thing stays");
    p.press("Mark as favourite", PointerButton::Primary);
    assert_eq!(p.1, [json!({"do": "keep", "item": item, "mark": "favourite"})]);
}
