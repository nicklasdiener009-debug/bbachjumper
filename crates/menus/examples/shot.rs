//! One picture of one screen, without an engine and without a graphics card.
//!
//!     cargo run -p ff-menus --example shot -- 1280x720 out.png build_menu 0 [click=Words type=Words over=Words wait=1 wheel=300 map=world.ffmap behind=yard.png game=file.json link=json new=1 answers=json]
//!
//! The answers come from the sample game of `ff-screens`. `link` is how the line to the world is doing,
//! and with `new` the player has never played. `answers` are answers to questions, by their names.
//! `fight=1` is a moment of a fight: winding up from the right,
//! struck from the left, out of breath. `fight=2`: the guard holds a strike, another one comes from behind.
//! `fight=3`: in the mark of a spell, with time to answer a parry, while bare hands grab.
//! `pad=1`: a controller is in use; `button=Gamepad_FaceButton_Top` presses one.
//! `right=Words` presses the other button on it, `hold=Words` keeps the button down on it, `drag=Words>Words` drags the first onto the second and does not let go;
//! the quick slots are called "quick 1" and so on. `items=stone_axe,gunstone` lie in the first of them.
//! `clean=1`: without the frame counter. `life=0.82`: hurt, with no fight on.
//! `close=1`: the open screen is closed, as by its key.
//! `down=1`: struck down, with two bedrolls to wake beside (screen `none`).
//! `raid=0` to `raid=7` are moments of a raid, `raid=over` the one after it (with `game=crates/screens/sample/raid.json`).

use egui::{pos2, Event, PointerButton, Pos2, TextureId};
use ff_menus::relief::{Shape, Spot};
use ff_menus::{Blow, Door, Fight, Menus, Painted, Rival, Screen, Spell};
use ff_terrain::Pack;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

struct Sample(ff_screens::Screens, Arc<Shape>, Value, Value, Option<Fight>);

/// The land of a map pack, or without one a made-up hill by the sea.
fn land(pack: Option<&str>) -> Shape {
    let Some(pack) = pack else {
        let at = |x: f32, z: f32| {
            let height = 90.0 - x.hypot(z) * 0.03 + (x / 210.0).sin() * (z / 260.0).cos() * 24.0;
            Spot { height, ground: 0, water: height < 5.0 }
        };
        return Shape { side: 8192.0, at: Box::new(at) };
    };
    let land = Pack::read(&std::fs::read(pack).expect("the map")).expect("a map pack").land;
    let at = move |x: f32, z: f32| {
        let (x, z) = ((x * 1000.0) as i32, (z * 1000.0) as i32);
        let height = land.height(x, z) as f32 / 1000.0;
        Spot { height, ground: land.ground(x, z) as u8, water: land.water(x, z).is_some() }
    };
    Shape { side: 8192.0, at: Box::new(at) }
}

impl Door for Sample {
    fn fight(&mut self) -> Option<Fight> {
        let now = self.4.clone();
        // News of blows are told once.
        if let Some(f) = &mut self.4 {
            f.blows.clear();
        }
        now
    }
    fn ask(&self, q: &Value) -> Value {
        // What the team says and points at has a file of its own.
        if let Some(made_up) = q["ask"].as_str().and_then(|a| self.2.get(a)) {
            return made_up.clone();
        }
        if q["ask"] == "season" {
            return self.3.clone();
        }
        // The game answers this one itself, not the screens.
        if q["ask"] == "blueprints" {
            let sample = include_str!("../../screens/sample/blueprints.json");
            return serde_json::from_str(sample).expect("the blueprints");
        }
        self.0.ask(q)
    }
    fn land(&self) -> Option<Arc<Shape>> {
        Some(self.1.clone())
    }
    fn send(&mut self, w: &Value) -> Value {
        self.0.send(w)
    }
}

struct Picture {
    size: [usize; 2],
    rgba: Vec<[f32; 4]>,
}

