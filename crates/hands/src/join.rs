//! Lines that a thing in hand brings along: where an opening of what is placed looks straight at
//! one that fits, the line between them comes with the click. So a row of splitters before a row
//! of machines is a bus at once, and copies that stand side by side are one factory.

use crate::scene::body_of;
use crate::section::{End, Run, Section};
use crate::{Scene, Socket};
use ff_api::{Box3, BuildKind, EntityId};
use ff_base::Pos;
use ff_content::{Content, Flow, PortKind, TransportId, TransportKind};
use std::collections::{BTreeMap, BTreeSet};

/// The shortest and longest line that comes by itself. Farther apart nobody means it.
const SHORTEST: i32 = 500;
const LONGEST: i32 = 8000;
/// Half as wide and high as this is what a line needs, as in `ff-building`.
const HALF_WIDTH: i32 = 500;
const HALF_HEIGHT: i32 = 200;
/// It climbs by at most one part in so many.
const STEEPEST: i32 = 2;
/// Machines of a row stand at most so much higher or lower than each other.
const UNEVEN: i32 = 2000;

/// Whether the simulation would let a line of this kind through these points, which ends at
/// these things that stand already.
pub type Free<'a> = &'a dyn Fn(TransportId, &[Pos], [Option<EntityId>; 2]) -> bool;

/// The belt, pipe and shaft that were in hand last. Only what somebody has used comes by itself.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Lines([Option<TransportId>; 3]);

/// Which of the three a transport is.
fn sort(content: &Content, id: TransportId) -> Option<PortKind> {
    match content.transport(id)?.kind {
        TransportKind::Belt => Some(PortKind::Belt),
        TransportKind::Pipe => Some(PortKind::Pipe),
        TransportKind::Shaft => Some(PortKind::Shaft),
        _ => None,
    }
}

fn place(kind: PortKind) -> usize {
    match kind {
        PortKind::Belt => 0,
        PortKind::Pipe => 1,
        PortKind::Shaft => 2,
    }
}

impl Lines {
    pub(crate) fn used(&mut self, content: &Content, id: TransportId) {
        if let Some(kind) = sort(content, id) {
            self.0[place(kind)] = Some(id);
        }
    }

    /// A copy goes on in the lines that it is made of.
    fn like(mut self, content: &Content, section: &Section) -> Self {
        section.runs.iter().rev().for_each(|r| self.used(content, r.kind));
        self
    }
}

/// An opening that no line hangs on.
#[derive(Clone, Copy)]
struct Open {
    end: End,
    entity: Option<EntityId>,
    kind: PortKind,
    flow: Flow,
    pos: Pos,
    out: Pos,
    /// Of a splitter, a post, a coupling: something that only passes goods or force on.
    junction: bool,
}

impl Open {
    fn standing(scene: &Scene, s: &Socket) -> Self {
        let junction = scene.get(s.port.entity).is_some_and(|t| {
            use crate::What::Block;
            matches!(&t.what, Block { kind: BuildKind::Junction { .. }, .. })
        });
        let (end, entity) = (End::Thing(s.port), Some(s.port.entity));
        Self { end, entity, kind: s.kind, flow: s.flow, pos: s.pos, out: s.out, junction }
    }

    /// How far the other one is, if they look straight at each other.
    fn faces(&self, other: &Self) -> Option<i32> {
        let d = Pos::new(other.pos.x - self.pos.x, other.pos.y - self.pos.y, other.pos.z - self.pos.z);
        let far = d.x * self.out.x + d.y * self.out.y + d.z * self.out.z;
        // On rough land the two stand on different steps: the line may climb a little.
        let climbs = if self.out.y == 0 { d.y } else { 0 };
        let straight = d == Pos::new(self.out.x * far, self.out.y * far + climbs, self.out.z * far);
        let straight = straight && climbs.abs() <= far / STEEPEST;
        let back = other.out == Pos::new(-self.out.x, -self.out.y, -self.out.z);
        (straight && back && (SHORTEST..=LONGEST).contains(&far)).then_some(far)
    }

    /// Belts and pipes never run by themselves from one machine to the next: what one makes is
    /// seldom what the other needs. Shafts turn a whole row, but they only come within what is
    /// placed together, so that no two networks become one unasked.
    fn suits(&self, other: &Self) -> bool {
        self.kind == other.kind
            && match self.kind {
                PortKind::Shaft => self.entity.is_none() && other.entity.is_none(),
                _ => {
                    let forth = self.flow.fits(Flow::Out) && other.flow.fits(Flow::In);
                    let back = self.flow.fits(Flow::In) && other.flow.fits(Flow::Out);
                    (forth || back) && (self.junction || other.junction)
                }
            }
    }
}

