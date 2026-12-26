//! What raiders do in another world, so that their own world hears of it. A host writes it down beside the trip and
//! has the ledger close the trip with it; at home it waits here between the command that brings it and `TripEnded`.

use crate::World;
use ff_api::{Deeds, PlayerId, TeamId, TripId};
use ff_base::{wire_struct, Bad, Reader, Wire};
use ff_raids::RaidId;
use std::collections::BTreeMap;

wire_struct! {
    #[derive(Default)]
    pub struct DeedBook {
        /// By trip: of guests here until the ledger has closed it, and of own travellers from there on.
        pub trips: BTreeMap<TripId, Deeds>,
        /// Under which number somebody was here last in a raid that goes on: by raid, their world and their name.
        /// A guest gets a new number with every trip.
        pub known: BTreeMap<(u64, u64, String), PlayerId>,
        /// Pieces of wall that each team broke at others in the last raid hour.
        pub walls: BTreeMap<TeamId, u32>,
    }
}

impl World {
    pub(crate) fn has_deeds(&self) -> bool {
        self.deeds != DeedBook::default() || !self.hours.raids.late().is_empty()
    }

    pub(crate) fn write_deeds(&self, out: &mut Vec<u8>) {
        self.deeds.put(out);
        self.hours.raids.late().put(out);
    }

    /// Comes after the players, trips, guests and raids. What fits to none of them is left out.
    pub(crate) fn read_deeds(&mut self, r: &mut Reader) -> Result<(), Bad> {
        let mut deeds = DeedBook::get(r)?;
        self.hours.raids.set_late(Wire::get(r)?);
        deeds.trips.retain(|trip, _| self.is_travelling(*trip) || self.is_visiting(*trip));
        deeds.known.retain(|(raid, ..), _| self.hours.raids.is_running(RaidId(*raid)));
        deeds.walls.retain(|team, _| self.progress.team(*team).is_some());
        self.deeds = deeds;
        Ok(())
    }

    fn is_travelling(&self, trip: TripId) -> bool {
        self.trips().is_some_and(|t| t.travellers().any(|(_, a)| a.trip == trip))
    }

    fn is_visiting(&self, trip: TripId) -> bool {
        self.guests.leaving.contains_key(&trip) || self.guests.here.values().any(|g| g.trip == trip)
    }

    /// What the raider of this trip has done here, for the ledger.
    pub fn deeds(&self, trip: TripId) -> Deeds {
        self.deeds.trips.get(&trip).copied().unwrap_or_default()
    }

    /// Pieces of wall that this team broke at others in the last raid hour.
    pub fn walls_broken_there(&self, team: TeamId) -> u32 {
        self.deeds.walls.get(&team).copied().unwrap_or(0)
    }

    /// The ledger told it of a trip of this world. Nothing counts before the trip ends, so it may be heard again.
    pub(crate) fn raided_there(&mut self, trip: TripId, deeds: Deeds) {
        if self.is_travelling(trip) {
            self.deeds.trips.insert(trip, deeds);
        }
    }

    /// The other world never let this traveller in. Comes just before `TripEnded`.
    pub(crate) fn never_went(&mut self, trip: TripId) {
        let found = self.trips().and_then(|t| t.travellers().find(|(_, a)| a.trip == trip)).map(|(id, _)| id);
        let Some(player) = found else { return };
        let now = self.step / ff_base::STEPS_PER_TICK;
        self.hours.raids.never_went(&self.hours.rules, now, player);
    }

    /// A guest has really attacked the base here.
    pub(crate) fn guest_attacked(&mut self, player: PlayerId) {
        if let Some(guest) = self.guests.here.get(&player) {
            self.deeds.trips.entry(guest.trip).or_default().attacked = true;
        }
    }

    /// A piece of wall broke under the blow of this raider.
    pub(crate) fn felled_wall(&mut self, player: PlayerId, team: TeamId) {
        match self.guests.here.get(&player) {
            Some(guest) => {
                let deeds = self.deeds.trips.entry(guest.trip).or_default();
                deeds.walls = deeds.walls.saturating_add(1);
            }
            None => self.add_walls(team, 1),
        }
    }

    pub(crate) fn add_walls(&mut self, team: TeamId, walls: u32) {
        if walls > 0 {
            let sum = self.deeds.walls.entry(team).or_default();
            *sum = sum.saturating_add(walls);
        }
    }
}
