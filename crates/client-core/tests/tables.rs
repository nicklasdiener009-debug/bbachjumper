//! The tables of the C interface for land, catalogue and team, read as an engine reads them.
#![allow(unsafe_code)]

use ff_api::{Filter, Ground, PlayerCommand, Refusal};
use ff_base::{Pos, Reader, Wire};
use ff_client_core::c::*;
use ff_client_core::content;
use ff_factory::State;
use ff_terrain::{Map, CELL_MM, TILE_MM};
use std::collections::BTreeMap;
use std::ffi::{c_char, CStr};
use std::mem::{offset_of, zeroed};

fn list<'a, T>(from: *const T, count: usize) -> &'a [T] {
    if count == 0 {
        return &[];
    }
    unsafe { std::slice::from_raw_parts(from, count) }
}

fn text<'a>(from: *const c_char) -> &'a str {
    unsafe { CStr::from_ptr(from) }.to_str().unwrap()
}

fn open(map: Option<&[u8]>) -> Result<*mut FfClient, String> {
    let mut why = [0 as c_char; 200];
    let mut how: FfOpen = unsafe { zeroed() };
    how.size = size_of::<FfOpen>() as u32;
    if let Some(map) = map {
        (how.map, how.map_size) = (map.as_ptr(), map.len());
    }
    let client = unsafe { ff_open(ff_version(), &how, why.as_mut_ptr(), why.len()) };
    if client.is_null() {
        return Err(text(why.as_ptr()).into());
    }
    Ok(client)
}

/// The three corners of the triangle a place lies on, as the header tells an engine to
/// split the squares, and the height there.
fn drawn(points: &[f32], side: usize, cell: f64, x: f64, z: f64) -> f64 {
    let (c, r) = ((x / cell) as usize, (z / cell) as usize);
    let (fx, fz) = (x / cell - c as f64, z / cell - r as f64);
    let at = |r: usize, c: usize| f64::from(points[r * side + c]);
    let (a, d) = (at(r, c), at(r + 1, c + 1));
    if fx >= fz {
        let b = at(r, c + 1);
        a + (b - a) * fx + (d - b) * fz
    } else {
        let b = at(r + 1, c);
        a + (b - a) * fz + (d - b) * fx
    }
}

/// Every tile of a map with water and trees, seen through the tables, is the land that the
/// simulation walks on.
fn same_land(client: *mut FfClient, map: &Map) -> (usize, usize) {
    let face = unsafe { &*ff_land(client) };
    let land = map.land();
    assert_eq!((face.tiles as usize, face.corner * 1000.0), (land.side(), f64::from(land.corner_mm())));
    let kinds = list(face.thing_kinds, face.thing_kind_count);
    let names: Vec<&str> = kinds.iter().map(|k| text(k.id)).collect();
    assert_eq!(names, land.thing_kinds().iter().map(|k| k.name.as_str()).collect::<Vec<_>>());
    let ores = list(face.ores, face.ore_count);
    assert_eq!(ores.len(), map.deposits().count());
    for (face, (id, ore)) in ores.iter().zip(map.deposits()) {
        let pos = Pos::new(face.pos.x, face.pos.y, face.pos.z);
        assert_eq!((face.number, face.resource), (id.0.into(), ore.resource.0.into()));
        assert_eq!((pos, face.purity, face.site), (ore.pos, ore.purity_pct.into(), ore.site.0.into()));
    }

    let last = land.corner_mm() + (land.points() as i32 - 1) * CELL_MM;
    let (mut wet, mut things) = (0, 0);
    for row in 0..face.tiles {
        for column in 0..face.tiles {
            let tile = unsafe { &*ff_tile(client, column, row) };
            assert_eq!((tile.column, tile.row), (column, row));
            let (heights, water) = (list(tile.heights, 65 * 65), list(tile.water, 17 * 17));
            let ground = list(tile.ground, 65 * 65);
            let from = |n: u32| land.corner_mm() + n as i32 * TILE_MM;
            // 7 and 11 have nothing in common with the grid: corners, edges and both triangles.
            for z in (0..=TILE_MM).step_by(2750) {
                for x in (0..=TILE_MM).step_by(1750) {
                    let (wx, wz) = ((from(column) + x).min(last), (from(row) + z).min(last));
                    let edge = f64::from(TILE_MM) / 1000.0 - 0.000_001;
                    let (mx, mz) = (f64::from(wx - from(column)) / 1000.0, f64::from(wz - from(row)) / 1000.0);
                    let (mx, mz) = (mx.min(edge), mz.min(edge));
                    let height = drawn(heights, 65, 2.0, mx, mz) * 1000.0;
                    assert!((height - f64::from(map.height(wx, wz))).abs() < 1.1, "{wx} {wz}: {height}");
                    let nearest = |m: f64| (m / 2.0).round() as usize;
                    let kind = ground[nearest(mz) * 65 + nearest(mx)];
                    if x % CELL_MM != CELL_MM / 2 && z % CELL_MM != CELL_MM / 2 {
                        assert_eq!(kind, land.ground(wx, wz) as u8, "{wx} {wz}");
                    }
                    let (c, r) = ((mx / 8.0) as usize, (mz / 8.0) as usize);
                    let corners = [r * 17 + c, r * 17 + c + 1, r * 17 + c + 17, r * 17 + c + 18];
                    let dry = corners.iter().any(|i| water[*i] < -99_999.0);
                    let level = (!dry).then(|| drawn(water, 17, 8.0, mx, mz) * 1000.0);
                    match (land.water(wx, wz), level) {
                        (Some(w), Some(l)) => {
                            assert!((f64::from(w) - l).abs() < 1.1);
                            wet += 1;
                        }
                        (Some(_), None) => panic!("water is missing at {wx} {wz}"),
                        // The land hides it.
                        (None, Some(l)) => assert!(l <= f64::from(map.height(wx, wz)) + 1.1),
                        (None, None) => {}
                    }
                }
            }
            for (face, thing) in
                list(tile.things, tile.thing_count).iter().zip(land.things(column as usize, row as usize))
            {
                let (x, z) = (from(column) + i32::from(thing.x_cm) * 10, from(row) + i32::from(thing.z_cm) * 10);
                let near = |a: f32, b: i32| (f64::from(a) * 1000.0 - f64::from(b)).abs() < 0.6;
                assert!(near(face.x, x) && near(face.y, map.height(x, z)) && near(face.z, z));
                assert_eq!((face.kind, face.turn * 256.0), (thing.kind.into(), f32::from(thing.turn)));
                assert!((face.scale * 100.0 - f32::from(thing.size_pct)).abs() < 0.01);
                things += 1;
            }
            assert_eq!(tile.thing_count, land.things(column as usize, row as usize).len());
        }
    }
    assert!(unsafe { ff_tile(client, face.tiles, 0) }.is_null());
    (wet, things)
}

