//! What a fighter needs to see, quiet and in the middle of the sight: a ring that says from where
//! the own strike comes and what the guard covers, from where a strike against the player comes, life
//! and breath, where a blow came from, and what became of the own strike. It is drawn anew with every picture.

use crate::kit::Kit;
use crate::look::*;
use crate::measured;
use egui::{pos2, vec2, Align2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, Vec2};

/// Seconds that a blow taken is shown, and one of the own.
const TAKEN: f64 = 0.6;
const GIVEN: f64 = 0.2;
/// An enemy struck down.
const DOWNED: f64 = 0.8;
/// The same blow told again within this time is the same one: the game's news may be read twice.
const SAME: f64 = 0.05;
/// Radius of the ring around the middle, and of the one that shows where a blow came from.
const RING: f32 = 38.0;
const AROUND: f32 = 104.0;
/// Where the mark of a coming strike begins, and where it is when the strike lands.
const FAR: f32 = 78.0;
const LANDS: f32 = 54.0;
/// Seconds from when a strike can't turn any more until it lands.
const FLIES: f32 = 0.5;
/// Metres within which a strike is meant for the player, and how far to the side it may be aimed, in degrees.
const REACH: f64 = 3.2;
const MEANT: f32 = 50.0;
/// Whoever is this far to the side is not looked at: it is only said where they are.
const IN_SIGHT: f32 = 50.0;
/// How far off a guard may be and still hold, in degrees, as `fight_guard_width` has it.
const COVERS: f32 = 36.0;
/// Seconds that the quick answer after a parry can wait.
const ANSWER: f32 = 40.0 / 60.0;
/// How long the line of life is.
pub(super) const LEFT: f32 = 40.0;
/// The bar of life, from that margin.
const BAR_FROM: f32 = 78.0;
pub(super) const BAR_TO: f32 = 280.0;

/// What the running game tells of the own fight, once a picture. Numbers as in `FfSword` and
/// `FfFights` of the client; all that is shown of them is decided here.
#[derive(Clone, Debug, Default)]
pub struct Fight {
    pub player: u32,
    pub armed: bool,
    pub weapon: u32,
    pub doing: u32,
    /// Seconds since `doing` began, and how long a wind-up takes in all.
    pub since: f32,
    pub length: f32,
    /// Where the strike comes from or the guard is, in degrees: 0 above, 90 right, -90 left.
    pub side: f32,
    /// Life and breath, 1 is full, and the breath the next strike takes.
    pub life: f32,
    pub breath: f32,
    pub strike_breath: f32,
    /// Bow or staff: seconds of holding after which it can be let go, and after which it gives the most.
    pub hold: [f32; 2],
    pub lies: bool,
    pub gets_up_in: f32,
    /// Where the player stands (metres east and north) and looks (degrees clockwise from north).
    pub feet: [f64; 2],
    pub turn: f32,
    /// For so many seconds more the next strike is a quick one.
    pub answer: f32,
    /// News since the last step of the game.
    pub blows: Vec<Blow>,
    /// Everybody of other teams with a weapon in the hand.
    pub rivals: Vec<Rival>,
    /// Marks of spells that have not burst yet.
    pub spells: Vec<Spell>,
}

/// Somebody else's `FfSword`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rival {
    pub feet: [f64; 2],
    pub turn: f32,
    pub weapon: u32,
    pub doing: u32,
    pub stab: bool,
    /// This strike has met something already.
    pub spent: bool,
    pub since: f32,
    pub side: f32,
}

/// One `FfSpell`: 0 gale, 1 frost, 2 ember.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spell {
    pub spell: u32,
    pub at: [f64; 2],
    pub radius: f32,
    pub left: f32,
}

