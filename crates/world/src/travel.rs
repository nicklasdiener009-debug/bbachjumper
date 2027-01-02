//! Home keeps the original goods in its count until the ledger ends the trip.
//! The two cumulative flows live here so the core section keeps its old layout.
use crate::World;
use ff_api::{Event, PlayerId, Refusal, Stack, TripId};
use ff_base::{wire_struct, Bad, Reader, Wire};
use ff_content::{Form, ItemId, UnlockId};
use ff_players::Bag;
use ff_raids::RaidId;
use ff_trips::{Goods, Trips};

#[derive(Clone)]
pub(crate) struct Travel {
    pub trips: Trips,
    pub brought: Goods,
    pub left: Goods,
}

wire_struct! {
    /// What a trip to an expedition has brought, for a player who is not back yet to hear of it.
    pub struct Homecoming { pub goods: Goods, pub learnt: Vec<UnlockId>, pub places: u8 }
}

/// Nobody is told of more kinds; the dearest come first.
const MOST_TOLD: usize = 16;

fn valid(w: &World, goods: &Goods) -> bool {
    goods.iter().all(|(item, n)| *n > 0 && w.content.item(*item).is_some_and(|i| i.form == Form::Solid))
}

impl Travel {
    pub fn write(&self, out: &mut Vec<u8>) {
        self.trips.write(out);
        self.brought.put(out);
        self.left.put(out);
    }

    pub fn read(w: &World, r: &mut Reader) -> Result<Self, Bad> {
        let t = Self { trips: Trips::read(r)?, brought: Wire::get(r)?, left: Wire::get(r)? };
        if t.trips.identity().1 != w.epoch
            || !valid(w, &t.brought)
            || !valid(w, &t.left)
            || t.trips.travellers().any(|(id, a)| {
                !valid(w, &a.goods)
                    || !w.players.get(id).is_some_and(|p| p.put_away && p.bag.slots().iter().all(Option::is_none))
            })
            || t.trips.parcels().any(|(id, g)| w.players.get(id).is_none() || !valid(w, g))
        {
            return Err(Bad::Value);
        }
        Ok(t)
    }
}

impl World {
    /// Once, as soon as they are there to hear it.
    pub(crate) fn tell_homecoming(&mut self, player: PlayerId) {
        let Some(home) = self.homecomings.remove(&player) else { return };
        let worth = |item: ItemId, n: u64| self.content.item(item).map_or(0, |i| u64::from(i.value).saturating_mul(n));
        let mut goods: Vec<_> = home.goods.into_iter().collect();
        goods.sort_by_key(|&(item, n)| (std::cmp::Reverse(worth(item, n)), item));
        let goods = goods.into_iter().map(|(item, n)| (item, u32::try_from(n).unwrap_or(u32::MAX)));
        let goods = goods.take(MOST_TOLD).collect();
        let learnt = home.learnt.into_iter().take(MOST_TOLD).collect();
        self.tell(player, Event::BroughtHome { goods, learnt, places: home.places });
    }

    /// Send pending opens only after flushing the command log.
    pub fn trips(&self) -> Option<&Trips> {
        self.travel.as_ref().map(|t| &t.trips)
    }

    /// Whether this player could set off now: `Depart` refuses for the same reasons.
    pub fn may_depart(&self, player: PlayerId) -> Result<(), Refusal> {
        self.may_go(player, false)
    }

    /// A raider leaves the own land behind on purpose, also while others raid it.
    pub(crate) fn may_go(&self, player: PlayerId, raiding: bool) -> Result<(), Refusal> {
        if !self.players.get(player).is_some_and(|p| p.here) {
            return Err(Refusal::NotInGame {});
        }
        // A visitor is on a trip of their own world already.
        if self.expedition.is_some() || self.is_guest(player) {
            return Err(Refusal::NotPossibleHere {});
        }
        // The reason is said where there is a word for it; a raid comes first, or a fight would hide it.
        if (!raiding && self.body_has_to_stay(player)) || self.hours.raids.visitors().any(|(id, ..)| id == player) {
            return Err(Refusal::Busy {});
        }
        if self.fights.is_open(player) || self.fights.is_armed(player) || self.fights.has_fallen(player) {
            return Err(Refusal::NotWhileFighting {});
        }
        if self.animals.carries(player) {
            return Err(Refusal::NotWhileRiding {});
        }
        if self.players.crafting(player).next().is_some() || self.trips().is_some_and(|t| t.away(player).is_some()) {
            return Err(Refusal::Busy {});
        }
        Ok(())
    }

