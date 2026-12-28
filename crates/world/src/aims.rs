//! The goal that a team has set for itself on the road through the stages. It changes no rule: it tells everybody of the
//! team what to work for, and is gone once it is reached.

use crate::commands::Who;
use crate::World;
use ff_api::{Aim, Audience, Event, Refusal, TeamId};

impl World {
    /// What this team works towards. `None` also when it has got there.
    pub fn team_aim(&self, team: TeamId) -> Option<Aim> {
        self.aims.get(&team).copied().filter(|&at| self.is_ahead(team, at))
    }

    /// Whether the team has this still before it. Unlocks that aren't paid for can't be worked for.
    fn is_ahead(&self, team: TeamId, at: Aim) -> bool {
        let Some(t) = self.progress.team(team) else { return false };
        match at {
            Aim::Unlock { unlock } => {
                self.content.unlock(unlock).is_some_and(|u| u.is_bought()) && !t.unlocked().contains(&unlock)
            }
            Aim::Delivery { stage } => {
                let order = |s| self.content.stage(s).map(|s| s.order);
                !t.finished() && order(stage).is_some_and(|o| order(t.stage()).is_some_and(|now| now <= o))
            }
        }
    }

    pub(crate) fn set_aim(&mut self, who: Who, at: Option<Aim>) -> Result<(), Refusal> {
        if at.is_some_and(|at| !self.is_ahead(who.team, at)) {
            return Err(Refusal::Invalid {});
        }
        if at == self.team_aim(who.team) {
            return Ok(());
        }
        match at {
            Some(at) => self.aims.insert(who.team, at),
            None => self.aims.remove(&who.team),
        };
        self.events.push((Audience::Team { team: who.team }, Event::AimSet { player: who.id, at }));
        Ok(())
    }

    /// After something was reached: a goal that lies behind the team is forgotten.
    pub(crate) fn settle_aims(&mut self) {
        let mut aims = std::mem::take(&mut self.aims);
        aims.retain(|team, at| self.is_ahead(*team, *at));
        self.aims = aims;
    }
}
