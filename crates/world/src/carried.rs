//! The pieces of gear that are between worlds. The goods of a trip are judged by the ledger; so are the pieces, which
//! the server writes into the same list. A home world takes them off their owner when the trip starts and keeps them
//! here until it ends; a host keeps them here between the command that brings the list and the one that moves the
//! player.

use crate::gear::Piece;
use crate::World;
use ff_api::{PlayerId, TripId};
use ff_base::wire_struct;

wire_struct! {
    #[derive(Default)]
    pub struct Carried {
        /// At home: what the trip took along. It never changes, so every time the ledger is asked it hears the same.
        pub took: Vec<Piece>,
        /// What arrives here, or goes home. At home it is `took` until the ledger says otherwise.
        pub pieces: Vec<Piece>,
    }
}

impl World {
    /// What goes home with a trip that is over on this world.
    pub fn carried_pieces(&self, trip: TripId) -> &[Piece] {
        self.carried.get(&trip).map_or(&[], |c| c.pieces.as_slice())
    }

    /// What a trip of this world took along.
    pub fn taken_pieces(&self, trip: TripId) -> &[Piece] {
        self.carried.get(&trip).map_or(&[], |c| c.took.as_slice())
    }

    /// Takes the pieces a player has on into the trip that starts.
    pub(crate) fn pack_for(&mut self, trip: TripId, player: PlayerId) {
        let took = self.pieces_for_trip(player);
        if !took.is_empty() {
            self.drop_pieces(player, &took);
            // as a loaded world would see it
            self.take_off_missing(player);
            self.carried.insert(trip, Carried { pieces: took.clone(), took });
        }
    }

    pub(crate) fn carry_pieces(&mut self, trip: TripId, pieces: &[Piece]) {
        let own = self.travel.as_ref().filter(|t| t.trips.identity().0 == trip.home);
        // Of an own trip only somebody who is away can come back.
        if own.is_some_and(|t| !t.trips.travellers().any(|(_, a)| a.trip == trip)) {
            return;
        }
        if own.is_some() || !pieces.is_empty() {
            self.carried.entry(trip).or_default().pieces = pieces.to_vec();
        } else {
            self.carried.remove(&trip);
        }
    }
}
