//! Working a vein by hand with more than a pick. Nothing here empties a vein, and a machine on it never notices.
//!
//! - **Fire and water.** A Fire Stack built against the rock is lit at once. The rock heats until it glows, and cold
//!   water thrown on it then bursts it; too early or too late, and less comes off. A forgotten fire burns out by itself
//!   and cracks only a little.
//! - **The heart of a vein.** Somewhere around each vein lies one rich pocket. A Sounding Stake rings back how far off
//!   it is, so with a few of them it can be found. Then it is empty, and after a while there is another one elsewhere.
//! - **Flood.** A Flood Gate beside a soft vein holds back water and fills by itself. Opened, it washes out the more
//!   the longer it was left alone, far more than in proportion, and then fills again. It is never used up.
//!
//! What comes loose lies there as a parcel of the team. Which veins can be worked and what they give is balance data
//! (`crack_<vein>`, `wash_<vein>`, `pocket_*`, `fire_*`, `flood_*`).

use crate::commands::Who;
use crate::parcels::Parcel;
use crate::World;
use ff_api::{Audience, BuildKind, DepositId, EntityId, Event, Ground, PlayerId, Refusal, TeamId, VeinSign};
use ff_base::{wire_struct, Pos, Rng, STEPS_PER_SECOND};
use ff_building::Shape;
use ff_content::ItemId;
use ff_terrain::VeinWork;
use std::collections::BTreeMap;

/// A stake this close to the heart of a vein has hit it.
const HIT_MM: u64 = 2000;
/// The heart lies this far from the middle of its vein.
const POCKET_MM: [i32; 2] = [4000, 18_000];
/// No higher or lower than this against the middle.
const POCKET_STEEP_MM: u32 = 5000;

wire_struct! {
    /// Everything that is going on at the veins. Without any, a save says nothing of it.
    #[derive(Default)]
    pub struct Veins {
        /// When each burning stack was lit and each gate began to fill, and by whom.
        pub fires: BTreeMap<EntityId, (u64, PlayerId)>,
        /// When each new stake answers, and whose it is.
        pub stakes: BTreeMap<EntityId, (u64, PlayerId)>,
        /// How many hearts of a vein were found, and from when on there is the next one.
        pub found: BTreeMap<DepositId, (u32, u64)>,
    }
}

impl Veins {
    pub(crate) fn is_quiet(&self) -> bool {
        *self == Self::default()
    }
}

impl World {
    /// Whether a thing that works a vein may stand here. All else may.
    pub(crate) fn may_work_vein(&self, team: TeamId, kind: &BuildKind, pos: Pos) -> Result<(), Refusal> {
        let Some(work) = VeinWork::of(&self.content, kind) else { return Ok(()) };
        self.map.vein_to_work(&self.content, work, pos).ok_or(Refusal::NotPossibleHere {})?;
        let same = |id: &&EntityId| {
            let own = self.building.get(**id).is_some_and(|b| b.team == team);
            own && self.works(**id) == Some(work)
        };
        let most = match work {
            VeinWork::Fire => self.number("fire_most", 3),
            VeinWork::Flood => self.number("flood_most", 4),
            VeinWork::Stake => u64::MAX,
        };
        if self.veins.fires.keys().filter(same).count() as u64 >= most {
            return Err(Refusal::NoRoom {});
        }
        Ok(())
    }

    /// Something has just been built.
    pub(crate) fn begin_at_vein(&mut self, entity: EntityId, who: Who, kind: &BuildKind) {
        match VeinWork::of(&self.content, kind) {
            Some(VeinWork::Fire) => {
                self.veins.fires.insert(entity, (self.step, who.id));
                self.tell_vein(who.team, entity, VeinSign::Lit {});
                self.sparks_fly(entity, who.id);
            }
            Some(VeinWork::Stake) => {
                let answers = self.step + self.number("stake_seconds", 2) * STEPS_PER_SECOND;
                self.veins.stakes.insert(entity, (answers, who.id));
            }
            Some(VeinWork::Flood) => {
                self.veins.fires.insert(entity, (self.step, who.id));
            }
            None => {}
        }
    }

