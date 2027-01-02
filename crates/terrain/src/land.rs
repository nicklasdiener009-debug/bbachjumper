use ff_api::Box3;
use ff_base::Pos;
use std::collections::VecDeque;

/// One square of the height map.
pub const CELL_MM: i32 = 2000;
/// Squares along one side of a tile.
pub const TILE_CELLS: usize = 64;
pub const TILE_MM: i32 = CELL_MM * TILE_CELLS as i32;
/// One square of the water map.
pub const WATER_MM: i32 = 8000;
pub const WATER_CELLS: usize = 16;
/// Squares of 16 m along one side of a tile, for the home lands.
pub(crate) const HOME_CELLS: usize = 8;

/// What the ground is made of. The numbers are part of the map pack.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
#[repr(u8)]
pub enum Kind {
    Grass,
    Forest,
    Heath,
    Rock,
    Sand,
    Road,
    /// Under water.
    Bed,
    Marsh,
    Flowers,
    PaleRock,
    RedRock,
    Snow,
}

impl Kind {
    pub const ALL: [Self; 12] = [
        Self::Grass,
        Self::Forest,
        Self::Heath,
        Self::Rock,
        Self::Sand,
        Self::Road,
        Self::Bed,
        Self::Marsh,
        Self::Flowers,
        Self::PaleRock,
        Self::RedRock,
        Self::Snow,
    ];
}

/// A sort of tree, rock or bush. A bush has no box: `half_mm` is 0.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ThingKind {
    pub name: String,
    pub half_mm: u16,
    pub height_mm: u16,
}

/// A tree, a rock or a bush, inside its tile.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Thing {
    pub kind: u8,
    /// From the south-west corner of the tile, in centimetres.
    pub x_cm: u16,
    pub z_cm: u16,
    /// 256 parts of a full turn. Only for the eye.
    pub turn: u8,
    pub size_pct: u8,
}

/// The shape of the land. Places and heights that are asked for and given are in steps of `Pos`; the tables
/// (`heights`, `water_levels`, `things`, `corner_mm`, `CELL_MM`) are in millimetres of the landscape itself, as in the
/// map pack. One of those is `scale` steps. Rows go from south to north, places in a row from west to east.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Land {
    /// Steps of `Pos` in one millimetre of the landscape.
    pub(crate) scale: i32,
    /// Tiles along one side.
    pub(crate) side: usize,
    pub(crate) base_cm: i32,
    /// Centimetres above `base_cm`, one every 2 m.
    pub(crate) heights: Vec<u16>,
    pub(crate) ground: Vec<u8>,
    /// 0 is wild land, others are a region's place in the list plus 1. One every 16 m.
    pub(crate) home: Vec<u8>,
    /// Like `home`, but the wild lands take after the nearest home land. Not in the file: see `grow_countries`.
    pub(crate) country: Vec<u8>,
    /// 0 is dry, others are centimetres above `base_cm` plus 1. One every 8 m.
    pub(crate) water: Vec<u16>,
    pub(crate) kinds: Vec<ThingKind>,
    pub(crate) things: Vec<Vec<Thing>>,
}

/// Which corners and shares of a square a point lies between.
struct Spot {
    /// The two rows and columns, kept inside the map.
    rows: [usize; 2],
    cols: [usize; 2],
    fx: i64,
    fz: i64,
}

impl Land {
    /// A made-up map for tests: `side` tiles along each side, all of it dry grass, with
    /// the height in centimetres that `height_cm` gives for a place in millimetres.
    /// Heights must lie within 655 m of each other.
    pub fn made_up(side: usize, height_cm: impl Fn(i32, i32) -> i32) -> Self {
        assert!((1..=64).contains(&side), "1 to 64 tiles");
        let n = side * TILE_CELLS;
        let at = |i: usize| i as i32 * CELL_MM - side as i32 * TILE_MM / 2;
        let all: Vec<i32> = (0..n * n).map(|i| height_cm(at(i % n), at(i / n))).collect();
        let base_cm = all.iter().copied().min().unwrap_or(0);
        Self {
            scale: 1,
            side,
            base_cm,
            heights: all.iter().map(|h| u16::try_from(h - base_cm).expect("heights within 655 m")).collect(),
            ground: vec![0; n * n],
            home: vec![0; (side * HOME_CELLS).pow(2)],
            country: vec![0; (side * HOME_CELLS).pow(2)],
            water: vec![0; (side * WATER_CELLS).pow(2)],
            kinds: vec![],
            things: vec![vec![]; side * side],
        }
    }