#[test]
fn the_land_is_drawn_as_it_is_walked_on() {
    let content = content().unwrap();
    let client = open(None).unwrap();
    same_land(client, &Map::test_map(&content));
    unsafe { ff_close(client) };

    let pack = example();
    let client = open(Some(&pack)).unwrap();
    let (wet, things) = same_land(client, &Map::from_pack(&content, &pack).unwrap());
    assert!(wet > 100 && things > 3, "{wet} {things}");
    unsafe { ff_close(client) };
    assert!(open(Some(&pack[..100])).unwrap_err().contains("map"));
}

/// The example of the terrain area, which has everything a map can have, with resources of
/// today's content.
fn example() -> Vec<u8> {
    let mut pack = ff_terrain::Pack::read(include_bytes!("../../terrain/tests/golden.ffmap")).unwrap();
    let names = content().unwrap().resources.into_iter().map(|r| r.id);
    pack.resources = names.take(pack.resources.len()).collect();
    pack.write()
}

#[test]
fn the_catalogue_says_what_the_content_says() {
    let content = content().unwrap();
    let client = open(None).unwrap();
    let c = unsafe { &*ff_catalogue(client) };
    let (all, items) = (list(c.buildables, c.buildable_count), list(c.items, c.item_count));
    assert_eq!(all.len(), content.machines.len() + content.transports.len() + content.structures.len());
    let find = |key: &str| all.iter().find(|b| text(b.key) == key).unwrap();

    let id = content.find_machine("hearth").unwrap();
    let (hearth, truth) = (find("hearth"), content.machine(id).unwrap());
    assert_eq!((hearth.list, hearth.id, hearth.unlocked, text(hearth.name)), (3, id.0.into(), 1, "Smelting Hearth"));
    assert_eq!((hearth.extent.x, hearth.extent.y, hearth.extent.z), (truth.size.x, truth.size.y, truth.size.z));
    let ports = list(hearth.ports, hearth.port_count);
    assert_eq!(ports.len(), truth.ports.len());
    for (face, port) in ports.iter().zip(&truth.ports) {
        assert_eq!((face.pos.x, face.way.z), (port.pos.x, port.out.z));
        assert_eq!(face.out == 1, port.flow == ff_content::Flow::Out);
    }
    let cost: Vec<_> = list(hearth.cost, hearth.cost_count).iter().map(|s| (s.item, s.amount)).collect();
    assert_eq!(cost, truth.build_cost.iter().map(|(i, n)| (i32::from(i.0), *n)).collect::<Vec<_>>());
    let belt = find("belt_1");
    assert_eq!((belt.sort, belt.per_minute, belt.extent.x, belt.list), (11, 60, 0, 4));
    assert!(find("splitter").extent.x > 0 && find("plank_floor").health > 0);

    assert_eq!(items.len(), content.items.len());
    let recipe = &list(c.recipes, c.recipe_count)[usize::from(content.find_recipe("iron_bar").unwrap().0)];
    assert_eq!((text(recipe.key), text(recipe.name), recipe.milliseconds), ("iron_bar", "Iron Bar", 4000));
    let input = &list(recipe.inputs, recipe.input_count)[0];
    assert_eq!((text(items[input.item as usize].name), input.amount), ("Iron Ore", 3));
    assert_eq!(list(recipe.machines, recipe.machine_count), [i32::from(id.0)]);

    let (unlocks, stages) = (list(c.unlocks, c.unlock_count), list(c.stages, c.stage_count));
    assert!(unlocks.iter().all(|u| u.state == 2), "nothing is locked here");
    let first = stages.iter().min_by_key(|s| s.order).unwrap();
    let team = unsafe { &*(*ff_frame(client)).team };
    assert_eq!(text(stages[team.stage as usize].key), text(first.key));
    let gives: usize = content.unlocks.iter().map(|u| u.recipes.len() + u.machines.len()).sum();
    assert!(unlocks.iter().map(|u| u.give_count).sum::<usize>() > gives);
    unsafe { ff_close(client) };
}

