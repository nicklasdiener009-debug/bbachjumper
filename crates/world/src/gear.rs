//! Gear made in the factory. Armour, and weapons that strike harder than the free plain ones, are goods until a player
//! puts one on. From then on it is that player's own piece: it carries the mark of their team, wears out, and goes to
//! whoever strikes its wearer down.
//!
//! In a world where weapons are made (`Rules::weapons_are_made`) only bare hands are free. Everybody can put a weapon
//! and armour together by hand from materials of their choice (`forge`), each of which changes
//! what comes of it; one from the factory is of steel.
//!
//! What a player is shown to fight with and wear (`Fights::gear`) never has more than their pieces give.
//!
//! The pieces a player has on cross to other worlds with them (`carried.rs`). On an expedition nothing new is made
//! into a piece: what lies in the pocket can be worn, and comes home or is lost like all other goods.

use crate::beasts::is_beast;
use crate::commands::Who;
use crate::guards::is_guard;
use crate::kit::SECOND;
use crate::strays::is_stray;
use crate::World;
pub use ff_api::Piece;
use ff_api::{GearCode, PlayerId, Refusal, OWN_MAKER};
use ff_base::Rng;
use ff_combat::{
    armour_item, armour_of, fine_item, good_work, make_of, most_wear, plies_of, scarred_full, scarred_mend_cost,
    weapon_of, worn_as, Gear, Parts, Smithed, Tuned, FISTS, MAKES, PIECE, PLACES_OF_ARMOUR, PLACE_OF_ARMOUR, WEAPONS,
};
use ff_content::{Content, ItemId, Stat, Works};
use ff_players::Bag;

/// So many pieces of one kind a player can own; a fourth stays with whoever wore it.
pub(crate) const MOST_OF_A_KIND: usize = 3;

/// Of tools one for every kind of head, since each does something else.
pub(crate) fn most_of(content: &Content, item: ItemId) -> usize {
    if content.made(item, 0).is_some() {
        4
    } else {
        MOST_OF_A_KIND
    }
}

/// The goods of every kind of piece there is in this content.
pub(crate) fn kinds(content: &Content) -> impl Iterator<Item = ItemId> + '_ {
    let parts = 0..PLACES_OF_ARMOUR.len();
    let armour = parts.flat_map(|part| (1..MAKES.len() as u8).filter_map(move |make| armour_item(part, make)));
    let weapons = (0..WEAPONS.len() as u8).filter_map(fine_item);
    let fitted = content.gear.patterns.iter().flat_map(|p| p.goods.iter().copied());
    armour.chain(weapons).filter_map(|name| content.find_item(name)).chain(fitted)
}

/// Of those that are alike the one with the tag `on` is in use, else the most worn.
pub(crate) fn in_use(pieces: &[Piece], on: Option<u16>, item: ItemId, parts: u32) -> Option<usize> {
    let alike = |n: &usize| (pieces[*n].item, pieces[*n].parts) == (item, parts);
    let chosen = |n: &usize| on.is_some_and(|tag| tag > 0 && pieces[*n].works.tag == tag);
    (0..pieces.len()).filter(alike).min_by_key(|n| (!chosen(n), pieces[*n].left))
}

/// Which weapon or armour these goods are, if they have first parts.
pub(crate) fn smithed(content: &Content, item: ItemId) -> Option<Smithed> {
    let armour = || armour_of(content, item).map(|(part, make)| Smithed::Armour { part, make });
    weapon_of(content, item).map(Smithed::Weapon).or_else(armour)
}

/// `Piece::packed` has room for 511. How many blows a piece holds that was made so well, with what is fitted to it.
pub(crate) fn whole_wear(world: &World, piece: &Piece, good: u32) -> u16 {
    let kind = world.content.gear.pattern(piece.item).filter(|_| smithed(&world.content, piece.item).is_none());
    let blows = match kind {
        Some(kind) => world.number(&format!("gear_wear_{}", kind.id), 60),
        None => most_wear(&world.content, piece.item, piece.parts, good).into(),
    };
    // good work makes a tool last longer too
    let smithed = world.content.made(piece.item, piece.parts).map_or(0, |_| u64::from(good.min(100)));
    let blows = blows * (10_000 + smithed * world.number("smith_wear_pct", 0).min(100)) / 10_000;
    // a plain one is as it always was
    let more = if piece.works.parts == Works::default().parts { 0 } else { world.own_number(piece, Stat::Wear) };
    let whole = (blows as i64 * (100 + more) / 100).clamp(1, 500) as u16;
    scarred_full(&world.content, whole, piece.works.past.mends)
}

