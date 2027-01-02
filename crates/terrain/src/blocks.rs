//! What stands on a map from the start: walls, floors, roofs, stairs and cover as upright boxes, and
//! the spots where something lies. They follow the land in a map pack; PACK.md has
//! the layout. Made by world/abbey_blocks.py.

use ff_api::{Box3, Solids};
use ff_base::{wire_struct, Bad, Pos, Reader, Wire};
use std::collections::BTreeMap;

const MAGIC: [u8; 4] = *b"FFBL";
const VERSION: u16 = 1;
/// Blocks are looked up by squares of this side.
const SQUARE_MM: i32 = 8000;
/// What is there to be taken is looked up by squares of this side.
const FINDS_MM: i32 = 64_000;
/// The kinds of spots from which whoever comes by takes something: a chest, and what lies or grows about.
const TAKEN_FROM: [&str; 2] = ["cache", "forage"];
/// Higher, wider or further out than this is a mistake in the file.
const FAR_MM: i32 = 5_000_000;
const MOST: usize = 65_535;
/// So many squares all blocks together may touch, or a forged file would fill the memory. The abbey has about 3,000.
const MOST_SQUARES: i64 = 1_000_000;

wire_struct! {
    #[derive(Copy)]
    pub struct Block {
        /// Place in `Blocks::kinds`, for what it looks like.
        pub kind: u8,
        pub low: Pos,
        pub high: Pos,
    }
}

