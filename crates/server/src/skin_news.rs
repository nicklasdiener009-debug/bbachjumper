//! What a player is told of the skins that Hedgeweavers weave: the shape of each one near them, how far it is, and
//! that it is gone.

#[cfg(test)]
use ff_api::Ground;
use ff_api::{EntityId, PlayerId, TeamId};
#[cfg(test)]
use ff_base::Wire;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_building::{Cover, Woven, SQUARE_MM};
use ff_protocol::{ServerMessage, SkinNow, SkinRun, MOST_SKIN_RUNS, WIDEST_SKIN};
use ff_world::{Weave, Weaving, World};
use std::collections::BTreeMap;

/// How far it is goes out no more often than once in so many steps. That it closes or opens goes out at once.
const GROWS_EVERY: u64 = 4;

#[derive(Default)]
pub(crate) struct SkinsTold(BTreeMap<EntityId, Told>);

type About = (usize, usize, usize, (i32, i32));

fn about(cover: &Cover) -> About {
    (cover.squares.len(), cover.hidden.len(), cover.bare.len(), cover.passage)
}

struct Told {
    cover: Cover,
    /// What of it is quickly compared each step, so that a change is told at once.
    about: About,
    door: Option<(i32, i32)>,
    now: SkinNow,
    grown: u32,
}

fn how_far(w: &Weave) -> (SkinNow, u32) {
    let now = match w.now {
        Weaving::Grows {} => SkinNow::Grows {},
        Weaving::Woven {} => SkinNow::Woven {},
        Weaving::Opens {} => SkinNow::Opens {},
    };
    (now, w.grown() as u32)
}

/// The rectangle around a skin, from its first square to its last.
fn around(cover: &Cover) -> Option<((i32, i32), (i32, i32))> {
    let mut squares = cover.squares.keys();
    let first = *squares.next()?;
    Some(squares.fold((first, first), |(low, high), at| {
        ((low.0.min(at.0), low.1.min(at.1)), (high.0.max(at.0), high.1.max(at.1)))
    }))
}

fn near(cover: &Cover, me: Pos, sight: i64) -> bool {
    around(cover).is_some_and(|(low, high)| {
        let off = |at: i32, low: i32, high: i32| {
            let at = i64::from(at);
            let (low, high) = (i64::from(low) * i64::from(SQUARE_MM), (i64::from(high) + 1) * i64::from(SQUARE_MM));
            (low - at).max(at - high).max(0)
        };
        let (x, z) = (off(me.x, low.0, high.0), off(me.z, low.1, high.1));
        x.max(z) <= sight
    })
}

/// The messages of a shape: the rectangle around it row by row, equal neighbours as one run.
fn shape(loom: EntityId, at: Pos, mine: bool, door: Option<(i32, i32)>, cover: &Cover) -> Vec<ServerMessage> {
    let Some((low, high)) = around(cover) else { return Vec::new() };
    let width = high.0 - low.0 + 1;
    if width > i32::from(WIDEST_SKIN) {
        return Vec::new();
    }
    let mut runs: Vec<SkinRun> = Vec::new();
    for z in low.1..=high.1 {
        for x in low.0..=high.0 {
            let (kind, top) = match cover.squares.get(&(x, z)) {
                None => (0, 0),
                Some(Woven::Skin { top }) => (1, *top),
                Some(Woven::Fringe {}) => (2, 0),
            };
            match runs.last_mut() {
                Some(r) if r.kind == kind && r.top == top && r.count < u16::MAX => r.count += 1,
                _ => runs.push(SkinRun { count: 1, kind, top }),
            }
        }
    }
    let parts = runs.len().div_ceil(MOST_SKIN_RUNS);
    let message = |(i, runs): (usize, &[SkinRun])| ServerMessage::Cover {
        loom,
        at,
        low,
        width: width as u16,
        first: i == 0,
        more: i + 1 < parts,
        mine,
        door,
        runs: runs.to_vec(),
    };
    runs.chunks(MOST_SKIN_RUNS).enumerate().map(message).collect()
}

impl SkinsTold {
    /// `sight`: how far a skin is told, by the nearest side of the rectangle around it.
    pub fn news(
        &mut self,
        world: &World,
        (player, team): (PlayerId, TeamId),
        me: Pos,
        first: bool,
        sight: u64,
    ) -> Vec<ServerMessage> {
        let place = |loom| {
            let built = world.building().get(loom)?;
            let ff_building::Shape::Block { pos, .. } = built.shape else { return None };
            Some((pos, built.team == team, world.skin_door(player, team, loom)))
        };
        self.tell(world.weaves(), world.step(), me, first, sight, place)
    }

