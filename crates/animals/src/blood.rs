//! Breeding horses. A foal has the pace, hardiness and load of its parents, a little better or
//! worse, and all three together can only be so much above a bought horse: a line is bred for
//! speed, for carrying or for standing blows. Bought horses all have 100 in each.

use crate::wild::mix;
use crate::{Animals, Mount};
use ff_api::{EntityId, TeamId};
use ff_base::{wire_struct, Bad, Pos, Reader, Wire, STEPS_PER_SECOND};
use ff_content::{Content, TransportKind};

/// No save holds more than this, whatever the balance said when it was written.
const HIGHEST: u8 = 200;

wire_struct! {
    /// In percent of a bought horse.
    #[derive(Copy)]
    pub struct Traits {
        /// Its fastest speed.
        pub pace: u8,
        /// What it takes before it lies down.
        pub hardy: u8,
        /// The room in its saddlebags.
        pub load: u8,
    }
}

impl Default for Traits {
    fn default() -> Self {
        Self { pace: 100, hardy: 100, load: 100 }
    }
}

impl Traits {
    /// Room in saddlebags that would have `base` places on a bought horse.
    pub fn slots(self, base: u16) -> u16 {
        (u32::from(base) * u32::from(self.load) / 100).min(u32::from(u16::MAX)) as u16
    }

    fn list(self) -> [u8; 3] {
        [self.pace, self.hardy, self.load]
    }

    fn possible(self) -> bool {
        self.list().iter().all(|t| (100..=HIGHEST).contains(t))
    }
}

wire_struct! {
    /// What only some horses have.
    #[derive(Copy)]
    pub struct Blood {
        pub traits: Traits,
        /// Born here, not bought: giving it back brings nothing, or fodder would turn into cloth and iron.
        pub bred: bool,
        /// Steps until a foal is grown. Until then nobody rides or loads it.
        pub grows: u32,
        /// Steps until it can be a parent again.
        pub rest: u32,
    }
}

/// The numbers of breeding, from the balance (`breed_...`).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Breeding {
    /// How near the fold both parents have to stand.
    pub reach_mm: u64,
    pub grow_steps: u32,
    pub rest_steps: u32,
    /// The most that one trait can reach, and the most that all three can be above 100 together.
    pub trait_most: u8,
    pub sum_most: u32,
    /// A trait of a foal differs from the middle of its parents by -1, 0, 1 or 2 of these.
    pub step: u8,
}

impl Breeding {
    /// A content without the numbers breeds nothing.
    pub fn new(content: &Content) -> Self {
        let n = |id: &str| content.balance.get(id).map_or(0, |v| (*v).clamp(0, 1_000_000) as u64);
        let steps = |id| (n(id) * STEPS_PER_SECOND).min(u64::from(u32::MAX)) as u32;
        Self {
            reach_mm: n("breed_reach_mm"),
            grow_steps: steps("breed_grow_seconds").max(1),
            rest_steps: steps("breed_rest_seconds"),
            trait_most: n("breed_trait_most_pct").clamp(100, u64::from(HIGHEST)) as u8,
            sum_most: n("breed_sum_most_pct") as u32,
            step: n("breed_step_pct").min(50) as u8,
        }
    }

    /// The traits of a foal of these two. `drawn` is a number that looks like chance.
    pub fn child(&self, a: Traits, b: Traits, drawn: u64) -> Traits {
        let mut child = a.list();
        for (i, (mine, other)) in child.iter_mut().zip(b.list()).enumerate() {
            let middle = (i32::from(*mine) + i32::from(other)) / 2;
            let steps = (mix(drawn, i as u64, 1) % 4) as i32 - 1;
            *mine = (middle + steps * i32::from(self.step)).clamp(100, i32::from(self.trait_most)) as u8;
        }
        // Too much in all: what it has least of gives way, so that a line keeps what it is bred for.
        while child.iter().map(|t| u32::from(*t - 100)).sum::<u32>() > self.sum_most {
            let Some(least) = child.iter_mut().filter(|t| **t > 100).min() else { break };
            *least -= 1;
        }
        let [pace, hardy, load] = child;
        Traits { pace, hardy, load }
    }
}

impl Animals {
    pub fn traits(&self, entity: EntityId) -> Traits {
        self.blood.get(&entity).map_or_else(Traits::default, |b| b.traits)
    }

    pub fn is_young(&self, entity: EntityId) -> bool {
        self.blood.get(&entity).is_some_and(|b| b.grows > 0)
    }

    pub fn is_bred(&self, entity: EntityId) -> bool {
        self.blood.get(&entity).is_some_and(|b| b.bred)
    }

    /// Whether the team may have one more.
    pub fn has_room(&self, team: TeamId) -> bool {
        self.all.values().filter(|m| m.team == team).count() < self.rules.each_team
    }

