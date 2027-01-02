//! The skin that a Hedgeweaver weaves over a workshop: which squares it covers and how high it lies there, in which
//! order it grows, and where one gets out. Only the reckoning; nothing here changes the world.
//!
//! The skin is a field of heights over squares of `SQUARE_MM`. What moves on it and what draws it take the heights
//! of the corners (`Cover::corner`), with two flat triangles in each square. The same rule draws it in
//! `unreal/Source/FFLook/Public/FFSkinShape.h`: change both or none.

use crate::workshop::{column, squares_of, wider, Square, SQUARE_MM};
use crate::{floor, line, Building, Shape};
use ff_api::{Box3, BuildKind, EntityId, Ground, Solids};
use ff_base::{wire_enum, wire_struct, Pos};
use ff_content::{Content, Source};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};

/// The skin lies this far over what is under it, and this far over where people walk (starting values).
const OVER_THINGS_MM: i32 = 300;
const OVER_FLOOR_MM: i32 = 2500;
/// Two squares side by side differ by no more than this.
const STEEPEST_MM: i32 = 1500;
/// Most squares of a skin, its fringe too.
pub const MOST_SQUARES: usize = 10_000;
/// A gap in the workshop, closed on all sides, is covered too if it has no more squares than this.
const MOST_GAP: usize = 100;
/// So many rings of squares lead from the edge down to the land.
const RINGS: u32 = 2;
/// At the first ring the fringe still has this share of the height of the skin, in twentieths.
const SHOULDER: i64 = 9;

/// A way is looked for in steps of this, for a small body of this breadth and height. It takes steps of a stair.
const PACE_MM: i32 = 250;
const BROAD_MM: i32 = 600;
const TALL_MM: i32 = 1800;
const STAIR_MM: i32 = 500;
const GRIP_MM: i32 = 100;

/// The four squares beside one, and the four at its corners.
const BESIDE: [Square; 4] = [(-1, 0), (0, -1), (0, 1), (1, 0)];
const AROUND: [Square; 8] = [(-1, -1), (-1, 0), (-1, 1), (0, -1), (0, 1), (1, -1), (1, 0), (1, 1)];

wire_enum! {
    #[derive(Copy)]
    pub enum Woven {
        /// Over the workshop, at least at this height.
        1 Skin { top: i32 },
        /// Comes down from the skin to the land.
        2 Fringe {},
    }
}

wire_struct! {
    pub struct Cover {
        pub squares: BTreeMap<Square, Woven>,
        /// What is under it and nobody outside may see.
        pub hidden: BTreeSet<EntityId>,
        /// What belongs to the workshop and stays in sight, because some of its ground can't be covered.
        pub bare: BTreeSet<EntityId>,
        /// The square by which one comes out from the loom.
        pub passage: Square,
    }
}

/// Why no skin can be woven.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoCover {
    /// No such loom, or it stands in a mine or on ground that can't be covered.
    NotHere,
    TooLarge,
    /// Nobody gets out from the loom. The place is the nearest to the outside that one reaches.
    NoWayOut(Pos),
}

fn beside(at: Square, by: Square) -> Square {
    (at.0 + by.0, at.1 + by.1)
}

fn square_at(pos: Pos) -> Square {
    (pos.x.div_euclid(SQUARE_MM), pos.z.div_euclid(SQUARE_MM))
}

/// From the land up to the sky.
fn space_of(at: Square) -> Box3 {
    let low = Pos::new(at.0 * SQUARE_MM, 0, at.1 * SQUARE_MM);
    column(&Box3 { low, high: low.plus(Pos::new(SQUARE_MM, 0, SQUARE_MM)) })
}

/// The land at the four corners and in the middle of a square.
fn land(ground: &dyn Ground, at: Square) -> [(i32, i32); 5] {
    let (x, z) = (at.0 * SQUARE_MM, at.1 * SQUARE_MM);
    let half = SQUARE_MM / 2;
    [(x, z), (x + SQUARE_MM, z), (x, z + SQUARE_MM), (x + SQUARE_MM, z + SQUARE_MM), (x + half, z + half)]
        .map(|(x, z)| (ground.height(x, z), ground.water(x, z).unwrap_or(i32::MIN)))
}

