//! Springs that are wound by hand: gauntlet, greaves, crossbow, and hearts with a spring. Package C of docs/plan/GEAR.md.
//!
//! A turn is wound every `Spring::wind_steps` while nothing else is done, and runs down again every `keep_steps`. Full
//! turns sit in `Works::charge`; when each piece loses its next one is in `Kit::springs`.

use super::World;
use crate::arrows::UP_MM;
use crate::commands::Who;
use crate::Piece;
use ff_api::{Audience, GearSign, PlayerId, Refusal, WindAct, WindSign};
use ff_base::{wire_struct, Pos, Rng};
use ff_combat::{lunge, maths, punch, FREE};
use ff_content::{Ability, Content, Spring, Sprung, Stat, When, GRADES};

/// Whether pieces have turns that nobody counts down yet is looked at so often, in steps.
const FIND_STEPS: u64 = 10;
/// A punch or leap goes no further up or down than this.
const REACH_UP_MM: i32 = 1500;

wire_struct! {
    /// Somebody winds a spring.
    #[derive(Copy)]
    pub struct Winding {
        pub piece: u16,
        /// The step at which the next turn is done.
        pub next: u64,
    }
}

impl World {
    pub(super) fn wind_act(&mut self, who: Who, act: &WindAct) -> Result<(), Refusal> {
        match act {
            WindAct::Begin { piece } => self.begin_winding(who.id, *piece),
            WindAct::Stop {} => {
                self.stop_winding(who.id);
                Ok(())
            }
            WindAct::Loose { piece } => self.loose_spring(who, *piece),
        }
    }

    /// Whether there is a spring in this piece that can be wound.
    pub(super) fn has_spring(&self, piece: &Piece) -> bool {
        self.content.sprung(&self.as_worn(piece)).is_some()
    }

    fn spring_of(&self, piece: &Piece) -> Option<Spring> {
        self.content.spring(&self.as_worn(piece))
    }

    /// How many turns this player can put on such a spring: more than full for whoever winds past the stop.
    fn most_turns(&self, id: PlayerId, spring: Spring) -> u16 {
        if self.able(id, Ability::Overwind) {
            self.overwound(spring, self.number_of(id, "overwind_pct", 40))
        } else {
            spring.turns
        }
    }

    fn overwound(&self, spring: Spring, pct: u64) -> u16 {
        let more = u64::from(spring.turns) * pct / 100;
        spring.turns + (more.min(30) as u16).max(1)
    }

    /// The most turns that such a piece can hold by any way there is: wound past the stop, or by what gear does. A
    /// world that a piece comes to does not know what its owner has learned.
    pub(crate) fn fullest_spring(&self, piece: &Piece) -> u16 {
        let by_gear = self.number("gear_spring_most", 20).min(500) as u16;
        let most =
            Content::tuned(self.content.skills.iter(), |_| GRADES, "overwind_pct", self.number("overwind_pct", 40));
        self.spring_of(piece).map_or(0, |s| self.overwound(s, most).max(by_gear))
    }

    /// Nobody winds while they strike, run or lie on the ground.
    fn keeps_from_winding(&self, id: PlayerId) -> bool {
        let runs = self.players.get(id).is_some_and(|p| p.input.sprint && (p.input.right, p.input.forward) != (0, 0));
        let strikes = self
            .fights
            .fighter(id)
            .filter(|f| !f.bare)
            .is_some_and(|f| f.phase != FREE || self.fights.wishes.get(&id).is_some_and(|w| w.buttons != 0));
        self.fights.has_fallen(id) || runs || strikes
    }

    pub(crate) fn stop_winding(&mut self, id: PlayerId) {
        if let Some(kit) = self.fights.kits.of.get_mut(&id) {
            kit.winds = None;
        }
        self.fights.kits.tidy(id);
    }

