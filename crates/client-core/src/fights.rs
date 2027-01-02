//! Fights as the player sees them: the own fighter at once, with the server's own code, and the others a moment ago.

use crate::covers::Covers;
use crate::walker::{fade, Around, Walker};
use ff_api::{PlayerId, TeamId};
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_building::Building;
use ff_building::{Above, Walks};
use ff_combat::{reached, Contact, Field, Fighter, Gear, Ghost, Input, Kind, Pairs, Rules, Tuned, SWING, WIND};
use ff_content::Content;
use ff_protocol::{Blade, OwnFighter, Swing, SwordDoing, PARTS};
use ff_terrain::Cleared;
use std::collections::{BTreeMap, VecDeque};

/// Where a blade rests when nobody says anything else, in 1/1000 degree.
const REST_PITCH: i32 = 50_000;
/// So many steps of the others are kept, to go through the last own steps again: more than anybody's line needs.
const KEPT_STEPS: u64 = 90;
/// Whoever wasn't named for so long, while others were, has put the sword away.
const SILENT_STEPS: u64 = 24;
/// When the server goes on talking and says nothing of fights for so long, there are none. That they are over is said for
/// a second, but the line may have been dead then.
const OVER_STEPS: u64 = 60;
/// More than any server has in one place, so that one that lies can't fill the memory or stop the clock.
const MOST_OTHERS: usize = 64;
const MOST_PLACES: usize = 128;
/// Whoever is further away than this can't touch the own fighter in the next step, in millimetres.
const NEAR_MM: u64 = 6000;

/// Somebody with a sword in the hand, as they are to be drawn right now.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sword {
    pub player: PlayerId,
    pub team: TeamId,
    /// In millimetres: x east, y up, z north.
    pub feet: [f64; 3],
    /// Where the body faces, in degrees, clockwise from north.
    pub turn: f64,
    /// Where the blade points as seen from the body, in degrees: `yaw` to the right, `pitch` up.
    pub yaw: f64,
    pub pitch: f64,
    /// How much further out and higher the hands are, in millimetres.
    pub reach: f64,
    pub lift: f64,
    pub doing: SwordDoing,
    /// The steps since that began.
    pub since: f64,
    /// From where on the clock a strike comes or a guard covers, in degrees: 0 above, 90 right, -90 left.
    pub side: i16,
    /// Weapon, head, body and limbs, as `ff_combat` counts them.
    pub gear: ff_api::GearCode,
}

/// A strike of or against the player that meets a body or a guard on this screen. The server's word on what comes of it
/// follows a good moment later, so this is only for eyes, ears and hands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Touch {
    pub by: PlayerId,
    pub who: PlayerId,
    /// The part of the body. `None`: the guard.
    pub part: Option<u8>,
    pub at: Pos,
}

/// The same strike of somebody else can't land again within so many steps, and a strike takes longer.
const TOUCH_STEPS: u64 = 30;
/// Nobody reads them without the C interface.
const MOST_TOUCHES: usize = 16;

/// How the own body is: life and its parts in hundredths of what is whole.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Health {
    pub life: u8,
    pub parts: [u8; PARTS],
    /// The step of the server at which somebody who has fallen gets up again.
    pub lies_until: Option<u64>,
    /// For each part the sum of `ff_protocol::wound`.
    pub wounds: [u8; PARTS],
}

impl Default for Health {
    fn default() -> Self {
        Self { life: 100, parts: [100; PARTS], lies_until: None, wounds: [0; PARTS] }
    }
}

impl Health {
    pub fn dizzy(&self) -> bool {
        self.wounds[0] & ff_protocol::wound::DIZZY > 0
    }
}

/// What somebody with a sword in the hand wants when they say nothing about it.
pub fn at_rest() -> Swing {
    Swing { number: 0, seen: 0, yaw: 0, pitch: REST_PITCH, turn: 0, reach: 0, buttons: 0, right: 0, forward: 0 }
}

