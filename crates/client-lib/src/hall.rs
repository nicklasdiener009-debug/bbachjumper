//! The room around a machine for its page and for the display while walls are in hand: docs/plan/HALLS.md.

use crate::real::{metres, touch};
use ff_api::{Box3, BuildKind, EntityId};
use ff_base::Pos;
use ff_client_core::{Client, Shape, HALL_SQUARE_MM};
use ff_content::{MachineId, Touch, LIKES_MOST};
use ff_screens::{Hall, HallMachine, HallPart, HallPlan, HallWall};

/// While walls are in hand, the room of the nearest machine is told that stands this near.
const NEAR_MM: i32 = 24_000;
/// Above this height over the floor something belongs to a storey further up.
const STOREY_MM: i32 = 4000;

/// The room around a machine. `None` for one that belongs outdoors.
pub fn around(client: &Client, entity: EntityId) -> Option<Hall> {
    let (content, building) = (client.content(), client.building());
    let (id, pos) = machine(client, entity)?;
    let kind = content.machine(id)?;
    let view = building.hall(content, entity)?;
    let parts = (content.halls.iter().zip(view.hall.steps()).zip(view.promises.steps()))
        .zip(view.shares.into_iter().zip(kind.hall))
        .map(|(((quality, step), promise), (share, likes))| {
            let at = |step: u8| match usize::from(step).checked_sub(1).and_then(|s| quality.steps.get(s)) {
                Some(gives) => touch(&gives.part(likes, LIKES_MOST)),
                None => touch(&Touch::default()),
            };
            let from = quality.from_pct.to_vec();
            let (gives, then) = (at(promise), at(promise + 1));
            HallPart { id: quality.id.clone(), step, promise, share, from, likes, gives, then }
        })
        .collect();

    let here = |b: &Box3| b.low.y < pos.y + STOREY_MM;
    let flat = |b: &Box3| [b.low.x, b.low.z, b.high.x, b.high.z].map(metres);
    let walls = view.walls.iter().filter(|w| here(&w.space));
    let of_kind = |e: EntityId| machine(client, e).and_then(|(id, _)| content.machine(id));
    let stands = |e: &EntityId| {
        let likes = of_kind(*e).is_some_and(|m| m.hall != [0; 3]);
        Some(HallMachine { at: flat(&building.solid(*e)?), own: *e == entity, likes })
    };
    let mut machines: Vec<HallMachine> = view.inside.iter().filter_map(stands).collect();
    if machines.is_empty() {
        // Without walls nobody knows what else belongs to the room.
        machines.extend(stands(&entity));
    }
    Some(Hall {
        machine: kind.id.clone(),
        parts,
        closed: view.gap.is_none(),
        roof_pct: view.roof_pct,
        high: view.gap.is_some_and(|gap| gap.y > pos.y + STOREY_MM),
        kin: view.kin.map_or_else(String::new, |g| g.id().to_owned()),
        plan: HallPlan {
            floor: rows(&view.floor),
            bare: rows(&view.bare),
            walls: walls.map(|w| HallWall { at: flat(&w.space), gives: w.gives }).collect(),
            openings: view.openings().iter().map(|(a, b)| [a.x, a.z, b.x, b.z].map(metres)).collect(),
            machines,
        },
    })
}

/// The room that somebody is most likely building who has a wall or a roof in hand: that of the nearest own machine
/// which makes something of one.
pub fn being_built(client: &Client) -> Option<Hall> {
    if !client.holds_hall_piece() {
        return None;
    }
    let [x, y, z] = client.me().feet.map(|m| (m * 1000.0) as i32);
    let reach = Pos::new(NEAR_MM, NEAR_MM, NEAR_MM);
    let feet = Pos::new(x, y, z);
    let area = Box3 { low: feet.plus(Pos::new(-reach.x, -reach.y, -reach.z)), high: feet.plus(reach) };
    let ours = |e: &EntityId| client.building().get(*e).is_some_and(|b| b.team == client.team());
    let likes = |e: EntityId| {
        let (id, pos) = machine(client, e)?;
        client.content().machine(id).filter(|m| m.hall != [0; 3])?;
        Some((pos.distance(feet), e))
    };
    let near = client.building().blocks_near(&area).filter(ours).filter_map(likes).min();
    around(client, near?.1)
}

fn machine(client: &Client, entity: EntityId) -> Option<(MachineId, Pos)> {
    match client.building().get(entity)?.shape {
        Shape::Block { kind: BuildKind::Machine { id }, pos, .. } => Some((id, pos)),
        _ => None,
    }
}

/// Squares by x and z as rows from west to east.
fn rows(squares: &[(i32, i32)]) -> Vec<[i32; 3]> {
    const { assert!(HALL_SQUARE_MM == 500, "the menus draw squares of half a metre") };
    let mut sorted: Vec<(i32, i32)> = squares.iter().map(|(x, z)| (*z, *x)).collect();
    sorted.sort_unstable();
    let mut rows: Vec<[i32; 3]> = vec![];
    for (z, x) in sorted {
        match rows.last_mut() {
            Some([row, first, count]) if *row == z && *first + *count == x => *count += 1,
            _ => rows.push([z, x, 1]),
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    #[test]
    fn squares_become_rows() {
        let squares = [(1, 5), (2, 5), (2, 6), (3, 5), (5, 5)];
        assert_eq!(super::rows(&squares), [[5, 1, 3], [5, 5, 1], [6, 2, 1]]);
    }
}
