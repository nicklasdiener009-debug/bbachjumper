//! One short-lived world. Round owns admission and settlement, Players owns bags.
use crate::clockhound::Laden;
use crate::{commands::HAND_REACH_MM, guards, spoils::Spoils, wagons::Road, World};
use ff_api::{Arrival, EntityId, Event, Ground, PlayerId, Refusal, Stack, TeamId, TripId};
use ff_api::{LOST_TIME, PILES};
use ff_base::{Bad, Pos, Reader, Wire};
use ff_content::{Content, ItemId, Loot};
use ff_expeditions::{Bags, Goods, Outcome, Pile, PileId, Round, Rules, Settle, Size};
use ff_players::{Bag, Players};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// What lies at one spot: the number it is taken by, where it is, and how much of each item.
pub type Heap = (EntityId, Pos, BTreeMap<ItemId, u32>);

/// Piles are told apart from chests by their numbers.
/// Nobody litters a round with more. The fallen may.
const MOST_PILES: usize = 2000;
const ONE_HEAP_MM: u64 = 1000;

#[derive(Clone)]
pub(crate) struct Expedition {
    pub round: Round,
    rules: Rules,
    pub loot: Arc<Loot>,
    /// Saved in a section of its own.
    pub spoils: Spoils,
    /// The kinds of things that the players of each team have asked for. Saved in a section of its own.
    pub wants: BTreeMap<TeamId, BTreeSet<u8>>,
    /// Those that still stand.
    pub guards: guards::Guards,
    /// Those that are on the road. Saved in a section of its own.
    pub wagons: crate::wagons::Wagons,
    /// The way of the wagons, worked out once.
    pub road: Option<Arc<Road>>,
    /// What they have in mind, and the danger. Saved in a section of its own.
    pub alarm: crate::danger::Alarm,
    // Goods received on admission or found here, less confirmed exports.
    stock: BTreeMap<ItemId, u64>,
}

pub(crate) struct Carried<'a>(pub &'a Players, pub &'a Content);
impl Bags for Carried<'_> {
    fn all(&self, id: PlayerId) -> Goods {
        let mut goods = Goods::new();
        if let Some(p) = self.0.get(id) {
            for s in p.bag.slots().iter().flatten() {
                *goods.entry(s.item).or_default() += s.amount;
            }
        }
        goods
    }
    fn has_room(&self, id: PlayerId, item: ItemId, amount: u32) -> bool {
        self.0.get(id).is_some_and(|p| p.bag.fits(self.1, &[Stack { item, amount }]))
    }
}

