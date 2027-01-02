//! Gear beyond a weapon and three pieces of armour: what is fitted to a piece, which of its pieces a player has on, and
//! what all of that comes to. See docs/plan/GEAR.md.
//!
//! One file for each area, so that they don't meet: `craft.rs` making and fitting, `acts.rs` what acts in a fight and at
//! work, `keep.rs` plates, wear and habits, `wind.rs` springs, `arm.rs` the tool arm, `brews.rs` flasks and vats.
//!
//! What gear comes to (`Fights::sum`) is never saved: it follows from the pieces, what is on and `Kit::now`. Whatever
//! changes one of these calls [`World::retune`].

mod acts;
pub(crate) mod arm;
pub(crate) mod brews;
mod craft;
pub(crate) use craft::has_chosen_parts;
mod keep;
pub(crate) use keep::halve;
pub(crate) mod wind;

pub(crate) use acts::Under;

use crate::commands::Who;
use crate::gear::{in_use, whole_wear};
use crate::{Fights, Piece, World};
use ff_api::{Audience, Event, GearAct, GearSign, PlayerId, Refusal, TeamId};
use ff_base::{wire_struct, STEPS_PER_SECOND};
use ff_combat::{
    armour_item, armour_of, base_names, fine_item, make_of, plies_of, worn_as, Gear, Tuned, PLACE_OF_ARMOUR,
};
use ff_content::{
    Ability, Content, Does, ItemId, Season, Sprung, Stat, Sum, When, While, Worn, CHOSEN_TOOLS, PLACES, STAT_COUNT,
    WHILES,
};
use std::collections::BTreeMap;

/// The world looks so often at what is so with everybody, in steps.
const LOOK_STEPS: u64 = 10;
/// Whoever hasn't walked for so long stands still.
const STILL_STEPS: u64 = 2 * STEPS_PER_SECOND;

wire_struct! {
    /// What a player has on beyond their code of gear, and what goes on with it.
    #[derive(Default)]
    pub struct Kit {
        /// Which piece is on in each place, by its tag. For the first four places only a preference among pieces that
        /// are alike: what is worn there says the code of gear. From [`CHOSEN_TOOLS`] on: the tool of each kind that
        /// they have chosen, which comes into the hand by itself.
        pub on: BTreeMap<u8, u16>,
        /// The bits of `WHILES` that were so at the last look.
        pub now: u32,
        /// The step at which they last walked.
        pub walked: u64,
        /// What acts on them for a time.
        pub under: Vec<Under>,
        /// Until when an act rests, by its moment and what it does.
        pub rests: BTreeMap<(u8, u8), u64>,
        pub winds: Option<wind::Winding>,
        pub arm: arm::Arm,
        /// The step at which each wound spring loses its next turn, by the tag of its piece.
        pub springs: BTreeMap<u16, u64>,
    }
}

wire_struct! {
    #[derive(Default)]
    pub struct Kits {
        /// Only those who have something on or about them.
        pub of: BTreeMap<PlayerId, Kit>,
        /// The reactions that each team has had, rising.
        pub found: BTreeMap<TeamId, Vec<u16>>,
    }
}

impl Kits {
    pub(crate) fn is_empty(&self) -> bool {
        self.of.is_empty() && self.found.is_empty()
    }
    /// A save names nobody with nothing on or about them, whenever it is made.
    fn tidy(&mut self, id: PlayerId) {
        if self.of.get(&id).is_some_and(|k| *k == Kit::default()) {
            self.of.remove(&id);
        }
    }
    /// Which piece is on in this place.
    pub(crate) fn on(&self, id: PlayerId, place: usize) -> Option<u16> {
        self.of.get(&id)?.on.get(&(place as u8)).copied()
    }
}

/// The place in [`PLACES`] of a second weapon. What is in it is neither worn nor held: it counts for nothing until it
/// is taken in hand.
pub(crate) const SECOND: usize = 11;

/// Where a piece of these goods is worn, see [`PLACES`]. `None`: it isn't, like a flask.
pub(crate) fn place_of(content: &Content, item: ItemId) -> Option<usize> {
    if let Some((part, _)) = armour_of(content, item) {
        return PLACE_OF_ARMOUR.get(part).copied();
    }
    content.gear.pattern(item).and_then(|p| p.place).map(usize::from)
}

/// The goods and first parts that a code of gear shows in the first four places.
fn shown(content: &Content, gear: Gear, place: usize) -> Option<(ItemId, u32)> {
    let (name, parts) = match place {
        0 if gear.fine => (fine_item(gear.weapon)?, gear.parts.packed()),
        1..=3 => (armour_item(place - 1, make_of(gear.armour[place - 1]))?, plies_of(gear.armour[place - 1])),
        _ => return None,
    };
    Some((content.find_item(name)?, parts))
}