    fn begin_winding(&mut self, id: PlayerId, tag: u16) -> Result<(), Refusal> {
        let n = self.fights.tagged(id, tag).ok_or(Refusal::NoSuchThing {})?;
        let piece = self.pieces(id)[n];
        let spring = self.spring_of(&piece).ok_or(Refusal::NotPossibleHere {})?;
        if piece.works.charge >= self.most_turns(id, spring) {
            return Err(Refusal::Invalid {});
        }
        if self.keeps_from_winding(id) {
            return Err(Refusal::Busy {});
        }
        let next = self.step + spring.wind_steps;
        self.fights.kit_mut(id).winds = Some(Winding { piece: tag, next });
        Ok(())
    }

    /// Puts so many turns onto the `n`th piece of a player and counts anew what follows from it.
    fn set_turns(&mut self, id: PlayerId, n: usize, turns: u16) {
        let Some(piece) = self.fights.pieces.get_mut(&id).and_then(|all| all.get_mut(n)) else { return };
        piece.works.charge = turns;
        let piece = *piece;
        let tag = piece.works.tag;
        let until = self.spring_of(&piece).map_or(self.step, |s| self.step + s.keep_steps);
        let springs = &mut self.fights.kit_mut(id).springs;
        if turns > 0 {
            springs.entry(tag).or_insert(until);
        } else {
            springs.remove(&tag);
        }
        self.retune(id);
    }

    fn wind_sign(&mut self, id: PlayerId, sign: WindSign) {
        self.gear_sign(Some(Audience::Player { player: id }), id, GearSign::Wind { sign });
    }

    /// The spring of this piece has no turns left.
    fn ran_down(&mut self, id: PlayerId, tag: u16) {
        self.happens(id, When::RunDown, None, 0);
        self.wind_sign(id, WindSign::Empty { piece: tag });
    }

    /// The spring has come to its full turns.
    fn came_full(&mut self, id: PlayerId, tag: u16) {
        self.happens(id, When::Wound, None, 0);
        self.wind_sign(id, WindSign::Full { piece: tag });
    }

    /// One more turn by hand. Past full it may break loose.
    fn wind_turn(&mut self, id: PlayerId, winding: Winding) {
        let found = self.fights.tagged(id, winding.piece).map(|n| (n, self.pieces(id)[n]));
        let Some((n, piece, spring)) = found.and_then(|(n, p)| Some((n, p, self.spring_of(&p)?))) else {
            return self.stop_winding(id);
        };
        let (turns, most) = (piece.works.charge, self.most_turns(id, spring));
        if turns >= most {
            return self.stop_winding(id);
        }
        if turns >= spring.turns {
            let purpose = format!("spring {} {} {}", id.0, winding.piece, self.step);
            if Rng::new(self.seed, &purpose).below(100) < self.number_of(id, "overwind_snap_pct", 15) {
                return self.snaps(id, n);
            }
        }
        self.set_turns(id, n, turns + 1);
        // nothing runs down while it is being wound
        let next = self.step + spring.wind_steps;
        let kit = self.fights.kit_mut(id);
        kit.springs.insert(winding.piece, self.step + spring.keep_steps);
        kit.winds = (turns + 1 < most).then_some(Winding { piece: winding.piece, next });
        if turns + 1 == spring.turns {
            self.practise(id, crate::skills::TINKERING, "skill_for_winding");
            self.came_full(id, winding.piece);
        }
    }

    /// A spring that was wound too far: every turn is lost, and the piece suffers.
    fn snaps(&mut self, id: PlayerId, n: usize) {
        let wear = self.number("overwind_wear", 5).min(500) as u16;
        let Some(piece) = self.fights.pieces.get_mut(&id).and_then(|all| all.get_mut(n)) else { return };
        piece.left = piece.left.saturating_sub(wear).max(1);
        let tag = piece.works.tag;
        self.stop_winding(id);
        self.set_turns(id, n, 0);
        self.ran_down(id, tag);
    }

    /// Whoever has Quick Ratchet winds what they wear a little with every parry.
    pub(super) fn parry_winds(&mut self, id: PlayerId) {
        let more = self.number_of(id, "quick_wind_turns", 1).min(30) as u16;
        for (_, n) in self.worn_places(id) {
            let piece = self.pieces(id)[n];
            let Some(spring) = self.spring_of(&piece) else { continue };
            let turns = piece.works.charge;
            if turns < spring.turns && more > 0 {
                let now = (turns + more).min(spring.turns);
                self.set_turns(id, n, now);
                if now == spring.turns {
                    self.came_full(id, piece.works.tag);
                }
            }
        }
    }

