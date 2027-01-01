//! What stands around a machine: walls and a roof make a hall, and it gives light, air and calm. docs/plan/HALLS.md.
//!
//! The floor around the machine is filled out in squares of half a metre until walls stop it, and again on every storey
//! up to the roof. The walls that stopped it and the roof above are the shell. Each square metre of the shell gives what
//! its piece gives; how large its share is says how strong the light, the air and the calm are.

use crate::{Building, Shape, Solid};
use ff_api::{Box3, BuildKind, EntityId};
use ff_base::Pos;
use ff_content::{Content, Guild, Hall, MachineId, HALL_MOST};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// The squares of the floor.
pub const SQUARE_MM: i32 = 500;
/// The room is looked at this high above the floor, and again each storey higher.
const EYE_MM: i32 = 1200;
const STOREY_MM: i32 = 4000;
const MOST_STOREYS: i32 = 10;
/// Machines whose floors differ by no more stand in one hall.
const LEVEL_MM: u32 = 1000;
/// Flatter than this it is a floor: a hole for a lift in it is no hole in the roof.
const FLAT_MM: i32 = 500;
/// The pieces of a roof are four metres wide, so around a machine that reaches through it this much may stay open.
const THROUGH_MM: i32 = 2000;
/// While a room is open, the walls that stand this near are told.
const NEAR_MM: u64 = 24_000;
/// No hall is wider, whatever the content says.
const WIDEST_MM: i64 = 64_000;
/// Two walls that stop further from each other have nothing to do with each other: that is five squares.
const OPENING_MM: u64 = 20_000;
const NOBODY: u32 = u32::MAX;

/// A wall that stopped the floor.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HallWall {
    pub entity: EntityId,
    pub space: Box3,
    /// How much light, air and calm it gives here, in percent. A window onto a wall gives no light.
    pub gives: [u8; 3],
}

/// The room around a machine.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct HallView {
    /// What the machine gets. Nothing while it isn't closed.
    pub hall: Hall,
    /// The first place without a roof that somebody comes to who walks out. `None`: it is closed all round.
    pub gap: Option<Pos>,
    /// How much of the shell gives light, air and calm, in percent. Known as soon as the walls are closed, and with
    /// it what they will give once the roof is.
    pub shares: [u8; 3],
    pub promises: Hall,
    /// How much of the floor lies under a roof, in percent; 0 while the walls are open.
    pub roof_pct: u8,
    /// All machines that work here are of this guild's craft.
    pub kin: Option<Guild>,
    /// The machines with their floor at the same height, which get the same, in rising order.
    pub machines: Vec<EntityId>,
    /// Everything of a machine's kind that stands in the room, stores and the like too.
    pub inside: Vec<EntityId>,
    /// The squares of the floor, by x and z in [`SQUARE_MM`], in rising order; none while the walls are open.
    pub floor: Vec<(i32, i32)>,
    /// Those that no roof lies over, in rising order.
    pub bare: Vec<(i32, i32)>,
    /// All that stopped the floor. While it is open: those close by.
    pub walls: Vec<HallWall>,
}

impl HallView {
    /// Where the walls on the floor of the room stop and don't go on: each time the two ends of what is missing, the
    /// shortest first. A wall more between them closes it.
    pub fn openings(&self) -> Vec<(Pos, Pos)> {
        let mut ends: BTreeMap<(i32, i32), (u32, Pos)> = BTreeMap::new();
        let low = self.walls.iter().map(|w| w.space.low.y).min().unwrap_or(0);
        for Box3 { low: a, high: b } in self.walls.iter().map(|w| w.space).filter(|s| s.low.y < low + EYE_MM) {
            let middle = Pos::new(a.x + (b.x - a.x) / 2, low, a.z + (b.z - a.z) / 2);
            let along = b.x - a.x >= b.z - a.z;
            let at = |end: i32| if along { Pos::new(end, low, middle.z) } else { Pos::new(middle.x, low, end) };
            for end in if along { [a.x, b.x] } else { [a.z, b.z] }.map(at) {
                // Walls of any thickness meet on the same line.
                let near = |v: i32| (v + SQUARE_MM / 2).div_euclid(SQUARE_MM);
                ends.entry((near(end.x), near(end.z))).or_insert((0, end)).0 += 1;
            }
        }
        let loose: Vec<Pos> = ends.into_values().filter(|(walls, _)| *walls == 1).map(|(_, end)| end).collect();
        let pairs = loose.iter().enumerate().flat_map(|(n, a)| loose.iter().skip(n + 1).map(move |b| (*a, *b)));
        let mut pairs: Vec<(u64, Pos, Pos)> = pairs.map(|(a, b)| (a.distance(b), a, b)).collect();
        pairs.retain(|(long, ..)| *long <= OPENING_MM);
        pairs.sort_unstable();
        let mut used = BTreeSet::new();
        pairs.retain(|(_, a, b)| !used.contains(a) && !used.contains(b) && used.insert(*a) && used.insert(*b));
        pairs.into_iter().map(|(_, a, b)| (a, b)).collect()
    }
}

