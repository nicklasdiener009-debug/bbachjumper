//! Plates that fall off, wear, and what pieces get used to. Package B of docs/plan/GEAR.md.

use super::World;
use crate::commands::Who;
use crate::gear::in_use;
use crate::Piece;
use ff_api::{Audience, GearSign, KeepAct, KeepSign, PlayerId, Refusal};
use ff_combat::{armour_item, fine_item, make_of, mend_cost, plies_of, Fighter, PIECE};
use ff_content::{Ability, Habit, ItemId, Past, Stat, Stats, When};

/// Places of gear, see [`ff_content::PLACES`].
const BODY: usize = 2;
const LIMBS: usize = 3;
const HANDS: usize = 4;
const TOOL: usize = 8;

/// Whoever takes a piece gets half of what it has learned, since hands differ.
pub(crate) fn halve(past: &mut Past) {
    for h in &mut past.habits {
        h.1 /= 2;
        if h.1 == 0 {
            h.0 = 0;
        }
    }
    past.habits.sort_by_key(|h| (std::cmp::Reverse(h.1), h.0));
}

/// What a weapon gets used to by striking.
fn habit_of(name: &str) -> Habit {
    match name {
        "fine_mace" | "fine_shield" => Habit::Crushing,
        "fine_dagger" => Habit::Stabbing,
        "fine_bow" => Habit::Shooting,
        _ if name.ends_with("_staff") => Habit::Casting,
        _ => Habit::Cutting,
    }
}

impl World {
    pub(super) fn keep_act(&mut self, who: Who, act: &KeepAct) -> Result<(), Refusal> {
        match act {
            KeepAct::Plate { piece, plate } => self.put_plate(who, *piece, *plate),
            KeepAct::Mend { piece } => {
                self.may_change_gear(who.id)?;
                let n = self.fights.tagged(who.id, *piece).ok_or(Refusal::NoSuchThing {})?;
                self.mend_piece(who, n)
            }
        }
    }

    /// Puts a new plate from the bag where one is missing, at home or on an expedition. It costs its share of what
    /// mending a worn out piece would take.
    fn put_plate(&mut self, who: Who, tag: u16, plate: u8) -> Result<(), Refusal> {
        self.may_change_gear(who.id)?;
        let n = self.fights.tagged(who.id, tag).ok_or(Refusal::NoSuchThing {})?;
        let piece = self.pieces(who.id)[n];
        let plates = self.plates_of(piece.item);
        if plate >= plates || piece.works.lost >> plate & 1 == 0 {
            return Err(Refusal::Invalid {});
        }
        let whole = mend_cost(&self.content, piece.item, piece.parts, 0).ok_or(Refusal::NotPossibleHere {})?;
        let cost: Vec<(ItemId, u32)> = whole.into_iter().map(|(i, n)| (i, n.div_ceil(plates.into()))).collect();
        let mut bag = self.players.get(who.id).ok_or(Refusal::NotInGame {})?.bag.clone();
        bag.take(&cost)?;
        self.count(|b| &mut b.used, &cost);
        self.set_bag(who, bag);
        if let Some(pieces) = self.fights.pieces.get_mut(&who.id) {
            pieces[n].works.lost &= !(1 << plate);
        }
        self.retune(who.id);
        self.practise(who.id, crate::skills::TINKERING, "skill_for_plate");
        Ok(())
    }

    fn plates_of(&self, item: ItemId) -> u8 {
        self.content.gear.pattern(item).map_or(0, |p| p.plates)
    }

    /// Tears one plate off a piece, if it has any left. `seed` says which.
    fn tear(&mut self, id: PlayerId, n: usize, part: u8, seed: u32) -> bool {
        let piece = self.pieces(id)[n];
        let plates = u32::from(self.plates_of(piece.item));
        let gone = |p: u32| piece.works.lost >> p & 1 == 1;
        let Some(plate) = (0..plates).map(|p| (p + seed) % plates).find(|p| !gone(*p)) else { return false };
        if let Some(pieces) = self.fights.pieces.get_mut(&id) {
            pieces[n].works.lost |= 1 << plate;
        }
        let sign = KeepSign::PlateLost { part, plate: plate as u8 };
        self.gear_sign(None, id, GearSign::Keep { sign });
        self.retune(id);
        self.happens(id, When::PlateLost, None, 0);
        true
    }

