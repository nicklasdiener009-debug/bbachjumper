//! The hand crank: gives force only while somebody holds it.

use crate::commands::{Who, HAND_REACH_MM};
use crate::World;
use ff_api::{EntityId, PlayerId, Refusal, SiteChange};
use ff_content::Source;

/// What `SiteChange::Flow` says of a crank that is held, and of one that is let go.
const HELD: u8 = 101;
const STILL: u8 = 100;
/// So much farther than the hand reaches, who holds may step before the crank is let go.
const SWAY_MM: u64 = 500;

impl World {
    /// Takes hold of a crank, or lets it go.
    pub(crate) fn crank(&mut self, who: Who, machine: EntityId, on: bool) -> Result<(), Refusal> {
        if !on {
            // Letting go of what one doesn't hold says nothing: the hold may have ended already.
            if self.cranks.get(&machine) == Some(&who.id) {
                self.let_crank_go(machine);
            }
            return Ok(());
        }
        let site = self.own(who, machine, HAND_REACH_MM)?;
        if !self.is_crank(machine) {
            return Err(Refusal::NotPossibleHere {});
        }
        match self.cranks.get(&machine) {
            Some(by) if *by == who.id => return Ok(()),
            Some(_) => return Err(Refusal::Busy {}),
            None => {}
        }
        // Two hands hold one crank.
        self.let_cranks_of(who.id);
        self.cranks.insert(machine, who.id);
        self.change(site, SiteChange::Flow { entity: machine, percent: HELD });
        Ok(())
    }

    pub(crate) fn is_crank(&self, entity: EntityId) -> bool {
        let kind = self.machine_kind(entity).and_then(|id| self.content.machine(id));
        kind.is_some_and(|m| m.source == Some(Source::Hand))
    }

    fn let_crank_go(&mut self, machine: EntityId) {
        self.cranks.remove(&machine);
        if let Some(site) = self.building.get(machine).map(|b| b.site) {
            self.change(site, SiteChange::Flow { entity: machine, percent: STILL });
        }
    }

    pub(crate) fn let_cranks_of(&mut self, player: PlayerId) {
        let held: Vec<EntityId> = self.cranks.iter().filter(|(_, by)| **by == player).map(|(e, _)| *e).collect();
        held.into_iter().for_each(|machine| self.let_crank_go(machine));
    }

    /// Whoever has walked off, is gone, lies on the ground, draws a weapon or steers a spider holds nothing any more.
    pub(crate) fn tick_cranks(&mut self) {
        let lets_go: Vec<EntityId> = self
            .cranks
            .iter()
            .filter(|(machine, by)| {
                let near = self.players.get(**by).filter(|p| p.here).and_then(|p| {
                    let far = self.building.distance(&self.content, **machine, p.pos)?;
                    let free =
                        !self.fights.has_fallen(**by) && !self.fights.is_armed(**by) && self.steers(**by).is_none();
                    Some(far <= HAND_REACH_MM + SWAY_MM && free)
                });
                near != Some(true)
            })
            .map(|(machine, _)| *machine)
            .collect();
        lets_go.into_iter().for_each(|machine| self.let_crank_go(machine));
    }
}
