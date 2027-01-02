//! What is seen from far away: the sign over each team's home, which grows with every great
//! delivery the team has completed, and the tall buildings of all teams that are out of sight.
//! Both follow only from what the server told.

use crate::places::Places;
use ff_api::{EntityId, TeamId};
use ff_client_core::{Client, TallSeen};
use ff_drawing::{Scene, Vec3};
use std::collections::BTreeMap;

/// Numbers in the picture that nothing built gets: the signs, and the far shapes of buildings.
const SIGNS: u32 = u32::MAX - 0x2_0000;
const TALL: u32 = 1 << 30;
/// The most stages there is a sign for.
const STAGES: u8 = 5;
/// Where more teams than there are homes share one, each next sign floats this much higher.
const ABOVE_M: f32 = 45.0;

#[derive(Default)]
pub(crate) struct Far {
    /// The stages the sign of each team shows.
    signs: BTreeMap<TeamId, u8>,
    /// Buildings drawn here because the client doesn't know them: they are out of sight.
    tall: BTreeMap<EntityId, TallSeen>,
}

impl Far {
    /// The signs, which are as large as the land.
    pub(crate) fn signs(&mut self, scene: &mut Scene, client: &Client, places: Places) {
        let land = client.land();
        // Only the world of the teams has homes; a round in another world has none.
        let home = land.great_clock().is_some();
        let shares = client.progress().great_shares.iter().filter(|_| home);
        let signs = shares.filter(|s| s.built > 0).map(|s| (s.team, s.built.min(STAGES)));
        let homes = |team: TeamId| {
            let over = f32::from(team.0 / land.starts().max(1)) * ABOVE_M;
            places.of(&land.start(team)) + Vec3::up(over)
        };
        self.put_signs(scene, signs.collect(), homes);
    }

    /// The buildings out of sight.
    pub(crate) fn tall(&mut self, scene: &mut Scene, client: &Client, places: Places) {
        let unseen = client.skyline().iter().filter(|t| client.building().get(t.entity).is_none());
        let names = |t: &TallSeen| client.content().machine(t.machine).map(|m| m.id.clone());
        self.put_tall(scene, unseen.copied().collect::<Vec<_>>().as_slice(), names, places);
    }

    fn put_signs(&mut self, scene: &mut Scene, now: BTreeMap<TeamId, u8>, home: impl Fn(TeamId) -> Vec3) {
        if self.signs == now {
            return;
        }
        self.signs.keys().filter(|t| !now.contains_key(t)).for_each(|t| scene.remove(SIGNS + u32::from(t.0)));
        for (&team, &built) in &now {
            if self.signs.get(&team) == Some(&built) {
                continue;
            }
            if let Some(model) = scene.model(&format!("team_clock_{built}")) {
                scene.build_structure(SIGNS + u32::from(team.0), model, home(team), 0.0);
            }
        }
        self.signs = now;
    }

    fn put_tall(
        &mut self,
        scene: &mut Scene,
        unseen: &[TallSeen],
        name: impl Fn(&TallSeen) -> Option<String>,
        places: Places,
    ) {
        let now: BTreeMap<EntityId, TallSeen> = unseen.iter().map(|t| (t.entity, *t)).collect();
        if self.tall == now {
            return;
        }
        for (entity, was) in &self.tall {
            if now.get(entity) != Some(was) {
                scene.remove(entity.0 | TALL);
            }
        }
        for (entity, t) in &now {
            if self.tall.get(entity) == Some(t) {
                continue;
            }
            if let Some(model) = name(t).and_then(|n| scene.model(&n)) {
                let turn = f32::from(t.turn) * std::f32::consts::FRAC_PI_2;
                // A shape at rest: nobody sees from afar whether it works.
                scene.build_structure(entity.0 | TALL, model, places.of(&t.pos), turn);
            }
        }
        self.tall = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_base::Pos;
    use ff_content::MachineId;
    use ff_drawing::{read, Table};

    fn scene() -> Scene {
        let marks = "model team_clock_1\nmodel team_clock_2\nmodel windmill\n";
        Scene::new(read(marks).unwrap())
    }

    /// The table only tells what changed, so the batches of the pictures before are kept.
    #[derive(Default)]
    struct Standing(BTreeMap<(u32, i32, i32), u32>);

    impl Standing {
        /// How many copies of each model stand, by the number of the model.
        fn copies(&mut self, scene: &mut Scene) -> BTreeMap<u32, u32> {
            let mut table = Table::default();
            table.fill(scene, 0.0);
            for b in &table.batches {
                self.0.insert((b.model, b.east, b.north), b.count);
            }
            let mut all = BTreeMap::new();
            for (&(model, ..), &n) in self.0.iter().filter(|b| *b.1 > 0) {
                *all.entry(model).or_default() += n;
            }
            all
        }
    }

    #[test]
    fn a_sign_grows_with_its_team_and_far_buildings_come_and_go() {
        let mut scene = scene();
        let (mut far, mut seen) = (Far::default(), Standing::default());
        let home = |_| Vec3::new(0.0, 0.0, 0.0);
        far.put_signs(&mut scene, [(TeamId(0), 1), (TeamId(1), 1)].into(), home);
        assert_eq!(seen.copies(&mut scene), [(0, 2)].into());
        far.put_signs(&mut scene, [(TeamId(0), 2), (TeamId(1), 1)].into(), home);
        assert_eq!(seen.copies(&mut scene), [(0, 1), (1, 1)].into());
        let tall = TallSeen { entity: EntityId(7), machine: MachineId(0), pos: Pos::new(900_000, 0, 0), turn: 1 };
        let name = |_: &TallSeen| Some("windmill".to_owned());
        far.put_tall(&mut scene, &[tall], name, Places::PLAIN);
        assert_eq!(seen.copies(&mut scene), [(0, 1), (1, 1), (2, 1)].into());
        // In sight again, or torn down: the far shape goes.
        far.put_tall(&mut scene, &[], name, Places::PLAIN);
        assert_eq!(seen.copies(&mut scene), [(0, 1), (1, 1)].into());
    }
}
