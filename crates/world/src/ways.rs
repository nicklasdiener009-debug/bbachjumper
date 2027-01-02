//! Where a guard can walk: straight ahead, or round what stands in the way. The search itself is shared:
//! `ff_animals::way::climb`.

use crate::World;
use ff_animals::way::climb::Climb;
use ff_animals::way::Land;
use ff_api::Ground;
use ff_base::Pos;

/// So many squares are looked at before a search gives up.
const MOST_SQUARES: usize = 900;
/// No way has more corners than this.
pub(crate) const MOST_CORNERS: usize = 64;
/// Half as wide as a body, with a little room.
const HALF: i32 = 330;
const TALL: i32 = 1800;
/// Up a stair, and down one.
const STAIR: i32 = 500;
const WADES: i32 = 1000;

impl World {
    fn climbing<R>(&self, search: impl FnOnce(Climb) -> R) -> R {
        let deep = |x, z| self.map.land().water(x, z).is_some_and(|w| w - self.map.height(x, z) > WADES);
        search(Climb {
            land: Land {
                ground: &*self.map,
                solids: &(&(&self.woods.cleared(&self.map), &self.skins), &self.building),
            },
            closed: &deep,
            half: HALF,
            tall: TALL,
            stair: STAIR,
            most_squares: MOST_SQUARES,
            most_corners: MOST_CORNERS,
        })
    }

    /// Can a body walk from one place to the other without turning, and not only to below or above it?
    pub(crate) fn walks_straight(&self, from: Pos, to: Pos) -> bool {
        self.climbing(|c| c.walks_straight(from, to))
    }

    /// The corners of a way from one place to the other. Where none is found: of one that ends nearer to it, or nothing.
    pub(crate) fn way(&self, from: Pos, to: Pos) -> Vec<Pos> {
        self.climbing(|c| c.way(from, to))
    }
}
