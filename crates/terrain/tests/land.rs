use ff_api::{Box3, Ground, SiteId, Solids, TeamId};
use ff_base::{Bad, Pos, Rng, Wire};
use ff_content::Content;
use ff_terrain::*;
use std::path::Path;

fn content() -> Content {
    Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap()
}

/// The small pack that `world/make_test_pack.py` wrote: hills, a lake, trees, two sites.
const GOLDEN: &[u8] = include_bytes!("golden.ffmap");

fn golden() -> Pack {
    Pack::read(GOLDEN).unwrap()
}

#[test]
fn the_tool_and_the_game_write_the_same_bytes() {
    assert!(golden().write() == GOLDEN);
}

#[test]
fn golden_values() {
    let map = Map::from_pack(&content(), GOLDEN).unwrap();
    assert_eq!(map.sites(), 2);
    assert_eq!(map.regions(), ["iron_hills"]);
    assert_eq!(map.site(SiteId(1)).unwrap().id, "second");
    let land = map.land();
    // The tool made these heights with x/40 + z/100 (m) plus a lake bed in the middle.
    assert_eq!(land.height(-100_000, 50_000), -2000);
    assert_eq!(land.height(-99_000, 50_000), -1975); // half way between two points
    assert_eq!(land.height(0, 0), -3000);
    assert_eq!(land.water(0, 0), Some(500));
    assert_eq!(land.water(100_000, 100_000), None);
    assert_eq!(land.ground(0, 0), Kind::Bed);
    assert_eq!(land.ground(100_000, 0), Kind::Grass);
    assert_eq!(land.home_of(-100_000, 0), Some(0));
    assert_eq!(land.home_of(100_000, 0), None);
    assert_eq!(land.country_of(100_000, 0), Some(0));
    let ore = map.deposits().next().unwrap().1;
    assert_eq!(content().resource(ore.resource).unwrap().id, "iron_ore_vein");
    assert_eq!(ore.pos.y, land.height(ore.pos.x, ore.pos.z));
    assert_eq!(map.start(TeamId(0)), map.start(TeamId(1)));
}

#[test]
fn corners_are_exact_and_squares_are_two_flat_triangles() {
    let mut rng = Rng::new(3, "land test");
    let rough: Vec<i32> = (0..128 * 128).map(|_| rng.below(3000) as i32 - 1500).collect();
    let land = Land::made_up(2, |x, z| rough[((z + 128_000) / 2000 * 128 + (x + 128_000) / 2000) as usize]);
    let at = |c: i32, r: i32| (c * 2000 - 128_000, r * 2000 - 128_000);
    for _ in 0..20_000 {
        let (c, r) = (rng.below(127) as i32, rng.below(127) as i32);
        let corner = |c: i32, r: i32| i64::from(rough[(r * 128 + c) as usize]) * 10;
        let (x0, z0) = at(c, r);
        assert_eq!(i64::from(land.height(x0, z0)), corner(c, r));
        let (fx, fz) = (rng.below(2000) as i32, rng.below(2000) as i32);
        let (a, b, d) = if fx >= fz {
            (corner(c, r), corner(c + 1, r), corner(c + 1, r + 1))
        } else {
            (corner(c, r), corner(c, r + 1), corner(c + 1, r + 1))
        };
        let (near, far) = (i64::from(fx.max(fz)), i64::from(fx.min(fz)));
        let exact = a * 2000 + (b - a) * near + (d - b) * far;
        assert_eq!(i64::from(land.height(x0 + fx, z0 + fz)), exact.div_euclid(2000));
    }
}

#[test]
fn never_steps_between_neighbours() {
    // Walking a millimetre never changes the height by more than the steepest slope allows.
    let land = golden().land;
    let mut rng = Rng::new(4, "land test");
    for _ in 0..50_000 {
        let (x, z) = (rng.below(250_000) as i32 - 128_000, rng.below(250_000) as i32 - 128_000);
        let h = land.height(x, z);
        for (dx, dz) in [(1, 0), (0, 1), (1, 1)] {
            assert!((land.height(x + dx, z + dz) - h).abs() <= 5, "{x} {z}");
        }
    }
}