    /// The two horses of the team that would breed at this place: the nearest that stand near it,
    /// grown, rested, on their feet and with nobody on them.
    pub fn parents(&self, content: &Content, team: TeamId, at: Pos, reach_mm: u64) -> Option<[EntityId; 2]> {
        let horse = |m: &Mount| content.transport(m.kind).is_some_and(|t| t.kind == TransportKind::Mount);
        let may = |(id, m): &(&EntityId, &Mount)| {
            let tired = self.blood.get(*id).is_some_and(|b| b.grows > 0 || b.rest > 0);
            let level = m.pos.y.abs_diff(at.y) <= 3000;
            let still = m.rider.is_none() && m.down == 0 && m.gait.rests() && !self.calls.contains_key(*id);
            m.team == team && horse(m) && level && still && !tired && m.pos.within(Pos { y: m.pos.y, ..at }, reach_mm)
        };
        let mut near: Vec<(u64, EntityId)> =
            self.all.iter().filter(may).map(|(id, m)| (m.pos.distance2(at) as u64, *id)).collect();
        near.sort_unstable();
        match near[..] {
            [(_, a), (_, b), ..] => Some([a, b]),
            _ => None,
        }
    }

    /// A foal of the two is born here. The caller has checked the place with `check_add`.
    pub fn foal(
        &mut self,
        content: &Content,
        entity: EntityId,
        parents: [EntityId; 2],
        pos: Pos,
        rules: &Breeding,
        drawn: u64,
    ) {
        let Some(&Mount { kind, team, gait, .. }) = self.all.get(&parents[0]) else { return };
        let traits = rules.child(self.traits(parents[0]), self.traits(parents[1]), drawn);
        for parent in parents {
            let blood =
                self.blood.entry(parent).or_insert(Blood { traits: Traits::default(), bred: false, grows: 0, rest: 0 });
            blood.rest = rules.rest_steps;
        }
        self.add(content, entity, kind, team, pos, gait.heading);
        self.blood.insert(entity, Blood { traits, bred: true, grows: rules.grow_steps, rest: 0 });
        let health = self.kind_of(content, entity, kind).health;
        if let Some(foal) = self.all.get_mut(&entity) {
            foal.health = health;
            foal.luggage.set_slots(traits.slots(foal.luggage.slots()));
        }
    }

    /// A horse that was wild a moment ago: grown, and better than a bought one in one thing. Giving it back brings
    /// nothing, as with one that was born here.
    pub fn tamed(&mut self, content: &Content, entity: EntityId, pct: u8, drawn: u64) {
        let mut traits = Traits::default();
        let better = [&mut traits.pace, &mut traits.hardy, &mut traits.load].into_iter().nth((drawn % 3) as usize);
        if let Some(better) = better {
            *better = pct.clamp(100, HIGHEST);
        }
        self.blood.insert(entity, Blood { traits, bred: true, grows: 0, rest: 0 });
        let Some(kind) = self.all.get(&entity).map(|m| m.kind) else { return };
        let health = self.kind_of(content, entity, kind).health;
        if let Some(horse) = self.all.get_mut(&entity) {
            horse.health = health;
            horse.luggage.set_slots(traits.slots(horse.luggage.slots()));
        }
    }

    /// One step older.
    pub(crate) fn age(&mut self) {
        let plain = Traits::default();
        self.blood.retain(|_, b| {
            (b.grows, b.rest) = (b.grows.saturating_sub(1), b.rest.saturating_sub(1));
            b.bred || b.traits != plain || b.rest > 0
        });
    }

    /// After the horses: what sets some apart, and with it their health and room.
    pub(crate) fn read_blood(&mut self, content: &Content, r: &mut Reader) -> Result<(), Bad> {
        self.blood = Wire::get(r)?;
        let fits = |(id, b): (&EntityId, &Blood)| {
            let horse = self.all.get(id).and_then(|m| content.transport(m.kind));
            horse.is_some_and(|t| t.kind == TransportKind::Mount) && b.traits.possible()
        };
        if !self.blood.iter().all(fits) {
            return Err(Bad::Value);
        }
        let ids: Vec<EntityId> = self.all.keys().copied().collect();
        for id in ids {
            let (traits, young) = (self.traits(id), self.is_young(id));
            let Some(kind) = self.all.get(&id).map(|m| m.kind) else { continue };
            let most = self.kind_of(content, id, kind).health;
            let Some(mount) = self.all.get_mut(&id) else { continue };
            if young && (mount.rider.is_some() || mount.luggage.items().next().is_some()) {
                return Err(Bad::Value);
            }
            mount.health = mount.health.min(most);
            mount.luggage.set_slots(traits.slots(mount.luggage.slots()));
        }
        Ok(())
    }
}
