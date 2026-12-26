//! What gear does at a moment of a fight or of work: the acts of components, reactions and habits. Package A of
//! docs/plan/GEAR.md.
//!
//! What lasts stands in `Kit::under` of whoever it is on, one of a kind: a new one takes the place of the old one, and the
//! stronger amount stays. What it does to a fight goes through `retune`, the rest is read where it counts.

use super::{place_of, Kit, World};
use crate::gear::whole_wear;
use ff_api::{Audience, CraftSign, GearSign, KeepSign, PlayerId, TeamId};
use ff_base::{wire_struct, Pos, STEPS_PER_SECOND};
use ff_content::{Act, Does, Stat, Stats, When};

/// A mate this near is rallied.
const RALLY_MM: u64 = 10_000;
/// Nothing lasts longer.
const LONGEST_S: u32 = 600;
const TORSO: usize = 1;

wire_struct! {
    /// Something that lasts for a time, on whoever has it in their `Kit`.
    #[derive(Copy)]
    pub struct Under {
        /// As `ff_content::DOES` counts.
        pub does: u8,
        /// For `Burn` what a second takes, in hundredths of a point; for `Mark` the team that sees.
        pub amount: u32,
        pub until: u64,
    }
}

impl Under {
    fn is(&self, does: Does) -> bool {
        self.does == does as u8
    }
    /// What takes something from whoever it is on.
    fn harms(&self) -> bool {
        self.is(Does::Burn) || self.is(Does::Chill) || self.is(Does::Mark)
    }
    /// Once a second, in the middle of it, as often as it lasts seconds.
    fn beats(&self, step: u64) -> bool {
        self.until > step && (self.until - step) % STEPS_PER_SECOND == STEPS_PER_SECOND / 2
    }
}

/// What lasts, in the numbers of a fight.
pub(super) fn lasting_on(under: &[Under], whole: &mut Stats, armour: &mut [Stats; 3]) {
    for u in under {
        let amount = u.amount.min(100) as i32;
        if u.is(Does::Chill) {
            whole[Stat::Step as usize] -= amount;
        } else if u.is(Does::Haste) {
            whole[Stat::Step as usize] += amount;
        } else if u.is(Does::Edge) {
            whole[Stat::Harm as usize] += amount;
        } else if u.is(Does::Guard) {
            for piece in armour.iter_mut() {
                [Stat::Cut, Stat::Blunt, Stat::Stab].into_iter().for_each(|s| piece[s as usize] -= amount);
            }
        }
    }
}

impl World {
    /// Everything of this player's gear that acts at this moment and doesn't rest.
    pub(super) fn act(&mut self, id: PlayerId, when: When, other: Option<PlayerId>, harm: u32) {
        let Some(sum) = self.fights.sum(id) else { return };
        let acts: Vec<(Option<usize>, Act)> = sum.acts.iter().filter(|(_, a)| a.when == when).copied().collect();
        let step = self.step;
        for (of, a) in acts {
            let key = (when as u8, a.does as u8);
            if self.fights.kit(id).and_then(|k| k.rests.get(&key)).is_some_and(|until| *until > step) {
                continue;
            }
            // whatever it costs or brings, it rests from now on, also when what it does leads to it again
            let rest = u64::from(a.rest_s.min(3600)) * STEPS_PER_SECOND;
            if rest > 0 {
                self.fights.kit_mut(id).rests.insert(key, step + rest);
            }
            if self.do_act(id, a, of, other, harm) {
                let sign = CraftSign::Acted { reaction: 0, does: a.does as u8 };
                self.gear_sign(None, id, GearSign::Craft { sign });
            } else if rest > 0 {
                self.fights.kit_mut(id).rests.remove(&key);
            }
        }
        // a save names no kit with nothing in it
        if self.fights.kit(id).is_some_and(|k| *k == Kit::default()) {
            self.fights.kits.of.remove(&id);
        }
    }

