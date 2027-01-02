//! Players who fight: taking a sword in the hand, who is near enough to whom, life and wounds, and getting up again.
//! What a blade does is decided in `ff-combat`.
//!
//! Everybody near a drawn sword is in one fight with it, also without a sword of their own: anybody can be struck. Who
//! has none in the hand walks as always and only shows the fight where they are.

use crate::arrows::{Arrow, MOST_ARROWS};
use crate::commands::Who;
use crate::gear::Piece;
use crate::guards::is_guard;
use crate::kit::Kits;
use crate::spells::{Cast, MOST_SPELLS};
use crate::strays::is_stray;
use crate::watch::is_watch;
use crate::wounds::{Edge, Wounds, BROKEN};
use crate::{LoadError, World};
use ff_api::{Audience, Axis, Event, GearCode, PlayerId, Refusal};
use ff_base::{wire_struct, Bad, Pos, Reader, Wire, STEPS_PER_SECOND};
use ff_combat::maths::{self, MM};
use ff_combat::{
    wound, Field, Fight, Fighter, Gear, Input, Reach, Rules, Tuned, What, FISTS, MOST_FIGHTERS, PARTS_OF_BODY,
};
use ff_content::{Ability, Content, ItemId, Sum, Treatment, When};
use std::collections::{BTreeMap, BTreeSet};

/// Whoever is further from a drawn sword than this is in no fight with it. Nobody reaches half as far, and nobody gets
/// from there to within reach before the next look around.
const NEAR_MM: u32 = 12_000;
/// Everybody looks around for others this often.
const LOOK_STEPS: u64 = 10;
/// Where the spikes of a trap go: the left leg.
pub(crate) const LEG: usize = 5;
/// The other leg stands for a fall, so that nobody takes one for a trap.
const FALLEN_ON: usize = 6;
pub const LEGS: [usize; 2] = [LEG, FALLEN_ON];
/// A fight reaches this far from its middle when it begins, and goes on until somebody is `FAR_MM` away from there.
const WIDE_MM: u32 = 120_000;
const FAR_MM: u32 = 130_000;
/// Before a clock of a fight has counted so far, all swords are put away once. That is after half a year without any
/// quiet moment.
const LONGEST: u64 = 1 << 30;

wire_struct! {
    /// How somebody is who is not whole: life in thousandths, parts in hundredths of a point.
    pub struct Hurt {
        pub life: i64,
        pub parts: Vec<i64>,
        /// The step of the last blow.
        pub since: u64,
    }
}

wire_struct! {
    /// What a player with a sword in the hand wants: the last `Fight`.
    #[derive(Copy, Default)]
    pub struct Wish {
        pub seen: u64,
        pub yaw: i32,
        pub pitch: i32,
        pub turn: u16,
        pub reach: i8,
        pub buttons: u8,
        pub right: Axis,
        pub forward: Axis,
    }
}

impl Wish {
    /// The world counts to the right, a fight to the left.
    pub(crate) fn input(&self, began: u64) -> Input {
        let axis = |a: Axis| (i32::from(a.get()) * 100 / 127) as i8;
        Input {
            seen: u32::try_from(self.seen.saturating_sub(began)).unwrap_or(u32::MAX),
            yaw: self.yaw.saturating_neg(),
            pitch: self.pitch,
            face: Field::angle(self.turn) as i32,
            reach: self.reach,
            buttons: self.buttons,
            left: -axis(self.right),
            forward: axis(self.forward),
        }
    }
}

/// Some players who are near each other. `who` stands in rising order, and the fighters in the same.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Group {
    pub field: Field,
    pub who: Vec<PlayerId>,
    pub fight: Fight,
}

/// The blows of a step that gear feels: by whom, against whom, and on which part.
#[derive(Default)]
struct Blows {
    wounds: Vec<(PlayerId, PlayerId, usize, u32)>,
    deaths: Vec<(PlayerId, PlayerId)>,
    /// Who came down with a weapon in the hand, and how fast, in millimetres a second.
    landed: Vec<(PlayerId, u32)>,
    /// Who held a blow of whom, for what their gear does then.
    held: Vec<(PlayerId, When, PlayerId)>,
    /// Who has just stepped aside.
    dodged: Vec<PlayerId>,
}

/// Where a player is in the list of groups, and there in the list of fighters.
type Place = (usize, usize);

/// Somebody who stands in the world, a player or a guard.
#[derive(Clone, Copy)]
pub(crate) struct Body {
    pub pos: Pos,
    pub turn: u16,
    /// Blades of one team don't touch each other.
    pub team: i64,
    /// Steps of a place in one millimetre of this body: 1 small, the world's scale tall. A fight is among one size.
    pub scale: i32,
}

#[derive(Clone)]
pub struct Fights {
    pub(crate) rules: Rules,
    /// Steps of a place in one millimetre of who fights. Not part of the state.
    pub(crate) scale: i32,
    /// The step of the world at which the clock of all fights stood at 0.
    began: u64,
    pub(crate) groups: Vec<Group>,
    pub(crate) wishes: BTreeMap<PlayerId, Wish>,
    pub(crate) hurt: BTreeMap<PlayerId, Hurt>,
    /// What bleeds or is broken, only of those who are hurt. Saved in a section of its own.
    pub(crate) wounds: BTreeMap<PlayerId, Wounds>,
    /// Who lies on the ground, and the step at which they get up.
    pub(crate) fallen: BTreeMap<PlayerId, u64>,
    /// What each player has chosen, unless it is the longsword in work clothes. Saved in a section of its own.
    pub(crate) gear: BTreeMap<PlayerId, Gear>,
    /// The pieces each player owns, unless none. Saved in a section of its own.
    pub(crate) pieces: BTreeMap<PlayerId, Vec<Piece>>,
    /// What they have on beyond that. Saved in a section of its own.
    pub(crate) kits: Kits,
    /// What the gear of each player comes to, see `kit/mod.rs`. Worked out anew after loading.
    pub(crate) sums: BTreeMap<PlayerId, (Sum, Tuned)>,
    /// What is in the air. Saved in a section of its own.
    pub(crate) arrows: Vec<Arrow>,
    /// Spells whose marks lie and have not burst yet. Saved in a section of its own.
    pub(crate) spells: Vec<Cast>,
}

impl Fights {
    pub(crate) fn new(content: &Content, scale: i32) -> Result<Self, LoadError> {
        Ok(Self {
            rules: Field::rules(Rules::new(content)?),
            scale,
            began: 0,
            groups: vec![],
            wishes: BTreeMap::new(),
            hurt: BTreeMap::new(),
            wounds: BTreeMap::new(),
            fallen: BTreeMap::new(),
            gear: BTreeMap::new(),
            pieces: BTreeMap::new(),
            kits: Kits::default(),
            sums: BTreeMap::new(),
            arrows: vec![],
            spells: vec![],
        })
    }

