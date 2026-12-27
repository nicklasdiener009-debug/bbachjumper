//! Clockwork apprentices as they are drawn: as bodies among those of the players, a moment ago like them. The server
//! says when each walk begins and ends, so nothing has to be sent on the way.

use crate::gathers::Gathers;
use crate::view::View;
use crate::Client;
use ff_api::{ApprenticeDoes, EntityId, Ground, TeamId, GATHER_REACH_MM};
use ff_base::Pos;
use ff_content::ItemId;
use ff_protocol::{ApprenticeSeen, Doing};

/// Their bodies are numbered from here on, by their stands: above any player and below everybody else who is no
/// player.
pub const APPRENTICES: u32 = 0x2000_0000;
/// Whoever stands no higher than this over the land walks on it.
const ON_LAND_MM: f64 = 300.0;
/// What comes too soon to be drawn waits so many ticks: about as long as the picture is behind.
const BEHIND: u64 = 4;
const KEPT: usize = 6;
/// The floor of the model of a stand.
const STAND_FLOOR_MM: f64 = 60.0;

/// One apprentice, with what it did a moment ago, the oldest first.
#[derive(Clone, Debug)]
pub(crate) struct Shown {
    pub now: ApprenticeSeen,
    /// From which tick on each is drawn, and which way it faces then.
    acts: Vec<(u64, u16, ApprenticeSeen)>,
}

pub struct Walking {
    pub stand: EntityId,
    pub team: TeamId,
    /// In millimetres.
    pub feet: [f64; 3],
    pub turn: u16,
    pub look_up: f32,
    /// As the header counts it.
    pub doing: u32,
    pub act: Doing,
    pub walks: bool,
    pub since: u64,
    pub holds: Option<ItemId>,
}

fn walks(a: &ApprenticeSeen) -> bool {
    a.since < a.until
}

/// Clockwise from north, 65536 for the whole turn.
fn heading(from: Pos, to: Pos) -> Option<u16> {
    let (east, north) = (f64::from(to.x) - f64::from(from.x), f64::from(to.z) - f64::from(from.z));
    let turn = east.atan2(north) / std::f64::consts::TAU;
    ((east, north) != (0.0, 0.0)).then(|| (turn.rem_euclid(1.0) * 65536.0) as u32 as u16)
}

impl Shown {
    /// `tick`: the one that is drawn. `faces`: what it works at, where `new` doesn't say.
    pub fn next(before: Option<Self>, new: ApprenticeSeen, tick: u64, faces: Option<Pos>) -> Self {
        let mut acts = before.map_or(vec![], |b| b.acts);
        let last = acts.last().copied();
        // What only its stand tells changes nothing in the picture.
        let same = |a: &ApprenticeSeen| ApprenticeSeen { legs: new.legs, minutes: new.minutes, ..*a } == new;
        if let Some((from, turn, _)) = last.filter(|l| same(&l.2)) {
            acts.pop();
            acts.push((from, turn, new));
            return Self { now: new, acts };
        }
        let turn = match (walks(&new), last) {
            (true, _) => heading(new.from, new.to),
            (false, _) => heading(new.to, faces.filter(|_| new.from == new.to).unwrap_or(new.from)),
        };
        let turn = turn.or(last.map(|l| l.1)).unwrap_or(0);
        let from = match last {
            None => 0,
            Some(_) if walks(&new) => new.since,
            Some((_, _, old)) if walks(&old) => old.until.min(tick + BEHIND),
            Some(_) => tick + BEHIND,
        };
        acts.push((from.max(last.map_or(0, |l| l.0)), turn, new));
        if acts.len() > KEPT {
            acts.remove(0);
        }
        Self { now: new, acts }
    }

    fn at(&self, tick: u64) -> (u64, u16, ApprenticeSeen) {
        let drawn = self.acts.iter().rev().find(|a| a.0 <= tick).or(self.acts.first());
        drawn.copied().unwrap_or((0, 0, self.now))
    }
}

/// Where it is at this tick and this part of the next, in millimetres.
fn place(a: &ApprenticeSeen, tick: u64, part: f32) -> [f64; 3] {
    let whole = |p: Pos| [f64::from(p.x), f64::from(p.y), f64::from(p.z)];
    let to = whole(a.to);
    if !walks(a) {
        return to;
    }
    let gone = (tick as f64 + f64::from(part) - a.since as f64) / (a.until - a.since) as f64;
    let (from, gone) = (whole(a.from), gone.clamp(0.0, 1.0));
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * gone)
}

