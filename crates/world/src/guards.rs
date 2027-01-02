//! The clockwork guards of an expedition map. One stands at every guard spot until it is struck down.
//!
//! What a guard knows, it has seen or heard: it looks where it faces, and hears who runs, fights or opens something. It
//! calls those near it, two of them strike while the others go round, and one that is badly hurt falls back once. Whom
//! it loses, it looks for where they were last. `danger.rs` sends some after those who carry much.
//!
//! A guard fights like anybody else: it is one of the fighters, under a player number that no player ever has, so a
//! sword, a guard and a wound work against it as they do between players. Its kind is what it holds and wears.

use crate::fights::{Body, Wish};
use crate::strays::is_stray;
use crate::watch::is_watch;
use crate::ways::MOST_CORNERS;
use crate::World;
use ff_api::{Audience, Axis, Box3, Event, PlayerId, Solids};
use ff_base::{cos, isqrt, sin, wire_struct, Pos, STEPS_PER_SECOND};
use ff_combat::{maths, Field, Fighter, Gear, BOW, LOOSED};
use ff_terrain::Spot;
use std::collections::BTreeMap;

/// Player numbers from here on are guards: this plus the number of the guard spot.
pub(crate) const GUARDS: u32 = 1 << 31;
/// Guards are one team, so their blades don't touch each other.
const TEAM: i64 = 100_000;
/// Nobody is seen from further above or below than this.
pub(crate) const UP_MM: u32 = 3000;
/// Everybody this near is noticed, also behind the back.
const FEEL_MM: u64 = 2500;
/// A guard looks around so often.
const LOOK: u64 = STEPS_PER_SECOND / 4;
/// So long a guard still knows where somebody is whom it can't see any more.
const LOSES: u64 = 3 * STEPS_PER_SECOND;
/// So long it looks for them after that, or for what it has heard.
const SEARCHES: u64 = 10 * STEPS_PER_SECOND;
/// Struck, or called to a way out, it leaves its spot behind for so long.
const ANGRY: u64 = 20 * STEPS_PER_SECOND;
/// So many at most strike at one player at the same time, and one at somebody who is alone; the others go round at this
/// distance.
const STRIKERS: usize = 2;
/// Nobody else inside is as near as this to somebody who is alone.
const ALONE_MM: u64 = 15_000;
const ROUND_MM: u64 = 3800;
/// How far the hand goes from the middle to hold against a strike, and how high the middle is.
const HOLD_OUT: i64 = 40_000;
const HOLD_MIDDLE: i64 = 30_000;
/// Where the hand goes for a strike from one side, from the other and from above.
pub(crate) const HAND: [(i32, i32); 3] = [(-70_000, 30_000), (70_000, 30_000), (0, 95_000)];
/// An archer stays between these, and shoots no further than the second.
const BOW_NEAR_MM: u64 = 7000;
const BOW_FAR_MM: u64 = 16_000;
/// With less breath than this a guard doesn't strike, but steps back.
const BREATH: i64 = 30_000;

wire_struct! {
    pub struct Guard {
        /// The middle between the feet.
        pub pos: Pos,
        pub turn: u16,
        pub home: Pos,
        /// Whom it is after.
        pub after: Option<PlayerId>,
    }
}

wire_struct! {
    /// What a guard has in mind. One that has nothing in mind has none.
    #[derive(Default)]
    pub struct Mind {
        /// Where it thinks somebody is.
        pub lead: Option<Pos>,
        /// Until then it looks there, or still knows where they are whom it is after.
        pub until: u64,
        /// Others are at them already: it goes round.
        pub waits: bool,
        /// Until then it falls back. It does that once.
        pub back: u64,
        pub fled: bool,
        /// Until then it goes as far from its spot as it takes.
        pub loose: u64,
        /// Whom `danger.rs` has sent it after.
        pub hunts: Option<PlayerId>,
        /// The corners of its way, and when it last looked for one.
        pub way: Vec<Pos>,
        pub planned: u64,
    }
}

pub(crate) type Guards = BTreeMap<PlayerId, Guard>;
pub(crate) type Minds = BTreeMap<PlayerId, Mind>;

pub(crate) fn is_guard(id: PlayerId) -> bool {
    id.0 >= GUARDS
}

/// How far apart on the ground.
pub(crate) fn flat(a: Pos, b: Pos) -> u64 {
    let (x, z) = (u128::from(a.x.abs_diff(b.x)), u128::from(a.z.abs_diff(b.z)));
    isqrt(x * x + z * z)
}

