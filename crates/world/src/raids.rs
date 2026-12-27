//! The raid hours of the teams in this world. `ff-raids` says who may do what and when;
//! here its questions are answered and its outcomes carried out.
//!
//! Teams sign up, are bound, get their raid opened and closed by the server, and earn what
//! it brings. Raids between teams of this world are in `raiders.rs`. Nobody goes through a
//! portal yet: that needs the trips between worlds.

use crate::commands::Who;
use crate::raiders::OWN_RAIDS;
use crate::raiders::{part_in, Raiders};
use crate::{LoadError, World};
use ff_api::{Audience, EntityId, Event, PlayerId, RaidSide, Refusal, SiteId, TeamId};
use ff_base::{Bad, Pos, Reader, Wire, TICKS_PER_SECOND};
use ff_content::Content;
use ff_players::Players;
use ff_raids::{Asking, Opening, Outcome, People, RaidId, Raids, Rules, Side, Walls};
use std::collections::{BTreeMap, BTreeSet};

const HOUR: u64 = 3600 * TICKS_PER_SECOND;
const DAY: u64 = 24 * HOUR;

#[derive(Clone)]
pub(crate) struct RaidHours {
    pub(crate) rules: Rules,
    pub(crate) raids: Raids,
    pub(crate) raiders: Raiders,
    pub(crate) seen: Seen,
    /// Ticks in which at least one of the team was here.
    played: BTreeMap<TeamId, u64>,
    /// Teams that have played since the day of this world began.
    today: BTreeSet<TeamId>,
    /// Where a key part lies, by the raid of the raided team.
    pub(crate) lying: BTreeMap<u64, Pos>,
    /// What the wall stores owe and how hungry their walls are.
    pub(crate) walls: Walls,
    /// Machines that hold a hollow heart where their key part belongs. Nothing about this
    /// ever goes to a client: to all of them it is a switched-off machine with its part.
    pub(crate) decoys: BTreeSet<EntityId>,
}

/// The tick at which each player was last seen, looked at every second.
type Seen = BTreeMap<PlayerId, u64>;

struct Here<'a> {
    players: &'a Players,
    seen: &'a Seen,
    /// Whoever was seen at this tick or later still belongs to the active ones.
    since: u64,
    /// Who is in another world on a raid. They are not here, but nobody misses them.
    out: BTreeSet<PlayerId>,
}

impl<'a> Here<'a> {
    fn new(players: &'a Players, seen: &'a Seen, since: u64, raids: &Raids) -> Self {
        // Not whoever lost the line on a raid inside this world: their body still stands there.
        let gone = |player: &PlayerId| players.get(*player).is_some_and(|p| p.put_away);
        Self { players, seen, since, out: raids.all_away().filter(gone).collect() }
    }
    fn count(&self, team: TeamId, which: impl Fn(PlayerId, bool) -> bool) -> u8 {
        let all = self.players.all().filter(|(id, p)| p.team == team && which(*id, p.here));
        all.count().min(255) as u8
    }
}

impl People for Here<'_> {
    fn active(&self, team: TeamId) -> u8 {
        self.count(team, |id, here| here || self.seen.get(&id).is_some_and(|at| *at >= self.since))
    }
    fn online(&self, team: TeamId) -> u8 {
        self.count(team, |id, here| here || self.out.contains(&id))
    }
    fn is_online(&self, player: PlayerId, team: TeamId) -> bool {
        self.players.get(player).is_some_and(|p| (p.here || self.out.contains(&player)) && p.team == team)
    }
}

impl RaidHours {
    /// Ticks in which at least one of this team was here.
    pub fn played_by(&self, team: TeamId) -> u64 {
        self.played.get(&team).copied().unwrap_or(0)
    }

    pub fn new(content: &Content) -> Result<Self, LoadError> {
        Ok(Self {
            rules: Rules::read(content).map_err(|id| format!("balance: {id} is missing or makes no sense"))?,
            raids: Raids::new(),
            raiders: Raiders::default(),
            seen: Seen::new(),
            played: BTreeMap::new(),
            today: BTreeSet::new(),
            lying: BTreeMap::new(),
            walls: Walls::new(),
            decoys: BTreeSet::new(),
        })
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        self.raids.write(out);
        self.raiders.put(out);
        self.seen.put(out);
        self.played.put(out);
        self.today.put(out);
        self.lying.put(out);
        self.walls.write(out);
        self.decoys.put(out);
    }

