//! The voice of an animal: a throat that buzzes or rasps, shaped by the mouth and nose it goes
//! through. Also the air out of doors, which throws a call back from trees and slopes.

use crate::{Dice, RATE};
use serde_json::Value;
use std::f32::consts::{PI, TAU};

/// Where the mouth rings: from a pitch to a pitch over one note, how wide, and how loud.
struct Formant {
    pitch: [f32; 2],
    wide: f32,
    loud: f32,
}

/// A resonator of two poles, as loud at its pitch whatever its width.
#[derive(Clone, Copy, Default)]
struct Ring {
    a: [f32; 3],
    past: [f32; 4],
}

impl Ring {
    fn set(&mut self, pitch: f32, wide: f32) {
        let r = (-PI * wide / RATE as f32).exp();
        self.a = [(1.0 - r * r) / 2.0, 2.0 * r * (TAU * pitch.min(0.45 * RATE as f32) / RATE as f32).cos(), -r * r];
    }

    fn step(&mut self, x: f32) -> f32 {
        let [x1, x2, y1, y2] = self.past;
        let y = self.a[0] * (x - x2) + self.a[1] * y1 + self.a[2] * y2;
        self.past = [x, x1, y, y1];
        y
    }
}

/// Takes the corner off a saw where it jumps, so that no false pitches ring along.
fn smooth(turn: f32, step: f32) -> f32 {
    if turn < step {
        let t = turn / step;
        t + t - t * t - 1.0
    } else if turn > 1.0 - step {
        let t = (turn - 1.0) / step;
        t * t + t + t + 1.0
    } else {
        0.0
    }
}

/// `throat`: notes `[start, seconds, first pitch, last pitch, loudness, middle pitch]`, the middle
/// one optional. `mouth`: `[pitch, width, loudness, pitch at the end]`. `rough`: how uneven one
/// beat of the throat is from the next. `sub`: every other beat weaker, as in a growl. `breath`:
/// noise with the voice. `shake`: the pitch trembles, `flutter`: the loudness, `[a second, share]`.
pub(crate) fn throat(layer: &Value, notes: &[Value], length: usize, dice: &mut Dice) -> Result<Vec<f32>, String> {
    let number = |key: &str, otherwise: f32| layer[key].as_f64().map_or(otherwise, |n| n as f32);
    let both = |key: &str| [0, 1].map(|n| layer[key][n].as_f64().unwrap_or(0.0) as f32);
    let (rough, sub, breath) = (number("rough", 0.02), number("sub", 0.0), number("breath", 0.1));
    let (detune, wander, skip) = (number("detune", 0.05), number("wander", 0.03), number("skip", 0.0));
    let (shake, flutter) = (both("shake"), both("flutter"));
    let mut mouth = vec![];
    for f in layer["mouth"].as_array().ok_or("a throat needs a mouth")? {
        let part = |n: usize| f[n].as_f64().map(|v| v as f32);
        let (Some(pitch), Some(wide), Some(loud)) = (part(0), part(1), part(2)) else {
            return Err("a formant is [pitch, width, loudness]".into());
        };
        mouth.push(Formant { pitch: [pitch, part(3).unwrap_or(pitch)], wide, loud });
    }
    // One animal, one size: the whole call a little higher or lower, mouth and all.
    let whole = dice.between(1.0 - detune, 1.0 + detune);
    let size = 1.0 + (whole - 1.0) * 0.6;
    let mut out = vec![0.0; length];
    for note in notes {
        let part = |n: usize| {
            note[n].as_f64().map(|v| v as f32).ok_or("a note is [start, seconds, pitch, pitch, loudness]")
        };
        let (start, lasts, first, last, amp) = (part(0)?, part(1)?, part(2)?, part(3)?, part(4)?);
        let middle = note[5].as_f64().map_or((first * last).sqrt(), |v| v as f32);
        let own = whole * dice.between(1.0 - wander, 1.0 + wander);
        if dice.share() < skip {
            continue;
        }
        let mut rings = vec![Ring::default(); mouth.len()];
        let (mut turn, mut beat, mut uneven, mut strong) = (0.0f32, 0u32, 1.0, 1.0);
        let phase = [dice.between(0.0, TAU), dice.between(0.0, TAU)];
        let (mut hiss, mut drift) = (0.0, 0.0f32);
        let from = (start * RATE as f32) as usize;
        for (i, x) in out.iter_mut().skip(from).enumerate().take((lasts * RATE as f32) as usize) {
            let t = i as f32 / RATE as f32;
            let share = t / lasts;
            if i % 64 == 0 {
                for (ring, f) in rings.iter_mut().zip(&mouth) {
                    ring.set((f.pitch[0] + (f.pitch[1] - f.pitch[0]) * share) * size, f.wide);
                }
            }
            drift += (dice.bell() - drift) * 0.002;
            let arch = if share < 0.5 {
                first * (middle / first).powf(share * 2.0)
            } else {
                middle * (last / middle).powf(share * 2.0 - 1.0)
            };
            let pitch = arch * own * uneven * (1.0 + shake[1] * (TAU * shake[0] * t + phase[0]).sin() + drift * 0.15);
            let step = (pitch / RATE as f32).min(0.3);
            turn += step;
            if turn >= 1.0 {
                turn -= 1.0;
                beat += 1;
                uneven = 1.0 + rough * 0.25 * dice.bell();
                let weak = if beat % 2 == 1 { 1.0 - sub } else { 1.0 };
                strong = weak * (1.0 + rough * 0.6 * dice.bell()).max(0.1);
            }
            // A saw, softened: the throat opens slowly and shuts fast.
            let saw = 2.0 * turn - 1.0 - smooth(turn, step);
            hiss += (dice.bell() - hiss) * 0.6;
            let source = saw * strong + breath * hiss * (0.6 + 0.4 * (TAU * turn).cos());
            let sung: f32 = rings.iter_mut().zip(&mouth).map(|(r, f)| f.loud * r.step(source)).sum();
            let shape = (t / (lasts * 0.12).min(0.12)).min(1.0) * ((1.0 - share) / 0.3).min(1.0);
            let trembles = 1.0 - flutter[1] * (0.5 + 0.5 * (TAU * flutter[0] * t + phase[1]).sin());
            *x += amp * shape * trembles * sung;
        }
    }
    Ok(out)
}

/// Out of doors a call comes back from trunks and slopes, later, duller and weaker.
pub(crate) fn air(all: &mut [f32], wet: f32, dice: &mut Dice) {
    let dry = all.to_vec();
    for n in 0..24 {
        let late = dice.between(0.02, 0.06) + 0.45 * dice.share().powi(2);
        let by = (late * RATE as f32) as usize;
        let loud = wet * 0.45 * (-late / 0.18).exp() * if n % 2 == 0 { 1.0 } else { -1.0 };
        // Far surfaces give back less of what is high.
        let (keep, mut dull) = ((-late / 0.3).exp() * 0.5, 0.0);
        for (out, x) in all.iter_mut().skip(by).zip(&dry) {
            dull += (x - dull) * keep;
            *out += loud * dull;
        }
    }
}