wire_struct! {
    /// Where a chest may stand, a guard, or a lamp hangs.
    pub struct Spot {
        pub kind: String,
        /// The building it is in, by the name of its place on the map.
        pub place: String,
        /// How good the building's loot is, 1 to 5.
        pub tier: u8,
        pub pos: Pos,
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Blocks {
    /// Steps of `Pos` in one millimetre of the landscape, less one: 0 as in a file.
    finer: i32,
    pub kinds: Vec<String>,
    all: Vec<Block>,
    pub spots: Vec<Spot>,
    /// Which blocks touch a square, in the order of `all`.
    squares: BTreeMap<(i32, i32), Vec<u32>>,
    /// Which spots there is something to be taken from, by `FINDS_MM`.
    finds: BTreeMap<(i32, i32), Vec<u32>>,
}

impl Blocks {
    /// These and those as one list, for whoever draws them.
    pub(crate) fn with(&self, more: &Blocks) -> Blocks {
        let mut kinds = self.kinds.clone();
        let mut all = self.all.clone();
        for b in &more.all {
            let name = &more.kinds[usize::from(b.kind)];
            let kind = kinds.iter().position(|k| k == name).unwrap_or_else(|| {
                kinds.push(name.clone());
                kinds.len() - 1
            });
            all.push(Block { kind: kind as u8, ..*b });
        }
        let spots = self.spots.iter().chain(&more.spots).cloned().collect();
        Blocks::scaled(kinds, all, spots, self.finer + 1).unwrap_or_else(|_| self.clone())
    }

    pub fn new(kinds: Vec<String>, all: Vec<Block>, spots: Vec<Spot>) -> Result<Self, Bad> {
        Self::scaled(kinds, all, spots, 1)
    }

    /// The same buildings with so many steps of `Pos` to each of their millimetres.
    pub(crate) fn at_scale(mut self, scale: i32) -> Self {
        let before = self.finer + 1;
        let to = |p: &mut Pos| *p = Pos::new(p.x / before * scale, p.y / before * scale, p.z / before * scale);
        self.all.iter_mut().for_each(|b| {
            to(&mut b.low);
            to(&mut b.high);
        });
        self.spots.iter_mut().for_each(|s| to(&mut s.pos));
        // The squares grow with them, so each thing stays in its own.
        self.finer = scale - 1;
        self
    }

    /// The same in millimetres of the land, as the files of the map have it: what an engine draws from.
    pub fn unscaled(&self) -> Self {
        self.clone().at_scale(1)
    }

    /// Like `new`, for places in steps of a land of this scale.
    pub(crate) fn scaled(kinds: Vec<String>, all: Vec<Block>, spots: Vec<Spot>, scale: i32) -> Result<Self, Bad> {
        let far = FAR_MM.saturating_mul(scale);
        let (square, find) = (SQUARE_MM * scale, FINDS_MM * scale);
        let inside = |p: &Pos| [p.x, p.y, p.z].iter().all(|v| (-far..=far).contains(v));
        let right = |b: &Block| {
            let thick = b.low.x < b.high.x && b.low.y < b.high.y && b.low.z < b.high.z;
            thick && inside(&b.low) && inside(&b.high) && usize::from(b.kind) < kinds.len()
        };
        if all.len() > MOST
            || !all.iter().all(right)
            || !spots.iter().all(|s| inside(&s.pos) && (1..=5).contains(&s.tier))
        {
            return Err(Bad::Value);
        }
        if all.iter().map(|b| squares_of(&b.low, &b.high, square)).sum::<i64>() > MOST_SQUARES {
            return Err(Bad::Value);
        }
        let mut squares: BTreeMap<_, Vec<u32>> = BTreeMap::new();
        for (i, b) in (0..).zip(&all) {
            for at in
                touched(b.low.x, b.high.x, square).flat_map(|x| touched(b.low.z, b.high.z, square).map(move |z| (x, z)))
            {
                squares.entry(at).or_default().push(i);
            }
        }
        let mut finds: BTreeMap<_, Vec<u32>> = BTreeMap::new();
        for (i, s) in (0..).zip(&spots).filter(|(_, s)| TAKEN_FROM.contains(&s.kind.as_str())) {
            finds.entry((s.pos.x.div_euclid(find), s.pos.z.div_euclid(find))).or_default().push(i);
        }
        Ok(Self { finer: scale - 1, kinds, all, spots, squares, finds })
    }

    /// The spots within `reach` of a place, over the ground, from which something can be taken.
    pub fn finds_near(&self, at: Pos, reach: u32) -> impl Iterator<Item = &Spot> {
        let side = FINDS_MM * (self.finer + 1);
        let reach = reach.min(FAR_MM.saturating_mul(self.finer + 1) as u32) as i32;
        let along = move |v: i32| v.saturating_sub(reach).div_euclid(side)..=v.saturating_add(reach).div_euclid(side);
        let squares = along(at.x).flat_map(move |x| along(at.z).map(move |z| (x, z)));
        let near = move |s: &&Spot| Pos::new(s.pos.x, 0, s.pos.z).within(Pos::new(at.x, 0, at.z), reach as u64);
        squares.filter_map(|q| self.finds.get(&q)).flatten().map(|i| &self.spots[*i as usize]).filter(near)
    }

    pub fn all(&self) -> &[Block] {
        &self.all
    }

    /// What is left of a pack after its land: buildings, or nothing.
    pub(crate) fn after(r: &mut Reader) -> Result<Self, Bad> {
        if r.left() < MAGIC.len() {
            return r.end().map(|()| Self::default());
        }
        if r.array()? != MAGIC || u16::from_le_bytes(r.array()?) != VERSION {
            return Err(Bad::Value);
        }
        let (kinds, all, spots) = (Wire::get(r)?, Wire::get(r)?, Wire::get(r)?);
        r.end()?;
        let read = Self::new(kinds, all, spots)?;
        // Nothing at all is written as nothing, so that every map has one encoding.
        if read == Self::default() {
            return Err(Bad::Value);
        }
        Ok(read)
    }

    /// The bytes of a `.ffblocks` file. Nothing for no buildings.
    pub fn write(&self) -> Vec<u8> {
        if *self == Self::default() {
            return vec![];
        }
        let mut out = MAGIC.to_vec();
        out.extend(VERSION.to_le_bytes());
        self.kinds.put(&mut out);
        self.all.put(&mut out);
        self.spots.put(&mut out);
        out
    }
}

/// The squares between two edges; touching is not in.
fn touched(low: i32, high: i32, square: i32) -> std::ops::RangeInclusive<i32> {
    low.div_euclid(square)..=high.saturating_sub(1).div_euclid(square)
}

/// How many squares an area touches.
fn squares_of(low: &Pos, high: &Pos, square: i32) -> i64 {
    let side = |low, high| {
        let along = touched(low, high, square);
        (i64::from(*along.end()) - i64::from(*along.start()) + 1).max(0)
    };
    side(low.x, high.x) * side(low.z, high.z)
}

impl Solids for Blocks {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        let mut say = |b: &Block| {
            let one = Box3 { low: b.low, high: b.high };
            if one.overlaps(area) {
                each(&one);
            }
        };
        // Somebody may ask for the whole world: then the blocks are fewer than the squares.
        let square = SQUARE_MM * (self.finer + 1);
        if squares_of(&area.low, &area.high, square) > self.all.len() as i64 {
            return self.all.iter().for_each(say);
        }
        let mut found: Vec<u32> = vec![];
        for x in touched(area.low.x, area.high.x, square) {
            for z in touched(area.low.z, area.high.z, square) {
                found.extend(self.squares.get(&(x, z)).into_iter().flatten());
            }
        }
        found.sort_unstable();
        found.dedup();
        for i in found {
            say(&self.all[i as usize]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(low: (i32, i32, i32), high: (i32, i32, i32)) -> Block {
        Block { kind: 0, low: Pos::new(low.0, low.1, low.2), high: Pos::new(high.0, high.1, high.2) }
    }

    #[test]
    fn blocks_come_back_from_their_file_and_stop_what_touches_them() {
        let all = vec![block((-9000, 0, -9000), (9000, 500, 9000)), block((0, 500, 0), (1000, 3000, 1000))];
        let spot = Spot { kind: "chest".into(), place: "mill".into(), tier: 2, pos: Pos::new(1, 2, 3) };
        let made = Blocks::new(vec!["wall".into()], all, vec![spot]).unwrap();
        assert_eq!(Blocks::after(&mut Reader::new(&made.write())), Ok(made.clone()));
        let count = |low, high| {
            let (mut many, b) = (0, block(low, high));
            made.solids(&Box3 { low: b.low, high: b.high }, &mut |_| many += 1);
            many
        };
        assert_eq!(count((-9000, 0, -9000), (9000, 4000, 9000)), 2);
        assert_eq!(count((500, 400, 500), (600, 600, 600)), 2);
        assert_eq!(count((1000, 500, 0), (2000, 900, 1000)), 0);
        // The whole world at once, in no time, also where nothing stands.
        let world = Box3 { low: Pos::new(i32::MIN, i32::MIN, i32::MIN), high: Pos::new(i32::MAX, i32::MAX, i32::MAX) };
        let mut many = 0;
        made.solids(&world, &mut |_| many += 1);
        assert_eq!(many, 2);
        Blocks::default().solids(&world, &mut |_| panic!("nothing stands here"));
    }

    #[test]
    fn what_can_be_taken_is_found_near_a_place() {
        let spot =
            |kind: &str, x| Spot { kind: kind.into(), place: "herbs_1".into(), tier: 1, pos: Pos::new(x, 9, -3) };
        let spots = vec![spot("cache", -100), spot("lamp", 0), spot("forage", 64_100), spot("forage", 200_000)];
        let made = Blocks::new(vec![], vec![], spots).unwrap();
        let near = |x, reach| made.finds_near(Pos::new(x, 500, 0), reach).map(|s| s.pos.x).collect::<Vec<_>>();
        assert_eq!(near(0, 80_000), [-100, 64_100]);
        assert_eq!(near(63_000, 1600), [64_100]);
        assert!(near(63_000, 1000).is_empty());
        assert_eq!(near(i32::MAX, u32::MAX).len(), 0);
    }

    #[test]
    fn a_forged_file_cant_fill_the_memory() {
        let wide = block((-5_000_000, 0, -5_000_000), (5_000_000, 1, 5_000_000));
        assert!(Blocks::new(vec!["wall".into()], vec![wide; 2000], vec![]).is_err());
        let spot = |tier| Spot { kind: "chest".into(), place: "mill".into(), tier, pos: Pos::default() };
        assert!(
            Blocks::new(vec![], vec![], vec![spot(0)]).is_err() && Blocks::new(vec![], vec![], vec![spot(5)]).is_ok()
        );
    }

    #[test]
    fn a_block_without_thickness_or_kind_is_refused() {
        let kinds = || vec!["wall".into()];
        assert!(Blocks::new(kinds(), vec![block((0, 0, 0), (0, 1, 1))], vec![]).is_err());
        assert!(Blocks::new(vec![], vec![block((0, 0, 0), (1, 1, 1))], vec![]).is_err());
        assert!(Blocks::new(kinds(), vec![block((0, 0, 0), (1, 1, 9_000_000))], vec![]).is_err());
    }
}