/// The openings of a section that are still free.
fn open(content: &Content, section: &Section) -> Vec<Open> {
    let used: BTreeSet<(usize, u8)> = section
        .runs
        .iter()
        .flat_map(|r| [r.from, r.to])
        .filter_map(|e| if let End::Part(n, port) = e { Some((n, port)) } else { None })
        .collect();
    let mut all = vec![];
    for (n, part) in section.parts.iter().enumerate() {
        let Some((_, ports)) = body_of(content, &part.kind) else { continue };
        let junction = matches!(part.kind, BuildKind::Junction { .. });
        for (i, p) in ports.iter().enumerate().filter(|(i, _)| !used.contains(&(n, *i as u8))) {
            let (pos, out) = (part.pos.plus(p.pos.quarter_turns(part.turn)), p.out.quarter_turns(part.turn));
            all.push(Open { end: End::Part(n, i as u8), entity: None, kind: p.kind, flow: p.flow, pos, out, junction });
        }
    }
    all
}

/// Around a way of one stretch, its two ends.
fn reach(a: Pos, b: Pos, wide: i32, high: i32) -> Box3 {
    Box3 {
        low: Pos::new(a.x.min(b.x) - wide, a.y.min(b.y) - high, a.z.min(b.z) - wide),
        high: Pos::new(a.x.max(b.x) + wide, a.y.max(b.y) + high, a.z.max(b.z) + wide),
    }
}

/// The lines that come along with `section` where it stands now.
pub(crate) fn joins(content: &Content, scene: &Scene, section: &Section, lines: Lines, free: Free) -> Vec<Run> {
    let lines = lines.like(content, section);
    let mine = open(content, section);
    // Two that look at each other lie on one line, seen from above. Its place across is their key.
    let key = |o: &Open| {
        let across = |step: i32, v: i32| if step == 0 { v } else { 0 };
        let axis = (o.out.x.abs(), o.out.y.abs());
        (place(o.kind), axis, across(o.out.x, o.pos.x), across(o.out.z, o.pos.z))
    };
    let mut rows: BTreeMap<_, Vec<usize>> = BTreeMap::new();
    mine.iter().enumerate().for_each(|(i, o)| rows.entry(key(o)).or_default().push(i));
    let spaces: Vec<Option<Box3>> = (0..section.parts.len()).map(|i| section.space(content, i)).collect();
    let (mut taken, mut hung) = (BTreeSet::new(), BTreeSet::new());
    let mut new = vec![];
    for (i, a) in mine.iter().enumerate() {
        let Some(kind) = lines.0[place(a.kind)].filter(|_| !taken.contains(&i)) else { continue };
        let far = a.pos.plus(Pos::new(a.out.x * LONGEST, a.out.y * LONGEST, a.out.z * LONGEST));
        let theirs = scene.sockets(&reach(a.pos, far, 0, 0), a.kind);
        let others = rows[&key(a)].iter().map(|n| (Some(*n), mine[*n]));
        let others = others.chain(theirs.iter().map(|s| (None, Open::standing(scene, s))));
        // The nearest decides, also when it doesn't suit: nothing reaches past it.
        let nearest = others.filter_map(|(n, b)| Some((a.faces(&b)?, n, b)));
        let nearest = nearest.min_by_key(|(far, _, b)| (*far, b.pos.y.abs_diff(a.pos.y)));
        let Some((_, n, b)) = nearest else { continue };
        let theirs = |e: End| if let End::Thing(port) = e { Some(port) } else { None };
        let busy = theirs(b.end).is_some_and(|p| hung.contains(&p)) || n.is_some_and(|n| taken.contains(&n));
        if busy || !a.suits(&b) {
            continue;
        }
        let (from, to) = if a.flow.fits(Flow::Out) && b.flow.fits(Flow::In) || a.kind == PortKind::Shaft {
            (*a, b)
        } else {
            (b, *a)
        };
        let points = vec![from.pos, to.pos];
        let way = reach(from.pos, to.pos, HALF_WIDTH, HALF_HEIGHT);
        let own = |part: usize| [from.end, to.end].iter().any(|e| matches!(e, End::Part(n, _) if *n == part));
        let blocked = spaces.iter().enumerate().any(|(i, s)| !own(i) && s.is_some_and(|s| s.overlaps(&way)));
        if blocked || !free(kind, &points, [from.entity, to.entity]) {
            continue;
        }
        taken.insert(i);
        taken.extend(n);
        hung.extend(theirs(b.end));
        new.push(Run { kind, from: from.end, to: to.end, points, was: None });
    }
    new
}

