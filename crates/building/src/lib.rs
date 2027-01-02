//! Placement, collision of buildings and walls. What walls eat is in the raids crate.
//!
//! Building happens in two halves: `plan_*` checks everything and says what it costs,
//! `commit` carries out a plan and can't fail. Between the two the world takes the
//! payment, so a wall is either paid and standing or neither.

mod cover;
mod footing;
mod grid;
mod line;
mod marks;
mod outline;
mod patch;
mod record;
mod ways;
mod workshop;

pub use cover::{Cover, NoCover, Woven};
use ff_api::{Box3, BuildKind, EntityId, Ground, PortRef, Refusal, SiteId, Solids, TeamId};
use ff_base::{Bad, Pos, Reader, Wire};
use ff_content::{Amounts, Content, Flow, MachineId, Port, PortKind, Transport, TransportId, TransportKind};
pub use footing::{Foot, Steep};
use grid::Grid;
pub use marks::MARK_M;
pub use outline::{is_heavy, is_raised, outline_space, outlines_clash, still_missing};
pub use patch::Patch;
use patch::Patches;
use record::Record;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, PoisonError};
pub use ways::Kind;
pub use workshop::{claims_at, Square, Workshop, SQUARE_MM};

/// A floor may hang this far above the land (starting value).
const MOST_ABOVE_MM: i64 = 3000;
/// The land may rise this far above a floor (starting value).
const MOST_UNDER_MM: i64 = 500;
/// Highest floor above the land.
const HIGHEST_MM: i64 = 200_000;
/// Nothing stands farther from the middle of the world, so that sums always fit.
const FARTHEST_MM: i32 = 200_000_000;
/// Most points between the two ports of a line.
const MOST_VIA: usize = 60;
/// For lines whose content names no longest length (shafts today; starting value).
const LONGEST_LINE_MM: u64 = 200_000;
/// No honest line is longer, even when a newer content has moved the ports of its ends.
const LONGEST_KEPT_MM: u64 = 1_000_000;
/// The land under a floor is looked at every so far.
const LAND_MM: usize = 2000;
/// This close to its port a line may touch the block it hangs on.
const NEAR_PORT_MM: u64 = 1500;

/// A cellar needs a floor this broad, and no higher above the land than that.
const CELLAR_MM: i32 = 3000;
const CELLAR_ABOVE_MM: i64 = 1000;

/// Something built, as others may see it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Shape {
    Block {
        kind: BuildKind,
        pos: Pos,
        turn: u8,
    },
    /// Belt, lift or shaft: all its points, from the first port to the second.
    Line {
        kind: TransportId,
        from: PortRef,
        to: PortRef,
        points: Vec<Pos>,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Built {
    pub team: TeamId,
    pub site: SiteId,
    pub shape: Shape,
}

/// A checked wish. Valid only until the next change to the buildings.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Plan {
    pub cost: Amounts,
    pub built: Built,
    /// Length of a line in millimetres, 0 for blocks.
    pub length_mm: u32,
    /// How fast a belt moves, in millimetres a second; 0 for everything else.
    carries: u32,
    solid: Option<Solid>,
}

/// The space a block takes.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Solid {
    /// All of it. No two blocks share any.
    whole: Box3,
    /// What stops bodies and lines, if that is less, as with stairs and doorways.
    parts: Vec<Box3>,
    /// What stops them besides that while the door is shut.
    leaf: Option<Box3>,
    /// New doors are open.
    shut: bool,
    /// Raiders have broken through: a wall stops nobody until it stands again, and of a door
    /// only the frame does.
    broken: bool,
    climb: bool,
}

impl Solid {
    /// Where people go through, as deep as the whole frame.
    fn opening(&self) -> Option<Box3> {
        let (leaf, whole) = (self.leaf?, &self.whole);
        let mut all = leaf;
        if leaf.high.x - leaf.low.x < leaf.high.z - leaf.low.z {
            (all.low.x, all.high.x) = (whole.low.x, whole.high.x);
        } else {
            (all.low.z, all.high.z) = (whole.low.z, whole.high.z);
        }
        Some(all)
    }

    fn parts(&self) -> impl Iterator<Item = &Box3> {
        self.parts_when(self.broken)
    }

    fn parts_when(&self, broken: bool) -> impl Iterator<Item = &Box3> {
        let parts = if self.parts.is_empty() { std::slice::from_ref(&self.whole) } else { &self.parts };
        let leaf = self.leaf.as_ref();
        // Of a broken door the frame stays, so it is the same as an open one.
        let parts = parts.iter().filter(move |_| !broken || leaf.is_some());
        parts.chain(leaf.filter(move |_| self.shut && !broken))
    }
}

/// What `plan_onto_belt` found: the junction, the belt that gives way, the ports of the
/// junction that the halves use, and the halves.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Split {
    pub block: Plan,
    pub belt: EntityId,
    pub sides: [u8; 2],
    pub halves: [Plan; 2],
}

#[derive(Clone)]
struct Standing {
    built: Built,
    solid: Option<Solid>,
    /// Of a belt, as in `Plan`; kept, because the players' steps know no content.
    carries: u32,
}

#[derive(Clone)]
pub struct Building {
    all: BTreeMap<EntityId, Standing>,
    /// Computed from `all`: where the blocks and the lines are, and which lines hang on
    /// each block.
    grid: Grid,
    line_grid: Grid,
    patches: Patches,
    lines: BTreeMap<EntityId, BTreeSet<EntityId>>,
    /// Computed from `all`: what each team has of each kind.
    kinds: BTreeMap<(Kind, TeamId), BTreeSet<EntityId>>,
    /// Computed from `all`: where each team has something standing.
    marks: marks::Marks,
    written: Written,
}

/// So many ids share a piece of the written form.
const PIECE_IDS: u32 = 1024;

/// The written form of `all`, in pieces. The server asks for the whole state once a second,
/// and writing every thing anew costs more than a tick has left in a large factory. A piece
/// is written again only after something in it changed: whatever changes what `write` gives
/// has to drop it.
#[derive(Default)]
struct Written(Mutex<BTreeMap<u32, Vec<u8>>>);

/// A copy writes its own.
impl Clone for Written {
    fn clone(&self) -> Self {
        Self::default()
    }
}

impl Written {
    fn drop_piece(&mut self, entity: EntityId) {
        self.0.get_mut().unwrap_or_else(PoisonError::into_inner).remove(&(entity.0 / PIECE_IDS));
    }
}

