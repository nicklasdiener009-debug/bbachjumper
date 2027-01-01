//! Who is open to raids. A home is peaceful until all its owners agree, and again as soon as one of them no longer
//! does and nothing is pending.

use super::{Homes, Incidents, No, Phase, Settled};
use ff_api::{PlayerId, TeamId};

impl Incidents {
    pub fn is_open(&self, team: TeamId) -> bool {
        self.homes.get(&team).is_some_and(|h| h.open)
    }

    pub fn has_agreed(&self, team: TeamId, player: PlayerId) -> bool {
        self.homes.get(&team).is_some_and(|h| h.agreed.contains(&player))
    }

    /// True once all have agreed and the home is open.
    pub fn agree(&mut self, homes: &impl Homes, team: TeamId, player: PlayerId) -> Result<bool, No> {
        if homes.is_private() {
            return Err(No::Private);
        }
        let owners = homes.owners(team);
        if !owners.contains(&player) {
            return Err(No::Nothing);
        }
        let home = self.homes.entry(team).or_default();
        home.agreed.retain(|p| owners.contains(p));
        home.agreed.insert(player);
        home.peace.remove(&player);
        home.open |= owners.iter().all(|p| home.agreed.contains(p));
        Ok(home.open)
    }

    /// At once if nothing is pending, else as soon as that is settled. Until then the home stays as open as it was.
    pub fn ask_peace(&mut self, homes: &impl Homes, team: TeamId, player: PlayerId) -> Result<Vec<Settled>, No> {
        if !self.has_agreed(team, player) || !homes.owners(team).contains(&player) {
            return Err(No::Nothing);
        }
        let home = self.homes.entry(team).or_default();
        if !home.open {
            home.agreed.remove(&player);
            return Ok(vec![]);
        }
        home.peace.insert(player);
        Ok(self.make_peace(homes))
    }

    /// Somebody of this home wants peace, or is new and never agreed.
    pub fn wants_peace(&self, homes: &impl Homes, team: TeamId) -> bool {
        let Some(home) = self.homes.get(&team).filter(|h| h.open) else { return false };
        let owners = homes.owners(team);
        owners.is_empty() || !home.peace.is_empty() || owners.iter().any(|p| !home.agreed.contains(p))
    }

    /// It is being raided, or owes an answer for a raid of its own.
    pub fn is_tied(&self, team: TeamId) -> bool {
        self.running.values().any(|i| i.of == team || i.on == team && i.phase == Phase::Out {})
    }

    /// Who left the team has no say any more, and has to agree anew if they come back.
    pub(super) fn forget_who_left(&mut self, homes: &impl Homes) {
        for (team, home) in &mut self.homes {
            let owners = homes.owners(*team);
            home.agreed.retain(|p| owners.contains(p));
            home.peace.retain(|p| owners.contains(p));
        }
    }

    pub(super) fn make_peace(&mut self, homes: &impl Homes) -> Vec<Settled> {
        let open: Vec<TeamId> = self.homes.iter().filter(|(_, h)| h.open).map(|(team, _)| *team).collect();
        let free = |team: &TeamId| homes.is_private() || self.wants_peace(homes, *team) && !self.is_tied(*team);
        let now: Vec<TeamId> = open.into_iter().filter(free).collect();
        for team in &now {
            let home = self.homes.entry(*team).or_default();
            home.open = false;
            for player in std::mem::take(&mut home.peace) {
                home.agreed.remove(&player);
            }
        }
        now.into_iter().map(|team| Settled::Peaceful { team }).collect()
    }
}
