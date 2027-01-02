//! Stolen goods keep the sign of the team they were taken from. Goods are plain counts, so nothing is written on what
//! a factory makes: a sign begins to count when a raider gets home with something, and only for that. From then on this
//! table knows how many pieces of a kind with which sign lie in a bag, chest, cart or parcel, and they move along with
//! every hand and every cart. What belts carry off, a machine works up or somebody spends is gone from here.
//!
//! Where signed and other goods lie together, the others are counted as going first. So the table never says that
//! there are more than were stolen, and nobody gets rid of a sign by mixing.
//!
//! It is something to see and to talk about. Nobody gets a right, a target or a bonus out of it.

use crate::commands::Who;
use crate::World;
use ff_api::{EntityId, Event, PlayerId, SignedOn, TeamId};
use ff_base::{wire_enum, wire_struct};
use ff_building::Shape;
use ff_content::ItemId;
use std::collections::BTreeMap;

/// So many bags, chests and carts with signs are kept count of. More are only there when somebody tries for it.
const MOST_KEEPERS: usize = 1024;
/// So many sales are written on the board of the Market Halls, the newest first.
pub const MOST_SOLD: usize = 8;
/// So many signs one player is told of at once, the nearest ones.
pub const MOST_SIGNS: usize = 64;

wire_enum! {
    /// Where goods with a sign are.
    #[derive(Copy, PartialOrd, Ord)]
    pub enum Keeper {
        1 Bag { player: PlayerId },
        /// A chest, machine, cellar, horse, cart, parcel, or the apprentice of this stand.
        2 Thing { entity: EntityId },
        /// The three places of loot that is in no bag yet, see `Raiders`.
        3 Sack { player: PlayerId },
        4 Brought { player: PlayerId },
        5 Returned { team: TeamId },
    }
}

wire_struct! {
    /// Goods with another team's sign that were sold at a Market Hall.
    pub struct Sold { pub item: ItemId, pub amount: u64, pub maker: TeamId, pub by: PlayerId, pub tick: u64 }
}

type Lots = BTreeMap<(ItemId, TeamId), u64>;

wire_struct! {
    #[derive(Default)]
    pub struct Signs {
        /// Never 0 of something, and never an empty list.
        pub lots: BTreeMap<Keeper, Lots>,
        /// The newest first.
        pub sold: Vec<Sold>,
    }
}

impl Signs {
    pub(crate) fn is_empty(&self) -> bool {
        self.lots.is_empty() && self.sold.is_empty()
    }

    fn add(&mut self, keeper: Keeper, item: ItemId, maker: TeamId, amount: u64) {
        if amount == 0 || self.lots.len() >= MOST_KEEPERS && !self.lots.contains_key(&keeper) {
            return;
        }
        let sum = self.lots.entry(keeper).or_default().entry((item, maker)).or_default();
        *sum = sum.saturating_add(amount);
    }

    /// The signs on this kind of goods there.
    fn on(&self, keeper: Keeper, item: ItemId) -> Vec<(TeamId, u64)> {
        let lots =
            self.lots.get(&keeper).into_iter().flat_map(|l| l.range((item, TeamId(0))..=(item, TeamId(u16::MAX))));
        lots.map(|((_, maker), n)| (*maker, *n)).collect()
    }

    fn less(&mut self, keeper: Keeper, item: ItemId, maker: TeamId, amount: u64) {
        let Some(lots) = self.lots.get_mut(&keeper) else { return };
        if let Some(n) = lots.get_mut(&(item, maker)) {
            *n = n.saturating_sub(amount);
        }
        lots.retain(|_, n| *n > 0);
        if lots.is_empty() {
            self.lots.remove(&keeper);
        }
    }
}

/// Goods with a sign that somebody sees.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct SignSeen {
    pub on: SignedOn,
    pub item: ItemId,
    pub maker: TeamId,
    pub amount: u32,
}