    /// Takes the turn that a bolt of the own crossbow needs. False when it has none.
    pub(crate) fn takes_bolt(&mut self, id: PlayerId) -> bool {
        let weapon = self.worn_places(id).into_iter().find(|(place, _)| *place == 0);
        let Some((n, piece)) = weapon.map(|(_, n)| (n, self.pieces(id)[n])) else { return false };
        let turns = piece.works.charge;
        if turns == 0 || self.content.sprung(&self.as_worn(&piece)) != Some(Sprung::Crossbow) {
            return false;
        }
        self.set_turns(id, n, turns - 1);
        if turns == 1 {
            self.ran_down(id, piece.works.tag);
        }
        true
    }

    /// Lets go of the spring of a gauntlet or of greaves, all turns at once.
    fn loose_spring(&mut self, who: Who, tag: u16) -> Result<(), Refusal> {
        let id = who.id;
        let n = self.fights.tagged(id, tag).ok_or(Refusal::NoSuchThing {})?;
        let worn = self.worn_places(id).into_iter().find(|(_, at)| *at == n);
        let (place, piece) = (worn.ok_or(Refusal::NotPossibleHere {})?.0, self.pieces(id)[n]);
        let spring = self.spring_of(&piece).ok_or(Refusal::NotPossibleHere {})?;
        if piece.works.charge == 0 {
            return Err(Refusal::NotPossibleHere {});
        }
        match spring.kind {
            Sprung::Gauntlet => self.punches(id, piece)?,
            Sprung::Greaves => self.leaps(id)?,
            Sprung::Crossbow | Sprung::Heart => return Err(Refusal::NotPossibleHere {}),
        }
        self.stop_winding(id);
        self.set_turns(id, n, 0);
        let sign = WindSign::Loosed { place: place as u8 };
        self.gear_sign(None, id, GearSign::Wind { sign });
        self.ran_down(id, tag);
        Ok(())
    }

    /// One punch at whoever stands closest in front: it goes through any guard. Who is out of reach or dodges isn't met.
    fn punches(&mut self, id: PlayerId, piece: Piece) -> Result<(), Refusal> {
        let (_, me) = self.meet(id).ok_or(Refusal::NotPossibleHere {})?;
        if !me.bare && me.phase != FREE {
            return Err(Refusal::Busy {});
        }
        let from = self.body_of(id).ok_or(Refusal::NotPossibleHere {})?.pos;
        let yaw = self.fights.wishes.get(&id).map_or(0, |w| w.yaw.into());
        let ahead = self.sent(&me, yaw, 0, 1000);
        let reach = self.arm(id, self.number("gauntlet_reach_mm", 2200).min(10_000)) as i64;
        let in_front = |(other, at): (PlayerId, Pos)| {
            let (x, z) = (i64::from(at.x) - i64::from(from.x), i64::from(at.z) - i64::from(from.z));
            let far = maths::hyp(x, z);
            // no more than 60 degrees to either side
            let faced = (i64::from(ahead.x) * x + i64::from(ahead.z) * z) * 2 >= 1000 * far;
            (far <= reach && faced && at.y.abs_diff(from.y) <= self.arm(id, REACH_UP_MM) as u32)
                .then_some((far, other, at))
        };
        let met = self.targets(id).into_iter().filter(|(other, _)| self.takes_life(id, *other));
        let Some((_, other, at)) = met.filter_map(in_front).min() else { return Ok(()) };
        // not through a wall
        let up = |who| Pos::new(0, self.arm(who, UP_MM), 0);
        if self.first_met(id, from.plus(up(id)), at.plus(up(other))).1 != Some(other) {
            return Ok(());
        }
        let Some((place, mut struck)) = self.meet(other) else { return Ok(()) };
        if struck.dodge > 0 {
            return Ok(());
        }
        let turns = u64::from(piece.works.charge);
        let pct = (100 + self.own_number(&piece, Stat::Harm)).max(0) as u64;
        // hundredths of a point; never more than 45 percent of a life
        let damage = (turns * self.number("gauntlet_harm", 5) * pct) as i64;
        let damage = damage.min(self.fights.rules.life * 45);
        // the world counts to the right, a fight to the left
        let away = maths::v(-i64::from(at.x.saturating_sub(from.x)), 0, i64::from(at.z.saturating_sub(from.z)));
        let push = self.number("gauntlet_push_mm_s", 4000) as i64;
        let steps = self.number("gauntlet_stagger_steps", 45).min(180) as i64;
        let died = punch(&self.fights.rules, &mut struck, damage, away, push, steps);
        self.blow_done((id, other, at), (place, struck), (1, damage, died), None);
        Ok(())
    }