    /// What a blow does to the armour where it lands, before that is a blow older: it learns to bear, and a heavy or an
    /// unlucky one tears a plate off. True when that plate takes the whole blow with it.
    pub(crate) fn armour_struck(&mut self, who: PlayerId, part: usize, harm: u32) -> bool {
        let gear = self.fights.gear(who);
        let Some(&p) = PIECE.get(part) else { return false };
        let item = armour_item(p, make_of(gear.armour[p])).and_then(|name| self.content.find_item(name));
        let Some(item) = item else { return false };
        let on = self.fights.kits.on(who, p + 1);
        let Some(n) = in_use(self.pieces(who), on, item, plies_of(gear.armour[p])) else { return false };
        let piece = self.pieces(who)[n];
        self.gear_used(who, n, Habit::Bearing, 1);
        let heavy = u64::from(harm) >= self.fights.rules.life as u64 * self.number("gear_plate_tears_pct", 14);
        let every = self.number("gear_plate_tears_every", 12).max(2);
        let tears = heavy || u64::from(piece.left).is_multiple_of(every);
        tears && self.tear(who, n, p as u8, u32::from(piece.left) + part as u32) && self.able(who, Ability::CatchPlate)
    }

    /// The fine weapon of `by` has struck, before it is a blow older.
    pub(crate) fn weapon_struck(&mut self, by: PlayerId, weapon: u8) {
        let gear = self.fights.gear(by);
        let Some(name) = fine_item(weapon).filter(|_| gear.fine && weapon == gear.weapon) else { return };
        let Some(item) = self.content.find_item(name) else { return };
        let on = self.fights.kits.on(by, 0);
        if let Some(n) = in_use(self.pieces(by), on, item, gear.parts.packed()) {
            self.gear_used(by, n, habit_of(name), 1);
        }
    }

    /// Gives back what a blow took, for the plate that took it instead.
    pub(crate) fn give_back(&self, f: &mut Fighter, part: usize, harm: u32) {
        if !f.alive {
            return;
        }
        let rules = &self.fights.rules;
        f.life = (f.life + i64::from(harm) * 10).min(rules.life * 1000);
        f.health[part] = (f.health[part] + i64::from(harm)).min(rules.health[part] * 100);
    }

    /// The same, for somebody who is in a fight.
    pub(crate) fn plate_took(&mut self, who: PlayerId, part: usize, harm: u32) {
        let Some((g, i)) = self.fights.place(who) else { return };
        let mut f = self.fights.groups[g].fight.fighters[i];
        self.give_back(&mut f, part, harm);
        self.fights.groups[g].fight.fighters[i] = f;
        self.fights.note(who, &f, self.step);
    }

    /// A parry or a held guard. A shield loses a plate now and then.
    pub(crate) fn gear_held(&mut self, id: PlayerId) {
        let Some((_, n)) = self.worn_places(id).into_iter().find(|(place, _)| *place == 0) else { return };
        self.gear_used(id, n, Habit::Parrying, 1);
        let Some(piece) = self.pieces(id).get(n).copied() else { return };
        let used = piece.works.past.habits.iter().find(|h| h.1 > 0 && h.0 == Habit::Parrying as u8).map_or(0, |h| h.1);
        let every = self.number("gear_plate_tears_every", 12).max(2);
        if used > 0 && u64::from(used).is_multiple_of(every) {
            self.tear(id, n, 3, used.into());
        }
    }

    /// A trip to another world: everything worn has been far.
    pub(crate) fn gear_travelled(&mut self, id: PlayerId) {
        for (_, n) in self.worn_places(id) {
            self.gear_used(id, n, Habit::Travelling, 1);
        }
    }

    /// Climbing, hauling and drilling are learned by the piece that feels it: the first of these places that has one.
    pub(super) fn gear_worked(&mut self, id: PlayerId, habit: Habit) {
        let places: [usize; 3] = match habit {
            Habit::Climbing => [HANDS, LIMBS, BODY],
            Habit::Hauling => [BODY, LIMBS, HANDS],
            _ => [HANDS, BODY, LIMBS],
        };
        let worn = self.worn_places(id);
        if let Some(&(_, n)) = places.iter().find_map(|p| worn.iter().find(|w| w.0 == *p)) {
            self.gear_used(id, n, habit, 1);
        }
    }

    /// The tool that is on, and whether it is the one for gathering this.
    fn tool_for(&self, id: PlayerId, item: ItemId) -> Option<(usize, Habit, bool)> {
        let (_, n) = self.worn_places(id).into_iter().find(|(place, _)| *place == TOOL)?;
        let kind = &self.content.gear.pattern(self.pieces(id)[n].item)?.id;
        let crop = self.is_crop(item);
        let log = self.content.item(item).is_some_and(|i| i.id.ends_with("_log"));
        let (habit, fits) = match kind.as_str() {
            "hatchet" => (Habit::Felling, log),
            "pick" => (Habit::Mining, !log && !crop),
            "sickle" => (Habit::Reaping, crop),
            _ => return None,
        };
        Some((n, habit, fits))
    }

