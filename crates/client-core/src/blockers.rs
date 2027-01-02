//! What a thing would collide with, so that the preview can show it.

use crate::{Client, Shape};
use ff_api::{BuildKind, EntityId};
use ff_base::Pos;
use std::collections::BTreeSet;

impl Client {
    /// The built things that reach into where a block of this size would stand, in the order of their ids. Only whole
    /// boxes are compared. Walls and floors that meet are how houses are built, so among them they count only when
    /// nothing else is there. Land, belts and bodies are not named.
    pub fn in_the_way(&self, kind: &BuildKind, places: &[Pos], turn: u8, size: Pos) -> Vec<EntityId> {
        let (x, z) = if turn % 2 == 1 { (size.z, size.x) } else { (size.x, size.z) };
        let building = self.building();
        let (mut all, mut joined) = (BTreeSet::new(), BTreeSet::new());
        let structure = matches!(kind, BuildKind::Structure { .. });
        for at in places {
            let (low, high) = ([at.x - x / 2, at.y, at.z - z / 2], [at.x + x / 2, at.y + size.y, at.z + z / 2]);
            let area =
                ff_api::Box3 { low: Pos::new(low[0], low[1], low[2]), high: Pos::new(high[0], high[1], high[2]) };
            for entity in building.blocks_near(&area) {
                if !building.solid(entity).is_some_and(|b| b.overlaps(&area)) {
                    continue;
                }
                let other = building.get(entity).map(|b| &b.shape);
                let both = structure && matches!(other, Some(Shape::Block { kind: BuildKind::Structure { .. }, .. }));
                if both { &mut joined } else { &mut all }.insert(entity);
            }
        }
        if all.is_empty() {
            all = joined;
        }
        all.into_iter().collect()
    }
}