/// A strike that is on its way to the player.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Coming {
    /// From somebody in sight: the side of the own guard that holds it, whether it is a thrust, and how much of its
    /// way is done. 0 while it can still turn.
    Side { side: f32, stab: bool, done: f32 },
    /// The same from bare hands that grab, which no guard holds.
    Grab { done: f32 },
    /// From somebody out of sight: where they are, seen from where the player looks.
    Behind { from: f32 },
}

/// One `FfBlow`, with where it came from: the feet of the striker, or the place it met.
#[derive(Clone, Copy, Debug, Default)]
pub struct Blow {
    pub what: u32,
    pub by: u32,
    pub who: u32,
    /// 1 is a whole life.
    pub damage: f32,
    /// Metres east and north.
    pub from: [f64; 2],
}

const STRUCK: u32 = 1;
const BLOCKED: u32 = 2;
const PARRIED: u32 = 3;
const FELL: u32 = 5;
/// `FfSword.doing` and `weapon`.
const WINDS_UP: u32 = 1;
const STRIKES: u32 = 2;
const FISTS: u32 = 4;
const BOW: u32 = 5;
const KEYS_SECONDS: f64 = 15.0;
const STAVES: std::ops::RangeInclusive<u32> = 7..=9;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    /// The player was struck, held a blow with the guard, or turned it away.
    Took,
    Held,
    Turned,
    /// The own strike landed, was held by a guard, or was turned away.
    Hit,
    Stopped,
    Spoiled,
    /// The player struck somebody down.
    Downed,
}

#[derive(Clone, Copy, Debug)]
struct Mark {
    kind: Kind,
    other: u32,
    /// Compass direction of where it came from, so that it stays there when the player turns.
    bearing: f32,
    damage: f32,
    born: f64,
}

impl Mark {
    fn left(&self, now: f64) -> f32 {
        let life = match self.kind {
            Kind::Hit | Kind::Stopped | Kind::Spoiled => GIVEN,
            Kind::Downed => DOWNED,
            _ => TAKEN,
        };
        fade(now - self.born, life)
    }
}

#[derive(Default)]
pub struct FightHud {
    fight: Fight,
    marks: Vec<Mark>,
    /// Nothing pulses: the player has turned the movement of the camera off.
    pub calm: bool,
    /// The life before the last blow, and when it came.
    lost: Option<(f32, f64)>,
    /// Since when a weapon has been out, while it is.
    armed_since: Option<f64>,
}

/// What is left of something that is shown for `life` seconds: 1 at first, then down to 0.
fn fade(age: f64, life: f64) -> f32 {
    (1.0 - age / life).clamp(0.0, 1.0) as f32
}

/// The compass direction from one place to another, in degrees clockwise from north.
fn bearing(from: [f64; 2], to: [f64; 2]) -> f32 {
    (to[0] - from[0]).atan2(to[1] - from[1]).to_degrees() as f32
}

/// The short way round, in degrees.
fn round(degrees: f32) -> f32 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

impl Fight {
    /// What this one is about to do to the player.
    fn coming(&self, r: &Rival) -> Option<Coming> {
        let swings = r.weapon != BOW && !STAVES.contains(&r.weapon) && !r.spent;
        let gap = (r.feet[0] - self.feet[0]).hypot(r.feet[1] - self.feet[1]);
        let aims = round(bearing(r.feet, self.feet) - r.turn).abs() <= MEANT;
        if !swings || gap > REACH || !aims || self.lies {
            return None;
        }
        let flies = r.doing == STRIKES;
        let from = round(bearing(self.feet, r.feet) - self.turn);
        if from.abs() > IN_SIGHT {
            // where the player can't see it, only once it can't be called back
            return flies.then_some(Coming::Behind { from });
        }
        let done = if flies { (r.since / FLIES).clamp(0.05, 1.0) } else { 0.0 };
        match r.doing {
            WINDS_UP | STRIKES if r.weapon == FISTS && r.stab => Some(Coming::Grab { done }),
            // what comes from their right is on the own left
            WINDS_UP | STRIKES => Some(Coming::Side { side: -r.side, stab: r.stab, done }),
            _ => None,
        }
    }
}

