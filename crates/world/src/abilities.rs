//! What skills let players do that others can't. Which skill gives which ability is content, see
//! `content/source/skills.json`; this has the rules of those that need more than one line where they matter. The others
//! are asked for with [`World::able`] at the place that they change.

use crate::arrows::UP_MM;
use crate::commands::Who;
use crate::guards::is_guard;
use crate::World;
use ff_api::{Audience, BuildKind, EntityId, Event, Ground, PlayerId, Refusal, SiteChange, Stack, TeamId};
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_building::Shape;
use ff_combat::{maths, BOW, FREE, GALE};
use ff_content::{Ability, ItemId};
use std::sync::Arc;

/// A hurled weapon is meant for somebody no further away than this.
const HURL_MM: i64 = 40_000;
/// Nobody pays for more walls than this with one blow.
const MOST_MENDED: usize = 32;

impl World {
    /// The number of the skill that gives this player that ability.
    pub(crate) fn skill_for(&self, player: PlayerId, ability: Ability) -> Option<u8> {
        self.skills_of(player).find(|s| s.ability == Some(ability)).map(|s| s.number)
    }

    /// By a skill or by a guild. What a guild gives never needs a key.
    pub fn able(&self, player: PlayerId, ability: Ability) -> bool {
        self.skill_for(player, ability).is_some() || self.gifts(player).any(|g| g.ability == Some(ability))
    }

    /// The same, but not while it rests.
    pub(crate) fn ready(&self, player: PlayerId, ability: Ability) -> bool {
        let rests = |n: u8| self.learner(player).and_then(|l| l.rests.get(&n)).is_some_and(|until| *until > self.step);
        match self.skill_for(player, ability) {
            Some(n) => !rests(n),
            None => self.able(player, ability) && !self.guild_rests(player, ability),
        }
    }

    /// Begins its rest, of so many seconds as this balance number says. Gives the skill, if it is one.
    fn rest(&mut self, player: PlayerId, ability: Ability, kind: &str) -> Option<(u8, u16)> {
        let seconds = self.number_of(player, kind, 60).min(3600);
        let step = self.step;
        let Some(skill) = self.skill_for(player, ability) else {
            self.guild_rest(player, ability, step + seconds * STEPS_PER_SECOND);
            return None;
        };
        let learner = self.learners.get_mut(&player)?;
        learner.rests.retain(|_, until| *until > step);
        learner.rests.insert(skill, step + seconds * STEPS_PER_SECOND);
        Some((skill, seconds as u16))
    }

    /// The same, and everybody near sees it.
    pub(crate) fn used(&mut self, player: PlayerId, ability: Ability, kind: &str) {
        let Some(pos) = self.players.get(player).map(|p| p.pos) else { return };
        if let Some((skill, rest)) = self.rest(player, ability, kind) {
            self.events.push((Audience::Place { pos }, Event::SkillUsed { by: player, skill, pos, rest }));
        }
    }

    /// Everybody of the team who is here and so near to this place.
    pub(crate) fn mates_near(&self, team: TeamId, pos: Pos, far: u64) -> Vec<PlayerId> {
        let near = self.players.all().filter(|(id, p)| {
            p.team == team && p.here && !p.put_away && !self.fights.has_fallen(*id) && p.pos.within(pos, far)
        });
        near.map(|(id, _)| id).collect()
    }

    /// The one key for all skills that need a word, and for the hand that is lent to a machine. Which one follows from what
    /// the player is doing.
    pub(crate) fn use_skill(&mut self, who: Who) -> Result<(), Refusal> {
        use Ability::{Cry, HoldWalls, Hurl, RaiseWall, ResetTraps, Scan};
        let armed = self.fights.is_armed(who.id);
        let choice = if armed {
            let aims = self.able(who.id, Hurl) && self.aims_at_somebody(who.id);
            if aims {
                [Hurl, Cry, RaiseWall, HoldWalls, ResetTraps]
            } else {
                [Cry, Hurl, RaiseWall, HoldWalls, ResetTraps]
            }
        } else {
            // looking around helps nobody whose walls are down
            [RaiseWall, ResetTraps, HoldWalls, Scan, Cry]
        };
        let mut no = Refusal::NotPossibleHere {};
        for ability in choice {
            // beside a machine of the own craft nobody looks around for old ones
            if let Some(machine) = Some(ability).filter(|a| *a == Scan).and_then(|_| self.machine_at_hand(who)) {
                match self.lend_hand(who, machine) {
                    Ok(()) => return Ok(()),
                    Err(why) => no = why,
                }
            }
            if !self.able(who.id, ability) {
                continue;
            }
            if !self.ready(who.id, ability) {
                no = Refusal::Busy {};
                continue;
            }
            let done = match ability {
                Hurl => self.hurl(who),
                Cry => self.cry(who),
                RaiseWall => self.raise_walls(who),
                HoldWalls => self.hold_walls(who),
                ResetTraps => self.reset_traps(who),
                _ => self.look_about(who),
            };
            match done {
                Ok(()) => return Ok(()),
                Err(why) => no = why,
            }
        }
        Err(no)
    }

