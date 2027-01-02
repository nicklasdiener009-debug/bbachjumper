//! What a player hears in and beside a factory, measured, because a test can't listen.

use ff_sound::*;
use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

const TICK: usize = 800;
const FPS: f64 = 60.0;

fn book() -> Arc<Book> {
    static BOOK: OnceLock<Arc<Book>> = OnceLock::new();
    Arc::clone(BOOK.get_or_init(|| Arc::new(Book::new().unwrap())))
}

struct Yard {
    ear: Ear,
    post: Post,
    speaker: Speaker,
    head: Head,
    frame: u32,
    most: usize,
    all: Vec<f32>,
}

impl Yard {
    fn new() -> Self {
        let (post, speaker) = desk(book());
        let head = Head { at: [0.0, 1.7, 0.0], turn: 0.0 };
        Self { ear: Ear::new(book()).unwrap(), post, speaker, head, frame: 0, most: 0, all: vec![] }
    }

    /// `phase` is where the shaft stands, in lengths of 8 turns.
    fn machine(&mut self, key: u64, kind: &str, at: Place, phase: f32, state: State) {
        let kind = book().find_kind(kind).unwrap();
        self.ear.machine(
            key,
            Some(Machine { kind, at, phase: phase * 8.0 / TURNS as f32, rate: 0.5 / TURNS as f32, state, level: 0 }),
        );
    }

    /// One picture, and the sound that belongs to it.
    fn frame(&mut self, walkers: &[Walker]) {
        self.ear.head(self.head);
        self.ear.walkers(walkers, 1.0 / FPS as f32);
        self.ear.look(f64::from(self.frame) / FPS, self.post.played());
        self.post.hand_over(&mut self.ear, self.head, Room::Open, Volumes::default());
        let from = self.all.len();
        self.all.resize(from + TICK * 2, 0.0);
        self.speaker.fill(&mut self.all[from..]);
        self.most = self.most.max(self.speaker.sounding());
        self.frame += 1;
    }

    fn seconds(&mut self, n: f64) {
        (0..(n * FPS) as u32).for_each(|_| self.frame(&[]));
    }

    /// 45 machines across, 7 m apart, of all kinds.
    fn factory(&mut self, count: u64) {
        let names: Vec<String> = book().kinds.iter().map(|k| k.name.clone()).collect();
        for n in 0..count {
            let at = [(n % 45) as f32 * 7.0 - 154.0, 1.0, (n / 45) as f32 * 7.0 - 154.0 + 3.0];
            self.machine(n, &names[n as usize % names.len()], at, n as f32 * 0.618 % 1.0, State::Running);
        }
    }

    fn mono(&self) -> Vec<f32> {
        self.all.chunks(2).map(|p| (p[0] + p[1]) * 0.5).collect()
    }
}

/// Loudness between two pitches, in decibels, for each twentieth of a second.
fn band(x: &[f32], low: f32, high: f32) -> Vec<f32> {
    let pass = |x: Vec<f32>, pitch: f32, high: bool| {
        // A usual filter of the second order.
        let w = std::f32::consts::TAU * pitch / RATE as f32;
        let (sin, cos) = w.sin_cos();
        let alpha = sin / std::f32::consts::SQRT_2;
        let edge = if high { 1.0 + cos } else { 1.0 - cos };
        let b = [edge / 2.0, if high { -edge } else { edge }, edge / 2.0].map(|b| b / (1.0 + alpha));
        let a = [-2.0 * cos, 1.0 - alpha].map(|a| a / (1.0 + alpha));
        let mut s = [0.0; 4];
        let step = |x: f32| {
            let y = b[0] * x + b[1] * s[0] + b[2] * s[1] - a[0] * s[2] - a[1] * s[3];
            s = [x, s[0], y, s[2]];
            y
        };
        x.into_iter().map(step).collect::<Vec<_>>()
    };
    let x = pass(pass(x.to_vec(), low, true), high, false);
    x.chunks(RATE / 20)
        .map(|p| 10.0 * (p.iter().map(|x| x * x).sum::<f32>() / p.len() as f32 + 1e-12).log10())
        .collect()
}

fn middle(mut x: Vec<f32>) -> f32 {
    x.sort_by(f32::total_cmp);
    x[x.len() / 2]
}

#[test]
fn every_machine_has_an_entry() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/data/machines");
    let (mut all, book) = (BTreeSet::new(), book());
    for file in std::fs::read_dir(folder).unwrap() {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
        let text: serde_json::Value = serde_json::from_str(&text).unwrap();
        for m in text.as_array().unwrap() {
            all.insert(m["id"].as_str().unwrap().to_owned());
            // Only what has nothing to do may be silent.
            let kind = book.find_kind(m["id"].as_str().unwrap()).map(|k| &book.kinds[k]);
            if ["crafter", "extractor", "generator", "power_storage"].contains(&m["kind"].as_str().unwrap()) {
                assert!(kind.is_some_and(|k| !k.silent()), "{} makes no sound", m["id"]);
            }
        }
    }
    let have: BTreeSet<String> = book.kinds.iter().map(|k| k.name.clone()).collect();
    assert_eq!(all, have);
    for (name, sound) in book.names() {
        for take in sound.takes.iter().map(|t| floats(t)) {
            assert!(take.iter().all(|x| x.is_finite() && x.abs() <= 0.95), "{name}");
            assert!(take.iter().any(|x| x.abs() > 0.003), "{name} is silent");
        }
    }
}

