//! Stages, unlocks, deliveries, market, lessons, guild clocks.
//!
//! Every team has its own progress. The world runs commands: it asks here what is still
//! wanted, takes that from a bag or a belt, and hands it over. Each operation is done as a
//! whole or changes nothing.

mod clocks;
mod lessons;
mod market;
mod team;

pub use clocks::{Bonus, ClockLook, Mended};
pub use lessons::{LessonLook, Work};
pub use market::{Offer, TICKS_PER_DAY};
pub use team::TeamProgress;

use ff_api::{Refusal, TeamId};
use ff_base::{Bad, Reader, Wire};
use ff_content::{Amounts, ClockId, Condition, Content, How, ItemId, StageId, UnlockId};
use std::collections::BTreeMap;

/// What a team brings goods for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goal {
    Unlock(UnlockId),
    /// The big delivery that ends the stage the team is in.
    Stage,
    /// Mending a stopped guild clock.
    Clock(ClockId),
    /// A bonus for a clock the team mended. The first one is free: give nothing.
    Bonus(ClockId, Bonus),
}

/// Something a team reached.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Done {
    Unlocked(UnlockId),
    /// The team is now in this stage.
    StageReached(StageId),
    /// The last delivery is made.
    Finished,
    /// A task of a lesson, counted from 0.
    Task {
        unlock: UnlockId,
        task: u8,
    },
    Mended(ClockId),
    BonusSet(ClockId),
}

/// The one great clock of the world. All teams build its house by their great deliveries.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct GreatClock {
    /// How many parts of the house stand: as many stages as the leading team has completed.
    /// With all of them the clock runs again.
    pub built: u8,
    /// Each team's part of all that was brought, in whole percent.
    pub shares: Vec<(TeamId, u8)>,
    /// How many stages each team has completed, in the same order.
    pub stages: Vec<(TeamId, u8)>,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Progress {
    teams: BTreeMap<TeamId, TeamProgress>,
    /// The clocks that run again.
    clocks: BTreeMap<ClockId, Mended>,
}

impl Progress {
    pub fn new() -> Self {
        Self::default()
    }

    /// A new team, in the first stage and with everything that is there from the start.
    /// `delivery_pct`: see `set_delivery_pct`.
    pub fn add_team(&mut self, content: &Content, team: TeamId, delivery_pct: u16) -> Result<(), Refusal> {
        if self.teams.contains_key(&team) || !team::PCT.contains(&delivery_pct) {
            return Err(Refusal::Invalid {});
        }
        self.teams.insert(team, TeamProgress::new(content, delivery_pct).ok_or(Refusal::Invalid {})?);
        Ok(())
    }

    /// Follows from where the teams stand, so it is not saved.
    pub fn great_clock(&self, content: &Content) -> GreatClock {
        let work: Vec<_> = self.teams.iter().map(|(&t, p)| (t, p.delivered_work(content))).collect();
        let total: u128 = work.iter().map(|(_, (_, w))| u128::from(*w)).sum();
        let share = |w: u64| (u128::from(w) * 100).checked_div(total).unwrap_or(0) as u8;
        GreatClock {
            built: work.iter().map(|(_, (b, _))| *b).max().unwrap_or(0),
            shares: work.iter().map(|&(t, (_, w))| (t, share(w))).collect(),
            stages: work.iter().map(|&(t, (b, _))| (t, b)).collect(),
        }
    }

    /// The one team that is furthest with the great clock. None before a first stage, and between equals.
    pub fn leader(&self, content: &Content) -> Option<TeamId> {
        let work = |(&team, p): (&TeamId, &TeamProgress)| (p.delivered_work(content), team);
        let mut all: Vec<_> = self.teams.iter().map(work).collect();
        all.sort_unstable();
        let (first, team) = all.pop()?;
        (first.0 > 0 && all.last().is_none_or(|next| next.0 < first)).then_some(team)
    }

    pub fn team(&self, team: TeamId) -> Option<&TeamProgress> {
        self.teams.get(&team)
    }

    fn known(&self, team: TeamId) -> Result<&TeamProgress, Refusal> {
        self.teams.get(&team).ok_or(Refusal::NoSuchThing {})
    }