/// Is this put together from parts that there are?
pub(crate) fn has_parts(content: &Content, p: &Piece) -> bool {
    let tool = || p.parts == 0 || content.made(p.item, p.parts).is_some();
    smithed(content, p.item).map_or_else(tool, |what| what.has(p.parts)) && content.gear.fits(p.item, &p.works)
}

/// What a choice comes to: what is really worn, and what making the missing pieces costs.
struct Fitted {
    gear: Gear,
    bag: Bag,
    new: Vec<Piece>,
}

impl World {
    /// The pieces a player owns.
    pub fn pieces(&self, player: PlayerId) -> &[Piece] {
        self.fights.pieces.get(&player).map_or(&[], Vec::as_slice)
    }

    /// Whoever is in a fight, lies on the ground or raids can't change: nobody puts on plate in front of a blade. What
    /// is chosen and not owned yet is made of goods from the bag.
    pub(crate) fn equip(&mut self, who: Who, code: GearCode) -> Result<(), Refusal> {
        let mut gear = Gear::from_code(code).ok_or(Refusal::NotPossibleHere {})?;
        self.may_change_gear(who.id)?;
        if !gear.fine {
            // whichever there is of this kind, the most worn first
            let item = fine_item(gear.weapon).and_then(|name| self.content.find_item(name));
            let own = self.pieces(who.id).iter().filter(|p| Some(p.item) == item).min_by_key(|p| p.left);
            gear.parts = own.and_then(|p| Parts::from_packed(p.parts)).unwrap_or_default();
        }
        // A raider from another world chooses among the plain weapons: a piece made here would
        // be lost on the way home.
        let fitted = self.fitted(who.id, gear, !self.is_guest(who.id))?;
        for mut piece in fitted.new {
            // Made by others and stolen, it stays theirs to see.
            if let Some((maker, _)) = self.signs_from_bag(who, None, piece.item, 1).first() {
                piece.maker = *maker;
            }
            self.count(|b| &mut b.used, &[(piece.item, 1)]);
            self.fights.pieces.entry(who.id).or_default().push(piece);
            self.leave_the_best(who.id, piece.item, true);
        }
        self.tag_pieces(who.id);
        self.set_bag(who, fitted.bag);
        self.set_gear(who.id, fitted.gear);
        Ok(())
    }

