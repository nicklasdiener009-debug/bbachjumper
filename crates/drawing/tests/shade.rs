//! The light under roofs and crowns.

use ff_drawing::shade::{Lit, Room, CELLS, HIGH, WIDE};

const SUN: [f32; 3] = [0.6, 0.8, 0.0];

fn cell(x: usize, y: usize, z: usize) -> usize {
    (y * WIDE + z) * WIDE + x
}

/// Flat land ten metres above the bottom of a box with cells of a metre.
fn meadow() -> Room {
    let mut room = Room::new([0.0; 3], 1.0);
    room.ground(|_, _| 10.0);
    room
}

fn sky(lit: &Lit, x: usize, y: usize, z: usize) -> u8 {
    lit.sky[cell(x, y, z)][3]
}

/// Four walls of 20 cm and a roof, 8 by 8 metres inside, with a door of 2 metres to the south.
fn house(room: &mut Room, door: bool) {
    let (a, b, floor, top) = (40.0, 48.0, 10.0, 14.0);
    room.block([a - 0.2, floor, b], [b + 0.2, top, b + 0.2]);
    room.block([a - 0.2, floor, a], [a, top, b]);
    room.block([b, floor, a], [b + 0.2, top, b]);
    if door {
        room.block([a - 0.2, floor, a - 0.2], [43.0, top, a]);
        room.block([45.0, floor, a - 0.2], [b + 0.2, top, a]);
        room.block([43.0, floor + 2.0, a - 0.2], [45.0, top, a]);
    } else {
        room.block([a - 0.2, floor, a - 0.2], [b + 0.2, top, a]);
    }
    room.block([a - 0.5, top, a - 0.5], [b + 0.5, top + 0.2, b + 0.5]);
}

#[test]
fn a_meadow_sees_the_whole_sky_and_gets_light_from_below() {
    let lit = meadow().light(SUN);
    assert_eq!(lit.sky.len(), CELLS);
    let here = cell(48, 10, 48);
    assert_eq!(lit.sky[here][3], 255);
    // It comes from above, from no side.
    assert!(
        lit.sky[here][1] > 180
            && (lit.sky[here][0] as i32 - 128).abs() < 3
            && (lit.sky[here][2] as i32 - 128).abs() < 3
    );
    let back = lit.back[here];
    assert!(back[1] < 100 && (60..140).contains(&back[3]), "{back:?}");
    // Nothing comes back by night.
    assert!(meadow().light([0.0, -1.0, 0.0]).back.iter().all(|b| b[3] == 0));
}

#[test]
fn a_house_is_dark_and_its_door_lets_light_in() {
    let (mut shut, mut open) = (meadow(), meadow());
    house(&mut shut, false);
    house(&mut open, true);
    let (shut, open) = (shut.light(SUN), open.light(SUN));
    assert!(sky(&shut, 44, 11, 44) < 16, "{}", sky(&shut, 44, 11, 44));
    let row = |z: usize| (41..47).map(|x| u32::from(sky(&open, x, 11, z))).sum::<u32>() / 6;
    let (door, back) = (row(41), row(46));
    assert!(door > 15 && door > back + 5 && back > 2, "{door} {back}");
    // By the door the light comes from the south.
    assert!(open.sky[cell(44, 11, 41)][2] < 124);
    // On the roof and well beside the house nothing has changed.
    assert!(sky(&open, 44, 15, 44) > 250 && sky(&open, 70, 11, 44) > 235);
    // Beside the wall half of the sky is gone.
    assert!((110..215).contains(&sky(&open, 38, 11, 44)), "{}", sky(&open, 38, 11, 44));
}

#[test]
fn it_is_darker_under_trees() {
    let mut wood = meadow();
    for x in 0..16 {
        for z in 0..16 {
            wood.crown([x as f32 * 6.0 + 3.0, 10.0, z as f32 * 6.0 + 3.0], [1.6, 15.0], 3.4, 0.2, true);
        }
    }
    let lit = wood.light(SUN);
    let (under, over) = (sky(&lit, 48, 10, 48), sky(&lit, 48, 26, 48));
    assert!((15..120).contains(&under) && over > 245, "{under} {over}");
}

#[test]
fn deep_in_the_land_it_is_dark_and_a_hollow_with_a_shaft_is_not() {
    let make = |shaft: bool| {
        let mut room = Room::new([0.0; 3], 1.0);
        room.ground(|_, _| 30.0);
        room.hollow(|low, high| {
            let hall = low[1] >= 5.0
                && high[1] <= 9.0
                && low[0] >= 40.0
                && high[0] <= 56.0
                && low[2] >= 40.0
                && high[2] <= 56.0;
            hall || (shaft && low[1] >= 5.0 && (46.0..50.0).contains(&low[0]) && (46.0..50.0).contains(&low[2]))
        });
        room.light(SUN)
    };
    assert_eq!(sky(&make(false), 48, 6, 48), 0);
    let lit = make(true);
    assert!(sky(&lit, 48, 6, 48) > 2 && sky(&lit, 41, 6, 41) < sky(&lit, 48, 6, 48));
}

/// Beside every surface the light goes on into it, or walls would have dark rims.
#[test]
fn a_surface_is_as_light_as_the_air_before_it() {
    let lit = meadow().light(SUN);
    assert_eq!(sky(&lit, 48, 9, 48), 255);
    assert_eq!(sky(&lit, 48, 5, 48), 0);
}

#[test]
fn how_long_it_takes() {
    let start = std::time::Instant::now();
    let mut room = meadow();
    house(&mut room, true);
    room.light(SUN);
    println!("{HIGH} layers: {:?}", start.elapsed());
}
