//! What a factory makes too much of still counts for something: a Keepsake House takes any goods, and once a minute
//! those that lie in it become keepsakes for their worth. Keepsakes pay for the finest things of a yard and for
//! nothing else, so nobody falls behind without them.
//!
//! Nothing is remembered beside the store itself: goods that aren't worth a keepsake yet just stay until more come.
//! Number: `keepsake_worth` in the balance data.

use crate::World;
use ff_api::{EntityId, SiteChange, SiteId, Stack};
use ff_base::TICKS_PER_SECOND;
use ff_building::{Kind, Shape};
use ff_content::{Amounts, Content, ItemId, MachineId};

const WEIGHS_EVERY: u64 = 60 * TICKS_PER_SECOND;

/// What goes and how many keepsakes come. As many as the goods are worth, but never more than fit.
fn weigh(content: &Content, slots: u16, gift: ItemId, worth: u64, held: &[Stack]) -> Option<(Amounts, u32)> {
    let stack = |item| content.item(item).map_or(1, |i| i.stack.max(1));
    let value = |item| content.item(item).map_or(0, |i| u64::from(i.value));
    let mut goods: Vec<&Stack> = held.iter().filter(|s| s.item != gift && value(s.item) > 0).collect();
    // The cheapest go first, so that no more than needed is given for the last keepsake.
    goods.sort_unstable_by_key(|s| (value(s.item), s.item));
    let all: u64 = goods.iter().map(|s| value(s.item) * u64::from(s.amount)).sum();
    let mut most = all / worth;
    while most > 0 {
        let mut due = most * worth;
        let mut go = Amounts::new();
        for s in &goods {
            let n = due.div_ceil(value(s.item)).min(s.amount.into());
            if n > 0 {
                go.push((s.item, n as u32));
                due = due.saturating_sub(n * value(s.item));
            }
        }
        let gone = |item| go.iter().find(|(i, _)| *i == item).map_or(0, |(_, n)| *n);
        let used = held.iter().filter(|s| s.item != gift).map(|s| (s.amount - gone(s.item)).div_ceil(stack(s.item)));
        let free = u64::from(slots).saturating_sub(used.map(u64::from).sum());
        let has = held.iter().find(|s| s.item == gift).map_or(0, |s| s.amount);
        let room = (free * u64::from(stack(gift))).saturating_sub(has.into());
        if room >= most {
            let given: u64 = go.iter().map(|(item, n)| value(*item) * u64::from(*n)).sum();
            // With little room left, one dear thing would go for a single keepsake: it waits for more room.
            return (given < (most + 1) * worth).then_some((go, most as u32));
        }
        most = room;
    }
    None
}

impl World {
    /// What a thing counts for in a raider's sack: its worth, and for a keepsake all that was given for it.
    pub(crate) fn worth_to_raiders(&self, item: ItemId) -> u64 {
        if self.content.machines.iter().any(|m| m.gives_for_worth == Some(item)) {
            return self.keepsake_worth();
        }
        self.content.item(item).map_or(0, |i| u64::from(i.value))
    }

    fn keepsake_worth(&self) -> u64 {
        self.number("keepsake_worth", 500).max(1)
    }

    /// After the factories. The sites take turns, each half a second away from the tick in which the players
    /// compare their copy of it: a change after the factories in that very tick would make a right copy seem wrong.
    pub(crate) fn tick_keepsakes(&mut self) {
        let tick = self.tick();
        let turn = |site: SiteId| (tick + u64::from(site.0)) % WEIGHS_EVERY == TICKS_PER_SECOND / 2;
        let content = std::sync::Arc::clone(&self.content);
        let worth = self.keepsake_worth();
        let kinds = content.machines.iter().zip(0..).filter(|(m, _)| m.gives_for_worth.is_some());
        let houses: Vec<(EntityId, SiteId, MachineId)> = self
            .standing(kinds.map(|(_, n)| Kind::Machine(MachineId(n))))
            .filter(|(_, built)| turn(built.site))
            .filter_map(|(id, built)| match built.shape {
                Shape::Block { kind: ff_api::BuildKind::Machine { id: kind }, .. } => Some((id, built.site, kind)),
                _ => None,
            })
            .collect();
        for (entity, site, kind) in houses {
            let Some(house) = content.machine(kind) else { continue };
            let (Some(gift), Some(view)) = (house.gives_for_worth, self.factory.view(&content, entity)) else {
                continue;
            };
            let Some((go, amount)) = weigh(&content, house.slots, gift, worth, &view.inside) else { continue };
            // A limit on the gift may leave it no room: then the goods stay as they are.
            let had: u32 = view.inside.iter().filter(|s| s.item == gift).map(|s| s.amount).sum();
            if self.factory.limit(entity, gift).is_some_and(|l| had.saturating_add(amount) > l) {
                continue;
            }
            for (item, amount) in &go {
                self.change(site, SiteChange::Take { entity, item: *item, amount: *amount });
            }
            self.change(site, SiteChange::Put { entity, item: gift, amount });
            self.count(|b| &mut b.used, &go);
            self.count(|b| &mut b.bought, &[(gift, amount)]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A house with room for one more keepsake doesn't take a thing worth many of them.
    #[test]
    fn a_dear_thing_waits_for_room() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/data");
        let content = Content::load(std::path::Path::new(root)).unwrap();
        let gift = content.find_item("keepsake").unwrap();
        let stack = content.item(gift).unwrap().stack;
        let dear = content.items.iter().zip(0..).find(|(i, _)| i.value > 2000 && i.stack >= 20);
        let (dear, value) = dear.map(|(i, n)| (ItemId(n), i.value)).unwrap();
        let held = [Stack { item: gift, amount: stack - 1 }, Stack { item: dear, amount: 20 }];
        assert_eq!(weigh(&content, 2, gift, 100, &held), None);
        let (go, came) = weigh(&content, 99, gift, 100, &held).unwrap();
        assert_eq!((go, came), (Amounts::from([(dear, 20)]), 20 * value / 100));
    }
}
