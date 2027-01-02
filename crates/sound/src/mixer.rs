//! Places the sounds around the head and mixes them to stereo. Runs on the sound card's thread, so
//! it never waits, and takes no memory once it runs.

use crate::book::{value, Book, Group, Sound};
use crate::music::{Band, Mood};
use crate::{apart, Place, RATE};
use std::sync::Arc;

/// Strikes that sound at once: 16 of the factory, 14 of people, 4 of the surroundings and menus.
pub const STRIKES: usize = 34;
/// Beds that sound at once.
pub const BEDS: usize = 14;
const LIMITS: [usize; 4] = [16, 14, 2, 2];
/// Samples between two looks at where things are.
const STEP: usize = 64;
/// Within this many metres a sound is as loud as it gets.
const NEAR: f32 = 2.5;
/// The same for steps, armour, fights and what a stopped machine says: they lose less on the way than in the open air, so that
/// a factory hides nobody.
const NEAR_PEOPLE: f32 = 6.0;
/// Seconds that sound needs from one ear to the other.
const HEAD: f32 = 0.000_62;
/// Of everything together, before the loudest moments are held down.
const LOUDER: f32 = 2.5;
/// What the ranks 1 to 3 leave of the rest: 12 dB less.
const DUCKED: f32 = 0.25;
/// And of its high part, where steps are heard: a one-pole filter at 700 Hz.
const DULLED: f32 = 0.09;
/// The music against everything else: it stays behind a yard that works.
const MUSIC: f32 = 0.4;
/// Seconds without a blow until music may play again.
const FIGHT: u64 = 8;
/// A machine that stops makes this hole in the noise of the others.
const HOLE: f32 = 0.55;
/// The factory as a whole, before [`LOUDER`]: what goes over this is held back. A yard of ten
/// machines stays below it, a hall of two hundred gets denser and not louder.
const CALM: f32 = 0.0125;
/// Of what goes over it, this share of the decibels is taken away.
const PRESSED: f32 = 0.75;
/// Seconds that it looks back, so that single blows keep their weight.
const SLOW: f32 = 2.0;

#[derive(Clone, Copy, Debug)]
pub struct Strike {
    pub sound: usize,
    pub take: usize,
    /// On the count of samples of [`Mixer::played`]. In the past: now.
    pub when: u64,
    /// `None`: not in the world, or the player's own.
    pub at: Option<Place>,
    pub gain: f32,
    pub pitch: f32,
    /// Stretches how far it is heard.
    pub reach: f32,
    /// How large what sounds is beside what is built: all its distances count in metres of its own.
    pub size: f32,
    /// Turns the rest down, if its rank says so.
    pub warns: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bed {
    pub sound: usize,
    pub at: Option<Place>,
    pub gain: f32,
    pub pitch: f32,
    /// As that of a [`Strike`].
    pub size: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Head {
    pub at: Place,
    pub turn: f32,
}

/// The echo around the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum Room {
    #[default]
    Open = 0,
    Hall = 1,
    Cave = 2,
}

/// 0 to 1 each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volumes {
    pub all: f32,
    pub people: f32,
    pub factory: f32,
    pub around: f32,
    pub menus: f32,
}

impl Default for Volumes {
    fn default() -> Self {
        Self { all: 1.0, people: 1.0, factory: 1.0, around: 1.0, menus: 1.0 }
    }
}

impl Volumes {
    fn of(&self, group: Group) -> f32 {
        let [people, factory, around, menus] = [self.people, self.factory, self.around, self.menus];
        [people, factory, around, menus][group as usize]
    }
}

/// How one ear hears one voice.
#[derive(Clone, Copy, Default)]
struct Side {
    gain: f32,
    /// Share of each new sample; the lower, the duller.
    clear: f32,
    late: f32,
    last: f32,
}

#[derive(Clone, Copy)]
struct Voice {
    strike: Strike,
    /// Samples into the take.
    at: f64,
    sides: [Side; 2],
    fresh: bool,
}