#[test]
fn outside_goes_on_as_at_the_edge() {
    let map = Map::from_pack(&content(), GOLDEN).unwrap();
    for (x, z) in [(i32::MIN, i32::MIN), (i32::MAX, 0), (0, i32::MAX), (-128_001, 0), (126_001, 0)] {
        assert!(!map.inside(x, z));
        let land = map.land();
        assert_eq!(map.height(x, z), land.height(x.clamp(-128_000, 126_000), z.clamp(-128_000, 126_000)));
        land.water(x, z);
        land.slope(x, z);
        land.ground(x, z);
        land.home_of(x, z);
        map.site_at(x, z);
    }
    assert!(map.inside(-128_000, 126_000));
}

#[test]
fn slope_in_thousandths() {
    let land = Land::made_up(1, |x, _| x / 10);
    assert_eq!(land.slope(1234, 777), 1000);
    assert_eq!(Land::made_up(1, |_, _| 700).slope(0, 0), 0);
}

#[test]
fn slope_ground_and_water_on_uneven_land() {
    // One square lifted at its south-east corner only: its two triangles differ.
    let land = Land::made_up(1, |x, z| if (x, z) == (2000, 0) { 100 } else { 0 });
    assert_eq!((land.slope(1500, 500), land.slope(500, 1500)), (707, 0));
    assert_eq!(land.height(1500, 500), 500);
    // The edge line belongs to the last square.
    let cliff = Land::made_up(1, |x, z| if x == 62_000 { 200 } else { 0 } + if z == 62_000 { 400 } else { 0 });
    assert_eq!((cliff.slope(62_000, 0), cliff.slope(0, 62_000)), (1000, 2000));

    let land = golden().land;
    // The lake bed is the square of points from -24 m to 24 m; the nearest point counts.
    for (x, z, kind) in [
        (24_999, 0, Kind::Bed),
        (25_000, 0, Kind::Grass),
        (0, 24_999, Kind::Bed),
        (0, 25_000, Kind::Grass),
        (-25_000, 0, Kind::Bed),
        (-25_001, 0, Kind::Grass),
        (0, -25_000, Kind::Bed),
        (0, -25_001, Kind::Grass),
    ] {
        assert_eq!(land.ground(x, z), kind, "{x} {z}");
    }
    // Water needs all four corners of its square of 8 m.
    for (x, z) in [(23_999, 0), (0, 23_999), (-24_000, -24_000)] {
        assert_eq!(land.water(x, z), Some(500), "{x} {z}");
    }
    for (x, z) in [(24_001, 0), (0, 24_001), (-24_001, 0), (0, -24_001), (25_000, 25_000)] {
        assert_eq!(land.water(x, z), None, "{x} {z}");
    }
}

#[test]
fn sloping_water_uses_the_right_corners() {
    // A pack made by hand: flat land, water levels that rise to the east only.
    let map = golden();
    let mut land = Land::made_up(1, |_, _| 0);
    land.set_water(|x, _| Some(100 + x / 80));
    assert_eq!(land.water(6000, 2000), Some(1750));
    assert_eq!(land.water(2000, 6000), Some(1250));
    assert_eq!(Pack::read(&Pack { land: land.clone(), ..Pack::bare(map.land) }.write()).unwrap().land, land);
}

#[test]
fn the_box_of_a_tree() {
    let pack = golden();
    let kinds: Vec<_> = pack.land.thing_kinds().iter().map(|k| (k.name.as_str(), k.half_mm, k.height_mm)).collect();
    assert_eq!(kinds[0], ("oak", 350, 6000));
    let (tile, tree) = (0..4)
        .flat_map(|i| pack.land.things(i % 2, i / 2).iter().map(move |t| (i as i32, t)))
        .find(|(_, t)| t.kind == 0 && t.size_pct != 100)
        .unwrap();
    let x = (tile % 2 - 1) * 128_000 + i32::from(tree.x_cm) * 10;
    let z = (tile / 2 - 1) * 128_000 + i32::from(tree.z_cm) * 10;
    let (half, high) = (350 * i32::from(tree.size_pct) / 100, 6000 * i32::from(tree.size_pct) / 100);
    let foot = pack.land.height(x, z);
    let expected =
        Box3 { low: Pos::new(x - half, foot - half, z - half), high: Pos::new(x + half, foot + high, z + half) };
    let mut found = vec![];
    pack.land.solids(&Box3::standing(Pos::new(x, foot, z), Pos::new(2, 2, 2), 0), &mut |b| found.push(*b));
    assert!(found.contains(&expected), "{found:?} lacks {expected:?}");
}

