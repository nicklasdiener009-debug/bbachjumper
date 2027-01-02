//! Making a piece with components, putting it on, and finding out which reactions there are. Package A of
//! docs/plan/GEAR.md.

use super::{place_of, World, SECOND};
use crate::commands::Who;
use crate::gear::{most_of, smithed, whole_wear};
use crate::tools::TOOL;
use crate::Piece;
use ff_api::{Audience, CraftAct, CraftSign, GearSign, PlayerId, Refusal};
use ff_base::Rng;
use ff_combat::{good_work, worn_as, Parts, Smithed};
use ff_content::{Ability, Component, Content, Does, ItemId, Made, Socket, StageId, Works, MOST_SOCKETS};

/// Nobody chooses these: smithing leaves them.
const FLAW: &str = "flaw";

impl World {
    pub(super) fn craft_act(&mut self, who: Who, act: &CraftAct) -> Result<(), Refusal> {
        match act {
            CraftAct::Make { item, base, parts, work } => self.make_piece(who, (*item, *base), parts, *work),
            CraftAct::Swap { piece, socket, part } => self.swap_part(who, *piece, *socket, *part),
            CraftAct::Wear { piece, on } => self.wear_piece(who, *piece, *on),
            CraftAct::Refit { piece, base, work } => self.refit_tool(who, *piece, *base, *work),
            CraftAct::Second { piece, on } => self.second_weapon(who, *piece, *on),
            CraftAct::Change {} => self.change_weapons(who),
            CraftAct::Don { item } => self.don(who, *item),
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
        let mut cost: Vec<(ItemId, u32)> = vec![];
        for (socket, number) in pattern.sockets.iter().zip(parts).filter(|(_, n)| **n > 0) {
            let part = self.may_fit(who, socket, *number)?;
            part.cost.iter().for_each(|(item, n)| add(&mut cost, *item, *n));
        }
        Ok((works, cost))
    }

    /// The component of this number, if this player may put it into such a socket.
    fn may_fit(&self, who: Who, socket: &Socket, number: u16) -> Result<&Component, Refusal> {
        let part = self.content.gear.component(number).ok_or(Refusal::Invalid {})?;
        // smithing leaves flaws; only a good mistake is one that is chosen
        if socket.takes == FLAW && !self.able(who.id, Ability::KeepFlaw) {
            return Err(Refusal::Invalid {});
        }
        let can = |skill: Option<Ability>| skill.is_none_or(|a| self.able(who.id, a));
        if !can(socket.skill) || !can(part.skill) || !self.has_reached(who, part.stage) {
            return Err(Refusal::NotUnlocked {});
        }
        Ok(part)
    }

    fn has_reached(&self, who: Who, stage: StageId) -> bool {
        let order = |stage| self.content.stage(stage).map_or(1, |s| s.order);
        order(stage) <= self.progress.team(who.team).map_or(1, |t| order(t.stage()))
    }

    /// The tool of these first parts, all of which the team knows by now.
    fn tool_from(&self, who: Who, item: ItemId, base: u32) -> Result<Made<'_>, Refusal> {
        let made = self.content.made(item, base).ok_or(Refusal::Invalid {})?;
        let known = made.parts.iter().all(|p| self.has_reached(who, p.stage));
        known.then_some(made).ok_or(Refusal::NotUnlocked {})
    }

