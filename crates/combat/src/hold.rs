//! Two bodies that are joined: somebody who was run into and is carried along, a hold on the feet, and one on the ground.
//! All of it begins with a grab of bare fists. Only the server joins, moves and parts them; a client shows what it is told
//! and goes on with the speed it saw last.
//!
//! Every hold has an end: after its time, by a way out that the held one can always take, by a blow of somebody else, or as
//! soon as one of the two is gone. Nobody can be taken hold of again right after.
use crate::feet::{Around, Reach};
use crate::fight::{Event, Fight, What};
use crate::fighter::*;
use crate::maths::*;
use crate::numbers::{Rules, FISTS};
use crate::strike::{can_be_thrown, damage, knock_down, left_to_take, rise, stagger, wound};

/// What somebody is in a hold, in `spent`. The one who has hold is always even, the other one follows.
pub const HOLDS: i64 = 0;
pub const HELD: i64 = 1;
pub const CARRIES: i64 = 2;
pub const CARRIED: i64 = 3;
pub const PINS: i64 = 4;
pub const PINNED: i64 = 5;

/// What they are about to do in it, in `act`; `t` counts its steps.
pub const WAITS: i64 = 0;
pub const PUNCHES: i64 = 1;
pub const KNEES: i64 = 2;
/// Brings the other one down, or throws them aside.
pub const FELLS: i64 = 3;
pub const FREES: i64 = 4;
/// Turns it round, so that the other one is held.
pub const TURNS: i64 = 5;

/// A step aside or forward is meant from here on, in percent of a whole one.
const MEANT: i64 = 50;
/// Two whose feet are further apart in height than this let go.
const APART: i64 = 600 * MM;

/// What comes of running into somebody.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rush {
    /// They stood ready: it is the other one who stands open.
    Fails,
    /// They are pushed and stumble.
    Stumbles,
    /// They are carried back a short way.
    Drives,
    /// Both go to the ground.
    Fells,
}

/// How hard it is to move somebody, in percent: what they wear adds to it.
fn weight(r: &Rules, f: &Fighter) -> i64 {
    200 - r.light(f)
}

/// How fast `by` comes at `on` along the line between the two, in mm a second.
pub fn closing(by: &Fighter, on: &Fighter) -> i64 {
    let (x, z) = (on.x - by.x, on.z - by.z);
    ((by.vx - on.vx) * x + (by.vz - on.vz) * z) / hyp(x, z).max(1) / MM
}

/// Running into somebody: more comes of it the faster the two meet, the heavier the one who runs and the more tired the
/// other one is, from the side or from behind, and downhill. Whoever holds the guard towards it stands it far better.
pub fn rush(r: &Rules, by: &Fighter, on: &Fighter, speed: i64) -> Rush {
    let h = &r.hold;
    let (x, z) = (by.x - on.x, by.z - on.z);
    let aside = turn(atan2(x, z), on.body).abs() > r.guard.front * 1000;
    let ready = on.guard > 0 && !aside;
    let slope = ((by.floor - on.floor) * 100 / hyp(x, z).max(100 * MM)).clamp(-30, 30);
    let mut force = speed * weight(r, by) / weight(r, on) * (150 - on.stamina / 2000) / 100 * (100 + slope) / 100;
    if aside || on.is_open() {
        force = force * h.aside_pct / 100;
    }
    if ready {
        force = force * h.ready_pct / 100;
    }
    match force {
        _ if force >= h.fell_mm_s => Rush::Fells,
        _ if force >= h.drive_mm_s => Rush::Drives,
        _ if ready => Rush::Fails,
        _ => Rush::Stumbles,
    }
}

/// Is this grab so fast that it is run into somebody?
pub(crate) fn runs(r: &Rules, f: &Fighter, speed: i64) -> bool {
    r.hold.most_steps > 0 && r.grabs(f, f.stab) && speed >= r.hold.rush_mm_s
}

