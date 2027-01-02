//! Map pack 1. The layout is in PACK.md.

use crate::blocks::Blocks;
use crate::land::{Kind, Land, Thing, ThingKind, HOME_CELLS, TILE_CELLS, TILE_MM, WATER_CELLS};
use ff_base::{wire_struct, Bad, Reader, Wire};

const MAGIC: [u8; 4] = *b"FFMP";
const VERSION: u16 = 1;
const MAX_SIDE: usize = 64;
/// The map reaches no further from its middle than this, in steps, so that sums of places fit their numbers.
const FARTHEST: i32 = 100_000_000;
const MOST_SCALE: i32 = 16;

wire_struct! {
    /// A place for a factory, with its ore.
    pub struct Site {
        pub id: String,
        /// Place in `Pack::site_kinds`.
        pub kind: u8,
        /// 0 for none, else the place in the list of regions plus 1.
        pub region: u8,
        pub x: i32,
        pub z: i32,
        /// Thousands of steps of `Pos`: metres in a pack as it is read.
        pub radius_m: u16,
    }
}

wire_struct! {
    #[derive(Copy)]
    pub struct PackDeposit { pub resource: u16, pub purity_pct: u16, pub site: u16, pub x: i32, pub z: i32 }
}

wire_struct! {
    pub struct Place { pub kind: String, pub x: i32, pub z: i32 }
}

/// Everything in a map pack, with resources by their text ids.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Pack {
    pub regions: Vec<String>,
    pub resources: Vec<String>,
    pub site_kinds: Vec<String>,
    pub sites: Vec<Site>,
    /// For each team its first site.
    pub starts: Vec<u16>,
    pub deposits: Vec<PackDeposit>,
    pub places: Vec<Place>,
    pub roads: Vec<Vec<(i32, i32)>>,
    pub land: Land,
    /// Buildings that stand from the start, on extraction maps.
    pub blocks: Blocks,
}

impl Pack {
    /// Everything in it that lies somewhere, with every place put through `each`.
    fn places_by(&mut self, each: impl Fn(i32) -> i32) {
        let sites = self.sites.iter_mut().map(|s| (&mut s.x, &mut s.z));
        let deposits = self.deposits.iter_mut().map(|d| (&mut d.x, &mut d.z));
        let places = self.places.iter_mut().map(|p| (&mut p.x, &mut p.z));
        let roads = self.roads.iter_mut().flatten().map(|(x, z)| (x, z));
        for (x, z) in sites.chain(deposits).chain(places).chain(roads) {
            (*x, *z) = (each(*x), each(*z));
        }
    }

    /// The same land with `scale` steps of `Pos` to each of its millimetres. Refused when it gets too large.
    pub(crate) fn at_scale(mut self, scale: i32) -> Result<Self, Bad> {
        let before = self.land.scale;
        let radius = |s: &Site| i32::from(s.radius_m) / before * scale;
        let fits = (1..=MOST_SCALE).contains(&scale)
            && -self.land.corner_mm() <= FARTHEST / scale.max(1)
            && self.sites.iter().all(|s| radius(s) <= i32::from(u16::MAX));
        if !fits {
            return Err(Bad::Value);
        }
        self.sites.iter_mut().for_each(|s| s.radius_m = (i32::from(s.radius_m) / before * scale) as u16);
        self.places_by(|v| v / before * scale);
        self.blocks = self.blocks.at_scale(scale);
        self.land.scale = scale;
        Ok(self)
    }

    /// A pack with nothing but land, to fill in by hand.
    pub fn bare(land: Land) -> Self {
        Self {
            regions: vec![],
            resources: vec![],
            site_kinds: vec![],
            sites: vec![],
            starts: vec![],
            deposits: vec![],
            places: vec![],
            roads: vec![],
            land,
            blocks: Blocks::default(),
        }
    }

