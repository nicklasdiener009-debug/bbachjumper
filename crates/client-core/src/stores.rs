//! What lies in the own chests within reach of the hands: making by hand takes from there what the bag lacks.

use crate::view::HAND_REACH_MM;
use crate::Client;
use ff_content::ItemId;
use std::collections::BTreeMap;

impl Client {
    /// The goods in the own team's chests in reach, as the server would find them. Empty on an expedition.
    pub fn goods_in_reach(&self) -> BTreeMap<ItemId, u32> {
        let (view, mut all) = (&self.view, BTreeMap::new());
        for chest in view.building.chests_near(&view.content, view.team, view.walker.pos, HAND_REACH_MM) {
            let Some((factory, ..)) = self.factory(chest) else { continue };
            for there in factory.takeable(&view.content, chest) {
                let sum: &mut u32 = all.entry(there.item).or_default();
                *sum = sum.saturating_add(there.amount);
            }
        }
        all
    }
}
