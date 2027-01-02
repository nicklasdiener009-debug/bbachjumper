//! A player treats a wounded one of their team: the same bandages as in `tend.rs`, out of their own bag, but faster than
//! anybody treats themselves. Nobody needs it, so nothing here does more than a treatment by oneself.
//!
//! Whoever treats stands still with empty hands. The other one may do as they like, but not walk off, fight or be hit.

use crate::commands::Who;
use crate::tend::fits;
use crate::World;
use ff_api::{Event, PlayerId, Refusal};
use ff_base::{wire_struct, STEPS_PER_SECOND};
use ff_combat::PARTS_OF_BODY;
use ff_content::ItemId;
use std::collections::BTreeMap;

wire_struct! {
    pub struct Nursing {
        pub mate: PlayerId,
        pub item: ItemId,
        pub part: u8,
        /// The step at which it works.
        pub until: u64,
        /// The steps of the last blows on the two before it began: on the one who treats, if hurt, and on the other.
        pub blows: (Option<u64>, u64),
    }
}

/// By the one who treats.
pub(crate) type AllNursing = BTreeMap<PlayerId, Nursing>;

impl World {
    /// Whom this player is treating now.
    pub fn nursing(&self, player: PlayerId) -> Option<&Nursing> {
        self.nursing.get(&player)
    }

    /// Who is treating this player now.
    pub fn nurse_of(&self, mate: PlayerId) -> Option<PlayerId> {
        self.nursing.iter().find(|(_, n)| n.mate == mate).map(|(by, _)| *by)
    }

    pub(crate) fn treat_mate(&mut self, who: Who, mate: PlayerId) -> Result<(), Refusal> {
        let other = self.players.get(mate).filter(|p| p.here && !p.put_away).ok_or(Refusal::NoSuchThing {})?;
        if mate == who.id {
            return Err(Refusal::Invalid {});
        }
        if other.team != who.team {
            return Err(Refusal::NotYours {});
        }
        if !other.pos.within(who.pos, self.own_length(who.id, "treat_mate_mm", 2500)) {
            return Err(Refusal::TooFar {});
        }
        let busy = self.fights.is_armed(mate)
            || self.fights.has_fallen(mate)
            || self.tending.contains_key(&mate)
            || self.nurse_of(mate).is_some();
        if busy || self.hands_full(who.id) {
            return Err(Refusal::Busy {});
        }
        let hurt = self.fights.hurt(mate).ok_or(Refusal::NotPossibleHere {})?.since;
        let (item, part, seconds) = self.best_for(who.id, mate)?;

        let turn = self.players.get(who.id).ok_or(Refusal::NotInGame {})?.input.turn;
        self.players.set_input(who.id, ff_players::Input { turn, ..ff_players::Input::default() })?;
        self.players.stop_mining(who.id);
        self.hours.raids.stop_pulling(who.id);
        let pace = u64::from(self.tended_pct(mate).max(100)) * self.number_of(who.id, "treat_mate_pct", 200).max(100);
        let until = self.step + (u64::from(seconds) * STEPS_PER_SECOND * 10_000).div_ceil(pace);
        let blows = (self.fights.hurt(who.id).map(|h| h.since), hurt);
        self.nursing.insert(who.id, Nursing { mate, item, part, until, blows });
        self.tell_nursing(who.id, mate, (item, part), until, false);
        Ok(())
    }