    /// Where a weapon thrown now would go, in a second at this speed.
    fn aim(&self, player: PlayerId, speed: i64) -> Option<(Pos, Pos)> {
        let (g, i) = self.fights.place(player)?;
        let group = &self.fights.groups[g];
        let wish = self.fights.wishes.get(&player)?.input(0);
        let from = group.field.stands(&group.fight.fighters[i]).0.plus(Pos::new(0, self.arm(player, UP_MM), 0));
        Some((from, self.sent(&group.fight.fighters[i], wish.yaw.into(), wish.pitch.into(), speed)))
    }

    fn aims_at_somebody(&self, player: PlayerId) -> bool {
        let Some((from, way)) = self.aim(player, self.arm(player, HURL_MM)) else { return false };
        let less = |a: i32, b: i32| i64::from(a) - i64::from(b);
        self.targets(player).into_iter().filter(|(id, _)| self.takes_life(player, *id)).any(|(id, pos)| {
            let to = maths::v(less(pos.x, from.x), less(pos.y, from.y) + self.arm(id, 1100), less(pos.z, from.z));
            let far = maths::hyp(maths::hyp(to.x, to.z), to.y);
            if far > self.arm(player, HURL_MM) {
                return false;
            }
            // how far beside them the line passes
            let along = (to.x * i64::from(way.x) + to.y * i64::from(way.y) + to.z * i64::from(way.z))
                / self.arm(player, HURL_MM);
            let beside = far * far - along * along;
            let room = self.arm(id, 600) + far / 12;
            along > 0 && beside < room * room
        })
    }

    /// The own weapon flies like a heavy arrow. A bow or a staff is not thrown.
    fn hurl(&mut self, who: Who) -> Result<(), Refusal> {
        let (g, i) = self.fights.place(who.id).ok_or(Refusal::NotPossibleHere {})?;
        let (field, thrower) = (self.fights.groups[g].field, self.fights.groups[g].fight.fighters[i]);
        let weapon = thrower.gear.weapon;
        if weapon == ff_combat::FISTS || weapon == BOW || weapon >= GALE {
            return Err(Refusal::NotPossibleHere {});
        }
        let breath = self.number_of(who.id, "skill_hurl_breath", 0) as i64 * 1000;
        // only when they could strike, too
        if thrower.bare || !thrower.alive || thrower.phase != FREE || thrower.locked > 0 || thrower.stamina < breath {
            return Err(Refusal::Busy {});
        }
        let speed = self.arm(who.id, self.fights.rules.bow.speed_mm_s * 2 / 3);
        let (_, way) = self.aim(who.id, speed).ok_or(Refusal::Busy {})?;
        self.fights.groups[g].fight.fighters[i].stamina -= breath;
        self.used(who.id, Ability::Hurl, "skill_hurl_rest_s");
        if let Some(l) = self.learners.get_mut(&who.id) {
            l.hurled = self.step;
        }
        self.let_fly(who.id, field, &thrower, way);
        Ok(())
    }

    /// What a missile of this player does more, in percent: a weapon that was thrown is no arrow.
    pub(crate) fn hurled_pct(&self, by: PlayerId, born: u64) -> Option<i64> {
        let hurled = !is_guard(by) && born > 0 && self.learner(by).is_some_and(|l| l.hurled == born);
        hurled.then(|| self.number_of(by, "skill_hurl_pct", 100) as i64)
    }

    fn cry(&mut self, who: Who) -> Result<(), Refusal> {
        let mates = self.mates_near(who.team, who.pos, self.own_length(who.id, "skill_cry_mm", 0));
        let places: Vec<_> = mates.into_iter().filter_map(|mate| self.fights.place(mate)).collect();
        if places.is_empty() {
            return Err(Refusal::NotPossibleHere {});
        }
        for (g, i) in places {
            self.fights.groups[g].fight.breathe_in(i, 100);
        }
        self.used(who.id, Ability::Cry, "skill_cry_rest_s");
        Ok(())
    }

    fn hold_walls(&mut self, who: Who) -> Result<(), Refusal> {
        let raided = self.hours.raids.visitors().any(|(.., owner)| owner == who.team);
        if !raided || !self.stands_on_land_of(who.id, who.team) {
            return Err(Refusal::NotPossibleHere {});
        }
        let until = self.step + self.number_of(who.id, "skill_hold_s", 10).min(3600) * STEPS_PER_SECOND;
        self.used(who.id, Ability::HoldWalls, "skill_hold_rest_s");
        if let Some(l) = self.learners.get_mut(&who.id) {
            l.holds = until;
        }
        Ok(())
    }

