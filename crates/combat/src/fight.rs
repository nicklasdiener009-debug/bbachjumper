//! The server's side of a fight: also fair between two of whom one has a slow connection.
use crate::contact::{step, Contact, Kind, Pairs, NEAR};
use crate::feet::{Around, Reach};
use crate::fighter::*;
use crate::hold::{closing, grabbed, runs};
use crate::maths::*;
use crate::numbers::{Rules, FISTS};
use crate::strike::{blocked, can_be_thrown, covers, elbow, faces, held, landed, left_to_take, wound};
use std::collections::VecDeque;

/// Steps of the past that are kept, to ask where a blade was on the defender's screen.
pub(crate) const KEEP: usize = 64;
/// More than ever meet in one fight: a world has 20 players.
pub const MOST_FIGHTERS: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    Clash,
    /// The flat of a blade, or one that was not striking. Hurts nobody.
    Slap,
    Wound,
    /// The one who was struck had already moved away on their own screen.
    Missed,
    Block,
    Parry,
    Death,
    /// Whoever struck an enemy down gets new breath: `who` is the same as `by`, `damage` is the life that came back.
    Breath,
    /// A strike ended at a wall.
    Wall,
}

/// `who` was hit, blocked or died. `None` for a clash. `by` is whose blade did it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Event {
    pub what: What,
    pub by: usize,
    pub who: Option<usize>,
    pub part: Option<usize>,
    pub step: u32,
    pub place: V3,
    pub way: V3,
    /// Hundredths of a point; for new breath the life that came back.
    pub damage: i64,
}

/// A blow that reached a body. What comes of it is decided when the one who was struck has seen it land.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Blow {
    pub(crate) by: usize,
    pub(crate) on: usize,
    pub(crate) part: usize,
    pub(crate) damage: i64,
    pub(crate) at: u32,
    pub(crate) place: V3,
    pub(crate) way: V3,
    /// Where the striker stood.
    pub(crate) stood: (i64, i64),
    pub(crate) side: i64,
    pub(crate) stab: bool,
    /// The blades met before it reached the body.
    pub(crate) met: bool,
    /// It did reach the body, or would have without the guard.
    pub(crate) reaches: bool,
    pub(crate) verdict: Option<Verdict>,
}

/// How things stood when the blow landed on the defender's own screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Verdict {
    pub(crate) guarded: bool,
    pub(crate) parry: bool,
    pub(crate) near: bool,
}

/// What the server knows about the player behind a fighter.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub(crate) struct Player {
    /// The newest step they have seen.
    pub(crate) seen: u32,
    /// Their least delay, in steps, in this half minute and in the one before.
    /// The least and not the average, or a player could gain by being slow now and then.
    pub(crate) delay: [Option<i64>; 2],
    /// When they came.
    pub(crate) since: u32,
    /// When their fighter died. A blow that landed before still counts.
    pub(crate) died: Option<u32>,
    /// When they left. Their place in the list is given to somebody else later.
    pub(crate) left: Option<u32>,
}

/// All fighters who may meet each other. A fighter keeps its place in the list until it leaves.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Fight {
    pub fighters: Vec<Fighter>,
    pub pairs: Pairs,
    pub step: u32,
    pub(crate) past: VecDeque<Vec<Fighter>>,
    pub(crate) blows: Vec<Blow>,
    pub(crate) players: Vec<Player>,
}

/// Steps after which the least delay is measured anew.
const HALF_MINUTE: u32 = 1800;
/// Whoever has not said by then what they see is treated as if they saw everything at once.
const PATIENCE: u32 = 60;

impl Fight {
    /// An empty one whose clock shows this step.
    pub fn at(step: u32) -> Self {
        Self { step, ..Self::default() }
    }

    /// Does the end of a blow by or against this fighter still have to be decided?
    pub fn is_open(&self, who: usize) -> bool {
        self.blows.iter().any(|b| b.by == who || b.on == who)
    }

    /// Two fighters against each other.
    pub fn duel(rules: &Rules) -> Self {
        let mut fight = Self::default();
        fight.join(Fighter::new(rules, 0));
        fight.join(Fighter::new(rules, 1));
        fight.past = VecDeque::from([fight.fighters.clone()]);
        fight
    }