/// The kinds of guards, each known by what it holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Holds the longsword and against many strikes.
    Sentinel,
    /// Quick, with a dagger: strikes, and is away again.
    Skirmisher,
    /// Slow, with an axe and padded; hardly ever holds against a strike and never falls back.
    Breaker,
    /// Keeps away and shoots.
    Archer,
    /// In mail. Strikes at whoever opens up, never falls back, and leaves something when it falls.
    Captain,
}

impl Kind {
    /// Who stands at the n-th guard spot of a building.
    fn of(tier: u8, n: usize) -> Self {
        use Kind::*;
        let kinds: &[Kind] = match tier {
            0 | 1 => &[Sentinel, Skirmisher],
            2 => &[Skirmisher, Sentinel, Archer],
            3 => &[Sentinel, Archer, Breaker, Skirmisher],
            _ => &[Captain, Archer, Skirmisher, Breaker],
        };
        kinds[n % kinds.len()]
    }
    fn gear(self) -> Gear {
        let (weapon, make) = match self {
            Self::Sentinel => (0, 0),
            Self::Skirmisher => (3, 0),
            Self::Breaker => (1, 1),
            Self::Archer => (BOW, 0),
            Self::Captain => (0, 2),
        };
        Gear { weapon, armour: [make; 3], ..Gear::default() }
    }
    fn with(gear: Gear) -> Self {
        let all = [Self::Skirmisher, Self::Breaker, Self::Archer, Self::Captain];
        all.into_iter().find(|kind| kind.gear() == gear).unwrap_or(Self::Sentinel)
    }
    /// How near it goes, and from how near it strikes.
    fn reach(self) -> (u64, u64) {
        match self {
            Self::Skirmisher => (900, 1900),
            Self::Breaker => (1200, 2300),
            Self::Archer => (BOW_NEAR_MM, BOW_FAR_MM),
            _ => (1400, 2500),
        }
    }
    /// The name of its own numbers in the content.
    fn name(self) -> &'static str {
        match self {
            Self::Sentinel => "guard",
            Self::Skirmisher => "skirmisher",
            Self::Breaker => "breaker",
            Self::Archer => "archer",
            Self::Captain => "captain",
        }
    }
    fn falls_back(self) -> bool {
        matches!(self, Self::Sentinel | Self::Skirmisher)
    }
}

/// The hand that holds against a strike from this side, an angle of a fight in thousandths of a degree. The guard has to
/// hold the mirrored side of the fight, and the world's hand is the mirror of the fight's: so it is the same angle here.
pub(crate) fn against(side: i64) -> (i32, i32) {
    let turn = (side.rem_euclid(360_000) * 65_536 / 360_000) as u16;
    let out = |part: i32| (i64::from(part) * HOLD_OUT / i64::from(cos(0))) as i32;
    (out(sin(turn)), HOLD_MIDDLE as i32 + out(cos(turn)))
}

/// The turn that looks from one place to another.
pub(crate) fn towards(from: Pos, to: Pos) -> u16 {
    let (x, z) = (i64::from(to.x) - i64::from(from.x), i64::from(to.z) - i64::from(from.z));
    // a fight counts to the left
    Field::looks(maths::atan2(-x, z))
}

/// How far one turn is from another, the shorter way round.
pub(crate) fn between(a: u16, b: u16) -> i16 {
    a.wrapping_sub(b) as i16
}

/// The stick that walks this way, a turn of the world, for a body that looks that way.
fn stick(way: u16, looks: u16) -> (Axis, Axis) {
    let turn = way.wrapping_sub(looks);
    let part = |n: i32| Axis::new((i64::from(n) * 127 / i64::from(cos(0))) as i8);
    (part(sin(turn)), part(cos(turn)))
}

/// Numbers that look drawn, but are the same for the same guard at the same time.
pub(crate) fn draw(id: PlayerId, n: u64) -> u64 {
    let x = (u64::from(id.0) << 32 ^ n).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (x ^ x >> 29).wrapping_mul(0xbf58_476d_1ce4_e5b9) >> 40
}

/// The numbers of the content that all guards share in a step.
struct Numbers {
    notice: u64,
    more: u64,
    leash: u64,
    call: u64,
    /// So many guards are up around somebody at most; the others stay at their posts until one falls.
    crowd: usize,
}

/// Somebody inside, as guards notice them.
struct Inside {
    id: PlayerId,
    pos: Pos,
    /// How far they are heard.
    noise: u64,
    danger: u64,
    /// From so many percent of the usual distance they are noticed.
    seen: u64,
}