fn join(by: &mut Fighter, on: &mut Fighter, who: (usize, usize), role: i64) {
    for (f, other, role) in [(by, who.1, role), (on, who.0, role + 1)] {
        f.enter(HOLD);
        (f.spent, f.with, f.act) = (role, other as i64 + 1, WAITS);
        (f.guard, f.beat, f.quick, f.dodge, f.down) = (0, 0, 0, 0, 0);
        f.braced = false;
    }
}

/// On their own feet again, and for a while nobody gets hold of them.
fn let_go(r: &Rules, f: &mut Fighter) {
    f.enter(FREE);
    (f.spent, f.with, f.act, f.down, f.taken, f.braced) = (0, 0, WAITS, 0, 0, false);
    f.steady = r.ground.steady_steps;
}

/// A grab has landed. `was` is how the other one stood just before, and `speed` how fast the two came together. Says
/// whether anything came of it; the world of an old save has no holds.
pub(crate) fn grabbed(r: &Rules, f: &mut [Fighter], who: (usize, usize), was: &Fighter, speed: i64) -> bool {
    let Ok([by, on]) = f.get_disjoint_mut([who.0, who.1]) else { return false };
    if r.hold.most_steps == 0 {
        return false;
    }
    let free = |f: &Fighter| f.alive && !f.bare && f.with == 0;
    if !free(by) || !free(on) || was.steady > 0 || matches!(was.phase, DOWN | HOLD | SWING) {
        return true;
    }
    if !runs(r, by, speed) {
        // who is out of breath can't keep their feet: the throw puts them down instead, see `landed`
        if can_be_thrown(r, was) && on.stamina < r.ground.below_pct * 1000 && r.ground.lie_steps > 0 {
            return false;
        }
        if can_be_thrown(r, was) {
            (by.taken, on.taken) = (0, 0);
            join(by, on, who, HOLDS);
        }
        return true;
    }
    let way = (on.x - by.x, on.z - by.z);
    let long = hyp(way.0, way.1).max(1);
    let outcome = rush(r, &Fighter { stab: true, ..*by }, &Fighter { stamina: on.stamina, ..*was }, speed);
    (by.taken, on.taken) = (0, 0);
    match outcome {
        Rush::Fails => {
            by.steady = 0;
            stagger_now(r, by, r.hold.fail_steps);
        }
        Rush::Stumbles => {
            let push = r.grab.push_mm_s * MM;
            on.push(r, way.0 * push / long, way.1 * push / long);
            stagger(r, on, r.grab.throw_steps);
            // the next one can't follow while they still stumble
            on.steady = r.grab.throw_steps * 2;
        }
        Rush::Drives => join(by, on, who, CARRIES),
        Rush::Fells => join(by, on, who, PINS),
    }
    true
}

/// Opens somebody whatever they do.
pub(crate) fn stagger_now(r: &Rules, f: &mut Fighter, steps: i64) {
    f.enter(OPEN);
    f.spent = 0;
    f.t = (r.strike.broken - steps).max(-100);
}

impl Fight {
    /// Who has hold of whom: the first one of each pair is the one who holds.
    fn holds(&self) -> Vec<(usize, usize)> {
        let all = self.fighters.iter().enumerate();
        all.filter(|(_, f)| f.phase == HOLD && f.spent % 2 == 0 && f.with > 0)
            .map(|(i, f)| (i, f.with as usize - 1))
            .filter(|(i, k)| {
                i != k
                    && self.fighters.get(*k).is_some_and(|on| {
                        let by = &self.fighters[*i];
                        on.phase == HOLD
                            && on.with == *i as i64 + 1
                            && on.spent == by.spent + 1
                            && [by, on].iter().all(|f| f.alive && !f.bare)
                            && (by.floor - on.floor).abs() <= APART
                    })
            })
            .collect()
    }

