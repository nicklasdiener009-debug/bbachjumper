//! Packing lists: what somebody takes along, kept under a number and fetched from the own chests again. Nothing is made
//! or bought for it, and nothing goes along that the player did not see: `Pack` names the amounts itself, and either
//! all of them go into the bag or none does.

use crate::commands::Who;
use crate::{LoadError, World};
use ff_api::{EntityId, Event, PlayerId, Refusal, SiteChange, Stack, MOST_PACKING_LISTS};
use ff_content::{Amounts, ItemId};
use std::collections::BTreeMap;

/// The lists of each player, by their number. None is empty.
pub(crate) type Lists = BTreeMap<PlayerId, BTreeMap<u8, Amounts>>;

/// How many of each, over all the stacks.
fn summed(stacks: impl IntoIterator<Item = (ItemId, u32)>) -> BTreeMap<ItemId, u32> {
    let mut sum = BTreeMap::new();
    for (item, n) in stacks {
        let total: &mut u32 = sum.entry(item).or_default();
        *total = total.saturating_add(n);
    }
    sum
}

impl World {
    /// What a packing list of this player holds.
    pub fn packing_list(&self, player: PlayerId, list: u8) -> &[(ItemId, u32)] {
        self.packing.get(&player).and_then(|lists| lists.get(&list)).map_or(&[], |goods| goods)
    }

    pub(crate) fn tell_packing(&mut self, player: PlayerId) {
        let lists = self.packing.get(&player).cloned().unwrap_or_default();
        for (list, goods) in lists {
            self.tell(player, Event::PackingList { list, goods });
        }
    }

    pub(crate) fn save_packing(&mut self, who: Who, list: u8) -> Result<(), Refusal> {
        // A visitor is forgotten on leaving, and nothing of them may stay behind.
        if !self.has_chests(who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        if list >= MOST_PACKING_LISTS {
            return Err(Refusal::Invalid {});
        }
        let bag = &self.players.get(who.id).ok_or(Refusal::NotInGame {})?.bag;
        let goods: Amounts = summed(bag.slots().iter().flatten().map(|s| (s.item, s.amount))).into_iter().collect();
        let lists = self.packing.entry(who.id).or_default();
        if goods.is_empty() {
            lists.remove(&list);
        } else {
            lists.insert(list, goods.clone());
        }
        if lists.is_empty() {
            self.packing.remove(&who.id);
        }
        self.tell(who.id, Event::PackingList { list, goods });
        Ok(())
    }

    pub(crate) fn pack_list(&mut self, who: Who, list: u8, take: &[Stack]) -> Result<(), Refusal> {
        if !self.has_chests(who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        let wanted = summed(self.packing_list(who.id, list).iter().copied());
        let take = summed(take.iter().map(|s| (s.item, s.amount)));
        let have = &self.players.get(who.id).ok_or(Refusal::NotInGame {})?.bag;
        let missing = |item: &ItemId| wanted.get(item).map_or(0, |n| n.saturating_sub(have.count(*item)));
        if take.is_empty() || take.iter().any(|(item, n)| *n == 0 || *n > missing(item)) {
            return Err(Refusal::Invalid {});
        }
        let take: Amounts = take.into_iter().collect();
        let lots = self.lots(&self.own_chests(who), &take).ok_or(Refusal::NotEnoughItems {})?;
        let stacks: Vec<Stack> = take.iter().map(|&(item, amount)| Stack { item, amount }).collect();
        let bag = self.bag_with(who, |bag| bag.add(&self.content, &stacks))?;
        self.set_bag(who, bag);
        for (site, entity, item, amount) in lots {
            // before the chest changes: their marks go along with the goods
            self.signs_to_bag(who, entity, item, amount);
            self.change(site, SiteChange::Take { entity, item, amount });
        }
        self.got(who, &stacks);
        Ok(())
    }

    pub(crate) fn unpack_list(&mut self, who: Who, list: u8, chest: EntityId) -> Result<(), Refusal> {
        if !self.own_chests(who).contains(&chest) {
            return Err(Refusal::NoSuchThing {});
        }
        let site = self.building.get(chest).map(|b| b.site).ok_or(Refusal::NoSuchThing {})?;
        let goods = self.packing_list(who.id, list).to_vec();
        let mut put = false;
        for (item, most) in goods {
            // as much as there is room for
            let room = self.factory.room(&self.content, chest, item).unwrap_or(u32::MAX);
            let amount = self.players.get(who.id).map_or(0, |p| p.bag.count(item)).min(most).min(room);
            let change = SiteChange::Put { entity: chest, item, amount };
            if amount == 0 || self.factory.check(&self.content, site, &change).is_err() {
                continue;
            }
            let bag = self.bag_with(who, |bag| bag.take(&vec![(item, amount)]))?;
            self.signs_from_bag(who, Some(chest), item, amount);
            self.set_bag(who, bag);
            self.change(site, change);
            put = true;
        }
        put.then_some(()).ok_or(Refusal::NoRoom {})
    }

    /// A loaded list names only players of this world and things there are.
    pub(crate) fn packing_fits(&self) -> Result<(), LoadError> {
        let sound = self.packing.iter().all(|(player, lists)| {
            self.players.get(*player).is_some()
                && !lists.is_empty()
                && lists.iter().all(|(list, goods)| {
                    *list < MOST_PACKING_LISTS
                        && !goods.is_empty()
                        && goods.iter().all(|(item, n)| *n > 0 && self.content.item(*item).is_some())
                })
        });
        sound.then_some(()).ok_or_else(|| "a packing list that cannot be".into())
    }
}
