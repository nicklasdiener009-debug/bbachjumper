//! What machines feel from outside their own factory: the bonus of a guild clock nearby, a hand that somebody lends
//! them, the faster high tiers after its team went out on raids, the heat of furnaces at work beside a forge that lives
//! on it, and the country it stands in. The factory gets it as a change like any other, so copies of a site stay equal
//! to it.

use crate::World;
use ff_api::{Box3, BuildKind, EntityId, SiteChange, TeamId};
use ff_base::{Pos, TICKS_PER_SECOND};
use ff_building::{Kind, Shape};
use ff_content::{ClockId, MachineId, MachineKind, Neighbours};
use ff_factory::Aid;
use ff_progress::Bonus;
use std::collections::{BTreeMap, BTreeSet};

/// Beds with no more than this between them stand side by side.
const PATH_MM: i32 = 3000;

/// Not part of a save. Without it every machine is looked at once, which changes nothing that was right.
#[derive(Clone, Default)]
pub(crate) struct Aided {
    /// What each team had when all its machines were last looked at.
    teams: BTreeMap<TeamId, Earned>,
    /// Machines that are new or changed their tier since.
    fresh: BTreeSet<EntityId>,
    /// Machines on a site that the players compared with their copy when it was looked at: the next tick does them.
    late: BTreeSet<EntityId>,
}

#[derive(Clone, PartialEq, Eq)]
struct Earned {
    clocks: Vec<(ClockId, Bonus)>,
    raid_pct: u64,
}

impl Aided {
    pub(crate) fn note(&mut self, change: &SiteChange) {
        match change {
            SiteChange::AddMachine { entity, .. }
            | SiteChange::Upgrade { entity }
            | SiteChange::KeyPart { entity, .. }
            | SiteChange::Refit { entity, .. } => {
                self.fresh.insert(*entity);
            }
            _ => {}
        }
    }
}

impl World {
    /// Something that the factory doesn't know of has changed for this machine.
    pub(crate) fn look_again_at(&mut self, entity: EntityId) {
        self.aided.fresh.insert(entity);
    }

    /// How much the clocks of this team help here, in percent.
    pub(crate) fn clock_help(&self, team: TeamId, bonus: Bonus, at: Pos) -> u16 {
        // The clocks and how far they help are in millimetres of the land.
        let on_land = Pos::new(at.x / self.scale(), at.y, at.z / self.scale());
        self.progress.help(&self.content, team, bonus, on_land)
    }

    /// Once every second, in the tick after it for the sites the players compare in this one: this comes after the
    /// factories, so a copy that is right would seem wrong and be sent anew.
    pub(crate) fn aid_machines(&mut self) {
        let now = self.tick();
        let fields = ["seed_field", "stock_pen"].map(|name| self.content.find_machine(name));
        if now % TICKS_PER_SECOND == TICKS_PER_SECOND / 2 + 1 {
            std::mem::take(&mut self.aided.late).into_iter().for_each(|entity| self.aid_machine(entity, fields));
        }
        if now % TICKS_PER_SECOND != TICKS_PER_SECOND / 2 {
            return;
        }
        let fresh = std::mem::take(&mut self.aided.fresh);
        let teams: Vec<TeamId> = self.progress.teams().collect();
        let mut look_at = BTreeSet::new();
        for team in teams {
            let now = Earned { clocks: self.progress.bonuses(team).collect(), raid_pct: self.raid_pct(team, u8::MAX) };
            if self.aided.teams.get(&team) != Some(&now) {
                self.aided.teams.insert(team, now);
                look_at.extend(self.building.all().filter(|(_, b)| b.team == team).map(|(id, _)| id));
            }
        }
        look_at.extend(fresh);
        look_at.extend(self.guilds.slacken(self.step));
        // Mill Dams take from the wheels down their river and help those in their pond.
        self.look_at_waters();
        self.tell_the_parched();
        look_at.extend(self.water_wheels().into_iter().map(|(id, ..)| id));
        // Furnaces start and stop all the time.
        let warmed = self.content.machines.iter().enumerate().filter(|(_, m)| m.neighbours.is_some());
        look_at.extend(self.building.of_kinds(warmed.map(|(n, _)| Kind::Machine(MachineId(n as u16)))));
        for entity in look_at {
            let Some(site) = self.building.get(entity).map(|b| b.site) else { continue };
            if (now + u64::from(site.0)).is_multiple_of(TICKS_PER_SECOND) {
                self.aided.late.insert(entity);
            } else {
                self.aid_machine(entity, fields);
            }
        }
    }

