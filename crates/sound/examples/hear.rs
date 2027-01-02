//! Writes scenes as sound files, to listen to and to measure: a walk through a yard, factories of 1 to
//! 2,000 machines, every land by day and night, signals, a raid, a fight, the fighting styles, steps on every ground.
//! `cargo run --release -p ff-sound --example hear -- FOLDER`. After it, how much time the ear and the mixer need with 40,000 machines.

use ff_sound::*;
use std::io::Write;
use std::sync::Arc;
use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let start = Instant::now();
    let book = Arc::new(Book::new()?);
    let bytes: usize = book.sounds.iter().flat_map(|s| &s.takes).map(|t| t.len() * 4).sum();
    println!("{} sounds made in {:?}, {} MB", book.sounds.len(), start.elapsed(), bytes / 1_000_000);
    if let Some(out) = std::env::args().nth(1) {
        std::fs::create_dir_all(format!("{out}/places"))?;
        std::fs::create_dir_all(format!("{out}/extraction"))?;
        std::fs::create_dir_all(format!("{out}/events"))?;
        std::fs::create_dir_all(format!("{out}/speed"))?;
        for (name, all) in scenes(&book)? {
            std::fs::write(format!("{out}/{name}.wav"), wave(&all))?;
        }
        std::fs::create_dir_all(format!("{out}/steps"))?;
        for (name, all) in steps(&book)? {
            std::fs::write(format!("{out}/steps/{name}.wav"), wave(&all))?;
        }
        std::fs::create_dir_all(format!("{out}/styles"))?;
        for (name, all) in styles(&book)? {
            std::fs::write(format!("{out}/styles/{name}.wav"), wave(&all))?;
        }
        std::fs::create_dir_all(format!("{out}/gameevents"))?;
        for (name, all) in game_events(&book)? {
            std::fs::write(format!("{out}/gameevents/{name}.wav"), wave(&all))?;
        }
    }
    cost(&book)
}

const FPS: u32 = 60;

/// The expedition places, among the lands.
const PLACES: [&str; 3] = ["abbey", "salt_mine", "kings_road"];
/// Single places inside those, where loot is taken.
const EXTRACTION: [&str; 7] =
    ["inn", "toll_bridge", "writing_room", "winding_hall", "pump_room", "salt_cathedral", "drowned_gallery"];

/// A place with a listener, and what they hear.
struct Scene {
    book: Arc<Book>,
    ear: Ear,
    post: Post,
    speaker: Speaker,
    head: Head,
    frame: u32,
    all: Vec<f32>,
}

impl Scene {
    fn new(book: &Arc<Book>, land: usize, air: Air) -> Result<Self, String> {
        let (post, speaker) = desk(Arc::clone(book));
        let mut ear = Ear::new(Arc::clone(book))?;
        ear.air(air);
        ear.land(land);
        let head = Head { at: [0.0, 1.7, 0.0], turn: 0.0 };
        Ok(Self { book: Arc::clone(book), ear, post, speaker, head, frame: 0, all: vec![] })
    }

    fn put(&mut self, key: u64, name: &str, at: Place, state: State) -> Result<(), String> {
        let kind = self.book.find_kind(name).ok_or_else(|| format!("no machine {name}"))?;
        let rate = 0.5 / ff_sound::TURNS as f32;
        self.ear.machine(key, Some(Machine { kind, at, phase: key as f32 * 0.618 % 1.0, rate, state, level: 0 }));
        Ok(())
    }

    fn play(&mut self, name: &str, at: Option<Place>) -> Result<(), String> {
        let sound = self.book.find(name).ok_or_else(|| format!("no sound {name}"))?;
        self.ear.happen(sound, at, 1.0);
        Ok(())
    }

    fn frame(&mut self, near: &[Walker]) {
        self.ear.head(self.head);
        self.ear.walkers(near, 1.0 / FPS as f32);
        self.ear.look(f64::from(self.frame) / f64::from(FPS), self.post.played());
        self.post.hand_over(&mut self.ear, self.head, Room::Open, Volumes::default());
        let from = self.all.len();
        self.all.resize(from + 1600, 0.0);
        self.speaker.fill(&mut self.all[from..]);
        self.frame += 1;
    }

    fn seconds(&mut self, n: u32) {
        (0..n * FPS).for_each(|_| self.frame(&[]));
    }

