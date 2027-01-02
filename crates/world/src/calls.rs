//! The great fair, the plague and the siege: far rarer than a find and worth far more.
//! Everybody learns where, well ahead. A team that gets there gets a gift, and a team that
//! carries the wanted goods there gets the prize: each team on its own, so that all may
//! win. Coming takes no command. Goods leave a bag only when its player hands them over there.
//!
//! Only time with somebody in the world counts. When, where and what follow from the seed of
//! the world alone.

use crate::commands::Who;
use crate::state::LAST_STEP;
use crate::{LoadError, World};
use ff_api::{Audience, Event, Refusal, TeamId};
use ff_base::{wire_struct, Pos, Rng, STEPS_PER_SECOND, STEPS_PER_TICK};
use ff_content::{CallKind, Content, ItemId};
use std::collections::BTreeMap;

const TICKS_PER_SECOND: u64 = STEPS_PER_SECOND / STEPS_PER_TICK;
/// No save holds more of one thing for a team.
const MOST: u32 = 1_000_000;

wire_struct! {
    /// What one team has done at a call.
    #[derive(Default)]
    pub struct Share {
        /// Of the wanted goods.
        pub given: u32,
        /// The prize is theirs.
        pub answered: bool,
        /// What still waits there for them.
        pub left: BTreeMap<ItemId, u32>,
    }
}

wire_struct! {
    pub struct Call {
        /// Counted from 1, never used twice in a world.
        pub number: u32,
        /// The text id of its kind in the content.
        pub kind: String,
        pub pos: Pos,
        /// When it begins and when it is over, in ticks of play.
        pub begins: u64,
        pub ends: u64,
        /// A team is here from the moment one of it came.
        pub teams: BTreeMap<TeamId, Share>,
    }
}

wire_struct! {
    #[derive(Default)]
    pub struct Calls {
        /// Ticks so far with somebody in the world.
        pub played: u64,
        /// When the next one is foretold, in ticks of play. 0: not drawn yet.
        pub next: u64,
        /// How many there have been.
        pub count: u32,
        /// The one that is on, and before it those with something left to fetch.
        pub list: Vec<Call>,
    }
}

/// The numbers of the balance files.
struct Rules {
    gap: (u64, u64),
    warning: u64,
    radius_mm: i64,
}

fn rules(content: &Content, scale: i32) -> Rules {
    let metre = 1000 * i64::from(scale);
    let n = |id: &str, else_: i64| content.balance.get(id).copied().unwrap_or(else_).clamp(0, 1_000_000) as u64;
    let minutes = |id, else_| n(id, else_) * 60 * TICKS_PER_SECOND;
    let shortest = minutes("call_gap_min_minutes", 2400).max(1);
    Rules {
        gap: (shortest, minutes("call_gap_max_minutes", 4200).max(shortest)),
        warning: minutes("call_warning_minutes", 20),
        radius_mm: n("call_radius_m", 12).max(1) as i64 * metre,
    }
}

fn length(kind: &CallKind) -> u64 {
    u64::from(kind.stays_minutes) * 60 * TICKS_PER_SECOND
}

impl World {
    /// What is foretold or on, and what still has something to fetch.
    pub fn calls(&self) -> &[Call] {
        &self.calls.list
    }

    /// Ticks so far with somebody in the world: what `Call::begins` and `Call::ends` count in.
    pub fn call_ticks(&self) -> u64 {
        self.calls.played
    }

    /// Whether one that stops raids is foretold or on.
    pub(crate) fn raids_paused(&self) -> bool {
        let played = self.calls.played;
        let pauses = |c: &Call| self.call_kind(c).is_some_and(|k| self.content.calls[k].pauses_raids);
        self.calls.list.iter().any(|c| played < c.ends && pauses(c))
    }

    fn call_kind(&self, call: &Call) -> Option<usize> {
        self.content.calls.iter().position(|k| k.id == call.kind)
    }

