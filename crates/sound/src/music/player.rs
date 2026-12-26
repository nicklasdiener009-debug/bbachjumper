//! The instruments, and the notes that sound on them.

use super::PART;
use crate::tapes::{tapes, Tape, LIST};
use crate::RATE;
use serde_json::Value;
use std::f32::consts::TAU;

/// Notes that sound at once.
pub const VOICES: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Home = 0,
    Danger = 1,
    Raid = 2,
    /// Heard like a piece at home, but it does not fade with it.
    Cue = 3,
}

/// A recorded note, already at its exact pitch and at the loudness of all others.
pub(super) struct Take {
    pub note: f32,
    pub from: usize,
    pub length: usize,
    /// Held notes go on from here when they come to their end.
    pub again: Option<usize>,
}

pub(super) struct Instrument {
    #[cfg_attr(not(test), allow(dead_code))]
    pub name: String,
    pub takes: Vec<Take>,
    /// Which of the recordings.
    pub tape: usize,
    gain: f32,
    sides: [f32; 2],
    attack: f32,
    release: f32,
    dull: f32,
    /// Times a second, share of the pitch, and seconds until it begins.
    vibrato: [f32; 3],
}

#[derive(Clone, Copy)]
struct Voice {
    layer: Layer,
    instrument: usize,
    take: usize,
    /// Samples until it starts, then the place in the take.
    late: f32,
    at: f64,
    speed: f32,
    loud: f32,
    /// Seconds since its start, and when it is let go.
    age: f32,
    ends: f32,
    gain: f32,
    soft: f32,
    last: f32,
    /// How loud it was lately, and how much faster than usual it ends.
    level: f32,
    quick: f32,
}

pub struct Player {
    pub(super) tapes: &'static [Tape],
    pub(super) instruments: Vec<Instrument>,
    voices: [Option<Voice>; VOICES],
    /// Four filters one after the other for each side: the raid leaves room for footsteps.
    low: [[f32; 4]; 2],
    pub missed: u64,
}

impl Player {
    pub fn new() -> Result<Self, String> {
        let score: Value = serde_json::from_str(super::score::TEXT).map_err(|e| format!("music: {e}"))?;
        let list: Value = serde_json::from_str(LIST).map_err(|e| format!("instruments: {e}"))?;
        let tapes = tapes()?;
        let mut instruments = vec![];
        for (name, i) in score["instruments"].as_object().ok_or("music: no instruments")? {
            let number = |key: &str| i[key].as_f64().map(|n| n as f32).ok_or_else(|| format!("{name}: no {key}"));
            let of = i["take"].as_str().unwrap_or(name);
            let tape = tapes.iter().position(|t| t.name == of).ok_or_else(|| format!("no recording of {of}"))?;
            let mut takes = vec![];
            for t in list[of]["notes"].as_array().into_iter().flatten() {
                let place = |key: &str| t[key].as_u64().map(|n| n as usize);
                let (Some(from), Some(length), Some(note)) = (place("at"), place("length"), t["note"].as_f64()) else {
                    return Err(format!("{of}: a note without a place"));
                };
                let again = place("loop");
                if length < 1000
                    || from + length > tapes[tape].samples.len()
                    || again.is_some_and(|a| a + 1000 > length)
                {
                    return Err(format!("{of}: note {note} lies outside its recording"));
                }
                takes.push(Take { note: note as f32, from, length, again });
            }
            let shift = number("pan")?;
            let wave = |n: usize| i["vibrato"][n].as_f64().unwrap_or(0.0) as f32;
            let loud = list[of]["loud"].as_f64().unwrap_or(1.0) as f32;
            instruments.push(Instrument {
                name: name.clone(),
                takes,
                tape,
                gain: loud * 10f32.powf(number("level")? / 20.0),
                sides: [((1.0 - shift) / 2.0).sqrt(), ((1.0 + shift) / 2.0).sqrt()],
                attack: number("attack")?.max(0.001),
                release: number("release")?.max(0.01),
                dull: number("dull")?,
                vibrato: [wave(0), wave(1) / 1200.0 * std::f32::consts::LN_2, wave(2)],
            });
        }
        Ok(Self { tapes, instruments, voices: [None; VOICES], low: [[0.0; 4]; 2], missed: 0 })
    }

    pub fn sounding(&self) -> usize {
        self.voices.iter().flatten().count()
    }

    pub fn stop(&mut self, layer: Layer) {
        for v in &mut self.voices {
            v.take_if(|v| v.layer == layer);
        }
    }

