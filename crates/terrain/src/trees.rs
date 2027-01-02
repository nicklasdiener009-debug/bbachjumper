//! What is left of a tree that fell: the trunk that lies there until it is sawn up, and the stump.

use crate::land::{Land, ThingKind};
use crate::{Kind, Map};
use ff_api::{Box3, Ground, Solids};
use ff_base::{cos, sin, Pos, UNIT};
use std::collections::BTreeSet;

/// How high a stump is, in millimetres of the landscape, for a tree of the usual size. As `FFFelled.cpp` draws it.
const STUMP_MM: i64 = 400;

/// So high over a road a floor lets a small builder through.
const HEADROOM_MM: i32 = 2000;

/// The feet of the trees and rocks that are down just now: x, y and z.
pub type Felled = BTreeSet<(i32, i32, i32)>;

/// A trunk on the ground, from its foot to its end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Trunk {
    pub from: Pos,
    pub to: Pos,
    /// Half as thick as it is.
    pub half: i32,
}

impl Trunk {
    /// Whether its bark is no further than this from a place.
    pub fn within(&self, at: Pos, reach: u64) -> bool {
        let part = |a: Pos, b: Pos| [a.x - b.x, a.y - b.y, a.z - b.z].map(i64::from);
        let (way, to) = (part(self.to, self.from), part(at, self.from));
        let dot = |a: [i64; 3], b: [i64; 3]| (0..3).map(|k| i128::from(a[k]) * i128::from(b[k])).sum::<i128>();
        let long = dot(way, way).max(1);
        let along = dot(way, to).clamp(0, long);
        let [x, y, z] = way.map(|w| (i128::from(w) * along / long) as i32);
        self.from.plus(Pos::new(x, y, z)).within(at, reach + self.half.unsigned_abs() as u64)
    }
}

impl ThingKind {
    /// Whether it is a tree, which leaves a stump and a trunk. Of a rock nothing stays.
    pub fn is_tree(&self) -> bool {
        matches!(self.name.as_str(), "oak" | "pine" | "birch" | "dead_tree")
    }

    /// How large one of this sort is, in hundredths of the usual, by what stops a body there.
    pub fn size_pct(&self, foot: Pos, solid: &Box3, scale: i32) -> u32 {
        let usual = i64::from(self.height_mm) * i64::from(scale);
        let high = i64::from(solid.high.y) - i64::from(foot.y);
        if usual == 0 {
            100 // bushes give as much however large they are
        } else {
            (high * 100).div_euclid(usual) as u32 + u32::from((high * 100).rem_euclid(usual) > 0)
        }
    }

    /// The stump of one that had this box.
    fn stump(&self, foot: Pos, solid: &Box3) -> Box3 {
        let high = (i64::from(solid.high.y) - i64::from(foot.y)) * STUMP_MM / i64::from(self.height_mm.max(1));
        Box3 { low: solid.low, high: Pos::new(solid.high.x, foot.y + high as i32, solid.high.z) }
    }
}

impl Land {
    /// The sort and the box of the tree or rock with its foot here.
    pub fn standing_at(&self, foot: Pos) -> Option<(ThingKind, Box3)> {
        let mut found = None;
        self.standing(&Box3 { low: foot, high: foot }, &mut |kind, at, solid| {
            if at == foot && found.is_none() {
                found = Some((kind.clone(), *solid));
            }
        });
        found
    }

    /// How the trunk of the tree with its foot here lies when it fell to `turn`: 0 north, 64 east.
    pub fn trunk(&self, foot: Pos, turn: u8) -> Option<Trunk> {
        let (_, solid) = self.standing_at(foot).filter(|(kind, _)| kind.is_tree())?;
        let (long, angle) = (i64::from(solid.high.y - foot.y), u16::from(turn) << 8);
        let out = |part: i32| (i64::from(part) * long / i64::from(UNIT)) as i32;
        let to = self.on_ground(foot.x + out(sin(angle)), foot.z + out(cos(angle)));
        Some(Trunk { from: foot, to, half: (solid.high.x - solid.low.x) / 2 })
    }
}