    /// Somebody comes. Gives their place in the list, or `None` if the fight is full.
    pub fn join(&mut self, fighter: Fighter) -> Option<usize> {
        let player = Player { since: self.step, ..Player::default() };
        // a place is free once nothing remembers who had it
        let free = |p: &Player| p.left.is_some_and(|at| self.step - at > KEEP as u32);
        if let Some(who) = self.players.iter().position(free) {
            self.fighters[who] = fighter;
            self.players[who] = player;
            return Some(who);
        }
        if self.fighters.len() == MOST_FIGHTERS {
            return None;
        }
        self.fighters.push(fighter);
        self.players.push(player);
        Some(self.fighters.len() - 1)
    }

    /// Somebody leaves. What they did before still counts; nothing can happen to them any more.
    pub fn leave(&mut self, who: usize) {
        if self.players[who].left.is_none() {
            self.players[who].left = Some(self.step);
            self.players[who].died.get_or_insert(self.step);
            self.fighters[who].alive = false;
        }
    }

    /// Puts a weapon in the hand and armour on the body, also in the moments that are remembered.
    pub fn arm(&mut self, who: usize, gear: Gear) {
        let remembered = self.past.iter_mut().filter_map(|then| then.get_mut(who));
        self.fighters.get_mut(who).into_iter().chain(remembered).for_each(|f| f.gear = gear);
    }

    /// What their trades and meal change, see `Fighter::breath_more`.
    pub fn set_knack(&mut self, who: usize, breath_more: i64, knock_more: i64, spare: bool) {
        let remembered = self.past.iter_mut().filter_map(|then| then.get_mut(who));
        for f in self.fighters.get_mut(who).into_iter().chain(remembered) {
            (f.breath_more, f.knock_more, f.spare) = (breath_more, knock_more, spare);
        }
    }

    /// Gives back so much of a whole breath, in percent.
    pub fn breathe_in(&mut self, who: usize, pct: i64) {
        if let Some(f) = self.fighters.get_mut(who).filter(|f| f.alive) {
            f.stamina = (f.stamina + 1000 * pct).clamp(0, 100_000);
        }
    }

    /// Pushes somebody along `(x, z)`, any length, with so much speed in centimetres a second. Says whether it did: whoever
    /// has no sword in the hand is moved by something else.
    pub fn push(&mut self, rules: &Rules, who: usize, (x, z): (i64, i64), cm_s: u32) -> bool {
        let Some(f) = self.fighters.get_mut(who).filter(|f| f.alive && !f.bare) else { return false };
        let long = hyp(x, z);
        if long == 0 {
            return false;
        }
        let speed = i64::from(cm_s.min(2000)) * 10 * MM;
        f.push(rules, x * speed / long, z * speed / long);
        true
    }

    /// Loses footing for so many steps, as after a parried strike. Says whether it did.
    pub fn stagger(&mut self, rules: &Rules, who: usize, steps: u32) -> bool {
        let Some(f) = self
            .fighters
            .get_mut(who)
            .filter(|f| f.alive && !f.bare && !matches!(f.phase, DOWN | HOLD) && f.steady == 0)
        else {
            return false;
        };
        let long = i64::from(steps).min(rules.strike.broken);
        if long == 0 {
            return false;
        }
        f.enter(OPEN);
        f.t = rules.strike.broken - long;
        (f.spent, f.guard, f.beat, f.quick) = (1, 0, 0, 0);
        true
    }

    /// Takes the sword in the hand. That takes as long as coming back from a strike.
    pub fn draw(&mut self, who: usize) {
        if let Some(f) = self.fighters.get_mut(who).filter(|f| f.alive && f.bare) {
            f.draw();
            // from now on the player says what they see; how slow their connection was before stays known
            (self.players[who].seen, self.players[who].since) = (0, self.step);
        }
    }

    /// Puts the sword away. Not in the middle of a strike, a guard or a blow whose end is still open, and not while the
    /// blade lies against another one: that would be a way out. Says whether it worked.
    pub fn sheathe(&mut self, who: usize) -> bool {
        let open = self.is_open(who);
        let Some(f) = self.fighters.get_mut(who).filter(|f| f.alive && !f.bare) else { return false };
        let busy = f.phase != FREE || f.guard > 0 || f.locked > 0 || f.dodge != 0 || f.fall > 0;
        let bound = self.pairs.bound.keys().any(|(a, b)| *a == who || *b == who);
        if busy || bound || open {
            return false;
        }
        f.put_away();
        true
    }

