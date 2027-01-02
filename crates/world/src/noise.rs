//! Working factories are heard far off. Every few seconds each site sums up how loud its working machines are (the
//! loudness of each kind is content, and muffling takes most of it: `ff-content`). The sum decides how far the site is
//! heard, and that draws trouble: more strays at night, raiders are pointed to it, and other teams within hearing are
//! told roughly where it comes from. Nobody learns more of another team than that.
//!
//! The sums are part of the save: they are taken at set ticks, and a world that is read must go on like the one that
//! was written.

use crate::commands::Who;
use crate::guards::{flat, towards};
use crate::World;
use ff_api::{EntityId, Event, PlayerId, Refusal, SiteChange, SiteId, TeamId};
use ff_base::{wire_struct, Pos, TICKS_PER_SECOND};
use ff_building::Shape;
use ff_content::Amounts;
use std::cmp::Reverse;
use std::collections::BTreeMap;

/// So many noises of others a player is told of at most.
pub const MOST_HEARD: usize = 3;
/// No team is told of more levels than these.
const MOST_LEVEL: u8 = 20;

wire_struct! {
    /// A site that is heard, or has been heard far enough to be told of.
    #[derive(Copy)]
    pub struct Noisy {
        /// In hundredths of loudness, as it was when last summed up.
        pub sum: u32,
        /// Where its loudest machine stands.
        pub at: Pos,
        /// How many times `noise_hint_metres` it has been heard far at most, which its team has been told.
        pub told: u8,
    }
}

pub(crate) type Noises = BTreeMap<SiteId, Noisy>;

impl World {
    /// Once every tick: the sites whose turn it is sum up their noise.
    pub(crate) fn listen(&mut self) {
        let every = self.number("noise_every_seconds", 5).max(1) * TICKS_PER_SECOND;
        let first = (self.tick() % every) as usize;
        for site in (first..usize::from(self.map.sites())).step_by(every as usize) {
            self.sum_up(SiteId(site as u16));
        }
    }

    fn sum_up(&mut self, site: SiteId) {
        let (sum, loudest) = self.factory.noise(&self.content, site);
        let sum = u32::try_from(sum).unwrap_or(u32::MAX);
        let before = self.noises.get(&site).copied();
        let at = loudest.and_then(|e| match self.building.get(e)?.shape {
            Shape::Block { pos, .. } => Some(pos),
            Shape::Line { .. } => None,
        });
        let mut told = before.map_or(0, |n| n.told);
        let team = self.owner(site);
        let step = self.number("noise_hint_metres", 0);
        let metres = self.content.heard_metres(sum.into());
        if let Some(team) = team.filter(|_| step > 0) {
            let level = (u64::from(metres) / step).min(MOST_LEVEL.into()) as u8;
            if level > told {
                told = level;
                let metres = metres.min(u16::MAX.into()) as u16;
                self.tell_team(team, Event::Heard { level, metres });
            }
        }
        if sum == 0 && told == 0 {
            self.noises.remove(&site);
        } else {
            let at = at.or(before.map(|n| n.at)).unwrap_or_default();
            self.noises.insert(site, Noisy { sum, at, told });
        }
    }

    /// What was heard of a site when it was last summed up.
    pub fn noise(&self, site: SiteId) -> Option<Noisy> {
        self.noises.get(&site).copied()
    }

    fn hears(&self, pos: Pos, noisy: &Noisy) -> bool {
        flat(pos, noisy.at) < u64::from(self.content.heard_metres(noisy.sum.into())) * self.far(1000)
    }

    /// The loudest site that is heard here.
    fn loudest_heard(&self, pos: Pos) -> Option<Noisy> {
        let heard = self.noises.iter().filter(|(_, n)| n.sum > 0 && self.hears(pos, n));
        heard.max_by_key(|(site, n)| (n.sum, Reverse(**site))).map(|(_, n)| *n)
    }

    /// How many more strays may be after somebody there, and where the noise is that draws them.
    pub(crate) fn noise_draws(&self, pos: Pos) -> (usize, Option<Pos>) {
        let Some(noisy) = self.loudest_heard(pos) else { return (0, None) };
        let metres = u64::from(self.content.heard_metres(noisy.sum.into()));
        let steps = ["noise_stray_metres", "noise_stray_more_metres"].map(|id| self.number(id, u64::MAX >> 32));
        (steps.iter().filter(|from| metres >= **from).count(), Some(noisy.at))
    }

