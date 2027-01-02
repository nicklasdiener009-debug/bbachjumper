//! Beasts that come at people: wolves that hunt by night, two together, and boar that charge whoever comes too near
//! their ground or puts an arrow in them. Light keeps wolves off and walls keep both out. They can be struck with
//! arrows and blades. Whoever they strike down loses only the way back.
//!
//! A stag of the great wood does the same in autumn, at dawn and dusk, from further off.
//!
//! A boar stays the animal of the wild that it is (`wild.rs`): only where it stands and runs is kept here while it is
//! angry, and it is told of under its own number, so the players see the same one go for them.

use crate::commands::Who;
use crate::fights::LEG;
use crate::guards::{between, draw, flat, towards, UP_MM};
use crate::strays::Prey;
use crate::World;
use ff_animals::way::{Land, Ways};
use ff_animals::wild::{Seen, STAG};
use ff_api::{Audience, Event, Ground, PlayerId, Stack, BEASTS};
use ff_base::{cos, sin, wire_struct, Bad, Pos, Reader, Wire, STEPS_PER_SECOND};
use ff_combat::{guarding, maths, wound, SWING};
use ff_content::Ability;
use std::collections::BTreeMap;

pub(crate) const BOAR: u8 = 1;
pub(crate) const WOLF: u8 = 3;
/// Wolves have numbers of their own, above all game.
const WOLVES: u16 = 40_000;
const MANY_WOLVES: u64 = 20_000;
/// So many wolves at most in the whole world.
const MOST: usize = 12;
/// It chooses its way so often, in steps.
const LOOK: u64 = STEPS_PER_SECOND / 4;
/// Further from everybody than this it is gone.
const LOST_MM: u64 = 90_000;
/// So near it bites or tusks.
const REACH_MM: u64 = 1500;
/// So near a blade reaches it, and it has to be within this angle of where its holder looks.
const BLADE_MM: u64 = 2500;
const AHEAD: u16 = 11_000;
/// One swing strikes it once: blows of one holder can't come faster.
const SWING_STEPS: u64 = STEPS_PER_SECOND / 2;
/// A boar that has had its charge leaves people alone so long.
const BOAR_RESTS: u64 = 90 * STEPS_PER_SECOND;
/// It gives up a charge that reaches nobody.
const CHARGE_STEPS: u64 = 6 * STEPS_PER_SECOND;
/// A wolf that leaves is gone once it is so far from everybody. Nearer, the picture would take it for one shot.
const GONE_MM: u64 = 70_000;
/// Or after this long, if it is shut in.
const FLEE_STEPS: u64 = 40 * STEPS_PER_SECOND;
/// In `Beast::hurt`: it snarls and crouches, and bites at `strikes_at`.
const WINDING: u8 = 0x80;
/// A guard that stops teeth or tusks costs this much breath, in thousandths of a point.
const GUARD_WOLF: i64 = 12_000;
const GUARD_BOAR: i64 = 30_000;

