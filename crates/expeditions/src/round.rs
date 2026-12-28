use crate::state::Traveller;
use crate::{Goods, HandOver, Outcome, Pile, PileId, Round, Rules, Settle, Size};
use ff_api::{PlayerId, Refusal, TripId};
use ff_base::Pos;
use ff_content::{Content, ItemId};
use std::collections::{BTreeMap, BTreeSet};

pub use ff_api::Arrival;

/// The players' bags in this world. The pocket is not in them.
pub trait Bags {
    fn all(&self, player: PlayerId) -> Goods;
    fn has_room(&self, player: PlayerId, item: ItemId, amount: u32) -> bool;
}

fn count(goods: &Goods, item: ItemId) -> u32 {
    goods.get(&item).copied().unwrap_or(0)
}

fn add(goods: &mut Goods, item: ItemId, amount: u32) {
    if amount > 0 {
        let n = goods.entry(item).or_default();
        *n = n.saturating_add(amount);
    }
}

fn sub(goods: &mut Goods, item: ItemId, amount: u32) {
    let left = count(goods, item).saturating_sub(amount);
    if left > 0 {
        goods.insert(item, left);
    } else {
        goods.remove(&item);
    }
}

fn since(now: u64, then: Option<u64>, wait: u64) -> bool {
    then.is_none_or(|t| now >= t.saturating_add(wait))
}

/// Coming in.
impl Round {
    pub fn new(rules: &Rules, now: u64, size: Size) -> Self {
        Self {
            size,
            began: now,
            ends: now.saturating_add(rules.length),
            groups: 0,
            people: BTreeMap::new(),
            been: BTreeSet::new(),
            known: BTreeSet::new(),
            to_settle: BTreeMap::new(),
            piles: BTreeMap::new(),
            next_pile: 0,
            asks: BTreeMap::new(),
            next_ask: 0,
        }
    }

    /// Count earlier visitors even after they leave, and reserve places for groups still travelling.
    pub fn fits(&self, rules: &Rules, now: u64, members: usize, pending: usize) -> bool {
        self.open(rules, now)
            && members > 0
            && members <= self.size.most()
            && members + self.been.len() <= rules.most_players.saturating_sub(pending)
    }

    pub fn open(&self, rules: &Rules, now: u64) -> bool {
        now < self.ends && now <= self.began.saturating_add(rules.arrive)
    }

    /// A group comes in, all of it or nobody. The world puts the goods into the bags.
    /// After a refusal the world calls `turn_away` for each of these trips, whatever the reason:
    /// it does nothing to one that came in before, and any other would wait for ever.
    pub fn arrive(&mut self, rules: &Rules, now: u64, group: &[Arrival]) -> Result<(), Refusal> {
        if !self.open(rules, now) {
            return Err(Refusal::NotPossibleHere {});
        }
        let trips: BTreeSet<TripId> = group.iter().map(|a| a.trip).collect();
        let players: BTreeSet<PlayerId> = group.iter().map(|a| a.player).collect();
        if group.is_empty() || trips.len() < group.len() || players.len() < group.len() {
            return Err(Refusal::Invalid {});
        }
        if trips.iter().any(|t| self.known.contains(t)) || players.iter().any(|p| self.been.contains(p)) {
            return Err(Refusal::Busy {});
        }
        if !self.fits(rules, now, group.len(), 0) {
            return Err(Refusal::NoRoom {});
        }
        for a in group {
            self.known.insert(a.trip);
            let traveller = Traveller {
                trip: a.trip,
                group: self.groups,
                brought: a.goods.iter().filter(|(_, n)| **n > 0).map(|(i, n)| (*i, *n)).collect(),
                pocket: Goods::new(),
                leaves: None,
                hit: None,
                gone: None,
            };
            self.people.insert(a.player, traveller);
            self.been.insert(a.player);
        }
        self.groups += 1;
        Ok(())
    }

    /// This trip doesn't come in: too late, no room, or nobody connected. It never will, and
    /// everything goes back. Repeating it changes nothing.
    pub fn turn_away(&mut self, trip: TripId) -> Result<(), Refusal> {
        if self.known.insert(trip) {
            self.to_settle.insert(trip, Settle::Cancel {});
            return Ok(());
        }
        let away = self.to_settle.get(&trip) == Some(&Settle::Cancel {});
        away.then_some(()).ok_or(Refusal::Busy {})
    }
}

/// Inside.
impl Round {
    fn inside(&mut self, now: u64, player: PlayerId) -> Result<&mut Traveller, Refusal> {
        let ends = self.ends;
        self.people.get_mut(&player).filter(|t| now < ends && t.gone.is_none()).ok_or(Refusal::NotInGame {})
    }

    pub fn same_group(&self, a: PlayerId, b: PlayerId) -> bool {
        let group = |p| self.people.get(&p).map(|t| t.group);
        group(a).is_some() && group(a) == group(b)
    }

