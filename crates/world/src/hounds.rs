//! The hounds of a kennel. While a raid is on, two of them come out for a raider who gets near, or who carries a key
//! part, run after them and hold them by the leg for a moment. They only delay: no wound comes from them, and each
//! raider is held only so often in a raid. Drowsy bait, or a raid that is over, sends them home; one that is struck
//! runs home and stays there until the raid is over. Hungry hounds stay in.

use crate::beasts::attacker;
use crate::guards::{flat, towards, UP_MM};
use crate::World;
use ff_animals::way::{Land, Ways};
use ff_animals::wild::Seen;
use ff_api::{Audience, EntityId, Event, Ground, PlayerId, TeamId};
use ff_base::{cos, sin, wire_struct, Bad, Pos, Reader, Wire, STEPS_PER_SECOND};
use ff_players::Input;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const HOUND: u8 = 4;
/// Hounds have numbers of their own, above those of the wolves.
const HOUNDS: u16 = 61_000;
/// So many at most in the whole world, for one team and for one kennel.
const MOST: usize = 96;
const MOST_OF_A_TEAM: usize = 12;
const LITTER: u8 = 6;
/// It chooses its way so often, in steps.
const LOOK: u64 = STEPS_PER_SECOND / 4;
/// So near it gets hold of a leg.
const REACH_MM: u64 = 1500;
/// From the middle of a kennel to where they come out, and where they are home again.
const DOOR_MM: i32 = 3800;
const HOME_MM: u64 = 4800;
/// One that finds no way home for so long is let in all the same.
/// No hold and no rest is longer than this, whatever the balance says.
const SOONEST: u64 = 7500;
const HOMEWARD_STEPS: u64 = 60 * STEPS_PER_SECOND;

wire_struct! {
    pub struct Hound {
        pub home: EntityId,
        pub team: TeamId,
        pub x: i32,
        pub z: i32,
        pub heading: u16,
        /// Whom it runs after. Nobody: it is on its way home.
        pub prey: Option<PlayerId>,
        /// The next corner of its way.
        pub goal: (i32, i32),
        /// It has hold of its prey until this step, and may take hold of one again from that.
        pub holds: u64,
        pub grips_at: u64,
        /// Since when it is on its way home.
        pub homeward: u64,
        /// It found no way when it last looked for one.
        pub stuck: bool,
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Hounds {
    all: BTreeMap<u16, Hound>,
    /// How many of a kennel were struck in this raid. They stay in.
    struck: BTreeMap<EntityId, u8>,
    /// How often each raider was held in this raid.
    held: BTreeMap<PlayerId, (TeamId, u8)>,
}

impl Hounds {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty() && self.struck.is_empty() && self.held.is_empty()
    }

    pub fn all(&self) -> impl Iterator<Item = (u16, &Hound)> {
        self.all.iter().map(|(id, h)| (*id, h))
    }

    /// Whether one of them has this raider by the leg.
    pub(crate) fn hold(&self, who: PlayerId, step: u64) -> bool {
        self.all.values().any(|h| h.prey == Some(who) && step < h.holds)
    }

    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        self.all.put(out);
        self.struck.put(out);
        self.held.put(out);
    }

    /// Bytes may come from a damaged file.
    pub(crate) fn read(step: u64, r: &mut Reader) -> Result<Self, Bad> {
        let new = Self { all: Wire::get(r)?, struck: Wire::get(r)?, held: Wire::get(r)? };
        let far = |v: i32| v.unsigned_abs() > 100_000_000;
        let soon = step.saturating_add(SOONEST);
        let wrong = |(id, h): (&u16, &Hound)| {
            *id < HOUNDS
                || [h.x, h.z, h.goal.0, h.goal.1].into_iter().any(far)
                || h.holds > soon
                || h.grips_at > soon
                || h.homeward > step
        };
        if new.all.len() > MOST || new.all.iter().any(wrong) {
            return Err(Bad::Value);
        }
        Ok(new)
    }
}

/// One whom hounds may go for.
struct Thief {
    id: PlayerId,
    team: TeamId,
    pos: Pos,
    soft: bool,
    /// From how far off they are smelt, in percent.
    seen: u64,
    carries: bool,
    /// Hounds may still take hold of them.
    free: bool,
}

impl World {
    pub fn hounds(&self) -> &Hounds {
        &self.hounds
    }

