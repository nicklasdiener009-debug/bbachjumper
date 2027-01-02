//! Height map, ore places, sites. Read from a map pack; nothing here changes during play.

mod blocks;
mod chute;
mod flood;
mod land;
mod mine;
mod pack;
mod test_map;

pub use blocks::{Block, Blocks, Spot};
pub use chute::flat_way;
pub use flood::{Flood, FloodRules};
pub use land::{Kind, Land, Thing, ThingKind, CELL_MM, TILE_CELLS, TILE_MM, WATER_CELLS, WATER_MM};
use mine::SHAFT_REACH_MM;
pub use mine::{Mine, LEVELS};
pub use pack::{Pack, PackDeposit, Place, Site};

use ff_api::{Box3, BuildKind, DepositId, Ground, SiteId, Solids, TeamId};
use ff_base::{wire_struct, Bad, Pos, StateHash};
use ff_content::{Content, Machine, ResourceId};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Who has stepped out of the cage stands so far from the middle of the shaft, on the half they took it from.
const CAGE_STEP_MM: i32 = 2000;

/// The foundations of the great clock: half the width east and north, the height over the
/// ground at their middle, and how far they reach down, so that no hollow shows under them.
const CLOCK_HALF_MM: (i32, i32) = (11_000, 9_000);
const CLOCK_PLINTH_MM: i32 = 2_000;
const CLOCK_ROOT_MM: i32 = 4_000;

wire_struct! {
    pub struct OrePlace {
        pub pos: Pos,
        pub resource: ResourceId,
        pub purity_pct: u16,
        pub site: SiteId,
    }
}

/// Rivers are looked at on points this far apart.
const RIVER_GRID_MM: i32 = 4000;

/// So many points of a river are looked at.
const MOST_LOOKED: usize = 12_000;
/// The level of a river is only told in steps, so this much above the lowest point so far is still not up.
const LEVEL_MM: i32 = 60;

/// So near to the middle of a vein it can be worked with fire, or sounded.
const VEIN_MM: u64 = 24_000;

/// What is built to work a vein by hand.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VeinWork {
    Fire,
    Stake,
    /// A Flood Gate: it fills by itself, and washes a soft vein out when it is opened.
    Flood,
}

impl VeinWork {
    pub fn of(content: &Content, kind: &BuildKind) -> Option<Self> {
        let BuildKind::Structure { id } = *kind else { return None };
        match content.structure(id)?.id.as_str() {
            "fire_stack" => Some(Self::Fire),
            "sounding_stake" => Some(Self::Stake),
            "flood_gate" => Some(Self::Flood),
            _ => None,
        }
    }

