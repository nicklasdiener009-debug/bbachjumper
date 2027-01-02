//! What players have marked in their bags, by the kind of thing: a favourite, which only a client shows, or locked.
//! A locked thing is not dropped, sold, used up or put away until the lock is off. The world keeps the marks; a bag
//! knows only its locks, which `lock_bags` hands to it, also to one that was filled anew.

use crate::World;
use ff_api::{PlayerId, Refusal};
use ff_content::ItemId;
use std::collections::BTreeMap;

pub const FAVOURITE: u8 = 1;
pub const LOCKED: u8 = 2;

pub(crate) type Marks = BTreeMap<ItemId, u8>;

impl World {
    /// The marks of a player, by kind of thing. None without any.
    pub fn marks(&self, player: PlayerId) -> impl Iterator<Item = (ItemId, u8)> + '_ {
        self.keeps.get(&player).into_iter().flat_map(|marks| marks.iter().map(|(item, mark)| (*item, *mark)))
    }

    pub(crate) fn keep(&mut self, player: PlayerId, item: ItemId, mark: u8) -> Result<(), Refusal> {
        self.content.item(item).ok_or(Refusal::NoSuchThing {})?;
        if mark > LOCKED {
            return Err(Refusal::Invalid {});
        }
        let marks = self.keeps.entry(player).or_default();
        match mark {
            0 => marks.remove(&item),
            _ => marks.insert(item, mark),
        };
        self.lock_bag(player);
        if self.keeps.get(&player).is_some_and(Marks::is_empty) {
            self.keeps.remove(&player);
        }
        Ok(())
    }

    fn lock_bag(&mut self, player: PlayerId) {
        let Some(marks) = self.keeps.get(&player) else { return };
        if let Some(bag) = self.players.bag_mut(player) {
            bag.set_locked(marks.iter().filter(|(_, mark)| **mark == LOCKED).map(|(item, _)| *item));
        }
    }

    pub(crate) fn lock_bags(&mut self) {
        let players: Vec<PlayerId> = self.keeps.keys().copied().collect();
        players.into_iter().for_each(|player| self.lock_bag(player));
    }
}
