//! Trees that fall, rocks that break and bushes that are picked bare. Each gives so many pieces by its sort and size,
//! the same to small and tall, then it is down for everybody and after a while it stands again. The last piece of a
//! rock or bush brings some more. The rest of a tree is its trunk, which lies there until somebody saws it up. What is
//! built on goes down as well, without giving anything.
//!
//! The map itself never changes. What is down is kept here, by the foot of the tree.

use crate::commands::HAND_REACH_MM;
use crate::guards::towards;
use crate::{stacks, World};
use ff_api::{Audience, Box3, EntityId, Event, PlayerId, Solids as _, LEANS_MM};
use ff_base::{wire_struct, Pos, Wire as _, STEPS_PER_SECOND};
use ff_building::Shape;
use ff_content::{ItemId, Trick};
use ff_terrain::{Cleared, Felled, Map};
use std::collections::BTreeMap;
use std::sync::Arc;

type Foot = (i32, i32, i32);

/// Nobody and no horse may be this near when a tree comes back.
const COMES_BACK_MM: u64 = 30_000;
/// Where it can't come back it is tried again after so long.
const LATER: u64 = 60 * STEPS_PER_SECOND;

wire_struct! {
    /// A tree that somebody has begun on, or that is down.
    #[derive(Copy)]
    pub struct Hurt {
        pub taken: u16,
        pub down: bool,
        /// Where it fell to: 0 north, 64 east.
        pub turn: u8,
        /// The step at which it is whole again.
        pub back: u64,
    }
}

#[derive(Clone, Default)]
pub(crate) struct Woods {
    hurt: BTreeMap<Foot, Hurt>,
    /// So many pieces are still in the trunks that lie there.
    lies: BTreeMap<Foot, u16>,
    /// What each player last chopped at. Forgotten when they gather something else.
    at: BTreeMap<PlayerId, Foot>,
    /// The feet of all that is down in `hurt`. Not part of the state.
    felled: Felled,
    /// Goes up with every change of `felled`. Not part of the state.
    changes: u64,
}

impl Woods {
    pub fn is_empty(&self) -> bool {
        self.hurt.is_empty() && self.at.is_empty()
    }
    pub fn write(&self, out: &mut Vec<u8>) {
        self.hurt.put(out);
        self.at.put(out);
    }
    pub fn new((hurt, at): (BTreeMap<Foot, Hurt>, BTreeMap<PlayerId, Foot>)) -> Self {
        let felled = hurt.iter().filter(|(_, h)| h.down).map(|(foot, _)| *foot).collect();
        Self { hurt, at, felled, ..Self::default() }
    }
    pub fn trunks(&self) -> &BTreeMap<Foot, u16> {
        &self.lies
    }
    pub fn lay(&mut self, trunks: BTreeMap<Foot, u16>) {
        self.lies = trunks;
    }
    /// The land with what is felled taken away.
    pub fn cleared<'a>(&'a self, map: &'a Map) -> Cleared<'a> {
        Cleared { map, felled: &self.felled }
    }

    /// Whether this one is down, and comes back at just this step.
    pub fn went_down(&self, foot: &Foot, back: u64) -> bool {
        self.hurt.get(foot).is_some_and(|h| h.down && h.back == back)
    }

    pub fn set(&mut self, foot: Foot, hurt: Option<Hurt>) {
        let down = hurt.is_some_and(|h| h.down);
        let changed = if down { self.felled.insert(foot) } else { self.felled.remove(&foot) };
        self.changes += u64::from(changed);
        if !down {
            self.lies.remove(&foot);
        }
        match hurt {
            Some(hurt) => _ = self.hurt.insert(foot, hurt),
            None => _ = self.hurt.remove(&foot),
        }
    }

    /// So much is left in the trunk of what fell here. With nothing left it is gone.
    fn leave(&mut self, foot: Foot, pieces: u16) {
        let had = if pieces == 0 { self.lies.remove(&foot) } else { self.lies.insert(foot, pieces) };
        self.changes += u64::from(had.is_some() != (pieces > 0));
    }
}

