//! Logs that float down a river. The server tells each load once, with its two ends and when it arrives; the way
//! of the water between them is worked out here on the same land, so nothing is sent while they float.

use ff_base::{Pos, STEPS_PER_SECOND};
use ff_content::ItemId;
use ff_protocol::DriftSeen;
use ff_terrain::Map;
use std::sync::Arc;

/// So many pieces of one load are to be seen at most.
const MOST_PIECES: u32 = 8;
/// So many new ways are worked out for one message. A player lets go of all logs at one slide.
const MOST_SEARCHES: u32 = 16;
/// Metres from one piece to the next behind it.
const APART: f64 = 1.7;
/// The way is evened out over so many points on either side, because it goes from point to point of a grid.
const EVENED: usize = 3;
/// How deep they lie in the water, and how far they rock, in metres.
const DEEP: f64 = 0.12;
const ROCKS: f64 = 0.05;

pub struct Drift {
    seen: DriftSeen,
    /// The way of the water, in metres, a point for every step of the grid.
    way: Arc<[[f64; 3]]>,
    /// How far these points are apart, and steps of a place in a millimetre of the land.
    grid: f64,
    scale: f64,
}

impl Drift {
    /// All that is told now. `before`: what was known until now, so that each way is worked out once.
    pub fn all(told: Vec<DriftSeen>, before: &[Self], land: &Map) -> Vec<Self> {
        let mut now: Vec<Self> = Vec::with_capacity(told.len());
        let mut searches = 0;
        for seen in told {
            let ends = |s: &DriftSeen| (land.river_point(s.from), land.river_point(s.to));
            let known = now.iter().chain(before).find(|d| ends(&d.seen) == ends(&seen)).map(|d| Arc::clone(&d.way));
            let way = known.unwrap_or_else(|| {
                searches += 1;
                if searches > MOST_SEARCHES {
                    [].into()
                } else {
                    way(seen.from, seen.to, land)
                }
            });
            now.push(Self { seen, way, grid: land.river_grid().into(), scale: land.scale().into() });
        }
        now
    }

    /// Where each piece floats in this step, which may lie between two.
    pub fn pieces(&self, step: f64, mm_per_second: f64) -> impl Iterator<Item = ([f32; 3], ItemId)> + '_ {
        let seconds = (self.seen.there as f64 - step) / STEPS_PER_SECOND as f64;
        let left = seconds.max(0.0) * mm_per_second / 1000.0;
        let now = step / STEPS_PER_SECOND as f64;
        (0..self.seen.amount.min(MOST_PIECES)).filter_map(move |n| {
            // Several sorts let go at once don't float inside each other.
            let n = f64::from(n) + f64::from(self.seen.item.0 % 5) / 5.0;
            let at = self.before_the_end((left + n * APART) * self.scale)?;
            // Side by side and turning over a little, each in its own time.
            let aside = |k: f64| 0.8 * self.scale * (n * k + now * 0.23).sin();
            let y = at[1] + self.scale * (ROCKS * (now * 1.7 + n * 2.1).sin() - DEEP);
            Some(([(at[0] + aside(2.4)) as f32, y as f32, (at[2] + aside(3.7)) as f32], self.seen.item))
        })
    }

    /// The point so many metres before the end of the way.
    fn before_the_end(&self, metres: f64) -> Option<[f64; 3]> {
        let last = self.way.len().checked_sub(1)?;
        let along = (last as f64 - metres * 1000.0 / self.grid).max(0.0);
        let (from, part) = (along as usize, along.fract());
        let (a, b) = (self.way.get(from)?, self.way.get(from + 1).or(self.way.last())?);
        Some(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * part))
    }
}

fn way(from: Pos, to: Pos, land: &Map) -> Arc<[[f64; 3]]> {
    let points = land.down_river(from, |p| land.river_points(to).any(|q| q == p)).unwrap_or_default();
    let metres = |mm: i32| f64::from(mm) / 1000.0;
    let level = |p: &(i32, i32)| land.river_level(*p).map_or(metres(to.y), metres);
    let even = |i: usize| {
        let reach = EVENED.min(i).min(points.len() - 1 - i);
        let near = points.get(i - reach..=i + reach).unwrap_or_default();
        let middle = |of: fn(&(i32, i32)) -> i32| {
            near.iter().map(|p| f64::from(of(p))).sum::<f64>() / near.len() as f64 * metres(land.river_grid())
        };
        let p = points.get(i)?;
        let (x, z) = (middle(|p| p.0), middle(|p| p.1));
        // In a tight bend the evened way would cut across the bank.
        let wet = land.land().water((x * 1000.0) as i32, (z * 1000.0) as i32).is_some();
        let [x, z] = if wet { [x, z] } else { [p.0, p.1].map(|k| f64::from(k) * metres(land.river_grid())) };
        Some([x, level(p), z])
    };
    (0..points.len()).filter_map(even).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_load_floats_along_its_way_and_waits_at_the_end() {
        let seen =
            DriftSeen { from: Pos::new(0, 0, 0), to: Pos::new(0, 0, 0), item: ItemId(5), amount: 30, there: 600 };
        let way = [[0.0, 5.0, 0.0], [4.0, 4.0, 0.0], [8.0, 3.0, 0.0]].into();
        let d = Drift { seen, way, grid: 4000.0, scale: 1.0 };
        let first = |step| d.pieces(step, 1000.0).next().unwrap().0;
        assert_eq!(d.pieces(0.0, 1000.0).count(), MOST_PIECES as usize);
        // Four seconds before the end at a metre a second, then there, and still there later.
        assert!((first(600.0 - 240.0)[0] - 4.0).abs() < 0.9 && (first(360.0)[1] - 3.88).abs() < 0.06);
        assert!((first(600.0)[1] - 2.88).abs() < 0.06 && (first(6000.0)[1] - 2.88).abs() < 0.06);
        // No way is known on this land: nothing to be seen, and no harm.
        assert_eq!(Drift { way: [].into(), ..d }.pieces(0.0, 1.0).count(), 0);
    }
}
