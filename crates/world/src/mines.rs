//! The cage in the shaft of a mine. Whoever stands at the shaft takes it with the use key: on its east half down to the
//! next level, on its west half back up. Anybody may, also who has come to raid.

use crate::commands::Who;
use crate::World;
use ff_api::Refusal;

impl World {
    /// Rides the cage. `None` when nobody stands at a shaft here.
    pub(crate) fn ride_cage(&mut self, who: Who) -> Option<Result<(), Refusal>> {
        let to = self.map.cage_ride(who.pos)?;
        Some(to.map(|to| self.players.put(who.id, to)).ok_or(Refusal::NotPossibleHere {}))
    }
}
