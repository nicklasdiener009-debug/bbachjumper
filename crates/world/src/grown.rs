//! Skills that grow. Whoever wears a skill while they practise its branch gets better at just that: it reaches a grade
//! after so much practice, and keeps it when the skill is given back. A grade changes percentages and balance numbers
//! for that player alone, see `Skill::tunes`. And the rules of what the outer rings of the skill web let players do.
//! How the web hangs together: `docs/plan/SKILLS.md`.

use crate::commands::Who;
use crate::ground::apart;
use crate::guards::is_guard;
use crate::World;
use ff_api::{Box3, BuildKind, EntityId, Event, PlayerId, Refusal, SiteChange, Stack};
use ff_base::{wire_struct, Pos, STEPS_PER_SECOND};
use ff_building::Shape;
use ff_content::{Ability, Content, ItemId, Treatment};
use ff_factory::State;
use ff_raids::Tool;
use std::collections::BTreeMap;

/// Nobody feeds more machines than this at once.
const MOST_FED: usize = 32;

wire_struct! {
    #[derive(Default)]
    pub struct Grown {
        /// The practice each skill has had while it was worn, also those that were given back.
        pub worn: BTreeMap<u8, u32>,
        /// Whom they have wounded last, and until when they see where they are.
        pub thread: Option<(PlayerId, u64)>,
    }
}

pub(crate) type AllGrown = BTreeMap<PlayerId, Grown>;

impl World {
    /// The practice that this skill has had while this player wore it.
    pub fn worn_for(&self, player: PlayerId, skill: u8) -> u32 {
        self.grown.get(&player).and_then(|g| g.worn.get(&skill)).copied().unwrap_or(0)
    }

    /// How far a skill of this player has grown.
    pub fn grade(&self, player: PlayerId, skill: u8) -> u8 {
        self.content.skill_grade(self.worn_for(player, skill)).0
    }

    /// How far every skill that this player has ever worn has grown: ten times the grade, and the tenths of the way to
    /// the next one.
    pub fn grown_skills(&self, player: PlayerId) -> Vec<(u8, u8)> {
        let worn = self.grown.get(&player).into_iter().flat_map(|g| &g.worn);
        let known = worn.filter(|(n, _)| self.content.skill(**n).is_some());
        let far = |worn| self.content.skill_grade(worn);
        known.map(|(n, worn)| (*n, far(*worn).0 * 10 + far(*worn).1)).collect()
    }

    /// `value` as the skills of this player change the balance number of that name.
    pub(crate) fn tune(&self, player: PlayerId, name: &str, value: u64) -> u64 {
        Content::tuned(self.skills_of(player), |n| self.grade(player, n), name, value)
    }

    /// A balance number as it is for this player.
    pub(crate) fn number_of(&self, player: PlayerId, name: &str, else_: u64) -> u64 {
        self.tune(player, name, self.number(name, else_))
    }

    /// So much practice in a branch: every skill of it that they wear grows.
    pub(crate) fn grow_skills(&mut self, player: PlayerId, branch: usize, points: u32) {
        let of = |n: &&u8| self.content.skill(**n).is_some_and(|s| s.is_of(branch as u8));
        let all: Vec<u8> = self.learners.get(&player).into_iter().flat_map(|l| &l.skills).filter(of).copied().collect();
        let mut better = false;
        for skill in all {
            let worn = self.grown.entry(player).or_default().worn.entry(skill).or_default();
            let before = std::mem::replace(worn, (*worn + points).min(crate::skills::MOST_PRACTICE));
            let grade = self.grade(player, skill);
            if grade > self.content.skill_grade(before).0 {
                better = true;
                self.tell(player, Event::SkillGrew { skill, grade });
            }
        }
        if better {
            self.refit_own_bag(player);
        }
    }

    /// A bag may hold more after a skill has grown.
    fn refit_own_bag(&mut self, player: PlayerId) {
        let Some((team, pos)) = self.players.get(player).map(|p| (p.team, p.pos)) else { return };
        let trades = self.folk.get(&player).map(|f| f.trades.clone()).unwrap_or_default();
        let skills = self.learners.get(&player).map(|l| l.skills.clone()).unwrap_or_default();
        // one that is too full stays as it is until they next choose something
        let _ = self.refit_bag(Who { id: player, team, pos }, &trades, &skills);
    }

