//! Day, night and weather, worked out from the world's tick alone.
//!
//! Every player asks with the same tick and so sees the same rain at the same moment, also after joining
//! late: nothing of it is sent, and nothing is saved. Whole numbers only, so that it never differs between
//! computers. It decides nothing in the game; whoever wants rain to matter one day can ask here on the server.

mod day;
mod river;
mod spells;
mod turned;

pub use day::{tick_of, Light, DAWN, DUSK};
pub use river::River;
pub use spells::Kind;
pub(crate) use spells::SPELL as SPELL_TICKS;
pub use turned::{Turned, RUN_TICKS, STORM_TICKS};

use ff_base::TICKS_PER_SECOND;

/// A whole day and night. A starting value, 48 minutes.
pub const DAY_TICKS: u64 = 48 * 60 * TICKS_PER_SECOND;
/// What everything between nothing and all of it is counted in.
pub const ALL: i32 = 1000;
/// Angles are counted in hundredths of a degree.
pub const DEGREE: i32 = 100;

/// The sky at one moment. Shares go from 0 to [`ALL`], angles are hundredths of a degree, directions go
/// clockwise from north.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Weather {
    /// Minutes since midnight, 0 to 1439, and thousandths of the next one.
    pub minute: i32,
    pub minute_part: i32,
    /// Days since the world began.
    pub day: u32,
    pub light: Light,
    /// What the weather is becoming, for a text or a sound.
    pub kind: Kind,
    /// How much of the sky is covered.
    pub cloud: i32,
    pub rain: i32,
    pub fog: i32,
    pub wind: i32,
    /// Where the wind blows to.
    pub wind_to: i32,
    /// How wet the ground is: it gets wet in about a minute and dries in about six.
    pub wet: i32,
}

/// How far it is night: 0 by day, [`ALL`] in the night.
pub fn night(tick: u64) -> i32 {
    day::light(day::clock(tick).1).night
}

/// `seed` tells worlds apart that begin at the same moment, such as rounds on an extraction map.
pub fn at(seed: u64, tick: u64) -> Weather {
    sky(seed, tick, &Turned::default())
}

fn sky(seed: u64, tick: u64, turned: &Turned) -> Weather {
    let (day, clock) = day::clock(turned.sun(tick));
    let light = day::light(clock);
    let s = turned.stormy(tick, spells::at(seed, tick));
    Weather {
        minute: clock / ALL,
        minute_part: clock % ALL,
        day,
        light,
        kind: s.kind,
        cloud: s.cloud,
        rain: s.rain,
        fog: s.fog.max(spells::morning_mist(seed, day, clock)),
        wind: s.wind,
        wind_to: s.wind_to,
        wet: spells::wet(seed, tick, turned),
    }
}

/// From `a` to `b`, `part` of `whole` of the way.
fn between(a: i32, b: i32, part: i64, whole: i64) -> i32 {
    (i64::from(a) + (i64::from(b) - i64::from(a)) * part.clamp(0, whole) / whole) as i32
}

/// The same way, starting and arriving gently.
fn gently(a: i32, b: i32, part: i64, whole: i64) -> i32 {
    let x = part.clamp(0, whole) * 4096 / whole;
    between(a, b, x * x / 4096 * (3 * 4096 - 2 * x), 4096 * 4096)
}