    /// Whether somebody of the owners braces this place.
    pub(crate) fn held_fast(&self, owner: TeamId, near: &dyn Fn(Pos, u64) -> bool) -> bool {
        let holds = self.learners.iter().filter(|(_, l)| l.holds > self.step);
        let standing = holds.filter(|(id, _)| !self.fights.has_fallen(**id));
        let far = |id| self.own_length(id, "skill_hold_mm", 0);
        standing
            .filter_map(|(id, _)| Some((*id, self.players.get(*id)?)))
            .any(|(id, p)| p.here && p.team == owner && near(p.pos, far(id)))
    }

    /// The nearest old machine that the team has not learned from. Only they are told.
    fn look_about(&mut self, who: Who) -> Result<(), Refusal> {
        if self.round().is_some() {
            return Err(Refusal::NotPossibleHere {});
        }
        let far = self.own_length(who.id, "skill_scan_mm", 0);
        let searched = self.hunts.get(&who.team).map(|h| &h.searched);
        let flat = Pos::new(who.pos.x, 0, who.pos.z);
        let places = self.map.old_machines().map(|m| (m.x, m.z));
        let new = places.filter(|at| searched.is_none_or(|s| !s.contains(at))).map(|(x, z)| Pos::new(x, 0, z));
        let nearest = new.filter(|p| p.within(flat, far)).min_by_key(|p| (p.distance2(flat), p.x, p.z));
        let Pos { x, z, .. } = nearest.ok_or(Refusal::NoSuchThing {})?;
        let pos = Pos::new(x, self.map.height(x, z), z);
        if let Some((skill, rest)) = self.rest(who.id, Ability::Scan, "skill_scan_rest_s") {
            self.tell(who.id, Event::SkillUsed { by: who.id, skill, pos, rest });
        }
        Ok(())
    }

    /// The nearest broken walls stand again although the raid goes on, each at its whole price.
    fn raise_walls(&mut self, who: Who) -> Result<(), Refusal> {
        let far = self.own_length(who.id, "skill_raise_mm", 0);
        let all = self.hours.raids.broken_walls().filter_map(|wall| {
            let built = self.building.get(wall).filter(|b| b.team == who.team)?;
            let Shape::Block { kind: BuildKind::Structure { id }, pos, .. } = built.shape else { return None };
            let away = self.building.distance(&self.content, wall, who.pos).filter(|d| *d <= far)?;
            Some((away, wall, id, pos))
        });
        let mut all: Vec<_> = all.collect();
        all.sort_by_key(|w| (w.0, w.1));
        let content = Arc::clone(&self.content);
        let mut no = Refusal::NotPossibleHere {};
        let most = self.number_of(who.id, "skill_raise_most", 3);
        let mut left = most;
        for (_, wall, id, pos) in all {
            if left == 0 {
                break;
            }
            if !self.building.may_stand_again(wall, &self.in_the_way(who.team)) {
                no = Refusal::Blocked {};
                continue;
            }
            let cost = content.structure(id).map(|s| s.build_cost.clone()).unwrap_or_default();
            let bag = match self.bag_with(who, |bag| bag.take(&cost)) {
                Ok(bag) => bag,
                Err(why) => {
                    no = why;
                    continue;
                }
            };
            self.set_bag(who, bag);
            self.count(|b| &mut b.spent, &cost);
            self.hours.raids.raised(wall);
            self.hours.raiders.broken.remove(&wall);
            self.building.set_broken(wall, false);
            self.events.push((Audience::Place { pos }, Event::WallStands { structure: wall }));
            left -= 1;
        }
        if left == most {
            return Err(no);
        }
        self.used(who.id, Ability::RaiseWall, "skill_raise_rest_s");
        Ok(())
    }

    /// Puts a broken pin back, and with it every other on the same site for whoever knows how.
    pub(crate) fn reset_pin(&mut self, who: Who, entity: EntityId) -> Result<(), Refusal> {
        self.set(who, entity, SiteChange::ResetPin { entity })?;
        if self.able(who.id, Ability::AllPins) {
            let site = self.building.get(entity).map(|b| b.site);
            let here = self.building.all().filter(|(_, b)| b.team == who.team && Some(b.site) == site);
            let all: Vec<EntityId> = here.map(|(id, _)| id).collect();
            for (entity, site) in all.into_iter().zip(site.into_iter().cycle()) {
                let change = SiteChange::ResetPin { entity };
                if self.factory.check(&self.content, site, &change).is_ok() {
                    self.change(site, change);
                }
            }
        }
        Ok(())
    }