#[test]
fn at_most_48_sounds_with_2000_machines() {
    let mut y = Yard::new();
    y.factory(2000);
    y.ear.air(Air { wind: 0.6, trees: 0.5, night: 0.5, room: Room::Open, water: Some([10.0, 0.0, 5.0]) });
    let people: Vec<Walker> = (0..8)
        .map(|n| Walker {
            key: n,
            size: 1.0,
            at: [n as f32, 0.0, 5.0],
            ground: 0,
            in_air: false,
            armour: 1.0,
            own: n == 0,
            friend: false,
        })
        .collect();
    let clash = book().find("blade_clash").unwrap();
    for f in 0..600 {
        let people: Vec<Walker> =
            people.iter().map(|w| Walker { at: [w.at[0], 0.0, w.at[2] + f as f32 * 0.09], ..*w }).collect();
        y.ear.happen(clash, Some([3.0, 1.0, 3.0]), 1.0);
        y.frame(&people);
    }
    assert!(y.most > 30 && y.most <= 48, "{}", y.most);
    assert!(y.all.iter().all(|x| x.abs() <= 0.95));
}

/// The plan: the steps of an enemy 15 m away, at least 6 dB above the factory from 1 to 4 kHz.
#[test]
fn a_loud_factory_hides_no_enemy() {
    let runner = |f: u32| {
        let at = [-8.0 + f as f32 * 0.09, 0.0, 14.0];
        [Walker { key: 9, size: 1.0, at, ground: 5, in_air: false, armour: 0.0, own: false, friend: false }]
    };
    let mut both = Yard::new();
    both.factory(2000);
    both.seconds(2.0);
    let mut alone = Yard::new();
    alone.seconds(2.0);
    for f in 0..180 {
        both.frame(&runner(f));
        alone.frame(&runner(f));
    }
    let skip = 2 * RATE;
    let (both, alone) = (both.mono(), alone.mono());
    let rest: Vec<f32> = both[skip..].iter().zip(&alone[skip..]).map(|(b, a)| b - a).collect();
    let (steps, rest) = (band(&alone[skip..], 1000.0, 4000.0), band(&rest, 1000.0, 4000.0));
    let heard: Vec<f32> = steps
        .iter()
        .zip(&rest)
        // While a step sounds; the first one turns the factory down.
        .skip(10)
        .filter(|(s, _)| **s > steps.iter().copied().fold(-99.0, f32::max) - 8.0)
        .map(|(s, r)| s - r)
        .collect();
    let above = middle(heard.clone());
    assert!(heard.len() > 5 && above >= 6.0, "{above} dB, {heard:?}");
}

/// The hammer is heard when it lands: at 0.84 of its stroke, see motion.hlsl in unreal/Make.
#[test]
fn a_hammer_sounds_when_it_lands() {
    let mut y = Yard::new();
    // Two strokes in a turn of the shaft, one a second.
    y.machine(1, "mill", [0.0, 1.0, 4.0], 0.1, State::Running);
    let hammer = book().find("hammer").unwrap();
    let mut heard = vec![];
    for f in 0..300u32 {
        y.ear.look(f64::from(f) / FPS, u64::from(f) * TICK as u64);
        heard.extend(y.ear.strikes.drain(..).filter(|s| s.sound == hammer).map(|s| s.when as f64 / RATE as f64));
    }
    assert_eq!(heard.len(), 5, "{heard:?}");
    for when in heard {
        let turns = 0.1 * 8.0 + when * 0.5;
        let stroke = (turns * 2.0).rem_euclid(1.0);
        assert!((stroke - 0.84 * 2.0 % 1.0).abs() < 0.01, "{stroke}");
    }
}

#[test]
fn a_machine_that_stops_is_heard_and_later_silent() {
    let names = |y: &mut Yard, from: f64, to: f64| {
        let mut all = BTreeSet::new();
        for f in (from * 10.0) as u64..(to * 10.0) as u64 {
            y.ear.look(f as f64 / 10.0, f * RATE as u64 / 10);
            let strikes = y.ear.strikes.drain(..);
            all.extend(strikes.map(|s| s.sound));
        }
        let named =
            |n: &usize| ["waiting", "blocked", "creak", "no_power"].into_iter().find(|w| book().find(w) == Some(*n));
        all.iter().filter_map(named).collect::<BTreeSet<_>>()
    };
    let at = [0.0, 1.0, 6.0];
    for (state, first, later) in [
        (State::Blocked, vec!["blocked", "creak"], vec!["creak"]),
        (State::Waiting, vec!["waiting"], vec!["waiting"]),
        (State::NoPower, vec!["no_power"], vec![]),
    ] {
        let mut y = Yard::new();
        y.machine(1, "hearth", at, 0.0, State::Running);
        assert_eq!(names(&mut y, 0.0, 1.0).len(), 0);
        y.machine(1, "hearth", at, 0.0, state);
        assert_eq!(names(&mut y, 1.0, 12.0), first.into_iter().collect(), "{state:?}");
        assert_eq!(names(&mut y, 12.0, 60.0), later.into_iter().collect(), "{state:?}");
        assert_eq!(names(&mut y, 60.0, 605.0).len(), usize::from(state != State::NoPower));
        assert_eq!(names(&mut y, 605.0, 660.0).len(), 0, "it doesn't nag for ever");
    }
}

