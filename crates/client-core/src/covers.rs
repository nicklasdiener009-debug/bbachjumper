//! The skins of Hedgeweavers as the server told them: what the own body walks on and into, and the fields of heights
//! that draw them. The rule of walking and the surface are those of `ff-building`, which the server uses.

use ff_api::{EntityId, Ground};
use ff_base::Pos;
use ff_building::{by_passage, Cover, Skins, Walks, Woven, SQUARE_MM};
use ff_protocol::{ServerMessage, SkinNow, SkinRun};
use std::collections::BTreeMap;

/// No more skins than this are kept, and none further out than this many squares or higher than this.
const MOST_SKINS: usize = 256;
const FARTHEST: i32 = 1 << 20;
const HIGHEST_MM: i32 = 1 << 28;
/// Most squares of the rectangle around a skin.
const MOST_AROUND: u32 = 1_000_000;

/// One skin.
struct Shaped {
    at: Pos,
    low: (i32, i32),
    columns: i32,
    mine: bool,
    door: Option<(i32, i32)>,
    cover: Cover,
    /// The squares in the order in which they grow.
    order: Vec<(i32, i32)>,
    now: SkinNow,
    grown: u32,
    change: u32,
}

/// The first parts of a shape that hasn't arrived whole.
struct Coming {
    at: Pos,
    low: (i32, i32),
    columns: i32,
    mine: bool,
    door: Option<(i32, i32)>,
    runs: Vec<SkinRun>,
    /// Squares in the runs, with and without skin.
    around: u32,
}

#[derive(Default)]
pub struct Covers {
    skins: Skins,
    shapes: BTreeMap<EntityId, Shaped>,
    coming: BTreeMap<EntityId, Coming>,
    changes: u32,
}

/// A skin as the field of heights that draws it: rows from south to north, columns from west to east. All lengths are
/// in millimetres of a small builder.
pub struct Field {
    pub loom: EntityId,
    /// Another one whenever the shape is.
    pub change: u32,
    /// The south west corner of the first square.
    pub low: (i32, i32),
    pub rows: i32,
    pub columns: i32,
    /// A square is there when its order is no more than this. -1: none is.
    pub part: i32,
    /// For each square: 0 the land, 1 skin, 2 fringe, 3 kept free inside.
    pub kinds: Vec<u8>,
    pub tops: Vec<i32>,
    /// When each square grows, 0 first and 1000 last.
    pub orders: Vec<u16>,
    /// The land under every corner, `(rows + 1) * (columns + 1)`.
    pub land: Vec<i32>,
}

impl Covers {
    /// Takes what the server says of a skin.
    pub fn take(&mut self, message: ServerMessage, ground: &dyn Ground) {
        match message {
            ServerMessage::Cover { loom, at, low, width, first, more, mine, door, runs } => {
                let room = self.shapes.contains_key(&loom) || self.shapes.len() + self.coming.len() < MOST_SKINS;
                if first && room && [low.0, low.1].iter().all(|at| at.unsigned_abs() <= FARTHEST.unsigned_abs()) {
                    let columns = i32::from(width.max(1));
                    let coming = Coming { at, low, columns, mine, door, runs: Vec::new(), around: 0 };
                    self.coming.insert(loom, coming);
                }
                let Some(coming) = self.coming.get_mut(&loom) else { return };
                let more_squares = runs.iter().map(|r| u32::from(r.count)).fold(0, u32::saturating_add);
                coming.around = coming.around.saturating_add(more_squares);
                // A shape larger than a skin can be is not one.
                let odd = |r: &SkinRun| r.count == 0 || r.top.unsigned_abs() > HIGHEST_MM.unsigned_abs();
                if coming.around > MOST_AROUND || runs.iter().any(odd) {
                    self.coming.remove(&loom);
                    return;
                }
                coming.runs.extend(runs);
                if !more {
                    if let Some(coming) = self.coming.remove(&loom) {
                        self.shape(loom, coming, ground);
                    }
                }
            }
            ServerMessage::CoverPart { loom, now, grown } => {
                if let Some(s) = self.shapes.get_mut(&loom) {
                    (s.now, s.grown) = (now, grown);
                    self.lay(loom, ground);
                }
            }
            ServerMessage::CoverGone { loom } => {
                self.coming.remove(&loom);
                self.shapes.remove(&loom);
                self.skins.lift(loom);
            }
            _ => {}
        }
    }