    /// How far from themselves this player builds and takes down, as their own body measures it.
    pub(crate) fn build_reach(&self, player: PlayerId) -> u64 {
        let usual = crate::commands::BUILD_REACH_MM;
        if self.able(player, Ability::LongArm) {
            self.number_of(player, "skill_reach_mm", usual).max(usual)
        } else {
            usual
        }
    }

    /// One wall has just been mended: whoever goes the round mends those around them too, each at its price.
    pub(crate) fn mend_round(&mut self, who: Who) {
        if !self.able(who.id, Ability::MendRound) {
            return;
        }
        let far = self.own_length(who.id, "skill_mend_mm", 0);
        let near = |w: EntityId| {
            self.building.get(w).filter(|b| b.team == who.team)?;
            Some((self.building.distance(&self.content, w, who.pos).filter(|d| *d <= far)?, w))
        };
        let mut walls: Vec<_> = self.hours.raids.damaged().filter_map(near).collect();
        walls.sort();
        let mut left = MOST_MENDED;
        for (_, wall) in walls {
            if left == 0 {
                break;
            }
            // one that a raider is at, or that is too dear, stays as it is
            left -= usize::from(self.mend_wall(who, wall, false).is_ok());
        }
    }

    /// A crop was gathered: now and then a whole armful comes along.
    pub(crate) fn armful(&mut self, player: PlayerId, item: ItemId) {
        if !self.ready(player, Ability::Armful) {
            return;
        }
        let amount = self.number_of(player, "skill_armful", 0).min(1000) as u32;
        let content = Arc::clone(&self.content);
        let more = [Stack { item, amount }];
        if amount == 0 || self.players.bag_mut(player).is_none_or(|bag| bag.add(&content, &more).is_err()) {
            return;
        }
        self.count(|b| &mut b.gathered, &[(item, amount)]);
        self.tell(player, Event::GotItems { item, amount });
        self.rest(player, Ability::Armful, "skill_armful_rest_s");
    }

    /// A deadly blow left this player standing, unless another one of the same step did not.
    pub(crate) fn spared(&mut self, player: PlayerId, stands: bool) {
        let (ability, pause) = (Ability::LastChance, "skill_spared_rest_s");
        if stands {
            self.used(player, ability, pause);
        } else {
            self.rest(player, ability, pause);
        }
    }

    /// Where a sense of this player points now: whom they have wounded before raiders, those before what hunts at
    /// night, then tracks, chests, and machines that stand still. Asked for once a second.
    pub fn senses(&self, player: PlayerId) -> Option<(String, Pos)> {
        if self.round().is_some() {
            return None;
        }
        let tracks = || self.tracks(player).map(|(kind, pos)| (format!("{kind} tracks"), pos));
        if let Some(pos) = self.along_the_thread(player) {
            return Some(("the one you struck".to_string(), pos));
        }
        let second = self.step / STEPS_PER_SECOND;
        if !(second + u64::from(player.0)).is_multiple_of(self.number_of(player, "skill_sense_s", 4).max(1)) {
            return tracks();
        }
        let me = self.players.get(player).filter(|p| p.here)?;
        let raider = || {
            let on_land = |p: Pos| self.owner(self.map.site_at(p.x, p.z)) == Some(me.team);
            let all = self.hours.raids.visitors().filter(|(.., owner)| *owner == me.team);
            let seen = all.filter_map(|(id, ..)| Some((id, self.players.get(id).filter(|p| p.here)?.pos)));
            seen.filter(|(id, p)| on_land(*p) && !self.fights.has_fallen(*id))
                .min_by_key(|(id, p)| (p.distance2(me.pos), *id))
                .map(|(_, p)| ("a raider".to_string(), p))
        };
        let chest = || {
            let far = self.own_length(player, "skill_sense_chest_mm", 0).min(16_000_000) as u32;
            let mut all: Vec<_> = self.map.blocks().finds_near(me.pos, far).collect();
            all.sort_by_key(|s| (s.pos.distance2(me.pos), s.pos.x, s.pos.z));
            let full = all.into_iter().find(|s| self.cache_gives(s.pos, &s.place));
            full.map(|s| ("a chest".to_string(), s.pos))
        };
        let raider = self.able(player, Ability::SenseRaiders).then(raider).flatten();
        let sense = |ability| self.able(player, ability).then_some(me.pos);
        raider
            .or_else(|| self.sense_strays(player, sense(Ability::SenseStrays)?))
            .or_else(tracks)
            .or_else(|| self.able(player, Ability::SenseChests).then(chest).flatten())
            .or_else(|| self.sense_idle(player, sense(Ability::Overseer)?))
    }
}
