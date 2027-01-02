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

    /// The skins for what flies or crawls from this place: all but those it starts under.
    pub fn from(&self, at: Pos) -> Outside<'_> {
        Outside { skins: self, at }
    }

    /// Whether feet at this place are under the skin of this loom.
    pub fn beneath_of(&self, loom: EntityId, at: Pos) -> bool {
        self.0.get(&loom).and_then(|skin| skin.surface(at.x, at.z)).is_some_and(|height| at.y < height)
    }

    /// How high the skin is at a place, where there is one.
    pub fn surface(&self, x: i32, z: i32) -> Option<i32> {
        self.over(x, z).map(|(_, height)| height)
    }

    /// The highest skin over a place, and its loom.
    pub fn over(&self, x: i32, z: i32) -> Option<(EntityId, i32)> {
        let heights = self.0.iter().filter_map(|(loom, skin)| skin.surface(x, z).map(|height| (*loom, height)));
        heights.max_by_key(|(loom, height)| (*height, *loom))
    }

    /// Whether feet at this place are under a skin.
    pub fn beneath(&self, at: Pos) -> bool {
        self.surface(at.x, at.z).is_some_and(|height| at.y < height)
    }
}

impl Skin {
    fn surface(&self, x: i32, z: i32) -> Option<i32> {
        let at = (x.div_euclid(SQUARE_MM), z.div_euclid(SQUARE_MM));
        let near = (self.low.0..=self.high.0).contains(&at.0) && (self.low.1..=self.high.1).contains(&at.1);
        let corner = |at| self.corners.get(&at).copied().unwrap_or_default();
        (near && self.blocks.contains_key(&at)).then(|| crate::cover::between(at, x, z, corner))
    }

    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        let span = |low: i32, high: i32| (low.div_euclid(SQUARE_MM), (high - 1).max(low).div_euclid(SQUARE_MM));
        let (x, z) = (span(area.low.x, area.high.x), span(area.low.z, area.high.z));
        let (from, to) = (z.0.max(self.low.1), z.1.min(self.high.1));
        if from > to {
            return;
        }
        for i in x.0.max(self.low.0)..=x.1.min(self.high.0) {
            for (&(i, k), &(land, top)) in self.blocks.range((i, from)..=(i, to)) {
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

/// Feet no higher than this over the land go under the edge of a skin, if they may: as high as a jump.
const UNDER_MM: i32 = 1300;
/// The edge of a skin is this near.
const EDGE_MM: i32 = 500;
/// A raider gets in this near to the passage.
const PASSAGE_MM: i32 = 2000;

/// How somebody walks where there are skins. The server and the client that predicts it use the same.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Walks {
    Under,
    On,
    /// Into it, as into a wall.
    Against,
}

impl Walks {
    /// The ground and the solids for somebody who walks like this.
    pub fn ground<'a>(
        self,
        (land, above): (&'a dyn Ground, &'a Above<'a>),
        (free, skins): (&'a dyn Solids, &'a dyn Solids),
    ) -> (&'a dyn Ground, &'a dyn Solids) {
        match self {
            Walks::Under => (land, free),
            Walks::On => (above, free),
            Walks::Against => (land, skins),
        }
    }
}

/// Whether a raider near this place gets in by the passage.
pub fn by_passage(pos: Pos, passage: Square) -> bool {
    let low = (passage.0 * SQUARE_MM, passage.1 * SQUARE_MM);
    let near = |at: i32, low: i32| (low - PASSAGE_MM..=low + SQUARE_MM + PASSAGE_MM).contains(&at);
    near(pos.x, low.0) && near(pos.z, low.1)
}

impl Skins {
    /// How feet at this place walk. `small`: built to the small size. `may`: may get under the skin of a loom.
    /// `floor`: how high the land is under the feet.
    pub fn walks(&self, pos: Pos, floor: i32, small: bool, may: impl Fn(EntityId) -> bool) -> Walks {
        if self.is_empty() {
            return Walks::Under;
        }
        if !small {
            return Walks::Against;
        }
        if self.beneath(pos) {
            return Walks::Under;
        }
        let edge = [-EDGE_MM, 0, EDGE_MM].into_iter().flat_map(|x| [-EDGE_MM, 0, EDGE_MM].map(|z| (x, z)));
        let mut near = edge.filter_map(|(x, z)| self.over(pos.x + x, pos.z + z)).map(|(loom, _)| loom);
        match pos.y <= floor.saturating_add(UNDER_MM) && near.all(may) {
            true => Walks::Under,
            false => Walks::On,
        }
    }
}

/// As blocks, one for each square. That is how the tall meet it, and everything that lives on the land.
impl Solids for Skins {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.0.values().for_each(|skin| skin.solids(area, each));
    }
}

/// The skins but those that a place lies under. That is how arrows and spells meet them.
pub struct Outside<'a> {
    skins: &'a Skins,
    at: Pos,
}

impl Solids for Outside<'_> {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        let others = self.skins.0.keys().filter(|loom| !self.skins.beneath_of(**loom, self.at));
        others.filter_map(|loom| self.skins.0.get(loom)).for_each(|skin| skin.solids(area, each));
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