    /// A new fight out of some of the fighters of others, in this order: so fights that come near each other become one,
    /// and those who walk apart have one each. `whom` says from which fight, who there, and how far the middle has moved.
    /// All of them must be at the same step. Those who are named go on exactly as before; a blow between two of whom one
    /// is not named is forgotten.
    pub fn gather(step: u32, whom: &[(&Fight, usize, V3)]) -> Fight {
        let moved = |f: &Fighter, by: V3| {
            let mut f = *f;
            (f.x, f.floor, f.z) = (f.x + by.x, f.floor + by.y, f.z + by.z);
            f
        };
        let mut fight = Fight { step, ..Fight::default() };
        fight.pairs.first = whom.first().map_or(0, |(from, ..)| from.pairs.first);
        for (from, who, by) in whom {
            fight.fighters.push(moved(&from.fighters[*who], *by));
            fight.players.push(from.players[*who].clone());
        }
        // rows of the past are counted from now; who was not there yet stands where they are now
        let long = whom.iter().map(|(from, ..)| from.past.len()).max().unwrap_or(0);
        for back in (1..=long).rev() {
            let then = |from: &Fight, who: usize| from.past.get(from.past.len().checked_sub(back)?)?.get(who).copied();
            let row = whom.iter().map(|(from, who, by)| moved(&then(from, *who).unwrap_or(from.fighters[*who]), *by));
            fight.past.push_back(row.collect());
        }
        for (new, (from, who, by)) in whom.iter().enumerate() {
            // where another one of the same fight is now
            let now = |old: usize| whom.iter().position(|(other, k, _)| std::ptr::eq(*other, *from) && *k == old);
            for b in from.blows.iter().filter(|b| b.by == *who) {
                let Some(on) = now(b.on) else { continue };
                let stood = (b.stood.0 + by.x, b.stood.1 + by.z);
                fight.blows.push(Blow { by: new, on, place: b.place + *by, stood, ..b.clone() });
            }
            // whoever is not here any more has let go
            let with = from.fighters[*who].with;
            fight.fighters[new].with = if with > 0 { now(with as usize - 1).map_or(0, |k| k as i64 + 1) } else { 0 };
            for ((a, b), steps) in from.pairs.bound.iter().filter(|((a, _), _)| a == who) {
                debug_assert!(a < b);
                if let Some(other) = now(*b) {
                    fight.pairs.bound.insert((new.min(other), new.max(other)), *steps);
                }
            }
        }
        fight.blows.sort_by_key(|b| (b.at, b.by));
        fight
    }

    /// Is this place in the list taken?
    pub fn is_here(&self, who: usize) -> bool {
        self.players.get(who).is_some_and(|p| p.left.is_none())
    }

    /// One step of 1/60 s. Whatever the inputs say, they are forced into the allowed range.
    /// `input` is in the order of the fighters; one that is missing does nothing. `place` is what is around them.
    pub fn step(&mut self, rules: &Rules, place: &Around, input: &[Input]) -> Vec<Event> {
        let input: Vec<Input> =
            (0..self.fighters.len()).map(|i| input.get(i).copied().unwrap_or_default().clean(rules)).collect();
        self.measure(rules, &input);
        let before = self.fighters.clone();
        let mut contacts = vec![];
        step(rules, &mut self.fighters, &mut self.pairs, &input, None, place, &mut contacts);
        self.step += 1;
        self.past.push_back(self.fighters.clone());
        if self.past.len() > KEEP {
            self.past.pop_front();
        }

        let mut events = vec![];
        for c in contacts {
            let struck = c.on;
            let mut say = |what, who| {
                let part = (c.part < 7).then_some(usize::from(c.part));
                events.push(Event { what, by: c.by, who, part, step: self.step, place: c.pos, way: c.dir, damage: 0 });
            };
            match c.kind {
                Kind::Clash => say(What::Clash, None),
                Kind::Wall => say(What::Wall, None),
                Kind::Slap => say(What::Slap, Some(struck)),
                Kind::Hit | Kind::Block => {
                    let met = c.kind == Kind::Block;
                    let by = &self.fighters[c.by];
                    // what it would do if the guard turns out to be gone
                    let on = met.then(|| goes_on(rules, place, &before, self.pairs.first, &input, &c)).flatten();
                    let (part, damage) =
                        on.map_or((usize::from(c.part).min(6), c.damage), |on| (usize::from(on.part), on.damage));
                    self.blows.push(Blow {
                        by: c.by,
                        on: c.on,
                        part,
                        damage,
                        at: self.step,
                        place: c.pos,
                        way: c.dir,
                        stood: (by.x, by.z),
                        side: by.side,
                        stab: by.stab,
                        met,
                        reaches: !met || on.is_some(),
                        verdict: None,
                    });
                }
            }
        }
        self.judge(rules, place, &mut events);
        self.kicks(rules, place, &mut events);
        self.hold_on(rules, place, &input, &mut events);
        events
    }