    /// Cold water on hot rock.
    pub(crate) fn quench(&mut self, who: Who, fire: EntityId) -> Result<(), Refusal> {
        let (lit, _) = *self.veins.fires.get(&fire).ok_or(Refusal::NoSuchThing {})?;
        let built = self.building.get(fire).ok_or(Refusal::NoSuchThing {})?;
        if built.team != who.team {
            return Err(Refusal::NotYours {});
        }
        self.within_grasp(who, fire)?;
        self.may_leave_goods(who.team)?;
        if self.works(fire) != Some(VeinWork::Fire) {
            return Err(Refusal::Invalid {});
        }
        // Cold rock doesn't crack at all: the water stays in the bucket.
        if 2 * self.burnt(lit) < self.number("fire_heats_seconds", 45) {
            return Err(Refusal::Busy {});
        }
        let pct = match self.heat(lit) {
            Heat::Glows => 100,
            Heat::Heats | Heat::Cools | Heat::Out => self.number("fire_mistimed_pct", 40),
        };
        self.crack(fire, who.id, pct);
        Ok(())
    }

    fn works(&self, entity: EntityId) -> Option<VeinWork> {
        match &self.building.get(entity)?.shape {
            Shape::Block { kind, .. } => VeinWork::of(&self.content, kind),
            Shape::Line { .. } => None,
        }
    }

    /// Opens an own Flood Gate: the water takes along what it can, and the gate begins to fill anew.
    pub(crate) fn flood(&mut self, who: Who, gate: EntityId) -> Result<(), Refusal> {
        if self.works(gate) != Some(VeinWork::Flood) {
            return Err(Refusal::NoSuchThing {});
        }
        let (since, _) = *self.veins.fires.get(&gate).ok_or(Refusal::NoSuchThing {})?;
        let (team, pos, vein) = self.at_vein(gate).ok_or(Refusal::NoSuchThing {})?;
        if team != who.team {
            return Err(Refusal::NotYours {});
        }
        self.within_grasp(who, gate)?;
        let full = self.number("flood_fills_seconds", 240).max(1);
        let held = self.burnt(since).min(full);
        // A trickle washes nothing out.
        if 4 * held < full {
            return Err(Refusal::Busy {});
        }
        if self.raids().parts_locked(who.team) {
            return Err(Refusal::Busy {});
        }
        let (item, most) = self.gives(vein, VeinWork::Flood);
        let amount = (u128::from(most) * u128::from(held).pow(2) / u128::from(full).pow(2)).max(1) as u32;
        self.lay_down(team, pos, BTreeMap::from([(item, amount)]))?;
        self.veins.fires.insert(gate, (self.step, who.id));
        self.tell_vein(team, gate, VeinSign::Flooded { item, amount });
        Ok(())
    }

    /// Once a second: fires go on, and stakes answer.
    pub(crate) fn work_veins(&mut self) {
        if !self.step.is_multiple_of(STEPS_PER_SECOND) || self.veins.fires.is_empty() && self.veins.stakes.is_empty() {
            return;
        }
        let building = &self.building;
        self.veins.fires.retain(|id, _| building.get(*id).is_some());
        self.veins.stakes.retain(|id, _| building.get(*id).is_some());
        for (fire, (lit, by)) in self.veins.fires.clone() {
            let Some((team, site)) = self.building.get(fire).map(|b| (b.team, b.site)) else { continue };
            if self.works(fire) == Some(VeinWork::Flood) {
                if self.burnt(lit) == self.number("flood_fills_seconds", 240) {
                    self.tell_vein(team, fire, VeinSign::Full {});
                }
                continue;
            }
            let (before, now) = (self.heat(lit + STEPS_PER_SECOND), self.heat(lit));
            match now {
                // Around a raid everything stays as it is: what raiders broke has to be there until the raid is over.
                Heat::Out if self.raids().parts_locked(team) || self.may_change_walls(team, site).is_err() => {}
                Heat::Out => self.crack(fire, by, self.number("fire_alone_pct", 15)),
                Heat::Glows if before != now => self.tell_vein(team, fire, VeinSign::Glows {}),
                Heat::Cools if before != now => self.tell_vein(team, fire, VeinSign::Cools {}),
                _ => {}
            }
        }
        let due: Vec<(EntityId, PlayerId)> =
            self.veins.stakes.iter().filter(|(_, s)| s.0 <= self.step).map(|(id, s)| (*id, s.1)).collect();
        for (stake, by) in due {
            self.veins.stakes.remove(&stake);
            self.sound(stake, by);
        }
    }