impl World {
    /// Where goods with signs of others are, and the last ones that were sold.
    pub fn signs(&self) -> &Signs {
        &self.signs
    }

    /// `amount` of the `had` pieces that were at `from` go to `to`, or are gone. Tells the signs on them. Whoever finds
    /// their `own` sign takes those first; else the goods without one go first.
    pub(crate) fn signs_go(
        &mut self,
        from: Keeper,
        to: Option<Keeper>,
        (item, amount, had): (ItemId, u64, u64),
        own: Option<TeamId>,
    ) -> Vec<(TeamId, u64)> {
        // Nearly always there are none.
        if !self.signs.lots.contains_key(&from) {
            return vec![];
        }
        let mut there = self.signs.on(from, item);
        there.sort_by_key(|(maker, _)| Some(*maker) != own);
        let mut plain = had.saturating_sub(there.iter().map(|(_, n)| n).sum());
        let (mut left, mut gone) = (amount, vec![]);
        for (maker, n) in there {
            if Some(maker) != own {
                left -= plain.min(left);
                plain = 0;
            }
            let n = n.min(left);
            left -= n;
            if n > 0 {
                self.signs.less(from, item, maker, n);
                to.into_iter().for_each(|to| self.signs.add(to, item, maker, n));
                gone.push((maker, n));
            }
        }
        gone
    }

    fn in_bag(&self, player: PlayerId, item: ItemId) -> u64 {
        self.players.get(player).map_or(0, |p| p.bag.count(item).into())
    }

    /// Out of the bag into a thing, or with `None` for good. Call it before the bag changes.
    pub(crate) fn signs_from_bag(
        &mut self,
        who: Who,
        to: Option<EntityId>,
        item: ItemId,
        amount: u32,
    ) -> Vec<(TeamId, u64)> {
        // On a belt they would only seem to stay where they were put.
        let line = |e: &EntityId| self.building.get(*e).is_some_and(|b| matches!(b.shape, Shape::Line { .. }));
        let to = to.filter(|e| !line(e)).map(|entity| Keeper::Thing { entity });
        let had = self.in_bag(who.id, item);
        self.signs_go(Keeper::Bag { player: who.id }, to, (item, amount.into(), had), None)
    }

    /// Out of a thing into the bag. Call it before the thing changes.
    pub(crate) fn signs_to_bag(&mut self, who: Who, from: EntityId, item: ItemId, amount: u32) {
        let from = Keeper::Thing { entity: from };
        let had = self.kept(from, item);
        self.signs_go(from, Some(Keeper::Bag { player: who.id }), (item, amount.into(), had), None);
    }

    /// Everything in this thing goes into the bag: it is taken down.
    pub(crate) fn signs_all_to_bag(&mut self, who: Who, from: EntityId) {
        let lots = self.signs.lots.remove(&Keeper::Thing { entity: from }).unwrap_or_default();
        for ((item, maker), n) in lots {
            self.signs.add(Keeper::Bag { player: who.id }, item, maker, n);
        }
    }

    /// A raider's hand is in this store. They hear when it is their own that they hold. Call it before the store changes.
    pub(crate) fn signs_to_sack(&mut self, who: Who, from: EntityId, item: ItemId, amount: u32) {
        let from = Keeper::Thing { entity: from };
        let (had, sack) = (self.kept(from, item), Keeper::Sack { player: who.id });
        let taken = self.signs_go(from, Some(sack), (item, amount.into(), had), Some(who.team));
        self.tell_own_back(who.id, who.team, item, &taken);
    }

    fn tell_own_back(&mut self, player: PlayerId, team: TeamId, item: ItemId, taken: &[(TeamId, u64)]) {
        if let Some((_, n)) = taken.iter().find(|(maker, _)| *maker == team) {
            let amount = u32::try_from(*n).unwrap_or(u32::MAX);
            self.tell(player, Event::SignBack { item, amount });
        }
    }