fn highest(ground: &dyn Ground, at: Square) -> i32 {
    land(ground, at).into_iter().map(|(h, _)| h).fold(i32::MIN, i32::max)
}

fn wet(ground: &dyn Ground, at: Square) -> bool {
    land(ground, at).into_iter().any(|(land, water)| water > land)
}

impl Cover {
    /// The height of the skin where four squares meet, if it touches one of them.
    fn bears(&self, land: i32, (i, k): Square) -> Option<i32> {
        let four = [(i, k), (i - 1, k), (i, k - 1), (i - 1, k - 1)];
        let tops = four.iter().filter_map(|at| match self.squares.get(at) {
            Some(Woven::Skin { top }) => Some(*top),
            _ => None,
        });
        tops.max().map(|top| top.max(land))
    }

    /// The height where four squares meet, the one of `at` being north-east of it: of the skin the highest of them,
    /// so that nothing sticks out, of the fringe a part of the skin beside it, else the land.
    pub fn corner(&self, ground: &dyn Ground, at: Square) -> i32 {
        let land_at = |at: Square| ground.height(at.0 * SQUARE_MM, at.1 * SQUARE_MM);
        let land = land_at(at);
        if let Some(height) = self.bears(land, at) {
            return height;
        }
        let four = [(0, 0), (-1, 0), (0, -1), (-1, -1)];
        if !four.iter().any(|by| self.squares.contains_key(&beside(at, *by))) {
            return land;
        }
        let near = AROUND.map(|by| beside(at, by));
        let skin = near.into_iter().filter_map(|next| self.bears(land_at(next), next)).max();
        let over = skin.map_or(0, |skin| (i64::from(skin) - i64::from(land)).max(0) * SHOULDER / 20);
        land + over as i32
    }

    /// How high the surface is at a place; `None` where there is no skin and no fringe. Each square is split from its
    /// south-west to its north-east corner.
    pub fn surface(&self, ground: &dyn Ground, x: i32, z: i32) -> Option<i32> {
        let at = square_at(Pos::new(x, 0, z));
        self.squares.get(&at)?;
        Some(between(at, x, z, |corner| self.corner(ground, corner)))
    }

    /// Whether a place lies under the skin or its fringe.
    pub fn hides(&self, ground: &dyn Ground, at: Pos) -> bool {
        self.surface(ground, at.x, at.z).is_some_and(|height| at.y < height)
    }

    /// The squares in the order in which they grow: outwards from the loom.
    pub fn order(&self, loom: Pos) -> Vec<Square> {
        let (x, z) = square_at(loom);
        let far = |at: &Square| {
            let (a, b) = (i64::from(at.0 - x), i64::from(at.1 - z));
            a * a + b * b
        };
        let mut all: Vec<Square> = self.squares.keys().copied().collect();
        all.sort_unstable_by_key(|at| (far(at), *at));
        all
    }
}

/// The height at a place of this square, from those of its corners.
pub(crate) fn between(at: Square, x: i32, z: i32, corner: impl Fn(Square) -> i32) -> i32 {
    let (x, z) = (i64::from(x.rem_euclid(SQUARE_MM)), i64::from(z.rem_euclid(SQUARE_MM)));
    let corner = |by: Square| i64::from(corner(beside(at, by)));
    let (low, high) = (corner((0, 0)), corner((1, 1)));
    let rise = if x >= z {
        let side = corner((1, 0));
        (side - low) * x + (high - side) * z
    } else {
        let side = corner((0, 1));
        (side - low) * z + (high - side) * x
    };
    (low + rise.div_euclid(i64::from(SQUARE_MM))) as i32
}

/// A place in the search for a way out.
type Stand = (i32, i32, i32);