    pub fn pocket(&self, player: PlayerId) -> Option<&Goods> {
        self.people.get(&player).map(|t| &t.pocket)
    }

    pub fn piles(&self) -> impl Iterator<Item = (PileId, &Pile)> {
        self.piles.iter().map(|(id, p)| (*id, p))
    }

    /// From the bag into the pocket. The world takes it out of the bag.
    pub fn stash(
        &mut self,
        rules: &Rules,
        content: &Content,
        now: u64,
        player: PlayerId,
        item: ItemId,
        amount: u32,
        bags: &dyn Bags,
    ) -> Result<(), Refusal> {
        let me = self.inside(now, player)?;
        if amount == 0 {
            return Err(Refusal::Invalid {});
        }
        if rules.not_in_pocket.contains(&item) {
            return Err(Refusal::NotPossibleHere {});
        }
        if !since(now, me.hit, rules.pocket_after_hit) {
            return Err(Refusal::Busy {});
        }
        if count(&bags.all(player), item) < amount {
            return Err(Refusal::NotEnoughItems {});
        }
        let mut pocket = me.pocket.clone();
        add(&mut pocket, item, amount);
        let slots = |(item, n): (&ItemId, &u32)| {
            let stack = content.item(*item).map_or(1, |i| i.stack.max(1));
            u64::from(n.div_ceil(stack))
        };
        if pocket.iter().map(slots).sum::<u64>() > rules.pocket_slots {
            return Err(Refusal::NoRoom {});
        }
        me.pocket = pocket;
        me.leaves = None;
        Ok(())
    }

    /// From the pocket into the bag. The world puts it there.
    pub fn unstash(
        &mut self,
        now: u64,
        player: PlayerId,
        item: ItemId,
        amount: u32,
        bags: &dyn Bags,
    ) -> Result<(), Refusal> {
        let me = self.inside(now, player)?;
        if amount == 0 {
            return Err(Refusal::Invalid {});
        }
        if count(&me.pocket, item) < amount {
            return Err(Refusal::NotEnoughItems {});
        }
        if !bags.has_room(player, item, amount) {
            return Err(Refusal::NoRoom {});
        }
        sub(&mut me.pocket, item, amount);
        me.leaves = None;
        Ok(())
    }

    /// Out of the bag onto the ground; the world takes it out of the bag. What was found goes
    /// first, so what was brought stays with its trip as long as possible.
    pub fn drop(
        &mut self,
        now: u64,
        player: PlayerId,
        item: ItemId,
        amount: u32,
        pos: Pos,
        bags: &dyn Bags,
    ) -> Result<(), Refusal> {
        let me = self.inside(now, player)?;
        if amount == 0 {
            return Err(Refusal::Invalid {});
        }
        let had = count(&bags.all(player), item);
        if had < amount {
            return Err(Refusal::NotEnoughItems {});
        }
        // Something of what was brought may have been used up.
        let with_me = had.saturating_add(count(&me.pocket, item));
        let brought = count(&me.brought, item).min(with_me);
        let found = amount.min(with_me - brought);
        me.brought.remove(&item);
        add(&mut me.brought, item, brought - (amount - found));
        me.leaves = None;
        let trip = me.trip;
        self.lay_down(item, found, pos, None);
        self.lay_down(item, amount - found, pos, Some(trip));
        Ok(())
    }

    /// Something of the place itself lies there from now on, and belongs to whoever finds it.
    pub fn leave(&mut self, item: ItemId, amount: u32, pos: Pos) {
        self.lay_down(item, amount, pos, None);
    }

    /// The number of the group that a player inside came with.
    pub fn group(&self, player: PlayerId) -> Option<u32> {
        self.people.get(&player).map(|t| t.group)
    }

    /// What a player inside carries and did not bring, also in the pocket.
    pub fn found(&self, player: PlayerId, bags: &dyn Bags) -> Goods {
        let Some(me) = self.people.get(&player) else { return Goods::new() };
        let mut goods = bags.all(player);
        me.pocket.iter().for_each(|(item, n)| add(&mut goods, *item, *n));
        for (item, brought) in &me.brought {
            if let Some(n) = goods.get_mut(item) {
                *n = n.saturating_sub(*brought);
            }
        }
        goods.retain(|_, n| *n > 0);
        goods
    }

    fn lay_down(&mut self, item: ItemId, amount: u32, pos: Pos, of: Option<TripId>) {
        let same = |p: &&mut Pile| p.item == item && p.pos == pos && p.of == of && !p.asked;
        let there = self.piles.values_mut().find(same);
        if let Some(sum) = there.as_ref().and_then(|p| p.amount.checked_add(amount)) {
            there.expect("found").amount = sum;
        } else if amount > 0 {
            self.piles.insert(PileId(self.next_pile), Pile { item, amount, pos, of, asked: false });
            self.next_pile += 1;
        }
    }