    /// The usual delay of a player, in steps. One who has not said yet what they see counts as the
    /// slowest there is, but without a sword in the hand as the fastest: nobody has to wait for them.
    pub fn delay(&self, rules: &Rules, who: usize) -> i64 {
        let most = rules.net.wait_cap_steps - rules.net.jitter_steps;
        let unknown = if self.fighters[who].bare { 0 } else { most };
        self.players[who].delay.iter().flatten().min().map_or(unknown, |least| most.min(*least))
    }

    /// What each player has seen, and how slow their connections are.
    fn measure(&mut self, rules: &Rules, input: &[Input]) {
        let next = i64::from(self.step) + 1;
        for (who, i) in input.iter().enumerate() {
            let player = &mut self.players[who];
            if self.fighters[who].bare {
                // says nothing about it, and that must not count as a fast connection later
                player.seen = next as u32;
                continue;
            }
            // nobody has seen the future, and nobody sees the past again
            let mut seen = i64::from(i.seen).min(next).max(i64::from(player.seen));
            if seen == 0 && self.step - player.since >= PATIENCE {
                seen = next;
            }
            if self.step.is_multiple_of(HALF_MINUTE) && self.step > 0 {
                player.delay = [None, player.delay[0]];
            }
            if seen > 0 {
                let least = &mut player.delay[0];
                *least = Some(least.map_or(next - seen, |old| old.min(next - seen)));
                // a player who suddenly claims to see less than usual gains nothing by it
                seen = seen.max(next - self.delay(rules, who) - rules.net.jitter_steps);
            }
            self.players[who].seen = seen as u32;
        }
    }