    /// Lines of machines around the listener, each line of one kind.
    fn factory(&mut self, count: u64, state: State) -> Result<(), String> {
        let kinds =
            ["hearth", "mill", "shaping_bench", "joiner_bench", "kiln", "weaving_shed", "cooperage", "crucible"];
        let across = (count as f32).sqrt().ceil() as u64;
        for n in 0..count {
            let (x, z) = ((n % across) as f32, (n / across) as f32);
            let at = [(x - across as f32 / 2.0 + 0.5) * 8.0, 1.5, (z - across as f32 / 2.0 + 0.5) * 8.0 + 2.0];
            self.put(n, kinds[(n / across) as usize % kinds.len()], at, state)?;
        }
        Ok(())
    }
}

fn day() -> Air {
    Air { wind: 0.4, trees: 0.5, night: 0.0, room: Room::Open, water: None }
}

/// All scenes, each with its name.
fn scenes(book: &Arc<Book>) -> Result<Vec<(String, Vec<f32>)>, String> {
    let mut all = vec![("walk".into(), walk(book)?)];
    for count in [1, 10, 50, 200, 2000] {
        let mut s = Scene::new(book, 1, day())?;
        s.factory(count, State::Running)?;
        s.seconds(20);
        all.push((format!("factory_{count}"), s.all));
    }
    for (n, land) in book.lands.iter().enumerate() {
        for (when, night) in [("day", 0.0), ("night", 1.0)] {
            let mut s = Scene::new(book, n, Air { night, ..day() })?;
            s.seconds(40);
            let name = land.name.as_str();
            let folder = match () {
                _ if PLACES.contains(&name) => "places/",
                _ if EXTRACTION.contains(&name) => "extraction/",
                _ => "land_",
            };
            all.push((format!("{folder}{}_{when}", land.name), s.all));
        }
    }
    // Every call of a region once, one after the other, as near as it comes: the rare
    // ones would hardly turn up in 40 seconds.
    for land in &book.lands[1..6] {
        // No land set around the listener: only the calls played here are heard.
        let mut s = Scene::new(book, book.lands.len(), day())?;
        let mut done = vec![];
        for c in &land.calls {
            if done.contains(&c.sound) {
                continue;
            }
            done.push(c.sound);
            s.ear.happen(c.sound, Some([0.0, 1.7 + c.high, c.near]), 1.0);
            s.seconds(5);
        }
        all.push((format!("land_{}_calls", land.name), s.all));
    }

    // The same machine alone: ordinary, slow, fast, and upgraded to the highest level.
    for name in ["joiner_bench", "mill"] {
        for (how, speed, level) in [("ordinary", 1.0, 0), ("slow", 0.4, 0), ("fast", 2.5, 0), ("high_level", 1.0, 4)] {
            let mut s = Scene::new(book, 1, day())?;
            let kind = book.find_kind(name).ok_or_else(|| format!("no machine {name}"))?;
            let (at, rate) = ([0.0, 1.0, 4.0], speed * 0.5 / ff_sound::TURNS as f32);
            s.ear.machine(1, Some(Machine { kind, at, phase: 0.0, rate, state: State::Running, level }));
            s.seconds(12);
            all.push((format!("speed/{name}_{how}"), s.all));
        }
    }

    // Five seconds each: it runs, one is blocked, one gets no goods, the power fails, it is back.
    let mut s = Scene::new(book, 1, day())?;
    s.factory(50, State::Running)?;
    s.seconds(6);
    s.put(900, "hearth", [5.0, 1.5, 6.0], State::Running)?;
    s.put(901, "mill", [-5.0, 1.5, 6.0], State::Running)?;
    s.seconds(1);
    s.put(900, "hearth", [5.0, 1.5, 6.0], State::Blocked)?;
    s.seconds(6);
    s.put(901, "mill", [-5.0, 1.5, 6.0], State::Waiting)?;
    s.seconds(6);
    s.factory(50, State::NoPower)?;
    s.seconds(6);
    s.factory(50, State::Running)?;
    s.seconds(6);
    all.push(("signals".into(), s.all));

    let mut s = Scene::new(book, 4, day())?;
    for (name, at) in [
        ("raid_horn", None),
        ("alarm_bell", Some([20.0, 6.0, 30.0])),
        ("alarm_geese", Some([-15.0, 0.0, 10.0])),
        ("alarm_wire", Some([8.0, 0.0, 6.0])),
        ("wall_wood", Some([12.0, 1.0, 20.0])),
        ("wall_wood", Some([12.0, 1.0, 20.0])),
        ("wall_falls", Some([12.0, 1.0, 20.0])),
        ("raid_over", None),
    ] {
        s.play(name, at)?;
        s.seconds(if name.starts_with("wall") { 2 } else { 5 });
    }
    all.push(("raid".into(), s.all));

    let mut s = Scene::new(book, 1, day())?;
    s.factory(10, State::Running)?;
    s.seconds(2);
    let beats = ["swing_sword", "blade_guard", "swing_sword", "blade_clash", "swing_axe", "hit_plate", "swing_sword"];
    for name in
        beats.into_iter().chain(["hit_mail", "swing_sword", "blade_touch", "swing_axe", "hit_body", "body_falls"])
    {
        s.play(name, Some([0.5, 1.4, 1.8]))?;
        (0..if name.starts_with("swing") { 13 } else { 40 }).for_each(|_| s.frame(&[]));
    }
    s.seconds(2);
    for name in ["door_opens", "door_shuts", "chest_opens", "chest_shuts"] {
        s.play(name, Some([1.0, 1.0, 1.5]))?;
        s.seconds(2);
    }
    for name in ["tool_axe", "tool_pick", "tool_hammer", "tool_saw"] {
        for _ in 0..4 {
            s.play(name, Some([0.3, 1.0, 1.2]))?;
            (0..45).for_each(|_| s.frame(&[]));
        }
    }
    all.push(("fight_and_tools".into(), s.all));

    // Eight steps on every ground, walked and then run by somebody 6 m away.
    let mut s = Scene::new(book, 0, Air { wind: 0.0, ..day() })?;
    for ground in 0..book.grounds.len() {
        for speed in [1.8, 5.4] {
            for f in 0..2 * FPS {
                let at = [f as f32 / FPS as f32 * speed - speed, 0.0, 6.0];
                let w = Walker { key: 1, size: 1.0, at, ground, in_air: false, armour: 0.0, own: false, friend: false };
                s.frame(&[w]);
            }
            (0..20).for_each(|_| s.frame(&[]));
        }
    }
    all.push(("steps".into(), s.all));

    // Each rare event: its announcement, then twice round its bed.
    for event in ["fair", "plague", "siege"] {
        for (part, rounds) in [("", 1), ("_bed", 2)] {
            let name = format!("event_{event}{part}");
            let sound = book.find(&name).ok_or_else(|| format!("no sound {name}"))?;
            let take = book.sounds[sound].takes[0].repeat(rounds);
            all.push((format!("events/{event}{part}"), take.iter().flat_map(|&x| [ff_sound::value(x); 2]).collect()));
        }
    }
    Ok(all)
}

