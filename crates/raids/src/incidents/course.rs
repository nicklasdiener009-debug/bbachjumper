//! An incident from its first act to its end.

use super::state::{Fitted, Harm};
use super::terms::FAR;
use super::{
    Act, Deed, Grace, Homes, Incident, IncidentId, Incidents, No, Phase, Place, Prize, Settled, Stake, Standing, Terms,
    WHOLE,
};
use ff_api::{EntityId, PlayerId, TeamId};
use std::cmp::Reverse;
use std::collections::BTreeSet;

/// Blows keep an incident going only with each further tenth of an opening.
const COUNTS: u32 = WHOLE / 10;
/// Far more than any home takes. Above this a save is damaged.
const ABSURD: u32 = 1000 * WHOLE;

/// What came of an act. `harm` is what the wall or line really takes: the home may hold against part of it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Done {
    pub harm: u32,
    pub settled: Vec<Settled>,
}

impl Incidents {
    pub fn running(&self) -> impl Iterator<Item = (IncidentId, &Incident)> + '_ {
        self.running.iter().map(|(id, i)| (*id, i))
    }

    pub fn standing(&self, team: TeamId) -> Option<&Standing> {
        self.homes.get(&team)
    }

    /// The incident this home stands for.
    pub fn backs(&self, team: TeamId) -> Option<(IncidentId, &Incident)> {
        self.running().find(|(_, i)| i.of == team)
    }

    /// The part of this machine is at stake or somebody has their hands on it, so its owners leave it where it is.
    pub fn is_held(&self, team: TeamId, machine: EntityId) -> bool {
        self.running.values().any(|i| {
            let pledged = i.of == team && i.stake.is_some_and(|s| s.machine == machine);
            pledged || i.on == team && i.phase == Phase::Out {} && i.pulled.contains(&machine)
        })
    }

    /// Took part in something that is not settled yet, so this player can't change teams.
    pub fn is_bound(&self, player: PlayerId) -> bool {
        self.running().any(|(id, i)| self.harm_of(id, i).is_some_and(|h| h.by.contains(&player)))
    }

    pub fn carries(&self, player: PlayerId) -> Option<(IncidentId, Prize)> {
        let carried = |p: &Prize| p.place == Place::Carried { by: player };
        self.running().find_map(|(id, i)| Some((id, i.prize.filter(carried)?)))
    }

    /// Whether this act would count. The world asks before it shows anything, and [`Self::act`] asks again.
    pub fn may(&self, terms: &Terms, now: u64, homes: &impl Homes, act: &Act) -> Result<(), No> {
        let (found, stake) = self.backing(terms, now, homes, act)?;
        let stake = found.map_or(stake, |id| self.running[&id].stake);
        self.allowed(terms, now, homes, act, stake).map(|_| ())
    }

    /// The incident this act belongs to, or what is at stake in a new one.
    fn backing(
        &self,
        terms: &Terms,
        now: u64,
        homes: &impl Homes,
        act: &Act,
    ) -> Result<(Option<IncidentId>, Option<Stake>), No> {
        if !act.small {
            return Err(No::TooTall);
        }
        if homes.is_private() {
            return Err(No::Private);
        }
        if act.of == act.on || !homes.owners(act.of).contains(&act.by) || !homes.is_here(act.by) {
            return Err(No::Nothing);
        }
        if !self.is_open(act.of) || !self.has_agreed(act.of, act.by) {
            return Err(No::NotOpen);
        }
        if let Some((id, i)) = self.backs(act.of) {
            let goes_on = i.on == act.on && i.phase == Phase::Out {};
            return if goes_on { Ok((Some(id), None)) } else { Err(No::Busy) };
        }
        if self.wants_peace(homes, act.of) {
            return Err(No::NotOpen);
        }
        // Whoever was really harmed may answer for it with nothing more at stake: they have paid already.
        let answers = self.may_answer(act.of, act.on);
        // And no attack of others at their home keeps them from it.
        if !answers && self.is_attacked(act.of) {
            return Err(No::UnderAttack);
        }
        // Who owes an answer can be raided until the alert is there. What is not settled by then is called off.
        let needs = if self.backs(act.on).is_some() { 1 } else { terms.settles_within() };
        if homes.pause_in().is_some_and(|left| left < needs) {
            return Err(No::Pause);
        }
        let stake = if answers {
            None
        } else if self.homes[&act.of].respite > now {
            return Err(No::OwnRespite);
        } else {
            Some(self.stake(terms, now, homes, act.of).ok_or(No::NothingAtStake)?)
        };
        if !self.can_be_raided(terms, now, homes, act, answers) {
            return Err(No::Protected);
        }
        Ok((None, stake))
    }

    fn can_be_raided(&self, terms: &Terms, now: u64, homes: &impl Homes, act: &Act, answers: bool) -> bool {
        let Some(home) = self.homes.get(&act.on).filter(|h| h.open) else { return false };
        // What others did to the raiders' home keeps nobody from answering whom it has really harmed.
        if !answers && (home.respite > now || homes.were_together(act.of, act.on)) {
            return false;
        }
        // Who wants peace is spared new raids, unless their own raid is still to be answered for.
        let owes = self.backs(act.on);
        if owes.is_none() && self.wants_peace(homes, act.on) || owes.is_some_and(|(_, i)| has_left(i)) {
            return false;
        }
        let stays_away = |h: &Harm| {
            let same = h.of == act.of || h.by.contains(&act.by);
            same && now < h.at + if h.real { terms.same } else { terms.again }
        };
        // An answer is open to whoever did something here before that raid, but only once.
        let raid = owes.map(|(id, _)| id);
        let kept_away = home.harms.iter().any(|(id, h)| !(answers && Some(*id) < raid) && stays_away(h));
        homes.owners(act.on).iter().any(|p| homes.is_here(*p)) && !kept_away
    }

    fn may_answer(&self, of: TeamId, on: TeamId) -> bool {
        self.running().any(|(id, i)| {
            let open = matches!(i.phase, Phase::Answer { .. }) && !i.answered && i.stake.is_some();
            i.of == on && i.on == of && open && self.harm_of(id, i).is_some_and(|h| h.real)
        })
    }

    /// The best part of a working machine: nobody risks a small one for a great one.
    fn stake(&self, terms: &Terms, now: u64, homes: &impl Homes, team: TeamId) -> Option<Stake> {
        if !self.can_lose_part(terms, now, team) {
            return None;
        }
        let fitted = homes.fitted(team).into_iter().filter(|f| f.works && f.part.tier >= terms.tier);
        let best = fitted.max_by_key(|f| (f.part.tier, Reverse(f.part.number)))?;
        Some(Stake { machine: best.machine, part: best.part })
    }

    /// One part at most within the respite, and one that is on its way out counts.
    fn can_lose_part(&self, terms: &Terms, now: u64, team: TeamId) -> bool {
        let lost = self.homes.get(&team).and_then(|h| h.lost).is_some_and(|at| now < at + terms.respite);
        !lost && !self.running.values().any(|i| i.on == team && i.prize.is_some())
    }

    fn is_attacked(&self, team: TeamId) -> bool {
        self.running.values().any(|i| i.on == team && i.phase == Phase::Out {})
    }

    /// The harm that this act does, and the part it is after.
    fn allowed(
        &self,
        terms: &Terms,
        now: u64,
        homes: &impl Homes,
        act: &Act,
        stake: Option<Stake>,
    ) -> Result<(u32, Option<Fitted>), No> {
        // Scratches that came to nothing don't count afterwards, or friends could make a home hard with them.
        let used = |which: fn(&Harm) -> u32| -> u32 {
            let harms = self.homes.get(&act.on).into_iter().flat_map(|h| &h.harms);
            let counts =
                |(id, h): &(&IncidentId, &Harm)| self.running.contains_key(id) || h.real && now < h.at + terms.respite;
            harms.filter(counts).fold(0, |sum, (_, h)| sum.saturating_add(which(h)))
        };
        match act.what {
            Deed::Breach { harm: 0, .. } | Deed::Stop { harm: 0 } => Err(No::Nothing),
            Deed::Breach { harm, opens } => {
                let mut left = terms.breach.saturating_sub(used(|h| h.breach));
                if stake.is_none() {
                    // An answer. Whatever others broke there, one opening is left for those who were robbed.
                    let own = self.backs(act.of).and_then(|(id, i)| self.harm_of(id, i)).map_or(0, |h| h.breach);
                    left = left.max(WHOLE.saturating_sub(own));
                }
                if left == 0 || opens && harm > left {
                    return Err(No::Holds);
                }
                Ok((harm.min(left), None))
            }
            Deed::Stop { harm } => {
                let left = terms.stop.saturating_sub(used(|h| h.stop));
                if harm > left {
                    return Err(No::Holds);
                }
                Ok((harm, None))
            }
            Deed::Pull { machine } | Deed::Take { machine } => {
                let part = homes.fitted(act.on).into_iter().find(|f| f.machine == machine).ok_or(No::NotThis)?;
                // While that home stands for a raid of its own, only what it has at stake can be taken.
                let pledged = self.backs(act.on).and_then(|(_, i)| i.stake);
                let other = pledged.is_some_and(|s| (s.machine, s.part.number) != (machine, part.part.number));
                if other || part.part.tier < terms.tier || !self.can_lose_part(terms, now, act.on) {
                    return Err(No::NotThis);
                }
                if stake.is_some_and(|s| s.part.tier < part.part.tier) {
                    return Err(No::StakeTooSmall);
                }
                Ok((0, Some(part)))
            }
        }
    }

    /// Does it, and begins an incident if it is the first.
    pub fn act(&mut self, terms: &Terms, now: u64, homes: &impl Homes, act: &Act) -> Result<Done, No> {
        let (found, stake) = self.backing(terms, now, homes, act)?;
        let stake = found.map_or(stake, |id| self.running[&id].stake);
        let (harm, part) = self.allowed(terms, now, homes, act, stake)?;
        let id = found.unwrap_or_else(|| self.begin(now, act, stake));

        let (Some(i), Some(h)) =
            (self.running.get_mut(&id), self.homes.get_mut(&act.on).and_then(|h| h.harms.get_mut(&id)))
        else {
            return Err(No::Nothing);
        };
        h.by.insert(act.by);
        let mut settled = vec![];
        let (before, was_real) = (h.breach / COUNTS, h.real);
        match act.what {
            Deed::Breach { opens, .. } => {
                h.breach += harm;
                // As much harm as a whole opening is one, also when it is spread over many walls.
                h.broke |= opens || h.breach >= WHOLE;
            }
            Deed::Stop { .. } => {
                h.stop += harm;
                h.broke = true;
            }
            Deed::Pull { .. } | Deed::Take { .. } => {}
        }
        let mut counts = h.broke && !matches!(act.what, Deed::Breach { opens: false, .. } | Deed::Pull { .. });
        counts |= h.breach / COUNTS > before;
        if let Some(Fitted { machine, part, .. }) = part {
            counts |= i.pulled.insert(machine);
            if matches!(act.what, Deed::Take { .. }) {
                counts = true;
                h.real = true;
                i.prize = Some(Prize { machine, part, place: Place::Carried { by: act.by } });
                settled.push(Settled::Taken { incident: id, by: act.by, home: act.on, machine, part });
            }
        }
        h.real |= h.broke;
        if counts {
            i.acted = now.max(i.acted);
        }
        if harm > 0 || h.real {
            h.at = now;
        }
        let (broke, real) = (h.broke, h.real);
        if broke {
            // From now on nobody else begins anything here. Who is at it already may go on.
            self.leave_alone(terms, now, act.on);
        }
        // A break-in by others ends nothing early, or a friend could stage one.
        let answers = self.backs(act.on).is_some_and(|(_, i)| i.on == act.of);
        if real && !was_real && answers {
            self.answer_for(terms, now, act.on, &mut settled);
        }
        Ok(Done { harm, settled })
    }

    fn begin(&mut self, now: u64, act: &Act, stake: Option<Stake>) -> IncidentId {
        self.last += 1;
        let id = IncidentId(self.last);
        let new = Incident {
            of: act.of,
            on: act.on,
            began: now,
            acted: now,
            phase: Phase::Out {},
            grace: Grace::Unused {},
            stake,
            prize: None,
            answered: false,
            pulled: BTreeSet::new(),
        };
        self.running.insert(id, new);
        let harm = Harm { of: act.of, by: BTreeSet::new(), breach: 0, stop: 0, broke: false, real: false, at: now };
        self.homes.entry(act.on).or_default().harms.insert(id, harm);
        id
    }

    /// This home has answered for its own raid: what its raiders still hold goes back, and they owe nothing more.
    fn answer_for(&mut self, terms: &Terms, now: u64, team: TeamId, out: &mut Vec<Settled>) {
        let Some((id, _)) = self.backs(team).filter(|(_, i)| !i.answered) else { return };
        self.end_out(terms, now, id, out);
        if let Some(i) = self.running.get_mut(&id) {
            i.answered = true;
            if let Phase::Answer { until } = &mut i.phase {
                *until = now.min(*until);
            }
        }
    }

    /// The carrier is over the border of the home and out of reach.
    pub fn escape(&mut self, terms: &Terms, now: u64, by: PlayerId) -> Result<Vec<Settled>, No> {
        let (id, prize) = self.carries(by).ok_or(No::Nothing)?;
        self.place(id, Place::Kept {});
        let mut out = vec![Settled::Kept { incident: id, part: prize.part }];
        self.end_out(terms, now, id, &mut out);
        Ok(out)
    }

    /// The carrier lets go, falls, or loses the line.
    pub fn drop_part(&mut self, terms: &Terms, now: u64, by: PlayerId) -> Result<Vec<Settled>, No> {
        let (id, prize) = self.carries(by).ok_or(No::Nothing)?;
        self.place(id, Place::Lies { until: now + terms.lies });
        Ok(vec![Settled::Fell { incident: id, by, part: prize.part }])
    }

    /// Only who stands for it with the same home takes it up again, so nobody passes a prize on to a friend.
    pub fn pick_up(&mut self, homes: &impl Homes, id: IncidentId, by: PlayerId, small: bool) -> Result<(), No> {
        let i = self.running.get(&id).filter(|i| lies(i)).ok_or(No::Nothing)?;
        if !small {
            return Err(No::TooTall);
        }
        let (of, on) = (i.of, i.on);
        if !homes.owners(of).contains(&by) || !homes.is_here(by) || self.carries(by).is_some() {
            return Err(No::Nothing);
        }
        if !self.has_agreed(of, by) {
            return Err(No::NotOpen);
        }
        if let Some(harm) = self.homes.get_mut(&on).and_then(|h| h.harms.get_mut(&id)) {
            harm.by.insert(by);
        }
        self.place(id, Place::Carried { by });
        Ok(())
    }

    /// One of the raided home has the part that lay there. With that the raid is over.
    pub fn recover(&mut self, terms: &Terms, now: u64, id: IncidentId, team: TeamId) -> Result<Vec<Settled>, No> {
        self.running.get(&id).filter(|i| lies(i) && i.on == team).ok_or(No::Nothing)?;
        let mut out = vec![];
        self.end_out(terms, now, id, &mut out);
        Ok(out)
    }

    /// An owner of the raiders' home gives up for all of them. The world allows it to nobody who is in a fight.
    pub fn give_up(
        &mut self,
        terms: &Terms,
        now: u64,
        homes: &impl Homes,
        team: TeamId,
        by: PlayerId,
    ) -> Result<Vec<Settled>, No> {
        let (id, i) = self.backs(team).ok_or(No::Nothing)?;
        if i.answered || has_left(i) || !homes.owners(team).contains(&by) || !self.has_agreed(team, by) {
            return Err(No::Nothing);
        }
        let mut out = vec![];
        self.leave(terms, now, id, &mut out);
        self.settle(terms, now, homes, id, &mut out);
        Ok(out)
    }

    /// Once every tick, after the acts.
    pub fn tick(&mut self, terms: &Terms, now: u64, homes: &impl Homes) -> Vec<Settled> {
        let mut out = vec![];
        let ids: Vec<IncidentId> = self.running.keys().copied().collect();
        // Who carries a part and is gone has lost it. The world says so itself when a line breaks, but after a restart
        // somebody may never have come back.
        let carriers = self.running.values().filter_map(|i| match i.prize?.place {
            Place::Carried { by } if now >= self.waking && !homes.is_here(by) => Some(by),
            _ => None,
        });
        for by in carriers.collect::<Vec<_>>() {
            out.extend(self.drop_part(terms, now, by).unwrap_or_default());
        }
        for id in &ids {
            let Some(i) = self.running.get(id) else { continue };
            let over = match i.prize.map(|p| p.place) {
                Some(Place::Lies { until }) => now >= until,
                Some(_) => false,
                None => now >= i.acted + terms.idle,
            };
            if over || now >= i.began + terms.length {
                self.end_out(terms, now, *id, &mut out);
            }
        }
        // Before anything is settled: who is gone when the time runs out has left.
        for id in &ids {
            self.look_for_raiders(terms, now, homes, *id, &mut out);
        }
        for id in ids {
            self.settle(terms, now, homes, id, &mut out);
        }
        let (respite, same) = (terms.respite, terms.same);
        for (team, home) in &mut self.homes {
            let running = &self.running;
            home.harms.retain(|id, h| running.get(id).is_some_and(|i| i.on == *team) || now < h.at + respite.max(same));
        }
        self.forget_who_left(homes);
        out.extend(self.make_peace(homes));
        out
    }

    /// Somebody who agreed has to be there as long as their home stands for a raid.
    fn look_for_raiders(
        &mut self,
        terms: &Terms,
        now: u64,
        homes: &impl Homes,
        id: IncidentId,
        out: &mut Vec<Settled>,
    ) {
        let Some(i) = self.running.get(&id).filter(|i| !i.answered && !has_left(i)) else { return };
        // After the time to answer it only waits for an attack that still runs. Nobody has to be there for that.
        if now < self.waking || matches!(i.phase, Phase::Answer { until } if now > until) {
            return;
        }
        let there = homes.owners(i.of).into_iter().any(|p| homes.is_here(p) && self.has_agreed(i.of, p));
        let grace = match i.grace {
            Grace::Unused {} if !there => Grace::Runs { until: until_answer(i, now + terms.grace) },
            Grace::Runs { until } if !there && now >= until => return self.leave(terms, now, id, out),
            Grace::Runs { .. } if there => Grace::Used {},
            Grace::Used {} if !there => return self.leave(terms, now, id, out),
            same => same,
        };
        if let Some(i) = self.running.get_mut(&id) {
            i.grace = grace;
        }
    }

    /// Nothing more is done to the raided home. What is not out of reach goes back. Without real harm that was all.
    fn end_out(&mut self, terms: &Terms, now: u64, id: IncidentId, out: &mut Vec<Settled>) {
        let Some(i) = self.running.get_mut(&id).filter(|i| i.phase == Phase::Out {}) else { return };
        let on = i.on;
        if let Some(p) = i.prize.take_if(|p| p.place != Place::Kept {}) {
            out.push(Settled::Back { home: on, machine: p.machine, part: p.part });
        }
        let until = if i.stake.is_some() { now + terms.answer } else { now };
        i.phase = Phase::Answer { until };
        if let Grace::Runs { until: grace } = &mut i.grace {
            *grace = until.min(*grace);
        }
        let kept = i.prize.is_some();
        let (mut broke, mut real) = (false, false);
        if let Some(harm) = self.homes.get_mut(&on).and_then(|h| h.harms.get_mut(&id)) {
            harm.at = now;
            (broke, real) = (harm.broke, harm.real);
        }
        if broke || kept {
            self.leave_alone(terms, now, on);
        }
        if !self.is_attacked(on) {
            out.push(Settled::Quiet { home: on });
        }
        if !real {
            self.close(id, out);
        }
    }

    fn leave_alone(&mut self, terms: &Terms, now: u64, team: TeamId) {
        let home = self.homes.entry(team).or_default();
        home.respite = home.respite.max(now + terms.respite);
    }

    /// The raiders gave up or are gone: whatever they have goes back.
    fn leave(&mut self, terms: &Terms, now: u64, id: IncidentId, out: &mut Vec<Settled>) {
        self.take_back(id, out);
        self.end_out(terms, now, id, out);
        if let Some(i) = self.running.get_mut(&id) {
            i.phase = Phase::Left { since: now };
        }
    }

    fn take_back(&mut self, id: IncidentId, out: &mut Vec<Settled>) {
        let Some(i) = self.running.get_mut(&id) else { return };
        if let Some(p) = i.prize.take() {
            out.push(Settled::Back { home: i.on, machine: p.machine, part: p.part });
        }
    }

    /// Ends it if it is due. An attack on the raiders' home that had begun before is waited for: one that did real harm,
    /// and if a forfeit is pending any, because it may still clear that. Scratches keep nobody's home open longer.
    fn settle(&mut self, terms: &Terms, now: u64, homes: &impl Homes, id: IncidentId, out: &mut Vec<Settled>) {
        let Some(i) = self.running.get(&id) else { return };
        let closes = match i.phase {
            Phase::Out {} => return,
            Phase::Answer { until } if now < until => return,
            Phase::Answer { until: at } | Phase::Left { since: at } => at,
        };
        // A stake that is on its way out may still come back, and is forfeited then.
        let taken = self.running.values().any(|j| j.on == i.of && j.prize.is_some());
        let weighs = |id, j: &Incident| has_left(i) || self.harm_of(id, j).is_some_and(|h| h.real);
        let under_way = |(id, j): (IncidentId, &Incident)| {
            j.on == i.of && j.phase == Phase::Out {} && j.began <= closes && weighs(id, j)
        };
        if !self.running().any(under_way) && !(has_left(i) && taken) {
            self.finish(terms, now, homes, id, out);
        }
    }

    fn finish(&mut self, terms: &Terms, now: u64, homes: &impl Homes, id: IncidentId, out: &mut Vec<Settled>) {
        let Some(i) = self.running.get_mut(&id) else { return };
        let (of, on, owes) = (i.of, i.on, has_left(i) && !i.answered);
        if let Some(prize) = i.prize.take() {
            out.push(Settled::Won { team: of, part: prize.part });
            self.homes.entry(on).or_default().lost = Some(now);
            let was_at_stake = |s: Stake| s.part.number == prize.part.number;
            let paid = self.backs(on).is_some_and(|(_, i)| i.stake.is_some_and(was_at_stake));
            if paid && !homes.were_together(of, on) {
                self.answer_for(terms, now, on, out);
            }
        }
        if let Some(stake) = self.running[&id].stake.filter(|_| owes) {
            let sits = |f: &Fitted| f.machine == stake.machine && f.part.number == stake.part.number;
            // The world may still have to put it back, in this very step.
            let back = Settled::Back { home: of, machine: stake.machine, part: stake.part };
            if (homes.fitted(of).iter().any(sits) || out.contains(&back)) && self.can_lose_part(terms, now, of) {
                let harm = self.homes.get(&on).and_then(|h| h.harms.get(&id)).map_or(0, |h| h.breach + h.stop);
                let worth = harm.min(terms.worth(stake.part.tier));
                out.push(Settled::Forfeit { home: of, machine: stake.machine, part: stake.part, to: on, worth });
                self.homes.entry(of).or_default().lost = Some(now);
            }
        }
        self.close(id, out);
    }

    fn close(&mut self, id: IncidentId, out: &mut Vec<Settled>) {
        self.running.remove(&id);
        out.push(Settled::Closed { incident: id });
    }

    /// Call it when an alert pauses raids, also one that came without the usual warning. Nobody can answer any more, so
    /// every prize that is not settled goes back and no stake is forfeited. Only who has answered for it, or owes no
    /// answer, keeps what they won. Nothing runs afterwards.
    pub fn call_off(&mut self, terms: &Terms, now: u64, homes: &impl Homes) -> Vec<Settled> {
        let mut out = vec![];
        for id in self.running.keys().copied().collect::<Vec<_>>() {
            self.end_out(terms, now, id, &mut out);
            if self.running.get(&id).is_some_and(|i| !i.answered && i.stake.is_some()) {
                self.take_back(id, &mut out);
                self.close(id, &mut out);
            }
        }
        for id in self.running.keys().copied().collect::<Vec<_>>() {
            self.finish(terms, now, homes, id, &mut out);
        }
        out.extend(self.make_peace(homes));
        out
    }

    /// Call it when the server starts again. The ticks stood still meanwhile, and the players need a while to come
    /// back: all that runs out does so later, and nobody counts as gone before that. A server that stops again in that
    /// while only gets what is missing of it, so stopping over and over moves nothing far away.
    pub fn server_is_back(&mut self, terms: &Terms, now: u64) {
        let until = now + terms.back;
        let more = until.saturating_sub(self.waking.max(now));
        self.waking = until;
        for i in self.running.values_mut() {
            i.began += more;
            i.acted += more;
            match &mut i.phase {
                Phase::Answer { until: at } | Phase::Left { since: at } => *at += more,
                Phase::Out {} => {}
            }
            if let Grace::Runs { until } = &mut i.grace {
                *until += more;
            }
            if let Some(Prize { place: Place::Lies { until }, .. }) = &mut i.prize {
                *until += more;
            }
        }
    }

    fn place(&mut self, id: IncidentId, place: Place) {
        if let Some(prize) = self.running.get_mut(&id).and_then(|i| i.prize.as_mut()) {
            prize.place = place;
        }
    }

    fn harm_of(&self, id: IncidentId, i: &Incident) -> Option<&Harm> {
        self.homes.get(&i.on)?.harms.get(&id)
    }

    /// What a save has to fulfil. `Err` says what is wrong.
    pub fn check(&self, now: u64) -> Result<(), &'static str> {
        let latest = now.saturating_add(FAR);
        if self.last > u64::MAX / 2 || self.waking > latest {
            return Err("a number that can't be");
        }
        let (mut backing, mut parts, mut robbed) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for (id, i) in self.running() {
            let harm = self.harm_of(id, i).ok_or("an incident without its harm")?;
            if id.0 == 0 || id.0 > self.last || i.of == i.on || harm.of != i.of || !backing.insert(i.of) {
                return Err("an incident that can't be");
            }
            let prize = i.prize.map(|p| p.place);
            let fits = match i.phase {
                Phase::Out {} => prize != Some(Place::Kept {}),
                Phase::Answer { .. } => matches!(prize, None | Some(Place::Kept {})) && harm.real,
                Phase::Left { .. } => prize.is_none() && harm.real,
            };
            if !fits || i.prize.is_some_and(|p| !harm.real || !parts.insert(p.part.number) || !robbed.insert(i.on)) {
                return Err("a key part where it can't be");
            }
            let mut times = vec![i.began, i.acted];
            match i.phase {
                Phase::Answer { until: at } | Phase::Left { since: at } => times.push(at),
                Phase::Out {} => {}
            }
            if let Grace::Runs { until } = i.grace {
                times.push(until);
            }
            if let Some(Place::Lies { until }) = prize {
                times.push(until);
            }
            if times.iter().any(|t| *t > latest) {
                return Err("an incident without an end");
            }
        }
        for home in self.homes.values() {
            let late = home.harms.values().any(|h| h.at > now) || home.lost.is_some_and(|at| at > now);
            if late || home.respite > latest {
                return Err("harm in the future");
            }
            if home.harms.values().any(|h| h.breach > ABSURD || h.stop > ABSURD) {
                return Err("more harm than there is");
            }
            if home.harms.keys().any(|id| id.0 > self.last) {
                return Err("harm of no incident");
            }
        }
        Ok(())
    }
}

fn has_left(i: &Incident) -> bool {
    matches!(i.phase, Phase::Left { .. })
}

fn lies(i: &Incident) -> bool {
    i.prize.is_some_and(|p| matches!(p.place, Place::Lies { .. }))
}

fn until_answer(i: &Incident, at: u64) -> u64 {
    match i.phase {
        Phase::Answer { until } => until.min(at),
        _ => at,
    }
}
