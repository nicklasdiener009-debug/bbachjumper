//! Cellars: a store under an own floor. The floor stays the floor it was, in the building, in the factory and on the
//! wire, and what lies under it stands only here. So no other team's client has anything by which to tell it from the
//! rest; `Hidden` tells the own team alone. Raiders have to knock on one floor after the other, and each answer costs
//! them the same time.

use crate::commands::{Who, HAND_REACH_MM};
use crate::World;
use ff_api::{EntityId, Event, PlayerId, Refusal, Stack};
use ff_base::{wire_struct, TICKS_PER_SECOND};
use ff_content::{Amounts, Form, ItemId};
use ff_players::Bag;
use std::collections::BTreeMap;

type Goods = BTreeMap<ItemId, u32>;

wire_struct! {
    #[derive(Default)]
    pub struct Cellars {
        /// By the floor above. Never 0 of something.
        pub all: BTreeMap<EntityId, Goods>,
        /// The tick from which each raider may knock on a floor again.
        pub knocked: BTreeMap<PlayerId, u64>,
    }
}

impl Cellars {
    pub(crate) fn is_empty(&self) -> bool {
        self.all.is_empty() && self.knocked.is_empty()
    }
}

impl World {
    /// What lies under this floor, for the team it belongs to. `None`: it has no cellar.
    pub fn cellar(&self, floor: EntityId) -> Option<&Goods> {
        self.cellars.all.get(&floor)
    }

