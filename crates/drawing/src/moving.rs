//! Horses, hand carts and horse carts. The simulation gives a place, a direction and a speed; what an
//! engine needs besides is worked out here from the way travelled: how far wheels and hooves have
//! turned, how a cart follows its horse through a bend, the slope, and the goods that lie on it.

use crate::clock::{wrapped, Cycle};
use crate::scene::Good;
use crate::vec3::{Facing, Vec3};
use std::collections::{BTreeMap, VecDeque};
use std::f32::consts::{PI, TAU};

/// Nothing is drawn further away.
pub const SEEN: f32 = 600.0;
/// So many of the nearest show what they carry, one good at a time.
const LOADS: usize = 40;
const LOADS_WITHIN: f32 = 250.0;
/// Metres from the point the simulation knows, which is the hitch, to the middle of the horse, and
/// back to the axle of the cart.
const HORSE_AHEAD: f32 = 1.7;
const AXLE_BEHIND: f32 = 2.0;
/// Corners of a road are rounded over so many metres on both sides.
const ROUND: f64 = 1.5;
/// The hitch is drawn so many metres behind, because only road that was driven already is known.
const BACK: f64 = ROUND + HORSE_AHEAD as f64;
/// Radians in a second that the horse turns where it stands, and the most between it and its cart.
const HORSE_TURNS: f32 = 1.5;
/// The same for a wagon on rails and for a barge.
const WAGON_TURNS: f32 = 4.0;
const BARGE_TURNS: f32 = 0.8;
const SHAFTS: f32 = 1.7;
/// Half the metres over which the slope is felt.
const HORSE_HALF: f32 = 0.7;
const CART_HALF: f32 = 1.0;
pub const WHEEL: f32 = 0.55;
/// Seconds: a cart, train or barge gets going and comes to rest over a few of these. The simulation knows only one
/// speed, from one tick to the next. So it is drawn a little later on its road.
const HEAVY: f64 = 0.6;
/// Goods on the bed of a horse cart: across, along, layers. No wider than the road is checked for.
const CART_BED: Bed = Bed { room: [2, 5, 3], high: 0.95, ahead: 0.0 };
/// In front of the one who pushes it.
const HAND_BED: Bed = Bed { room: [2, 3, 2], high: 0.8, ahead: 1.0 };
/// On rails: longer than a horse cart and filled higher.
const WAGON_BED: Bed = Bed { room: [3, 7, 3], high: 1.05, ahead: 0.0 };
const BARGE_BED: Bed = Bed { room: [6, 14, 3], high: 0.55, ahead: 0.0 };
/// Behind the one who rows it.
const SKIFF_BED: Bed = Bed { room: [2, 2, 2], high: 0.29, ahead: -1.1 };
/// On the steam wagon, behind the driver.
const STEAM_BED: Bed = Bed { room: [3, 3, 3], high: 1.0, ahead: -1.0 };
const APART: f32 = 0.45;
const LAYER: f32 = 0.34;
/// Seconds that a good takes onto the bed or off it, and between two of them.
const LIFTED: f64 = 0.7;
const NEXT: f64 = 0.07;
/// More than this in one picture is no movement: it was put somewhere else.
const JUMP: f32 = 5.0;

struct Bed {
    room: [usize; 3],
    high: f32,
    ahead: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// With or without a rider.
    Horse,
    /// Pushed by a player.
    HandCart,
    /// Drives a route, behind the horse of this model.
    Cart {
        horse: u32,
    },
    /// Runs by itself on rails.
    RailCart,
    /// Lies on the water, level, with nothing that turns.
    Barge,
    /// A rowing boat.
    Skiff,
    /// Driven by one who stands on it.
    SteamWagon,
    Airship,
}