#[derive(Clone, Copy)]
struct Floor {
    bed: Bed,
    /// What it moves to: 0 when nobody wants it any more.
    goal: f32,
    gain: f32,
    at: f64,
    sides: [Side; 2],
    fresh: bool,
}

pub struct Mixer {
    book: Arc<Book>,
    strikes: Vec<Voice>,
    beds: Vec<Floor>,
    head: Head,
    volumes: Volumes,
    /// What is left of the factory and the surroundings while something of more weight sounds.
    ducked: f32,
    warned: u64,
    /// The same for a machine that stops.
    hole: f32,
    told: u64,
    /// Loudness of the factory in the last seconds, squared, and what is left of it.
    noise: f32,
    calm: f32,
    band: Option<Band>,
    mood: Mood,
    music: f32,
    /// The last blow of a fight is long enough ago from this sample on.
    peace: u64,
    echo: Echo,
    /// Holds loud moments down.
    held: f32,
    played: u64,
}

impl Mixer {
    pub fn new(book: Arc<Book>) -> Self {
        Self {
            book,
            strikes: Vec::with_capacity(STRIKES),
            beds: Vec::with_capacity(BEDS),
            head: Head::default(),
            volumes: Volumes::default(),
            ducked: 1.0,
            warned: 0,
            hole: 1.0,
            told: 0,
            noise: 0.0,
            calm: 1.0,
            band: None,
            mood: Mood::default(),
            music: 1.0,
            peace: 0,
            echo: Echo::new(),
            held: 1.0,
            played: 0,
        }
    }

    /// Samples played so far, for each ear.
    pub fn played(&self) -> u64 {
        self.played
    }

    /// Sounds that are playing now.
    pub fn sounding(&self) -> usize {
        self.strikes.len() + self.beds.len()
    }

    pub fn head(&mut self, head: Head) {
        self.head = head;
    }

    pub fn volumes(&mut self, to: Volumes) {
        self.volumes = to;
    }

    /// Without it there is no music.
    pub fn band(&mut self, band: Band) {
        self.band = Some(band);
    }

    /// What the music goes by, and its volume, 0 to 1.
    pub fn mood(&mut self, mood: Mood, volume: f32) {
        (self.mood, self.music) = (mood, volume);
    }

    pub fn room(&mut self, room: Room) {
        self.echo.room = room;
    }

    pub fn strike(&mut self, new: Strike) {
        let Some(sound) = self.book.sounds.get(new.sound) else { return };
        if new.take >= sound.takes.len() || !(new.gain > 0.0 && new.pitch > 0.0) {
            return;
        }
        let group = sound.group;
        let same = |v: &Voice| self.book.sounds[v.strike.sound].group == group;
        if self.strikes.iter().filter(|v| same(v)).count() >= LIMITS[group as usize] {
            // The quietest of its group makes room, or it is the new one itself.
            let loud = |s: &Strike| s.gain * self.weight(s.at, s.size, carries(&self.book.sounds[s.sound], s.reach));
            let left = |v: &Voice| {
                let take = &self.book.sounds[v.strike.sound].takes[v.strike.take];
                1.0 - (v.at / take.len() as f64) as f32
            };
            let all = self.strikes.iter().enumerate().filter(|(_, v)| same(v));
            let quietest = all.map(|(i, v)| (i, loud(&v.strike) * left(v))).min_by(|a, b| a.1.total_cmp(&b.1));
            match quietest {
                Some((i, least)) if least < loud(&new) => self.strikes.swap_remove(i),
                _ => return,
            };
        }
        self.strikes.push(Voice { strike: new, at: 0.0, sides: Default::default(), fresh: true });
    }

    /// All beds that should sound from now on. One that did so already goes on without a gap.
    pub fn beds(&mut self, wanted: &[Bed]) {
        self.beds.iter_mut().for_each(|f| f.goal = 0.0);
        for w in wanted {
            if let Some(f) = self.beds.iter_mut().find(|f| f.bed.sound == w.sound) {
                (f.bed, f.goal) = (*w, w.gain);
            } else if self.beds.len() < BEDS && self.book.sounds.get(w.sound).is_some() {
                // They start at different places, or all would swell together.
                let length = self.book.sounds[w.sound].takes[0].len();
                let at = (w.sound * 7919 % length) as f64;
                let sides = Default::default();
                self.beds.push(Floor { bed: *w, goal: w.gain, gain: 0.0, at, sides, fresh: true });
            }
        }
    }

