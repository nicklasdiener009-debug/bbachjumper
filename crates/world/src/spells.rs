//! Spells: whoever lets go of a ready staff lays a mark where they look, and a moment later it bursts there.

use crate::arrows::{along, enters};
use crate::World;
use ff_api::{Audience, Box3, Event, Ground, PlayerId, Solids};
use ff_base::{wire_struct, Pos};
use ff_combat::{burst, is_stave, maths, spell_damage, Field, Fighter, Reach, DEEP, GALE, LOOSED, LOOSED_LONG, WIND};

wire_struct! {
    /// A spell on its way. `spell` counts the staves from the first, and after the last one their deep spells.
    #[derive(Copy)]
    pub struct Cast {
        pub by: PlayerId,
        pub spell: u8,
        pub at: Pos,
        pub born: u64,
    }
}

/// More than this are never on their way at once; a caster has one at most as long as none warns longer than it takes
/// to begin the next.
pub(crate) const MOST_SPELLS: usize = 64;
/// What spells use up, by its name in the content.
/// The spells, as `Cast` counts them.
const GALES: u8 = 0;
const FROST: u8 = 1;
const EMBER: u8 = 2;
const SALT: &str = "casting_salt";
/// The eyes of a caster, as the shoulder of an archer.
const UP_MM: i32 = 1500;
/// The mark keeps this far off what the eye met, so that it never lies inside a wall.
const BACK_MM: i64 = 150;
/// A burst reaches this far below and above its mark.
const BELOW_MM: i32 = 2000;
const ABOVE_MM: i32 = 1500;

impl World {
    /// Who is calling a spell, and where.
    pub(crate) fn chanting(&self) -> Vec<(PlayerId, Pos)> {
        let mut all = vec![];
        for g in &self.fights.groups {
            for (id, f) in g.who.iter().zip(&g.fight.fighters) {
                if calls(f) {
                    all.push((*id, g.field.stands(f).0));
                }
            }
        }
        all
    }

    /// Tells who began to call a spell in this step, and whose call was broken off.
    pub(crate) fn hear_chants(&mut self, before: Vec<(PlayerId, Pos)>) {
        let now = self.chanting();
        for &(by, pos) in &now {
            if self.fights.fighter(by).is_some_and(|f| f.t == 0) {
                self.events.push((Audience::Place { pos }, Event::Chanting { by, pos }));
            }
        }
        for (by, pos) in before {
            let sent = self.fights.fighter(by).is_some_and(|f| calls(f) || f.spent >= LOOSED);
            if !sent {
                self.events.push((Audience::Place { pos }, Event::SpellBroken { by, pos }));
            }
        }
    }

    /// Whoever let go of a ready staff lays the mark where they look.
    pub(crate) fn cast(&mut self, by: PlayerId, field: Field, f: Fighter, yaw: i64, pitch: i64) {
        let mut spell = f.gear.weapon - GALE;
        let Some(mut numbers) = self.fights.rules.cast(spell) else { return };
        let stands = field.stands(&f).0;
        // content from before there was casting salt asks for none
        let salt = self.content.find_item(SALT).filter(|_| numbers.salt > 0);
        // held for long it is a deep one, if there is salt for that
        let bag = self.players.get(by).map(|p| &p.bag);
        let deep = self.fights.rules.cast(spell + DEEP).filter(|_| f.spent == LOOSED_LONG);
        if let Some(deep) = deep.filter(|d| salt.is_none_or(|item| bag.is_some_and(|b| b.count(item) >= d.salt as u32)))
        {
            (spell, numbers) = (spell + DEEP, deep);
        }
        if let Some(item) = salt {
            let cost = vec![(item, numbers.salt as u32)];
            if self.players.bag_mut(by).is_none_or(|bag| bag.take(&cost).is_err()) {
                self.events.push((Audience::Place { pos: stands }, Event::SpellBroken { by, pos: stands }));
                return;
            }
            self.count(|b| &mut b.used, &cost);
        }
        let limits = &self.fights.rules.limits;
        let yaw = yaw.clamp(-limits.yaw * 1000, limits.yaw * 1000);
        let pitch = pitch.clamp(limits.pitch_low * 1000, limits.pitch_high * 1000);
        let range = self.arm(by, self.fights.rules.casting.range_mm);
        let d = maths::dir(f.body + yaw, pitch);
        let way = |n: i64| ((n * range) >> 20) as i32;
        let eye = stands.plus(Pos::new(0, self.arm(by, UP_MM), 0));
        // the world counts to the right, a fight to the left
        let at = self.looked_at(by, eye, eye.plus(Pos::new(-way(d.x), way(d.y), way(d.z))));
        if self.fights.spells.len() >= MOST_SPELLS {
            self.fights.spells.remove(0);
        }
        self.fights.spells.push(Cast { by, spell, at, born: self.step });
        let event = Event::SpellAimed { by, pos: at, spell, steps: numbers.warn_steps as u16 };
        self.events.push((Audience::Place { pos: at }, event));
    }