/// How far sideways a thing in hand moves so that its openings look straight at a neighbour's.
const NUDGE: i32 = 1000;

/// Where a machine or junction held at `pos` stands if one of its openings is to look straight at
/// one of a thing that stands and fits it: the smallest move sideways, then the nearest opening.
/// `None` when it is lined up already, nothing is near enough, or the move would put it into
/// something.
pub(crate) fn line_up(content: &Content, scene: &Scene, kind: &BuildKind, pos: Pos, turn: u8) -> Option<Pos> {
    let (size, ports) = body_of(content, kind)?;
    let mut best: Option<((i32, i32), Pos)> = None;
    for p in ports {
        let (at, out) = (pos.plus(p.pos.quarter_turns(turn)), p.out.quarter_turns(turn));
        if out.y != 0 {
            continue;
        }
        let across = Pos::new(out.z.abs(), 0, out.x.abs());
        let far = at.plus(Pos::new(out.x * LONGEST, 0, out.z * LONGEST));
        let around = reach(at, far, NUDGE, UNEVEN);
        for s in scene.sockets(&around, p.kind) {
            let back = s.out == Pos::new(-out.x, 0, -out.z);
            let fits = p.kind == PortKind::Shaft
                || p.flow.fits(Flow::Out) && s.flow.fits(Flow::In)
                || p.flow.fits(Flow::In) && s.flow.fits(Flow::Out);
            let d = Pos::new(s.pos.x - at.x, s.pos.y - at.y, s.pos.z - at.z);
            let distance = d.x * out.x + d.z * out.z;
            let off = d.x * across.x + d.z * across.z;
            if !back || !fits || !(SHORTEST..=LONGEST).contains(&distance) || off.abs() > NUDGE {
                continue;
            }
            let moved = pos.plus(Pos::new(across.x * off, 0, across.z * off));
            let rank = (off.abs(), distance);
            if best.is_none_or(|(b, _)| rank < b) {
                best = Some((rank, moved));
            }
        }
    }
    let (_, moved) = best.filter(|(_, moved)| *moved != pos)?;
    let space = Box3::standing(moved, size, turn);
    let blocked = scene.near(&space).iter().any(|e| scene.get(*e).is_some_and(|t| t.bounds.overlaps(&space)));
    (!blocked).then_some(moved)
}

/// How far apart junctions of a row have to stand to feed the same opening of one machine after
/// the other, when the first of them looks straight at such a machine. `way` is where the row goes.
pub(crate) fn step_beside(content: &Content, scene: &Scene, first: &Section, way: Pos, least: i32) -> Option<i32> {
    let along = |p: Pos| p.x * way.x + p.z * way.z;
    let mut best = None;
    for a in open(content, first).iter().filter(|o| along(o.out) == 0 && o.out.y == 0) {
        let far = a.pos.plus(Pos::new(a.out.x * LONGEST, 0, a.out.z * LONGEST));
        let near = scene.sockets(&reach(a.pos, far, 0, 0), a.kind);
        let faced = near.iter().map(|s| (s, Open::standing(scene, s))).filter(|(_, b)| a.suits(b));
        let Some((_, met)) = faced.filter_map(|(s, b)| Some((a.faces(&b)?, s))).min_by_key(|(far, _)| *far) else {
            continue;
        };
        let end = met.pos.plus(Pos::new(way.x * WIDEST, 0, way.z * WIDEST));
        let next = scene.sockets(&reach(met.pos, end, 0, 0), a.kind).into_iter().filter_map(|s| {
            let d = Pos::new(s.pos.x - met.pos.x, s.pos.y - met.pos.y, s.pos.z - met.pos.z);
            let step = along(d);
            let in_row = d == Pos::new(way.x * step, d.y, way.z * step) && d.y.abs() <= UNEVEN;
            let in_row = in_row && s.port.entity != met.port.entity;
            let same = s.port.port == met.port.port && s.out == met.out && s.flow == met.flow;
            (in_row && same && step >= least).then_some(step)
        });
        best = best.into_iter().chain(next).min();
    }
    best
}

/// Machines farther apart than this are no row.
const WIDEST: i32 = 20_000;