impl Fights {
    /// What everything that this player has on comes to. `None`: nothing out of the ordinary.
    pub fn sum(&self, player: PlayerId) -> Option<&Sum> {
        self.sums.get(&player).map(|s| &s.0)
    }
    pub fn kit(&self, player: PlayerId) -> Option<&Kit> {
        self.kits.of.get(&player)
    }
    pub(crate) fn tuned(&self, player: PlayerId) -> Tuned {
        self.sums.get(&player).map_or(Tuned::default(), |s| s.1)
    }
    pub(crate) fn kit_mut(&mut self, player: PlayerId) -> &mut Kit {
        self.kits.of.entry(player).or_default()
    }
    /// Where among the pieces of a player the one with this tag is.
    pub(crate) fn tagged(&self, player: PlayerId, tag: u16) -> Option<usize> {
        self.pieces.get(&player)?.iter().position(|p| tag > 0 && p.works.tag == tag)
    }

    /// The numbers behind a kit are ones that there can be.
    pub(crate) fn kits_fit(&self, content: &Content, step: u64) -> bool {
        let longest = step + 3600 * STEPS_PER_SECOND;
        let good = |(id, kit): (&PlayerId, &Kit)| {
            *kit != Kit::default()
                && kit.now >> WHILES.len() == 0
                && kit.walked <= step
                && kit.arm.sound(longest)
                && kit.rests.values().all(|until| *until <= longest)
                && kit.winds.is_none_or(|w| w.next <= longest)
                && kit.springs.iter().all(|(tag, at)| *tag > 0 && *at <= step + 4 * 3600 * STEPS_PER_SECOND)
                && kit.under.iter().all(|u| u.until <= longest && Does::from_number(u.does).is_some())
                && kit.on.iter().all(|(place, tag)| {
                    let piece = self.tagged(*id, *tag).map(|n| &self.pieces[id][n]);
                    let chosen = |p: &Piece| Some(content.made(p.item, p.parts)?.kind as u8 + CHOSEN_TOOLS);
                    piece.is_some_and(|p| {
                        let second = usize::from(*place) == SECOND && ff_combat::weapon_of(content, p.item).is_some();
                        place_of(content, p.item) == Some(usize::from(*place)) || chosen(p) == Some(*place) || second
                    })
                })
        };
        let rising = |list: &Vec<u16>| !list.is_empty() && list.windows(2).all(|w| w[0] < w[1]);
        !self.kits.is_empty() && self.kits.of.iter().all(good) && self.kits.found.values().all(rising)
    }
}

