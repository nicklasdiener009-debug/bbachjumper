//! Turns the bare place of the feet into the way a head moves: over steps and slopes in one
//! flowing line, down a little when landing, with a small sway of walking.
//!
//! Knows nothing of keys or rules. The same at any number of frames a second. Metres, seconds
//! and radians; only for the eyes of this player, never for the simulation. A head moves in the metres of its
//! own body: somebody small has the same steps, lag and dip as somebody tall, only smaller.

use std::f64::consts::TAU;

/// How tightly the head follows the feet, per second. Higher is stiffer.
const FOLLOW: f64 = 12.0;
/// The head never hangs further behind than this.
const SLACK: f64 = 0.8;
/// Metres walked in one full sway, left foot and right foot.
const STRIDE: f64 = 3.1;

/// How far a dizzy head leans and drifts, in radians and metres, and how fast it swings, in radians a second.
const DIZZY: (f64, f64, f64) = (0.06, 0.05, 2.6);

/// The body in this frame.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    /// Metres of the simulation in one of this body's own, in this frame.
    pub size: f64,
    /// Metres of the simulation, as `speed` and `aside`.
    pub feet: f64,
    /// Speed east, up and north.
    pub speed: [f64; 3],
    pub on_ground: bool,
    /// The speed to the right, as seen by the player.
    pub aside: f64,
    /// Somebody who crouches has the eyes so much lower, in the body's own metres.
    pub low: f64,
    /// A blow on the head makes everything swim.
    pub dizzy: bool,
}

impl Default for Step {
    fn default() -> Self {
        Step { size: 1.0, feet: 0.0, speed: [0.0; 3], on_ground: false, aside: 0.0, low: 0.0, dizzy: false }
    }
}

#[derive(Clone, Debug)]
pub struct Eyes {
    /// 0 leaves only what is needed against jolts: no sway, no tilt, no dip, no wider view.
    pub motion: f64,
    /// Where the feet seem to be, in metres of the simulation; the eyes are the height of the body above this.
    pub height: f64,
    /// The metres of the simulation in one of the body's own, as last told. All that follows is in its own.
    pub size: f64,
    /// To the right and up, on top of `height`.
    pub sway: [f64; 2],
    /// The head leans to the left by this.
    pub tilt: f64,
    /// 0 when walking or slower, 1 in a full run. For the width of the view.
    pub haste: f64,
    /// A heavy thing landed close by: the view dips by this, for a tenth of a second.
    pub jolt: f64,
    /// The eyes are so much lower than those of who stands.
    pub low: f64,
    started: bool,
    feet: f64,
    speed: f64,
    /// How fast the ground under the feet goes up, evened out over the steps of stairs.
    climb: f64,
    was_on_ground: bool,
    fall: f64,
    stride: f64,
    pace: f64,
    push: f64,
    /// How dizzy the head is, from 0 to 1, and where it is in its swing.
    dizzy: f64,
    swing: f64,
    /// The lean that comes from walking alone.
    lean: f64,
}

impl Default for Eyes {
    fn default() -> Self {
        Eyes {
            motion: 1.0,
            height: 0.0,
            size: 1.0,
            sway: [0.0; 2],
            tilt: 0.0,
            haste: 0.0,
            jolt: 0.0,
            low: 0.0,
            started: false,
            feet: 0.0,
            speed: 0.0,
            climb: 0.0,
            was_on_ground: true,
            fall: 0.0,
            stride: 0.0,
            pace: 0.0,
            push: 0.0,
            dizzy: 0.0,
            swing: 0.0,
            lean: 0.0,
        }
    }
}

/// How much of the way is left out after `delta` seconds when `rate` is gained per second.
fn soft(rate: f64, delta: f64) -> f64 {
    1.0 - (-rate * delta).exp()
}

fn toward(from: f64, to: f64, part: f64) -> f64 {
    from + (to - from) * part
}

impl Eyes {
    /// `strength` from 0 to 1.
    pub fn knock(&mut self, strength: f64) {
        self.push = self.push.max(strength * self.motion);
    }