/// Is what we thought so near to what is right that nobody can see a difference? A step is cut into more pieces when
/// others nearby move fast, and here they are known a little later than on the server. That leaves differences of a
/// few hundredths of a millimetre, which are no reason to go through the last steps again.
fn as_good_as(mut thought: Fighter, right: &Fighter) -> bool {
    // in 1/100 mm and 1/1000 degree, and of speeds in these a second
    const PLACE: i64 = 200;
    const ANGLE: i64 = 300;
    const SPEED: i64 = 5000;
    macro_rules! forget {
        ($($most:ident: $($field:ident)*);*) => {
            $($(if (thought.$field - right.$field).abs() <= $most { thought.$field = right.$field })*)*
        };
    }
    forget!(PLACE: x z floor sunk reach lift; ANGLE: body yaw pitch aim_y aim_p stamina;
        SPEED: vx vz kx kz turning wy wp aim_vy aim_vp wr);
    thought.from = right.from;
    thought == *right
}

struct Own {
    field: Field,
    now: Fighter,
    before: Fighter,
    pairs: Pairs,
    /// What is drawn is this far from what is right, in degrees and millimetres. It fades away.
    slip: [f64; 5],
}

pub struct Fights {
    rules: Rules,
    /// Steps of a place in one millimetre of who fights.
    scale: i32,
    own: Option<Own>,
    others: BTreeMap<PlayerId, VecDeque<(u64, Blade)>>,
    /// The newest step of which we have heard.
    last: u64,
    /// The own gear, as the server last said. It is not in a fighter's bytes.
    gear: Gear,
    touches: Vec<Touch>,
    /// The own strike has met something already.
    met: bool,
    /// When the strikes of others met the own body or guard.
    met_by: BTreeMap<PlayerId, u64>,
}

/// Turn, yaw, pitch, reach and lift.
fn angles(b: &Blade) -> [f64; 5] {
    let turn = f64::from(b.turn) * 360.0 / 65_536.0;
    [turn, f64::from(b.yaw) / 100.0, f64::from(b.pitch) / 100.0, b.reach.into(), b.lift.into()]
}

/// The short way round, in degrees.
fn round(degrees: f64) -> f64 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

/// Between two moments that lie `steps` apart. The blade goes on with the speed it has at both ends, so that a quick
/// cut is no broken line.
fn between(a: &Blade, b: &Blade, steps: f64, part: f64) -> ([f64; 3], [f64; 5]) {
    let line = |a: f64, b: f64| a + (b - a) * part;
    let time = steps / STEPS_PER_SECOND as f64;
    let curve = |a: f64, b: f64, va: i16, vb: i16| {
        let (u2, u3) = (part * part, part * part * part);
        let (va, vb) = (f64::from(va) * time, f64::from(vb) * time);
        a * (2.0 * u3 - 3.0 * u2 + 1.0) + va * (u3 - 2.0 * u2 + part) + b * (3.0 * u2 - 2.0 * u3) + vb * (u3 - u2)
    };
    let (x, y) = (angles(a), angles(b));
    let feet = [(a.pos.x, b.pos.x), (a.pos.y, b.pos.y), (a.pos.z, b.pos.z)].map(|(a, b)| line(a.into(), b.into()));
    let turn = x[0] + round(y[0] - x[0]) * part;
    let yaw = curve(x[1], y[1], a.yaw_speed, b.yaw_speed);
    let pitch = curve(x[2], y[2], a.pitch_speed, b.pitch_speed);
    (feet, [turn, yaw, pitch, line(x[3], y[3]), line(x[4], y[4])])
}

/// Somebody who walks is carried on so many steps past the last news of them: one lost or late message then shows as
/// nothing, not as a standstill and a jump.
const CARRIED_STEPS: f64 = 6.0;