/// A direction on the screen: 0 degrees is up (ahead), 90 is right.
fn toward(degrees: f32) -> Vec2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    vec2(sin, -cos)
}

impl FightHud {
    pub fn update(&mut self, fight: Option<Fight>, now: f64) {
        let mut fight = fight.unwrap_or(Fight { life: 1.0, breath: 1.0, ..Fight::default() });
        self.marks.retain(|m| m.left(now) > 0.0);
        for blow in std::mem::take(&mut fight.blows) {
            let (mine, on_me) = (blow.by == fight.player, blow.who == fight.player);
            let (kind, other) = match blow.what {
                STRUCK if on_me => (Kind::Took, blow.by),
                BLOCKED if on_me => (Kind::Held, blow.by),
                PARRIED if on_me => (Kind::Turned, blow.by),
                STRUCK if mine => (Kind::Hit, blow.who),
                BLOCKED if mine => (Kind::Stopped, blow.who),
                FELL if mine && !on_me => (Kind::Downed, blow.who),
                PARRIED if mine => (Kind::Spoiled, blow.who),
                _ => continue,
            };
            if self.marks.iter().any(|m| m.kind == kind && m.other == other && now - m.born < SAME) {
                continue;
            }
            let bearing = bearing(fight.feet, blow.from);
            self.marks.push(Mark { kind, other, bearing, damage: blow.damage, born: now });
        }
        if fight.life < self.fight.life {
            let from = self.lost.filter(|(_, when)| now - when < 1.0).map_or(self.fight.life, |(life, _)| life);
            self.lost = Some((from, now));
        }
        self.armed_since = fight.armed.then(|| self.armed_since.unwrap_or(now));
        self.fight = fight;
    }