/// Something that walls or covers.
struct Piece<'a> {
    entity: EntityId,
    solid: &'a Solid,
    gives: [u8; 3],
    covers: bool,
}

impl Piece<'_> {
    /// What stops the wind, and keeps the rain out.
    fn boxes(&self) -> impl Iterator<Item = &Box3> {
        let whole = !self.covers || self.solid.whole.high.y - self.solid.whole.low.y <= FLAT_MM;
        let parts = (!whole).then(|| self.solid.parts_when(false));
        let whole = whole.then_some(&self.solid.whole);
        whole.into_iter().chain(parts.into_iter().flatten())
    }
}

/// A square map around a machine.
struct Map {
    /// Square of its corner, and how many squares it is wide.
    corner: (i32, i32),
    wide: i32,
}

impl Map {
    fn at(&self, x: i32, z: i32) -> Option<usize> {
        let (i, k) = (x - self.corner.0, z - self.corner.1);
        let inside = (0..self.wide).contains(&i) && (0..self.wide).contains(&k);
        inside.then_some((k * self.wide + i) as usize)
    }

    fn square(&self, at: usize) -> (i32, i32) {
        let at = at as i32;
        (self.corner.0 + at % self.wide, self.corner.1 + at / self.wide)
    }

    fn new<T: Clone>(&self, value: T) -> Vec<T> {
        vec![value; (self.wide * self.wide) as usize]
    }

    /// The squares that a box reaches into, or only those whose middle it covers.
    fn under(&self, b: &Box3, middles: bool) -> impl Iterator<Item = usize> + '_ {
        let half = if middles { SQUARE_MM / 2 } else { 0 };
        // A box that begins right at the middle covers it: the steps of a roof are half a square deep.
        let first = |low: i32| (low + half - i32::from(middles)).div_euclid(SQUARE_MM);
        let last = |high: i32| (high - half - 1).div_euclid(SQUARE_MM);
        let within = |v: i32, corner: i32| v.clamp(corner - 1, corner + self.wide);
        let x = within(first(b.low.x), self.corner.0)..=within(last(b.high.x), self.corner.0);
        let z = within(first(b.low.z), self.corner.1)..=within(last(b.high.z), self.corner.1);
        z.flat_map(move |k| x.clone().filter_map(move |i| self.at(i, k)))
    }
}

/// The lowest thing above each square, and of which piece it is.
struct Cover {
    bottom: Vec<i32>,
    piece: Vec<u32>,
}

impl Building {
    /// The room around a machine; `None` for everything that belongs outdoors.
    pub fn hall(&self, content: &Content, entity: EntityId) -> Option<HallView> {
        let (id, pos) = self.machine_at(entity)?;
        content.machine(id).filter(|m| m.hall != [0; 3])?;
        self.room_from(content, pos, &self.solid(entity)?)
    }

    /// The room around somebody who stands here.
    pub fn hall_at(&self, content: &Content, feet: Pos) -> HallView {
        let body = Box3::standing(feet, Pos::new(SQUARE_MM, SQUARE_MM, SQUARE_MM), 0);
        self.room_from(content, feet, &body).unwrap_or_default()
    }

