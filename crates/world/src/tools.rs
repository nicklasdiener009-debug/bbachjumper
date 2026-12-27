//! What hands get: a tree wants an axe and rock a pickaxe, rarer ores a better one. The best tool in the bag is used
//! by itself; a player's own piece of gear counts like one in the bag. Without one, sticks and loose stones come off, which make the first tools. The rule itself is
//! `Content::by_hand`, so that the client shows the same.

use crate::World;
use ff_api::PlayerId;
use ff_content::{ByHand, ItemId};

impl World {
    pub(crate) fn by_hand(&self, player: PlayerId, item: ItemId) -> ByHand {
        self.content.by_hand(item, |i| self.tools_in_bag(player, i))
    }

    fn tools_in_bag(&self, player: PlayerId, item: ItemId) -> u32 {
        let bag = self.players.get(player).map(|p| &p.bag);
        let own = self.pieces(player).iter().any(|p| p.item == item);
        bag.map_or(0, |b| b.count(item)) + u32::from(own)
    }

    /// The tool that somebody takes up who strikes at nothing.
    pub fn best_tool(&self, player: PlayerId) -> Option<ItemId> {
        self.content.best_tool(|i| self.tools_in_bag(player, i))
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
