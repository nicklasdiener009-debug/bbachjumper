use crate::state::{Away, Hour, Late, Raid, Team, LONGEST_AHEAD};
use crate::{Outcome, People, RaidId, Raids, Rules, Side};
use ff_api::{PlayerId, Refusal, TeamId};
use std::collections::{BTreeMap, BTreeSet};

/// The team of the player who signs up, as the world knows it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Asking {
    pub team: TeamId,
    pub stage: u32,
    pub played_hours: u32,
    pub active: u8,
}

/// A raid as the lobby matched it and both worlds confirmed it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Opening {
    pub raid: RaidId,
    pub team: TeamId,
    pub side: Side,
    pub hour: u32,
    /// Size of the raiding team.
    pub raiders: u8,
    pub stage: u32,
}

impl Raids {
    /// The server says when the next full hour begins. Repeating it corrects the start,
    /// until the first raid of that hour is open. The hour before must be over, see `tick`,
    /// or have passed without this world, because its server was down. Then its sign-ups are
    /// void.
    pub fn hour_ahead(&mut self, now: u64, hour: u32, starts: u64) -> Result<Vec<Outcome>, Refusal> {
        if starts <= now || starts - now > LONGEST_AHEAD || self.is_over(hour) {
            return Err(Refusal::Invalid {});
        }
        let mut out = Vec::new();
        match self.next {
            Some(next) if next.hour > hour || !self.opened.is_empty() => return Err(Refusal::Busy {}),
            Some(next) if next.hour == hour => {
                self.next = Some(Hour { starts, ..next });
                return Ok(out);
            }
            Some(next) => self.hour_is_over(next.hour, &mut out),
            None => {}
        }
        self.next = Some(Hour { hour, starts, closed: false });
        Ok(out)
    }

    /// The hour for which teams can sign up, or raids can open now, and the tick at which it
    /// starts.
    pub fn next_hour(&self) -> Option<(u32, u64)> {
        self.next.map(|n| (n.hour, n.starts))
    }

    /// No hour comes twice, also when somebody sets the clock back. A clock that was more than
    /// a day ahead was simply wrong: then the right hours count, or there would be no raid for
    /// as long as it was wrong.
    pub fn is_over(&self, hour: u32) -> bool {
        self.over.is_some_and(|over| hour <= over && over - hour <= 24)
    }

    /// The time in which a raid of this hour can open is over.
    fn hour_is_over(&mut self, hour: u32, out: &mut Vec<Outcome>) {
        for (id, team) in self.teams.iter_mut().filter(|(_, t)| !t.agreed.is_empty()) {
            team.agreed.clear();
            team.bound = false;
            if !self.raids.values().any(|r| r.team == *id) {
                out.push(Outcome::NoRaid { team: *id, hour });
            }
        }
        self.opened.clear();
        self.next = None;
        self.over = Some(hour);
    }

    /// One member agrees, once. Returns how many have agreed, and how many must. A team that is in
    /// a raid can't sign up for the hour right after it.
    pub fn sign_up(
        &mut self,
        rules: &Rules,
        now: u64,
        player: PlayerId,
        hour: u32,
        asking: Asking,
    ) -> Result<(u8, u8), Refusal> {
        let next = self.next.filter(|n| n.hour == hour).ok_or(Refusal::Invalid {})?;
        if next.closed || now.saturating_add(rules.sign_up_closes) > next.starts {
            return Err(Refusal::NotPossibleHere {});
        }
        if u64::from(asking.stage) < rules.first_stage || u64::from(asking.played_hours) < rules.first_played_hours {
            return Err(Refusal::NotUnlocked {});
        }
        if self.raids.values().any(|r| r.team == asking.team) {
            return Err(Refusal::Busy {});
        }
        if let Some(team) = self.teams.get(&asking.team) {
            if team.banned_until > hour || team.raided.count(hour) >= rules.suffered_per_day {
                return Err(Refusal::NotPossibleHere {});
            }
            if team.agreed.contains(&player) {
                return Err(Refusal::Busy {});
            }
        }
        let team = self.teams.entry(asking.team).or_default();
        team.agreed.insert(player);
        Ok((team.agreed.len().min(255) as u8, rules.quorum(asking.active)))
    }