    /// The sack of a fallen raider goes back to those it came from.
    pub(crate) fn signs_return(&mut self, player: PlayerId, team: TeamId) {
        let lots = self.signs.lots.remove(&Keeper::Sack { player }).unwrap_or_default();
        for ((item, maker), n) in lots {
            self.signs.add(Keeper::Returned { team }, item, maker, n);
        }
    }

    /// A raider is home with this. What bore no sign yet has that of the raided team from now on. A visitor from
    /// another world carries the goods out of this one, where the teams have other numbers, so there nothing is kept.
    pub(crate) fn signs_home(
        &mut self,
        player: PlayerId,
        raided: TeamId,
        sack: &BTreeMap<ItemId, u64>,
        part: Option<(EntityId, ItemId)>,
    ) {
        let from = Keeper::Sack { player };
        let Some(team) = self.players.get(player).map(|p| p.team).filter(|_| !self.is_guest(player)) else {
            self.signs.lots.remove(&from);
            return;
        };
        let to = Keeper::Brought { player };
        for (&item, &n) in sack {
            let signed: u64 = self.signs_go(from, Some(to), (item, n, n), None).iter().map(|(_, n)| n).sum();
            self.signs.add(to, item, raided, n.saturating_sub(signed));
        }
        if let Some((machine, item)) = part {
            let taken = self.signs_go(Keeper::Thing { entity: machine }, Some(to), (item, 1, 1), Some(team));
            if taken.is_empty() {
                self.signs.add(to, item, raided, 1);
            }
            self.tell_own_back(player, team, item, &taken);
        }
    }

    /// A key part goes into a machine. One that was pulled out before took its sign along.
    pub(crate) fn sign_of_part(&mut self, who: Who, machine: EntityId, item: ItemId) {
        self.signs.lots.remove(&Keeper::Thing { entity: machine });
        self.signs_from_bag(who, Some(machine), item, 1);
    }

    /// Goods from the bag were sold. Those whose sign is on them hear of it, and it stands on the board of every hall.
    /// Call it before the bag changes.
    pub(crate) fn signs_sold(&mut self, who: Who, item: ItemId, amount: u32) {
        let tick = self.tick();
        for (maker, n) in self.signs_from_bag(who, None, item, amount) {
            let sold = &mut self.signs.sold;
            // One who sells a chestful by halves is one line.
            match sold.iter().position(|s| (s.item, s.maker, s.by) == (item, maker, who.id)) {
                Some(old) => {
                    let line = sold.remove(old);
                    sold.insert(0, Sold { amount: line.amount.saturating_add(n), tick, ..line });
                }
                None => sold.insert(0, Sold { item, amount: n, maker, by: who.id, tick }),
            }
            sold.truncate(MOST_SOLD);
            let amount = u32::try_from(n).unwrap_or(u32::MAX);
            self.tell_team(maker, Event::SignSold { item, amount, by: who.id });
        }
    }

    /// So many pieces of this kind are there now.
    pub(crate) fn kept(&self, keeper: Keeper, item: ItemId) -> u64 {
        let raiders = &self.hours.raiders;
        let loot = |goods: Option<&BTreeMap<ItemId, u64>>| goods.and_then(|g| g.get(&item)).copied().unwrap_or(0);
        let entity = match keeper {
            Keeper::Bag { player } => return self.in_bag(player, item),
            Keeper::Sack { player } => return loot(raiders.sacks.get(&player)),
            Keeper::Brought { player } => return loot(raiders.brought.get(&player)),
            Keeper::Returned { team } => return loot(raiders.returned.get(&team)),
            Keeper::Thing { entity } => entity,
        };
        if let Some(goods) = self.cellar(entity) {
            return goods.get(&item).copied().unwrap_or(0).into();
        }
        if let Some(mount) = self.animals.get(entity) {
            return mount.luggage.count(item).into();
        }
        if let Some(cart) = self.carts.get(entity) {
            return cart.luggage.count(item).into();
        }
        if let Some(parcel) = self.parcels.get(&entity) {
            return parcel.items.get(&item).copied().unwrap_or(0).into();
        }
        if let Some(a) = self.apprentices.get(&entity) {
            return a.apron.get(&item).copied().unwrap_or(0).into();
        }
        // Pulled out by a raider it is on its way, and its sign waits here for where that ends.
        let part = u64::from(self.factory.key_part(&self.content, entity) == Some(item));
        let inside = self.factory.takeable(&self.content, entity);
        part + inside.iter().filter(|s| s.item == item).map(|s| u64::from(s.amount)).sum::<u64>()
    }

