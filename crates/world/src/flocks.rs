//! The lost flock of Stonevale and the wild horses of the Dyers' Meadow: whoever offers them fodder leads the one and
//! has the other. A flock follows whoever fed it last, so anybody may lead it off, and gives its wool at a Stock Pen.

use crate::commands::Who;
use crate::World;
use ff_animals::way::{self, Land, Spot, Ways};
use ff_animals::wild::{mix, Seen, Wild, HORSE, SHEEP};
use ff_api::{Audience, Box3, BuildKind, Event, Ground, PlayerId, Refusal, Stack};
use ff_base::{cos, sin, wire_struct, Bad, Pos, Reader, Wire, STEPS_PER_SECOND};
use ff_building::Shape;
use std::collections::BTreeMap;

/// One that is led looks for its way this often, in steps.
const LOOK: u64 = STEPS_PER_SECOND / 2;
/// All sheep this near to the one that is fed come along.
const FLOCK_MM: u64 = 25_000;
/// Each stands somewhere between these from whom it follows, and from further off than the last it runs.
const BESIDE_MM: (u64, u64) = (1800, 4200);
const HURRY_MM: u64 = 7000;
/// How far its place gives way to what stands there.
const SPOT_GIVES_MM: i32 = 3000;
/// Nobody feeds an animal on another storey.
const UP_MM: u32 = 2500;
const PEN: &str = "stock_pen";
const MOUNT: &str = "riding_horse";

wire_struct! {
    /// A sheep that follows somebody.
    #[derive(Copy)]
    pub struct Led {
        pub by: PlayerId,
        pub x: i32,
        pub z: i32,
        /// The next corner of its way.
        pub goal: (i32, i32),
        /// When it has forgotten the fodder.
        pub until: u64,
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Flocks {
    led: BTreeMap<u16, Led>,
}

impl Flocks {
    pub(crate) fn is_empty(&self) -> bool {
        self.led.is_empty()
    }

    pub(crate) fn ids(&self) -> impl Iterator<Item = u16> + '_ {
        self.led.keys().copied()
    }

    pub(crate) fn has(&self, id: u16) -> bool {
        self.led.contains_key(&id)
    }

    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        self.led.put(out);
    }

    /// Bytes may come from a damaged file, and today's map may have other animals than the one it was written on.
    pub(crate) fn read(step: u64, longest: u64, wild: &Wild, r: &mut Reader) -> Result<Self, Bad> {
        let mut led: BTreeMap<u16, Led> = Wire::get(r)?;
        let far = |v: i32| v.unsigned_abs() > 100_000_000;
        if led.values().any(|l| [l.x, l.z, l.goal.0, l.goal.1].into_iter().any(far)) {
            return Err(Bad::Value);
        }
        led.retain(|id, _| wild.kind(*id) == SHEEP);
        // The balance may let them follow for less long today.
        led.values_mut().for_each(|l| l.until = l.until.min(step + longest));
        Ok(Self { led })
    }
}

fn flat(a: (i32, i32), b: (i32, i32)) -> u64 {
    Pos::new(a.0, 0, a.1).distance(Pos::new(b.0, 0, b.1))
}

/// So far on the straight way to a place, and no further than it.
fn toward(from: Spot, to: Spot, far: u64) -> Spot {
    let left = flat(from, to).max(1);
    let far = far.min(left) as i64;
    let on = |a: i32, b: i32| a.saturating_add((far * (i64::from(b) - i64::from(a)) / left as i64) as i32);
    if far as u64 == left {
        to
    } else {
        (on(from.0, to.0), on(from.1, to.1))
    }
}

impl World {
    /// Where it is at a step: a little further along its way for one that is to come.
    pub(crate) fn led_seen(&self, id: u16, step: u64) -> Option<Seen> {
        let l = self.flocks.led.get(&id)?;
        let far = step.saturating_sub(self.step).min(STEPS_PER_SECOND) * self.length("flock_walk_mm_per_s", 2200);
        let (x, z) = toward((l.x, l.z), l.goal, far / STEPS_PER_SECOND);
        Some(Seen { id, kind: SHEEP, x, z, fleeing: false, up: 0 })
    }

    pub(crate) fn led_longest(&self) -> u64 {
        self.number("flock_follows_seconds", 600) * STEPS_PER_SECOND
    }

    /// Whether these animals let this player come close: on their knees, with nothing sharp in hand and something to
    /// eat in the bag.
    pub(crate) fn is_gentle(&self, id: PlayerId) -> bool {
        let Some(p) = self.players.get(id) else { return false };
        let fodder = self.content.find_item("fodder").is_some_and(|f| p.bag.count(f) > 0);
        p.input.crouch && !self.fights.is_armed(id) && fodder
    }

