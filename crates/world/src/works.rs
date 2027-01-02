//! Public works in the land (`ff-economy`): teams bring goods to their Market Hall, and the wharf pays for what the
//! work still needs. What is built stays, in a save too.

use crate::commands::Who;
use crate::World;
use ff_api::{EntityId, Refusal, Stack};
use ff_content::{Content, ItemId};
use ff_economy::works::{Built, Works, DATA};
use std::collections::BTreeMap;

/// How far each work that anybody brought something for is, by its id.
pub(crate) type State = BTreeMap<String, Built>;

pub(crate) fn new(content: &Content) -> Works {
    Works::load(content, DATA).unwrap_or_default()
}

/// A work as everybody sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkView {
    /// Its number in commands.
    pub work: u8,
    pub stage: u8,
    pub stages: u8,
    /// Of the stage being built: item, pieces in all, pieces there, hundredths of a coin for a piece.
    pub goods: Vec<(ItemId, u32, u32, u32)>,
}

impl World {
    /// The id of the work with this number.
    pub fn work_id(&self, work: u8) -> Option<&str> {
        self.works.list.get(usize::from(work)).map(|w| w.id.as_str())
    }

    /// Hundredths of a coin for a piece: most goods are worth one or two coins, so whole coins would drop the extra.
    fn work_pay(&self, item: ItemId) -> u64 {
        let value = self.content.item(item).map_or(0, |i| i.value);
        u64::from(value) * u64::from(self.works.pay_pct)
    }

    pub fn works_view(&self) -> Vec<WorkView> {
        let view = |(n, w): (usize, &ff_economy::works::Work)| {
            let built = self.built.get(&w.id).cloned().unwrap_or_default();
            let goods = built.open(w).map(|(i, need, have)| (i, need, have, self.work_pay(i) as u32)).collect();
            Some(WorkView { work: u8::try_from(n).ok()?, stage: built.stage, stages: w.stages.len() as u8, goods })
        };
        self.works.list.iter().enumerate().filter_map(view).collect()
    }

    pub(crate) fn give_for_work(&mut self, who: Who, market: EntityId, work: u8, stack: Stack) -> Result<(), Refusal> {
        self.at_market(who, market)?;
        let row = self.works.list.get(usize::from(work)).ok_or(Refusal::NoSuchThing {})?;
        // Tried on copies first, so that a refusal changes nothing.
        let mut built = self.built.get(&row.id).cloned().unwrap_or_default();
        let amount = built.take(row, stack.item, stack.amount);
        if amount == 0 {
            return Err(Refusal::Invalid {});
        }
        let id = row.id.clone();
        let items = vec![(stack.item, amount)];
        let bag = self.bag_with(who, |bag| bag.take(&items))?;
        let gross = u128::from(self.work_pay(stack.item)) * u128::from(amount);
        // Paid once, through the same hourly allowance as everything else that the wharf buys.
        let mut wharf = self.market.clone().filter(|m| m.full_left(who.team).is_some());
        let coins = match &mut wharf {
            Some(m) => {
                m.surrender(who.team, stack.item, amount.into()).map_err(|_| Refusal::NoRoom {})?;
                m.settle(who.team, gross).map_err(|_| Refusal::NoRoom {})?
            }
            None => u64::try_from(gross / 100).map_err(|_| Refusal::NoRoom {})?,
        };
        self.progress.earn(who.team, coins)?;
        if wharf.is_some() {
            self.market = wharf;
        }
        self.built.insert(id, built);
        self.signs_sold(who, stack.item, amount);
        self.set_bag(who, bag);
        self.count(|b| &mut b.delivered, &items);
        Ok(())
    }

    /// After a load: works that the game no longer has are forgotten, and changed numbers are taken up.
    pub(crate) fn settle_works(&mut self) {
        let works = &self.works;
        self.built.retain(|id, built| {
            let row = works.list.iter().find(|w| w.id == *id);
            row.inspect(|w| built.settle(w)).is_some()
        });
    }
}