    /// `late`: samples from the start of the next part. `tune`: it may not be missed.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        layer: Layer,
        instrument: usize,
        note: f32,
        seconds: f32,
        loud: f32,
        late: f32,
        tune: bool,
    ) {
        let i = &self.instruments[instrument];
        let near = |t: &Take| {
            let up = note - t.note;
            // Slowed down sounds more natural than sped up.
            if up > 0.0 {
                up * 1.5
            } else {
                -up
            }
        };
        let Some(take) = (0..i.takes.len()).min_by(|&a, &b| near(&i.takes[a]).total_cmp(&near(&i.takes[b]))) else {
            return;
        };
        if self.sounding() + 4 >= VOICES {
            // Makes room for the notes to come: the quietest one ends soon.
            let ringing = self.voices.iter_mut().flatten().filter(|v| v.age > 0.2 && v.quick == 1.0);
            if let Some(v) = ringing.min_by(|a, b| a.level.total_cmp(&b.level)) {
                (v.ends, v.quick) = (v.ends.min(v.age), 6.0);
            }
        }
        let free = self.voices.iter().position(Option::is_none).or_else(|| {
            // One that is ending already is hardly heard any more; a tune takes the quietest.
            let ending = self
                .voices
                .iter()
                .enumerate()
                .filter_map(|(n, v)| v.filter(|v| tune || v.age > v.ends).map(|v| (n, v)));
            ending
                .min_by(|a, b| a.1.level.total_cmp(&b.1.level))
                .filter(|(_, v)| tune || v.level < loud * i.gain * 0.05)
                .map(|(n, _)| n)
        });
        let Some(free) = free else {
            self.missed += 1;
            return;
        };
        let speed = 2f32.powf((note - i.takes[take].note) / 12.0) * self.tapes[i.tape].rate / RATE as f32;
        // Soft notes are duller too.
        let dull = i.dull * (0.55 + 0.45 * loud.min(1.3));
        self.voices[free] = Some(Voice {
            layer,
            instrument,
            take,
            late,
            at: 0.0,
            speed,
            loud,
            age: 0.0,
            ends: seconds,
            gain: 0.0,
            soft: 1.0 - (-TAU * dull / RATE as f32).exp(),
            last: 0.0,
            level: 0.0,
            quick: 1.0,
        });
    }

    /// `gains`: of the four layers. `far` is what the hall gets.
    pub fn add(&mut self, gains: [f32; 4], out: &mut [[f32; 2]; PART], far: &mut [f32; PART]) {
        const STEP: f32 = PART as f32 / RATE as f32;
        let mut raid = [[0.0f32; 2]; PART];
        for slot in &mut self.voices {
            let Some(v) = slot else { continue };
            if v.late >= PART as f32 {
                v.late -= PART as f32;
                continue;
            }
            let i = &self.instruments[v.instrument];
            let take = &i.takes[v.take];
            let samples = &self.tapes[i.tape].samples[take.from..take.from + take.length];
            v.age += STEP;
            let rise = (v.age / i.attack).min(1.0);
            let fall = if v.age > v.ends { (-(v.age - v.ends) * 3.0 * v.quick / i.release).exp() } else { 1.0 };
            let goal = v.loud * i.gain * rise * rise * (3.0 - 2.0 * rise) * fall * gains[v.layer as usize];
            let [often, wide, begins] = i.vibrato;
            let swing = ((v.age - begins) / 0.5).clamp(0.0, 1.0) * wide * (TAU * often * v.age).sin();
            let speed = f64::from(v.speed * (1.0 + swing));
            let slope = (goal - v.gain) / PART as f32;
            let clear = matches!(v.layer, Layer::Home | Layer::Cue);
            let to = if clear { &mut *out } else { &mut raid };
            let first = std::mem::take(&mut v.late) as usize;
            let mut over = false;
            for (n, pair) in to.iter_mut().enumerate() {
                v.gain += slope;
                if n < first {
                    continue;
                }
                let k = v.at as usize;
                let t = (v.at - k as f64) as f32;
                let read = |k: usize| match take.again {
                    Some(again) if k >= take.length => samples[again + (k - take.length) % (take.length - again)],
                    _ => samples.get(k).copied().unwrap_or(0.0),
                };
                let (a, b, c, d) = (if k == 0 { 0.0 } else { read(k - 1) }, read(k), read(k + 1), read(k + 2));
                // A smooth curve through four samples.
                let x = b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)));
                v.last += (x - v.last) * v.soft;
                let y = v.last * v.gain;
                v.level += (y.abs() - v.level) * 0.001;
                pair[0] += y * i.sides[0];
                pair[1] += y * i.sides[1];
                if clear {
                    far[n] += y;
                }
                v.at += speed;
                match take.again {
                    Some(again) if v.at >= (take.length + 1) as f64 => v.at -= (take.length - again) as f64,
                    None if v.at >= take.length as f64 => over = true,
                    _ => {}
                }
            }
            if over || fall < 0.006 {
                *slot = None;
            }
        }
        // Four times down from 600 Hz, so that nothing is left where steps are heard.
        const LOW: f32 = 0.0755;
        for (n, pair) in raid.iter().enumerate() {
            for side in 0..2 {
                let mut x = pair[side];
                for f in &mut self.low[side] {
                    *f += (x - *f) * LOW;
                    x = *f;
                }
                out[n][side] += x;
                far[n] += x * 0.5;
            }
        }
    }
}
