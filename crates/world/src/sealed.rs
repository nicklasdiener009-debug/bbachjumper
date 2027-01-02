//! Nothing is placed that shuts a small builder in.

use crate::World;
use ff_animals::way::climb::Climb;
use ff_animals::way::Land;
use ff_api::{Box3, Ground, Refusal, Solids};
use ff_base::Pos;

/// The squares of the search and a body, in the own millimetres of a small player, which are steps.
const SQUARE: i32 = 250;
const HALF: i32 = 300;
const TALL: i32 = 1800;
const STAIR: i32 = 500;
const WADES: i32 = 1000;
/// Who gets this many squares away is not shut in: 6 m.
const OUT: i32 = 24;

/// What is about to stand.
struct New(Vec<Box3>);

impl Solids for New {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.0.iter().filter(|b| b.overlaps(area)).for_each(each);
    }
}

impl World {
    /// Refuses `parts` where a small player could walk away from where they stand now, and could not with them there.
    /// Who can't get away as it is keeps nobody from building.
    pub(crate) fn seals_nobody(&self, parts: Vec<Box3>) -> Result<(), Refusal> {
        let reach = SQUARE * OUT;
        let near = |at: Pos| {
            let around = Pos::new(reach, TALL, reach);
            let area = Box3 { low: at.plus(Pos::new(-reach, -TALL, -reach)), high: at.plus(around) };
            parts.iter().any(|b| b.overlaps(&area))
        };
        let there: Vec<Pos> =
            self.bodies().filter(|(id, p)| self.is_tiny(*id) && near(p.pos)).map(|(_, p)| p.pos).collect();
        if there.is_empty() {
            return Ok(());
        }
        let new = New(parts);
        let standing = (&self.cleared(), &self.building);
        let deep = |x, z| self.map.land().water(x, z).is_some_and(|w| w - self.map.height(x, z) > WADES);
        let gets_out = |solids: &dyn Solids, from| {
            let climb = Climb {
                land: Land { ground: &*self.map, solids },
                closed: &deep,
                half: HALF,
                tall: TALL,
                stair: STAIR,
                most_squares: 0,
                most_corners: 0,
            };
            climb.gets_out(from, SQUARE, OUT)
        };
        let shut_in = there.into_iter().any(|from| !gets_out(&(&standing, &new), from) && gets_out(&standing, from));
        if shut_in {
            return Err(Refusal::Blocked {});
        }
        Ok(())
    }
}