    pub fn follow(&mut self, step: Step, delta: f64) {
        if !self.started {
            self.started = true;
            self.height = step.feet;
            self.feet = step.feet;
        }
        if delta <= 0.0 {
            return;
        }
        let size = step.size.max(1e-3);
        let [east, up, north] = step.speed.map(|v| v / size);
        let rise = (step.feet - self.feet) / size / delta;
        // How far the head hangs behind the feet stays what it is while the body changes its size.
        let behind = (self.height - self.feet) / self.size - rise * delta;
        self.size = size;
        self.feet = step.feet;
        let soon = soft(9.0, delta);
        self.low = toward(self.low, step.low, soft(11.0, delta));
        if !step.on_ground {
            if !self.was_on_ground {
                // Falling faster and faster is no jolt: the head falls along.
                self.climb += up - self.fall;
            } else if up > 3.0 {
                // The legs push off: the head goes along at once, not a moment later.
                self.climb = up;
                self.speed = toward(self.speed, up, 0.6);
            }
            self.climb = toward(self.climb, up, soon);
        } else if !self.was_on_ground {
            // The fall ends here for the feet; the head still has its speed and dips.
            self.climb = 0.0;
            self.speed *= 0.45 * self.motion;
        } else {
            self.climb = toward(self.climb, rise, soon);
        }
        self.was_on_ground = step.on_ground;
        self.fall = up;

        // A spring without bounce, solved exactly, so that it does not depend on the frames.
        let off = behind + self.climb * delta;
        let apart = self.speed - self.climb;
        let fade = (-FOLLOW * delta).exp();
        let pull = apart + FOLLOW * off;
        self.height = step.feet + ((off + pull * delta) * fade).clamp(-SLACK, SLACK) * size;
        self.speed = self.climb + (apart - FOLLOW * pull * delta) * fade;

        let pace = east.hypot(north);
        let eased = soft(8.0, delta);
        self.pace = toward(self.pace, if step.on_ground { pace } else { 0.0 }, eased);
        self.stride = (self.stride + pace * delta / STRIDE * TAU) % TAU;
        let much = (self.pace / 5.0).min(1.35) * self.motion;
        self.sway = [self.stride.sin() * 0.014 * much, (self.stride * 2.0).sin() * 0.02 * much];
        self.lean = toward(self.lean, -step.aside / size / 5.0 * 0.7_f64.to_radians() * self.motion, eased);
        self.dizzy = toward(self.dizzy, if step.dizzy { self.motion } else { 0.0 }, soft(3.0, delta));
        // Two swings whose times don't fit together, so that the view never seems to run in a loop. Both come
        // round after 5 turns of the first.
        self.swing = (self.swing + DIZZY.2 * delta) % (TAU * 5.0);
        self.tilt = self.lean + self.swing.sin() * DIZZY.0 * self.dizzy;
        self.sway[0] += (self.swing * 0.6).sin() * DIZZY.1 * self.dizzy;
        self.haste = toward(self.haste, ((pace - 5.5) / 2.5).clamp(0.0, 1.0) * self.motion, soft(6.0, delta));

        // Down at once and back without swinging over.
        self.jolt = toward(self.jolt, self.push * 0.55_f64.to_radians(), soft(60.0, delta));
        self.push *= (-28.0 * delta).exp();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: f64 = 1.0 / 60.0;

    fn walk(feet: f64) -> Step {
        Step { feet, speed: [5.0, 0.0, 0.0], on_ground: true, ..Step::default() }
    }

    #[test]
    fn stairs_become_one_line() {
        let mut eyes = Eyes::default();
        eyes.follow(walk(0.0), FRAME);
        let (mut before, mut most) = (eyes.height, 0.0_f64);
        // Steps of 20 cm, one every 4 frames.
        for frame in 1..240 {
            eyes.follow(walk(f64::from(frame / 4) * 0.2), FRAME);
            most = most.max(eyes.height - before);
            assert!(eyes.height > before - 1e-9, "the head goes back down on the way up");
            before = eyes.height;
        }
        assert!(most < 0.08, "a jolt of {most} m in one frame");
        assert!((eyes.height - 59.0 * 0.2).abs() < 0.25);
    }

    /// Somebody twelve times as large feels the same in a world that is twelve times as large.
    #[test]
    fn every_size_moves_the_head_alike() {
        let way = |size: f64| {
            let mut eyes = Eyes::default();
            (0..240)
                .map(|frame| {
                    let feet = f64::from(frame / 4) * 0.2;
                    let air = (90..120).contains(&frame);
                    let step = Step {
                        size,
                        feet: feet * size,
                        speed: [5.0 * size, 0.0, 2.0 * size],
                        aside: size,
                        on_ground: !air,
                        low: 0.5,
                        dizzy: frame > 60,
                    };
                    eyes.follow(step, FRAME);
                    [eyes.height / size - feet, eyes.sway[0], eyes.sway[1], eyes.tilt, eyes.haste, eyes.low]
                })
                .collect::<Vec<_>>()
        };
        for (small, tall) in way(1.0).iter().zip(way(12.0)) {
            assert!(small.iter().zip(tall).all(|(a, b)| (a - b).abs() < 1e-9), "{small:?} {tall:?}");
        }
    }

    #[test]
    fn changing_the_size_goes_straight_down_and_up_again() {
        let mut eyes = Eyes::default();
        let feet = 1368.0;
        let mut size = 12.0;
        let mut high = |eyes: &mut Eyes, to: f64, from: f64, frame: i32| {
            let part = (f64::from(frame) * FRAME / 0.45).min(1.0);
            size = from * f64::powf(to / from, part * part * (3.0 - 2.0 * part));
            eyes.follow(Step { size, feet, on_ground: true, ..Step::default() }, FRAME);
            (eyes.height - feet, eyes.height - feet + 1.66 * eyes.size)
        };
        for (from, to) in [(12.0, 1.0), (1.0, 12.0)] {
            let mut before = 1.66 * from;
            for frame in 0..60 {
                let (off, now) = high(&mut eyes, to, from, frame);
                assert!(off.abs() < 1e-9, "the head bobs by {off}");
                assert!((now - before) * (to - from) >= 0.0, "the eyes go back on the way");
                before = now;
            }
            assert!((before - 1.66 * to).abs() < 1e-9);
        }
    }

    #[test]
    fn landing_dips_and_comes_back_without_swinging_over() {
        let mut eyes = Eyes::default();
        eyes.follow(walk(1.0), FRAME);
        let (mut feet, mut up) = (1.0, 0.0);
        while feet > 0.0 {
            up -= 20.0 * FRAME;
            feet = f64::max(feet + up * FRAME, 0.0);
            eyes.follow(Step { feet, speed: [0.0, up, 0.0], ..Step::default() }, FRAME);
        }
        let still = Step { on_ground: true, ..Step::default() };
        let heights: Vec<f64> = (0..90)
            .map(|_| {
                eyes.follow(still, FRAME);
                eyes.height
            })
            .collect();
        let deepest = heights.iter().cloned().fold(0.0, f64::min);
        assert!((-0.3..-0.03).contains(&deepest), "dips {deepest} m");
        assert!(heights.iter().skip_while(|h| **h > deepest).all(|h| *h < 0.01), "swings over");
        assert!(heights[89].abs() < 0.005);
    }

    #[test]
    fn the_same_at_any_number_of_frames() {
        let after = |rate: u32| {
            let mut eyes = Eyes::default();
            for frame in 0..=rate {
                eyes.follow(Step { aside: 5.0, ..walk(f64::from(frame) / f64::from(rate)) }, 1.0 / f64::from(rate));
            }
            (eyes.height, eyes.tilt)
        };
        let (slow, fast) = (after(30), after(240));
        assert!((slow.0 - fast.0).abs() < 0.03, "{slow:?} {fast:?}");
        assert!((slow.1 - fast.1).abs() < 0.001);
    }

    #[test]
    fn without_motion_the_head_keeps_still_when_walking() {
        let mut eyes = Eyes { motion: 0.0, ..Eyes::default() };
        eyes.knock(1.0);
        for _ in 0..60 {
            eyes.follow(Step { speed: [8.0, 0.0, 0.0], aside: 8.0, ..walk(0.0) }, FRAME);
        }
        assert_eq!((eyes.sway, eyes.haste, eyes.jolt), ([0.0; 2], 0.0, 0.0));
        assert!(eyes.tilt.abs() < 1e-12);
    }

    #[test]
    fn a_dizzy_head_sways_and_comes_to_rest() {
        let most = |motion: f64| {
            let mut eyes = Eyes { motion, ..Eyes::default() };
            let mut most = 0.0_f64;
            for _ in 0..240 {
                eyes.follow(Step { on_ground: true, dizzy: true, ..Step::default() }, FRAME);
                most = most.max(eyes.tilt.abs());
            }
            (0..240).for_each(|_| eyes.follow(Step { on_ground: true, ..Step::default() }, FRAME));
            assert!(eyes.tilt.abs() < 1e-4 && eyes.sway[0].abs() < 1e-4, "{eyes:?}");
            most
        };
        assert!((0.03..0.07).contains(&most(1.0)));
        assert_eq!(most(0.0), 0.0, "whoever wants no movement of the view gets none");
    }
}