    /// One step of all who are joined, after everything else of that step.
    pub(crate) fn hold_on(&mut self, r: &Rules, place: &Around, input: &[Input], events: &mut Vec<Event>) {
        let pairs = self.holds();
        // whose other one is gone, or who was struck by somebody else, is free
        for (i, f) in self.fighters.iter_mut().enumerate() {
            if f.phase == HOLD && !pairs.iter().any(|(a, b)| *a == i || *b == i) {
                let_go(r, f);
            } else if f.phase != HOLD {
                // `act` of one who strikes says whether it is a heavy punch
                f.with = 0;
                if !matches!(f.phase, SWING | RECOVER) {
                    f.act = WAITS;
                }
            }
        }
        for (a, b) in pairs {
            self.acts(r, place, input, (a, b), events);
            // both are still there, and still have hold of each other
            if self.fighters[a].with == b as i64 + 1 && self.fighters[b].with == a as i64 + 1 {
                let lead = if self.fighters[a].spent % 2 == 0 { (a, b) } else { (b, a) };
                self.moves(r, place, input, lead, events);
            }
        }
    }

    /// What the two do to each other.
    fn acts(&mut self, r: &Rules, place: &Around, input: &[Input], (a, b): (usize, usize), events: &mut Vec<Event>) {
        let h = &r.hold;
        for k in [a, b] {
            let (f, i) = (&mut self.fighters[k], &input[k]);
            f.braced = i.buttons & BRACE != 0;
            f.power = i.buttons & POWER != 0;
            f.down = (f.down + 1).min(10_000);
            f.rest = 0;
            if f.act == WAITS && f.t >= h.rest_steps {
                let (act, cost) = wants(r, f, i);
                if act != WAITS && f.stamina >= cost * 1000 {
                    f.stamina -= cost * 1000;
                    f.enter(HOLD);
                    f.act = act;
                }
            }
        }
        // the one who is held comes first: a way out begun in time is one
        for (k, o) in [(b, a), (a, b)] {
            let (f, other) = (self.fighters[k], self.fighters[o]);
            // what the first one did may have killed either of them
            if !f.alive || !other.alive {
                return;
            }
            let long = match f.act {
                PUNCHES => h.punch_steps,
                KNEES => h.knee_steps,
                FELLS => h.fell_steps,
                // tightening the hold makes it last twice as long
                FREES if other.braced => h.free_steps * 2,
                FREES | TURNS => h.free_steps,
                _ => continue,
            };
            if f.t < long {
                continue;
            }
            self.fighters[k].enter(HOLD);
            self.fighters[k].act = WAITS;
            match f.act {
                PUNCHES => self.strikes(r, place, (k, o), h.punch_harm_pct, 0, events),
                KNEES => self.strikes(r, place, (k, o), h.knee_harm_pct, h.knee_breath, events),
                FREES => return self.comes_free(r, (k, o)),
                // whoever braces against it keeps their feet
                TURNS if !other.braced => {
                    let (mine, theirs) = (f.spent, other.spent);
                    for (who, role) in [(k, theirs), (o, mine)] {
                        self.fighters[who].enter(HOLD);
                        (self.fighters[who].spent, self.fighters[who].act) = (role, WAITS);
                    }
                    return;
                }
                FELLS if !other.braced => return self.fells(r, (k, o), &input[k]),
                _ => {}
            }
            if self.fighters[o].with == 0 {
                return;
            }
        }
    }