    /// For made-up maps: gives every water point (one each 8 m) the level in centimetres
    /// that `level_cm` says, or none. Levels below the lowest land count as none.
    pub fn set_water(&mut self, level_cm: impl Fn(i32, i32) -> Option<i32>) {
        let (n, corner) = (self.side * WATER_CELLS, self.corner_mm());
        for (i, w) in self.water.iter_mut().enumerate() {
            let at = |i: usize| corner + i as i32 * WATER_MM;
            let above = level_cm(at(i % n), at(i / n)).map_or(0, |l| i64::from(l) - i64::from(self.base_cm) + 1);
            *w = above.clamp(0, i64::from(u16::MAX)) as u16;
        }
    }

    /// Tiles along one side.
    pub fn side(&self) -> usize {
        self.side
    }

    /// Heights along one side.
    pub fn points(&self) -> usize {
        self.side * TILE_CELLS
    }

    /// The south-west corner, in millimetres of the landscape: its x and its z.
    pub fn corner_mm(&self) -> i32 {
        -(self.side as i32) * TILE_MM / 2
    }

    /// Steps of `Pos` in one millimetre of the landscape.
    pub fn scale(&self) -> i32 {
        self.scale
    }

    /// How far the land reaches from the middle of the world each way, in steps.
    pub fn edge(&self) -> i32 {
        -self.corner_mm() * self.scale
    }

    pub fn base_cm(&self) -> i32 {
        self.base_cm
    }

    /// Centimetres above `base_cm`, row by row.
    pub fn heights(&self) -> &[u16] {
        &self.heights
    }

    /// The number of a `Kind` for each height.
    pub fn grounds(&self) -> &[u8] {
        &self.ground
    }

    /// One every 8 m: 0 is dry, others are centimetres above `base_cm` plus 1.
    pub fn water_levels(&self) -> &[u16] {
        &self.water
    }

    pub fn thing_kinds(&self) -> &[ThingKind] {
        &self.kinds
    }

    /// Trees and rocks of a tile, from south to north.
    pub fn things(&self, column: usize, row: usize) -> &[Thing] {
        if column < self.side && row < self.side {
            &self.things[row * self.side + column]
        } else {
            &[]
        }
    }

    pub fn inside(&self, x: i32, z: i32) -> bool {
        let low = -self.edge();
        let high = low + (self.points() as i32 - 1) * CELL_MM * self.scale;
        (low..=high).contains(&x) && (low..=high).contains(&z)
    }

    /// Finds the square of `cell` steps around a place, of `n` points along a side.
    /// Outside the map it is the nearest edge.
    fn spot(&self, x: i32, z: i32, cell: i32, n: usize) -> Spot {
        let find = |v: i32| {
            let last = (n as i64 - 1) * i64::from(cell);
            let v = (i64::from(v) + i64::from(self.edge())).clamp(0, last);
            let i = (v / i64::from(cell)) as usize;
            ([i, (i + 1).min(n - 1)], v % i64::from(cell))
        };
        let ((cols, fx), (rows, fz)) = (find(x), find(z));
        Spot { rows, cols, fx, fz }
    }

    /// Height of the land. Outside the map it goes on as at the edge.
    pub fn height(&self, x: i32, z: i32) -> i32 {
        let n = self.points();
        let s = self.spot(x, z, CELL_MM * self.scale, n);
        let at = |r: usize, c: usize| i64::from(self.heights[s.rows[r] * n + s.cols[c]]);
        triangle(&at, &s, CELL_MM, self.scale) + self.base_cm * 10 * self.scale
    }

    /// Height of the water, or `None` where the land is dry.
    pub fn water(&self, x: i32, z: i32) -> Option<i32> {
        let n = self.side * WATER_CELLS;
        let s = self.spot(x, z, WATER_MM * self.scale, n);
        let at = |r: usize, c: usize| i64::from(self.water[s.rows[r] * n + s.cols[c]]);
        if [at(0, 0), at(0, 1), at(1, 0), at(1, 1)].contains(&0) {
            return None;
        }
        let level = triangle(&at, &s, WATER_MM, self.scale) + (self.base_cm - 1) * 10 * self.scale;
        (level > self.height(x, z)).then_some(level)
    }