    /// The ground, floor or wall at which a look from `eye` to `far` ends; below it when it met nothing to stand on.
    fn looked_at(&self, by: PlayerId, eye: Pos, far: Pos) -> Pos {
        let (mut met, _) = self.first_met(by, eye, far);
        let long =
            maths::hyp(i64::from(far.x - eye.x), i64::from(far.z - eye.z)).max(i64::from(far.y - eye.y).abs()).max(1);
        // the land, looked at every quarter metre
        let quarter = self.far(250);
        for n in 1..=long / quarter {
            let part = n * quarter * (1 << 20) / long;
            let p = along(eye, far, part);
            if p.y <= self.map.floor(p) {
                met = Some(met.map_or(part, |m| m.min(part)));
                break;
            }
        }
        let end = met.map_or(1 << 20, |m| (m - self.far(BACK_MM) * (1 << 20) / long).max(0));
        let at = along(eye, far, end);
        // from there straight down to what is under it
        let ground = self.map.floor(at);
        let low = Pos::new(at.x, ground.min(at.y), at.z);
        let (floor, _) = self.first_met(by, at, low);
        floor.map_or(low, |part| along(at, low, part))
    }

    /// One step of the spells that are on their way, after everybody has walked and fought.
    pub(crate) fn burst_spells(&mut self) {
        let (due, waiting): (Vec<Cast>, Vec<Cast>) = std::mem::take(&mut self.fights.spells)
            .into_iter()
            .partition(|c| self.fights.rules.cast(c.spell).is_none_or(|s| self.step >= c.born + s.warn_steps as u64));
        self.fights.spells = waiting;
        // the oldest first
        let mut due = std::collections::VecDeque::from(due);
        while let Some(cast) = due.pop_front() {
            // a spell before this one may have sent them home
            if self.body_of(cast.by).is_none() {
                continue;
            }
            self.bursts(cast);
            due.extend(self.stirs(cast));
        }
        let gone: Vec<bool> = self.fights.spells.iter().map(|c| self.body_of(c.by).is_none()).collect();
        let mut gone = gone.into_iter();
        self.fights.spells.retain(|_| !gone.next().unwrap_or(false));
    }

