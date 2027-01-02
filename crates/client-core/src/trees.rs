//! Trees, rocks and bushes under the look and under the outline of what is to be built.

use crate::hands::{unit, Planned};
use crate::view::{View, HAND_REACH_MM};
use crate::Client;
use ff_api::{Box3, LEANS_MM};
use ff_base::Pos;
use ff_hands::{Ghost, Look, REACH};
use ff_terrain::{ThingKind, Trunk};

/// Of a whole area not every piece looks for trees before it stands.
const MOST_PIECES: usize = 40;
/// A trunk is meant when the look passes this close to its bark, and its stump up to this high, in mm of the land.
const BESIDE_TRUNK: f64 = 300.0;
const OVER_STUMP: i32 = 2000;
/// No tree of the usual size is taller, in mm of the land, and none is larger than 255 of 100.
const TALLEST: i64 = 9000 * 255 / 100;

/// What a click would do to a tree or rock that stands there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Leans {
    /// It stands in the way. Where it is as large as what is built, it goes and gives nothing.
    Through(Pos),
    /// The piece leans on it, and anybody may take it. Its stump stays as dead support.
    Beside(Pos),
}

/// Half the width and the height in mm in which a bush is aimed at; drawn by `world/unreal/undergrowth.py`.
fn bush_size(name: &str) -> (i32, i32) {
    match name {
        "hazel" => (800, 2100),
        "bramble" => (800, 700),
        _ => (600, 1300),
    }
}

/// Where the look meets a box before `end`.
fn meets(eye: [f64; 3], way: [f64; 3], end: f64, solid: &Box3) -> Option<f64> {
    let (low, high) = ([solid.low.x, solid.low.y, solid.low.z], [solid.high.x, solid.high.y, solid.high.z]);
    let (mut near, mut leave) = (0.0_f64, end);
    for axis in 0..3 {
        let [a, b] = [low[axis], high[axis]].map(|side| (f64::from(side) - eye[axis]) / way[axis]);
        // A look along a side divides by nothing: min and max pass over what is no number.
        near = near.max(a.min(b));
        leave = leave.min(a.max(b));
    }
    (near <= leave).then_some(near)
}

