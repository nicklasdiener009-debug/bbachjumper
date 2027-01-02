//! The clockwork hound: made in the factory, set down out of the bag, and with whoever set it down from then on. It
//! follows them or stays, carries a little, runs for what lies around, and growls at whoever comes near who is no
//! friend. Its spring runs down as it walks, and somebody has to wind it up. Where it is and what it carries is in
//! `ff-animals`, as for a horse; here is what it has in mind.
//!
//! On an expedition it is luggage on four legs: it and what it carries count as carried by whoever minds it, so the
//! ledger sees nothing new. They come home with them, and lie where they fell.

use crate::commands::{Who, HAND_REACH_MM};
use crate::guards::{flat, towards};
use crate::round::Carried;
use crate::World;
use ff_animals::way::{Land, Ways};
use ff_animals::{is_hound, Animals, Reins};
use ff_api::{Audience, EntityId, Event, Ground, HoundSign, PlayerId, Refusal, TeamId, PILES};
use ff_base::{cos, sin, wire_struct, Pos, STEPS_PER_SECOND, UNIT};
use ff_content::{Content, ItemId, TransportId, TransportKind};
use ff_expeditions::{Bags, Goods, PileId};
use ff_players::Players;
use std::collections::{BTreeMap, BTreeSet};

pub const STAYS: u8 = 0;
pub const HEELS: u8 = 1;
pub const FETCHES: u8 = 2;

/// It looks around and for its way so often, in steps.
const LOOK: u64 = STEPS_PER_SECOND / 2;
/// Where there was no way it looks for one again so often. That costs most.
const LOOK_AGAIN: u64 = 6 * STEPS_PER_SECOND;
/// It passes corners this near.
const CORNER_MM: u64 = 900;
/// It stops this far from whom it follows, and sets off again when they are this far.
const NEAR_MM: u64 = 2200;
const LEAVES_MM: u64 = 3400;
/// From here on it runs as fast as it can.
const FAR_MM: u64 = 9000;
/// So far before somebody it is set down.
const SET_MM: i32 = 1500;
/// So near it takes something up.
const PICKS_MM: u64 = 1500;
/// So long it stands and looks at whom it growls at.
const STARES: u64 = 3 * STEPS_PER_SECOND;
/// It gives up fetching after so long.
const TRIES: u64 = 90 * STEPS_PER_SECOND;
/// Its way never has more corners.
const MOST_CORNERS: usize = 4096;

wire_struct! {
    pub struct ClockHound {
        /// Whom it belongs with: who set it down, or who last bid it something at home.
        pub minder: Option<PlayerId>,
        /// `STAYS`, `HEELS` or `FETCHES`.
        pub order: u8,
        /// The steps its spring still lasts.
        pub wound: u32,
        /// The corners ahead.
        pub way: Vec<(i32, i32)>,
        /// It walks. Without this it would start and stop with every step of its minder.
        pub goes: bool,
        /// It found no way to its minder and goes straight on.
        pub lost: bool,
        /// Until then it looks at `foe`.
        pub stares: u64,
        pub foe: (i32, i32),
        /// It doesn't growl again before.
        pub quiet: u64,
        /// When it was sent to fetch.
        pub since: u64,
    }
}

/// What players carry together with what their hounds do.
pub(crate) struct Laden<'a> {
    pub players: &'a Players,
    pub content: &'a Content,
    pub animals: &'a Animals,
    pub hounds: &'a BTreeMap<EntityId, ClockHound>,
}

impl Bags for Laden<'_> {
    fn all(&self, id: PlayerId) -> Goods {
        let mut goods = Carried(self.players, self.content).all(id);
        for (entity, _) in self.hounds.iter().filter(|(_, h)| h.minder == Some(id)) {
            let Some(mount) = self.animals.get(*entity) else { continue };
            let cost = self.content.transport(mount.kind).map(|t| t.build_cost.clone()).unwrap_or_default();
            for (item, n) in mount.luggage.items().chain(cost) {
                let all = goods.entry(item).or_default();
                *all = all.saturating_add(n);
            }
        }
        goods
    }
    fn has_room(&self, id: PlayerId, item: ItemId, amount: u32) -> bool {
        Carried(self.players, self.content).has_room(id, item, amount)
    }
}

/// There is this much room, and no player's bag is asked.
struct Room(u32);

impl Bags for Room {
    fn all(&self, _: PlayerId) -> Goods {
        Goods::new()
    }
    fn has_room(&self, _: PlayerId, _: ItemId, amount: u32) -> bool {
        amount <= self.0
    }
}

