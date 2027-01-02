//! Whose site it is. The first team that puts a machine, junction or line on a site has it
//! until the last such thing is gone. The site where a team begins is its own also when it
//! is empty, until no machine has worked there for a day. Walls and floors claim nothing.

use crate::World;
use ff_api::{BuildKind, EntityId, Refusal, SiteId, TeamId};
use ff_base::TICKS_PER_SECOND;
use ff_building::{Building, Built, Shape};
use ff_factory::{Seen, State};
use ff_terrain::Map;
use std::collections::{BTreeMap, BTreeSet};

/// So often each start site is looked at for a working machine.
const LOOK_EVERY_TICKS: u64 = 10 * TICKS_PER_SECOND;

#[derive(Clone, Default)]
pub(crate) struct Sites {
    /// The team that begins on a site. From the map.
    homes: BTreeMap<SiteId, TeamId>,
    /// What stands on each site and counts, and whose it is. Computed from the buildings.
    pub(crate) held: BTreeMap<SiteId, (TeamId, BTreeSet<EntityId>)>,
    /// For each start site of a team that has begun: the last tick at which one of its
    /// machines was seen working, or the team began. Part of the state.
    pub(crate) worked: BTreeMap<SiteId, u64>,
}

/// Does it claim the site it stands on?
pub(crate) fn counts(shape: &Shape) -> bool {
    !matches!(shape, Shape::Block { kind: BuildKind::Structure { .. }, .. })
}

impl Sites {
    pub fn new(map: &Map) -> Self {
        let mut homes = BTreeMap::new();
        for team in (0..map.starts()).map(TeamId) {
            let start = map.start(team);
            homes.entry(map.site_at(start.x, start.z)).or_insert(team);
        }
        Self { homes, ..Self::default() }
    }

    pub fn add(&mut self, entity: EntityId, built: &Built) {
        if counts(&built.shape) {
            self.held.entry(built.site).or_insert((built.team, BTreeSet::new())).1.insert(entity);
        }
    }

    pub fn remove(&mut self, entity: EntityId, site: SiteId) {
        if let Some((_, things)) = self.held.get_mut(&site) {
            things.remove(&entity);
            if things.is_empty() {
                self.held.remove(&site);
            }
        }
    }

    /// Finds out anew what stands where. False when two teams share a site.
    pub fn read(&mut self, building: &Building) -> bool {
        self.held.clear();
        building.all().for_each(|(entity, built)| self.add(entity, built));
        building.all().all(|(_, b)| !counts(&b.shape) || self.held.get(&b.site).is_some_and(|h| h.0 == b.team))
    }
}

impl World {
    /// The team a site belongs to. Nobody else may put a machine, junction or line there.
    pub fn owner(&self, site: SiteId) -> Option<TeamId> {
        if let Some((team, _)) = self.sites.held.get(&site) {
            return Some(*team);
        }
        let home = *self.sites.homes.get(&site)?;
        // For a team that hasn't begun yet its place is kept.
        let since = self.sites.worked.get(&site).copied().unwrap_or(self.tick());
        (self.tick() - since < self.balance_number("site_lapse_hours", 24) * 3600 * TICKS_PER_SECOND).then_some(home)
    }

    /// The sites that a line leads over, looked up every metre.
    pub(crate) fn sites_under(&self, shape: &Shape) -> BTreeSet<SiteId> {
        let Shape::Line { points, .. } = shape else { return BTreeSet::new() };
        let mut all = BTreeSet::new();
        for (a, b) in points.iter().zip(points.iter().skip(1)) {
            let metres = (a.distance(*b) / self.far(1000) + 1) as i64;
            let at = |a: i32, b: i32, n: i64| (i64::from(a) + (i64::from(b) - i64::from(a)) * n / metres) as i32;
            all.extend((0..=metres).map(|n| self.map.site_at(at(a.x, b.x, n), at(a.z, b.z, n))));
        }
        all
    }

    /// The sites of a team, among them the empty one where it begins.
    pub fn sites_of(&self, team: TeamId) -> impl Iterator<Item = SiteId> + '_ {
        let all: BTreeSet<SiteId> = self.sites.held.keys().chain(self.sites.homes.keys()).copied().collect();
        all.into_iter().filter(move |s| self.owner(*s) == Some(team))
    }

    /// May this team put something that counts on this site?
    pub(crate) fn may_claim(&self, team: TeamId, site: SiteId) -> Result<(), Refusal> {
        match self.owner(site) {
            Some(owner) if owner == team => Ok(()),
            Some(_) => Err(Refusal::NotYours {}),
            None if self.sites_of(team).count() as u64 >= self.balance_number("sites_per_team", 5) => {
                Err(Refusal::TooManySites {})
            }
            None => Ok(()),
        }
    }

    /// Notes on which start sites a machine works. They take turns.
    pub(crate) fn watch_sites(&mut self) {
        let now = self.tick();
        for (site, home) in &self.sites.homes {
            if !(now + u64::from(site.0)).is_multiple_of(LOOK_EVERY_TICKS) || self.progress.team(*home).is_none() {
                continue;
            }
            let mut works = !self.sites.worked.contains_key(site);
            if let Some((_, things)) = self.sites.held.get(site).filter(|h| h.0 == *home) {
                self.factory.look(&self.content, *site, things.iter().copied(), |_, seen| {
                    works |= matches!(seen, Seen::Machine(m) if m.state == State::Runs);
                });
            }
            if works {
                self.sites.worked.insert(*site, now);
            }
        }
    }

    fn balance_number(&self, id: &str, otherwise: u64) -> u64 {
        self.content.balance.get(id).and_then(|n| u64::try_from(*n).ok()).unwrap_or(otherwise)
    }
}
