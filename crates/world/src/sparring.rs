//! The sparring guard on the land of the factories, to practise with. It only answers whoever has drawn a sword near it,
//! takes no life and loses none, and goes back to its spot when the sword is put away. It fights simply, always in the
//! same measure, unlike the guards of an expedition (`guards.rs`).

use crate::fights::Wish;
use crate::guards::{against, flat, towards, GUARDS, HAND, UP_MM};
use crate::World;
use ff_api::{Axis, PlayerId};
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_terrain::Map;
use std::collections::BTreeMap;

/// It stops this far from whoever it is after, and strikes from no further than this.
pub(crate) const CLOSE_MM: u64 = 1400;
pub(crate) const STRIKE_MM: u64 = 2500;

/// How a guard fights that always does it in the same measure.
pub(crate) struct Drill {
    /// Steps from one strike to the next.
    pub every: u64,
    /// Of ten stretches of two seconds, in how many it holds against a strike.
    pub blocks: u64,
}

/// Where the sparring guards belong. Nothing of them is saved: one with its sword drawn is where its fight has it, and
/// any other stands at its spot. They are counted by themselves, because a world outlives its map and maps get more spots.
pub(crate) fn sparring(map: &Map) -> BTreeMap<PlayerId, Pos> {
    let spots = map.blocks().spots.iter().filter(|s| s.kind == "sparring");
    spots.enumerate().map(|(n, s)| (PlayerId(GUARDS + n as u32), s.pos)).collect()
}

impl World {
    /// Where one stands and looks. There are none on an expedition.
    pub(crate) fn sparring_guard(&self, id: PlayerId) -> Option<(Pos, u16)> {
        let home = *self.sparring.get(&id).filter(|_| self.expedition.is_none())?;
        Some(self.fights.stands(id).unwrap_or((home, 0)))
    }

    pub(crate) fn sparring_guards(&self) -> impl Iterator<Item = (PlayerId, Pos, u16)> + '_ {
        self.sparring.keys().filter_map(|id| self.sparring_guard(*id).map(|(pos, turn)| (*id, pos, turn)))
    }

    /// What each wants in this step, before the fights. It remembers nobody, so it looks around in every step.
    pub(crate) fn sparring_think(&mut self) {
        if self.sparring.is_empty() {
            return;
        }
        let inside: Vec<(PlayerId, Pos)> =
            self.players.all().filter(|(_, p)| !p.put_away).map(|(id, p)| (id, p.pos)).collect();
        // Only who has drawn a sword and has no part in a raid.
        let spars = |id: PlayerId| {
            let raids = &self.hours.raids;
            self.fights.is_armed(id)
                && raids.visitors().all(|(visitor, ..)| visitor != id)
                && self.players.get(id).is_some_and(|p| !raids.is_raided(p.team))
        };
        let wanted: Vec<(PlayerId, Pos)> = inside.iter().copied().filter(|(id, _)| spars(*id)).collect();
        let notice = self.length("sparring_guard_notice_mm", 7000);
        let leash = self.length("sparring_guard_leash_mm", 10_000);
        let drill = Drill {
            every: self.number("expedition_guard_strike_every_steps", 150).max(1),
            blocks: self.number("expedition_guard_blocks_of_ten", 4),
        };
        let look = self.step.is_multiple_of(STEPS_PER_SECOND / 4);
        for (id, home) in self.sparring.clone() {
            let Some((pos, looks)) = self.sparring_guard(id) else { continue };
            let near = |at: Pos| {
                at.y.abs_diff(pos.y) <= self.far(UP_MM)
                    && flat(at, home) <= leash
                    && flat(pos, at) <= notice
                    && self.sees(pos, at)
            };
            let after = wanted.iter().filter(|(_, at)| near(*at)).min_by_key(|(p, at)| (flat(pos, *at), *p)).copied();
            let armed = self.fights.is_armed(id);
            let goal = after.map_or(home, |(_, at)| at);
            if after.is_none() && flat(pos, home) <= self.far(600) {
                if armed {
                    // Whatever it was about to do, it lets go of: a sword held back or up is not put away.
                    let wish = Wish { seen: self.step + 1, turn: looks, pitch: 50_000, ..Wish::default() };
                    self.fights.wish_for(id, wish);
                    self.guard_rests(id);
                }
                continue;
            }
            // With nobody around to see it, it is simply back.
            if after.is_none() && inside.iter().all(|(_, at)| flat(*at, pos) > 2 * notice) {
                self.fights.send_off(id);
                continue;
            }
            if !armed && (!look || self.draw_for(id).is_err()) {
                continue;
            }
            let away = flat(pos, goal);
            let turn = towards(pos, goal);
            let ((yaw, pitch), buttons) = self.drilled(id, after.map(|(t, _)| t), away, &drill);
            let walks = away > if after.is_some() { self.far(CLOSE_MM) } else { self.far(300) };
            let forward = Axis::new(if walks { 127 } else { 0 });
            let wish = Wish { seen: self.step + 1, yaw, pitch, turn, reach: 0, buttons, right: Axis::new(0), forward };
            self.fights.wish_for(id, wish);
        }
    }

    /// Where the hand goes and the buttons of a guard that is so far from whoever it is after.
    pub(crate) fn drilled(&self, id: PlayerId, after: Option<PlayerId>, away: u64, drill: &Drill) -> ((i32, i32), u8) {
        let Some(after) = after else { return (HAND[0], 0) };
        let hold = u64::try_from(self.fights.rules().strike.wind).unwrap_or(0) + 4;
        // the number of this strike, and how far it has got
        let clock = self.step + u64::from(id.0 % 64) * 17;
        let strikes = away <= self.far(STRIKE_MM) && clock % drill.every < hold;
        // Somebody is striking at it: in some stretches of two seconds it is watchful enough to hold against that.
        let free = self.fights.fighter(id).is_some_and(|f| f.phase == ff_combat::FREE);
        let watchful = (self.step / (2 * STEPS_PER_SECOND) + u64::from(id.0)) * 7 % 10 < drill.blocks;
        let coming = (self.fights.fighter(after))
            .filter(|_| free && watchful && away <= self.far(STRIKE_MM + 500))
            .filter(|f| !f.bare && matches!(f.phase, ff_combat::WIND | ff_combat::SWING));
        match coming {
            Some(f) => (against(f.side), ff_combat::BRACE),
            None => (HAND[(clock / drill.every % 2) as usize], if strikes { ff_combat::POWER } else { 0 }),
        }
    }
}
