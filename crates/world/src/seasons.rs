//! "While you were away" and the season contests between teams.
//!
//! Both rest on one count per team: what its machines have made since the world began, and what raiders
//! have taken. A player who leaves takes a picture of that count with them, and is told the difference
//! when they come back.
//!
//! Once the great clock runs, every season of the year is a contest: who makes the most of one good of
//! the market. Who reaches the bar and stands first wins a building piece that nothing else gives, and
//! when a team has them all, coins. The bar lets a team alone in its world win too. A smaller team is
//! counted up by the same measure that makes its deliveries smaller.
//!
//! Numbers: `contest_*` and `away_summary_minutes` in the balance data; seasons last `season_minutes`.

use crate::{LoadError, World};
use ff_api::{Audience, Event, PlayerId, TeamId};
use ff_base::{wire_struct, STEPS_PER_SECOND, TICKS_PER_SECOND};
use ff_content::{ItemId, UnlockId};
use std::collections::BTreeMap;

/// Kinds of goods named in one summary. The most come first.
const MOST_TOLD: usize = 12;
/// Every so often all hear how the contest stands.
const TELL_EVERY_STEPS: u64 = 10 * STEPS_PER_SECOND;

type Goods = BTreeMap<ItemId, u64>;

wire_struct! {
    /// What raiders have done to a team, ever.
    #[derive(Default)]
    pub struct Raided {
        pub lost: Goods,
        pub walls: u32,
    }
}

wire_struct! {
    /// How the count stood when a player left.
    #[derive(Default)]
    pub struct Absence {
        pub step: u64,
        pub made: Goods,
        pub raided: Raided,
    }
}

wire_struct! {
    /// The contest that runs: the season it is, counted from the start of the world, and what each team
    /// had made of its good when it began.
    pub struct Contest {
        pub season: u64,
        pub item: ItemId,
        pub base: BTreeMap<TeamId, u64>,
    }
}

wire_struct! {
    #[derive(Default)]
    pub struct Seasons {
        pub made: BTreeMap<TeamId, Goods>,
        pub raided: BTreeMap<TeamId, Raided>,
        pub away: BTreeMap<PlayerId, Absence>,
        pub contest: Option<Contest>,
        pub wins: BTreeMap<TeamId, u32>,
    }
}

impl Seasons {
    pub(crate) fn is_empty(&self) -> bool {
        self.made.is_empty()
            && self.raided.is_empty()
            && self.away.is_empty()
            && self.contest.is_none()
            && self.wins.is_empty()
    }
}

/// The most of `now` over `then`, at most `MOST_TOLD`.
fn since(now: &Goods, then: &Goods) -> Vec<(ItemId, u32)> {
    let more = now.iter().map(|(&item, &n)| (item, n.saturating_sub(then.get(&item).copied().unwrap_or(0))));
    let mut more: Vec<_> = more.filter(|(_, n)| *n > 0).collect();
    more.sort_by_key(|&(item, n)| (std::cmp::Reverse(n), item));
    more.into_iter().take(MOST_TOLD).map(|(item, n)| (item, u32::try_from(n).unwrap_or(u32::MAX))).collect()
}

impl World {
    /// Contests that a team has won.
    pub fn contests_won(&self, team: TeamId) -> u32 {
        self.seasons.wins.get(&team).copied().unwrap_or(0)
    }

    /// Count what the machines have just finished, for the team whose site they stand on.
    pub(crate) fn tally_made(&mut self) {
        for (site, (team, _)) in &self.sites.held {
            for (_, recipe, runs) in self.factory.finished(*site) {
                let Some(recipe) = self.content.recipe(recipe) else { continue };
                let made = self.seasons.made.entry(*team).or_default();
                for (item, amount) in &recipe.outputs {
                    let n = made.entry(*item).or_default();
                    *n = n.saturating_add(u64::from(*amount) * u64::from(runs));
                }
            }
        }
    }

    pub(crate) fn tally_lost(&mut self, team: TeamId, item: ItemId, amount: u64) {
        if self.progress.team(team).is_none() {
            return;
        }
        let n = self.seasons.raided.entry(team).or_default().lost.entry(item).or_default();
        *n = n.saturating_add(amount);
    }