    /// Whether this player may pick it up: what somebody brought stays their trip's until the ledger has closed it.
    pub fn may_have(&self, player: PlayerId, pile: &Pile) -> bool {
        !pile.asked && pile.of.is_none_or(|of| self.people.get(&player).is_some_and(|me| me.trip == of))
    }

    /// Moves the heap at `from` that this player may have, as the claw of the tool arm carries it.
    pub fn drag(&mut self, player: PlayerId, from: Pos, to: Pos) {
        let mine = |p: &Pile| p.pos == from && self.may_have(player, p);
        let ids: Vec<PileId> = self.piles.iter().filter(|(_, p)| mine(p)).map(|(id, _)| *id).collect();
        for id in ids {
            if let Some(pile) = self.piles.get_mut(&id) {
                pile.pos = to;
            }
        }
    }

    /// Takes `amount` of an item out of the heap that pile `id` belongs to: everything for this player that lies at the
    /// same spot, what is nobody's first. A heap is known by one of its numbers, and keeps that one as long as anything is left of it.
    pub fn take_from_heap(
        &mut self,
        now: u64,
        player: PlayerId,
        id: PileId,
        item: ItemId,
        amount: u32,
        bags: &dyn Bags,
    ) -> Result<(), Refusal> {
        let trip = self.inside(now, player)?.trip;
        let pile = self.piles.get(&id).ok_or(Refusal::NoSuchThing {})?;
        if !self.may_have(player, pile) {
            return Err(Refusal::Busy {});
        }
        let pos = pile.pos;
        let here = |p: &Pile| !p.asked && p.of.is_none_or(|of| of == trip) && p.pos == pos;
        let there: u64 = self.piles.values().filter(|p| here(p) && p.item == item).map(|p| u64::from(p.amount)).sum();
        if amount == 0 || there < u64::from(amount) {
            return Err(Refusal::NotEnoughItems {});
        }
        if !bags.has_room(player, item, amount) {
            return Err(Refusal::NoRoom {});
        }
        let mut wanted = amount;
        let mut brought = 0;
        for own in [false, true] {
            for p in self.piles.values_mut().rev().filter(|p| here(p) && p.item == item && p.of.is_some() == own) {
                let got = wanted.min(p.amount);
                (p.amount, wanted) = (p.amount - got, wanted - got);
                brought += if own { got } else { 0 };
            }
        }
        self.piles.retain(|_, p| p.amount > 0);
        if !self.piles.contains_key(&id) {
            if let Some(next) = self.piles.iter().find(|(_, p)| here(p)).map(|(&next, _)| next) {
                let kept = self.piles.remove(&next).expect("found");
                self.piles.insert(id, kept);
            }
        }
        let me = self.inside(now, player)?;
        me.leaves = None;
        if brought > 0 {
            add(&mut me.brought, item, brought);
        }
        Ok(())
    }

    /// Picks up a whole pile. `Some` when the player has it at once. `None` when it belongs to
    /// somebody else's trip: then the ledger is asked, and `answer` brings the goods. Each
    /// player can wait for one answer, so nobody fills the queue of the others. `epoch` is
    /// that of the world's server now.
    pub fn take(
        &mut self,
        now: u64,
        epoch: u32,
        player: PlayerId,
        id: PileId,
        bags: &dyn Bags,
    ) -> Result<Option<Outcome>, Refusal> {
        let trip = self.inside(now, player)?.trip;
        let pile = self.piles.get_mut(&id).ok_or(Refusal::NoSuchThing {})?;
        let (item, amount) = (pile.item, pile.amount);
        if pile.asked {
            return Err(Refusal::Busy {});
        }
        if !bags.has_room(player, item, amount) {
            return Err(Refusal::NoRoom {});
        }
        if let Some(from) = pile.of.filter(|of| *of != trip) {
            // Its trip has ended, and in a moment it belongs to nobody.
            if self.to_settle.contains_key(&from) {
                return Err(Refusal::Busy {});
            }
            if self.asks.values().any(|a| a.player == player) {
                return Err(Refusal::Busy {});
            }
            pile.asked = true;
            let number = self.next_ask;
            self.next_ask += 1;
            self.asks.insert(number, HandOver { epoch, number, pile: id, item, amount, from, to: trip, player });
            self.inside(now, player)?.leaves = None;
            return Ok(None);
        }
        let brought = pile.of.is_some();
        self.piles.remove(&id);
        let me = self.inside(now, player)?;
        me.leaves = None;
        if brought {
            add(&mut me.brought, item, amount);
        }
        Ok(Some(Outcome::Got { player, item, amount }))
    }

    /// The question to send to the ledger, again and again until `answer`. Never more than
    /// one at a time: it ignores one that is overtaken.
    pub fn to_ask(&self) -> Option<&HandOver> {
        self.asks.values().next()
    }

