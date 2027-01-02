use ff_api::{Refusal, Stack};
use ff_base::{Bad, Reader, Wire};
use ff_content::{Amounts, Content, Form, ItemId};
use std::collections::{BTreeMap, BTreeSet};

const MOST_SLOTS: usize = 256;

/// Slots with one kind of item each, up to its stack size.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Bag {
    slots: Vec<Option<Stack>>,
    /// What its owner has locked: it is not taken out. Not written with the bag; the world keeps it.
    locked: BTreeSet<ItemId>,
}

impl Bag {
    pub fn new(slots: u16) -> Self {
        Self::with_slots(vec![None; usize::from(slots)])
    }

    /// A bag as somebody was told that it is.
    pub fn with_slots(slots: Vec<Option<Stack>>) -> Self {
        Self { slots, locked: BTreeSet::new() }
    }

    pub fn set_locked(&mut self, locked: impl IntoIterator<Item = ItemId>) {
        self.locked = locked.into_iter().collect();
    }

    pub fn is_locked(&self, item: ItemId) -> bool {
        self.locked.contains(&item)
    }

    pub fn count(&self, item: ItemId) -> u32 {
        let sum: u64 = self.slots.iter().flatten().filter(|s| s.item == item).map(|s| u64::from(s.amount)).sum();
        sum.try_into().unwrap_or(u32::MAX)
    }

    pub fn slots(&self) -> &[Option<Stack>] {
        &self.slots
    }

    /// True when all of it fits at once.
    pub fn fits(&self, content: &Content, items: &[Stack]) -> bool {
        self.with(content, items).is_ok()
    }

    /// Puts in all or nothing.
    pub fn add(&mut self, content: &Content, items: &[Stack]) -> Result<(), Refusal> {
        *self = self.with(content, items)?;
        Ok(())
    }

    /// The bag as it would be.
    fn with(&self, content: &Content, items: &[Stack]) -> Result<Self, Refusal> {
        let mut new = self.clone();
        if !new.fill(content, items)?.is_empty() {
            return Err(Refusal::NoRoom {});
        }
        Ok(new)
    }

    /// Puts in what fits and gives back the rest: begun stacks fill up first, then empty
    /// slots. Refused only for what no bag can hold; then it may have changed.
    pub fn fill(&mut self, content: &Content, items: &[Stack]) -> Result<Vec<Stack>, Refusal> {
        let mut rest = vec![];
        for &Stack { item, amount } in items {
            let known = content.item(item).ok_or(Refusal::NoSuchThing {})?;
            if known.form != Form::Solid || known.stack == 0 {
                return Err(Refusal::NotPossibleHere {});
            }
            let mut left = amount;
            for s in self.slots.iter_mut().flatten().filter(|s| s.item == item) {
                let more = left.min(known.stack.saturating_sub(s.amount));
                s.amount += more;
                left -= more;
            }
            for slot in self.slots.iter_mut().filter(|s| s.is_none()) {
                if left == 0 {
                    break;
                }
                let amount = left.min(known.stack);
                *slot = Some(Stack { item, amount });
                left -= amount;
            }
            if left > 0 {
                rest.push(Stack { item, amount: left });
            }
        }
        Ok(rest)
    }

    /// How much of this is here, and what is lacking, each thing once. `items` may name one more than once.
    pub fn share(&self, items: &Amounts) -> (Amounts, Amounts) {
        let mut sum = BTreeMap::<ItemId, u32>::new();
        for (item, n) in items {
            let all = sum.entry(*item).or_default();
            *all = all.saturating_add(*n);
        }
        let here = |item, n: u32| if self.is_locked(item) { 0 } else { n.min(self.count(item)) };
        let some = |list: Vec<(ItemId, u32)>| list.into_iter().filter(|(_, n)| *n > 0).collect();
        let has = some(sum.iter().map(|(i, n)| (*i, here(*i, *n))).collect());
        (has, some(sum.iter().map(|(i, n)| (*i, n - here(*i, *n))).collect()))
    }

