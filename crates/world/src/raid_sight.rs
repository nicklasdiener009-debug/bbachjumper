//! A raid as one player sees it, for their screen: whom they raid and where that is, how far
//! they are with it, and what lies around. Only looked at, never part of a save.
//!
//! Nobody learns here what the rules keep from them: raiders are told nothing about what
//! guards a base, defenders nothing about raiders. That is what alarms are for.

use crate::World;
use ff_api::{BuildKind, EntityId, PlayerId, Refusal, TeamId};
use ff_base::Pos;
use ff_building::Shape;
use ff_content::ItemId;
use ff_raids::RaidId;

/// Cracks in a wall are seen from this far.
const CRACKS_MM: u64 = 30_000;
/// The nearest ones; more are not told.
pub const MOST_WALLS: usize = 16;

/// The own team's raid on another.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct RaidAttack {
    /// The middle of the raided team's loudest site, when one is clearly the loudest, else of its nearest, at height 0. None while it is in another world.
    pub land: Option<Pos>,
    /// This player is a raider there now.
    pub inside: bool,
    /// They fell in this raid and can't go back.
    pub fell: bool,
    /// As many raiders are there as there are defenders, so nobody else gets in now.
    pub full: bool,
    /// The tick from which they may go in, or while inside, may leave.
    pub from: u64,
    /// The value of what they have taken, and the most they can take in this raid.
    pub sack: u64,
    pub most: u64,
    /// The tick at which the key part they pull at comes out.
    pub pulled: Option<u64>,
    /// The key part in their hands.
    pub carries: Option<ItemId>,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct RaidSight {
    /// The tick at which the hour is over.
    pub ends: u64,
    /// The people of the other team; empty when they are of another world.
    pub foes: Vec<String>,
    pub attack: Option<RaidAttack>,
    /// The own team is raided. Its key part that is out of its machine, if any.
    pub raided: bool,
    pub stolen: Option<ItemId>,
    /// Where a key part lies, and the tick at which it goes back by itself.
    pub lying: Vec<(Pos, u64)>,
    /// Damaged walls close by and what is left of each, in percent.
    pub walls: Vec<(EntityId, u8)>,
}

impl World {
    /// None while the team of this player is in no raid.
    pub fn raid_sight(&self, player: PlayerId) -> Option<RaidSight> {
        let hours = &self.hours;
        let (raids, rules) = (&hours.raids, &hours.rules);
        let me = self.players.get(player)?;
        let theirs =
            hours.raiders.matches.iter().find(|(id, m)| m.raiders == me.team && raids.is_running(RaidId(**id)));
        let there = theirs.map(|(id, m)| (RaidId(*id), m.raided));
        let (out, on) = (raids.raid_by(me.team), raids.raid_on(me.team));
        let any = out.or(there.map(|t| t.0)).or(on)?;

        let attack = (out.is_some() || there.is_some()).then(|| {
            let visit = raids.visit(rules, player);
            let fell = [out, there.map(|t| t.0)].into_iter().flatten().any(|raid| raids.fell_in(raid, player));
            let v = visit.unwrap_or_default();
            RaidAttack {
                land: there.and_then(|(_, team)| self.site_to_raid(team, me.pos)),
                inside: visit.is_some(),
                fell,
                full: there.is_some_and(|(id, _)| raids.may_admit(self.tick(), id, player) == Err(Refusal::NoRoom {})),
                from: if visit.is_some() { v.held_until } else { raids.may_cross_from(rules, player) },
                sack: v.sack,
                most: v.most,
                pulled: v.pulled,
                carries: v.carries,
            }
        });
        let around: Vec<RaidId> = there.map(|t| t.0).into_iter().chain(on).collect();
        let lies = |raid: &RaidId| Some((*hours.lying.get(&raid.0)?, raids.loose_part(rules, *raid)?.1?));
        let foes = self.raid_report(me.team).and_then(|r| r.at.clone()).filter(|_| attack.is_some());
        Some(RaidSight {
            ends: raids.ends(any).unwrap_or_default(),
            foes: foes.unwrap_or_default(),
            attack,
            raided: on.is_some(),
            stolen: on.and_then(|raid| raids.loose_part(rules, raid)).map(|(item, _)| item),
            lying: around.iter().filter_map(lies).collect(),
            walls: self.cracked_walls(&around, me.pos),
        })
    }

    fn site_to_raid(&self, team: TeamId, from: Pos) -> Option<Pos> {
        let loudest = self.loud_site(team).and_then(|id| self.map.site(id)).map(|s| Pos::new(s.x, 0, s.z));
        loudest.or_else(|| self.nearest_site(team, from))
    }

    fn nearest_site(&self, team: TeamId, from: Pos) -> Option<Pos> {
        let middles = self.sites_of(team).filter_map(|id| self.map.site(id)).map(|s| Pos::new(s.x, 0, s.z));
        middles.min_by_key(|pos| pos.distance(Pos { y: 0, ..from }))
    }

    fn cracked_walls(&self, around: &[RaidId], from: Pos) -> Vec<(EntityId, u8)> {
        let damaged = around.iter().flat_map(|raid| self.hours.raids.damaged_walls(*raid));
        let near = |(wall, damage)| {
            let far = self.building.distance(&self.content, wall, from).filter(|far| *far <= self.far(CRACKS_MM))?;
            Some((far, wall, damage))
        };
        let mut near: Vec<(u64, EntityId, u64)> = damaged.filter_map(near).collect();
        near.sort_unstable();
        near.truncate(MOST_WALLS);
        // In an order that walking doesn't change, or every step would be news.
        near.sort_unstable_by_key(|(_, wall, _)| *wall);
        let left = |(_, wall, damage): (u64, EntityId, u64)| {
            let built = self.building.get(wall)?;
            let Shape::Block { kind: BuildKind::Structure { id }, .. } = built.shape else { return None };
            // Without what a defender beside it adds: that would show through the wall who stands there.
            let full = u64::from(self.wall_now(wall, self.content.structure(id)?.health).0) * 100;
            // Rounded up: what still stands is never at nothing.
            Some((wall, (full.saturating_sub(damage) * 100).div_ceil(full.max(1)).max(1) as u8))
        };
        near.into_iter().filter_map(left).collect()
    }
}
