//! Horses, skiffs and hand carts, and riding along on carts: getting on, loading and riding.
//! As in `commands.rs`, everything is checked before anything changes.

use crate::commands::{Who, BUILD_REACH_MM, HAND_REACH_MM};
use crate::{stacks, World};
use ff_animals::way::{free_near_where, Land, Ways};
use ff_animals::{is_hound, Luggage, Mount, Outcome, Reins, BOARD_MM, DECK_MM, SEAT_MM};
use ff_api::{Audience, Box3, EntityId, Event, PlayerId, Refusal, SiteId, Solids, Stack, TeamId};
use ff_base::Pos;
use ff_content::{Amounts, TransportId, TransportKind};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Around a yard, free ground to get off on is found within this.
const OFF_MM: i32 = 30_000;

/// Solids that keep this much more away, to the sides and below: ways are found for walkers
/// 90 cm wide and 1.5 m tall.
struct Roomy<S> {
    solids: S,
    aside: i32,
    below: i32,
}

impl<S: Solids> Solids for Roomy<S> {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        let grown = |b: &Box3, below: i32| Box3 {
            low: Pos::new(
                b.low.x.saturating_sub(self.aside),
                b.low.y.saturating_sub(below),
                b.low.z.saturating_sub(self.aside),
            ),
            high: Pos { x: b.high.x.saturating_add(self.aside), z: b.high.z.saturating_add(self.aside), ..b.high },
        };
        self.solids.solids(&grown(area, 0), &mut |b| each(&grown(b, self.below)));
    }
}

/// A horse that is called from further away looks for its way in legs of this length.
const LEG_MM: i64 = 150_000;
const MOST_LEGS: i64 = 8;

