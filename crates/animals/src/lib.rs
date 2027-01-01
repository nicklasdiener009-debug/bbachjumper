//! What players ride, row and push: horses, skiffs and hand carts. And the game in the wild (`wild`).
//!
//! The world decides who may do what and moves the goods between bags and luggage. Here is
//! where each animal and cart is, who holds it, what it carries and how it is doing. The
//! numbers are in the content (`horse_...` and `hand_cart_...` in its balance).

mod blood;
pub mod carts;
mod gait;
mod luggage;
mod rules;
pub mod way;
pub mod wild;

pub use blood::{Blood, Breeding, Traits};
pub use carts::Carts;
pub use gait::{body, free_way, ride, Gait, Limits, Reins};
pub use luggage::Luggage;
pub use rules::{Rules, POINT};
pub use wild::{Wild, WildRules};

use ff_api::{Box3, EntityId, Ground, PlayerId, Refusal, Solids, TeamId};
use ff_base::{wire_struct, Bad, Pos, Reader, Wire};
use ff_content::{Content, ItemId, TransportId, TransportKind};
use std::collections::BTreeMap;

/// How near a player has to be to the middle of what they want to ride or push.
pub const HOLD_REACH_MM: u64 = 3000;
/// How much higher or lower it may stand, so that nobody climbs a wall by way of a cart.
pub const HOLD_HEIGHT_MM: u32 = 1000;
/// Who swims below something afloat gets hold of it from this far down.
const SWIM_MM: u32 = 12_000;
/// This many players fit on one cart, wagon or barge.
pub const SEATS: usize = 4;
/// From this far they get on, sit this high above the road and so far behind each other.
pub const BOARD_MM: u64 = 4000;
pub const DECK_MM: i32 = 1000;
pub const SEAT_MM: i32 = 900;
/// The land with the places that are closed to one team's airship.
struct Fenced<'a> {
    ground: &'a dyn Ground,
    team: TeamId,
    from: Pos,
    barred: &'a dyn Fn(TeamId, Pos, (i32, i32)) -> bool,
}

impl Ground for Fenced<'_> {
    fn scale(&self) -> i32 {
        self.ground.scale()
    }
    fn height(&self, x: i32, z: i32) -> i32 {
        self.ground.height(x, z)
    }
    fn inside(&self, x: i32, z: i32) -> bool {
        self.ground.inside(x, z) && !(self.barred)(self.team, self.from, (x, z))
    }
    fn water(&self, x: i32, z: i32) -> Option<i32> {
        self.ground.water(x, z)
    }
}

/// So far a horse hears a call where the contents don't say.
pub const CALL_MM: u64 = 200_000;
/// How long a horse tries to come, in steps.
const CALL_STEPS: u32 = 90 * ff_base::STEPS_PER_SECOND as u32;
/// It stops this far from who called, passes corners this near, and hurries when they are far.
const COMES_MM: u64 = 3000;
const CORNER_MM: u64 = 1500;
const HURRY_MM: u64 = 25_000;
/// How far beside it a player gets off.
const BESIDE_MM: i32 = 1100;
/// A resting body looks this often, in steps, whether the ground is still there.
const LOOK_EVERY: u64 = 30;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Mount {
    pub kind: TransportId,
    pub team: TeamId,
    /// The middle between its feet.
    pub pos: Pos,
    pub gait: Gait,
    /// In the saddle, or at the handles. Stays when the connection is gone.
    pub rider: Option<PlayerId>,
    pub luggage: Luggage,
    /// In parts of a point (`POINT`). A hand cart has none and can't be hurt.
    pub health: u32,
    /// Steps until it gets up again. 0 while it stands.
    pub down: u32,
}

/// Something that the world has to act on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// It lies down. Its rider, if it had one, now stands at `pos`.
    Down {
        entity: EntityId,
        rider: Option<(PlayerId, Pos)>,
    },
    Up {
        entity: EntityId,
    },
    /// A wagon's fire took one piece out of its bunker.
    Burnt {
        entity: EntityId,
        item: ItemId,
    },
}