    /// A short blow in the hold. It stops at the guard for the most part, and a knee breaks off what the other one does.
    fn strikes(
        &mut self,
        r: &Rules,
        place: &Around,
        (by, on): (usize, usize),
        pct: i64,
        breath: i64,
        events: &mut Vec<Event>,
    ) {
        let (f, other) = (self.fighters[by], self.fighters[on]);
        let part = if breath > 0 { 1 } else { usize::from(f.down % 2 == 0) };
        let cover = if other.braced { r.ground.cover_pct } else { 100 };
        let mut bare = f;
        (bare.stab, bare.act) = (false, 0);
        bare.gear.weapon = FISTS;
        let whole = damage(r, &bare, &other, part) * pct / 100 * cover / 100;
        let harm = if (place.reach)(by, on) == Reach::Wounds { whole.min(left_to_take(r, &other)) } else { 0 };
        let way = v(other.x - f.x, 0, other.z - f.z).unit();
        let at = v(other.x, other.feet() + 1200 * MM * other.tall(r) / 100, other.z);
        let event = Event {
            what: What::Wound,
            by,
            who: Some(on),
            part: Some(part),
            step: self.step,
            place: at,
            way,
            damage: harm,
        };
        events.push(event);
        let died = wound(r, &mut self.fighters[on], part, harm, way);
        let struck = &mut self.fighters[on];
        // this blow was not one of somebody else
        if !died {
            struck.with = other.with;
        }
        if breath > 0 && !other.braced {
            struck.stamina = (struck.stamina - breath * 1000).max(0);
            if struck.act != WAITS {
                struck.enter(HOLD);
                struck.act = WAITS;
            }
        }
        if died {
            self.fell(on, self.step);
            events.push(Event { what: What::Death, damage: 0, ..event });
            self.breathe(r, Event { what: What::Breath, who: Some(by), part: None, damage: 0, ..event }, events);
        }
    }

    /// Brings the other one down: forward on top of them, to a side or back out of the way.
    fn fells(&mut self, r: &Rules, (by, on): (usize, usize), i: &Input) {
        let Ok([f, other]) = self.fighters.get_disjoint_mut([by, on]) else { return };
        if f.spent == HOLDS && i64::from(i.forward) >= 0 && i64::from(i.left).abs() < MEANT {
            let taken = (f.taken, other.taken);
            join(f, other, (by, on), PINS);
            (f.taken, other.taken) = taken;
            return;
        }
        let taken = other.taken;
        let way = dir(f.body + if i.left == 0 { 180_000 } else { 90_000 * i64::from(i.left.signum()) }, 0);
        let_go(r, f);
        let_go(r, other);
        other.steady = 0;
        let push = r.grab.push_mm_s * MM;
        other.push(r, (way.x * push) >> 20, (way.z * push) >> 20);
        if knock_down(r, other) {
            other.taken = taken;
        }
    }

    /// Gets out of it, and pushes the other one off.
    fn comes_free(&mut self, r: &Rules, (k, o): (usize, usize)) {
        let Ok([f, other]) = self.fighters.get_disjoint_mut([k, o]) else { return };
        let way = v(other.x - f.x, 0, other.z - f.z).unit();
        let lay = f.spent == PINNED;
        part(r, f, other, lay);
        let push = r.grab.push_mm_s * MM;
        other.push(r, (way.x * push) >> 20, (way.z * push) >> 20);
        stagger_now(r, other, r.hold.off_steps);
    }