    /// What their gear makes of the pace of gathering, in percent. A wrong tool that is on takes away what gear says
    /// about gathering. How fast an axe or a pickaxe is comes with its item (`tools.rs`); a sickle is no such tool.
    pub(crate) fn tool_pace(&self, id: PlayerId, pace: u32) -> u32 {
        let Some(item) = self.players.gathering(id) else { return pace };
        let gear = self.fights.sum(id).map_or(0, |s| i64::from(s.stats[Stat::Gather as usize]));
        let more = match self.tool_for(id, item) {
            Some((_, Habit::Reaping, true)) => gear + self.number("gear_tool_gather_pct", 25) as i64,
            Some((_, _, true)) => gear,
            Some(_) => 0,
            None => gear,
        };
        (i64::from(pace) * (100 + more).max(10) / 100) as u32
    }

    /// A piece was gathered by hand.
    pub(crate) fn gear_gathered(&mut self, id: PlayerId, item: ItemId) {
        let Some((n, habit, true)) = self.tool_for(id, item) else { return };
        self.gear_used(id, n, habit, 1);
        let piece = self.pieces(id)[n];
        let used = piece.works.past.habits.iter().find(|h| h.1 > 0 && h.0 == habit as u8).map_or(0, |h| h.1);
        if u64::from(used).is_multiple_of(self.number("gear_tool_gathers_per_wear", 5).max(1)) {
            let name = self.content.item(piece.item).map(|i| i.id.clone());
            self.wear(id, name.as_deref(), piece.parts);
        }
    }

    /// The level of each habit of a piece.
    fn levels(&self, piece: &Piece) -> Vec<(u8, usize)> {
        let level = |(habit, uses): &(u8, u16)| {
            let levels = Habit::from_number(*habit).and_then(|h| self.content.gear.habits.get(&h))?;
            let reached = levels.iter().filter(|l| l.at <= *uses).count();
            (reached > 0).then_some((*habit, reached))
        };
        let mut all: Vec<_> = piece.works.past.habits.iter().filter(|h| h.1 > 0).filter_map(level).collect();
        all.sort_unstable();
        all
    }

    /// The piece at `n` of this player was used, `times` over. Packages C and D call this for their habits.
    pub(crate) fn gear_used(&mut self, id: PlayerId, n: usize, habit: Habit, times: u16) {
        let Some(piece) = self.pieces(id).get(n).copied() else { return };
        // what is quick or slow to learn gets a use more or less now and then
        let pct = (100 + self.own_number(&piece, Stat::Learn)).max(0) as u64 * u64::from(times);
        let times = pct / 100 + u64::from(self.step % 100 < pct % 100);
        let before = self.levels(&piece);
        let Some(pieces) = self.fights.pieces.get_mut(&id) else { return };
        pieces[n].works.past.used(habit, times.min(u64::from(u16::MAX)) as u16);
        let now = pieces[n];
        let after = self.levels(&now);
        if after == before {
            return;
        }
        for (habit, level) in after.iter().filter(|a| !before.iter().any(|b| b.0 == a.0 && b.1 >= a.1)) {
            let sign = KeepSign::Grown { piece: now.works.tag, habit: *habit, level: *level as u8 };
            self.gear_sign(Some(Audience::Player { player: id }), id, GearSign::Keep { sign });
        }
        self.retune(id);
    }

    /// What missing plates change: the piece lets more through and is lighter; a shield costs more to hold up.
    pub(super) fn bare(&self, piece: &Piece, place: usize, own: &mut Stats, whole: &mut Stats) {
        let plates = i64::from(self.plates_of(piece.item));
        let gone = i64::from(piece.works.lost.count_ones());
        if plates == 0 || gone == 0 {
            return;
        }
        let more = (self.number("gear_bare_more_pct", 25) as i64 * gone / plates) as i32;
        if place == 0 {
            whole[Stat::Cover as usize] += more;
            return;
        }
        for stat in [Stat::Cut, Stat::Blunt, Stat::Stab] {
            own[stat as usize] += more;
        }
        own[Stat::Weight as usize] -= (self.number("gear_bare_weight", 3) as i64 * gone / plates) as i32;
    }
}
