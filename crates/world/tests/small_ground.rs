//! The landscape as a building site for who is a hand high: old stumps, trunks and walls carry buildings, and dew in a
//! hollow is water to drink. The last test needs the real map:
//!
//!     FF_MAP=client/world/maps/world.ffmap cargo test --release -p ff-world --test small_ground -- --ignored

mod common;
use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_terrain::{Block, Blocks, Land, Map, Pack, Site, Spot};
use ff_world::World;
use std::sync::Arc;

const SMALL: i32 = 12;

/// Flat land with a stump of 2 x 2 m, a hand and more high, and dew beside it, in a world where what is built is a
/// twelfth as large as the land.
fn by_a_stump() -> Game {
    let c = Arc::new(easy_content(true));
    let mut pack = Pack::bare(Land::made_up(24, |_, _| 0));
    pack.site_kinds = vec!["start".into()];
    pack.sites = vec![Site { id: "here".into(), kind: 0, region: 0, x: 0, z: 0, radius_m: 600 }];
    pack.starts = vec![0];
    let at = |x, y, z| Pos::new(x, y, z);
    let stump = Block { kind: 0, low: at(3000, -400, -1000), high: at(5000, 260, 1000) };
    let dew = Spot { kind: "spring".into(), place: "spring_0".into(), tier: 1, pos: at(-3000, 0, 0) };
    pack.blocks = Blocks::new(vec!["ledge".into()], vec![stump], vec![dew]).unwrap();
    let map = Map::new(&c, pack).unwrap().at_scale(&c, SMALL).unwrap();
    Game::on(World::new(c, Arc::new(map), 7).unwrap())
}

/// Walks there along x, to within `near`.
fn go(g: &mut Game, x: i32, near: i32) {
    for _ in 0..20_000 {
        let left = x - g.pos().x;
        if left.abs() <= near {
            g.act(stand());
            return g.run(20);
        }
        let right = Axis::new(127 * left.signum() as i8);
        g.act(PlayerCommand::Move { right, forward: Axis::default(), turn: 0, jump: false, sprint: false });
        g.run(1);
    }
    panic!("stuck at {:?}", g.pos());
}

#[test]
fn two_players_build_on_a_stump_and_drink_the_dew() {
    let mut g = by_a_stump();
    let bo = g.join("Bo", 0);
    let chest = kind(g.w.content(), "chest");
    let size = size(g.w.content(), &chest).unwrap();
    let on_top = 260 * SMALL;
    // In long strides to near the stump, then a hand high and close up to it.
    go(&mut g, 3000 * SMALL - 6000, 2500);
    g.shrink();
    g.run(20);
    go(&mut g, 3000 * SMALL - 200, 100);
    g.conjure(&["plank", "nail", "iron_bar", "iron_strap", "peg", "timber_frame"]);
    let place = |x: i32, y: i32| PlayerCommand::Place {
        kind: chest.clone(),
        pos: Pos::new(x, y, 0),
        turn: QuarterTurn::new(0),
    };
    let first = 3000 * SMALL + size.x;
    // Not inside the stump, nor half over its rim.
    assert_eq!(g.attempt(place(first, 0)), Err(Refusal::Blocked {}));
    assert!(g.attempt(place(3000 * SMALL - size.x / 2 - 100, on_top)).is_err());
    g.act(place(first, on_top));
    // The other one of the team puts the next beside it.
    let me = g.me;
    g.me = bo;
    // In long strides to near the stump, then a hand high and close up to it.
    go(&mut g, 3000 * SMALL - 6000, 2500);
    g.shrink();
    g.run(20);
    go(&mut g, 3000 * SMALL - 200, 100);
    g.conjure(&["plank", "nail", "iron_bar", "iron_strap", "peg", "timber_frame"]);
    assert_eq!(g.attempt(place(first, on_top)), Err(Refusal::Blocked {}), "there stands the first");
    g.act(place(first + size.x + 200, on_top));
    for player in [me, bo] {
        g.me = player;
        go(&mut g, 12_000, 200);
        assert_eq!(g.attempt(PlayerCommand::DrinkWater {}), Err(Refusal::NotPossibleHere {}));
        go(&mut g, -3000 * SMALL, 200);
        g.run(20 * 60 * 2);
        let before = g.w.needs(player).1;
        g.act(PlayerCommand::DrinkWater {});
        assert!(g.w.needs(player).1 > before);
    }
}

#[test]
#[ignore = "needs the map that world/build_map.py makes"]
fn the_marks_of_the_greatwood_have_room_for_small_workshops() {
    let file = std::env::var("FF_MAP").expect("FF_MAP names the map pack");
    let c = easy_content(true);
    let map = Map::from_pack(&c, &std::fs::read(file).unwrap()).unwrap().at_scale(&c, SMALL).unwrap();
    let empty = ff_building::Building::default();
    // For each place: its middle in metres, how far to look about to the east and the north, how far over the ground there, in metres, and how many
    // Shaping Benches have to fit beside each other.
    let places = [
        ("in the hollow oak", (-2030.0, 1285.0), (1.2, 1.2), (-0.5, 0.3), 6),
        ("on the stump", (-2033.2, 1274.8), (1.3, 1.3), (0.5, 0.8), 4),
        ("on the fallen trunk", (-1825.0, 626.0), (7.0, 1.0), (1.5, 1.8), 12),
        ("in the fallen trunk", (-1825.0, 626.0), (7.0, 0.5), (-0.2, 0.2), 8),
        ("on the old wall", (-2083.0, 920.0), (0.9, 6.5), (2.1, 2.5), 8),
        ("in the saw shed", (-2050.0, 1285.0), (3.0, 3.0), (0.2, 0.4), 10),
        ("up on the iron ridge", (-133.2, 2142.5), (3.5, 2.5), (4.7, 4.9), 8),
        ("on the viaduct", (1906.0, 690.0), (5.0, 1.0), (4.1, 4.3), 5),
        ("on the dye terraces", (1132.0, -1739.0), (5.5, 3.0), (0.4, 1.4), 20),
        ("on the tar landing", (-1337.5, -1859.2), (4.4, 2.0), (0.5, 0.7), 10),
    ];
    let bench = kind(&c, "shaping_bench");
    let wide = size(&c, &bench).unwrap();
    for (name, (x, z), (east, north), (low, high), least) in places {
        let mm = |v: f64| (v * 1000.0) as i32 * SMALL;
        let ground = map.height(mm(x), mm(z));
        let mut stand: Vec<Box3> = vec![];
        for dz in (-mm(north)..=mm(north)).step_by(1000) {
            for dx in (-mm(east)..=mm(east)).step_by(1000) {
                let (x, z) = (mm(x) + dx, mm(z) + dz);
                // What a hand that points there from above finds: the highest thing that bears within this storey.
                let y = map.bearing(Pos::new(x, ground + mm(high), z));
                if !(ground + mm(low)..=ground + mm(high)).contains(&y) {
                    continue;
                }
                let pos = Pos::new(x, y, z);
                let space = Box3::standing(pos, wide, 0);
                if stand.iter().all(|s| !s.overlaps(&space))
                    && empty.may_stand(&c, &map, &[], &bench, pos, 0, false).is_ok()
                {
                    stand.push(space);
                }
            }
        }
        println!("{name}: {}", stand.len());
        assert!(stand.len() >= least, "{name}: room for {} only", stand.len());
    }
}
