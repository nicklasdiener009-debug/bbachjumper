//! cargo test --release -p ff-animals --test speed -- --ignored --nocapture

use ff_animals::{Animals, Reins, Rules};
use ff_api::{Box3, EntityId, Ground, PlayerId, Solids, TeamId};
use ff_base::{Pos, Rng};
use ff_content::Content;
use std::path::Path;
use std::time::Instant;

struct Land(Vec<Box3>);

impl Ground for Land {
    fn height(&self, x: i32, z: i32) -> i32 {
        (x / 40 + z / 60).max(0)
    }
    fn inside(&self, x: i32, z: i32) -> bool {
        x.abs() <= 400_000 && z.abs() <= 400_000
    }
}

impl Solids for Land {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.0.iter().filter(|b| b.overlaps(area)).for_each(each);
    }
}

/// 40 riders at a gallop, and 60 horses that wait.
#[test]
#[ignore = "measures time; run in release"]
fn forty_riders_under_a_quarter_of_a_millisecond() {
    let c = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
    let mut rng = Rng::new(3, "speed");
    let mut place = || rng.below(100_000) as i32 - 50_000;
    let solids = (0..200).map(|_| Box3::standing(Pos::new(place(), 0, place()), Pos::new(3000, 4000, 3000), 0));
    let land = Land(solids.collect());
    let mut animals = Animals::new(Rules::new(&c, 1).unwrap());
    let kind = c.find_transport("riding_horse").unwrap();
    for n in 0..100 {
        let pos = Pos::new(n as i32 * 1500, 5000, 0);
        animals.add(&c, EntityId(n), kind, TeamId(0), pos, 0);
        if n < 40 {
            animals.mount(EntityId(n), (PlayerId(n), TeamId(0), pos), &|_| true, &land, &land).unwrap();
        }
    }
    let start = Instant::now();
    let steps = 3000;
    for step in 0..steps {
        let turn = (step * 50) as u16;
        let reins = Reins { right: 0, forward: 127, turn, sprint: true, climb: 0, pct: 100 };
        animals.step(&c, step, &|_| Some(reins), &land, &land);
    }
    let each = start.elapsed() / steps as u32;
    println!("{each:?} a step");
    assert!((0..40).all(|n| animals.held_by(PlayerId(n)).is_some()), "somebody fell off");
    assert!(each.as_micros() < 250, "{each:?}");
}