/// The player's own feet: every ground walked, run and jumped on; then every weight of armour on road,
/// wood and water.
fn steps(book: &Arc<Book>) -> Result<Vec<(String, Vec<f32>)>, String> {
    let walk = |s: &mut Scene, ground: usize, armour: f32| {
        let mut x = 0.0;
        let me = |x: f32, y: f32, in_air| Walker {
            key: 0,
            size: 1.0,
            at: [x, y, 0.0],
            ground,
            in_air,
            armour,
            own: true,
            friend: true,
        };
        for (speed, seconds) in [(1.8, 4), (5.4, 3)] {
            for _ in 0..seconds * FPS {
                x += speed / FPS as f32;
                s.head.at = [x, 1.7, 0.0];
                s.frame(&[me(x, 0.0, false)]);
            }
        }
        for f in 0..FPS {
            let up = (f.min(36) * 36u32.saturating_sub(f)) as f32 / 324.0;
            s.frame(&[me(x, up, f < 36)]);
        }
    };
    let mut all = vec![];
    let quiet = Air { wind: 0.0, trees: 0.0, ..day() };
    let mut done: Vec<&str> = vec![];
    for (ground, (name, ..)) in book.grounds.iter().enumerate() {
        if !done.contains(&name.as_str()) {
            done.push(name);
            let mut s = Scene::new(book, 0, quiet)?;
            walk(&mut s, ground, 0.0);
            all.push((format!("ground_{name}"), s.all));
        }
    }
    for (weight, armour) in [("none", 0.0), ("leather", 0.3), ("mail", 0.65), ("plate", 1.0)] {
        let mut s = Scene::new(book, 0, quiet)?;
        for ground in ["road", "wood", "water"] {
            let ground = book.grounds.iter().position(|g| g.0 == ground).ok_or("no such ground")?;
            walk(&mut s, ground, armour);
        }
        all.push((format!("armour_{weight}"), s.all));
    }
    Ok(all)
}

