//! The Repeating Crossbow, weapon 10: while its spring is wound a bolt needs no draw, and run down it is a poor club.
//! Whether it is wound the world says with `Tuned::loaded`; each bolt takes a turn there.

use crate::fighter::Fighter;
use crate::numbers::{Ready, Rules, GALE};
use ff_content::Content;

/// The place of the crossbow in `WEAPONS`.
pub const CROSSBOW: u8 = 10;
/// Longer than anybody holds anything.
const LONG: i64 = 1_000_000;

/// What a crossbow shoots like. Content from before it has none of these.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Crossbow {
    pub aim_steps: i64,
    pub reload_steps: i64,
    /// Breath of a bolt.
    pub cost: i64,
    /// Speed and harm of a bolt, in percent of those of an arrow.
    pub speed_pct: i64,
    pub harm_pct: i64,
}

impl Crossbow {
    pub(crate) fn read(content: &Content) -> Self {
        let n = |id: &str, else_: i64| content.balance.get(&format!("fight_crossbow_{id}")).copied().unwrap_or(else_);
        Self {
            aim_steps: n("aim_steps", 6).max(1),
            reload_steps: n("reload_steps", 30).max(1),
            cost: n("cost", 4).max(0),
            speed_pct: n("speed_pct", 85),
            harm_pct: n("harm_pct", 70),
        }
    }
}

impl Rules {
    pub(crate) fn crossbow_ready(&self, f: &Fighter) -> Option<Ready> {
        let c = &self.crossbow;
        (f.gear.weapon == CROSSBOW && f.gear.tuned.loaded()).then_some(Ready {
            make: c.aim_steps,
            quick: c.aim_steps,
            long: LONG,
            reload: c.reload_steps,
            quick_reload: c.reload_steps,
            cost: c.cost,
            tire: 0,
        })
    }
}

/// Whether this weapon calls spells.
pub fn is_stave(weapon: u8) -> bool {
    (GALE..CROSSBOW).contains(&weapon)
}
