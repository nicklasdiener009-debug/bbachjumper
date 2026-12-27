//! The world's hour: the team that is furthest with the great clock may turn it now and then, at the clock itself. Its
//! night or storm comes over everybody, itself included, and everybody hears the bell two minutes before.
//!
//! Numbers: `hour_*` in the balance data.

use crate::commands::Who;
use crate::World;
use ff_api::{Audience, Event, Refusal, TeamId};
use ff_base::{wire_struct, STEPS_PER_SECOND, STEPS_PER_TICK, TICKS_PER_SECOND};
use ff_weather::{Turned, Weather, DAY_TICKS};

/// No bell rings longer ahead than this, in seconds.
const MOST_BELL: u64 = 255;

wire_struct! {
    #[derive(Copy, Default)]
    pub struct Hour {
        pub turned: Turned,
        /// From this tick on it can be turned again.
        pub free: u64,
    }
}

impl World {
    /// The sky at a tick. An expedition has its own land and its own sky.
    pub(crate) fn sky(&self, tick: u64) -> Weather {
        self.hour.turned.at(0, tick)
    }

    pub(crate) fn darkness(&self) -> i32 {
        self.hour.turned.night(self.tick())
    }

    pub fn hour(&self) -> &Hour {
        &self.hour
    }

    /// The team that may turn the hour.
    pub fn leader(&self) -> Option<TeamId> {
        self.progress.leader(&self.content)
    }

    /// See `PlayerCommand::TurnHour`.
    pub(crate) fn turn_hour(&mut self, who: Who, storm: bool) -> Result<(), Refusal> {
        let house = self.map.great_clock_foundations().filter(|_| self.expedition.is_none());
        let house = house.ok_or(Refusal::NotPossibleHere {})?;
        if house.distance(who.pos) > self.number("hour_reach_mm", 5000) {
            return Err(Refusal::TooFar {});
        }
        if self.leader() != Some(who.team) {
            return Err(Refusal::NotYours {});
        }
        let now = self.tick();
        let seconds = self.number("hour_bell_seconds", 120).min(MOST_BELL);
        let begins = now + seconds * TICKS_PER_SECOND;
        let mut turned = self.hour.turned;
        if now < self.hour.free || !storm && turned.night(begins) > 0 {
            return Err(Refusal::Busy {}); // or it is night by then anyway
        }
        if storm {
            turned.storm = begins;
        } else {
            turned.call_night(begins);
        }
        self.hour = Hour { turned, free: now + self.number("hour_rest_seconds", 5760) * TICKS_PER_SECOND };
        let event = Event::HourTurned { by: who.team, storm, seconds: seconds as u8 };
        self.events.push((Audience::World {}, event));
        Ok(())
    }

    /// Of a save: whether it can be so. A shorter rest in today's balance counts at once.
    pub(crate) fn hour_fits(&mut self, step: u64) -> bool {
        let tick = step / STEPS_PER_TICK;
        let rest = self.number("hour_rest_seconds", 5760) * TICKS_PER_SECOND;
        let Hour { turned: t, free } = &mut self.hour;
        *free = (*free).min(tick + rest);
        let soon = tick + MOST_BELL * TICKS_PER_SECOND;
        t.run < DAY_TICKS && t.from <= soon && t.storm <= soon && t.ahead <= 1 << 46
    }
}

#[allow(dead_code)]
const _: () = assert!(STEPS_PER_SECOND == STEPS_PER_TICK * TICKS_PER_SECOND, "the sky goes by ticks");
