//! A team's exhibit (a picture of a few of its own buildings that other teams may look at). It is a copy made when it
//! is taken: kinds and relative places only. Nothing in it can be used, taken or found.

use crate::commands::Who;
use crate::World;
use ff_api::{EntityId, Marked, Refusal, ShowPiece, ShowSeen, TeamId};
use ff_base::{wire_struct, Pos, Wire};
use ff_building::Shape;
use std::collections::BTreeMap;

/// So many exhibits one player is told of at most, the own one first: more than a world has teams.
const MOST_SEEN: usize = 16;
/// So many points all lines of an exhibit have together at most.
const MOST_POINTS: usize = 128;

wire_struct! {
    pub struct Exhibit {
        pub pieces: Vec<ShowPiece>,
        pub detail: u8,
        pub open: bool,
        pub crest: bool,
    }
}

pub(crate) type State = BTreeMap<TeamId, Exhibit>;

impl World {
    pub(crate) fn exhibit(&mut self, who: Who, marked: &Marked, detail: EntityId) -> Result<(), Refusal> {
        let mut shapes = Vec::new();
        for entity in marked.iter() {
            let built = self.building.get(entity).ok_or(Refusal::NoSuchThing {})?;
            if built.team != who.team {
                return Err(Refusal::NotYours {});
            }
            // An outline is not built yet.
            if self.outlines.contains_key(&entity) {
                return Err(Refusal::NotPossibleHere {});
            }
            shapes.push((entity, built.shape.clone()));
        }
        let points = |shape: &Shape| match shape {
            Shape::Block { pos, .. } => vec![*pos],
            Shape::Line { points, .. } => points.clone(),
        };
        let all: Vec<Pos> = shapes.iter().flat_map(|(_, s)| points(s)).collect();
        let lines = |(_, s): &(EntityId, Shape)| if matches!(s, Shape::Line { .. }) { points(s).len() } else { 0 };
        if shapes.iter().map(lines).sum::<usize>() > MOST_POINTS {
            return Err(Refusal::Invalid {});
        }
        let low = all.iter().copied().reduce(|a, b| Pos::new(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)));
        let low = low.ok_or(Refusal::Invalid {})?;
        let span = self.number("exhibit_span_mm", 40_000) as i64;
        let wide = |p: &Pos| {
            [(p.x, low.x), (p.y, low.y), (p.z, low.z)].iter().any(|&(a, b)| i64::from(a) - i64::from(b) > span)
        };
        if all.iter().any(wide) {
            return Err(Refusal::TooFar {});
        }
        let from = |p: Pos| Pos::new(p.x - low.x, p.y - low.y, p.z - low.z);
        let shown = |shape: &Shape| match shape {
            Shape::Block { kind, pos, turn } => ShowPiece::Block { kind: kind.clone(), at: from(*pos), turn: *turn },
            Shape::Line { kind, points, .. } => {
                ShowPiece::Line { kind: *kind, points: points.iter().map(|p| from(*p)).collect() }
            }
        };
        // In an order of their own: ids would tell what was built first.
        let mut pieces: Vec<(Vec<u8>, bool, ShowPiece)> = shapes
            .iter()
            .map(|(entity, shape)| {
                let piece = shown(shape);
                (piece.to_bytes(), *entity != detail, piece)
            })
            .collect();
        pieces.sort_by(|a, b| (&a.0, a.1).cmp(&(&b.0, b.1)));
        let detail = shapes.iter().any(|(e, _)| *e == detail).then(|| pieces.iter().position(|p| !p.1));
        let detail = detail.flatten().ok_or(Refusal::Invalid {})? as u8;
        let pieces = pieces.into_iter().map(|p| p.2).collect();
        self.exhibits.insert(who.team, Exhibit { pieces, detail, open: false, crest: false });
        Ok(())
    }

    pub(crate) fn show_exhibit(&mut self, team: TeamId, open: bool, crest: bool) -> Result<(), Refusal> {
        let exhibit = self.exhibits.get_mut(&team).ok_or(Refusal::NoSuchThing {})?;
        (exhibit.open, exhibit.crest) = (open, crest);
        Ok(())
    }

    pub(crate) fn end_exhibit(&mut self, team: TeamId) -> Result<(), Refusal> {
        self.exhibits.remove(&team).map(drop).ok_or(Refusal::NoSuchThing {})
    }

    /// Whether every loaded exhibit could have been taken: a save may be damaged.
    pub(crate) fn exhibits_fit(&self) -> bool {
        let points = |p: &ShowPiece| if let ShowPiece::Line { points, .. } = p { points.len() } else { 0 };
        let fits = |e: &Exhibit| {
            (1..=Marked::MOST).contains(&e.pieces.len())
                && usize::from(e.detail) < e.pieces.len()
                && e.pieces.iter().map(points).sum::<usize>() <= MOST_POINTS
        };
        self.exhibits.values().all(fits)
    }

    /// The team's own exhibit, then those that others have opened. The others are in an order of their content, so that
    /// it says nothing about whose they are.
    pub fn exhibits(&self, team: TeamId) -> Vec<ShowSeen> {
        let seen = |(of, e): (&TeamId, &Exhibit)| ShowSeen {
            own: *of == team,
            open: e.open,
            crest: e.crest.then(|| self.crest(*of)),
            detail: e.detail,
            pieces: e.pieces.clone(),
        };
        let mut all: Vec<ShowSeen> = self.exhibits.iter().filter(|(of, e)| **of == team || e.open).map(seen).collect();
        all.sort_by_cached_key(|s| (!s.own, s.to_bytes()));
        all.truncate(MOST_SEEN);
        all
    }
}