    /// The balance number that says what a vein gives: only veins that have one can be worked in this way.
    pub fn number(self, resource: &str) -> String {
        format!("{}_{resource}", if self == Self::Flood { "wash" } else { "crack" })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Map {
    pack: Pack,
    deposits: Vec<OrePlace>,
    mines: Vec<Mine>,
    /// Rock and props of the mines, which nothing may be built into, the rest of them, and the frames over the
    /// shafts, which are only drawn.
    rock: Blocks,
    deep: Blocks,
    frames: Blocks,
    /// The blocks that buildings may rest on, and where springs well up.
    ledges: Vec<Box3>,
    springs: Vec<Pos>,
}

/// The kind of block that is made to be built on: an old stump, a fallen trunk, a wall's top (world/old_places.py).
const LEDGE: &str = "ledge";
/// The kind of spot at which there is water to drink, without end.
const SPRING: &str = "spring";
/// Whoever aims at the top of such a block may mean a place this far under it.
const ON_TOP_MM: i32 = 200;

impl Map {
    /// A small made-up map for tests and first play: gentle hills, a steep hill, flat
    /// places, two sites, and every basic resource of the first stage near the start.
    pub fn test_map(content: &Content) -> Self {
        test_map::test_map(content)
    }

    /// Joins a pack with the content. Refused when the content lacks one of its resources.
    pub fn new(content: &Content, pack: Pack) -> Result<Self, Bad> {
        let resources: Vec<_> =
            pack.resources.iter().map(|r| content.find_resource(r).ok_or(Bad::Value)).collect::<Result<_, _>>()?;
        let mut deposits: Vec<OrePlace> = pack
            .deposits
            .iter()
            .map(|d| OrePlace {
                pos: pack.land.on_ground(d.x, d.z),
                resource: resources[usize::from(d.resource)],
                purity_pct: d.purity_pct,
                site: SiteId(d.site),
            })
            .collect();
        let mines = mine::mines(&pack);
        // After the veins of the land, so that those keep their numbers.
        let below = mine::veins(content, &mines);
        if deposits.len() + below.len() < usize::from(u16::MAX) {
            deposits.extend(below);
        }
        let blocks = &pack.blocks;
        let bears = |b: &&Block| blocks.kinds[usize::from(b.kind)] == LEDGE;
        let ledges = blocks.all().iter().filter(bears).map(|b| Box3 { low: b.low, high: b.high }).collect();
        let springs = blocks.spots.iter().filter(|s| s.kind == SPRING).map(|s| s.pos).collect();
        let [rock, deep, frames] = mine::blocks(&mines, pack.land.scale());
        Ok(Self { pack, deposits, mines, rock, deep, frames, ledges, springs })
    }

    /// The same land with so many steps of `Pos` to each of its millimetres: how many times smaller than the
    /// landscape a small builder and everything built is. Refused when it gets too large.
    pub fn at_scale(&self, content: &Content, scale: i32) -> Result<Self, Bad> {
        Self::new(content, self.pack.clone().at_scale(scale)?)
    }

    pub fn scale(&self) -> i32 {
        self.pack.land.scale()
    }

    /// A length in millimetres of the landscape, in steps.
    pub fn far(&self, mm: u64) -> u64 {
        mm.saturating_mul(self.scale() as u64)
    }

    /// Reads a map pack (PACK.md).
    pub fn from_pack(content: &Content, bytes: &[u8]) -> Result<Self, Bad> {
        Self::new(content, Pack::read(bytes)?)
    }

    pub fn to_pack(&self) -> Vec<u8> {
        self.pack.write()
    }

    /// Server and client must have the same land. Give it the bytes of the pack.
    pub fn hash(pack: &[u8]) -> StateHash {
        StateHash::of(pack)
    }

    /// For made-up maps: see `Land::plant`.
    pub fn plant(&mut self, name: &str, x: i32, z: i32) {
        self.pack.land.plant(name, 350, 6000, x, z);
    }

    pub fn land(&self) -> &Land {
        &self.pack.land
    }

    pub fn regions(&self) -> &[String] {
        &self.pack.regions
    }

    /// The region that a place takes after; none on maps without.
    pub fn country(&self, x: i32, z: i32) -> Option<&str> {
        let region = self.pack.land.country_of(x, z)?;
        self.pack.regions.get(region).map(String::as_str)
    }

    /// The roads of the land, the main one first, as points by x and z.
    pub fn roads(&self) -> &[Vec<(i32, i32)>] {
        &self.pack.roads
    }

    /// Town, visitor gates, raid camps and things to discover.
    pub fn places(&self) -> &[Place] {
        &self.pack.places
    }

    /// The places where an old machine lies broken: old workshops, wrecks and ruins.
    pub fn old_machines(&self) -> impl Iterator<Item = &Place> {
        self.pack.places.iter().filter(|p| ["old_workshop", "wreck", "ruin"].contains(&p.kind.as_str()))
    }

    /// Buildings that stand from the start, and the spots in them.
    pub fn blocks(&self) -> &Blocks {
        &self.pack.blocks
    }

    /// The mines under the sites where teams live: as big as what is built, at every scale.
    pub fn mines(&self) -> &[Mine] {
        &self.mines
    }

    /// Whether this machine can dig the vein: what lies deep wants more.
    pub fn digs(&self, content: &Content, machine: &Machine, vein: &OrePlace) -> bool {
        mine::digs(content, machine, self.storey(vein.pos))
    }

    /// Where the cage takes somebody who stands here: `None` away from every shaft, `Some(None)` at the bottom when
    /// asked to go further down. Down from the land and the east half of the shaft, up from its west half.
    pub fn cage_ride(&self, pos: Pos) -> Option<Option<Pos>> {
        let near = |m: &&Mine| m.shaft_at(pos.y).distance(pos) <= SHAFT_REACH_MM;
        let mine = *self.mines.iter().find(near)?;
        let level = self.storey(pos);
        // Not in the air high over the shaft, or somewhere far below it that is no level.
        if level == 0 && pos.y.abs_diff(self.height(pos.x, pos.z)) > 4000 {
            return None;
        }
        let middle = mine.shaft_at(pos.y);
        let down = level == 0 || pos.x >= middle.x;
        if down && level == LEVELS {
            return Some(None);
        }
        let next = if down { level + 1 } else { level - 1 };
        // The step out says which half they stand on there: the same key goes on the same way.
        let x = middle.x + if down { CAGE_STEP_MM } else { -CAGE_STEP_MM };
        let y = if next == 0 { self.height(x, middle.z) } else { mine.floor_of(next) };
        Some(Some(Pos::new(x, y, middle.z)))
    }

    /// Everything that is drawn as standing from the start: the buildings of the land and the mines under it.
    pub fn drawn_blocks(&self) -> Blocks {
        self.pack.blocks.with(&self.rock).with(&self.deep).with(&self.frames)
    }

    pub fn sites(&self) -> u16 {
        self.pack.sites.len() as u16
    }

    pub fn site(&self, id: SiteId) -> Option<&Site> {
        self.pack.sites.get(usize::from(id.0))
    }

    /// The site a place belongs to: the nearest one, and of two the first.
    pub fn site_at(&self, x: i32, z: i32) -> SiteId {
        let distance = |s: &Site| Pos::new(s.x, 0, s.z).distance2(Pos::new(x, 0, z));
        let nearest = (0u16..).zip(&self.pack.sites).min_by_key(|(_, s)| distance(s));
        SiteId(nearest.map_or(0, |(i, _)| i))
    }

    pub fn deposit(&self, id: DepositId) -> Option<&OrePlace> {
        self.deposits.get(usize::from(id.0))
    }

    /// The vein that such a thing at this place works on: the nearest one near enough that can be worked like that.
    pub fn vein_to_work(&self, content: &Content, work: VeinWork, at: Pos) -> Option<DepositId> {
        let fits = |d: &OrePlace| {
            if self.storey(d.pos) != self.storey(at) {
                return false;
            }
            let resource = content.resource(d.resource);
            resource.is_some_and(|r| content.balance.contains_key(&work.number(&r.id)))
        };
        let flat = |d: &OrePlace| Pos { y: at.y, ..d.pos }.distance(at);
        let near = self.deposits().filter(|(_, d)| flat(d) <= self.far(VEIN_MM) && fits(d));
        near.min_by_key(|(id, d)| (flat(d), *id)).map(|(id, _)| id)
    }

    /// A Log Slide, a Log Boom and a Mill Dam need water beside them; anything else may stand here.
    pub fn has_its_river(&self, content: &Content, kind: &BuildKind, at: Pos) -> bool {
        let BuildKind::Structure { id } = *kind else { return true };
        let works =
            content.structure(id).is_some_and(|s| ["log_slide", "log_boom", "mill_dam"].contains(&s.id.as_str()));
        !works || self.river_points(at).any(|p| self.river_level(p).is_some())
    }

    /// How far apart the points are on which rivers are looked at, in steps.
    pub fn river_grid(&self) -> i32 {
        RIVER_GRID_MM * self.scale()
    }

    /// The point of the river grid at a place.
    pub fn river_point(&self, at: Pos) -> (i32, i32) {
        (at.x.div_euclid(self.river_grid()), at.z.div_euclid(self.river_grid()))
    }

    /// The points of the river grid that something in this place reaches.
    pub fn river_points(&self, at: Pos) -> impl Iterator<Item = (i32, i32)> {
        let (x, z) = self.river_point(at);
        (x - 3..=x + 3).flat_map(move |x| (z - 3..=z + 3).map(move |z| (x, z)))
    }

    /// How high the water stands at a point of the river grid.
    pub fn river_level(&self, (x, z): (i32, i32)) -> Option<i32> {
        self.pack.land.water(x.checked_mul(self.river_grid())?, z.checked_mul(self.river_grid())?)
    }

    /// The point of the river that something at this place stands in: the nearest water, so that a place between two
    /// streams always means the same one.
    pub fn water_beside(&self, at: Pos) -> Option<(i32, i32)> {
        let (x, z) = self.river_point(at);
        let wet = self.river_points(at).filter(|s| self.river_level(*s).is_some());
        wet.min_by_key(|s| ((s.0 - x).abs() + (s.1 - z).abs(), *s))
    }

    /// The points of the water within `most` steps of the river beside `from`, each with how far along the water it
    /// is: the way the water goes (as `down_river`), or `up` against it.
    pub fn water_along(&self, from: Pos, most: u64, up: bool) -> BTreeMap<(i32, i32), u64> {
        let mut known = BTreeMap::new();
        let level = LEVEL_MM * self.scale();
        let Some(start) = self.water_beside(from) else { return known };
        known.insert(start, 0);
        // Each with how far it is and the lowest level on the way there, or the highest against the stream.
        let mut open = VecDeque::from([(start, 0, if up { i32::MIN } else { i32::MAX })]);
        while let Some((here, far, edge)) = open.pop_front() {
            let next_far = far + self.river_grid() as u64;
            let Some(now) = self.river_level(here).filter(|_| known.len() < MOST_LOOKED) else { continue };
            let edge = if up { edge.max(now) } else { edge.min(now) };
            if next_far > most {
                continue;
            }
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let next = (here.0 + dx, here.1 + dz);
                let goes = self.river_level(next).is_some_and(|l| {
                    if up {
                        l >= edge.saturating_sub(level)
                    } else {
                        l <= edge.saturating_add(level)
                    }
                });
                if goes && !known.contains_key(&next) {
                    known.insert(next, next_far);
                    open.push_back((next, next_far, edge));
                }
            }
        }
        known
    }

    /// How high the river beside this place stands, and how far along it the water first gets lower, or
    /// `u64::MAX` where it never does. Of two places on water of one level, the one with more of it left is
    /// upstream.
    pub fn water_fall(&self, from: Pos) -> Option<(i32, u64)> {
        let level = self.river_level(self.water_beside(from)?)?;
        let lower = |p| self.river_level(p).is_some_and(|l| l < level.saturating_sub(LEVEL_MM * self.scale()));
        let far =
            self.down_river(from, lower).map_or(u64::MAX, |way| (way.len() as u64 - 1) * self.river_grid() as u64);
        Some((level, far))
    }

    /// Whether two levels of a river are one, as `down_river` sees them.
    pub fn same_level(&self, a: i32, b: i32) -> bool {
        a.abs_diff(b) <= (LEVEL_MM * self.scale()) as u32
    }

    /// The way of the water from the river beside this place to the first point that `ends` it, over neighbouring
    /// points of the grid. Water runs level or down, never up. Always the same for the same land.
    pub fn down_river(&self, from: Pos, ends: impl Fn((i32, i32)) -> bool) -> Option<Vec<(i32, i32)>> {
        // The nearest water, so that a place between two streams always means the same one.
        let (x, z) = self.river_point(from);
        let start = self.river_points(from).filter(|s| self.river_level(*s).is_some());
        let start = start.min_by_key(|s| ((s.0 - x).abs() + (s.1 - z).abs(), *s))?;
        // Each known point with the one before it.
        let mut known = BTreeMap::from([(start, start)]);
        let mut open = VecDeque::from([(start, i32::MAX)]);
        while let Some((here, lowest)) = open.pop_front() {
            if ends(here) {
                let before = |p: &(i32, i32)| known.get(p).copied().filter(|b| b != p);
                let mut way: Vec<_> = std::iter::successors(Some(here), before).collect();
                way.reverse();
                return Some(way);
            }
            let Some(now) = self.river_level(here).filter(|_| known.len() < MOST_LOOKED) else { continue };
            let lowest = lowest.min(now);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let next = (here.0 + dx, here.1 + dz);
                let down = self.river_level(next).is_some_and(|l| l <= lowest.saturating_add(LEVEL_MM * self.scale()));
                if down && !known.contains_key(&next) {
                    known.insert(next, here);
                    open.push_back((next, lowest));
                }
            }
        }
        None
    }