    /// Where one is at a step: a little further along its way for one that is to come.
    pub(crate) fn hound_seen(&self, id: u16, step: u64) -> Option<Seen> {
        let h = self.hounds.all.get(&id)?;
        let runs = step.saturating_sub(self.step).min(STEPS_PER_SECOND) as i64;
        let still = self.step < h.holds || h.goal == (h.x, h.z);
        let far = if still { 0 } else { runs * self.hound_pace() as i64 / STEPS_PER_SECOND as i64 };
        let (x, z) = ahead((h.x, h.z), h.heading, far);
        Some(Seen { id, kind: HOUND, x, z, fleeing: h.prey.is_none(), up: 0 })
    }

    fn hound_pace(&self) -> u64 {
        self.length("hound_run_mm_per_s", 6500)
    }

    /// Every step: those that are out go on, and four times a second kennels look whether to let some out.
    pub(crate) fn hounds_step(&mut self) {
        let look = self.step.is_multiple_of(LOOK);
        if self.round().is_some() || (self.hounds.all.is_empty() && !look) {
            return;
        }
        let thieves = self.thieves();
        if look {
            let raids = &self.hours.raids;
            let raided: BTreeSet<TeamId> = raids.visitors().map(|(.., team)| team).collect();
            self.hounds.held.retain(|_, (team, _)| raids.is_raided(*team));
            let building = &self.building;
            self.hounds.struck.retain(|home, _| building.get(*home).is_some_and(|b| raids.is_raided(b.team)));
            for team in raided {
                self.hounds_come(team, &thieves);
            }
        }
        let out: Vec<u16> = self.hounds.all.keys().copied().collect();
        for id in out {
            self.hound_acts(id, &thieves);
        }
    }

    /// The raiders of all raids who are on their feet.
    fn thieves(&self) -> Vec<Thief> {
        let boots = self.content.find_item(crate::defences::SOFT_BOOTS);
        let raids = &self.hours.raids;
        let there = raids.visitors().filter_map(|(id, _, team)| {
            let p = self.players.get(id).filter(|p| p.here && !self.fights.has_fallen(id))?;
            let soft = boots.is_some_and(|b| p.bag.count(b) > 0);
            let (carries, seen) = (raids.carries(id).is_some(), self.pct_of(id, "skill_seen_pct"));
            Some(Thief { id, team, pos: p.pos, soft, seen, carries, free: self.may_hold(id) })
        });
        there.collect()
    }