#[test]
fn trees_and_rocks_like_a_plain_search() {
    let pack = golden();
    let land = &pack.land;
    let all = {
        let mut all = vec![];
        let far = Pos::new(1 << 30, 1 << 30, 1 << 30);
        let everything = Box3 { low: Pos::new(-far.x, -far.y, -far.z), high: far };
        land.solids(&everything, &mut |b| all.push(*b));
        all
    };
    let solid = |t: &&Thing| land.thing_kinds()[usize::from(t.kind)].half_mm > 0;
    let stored: usize = (0..4).map(|i| land.things(i % 2, i / 2).iter().filter(solid).count()).sum();
    assert_eq!(all.len(), stored);
    assert!(stored > 300);
    let mut rng = Rng::new(5, "land test");
    let mut hits = 0;
    for _ in 0..5000 {
        let (x, z) = (rng.below(270_000) as i32 - 135_000, rng.below(270_000) as i32 - 135_000);
        let size = Pos::new(1 + rng.below(9000) as i32, 1 + rng.below(9000) as i32, 1 + rng.below(9000) as i32);
        let area = Box3::standing(land.on_ground(x, z), size, 0);
        let mut found = vec![];
        land.solids(&area, &mut |b| found.push(*b));
        let plain: Vec<_> = all.iter().filter(|b| b.overlaps(&area)).copied().collect();
        assert_eq!(found, plain);
        hits += found.len();
    }
    assert!(hits > 500);
}

#[test]
fn solids_of_a_map_are_its_trees() {
    let map = Map::from_pack(&content(), GOLDEN).unwrap();
    let mut n = 0;
    let all = Box3 { low: Pos::new(-200_000, -99_000, -200_000), high: Pos::new(200_000, 99_000, 200_000) };
    map.solids(&all, &mut |_| n += 1);
    assert!(n > 300);
}

#[test]
fn damaged_packs_are_refused_and_never_panic() {
    let mut rng = Rng::new(6, "land test");
    for n in (0..GOLDEN.len()).step_by(397).chain(0..300) {
        assert!(Pack::read(&GOLDEN[..n]).is_err(), "cut off at {n}");
    }
    let mut accepted = 0;
    for _ in 0..3000 {
        let mut bytes = GOLDEN.to_vec();
        // Half of the damage goes into the head, where the lists are.
        let reach = if rng.below(2) == 0 { 400 } else { bytes.len() as u64 };
        for _ in 0..=rng.below(3) {
            bytes[rng.below(reach) as usize] = rng.below(256) as u8;
        }
        if let Ok(pack) = Pack::read(&bytes) {
            accepted += 1;
            assert!(pack.write() == bytes, "two encodings for one pack");
            let far = pack.land.height(i32::MAX, i32::MIN);
            pack.land.solids(&Box3::standing(Pos::new(0, far, 0), Pos::new(9000, 9000, 9000), 0), &mut |_| ());
        }
    }
    assert!(accepted > 100);
    let mut long = GOLDEN.to_vec();
    long.push(0);
    assert_eq!(Pack::read(&long), Err(Bad::Long));
}

#[test]
fn a_tiny_forged_file_cannot_reserve_much() {
    let mut bytes = b"FFMP\x01\x00".to_vec();
    64u16.put(&mut bytes);
    for n in [10, 4113] {
        bytes.resize(8 + n, 0);
        assert_eq!(Pack::read(&bytes), Err(Bad::Short));
    }
}

#[test]
fn numbers_out_of_range_are_refused() {
    let bytes = golden().write();
    // The base stands after magic, version and side.
    for base in [i32::MIN, -1_000_001, 1_000_001, i32::MAX] {
        let mut forged = bytes[..7].to_vec();
        base.put(&mut forged);
        forged.extend_from_slice(&bytes[7 + golden().land.base_cm().to_bytes().len()..]);
        assert_eq!(Pack::read(&forged), Err(Bad::Value), "{base}");
    }
    let refused = |change: &dyn Fn(&mut Pack)| {
        let mut pack = golden();
        change(&mut pack);
        assert_eq!(Pack::read(&pack.write()), Err(Bad::Value));
    };
    refused(&|p| p.deposits = vec![p.deposits[0]; 65_535]);
    refused(&|p| p.starts = vec![0; 65_535]);
    refused(&|p| p.starts = vec![2]);
    refused(&|p| p.sites[0].region = 2);
    refused(&|p| p.sites[0].x = 126_001);
    refused(&|p| p.deposits[0].site = 2);
    refused(&|p| p.roads[0][0].0 = i32::MAX);
}