/// Paints triangles as a graphics card does: textures smooth, colours over each other.
#[derive(Default)]
struct Card {
    textures: HashMap<TextureId, Picture>,
}

impl Card {
    fn take(&mut self, delta: &mut egui::TexturesDelta) {
        for (id, changes) in &delta.set {
            for d in changes {
                let size = d.image.resolution();
                let egui::ImageData::Color(image) = &d.image;
                let new: Vec<[f32; 4]> = image.pixels().iter().map(|c| c.to_array().map(f32::from)).collect();
                match d.pos {
                    None => drop(self.textures.insert(*id, Picture { size, rgba: new })),
                    Some([x, y]) => {
                        let old = self.textures.get_mut(id).expect("changed before it was made");
                        for row in 0..size[1] {
                            let to = (y + row) * old.size[0] + x;
                            old.rgba[to..to + size[0]].copy_from_slice(&new[row * size[0]..(row + 1) * size[0]]);
                        }
                    }
                }
            }
        }
        delta.clear();
    }

    fn colour(t: &Picture, u: f32, v: f32) -> [f32; 4] {
        let (x, y) = (u * t.size[0] as f32 - 0.5, v * t.size[1] as f32 - 0.5);
        let (left, top) = (x.floor(), y.floor());
        let at = |dx: f32, dy: f32| {
            let cx = (left + dx).clamp(0.0, t.size[0] as f32 - 1.0) as usize;
            let cy = (top + dy).clamp(0.0, t.size[1] as f32 - 1.0) as usize;
            t.rgba[cy * t.size[0] + cx]
        };
        let (fx, fy) = (x - left, y - top);
        let four = [
            (at(0.0, 0.0), (1.0 - fx) * (1.0 - fy)),
            (at(1.0, 0.0), fx * (1.0 - fy)),
            (at(0.0, 1.0), (1.0 - fx) * fy),
            (at(1.0, 1.0), fx * fy),
        ];
        std::array::from_fn(|i| four.iter().map(|(c, w)| c[i] * w).sum())
    }

    fn paint(&self, on: &mut Picture, frame: &Painted) {
        for part in &frame.shapes {
            let egui::epaint::Primitive::Mesh(mesh) = &part.primitive else { continue };
            let Some(t) = self.textures.get(&mesh.texture_id) else { continue };
            let clip = [part.clip_rect.min, part.clip_rect.max].map(|p| (p.to_vec2() * frame.pixels).round());
            for three in mesh.indices.chunks_exact(3) {
                let v = [0, 1, 2].map(|i| mesh.vertices[three[i] as usize]);
                let p = v.map(|v| v.pos.to_vec2() * frame.pixels);
                let area = (p[1].x - p[0].x) * (p[2].y - p[0].y) - (p[2].x - p[0].x) * (p[1].y - p[0].y);
                if area.abs() < 1e-6 {
                    continue;
                }
                let c = v.map(|v| v.color.to_array().map(f32::from));
                let low = |f: fn(egui::Vec2) -> f32| p.iter().map(|q| f(*q)).fold(f32::MAX, f32::min);
                let high = |f: fn(egui::Vec2) -> f32| p.iter().map(|q| f(*q)).fold(f32::MIN, f32::max);
                let from = [low(|q| q.x).floor().max(clip[0].x).max(0.0), low(|q| q.y).floor().max(clip[0].y).max(0.0)];
                let to = [
                    high(|q| q.x).ceil().min(clip[1].x).min(on.size[0] as f32),
                    high(|q| q.y).ceil().min(clip[1].y).min(on.size[1] as f32),
                ];
                for y in from[1] as usize..to[1].max(0.0) as usize {
                    for x in from[0] as usize..to[0].max(0.0) as usize {
                        let q = egui::vec2(x as f32 + 0.5, y as f32 + 0.5);
                        let edge = |a: usize, b: usize| {
                            ((p[b].x - p[a].x) * (q.y - p[a].y) - (q.x - p[a].x) * (p[b].y - p[a].y)) / area
                        };
                        let w = [edge(1, 2), edge(2, 0), edge(0, 1)];
                        // An edge between two triangles belongs to one of them.
                        let own = |i: usize| {
                            let d = (p[(i + 2) % 3] - p[(i + 1) % 3]) * area.signum();
                            w[i] > 0.0 || (w[i] == 0.0 && (d.y < 0.0 || (d.y == 0.0 && d.x > 0.0)))
                        };
                        if !(own(0) && own(1) && own(2)) {
                            continue;
                        }
                        let mix = |f: &dyn Fn(usize) -> f32| w[0] * f(0) + w[1] * f(1) + w[2] * f(2);
                        let tex = Self::colour(t, mix(&|i| v[i].uv.x), mix(&|i| v[i].uv.y));
                        let src: [f32; 4] = std::array::from_fn(|k| tex[k] * mix(&|i| c[i][k]) / 255.0);
                        let dst = &mut on.rgba[y * on.size[0] + x];
                        for k in 0..4 {
                            dst[k] = src[k] + dst[k] * (1.0 - src[3] / 255.0);
                        }
                    }
                }
            }
        }
    }
}