/// Somebody at a moment. Before what is known they stand still; after it they walk on for a moment.
fn at(places: &VecDeque<(u64, Blade)>, now: f64) -> Option<Sword> {
    let next = places.iter().position(|(step, _)| *step as f64 > now).unwrap_or(places.len());
    let (from, a) = places.get(next.saturating_sub(1))?;
    let (to, b) = places.get(next).unwrap_or(&places[places.len() - 1]);
    let steps = to.saturating_sub(*from) as f64;
    let part = if steps > 0.0 { ((now - *from as f64) / steps).clamp(0.0, 1.0) } else { 0.0 };
    let (mut feet, [turn, yaw, pitch, reach, lift]) = between(a, b, steps, part);
    if next == places.len() {
        let ahead = (now - *from as f64).clamp(0.0, CARRIED_STEPS) / STEPS_PER_SECOND as f64;
        feet[0] += f64::from(a.going.0) * ahead;
        feet[2] += f64::from(a.going.1) * ahead;
    }
    // what the first of the two was doing goes on until the second one says something else
    let is = if part < 1.0 { a } else { b };
    let since = f64::from(is.since) + if part < 1.0 { part * steps } else { 0.0 };
    Some(Sword {
        player: a.player,
        team: a.team,
        feet,
        turn: turn.rem_euclid(360.0),
        yaw,
        pitch,
        reach,
        lift,
        doing: is.doing,
        since,
        side: is.side,
        gear: is.gear,
    })
}

/// The same as a fighter for the own one to meet.
fn ghost(places: &VecDeque<(u64, Blade)>, step: u64, field: &Field, whole: Fighter) -> Option<Fighter> {
    let s = at(places, step as f64)?;
    let near = places.iter().rev().find(|(at, _)| *at <= step).or(places.front())?.1;
    let mm = |n: f64| n.round() as i32;
    let seen = Blade {
        pos: Pos::new(mm(s.feet[0]), mm(s.feet[1]), mm(s.feet[2])),
        turn: (s.turn / 360.0 * 65_536.0).round() as i64 as u16,
        yaw: (s.yaw * 100.0).round() as i16,
        pitch: (s.pitch * 100.0).round() as i16,
        reach: s.reach.round() as i16,
        lift: s.lift.round() as i16,
        doing: s.doing,
        since: s.since.round() as u16,
        side: s.side,
        ..near
    };
    Some(seen.fighter(field, whole))
}

impl Own {
    fn input(swing: &Swing) -> Input {
        // the world counts to the right, a fight to the left
        let axis = |a: i8| (i32::from(a) * 100 / 127) as i8;
        Input {
            // only the server needs it
            seen: 0,
            yaw: -swing.yaw,
            pitch: swing.pitch,
            face: Field::angle(swing.turn) as i32,
            reach: swing.reach,
            buttons: swing.buttons,
            left: -axis(swing.right),
            forward: axis(swing.forward),
        }
    }

