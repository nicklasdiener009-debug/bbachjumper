//! What players learn by doing: practice in six branches, a rank for enough of it, and one skill for each rank. See
//! `docs/decisions/depth.md`; the skills and all numbers are in `content/source/skills.json`.
//!
//! Practice comes only from what the world itself sees happen, never from a message that claims it, and a minute gives
//! only so much in each branch. In another world nobody practises: a trip counts when it ends.

use crate::commands::Who;
use crate::World;
use ff_api::{BuildKind, Event, PlayerCommand, PlayerId, Refusal};
use ff_base::{wire_struct, STEPS_PER_SECOND};
use ff_content::{ItemId, RecipeId, Skill, BRANCHES};
use std::collections::BTreeMap;

pub(crate) const FIGHTING: usize = 0;
pub(crate) const FARMING: usize = 1;
pub(crate) const BUILDING: usize = 2;
pub(crate) const DEFENDING: usize = 3;
pub(crate) const EXPLORING: usize = 4;
pub(crate) const TINKERING: usize = 5;

/// Nobody gets further, so that sums stay small.
pub(crate) const MOST_PRACTICE: u32 = 1 << 24;

wire_struct! {
    #[derive(Default)]
    pub struct Learner {
        /// One for each of the branches.
        pub practice: Vec<u32>,
        /// The minute of the world for which `lately` counts what each branch got.
        pub minute: u64,
        pub lately: Vec<u32>,
        /// The step at which they last left for another world.
        pub left: u64,
        /// The numbers of the skills they have, rising.
        pub skills: Vec<u8>,
        /// The step until which each used skill rests, also one that was given back.
        pub rests: BTreeMap<u8, u64>,
        /// The step at which they last threw their weapon: what flies since then is no arrow.
        pub hurled: u64,
        /// Until this step they brace the walls around them.
        pub holds: u64,
    }
}

pub(crate) type AllLearners = BTreeMap<PlayerId, Learner>;

impl World {
    /// What a player has practised and learned. `None`: nothing yet.
    pub fn learner(&self, player: PlayerId) -> Option<&Learner> {
        self.learners.get(&player)
    }

    pub(crate) fn skills_of(&self, player: PlayerId) -> impl Iterator<Item = &Skill> {
        self.learners.get(&player).into_iter().flat_map(|l| &l.skills).filter_map(|n| self.content.skill(*n))
    }

    /// `kind` is a balance number: the practice for what this player has just done.
    pub(crate) fn practise(&mut self, player: PlayerId, branch: usize, kind: &str) {
        self.practise_points(player, branch, self.number(kind, 0).min(1000) as u32);
    }

    /// A trip to another world is over. A short one teaches less, and one that was turned away at the gate nothing.
    pub(crate) fn practise_trip(&mut self, player: PlayerId) {
        let left = self.learners.get(&player).map_or(self.step, |l| l.left);
        let whole = self.number("skill_trip_minutes", 15).max(1);
        let minutes = (self.step.saturating_sub(left) / (60 * STEPS_PER_SECOND)).min(whole);
        for (branch, kind) in [(EXPLORING, "skill_for_trip"), (FIGHTING, "skill_for_trip_fights")] {
            let points = self.number(kind, 0).min(1000) * minutes / whole;
            self.practise_points(player, branch, points as u32);
        }
        // whoever was turned away at the gate has not been far
        if minutes > 0 {
            self.gear_travelled(player);
        }
    }

    fn practise_points(&mut self, player: PlayerId, branch: usize, points: u32) {
        // Guards are no players, and whoever comes from another world learns at home.
        if points == 0 || self.round().is_some() || self.players.get(player).is_none() || self.is_guest(player) {
            return;
        }
        let minute = self.step / (60 * STEPS_PER_SECOND);
        // What is worth more than a minute counts whole, once in a minute.
        let most = (self.number("skill_practice_per_minute", 10).min(1000) as u32).max(points);
        let learner = self.learners.entry(player).or_default();
        learner.practice.resize(BRANCHES.len(), 0);
        if learner.minute != minute || learner.lately.len() != BRANCHES.len() {
            (learner.minute, learner.lately) = (minute, vec![0; BRANCHES.len()]);
        }
        let points = points.min(most.saturating_sub(learner.lately[branch]));
        if points == 0 {
            return;
        }
        learner.lately[branch] += points;
        let before = learner.practice[branch];
        let now = (before + points).min(MOST_PRACTICE);
        learner.practice[branch] = now;
        let rank = self.content.skill_rank(now).0;
        if rank > self.content.skill_rank(before).0 {
            self.tell(player, Event::Ranked { branch: branch as u8, rank });
        }
        self.grow_skills(player, branch, points);
    }

