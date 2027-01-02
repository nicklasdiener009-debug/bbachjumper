//! How large players are drawn: in a world with a scale a builder is smaller than the land around them, see
//! docs/plan/INTERFACES.md, "Two sizes".

use crate::Client;
use ff_api::PlayerId;
use ff_base::TICKS_PER_SECOND;

/// The size of one player, as everybody sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SizeSeen {
    /// Steps of `Pos` in one millimetre of the body's own: the world's scale when tall, 1 when small.
    pub factor: i32,
    /// The same before the last change.
    pub before: i32,
    /// The tick of the last change, 0 for never.
    pub changed: u64,
}

/// Seconds in which a body grows or shrinks before everybody's eyes.
const CHANGES_S: f64 = 0.45;

impl SizeSeen {
    /// The factor to draw at this tick and part of one: from one size to the other by equal shares, so that growing and
    /// shrinking look alike, slowly at both ends and never beyond.
    pub fn drawn(&self, now: f64) -> f64 {
        let (before, after) = (f64::from(self.before), f64::from(self.factor));
        if self.changed == 0 || before == after {
            return after;
        }
        let part = ((now - self.changed as f64) / TICKS_PER_SECOND as f64 / CHANGES_S).clamp(0.0, 1.0);
        before * (after / before).powf(part * part * (3.0 - 2.0 * part))
    }
}

impl Client {
    /// Steps of `Pos` in one millimetre of the land. 1: whatever is built is as large as the land.
    pub fn scale(&self) -> i32 {
        self.view.land.scale()
    }

    /// `None`: the own player.
    pub fn size_of(&self, player: Option<u32>) -> SizeSeen {
        let tall = self.scale();
        let told = player.map(PlayerId).or(self.view.player).and_then(|id| self.view.sizes.get(&id).copied());
        let one = told.unwrap_or_default();
        let factor = |small| if small { 1 } else { tall };
        SizeSeen { factor: factor(one.small), before: factor(one.before), changed: one.changed }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_shrinks_evenly_and_ends_at_its_size() {
        let shrinks = SizeSeen { factor: 1, before: 12, changed: 100 };
        let at = |tick: f64| shrinks.drawn(tick);
        assert_eq!((at(90.0), at(100.0), at(109.0), at(5000.0)), (12.0, 12.0, 1.0, 1.0));
        assert!((at(104.5) - 12f64.sqrt()).abs() < 1e-9);
        assert!((0..90).all(|n| at(100.0 + f64::from(n + 1) / 10.0) <= at(100.0 + f64::from(n) / 10.0)));
        assert_eq!(SizeSeen { factor: 12, before: 12, changed: 0 }.drawn(3.0), 12.0);
    }
}
