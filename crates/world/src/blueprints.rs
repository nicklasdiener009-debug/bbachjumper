//! Blueprint hunting: old machines lie broken in ruins, old workshops and wrecks. Whoever
//! stays by one for a while works out how it was built, and their team has the plan.
//!
//! It takes no command: one stands there. Each place gives each team one plan, once. A plan
//! is one that is only ever found, and that the team could use now. While there is none, the
//! search waits, and nothing is used up. What was learned is never lost.

use crate::{LoadError, World};
use ff_api::{Audience, Event, PlayerId, TeamId};
use ff_base::{wire_struct, Pos, Rng, STEPS_PER_SECOND};
use ff_content::UnlockId;
use std::collections::{BTreeMap, BTreeSet};

/// No save holds more seconds of searching.
const MOST_SECONDS: u32 = 1_000_000;
/// Nor more places for a team, so that they always fit into one message.
const MOST_PLACES: usize = 1024;

wire_struct! {
    /// What one team has done at old machines. Places by their x and z.
    #[derive(Default)]
    pub struct Hunt {
        pub searched: BTreeSet<(i32, i32)>,
        /// Seconds of searching at places that have not given their plan yet.
        pub under: BTreeMap<(i32, i32), u32>,
    }
}

pub(crate) type Hunts = BTreeMap<TeamId, Hunt>;

impl World {
    pub fn hunt(&self, team: TeamId) -> Option<&Hunt> {
        self.hunts.get(&team)
    }

    /// The old machine that this player stands at and that the team has not learned from, and
    /// how far the search is in percent. 100: there is nothing the team could make of it yet.
    pub fn searching(&self, player: PlayerId) -> Option<((i32, i32), u8)> {
        // Nothing is learned in an expedition round, where the world does not go on like this.
        if self.expedition.is_some() {
            return None;
        }
        let p = self.players.get(player)?;
        let at = self
            .map
            .old_machines()
            .map(|p| (p.x, p.z))
            .find(|at| self.by(self.eyes_of(player).unwrap_or(p.pos), *at))?;
        let hunt = self.hunts.get(&p.team);
        if hunt.is_some_and(|h| h.searched.contains(&at)) {
            return None;
        }
        let done = hunt.and_then(|h| h.under.get(&at)).copied().unwrap_or(0);
        Some((at, (u64::from(done) * 100 / self.search_seconds()).min(100) as u8))
    }

    fn search_seconds(&self) -> u64 {
        self.number("blueprint_search_seconds", 30).max(1)
    }

    /// Over the ground: a place has no height.
    fn by(&self, pos: Pos, at: (i32, i32)) -> bool {
        let reach = self.number("blueprint_reach_m", 8) * 1000;
        Pos::new(at.0, pos.y, at.1).within(pos, reach)
    }

    /// Once a second.
    pub(crate) fn hunt_blueprints(&mut self) {
        if !self.step.is_multiple_of(STEPS_PER_SECOND) {
            return;
        }
        // Who is at which old machine, counted by team.
        let mut there = BTreeMap::<(TeamId, (i32, i32)), (u32, &str)>::new();
        let map = std::sync::Arc::clone(&self.map);
        for (id, p) in self.players.all() {
            if !p.here || p.put_away || self.fights.has_fallen(id) {
                continue;
            }
            let study = self.able(id, ff_content::Ability::QuickStudy);
            let counts = if study { self.number_of(id, "skill_study", 1).clamp(1, 10) as u32 } else { 1 };
            // A clockwork spider looks at it for whoever steers it.
            let eyes = self.eyes_of(id).unwrap_or(p.pos);
            if let Some(at) = map.old_machines().find(|m| self.by(eyes, (m.x, m.z))) {
                there.entry((p.team, (at.x, at.z))).or_insert((0, at.kind.as_str())).0 += counts;
            }
        }
        let need = self.search_seconds() as u32;
        let most = self.number("blueprint_most_helpers", 4).max(1) as u32;
        for ((team, at), (members, kind)) in there {
            let hunt = self.hunts.entry(team).or_default();
            let full = hunt.searched.len() + hunt.under.len() >= MOST_PLACES && !hunt.under.contains_key(&at);
            if hunt.searched.contains(&at) || full {
                continue;
            }
            let seconds = hunt.under.entry(at).or_default();
            *seconds = seconds.saturating_add(members.min(most)).min(need);
            if *seconds >= need {
                self.learn_from(team, at, kind);
            }
        }
    }

    fn learn_from(&mut self, team: TeamId, at: (i32, i32), kind: &str) {
        let content = std::sync::Arc::clone(&self.content);
        let all: Vec<UnlockId> = self.progress.could_find(&content, team).collect();
        let whole = kind != "ruin";
        let plan = |u: &UnlockId| content.unlock(*u).is_some_and(|u| u.id.starts_with("plan_") == whole);
        let mut pool: Vec<UnlockId> = all.iter().copied().filter(plan).collect();
        if pool.is_empty() {
            pool = all;
        }
        if pool.is_empty() {
            return;
        }
        let mut rng = Rng::new(self.seed, &format!("blueprint {} {} {}", at.0, at.1, team.0));
        let unlock = pool[rng.below(pool.len() as u64) as usize];
        if self.progress.find(&content, team, unlock).is_ok() {
            let hunt = self.hunts.entry(team).or_default();
            hunt.under.remove(&at);
            hunt.searched.insert(at);
            let there = self.players.all().filter(|(_, p)| p.team == team && p.here && self.by(p.pos, at));
            for player in there.map(|(id, _)| id).collect::<Vec<_>>() {
                self.practise(player, crate::skills::EXPLORING, "skill_for_old_machine");
            }
            self.events.push((Audience::Team { team }, Event::Unlocked { unlock }));
        }
    }

    /// For a save: only teams that exist, places on the land, and bounded numbers.
    pub(crate) fn hunts_fit(&self) -> Result<(), LoadError> {
        let land = self.map.land();
        let bad = |(team, h): (&TeamId, &Hunt)| {
            self.progress.team(*team).is_none()
                || h.searched.len() + h.under.len() > MOST_PLACES
                || h.under.values().any(|s| *s > MOST_SECONDS)
                || h.searched.iter().chain(h.under.keys()).any(|(x, z)| !land.inside(*x, *z))
        };
        if self.hunts.iter().any(bad) {
            return Err("blueprints: they don't fit to the rest".into());
        }
        Ok(())
    }
}