/// Size, cost and ports of a block. Refused for what isn't one.
fn block<'a>(content: &'a Content, kind: &BuildKind) -> Result<(Pos, &'a Amounts, &'a [Port]), Refusal> {
    let unknown = Refusal::NoSuchThing {};
    match kind {
        BuildKind::Machine { id } => {
            content.machine(*id).map(|m| (m.size, &m.build_cost, m.ports.as_slice())).ok_or(unknown)
        }
        BuildKind::Structure { id } => {
            content.structure(*id).map(|s| (s.size, &s.build_cost, [].as_slice())).ok_or(unknown)
        }
        BuildKind::Vehicle { .. } => Err(Refusal::NotPossibleHere {}),
        BuildKind::Junction { id } => {
            let t = content.transport(*id).ok_or(unknown)?;
            if !t.kind.is_junction() {
                return Err(Refusal::NotPossibleHere {});
            }
            Ok((t.size, &t.build_cost, t.ports.as_slice()))
        }
    }
}

fn solid(content: &Content, kind: &BuildKind, pos: Pos, size: Pos, turn: u8) -> Solid {
    let structure = match kind {
        BuildKind::Structure { id } => content.structure(*id),
        _ => None,
    };
    let turned = |&(low, high): &(Pos, Pos)| {
        let (a, b) = (pos.plus(low.quarter_turns(turn)), pos.plus(high.quarter_turns(turn)));
        Box3 { low: Pos::new(a.x.min(b.x), a.y, a.z.min(b.z)), high: Pos::new(a.x.max(b.x), b.y, a.z.max(b.z)) }
    };
    Solid {
        whole: Box3::standing(pos, size, turn),
        parts: structure.map_or(vec![], |s| s.boxes.iter().map(turned).collect()),
        leaf: structure.and_then(|s| s.leaf.as_ref()).map(turned),
        shut: false,
        broken: false,
        climb: structure.is_some_and(|s| s.climb),
    }
}

fn far(pos: Pos) -> bool {
    [pos.x, pos.y, pos.z].iter().any(|v| v.unsigned_abs() > FARTHEST_MM as u32)
}

/// Whether a line of this kind may join the two ports.
fn fits(kind: &Transport, from: &Port, to: &Port) -> Result<(), Refusal> {
    let good = match kind.kind {
        TransportKind::Belt | TransportKind::Lift => {
            let belts = from.kind == PortKind::Belt && to.kind == PortKind::Belt;
            belts && from.flow == Flow::Out && to.flow == Flow::In
        }
        TransportKind::Pipe => {
            let pipes = from.kind == PortKind::Pipe && to.kind == PortKind::Pipe;
            pipes && from.flow.fits(Flow::Out) && to.flow.fits(Flow::In)
        }
        // A shaft turns both ends, so its direction doesn't matter.
        TransportKind::Shaft => from.kind == PortKind::Shaft && to.kind == PortKind::Shaft,
        _ => return Err(Refusal::NotPossibleHere {}),
    };
    good.then_some(()).ok_or(Refusal::WrongPort {})
}

/// The corners of a line that leads up or down: to the middle of the shaft, along it, and on to the other port. Both
/// ports stand at the same shaft, and goods are lifted, not laid on a belt.
fn by_the_shaft(
    ground: &dyn Ground,
    transport: &Transport,
    from: Pos,
    to: Pos,
    via: &[Pos],
) -> Result<[Pos; 2], Refusal> {
    if transport.kind == TransportKind::Belt {
        return Err(Refusal::TooSteep {});
    }
    if !via.is_empty() {
        return Err(Refusal::NotPossibleHere {});
    }
    let (Some(a), Some(b)) = (ground.shaft(from), ground.shaft(to)) else { return Err(Refusal::TooFar {}) };
    if (a.x, a.z) != (b.x, b.z) {
        return Err(Refusal::TooFar {});
    }
    Ok([a, b])
}

/// The length of a line through these points, if a line of this kind may be that long and steep.
fn within_limits(transport: &Transport, points: &[Pos]) -> Result<u64, Refusal> {
    let length = line::length(points);
    let longest = match transport.max_length_mm {
        0 => LONGEST_LINE_MM,
        mm => u64::from(mm).min(LONGEST_LINE_MM),
    };
    if length > longest {
        return Err(Refusal::TooLong {});
    }
    let run = |p: &[Pos]| line::run_and_rise(p[0], p[1]).0;
    let steep = match transport.kind {
        // Goods must come out higher or lower by at least what they went sideways.
        TransportKind::Lift => {
            let ends = (points.first(), points.last());
            let height = ends.0.zip(ends.1).map_or(0, |(a, b)| a.y.abs_diff(b.y));
            u64::from(height) < points.windows(2).map(run).sum::<u64>()
        }
        _ if transport.max_slope_pct == 0 => false,
        _ => points.windows(2).any(|p| {
            let (run, rise) = line::run_and_rise(p[0], p[1]);
            rise * 100 > run * u64::from(transport.max_slope_pct)
        }),
    };
    if steep {
        return Err(Refusal::TooSteep {});
    }
    Ok(length)
}

fn line_cost(kind: &Transport, length_mm: u64) -> Amounts {
    let times = match kind.cost_per_mm {
        0 => 1,
        per => length_mm.div_ceil(u64::from(per)),
    };
    let times = u32::try_from(times).unwrap_or(u32::MAX);
    kind.build_cost.iter().map(|(item, n)| (*item, n.saturating_mul(times))).collect()
}

/// A belt moves as fast as its goods; a lift carries nobody.
fn speed(kind: &Transport) -> u32 {
    if kind.kind == TransportKind::Belt {
        // Goods lie 1000 mm apart, and there are 20 ticks a second.
        (1000 * ff_base::TICKS_PER_SECOND as u32).checked_div(kind.gap_ticks).unwrap_or(0)
    } else {
        0
    }
}

/// A flat and broad structure, to walk on. Read from the shape, like the hands do.
fn floor(content: &Content, kind: &BuildKind) -> bool {
    let BuildKind::Structure { id } = kind else { return false };
    content.structure(*id).is_some_and(|s| foundation(&s.id) || s.size.y <= 500 && s.size.x.min(s.size.z) >= 1000)
}

/// Whether a cellar could lie under this: a whole floor, as broad as a square of the grid, close above the land.
/// Everybody can see that, so it says nothing about whether there is one.
pub fn may_hide_cellar(content: &Content, ground: &dyn Ground, shape: &Shape) -> bool {
    let Shape::Block { kind: kind @ BuildKind::Structure { id }, pos, .. } = shape else { return false };
    let whole = content.structure(*id).is_some_and(|s| {
        let trap = s.id == "spike_bed" || s.id == "snare";
        !trap && s.boxes.is_empty() && s.size.x.min(s.size.z) >= CELLAR_MM
    });
    whole && floor(content, kind) && i64::from(pos.y) - i64::from(ground.height(pos.x, pos.z)) <= CELLAR_ABOVE_MM
}

