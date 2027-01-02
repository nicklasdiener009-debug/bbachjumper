//! What is worked out from places and times and not told as an event: the own body, game in the
//! wild, arrows that pass, thunder, the clock of an expedition or a raid, and words of the team.

use super::{body, metres, place, Listening, BUILT};
use ff_client_core::{Animal, Client, Health, Shape};
use ff_protocol::Doing;
use ff_sound::{Place, Room};
use ff_weather::Kind;
use std::collections::BTreeMap;

/// Percent of life below which the own heart is heard.
/// The hounds of a kennel, as the server counts the kinds of animals.
const HOUND: u8 = 4;
const GOOSE: u8 = 5;
const GOAT: u8 = 6;
const STAG: u8 = 7;
const SHEEP: u8 = 8;
const HORSE: u8 = 9;
const WOLF: u8 = 3;
/// By kind: deer, boar, hare, wolf, hound. A wolf that runs off yelps.
const SCARED: [&str; 10] = [
    "deer_snort",
    "boar_squeal",
    "scurry",
    "hound_yelp",
    "hound_yelp",
    "wings",
    "goat_bleat",
    "deer_snort",
    "sheep_bleat",
    "horse_snorts",
];
/// How loud their steps and falls are, by kind.
const HEAVY: [f32; 10] = [1.0, 1.0, 0.4, 0.7, 0.6, 0.2, 0.7, 1.0, 0.6, 1.3];
const WEAK: u8 = 35;
/// Seconds between two rummages of somebody who searches an old machine.
const RUMMAGE_EVERY: f64 = 1.1;
/// Metres that game goes between two steps that are heard.
const STRIDE: f32 = 1.1;
/// Seconds and metres around the end of an arrow in which game that is gone was hit.
const HIT_S: f64 = 1.0;
const HIT_M: f32 = 3.0;
/// An arrow is heard that passes the head this close, in metres.
const PASSES_M: f64 = 8.0;
/// Seconds before the end of an expedition, or the start of a raid, at which a bell strikes.
const BELLS: [f64; 3] = [300.0, 120.0, 60.0];
/// The last seconds are counted aloud.
const COUNTED: f64 = 10.0;
/// Ticks in which it thunders at most once.
const THUNDER: u64 = 160;

/// One piece of game, as it was seen last.
struct Game {
    kind: u8,
    at: Place,
    went: f32,
    fleeing: bool,
    /// When it calls next.
    calls: f64,
}

#[derive(Default)]
pub(super) struct Alive {
    /// What sounds a little later.
    later: Vec<(f64, &'static str, Place)>,
    /// When the heart beats next, and when somebody rummages on.
    beat: f64,
    rummage: f64,
    /// When the burning grass is heard next.
    flames: f64,
    game: BTreeMap<u16, Game>,
    /// Where arrows ended just now.
    ends: Vec<(f64, Place)>,
    /// Seconds left of a round, until its exits open, and until the exit lets go; until a raid.
    round: Option<(f64, f64, Option<f64>)>,
    raid: Option<f64>,
    thunder: u64,
    /// The last line of the team's chat, and what each member points at.
    said: Option<u32>,
    points: BTreeMap<u32, u64>,
    /// Since when each of the others uses something.
    uses: BTreeMap<u32, u64>,
    /// Since when each claps.
    claps: BTreeMap<u32, u64>,
}

/// Even over all numbers, the same on every machine.
fn chance(n: u64) -> u64 {
    let z = n.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z ^ (z >> 31)
}

fn apart(a: Place, b: Place) -> f32 {
    (0..3).map(|n| (a[n] - b[n]).powi(2)).sum::<f32>().sqrt()
}

/// From the same side, but never farther away than that, or it would not be heard.
pub(super) fn toward(head: Place, at: Place, most: f32) -> Place {
    let share = (most / apart(head, at).max(0.1)).min(1.0);
    std::array::from_fn(|n| head[n] + (at[n] - head[n]) * share)
}

/// Seconds to the next beat of the heart; `None`: all is well, or nothing beats.
fn heart(health: &Health) -> Option<f64> {
    let beats = health.lies_until.is_none() && (1..WEAK).contains(&health.life);
    beats.then(|| 0.55 + 0.5 * f64::from(health.life) / f64::from(WEAK))
}

/// Whether the time left has just gone below one of these.
fn passed(before: f64, left: f64, marks: &[f64]) -> bool {
    marks.iter().any(|m| before > *m && left <= *m)
}

/// Whether another of the last seconds has begun.
fn counted(before: f64, left: f64) -> bool {
    left > 0.0 && left <= COUNTED && before.ceil() > left.ceil()
}

impl Listening {
    /// What was heard since the last call, as news of the menus: `caption_<sound>`, and
    /// `caption_own_<sound>` where it has no place. They show those that have words in `news.json`.
    pub fn captions(&mut self) -> Vec<String> {
        let key = |(name, placeless): (String, bool)| format!("caption_{}{name}", if placeless { "own_" } else { "" });
        self.ear.take_heard().into_iter().map(key).collect()
    }
}

impl Listening {
    pub(super) fn alive(&mut self, client: &Client, menu: bool) {
        let now = self.now;
        let (due, later) = std::mem::take(&mut self.alive.later).into_iter().partition(|l| l.0 <= now);
        self.alive.later = later;
        let due: Vec<(f64, &str, Place)> = due;
        for (_, name, at) in due {
            self.sound(name, Some(at), 1.0);
        }
        if menu {
            return;
        }
        self.body(client);
        self.game(client);
        self.clocks(client);
        self.thunder(client);
        self.grass(client);
        self.words(client);
        self.reaching(client);
        self.clapping(client);
    }