wire_struct! {
    /// The way of a horse that was called.
    pub struct Call {
        /// The corners that are still ahead, east and north.
        pub way: Vec<(i32, i32)>,
        /// Steps until it gives up.
        pub left: u32,
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Animals {
    rules: Rules,
    all: BTreeMap<EntityId, Mount>,
    /// Who got off a moment ago, and the steps until they can get on again. Without it a
    /// row of carts would be faster than a horse.
    waits: BTreeMap<PlayerId, u32>,
    /// Horses on their way to who called them.
    calls: BTreeMap<EntityId, Call>,
    /// Who rides along on which cart, wagon or barge of a round.
    aboard: BTreeMap<PlayerId, EntityId>,
    /// What sets a horse apart from a bought one that never bred. Most have no entry.
    blood: BTreeMap<EntityId, Blood>,
    /// Where those that walk by themselves want to go in the next step. Empty between steps.
    led: BTreeMap<EntityId, Reins>,
    /// Steps that a wagon has been at the helm with the piece that burns now. The piece stays
    /// in the bunker until it is used up.
    fires: BTreeMap<EntityId, u32>,
}

/// Can a new one be put here? Others of its kind don't count.
pub fn fits(pos: Pos, limits: &Limits, ground: &dyn Ground, solids: &dyn Solids) -> bool {
    let ground = &gait::Afloat { ground, draught: limits.draught };
    gait::fits(pos, ground, solids) && gait::carried(pos, ground, solids) && gait::clear(pos, limits, solids)
}

/// Whether a tall player here can take hold of what stands there. What floats is reached from the
/// ground below it, too.
pub fn in_reach(player: Pos, mount: Pos, ground: &dyn Ground) -> bool {
    let level = Pos { y: mount.y, ..player };
    let high = mount.y.abs_diff(player.y);
    let below = player.y < mount.y && ground.water(mount.x, mount.z).is_some_and(|w| w >= mount.y);
    let far = if below { level } else { player };
    let scale = ground.scale().unsigned_abs();
    let most = if below { SWIM_MM } else { HOLD_HEIGHT_MM };
    mount.within(far, HOLD_REACH_MM * u64::from(scale)) && high <= most * scale
}

/// Where a new one of this kind goes: a skiff onto the water, all others where they were put.
/// `None` for a skiff on dry land.
pub fn put_down(content: &Content, rules: &Limits, kind: TransportId, pos: Pos, ground: &dyn Ground) -> Option<Pos> {
    if content.transport(kind).is_none_or(|t| t.kind != TransportKind::Skiff) {
        return Some(pos);
    }
    let water = gait::Afloat { ground, draught: rules.draught };
    Some(Pos { y: water.carries(pos.x, pos.z)?, ..pos })
}

/// Is this set down whole and then moves about: what a player rides, rows or pushes, and the clockwork hound?
pub fn is_mount(content: &Content, kind: TransportId) -> bool {
    use TransportKind::{Airship, HandCart, Hound, Mount, Skiff, SteamWagon};
    content.transport(kind).is_some_and(|t| matches!(t.kind, Mount | HandCart | Skiff | SteamWagon | Airship | Hound))
}

/// Does it walk by itself, so that nobody rides it?
pub fn is_hound(content: &Content, kind: TransportId) -> bool {
    content.transport(kind).is_some_and(|t| t.kind == TransportKind::Hound)
}

/// What a wagon of this kind would burn next out of what it carries. `None` for what needs no
/// fire, and for a wagon whose bunker is empty (`cold`).
pub fn fuel(content: &Content, kind: TransportId, carried: &[(ItemId, u32)]) -> Option<ff_content::Fuel> {
    let fuels = &content.transport(kind)?.fuels;
    fuels.iter().find(|f| carried.iter().any(|(item, n)| *item == f.item && *n > 0)).cloned()
}

/// A wagon without fire: it doesn't move under its own force.
pub fn cold(content: &Content, kind: TransportId, carried: &[(ItemId, u32)]) -> bool {
    content.transport(kind).is_some_and(|t| !t.fuels.is_empty()) && fuel(content, kind, carried).is_none()
}

impl Animals {
    pub fn new(rules: Rules) -> Self {
        Self {
            rules,
            all: BTreeMap::new(),
            waits: BTreeMap::new(),
            calls: BTreeMap::new(),
            aboard: BTreeMap::new(),
            blood: BTreeMap::new(),
            led: BTreeMap::new(),
            fires: BTreeMap::new(),
        }
    }

    /// For a client, which works out the steps of its own one ahead of the server.
    pub fn limits(&self, content: &Content, kind: TransportId) -> Limits {
        self.rules.limits(content, kind)
    }

    pub fn get(&self, entity: EntityId) -> Option<&Mount> {
        self.all.get(&entity)
    }

    pub fn all(&self) -> impl Iterator<Item = (EntityId, &Mount)> {
        self.all.iter().map(|(id, m)| (*id, m))
    }

    /// The rules of this one, as its blood changes them.
    fn kind_of(&self, content: &Content, entity: EntityId, kind: TransportId) -> rules::Kind {
        let rules = self.rules.of(content, kind);
        self.blood.get(&entity).map_or(rules, |b| rules.with(b.traits))
    }

    /// 100 for a hand cart, which can't be hurt.
    pub fn health_pct(&self, content: &Content, entity: EntityId) -> u8 {
        let Some(mount) = self.all.get(&entity) else { return 0 };
        match self.kind_of(content, entity, mount.kind).health {
            0 => 100,
            // Rounded up: 0 only when nothing is left.
            most => (u64::from(mount.health) * 100).div_ceil(u64::from(most)).min(100) as u8,
        }
    }

    /// What this player rides or pushes.
    pub fn held_by(&self, player: PlayerId) -> Option<EntityId> {
        self.all.iter().find(|(_, m)| m.rider == Some(player)).map(|(id, _)| *id)
    }

    /// Everybody whom something else carries.
    pub fn carried(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.all.values().filter_map(|m| m.rider).chain(self.aboard.keys().copied())
    }

    pub fn carries(&self, player: PlayerId) -> bool {
        self.aboard.contains_key(&player) || self.held_by(player).is_some()
    }

    /// Who rides along on which cart, and on which seat.
    pub fn aboard(&self) -> impl Iterator<Item = (PlayerId, EntityId, usize)> + '_ {
        self.aboard.iter().map(|(player, cart)| {
            let before = self.aboard.range(..player).filter(|(_, c)| *c == cart).count();
            (*player, *cart, before)
        })
    }

    /// Whether any horse is on its way to who called it.
    pub fn is_calling(&self) -> bool {
        !self.calls.is_empty()
    }

    /// What one that walks by itself does in the next step.
    pub fn lead(&mut self, entity: EntityId, reins: Reins) {
        self.led.insert(entity, reins);
    }

    /// Takes a seat on a cart. The caller has checked whose it is and how far.
    pub fn board(&mut self, player: PlayerId, cart: EntityId) -> Result<(), Refusal> {
        if self.carries(player) || self.waits.contains_key(&player) {
            return Err(Refusal::Busy {});
        }
        if self.aboard.values().filter(|c| **c == cart).count() >= SEATS {
            return Err(Refusal::NoRoom {});
        }
        self.aboard.insert(player, cart);
        Ok(())
    }

    /// Off the cart again. Tells which it was.
    pub fn leave(&mut self, player: PlayerId) -> Option<EntityId> {
        let cart = self.aboard.remove(&player)?;
        self.waits.insert(player, self.rules.again_steps);
        Some(cart)
    }

    /// The nearest free horse of the team sets out for this place. `way` finds how.
    pub fn call(
        &mut self,
        content: &Content,
        team: TeamId,
        to: Pos,
        reach_mm: u64,
        way: &dyn Fn(Pos) -> Vec<(i32, i32)>,
    ) -> Result<EntityId, Refusal> {
        let horse = |m: &Mount| content.transport(m.kind).is_some_and(|t| t.kind == TransportKind::Mount);
        let own = self.all.iter().filter(|(_, m)| m.team == team && horse(m));
        let near = own.filter(|(id, m)| m.rider.is_none() && m.down == 0 && !self.is_young(**id));
        let nearest = near.map(|(id, m)| (m.pos.distance(to), *id, m.pos)).min_by_key(|m| (m.0, m.1));
        let (far, id, pos) = nearest.ok_or(Refusal::NoSuchThing {})?;
        if far > reach_mm {
            return Err(Refusal::TooFar {});
        }
        // Already on its way to here.
        let coming = self.calls.get(&id).and_then(|c| c.way.last());
        if coming.is_some_and(|&(x, z)| Pos { x, z, ..to }.within(to, COMES_MM * self.rules.scale as u64)) {
            return Ok(id);
        }
        self.calls.insert(id, Call { way: way(pos), left: CALL_STEPS });
        Ok(id)
    }

    /// The space they take up.
    fn boxes(&self) -> impl Iterator<Item = Box3> + '_ {
        self.all.values().map(|m| body(m.pos, self.rules.scale))
    }

    /// Those that this team can't build into. What strangers leave standing around is not
    /// in the way: it is lifted onto what is built (`make_way`).
    pub fn in_the_way(&self, team: TeamId) -> impl Iterator<Item = Box3> + '_ {
        self.all.values().filter(move |m| m.team == team || m.rider.is_some()).map(|m| body(m.pos, self.rules.scale))
    }

    /// Something new was built: whatever stands in it now stands on it.
    pub fn make_way(&mut self, solids: &dyn Solids) {
        for mount in self.all.values_mut() {
            let pos = gait::raised(mount.pos, self.rules.scale, solids);
            if pos != mount.pos {
                (mount.pos, mount.gait.y, mount.gait.up) = (pos, 0, 0);
            }
        }
    }

    /// Whether a new one can stand here.
    pub fn check_add(
        &self,
        content: &Content,
        kind: TransportId,
        team: TeamId,
        pos: Pos,
        ground: &dyn Ground,
        solids: &dyn Solids,
    ) -> Result<(), Refusal> {
        content.transport(kind).ok_or(Refusal::NoSuchThing {})?;
        if !is_mount(content, kind) {
            return Err(Refusal::NotPossibleHere {});
        }
        if self.all.values().filter(|m| m.team == team).count() >= self.rules.each_team {
            return Err(Refusal::NoRoom {});
        }
        let free =
            fits(pos, &self.limits(content, kind), ground, solids) && self.boxes().all(|b| !b.overlaps(&body(pos, self.rules.scale)));
        free.then_some(()).ok_or(Refusal::Blocked {})
    }

    /// Puts down a new one. The caller has checked it with `check_add` and paid for it.
    pub fn add(
        &mut self,
        content: &Content,
        entity: EntityId,
        kind: TransportId,
        team: TeamId,
        pos: Pos,
        heading: u16,
    ) {
        let slots = content.transport(kind).map_or(0, |t| t.slots);
        let mount = Mount {
            kind,
            team,
            pos,
            gait: Gait { heading, ..Gait::default() },
            rider: None,
            luggage: Luggage::new(slots),
            health: self.rules.of(content, kind).health,
            down: 0,
        };
        self.all.insert(entity, mount);
    }

    /// Whether it can be given back. The caller then finds room for the luggage and the cost.
    pub fn check_remove(&self, content: &Content, entity: EntityId, team: TeamId) -> Result<&Mount, Refusal> {
        let mount = self.all.get(&entity).ok_or(Refusal::NoSuchThing {})?;
        if mount.team != team {
            return Err(Refusal::NotYours {});
        }
        let full = self.kind_of(content, entity, mount.kind).health;
        // A hurt one has to heal first, or giving it back would be the quickest cure.
        if mount.rider.is_some() || mount.down > 0 || mount.health < full {
            return Err(Refusal::Busy {});
        }
        Ok(mount)
    }

    pub fn remove(&mut self, entity: EntityId) -> Option<Mount> {
        self.calls.remove(&entity);
        self.blood.remove(&entity);
        self.fires.remove(&entity);
        self.all.remove(&entity)
    }

    /// The team that owns it may look into its luggage, and everybody while it lies down.
    pub fn may_open(&self, entity: EntityId, team: TeamId) -> Result<(), Refusal> {
        let mount = self.all.get(&entity).ok_or(Refusal::NoSuchThing {})?;
        (mount.team == team || mount.down > 0).then_some(()).ok_or(Refusal::NotYours {})
    }

    /// The caller changes a copy, checks the other side, and then puts it back here.
    /// Room for more: what a carter's has.
    pub fn widen(&mut self, entity: EntityId, slots: u16) {
        let slots = self.traits(entity).slots(slots);
        if let Some(mount) = self.all.get_mut(&entity) {
            mount.luggage.set_slots(slots);
        }
    }

    pub fn set_luggage(&mut self, entity: EntityId, luggage: Luggage) {
        if let Some(mount) = self.all.get_mut(&entity) {
            mount.luggage = luggage;
        }
    }

    /// Into the saddle, or to the handles. `here` tells whether a player is connected: from
    /// a teammate who is gone it can be taken over, and they then stand where the answer says.
    pub fn mount(
        &mut self,
        entity: EntityId,
        (player, team, pos): (PlayerId, TeamId, Pos),
        here: &dyn Fn(PlayerId) -> bool,
        ground: &dyn Ground,
        solids: &dyn Solids,
    ) -> Result<Option<(PlayerId, Pos)>, Refusal> {
        if self.carries(player) || self.waits.contains_key(&player) || self.is_young(entity) {
            return Err(Refusal::Busy {});
        }
        let mount = self.all.get_mut(&entity).ok_or(Refusal::NoSuchThing {})?;
        if mount.team != team {
            return Err(Refusal::NotYours {});
        }
        if !in_reach(pos, mount.pos, ground) {
            return Err(Refusal::TooFar {});
        }
        if mount.down > 0 || mount.rider.is_some_and(here) {
            return Err(Refusal::Busy {});
        }
        if !gait::free_way(pos, mount.pos, ground.scale(), solids) {
            return Err(Refusal::Blocked {});
        }
        let before = mount.rider.replace(player);
        self.calls.remove(&entity);
        Ok(before.map(|p| (p, beside(mount, ground, solids))))
    }

    /// Whether this player is up in the air, where nobody gets off.
    pub fn aloft(&self, content: &Content, player: PlayerId, ground: &dyn Ground, solids: &dyn Solids) -> bool {
        self.all.values().any(|m| {
            let limits = self.limits(content, m.kind);
            let ground = &gait::Afloat { ground, draught: limits.draught };
            m.rider == Some(player) && limits.flies() && !gait::landed(m.pos, &limits, ground, solids)
        })
    }

    /// Off the horse, or away from the handles. Gives where the player then stands. Also
    /// for a rider who dies. A horse at full speed runs out by itself.
    pub fn dismount(&mut self, player: PlayerId, ground: &dyn Ground, solids: &dyn Solids) -> Result<Pos, Refusal> {
        let mount = self.all.values_mut().find(|m| m.rider == Some(player)).ok_or(Refusal::NotPossibleHere {})?;
        mount.rider = None;
        self.waits.insert(player, self.rules.again_steps);
        Ok(beside(mount, ground, solids))
    }

    /// Hurts it by whole points. At 0 it lies down and throws its rider. It never dies.
    pub fn hurt(
        &mut self,
        content: &Content,
        entity: EntityId,
        points: u32,
        ground: &dyn Ground,
        solids: &dyn Solids,
    ) -> Option<Outcome> {
        let kind = self.kind_of(content, entity, self.all.get(&entity)?.kind);
        let mount = self.all.get_mut(&entity)?;
        if kind.health == 0 || mount.down > 0 {
            return None;
        }
        mount.health = mount.health.saturating_sub(points.saturating_mul(POINT));
        if mount.health > 0 {
            return None;
        }
        mount.down = kind.down_steps.max(1);
        mount.gait.speed = 0;
        self.calls.remove(&entity);
        let rider = mount.rider.take().map(|p| (p, beside(mount, ground, solids)));
        self.waits.extend(rider.map(|(p, _)| (p, self.rules.again_steps)));
        Some(Outcome::Down { entity, rider })
    }

    /// One step (1/60 s) of all of them. `reins` gives what a rider holds down, `None` when
    /// they are not connected: then it stops. The place of a rider is the place of the mount.
    pub fn step(
        &mut self,
        content: &Content,
        now: u64,
        reins: &dyn Fn(PlayerId) -> Option<Reins>,
        ground: &dyn Ground,
        solids: &dyn Solids,
    ) -> Vec<Outcome> {
        self.step_fenced(content, now, reins, ground, solids, &|_, _, _| false)
    }

    /// The same where `barred` says that what flies for a team, coming from a place, may not
    /// go over a point: the air over another team's site.
    pub fn step_fenced(
        &mut self,
        content: &Content,
        now: u64,
        reins: &dyn Fn(PlayerId) -> Option<Reins>,
        ground: &dyn Ground,
        solids: &dyn Solids,
        barred: &dyn Fn(TeamId, Pos, (i32, i32)) -> bool,
    ) -> Vec<Outcome> {
        self.waits.retain(|_, steps| {
            *steps -= 1;
            *steps > 0
        });
        self.age();
        let mut outcomes = Vec::new();
        let mut falls = Vec::new();
        for (&entity, mount) in &mut self.all {
            let rules = self.rules.of(content, mount.kind);
            let kind = self.blood.get(&entity).map_or(rules, |b| rules.with(b.traits));
            if mount.down > 0 {
                mount.down -= 1;
                if mount.down == 0 {
                    mount.health = kind.health;
                    outcomes.push(Outcome::Up { entity });
                }
            } else if mount.health < kind.health {
                mount.health = kind.health.min(mount.health + kind.heals_per_step);
            }
            let led = self.led.get(&entity).copied();
            let mut held = mount.rider.and_then(reins).or(led).filter(|_| mount.down == 0);
            let mut limits = kind.limits;
            if !content.transport(mount.kind).is_none_or(|t| t.fuels.is_empty()) {
                // The fire is lit while somebody stands at the helm.
                let carried: Vec<_> = mount.luggage.items().collect();
                match fuel(content, mount.kind, &carried) {
                    Some(f) if held.is_some() => {
                        let driven = self.fires.entry(entity).or_default();
                        *driven += 1;
                        let lasts = u64::from(f.ticks) * ff_base::STEPS_PER_TICK;
                        if u64::from(*driven) >= lasts && mount.luggage.take(&vec![(f.item, 1)]).is_ok() {
                            self.fires.remove(&entity);
                            outcomes.push(Outcome::Burnt { entity, item: f.item });
                        }
                    }
                    Some(_) => {}
                    None => (held, limits) = (None, limits.cold()),
                }
            }
            if let Some(call) = self.calls.get_mut(&entity) {
                held = follow(call, mount.pos, self.rules.scale);
                if held.is_none() {
                    self.calls.remove(&entity);
                }
            }
            // Left alone or without fire, what flies comes straight down.
            if limits.flies() && held.is_none() {
                limits = limits.cold();
            }
            let look = now.wrapping_add(u64::from(entity.0)).is_multiple_of(LOOK_EVERY);
            if held.is_none() && mount.gait.rests() && !look && !limits.flies() {
                continue;
            }
            let fenced = Fenced { ground, team: mount.team, from: mount.pos, barred };
            let ground: &dyn Ground = if limits.flies() { &fenced } else { ground };
            let landed = ride(&mut mount.pos, &mut mount.gait, &held.unwrap_or_default(), &limits, ground, solids);
            let hard = landed.saturating_sub(kind.safe_fall_mm_per_s);
            if hard > 0 && kind.fall_points_per_m_per_s > 0 {
                falls.push((entity, hard.saturating_mul(kind.fall_points_per_m_per_s).div_ceil(1000)));
            }
        }
        self.led.clear();
        for (entity, points) in falls {
            outcomes.extend(self.hurt(content, entity, points, ground, solids));
        }
        outcomes
    }

    /// Everything in all luggage, for the proof that no item appears or vanishes.
    pub fn inside(&self) -> BTreeMap<ItemId, u64> {
        let mut sum = BTreeMap::new();
        for (item, n) in self.all.values().flat_map(|m| m.luggage.items()) {
            *sum.entry(item).or_default() += u64::from(n);
        }
        sum
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        (self.all.len() as u64).put(out);
        for (id, m) in &self.all {
            (*id, m.kind, m.team, m.pos).put(out);
            (m.gait, m.rider).put(out);
            m.luggage.write(out);
            (m.health, m.down).put(out);
        }
        self.waits.put(out);
        self.calls.put(out);
        self.aboard.put(out);
        self.blood.put(out);
        // Only where there is something to say, so that worlds without wagons are written as before.
        if !self.fires.is_empty() {
            self.fires.put(out);
        }
    }

    /// Bytes may come from a damaged file: they are checked and never cause a panic. `next`
    /// is the id that the world gives out next.
    pub fn read(rules: Rules, content: &Content, next: u32, r: &mut Reader) -> Result<Self, Bad> {
        let mut new = Self::new(rules);
        for _ in 0..r.length()? {
            let (id, kind, team, pos) = <(EntityId, TransportId, TeamId, Pos)>::get(r)?;
            let (gait, rider) = <(Gait, Option<PlayerId>)>::get(r)?;
            let slots = content.transport(kind).filter(|_| is_mount(content, kind)).ok_or(Bad::Value)?.slots;
            let luggage = Luggage::read(content, slots, r)?;
            let (health, down) = <(u32, u32)>::get(r)?;
            let k = new.rules.of(content, kind);
            // The content may have changed since: numbers that are too high come down. Health
            // waits until the blood is read.
            let down = down.min(k.down_steps);
            let rising = new.all.last_key_value().is_none_or(|(before, _)| *before < id) && id.0 < next;
            let lonely = down == 0 || rider.is_none();
            let once = rider.is_none_or(|p| new.held_by(p).is_none());
            if !(rising && lonely && once && gait.possible(new.rules.scale)) {
                return Err(Bad::Value);
            }
            new.all.insert(id, Mount { kind, team, pos, gait, rider, luggage, health, down });
        }
        new.waits = Wire::get(r)?;
        let most = new.rules.again_steps;
        if new.waits.values().any(|steps| *steps == 0) {
            return Err(Bad::Value);
        }
        new.waits.values_mut().for_each(|steps| *steps = (*steps).min(most));
        (new.calls, new.aboard) = Wire::get(r)?;
        new.read_blood(content, r)?;
        if r.left() > 0 {
            new.fires = Wire::get(r)?;
            let wagon = |id: &EntityId| {
                new.all.get(id).and_then(|m| content.transport(m.kind)).is_some_and(|t| !t.fuels.is_empty())
            };
            if new.fires.is_empty() || !new.fires.keys().all(wagon) {
                return Err(Bad::Value);
            }
        }
        let comes = |(id, c): (&EntityId, &Call)| {
            let free = new.all.get(id).is_some_and(|m| m.rider.is_none() && m.down == 0);
            free && c.left > 0 && c.left <= CALL_STEPS && !c.way.is_empty()
        };
        let sits = |p: &PlayerId| new.held_by(*p).is_none();
        if !new.calls.iter().all(comes) || !new.aboard.keys().all(sits) {
            return Err(Bad::Value);
        }
        Ok(new)
    }
}

