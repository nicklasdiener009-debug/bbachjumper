//! Bandages, splints and the like: a player heals a wound with what the factory made. In a raid and on an
//! expedition nothing else heals.
//!
//! It takes some seconds of standing still with empty hands. A step, a blow or a drawn sword breaks it off, and only
//! at the end is it used up. A surgeon of the team close by makes it quicker.

use crate::commands::Who;
use crate::World;
use ff_api::{Event, PlayerId, Refusal};
use ff_base::{wire_struct, STEPS_PER_SECOND};
use ff_combat::PARTS_OF_BODY;
use ff_content::{ItemId, Treatment};
use std::collections::BTreeMap;

/// The first arm. Before it come head, chest and belly.
const LIMBS_FROM: usize = 3;

wire_struct! {
    pub struct Tending {
        pub item: ItemId,
        pub part: u8,
        /// The step at which it works.
        pub until: u64,
        /// The step of the last blow before it began.
        pub blow: u64,
    }
}

pub(crate) type AllTending = BTreeMap<PlayerId, Tending>;

/// Whether it is meant for this part of the body.
pub(crate) fn fits(t: &Treatment, part: usize) -> bool {
    part < PARTS_OF_BODY.len() && (!t.limbs || part >= LIMBS_FROM)
}

impl World {
    /// What this player is treating now.
    pub fn tending(&self, player: PlayerId) -> Option<&Tending> {
        self.tending.get(&player)
    }

    pub(crate) fn hands_full(&self, id: PlayerId) -> bool {
        self.hours.raids.carries(id).is_some()
            || self.animals.carries(id)
            || self.tending.contains_key(&id)
            || self.nursing.contains_key(&id)
    }

    pub(crate) fn treat(&mut self, who: Who, item: ItemId, part: u8) -> Result<(), Refusal> {
        let content = std::sync::Arc::clone(&self.content);
        let t = content.treatment(item).ok_or(Refusal::NotPossibleHere {})?;
        if usize::from(part) >= PARTS_OF_BODY.len() {
            return Err(Refusal::Invalid {});
        }
        if self.hands_full(who.id) || self.nurse_of(who.id).is_some() {
            return Err(Refusal::Busy {});
        }
        let player = self.players.get(who.id).ok_or(Refusal::NotInGame {})?;
        player.bag.clone().take(&vec![(item, 1)])?;
        let better = self.fights.treated(who.id, t, part.into()).is_some();
        let hurt = self.fights.hurt(who.id).filter(|_| better && fits(t, part.into()));
        let blow = hurt.ok_or(Refusal::NotPossibleHere {})?.since;

        let turn = player.input.turn;
        self.players.set_input(who.id, ff_players::Input { turn, ..ff_players::Input::default() })?;
        self.players.stop_mining(who.id);
        self.hours.raids.stop_pulling(who.id);
        let pace = u64::from(self.tended_pct(who.id).max(100));
        let until = self.step + (u64::from(t.seconds) * STEPS_PER_SECOND * 100).div_ceil(pace);
        self.tending.insert(who.id, Tending { item, part, until, blow });
        self.tell(who.id, Event::Treating { item, part, until });
        Ok(())
    }

    /// They did something else: nothing is healed and nothing used up.
    pub(crate) fn stop_tending(&mut self, player: PlayerId) {
        if let Some(Tending { item, part, .. }) = self.tending.remove(&player) {
            self.tell(player, Event::Treating { item, part, until: 0 });
        }
        self.stop_nursing(player);
    }

    /// Each step, after the fights.
    pub(crate) fn tend(&mut self) {
        let all: Vec<(PlayerId, Tending)> = self.tending.iter().map(|(id, t)| (*id, t.clone())).collect();
        for (id, now) in all {
            let calm = self.players.get(id).is_some_and(|p| p.here)
                && !self.fights.is_armed(id)
                && !self.fights.has_fallen(id)
                && self.fights.hurt(id).is_some_and(|h| h.since == now.blow);
            if !calm {
                self.stop_tending(id);
            } else if now.until <= self.step {
                self.finish_tending(id, &now);
            }
        }
    }

    fn finish_tending(&mut self, id: PlayerId, now: &Tending) {
        let content = std::sync::Arc::clone(&self.content);
        let used = vec![(now.item, 1)];
        let healed = content.treatment(now.item).and_then(|t| self.fights.treated(id, t, now.part.into()));
        // Rest may have healed it by now, or the item may have been put away.
        let taken = healed.filter(|_| self.players.bag_mut(id).is_some_and(|bag| bag.take(&used).is_ok()));
        let Some(healed) = taken else { return self.stop_tending(id) };
        self.fights.set_hurt(id, healed);
        self.count(|b| &mut b.used, &used);
        self.tending.remove(&id);
        self.practise(id, crate::skills::DEFENDING, "skill_for_treating");
        self.tell(id, Event::Treated { item: now.item, part: now.part });
    }

    /// What the content of today no longer knows ends with loading. Nothing is lost: it is used up only at the end.
    pub(crate) fn forget_old_treatments(&mut self) {
        let content = &self.content;
        self.tending.retain(|_, t| content.treatment(t.item).is_some_and(|known| fits(known, t.part.into())));
    }

    /// Only what can have begun is read from a save.
    pub(crate) fn tending_fits(&self) -> bool {
        let longest = self.step + 60 * STEPS_PER_SECOND;
        self.tending.iter().all(|(player, t)| self.players.get(*player).is_some() && t.until <= longest)
    }
}