impl World {
    pub fn clock_hounds(&self) -> &BTreeMap<EntityId, ClockHound> {
        &self.clock_hounds
    }

    /// The steps a spring lasts that has just been wound.
    fn hound_spring(&self) -> u32 {
        self.number("clock_hound_spring_seconds", 1200).clamp(1, 1_000_000) as u32 * STEPS_PER_SECOND as u32
    }

    /// How much of its spring is left, in percent, rounded up.
    pub fn hound_wound_pct(&self, hound: &ClockHound) -> u8 {
        (u64::from(hound.wound) * 100).div_ceil(self.hound_spring().into()).min(100) as u8
    }

    fn hound_of(&self, who: PlayerId) -> Option<EntityId> {
        self.clock_hounds.iter().find(|(_, h)| h.minder == Some(who)).map(|(id, _)| *id)
    }

    /// Before one is set down. On an expedition everybody has one at most, or they would be bags without end.
    pub(crate) fn may_set_hound(&self, who: Who) -> Result<(), Refusal> {
        let has = self.expedition.is_some() && self.hound_of(who.id).is_some();
        (!has).then_some(()).ok_or(Refusal::NoRoom {})
    }

    /// One was set down, wound up.
    pub(crate) fn hound_is_set(&mut self, who: PlayerId, entity: EntityId) {
        self.leave_hounds(who);
        let hound = ClockHound {
            minder: Some(who),
            order: HEELS,
            wound: self.hound_spring(),
            way: vec![],
            goes: false,
            lost: false,
            stares: 0,
            foe: (0, 0),
            quiet: 0,
            since: 0,
        };
        self.clock_hounds.insert(entity, hound);
    }

    /// Any it minded until now stay where they are, for whoever wants them.
    fn leave_hounds(&mut self, who: PlayerId) {
        for hound in self.clock_hounds.values_mut().filter(|h| h.minder == Some(who)) {
            (hound.minder, hound.order) = (None, STAYS);
        }
    }

    /// On an expedition a hound and its bags are only for who brought it, as what they carry is.
    pub(crate) fn minds(&self, who: PlayerId, entity: EntityId) -> Result<(), Refusal> {
        let theirs = self.clock_hounds.get(&entity).is_none_or(|h| h.minder == Some(who));
        (theirs || self.expedition.is_none()).then_some(()).ok_or(Refusal::NotYours {})
    }

    /// A hand on its back: winds it up when it has nearly run down, else it follows or stays.
    pub(crate) fn heel(&mut self, who: Who, entity: EntityId) -> Result<(), Refusal> {
        let hound = self.clock_hounds.get(&entity).ok_or(Refusal::NoSuchThing {})?;
        let mount = self.animals.get(entity).ok_or(Refusal::NoSuchThing {})?;
        if mount.team != who.team {
            return Err(Refusal::NotYours {});
        }
        if ff_animals::body(mount.pos, self.scale()).distance(who.pos) > self.arm(who.id, HAND_REACH_MM) {
            return Err(Refusal::TooFar {});
        }
        self.minds(who.id, entity)?;
        let spring = self.hound_spring();
        if u64::from(hound.wound) * 4 < u64::from(spring) {
            if let Some(h) = self.clock_hounds.get_mut(&entity) {
                h.wound = spring;
            }
            self.hound_says(entity, HoundSign::Wound {});
            return Ok(());
        }
        let follows = hound.minder == Some(who.id) && hound.order != STAYS;
        if hound.minder != Some(who.id) {
            self.leave_hounds(who.id);
        }
        if let Some(h) = self.clock_hounds.get_mut(&entity) {
            (h.minder, h.order) = (Some(who.id), if follows { STAYS } else { HEELS });
            h.way.clear();
        }
        Ok(())
    }