/// One exchange after the other for each fighting style: the attack, its warning, then hit, block or
/// miss, with the seconds that pass after each sound.
fn styles(book: &Arc<Book>) -> Result<Vec<(&'static str, Vec<f32>)>, String> {
    type Beats = &'static [(&'static str, f32)];
    let styles: [(&str, Beats); 4] = [
        (
            "fists",
            &[
                ("fists_warn", 0.4),
                ("fists_swing", 0.15),
                ("hit_fist", 1.0),
                ("fists_warn", 0.4),
                ("fists_swing", 0.15),
                ("fists_block", 1.0),
                ("fists_warn", 0.4),
                ("fists_miss", 1.0),
            ],
        ),
        (
            "bow",
            &[
                ("bow_draw", 1.0),
                ("bow_loose", 0.12),
                ("arrow_flies", 0.45),
                ("hit_arrow", 1.2),
                ("bow_draw", 1.0),
                ("bow_loose", 0.12),
                ("arrow_flies", 0.45),
                ("arrow_on_shield", 1.2),
                ("crossbow_span", 1.5),
                ("crossbow_loose", 0.12),
                ("arrow_miss", 1.2),
            ],
        ),
        (
            "alchemy",
            &[
                ("alchemy_throw", 0.15),
                ("alchemy_fuse", 1.0),
                ("hit_flask", 1.6),
                ("alchemy_throw", 0.15),
                ("alchemy_fuse", 0.8),
                ("alchemy_blocked", 1.2),
                ("alchemy_throw", 0.6),
                ("alchemy_miss", 1.4),
                ("snare_set", 1.5),
                ("snare_creak", 0.35),
                ("hit_snare", 1.2),
            ],
        ),
        (
            "sorcery",
            &[
                ("sorcery_cast", 1.0),
                ("sorcery_warn", 1.1),
                ("hit_spell", 1.8),
                ("sorcery_cast", 0.9),
                ("sorcery_broken", 1.5),
                ("sorcery_cast", 1.0),
                ("sorcery_warn", 1.1),
                ("sorcery_miss", 1.2),
            ],
        ),
    ];
    let mut all = vec![];
    for (style, beats) in styles {
        let mut s = Scene::new(book, 1, day())?;
        s.seconds(1);
        for &(name, wait) in beats {
            s.play(name, Some([0.5, 1.4, 2.5]))?;
            (0..(wait * FPS as f32) as u32).for_each(|_| s.frame(&[]));
        }
        all.push((style, s.all));
    }
    Ok(all)
}

/// The sounds of single game events (`data/events.json`), each alone, as they are made.
fn game_events(book: &Arc<Book>) -> Result<Vec<(&'static str, Vec<f32>)>, String> {
    let names = "player_joins player_leaves link_lost unlock stage_reached sign_up craft_done lever upgrade saddle \
                 sword_draw sword_sheathe breath portal_cross part_pulled part_dropped part_set false_heart \
                 wire_cut smoke_puff alarm_mirror portcullis_falls build build_stone build_iron build_machine \
                 build_line remove_stone remove_iron gate_opens gate_shuts tool_shovel tool_sickle tool_shears \
                 water_scoop rummage heartbeat eat drink bandage gear_on deer_snort boar_squeal game_falls game_step \
                 rail_rolls barge_glides thunder_far thunder_near star_falls find_lands round_bell exits_open \
                 last_seconds map_unfolds book_opens book_shuts bag_opens quill_word points_out paper_stamp bad_news";
    let one = |name| {
        let sound = book.find(name).ok_or_else(|| format!("no sound {name}"))?;
        let take = &book.sounds[sound].takes[0];
        Ok((name, take.iter().flat_map(|&x| [ff_sound::value(x); 2]).collect()))
    };
    names.split_whitespace().map(one).collect()
}

