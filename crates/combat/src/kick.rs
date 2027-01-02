//! Kicks and the shove: moves without a weapon that make room. One is shown before it lands and can be got away from.
//!
//! A front kick goes to the body and a guard towards it takes most of it. From a duck it goes to a leg, which no guard
//! covers. With the guard up it is a shove that only makes room. Only the server says who is hit.
use crate::feet::{Around, Reach};
use crate::fight::{Event, Fight, What};
use crate::fighter::*;
use crate::maths::*;
use crate::numbers::Rules;
use crate::strike::{left_to_take, on_the_fallen, stagger, wound};

/// Which one it is, in `spent`.
pub const FRONT: i64 = 0;
pub const LOW: i64 = 1;
pub const SHOVE: i64 = 2;

/// So far to each side of where the body faces it reaches.
const AHEAD: i64 = 40_000;

/// Begins one, if the breath is there for it.
pub(crate) fn begin(r: &Rules, f: &mut Fighter, i: &Input) -> bool {
    let k = &r.kick;
    let which = match i.buttons {
        b if b & BRACE != 0 => SHOVE,
        b if b & DUCK != 0 => LOW,
        _ => FRONT,
    };
    let cost = if which == SHOVE { k.shove_cost } else { k.cost } * 1000;
    // whoever waits for a blow to be decided begins nothing, as with a strike
    if k.wind_steps == 0 || i.buttons & KICK == 0 || f.stamina < cost || f.locked > 0 {
        return false;
    }
    f.stamina -= cost;
    f.rest = 0;
    f.enter(KICK_PHASE);
    (f.spent, f.guard) = (which, 0);
    true
}

/// How long the whole of it takes.
pub(crate) fn long(r: &Rules, f: &Fighter) -> i64 {
    r.kick.wind_steps + r.kick.recover_steps * 100 / r.light(f).max(1)
}

impl Fight {
    /// Lands what is due in this step.
    pub(crate) fn kicks(&mut self, r: &Rules, place: &Around, events: &mut Vec<Event>) {
        let k = &r.kick;
        // all that land in this step are found first, so that the place in the list decides nothing
        let mut due = vec![];
        for by in 0..self.fighters.len() {
            let f = self.fighters[by];
            if f.phase != KICK_PHASE || f.t != k.wind_steps || !f.alive || f.bare {
                continue;
            }
            // an earlier blow on the kicker that is still open comes first: the kick waits a step
            if self.blows.iter().any(|b| b.on == by) {
                self.fighters[by].t -= 1;
                continue;
            }
            let reaches = |on: &usize| {
                let o = &self.fighters[*on];
                let (x, z) = (o.x - f.x, o.z - f.z);
                *on != by
                    && o.alive
                    && o.team != f.team
                    && (place.reach)(by, *on) != Reach::Nothing
                    && hyp(x, z) <= k.reach_mm * MM
                    && (o.floor - f.floor).abs() < 900 * MM
                    && turn(atan2(x, z), f.body).abs() <= AHEAD
                    && {
                        // no kick goes through a wall or a closed door
                        let hip = |g: &Fighter| v(g.x, g.floor + 900 * MM, g.z);
                        !place.walls.iter().any(|w| w.crosses(hip(&f), hip(o)))
                    }
            };
            let nearest = (0..self.fighters.len()).filter(reaches).min_by_key(|on| {
                let o = &self.fighters[*on];
                (hyp(o.x - f.x, o.z - f.z), *on)
            });
            due.extend(nearest.map(|on| (by, on, f)));
        }
        for (by, on, f) in due {
            self.kicked(r, place, (by, on, f), events);
        }
    }

    /// `f` is the kicker as they were before any kick of this step.
    fn kicked(&mut self, r: &Rules, place: &Around, (by, on, f): (usize, usize, Fighter), events: &mut Vec<Event>) {
        let k = &r.kick;
        let o = self.fighters[on];
        if !o.alive {
            return;
        }
        let (x, z) = (f.x - o.x, f.z - o.z);
        let guarded = f.spent != LOW && o.guard > 0 && turn(atan2(x, z), o.body).abs() <= r.guard.front * 1000;
        let (part, points) = match f.spent {
            LOW => (5 + (self.step % 2) as usize, k.low_damage),
            FRONT => (2, k.damage * if guarded { k.guard_pct } else { 100 } / 100),
            _ => (1, 0),
        };
        let whole = points * 100 * r.part_pct[part] / 100;
        let harm = on_the_fallen(r, &o, whole).min(left_to_take(r, &o));
        let harm = if (place.reach)(by, on) == Reach::Wounds { harm } else { 0 };
        let way = v(o.x - f.x, 0, o.z - f.z).unit();
        let at = v(o.x, o.feet() + if f.spent == LOW { 500 * MM } else { 1100 * MM } * o.tall(r) / 100, o.z);
        let what = if guarded { What::Block } else { What::Wound };
        let event = Event { what, by, who: Some(on), part: Some(part), step: self.step, place: at, way, damage: harm };
        events.push(event);
        let died = wound(r, &mut self.fighters[on], part, harm, way);
        let struck = &mut self.fighters[on];
        let push = if f.spent == SHOVE { k.shove_mm_s } else { k.push_mm_s } * MM / if guarded { 2 } else { 1 };
        struck.push(r, (way.x * push) >> 20, (way.z * push) >> 20);
        if guarded {
            struck.stamina = (struck.stamina - k.guard_breath * 1000).max(0);
        } else if f.spent != SHOVE {
            stagger(r, struck, k.stagger_steps);
        }
        if died {
            self.fell(on, self.step);
            events.push(Event { what: What::Death, damage: 0, ..event });
            self.breathe(r, Event { what: What::Breath, who: Some(by), part: None, damage: 0, ..event }, events);
        }
    }
}