    fn step(
        &mut self,
        rules: &Rules,
        others: &BTreeMap<PlayerId, VecDeque<(u64, Blade)>>,
        (land, building, covers): (Cleared, &Building, &Covers),
        swing: &Swing,
    ) -> Vec<(PlayerId, Contact)> {
        let whole = Fighter::new(rules, 0);
        let me = self.field.stands(&self.now).0;
        // all of them, or their places in the list would change; who is far away is not in reach of anything
        let (names, ghosts): (Vec<PlayerId>, Vec<Ghost>) = others
            .iter()
            .filter_map(|(name, places)| {
                let one = |step| ghost(places, step, &self.field, whole);
                let (mut a, mut b) = (one(swing.seen)?, one(swing.seen.saturating_add(1))?);
                let near = places.back().is_some_and(|(_, b)| b.pos.within(me, NEAR_MM * self.field.scale as u64));
                (a.alive, b.alive) = (a.alive && near, b.alive && near);
                Some((*name, (a, b)))
            })
            .unzip();
        self.before = self.now;
        // As in the world: a fight has one ground for all. Small ones fight on the skin of a workshop if everybody of
        // them is on it, and under it or beside it otherwise. The tall meet it as a wall.
        let small = land.map.scale() > 1 && self.field.scale == 1;
        let floor = |at| ff_api::Ground::floor(land.map, at);
        let on = small && covers.walks(me, floor(me), true) == Walks::On && {
            let them = ghosts.iter().filter(|(a, _)| a.alive);
            them.map(|(a, _)| self.field.stands(a).0)
                .all(|at| covers.skins().walks(at, floor(at), true, |_| false) == Walks::On)
        };
        let skins = (!small).then_some(covers.skins() as &dyn ff_api::Solids);
        let above = Above { land: land.map, skins: covers.skins() };
        let ground: &dyn ff_api::Ground = if on { &above } else { land.map };
        let map = land.map;
        let solids = Around { land, building, skins, body: ff_players::body(me, self.field.scale) };
        let mut input = Self::input(swing);
        if ff_players::swims(me, self.field.scale, map) {
            input = input.calmed(self.now.phase);
        }
        let water = ff_players::Afloat(ground, self.field.scale);
        let met = self.field.foresee(&mut self.now, &mut self.pairs, rules, &water, &solids, &ghosts, &input);
        // the own fighter is the first of the list
        let other = |c: &Contact| names.get(c.by.max(c.on).checked_sub(1)?).copied();
        let mut met: Vec<_> = met.into_iter().filter_map(|c| Some((other(&c)?, c))).collect();
        // where the server had both a hand's width apart from here, only its word tells that a strike has met
        let ended = |(a, b): &&Ghost| a.phase == SWING && b.phase == SWING && a.spent == 0 && b.spent != 0;
        let theirs = names.iter().zip(&ghosts).filter(|(_, g)| ended(g));
        met.extend(theirs.filter_map(|(name, g)| Some((*name, reached(rules, &self.now, &g.1)?))));
        met
    }

    fn drawn(&self, part: f64) -> ([f64; 3], [f64; 5], Blade) {
        let of = |f| Blade::of(PlayerId(0), &self.field, f);
        let (a, b) = (of(&self.before), of(&self.now));
        let (feet, angles) = between(&a, &b, 1.0, part);
        (feet, angles, b)
    }
}

impl Fights {
    pub fn new(content: &Content, scale: i32) -> Result<Self, String> {
        let rules = Field::rules(Rules::new(content)?);
        Ok(Self {
            rules,
            scale,
            own: None,
            others: BTreeMap::new(),
            last: 0,
            gear: Gear::default(),
            touches: vec![],
            met: false,
            met_by: BTreeMap::new(),
        })
    }

    /// A new connection: everything will be said again.
    pub fn forget(&mut self) {
        (self.own, self.last, self.gear) = (None, 0, Gear::default());
        self.others.clear();
        self.touches.clear();
        self.met_by.clear();
    }

    /// The server's word on what the own player fights with and wears.
    pub fn wear(&mut self, gear: ff_api::GearCode) {
        self.gear = Gear { tuned: self.gear.tuned, ..Gear::from_code(gear).unwrap_or_default() };
        if let Some(own) = &mut self.own {
            (own.now.gear, own.before.gear) = (self.gear, self.gear);
        }
    }

    /// What the own gear adds to the numbers, as the server worked it out.
    pub fn tune(&mut self, tuned: Tuned) {
        self.gear.tuned = tuned;
        if let Some(own) = &mut self.own {
            (own.now.gear, own.before.gear) = (self.gear, self.gear);
        }
    }

    /// Has the player a sword in the hand, as far as we know?
    pub fn is_armed(&self) -> bool {
        self.own.is_some()
    }

    pub fn own(&self) -> Option<&Fighter> {
        self.own.as_ref().map(|o| &o.now)
    }

    /// Breath of the own fighter and what its next strike or shot takes, 1 is a full breath. Only for showing it.
    pub fn breath(&self) -> Option<(f32, f32)> {
        let f = self.own()?;
        // a fighter counts breath in thousandths of a point, and a full one has 100 points
        Some((f.stamina as f32 / 100_000.0, self.rules.next_cost(f) as f32 / 100_000.0))
    }

    /// Is the own bow or staff being made ready, or held so?
    pub fn holds_ready(&self) -> bool {
        self.own().is_some_and(|f| self.rules.holds_ready(f))
    }