    /// Where the two go, and when it is over.
    fn moves(&mut self, r: &Rules, place: &Around, input: &[Input], (a, b): (usize, usize), events: &mut Vec<Event>) {
        let h = &r.hold;
        let (by, on) = (self.fighters[a], self.fighters[b]);
        let (x, z) = (on.x - by.x, on.z - by.z);
        let d = hyp(x, z);
        let (ux, uz) = if d == 0 { (sin(by.body), cos(by.body)) } else { (x * Q / d, z * Q / d) };
        let (gap, long) = match by.spent {
            HOLDS => (h.gap_mm, h.most_steps),
            CARRIES => (h.gap_mm, h.carry_steps),
            _ => (h.gap_mm / 2, h.pin_steps),
        };
        let (vx, vz) = match by.spent {
            HOLDS => {
                // both push and pull; the stronger and the fresher of the two has more to say
                let strong = |f: &Fighter| weight(r, f) * (50 + f.stamina / 2000);
                let wish = |f: &Fighter, i: &Input| {
                    let (l, w, s, c) = (i64::from(i.left), i64::from(i.forward), sin(f.body), cos(f.body));
                    let long = hyp(l, w).max(100);
                    ((l * c + w * s) / long, (w * c - l * s) / long)
                };
                let (p, q) = (wish(&by, &input[a]), wish(&on, &input[b]));
                let (sp, sq) = (strong(&by), strong(&on));
                let both = |p: i64, q: i64| ((p * sp + q * sq) / (sp + sq).max(1) * (h.push_mm_s * MM)) >> 20;
                (both(p.0, q.0), both(p.1, q.1))
            }
            // the way they were run into, slower the heavier the one who is carried
            CARRIES => {
                let fast = h.carry_mm_s * MM * weight(r, &by) / weight(r, &on);
                ((ux * fast) >> 20, (uz * fast) >> 20)
            }
            _ => (0, 0),
        };
        // a wall, a fence or a door behind them ends it there
        let stopped = on.t > 4 && (on.vx * ux + on.vz * uz) / Q < h.carry_mm_s * MM / 4;
        if by.spent == CARRIES && stopped && on.act == WAITS {
            return self.against_a_wall(r, place, (a, b), events);
        }
        if by.down >= long {
            let Ok([f, other]) = self.fighters.get_disjoint_mut([a, b]) else { return };
            let carried = other.spent == CARRIED;
            part(r, f, other, other.spent == PINNED);
            if carried {
                stagger_now(r, other, r.grab.throw_steps);
            }
            return;
        }
        let top = r.limits.turn_per_s * 1000;
        let most = 600 * MM;
        let back = ((d - gap * MM) * HZ / 16).clamp(-most, most);
        for (k, sign) in [(a, 1), (b, -1)] {
            let f = &mut self.fighters[k];
            (f.vx, f.vz) = (vx + ux * back / Q * sign, vz + uz * back / Q * sign);
            (f.kx, f.kz) = (0, 0);
            let to = atan2(ux * sign, uz * sign);
            f.turning = (turn(to, f.body) * 9).clamp(-top, top);
        }
    }

    fn against_a_wall(&mut self, r: &Rules, place: &Around, (a, b): (usize, usize), events: &mut Vec<Event>) {
        self.strikes(r, place, (a, b), r.hold.wall_harm_pct, 0, events);
        let Ok([f, other]) = self.fighters.get_disjoint_mut([a, b]) else { return };
        if other.alive {
            part(r, f, other, false);
            stagger_now(r, other, r.hold.fail_steps);
        }
    }
}

/// Two let go of each other. Whoever lay there gets up first.
fn part(r: &Rules, f: &mut Fighter, other: &mut Fighter, lay: bool) {
    let (held, holder) = if f.spent % 2 == 1 { (f, other) } else { (other, f) };
    let taken = held.taken;
    let_go(r, holder);
    let_go(r, held);
    if lay {
        rise(r, held);
        held.taken = taken;
    }
}

/// What these buttons mean for somebody in a hold, and what breath it takes.
fn wants(r: &Rules, f: &Fighter, i: &Input) -> (i64, i64) {
    let h = &r.hold;
    let low = i.reach > 0 && f.spent <= HELD;
    let forward = i64::from(i.forward) >= MEANT;
    match f.spent {
        HOLDS | HELD | PINS | PINNED if i.buttons & POWER != 0 && low => (KNEES, h.knee_cost),
        HOLDS | HELD | PINS if i.buttons & POWER != 0 => (PUNCHES, h.punch_cost),
        HOLDS if i.buttons & DODGE != 0 => (FELLS, h.fell_cost),
        HELD | PINNED if i.buttons & DODGE != 0 && forward => (TURNS, h.turn_cost),
        HELD | CARRIED | PINNED if i.buttons & DODGE != 0 => (FREES, h.free_cost),
        _ => (WAITS, 0),
    }
}