    /// The ledger's answer. A repeated one changes nothing.
    pub fn answer(&mut self, now: u64, number: u64, yes: bool, bags: &dyn Bags) -> Option<Outcome> {
        let ask = self.asks.remove(&number)?;
        let over = now >= self.ends;
        let pile = self.piles.get_mut(&ask.pile)?;
        pile.asked = false;
        if !yes {
            return None;
        }
        // The trip may be settled by now, when the answer took long.
        let HandOver { player, item, amount, to, .. } = ask;
        let me = self.people.get_mut(&player).filter(|t| t.trip == to);
        let open = me.is_some() || self.to_settle.contains_key(&to);
        pile.of = open.then_some(to);
        let me = me.filter(|t| !over && t.gone.is_none() && bags.has_room(player, item, amount))?;
        add(&mut me.brought, item, amount);
        self.piles.remove(&ask.pile);
        Some(Outcome::Got { player, item, amount })
    }

    /// A blow landed on this player.
    pub fn hit(&mut self, now: u64, player: PlayerId) {
        if let Some(t) = self.people.get_mut(&player) {
            t.hit = Some(now);
            t.leaves = None;
        }
    }

    pub fn disconnected(&mut self, now: u64, player: PlayerId) {
        if let Some(t) = self.people.get_mut(&player) {
            t.gone.get_or_insert(now);
            t.leaves = None;
        }
    }

    pub fn connected(&mut self, player: PlayerId) {
        if let Some(t) = self.people.get_mut(&player) {
            t.gone = None;
        }
    }
}

/// Going home.
impl Round {
    /// Stands at an exit and wants out. `tick` finishes it, so a client can't say that the
    /// time is over.
    pub fn start_leaving(&mut self, rules: &Rules, now: u64, player: PlayerId) -> Result<(), Refusal> {
        let shut = now < self.began.saturating_add(rules.first_exit);
        let me = self.inside(now, player)?;
        if shut {
            return Err(Refusal::NotPossibleHere {});
        }
        if me.leaves.is_some() {
            return Err(Refusal::Busy {});
        }
        me.leaves = Some(now.saturating_add(rules.exit));
        Ok(())
    }

    /// The player moved.
    pub fn stop_leaving(&mut self, player: PlayerId) {
        if let Some(t) = self.people.get_mut(&player) {
            t.leaves = None;
        }
    }

    /// Everything in the bag lies where the player fell, only the pocket goes home.
    pub fn died(&mut self, player: PlayerId, pos: Pos, bags: &dyn Bags) -> Option<Outcome> {
        let t = self.people.remove(&player)?;
        // Found things are held back too until the trip is settled; that takes a moment.
        bags.all(player).into_iter().for_each(|(item, n)| self.lay_down(item, n, pos, Some(t.trip)));
        self.to_settle.insert(t.trip, Settle::Close { home: t.pocket });
        Some(Outcome::Lost { player, trip: t.trip })
    }

    /// Once every tick, after the commands and the fights.
    pub fn tick(&mut self, rules: &Rules, now: u64, bags: &dyn Bags, at: &dyn Fn(PlayerId) -> Pos) -> Vec<Outcome> {
        let mut out = Vec::new();
        let everybody: Vec<PlayerId> = self.people.keys().copied().collect();
        for player in everybody {
            let t = &self.people[&player];
            let gone = t.gone.is_some() && since(now, t.gone, rules.body_stays);
            if t.leaves.is_some_and(|at| now >= at && at < self.ends) {
                let t = self.people.remove(&player).expect("it is one of the keys");
                let mut home = bags.all(player);
                t.pocket.iter().for_each(|(item, n)| add(&mut home, *item, *n));
                self.to_settle.insert(t.trip, Settle::Close { home });
                out.push(Outcome::GotOut { player, trip: t.trip });
            } else if gone || now >= self.ends {
                out.extend(self.died(player, at(player), bags));
            }
        }
        out
    }

    /// Every trip that has ended here, for the ledger. The world names each again and again
    /// until `settled`, but only after this state is on its disk.
    pub fn to_settle(&self) -> impl Iterator<Item = (TripId, &Settle)> {
        self.to_settle.iter().map(|(t, s)| (*t, s))
    }

    /// The ledger has written it down. What the trip left here belongs to nobody now.
    pub fn settled(&mut self, trip: TripId) {
        if self.to_settle.remove(&trip).is_some() {
            self.piles.values_mut().filter(|p| p.of == Some(trip)).for_each(|p| p.of = None);
        }
    }

    /// The round is over and nobody waits for anything from it. Only then it is deleted.
    pub fn is_done(&self, now: u64) -> bool {
        now >= self.ends && self.people.is_empty() && self.to_settle.is_empty()
    }
}
