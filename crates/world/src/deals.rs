//! Trading face to face: two players of different teams stand at a Market Hall, each lays out
//! goods, both see both lots, and when both agree the goods change bags in one go.
//!
//! The goods stay in the bags until then, so calling a trade off moves nothing and nothing can be
//! lost. Whatever changes a lot takes back both agreements, and an agreement names the number of
//! the lot it was given for, so that nobody agrees to what they have not seen. As in
//! `commands.rs`, everything is checked before anything changes.

use crate::commands::{Who, HAND_REACH_MM, MARKET};
use crate::{stacks, World};
use ff_api::{Event, PlayerId, Refusal, TeamId, DEAL_ASKED, DEAL_OFF, DEAL_STRUCK, MOST_DEALT};
use ff_base::wire_struct;
use ff_content::{Amounts, Form, ItemId};
use ff_players::Bag;
use std::collections::BTreeMap;

/// Face to face: no further apart than this.
const FACE_REACH_MM: u64 = 8000;

wire_struct! {
    /// What one player has laid out for another.
    pub struct Stall {
        pub with: PlayerId,
        /// Never 0 of something. It is still in the bag.
        pub goods: BTreeMap<ItemId, u32>,
        /// No two lots ever have the same number.
        pub number: u64,
        pub agreed: bool,
    }
}

wire_struct! {
    #[derive(Default)]
    pub struct Deals {
        /// By who laid it out.
        pub stalls: BTreeMap<PlayerId, Stall>,
        /// The number of the latest lot.
        pub last: u64,
    }
}

impl Deals {
    pub(crate) fn untouched(&self) -> bool {
        self.stalls.is_empty() && self.last == 0
    }
}

/// Somebody of another team who stands at the same hall, and the trade with them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DealView {
    pub with: PlayerId,
    pub team: TeamId,
    pub name: String,
    /// What the asking player has laid out for them. `None`: nothing yet.
    pub mine: Option<BTreeMap<ItemId, u32>>,
    pub theirs: Option<BTreeMap<ItemId, u32>>,
    /// To be named when agreeing. 0 without a lot of theirs.
    pub their_number: u64,
    pub agreed: bool,
    pub they_agreed: bool,
}

impl World {
    /// Who the player can trade with right now, in the order of their numbers.
    pub fn deals_for(&self, player: PlayerId) -> Vec<DealView> {
        let Some(me) = self.players.get(player).filter(|p| p.here) else { return Vec::new() };
        if self.round().is_some() || self.halls_near(player, me.pos).next().is_none() {
            return Vec::new();
        }
        let view = |(with, them): (PlayerId, &ff_players::Player)| {
            self.face(player, with).ok()?;
            let mine = self.deals.stalls.get(&player).filter(|s| s.with == with);
            let theirs = self.deals.stalls.get(&with).filter(|s| s.with == player);
            Some(DealView {
                with,
                team: them.team,
                name: them.name.clone(),
                mine: mine.map(|s| s.goods.clone()),
                theirs: theirs.map(|s| s.goods.clone()),
                their_number: theirs.map_or(0, |s| s.number),
                agreed: mine.is_some_and(|s| s.agreed),
                they_agreed: theirs.is_some_and(|s| s.agreed),
            })
        };
        self.players.all().filter_map(view).collect()
    }