    /// What a burst does to the embers that lie within it, whoever laid them: a gale fans them, so that they burst at
    /// once and as wide as deep ones, and frost puts them out. Gives those that burst now.
    fn stirs(&mut self, cast: Cast) -> Vec<Cast> {
        let kind = cast.spell % DEEP;
        let Some(numbers) = self.fights.rules.cast(cast.spell).filter(|_| kind == GALES || kind == FROST) else {
            return vec![];
        };
        if self.fights.rules.casting.stirs == 0 {
            return vec![];
        }
        let up = Pos::new(0, self.far(1000), 0);
        let within = |c: &Cast| {
            let far = maths::hyp(i64::from(c.at.x) - i64::from(cast.at.x), i64::from(c.at.z) - i64::from(cast.at.z));
            let level = c.at.y.abs_diff(cast.at.y) <= self.far(BELOW_MM) as u32;
            c.spell % DEEP == EMBER
                && far <= self.arm(cast.by, numbers.radius_mm)
                && level
                && !self.walled(cast.at.plus(up), c.at.plus(up))
        };
        let (met, left): (Vec<Cast>, Vec<Cast>) = self.fights.spells.iter().copied().partition(within);
        self.fights.spells = left;
        if kind == GALES {
            return met.into_iter().map(|c| Cast { spell: EMBER + DEEP, ..c }).collect();
        }
        for c in met {
            self.events.push((Audience::Place { pos: c.at }, Event::SpellBroken { by: c.by, pos: c.at }));
        }
        vec![]
    }

    fn bursts(&mut self, cast: Cast) {
        let numbers = self.fights.rules.cast(cast.spell);
        let Some(numbers) = numbers else { return };
        let radius = self.arm(cast.by, numbers.radius_mm);
        let at = cast.at;
        let mut met = vec![];
        for (id, pos) in self.targets(cast.by).into_iter().filter(|(id, _)| self.reach(cast.by, *id) != Reach::Nothing)
        {
            let near = maths::hyp(i64::from(pos.x) - i64::from(at.x), i64::from(pos.z) - i64::from(at.z));
            let level =
                pos.y >= at.y.saturating_sub(self.far(BELOW_MM)) && pos.y <= at.y.saturating_add(self.far(ABOVE_MM));
            // no wall or floor between the middle of the burst and the chest
            let from = at.plus(Pos::new(0, self.far(1000), 0));
            if near <= radius && level && !self.walled(from, pos.plus(Pos::new(0, self.arm(id, 1200), 0))) {
                met.push((id, pos));
            }
        }
        let count = met.len().min(255) as u8;
        for (who, pos) in met {
            let Some((place, mut struck)) = self.meet(who) else { continue };
            let mut caster = Fighter::new(&self.fights.rules, 0);
            caster.gear.weapon = GALE + cast.spell % DEEP;
            let damage = if self.takes_life(cast.by, who) {
                let rules = &self.fights.rules;
                // no spell takes half of a whole life
                spell_damage(rules, &caster, &struck, 1).min(rules.life * 45)
            } else {
                0
            };
            // the world counts to the right, a fight to the left
            let away = maths::v(i64::from(at.x) - i64::from(pos.x), 0, i64::from(pos.z) - i64::from(at.z));
            let died = burst(&self.fights.rules, &mut struck, &numbers, damage, away);
            let chest = pos.plus(Pos::new(0, self.arm(who, 1200), 0));
            self.blow_done((cast.by, who, chest), (place, struck), (1, damage, died), None);
        }
        if cast.spell % DEEP == EMBER {
            self.sets_alight(at, cast.by);
        }
        let event = Event::SpellBurst { by: cast.by, pos: at, spell: cast.spell, met: count };
        self.events.push((Audience::Place { pos: at }, event));
    }

    pub(crate) fn walled(&self, from: Pos, to: Pos) -> bool {
        let low = Pos::new(from.x.min(to.x), from.y.min(to.y), from.z.min(to.z));
        let high = Pos::new(from.x.max(to.x), from.y.max(to.y), from.z.max(to.z));
        let mut walled = false;
        (&(&self.woods.cleared(&self.map), &self.skins.from(from)), &self.building).solids(
            &Box3 { low, high },
            &mut |solid| {
                walled |= enters(from, to, solid.low, solid.high).is_some();
            },
        );
        walled
    }
}

fn calls(f: &Fighter) -> bool {
    !f.bare && is_stave(f.gear.weapon) && f.phase == WIND
}
