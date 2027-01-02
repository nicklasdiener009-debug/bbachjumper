//! An incident from its first act to its end.

use super::state::{Fitted, Harm};
use super::terms::FAR;
use super::{
    Act, Deed, Grace, Homes, Incident, IncidentId, Incidents, No, Place, Prize, Settled, Standing, Terms, WHOLE,
};
use ff_api::{EntityId, PlayerId, TeamId};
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

    /// The raid this home is making.
    pub fn backs(&self, team: TeamId) -> Option<(IncidentId, &Incident)> {
        self.running().find(|(_, i)| i.of == team)
    }

    /// Somebody has had their hands on the part of this machine, so its owners leave it where it is.
    pub fn is_held(&self, team: TeamId, machine: EntityId) -> bool {
        self.running.values().any(|i| i.on == team && i.pulled.contains(&machine))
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
        self.belongs(terms, now, homes, act)?;
        self.allowed(terms, now, homes, act).map(|_| ())
    }

    /// The incident this act belongs to, or `None` where it may begin one.
    fn belongs(&self, terms: &Terms, now: u64, homes: &impl Homes, act: &Act) -> Result<Option<IncidentId>, No> {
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
            return if i.on == act.on { Ok(Some(id)) } else { Err(No::Busy) };
        }
        if self.wants_peace(homes, act.of) {
            return Err(No::NotOpen);
        }
        if self.homes[&act.of].rests > now {
            return Err(No::Busy);
        }
        if self.is_attacked(act.of) {
            return Err(No::UnderAttack);
        }
        // What is not settled when the alert comes is called off.
        if homes.pause_in().is_some_and(|left| left < terms.length) {
            return Err(No::Pause);
        }
        if self.homes[&act.of].respite > now {
            return Err(No::OwnRespite);
        }
        if !self.can_be_raided(terms, now, homes, act) {
            return Err(No::Protected);
        }
        Ok(None)
    }

    fn can_be_raided(&self, terms: &Terms, now: u64, homes: &impl Homes, act: &Act) -> bool {
        let Some(home) = self.homes.get(&act.on).filter(|h| h.open) else { return false };
        if home.respite > now || homes.were_together(act.of, act.on) {
            return false;
        }
        // Who wants peace is spared new raids at once, also while a raid of their own still runs.
        if self.wants_peace(homes, act.on) {
            return false;
        }
        let stays_away = |h: &Harm| {
            let same = h.of == act.of || h.by.contains(&act.by);
            same && now < h.at + if h.real { terms.same } else { terms.again }
        };
        homes.owners(act.on).iter().any(|p| homes.is_here(*p)) && !home.harms.values().any(stays_away)
    }

    /// One part at most within the respite, and one that is on its way out counts.
    fn can_lose_part(&self, terms: &Terms, now: u64, team: TeamId) -> bool {
        let lost = self.homes.get(&team).and_then(|h| h.lost).is_some_and(|at| now < at + terms.respite);
        !lost && !self.running.values().any(|i| i.on == team && i.prize.is_some())
    }

    fn is_attacked(&self, team: TeamId) -> bool {
        self.running.values().any(|i| i.on == team)
    }

    /// The harm that this act does, and the part it is after.
    fn allowed(&self, terms: &Terms, now: u64, homes: &impl Homes, act: &Act) -> Result<(u32, Option<Fitted>), No> {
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
                let left = terms.breach.saturating_sub(used(|h| h.breach));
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
                if part.part.tier < terms.tier || !self.can_lose_part(terms, now, act.on) {
                    return Err(No::NotThis);
                }
                Ok((0, Some(part)))
            }
        }
    }

    /// Does it, and begins an incident if it is the first.
    pub fn act(&mut self, terms: &Terms, now: u64, homes: &impl Homes, act: &Act) -> Result<Done, No> {
        let found = self.belongs(terms, now, homes, act)?;
        let (harm, part) = self.allowed(terms, now, homes, act)?;
        let id = found.unwrap_or_else(|| self.begin(now, act));

        let (Some(i), Some(h)) =
            (self.running.get_mut(&id), self.homes.get_mut(&act.on).and_then(|h| h.harms.get_mut(&id)))
        else {
            return Err(No::Nothing);
        };
        h.by.insert(act.by);
        let mut settled = vec![];
        let before = h.breach / COUNTS;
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
        if h.broke {
            // From now on nobody else begins anything here. Who is at it already may go on.
            self.leave_alone(terms, now, act.on);
        }
        Ok(Done { harm, settled })
    }

    fn begin(&mut self, now: u64, act: &Act) -> IncidentId {
        self.last += 1;
        let id = IncidentId(self.last);
        let new = Incident {
            of: act.of,
            on: act.on,
            began: now,
            acted: now,
            grace: Grace::Unused {},
            prize: None,
            pulled: BTreeSet::new(),
        };
        self.running.insert(id, new);
        let harm = Harm { of: act.of, by: BTreeSet::new(), breach: 0, stop: 0, broke: false, real: false, at: now };
        self.homes.entry(act.on).or_default().harms.insert(id, harm);
        id
    }

    /// The carrier is over the border of the home and out of reach: the part is theirs, and the raid is over.
    pub fn escape(&mut self, terms: &Terms, now: u64, by: PlayerId) -> Result<Vec<Settled>, No> {
        let (id, prize) = self.carries(by).ok_or(No::Nothing)?;
        let Some(i) = self.running.get_mut(&id) else { return Err(No::Nothing) };
        let (of, on) = (i.of, i.on);
        i.prize = None;
        self.homes.entry(on).or_default().lost = Some(now);
        self.leave_alone(terms, now, on);
        let mut out = vec![Settled::Won { team: of, part: prize.part }];
        self.end(terms, now, id, &mut out);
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
        self.end(terms, now, id, &mut out);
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
        let (id, _) = self.backs(team).ok_or(No::Nothing)?;
        if !homes.owners(team).contains(&by) || !self.has_agreed(team, by) {
            return Err(No::Nothing);
        }
        let mut out = vec![];
        self.end(terms, now, id, &mut out);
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
                self.end(terms, now, *id, &mut out);
            }
        }
        for id in ids {
            self.look_for_raiders(terms, now, homes, id, &mut out);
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

    /// Somebody who agreed has to be there as long as their home raids.
    fn look_for_raiders(
        &mut self,
        terms: &Terms,
        now: u64,
        homes: &impl Homes,
        id: IncidentId,
        out: &mut Vec<Settled>,
    ) {
        let Some(i) = self.running.get(&id).filter(|_| now >= self.waking) else { return };
        let there = homes.owners(i.of).into_iter().any(|p| homes.is_here(p) && self.has_agreed(i.of, p));
        let grace = match i.grace {
            Grace::Unused {} if !there => Grace::Runs { until: now + terms.grace },
            Grace::Runs { until } if !there && now >= until => return self.end(terms, now, id, out),
            Grace::Runs { .. } if there => Grace::Used {},
            Grace::Used {} if !there => return self.end(terms, now, id, out),
            same => same,
        };
        if let Some(i) = self.running.get_mut(&id) {
            i.grace = grace;
        }
    }

    /// The raid is over: a part that is not out of reach goes back into its home.
    fn end(&mut self, terms: &Terms, now: u64, id: IncidentId, out: &mut Vec<Settled>) {
        let Some(i) = self.running.remove(&id) else { return };
        let on = i.on;
        // The raiders rest a while, so that nobody goes from one home straight to the next.
        self.homes.entry(i.of).or_default().rests = now + terms.rest;
        if let Some(p) = i.prize {
            out.push(Settled::Back { home: on, machine: p.machine, part: p.part });
        }
        let mut broke = false;
        if let Some(harm) = self.homes.get_mut(&on).and_then(|h| h.harms.get_mut(&id)) {
            harm.at = now;
            broke = harm.broke;
        }
        if broke {
            self.leave_alone(terms, now, on);
        }
        if !self.is_attacked(on) {
            out.push(Settled::Quiet { home: on });
        }
        out.push(Settled::Closed { incident: id });
    }

    fn leave_alone(&mut self, terms: &Terms, now: u64, team: TeamId) {
        let home = self.homes.entry(team).or_default();
        home.respite = home.respite.max(now + terms.respite);
    }

    /// Call it when an alert pauses raids, also one that came without the usual warning. Every part that is not out of
    /// reach goes back. Nothing runs afterwards.
    pub fn call_off(&mut self, terms: &Terms, now: u64, homes: &impl Homes) -> Vec<Settled> {
        let mut out = vec![];
        for id in self.running.keys().copied().collect::<Vec<_>>() {
            self.end(terms, now, id, &mut out);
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
            if i.prize.is_some_and(|p| !harm.real || !parts.insert(p.part.number) || !robbed.insert(i.on)) {
                return Err("a key part where it can't be");
            }
            let mut times = vec![i.began, i.acted];
            if let Grace::Runs { until } = i.grace {
                times.push(until);
            }
            if let Some(Prize { place: Place::Lies { until }, .. }) = i.prize {
                times.push(until);
            }
            if times.iter().any(|t| *t > latest) {
                return Err("an incident without an end");
            }
        }
        for home in self.homes.values() {
            let late = home.harms.values().any(|h| h.at > now) || home.lost.is_some_and(|at| at > now);
            if late || home.respite > latest || home.rests > latest {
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

fn lies(i: &Incident) -> bool {
    i.prize.is_some_and(|p| matches!(p.place, Place::Lies { .. }))
}