    /// Whether it did anything. `of` is the worn piece that the act is of, `None` when it is of all together.
    fn do_act(&mut self, id: PlayerId, act: Act, of: Option<usize>, other: Option<PlayerId>, harm: u32) -> bool {
        // what takes something from another one does so only where a blade would
        let foe = other.filter(|o| {
            *o != id
                && *o != PlayerId(0)
                && self.body_of(*o).is_some()
                && !self.fights.has_fallen(*o)
                && self.takes_life(id, *o)
        });
        let Act { amount, seconds, .. } = act;
        let seconds = seconds.clamp(1, LONGEST_S);
        let pct = i64::from(amount.min(100));
        match act.does {
            Does::Breath => self.breathes(id, pct),
            Does::Tire => self.breathes(id, -pct),
            Does::Drain => foe.is_some_and(|o| self.breathes(o, -pct)),
            Does::Rally => {
                let Some(me) = self.body_of(id) else { return false };
                let mates: Vec<PlayerId> = self.players.all().map(|(mate, _)| mate).filter(|m| *m != id).collect();
                let near = |m: &PlayerId| {
                    self.body_of(*m).is_some_and(|b| b.team == me.team && b.pos.within(me.pos, RALLY_MM))
                };
                let near: Vec<PlayerId> = mates.into_iter().filter(near).collect();
                near.into_iter().fold(false, |did, mate| self.breathes(mate, pct) | did)
            }
            Does::Push => foe.is_some_and(|o| self.pushes(id, o, amount)),
            Does::Stagger => foe.is_some_and(|o| {
                let Some((g, i)) = self.fights.place(o) else { return false };
                let rules = &self.fights.rules;
                self.fights.groups[g].fight.stagger(rules, i, amount)
            }),
            Does::Burn => foe.is_some_and(|o| {
                let all = u64::from(harm) * u64::from(amount.min(200)) / 100;
                let each = all.div_ceil(u64::from(seconds)).min(100_000) as u32;
                each > 0 && self.lay_on(o, Does::Burn, each, seconds)
            }),
            Does::Chill => foe.is_some_and(|o| self.lay_on(o, Does::Chill, amount, seconds)),
            Does::Haste | Does::Guard | Does::Edge | Does::Hush | Does::Light => {
                self.lay_on(id, act.does, amount, seconds)
            }
            Does::Mark => {
                let team = self.players.get(id).map(|p| p.team);
                let marked = foe.zip(team).filter(|(o, team)| self.lay_on(*o, Does::Mark, team.0.into(), seconds));
                marked.map(|(o, team)| self.show_marked(o, team)).is_some()
            }
            Does::Wind => self.turns(id, i64::from(amount)),
            Does::Unwind => foe.is_some_and(|o| self.turns(o, -i64::from(amount))),
            Does::Shed => foe.is_some_and(|o| self.shed(id, o, amount)),
            Does::Mend => self.wear_of(id, of, i64::from(amount)),
            Does::Fray => self.wear_of(id, of, -i64::from(amount)),
        }
    }

    /// Only somebody in a fight has breath to speak of.
    fn breathes(&mut self, id: PlayerId, pct: i64) -> bool {
        let Some((g, i)) = self.fights.place(id) else { return false };
        let fight = &mut self.fights.groups[g].fight;
        let before = fight.fighters[i].stamina;
        fight.breathe_in(i, pct);
        fight.fighters[i].stamina != before
    }

    fn pushes(&mut self, by: PlayerId, who: PlayerId, cm_s: u32) -> bool {
        let (Some(from), Some(to)) = (self.body_of(by), self.body_of(who)) else { return false };
        let Some((g, i)) = self.fights.place(who) else { return false };
        // the world counts to the right, a fight to the left
        let way = (i64::from(from.pos.x) - i64::from(to.pos.x), i64::from(to.pos.z) - i64::from(from.pos.z));
        let rules = &self.fights.rules;
        self.fights.groups[g].fight.push(rules, i, way, cm_s)
    }

    /// Puts something on somebody for a time, and works out what that changes.
    fn lay_on(&mut self, id: PlayerId, does: Does, amount: u32, seconds: u32) -> bool {
        if amount == 0 && does != Does::Mark {
            return false;
        }
        let until = self.step + u64::from(seconds) * STEPS_PER_SECOND;
        let new = Under { does: does as u8, amount, until };
        let under = &mut self.fights.kit_mut(id).under;
        match under.iter_mut().find(|u| u.does == new.does) {
            // a mark is of whoever made it last, everything else keeps the stronger amount
            Some(old) if does == Does::Mark => *old = new,
            Some(old) => *old = Under { amount: old.amount.max(amount), ..new },
            None => under.push(new),
        }
        self.lasting_changes(id, does as u8);
        true
    }