#[test]
fn sides_and_distance() {
    let loud = |at: Place, turn: f32| {
        let mut y = Yard::new();
        y.head.turn = turn;
        y.ear.happen(book().find("wall_wood").unwrap(), Some(at), 1.0);
        y.seconds(1.0);
        let side = |n: usize| y.all.iter().skip(n).step_by(2).map(|x| x * x).sum::<f32>();
        (side(0), side(1))
    };
    let (left, right) = loud([10.0, 1.7, 0.0], 0.0);
    assert!(right > left * 2.0, "east is right when looking north: {left} {right}");
    let (left, right) = loud([10.0, 1.7, 0.0], std::f32::consts::PI);
    assert!(left > right * 2.0);
    let far = loud([40.0, 1.7, 0.0], 0.0).1;
    assert!(far < right.max(left) / 10.0 && far > 0.0);
    assert!(loud([200.0, 1.7, 0.0], 0.0).0 < 1e-20, "nobody hears it there");
}

#[test]
fn the_same_again_is_the_same() {
    let sound = || {
        let mut y = Yard::new();
        y.factory(300);
        y.seconds(3.0);
        y.all
    };
    assert!(sound() == sound());
}

/// The game stands still, or tells nothing new: the sound card goes on.
#[test]
fn beds_go_on_and_strikes_dont_pile_up() {
    let mut y = Yard::new();
    y.factory(200);
    for f in 0..2000 {
        y.ear.look(f64::from(f) / FPS, y.post.played());
        y.post.hand_over(&mut y.ear, y.head, Room::Open, Volumes::default());
    }
    let mut out = vec![0.0; RATE * 2];
    y.speaker.fill(&mut out);
    assert!(y.speaker.sounding() <= 48);
    y.speaker.fill(&mut out);
    y.speaker.fill(&mut out);
    assert!(out.iter().any(|x| x.abs() > 1e-4));
}

/// How loud it is on the whole, in decibels.
fn loudness(x: &[f32]) -> f32 {
    10.0 * (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32 + 1e-12).log10()
}

/// Two hundred times the machines: denser, not louder.
#[test]
fn a_big_factory_is_no_noise() {
    let loud = |count: u64| {
        let mut y = Yard::new();
        y.head.at = [0.0, 1.7, 0.0];
        for n in 0..count {
            let across = (count as f32).sqrt().ceil() as u64;
            let place = |n: u64| (n as f32 - across as f32 / 2.0 + 0.5) * 8.0;
            let kind = ["hearth", "mill", "joiner_bench", "weaving_shed"][n as usize % 4];
            let at = [place(n % across), 1.5, place(n / across) + 2.0];
            y.machine(n, kind, at, n as f32 * 0.618 % 1.0, State::Running);
        }
        y.seconds(12.0);
        let x = y.mono();
        let x = &x[4 * RATE..];
        (loudness(x), middle(band(x, 2000.0, 6000.0)) - loudness(x))
    };
    let ((ten, _), (many, sharp)) = (loud(10), loud(2000));
    assert!(many < ten + 3.0, "10 machines {ten} dB, 2,000 machines {many} dB");
    // What tires ears lies between 2 and 6 kHz.
    assert!(sharp < -12.0, "{sharp} dB");
}

/// A chest takes no place among the machines that are heard, and hums in no murmur.
#[test]
fn a_silent_machine_is_not_there() {
    let sound = |chests: u64| {
        let mut y = Yard::new();
        (0..chests).for_each(|n| y.machine(100 + n, "chest", [n as f32 % 8.0, 1.0, 2.0], 0.0, State::Running));
        y.machine(1, "hearth", [0.0, 1.0, 20.0], 0.0, State::Running);
        y.seconds(4.0);
        y.all
    };
    assert!(sound(0) == sound(200));
}

/// Somebody at 8 m hears it in a full hall, in the range that small speakers play as well.
#[test]
fn a_blocked_machine_stands_out() {
    let hall = |state: State| {
        let mut y = Yard::new();
        y.factory(2000);
        y.machine(9000, "hearth", [5.0, 1.5, 6.0], 0.0, State::Running);
        y.seconds(5.0);
        let from = y.all.len() / 2;
        y.machine(9000, "hearth", [5.0, 1.5, 6.0], 0.0, state);
        y.seconds(0.5);
        let x = y.mono();
        band(&x[from..], 200.0, 3000.0).into_iter().fold(-99.0, f32::max)
    };
    let (with, without) = (hall(State::Blocked), hall(State::Running));
    assert!(with > without + 3.0, "{with} dB against {without} dB");
}

