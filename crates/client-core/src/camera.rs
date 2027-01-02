//! The camera behind the own body. It changes what is seen and nothing else: aim, reach and what the
//! hands do stay with the eyes.

use crate::hands::enters;
use crate::Client;
use ff_api::{Box3, Ground, Solids};
use ff_base::Pos;
use std::f64::consts::TAU;

// All in millimetres of the own body.
/// Nothing solid comes nearer to the camera than this, so that the near plane never cuts into it.
const ROOM_MM: f64 = 200.0;
/// The camera looks over the shoulder from this far above the eyes.
const ABOVE_MM: f64 = 150.0;
/// Nearer to the eyes than this the camera would be inside the own head: first person is shown.
const NEAREST_MM: f64 = 500.0;
/// What is aimed at is looked for this far.
const AIM_MM: f64 = 60_000.0;
const AIM_PIECE_MM: f64 = 4_000.0;
/// The way back out after something was in the way halves in this time.
const HALF_S: f64 = 0.12;

/// Where the camera was last, as a part of the way that was wished.
#[derive(Default)]
pub struct Camera {
    back: f64,
    side: f64,
}

/// What the player wants, in own millimetres.
#[derive(Clone, Copy)]
pub struct Behind {
    pub distance: f64,
    /// To the right of the eyes, below 0 to the left.
    pub shoulder: f64,
}

/// Where to look from and what the eyes aim at, both in steps of `Pos`.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub place: [f64; 3],
    pub aim: [f64; 3],
    /// False when there is no room behind: the view is from the eyes.
    pub behind: bool,
}

fn along(from: [f64; 3], way: [f64; 3], far: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| from[i] + way[i] * far)
}

fn pos(at: [f64; 3]) -> Pos {
    let [x, y, z] = at.map(|v| v.round().clamp(-1e9, 1e9) as i32);
    Pos::new(x, y, z)
}

/// How far a ball of `room` gets from `from` along the unit `way`, at most `far`. The land is felt
/// every `step`.
fn free(
    solids: &dyn Solids,
    ground: &dyn Ground,
    from: [f64; 3],
    way: [f64; 3],
    far: f64,
    room: f64,
    step: f64,
) -> f64 {
    let end = along(from, way, far);
    let margin = room.ceil() as i32 + 1;
    let (a, b) = (pos(from), pos(end));
    let area = Box3 {
        low: Pos::new(a.x.min(b.x) - margin, a.y.min(b.y) - margin, a.z.min(b.z) - margin),
        high: Pos::new(a.x.max(b.x) + margin, a.y.max(b.y) + margin, a.z.max(b.z) + margin),
    };
    let mut met = far;
    let wide = Pos::new(margin, margin, margin);
    solids.solids(&area, &mut |solid| {
        let low = Pos::new(solid.low.x - wide.x, solid.low.y - wide.y, solid.low.z - wide.z);
        if let Some(at) = enters(low, solid.high.plus(wide), from, way, met) {
            met = met.min(at);
        }
    });
    // The land, which is no box: sample it, and close in on where it was met.
    let under = |far: f64| {
        let at = along(from, way, far);
        at[1] < f64::from(ground.floor(pos(at))) + room
    };
    let (mut clear, mut next) = (0.0, step.min(met));
    while next > clear {
        if under(next) {
            for _ in 0..8 {
                let middle = (clear + next) / 2.0;
                if under(middle) {
                    next = middle;
                } else {
                    clear = middle;
                }
            }
            return clear;
        }
        clear = next;
        next = (next + step).min(met);
    }
    met
}

impl Camera {
    /// `eye` in steps, `size` steps for one own millimetre, `yaw` east of north and `pitch` upwards in
    /// radians.
    #[allow(clippy::too_many_arguments)]
    pub fn follow(
        &mut self,
        solids: &dyn Solids,
        ground: &dyn Ground,
        seconds: f64,
        eye: [f64; 3],
        size: f64,
        (yaw, pitch): (f64, f64),
        wish: Behind,
    ) -> Seen {
        let (sin, cos) = yaw.sin_cos();
        let (up, flat) = pitch.sin_cos();
        let way = [sin * flat, up, cos * flat];
        let right = [cos, 0.0, -sin];
        let room = ROOM_MM * size;
        let ease = 1.0 - 0.5_f64.powf(seconds.clamp(0.0, 1.0) / HALF_S);
        // Nearer at once, so that the camera is never behind a wall; away again softly.
        let follow = |was: f64, free: f64| if free < was { free } else { was + (free - was) * ease };

        // First aside and up to the shoulder, then back from there, each only as far as there is room.
        let aside = [right[0] * wish.shoulder, ABOVE_MM, right[2] * wish.shoulder].map(|v| v * size);
        let long = aside.iter().map(|v| v * v).sum::<f64>().sqrt();
        let to_side = aside.map(|v| v / long);
        self.side = follow(self.side, free(solids, ground, eye, to_side, long, room, room) / long);
        let shoulder = along(eye, to_side, long * self.side);

        let far = wish.distance.max(0.0) * size;
        let back = way.map(|v| -v);
        let got = free(solids, ground, shoulder, back, far, room, room);
        self.back = follow(self.back, if far > 0.0 { got / far } else { 0.0 });
        let place = along(shoulder, back, far * self.back);
        let behind = far * self.back >= NEAREST_MM * size;

        let mut met = AIM_MM * size;
        let piece = AIM_PIECE_MM * size;
        let mut from = 0.0;
        while from < met {
            let long = piece.min(met - from);
            let got = free(solids, ground, along(eye, way, from), way, long, 0.0, room);
            if got < long {
                met = from + got;
                break;
            }
            from += long;
        }
        Seen { place: if behind { place } else { eye }, aim: along(eye, way, met), behind }
    }
}