    /// The noise of the loudest site of a team.
    pub(crate) fn team_noise(&self, team: TeamId) -> u32 {
        self.sites_of(team).filter_map(|site| self.noises.get(&site)).map(|n| n.sum).max().unwrap_or(0)
    }

    /// The site of a team that is clearly the loudest.
    pub(crate) fn loud_site(&self, team: TeamId) -> Option<SiteId> {
        let mut all: Vec<(u32, Reverse<SiteId>)> = self
            .sites_of(team)
            .filter_map(|site| Some((self.noises.get(&site)?.sum, Reverse(site))))
            .filter(|(sum, _)| *sum > 0)
            .collect();
        all.sort_unstable();
        let (sum, Reverse(site)) = all.pop()?;
        let next = all.pop().map_or(0, |n| n.0);
        let clear = u64::from(sum) * 100 >= u64::from(next) * self.number("noise_clear_pct", 100).max(100);
        clear.then_some(site)
    }

    /// The noise of other teams as a player hears it: for each of the loudest the eighth of the compass it comes from
    /// (0 north, 2 east) and how strong it is there, 1 to 3. Never where it is or whose.
    pub fn noises_heard(&self, player: PlayerId) -> Vec<(u8, u8)> {
        let Some(me) = self.players.get(player).filter(|p| p.here && !p.put_away) else { return vec![] };
        if self.expedition.is_some() {
            return vec![];
        }
        let heard = self.noises.iter().filter(|(site, n)| {
            n.sum > 0
                && self.owner(**site).is_some_and(|team| team != me.team)
                && self.hears(me.pos, n)
                // Where it comes from under a skin, nobody learns the way to it.
                && !self.hides(me.team, me.pos, n.at)
        });
        let mut heard: Vec<(Reverse<u32>, SiteId, Noisy)> =
            heard.map(|(site, n)| (Reverse(n.sum), *site, *n)).collect();
        heard.sort_unstable_by_key(|(sum, site, _)| (*sum, *site));
        heard.truncate(MOST_HEARD);
        let seen = |(_, _, n): (Reverse<u32>, SiteId, Noisy)| {
            let way = (towards(me.pos, n.at).wrapping_add(4096) >> 13) as u8;
            let reach = u64::from(self.content.heard_metres(n.sum.into())).max(1) * self.far(1000);
            let strength = 3 - (flat(me.pos, n.at) * 3 / reach).min(2) as u8;
            (way, strength)
        };
        heard.into_iter().map(seen).collect()
    }

    /// Wraps a machine in wool and grease, or takes it off again: the goods go into it, and come back.
    pub(crate) fn muffle(&mut self, who: Who, entity: EntityId, on: bool) -> Result<(), Refusal> {
        let site = self.own(who, entity, crate::commands::HAND_REACH_MM)?;
        let change = SiteChange::Muffle { entity, on };
        self.factory.check(&self.content, site, &change)?;
        let id = self.machine_kind(entity).ok_or(Refusal::NotPossibleHere {})?;
        let goods: Amounts = self.content.muffle_cost(id);
        let bag = self.bag_with(who, |bag| {
            if on {
                bag.take(&goods)
            } else {
                bag.add(&self.content, &crate::stacks(&goods).collect::<Vec<_>>())
            }
        })?;
        self.set_bag(who, bag);
        if on {
            self.count(|b| &mut b.spent, &goods);
        } else {
            self.count(|b| &mut b.refunded, &goods);
        }
        self.change(site, change);
        Ok(())
    }

    pub(crate) fn machine_kind(&self, entity: EntityId) -> Option<ff_content::MachineId> {
        match self.building.get(entity)?.shape {
            Shape::Block { kind: ff_api::BuildKind::Machine { id }, .. } => Some(id),
            _ => None,
        }
    }

    pub(crate) fn noises_fit(&self) -> bool {
        self.noises
            .iter()
            .all(|(site, n)| site.0 < self.map.sites() && n.told <= MOST_LEVEL && (n.sum > 0 || n.told > 0))
    }
}