    /// Only what can have come about is read from a save.
    pub(crate) fn grown_fits(&self) -> bool {
        let latest = self.step + 3600 * STEPS_PER_SECOND;
        self.grown.iter().all(|(player, g)| {
            let worn = g.worn.iter().all(|(n, w)| *n > 0 && *w <= crate::skills::MOST_PRACTICE);
            self.players.get(*player).is_some() && worn && g.thread.is_none_or(|(_, until)| until <= latest)
        })
    }

    /// `by` has wounded `who`: some see for a while where that one goes.
    pub(crate) fn spin_thread(&mut self, by: PlayerId, who: PlayerId) {
        if is_guard(by) || !self.able(by, Ability::RedThread) {
            return;
        }
        let until = self.step + self.number_of(by, "skill_thread_s", 20).min(3600) * STEPS_PER_SECOND;
        self.grown.entry(by).or_default().thread = Some((who, until));
    }

    /// Where the one is whom this player wounded, as long as the thread holds.
    pub(crate) fn along_the_thread(&self, player: PlayerId) -> Option<Pos> {
        let (who, until) = self.grown.get(&player)?.thread?;
        let seen = until > self.step && !self.fights.has_fallen(who) && self.able(player, Ability::RedThread);
        seen.then(|| self.body_of(who)).flatten().map(|b| b.pos)
    }

    /// `by` has struck `who` down.
    pub(crate) fn struck_down(&mut self, by: PlayerId, who: PlayerId) {
        // Whoever falls gives their mates what they no longer need.
        if self.able(who, Ability::LastWord) {
            self.give_breath(who, "skill_word_mm");
        }
        let Some((team, pos)) = self.players.get(by).filter(|_| !is_guard(by)).map(|p| (p.team, p.pos)) else { return };
        if self.able(by, Ability::SecondWind) {
            let breath = self.number_of(by, "skill_wind_breath", 0).min(100) as i64;
            if let Some((g, i)) = self.fights.place(by) {
                self.fights.groups[g].fight.breathe_in(i, breath);
            }
        }
        if self.able(by, Ability::BloodPrice) {
            self.heal_some(by, self.number_of(by, "skill_price_pct", 0).min(100) as u32);
        }
        if !self.stands_on_land_of(by, team) {
            return;
        }
        if self.able(by, Ability::Rally) {
            self.give_breath(by, "skill_rally_mm");
        }
        let raider = self.hours.raids.visitors().any(|(v, _, owner)| v == who && owner == team);
        if raider && self.able(by, Ability::Sally) {
            let step = self.step;
            let rests = self.learners.get_mut(&by).map(|l| std::mem::take(&mut l.rests)).unwrap_or_default();
            for (skill, _) in rests.into_iter().filter(|(_, until)| *until > step) {
                self.tell(by, Event::SkillUsed { by, skill, pos, rest: 0 });
            }
        }
    }

    /// Everybody of the team so near has their full breath, also who gives it.
    fn give_breath(&mut self, from: PlayerId, kind: &str) {
        let Some((team, pos)) = self.players.get(from).map(|p| (p.team, p.pos)) else { return };
        for mate in self.mates_near(team, pos, self.number_of(from, kind, 0)) {
            if let Some((g, i)) = self.fights.place(mate) {
                self.fights.groups[g].fight.breathe_in(i, 100);
            }
        }
    }

    /// Gives back so much of a whole life and closes light wounds.
    fn heal_some(&mut self, player: PlayerId, pct: u32) {
        let cure = Treatment {
            item: ItemId(0),
            seconds: 0,
            life_pct: pct,
            part_pct: pct,
            most_pct: 100,
            limbs: false,
            all_parts: true,
            stops: 1,
            sets_bone: false,
            numbs_s: 0,
        };
        if self.fights.has_fallen(player) {
            return;
        }
        if let Some(better) = self.fights.treated(player, &cure, 1, self.step) {
            self.fights.set_treated(player, better, self.step);
        }
    }

    /// A meal that heals whoever is hurt and eats of it. Then the cook's meals are only meals for a while; and as with
    /// rest, raiders don't get well by it.
    pub(crate) fn broth(&mut self, cook: PlayerId, eaters: &[PlayerId]) {
        if !self.ready(cook, Ability::Broth) {
            return;
        }
        let raiders: Vec<PlayerId> = self.hours.raids.visitors().map(|(player, ..)| player).collect();
        let hurt = |id: &&PlayerId| {
            self.fights.hurt(**id).is_some() && !self.fights.is_armed(**id) && !self.fights.has_fallen(**id)
        };
        let hurt: Vec<PlayerId> = eaters.iter().filter(hurt).filter(|id| !raiders.contains(*id)).copied().collect();
        if hurt.is_empty() {
            return;
        }
        let pct = self.number_of(cook, "skill_broth_pct", 0).min(100) as u32;
        hurt.into_iter().for_each(|eater| self.heal_some(eater, pct));
        self.used(cook, Ability::Broth, "skill_broth_rest_s");
    }

