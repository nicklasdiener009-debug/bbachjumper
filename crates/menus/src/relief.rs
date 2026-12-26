//! The land as a surveyor's drawing: hills lit from the north-west, fine contour lines on dark
//! ground, darker water.
//! It is painted in a thread of its own, so the game goes on while a new part is made.

use egui::{Color32, ColorImage};
use std::f32::consts::FRAC_1_SQRT_2;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::thread::JoinHandle;

/// What the ground is made of, by the numbers of the map pack. All of it dark and quiet: the lines
/// draw the land.
const GROUND: [[f32; 3]; 12] = [
    [34.0, 33.0, 25.0],   // grass
    [27.0, 30.0, 23.0],   // forest
    [40.0, 33.0, 27.0],   // heath
    [44.0, 42.0, 38.0],   // rock
    [55.0, 49.0, 37.0],   // sand
    [116.0, 100.0, 74.0], // road
    [24.0, 30.0, 32.0],   // bed
    [29.0, 31.0, 26.0],   // marsh
    [43.0, 36.0, 29.0],   // flowers
    [62.0, 59.0, 52.0],   // pale rock
    [47.0, 35.0, 29.0],   // red rock
    [98.0, 98.0, 94.0],   // snow
];
const WATER: [f32; 3] = [15.0, 23.0, 27.0];
/// Contour lines and shores, as with a fine pen.
const LINE: [f32; 3] = [208.0, 196.0, 170.0];
/// Beyond the edge.
const NOTHING: Color32 = Color32::from_rgb(17, 14, 11);

/// One point of the land.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spot {
    /// In metres.
    pub height: f32,
    pub ground: u8,
    pub water: bool,
}

/// The shape of the land, in metres from the middle, x to the east and z to the north.
pub struct Shape {
    /// From one side to the other.
    pub side: f32,
    pub at: Box<dyn Fn(f32, f32) -> Spot + Send + Sync>,
}

/// A part of the land and how finely it is painted.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Part {
    /// The north-west corner.
    pub west: f32,
    pub north: f32,
    /// Metres that one pixel shows.
    pub pixel: f32,
    pub size: [usize; 2],
}

/// Metres between two contour lines. Every fifth is stronger.
fn step(pixel: f32) -> f32 {
    match pixel {
        p if p > 5.0 => 40.0,
        p if p > 2.0 => 20.0,
        p if p > 0.8 => 10.0,
        _ => 5.0,
    }
}

pub fn paint(land: &Shape, part: &Part) -> ColorImage {
    let [wide, high] = part.size;
    let (across, half) = (wide + 2, land.side / 2.0);
    // One more on each side, for the slopes.
    let mut spots = Vec::with_capacity(across * (high + 2));
    for row in 0..high + 2 {
        let z = part.north - (row as f32 - 0.5) * part.pixel;
        spots.extend((0..across).map(|c| (land.at)(part.west + (c as f32 - 0.5) * part.pixel, z)));
    }
    let every = step(part.pixel);
    // Seen from afar hills are flatter from pixel to pixel, so they are drawn steeper.
    let steep = 1.5 + 0.35 * part.pixel.min(8.0);
    let mut pixels = Vec::with_capacity(wide * high);
    for row in 1..=high {
        for c in 1..=wide {
            let (x, z) = (part.west + (c as f32 - 0.5) * part.pixel, part.north - (row as f32 - 0.5) * part.pixel);
            if x.abs() > half || z.abs() > half {
                pixels.push(NOTHING);
                continue;
            }
            let i = row * across + c;
            let around = [spots[i - 1], spots[i + 1], spots[i - across], spots[i + across]];
            pixels.push(colour(&spots[i], around, part.pixel, every, steep));
        }
    }
    ColorImage::new(part.size, pixels)
}

