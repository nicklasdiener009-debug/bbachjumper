//! Makes samples from the text of a sound: struck bodies, ringing, noise, grains, creaking, calls. Recorded are the notes of instruments and some calls of animals.

use crate::recordings::RECORDINGS;
use crate::throat::{air, throat};
use crate::{tapes, Dice, RATE};
use serde_json::Value;
use std::f32::consts::TAU;

/// One layer after the other. A loop has no beginning: what goes over its end goes on at its start.
/// `take` counts the takes of one sound: the same beam or blade, struck somewhere else each time.
pub fn make(text: &Value, seed: u64, take: u64) -> Result<Vec<f32>, String> {
    let mut dice = Dice(seed.wrapping_add(take));
    let mut same = Dice(seed ^ 0x5eed_b0d7);
    let length = (number(text, "seconds", 0.0) * RATE as f32) as usize;
    if !(100..=RATE * 20).contains(&length) {
        return Err("a sound lasts between a moment and 20 seconds".into());
    }
    let looped = text["loop"] == true;
    let mut all = vec![0.0; length];
    for layer in text["layers"].as_array().ok_or("no layers")? {
        let mut one = vec![0.0; length];
        let start = (number(layer, "at", 0.0) * RATE as f32) as usize % length;
        let made = draw(layer, take, if looped { length } else { length - start }, looped, &mut dice, &mut same)?;
        for (i, x) in made.into_iter().enumerate() {
            one[(start + i) % length] += x;
        }
        let peak = one.iter().fold(1e-9, |p: f32, x| p.max(x.abs()));
        let amp = number(layer, "amp", 1.0) / peak;
        all.iter_mut().zip(one).for_each(|(a, x)| *a += x * amp);
    }
    if !looped {
        let wet = number(text, "air", 0.0);
        if wet > 0.0 {
            air(&mut all, wet, &mut same);
        }
        let end = (RATE / 80).min(length);
        for i in 0..end {
            all[length - 1 - i] *= i as f32 / end as f32;
        }
    }
    level(&mut all, number(text, "level", -20.0), looped);
    Ok(all)
}

/// Brings the loudest twentieth of a second, or a whole loop, to this many decibels.
fn level(all: &mut [f32], decibels: f32, looped: bool) {
    let mean = all.iter().sum::<f32>() / all.len() as f32;
    all.iter_mut().for_each(|x| *x -= mean);
    let part = if looped { all.len() } else { RATE / 20 };
    let power = |p: &[f32]| p.iter().map(|x| x * x).sum::<f32>() / part as f32;
    let loudest = all.chunks(part).map(power).fold(1e-12, f32::max).sqrt();
    let gain = 10f32.powf(decibels / 20.0) / loudest;
    // Bends the highest points round instead of cutting them off.
    all.iter_mut().for_each(|x| *x = 0.95 * (*x * gain / 0.95).tanh());
}

fn number(from: &Value, key: &str, otherwise: f32) -> f32 {
    from[key].as_f64().map_or(otherwise, |n| n as f32)
}

fn pair(from: &Value) -> Option<[f32; 2]> {
    Some([from[0].as_f64()? as f32, from[1].as_f64()? as f32])
}

