//! How high the rivers run: low, as usual or high. It follows from the weather of the last hours, so, like the sky,
//! it is the same for everybody and nothing of it is saved.

use crate::{Turned, SPELL_TICKS};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum River {
    Normal = 0,
    /// A long time without rain in the dry season.
    Low = 1,
    /// It has rained much of late.
    High = 2,
}

/// So many of the last spells are looked at for high water, and so many of them must have been wet.
const HIGH_SPELLS: u64 = 4;
const HIGH_WET: usize = 2;
/// So many spells without rain, and the river runs low in the dry season.
const LOW_SPELLS: u64 = 12;

impl Turned {
    /// It changes only when a spell of weather ends. `dry_season` says whether the summer has dried the land.
    pub fn river(&self, tick: u64, dry_season: bool) -> River {
        let now = tick / SPELL_TICKS;
        // The middle of a spell, where it has not begun to turn into the next.
        let wet = |back: u64| self.at(0, (now - back) * SPELL_TICKS + SPELL_TICKS / 2).rain > 0;
        if (1..=HIGH_SPELLS.min(now)).filter(|back| wet(*back)).count() >= HIGH_WET {
            River::High
        } else if dry_season && now >= LOW_SPELLS && !(1..=LOW_SPELLS).any(wet) {
            River::Low
        } else {
            River::Normal
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mostly_as_usual_and_both_ends_come() {
        let turned = Turned::default();
        let mut seen = [0; 3];
        for spell in 0..2000 {
            let level = turned.river(spell * SPELL_TICKS, true);
            // It holds for the whole spell.
            assert_eq!(turned.river((spell + 1) * SPELL_TICKS - 1, true), level);
            seen[level as usize] += 1;
            assert_ne!(turned.river(spell * SPELL_TICKS, false), River::Low);
        }
        let [normal, low, high] = seen;
        assert!(normal > 1400 && low > 40 && high > 40, "{seen:?}");
    }
}