    /// What a command that has succeeded teaches.
    pub(crate) fn practise_by(&mut self, player: PlayerId, command: &PlayerCommand) {
        match command {
            PlayerCommand::Place { kind, .. } => {
                let (farm, wall) = match kind {
                    BuildKind::Machine { id } => (self.content.machine(*id).is_some_and(|m| m.farm), false),
                    BuildKind::Structure { id } => (false, self.content.structure(*id).is_some_and(|s| s.defends)),
                    _ => (false, false),
                };
                self.practise(player, BUILDING, "skill_for_building");
                if farm {
                    self.practise(player, FARMING, "skill_for_farm_building");
                }
                if wall {
                    self.practise(player, DEFENDING, "skill_for_defence");
                }
            }
            PlayerCommand::PlaceLine { .. }
            | PlayerCommand::Upgrade { .. }
            | PlayerCommand::Replace { .. }
            | PlayerCommand::Refit { .. }
            | PlayerCommand::PlacePart { .. } => self.practise(player, BUILDING, "skill_for_building"),
            PlayerCommand::Repair { .. } => self.practise(player, DEFENDING, "skill_for_defence"),
            // what is smithed is made by hand like anything else
            PlayerCommand::Forge { .. } => self.practise(player, BUILDING, "skill_for_making"),
            PlayerCommand::Eat { .. } => self.practise(player, FARMING, "skill_for_cooking"),
            _ => {}
        }
    }

    pub(crate) fn is_crop(&self, item: ItemId) -> bool {
        let content = &self.content;
        let gives = |r: &ff_content::ResourceId| content.resource(*r).is_some_and(|r| r.item == item);
        content.machines.iter().any(|m| m.farm && m.extracts.iter().any(gives))
    }

    /// Whether it was a crop.
    pub(crate) fn practise_gathering(&mut self, player: PlayerId, item: ItemId) -> bool {
        let crop = self.is_crop(item);
        if crop {
            self.practise(player, FARMING, "skill_for_gathering");
            self.forage(player);
        }
        crop
    }

    /// A blow of `by` has landed on `who`.
    pub(crate) fn practise_blow(&mut self, by: PlayerId, who: PlayerId) {
        self.practise(by, FIGHTING, "skill_for_blow");
        if self.hours.raids.visitors().any(|(visitor, ..)| visitor == who) {
            self.practise(by, DEFENDING, "skill_for_holding_out");
        }
    }

    /// Learns a skill, or gives one back. On the own land, like choosing a trade, and refused when the bag holds more
    /// than would fit afterwards.
    pub(crate) fn set_skill(&mut self, who: Who, number: u8, on: bool) -> Result<(), Refusal> {
        let content = std::sync::Arc::clone(&self.content);
        let skill = content.skill(number).ok_or(Refusal::NoSuchThing {})?;
        if !self.stands_on_land_of(who.id, who.team) {
            return Err(Refusal::NotPossibleHere {});
        }
        let mut skills = self.learners.get(&who.id).map(|l| l.skills.clone()).unwrap_or_default();
        if on == skills.contains(&number) {
            return Err(Refusal::Invalid {});
        }
        if on {
            let stage = self.progress.team(who.team).and_then(|t| content.stage(t.stage())).map_or(1, |s| s.order);
            if stage < skill.stage {
                return Err(Refusal::NotUnlocked {});
            }
            skills.push(number);
            skills.sort();
        } else {
            skills.retain(|n| *n != number);
        }
        if self.too_many(who.id, &skills).is_some() {
            return Err(Refusal::NotPossibleHere {});
        }
        // What only these hands can make is finished or given up first.
        let can = |r| {
            content.recipe(r).is_some_and(|r| r.by_hand)
                || skills.iter().any(|n| content.skill(*n).is_some_and(|s| s.makes(r, self.grade(who.id, *n))))
                || self.gifts(who.id).any(|g| g.by_hand.contains(&r))
        };
        if self.players.crafting(who.id).any(|(recipe, _)| !can(recipe)) {
            return Err(Refusal::Busy {});
        }
        let trades = self.folk.get(&who.id).map(|f| f.trades.clone()).unwrap_or_default();
        self.refit_bag(who, &trades, &skills)?;
        self.learners.entry(who.id).or_default().skills = skills;
        Ok(())
    }