    /// How much of a sound is left at its distance.
    fn weight(&self, at: Option<Place>, size: f32, reach: (f32, f32)) -> f32 {
        at.map_or(1.0, |at| fades(apart(at, self.head.at) / size, reach))
    }

    /// Fills left and right in turn.
    pub fn fill(&mut self, out: &mut [f32]) {
        for part in out.chunks_mut(STEP * 2) {
            self.step(part);
        }
    }

    fn step(&mut self, out: &mut [f32]) {
        let frames = out.len() / 2;
        out.fill(0.0);
        let mut far = [0.0; STEP];
        let book = Arc::clone(&self.book);
        let (head, now) = (self.head, self.played);

        for v in &self.strikes {
            let s = &book.sounds[v.strike.sound];
            let heard = self.weight(v.strike.at, v.strike.size, carries(s, v.strike.reach)) > 0.03;
            if s.fight && v.strike.when <= now && heard {
                self.peace = now + FIGHT * RATE as u64;
            }
            if v.strike.warns && s.rank <= 3 && v.strike.when <= now && heard {
                self.warned = now + RATE as u64 / 3;
            }
            if s.group == Group::Factory
                && s.rank == 4
                && v.strike.when <= now
                && v.at < f64::from(RATE as u32)
                && heard
            {
                self.told = now + RATE as u64 / 4;
            }
        }
        let goal = if now < self.warned { DUCKED } else { 1.0 };
        // Down in a moment, up again in a second.
        let pace = if goal < self.ducked { 0.02 } else { 0.35 };
        self.ducked += (goal - self.ducked) * (1.0 - (-(frames as f32) / (pace * RATE as f32)).exp());
        let goal = if now < self.told { HOLE } else { 1.0 };
        let pace = if goal < self.hole { 0.04 } else { 0.5 };
        self.hole += (goal - self.hole) * (1.0 - (-(frames as f32) / (pace * RATE as f32)).exp());
        let (volumes, ducked, held) = (self.volumes, self.ducked, self.hole * self.calm);
        // Loudness, and the most that is left of the high part.
        let turned = |group: Group, rank: u8| match group {
            // A machine that stops is always heard.
            Group::Factory if rank <= 4 => (volumes.of(group), 1.0),
            Group::Factory | Group::Around => {
                let left = (ducked - DUCKED) / (1.0 - DUCKED);
                let held = if group == Group::Factory { held } else { 1.0 };
                (volumes.of(group) * ducked * held, DULLED + (1.0 - DULLED) * left * left)
            }
            _ => (volumes.of(group), 1.0),
        };
        // The factory by itself, as loud as it would be if nothing held it back.
        let mut factory = 0.0;
        let undone = 1.0 / (volumes.factory * ducked * held).max(1e-3);

        for v in &mut self.strikes {
            let Strike { when, at, size, .. } = v.strike;
            let from = when.saturating_sub(now) as usize;
            if from >= frames {
                continue;
            }
            let s = &book.sounds[v.strike.sound];
            let to = places(&head, (at, size), carries(s, v.strike.reach), v.strike.gain, turned(s.group, s.rank));
            if s.group == Group::Factory && s.rank > 4 {
                let take = &s.takes[v.strike.take];
                factory += power(take, v.at, frames) * (to[0].gain.powi(2) + to[1].gain.powi(2)) * 0.5;
            }
            if v.fresh {
                (v.sides, v.fresh) = (to, false);
            }
            let take = &s.takes[v.strike.take];
            run(take, false, &mut v.at, v.strike.pitch, &mut v.sides, &to, &mut out[from * 2..], &mut far[from..]);
        }
        let ended = |v: &Voice| {
            v.strike.when <= now && v.at >= (book.sounds[v.strike.sound].takes[v.strike.take].len() + 64) as f64
        };
        self.strikes.retain(|v| !ended(v));

        for f in &mut self.beds {
            f.gain += (f.goal - f.gain) * (1.0 - (-(frames as f32) / (0.25 * RATE as f32)).exp());
            let s = &book.sounds[f.bed.sound];
            let to = places(&head, (f.bed.at, f.bed.size), carries(s, 1.0), f.gain, turned(s.group, s.rank));
            if s.group == Group::Factory && s.rank > 4 {
                factory += power(&s.takes[0], f.at, frames) * (to[0].gain.powi(2) + to[1].gain.powi(2)) * 0.5;
            }
            if f.fresh {
                (f.sides, f.fresh) = (to, false);
            }
            run(&s.takes[0], true, &mut f.at, f.bed.pitch, &mut f.sides, &to, out, &mut far);
        }
        self.beds.retain(|f| f.goal > 0.0 || f.gain > 0.001);

        let share = 1.0 - (-(frames as f32) / (SLOW * RATE as f32)).exp();
        self.noise += (factory * undone * undone - self.noise) * share;
        let over = self.noise.sqrt() / CALM;
        self.calm = if over > 1.0 { over.powf(-PRESSED) } else { 1.0 };

        self.echo.add(&far[..frames], out);
        if let Some(band) = &mut self.band {
            band.mood(Mood { silent: self.mood.silent || now < self.peace, ..self.mood });
            band.add(out, MUSIC * self.music * ducked);
        }
        let all = self.volumes.all * LOUDER;
        for pair in out.chunks_exact_mut(2) {
            let peak = pair[0].abs().max(pair[1].abs()) * all;
            let wanted = if peak > 0.9 { 0.9 / peak } else { 1.0 };
            self.held = if wanted < self.held { wanted } else { self.held + (wanted - self.held) * 0.0002 };
            pair.iter_mut().for_each(|x| *x *= all * self.held);
        }
        self.played += frames as u64;
    }
}

