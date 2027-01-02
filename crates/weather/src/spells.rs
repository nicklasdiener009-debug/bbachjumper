//! What the weather is. Time is cut into spells; each has its own kind, and blends into the next.

use crate::{between, gently, ALL, DAY_TICKS, DEGREE};
use ff_base::{Rng, TICKS_PER_SECOND};

const MINUTE: u64 = 60 * TICKS_PER_SECOND;
pub(crate) const SPELL: u64 = 8 * MINUTE;
/// At its end, while the next one comes up.
const CHANGE: u64 = 2 * MINUTE;
/// So many spells at the start of a world are fair.
const FAIR_START: u64 = 2;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u32)]
pub enum Kind {
    Fair = 0,
    Cloudy = 1,
    Mist = 2,
    Rain = 3,
    Storm = 4,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Spell {
    pub kind: Kind,
    pub cloud: i32,
    pub rain: i32,
    pub fog: i32,
    pub wind: i32,
    pub wind_to: i32,
}

/// Of 100 spells so many are of this kind; then the least and the most of cloud, rain, fog and wind.
/// Hard wind takes trees and heavy rain brings rocks down (`crates/world/src/falls.rs`); the rest is looks.
type Row = (Kind, u64, [(i32, i32); 4]);
const KINDS: [Row; 5] = [
    (Kind::Fair, 48, [(100, 350), (0, 0), (0, 0), (100, 450)]),
    (Kind::Cloudy, 27, [(550, 850), (0, 0), (0, 100), (250, 650)]),
    (Kind::Mist, 8, [(500, 800), (0, 0), (450, 700), (0, 100)]),
    (Kind::Rain, 13, [(850, 1000), (300, 650), (100, 300), (250, 600)]),
    (Kind::Storm, 4, [(1000, 1000), (800, 1000), (200, 350), (750, 1000)]),
];

fn dice(seed: u64, purpose: &str, number: u64) -> Rng {
    Rng::new(seed ^ number.wrapping_mul(0x9e37_79b9_7f4a_7c15), purpose)
}

fn drawn(seed: u64, number: u64) -> Kind {
    if number < FAIR_START {
        return Kind::Fair;
    }
    let mut left = dice(seed, "weather kind", number).below(100);
    for (kind, share, _) in KINDS {
        if left < share {
            return kind;
        }
        left -= share;
    }
    Kind::Fair
}

fn spell(seed: u64, number: u64) -> Spell {
    let mut kind = drawn(seed, number);
    // Never a long wet afternoon: after rain it clears.
    if kind >= Kind::Rain && number > 0 && drawn(seed, number - 1) >= Kind::Rain {
        kind = Kind::Cloudy;
    }
    let mut dice = dice(seed, "weather spell", number);
    let mut pick = |(low, high): (i32, i32)| low + dice.below((high - low + 1) as u64) as i32;
    let [cloud, rain, fog, wind] = KINDS[kind as usize].2.map(&mut pick);
    // Mostly out of the west.
    Spell { kind, cloud, rain, fog, wind, wind_to: pick((30 * DEGREE, 150 * DEGREE)) }
}

pub(crate) fn at(seed: u64, tick: u64) -> Spell {
    let (number, part) = (tick / SPELL, tick % SPELL);
    let now = spell(seed, number);
    if part < SPELL - CHANGE {
        return now;
    }
    let next = spell(seed, number + 1);
    let (gone, whole) = ((part - (SPELL - CHANGE)) as i64, CHANGE as i64);
    let mix = |a, b| gently(a, b, gone, whole);
    Spell {
        kind: next.kind,
        cloud: mix(now.cloud, next.cloud),
        // Clouds come before rain, and rain stops before they go.
        rain: if next.rain > now.rain {
            gently(now.rain, next.rain, gone - whole / 2, whole / 2)
        } else {
            gently(now.rain, next.rain, gone, whole / 2)
        },
        fog: mix(now.fog, next.fog),
        wind: mix(now.wind, next.wind),
        wind_to: mix(now.wind_to, next.wind_to),
    }
}

/// Two mornings in three have mist in the low places, thickest at sunrise and gone by nine.
pub(crate) fn morning_mist(seed: u64, day: u32, clock: i32) -> i32 {
    // The first morning is half over when the world begins.
    if day == 0 || dice(seed, "weather mist", day.into()).below(3) == 2 {
        return 0;
    }
    let hour = |h: i32, quarter: i32| i64::from(clock - (h * 60 + quarter * 15) * ALL);
    let span = |quarters: i64| quarters * 15 * i64::from(ALL);
    if hour(5, 2) < 0 {
        gently(0, 550, hour(3, 0), span(10))
    } else {
        gently(550, 0, hour(6, 2), span(10))
    }
}

/// Follows the rain of the last minutes. What was before them no longer matters, because it dries in less.
pub(crate) fn wet(seed: u64, tick: u64, turned: &crate::Turned) -> i32 {
    const STEP: u64 = 10 * TICKS_PER_SECOND;
    const STEPS: u64 = 48;
    const WETTER: i32 = 160;
    const DRIER: i32 = 28;
    let follow = |is: i32, step: u64| {
        let to = (turned.stormy(step * STEP, at(seed, step * STEP)).rain * 2).min(ALL);
        if to > is {
            (is + WETTER).min(to)
        } else {
            (is - DRIER).max(to)
        }
    };
    let last = tick / STEP;
    let before = (last.saturating_sub(STEPS)..last).fold(0, follow);
    between(before, follow(before, last), (tick % STEP) as i64, STEP as i64)
}

#[allow(dead_code)]
const _: () = assert!(DAY_TICKS.is_multiple_of(SPELL), "a day is a whole number of spells");