    /// After something lasting has come or gone.
    fn lasting_changes(&mut self, id: PlayerId, does: u8) {
        self.retune(id);
        if does == Does::Haste as u8 || does == Does::Chill as u8 {
            self.set_pace_of(id);
        }
    }

    /// What lasts on somebody now.
    pub(super) fn lasting(&self, id: PlayerId) -> Vec<Under> {
        let kit = self.fights.kit(id);
        kit.map_or(vec![], |k| k.under.iter().filter(|u| u.until > self.step).copied().collect())
    }

    fn amount_of(&self, id: PlayerId, does: Does) -> u32 {
        self.lasting(id).iter().find(|u| u.is(does)).map_or(0, |u| u.amount)
    }

    /// So many percent less is this player seen and heard.
    pub fn hush_pct(&self, id: PlayerId) -> u32 {
        self.amount_of(id, Does::Hush).min(80)
    }

    /// How fast haste and chill let somebody walk, in percent.
    pub(crate) fn gear_pace_pct(&self, id: PlayerId) -> u32 {
        (100 + self.amount_of(id, Does::Haste).min(100)).saturating_sub(self.amount_of(id, Does::Chill).min(80))
    }

    /// Those who walk faster or slower than usual because of their gear or another's.
    pub(crate) fn hurried(&self) -> Vec<PlayerId> {
        let paced = |u: &Under| u.is(Does::Haste) || u.is(Does::Chill);
        self.fights.kits.of.iter().filter(|(_, k)| k.under.iter().any(paced)).map(|(id, _)| *id).collect()
    }

