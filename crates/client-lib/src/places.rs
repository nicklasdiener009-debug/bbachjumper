//! From the places of the simulation to those of a picture, and back. In a world with a scale there are two pictures in
//! one: what was built, in the metres of a small builder, and the land's own things in metres of the land.

use ff_base::Pos;
use ff_drawing::{Vec3, SQUARE};

/// Nothing near the eye may be further from nought than this, or places in 32 bits become too coarse: here they are
/// exact to half a millimetre.
const EXACT_MM: f64 = 8_000_000.0;
const SQUARE_MM: i32 = SQUARE as i32 * 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Places {
    /// Steps of `Pos` in a millimetre of this picture.
    pub unit: i32,
    /// Where its nought is, in squares of `ff_drawing` east and north.
    pub origin: [i32; 2],
}

impl Places {
    /// In one of these a step is a millimetre, and nought is that of the world.
    pub const PLAIN: Self = Self { unit: 1, origin: [0, 0] };

    /// For the land's own things.
    pub fn of_land(scale: i32) -> Self {
        Self { unit: scale, ..Self::PLAIN }
    }

    /// For what was built, seen by somebody at `feet`. Stays as it is for as long as it is exact there.
    pub fn of_built(self, scale: i32, feet: [f64; 3]) -> Self {
        if scale == 1 {
            return Self::PLAIN;
        }
        let over = [feet[0], feet[2]];
        let from = self.origin.map(|n| f64::from(n * SQUARE_MM));
        if (over[0] - from[0]).abs().max((over[1] - from[1]).abs()) < EXACT_MM {
            return self;
        }
        Self { unit: 1, origin: over.map(|mm| (mm / f64::from(SQUARE_MM)).round() as i32) }
    }

    fn nought(&self) -> [i32; 3] {
        [self.origin[0] * SQUARE_MM, 0, self.origin[1] * SQUARE_MM]
    }

    pub fn of(&self, p: &Pos) -> Vec3 {
        self.point([p.x, p.y, p.z].map(f64::from))
    }

    /// A place between two steps.
    pub fn point(&self, mm: [f64; 3]) -> Vec3 {
        let nought = self.nought();
        let [x, y, z] = [0, 1, 2].map(|i| ((mm[i] - f64::from(nought[i])) / 1000.0 / f64::from(self.unit)) as f32);
        Vec3::new(x, y, z)
    }

    /// A length or a height.
    pub fn metres(&self, mm: i32) -> f32 {
        mm as f32 / 1000.0 / self.unit as f32
    }

    /// Back to steps: east, up, north.
    pub fn steps(&self, at: Vec3) -> [i32; 3] {
        let [x, y, z] = [at.x, at.y, at.z].map(|m| (m * 1000.0) as i32 * self.unit);
        let [east, _, north] = self.nought();
        [x + east, y, z + north]
    }

    /// The same, between two steps.
    pub fn exact(&self, at: Vec3) -> [f64; 3] {
        let nought = self.nought();
        let at = [at.x, at.y, at.z];
        [0, 1, 2].map(|i| f64::from(at[i]) * 1000.0 * f64::from(self.unit) + f64::from(nought[i]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_a_scale_nothing_is_different() {
        let places = Places::PLAIN.of_built(1, [8_000_000.0, 0.0, 7_999_999.0]);
        assert_eq!((places, Places::of_land(1)), (Places::PLAIN, Places::PLAIN));
        assert_eq!(places.of(&Pos::new(1_234_567, 890, 7_654_321)), Vec3::new(1234.567, 0.89, 7654.321));
    }

    #[test]
    fn a_belt_at_the_far_end_of_a_large_world_is_exact_to_half_a_millimetre() {
        let feet = [98_000_123.0, 4000.0, 97_000_456.0];
        let places = Places::PLAIN.of_built(12, feet);
        for far in [0, 1, 777, 80_000] {
            let pos = Pos::new(98_000_123 + far, 4000, 97_000_456 - far);
            let back = places.exact(places.of(&pos));
            let want = [pos.x, pos.y, pos.z].map(f64::from);
            assert!(back.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.5), "{back:?} {want:?}");
        }
        // It doesn't begin anew with every step, only after a long way.
        assert_eq!(places.of_built(12, [feet[0] - 7_000_000.0, 0.0, feet[2]]), places);
        assert_ne!(places.of_built(12, [feet[0] - 9_000_000.0, 0.0, feet[2]]), places);
    }

    #[test]
    fn the_land_is_told_in_its_own_metres() {
        let land = Places::of_land(12);
        assert_eq!(land.of(&Pos::new(120_000, 24_000, 12_000)), Vec3::new(10.0, 2.0, 1.0));
        assert_eq!(land.steps(Vec3::new(10.0, 2.0, 1.0)), [120_000, 24_000, 12_000]);
        assert_eq!(land.metres(24_000), 2.0);
    }
}