    /// For so many seconds more a strike comes much more quickly: after a parry, or a punch that landed.
    pub fn quick_for(&self) -> f32 {
        self.own().map_or(0.0, |f| f.quick as f32 / STEPS_PER_SECOND as f32)
    }

    /// For a bow or a staff in the own hand: after how many seconds of holding it can be let go, and from when on it
    /// gives more than a plain shot. 0 for every other weapon.
    pub fn holds(&self) -> (f32, f32) {
        let steps = self.own().and_then(|f| self.rules.holds(f)).unwrap_or((0, 0));
        let seconds = |n: i64| n as f32 / ff_base::STEPS_PER_SECOND as f32;
        (seconds(steps.0), seconds(steps.1))
    }

    /// Others with a sword in the hand.
    pub fn heard(&mut self, step: u64, list: Vec<Blade>) {
        for blade in list {
            if self.others.len() >= MOST_OTHERS && !self.others.contains_key(&blade.player) {
                continue;
            }
            let places = self.others.entry(blade.player).or_default();
            if places.back().is_none_or(|(at, _)| *at < step) {
                places.push_back((step, blade));
                if places.len() > MOST_PLACES {
                    places.pop_front();
                }
            }
        }
    }

    /// Is this the newest word? Older ones may come later.
    pub fn is_news(&mut self, step: u64) -> bool {
        let new = step > self.last;
        self.last = self.last.max(step);
        new
    }

    /// The newest step of which the server has said anything at all.
    pub fn quiet(&mut self, step: u64) {
        if self.last.saturating_add(OVER_STEPS) < step {
            self.own = None;
            self.others.retain(|_, places| places.back().is_some_and(|(at, _)| at.saturating_add(OVER_STEPS) >= step));
        }
    }

    /// The server's word on the own fighter. `then`: what we thought it was at that step.
    /// True when the steps since then have to be gone through again.
    pub fn correct(&mut self, you: Option<OwnFighter>, then: Option<Fighter>) -> bool {
        let Some(OwnFighter { middle, mut fighter }) = you.filter(|y| !y.fighter.bare) else {
            self.own = None;
            return false;
        };
        fighter.gear = self.gear;
        let field = Field { middle, scale: self.scale };
        match &mut self.own {
            Some(own) if own.field == field => {
                if then.is_some_and(|then| as_good_as(then, &fighter)) {
                    return false;
                }
                (own.now, own.before) = (fighter, fighter);
            }
            Some(own) => {
                *own = Own { field, now: fighter, before: fighter, pairs: Pairs::default(), slip: own.slip };
            }
            None => {
                let pairs = Pairs::default();
                self.own = Some(Own { field, now: fighter, before: fighter, pairs, slip: [0.0; 5] });
            }
        }
        true
    }

    /// Lets the own fighter go one step, and the body in `walker` with it. `me`: the player, if this step is a new one and
    /// not one that is gone through again.
    pub fn step(
        &mut self,
        walker: &mut Walker,
        around: (Cleared, &Building, &Covers),
        swing: &Swing,
        me: Option<PlayerId>,
    ) {
        let Some(own) = &mut self.own else { return };
        own.now.breath_more = i64::from(walker.knack.breath_pct) - 100;
        own.now.knock_more = i64::from(walker.knack.knock_pct) - 100;
        let met = own.step(&self.rules, &self.others, around, swing);
        if let Some(me) = me {
            self.met &= own.now.phase != WIND;
            for (other, c) in met {
                self.touch(me, other, &c, swing.seen);
            }
        }
        (walker.before, walker.pos) = self.stands().unwrap_or((walker.before, walker.pos));
        walker.motion = Default::default();
    }

