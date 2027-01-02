//! How something lies on uneven land: what makes a place too steep, and where feet have to go under it. The server asks
//! only the first. The feet are a picture: they stop nobody, and no save or message knows of them.

use crate::{block, foundation, solid, Building, Shape, LAND_MM, MOST_ABOVE_MM, MOST_UNDER_MM};
use ff_api::{Box3, BuildKind, EntityId, Ground};
use ff_base::Pos;
use ff_content::Content;
use std::collections::BTreeMap;

/// Less than this between the underside and the land is not seen.
const LEAST_MM: i32 = 40;
/// Feet stand so far inside the edge, and no further apart than this.
const INSIDE_MM: i32 = 250;
const APART_MM: i32 = 3000;
/// What is narrower has one row of feet.
const NARROW_MM: i32 = 900;
/// Floors stand on feet up to this height. Above it they are a storey, and nobody wants posts in the room below.
const FLOOR_FEET_MM: i32 = 1500;

/// The place under something where the land is worst.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Steep {
    /// On the land.
    pub at: Pos,
    /// How far the land lies above the underside there, or below it when negative.
    pub rises_mm: i32,
    /// How far it may.
    pub most_mm: i32,
}

/// A foot between the land, or a floor, and the underside of something.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Foot {
    /// What it stands on.
    pub at: Pos,
    pub high_mm: i32,
}

/// Where the land under something counts: the middle first, then all of the floor with its edges.
pub(crate) fn counts(pos: Pos, whole: &Box3) -> impl Iterator<Item = (i32, i32)> {
    let every = |low: i32, high: i32| (low..high).step_by(LAND_MM).chain([high]);
    let (z_low, z_high) = (whole.low.z, whole.high.z);
    let floor = every(whole.low.x, whole.high.x).flat_map(move |x| every(z_low, z_high).map(move |z| (x, z)));
    std::iter::once((pos.x, pos.z)).chain(floor)
}

/// How far the land may reach up into it.
pub(crate) fn most_under(content: &Content, kind: &BuildKind, size: Pos) -> i64 {
    let sinks = match kind {
        BuildKind::Structure { id } => content.structure(*id).is_some_and(|s| foundation(&s.id)),
        _ => false,
    };
    if sinks {
        i64::from(size.y)
    } else {
        MOST_UNDER_MM
    }
}

/// Places along one side, from edge to edge.
fn along(low: i32, high: i32) -> Vec<i32> {
    let wide = high - low;
    if wide < NARROW_MM {
        return vec![low + wide / 2];
    }
    let (first, last) = (low + INSIDE_MM, high - INSIDE_MM);
    let gaps = ((last - first + APART_MM - 1) / APART_MM).max(1);
    (0..=gaps).map(|i| first + (i64::from(last - first) * i64::from(i) / i64::from(gaps)) as i32).collect()
}

impl Building {
    /// Where and by how much the land is too high or too low for this here, for whoever wants to know why it is too
    /// steep. `None` when the land is not what is wrong.
    pub fn steep(&self, content: &Content, ground: &dyn Ground, kind: &BuildKind, pos: Pos, turn: u8) -> Option<Steep> {
        let (size, ..) = block(content, kind).ok()?;
        let whole = solid(content, kind, pos, size, turn).whole;
        let (up, down) = (most_under(content, kind, size), MOST_ABOVE_MM);
        let over = |above: i64| (-above - up).max(above - down);
        let land = |(x, z)| {
            let y = ground.floor(Pos::new(x, pos.y, z));
            (Pos::new(x, y, z), i64::from(pos.y) - i64::from(y))
        };
        let inside = counts(pos, &whole).filter(|(x, z)| ground.inside(*x, *z));
        let (at, above) = inside.map(land).max_by_key(|(_, above)| over(*above))?;
        let most = if above < 0 { up } else { -down };
        (over(above) > 0).then_some(Steep { at, rises_mm: -above as i32, most_mm: most as i32 })
    }

    /// The feet under something that stands, or would stand here: where the land falls away from it. What rests on
    /// another thing needs none.
    pub fn feet(&self, content: &Content, ground: &dyn Ground, kind: &BuildKind, pos: Pos, turn: u8) -> Vec<Foot> {
        let highest = match kind {
            BuildKind::Machine { .. } => MOST_ABOVE_MM as i32,
            BuildKind::Structure { .. } if crate::floor(content, kind) => FLOOR_FEET_MM,
            _ => return vec![],
        };
        let Ok((size, ..)) = block(content, kind) else { return vec![] };
        let whole = solid(content, kind, pos, size, turn).whole;
        let (low, high) = (whole.low, whole.high);
        let mut below = whole;
        (below.low.y, below.high.y) = (low.y - highest, low.y);
        // The tops of what stands beneath, and whether one can stand on them.
        let mut tops: BTreeMap<EntityId, (Box3, bool)> = BTreeMap::new();
        for (entity, whole) in self.grid.overlapping(&below) {
            let shape = self.get(entity).map(|b| &b.shape);
            let holds = matches!(shape, Some(Shape::Block { kind: BuildKind::Structure { .. }, .. }));
            if holds && whole.high.y == low.y && !matches!(kind, BuildKind::Machine { .. }) {
                return vec![];
            }
            tops.insert(entity, (whole, holds));
        }
        let (xs, zs) = (along(low.x, high.x), along(low.z, high.z));
        let mut feet = vec![];
        for (i, x) in xs.iter().enumerate() {
            for (k, z) in zs.iter().enumerate() {
                let edge = [0, xs.len() - 1].contains(&i) || [0, zs.len() - 1].contains(&k);
                let (mut on, mut free) = (ground.floor(Pos::new(*x, pos.y, *z)), true);
                // Only the highest thing there counts: what lies under a floor is no matter.
                for (b, holds) in tops.values() {
                    if (b.low.x..=b.high.x).contains(x) && (b.low.z..=b.high.z).contains(z) && b.high.y > on {
                        (on, free) = (b.high.y, *holds);
                    }
                }
                let high_mm = low.y.saturating_sub(on);
                if edge && free && (LEAST_MM..=highest).contains(&high_mm) {
                    feet.push(Foot { at: Pos::new(*x, on, *z), high_mm });
                }
            }
        }
        feet
    }
}
