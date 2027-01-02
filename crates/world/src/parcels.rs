//! Taking down many things at once, and the parcels in which waits what no bag could hold.
//! A parcel stands in nobody's way: one walks through it and builds over it. As in
//! `commands.rs`, everything is checked before anything changes.

use crate::commands::{Going, Who, HAND_REACH_MM};
use crate::signs::Keeper;
use crate::{stacks, LoadError, World};
use ff_api::{Box3, EntityId, Ground, Marked, Refusal, Solids, Stack, TeamId};
use ff_base::{wire_struct, Pos};
use ff_content::{Amounts, Form, ItemId};
use ff_players::{body, BAG_SLOTS};
use std::collections::BTreeMap;

/// So many parcels of one team can lie around (starting value).
const MOST_PARCELS: usize = 20;

wire_struct! {
    /// Goods on the ground. It is gone with the last one.
    pub struct Parcel {
        /// Nobody else can take something out.
        pub team: TeamId,
        pub pos: Pos,
        /// Never empty, and never 0 of something.
        pub items: BTreeMap<ItemId, u32>,
    }
}

impl World {
    /// All of it goes or nothing. The bag gets what fits, the rest is one new parcel.
    pub(crate) fn remove_many(&mut self, who: Who, entities: &Marked) -> Result<(), Refusal> {
        let (mut going, mut mounts) = (Going::default(), vec![]);
        let (mut costs, mut inside) = (Amounts::new(), vec![]);
        for entity in entities.iter() {
            if self.animals.get(entity).is_some() {
                let (cost, luggage) = self.mount_back(who, entity)?;
                costs.extend(cost);
                inside.extend(luggage);
                mounts.push(entity);
            } else if self.carts.get(entity).is_some() || self.carts.route(entity).is_some() {
                return Err(Refusal::NotPossibleHere {}); // they are ended one by one
            } else {
                self.goes(who, entity, &mut going)?;
            }
        }
        self.spills(&going)?;
        let flasks = self.flasks_back(who, going.blocks())?;
        let (paid, goods) = self.gives_back(&going);
        costs.extend(paid);
        let mut sum = BTreeMap::<ItemId, u32>::new();
        for Stack { item, amount } in inside.into_iter().chain(goods).chain(stacks(&costs)) {
            let all = sum.entry(item).or_default();
            *all = all.checked_add(amount).ok_or(Refusal::NoRoom {})?;
        }
        sum.retain(|_, n| *n > 0);
        let all: Vec<Stack> = sum.iter().map(|(&item, &amount)| Stack { item, amount }).collect();
        let mut rest = vec![];
        let bag = self.bag_with(who, |bag| bag.fill(&self.content, &all).map(|left| rest = left))?;
        // From signing up for a raid hour on, nothing may be put where raiders can't get at it.
        if !rest.is_empty() && self.raids().parts_locked(who.team) {
            return Err(Refusal::Busy {});
        }
        let parcel = if rest.is_empty() { None } else { Some(self.room_for_parcel(who.team)?) };

        // First all into the bag, and from there what didn't fit goes into the parcel.
        self.signs_of_going(who, &going);
        mounts.iter().for_each(|entity| self.signs_all_to_bag(who, *entity));
        self.set_bag(who, bag);
        self.take_flasks_back(who, flasks);
        self.count(|b| &mut b.refunded, &costs);
        if let Some((id, next)) = parcel {
            self.next_entity = next;
            for s in &rest {
                let had = self.players.get(who.id).map_or(0, |p| p.bag.count(s.item));
                let (from, to) = (Keeper::Bag { player: who.id }, Keeper::Thing { entity: id });
                let n = u64::from(s.amount);
                self.signs_go(from, Some(to), (s.item, n, n + u64::from(had)), None);
            }
            let items = rest.iter().map(|s| (s.item, s.amount)).collect();
            self.parcels.insert(id, Parcel { team: who.team, pos: who.pos, items });
        }
        mounts.into_iter().for_each(|entity| self.give_mount_back(who, entity));
        // This also lets the new parcel fall, if its floor has gone.
        self.take_down(who, going);
        let left = |item| rest.iter().find(|s| s.item == item).map_or(0, |s| s.amount);
        let got = all.into_iter().map(|s| Stack { item: s.item, amount: s.amount - left(s.item) });
        self.got(who, &got.filter(|s| s.amount > 0).collect::<Vec<_>>());
        Ok(())
    }

    /// Out of the bag onto the ground at the feet: onto a parcel of the team within reach, or a new one. What lies
    /// in parcels is out of raiders' reach, so no team lays down more than one bag holds: all its parcels count,
    /// however they came about.
    pub(crate) fn drop_from_bag(&mut self, who: Who, stack: Stack) -> Result<(), Refusal> {
        if stack.amount == 0 {
            return Err(Refusal::Invalid {});
        }
        let bag = self.bag_with(who, |bag| bag.take(&vec![(stack.item, stack.amount)]))?;
        // As in `remove_many`: nothing is put out of raiders' reach.
        if self.raids().parts_locked(who.team) {
            return Err(Refusal::Busy {});
        }
        if self.parcel_stacks(who.team, stack) > u64::from(BAG_SLOTS) {
            return Err(Refusal::NoRoom {});
        }
        let near = self
            .parcels
            .iter()
            .filter(|(_, p)| p.team == who.team && p.pos.within(who.pos, self.arm(who.id, HAND_REACH_MM)));
        let near = near.min_by_key(|(id, p)| (p.pos.distance(who.pos), **id)).map(|(id, _)| *id);
        let (id, next) = match near {
            Some(id) => (id, self.next_entity),
            None => self.room_for_parcel(who.team)?,
        };
        let there = self.parcels.get(&id).and_then(|p| p.items.get(&stack.item)).copied().unwrap_or(0);
        let all = there.checked_add(stack.amount).ok_or(Refusal::NoRoom {})?;

        self.set_bag(who, bag);
        self.next_entity = next;
        let parcel = self.parcels.entry(id).or_insert(Parcel { team: who.team, pos: who.pos, items: BTreeMap::new() });
        parcel.items.insert(stack.item, all);
        // Laid down in a jump, it falls to the floor.
        self.drop_parcels();
        Ok(())
    }

