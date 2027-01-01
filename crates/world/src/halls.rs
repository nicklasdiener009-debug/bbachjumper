//! Which machines stand in a hall, and what it gives them. docs/plan/HALLS.md.
//!
//! Whatever is built, taken away, broken or mended touches the place where it stands. The machines around there are
//! looked at again, a few in every tick, and the factory is told what changed for them.

use crate::World;
use ff_api::{EntityId, SiteChange};
use ff_base::{wire_struct, TICKS_PER_SECOND};
use ff_building::{Kind, Shape, TOUCHED_MM};
use ff_content::{Hall, MachineId};
use std::collections::BTreeSet;

/// So many machines are looked at in each tick. One look takes less than a millisecond.
const LOOKS: usize = 2;

wire_struct! {
    #[derive(Default)]
    pub struct Halls {
        /// Machines around which something has changed.
        pub due: BTreeSet<EntityId>,
        /// Where something has changed since the last tick.
        pub places: BTreeSet<(i32, i32)>,
    }
}

impl Halls {
    pub(crate) fn is_empty(&self) -> bool {
        self.due.is_empty() && self.places.is_empty()
    }
}

impl World {
    /// Machines that make something of a hall.
    fn hall_machines(&self) -> BTreeSet<EntityId> {
        let kinds = self.content.machines.iter().zip(0..).filter(|(m, _)| m.hall != [0; 3]);
        self.building.of_kinds(kinds.map(|(_, n)| Kind::Machine(MachineId(n))))
    }

    /// With what changed since the last tick, for a save.
    pub(crate) fn halls_now(&self) -> Halls {
        let mut halls = self.halls.clone();
        halls.places.extend(self.building.touched());
        halls
    }

    /// After loading, when everything stands and what is broken is open. The save may be older than halls are, or the
    /// content newer, so all are looked at, and those that are wrong are due. That is part of the state and saved, so
    /// that a world loaded from a later save goes on in the same order.
    pub(crate) fn halls_after_loading(&mut self, halls: Halls) {
        self.building.take_touched();
        self.halls = halls;
        let mut left = self.hall_machines();
        // What was just built is no surprise: those are found in the next tick.
        let soon = self.machines_near(&left, &self.halls.places);
        while let Some(entity) = left.pop_first() {
            for (other, hall) in self.hall_around(entity) {
                left.remove(&other);
                if !soon.contains(&other) && self.factory.hall(&self.content, other).is_some_and(|had| had != hall) {
                    self.halls.due.insert(other);
                }
            }
        }
    }

    /// Those of the machines whose hall may reach one of the places.
    fn machines_near(&self, machines: &BTreeSet<EntityId>, places: &BTreeSet<(i32, i32)>) -> BTreeSet<EntityId> {
        if places.is_empty() {
            return BTreeSet::new();
        }
        let widest = self.number("hall_widest_metres", 60).clamp(0, 64) as i32 * 1000 / TOUCHED_MM + 1;
        let near = |entity: &EntityId| {
            let Some(Shape::Block { pos, .. }) = self.building.get(*entity).map(|b| &b.shape) else { return false };
            let own = (pos.x.div_euclid(TOUCHED_MM), pos.z.div_euclid(TOUCHED_MM));
            let mut rows = places.range((own.0 - widest, i32::MIN)..=(own.0 + widest, i32::MAX));
            rows.any(|(_, z)| z.abs_diff(own.1) <= widest.unsigned_abs())
        };
        machines.iter().copied().filter(near).collect()
    }

    /// Once every tick, after everything that builds.
    pub(crate) fn look_at_halls(&mut self) {
        let mut places = std::mem::take(&mut self.halls.places);
        places.extend(self.building.take_touched());
        if !places.is_empty() {
            let due = self.machines_near(&self.hall_machines(), &places);
            self.halls.due.extend(due);
        }
        for _ in 0..LOOKS {
            let Some(entity) = self.halls.due.iter().copied().find(|e| !self.is_compared(*e)) else { break };
            self.halls.due.remove(&entity);
            for (other, hall) in self.hall_around(entity) {
                // Those on another site that the players compare in this tick get theirs in a later one.
                if !self.is_compared(other) {
                    self.halls.due.remove(&other);
                    self.house(other, hall);
                }
            }
        }
    }

    /// The machine and all others that stand in the same room on the same floor, with what it gives them.
    fn hall_around(&self, entity: EntityId) -> Vec<(EntityId, Hall)> {
        let Some(view) = self.building.hall(&self.content, entity) else { return vec![] };
        let others = view.machines.iter().copied().filter(|e| *e != entity);
        others.chain([entity]).map(|e| (e, view.hall)).collect()
    }

    fn house(&mut self, entity: EntityId, hall: Hall) {
        let Some(site) = self.building.get(entity).map(|b| b.site) else { return };
        if self.factory.hall(&self.content, entity).is_some_and(|had| had != hall) {
            self.change(site, SiteChange::Housed { entity, hall });
        }
    }

    /// Whether the players compare the site of this machine with their copy in this tick. This comes after the
    /// factories, so a copy that is right would seem wrong and be sent anew.
    fn is_compared(&self, entity: EntityId) -> bool {
        let site = self.building.get(entity).map(|b| u64::from(b.site.0));
        site.is_some_and(|site| (self.tick() + site).is_multiple_of(TICKS_PER_SECOND))
    }
}