    /// The cellars of this team. Nobody else may be told of them.
    pub fn cellars_of(&self, team: ff_api::TeamId) -> impl Iterator<Item = (EntityId, &Goods)> + '_ {
        let own = move |floor: EntityId| self.building.get(floor).is_some_and(|b| b.team == team);
        self.cellars.all.iter().filter(move |(floor, _)| own(**floor)).map(|(floor, goods)| (*floor, goods))
    }

    /// As much of the floor's own goods as so many floors take: a cellar is lined with what lies above it.
    pub(crate) fn cellar_price(&self, floor: EntityId) -> Amounts {
        let times = self.number("cellar_costs_floors", 10) as u32;
        let floor = self.building.cost(&self.content, floor).unwrap_or_default();
        floor.into_iter().map(|(item, n)| (item, n.saturating_mul(times))).collect()
    }

    /// Whether a cellar could lie under this. Anybody can see that by looking at it.
    fn could_hide(&self, floor: EntityId) -> bool {
        self.building.get(floor).is_some_and(|b| ff_building::may_hide_cellar(&self.content, &*self.map, &b.shape))
    }

    pub(crate) fn dig_cellar(&mut self, who: Who, floor: EntityId) -> Result<(), Refusal> {
        let site = self.own(who, floor, HAND_REACH_MM)?;
        // Nobody digs before the eyes of raiders, as nobody builds walls then.
        self.may_change_walls(who.team, site)?;
        if !self.could_hide(floor) || self.cellar(floor).is_some() {
            return Err(Refusal::NotPossibleHere {});
        }
        if self.cellars_of(who.team).count() as u64 >= self.number("cellars_per_team", 1) {
            return Err(Refusal::NoRoom {});
        }
        let cost = self.cellar_price(floor);
        let bag = self.bag_with(who, |bag| bag.take(&cost))?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.spent, &cost);
        self.cellars.all.insert(floor, Goods::new());
        Ok(())
    }

    /// The caller has checked that it is their own and within reach.
    pub(crate) fn fill_cellar(&mut self, who: Who, floor: EntityId, stack: Stack) -> Result<(), Refusal> {
        if stack.amount == 0 {
            return Err(Refusal::Invalid {});
        }
        let bag = self.bag_with(who, |bag| bag.take(&vec![(stack.item, stack.amount)]))?;
        let there = self.cellars.all.get(&floor).ok_or(Refusal::NotPossibleHere {})?;
        let goods = there.iter().map(|(&item, &amount)| Stack { item, amount }).chain([stack]);
        // It is looked at as a bag with so many places, so it holds as much as a chest of that size.
        let places = self.number("cellar_slots", 20).min(200) as u16;
        Bag::new(places).add(&self.content, &goods.collect::<Vec<_>>())?;

        self.signs_from_bag(who, Some(floor), stack.item, stack.amount);
        self.set_bag(who, bag);
        let sum = self.cellars.all.entry(floor).or_default().entry(stack.item).or_default();
        *sum = sum.saturating_add(stack.amount);
        Ok(())
    }

    /// The same way back.
    pub(crate) fn empty_cellar(&mut self, who: Who, floor: EntityId, stack: Stack) -> Result<(), Refusal> {
        if stack.amount == 0 {
            return Err(Refusal::Invalid {});
        }
        if self.cellar(floor).and_then(|goods| goods.get(&stack.item)).is_none_or(|n| *n < stack.amount) {
            return Err(Refusal::NotEnoughItems {});
        }
        let bag = self.bag_with(who, |bag| bag.add(&self.content, &[stack]))?;
        self.signs_to_bag(who, floor, stack.item, stack.amount);
        self.set_bag(who, bag);
        self.less_in_cellar(floor, stack);
        self.got(who, &[stack]);
        Ok(())
    }

    fn less_in_cellar(&mut self, floor: EntityId, stack: Stack) {
        let Some(goods) = self.cellars.all.get_mut(&floor) else { return };
        if let Some(n) = goods.get_mut(&stack.item) {
            *n = n.saturating_sub(stack.amount);
        }
        goods.retain(|_, n| *n > 0);
    }

    /// A raider knocks on a floor and hears whether it is hollow. If it is, what the sack holds comes along, the
    /// dearest first. Everything that can refuse it is asked before anything about this floor is looked at, and is the
    /// same for every floor.
    pub(crate) fn knock(&mut self, who: Who, floor: EntityId) -> Result<(), Refusal> {
        let Some(owner) = self.building.get(floor).map(|b| b.team).filter(|_| self.could_hide(floor)) else {
            return Err(Refusal::NotPossibleHere {});
        };
        let now = self.tick();
        if self.cellars.knocked.get(&who.id).is_some_and(|from| now < *from) {
            return Err(Refusal::Busy {});
        }
        if self.hours.raids.room_in_sack(&self.hours.rules, who.id) == 0 {
            return Err(Refusal::NoRoom {});
        }
        let again = now.saturating_add(self.number("raid_knock_seconds", 3) * TICKS_PER_SECOND);
        self.cellars.knocked.insert(who.id, again);
        let goods = self.cellar(floor).into_iter().flatten().map(|(item, n)| (*item, *n));
        let mut load: Vec<(ItemId, u32)> = goods.filter(|(item, _)| !self.is_key_part(*item)).collect();
        load.sort_by_key(|(item, _)| std::cmp::Reverse(self.worth_to_raiders(*item)));
        // Before the goods, so that one hears the hollow sound first.
        self.tell(who.id, Event::FloorTried { floor, hollow: !load.is_empty() });
        for (item, amount) in self.fits_in_sack(who, &load).0 {
            let stack = Stack { item, amount };
            if self.pack_sack(who, owner, stack).is_ok() {
                self.signs_to_sack(who, floor, item, amount);
                self.less_in_cellar(floor, stack);
            }
        }
        Ok(())
    }

    /// Once a tick of the raids: who may knock again is no longer remembered.
    pub(crate) fn knocks_fade(&mut self) {
        let now = self.tick();
        self.cellars.knocked.retain(|_, from| now < *from);
    }

    /// After loading. A cellar whose floor may no longer have one keeps its goods until somebody fetches them.
    pub(crate) fn cellars_fit(&self) -> bool {
        let solid = |item: &ItemId| self.content.item(*item).is_some_and(|i| i.form == Form::Solid);
        let block = |floor: &EntityId| self.block_at(*floor).is_some();
        self.cellars.all.iter().all(|(floor, goods)| {
            block(floor)
                && self.factory.view(&self.content, *floor).is_none()
                && goods.iter().all(|(i, n)| solid(i) && *n > 0)
        }) && self.cellars.knocked.keys().all(|p| self.players.get(*p).is_some())
    }
}