    /// What `write` gave, with the rules of this new one.
    pub fn read(self, now: u64, r: &mut Reader) -> Result<Self, Bad> {
        let raids = Raids::read(now, r)?;
        let raiders = Wire::get(r)?;
        let read = Self { raids, raiders, seen: Wire::get(r)?, played: Wire::get(r)?, today: Wire::get(r)?, ..self };
        let read = Self { lying: Wire::get(r)?, ..read };
        let read = Self { walls: Walls::read(r)?, ..read };
        let read = Self { decoys: Wire::get(r)?, ..read };
        let possible = read.seen.values().chain(read.played.values()).all(|t| *t <= now);
        possible.then_some(read).ok_or(Bad::Value)
    }

    /// The rules, the raids and who is here, to ask one thing of them.
    fn ask<'a>(&'a mut self, players: &'a Players, now: u64) -> (&'a Rules, &'a mut Raids, Here<'a>) {
        let since = now.saturating_sub(self.rules.active_days.saturating_mul(DAY));
        let here = Here::new(players, &self.seen, since, &self.raids);
        (&self.rules, &mut self.raids, here)
    }
}

/// What a team should know of the raid hours, for its screen.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RaidNews {
    /// The hour teams can sign up for or are bound to, 0 when there is none.
    pub hour: u32,
    /// The tick at which it starts.
    pub starts: u64,
    /// Sign-up for it is over.
    pub closed: bool,
    pub agreed: Vec<PlayerId>,
    /// How many must agree.
    pub needed: u8,
    /// Enough did: the team takes part.
    pub bound: bool,
    pub raiding: bool,
    pub raided: bool,
    /// The raid in another world that members can go over to, 0 when there is none.
    pub away: u64,
}

impl World {
    pub fn raid_news(&self, team: TeamId) -> RaidNews {
        let hours = &self.hours;
        let (hour, starts) = hours.raids.next_hour().unwrap_or_default();
        let since = self.tick().saturating_sub(hours.rules.active_days.saturating_mul(DAY));
        let here = Here::new(&self.players, &hours.seen, since, &hours.raids);
        RaidNews {
            hour,
            starts,
            closed: hours.raids.sign_up_closed(),
            agreed: hours.raids.agreed(team).collect(),
            needed: hours.rules.quorum(here.active(team)),
            bound: hours.raids.is_bound(team),
            raiding: hours.raids.is_on(team, Side::Raiding {}),
            raided: hours.raids.is_on(team, Side::Raided {}),
            // Teams of this world are walked to.
            away: hours.raids.raid_by(team).filter(|_| !hours.raiders.plays_here(team)).map_or(0, |id| id.0),
        }
    }

    /// Whether only one member of this team has played in the last days.
    pub(crate) fn plays_alone(&self, team: TeamId) -> bool {
        let since = self.tick().saturating_sub(self.hours.rules.active_days.saturating_mul(DAY));
        Here::new(&self.players, &self.hours.seen, since, &self.hours.raids).active(team) <= 1
    }

    /// The raids of this world, to look at only.
    pub fn raids(&self) -> &Raids {
        &self.hours.raids
    }

