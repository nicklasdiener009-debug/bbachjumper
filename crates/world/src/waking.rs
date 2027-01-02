//! Where somebody wakes who was struck down: beside a bedroll of their team that they have chosen, or where the team
//! began. Whoever lays the first one of their own wakes there from then on, without having to ask for it.

use crate::commands::Who;
use crate::World;
use ff_api::{BuildKind, EntityId, Ground, PlayerId, Refusal, SiteId, TeamId};
use ff_base::Pos;
use ff_building::{Kind, Shape};

const BEDROLL: &str = "bedroll";
/// From the middle of a bedroll to whoever gets up from it.
const BESIDE_MM: i32 = 1100;

impl World {
    pub(crate) fn is_bedroll(&self, kind: &BuildKind) -> bool {
        matches!(*kind, BuildKind::Structure { id } if self.content.find_structure(BEDROLL) == Some(id))
    }

    /// All bedrolls of a team that one can wake beside, with their places.
    pub fn bedrolls(&self, team: TeamId) -> impl Iterator<Item = (EntityId, Pos)> + '_ {
        let kind = self.content.find_structure(BEDROLL).map(Kind::Structure);
        let beds = kind.into_iter().flat_map(move |kind| self.building.of_team(team, kind));
        beds.filter_map(move |id| self.bedroll(id, team).map(|pos| (id, pos)))
    }

    fn bedroll(&self, id: EntityId, team: TeamId) -> Option<Pos> {
        let built = self.building.get(id).filter(|b| b.team == team && !self.building.is_broken(id))?;
        // Land may have become somebody's since it was laid there.
        self.may_sleep_at(team, built.site).then_some(())?;
        match &built.shape {
            Shape::Block { kind, pos, .. } if self.is_bedroll(kind) => Some(*pos),
            _ => None,
        }
    }

    /// Nobody wakes on the land of another team: that would be a way past all of its walls.
    pub(crate) fn may_sleep_at(&self, team: TeamId, site: SiteId) -> bool {
        self.owner(site).is_none_or(|owner| owner == team)
    }

    pub(crate) fn room_for_bedroll(&self, team: TeamId) -> bool {
        let Some(kind) = self.content.find_structure(BEDROLL) else { return false };
        (self.building.of_team(team, Kind::Structure(kind)).count() as u64) < self.number("bedrolls_per_team", 4)
    }

    /// The bedroll somebody wakes beside; `None` for the place where their team began.
    pub fn wakes_at(&self, player: PlayerId) -> Option<EntityId> {
        let team = self.players.get(player)?.team;
        self.waking.get(&player).copied().filter(|bed| self.bedroll(*bed, team).is_some())
    }

    pub(crate) fn wake_at(&mut self, who: Who, bed: Option<EntityId>) -> Result<(), Refusal> {
        match bed {
            Some(bed) => {
                self.bedroll(bed, who.team).ok_or(Refusal::NoSuchThing {})?;
                self.waking.insert(who.id, bed);
            }
            None => drop(self.waking.remove(&who.id)),
        }
        Ok(())
    }

    pub(crate) fn bedroll_laid(&mut self, who: Who, bed: EntityId) {
        self.waking.entry(who.id).or_insert(bed);
    }

    pub(crate) fn bedroll_gone(&mut self, bed: EntityId) {
        self.waking.retain(|_, at| *at != bed);
    }

    /// Puts them where they wake. Beside a bedroll that is walled in on all sides nobody can stand: then it is where the
    /// team began.
    pub(crate) fn wake_up(&mut self, player: PlayerId, team: TeamId) {
        let bed = self.wakes_at(player).and_then(|id| Some((id, self.bedroll(id, team)?)));
        let beside = bed.and_then(|(id, bed)| {
            let [off, along] = [BESIDE_MM, BESIDE_MM + 400].map(|mm| self.arm(player, mm));
            let sides = [(off, 0), (-off, 0), (0, along), (0, -along)];
            let places = sides.map(|(x, z)| {
                let (x, z) = (bed.x + x, bed.z + z);
                Pos::new(x, bed.y.max(self.map.floor(Pos::new(x, bed.y, z))), z)
            });
            let over = Pos::new(0, 1000, 0);
            places.into_iter().find(|at| {
                self.is_free(*at, self.factor(player))
                    && self.may_sleep_at(team, self.map.site_at(at.x, at.z))
                    && !self.building.wall_between(bed.plus(over), at.plus(over), id)
            })
        });
        self.players.carry_to(player, beside.unwrap_or_else(|| self.map.start(team)));
        self.stand_free(player);
    }

    /// What a save says of it expects of the rest. The bytes may come from a damaged file.
    pub(crate) fn waking_fits(&self) -> bool {
        self.waking.iter().all(|(player, bed)| {
            let Some(p) = self.players.get(*player) else { return false };
            let bed = self.building.get(*bed).filter(|b| b.team == p.team);
            bed.is_some_and(|b| matches!(&b.shape, Shape::Block { kind, .. } if self.is_bedroll(kind)))
        })
    }
}