/// An engine built with an older header passes shorter structs. What they lack is 0.
#[test]
fn an_older_header_still_works() {
    let mut how: FfOpen = unsafe { zeroed() };
    // Not part of what the older engine knows, so it must not be read.
    how.map = std::ptr::dangling::<u8>();
    for (size, good) in
        [(offset_of!(FfOpen, map), true), (offset_of!(FfOpen, map) - 8, false), (4000, false), (0, false)]
    {
        how.size = size as u32;
        let client = unsafe { ff_open(ff_version(), &how, std::ptr::null_mut(), 0) };
        assert_eq!(!client.is_null(), good, "{size}");
        unsafe { ff_close(client) };
    }
}

/// The numbers that the header gives to names.
fn header() -> BTreeMap<&'static str, i32> {
    let words =
        include_str!("../include/ff_client.h").split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '=');
    let words: Vec<_> = words.filter(|w| !w.is_empty()).collect();
    let named = words.windows(3).filter(|w| w[0].starts_with("FF_") && w[1] == "=");
    named.filter_map(|w| Some((w[0], w[2].parse().ok()?))).collect()
}

/// `NoRoom {}` as `FF_NO_ROOM`.
fn constant(before: &str, value: &impl std::fmt::Debug) -> String {
    let mut name = String::from(before);
    for c in format!("{value:?}").chars().take_while(char::is_ascii_alphanumeric) {
        if c.is_ascii_uppercase() {
            name.push('_');
        }
        name.push(c.to_ascii_uppercase());
    }
    name
}

/// All variants with these numbers, each with whatever fields.
fn all<T: Wire>(tags: std::ops::Range<u8>) -> Vec<(u8, T)> {
    let any = |tag| T::get(&mut Reader::new(&[&[tag][..], &[1; 60]].concat())).ok();
    tags.filter_map(|tag| Some((tag, any(tag)?))).collect()
}

#[test]
fn the_header_names_everything_by_its_number() {
    let header = header();
    let says = |name: String, number: i32| assert_eq!(header.get(name.as_str()), Some(&number), "{name}");

    let refusals = all::<Refusal>(0..u8::MAX);
    refusals.iter().for_each(|(tag, why)| says(constant("FF", why), i32::from(*tag)));
    let filters = all::<Filter>(0..u8::MAX);
    filters.iter().for_each(|(tag, lets)| says(constant("FF_LETS", lets), i32::from(*tag)));
    // Those for raids, from 20 on, are not in the interface yet.
    let commands = all::<PlayerCommand>(0..20);
    for (tag, command) in &commands {
        let name = if *tag == 10 { "FF_CRAFT".into() } else { constant("FF", command) };
        says(name, i32::from(*tag));
    }
    assert_eq!((refusals.len(), filters.len(), commands.len()), (23, 6, 19));

    // The compiler asks for a new state here, and then it belongs into the list too.
    let last = |s| match s {
        State::NoFuel => true,
        State::Rests | State::Runs | State::WaitsForInput | State::OutputFull | State::NoPower => false,
        State::SwitchedOff | State::NoRecipe | State::Slowed | State::PinBroken => false,
        State::NoExit | State::NotConnected => false,
    };
    let states = [
        State::Rests,
        State::Runs,
        State::WaitsForInput,
        State::OutputFull,
        State::NoPower,
        State::SwitchedOff,
        State::NoRecipe,
        State::Slowed,
        State::PinBroken,
        State::NoExit,
        State::NotConnected,
        State::NoFuel,
    ];
    (0..).zip(states).for_each(|(number, s)| {
        assert_eq!((s as i32, last(s)), (number, number == 11));
        says(constant("FF", &s), number);
    });
}
