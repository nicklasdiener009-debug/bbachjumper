//! Raiders from other worlds. Their own world sends them with a trip, and here they are
//! players of a team that stands for theirs. Home is off the raided team's land again. What
//! they take with them then waits in [`Guests::leaving`] until the server has told their
//! world, and it did so through the ledger.

use crate::World;
use ff_api::{PlayerId, Refusal, Stack, TeamId, TripId};
use ff_base::{wire_struct, Bad, Reader, Wire};
use ff_content::{Form, ItemId};
use ff_players::{Bag, BAG_SLOTS};
use ff_raids::{RaidId, Side};
use std::collections::BTreeMap;

/// The teams that stand for those of other worlds.
const FIRST_GUEST_TEAM: u16 = 1 << 15;

type Goods = BTreeMap<ItemId, u64>;

wire_struct! {
    #[derive(Copy)]
    pub struct Guest { pub trip: TripId, pub raid: u64 }
}

wire_struct! {
    #[derive(Default)]
    pub struct Guests {
        /// Those who are here now.
        pub here: BTreeMap<PlayerId, Guest>,
        /// Trips that are over, and what goes home with them.
        pub leaving: BTreeMap<TripId, Goods>,
        /// Everything that ever came with a guest, and that ever left with one.
        pub brought: Goods,
        pub left: Goods,
    }
}

impl Guests {
    pub(crate) fn is_empty(&self) -> bool {
        self.here.is_empty() && self.leaving.is_empty() && self.brought.is_empty() && self.left.is_empty()
    }

    pub(crate) fn read(w: &World, r: &mut Reader) -> Result<Self, Bad> {
        let g = Self::get(r)?;
        let known = |goods: &Goods| goods.keys().all(|i| w.content.item(*i).is_some());
        if g.here.keys().any(|p| w.players.get(*p).is_none())
            || !g.leaving.values().all(known)
            || !known(&g.brought)
            || !known(&g.left)
        {
            return Err(Bad::Value);
        }
        Ok(g)
    }
}

/// The team that stands for the raiders of a raid from another world.
pub(crate) fn guest_team(raid: u64) -> TeamId {
    TeamId(FIRST_GUEST_TEAM | (raid as u16 & (FIRST_GUEST_TEAM - 1)))
}

fn add(to: &mut Goods, item: ItemId, n: u64) {
    if n > 0 {
        let sum = to.entry(item).or_default();
        *sum = sum.saturating_add(n);
    }
}

impl World {
    pub fn guests(&self) -> &Guests {
        &self.guests
    }

    pub(crate) fn is_guest(&self, player: PlayerId) -> bool {
        self.guests.here.contains_key(&player)
    }

    /// The server has seen the trip open in the ledger, with these goods.
    pub(crate) fn visit(&mut self, raid: u64, name: &str, trip: TripId, goods: &Goods) -> Result<PlayerId, Refusal> {
        let m = self.hours.raiders.matches.get(&raid).copied().filter(|m| m.raiding == 0);
        let m = m.ok_or(Refusal::NoSuchThing {})?;
        if !self.hours.raids.raid_of(RaidId(raid)).is_some_and(|(_, side)| side == Side::Raided {}) {
            return Err(Refusal::NotPossibleHere {});
        }
        // Who is there already and lost the line comes back to their body.
        if let Some(&player) = self.guests.here.iter().find(|(_, g)| g.trip == trip).map(|(p, _)| p) {
            if self.players.get(player).is_some_and(|p| !p.here) {
                let first = !self.is_online(m.raiders);
                self.players.join(name, m.raiders, self.map.start(m.raided), self.most_players())?;
                if first {
                    self.tell_sites(m.raiders, true);
                }
                // As for whoever comes back at home: no longer gone, and on their feet.
                self.left.remove(&player);
                self.raider_is_back(player);
                self.stand_free(player);
            }
            // they are here with their pieces already
            self.carried.remove(&trip);
            return Ok(player);
        }
        if self.guests.leaving.contains_key(&trip) {
            return Err(Refusal::Busy {});
        }
        let mut bag = Bag::new(BAG_SLOTS);
        self.widen_for(&mut bag, goods)?;
        for (&item, &n) in goods {
            let amount = u32::try_from(n).map_err(|_| Refusal::Invalid {})?;
            if amount == 0 || self.content.item(item).is_none_or(|i| i.form != Form::Solid) {
                return Err(Refusal::Invalid {});
            }
            bag.add(&self.content, &[Stack { item, amount }])?;
        }
        let camp = self.camp_beside(m.raided);
        let first = !self.is_online(m.raiders);
        let player = self.players.join(name, m.raiders, camp, self.most_players())?;
        *self.players.bag_mut(player).expect("just joined") = bag;
        self.players.put(player, camp);
        self.stand_free(player);
        if first {
            self.tell_sites(m.raiders, true);
        }
        self.guests.here.insert(player, Guest { trip, raid });
        self.report_guest(m.raided, name);
        if let Some(before) = self.deeds.known.insert((raid, trip.home, name.into()), player) {
            self.hours.raids.same_raider(RaidId(raid), before, player);
        }
        if let Some(carried) = self.carried.remove(&trip) {
            self.unpack_pieces(player, &carried.pieces, &carried.pieces);
        }
        for (&item, &n) in goods {
            add(&mut self.guests.brought, item, n);
        }
        Ok(player)
    }