    /// How many stacks all that lies in the team's parcels would make, with `more` added.
    fn parcel_stacks(&self, team: TeamId, more: Stack) -> u64 {
        let mut sum = BTreeMap::from([(more.item, u64::from(more.amount))]);
        for (&item, &n) in self.parcels.values().filter(|p| p.team == team).flat_map(|p| &p.items) {
            *sum.entry(item).or_default() += u64::from(n);
        }
        let size = |item| self.content.item(item).map_or(1, |i| u64::from(i.stack.max(1)));
        sum.into_iter().map(|(item, n)| n.div_ceil(size(item))).sum()
    }

    /// The id for one more parcel, and the one after it.
    pub(crate) fn room_for_parcel(&self, team: TeamId) -> Result<(EntityId, u32), Refusal> {
        if self.parcels.values().filter(|p| p.team == team).count() >= MOST_PARCELS {
            return Err(Refusal::NoRoom {});
        }
        self.new_entity()
    }

    pub(crate) fn take_from_parcel(&mut self, who: Who, id: EntityId, stack: Stack) -> Result<(), Refusal> {
        let parcel = self.parcels.get(&id).ok_or(Refusal::NoSuchThing {})?;
        if parcel.team != who.team {
            return Err(Refusal::NotYours {});
        }
        if self.parcel_distance(parcel.pos, who.pos) > self.arm(who.id, HAND_REACH_MM) {
            return Err(Refusal::TooFar {});
        }
        if stack.amount == 0 {
            return Err(Refusal::Invalid {});
        }
        let there = parcel.items.get(&stack.item).copied().unwrap_or(0);
        if there < stack.amount {
            return Err(Refusal::NotEnoughItems {});
        }
        let bag = self.bag_with(who, |bag| bag.add(&self.content, &[stack]))?;

        self.signs_to_bag(who, id, stack.item, stack.amount);
        self.set_bag(who, bag);
        self.shrink_parcel(id, stack.item, stack.amount);
        self.got(who, &[stack]);
        Ok(())
    }

    /// So much of it is somewhere else now. It has been checked that it was there.
    pub(crate) fn shrink_parcel(&mut self, id: EntityId, item: ItemId, amount: u32) {
        let Some(parcel) = self.parcels.get_mut(&id) else { return };
        if let Some(n) = parcel.items.get_mut(&item) {
            *n = n.saturating_sub(amount);
        }
        parcel.items.retain(|_, n| *n > 0);
        if parcel.items.is_empty() {
            self.parcels.remove(&id);
        }
    }

    /// How far somebody has to reach. What has been built over a parcel counts as a part of
    /// it, so that nothing can bury one.
    fn parcel_distance(&self, parcel: Pos, from: Pos) -> u64 {
        let mut far = parcel.distance(from);
        self.building.solids(&body(parcel, 1), &mut |b| far = far.min(b.distance(from)));
        far
    }

    /// Parcels fall as far as players would: what they lay on may just have gone.
    pub(crate) fn drop_parcels(&mut self) {
        for parcel in self.parcels.values_mut() {
            let pos = parcel.pos;
            let mut floor = self.map.floor(pos);
            if floor >= pos.y {
                continue;
            }
            let Box3 { low, high } = body(pos, 1);
            let below = Box3 { low: Pos { y: floor, ..low }, high: Pos { y: pos.y, ..high } };
            (&self.woods.cleared(&self.map), &self.building).solids(&below, &mut |b| {
                // What it is inside of has been built over it, and doesn't hold it.
                if b.high.y <= pos.y {
                    floor = floor.max(b.high.y);
                }
            });
            parcel.pos.y = floor;
        }
    }

    /// What the parcels of a save expect of the rest of it.
    pub(crate) fn parcels_fit(&self) -> Result<(), LoadError> {
        for (id, parcel) in &self.parcels {
            let solid = |i: &ItemId| self.content.item(*i).is_some_and(|i| i.form == Form::Solid);
            let good = !parcel.items.is_empty() && parcel.items.iter().all(|(item, n)| *n > 0 && solid(item));
            let taken = self.building.get(*id).is_some()
                || self.animals.get(*id).is_some()
                || self.carts.get(*id).is_some()
                || self.carts.route(*id).is_some();
            if !good || taken || id.0 >= self.next_entity || self.progress.team(parcel.team).is_none() {
                return Err(format!("parcel {}: it doesn't fit to the rest", id.0));
            }
        }
        Ok(())
    }
}
