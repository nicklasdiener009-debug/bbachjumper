//! Mill Dams. A dam holds a part of its river back: the water wheels in its pond turn harder, and every wheel
//! further down gets less, the owner's too. Its team sets how much; a neighbour who loses water may force it open,
//! and raiders may break it. Which water a wheel stands in is looked for only when a dam or a wheel comes or goes,
//! and is not saved: it follows from the land and from where they stand.

use crate::commands::Who;
use crate::World;
use ff_api::{Audience, BuildKind, DamSign, EntityId, Event, Refusal, TeamId, MILL_DAM, SLUICE_STEP};
use ff_base::{wire_struct, Pos, STEPS_PER_SECOND};
use ff_building::{Kind, Shape};
use ff_content::{MachineId, Source, StructureId};
use ff_terrain::Map;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

wire_struct! {
    /// A sluice that is not as new ones are.
    #[derive(Copy, Default)]
    pub struct Sluiced {
        pub held: u8,
        /// Forced open: until this step its team cannot close it again.
        pub forced_until: u64,
    }
}

wire_struct! {
    /// What is saved of the dams.
    #[derive(Default)]
    pub struct Dams {
        pub set: BTreeMap<EntityId, Sluiced>,
        /// Wheels of which their team was told that they lose much to the dam of another.
        pub parched: BTreeSet<EntityId>,
    }
}

impl Dams {
    pub(crate) fn is_empty(&self) -> bool {
        self.set.is_empty() && self.parched.is_empty()
    }

    pub(crate) fn forget(&mut self, entity: EntityId) {
        self.set.remove(&entity);
        self.parched.remove(&entity);
    }
}

/// Where the water of each dam goes, and which water each wheel stands in. Not part of the state.
#[derive(Clone, Default)]
pub(crate) struct Waters {
    dams: BTreeMap<EntityId, Arc<Reach>>,
    wheels: BTreeMap<EntityId, Spot>,
}

#[derive(Debug)]
struct Reach {
    pos: Pos,
    level: i32,
    fall: u64,
    /// The points of the water down the river, each with how far it is, and up it in the pond.
    below: BTreeMap<(i32, i32), u64>,
    above: BTreeMap<(i32, i32), u64>,
}

#[derive(Clone, Copy)]
struct Spot {
    pos: Pos,
    /// `None`: in no river.
    water: Option<((i32, i32), i32, u64)>,
}

/// What a dam does to a wheel, in percent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Touch {
    /// It holds this much of the wheel's water back.
    Takes(u8),
    /// The wheel stands in its pond and gains this much.
    Helps(u8),
}

/// One dam, as the players near it learn of it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DamView {
    pub dam: EntityId,
    pub team: TeamId,
    pub pos: Pos,
    pub held: u8,
    /// The step until which its team cannot close it again, 0 when it can.
    pub forced_until: u64,
}

impl World {
    pub(crate) fn structure_of(&self, name: &str) -> Option<StructureId> {
        self.content.structures.iter().position(|s| s.id == name).map(|n| StructureId(n as u16))
    }