    /// The room on the floor at the height of `pos`, filled out from what stands on `from`.
    fn room_from(&self, content: &Content, pos: Pos, from: &Box3) -> Option<HallView> {
        let number = |id: &str, else_: i64| content.balance.get(id).copied().unwrap_or(else_);
        let widest = (number("hall_widest_metres", 60) * 1000).clamp(0, WIDEST_MM) as i32 / SQUARE_MM;

        let middle = (pos.x.div_euclid(SQUARE_MM), pos.z.div_euclid(SQUARE_MM));
        let map = Map { corner: (middle.0 - widest - 1, middle.1 - widest - 1), wide: 2 * widest + 3 };
        let reach = (widest + 1) * SQUARE_MM;
        let area = Box3 {
            low: pos.plus(Pos::new(-reach, -(LEVEL_MM as i32), -reach)),
            high: pos.plus(Pos::new(reach, MOST_STOREYS * STOREY_MM, reach)),
        };
        let (pieces, machines) = self.all_in(content, &area, pos.y);

        let mut view = HallView::default();
        let footprint = |e: EntityId| self.all.get(&e).and_then(|s| s.solid.as_ref()).map(|s| s.whole);
        let mut seeds: Vec<usize> = map.under(from, false).collect();
        // The columns that belong to the room so far, and of the roof: which pieces, how many squares, how many bare.
        let mut room = map.new(false);
        let (mut roof, mut covered, mut bare) = (BTreeSet::new(), [0u64; 4], 0u64);
        let mut first_bare = None;
        // Where a tall machine reaches through the roof, which no piece of it can close.
        let mut through = map.new(false);
        let mut sides: BTreeMap<u32, Side> = BTreeMap::new();
        for storey in 0..MOST_STOREYS {
            let y = pos.y.saturating_add(EYE_MM + storey * STOREY_MM);
            let shut = shut(&map, &pieces, y);
            seeds.retain(|at| shut[*at] == NOBODY);
            if seeds.is_empty() {
                break;
            }
            let cover = cover(&map, &pieces, y);
            let (reached, there, out) = fill(&map, &seeds, &shut, widest);
            if storey == 0 {
                let lowest = reached.iter().map(|at| cover.bottom[*at]).min().unwrap_or(i32::MAX);
                for mut space in machines.iter().filter_map(|(e, ..)| footprint(*e)).filter(|s| s.high.y > lowest) {
                    (space.low.x, space.low.z) = (space.low.x - THROUGH_MM, space.low.z - THROUGH_MM);
                    (space.high.x, space.high.z) = (space.high.x + THROUGH_MM, space.high.z + THROUGH_MM);
                    map.under(&space, true).for_each(|at| through[at] = true);
                }
            }
            let is_bare = |at: usize| cover.piece[at] == NOBODY && !through[at];
            if out {
                let at = reached.iter().copied().find(|at| is_bare(*at)).or(reached.last().copied())?;
                view.gap = Some(middle_of(&map, at, y));
                if storey == 0 {
                    walls_of(&map, &pieces, y, &there, &shut, &mut sides);
                    let near = |w: &HallWall| w.space.distance(pos) <= NEAR_MM;
                    view.walls =
                        sides.iter().filter_map(|(n, side)| side.wall(pieces.get(*n as usize)?)).filter(near).collect();
                }
                return Some(view);
            }
            for at in &reached {
                let new = !std::mem::replace(&mut room[*at], true);
                let piece = cover.piece[*at];
                if new && is_bare(*at) {
                    view.bare.push(map.square(*at));
                    first_bare = first_bare.or(Some((*at, y)));
                    bare += 1;
                } else if let (true, Some(p)) = (new, pieces.get(piece as usize)) {
                    roof.insert(piece);
                    covered[3] += 1;
                    covered.iter_mut().zip(p.gives).for_each(|(sum, pct)| *sum += u64::from(pct));
                }
            }
            if storey == 0 {
                view.floor = reached.iter().map(|at| map.square(*at)).collect();
                view.floor.sort_unstable();
            }
            walls_of(&map, &pieces, y, &there, &shut, &mut sides);
            seeds = reached.into_iter().filter(|at| cover.bottom[*at] > y + STOREY_MM).collect();
            seeds.retain(|at| cover.piece[*at] != NOBODY);
        }

        // Each square of the roof counts once, and each stretch of wall for the storey that it closes.
        const PER_STRETCH: u64 = (STOREY_MM / SQUARE_MM) as u64;
        let mut sums = covered;
        for (piece, side) in sides.iter().filter(|(n, side)| !roof.contains(n) && !side.is_inside()) {
            let [light, air, calm] = pieces.get(*piece as usize)?.gives.map(u64::from);
            let (all, open) = (u64::from(side.all) * PER_STRETCH, u64::from(side.open) * PER_STRETCH);
            for (sum, more) in sums.iter_mut().zip([light * open, air * open, calm * all, all]) {
                *sum += more;
            }
        }
        view.walls = walls(&pieces, &sides, &roof).collect();
        view.bare.sort_unstable();
        let squares = covered[3] + bare;
        view.roof_pct = (covered[3] * 100 / squares.max(1)) as u8;
        if bare * 100 > squares * (100 - number("hall_roof_pct", 90).clamp(0, 100) as u64) {
            view.gap = first_bare.map(|(at, y)| middle_of(&map, at, y));
        }

        let shell = (sums[3] + bare).max(1);
        view.shares = [sums[0], sums[1], sums[2]].map(|s| (s / shell).min(100) as u8);
        let mut steps = [0; 3];
        for ((step, quality), share) in steps.iter_mut().zip(&content.halls).zip(view.shares) {
            *step = quality.from_pct.iter().filter(|from| **from <= share).count() as u8;
        }
        let within = |(_, _, p): &&(EntityId, MachineId, Pos)| {
            view.floor.binary_search(&(p.x.div_euclid(SQUARE_MM), p.z.div_euclid(SQUARE_MM))).is_ok()
        };
        let mut here: Vec<_> = machines.iter().filter(within).collect();
        view.inside = here.iter().map(|m| m.0).collect();
        here.retain(|(_, id, _)| content.machine(*id).is_some_and(|m| m.hall != [0; 3]));
        view.kin = kin(content, here.iter().map(|m| m.1), number("hall_kin_machines", 3));
        if view.kin.is_some() {
            // The first of the strongest, if there are several.
            let most = steps.iter().copied().max().unwrap_or(0);
            if let Some(step) = steps.iter_mut().find(|s| **s == most && most > 0) {
                *step = (most + 1).min(HALL_MOST);
            }
        }
        view.promises = Hall::new(steps)?;
        if view.gap.is_none() {
            view.hall = view.promises;
        }
        view.machines = here.iter().filter(|m| m.2.y == pos.y).map(|m| m.0).collect();
        Some(view)
    }