/// What a called horse does next, or `None` when it is there or gives up.
fn follow(call: &mut Call, at: Pos, scale: i32) -> Option<Reins> {
    let far = |(x, z): (i32, i32)| Pos { x, z, ..at }.distance(at) / scale as u64;
    while call.way.len() > 1 && far(call.way[0]) <= CORNER_MM {
        call.way.remove(0);
    }
    let next = *call.way.first()?;
    call.left = call.left.saturating_sub(1);
    let away = far(next);
    if call.left == 0 || call.way.len() == 1 && away <= COMES_MM {
        return None;
    }
    // Slowly around corners and at the end, or it would circle around them.
    let forward = if away > 8000 { 127 } else { 45 };
    Some(Reins { forward, turn: toward(at, next), sprint: away > HURRY_MM, ..Reins::default() })
}

/// The way from here to there as the game counts angles, to one part in 64.
fn toward(at: Pos, (x, z): (i32, i32)) -> u16 {
    let (dx, dz) = (i64::from(x) - i64::from(at.x), i64::from(z) - i64::from(at.z));
    let along = |a: u16| dx * i64::from(ff_base::sin(a)) + dz * i64::from(ff_base::cos(a));
    (0..64u16).map(|n| n * 1024).rev().max_by_key(|a| along(*a)).unwrap_or(0)
}