    /// The bytes of the pack. They are the same at every scale.
    pub fn write(&self) -> Vec<u8> {
        if self.land.scale != 1 {
            return self.clone().at_scale(1).map(|p| p.write()).unwrap_or_default();
        }
        let land = &self.land;
        let mut out = MAGIC.to_vec();
        out.extend_from_slice(&VERSION.to_le_bytes());
        (land.side as u16).put(&mut out);
        land.base_cm.put(&mut out);
        self.regions.put(&mut out);
        self.resources.put(&mut out);
        self.site_kinds.put(&mut out);
        self.sites.put(&mut out);
        self.starts.put(&mut out);
        self.deposits.put(&mut out);
        self.places.put(&mut out);
        self.roads.put(&mut out);
        (land.kinds.len() as u64).put(&mut out);
        for k in &land.kinds {
            (k.name.clone(), k.half_mm, k.height_mm).put(&mut out);
        }
        for row in 0..land.side {
            for column in 0..land.side {
                let tile = write_tile(land, column, row);
                (tile.len() as u64).put(&mut out);
                out.extend_from_slice(&tile);
            }
        }
        out.extend(self.blocks.write());
        out
    }

    /// Damaged or forged bytes are refused and never cause a panic.
    pub fn read(bytes: &[u8]) -> Result<Self, Bad> {
        let r = &mut Reader::new(bytes);
        if r.array()? != MAGIC || u16::from_le_bytes(r.array()?) != VERSION {
            return Err(Bad::Value);
        }
        let side = usize::from(u16::get(r)?);
        let base_cm = i32::get(r)?;
        // Keeps every height, in millimetres, far inside the number range.
        if !(1..=MAX_SIDE).contains(&side) || !(-1_000_000..=1_000_000).contains(&base_cm) {
            return Err(Bad::Value);
        }
        let regions = Vec::<String>::get(r)?;
        let resources = Vec::<String>::get(r)?;
        let site_kinds = Vec::<String>::get(r)?;
        let sites = Vec::<Site>::get(r)?;
        let starts = Vec::<u16>::get(r)?;
        let deposits = Vec::<PackDeposit>::get(r)?;
        let places = Vec::<Place>::get(r)?;
        let roads = Vec::<Vec<(i32, i32)>>::get(r)?;
        let kinds = Vec::<(String, u16, u16)>::get(r)?;
        // Every height takes at least one byte, so a small file can't make us reserve much.
        if r.left() < (side * TILE_CELLS).pow(2) {
            return Err(Bad::Short);
        }
        let points = side * TILE_CELLS;
        let mut land = Land {
            scale: 1,
            side,
            base_cm,
            heights: vec![0; points * points],
            ground: vec![0; points * points],
            home: vec![0; (side * HOME_CELLS).pow(2)],
            country: vec![],
            water: vec![0; (side * WATER_CELLS).pow(2)],
            kinds: kinds.into_iter().map(|(name, half_mm, height_mm)| ThingKind { name, half_mm, height_mm }).collect(),
            things: vec![vec![]; side * side],
        };
        for row in 0..side {
            for column in 0..side {
                let length = r.length()?;
                read_tile(&mut land, column, row, regions.len(), r.bytes(length)?)?;
            }
        }
        land.grow_countries();
        let blocks = Blocks::after(r)?;

        // Ids are 16 bits, and one number stays free so that counting never runs over.
        let countable = |n: usize| n < usize::from(u16::MAX);
        let in_list = |i: u16, n: usize| usize::from(i) < n;
        let good = [sites.len(), starts.len(), deposits.len(), resources.len()].into_iter().all(countable)
            && sites.iter().all(|s| {
                usize::from(s.kind) < site_kinds.len()
                    && usize::from(s.region) <= regions.len()
                    && land.inside(s.x, s.z)
            })
            && starts.iter().all(|&s| in_list(s, sites.len()))
            && deposits
                .iter()
                .all(|d| in_list(d.resource, resources.len()) && in_list(d.site, sites.len()) && land.inside(d.x, d.z))
            && places.iter().all(|p| land.inside(p.x, p.z))
            && roads.iter().flatten().all(|&(x, z)| land.inside(x, z));
        if !good {
            return Err(Bad::Value);
        }
        Ok(Self { regions, resources, site_kinds, sites, starts, deposits, places, roads, land, blocks })
    }
}

/// The places of a tile in a list with `cells` entries along each side of a tile, row by row.
fn squares(side: usize, column: usize, row: usize, cells: usize) -> impl Iterator<Item = usize> {
    let wide = side * cells;
    (0..cells).flat_map(move |r| (0..cells).map(move |c| (row * cells + r) * wide + column * cells + c))
}