#[test]
fn a_power_cut_is_one_event() {
    let mut y = Yard::new();
    let all = |y: &mut Yard, state| (0..40).for_each(|n| y.machine(n, "mill", [n as f32 - 20.0, 1.0, 5.0], 0.0, state));
    let heard = |y: &mut Yard, from: u64, to: u64| {
        let mut names = std::collections::BTreeMap::new();
        for f in from..to {
            y.ear.look(f as f64 / 10.0, f * RATE as u64 / 10);
            for s in y.ear.strikes.drain(..) {
                for name in ["no_power", "blackout", "power_back"] {
                    if book().find(name) == Some(s.sound) {
                        *names.entry(name).or_insert(0) += 1;
                    }
                }
            }
        }
        names.into_iter().collect::<Vec<_>>()
    };
    all(&mut y, State::Running);
    assert_eq!(heard(&mut y, 0, 20), []);
    all(&mut y, State::NoPower);
    assert_eq!(heard(&mut y, 20, 60), [("blackout", 1)]);
    all(&mut y, State::Running);
    assert_eq!(heard(&mut y, 60, 90), [("power_back", 1)]);
    y.machine(3, "mill", [3.0, 1.0, 5.0], 0.0, State::NoPower);
    assert_eq!(heard(&mut y, 90, 120), [("no_power", 1)]);
}

/// Forty machines without goods don't tick like forty clocks.
#[test]
fn a_starved_line_does_not_nag() {
    let mut y = Yard::new();
    (0..40).for_each(|n| y.machine(n, "mill", [n as f32 - 20.0, 1.0, 5.0], 0.0, State::Running));
    y.ear.look(0.0, 0);
    (0..40).for_each(|n| y.machine(n, "mill", [n as f32 - 20.0, 1.0, 5.0], 0.0, State::Waiting));
    let tick = book().find("waiting").unwrap();
    let mut minutes = [0; 4];
    for f in 1..2400u64 {
        y.ear.look(f as f64 / 10.0, f * RATE as u64 / 10);
        minutes[f as usize / 600] += y.ear.strikes.drain(..).filter(|s| s.sound == tick).count();
    }
    assert!(minutes[0] > 60 && minutes[0] <= 200, "{minutes:?}");
    assert!(minutes[3] > 0 && minutes[3] <= 40, "{minutes:?}");
}

/// No blow is only a boom that small speakers don't play, and none sounds the same twice.
#[test]
fn blows_have_a_middle_and_vary() {
    let book = book();
    for (name, s) in book.names().filter(|(_, s)| s.reach > 0.0) {
        let looped = s.takes.len() == 1;
        let tells = ["step_", "hit_", "tool_", "wall_", "door_", "hammer", "press", "knock", "clunk", "blocked"];
        if looped || !tells.iter().any(|t| name.starts_with(t)) {
            continue;
        }
        for t in s.takes.iter().map(|t| floats(t)) {
            let part = |low, high| band(&t, low, high).into_iter().map(|d| 10f32.powf(d / 10.0)).sum::<f32>();
            let share = part(150.0, 12_000.0) / part(20.0, 12_000.0);
            assert!(share > 0.25, "{name}: {share} above 150 Hz");
        }
        let alike = |a: &[f32], b: &[f32]| {
            let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
            dot(a, b) / (dot(a, a) * dot(b, b)).sqrt()
        };
        for w in s.takes.windows(2) {
            assert!(alike(&floats(&w[0]), &floats(&w[1])) < 0.95, "{name} repeats itself");
        }
    }
}

/// The surroundings stay behind the factory, and no two regions sound the same.
#[test]
fn every_land_has_its_own_voice() {
    let regions = include_str!("../../../content/data/regions/all.json");
    let regions: serde_json::Value = serde_json::from_str(regions).unwrap();
    let wanted: Vec<&str> = std::iter::once("wild")
        .chain(regions.as_array().unwrap().iter().map(|r| r["id"].as_str().unwrap()))
        // The expedition places come after the regions.
        .chain(["abbey", "salt_mine", "kings_road"])
        // And after those, single places inside them.
        .chain(["inn", "toll_bridge", "writing_room", "winding_hall", "pump_room", "salt_cathedral", "drowned_gallery"])
        // Then the places of the big map.
        .chain(["town", "village", "ruin", "cave", "shrine"])
        .chain(["wreck", "watchtower", "old_workshop", "raid_camp", "visitor_gate"])
        .collect();
    assert_eq!(book().lands.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), wanted);
    let mut seen = BTreeSet::new();
    for (land, name) in wanted.iter().enumerate() {
        for night in [0.0, 1.0] {
            let mut y = Yard::new();
            y.ear.air(Air { wind: 0.4, trees: 0.5, night, room: Room::Open, water: None });
            y.ear.land(land);
            y.seconds(12.0);
            let x = y.mono();
            let loud = loudness(&x[RATE..]);
            assert!((-52.0..-28.0).contains(&loud), "{name} {night}: {loud} dB");
        }
        let mut own: Vec<usize> = book().lands[land].calls.iter().map(|c| c.sound).collect();
        own.extend(book().lands[land].beds.iter().map(|b| b.0));
        own.sort_unstable();
        assert!(seen.insert(own), "{name}");
    }
}