/// What a mover carries, as far as we may know.
#[derive(Clone, Debug, PartialEq)]
pub enum Load {
    /// Somebody else's: a cloth lies over it.
    Hidden,
    /// Goods with their amounts, and how much of one fills the whole bed.
    Open(Vec<(u32, u32)>, u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mover {
    pub id: u32,
    pub what: What,
    pub model: u32,
    /// Where its feet or wheels are in this picture. For a horse cart: between horse and cart.
    pub at: Vec3,
    /// Clockwise from north, in radians.
    pub turn: f32,
    /// Metres per second along that, below 0 when it goes back.
    pub speed: f32,
    /// A horse that lies there.
    pub down: bool,
    pub load: Load,
    /// Where goods come from and go to: the yard or the player beside it.
    pub beside: Option<Vec3>,
}

/// One copy of a horse or cart, given anew for every picture. `data` holds
/// - phase and turns per second, of the wheels or of a horse's strides;
/// - for a horse: its pace, 0 stands, 1 walks, 2 gallops; for a cart: 1 with a cloth over the load;
/// - for a horse: how far it has lain down, 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Moved {
    pub entity: u32,
    pub model: u32,
    pub at: Vec3,
    pub facing: Facing,
    /// In the picture before this one.
    pub before: Vec3,
    pub facing_before: Facing,
    pub data: [f32; 4],
}

/// A good on the bed, on its way up or down.
#[derive(Clone, Copy, Debug)]
struct Lying {
    good: u32,
    since: f64,
    leaves: bool,
}

#[derive(Default)]
struct Known {
    at: Vec3,
    /// Of the horse, and of the cart behind it.
    turn: f32,
    behind: f32,
    /// Turns of the wheels, and strides.
    rolled: f64,
    strides: f64,
    pace: f32,
    lies: f32,
    bed: Vec<Option<Lying>>,
    last: [Option<(Vec3, Facing)>; 2],
    seen: u64,
    /// Metres per second as drawn.
    fast: f32,
    /// A cart's road, with the metres to each point, as far as it is still ahead of the drawn cart.
    road: VecDeque<(f64, Vec3)>,
    /// Metres of it that are drawn.
    along: f64,
    drawn: Vec3,
    /// A wagon or barge that backs out, as far as its wheels are concerned.
    backs: bool,
    /// Metres from there to the horse.
    reach: f32,
}

#[derive(Default)]
pub struct Moving {
    known: BTreeMap<u32, Known>,
    pictures: u64,
    then: f64,
    pub copies: Vec<Moved>,
    pub goods: Vec<(u32, Good)>,
}

/// The shorter way round from one direction to another.
fn between(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}

/// How many metres behind on its road it is drawn, for those that follow one.
fn behind(what: What) -> Option<f64> {
    match what {
        What::Cart { .. } => Some(BACK),
        // So far that the road it is rounded over is known already.
        What::RailCart | What::Barge => Some(ROUND),
        What::Horse | What::HandCart | What::Skiff | What::SteamWagon | What::Airship => None,
    }
}

/// Metres of one stride: a walking horse takes short ones, a galloping one up to 6 m.
fn stride(speed: f32) -> f32 {
    (1.3 + 0.36 * speed.abs()).min(6.2)
}

fn pace(speed: f32) -> f32 {
    let speed = speed.abs();
    if speed < 1.6 {
        speed / 1.6
    } else {
        1.0 + ((speed - 1.6) / 6.0).min(1.0)
    }
}

fn eased(part: f64) -> f32 {
    let p = part.clamp(0.0, 1.0) as f32;
    p * p * (3.0 - 2.0 * p)
}

/// How many goods of each kind lie on the bed: in proportion, and at least one of what is there.
fn on_bed(goods: &[(u32, u32)], full: u32, room: usize) -> Vec<u32> {
    let mut out = vec![];
    for &(good, amount) in goods.iter().filter(|g| g.1 > 0) {
        let count = (amount as u64 * room as u64).div_ceil(full.max(1) as u64) as usize;
        out.extend(std::iter::repeat_n(good, count.min(room - out.len())));
    }
    out
}

impl Bed {
    /// Where the good of this number lies, from the place of the cart: to the right, up, forward.
    fn slot(&self, n: usize) -> Vec3 {
        let [across, along, _] = self.room;
        let (row, layer) = (n / across % along, n / (across * along));
        let middle = |n: usize, of: usize| (n as f32 - (of - 1) as f32 / 2.0) * APART;
        Vec3::new(middle(n % across, across), self.high + layer as f32 * LAYER, self.ahead + middle(row, along))
    }
}

/// The slope of the ground under something that stands at `at`.
fn slope(at: Vec3, turn: f32, half: f32, ground: &impl Fn(Vec3) -> f32) -> f32 {
    let way = Vec3::new(0.0, 0.0, half).turned(turn);
    let rise = (ground(at + way) - ground(at - way)).atan2(2.0 * half);
    // On a bridge or floor the ground below says nothing.
    rise.clamp(-0.6, 0.6)
}

impl Moving {
    /// Everything that moves, for a picture at `now`. `ground` is the height at a place.
    pub fn show(&mut self, now: f64, eye: Vec3, movers: &[Mover], ground: impl Fn(Vec3) -> f32) {
        let step = (now - self.then).clamp(0.0, 0.25) as f32;
        self.then = now;
        self.pictures += 1;
        self.copies.clear();
        self.goods.clear();
        let mut near: Vec<(f32, &Mover)> =
            movers.iter().map(|m| ((m.at - eye).length(), m)).filter(|m| m.0 < SEEN).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (n, &(away, m)) in near.iter().enumerate() {
            // One that was out of sight begins anew, because it was taken out below.
            let new = self.known.get(&m.id).is_none_or(|k| (m.at - k.at).length() > JUMP);
            let known = self.known.entry(m.id).or_default();
            known.seen = self.pictures;
            known.go(m, new, step);
            let shows = n < LOADS && away < LOADS_WITHIN;
            known.draw(m, new, now, shows, &ground, &mut self.copies, &mut self.goods);
        }
        self.known.retain(|_, k| k.seen == self.pictures);
    }
}

impl Known {
    /// Rolls and turns with the way travelled since the last picture, so nothing slides over the ground.
    fn go(&mut self, m: &Mover, new: bool, step: f32) {
        if new {
            *self = Self {
                at: m.at,
                turn: m.turn,
                behind: m.turn,
                pace: pace(m.speed),
                seen: self.seen,
                fast: m.speed,
                drawn: m.at,
                reach: HORSE_AHEAD,
                ..Self::default()
            };
            if let Some(back) = behind(m.what) {
                // As far behind as it would be, had it been seen all the time.
                let late = 2.0 * HEAVY * m.speed.max(0.0) as f64;
                let known = late + back + ROUND;
                self.along = back + ROUND;
                self.road.push_back((0.0, m.at - Vec3::new(0.0, 0.0, known as f32).turned(m.turn)));
                self.road.push_back((known, m.at));
                self.drawn = self.rounded(ROUND);
            }
            self.lies = if m.down { 1.0 } else { 0.0 };
            return;
        }
        let was = self.drawn;
        self.at = m.at;
        self.drawn = m.at;
        if let Some(back) = behind(m.what) {
            self.follow(m.at, step as f64, back);
        } else {
            self.fast = m.speed;
        }
        let way = self.drawn - was;
        if matches!(m.what, What::RailCart | What::Barge) && way.flat() > 1e-4 {
            // It backs out of where it drove in, and nothing that long turns in one moment.
            let along = way.x.atan2(way.z);
            self.backs = between(self.turn, along).abs() > PI / 2.0;
            let aim = if self.backs { along + PI } else { along };
            let most = if m.what == What::Barge { BARGE_TURNS } else { WAGON_TURNS } * step;
            self.turn += between(self.turn, aim).clamp(-most, most);
        }
        let back = if self.fast < 0.0 || self.backs { -1.0 } else { 1.0 };
        let far = way.flat() * back;
        self.rolled += (far / (TAU * WHEEL)) as f64;
        self.strides += (far / stride(self.fast)) as f64;
        self.pace += (pace(self.fast) - self.pace) * (1.0 - (-step * 5.0).exp());
        let lies = if m.down { 1.0 } else { 0.0 };
        self.lies += (lies - self.lies).clamp(-step / 1.5, step / 0.8);
        if let What::Cart { .. } = m.what {
            // It walks on the road before the cart gets there. On the spot it turns slowly.
            let ahead = self.rounded(self.along - ROUND) - self.drawn;
            // Shorter around a corner, so that the horse doesn't run faster there.
            self.reach = ahead.flat().clamp(HORSE_AHEAD * 0.7, HORSE_AHEAD);
            if ahead.flat() > 0.3 {
                let most = (HORSE_TURNS + 0.6 * self.fast) * step;
                self.turn += between(self.turn, ahead.x.atan2(ahead.z)).clamp(-most, most);
            }
            // An axle that is pulled can only roll the way it points.
            if far.abs() > 1e-5 {
                let pulled = between(self.behind, way.x.atan2(way.z));
                let after = 2.0 * ((pulled / 2.0).tan() * (-far.abs() / AXLE_BEHIND).exp()).atan();
                self.behind += pulled - after;
            }
            let bent = between(self.turn, self.behind);
            self.behind = self.turn + bent.clamp(-SHAFTS, SHAFTS);
        } else if behind(m.what).is_none() {
            self.turn = m.turn;
        }
    }