    /// The veins of the land, without those of the mines under it.
    pub fn surface_deposits(&self) -> impl Iterator<Item = (DepositId, &OrePlace)> {
        self.deposits().filter(|(_, d)| self.storey(d.pos) == 0)
    }

    pub fn deposits(&self) -> impl Iterator<Item = (DepositId, &OrePlace)> {
        (0u16..).map(DepositId).zip(&self.deposits)
    }

    /// Does a water wheel that fills this space turn? The water in its middle reaches above
    /// its floor, and its axle stays dry.
    pub fn turns_a_wheel(&self, space: &Box3) -> bool {
        let half = |low: i32, high: i32| low + (high - low) / 2;
        let water = self.pack.land.water(half(space.low.x, space.high.x), half(space.low.z, space.high.z));
        water.is_some_and(|w| space.low.y < w && w < half(space.low.y, space.high.y))
    }

    /// Where the house of the great clock stands: on the ground at the town. None on a map
    /// without a town, such as a ruin of an expedition.
    pub fn great_clock(&self) -> Option<Pos> {
        let town = self.pack.places.iter().find(|p| p.kind == "town")?;
        Some(self.pack.land.on_ground(town.x, town.z))
    }

    /// The old foundations of that house, which stand from the start and stop a body. The
    /// pictures of `great_clock_*` (unreal/Make/factory_parts/clock.py) are made to these.
    pub fn great_clock_foundations(&self) -> Option<Box3> {
        let at = self.great_clock()?;
        let of = |mm: i32| mm * self.scale();
        let (x, z) = (of(CLOCK_HALF_MM.0), of(CLOCK_HALF_MM.1));
        let low = Pos::new(at.x - x, at.y - of(CLOCK_ROOT_MM), at.z - z);
        Some(Box3 { low, high: Pos::new(at.x + x, at.y + of(CLOCK_PLINTH_MM), at.z + z) })
    }