    /// For how many seconds.
    fn burnt(&self, lit: u64) -> u64 {
        self.step.saturating_sub(lit) / STEPS_PER_SECOND
    }

    fn heat(&self, lit: u64) -> Heat {
        let heats = self.number("fire_heats_seconds", 45);
        let glows = heats + self.number("fire_glows_seconds", 20);
        match self.burnt(lit) {
            n if n < heats => Heat::Heats,
            n if n < glows => Heat::Glows,
            n if n < glows + self.number("fire_cools_seconds", 40) => Heat::Cools,
            _ => Heat::Out,
        }
    }

    /// The stack is used up, and so much of what the vein can give in one go comes loose.
    fn crack(&mut self, fire: EntityId, by: PlayerId, pct: u64) {
        self.veins.fires.remove(&fire);
        let Some((team, pos, vein)) = self.at_vein(fire) else { return };
        let (item, most) = self.gives(vein, VeinWork::Fire);
        let amount = (most * pct / 100).max(1) as u32;
        self.use_up(fire, by);
        // Without room for one more parcel it is lost, which can only happen to a fire nobody looks after.
        if self.lay_down(team, pos, BTreeMap::from([(item, amount)])).is_ok() {
            self.tell_vein(team, fire, VeinSign::Cracked { item, amount });
        }
    }

    fn sound(&mut self, stake: EntityId, by: PlayerId) {
        let Some((team, pos, vein)) = self.at_vein(stake) else { return };
        let (count, from) = self.veins.found.get(&vein).copied().unwrap_or_default();
        if from > self.step {
            return self.tell_vein(team, stake, VeinSign::Silent {});
        }
        let far = Pos { y: pos.y, ..self.heart(vein, count) }.distance(pos);
        if far > self.far(HIT_MM) {
            return self.tell_vein(team, stake, VeinSign::Rings { metres: (far / self.far(1000)).min(255) as u8 });
        }
        let (item, most) = self.gives(vein, VeinWork::Fire);
        let amount = (most * self.number("pocket_pct", 250) / 100).max(1) as u32;
        let mut goods = BTreeMap::from([(item, amount)]);
        // Every so often something lies in it that nobody dug for.
        if count.saturating_add(1).is_multiple_of(self.number("pocket_every", 3).max(1) as u32) {
            for (id, n) in self.content.balance.iter().filter_map(|(k, n)| Some((k.strip_prefix("pocket_with_")?, n))) {
                if let Some(item) = self.content.find_item(id).filter(|_| *n > 0) {
                    *goods.entry(item).or_default() += (*n).min(10_000) as u32;
                }
            }
        }
        if self.may_leave_goods(team).is_err() || self.lay_down(team, pos, goods).is_err() {
            // It stays where it is until there is room for what it holds.
            return self.tell_vein(team, stake, VeinSign::Rings { metres: 0 });
        }
        let next = self.step + self.number("pocket_rests_minutes", 20) * 60 * STEPS_PER_SECOND;
        self.veins.found.insert(vein, (count.saturating_add(1), next));
        self.use_up(stake, by);
        self.tell_vein(team, stake, VeinSign::Heart { item, amount });
    }

    /// Where the next rich pocket of a vein lies: the same for everybody, and on dry ground one can walk to.
    pub fn heart(&self, vein: DepositId, count: u32) -> Pos {
        let Some(middle) = self.map.deposit(vein).map(|d| d.pos) else { return Pos::default() };
        let mut rng = Rng::new(self.seed, &format!("heart {} {count}", vein.0));
        let [near, far] = POCKET_MM.map(|mm| self.far(mm));
        for _ in 0..40 {
            let [x, z] = [0; 2].map(|_| rng.below(2 * far as u64 + 1) as i32 - far);
            let off = Pos::new(x, 0, z).distance(Pos::default()) as i32;
            let (x, z) = (middle.x + x, middle.z + z);
            let y = self.map.height(x, z);
            let dry = self.map.land().water(x, z).is_none_or(|w| w < y);
            if (near..=far).contains(&off) && dry && y.abs_diff(middle.y) <= self.far(POCKET_STEEP_MM) {
                return Pos::new(x, y, z);
            }
        }
        middle
    }

    /// How many hearts of this vein have been found.
    pub fn hearts_found(&self, vein: DepositId) -> u32 {
        self.veins.found.get(&vein).map_or(0, |f| f.0)
    }

