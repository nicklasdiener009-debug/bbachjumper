//! Making a piece with components, putting it on, and finding out which reactions there are. Package A of
//! docs/plan/GEAR.md.

use super::{place_of, World};
use crate::commands::Who;
use crate::gear::{smithed, whole_wear, MOST_OF_A_KIND};
use crate::Piece;
use ff_api::{Audience, CraftAct, CraftSign, GearSign, PlayerId, Refusal};
use ff_combat::{good_work, worn_as, Parts, Smithed};
use ff_content::{Ability, ItemId, Works, MOST_SOCKETS};

/// Nobody chooses these: smithing leaves them.
const FLAW: &str = "flaw";

impl World {
    pub(super) fn craft_act(&mut self, who: Who, act: &CraftAct) -> Result<(), Refusal> {
        match act {
            CraftAct::Make { item, base, parts, work } => self.make_piece(who, (*item, *base), parts, *work),
            // package A
            CraftAct::Swap { .. } => Err(Refusal::NotPossibleHere {}),
            CraftAct::Wear { piece, on } => self.wear_piece(who, *piece, *on),
        }
    }

    /// Whether this player may use these components on such a piece, and what they cost.
    pub(super) fn chosen(&self, who: Who, item: ItemId, parts: &[u16]) -> Result<(Works, Vec<(ItemId, u32)>), Refusal> {
        let rules = &self.content.gear;
        let pattern = rules.pattern(item).ok_or(Refusal::NotPossibleHere {})?;
        let mut works = Works::default();
        if parts.len() > pattern.sockets.len().min(MOST_SOCKETS) || parts.last() == Some(&0) {
            return Err(Refusal::Invalid {});
        }
        works.parts[..parts.len()].copy_from_slice(parts);
        if !rules.fits(item, &works) {
            return Err(Refusal::Invalid {});
        }
        let order = |stage| self.content.stage(stage).map_or(1, |s| s.order);
        let reached = self.progress.team(who.team).map_or(1, |t| order(t.stage()));
        let can = |skill: Option<Ability>| skill.is_none_or(|a| self.able(who.id, a));
        let mut cost: Vec<(ItemId, u32)> = vec![];
        for (socket, number) in pattern.sockets.iter().zip(parts).filter(|(_, n)| **n > 0) {
            let part = rules.component(*number).ok_or(Refusal::Invalid {})?;
            if socket.takes == FLAW {
                return Err(Refusal::Invalid {});
            }
            if !can(socket.skill) || !can(part.skill) || order(part.stage) > reached {
                return Err(Refusal::NotUnlocked {});
            }
            part.cost.iter().for_each(|(item, n)| add(&mut cost, *item, *n));
        }
        Ok((works, cost))
    }