    /// Goods for a further place go on as they come from the bag, and are a piece from then on.
    pub(crate) fn don(&mut self, who: Who, item: ItemId) -> Result<(), Refusal> {
        self.may_change_gear(who.id)?;
        let further = armour_of(&self.content, item).is_some_and(|(part, _)| part >= 3);
        // out on an expedition, or raiding, a piece made of it could not come home
        if !further || self.expedition.is_some() || self.is_guest(who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        let bag = self.bag_with(who, |bag| bag.take(&vec![(item, 1)]))?;
        let mut piece = Piece { item, maker: who.team, left: 1, parts: 0, works: Works::default() };
        piece.left = whole_wear(self, &piece, 0);
        // made by others and stolen, it stays theirs to see
        if let Some((maker, _)) = self.signs_from_bag(who, None, item, 1).first() {
            piece.maker = *maker;
        }
        self.set_bag(who, bag);
        self.count(|b| &mut b.used, &[(item, 1)]);
        self.fights.pieces.entry(who.id).or_default().push(piece);
        self.leave_the_best(who.id, item, true);
        self.tag_pieces(who.id);
        if let Some(tag) = self.pieces(who.id).last().map(|p| p.works.tag) {
            self.put_on(who.id, tag);
        }
        Ok(())
    }

    /// Smiths a weapon or a piece of armour from goods in the bag, and it is in use at once. The better the `work`, the
    /// longer it lasts.
    pub(crate) fn forge(&mut self, who: Who, what: u8, packed: u32, work: [u8; 6]) -> Result<(), Refusal> {
        self.may_change_gear(who.id)?;
        if self.expedition.is_some() || self.is_guest(who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        let what = Smithed::from_number(what).filter(|w| w.has(packed)).ok_or(Refusal::NotPossibleHere {})?;
        let item = what.item().and_then(|name| self.content.find_item(name)).ok_or(Refusal::NotPossibleHere {})?;
        let cost = what.cost(&self.content, packed).ok_or(Refusal::NotPossibleHere {})?;
        let (paid, maker) = (self.can_pay(who, &cost)?, who.team);
        self.pay(who, paid);
        let parts = Parts::from_packed(packed).unwrap_or_default();
        let left = most_wear(&self.content, item, packed, good_work(&self.content, work));
        self.fights.pieces.entry(who.id).or_default().push(Piece {
            item,
            maker,
            left,
            parts: packed,
            works: Works::default(),
        });
        self.leave_the_best(who.id, item, true);
        self.tag_pieces(who.id);
        let mut gear = self.fights.gear(who.id);
        match what {
            Smithed::Weapon(weapon) => (gear.weapon, gear.fine, gear.parts) = (weapon, true, parts),
            Smithed::Armour { part, make } => match gear.armour.get_mut(part) {
                Some(piece) => *piece = worn_as(make, packed),
                // a further place is known by the piece that is on in it
                None => {
                    if let Some(tag) = self.pieces(who.id).last().map(|p| p.works.tag) {
                        self.put_on(who.id, tag);
                    }
                    return Ok(());
                }
            },
        }
        self.set_gear(who.id, gear);
        Ok(())
    }

    /// Of one kind nobody keeps more than three: the most worn go, those with something fitted to them last, but not one
    /// that was `just_made`.
    pub(crate) fn leave_the_best(&mut self, id: PlayerId, item: ItemId, just_made: bool) {
        let most = most_of(&self.content, item);
        let Some(pieces) = self.fights.pieces.get_mut(&id) else { return };
        while pieces.iter().filter(|q| q.item == item).count() > most {
            let old = pieces.len() - usize::from(just_made);
            let fitted = |p: &Piece| crate::kit::has_chosen_parts(&self.content, p);
            let worst =
                (0..old).filter(|n| pieces[*n].item == item).min_by_key(|n| (fitted(&pieces[*n]), pieces[*n].left));
            let Some(worst) = worst else { return };
            // a new piece may get its tag, and would be on where it was
            let tag = pieces.remove(worst).works.tag;
            if let Some(kit) = self.fights.kits.of.get_mut(&id) {
                kit.on.retain(|_, on| *on != tag);
            }
        }
    }

    /// Makes the piece of this kind that is in use whole again. It costs a share of what the goods are made of, in
    /// proportion to what is worn off, and no less than one of each.
    pub(crate) fn mend(&mut self, who: Who, item: ItemId) -> Result<(), Refusal> {
        self.may_change_gear(who.id)?;
        // out on an expedition there is no workshop
        if self.expedition.is_some() {
            return Err(Refusal::NotPossibleHere {});
        }
        let pieces = self.pieces(who.id);
        // the one that is worn or held, else the most worn of its kind
        let gear = self.fights.gear(who.id);
        let armour = armour_of(&self.content, item)
            .filter(|(part, make)| make_of(gear.worn(*part)) == *make)
            .map(|(part, _)| plies_of(gear.worn(part)));
        let weapon = gear.fine && weapon_of(&self.content, item) == Some(gear.weapon);
        let on = crate::kit::place_of(&self.content, item).and_then(|place| self.fights.kits.on(who.id, place));
        let held = armour.or(weapon.then_some(gear.parts.packed())).and_then(|parts| in_use(pieces, on, item, parts));
        let worst = (0..pieces.len()).filter(|n| pieces[*n].item == item).min_by_key(|n| pieces[*n].left);
        let n = held.or(worst).ok_or(Refusal::NoSuchThing {})?;
        self.mend_piece(who, n)
    }

    /// Mends the own piece at `n`. It costs what is worn off, and leaves a scar: the piece is never quite as whole
    /// again, and easier to mend.
    pub(crate) fn mend_piece(&mut self, who: Who, n: usize) -> Result<(), Refusal> {
        // out on an expedition there is no workshop
        if self.expedition.is_some() {
            return Err(Refusal::NotPossibleHere {});
        }
        let piece = *self.pieces(who.id).get(n).ok_or(Refusal::NoSuchThing {})?;
        // every flask is paid for where it is filled
        if self.is_flask(piece.item) {
            return Err(Refusal::NotPossibleHere {});
        }
        let full = whole_wear(self, &piece, 0);
        let mends = piece.works.past.mends;
        let cost = scarred_mend_cost(&self.content, piece.item, piece.parts, piece.left, full, mends);
        let cost = cost.ok_or(Refusal::NotPossibleHere {})?;
        let paid = self.can_pay(who, &cost)?;
        self.pay(who, paid);
        let mut new = piece;
        if !self.able(who.id, ff_content::Ability::NoScar) {
            new.works.past.mends = mends.saturating_add(1);
        }
        new.left = whole_wear(self, &new, 0);
        if let Some(pieces) = self.fights.pieces.get_mut(&who.id) {
            pieces[n] = new;
        }
        self.retune(who.id);
        Ok(())
    }

    /// Whoever is in a fight, lies on the ground, rides or raids can't change.
    pub(crate) fn may_change_gear(&self, id: PlayerId) -> Result<(), Refusal> {
        if self.fights.place(id).is_some() || self.fights.has_fallen(id) {
            return Err(Refusal::Busy {});
        }
        // a rider is in no fight, and could get down again next to a blade
        let rides = self.animals.carries(id);
        if rides || self.hours.raids.visitors().any(|(player, ..)| player == id) {
            return Err(Refusal::NotPossibleHere {});
        }
        Ok(())
    }

    fn is_flask(&self, item: ItemId) -> bool {
        self.content.find_item("flask") == Some(item)
    }

    /// The pieces a player has on: those they take to another world. The maker is told as [`OWN_MAKER`] when it is
    /// their own team.
    pub fn worn_pieces(&self, player: PlayerId) -> Vec<Piece> {
        let pieces = self.pieces(player);
        // flasks are worn in no place, but hang on the belt
        let flasks = pieces.iter().filter(|p| self.is_flask(p.item));
        let worn = self.worn_places(player).into_iter().map(|(_, n)| &pieces[n]);
        let mut all = self.marked_own(player, worn.chain(flasks).copied());
        all.extend(self.head_pieces(player));
        all
    }

    /// What goes along on a trip: the pieces a player has on, and behind them the second weapon. Without a weapon in the
    /// hand the second one stays home, or it would arrive in the hand.
    pub(crate) fn pieces_for_trip(&self, player: PlayerId) -> Vec<Piece> {
        let mut all = self.worn_pieces(player);
        if self.worn_places(player).iter().any(|(place, _)| *place == 0) {
            let second = self.second(player).map(|n| self.pieces(player)[n]);
            all.extend(self.marked_own(player, second.into_iter()));
        }
        all
    }

    fn marked_own(&self, player: PlayerId, pieces: impl Iterator<Item = Piece>) -> Vec<Piece> {
        let team = self.players.get(player).map(|p| p.team);
        pieces.map(|p| if Some(p.maker) == team { Piece { maker: OWN_MAKER, ..p } } else { p }).collect()
    }

    /// Takes every piece of a player out of this world, to go home with them.
    pub(crate) fn pack_pieces(&mut self, player: PlayerId) -> Vec<Piece> {
        let pieces = self.fights.pieces.remove(&player).unwrap_or_default();
        let mut all = self.marked_own(player, pieces.into_iter());
        let heads = self.head_pieces(player);
        self.take_heads(player, &heads);
        all.extend(heads);
        all
    }

    /// Takes away one piece for each of `took`, as far as they are there.
    pub(crate) fn drop_pieces(&mut self, player: PlayerId, took: &[Piece]) {
        let Some(team) = self.players.get(player).map(|p| p.team) else { return };
        self.take_heads(player, took);
        let Some(pieces) = self.fights.pieces.get_mut(&player) else { return };
        for t in took {
            let maker = if t.maker == OWN_MAKER { team } else { t.maker };
            if let Some(n) = pieces.iter().position(|p| *p == Piece { maker, ..*t }) {
                pieces.remove(n);
            }
        }
        if pieces.is_empty() {
            self.fights.pieces.remove(&player);
        }
    }

    /// Gives a player pieces that have crossed from another world. Of one kind the best three stay. The kinds in `on`
    /// they have on at once, as far as they are there.
    pub(crate) fn unpack_pieces(&mut self, player: PlayerId, new: &[Piece], on: &[Piece]) {
        let Some(team) = self.players.get(player).map(|p| p.team) else { return };
        let kinds: Vec<ItemId> = kinds(&self.content).collect();
        let mut come = vec![];
        // of two weapons that come along, the second waits again
        let second = on.iter().filter(|p| weapon_of(&self.content, p.item).is_some()).nth(1).copied();
        let mut waits = None;
        for &p in new {
            if self.unpack_head(player, &p) {
                continue;
            }
            if !kinds.contains(&p.item) || p.left == 0 || !has_parts(&self.content, &p) {
                continue;
            }
            let maker = if p.maker == OWN_MAKER { team } else { p.maker };
            let left = p.left.min(whole_wear(self, &p, 100));
            let mut now = Piece { maker, left, ..p };
            now.works.charge = now.works.charge.min(self.fullest_spring(&now));
            self.fights.pieces.entry(player).or_default().push(now);
            // it may have to take another tag here
            self.tag_pieces(player);
            let tag = self.pieces(player).last().map_or(0, |p| p.works.tag);
            let same = |o: &Piece| (o.item, o.parts, o.works.tag) == (p.item, p.parts, p.works.tag);
            if second.as_ref().is_some_and(same) {
                waits = Some(tag);
            } else if on.iter().any(same) {
                come.push(tag);
            }
            self.leave_the_best(player, p.item, false);
        }
        if !on.is_empty() {
            let mut gear = self.fights.gear(player);
            for p in on {
                if let Some((part, make)) = armour_of(&self.content, p.item) {
                    if let Some(piece) = gear.armour.get_mut(part) {
                        *piece = worn_as(make, p.parts);
                    }
                }
            }
            let weapon =
                on.iter().find_map(|p| Some((weapon_of(&self.content, p.item)?, Parts::from_packed(p.parts)?)));
            if let Some((weapon, parts)) = weapon {
                (gear.weapon, gear.fine, gear.parts) = (weapon, true, parts);
            }
            self.set_gear(player, gear);
        }
        for tag in come {
            self.put_on(player, tag);
            // the tool that went along is still the one that goes before others
            self.choose_if_none(player, tag);
        }
        self.take_off_missing(player);
        if let Some(tag) = waits.filter(|tag| self.fights.tagged(player, *tag).is_some()) {
            self.fights.kit_mut(player).on.insert(SECOND as u8, tag);
            self.retune(player);
        }
    }

    /// With `make`, what is missing is made from the bag, and armour that can't be had refuses the whole wish. Without,
    /// it is left off. The same holds for a weapon where weapons are made; elsewhere it is the plain one then.
    fn fitted(&self, id: PlayerId, mut gear: Gear, make: bool) -> Result<Fitted, Refusal> {
        let player = self.players.get(id).ok_or(Refusal::NotInGame {})?;
        let (mut bag, mut new) = (player.bag.clone(), vec![]);
        let away = self.expedition.is_some();
        let team = player.team;
        let mut have = |item: ItemId, parts: u32| {
            if in_use(self.pieces(id), None, item, parts).is_some() {
                return true;
            }
            // goods are always as the factory makes them
            if parts != 0 {
                return false;
            }
            if away {
                return bag.count(item) > 0;
            }
            if !make || bag.take(&vec![(item, 1)]).is_err() {
                return false;
            }
            let mut piece = Piece { item, maker: team, left: 1, parts: 0, works: Works::default() };
            piece.left = whole_wear(self, &piece, 0);
            new.push(piece);
            true
        };
        for part in 0..3 {
            // content from before there was such a good asks for none
            let item = armour_item(part, make_of(gear.armour[part])).and_then(|name| self.content.find_item(name));
            // another of its kind comes to hand when this one is worn out, or when any is asked for
            let plies = plies_of(gear.armour[part]);
            let next = || self.pieces(id).iter().filter(|p| Some(p.item) == item).min_by_key(|p| p.left);
            if let Some(next) =
                next().filter(|p| in_use(self.pieces(id), None, p.item, plies).is_none() && (!make || plies == 0))
            {
                gear.armour[part] = worn_as(make_of(gear.armour[part]), next.parts);
                continue;
            }
            if item.is_some_and(|item| !have(item, plies)) {
                if make {
                    return Err(Refusal::NotEnoughItems {});
                }
                // out on an expedition goods from the bag do too, and those are as the factory makes them
                let plain = item.is_some_and(|item| have(item, 0));
                gear.armour[part] = if plain { worn_as(make_of(gear.armour[part]), 0) } else { 0 };
            }
        }
        let made = fine_item(gear.weapon).and_then(|name| self.content.find_item(name));
        if gear.fine && !made.is_some_and(|item| have(item, gear.parts.packed())) {
            // when one is worn out or taken the next of its kind comes to hand
            let next = self.pieces(id).iter().filter(|p| Some(p.item) == made && !make).min_by_key(|p| p.left);
            gear.fine = next.is_some();
            gear.parts = next.and_then(|p| Parts::from_packed(p.parts)).unwrap_or_default();
        } else if !gear.fine {
            gear.fine = made.is_some_and(|item| have(item, gear.parts.packed()));
        }
        if !gear.fine {
            gear.parts = Parts::default();
            if self.fights.rules.weapons_are_made && gear.weapon != FISTS {
                if make {
                    return Err(Refusal::NotEnoughItems {});
                }
                gear.weapon = FISTS;
            }
        }
        Ok(Fitted { gear, bag, new })
    }

    /// Takes off what is no longer there.
    pub(crate) fn take_off_missing(&mut self, id: PlayerId) {
        let gear = self.fights.gear(id);
        if let Ok(fitted) = self.fitted(id, gear, false) {
            self.set_gear(id, fitted.gear);
        }
    }

    pub(crate) fn set_gear(&mut self, id: PlayerId, gear: Gear) {
        let gear = Gear { tuned: Tuned::default(), ..gear };
        if gear == self.fights.nothing_on(id) {
            self.fights.gear.remove(&id);
        } else {
            self.fights.gear.insert(id, gear);
        }
        self.retune(id);
        if let Some((g, i)) = self.fights.place(id) {
            let gear = self.fights.gear(id);
            self.fights.groups[g].fight.arm(i, gear);
        }
    }

    /// A blow or arrow of `by` has taken life from `who` on this part. The armour there and the fine weapon of `by` are
    /// a blow older. `weapon` is what struck, if it can wear out.
    /// True when a plate that was torn off took the whole blow with it.
    pub(crate) fn worn(&mut self, by: PlayerId, who: PlayerId, part: usize, weapon: Option<u8>, harm: u32) -> bool {
        let piece = self.struck_piece(who, part);
        let caught = piece.is_some_and(|piece| self.armour_struck(who, piece, part, harm));
        if let Some(weapon) = weapon {
            self.weapon_struck(by, weapon);
        }
        if let Some(piece) = piece {
            let worn = self.fights.gear(who).worn(piece);
            self.wear(who, armour_item(piece, make_of(worn)), plies_of(worn));
        }
        let held = self.fights.gear(by);
        self.wear(by, weapon.filter(|w| held.fine && *w == held.weapon).and_then(fine_item), held.parts.packed());
        caught
    }

    /// The armour part that takes a blow on this part of the body. Where two cover it, chance says which, by what they
    /// cover of it.
    fn struck_piece(&self, who: PlayerId, part: usize) -> Option<usize> {
        PIECE.get(part)?;
        let (main, further) = self.fights.rules.layers(&self.fights.gear(who), part);
        let Some((further, share)) = further else { return Some(main) };
        let mut rng = Rng::new(self.seed, &format!("cover {} {part} {}", who.0, self.step));
        Some(if rng.below(100) < share as u64 { further } else { main })
    }

    pub(crate) fn wear(&mut self, id: PlayerId, item: Option<&str>, parts: u32) {
        let Some(item) = item.and_then(|name| self.content.find_item(name)) else { return };
        let on = crate::kit::place_of(&self.content, item).and_then(|place| self.fights.kits.on(id, place));
        if let Some(n) = in_use(self.pieces(id), on, item, parts) {
            self.wear_at(id, n);
        }
    }

    /// Is this a piece of a further place that is on now? Those are on by their tag alone.
    fn on_further(&self, id: PlayerId, piece: &Piece) -> bool {
        let further = armour_of(&self.content, piece.item).filter(|(part, _)| *part >= 3);
        further.is_some_and(|(part, _)| self.fights.kits.on(id, PLACE_OF_ARMOUR[part]) == Some(piece.works.tag))
    }

    /// A piece that was on in a further place has gone: the most worn other one of its kind comes to hand.
    fn hand_next(&mut self, id: PlayerId, item: ItemId) {
        let next = self.pieces(id).iter().filter(|p| p.item == item).min_by_key(|p| p.left);
        if let Some(tag) = next.map(|p| p.works.tag) {
            self.put_on(id, tag);
        }
    }

    /// The own piece at `n` is a blow older.
    pub(crate) fn wear_at(&mut self, id: PlayerId, n: usize) {
        let Some(piece) = self.pieces(id).get(n).copied() else { return };
        let (item, further) = (piece.item, self.on_further(id, &piece));
        // Who takes good care of their things has blows that wear nothing.
        let keep = u64::from(self.knack(id).keep_pct);
        if keep > 100 && Rng::new(self.seed, &format!("keep {} {} {}", id.0, item.0, self.step)).below(keep) >= 100 {
            return;
        }
        let Some(pieces) = self.fights.pieces.get_mut(&id) else { return };
        pieces[n].left -= 1;
        if pieces[n].left == 0 {
            pieces.remove(n);
            if pieces.is_empty() {
                self.fights.pieces.remove(&id);
            }
            self.take_off_missing(id);
            if further {
                self.hand_next(id, item);
            }
        }
    }

    /// Whoever strikes somebody down takes the pieces they had on.
    pub(crate) fn looted(&mut self, by: PlayerId, who: PlayerId) {
        if is_stray(who) {
            return self.stray_leaves(by);
        }
        // A guard owns nothing, nor does a beast. What a visitor from another world took would be nobody's once they are home.
        if by == who || by == PlayerId(0) || is_guard(by) || is_beast(by) || self.is_guest(by) {
            return;
        }
        self.tag_pieces(who);
        let mut gone = vec![];
        let taken = self.worn_places(who).into_iter().map(|(_, n)| n).chain(self.second(who));
        for tag in taken.map(|n| self.pieces(who)[n].works.tag).collect::<Vec<_>>() {
            let Some(n) = self.fights.tagged(who, tag) else { continue };
            let item = self.pieces(who)[n].item;
            if self.on_further(who, &self.pieces(who)[n]) {
                gone.push(item);
            }
            if self.pieces(by).iter().filter(|p| p.item == item).count() >= most_of(&self.content, item) {
                continue;
            }
            let Some(pieces) = self.fights.pieces.get_mut(&who) else { break };
            let mut piece = pieces.remove(n);
            piece.works.past.hands = piece.works.past.hands.saturating_add(1);
            crate::kit::halve(&mut piece.works.past);
            if pieces.is_empty() {
                self.fights.pieces.remove(&who);
            }
            self.fights.pieces.entry(by).or_default().push(piece);
            self.tag_pieces(by);
        }
        self.retune(by);
        self.take_off_missing(who);
        // what is left of their own comes to hand, as it does for head, body and limbs
        for item in gone {
            if !self.pieces(who).iter().any(|p| self.on_further(who, p) && p.item == item) {
                self.hand_next(who, item);
            }
        }
    }
}
