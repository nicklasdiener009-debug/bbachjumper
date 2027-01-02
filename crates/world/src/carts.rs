//! Horse carts on their rounds: setting up a route, putting carts on it, and what they
//! take from and bring to the factories. As in `commands.rs`, everything is checked
//! before anything changes.

use crate::commands::{Who, BUILD_REACH_MM, HAND_REACH_MM};
use crate::signs::Keeper;
use crate::{stacks, World};
use ff_animals::carts::{
    plan, possible_wait, road_free, yard_kind, Built, Cart, Offer, Phase, Route, Yards, MOST_STOPS,
};
use ff_api::{Audience, Barter, BuildKind, EntityId, Event, Refusal, RouteStop, SiteChange, Stack, TeamId};
use ff_base::{Pos, TICKS_PER_SECOND};
use ff_building::Shape;
use ff_content::{Amounts, Form, ItemId, MachineId, TransportId, TransportKind};
use ff_progress::Bonus;
use std::sync::Arc;

/// How much further than a hand reaches a moving cart can be robbed.
const ROB_SLACK_MM: u64 = 2000;

/// The buildings as one team sees them: its own yards, and those where others offer a trade.
struct Of<'a>(&'a World, TeamId);

impl Built for Of<'_> {
    fn yard(&self, entity: EntityId) -> Result<Pos, Refusal> {
        let built = self.0.building.get(entity).ok_or(Refusal::NoSuchThing {})?;
        if built.team != self.1 && self.0.carts.offer(entity).is_none() {
            return Err(Refusal::NotYours {});
        }
        match built.shape {
            Shape::Block { kind: BuildKind::Machine { id }, pos, .. } if yard_kind(&self.0.content, id).is_some() => {
                Ok(pos)
            }
            _ => Err(Refusal::NotPossibleHere {}),
        }
    }
    fn distance(&self, entity: EntityId, from: Pos) -> u64 {
        self.0.building.distance(&self.0.content, entity, from).unwrap_or(u64::MAX)
    }
    fn way(&self, entity: EntityId) -> TransportKind {
        self.0.yard_way(entity).unwrap_or(TransportKind::Cart)
    }
    fn water(&self, x: i32, z: i32) -> Option<i32> {
        self.0.map.land().water(x, z)
    }
}

impl World {
    fn yard_machine(&self, entity: EntityId) -> Option<MachineId> {
        match self.building.get(entity)?.shape {
            Shape::Block { kind: BuildKind::Machine { id }, .. } => Some(id),
            _ => None,
        }
    }

    /// Which vehicles load at this building.
    fn yard_way(&self, entity: EntityId) -> Option<TransportKind> {
        yard_kind(&self.content, self.yard_machine(entity)?)
    }

    /// Whether this is a cart yard of this team.
    pub(crate) fn is_yard(&self, entity: EntityId, team: TeamId) -> bool {
        self.building.get(entity).is_some_and(|b| b.team == team) && Of(self, team).yard(entity).is_ok()
    }

    /// The nearest stop of this route, if the player can reach its yard.
    fn stop_near(&self, who: Who, stops: &[RouteStop]) -> Result<usize, Refusal> {
        let far = |s: &RouteStop| self.building.distance(&self.content, s.yard, who.pos).unwrap_or(u64::MAX);
        let nearest = stops.iter().take(MOST_STOPS).enumerate().map(|(i, s)| (far(s), i)).min();
        nearest.filter(|(far, _)| *far <= self.arm(who.id, BUILD_REACH_MM)).map(|(_, i)| i).ok_or(Refusal::TooFar {})
    }