/// A foundation is a floor that may sink into the land, up to its own top.
fn foundation(id: &str) -> bool {
    id.ends_with("_foundation")
}

/// The bastion wall. What is long and thicker than this, a dam or a slide, reaches no farther in.
const THICKEST_WALL_MM: i64 = 2000;

/// Walls stand on the edges between squares, so where two of them meet, or one meets a roof,
/// each reaches half its thickness into the other. That far, and no farther, they may.
fn joined(a: &Box3, b: &Box3) -> bool {
    let sides = |b: &Box3| [i64::from(b.high.x) - i64::from(b.low.x), i64::from(b.high.z) - i64::from(b.low.z)];
    // As thick as this, if it is a wall: at least twice as long as thick.
    let wall = |b: &Box3| {
        let [x, z] = sides(b);
        (x.min(z) * 2 <= x.max(z)).then_some(x.min(z))
    };
    let Some(thick) = [a, b].into_iter().filter_map(wall).min() else { return false };
    let thick = thick.min(THICKEST_WALL_MM);
    let shared = [
        i64::from(a.high.x.min(b.high.x)) - i64::from(a.low.x.max(b.low.x)),
        i64::from(a.high.z.min(b.high.z)) - i64::from(a.low.z.max(b.low.z)),
    ];
    // Nor more than half of itself, or a post would vanish in a thick wall.
    let (a, b) = (sides(a), sides(b));
    (0..2).any(|i| shared[i] * 2 <= thick.min(a[i]).min(b[i]))
}

impl Building {
    pub fn new() -> Self {
        Self {
            all: BTreeMap::new(),
            grid: Grid::default(),
            line_grid: Grid::default(),
            patches: Patches::default(),
            lines: BTreeMap::new(),
            kinds: BTreeMap::new(),
            marks: marks::Marks::default(),
            written: Written::default(),
        }
    }

    /// `bodies` are the players, who must not be built in.
    pub fn plan_block(
        &self,
        content: &Content,
        ground: &dyn Ground,
        bodies: &[Box3],
        team: TeamId,
        site: SiteId,
        kind: &BuildKind,
        pos: Pos,
        turn: u8,
    ) -> Result<Plan, Refusal> {
        let solid = self.room(content, ground, bodies, kind, pos, turn, false, &BTreeSet::new())?;
        let cost = block(content, kind)?.1.clone();
        let built = Built { team, site, shape: Shape::Block { kind: kind.clone(), pos, turn } };
        Ok(Plan { cost, built, length_mm: 0, solid: Some(solid), carries: 0 })
    }

    /// Whether a block could stand here, for plans of many things that build on each other.
    /// `carried` is what another part of the plan will hold up.
    pub fn may_stand(
        &self,
        content: &Content,
        ground: &dyn Ground,
        bodies: &[Box3],
        kind: &BuildKind,
        pos: Pos,
        turn: u8,
        carried: bool,
    ) -> Result<(), Refusal> {
        self.may_stand_without(content, ground, bodies, kind, pos, turn, carried, &BTreeSet::new())
    }

    /// The same as if everything in `gone` had been taken away already.
    #[allow(clippy::too_many_arguments)]
    pub fn may_stand_without(
        &self,
        content: &Content,
        ground: &dyn Ground,
        bodies: &[Box3],
        kind: &BuildKind,
        pos: Pos,
        turn: u8,
        carried: bool,
        gone: &BTreeSet<EntityId>,
    ) -> Result<(), Refusal> {
        self.room(content, ground, bodies, kind, pos, turn, carried, gone).map(|_| ())
    }

    fn room(
        &self,
        content: &Content,
        ground: &dyn Ground,
        bodies: &[Box3],
        kind: &BuildKind,
        pos: Pos,
        turn: u8,
        carried: bool,
        // What doesn't count: a line that is about to be cut in two there, or things that move.
        but: &BTreeSet<EntityId>,
    ) -> Result<Solid, Refusal> {
        let (size, ..) = block(content, kind)?;
        if turn > 3 {
            return Err(Refusal::Invalid {});
        }
        if far(pos) || size.x <= 0 || size.y <= 0 || size.z <= 0 {
            return Err(Refusal::NotPossibleHere {});
        }
        let solid = solid(content, kind, pos, size, turn);
        let mut above = Vec::new();
        for (x, z) in footing::counts(pos, &solid.whole) {
            if !ground.inside(x, z) {
                return Err(Refusal::NotPossibleHere {});
            }
            above.push(i64::from(pos.y) - i64::from(ground.floor(Pos::new(x, pos.y, z))));
        }
        if above[0] > HIGHEST_MM {
            return Err(Refusal::NotPossibleHere {});
        }
        let most_under = footing::most_under(content, kind, size);
        if above.iter().any(|a| *a < -most_under) {
            return Err(Refusal::TooSteep {});
        }
        let held = || carried || self.on_a_block(&solid, but) || self.beside_a_floor(content, kind, &solid.whole, but);
        if above.iter().any(|a| *a > MOST_ABOVE_MM) && !held() {
            let hangs = above.iter().all(|a| *a > MOST_ABOVE_MM);
            return Err(if hangs { Refusal::NotPossibleHere {} } else { Refusal::TooSteep {} });
        }
        let hits =
            |part: &Box3| ground.taken(part) || bodies.iter().any(|b| b.overlaps(part)) || self.line_in(part, but);
        let there = self.grid.overlapping(&solid.whole);
        let taken = |(e, whole): &(EntityId, Box3)| !but.contains(e) && self.holds_out(kind, &solid, *e, whole);
        if there.iter().any(taken) || solid.parts().any(hits) {
            return Err(Refusal::Blocked {});
        }
        Ok(solid)
    }

    /// Whether the block `entity`, which takes `whole`, shares room with a new one of `kind`.
    /// Building pieces may meet in a corner or a joint, as long as both doorways stay free.
    fn holds_out(&self, kind: &BuildKind, new: &Solid, entity: EntityId, whole: &Box3) -> bool {
        let Some(Standing { built, solid: Some(other), .. }) = self.all.get(&entity) else { return true };
        let structure = |kind: &BuildKind| matches!(kind, BuildKind::Structure { .. });
        let both = structure(kind) && matches!(&built.shape, Shape::Block { kind, .. } if structure(kind));
        let free = |door: &Solid, b: &Box3| door.opening().is_none_or(|o| !o.overlaps(b));
        !(both && joined(&new.whole, whole) && free(new, &other.whole) && free(other, &new.whole))
    }

