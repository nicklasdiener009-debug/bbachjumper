//! The cage in the shaft of a mine. Whoever stands at the shaft takes it with the use key: on its east half down to the
//! next level, on its west half back up. Anybody may, also who has come to raid.

use crate::commands::Who;
use crate::World;
use ff_api::{Ground, Refusal};
use ff_base::Pos;
use ff_terrain::{LEVELS, SHAFT_REACH_MM};

/// Who has stepped out of the cage stands so far from the middle of the shaft, on the half they took it from, so that
/// the same key goes on the same way.
const STEP_OUT_MM: i32 = 2000;

impl World {
    /// Rides the cage. `None` when nobody stands at a shaft here.
    pub(crate) fn ride_cage(&mut self, who: Who) -> Option<Result<(), Refusal>> {
        let (mine, level) = cage_at(&self.map, who.pos)?;
        let middle = mine.shaft_at(who.pos.y);
        let down = who.pos.x >= middle.x;
        let next = match (level, down) {
            (0, _) => 1,
            (LEVELS, true) => return Some(Err(Refusal::NotPossibleHere {})),
            (l, true) => l + 1,
            (l, false) => l - 1,
        };
        // From the land there is only the way down; the step out says which half they stand on there.
        let x = middle.x + if level == 0 || down { STEP_OUT_MM } else { -STEP_OUT_MM };
        let y = if next == 0 { self.map.height(x, middle.z) } else { mine.floor_of(next) };
        self.players.put(who.id, Pos::new(x, y, middle.z));
        Some(Ok(()))
    }
}

/// The mine whose cage is within reach of this place, and the level it is on.
fn cage_at(map: &ff_terrain::Map, pos: Pos) -> Option<(ff_terrain::Mine, u8)> {
    let near = |m: &&ff_terrain::Mine| m.shaft_at(pos.y).distance(pos) <= SHAFT_REACH_MM;
    let mine = *map.mines().iter().find(near)?;
    let level = map.storey(pos);
    // Not in the air high over the shaft, or somewhere far below it that is no level.
    let there = level > 0 || pos.y.abs_diff(map.height(pos.x, pos.z)) <= 4000;
    there.then_some((mine, level))
}
