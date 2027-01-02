//! Trees that fall, rocks that break and bushes that are picked bare. Each gives so many pieces, a big tree or rock more, then it is down for everybody: it stops nobody,
//! whoever felled it gets some more, and after a while it stands again. What is built on goes down as well, without
//! giving anything.
//!
//! The map itself never changes. What is down is kept here, by the foot of the tree.

use crate::commands::HAND_REACH_MM;
use crate::guards::towards;
use crate::{stacks, World};
use ff_api::{Audience, Box3, EntityId, Event, PlayerId, Solids as _};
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
        Self { hurt, at, felled, changes: 0 }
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
        match hurt {
            Some(hurt) => _ = self.hurt.insert(foot, hurt),
            None => _ = self.hurt.remove(&foot),
        }
    }
}

impl World {
    /// The land with what is felled taken away.
    pub fn cleared(&self) -> Cleared<'_> {
        self.woods.cleared(&self.map)
    }

    /// Goes up when a tree falls or stands again.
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
        let scale = self.map.land().scale().max(1) as u32;
        self.map.land().standing(&Box3 { low: at, high: at }, &mut |kind, foot, solid| {
            if foot == at {
                // A big one gives more than a small one of its sort, in the measure of their heights.
                // (The box reaches below the foot, and a land at another scale is all the same size to its people.)
                let (high, usual) = (solid.high.y.abs_diff(foot.y), u32::from(kind.height_mm.max(1)) * scale);
                let of_its_size = |n: u16| {
                    u16::try_from((u64::from(n) * u64::from(high) / u64::from(usual)).clamp(1, 1000)).unwrap_or(n)
                };
                found = found.or(self.content.felled(&kind.name).map(|(item, n)| (item, of_its_size(n))));
            }
        });
        if let Some((item, pieces)) = found {
            // One begun on in an older save may have given more than that already: it has one left.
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

    /// So many pieces of this are left of the tree with this foot.
    pub(crate) fn left_of(&self, at: Pos, item: ItemId) -> u32 {
        let Some((_, pieces)) = self.to_fell(at).filter(|(gives, _)| *gives == item) else { return 0 };
        let taken = self.woods.hurt.get(&(at.x, at.y, at.z)).map_or(0, |h| h.taken);
        pieces.saturating_sub(taken).into()
    }

    /// Something that is no player takes so many pieces of this tree, which falls with the last. It gives no more.
    pub(crate) fn cuts(&mut self, at: Pos, from: Pos, by: PlayerId, amount: u32) {
        let Some((_, pieces)) = self.to_fell(at) else { return };
        let foot = (at.x, at.y, at.z);
        let had = self.woods.hurt.get(&foot).map_or(0, |h| h.taken);
        let taken = had.saturating_add(u16::try_from(amount).unwrap_or(u16::MAX));
        let turn = (towards(from, at) >> 8) as u8;
        self.woods.set(foot, Some(Hurt { taken, down: taken >= pieces, turn, back: self.back_at() }));
        if taken >= pieces {
            self.events.push((Audience::Place { pos: at }, Event::Felled { by, pos: at, turn }));
        }
    }

    /// Somebody has gathered so many pieces. If they came from a tree, that has so many less, and falls with the last.
    /// `trick` is what the head of their tool does. Gives how many more of them came with the fall.
    pub(crate) fn chopped(&mut self, player: PlayerId, item: ItemId, amount: u32, trick: &Trick) -> u32 {
        let Some(&foot) = self.woods.at.get(&player) else { return 0 };
        let at = Pos::new(foot.0, foot.1, foot.2);
        let near = self.players.get(player).is_some_and(|p| p.pos.within(at, HAND_REACH_MM + 1000));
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
        self.stop_chopping(foot);
        self.events.push((Audience::Place { pos: at }, Event::Felled { by: player, pos: at, turn }));
        let bonus = self.number("felled_bonus_pct", 50);
        let more = match trick {
            // the rest of it, and nothing more
            Trick::Notch { .. } => u64::from(pieces.saturating_sub(taken)),
            Trick::Crown { pct } => u64::from(pieces) * (bonus + u64::from(*pct)) / 100,
            _ => u64::from(pieces) * bonus / 100,
        };
        let content = Arc::clone(&self.content);
        // As much of it as there is room for.
        let Some(bag) = self.players.bag_mut(player) else { return 0 };
        let fits =
            (1..=more as u32).rev().find(|n| bag.add(&content, &stacks(&[(item, *n)]).collect::<Vec<_>>()).is_ok());
        if let Some(amount) = fits {
            self.count(|b| &mut b.gathered, &[(item, amount)]);
            self.tell(player, Event::GotItems { item, amount });
        }
        fits.unwrap_or(0)
    }

    /// Nobody goes on at what is down.
    pub(crate) fn stop_chopping(&mut self, foot: Foot) {
        let there: Vec<PlayerId> = self.woods.at.iter().filter(|(_, f)| **f == foot).map(|(p, _)| *p).collect();
        for one in there {
            self.players.stop_mining(one);
            self.woods.at.remove(&one);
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
            if !self.woods.felled.contains(&foot) {
                self.woods.set(foot, Some(Hurt { taken: 0, down: true, turn: (foot.0 ^ foot.2) as u8, back }));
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
            let mut free = !self.woods.felled.contains(&foot)
                || !(self.bodies().any(|(_, p)| p.pos.within(at, COMES_BACK_MM))
                    || self.animals.all().any(|(_, m)| m.pos.within(at, COMES_BACK_MM)));
            if free {
                self.map.land().standing(&Box3 { low: at, high: at }, &mut |_, _, solid| {
                    self.building.solids(solid, &mut |b| free &= !b.overlaps(solid));
                });
            }
            let later = self.woods.hurt.get(&foot).map(|h| Hurt { back: step + LATER, ..*h });
            self.woods.set(foot, later.filter(|_| !free));
        }
    }

    pub(crate) fn woods_fit(&self) -> bool {
        self.woods.hurt.values().all(|h| h.back <= crate::state::LAST_STEP * 2)
            && self.woods.at.keys().all(|p| self.players.get(*p).is_some())
    }
}
