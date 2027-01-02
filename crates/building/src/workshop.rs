//! What belongs to one workshop, the ground it stands on, and what of the land it keeps for its team.

use crate::{line, Building, Shape};
use ff_api::{Box3, BuildKind, EntityId, Ground, TeamId};
use ff_base::Pos;
use ff_content::Content;
use std::collections::BTreeSet;

/// The side of a square of ground.
pub const SQUARE_MM: i32 = 1000;
/// What a machine needs free on each side so that somebody can work at it (starting value).
const ROOM_MM: i32 = 1000;

/// A square of ground: its low corner is at so many `SQUARE_MM` east and north.
pub type Square = (i32, i32);

/// Everything of a team that hangs together on one level: above the land, or in one level of a mine.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Workshop {
    pub team: TeamId,
    pub storey: u8,
    pub things: BTreeSet<EntityId>,
    /// The ground under it, with the room to work at its machines. Never what it only goes around.
    pub squares: BTreeSet<Square>,
}

/// The squares that a space reaches into.
pub(crate) fn squares_of(space: &Box3) -> impl Iterator<Item = Square> {
    let span = |low: i32, high: i32| low.div_euclid(SQUARE_MM)..=(high - 1).max(low).div_euclid(SQUARE_MM);
    let (x, z) = (span(space.low.x, space.high.x), span(space.low.z, space.high.z));
    x.flat_map(move |i| z.clone().map(move |k| (i, k)))
}

/// Wider by so much on all four sides.
pub(crate) fn wider(space: &Box3, by: i32) -> Box3 {
    Box3 {
        low: Pos::new(space.low.x - by, space.low.y, space.low.z - by),
        high: Pos::new(space.high.x + by, space.high.y, space.high.z + by),
    }
}

/// The same ground at any height.
pub(crate) fn column(space: &Box3) -> Box3 {
    Box3 { low: Pos { y: i32::MIN, ..space.low }, high: Pos { y: i32::MAX, ..space.high } }
}

/// Seen from above they share ground or touch.
fn meet(a: &Box3, b: &Box3) -> bool {
    a.low.x <= b.high.x && b.low.x <= a.high.x && a.low.z <= b.high.z && b.low.z <= a.high.z
}

/// Where something claims the place around it. Each machine claims one place, the one it stands at. Belts, shafts
/// and junctions claim none, however many they cross: they keep only their own bed.
pub fn claims_at(shape: &Shape) -> Option<Pos> {
    match shape {
        Shape::Block { kind: BuildKind::Machine { .. }, pos, .. } => Some(*pos),
        Shape::Block { .. } | Shape::Line { .. } => None,
    }
}

impl Building {
    fn is_machine(&self, entity: EntityId) -> bool {
        self.get(entity).is_some_and(|b| claims_at(&b.shape).is_some())
    }

    /// The space of something, with the room to work at it. A line gives a short box for each piece.
    pub(crate) fn beds(&self, entity: EntityId) -> Vec<Box3> {
        match self.get(entity).map(|b| &b.shape) {
            Some(Shape::Line { points, .. }) => line::boxes(points).collect(),
            Some(Shape::Block { .. }) => {
                let room = if self.is_machine(entity) { ROOM_MM } else { 0 };
                self.solid(entity).iter().map(|whole| wider(whole, room)).collect()
            }
            None => vec![],
        }
    }

    /// Blocks and lines that reach into `area`. Of a line it may be one that only comes near.
    pub(crate) fn things_near(&self, area: &Box3) -> BTreeSet<EntityId> {
        let both = [&self.grid, &self.line_grid].into_iter().flat_map(|grid| grid.overlapping(area));
        both.map(|(entity, _)| entity).collect()
    }

    fn storey(&self, ground: &dyn Ground, entity: EntityId) -> Option<(TeamId, u8)> {
        let built = self.get(entity)?;
        let at = match &built.shape {
            Shape::Block { pos, .. } => pos,
            Shape::Line { points, .. } => points.first()?,
        };
        Some((built.team, ground.storey(*at)))
    }

    /// The workshop that something belongs to: all of the team on the same level that touches, seen from above. So
    /// the roof belongs to the bench under it, and a belt to both of its ends. The room to work at a machine counts
    /// as a part of it.
    pub fn workshop(&self, ground: &dyn Ground, entity: EntityId) -> Option<Workshop> {
        let (team, storey) = self.storey(ground, entity)?;
        let mut all = Workshop { team, storey, things: BTreeSet::from([entity]), squares: BTreeSet::new() };
        let mut open = vec![entity];
        while let Some(at) = open.pop() {
            for bed in self.beds(at) {
                all.squares.extend(squares_of(&bed));
                for near in self.things_near(&column(&wider(&bed, ROOM_MM + 1))) {
                    if !all.things.contains(&near)
                        && self.storey(ground, near) == Some((team, storey))
                        && self.beds(near).iter().any(|b| meet(&bed, b))
                    {
                        all.things.insert(near);
                        open.push(near);
                    }
                }
            }
        }
        Some(all)
    }

    /// What keeps this space from everybody but its own team, the first by id. A machine keeps itself and the room
    /// to work at it, a roof what is under it, everything else only the space it fills. Nothing is kept by going
    /// around it, and nothing over or under a bridge.
    pub fn kept_by(&self, content: &Content, ground: &dyn Ground, team: TeamId, space: &Box3) -> Option<EntityId> {
        // A roof may be high above.
        let mut area = wider(space, ROOM_MM);
        area.high.y = i32::MAX;
        self.things_near(&area).into_iter().find(|entity| {
            let roof = matches!(self.get(*entity).map(|b| &b.shape),
                Some(Shape::Block { kind: BuildKind::Structure { id }, .. })
                    if content.structure(*id).is_some_and(|s| s.id.contains("roof") || s.id.contains("ridge")));
            self.get(*entity).is_some_and(|b| b.team != team)
                && self.beds(*entity).into_iter().any(|mut bed| {
                    if roof {
                        let sides = [(bed.low.x, bed.low.z), (bed.low.x, bed.high.z), (bed.high.x, bed.low.z)];
                        let land =
                            sides.into_iter().chain([(bed.high.x, bed.high.z)]).map(|(x, z)| ground.height(x, z));
                        bed.low.y = land.fold(bed.low.y, i32::min);
                    }
                    bed.overlaps(space)
                })
        })
    }
}