    fn keeper_team(&self, keeper: Keeper) -> Option<TeamId> {
        match keeper {
            Keeper::Bag { player } | Keeper::Sack { player } | Keeper::Brought { player } => {
                self.players.get(player).map(|p| p.team)
            }
            Keeper::Returned { team } => Some(team),
            Keeper::Thing { entity } => {
                let built = self.building.get(entity).map(|b| b.team);
                let mount = || self.animals.get(entity).map(|m| m.team);
                let cart = || self.carts.route(self.carts.get(entity)?.route).map(|r| r.team);
                built.or_else(mount).or_else(cart).or_else(|| self.parcels.get(&entity).map(|p| p.team))
            }
        }
    }

    /// Once a tick: no more signs than there are goods, and none on what is with its makers again. This also catches
    /// all that belts, machines and hands have used up.
    pub(crate) fn tick_signs(&mut self) {
        for keeper in self.signs.lots.keys().copied().collect::<Vec<_>>() {
            let team = self.keeper_team(keeper);
            // Out of the sack of their own maker they would come home as those of the raided team.
            let own = team.filter(|_| !matches!(keeper, Keeper::Sack { .. }));
            let mut lots = self.signs.lots.get(&keeper).cloned().unwrap_or_default();
            lots.retain(|(_, maker), _| Some(*maker) != own);
            let mut room: Option<(ItemId, u64)> = None;
            for ((item, _), n) in &mut lots {
                let left = match room {
                    Some((of, left)) if of == *item => left,
                    _ if team.is_none() => 0,
                    _ => self.kept(keeper, *item),
                };
                *n = left.min(*n);
                room = Some((*item, left - *n));
            }
            lots.retain(|_, n| *n > 0);
            if lots.is_empty() {
                self.signs.lots.remove(&keeper);
            } else {
                self.signs.lots.insert(keeper, lots);
            }
        }
    }

    /// The signs of other teams that this player sees: on what they carry and own close by, and on the goods, bags and
    /// gear of others that no wall hides. Not told: what lies in a cellar, and which sign a key part in a machine has,
    /// for that would tell a real one from a false one.
    pub fn signs_in_sight(&self, player: PlayerId) -> Vec<SignSeen> {
        let Some(me) = self.players.get(player).filter(|_| self.expedition.is_none() && !self.is_guest(player)) else {
            return vec![];
        };
        // Also through the eyes of a clockwork spider, which are low: sight starts `EYES_MM` above `pos`.
        let low = |p: ff_base::Pos| {
            let down = crate::spiders::MIDDLE_UP_MM - crate::raiders::EYES_MM;
            p.plus(ff_base::Pos::new(0, down, 0))
        };
        let who = Who { id: player, team: me.team, pos: self.eyes_of(player).map_or(me.pos, low) };
        let reach = self.number("sign_seen_mm", 8000);
        let mut seen: Vec<(u64, SignSeen)> = vec![];
        for (&keeper, lots) in &self.signs.lots {
            let Some((on, far, part)) = self.sign_near(who, keeper, reach) else { continue };
            let lots = lots.iter().filter(|((item, _), _)| Some(*item) != part);
            seen.extend(lots.map(|(&(item, maker), &n)| {
                (far, SignSeen { on, item, maker, amount: u32::try_from(n).unwrap_or(u32::MAX) })
            }));
        }
        for (id, p) in self.bodies() {
            let far = p.pos.distance(who.pos);
            if p.team == me.team || far > reach || self.is_guest(id) || self.sees_there(who, p.pos).is_err() {
                continue;
            }
            // Raiders from other worlds bring makers whose numbers mean nobody here.
            let worn = self.worn_pieces(id).into_iter().filter(|w| self.progress.team(w.maker).is_some());
            let on = SignedOn::Worn { player: id };
            seen.extend(worn.map(|w| (far, SignSeen { on, item: w.item, maker: w.maker, amount: 1 })));
        }
        seen.sort_unstable();
        seen.truncate(MOST_SIGNS);
        // In an order that walking doesn't change, or every step would be news.
        let mut seen: Vec<SignSeen> = seen.into_iter().map(|(_, s)| s).collect();
        seen.sort_unstable();
        seen
    }

