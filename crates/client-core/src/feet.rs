//! The feet under what hangs over uneven land, and what makes a place too steep. The sums are those of the rules, see
//! `crates/building/src/footing.rs`; the server hears nothing of it.

use crate::hands::Planned;
use crate::Client;
use ff_api::{EntityId, Ground};
use ff_base::Pos;
use ff_building::{Foot, Shape, Steep};
use ff_content::TransportKind;
use ff_hands::Ghost;

/// Of a whole area not every piece shows its feet before it stands.
const MOST_PIECES: usize = 40;
/// Where the legs of a line stand once it is built, as in crates/drawing/src/scene.rs: mm to the first, between
/// them, and how low one can still be seen.
const FIRST_LEG: f64 = 1000.0;
const LEGS: f64 = 3000.0;
const LOWEST_LEG: i32 = 400;

/// The legs under a line through `points`.
fn legs(ground: &dyn Ground, points: &[Pos]) -> Vec<Foot> {
    let long: f64 = points.windows(2).map(|p| p[0].distance(p[1]) as f64).sum();
    let mut out = vec![];
    let (mut far, mut behind) = (FIRST_LEG.min(long / 2.0), 0.0);
    for p in points.windows(2) {
        let length = p[0].distance(p[1]) as f64;
        while length > 0.0 && far <= behind + length && far < long && out.len() < MOST_PIECES {
            let share = (far - behind) / length;
            let along = |a: i32, b: i32| (f64::from(a) + (f64::from(b) - f64::from(a)) * share).round() as i32;
            let (x, y, z) = (along(p[0].x, p[1].x), along(p[0].y, p[1].y), along(p[0].z, p[1].z));
            let floor = ground.height(x, z);
            // What is nearly upright stands by itself.
            let (east, up, north) = (p[1].x - p[0].x, p[1].y - p[0].y, p[1].z - p[0].z);
            let steep = f64::from(up).abs() > f64::from(east).hypot(f64::from(north));
            if !steep && y - floor > LOWEST_LEG {
                out.push(Foot { at: Pos::new(x, floor, z), high_mm: y - floor });
            }
            far += LEGS;
        }
        behind += length;
    }
    out
}

impl Client {
    /// The feet under something that stands.
    pub fn feet_of(&self, entity: EntityId) -> Vec<Foot> {
        let (view, at) = (&self.view, self.view.building.get(entity));
        let Some(Shape::Block { kind, pos, turn }) = at.map(|b| &b.shape) else { return vec![] };
        view.building.feet(&view.content, &*view.land, kind, *pos, *turn)
    }

    /// The feet under what a click would build, and the worst place of the land when that is what is wrong.
    pub(crate) fn footing(&self, plan: &Planned) -> (Vec<Foot>, Option<Steep>) {
        let view = &self.view;
        if let Ghost::Line { kind, points, .. } = &plan.ghost {
            let kind = view.content.transport(*kind).map(|t| t.kind);
            // A lift is a tower with a foot of its own.
            let stands = matches!(kind, Some(TransportKind::Belt | TransportKind::Pipe | TransportKind::Shaft));
            return (if stands { legs(&*view.land, points) } else { vec![] }, None);
        }
        let pieces: Vec<_> = match &plan.ghost {
            Ghost::Block { kind, places, turn, .. } => places.iter().map(|pos| (kind, *pos, *turn)).collect(),
            Ghost::Section { section, .. } => section.parts.iter().map(|p| (&p.kind, p.pos, p.turn)).collect(),
            _ => vec![],
        };
        let pieces = pieces.into_iter().take(MOST_PIECES);
        if plan.allowed == Err(ff_api::Refusal::TooSteep {}) {
            let worst =
                pieces.filter_map(|(kind, pos, turn)| view.building.steep(&view.content, &*view.land, kind, pos, turn));
            return (vec![], worst.max_by_key(|s| (s.rises_mm - s.most_mm).abs()));
        }
        let feet = pieces.flat_map(|(kind, pos, turn)| view.building.feet(&view.content, &*view.land, kind, pos, turn));
        (feet.collect(), None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat at 0, with a hill of 2 m east of 5 m.
    struct Hill;

    impl Ground for Hill {
        fn height(&self, x: i32, _: i32) -> i32 {
            if x > 5000 {
                2000
            } else {
                0
            }
        }
        fn inside(&self, _: i32, _: i32) -> bool {
            true
        }
    }

    #[test]
    fn legs_stand_every_three_metres_where_there_is_room() {
        let line = [Pos::new(0, 1000, 0), Pos::new(9000, 1000, 0), Pos::new(9000, 9000, 0)];
        let at: Vec<_> = legs(&Hill, &line).iter().map(|f| (f.at.x, f.at.y, f.high_mm)).collect();
        // At 7 m the hill is above the belt, and the rise has no legs.
        assert_eq!(at, [(1000, 0, 1000), (4000, 0, 1000)]);
    }
}