    /// `place`: where a loom stands, whether it is of the own team, and the square by which this player gets in.
    fn tell(
        &mut self,
        weaves: &BTreeMap<EntityId, Weave>,
        step: u64,
        me: Pos,
        first: bool,
        sight: u64,
        place: impl Fn(EntityId) -> Option<(Pos, bool, Option<(i32, i32)>)>,
    ) -> Vec<ServerMessage> {
        let mut out = Vec::new();
        if weaves.is_empty() && self.0.is_empty() {
            return out;
        }
        // Shapes and who is near change seldom: looked at once a second.
        // A changed skin or door is looked at at once.
        let changed = self.0.iter().any(|(&loom, told)| {
            weaves.get(&loom).is_some_and(|w| about(&w.cover) != told.about)
                || place(loom).is_some_and(|(_, _, door)| door != told.door)
        });
        let look = first || changed || step.is_multiple_of(STEPS_PER_SECOND);
        if look {
            for (&loom, w) in weaves {
                if !near(&w.cover, me, sight as i64) {
                    continue;
                }
                let Some((at, mine, door)) = place(loom) else { continue };
                if self.0.get(&loom).is_some_and(|t| t.door == door && t.cover == w.cover) {
                    continue;
                }
                let messages = shape(loom, at, mine, door, &w.cover);
                if messages.is_empty() {
                    continue;
                }
                out.extend(messages);
                let (now, grown) = how_far(w);
                out.push(ServerMessage::CoverPart { loom, now, grown });
                self.0.insert(loom, Told { cover: w.cover.clone(), about: about(&w.cover), door, now, grown });
            }
        }
        let often = step.is_multiple_of(GROWS_EVERY);
        self.0.retain(|&loom, told| {
            let Some(w) = weaves.get(&loom).filter(|w| !look || near(&w.cover, me, sight as i64)) else {
                out.push(ServerMessage::CoverGone { loom });
                return false;
            };
            let (now, grown) = how_far(w);
            if now != told.now || (grown != told.grown && (often || now != SkinNow::Grows {})) {
                (told.now, told.grown) = (now, grown);
                out.push(ServerMessage::CoverPart { loom, now, grown });
            }
            true
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_client_core::Covers;

    struct Flat;
    impl Ground for Flat {
        fn height(&self, _: i32, _: i32) -> i32 {
            100
        }
        fn inside(&self, _: i32, _: i32) -> bool {
            true
        }
    }

    /// A skin of 40 x 40 squares with a fringe, its heights falling away from the middle, and a hole in it.
    fn weave() -> Weave {
        let mut squares = BTreeMap::new();
        for x in -2_i32..42 {
            for z in -2_i32..42 {
                let fringe = !(0..40).contains(&x) || !(0..40).contains(&z);
                let top = 2600 + 100 * (20 - (x - 20_i32).abs().max((z - 20_i32).abs()));
                squares.insert((x, z), if fringe { Woven::Fringe {} } else { Woven::Skin { top } });
            }
        }
        squares.remove(&(10, 10));
        let cover = Cover { squares, hidden: Default::default(), bare: Default::default(), passage: (0, -2) };
        Weave { cover, now: Weaving::Grows {}, done: 0, whole: 100, waits: 0, failed: Default::default() }
    }

    #[test]
    fn what_is_told_of_a_skin_gives_the_client_the_same_one() {
        let (mut told, mut covers, loom) = (SkinsTold::default(), Covers::default(), EntityId(5));
        let mut weaves = BTreeMap::from([(loom, weave())]);
        let (me, at) = (Pos::new(-9000, 100, 0), Pos::new(20_500, 100, 20_500));
        let place = |_| Some((at, false, None));
        let mut send = |told: &mut SkinsTold, weaves: &BTreeMap<EntityId, Weave>, step, me| {
            let messages = told.tell(weaves, step, me, false, 80_000, place);
            let mut bytes = 0;
            for m in &messages {
                let coded = m.to_bytes();
                bytes += coded.len();
                covers.take(ServerMessage::from_bytes(&coded).unwrap(), &Flat);
            }
            (messages.len(), bytes, covers.field(loom, &Flat))
        };

        // The shape and how far it is. A skin of 40 x 40 m stays small.
        let (n, bytes, field) = send(&mut told, &weaves, STEPS_PER_SECOND, me);
        let field = field.unwrap();
        assert_eq!((n, field.rows, field.columns, field.part, field.low), (2, 44, 44, -1, (-2000, -2000)));
        assert!(bytes < 8000, "{bytes} bytes");
        let index = |x: i32, z: i32| ((z + 2) * 44 + x + 2) as usize;
        assert_eq!((field.kinds[index(-2, -2)], field.kinds[index(10, 10)], field.kinds[index(20, 20)]), (2, 3, 1));
        assert_eq!(field.tops[index(20, 20)], 4600);
        assert_eq!(field.orders[index(20, 20)], 0);
        // Nothing new is not told again.
        assert_eq!(send(&mut told, &weaves, 2 * STEPS_PER_SECOND, me).0, 0);

        // It grows: told now and then, and that it closes at once.
        let w = weaves.get_mut(&loom).unwrap();
        w.done = 50;
        assert_eq!(send(&mut told, &weaves, 2 * STEPS_PER_SECOND + 1, me).0, 0);
        let (n, _, field) = send(&mut told, &weaves, 2 * STEPS_PER_SECOND + GROWS_EVERY, me);
        assert!(n == 1 && (490..510).contains(&field.unwrap().part));
        let w = weaves.get_mut(&loom).unwrap();
        (w.done, w.now) = (100, Weaving::Woven {});
        let (n, _, field) = send(&mut told, &weaves, 2 * STEPS_PER_SECOND + 1, me);
        assert!(n == 1 && field.unwrap().part == 1000);

        // Far off it is gone, and back near it is told again.
        let far = Pos::new(-200_000, 100, 0);
        let (n, _, field) = send(&mut told, &weaves, 3 * STEPS_PER_SECOND, far);
        assert!(n == 1 && field.is_none());
        assert_eq!(send(&mut told, &weaves, 4 * STEPS_PER_SECOND, me).2.unwrap().part, 1000);
        // Without its loom it is gone.
        weaves.clear();
        let (n, _, field) = send(&mut told, &weaves, 4 * STEPS_PER_SECOND + 1, me);
        assert!(n == 1 && field.is_none());
    }
}