    /// How far off this is, if they may look into it and see it. With the key part of a machine of others.
    fn sign_near(&self, who: Who, keeper: Keeper, reach: u64) -> Option<(SignedOn, u64, Option<ItemId>)> {
        let mine = self.keeper_team(keeper) == Some(who.team);
        let near = |far: u64| Some(far).filter(|far| *far <= reach);
        match keeper {
            Keeper::Bag { player } if player == who.id => Some((SignedOn::Bag { player }, 0, None)),
            Keeper::Bag { player } => {
                let (_, body) = self.bodies().find(|(id, _)| *id == player)?;
                let far = near(body.pos.distance(who.pos))?;
                (mine || self.sees_there(who, body.pos).is_ok()).then_some((SignedOn::Bag { player }, far, None))
            }
            Keeper::Thing { entity } => {
                let on = SignedOn::Thing { entity };
                if self.building.get(entity).is_some() {
                    let far = near(self.building.distance(&self.content, entity, who.pos)?)?;
                    if mine {
                        return Some((on, far, None));
                    }
                    let part = self.factory.key_part(&self.content, entity);
                    let open = self.cellar(entity).is_none() && self.nothing_between(who, entity).is_ok();
                    return open.then_some((on, far, part));
                }
                let cart = || self.carts.get(entity).map(|c| self.cart_on_the_way(c));
                let parcel = || self.parcels.get(&entity).filter(|_| mine).map(|p| p.pos);
                let pos = self.animals.get(entity).map(|m| m.pos).or_else(cart).or_else(parcel)?;
                let far = near(pos.distance(who.pos))?;
                (mine || self.sees_there(who, pos).is_ok()).then_some((on, far, None))
            }
            // In a sack, or not handed out yet: the news have told it.
            _ => None,
        }
    }

    /// After loading. A thing may be gone since the last tick, and a save may say anything.
    pub(crate) fn forget_unknown_signs(&mut self) {
        let mut signs = std::mem::take(&mut self.signs);
        let known = |item: &ItemId, maker: &TeamId, n: u64| {
            n > 0 && self.content.item(*item).is_some() && self.progress.team(*maker).is_some()
        };
        signs.lots.values_mut().for_each(|lots| lots.retain(|(item, maker), n| known(item, maker, *n)));
        signs.lots.retain(|keeper, lots| !lots.is_empty() && self.keeper_team(*keeper).is_some());
        signs.sold.retain(|s| known(&s.item, &s.maker, s.amount) && self.players.get(s.by).is_some());
        signs.sold.truncate(MOST_SOLD);
        self.signs = signs;
    }

    /// The people of a team, for whoever sees its sign.
    pub fn people_of(&self, team: TeamId) -> Vec<String> {
        let all = self.players.all().filter(|(_, p)| p.team == team);
        all.map(|(_, p)| p.name.clone()).take(crate::MOST_REPORT_NAMES).collect()
    }
}
