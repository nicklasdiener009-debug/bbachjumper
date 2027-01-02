//! The stud fold: two grown horses of a team that stand beside one of its folds, with enough
//! fodder in it, have a foal. What a foal is like is in `ff-animals`.

use crate::World;
use ff_animals::wild::mix;
use ff_animals::Breeding;
use ff_api::{Audience, EntityId, Event, Ground, SiteChange, SiteId, TeamId};
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_building::{Kind, Shape};

const STUD_FOLD: &str = "stud_fold";
/// Where a foal is tried around its mother: so far, to eight sides.
const BESIDE_MM: [i32; 2] = [1600, 2600];

impl World {
    /// Looks once a second at every fold.
    pub(crate) fn breed(&mut self) {
        if !self.step.is_multiple_of(STEPS_PER_SECOND) || self.round().is_some() {
            return;
        }
        let cost = self.number("breed_fodder", 0).min(u64::from(u32::MAX)) as u32;
        let rules = Breeding::new(&self.content);
        let (Some(machine), Some(fodder)) = (self.content.find_machine(STUD_FOLD), self.content.find_item("fodder"))
        else {
            return;
        };
        if rules.reach_mm == 0 || cost == 0 {
            return;
        }
        let folds: Vec<(EntityId, SiteId, TeamId, Pos)> = self
            .standing([Kind::Machine(machine)].into_iter())
            .filter_map(|(id, b)| match b.shape {
                Shape::Block { pos, .. } => Some((id, b.site, b.team, pos)),
                Shape::Line { .. } => None,
            })
            .collect();
        for (fold, site, team, pos) in folds {
            let inside = self.factory.view(&self.content, fold).map(|v| v.inside);
            let has: u64 = inside.iter().flatten().filter(|s| s.item == fodder).map(|s| u64::from(s.amount)).sum();
            if has < u64::from(cost) || !self.animals.has_room(team) {
                continue;
            }
            let Some(parents) = self.animals.parents(&self.content, team, pos, self.far(rules.reach_mm)) else {
                continue;
            };
            let Some((kind, mother)) = self.animals.get(parents[0]).map(|m| (m.kind, m.pos)) else { continue };
            let free = |at: &Pos| {
                let solids = (&(&*self.map, &self.skins), &self.building);
                let fits = self.animals.check_add(&self.content, kind, team, *at, &*self.map, &solids);
                fits.is_ok() && ff_animals::free_way(mother, *at, self.scale(), &solids)
            };
            let sides = BESIDE_MM.map(|mm| self.far(mm)).into_iter().flat_map(|far| {
                [(1, 0), (0, 1), (-1, 0), (0, -1), (1, 1), (-1, 1), (-1, -1), (1, -1)]
                    .map(|(x, z)| mother.plus(Pos::new(x * far, 0, z * far)))
            });
            // At its mother's height, as on a floor, or on the land beside her.
            let sides = sides.flat_map(|at| [at, Pos { y: self.map.height(at.x, at.z), ..at }]);
            let Some(at) = sides.into_iter().find(free) else { continue };
            let change = SiteChange::Take { entity: fold, item: fodder, amount: cost };
            if self.factory.check(&self.content, site, &change).is_err() {
                continue;
            }
            let Ok((entity, next)) = self.new_entity() else { return };
            self.change(site, change);
            self.count(|b| &mut b.used, &[(fodder, cost)]);
            self.next_entity = next;
            let drawn = mix(self.seed, u64::from(entity.0), self.step);
            self.animals.foal(&self.content, entity, parents, at, &rules, drawn);
            self.events.push((Audience::Team { team }, Event::Foaled { entity }));
        }
    }
}