wire_struct! {
    /// One that is after somebody.
    pub struct Beast {
        pub kind: u8,
        pub x: i32,
        pub z: i32,
        pub heading: u16,
        pub prey: PlayerId,
        /// The next corner of its way.
        pub goal: (i32, i32),
        /// When it came, and when it may strike again.
        pub came: u64,
        pub strikes_at: u64,
        /// Blows that a wolf has taken, and `WINDING` while it gathers itself to bite. A boar's blows are
        /// counted with the game.
        pub hurt: u8,
        /// When a blade last met it.
        pub met: u64,
        /// A wolf that is done with people and runs off. `came` is then when it turned.
        pub leaves: bool,
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Beasts {
    all: BTreeMap<u16, Beast>,
    /// Boar that leave people alone until a step.
    rested: BTreeMap<u16, u64>,
}

impl Beasts {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.rested.is_empty()
    }

    pub fn get(&self, id: u16) -> Option<&Beast> {
        self.all.get(&id)
    }

    pub fn all(&self) -> impl Iterator<Item = (u16, &Beast)> {
        self.all.iter().map(|(id, b)| (*id, b))
    }

    pub(crate) fn remove(&mut self, id: u16) {
        self.all.remove(&id);
    }

    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        (self.all.len() as u64).put(out);
        for (id, b) in &self.all {
            id.put(out);
            b.put(out);
        }
        self.rested.put(out);
    }

    /// Bytes may come from a damaged file.
    pub(crate) fn read(step: u64, r: &mut Reader) -> Result<Self, Bad> {
        let mut new = Self::default();
        for _ in 0..r.length()? {
            let (id, b) = (u16::get(r)?, Beast::get(r)?);
            let far = |v: i32| v.unsigned_abs() > 100_000_000;
            let kind = charges(b.kind) && id < WOLVES || b.kind == WOLF && id >= WOLVES;
            let rising = new.all.last_key_value().is_none_or(|(before, _)| *before < id);
            let late = b.strikes_at > step.saturating_add(3600);
            let wrong = late || far(b.x) || far(b.z) || far(b.goal.0) || far(b.goal.1) || b.came > step || b.met > step;
            let many = b.kind == WOLF && new.all.values().filter(|b| b.kind == WOLF).count() >= MOST;
            if !kind || !rising || wrong || many {
                return Err(Bad::Value);
            }
            new.all.insert(id, b);
        }
        new.rested = Wire::get(r)?;
        Ok(new)
    }
}

/// It stays an animal of the wild, and goes for people only now and then.
fn charges(kind: u8) -> bool {
    matches!(kind, BOAR | STAG)
}

/// The number that stands for a beast of this kind where a player is named: who struck, who came.
pub fn attacker(kind: u8) -> PlayerId {
    PlayerId(BEASTS + u32::from(kind))
}

pub(crate) fn is_beast(id: PlayerId) -> bool {
    (BEASTS..=BEASTS + u32::from(u8::MAX)).contains(&id.0)
}

impl World {
    pub fn beasts(&self) -> &Beasts {
        &self.beasts
    }

    /// Where a beast is at a step: a little further along its way for one that is to come.
    pub(crate) fn beast_seen(&self, id: u16, step: u64) -> Option<Seen> {
        let b = self.beasts.get(id)?;
        let ahead = step.saturating_sub(self.step).min(STEPS_PER_SECOND) as i64;
        let far = ahead * self.beast_pace(b.kind) as i64 / STEPS_PER_SECOND as i64;
        let part = |n: i32| (far * i64::from(n) / i64::from(cos(0))) as i32;
        let (x, z) = (b.x.saturating_add(part(sin(b.heading))), b.z.saturating_add(part(cos(b.heading))));
        Some(Seen { id, kind: b.kind, x, z, fleeing: b.leaves, up: 0 })
    }

    fn beast_pace(&self, kind: u8) -> u64 {
        match kind {
            WOLF => self.length("wolf_run_mm_per_s", 5500),
            STAG => self.length("stag_charge_mm_per_s", 9000),
            _ => self.length("boar_charge_mm_per_s", 8000),
        }
    }