    pub(crate) fn tick_calls(&mut self) {
        if self.content.calls.is_empty() || !self.players.all().any(|(_, p)| p.here) {
            return;
        }
        let rules = rules(&self.content, self.scale());
        self.calls.played += 1;
        let played = self.calls.played;
        if self.calls.next == 0 {
            self.draw_next_call(&rules);
        }
        let on = self.calls.list.iter().position(|c| played <= c.ends);
        match on {
            Some(at) => self.call_runs(at, &rules),
            None if played >= self.calls.next => self.foretell_call(&rules),
            None => {}
        }
        // Once a second is enough to hand things over.
        if played.is_multiple_of(TICKS_PER_SECOND) {
            self.serve_calls(&rules);
        }
    }

    fn draw_next_call(&mut self, rules: &Rules) {
        let (low, high) = rules.gap;
        let mut rng = Rng::new(self.seed, &format!("call-gap {}", self.calls.count));
        self.calls.next = self.calls.played + low + rng.below(high - low + 1);
    }

    fn foretell_call(&mut self, rules: &Rules) {
        self.calls.count += 1;
        let number = self.calls.count;
        // In turn from a start of the world's own, so that each is seen before one comes back.
        let kinds = self.content.calls.len() as u64;
        let first = Rng::new(self.seed, "call-order").below(kinds);
        let which = ((first + u64::from(number - 1)) % kinds) as usize;
        let pos = self.rare_place(&mut Rng::new(self.seed, &format!("call {number}")));
        let kind = &self.content.calls[which];
        let begins = self.calls.played + rules.warning;
        let call =
            Call { number, kind: kind.id.clone(), pos, begins, ends: begins + length(kind), teams: BTreeMap::new() };
        self.calls.list.push(call);
        self.events.push((Audience::World {}, Event::CallForetold { kind: which as u16, pos }));
        if rules.warning == 0 {
            self.events.push((Audience::World {}, Event::CallBegan { kind: which as u16, pos }));
        }
    }

    fn call_runs(&mut self, at: usize, rules: &Rules) {
        let played = self.calls.played;
        let call = &self.calls.list[at];
        let which = self.call_kind(call).unwrap_or(0) as u16;
        if played == call.begins && rules.warning > 0 {
            self.events.push((Audience::World {}, Event::CallBegan { kind: which, pos: call.pos }));
        }
        if played == call.ends {
            self.events.push((Audience::World {}, Event::CallOver { kind: which }));
            self.draw_next_call(rules);
        }
    }

    /// Gifts, goods brought and prizes, and what waits goes into bags.
    fn serve_calls(&mut self, rules: &Rules) {
        let played = self.calls.played;
        for at in 0..self.calls.list.len() {
            let call = &self.calls.list[at];
            if played < call.begins {
                continue;
            }
            let on = played < call.ends;
            for (team, members) in self.around(call.pos, rules.radius_mm) {
                if on {
                    self.come_to_call(at, team);
                }
                let Some(share) = self.calls.list[at].teams.get_mut(&team) else { continue };
                let mut left = std::mem::take(&mut share.left);
                self.share_out(&members, &mut left);
                if let Some(share) = self.calls.list[at].teams.get_mut(&team) {
                    share.left = left;
                }
            }
        }
        // What nobody fetches is gone after as long again as the call lasted.
        self.calls.list.retain(|c| {
            let waits = c.teams.values().any(|s| !s.left.is_empty());
            played <= c.ends || (waits && played < c.ends + (c.ends - c.begins))
        });
    }

    /// The gift for having come, once for each team.
    fn come_to_call(&mut self, at: usize, team: TeamId) {
        let call = &self.calls.list[at];
        let Some(which) = self.call_kind(call) else { return };
        if call.teams.contains_key(&team) || self.progress.team(team).is_none() {
            return;
        }
        let mut rng = Rng::new(self.seed, &format!("call-gift {} {}", call.number, team.0));
        let parts = self.content.calls[which].gift_parts;
        let left = self.rare_goods(team, &mut rng, 1, parts);
        self.calls.list[at].teams.insert(team, Share { left, ..Share::default() });
    }