    /// Whoever has a folded one in the bag and none beside them sets it down at their feet.
    fn unfold_hound(&mut self, who: Who) -> bool {
        let content = std::sync::Arc::clone(&self.content);
        let bag = |item| self.players.get(who.id).map_or(0, |p| p.bag.count(item));
        let kinds = (0..).map(TransportId).zip(&content.transports).filter(|(_, t)| t.kind == TransportKind::Hound);
        let mut kinds = kinds.filter(|(_, t)| t.build_cost.iter().all(|(item, n)| bag(*item) >= *n));
        let Some((kind, _)) = kinds.next() else { return false };
        // Before them if there is room, else beside or behind them.
        let turn = self.players.get(who.id).map_or(0, |p| p.input.turn);
        [0u16, 16384, 49152, 32768].into_iter().any(|side| {
            let way = turn.wrapping_add(side);
            let (x, z) = (
                who.pos.x + sin(way) / (UNIT / SET_MM) * self.scale(),
                who.pos.z + cos(way) / (UNIT / SET_MM) * self.scale(),
            );
            let quarter = (turn.wrapping_add(8192) >> 14) as u8;
            // On the ground, or on the floor they stand on.
            let ground = self.map.height(x, z);
            [ground, who.pos.y]
                .into_iter()
                .any(|y| y >= ground && self.place_mount(who, kind, Pos::new(x, y, z), quarter).is_ok())
        })
    }

    /// A whistle: a folded hound comes out of the bag, and the own one within earshot runs for what lies around, or
    /// comes. `false`: it is not for the hound.
    pub(crate) fn whistle_hound(&mut self, who: Who) -> bool {
        let Some(entity) = self.hound_of(who.id) else {
            // As for whoever builds: it takes a free hand, and whoever has a key part under the arm has none.
            let free = !self.fights.is_armed(who.id) && self.hours.raids.carries(who.id).is_none();
            return free && self.unfold_hound(who);
        };
        let (Some(mount), Some(hound)) = (self.animals.get(entity), self.clock_hounds.get(&entity)) else {
            return false;
        };
        let hears = flat(mount.pos, who.pos) <= self.length("clock_hound_hears_mm", 80_000);
        if hound.wound == 0 || !hears {
            return false;
        }
        let order = if hound.order == FETCHES {
            HEELS // called off
        } else if self.to_fetch(entity, who.id).is_some() {
            FETCHES
        } else if hound.order == STAYS {
            HEELS
        } else {
            return false;
        };
        let now = self.step;
        if let Some(h) = self.clock_hounds.get_mut(&entity) {
            (h.order, h.since) = (order, now);
            h.way.clear();
        }
        true
    }

    fn hound_says(&mut self, entity: EntityId, sign: HoundSign) {
        let Some(team) = self.animals.get(entity).map(|m| m.team) else { return };
        self.events.push((Audience::Team { team }, Event::Hound { entity, sign }));
    }

    /// What lies nearest to it that its minder may have and that it has room for.
    fn to_fetch(&self, entity: EntityId, minder: PlayerId) -> Option<(EntityId, Pos)> {
        let mount = self.animals.get(entity)?;
        let from = self.players.get(minder).filter(|p| p.here)?.pos;
        let far = self.length("clock_hound_fetches_mm", 40_000);
        let fits = |items: &BTreeMap<ItemId, u32>| items.keys().any(|i| mount.luggage.room(&self.content, *i) > 0);
        let good = |pos: Pos, items: &BTreeMap<ItemId, u32>| flat(from, pos) <= far && fits(items);
        let near = |(id, pos): &(EntityId, Pos)| (flat(mount.pos, *pos), *id);
        if self.expedition.is_some() {
            let heaps = self.heaps(minder).filter(|(_, pos, items)| good(*pos, items));
            return heaps.map(|(id, pos, _)| (id, pos)).min_by_key(near);
        }
        let parcels = self.parcels.iter().filter(|(_, p)| p.team == mount.team && good(p.pos, &p.items));
        parcels.map(|(id, p)| (*id, p.pos)).min_by_key(near)
    }

    /// It takes up what lies there, as far as it has room.
    fn hound_takes(&mut self, entity: EntityId, minder: PlayerId, from: EntityId) {
        let Some(mut luggage) = self.animals.get(entity).map(|m| m.luggage.clone()) else { return };
        let there: BTreeMap<ItemId, u32> = if self.expedition.is_some() {
            self.heaps(minder).find(|(id, ..)| *id == from).map(|(.., items)| items).unwrap_or_default()
        } else {
            self.parcels.get(&from).map(|p| p.items.clone()).unwrap_or_default()
        };
        let now = self.tick();
        let mut got = vec![];
        for (item, lies) in there {
            let amount = lies.min(luggage.room(&self.content, item));
            let mut after = luggage.clone();
            if amount == 0 || after.put(&self.content, &vec![(item, amount)]).is_err() {
                continue;
            }
            if let Some(e) = &mut self.expedition {
                let pile = PileId(from.0.saturating_sub(PILES));
                if e.round.take_from_heap(now, minder, pile, item, amount, &Room(amount)).is_err() {
                    continue;
                }
            } else {
                self.shrink_parcel(from, item, amount);
            }
            luggage = after;
            got.push((item, amount));
        }
        self.animals.set_luggage(entity, luggage);
        for (item, amount) in got {
            self.hound_says(entity, HoundSign::Took { item, amount });
        }
    }