/// Squared loudness of the part that comes next; every fourth sample says enough.
fn power(take: &[i16], at: f64, frames: usize) -> f32 {
    let part = take.iter().skip(at as usize).take(frames).step_by(4);
    part.map(|&x| value(x) * value(x)).sum::<f32>() / (frames as f32 / 4.0)
}

/// How far it is heard, and up to where it is as loud as it gets.
fn carries(sound: &Sound, stretch: f32) -> (f32, f32) {
    // People and alarms, and machines that stop.
    let told = sound.rank <= if sound.group == Group::Factory { 4 } else { 2 };
    (sound.reach * stretch, if told { NEAR_PEOPLE } else { NEAR })
}

fn fades(distance: f32, (reach, near): (f32, f32)) -> f32 {
    if reach <= 0.0 {
        return 1.0;
    }
    let edge = (1.0 - distance / reach).clamp(0.0, 1.0);
    // Falls as in the open air, and is gone where the plan says that nobody hears it any more.
    near / distance.max(near) * (edge * 3.0).min(1.0)
}

fn places(
    head: &Head,
    (at, size): (Option<Place>, f32),
    reach: (f32, f32),
    gain: f32,
    (turned, most): (f32, f32),
) -> [Side; 2] {
    let gain = gain * turned;
    let Some(at) = at else {
        return [Side { gain, clear: most, late: 0.0, last: 0.0 }; 2];
    };
    let away = apart(at, head.at) / size;
    let gain = gain * fades(away, reach);
    let (sin, cos) = head.turn.sin_cos();
    let (x, z) = ((at[0] - head.at[0]) / size, (at[2] - head.at[2]) / size);
    // Things at the feet or right here come from everywhere.
    let near = (away / 0.8).min(1.0);
    let right = (x * cos - z * sin) / away.max(0.01) * near;
    let ahead = (x * sin + z * cos) / away.max(0.01) * near;
    // Air takes the high part first, and the head shadows it from behind.
    let pitch = 18_000.0 / (1.0 + away / 35.0) * (1.0 + 0.35 * ahead.min(0.0));
    [-right, right].map(|to| {
        let shadow = (-to).max(0.0);
        let pitch = pitch * (1.0 - 0.72 * shadow);
        Side {
            gain: gain * (1.0 - 0.45 * shadow) * (0.85 + 0.15 * to),
            clear: (1.0 - (-std::f32::consts::TAU * pitch / RATE as f32).exp()).min(most),
            late: shadow * HEAD * RATE as f32,
            last: 0.0,
        }
    })
}