impl Building {
    /// The skin over the workshop of this loom. `public`: whether a square belongs to everybody, as roads, fords and
    /// ore places do; `nature`: trees and rocks. Water, neighbours and wheels in water or wind stay free as well.
    pub fn cover(
        &self,
        content: &Content,
        ground: &dyn Ground,
        nature: &dyn Solids,
        loom: EntityId,
        public: &dyn Fn(Square) -> bool,
    ) -> Result<Cover, NoCover> {
        let shop = self.workshop(ground, loom).filter(|w| w.storey == 0).ok_or(NoCover::NotHere)?;
        let here = self.solid(loom).ok_or(NoCover::NotHere)?;
        if shop.squares.len() > MOST_SQUARES {
            return Err(NoCover::TooLarge);
        }
        let wheel = |entity: EntityId| match self.get(entity).map(|b| &b.shape) {
            Some(Shape::Block { kind: BuildKind::Machine { id }, .. }) => {
                content.machine(*id).is_some_and(|m| matches!(m.source, Some(Source::Water | Source::Wind)))
            }
            _ => false,
        };
        let wheels: BTreeSet<Square> = shop
            .things
            .iter()
            .filter(|e| wheel(**e))
            .filter_map(|e| self.solid(*e))
            .flat_map(|whole| squares_of(&whole).collect::<Vec<_>>())
            .collect();
        let free = |at: Square| {
            let space = space_of(at);
            let inside = ground.inside(space.low.x, space.low.z) && ground.inside(space.high.x, space.high.z);
            let foreign = |e: &EntityId| {
                !shop.things.contains(e) && ground.storey(self.place(*e)) == 0 && self.reaches(*e, &space)
            };
            !inside
                || wheels.contains(&at)
                || public(at)
                || wet(ground, at)
                || self.things_near(&space).iter().any(foreign)
                // A neighbour who builds close by takes nothing of the workshop's own ground.
                || !shop.squares.contains(&at)
                    && self.kept_by(content, ground, shop.team, &above(ground, at)).is_some()
        };

        let mut covered: BTreeSet<Square> = shop.squares.iter().copied().filter(|at| !free(*at)).collect();
        if squares_of(&here).any(|at| !covered.contains(&at)) {
            return Err(NoCover::NotHere);
        }
        fill_gaps(&mut covered, &free);
        let mut squares = self.heights(content, ground, &shop.things, &covered);
        hang_fringe(&mut squares, &free);
        if squares.len() > MOST_SQUARES {
            return Err(NoCover::TooLarge);
        }

        let whole = |e: &EntityId| {
            let parts = match self.solid(*e) {
                Some(whole) => vec![whole],
                None => self.beds(*e),
            };
            parts.iter().flat_map(squares_of).all(|at| covered.contains(&at))
        };
        let (hidden, bare) = shop.things.iter().copied().partition(whole);
        let passage = self.way_out(content, ground, nature, (loom, &here), &squares)?;
        Ok(Cover { squares, hidden, bare, passage })
    }

    fn place(&self, entity: EntityId) -> Pos {
        match self.get(entity).map(|b| &b.shape) {
            Some(Shape::Block { pos, .. }) => *pos,
            Some(Shape::Line { points, .. }) => points.first().copied().unwrap_or_default(),
            None => Pos::default(),
        }
    }

    /// What of a thing fills space, a door without its leaf.
    fn frame(&self, entity: EntityId) -> Vec<Box3> {
        let Some(standing) = self.all.get(&entity) else { return vec![] };
        match (&standing.solid, &standing.built.shape) {
            (Some(solid), _) if solid.parts.is_empty() => vec![solid.whole],
            (Some(solid), _) => solid.parts.clone(),
            (None, Shape::Line { points, .. }) => line::boxes(points).collect(),
            (None, Shape::Block { .. }) => vec![],
        }
    }

    fn reaches(&self, entity: EntityId, space: &Box3) -> bool {
        self.frame(entity).iter().any(|part| part.overlaps(space))
    }

    /// How high the skin has to lie over each square, smoothed upwards.
    fn heights(
        &self,
        content: &Content,
        ground: &dyn Ground,
        things: &BTreeSet<EntityId>,
        covered: &BTreeSet<Square>,
    ) -> BTreeMap<Square, Woven> {
        let mut heights: BTreeMap<Square, i32> =
            covered.iter().map(|at| (*at, highest(ground, *at) + OVER_FLOOR_MM)).collect();
        for entity in things {
            let walked = match self.get(*entity).map(|b| &b.shape) {
                Some(Shape::Block { kind, .. }) => floor(content, kind),
                _ => false,
            };
            let over = if walked { OVER_FLOOR_MM } else { OVER_THINGS_MM };
            for part in self.frame(*entity) {
                for at in squares_of(&part) {
                    if let Some(height) = heights.get_mut(&at) {
                        *height = (*height).max(part.high.y + over);
                    }
                }
            }
        }
        // From the highest down, each lifts its neighbours.
        let mut open: BinaryHeap<(i32, Square)> = heights.iter().map(|(at, h)| (*h, *at)).collect();
        while let Some((height, at)) = open.pop() {
            if heights.get(&at) != Some(&height) {
                continue;
            }
            for next in BESIDE.map(|by| beside(at, by)) {
                if let Some(low) = heights.get_mut(&next).filter(|h| **h < height - STEEPEST_MM) {
                    *low = height - STEEPEST_MM;
                    open.push((*low, next));
                }
            }
        }
        heights.into_iter().map(|(at, height)| (at, Woven::Skin { top: height })).collect()
    }