    /// Every step, before all that walk by themselves or are ridden take theirs.
    pub(crate) fn clock_hounds_step(&mut self) {
        if self.clock_hounds.is_empty() {
            return;
        }
        let all: Vec<EntityId> = self.clock_hounds.keys().copied().collect();
        for entity in all {
            let Some(mut hound) = self.clock_hounds.remove(&entity) else { continue };
            let looks = (self.step + u64::from(entity.0)).is_multiple_of(LOOK);
            if hound.wound > 0 {
                if looks {
                    self.hound_smells(entity, &mut hound);
                }
                self.hound_walks(entity, &mut hound, looks);
            }
            self.clock_hounds.insert(entity, hound);
        }
    }

    fn hound_walks(&mut self, entity: EntityId, h: &mut ClockHound, looks: bool) {
        let Some(at) = self.animals.get(entity).map(|m| m.pos) else { return };
        let minder = h.minder.and_then(|p| Some((p, self.players.get(p).filter(|b| b.here && !b.put_away)?.pos)));
        let Some((minder, theirs)) = minder.filter(|_| h.order != STAYS) else {
            h.goes = false;
            return self.hound_stares(entity, h, at);
        };
        let mut goal = theirs;
        if h.order == FETCHES {
            // Whoever is on the way out carries what they carry.
            let leaving = self.round().is_some_and(|r| r.leaves(minder).is_some());
            let late = self.step > h.since + TRIES || leaving;
            let lies = if late || !looks { None } else { self.to_fetch(entity, minder) };
            match lies {
                Some((from, pos)) if flat(at, pos) <= self.far(PICKS_MM) && self.reaches(minder, at, pos).is_ok() => {
                    self.hound_takes(entity, minder, from);
                    h.way.clear();
                }
                Some((_, pos)) => goal = pos,
                None if looks => h.order = HEELS,
                None => {}
            }
        }
        if looks {
            let away = flat(at, theirs);
            h.goes = h.order == FETCHES || away > if h.goes { self.far(NEAR_MM) } else { self.far(LEAVES_MM) };
            let again = (self.step + u64::from(entity.0)).is_multiple_of(LOOK_AGAIN);
            if h.goes && h.lost && !again && h.order == HEELS {
                h.way = vec![(goal.x, goal.z)];
            } else if h.goes {
                let solids = (&(&self.woods.cleared(&self.map), &self.skins), &self.building);
                let land = Land { ground: &*self.map, solids: &solids };
                let found = Ways::default().find(land, (at.x, at.z), (goal.x, goal.z));
                if found.is_none() && h.order == FETCHES {
                    h.order = HEELS; // nobody gets there
                }
                h.lost = found.is_none();
                h.way = found.unwrap_or_else(|| vec![(goal.x, goal.z)]);
                h.way.truncate(MOST_CORNERS);
            } else {
                h.way.clear();
                h.lost = false;
            }
        }
        let to = |c: &(i32, i32)| flat(at, Pos::new(c.0, 0, c.1));
        while h.way.len() > 1 && to(&h.way[0]) <= self.far(CORNER_MM) {
            h.way.remove(0);
        }
        if h.order == HEELS && flat(at, theirs) <= self.far(NEAR_MM) {
            h.goes = false;
        }
        let Some(next) = h.way.first().copied().filter(|_| h.goes) else {
            return self.hound_stares(entity, h, at);
        };
        // The nearer it is, the more it goes at a walk. It slows down before what it comes for.
        let away = if h.order == FETCHES { flat(at, goal).max(to(&next)) } else { flat(at, theirs) };
        let forward = (away.min(self.far(FAR_MM)) * 127 / self.far(FAR_MM)).max(35) as i8;
        let turn = towards(at, Pos::new(next.0, at.y, next.1));
        self.animals.lead(entity, Reins { forward, turn, ..Reins::default() });
        h.wound -= 1;
        if h.wound == 0 {
            self.hound_says(entity, HoundSign::RunDown {});
        }
    }