    pub fn rules(&self) -> &Rules {
        &self.rules
    }
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }
    /// The step of the world at which the clock of all fights stood at 0.
    pub fn began(&self) -> u64 {
        self.began
    }
    /// How somebody is who is not whole.
    pub fn hurt(&self, player: PlayerId) -> Option<&Hurt> {
        self.hurt.get(&player)
    }
    /// What each player with a sword in the hand wants, until their next wish.
    pub fn wishes(&self) -> impl Iterator<Item = (PlayerId, &Wish)> + '_ {
        self.wishes.iter().map(|(id, wish)| (*id, wish))
    }
    /// Who lies on the ground, with the step at which they get up.
    pub fn fallen(&self) -> impl Iterator<Item = (PlayerId, u64)> + '_ {
        self.fallen.iter().map(|(id, until)| (*id, *until))
    }
    pub fn has_fallen(&self, player: PlayerId) -> bool {
        self.fallen.contains_key(&player)
    }
    /// The step at which somebody who lies on the ground gets up.
    pub fn lies_until(&self, player: PlayerId) -> Option<u64> {
        self.fallen.get(&player).copied()
    }
    /// What this player fights with and wears.
    pub fn gear(&self, player: PlayerId) -> Gear {
        let gear = self.gear.get(&player).copied().unwrap_or(self.nothing_on(player));
        Gear { tuned: self.tuned(player), ..gear }
    }
    /// What somebody has who has put nothing on: bare hands, or in a world where plain weapons are free a longsword.
    /// Guards are given theirs and always have the longsword.
    pub(crate) fn nothing_on(&self, id: PlayerId) -> Gear {
        Gear { weapon: if self.rules.weapons_are_made && !is_guard(id) { FISTS } else { 0 }, ..Gear::default() }
    }
    /// Has this player a sword in the hand?
    pub fn is_armed(&self, player: PlayerId) -> bool {
        self.fighter(player).is_some_and(|f| !f.bare)
    }
    /// The fighter of somebody who is near a drawn sword.
    pub fn fighter(&self, player: PlayerId) -> Option<&Fighter> {
        self.place(player).map(|(g, i)| &self.groups[g].fight.fighters[i])
    }

    pub(crate) fn place(&self, player: PlayerId) -> Option<Place> {
        self.groups.iter().enumerate().find_map(|(g, group)| Some((g, group.who.binary_search(&player).ok()?)))
    }

    /// Whoever has a sword in the hand is moved by the fight and not by walking.
    pub(crate) fn held(&self) -> impl Iterator<Item = PlayerId> + '_ {
        let armed = |g: &Group| {
            let all = g.who.iter().zip(&g.fight.fighters);
            all.filter(|(_, f)| !f.bare).map(|(id, _)| *id).collect::<Vec<_>>()
        };
        self.groups.iter().flat_map(armed)
    }

    /// Makes groups of those who are near each other, with at least one drawn sword in each. `bodies` are all who stand
    /// in the world and don't ride. `draws` is about to take a sword in the hand.
    fn look_around(&mut self, step: u64, bodies: &BTreeMap<PlayerId, Body>, draws: Option<PlayerId>) {
        let old = std::mem::take(&mut self.groups);
        if old.is_empty() {
            self.began = step;
        }
        let place: BTreeMap<PlayerId, Place> = old
            .iter()
            .enumerate()
            .flat_map(|(g, group)| group.who.iter().enumerate().map(move |(i, id)| (*id, (g, i))))
            .collect();
        // who holds everybody near them in a fight: a drawn sword, or a blow whose end is still open
        let holds = |id: PlayerId| {
            draws == Some(id)
                || place.get(&id).is_some_and(|&(g, i)| {
                    let f = &old[g].fight.fighters[i];
                    f.alive && !f.bare || old[g].fight.is_open(i)
                })
        };
        let armed: BTreeSet<PlayerId> = bodies.keys().copied().filter(|id| holds(*id)).collect();
        let mut free: BTreeMap<PlayerId, Pos> = bodies.iter().map(|(id, p)| (*id, p.pos)).collect();
        // the new groups; a number stands for an old one that stays as it is
        let mut groups: Vec<Result<Group, usize>> = vec![];
        for first in &armed {
            let Some(middle) = free.remove(first) else { continue };
            // a fight counts in the millimetres of its fighters, so it is among those of one size
            let scale = bodies[first].scale;
            let far = scale as u32;
            let mut who = vec![(*first, middle)];
            let mut next = 0;
            while let Some(&(id, pos)) = who.get(next) {
                next += 1;
                let joins = |(other, at): &(&PlayerId, &Pos)| {
                    bodies[*other].scale == scale
                        && within(pos, **at, NEAR_MM * far)
                        && within(middle, **at, WIDE_MM * far)
                        && (armed.contains(&id) || armed.contains(other))
                };
                let room = MOST_FIGHTERS - who.len();
                let come: Vec<_> = free.iter().filter(joins).take(room).map(|(id, at)| (*id, *at)).collect();
                free.retain(|id, _| come.iter().all(|(other, _)| other != id));
                who.extend(come);
            }
            who.sort_unstable_by_key(|(id, _)| *id);
            let ids: Vec<PlayerId> = who.iter().map(|(id, _)| *id).collect();
            // the same people as before, and still near the middle: nothing changes
            let same = place.get(first).map(|(g, _)| *g).filter(|g| old[*g].who == ids && old[*g].field.scale == scale);
            if let Some(g) = same.filter(|g| who.iter().all(|(_, at)| within(old[*g].field.middle, *at, FAR_MM * far)))
            {
                groups.push(Err(g));
                continue;
            }
            let field = Field::around(middle, scale);
            let clock = (step - self.began) as u32;
            // whoever is new comes from a fight of their own
            let alone = |id: PlayerId| {
                let mut fight = Fight::at(clock);
                fight.join(self.newcomer(id, bodies[&id], &field));
                fight
            };
            // whoever has changed their size comes anew too: what a fight counts of them means nothing at the other
            let kept = |id: &PlayerId| place.get(id).filter(|(g, _)| old[*g].field.scale == scale);
            let new: BTreeMap<PlayerId, Fight> =
                ids.iter().filter(|id| kept(id).is_none()).map(|id| (*id, alone(*id))).collect();
            let whom: Vec<_> = ids
                .iter()
                .map(|id| match kept(id) {
                    Some((g, i)) => (&old[*g].fight, *i, old[*g].field.shift(&field)),
                    None => (&new[id], 0, Default::default()),
                })
                .collect();
            let fight = Fight::gather(clock, &whom);
            groups.push(Ok(Group { field, who: ids, fight }));
        }
        let mut old: Vec<Option<Group>> = old.into_iter().map(Some).collect();
        self.groups = groups.into_iter().filter_map(|g| g.map_or_else(|g| old[g].take(), Some)).collect();
        let groups = &self.groups;
        self.wishes.retain(|id, _| groups.iter().any(|g| g.who.binary_search(id).is_ok()));
    }

    /// What somebody with a sword in the hand wants from now on.
    pub(crate) fn wish_for(&mut self, id: PlayerId, wish: Wish) {
        self.wishes.insert(id, wish);
    }

    /// Where a fight has somebody who holds a sword, and where they look.
    pub(crate) fn stands(&self, id: PlayerId) -> Option<(Pos, u16)> {
        let (g, i) = self.place(id)?;
        let group = &self.groups[g];
        Some(&group.fight.fighters[i]).filter(|f| !f.bare).map(|f| group.field.stands(f))
    }

    /// Somebody who is no more, a guard or a visitor from another world: nothing of them is left. A save that names
    /// them couldn't be read.
    pub(crate) fn forget(&mut self, id: PlayerId) {
        self.send_off(id);
        self.hurt.remove(&id);
        self.wounds.remove(&id);
        self.fallen.remove(&id);
        self.gear.remove(&id);
        self.pieces.remove(&id);
        self.kits.of.remove(&id);
        self.sums.remove(&id);
        self.arrows.retain(|a| a.by != id);
        self.spells.retain(|s| s.by != id);
    }

    /// Whoever is taken somewhere else is in no fight any more, and wants nothing with a sword.
    pub(crate) fn send_off(&mut self, id: PlayerId) {
        self.wishes.remove(&id);
        self.take_out(id);
    }

    fn take_out(&mut self, id: PlayerId) {
        let Some((g, i)) = self.place(id) else { return };
        let group = &mut self.groups[g];
        group.who.remove(i);
        if group.who.is_empty() {
            self.groups.remove(g);
            return;
        }
        let whom: Vec<_> =
            (0..=group.who.len()).filter(|k| *k != i).map(|k| (&group.fight, k, Default::default())).collect();
        // the fight may be one step further than the world: it goes on from where it is
        group.fight = Fight::gather(group.fight.step, &whom);
    }

    /// Is the end of a blow by or against this player still open?
    pub(crate) fn is_open(&self, player: PlayerId) -> bool {
        self.place(player).is_some_and(|(g, i)| self.groups[g].fight.is_open(i))
    }

    /// Somebody without a sword in the hand, as they stand there.
    /// The feet of this player stay where they are; the arms don't.
    pub(crate) fn stop_walking(&mut self, id: PlayerId) {
        if let Some(wish) = self.wishes.get_mut(&id) {
            (wish.right, wish.forward) = (Axis::default(), Axis::default());
        }
    }

    pub(crate) fn newcomer(&self, id: PlayerId, body: Body, field: &Field) -> Fighter {
        let mut f = Fighter::new(&self.rules, 0);
        f.gear = self.gear(id);
        f.team = body.team;
        f.bare = true;
        f.alive = !self.fallen.contains_key(&id);
        // always within reach of the middle: the groups are made that way
        let _ = field.put(&mut f, body.pos, body.turn);
        if let Some(hurt) = self.hurt.get(&id) {
            f.life = hurt.life;
            f.health.copy_from_slice(&hurt.parts);
        }
        f
    }

    /// Rest closes wounds, but only with the sword put away. Out on an expedition nobody rests while they bleed, and no
    /// bone sets by itself.
    fn heal(
        &mut self,
        step: u64,
        after: u64,
        whole: u64,
        raiders: &BTreeSet<PlayerId>,
        out: bool,
        pcts: &BTreeMap<PlayerId, u32>,
    ) {
        let life = self.rules.life * 1000;
        let part = |i: usize| self.rules.health[i] * 100;
        // once a second
        let share = |all: i64| all / whole.max(1) as i64 + 1;
        let mut healed = vec![];
        for (id, hurt) in &mut self.hurt {
            let fighter = self.groups.iter_mut().find_map(|g| {
                let i = g.who.binary_search(id).ok()?;
                g.fight.fighters.get_mut(i)
            });
            let rests =
                fighter.as_ref().is_none_or(|f| f.bare) && !self.fallen.contains_key(id) && !raiders.contains(id);
            if !rests || step < hurt.since + after * STEPS_PER_SECOND {
                continue;
            }
            let mut wounds = self.wounds.get_mut(id);
            if out && wounds.as_ref().is_some_and(|w| w.bleeding()) {
                continue;
            }
            if let Some(w) = wounds.as_mut().filter(|_| !out) {
                w.rest();
            }
            let pct = i64::from(pcts.get(id).copied().unwrap_or(100));
            hurt.life = (hurt.life + share(life) * pct / 100).min(life);
            let broken = |i: usize| wounds.as_ref().is_some_and(|w| w.bones[i] == BROKEN);
            for (i, p) in hurt.parts.iter_mut().enumerate().filter(|(i, _)| !broken(*i)) {
                *p = (*p + share(part(i)) * pct / 100).min(part(i));
            }
            if let Some(w) = wounds {
                w.mend(|i| hurt.parts[i] == part(i));
            }
            if let Some(f) = fighter {
                f.life = hurt.life;
                f.health.copy_from_slice(&hurt.parts);
            }
            let open = self.wounds.get(id).is_some_and(Wounds::open);
            if !open && hurt.life == life && hurt.parts.iter().enumerate().all(|(i, p)| *p == part(i)) {
                healed.push(*id);
            }
        }
        for id in healed {
            self.hurt.remove(&id);
            self.wounds.remove(&id);
        }
    }

    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        self.began.put(out);
        (self.groups.len() as u64).put(out);
        for g in &self.groups {
            g.field.middle.put(out);
            g.who.put(out);
            g.fight.put(out);
        }
        self.wishes.put(out);
        self.hurt.put(out);
        self.fallen.put(out);
    }

    pub(crate) fn write_wounds(&self, out: &mut Vec<u8>) {
        self.wounds.put(out);
    }

    /// The groups that fight at the size of the small, by their place in the list. Comes with its own section.
    pub(crate) fn small_groups(&self) -> Vec<u64> {
        let small = self.groups.iter().enumerate().filter(|(_, g)| g.field.scale != self.scale);
        small.map(|(n, _)| n as u64).collect()
    }

    pub(crate) fn write_small(&self, out: &mut Vec<u8>) {
        self.small_groups().put(out);
    }

    /// Comes after `read`, and only in a world where the two sizes differ.
    pub(crate) fn read_small(&mut self, r: &mut Reader) -> Result<(), Bad> {
        let list: Vec<u64> = Wire::get(r)?;
        if self.scale == 1 || list.is_empty() || !list.windows(2).all(|w| w[0] < w[1]) {
            return Err(Bad::Value);
        }
        for n in list {
            self.groups.get_mut(usize::try_from(n).map_err(|_| Bad::Value)?).ok_or(Bad::Value)?.field.scale = 1;
        }
        Ok(())
    }

    /// Comes after `read`: only who is hurt has wounds.
    pub(crate) fn read_wounds(&mut self, step: u64, r: &mut Reader) -> Result<(), Bad> {
        self.wounds = Wire::get(r)?;
        let good = |(id, w): (&PlayerId, &Wounds)| self.hurt.contains_key(id) && w.possible(step);
        (!self.wounds.is_empty() && self.wounds.iter().all(good)).then_some(()).ok_or(Bad::Value)
    }

    pub(crate) fn has_gear(&self) -> bool {
        !self.gear.is_empty()
    }

    pub(crate) fn write_gear(&self, out: &mut Vec<u8>) {
        let list: Vec<(PlayerId, GearCode)> = self.gear.iter().map(|(id, g)| (*id, g.code())).collect();
        list.put(out);
    }

    pub fn arrows(&self) -> &[Arrow] {
        &self.arrows
    }
    pub(crate) fn write_arrows(&self, out: &mut Vec<u8>) {
        self.arrows.put(out);
    }
    pub(crate) fn read_arrows(&mut self, step: u64, r: &mut Reader) -> Result<(), Bad> {
        self.arrows = Wire::get(r)?;
        let fast = |s: Pos| [s.x, s.y, s.z].iter().all(|n| n.unsigned_abs() <= 200_000);
        let good = !self.arrows.is_empty()
            && self.arrows.len() <= MOST_ARROWS
            && self.arrows.iter().all(|a| fast(a.speed) && a.born <= step);
        good.then_some(()).ok_or(Bad::Value)
    }

    pub fn spells(&self) -> &[Cast] {
        &self.spells
    }
    pub(crate) fn write_spells(&self, out: &mut Vec<u8>) {
        self.spells.put(out);
    }
    pub(crate) fn read_spells(&mut self, step: u64, r: &mut Reader) -> Result<(), Bad> {
        self.spells = Wire::get(r)?;
        // no world is a hundred kilometres wide
        let near = |p: Pos| [p.x, p.y, p.z].iter().all(|n| n.unsigned_abs() <= 100_000_000);
        let good = !self.spells.is_empty()
            && self.spells.len() <= MOST_SPELLS
            && self.spells.iter().all(|s| self.rules.cast(s.spell).is_some() && s.born <= step && near(s.at));
        good.then_some(()).ok_or(Bad::Value)
    }

    pub(crate) fn has_pieces(&self) -> bool {
        !self.pieces.is_empty()
    }

    pub(crate) fn write_pieces(&self, out: &mut Vec<u8>) {
        self.pieces.put(out);
    }

    /// Only goods of which pieces are made, with something left of each.
    pub(crate) fn read_pieces(&mut self, content: &Content, r: &mut Reader) -> Result<(), Bad> {
        self.pieces = Wire::get(r)?;
        let kinds: BTreeSet<ItemId> = crate::gear::kinds(content).collect();
        let few = |list: &[Piece], item| {
            list.iter().filter(|p| p.item == item).count() <= crate::gear::most_of(content, item)
        };
        let good = |list: &Vec<Piece>| {
            !list.is_empty()
                && list.iter().all(|p| {
                    kinds.contains(&p.item) && p.left > 0 && crate::gear::has_parts(content, p) && few(list, p.item)
                })
        };
        (!self.pieces.is_empty() && self.pieces.values().all(good)).then_some(()).ok_or(Bad::Value)
    }

    /// Comes after `read`: the fights learn again what everybody in them holds and wears.
    pub(crate) fn read_gear(&mut self, r: &mut Reader) -> Result<(), Bad> {
        let list: Vec<(PlayerId, GearCode)> = Wire::get(r)?;
        for (id, bytes) in list {
            let mut gear = Gear::from_code(bytes).ok_or(Bad::Value)?;
            // in a save from when plain weapons were free somebody may have one
            if self.rules.weapons_are_made && !gear.fine && !is_guard(id) && !is_watch(id) {
                gear.weapon = FISTS;
            }
            if self.gear.insert(id, gear).is_some() {
                return Err(Bad::Value);
            }
        }
        let mut all = std::mem::take(&mut self.gear);
        all.retain(|id, gear| *gear != self.nothing_on(*id));
        self.gear = all;
        self.arm_all();
        Ok(())
    }

    /// Puts into every hand in a fight what its owner has.
    pub(crate) fn arm_all(&mut self) {
        let mut groups = std::mem::take(&mut self.groups);
        for g in &mut groups {
            for (i, id) in g.who.iter().enumerate() {
                g.fight.arm(i, self.gear(*id));
            }
        }
        self.groups = groups;
    }

    /// Bytes may come from a damaged file: they are checked and never cause a panic. `step` is the world's.
    pub(crate) fn read(content: &Content, scale: i32, step: u64, r: &mut Reader) -> Result<Self, Bad> {
        let rules = Field::rules(Rules::new(content).map_err(|_| Bad::Value)?);
        let mut new = Self {
            rules,
            scale,
            began: Wire::get(r)?,
            groups: vec![],
            wishes: <_>::default(),
            hurt: <_>::default(),
            wounds: <_>::default(),
            fallen: <_>::default(),
            gear: <_>::default(),
            pieces: <_>::default(),
            kits: <_>::default(),
            sums: <_>::default(),
            arrows: vec![],
            spells: vec![],
        };
        let mut seen = BTreeSet::new();
        for _ in 0..r.length()? {
            let field = Field { middle: Wire::get(r)?, scale };
            let group = Group { field, who: Wire::get(r)?, fight: Wire::get(r)? };
            let good = !group.who.is_empty()
                && group.who.is_sorted()
                && group.who.iter().all(|id| seen.insert(*id))
                && group.who.len() == group.fight.fighters.len()
                && new.began.checked_add(group.fight.step.into()) == Some(step);
            if !good {
                return Err(Bad::Value);
            }
            new.groups.push(group);
        }
        (new.wishes, new.hurt, new.fallen) = Wire::get(r)?;
        let within = |n: i64, most: i64| (0..=most).contains(&n);
        let possible = |h: &Hurt| {
            let parts = h.parts.len() == PARTS_OF_BODY.len()
                && h.parts.iter().zip(new.rules.health).all(|(p, most)| within(*p, most.max(1) * 100));
            within(h.life, new.rules.life * 1000) && parts && h.since <= step
        };
        let longest = step.saturating_add(3600 * STEPS_PER_SECOND);
        let good = new.hurt.values().all(possible) && new.fallen.values().all(|until| *until <= longest);
        // what they have comes with another section, which is left out when it is empty
        new.arm_all();
        good.then_some(new).ok_or(Bad::Value)
    }

    /// Does every fight lie where its players are? `at` says where that is.
    pub(crate) fn fits(&self, at: impl Fn(PlayerId) -> Option<Pos>) -> bool {
        self.groups.iter().all(|g| {
            g.who.iter().zip(&g.fight.fighters).all(|(id, f)| {
                let there = at(*id).filter(|p| g.field.holds(*p));
                there.is_some_and(|p| f.bare || within(g.field.stands(f).0, p, 3000 * g.field.scale as u32))
            })
        })
    }

    /// Everybody of whom something is known here.
    pub(crate) fn everybody(&self) -> impl Iterator<Item = PlayerId> + '_ {
        let known = self.wishes.keys().chain(self.hurt.keys()).chain(self.fallen.keys()).chain(self.gear.keys());
        let known = known.chain(self.pieces.keys()).chain(self.kits.of.keys());
        // an arrow may fly on when the guard that sent it is no more
        let arrows = self.arrows.iter().map(|a| &a.by).filter(|id| !is_guard(**id));
        let known = known.chain(arrows).chain(self.spells.iter().map(|s| &s.by));
        self.groups.iter().flat_map(|g| &g.who).chain(known).copied()
    }
}

