//! Raising machines and houses. With all its goods in the bag it stands at once, and the picture shows it building itself.
//! Without them placing sets out its outline, which costs nothing and stands in nobody's way. Everybody of the team can
//! then fit what they have of it with one press, and with the last goods it stands.
//!
//! Only the largest machines are heavy: they are heaved up, unless a Raising Crane near by lifts them at once. One player
//! alone can always do it; a horse or hand cart beside it and above all a second player make each heave count for more.
//!
//! An outline is nothing built: it holds goods like a parcel. All rules of placing are asked twice, when it is set out
//! and with the last blow, so whatever changed in between is seen. Numbers: `raise_*` in the balance data.

use crate::commands::{Going, Who, HAND_REACH_MM};
use crate::{LoadError, World};
use ff_api::{Audience, BuildKind, EntityId, Event, Help, QuarterTurn, RaiseSign, Refusal, Stack, TeamId};
use ff_base::{wire_struct, Pos};
use ff_building::{is_heavy, is_raised, outline_space, outlines_clash, still_missing, Shape};
use ff_content::{Amounts, ItemId, TransportKind};
use std::collections::BTreeMap;

/// The structure that copies what stands.
const CRANE: &str = "raising_crane";

wire_struct! {
    /// Something that is being raised.
    pub struct Outline {
        pub team: TeamId,
        pub kind: BuildKind,
        /// The middle of its floor.
        pub pos: Pos,
        pub turn: QuarterTurn,
        /// The goods that have been fitted, never 0 of something.
        pub fitted: BTreeMap<ItemId, u32>,
        /// Blows since everything is fitted.
        pub blows: u8,
    }
}

impl World {
    /// What is being raised, by the id that it keeps when it stands.
    pub fn outlines(&self) -> &BTreeMap<EntityId, Outline> {
        &self.outlines
    }

    /// Whether placing this only sets out an outline: what can't be paid yet, or what is too heavy without a crane.
    pub(crate) fn is_raised(
        &self,
        who: Who,
        kind: &BuildKind,
        pos: Pos,
        turn: u8,
        cost: &Amounts,
    ) -> Result<bool, Refusal> {
        if self.number("raise_by_hand", 0) == 0 || !is_raised(&self.content, kind) {
            return Ok(false);
        }
        let new = (kind, pos, turn);
        let clash = |o: &Outline| outlines_clash(&self.content, new, (&o.kind, o.pos, o.turn.get()));
        if self.outlines.values().any(|o| o.team == who.team && clash(o)) {
            return Err(Refusal::Blocked {});
        }
        let paid = self.players.get(who.id).is_some_and(|p| cost.iter().all(|(item, n)| p.bag.count(*item) >= *n));
        Ok(!paid || self.is_heavy(kind) && self.cranes_near(who.team, pos).next().is_none())
    }

    /// Whether it has to be heaved up by hand.
    fn is_heavy(&self, kind: &BuildKind) -> bool {
        self.number("raise_heaves", 0) > self.number("raise_blows_machine", 1)
            && is_heavy(&self.content, kind, self.number("raise_heavy_m3", 3000))
    }

