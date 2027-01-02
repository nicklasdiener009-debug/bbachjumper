//! The feet under what hangs over uneven land, and what makes a place too steep. The sums are those of the rules, see
//! `crates/building/src/footing.rs`; the server hears nothing of it.

use crate::hands::Planned;
use crate::Client;
use ff_api::EntityId;
use ff_building::{Foot, Shape, Steep};
use ff_hands::Ghost;

/// Of a whole area not every piece shows its feet before it stands.
const MOST_PIECES: usize = 40;

impl Client {
    /// The feet under something that stands.
    pub fn feet_of(&self, entity: EntityId) -> Vec<Foot> {
        let (view, at) = (&self.view, self.view.building.get(entity));
        let Some(Shape::Block { kind, pos, turn }) = at.map(|b| &b.shape) else { return vec![] };
        view.building.feet(&view.content, &*view.land, kind, *pos, *turn)
    }

    /// The feet under what a click would build, and the worst place of the land when that is what is wrong.
    pub(crate) fn footing(&self, plan: &Planned) -> (Vec<Foot>, Option<Steep>) {
        let view = &self.view;
        let pieces: Vec<_> = match &plan.ghost {
            Ghost::Block { kind, places, turn, .. } => places.iter().map(|pos| (kind, *pos, *turn)).collect(),
            Ghost::Section { section, .. } => section.parts.iter().map(|p| (&p.kind, p.pos, p.turn)).collect(),
            _ => vec![],
        };
        let pieces = pieces.into_iter().take(MOST_PIECES);
        if plan.allowed == Err(ff_api::Refusal::TooSteep {}) {
            let worst =
                pieces.filter_map(|(kind, pos, turn)| view.building.steep(&view.content, &*view.land, kind, pos, turn));
            return (vec![], worst.max_by_key(|s| (s.rises_mm - s.most_mm).abs()));
        }
        let feet = pieces.flat_map(|(kind, pos, turn)| view.building.feet(&view.content, &*view.land, kind, pos, turn));
        (feet.collect(), None)
    }
}
