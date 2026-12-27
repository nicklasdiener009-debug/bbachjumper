//! What hands get: a tree wants an axe and rock a pickaxe, rarer ores a better one. The best tool in the bag is used
//! by itself; a player's own piece of gear counts like one in the bag. Without one, sticks and loose stones come off, which make the first tools. The rule itself is
//! `Content::by_hand`, so that the client shows the same.

use crate::World;
use ff_api::PlayerId;
use ff_content::{ByHand, ItemId};

impl World {
    pub(crate) fn by_hand(&self, player: PlayerId, item: ItemId) -> ByHand {
        let bag = self.players.get(player).map(|p| &p.bag);
        let own = |i| u32::from(self.pieces(player).iter().any(|p| p.item == i));
        self.content.by_hand(item, |i| bag.map_or(0, |b| b.count(i)) + own(i))
    }

    /// The tool that waits in somebody's hand, who used `last` one the last time.
    pub fn tool_at_hand(&self, player: PlayerId, last: Option<ItemId>) -> Option<ItemId> {
        let bag = self.players.get(player)?.bag.slots();
        self.content.tool_at_hand(last, bag.iter().flatten().map(|s| s.item))
    }

    /// The tool in the hands of somebody who gathers right now.
    pub fn tool_used(&self, player: PlayerId) -> Option<ItemId> {
        let (_, item) = self.players.miners().find(|(who, _)| *who == player)?;
        self.by_hand(player, item).tool
    }

    /// Before the players move, after their paces are set: who lost the tool stops.
    pub(crate) fn set_tool_paces(&mut self) {
        let miners: Vec<_> = self.players.miners().collect();
        for (player, item) in miners {
            if self.by_hand(player, item).item != item {
                self.players.stop_mining(player);
            }
        }
    }
}