    fn make_piece(
        &mut self,
        who: Who,
        (item, base): (ItemId, u32),
        parts: &[u16],
        work: [u8; 6],
    ) -> Result<(), Refusal> {
        self.may_change_gear(who.id)?;
        if self.expedition.is_some() || self.is_guest(who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        place_of(&self.content, item).ok_or(Refusal::NotPossibleHere {})?;
        let (works, mut cost) = self.chosen(who, item, parts)?;
        match smithed(&self.content, item) {
            Some(what) if what.has(base) => {
                let first = what.cost(&self.content, base).ok_or(Refusal::NotPossibleHere {})?;
                first.into_iter().for_each(|(item, n)| add(&mut cost, item, n));
            }
            None if base == 0 => add(&mut cost, item, 1),
            _ => return Err(Refusal::Invalid {}),
        }
        // nothing that was made with care goes to make room
        let of_a_kind = self.pieces(who.id).iter().filter(|p| p.item == item);
        if of_a_kind.filter(|p| p.works.parts != [0; MOST_SOCKETS]).count() >= MOST_OF_A_KIND {
            return Err(Refusal::NoRoom {});
        }
        let player = self.players.get(who.id).ok_or(Refusal::NotInGame {})?;
        let (mut bag, maker) = (player.bag.clone(), player.team);
        bag.take(&cost)?;
        self.count(|b| &mut b.used, &cost);
        self.set_bag(who, bag);
        let mut piece = Piece { item, maker, left: 1, parts: base, works };
        piece.left = whole_wear(self, &piece, good_work(&self.content, work));
        self.fights.pieces.entry(who.id).or_default().push(piece);
        self.leave_the_best(who.id, item, true);
        self.tag_pieces(who.id);
        let tag = self.pieces(who.id).last().map_or(0, |p| p.works.tag);
        self.put_on(who.id, tag);
        self.practise(who.id, crate::skills::TINKERING, "skill_for_fitting");
        self.discover(who);
        let sign = GearSign::Craft { sign: CraftSign::Made { piece: tag, flaw: 0 } };
        self.gear_sign(Some(Audience::Player { player: who.id }), who.id, sign);
        Ok(())
    }

    fn wear_piece(&mut self, who: Who, tag: u16, on: bool) -> Result<(), Refusal> {
        self.may_change_gear(who.id)?;
        let n = self.fights.tagged(who.id, tag).ok_or(Refusal::NoSuchThing {})?;
        let place = place_of(&self.content, self.pieces(who.id)[n].item).ok_or(Refusal::NotPossibleHere {})?;
        if on {
            self.put_on(who.id, tag);
            self.discover(who);
            return Ok(());
        }
        if !self.worn_places(who.id).contains(&(place, n)) {
            return Err(Refusal::Invalid {});
        }
        self.fights.kit_mut(who.id).on.remove(&(place as u8));
        let (mut gear, nothing) = (self.fights.gear(who.id), self.fights.nothing_on(who.id));
        match place {
            0 => (gear.weapon, gear.fine, gear.parts) = (nothing.weapon, nothing.fine, nothing.parts),
            1..=3 => gear.armour[place - 1] = 0,
            _ => {}
        }
        self.set_gear(who.id, gear);
        Ok(())
    }

    /// Puts on one of the own pieces, in place of what was there.
    pub(crate) fn put_on(&mut self, id: PlayerId, tag: u16) {
        let Some(piece) = self.fights.tagged(id, tag).map(|n| self.pieces(id)[n]) else { return };
        let Some(place) = place_of(&self.content, piece.item) else { return };
        self.fights.kit_mut(id).on.insert(place as u8, tag);
        let mut gear = self.fights.gear(id);
        match smithed(&self.content, piece.item) {
            Some(Smithed::Weapon(weapon)) => {
                (gear.weapon, gear.fine) = (weapon, true);
                gear.parts = Parts::from_packed(piece.parts).unwrap_or_default();
            }
            Some(Smithed::Armour { part, make }) => gear.armour[part] = worn_as(make, piece.parts),
            None => {}
        }
        self.set_gear(id, gear);
    }

    /// Reactions of what somebody has on that nobody of their team had before.
    fn discover(&mut self, who: Who) {
        let Some(sum) = self.fights.sum(who.id) else { return };
        let mut new: Vec<u16> = sum.reactions.iter().map(|(n, _)| *n).collect();
        new.sort_unstable();
        new.dedup();
        new.retain(|n| self.found_reactions(who.team).binary_search(n).is_err());
        if new.is_empty() {
            return;
        }
        let found = self.fights.kits.found.entry(who.team).or_default();
        found.extend(&new);
        found.sort_unstable();
        for reaction in new {
            self.practise(who.id, crate::skills::TINKERING, "skill_for_reaction");
            let sign = GearSign::Craft { sign: CraftSign::Found { reaction } };
            self.gear_sign(Some(Audience::Team { team: who.team }), who.id, sign);
        }
    }
}

fn add(cost: &mut Vec<(ItemId, u32)>, item: ItemId, n: u32) {
    match cost.iter_mut().find(|(i, _)| *i == item) {
        Some((_, all)) => *all += n,
        None => cost.push((item, n)),
    }
}