impl View {
    pub(crate) fn shown_apprentice(&self, before: Option<Shown>, a: ApprenticeSeen, tick: u64) -> Shown {
        let gathers = matches!(a.does, ApprenticeDoes::Gathers { .. });
        // At home it looks away from the frame of its stand, which is in the north of it.
        let home = self.stands_at(a.stand).filter(|(pos, _)| *pos == a.to);
        let ahead = home.map(|(pos, turn)| pos.plus(Pos::new(0, 0, -1000).quarter_turns(turn)));
        let at = gathers.then(|| Client::vein_beside(&self.land, a.to)).flatten().or(ahead);
        Shown::next(before, a, tick, at)
    }
}

impl Client {
    /// The clockwork apprentices in sight, as they are drawn now.
    pub fn apprentices_drawn(&self) -> impl Iterator<Item = Walking> + '_ {
        let (tick, part) = self.moment();
        self.view.apprentices.values().map(move |shown| {
            let (since, turn, a) = shown.at(tick);
            let mut feet = place(&a, tick, part);
            let land = f64::from(self.land().height(feet[0] as i32, feet[2] as i32));
            if (feet[1] - land).abs() < ON_LAND_MM {
                feet[1] = land;
            }
            // At home it stands on the low floor of its stand.
            if self.view.stands_at(a.stand).is_some_and(|(pos, _)| pos == a.to) && !walks(&a) {
                feet[1] += STAND_FLOOR_MM;
            }
            let act = match a.does {
                ApprenticeDoes::Handles {} => Doing::Handling {},
                ApprenticeDoes::Crafts {} => Doing::Crafting {},
                ApprenticeDoes::Gathers { .. } => Doing::Gathering {},
                ApprenticeDoes::Lacks { .. }
                | ApprenticeDoes::NoRoom { .. }
                | ApprenticeDoes::Full { .. }
                | ApprenticeDoes::Gone {}
                | ApprenticeDoes::Blocked {} => Doing::ShakesHead {},
                _ => Doing::Idle {},
            };
            let doing = match (act, a.does) {
                (_, ApprenticeDoes::Gathers { .. }) if self.gathers_with(feet) == Gathers::Axe => 9,
                (_, ApprenticeDoes::Gathers { .. }) if self.gathers_with(feet) == Gathers::Pick => 10,
                _ => act.number().into(),
            };
            // Whoever has run down hangs their head.
            let walks = walks(&a) && (a.since..a.until).contains(&tick);
            let look_up = if a.does == (ApprenticeDoes::RunDown {}) { -55.0 } else { 0.0 };
            Walking { stand: a.stand, team: a.team, feet, turn, look_up, doing, act, walks, since, holds: a.holds }
        })
    }

    /// The ore or grove it stands at.
    pub(crate) fn vein_beside(land: &ff_terrain::Map, at: Pos) -> Option<Pos> {
        let flat = |p: Pos| Pos::new(p.x, at.y, p.z).distance(at);
        let near = land.deposits().map(|(_, d)| d.pos).filter(|p| flat(*p) <= GATHER_REACH_MM);
        near.min_by_key(|p| flat(*p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(from: i32, to: i32, since: u64, until: u64, does: ApprenticeDoes) -> ApprenticeSeen {
        let at = |x| Pos::new(x, 0, 0);
        let (stand, team) = (EntityId(3), TeamId(0));
        ApprenticeSeen { stand, team, from: at(from), to: at(to), since, until, does, holds: None, legs: 2, minutes: 5 }
    }

    #[test]
    fn it_walks_on_while_the_picture_is_behind() {
        let first = Shown::next(None, seen(0, 1000, 10, 20, ApprenticeDoes::Walks {}), 8, None);
        // The server is ahead: the work after the walk is told before the walk has been drawn.
        let works = Shown::next(Some(first), seen(2000, 1000, 0, 0, ApprenticeDoes::Handles {}), 18, None);
        let at = |s: &Shown, tick| {
            let (_, turn, a) = s.at(tick);
            (place(&a, tick, 0.0)[0], turn, a.does)
        };
        assert_eq!(at(&works, 18), (800.0, 16384, ApprenticeDoes::Walks {}));
        assert_eq!(at(&works, 20), (1000.0, 16384, ApprenticeDoes::Handles {}));
        let back = Shown::next(Some(works), seen(1000, 0, 40, 50, ApprenticeDoes::Walks {}), 38, None);
        assert_eq!(at(&back, 39), (1000.0, 16384, ApprenticeDoes::Handles {}));
        assert_eq!(at(&back, 45), (500.0, 49152, ApprenticeDoes::Walks {}));
        // A minute less on its spring is no new walk.
        let less = ApprenticeSeen { minutes: 4, ..seen(1000, 0, 40, 50, ApprenticeDoes::Walks {}) };
        let less = Shown::next(Some(back), less, 46, None);
        assert_eq!((at(&less, 45).0, less.now.minutes), (500.0, 4));
    }
}