#[test]
fn bushes_are_found_by_their_foot_and_stop_nobody() {
    let mut land = Land::made_up(2, |x, _| x / 40);
    land.plant("oak", 350, 6000, 0, 0);
    land.plant("bramble", 0, 0, 1000, -2000);
    land.plant("hazel", 0, 0, 3000, -2000);
    let everywhere = Box3 { low: Pos::new(-100_000, -100_000, -100_000), high: Pos::new(100_000, 100_000, 100_000) };
    let found = |area: &Box3| {
        let mut found = vec![];
        land.growing(area, &mut |kind, foot| found.push((kind.name.clone(), foot)));
        found
    };
    let bramble = ("bramble".to_string(), land.on_ground(1000, -2000));
    assert_eq!(found(&everywhere), [bramble.clone(), ("hazel".to_string(), land.on_ground(3000, -2000))]);
    let mut small = Box3 { low: bramble.1, high: bramble.1 };
    assert_eq!(found(&small), [bramble]);
    small.low.x += 1;
    small.high.x += 1;
    assert_eq!(found(&small), []);
    let mut stands = vec![];
    land.standing(&everywhere, &mut |kind, _, _| stands.push(kind.name.clone()));
    assert_eq!(stands, ["oak"]);

    // The tool writes them too.
    let mut many = 0;
    golden().land.growing(
        &Box3 { low: Pos::new(-1 << 30, -1 << 30, -1 << 30), high: Pos::new(1 << 30, 1 << 30, 1 << 30) },
        &mut |_, _| many += 1,
    );
    assert_eq!(many, 60);
}

#[test]
fn as_many_ore_places_as_allowed_can_be_counted() {
    let mut pack = golden();
    pack.deposits = vec![pack.deposits[0]; 65_534];
    let map = Map::from_pack(&content(), &pack.write()).unwrap();
    let mut n = 0;
    for _ in map.deposits() {
        n += 1;
    }
    assert_eq!(n, 65_534);
}

#[test]
fn unknown_resources_are_refused() {
    let mut pack = golden();
    pack.resources[0] = "moon_dust".into();
    assert_eq!(Map::from_pack(&content(), &pack.write()), Err(Bad::Value));
}

#[test]
fn a_place_belongs_to_the_nearest_site() {
    let map = Map::from_pack(&content(), GOLDEN).unwrap();
    for i in 0..map.sites() {
        let s = map.site(SiteId(i)).unwrap();
        assert_eq!(map.site_at(s.x, s.z), SiteId(i));
    }
}