    /// Takes out all or nothing, and nothing that is locked. An item may be named more than once.
    pub fn take(&mut self, items: &Amounts) -> Result<(), Refusal> {
        let locked = items.iter().any(|&(item, n)| n > 0 && self.is_locked(item));
        if locked && items.iter().all(|&(item, n)| self.count(item) >= n) {
            return Err(Refusal::Locked {});
        }
        self.take_anyway(items)
    }

    /// The same, locked or not: for goods that stay their owner's.
    pub fn take_anyway(&mut self, items: &Amounts) -> Result<(), Refusal> {
        // Quick answer for a craft that waits: it asks again every step.
        if items.iter().any(|&(item, n)| self.count(item) < n) {
            return Err(Refusal::NotEnoughItems {});
        }
        let mut new = self.clone();
        for &(item, amount) in items {
            let mut left = amount;
            // From the end, so that full stacks at the front stay full.
            for slot in new.slots.iter_mut().rev() {
                let Some(s) = slot.as_mut().filter(|s| s.item == item) else { continue };
                let part = left.min(s.amount);
                s.amount -= part;
                left -= part;
                if s.amount == 0 {
                    *slot = None;
                }
            }
            if left > 0 {
                return Err(Refusal::NotEnoughItems {});
            }
        }
        *self = new;
        Ok(())
    }

    /// Moves the stacks to the front: those of the items in `order` first, in that order, then
    /// the others as they lay. Nothing is split, joined or lost.
    pub fn arrange(&mut self, order: &[ItemId]) {
        let place = |s: &Stack| order.iter().position(|i| *i == s.item).unwrap_or(order.len());
        let mut filled: Vec<Stack> = self.slots.iter().flatten().copied().collect();
        filled.sort_by_key(place);
        let mut filled = filled.into_iter();
        self.slots.iter_mut().for_each(|slot| *slot = filled.next());
    }

    /// Takes `amount` off a stack of `item` that has `stack` pieces, and lays it into the first free slot. Stacks
    /// are named by what they hold, not by their place, which another command may have changed by now.
    pub fn split(&mut self, item: ItemId, stack: u32, amount: u32) -> Result<(), Refusal> {
        if amount == 0 || amount >= stack {
            return Err(Refusal::Invalid {});
        }
        let from = self.slots.iter().position(|s| *s == Some(Stack { item, amount: stack }));
        let from = from.ok_or(Refusal::NotEnoughItems {})?;
        let free = self.slots.iter().position(Option::is_none).ok_or(Refusal::NoRoom {})?;
        self.slots[from] = Some(Stack { item, amount: stack - amount });
        self.slots[free] = Some(Stack { item, amount });
        Ok(())
    }

    /// Makes the bag larger or smaller. What lies in a place that goes moves to a free one;
    /// refused when there is none.
    pub fn resize(&mut self, slots: u16) -> Result<(), Refusal> {
        let slots = usize::from(slots);
        let mut new = self.clone();
        if slots < new.slots.len() {
            let over: Vec<Stack> = new.slots.split_off(slots).into_iter().flatten().collect();
            for stack in over {
                let free = new.slots.iter_mut().find(|s| s.is_none()).ok_or(Refusal::NoRoom {})?;
                *free = Some(stack);
            }
        }
        new.slots.resize(slots, None);
        *self = new;
        Ok(())
    }

    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        self.slots.put(out);
    }

    /// A stack larger than today's content allows stays: the content may have changed.
    pub(crate) fn read(content: &Content, r: &mut Reader, slots: u16) -> Result<Self, Bad> {
        // a trade may have made it larger, never smaller
        let has = r.length()?;
        if !(usize::from(slots)..=MOST_SLOTS).contains(&has) {
            return Err(Bad::Value);
        }
        let mut new = Self::new(has as u16);
        for slot in &mut new.slots {
            *slot = Wire::get(r)?;
            if slot.is_some_and(|s| s.amount == 0 || content.item(s.item).is_none()) {
                return Err(Bad::Value);
            }
        }
        Ok(new)
    }
}