    /// See `PlayerCommand::Coax`.
    pub(crate) fn coax(&mut self, who: Who, id: u16) -> Result<(), Refusal> {
        if self.expedition.is_some() {
            return Err(Refusal::NotPossibleHere {});
        }
        let seen = self.game(id, self.step).ok_or(Refusal::NoSuchThing {})?;
        let pos = Pos::new(seen.x, self.map.height(seen.x, seen.z), seen.z);
        let reach = self.length("coax_reach_mm", 3000);
        if flat((pos.x, pos.z), (who.pos.x, who.pos.z)) > reach || pos.y.abs_diff(who.pos.y) > self.far(UP_MM) {
            return Err(Refusal::TooFar {});
        }
        if seen.fleeing {
            return Err(Refusal::Busy {});
        }
        if !ff_animals::free_way(
            who.pos,
            pos,
            self.scale(),
            &(&(&self.woods.cleared(&self.map), &self.skins), &self.building),
        ) {
            return Err(Refusal::Blocked {}); // not through a wall
        }
        match seen.kind {
            SHEEP => self.lead(who, &seen)?,
            HORSE => self.catch_horse(who, id, pos)?,
            _ => return Err(Refusal::Invalid {}),
        }
        self.events.push((Audience::Place { pos }, Event::Coaxed { by: who.id, kind: seen.kind, pos }));
        Ok(())
    }

    fn spend_fodder(&mut self, who: Who, amount: u32) -> Result<(), Refusal> {
        let fodder = Stack { item: self.content.find_item("fodder").ok_or(Refusal::NoSuchThing {})?, amount };
        let bag = self.bag_with(who, |bag| bag.take(&vec![(fodder.item, amount)]))?;
        self.set_bag(who, bag);
        self.count(|b| &mut b.used, &[(fodder.item, amount)]);
        Ok(())
    }

    /// The whole flock comes along, also when it follows somebody else just now.
    fn lead(&mut self, who: Who, fed: &Seen) -> Result<(), Refusal> {
        self.spend_fodder(who, self.number("flock_fodder", 1) as u32)?;
        let near = self.game_near(self.step, &[(fed.x, fed.z)], self.far(FLOCK_MM));
        let until = self.step + self.led_longest();
        let far = self.far(FLOCK_MM);
        let comes = |s: &&Seen| s.kind == SHEEP && !s.fleeing && flat((s.x, s.z), (fed.x, fed.z)) <= far;
        for s in near.iter().filter(comes) {
            self.flocks.led.insert(s.id, Led { by: who.id, x: s.x, z: s.z, goal: (s.x, s.z), until });
        }
        Ok(())
    }

    /// It is the team's from now on, grown, and better than a bought one in one thing.
    fn catch_horse(&mut self, who: Who, id: u16, pos: Pos) -> Result<(), Refusal> {
        let content = std::sync::Arc::clone(&self.content);
        let kind = content.find_transport(MOUNT).ok_or(Refusal::NoSuchThing {})?;
        if !self.progress.team(who.team).is_some_and(|t| t.may_build_transport(kind)) {
            return Err(Refusal::NotUnlocked {});
        }
        let solids = (&(&self.woods.cleared(&self.map), &self.skins), &self.building);
        self.animals.check_add(&content, kind, who.team, pos, &*self.map, &solids)?;
        let (entity, next) = self.new_entity()?;
        self.spend_fodder(who, self.number("wild_horse_fodder", 5) as u32)?;
        self.next_entity = next;
        let turn = mix(self.seed, u64::from(id), 3) as u16;
        self.animals.add(&content, entity, kind, who.team, pos, turn);
        let (least, most) =
            (self.number("wild_horse_trait_least_pct", 105), self.number("wild_horse_trait_most_pct", 115));
        let drawn = mix(self.seed ^ 0x4025, u64::from(entity.0), self.step);
        self.animals.tamed(&content, entity, (least + (drawn >> 8) % (most.saturating_sub(least) + 1)) as u8, drawn);
        self.mark_vehicle(who.id, entity);
        self.wild.away_until(id, self.step + self.number("wild_horse_back_seconds", 10_800) * STEPS_PER_SECOND);
        let site = self.map.site_at(pos.x, pos.z);
        self.events.push((Audience::Place { pos }, Event::Placed { entity, site, by: who.id }));
        Ok(())
    }

