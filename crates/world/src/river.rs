//! Logs that a river carries home. At a Log Slide on a bank a player lets go of all the logs in the bag; the water
//! takes them down to the nearest own Log Boom, at its own pace, and there they lie as a parcel of the team. Water
//! runs level or down, never up, so where the boom goes is the whole question.

use crate::commands::Who;
use crate::World;
use ff_api::{BuildKind, EntityId, Refusal, TeamId, VeinSign};
use ff_base::{wire_struct, Pos, STEPS_PER_SECOND};
use ff_building::Shape;
use ff_content::{Amounts, Form, ItemId};
use std::collections::{BTreeMap, BTreeSet};

wire_struct! {
    /// Logs on their way.
    pub struct Drift {
        pub team: TeamId,
        /// Where they were let go.
        pub slide: EntityId,
        /// What catches them, and where it stands.
        pub boom: EntityId,
        pub to: Pos,
        pub item: ItemId,
        pub amount: u32,
        /// The step in which they get there.
        pub there: u64,
    }
}

impl World {
    /// Lets go of the logs in the bag at an own slide.
    pub(crate) fn drive_logs(&mut self, who: Who, slide: EntityId) -> Result<(), Refusal> {
        let (team, pos) = self.stands_as(slide, "log_slide").ok_or(Refusal::NoSuchThing {})?;
        if team != who.team {
            return Err(Refusal::NotYours {});
        }
        self.within_grasp(who, slide)?;
        if self.raids().parts_locked(who.team) {
            return Err(Refusal::Busy {});
        }
        let underway = self.drifts.iter().filter(|d| d.team == team).count() as u64;
        let bag = &self.players.get(who.id).ok_or(Refusal::NotInGame {})?.bag;
        let logs: BTreeSet<ItemId> =
            self.content.resources.iter().filter(|r| !r.felled.is_empty()).map(|r| r.item).collect();
        let logs: Amounts = logs.into_iter().map(|item| (item, bag.count(item))).filter(|(_, n)| *n > 0).collect();
        if logs.is_empty() {
            return Err(Refusal::NotEnoughItems {});
        }
        if underway + logs.len() as u64 > self.number("drift_most", 12) {
            return Err(Refusal::NoRoom {});
        }
        let (boom, to, far_mm) = self.downstream(team, pos).ok_or(Refusal::NotPossibleHere {})?;

        let bag = self.bag_with(who, |bag| bag.take(&logs))?;
        self.set_bag(who, bag);
        let seconds = (far_mm / self.length("drift_mm_s", 2500).max(1)).max(1);
        let there = self.step + seconds * STEPS_PER_SECOND;
        let seconds = seconds.min(u16::MAX.into()) as u16;
        for (item, amount) in logs {
            self.drifts.push(Drift { team, slide, boom, to, item, amount, there });
            self.tell_vein(team, slide, VeinSign::Adrift { item, amount, seconds });
        }
        Ok(())
    }

    /// Once a second. What finds no room or a raid at the boom waits in the water.
    pub(crate) fn drift(&mut self) {
        if !self.step.is_multiple_of(STEPS_PER_SECOND) || self.drifts.is_empty() {
            return;
        }
        for d in std::mem::take(&mut self.drifts) {
            let there = d.there <= self.step && self.may_reach(&d);
            if !there {
                self.drifts.push(d);
                continue;
            }
            self.lay_there(d.team, d.to, BTreeMap::from([(d.item, d.amount)]));
            self.tell_vein(d.team, d.boom, VeinSign::Landed { item: d.item, amount: d.amount });
        }
    }

    fn may_reach(&self, d: &Drift) -> bool {
        !self.raids().parts_locked(d.team)
            && (self.lies_at(d.team, d.to, &BTreeMap::from([(d.item, d.amount)])).is_some()
                || self.room_for_parcel(d.team).is_ok())
    }

    /// Everything that is on its way in the rivers.
    pub fn drifts(&self) -> &[Drift] {
        &self.drifts
    }

    pub(crate) fn drifts_fit(&self) -> bool {
        let solid = |item| self.content.item(item).is_some_and(|i| i.form == Form::Solid);
        let latest = self.step.saturating_add(24 * 3600 * STEPS_PER_SECOND);
        let fits = |d: &Drift| d.amount > 0 && solid(d.item) && d.there <= latest;
        self.drifts.iter().all(|d| fits(d) && self.progress.team(d.team).is_some())
    }

    fn stands_as(&self, entity: EntityId, name: &str) -> Option<(TeamId, Pos)> {
        let built = self.building.get(entity)?;
        let Shape::Block { kind: BuildKind::Structure { id }, pos, .. } = built.shape else { return None };
        (self.content.structure(id)?.id == name).then_some((built.team, pos))
    }

    /// The first own boom that water from here comes to, where it stands, and how far that is along the river.
    fn downstream(&self, team: TeamId, from: Pos) -> Option<(EntityId, Pos, u64)> {
        let mut booms: BTreeMap<(i32, i32), (EntityId, Pos)> = BTreeMap::new();
        for (entity, _) in self.building.all() {
            if let Some((_, pos)) = self.stands_as(entity, "log_boom").filter(|(t, _)| *t == team) {
                for spot in self.map.river_points(pos) {
                    booms.entry(spot).or_insert((entity, pos));
                }
            }
        }
        if booms.is_empty() {
            return None;
        }
        let way = self.map.down_river(from, |here| booms.contains_key(&here))?;
        let (boom, pos) = booms.get(way.last()?)?;
        Some((*boom, *pos, (way.len() as u64 - 1) * self.map.river_grid() as u64))
    }
}