    /// Whether this is a part of halls: walls, doors, roofs and floors are.
    pub fn is_hall_piece(&self, content: &Content, entity: EntityId) -> bool {
        self.get(entity).is_some_and(|b| hall_piece(content, &b.shape))
    }

    fn machine_at(&self, entity: EntityId) -> Option<(MachineId, Pos)> {
        match self.get(entity)?.shape {
            Shape::Block { kind: BuildKind::Machine { id }, pos, .. } => Some((id, pos)),
            _ => None,
        }
    }

    /// The whole pieces in an area, and the machines whose floor is at the height of `floor`, by their ids.
    fn all_in(&self, content: &Content, area: &Box3, floor: i32) -> (Vec<Piece<'_>>, Vec<(EntityId, MachineId, Pos)>) {
        let (mut pieces, mut machines) = (vec![], vec![]);
        for (entity, _) in self.grid.overlapping(area) {
            let Some(crate::Standing { built, solid: Some(solid), .. }) = self.all.get(&entity) else { continue };
            match &built.shape {
                Shape::Block { kind: BuildKind::Structure { id }, .. } if !solid.broken => {
                    let Some(s) = content.structure(*id) else { continue };
                    if let Some(gives) = s.hall {
                        pieces.push(Piece { entity, solid, gives, covers: s.covers });
                    }
                }
                Shape::Block { kind: BuildKind::Machine { id }, pos, .. } if pos.y.abs_diff(floor) <= LEVEL_MM => {
                    machines.push((entity, *id, *pos));
                }
                _ => {}
            }
        }
        (pieces, machines)
    }
}

/// Whether this is a part of halls.
pub fn hall_piece(content: &Content, shape: &Shape) -> bool {
    let Shape::Block { kind: BuildKind::Structure { id }, .. } = shape else { return false };
    content.structure(*id).is_some_and(|s| s.hall.is_some())
}

fn middle_of(map: &Map, at: usize, y: i32) -> Pos {
    let (x, z) = map.square(at);
    Pos::new(x * SQUARE_MM + SQUARE_MM / 2, y, z * SQUARE_MM + SQUARE_MM / 2)
}

/// Which piece fills each square at this height.
fn shut(map: &Map, pieces: &[Piece], y: i32) -> Vec<u32> {
    let mut shut = map.new(NOBODY);
    for (piece, n) in pieces.iter().zip(0..) {
        for b in piece.boxes().filter(|b| b.low.y <= y && y < b.high.y) {
            map.under(b, false).for_each(|at| shut[at] = n);
        }
    }
    shut
}

fn cover(map: &Map, pieces: &[Piece], y: i32) -> Cover {
    let mut cover = Cover { bottom: map.new(i32::MAX), piece: map.new(NOBODY) };
    for (piece, n) in pieces.iter().zip(0..).filter(|(p, _)| p.covers) {
        for b in piece.boxes().filter(|b| b.low.y > y) {
            for at in map.under(b, true) {
                if b.low.y < cover.bottom[at] {
                    (cover.bottom[at], cover.piece[at]) = (b.low.y, n);
                }
            }
        }
    }
    cover
}