    /// One member takes their own agreement back, until sign-up closes. The others' stay.
    /// Returns the hour and how many still agree to it.
    pub fn cancel_sign_up(
        &mut self,
        rules: &Rules,
        now: u64,
        player: PlayerId,
        team: TeamId,
    ) -> Result<(u32, u8), Refusal> {
        let next = self.next.ok_or(Refusal::NoSuchThing {})?;
        if next.closed || now.saturating_add(rules.sign_up_closes) > next.starts {
            return Err(Refusal::NotPossibleHere {});
        }
        let team = self.teams.get_mut(&team).ok_or(Refusal::NoSuchThing {})?;
        if !team.agreed.remove(&player) {
            return Err(Refusal::NoSuchThing {});
        }
        Ok((next.hour, team.agreed.len().min(255) as u8))
    }

    /// Who has agreed to the hour that is ahead.
    pub fn agreed(&self, team: TeamId) -> impl Iterator<Item = PlayerId> + '_ {
        self.teams.get(&team).into_iter().flat_map(|t| t.agreed.iter().copied())
    }

    /// Sign-up for the hour ahead is over.
    pub fn sign_up_closed(&self) -> bool {
        self.next.is_some_and(|n| n.closed)
    }

    /// The team is in a raid on this side now.
    pub fn is_on(&self, team: TeamId, side: Side) -> bool {
        self.raids.values().any(|r| r.team == team && r.side == side)
    }

    /// Enough agreed, sign-up is closed, and the hour in which a raid can open isn't over.
    pub fn is_bound(&self, team: TeamId) -> bool {
        self.teams.get(&team).is_some_and(|t| t.bound)
    }

    /// Raiders may be in this world and against this team right now.
    pub fn is_raided(&self, team: TeamId) -> bool {
        self.raids.values().any(|r| r.team == team && r.side == Side::Raided {})
    }

    pub fn is_raiding(&self, team: TeamId) -> bool {
        self.raids.values().any(|r| r.team == team && r.side == Side::Raiding {})
    }

    /// Every team about which something is remembered.
    pub fn teams(&self) -> impl Iterator<Item = TeamId> + '_ {
        self.teams.keys().copied()
    }

    /// The end of sign-up. Whoever agreed but left or went offline doesn't count.
    pub(crate) fn close_sign_up(&mut self, rules: &Rules, now: u64, people: &dyn People, out: &mut Vec<Outcome>) {
        let Some(next) = &mut self.next else { return };
        if now >= next.starts.saturating_add(rules.opens_within) {
            let hour = next.hour;
            self.hour_is_over(hour, out);
            return;
        }
        if next.closed || now.saturating_add(rules.sign_up_closes) <= next.starts {
            return;
        }
        next.closed = true;
        for (id, team) in self.teams.iter_mut().filter(|(_, t)| !t.agreed.is_empty()) {
            let there = team.agreed.iter().filter(|p| people.is_online(**p, *id)).count();
            team.bound = there >= usize::from(rules.quorum(people.active(*id)));
            if !team.bound {
                team.agreed.clear();
            }
            out.push(Outcome::SignUpClosed { team: *id, hour: next.hour, enough: team.bound });
        }
    }

    /// From signing up until the raid is over the team can't touch its key parts: no machine
    /// with a place for one is taken down, none is put in, taken out or swapped, and none is
    /// given away.
    pub fn parts_locked(&self, team: TeamId) -> bool {
        self.teams.get(&team).is_some_and(|t| !t.agreed.is_empty()) || self.raids.values().any(|r| r.team == team)
    }

    /// Both worlds confirmed. Repeating it is refused and changes nothing, also after the
    /// raid was called off.
    pub fn open(&mut self, rules: &Rules, now: u64, o: Opening, people: &dyn People) -> Result<(), Refusal> {
        let next = self.next.filter(|n| n.closed && n.hour == o.hour).ok_or(Refusal::Invalid {})?;
        if now < next.starts || now >= next.starts.saturating_add(rules.opens_within) {
            return Err(Refusal::Invalid {});
        }
        let twice = |r: &Raid| r.team == o.team && r.side == o.side;
        if self.opened.contains(&o.raid) || self.raids.contains_key(&o.raid) || self.raids.values().any(twice) {
            return Err(Refusal::Busy {});
        }
        let team = self.teams.get_mut(&o.team).filter(|t| t.bound).ok_or(Refusal::NotPossibleHere {})?;
        if o.side == (Side::Raided {}) && team.raided.count(o.hour) >= rules.suffered_per_day {
            return Err(Refusal::NotPossibleHere {});
        }
        team.unmatched = false;
        let active = people.active(o.team).max(1);
        let raid = Raid {
            team: o.team,
            side: o.side,
            hour: o.hour,
            ends: next.starts.saturating_add(rules.length),
            stage: o.stage.clamp(1, 5) as u8,
            active,
            needed: rules.quorum(active),
            present: 0,
            counted_to: now,
            skipped: 0,
            went: BTreeSet::new(),
            attacked: BTreeSet::new(),
            blows: BTreeMap::new(),
            beaten: BTreeMap::new(),
            rang: BTreeMap::new(),
            homed: false,
            shut: None,
            looted: BTreeMap::new(),
            dead: BTreeSet::new(),
            raiders: if o.side == (Side::Raided {}) { o.raiders } else { 0 },
            visitors: BTreeMap::new(),
            sacks: BTreeMap::new(),
            walls: BTreeMap::new(),
            broken: BTreeSet::new(),
            loose: None,
            may_lose: team.lost.count(o.hour) < rules.parts_per_day,
        };
        self.raids.insert(o.raid, raid);
        self.opened.insert(o.raid);
        Ok(())
    }

    /// The lobby found nobody. The first time in a row still counts as a raid hour, so
    /// that nobody is punished for it, and signing up at empty hours brings nothing more.
    pub fn no_raid(&mut self, rules: &Rules, team: TeamId, hour: u32) -> Result<(), Refusal> {
        self.next.filter(|n| n.closed && n.hour == hour).ok_or(Refusal::Invalid {})?;
        if self.raids.values().any(|r| r.team == team) {
            return Err(Refusal::Busy {});
        }
        let team = self.teams.get_mut(&team).filter(|t| t.bound).ok_or(Refusal::NotPossibleHere {})?;
        team.agreed.clear();
        team.bound = false;
        if !team.unmatched {
            team.unmatched = true;
            team.reward(rules, rules.leave_bonus_pct);
        }
        Ok(())
    }

    /// How fast machines of this tier run, in percent, thanks to going out on raids.
    pub fn speed_pct(&self, rules: &Rules, team: TeamId, tier: u8) -> u64 {
        let bonus = self.teams.get(&team).filter(|t| t.bonus_days > 0 && u64::from(tier) >= rules.leave_bonus_tier);
        100 + bonus.map_or(0, |t| t.bonus_pct.into())
    }

    /// The bonus of a team in percent, and for how many more days of play it lasts.
    pub fn bonus_left(&self, team: TeamId) -> Option<(u8, u8)> {
        self.teams.get(&team).filter(|t| t.bonus_days > 0).map(|t| (t.bonus_pct, t.bonus_days))
    }

    /// Bound teams wait for an opponent, their hour has begun and nobody has opened a raid.
    pub fn needs_match(&self, now: u64) -> Option<u32> {
        let next = self.next.filter(|n| n.closed && now >= n.starts && self.opened.is_empty())?;
        self.teams.values().any(|t| t.bound).then_some(next.hour)
    }

    pub fn bound_teams(&self) -> impl Iterator<Item = TeamId> + '_ {
        self.teams.iter().filter(|(_, t)| t.bound).map(|(id, _)| *id)
    }

    /// Whether this team can be raided in this hour, after what it suffered lately.
    pub fn can_be_raided(&self, rules: &Rules, team: TeamId, hour: u32) -> bool {
        self.teams.get(&team).is_none_or(|t| t.raided.count(hour) < rules.suffered_per_day)
    }

    /// The team played on one more day.
    pub fn day_played(&mut self, team_id: TeamId) {
        if let Some(team) = self.teams.get_mut(&team_id) {
            team.bonus_days = team.bonus_days.saturating_sub(1);
        }
        self.late.values_mut().filter(|l| l.team == team_id).for_each(|l| l.days = l.days.saturating_sub(1));
        self.late.retain(|_, l| l.days > 0);
    }

    /// Ends a raid for this side's team. `time` is false when it was called off: then it was
    /// as if there had been none.
    pub(crate) fn account(&mut self, rules: &Rules, id: RaidId, raid: &Raid, time: bool) -> bool {
        let raiding = raid.side == Side::Raiding {};
        let also_out = self.raids.values().any(|r| r.team == raid.team && r.side == Side::Raiding {});
        let Some(team) = self.teams.get_mut(&raid.team) else { return false };
        let counted = time && raid.present.saturating_add(raid.skipped) >= rules.present;
        if time && raiding {
            team.went_out = raid.hour;
        } else if time {
            team.raided.add(raid.hour);
        }
        if counted {
            // Who stayed at home the whole hour earns nothing, unless there was nobody to raid.
            if raiding {
                let (went, attacked) = (raid.went.clone(), raid.attacked.clone());
                let days = rules.leave_bonus_days.min(255) as u8;
                let all = Late { team: raid.team, active: raid.active, went, attacked, days };
                team.reward(rules, all.bonus(rules));
                // Whoever is still over there may have attacked, and nobody here knows yet.
                let open =
                    |(p, a): (&PlayerId, &Away)| a.raid == id && all.went.contains(p) && !all.attacked.contains(p);
                if days > 0 && self.away.iter().any(open) {
                    self.late.insert(id, all);
                }
            } else if !also_out && team.went_out != raid.hour {
                team.reward(rules, rules.leave_bonus_pct);
            }
        } else if time {
            let until = raid.hour.saturating_add(1).saturating_add(rules.absent_ban_hours.min(u32::MAX.into()) as u32);
            team.banned_until = team.banned_until.max(until);
        }
        counted
    }
}