/// What a height most likely is, from the neighbours west, south and south-west of it.
fn guess(heights: &[u16], wide: usize, at: usize, first_row: bool, first_column: bool) -> i32 {
    let h = |i: usize| i32::from(heights[i]);
    match (first_row, first_column) {
        (true, true) => 0,
        (true, false) => h(at - 1),
        (false, true) => h(at - wide),
        (false, false) => h(at - 1) + h(at - wide) - h(at - wide - 1),
    }
}

fn write_runs<T: Copy + Eq + Into<u64>>(values: impl Iterator<Item = T>, out: &mut Vec<u8>) {
    let mut values = values.peekable();
    while let Some(v) = values.next() {
        let mut n = 1u64;
        while values.next_if_eq(&v).is_some() {
            n += 1;
        }
        n.put(out);
        v.into().put(out);
    }
}

/// Reads runs into `list` at the places `at`. Values above `max` and runs that could
/// have been one are refused.
fn read_runs<T: Copy + Eq + Wire + PartialOrd>(
    r: &mut Reader,
    list: &mut [T],
    mut at: impl ExactSizeIterator<Item = usize>,
    max: T,
) -> Result<(), Bad> {
    let mut before = None;
    while at.len() > 0 {
        let n = u64::get(r)?;
        let v = T::get(r)?;
        if n == 0 || n > at.len() as u64 || v > max || before == Some(v) {
            return Err(Bad::Value);
        }
        before = Some(v);
        for i in at.by_ref().take(n as usize) {
            list[i] = v;
        }
    }
    Ok(())
}

/// One order for one set of things, so that a map has one pack.
fn order(t: &Thing) -> (u16, u16, u8, u8, u8) {
    (t.z_cm, t.x_cm, t.kind, t.turn, t.size_pct)
}

fn write_tile(land: &Land, column: usize, row: usize) -> Vec<u8> {
    let out = &mut Vec::new();
    let wide = land.points();
    for (i, at) in squares(land.side, column, row, TILE_CELLS).enumerate() {
        let guessed = guess(&land.heights, wide, at, i < TILE_CELLS, i % TILE_CELLS == 0);
        (i32::from(land.heights[at]) - guessed).put(out);
    }
    write_runs(squares(land.side, column, row, TILE_CELLS).map(|i| land.ground[i]), out);
    write_runs(squares(land.side, column, row, HOME_CELLS).map(|i| land.home[i]), out);
    write_runs(squares(land.side, column, row, WATER_CELLS).map(|i| land.water[i]), out);
    let things = land.things(column, row);
    (things.len() as u64).put(out);
    for t in things {
        t.kind.put(out);
        t.x_cm.put(out);
        t.z_cm.put(out);
        t.turn.put(out);
        t.size_pct.put(out);
    }
    std::mem::take(out)
}

fn read_tile(land: &mut Land, column: usize, row: usize, regions: usize, bytes: &[u8]) -> Result<(), Bad> {
    let r = &mut Reader::new(bytes);
    let (side, wide) = (land.side, land.points());
    let places = |cells: usize| squares(side, column, row, cells).collect::<Vec<_>>().into_iter();
    for (i, at) in squares(side, column, row, TILE_CELLS).enumerate() {
        let guessed = guess(&land.heights, wide, at, i < TILE_CELLS, i % TILE_CELLS == 0);
        let height = i64::from(guessed) + i64::from(i32::get(r)?);
        land.heights[at] = height.try_into().map_err(|_| Bad::Value)?;
    }
    read_runs(r, &mut land.ground, places(TILE_CELLS), Kind::ALL.len() as u8 - 1)?;
    read_runs(r, &mut land.home, places(HOME_CELLS), u8::try_from(regions).map_err(|_| Bad::Value)?)?;
    read_runs(r, &mut land.water, places(WATER_CELLS), u16::MAX)?;
    let n = r.length()?;
    let mut things: Vec<Thing> = Vec::with_capacity(n.min(1024));
    for _ in 0..n {
        let t = Thing {
            kind: u8::get(r)?,
            x_cm: u16::get(r)?,
            z_cm: u16::get(r)?,
            turn: u8::get(r)?,
            size_pct: u8::get(r)?,
        };
        let tile_cm = (TILE_MM / 10) as u16;
        let in_order = things.last().is_none_or(|b| order(b) <= order(&t));
        if usize::from(t.kind) >= land.kinds.len() || t.x_cm >= tile_cm || t.z_cm >= tile_cm || !in_order {
            return Err(Bad::Value);
        }
        things.push(t);
    }
    land.things[row * side + column] = things;
    r.end()
}