    /// What stands in the way of a block there, to be pointed out to the one who holds it:
    /// blocks first, then lines, each once and in the order of their ids. `gone` doesn't count.
    /// Empty when nothing is, and when only the land or somebody's body is.
    pub fn in_the_way(
        &self,
        content: &Content,
        kind: &BuildKind,
        pos: Pos,
        turn: u8,
        gone: &BTreeSet<EntityId>,
    ) -> Vec<EntityId> {
        let Ok((size, ..)) = block(content, kind) else { return vec![] };
        if turn > 3 || far(pos) || size.x <= 0 || size.y <= 0 || size.z <= 0 {
            return vec![];
        }
        let solid = solid(content, kind, pos, size, turn);
        let mut found: Vec<EntityId> = self
            .grid
            .overlapping(&solid.whole)
            .into_iter()
            .filter(|(e, whole)| !gone.contains(e) && self.holds_out(kind, &solid, *e, whole))
            .map(|(e, _)| e)
            .collect();
        found.sort_unstable();
        found.dedup();
        let lines: BTreeSet<EntityId> = solid.parts().flat_map(|part| self.lines_in(part, gone)).collect();
        found.extend(lines);
        found
    }

    /// Everything solid that overlaps `area`: blocks in the order of their ids, and the
    /// parts of each in the order of the content.
    fn blocks_in(&self, area: &Box3, mut each: impl FnMut(EntityId, &Box3)) {
        for (entity, whole) in self.grid.overlapping(area) {
            match self.all.get(&entity).and_then(|s| s.solid.as_ref()) {
                Some(solid) => solid.parts().filter(|b| b.overlaps(area)).for_each(|b| each(entity, b)),
                None => each(entity, &whole),
            }
        }
    }

    /// Whether a wall, floor or shut door stands on the straight way between two places. What
    /// is broken or open lets through, and so do machines. `but`: one that doesn't count.
    pub fn wall_between(&self, from: Pos, to: Pos, but: EntityId) -> bool {
        let mut area = Box3 { low: from, high: from };
        for (low, high, to) in [
            (&mut area.low.x, &mut area.high.x, to.x),
            (&mut area.low.y, &mut area.high.y, to.y),
            (&mut area.low.z, &mut area.high.z, to.z),
        ] {
            (*low, *high) = ((*low).min(to).saturating_sub(1), (*high).max(to).saturating_add(1));
        }
        let mut found = false;
        self.blocks_in(&area, |entity, block| {
            let wall = || {
                let shape = self.all.get(&entity).map(|s| &s.built.shape);
                matches!(shape, Some(Shape::Block { kind: BuildKind::Structure { .. }, .. }))
            };
            found = found || entity != but && line::goes_through(from, to, block) && wall();
        });
        found
    }

    /// Does a belt, lift or shaft go through here?
    /// Whether a line would lead through this, also where a broken wall is to stand again.
    fn whole_blocks_in(&self, area: &Box3, mut each: impl FnMut(EntityId)) {
        for (entity, _) in self.grid.overlapping(area) {
            let solid = self.all.get(&entity).and_then(|s| s.solid.as_ref());
            if solid.is_none_or(|s| s.parts_when(false).any(|b| b.overlaps(area))) {
                each(entity);
            }
        }
    }

    fn line_in(&self, area: &Box3, but: &BTreeSet<EntityId>) -> bool {
        self.lines_in(area, but).next().is_some()
    }