/// 40 seconds: from the meadow into the yard, past hearths and hammers; one stops, one gets no power.
fn walk(book: &Arc<Book>) -> Result<Vec<f32>, String> {
    let mut s = Scene::new(book, 1, Air { trees: 0.6, water: Some([-14.0, 0.0, 24.0]), ..day() })?;
    let row = ["water_wheel", "mill", "hearth", "hearth", "mill", "joiner_bench", "weaving_shed", "horse_mill"];
    for (n, name) in row.into_iter().enumerate() {
        let at = [if n % 2 == 0 { -6.0 } else { 6.0 }, 1.5, 22.0 + n as f32 * 6.0];
        s.put(n as u64, name, at, State::Running)?;
        s.ear.belts((n as i32, 0), (0..8).map(|m| [0.5 * at[0], 1.0, at[2] + m as f32]));
    }
    let (mut z, mut runner) = (0.0, 0.0f32);
    for f in 0..40 * FPS {
        let t = f as f32 / FPS as f32;
        z += if t < 30.0 { 1.9 / 60.0 } else { 0.0 };
        s.head = Head { at: [0.0, 1.7, z], turn: if t > 30.0 { (t - 30.0) * 0.5 } else { 0.0 } };
        let ground = if z > 18.0 { 5 } else { 0 };
        let me = Walker {
            key: 0,
            size: 1.0,
            at: [0.0, 0.0, z],
            ground,
            in_air: false,
            armour: 0.3,
            own: true,
            friend: false,
        };
        let mut near = vec![me];
        if t > 33.0 {
            runner += 5.4 / 60.0;
            near.push(Walker {
                key: 1,
                size: 1.0,
                at: [runner - 15.0, 0.0, z + 9.0],
                own: false,
                armour: 0.0,
                ground: 12,
                ..me
            });
        }
        match f {
            1200 => s.put(3, "hearth", [6.0, 1.5, 40.0], State::Blocked)?,
            1560 => s.put(4, "mill", [-6.0, 1.5, 46.0], State::NoPower)?,
            _ => {}
        }
        s.frame(&near);
    }
    Ok(s.all)
}

fn cost(book: &Arc<Book>) -> Result<(), Box<dyn std::error::Error>> {
    let (mut ear, (post, mut speaker)) = (Ear::new(Arc::clone(book))?, desk(Arc::clone(book)));
    let start = Instant::now();
    for n in 0..40_000u64 {
        let at = [(n % 200) as f32 * 8.0 - 800.0, 1.0, (n / 200) as f32 * 8.0 - 800.0];
        let kind = n as usize % book.kinds.len();
        let rate = 0.5 / ff_sound::TURNS as f32;
        let (phase, state) = (n as f32 * 0.618 % 1.0, State::Running);
        ear.machine(n, Some(Machine { kind, at, phase, rate, state, level: 0 }));
    }
    println!("40,000 machines new: {:?}", start.elapsed());
    let (mut looks, mut fills, mut out) = (vec![], vec![], vec![0.0; 1600]);
    for f in 0..3000u32 {
        let start = Instant::now();
        ear.look(f64::from(f) / 60.0, post.played());
        post.hand_over(&mut ear, Head::default(), Room::Open, Volumes::default());
        looks.push(start.elapsed());
        let start = Instant::now();
        speaker.fill(&mut out);
        fills.push(start.elapsed());
    }
    for (what, times) in [("the game's thread, per picture", &mut looks), ("the sound card's, per 16.7 ms", &mut fills)]
    {
        times.sort();
        println!("{what}: middle {:?}, 99% {:?}, worst {:?}", times[1500], times[2970], times[2999]);
    }
    Ok(())
}

fn wave(all: &[f32]) -> Vec<u8> {
    let bytes = all.len() as u32 * 2;
    let mut out = vec![];
    let mut head = |part: &[u8]| out.write_all(part).expect("memory");
    head(b"RIFF");
    head(&(bytes + 36).to_le_bytes());
    head(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    head(&(RATE as u32).to_le_bytes());
    head(&(RATE as u32 * 4).to_le_bytes());
    head(b"\x04\0\x10\0data");
    head(&bytes.to_le_bytes());
    all.iter().for_each(|x| out.extend(((x * 32767.0) as i16).to_le_bytes()));
    out
}