    /// The tick at which each player was last seen.
    pub fn seen(&self) -> impl Iterator<Item = (PlayerId, u64)> + '_ {
        self.hours.seen.iter().map(|(player, tick)| (*player, *tick))
    }

    /// Ticks that each team has played.
    pub fn played(&self) -> impl Iterator<Item = (TeamId, u64)> + '_ {
        self.hours.played.iter().map(|(team, ticks)| (*team, *ticks))
    }

    /// Teams that have played since the day of this world began.
    pub fn played_today(&self) -> impl Iterator<Item = TeamId> + '_ {
        self.hours.today.iter().copied()
    }

    /// One member agrees to a raid.
    pub(crate) fn sign_up(&mut self, who: Who, hour: u32) -> Result<(), Refusal> {
        let now = self.tick();
        let stage = self.raid_stage(who.team)?;
        let played_hours = (self.hours.played.get(&who.team).copied().unwrap_or(0) / HOUR).min(u32::MAX.into()) as u32;
        let (rules, raids, here) = self.hours.ask(&self.players, now);
        let asking = Asking { team: who.team, stage, played_hours, active: here.active(who.team) };
        let (agreed, needed) = raids.sign_up(rules, now, who.id, hour, asking)?;
        self.tell_team(who.team, Event::SignedUp { hour, agreed, needed });
        Ok(())
    }

    pub(crate) fn cancel_sign_up(&mut self, who: Who) -> Result<(), Refusal> {
        let now = self.tick();
        let (rules, raids, here) = self.hours.ask(&self.players, now);
        let (hour, agreed) = raids.cancel_sign_up(rules, now, who.id, who.team)?;
        let needed = rules.quorum(here.active(who.team));
        self.tell_team(who.team, Event::SignedUp { hour, agreed, needed });
        Ok(())
    }

    pub(crate) fn hour_ahead(&mut self, hour: u32, in_ticks: u32) -> Result<(), Refusal> {
        let now = self.tick();
        let (_, raids, _) = self.hours.ask(&self.players, now);
        let outcomes = raids.hour_ahead(now, hour, now.saturating_add(in_ticks.into()))?;
        self.carry_out(outcomes);
        Ok(())
    }

    pub(crate) fn raid_opens(
        &mut self,
        raid: u64,
        hour: u32,
        team: TeamId,
        side: RaidSide,
        raiders: u8,
    ) -> Result<(), Refusal> {
        let now = self.tick();
        let stage = self.raid_stage(team)?;
        let (rules, raids, here) = self.hours.ask(&self.players, now);
        raids.open(rules, now, Opening { raid: RaidId(raid), team, side, hour, raiders, stage }, &here)?;
        // What strays did to the guard in peace is not carried into the raid.
        if side == (RaidSide::Raided {}) {
            self.watch_rests(team);
        }
        self.tell_team(team, Event::RaidStarted { raid, side });
        self.report_begins(team, hour, side == RaidSide::Raided {});
        // The raiders of a raid from another world are a team of their own here.
        if side == (RaidSide::Raided {}) && raid < OWN_RAIDS {
            self.expect_guests(raid, team, raiders)?;
        }
        Ok(())
    }

    /// The lobby found nobody for this team.
    pub(crate) fn no_raid(&mut self, team: TeamId, hour: u32) -> Result<(), Refusal> {
        let now = self.tick();
        let (rules, raids, _) = self.hours.ask(&self.players, now);
        raids.no_raid(rules, team, hour)?;
        self.tell_team(team, Event::NoRaid { hour });
        Ok(())
    }

    pub(crate) fn raid_closes(&mut self, raid: u64, called_off: bool) -> Result<(), Refusal> {
        let now = self.tick();
        let (rules, raids, here) = self.hours.ask(&self.players, now);
        let outcomes = raids.close(rules, now, RaidId(raid), called_off, &here)?;
        self.carry_out(outcomes);
        Ok(())
    }

    /// Once every tick, after the factories.
    pub(crate) fn tick_raids(&mut self) {
        let now = self.tick();
        if now.is_multiple_of(TICKS_PER_SECOND) {
            self.note_who_plays(now);
        }
        let (content, factory) = (&self.content, &self.factory);
        let (rules, raids, here) = self.hours.ask(&self.players, now);
        let outcomes = raids.tick(rules, now, &here, &|machine| part_in(content, factory, machine));
        self.carry_out(outcomes);
        // Whoever wanted to cross to another world and never left is free again once that
        // raid is over, or they could never cross again.
        if now.is_multiple_of(TICKS_PER_SECOND) {
            let raids = &self.hours.raids;
            let stayed: Vec<PlayerId> = self
                .players
                .all()
                .filter(|(id, p)| p.here && raids.away_in(*id).is_some_and(|raid| !raids.is_running(raid)))
                .map(|(id, _)| id)
                .collect();
            for player in stayed {
                self.hours.raids.home_again(&self.hours.rules, now, player, true);
            }
        }
    }

    fn note_who_plays(&mut self, now: u64) {
        let hours = &mut self.hours;
        let mut teams = BTreeSet::new();
        for (id, player) in self.players.all().filter(|(_, p)| p.here) {
            hours.seen.insert(id, now);
            teams.insert(player.team);
        }
        for team in teams {
            *hours.played.entry(team).or_default() += TICKS_PER_SECOND;
            hours.today.insert(team);
        }
        if now.is_multiple_of(DAY) {
            std::mem::take(&mut hours.today).into_iter().for_each(|team| hours.raids.day_played(team));
        }
    }

    pub(crate) fn carry_out(&mut self, outcomes: Vec<Outcome>) {
        for outcome in outcomes {
            let (team, event) = match outcome {
                Outcome::SignUpClosed { team, hour, enough } => (team, Event::SignUpClosed { hour, enough }),
                Outcome::NoRaid { team, hour } => (team, Event::NoRaid { hour }),
                Outcome::RaidEnded { raid, team, counted } => {
                    self.deeds.known.retain(|(of, ..), _| *of != raid.0);
                    (team, Event::RaidEnded { raid: raid.0, counted })
                }
                Outcome::SentHome { raid, player } => {
                    self.raider_is_out(raid, player, false);
                    continue;
                }
                Outcome::WentHome { raid, player } => {
                    self.raider_is_out(raid, player, true);
                    self.arrive_at_stone(player);
                    continue;
                }
                Outcome::Attacked { raid, player } => {
                    match self.hours.raiders.matches.get(&raid.0).map(|m| m.raiding) {
                        // Their own world hears it when their trip is closed.
                        Some(0) => self.guest_attacked(player),
                        Some(raiding) => {
                            self.hours.raids.attacked_there(&self.hours.rules, RaidId(raiding), player);
                        }
                        None => {}
                    }
                    continue;
                }
                Outcome::PartPulled { machine, part, .. } => {
                    self.part_pulled(machine, part);
                    continue;
                }
                Outcome::PartDropped { raid, pos, .. } => {
                    self.part_dropped(raid, pos);
                    continue;
                }
                Outcome::PartBack { raid, machine, part } => {
                    self.part_back(raid, machine, part);
                    continue;
                }
                Outcome::ToolBeaten { player, tool, .. } => {
                    self.tool_beaten(player, tool);
                    continue;
                }
                Outcome::WasFalse { player, machine, .. } => {
                    self.tell(player, Event::WasFalse { machine });
                    continue;
                }
                Outcome::WasReal { player, machine, .. } => {
                    self.tell(player, Event::WasReal { machine });
                    continue;
                }
            };
            self.tell_team(team, event);
        }
    }

    pub(crate) fn tell_team(&mut self, team: TeamId, event: Event) {
        self.events.push((Audience::Team { team }, event));
    }

    /// 1 for the first stage.
    pub(crate) fn raid_stage(&self, team: TeamId) -> Result<u32, Refusal> {
        let team = self.progress.team(team).ok_or(Refusal::NoSuchThing {})?;
        self.content.stage(team.stage()).map(|s| s.order).ok_or(Refusal::NoSuchThing {})
    }

    /// While a team is raided, nobody puts up or takes down walls, floors and the like on its
    /// land: a wall built anew would be whole at once.
    pub(crate) fn may_change_walls(&self, team: TeamId, site: SiteId) -> Result<(), Refusal> {
        let raided = |t: TeamId| self.hours.raids.is_raided(t);
        if raided(team) || self.owner(site).is_some_and(raided) {
            return Err(Refusal::Busy {});
        }
        Ok(())
    }

    /// A body whose player is gone stays on the land of its team as long as that is raided,
    /// or bound to a raid hour. Otherwise everybody could leave when sign-up has closed.
    pub(crate) fn body_has_to_stay(&self, player: PlayerId) -> bool {
        let Some(p) = self.players.get(player) else { return false };
        let raids = &self.hours.raids;
        (raids.is_bound(p.team) || raids.is_raided(p.team))
            && self.owner(self.map.site_at(p.pos.x, p.pos.z)) == Some(p.team)
    }

    /// What the raids of a save expect of the rest of it.
    pub(crate) fn raids_fit(&self) -> Result<(), LoadError> {
        let hours = &self.hours;
        let mut teams = hours.raids.teams().chain(hours.played.keys().copied()).chain(hours.today.iter().copied());
        if teams.any(|t| self.progress.team(t).is_none()) || hours.seen.keys().any(|p| self.players.get(*p).is_none()) {
            return Err("raids: a team or player is unknown".into());
        }
        Ok(())
    }
}

/// What the server tells a lobby about a bound team.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bound {
    pub team: TeamId,
    pub stage: u32,
    /// Members who played in the last days, and those here now.
    pub active: u8,
    pub online: u8,
    pub may_be_raided: bool,
}

impl World {
    /// Once sign-up for `hour` has closed: the teams that are bound to it.
    pub fn bound_for_raids(&self) -> Option<(u32, Vec<Bound>)> {
        let raids = &self.hours.raids;
        let (hour, _) = raids.next_hour().filter(|_| raids.sign_up_closed())?;
        let since = self.tick().saturating_sub(self.hours.rules.active_days.saturating_mul(DAY));
        let here = Here::new(&self.players, &self.hours.seen, since, raids);
        let teams = raids.bound_teams().filter_map(|team| {
            Some(Bound {
                team,
                stage: self.raid_stage(team).ok()?,
                active: here.active(team),
                online: here.online(team),
                may_be_raided: raids.can_be_raided(&self.hours.rules, team, hour),
            })
        });
        Some((hour, teams.collect()))
    }
}