    /// Once a second: around somebody who knows how, one wall after the other that raiders have damaged mends by itself
    /// while the raid goes on, as long as nobody strikes at it.
    pub(crate) fn mend_slowly(&mut self) {
        let second = self.step / STEPS_PER_SECOND;
        let able = self.knacked().into_iter().filter(|id| self.able(*id, Ability::SlowMending));
        for id in able.collect::<Vec<PlayerId>>() {
            let Some(who) = self.players.get(id).filter(|p| p.here).map(|p| Who { id, team: p.team, pos: p.pos })
            else {
                continue;
            };
            let every = self.number_of(id, "skill_slow_mend_s", 30).max(1);
            if !(second + u64::from(id.0)).is_multiple_of(every) || self.fights.has_fallen(id) {
                continue;
            }
            let far = self.own_length(id, "skill_slow_mend_mm", 0);
            let near = |w: EntityId| {
                self.building.get(w).filter(|b| b.team == who.team)?;
                let away = self.building.distance(&self.content, w, who.pos).filter(|d| *d <= far)?;
                self.hours.raids.mendable(&self.hours.rules, self.tick(), w).ok()?;
                Some((away, w))
            };
            let wall = self.hours.raids.damaged().filter_map(near).min().map(|(_, w)| w);
            if let Some(wall) = wall {
                self.hours.raids.mended(wall);
            }
        }
    }

    /// During a raid: what raiders have put out of order around this player works again.
    pub(crate) fn reset_traps(&mut self, who: Who) -> Result<(), Refusal> {
        let far = self.own_length(who.id, "skill_reset_mm", 0);
        let now = self.tick();
        let own = |t: &EntityId| {
            // A hollow heart that was seen through stays so, and a guard on a wound back post rests.
            use Tool::{Bell, Dogs, Geese, Mirror, Snare, SpikeBed, Tripwire};
            let tool = self.placed(*t).map(|p| p.on.tool);
            let sets =
                matches!(tool, Some(Bell {} | Dogs {} | Geese {} | Mirror {} | Snare {} | SpikeBed {} | Tripwire {}));
            let ours = sets && self.building.get(*t).is_some_and(|b| b.team == who.team);
            ours && self.building.distance(&self.content, *t, who.pos).is_some_and(|d| d <= far)
        };
        let all: Vec<EntityId> = self.hours.raids.out_of_order(now).filter(own).collect();
        if all.is_empty() {
            return Err(Refusal::NotPossibleHere {});
        }
        all.into_iter().for_each(|tool| self.hours.raids.work_again(tool));
        self.used(who.id, Ability::ResetTraps, "skill_reset_rest_s");
        Ok(())
    }

    /// The nearest stray or wolf that is out for somebody.
    pub(crate) fn sense_strays(&self, player: PlayerId, from: Pos) -> Option<(String, Pos)> {
        let far = self.own_length(player, "skill_sense_stray_mm", 0);
        let strays = self.stray_guards().filter(|(id, ..)| !self.fights.has_fallen(*id));
        let strays = strays.map(|(_, pos, _)| (pos.distance2(from), 0, pos));
        let wolves = self.wolf_places().map(|pos| (pos.distance2(from), 1, pos));
        let nearest = strays.chain(wolves).filter(|(_, _, pos)| pos.within(from, far)).min_by_key(|n| (n.0, n.1));
        nearest.map(|(_, kind, pos)| (["a stray", "a wolf"][kind].to_string(), pos))
    }

