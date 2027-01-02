//! The skins that are closed, as something to walk on and to run into. Worked out from the covers; server and client
//! keep the same.

use crate::cover::{Cover, Woven};
use crate::workshop::{Square, SQUARE_MM};
use ff_api::{Box3, EntityId, Ground, Solids};
use ff_base::Pos;
use std::collections::BTreeMap;

#[derive(Clone)]
struct Skin {
    corners: BTreeMap<Square, i32>,
    /// From the land to where somebody stands on it.
    blocks: BTreeMap<Square, (i32, i32)>,
    low: Square,
    high: Square,
}

#[derive(Clone, Default)]
pub struct Skins(BTreeMap<EntityId, Skin>);

impl Skins {
    /// Lays the skin of this loom, or lays it anew.
    pub fn lay(&mut self, loom: EntityId, cover: &Cover, ground: &dyn Ground) {
        let mut skin = Skin {
            corners: BTreeMap::new(),
            blocks: BTreeMap::new(),
            low: (i32::MAX, i32::MAX),
            high: (i32::MIN, i32::MIN),
        };
        for (&(i, k), woven) in &cover.squares {
            let four = [(i, k), (i + 1, k), (i, k + 1), (i + 1, k + 1)];
            let heights = four.map(|at| *skin.corners.entry(at).or_insert_with(|| cover.corner(ground, at)));
            let land = four.map(|(i, k)| ground.height(i * SQUARE_MM, k * SQUARE_MM));
            let land = land.into_iter().fold(i32::MAX, i32::min);
            let top = match woven {
                Woven::Skin { top } => *top,
                Woven::Fringe {} => (heights.iter().map(|h| i64::from(*h)).sum::<i64>() / 4) as i32,
            };
            skin.blocks.insert((i, k), (land, top));
            (skin.low.0, skin.low.1) = (skin.low.0.min(i), skin.low.1.min(k));
            (skin.high.0, skin.high.1) = (skin.high.0.max(i), skin.high.1.max(k));
        }
        self.0.insert(loom, skin);
    }

    pub fn lift(&mut self, loom: EntityId) {
        self.0.remove(&loom);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The skins for what flies or crawls from this place: none if it starts under one.
    pub fn from(&self, at: Pos) -> &Self {
        static NONE: Skins = Skins(BTreeMap::new());
        if self.beneath(at) {
            &NONE
        } else {
            self
        }
    }

    /// How high the skin is at a place, where there is one.
    pub fn surface(&self, x: i32, z: i32) -> Option<i32> {
        self.over(x, z).map(|(_, height)| height)
    }

    /// The highest skin over a place, and its loom.
    pub fn over(&self, x: i32, z: i32) -> Option<(EntityId, i32)> {
        let at = (x.div_euclid(SQUARE_MM), z.div_euclid(SQUARE_MM));
        let inside = |(_, s): &(&EntityId, &Skin)| {
            (s.low.0..=s.high.0).contains(&at.0) && (s.low.1..=s.high.1).contains(&at.1) && s.blocks.contains_key(&at)
        };
        let corner = |s: &Skin, at| s.corners.get(&at).copied().unwrap_or_default();
        let heights = self.0.iter().filter(inside);
        heights.map(|(e, s)| (*e, crate::cover::between(at, x, z, |at| corner(s, at)))).max_by_key(|(e, h)| (*h, *e))
    }

    /// Whether feet at this place are under a skin.
    pub fn beneath(&self, at: Pos) -> bool {
        self.surface(at.x, at.z).is_some_and(|height| at.y < height)
    }
}

/// As blocks, one for each square. That is how the tall meet it, and arrows, and everything that lives on the land.
impl Solids for Skins {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        let span = |low: i32, high: i32| (low.div_euclid(SQUARE_MM), (high - 1).max(low).div_euclid(SQUARE_MM));
        for skin in self.0.values() {
            let (x, z) = (span(area.low.x, area.high.x), span(area.low.z, area.high.z));
            for i in x.0.max(skin.low.0)..=x.1.min(skin.high.0) {
                let (from, to) = (z.0.max(skin.low.1), z.1.min(skin.high.1));
                if from > to {
                    break;
                }
                for (&(i, k), &(land, top)) in skin.blocks.range((i, from)..=(i, to)) {
                    let block = Box3 {
                        low: Pos::new(i * SQUARE_MM, land, k * SQUARE_MM),
                        high: Pos::new((i + 1) * SQUARE_MM, top, (k + 1) * SQUARE_MM),
                    };
                    if block.overlaps(area) {
                        each(&block);
                    }
                }
            }
        }
    }
}

/// The land with the skins as its surface: for somebody small who is not under one and may not get under it.
pub struct Above<'a> {
    pub land: &'a dyn Ground,
    pub skins: &'a Skins,
}

impl Ground for Above<'_> {
    fn scale(&self) -> i32 {
        self.land.scale()
    }
    fn height(&self, x: i32, z: i32) -> i32 {
        let land = self.land.height(x, z);
        self.skins.surface(x, z).map_or(land, |skin| skin.max(land))
    }
    fn inside(&self, x: i32, z: i32) -> bool {
        self.land.inside(x, z)
    }
    fn water(&self, x: i32, z: i32) -> Option<i32> {
        self.land.water(x, z)
    }
    fn soft(&self, at: Pos) -> bool {
        self.skins.surface(at.x, at.z).is_none() && self.land.soft(at)
    }
    fn taken(&self, area: &Box3) -> bool {
        self.land.taken(area)
    }
    fn floor(&self, at: Pos) -> i32 {
        match self.land.storey(at) {
            0 => self.height(at.x, at.z),
            _ => self.land.floor(at),
        }
    }
    fn storey(&self, at: Pos) -> u8 {
        self.land.storey(at)
    }
    fn hollow(&self, space: &Box3) -> bool {
        self.land.hollow(space)
    }
    fn shaft(&self, at: Pos) -> Option<Pos> {
        self.land.shaft(at)
    }
}