/// A land of twelve steps to the millimetre is the same land, seen twelve times finer.
#[test]
fn a_finer_land_is_the_same_land() {
    const N: i32 = 12;
    let c = content();
    for plain in [Map::from_pack(&c, GOLDEN).unwrap(), Map::test_map(&c)] {
        let fine = plain.at_scale(&c, N).unwrap();
        assert_eq!((plain.scale(), fine.scale(), fine.land().edge()), (1, N, plain.land().edge() * N));
        assert!(fine.to_pack() == plain.to_pack(), "the pack is the same at every scale");
        assert!(fine.at_scale(&c, 1).unwrap() == plain);
        let big = |p: Pos| Pos::new(p.x * N, p.y * N, p.z * N);
        let mut rng = Rng::new(5, "fine land");
        let edge = plain.land().edge() as u64;
        for _ in 0..4000 {
            let (x, z) = (rng.below(2 * edge) as i32 - edge as i32, rng.below(2 * edge) as i32 - edge as i32);
            let (a, b) = (plain.land(), fine.land());
            // Finer, so up to one of the old millimetres more, never less.
            assert!((0..N).contains(&(b.height(x * N, z * N) - a.height(x, z) * N)), "height at {x}, {z}");
            match (a.water(x, z), b.water(x * N, z * N)) {
                (Some(a), Some(b)) => assert!((0..N).contains(&(b - a * N)), "water at {x}, {z}"),
                // At the very shore one of the two may still be dry.
                (None, Some(w)) | (Some(w), None) => {
                    let w = if a.water(x, z).is_some() { w * N } else { w };
                    assert!((w - b.height(x * N, z * N)).abs() <= 2 * N, "shore at {x}, {z}");
                }
                (None, None) => {}
            }
            assert_eq!(a.slope(x, z), b.slope(x * N, z * N));
            assert_eq!(a.ground(x, z), b.ground(x * N, z * N));
            assert_eq!(a.country_of(x, z), b.country_of(x * N, z * N));
            assert_eq!(a.inside(x, z), b.inside(x * N, z * N));
            assert_eq!(plain.site_at(x, z), fine.site_at(x * N, z * N));
            let at = a.on_ground(x, z);
            assert_eq!(plain.river_point(at), fine.river_point(big(at)));
            let count = |m: &Map, low: Pos, high: Pos| {
                let mut many = 0;
                m.solids(&Box3 { low, high }, &mut |_| many += 1);
                many
            };
            // A mine keeps its own size, so what stands over and in it is counted below.
            if plain.mines().iter().any(|m| m.middle.distance(Pos { y: m.middle.y, ..at }) < 60_000) {
                continue;
            }
            let (low, high) = (at.plus(Pos::new(-9000, -9000, -9000)), at.plus(Pos::new(9000, 9000, 9000)));
            assert_eq!(count(&plain, low, high), count(&fine, big(low), big(high)), "solids at {x}, {z}");
        }
        // Bushes stand where they stood, and are found by their foot there, too.
        let bushes = |m: &Map, area: &Box3| {
            let mut found = vec![];
            m.land().growing(area, &mut |kind, foot| found.push((kind.name.clone(), foot)));
            found
        };
        let all = Box3 { low: Pos::new(-1 << 30, -1 << 30, -1 << 30), high: Pos::new(1 << 30, 1 << 30, 1 << 30) };
        let (one, other) = (bushes(&plain, &all), bushes(&fine, &all));
        assert_eq!(one.len(), other.len());
        for ((name, a), (same, b)) in one.iter().zip(&other) {
            assert_eq!((name, a.x * N, a.z * N), (same, b.x, b.z));
            assert!(bushes(&fine, &Box3 { low: *b, high: *b }).contains(&(name.clone(), *b)));
        }
        for ((_, a), (_, b)) in plain.deposits().zip(fine.deposits()) {
            assert_eq!((a.resource, plain.storey(a.pos)), (b.resource, fine.storey(b.pos)));
            if plain.storey(a.pos) == 0 {
                assert_eq!((a.pos.x * N, a.pos.z * N), (b.pos.x, b.pos.z));
            }
        }
        // A mine is as big as what is built in it, and its mouth lies where it lay.
        for (a, b) in plain.mines().iter().zip(fine.mines()) {
            let (one, other) = (a.shaft_at(0), b.shaft_at(0));
            assert_eq!((one.x * N, one.z * N), (other.x, other.z));
            assert!((0..N).contains(&(b.middle.y - a.middle.y * N)));
            assert_eq!(a.middle.y - a.floor_of(3), b.middle.y - b.floor_of(3));
            let down = fine.cage_ride(b.shaft_at(b.middle.y)).flatten().unwrap();
            assert_eq!((fine.storey(down), down.y), (1, b.floor_of(1)));
        }
        assert_eq!(plain.drawn_blocks().all().len(), fine.drawn_blocks().all().len());
        assert_eq!(plain.great_clock().map(big), fine.great_clock().map(|p| big(Pos::new(p.x / N, p.y / N, p.z / N))));
    }
}

/// A small body walks on a smooth slope, not on stairs of a millimetre of the landscape.
#[test]
fn a_finer_land_has_no_stairs() {
    let c = content();
    let fine = Map::test_map(&c).at_scale(&c, 12).unwrap();
    for x in -40_000..40_000 {
        let rise = fine.land().height(x + 1, 777) - fine.land().height(x, 777);
        assert!(rise.abs() <= 2, "{rise} at {x}");
    }
}