    /// Keeps what a strike met, once for each strike.
    fn touch(&mut self, me: PlayerId, other: PlayerId, c: &Contact, step: u64) {
        let Some(own) = self.own.as_ref().filter(|_| matches!(c.kind, Kind::Hit | Kind::Block)) else { return };
        let mine = c.by == 0;
        let again = if mine {
            std::mem::replace(&mut self.met, true)
        } else {
            self.met_by.insert(other, step).is_some_and(|at| at + TOUCH_STEPS > step)
        };
        if again || self.touches.len() >= MOST_TOUCHES {
            return;
        }
        let part = (c.kind == Kind::Hit).then_some(c.part);
        let (by, who) = if mine { (me, other) } else { (other, me) };
        self.touches.push(Touch { by, who, part, at: own.field.place(c.pos) });
    }

    /// What strikes have met since this was last asked.
    pub fn take_touches(&mut self) -> Vec<Touch> {
        std::mem::take(&mut self.touches)
    }

    /// Where the own fighter stands, one step ago and now.
    pub fn stands(&self) -> Option<(Pos, Pos)> {
        let own = self.own.as_ref()?;
        let place = |f| Blade::of(PlayerId(0), &own.field, f).pos;
        Some((place(&own.before), place(&own.now)))
    }

    /// Where the blade is drawn now, to let it glide after a correction.
    pub fn drawn(&self, part: f64) -> Option<[f64; 5]> {
        let own = self.own.as_ref()?;
        let mut angles = own.drawn(part).1;
        angles.iter_mut().zip(own.slip).for_each(|(a, s)| *a += s);
        Some(angles)
    }

    /// The blade was drawn there and is really somewhere else.
    pub fn glide(&mut self, was: Option<[f64; 5]>, part: f64) {
        if let (Some(own), Some(was)) = (&mut self.own, was) {
            let is = own.drawn(part).1;
            own.slip = std::array::from_fn(|i| if i < 3 { round(was[i] - is[i]) } else { was[i] - is[i] });
        }
    }

    pub fn pass(&mut self, microseconds: u64) {
        if let Some(own) = &mut self.own {
            // the blade is right again sooner than the body
            fade(&mut own.slip, microseconds * 2);
        }
    }

    /// Everybody with a sword in the hand at the moment that is drawn; the own one first.
    pub fn show(&mut self, now: f64, me: Option<(PlayerId, TeamId)>, walker: &Walker, out: &mut Vec<Sword>) {
        out.clear();
        let last = self.last;
        self.others.retain(|_, places| {
            while places.len() > 2 && places[1].0.saturating_add(KEPT_STEPS) < last {
                places.pop_front();
            }
            places.back().is_some_and(|(at, _)| at.saturating_add(SILENT_STEPS) >= last)
        });
        let part = f64::from(walker.part()) / 1000.0;
        if let (Some(own), Some((player, team))) = (&self.own, me) {
            let (_, angles, b) = own.drawn(part);
            let [turn, yaw, pitch, reach, lift] = std::array::from_fn(|i| angles[i] + own.slip[i]);
            out.push(Sword {
                player,
                team,
                feet: walker.feet(),
                turn: turn.rem_euclid(360.0),
                yaw,
                pitch,
                reach,
                lift,
                doing: b.doing,
                since: (f64::from(b.since) + part - 1.0).max(0.0),
                side: b.side,
                gear: b.gear,
            });
        }
        out.extend(self.others.values().filter_map(|places| at(places, now)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_walks_is_carried_on_for_a_moment_only() {
        let walks = Blade {
            player: PlayerId(2),
            team: TeamId(1),
            pos: Pos::new(1000, 0, 2000),
            turn: 0,
            going: (1200, -600),
            yaw: 0,
            pitch: 0,
            yaw_speed: 0,
            pitch_speed: 0,
            reach: 0,
            lift: 0,
            doing: SwordDoing::Nothing {},
            since: 0,
            side: 0,
            gear: <_>::default(),
        };
        let places = VecDeque::from([(60, walks)]);
        let feet = |now| at(&places, now).unwrap().feet;
        assert_eq!(feet(60.0), [1000.0, 0.0, 2000.0]);
        assert_eq!(feet(63.0), [1060.0, 0.0, 1970.0]);
        assert_eq!(feet(600.0), [1120.0, 0.0, 1940.0]);
    }
}