/// Not further away than this to any side.
fn within(a: Pos, b: Pos, mm: u32) -> bool {
    a.x.abs_diff(b.x) <= mm && a.y.abs_diff(b.y) <= mm && a.z.abs_diff(b.z) <= mm
}

/// Whoever goes down faster than this falls, 1.5 m a second as a `Motion` counts it. A stair is slower.
const FALLS: i32 = 1500 * 65536 / STEPS_PER_SECOND as i32;

impl World {
    /// A fight of its own around this body.
    pub(crate) fn field_at(&self, body: Body) -> Field {
        Field::around(body.pos, body.scale)
    }

    /// Everybody whose body stands here can be in a fight. Who rides can't, for now.
    fn look_around(&mut self, draws: Option<PlayerId>) {
        let riders: BTreeSet<PlayerId> = self.animals.carried().collect();
        let players = self.players.all().filter(|(id, p)| {
            !p.put_away
                && !riders.contains(id)
                && self.expedition.as_ref().is_none_or(|e| e.round.pocket(*id).is_some())
        });
        // A guard that is about to draw isn't among them yet when it steps off its post.
        let ids = players.map(|(id, _)| id).chain(self.guards().map(|(id, ..)| id)).chain(draws);
        let bodies: BTreeMap<PlayerId, Body> = ids.filter_map(|id| Some((id, self.body_of(id)?))).collect();
        self.fights.look_around(self.step, &bodies, draws);
        self.sweep_strays();
    }

