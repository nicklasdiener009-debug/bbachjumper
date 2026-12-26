//! What a player hears. No engine in here: the engine gives in what is around the player, and plays
//! the finished stereo stream.
//!
//! - [`Book`]: every sound as text (`data/`), made into samples by [`synth`] when the game starts.
//! - [`Ear`]: decides, once a picture, what is heard: strikes, beds, their places.
//! - [`desk`]: carries that to the sound card's thread without letting it wait.
//! - [`Mixer`]: runs on the sound card's thread, places them around the head and mixes.
//! - [`Band`]: the music, played from the score in `data/music.json`.
//!
//! Places are x east, y up, z north in metres; turns go clockwise from north, as in `ff-drawing`.

mod book;
mod desk;
mod ear;
mod lanes;
mod mixer;
mod music;
mod recordings;
mod synth;
mod tapes;
mod throat;

pub use book::{value, Book, By, Call, Group, Kind, Land, Sound};
pub use desk::{desk, Post, Speaker};
pub use ear::{Air, Ear, Machine, State, Walker, TURNS};
pub use lanes::{Lane, LANES};
pub use mixer::{Bed, Head, Mixer, Room, Strike, Volumes, BEDS, STRIKES};
pub use music::{Band, Heard, Mood, VOICES};

/// Samples per second.
pub const RATE: usize = 48_000;

pub type Place = [f32; 3];

fn apart(a: Place, b: Place) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// Reproducible chance.
#[derive(Clone)]
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 0 to 1.
    fn share(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.share()
    }

    /// Bell-shaped, about -3 to 3.
    fn bell(&mut self) -> f32 {
        (0..6).map(|_| self.share()).sum::<f32>() * 1.414 - 4.243
    }
}