/// The five regions have much to hear by day and by night, each call now and then and from within its
/// reach, so that hours of it stay pleasant.
#[test]
fn the_regions_are_alive_and_not_crowded() {
    let book = book();
    for land in &book.lands[1..6] {
        for night in [false, true] {
            let other = |by: &&By| matches!(by, By::Day) && night || matches!(by, By::Night) && !night;
            let heard: Vec<_> = land.calls.iter().filter(|c| !c.by.iter().any(|b| other(&b))).collect();
            let kinds: BTreeSet<usize> = heard.iter().map(|c| c.sound).collect();
            let often: f32 = heard.iter().map(|c| c.a_minute).sum();
            assert!(kinds.len() >= 7, "{} night {night}: {} kinds", land.name, kinds.len());
            assert!((3.0..22.0).contains(&often), "{} night {night}: {often} a minute", land.name);
        }
        for c in &land.calls {
            let s = &book.sounds[c.sound];
            assert!(s.takes.len() >= 3 && s.rank == 6 && s.reach > c.far, "{}: a call of {}", land.name, c.sound);
        }
    }
}

/// Rain is heard outside, duller under a roof, and not in a cave.
/// Under snow the insects, frogs and summer birds are gone.
#[test]
fn winter_is_quieter_than_summer() {
    let night = |name: &str, snow: f32| {
        let mut y = Yard::new();
        y.ear.air(Air { wind: 0.1, trees: 0.3, night: 1.0, room: Room::Open, water: None });
        y.ear.land(book().lands.iter().position(|l| l.name == name).unwrap());
        y.ear.snow(snow);
        y.seconds(20.0);
        loudness(&y.mono()[RATE..])
    };
    for name in ["wild", "tar_marsh", "dyers_meadow"] {
        let (summer, winter) = (night(name, 0.0), night(name, 1.0));
        assert!(winter < summer - 2.0, "{name}: {summer} dB, under snow {winter} dB");
    }
}

#[test]
fn snow_falls_without_a_sound() {
    let hear = |rain: f32, snow: f32, room: Room| {
        let mut y = Yard::new();
        y.ear.air(Air { wind: 0.0, trees: 0.0, night: 0.0, room, water: None });
        y.ear.rain(rain);
        y.ear.snow(snow);
        y.seconds(6.0);
        loudness(&y.mono()[RATE..])
    };
    for room in [Room::Open, Room::Hall] {
        let (rain, snow, dry) = (hear(1.0, 0.0, room), hear(1.0, 1.0, room), hear(0.0, 1.0, room));
        assert!(rain > dry + 6.0 && (snow - dry).abs() < 1.0, "{room:?}: {rain} {snow} {dry}");
    }
}

#[test]
fn rain_falls_outside_and_on_the_roof() {
    // Loudness, and how much of it changes from one sample to the next: the share of the high tones.
    let hear = |rain: f32, room: Room| {
        let mut y = Yard::new();
        y.ear.air(Air { wind: 0.0, trees: 0.0, night: 0.0, room, water: None });
        y.ear.rain(rain);
        y.seconds(6.0);
        let x = &y.mono()[RATE..];
        let steps: Vec<f32> = x.windows(2).map(|w| w[1] - w[0]).collect();
        (loudness(x), loudness(&steps) - loudness(x))
    };
    let (dry, drizzle, hard) = (hear(0.0, Room::Open), hear(0.2, Room::Open), hear(1.0, Room::Open));
    let roof = hear(1.0, Room::Hall);
    assert!(drizzle.0 > dry.0 + 3.0 && hard.0 > drizzle.0 + 4.0, "{dry:?} {drizzle:?} {hard:?}");
    assert!(hard.0 < -26.0, "{hard:?}");
    assert!(roof.0 < hard.0 && roof.1 < hard.1 - 3.0, "{roof:?} {hard:?}");
    let caves = (hear(0.0, Room::Cave), hear(1.0, Room::Cave));
    assert!((caves.0 .0 - caves.1 .0).abs() < 0.1, "{caves:?}");
}

/// Music stays behind the yard, and a blow sends it away.
#[test]
fn music_keeps_out_of_the_way() {
    let level = |music: bool, fight: bool| {
        let mut y = Yard::new();
        let mut band = Band::new().unwrap();
        band.hurry();
        if music {
            y.speaker.band(band);
        }
        y.post.music(Mood { region: 1, stage: 3, ..Mood::default() }, 1.0);
        let clash = book().find("blade_clash").unwrap();
        for f in 0..20 * 60 {
            if fight && f % 60 == 0 && f < 900 {
                y.ear.happen(clash, Some([2.0, 1.0, 2.0]), 1.0);
            }
            y.frame(&[]);
        }
        let x = y.mono();
        // Between the last clash and the end of the eight seconds after it.
        loudness(&x[17 * RATE..])
    };
    assert!(level(false, false) < -100.0);
    assert!((-45.0..-25.0).contains(&level(true, false)), "{}", level(true, false));
    assert!(level(true, true) < level(true, false) - 20.0, "{}", level(true, true));
}