impl Expedition {
    pub fn write(&self, out: &mut Vec<u8>) {
        self.round.write(out);
        self.stock.put(out);
        // where the chests were before they had a section of their own
        BTreeMap::<EntityId, Stack>::new().put(out);
        self.guards.put(out);
    }
    pub fn read(w: &World, r: &mut Reader) -> Result<Self, Bad> {
        let rules = Rules::read(&w.content).map_err(|_| Bad::Value)?;
        let round = Round::read(r)?;
        let stock: BTreeMap<ItemId, u64> = Wire::get(r)?;
        let chests: BTreeMap<EntityId, Stack> = Wire::get(r)?;
        let guards: guards::Guards = Wire::get(r)?;
        let spot = |id: PlayerId| {
            let n = id.0.checked_sub(guards::GUARDS)?;
            w.map.blocks().spots.get(n as usize).filter(|s| s.kind == "guard")
        };
        let inside = |p: Pos| w.map.inside(p.x, p.z);
        // the place of a wagon's guard goes with the wagon
        let post = |id: PlayerId, home: Pos| match crate::wagons::crew_kind(id) {
            Some(_) => inside(home),
            None => spot(id).is_some_and(|s| s.pos == home),
        };
        if guards.iter().any(|(id, g)| !post(*id, g.home) || !inside(g.pos)) {
            return Err(Bad::Value);
        }
        let open = chests.into_iter().map(|(id, s)| (id, vec![s])).collect();
        let spoils = Spoils { open, ..Spoils::default() };
        if !w.spoils_fit(&spoils) {
            return Err(Bad::Value);
        }
        let loot = Arc::new(w.content.expedition_loot().ok_or(Bad::Value)?);
        if w.travel.is_some()
            || stock.keys().any(|i| w.content.item(*i).is_none())
            || round.inside_players().any(|id| w.players.get(id).is_none_or(|p| p.put_away))
            || w.players.all().any(|(id, p)| round.pocket(id).is_none() && p.bag.slots().iter().any(Option::is_some))
        {
            return Err(Bad::Value);
        }
        let road = Road::of(&w.map).map(Arc::new);
        let (wants, wagons, alarm) = Default::default();
        Ok(Self { round, rules, stock, loot, spoils, wants, guards, wagons, road, alarm })
    }
    pub fn count(&self, mut add: impl FnMut(ItemId, u64, &[u64], &[u64])) {
        for s in self.spoils.open.values().flatten() {
            add(s.item, s.amount.into(), &[], &[]);
        }
        for (i, n) in &self.stock {
            add(*i, 0, &[*n], &[]);
        }
        for (_, p) in self.round.piles() {
            add(p.item, p.amount.into(), &[], &[]);
        }
        for pocket in self.round.inside_players().filter_map(|id| self.round.pocket(id)) {
            for (i, n) in pocket {
                add(*i, (*n).into(), &[], &[]);
            }
        }
        for (_, s) in self.round.to_settle() {
            if let Settle::Close { home } = s {
                for (i, n) in home {
                    add(*i, (*n).into(), &[], &[]);
                }
            }
        }
    }
    /// Something of the place itself is there from now on.
    pub fn found(&mut self, item: ItemId, amount: u32) {
        *self.stock.entry(item).or_default() += u64::from(amount);
    }
    /// And this is not any more.
    pub fn taken_away(&mut self, item: ItemId, amount: u32) {
        let n = self.stock.entry(item).or_default();
        *n = n.saturating_sub(amount.into());
    }
    pub fn settled(&mut self, trip: TripId) {
        for (t, s) in self.round.to_settle() {
            if let Settle::Close { home } = s {
                if t == trip {
                    for (i, n) in home {
                        *self.stock.entry(*i).or_default() -= u64::from(*n);
                    }
                }
            }
        }
        self.round.settled(trip);
    }
}

impl World {
    /// Flush the log before using the settlement outbox.
    pub fn round(&self) -> Option<&Round> {
        self.expedition.as_ref().map(|e| &e.round)
    }

    pub(crate) fn open_round(&mut self, size: Size) -> Result<(), Refusal> {
        if self.expedition.is_some() || self.travel.is_some() || self.players.all().next().is_some() || self.step != 0 {
            return Err(Refusal::NotPossibleHere {});
        }
        let rules = Rules::read(&self.content).map_err(|_| Refusal::Invalid {})?;
        let round = Round::new(&rules, self.tick(), size);
        let loot = Arc::new(self.content.expedition_loot().ok_or(Refusal::Invalid {})?);
        let spoils = self.seal_chests(&loot)?;
        let guards = self.new_guards();
        let ids: Vec<PlayerId> = guards.keys().copied().collect();
        let alarm = crate::danger::Alarm { chest: self.plain_chest_worth(&loot), ..Default::default() };
        self.expedition = Some(Expedition {
            round,
            rules,
            stock: BTreeMap::new(),
            loot,
            spoils,
            wants: BTreeMap::new(),
            guards,
            wagons: BTreeMap::new(),
            road: Road::of(&self.map).map(Arc::new),
            alarm,
        });
        ids.into_iter().for_each(|id| self.arm_guard(id));
        Ok(())
    }

