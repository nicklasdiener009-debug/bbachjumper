//! The factory that builds itself for a film, and the film's way past it.

use ff_api::{Axis, PlayerCommand};
use ff_client_core::{content, key, Client, Fingers};
use serde_json::{json, Value};
use std::sync::Arc;

fn soft(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// The player of `make.py act`, as FFAct.cpp reads the file.
struct Film {
    client: Client,
    deeds: Vec<Value>,
    now: f64,
    yaw: f64,
    pitch: f64,
}

impl Film {
    fn picture(&mut self) {
        let (from, to) = (self.now, self.now + 1.0 / 30.0);
        let (mut right, mut forward, mut sprint) = (0.0, 0.0, false);
        let (mut jump, mut crouch) = (false, false);
        for deed in &self.deeds {
            let get = |f: &str| deed[f].as_f64().unwrap_or(0.0);
            let (at, long) = (get("at"), get("for"));
            if to <= at || from >= at + long {
                continue;
            }
            right += get("right");
            forward += get("forward");
            sprint |= deed["sprint"] == true;
            jump |= deed["jump"] == true;
            crouch |= deed["crouch"] == true;
            let part = soft((to - at) / long) - soft((from - at) / long);
            self.yaw += get("turn") * part;
            self.pitch += get("up") * part;
        }
        let axis = |x: f64| Axis::new((x.clamp(-1.0, 1.0) * 127.0).round() as i8);
        let turn = (self.yaw.rem_euclid(360.0) / 360.0 * 65536.0) as u16;
        let (right, forward) = (axis(right), axis(forward));
        self.client.send(match crouch {
            true => PlayerCommand::Creep { right, forward, turn },
            false => PlayerCommand::Move { right, forward, turn, jump, sprint },
        });
        self.client.update(33_333);
        self.now = to;
    }

    /// Metres away, and degrees beside and above the middle of the picture.
    fn sees(&self, at: [f64; 3]) -> [f64; 3] {
        let feet = self.client.me().feet.map(|mm| mm / 1000.0);
        let [x, y, z] = [at[0] - feet[0], at[1] - feet[1] - 1.66, at[2] - feet[2]];
        let flat = x.hypot(z);
        let beside = (x.atan2(z).to_degrees() - self.yaw + 180.0).rem_euclid(360.0) - 180.0;
        [flat.hypot(y), beside, y.atan2(flat).to_degrees() - self.pitch]
    }
}

const FILM: &str = include_str!("../../../unreal/Data/factory.json");

fn game() -> Client {
    Client::offline(Arc::new(content().unwrap()))
}

/// Everything in the file can be built, the hearth works all the time, and the way leads past it:
/// ore going in, bars coming out, and the wall at the end are close and in the picture.
#[test]
fn the_film_shows_ore_going_in_and_bars_coming_out() {
    let mut client = game();
    let start = client.me().feet.map(|mm| mm / 1000.0);
    ff_game::prepare(&mut client, FILM).unwrap();
    let file: Value = serde_json::from_str(FILM).unwrap();
    let deeds = file["do"].as_array().unwrap().clone();
    let mut film = Film { client, deeds, now: 0.0, yaw: 0.0, pitch: 0.0 };
    let (mut ore, mut bars) = (0, 0);
    while film.now < file["seconds"].as_f64().unwrap() {
        film.picture();
        let c = film.client.content();
        let (iron_ore, iron_bar) = (c.find_item("iron_ore").unwrap(), c.find_item("iron_bar").unwrap());
        let near = film.client.near(film.client.me().feet, 60_000.0);
        let hearth = near.machines.iter().find(|m| m.recipe >= 0).unwrap();
        assert_eq!(hearth.state, ff_client_core::MachineState::Runs as u32, "at {}", film.now);
        let lies = |item: u16| near.goods.iter().any(|g| g.item == i32::from(item));
        // Within 5 m, and well inside of a picture 94 degrees wide and 62 high.
        let shown = |east: f64, north: f64, far: f64| {
            let [away, beside, above] = film.sees([start[0] + east, start[1] + 1.1, start[2] + north]);
            away < far && beside.abs() < 35.0 && above.abs() < 20.0
        };
        ore += u32::from(shown(4.0, 4.0, 5.0) && shown(4.0, 5.5, 5.5) && lies(iron_ore.0));
        bars += u32::from(shown(4.0, 12.5, 5.0) && shown(4.0, 11.0, 5.0) && lies(iron_bar.0));
        // Never only grass, and no chest in front of it.
        let feet = film.client.me().feet.map(|mm| mm / 1000.0);
        let eye = [feet[0] - start[0], feet[2] - start[2]];
        // The hearth's mouth, its side and its back, and the belt with the bars.
        let side = [[4.0, 4.0], [4.0, 5.5], [1.0, 5.5], [1.0, 8.0], [1.0, 10.5], [4.0, 10.5], [4.0, 12.5]];
        let seen = side.iter().any(|&[east, north]| {
            let hidden = [-1.0, 16.0].iter().any(|&chest| {
                (0..100).any(|n| {
                    let at = |i: usize| eye[i] + ([east, north][i] - eye[i]) * f64::from(n) / 100.0;
                    (at(0) - 4.0).abs() < 1.5 && (at(1) - chest).abs() < 1.5
                })
            });
            shown(east, north, 14.0) && !hidden
        });
        assert!(seen || film.now < 1.0, "nothing to see at {}", film.now);
        if film.now > 25.0 {
            assert!(shown(10.0, 20.0, 18.0) && shown(4.0, 10.5, 15.0), "at {}", film.now);
        }
    }
    assert!(ore > 4 * 30 && bars > 4 * 30, "{ore} {bars}");
}

#[test]
fn it_says_what_is_wrong() {
    let why = |steps: Value| {
        ff_game::prepare(&mut game(), &json!({"yard": {"steps": steps}}).to_string()).expect_err("it is wrong")
    };
    let chest = json!({"build": "chest", "as": "a", "north": 5});
    assert!(ff_game::prepare(&mut game(), "{").is_err() && ff_game::prepare(&mut game(), "{}").is_err());
    assert!(why(json!([{"build": "castle"}])).contains("there is no castle"));
    assert!(why(json!([chest, chest])).contains("step 2") && why(json!([chest, chest])).contains("refused"));
    assert!(why(json!([{"build": "chest", "north": 900}])).contains("TooFar"));
    assert!(why(json!([chest, {"line": "belt_1", "from": "a.9", "to": "a.0"}])).contains("no opening 9"));
    assert!(why(json!([{"put": "iron_ore", "in": "b", "amount": 1}])).contains("nothing is called b"));
    assert!(why(json!([{"jump": 1}])).contains("no build"));
}

/// Behind the main menu the hearth works for as long as somebody could sit there and read.
#[test]
fn the_factory_behind_the_menu_works_for_half_an_hour() {
    let mut client = game();
    ff_game::prepare(&mut client, include_str!("../../../unreal/Data/menu.json")).unwrap();
    for minute in 0..30 {
        let near = client.near(client.me().feet, 60_000.0);
        let hearth = near.machines.iter().find(|m| m.recipe >= 0).unwrap();
        assert_eq!(hearth.state, ff_client_core::MachineState::Runs as u32, "after {minute} minutes");
        for _ in 0..60 * 4 {
            client.update(250_000);
        }
    }
}

/// The yards with dogs and geese of `make.py act` can be built, and whoever draws hears of both.
#[test]
fn the_film_of_the_yards_can_be_prepared() {
    let mut client = game();
    ff_game::prepare(&mut client, include_str!("../../../unreal/Data/yards.json")).unwrap();
    assert_eq!(client.notes().iter().filter(|n| matches!(n, ff_client_core::Note::Built { .. })).count(), 2);
}

/// The made-up land has no village, and the film of one says so.
#[test]
fn standing_in_a_village_needs_a_map_with_one() {
    let why = ff_game::prepare(&mut game(), include_str!("../../../unreal/Data/villagers.json")).unwrap_err();
    assert!(why.contains("no village"), "{why}");
}

/// The same on the game's own land, whose buildings file says which models the engine draws there:
/// FF_MAP=... cargo test -p ff-client-lib --test prepare -- --ignored
#[test]
#[ignore = "needs the map that world/build_map.py makes"]
fn the_factory_behind_the_menu_stands_on_the_real_land() {
    let map = std::path::PathBuf::from(std::env::var("FF_MAP").expect("FF_MAP names the map pack"));
    let content = Arc::new(content().unwrap());
    let land = ff_terrain::Map::from_pack(&content, &std::fs::read(&map).unwrap()).unwrap();
    assert!(land.blocks().write() == std::fs::read(map.with_extension("ffblocks")).unwrap());
    let mut client = Client::offline_on(content, Arc::new(land));
    ff_game::prepare(&mut client, include_str!("../../../unreal/Data/menu.json")).unwrap();
}

/// What keepsakes pay for, and what is half raised by hand, stands ready for the film.
#[test]
fn the_film_of_the_keepsakes_can_be_prepared() {
    let mut client = game();
    ff_game::prepare(&mut client, include_str!("../../../unreal/Data/keepsakes.json")).unwrap();
    assert_eq!(client.notes().iter().filter(|n| matches!(n, ff_client_core::Note::Built { .. })).count(), 10);
    assert_eq!((client.outlines().len(), client.fitted().count()), (2, 3));
}

/// The film of the logs in the river, on the game's own land.
#[test]
#[ignore = "needs the map that world/build_map.py makes"]
fn the_film_of_the_logs_can_be_prepared() {
    let map = std::path::PathBuf::from(std::env::var("FF_MAP").expect("FF_MAP names the map pack"));
    let content = Arc::new(content().unwrap());
    let land = ff_terrain::Map::from_pack(&content, &std::fs::read(&map).unwrap()).unwrap();
    let mut client = Client::offline_on(content, Arc::new(land));
    ff_game::prepare(&mut client, include_str!("../../../unreal/Data/river.json")).unwrap();
    let first = |c: &Client| c.floating().next().unwrap().0;
    let before = first(&client);
    for _ in 0..600 {
        client.update(16_667);
    }
    let after = first(&client);
    assert!((after[0] - before[0]).hypot(after[2] - before[2]) > 5.0, "{before:?} {after:?}");
}

/// The film of the horses: they can be put there, the use key gets on the first one, it goes, and the key gets off again.
#[test]
fn the_film_of_the_horses_gets_on_rides_and_gets_off() {
    const HORSES: &str = include_str!("../../../unreal/Data/horses.json");
    let mut client = game();
    ff_game::prepare(&mut client, HORSES).unwrap();
    let file: Value = serde_json::from_str(HORSES).unwrap();
    let deeds = file["do"].as_array().unwrap().clone();
    let mut film = Film { client, deeds: deeds.clone(), now: 0.0, yaw: 0.0, pitch: 0.0 };
    let start = film.client.me().feet;
    let (mut ridden, mut furthest, mut got_off) = (false, 0.0f64, false);
    while film.now < file["seconds"].as_f64().unwrap() {
        let before = film.now;
        film.picture();
        let me = film.client.me();
        if deeds.iter().any(|d| d["press"] == "use" && (before..film.now).contains(&d["at"].as_f64().unwrap())) {
            let (yaw, pitch) = (film.yaw.to_radians(), film.pitch.to_radians());
            let way = [yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()];
            let eye = [me.feet[0], me.feet[1] + if ridden { 2210.0 } else { 1660.0 }, me.feet[2]];
            let fingers = Fingers { held: key::USE, pressed: key::USE, raise: 0 };
            film.client.handle(eye, way, Some(fingers), 0.0);
        }
        let riding = film.client.me().riding.is_some();
        got_off |= ridden && !riding;
        ridden |= riding;
        furthest = furthest.max((me.feet[0] - start[0]).hypot(me.feet[2] - start[2]));
    }
    assert!(ridden && got_off, "ridden {ridden}, got off {got_off}");
    assert!(furthest > 15_000.0, "{furthest}");
}

/// The base of `make.py act` snaps together by the player's own hand: three foundations in one level row,
/// two walls on their edges and the steps.
#[test]
fn the_film_of_building_snaps_together() {
    let mut client = game();
    ff_game::prepare(&mut client, include_str!("../../../unreal/Data/building.json")).unwrap();
    let places: Vec<_> = client
        .building()
        .all()
        .filter_map(|(_, b)| match b.shape {
            ff_client_core::Shape::Block { pos, .. } => Some(pos),
            _ => None,
        })
        .collect();
    assert_eq!(places.len(), 6, "{places:?}");
    let first = places[0];
    assert_eq!(places[1..3], [4000, 8000].map(|east| first.plus(ff_base::Pos::new(east, 0, 0))), "{places:?}");
    assert!(places[3..5].iter().all(|p| p.y == first.y + 1000 && p.z == first.z + 2000), "{places:?}");
    assert_eq!((places[5].y, places[5].z), (first.y, first.z - 4000), "{places:?}");
}

#[test]
fn the_film_of_the_airship_stands_it_there_fuelled() {
    const AIRSHIP: &str = include_str!("../../../unreal/Data/airship.json");
    let mut client = game();
    ff_game::prepare(&mut client, AIRSHIP).unwrap();
    let file: Value = serde_json::from_str(AIRSHIP).unwrap();
    let deeds = file["do"].as_array().unwrap().clone();
    let mut film = Film { client, deeds: deeds.clone(), now: 0.0, yaw: 0.0, pitch: 0.0 };
    let ground = film.client.me().feet[1];
    let (mut ridden, mut highest, mut got_off) = (false, 0.0f64, false);
    while film.now < file["seconds"].as_f64().unwrap() {
        let before = film.now;
        film.picture();
        let me = film.client.me();
        if deeds.iter().any(|d| d["press"] == "use" && (before..film.now).contains(&d["at"].as_f64().unwrap())) {
            let (yaw, pitch) = (film.yaw.to_radians(), film.pitch.to_radians());
            let way = [yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos()];
            let eye = [me.feet[0], me.feet[1] + if ridden { 2560.0 } else { 1660.0 }, me.feet[2]];
            let fingers = Fingers { held: key::USE, pressed: key::USE, raise: 0 };
            film.client.handle(eye, way, Some(fingers), 0.0);
        }
        let riding = film.client.me().riding.is_some();
        got_off |= ridden && !riding;
        ridden |= riding;
        highest = highest.max(me.feet[1] - ground);
    }
    assert!(ridden && got_off, "ridden {ridden}, got off {got_off}, highest {highest}");
    assert!(highest > 8_000.0, "{highest}");
}

#[test]
fn the_belt_pieces_stand_to_be_filmed() {
    let mut client = game();
    ff_game::prepare(&mut client, include_str!("../../../unreal/Data/belt_pieces.json")).unwrap();
}

#[test]
fn the_new_models_stand_to_be_filmed() {
    let mut client = game();
    ff_game::prepare(&mut client, include_str!("../../../unreal/Data/new_nine.json")).unwrap();
}