/// Each rare world event is announced from far away and has a bed while it lasts.
#[test]
fn rare_events_are_heard() {
    let book = book();
    for event in ["fair", "plague", "siege"] {
        let (call, bed) = (format!("event_{event}"), format!("event_{event}_bed"));
        for (name, reach, lowest) in [(&call, 600.0, -35.0), (&bed, 200.0, -48.0)] {
            let sound = &book.sounds[book.find(name).unwrap_or_else(|| panic!("no sound {name}"))];
            assert!(sound.reach >= reach, "{name}");
            let loud = band(&floats(&sound.takes[0]), 150.0, 12_000.0).into_iter().fold(-99.0, f32::max);
            assert!((lowest..-18.0).contains(&loud), "{name}: {loud} dB");
        }
        let mut y = Yard::new();
        y.ear.happen(book.find(&call).unwrap(), Some([300.0, 1.7, 0.0]), 1.0);
        y.seconds(6.0);
        assert!(y.all.iter().any(|x| x.abs() > 1e-4), "{call} is not heard at 300 m");
    }
}

/// Each fighting style: what the attacker does, the warning before impact, the hit, the block and the miss.
#[test]
fn every_fighting_style_can_be_heard() {
    let styles: [&[&str]; 5] = [
        &["fists_swing", "fists_warn", "hit_fist", "fists_block", "fists_miss"],
        &["bow_draw", "bow_loose", "arrow_flies", "hit_arrow", "arrow_on_shield", "arrow_miss"],
        &["crossbow_span", "crossbow_loose"],
        &[
            "alchemy_throw",
            "alchemy_fuse",
            "hit_flask",
            "alchemy_blocked",
            "alchemy_miss",
            "snare_set",
            "snare_creak",
            "hit_snare",
        ],
        &["sorcery_cast", "sorcery_warn", "hit_spell", "sorcery_broken", "sorcery_miss"],
    ];
    let book = book();
    for name in styles.into_iter().flatten() {
        let s = &book.sounds[book.find(name).unwrap_or_else(|| panic!("no sound {name}"))];
        assert!(s.reach > 0.0 && s.takes.len() >= 3, "{name}");
        for t in s.takes.iter().map(|t| floats(t)) {
            assert!(t.iter().all(|x| x.is_finite() && x.abs() <= 0.95), "{name}");
            // Audible on small speakers: its loudest moment in their range.
            let loudest = band(&t, 150.0, 12_000.0).into_iter().fold(-99.0, f32::max);
            assert!(loudest > -40.0, "{name}: {loudest} dB");
        }
        for (n, a) in s.takes.iter().enumerate() {
            assert!(s.takes[n + 1..].iter().all(|b| a != b), "{name} repeats itself");
        }
    }
}

/// Faster is busier and a little higher; a higher level is lower, more even, and iron instead of wood.
#[test]
fn speed_and_level_are_heard() {
    let strikes = |speed: f32, level: u8| {
        let mut y = Yard::new();
        let kind = book().find_kind("joiner_bench").unwrap();
        let rate = speed * 0.5 / TURNS as f32;
        let m = Machine { kind, at: [0.0, 1.0, 4.0], phase: 0.0, rate, state: State::Running, level };
        y.ear.machine(1, Some(m));
        let mut all = vec![];
        for f in 0..1200u32 {
            y.ear.look(f64::from(f) / FPS, u64::from(f) * TICK as u64);
            all.append(&mut y.ear.strikes);
        }
        all
    };
    let knock = |all: &[Strike], name: &str| {
        let sound = book().find(name).unwrap();
        let of: Vec<&Strike> = all.iter().filter(|s| s.sound == sound).collect();
        let pitch = middle(of.iter().map(|s| s.pitch).chain([0.0]).collect());
        (of.len(), pitch)
    };
    let (plain, fast, high) = (strikes(1.0, 0), strikes(2.5, 0), strikes(1.0, 3));
    assert!(fast.len() > plain.len() * 2);
    let up = knock(&fast, "knock").1 / knock(&plain, "knock").1;
    assert!((1.04..1.12).contains(&up), "{up}");
    assert_eq!((knock(&plain, "iron_knock").0, knock(&high, "knock").0), (0, 0));
    assert_eq!(knock(&high, "iron_knock").0, knock(&plain, "knock").0);
    let down = knock(&high, "iron_knock").1 / knock(&plain, "knock").1;
    assert!((0.89..0.96).contains(&down), "{down}");
}

/// A whole factory that is fast and upgraded is no louder than a new one.
#[test]
fn an_upgraded_factory_is_no_louder() {
    let loud = |speed: f32, level: u8| {
        let mut y = Yard::new();
        for n in 0..200u64 {
            let kind = book().find_kind(["hearth", "mill", "joiner_bench", "cooperage"][n as usize % 4]).unwrap();
            let at = [(n % 15) as f32 * 8.0 - 56.0, 1.5, (n / 15) as f32 * 8.0 - 50.0];
            let (phase, rate) = (n as f32 * 0.618 % 1.0, speed * 0.5 / TURNS as f32);
            y.ear.machine(n, Some(Machine { kind, at, phase, rate, state: State::Running, level }));
        }
        y.seconds(12.0);
        let x = y.mono();
        let x = &x[4 * RATE..];
        (loudness(x), middle(band(x, 2000.0, 6000.0)) - loudness(x))
    };
    let plain = loud(1.0, 0).0;
    for (speed, level) in [(2.5, 0), (1.0, 4), (3.0, 4)] {
        let (all, sharp) = loud(speed, level);
        assert!(all < plain + 1.5, "{speed} {level}: {all} dB against {plain} dB");
        assert!(sharp < -12.0, "{speed} {level}: {sharp} dB");
    }
}