    /// The nearest ground east of the team's start that is not its land.
    fn camp_beside(&self, team: TeamId) -> ff_base::Pos {
        let start = self.map.start(team);
        let step = 5_000;
        let outside = (1..1000)
            .map(|n| start.x.saturating_add(n * step))
            .find(|&x| self.owner(self.map.site_at(x, start.z)) != Some(team));
        self.map.land().on_ground(outside.unwrap_or(start.x), start.z)
    }

    /// The server has had the ledger close the trip.
    pub(crate) fn visit_settled(&mut self, trip: TripId) -> Result<(), Refusal> {
        self.carried.remove(&trip);
        self.deeds.trips.remove(&trip);
        self.guests.leaving.remove(&trip).map(drop).ok_or(Refusal::NoSuchThing {})
    }

    /// A guest goes home. Alive, with what they carry and took. Dead or left inside, with
    /// nothing, and what they brought is the raided team's.
    pub(crate) fn guest_leaves(&mut self, player: PlayerId, alive: bool) {
        // The last blow may be a moment old, and the raids are looked at once a tick.
        if let Some(guest) = self.guests.here.get(&player).copied() {
            let (hours, raid) = (&self.hours, RaidId(guest.raid));
            let attacked = hours.raids.has_attacked(&hours.rules, raid, player);
            if attacked {
                self.guest_attacked(player);
            }
            // One who is inside at the end has not fallen: the raid is gone by then.
            if !alive && self.hours.raids.is_running(raid) {
                self.deeds.trips.entry(guest.trip).or_default().fell = true;
            }
        }
        let Some(guest) = self.guests.here.remove(&player) else { return };
        self.needs.remove(&player);
        let Some(p) = self.players.get(player) else { return };
        let (slots, here) = (p.bag.slots().len(), p.here);
        let mut carried = Goods::new();
        for s in p.bag.slots().iter().flatten() {
            add(&mut carried, s.item, s.amount.into());
        }
        let raiders = &mut self.hours.raiders;
        for (item, n) in raiders.sacks.remove(&player).into_iter().chain(raiders.brought.remove(&player)).flatten() {
            add(&mut carried, item, n);
        }
        let home = if alive {
            for (&item, &n) in &carried {
                add(&mut self.guests.left, item, n);
            }
            carried
        } else {
            if let Some(m) = raiders.matches.get(&guest.raid) {
                let returned = raiders.returned.entry(m.raided).or_default();
                for (item, n) in carried {
                    add(returned, item, n);
                }
            }
            Goods::new()
        };
        *self.players.bag_mut(player).expect("known player") = Bag::with_slots(vec![None; slots]);
        self.fights.send_off(player);
        self.carried.remove(&guest.trip);
        let pieces = self.pack_pieces(player);
        if alive && !pieces.is_empty() {
            self.carried.insert(guest.trip, crate::Carried { took: vec![], pieces });
        }
        self.fights.forget(player);
        if here {
            let _ = self.leave(player);
        }
        // Nothing of them stays: the next raid's team starts empty.
        self.tending.remove(&player);
        self.nursing.retain(|by, n| *by != player && n.mate != player);
        self.left.remove(&player);
        self.hours.seen.remove(&player);
        self.cellars.knocked.remove(&player);
        self.players.forget(player);
        self.seasons.away.remove(&player);
        self.guests.leaving.insert(guest.trip, home);
    }

    /// Those whose raid is over and who never were on the raided land, or left it.
    pub(crate) fn send_guests_home(&mut self) {
        let over: Vec<PlayerId> = self
            .guests
            .here
            .iter()
            .filter(|(_, g)| !self.hours.raids.is_running(RaidId(g.raid)))
            .map(|(p, _)| *p)
            .collect();
        for player in over {
            self.guest_leaves(player, true);
        }
    }
}