fn draw(
    layer: &Value,
    take: u64,
    length: usize,
    looped: bool,
    dice: &mut Dice,
    same: &mut Dice,
) -> Result<Vec<f32>, String> {
    let time = |i: usize| i as f32 / RATE as f32;
    let decay = number(layer, "decay", 0.05);
    let attack = number(layer, "attack", 0.001);
    if let Some([low, high]) = pair(&layer["body"]) {
        return Ok(body(layer, [low, high], length, dice, same));
    }
    if let Some(notes) = layer["call"].as_array() {
        return call(layer, notes, length, dice);
    }
    if let Some(name) = layer["record"].as_str() {
        return recorded(name, take, length, dice);
    }
    if let Some(notes) = layer["throat"].as_array() {
        return throat(layer, notes, length, dice);
    }
    if let Some(instrument) = layer["play"].as_str() {
        return played(layer, instrument, length, dice);
    }
    if let Some(rings) = layer["ring"].as_array() {
        let mut out = vec![0.0; length];
        let detune = number(layer, "detune", 0.01);
        for ring in rings {
            let [pitch, lasts] = pair(ring).ok_or("a ring is [pitch, seconds, loudness]")?;
            let amp = ring[2].as_f64().unwrap_or(1.0) as f32;
            let (pitch, from) = (pitch * dice.between(1.0 - detune, 1.0 + detune), dice.between(0.0, TAU));
            for (i, x) in out.iter_mut().enumerate().take((lasts * 9.0 * RATE as f32) as usize) {
                let t = time(i);
                *x += amp * (t / attack).min(1.0) * (-t / lasts).exp() * (TAU * pitch * t + from).sin();
            }
        }
        return Ok(out);
    }
    if let Some([low, high]) = pair(&layer["noise"]) {
        let mut out: Vec<f32> = (0..length).map(|_| dice.bell()).collect();
        band(&mut out, |_| (low, high), looped);
        if looped {
            // Swells a whole number of times.
            let (times, depth) = pair(&layer["swell"]).map_or((0.0, 0.0), |s| (s[0].round(), s[1]));
            let from = dice.between(0.0, TAU);
            // Three of them together, or it would breathe like a machine.
            let more = [dice.between(0.0, TAU), dice.between(0.0, TAU)];
            for (i, x) in out.iter_mut().enumerate() {
                let turn = TAU * i as f32 / length as f32;
                let wave = 0.5 * (turn * times + from).sin()
                    + 0.3 * (turn * (times + 2.0) + more[0]).sin()
                    + 0.2 * (turn * (times * 2.0 + 1.0) + more[1]).sin();
                *x *= 1.0 - depth * (0.5 + 0.5 * wave);
            }
        } else {
            out.iter_mut().enumerate().for_each(|(i, x)| *x *= (time(i) / attack).min(1.0) * (-time(i) / decay).exp());
        }
        return Ok(out);
    }
    if let Some(count) = layer["grains"].as_u64() {
        let [low, high] = pair(&layer["pitch"]).ok_or("grains need a pitch")?;
        let (around, spread) = (number(layer, "around", 0.0), number(layer, "spread", 0.05));
        // Bubbles rise in pitch while they sound; a crackling fire comes in bursts.
        let (rise, burst) = (number(layer, "rise", 0.0), number(layer, "burst", 0.0));
        let (mut out, mut last) = (vec![0.0; length], 0.0);
        for _ in 0..count {
            let mut when = if looped { dice.share() * time(length) } else { (around + spread * dice.bell()).abs() };
            if dice.share() < burst {
                when = (last + 0.09 * dice.share().powi(2)) % time(length);
            }
            last = when;
            let pitch = low * (high / low).powf(dice.share());
            let (amp, from, first) = (dice.share().powi(3), dice.between(0.0, TAU), (when * RATE as f32) as usize);
            for i in 0..(decay * 8.0 * RATE as f32) as usize {
                let at = first + i;
                if at >= length && !looped {
                    break;
                }
                let t = time(i);
                out[at % length] += amp
                    * (t / 0.0003).min(1.0)
                    * (-t / decay).exp()
                    * (TAU * pitch * t * (1.0 + rise * t / decay) + from).sin();
            }
        }
        return Ok(out);
    }
    // Something heavy through the air: a band of noise that rises and falls.
    if let Some([low, high]) = pair(&layer["whoosh"]) {
        let (peak, width) = (number(layer, "peak", 0.2), number(layer, "width", 0.08));
        let near = |i: usize| (-((time(i) - peak) / width).powi(2)).exp();
        let mut out: Vec<f32> = (0..length).map(|_| dice.bell()).collect();
        band(
            &mut out,
            |i| {
                let middle = low + (high - low) * near(i);
                (middle * 0.7, middle * 1.4)
            },
            false,
        );
        out.iter_mut().enumerate().for_each(|(i, x)| *x *= near(i));
        return Ok(out);
    }
    // Wood or iron that sticks and slips: small knocks, faster or slower towards the end.
    if let Some([first, last]) = pair(&layer["creak"]) {
        let [low, high] = pair(&layer["band"]).unwrap_or([250.0, 1400.0]);
        let lasts = number(layer, "lasts", 0.7);
        // A short one is made short, and ends before a loop does.
        let whole = ((lasts + 0.1) * RATE as f32) as usize;
        let looped = looped && whole >= length;
        let (mut out, mut turn) = (vec![0.0; length.min(whole)], 0.0);
        for (i, x) in out.iter_mut().enumerate().take((lasts * RATE as f32) as usize) {
            let share = time(i) / lasts;
            let pitch = (first + (last - first) * share) * (1.0 + 0.2 * (TAU * 3.1 * time(i)).sin());
            turn += pitch / RATE as f32;
            if turn >= 1.0 {
                turn -= 1.0;
                *x = dice.between(0.6, 1.0) * (share * std::f32::consts::PI).sin().max(0.0).powf(1.5);
            }
        }
        band(&mut out, |_| (low, high), looped);
        return Ok(out);
    }
    Err(format!("a layer of no known kind: {layer}"))
}