    /// The lines that run through `area`.
    fn lines_in<'a>(&'a self, area: &'a Box3, but: &'a BTreeSet<EntityId>) -> impl Iterator<Item = EntityId> + 'a {
        let points = |e: EntityId| match &self.all.get(&e)?.built.shape {
            Shape::Line { points, .. } => Some(points),
            Shape::Block { .. } => None,
        };
        let near = self.line_grid.overlapping(area).into_iter();
        near.map(|(e, _)| e)
            .filter(|e| !but.contains(e))
            .filter(move |e| points(*e).is_some_and(|p| line::boxes(p).any(|b| b.overlaps(area))))
    }

    /// True when some block ends exactly where this one begins.
    fn on_a_block(&self, solid: &Solid, but: &BTreeSet<EntityId>) -> bool {
        let floor = solid.whole.low.y;
        let mut under = solid.whole;
        (under.low.y, under.high.y) = (floor - 1, floor);
        let mut found = false;
        self.blocks_in(&under, |e, b| found |= b.high.y == floor && !but.contains(&e));
        found
    }

    /// True for a floor with another floor at its height along one of its sides. So floors
    /// reach out over a gap, piece by piece; a corner alone holds nothing.
    fn beside_a_floor(&self, content: &Content, kind: &BuildKind, whole: &Box3, but: &BTreeSet<EntityId>) -> bool {
        if !floor(content, kind) {
            return false;
        }
        let mut near = *whole;
        (near.low.x, near.low.z) = (near.low.x - 1, near.low.z - 1);
        (near.high.x, near.high.z) = (near.high.x + 1, near.high.z + 1);
        let shared = |a: (i32, i32), b: (i32, i32)| a.1.min(b.1) - a.0.max(b.0);
        self.grid.overlapping(&near).iter().any(|(entity, other)| {
            let is_floor = matches!(self.get(*entity), Some(Built { shape: Shape::Block { kind, .. }, .. }) if floor(content, kind));
            let x = shared((whole.low.x, whole.high.x), (other.low.x, other.high.x));
            let z = shared((whole.low.z, whole.high.z), (other.low.z, other.high.z));
            is_floor && !but.contains(entity) && other.low.y == whole.low.y && x.min(z) == 0 && x.max(z) > 0
        })
    }

    /// Ports must fit the kind of line and each other; both ends in one site. Whether a
    /// port is still free is the factory's business.
    pub fn plan_line(
        &self,
        content: &Content,
        ground: &dyn Ground,
        team: TeamId,
        kind: TransportId,
        from: PortRef,
        to: PortRef,
        via: &[Pos],
    ) -> Result<Plan, Refusal> {
        if from == to || via.len() > MOST_VIA {
            return Err(Refusal::Invalid {});
        }
        let ends = (self.get(from.entity), self.get(to.entity));
        let (Some(a), Some(b)) = ends else { return Err(Refusal::NoSuchThing {}) };
        if a.team != team || b.team != team {
            return Err(Refusal::NotYours {});
        }
        if a.site != b.site {
            return Err(Refusal::AcrossSites {});
        }
        let ports = (self.port(content, from), self.port(content, to));
        let (Some(first), Some(last)) = ports else { return Err(Refusal::WrongPort {}) };
        self.line_between(content, ground, (team, a.site), kind, (from, first), (to, last), via)
    }

    /// The part of `plan_line` that asks only about the ports and the way, for ends that may
    /// not stand yet.
    #[allow(clippy::too_many_arguments)]
    fn line_between(
        &self,
        content: &Content,
        ground: &dyn Ground,
        (team, site): (TeamId, SiteId),
        kind: TransportId,
        (from, first): (PortRef, Port),
        (to, last): (PortRef, Port),
        via: &[Pos],
    ) -> Result<Plan, Refusal> {
        let transport = content.transport(kind).ok_or(Refusal::NoSuchThing {})?;
        fits(transport, &first, &last)?;
        if via.iter().any(|p| far(*p) || !ground.inside(p.x, p.z)) {
            return Err(Refusal::NotPossibleHere {});
        }

        // Between the land and a level of a mine, or between two levels, a line runs through the shaft.
        let through = ground.storey(first.pos) != ground.storey(last.pos);
        let mut points = Vec::with_capacity(via.len() + 4);
        points.push(first.pos);
        if through {
            points.extend(by_the_shaft(ground, transport, first.pos, last.pos, via)?);
        } else {
            points.extend_from_slice(via);
        }
        points.push(last.pos);
        if through {
            // A port may sit right in the middle of the shaft.
            points.dedup();
        }
        if points.len() < 2 || points.windows(2).any(|p| p[0] == p[1]) {
            return Err(Refusal::Invalid {});
        }
        let length = if through {
            Some(line::length(&points)).filter(|l| *l <= LONGEST_LINE_MM).ok_or(Refusal::TooLong {})?
        } else {
            within_limits(transport, &points)?
        };
        self.way_free(ground, &points, [Some(from.entity), Some(to.entity)])?;
        Ok(Plan {
            cost: line_cost(transport, length),
            built: Built { team, site, shape: Shape::Line { kind, from, to, points } },
            length_mm: length as u32,
            solid: None,
            carries: speed(transport),
        })
    }

    /// A junction set onto a running belt: the belt ends at one of its entrances and a new
    /// one of the same kind goes on from one of its exits. `new` is the junction's id.
    #[allow(clippy::too_many_arguments)]
    pub fn plan_onto_belt(
        &self,
        content: &Content,
        ground: &dyn Ground,
        bodies: &[Box3],
        (team, site): (TeamId, SiteId),
        kind: TransportId,
        pos: Pos,
        turn: u8,
        new: EntityId,
    ) -> Result<Split, Refusal> {
        let junction = BuildKind::Junction { id: kind };
        let (size, cost, ports) = block(content, &junction)?;
        let space = solid(content, &junction, pos, size, turn).whole;
        let near = self.line_grid.overlapping(&space).into_iter();
        let mut there = near.filter_map(|(e, _)| match &self.all.get(&e)?.built.shape {
            Shape::Line { kind, from, to, points } => {
                line::boxes(points).any(|b| b.overlaps(&space)).then_some((e, *kind, *from, *to, points.clone()))
            }
            Shape::Block { .. } => None,
        });
        let (belt, of, from, to, points) = there.next().ok_or(Refusal::Blocked {})?;
        if there.any(|other| other.0 != belt) {
            return Err(Refusal::Blocked {});
        }
        if content.transport(of).is_none_or(|t| t.kind != TransportKind::Belt) {
            return Err(Refusal::Blocked {});
        }
        let old = self.get(belt).ok_or(Refusal::NoSuchThing {})?;
        if old.team != team || old.site != site {
            return Err(Refusal::NotYours {});
        }
        let solid = self.room(content, ground, bodies, &junction, pos, turn, false, &BTreeSet::from([belt]))?;
        // The stretch that runs through, and what lies before and after it outside the junction.
        let apart = |i: usize| line::distance(&points[i..=i + 1], pos).unwrap_or(u64::MAX);
        let k = (0..points.len().saturating_sub(1)).min_by_key(|i| apart(*i)).ok_or(Refusal::Invalid {})?;
        let outside = |p: &&Pos| space.distance(**p) > 0;
        let before: Vec<Pos> = points[1..=k].iter().filter(outside).copied().collect();
        let after: Vec<Pos> = points[k + 1..points.len() - 1].iter().filter(outside).copied().collect();
        let (Some(start), Some(end)) = (self.port(content, from), self.port(content, to)) else {
            return Err(Refusal::WrongPort {});
        };
        let port = |i: usize| {
            let mut found = *ports.get(i)?;
            found.pos = pos.plus(found.pos.quarter_turns(turn));
            found.out = found.out.quarter_turns(turn);
            Some((PortRef { entity: new, port: u8::try_from(i).ok()? }, found))
        };
        let mut best: Option<(u32, [Plan; 2], [u8; 2])> = None;
        let mut why = Refusal::NotPossibleHere {};
        let sides = |flow| (0..ports.len()).filter(move |i| ports[*i].kind == PortKind::Belt && ports[*i].flow == flow);
        for i in sides(Flow::In) {
            for o in sides(Flow::Out) {
                let (Some(inlet), Some(outlet)) = (port(i), port(o)) else { continue };
                let first = self.line_between(content, ground, (team, site), of, (from, start), inlet, &before);
                let second = self.line_between(content, ground, (team, site), of, outlet, (to, end), &after);
                match (first, second) {
                    (Ok(a), Ok(b)) => {
                        let length = a.length_mm.saturating_add(b.length_mm);
                        if best.as_ref().is_none_or(|x| length < x.0) {
                            best = Some((length, [a, b], [inlet.0.port, outlet.0.port]));
                        }
                    }
                    (Err(e), _) | (_, Err(e)) => why = e,
                }
            }
        }
        let (_, halves, sides) = best.ok_or(why)?;
        let built = Built { team, site, shape: Shape::Block { kind: junction, pos, turn } };
        let block = Plan { cost: cost.clone(), built, length_mm: 0, solid: Some(solid), carries: 0 };
        Ok(Split { block, belt, sides, halves })
    }

    /// The same line as another kind of belt or lift. It takes the place of the old one, so
    /// nothing has to be looked for that could be in the way.
    pub fn plan_relay(&self, content: &Content, entity: EntityId, kind: TransportId) -> Result<Plan, Refusal> {
        let old = self.get(entity).ok_or(Refusal::NoSuchThing {})?;
        let Shape::Line { kind: was, from, to, points } = old.shape.clone() else {
            return Err(Refusal::NotPossibleHere {});
        };
        let transport = content.transport(kind).ok_or(Refusal::NoSuchThing {})?;
        let belt = matches!(transport.kind, TransportKind::Belt | TransportKind::Lift);
        if !belt || content.transport(was).is_none_or(|w| w.kind != transport.kind) {
            return Err(Refusal::NotPossibleHere {});
        }
        if was == kind {
            return Err(Refusal::Invalid {});
        }
        let length = within_limits(transport, &points)?;
        Ok(Plan {
            cost: line_cost(transport, length),
            built: Built { team: old.team, site: old.site, shape: Shape::Line { kind, from, to, points } },
            length_mm: length as u32,
            solid: None,
            carries: speed(transport),
        })
    }

    /// Another kind of machine where one stands, and the new ways of all that hangs on it:
    /// its ports may lie elsewhere. Nothing changes here; `commit` does that.
    pub fn plan_refit(
        &mut self,
        content: &Content,
        ground: &dyn Ground,
        bodies: &[Box3],
        entity: EntityId,
        kind: MachineId,
    ) -> Result<(Plan, Vec<(EntityId, Plan)>), Refusal> {
        let old = self.get(entity).ok_or(Refusal::NoSuchThing {})?.clone();
        let Shape::Block { kind: BuildKind::Machine { id: was }, pos, turn } = old.shape else {
            return Err(Refusal::NotPossibleHere {});
        };
        if was == kind {
            return Err(Refusal::Invalid {});
        }
        // Out of the way while the new one is looked at, and back again whatever comes of it.
        let hanging: Vec<EntityId> = self.lines.get(&entity).into_iter().flatten().copied().collect();
        let lines: Vec<(EntityId, Standing)> =
            hanging.into_iter().filter_map(|e| Some((e, self.take_out(e)?))).collect();
        let standing = self.take_out(entity);
        let kind = BuildKind::Machine { id: kind };
        let plan = self.plan_block(content, ground, bodies, old.team, old.site, &kind, pos, turn).and_then(|plan| {
            self.insert(entity, Standing { built: plan.built.clone(), solid: plan.solid.clone(), carries: 0 });
            let ways = lines.iter().map(|(e, line)| {
                let Shape::Line { kind, from, to, points } = &line.built.shape else { return Err(Refusal::Invalid {}) };
                let via = points.get(1..points.len().saturating_sub(1)).unwrap_or_default();
                Ok((*e, self.plan_line(content, ground, old.team, *kind, *from, *to, via)?))
            });
            let ways = ways.collect::<Result<Vec<_>, _>>();
            self.take_out(entity);
            Ok((plan, ways?))
        });
        if let Some(standing) = standing {
            self.insert(entity, standing);
        }
        for (e, line) in lines {
            self.insert(e, line);
        }
        plan
    }

    /// Whether nothing is in the way of a line through these points. Close to
    /// its first and last point it may touch the thing it hangs on there.
    pub fn way_free(&self, ground: &dyn Ground, points: &[Pos], ends: [Option<EntityId>; 2]) -> Result<(), Refusal> {
        self.way_free_without(ground, points, ends, &BTreeSet::new())
    }

    /// Whether a line of this kind may run so, not too long or steep either, as if everything in
    /// `gone` had been taken away already.
    pub fn line_fits(
        &self,
        content: &Content,
        ground: &dyn Ground,
        kind: TransportId,
        points: &[Pos],
        ends: [Option<EntityId>; 2],
        gone: &BTreeSet<EntityId>,
    ) -> Result<(), Refusal> {
        if points.len() > MOST_VIA + 2 {
            return Err(Refusal::Invalid {});
        }
        within_limits(content.transport(kind).ok_or(Refusal::NoSuchThing {})?, points)?;
        self.way_free_without(ground, points, ends, gone)
    }

    /// Like `way_free`, as if everything in `gone` had been taken away already.
    pub fn way_free_without(
        &self,
        ground: &dyn Ground,
        points: &[Pos],
        ends: [Option<EntityId>; 2],
        gone: &BTreeSet<EntityId>,
    ) -> Result<(), Refusal> {
        let (Some(first), Some(last)) = (points.first(), points.last()) else { return Err(Refusal::Invalid {}) };
        for (place, space) in points.windows(2).flat_map(|p| line::pieces(p[0], p[1])) {
            if !ground.inside(place.x, place.z) {
                return Err(Refusal::NotPossibleHere {});
            }
            let under = i64::from(ground.floor(place)) - i64::from(place.y);
            let near = |end: Option<EntityId>, port: &Pos, e| end == Some(e) && port.within(place, NEAR_PORT_MM);
            let mut blocked = (under > MOST_UNDER_MM && !ground.hollow(&space)) || ground.taken(&space);
            self.whole_blocks_in(&space, |e| {
                blocked |= !gone.contains(&e) && !near(ends[0], first, e) && !near(ends[1], last, e);
            });
            if blocked {
                return Err(Refusal::Blocked {});
            }
        }
        Ok(())
    }

    pub fn commit(&mut self, entity: EntityId, plan: Plan) {
        self.insert(entity, Standing { built: plan.built, solid: plan.solid, carries: plan.carries });
    }

    /// Puts up something that a server has checked and built, for clients that show it.
    /// False for what today's content doesn't know.
    pub fn show(&mut self, content: &Content, entity: EntityId, built: Built) -> bool {
        let solid = match &built.shape {
            Shape::Block { kind, pos, turn } => match block(content, kind) {
                Ok((size, ..)) if !far(*pos) => Some(solid(content, kind, *pos, size, *turn)),
                _ => return false,
            },
            Shape::Line { kind, points, .. } => {
                let far = points.iter().any(|p| far(*p)) || line::length(points) > LONGEST_KEPT_MM;
                if content.transport(*kind).is_none() || points.len() < 2 || far {
                    return false;
                }
                None
            }
        };
        let carries = match &built.shape {
            Shape::Line { kind, .. } => content.transport(*kind).map_or(0, speed),
            Shape::Block { .. } => 0,
        };
        self.insert(entity, Standing { built, solid, carries });
        true
    }

    fn insert(&mut self, entity: EntityId, new: Standing) {
        // The world never gives an id twice. If it did, the old thing goes entirely.
        self.take_out(entity);
        if let Some(solid) = &new.solid {
            self.grid.add(entity, solid.whole);
            self.patches.add(entity, &solid.whole);
        }
        if let Shape::Line { from, to, points, .. } = &new.built.shape {
            for space in line::stretches(points) {
                self.line_grid.add(entity, space);
                self.patches.add(entity, &space);
            }
            for end in [from, to] {
                self.lines.entry(end.entity).or_default().insert(entity);
            }
        }
        if let Some(kind) = Kind::of(&new.built.shape) {
            self.kinds.entry((kind, new.built.team)).or_default().insert(entity);
        }
        self.marks.add(new.built.team, &new.built.shape);
        self.written.drop_piece(entity);
        self.all.insert(entity, new);
    }

    fn take_out(&mut self, entity: EntityId) -> Option<Standing> {
        let old = self.all.remove(&entity)?;
        self.marks.remove(old.built.team, &old.built.shape);
        self.written.drop_piece(entity);
        if let Some(solid) = &old.solid {
            self.grid.remove(entity, solid.whole);
            self.patches.remove(entity, &solid.whole);
        }
        if let Some(kind) = Kind::of(&old.built.shape) {
            if let Some(same) = self.kinds.get_mut(&(kind, old.built.team)) {
                same.remove(&entity);
            }
        }
        if let Shape::Line { from, to, points, .. } = &old.built.shape {
            for space in line::stretches(points) {
                self.line_grid.remove(entity, space);
                self.patches.remove(entity, &space);
            }
            for end in [from.entity, to.entity] {
                if let Some(hanging) = self.lines.get_mut(&end) {
                    hanging.remove(&entity);
                    if hanging.is_empty() {
                        self.lines.remove(&end);
                    }
                }
            }
        }
        Some(old)
    }

    /// What goes when `entity` goes: itself first, then the lines that hang on it.
    /// Empty when there is no such thing.
    pub fn removal(&self, entity: EntityId) -> Vec<EntityId> {
        if !self.all.contains_key(&entity) {
            return vec![];
        }
        std::iter::once(entity).chain(self.lines.get(&entity).into_iter().flatten().copied()).collect()
    }

    /// What something costs by today's content, which is what its removal gives back.
    pub fn cost(&self, content: &Content, entity: EntityId) -> Option<Amounts> {
        Some(match &self.get(entity)?.shape {
            Shape::Block { kind, .. } => block(content, kind).map(|(_, cost, _)| cost.clone()).unwrap_or_default(),
            Shape::Line { kind, points, .. } => {
                content.transport(*kind).map(|t| line_cost(t, line::length(points))).unwrap_or_default()
            }
        })
    }

    /// Takes out one thing and gives its `cost`. What stood on it stays where it is.
    pub fn remove(&mut self, content: &Content, entity: EntityId) -> Option<Amounts> {
        let cost = self.cost(content, entity)?;
        self.take_out(entity);
        Some(cost)
    }

    pub fn get(&self, entity: EntityId) -> Option<&Built> {
        self.all.get(&entity).map(|s| &s.built)
    }

    pub fn all(&self) -> impl Iterator<Item = (EntityId, &Built)> {
        self.all.iter().map(|(e, s)| (*e, &s.built))
    }

    /// What was built last and still stands.
    pub fn last(&self) -> Option<(EntityId, &Built)> {
        self.all.last_key_value().map(|(e, s)| (*e, &s.built))
    }

    /// The pieces of land around a place, with what is built there. Holds everything that is
    /// at most `reach_mm` away, some of it more than once, and some that is farther.
    pub fn around(&self, middle: Pos, reach_mm: u64) -> impl Iterator<Item = &Patch> {
        self.patches.around(middle, reach_mm)
    }

    /// The whole space something takes; `None` for lines, which nobody bumps into. Bodies
    /// may walk through parts of it: see `solids`.
    pub fn solid(&self, entity: EntityId) -> Option<Box3> {
        self.all.get(&entity)?.solid.as_ref().map(|s| s.whole)
    }

    /// The blocks that reach into `area`, in the order of their ids.
    pub fn blocks_near(&self, area: &Box3) -> impl Iterator<Item = EntityId> {
        self.grid.overlapping(area).into_iter().map(|(entity, _)| entity)
    }

    /// Whether a door or gate is shut; `None` for everything without a leaf. What is broken
    /// counts as open, also a wall.
    pub fn shut(&self, entity: EntityId) -> Option<bool> {
        let solid = self.all.get(&entity)?.solid.as_ref()?;
        if solid.broken {
            return Some(false);
        }
        solid.leaf.map(|_| solid.shut)
    }

    pub fn is_door(&self, entity: EntityId) -> bool {
        self.all.get(&entity).and_then(|s| s.solid.as_ref()).is_some_and(|s| s.leaf.is_some())
    }

    pub fn is_broken(&self, entity: EntityId) -> bool {
        self.all.get(&entity).and_then(|s| s.solid.as_ref()).is_some_and(|s| s.broken)
    }

    /// Opens a block for everybody, or puts it back as it was. False when nothing changed.
    /// Not in the save: the world knows what is broken, and says it again after loading.
    pub fn set_broken(&mut self, entity: EntityId, broken: bool) -> bool {
        let solid = self.all.get_mut(&entity).and_then(|s| s.solid.as_mut());
        solid.is_some_and(|s| std::mem::replace(&mut s.broken, broken) != broken)
    }

    /// Whether something broken can stand again without shutting anybody in.
    pub fn may_stand_again(&self, entity: EntityId, bodies: &[Box3]) -> bool {
        let Some(solid) = self.all.get(&entity).and_then(|s| s.solid.as_ref()) else { return false };
        !solid.parts_when(false).any(|part| bodies.iter().any(|b| b.overlaps(part)))
    }

    /// Whether a door may be moved like this now, and if that changes anything. `bodies` are
    /// the players: nobody is ever shut in by a leaf, or pushed away by it.
    pub fn may_set_door(&self, entity: EntityId, shut: bool, bodies: &[Box3]) -> Result<bool, Refusal> {
        let solid = self.all.get(&entity).ok_or(Refusal::NoSuchThing {})?.solid.as_ref();
        if solid.is_some_and(|s| s.broken) {
            return Err(Refusal::NotPossibleHere {});
        }
        let (leaf, old) = solid.and_then(|s| Some((s.leaf?, s.shut))).ok_or(Refusal::NotPossibleHere {})?;
        if shut && !old && (bodies.iter().any(|b| b.overlaps(&leaf)) || self.line_in(&leaf, &BTreeSet::new())) {
            return Err(Refusal::Blocked {});
        }
        Ok(shut != old)
    }

    /// Moves the leaf without asking. False when nothing changed, or there is no leaf.
    pub fn set_door(&mut self, entity: EntityId, shut: bool) -> bool {
        let solid = self.all.get_mut(&entity).and_then(|s| s.solid.as_mut()).filter(|s| s.leaf.is_some());
        let moved = solid.is_some_and(|s| std::mem::replace(&mut s.shut, shut) != shut);
        if moved {
            self.written.drop_piece(entity);
        }
        moved
    }

    /// A port with its place in the world and the direction it looks.
    pub fn port(&self, content: &Content, port: PortRef) -> Option<Port> {
        let Shape::Block { kind, pos, turn } = &self.get(port.entity)?.shape else { return None };
        let mut found = *block(content, kind).ok()?.2.get(usize::from(port.port))?;
        found.pos = pos.plus(found.pos.quarter_turns(*turn));
        found.out = found.out.quarter_turns(*turn);
        Some(found)
    }

    /// From a place to the nearest part of something built, in millimetres.
    pub fn distance(&self, _content: &Content, entity: EntityId, from: Pos) -> Option<u64> {
        let standing = self.all.get(&entity)?;
        match &standing.built.shape {
            Shape::Block { .. } => standing.solid.as_ref().map(|s| s.whole.distance(from)),
            Shape::Line { points, .. } => line::distance(points, from),
        }
    }

    /// How far a signal rope would have to reach between two things, one of which stands at one place and gives or
    /// takes signals.
    pub fn apart(&self, content: &Content, a: EntityId, b: EntityId) -> Option<u64> {
        let hangs = |e: EntityId| match self.all.get(&e)?.built.shape {
            Shape::Block { kind: BuildKind::Junction { id }, pos, .. } => {
                content.transport(id).filter(|t| t.kind.is_signal()).map(|_| pos)
            }
            _ => None,
        };
        match hangs(a) {
            Some(pos) => self.distance(content, b, pos),
            None => self.distance(content, a, hangs(b)?),
        }
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        (self.all.len() as u64).put(out);
        let mut pieces = self.written.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut from = 0;
        while let Some((first, _)) = self.all.range(EntityId(from)..).next() {
            let piece = first.0 / PIECE_IDS;
            let last = EntityId(piece * PIECE_IDS + (PIECE_IDS - 1));
            let bytes = pieces.entry(piece).or_insert_with(|| self.write_ids(*first, last));
            out.extend_from_slice(bytes);
            let Some(next) = last.0.checked_add(1) else { break };
            from = next;
        }
    }

    fn write_ids(&self, first: EntityId, last: EntityId) -> Vec<u8> {
        let mut out = Vec::new();
        for (entity, Standing { built, solid, .. }) in self.all.range(first..=last) {
            entity.put(&mut out);
            let (team, site) = (built.team, built.site);
            let shut = solid.as_ref().is_some_and(|s| s.shut);
            let record = match &built.shape {
                Shape::Block { kind, pos, turn } if shut => {
                    Record::Shut { team, site, kind: kind.clone(), pos: *pos, turn: *turn }
                }
                Shape::Block { kind, pos, turn } => {
                    Record::Block { team, site, kind: kind.clone(), pos: *pos, turn: *turn }
                }
                Shape::Line { kind, from, to, points } => {
                    let via = points[1..points.len() - 1].to_vec();
                    Record::Line { team, site, kind: *kind, from: *from, to: *to, via }
                }
            };
            record.put(&mut out);
        }
        out
    }

    /// Bytes may come from a damaged file: they are checked and never cause a panic.
    ///
    /// Sizes and ports come from today's content. When a newer version made a machine
    /// larger, an old save may therefore hold blocks that overlap or lines that are too
    /// long: they stay, because refusing them would lose the world.
    pub fn read(content: &Content, r: &mut Reader) -> Result<Self, Bad> {
        let records: BTreeMap<EntityId, Record> = Wire::get(r)?;
        let mut new = Self::new();
        // Blocks first: lines need their ports.
        for (entity, record) in &records {
            let (Record::Block { team, site, kind, pos, turn } | Record::Shut { team, site, kind, pos, turn }) = record
            else {
                continue;
            };
            let (size, ..) = block(content, kind).map_err(|_| Bad::Value)?;
            if far(*pos) || *turn > 3 {
                return Err(Bad::Value);
            }
            let shape = Shape::Block { kind: kind.clone(), pos: *pos, turn: *turn };
            let mut solid = solid(content, kind, *pos, size, *turn);
            // Kept also for what has no leaf in today's content; it is as good as open.
            solid.shut = matches!(record, Record::Shut { .. });
            new.insert(
                *entity,
                Standing { built: Built { team: *team, site: *site, shape }, solid: Some(solid), carries: 0 },
            );
        }
        for (entity, record) in records {
            let Record::Line { team, site, kind, from, to, via } = record else { continue };
            let transport = content.transport(kind).ok_or(Bad::Value)?;
            let (Some(first), Some(last)) = (new.port(content, from), new.port(content, to)) else {
                return Err(Bad::Value);
            };
            fits(transport, &first, &last).map_err(|_| Bad::Value)?;
            let home = |p: PortRef| new.get(p.entity).is_some_and(|b| b.team == team && b.site == site);
            if from == to || !home(from) || !home(to) || via.len() > MOST_VIA || via.iter().any(|p| far(*p)) {
                return Err(Bad::Value);
            }
            let points = [vec![first.pos], via, vec![last.pos]].concat();
            if line::length(&points) > LONGEST_KEPT_MM {
                return Err(Bad::Value);
            }
            let shape = Shape::Line { kind, from, to, points };
            let carries = match &shape {
                Shape::Line { kind, .. } => content.transport(*kind).map_or(0, speed),
                Shape::Block { .. } => 0,
            };
            new.insert(entity, Standing { built: Built { team, site, shape }, solid: None, carries });
        }
        Ok(new)
    }
}