    /// Looks for a way from the loom to the free land outside that a small body can walk, doors being open to it.
    fn way_out(
        &self,
        content: &Content,
        ground: &dyn Ground,
        nature: &dyn Solids,
        (loom, here): (EntityId, &Box3),
        squares: &BTreeMap<Square, Woven>,
    ) -> Result<Square, NoCover> {
        let team = self.get(loom).ok_or(NoCover::NotHere)?.team;
        // How many squares it is to the outside at least, to look first where it is near.
        let mut far: BTreeMap<Square, u32> = BTreeMap::new();
        let mut ring: VecDeque<Square> = squares
            .keys()
            .filter(|at| BESIDE.iter().any(|by| !squares.contains_key(&beside(**at, *by))))
            .copied()
            .collect();
        far.extend(ring.iter().map(|at| (*at, 1)));
        while let Some(at) = ring.pop_front() {
            let next_far = far.get(&at).map_or(0, |n| n + 1);
            for next in BESIDE.map(|by| beside(at, by)) {
                if squares.contains_key(&next) && !far.contains_key(&next) {
                    far.insert(next, next_far);
                    ring.push_back(next);
                }
            }
        }

        let body = |(i, k, y): Stand| {
            Box3::standing(Pos::new(i * PACE_MM, y, k * PACE_MM), Pos::new(BROAD_MM, TALL_MM, BROAD_MM), 0)
        };
        // Everything that could be in the way or carry, as high as the body and a step more.
        let around = |at: Stand| {
            let mut area = body(at);
            (area.low.y, area.high.y) = (area.low.y - STAIR_MM - 1, area.high.y + STAIR_MM);
            let mut found = vec![];
            for (entity, _) in self.grid.overlapping(&area) {
                if !self.is_broken(entity) || self.is_door(entity) {
                    found.extend(self.frame(entity).into_iter().filter(|part| part.overlaps(&area)));
                }
            }
            nature.solids(&area, &mut |part| found.push(*part));
            found
        };
        let land = |at: Stand| ground.floor(Pos::new(at.0 * PACE_MM, at.2, at.1 * PACE_MM));
        let fits = |at: Stand, parts: &[Box3]| {
            let body = body(at);
            at.2 >= land(at) && !parts.iter().any(|part| part.overlaps(&body))
        };
        // Where the feet stand at this place when they come from the height `at.2`.
        let stands = |at: Stand, parts: &[Box3]| {
            let tops = parts.iter().map(|part| part.high.y).chain([land(at)]);
            let y = tops.filter(|y| (at.2 - STAIR_MM..=at.2 + STAIR_MM).contains(y)).max()?;
            Some((at.0, at.1, y)).filter(|at| fits(*at, parts))
        };
        let holds = |at: Stand| {
            // Also who stands on its top, to climb down.
            let mut grip = wider(&body(at), GRIP_MM);
            grip.low.y -= PACE_MM;
            let mut found = false;
            self.ladders(&grip, &mut |_| found = true);
            found
        };

        let outside =
            |at: Square| !wet(ground, at) && self.kept_by(content, ground, team, &above(ground, at)).is_none();

        // All free places within reach of the loom, on its side of every wall.
        let middle =
            Pos::new(i32::midpoint(here.low.x, here.high.x), here.low.y + 1000, i32::midpoint(here.low.z, here.high.z));
        let near = wider(here, SQUARE_MM);
        let cells = |low: i32, high: i32| low.div_euclid(PACE_MM)..=high.div_euclid(PACE_MM);
        let mut seen: BTreeSet<Stand> = BTreeSet::new();
        let mut open = BinaryHeap::new();
        let mut nearest = (u32::MAX, middle);
        let square = |at: Stand| square_at(Pos::new(at.0 * PACE_MM, at.2, at.1 * PACE_MM));
        // First where the outside is near, and of such places the one with the shortest way to it.
        let mut push = |at: Stand, steps: u32, open: &mut BinaryHeap<_>| {
            if seen.insert(at) {
                let left = far.get(&square(at)).copied().unwrap_or(0);
                open.push(Reverse((left, steps, at)));
            }
        };
        for i in cells(near.low.x, near.high.x) {
            for k in cells(near.low.z, near.high.z) {
                let at = (i, k, here.low.y);
                let eyes = Pos::new(i * PACE_MM, here.low.y + 1000, k * PACE_MM);
                let free = stands(at, &around(at)).filter(|_| !self.wall_between(middle, eyes, loom));
                let Some(at) = free else { continue };
                if squares.contains_key(&square(at)) {
                    push(at, 0, &mut open);
                } else if outside(square(at)) {
                    // The skin ends right at the loom.
                    let edge = |v: i32, low: i32, high: i32| v.clamp(low, high - 1);
                    let (x, z) = (edge(eyes.x, here.low.x, here.high.x), edge(eyes.z, here.low.z, here.high.z));
                    return Ok(square_at(Pos::new(x, 0, z)));
                }
            }
        }
        while let Some(Reverse((left, steps, at))) = open.pop() {
            if left < nearest.0 {
                nearest = (left, Pos::new(at.0 * PACE_MM, at.2, at.1 * PACE_MM));
            }
            let from = square(at);
            for by in BESIDE {
                let next = (at.0 + by.0, at.1 + by.1, at.2);
                let to = square(next);
                let parts = around(next);
                let Some(next) = stands(next, &parts).or((fits(next, &parts) && holds(next)).then_some(next)) else {
                    continue;
                };
                if squares.contains_key(&to) {
                    push(next, steps + 1, &mut open);
                } else if outside(to) {
                    return Ok(from);
                }
            }
            if holds(at) {
                for y in [at.2 + PACE_MM, at.2 - PACE_MM] {
                    let next = (at.0, at.1, y);
                    if fits(next, &around(next)) {
                        push(next, steps + 1, &mut open);
                    }
                }
            }
        }
        Err(NoCover::NoWayOut(nearest.1))
    }
}