    fn shape(&mut self, loom: EntityId, coming: Coming, ground: &dyn Ground) {
        let Coming { at, low, columns, mine, door, runs, .. } = coming;
        let mut squares = BTreeMap::new();
        let mut n = 0i32;
        for run in runs {
            for _ in 0..run.count {
                let woven = match run.kind {
                    1 => Some(Woven::Skin { top: run.top }),
                    2 => Some(Woven::Fringe {}),
                    _ => None,
                };
                if let Some(woven) = woven {
                    squares.insert((low.0 + n % columns, low.1 + n / columns), woven);
                    if squares.len() > ff_building::MOST_SQUARES {
                        return;
                    }
                }
                n += 1;
            }
        }
        let passage = door.unwrap_or(low);
        let cover = Cover { squares, hidden: Default::default(), bare: Default::default(), passage };
        let order = cover.order(at);
        let before = self.shapes.get(&loom).map(|s| (s.now, s.grown));
        let (now, grown) = before.unwrap_or((SkinNow::Grows {}, 0));
        self.changes = self.changes.wrapping_add(1);
        let change = self.changes;
        self.shapes.insert(loom, Shaped { at, low, columns, mine, door, cover, order, now, grown, change });
        self.lay(loom, ground);
    }

    /// A skin is solid from when it is closed until the lever opens it.
    fn lay(&mut self, loom: EntityId, ground: &dyn Ground) {
        match self.shapes.get(&loom) {
            Some(s) if matches!(s.now, SkinNow::Woven {}) => self.skins.lay(loom, &s.cover, ground),
            _ => self.skins.lift(loom),
        }
    }

    /// Forgets all, but not how many shapes there were: whoever draws must see that the next one is another.
    pub(crate) fn clear(&mut self) {
        *self = Self { changes: self.changes, ..Self::default() };
    }

    pub(crate) fn skins(&self) -> &Skins {
        &self.skins
    }

    /// How feet at this place walk, as the server reckons it.
    pub(crate) fn walks(&self, pos: Pos, floor: i32, small: bool) -> Walks {
        self.skins.walks(pos, floor, small, |loom| {
            self.shapes.get(&loom).is_some_and(|s| s.mine || s.door.is_some_and(|door| by_passage(pos, door)))
        })
    }

    pub fn looms(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.shapes.keys().copied()
    }