    fn aid_machine(&mut self, entity: EntityId, fields: [Option<MachineId>; 2]) {
        self.set_beside(entity, fields);
        let Some(site) = self.building.get(entity).map(|b| b.site) else { return };
        // Of a hand crank the same number says who holds it: no river changes that.
        if let Some(had) = self.factory.water(&self.content, entity).filter(|_| !self.is_crank(entity)) {
            let percent = self.water_at(entity);
            if had != percent {
                self.change(site, SiteChange::Flow { entity, percent });
            }
        }
        let Some((had, gets)) = self.factory.aid(entity).zip(self.earned_by(entity)) else { return };
        if had != gets {
            self.change(site, SiteChange::Aid { entity, speed: gets.speed, force: gets.force });
        }
    }

    /// Beds and animal pens of one team that stand side by side, with room for a path between them, share their
    /// ground from now on. Also in worlds from before they did. Around a bed is room for no more than eight others,
    /// which is as many as it takes.
    fn set_beside(&mut self, entity: EntityId, fields: [Option<MachineId>; 2]) {
        let of = |entity: EntityId| {
            let b = self.building.get(entity)?;
            let Shape::Block { kind: BuildKind::Machine { id }, .. } = b.shape else { return None };
            fields.contains(&Some(id)).then_some((b.team, b.site))
        };
        let Some((own, space)) = of(entity).zip(self.building.solid(entity)) else { return };
        let near = |[x, z]: [i32; 2]| {
            let by = |s: i32| Pos::new(s * x, 0, s * z);
            Box3 { low: space.low.plus(by(-1)), high: space.high.plus(by(1)) }
        };
        // Side by side, and not only corner to corner.
        let around = [[PATH_MM, 0], [0, PATH_MM]].map(|to| self.building.blocks_near(&near(to)));
        let others: BTreeSet<_> =
            around.into_iter().flatten().filter(|e| *e != entity && of(*e) == Some(own)).collect();
        for other in others {
            // Refused for two pens, for what is known already, and where enough stands beside one of them.
            self.change(own.1, SiteChange::Beside { entity, others: vec![other] });
        }
    }

    /// By how much a raid its team went out on makes a machine of this tier faster.
    fn raid_pct(&self, team: TeamId, tier: u8) -> u64 {
        self.hours.raids.speed_pct(&self.hours.rules, team, tier).saturating_sub(100)
    }

    /// What the furnaces of the same team that work close to this machine give it, in percent.
    fn heat_beside(&self, entity: EntityId, from: &Neighbours) -> u64 {
        let Some((space, team)) = self.building.solid(entity).zip(self.building.get(entity).map(|b| b.team)) else {
            return 0;
        };
        let reach = Pos::new(from.reach_mm, from.reach_mm, from.reach_mm);
        let around = Box3 { low: space.low.plus(Pos::new(-reach.x, -reach.y, -reach.z)), high: space.high.plus(reach) };
        let gives = |other: EntityId| {
            let Some(b) = self.building.get(other).filter(|b| b.team == team) else { return false };
            let Shape::Block { kind: BuildKind::Machine { id }, .. } = b.shape else { return false };
            from.kinds.contains(&id) && self.factory.is_at_work(other)
        };
        let hot = self.building.blocks_near(&around).filter(|other| gives(*other));
        u64::from(from.speed_pct) * hot.take(from.most as usize).count() as u64
    }

    /// What the country gives a machine of this kind that stands here, in percent.
    fn good_ground(&self, id: MachineId, at: Pos) -> u64 {
        let country = self.map.country(at.x, at.z);
        let region = self.content.regions.iter().find(|r| Some(r.id.as_str()) == country);
        region.filter(|r| r.favours.contains(&id)).map_or(0, |r| r.speed_pct.into())
    }

    fn earned_by(&self, entity: EntityId) -> Option<Aid> {
        let built = self.building.get(entity)?;
        let Shape::Block { kind: BuildKind::Machine { id }, pos, .. } = built.shape else { return None };
        let view = self.factory.view(&self.content, entity)?;
        let brings_up = self.content.machine(id)?.kind == MachineKind::Extractor;
        let strike = if brings_up { self.clock_help(built.team, Bonus::DeepStrike, pos).into() } else { 0 };
        let heat = self.content.machine(id)?.neighbours.as_ref().map_or(0, |n| self.heat_beside(entity, n));
        let most = |pct: u64| pct.min(Aid::MOST.into()) as u8;
        let driven = self.guilds.drive(entity);
        // The wind asks for no clock and no raid.
        if let Some(high) = &self.content.machine(id)?.high {
            let speed = if pos.y >= high.from_mm { high.speed_pct as u8 } else { 0 };
            return Some(Aid { speed: most(u64::from(speed) + driven), force: 0 });
        }
        let speed = strike + self.raid_pct(built.team, view.shown_tier()) + heat + self.good_ground(id, pos) + driven;
        let force = self.clock_help(built.team, Bonus::LightHour, pos).into();
        Some(Aid { speed: most(speed), force: most(force) })
    }
}