    pub(crate) fn set_route(&mut self, who: Who, old: Option<EntityId>, stops: &[RouteStop]) -> Result<(), Refusal> {
        if stops.iter().any(|s| s.only.is_some_and(|i| self.content.item(i).is_none())) {
            return Err(Refusal::NoSuchThing {});
        }
        self.carts.check_route(old, who.team, stops)?;
        stops.iter().take(MOST_STOPS).try_for_each(|s| Of(self, who.team).yard(s.yard).map(|_| ()))?;
        // At another team's yard a cart swaps, so it neither loads nor takes only one item,
        // and what it gets there needs a yard of the own team to go to.
        let foreign = |s: &RouteStop| !self.is_yard(s.yard, who.team);
        if stops.iter().any(|s| foreign(s) && (s.load || s.only.is_some() || s.wait.is_some()))
            || stops.iter().any(foreign) && !stops.iter().any(|s| !s.load && !foreign(s))
        {
            return Err(Refusal::Invalid {});
        }
        let own_stops: Vec<RouteStop> = stops.iter().take(MOST_STOPS).filter(|s| !foreign(s)).cloned().collect();
        self.stop_near(who, &own_stops)?;
        if stops.iter().any(|s| !possible_wait(s.wait)) {
            return Err(Refusal::Invalid {});
        }
        // Other goods at the same yards: the roads stay, and carts on them drive on.
        if let Some((id, before)) =
            old.filter(|id| self.carts.same_way(*id, stops)).and_then(|id| Some((id, self.carts.route(id)?.clone())))
        {
            if stops.iter().all(|s| s.load) || !stops.iter().any(|s| s.load) {
                return Err(Refusal::Invalid {});
            }
            let stops = stops.iter().zip(before.stops).map(|(new, old)| RouteStop { via: old.via, ..new.clone() });
            self.carts.change_route(id, Route { stops: stops.collect(), ..before });
            self.events.push((Audience::Team { team: who.team }, Event::RouteSet { route: id, by: who.id }));
            return Ok(());
        }
        // What others have built is left out: the answer would tell where they are, however
        // far away. A cart finds out when it leaves.
        let own = self.building.of(who.team);
        // A road doesn't go through a felled tree either: it stands again one day.
        let (stops, roads) = plan(stops, &Of(self, who.team), &*self.map, &(&*self.map, &own))?;
        let id = match old {
            Some(id) => id,
            None => {
                let (id, next) = self.new_entity()?;
                self.next_entity = next;
                id
            }
        };
        self.carts.set_route(id, Route { team: who.team, stops, roads });
        self.events.push((Audience::Team { team: who.team }, Event::RouteSet { route: id, by: who.id }));
        Ok(())
    }

    pub(crate) fn remove_route(&mut self, who: Who, id: EntityId) -> Result<(), Refusal> {
        self.carts.check_remove_route(id, who.team)?;
        self.carts.remove_route(id);
        self.events.push((Audience::Team { team: who.team }, Event::RouteGone { route: id, by: who.id }));
        Ok(())
    }

    pub(crate) fn offer_trade(&mut self, who: Who, yard: EntityId, offer: Option<Barter>) -> Result<(), Refusal> {
        if !self.is_yard(yard, who.team) {
            return Err(Refusal::NotPossibleHere {});
        }
        if self.building.distance(&self.content, yard, who.pos).is_none_or(|far| far > self.arm(who.id, BUILD_REACH_MM))
        {
            return Err(Refusal::TooFar {});
        }
        if let Some(Barter { give, want }) = offer {
            let others = self.carts.offers().filter(|(id, o)| *id != yard && o.team == who.team).count();
            if others as u64 >= self.number("trade_offers_each_team", 8) {
                return Err(Refusal::NoRoom {});
            }
            let solid = |s: Stack| {
                !self.is_key_part(s.item)
                    && self.content.item(s.item).is_some_and(|i| i.form == Form::Solid && i.stack > 0)
            };
            if give.amount == 0 || want.amount == 0 || give.item == want.item || !solid(give) || !solid(want) {
                return Err(Refusal::Invalid {});
            }
        }
        self.carts.set_offer(yard, offer.map(|barter| Offer { team: who.team, barter }));
        Ok(())
    }