/// Where the land is larger than what is built on it, a tree is a landmark: nothing goes into it, and its stump stays.
#[test]
fn a_stump_of_a_large_land_holds_what_is_built_against_it() {
    let c = content();
    for (scale, stays) in [(1, false), (12, true)] {
        let mut map = Map::test_map(&c).at_scale(&c, scale).unwrap();
        let (x, z) = (4000 * scale, 4000 * scale);
        map.plant("dead_tree", x, z);
        let foot = map.land().on_ground(x, z);
        let space =
            |up: i32| Box3 { low: foot.plus(Pos::new(-100, up, -100)), high: foot.plus(Pos::new(100, up + 200, 100)) };
        let met = |felled: &Felled, up: i32| {
            let cleared = Cleared { map: &map, felled };
            let mut met = false;
            cleared.solids(&space(up), &mut |_| met = true);
            (met, cleared.taken(&space(up)))
        };
        let down: Felled = [(foot.x, foot.y, foot.z)].into();
        assert_eq!(met(&Felled::new(), 100), (true, stays), "standing, at {scale}");
        assert_eq!(met(&down, 100 * scale), (stays, stays), "its stump, at {scale}");
        assert_eq!(met(&down, 1000 * scale), (false, false), "above the stump, at {scale}");
    }
}

#[test]
fn roads_water_and_what_stands_from_the_start_stay_public() {
    let c = content();
    let mut land = Land::made_up(4, |_, _| 0);
    land.cover_with(Kind::Road);
    let map = Map::new(&c, Pack::bare(land)).unwrap();
    assert_eq!(map.public(0, 0), Some(Public::Road));
    let over = |high: i32| Box3 { low: Pos::new(0, high, 0), high: Pos::new(4000, high + 200, 4000) };
    assert!(map.bridges(&over(2500)) && !map.bridges(&over(0)), "only with room to walk under it");
    let mut land = Land::made_up(4, |_, _| 0);
    land.cover_with(Kind::Grass);
    let map = Map::new(&c, Pack::bare(land)).unwrap();
    assert_eq!(map.public(0, 0), None);
    assert!(!map.bridges(&over(2500)));
}

#[test]
fn a_land_too_large_for_its_numbers_is_refused() {
    let c = content();
    let map = Map::new(&c, Pack::bare(Land::made_up(64, |_, _| 0))).unwrap();
    assert!(map.at_scale(&c, 16).is_ok() && map.at_scale(&c, 64).is_err() && map.at_scale(&c, 0).is_err());
}

/// A stump half a metre high with a spring beside it, on flat land.
fn with_a_stump(scale: i32) -> Map {
    let content = content();
    let mut pack = Pack::bare(Land::made_up(2, |_, _| 100));
    let at = |x, y, z| Pos::new(x, 1000 + y, z);
    let stump = Block { kind: 0, low: at(-1000, -400, -1000), high: at(1000, 500, 1000) };
    let spring = Spot { kind: "spring".into(), place: "spring_0".into(), tier: 1, pos: at(5000, 0, 0) };
    pack.blocks = Blocks::new(vec!["ledge".into()], vec![stump], vec![spring]).unwrap();
    Map::new(&content, pack).unwrap().at_scale(&content, scale).unwrap()
}

#[test]
fn a_building_rests_on_a_stump_and_a_body_drinks_at_a_spring_at_every_scale() {
    for scale in [1, 12] {
        let map = with_a_stump(scale);
        let at = |x: i32, y: i32| Pos::new(x * scale, y * scale, 0);
        assert_eq!(map.bearing(at(0, 1500)), 1500 * scale, "on top of it");
        assert_eq!(map.bearing(at(0, 1000)), 1000 * scale, "what stands on the land stays there");
        assert_eq!(map.bearing(at(1001, 1500)), 1000 * scale, "beside it");
        assert_eq!(map.floor(at(0, 1500)), 1000 * scale, "bodies find their feet as before");
        let drinks = |x| map.spring(at(x, 1000), [1200 * scale, 1500 * scale]);
        assert!(drinks(4000) && !drinks(3000));
        assert!(!map.spring(at(5000, 4000), [1200 * scale, 1500 * scale]), "not from high above");
    }
}
