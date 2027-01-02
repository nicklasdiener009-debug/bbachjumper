//! cargo test --release -p ff-building --test speed -- --ignored --nocapture

use ff_api::{Box3, BuildKind, EntityId, Ground, SiteId, Solids, TeamId};
use ff_base::{Pos, Rng};
use ff_building::Building;
use ff_content::Content;
use std::path::Path;
use std::time::Instant;

struct Flat;
impl Ground for Flat {
    fn height(&self, _: i32, _: i32) -> i32 {
        0
    }
    fn inside(&self, _: i32, _: i32) -> bool {
        true
    }
}

#[test]
#[ignore = "measures time; run in release"]
fn a_hundred_thousand_blocks() {
    let c = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
    let kind = BuildKind::Junction { id: c.find_transport("splitter").unwrap() };
    let mut b = Building::new();
    let place = |i: i32| Pos::new(i % 250 * 3000, i / 62_500 * 2000, i / 250 % 250 * 3000);
    let start = Instant::now();
    for i in 0..100_000 {
        let plan = b.plan_block(&c, &Flat, &[], TeamId(0), SiteId(0), &kind, place(i), 0).unwrap();
        b.commit(EntityId(i as u32), plan);
    }
    println!("plan and commit: {:.2} us each", start.elapsed().as_secs_f64() * 1e6 / 1e5);
    let mut rng = Rng::new(1, "speed");
    let mut found = 0u32;
    let start = Instant::now();
    for _ in 0..100_000 {
        let area = Box3::standing(place(rng.below(100_000) as i32), Pos::new(900, 2900, 900), 0);
        b.solids(&area, &mut |_| found += 1);
    }
    println!("solids around a player: {:.2} us each, {found} found", start.elapsed().as_secs_f64() * 1e6 / 1e5);
    let mut bytes = vec![];
    b.write(&mut bytes);
    let start = Instant::now();
    Building::read(&c, &mut ff_base::Reader::new(&bytes)).unwrap();
    println!("read {} kB: {:.0} ms", bytes.len() / 1000, start.elapsed().as_secs_f64() * 1e3);
}

/// A factory full of chests, and the slowest question about it: a loom with no way out.
#[test]
#[ignore = "measures time; run in release"]
fn a_large_workshop() {
    struct NoTrees;
    impl Solids for NoTrees {
        fn solids(&self, _: &Box3, _: &mut dyn FnMut(&Box3)) {}
    }
    let c = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
    let chest = BuildKind::Machine { id: c.find_machine("chest").unwrap() };
    let wall = BuildKind::Structure { id: c.find_structure("timber_wall").unwrap() };
    for side in [10, 19] {
        let (mut b, mut next) = (Building::new(), 0);
        let mut put = |kind: &BuildKind, x: i32, z: i32, turn: u8| {
            let plan = b.plan_block(&c, &Flat, &[], TeamId(0), SiteId(0), kind, Pos::new(x, 0, z), turn).unwrap();
            b.commit(EntityId(next), plan);
            next += 1;
        };
        (0..side * side).for_each(|i| put(&chest, i % side * 4000 + 2000, i / side * 4000 + 2000, 0));
        for i in 0..side {
            for far in [0, side * 4000] {
                put(&wall, i * 4000 + 2000, far, 0);
                put(&wall, far, i * 4000 + 2000, 1);
            }
        }
        let start = Instant::now();
        let shop = b.workshop(&Flat, EntityId(0)).unwrap();
        let outline = start.elapsed();
        let start = Instant::now();
        let cover = b.cover(&c, &Flat, &NoTrees, EntityId(0), &|_| false);
        let all = start.elapsed();
        println!(
            "{} things, {} squares: outline {outline:?}, skin {all:?}, {:?}",
            shop.things.len(),
            shop.squares.len(),
            cover.err()
        );
    }
}