    /// While it stands it turns to whom it growls at.
    fn hound_stares(&mut self, entity: EntityId, h: &ClockHound, at: Pos) {
        let Some(heading) = self.animals.get(entity).map(|m| m.gait.heading) else { return };
        let turn = towards(at, Pos::new(h.foe.0, at.y, h.foe.1));
        let off = (turn.wrapping_sub(heading) as i16).unsigned_abs();
        if self.step < h.stares && off > 1500 {
            self.animals.lead(entity, Reins { forward: 1, turn, ..Reins::default() });
        }
    }

    /// Whoever comes near and is no friend.
    fn hound_smells(&mut self, entity: EntityId, h: &mut ClockHound) {
        if self.step < h.quiet {
            return;
        }
        let Some((at, team)) = self.animals.get(entity).map(|m| (m.pos, m.team)) else { return };
        let far = self.length("clock_hound_smells_mm", 30_000);
        let Some(foe) = self.foes(team).into_iter().filter(|p| flat(at, *p) <= far).min_by_key(|p| flat(at, *p)) else {
            return;
        };
        h.foe = (foe.x, foe.z);
        h.stares = self.step + STARES;
        h.quiet = self.step + self.number("clock_hound_quiet_seconds", 20).max(1) * STEPS_PER_SECOND;
        self.hound_says(entity, HoundSign::Growls { foe });
    }

    /// Where everybody is whom a team has to fear.
    fn foes(&self, team: TeamId) -> Vec<Pos> {
        let up = |id: PlayerId| !self.fights.has_fallen(id);
        if self.expedition.is_some() {
            let guards = self.guards().filter(|(id, ..)| up(*id)).map(|(_, pos, _)| pos);
            let others = self.players.all().filter(|(id, p)| p.team != team && !p.put_away && up(*id));
            return guards.chain(others.map(|(_, p)| p.pos)).collect();
        }
        let raiders: BTreeSet<PlayerId> =
            self.hours.raids.visitors().filter(|(.., t)| *t == team).map(|(id, ..)| id).collect();
        let raiders = raiders.into_iter().filter(|id| up(*id)).filter_map(|id| self.players.get(id)).map(|p| p.pos);
        let strays = self.stray_guards().filter(|(id, ..)| up(*id)).map(|(_, pos, _)| pos);
        let beasts = self.beasts.all().map(|(_, b)| Pos::new(b.x, 0, b.z));
        raiders.chain(strays).chain(beasts).collect()
    }

    /// Whoever minds one is out of the round, and it with them: what it carried has gone where their bag has.
    pub(crate) fn hounds_go_with(&mut self, who: PlayerId) {
        while let Some(entity) = self.hound_of(who) {
            self.clock_hounds.remove(&entity);
            let Some(mount) = self.animals.remove(entity) else { continue };
            let cost = self.content.transport(mount.kind).map(|t| t.build_cost.clone()).unwrap_or_default();
            self.count(|b| &mut b.refunded, &cost);
            let site = self.map.site_at(mount.pos.x, mount.pos.z);
            let gone = Event::Removed { entity, site, by: who };
            self.events.push((Audience::Place { pos: mount.pos }, gone));
        }
    }

    /// Every hound that stands somewhere has a mind, and there are no others. Bytes may come from a damaged file.
    pub(crate) fn clock_hounds_fit(&mut self) -> bool {
        let spring = self.hound_spring();
        self.clock_hounds.values_mut().for_each(|h| h.wound = h.wound.min(spring));
        let kinds = self.animals.all().filter(|(_, m)| is_hound(&self.content, m.kind)).map(|(id, _)| id);
        let far = |v: i32| v.unsigned_abs() > 100_000_000;
        let soon = self.step.saturating_add(10_000 * STEPS_PER_SECOND);
        let minders: Vec<PlayerId> = self.clock_hounds.values().filter_map(|h| h.minder).collect();
        let once = minders.iter().collect::<BTreeSet<_>>().len() == minders.len();
        let good = |(id, h): (&EntityId, &ClockHound)| {
            let team = self.animals.get(*id).map(|m| m.team);
            h.order <= FETCHES
                && (h.order == STAYS || h.minder.is_some())
                && h.minder.is_none_or(|p| self.players.get(p).map(|p| p.team) == team)
                && h.way.len() <= MOST_CORNERS
                && !h.way.iter().chain([&h.foe]).any(|c| far(c.0) || far(c.1))
                && h.stares <= soon
                && h.quiet <= soon
                && h.since <= self.step
        };
        once && kinds.eq(self.clock_hounds.keys().copied()) && self.clock_hounds.iter().all(good)
    }
}
