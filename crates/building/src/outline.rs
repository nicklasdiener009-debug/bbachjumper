//! What the outline of something that is raised by hand needs to know: how large it is, and what goes into it.

use ff_api::{Box3, BuildKind};
use ff_base::Pos;
use ff_content::{Amounts, Content, ItemId};
use std::collections::BTreeMap;

/// Whether this is set up piece by piece: machines, and what houses are made of.
pub fn is_raised(content: &Content, kind: &BuildKind) -> bool {
    match kind {
        BuildKind::Machine { .. } => true,
        BuildKind::Structure { id } => content.structure(*id).is_some_and(|s| s.raised),
        BuildKind::Junction { .. } | BuildKind::Vehicle { .. } => false,
    }
}

/// Whether this is too heavy for a few blows of the hammer: a machine of at least so many cubic metres.
pub fn is_heavy(content: &Content, kind: &BuildKind, from_m3: u64) -> bool {
    const MM3: u128 = 1_000_000_000;
    let Ok((size, ..)) = crate::block(content, kind) else { return false };
    let room: u128 = [size.x, size.y, size.z].map(|mm| u128::from(mm.unsigned_abs())).iter().product();
    matches!(kind, BuildKind::Machine { .. }) && room >= u128::from(from_m3) * MM3
}

/// The space it will take. `None` for something this content doesn't have.
pub fn outline_space(content: &Content, kind: &BuildKind, pos: Pos, turn: u8) -> Option<Box3> {
    let (size, ..) = crate::block(content, kind).ok()?;
    Some(Box3::standing(pos, size, turn))
}

/// Whether two outlines are in each other's way: where buildings would be too, so walls may meet at a corner.
pub fn outlines_clash(content: &Content, a: (&BuildKind, Pos, u8), b: (&BuildKind, Pos, u8)) -> bool {
    let space = |(kind, pos, turn): (&BuildKind, Pos, u8)| outline_space(content, kind, pos, turn);
    let (Some(one), Some(other)) = (space(a), space(b)) else { return false };
    let structure = |kind: &BuildKind| matches!(kind, BuildKind::Structure { .. });
    one.overlaps(&other) && !(structure(a.0) && structure(b.0) && crate::joined(&one, &other))
}

/// What of its price isn't in it yet, in the order of the price.
pub fn still_missing(content: &Content, kind: &BuildKind, fitted: &BTreeMap<ItemId, u32>) -> Amounts {
    let Ok((_, price, _)) = crate::block(content, kind) else { return Amounts::new() };
    let left = |(item, n): &(ItemId, u32)| (*item, n.saturating_sub(fitted.get(item).copied().unwrap_or(0)));
    price.iter().map(left).filter(|(_, n)| *n > 0).collect()
}