impl Client {
    /// `eye` is where `eyes` put them, in metres; `turn` and `pitch` are where the player looks.
    pub fn camera(&mut self, seconds: f64, eye: [f64; 3], turn: u16, pitch: f64, wish: Behind) -> Seen {
        let (tick, part) = self.moment();
        let size = self.size_of(None).drawn(tick as f64 + f64::from(part));
        let yaw = f64::from(turn) / 65536.0 * TAU;
        let view = &mut self.view;
        let cleared = ff_terrain::Cleared { map: &view.land, felled: &view.felled };
        let seen = view.camera.follow(
            &(&cleared, &view.building),
            &*view.land,
            seconds,
            eye.map(|v| v * 1000.0),
            size,
            (yaw, pitch),
            wish,
        );
        Seen { place: seen.place.map(|v| v / 1000.0), aim: seen.aim.map(|v| v / 1000.0), ..seen }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat;
    impl Ground for Flat {
        fn height(&self, _x: i32, _z: i32) -> i32 {
            0
        }
        fn inside(&self, _x: i32, _z: i32) -> bool {
            true
        }
    }

    struct Walls(Vec<Box3>);
    impl Solids for Walls {
        fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
            self.0.iter().filter(|b| b.overlaps(area)).for_each(each);
        }
    }

    fn wall(low: (i32, i32, i32), high: (i32, i32, i32)) -> Box3 {
        Box3 { low: Pos::new(low.0, low.1, low.2), high: Pos::new(high.0, high.1, high.2) }
    }

    const WISH: Behind = Behind { distance: 2500.0, shoulder: 500.0 };

    /// Looking north from 1.66 own metres above flat land, until the camera has settled.
    fn seen(walls: &Walls, size: f64, pitch: f64) -> Seen {
        let mut camera = Camera::default();
        let eye = [0.0, 1660.0 * size, 0.0];
        let mut seen = camera.follow(walls, &Flat, 1.0, eye, size, (0.0, pitch), WISH);
        for _ in 0..20 {
            seen = camera.follow(walls, &Flat, 1.0, eye, size, (0.0, pitch), WISH);
        }
        seen
    }

    #[test]
    fn behind_the_right_shoulder_at_both_sizes() {
        for size in [1.0, 12.0] {
            let [x, y, z] = seen(&Walls(vec![]), size, 0.0).place;
            assert!((x - 500.0 * size).abs() < size, "{x}");
            assert!((y - 1810.0 * size).abs() < size, "{y}");
            assert!((z + 2500.0 * size).abs() < size, "{z}");
        }
    }

    #[test]
    fn never_through_a_thin_wall_and_never_into_the_land() {
        // A plank 1 cm thick, 1 m behind.
        let walls = Walls(vec![wall((-3000, 0, -1010), (3000, 4000, -1000))]);
        let z = seen(&walls, 1.0, 0.0).place[2];
        assert!((-801.0..-700.0).contains(&z), "{z}");
        // Looking up steeply puts the camera low: it stays its room above the land.
        let y = seen(&Walls(vec![]), 1.0, 1.4).place[1];
        assert!(y >= 199.0, "{y}");
    }

    #[test]
    fn with_the_back_to_a_wall_the_view_is_from_the_eyes() {
        let walls = Walls(vec![wall((-3000, 0, -600), (3000, 4000, -350))]);
        let seen = seen(&walls, 1.0, 0.0);
        assert!(!seen.behind);
        assert_eq!(seen.place, [0.0, 1660.0, 0.0]);
    }

    #[test]
    fn the_shoulder_stops_before_a_door_frame() {
        let walls = Walls(vec![wall((400, 0, -4000), (600, 4000, 4000))]);
        let x = seen(&walls, 1.0, 0.0).place[0];
        assert!(x < 201.0, "{x}");
    }

    #[test]
    fn goes_in_at_once_and_out_softly() {
        let none = Walls(vec![]);
        let near = Walls(vec![wall((-3000, 0, -1500), (3000, 4000, -1400))]);
        let mut camera = Camera::default();
        let eye = [0.0, 1660.0, 0.0];
        let mut at = |walls: &Walls, seconds| camera.follow(walls, &Flat, seconds, eye, 1.0, (0.0, 0.0), WISH).place[2];
        at(&none, 1.0);
        let settled = at(&none, 1.0);
        assert!(at(&near, 0.016) > -1201.0);
        let back = at(&none, 0.016);
        assert!(back < -1199.0 && back > settled + 500.0, "{back}");
    }

    #[test]
    fn aims_where_the_eyes_look_whatever_the_camera_does() {
        let walls = Walls(vec![wall((-3000, 0, 9000), (3000, 4000, 9100))]);
        let [x, y, z] = seen(&walls, 1.0, 0.0).aim;
        assert!(x.abs() < 1.0 && (y - 1660.0).abs() < 1.0 && (z - 9000.0).abs() < 2.0, "{x} {y} {z}");
        // Downwards it ends on the land.
        let [_, y, z] = seen(&Walls(vec![]), 1.0, -0.5).aim;
        assert!(y.abs() < 5.0 && (z - 1660.0 / 0.5_f64.tan()).abs() < 20.0, "{y} {z}");
    }
}