impl Late {
    pub(crate) fn bonus(&self, rules: &Rules) -> u64 {
        rules.bonus(self.active, self.went.len() as u64, self.went.intersection(&self.attacked).count() as u64)
    }
}

impl Team {
    /// The bonus of a raid that was over `Rules::leave_bonus_days - days` played days ago turns out bigger.
    pub(crate) fn reward_late(&mut self, pct: u64, days: u8) {
        let pct = pct.min(255) as u8;
        if pct == 0 {
            return;
        }
        if pct > self.bonus_pct || self.bonus_days == 0 {
            (self.bonus_pct, self.bonus_days) = (pct, days);
        } else if pct == self.bonus_pct {
            self.bonus_days = self.bonus_days.max(days);
        }
    }

    /// A bonus of `before` per cent was given that should have been `after`.
    pub(crate) fn take_back(&mut self, before: u64, after: u64) {
        if u64::from(self.bonus_pct) == before.min(255) {
            self.bonus_pct = after.min(255) as u8;
            if self.bonus_pct == 0 {
                self.bonus_days = 0;
            }
        }
    }

    /// A smaller bonus never prolongs a bigger one.
    fn reward(&mut self, rules: &Rules, pct: u64) {
        let pct = pct.min(255) as u8;
        if pct > 0 && (pct >= self.bonus_pct || self.bonus_days == 0) {
            self.bonus_pct = pct;
            self.bonus_days = rules.leave_bonus_days.min(255) as u8;
        }
    }
}