    /// A player hands over what is wanted at the call they stand at: no more than is still asked. The prize comes
    /// once it is all there.
    pub(crate) fn give_to_call(&mut self, who: Who, item: ItemId, amount: u32) -> Result<(), Refusal> {
        let (played, team) = (self.calls.played, who.team);
        let radius_mm = rules(&self.content, self.scale()).radius_mm;
        let on = |c: &Call| (c.begins..c.ends).contains(&played);
        let at = self.calls.list.iter().position(on).ok_or(Refusal::NotPossibleHere {})?;
        if !self.around(self.calls.list[at].pos, radius_mm).get(&team).is_some_and(|m| m.contains(&who.id)) {
            return Err(Refusal::TooFar {});
        }
        self.come_to_call(at, team);
        let call = &self.calls.list[at];
        let (Some(which), Some(share)) = (self.call_kind(call), call.teams.get(&team)) else {
            return Err(Refusal::NotPossibleHere {});
        };
        let kind = self.content.calls[which].clone();
        let take = amount.min(kind.amount.saturating_sub(share.given));
        if share.answered || kind.wants != item || take == 0 {
            return Err(Refusal::NotPossibleHere {});
        }
        let given = share.given + take;
        let bag = self.bag_with(who, |bag| bag.take(&vec![(item, take)]))?;
        self.set_bag(who, bag);
        self.count(|b| &mut b.delivered, &[(item, take)]);
        let done = given >= kind.amount;
        let mut prize = BTreeMap::new();
        if done {
            let mut rng = Rng::new(self.seed, &format!("call-prize {} {}", self.calls.list[at].number, team.0));
            self.events.push((Audience::World {}, Event::CallAnswered { kind: which as u16, team }));
            let fresh = self.book(team).and_then(|b| b.fresh) == Some((self.calls.list[at].number, kind.amount));
            let extra = if fresh { self.number("call_fresh_drawings", 0).min(100) as u32 } else { 0 };
            prize = self.rare_goods(team, &mut rng, kind.drawings + extra, kind.parts);
            self.progress.reward(team, kind.coins.into());
            self.contracts.books.entry(team).or_default().honours.insert(kind.id);
        }
        if let Some(share) = self.calls.list[at].teams.get_mut(&team) {
            (share.given, share.answered) = (given, done);
            for (item, amount) in prize {
                *share.left.entry(item).or_default() += amount;
            }
        }
        Ok(())
    }

    /// A kind that the content no longer has goes, so that the world still opens.
    pub(crate) fn forget_unknown_calls(&mut self) {
        let known = |c: &Call| self.content.calls.iter().any(|k| k.id == c.kind);
        self.calls.list.retain(known);
    }

    /// What the calls of a save expect of the rest of it.
    pub(crate) fn calls_fit(&self) -> Result<(), LoadError> {
        let late = |t: u64| t > LAST_STEP;
        let calls = &self.calls;
        if late(calls.played) || late(calls.next) || calls.count > u32::MAX / 2 {
            return Err("calls: a number is out of range".into());
        }
        let bad_share = |(team, s): (&TeamId, &Share)| {
            self.progress.team(*team).is_none()
                || s.given > MOST
                || s.left.iter().any(|(i, n)| *n == 0 || *n > MOST || self.content.item(*i).is_none())
        };
        let bad = |c: &Call| {
            c.number > calls.count
                || late(c.ends)
                || c.begins > c.ends
                || c.teams.iter().any(bad_share)
                || !self.map.land().inside(c.pos.x, c.pos.z)
        };
        let on = calls.list.iter().filter(|c| calls.played <= c.ends).count();
        if on > 1 || calls.list.len() > 4 || calls.list.iter().any(bad) {
            return Err("calls: they don't fit to the rest".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_base::Wire;

    /// These bytes are in saves. If they change, the section needs a new version.
    #[test]
    fn a_save_keeps_these_bytes() {
        let share = Share { given: 5, answered: true, left: [(ItemId(3), 4)].into() };
        let call = Call {
            number: 2,
            kind: "ab".into(),
            pos: Pos::new(1, -1, 2),
            begins: 300,
            ends: 400,
            teams: [(TeamId(1), share)].into(),
        };
        let calls = Calls { played: 7, next: 8, count: 2, list: vec![call] };
        let bytes = [7, 8, 2, 1, 2, 2, 97, 98, 2, 1, 4, 172, 2, 144, 3, 1, 1, 5, 1, 1, 3, 4];
        assert_eq!(calls.to_bytes(), bytes);
        assert_eq!(Calls::from_bytes(&bytes), Ok(calls));
    }
}