    fn change(&mut self, team: TeamId) -> Result<&mut TeamProgress, Refusal> {
        self.teams.get_mut(&team).ok_or(Refusal::NoSuchThing {})
    }

    /// How much of each product the big deliveries ask of this team, in percent. For small
    /// teams. More counts at once, less from the next stage on: otherwise goods that are
    /// delivered already would be lost, and a team could send members away just before it
    /// delivers.
    pub fn set_delivery_pct(&mut self, team: TeamId, pct: u16) -> Result<(), Refusal> {
        if !team::PCT.contains(&pct) {
            return Err(Refusal::Invalid {});
        }
        let team = self.change(team)?;
        team.next_pct = pct;
        team.delivery_pct = team.delivery_pct.max(pct);
        Ok(())
    }

    /// What is still missing, in the order of the content. It can be empty when
    /// the content asks less than it did. Then an empty `give` reaches the goal.
    pub fn wants(&self, content: &Content, team: TeamId, goal: Goal) -> Result<Amounts, Refusal> {
        let t = self.known(team)?;
        match goal {
            Goal::Unlock(u) => t.unlock_wants(content, u),
            Goal::Stage => t.stage_wants(content),
            Goal::Clock(c) => self.clock_wants(content, team, c, None),
            Goal::Bonus(c, b) => self.clock_wants(content, team, c, Some(b)),
        }
    }

    /// Hands goods over, all or nothing. Refused when it is more than what is wanted, so
    /// nothing is ever lost. The goal is reached with the last missing piece.
    pub fn give(
        &mut self,
        content: &Content,
        team: TeamId,
        goal: Goal,
        items: &Amounts,
    ) -> Result<Option<Done>, Refusal> {
        let mut left: BTreeMap<ItemId, u32> = self.wants(content, team, goal)?.into_iter().collect();
        for (item, amount) in items {
            // An item may be named more than once; together it still has to be wanted.
            let n = left.get_mut(item).ok_or(Refusal::Invalid {})?;
            *n = n.checked_sub(*amount).ok_or(Refusal::Invalid {})?;
        }
        let t = self.change(team)?;
        if left.values().any(|n| *n > 0) {
            for (item, amount) in items.iter().filter(|(_, n)| *n > 0) {
                let into = match goal {
                    Goal::Unlock(u) => t.paid().entry(u).or_default(),
                    Goal::Stage => t.delivered(),
                    Goal::Clock(c) | Goal::Bonus(c, _) => t.clock_paid.entry(c).or_default(),
                };
                *into.entry(*item).or_default() += amount;
            }
            return Ok(None);
        }
        Ok(Some(match goal {
            Goal::Unlock(u) => {
                t.grant(content, u);
                Done::Unlocked(u)
            }
            Goal::Stage => t.next(content),
            Goal::Clock(c) => self.clock_reached(content, team, c, None)?,
            Goal::Bonus(c, b) => self.clock_reached(content, team, c, Some(b))?,
        }))
    }

    /// Tells the lessons of this team that recipes were run. Call it for every machine and
    /// hand of the team.
    pub fn note(&mut self, content: &Content, team: TeamId, work: Work) -> Result<(), Refusal> {
        self.change(team)?.lessons.note(content, work);
        Ok(())
    }

    /// Ticks off every open task whose conditions are all true now. `holds` answers for
    /// what only the world knows: `Hold`, `Build`, `Join` and `Feed`. Once a second is enough.
    pub fn look(
        &mut self,
        content: &Content,
        team: TeamId,
        holds: impl FnMut(&Condition) -> bool,
    ) -> Result<Vec<Done>, Refusal> {
        Ok(self.change(team)?.lessons.look(content, holds))
    }