    /// A porter brings more than the usual bag holds, and no trade widens it away from home.
    pub(crate) fn widen_for<N: Copy + Into<u64>>(
        &self,
        bag: &mut Bag,
        goods: &BTreeMap<ItemId, N>,
    ) -> Result<(), Refusal> {
        let stack = |item| self.content.item(item).map_or(1, |i| u64::from(i.stack.max(1)));
        let brought = goods.iter().map(|(item, n)| (*n).into().div_ceil(stack(*item)));
        match brought.fold(0, u64::saturating_add) {
            slots @ ..=256 if slots > bag.slots().len() as u64 => bag.resize(slots as u16),
            _ => Ok(()),
        }
    }

    pub(crate) fn admit(&mut self, group: &[Arrival]) -> Result<(), Refusal> {
        let now = self.tick();
        if self.expedition.is_none() {
            return Err(Refusal::NotPossibleHere {});
        }
        let mut bags = Vec::new();
        for a in group {
            let p = self.players.get(a.player).filter(|p| p.here).ok_or(Refusal::NotInGame {})?;
            let mut bag = p.bag.clone();
            self.widen_for(&mut bag, &a.goods)?;
            for (&item, &amount) in &a.goods {
                if amount == 0 {
                    return Err(Refusal::Invalid {});
                }
                bag.add(&self.content, &[Stack { item, amount }])?;
            }
            bags.push(bag);
        }
        let entrances: Vec<_> = self.map.places().iter().filter(|p| p.kind == "entrance").collect();
        let e = self.expedition.as_mut().expect("checked");
        let entrance = entrances.get(e.round.groups() as usize % entrances.len().max(1));
        e.round.arrive(&e.rules, now, group)?;
        for (a, bag) in group.iter().zip(bags) {
            if let Some(p) = entrance {
                self.players.put(a.player, self.map.land().on_ground(p.x, p.z));
            }
            *self.players.bag_mut(a.player).expect("checked") = bag;
            for (i, n) in &a.goods {
                *e.stock.entry(*i).or_default() += u64::from(*n);
            }
        }
        for a in group {
            if let Some(carried) = self.carried.remove(&a.trip) {
                self.unpack_pieces(a.player, &carried.pieces, &carried.pieces);
            }
        }
        Ok(())
    }

