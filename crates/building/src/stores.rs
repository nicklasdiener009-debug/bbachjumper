//! Which chests are in reach of somebody's hands: one rule for the server and for what a screen shows.

use crate::{Building, Kind};
use ff_api::Box3;
use ff_api::{EntityId, TeamId};
use ff_base::Pos;
use ff_content::{Content, MachineId};

/// No more stores than this work as one.
const MOST_AS_ONE: usize = 32;

/// Their rooms to work at them overlap or touch, on one floor.
fn side_by_side(a: &[Box3], b: &[Box3]) -> bool {
    let meet = |a: &Box3, b: &Box3| {
        a.low.x <= b.high.x
            && b.low.x <= a.high.x
            && a.low.z <= b.high.z
            && b.low.z <= a.high.z
            && a.low.y < b.high.y
            && b.low.y < a.high.y
    };
    a.iter().any(|a| b.iter().any(|b| meet(a, b)))
}

impl Building {
    /// The chests of this team that somebody here reaches, the nearest first, and after them those that stand
    /// beside one of these, or beside one that does: the chests of one store room work as one.
    pub fn chests_near(&self, content: &Content, team: TeamId, from: Pos, reach_mm: u64) -> Vec<EntityId> {
        let stores = content.machines.iter().enumerate().filter(|(_, m)| m.for_hands);
        let all = stores.flat_map(|(n, _)| self.of_team(team, Kind::Machine(MachineId(n as u16))));
        let far = |e: EntityId| self.distance(content, e, from).map(|far| (far, e));
        let mut all: Vec<(u64, EntityId)> = all.filter_map(far).collect();
        all.sort_unstable();
        let reached = all.iter().take_while(|(far, _)| *far <= reach_mm).count();
        if reached == 0 {
            return vec![];
        }
        let mut near: Vec<EntityId> = all[..reached].iter().map(|(_, e)| *e).collect();
        let mut others: Vec<(EntityId, Vec<Box3>)> = all[reached..].iter().map(|(_, e)| (*e, self.beds(*e))).collect();
        let mut at = 0;
        while at < near.len() && near.len() < MOST_AS_ONE {
            let beds = self.beds(near[at]);
            others.retain(|(other, there)| {
                let joins = near.len() < MOST_AS_ONE && side_by_side(&beds, there);
                if joins {
                    near.push(*other);
                }
                !joins
            });
            at += 1;
        }
        near
    }
}