/// Plays on from `at`, and moves both sides to where they should be by the end of this part.
#[allow(clippy::too_many_arguments)]
fn run(
    take: &[i16],
    looped: bool,
    at: &mut f64,
    pitch: f32,
    sides: &mut [Side; 2],
    to: &[Side; 2],
    out: &mut [f32],
    far: &mut [f32],
) {
    let frames = out.len() / 2;
    let length = take.len() as f64;
    let read = |place: f64| {
        let place = if looped { place.rem_euclid(length) } else { place };
        if place < 0.0 {
            return 0.0;
        }
        let i = place as usize;
        let next = if looped && i + 1 >= take.len() { 0 } else { i + 1 };
        let (a, b) = (take.get(i).map_or(0.0, |&x| value(x)), take.get(next).map_or(0.0, |&x| value(x)));
        a + (b - a) * (place - i as f64) as f32
    };
    let share = 1.0 / frames as f32;
    let steps = [0, 1].map(|n| {
        let (s, t) = (&sides[n], &to[n]);
        [(t.gain - s.gain) * share, (t.clear - s.clear) * share, (t.late - s.late) * share]
    });
    for (pair, far) in out.chunks_exact_mut(2).zip(far) {
        for n in 0..2 {
            let s = &mut sides[n];
            s.gain += steps[n][0];
            s.clear += steps[n][1];
            s.late += steps[n][2];
            let x = read(*at - f64::from(s.late));
            s.last += (x - s.last) * s.clear;
            let y = s.last * s.gain;
            pair[n] += y;
            *far += y * 0.5;
        }
        *at += f64::from(pitch);
    }
    if looped {
        *at = at.rem_euclid(length);
    }
}

/// Four delays that feed each other.
struct Echo {
    room: Room,
    lines: [Vec<f32>; 4],
    at: [usize; 4],
    dull: [f32; 4],
    wet: f32,
}

impl Echo {
    const LENGTHS: [usize; 4] = [2311, 3109, 4177, 5483];

    fn new() -> Self {
        let lines = Self::LENGTHS.map(|n| vec![0.0; n]);
        Self { room: Room::Open, lines, at: [0; 4], dull: [0.0; 4], wet: 0.0 }
    }

    fn add(&mut self, from: &[f32], out: &mut [f32]) {
        // Loudness, how much stays per round, how much of the high part stays.
        let (wet, stays, clear) = match self.room {
            Room::Open => (0.05, 0.62, 0.25),
            Room::Hall => (0.16, 0.78, 0.45),
            Room::Cave => (0.30, 0.90, 0.35),
        };
        for (x, pair) in from.iter().zip(out.chunks_exact_mut(2)) {
            self.wet += (wet - self.wet) * 0.0001;
            let mut y = [0.0; 4];
            for (n, y) in y.iter_mut().enumerate() {
                self.dull[n] += (self.lines[n][self.at[n]] - self.dull[n]) * clear;
                *y = self.dull[n];
            }
            let half = (y[0] + y[1] + y[2] + y[3]) * 0.5;
            for (n, y) in y.iter().enumerate() {
                // The tiny number keeps silence from becoming slow to compute.
                self.lines[n][self.at[n]] = x + (y - half) * stays + 1e-18;
                self.at[n] = (self.at[n] + 1) % self.lines[n].len();
            }
            pair[0] += (y[0] + y[2]) * self.wet;
            pair[1] += (y[1] + y[3]) * self.wet;
        }
    }
}
