//! The world's hour, turned by hand: a night that comes early, or a storm. It is a few numbers that all share, so the
//! sky still follows from the tick for everybody.

use crate::{day, spells, Kind, Weather, ALL, DAY_TICKS};
use ff_base::{wire_struct, TICKS_PER_SECOND};

/// So long the sun runs until it is night.
pub const RUN_TICKS: u64 = 40 * TICKS_PER_SECOND;
/// So long a called storm lasts, with its coming up and its going.
pub const STORM_TICKS: u64 = 10 * 60 * TICKS_PER_SECOND;
const COMES: u64 = 60 * TICKS_PER_SECOND;
const GOES: u64 = 2 * COMES;
/// The hour that an early night begins with, in thousandths of minutes.
const NIGHT: i32 = 22 * 60 * ALL;

wire_struct! {
    #[derive(Copy, Default)]
    pub struct Turned {
        /// So many ticks the sun has gained by all that is over.
        pub ahead: u64,
        /// So many more it gains from this tick on, within `RUN_TICKS`.
        pub run: u64,
        pub from: u64,
        /// When the last called storm comes up; 0 is never.
        pub storm: u64,
    }
}

impl Turned {
    /// The tick that the sun goes by.
    pub fn sun(&self, tick: u64) -> u64 {
        let gone = tick.saturating_sub(self.from).min(RUN_TICKS);
        tick.saturating_add(self.ahead).saturating_add(self.run.min(DAY_TICKS) * gone / RUN_TICKS)
    }

    /// How far it is night, see [`crate::night`].
    pub fn night(&self, tick: u64) -> i32 {
        crate::night(self.sun(tick))
    }

    pub fn at(&self, seed: u64, tick: u64) -> Weather {
        crate::sky(seed, tick, self)
    }

    /// Lets the sun run from this tick on until it is night.
    pub fn call_night(&mut self, from: u64) {
        self.ahead = self.sun(u64::MAX / 4).saturating_sub(u64::MAX / 4);
        let now = self.ahead.saturating_add(from) % DAY_TICKS;
        self.run = (day::tick_of(NIGHT) + DAY_TICKS - now) % DAY_TICKS;
        self.from = from;
    }

    pub fn storms(&self, tick: u64) -> bool {
        self.storm > 0 && (self.storm..self.storm.saturating_add(STORM_TICKS)).contains(&tick)
    }

    /// What the called storm makes of the weather there is.
    pub(crate) fn stormy(&self, tick: u64, is: spells::Spell) -> spells::Spell {
        if !self.storms(tick) {
            return is;
        }
        let gone = tick - self.storm;
        let (part, whole) = match STORM_TICKS - gone {
            left if left < GOES => (left, GOES),
            _ => (gone.min(COMES), COMES),
        };
        let mix = |a: i32, b: i32| crate::gently(a, a.max(b), part as i64, whole as i64);
        spells::Spell {
            kind: Kind::Storm,
            cloud: mix(is.cloud, ALL),
            rain: mix(is.rain, 900),
            fog: mix(is.fog, 250),
            wind: mix(is.wind, 900),
            wind_to: is.wind_to,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_called_night_comes_soon_and_the_days_go_on_from_there() {
        let mut t = Turned::default();
        for (n, from) in [5000, 5000 + 2 * DAY_TICKS, 11_111 + 5 * DAY_TICKS].into_iter().enumerate() {
            let before = t;
            t.call_night(from);
            // Nothing jumps, and it never runs back.
            (0..from + 100).step_by(997).chain([from]).filter(|x| *x <= from && *x + 9000 > from).for_each(|x| {
                assert_eq!(t.sun(x), before.sun(x), "{n}");
            });
            for x in from..from + 2 * RUN_TICKS {
                assert!(t.sun(x) < t.sun(x + 1) && t.sun(x + 1) - t.sun(x) <= DAY_TICKS / RUN_TICKS + 2);
            }
            assert_eq!(t.night(from + RUN_TICKS), ALL);
            assert_eq!(t.at(0, from + RUN_TICKS).minute / 60, 22);
        }
    }

    #[test]
    fn a_called_storm_comes_up_and_passes_and_leaves_the_ground_wet() {
        let t = Turned { storm: 9000, ..Turned::default() };
        let (calm, wild) = (t.at(0, 8999), t.at(0, 9000 + 2 * COMES));
        assert!(calm.rain == 0 && calm.kind == Kind::Fair);
        assert!(wild.rain >= 900 && wild.wind >= 900 && wild.kind == Kind::Storm && wild.wet > 0, "{wild:?}");
        assert_eq!(t.at(0, 9000 + STORM_TICKS).rain, crate::at(0, 9000 + STORM_TICKS).rain);
        assert!(t.at(0, 9000 + STORM_TICKS).wet > crate::at(0, 9000 + STORM_TICKS).wet);
        for x in 8990..9000 + STORM_TICKS + 10 {
            let (a, b) = (t.at(0, x), t.at(0, x + 1));
            assert!((a.rain - b.rain).abs() < 40 && (a.wind - b.wind).abs() < 40, "{x}");
        }
    }

    #[test]
    fn without_a_turn_it_is_the_sky_of_the_tick() {
        for x in (0..3 * DAY_TICKS).step_by(4001) {
            assert_eq!(Turned::default().at(3, x), crate::at(3, x));
        }
    }
}