    /// What helps this player most for its time, of what the other one carries.
    fn best_for(&self, by: PlayerId, mate: PlayerId) -> Result<(ItemId, u8, u32), Refusal> {
        let bag = &self.players.get(by).ok_or(Refusal::NotInGame {})?.bag;
        let mut carries = false;
        let mut best: Option<(i64, (ItemId, u8, u32))> = None;
        for t in self.content.treatments.iter().filter(|t| bag.count(t.item) > 0) {
            carries = true;
            for part in (0..PARTS_OF_BODY.len()).filter(|part| fits(t, *part)) {
                let Some(gain) = self.fights.gain(mate, t, part, self.step) else { continue };
                let worth = gain * 1000 / i64::from(t.seconds.max(1));
                if best.is_none_or(|(most, _)| worth > most) {
                    best = Some((worth, (t.item, part as u8, t.seconds)));
                }
            }
        }
        let nothing = if carries { Refusal::NotPossibleHere {} } else { Refusal::NotEnoughItems {} };
        best.map(|(_, chosen)| chosen).ok_or(nothing)
    }

    /// The one who treats does something else: nothing is healed and nothing used up.
    pub(crate) fn stop_nursing(&mut self, by: PlayerId) {
        if let Some(n) = self.nursing.remove(&by) {
            self.tell_nursing(by, n.mate, (n.item, n.part), 0, false);
        }
    }

    /// Each step, after the fights.
    pub(crate) fn nurse(&mut self) {
        if self.nursing.is_empty() {
            return;
        }
        let all: Vec<(PlayerId, Nursing)> = self.nursing.iter().map(|(by, n)| (*by, n.clone())).collect();
        // A step to the side is no walking off.
        let reach = self.number("treat_mate_mm", 2500) + 500;
        for (by, now) in all {
            let calm = |id| {
                let here = self.players.get(id).filter(|p| p.here && !p.put_away);
                here.filter(|_| !self.fights.is_armed(id) && !self.fights.has_fallen(id)).map(|p| p.pos)
            };
            let near = calm(by).zip(calm(now.mate)).is_some_and(|(a, b)| a.within(b, self.arm(by, reach)));
            let struck = self.fights.hurt(now.mate).is_none_or(|h| h.since != now.blows.1)
                || self.fights.hurt(by).is_some_and(|h| h.since != 0 && now.blows.0 != Some(h.since));
            if !near || struck {
                self.stop_nursing(by);
            } else if now.until <= self.step {
                self.finish_nursing(by, &now);
            }
        }
    }

    fn finish_nursing(&mut self, by: PlayerId, now: &Nursing) {
        let used = vec![(now.item, 1)];
        let treatment = self.content.treatment(now.item);
        let healed = treatment.and_then(|t| self.fights.treated(now.mate, t, now.part.into(), self.step));
        // Rest may have healed it by now, or the item may have been put away.
        let taken = healed.filter(|_| self.players.bag_mut(by).is_some_and(|bag| bag.take(&used).is_ok()));
        let Some(healed) = taken else { return self.stop_nursing(by) };
        self.fights.set_treated(now.mate, healed, self.step);
        self.count(|b| &mut b.used, &used);
        self.nursing.remove(&by);
        self.practise(by, crate::skills::DEFENDING, "skill_for_treating");
        self.tell_nursing(by, now.mate, (now.item, now.part), 0, true);
    }

    fn tell_nursing(&mut self, by: PlayerId, mate: PlayerId, (item, part): (ItemId, u8), until: u64, worked: bool) {
        for to in [by, mate] {
            self.tell(to, Event::TreatingMate { by, mate, item, part, until, worked });
        }
    }

    /// As for the own treatments: what the content of today no longer knows ends with loading, and nothing is lost.
    pub(crate) fn forget_old_nursing(&mut self) {
        let content = &self.content;
        self.nursing.retain(|_, n| content.treatment(n.item).is_some_and(|known| fits(known, n.part.into())));
    }

    /// Only what can have begun is read from a save.
    pub(crate) fn nursing_fits(&self) -> bool {
        let longest = self.step + 60 * STEPS_PER_SECOND;
        self.nursing.iter().all(|(by, n)| {
            let known = |id: PlayerId| self.players.get(id).is_some();
            *by != n.mate && known(*by) && known(n.mate) && n.until <= longest && self.nurse_of(n.mate) == Some(*by)
        })
    }
}
