//! Short feet and posts under what hangs over uneven land. Where they go says `Client::feet_of`.

use crate::places::Places;
use ff_api::{Box3, EntityId};
use ff_client_core::{Client, Foot};
use ff_drawing::Scene;
use std::collections::{BTreeMap, BTreeSet};

/// They are drawn as things of their own, under the number of what they carry with one of these bits.
const LOW: u32 = 1 << 29;
const HIGH: u32 = 1 << 28;
/// The models, and how many metres high each is made: a block, and from `POST_MM` on a post.
const FOOT: (&str, f32) = ("machine_foot", 0.25);
const POST: (&str, f32) = ("machine_post", 1.0);
const POST_MM: i32 = 500;
/// What changes may carry something, or no longer, that lies so much higher.
const ABOVE_MM: i32 = 3000;

#[derive(Default)]
pub(crate) struct Feet {
    /// Only what has some.
    stand: BTreeMap<EntityId, Vec<Foot>>,
    /// What was built or went, and where.
    changed: Vec<(EntityId, Box3)>,
}

impl Feet {
    pub fn changed(&mut self, entity: EntityId, place: Box3) {
        self.changed.push((entity, place));
    }

    /// Once a picture, after everything has been put up and taken away.
    pub fn show(&mut self, scene: &mut Scene, client: &Client, built: Places) {
        let mut look: BTreeSet<EntityId> = BTreeSet::new();
        for (entity, mut above) in std::mem::take(&mut self.changed) {
            above.high.y = above.high.y.saturating_add(ABOVE_MM);
            look.insert(entity);
            look.extend(client.building().blocks_near(&above));
        }
        for entity in look {
            let feet = client.feet_of(entity);
            if self.stand.get(&entity).map_or(&[][..], |f| f) == feet {
                continue;
            }
            let (high, low): (Vec<Foot>, Vec<Foot>) = feet.iter().partition(|f| f.high_mm >= POST_MM);
            for (bit, (name, made), feet) in [(LOW, FOOT, low), (HIGH, POST, high)] {
                let Some(model) = scene.model(name) else { continue };
                let at = feet.iter().map(|f| (built.of(&f.at), built.metres(f.high_mm)));
                scene.feet(entity.0 | bit, model, made, at);
            }
            if feet.is_empty() {
                self.stand.remove(&entity);
            } else {
                self.stand.insert(entity, feet);
            }
        }
    }
}