    /// How far the land rises over one metre around a place, in millimetres: 1000 is 45 degrees.
    pub fn slope(&self, x: i32, z: i32) -> i32 {
        let n = self.points();
        // On the edge line itself the last square counts.
        let last = (n as i32 - 1) * CELL_MM * self.scale - self.edge() - 1;
        let s = self.spot(x.min(last), z.min(last), CELL_MM * self.scale, n);
        let at = |r: usize, c: usize| i64::from(self.heights[s.rows[r] * n + s.cols[c]]) * 10;
        let (dx, dz) = if s.fx >= s.fz {
            (at(0, 1) - at(0, 0), at(1, 1) - at(0, 1))
        } else {
            (at(1, 1) - at(1, 0), at(1, 0) - at(0, 0))
        };
        ff_base::isqrt(((dx * dx + dz * dz) * 1_000_000) as u128) as i32 / CELL_MM
    }

    /// What the ground is made of: the nearest point counts.
    pub fn ground(&self, x: i32, z: i32) -> Kind {
        let n = self.points();
        let s = self.spot(x, z, CELL_MM * self.scale, n);
        let half = i64::from(CELL_MM * self.scale) / 2;
        let (r, c) = (s.rows[usize::from(s.fz >= half)], s.cols[usize::from(s.fx >= half)]);
        Kind::ALL[usize::from(self.ground[r * n + c])]
    }

    /// The region whose home land this is, by its place in the list. `None` in the wild.
    pub fn home_of(&self, x: i32, z: i32) -> Option<usize> {
        usize::from(self.home[self.home_cell(x, z)]).checked_sub(1)
    }

    /// The region this place takes after, by its place in the list: in the wild the nearest home land's.
    /// `None` only on maps without home lands.
    pub fn country_of(&self, x: i32, z: i32) -> Option<usize> {
        usize::from(self.country[self.home_cell(x, z)]).checked_sub(1)
    }

    fn home_cell(&self, x: i32, z: i32) -> usize {
        let n = self.side * HOME_CELLS;
        let find = |v: i32| {
            let v = i64::from(v) + i64::from(self.edge());
            (v / i64::from(TILE_MM / HOME_CELLS as i32 * self.scale)).clamp(0, n as i64 - 1) as usize
        };
        find(z) * n + find(x)
    }

    /// Home lands grow outwards, a ring at a time, until they meet.
    pub(crate) fn grow_countries(&mut self) {
        let n = self.side * HOME_CELLS;
        self.country.clone_from(&self.home);
        let mut edge: VecDeque<usize> = (0..n * n).filter(|&i| self.home[i] > 0).collect();
        while let Some(i) = edge.pop_front() {
            let (r, c) = (i / n, i % n);
            for (r, c) in [(r + 1, c), (r.wrapping_sub(1), c), (r, c + 1), (r, c.wrapping_sub(1))] {
                if r < n && c < n && self.country[r * n + c] == 0 {
                    self.country[r * n + c] = self.country[i];
                    edge.push_back(r * n + c);
                }
            }
        }
    }

    /// For made-up maps: the same ground everywhere.
    pub fn lay(&mut self, kind: Kind) {
        self.ground.fill(kind as u8);
    }

    /// For made-up maps: a home land of one region everywhere west of `x`, of another east of it.
    pub fn split_countries(&mut self, x: i32, west: u8, east: u8) {
        let n = self.side * HOME_CELLS;
        let from = self.home_cell(x, 0) % n;
        self.home = (0..n * n).map(|i| 1 + if i % n < from { west } else { east }).collect();
        self.grow_countries();
    }

    /// For made-up maps: all of it is this.
    pub fn cover_with(&mut self, kind: Kind) {
        let number = Kind::ALL.iter().position(|k| *k == kind).unwrap_or(0) as u8;
        self.ground.fill(number);
    }

    pub fn on_ground(&self, x: i32, z: i32) -> Pos {
        Pos::new(x, self.height(x, z), z)
    }

    /// The foot and the upright box of a tree or rock: what stops a body.
    fn thing_box(&self, column: usize, row: usize, thing: &Thing) -> (Pos, Box3) {
        let kind = &self.kinds[usize::from(thing.kind)];
        let at = |tile: usize, cm: u16| (self.corner_mm() + tile as i32 * TILE_MM + i32::from(cm) * 10) * self.scale;
        let sized = |mm: u16| i32::from(mm) * i32::from(thing.size_pct) * self.scale / 100;
        let foot = self.on_ground(at(column, thing.x_cm), at(row, thing.z_cm));
        let half = sized(kind.half_mm);
        // On a slope the lower side must not hang in the air.
        let low = foot.plus(Pos::new(-half, -half, -half));
        (foot, Box3 { low, high: foot.plus(Pos::new(half, sized(kind.height_mm), half)) })
    }