impl World {
    pub(crate) fn place_mount(&mut self, who: Who, kind: TransportId, pos: Pos, turn: u8) -> Result<(), Refusal> {
        let content = Arc::clone(&self.content);
        let cost = &content.transport(kind).ok_or(Refusal::NoSuchThing {})?.build_cost;
        if turn > 3 {
            return Err(Refusal::Invalid {});
        }
        if ff_animals::body(pos, self.scale()).distance(who.pos) > self.arm(who.id, BUILD_REACH_MM) {
            return Err(Refusal::TooFar {});
        }
        let hound = is_hound(&content, kind);
        if hound {
            self.may_set_hound(who)?;
        }
        // A hound out of the bag stands anywhere on an expedition: whoever has one was able to make it.
        let known = hound && self.expedition.is_some();
        if !known && !self.progress.team(who.team).is_some_and(|t| t.may_build_transport(kind)) {
            return Err(Refusal::NotUnlocked {});
        }
        let limits = self.animals.limits(&content, kind);
        if limits.flies() {
            // Never on an expedition, and never from inside another team's site.
            if self.expedition.is_some() {
                return Err(Refusal::NotPossibleHere {});
            }
            if self.owner(self.map.site_at(pos.x, pos.z)).is_some_and(|o| o != who.team) {
                return Err(Refusal::NotYours {});
            }
        }
        let pos = ff_animals::put_down(&content, &limits, kind, pos, &*self.map).ok_or(Refusal::NotPossibleHere {})?;
        self.animals.check_add(
            &content,
            kind,
            who.team,
            pos,
            &*self.map,
            &(&(&self.woods.cleared(&self.map), &self.skins), &self.building),
        )?;
        if !ff_animals::free_way(
            who.pos,
            pos,
            self.scale(),
            &(&(&self.woods.cleared(&self.map), &self.skins), &self.building),
        ) {
            return Err(Refusal::Blocked {}); // not over a wall
        }
        if self.expedition.is_some() {
            // The chests of the map have the first numbers there, see `spoils.rs`.
            let spots = self.map.blocks().spots.len() as u32;
            self.next_entity = self.next_entity.max(spots + 1);
        }
        let (entity, next) = self.new_entity()?;
        let bag = self.bag_with(who, |bag| bag.take(cost))?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.spent, cost);
        self.next_entity = next;
        self.animals.add(&content, entity, kind, who.team, pos, u16::from(turn) << 14);
        if hound {
            self.hound_is_set(who.id, entity);
        }
        self.mark_vehicle(who.id, entity);
        let site = self.map.site_at(pos.x, pos.z);
        self.events.push((Audience::Place { pos }, Event::Placed { entity, site, by: who.id }));
        Ok(())
    }

    /// Everything in it and the full cost must fit into the bag.
    pub(crate) fn remove_mount(&mut self, who: Who, entity: EntityId) -> Result<(), Refusal> {
        let (cost, mut back) = self.mount_back(who, entity)?;
        back.extend(stacks(&cost));
        let bag = self.bag_with(who, |bag| bag.add(&self.content, &back))?;

        self.signs_all_to_bag(who, entity);
        self.set_bag(who, bag);
        self.count(|b| &mut b.refunded, &cost);
        self.give_mount_back(who, entity);
        self.got(who, &back);
        Ok(())
    }

    /// What was paid for it and what is in it, if this player may give it back.
    pub(crate) fn mount_back(&self, who: Who, entity: EntityId) -> Result<(Amounts, Vec<Stack>), Refusal> {
        let mount = self.animals.check_remove(&self.content, entity, who.team)?;
        self.minds(who.id, entity)?;
        if ff_animals::body(mount.pos, self.scale()).distance(who.pos) > self.arm(who.id, self.build_reach(who.id)) {
            return Err(Refusal::TooFar {});
        }
        // One born in a fold was never paid for.
        let paid = self.content.transport(mount.kind).filter(|_| !self.animals.is_bred(entity));
        let cost = paid.map_or(Amounts::new(), |t| t.build_cost.clone());
        Ok((cost, inside(mount).collect()))
    }

    /// Everything about it has been checked, and the goods are somewhere else already.
    pub(crate) fn give_mount_back(&mut self, who: Who, entity: EntityId) {
        let Some(pos) = self.animals.remove(entity).map(|m| m.pos) else { return };
        self.guilds.forget_vehicle(entity);
        self.clock_hounds.remove(&entity);
        let site = self.map.site_at(pos.x, pos.z);
        self.events.push((Audience::Place { pos }, Event::Removed { entity, site, by: who.id }));
    }

    /// Its luggage, for somebody who may open it and stands close enough.
    fn luggage(&self, who: Who, entity: EntityId) -> Result<Luggage, Refusal> {
        self.animals.may_open(entity, who.team)?;
        self.minds(who.id, entity)?;
        let mount = self.animals.get(entity).ok_or(Refusal::NoSuchThing {})?;
        if ff_animals::body(mount.pos, self.scale()).distance(who.pos) > self.arm(who.id, HAND_REACH_MM) {
            return Err(Refusal::TooFar {});
        }
        Ok(mount.luggage.clone())
    }

    pub(crate) fn unload(&mut self, who: Who, entity: EntityId, stack: Stack) -> Result<(), Refusal> {
        let mut luggage = self.luggage(who, entity)?;
        if stack.amount == 0 {
            return Err(Refusal::Invalid {});
        }
        luggage.take(&vec![(stack.item, stack.amount)])?;
        let bag = self.bag_with(who, |bag| bag.add(&self.content, &[stack]))?;

        self.signs_to_bag(who, entity, stack.item, stack.amount);
        self.set_bag(who, bag);
        self.animals.set_luggage(entity, luggage);
        self.got(who, &[stack]);
        Ok(())
    }

    pub(crate) fn load(&mut self, who: Who, entity: EntityId, stack: Stack) -> Result<(), Refusal> {
        let mut luggage = self.luggage(who, entity)?;
        if stack.amount == 0 {
            return Err(Refusal::Invalid {});
        }
        if self.animals.is_young(entity) {
            return Err(Refusal::NotPossibleHere {});
        }
        let items = vec![(stack.item, stack.amount)];
        luggage.put(&self.content, &items)?;
        let bag = self.bag_with(who, |bag| bag.take(&items))?;

        self.signs_from_bag(who, Some(entity), stack.item, stack.amount);
        self.set_bag(who, bag);
        self.animals.set_luggage(entity, luggage);
        Ok(())
    }

    /// A seat on a cart, wagon or barge of the own team. Not where it trades with others: no
    /// caravan carries anybody through their gates.
    fn board(&mut self, who: Who, entity: EntityId) -> Result<(), Refusal> {
        let cart = self.carts.get(entity).ok_or(Refusal::NoSuchThing {})?;
        let route = self.carts.route(cart.route).ok_or(Refusal::NoSuchThing {})?;
        if route.team != who.team {
            return Err(Refusal::NotYours {});
        }
        if route.stops.iter().any(|s| !self.is_yard(s.yard, who.team)) {
            return Err(Refusal::NotPossibleHere {});
        }
        self.cart_near(who, cart, BOARD_MM)?;
        // Not through a wall, nor inside somebody's base.
        let at = self.cart_on_the_way(cart);
        if self.is_foreign(who.team, at) {
            return Err(Refusal::Blocked {});
        }
        self.sees_there(who, at)?;
        self.animals.board(who.id, entity)?;
        self.hours.raids.stop_pulling(who.id);
        Ok(())
    }

    /// Whether this is on a site of another team.
    fn is_foreign(&self, team: TeamId, at: Pos) -> bool {
        self.owner(self.map.site_at(at.x, at.z)).is_some_and(|t| t != team)
    }

    /// Where a seat on this cart is now.
    fn seat(&self, entity: EntityId, seat: usize) -> Option<Pos> {
        let cart = self.carts.get(entity)?;
        let (at, way) = (self.cart_on_the_way(cart), self.carts.heads(cart, self.tick()));
        let long = i64::from(way.x.abs().max(way.z.abs())).max(1);
        let back = |v: i32| (i64::from(v) * i64::from(SEAT_MM) * seat as i64 / long) as i32;
        Some(at.plus(Pos::new(-back(way.x), DECK_MM, -back(way.z))))
    }

    /// Onto free ground beside the cart, or beside the yard that it stands in, but never behind
    /// the walls of others.
    fn get_off(&mut self, player: PlayerId) {
        let Some((pos, team)) = self.players.get(player).map(|p| (p.pos, p.team)) else { return };
        if self.animals.leave(player).is_none() {
            return;
        }
        let solids = Roomy {
            solids: (&(&self.woods.cleared(&self.map), &self.skins), &self.building),
            aside: 0,
            below: self.far(500),
        };
        let land = Land { ground: &*self.map, solids: &solids };
        let good = |(x, z): (i32, i32)| {
            let head = self.map.land().on_ground(x, z).plus(Pos::new(0, self.arm(player, 1600), 0));
            !self.is_foreign(team, head) && !self.building.wall_between(pos, head, EntityId::default())
        };
        let (x, z) = free_near_where(land, (pos.x, pos.z), self.far(OFF_MM), &good).unwrap_or((pos.x, pos.z));
        self.players.carry_to(player, self.map.land().on_ground(x, z));
        self.stand_free(player);
    }

    pub(crate) fn call_horse(&mut self, who: Who) -> Result<(), Refusal> {
        if self.whistle_hound(who) {
            return Ok(());
        }
        if self.animals.carries(who.id) {
            return Err(Refusal::Busy {});
        }
        let mut reach = self.length("horse_call_mm", ff_animals::CALL_MM);
        if self.able(who.id, ff_content::Ability::LongWhistle) {
            reach = reach.max(self.own_length(who.id, "skill_whistle_mm", 0));
        }
        let solids = Roomy {
            solids: (&(&self.woods.cleared(&self.map), &self.skins), &self.building),
            aside: self.far(300),
            below: self.far(1000),
        };
        let land = Land { ground: &*self.map, solids: &solids };
        let to = (who.pos.x, who.pos.z);
        // Where no way around is found it goes straight on, as far as it gets.
        let leg = |from, to| Ways::default().find(land, from, to).unwrap_or_else(|| vec![to]);
        let leg_mm = self.far(LEG_MM);
        let way = |from: Pos| {
            // From far off it comes in legs, each as long as a way can be looked for.
            let (x, z) = (i64::from(to.0) - i64::from(from.x), i64::from(to.1) - i64::from(from.z));
            let legs = (x.abs().max(z.abs()) / leg_mm + 1).min(MOST_LEGS);
            let mut all = vec![];
            let mut at = (from.x, from.z);
            for n in 1..=legs {
                let next = ((i64::from(from.x) + x * n / legs) as i32, (i64::from(from.z) + z * n / legs) as i32);
                all.extend(leg(at, next));
                at = next;
            }
            all
        };
        self.animals.call(&self.content, who.team, who.pos, reach, &way).map(|_| ())
    }

    pub(crate) fn mount(&mut self, who: Who, entity: EntityId) -> Result<(), Refusal> {
        if self.carts.get(entity).is_some() {
            return self.board(who, entity);
        }
        if self.is_tiny(who.id) {
            return Err(Refusal::NotPossibleHere {}); // nobody so small rides a horse or a wagon
        }
        if self.clock_hounds.contains_key(&entity) {
            return Err(Refusal::NotPossibleHere {}); // nobody rides that
        }
        let here = |p: PlayerId| self.players.get(p).is_some_and(|p| p.here);
        let before = self.animals.mount(
            entity,
            (who.id, who.team, who.pos),
            &here,
            &*self.map,
            &(&(&self.woods.cleared(&self.map), &self.skins), &self.building),
        )?;
        if let Some((player, pos)) = before {
            self.players.carry_to(player, pos);
        }
        if let Some(mount) = self.animals.get(entity) {
            self.players.carry_to(who.id, mount.pos);
        }
        self.hours.raids.stop_pulling(who.id); // that takes both hands
        Ok(())
    }

    pub(crate) fn dismount(&mut self, who: Who) -> Result<(), Refusal> {
        if self.animals.aboard().any(|(player, ..)| player == who.id) {
            self.get_off(who.id);
            return Ok(());
        }
        let solids = (&(&self.woods.cleared(&self.map), &self.skins), &self.building);
        if self.animals.aloft(&self.content, who.id, &*self.map, &solids) {
            return Err(Refusal::NotPossibleHere {}); // land first
        }
        let pos = self.animals.dismount(
            who.id,
            &*self.map,
            &(&(&self.woods.cleared(&self.map), &self.skins), &self.building),
        )?;
        self.players.carry_to(who.id, pos);
        Ok(())
    }

    /// One step of all horses, skiffs and hand carts. Gives who is on one, and where; also those
    /// who ride along on a cart.
    pub(crate) fn ride(&mut self) -> BTreeMap<PlayerId, Pos> {
        let pcts: BTreeMap<PlayerId, u32> = self.knacked().into_iter().map(|p| (p, self.knack(p).ride_pct)).collect();
        // Only worked out while something that flies is about.
        let flying = self
            .animals
            .all()
            .any(|(_, m)| self.content.transport(m.kind).is_some_and(|t| t.kind == TransportKind::Airship));
        let owners: BTreeMap<SiteId, TeamId> = if flying {
            (0..self.map.starts()).flat_map(|t| self.sites_of(TeamId(t)).map(move |s| (s, TeamId(t)))).collect()
        } else {
            BTreeMap::new()
        };
        let reins = |player: PlayerId| {
            let i = self.players.get(player).filter(|p| p.here)?.input;
            let pct = pcts.get(&player).copied().unwrap_or(100);
            Some(Reins {
                right: i.right,
                forward: i.forward,
                turn: i.turn,
                sprint: i.sprint,
                climb: i8::from(i.jump) - i8::from(i.crouch),
                pct,
            })
        };
        // Nobody flies over another team's site. Where a site was claimed under an airship, it
        // may only draw away from the middle of it, so that waiting there is no way further in.
        let barred = |team: TeamId, from: Pos, (x, z): (i32, i32)| {
            let site = self.map.site_at(x, z);
            if owners.get(&site).is_none_or(|o| *o == team) {
                return false;
            }
            let Some(middle) = self.map.site(site).map(|s| Pos::new(s.x, 0, s.z)) else { return true };
            let out = |x, z| Pos::new(x, 0, z).distance2(middle);
            site != self.map.site_at(from.x, from.z) || out(x, z) < out(from.x, from.z)
        };
        let outcomes = self.animals.step_fenced(
            &self.content,
            self.step,
            &reins,
            &*self.map,
            &(&(&self.woods.cleared(&self.map), &self.skins), &self.building),
            &barred,
        );
        for outcome in outcomes {
            let (entity, event) = match outcome {
                Outcome::Down { entity, rider } => {
                    if let Some((player, pos)) = rider {
                        self.players.carry_to(player, pos);
                    }
                    (entity, Event::HorseDown { entity, thrown: rider.map(|(player, _)| player) })
                }
                Outcome::Up { entity } => (entity, Event::HorseUp { entity }),
                Outcome::Burnt { item, .. } => {
                    self.count(|b| &mut b.spent, &[(item, 1)]);
                    continue;
                }
            };
            if let Some(mount) = self.animals.get(entity) {
                self.events.push((Audience::Place { pos: mount.pos }, event));
            }
        }
        let mut carried: BTreeMap<_, _> = self.animals.all().filter_map(|(_, m)| Some((m.rider?, m.pos))).collect();
        let aboard: Vec<_> = self.animals.aboard().collect();
        for (player, cart, seat) in aboard {
            // Whoever is gone gets off, and so does everybody when the cart is given back or its
            // road leads onto the land of another team.
            let team = self.players.get(player).filter(|p| p.here).map(|p| p.team);
            match self.seat(cart, seat).filter(|at| team.is_some_and(|t| !self.is_foreign(t, *at))) {
                Some(pos) => _ = carried.insert(player, pos),
                None => self.get_off(player),
            }
        }
        carried
    }
}

fn inside(mount: &Mount) -> impl Iterator<Item = Stack> + '_ {
    mount.luggage.items().map(|(item, amount)| Stack { item, amount })
}