impl World {
    /// The land with what is felled taken away.
    pub fn cleared(&self) -> Cleared<'_> {
        self.woods.cleared(&self.map)
    }

    /// Whether the trunk of what fell here still lies there.
    pub fn trunk_lies(&self, at: Pos) -> bool {
        self.woods.lies.contains_key(&(at.x, at.y, at.z))
    }

    /// Goes up when a tree falls or stands again, and when its trunk is gone.
    pub fn felled_changes(&self) -> u64 {
        self.woods.changes
    }

    /// The trees and rocks that are down in the square around a place, and where each fell to.
    pub fn felled_around(&self, middle: Pos, reach_mm: i32) -> impl Iterator<Item = (Pos, u8)> + '_ {
        let (west, east) = (middle.x.saturating_sub(reach_mm), middle.x.saturating_add(reach_mm));
        let near = self.woods.felled.range((west, i32::MIN, i32::MIN)..=(east, i32::MAX, i32::MAX));
        near.filter(move |(_, _, z)| z.abs_diff(middle.z) <= reach_mm.unsigned_abs())
            .filter_map(|foot| Some((Pos::new(foot.0, foot.1, foot.2), self.woods.hurt.get(foot)?.turn)))
    }

    /// What the tree, rock or bush with its foot here gives, and after how many pieces it is down. None where there
    /// is none that gives anything, or it is down, or it is a bush that something is built over.
    pub(crate) fn to_fell(&self, at: Pos) -> Option<(ItemId, u16)> {
        if self.woods.felled.contains(&(at.x, at.y, at.z)) {
            return None;
        }
        let mut found = None;
        self.map.land().standing(&Box3 { low: at, high: at }, &mut |kind, foot, solid| {
            if foot == at && found.is_none() {
                let size = kind.size_pct(foot, solid, self.scale());
                let by_size = |pieces: u16| ((u32::from(pieces) * size + 50) / 100).clamp(1, u16::MAX.into()) as u16;
                found = self.content.felled(&kind.name).map(|(item, pieces)| (item, by_size(pieces)));
            }
        });
        if let Some((item, pieces)) = found {
            // A save from before size counted may hold more blows than it now gives: one is left then.
            let taken = self.woods.hurt.get(&(at.x, at.y, at.z)).map_or(0, |h| h.taken);
            return Some((item, pieces.max(taken.saturating_add(1))));
        }
        // A bush has no box, so what is built over it is looked for just above its foot.
        let above = Box3 { low: at.plus(Pos::new(-1, 0, -1)), high: at.plus(Pos::new(1, 200, 1)) };
        let mut built = false;
        self.building.solids(&above, &mut |b| built |= b.overlaps(&above));
        self.map.land().growing(&Box3 { low: at, high: at }, &mut |kind, _| {
            found = found.or(self.content.felled(&kind.name));
        });
        found.filter(|_| !built)
    }

    /// What the trunk that lies here gives, and how many pieces are left in it.
    pub(crate) fn trunk_gives(&self, at: Pos) -> Option<(ItemId, u16)> {
        let left = *self.woods.lies.get(&(at.x, at.y, at.z))?;
        let (kind, _) = self.map.land().standing_at(at)?;
        Some((self.content.felled(&kind.name)?.0, left))
    }

    /// Whether the hands of this player, and `more` beyond them, reach the tree, rock or bush with its foot here, or its
    /// trunk.
    pub(crate) fn reaches_tree(&self, player: PlayerId, at: Pos, more: u64) -> bool {
        let Some(from) = self.players.get(player).map(|p| p.pos) else { return false };
        let reach = (HAND_REACH_MM + more) * self.factor(player).unsigned_abs() as u64;
        let turn = self.woods.hurt.get(&(at.x, at.y, at.z)).filter(|_| self.trunk_lies(at)).map(|h| h.turn);
        from.within(at, reach)
            || self.map.land().standing_at(at).is_some_and(|(_, solid)| solid.distance(from) <= reach)
            || turn.and_then(|t| self.map.land().trunk(at, t)).is_some_and(|trunk| trunk.within(from, reach))
    }

    pub(crate) fn chops(&mut self, player: PlayerId, at: Option<Pos>) {
        match at {
            Some(at) => _ = self.woods.at.insert(player, (at.x, at.y, at.z)),
            None => _ = self.woods.at.remove(&player),
        }
    }

    /// The tree this player chops at.
    pub(crate) fn chopping_at(&self, player: PlayerId) -> Option<Pos> {
        self.woods.at.get(&player).map(|&(x, y, z)| Pos::new(x, y, z))
    }

    /// So many pieces of this are left of the tree with this foot, or of its trunk.
    pub(crate) fn left_of(&self, at: Pos, item: ItemId) -> u32 {
        if let Some((gives, left)) = self.trunk_gives(at) {
            return if gives == item { left.into() } else { 0 };
        }
        let Some((_, pieces)) = self.to_fell(at).filter(|(gives, _)| *gives == item) else { return 0 };
        let taken = self.woods.hurt.get(&(at.x, at.y, at.z)).map_or(0, |h| h.taken);
        pieces.saturating_sub(taken).into()
    }

    /// Something that is no player takes so many pieces of this tree, which falls with the last, or of its trunk.
    pub(crate) fn cuts(&mut self, at: Pos, from: Pos, by: PlayerId, amount: u32) {
        let foot = (at.x, at.y, at.z);
        if let Some((_, left)) = self.trunk_gives(at) {
            self.sawn(foot, left, amount);
            return;
        }
        let Some((_, pieces)) = self.to_fell(at) else { return };
        let had = self.woods.hurt.get(&foot).map_or(0, |h| h.taken);
        let taken = had.saturating_add(u16::try_from(amount).unwrap_or(u16::MAX));
        let turn = (towards(from, at) >> 8) as u8;
        self.woods.set(foot, Some(Hurt { taken, down: taken >= pieces, turn, back: self.back_at() }));
        if taken >= pieces {
            self.events.push((Audience::Place { pos: at }, Event::Felled { by, pos: at, turn }));
            self.trunk_falls(at, self.felled_bonus(pieces));
        }
    }

    /// So many pieces come with the fall of something that gave so many.
    fn felled_bonus(&self, pieces: u16) -> u32 {
        (u64::from(pieces) * self.number("felled_bonus_pct", 50) / 100) as u32
    }

    /// What just fell leaves a trunk with so many pieces, if it was a tree. False for a rock or a bush.
    pub(crate) fn trunk_falls(&mut self, at: Pos, pieces: u32) -> bool {
        let tree = self.map.land().standing_at(at).is_some_and(|(kind, _)| kind.is_tree());
        if tree {
            self.woods.leave((at.x, at.y, at.z), u16::try_from(pieces).unwrap_or(u16::MAX));
        }
        tree
    }

    /// So many pieces were sawn off a trunk that had `left`. The last one takes it away.
    fn sawn(&mut self, foot: Foot, left: u16, amount: u32) {
        let rest = u32::from(left).saturating_sub(amount) as u16;
        self.woods.leave(foot, rest);
        if rest == 0 {
            self.stop_chopping(foot);
        }
    }

    /// Somebody has gathered so many pieces. If they came from a tree, that has so many less, and falls with the last.
    /// `trick` is what the head of their tool does. Gives how many more of them came into the bag besides: the rest of a
    /// rock or bush, or the load that was sawn off a trunk.
    pub(crate) fn chopped(&mut self, player: PlayerId, item: ItemId, amount: u32, trick: &Trick) -> u32 {
        let Some(&foot) = self.woods.at.get(&player) else { return 0 };
        let at = Pos::new(foot.0, foot.1, foot.2);
        let near = self.reaches_tree(player, at, 1000);
        if let Some((_, left)) = self.trunk_gives(at).filter(|(gives, _)| near && *gives == item) {
            // Who is as large as the land saws off more at a time. The trunk holds the same for everybody.
            let large = self.factor(player) >= self.scale();
            let load = if large { self.number("trunk_load", 2) as u32 } else { 1 };
            let more = load.min(left.into()).saturating_sub(amount);
            let more = self.gets_besides(player, item, more);
            self.sawn(foot, left, amount + more);
            return more;
        }
        let Some((_, pieces)) = self.to_fell(at).filter(|(gives, _)| near && *gives == item) else {
            // Somebody else had the last piece in the same step, or something carried them off.
            self.players.stop_mining(player);
            return 0;
        };
        let back = self.back_at();
        let new = u16::try_from(amount).unwrap_or(u16::MAX);
        let taken = self.woods.hurt.get(&foot).map_or(0, |h| h.taken).saturating_add(new);
        let from = self.players.get(player).map_or(at, |p| p.pos);
        let turn = (towards(from, at) >> 8) as u8;
        let falls = match trick {
            Trick::Notch { pct } => (u32::from(pieces) * pct).div_ceil(100) as u16,
            _ => pieces,
        };
        self.woods.set(foot, Some(Hurt { taken, down: taken >= falls, turn, back }));
        if taken < falls {
            return 0;
        }
        self.events.push((Audience::Place { pos: at }, Event::Felled { by: player, pos: at, turn }));
        let more = match trick {
            // the rest of it, and nothing more
            Trick::Notch { .. } => pieces.saturating_sub(taken).into(),
            Trick::Crown { pct } => {
                (u64::from(pieces) * (self.number("felled_bonus_pct", 50) + u64::from(*pct)) / 100) as u32
            }
            _ => self.felled_bonus(pieces),
        };
        if self.trunk_falls(at, more) && self.trunk_lies(at) {
            return 0; // whoever holds on saws the trunk
        }
        self.stop_chopping(foot);
        self.gets_besides(player, item, more)
    }

    /// As many more of these as there is room for. Gives how many.
    fn gets_besides(&mut self, player: PlayerId, item: ItemId, most: u32) -> u32 {
        let content = Arc::clone(&self.content);
        let Some(bag) = self.players.bag_mut(player) else { return 0 };
        let fits = (1..=most).rev().find(|n| bag.add(&content, &stacks(&[(item, *n)]).collect::<Vec<_>>()).is_ok());
        if let Some(amount) = fits {
            self.count(|b| &mut b.gathered, &[(item, amount)]);
            self.tell(player, Event::GotItems { item, amount });
        }
        fits.unwrap_or(0)
    }

    /// Nobody goes on at what is down.
    pub(crate) fn stop_chopping(&mut self, foot: Foot) {
        // Where they were at is kept: a stroke that ended in this same step still has to learn that nothing was left.
        let there = self.woods.at.iter().filter(|(_, f)| **f == foot).map(|(p, _)| *p);
        for one in there.collect::<Vec<_>>() {
            self.players.stop_mining(one);
        }
    }

    pub(crate) fn back_at(&self) -> u64 {
        self.step + self.number("felled_back_minutes", 90) * 60 * STEPS_PER_SECOND
    }

    /// Nothing that was built has a tree growing through it.
    pub(crate) fn clear_under(&mut self, entity: EntityId) {
        let Some(built) = self.building.get(entity) else { return };
        let area = match &built.shape {
            Shape::Block { .. } => self.building.solid(entity),
            Shape::Line { points, .. } => points.iter().map(|p| Box3 { low: *p, high: *p }).reduce(|a, b| Box3 {
                low: Pos::new(a.low.x.min(b.low.x), a.low.y.min(b.low.y), a.low.z.min(b.low.z)),
                high: Pos::new(a.high.x.max(b.high.x), a.high.y.max(b.high.y), a.high.z.max(b.high.z)),
            }),
        };
        let Some(mut area) = area else { return };
        // Half as wide as the widest belt.
        let beside = Pos::new(1000, 1000, 1000);
        area = Box3 { low: area.low.plus(Pos::new(-1000, -1000, -1000)), high: area.high.plus(beside) };
        let mut in_it = vec![];
        self.map.land().standing(&area, &mut |kind, foot, solid| {
            let mut met = false;
            self.building.solids(solid, &mut |b| met |= b.overlaps(solid));
            if met && self.content.felled(&kind.name).is_some() {
                in_it.push((foot.x, foot.y, foot.z));
            }
        });
        let back = self.back_at();
        for foot in in_it {
            // A stump under something built is dead: it holds what stands on it and gives nothing.
            if self.woods.felled.contains(&foot) {
                self.sawn(foot, 0, 0);
            } else {
                self.woods.set(foot, Some(Hurt { taken: 0, down: true, turn: (foot.0 ^ foot.2) as u8, back }));
                self.stop_chopping(foot);
            }
        }
    }

    /// Once a second.
    pub(crate) fn tick_woods(&mut self) {
        if !self.step.is_multiple_of(STEPS_PER_SECOND) {
            return;
        }
        let step = self.step;
        let whole: Vec<Foot> = self.woods.hurt.iter().filter(|(_, h)| h.back <= step).map(|(foot, _)| *foot).collect();
        for foot in whole {
            let at = Pos::new(foot.0, foot.1, foot.2);
            let down = self.woods.felled.contains(&foot);
            let mut free = !down
                || !(self.bodies().any(|(_, p)| p.pos.within(at, self.far(COMES_BACK_MM)))
                    || self.animals.all().any(|(_, m)| m.pos.within(at, self.far(COMES_BACK_MM))));
            if free && down {
                // Its stump stays as long as something built leans on it.
                self.map.land().standing(&Box3 { low: at, high: at }, &mut |_, _, solid| {
                    let beside = Pos::new(LEANS_MM, LEANS_MM, LEANS_MM);
                    let room = Box3 {
                        low: solid.low.plus(Pos::new(-LEANS_MM, -LEANS_MM, -LEANS_MM)),
                        high: solid.high.plus(beside),
                    };
                    self.building.solids(&room, &mut |b| free &= !b.overlaps(&room));
                });
            }
            let later = self.woods.hurt.get(&foot).map(|h| Hurt { back: step + LATER, ..*h });
            self.woods.set(foot, later.filter(|_| !free));
        }
    }

    pub(crate) fn woods_fit(&self) -> bool {
        self.woods.hurt.values().all(|h| h.back <= crate::state::LAST_STEP * 2)
            && self.woods.at.keys().all(|p| self.players.get(*p).is_some())
            && self.woods.lies.iter().all(|(foot, left)| *left > 0 && self.woods.felled.contains(foot))
    }
}