    /// What follows from a blow starts for both at the same step: after the longer of the two delays. By then both
    /// screens have shown it. A blow also waits for earlier ones on either of the two, or the dead could still kill;
    /// that never takes longer than the longest wait there is.
    fn judge(&mut self, rules: &Rules, place: &Around, events: &mut Vec<Event>) {
        let mut blows = std::mem::take(&mut self.blows);
        blows.sort_by_key(|b| b.at);
        let mut settled = vec![];
        let wait_of = |s: &Self, b: &Blow| s.delay(rules, b.by).max(s.delay(rules, b.on)) + rules.net.jitter_steps;
        let still_open: Vec<(u32, usize)> = {
            // too young, or held up by one that is, or by an earlier one that is held up itself
            let mut held_up: Vec<bool> = blows.iter().map(|b| i64::from(self.step - b.at) < wait_of(self, b)).collect();
            loop {
                let holds = |e: &Blow, b: &Blow| {
                    e.at < b.at && (e.on == b.by || e.on == b.on || e.by == b.on) || e.at == b.at && e.on == b.by
                };
                let more: Vec<bool> = blows
                    .iter()
                    .zip(&held_up)
                    .map(|(b, held)| *held || blows.iter().zip(&held_up).any(|(e, held)| *held && holds(e, b)))
                    .collect();
                if more == held_up {
                    break;
                }
                held_up = more
            }
            blows.iter().zip(held_up).filter(|(_, held)| *held).map(|(b, _)| (b.at, b.on)).collect()
        };
        let mut breaths: Vec<Event> = vec![];
        for mut b in blows {
            // new breath comes before a later blow, and after all of the same step
            while breaths.first().is_some_and(|breath| breath.step < b.at) {
                self.breathe(rules, breaths.remove(0), events);
            }
            let struck = b.on;
            let longer = self.delay(rules, b.by).max(self.delay(rules, struck));
            let wait = wait_of(self, &b);
            let waited = i64::from(self.step - b.at);
            let late = waited >= rules.net.wait_cap_steps;
            let d = &self.fighters[struck];
            let grabs = rules.grabs(&self.fighters[b.by], b.stab);
            let guarded = !grabs && covers(rules, d, b.side, b.stab) && faces(rules, d, b.stood);
            let parry = guarded && d.beat > 0;
            let seen = i64::from(self.players[struck].seen) - i64::from(b.at);
            // the one with the faster connection gets a share of the extra time too, or a faked delay would pay
            let extra = (longer - self.delay(rules, struck)) * rules.net.share_pct / 100;
            if let Some(mut verdict) = b.verdict {
                // that time can only help: a guard that held may be lowered again, and a step aside stays one
                if seen <= extra && verdict.near {
                    verdict.guarded |= guarded;
                    verdict.parry |= parry;
                    verdict.near = b.met || self.near(rules, &b);
                    b.verdict = Some(verdict);
                }
            } else if seen >= 0 || late {
                b.verdict =
                    Some(Verdict { guarded, parry, near: if b.met { b.reaches } else { self.near(rules, &b) } });
                let locked = &mut self.fighters[struck].locked;
                *locked = (wait - waited).max(*locked);
            }
            // the blows are in the order in which they landed: an earlier one may have killed one of the two before, or
            // may give new breath to the one who is struck
            let earlier = |e: &Blow| e.at < b.at && (e.on == b.by || e.on == struck || e.by == struck);
            // who falls in the same step gets no new breath, so that has to be known first
            let together = still_open.contains(&(b.at, b.by));
            let settles = waited >= wait && !together && !self.blows.iter().any(earlier);
            let Some(verdict) = b.verdict.filter(|_| settles) else {
                self.blows.push(b);
                continue;
            };
            let event = |what, damage| Event {
                what,
                by: b.by,
                who: Some(struck),
                part: Some(b.part),
                step: b.at,
                place: b.place,
                way: b.way,
                damage,
            };
            settled.push(struck);
            // a blow that landed before its owner died still counts, and so does nothing on the dead
            let in_time = |died: Option<u32>| died.is_none_or(|at| b.at <= at);
            if !in_time(self.players[b.by].died) {
                continue;
            }
            if !self.fighters[struck].alive {
                // fallen or gone in the meantime: the blade that was stopped is free again
                if b.met {
                    blocked(rules, &mut self.fighters[b.by], false);
                }
                continue;
            }
            if verdict.guarded || b.met {
                blocked(rules, &mut self.fighters[b.by], verdict.parry);
            }
            if verdict.guarded {
                let by = self.fighters[b.by];
                held(rules, &mut self.fighters[struck], &by, verdict.parry);
                let what = if verdict.parry { What::Parry } else { What::Block };
                events.push(Event { part: None, ..event(what, 0) });
            } else if !verdict.near {
                events.push(event(What::Missed, 0));
            } else {
                let damage = if (place.reach)(b.by, struck) == Reach::Wounds { b.damage } else { 0 };
                let damage = damage.min(left_to_take(rules, &self.fighters[struck]));
                events.push(event(What::Wound, damage));
                let throws = grabs.then(|| can_be_thrown(rules, &self.fighters[struck]));
                let (was, met_at) = (self.fighters[struck], self.met_at(&b));
                let died = wound(rules, &mut self.fighters[struck], b.part, damage, b.way);
                let joined = grabs && !died && grabbed(rules, &mut self.fighters, (b.by, struck), &was, met_at);
                if let Ok([by, on]) = self.fighters.get_disjoint_mut([b.by, struck]) {
                    landed(rules, by, on, if joined { Some(false) } else { throws }, b.way);
                }
                // a punch to the body takes the wind out of them
                let (puncher, torso) = (self.fighters[b.by].gear.weapon == FISTS, matches!(b.part, 1 | 2));
                if puncher && !grabs && !died {
                    let f = &mut self.fighters[struck];
                    let mut breath = if torso { rules.punch.body_breath } else { 0 };
                    if !b.stab && elbow(rules, b.stood, f) {
                        breath += rules.arm.elbow_breath;
                        f.rest = 0;
                    }
                    f.stamina = (f.stamina - breath * 1000).max(0);
                }
                if died {
                    self.fell(struck, b.at);
                    events.push(event(What::Death, 0));
                    breaths.push(Event { who: Some(b.by), part: None, ..event(What::Breath, 0) });
                }
            }
        }
        breaths.drain(..).for_each(|breath| self.breathe(rules, breath, events));
        // free to strike again, unless another blow on the same fighter is still waiting
        for who in settled {
            let waits = |b: &Blow| wait_of(self, b) - i64::from(self.step - b.at);
            let still = self.blows.iter().filter(|b| b.on == who && b.verdict.is_some()).map(waits).max();
            self.fighters[who].locked = still.unwrap_or(0);
        }
        // a blow that waits for an earlier one longer than by itself still holds the next strike back
        for b in self.blows.iter().filter(|b| b.verdict.is_some()) {
            let locked = &mut self.fighters[b.on].locked;
            *locked = (*locked).max(2);
        }
    }