    /// The offers of all teams and where their yards stand.
    pub fn trade_offers(&self) -> impl Iterator<Item = (EntityId, Offer, Pos)> + '_ {
        self.carts.offers().filter_map(|(yard, o)| {
            let Some(Shape::Block { pos, .. }) = self.building.get(yard).map(|b| &b.shape) else { return None };
            Some((yard, *o, *pos))
        })
    }

    /// A raider takes what fits into the sack from a cart of the raided team, and holds it up.
    pub(crate) fn rob_cart(&mut self, who: Who, id: EntityId) -> Result<(), Refusal> {
        let cart = self.carts.get(id).ok_or(Refusal::NoSuchThing {})?;
        // On the road only: at a yard it is part of the base, with the base's rules.
        if matches!(cart.phase, Phase::Stop { .. }) {
            return Err(Refusal::NotPossibleHere {});
        }
        let owner = self.carts.route(cart.route).ok_or(Refusal::NoSuchThing {})?.team;
        if !self.hours.raids.visitors().any(|(p, _, team)| p == who.id && team == owner) {
            return Err(Refusal::NotPossibleHere {});
        }
        // A little further than by hand: the cart is moving.
        self.cart_near(who, cart, HAND_REACH_MM + ROB_SLACK_MM)?;
        self.sees_there(who, self.cart_on_the_way(cart))?;
        let load: Vec<(ItemId, u32)> = cart.luggage.items().collect();
        let fresh = !matches!(cart.phase, Phase::Held { .. });
        let (taken, value) = self.fits_in_sack(who, &load);
        if taken.is_empty() && load.iter().any(|(item, _)| !self.is_key_part(*item)) {
            return Err(Refusal::NoRoom {});
        }
        let now = self.tick();
        let hours = &mut self.hours;
        hours.raids.fill_sack(&hours.rules, now, who.id, owner, value, false)?;
        // Before the cart is emptied, for so many it had.
        taken.iter().for_each(|&(item, amount)| self.signs_to_sack(who, id, item, amount));
        self.carts.unload(id, &taken)?;
        let held = self.number("caravan_held_seconds", 30) * TICKS_PER_SECOND;
        self.carts.hold(id, now, now + held);
        let room = self.hours.raids.room_in_sack(&self.hours.rules, who.id);
        for &(item, amount) in &taken {
            let sum = self.hours.raiders.sacks.entry(who.id).or_default().entry(item).or_default();
            *sum = sum.saturating_add(amount.into());
            self.tell(who.id, Event::InSack { item, amount, room });
        }
        if fresh || !taken.is_empty() {
            let pos = self.carts.get(id).map_or(who.pos, |c| self.carts.place(c, now, &*self.map));
            self.tell_team(owner, Event::CartRobbed { cart: id, pos });
        }
        Ok(())
    }

    pub(crate) fn is_key_part(&self, item: ItemId) -> bool {
        self.content.machines.iter().flat_map(|m| &m.tiers).any(|t| t.key_part == Some(item))
    }

    /// Whether a cart of this team that is on the road, or held up there, is this near.
    pub(crate) fn caravan_near(&self, team: TeamId, pos: Pos, reach: u64) -> bool {
        let (now, ground) = (self.tick(), &*self.map);
        self.carts.all().any(|(_, c)| {
            matches!(c.phase, Phase::Road { .. } | Phase::Held { .. })
                && self.carts.route(c.route).is_some_and(|r| r.team == team)
                && self.carts.place(c, now, ground).within(pos, reach)
        })
    }

    pub(crate) fn assign_cart(&mut self, who: Who, route: EntityId, kind: TransportId) -> Result<(), Refusal> {
        let content = Arc::clone(&self.content);
        let there = self.carts.check_add(&content, route, kind, who.team)?;
        let own_stops: Vec<RouteStop> =
            there.stops.iter().filter(|s| self.is_yard(s.yard, who.team)).cloned().collect();
        // A new cart begins at a yard of the own team.
        let near = self.stop_near(who, &own_stops)?;
        let stop = there.stops.iter().position(|s| *s == own_stops[near]).unwrap_or(0);
        // A barge needs docks, a rail cart rail yards.
        let way = content.transport(kind).map(|t| t.kind);
        if there.stops.first().and_then(|s| self.yard_way(s.yard)) != way {
            return Err(Refusal::NotPossibleHere {});
        }
        if !self.progress.team(who.team).is_some_and(|t| t.may_build_transport(kind)) {
            return Err(Refusal::NotUnlocked {});
        }
        let none = Amounts::new();
        let cost = content.transport(kind).map_or(&none, |t| &t.build_cost);
        let (id, next) = self.new_entity()?;
        let bag = self.bag_with(who, |bag| bag.take(cost))?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.spent, cost);
        self.next_entity = next;
        self.carts.add(&content, id, route, kind, stop as u8, self.tick());
        self.mark_vehicle(who.id, id);
        Ok(())
    }

    /// Whether the yard where it is has the force to load and unload. Of another team's yard
    /// nothing is told.
    pub fn yard_works(&self, cart: &Cart) -> bool {
        let stop = self.carts.route(cart.route).and_then(|r| r.stops.get(usize::from(cart.stop)));
        let team = self.carts.route(cart.route).map(|r| r.team);
        let own = |yard| self.building.get(yard).is_some_and(|b| Some(b.team) == team);
        stop.is_none_or(|s| !own(s.yard) || self.factory.powered(s.yard))
    }

    /// A cart at a stop stands in the middle of its yard, so there the yard counts.
    pub(crate) fn cart_near(&self, who: Who, cart: &Cart, reach: u64) -> Result<(), Refusal> {
        let route = self.carts.route(cart.route).filter(|_| matches!(cart.phase, Phase::Stop { .. }));
        let far = match route.and_then(|r| r.stops.get(usize::from(cart.stop))) {
            Some(stop) => Of(self, who.team).distance(stop.yard, who.pos),
            None => self.cart_on_the_way(cart).distance(who.pos),
        };
        (far <= self.arm(who.id, reach)).then_some(()).ok_or(Refusal::TooFar {})
    }

    pub(crate) fn cart_on_the_way(&self, cart: &Cart) -> Pos {
        let mut at = self.carts.place(cart, self.tick(), &*self.map);
        // A barge floats on the water, not on its bed.
        if self.content.transport(cart.kind).is_some_and(|t| t.kind == TransportKind::Boat) {
            at.y = self.map.land().water(at.x, at.z).map_or(at.y, |w| at.y.max(w));
        }
        at
    }

    /// Everything on it and the full cost must fit into the bag.
    pub(crate) fn remove_cart(&mut self, who: Who, id: EntityId) -> Result<(), Refusal> {
        let content = Arc::clone(&self.content);
        let cart = self.carts.check_remove(id, who.team)?;
        self.cart_near(who, cart, BUILD_REACH_MM)?;
        let none = Amounts::new();
        let cost = content.transport(cart.kind).map_or(&none, |t| &t.build_cost);
        let load = cart.luggage.items().map(|(item, amount)| Stack { item, amount });
        let back: Vec<Stack> = load.chain(stacks(cost)).collect();
        let bag = self.bag_with(who, |bag| bag.add(&content, &back))?;

        self.signs_all_to_bag(who, id);
        self.set_bag(who, bag);
        self.count(|b| &mut b.refunded, cost);
        // Nobody carries what is in the tank: it runs out.
        let liquid = self.carts.remove(id).and_then(|c| c.liquid);
        self.count(|b| &mut b.used, &liquid.into_iter().collect::<Amounts>());
        self.guilds.forget_vehicle(id);
        self.got(who, &back);
        Ok(())
    }

    /// Takes something off a cart by hand. So a load that no yard takes is never stuck.
    pub(crate) fn unload_cart(&mut self, who: Who, id: EntityId, stack: Stack) -> Result<(), Refusal> {
        if stack.amount == 0 {
            return Err(Refusal::Invalid {});
        }
        let cart = self.carts.check_remove(id, who.team)?;
        self.cart_near(who, cart, HAND_REACH_MM)?;
        let items = vec![(stack.item, stack.amount)];
        cart.luggage.clone().take(&items)?;
        let bag = self.bag_with(who, |bag| bag.add(&self.content, &[stack]))?;

        self.signs_to_bag(who, id, stack.item, stack.amount);
        self.carts.unload(id, &items)?;
        self.set_bag(who, bag);
        self.got(who, &[stack]);
        Ok(())
    }

    /// Before each tick of the factories: what carts bring and take is a change like any
    /// other, so copies of a site stay equal to it.
    pub(crate) fn drive(&mut self) {
        let (content, now) = (Arc::clone(&self.content), self.tick());
        let mut carts = self.carts.take_out();
        carts.step(&content, now, self);
        self.carts = carts;
    }
}