    /// Puts other first parts into an own tool. It costs what is new in it. What it has got used to and what is fitted
    /// to it stays; a new head is as whole as a new tool, and has no scars yet.
    fn refit_tool(&mut self, who: Who, tag: u16, base: u32, work: [u8; 6]) -> Result<(), Refusal> {
        self.may_change_gear(who.id)?;
        if self.expedition.is_some() || self.is_guest(who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        let n = self.fights.tagged(who.id, tag).ok_or(Refusal::NoSuchThing {})?;
        let mut piece = self.pieces(who.id)[n];
        let old = self.content.made(piece.item, piece.parts).ok_or(Refusal::NotPossibleHere {})?;
        let new = self.tool_from(who, piece.item, base)?;
        let (cost, head) = (new.cost_from(&old), old.head().id != new.head().id || old.metal().id != new.metal().id);
        if piece.parts == base {
            return Err(Refusal::Invalid {});
        }
        let paid = self.can_pay(who, &cost)?;
        self.pay(who, paid);
        piece.parts = base;
        if head {
            piece.works.past.mends = 0;
            piece.left = whole_wear(self, &piece, good_work(&self.content, work));
        }
        if let Some(pieces) = self.fights.pieces.get_mut(&who.id) {
            pieces[n] = piece;
        }
        self.put_on(who.id, tag);
        self.choose_tool(who.id, n, true);
        self.practise(who.id, crate::skills::TINKERING, "skill_for_fitting");
        self.discover(who);
        Ok(())
    }

    /// Takes one component out and puts another in, or none. The old one is lost, what the piece has got used to stays.
    fn swap_part(&mut self, who: Who, tag: u16, socket: u8, number: u16) -> Result<(), Refusal> {
        self.may_change_gear(who.id)?;
        if self.expedition.is_some() || self.is_guest(who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        if !self.able(who.id, Ability::Recast) {
            return Err(Refusal::NotUnlocked {});
        }
        let n = self.fights.tagged(who.id, tag).ok_or(Refusal::NoSuchThing {})?;
        let mut piece = self.pieces(who.id)[n];
        let pattern = self.content.gear.pattern(piece.item).ok_or(Refusal::NotPossibleHere {})?;
        // a load of flasks would all change for the price of one
        pattern.place.ok_or(Refusal::NotPossibleHere {})?;
        let into = pattern.sockets.get(usize::from(socket)).ok_or(Refusal::Invalid {})?;
        let old = piece.works.parts[usize::from(socket)];
        // a flaw can be turned into another one, not away
        if old == number || number == 0 && into.takes == FLAW {
            return Err(Refusal::Invalid {});
        }
        let mut cost = vec![];
        if number > 0 {
            cost.clone_from(&self.may_fit(who, into, number)?.cost);
        }
        piece.works.parts[usize::from(socket)] = number;
        if !self.content.gear.fits(piece.item, &piece.works) {
            return Err(Refusal::Invalid {});
        }
        let paid = self.can_pay(who, &cost)?;
        self.pay(who, paid);
        piece.left = piece.left.min(whole_wear(self, &piece, 100));
        if let Some(pieces) = self.fights.pieces.get_mut(&who.id) {
            pieces[n] = piece;
        }
        self.retune(who.id);
        self.practise(who.id, crate::skills::TINKERING, "skill_for_fitting");
        self.discover(who);
        Ok(())
    }

    /// The flaw that the work leaves in the piece with this tag, 0 for none. The worse the heat and the five beats, the
    /// likelier, and which one follows from what went wrong.
    fn flaw_of(&self, who: PlayerId, tag: u16, work: [u8; 6]) -> u16 {
        let bad = 100u32.saturating_sub(good_work(&self.content, work));
        let over = bad.saturating_sub(self.number("gear_flaw_grace", 10) as u32);
        let chance = u64::from(over) * self.number("gear_flaw_pct", 100) / 100;
        let mine = (u64::from(who.0) << 16 | u64::from(tag)) ^ self.step << 32;
        if Rng::new(self.seed ^ mine, "flaw").below(100) >= chance {
            return 0;
        }
        self.content.gear.component_named(went_wrong(&self.content, work)).map_or(0, |c| c.number)
    }

    /// What the piece with this tag lacks: each reaction of a single piece that is one trait short, as the number of the
    /// reaction, the trait and how much of it is missing. Only for whoever can read the grain; empty for others.
    pub fn lacking(&self, player: PlayerId, tag: u16) -> Vec<(u16, u8, i32)> {
        let Some(n) = self.fights.tagged(player, tag) else { return vec![] };
        if !self.able(player, Ability::ReadTraits) {
            return vec![];
        }
        let now = self.fights.kit(player).map_or(0, |k| k.now);
        let sum = self.content.sum(&[self.as_worn(&self.pieces(player)[n])], now);
        let has = |t: u8| sum.traits[usize::from(t)];
        let open = self.content.gear.reactions.iter().filter(|r| {
            !r.worn && !sum.reactions.iter().any(|(n, _)| *n == r.number) && r.without.iter().all(|t| has(*t) == 0)
        });
        let short = open.filter_map(|r| {
            let mut missing = r.needs.iter().filter(|(t, n)| has(*t) < *n);
            let (t, n) = missing.next()?;
            missing.next().is_none().then(|| (r.number, *t, n - has(*t)))
        });
        short.collect()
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
        let carried = self.players.get(who.id).map_or(0, |p| p.bag.count(item));
        match smithed(&self.content, item) {
            Some(what) if what.has(base) => {
                let first = what.cost(&self.content, base).ok_or(Refusal::NotPossibleHere {})?;
                first.into_iter().for_each(|(item, n)| add(&mut cost, item, n));
            }
            // a plain tool is what factories make; without one in the bag it is made here, of its parts
            None if base == 0 && (carried > 0 || self.content.made(item, 0).is_none()) => add(&mut cost, item, 1),
            None => self.tool_from(who, item, base)?.cost().into_iter().for_each(|(item, n)| add(&mut cost, item, n)),
            _ => return Err(Refusal::Invalid {}),
        }
        // nothing that was made with care goes to make room, and no tool at all
        let tool = self.content.made(item, 0).is_some();
        let of_a_kind = self.pieces(who.id).iter().filter(|p| p.item == item);
        if of_a_kind.filter(|p| tool || has_chosen_parts(&self.content, p)).count() >= most_of(&self.content, item) {
            return Err(Refusal::NoRoom {});
        }
        let (paid, maker) = (self.can_pay(who, &cost)?, who.team);
        self.pay(who, paid);
        let mut piece = Piece { item, maker, left: 1, parts: base, works };
        let good = good_work(&self.content, work);
        piece.left = whole_wear(self, &piece, good);
        self.fights.pieces.entry(who.id).or_default().push(piece);
        self.leave_the_best(who.id, item, true);
        self.tag_pieces(who.id);
        let tag = self.pieces(who.id).last().map_or(0, |p| p.works.tag);
        let socket = self.content.gear.pattern(item).and_then(|p| p.sockets.iter().position(|s| s.takes == FLAW));
        let flaw = match socket {
            // whoever chose one gets that one
            Some(n) if piece.works.parts[n] > 0 => piece.works.parts[n],
            Some(n) => {
                let flaw = self.flaw_of(who.id, tag, work);
                piece.works.tag = tag;
                piece.works.parts[n] = flaw;
                piece.left = whole_wear(self, &piece, good);
                if let Some(last) = self.fights.pieces.get_mut(&who.id).and_then(|all| all.last_mut()) {
                    *last = piece;
                }
                flaw
            }
            None => 0,
        };
        self.put_on(who.id, tag);
        if let Some(n) = self.fights.tagged(who.id, tag) {
            self.choose_tool(who.id, n, true);
        }
        self.practise(who.id, crate::skills::TINKERING, "skill_for_fitting");
        self.discover(who);
        let sign = GearSign::Craft { sign: CraftSign::Made { piece: tag, flaw } };
        self.gear_sign(Some(Audience::Player { player: who.id }), who.id, sign);
        Ok(())
    }

    fn wear_piece(&mut self, who: Who, tag: u16, on: bool) -> Result<(), Refusal> {
        self.may_change_gear(who.id)?;
        let n = self.fights.tagged(who.id, tag).ok_or(Refusal::NoSuchThing {})?;
        let place = place_of(&self.content, self.pieces(who.id)[n].item).ok_or(Refusal::NotPossibleHere {})?;
        if on {
            self.put_on(who.id, tag);
            self.choose_tool(who.id, n, true);
            self.discover(who);
            return Ok(());
        }
        let chosen = self.choose_tool(who.id, n, false);
        if !self.worn_places(who.id).contains(&(place, n)) {
            // another tool is in the hand now, but this one would have come back
            return if chosen { Ok(()) } else { Err(Refusal::Invalid {}) };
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

    /// Where among the own pieces the second weapon is.
    pub(crate) fn second(&self, id: PlayerId) -> Option<usize> {
        self.fights.tagged(id, self.fights.kits.on(id, SECOND)?)
    }

    fn second_weapon(&mut self, who: Who, tag: u16, on: bool) -> Result<(), Refusal> {
        self.may_change_gear(who.id)?;
        let n = self.fights.tagged(who.id, tag).ok_or(Refusal::NoSuchThing {})?;
        if !matches!(smithed(&self.content, self.pieces(who.id)[n].item), Some(Smithed::Weapon(_))) {
            return Err(Refusal::NotPossibleHere {});
        }
        if !on {
            if self.fights.kits.on(who.id, SECOND) != Some(tag) {
                return Err(Refusal::Invalid {});
            }
            self.fights.kit_mut(who.id).on.remove(&(SECOND as u8));
        } else if self.worn_places(who.id).contains(&(0, n)) {
            return Err(Refusal::Invalid {});
        } else {
            self.fights.kit_mut(who.id).on.insert(SECOND as u8, tag);
        }
        Ok(())
    }

    /// Takes the second weapon in hand. Near a fight this goes too, with the weapon put away, but not in the middle of
    /// being struck, on the ground or in the saddle.
    fn change_weapons(&mut self, who: Who) -> Result<(), Refusal> {
        if self.fights.has_fallen(who.id) || self.fights.is_open(who.id) {
            return Err(Refusal::Busy {});
        }
        if self.animals.carries(who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        // an arrow strikes with what its archer has in hand when it lands
        if self.fights.arrows.iter().any(|a| a.by == who.id) {
            return Err(Refusal::Busy {});
        }
        let second = self.second(who.id).ok_or(Refusal::NoSuchThing {})?;
        let tag = self.pieces(who.id)[second].works.tag;
        let held = self.worn_places(who.id).into_iter().find(|(place, _)| *place == 0);
        let held = held.map(|(_, n)| self.pieces(who.id)[n].works.tag);
        self.fights.kit_mut(who.id).on.remove(&(SECOND as u8));
        self.put_on(who.id, tag);
        if let Some(held) = held {
            self.fights.kit_mut(who.id).on.insert(SECOND as u8, held);
        }
        self.discover(who);
        Ok(())
    }

    /// Puts on one of the own pieces, in place of what was there.
    pub(crate) fn put_on(&mut self, id: PlayerId, tag: u16) {
        let Some(piece) = self.fights.tagged(id, tag).map(|n| self.pieces(id)[n]) else { return };
        let Some(place) = place_of(&self.content, piece.item) else { return };
        let kit = self.fights.kit_mut(id);
        if kit.on.insert(place as u8, tag) != Some(tag) && place == TOOL {
            kit.under.retain(|u| !u.is(Does::Swing));
        }
        let mut gear = self.fights.gear(id);
        match smithed(&self.content, piece.item) {
            Some(Smithed::Weapon(weapon)) => {
                (gear.weapon, gear.fine) = (weapon, true);
                gear.parts = Parts::from_packed(piece.parts).unwrap_or_default();
            }
            Some(Smithed::Armour { part, make }) => {
                // what is on a further place is told by the piece itself
                if let Some(armour) = gear.armour.get_mut(part) {
                    *armour = worn_as(make, piece.parts);
                }
            }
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

/// Whether somebody has put something into it: a flaw alone is not that. A tool of chosen parts counts too.
pub(crate) fn has_chosen_parts(content: &Content, piece: &Piece) -> bool {
    let sockets = content.gear.pattern(piece.item).map_or(&[][..], |p| &p.sockets);
    let flaw = |n: usize| sockets.get(n).is_some_and(|s| s.takes == FLAW);
    let tool = piece.parts != 0 && content.made(piece.item, piece.parts).is_some();
    tool || piece.works.parts.iter().enumerate().any(|(n, part)| *part > 0 && !flaw(n))
}

/// Which flaw bad work leaves: too hot burns the edge, too cold shuts it, uneven beats warp, and so on.
fn went_wrong(content: &Content, work: [u8; 6]) -> &'static str {
    let of = |id: &str, else_: i64| content.balance.get(id).copied().unwrap_or(else_);
    let [heat, blows @ ..] = work;
    let off = i64::from(heat) - of("smith_heat_pct", 85);
    let heat = (off.abs() - of("smith_heat_near_pct", 8)).max(0) * 4;
    let (near, wide) = (of("smith_beat_near_steps", 4), of("smith_beat_wide_steps", 16).max(1));
    let leans = blows.map(|b| i64::from(b) - 128);
    let beats = leans.iter().map(|l| (l.abs() - near).clamp(0, wide) * 100 / wide).sum::<i64>() / leans.len() as i64;
    let missed: Vec<i64> = leans.into_iter().filter(|l| l.abs() > near).collect();
    if heat > beats {
        return match () {
            () if off > 0 && beats > 0 => "overworked",
            () if off > 0 => "burnt_edge",
            // never hot enough to let the dirt out
            () if heat >= 100 => "trapped_slag",
            () => "cold_shut",
        };
    }
    match () {
        () if missed.len() == 1 => "loose_rivet",
        () if missed.iter().all(|l| *l < 0) => "hairline_crack",
        () if missed.iter().all(|l| *l > 0) => "soft_spot",
        () => "warp",
    }
}

fn add(cost: &mut Vec<(ItemId, u32)>, item: ItemId, n: u32) {
    match cost.iter_mut().find(|(i, _)| *i == item) {
        Some((_, all)) => *all += n,
        None => cost.push((item, n)),
    }
}