/// The solid things of a map without those that were felled. The map itself never changes, so
/// that worlds can share one.
///
/// Where the land is larger than what is built on it, a tree is a landmark: its stump stays solid, and nothing is
/// built into a trunk, a stump or a rock. At the same size a stump stops nobody, and what is built clears its place.
#[derive(Clone, Copy)]
pub struct Cleared<'a> {
    pub map: &'a Map,
    pub felled: &'a Felled,
}

impl Cleared<'_> {
    fn left_standing(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        let large = self.map.scale() > 1;
        self.map.land().standing(area, &mut |kind, foot, solid| {
            if !self.felled.contains(&(foot.x, foot.y, foot.z)) {
                each(solid);
            } else if large && kind.is_tree() {
                let stump = kind.stump(foot, solid);
                if stump.overlaps(area) {
                    each(&stump);
                }
            }
        });
    }
}

impl Solids for Cleared<'_> {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.left_standing(area, each);
        self.map.stands_from_the_start(area, each);
    }
}

/// The ground that is built on.
impl Ground for Cleared<'_> {
    fn scale(&self) -> i32 {
        self.map.scale()
    }
    fn height(&self, x: i32, z: i32) -> i32 {
        self.map.height(x, z)
    }
    fn inside(&self, x: i32, z: i32) -> bool {
        self.map.inside(x, z)
    }
    fn water(&self, x: i32, z: i32) -> Option<i32> {
        self.map.water(x, z)
    }
    fn soft(&self, at: Pos) -> bool {
        self.map.soft(at)
    }
    fn taken(&self, area: &Box3) -> bool {
        let mut stands = false;
        if self.map.scale() > 1 {
            self.left_standing(area, &mut |_| stands = true);
        }
        stands || self.map.taken(area)
    }
    fn floor(&self, at: Pos) -> i32 {
        self.map.floor(at)
    }
    fn bearing(&self, at: Pos) -> i32 {
        self.map.bearing(at)
    }
    fn spring(&self, at: Pos, reach: [i32; 2]) -> bool {
        self.map.spring(at, reach)
    }
    fn storey(&self, at: Pos) -> u8 {
        self.map.storey(at)
    }
    fn hollow(&self, space: &Box3) -> bool {
        self.map.hollow(space)
    }
    fn shaft(&self, at: Pos) -> Option<Pos> {
        self.map.shaft(at)
    }
}

/// Ground that stays everybody's, whoever works beside it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Public {
    Road,
    /// Rivers, lakes and the sea, with their fords.
    Water,
    /// What stands on the map from the start: villages, bridges, mills and ruins.
    Place,
}

impl Map {
    /// Whose ground this is not: nobody can claim it, close it or hide it. Trees, rocks, bushes, ore to pick by hand and
    /// what lies about belong to nobody either, wherever they are, and need no ground of their own.
    pub fn public(&self, x: i32, z: i32) -> Option<Public> {
        let land = self.land();
        if land.water(x, z).is_some() {
            return Some(Public::Water);
        }
        if land.ground(x, z) == Kind::Road {
            return Some(Public::Road);
        }
        let mut stands = false;
        let column = Box3 { low: Pos::new(x, i32::MIN / 2, z), high: Pos::new(x + 1, i32::MAX / 2, z + 1) };
        self.blocks().solids(&column, &mut |_| stands = true);
        stands.then_some(Public::Place)
    }

    /// Whether floor pieces with this space carry a way instead of roofing a workshop: water runs under them, or a road
    /// with room for somebody to walk there. A bridge stays open to everybody; only what is no bridge can be hidden.
    pub fn bridges(&self, space: &Box3) -> bool {
        let step = (self.scale() as usize).max(1) * 1000;
        let side = |low: i32, high: i32| (low..high).step_by(step).chain([high - 1]);
        side(space.low.x, space.high.x).any(|x| {
            side(space.low.z, space.high.z).any(|z| match self.public(x, z) {
                Some(Public::Water) => true,
                Some(Public::Road) => space.low.y - self.height(x, z) >= HEADROOM_MM,
                _ => false,
            })
        })
    }
}