    fn body(&mut self, client: &Client) {
        if let Some(next) = heart(client.health()).filter(|_| self.now >= self.alive.beat) {
            self.sound("heartbeat", None, 1.0);
            self.alive.beat = self.now + next;
        }
        if client.searching().is_some() && self.now >= self.alive.rummage {
            self.sound("rummage", None, 1.0);
            self.alive.rummage = self.now + RUMMAGE_EVERY;
        }
    }

    /// The nearest square of burning grass crackles.
    fn grass(&mut self, client: &Client) {
        if self.now < self.alive.flames {
            return;
        }
        let (tick, me) = (client.moment().0, client.me().pos);
        let middle = |n: i32| n.saturating_mul(ff_api::BURN_MM).saturating_add(ff_api::BURN_MM / 2);
        let burning = client.burnt().iter().filter(|(_, ends)| **ends > tick);
        let near = burning.map(|((x, z), _)| client.land().land().on_ground(middle(*x), middle(*z)));
        if let Some(at) = near.min_by_key(|p| p.distance(me)) {
            self.sound("grass_burns", Some(metres(&at)), 1.0);
            self.alive.flames = self.now + 2.2;
        }
    }

    /// An arrow ended here: whatever falls beside it now was hit.
    pub(super) fn arrow_ends(&mut self, at: Place) {
        self.alive.ends.push((self.now, at));
    }

    /// An arrow of somebody else that will pass close by.
    pub(super) fn arrow_flies(&mut self, client: &Client, from: ff_base::Pos, speed: ff_base::Pos) {
        let mut head = client.me().feet;
        head[1] += 1500.0 * f64::from(client.size_of(None).factor);
        let from = [from.x, from.y, from.z].map(f64::from);
        if let Some((seconds, at)) = passes(head, from, [speed.x, speed.y, speed.z].map(f64::from), self.scale.into()) {
            // The sound is loudest a little after its start.
            self.alive.later.push((self.now + (seconds - 0.28).max(0.0), "arrow_flies", at));
        }
    }

    /// Steps and calls of deer, boar and hares, and the fall of one that was hit.
    fn game(&mut self, client: &Client) {
        let now = self.now;
        self.alive.ends.retain(|e| now - e.0 < HIT_S);
        let mut before = std::mem::take(&mut self.alive.game);
        let mut seen = BTreeMap::new();
        for a in client.animals() {
            let Animal { id, kind, fleeing, .. } = *a;
            let at = a.feet.map(|mm| (mm / 1000.0) as f32);
            let rest = 20.0 + (chance(u64::from(id) ^ (now as u64) << 16) % 50) as f64;
            // A hound that is out barks as it runs.
            let rest = if kind == HOUND { rest / 14.0 } else { rest };
            // A wolf that is about keeps growling.
            let rest = if kind == WOLF { rest / 8.0 } else { rest };
            let Some(old) = before.remove(&id) else {
                if kind == HOUND && !fleeing {
                    self.sound("hound_bark", Some(at), 1.0);
                }
                seen.insert(id, Game { kind, at, went: 0.0, fleeing, calls: now + rest });
                continue;
            };
            let mut new = Game { kind, at, went: old.went + apart(at, old.at) / self.scale, fleeing, calls: old.calls };
            if new.went >= STRIDE {
                // Somebody who is suddenly elsewhere didn't walk there.
                if new.went < STRIDE * 4.0 && !(kind == GOOSE && fleeing) {
                    let strength = if fleeing { 1.0 } else { 0.5 };
                    self.sound("game_step", Some(at), strength * HEAVY[usize::from(kind.min(9))]);
                }
                new.went = 0.0;
            }
            if fleeing && !old.fleeing {
                // One that runs home yelps.
                self.sound(SCARED[usize::from(kind.min(9))], Some(at), 1.0);
            } else if !fleeing && now >= old.calls {
                new.calls = now + rest;
                // Hares are silent.
                let call = match kind {
                    0 => Some(("deer_snort", 0.6)),
                    1 => Some(("boar_grunt", 0.6)),
                    WOLF => Some(("wolf_growl", 0.8)),
                    HOUND => Some(("hound_bark", 0.9)),
                    GOOSE => Some(("goose_mutter", 1.0)),
                    GOAT => Some(("goat_bleat", 0.7)),
                    STAG => Some(("deer_snort", 0.8)),
                    SHEEP => Some(("sheep_bleat", 0.7)),
                    HORSE => Some(("horse_snorts", 0.8)),
                    _ => None,
                };
                if let Some((name, loud)) = call {
                    self.sound(name, Some(at), loud);
                }
            }
            seen.insert(id, new);
        }
        for old in before.into_values() {
            if old.kind != HOUND && self.alive.ends.iter().any(|e| apart(e.1, old.at) < HIT_M * self.scale) {
                self.sound("game_falls", Some(old.at), HEAVY[usize::from(old.kind.min(9))]);
            }
        }
        self.alive.game = seen;
    }