/// Loudness of all takes in six bands against the whole, and how long they sound.
fn shape(name: &str) -> [f32; 7] {
    let book = book();
    let takes = &book.sounds[book.find(name).unwrap_or_else(|| panic!("no sound {name}"))].takes;
    let power = |x: &[f32], low, high| band(x, low, high).into_iter().map(|d| 10f32.powf(d / 10.0)).sum::<f32>();
    let edges = [60.0, 250.0, 700.0, 1500.0, 3000.0, 6000.0, 12_000.0];
    let mut out = [0.0; 7];
    for t in takes.iter().map(|t| floats(t)) {
        let whole = power(&t, 60.0, 12_000.0);
        for (n, e) in edges.windows(2).enumerate() {
            out[n] += (10.0 * (power(&t, e[0], e[1]) / whole).log10()).max(-24.0);
        }
        // Tens of milliseconds that are within 20 dB of the loudest.
        let parts: Vec<f32> = t.chunks(RATE / 100).map(|p| p.iter().map(|x| x * x).sum()).collect();
        let loudest = parts.iter().copied().fold(0.0, f32::max);
        out[6] += parts.iter().filter(|p| **p > loudest * 0.01).count() as f32;
    }
    out.map(|x| x / takes.len() as f32)
}

/// No two grounds sound alike: in one band at least 4 dB apart, or clearly shorter or longer.
#[test]
fn every_ground_has_its_own_step() {
    let mut names: Vec<String> = book().grounds.iter().map(|g| format!("step_{}", g.0)).collect();
    names.sort();
    names.dedup();
    let shapes: Vec<[f32; 7]> = names.iter().map(|n| shape(n)).collect();
    let mut alike = vec![];
    for a in 0..names.len() {
        assert!(book().sounds[book().find(&names[a]).unwrap()].takes.len() >= 6, "{}", names[a]);
        for b in a + 1..names.len() {
            let apart = (0..6).map(|n| (shapes[a][n] - shapes[b][n]).abs()).fold(0.0, f32::max);
            if apart < 4.0 && (shapes[a][6] - shapes[b][6]).abs() < 8.0 {
                alike.push(format!("{} {} {apart:.1}", names[a], names[b]));
            }
        }
    }
    let table: Vec<String> =
        names.iter().zip(&shapes).map(|(n, s)| format!("{n} {:?}", s.map(|x| x.round()))).collect();
    assert!(alike.is_empty(), "{alike:#?}\n{table:#?}");
}

/// What is heard of one walker who does `moves`: height, in the air; 1.6 m/s along the ground.
fn heard_of(ground: &str, armour: f32, moves: &[(f32, bool)]) -> Vec<(&'static str, Strike)> {
    let mut y = Yard::new();
    let ground = book().grounds.iter().position(|g| g.0 == ground).unwrap();
    let names: Vec<(String, usize)> = book().names().map(|(n, _)| (n.to_owned(), book().find(n).unwrap())).collect();
    for (f, &(height, in_air)) in moves.iter().enumerate() {
        let at = [f as f32 * 1.6 / FPS as f32, height, 4.0];
        let w = Walker { key: 1, size: 1.0, at, ground, in_air, armour, own: false, friend: false };
        y.ear.walkers(&[w], 1.0 / FPS as f32);
    }
    let name = |s: usize| -> &'static str { names.iter().find(|n| n.1 == s).unwrap().0.clone().leak() };
    y.ear.strikes.iter().map(|s| (name(s.sound), *s)).collect()
}

/// Somebody twelve times as large goes as many steps, over twelve times the way, and is heard so much farther.
#[test]
fn a_tall_body_makes_long_steps() {
    let steps = |size: f32| {
        let mut y = Yard::new();
        for f in 0..600 {
            let at = [f as f32 * 1.6 * size / FPS as f32, 0.0, 4.0];
            let w = Walker { key: 1, size, at, ground: 5, in_air: false, armour: 0.0, own: false, friend: false };
            y.ear.walkers(&[w], 1.0 / FPS as f32);
        }
        (y.ear.strikes.len(), y.ear.strikes[0].size)
    };
    let (small, tall) = (steps(1.0), steps(12.0));
    assert!(small.0 > 10 && small.0.abs_diff(tall.0) <= 2, "{small:?} {tall:?}");
    assert!((tall.1 / small.1 - 12.0).abs() < 0.1, "{small:?} {tall:?}");
}