    /// Somebody this kennel can smell. Whoever carries a key part is smelt from far off.
    fn smelt<'a>(&self, from: Pos, team: TeamId, thieves: &'a [Thief]) -> Option<&'a Thief> {
        let notice = self.length("hound_notice_mm", 16_000);
        let far = self.length("hound_follows_mm", 60_000);
        let near = |t: &&Thief| {
            let reach = if t.carries {
                far
            } else if t.soft {
                notice * t.seen / 200
            } else {
                notice * t.seen / 100
            };
            t.team == team && flat(from, t.pos) <= reach
        };
        thieves.iter().filter(near).min_by_key(|t| (worth(t), flat(from, t.pos), t.id))
    }

    fn hounds_come(&mut self, team: TeamId, thieves: &[Thief]) {
        let pack = self.number("hound_pack", 2).min(LITTER.into()) as usize;
        for (home, pos) in self.kennels(team) {
            let struck = usize::from(self.hounds.struck.get(&home).copied().unwrap_or(0));
            let out = self.hounds.all.values().filter(|h| h.home == home).count();
            let of_team = self.hounds.all.values().filter(|h| h.team == team).count();
            let most = MOST_OF_A_TEAM.saturating_sub(of_team).min(MOST.saturating_sub(self.hounds.all.len()));
            let room = pack.saturating_sub(struck + out).min(most);
            let Some(thief) = self.smelt(pos, team, thieves).filter(|_| room > 0) else { continue };
            let (who, to) = (thief.id, thief.pos);
            let Some(door) = self.kennel_door(pos, to) else { continue };
            for n in 0..room {
                let free = (HOUNDS..=u16::MAX).find(|id| !self.hounds.all.contains_key(id)).expect("few are out");
                let hound = Hound {
                    home,
                    team,
                    x: door.x,
                    z: door.z,
                    heading: towards(door, to),
                    prey: Some(who),
                    goal: (door.x, door.z),
                    holds: 0,
                    // The second comes a little later, so that they take turns.
                    grips_at: self.step + n as u64 * self.hound_rest() / 2,
                    homeward: 0,
                    stuck: false,
                };
                self.hounds.all.insert(free, hound);
            }
            let heard = Event::Noticed { by: attacker(HOUND), who, pos: door };
            self.events.push((Audience::Place { pos: door }, heard));
        }
    }

    fn hound_rest(&self) -> u64 {
        self.number("hound_rest_seconds", 12) * STEPS_PER_SECOND
    }

    /// Outside the kennel, on the side that is nearest to a place.
    fn kennel_door(&self, home: Pos, to: Pos) -> Option<Pos> {
        let off = self.far(DOOR_MM);
        let beside = [(0, off), (off, 0), (0, -off), (-off, 0)].map(|(x, z)| {
            let (x, z) = (home.x.saturating_add(x), home.z.saturating_add(z));
            Pos::new(x, self.map.height(x, z), z)
        });
        beside.into_iter().filter(|at| self.is_free(*at, self.scale())).min_by_key(|at| flat(*at, to))
    }

    fn hound_acts(&mut self, id: u16, thieves: &[Thief]) {
        let Some(h) = self.hounds.all.get(&id).cloned() else { return };
        let pos = Pos::new(h.x, self.map.height(h.x, h.z), h.z);
        let look = (self.step + u64::from(id)).is_multiple_of(LOOK);
        // A kennel that was given bait, went hungry or is gone calls them back.
        let awake = self.hours.raids.works(self.tick(), h.home);
        let home = if look { self.kennel(h.home) } else { self.block_at(h.home).filter(|_| awake) };
        let Some(home_at) = home.or_else(|| self.block_at(h.home)) else {
            self.hounds.all.remove(&id);
            return;
        };
        let follows = self.length("hound_follows_mm", 60_000);
        let mut h = h;
        if h.prey.is_some() && home.is_none() {
            self.hound_turns(&mut h);
        }
        let after = h.prey.and_then(|p| thieves.iter().find(|t| t.id == p && t.team == h.team));
        let after = after.filter(|t| flat(home_at, t.pos) <= follows);
        if let Some(t) = after.filter(|_| look && self.step >= h.holds) {
            // It leaves one it can do nothing with for another, and anybody for a thief.
            let better = self.smelt(pos, h.team, thieves).filter(|b| worth(b) < worth(t));
            if let Some(b) = better.filter(|b| flat(home_at, b.pos) <= follows) {
                h.prey = Some(b.id);
            }
        } else if h.prey.is_some() && after.is_none() {
            // Another one, if there is one near, or home.
            h.prey = self.smelt(pos, h.team, thieves).filter(|t| flat(home_at, t.pos) <= follows).map(|t| t.id);
            h.holds = 0;
            if h.prey.is_none() {
                self.hound_turns(&mut h);
            }
        }
        let after = after.filter(|t| h.prey == Some(t.id));
        if let Some(t) = after {
            if self.step < h.holds {
                h.heading = towards(pos, t.pos);
            } else if !self.grips(&mut h, pos, t) {
                self.hound_runs(&mut h, pos, t.pos, look, self.far(REACH_MM - 500));
            }
        } else if h.prey.is_none() {
            let late = self.step > h.homeward + HOMEWARD_STEPS;
            if late || flat(pos, home_at) <= self.far(HOME_MM) {
                self.hounds.all.remove(&id);
                return;
            }
            let door = self.kennel_door(home_at, pos).unwrap_or(home_at);
            self.hound_runs(&mut h, pos, door, look, 0);
        }
        self.hounds.all.insert(id, h);
    }

    fn hound_turns(&self, h: &mut Hound) {
        (h.prey, h.holds, h.homeward) = (None, 0, self.step);
    }

    /// Each raider is held only so often, and never on a horse.
    fn may_hold(&self, who: PlayerId) -> bool {
        let held = self.hounds.held.get(&who).map_or(0, |(_, n)| *n);
        u64::from(held) < self.number("hound_holds_per_raid", 4) && !self.is_mounted(who)
    }

    /// It takes hold of a leg, if it can and may.
    fn grips(&mut self, h: &mut Hound, pos: Pos, thief: &Thief) -> bool {
        let held = self.hounds.held.get(&thief.id).map_or(0, |(_, n)| *n);
        let may = self.step >= h.grips_at && self.may_hold(thief.id);
        // Whoever lays bait at the kennel has their minds on something better.
        let may = may && self.hours.raids.beating(thief.id) != Some(h.home);
        let near = flat(pos, thief.pos) <= self.far(REACH_MM) && thief.pos.y.abs_diff(pos.y) <= self.far(UP_MM) / 2;
        if !may || !near || self.hounds.hold(thief.id, self.step) || !self.stray_sees(pos, thief.pos) {
            return false;
        }
        h.heading = towards(pos, thief.pos);
        h.goal = (pos.x, pos.z);
        h.holds = self.step + self.number("hound_hold_steps", 120);
        h.grips_at = h.holds + self.hound_rest();
        self.hounds.held.insert(thief.id, (thief.team, held.saturating_add(1)));
        self.stand_still(thief.id);
        let event =
            Event::Struck { by: attacker(HOUND), who: thief.id, part: crate::fights::LEG as u8, damage: 0, pos };
        self.events.push((Audience::Place { pos }, event));
        true
    }

    /// Whoever is held stops, and lets go of what they were at work on.
    pub(crate) fn stand_still(&mut self, who: PlayerId) {
        self.hours.raids.stop_pulling(who);
        let turn = self.players.get(who).map_or(0, |p| p.input.turn);
        let _ = self.players.set_input(who, Input { turn, ..Input::default() });
        self.fights.stop_walking(who);
    }

    /// One step along its way, up to so near.
    fn hound_runs(&self, h: &mut Hound, pos: Pos, to: Pos, look: bool, near: u64) {
        if flat(pos, to) <= near {
            h.goal = (pos.x, pos.z);
            h.heading = towards(pos, to);
            return;
        }
        if look || (h.goal == (pos.x, pos.z) && !h.stuck) {
            let solids = (&(&self.woods.cleared(&self.map), &self.skins), &self.building);
            let land = Land { ground: &*self.map, solids: &solids };
            let way = Ways::default().find(land, (pos.x, pos.z), (to.x, to.z));
            let corner = way.iter().flatten().find(|c| flat(pos, Pos::new(c.0, 0, c.1)) > self.far(200));
            h.stuck = corner.is_none();
            h.goal = corner.copied().unwrap_or((pos.x, pos.z));
        }
        let at = Pos::new(h.goal.0, pos.y, h.goal.1);
        let left = flat(pos, at);
        if left == 0 {
            return;
        }
        h.heading = towards(pos, at);
        let next = ahead((pos.x, pos.z), h.heading, (self.hound_pace() / STEPS_PER_SECOND).min(left) as i64);
        if self.map.land().inside(next.0, next.1) {
            (h.x, h.z) = next;
        }
    }

    /// Whether this is a hound that somebody does no harm: one of their own, or one that is on its way home. Their
    /// arrows fly past it.
    pub(crate) fn is_spared(&self, id: u16, by: PlayerId) -> bool {
        let Some(h) = self.hounds.all.get(&id) else { return false };
        h.prey.is_none() || !self.hours.raids.visitors().any(|(p, _, team)| p == by && team == h.team)
    }

    /// A raider's blade or arrow met one: it yelps, runs home and stays there. False: no hound has this number.
    pub(crate) fn hound_struck(&mut self, id: u16, by: PlayerId) -> bool {
        let Some(mut h) = self.hounds.all.get(&id).cloned() else { return false };
        if !self.is_spared(id, by) {
            if let Some(seen) = self.hound_seen(id, self.step) {
                self.tell_beast_hit(seen, by);
            }
            let struck = self.hounds.struck.entry(h.home).or_default();
            *struck = struck.saturating_add(1);
            self.hound_turns(&mut h);
            self.hounds.all.insert(id, h);
        }
        true
    }

    /// Blades that are being swung at hounds.
    pub(crate) fn blades_meet_hounds(&mut self) {
        let there: Vec<(u16, Pos)> = self
            .hounds
            .all
            .iter()
            .filter(|(_, h)| h.prey.is_some())
            .map(|(id, h)| (*id, Pos::new(h.x, self.map.height(h.x, h.z), h.z)))
            .collect();
        for (id, at) in there {
            if let Some(by) = self.blade_at(at, |w, p| w.hours.raids.visitors().any(|(v, ..)| v == p)) {
                self.hound_struck(id, by);
            }
        }
    }
}

/// Whom hounds go for first: the least.
fn worth(t: &Thief) -> (bool, bool) {
    (!t.free, !t.carries)
}

/// So far on from a place, that way.
fn ahead(from: (i32, i32), way: u16, far: i64) -> (i32, i32) {
    let part = |n: i32| (far * i64::from(n) / i64::from(cos(0))) as i32;
    (from.0.saturating_add(part(sin(way))), from.1.saturating_add(part(cos(way))))
}
