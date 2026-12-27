//! The lost flock of Stonevale and the wild horses of the Dyers' Meadow: whoever offers them fodder leads the one and
//! has the other. A flock follows whoever fed it last, so anybody may lead it off, and gives its wool at a Stock Pen.

use crate::commands::Who;
use crate::World;
use ff_animals::way::{Land, Ways};
use ff_animals::wild::{mix, Seen, Wild, HORSE, SHEEP};
use ff_api::{Audience, Box3, BuildKind, Event, Ground, PlayerId, Refusal, Stack};
use ff_base::{cos, sin, wire_struct, Bad, Pos, Reader, Wire, STEPS_PER_SECOND};
use ff_building::Shape;
use std::collections::BTreeMap;

/// One that is led looks for its way this often, in steps.
const LOOK: u64 = STEPS_PER_SECOND / 4;
/// All sheep this near to the one that is fed come along.
const FLOCK_MM: u64 = 25_000;
/// Each stands somewhere between these from whom it follows, and from further off than the last it runs.
const BESIDE_MM: (u64, u64) = (1800, 4200);
const HURRY_MM: u64 = 7000;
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
        let wrong = |l: &Led| [l.x, l.z, l.goal.0, l.goal.1].into_iter().any(far) || l.until > step + longest;
        if led.values().any(wrong) {
            return Err(Bad::Value);
        }
        led.retain(|id, _| wild.kind(*id) == SHEEP);
        Ok(Self { led })
    }
}

fn flat(a: (i32, i32), b: (i32, i32)) -> u64 {
    Pos::new(a.0, 0, a.1).distance(Pos::new(b.0, 0, b.1))
}

impl World {
    pub(crate) fn led_seen(&self, id: u16) -> Option<Seen> {
        let l = self.flocks.led.get(&id)?;
        Some(Seen { id, kind: SHEEP, x: l.x, z: l.z, fleeing: false, up: 0 })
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
        let reach = self.number("coax_reach_mm", 3000);
        if flat((pos.x, pos.z), (who.pos.x, who.pos.z)) > reach || pos.y.abs_diff(who.pos.y) > UP_MM {
            return Err(Refusal::TooFar {});
        }
        if seen.fleeing {
            return Err(Refusal::Busy {});
        }
        match seen.kind {
            SHEEP => self.lead(who, id, &seen)?,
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
    fn lead(&mut self, who: Who, id: u16, fed: &Seen) -> Result<(), Refusal> {
        self.spend_fodder(who, self.number("flock_fodder", 1) as u32)?;
        let near = self.game_near(self.step, &[(fed.x, fed.z)], FLOCK_MM);
        let until = self.step + self.led_longest();
        for s in near.iter().filter(|s| s.kind == SHEEP && (s.id == id || !s.fleeing)) {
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
        let solids = (&self.woods.cleared(&self.map), &self.building);
        self.animals.check_add(&content, kind, who.team, pos, &*self.map, &solids)?;
        let (entity, next) = self.new_entity()?;
        self.spend_fodder(who, self.number("wild_horse_fodder", 5) as u32)?;
        self.next_entity = next;
        let turn = mix(self.seed, u64::from(id), 3) as u16;
        self.animals.add(&content, entity, kind, who.team, pos, turn);
        let (least, most) =
            (self.number("wild_horse_trait_least_pct", 105), self.number("wild_horse_trait_most_pct", 115));
        let drawn = mix(self.seed ^ 0x4025, u64::from(entity.0), self.step);
        self.animals.tamed(entity, (least + (drawn >> 8) % (most.saturating_sub(least) + 1)) as u8, drawn);
        self.mark_vehicle(who.id, entity);
        self.wild.away_until(id, self.step + self.number("wild_horse_back_seconds", 10_800) * STEPS_PER_SECOND);
        let site = self.map.site_at(pos.x, pos.z);
        self.events.push((Audience::Place { pos }, Event::Placed { entity, site, by: who.id }));
        Ok(())
    }

    /// It has had enough, stands about for a while and walks home.
    pub(crate) fn led_no_more(&mut self, id: u16) {
        if let Some(l) = self.flocks.led.remove(&id) {
            self.wild.walk_home(id, self.step, (l.x, l.z));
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
        let lost = self.number("flock_loses_mm", 30_000);
        let here = (l.x, l.z);
        let Some(to) = leader.map(|p| (p.pos.x, p.pos.z)).filter(|to| self.step < l.until && flat(here, *to) <= lost)
        else {
            return self.led_no_more(id);
        };
        // Each has its own place around them, or six sheep would stand in one spot.
        let own = mix(self.seed, u64::from(id), 5);
        let beside = (BESIDE_MM.0 + (own >> 20) % (BESIDE_MM.1 - BESIDE_MM.0)) as i64;
        let part = |far: i64, n: i32| (far * i64::from(n) / i64::from(ff_base::UNIT)) as i32;
        let spot =
            |turn: u16| (to.0.saturating_add(part(beside, sin(turn))), to.1.saturating_add(part(beside, cos(turn))));
        let away = flat(here, to);
        let mut l = l;
        let near = flat(here, spot(own as u16));
        if away <= BESIDE_MM.1 && near > 0 && away >= BESIDE_MM.0 {
            return; // near enough: it grazes
        }
        if (self.step + u64::from(id)).is_multiple_of(LOOK) || l.goal == here {
            let solids = (&self.woods.cleared(&self.map), &self.building);
            let land = Land { ground: &*self.map, solids: &solids };
            let way = Ways::default().find(land, here, spot(own as u16));
            let way = way.or_else(|| Ways::default().find(land, here, to));
            l.goal = way.iter().flatten().copied().find(|c| flat(here, *c) > 200).unwrap_or(here);
        }
        let left = flat(here, l.goal);
        if left > 0 {
            let pace = match away > HURRY_MM {
                true => self.number("wild_sheep_run_mm_per_s", 6000),
                false => self.number("flock_walk_mm_per_s", 2200),
            };
            let far = (pace / STEPS_PER_SECOND).min(left) as i64;
            let on = |from: i32, goal: i32| {
                from.saturating_add((far * (i64::from(goal) - i64::from(from)) / left as i64) as i32)
            };
            let next = (on(l.x, l.goal.0), on(l.z, l.goal.1));
            if self.map.inside(next.0, next.1) {
                (l.x, l.z) = next;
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
        let reach = self.number("flock_pen_mm", 8000).min(100_000) as i32;
        let around =
            Box3 { low: at.plus(Pos::new(-reach, -3000, -reach)), high: at.plus(Pos::new(reach, 3000, reach)) };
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