    /// The skill that keeps this player from having these together, and `None` when they may. Each comes after others
    /// further in, excludes one or needs a rank; a branch gives no more of its own than its rank, crossings aside; and
    /// nobody keeps more than so many.
    fn too_many(&self, player: PlayerId, skills: &[u8]) -> Option<u8> {
        let practice = self.learners.get(&player).map_or(&[][..], |l| &l.practice);
        let rank = |b: u8| practice.get(usize::from(b)).map_or(0, |p| self.content.skill_rank(*p).0);
        let mut left: Vec<u8> = (0..BRANCHES.len() as u8).map(rank).collect();
        let most = self.number("skill_most", 10).min(250) as usize;
        for n in skills {
            let Some(s) = self.content.skill(*n) else { return Some(*n) };
            let ranked = rank(s.branch) >= s.rank && s.with.is_none_or(|b| rank(b) >= s.rank);
            let follows = s.needs.iter().all(|group| group.iter().any(|o| skills.contains(o)));
            if !ranked || !follows || s.not_with.is_some_and(|o| skills.contains(&o)) {
                return Some(*n);
            }
        }
        // Last of all what is beyond the ranks, so that the outermost goes first.
        for s in skills.iter().filter_map(|n| self.content.skill(*n)).filter(|s| s.with.is_none()) {
            let rank = &mut left[usize::from(s.branch)];
            let Some(less) = rank.checked_sub(1) else { return self.outermost(skills, Some(s.branch)) };
            *rank = less;
        }
        if skills.len() > most {
            return self.outermost(skills, None);
        }
        None
    }

    /// The one furthest out, of a branch or of all.
    fn outermost(&self, skills: &[u8], branch: Option<u8>) -> Option<u8> {
        let of = skills.iter().filter_map(|n| self.content.skill(*n));
        let of = of.filter(|s| branch.is_none_or(|b| s.with.is_none() && s.branch == b));
        of.max_by_key(|s| (s.ring, s.number)).map(|s| s.number)
    }

    /// After the content has changed: skills that no longer fit are given back, and can be learned anew.
    pub(crate) fn forget_old_skills(&mut self) {
        let all: Vec<PlayerId> = self.learners.keys().copied().collect();
        for player in all {
            let learned = self.learners.get(&player).map(|l| l.skills.clone()).unwrap_or_default();
            let mut kept = learned.clone();
            while let Some(gone) = self.too_many(player, &kept) {
                kept.retain(|n| *n != gone);
            }
            if kept != learned {
                // A bag that is too full stays larger until they next choose something.
                let trades = self.folk.get(&player).map(|f| f.trades.clone()).unwrap_or_default();
                if let Some((team, pos)) = self.players.get(player).map(|p| (p.team, p.pos)) {
                    let _ = self.refit_bag(Who { id: player, team, pos }, &trades, &kept);
                }
            }
            self.learners.get_mut(&player).expect("a learner").skills = kept;
        }
    }

    /// Whether the skills of this player make something that not everybody's hands can.
    pub(crate) fn skills_make(&self, player: PlayerId, recipe: RecipeId) -> bool {
        self.graded(player).any(|(n, grade)| self.content.skill(n).is_some_and(|s| s.makes(recipe, grade)))
    }

    /// Only what a player can have got to is read from a save.
    pub(crate) fn learners_fit(&self) -> bool {
        let minute = self.step / (60 * STEPS_PER_SECOND);
        let longest = self.step + 3600 * STEPS_PER_SECOND;
        self.learners.iter().all(|(player, l)| {
            // one from before there was a branch more has fewer, until they practise again
            let sized = |list: &[u32]| list.len() <= BRANCHES.len();
            self.players.get(*player).is_some()
                && sized(&l.practice)
                && sized(&l.lately)
                && l.practice.iter().all(|p| *p <= MOST_PRACTICE)
                && l.minute <= minute
                && l.left <= self.step
                && l.hurled <= self.step
                && l.holds <= longest
                && l.rests.len() <= 250
                && l.rests.values().all(|until| *until <= longest)
                && l.skills.windows(2).all(|w| w[0] < w[1])
        })
    }
}