    pub(crate) fn tally_wall(&mut self, team: TeamId) {
        if self.progress.team(team).is_none() {
            return;
        }
        let walls = &mut self.seasons.raided.entry(team).or_default().walls;
        *walls = walls.saturating_add(1);
    }

    pub(crate) fn note_absence(&mut self, player: PlayerId, team: TeamId) {
        // Visitors from other worlds have no team here that makes anything.
        if self.expedition.is_some() || self.progress.team(team).is_none() || self.is_guest(player) {
            return;
        }
        let made = self.seasons.made.get(&team).cloned().unwrap_or_default();
        let raided = self.seasons.raided.get(&team).cloned().unwrap_or_default();
        self.seasons.away.insert(player, Absence { step: self.step, made, raided });
    }

    /// Machines of the team that stand still behind a broken safety pin.
    fn broken_pins(&self, team: TeamId) -> u32 {
        let machines = (0..self.content.machines.len())
            .map(|n| ff_building::Kind::Machine(ff_content::MachineId(n as u16)))
            .flat_map(|kind| self.building.of_team(team, kind));
        let broken = |e| self.factory.view(&self.content, e).is_some_and(|v| v.state == ff_factory::State::PinBroken);
        u32::try_from(machines.filter(|e| broken(*e)).count()).unwrap_or(u32::MAX)
    }

    /// Somebody who was long enough away hears what has happened to the team's factory.
    pub(crate) fn tell_absence(&mut self, player: PlayerId, team: TeamId) {
        let Some(was) = self.seasons.away.remove(&player) else { return };
        let minutes = self.step.saturating_sub(was.step) / (60 * STEPS_PER_SECOND);
        if minutes < self.number("away_summary_minutes", 10) {
            return;
        }
        let none = Goods::new();
        let made = since(self.seasons.made.get(&team).unwrap_or(&none), &was.made);
        let now = self.seasons.raided.get(&team).cloned().unwrap_or_default();
        let lost = since(&now.lost, &was.raided.lost);
        let walls = now.walls.saturating_sub(was.raided.walls);
        let pins = self.broken_pins(team);
        if made.is_empty() && lost.is_empty() && walls == 0 && pins == 0 {
            return;
        }
        let minutes = u32::try_from(minutes).unwrap_or(u32::MAX);
        self.tell(player, Event::WhileAway { minutes, made, lost, walls, pins });
    }

    fn contest_ticks(&self) -> Option<u64> {
        self.content.season_ticks().filter(|t| *t > 0)
    }

    fn clock_runs(&self) -> bool {
        usize::from(self.progress.great_clock(&self.content).built) >= self.content.stages.len()
    }

    /// The good of the contest of a season, one of those the market prices, in turn.
    fn contest_good(&self, season: u64) -> Option<ItemId> {
        let goods: Vec<ItemId> = self.market.as_ref()?.goods().collect();
        goods.get((season % goods.len().max(1) as u64) as usize).copied()
    }

    /// How many of a good a team has to make in one season to be able to win.
    fn contest_bar(&self, item: ItemId) -> u32 {
        let value = self.content.item(item).map_or(1, |i| u64::from(i.value)).max(1);
        u32::try_from((self.number("contest_bar_worth", 20_000) / value).max(1)).unwrap_or(u32::MAX)
    }

    /// What each team has made of the contest's good since it began, counted by its size.
    fn scores(&self, contest: &Contest) -> Vec<(TeamId, u32, u32)> {
        let score = |team: TeamId| {
            let made = self.seasons.made.get(&team).and_then(|m| m.get(&contest.item)).copied().unwrap_or(0);
            let made = made.saturating_sub(contest.base.get(&team).copied().unwrap_or(0));
            let members = self.players.all().filter(|(id, p)| p.team == team && !self.is_guest(*id)).count();
            let pct = u64::from(self.delivery_pct(members.max(1))).max(1);
            u32::try_from(made.saturating_mul(100) / pct).unwrap_or(u32::MAX)
        };
        let mut teams: Vec<TeamId> = self.players.all().map(|(_, p)| p.team).filter(|t| t.0 < 1 << 15).collect();
        teams.sort_unstable();
        teams.dedup();
        teams.retain(|t| self.progress.team(*t).is_some());
        teams.into_iter().map(|t| (t, score(t), self.contests_won(t))).collect()
    }

