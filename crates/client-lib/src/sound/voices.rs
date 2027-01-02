//! Voices: what the microphone gives goes to the server, and what others say to the sound card.

use super::{Hears, Listening};
use ff_api::PlayerId;
use ff_client_core::{Client, VoicePiece};
use ff_sound::{Head, Place, LANES};
use ff_voice::{Mouth, Throat};

/// Others are heard up to here, in metres, as the server has it, and at full strength up to this.
const REACH: f32 = 40.0;
const CLOSE: f32 = 4.0;
/// How far a voice leaves the middle, 0 to 1. Not all the way, or it is tiring with headphones.
const ASIDE: f32 = 0.6;
/// Talking for so long without a single sound: the microphone is off or not allowed.
const DEAF: f32 = 1.5;
/// The own voice in the microphone test, on a way of its own among the others.
const ECHO: u32 = u32::MAX;

/// Who speaks: the number of a player on this map, or of one of the team elsewhere.
type Who = (u32, bool, bool);

#[derive(Default)]
pub struct Voices {
    mouth: Option<Mouth>,
    /// Seconds of nothing at all from the microphone while the player talks.
    deaf: f32,
    /// The player tries the microphone: what it gives comes back to them and goes to nobody.
    testing: bool,
    lanes: [Option<(Who, Throat)>; LANES],
    sound: Vec<f32>,
}

impl Listening {
    /// What the microphone gave since the last time. `false`: it gives nothing but silence.
    pub fn speak(&mut self, client: &mut Client, sound: &[f32], channels: usize, rate: u32, talking: bool) -> bool {
        self.say(client, sound, channels, rate, talking, false)
    }

    /// Like [`Listening::speak`] for the microphone test: the player hears themselves as the others
    /// would, and nothing is sent. The key to talk goes before it.
    pub fn try_out(&mut self, client: &mut Client, sound: &[f32], channels: usize, rate: u32) -> bool {
        self.say(client, sound, channels, rate, true, true)
    }

    fn say(
        &mut self,
        client: &mut Client,
        sound: &[f32],
        channels: usize,
        rate: u32,
        talking: bool,
        test: bool,
    ) -> bool {
        // From the test to the key or back: what was begun ends where it went.
        if test != self.voices.testing {
            if self.voices.mouth.as_ref().is_some_and(Mouth::talks) {
                self.send(client, &[], channels, rate, false);
            }
            self.voices.testing = test;
        }
        self.send(client, sound, channels, rate, talking)
    }

    fn send(&mut self, client: &mut Client, sound: &[f32], channels: usize, rate: u32, talking: bool) -> bool {
        let v = &mut self.voices;
        if v.mouth.is_none() {
            if !talking {
                return true;
            }
            v.mouth = Mouth::new();
        }
        let Some(mouth) = &mut v.mouth else { return false };
        if !talking || sound.iter().any(|x| *x != 0.0) {
            v.deaf = 0.0;
        }
        let deaf = v.deaf > DEAF;
        let testing = v.testing;
        for (number, bytes) in mouth.speak(sound, channels, rate, talking) {
            // Nobody needs to be sent silence, but that it ended they do.
            if !deaf || bytes.is_empty() {
                if testing {
                    self.said(VoicePiece { player: PlayerId(ECHO), here: false, mate: true, number, sound: bytes });
                } else {
                    client.speak(number, bytes);
                }
            }
        }
        !deaf
    }

    /// Once a picture, before [`Listening::hear`].
    pub fn voices(&mut self, client: &mut Client, now: &Hears) {
        client.hears(now.voices > 0.0, now.voices > 0.0 && now.others);
        for piece in client.voices() {
            self.said(piece);
        }
        let v = &mut self.voices;
        // By the clock: a microphone that is not there gives nothing at all.
        if v.mouth.as_ref().is_some_and(Mouth::talks) {
            v.deaf += now.seconds;
        }
        client.microphone_deaf(v.deaf > DEAF);
        for (n, held) in v.lanes.iter_mut().enumerate() {
            let Some((who, throat)) = held else { continue };
            let lane = self.post.lane(n);
            throat.sound(lane.left(), &mut v.sound);
            lane.put(&v.sound);
            v.sound.clear();
            // The test is heard also with the others' voices turned off.
            let loud = if who.0 == ECHO { 1.0 } else { now.voices } * now.volumes.all;
            lane.sides(placed(client, *who, now.head, client.scale() as f32).map(|side| side * loud));
        }
    }

    fn said(&mut self, piece: VoicePiece) {
        let who = (piece.player.0, piece.here, piece.mate);
        let v = &mut self.voices;
        let known = v.lanes.iter().position(|l| l.as_ref().is_some_and(|l| l.0 == who));
        // The way of somebody who has stopped, once everything of them is played.
        let free = |n: &usize| v.lanes[*n].as_ref().is_none_or(|l| !l.1.talks() && self.post.lane(*n).left() == 0);
        let Some(n) = known.or_else(|| (0..LANES).find(free)) else { return };
        if known.is_none() {
            v.lanes[n] = Throat::new().map(|t| (who, t));
        }
        if let Some((_, throat)) = &mut v.lanes[n] {
            throat.came(piece.number, piece.sound);
        }
    }
}

/// How loud somebody is left and right.
fn placed(client: &Client, (player, here, mate): Who, head: Head, scale: f32) -> [f32; 2] {
    let at = client.others().iter().find(|o| here && o.player.0 == player);
    let at = at.map(|o| o.feet.map(|mm| (mm / 1000.0) as f32 / scale));
    sides(at, mate, head)
}

/// Mates are heard at full strength wherever they are, and out of sight from the middle.
fn sides(at: Option<Place>, mate: bool, head: Head) -> [f32; 2] {
    let Some(at) = at else { return if mate { [1.0; 2] } else { [0.0; 2] } };
    let (east, north) = (at[0] - head.at[0], at[2] - head.at[2]);
    let far = east.hypot(north);
    let gain = match mate {
        true => 1.0,
        false => (CLOSE / far.max(CLOSE)).sqrt() * ((REACH - far) / 8.0).clamp(0.0, 1.0),
    };
    // Right beside the head there is no side.
    let aside = (east.atan2(north) - head.turn).sin() * ASIDE * (far / 2.0).min(1.0);
    [1.0 - aside, 1.0 + aside].map(|part| gain * part.sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voices_come_from_where_people_are() {
        let head = Head { at: [10.0, 2.0, 10.0], turn: 0.0 };
        assert_eq!((sides(None, true, head), sides(None, false, head)), ([1.0; 2], [0.0; 2]));
        let east = |far: f32, mate| sides(Some([10.0 + far, 0.0, 10.0]), mate, head);
        assert!(east(10.0, true)[1] > east(10.0, true)[0]);
        // The same place is on the left for whoever looks south.
        let south = Head { turn: std::f32::consts::PI, ..head };
        assert!(sides(Some([20.0, 0.0, 10.0]), true, south)[0] > 1.0);
        // Others fade away with every step, and nothing is left where the server stops.
        let loud: Vec<f32> = [1.0, 5.0, 15.0, 30.0, 36.0].map(|far| east(far, false)[1]).to_vec();
        assert!(loud.windows(2).skip(1).all(|w| w[0] > w[1]), "{loud:?}");
        assert_eq!(east(40.0, false), [0.0; 2]);
    }
}