/// The space over the land of a square that the skin would take.
fn above(ground: &dyn Ground, at: Square) -> Box3 {
    let mut space = space_of(at);
    let land = highest(ground, at);
    (space.low.y, space.high.y) = (land, land.saturating_add(OVER_FLOOR_MM));
    space
}

/// Covers small gaps that are closed on all sides, unless something in them stays free.
fn fill_gaps(covered: &mut BTreeSet<Square>, free: &dyn Fn(Square) -> bool) {
    let edge: BTreeSet<Square> =
        covered.iter().flat_map(|at| BESIDE.map(|by| beside(*at, by))).filter(|at| !covered.contains(at)).collect();
    let mut known: BTreeSet<Square> = BTreeSet::new();
    for start in edge {
        if covered.contains(&start) || known.contains(&start) {
            continue;
        }
        let (mut gap, mut open, mut closed) = (BTreeSet::from([start]), vec![start], true);
        while let Some(at) = open.pop() {
            if gap.len() > MOST_GAP || known.contains(&at) {
                closed = false;
                break;
            }
            for next in BESIDE.map(|by| beside(at, by)) {
                if !covered.contains(&next) && gap.insert(next) {
                    open.push(next);
                }
            }
        }
        if closed && !gap.iter().any(|at| free(*at)) {
            covered.extend(gap);
        } else {
            known.extend(gap);
        }
    }
}

/// Rings of squares around the edge, each around the last one.
fn hang_fringe(squares: &mut BTreeMap<Square, Woven>, free: &dyn Fn(Square) -> bool) {
    let mut edge: BTreeSet<Square> = squares.keys().copied().collect();
    for _ in 0..RINGS {
        let next = edge.iter().flat_map(|at| AROUND.map(|by| beside(*at, by)));
        edge = next.filter(|at| !squares.contains_key(at)).collect();
        edge.retain(|at| !free(*at));
        squares.extend(edge.iter().map(|at| (*at, Woven::Fringe {})));
    }
}