    /// Drives the drawn cart along the road behind the point the simulation gives, like something heavy.
    fn follow(&mut self, to: Vec3, step: f64, back: f64) {
        let (end, last) = self.road.back().copied().unwrap_or((0.0, to));
        let end = end + (to - last).flat() as f64;
        if (to - last).flat() > 0.01 {
            self.road.push_back((end, to));
        }
        // A spring without any swing, worked out exactly, so that it is the same at every number of pictures.
        let (left, fast) = (self.along - end, self.fast as f64);
        let (w, soft) = (1.0 / HEAVY, (-step / HEAVY).exp());
        let push = fast + w * left;
        let after = (left + push * step) * soft;
        self.fast = ((push - w * (left + push * step)) * soft).max(0.0) as f32;
        self.along = (end + after).max(self.along).min(end);
        while self.road.len() > 2 && self.road[1].0 <= self.along - back - ROUND {
            self.road.pop_front();
        }
        self.drawn = self.rounded(self.along - back);
    }

    /// The road has sharp corners, which no cart can drive: the middle of the piece around a place.
    fn rounded(&self, far: f64) -> Vec3 {
        let part = |n: i32| self.on_road(far + ROUND * n as f64 / 6.0);
        (-6..=6).map(part).fold(Vec3::ZERO, |sum, p| sum + p) * (1.0 / 13.0)
    }

