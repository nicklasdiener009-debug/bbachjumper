//! A piece of a factory as a plan: what stands where, what runs between, and what the
//! machines make. Copying, pasting, rows and undoing all speak in sections.

use crate::scene::body_of;
use crate::{Scene, What};
use ff_api::{Box3, BuildKind, EntityId, Filter, PortRef, Signal};
use ff_base::Pos;
use ff_content::{Content, RecipeId, TransportId};
use std::collections::{BTreeMap, BTreeSet};

/// So much one section may hold, lines included.
pub const MOST_PIECES: usize = 400;
/// The anchor lies on this grid, so that what stood on the grid does so again.
const LATTICE: i32 = 500;

/// How something that stands is set. A copy is set the same way.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Setting {
    pub recipe: Option<RecipeId>,
    /// In percent, only where it isn't 100.
    pub speed: Option<u8>,
    /// What each exit of a sorter or splitter lets through, only where it isn't anything.
    pub filters: Vec<(u8, Filter)>,
    /// What a watcher or gate waits for, only where it isn't what a new one does.
    pub signal: Option<Signal>,
    /// From where signal ropes lead to it, by the names of what stands. In a section they are [`Section::ropes`].
    pub tied: Vec<EntityId>,
}

/// Something that stands.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Part {
    pub kind: BuildKind,
    pub pos: Pos,
    pub turn: u8,
    pub set: Setting,
    /// What it was before it was taken away, when it is to come back.
    pub was: Option<EntityId>,
}

/// Where a line ends.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    /// At a part of the section, by its number, and which of its ports.
    Part(usize, u8),
    /// At something that stands already.
    Thing(PortRef),
}

/// A belt, lift, pipe or shaft.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Run {
    pub kind: TransportId,
    pub from: End,
    pub to: End,
    /// All of them, the ports included.
    pub points: Vec<Pos>,
    pub was: Option<EntityId>,
}

/// Where a signal rope comes from: a part of the section, or a belt that is watched.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tie {
    Part(usize),
    Run(usize),
}

/// A signal rope between pieces of a section. It always ends at a part.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rope {
    pub from: Tie,
    pub to: usize,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Section {
    pub parts: Vec<Part>,
    pub runs: Vec<Run>,
    /// Only those between the pieces: what leads out of the section is not part of it.
    pub ropes: Vec<Rope>,
}

impl Section {
    /// These things as they stand, with the lines among them. `None` when there is nothing.
    pub fn of(scene: &Scene, entities: &BTreeSet<EntityId>, setting: &dyn Fn(EntityId) -> Setting) -> Option<Self> {
        let mut new = Self::default();
        let mut number = BTreeMap::new();
        let things = || entities.iter().filter_map(|e| Some((*e, &scene.get(*e)?.what)));
        for (entity, what) in things() {
            if let What::Block { kind, pos, turn } = what {
                number.insert(entity, new.parts.len());
                let (kind, was) = (kind.clone(), Some(entity));
                new.parts.push(Part { kind, pos: *pos, turn: *turn, set: setting(entity), was });
            }
        }
        for (entity, what) in things() {
            if let What::Line { kind, from, to, points } = what {
                let end = |p: &PortRef| number.get(&p.entity).map_or(End::Thing(*p), |n| End::Part(*n, p.port));
                let (from, to, was) = (end(from), end(to), Some(entity));
                new.runs.push(Run { kind: *kind, from, to, points: points.clone(), was });
            }
        }
        let belt: BTreeMap<EntityId, usize> =
            new.runs.iter().enumerate().filter_map(|(i, r)| Some((r.was?, i))).collect();
        for (to, part) in new.parts.iter_mut().enumerate() {
            for from in std::mem::take(&mut part.set.tied) {
                let part = number.get(&from).map(|n| Tie::Part(*n));
                if let Some(from) = part.or_else(|| belt.get(&from).map(|n| Tie::Run(*n))) {
                    new.ropes.push(Rope { from, to });
                }
            }
        }
        (!new.is_empty()).then_some(new)
    }

    /// A plan to build elsewhere: around its own middle, on the ground, and without lines
    /// that would end in the air. `None` when nothing is left.
    pub fn loose(mut self, content: &Content) -> Option<Self> {
        let stays = |r: &Run| [r.from, r.to].iter().all(|e| matches!(e, End::Part(..)));
        let mut number = BTreeMap::new();
        for (i, _) in self.runs.iter().enumerate().filter(|(_, r)| stays(r)) {
            number.insert(i, number.len());
        }
        self.runs.retain(stays);
        self.ropes.retain_mut(|r| match r.from {
            Tie::Part(_) => true,
            Tie::Run(n) => number.get(&n).map(|new| r.from = Tie::Run(*new)).is_some(),
        });
        self.parts.iter_mut().for_each(|p| p.was = None);
        self.runs.iter_mut().for_each(|r| r.was = None);
        let around = self.bounds(content)?;
        let middle = |a: i32, b: i32| (a + (b - a) / 2).div_euclid(LATTICE) * LATTICE;
        let (x, z) = (middle(around.low.x, around.high.x), middle(around.low.z, around.high.z));
        Some(self.at(Pos::new(-x, -around.low.y, -z), 0))
    }

    /// The same, turned around the middle of its own places and then moved.
    pub fn at(&self, by: Pos, turn: u8) -> Self {
        let place = |p: Pos| p.quarter_turns(turn).plus(by);
        let mut new = self.clone();
        for part in &mut new.parts {
            (part.pos, part.turn) = (place(part.pos), (part.turn + turn) % 4);
        }
        for p in new.runs.iter_mut().flat_map(|r| &mut r.points) {
            *p = place(*p);
        }
        new
    }