    /// The exits of an expedition open, its time runs out, or a raid the team is bound to comes near.
    fn clocks(&mut self, client: &Client) {
        let round = client.round_times();
        if let (Some((ends, opens, _)), Some((left, shut, leaves))) = (self.alive.round, round) {
            if opens > 0.0 && shut <= 0.0 {
                self.sound("exits_open", None, 1.0);
            }
            if passed(ends, left, &BELLS) {
                self.sound("round_bell", None, 1.0);
            }
            let exit = self.alive.round.and_then(|r| r.2).zip(leaves);
            if counted(ends, left) || exit.is_some_and(|(was, is)| counted(was, is)) {
                self.sound("last_seconds", None, 1.0);
            }
        }
        self.alive.round = round;

        let raid = &client.progress().raid;
        let (tick, part) = client.moment();
        let waits = raid.bound && !raid.raiding && !raid.raided && raid.starts > tick;
        let left = waits.then(|| ((raid.starts - tick) as f64 - f64::from(part)) * super::TICK);
        if let (Some(before), Some(left)) = (self.alive.raid, left) {
            if passed(before, left, &BELLS) {
                self.sound("round_bell", None, 1.0);
            }
            if counted(before, left) {
                self.sound("last_seconds", None, 1.0);
            }
        }
        self.alive.raid = left;
    }

    /// In a storm, which follows from the tick: everybody hears the same.
    fn thunder(&mut self, client: &Client) {
        let (tick, _) = client.moment();
        let slot = tick / THUNDER;
        if slot == std::mem::replace(&mut self.alive.thunder, slot) || self.room == Room::Cave {
            return;
        }
        let sky = crate::weather::turned(client).at(0, tick);
        let dice = chance(slot);
        if sky.kind != Kind::Storm || sky.rain * 2 < ff_weather::ALL || dice % 100 >= 45 {
            return;
        }
        let near = (dice >> 8).is_multiple_of(4);
        let turn = (dice >> 16) as u16 as f32 / 65_536.0 * std::f32::consts::TAU;
        let away = if near { 60.0 } else { 220.0 } * self.scale;
        let feet = client.me().feet.map(|mm| (mm / 1000.0) as f32);
        let at = [feet[0] + away * turn.sin(), feet[1] + 40.0 * self.scale, feet[2] + away * turn.cos()];
        let strength = if self.room == Room::Hall { 0.5 } else { 1.0 };
        self.sound(if near { "thunder_near" } else { "thunder_far" }, Some(at), strength);
    }

    /// A line of a teammate in the chat, or a place they point at.
    fn words(&mut self, client: &Client) {
        let me = client.player();
        let newest = client.said().iter().map(|s| s.serial).max().unwrap_or(0);
        if let Some(before) = self.alive.said {
            if client.said().iter().any(|s| s.serial > before && Some(s.player) != me) {
                self.event("ServerMessage.Said", 0, None);
            }
        }
        self.alive.said = Some(newest);
        let feet = client.me().feet.map(|mm| (mm / 1000.0) as f32);
        let mut points = BTreeMap::new();
        for p in client.points() {
            let new = self.alive.points.get(&p.player.0).is_none_or(|age| p.age_us < *age);
            if new && Some(p.player) != me {
                let at = toward(feet, metres(&p.pos), 25.0 * self.scale);
                self.event_as("ServerMessage.Pointed", 0, Some(at), self.scale);
            }
            points.insert(p.player.0, p.age_us);
        }
        self.alive.points = points;
    }