    /// The nearest own machine that stands still although somebody could do something about it.
    pub(crate) fn sense_idle(&self, player: PlayerId, from: Pos) -> Option<(String, Pos)> {
        let me = self.players.get(player)?;
        if !self.stands_on_land_of(player, me.team) {
            return None;
        }
        let far = self.own_length(player, "skill_oversee_mm", 0).min(16_000_000) as i32;
        let area = Box3 { low: from.plus(Pos::new(-far, -far, -far)), high: from.plus(Pos::new(far, far, far)) };
        let idle = self.building.blocks_near(&area).filter_map(|e| {
            let built = self.building.get(e).filter(|b| b.team == me.team)?;
            let Shape::Block { kind: BuildKind::Machine { .. }, pos, .. } = built.shape else { return None };
            let state = self.factory.glimpse(&self.content, e)?.state;
            use State::{NoFuel, NoPower, OutputFull, PinBroken, WaitsForInput};
            let still = matches!(state, NoFuel | NoPower | OutputFull | PinBroken | WaitsForInput);
            still.then_some((pos.distance2(from), e, pos))
        });
        idle.min().map(|(_, _, pos)| ("a machine that stands still".to_string(), pos))
    }

    /// The same goods go into the machines of the same kind around this one, as long as the bag has any.
    pub(crate) fn feed_round(&mut self, who: Who, fed: EntityId, stack: Stack) {
        let works = |e: EntityId| self.factory.aid(e).is_some();
        let (Some(kind), true) = (self.machine_kind(fed), works(fed) && self.able(who.id, Ability::FeedRound)) else {
            return;
        };
        let far = self.own_length(who.id, "skill_feed_mm", 0).min(1_600_000);
        let Some((site, from)) = self.building.get(fed).map(|b| b.site).zip(self.place_of(fed)) else { return };
        let most = Pos::new(far as i32, far as i32, far as i32);
        let area = Box3 { low: from.plus(Pos::new(-most.x, -most.y, -most.z)), high: from.plus(most) };
        let ours = |e: EntityId| self.building.get(e).is_some_and(|b| (b.team, b.site) == (who.team, site));
        let mut around: Vec<(u128, EntityId)> = self
            .building
            .blocks_near(&area)
            .filter(|e| *e != fed && ours(*e) && self.machine_kind(*e) == Some(kind) && works(*e))
            .filter_map(|e| Some((e, self.place_of(e)?)))
            .filter(|(_, pos)| pos.within(from, far))
            .map(|(e, pos)| (pos.distance2(from), e))
            .collect();
        around.sort_unstable();
        for (_, entity) in around.into_iter().take(MOST_FED) {
            let mut amount = stack.amount.min(self.players.get(who.id).map_or(0, |p| p.bag.count(stack.item)));
            let put = |amount| SiteChange::Put { entity, item: stack.item, amount };
            // one that is nearly full takes less
            while amount > 0 && self.factory.check(&self.content, site, &put(amount)).is_err() {
                amount /= 2;
            }
            if amount == 0 {
                continue;
            }
            let change = put(amount);
            let Ok(bag) = self.bag_with(who, |bag| bag.take(&vec![(stack.item, amount)])) else { return };
            self.signs_from_bag(who, Some(entity), stack.item, amount);
            self.set_bag(who, bag);
            self.change(site, change);
        }
    }

    /// In the chest lies a sheet with the nearest vein on it that the team doesn't know yet.
    pub(crate) fn read_old_map(&mut self, player: PlayerId, at: Pos) {
        if self.round().is_some() || !self.able(player, Ability::OldMaps) {
            return;
        }
        let Some(who) = self.players.get(player).map(|p| Who { id: player, team: p.team, pos: p.pos }) else { return };
        self.begin_ground(who.team);
        let far = self.own_length(player, "skill_maps_mm", 0);
        let known = self.grounds.teams.get(&who.team).map(|t| &t.veins);
        let new =
            self.map.deposits().filter(|(id, d)| known.is_some_and(|k| !k.contains_key(id)) && self.on_the_land(d));
        let nearest = new.map(|(id, d)| (apart(at, d.pos), id)).filter(|(away, _)| *away <= far).min();
        if let Some((_, vein)) = nearest {
            self.learn_vein(who, vein, false, false);
        }
    }

    /// A crop gathered by hand: a bite of it.
    pub(crate) fn forage(&mut self, player: PlayerId) {
        if self.able(player, Ability::Forage) {
            let (food, water) = (self.number_of(player, "skill_forage_food", 0), self.number("skill_forage_water", 0));
            self.fill(player, food.min(100) as u32, water.min(100) as u32);
        }
    }

    /// What this player makes of a balance number that is a percentage of the usual.
    pub(crate) fn pct_of(&self, player: PlayerId, name: &str) -> u64 {
        self.number_of(player, name, 100).clamp(10, 1000)
    }
}