/// Where someone gets off: to the left, to the right, behind or in front, on free ground
/// that can be reached from the saddle. Else in the middle of it, which is always free.
fn beside(mount: &Mount, ground: &dyn Ground, solids: &dyn Solids) -> Pos {
    let spots = [49152, 16384, 32768, 0].map(|side: u16| {
        let turn = mount.gait.heading.wrapping_add(side);
        let side = i64::from(BESIDE_MM * ground.scale());
        let way = |v: i32| (side * i64::from(v) / i64::from(ff_base::UNIT)) as i32;
        let spot = mount.pos.plus(Pos::new(way(ff_base::sin(turn)), 0, way(ff_base::cos(turn))));
        // Off a boat it goes into the water, and the next step lifts who can swim there.
        let wet = ground.water(spot.x, spot.z).is_some_and(|w| w >= spot.y);
        let bed = ground.height(spot.x, spot.z);
        Pos { y: if wet { bed } else { spot.y.max(bed) }, ..spot }
    });
    let good = |spot: &Pos| {
        ground.inside(spot.x, spot.z)
            && spot.y.saturating_sub(mount.pos.y) <= gait::STAIR_MM * ground.scale()
            && gait::free_way(*spot, mount.pos, ground.scale(), solids)
            && gait::person_fits(*spot, ground.scale(), solids)
    };
    spots.into_iter().find(good).unwrap_or(mount.pos)
}