    /// It has had enough, stands about for a while and walks home. From where no way leads home it is gone for a while.
    pub(crate) fn led_no_more(&mut self, id: u16) {
        if let Some(l) = self.flocks.led.remove(&id) {
            let solids = (&(&self.woods.cleared(&self.map), &self.skins), &self.building);
            let land = Land { ground: &*self.map, solids: &solids };
            if !self.wild.walk_home(land, id, self.step, (l.x, l.z)) {
                let back = self.number("flock_strays_seconds", 300) * STEPS_PER_SECOND;
                self.wild.away_until(id, self.step + back);
            }
        }
    }

    pub(crate) fn flocks_step(&mut self) {
        let ids: Vec<u16> = self.flocks.ids().collect();
        for id in ids {
            self.led_walks(id);
            if (self.step + u64::from(id)).is_multiple_of(STEPS_PER_SECOND) {
                self.shorn(id);
            }
        }
    }

    fn led_walks(&mut self, id: u16) {
        let Some(&l) = self.flocks.led.get(&id) else { return };
        let leader = self.players.get(l.by).filter(|p| p.here && !self.fights.has_fallen(l.by));
        let lost = self.length("flock_loses_mm", 30_000);
        let here = (l.x, l.z);
        let Some(to) = leader.map(|p| (p.pos.x, p.pos.z)).filter(|to| self.step < l.until && flat(here, *to) <= lost)
        else {
            return self.led_no_more(id);
        };
        // Each has its own place around them, or six sheep would stand in one spot.
        let own = mix(self.seed, u64::from(id), 5);
        let beside = (self.far(BESIDE_MM.0 + (own >> 20) % (BESIDE_MM.1 - BESIDE_MM.0))) as i64;
        let part = |n: i32| (beside * i64::from(n) / i64::from(ff_base::UNIT)) as i32;
        let spot = (to.0.saturating_add(part(sin(own as u16))), to.1.saturating_add(part(cos(own as u16))));
        let away = flat(here, to);
        let mut l = l;
        if (self.far(BESIDE_MM.0)..=self.far(BESIDE_MM.1)).contains(&away) {
            l.goal = here; // near enough: it grazes
        } else {
            let solids = (&(&self.woods.cleared(&self.map), &self.skins), &self.building);
            let land = Land { ground: &*self.map, solids: &solids };
            let corner = |from: Spot| {
                let way = way::free_near(land, spot, self.far(SPOT_GIVES_MM))
                    .and_then(|s| Ways::default().find(land, from, s));
                way.iter().flatten().copied().find(|c| flat(from, *c) > self.far(200)).unwrap_or(from)
            };
            if (self.step + u64::from(id)).is_multiple_of(LOOK) {
                l.goal = corner(here);
            }
            let left = flat(here, l.goal);
            if left > 0 {
                let pace = match away > self.far(HURRY_MM) {
                    true => self.length("wild_sheep_run_mm_per_s", 6000),
                    false => self.length("flock_walk_mm_per_s", 2200),
                };
                let next = toward(here, l.goal, pace / STEPS_PER_SECOND);
                if self.map.inside(next.0, next.1) {
                    (l.x, l.z) = next;
                }
                // Round the corner at once. Where no way leads on it waits for its next look: searching costs.
                if (l.x, l.z) == l.goal {
                    l.goal = corner(l.goal);
                }
            }
        }
        self.flocks.led.insert(id, l);
    }

    /// At a Stock Pen of whoever leads it a sheep gives its wool, and is gone for a while.
    fn shorn(&mut self, id: u16) {
        let Some(&l) = self.flocks.led.get(&id) else { return };
        let Some(p) = self.players.get(l.by) else { return };
        let who = Who { id: l.by, team: p.team, pos: p.pos };
        let at = Pos::new(l.x, self.map.height(l.x, l.z), l.z);
        let reach = self.length("flock_pen_mm", 8000).min(1_000_000) as i32;
        let around = Box3 {
            low: at.plus(Pos::new(-reach, -self.far(3000), -reach)),
            high: at.plus(Pos::new(reach, self.far(3000), reach)),
        };
        let pen = self.content.find_machine(PEN);
        let is_pen = |entity| {
            self.building.get(entity).is_some_and(|b| {
                let pens = matches!(b.shape, Shape::Block { kind: BuildKind::Machine { id }, .. } if Some(id) == pen);
                b.team == who.team && pens
            })
        };
        if !self.building.blocks_near(&around).any(is_pen) {
            return;
        }
        let Some(wool) = self.content.find_item("wool") else { return };
        let amount = self.number("flock_wool", 12) as u32;
        self.flocks.led.remove(&id);
        self.wild.away_until(id, self.step + self.number("flock_back_seconds", 7200) * STEPS_PER_SECOND);
        self.bring_home(who, vec![Stack { item: wool, amount }]);
    }
}