    /// Which words say the keys, for a while after a weapon was drawn.
    pub fn keys_hint(&self, now: f64) -> Option<&'static str> {
        let since = self.armed_since.filter(|since| now - since < KEYS_SECONDS && !self.fight.lies)?;
        // Bows and staves are told of by the tips.
        let blade = self.fight.weapon != BOW && !STAVES.contains(&self.fight.weapon);
        (blade && since <= now).then_some("fight.keys")
    }

    pub fn lies(&self) -> bool {
        self.fight.lies
    }

    /// Seconds until whoever lies on the ground stands again.
    pub fn gets_up_in(&self) -> f32 {
        self.fight.gets_up_in
    }

    /// The ring, the marks of blows and the time on the ground.
    pub fn show(&self, p: &Painter, kit: &Kit, screen: Rect, now: f64) {
        let f = &self.fight;
        let middle = screen.center();
        for mark in &self.marks {
            let left = mark.left(now);
            if left <= 0.0 {
                continue;
            }
            let from = mark.bearing - f.turn;
            match mark.kind {
                Kind::Took => {
                    if mark.damage > 0.0 {
                        edges(p, screen, left * (0.3 + mark.damage * 1.4).min(0.8));
                    }
                    arc(p, middle, AROUND, from, 24.0, 7.0, BAD.gamma_multiply(left));
                }
                Kind::Held => arc(p, middle, AROUND, from, 16.0, 4.0, TEXT.gamma_multiply(left * 0.85)),
                Kind::Turned => arc(p, middle, AROUND, from, 16.0, 6.0, GOLD.gamma_multiply(left)),
                Kind::Hit => tick_mark(p, middle, 5.0 + (mark.damage * 24.0).min(11.0), TEXT.gamma_multiply(left)),
                Kind::Stopped => {
                    let around = [0.0, 90.0, 180.0, 270.0].map(|turn| middle + toward(turn) * 12.0);
                    let rim = COAL.gamma_multiply(left * 0.7);
                    p.add(Shape::closed_line(around.to_vec(), Stroke::new(4.5, rim)));
                    p.add(Shape::closed_line(around.to_vec(), Stroke::new(2.0, SOFT.gamma_multiply(left))));
                }
                Kind::Downed => tick_mark(p, middle, 18.0, GOLD.gamma_multiply(left)),
                Kind::Spoiled => tick_mark(p, middle, 6.0, SOFT.gamma_multiply(left * 0.8)),
            }
        }
        if f.lies {
            let n = kit.words.number(f64::from(f.gets_up_in.max(0.0).ceil()), 0);
            let words = kit.words.with("hud.up_again", &[("n", &n)]);
            let on = Rect::from_center_size(middle + vec2(0.0, 70.0), vec2(240.0, 36.0));
            kit.look.plate(p, "leaf", on.expand(3.0));
            kit.write(p, on.center(), Align2::CENTER_CENTER, &words, BODY, TEXT, Weight::Bold);
        } else {
            self.spells(p, middle);
            if f.armed {
                self.ring(p, middle);
                f.rivals.iter().filter_map(|r| f.coming(r)).for_each(|c| self.strike(p, middle, c));
            }
        }
    }

    /// A strike that comes: the arc is where the guard has to be, and it closes in on the own ring as the strike does.
    fn strike(&self, p: &Painter, middle: Pos2, coming: Coming) {
        let turns = matches!(coming, Coming::Side { done, .. } | Coming::Grab { done } if done == 0.0);
        let (colour, wide) = if turns { (BAD.gamma_multiply(0.45), 3.0) } else { (BAD, 6.0) };
        let radius = |done: f32| FAR + (LANDS - FAR) * done;
        match coming {
            Coming::Side { side, stab, done } => {
                let holds = self.fight.doing == 5 && round(self.fight.side - side).abs() <= COVERS;
                let colour = if holds { CALM.gamma_multiply(if done > 0.0 { 1.0 } else { 0.6 }) } else { colour };
                arc(p, middle, radius(done), side, if stab { 11.0 } else { 26.0 }, wide, colour);
            }
            // broken all round: no side of the guard helps
            Coming::Grab { done } => {
                (0..8).for_each(|n| arc(p, middle, radius(done), n as f32 * 45.0, 9.0, wide, colour));
            }
            Coming::Behind { from } => {
                let (out, across) = (toward(from), toward(from + 90.0));
                let tip = middle + out * (AROUND + 34.0);
                let base = middle + out * (AROUND + 14.0);
                let points = vec![tip, base + across * 15.0, base - across * 15.0];
                p.add(Shape::convex_polygon(points, colour, Stroke::new(2.0, COAL)));
            }
        }
    }

    /// Whoever stands in the mark of a spell sees how long they have and which way is out.
    fn spells(&self, p: &Painter, middle: Pos2) {
        let f = &self.fight;
        for s in &f.spells {
            let gap = (s.at[0] - f.feet[0]).hypot(s.at[1] - f.feet[1]);
            if gap > f64::from(s.radius) || s.left <= 0.0 {
                continue;
            }
            let colour = [TEXT, CALM, EMBER][(s.spell as usize).min(2)];
            arc(p, middle, AROUND, 180.0, (s.left * 180.0).min(180.0), 3.0, colour.gamma_multiply(0.8));
            // in the very middle every way is as good
            if gap > 0.2 {
                let out = bearing(s.at, f.feet) - f.turn;
                let (way, across) = (toward(out), toward(out + 90.0));
                let tip = middle + way * (AROUND + 22.0);
                let base = tip - way * 10.0;
                p.add(Shape::line(vec![base + across * 12.0, tip, base - across * 12.0], Stroke::new(6.5, COAL)));
                p.add(Shape::line(vec![base + across * 12.0, tip, base - across * 12.0], Stroke::new(4.0, colour)));
            }
        }
    }

    fn ring(&self, p: &Painter, middle: Pos2) {
        let f = &self.fight;
        let done = if f.length > 0.0 { (f.since / f.length).clamp(0.0, 1.0) } else { 0.0 };
        // A bow and the staves are drawn, not swung: the ring fills, and a dot helps to aim.
        if f.weapon == BOW || STAVES.contains(&f.weapon) {
            p.circle(middle, 2.5, TEXT, Stroke::new(1.0, COAL));
            if f.doing == 1 {
                arc(p, middle, RING, 0.0, 180.0, 2.0, TEXT.gamma_multiply(0.2));
                let (wide, colour) = if done >= 1.0 { (6.0, GOLD) } else { (4.0, TEXT) };
                arc(p, middle, RING, done * 180.0, done * 180.0, wide, colour);
                let [least, most] = f.hold;
                // where a snap shot begins, until it is reached
                if least > f.since && least < f.length {
                    arc(p, middle, RING, least / f.length * 360.0, 3.0, 8.0, TEXT.gamma_multiply(0.7));
                }
                // held on when it is full: a second ring closes, and glows once nothing more is to be gained
                if done >= 1.0 && most > f.length {
                    let more = ((f.since - f.length) / (most - f.length)).clamp(0.0, 1.0);
                    let (wide, colour) = if more >= 1.0 { (4.0, EMBER) } else { (2.0, GOLD) };
                    arc(p, middle, RING + 8.0, more * 180.0, more * 180.0, wide, colour);
                }
            }
            return;
        }
        // After a parry the time to answer runs out along the ring.
        if f.answer > 0.0 && f.doing != STRIKES {
            arc(p, middle, RING - 9.0, 0.0, 180.0 * (f.answer / ANSWER).min(1.0), 3.0, GOLD);
        }
        let side = f.side;
        match f.doing {
            // Winding up: the arc grows from the side the strike comes from.
            1 => {
                arc(p, middle, RING, side, 40.0, 2.5, GOLD.gamma_multiply(0.6));
                arc(p, middle, RING, side, 4.0 + 36.0 * done, 6.0, GOLD);
            }
            // Striking: the whole arc, and a point that drives inward.
            2 => {
                arc(p, middle, RING, side, 40.0, 8.0, EMBER);
                let (out, across) = (toward(side), toward(side + 90.0));
                let tip = middle + out * (RING - 17.0);
                let base = middle + out * (RING - 6.0);
                let points = vec![tip, base + across * 7.0, base - across * 7.0];
                p.add(Shape::convex_polygon(points, EMBER, Stroke::new(1.0, COAL)));
            }
            // Guarding: a double arc, as wide as a shield.
            5 => {
                arc(p, middle, RING, side, 52.0, 5.0, CALM);
                arc(p, middle, RING + 8.0, side, 40.0, 3.0, CALM);
            }
            // Reeling: the ring is broken.
            4 => {
                for turn in [45.0, 135.0, 225.0, 315.0] {
                    arc(p, middle, RING, turn, 18.0, 4.0, BAD);
                }
            }
            // On the ground there is nothing to steer.
            7 => {}
            _ => arc(p, middle, RING, side, 22.0, 3.0, TEXT.gamma_multiply(0.6)),
        }
    }

    /// Life at the foot on the left, always: a heart, the number and one long bar, with food and water (0 to 1) below it.
    /// The piece of life just lost stays white for a moment. Breath is a thin line under life, and only with a weapon out.
    pub fn bars(&self, p: &Painter, kit: &Kit, screen: Rect, now: f64, needs: [Option<f32>; 2]) {
        use crate::fine::{body, Body};
        let f = &self.fight;
        let at = pos2(screen.left() + LEFT, screen.bottom() - 63.0);
        measured::pool(kit, p, at + vec2(120.0, 40.0), vec2(400.0, 190.0), 0.72);
        let hit = self.lost.map(|(_, when)| now - when).filter(|age| (0.0..1.0).contains(age));
        // Two or three beats of the heart that die away; with the camera still, one that only fades.
        let beat = hit.map_or(0.0, |age| {
            let beat = if self.calm { 1.0 } else { 0.5 + 0.5 * (age * 16.0).cos() as f32 };
            (1.0 - age as f32) * beat
        });
        let low = f.life < 0.25;
        let slow = if self.calm || !low { 0.0 } else { 0.5 + 0.5 * (now * 5.0).sin() as f32 };
        let ink = if beat > 0.4 || low { BAD } else { measured::BONE };
        body(p, Body::Life, at + vec2(9.0, 0.0), 21.0 + 4.0 * beat.max(slow * 0.6), ink);
        let n = kit.words.number(f64::from((f.life.clamp(0.0, 1.0) * 100.0).ceil()), 0);
        measured::words(p, at + vec2(28.0, -15.5), egui::Align::Min, &n, 27.0, ink, Weight::Title, true);
        let life = Rect::from_min_max(at + vec2(BAR_FROM, -5.0), at + vec2(BAR_TO, 5.0));
        let was = self.lost.filter(|(_, when)| now - when < 1.0).map_or(0.0, |(lost, _)| lost);
        measured::bar(p, life, f.life, was, [rgb(0xB92A20), rgb(0xEF5A3C)]);
        self.breath(p, life, now);
        let under = at.y + 26.5;
        let half = (BAR_TO - 14.0) / 2.0;
        let of = [(Body::Food, [rgb(0xC98A1F), rgb(0xF2C04E)]), (Body::Water, [rgb(0x2F7FB8), rgb(0x6CC3EE)])];
        for (n, ((sign, colours), part)) in of.into_iter().zip(needs).enumerate() {
            let Some(part) = part else { continue };
            let from = at.x + n as f32 * (half + 14.0);
            let colour = if part < 0.2 { BAD } else { measured::BONE };
            body(p, sign, pos2(from + 9.0, under), 14.0, colour);
            let on = Rect::from_min_max(pos2(from + 26.0, under - 3.0), pos2(from + half, under + 3.0));
            measured::bar(p, on, part, 0.0, colours);
        }
    }

    /// Breath is of use with a weapon out, or to whoever is hurt.
    fn breath(&self, p: &Painter, life: Rect, now: f64) {
        let f = &self.fight;
        if !f.armed {
            return;
        }
        let short = f.breath < f.strike_breath;
        let beat = if self.calm { 1.0 } else { 0.75 + 0.25 * (now * 9.0).sin() as f32 };
        let colour = if short { BAD.gamma_multiply(beat) } else { measured::BONE };
        let y = life.bottom() + 6.0;
        let x_of = |part: f32| life.left() + life.width() * part.clamp(0.0, 1.0);
        measured::line(p, pos2(life.left(), y), pos2(life.right(), y), 1.0, measured::faded(measured::BONE, 0.3), true);
        measured::line(p, pos2(life.left(), y), pos2(x_of(f.breath), y), 2.0, colour, true);
        // How much the next strike takes.
        if f.strike_breath > 0.0 && f.strike_breath < 1.0 {
            let x = x_of(f.strike_breath);
            measured::line(p, pos2(x, y - 3.0), pos2(x, y + 4.0), 1.5, measured::BONE, true);
        }
    }
}