    fn standing_dams(&self) -> impl Iterator<Item = (EntityId, TeamId, Pos)> + '_ {
        let kind = self.structure_of(MILL_DAM).map(Kind::Structure);
        self.standing(kind.into_iter()).filter_map(|(id, b)| match b.shape {
            Shape::Block { pos, .. } => Some((id, b.team, pos)),
            _ => None,
        })
    }

    pub(crate) fn water_wheels(&self) -> Vec<(EntityId, TeamId, Pos)> {
        let turned = self.content.machines.iter().zip(0..).filter(|(m, _)| m.source == Some(Source::Water));
        let kinds = turned.map(|(_, n)| Kind::Machine(MachineId(n)));
        self.standing(kinds)
            .filter_map(|(id, b)| match b.shape {
                Shape::Block { pos, .. } => Some((id, b.team, pos)),
                _ => None,
            })
            .collect()
    }

    /// Looks for the water of the dams and wheels that are new, and forgets what is gone.
    pub(crate) fn look_at_waters(&mut self) {
        let dams: BTreeMap<EntityId, Pos> = self.standing_dams().map(|(id, _, pos)| (id, pos)).collect();
        if dams.is_empty() {
            self.waters = Waters::default();
            return;
        }
        let wheels: BTreeMap<EntityId, Pos> = self.water_wheels().into_iter().map(|(id, _, pos)| (id, pos)).collect();
        let metres = |name: &str, else_| self.number(name, else_) * 1000;
        let (down, pond) = (metres("dam_reach_metres", 2500), metres("dam_pond_metres", 250));
        let mut waters = std::mem::take(&mut self.waters);
        waters.dams.retain(|id, r| dams.get(id) == Some(&r.pos));
        for (&id, &pos) in &dams {
            waters.dams.entry(id).or_insert_with(|| {
                let (level, fall) = self.map.water_fall(pos).unwrap_or((i32::MIN, u64::MAX));
                let below = self.map.water_along(pos, down, false);
                let above = self.map.water_along(pos, pond, true);
                Arc::new(Reach { pos, level, fall, below, above })
            });
        }
        waters.wheels.retain(|id, s| wheels.get(id) == Some(&s.pos));
        for (&id, &pos) in &wheels {
            waters.wheels.entry(id).or_insert_with(|| {
                let water = self.map.water_beside(pos).zip(self.map.water_fall(pos));
                Spot { pos, water: water.map(|(point, (level, fall))| (point, level, fall)) }
            });
        }
        self.waters = waters;
    }

    /// How much this dam holds back now. A broken one holds nothing.
    pub fn dam_holds(&self, dam: EntityId) -> u8 {
        if self.building.is_broken(dam) {
            return 0;
        }
        self.dams.set.get(&dam).map_or(0, |s| s.held)
    }

    fn touch(&self, dam: &Reach, held: u8, wheel: &Spot) -> Option<Touch> {
        let (point, level, fall) = wheel.water?;
        let held = u64::from(held);
        // On water of one level, what has more of it left to run before it gets lower is upstream.
        let above = if Map::same_level(level, dam.level) { fall >= dam.fall } else { level > dam.level };
        let pct = if above {
            dam.above.get(&point)?;
            held * self.number("dam_pond_gain_pct", 60) / 100
        } else {
            let reach = (self.number("dam_reach_metres", 2500) * 1000).max(1);
            held * reach.saturating_sub(*dam.below.get(&point)?) / reach
        };
        let pct = u8::try_from(pct.min(100)).unwrap_or(100);
        (pct > 0).then_some(if above { Touch::Helps(pct) } else { Touch::Takes(pct) })
    }

    /// The dams that change what the river gives this wheel, each with its team.
    pub fn dams_on(&self, wheel: EntityId) -> Vec<(EntityId, TeamId, Touch)> {
        let Some(spot) = self.waters.wheels.get(&wheel) else { return vec![] };
        let on = |(&dam, reach): (&EntityId, &Arc<Reach>)| {
            let held = self.dam_holds(dam);
            let touch = (held > 0).then(|| self.touch(reach, held, spot)).flatten()?;
            Some((dam, self.building.get(dam)?.team, touch))
        };
        self.waters.dams.iter().filter_map(on).collect()
    }

    /// How much of its own river this wheel has, in percent: less what each dam above it takes, and more in the
    /// pond of one.
    pub fn water_at(&self, wheel: EntityId) -> u8 {
        let (mut left, mut gain) = (10_000u64, 0);
        for (_, _, touch) in self.dams_on(wheel) {
            match touch {
                Touch::Takes(pct) => left = left * u64::from(100 - pct) / 100,
                Touch::Helps(pct) => gain = gain.max(u64::from(pct)),
            }
        }
        let of_dams = left * (100 + gain) / 10_000;
        let now = of_dams * self.river_pct() / 100;
        u8::try_from(now).unwrap_or(u8::MAX).min(ff_factory::MOST_WATER)
    }

    /// How high the rivers run now. An expedition has still water.
    pub fn river(&self) -> ff_weather::River {
        if self.expedition.is_some() {
            return ff_weather::River::Normal;
        }
        let dry = self.content.season_look(self.tick())[0] >= 500;
        self.hour.turned.river(self.tick(), dry)
    }

    /// What the rivers give every wheel, in percent of the usual. Never nothing.
    fn river_pct(&self) -> u64 {
        match self.river() {
            ff_weather::River::Normal => 100,
            ff_weather::River::Low => self.number("river_low_pct", 75).clamp(10, 100),
            ff_weather::River::High => self.number("river_high_pct", 115).clamp(100, 150),
        }
    }

    /// The wheels of this team that a dam touches, how much of its river each has, and by which dams.
    #[allow(clippy::type_complexity)]
    pub fn touched_wheels(&self, team: TeamId) -> Vec<(EntityId, u8, Vec<(EntityId, TeamId, Touch)>)> {
        let wheels = self.water_wheels().into_iter().filter(|w| w.1 == team);
        let touched = |(wheel, _, _): (EntityId, TeamId, Pos)| {
            let on = self.dams_on(wheel);
            (!on.is_empty()).then(|| (wheel, self.water_at(wheel), on))
        };
        wheels.filter_map(touched).collect()
    }

    /// All dams as they are, the broken ones too.
    pub fn dam_views(&self) -> Vec<DamView> {
        let view = |(dam, team, pos)| {
            let forced_until = self.dams.set.get(&dam).map_or(0, |s| s.forced_until);
            let held = self.dams.set.get(&dam).map_or(0, |s| s.held);
            let forced_until = if forced_until > self.step { forced_until } else { 0 };
            DamView { dam, team, pos, held, forced_until }
        };
        self.standing_dams().map(view).collect()
    }

    /// Sets the sluice of a dam: see `PlayerCommand::Sluice`.
    pub(crate) fn set_sluice(&mut self, who: Who, dam: EntityId, held: u8) -> Result<(), Refusal> {
        let built = self.building.get(dam).ok_or(Refusal::NoSuchThing {})?;
        let (team, site) = (built.team, built.site);
        let Shape::Block { kind: BuildKind::Structure { id }, .. } = built.shape else {
            return Err(Refusal::NoSuchThing {});
        };
        if self.structure_of(MILL_DAM) != Some(id) {
            return Err(Refusal::NoSuchThing {});
        }
        self.within_grasp(who, dam)?;
        if u64::from(held) > self.number("dam_most_pct", 75) || !held.is_multiple_of(SLUICE_STEP) {
            return Err(Refusal::Invalid {});
        }
        if self.building.is_broken(dam) {
            return Err(Refusal::NotPossibleHere {});
        }
        let mut now = self.dams.set.get(&dam).copied().unwrap_or_default();
        if now.held == held {
            return Err(Refusal::Invalid {});
        }
        if who.team == team {
            if held > now.held {
                if now.forced_until > self.step {
                    return Err(Refusal::Busy {});
                }
                // While its team or its land is raided it is not closed any further.
                self.may_change_walls(team, site)?;
            }
            now.held = held;
            self.tell_team(team, Event::Dam { dam, owner: team, sign: DamSign::Set { held } });
        } else {
            if held != 0 {
                return Err(Refusal::NotYours {});
            }
            self.look_at_waters();
            let takes = |wheel| self.dams_on(wheel).iter().any(|t| t.0 == dam && matches!(t.2, Touch::Takes(_)));
            if !self.water_wheels().into_iter().any(|(wheel, of, _)| of == who.team && takes(wheel)) {
                return Err(Refusal::NotPossibleHere {});
            }
            let minutes = self.number("dam_forced_minutes", 10);
            now = Sluiced { held: 0, forced_until: self.step + minutes * 60 * STEPS_PER_SECOND };
            let sign = DamSign::Forced { by: who.team };
            for told in [team, who.team] {
                self.tell_team(told, Event::Dam { dam, owner: team, sign });
            }
        }
        self.dams.set.insert(dam, now);
        Ok(())
    }

    /// Raiders have broken this wall. A dam among them lets its water go.
    pub(crate) fn dam_broken(&mut self, wall: EntityId, owner: TeamId, raiders: TeamId) {
        if self.standing_dams().any(|(id, ..)| id == wall) {
            for told in [owner, raiders] {
                self.events
                    .push((Audience::Team { team: told }, Event::Dam { dam: wall, owner, sign: DamSign::Broken {} }));
            }
        }
    }

    /// Once a second: a team learns when a wheel of theirs begins to lose more than a tenth to others' dams.
    pub(crate) fn tell_the_parched(&mut self) {
        let step = self.step;
        self.dams.set.retain(|_, s| s.held > 0 || s.forced_until > step);
        let mut told = BTreeSet::new();
        for (wheel, team, _) in self.water_wheels() {
            let (mut left, mut most) = (10_000u64, None);
            for (dam, owner, touch) in self.dams_on(wheel) {
                let Touch::Takes(pct) = touch else { continue };
                if owner != team {
                    left = left * u64::from(100 - pct) / 100;
                    most = most.max(Some((pct, dam, owner)));
                }
            }
            let lost = 100 - (left.div_ceil(100) as u8);
            match most.filter(|_| lost > 10) {
                Some((_, dam, owner)) => {
                    if self.dams.parched.insert(wheel) && told.insert((team, owner)) {
                        self.tell_team(team, Event::Dam { dam, owner, sign: DamSign::Drier { lost } });
                    }
                }
                None => _ = self.dams.parched.remove(&wheel),
            }
        }
    }

    /// Whether another dam stands, or is being raised, so near that none may come here. `but`: the outline that
    /// this one was.
    pub(crate) fn dam_too_near(&self, kind: &BuildKind, at: Pos, but: Option<EntityId>) -> bool {
        let dam =
            |kind: &BuildKind| matches!(kind, BuildKind::Structure { id } if self.structure_of(MILL_DAM) == Some(*id));
        if !dam(kind) {
            return false;
        }
        let apart = self.number("dam_apart_metres", 60) * 1000;
        let near = |p: Pos| Pos { y: at.y, ..p }.distance(at) < apart;
        self.standing_dams().any(|(.., pos)| near(pos))
            || self.outlines.iter().any(|(id, o)| Some(*id) != but && dam(&o.kind) && near(o.pos))
    }

    pub(crate) fn dams_fit(&self) -> bool {
        let dams: BTreeSet<EntityId> = self.standing_dams().map(|(id, ..)| id).collect();
        let latest = self.step.saturating_add(24 * 3600 * STEPS_PER_SECOND);
        let fits = |(id, s): (&EntityId, &Sluiced)| dams.contains(id) && s.held <= 100 && s.forced_until <= latest;
        self.dams.set.iter().all(fits) && self.dams.parched.iter().all(|w| self.building.get(*w).is_some())
    }
}
