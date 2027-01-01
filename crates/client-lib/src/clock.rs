//! The house of the great clock at the town: which of its pictures stands, and where its hands
//! are. All of it follows from what the server told the team (`great_clock`).

use crate::places::Places;
use ff_client_core::{Client, TeamNews};
use ff_drawing::{Machine, Scene, Vec3};

/// Numbers that nothing built gets: the hands, and counting down from there the parts of the house.
const HANDS: u32 = u32::MAX;
/// The parts of the house: the first two stand from the start, then one more with each stage.
const PARTS: [&str; 7] = ["ruin", "dials", "foundations", "hall", "windows", "bells", "heavens"];
/// The states of `great_clock_hands`: stopped at seven minutes to twelve, then a minute on each.
const MINUTES: [&str; 8] = ["m53", "m54", "m55", "m56", "m57", "m58", "m59", "noon"];
/// Seconds between two minutes while the hands run to noon.
const STEP_S: f64 = 1.5;
/// The house is complete with the delivery of the last stage.
const ALL_BUILT: u8 = 5;

#[derive(Default)]
pub(crate) struct House {
    /// The part of the house that stands in the picture, and the minute of its hands.
    shown: Option<(u8, usize)>,
    next: f64,
}

impl House {
    pub(crate) fn show(&mut self, scene: &mut Scene, client: &Client, places: Places, now: f64) {
        let at = client.land().great_clock().map(|at| places.of(&at));
        self.follow(scene, at, client.progress(), now);
    }

    fn follow(&mut self, scene: &mut Scene, at: Option<Vec3>, news: &TeamNews, now: f64) {
        // Before the first news nothing is known, and the hands must not run for it.
        let told = news.finished || !news.delivery.is_empty();
        let Some(at) = at.filter(|_| told) else { return };
        let built = news.great_clock.min(ALL_BUILT);
        let running = built == ALL_BUILT;
        let noon = MINUTES.len() - 1;
        // The first minute after the last delivery waits for the step too.
        if running && self.shown.is_some_and(|(b, _)| b != built) {
            self.next = now + STEP_S;
        }
        let (minute, ran) = match self.shown {
            // Who joins later finds the clock as it is.
            None => (if running { noon } else { 0 }, false),
            Some((_, m)) if running && m < noon && now >= self.next => (m + 1, true),
            Some((_, m)) => (if running { m } else { 0 }, false),
        };
        if self.shown.is_none_or(|(b, _)| b != built) {
            for (i, part) in (1..).zip(PARTS) {
                let id = HANDS - i;
                if i > u32::from(built) + 2 {
                    scene.remove(id);
                } else if let Some(model) = scene.model(&format!("great_clock_{part}")) {
                    scene.build_structure(id, model, at, 0.0);
                }
            }
        }
        if self.shown.is_none() {
            if let Some(model) = scene.model("great_clock_hands") {
                scene.build_machine(HANDS, Machine { model, at, turn: 0.0, speed: crate::draw::SHAFT });
            }
        }
        if self.shown.is_none_or(|(_, m)| m != minute) || ran {
            scene.becomes(HANDS, MINUTES[minute], ran.then_some(0.0));
            self.next = now + STEP_S;
        }
        self.shown = Some((built, minute));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_drawing::read;

    fn minute(scene: &mut Scene, house: &mut House, built: u8, now: f64) -> usize {
        let news = TeamNews { finished: true, great_clock: built, ..TeamNews::default() };
        scene.tick(now);
        house.follow(scene, Some(Vec3::new(0.0, 0.0, 0.0)), &news, now);
        house.shown.unwrap().1
    }

    #[test]
    fn the_hands_run_to_noon_when_the_last_part_is_built() {
        let marks = "model great_clock_ruin\nmodel great_clock_hands\nstates m53 m54 m55 m56 m57 m58 m59 noon\n";
        let mut scene = Scene::new(read(marks).unwrap());
        let mut house = House::default();
        assert_eq!(minute(&mut scene, &mut house, 4, 1.0), 0);
        // Nothing moves before the step after the delivery, then a minute at a time.
        assert_eq!(minute(&mut scene, &mut house, 5, 10.0), 0);
        assert_eq!(minute(&mut scene, &mut house, 5, 10.5), 0);
        let ran: Vec<_> = (0..9).map(|i| minute(&mut scene, &mut house, 5, 12.0 + 2.0 * f64::from(i))).collect();
        assert_eq!(ran, [1, 2, 3, 4, 5, 6, 7, 7, 7]);
        // Who joins later finds it at noon.
        assert_eq!(minute(&mut scene, &mut House::default(), 5, 40.0), 7);
    }
}
