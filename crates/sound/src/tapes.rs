//! The recordings of instruments in `data/instruments/`: the music plays them, and signals ring with them.

use serde_json::Value;
use std::sync::OnceLock;

pub(crate) struct Tape {
    pub name: &'static str,
    pub samples: Vec<f32>,
    pub rate: f32,
}

/// Where each note of an instrument lies, and how loud it is.
pub(crate) const LIST: &str = include_str!("../data/instruments/list.json");

macro_rules! tapes {
    ($($name:literal),*) => { [$(($name, include_bytes!(concat!("../data/instruments/", $name, ".wav")) as &[u8])),*] };
}
const TAPES: [(&str, &[u8]); 12] = tapes!(
    "bell",
    "dulcimer",
    "fiddle",
    "frame_drum",
    "great_drum",
    "lute",
    "pipe",
    "psaltery",
    "recorder",
    "strings",
    "viol",
    "voices"
);

/// The samples of a plain wave file with one channel, and their rate.
fn wave(name: &'static str, bytes: &[u8]) -> Result<Tape, String> {
    let number = |at: usize| bytes.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let sound = bytes.get(44..).filter(|_| bytes.get(36..40) == Some(b"data") && number(20) == Some(0x1_0001));
    let sound = sound.ok_or_else(|| format!("{name}.wav: not 16 bits, one channel"))?;
    let samples = sound.chunks_exact(2).map(|b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect();
    Ok(Tape { name, samples, rate: number(24).unwrap_or(1) as f32 })
}

/// All of them, read once.
pub(crate) fn tapes() -> Result<&'static [Tape], String> {
    static READ: OnceLock<Result<Vec<Tape>, String>> = OnceLock::new();
    let read = READ.get_or_init(|| TAPES.into_iter().map(|(name, bytes)| wave(name, bytes)).collect());
    read.as_deref().map_err(Clone::clone)
}

/// An instrument plays one note, by its MIDI number, as long as `into` lasts. The nearest recorded
/// note is played faster or slower.
pub(crate) fn play(name: &str, note: f32, into: &mut [f32]) -> Result<(), String> {
    let list: Value = serde_json::from_str(LIST).map_err(|e| format!("instruments: {e}"))?;
    let tape = tapes()?.iter().find(|t| t.name == name).ok_or_else(|| format!("no recording of {name}"))?;
    let far = |n: &Value| (n["note"].as_f64().unwrap_or(0.0) as f32 - note).abs();
    let notes = list[name]["notes"].as_array().into_iter().flatten();
    let near = notes.min_by(|a, b| far(a).total_cmp(&far(b))).ok_or_else(|| format!("{name}: no notes"))?;
    let place = |key: &str| near[key].as_u64().map(|n| n as usize);
    let (Some(from), Some(length), Some(own)) = (place("at"), place("length"), near["note"].as_f64()) else {
        return Err(format!("{name}: a note without a place"));
    };
    let take = tape.samples.get(from..from + length).ok_or_else(|| format!("{name}: a note outside"))?;
    let step = f64::from(2f32.powf((note - own as f32) / 12.0) * tape.rate / crate::RATE as f32);
    for (i, out) in into.iter_mut().enumerate() {
        let at = i as f64 * step;
        let (n, share) = (at as usize, at.fract() as f32);
        let Some(pair) = take.get(n..n + 2) else { break };
        *out = pair[0] + (pair[1] - pair[0]) * share;
    }
    Ok(())
}