    /// With a weapon in the hand a lunge forwards, else a high leap.
    fn leaps(&mut self, id: PlayerId) -> Result<(), Refusal> {
        if self.is_snared(id) || self.hours.raids.carries(id).is_some() || self.animals.carried().any(|p| p == id) {
            return Err(Refusal::Busy {});
        }
        match self.fights.place(id).filter(|_| self.fights.is_armed(id)) {
            Some((g, i)) => {
                let speed = self.number("greaves_lunge_mm_s", 7000).min(15_000) as i64;
                let fighter = &mut self.fights.groups[g].fight.fighters[i];
                if fighter.phase != FREE {
                    return Err(Refusal::Busy {});
                }
                lunge(&self.fights.rules, fighter, speed);
            }
            None => {
                let speed = self.number("greaves_leap_mm_s", 8000).min(10_000) as i32;
                if !self.players.leap(id, speed, self.factor(id)) {
                    return Err(Refusal::Busy {});
                }
            }
        }
        Ok(())
    }

    /// Winding goes on, and what is wound runs down.
    pub(super) fn wind_step(&mut self) {
        let step = self.step;
        if step.is_multiple_of(FIND_STEPS) {
            self.find_springs();
        }
        let busy = self.fights.kits.of.iter().filter(|(_, k)| k.winds.is_some() || !k.springs.is_empty());
        for id in busy.map(|(id, _)| *id).collect::<Vec<_>>() {
            if let Some(winding) = self.fights.kit(id).and_then(|k| k.winds) {
                if self.keeps_from_winding(id) {
                    self.stop_winding(id);
                } else if step >= winding.next {
                    self.wind_turn(id, winding);
                }
            }
            let Some(kit) = self.fights.kit(id) else { continue };
            let due: Vec<u16> = kit.springs.iter().filter(|(_, at)| **at <= step).map(|(tag, _)| *tag).collect();
            for tag in due {
                self.runs_down(id, tag);
            }
        }
    }

    fn runs_down(&mut self, id: PlayerId, tag: u16) {
        let found = self.fights.tagged(id, tag).map(|n| (n, self.pieces(id)[n]));
        let Some((n, piece)) = found.filter(|(_, p)| p.works.charge > 0) else {
            self.fights.kit_mut(id).springs.remove(&tag);
            return;
        };
        let until = self.spring_of(&piece).map_or(self.step, |s| self.step + s.keep_steps);
        self.fights.kit_mut(id).springs.insert(tag, until);
        self.set_turns(id, n, piece.works.charge - 1);
        if piece.works.charge == 1 {
            self.ran_down(id, tag);
        }
    }

    /// Pieces that came here wound, from another owner or another world, run down too.
    fn find_springs(&mut self) {
        let mut found = vec![];
        for (id, pieces) in &self.fights.pieces {
            let counted = self.fights.kit(*id).map(|k| &k.springs);
            for p in pieces.iter().filter(|p| p.works.charge > 0 && p.works.tag > 0) {
                if counted.is_none_or(|c| !c.contains_key(&p.works.tag)) {
                    found.push((*id, *p));
                }
            }
        }
        for (id, piece) in found {
            let Some(spring) = self.spring_of(&piece) else { continue };
            let until = self.step + spring.keep_steps;
            self.fights.kit_mut(id).springs.insert(piece.works.tag, until);
        }
    }
}