    fn at_vein(&self, entity: EntityId) -> Option<(TeamId, Pos, DepositId)> {
        let built = self.building.get(entity)?;
        let Shape::Block { pos, .. } = built.shape else { return None };
        Some((built.team, pos, self.map.vein_to_work(&self.content, self.works(entity)?, pos)?))
    }

    /// What one good fire or a full gate gets out of a vein: more where it is rich.
    fn gives(&self, vein: DepositId, work: VeinWork) -> (ItemId, u64) {
        let place = self.map.deposit(vein);
        let resource = place.and_then(|d| self.content.resource(d.resource));
        let rich = place.map_or(100, |d| u64::from(d.purity_pct));
        resource.map_or((ItemId(0), 1), |r| (r.item, self.number(&work.number(&r.id), 1) * rich / 100))
    }

    /// It is gone, and nothing of it comes back. What it cost was counted when it was built.
    fn use_up(&mut self, entity: EntityId, by: PlayerId) {
        let content = std::sync::Arc::clone(&self.content);
        let Some((site, pos)) = self.building.get(entity).and_then(|b| match b.shape {
            Shape::Block { pos, .. } => Some((b.site, pos)),
            Shape::Line { .. } => None,
        }) else {
            return;
        };
        self.building.remove(&content, entity);
        self.sites.remove(entity, site);
        self.events.push((Audience::Place { pos }, Event::Removed { entity, site, by }));
        self.drop_parcels();
    }

    /// From signing up for a raid hour on, nothing may be put where raiders can't get at it.
    pub(crate) fn may_leave_goods(&self, team: TeamId) -> Result<(), Refusal> {
        if self.raids().parts_locked(team) {
            return Err(Refusal::Busy {});
        }
        self.room_for_parcel(team).map(|_| ())
    }

    /// New goods from the land.
    fn lay_down(&mut self, team: TeamId, pos: Pos, items: BTreeMap<ItemId, u32>) -> Result<(), Refusal> {
        if self.lies_at(team, pos, &items).is_none() {
            self.room_for_parcel(team)?;
        }
        let goods: Vec<_> = items.iter().map(|(i, n)| (*i, *n)).collect();
        self.count(|b| &mut b.gathered, &goods);
        self.lay_there(team, pos, items);
        Ok(())
    }

    /// The own parcel in this place, if it can take these too.
    pub(crate) fn lies_at(&self, team: TeamId, pos: Pos, more: &BTreeMap<ItemId, u32>) -> Option<EntityId> {
        let fits = |p: &Parcel| more.iter().all(|(i, n)| p.items.get(i).is_none_or(|m| m.checked_add(*n).is_some()));
        let here = |p: &Parcel| p.team == team && (p.pos.x, p.pos.z) == (pos.x, pos.z) && fits(p);
        self.parcels.iter().find(|(_, p)| here(p)).map(|(id, _)| *id)
    }

    /// Puts goods with what already lies in this place, or into a new parcel. There has to be room for one.
    pub(crate) fn lay_there(&mut self, team: TeamId, pos: Pos, items: BTreeMap<ItemId, u32>) {
        if let Some(parcel) = self.lies_at(team, pos, &items).and_then(|id| self.parcels.get_mut(&id)) {
            items.into_iter().for_each(|(item, n)| *parcel.items.entry(item).or_default() += n);
        } else if let Ok((id, next)) = self.room_for_parcel(team) {
            self.next_entity = next;
            self.parcels.insert(id, Parcel { team, pos, items });
        }
    }

    pub(crate) fn tell_vein(&mut self, team: TeamId, entity: EntityId, sign: VeinSign) {
        self.events.push((Audience::Team { team }, Event::Vein { entity, sign }));
    }

    /// After loading: no time may lie further off than anything waits. What no longer stands is forgotten with the
    /// next second, as it would have been without a save.
    pub(crate) fn veins_fit(&mut self) -> bool {
        let map = &self.map;
        self.veins.found.retain(|id, _| map.deposit(*id).is_some());
        let late = self.step + 24 * 3600 * STEPS_PER_SECOND;
        self.veins.fires.values().all(|(lit, _)| *lit <= self.step)
            && self
                .veins
                .stakes
                .values()
                .map(|s| &s.0)
                .chain(self.veins.found.values().map(|f| &f.1))
                .all(|at| *at <= late)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Heat {
    Heats,
    Glows,
    Cools,
    Out,
}