    /// Hands that clap, the own ones too.
    fn clapping(&mut self, client: &Client) {
        let own = client.me().player.map(|player| (player, client.me().does, client.me().feet));
        let mut claps = BTreeMap::new();
        for (player, does, feet) in client.others().iter().map(|o| (o.player, o.does, o.feet)).chain(own) {
            if does.doing != (Doing::Claps {}) {
                continue;
            }
            let new =
                claps.insert(player.0, does.since).is_none() && self.alive.claps.get(&player.0) != Some(&does.since);
            if new && self.now > 1.0 {
                self.sound_as("claps", Some(feet.map(|mm| (mm / 1000.0) as f32)), 1.0, body(client, player.0));
            }
        }
        self.alive.claps = claps;
    }

    /// Somebody else puts a hand into a chest.
    fn reaching(&mut self, client: &Client) {
        let mut uses = BTreeMap::new();
        for o in client.others().iter().filter(|o| matches!(o.does.doing, Doing::Handling {})) {
            let new = self.alive.uses.get(&o.player.0) != Some(&o.does.since);
            uses.insert(o.player.0, o.does.since);
            let Some(chest) = o.does.at.filter(|_| new && self.now > 1.0) else { continue };
            let Some(Shape::Block { kind: ff_api::BuildKind::Machine { id }, .. }) =
                client.building().get(chest).map(|b| &b.shape)
            else {
                continue;
            };
            let is = client.content().machine(*id).map(|m| m.id.as_str());
            if matches!(is, Some("chest" | "storehouse" | "wall_store")) {
                self.sound_as("pick_up", place(client, chest), 1.0, BUILT);
            }
        }
        self.alive.uses = uses;
    }
}

/// Seconds until something that flies straight on comes closest to the head, and where that is.
/// `None` when it stays away. Millimetres, and millimetres a second; the place in metres.
fn passes(head: [f64; 3], from: [f64; 3], speed: [f64; 3], scale: f64) -> Option<(f64, Place)> {
    let fast: f64 = speed.iter().map(|v| v * v).sum();
    if fast < 1.0 {
        return None;
    }
    let seconds = (0..3).map(|n| (head[n] - from[n]) * speed[n]).sum::<f64>() / fast;
    let at: [f64; 3] = std::array::from_fn(|n| (from[n] + speed[n] * seconds) / 1000.0);
    let near = (0..3).map(|n| (at[n] - head[n] / 1000.0).powi(2)).sum::<f64>().sqrt();
    ((0.05..3.0).contains(&seconds) && near < PASSES_M * scale).then(|| (seconds, at.map(|m| m as f32)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arrow_is_heard_where_it_passes() {
        let (seconds, at) = passes([0.0; 3], [-20_000.0, 0.0, 3000.0], [40_000.0, 0.0, 0.0], 1.0).unwrap();
        assert!((seconds - 0.5).abs() < 1e-9 && apart(at, [0.0, 0.0, 3.0]) < 0.01);
        // Too far to the side, away from the head, and one that does not move.
        assert_eq!(passes([0.0; 3], [-20_000.0, 0.0, 9000.0], [40_000.0, 0.0, 0.0], 1.0), None);
        // In a land twelve times as large it is heard twelve times as far beside the head.
        assert!(passes([0.0; 3], [-20_000.0, 0.0, 9000.0], [40_000.0, 0.0, 0.0], 12.0).is_some());
        assert_eq!(passes([0.0; 3], [20_000.0, 0.0, 0.0], [40_000.0, 0.0, 0.0], 1.0), None);
        assert_eq!(passes([0.0; 3], [0.0; 3], [0.0; 3], 1.0), None);
    }

    #[test]
    fn the_heart_beats_faster_the_weaker_the_body() {
        let at = |life| heart(&Health { life, ..Health::default() });
        assert!(at(5).unwrap() < at(30).unwrap());
        assert_eq!([at(0), at(35), at(100)], [None; 3]);
        assert_eq!(heart(&Health { life: 10, lies_until: Some(1), ..Health::default() }), None);
    }

    #[test]
    fn bells_and_last_seconds_come_once() {
        let mut heard = (0, 0);
        let mut before = 400.0;
        for n in (0..=4000).rev() {
            let left = f64::from(n) / 10.0;
            heard.0 += u32::from(passed(before, left, &BELLS));
            heard.1 += u32::from(counted(before, left));
            before = left;
        }
        assert_eq!(heard, (3, 10));
    }

    #[test]
    fn far_things_are_heard_from_their_side() {
        assert_eq!(toward([0.0; 3], [100.0, 0.0, 0.0], 25.0), [25.0, 0.0, 0.0]);
        assert_eq!(toward([0.0; 3], [10.0, 0.0, 0.0], 25.0), [10.0, 0.0, 0.0]);
    }
}