    /// How many teams can begin here.
    pub fn starts(&self) -> u16 {
        self.pack.starts.len() as u16
    }

    /// Where new players of a team appear, on the ground. Teams beyond the last start
    /// share them in turn.
    pub fn start(&self, team: TeamId) -> Pos {
        let starts = &self.pack.starts;
        let site = starts.get(usize::from(team.0) % starts.len().max(1));
        site.map_or(self.pack.land.on_ground(0, 0), |&s| {
            let s = &self.pack.sites[usize::from(s)];
            self.pack.land.on_ground(s.x, s.z)
        })
    }
}

/// Boards this thick keep feet out of the marsh: the small ones of a builder, too, so this is in steps.
const BOARD_MM: i32 = 60;

impl Ground for Map {
    fn scale(&self) -> i32 {
        self.pack.land.scale()
    }
    fn height(&self, x: i32, z: i32) -> i32 {
        self.pack.land.height(x, z)
    }
    fn inside(&self, x: i32, z: i32) -> bool {
        self.pack.land.inside(x, z)
    }
    fn water(&self, x: i32, z: i32) -> Option<i32> {
        self.pack.land.water(x, z)
    }
    fn soft(&self, at: Pos) -> bool {
        let up = at.y.saturating_sub(self.height(at.x, at.z));
        // Where a team begins the ground is drained and trodden, so that no start is a slower one.
        let trodden = |s: &Site| {
            let far = u128::from(s.radius_m) * 1000;
            Pos::new(s.x, 0, s.z).distance2(Pos::new(at.x, 0, at.z)) <= far * far
        };
        self.pack.land.ground(at.x, at.z) == Kind::Marsh
            && (-BOARD_MM..BOARD_MM).contains(&up)
            && !self.pack.starts.iter().any(|&s| trodden(&self.pack.sites[usize::from(s)]))
    }
    fn taken(&self, area: &Box3) -> bool {
        let mut rock = false;
        self.rock.solids(area, &mut |_| rock = true);
        // On a part that bears buildings one may stand, a little sunk in, but not go through it.
        let within = |b: &Box3| b.overlaps(area) && b.high.y > area.low.y.saturating_add(ON_TOP_MM);
        rock || self.ledges.iter().any(within) || self.great_clock_foundations().is_some_and(|h| h.overlaps(area))
    }
    fn floor(&self, at: Pos) -> i32 {
        match mine::level_of(&self.mines, &self.pack.land, at) {
            Some((mine, level)) => mine.floor_of(level),
            None => self.height(at.x, at.z),
        }
    }
    fn bearing(&self, at: Pos) -> i32 {
        let on = |b: &&Box3| {
            let over = |v, low, high| (low..=high).contains(&v);
            over(at.x, b.low.x, b.high.x) && over(at.z, b.low.z, b.high.z) && at.y >= b.high.y.saturating_sub(ON_TOP_MM)
        };
        self.ledges.iter().filter(on).map(|b| b.high.y).fold(self.floor(at), i32::max)
    }
    fn spring(&self, at: Pos, [far, high]: [i32; 2]) -> bool {
        let near = |a: i32, b: i32, most: i32| a.abs_diff(b) <= most as u32;
        self.springs.iter().any(|s| near(s.x, at.x, far) && near(s.z, at.z, far) && near(s.y, at.y, high))
    }
    fn storey(&self, at: Pos) -> u8 {
        mine::level_of(&self.mines, &self.pack.land, at).map_or(0, |(_, level)| level)
    }
    fn hollow(&self, space: &Box3) -> bool {
        self.mines.iter().any(|m| m.hollow(space))
    }
    fn shaft(&self, at: Pos) -> Option<Pos> {
        let near = |m: &Mine| Some(m.shaft_at(at.y)).filter(|s| s.distance(at) <= SHAFT_REACH_MM);
        self.mines.iter().find_map(near)
    }
}

/// Trees and rocks, then buildings that stand from the start.
impl Solids for Map {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.pack.land.solids(area, each);
        self.stands_from_the_start(area, each);
    }
}

impl Map {
    fn stands_from_the_start(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.pack.blocks.solids(area, each);
        self.rock.solids(area, each);
        self.deep.solids(area, each);
        if let Some(house) = self.great_clock_foundations().filter(|h| h.overlaps(area)) {
            each(&house);
        }
    }
}

/// The feet of the trees and rocks that are down just now: x, y and z.
pub type Felled = BTreeSet<(i32, i32, i32)>;

/// The solid things of a map without those that were felled. The map itself never changes, so
/// that worlds can share one.
#[derive(Clone, Copy)]
pub struct Cleared<'a> {
    pub map: &'a Map,
    pub felled: &'a Felled,
}

impl Solids for Cleared<'_> {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.map.land().standing(area, &mut |_, foot, solid| {
            if !self.felled.contains(&(foot.x, foot.y, foot.z)) {
                each(solid);
            }
        });
        self.map.stands_from_the_start(area, each);
    }
}