    pub fn teams(&self) -> impl Iterator<Item = TeamId> + '_ {
        self.teams.keys().copied()
    }

    /// Whether this team has a task that is not done yet.
    pub fn learns(&self, content: &Content, team: TeamId) -> bool {
        self.teams.get(&team).is_some_and(|t| t.lessons.is_open(content))
    }

    /// The lessons this team has begun, for showing them.
    pub fn lessons<'a>(&'a self, content: &'a Content, team: TeamId) -> impl Iterator<Item = LessonLook> + 'a {
        self.teams.get(&team).into_iter().flat_map(|t| t.lessons.look_at(content))
    }

    /// Whether this task, counted from 0, is ticked off.
    pub fn task_is_done(&self, team: TeamId, unlock: UnlockId, task: u8) -> bool {
        self.teams.get(&team).is_some_and(|t| t.lessons.is_done(unlock, task))
    }

    /// A plan found on an expedition. It costs nothing more. Call this before the plan is
    /// used up: it refuses a plan the team has already or can't use yet.
    pub fn find(&mut self, content: &Content, team: TeamId, unlock: UnlockId) -> Result<Done, Refusal> {
        let how = content.unlock(unlock).ok_or(Refusal::NoSuchThing {})?.how;
        let team = self.change(team)?;
        if how != How::Found {
            return Err(Refusal::NotPossibleHere {});
        }
        team.may_get(content, unlock)?;
        team.grant(content, unlock);
        Ok(Done::Unlocked(unlock))
    }

    /// Coins that come as a prize.
    pub fn reward(&mut self, team: TeamId, coins: u64) {
        if let Ok(t) = self.change(team) {
            t.coins = t.coins.saturating_add(coins);
        }
    }

    /// The plans and recipes that are only ever found and that this team could use now, in
    /// the order of the content.
    pub fn could_find<'a>(&'a self, content: &'a Content, team: TeamId) -> impl Iterator<Item = UnlockId> + 'a {
        let known = self.teams.get(&team);
        let ids = (0..content.unlocks.len()).map(|i| UnlockId(i as u16));
        let found = ids.filter(|u| content.unlock(*u).is_some_and(|u| u.how == How::Found));
        found.filter(move |u| known.is_some_and(|t| t.may_get(content, *u).is_ok()))
    }

    /// What the market sells to this team at this moment.
    pub fn offers(&self, content: &Content, team: TeamId, now: u64) -> Result<Vec<Offer>, Refusal> {
        Ok(self.known(team)?.offers(content, now))
    }

    /// Sells goods that left a bag or a belt. Returns the coins the team got for them.
    /// The caller checks that the team has a Market Hall within reach.
    pub fn sell(&mut self, content: &Content, team: TeamId, items: &Amounts) -> Result<u64, Refusal> {
        self.change(team)?.sell(content, items)
    }

    /// Coins that the market has worked out for a sale.
    pub fn earn(&mut self, team: TeamId, coins: u64) -> Result<(), Refusal> {
        self.change(team)?.earn(coins)
    }

    /// Buys from the market. Returns the coins paid. The caller hands the goods over, and
    /// checks before that there is room for them.
    pub fn buy(
        &mut self,
        content: &Content,
        team: TeamId,
        now: u64,
        item: ItemId,
        amount: u32,
    ) -> Result<u64, Refusal> {
        self.change(team)?.buy(content, now, item, amount)
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        (self.teams.len() as u32).put(out);
        for (id, team) in &self.teams {
            id.put(out);
            team.write(out);
        }
        (self.clocks.len() as u32).put(out);
        for (id, m) in &self.clocks {
            id.put(out);
            m.team.put(out);
            m.bonus.put(out);
        }
    }

    /// Reads what `write` made, at world time `now`. When it was written with other content,
    /// the reader must translate the numbers (`Reader::renumbered`).
    ///
    /// A team keeps what it reached, also when the content has changed. Goods brought for
    /// something that asks less now are paid out in coins, at what the market gives for them.
    /// Bytes from a damaged file never cause a panic, but noticing the damage is the work of the save file's checksums.
    pub fn read(content: &Content, now: u64, r: &mut Reader) -> Result<Self, Bad> {
        let mut teams = BTreeMap::new();
        for _ in 0..u32::get(r)? {
            let id = TeamId::get(r)?;
            if teams.last_key_value().is_some_and(|(last, _)| *last >= id) {
                return Err(Bad::Value);
            }
            let mut team = TeamProgress::read(r)?;
            team.settle(content, now)?;
            teams.insert(id, team);
        }
        let mut progress = Self { teams, clocks: BTreeMap::new() };
        progress.read_clocks(content, r)?;
        Ok(progress)
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_more;