/// A piece of a circle, `half` degrees to each side of `at`, with a dark rim so that it reads
/// against snow as well as against night.
fn arc(p: &Painter, middle: Pos2, radius: f32, at: f32, half: f32, wide: f32, colour: Color32) {
    let steps = (half / 4.0).ceil().max(2.0) as usize;
    let points: Vec<Pos2> =
        (0..=steps).map(|i| middle + toward(at - half + 2.0 * half * i as f32 / steps as f32) * radius).collect();
    let rim = COAL.gamma_multiply(f32::from(colour.a()) / 255.0 * 0.7);
    p.add(Shape::line(points.clone(), Stroke::new(wide + 2.5, rim)));
    p.add(Shape::line(points, Stroke::new(wide, colour)));
}

/// Four short strokes around the middle.
fn tick_mark(p: &Painter, middle: Pos2, long: f32, colour: Color32) {
    let rim = COAL.gamma_multiply(f32::from(colour.a()) / 255.0 * 0.7);
    for turn in [45.0, 135.0, 225.0, 315.0] {
        let way = toward(turn);
        let line = [middle + way * 6.0, middle + way * (6.0 + long)];
        p.line_segment(line, Stroke::new(4.5, rim));
        p.line_segment(line, Stroke::new(2.5, colour));
    }
}