/// `around`: west, east, north, south.
fn colour(spot: &Spot, around: [Spot; 4], pixel: f32, every: f32, steep: f32) -> Color32 {
    let shore = around.iter().any(|s| s.water != spot.water);
    if spot.water {
        return mix(WATER, LINE, if shore { 0.45 } else { 0.0 });
    }
    let east = (around[1].height - around[0].height) / (2.0 * pixel);
    let north = (around[2].height - around[3].height) / (2.0 * pixel);
    // How far the slope looks at a light that stands in the north-west, half high.
    let (e, n) = (east * steep, north * steep);
    let light = (FRAC_1_SQRT_2 + (e - n) * 0.5) / (1.0 + e * e + n * n).sqrt();
    let light = 0.42 + 0.82 * light.clamp(0.0, 1.0);
    let ground = GROUND[usize::from(spot.ground).min(GROUND.len() - 1)].map(|c| c * light);
    // How many pixels away the next contour line lies.
    let near = (spot.height / every).round();
    let slope = east.hypot(north).max(1e-4);
    let away = (spot.height - near * every).abs() / slope / pixel;
    // On flat land and where lines would run together there are none.
    let clear = ((every / slope / pixel - 2.5) / 4.0).clamp(0.0, 1.0) * (slope / 0.02).min(1.0);
    let strong = if near.rem_euclid(5.0) == 0.0 { 0.55 } else { 0.3 };
    mix(ground, LINE, (1.1 - away).clamp(0.0, 1.0) * clear * strong)
}

fn mix(a: [f32; 3], b: [f32; 3], part: f32) -> Color32 {
    let [r, g, b] = std::array::from_fn(|i| (a[i] + (b[i] - a[i]) * part).clamp(0.0, 255.0) as u8);
    Color32::from_rgb(r, g, b)
}

/// Paints one part at a time.
#[derive(Default)]
pub struct Painter {
    work: Option<(Receiver<ColorImage>, JoinHandle<()>, Part)>,
}

impl Painter {
    pub fn busy(&self) -> bool {
        self.work.is_some()
    }

    pub fn start(&mut self, land: &Arc<Shape>, part: Part) {
        let (send, receive) = channel();
        let land = Arc::clone(land);
        // Nobody may listen any more.
        let thread = std::thread::spawn(move || drop(send.send(paint(&land, &part))));
        self.work = Some((receive, thread, part));
    }

    /// What is finished. Says so once.
    pub fn done(&mut self) -> Option<(Part, ColorImage)> {
        let (receive, _, part) = self.work.as_ref()?;
        let answer = match receive.try_recv() {
            Ok(image) => Some((*part, image)),
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => None,
        };
        self.work = None;
        answer
    }
}

impl Drop for Painter {
    /// The library may be unloaded after this, so nothing of it may still run.
    fn drop(&mut self) {
        if let Some((_, thread, _)) = self.work.take() {
            drop(thread.join());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hill() -> Shape {
        let at = |x: f32, z: f32| Spot { height: 200.0 - x.hypot(z) * 0.4, ground: 0, water: x < -300.0 };
        Shape { side: 1000.0, at: Box::new(at) }
    }

    #[test]
    fn north_is_up_and_light_comes_from_the_north_west() {
        let image = paint(&hill(), &Part { west: -600.0, north: 600.0, pixel: 10.0, size: [120, 120] });
        let sum = |x: usize, y: usize| image[(x, y)].to_array()[..3].iter().map(|c| u32::from(*c)).sum::<u32>();
        let mean = |x: usize, y: usize| (0..64).map(|i| sum(x + i % 8, y + i / 8)).sum::<u32>() / 64;
        assert!(mean(40, 40) > mean(72, 72) + 20, "{} {}", mean(40, 40), mean(72, 72));
        assert_eq!(image[(2, 2)], NOTHING);
        // Water lies in the west only.
        assert_eq!(image[(15, 60)], mix(WATER, LINE, 0.0));
        assert_ne!(image[(100, 60)], mix(WATER, LINE, 0.0));
    }
}