    /// Where the stairs within reach lead: nobody can be below the land, so what lies under
    /// it is a hall or a level beside the map. Stairs number n go down to `stairs_down`
    /// number n, and back.
    fn stairs(&self, pos: Pos) -> Option<Pos> {
        let all = |kind: &'static str| {
            let places = self.map.places().iter().filter(move |p| p.kind == kind);
            places.map(|p| self.map.land().on_ground(p.x, p.z))
        };
        [("stairs", "stairs_down"), ("stairs_down", "stairs")].into_iter().find_map(|(from, to)| {
            let n = all(from).position(|at| at.distance(pos) <= self.far(HAND_REACH_MM))?;
            all(to).nth(n)
        })
    }

    /// Takes the way out, or the stairs, within reach.
    pub(crate) fn exit(&mut self, id: PlayerId, pos: Pos) -> Result<(), Refusal> {
        let now = self.tick();
        if let Some(to) = self.stairs(pos) {
            let e = self.expedition.as_mut().ok_or(Refusal::NotPossibleHere {})?;
            e.round.stop_leaving(id);
            self.players.put(id, to);
            return Ok(());
        }
        let reach = self.far(HAND_REACH_MM);
        let e = self.expedition.as_mut().ok_or(Refusal::NotPossibleHere {})?;
        if !self.map.places().iter().any(|p| {
            matches!(p.kind.as_str(), "exit" | "deep_exit")
                && self.map.land().on_ground(p.x, p.z).distance(pos) <= reach
        }) {
            return Err(Refusal::TooFar {});
        }
        let new = e.round.leaves(id).is_none();
        e.round.start_leaving(&e.rules, now, id)?;
        if new {
            self.exit_heard(pos);
        }
        Ok(())
    }

    /// With what their hounds carry.
    pub(crate) fn carried(&self) -> impl Bags + '_ {
        Laden { players: &self.players, content: &self.content, animals: &self.animals, hounds: &self.clock_hounds }
    }

    /// What lies on the ground, under the numbers that `Take` knows it by.
    pub fn dropped(&self) -> impl Iterator<Item = (EntityId, &Pile)> {
        self.expedition.iter().flat_map(|e| e.round.piles()).map(|(id, p)| (EntityId(PILES + id.0), p))
    }

    /// What this player may pick up, as heaps: all that lies at one spot, under the lowest of its numbers. What others
    /// brought shows once the ledger has closed their trip.
    pub fn heaps(&self, player: PlayerId) -> impl Iterator<Item = Heap> {
        let mut heaps: BTreeMap<(i32, i32, i32), Heap> = BTreeMap::new();
        for (id, p) in self.dropped().filter(|(_, p)| self.round().is_some_and(|r| r.may_have(player, p))) {
            let heap = heaps.entry((p.pos.x, p.pos.y, p.pos.z)).or_insert((id, p.pos, BTreeMap::new()));
            let n = heap.2.entry(p.item).or_default();
            *n = n.saturating_add(p.amount);
        }
        heaps.into_values()
    }

    /// Picks up from the heap that lies under this number.
    pub(crate) fn take_pile(
        &mut self,
        player: PlayerId,
        pos: Pos,
        entity: EntityId,
        stack: Stack,
    ) -> Result<(), Refusal> {
        let now = self.tick();
        let (_, pile) = self.dropped().find(|(id, _)| *id == entity).ok_or(Refusal::NoSuchThing {})?;
        self.reaches(player, pos, pile.pos)?;
        let e = self.expedition.as_mut().ok_or(Refusal::NotPossibleHere {})?;
        let id = PileId(entity.0 - PILES);
        let bags = Carried(&self.players, &self.content);
        e.round.take_from_heap(now, player, id, stack.item, stack.amount, &bags)?;
        self.players.bag_mut(player).expect("present").add(&self.content, &[stack])?;
        self.tell(player, Event::GotItems { item: stack.item, amount: stack.amount });
        Ok(())
    }

    /// Between the bag and the safe pocket.
    pub(crate) fn pocket(&mut self, player: PlayerId, stack: Stack, out: bool) -> Result<(), Refusal> {
        let now = self.tick();
        let e = self.expedition.as_mut().ok_or(Refusal::NotPossibleHere {})?;
        let Stack { item, amount } = stack;
        let bags = Carried(&self.players, &self.content);
        if out {
            e.round.unstash(now, player, item, amount, &bags)?;
            self.players.bag_mut(player).expect("inside").add(&self.content, &[stack])?;
        } else {
            e.round.stash(&e.rules, &self.content, now, player, item, amount, &bags)?;
            self.players.bag_mut(player).expect("inside").take(&vec![(stack.item, stack.amount)])?;
            self.take_off_missing(player);
        }
        Ok(())
    }

    /// Lays it on a heap that lies at the feet, or begins one.
    pub(crate) fn drop_items(&mut self, player: PlayerId, pos: Pos, stack: Stack) -> Result<(), Refusal> {
        let now = self.tick();
        if self.dropped().count() >= MOST_PILES {
            return Err(Refusal::NoRoom {});
        }
        let near = self.dropped().map(|(_, p)| p.pos).filter(|p| p.within(pos, ONE_HEAP_MM));
        let pos = near.min_by_key(|p| (p.distance(pos), p.x, p.z)).unwrap_or(pos);
        let e = self.expedition.as_mut().ok_or(Refusal::NotPossibleHere {})?;
        if stack.amount > self.players.get(player).map_or(0, |p| p.bag.count(stack.item)) {
            return Err(Refusal::NotEnoughItems {});
        }
        // What the hound has isn't used up: what was brought stays so.
        let bags = Laden {
            players: &self.players,
            content: &self.content,
            animals: &self.animals,
            hounds: &self.clock_hounds,
        };
        e.round.drop(now, player, stack.item, stack.amount, pos, &bags)?;
        self.players.bag_mut(player).expect("inside").take(&vec![(stack.item, stack.amount)])?;
        self.take_off_missing(player);
        Ok(())
    }

    pub(crate) fn round_step(&mut self, before: Vec<(PlayerId, Pos)>) {
        let now = self.tick();
        self.danger_grows();
        let Some(e) = &mut self.expedition else { return };
        for (id, pos) in before {
            if self.players.get(id).is_some_and(|p| p.pos != pos) {
                e.round.stop_leaving(id);
            }
        }
        if !self.step.is_multiple_of(ff_base::STEPS_PER_TICK) {
            return;
        }
        self.wagons_drive();
        self.flood_rises();
        let Some(e) = &mut self.expedition else { return };
        let at = |id| self.players.get(id).expect("admitted").pos;
        let bags = Laden {
            players: &self.players,
            content: &self.content,
            animals: &self.animals,
            hounds: &self.clock_hounds,
        };
        let outcomes = e.round.tick(&e.rules, now, &bags, &at);
        // Whoever was away too long is not there to be told, so the clock is the only cause said here.
        for outcome in outcomes {
            self.finish(outcome, LOST_TIME);
        }
    }

    /// `why` is one of the `LOST_*`.
    pub(crate) fn died(&mut self, id: PlayerId, why: u8) {
        if guards::is_guard(id) {
            return self.guard_falls(id);
        }
        let Some(e) = &mut self.expedition else { return };
        let pos = self.players.get(id).expect("fighter").pos;
        let bags = Laden {
            players: &self.players,
            content: &self.content,
            animals: &self.animals,
            hounds: &self.clock_hounds,
        };
        if let Some(outcome) = e.round.died(id, pos, &bags) {
            self.finish(outcome, why);
        }
    }

    /// It lies there for the rest of the round, unless hunters are sent: see `danger.rs`.
    fn guard_falls(&mut self, id: PlayerId) {
        let left = self.guard_leaves(id);
        let Some(e) = &mut self.expedition else { return };
        let Some(guard) = e.guards.remove(&id) else { return };
        e.alarm.minds.remove(&id);
        if e.alarm.paid.insert(id) {
            for s in left {
                e.round.leave(s.item, s.amount, guard.pos);
                e.found(s.item, s.amount);
            }
        }
        self.fights.forget(id);
        self.fights.gear.remove(&id);
        self.retune(id);
    }

    /// The tick at which the exits of a round open.
    pub fn exits_open(&self) -> Option<u64> {
        self.expedition.as_ref().map(|e| e.round.began().saturating_add(e.rules.first_exit))
    }

    fn finish(&mut self, outcome: Outcome, why: u8) {
        let (id, trip, out) = match outcome {
            Outcome::GotOut { player, trip } => (player, trip, true),
            Outcome::Lost { player, trip } => (player, trip, false),
            Outcome::Got { .. } => unreachable!("no handover in a tick"),
        };
        if !out {
            // still in the bag here: what lies on the ground now is a copy of it
            let goods = self.carried().all(id).into_iter().collect();
            self.tell(id, Event::TripLost { why, goods });
        }
        self.tell(id, Event::TripOver { out });
        self.hounds_go_with(id);
        let bag = self.players.bag_mut(id).expect("admitted");
        *bag = Bag::with_slots(vec![None; bag.slots().len()]);
        self.fights.send_off(id);
        // own pieces go home with whoever gets out, and are lost with whoever doesn't
        self.carried.remove(&trip);
        let pieces = self.pack_pieces(id);
        if out && !pieces.is_empty() {
            self.carried.insert(trip, crate::Carried { took: vec![], pieces });
        }
        // the pocket is empty: what was worn from it is gone
        self.take_off_missing(id);
        if self.players.get(id).is_some_and(|p| p.here) {
            self.leave(id).expect("present");
        }
        self.left.remove(&id);
        self.players.put_away(id);
    }
}