/// Dark red that grows in from the edges of the screen.
fn edges(p: &Painter, screen: Rect, strength: f32) {
    let red = Color32::from_rgba_unmultiplied(140, 8, 0, (strength.clamp(0.0, 1.0) * 255.0) as u8);
    let inner = screen.shrink(screen.size().min_elem() * 0.18);
    let mut mesh = Mesh::default();
    let corners = |r: Rect| [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()];
    corners(screen).into_iter().for_each(|c| mesh.colored_vertex(c, red));
    corners(inner).into_iter().for_each(|c| mesh.colored_vertex(c, Color32::TRANSPARENT));
    for i in 0..4 {
        let next = (i + 1) % 4;
        mesh.add_triangle(i, next, 4 + i);
        mesh.add_triangle(next, 4 + next, 4 + i);
    }
    p.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Door, Menus};
    use serde_json::Value;

    struct Told(Option<Fight>);

    impl Door for Told {
        fn ask(&self, _: &Value) -> Value {
            Value::Null
        }
        fn send(&mut self, _: &Value) -> Value {
            Value::Null
        }
        fn fight(&mut self) -> Option<Fight> {
            self.0.clone()
        }
    }

    fn painted(fight: Option<Fight>) -> usize {
        let mut door = Told(fight);
        let mut menus = Menus::new(&door);
        let mut count = 0;
        for n in 0..3 {
            let mut out = menus.frame(&mut door, [1280, 720], f64::from(n) / 60.0, vec![]);
            out.textures.clear();
            count = out
                .shapes
                .iter()
                .map(|s| match &s.primitive {
                    egui::epaint::Primitive::Mesh(m) => m.indices.len(),
                    _ => 0,
                })
                .sum();
        }
        count
    }

    fn calm() -> Fight {
        Fight { player: 1, life: 1.0, breath: 1.0, ..Fight::default() }
    }

    #[test]
    fn a_blow_shows_where_it_came_from_and_fades() {
        let here = [10.0, 10.0];
        for (to, degrees) in [([10.0, 12.0], 0.0), ([12.0, 10.0], 90.0), ([8.0, 10.0], -90.0), ([10.0, 8.0], 180.0)] {
            assert!((bearing(here, to) - degrees).abs() < 0.001, "{to:?}");
        }
        // Looking east, a striker in the north is on the left.
        assert!(toward(bearing(here, [10.0, 12.0]) - 90.0).x < -0.99);
        assert_eq!([fade(0.0, TAKEN), fade(TAKEN / 2.0, TAKEN), fade(TAKEN * 2.0, TAKEN)], [1.0, 0.5, 0.0]);

        let blow = |what, by, who| Blow { what, by, who, damage: 0.2, from: [1.0, 0.0] };
        let blows = vec![blow(STRUCK, 2, 1), blow(PARRIED, 1, 2), blow(STRUCK, 2, 3)];
        let mut hud = FightHud::default();
        hud.update(Some(Fight { blows: blows.clone(), ..calm() }), 1.0);
        hud.update(Some(Fight { blows, ..calm() }), 1.01);
        let kinds: Vec<Kind> = hud.marks.iter().map(|m| m.kind).collect();
        assert_eq!(kinds, [Kind::Took, Kind::Spoiled], "read twice, and one between others");
        hud.update(Some(calm()), 1.3);
        assert_eq!(hud.marks.len(), 1, "the own one is gone first");
        hud.update(Some(calm()), 1.7);
        assert!(hud.marks.is_empty());
    }

    /// Everything is seen by somebody in the middle who looks east.
    #[test]
    fn a_coming_strike_shows_where_the_guard_has_to_be() {
        let me = Fight { armed: true, turn: 90.0, ..calm() };
        let ahead =
            Rival { feet: [1.8, 0.0], turn: 270.0, doing: STRIKES, since: 0.25, side: 90.0, ..Rival::default() };
        assert_eq!(me.coming(&ahead), Some(Coming::Side { side: -90.0, stab: false, done: 0.5 }));
        let winds = Rival { doing: WINDS_UP, ..ahead };
        assert_eq!(me.coming(&winds), Some(Coming::Side { side: -90.0, stab: false, done: 0.0 }));
        let grabs = Rival { weapon: FISTS, stab: true, ..ahead };
        assert_eq!(me.coming(&grabs), Some(Coming::Grab { done: 0.5 }));
        // from the north, which is on the left, only once it can't be called back
        let beside = Rival { feet: [0.0, 1.8], turn: 180.0, ..ahead };
        assert_eq!(me.coming(&beside), Some(Coming::Behind { from: -90.0 }));
        assert_eq!(me.coming(&Rival { doing: WINDS_UP, ..beside }), None);
        // over, too far away, meant for somebody else, or no blade at all
        for not in [
            Rival { spent: true, ..ahead },
            Rival { feet: [5.0, 0.0], ..ahead },
            Rival { turn: 90.0, ..ahead },
            Rival { weapon: BOW, ..ahead },
            Rival { doing: 5, ..ahead },
        ] {
            assert_eq!(me.coming(&not), None, "{not:?}");
        }
        let shown = |f: &Fight, rivals| painted(Some(Fight { rivals, ..f.clone() }));
        for one in [ahead, winds, grabs, beside] {
            assert!(shown(&me, vec![one]) > shown(&me, vec![]));
        }
    }

    #[test]
    fn standing_in_a_spell_and_the_time_to_answer_show() {
        let me = Fight { armed: true, ..calm() };
        let spell = Spell { spell: 1, at: [1.0, 0.0], radius: 2.0, left: 0.5 };
        let shown = |f: Fight| painted(Some(f));
        assert!(shown(Fight { spells: vec![spell], ..me.clone() }) > shown(me.clone()));
        let far = Spell { at: [3.0, 0.0], ..spell };
        assert_eq!(shown(Fight { spells: vec![far], ..me.clone() }), shown(me.clone()));
        assert!(shown(Fight { answer: 0.4, ..me.clone() }) > shown(me));
    }

    #[test]
    fn holding_a_bow_on_shows_more_and_more() {
        let bow = |since| Fight { weapon: 5, doing: 1, since, length: 0.75, hold: [0.33, 1.25], armed: true, ..calm() };
        // more is on the screen while a second ring grows round the full one
        assert!(painted(Some(bow(1.0))) > painted(Some(Fight { hold: [0.0; 2], ..bow(1.0) })));
        assert!(painted(Some(bow(0.1))) > painted(Some(Fight { hold: [0.0; 2], ..bow(0.1) })));
    }

    #[test]
    fn without_a_weapon_only_the_line_of_life_shows() {
        let nothing = painted(None);
        let resting = Fight { side: 90.0, doing: 1, since: 0.2, length: 0.4, breath: 0.05, ..calm() };
        assert_eq!(painted(Some(resting.clone())), nothing);
        assert!(painted(Some(Fight { armed: true, ..resting.clone() })) > nothing);
        // Life below full and lying on the ground show also without one.
        assert_ne!(painted(Some(Fight { life: 0.5, ..resting.clone() })), nothing);
        assert!(painted(Some(Fight { lies: true, gets_up_in: 4.0, ..resting })) > nothing);
    }
}