/// Something struck: many pitches at once, the high ones gone first. What it is made of lies in
/// `loss`: how fast it falls silent, per second, and how much faster per 1,000 Hz. Iron hardly
/// loses, wood does, earth at once. `contact`: milliseconds that the blow touches it; a soft blow is
/// dull. The pitches belong to the thing and stay, how loud each is changes with every blow.
fn body(layer: &Value, [low, high]: [f32; 2], length: usize, dice: &mut Dice, same: &mut Dice) -> Vec<f32> {
    let count = layer["modes"].as_u64().unwrap_or(40).clamp(1, 200) as usize;
    let [loss, more] = pair(&layer["loss"]).unwrap_or([22.0, 30.0]);
    let (tilt, contact) = (number(layer, "tilt", 0.7), number(layer, "contact", 0.3) / 1000.0);
    let contact = contact * dice.between(0.8, 1.25);
    let mut out = vec![0.0; length];
    for n in 0..count {
        let place = (n as f32 + same.share()) / count as f32;
        let pitch = low * (high / low).powf(place);
        let soft = (-(pitch * contact * 1.6).powi(2)).exp();
        let amp = (pitch / low).powf(-tilt) * same.between(0.35, 1.0) * dice.between(0.25, 1.0) * soft;
        let rate = loss + more * pitch / 1000.0;
        let turn = f64::from(std::f32::consts::TAU * pitch / RATE as f32);
        let shrink = (-f64::from(rate) / RATE as f64).exp();
        // Each one from the two samples before it, which is much quicker than a sine.
        let (keep, back) = (2.0 * shrink * turn.cos(), shrink * shrink);
        let sign = if dice.share() < 0.5 { -1.0 } else { 1.0 };
        let (mut a, mut b) = (0.0, -f64::from(amp) * sign * turn.sin() / shrink);
        for x in out.iter_mut().take((9.0 / rate * RATE as f32) as usize) {
            *x += a as f32;
            (a, b) = (keep * a - back * b, a);
        }
    }
    out
}

/// A recorded call, never quite as fast as the time before.
fn recorded(name: &str, take: u64, length: usize, dice: &mut Dice) -> Result<Vec<f32>, String> {
    let takes = RECORDINGS.iter().find(|r| r.0 == name).ok_or_else(|| format!("no recording of {name}"))?.1;
    let bytes = takes[take as usize % takes.len()];
    let samples =
        bytes.get(44..).filter(|_| bytes.get(36..40) == Some(b"data")).ok_or("a recording is a plain wave")?;
    let value = |n: usize| samples.get(2 * n..2 * n + 2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0);
    // Recorded at half the rate of the mixer.
    let step = 0.5 * f64::from(dice.between(0.97, 1.03));
    let mut out = vec![0.0; length];
    for (i, x) in out.iter_mut().enumerate() {
        let at = i as f64 * step;
        let (n, share) = (at as usize, at.fract() as f32);
        let (Some(a), Some(b)) = (value(n), value(n + 1)) else { break };
        *x = a + (b - a) * share;
    }
    Ok(out)
}

/// An instrument plays `notes`, each `[MIDI number, start, loudness]`, and each dies away after
/// `decay` seconds as if a hand were laid on it.
fn played(layer: &Value, instrument: &str, length: usize, dice: &mut Dice) -> Result<Vec<f32>, String> {
    let (decay, detune) = (number(layer, "decay", 1.0), number(layer, "detune", 0.002));
    let mut out = vec![0.0; length];
    for note in layer["notes"].as_array().ok_or("an instrument needs notes")? {
        let part = |n: usize| note[n].as_f64().map(|v| v as f32).ok_or("a note is [number, start, loudness]");
        let (pitch, start, amp) = (part(0)?, part(1)?, part(2)?);
        let from = ((start * RATE as f32) as usize).min(length);
        let mut one = vec![0.0; length - from];
        // A few cents of chance: no two takes are alike.
        let cents = 12.0 * dice.between(1.0 - detune, 1.0 + detune).log2();
        tapes::play(instrument, pitch + cents, &mut one)?;
        for (i, (x, y)) in out[from..].iter_mut().zip(one).enumerate() {
            *x += amp * y * (-(i as f32 / RATE as f32) / decay).exp();
        }
    }
    Ok(out)
}