/// In a land twelve times as large a tall player hears the bird as before, and a machine only a twelfth as far.
#[test]
fn everything_is_heard_at_its_size() {
    let loud = |scale: f32, sound: &str, size: Option<f32>, away: f32| {
        let mut y = Yard::new();
        y.ear.scale(scale);
        let (sound, at) = (book().find(sound).unwrap(), Some([away, 1.7, 0.0]));
        match size {
            Some(size) => y.ear.happen_as(sound, at, 1.0, size),
            None => y.ear.happen(sound, at, 1.0),
        }
        y.seconds(0.5);
        (y.all.iter().fold(0.0f32, |m, x| m.max(x.abs())), !y.ear.take_heard().is_empty())
    };
    for sound in ["raven", "tree_falls"] {
        let (usual, large) = (loud(1.0, sound, None, 20.0), loud(12.0, sound, None, 240.0));
        assert!(usual.0 > 0.0 && usual.1 && large.1 && (large.0 / usual.0 - 1.0).abs() < 0.01, "{usual:?} {large:?}");
    }
    // Built: as far in its own metres whatever the land, so nothing of it is left where the bird still sings.
    assert_eq!(loud(1.0, "hammer", None, 10.0), loud(12.0, "hammer", None, 10.0));
    let beyond = loud(12.0, "hammer", None, 240.0);
    // The filters leave a number too small to mean anything.
    assert!(beyond.0 < 1e-9 && !beyond.1, "{beyond:?}");
    // A small builder's axe beside a tall one's.
    assert!(loud(12.0, "tool_axe", Some(1.0), 100.0).0 < loud(12.0, "tool_axe", Some(12.0), 100.0).0);
}

#[test]
fn armour_weight_is_heard_in_steps() {
    let walked = [(0.0, false); 600];
    let mut before: Option<(f32, f32)> = None;
    for (armour, gear) in [(0.0, "armour_cloth"), (0.3, "armour_leather"), (0.65, "armour_mail"), (1.0, "armour_plate")]
    {
        let heard = heard_of("road", armour, &walked);
        assert!(heard.iter().all(|h| h.0 == "step_road" || h.0 == gear), "{gear}");
        let steps: Vec<&Strike> = heard.iter().filter(|h| h.0 == "step_road").map(|h| &h.1).collect();
        assert_eq!(heard.len(), steps.len() * 2);
        assert!(steps.windows(2).all(|w| w[0].take != w[1].take), "a take twice running");
        let mean = |of: fn(&Strike) -> f32| steps.iter().map(|s| of(s)).sum::<f32>() / steps.len() as f32;
        let now = (mean(|s| s.gain), mean(|s| s.pitch));
        if let Some(was) = before {
            assert!(now.0 > was.0 && now.1 < was.1, "{gear}: {now:?} after {was:?}");
        }
        before = Some(now);
    }
    let loud = |n: &str| {
        band(&floats(&book().sounds[book().find(n).unwrap()].takes[0]), 150.0, 12_000.0)
            .into_iter()
            .fold(-99.0, f32::max)
    };
    let all = ["armour_cloth", "armour_leather", "armour_mail", "armour_plate"];
    assert!(all.windows(2).all(|w| loud(w[0]) < loud(w[1])), "{:?}", all.map(loud));
    let (leather, mail) = (shape("armour_leather"), shape("armour_mail"));
    assert!((0..6).any(|n| (leather[n] - mail[n]).abs() > 8.0));
}

#[test]
fn jumping_landing_and_wading_are_heard() {
    // Standing, half a second up and down again.
    let mut jump = vec![(0.0, false); 2];
    jump.extend((1..30).map(|f| (0.04 * f.min(30 - f) as f32, true)));
    jump.push((0.0, false));
    let has = |heard: &[(&str, Strike)], n: &str| heard.iter().filter(|h| h.0 == n).count();
    for (ground, body) in [("stone", "land"), ("water", "land_water"), ("marsh", "land_water")] {
        let heard = heard_of(ground, 1.0, &jump);
        assert_eq!((has(&heard, "jump"), has(&heard, body)), (1, 1), "{ground}");
        assert_eq!(has(&heard, &format!("step_{ground}")), 1);
        assert_eq!(has(&heard, "armour_plate"), 2);
    }
    // A ledge walked off is no jump, and a bump of a moment no landing.
    let heard = heard_of("stone", 0.0, &[(1.0, false), (0.9, true), (0.8, false)]);
    assert!(heard.is_empty(), "{}", heard.len());
    let walked = [(0.0, false); 300];
    let wet = heard_of("water", 0.0, &walked);
    assert!(has(&wet, "wade") > 0 && has(&wet, "wade") == has(&wet, "step_water"));
    assert_eq!(has(&heard_of("road", 0.0, &walked), "wade"), 0);
}

fn floats(take: &[i16]) -> Vec<f32> {
    take.iter().map(|&x| ff_sound::value(x)).collect()
}

#[test]
fn a_roof_takes_the_birds_but_not_the_guests_of_the_inn() {
    let heard = |land, room| {
        let mut y = Yard::new();
        y.ear.air(Air { wind: 0.4, trees: 0.5, night: 0.0, room, water: None });
        y.ear.land(land);
        y.seconds(30.0);
        loudness(&y.mono()[RATE..])
    };
    let lands = &book().lands;
    let of = |name: &str| lands.iter().position(|l| l.name == name).unwrap();
    let wood = of("greatwood");
    assert!(heard(wood, Room::Hall) < heard(wood, Room::Open) - 6.0);
    assert!(heard(of("inn"), Room::Hall) > heard(of("inn"), Room::Open) - 2.0);
}