    /// The place after so many metres of the road; at its end when it isn't known further.
    fn on_road(&self, far: f64) -> Vec3 {
        let next = self.road.partition_point(|p| p.0 <= far).min(self.road.len().saturating_sub(1));
        match (self.road.get(next.wrapping_sub(1)), self.road.get(next)) {
            (Some(&(a, from)), Some(&(b, to))) => from.lerp(to, ((far - a) / (b - a).max(1e-6)).clamp(0.0, 1.0) as f32),
            _ => self.road.front().map_or(self.at, |p| p.1),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw(
        &mut self,
        m: &Mover,
        new: bool,
        now: f64,
        shows: bool,
        ground: &impl Fn(Vec3) -> f32,
        copies: &mut Vec<Moved>,
        goods: &mut Vec<(u32, Good)>,
    ) {
        let old = self.last[0];
        let mut put = |n: usize, model: u32, at: Vec3, facing: Facing, data: [f32; 4]| {
            let (before, facing_before) = self.last[n].unwrap_or((at, facing));
            self.last[n] = Some((at, facing));
            copies.push(Moved { entity: m.id, model, at, facing, before, facing_before, data });
        };
        // As in all materials: phase + rate * clock is where it is now.
        let cycle = |turned: f64, rate: f32| {
            let rate = Cycle::new(0.0, rate as f64).rate;
            [(turned - rate as f64 * wrapped(now)).rem_euclid(1.0) as f32, rate]
        };
        let [strides, trot] = cycle(self.strides, self.fast / stride(self.fast));
        let hooves = [strides, trot, self.pace, self.lies];
        let (at, turn) = match m.what {
            What::Horse => {
                let facing = Facing { turn: self.turn, rise: slope(m.at, self.turn, HORSE_HALF, ground) };
                put(0, m.model, m.at, facing, hooves);
                return;
            }
            What::HandCart | What::Skiff | What::SteamWagon | What::Airship => (m.at, self.turn),
            What::RailCart | What::Barge => (self.drawn, self.turn),
            What::Cart { horse } => {
                let ahead = self.drawn + Vec3::new(0.0, 0.0, self.reach).turned(self.turn);
                let ahead = Vec3::new(ahead.x, ground(ahead), ahead.z);
                let facing = Facing { turn: self.turn, rise: slope(ahead, self.turn, HORSE_HALF, ground) };
                put(1, horse, ahead, facing, hooves);
                let axle = self.drawn - Vec3::new(0.0, 0.0, AXLE_BEHIND).turned(self.behind);
                (Vec3::new(axle.x, ground(axle), axle.z), self.behind)
            }
        };
        let rise = if matches!(m.what, What::Barge | What::Skiff) { 0.0 } else { slope(at, turn, CART_HALF, ground) };
        let facing = Facing { turn, rise };
        let fast = if self.backs { -self.fast } else { self.fast };
        let [rolled, rate] = cycle(self.rolled, fast / (TAU * WHEEL));
        let covered = if m.load == Load::Hidden { 1.0 } else { 0.0 };
        let old = old.unwrap_or((at, facing));
        put(0, m.model, at, facing, [rolled, rate, covered, 0.0]);
        let Load::Open(load, full) = &m.load else {
            self.bed.clear();
            return;
        };
        let bed = match m.what {
            What::HandCart => &HAND_BED,
            What::RailCart => &WAGON_BED,
            What::Barge => &BARGE_BED,
            What::Skiff => &SKIFF_BED,
            What::SteamWagon | What::Airship => &STEAM_BED,
            What::Horse | What::Cart { .. } => &CART_BED,
        };
        self.bed.resize(bed.room.iter().product(), None);
        self.fill(&on_bed(load, *full, self.bed.len()), new || !shows, now);
        if shows {
            self.lay(m, bed, now, (at, facing), old, goods);
        }
    }

    /// What should lie on the bed from now on. `at_once`: it was there before anybody looked.
    fn fill(&mut self, wanted: &[u32], at_once: bool, now: f64) {
        let mut late = 0;
        for (n, slot) in self.bed.iter_mut().enumerate() {
            let want = wanted.get(n).copied();
            if at_once {
                *slot = want.map(|good| Lying { good, since: now - LIFTED, leaves: false });
                continue;
            }
            let after = now + late as f64 * NEXT;
            match (*slot, want) {
                (None, Some(good)) => *slot = Some(Lying { good, since: after, leaves: false }),
                (Some(l), want) if !l.leaves && want != Some(l.good) => {
                    *slot = Some(Lying { since: after, leaves: true, ..l });
                }
                (Some(l), _) if l.leaves && now >= l.since + LIFTED => *slot = None,
                _ => continue,
            }
            late += 1;
        }
    }

    /// The goods, in the picture where the cart is `here` and was `there` before.
    fn lay(
        &self,
        m: &Mover,
        bed: &Bed,
        now: f64,
        here: (Vec3, Facing),
        there: (Vec3, Facing),
        goods: &mut Vec<(u32, Good)>,
    ) {
        let on = |(at, facing): (Vec3, Facing), n: usize| {
            let s = bed.slot(n);
            let (sin, cos) = facing.rise.sin_cos();
            // Tipped with the bed, then turned with it.
            at + Vec3::new(s.x, s.y * cos + s.z * sin, s.z * cos - s.y * sin).turned(facing.turn)
        };
        let beside = m.beside.unwrap_or(here.0 + Vec3::new(1.6, 0.5, 0.0).turned(here.1.turn));
        for (n, l) in self.bed.iter().enumerate().filter_map(|(n, l)| Some((n, (*l)?))) {
            let lifted = (now - l.since) / LIFTED;
            // Before its turn it still lies where it came from, in the yard, and is not shown.
            if lifted < 0.0 && !l.leaves || lifted >= 1.0 && l.leaves {
                continue;
            }
            let up = if l.leaves { 1.0 - eased(lifted) } else { eased(lifted) };
            let over = Vec3::up(0.5 * (PI * up).sin());
            let place = |cart| beside.lerp(on(cart, n), up) + over;
            goods.push((l.good, Good { at: place(here), before: place(there), facing: here.1, hot: 0.0 }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PICTURE: f64 = 1.0 / 60.0;

    fn cart(at: Vec3, turn: f32, speed: f32, load: u32) -> Mover {
        let load = Load::Open(vec![(7, load)], 100);
        Mover { id: 1, what: What::Cart { horse: 9 }, model: 3, at, turn, speed, down: false, load, beside: None }
    }

    fn hill(p: Vec3) -> f32 {
        3.0 * (p.x / 15.0).sin()
    }

    /// A road with sharp corners, as the simulation has it: the direction changes in one moment.
    fn road(far: f32) -> (Vec3, f32) {
        let (on, turn) =
            if far < 20.0 { (Vec3::new(0.0, 0.0, far), 0.0) } else { (Vec3::new(far - 20.0, 0.0, 20.0), PI / 2.0) };
        (Vec3::new(on.x, hill(on), on.z), turn)
    }

    #[test]
    fn a_cart_follows_its_horse_through_a_sharp_corner_without_a_jerk() {
        let (mut all, mut last): (Moving, Option<Vec<Moved>>) = Default::default();
        for n in 0..700 {
            // It stands, drives at full speed from one tick to the next, and stands again.
            let (at, turn) = road(8.0 * (n as f32 - 30.0).clamp(0.0, 400.0) * PICTURE as f32);
            all.show(
                n as f64 * PICTURE,
                Vec3::ZERO,
                &[cart(at, turn, if (30..430).contains(&n) { 8.0 } else { 0.0 }, 50)],
                hill,
            );
            let now = all.copies.clone();
            assert_eq!(now.iter().map(|c| c.model).collect::<Vec<_>>(), [9, 3]);
            if let Some(last) = last {
                for (a, b) in last.iter().zip(&now) {
                    assert_eq!((b.before, b.facing_before), (a.at, a.facing));
                    assert!((b.at - a.at).length() < 0.3, "picture {n}: {:?} to {:?}", a.at, b.at);
                    let faster = (b.at - a.at).flat() - (a.at - a.before).flat();
                    assert!(faster.abs() < 0.025, "picture {n}: {faster} m faster in one picture");
                    assert!(between(a.facing.turn, b.facing.turn).abs() < 0.18, "picture {n}: turns in a jerk");
                    assert!((b.at.y - hill(b.at)).abs() < 1e-4, "it stands on the ground");
                }
            }
            // The shafts reach from the cart to the horse, whatever the bend.
            assert!((1.8..3.8).contains(&(now[0].at - now[1].at).flat()), "picture {n}");
            last = Some(now);
        }
        let end = last.expect("pictures");
        let (stop, _) = road(8.0 * 400.0 * PICTURE as f32);
        assert!(((end[0].at - stop).flat() - ROUND as f32).abs() < 0.05, "it gets there: {end:?}");
        assert!(end[0].data[1] < 0.05 && end[0].data[2] < 0.05, "and stands: {end:?}");
        assert!(end.iter().all(|c| between(c.facing.turn, PI / 2.0).abs() < 0.02), "{end:?}");
    }

    #[test]
    fn a_cart_turns_round_in_a_yard() {
        let mut all = Moving::default();
        let mut last: Option<Vec<Moved>> = None;
        for n in 0..600 {
            // Into the yard, a rest, and back the way it came.
            let way = 8.0 * PICTURE as f32;
            let (z, turn, speed) = match n {
                0..200 => (n as f32 * way, 0.0, 8.0),
                200..350 => (200.0 * way, 0.0, 0.0),
                _ => ((550 - n) as f32 * way, PI, 8.0),
            };
            all.show(n as f64 * PICTURE, Vec3::ZERO, &[cart(Vec3::new(0.0, 0.0, z), turn, speed, 0)], |_| 0.0);
            for (a, b) in last.iter().flatten().zip(&all.copies) {
                assert!((b.at - a.at).length() < 0.3, "picture {n}: {:?} to {:?}", a.at, b.at);
                assert!(between(a.facing.turn, b.facing.turn).abs() < 0.12, "picture {n}: turns in a jerk");
            }
            let bent = between(all.copies[0].facing.turn, all.copies[1].facing.turn);
            assert!(bent.abs() <= SHAFTS + 1e-3, "picture {n}: the shafts break");
            last = Some(all.copies.clone());
        }
        assert!(last.iter().flatten().all(|c| between(c.facing.turn, PI).abs() < 0.05), "{last:?}");
    }

    #[test]
    fn a_barge_lies_level_and_a_rail_cart_leans_with_its_track() {
        let slope = |at: Vec3| at.z * 0.2;
        for (what, level) in [(What::Barge, true), (What::RailCart, false)] {
            let mut all = Moving::default();
            let mover = Mover { what, ..cart(Vec3::ZERO, 0.0, 3.0, 0) };
            all.show(0.0, Vec3::ZERO, &[mover], slope);
            assert_eq!(all.copies.len(), 1, "no horse");
            assert_eq!(all.copies[0].facing.rise.abs() < 1e-6, level, "{what:?}");
        }
    }

    #[test]
    fn trains_and_barges_start_stop_and_take_corners_gently() {
        for (what, most) in [(What::RailCart, WAGON_TURNS), (What::Barge, BARGE_TURNS)] {
            let mut all = Moving::default();
            let mut last: Option<(Moved, f32)> = None;
            for n in 0..1200 {
                // Full speed from one tick to the next, round a sharp corner, a rest, and back again.
                let way = 6.0 * PICTURE as f32;
                let far = match n {
                    0..60 => 0.0,
                    60..360 => (n - 60) as f32 * way,
                    360..500 => 300.0 * way,
                    500..800 => (800 - n) as f32 * way,
                    _ => 0.0,
                };
                let (at, turn) = road(far);
                let speed = if (60..360).contains(&n) || (500..800).contains(&n) { 6.0 } else { 0.0 };
                let mover = Mover { what, ..cart(at, turn, speed, 0) };
                all.show(n as f64 * PICTURE, Vec3::ZERO, &[mover], hill);
                let now = all.copies[0];
                if let Some((then, moved)) = last {
                    let moves = (now.at - then.at).flat();
                    assert!((moves - moved).abs() < 0.03, "{what:?} {n}: {moved} then {moves} m in a picture");
                    let turns = between(then.facing.turn, now.facing.turn).abs();
                    assert!(turns <= most * PICTURE as f32 + 1e-4, "{what:?} {n}: turns in a jerk");
                    last = Some((now, moves));
                } else {
                    last = Some((now, 0.0));
                }
            }
            let (end, _) = last.expect("pictures");
            assert!(
                ((end.at - road(0.0).0).flat() - ROUND as f32).abs() < 0.1 && end.data[1].abs() < 0.05,
                "{what:?} {end:?}"
            );
        }
    }

    #[test]
    fn wheels_and_hooves_do_not_slide() {
        let mut all = Moving::default();
        let mut turned = vec![];
        // Faster and slower, over a time in which the clock starts again.
        let (mut at, mut now) = (0.0, crate::clock::PERIOD - 1.0);
        let mut way = vec![];
        for n in 0..240 {
            let speed = 4.0 + 3.0 * (n as f32 / 30.0).sin();
            at += speed * PICTURE as f32;
            now += PICTURE;
            let mover = Mover { what: What::HandCart, ..cart(Vec3::new(0.0, 0.0, at), 0.0, speed, 0) };
            all.show(now, Vec3::ZERO, &[mover], |_| 0.0);
            let d = all.copies[0].data;
            turned.push((d[0] as f64 + d[1] as f64 * wrapped(now)).rem_euclid(1.0));
            way.push(at);
        }
        for (t, w) in turned.windows(2).zip(way.windows(2)) {
            let rolled = (t[1] - t[0]).rem_euclid(1.0) as f32 * TAU * WHEEL;
            assert!((rolled - (w[1] - w[0])).abs() < 0.004, "rolled {rolled}, went {}", w[1] - w[0]);
        }
    }

    #[test]
    fn goods_are_lifted_on_and_off_and_never_jump() {
        let mut all = Moving::default();
        let yard = Vec3::new(3.0, 0.5, -2.0);
        let mut last: Vec<Vec3> = vec![];
        let (mut most, mut left) = (0, 0);
        for n in 0..900 {
            // Loaded for five seconds, then unloaded again.
            let amount = match n {
                0..60 => 0,
                60..360 => (n - 60) / 3,
                360..500 => 100,
                _ => 0,
            };
            let mover = Mover { beside: Some(yard), ..cart(Vec3::ZERO, 0.0, 0.0, amount) };
            all.show(n as f64 * PICTURE, Vec3::ZERO, &[mover], |_| 0.0);
            let now: Vec<Vec3> = all.goods.iter().map(|g| g.1.at).collect();
            for at in &now {
                let near = |p: &Vec3| (*p - *at).length() < 0.25;
                assert!(near(&yard) || last.iter().any(near), "picture {n}: one came from nowhere at {at:?}");
            }
            for at in &last {
                let near = |p: &Vec3| (*p - *at).length() < 0.25;
                assert!(near(&yard) || now.iter().any(near), "picture {n}: one vanished at {at:?}");
            }
            most = most.max(now.len());
            left = now.len();
            last = now;
        }
        assert_eq!((most, left), (30, 0));
    }

    #[test]
    fn what_was_loaded_before_we_came_lies_there_at_once() {
        let mut all = Moving::default();
        all.show(5.0, Vec3::ZERO, &[cart(Vec3::ZERO, 0.0, 0.0, 34)], |_| 0.0);
        assert_eq!(all.goods.len(), 11);
        assert!(all.goods.iter().all(|g| g.1.at.y > 0.9));
        let hidden = Mover { load: Load::Hidden, ..cart(Vec3::ZERO, 0.0, 0.0, 0) };
        all.show(6.0, Vec3::ZERO, &[hidden], |_| 0.0);
        assert!(all.goods.is_empty() && all.copies[1].data[2] == 1.0);
        all.show(7.0, Vec3::new(SEEN + 10.0, 0.0, 0.0), &[cart(Vec3::ZERO, 0.0, 0.0, 34)], |_| 0.0);
        assert!(all.copies.is_empty() && all.known.is_empty());
    }
}