    /// Where wolves are out now.
    pub(crate) fn wolf_places(&self) -> impl Iterator<Item = Pos> + '_ {
        let wolves = self.beasts.all.values().filter(|b| b.kind == WOLF);
        wolves.map(|b| Pos::new(b.x, self.map.height(b.x, b.z), b.z))
    }

    /// Wolves near this place, so that strays and wolves together stay few.
    pub(crate) fn wolves_near(&self, pos: Pos) -> usize {
        let near = |b: &&Beast| b.kind == WOLF && flat(Pos::new(b.x, 0, b.z), pos) <= self.far(LOST_MM);
        self.beasts.all.values().filter(near).count()
    }

    /// Every step: those that are out go on; now and then new ones come.
    pub(crate) fn beasts_step(&mut self) {
        if self.round().is_some() {
            return;
        }
        let second = self.step.is_multiple_of(STEPS_PER_SECOND);
        let look = self.step.is_multiple_of(LOOK);
        let night = self.darkness() as u64 >= self.number("stray_dark_permille", 900);
        if self.beasts.all.is_empty() && !look {
            return;
        }
        let mut prey = self.stray_prey();
        prey.retain(|p| !self.able(p.id, Ability::BeastFriend));
        let ids: Vec<u16> = self.beasts.all.keys().copied().collect();
        for id in ids {
            self.blades_meet(id);
            self.beast_acts(id, &prey, night);
        }
        if look {
            self.boar_notice(&prey);
        }
        if second && night {
            self.wolves_appear(&prey);
        }
        if second {
            let step = self.step;
            self.beasts.rested.retain(|_, until| *until > step);
        }
    }

    fn wolves_appear(&mut self, prey: &[Prey]) {
        let second = self.step / STEPS_PER_SECOND;
        let every = self.number("wolf_every_seconds", 150);
        let pack = self.number("wolf_pack", 2) as usize;
        if every == 0 || pack == 0 {
            return;
        }
        let light = self.length("stray_light_mm", 14_000);
        for p in prey {
            let wolves = self.beasts.all.values().filter(|b| b.kind == WOLF).count();
            // Strays and wolves together stay about two around somebody.
            let strays = self.stray_guards().filter(|(_, at, _)| flat(*at, p.pos) <= self.far(LOST_MM)).count();
            let room = pack.saturating_sub(strays + self.wolves_near(p.pos)).min(MOST.saturating_sub(wolves));
            if room == 0 || !draw(p.id, self.seed ^ second ^ 0x776F_6C66).is_multiple_of(every) {
                continue;
            }
            let places = (0..4u64).map(|n| draw(p.id, self.seed ^ (second << 8 | 0xC0 | n)));
            let Some(pos) = places.map(|n| self.stray_place(p.pos, n)).find(|at| self.stray_fits(*at, prey, light))
            else {
                continue;
            };
            for n in 0..room {
                let id = WOLVES + ((second * 8 + n as u64) % MANY_WOLVES) as u16;
                let x = pos.x.saturating_add(self.far(2000) * n as i32);
                let wolf = Beast {
                    kind: WOLF,
                    x,
                    z: pos.z,
                    heading: towards(pos, p.pos),
                    prey: p.id,
                    goal: (p.pos.x, p.pos.z),
                    came: self.step,
                    strikes_at: self.step + STEPS_PER_SECOND,
                    hurt: 0,
                    met: 0,
                    leaves: false,
                };
                self.beasts.all.insert(id, wolf);
            }
            self.events.push((Audience::Place { pos }, Event::Noticed { by: attacker(WOLF), who: p.id, pos }));
            return;
        }
    }

    /// A boar near whoever comes too close to it turns on them.
    fn boar_notice(&mut self, prey: &[Prey]) {
        let boar = self.length("boar_charge_mm", 8000);
        let stag = if self.is_rut() { self.length("stag_charge_mm", 0) } else { 0 };
        let near = boar.max(stag);
        if near == 0 || prey.is_empty() {
            return;
        }
        let places: Vec<(i32, i32)> = prey.iter().map(|p| (p.pos.x, p.pos.z)).collect();
        let mut angry = vec![];
        let solids = (&(&self.woods.cleared(&self.map), &self.skins), &self.building);
        let land = Land { ground: &*self.map, solids: &solids };
        for a in self.wild.near(land, self.step, &places, near) {
            if !charges(a.kind) || a.fleeing || self.beasts.rested.contains_key(&a.id) {
                continue;
            }
            let at = Pos::new(a.x, 0, a.z);
            let near = if a.kind == STAG { stag } else { boar };
            let close = prey
                .iter()
                .find(|p| flat(at, p.pos) <= near && p.pos.y.abs_diff(self.map.height(a.x, a.z)) <= self.far(UP_MM));
            angry.extend(close.map(|p| (a, p.id)));
        }
        for (boar, who) in angry {
            self.boar_turns(boar, who);
        }
    }

    /// It stops, snorts, and comes.
    fn boar_turns(&mut self, boar: Seen, who: PlayerId) {
        if self.beasts.all.contains_key(&boar.id) {
            return;
        }
        let Some(goal) = self.players.get(who).map(|p| p.pos) else { return };
        let pos = Pos::new(boar.x, self.map.height(boar.x, boar.z), boar.z);
        let warn = match boar.kind {
            STAG => self.number("stag_warn_steps", 180),
            _ => self.number("boar_warn_steps", 60),
        };
        let beast = Beast {
            kind: boar.kind,
            x: boar.x,
            z: boar.z,
            heading: towards(pos, goal),
            prey: who,
            goal: (goal.x, goal.z),
            came: self.step,
            strikes_at: self.step + warn,
            hurt: 0,
            met: 0,
            leaves: false,
        };
        self.beasts.all.insert(boar.id, beast);
        self.events.push((Audience::Place { pos }, Event::Noticed { by: attacker(boar.kind), who, pos }));
    }

    /// An arrow in an animal that could be angry. Whether this was all there is to do about it.
    pub(crate) fn arrow_in_beast(&mut self, id: u16, by: PlayerId) -> bool {
        match self.beasts.get(id).map(|b| b.kind) {
            Some(WOLF) => {
                self.wolf_hurt(id, by);
                true
            }
            _ => false,
        }
    }

    /// A boar that an arrow has hurt goes for the archer, if it may.
    pub(crate) fn boar_shot(&mut self, id: u16, by: PlayerId) -> bool {
        let solids = (&(&self.woods.cleared(&self.map), &self.skins), &self.building);
        let land = Land { ground: &*self.map, solids: &solids };
        let seen = self.beast_seen(id, self.step).or_else(|| self.wild.look(land, id, self.step));
        let Some(boar) = seen.filter(|a| a.kind == BOAR || a.kind == STAG && self.is_rut()) else { return false };
        if !self.stray_prey().iter().any(|p| p.id == by) {
            return false;
        }
        match self.beasts.all.get_mut(&id) {
            Some(b) => b.prey = by,
            None => self.boar_turns(boar, by),
        }
        true
    }

    fn wolf_hurt(&mut self, id: u16, by: PlayerId) {
        let hits = self.number("wolf_hits", 4);
        let rest = self.number("wolf_bite_every_steps", 90) / 2;
        let step = self.step;
        let Some(b) = self.beasts.all.get_mut(&id) else { return };
        // A blow in time stops the bite that was coming.
        if b.hurt & WINDING != 0 {
            b.strikes_at = step + rest;
        }
        b.hurt = (b.hurt & !WINDING).saturating_add(1).min(WINDING - 1);
        b.prey = by;
        if u64::from(b.hurt) < hits {
            return;
        }
        self.beasts.all.remove(&id);
        let Some(who) = self.players.get(by).map(|p| Who { id: by, team: p.team, pos: p.pos }) else { return };
        let amount = self.number("wolf_hide", 2) as u32;
        let hide = self.content.find_item("hide").map(|item| Stack { item, amount });
        self.bring_home(who, hide.into_iter().filter(|s| s.amount > 0).collect());
    }

    /// Who of these is swinging a blade at something that stands here, from close by.
    pub(crate) fn blade_at(&self, at: Pos, of: impl Fn(&Self, PlayerId) -> bool) -> Option<PlayerId> {
        self.fights.held().filter(|p| of(self, *p)).find(|p| {
            let swings = self.fights.fighter(*p).is_some_and(|f| f.phase == SWING);
            let Some((pos, turn)) = self.fights.stands(*p).filter(|_| swings) else { return false };
            let ahead = between(towards(pos, at), turn).unsigned_abs() < AHEAD;
            let near = ahead && flat(pos, at) <= self.far(BLADE_MM) && pos.y.abs_diff(at.y) <= self.far(UP_MM);
            near && self.stray_sees(pos, at)
        })
    }

    /// A blade that is being swung at it from close by.
    fn blades_meet(&mut self, id: u16) {
        let Some(b) = self.beasts.get(id) else { return };
        if b.met + SWING_STEPS > self.step {
            return;
        }
        let at = Pos::new(b.x, self.map.height(b.x, b.z), b.z);
        let kind = b.kind;
        let by = self.blade_at(at, |_, _| true);
        let Some(by) = by else { return };
        if let Some(b) = self.beasts.all.get_mut(&id) {
            b.met = self.step;
        }
        // What is no player hurts a wolf too, and nobody is told of it.
        match kind {
            WOLF if self.players.get(by).is_none() => self.wolf_hurt(id, by),
            _ => self.hit_game(id, by),
        }
    }

    fn beast_acts(&mut self, id: u16, prey: &[Prey], night: bool) {
        let Some(b) = self.beasts.all.get(&id) else { return };
        let (kind, mut pos) = (b.kind, Pos::new(b.x, self.map.height(b.x, b.z), b.z));
        let (came, strikes_at, mut goal, mut heading) = (b.came, b.strikes_at, b.goal, b.heading);
        if b.leaves {
            return self.wolf_leaves(id);
        }
        // Whom it is after, or else whoever is nearest.
        let after = prey.iter().find(|p| p.id == b.prey).or_else(|| {
            let near = prey.iter().filter(|_| kind == WOLF);
            near.min_by_key(|p| (flat(pos, p.pos), p.id))
        });
        let stays = self.number("wolf_stays_seconds", 240) * STEPS_PER_SECOND;
        let done = match (kind, after) {
            (_, None) => true,
            (WOLF, Some(p)) => flat(pos, p.pos) > self.far(LOST_MM) || !night || self.step > came + stays,
            (_, Some(p)) => flat(pos, p.pos) > self.far(LOST_MM) || self.step > strikes_at + CHARGE_STEPS,
        };
        let Some(p) = after.filter(|_| !done) else {
            return match kind {
                WOLF => self.wolf_leaves(id),
                _ => self.beast_leaves(id),
            };
        };
        let away = flat(pos, p.pos);
        let lit = kind == WOLF && self.light_at(pos, self.length("stray_light_mm", 14_000)).is_some();
        let winding = kind == WOLF && self.beasts.all.get(&id).is_some_and(|b| b.hurt & WINDING != 0);
        let in_reach = !lit
            && away <= self.far(REACH_MM)
            && p.pos.y.abs_diff(pos.y) <= self.far(UP_MM)
            && self.stray_sees(pos, p.pos);
        // A boar stands and snorts before it comes, a wolf crouches and snarls before it bites.
        if (charges(kind) || winding) && self.step < strikes_at && !lit {
            heading = towards(pos, p.pos);
        } else if winding && !in_reach {
            // Whoever stepped away in time is missed, and it has to gather itself again.
            let rest = self.number("wolf_bite_every_steps", 90) / 2;
            if let Some(b) = self.beasts.all.get_mut(&id) {
                (b.hurt, b.strikes_at) = (b.hurt & !WINDING, self.step + rest);
            }
        } else if kind == WOLF && !winding && in_reach && self.step >= strikes_at {
            let warn = self.number("wolf_warn_steps", 36);
            heading = towards(pos, p.pos);
            if let Some(b) = self.beasts.all.get_mut(&id) {
                (b.hurt, b.strikes_at, b.heading) = (b.hurt | WINDING, self.step + warn, heading);
            }
            self.events.push((Audience::Place { pos }, Event::Noticed { by: attacker(WOLF), who: p.id, pos }));
        } else if in_reach && self.step >= strikes_at {
            let pct = match kind {
                WOLF => self.number("wolf_bite_pct", 10),
                STAG => self.number("stag_charge_pct", 25),
                _ => self.number("boar_charge_pct", 20),
            };
            let every = self.number("wolf_bite_every_steps", 90);
            if let Some(b) = self.beasts.all.get_mut(&id) {
                b.strikes_at = self.step + every;
                b.heading = towards(pos, p.pos);
                if kind == WOLF {
                    b.hurt &= !WINDING;
                }
            }
            self.mauled(p.id, kind, pct as i64, pos);
            if charges(kind) {
                self.beast_leaves(id);
            }
            return;
        } else {
            if (self.step + u64::from(id)).is_multiple_of(LOOK) || goal == (pos.x, pos.z) {
                let solids = (&(&self.woods.cleared(&self.map), &self.skins), &self.building);
                let land = Land { ground: &*self.map, solids: &solids };
                // A wolf that is lit up gets away from whom it came for.
                let to = match lit {
                    true => (pos.x + (pos.x - p.pos.x), pos.z + (pos.z - p.pos.z)),
                    false => (p.pos.x, p.pos.z),
                };
                let way = Ways::default().find(land, (pos.x, pos.z), to);
                let corner = way.iter().flatten().find(|c| flat(pos, Pos::new(c.0, 0, c.1)) > self.far(200));
                goal = corner.copied().unwrap_or((pos.x, pos.z));
            }
            let at = Pos::new(goal.0, pos.y, goal.1);
            let left = flat(pos, at);
            // It stops where its teeth reach.
            if left > 0 && (away > self.far(REACH_MM - 300) || lit) {
                heading = towards(pos, at);
                let far = (self.beast_pace(kind) / STEPS_PER_SECOND).min(left) as i64;
                let part = |n: i32| (far * i64::from(n) / i64::from(cos(0))) as i32;
                let next = (pos.x.saturating_add(part(sin(heading))), pos.z.saturating_add(part(cos(heading))));
                // Never into light, nor off the land.
                let step_to = Pos::new(next.0, self.map.height(next.0, next.1), next.1);
                let into_light = kind == WOLF && !lit && self.light_at(step_to, self.far(14_000)).is_some();
                if !into_light && self.map.land().inside(next.0, next.1) {
                    pos = step_to;
                }
            }
        }
        if let Some(b) = self.beasts.all.get_mut(&id) {
            (b.x, b.z, b.heading, b.goal, b.prey) = (pos.x, pos.z, heading, goal, p.id);
        }
    }

    /// A wolf runs off into the dark, away from whoever is nearest, until nobody can see it go.
    fn wolf_leaves(&mut self, id: u16) {
        let Some(b) = self.beasts.all.get(&id) else { return };
        let (leaves, mut goal, mut heading) = (b.leaves, b.goal, b.heading);
        let came = if leaves { b.came } else { self.step };
        let mut pos = Pos::new(b.x, self.map.height(b.x, b.z), b.z);
        let there = self.players.all().filter(|(_, p)| p.here && !p.put_away);
        let nearest = there.min_by_key(|(id, p)| (flat(pos, p.pos), *id)).map(|(_, p)| p.pos);
        let Some(from) = nearest.filter(|at| flat(pos, *at) <= self.far(GONE_MM) && self.step <= came + FLEE_STEPS)
        else {
            self.beasts.all.remove(&id);
            return;
        };
        if !leaves || (self.step + u64::from(id)).is_multiple_of(LOOK) || goal == (pos.x, pos.z) {
            let away = towards(from, pos);
            let part = |n: i32| (self.far(20_000) * i64::from(n) / i64::from(cos(0))) as i32;
            let to = (pos.x.saturating_add(part(sin(away))), pos.z.saturating_add(part(cos(away))));
            let solids = (&(&self.woods.cleared(&self.map), &self.skins), &self.building);
            let land = Land { ground: &*self.map, solids: &solids };
            let way = Ways::default().find(land, (pos.x, pos.z), to);
            let corner = way.iter().flatten().find(|c| flat(pos, Pos::new(c.0, 0, c.1)) > self.far(200));
            goal = corner.copied().unwrap_or((pos.x, pos.z));
        }
        let at = Pos::new(goal.0, pos.y, goal.1);
        let left = flat(pos, at);
        if left > 0 {
            heading = towards(pos, at);
            let far = (self.beast_pace(WOLF) / STEPS_PER_SECOND).min(left) as i64;
            let part = |n: i32| (far * i64::from(n) / i64::from(cos(0))) as i32;
            let next = (pos.x.saturating_add(part(sin(heading))), pos.z.saturating_add(part(cos(heading))));
            if self.map.land().inside(next.0, next.1) {
                pos = Pos::new(next.0, pos.y, next.1);
            }
        }
        if let Some(b) = self.beasts.all.get_mut(&id) {
            (b.x, b.z, b.heading, b.goal, b.came, b.leaves) = (pos.x, pos.z, heading, goal, came, true);
        }
    }

    /// A boar runs off and goes home.
    pub(crate) fn beast_leaves(&mut self, id: u16) {
        let Some(b) = self.beasts.all.remove(&id) else { return };
        if !charges(b.kind) {
            return;
        }
        self.beasts.rested.insert(id, self.step + BOAR_RESTS);
        let from = self.players.get(b.prey).map_or((b.x, b.z), |p| (p.pos.x, p.pos.z));
        let solids = (&(&self.woods.cleared(&self.map), &self.skins), &self.building);
        let land = Land { ground: &*self.map, solids: &solids };
        let map = &self.map;
        let fit = |x, z| map.land().inside(x, z) && map.land().water(x, z).is_none();
        self.wild.run_off(land, id, self.step, (b.x, b.z), from, fit);
    }

    /// Teeth or tusks of one that stands at `from` take this much of a whole life, in percent. A step aside
    /// gets out from under them, and a guard that faces them stops them.
    fn mauled(&mut self, who: PlayerId, kind: u8, pct: i64, from: Pos) {
        // The other of the pair may have been first.
        if self.fights.has_fallen(who) {
            return;
        }
        let Some((place, mut struck)) = self.meet(who) else { return };
        let Some(at) = self.players.get(who).map(|p| p.pos) else { return };
        if struck.dodge > 0 {
            return;
        }
        // Where they meet: half a metre from whoever is bitten, on the side it comes from.
        let way = towards(at, from);
        let part = |n: i32| (self.far(500) * i64::from(n) / i64::from(cos(0))) as i32;
        let met =
            Pos::new(at.x.saturating_add(part(sin(way))), at.y + self.far(700), at.z.saturating_add(part(cos(way))));
        let front = self.fights.rules.guard.front * 65_536 / 360;
        let looks = self.fights.stands(who).map(|(_, turn)| turn);
        let faced = looks.is_some_and(|turn| i64::from(between(way, turn).unsigned_abs()) <= front);
        if faced && guarding(&self.fights.rules, &struck) {
            let cost = if charges(kind) { GUARD_BOAR } else { GUARD_WOLF };
            struck.stamina = (struck.stamina - cost).max(0);
            if let Some((g, i)) = place {
                self.fights.groups[g].fight.fighters[i] = struck;
            }
            let by = attacker(kind);
            self.events.push((Audience::Place { pos: met }, Event::Blocked { by, who, parry: false, pos: met }));
            return;
        }
        let damage = self.fights.rules.life * pct.clamp(0, 100);
        let died = wound(&self.fights.rules, &mut struck, LEG, damage, maths::v(0, 0, 1));
        self.blow_done((attacker(kind), who, met), (place, struck), (LEG, damage, died), None);
    }
}