    fn contest_news(&self) -> Option<Event> {
        let contest = self.seasons.contest.as_ref()?;
        let ends = (contest.season + 1).saturating_mul(self.contest_ticks()?);
        let left_s = u32::try_from(ends.saturating_sub(self.tick()) / TICKS_PER_SECOND).unwrap_or(u32::MAX);
        let bar = self.contest_bar(contest.item);
        Some(Event::Contest { item: contest.item, bar, left_s, teams: self.scores(contest) })
    }

    /// The first prize of the contests that the team hasn't got.
    fn next_prize(&self, team: TeamId) -> Option<UnlockId> {
        let has = self.progress.team(team)?;
        let ids = (0..self.content.unlocks.len()).map(|i| UnlockId(i as u16));
        let prizes = ids.filter(|u| self.content.unlock(*u).is_some_and(|u| u.id.starts_with("prize_")));
        prizes.filter(|u| !has.unlocked().contains(u)).min_by_key(|u| self.content.unlock(*u).map_or(0, |u| u.order))
    }

    fn settle_contest(&mut self, contest: &Contest) {
        let scores = self.scores(contest);
        let bar = self.contest_bar(contest.item);
        let Some(best) = scores.iter().map(|s| s.1).max().filter(|best| *best >= bar) else { return };
        for (team, _, _) in scores.into_iter().filter(|s| s.1 == best) {
            *self.seasons.wins.entry(team).or_default() += 1;
            let content = std::sync::Arc::clone(&self.content);
            let prize = self.next_prize(team).filter(|u| self.progress.award(&content, team, *u).is_ok());
            if prize.is_none() {
                let coins = self.number("contest_coins", 5_000);
                self.progress.reward(team, coins);
            }
            if let Some(unlock) = prize {
                self.events.push((Audience::Team { team }, Event::Unlocked { unlock }));
            }
            self.events.push((Audience::World {}, Event::ContestWon { team, item: contest.item, prize }));
        }
    }

    /// Once a factory tick, after `tally_made`.
    pub(crate) fn tick_contest(&mut self) {
        let Some(ticks) = self.contest_ticks() else { return };
        let tick = self.tick();
        let season = tick / ticks;
        if self.seasons.contest.as_ref().is_some_and(|c| c.season != season) {
            let over = self.seasons.contest.take().expect("just seen");
            // From a later season: the length of the seasons has changed, and nobody has won it.
            if over.season < season {
                self.settle_contest(&over);
            }
        }
        // A contest begins with a season, so that all have the same time.
        if tick.is_multiple_of(ticks) && self.seasons.contest.is_none() && self.clock_runs() {
            let Some(item) = self.contest_good(season) else { return };
            let base = self.seasons.made.iter().filter_map(|(t, m)| Some((*t, *m.get(&item)?))).collect();
            self.seasons.contest = Some(Contest { season, item, base });
        }
        if tick.is_multiple_of(TELL_EVERY_STEPS / STEPS_PER_SECOND * TICKS_PER_SECOND) {
            if let Some(news) = self.contest_news() {
                self.events.push((Audience::World {}, news));
            }
        }
    }

    pub(crate) fn tell_contest(&mut self, player: PlayerId) {
        if let Some(news) = self.contest_news() {
            self.tell(player, news);
        }
    }

    /// For a save: only teams that exist and players that are known.
    pub(crate) fn seasons_fit(&self) -> Result<(), LoadError> {
        let s = &self.seasons;
        let teams = s.made.keys().chain(s.raided.keys()).chain(s.wins.keys());
        let teams = teams.chain(s.contest.iter().flat_map(|c| c.base.keys()));
        let unknown_team = teams.into_iter().any(|t| self.progress.team(*t).is_none());
        let unknown_player = s.away.iter().any(|(id, a)| self.players.get(*id).is_none() || a.step > self.step);
        if unknown_team || unknown_player {
            return Err("seasons: they don't fit to the rest".into());
        }
        Ok(())
    }
}