    /// Where near this place somebody carries a light in their gear that reaches it. Strays dread it as any other.
    pub(crate) fn gear_lights(&self, at: Pos) -> impl Iterator<Item = Pos> + '_ {
        let lit = self.fights.kits.of.keys().copied();
        lit.filter_map(move |id| {
            let reach = u64::from(self.amount_of(id, Does::Light).min(100)) * 1000;
            let pos = self.body_of(id)?.pos;
            (reach > 0 && pos.within(at, reach)).then_some(pos)
        })
    }

    /// Tells a team where one is whom it has marked.
    fn show_marked(&mut self, who: PlayerId, team: TeamId) {
        let sign = CraftSign::Acted { reaction: 0, does: Does::Mark as u8 };
        self.gear_sign(Some(Audience::Team { team }), who, GearSign::Craft { sign });
    }

    /// Turns onto or off the springs that somebody has on.
    fn turns(&mut self, id: PlayerId, mut turns: i64) -> bool {
        let most = self.number("gear_spring_most", 20).min(500) as i64;
        let springs: Vec<usize> = (self.worn_places(id).into_iter().map(|(_, n)| n))
            .filter(|n| self.has_spring(&self.pieces(id)[*n]))
            .collect();
        let mut did = false;
        for n in springs {
            let Some(pieces) = self.fights.pieces.get_mut(&id) else { break };
            let charge = i64::from(pieces[n].works.charge);
            let new = (charge + turns).clamp(0, most.max(charge));
            pieces[n].works.charge = new as u16;
            turns -= new - charge;
            did |= new != charge;
        }
        if did {
            self.retune(id);
        }
        did
    }

    /// Tears plates of `who` loose, the first that are still there.
    fn shed(&mut self, by: PlayerId, who: PlayerId, many: u32) -> bool {
        let mut did = false;
        for _ in 0..many.min(8) {
            let found = self.worn_places(who).into_iter().find_map(|(place, n)| {
                let piece = &self.pieces(who)[n];
                let plates = self.content.gear.pattern(piece.item)?.plates;
                let plate = (0..plates).find(|p| piece.works.lost & 1 << p == 0)?;
                Some((place, n, plate))
            });
            let Some((place, n, plate)) = found else { break };
            let Some(pieces) = self.fights.pieces.get_mut(&who) else { break };
            pieces[n].works.lost |= 1 << plate;
            // head, body and limbs, then the shield
            let part = if place == 0 { 3 } else { place as u8 - 1 };
            self.gear_sign(None, who, GearSign::Keep { sign: KeepSign::PlateLost { part, plate } });
            self.retune(who);
            self.happens(who, When::PlateLost, Some(by), 0);
            did = true;
        }
        did
    }

    /// Gives back or takes wear of the piece that acts, in blows. No act ever breaks it.
    fn wear_of(&mut self, id: PlayerId, of: Option<usize>, blows: i64) -> bool {
        let worn = self.worn_places(id);
        let whole = |n: usize| i64::from(whole_wear(self, &self.pieces(id)[n], 0));
        let n = match of {
            Some(of) => worn.get(of).map(|w| w.1),
            // of all together: the one that has lost the most gets it, the first that is worn pays
            None if blows > 0 => {
                worn.iter().map(|w| w.1).max_by_key(|n| whole(*n) - i64::from(self.pieces(id)[*n].left))
            }
            None => worn.iter().map(|w| w.1).find(|n| place_of(&self.content, self.pieces(id)[*n].item).is_some()),
        };
        let Some(n) = n else { return false };
        let full = whole(n);
        let Some(pieces) = self.fights.pieces.get_mut(&id) else { return false };
        let left = i64::from(pieces[n].left);
        let new = (left + blows).clamp(1, full.max(left));
        pieces[n].left = new as u16;
        new != left
    }

    /// What a fire takes in one second. It never takes the last of anybody's life.
    fn scorch(&mut self, who: PlayerId, harm: u32) {
        let Some((place, mut struck)) = self.meet(who) else { return };
        let damage = i64::from(harm).min((struck.life - 1) / 10).max(0);
        if damage == 0 || !struck.alive {
            return;
        }
        struck.health[TORSO] = (struck.health[TORSO] - damage).max(0);
        struck.life -= damage * 10;
        if let Some((g, i)) = place {
            self.fights.groups[g].fight.fighters[i] = struck;
        }
        self.fights.note(who, &struck, self.step);
        self.hit_in_raid(who);
        let Some(pos) = self.body_of(who).map(|b| b.pos) else { return };
        let event = ff_api::Event::Struck { by: PlayerId(0), who, part: TORSO as u8, damage: damage as u32, pos };
        self.events.push((Audience::Place { pos }, event));
    }

    /// The next blow after an edge was made has been struck: the edge is gone.
    pub(super) fn spend_edge(&mut self, by: PlayerId) {
        let Some(kit) = self.fights.kits.of.get_mut(&by) else { return };
        let many = kit.under.len();
        kit.under.retain(|u| !u.is(Does::Edge));
        if kit.under.len() != many {
            self.retune(by);
        }
    }

    /// What lasts for a time goes on, and ends.
    pub(super) fn acts_step(&mut self) {
        let step = self.step;
        let (mut burns, mut marks, mut ended) = (vec![], vec![], vec![]);
        let all: Vec<PlayerId> = self.fights.kits.of.keys().copied().collect();
        for id in all {
            // a guard or a beast of the night that is no more takes nothing with it
            if self.body_of(id).is_none() {
                self.fights.kits.of.remove(&id);
                self.fights.sums.remove(&id);
                continue;
            }
            let fallen = self.fights.has_fallen(id);
            let Some(kit) = self.fights.kits.of.get_mut(&id) else { continue };
            kit.rests.retain(|_, until| *until > step);
            kit.under.retain(|u| {
                let stays = u.until > step && !(fallen && u.harms());
                if !stays {
                    ended.push((id, u.does));
                } else if u.beats(step) && u.is(Does::Burn) {
                    burns.push((id, u.amount));
                } else if u.beats(step) && u.is(Does::Mark) {
                    marks.push((id, TeamId(u.amount as u16)));
                }
                stays
            });
        }
        burns.into_iter().for_each(|(id, harm)| self.scorch(id, harm));
        marks.into_iter().for_each(|(id, team)| self.show_marked(id, team));
        ended.into_iter().for_each(|(id, does)| self.lasting_changes(id, does));
    }
}