    fn halls_near(&self, player: PlayerId, pos: ff_base::Pos) -> impl Iterator<Item = ff_api::EntityId> + '_ {
        let kind = self.content.find_machine(MARKET).map(ff_building::Kind::Machine);
        let halls = kind.into_iter().flat_map(|k| self.building.of_kinds(std::iter::once(k)));
        halls.filter(move |hall| {
            self.building.distance(&self.content, *hall, pos).is_some_and(|far| far <= self.arm(player, HAND_REACH_MM))
        })
    }

    /// Whether these two may trade here and now.
    fn face(&self, one: PlayerId, other: PlayerId) -> Result<(), Refusal> {
        let get = |id| self.players.get(id).filter(|p| p.here).ok_or(Refusal::NoSuchThing {});
        let (a, b) = (get(one)?, get(other)?);
        if a.team == b.team || self.is_guest(one) || self.is_guest(other) {
            return Err(Refusal::NotPossibleHere {});
        }
        if [one, other].iter().any(|p| self.fights.has_fallen(*p) || self.fights.is_armed(*p)) {
            return Err(Refusal::Busy {});
        }
        let both = |hall| {
            self.building.distance(&self.content, hall, b.pos).is_some_and(|far| far <= self.arm(other, HAND_REACH_MM))
        };
        if a.pos.distance(b.pos) > self.arm(one, FACE_REACH_MM) || !self.halls_near(one, a.pos).any(both) {
            return Err(Refusal::TooFar {});
        }
        Ok(())
    }

    /// Lays goods out for somebody, or changes the lot. It may be empty.
    pub(crate) fn lay_out(&mut self, who: Who, with: PlayerId, goods: &BTreeMap<ItemId, u32>) -> Result<(), Refusal> {
        self.face(who.id, with)?;
        let tradable = |(item, n): (&ItemId, &u32)| {
            *n > 0
                && !self.is_key_part(*item)
                && self.content.item(*item).is_some_and(|i| i.form == Form::Solid && i.stack > 0)
        };
        if goods.len() > MOST_DEALT || !goods.iter().all(tradable) {
            return Err(Refusal::Invalid {});
        }
        let bag = &self.players.get(who.id).ok_or(Refusal::NotInGame {})?.bag;
        if goods.iter().any(|(item, n)| bag.count(*item) < *n) {
            return Err(Refusal::NotEnoughItems {});
        }
        let before = self.deals.stalls.get(&who.id);
        if before.is_some_and(|s| s.with == with && s.goods == *goods) {
            return Ok(()); // nothing changed
        }
        let old = before.map(|s| s.with);
        let number = self.deals.last.checked_add(1).ok_or(Refusal::NoRoom {})?;

        self.deals.last = number;
        for partner in old.into_iter().chain([with]) {
            if let Some(theirs) = self.deals.stalls.get_mut(&partner).filter(|s| s.with == who.id) {
                theirs.agreed = false;
            }
        }
        let asks = old != Some(with) && self.deals.stalls.get(&with).is_none_or(|s| s.with != who.id);
        self.deals.stalls.insert(who.id, Stall { with, goods: goods.clone(), number, agreed: false });
        if asks {
            self.tell(with, Event::Deal { with: who.id, sign: DEAL_ASKED });
        }
        Ok(())
    }

    /// Agrees to the lot with this number. When both have, the goods change bags: all or nothing.
    pub(crate) fn agree(&mut self, who: Who, with: PlayerId, seen: u64) -> Result<(), Refusal> {
        let mine = self.deals.stalls.get(&who.id).filter(|s| s.with == with).ok_or(Refusal::NotPossibleHere {})?;
        let theirs = self.deals.stalls.get(&with).filter(|s| s.with == who.id).ok_or(Refusal::NotPossibleHere {})?;
        if theirs.number != seen || mine.goods.is_empty() && theirs.goods.is_empty() {
            return Err(Refusal::Invalid {});
        }
        self.face(who.id, with)?;
        if !theirs.agreed {
            if let Some(mine) = self.deals.stalls.get_mut(&who.id) {
                mine.agreed = true;
            }
            return Ok(());
        }
        let give: Amounts = mine.goods.iter().map(|(i, n)| (*i, *n)).collect();
        let get: Amounts = theirs.goods.iter().map(|(i, n)| (*i, *n)).collect();
        let swapped = |id: PlayerId, out: &Amounts, into: &Amounts| -> Result<Bag, Refusal> {
            let mut bag = self.players.get(id).ok_or(Refusal::NotInGame {})?.bag.clone();
            bag.take(out)?;
            bag.add(&self.content, &stacks(into).collect::<Vec<_>>())?;
            Ok(bag)
        };
        let (my_bag, their_bag) = (swapped(who.id, &give, &get)?, swapped(with, &get, &give)?);
        let them = self.players.get(with).ok_or(Refusal::NoSuchThing {})?;
        let them = Who { id: with, team: them.team, pos: them.pos };

        self.set_bag(who, my_bag);
        self.set_bag(them, their_bag);
        self.deals.stalls.remove(&who.id);
        self.deals.stalls.remove(&with);
        self.got(who, &stacks(&get).collect::<Vec<_>>());
        self.got(them, &stacks(&give).collect::<Vec<_>>());
        self.tell(who.id, Event::Deal { with, sign: DEAL_STRUCK });
        self.tell(with, Event::Deal { with: who.id, sign: DEAL_STRUCK });
        Ok(())
    }

    /// Takes the own lot back, or turns down theirs. Both lots between the two go.
    pub(crate) fn call_off(&mut self, player: PlayerId, with: PlayerId) -> Result<(), Refusal> {
        let points = |a: PlayerId, b| self.deals.stalls.get(&a).is_some_and(|s| s.with == b);
        if !points(player, with) && !points(with, player) {
            return Err(Refusal::NoSuchThing {});
        }
        self.drop_stalls(player, with);
        self.tell(with, Event::Deal { with: player, sign: DEAL_OFF });
        Ok(())
    }

    fn drop_stalls(&mut self, a: PlayerId, b: PlayerId) {
        for (one, other) in [(a, b), (b, a)] {
            if self.deals.stalls.get(&one).is_some_and(|s| s.with == other) {
                self.deals.stalls.remove(&one);
            }
        }
    }

    /// Ends what can't go on: somebody walked away, left, fell or drew a sword, or the hall is gone.
    pub(crate) fn watch_deals(&mut self) {
        if self.deals.stalls.is_empty() {
            return;
        }
        let broken: Vec<(PlayerId, PlayerId)> = (self.deals.stalls.iter())
            .filter(|(one, s)| self.face(**one, s.with).is_err())
            .map(|(one, s)| (*one, s.with))
            .collect();
        for (one, other) in broken {
            // the second of a pair is gone with the first
            if !self.deals.stalls.get(&one).is_some_and(|s| s.with == other) {
                continue;
            }
            self.drop_stalls(one, other);
            self.tell(one, Event::Deal { with: other, sign: DEAL_OFF });
            self.tell(other, Event::Deal { with: one, sign: DEAL_OFF });
        }
    }

    /// What the trades of a save expect of the rest of it.
    pub(crate) fn deals_fit(&self) -> bool {
        self.deals.stalls.iter().all(|(one, s)| {
            *one != s.with
                && self.players.get(*one).is_some()
                && self.players.get(s.with).is_some()
                && s.number <= self.deals.last
                && s.goods.len() <= MOST_DEALT
                && s.goods.iter().all(|(item, n)| *n > 0 && self.content.item(*item).is_some())
        })
    }
}