    /// Calls `each` for every tree and rock whose box overlaps `area`: tile by tile from
    /// south to north and west to east, inside a tile in its own order.
    pub fn standing(&self, area: &Box3, each: &mut dyn FnMut(&ThingKind, Pos, &Box3)) {
        let reach =
            self.kinds.iter().map(|k| i64::from(k.half_mm) * 255 * i64::from(self.scale) / 100).max().unwrap_or(0);
        self.near(area, reach, false, &mut |kind, foot, solid| {
            if solid.overlaps(area) {
                each(kind, foot, solid);
            }
        });
    }

    /// Calls `each` for every bush whose foot lies in `area`, edges included, in the order of `standing`. Bushes
    /// are the things without a box: they stop nobody, and `standing` and `solids` leave them out.
    pub fn growing(&self, area: &Box3, each: &mut dyn FnMut(&ThingKind, Pos)) {
        self.near(area, 0, true, &mut |kind, foot, _| {
            let within = |low: i32, at: i32, high: i32| (low..=high).contains(&at);
            if within(area.low.x, foot.x, area.high.x)
                && within(area.low.y, foot.y, area.high.y)
                && within(area.low.z, foot.z, area.high.z)
            {
                each(kind, foot);
            }
        });
    }

    /// All bushes, or else all trees and rocks, that can lie at most `reach` steps outside `area`.
    fn near(&self, area: &Box3, reach: i64, bushes: bool, each: &mut dyn FnMut(&ThingKind, Pos, &Box3)) {
        let scale = i64::from(self.scale);
        let corner = -i64::from(self.edge());
        let tile = i64::from(TILE_MM) * scale;
        let from = |low: i32| (i64::from(low) - reach - corner).div_euclid(tile).clamp(0, self.side as i64) as usize;
        let to = |high: i32| ((i64::from(high) + reach - corner).div_euclid(tile) + 1).clamp(0, self.side as i64);
        for row in from(area.low.z)..to(area.high.z) as usize {
            let start = corner + row as i64 * tile;
            let (south, north) = (i64::from(area.low.z) - reach - start, i64::from(area.high.z) + reach - start);
            for column in from(area.low.x)..to(area.high.x) as usize {
                let things = &self.things[row * self.side + column];
                let first = things.partition_point(|t| i64::from(t.z_cm) * 10 * scale < south);
                for thing in things[first..].iter().take_while(|t| i64::from(t.z_cm) * 10 * scale <= north) {
                    let kind = &self.kinds[usize::from(thing.kind)];
                    if (kind.half_mm == 0) == bushes {
                        let (foot, solid) = self.thing_box(column, row, thing);
                        each(kind, foot, &solid);
                    }
                }
            }
        }
    }

    /// The boxes of `standing`.
    pub fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.standing(area, &mut |_, _, solid| each(solid));
    }

    /// For made-up maps: a tree or rock of the sort `name`, of its own size, at a place.
    pub fn plant(&mut self, name: &str, half_mm: u16, height_mm: u16, x: i32, z: i32) {
        self.plant_sized(name, half_mm, height_mm, 100, x, z);
    }

    /// `plant`, grown to so many hundredths of that size.
    pub fn plant_sized(&mut self, name: &str, half_mm: u16, height_mm: u16, size_pct: u8, x: i32, z: i32) {
        let kind = self.kinds.iter().position(|k| k.name == name).unwrap_or_else(|| {
            self.kinds.push(ThingKind { name: name.into(), half_mm, height_mm });
            self.kinds.len() - 1
        });
        let corner = self.corner_mm();
        let split = |v: i32| {
            (((v / self.scale - corner) / TILE_MM) as usize, (((v / self.scale - corner) % TILE_MM) / 10) as u16)
        };
        let ((column, x_cm), (row, z_cm)) = (split(x), split(z));
        let things = &mut self.things[row * self.side + column];
        let at = things.partition_point(|t| t.z_cm <= z_cm);
        things.insert(at, Thing { kind: kind as u8, x_cm, z_cm, turn: 0, size_pct });
    }
}

/// Height in steps on the two flat triangles of a square, from corners in centimetres.
/// The square is split from its south-west to its north-east corner.
fn triangle(at: &dyn Fn(usize, usize) -> i64, spot: &Spot, cell_mm: i32, scale: i32) -> i32 {
    let (a, d, scale) = (at(0, 0), at(1, 1), i64::from(scale));
    let (fx, fz, cell) = (spot.fx, spot.fz, i64::from(cell_mm) * scale);
    let sum = if fx >= fz {
        let b = at(0, 1);
        a * cell + (b - a) * fx + (d - b) * fz
    } else {
        let c = at(1, 0);
        a * cell + (c - a) * fz + (d - c) * fx
    };
    (sum * 10 * scale).div_euclid(cell) as i32
}