impl Yards for World {
    fn look(&self, yard: EntityId, team: TeamId) -> Option<(u16, Vec<Stack>)> {
        // A station that needs force stands still without it, and so does what waits there.
        if !self.is_yard(yard, team) || !self.factory.powered(yard) {
            return None;
        }
        let slots = self.content.machine(self.yard_machine(yard)?)?.slots;
        // What is in its tank takes no place.
        let mut inside = self.factory.view(&self.content, yard)?.inside;
        inside.retain(|s| self.content.item(s.item).is_some_and(|i| i.form == Form::Solid));
        Some((slots, inside))
    }
    fn take(&mut self, yard: EntityId, s: Stack) -> bool {
        self.trade(SiteChange::Take { entity: yard, item: s.item, amount: s.amount }, yard)
    }
    fn put(&mut self, yard: EntityId, s: Stack) -> bool {
        self.trade(SiteChange::Put { entity: yard, item: s.item, amount: s.amount }, yard)
    }
    fn limit(&self, yard: EntityId, item: ItemId) -> Option<u32> {
        self.factory.limit(yard, item)
    }
    fn passed(&mut self, from: EntityId, to: EntityId, s: Stack, had: u32) {
        let [from, to] = [from, to].map(|entity| Keeper::Thing { entity });
        self.signs_go(from, Some(to), (s.item, s.amount.into(), had.into()), None);
    }
    fn tank(&self, yard: EntityId, team: TeamId) -> Option<(Option<(ItemId, u32)>, u32)> {
        if !self.is_yard(yard, team) || !self.factory.powered(yard) {
            return None;
        }
        self.factory.yard_tank(yard)
    }
    fn pour(&mut self, yard: EntityId, s: Stack, out: bool) -> bool {
        self.trade(SiteChange::Pour { entity: yard, item: s.item, litres: s.amount, out }, yard)
    }
    fn one_at_a_time(&self, yard: EntityId) -> bool {
        self.yard_way(yard) == Some(TransportKind::Rail)
    }
    fn pace(&self, ends: [EntityId; 2], team: TeamId) -> u32 {
        let place = |yard| match self.building.get(yard)?.shape {
            Shape::Block { pos, .. } => Some(pos),
            _ => None,
        };
        let help = |pos| self.clock_help(team, Bonus::RoadHour, pos).into();
        100 + ends.into_iter().filter_map(place).map(help).max().unwrap_or(0)
    }
    fn road_free(&self, road: &[Pos], ends: [EntityId; 2]) -> bool {
        // The team doesn't matter for distances.
        road_free(
            road,
            ends,
            &Of(self, TeamId(0)),
            &*self.map,
            &(&(&self.woods.cleared(&self.map), &self.skins), &self.building),
        )
    }
}

impl World {
    fn trade(&mut self, change: SiteChange, yard: EntityId) -> bool {
        let Some(site) = self.building.get(yard).map(|b| b.site) else { return false };
        let possible = self.factory.check(&self.content, site, &change).is_ok();
        if possible {
            self.change(site, change);
        }
        possible
    }
}