/// A call of an animal, a horn, a whistle in the wind: notes that glide,
/// `[start, seconds, first pitch, last pitch, loudness]`. `voice`: loudness of the overtones; `skip`
/// and `wander` make every take another song.
fn call(layer: &Value, notes: &[Value], length: usize, dice: &mut Dice) -> Result<Vec<f32>, String> {
    let voice: Vec<f32> =
        layer["voice"].as_array().into_iter().flatten().filter_map(|v| Some(v.as_f64()? as f32)).collect();
    let (rough, shake) = (number(layer, "rough", 0.0), pair(&layer["shake"]).unwrap_or([0.0, 0.0]));
    let detune = number(layer, "detune", 0.03);
    let (skip, wander) = (number(layer, "skip", 0.0), number(layer, "wander", 0.0));
    // A bird's note rolls and rattles, each in its own way: `[slowest, fastest, share of the pitch]`.
    let trill = [0, 1, 2].map(|n| layer["trill"][n].as_f64().unwrap_or(0.0) as f32);
    let whole = dice.between(1.0 - detune, 1.0 + detune);
    let mut out = vec![0.0; length];
    for note in notes {
        let part =
            |n: usize| note[n].as_f64().map(|v| v as f32).ok_or("a note is [start, seconds, pitch, pitch, loudness]");
        let (start, lasts, first, last, amp) = (part(0)?, part(1)?, part(2)?, part(3)?, part(4)?);
        let own = whole * dice.between(1.0 - wander, 1.0 + wander);
        if dice.share() < skip {
            continue;
        }
        let (mut turn, mut breath) = (0.0, 0.0);
        // Some notes stay clear.
        let rolls = if trill[2] > 0.0 && dice.share() < 0.75 {
            [dice.between(trill[0], trill[1]), trill[2] * dice.between(0.4, 1.0)]
        } else {
            [0.0, 0.0]
        };
        let from = (start * RATE as f32) as usize;
        for (i, x) in out.iter_mut().skip(from).enumerate().take((lasts * RATE as f32) as usize) {
            let t = i as f32 / RATE as f32;
            let share = t / lasts;
            breath += (dice.bell() - breath) * 0.02;
            let roll = (TAU * rolls[0] * t).sin();
            let wave = 1.0 + shake[1] * (TAU * shake[0] * t).sin() + rough * breath + rolls[1] * roll;
            turn = (turn + first * (last / first).powf(share) * own * wave / RATE as f32).fract();
            let shape = (share / 0.15).min(1.0) * ((1.0 - share) / 0.35).min(1.0);
            let mut y = (TAU * turn).sin();
            for (n, v) in voice.iter().enumerate() {
                y += v * (TAU * turn * (n + 2) as f32).sin();
            }
            let pulse = 1.0 - 4.0 * rolls[1].min(0.15) * (1.0 + roll);
            *x += amp * shape * shape * pulse * y * (1.0 + rough * 4.0 * breath);
        }
    }
    Ok(out)
}

/// Lets through what lies between two pitches, which may move.
fn band(x: &mut [f32], edges: impl Fn(usize) -> (f32, f32), looped: bool) {
    let (mut low, mut high) = (Filter::default(), Filter::default());
    // A loop goes round once before it counts, so that its end fits its start.
    for round in 0..=usize::from(looped) {
        let last = round == usize::from(looped);
        for (i, x) in x.iter_mut().enumerate() {
            if i % 32 == 0 {
                let (l, h) = edges(i);
                low.set(l);
                high.set(h);
            }
            let y = high.step(low.step(*x).1).0;
            if last {
                *x = y;
            }
        }
    }
}

/// A state variable filter: gives what lies below and above its pitch.
#[derive(Clone, Copy, Default)]
struct Filter {
    g: f32,
    a: [f32; 2],
}

impl Filter {
    fn set(&mut self, pitch: f32) {
        self.g = (std::f32::consts::PI * (pitch / RATE as f32).clamp(0.0001, 0.47)).tan();
    }

    fn step(&mut self, x: f32) -> (f32, f32) {
        let k = std::f32::consts::SQRT_2;
        let h = (x - (k + self.g) * self.a[0] - self.a[1]) / (1.0 + self.g * (self.g + k));
        let b = self.g * h + self.a[0];
        let l = self.g * b + self.a[1];
        self.a = [self.g * h + b, self.g * b + l];
        (l, h)
    }
}