/// Where the look comes closest to a trunk before `end`, if that is at its bark or `beside` it.
fn meets_trunk(eye: [f64; 3], way: [f64; 3], end: f64, trunk: &Trunk, beside: f64) -> Option<f64> {
    let place = |p: Pos| [p.x, p.y, p.z].map(f64::from);
    let less = |a: [f64; 3], b: [f64; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (from, along) = (place(trunk.from), less(place(trunk.to), place(trunk.from)));
    let (long, across, to) = (dot(along, along).max(1.0), dot(way, along), less(from, eye));
    let apart = long - across * across;
    // Side by side every place is as close, so the foot will do.
    let part = if apart < 1.0 { 0.0 } else { (across * dot(to, way) - dot(to, along)) / apart };
    let on = |part: f64| [0, 1, 2].map(|k| from[k] + along[k] * part);
    let far = dot(less(on(part.clamp(0.0, 1.0)), eye), way).clamp(0.0, end);
    // Once more from the look to the trunk, for when either of them ends there.
    let seen = [0, 1, 2].map(|k| eye[k] + way[k] * far);
    let off = less(seen, on((dot(less(seen, from), along) / long).clamp(0.0, 1.0)));
    (dot(off, off).sqrt() <= f64::from(trunk.half) + beside).then_some(far)
}

/// The foot of the tree, rock, trunk or bush within reach that the look meets first, before the land behind it.
pub(crate) fn tree_at(view: &View, eye: [f64; 3], direction: [f64; 3], look: &Look) -> Option<Pos> {
    let (feet, land, scale) = (view.walker.pos, view.land.land(), view.land.land().scale());
    // A little more than arm's reach, so that one a step too far is still told as a tree.
    let far = (HAND_REACH_MM as i32 + 2000) * view.walker.factor(&view.land);
    let area = Box3 { low: feet.plus(Pos::new(-far, -far, -far)), high: feet.plus(Pos::new(far, far, far)) };
    let end = look.hit.map_or(REACH, |h| h.distance);
    let way = unit(direction);
    let mut first: Option<(f64, Pos)> = None;
    let mut keep = |met: Option<f64>, foot: Pos| {
        if let Some(near) = met.filter(|near| first.is_none_or(|f| *near < f.0)) {
            first = Some((near, foot));
        }
    };
    let gives = |kind: &ThingKind| view.content.felled(&kind.name).is_some();
    let down = |foot: Pos| view.felled.contains(&(foot.x, foot.y, foot.z));
    land.standing(&area, &mut |kind, foot, solid| {
        if gives(kind) && !down(foot) {
            keep(meets(eye, way, end, solid), foot);
        }
    });
    let near = i64::from(far) + TALLEST * i64::from(scale);
    for foot in view.trunks.iter().map(|&(x, y, z)| Pos::new(x, y, z)).filter(|foot| foot.within(feet, near as u64)) {
        let turn = view.fallen.get(&(foot.x, foot.y, foot.z)).copied().unwrap_or(0);
        if let Some(trunk) = land.trunk(foot, turn) {
            // Its stump counts as well, as high as the look was while it still stood: whoever holds on goes on.
            let (half, high) = (trunk.half, OVER_STUMP * scale);
            let stump =
                Box3 { low: foot.plus(Pos::new(-half, -half, -half)), high: foot.plus(Pos::new(half, high, half)) };
            let trunk = meets_trunk(eye, way, end, &trunk, BESIDE_TRUNK * f64::from(scale));
            keep(meets(eye, way, end, &stump).or(trunk), foot);
        }
    }
    if let Some((_, foot)) = first {
        return Some(foot);
    }
    // A bush stops nobody and so has no box: it is aimed at where most of its leaves are. Its boughs hang over what
    // stands beside it, so a tree or rock that the look meets comes first.
    let mut first: Option<(f64, Pos)> = None;
    land.growing(&area, &mut |kind, foot| {
        let (half, high) = bush_size(&kind.name);
        let (half, high) = (half * scale, high * scale);
        let leaves = Box3 { low: foot.plus(Pos::new(-half, 0, -half)), high: foot.plus(Pos::new(half, high, half)) };
        let met = meets(eye, way, end, &leaves).filter(|_| gives(kind) && !down(foot));
        if let Some(near) = met.filter(|near| first.is_none_or(|f| *near < f.0)) {
            first = Some((near, foot));
        }
    });
    first.map(|f| f.1)
}

impl View {
    /// Whether the hands reach the tree, rock or bush with its foot here, or its trunk. As the server has it.
    pub(crate) fn reaches_tree(&self, at: Pos) -> bool {
        let (from, land) = (self.walker.pos, self.land.land());
        let reach = HAND_REACH_MM * self.walker.factor(&self.land).unsigned_abs() as u64;
        let key = (at.x, at.y, at.z);
        let turn = self.fallen.get(&key).filter(|_| self.trunks.contains(&key));
        from.within(at, reach)
            || land.standing_at(at).is_some_and(|(_, solid)| solid.distance(from) <= reach)
            || turn.and_then(|t| land.trunk(at, *t)).is_some_and(|trunk| trunk.within(from, reach))
    }
}

impl Client {
    /// Whether the trunk of what is down here still lies there.
    pub fn trunk_lies(&self, foot: (i32, i32, i32)) -> bool {
        self.view.trunks.contains(&foot)
    }

    /// The tree or rock that what a click would build goes through or leans on.
    pub fn leaning(&self, plan: &Planned) -> Option<Leans> {
        let view = &self.view;
        let space = |kind, pos, turn| view.size(kind).ok().map(|size| Box3::standing(pos, size, turn));
        let spaces: Vec<Box3> = match &plan.ghost {
            Ghost::Block { kind, places, turn, .. } => {
                places.iter().take(MOST_PIECES).filter_map(|pos| space(kind, *pos, *turn)).collect()
            }
            Ghost::Section { section, .. } => {
                section.parts.iter().take(MOST_PIECES).filter_map(|p| space(&p.kind, p.pos, p.turn)).collect()
            }
            _ => vec![],
        };
        let by = Pos::new(LEANS_MM, LEANS_MM, LEANS_MM);
        let away = Pos::new(-LEANS_MM, -LEANS_MM, -LEANS_MM);
        let wide = |b: &Box3| Box3 { low: b.low.plus(away), high: b.high.plus(by) };
        let all = spaces.iter().map(wide).reduce(|a, b| Box3 {
            low: Pos::new(a.low.x.min(b.low.x), a.low.y.min(b.low.y), a.low.z.min(b.low.z)),
            high: Pos::new(a.high.x.max(b.high.x), a.high.y.max(b.high.y), a.high.z.max(b.high.z)),
        })?;
        let mut found = None;
        view.land.land().standing(&all, &mut |kind, foot, solid| {
            let gone = view.felled.contains(&(foot.x, foot.y, foot.z));
            if gone || matches!(found, Some(Leans::Through(_))) || view.content.felled(&kind.name).is_none() {
                return;
            }
            if spaces.iter().any(|b| b.overlaps(solid)) {
                found = Some(Leans::Through(foot));
            } else if found.is_none() && spaces.iter().any(|b| wide(b).overlaps(solid)) {
                found = Some(Leans::Beside(foot));
            }
        });
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trunk_is_met_along_its_whole_length_and_no_further() {
        let trunk = Trunk { from: Pos::new(0, 0, 0), to: Pos::new(6000, 0, 0), half: 350 };
        let look = |eye: [f64; 3], at: [f64; 3]| {
            let to = [at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]];
            let long = to.iter().map(|d| d * d).sum::<f64>().sqrt();
            meets_trunk(eye, unit(to), long, &trunk, 300.0).is_some()
        };
        let eye = [3000.0, 1700.0, -3000.0];
        assert!([0.0, 3000.0, 6000.0, 6500.0].iter().all(|x| look(eye, [*x, 0.0, 0.0])));
        assert!(!look(eye, [7200.0, 0.0, 0.0]) && !look(eye, [3000.0, 0.0, -1500.0]));
        assert!(look([-3000.0, 300.0, 0.0], [9000.0, 300.0, 0.0]), "along it");
    }
}