/// All squares that somebody gets to from these, the nearest first, the same as a map, and whether that leads out of
/// any hall.
fn fill(map: &Map, seeds: &[usize], shut: &[u32], widest: i32) -> (Vec<usize>, Vec<bool>, bool) {
    let mut there = map.new(false);
    let mut next: VecDeque<usize> = seeds.iter().copied().collect();
    next.iter().for_each(|at| there[*at] = true);
    let mut reached = Vec::new();
    let (mut low, mut high) = ((i32::MAX, i32::MAX), (i32::MIN, i32::MIN));
    while let Some(at) = next.pop_front() {
        reached.push(at);
        let (x, z) = map.square(at);
        (low, high) = ((low.0.min(x), low.1.min(z)), (high.0.max(x), high.1.max(z)));
        if (high.0 - low.0).max(high.1 - low.1) >= widest {
            return (reached, there, true);
        }
        for (x, z) in [(x + 1, z), (x, z + 1), (x - 1, z), (x, z - 1)] {
            let Some(to) = map.at(x, z) else { return (reached, there, true) };
            if !there[to] && shut[to] == NOBODY {
                there[to] = true;
                next.push_back(to);
            }
        }
    }
    (reached, there, false)
}

/// The walls of a room. What touches it on both sides stands in the middle of it, and the slope of a roof is roof
/// already.
fn walls<'a>(
    pieces: &'a [Piece],
    sides: &'a BTreeMap<u32, Side>,
    roof: &'a BTreeSet<u32>,
) -> impl Iterator<Item = HallWall> + 'a {
    let walls = sides.iter().filter(|(n, side)| !roof.contains(n) && !side.is_inside());
    walls.filter_map(|(n, side)| side.wall(pieces.get(*n as usize)?))
}

/// How many squares of the room a wall stops, on its two faces.
#[derive(Clone, Copy, Default)]
struct Side {
    faces: [u32; 2],
    all: u32,
    /// Those behind which there is no other wall.
    open: u32,
}

impl Side {
    fn is_inside(&self) -> bool {
        self.faces[0] > 0 && self.faces[1] > 0
    }

    fn wall(&self, p: &Piece) -> Option<HallWall> {
        let gives = if self.open * 2 >= self.all { p.gives } else { [0, 0, p.gives[2]] };
        Some(HallWall { entity: p.entity, space: p.solid.whole, gives })
    }
}

fn walls_of(map: &Map, pieces: &[Piece], y: i32, there: &[bool], shut: &[u32], sides: &mut BTreeMap<u32, Side>) {
    let square = |mm: i32| mm.div_euclid(SQUARE_MM);
    for (piece, n) in pieces.iter().zip(0..) {
        for b in piece.boxes().filter(|b| b.low.y <= y && y < b.high.y) {
            let (x, z) = ((square(b.low.x), square(b.high.x - 1)), (square(b.low.z), square(b.high.z - 1)));
            let (deep, long) = (b.high.x - b.low.x, b.high.z - b.low.z);
            let mut side = Side::default();
            // The square before a face, and the one behind the other face.
            let mut look = |face: usize, before: (i32, i32), behind: (i32, i32)| {
                if map.at(before.0, before.1).is_some_and(|at| there[at]) {
                    side.faces[face] += 1;
                    side.all += 1;
                    side.open += u32::from(map.at(behind.0, behind.1).is_none_or(|at| shut[at] == NOBODY));
                }
            };
            if deep <= long {
                for k in z.0..=z.1 {
                    look(0, (x.0 - 1, k), (x.1 + 1, k));
                    look(1, (x.1 + 1, k), (x.0 - 1, k));
                }
            }
            if long <= deep {
                for i in x.0..=x.1 {
                    look(0, (i, z.0 - 1), (i, z.1 + 1));
                    look(1, (i, z.1 + 1), (i, z.0 - 1));
                }
            }
            if side.all > 0 {
                let sum = sides.entry(n).or_default();
                (sum.faces[0], sum.faces[1]) = (sum.faces[0] + side.faces[0], sum.faces[1] + side.faces[1]);
                (sum.all, sum.open) = (sum.all + side.all, sum.open + side.open);
            }
        }
    }
}

/// The guild whose craft all machines here are, if there are enough of them.
fn kin(content: &Content, machines: impl Iterator<Item = MachineId> + Clone, from: i64) -> Option<Guild> {
    if (machines.clone().count() as i64) < from.max(1) {
        return None;
    }
    let mut guilds = content.guilds.iter().filter(|g| !g.every_machine);
    guilds.find(|g| machines.clone().all(|m| g.has_machine(m))).map(|g| g.guild)
}