    pub(crate) fn draw(&mut self, who: Who) -> Result<(), Refusal> {
        if self.fights.is_armed(who.id) {
            return Err(Refusal::Busy {});
        }
        let wet = self.players.get(who.id).is_some_and(|p| ff_players::swims(p.pos, self.scale(), &*self.map));
        // a drawn weapon starts a fall anew, so it can't be drawn on the way down
        let falls = self.players.motion(who.id).is_some_and(|m| m.up < -FALLS);
        if wet || falls || self.animals.carries(who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        self.take_off_missing(who.id);
        self.draw_for(who.id)?;
        self.players.stop_mining(who.id);
        self.happens(who.id, When::Draw, None, 0);
        Ok(())
    }

    /// Takes the sword of a player or a guard in the hand.
    pub(crate) fn draw_for(&mut self, id: PlayerId) -> Result<(), Refusal> {
        self.look_around(Some(id));
        let body = self.body_of(id).ok_or(Refusal::NoSuchThing {})?;
        if let Some((g, i)) = self.fights.place(id) {
            let g = &mut self.fights.groups[g];
            // others may have pushed them aside in the fight, also into a wall; true is only where they stand. That is
            // near the middle, because everybody has just looked around.
            let _ = g.field.put(&mut g.fight.fighters[i], body.pos, body.turn);
            g.fight.draw(i);
        }
        self.fights.wishes.insert(id, Wish { turn: body.turn, pitch: 50_000, ..Wish::default() });
        Ok(())
    }

    /// A guard puts its sword away, as soon as the fight lets it.
    pub(crate) fn guard_rests(&mut self, id: PlayerId) {
        if let Some((g, i)) = self.fights.place(id) {
            if self.fights.groups[g].fight.sheathe(i) {
                self.fights.wishes.remove(&id);
            }
        }
    }

    /// Whoever leaves wants nothing more, also when they are back.
    pub(crate) fn let_go(&mut self, id: PlayerId) {
        // a drawn bow goes down instead of shooting
        let holds = self.fights.fighter(id).is_some_and(|f| self.fights.rules.holds_ready(f));
        if let Some(wish) = self.fights.wishes.get_mut(&id) {
            let buttons = if holds { ff_combat::BRACE } else { 0 };
            *wish = Wish { turn: wish.turn, pitch: 50_000, buttons, ..Wish::default() };
        }
    }

    /// Puts the weapon away and does `command`. A command that is refused changes nothing, so the weapon stays out then.
    pub(crate) fn hands_free_for(&mut self, who: Who, command: &ff_api::PlayerCommand) -> Result<(), Refusal> {
        let (g, i) = self.fights.place(who.id).ok_or(Refusal::Busy {})?;
        if self.fights.has_fallen(who.id) {
            return Err(Refusal::Busy {});
        }
        let drawn = self.fights.groups[g].fight.fighters[i];
        let wish = self.fights.wishes.get(&who.id).copied();
        self.sheathe(who)?;
        let done = self.player(who.id, command);
        if done.is_err() {
            self.fights.groups[g].fight.fighters[i] = drawn;
            self.fights.wishes.extend(wish.map(|wish| (who.id, wish)));
        }
        done
    }

    pub(crate) fn sheathe(&mut self, who: Who) -> Result<(), Refusal> {
        let (g, i) = self.fights.place(who.id).ok_or(Refusal::NotPossibleHere {})?;
        let fight = &mut self.fights.groups[g].fight;
        if fight.fighters[i].bare {
            return Err(Refusal::NotPossibleHere {});
        }
        if !fight.sheathe(i) {
            return Err(Refusal::Busy {});
        }
        self.fights.wishes.remove(&who.id);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn wish(
        &mut self,
        who: Who,
        (seen, turn): (u64, u16),
        (yaw, pitch): (i32, i32),
        (reach, buttons): (i8, u8),
        (right, forward): (Axis, Axis),
    ) -> Result<(), Refusal> {
        if !self.fights.is_armed(who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        self.fights.wishes.insert(who.id, Wish { seen, yaw, pitch, turn, reach, buttons, right, forward });
        Ok(())
    }

    /// One step of all fights, after everybody has walked.
    pub(crate) fn fight(&mut self) {
        self.get_up();
        self.guards_think();
        let fights = &self.fights;
        if fights.groups.is_empty() && fights.hurt.is_empty() && fights.arrows.is_empty() && fights.spells.is_empty() {
            return;
        }
        if !fights.groups.is_empty() && self.step.is_multiple_of(LOOK_STEPS) {
            self.put_away_swords();
            self.look_around(None);
        }
        let chanting = self.chanting();
        let strays: Vec<(PlayerId, Pos, u16)> = self.stray_guards().collect();
        let mut fights = std::mem::take(&mut self.fights.groups);
        let began = self.fights.began;
        let mut fell = Vec::new();
        let mut blows = Blows::default();
        let mut shots = Vec::new();
        for g in &mut fights {
            self.fight_in(began, g, &mut fell, &mut blows);
            for (id, f) in g.who.iter().zip(&g.fight.fighters) {
                let input = self.fights.wishes.get(id).copied().unwrap_or_default().input(began);
                shots.extend(World::shots(g.field, f, *id, input.yaw.into(), input.pitch.into()));
            }
        }
        self.fights.groups = fights;
        for (by, who, ..) in &blows.wounds {
            self.practise_blow(*by, *who);
            self.spin_thread(*by, *who);
        }
        for (by, who, part, harm) in blows.wounds {
            let weapon = self.fights.gear(by).weapon;
            if self.worn(by, who, part, Some(weapon), harm) {
                self.plate_took(who, part, harm);
            }
            self.gear_hit(by, who, harm);
        }
        for (who, when, by) in blows.held {
            self.gear_held(who);
            self.happens(who, when, Some(by), 0);
        }
        blows.dodged.into_iter().for_each(|who| self.happens(who, When::Dodge, None, 0));
        for (by, who) in blows.deaths {
            self.happens(by, When::Kill, Some(who), 0);
            self.struck_down(by, who);
            self.looted(by, who);
        }
        self.loose(shots);
        // a raider is taken home at once, so no fight may hold on to their body
        for who in fell {
            if self.expedition.is_some() {
                self.died(who);
            } else if is_watch(who) {
                self.watch_fell(who);
            } else {
                self.raider_fell(who);
            }
        }
        blows.landed.into_iter().for_each(|(who, speed)| self.lands(who, speed));
        self.strays_tread(&strays);
        self.put_away_in_water();
        self.fly();
        self.burst_spells();
        self.hear_chants(chanting);
        if self.step.is_multiple_of(STEPS_PER_SECOND) {
            let (after, whole) = (self.number("fight_heal_after_s", 10), self.number("fight_heal_s", 60));
            // Nor does a clockwork guard mend itself: what raiders do to it stays done until they are gone.
            let raiders = self.hours.raids.visitors().map(|(player, ..)| player);
            let mut raiders: BTreeSet<PlayerId> =
                raiders.chain(self.fights.hurt.keys().copied().filter(|id| is_watch(*id))).collect();
            // whoever has nothing left to eat or drink doesn't mend by resting either
            raiders.extend(self.starving());
            let pcts = self.heal_pcts();
            self.bleed();
            self.fights.heal(self.step, after, whole, &raiders, self.expedition.is_some(), &pcts);
        }
    }

    /// No player swims with a weapon in the hand: it goes away as soon as the fight lets it.
    fn put_away_in_water(&mut self) {
        for g in &mut self.fights.groups {
            for (i, id) in g.who.iter().enumerate() {
                let f = &g.fight.fighters[i];
                let swims =
                    !f.bare && !is_guard(*id) && ff_players::swims(g.field.stands(f).0, g.field.scale, &*self.map);
                if swims && g.fight.sheathe(i) {
                    self.fights.wishes.remove(id);
                }
            }
        }
    }

    /// Whoever has left puts the sword away as soon as the fight lets them.
    fn put_away_swords(&mut self) {
        let long = self.step - self.fights.began > LONGEST;
        for g in &mut self.fights.groups {
            for (i, id) in g.who.iter().enumerate() {
                if long || !is_guard(*id) && self.players.get(*id).is_none_or(|p| !p.here) {
                    g.fight.sheathe(i);
                }
            }
        }
        if long {
            self.fights.groups.clear();
        }
    }

    fn fight_in(&mut self, began: u64, g: &mut Group, fell: &mut Vec<PlayerId>, blows: &mut Blows) {
        for (id, f) in g.who.iter().zip(&mut g.fight.fighters).filter(|(_, f)| f.bare) {
            if let Some(body) = self.body_of(*id) {
                g.field.follow(f, body.pos, body.turn);
            }
        }
        for (i, id) in g.who.iter().enumerate() {
            let (k, spare) = (self.knack(*id), self.ready(*id, Ability::LastChance));
            g.fight.set_knack(i, i64::from(k.breath_pct) - 100, i64::from(k.knock_pct) - 100, spare);
        }
        let wishes = &self.fights.wishes;
        let input: Vec<Input> = g
            .who
            .iter()
            .zip(&g.fight.fighters)
            .map(|(id, f)| {
                // somebody who is gone holds the sword and does nothing, see `let_go`
                let input = wishes.get(id).copied().unwrap_or_default().input(began);
                // who swims has no hand free for a weapon, see `put_away_in_water`
                let swims =
                    !f.bare && !is_guard(*id) && ff_players::swims(g.field.stands(f).0, g.field.scale, &*self.map);
                if swims {
                    input.calmed(f.phase)
                } else {
                    input
                }
            })
            .collect();
        let who = &g.who;
        let armed: Vec<bool> = g.fight.fighters.iter().map(|f| !f.bare).collect();
        let reach = |a: usize, b: usize| self.reach_of((who[a], armed[a]), (who[b], armed[b]));
        let solids = (&self.woods.cleared(&self.map), &self.building);
        let water = ff_players::Afloat(&*self.map, g.field.scale);
        let falls: Vec<i64> = g.fight.fighters.iter().map(|f| f.fall).collect();
        let still: Vec<bool> = g.fight.fighters.iter().map(|f| f.dodge <= 0).collect();
        let events = g.field.step(&mut g.fight, &self.fights.rules, &water, &solids, &reach, &input);
        let dodges = g.who.iter().zip(&g.fight.fighters).zip(still).filter(|((_, f), still)| *still && f.dodge > 0);
        blows.dodged.extend(dodges.map(|((id, _), _)| *id));
        for ((id, f), fall) in g.who.iter().zip(&g.fight.fighters).zip(falls).filter(|((_, f), _)| !f.bare) {
            if f.alive && fall > 0 && f.fall == 0 && !ff_players::swims(g.field.stands(f).0, g.field.scale, &*self.map)
            {
                blows.landed.push((*id, u32::try_from(fall / MM).unwrap_or(0)));
            }
        }
        for (id, f) in g.who.iter().zip(&g.fight.fighters) {
            // it was there before the step
            if !f.spare && self.ready(*id, Ability::LastChance) {
                self.spared(*id, f.alive);
            }
        }
        for (id, f) in g.who.iter().zip(&g.fight.fighters).filter(|(_, f)| !f.bare) {
            let (pos, turn) = g.field.stands(f);
            if is_guard(*id) {
                self.carry_guard(*id, pos, turn);
                continue;
            }
            self.players.carry_to(*id, pos);
            if self.players.get(*id).is_some_and(|p| p.here) {
                // only who has left can't look around any more
                let _ = self.players.set_input(*id, ff_players::Input { turn, ..ff_players::Input::default() });
            }
        }
        for e in events {
            let pos = g.field.place(e.place);
            let (by, who) = (g.who[e.by], e.who.map(|i| g.who[i]));
            let damage = u32::try_from(e.damage).unwrap_or(0);
            let event = match (e.what, who) {
                (What::Wound, Some(who)) => {
                    let (struck, part) = (e.who.unwrap_or(0), usize::from(e.part.unwrap_or(1) as u8));
                    let edge = self.fights.edge(self.fights.gear(by).weapon);
                    self.harm(who, &mut g.fight.fighters[struck], part, damage.into(), edge);
                    self.fights.note(who, &g.fight.fighters[struck], self.step);
                    if damage > 0 {
                        blows.wounds.push((by, who, part, damage));
                        let now = self.tick();
                        if is_guard(who) {
                            self.guard_struck(who, by);
                        } else if let Some(e) = &mut self.expedition {
                            e.round.hit(now, who);
                        } else {
                            self.hit_in_raid(who);
                        }
                    }
                    Event::Struck { by, who, part: e.part.unwrap_or(1) as u8, damage, pos }
                }
                (What::Block, Some(who)) => {
                    // Against a harmless guard only a parry in time is practice, not a shield that is held up.
                    if self.takes_life(by, who) {
                        self.practise(who, crate::skills::FIGHTING, "skill_for_block");
                    }
                    blows.held.push((who, When::Block, by));
                    Event::Blocked { by, who, parry: false, pos }
                }
                (What::Parry, Some(who)) => {
                    self.practise(who, crate::skills::FIGHTING, "skill_for_block");
                    if let Some(i) = e.who.filter(|_| self.able(who, Ability::Answer)) {
                        g.fight.breathe_in(i, self.number_of(who, "skill_answer_breath", 0) as i64);
                    }
                    blows.held.push((who, When::Parry, by));
                    Event::Blocked { by, who, parry: true, pos }
                }
                (What::Clash | What::Wall, _) => Event::Clashed { by, pos },
                (What::Death, Some(who)) => {
                    if self.expedition.is_none() {
                        self.fall(who);
                    }
                    fell.push(who);
                    blows.deaths.push((by, who));
                    Event::Fell { who, by }
                }
                (What::Breath, _) => {
                    self.fights.note(by, &g.fight.fighters[e.by], self.step);
                    Event::NewBreath { who: by, life: damage }
                }
                _ => continue,
            };
            self.events.push((Audience::Place { pos }, event));
        }
    }

    /// The one rule for whatever somebody does to somebody else: blades, arrows, spells, flasks and what gear does all ask
    /// here before they wound, push, stagger or break off anything.
    pub(crate) fn reach(&self, by: PlayerId, who: PlayerId) -> Reach {
        self.reach_of((by, self.fights.is_armed(by)), (who, self.fights.is_armed(who)))
    }

    /// The same where it is known already who has a weapon in the hand.
    fn reach_of(&self, (by, draws): (PlayerId, bool), (who, answers): (PlayerId, bool)) -> Reach {
        if self.takes_life(by, who) {
            return Reach::Wounds;
        }
        // Where nothing is at stake only those touch each other who all have a weapon in the hand. Whoever builds, gathers
        // or walks by has no part in it. The guard to practise with stands there to be struck.
        let practice = self.round().is_none() && !is_watch(by) && !is_watch(who);
        let ready = |id: PlayerId, armed: bool| armed || is_guard(id) && !is_stray(id);
        let both = ready(by, draws) && ready(who, answers) && !(is_guard(by) && is_guard(who));
        if by != who && practice && both {
            Reach::Pushes
        } else {
            Reach::Nothing
        }
    }

    /// Does a blade of `by` take life from `who`? Outside of raids and expeditions no player takes any
    /// from another at home, except where the content says so. The strays of the night do.
    pub(crate) fn takes_life(&self, by: PlayerId, who: PlayerId) -> bool {
        if let Some(r) = self.round() {
            // whoever is out of the round harms nobody in it, also with an arrow still in the air
            let inside = is_guard(by) || r.pocket(by).is_some();
            return by != who && inside && !r.same_group(by, who) && !(is_guard(by) && is_guard(who));
        }
        if is_watch(by) || is_watch(who) {
            let raid = self.watch_against(by, who) || self.watch_against(who, by);
            return raid || self.watch_meets_stray(by, who) || self.watch_meets_stray(who, by);
        }
        if is_stray(by) || is_stray(who) {
            return !(is_guard(by) && is_guard(who));
        }
        let sparring = is_guard(by) || is_guard(who);
        by != who && !sparring && (self.number("fight_wounds_at_home", 0) > 0 || self.may_hurt(by, who))
    }

    /// The spikes of a trap go into a leg. They never take the last of anybody's life.
    pub(crate) fn spiked(&mut self, who: PlayerId, trap_pct: u32) {
        let Some(body) = self.body_of(who) else { return };
        let place = self.fights.place(who);
        let mut struck = match place {
            Some((g, i)) => self.fights.groups[g].fight.fighters[i],
            None => self.fights.newcomer(who, body, &self.field_at(body)),
        };
        let pct = self.number("spike_wound_pct", 20) as i64 * i64::from(trap_pct) / 100;
        // a blow takes ten times its damage from a life of a thousand times the number
        let damage = (self.fights.rules.life * pct).min((struck.life - 1) / 10).max(0);
        struck.health[LEG] = (struck.health[LEG] - damage).max(0);
        struck.life -= damage * 10;
        self.harm(who, &mut struck, LEG, damage, Edge::Sharp);
        if let Some((g, i)) = place {
            self.fights.groups[g].fight.fighters[i] = struck;
        }
        self.fights.note(who, &struck, self.step);
        self.hit_in_raid(who);
        self.stung(who, u32::try_from(damage).unwrap_or(0));
    }

    /// Somebody came down on something hard. From high up that takes life, and also the last of it.
    pub(crate) fn lands(&mut self, who: PlayerId, speed: u32) {
        self.happens(who, When::Land, None, speed);
        let hard = u64::from(speed).saturating_sub(self.number_of(who, "fall_safe_mm_per_s", 11_000));
        let pct = (hard * self.number_of(who, "fall_wound_pct", 6)).div_ceil(1000).min(100) as i64;
        self.wounded_by_land(who, pct);
    }

    /// A hard landing, a falling tree or rocks take so many percent of a whole life, and also the last of it.
    pub(crate) fn wounded_by_land(&mut self, who: PlayerId, pct: i64) {
        if pct == 0 || self.fights.fallen.contains_key(&who) {
            return;
        }
        let Some((place, mut struck)) = self.meet(who) else { return };
        let Some(at) = self.players.get(who).map(|p| p.pos) else { return };
        // a blow takes ten times its damage from a life of a thousand times the number
        let damage = self.fights.rules.life * pct;
        let died = wound(&self.fights.rules, &mut struck, FALLEN_ON, damage, maths::v(0, 0, 0));
        self.blow_done((PlayerId(0), who, at), (place, struck), (FALLEN_ON, damage, died), None);
    }

    /// Tells those near that a trap has hurt or caught somebody: a blow by nobody.
    pub(crate) fn stung(&mut self, who: PlayerId, damage: u32) {
        let Some(pos) = self.body_of(who).map(|b| b.pos) else { return };
        let event = Event::Struck { by: PlayerId(0), who, part: LEG as u8, damage, pos };
        self.events.push((Audience::Place { pos }, event));
    }

    /// Somebody has no life left. Everything that follows from it begins here.
    pub(crate) fn fall(&mut self, who: PlayerId) {
        let lies = self.number("fight_lie_s", 8) * STEPS_PER_SECOND;
        let mut until = self.back_after_raid(who).max(self.step + lies);
        if self.able(who, Ability::UpAgain) {
            until = self.step + (until - self.step) * self.number_of(who, "skill_lie_pct", 100).min(100) / 100;
        }
        self.fights.fallen.insert(who, until);
        self.players.stop_mining(who);
        let turn = self.players.get(who).map_or(0, |p| p.input.turn);
        // who has left stands still already
        let _ = self.players.set_input(who, ff_players::Input { turn, ..ff_players::Input::default() });
    }

    /// Whoever has lain there long enough stands where they wake, whole, see `waking.rs`.
    fn get_up(&mut self) {
        let ready = |(id, until): (&PlayerId, &u64)| (*until <= self.step).then_some(*id);
        let ready: Vec<PlayerId> = self.fights.fallen.iter().filter_map(ready).collect();
        for id in ready {
            self.fights.fallen.remove(&id);
            self.fights.hurt.remove(&id);
            self.fights.wounds.remove(&id);
            self.fights.wishes.remove(&id);
            self.fights.take_out(id);
            if is_stray(id) {
                self.fights.forget(id);
            }
            let Some(team) = self.players.get(id).map(|p| p.team) else { continue };
            self.wake_up(id, team);
            let pos = self.players.get(id).map_or_else(Pos::default, |p| p.pos);
            self.events.push((Audience::Place { pos }, Event::GotUp { who: id }));
        }
    }
}

impl Fights {
    /// How this player would be after that treatment. None: it would not help.
    pub(crate) fn treated(&self, id: PlayerId, t: &Treatment, part: usize, step: u64) -> Option<(Hurt, Wounds)> {
        let hurt = self.hurt.get(&id)?;
        let better = |now: i64, whole: i64, pct: u32| {
            let most = whole * i64::from(t.most_pct) / 100;
            now.max((now + whole * i64::from(pct) / 100).min(most))
        };
        let mut new = hurt.clone();
        new.life = better(hurt.life, self.rules.life * 1000, t.life_pct);
        let old = self.wounds.get(&id).cloned().unwrap_or_default();
        let mut wounds = self.dressed(id, t, part, step);
        // nothing helps a broken limb before the bone is set
        let good = |i: usize| (t.all_parts || i == part) && wounds.bones[i] != BROKEN;
        for (i, p) in new.parts.iter_mut().enumerate().filter(|(i, _)| good(*i)) {
            *p = better(*p, self.rules.health[i] * 100, t.part_pct);
        }
        // what takes the pain away is no use to legs that carry their owner well
        let bad_leg = |i: usize| new.parts[i] < self.rules.health[i] * 100 || wounds.bones[i] > 0;
        let numbs = t.numbs_s > 0 && old.numb <= step && LEGS.into_iter().any(bad_leg);
        let helps = new != *hurt || numbs || (&old.bleeds, &old.bones) != (&wounds.bleeds, &wounds.bones);
        wounds.mend(|i| new.parts[i] == self.rules.health[i] * 100);
        helps.then_some((new, wounds))
    }

    /// What a treatment has done.
    pub(crate) fn set_treated(&mut self, id: PlayerId, (hurt, wounds): (Hurt, Wounds), step: u64) {
        self.set_wounds(id, wounds, step);
        self.set_hurt(id, hurt);
    }

    /// How much better that treatment would make this player, in thousandths of a whole life and of whole parts of the
    /// body; a wound that stops bleeding (each step of it) or a bone that is set counts as a whole one. None: it would
    /// not help.
    pub(crate) fn gain(&self, id: PlayerId, t: &Treatment, part: usize, step: u64) -> Option<i64> {
        let (now, (new, wounds)) = (self.hurt.get(&id)?, self.treated(id, t, part, step)?);
        let parts = new.parts.iter().zip(&now.parts).zip(&self.rules.health);
        let parts: i64 = parts.map(|((new, now), whole)| (new - now) * 10 / (*whole).max(1)).sum();
        let old = self.wounds.get(&id).cloned().unwrap_or_default();
        let stopped: i64 = old.bleeds.iter().zip(&wounds.bleeds).map(|(a, b)| i64::from(a.saturating_sub(*b))).sum();
        let set = old.bones.iter().zip(&wounds.bones).filter(|(a, b)| **a == BROKEN && **b != BROKEN).count() as i64;
        Some((new.life - now.life) / self.rules.life.max(1) + parts + (stopped + set) * 1000)
    }

    /// Heals somebody, in a fight that goes on around them too.
    pub(crate) fn set_hurt(&mut self, id: PlayerId, new: Hurt) {
        if let Some((g, i)) = self.place(id) {
            let f = &mut self.groups[g].fight.fighters[i];
            f.life = new.life;
            f.health.copy_from_slice(&new.parts);
        }
        let part = |(i, p): (usize, &i64)| *p == self.rules.health[i] * 100;
        let open = self.wounds.get(&id).is_some_and(Wounds::open);
        if !open && new.life == self.rules.life * 1000 && new.parts.iter().enumerate().all(part) {
            self.wounds.remove(&id);
            self.hurt.remove(&id);
        } else {
            self.hurt.insert(id, new);
        }
    }

    /// Hunger and thirst: a little life goes, but never below `floor` percent of the whole.
    pub(crate) fn sink(&mut self, id: PlayerId, floor: u64, seconds: u64) {
        if self.fallen.contains_key(&id) {
            return;
        }
        let full = self.rules.life * 1000;
        let floor = full * floor as i64 / 100;
        let parts = || self.rules.health.iter().map(|h| h * 100).collect();
        // hunger is no blow: `since` stays as it was, or 0 for somebody who was never struck
        let now = self.place(id).map(|(g, i)| {
            let f = &self.groups[g].fight.fighters[i];
            Hurt { life: f.life, parts: f.health.to_vec(), since: 0 }
        });
        let now = self.hurt.get(&id).cloned().or(now);
        let now = now.unwrap_or_else(|| Hurt { life: full, parts: parts(), since: 0 });
        if now.life > floor {
            let life = (now.life - (full - floor) / seconds as i64 - 1).max(floor);
            self.set_hurt(id, Hurt { life, ..now });
        }
    }

    /// Somebody who has just drawn a sword has only so much of their life.
    pub(crate) fn wear_down(&mut self, id: PlayerId, pct: u64, step: u64) {
        let Some(f) = self.fighter(id) else { return };
        let life = (f.life * pct.clamp(1, 100) as i64 / 100).max(1);
        let worn = Hurt { life, parts: f.health.to_vec(), since: step };
        self.set_hurt(id, worn);
    }

    /// Remembers how somebody is after a blow.
    pub(crate) fn note(&mut self, id: PlayerId, f: &Fighter, step: u64) {
        let since = self.hurt.get(&id).map_or(step, |h| h.since);
        self.hurt.insert(id, Hurt { life: f.life, parts: f.health.to_vec(), since: since.max(step) });
    }
}