    pub(crate) fn depart(&mut self, player: PlayerId, home: u64, host: u64) -> Result<(), Refusal> {
        // Asked again for a raider who has crossed: they may have picked something up since.
        // Then they didn't go, and can cross anew.
        if let Err(no) = self.may_go(player, self.hours.raids.away_in(player).is_some()) {
            let now = self.tick();
            self.hours.raids.home_again(&self.hours.rules, now, player, true);
            return Err(no);
        }
        let p = self.players.get(player).expect("checked");
        let mut goods = Goods::new();
        for s in p.bag.slots().iter().flatten() {
            *goods.entry(s.item).or_default() += u64::from(s.amount);
        }
        let empty = Bag::with_slots(vec![None; p.bag.slots().len()]);
        let trip = if let Some(t) = &mut self.travel {
            if t.trips.identity().0 != home {
                return Err(Refusal::Invalid {});
            }
            t.trips.depart(player, host, goods)?
        } else {
            let mut trips = Trips::new(home);
            trips.start(self.epoch);
            let trip = trips.depart(player, host, goods)?;
            self.travel = Some(Travel { trips, brought: Goods::new(), left: Goods::new() });
            trip
        };
        self.pack_for(trip, player);
        self.leave(player).expect("present player");
        self.fights.send_off(player);
        self.left.remove(&player);
        self.players.put_away(player);
        *self.players.bag_mut(player).expect("known player") = empty;
        self.learners.entry(player).or_default().left = self.step;
        Ok(())
    }

    pub(crate) fn trip_ended(&mut self, trip: TripId, goods: &Goods) -> Result<(), Refusal> {
        if !valid(self, goods) {
            return Err(Refusal::Invalid {});
        }
        let Some(t) = &mut self.travel else { return Ok(()) };
        let Some((id, away)) = t.trips.travellers().find(|(_, a)| a.trip == trip) else { return Ok(()) };
        let (sent, mut goods) = (away.goods.clone(), goods.clone());
        let places = self.read_maps(id, &mut goods);
        let learnt = self.read_drawings(id, &mut goods);
        let goods = &goods;
        let Some(t) = &mut self.travel else { return Ok(()) };
        let fits = |total: &Goods, extra: &Goods| {
            extra.iter().all(|(i, n)| total.get(i).copied().unwrap_or_default().checked_add(*n).is_some())
        };
        if !fits(&t.brought, goods) || !fits(&t.left, &sent) || t.trips.parcel(id).is_some_and(|p| !fits(p, goods)) {
            return Err(Refusal::Invalid {});
        }
        let now = self.step / ff_base::STEPS_PER_TICK;
        t.trips.ended(trip, goods.clone());
        // Whoever brings home more than they took along has filled a sack over there, which
        // counts as an attack like it does between teams of one world.
        let more = |(i, n): (&ItemId, &u64)| Some((*i, n.saturating_sub(sent.get(i).copied().unwrap_or(0))));
        let gain: Goods = goods.iter().filter_map(more).filter(|(_, n)| *n > 0).collect();
        let raid = self.hours.raids.away_in(id);
        if raid.is_none() && !(gain.is_empty() && learnt.is_empty() && places == 0) {
            self.homecomings.insert(id, Homecoming { goods: gain.clone(), learnt, places });
        }
        // So do enough blows at a wall; the other world counted them.
        let deeds = self.deeds.trips.remove(&trip).unwrap_or_default();
        if let Some(raid) = raid.filter(|_| deeds.attacked || !gain.is_empty()) {
            self.hours.raids.attacked_there(&self.hours.rules, raid, id);
        }
        self.hours.raids.home_again(&self.hours.rules, now, id, !deeds.fell);
        for (sum, items) in [(&mut t.brought, goods), (&mut t.left, &sent)] {
            for (item, n) in items {
                *sum.entry(*item).or_default() += n;
            }
        }
        if let Some(carried) = self.carried.remove(&trip) {
            self.unpack_pieces(id, &carried.pieces, &carried.took);
        }
        // Not in the report of a later hour: the news can come very late.
        let this_hour = |team, raid: RaidId| self.report_hour(team) == u32::try_from(raid.0 >> 16).ok();
        let team = self.players.get(id).map(|p| p.team);
        if let Some(team) = team.filter(|team| raid.is_some_and(|raid| this_hour(*team, raid))) {
            self.report_gain(team, gain);
            self.add_walls(team, deeds.walls);
        }
        if self.players.get(id).is_some_and(|p| p.here) {
            self.tell_homecoming(id);
        }
        self.practise_trip(id);
        self.collect_returns();
        Ok(())
    }

    pub(crate) fn collect_returns(&mut self) {
        let Some(t) = &mut self.travel else { return };
        let waiting: Vec<_> =
            t.trips.parcels().filter(|(id, _)| t.trips.away(*id).is_none()).map(|(id, _)| id).collect();
        for id in waiting {
            let bag = self.players.bag_mut(id).expect("known player");
            t.trips.collect(id, |item, n| {
                let amount = u32::try_from(n).unwrap_or(u32::MAX);
                let rest = bag.fill(&self.content, &[Stack { item, amount }]).expect("solid item");
                u64::from(amount - rest.first().map_or(0, |s| s.amount))
            });
        }
    }
}