impl Default for Building {
    fn default() -> Self {
        Self::new()
    }
}

impl Solids for Building {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.blocks_in(area, |_, b| each(b));
    }
    fn belts(&self, area: &Box3, each: &mut dyn FnMut(&Box3, [i32; 2])) {
        for (entity, _) in self.line_grid.overlapping(area) {
            let Some(standing) = self.all.get(&entity).filter(|s| s.carries > 0) else { continue };
            let Shape::Line { points, .. } = &standing.built.shape else { continue };
            for ends in points.windows(2) {
                let way = [ends[1].x - ends[0].x, ends[1].z - ends[0].z].map(i64::from);
                let long = i64::try_from(line::length(ends)).unwrap_or(i64::MAX).max(1);
                let moves = way.map(|v| (v * i64::from(standing.carries) / long) as i32);
                line::pieces(ends[0], ends[1]).filter(|(_, b)| b.overlaps(area)).for_each(|(_, b)| each(&b, moves));
            }
        }
    }
    fn ladders(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        for (entity, whole) in self.grid.overlapping(area) {
            let solid = self.all.get(&entity).and_then(|s| s.solid.as_ref());
            if solid.is_some_and(|s| s.climb && !s.broken) {
                each(&whole);
            }
        }
    }
}

/// Only what one team has built.
pub struct OfTeam<'a> {
    building: &'a Building,
    team: TeamId,
}

impl Building {
    pub fn of(&self, team: TeamId) -> OfTeam<'_> {
        OfTeam { building: self, team }
    }
}

impl Solids for OfTeam<'_> {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        let own = |e| self.building.get(e).is_some_and(|b| b.team == self.team);
        self.building.blocks_in(area, |e, b| {
            if own(e) {
                each(b);
            }
        });
    }
}