impl World {
    /// The guards that still stand: where each is and where it looks.
    pub fn guards(&self) -> impl Iterator<Item = (PlayerId, Pos, u16)> + '_ {
        let posted = self.expedition.iter().flat_map(|e| &e.guards).map(|(id, g)| (*id, g.pos, g.turn));
        posted.chain(self.sparring_guards()).chain(self.watch_guards()).chain(self.stray_guards())
    }

    /// What kind of guard this is.
    pub fn guard_kind(&self, id: PlayerId) -> Kind {
        Kind::with(self.fights.gear(id))
    }

    /// Whom a guard is after.
    pub fn guard_after(&self, id: PlayerId) -> Option<PlayerId> {
        self.expedition.as_ref()?.guards.get(&id)?.after
    }

    pub(crate) fn guard_places(&self) -> impl Iterator<Item = (PlayerId, &Spot)> + '_ {
        let spots = self.map.blocks().spots.iter().enumerate().filter(|(_, s)| s.kind == "guard");
        spots.map(|(n, s)| (PlayerId(GUARDS + n as u32), s))
    }

    pub(crate) fn new_guards(&self) -> Guards {
        self.guard_places().map(|(id, s)| (id, Guard { pos: s.pos, turn: 0, home: s.pos, after: None })).collect()
    }

    /// Gives the guard of a spot what its kind fights with.
    pub(crate) fn arm_guard(&mut self, id: PlayerId) {
        let kind = crate::wagons::crew_kind(id).or_else(|| {
            let (_, spot) = self.guard_places().find(|(other, _)| *other == id)?;
            let before = |(other, s): &(PlayerId, &Spot)| *other < id && s.place == spot.place;
            Some(Kind::of(spot.tier, self.guard_places().filter(before).count()))
        });
        let Some(gear) = kind.map(Kind::gear) else { return };
        if gear != self.fights.nothing_on(id) {
            self.fights.gear.insert(id, gear);
        }
    }

    /// The body of a player or a guard, as a fight sees it.
    pub(crate) fn body_of(&self, id: PlayerId) -> Option<Body> {
        if is_watch(id) {
            return self.watch_body(id);
        }
        if is_stray(id) && self.expedition.is_none() {
            return self.stray_body(id);
        }
        if is_guard(id) {
            let (pos, turn) = match &self.expedition {
                Some(e) => e.guards.get(&id).map(|g| (g.pos, g.turn))?,
                None => self.sparring_guard(id)?,
            };
            return Some(Body { pos, turn, team: TEAM, scale: self.scale() });
        }
        let scale = self.scale();
        self.players.get(id).map(|p| {
            let (turn, team) = (p.input.turn, i64::from(p.team.0));
            Body { pos: p.pos, turn, team, scale: p.size.factor(scale) }
        })
    }

    /// Where a fight has taken a guard.
    pub(crate) fn carry_guard(&mut self, id: PlayerId, pos: Pos, turn: u16) {
        if let Some(g) = self.expedition.as_mut().and_then(|e| e.guards.get_mut(&id)) {
            (g.pos, g.turn) = (pos, turn);
        }
    }

    /// Nothing solid between the eyes of the two.
    pub(crate) fn sees(&self, from: Pos, to: Pos) -> bool {
        let steps = (flat(from, to) / self.far(400)).max(1) as i64;
        let part = |a: i32, b: i32, n: i64| (i64::from(a) + (i64::from(b) - i64::from(a)) * n / steps) as i32;
        (1..steps).all(|n| {
            let at = Pos::new(part(from.x, to.x, n), part(from.y, to.y, n) + self.far(1500), part(from.z, to.z, n));
            let eye = Box3 { low: at, high: Pos::new(at.x + 1, at.y + 1, at.z + 1) };
            let mut free = true;
            self.cleared().solids(&eye, &mut |b| free &= !eye.overlaps(b));
            free
        })
    }

    /// Those near `from` go and look at `at`, the nearest first and no more than `most`, also further from their spots
    /// than usual when `angry`.
    pub(crate) fn alert(&mut self, from: Pos, at: Pos, far: u64, most: usize, angry: bool) {
        let step = self.step;
        let up = 2 * self.far(UP_MM);
        let Some(e) = &mut self.expedition else { return };
        let idle = |g: &Guard| g.after.is_none() && g.pos.y.abs_diff(from.y) <= up && flat(g.pos, from) <= far;
        let mut near: Vec<_> =
            e.guards.iter().filter(|(_, g)| idle(g)).map(|(id, g)| (flat(g.pos, from), *id)).collect();
        near.sort_unstable();
        for (_, id) in near.into_iter().take(most) {
            let mind = e.alarm.minds.entry(id).or_default();
            (mind.lead, mind.until) = (Some(at), step + SEARCHES + 5 * STEPS_PER_SECOND);
            if angry {
                mind.loose = mind.loose.max(step + ANGRY);
            }
        }
    }

    /// A guard that was struck knows by whom, however far they are.
    pub(crate) fn guard_struck(&mut self, id: PlayerId, by: PlayerId) {
        let Some(at) = self.players.get(by).map(|p| p.pos) else { return };
        let step = self.step;
        let Some(e) = self.expedition.as_mut().filter(|e| e.guards.contains_key(&id)) else { return };
        let mind = e.alarm.minds.entry(id).or_default();
        (mind.lead, mind.until) = (Some(at), step + SEARCHES);
        mind.loose = mind.loose.max(step + ANGRY);
    }

    fn everybody_inside(&self) -> Vec<Inside> {
        let Some(e) = &self.expedition else { return vec![] };
        let (runs, walks, fights) = (
            self.length("expedition_guard_hears_run_mm", 11_000),
            self.length("expedition_guard_hears_walk_mm", 4000),
            self.length("expedition_guard_hears_fight_mm", 18_000),
        );
        let creeps = self.number("creep_notice_pct", 55);
        let there = self.players.all().filter(|(id, p)| !p.put_away && e.round.pocket(*id).is_some());
        there
            .map(|(id, p)| {
                // a shot is over at once, so it is heard until every guard has listened
                let shot = |f: &Fighter| f.phase == ff_combat::RECOVER && f.spent >= LOOSED && f.t < LOOK as i64;
                let strikes =
                    self.fights.fighter(id).is_some_and(|f| !f.bare && (f.phase == ff_combat::SWING || shot(f)));
                let fast = p.input.right.unsigned_abs().max(p.input.forward.unsigned_abs()) > 64;
                let noise = match () {
                    () if strikes => fights,
                    () if p.input.crouch => 0,
                    () if fast && p.input.sprint => runs,
                    () if fast => walks,
                    () => 0,
                };
                let hushed = 100 - u64::from(self.hush_pct(id));
                let noise = noise * hushed / 100;
                let seen = if p.input.crouch { creeps } else { 100 } * hushed / 100;
                Inside { id, pos: p.pos, noise, seen, danger: self.danger(id).into() }
            })
            .collect()
    }

    /// What every guard wants in this step, before the fights.
    pub(crate) fn guards_think(&mut self) {
        let Some(e) = &self.expedition else {
            self.sparring_think();
            self.watch_think();
            return self.strays_think();
        };
        if e.guards.is_empty() {
            return;
        }
        let inside = self.everybody_inside();
        let n = Numbers {
            notice: self.length("expedition_guard_notice_mm", 14_000),
            more: self.number("expedition_danger_notice_pct", 20),
            leash: self.length("expedition_guard_leash_mm", 40_000),
            call: self.length("expedition_guard_call_mm", 25_000),
            crowd: self.number("expedition_guard_crowd", 8) as usize,
        };
        let guards: Vec<PlayerId> = e.guards.keys().copied().collect();
        // one search for a way in a step is enough
        let mut searches = 1;
        for id in guards {
            let look = (self.step + u64::from(id.0 % 64) * 7).is_multiple_of(LOOK);
            if look {
                self.guard_looks(id, &inside, &n);
            }
            self.guard_acts(id, look, &inside, &n, &mut searches);
        }
    }

    fn guard(&self, id: PlayerId) -> Option<(Guard, Mind)> {
        let e = self.expedition.as_ref()?;
        Some((e.guards.get(&id)?.clone(), e.alarm.minds.get(&id).cloned().unwrap_or_default()))
    }

    fn keep_guard(&mut self, id: PlayerId, after: Option<PlayerId>, mind: Mind) {
        let Some(e) = &mut self.expedition else { return };
        let Some(g) = e.guards.get_mut(&id) else { return };
        g.after = after;
        if mind == Mind::default() {
            e.alarm.minds.remove(&id);
        } else {
            e.alarm.minds.insert(id, mind);
        }
    }

    /// Eyes and ears: whom it is after, and where it thinks somebody is.
    fn guard_looks(&mut self, id: PlayerId, inside: &[Inside], n: &Numbers) {
        let Some((g, mut m)) = self.guard(id) else { return };
        let step = self.step;
        if m.hunts.is_some_and(|t| step >= m.loose || inside.iter().all(|p| p.id != t)) {
            (m.hunts, m.loose) = (None, 0);
        }
        let leashed = |at: Pos| step < m.loose || flat(at, g.home) <= n.leash;
        let others = |t: PlayerId| {
            let all = self.expedition.iter().flat_map(|e| &e.guards);
            all.filter(|(other, o)| **other != id && o.after == Some(t)).count() as u64
        };
        // whoever is at its post stays there when enough others are up, but for somebody right beside it
        let rests = g.after.is_none() && m.lead.is_none() && step >= m.loose;
        let enough =
            |p: &Inside| rests && flat(g.pos, p.pos) > self.far(FEEL_MM) && self.guards_up(p.pos, n.call) >= n.crowd;
        let sees = |p: &&Inside| {
            let (away, mine) = (flat(g.pos, p.pos), g.after == Some(p.id));
            let far = n.notice * (100 + n.more * p.danger) / 100 * if mine { 200 } else { p.seen } / 100;
            let ahead = between(towards(g.pos, p.pos), g.turn).unsigned_abs() < 14_000;
            leashed(p.pos)
                && p.pos.y.abs_diff(g.pos.y) <= self.far(UP_MM)
                && away <= far
                && (mine || ahead || away <= self.far(FEEL_MM) * p.seen / 100)
                && !enough(p)
                && (away <= self.far(FEEL_MM) || !self.in_smoke(p.pos))
                && self.sees(g.pos, p.pos)
        };
        // the nearest, but not all after the same one, and nobody changes their mind for a step or two
        let weight = |p: &&Inside| {
            let held = if g.after == Some(p.id) { 0 } else { self.far(2500) };
            (flat(g.pos, p.pos) + self.far(2000) * others(p.id) + held, p.id)
        };
        let mut after = g.after;
        let mut calls = None;
        if let Some(p) = inside.iter().filter(sees).min_by_key(weight) {
            if after.is_none() {
                calls = Some((p.id, p.pos));
            }
            after = Some(p.id);
            (m.lead, m.until) = (Some(p.pos), step + LOSES);
        } else if let Some(t) = after {
            let there = inside.iter().any(|p| p.id == t && leashed(p.pos));
            if !there || step >= m.until {
                after = None;
                m.lead = m.lead.filter(|_| there);
                m.until = step + SEARCHES;
            }
        } else if let Some(p) = inside
            .iter()
            .filter(|p| {
                p.pos.y.abs_diff(g.pos.y) <= 2 * self.far(UP_MM)
                    && flat(g.pos, p.pos) <= p.noise
                    && leashed(p.pos)
                    && !enough(p)
            })
            .min_by_key(|p| (flat(g.pos, p.pos), p.id))
        {
            (m.lead, m.until) = (Some(p.pos), step + SEARCHES);
        }
        if let (None, Some(p)) = (after, m.hunts.and_then(|t| inside.iter().find(|p| p.id == t))) {
            (m.lead, m.until) = (Some(p.pos), step + SEARCHES);
        }
        if after.is_none() && step >= m.until {
            m.lead = None;
        }
        if after.is_none() && m.lead.is_none() {
            // back at its post it is as new, but for having fallen back once
            let loose = m.loose;
            m = Mind { way: m.way, planned: m.planned, fled: m.fled, ..Mind::default() };
            m.loose = if step < loose { loose } else { 0 };
        }
        m.waits = after.is_some_and(|t| {
            let at = inside.iter().find(|p| p.id == t).map(|p| p.pos);
            let near = |at: Pos| inside.iter().filter(|p| flat(p.pos, at) <= self.far(ALONE_MM)).count();
            at.is_some_and(|at| self.goes_round(id, t, at, near(at).min(STRIKERS)))
        });
        self.keep_guard(id, after, m);
        if let Some((who, at)) = calls {
            self.events.push((Audience::Place { pos: g.pos }, Event::Noticed { by: id, who, pos: g.pos }));
            self.alert(g.pos, at, n.call, n.crowd.saturating_sub(self.guards_up(at, n.call)).min(4), false);
        }
    }

    /// How many guards this near are not at rest.
    fn guards_up(&self, at: Pos, near: u64) -> usize {
        let Some(e) = &self.expedition else { return 0 };
        let leads = |id: &PlayerId| e.alarm.minds.get(id).is_some_and(|m| m.lead.is_some());
        e.guards.iter().filter(|(id, g)| (g.after.is_some() || leads(id)) && flat(g.pos, at) <= near).count()
    }

    /// Are as many as may strike nearer to this player already?
    fn goes_round(&self, id: PlayerId, target: PlayerId, at: Pos, may: usize) -> bool {
        let Some(e) = &self.expedition else { return false };
        let waits = |id: &PlayerId| e.alarm.minds.get(id).is_some_and(|m| m.waits);
        // whoever is at them stays, unless another one is clearly nearer
        let turn = |id: &PlayerId, g: &Guard| (flat(g.pos, at) + if waits(id) { self.far(1500) } else { 0 }, *id);
        let Some(mine) = e.guards.get(&id).map(|g| turn(&id, g)) else { return false };
        let strike = |(other, g): &(&PlayerId, &Guard)| {
            g.after == Some(target)
                && self.guard_kind(**other) != Kind::Archer
                && e.alarm.minds.get(other).is_none_or(|m| self.step >= m.back)
                && turn(other, g) < mine
        };
        self.guard_kind(id) != Kind::Archer && e.guards.iter().filter(strike).count() >= may
    }

    /// Legs and arms.
    fn guard_acts(&mut self, id: PlayerId, look: bool, inside: &[Inside], n: &Numbers, searches: &mut u32) {
        let Some((g, mut m)) = self.guard(id) else { return };
        let armed = self.fights.is_armed(id);
        let target = g.after.and_then(|t| inside.iter().find(|p| p.id == t)).map(|p| p.pos);
        let goal = target.or(m.lead).unwrap_or(g.home);
        let calm = target.is_none() && m.lead.is_none();
        let walks = crate::wagons::crew_of(id).is_some();
        if calm && flat(g.pos, g.home) <= self.far(if walks { crate::wagons::BESIDE_MM } else { 600 }) {
            if armed {
                self.guard_rests(id);
                // whatever it had begun it breaks off, or it could never put the sword away
                if let Some(me) = self.fights.fighter(id).filter(|f| !f.bare) {
                    let buttons = if me.phase == ff_combat::WIND { ff_combat::BRACE } else { 0 };
                    let wish = Wish { seen: self.step + 1, pitch: 50_000, turn: g.turn, buttons, ..Wish::default() };
                    self.fights.wish_for(id, wish);
                }
            } else if walks && g.pos != g.home {
                // beside its wagon, a little quicker than that when it is behind
                let (away, step) = (flat(g.pos, g.home), 45);
                let mix =
                    |a: i32, b: i32| a + ((i64::from(b) - i64::from(a)) * step / away.max(step as u64) as i64) as i32;
                let pos = self.map.land().on_ground(mix(g.pos.x, g.home.x), mix(g.pos.z, g.home.z));
                let to = towards(g.pos, g.home);
                let turn = g.turn.wrapping_add(between(to, g.turn).clamp(-900, 900) as u16);
                self.carry_guard(id, pos, turn);
            } else {
                // it looks around: another way every few seconds
                let to = (draw(id, self.step / (4 * STEPS_PER_SECOND)) % 8 * 8192) as u16;
                let turn = g.turn.wrapping_add(between(to, g.turn).clamp(-250, 250) as u16);
                self.carry_guard(id, g.pos, turn);
            }
            return;
        }
        // With nobody around to see it, here or there, it is simply back.
        let unseen = |p: &Inside| flat(p.pos, g.pos).min(flat(p.pos, g.home)) > 2 * n.notice;
        if calm && inside.iter().all(unseen) {
            self.fights.send_off(id);
            self.carry_guard(id, g.home, g.turn);
            return;
        }
        if !armed && (!look || self.draw_for(id).is_err()) {
            return;
        }
        let Some(me) = self.fights.fighter(id).copied() else { return };
        let there = g.after.and_then(|t| self.fights.fighter(t)).copied();
        let kind = self.guard_kind(id);
        let away = flat(g.pos, goal);

        // Badly hurt, it falls back once, and others come.
        let others = || self.expedition.iter().flat_map(|e| &e.guards).any(|(o, h)| *o != id && h.after == g.after);
        let hurt = me.life * 100 <= self.fights.rules().life * 1000 * 35;
        if target.is_some() && hurt && !m.fled && kind.falls_back() && me.phase == ff_combat::FREE {
            m.fled = true;
            // alone at its post there is nowhere to go
            if others() || look && flat(g.pos, g.home) > self.far(3000) {
                m.back = self.step + 5 * STEPS_PER_SECOND;
            }
            self.keep_guard(id, g.after, m.clone());
            self.alert(g.pos, goal, n.call, n.crowd.saturating_sub(self.guards_up(goal, n.call)).min(2), false);
        }
        let back = self.step < m.back;

        // Where to: straight there, or from corner to corner.
        if look && !back {
            if self.walks_straight(g.pos, goal) {
                m.way.clear();
            } else if *searches > 0 && self.step >= m.planned + STEPS_PER_SECOND {
                *searches -= 1;
                m.planned = self.step;
                m.way = self.way(g.pos, goal);
            }
        }
        while m.way.first().is_some_and(|corner| flat(*corner, g.pos) < self.far(350)) {
            m.way.remove(0);
        }
        let straight = m.way.is_empty();
        let next = m.way.first().copied().unwrap_or(goal);
        self.keep_guard(id, g.after, m.clone());

        let (keeps, strikes_from) = (self.far(kind.reach().0), self.far(kind.reach().1));
        let to_them = towards(g.pos, goal);
        let near = target.is_some() && away <= 2 * self.far(ROUND_MM).max(strikes_from);
        let looks = if near && straight { to_them } else { towards(g.pos, next) };
        // to the left or to the right of them, for a few seconds each
        let sideways = if draw(id, self.step / (3 * STEPS_PER_SECOND)).is_multiple_of(2) { 16_384 } else { 49_152 };
        let ahead = towards(g.pos, next);
        let tired = me.stamina < BREATH;
        let after_blow = kind == Kind::Skirmisher && me.phase == ff_combat::RECOVER;
        let keeps = if m.waits || tired { self.far(ROUND_MM) } else { keeps };
        let walk = match target {
            None => (away > self.far(300)).then_some(ahead),
            Some(_) if !straight => Some(ahead),
            Some(_) if back || after_blow => Some(to_them.wrapping_add(32_768)),
            Some(_) if away > keeps + self.far(600) => Some(ahead),
            Some(_) if away + self.far(400) < keeps => Some(to_them.wrapping_add(32_768)),
            Some(_) if m.waits || kind == Kind::Archer => Some(to_them.wrapping_add(sideways)),
            Some(_) if away > keeps => Some(ahead),
            Some(_) => None,
        };
        let (right, forward) = walk.map_or((Axis::new(0), Axis::new(0)), |way| stick(way, looks));

        let hands = Hands { id, kind, away, strikes_from, may: target.is_some() && straight && !back && !m.waits };
        let ((yaw, pitch), buttons, reach) = self.guard_hands(&hands, &me, there.as_ref(), g.pos, goal);
        let wish = Wish { seen: self.step + 1, yaw, pitch, turn: looks, reach, buttons, right, forward };
        self.fights.wish_for(id, wish);
    }

    /// Where the hand goes, the buttons, and whether it thrusts.
    fn guard_hands(
        &self,
        h: &Hands,
        me: &Fighter,
        there: Option<&Fighter>,
        pos: Pos,
        goal: Pos,
    ) -> ((i32, i32), u8, i8) {
        use ff_combat::{BRACE, DODGE, FREE, HOLD, OPEN, POWER, RECOVER, SWING, WIND};
        let own = |what: &str, else_: u64| self.number(&format!("expedition_{}_{what}", h.kind.name()), else_);
        let every = own("strike_every_steps", 150).max(30);
        let clock = self.step + u64::from(h.id.0 % 64) * 17;
        let winding = me.phase == WIND;
        if me.phase == HOLD {
            // it braces, strikes, and the better ones get out of it
            let frees = matches!(h.kind, Kind::Captain | Kind::Sentinel) || clock.is_multiple_of(3);
            let does = [BRACE, POWER, if frees { DODGE } else { POWER }][(clock / 40 % 3) as usize];
            return ((0, 0), does, 0);
        }
        if h.kind == Kind::Archer {
            let up = i64::from(goal.y) - i64::from(pos.y) - self.far(400);
            let flies = h.away as i64 * 1000 / self.far(self.fights.rules().bow.speed_mm_s.max(1));
            let drop = self.far(self.fights.rules().bow.drop_mm_s2) * flies / 1000 * flies / 2000;
            let pitch = maths::atan2(up + drop, (h.away as i64).max(1)) as i32;
            // drawn, it waits for a free line
            let drawn = winding && me.t >= -me.spent;
            let shoots = h.may && h.away <= h.strikes_from;
            let free = shoots && self.sees(pos, goal) && !self.friend_between(h.id, pos, goal);
            let hold = if drawn { !free } else { winding || shoots && clock % every < 30 };
            // whom it can't reach any more, it lowers the bow for
            let lowers = winding && !shoots;
            let buttons = if lowers {
                BRACE
            } else if hold {
                POWER
            } else {
                0
            };
            return ((0, pitch), buttons, 0);
        }
        let stroke = draw(h.id, clock / every);
        let mut hand = HAND[(stroke % 3) as usize];
        let thrusts = i8::from(h.kind == Kind::Skirmisher && stroke % 5 < 3);
        if winding {
            // on the side where it began; the world's hand is the mirror of the fight's
            let mut side = if me.side.abs() < 45_000 { 2 } else { usize::from(me.side < 0) };
            // A captain that finds a guard in its way strikes from the other side, but not every time.
            let covered = there.is_some_and(|t| ff_combat::covers(self.fights.rules(), t, me.side, me.stab));
            if covered && h.kind == Kind::Captain && stroke % 4 < 2 {
                side = usize::from(me.side > 0);
            }
            hand = HAND[side];
            // held until the arm is all the way back, then it goes
            return (hand, if me.t < -me.spent { POWER } else { 0 }, thrusts);
        }
        // Somebody is striking at it: in some stretches of two seconds it is watchful enough to hold against that.
        let watchful = (self.step / (2 * STEPS_PER_SECOND) + u64::from(h.id.0)) * 7 % 10 < own("blocks_of_ten", 4);
        let coming = there.filter(|f| !f.bare && matches!(f.phase, WIND | SWING) && h.away <= self.far(3000));
        if let Some(f) = coming.filter(|_| watchful && me.phase == FREE) {
            return (against(f.side), BRACE, 0);
        }
        let opened = there.is_some_and(|f| !f.bare && (f.phase == OPEN || f.phase == RECOVER && f.spent == 0));
        let sharp = matches!(h.kind, Kind::Captain | Kind::Sentinel) && opened;
        let begins = h.may && h.away <= h.strikes_from && me.stamina >= BREATH && (sharp || clock % every < 40);
        let strikes = begins && me.phase == FREE && !self.other_strikes(h.id, goal);
        (hand, if strikes { POWER } else { 0 }, thrusts)
    }

    /// Is another guard near this place in the middle of a strike? Their blows come one after the other, so that whoever
    /// is quick can hold against each.
    fn other_strikes(&self, id: PlayerId, at: Pos) -> bool {
        // also one that has made up its mind in this very step
        let strikes = |other: PlayerId| {
            let wants = self.fights.wishes().any(|(who, w)| who == other && w.buttons & ff_combat::POWER != 0);
            let phase = self.fights.fighter(other).map(|f| f.phase);
            wants || matches!(phase, Some(ff_combat::WIND | ff_combat::SWING))
        };
        let mut near = self.guards().filter(|(other, pos, _)| *other != id && flat(*pos, at) <= self.far(ROUND_MM));
        near.any(|(other, ..)| self.guard_kind(other) != Kind::Archer && strikes(other))
    }

    /// Does another guard stand in the line of a shot?
    fn friend_between(&self, id: PlayerId, from: Pos, to: Pos) -> bool {
        let long = flat(from, to).max(1);
        self.guards().any(|(other, at, _)| {
            let away = flat(from, at);
            // where the line is at that distance
            let on = |a: i32, b: i32| (i64::from(a) + (i64::from(b) - i64::from(a)) * away as i64 / long as i64) as i32;
            other != id && away < long && flat(at, Pos::new(on(from.x, to.x), at.y, on(from.z, to.z))) < self.far(600)
        })
    }
}

/// A guard as its hands need to know it.
struct Hands {
    id: PlayerId,
    kind: Kind,
    away: u64,
    strikes_from: u64,
    /// Is it its turn to strike?
    may: bool,
}

/// Can a guard have this in mind? Bytes may come from a damaged file.
pub(crate) fn sound(m: &Mind, step: u64, inside: impl Fn(Pos) -> bool) -> bool {
    let latest = step.saturating_add(3600 * STEPS_PER_SECOND);
    let times = m.planned <= step && [m.until, m.back, m.loose].iter().all(|t| *t <= latest);
    times && m.way.len() <= MOST_CORNERS && m.way.iter().chain(&m.lead).all(|p| inside(*p))
}