fn load(path: &str, size: [usize; 2]) -> Picture {
    let file = std::io::BufReader::new(std::fs::File::open(path).expect("the picture behind"));
    let mut reader = png::Decoder::new(file).read_info().expect("a png");
    let mut bytes = vec![0; reader.output_buffer_size().expect("a png")];
    let info = reader.next_frame(&mut bytes).expect("a png");
    let step = info.color_type.samples();
    let rgba = (0..size[0] * size[1]).map(|i| {
        let (x, y) = ((i % size[0]) * info.width as usize / size[0], (i / size[0]) * info.height as usize / size[1]);
        let at = (y * info.width as usize + x) * step;
        [f32::from(bytes[at]), f32::from(bytes[at + 1]), f32::from(bytes[at + 2]), 255.0]
    });
    Picture { size, rgba: rgba.collect() }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [size, out, screen, about, rest @ ..] = args.as_slice() else { panic!("see the top of this file") };
    let size: Vec<u32> = size.split('x').map(|n| n.parse().expect("like 1280x720")).collect();
    let option = |name: &str| rest.iter().find_map(|w| w.strip_prefix(name));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let game = option("game=").map_or(root.join("crates/screens/sample/game.json"), Into::into);
    let game = serde_json::from_str(&std::fs::read_to_string(game).expect("the game")).expect("a game");
    let all = ff_screens::Catalogue::load(&root.join("content"), "en").expect("the content");
    let talk = std::fs::read_to_string(root.join("crates/screens/sample/talk.json")).expect("what was said");
    let mut talk: Value = serde_json::from_str(&talk).expect("talk");
    if let Some(more) = option("answers=") {
        let more: serde_json::Map<String, Value> = serde_json::from_str(more).expect("answers");
        more.into_iter().for_each(|(k, v)| talk[k] = v);
    }
    let mut door = Sample(ff_screens::Screens::new(all, game), Arc::new(land(option("map="))), talk, Value::Null, None);
    // One of the moments of a raid, or with `raid=over` the one right after it.
    let raid = option("raid=");
    if let Some(moment) = raid {
        let made_up = std::fs::read_to_string(root.join("crates/screens/sample/raid_sight.json")).expect("a raid");
        let made_up: Value = serde_json::from_str(&made_up).expect("a raid");
        door.2["raid_sight"] = made_up["moments"][moment.parse::<usize>().unwrap_or(0)].clone();
        door.2["glance"] = Value::Null;
        door.2["sights"] = made_up["sights"].clone();
    }
    if option("down=").is_some() {
        let bed = |entity, m, eighth| json!({"entity": entity, "m": m, "eighth": eighth});
        door.2["fallen"] = json!({"lies_s": 6.0, "by": "stray", "chosen": 7, "start": {"m": 212.0, "eighth": 5},
            "beds": [bed(7, 18.0, 2), bed(9, 96.0, 0)]});
        door.4 = Some(Fight { lies: true, gets_up_in: 5.4, ..Fight::default() });
    }
    if let Some(which) = option("fight=") {
        let ahead = Rival { feet: [0.5, 1.8], turn: 195.0, doing: 2, since: 0.3, side: 60.0, ..Rival::default() };
        let calm = Fight { player: 1, armed: true, life: 0.8, breath: 0.6, strike_breath: 0.1, ..Fight::default() };
        door.4 = Some(match which {
            "2" => Fight {
                doing: 5,
                side: -50.0,
                rivals: vec![ahead, Rival { feet: [1.6, -0.6], turn: 290.0, ..ahead }],
                ..calm
            },
            "3" => Fight {
                answer: 0.45,
                side: 40.0,
                rivals: vec![Rival { weapon: 4, stab: true, ..ahead }],
                spells: vec![Spell { spell: 2, at: [1.0, 0.5], radius: 2.0, left: 0.7 }],
                ..calm
            },
            _ => Fight {
                player: 1,
                armed: true,
                doing: 1,
                since: 0.3,
                length: 0.45,
                side: 90.0,
                life: 0.62,
                breath: 0.07,
                strike_breath: 0.1,
                blows: vec![Blow { what: 1, by: 2, who: 1, damage: 0.18, from: [-2.0, 0.0] }],
                ..Fight::default()
            },
        });
    }
    if let Some(life) = option("life=") {
        let life = life.parse().expect("0 to 1");
        door.4 = Some(Fight { life, breath: 0.66, ..Fight::default() });
    }
    if let Some(season) = option("season=") {
        door.3 = serde_json::from_str(season).expect("a season");
    }
    let drawn = std::fs::read_to_string(root.join("crates/screens/sample/map.json")).expect("what is on the map");
    let drawn: Value = serde_json::from_str(&drawn).expect("a map");
    door.0.game.land = serde_json::from_value(drawn["land"].clone()).expect("a land");
    door.0.game.ground = serde_json::from_value(drawn["ground"].clone()).expect("what is known of the ground");
    door.0.game.around = serde_json::from_value(drawn["around"].clone()).expect("a team");
    if option("new=").is_none() {
        let start = std::fs::read_to_string(root.join("crates/screens/sample/start.json")).expect("the worlds");
        door.0.start = serde_json::from_str(&start).expect("worlds");
    }
    if let Some(link) = option("link=") {
        door.0.start.link = serde_json::from_str(link).expect("a line");
    }
    let mut menus = Menus::new(&door);
    let machine = |id: &str| ("machine".to_owned(), id.to_owned());
    menus.play.slots = ["hearth", "shaping_bench", "joiner_bench"].map(machine).to_vec();
    menus.play.slots.extend(["belt_1", "shaft_1", "lift_1"].map(|id| ("line".to_owned(), id.to_owned())));
    menus.play.slots.extend(
        ["plank_floor", "timber_stairs", "timber_wall", "timber_door"]
            .map(|id| ("structure".to_owned(), id.to_owned())),
    );
    for (slot, item) in menus.play.slots.iter_mut().zip(option("items=").into_iter().flat_map(|i| i.split(','))) {
        *slot = ("item".to_owned(), item.to_owned());
    }
    menus.play.held = option("held=").map(machine).unwrap_or_default();
    menus.play.hint = option("hint=").unwrap_or("").to_owned();
    menus.play.hint_is_bad = option("bad=").is_some();
    menus.play.taking = option("taking=").map_or(0.0, |n| n.parse().expect("0 to 1"));
    menus.play.keys = [
        ("help", "F1"),
        ("move_left", "A"),
        ("move_back", "S"),
        ("move_right", "D"),
        ("stage", "N"),
        ("health", "H"),
        ("bag", "Tab"),
        ("move_forward", "W"),
        ("build_menu", "B"),
        ("interact", "E"),
        ("build_place", "Left mouse"),
        ("build_copy", "V"),
        ("blueprints", "L"),
        ("map", "M"),
        ("raid", "K"),
        ("menu", "Escape"),
        ("build_remove", "X"),
        ("build_undo", "Z"),
        ("build_cancel", "Right mouse"),
        ("build_pick", "Middle mouse"),
        ("build_rotate", "R"),
        ("grow", "J"),
    ]
    .map(|(a, k)| (a.to_owned(), k.to_owned()))
    .into();
    for (what, to) in [("view", 94), ("mouse", 100), ("camera", 60), ("sound", 80), ("machines", 60), ("voices", 90)] {
        menus.settings.insert(what.into(), to.into());
    }
    menus.settings.insert("upside_down".into(), true.into());
    menus.settings.insert("voice_others".into(), false.into());
    menus.settings.insert("quality".into(), (-1).into());
    menus.settings.insert("fullscreen".into(), false.into());
    menus.settings.insert("window".into(), "3200 x 1800".into());
    menus.settings.insert("windows".into(), serde_json::json!(["2560 x 1440", "3200 x 1800"]));
    for (name, list, chosen, other) in
        [("speaker", "speakers", "", "Desk speakers"), ("microphone", "microphones", "USB headset", "Webcam")]
    {
        menus.settings.insert(name.into(), chosen.into());
        menus.settings.insert(list.into(), serde_json::json!(["", chosen, other]));
    }
    menus.settings.insert("mic_test".into(), true.into());
    for what in ["people", "around", "interface", "music"] {
        menus.settings.insert(what.into(), 80.into());
    }
    for (what, to) in [("drawn", 0), ("cap", 60), ("shadows", 2), ("light", -1), ("reflections", -1), ("textures", -1)]
    {
        menus.settings.insert(what.into(), to.into());
    }
    for (what, to) in [("effects", -1), ("plants", 1), ("distance", -1), ("edges", -1)] {
        menus.settings.insert(what.into(), to.into());
    }
    for what in ["ease", "vsync", "counter"] {
        // With `clean=1` the picture is without the frame counter.
        menus.settings.insert(what.into(), (what != "counter" || option("clean=").is_none()).into());
    }
    menus.settings.insert("text".into(), option("text=").map_or(100.0, |n| n.parse().expect("a percentage")).into());
    let keys = ff_menus::Keys {
        labels: menus.play.keys.clone(),
        names: menus.play.keys.clone(),
        taken: vec![],
        pad: Default::default(),
    };
    menus.set(menus.settings.clone(), keys);
    menus.set_pad(option("pad=").is_some());
    if let Some(s) = Screen::named(screen, about.parse().unwrap_or(0)) {
        menus.open(s);
    }
    let mut card = Card::default();
    let mut now = 0.0;
    let mut mouse = pos2(-10.0, -10.0);
    let mut step = |menus: &mut Menus, door: &mut Sample, events: Vec<Event>| {
        now += 1.0 / 30.0;
        let mut frame = menus.frame(door, [size[0], size[1]], now, events);
        card.take(&mut frame.textures);
        frame
    };
    let to = |menus: &Menus, words: &str| -> Pos2 {
        menus.place_of(words).unwrap_or_else(|| panic!("nothing to press says {words}")).center()
    };
    for _ in 0..3 {
        step(&mut menus, &mut door, vec![]);
    }
    if raid == Some("over") {
        door.2["raid_sight"] = Value::Null;
        for _ in 0..10 {
            step(&mut menus, &mut door, vec![]);
        }
    }
    if let Some(news) = option("news=") {
        let news: Vec<Value> = serde_json::from_str(news).expect("a list of news");
        news.iter().for_each(|n| menus.hear(n));
        step(&mut menus, &mut door, vec![]);
    }
    for word in rest {
        let Some((what, on)) = word.split_once('=') else { continue };
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        match what {
            "click" | "over" => {
                mouse = to(&menus, on);
                step(&mut menus, &mut door, vec![Event::PointerMoved(mouse)]);
                if what == "click" {
                    step(&mut menus, &mut door, vec![button(mouse, true)]);
                    step(&mut menus, &mut door, vec![button(mouse, false)]);
                }
            }
            "right" => {
                mouse = to(&menus, on);
                for pressed in [true, false] {
                    let (button, modifiers) = (PointerButton::Secondary, Default::default());
                    let press = Event::PointerButton { pos: mouse, button, pressed, modifiers };
                    step(&mut menus, &mut door, vec![Event::PointerMoved(mouse), press]);
                }
            }
            // The button stays down: on the thing itself, or after it was drawn onto another.
            "hold" | "drag" => {
                let (from, onto) = on.split_once('>').unwrap_or((on, on));
                mouse = to(&menus, from);
                step(&mut menus, &mut door, vec![Event::PointerMoved(mouse)]);
                step(&mut menus, &mut door, vec![button(mouse, true)]);
                if what == "drag" {
                    mouse = to(&menus, onto);
                    step(&mut menus, &mut door, vec![Event::PointerMoved(mouse)]);
                }
            }
            "at" => {
                let (x, y) = on.split_once(',').expect("x,y");
                mouse = pos2(x.parse().expect("x"), y.parse().expect("y"));
                step(&mut menus, &mut door, vec![Event::PointerMoved(mouse)]);
                step(&mut menus, &mut door, vec![button(mouse, true)]);
                step(&mut menus, &mut door, vec![button(mouse, false)]);
            }
            "wheel" => {
                let delta = egui::vec2(0.0, -on.parse::<f32>().expect("points"));
                let scroll = Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Unknown,
                    modifiers: Default::default(),
                };
                step(&mut menus, &mut door, vec![Event::PointerMoved(mouse), scroll]);
            }
            "paste" => menus.paste(on),
            "close" => menus.close(),
            "button" => drop(menus.pressed(on)),
            "type" => drop(step(&mut menus, &mut door, vec![Event::Text(on.to_owned())])),
            "wait" => {
                for _ in 0..(on.parse::<f32>().expect("seconds") * 30.0) as usize {
                    step(&mut menus, &mut door, vec![]);
                    // The land is painted in a thread of its own.
                    if option("map=").is_some() {
                        std::thread::sleep(std::time::Duration::from_millis(15));
                    }
                }
            }
            _ => continue,
        }
        for _ in 0..10 {
            step(&mut menus, &mut door, vec![]);
        }
    }
    let frame = step(&mut menus, &mut door, vec![]);
    let size = [size[0] as usize, size[1] as usize];
    let mut picture = option("behind=")
        .map_or_else(|| Picture { size, rgba: vec![[58.0, 52.0, 48.0, 255.0]; size[0] * size[1]] }, |b| load(b, size));
    card.paint(&mut picture, &frame);
    let bytes: Vec<u8> = picture.rgba.iter().flat_map(|c| [c[0], c[1], c[2]].map(|n| n.round() as u8)).collect();
    let mut file = png::Encoder::new(std::fs::File::create(out).expect("the picture"), size[0] as u32, size[1] as u32);
    file.set_color(png::ColorType::Rgb);
    file.write_header().and_then(|mut w| w.write_image_data(&bytes)).expect("the picture");
    let count: usize = frame
        .shapes
        .iter()
        .map(|s| if let egui::epaint::Primitive::Mesh(m) = &s.primitive { m.indices.len() / 3 } else { 0 })
        .sum();
    println!("{} parts, {count} triangles; mouse at {mouse:?}, wants {:?}", frame.shapes.len(), menus.wants());
}
