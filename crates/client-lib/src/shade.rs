//! The light around the eye that no sun ray brings, worked out beside the game: see `ff_drawing::shade`. Three boxes
//! of cells lie in each other, small cells near the eye and large ones far off. One at a time is made anew, when the
//! eye has gone on, the sun has moved or something was built.

use crate::draw::{square, Drawing};
use ff_api::{Box3, Ground, Solids};
use ff_base::Pos;
use ff_client_core::Client;
use ff_drawing::shade::{Lit, Room, HIGH, WIDE};
use ff_terrain::Map;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

/// Metres of a cell in each box.
const CELL: [f32; 3] = [1.0, 4.0, 16.0];
/// What players build is looked at in so many of them. In the largest it would not be seen.
const BUILT: usize = 2;
/// Cells below the eye.
const BELOW: f32 = 14.0;
/// The corner of a box keeps to steps of so many cells, so that nothing flickers when it moves.
const STEP: f32 = 4.0;
/// The box is made anew when the eye is so many cells from its middle, and up or down.
const AWAY: [f32; 2] = [9.0, 6.0];
/// Or when the sun has turned by more than this, as a cosine: 2.5 degrees.
const TURNED: f32 = 0.999;

/// Crowns by the sort of tree, at size 1: from and to so many metres above the foot, half its width, the share of the
/// light that a metre stops, and whether it is pointed. As drawn by the models of world/unreal/trees.py.
const CROWNS: [(&str, [f32; 2], f32, f32, bool); 4] = [
    ("oak", [2.0, 8.2], 4.2, 0.16, false),
    ("birch", [2.4, 10.8], 2.2, 0.10, false),
    ("pine", [1.3, 15.0], 3.4, 0.17, true),
    ("dead_tree", [2.4, 6.7], 2.8, 0.02, false),
];

/// The place and the light that a box was made for.
#[derive(Clone, Copy, PartialEq, Debug)]
struct For {
    low: [f32; 3],
    sun: [f32; 3],
    /// How often something was built or taken away until then.
    built: u64,
}

/// One finished box.
pub struct Done {
    pub level: usize,
    pub cell: f32,
    pub low: [f32; 3],
    pub lit: Lit,
}

#[derive(Default)]
pub struct Shade {
    land: Option<Arc<Map>>,
    made: [Option<For>; 3],
    work: Option<Receiver<Done>>,
    built: u64,
    /// The last one that was finished: the engine copies it.
    pub done: Option<Done>,
}

impl Shade {
    /// Something was built or taken away.
    pub fn changed(&mut self) {
        self.built += 1;
    }

    /// Looks whether a box is finished, and begins the next. True when `done` is a new one.
    pub fn look(&mut self, client: &Client, drawing: &Drawing, eye: [f32; 3], sun: [f32; 3]) -> bool {
        let new = match self.work.as_ref().map(Receiver::try_recv) {
            Some(Err(TryRecvError::Empty)) => return false,
            Some(Ok(done)) => {
                self.done = Some(done);
                true
            }
            // It broke off. The next look begins anew.
            Some(Err(TryRecvError::Disconnected)) => {
                self.made = [None; 3];
                false
            }
            None => false,
        };
        self.work = None;
        let land = client.land();
        if !self.land.as_ref().is_some_and(|l| Arc::ptr_eq(l, land)) {
            self.land = Some(land.clone());
            self.made = [None; 3];
        }
        let Some(level) = (0..CELL.len()).find(|&l| self.old(l, eye, sun)) else { return new };
        let cell = CELL[level];
        let low = corner(eye, cell);
        let boxes = if level < BUILT { built(client, drawing, low, cell) } else { vec![] };
        let (send, work) = channel();
        let map = land.clone();
        let made = std::thread::Builder::new().name("shade".into()).spawn(move || {
            // Nobody listens any more when the game has ended.
            _ = send.send(Done { level, cell, low, lit: make(&map, &boxes, low, cell).light(sun) });
        });
        if made.is_ok() {
            self.made[level] = Some(For { low, sun, built: self.built });
            self.work = Some(work);
        }
        new
    }

    fn old(&self, level: usize, eye: [f32; 3], sun: [f32; 3]) -> bool {
        let Some(made) = self.made[level] else { return true };
        let cell = CELL[level];
        let off = |axis: usize, cells: f32| ((eye[axis] - made.low[axis]) / cell - cells).abs();
        let half = WIDE as f32 / 2.0;
        off(0, half) > AWAY[0]
            || off(2, half) > AWAY[0]
            || off(1, BELOW) > AWAY[1]
            || (level < BUILT && made.built != self.built)
            || (0..3).map(|i| made.sun[i] * sun[i]).sum::<f32>() < TURNED
    }
}

/// The south-western corner, below, of the box around an eye.
fn corner(eye: [f32; 3], cell: f32) -> [f32; 3] {
    let half = WIDE as f32 / 2.0;
    let on = |v: f32, cells: f32| ((v / cell - cells) / STEP).round() * STEP * cell;
    [on(eye[0], half), on(eye[1], BELOW), on(eye[2], half)]
}

fn space(low: [f32; 3], cell: f32) -> Box3 {
    let mm = |v: f32| (v * 1000.0) as i32;
    let [x, y, z] = low;
    let (wide, high) = (WIDE as f32 * cell, HIGH as f32 * cell);
    Box3 { low: Pos::new(mm(x), mm(y), mm(z)), high: Pos::new(mm(x + wide), mm(y + high), mm(z + wide)) }
}

