//! Which chests are in reach of somebody's hands: one rule for the server and for what a screen shows.

use crate::{Building, Kind};
use ff_api::{EntityId, TeamId};
use ff_base::Pos;
use ff_content::{Content, MachineId, MachineKind};

impl Building {
    /// The chests of this team that somebody here reaches, the nearest first.
    pub fn chests_near(&self, content: &Content, team: TeamId, from: Pos, reach_mm: u64) -> Vec<EntityId> {
        let stores = content.machines.iter().enumerate().filter(|(_, m)| m.kind == MachineKind::Storage && m.slots > 0);
        let all = stores.flat_map(|(n, _)| self.of_team(team, Kind::Machine(MachineId(n as u16))));
        let far = |e: EntityId| self.distance(content, e, from).filter(|far| *far <= reach_mm).map(|far| (far, e));
        let mut near: Vec<(u64, EntityId)> = all.filter_map(far).collect();
        near.sort_unstable();
        near.into_iter().map(|(_, e)| e).collect()
    }
}
