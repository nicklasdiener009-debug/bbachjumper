//! What hands get: a tree wants an axe and rock a pickaxe, rarer ores a better one. The best tool in the bag is used
//! by itself. Without one, sticks and loose stones come off, which make the first tools. The rule itself is
//! `Content::by_hand`, so that the client shows the same.

use crate::World;
use ff_api::PlayerId;
use ff_content::{ByHand, ItemId};
use ff_players::Pace;

impl World {
    pub(crate) fn by_hand(&self, player: PlayerId, item: ItemId) -> ByHand {
        let bag = self.players.get(player).map(|p| &p.bag);
        self.content.by_hand(item, |i| bag.map_or(0, |b| b.count(i)))
    }

    /// The tool in the hands of somebody who gathers right now.
    pub fn tool_used(&self, player: PlayerId) -> Option<ItemId> {
        let (_, item) = self.players.miners().find(|(who, _)| *who == player)?;
        self.by_hand(player, item).tool
    }

    /// Before the players move: whoever gathers does so at the pace of their tool. Who lost it stops.
    pub(crate) fn set_tool_paces(&mut self) {
        let miners: Vec<_> = self.players.miners().collect();
        for (player, item) in miners {
            let by = self.by_hand(player, item);
            if by.item != item {
                self.players.stop_mining(player);
                continue;
            }
            let k = self.knack(player);
            let gather = k.gather_pct * by.pace_pct / 100;
            self.players.set_pace(player, Pace { walk: k.walk_pct, hand: k.hand_pct, gather });
        }
    }
}