fn ends(b: &Box3) -> [[f32; 3]; 2] {
    [b.low, b.high].map(|p| [p.x, p.y, p.z].map(|mm| mm as f32 / 1000.0))
}

/// What the players have built in there.
fn built(client: &Client, drawing: &Drawing, low: [f32; 3], cell: f32) -> Vec<Box3> {
    let area = space(low, cell);
    let (from, to) = (square(area.low.x, area.low.z), square(area.high.x, area.high.z));
    let mut blocks: Vec<_> = (from.0..=to.0)
        .flat_map(|x| (from.1..=to.1).map(move |z| (x, z)))
        .filter_map(|s| drawing.blocks_in(s))
        .flatten()
        .copied()
        .collect();
    // One that lies across squares is in each of them.
    blocks.sort_unstable();
    blocks.dedup();
    blocks.into_iter().filter_map(|b| client.building().solid(b)).filter(|b| b.overlaps(&area)).collect()
}

fn make(map: &Map, built: &[Box3], low: [f32; 3], cell: f32) -> Room {
    let mm = |v: f32| (v * 1000.0) as i32;
    let mut room = Room::new(low, cell);
    room.ground(|x, z| map.height(mm(x), mm(z)) as f32 / 1000.0);
    let area = space(low, cell);
    // The largest mine is far smaller than this.
    if map.mines().iter().any(|m| area.distance(m.middle) < 200_000) {
        let at = |p: [f32; 3]| Pos::new(mm(p[0]), mm(p[1]), mm(p[2]));
        room.hollow(|low, high| map.hollow(&Box3 { low: at(low), high: at(high) }));
    }
    map.solids(&area, &mut |b| {
        let [low, high] = ends(b);
        room.block(low, high);
    });
    for b in built {
        let [low, high] = ends(b);
        room.block(low, high);
    }
    // A crown reaches further than the trunk that stops a body, also down into the box and over its rim.
    let around = Pos::new(8000, 40_000, 8000);
    let wide = Box3 { low: area.low.plus(Pos::new(-around.x, -around.y, -around.z)), high: area.high.plus(around) };
    map.land().standing(&wide, &mut |kind, foot, solid| {
        let Some((_, [from, to], half, thick, pointed)) = CROWNS.iter().find(|c| c.0 == kind.name) else { return };
        let size = (solid.high.y - foot.y) as f32 / f32::from(kind.height_mm);
        let foot = [foot.x, foot.y, foot.z].map(|mm| mm as f32 / 1000.0);
        room.crown(foot, [from * size, to * size], half * size, *thick, *pointed);
    });
    room
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> ff_content::Content {
        ff_content::Content::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap()
    }

    #[test]
    fn a_box_lies_around_the_eye_and_stays_while_the_eye_is_near() {
        for cell in CELL {
            let eye = [1802.3, 117.2, -2030.9];
            let low = corner(eye, cell);
            let half = WIDE as f32 / 2.0;
            for (axis, cells) in [(0, half), (1, BELOW), (2, half)] {
                assert!(((eye[axis] - low[axis]) / cell - cells).abs() <= STEP / 2.0 + 0.01);
            }
        }
        let sun = [0.6, 0.8, 0.0];
        let mut shade = Shade::default();
        let eye = [100.0, 50.0, 100.0];
        assert!(shade.old(0, eye, sun));
        shade.made[0] = Some(For { low: corner(eye, 1.0), sun, built: 0 });
        assert!(!shade.old(0, eye, sun) && !shade.old(0, [104.0, 51.0, 97.0], sun));
        assert!(shade.old(0, [112.0, 50.0, 100.0], sun) && shade.old(0, eye, [0.0, 0.8, 0.6]));
        shade.changed();
        assert!(shade.old(0, eye, sun));
    }

    #[test]
    fn it_is_dark_under_a_tree_and_light_beside_it() {
        let mut map = Map::test_map(&content());
        let (x, z) = (4000, 4000);
        let before = map.clone();
        for (east, north) in [(0, 0), (4000, 0), (0, 4000), (4000, 4000)] {
            map.plant("pine", x + east, z + north);
        }
        let y = map.height(6000, 6000) as f32 / 1000.0;
        let low = corner([6.0, y + 1.7, 6.0], 1.0);
        let light = |map: &Map| {
            let lit = make(map, &[], low, 1.0).light([0.6, 0.8, 0.0]);
            let [x, y, z] = [6.0 - low[0], y + 1.2 - low[1], 6.0 - low[2]].map(|v| v as usize);
            lit.sky[(y * WIDE + z) * WIDE + x][3]
        };
        assert!(light(&map) + 60 < light(&before), "{} {}", light(&map), light(&before));
    }

    /// How long each box takes in the game's own land:
    ///     FF_MAP=client/world/maps/world.ffmap cargo test --release -p ff-client-lib --lib shade -- --ignored --nocapture
    #[test]
    #[ignore = "needs the game's land"]
    fn it_is_soon_there_in_the_games_own_land() {
        let map = Map::from_pack(&content(), &std::fs::read(std::env::var("FF_MAP").unwrap()).unwrap()).unwrap();
        for eye in [[1802.0, 117.0, 2030.0], [-1604.0, 30.3, 1185.0], [2602.0, 322.7, 1995.6]] {
            for cell in CELL {
                let began = std::time::Instant::now();
                let room = make(&map, &[], corner(eye, cell), cell);
                let made = began.elapsed();
                _ = room.light([0.6, 0.8, 0.0]);
                println!("{eye:?}, cells of {cell} m: {made:?} to fill, {:?} in all", began.elapsed());
                assert!(began.elapsed().as_millis() < 1500);
            }
        }
    }
}