    /// Left for right, for houses. `None` when there is a machine, a junction or a line in it:
    /// their openings can't change sides.
    pub fn mirrored(&self, content: &Content) -> Option<Self> {
        let house = self.parts.iter().all(|p| matches!(p.kind, BuildKind::Structure { .. }));
        if !house || !self.runs.is_empty() {
            return None;
        }
        let mut new = self.clone();
        for part in &mut new.parts {
            // A piece with a high side, as half a gable, is its own mirror image turned about.
            let about = if one_sided(content, &part.kind) { 2 } else { 0 };
            (part.pos.x, part.turn) = (-part.pos.x, (4 - part.turn + about) % 4);
        }
        Some(new)
    }

    pub fn len(&self) -> usize {
        self.parts.len() + self.runs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The space of one part. `None` for what this content doesn't know.
    pub fn space(&self, content: &Content, part: usize) -> Option<Box3> {
        let p = self.parts.get(part)?;
        body_of(content, &p.kind).map(|(size, _)| Box3::standing(p.pos, size, p.turn))
    }

    /// Around everything that stands. Lines may reach out of it.
    pub fn bounds(&self, content: &Content) -> Option<Box3> {
        let spaces = (0..self.parts.len()).filter_map(|i| self.space(content, i));
        spaces.reduce(|a, b| Box3 {
            low: Pos::new(a.low.x.min(b.low.x), a.low.y.min(b.low.y), a.low.z.min(b.low.z)),
            high: Pos::new(a.high.x.max(b.high.x), a.high.y.max(b.high.y), a.high.z.max(b.high.z)),
        })
    }

    /// Only these parts and lines, by their numbers. A line ends then at what the other
    /// parts were, and goes with them when they were nothing. `None` when nothing is left.
    pub fn only(&self, part: &dyn Fn(usize) -> bool, run: &dyn Fn(usize) -> bool) -> Option<Self> {
        let mut number = BTreeMap::new();
        for i in (0..self.parts.len()).filter(|i| part(*i)) {
            number.insert(i, number.len());
        }
        let end = |e: End| match e {
            End::Part(n, port) => match (number.get(&n), self.parts.get(n).and_then(|p| p.was)) {
                (Some(new), _) => Some(End::Part(*new, port)),
                (None, was) => was.map(|entity| End::Thing(PortRef { entity, port })),
            },
            End::Thing(_) => Some(e),
        };
        let cut = |r: &Run| Some(Run { from: end(r.from)?, to: end(r.to)?, ..r.clone() });
        let (mut runs, mut run_number) = (vec![], BTreeMap::new());
        for i in (0..self.runs.len()).filter(|i| run(*i)) {
            if let Some(kept) = cut(&self.runs[i]) {
                run_number.insert(i, runs.len());
                runs.push(kept);
            }
        }
        let rope = |r: &Rope| {
            let from = match r.from {
                Tie::Part(n) => Tie::Part(*number.get(&n)?),
                Tie::Run(n) => Tie::Run(*run_number.get(&n)?),
            };
            Some(Rope { from, to: *number.get(&r.to)? })
        };
        let new = Self {
            parts: number.keys().map(|i| self.parts[*i].clone()).collect(),
            runs,
            ropes: self.ropes.iter().filter_map(rope).collect(),
        };
        (!new.is_empty()).then_some(new)
    }

    /// Both as one. Lines that ended at something which is now a part of it end there.
    pub fn join(&mut self, other: Self) {
        let (first, first_run) = (self.parts.len(), self.runs.len());
        self.ropes.extend(other.ropes.into_iter().map(|r| {
            let from = match r.from {
                Tie::Part(n) => Tie::Part(n + first),
                Tie::Run(n) => Tie::Run(n + first_run),
            };
            Rope { from, to: r.to + first }
        }));
        self.parts.extend(other.parts);
        self.runs.extend(other.runs.into_iter().map(|mut r| {
            for end in [&mut r.from, &mut r.to] {
                if let End::Part(n, _) = end {
                    *n += first;
                }
            }
            r
        }));
        let number: BTreeMap<EntityId, usize> =
            self.parts.iter().enumerate().filter_map(|(i, p)| Some((p.was?, i))).collect();
        for end in self.runs.iter_mut().flat_map(|r| [&mut r.from, &mut r.to]) {
            if let End::Thing(port) = *end {
                if let Some(n) = number.get(&port.entity) {
                    *end = End::Part(*n, port.port);
                }
            }
        }
    }

    /// Whether one of these parts holds this one up.
    pub fn carried_by(&self, content: &Content, part: usize, others: &[usize]) -> bool {
        let Some(me) = self.space(content, part) else { return false };
        others.iter().filter(|i| **i != part).filter_map(|i| self.space(content, *i)).any(|b| {
            b.high.y == me.low.y
                && b.low.x < me.high.x
                && me.low.x < b.high.x
                && b.low.z < me.high.z
                && me.low.z < b.high.z
        })
    }
}

/// Whether the left of a structure differs from its right.
fn one_sided(content: &Content, kind: &BuildKind) -> bool {
    let BuildKind::Structure { id } = kind else { return false };
    content.structure(*id).is_some_and(|s| {
        let mirror = |(low, high): &(Pos, Pos)| (Pos::new(-high.x, low.y, low.z), Pos::new(-low.x, high.y, high.z));
        s.boxes.iter().any(|b| !s.boxes.contains(&mirror(b)))
    })
}