    /// Remembers that somebody died at this step.
    pub(crate) fn fell(&mut self, who: usize, at: u32) {
        self.players[who].died = Some(at);
    }

    /// How fast the two came together when this blow landed, in mm a second.
    fn met_at(&self, b: &Blow) -> i64 {
        let back = self.step.saturating_sub(b.at) as usize + 1;
        let then = self.past.len().checked_sub(back).and_then(|i| self.past.get(i)).unwrap_or(&self.fighters);
        match (then.get(b.by), then.get(b.on)) {
            (Some(by), Some(on)) => closing(by, on),
            _ => 0,
        }
    }

    /// Whoever struck an enemy down and still stands gets a part of life and stamina back. Hurt parts stay hurt.
    pub(crate) fn breathe(&mut self, rules: &Rules, breath: Event, events: &mut Vec<Event>) {
        let f = &mut self.fighters[breath.by];
        if f.alive {
            let whole = rules.life * 1000;
            let life = (f.life + whole * rules.breath.life_pct / 100).min(whole);
            events.push(Event { damage: (life - f.life) / 10, ..breath });
            f.life = life;
            f.stamina = (f.stamina + 1000 * rules.breath.stamina_pct).min(100_000);
        }
    }

    /// Did the one who was struck stay within reach of the blade, as they saw it? Only their own steps since the blow
    /// landed count, never how the blow itself shoved them.
    fn near(&self, rules: &Rules, b: &Blow) -> bool {
        let old = |step: u32| self.past.get(self.past.len().checked_sub(1 + self.step.checked_sub(step)? as usize)?);
        let Some(landed) = old(b.at) else { return true };
        let Some(mut body) = landed.get(b.on).copied() else { return true };
        // the blade met the body before it fell on in that step
        if let Some(before) = b.at.checked_sub(1).and_then(old).and_then(|then| then.get(b.on)) {
            (body.floor, body.sunk) = (before.floor, before.sunk)
        }
        for then in (b.at + 1..=self.step).filter_map(old) {
            let speed = then.get(b.on).map_or((0, 0), |f| (f.vx, f.vz));
            body.x += speed.0 / HZ;
            body.z += speed.1 / HZ;
        }
        // nobody strikes that far, and lengths beyond a few metres are too much for `closest`
        let there = |s: &&Fighter| [s.x - body.x, s.z - body.z, s.floor - body.floor].iter().all(|d| d.abs() < NEAR);
        (b.at.saturating_sub(2)..=b.at + 1).filter_map(|step| old(step)?.get(b.by)).filter(there).any(|striker| {
            let blade = striker.pose(rules);
            // whoever grabs on the run has them with the whole body
            let gap = (rules.mv.body_gap + rules.net.evade_gap) * MM;
            let has = b.stab && runs(rules, striker, closing(striker, &body));
            has && hyp(striker.x - body.x, striker.z - body.z) < gap
                || (0..7).any(|i| {
                    let (from, to, radius) = body.part(rules, i);
                    let (_, _, x, y) = closest(blade.hand, blade.tip, from, to);
                    (x - y).length() < (radius + rules.net.evade_gap) * MM
                })
        })
    }
}

/// What this strike would have hit if the other one had not held a guard. Lets the two run on without.
fn goes_on(
    rules: &Rules,
    place: &Around,
    before: &[Fighter],
    first: usize,
    input: &[Input],
    c: &Contact,
) -> Option<Contact> {
    let who = [c.by.min(c.on), c.by.max(c.on)];
    let (by, on) = if c.by < c.on { (0, 1) } else { (1, 0) };
    let mut fighters = who.map(|i| before[i]);
    let mut input = who.map(|i| input[i]);
    let mut pairs = Pairs { first, ..Pairs::default() };
    let place = &Around { reach: &|a, b| (place.reach)(who[a], who[b]), ..*place };
    input[on].buttons &= !(BRACE | POWER);
    fighters[on].guard = 0;
    while fighters[by].phase == SWING && fighters[by].spent == 0 {
        let mut contacts = vec![];
        step(rules, &mut fighters, &mut pairs, &input, None, place, &mut contacts);
        let hit = contacts.into_iter().find(|c| c.by == by && c.kind == Kind::Hit);
        if hit.is_some() {
            return hit;
        }
    }
    None
}