    /// The field of the skin of this loom.
    pub fn field(&self, loom: EntityId, ground: &dyn Ground) -> Option<Field> {
        let s = self.shapes.get(&loom)?;
        let rows = s.cover.squares.keys().map(|at| at.1).max()? - s.low.1 + 1;
        let columns = s.columns;
        let len = usize::try_from(rows).ok()? * usize::try_from(columns).ok()?;
        let index = |at: (i32, i32)| ((at.1 - s.low.1) * columns + (at.0 - s.low.0)) as usize;
        let (mut kinds, mut tops, mut orders) = (vec![3u8; len], vec![0; len], vec![0u16; len]);
        let last = s.order.len().saturating_sub(1).max(1);
        let when = |n: usize| (n * 1000 / last) as u16;
        for (n, at) in s.order.iter().enumerate() {
            let i = index(*at);
            (kinds[i], tops[i]) = match s.cover.squares.get(at) {
                Some(Woven::Skin { top }) => (1, *top),
                _ => (2, 0),
            };
            orders[i] = when(n);
        }
        // What has no skin and is open to the outside is the land.
        let (r, c) = (rows as usize, columns as usize);
        let edge = |i: usize| i < c || i >= len - c || i.is_multiple_of(c) || i % c == c - 1;
        let mut open: Vec<usize> = (0..len).filter(|&i| edge(i) && kinds[i] == 3).collect();
        open.iter().for_each(|&i| kinds[i] = 0);
        while let Some(i) = open.pop() {
            let (x, z) = (i % c, i / c);
            let beside =
                [(x > 0, i.wrapping_sub(1)), (x + 1 < c, i + 1), (z > 0, i.wrapping_sub(c)), (z + 1 < r, i + c)];
            for (_, next) in beside.into_iter().filter(|b| b.0) {
                if kinds[next] == 3 {
                    kinds[next] = 0;
                    open.push(next);
                }
            }
        }
        let mut land = Vec::with_capacity((r + 1) * (c + 1));
        for z in 0..=rows {
            for x in 0..=columns {
                land.push(ground.height((s.low.0 + x) * SQUARE_MM, (s.low.1 + z) * SQUARE_MM));
            }
        }
        let part = (s.grown as usize).min(s.order.len()).checked_sub(1).map_or(-1, |n| i32::from(when(n)));
        let low = (s.low.0 * SQUARE_MM, s.low.1 * SQUARE_MM);
        Some(Field { loom, change: s.change, low, rows, columns, part, kinds, tops, orders, land })
    }

    /// From where a skin grows.
    pub fn loom_at(&self, loom: EntityId) -> Option<Pos> {
        self.shapes.get(&loom).map(|s| s.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat;
    impl Ground for Flat {
        fn height(&self, _: i32, _: i32) -> i32 {
            100
        }
        fn inside(&self, _: i32, _: i32) -> bool {
            true
        }
    }

    fn cover(loom: EntityId, mine: bool, runs: Vec<SkinRun>, first: bool, more: bool) -> ServerMessage {
        let at = Pos::new(1500, 100, 500);
        ServerMessage::Cover { loom, at, low: (0, 0), width: 3, first, more, mine, door: None, runs }
    }

    #[test]
    fn a_skin_that_is_told_carries_once_it_is_closed_and_not_before() {
        let (mut covers, loom) = (Covers::default(), EntityId(7));
        let run = |count, kind, top| SkinRun { count, kind, top };
        // A ring of skin around a hole, in two messages.
        covers.take(cover(loom, false, vec![run(4, 1, 2600)], true, true), &Flat);
        assert!(covers.field(loom, &Flat).is_none());
        covers.take(cover(loom, false, vec![run(1, 0, 0), run(4, 1, 2600)], false, false), &Flat);
        let field = covers.field(loom, &Flat).unwrap();
        assert_eq!((field.rows, field.columns, field.part), (3, 3, -1));
        assert_eq!(field.kinds, [1, 1, 1, 1, 3, 1, 1, 1, 1]);
        assert_eq!((field.orders[1], field.land.len()), (0, 16));
        // Beside it, on the land.
        let stranger = Pos::new(-300, 100, 500);
        assert_eq!(covers.walks(stranger, 100, true), Walks::Under);
        covers.take(ServerMessage::CoverPart { loom, now: SkinNow::Woven {}, grown: 8 }, &Flat);
        assert_eq!(covers.field(loom, &Flat).unwrap().part, 1000);
        assert_eq!(covers.walks(stranger, 100, true), Walks::On);
        assert_eq!(covers.walks(stranger, 100, false), Walks::Against);
        covers.take(ServerMessage::CoverPart { loom, now: SkinNow::Opens {}, grown: 4 }, &Flat);
        assert_eq!(covers.walks(stranger, 100, true), Walks::Under);
        covers.take(ServerMessage::CoverGone { loom }, &Flat);
        assert_eq!(covers.looms().count(), 0);
    }
}