    /// Where the cranes of this team stand that reach this place.
    fn cranes_near(&self, team: TeamId, at: Pos) -> impl Iterator<Item = Pos> + '_ {
        let reach = self.number("raise_crane_metres", 60) * 1000;
        let is_crane = |kind: &BuildKind| match kind {
            BuildKind::Structure { id } => self.content.structure(*id).is_some_and(|s| s.id == CRANE),
            _ => false,
        };
        self.building.all().filter(move |(_, b)| b.team == team).filter_map(move |(entity, built)| {
            let Shape::Block { kind, pos, .. } = &built.shape else { return None };
            (is_crane(kind) && pos.within(at, reach) && !self.building.is_broken(entity)).then_some(*pos)
        })
    }

    /// What lifts along at something heavy, and for how many heaves one counts with it.
    fn help_at(&self, who: Who, kind: &BuildKind, pos: Pos, turn: u8) -> (Help, u64) {
        let Some(space) = outline_space(&self.content, kind, pos, turn) else { return (Help::Nobody {}, 1) };
        let mates: Vec<(Pos, u64)> = (self.players.all())
            .filter(|(id, p)| *id != who.id && p.team == who.team && p.here && !p.put_away)
            .filter(|(id, _)| !self.fights.has_fallen(*id) && !self.fights.is_armed(*id))
            .map(|(id, p)| (p.pos, self.arm(id, HAND_REACH_MM)))
            .collect();
        let beside = mates.iter().any(|(m, arm)| space.distance(*m) <= *arm);
        let cranes: Vec<Pos> = self.cranes_near(who.team, pos).collect();
        let worked = cranes.iter().any(|c| mates.iter().any(|(m, arm)| c.within(*m, *arm)));
        let pulls = |id| {
            let kind = self.content.transport(id).map(|t| t.kind);
            matches!(kind, Some(TransportKind::Mount | TransportKind::HandCart))
        };
        let far = self.length("raise_beast_mm", 0);
        let beast = || {
            let mut own = self.animals.all().filter(|(_, m)| m.team == who.team && pulls(m.kind));
            own.any(|(_, m)| space.distance(m.pos) <= far)
        };
        let (help, number) = match (cranes.is_empty(), beside || worked) {
            (false, true) => (Help::CraneAndMate {}, "raise_pull_crane_mates"),
            (true, true) => (Help::Mate {}, "raise_pull_mates"),
            (false, false) => (Help::Crane {}, "raise_pull_crane"),
            (true, false) if beast() => (Help::Beast {}, "raise_pull_beast"),
            (true, false) => return (Help::Nobody {}, 1),
        };
        (help, self.number(number, 1).max(1))
    }

    pub(crate) fn set_out(&mut self, who: Who, kind: &BuildKind, pos: Pos, turn: u8) -> Result<(), Refusal> {
        let own = self.outlines.values().filter(|o| o.team == who.team);
        if own.count() as u64 >= self.number("raise_most", 100) {
            return Err(Refusal::NoRoom {});
        }
        let (entity, next) = self.new_entity()?;
        self.next_entity = next;
        let turn = QuarterTurn::new(turn);
        let new = Outline { team: who.team, kind: kind.clone(), pos, turn, fitted: BTreeMap::new(), blows: 0 };
        self.outlines.insert(entity, new);
        self.tell_raised(who.team, entity, pos, RaiseSign::SetOut {});
        Ok(())
    }

    /// The next step at an outline: all goods for it that the bag has go in; and with everything in, a blow of the hammer,
    /// or a heave at something heavy. What stands with one blow, or hangs on a crane, stands with its last goods. With the last one it stands.
    pub(crate) fn raise_outline(&mut self, who: Who, entity: EntityId) -> Result<(), Refusal> {
        let outline = self.near_outline(who, entity, HAND_REACH_MM)?;
        let (pos, turn, kind) = (outline.pos, outline.turn.get(), outline.kind.clone());
        let done = outline.blows;
        let site = self.map.site_at(pos.x, pos.z);
        if matches!(kind, BuildKind::Structure { .. }) {
            self.may_change_walls(who.team, site)?;
        }
        let heavy = self.is_heavy(&kind);
        let mut needed = match kind {
            BuildKind::Machine { .. } => self.number("raise_blows_machine", 1),
            _ => self.number("raise_blows_piece", 1),
        };
        let missing = still_missing(&self.content, &kind, &outline.fitted);
        if !missing.is_empty() {
            let bag = &self.players.get(who.id).ok_or(Refusal::NotInGame {})?.bag;
            let has = missing.iter().map(|(item, n)| (*item, bag.count(*item).min(*n)));
            let has: Amounts = has.filter(|(_, n)| *n > 0).collect();
            if has.is_empty() {
                return Err(Refusal::NotEnoughItems {});
            }
            let bag = self.bag_with(who, |bag| bag.take(&has))?;
            self.set_bag(who, bag);
            for &(item, amount) in &has {
                if let Some(outline) = self.outlines.get_mut(&entity) {
                    *outline.fitted.entry(item).or_default() += amount;
                }
                self.tell_raised(who.team, entity, pos, RaiseSign::Fitted { item, amount });
            }
            let lifted = !heavy || self.cranes_near(who.team, pos).next().is_some();
            if has == missing && lifted && needed <= 1 {
                // Where it can't stand just now, the goods stay in it and the next press says why.
                let _ = self.build_block(who, &kind, pos, turn, Some(entity));
            }
            return Ok(());
        }
        let help = heavy.then(|| self.help_at(who, &kind, pos, turn));
        if help.is_some() {
            needed = (self.number("raise_heaves", 0) * 100).div_ceil(self.knack(who.id).lift_pct.max(1).into()).max(1);
        }
        let blows = done.saturating_add(help.map_or(1, |(_, counts)| counts.min(255) as u8));
        if u64::from(blows) >= needed {
            return self.build_block(who, &kind, pos, turn, Some(entity));
        }
        if let Some(outline) = self.outlines.get_mut(&entity) {
            outline.blows = blows;
        }
        let left = needed.saturating_sub(blows.into()) as u8;
        let sign = match help {
            Some((help, _)) => RaiseSign::Heaved { left, help },
            None => RaiseSign::Hammered { left },
        };
        self.tell_raised(who.team, entity, pos, sign);
        Ok(())
    }

    /// It is about to be built: what was fitted is in it now.
    pub(crate) fn outline_stands(&mut self, entity: EntityId) {
        let Some(outline) = self.outlines.remove(&entity) else { return };
        let fitted: Amounts = outline.fitted.into_iter().collect();
        self.count(|b| &mut b.spent, &fitted);
        self.tell_raised(outline.team, entity, outline.pos, RaiseSign::Stands {});
    }

    /// Whether this player may take the outline away, and what is in it. `None` if it is no outline.
    pub(crate) fn outline_goes(&self, who: Who, entity: EntityId, going: &mut Going) -> Option<Result<(), Refusal>> {
        self.outlines.contains_key(&entity).then(|| {
            self.near_outline(who, entity, self.build_reach(who.id))?;
            going.outlines.insert(entity);
            Ok(())
        })
    }

    pub(crate) fn fitted_into(&self, going: &Going) -> Vec<Stack> {
        let outlines = going.outlines.iter().filter_map(|e| self.outlines.get(e));
        outlines.flat_map(|o| &o.fitted).map(|(&item, &amount)| Stack { item, amount }).collect()
    }

    fn near_outline(&self, who: Who, entity: EntityId, reach_mm: u64) -> Result<&Outline, Refusal> {
        let outline = self.outlines.get(&entity).ok_or(Refusal::NoSuchThing {})?;
        if outline.team != who.team {
            return Err(Refusal::NotYours {});
        }
        let space = outline_space(&self.content, &outline.kind, outline.pos, outline.turn.get());
        if space.ok_or(Refusal::NoSuchThing {})?.distance(who.pos) > self.arm(who.id, reach_mm) {
            return Err(Refusal::TooFar {});
        }
        Ok(outline)
    }

    fn tell_raised(&mut self, team: TeamId, entity: EntityId, pos: Pos, sign: RaiseSign) {
        self.events.push((Audience::Team { team }, Event::Raised { entity, pos, sign }));
    }

    /// What the outlines of a save expect of the rest of it.
    pub(crate) fn outlines_fit(&self) -> Result<(), LoadError> {
        for (id, o) in &self.outlines {
            let solid = |i: &ItemId| self.content.item(*i).is_some_and(|i| i.form == ff_content::Form::Solid);
            let taken = self.building.get(*id).is_some()
                || self.animals.get(*id).is_some()
                || self.carts.get(*id).is_some()
                || self.carts.route(*id).is_some()
                || self.parcels.contains_key(id);
            let good = is_raised(&self.content, &o.kind) && o.fitted.iter().all(|(item, n)| *n > 0 && solid(item));
            if !good || taken || id.0 >= self.next_entity || self.progress.team(o.team).is_none() {
                return Err(format!("outline {}: it doesn't fit to the rest", id.0));
            }
        }
        Ok(())
    }
}