impl World {
    /// The team's reactions that it has had, by their numbers.
    pub fn found_reactions(&self, team: TeamId) -> &[u16] {
        self.fights.kits.found.get(&team).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn gear_act(&mut self, who: Who, act: &GearAct) -> Result<(), Refusal> {
        let done = match act {
            GearAct::Craft { act } => self.craft_act(who, act),
            GearAct::Keep { act } => self.keep_act(who, act),
            GearAct::Wind { act } => self.wind_act(who, act),
            GearAct::Arm { act } => self.arm_act(who, act),
            GearAct::Brew { act } => self.brew_act(who, act),
        };
        // whatever else is done with gear takes the hands off the crank
        if done.is_ok() && !matches!(act, GearAct::Wind { .. }) {
            self.stop_winding(who.id);
        }
        self.fights.kits.tidy(who.id);
        done
    }

    /// Tells what happened with somebody's gear.
    pub(crate) fn gear_sign(&mut self, to: Option<Audience>, by: PlayerId, sign: GearSign) {
        let Some(pos) = self.body_of(by).map(|b| b.pos) else { return };
        self.events.push((to.unwrap_or(Audience::Place { pos }), Event::Gear { by, pos, sign }));
    }

    /// After every step of the fights, also on an expedition.
    pub(crate) fn kit_step(&mut self) {
        self.brew_step();
        if self.fights.kits.of.is_empty() && self.fights.sums.is_empty() {
            return;
        }
        self.acts_step();
        self.wind_step();
        self.arm_step();
        if self.step.is_multiple_of(LOOK_STEPS) {
            let all: Vec<PlayerId> = self.fights.sums.keys().copied().collect();
            for id in all {
                let Some((now, walked)) = self.what_is_so(id) else { continue };
                let kit = self.fights.kit_mut(id);
                kit.walked = walked;
                if std::mem::replace(&mut kit.now, now) != now {
                    self.retune(id);
                }
            }
        }
        self.fights.kits.of.retain(|_, kit| *kit != Kit::default());
    }

    /// The bits of `WHILES` that are so with this player, and when they last walked.
    fn what_is_so(&self, id: PlayerId) -> Option<(u32, u64)> {
        let body = self.body_of(id)?;
        let player = self.players.get(id)?;
        let kit = self.fights.kit(id);
        let tick = self.tick();
        let walks = match self.fights.fighter(id).filter(|f| !f.bare) {
            Some(_) => self.fights.wishes.get(&id).is_some_and(|w| (w.right, w.forward) != Default::default()),
            None => (player.input.right, player.input.forward) != (0, 0),
        };
        let walked = if walks { self.step } else { kit.map_or(self.step, |k| k.walked) };
        let mate =
            !self.mates_near(player.team, body.pos, self.length("gear_mate_mm", 0)).iter().all(|other| *other == id);
        let away = self.expedition.is_some() || self.is_guest(id) || {
            let mut raiders = self.hours.raids.visitors();
            raiders.any(|(raider, ..)| raider == id)
        };
        let life = self.fights.hurt(id).map_or(i64::MAX, |h| h.life);
        let worn = || self.worn_places(id).into_iter().map(|(_, n)| &self.pieces(id)[n]);
        let springs = || worn().filter(|p| self.has_spring(p));
        let so = |w: While| match w {
            While::Night => ff_weather::night(tick) as u64 >= self.number("stray_dark_permille", 900),
            While::Rain => ff_weather::at(self.seed, tick).rain > 0,
            While::Winter => self.content.season(tick) == Season::Winter,
            While::Wound => springs().any(|p| p.works.charge > 0),
            While::Unwound => springs().next().is_some() && springs().all(|p| p.works.charge == 0),
            While::LowLife => life < self.fights.rules.life * 1000 / 3,
            While::Alone => !mate,
            While::BesideMate => mate,
            While::OwnLand => !away && self.stands_on_land_of(id, player.team),
            While::Away => away,
            While::Still => self.step >= walked + STILL_STEPS,
            While::Running => player.input.sprint && walks,
            While::Bare => worn().any(|p| p.works.lost > 0),
            While::Smoke => self.in_smoke(body.pos),
        };
        let now = WHILES.iter().filter(|(w, _)| so(*w)).fold(0, |bits, (w, _)| bits | 1 << *w as u32);
        Some((now, walked))
    }

    /// Everything that a player has on: the place, and where it is among their pieces.
    pub(crate) fn worn_places(&self, id: PlayerId) -> Vec<(usize, usize)> {
        let gear = self.fights.gear(id);
        let pieces = self.pieces(id);
        let find = |place: usize| {
            let on = self.fights.kits.on(id, place);
            let n = match shown(&self.content, gear, place) {
                Some((item, parts)) => in_use(pieces, on, item, parts),
                None if place > 3 => on.and_then(|tag| self.fights.tagged(id, tag)),
                None => None,
            };
            n.map(|n| (place, n))
        };
        (0..PLACES.len()).filter(|place| *place != SECOND).filter_map(find).collect()
    }

    /// The pieces that a player has on, with their places.
    pub fn wears(&self, id: PlayerId) -> Vec<(usize, &Piece)> {
        self.worn_places(id).into_iter().map(|(place, n)| (place, &self.pieces(id)[n])).collect()
    }

    /// How whole a piece is, for the eye: 0 falls apart, 3 like new.
    pub fn wholeness(&self, piece: &Piece) -> u8 {
        let whole = u32::from(whole_wear(self, piece, 0));
        (u32::from(piece.left) * 4 / whole).min(3) as u8
    }

    /// What a piece is made of, as the content knows it. For goods that have no first parts of their own that is the
    /// component `base_<goods>`, if there is one.
    pub(crate) fn as_worn(&self, piece: &Piece) -> Worn {
        let mut base = base_names(&self.content, piece.item, piece.parts);
        if base.is_empty() {
            base.extend(self.content.item(piece.item).map(|i| format!("base_{}", i.id)));
        }
        // a mended piece is scarred, more with every few times
        let mends = u64::from(piece.works.past.mends).min(self.number("gear_scar_most", 5));
        if mends > 0 {
            base.push(format!("scar_{}", mends.div_ceil(2).min(3)));
        }
        Worn { item: piece.item, base, works: piece.works }
    }

    /// The numbers of a piece by itself, whatever else is worn.
    pub(crate) fn own_number(&self, piece: &Piece, stat: Stat) -> i64 {
        self.content.sum(&[self.as_worn(piece)], 0).each[0][stat as usize].into()
    }

    /// Works out anew what the gear of a player comes to, after anything about it has changed. In a fight it counts at
    /// once.
    pub(crate) fn retune(&mut self, id: PlayerId) {
        let pieces = self.fights.pieces.get(&id);
        if let Some(kit) = self.fights.kits.of.get_mut(&id) {
            kit.on.retain(|_, tag| pieces.is_some_and(|all| all.iter().any(|p| p.works.tag == *tag)));
        }
        let worn = self.worn_places(id);
        // one piece can't be in the hand and wait as well
        let in_hand = worn.iter().find(|(place, _)| *place == 0).map(|(_, n)| self.pieces(id)[*n].works.tag);
        if let Some(kit) = self.fights.kits.of.get_mut(&id) {
            kit.on.retain(|place, tag| usize::from(*place) != SECOND || in_hand != Some(*tag));
        }
        let before = self.fights.tuned(id);
        let under = self.lasting(id);
        if worn.is_empty() && under.is_empty() {
            self.fights.sums.remove(&id);
        } else {
            let list: Vec<Worn> = worn.iter().map(|(_, n)| self.as_worn(&self.pieces(id)[*n])).collect();
            let sum = self.content.sum(&list, self.fights.kit(id).map_or(0, |k| k.now));
            // missing plates are not a part of the sum, only of what the fight gets
            let (mut each, mut whole) = (sum.each.clone(), sum.stats);
            for (i, (place, n)) in worn.iter().enumerate() {
                self.bare(&self.pieces(id)[*n], *place, &mut each[i], &mut whole);
            }
            let of = |place: usize| worn.iter().position(|(p, _)| *p == place).map(|n| each[n]);
            let mut armour = [1, 2, 3].map(|place| of(place).unwrap_or([0; STAT_COUNT]));
            // the further places for armour, each with what is on it, as `worn_as` says it, and its numbers
            let mut further = vec![];
            for (i, (place, n)) in worn.iter().enumerate() {
                let piece = self.pieces(id)[*n];
                if let Some((part, make)) = armour_of(&self.content, piece.item).filter(|(part, _)| *part >= 3) {
                    if PLACE_OF_ARMOUR[part] == *place {
                        further.push((part, worn_as(make, piece.parts), each[i]));
                    }
                }
            }
            let pieces = armour.iter_mut().chain(further.iter_mut().map(|(_, _, stats)| stats));
            acts::lasting_on(&under, &mut whole, pieces);
            let mut tuned = Tuned::new(&whole, [Some(&armour[0]), Some(&armour[1]), Some(&armour[2])]);
            for (part, worn, stats) in further {
                tuned = tuned.with_extra(part, worn, &stats);
            }
            // a fight has to know whether the crossbow in the hand is wound
            if let Some(i) = worn.iter().position(|(place, _)| *place == 0) {
                if self.content.sprung(&list[i]) == Some(Sprung::Crossbow) {
                    tuned = tuned.with_turns(self.pieces(id)[worn[i].1].works.charge);
                }
            }
            self.fights.sums.insert(id, (sum, tuned));
        }
        self.fights.kits.tidy(id);
        // greaves, haste and chill change how fast somebody walks
        self.set_pace_of(id);
        if self.fights.tuned(id) != before {
            if let Some((g, i)) = self.fights.place(id) {
                let gear = self.fights.gear(id);
                self.fights.groups[g].fight.arm(i, gear);
            }
        }
    }

    /// Every piece gets a tag that no other of its owner has. Those from before tags get theirs when somebody joins.
    pub(crate) fn tag_pieces(&mut self, id: PlayerId) {
        let Some(pieces) = self.fights.pieces.get_mut(&id) else { return };
        for n in 0..pieces.len() {
            let tag = pieces[n].works.tag;
            if tag == 0 || pieces[..n].iter().any(|p| p.works.tag == tag) {
                let free = (1..u16::MAX).find(|t| pieces.iter().all(|p| p.works.tag != *t));
                pieces[n].works.tag = free.unwrap_or(0);
            }
        }
    }

    /// A blow, arrow or spell of `by` has taken life from `who`.
    pub(crate) fn gear_hit(&mut self, by: PlayerId, who: PlayerId, harm: u32) {
        if by != PlayerId(0) && by != who {
            self.spend_edge(by);
            self.happens(by, When::Hit, Some(who), harm);
        }
        // a blow breaks off winding
        self.stop_winding(who);
        self.happens(who, When::Struck, Some(by), harm);
    }

    /// Something has happened that gear may act on. `other` is who struck or was struck, `harm` the life it took.
    pub(crate) fn happens(&mut self, id: PlayerId, when: When, other: Option<PlayerId>, harm: u32) {
        if when == When::Parry && self.able(id, Ability::QuickWind) {
            self.parry_winds(id);
        }
        let Some((sum, _)) = self.fights.sums.get(&id) else { return };
        if sum.acts.iter().any(|(_, a)| a.when == when) {
            self.act(id, when, other, harm);
        }
    }
}
