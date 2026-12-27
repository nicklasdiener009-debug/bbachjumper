//! The rocks of a rockfall, one by one, for the engine to draw. The server only knows how far they have come; which
//! rock jumps where is for the eye, and the same for everybody.

use ff_base::{Pos, Rng, TICKS_PER_SECOND};
use ff_client_core::Client;
use ff_terrain::Map;
use std::f64::consts::TAU;

/// Metres a second of the first rocks: those of the world.
const SPEED: f64 = 16.0;
const ROCKS: u64 = 22;
/// Single stones run ahead of them, in so many seconds, at this speed.
const PEBBLES: u64 = 12;
const AHEAD: f64 = 19.0;
const PEBBLE_SPEED: f64 = 8.0;
/// They lie for so many seconds, and then sink into the ground in so many.
const LIE: f64 = 45.0;
const SINK: f64 = 4.0;

pub struct Rock {
    /// The middle of the rock, in millimetres.
    pub at: Pos,
    /// Which way it rolls, 0 north and 0.25 east, and how far it has turned, both in turns.
    pub heading: f32,
    pub roll: f32,
    /// Across, in metres.
    pub size: f32,
    /// How fast, in metres a second: 0 when it lies still.
    pub speed: f32,
}

/// All that move or lie near by at the moment that is drawn.
pub fn rocks(client: &Client) -> Vec<Rock> {
    let (tick, part) = client.moment();
    let now = tick as f64 + f64::from(part);
    let falls = client.rockfalls().iter();
    falls.flat_map(|f| at(client.land(), f.top, f.to, (now - f.begins as f64) / TICKS_PER_SECOND as f64)).collect()
}

/// The rocks of one fall, so many seconds after the first of them came loose; less than 0 before.
fn at(map: &Map, top: Pos, to: Pos, seconds: f64) -> Vec<Rock> {
    let metres = |p: &Pos| [f64::from(p.x) / 1000.0, f64::from(p.z) / 1000.0];
    let mut way: Vec<[f64; 2]> = map.way_down(top.x, top.z).iter().map(metres).collect();
    // no further than the wall that holds them
    let end = metres(&to);
    let near = |p: &[f64; 2]| (p[0] - end[0]).hypot(p[1] - end[1]);
    if let Some(last) = (0..way.len()).min_by(|a, b| near(&way[*a]).total_cmp(&near(&way[*b]))) {
        way.truncate(last + 1);
        way[last] = end;
    }
    let long: f64 = way.windows(2).map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])).sum();
    let mut dice = Rng::new((u64::from(top.x as u32) << 32) | u64::from(top.z as u32), "rocks");
    let mut some = |low: f64, high: f64| low + (high - low) * dice.below(1001) as f64 / 1000.0;
    let mut out = vec![];
    for n in 0..PEBBLES + ROCKS {
        let pebble = n < PEBBLES;
        let size = if pebble { some(0.12, 0.35) } else { some(0.5, 1.0) * some(0.8, 1.7) };
        let aside = if pebble { some(-2.5, 2.5) } else { some(-5.0, 5.0) };
        let begins = if pebble { some(-AHEAD, -3.0) } else { some(-0.1, 0.5) };
        let far = long * if pebble { some(0.4, 1.0) } else { 1.0 } - some(0.0, 7.0) * f64::from(u8::from(!pebble));
        let (hop, high, turned) = (some(3.5, 8.0), some(0.2, 1.1), some(0.0, 1.0));
        let speed = if pebble { PEBBLE_SPEED } else { SPEED };
        let ran = seconds - begins;
        if ran < 0.0 || far <= 1.0 {
            continue;
        }
        // the last stretch takes longer, until it lies
        let (slows, even) = (far.min(6.0), (far - 6.0).max(0.0));
        let since = ran - even / speed;
        let stops = 2.0 * slows / speed;
        let (gone, pace) = match since {
            s if s <= 0.0 => (ran * speed, speed),
            s if s < stops => (even + speed * s * (1.0 - s / (2.0 * stops)), speed * (1.0 - s / stops)),
            _ => (far, 0.0),
        };
        let sunk = ((since - stops - LIE) / SINK).max(0.0);
        if sunk >= 1.0 {
            continue;
        }
        let (at, heading) = along(&way, gone);
        let side = [heading.cos(), -heading.sin()];
        let place =
            Pos::new(((at[0] + side[0] * aside) * 1000.0) as i32, 0, ((at[1] + side[1] * aside) * 1000.0) as i32);
        let up = (gone / hop * TAU / 2.0).sin().abs() * high * (pace / speed) * (0.4 + size.min(1.0));
        // a rock lies a little in the ground
        let middle = size * (0.38 - 1.1 * sunk) + up;
        out.push(Rock {
            at: Pos { y: map.land().height(place.x, place.z) + (middle * 1000.0) as i32, ..place },
            heading: (heading / TAU).rem_euclid(1.0) as f32,
            roll: (turned + gone / (size * TAU / 2.0)).rem_euclid(1.0) as f32,
            size: size as f32,
            speed: pace as f32,
        });
    }
    out
}

/// The place so many metres along a way, and which way it goes there, clockwise from north.
fn along(way: &[[f64; 2]], mut metres: f64) -> ([f64; 2], f64) {
    let mut last = (way.first().copied().unwrap_or_default(), 0.0);
    for p in way.windows(2) {
        let (x, z) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
        let long = x.hypot(z).max(1e-6);
        let part = (metres / long).min(1.0);
        last = ([p[0][0] + x * part, p[0][1] + z * part], x.atan2(z));
        if metres <= long {
            break;
        }
        metres -= long;
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_content::Content;
    use ff_terrain::{Land, Pack};

    #[test]
    fn rocks_run_down_lie_and_are_gone() {
        let content = Content::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data"));
        let land = Land::made_up(2, |x, _| (-x / 10).clamp(0, 4000));
        let map = Map::new(&content.unwrap(), Pack::bare(land)).unwrap();
        let top = map.land().on_ground(-40_000, 0);
        let to = *map.way_down(top.x, top.z).last().unwrap();
        let highest = |seconds| at(&map, top, to, seconds).iter().map(|r| r.at.y).max();
        assert_eq!(highest(-20.0), None);
        assert!(highest(0.6).unwrap() > 25_000);
        let moving = |seconds| at(&map, top, to, seconds).iter().filter(|r| r.speed > 0.0).count();
        assert!(moving(2.0) >= ROCKS as usize, "{}", moving(2.0));
        assert_eq!((moving(20.0), at(&map, top, to, 20.0).len()), (0, (ROCKS + PEBBLES) as usize));
        assert!(at(&map, top, to, 70.0).is_empty());
        // each looks smooth: no jump between two pictures
        for n in 0..600 {
            let (a, b) = (at(&map, top, to, f64::from(n) / 60.0), at(&map, top, to, f64::from(n + 1) / 60.0));
            let far = a.iter().zip(&b).filter(|(a, b)| a.size == b.size).map(|(a, b)| a.at.distance(b.at)).max();
            assert!(far.is_none_or(|f| f < 700), "{far:?} mm in one picture");
        }
    }
}
