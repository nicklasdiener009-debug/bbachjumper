//! The whole picture of a factory: told what stands where and what the simulation says, it gives
//! lists that an engine only has to copy into its instanced meshes.
//!
//! Things that stand still are grouped into batches: one model in one square of land. A batch is given
//! again only when something in it changes. Machines turn by themselves on the graphics chip, from
//! the numbers in [`Row::data`]. Goods are given for every picture.
//!
//! Squares beyond [`FAR`] look the same and cost less: nothing moves that far away, so belts that stop
//! are not told, fires are left out, and eight straight pieces of a belt are one copy of a longer model.
//! Beyond [`SMALL_GONE`] only machines and buildings are given, and beyond [`ALL_GONE`] nothing.

pub use crate::belt::BELT_CYCLE;
use crate::belt::{moved, OnBelt, Path, Piece, Source, NOSE, ROUND};
use crate::clock::{wrapped, Cycle};
use crate::inside::{Inside, Way, Work};
use crate::lift::{Lift, Parts};
use crate::marks::{EffectKind, Model};
use crate::moving::{Moved, Mover, Moving};
use crate::vec3::{Facing, Vec3};
use std::collections::{BTreeMap, BTreeSet};

/// Side of a square in metres.
pub const SQUARE: f32 = 64.0;
/// From this many metres on, a square is far. The engine has to end movement, fire and smoke, and show
/// the last level of detail of a belt, before that.
pub const FAR: f32 = 260.0;
/// From here on belts, pipes, their legs and everything else that is thin is too small to see.
pub const SMALL_GONE: f32 = 600.0;
/// From here on nothing built in a square is given, unless [`Scene::begin`] says otherwise.
pub const ALL_GONE: f32 = 1200.0;
/// A near square becomes far only this much further, so that nobody walks to and fro over the border.
const FAR_AGAIN: f32 = 40.0;
/// Pieces of a belt in one longer model, called like the piece with `_x8` behind it.
pub const LONG: u32 = 8;
/// So many squares may come near or go far in one picture, the nearest first,
const SQUARES_AT_ONCE: usize = 2;
/// and about so many rows of far squares are given in one. What is near never waits.
const FAR_ROWS_AT_ONCE: usize = 10_000;
/// The eye moves so far before squares are looked at again.
const EYE_MOVES: f32 = 4.0;
/// Seconds between two ticks of the simulation.
pub const TICK: f64 = 0.05;
/// Turns of the drive shaft in one cycle, so parts may turn at any multiple of a 24th.
/// `ff-sound`, motion.hlsl and bake.py have the same number.
pub const TURNS: f64 = 24.0;
/// The most pieces a heap on the ground shows.
const HEAP: usize = 12;
/// Metres between two pieces of a heap.
const HEAP_APART: f32 = 0.27;
/// Metres per second of goods that move up in a machine.
const INSIDE_SPEED: f32 = 1.6;
/// A belt that starts this close to an opening gets its goods from there.
const JOINED: f32 = 0.5;
/// Where a belt meets a machine or another belt, they are not further apart than this.
const TOUCHES: f32 = 0.2;
/// Metres between the legs of a belt, and from its start to the first one.
const LEGS: f32 = 3.0;
/// Which side of the corner at a point, see [`Scene::closing`].
const BEFORE: usize = 0x4000;
const BEHIND: usize = 0x8000;
/// A good that came out of a splitter or merger, and nobody knows yet from which opening.
const NEW: u8 = u8::MAX;
/// Goods make up for their way through a splitter on the belt behind it, within so many times that way.
const MAKES_UP: f32 = 3.0;
/// Steps of the liquid in the glass of a tank.
const LEVELS: f32 = 64.0;
/// The third number of a machine is its state, and in the fraction how full it is, below a half so that rounding gives
/// the state. Its [`Sign`] is added times 16. motion.hlsl takes them apart.
const FILLED: [f32; 2] = [0.01, 0.47];
const SIGNS: f32 = 16.0;
const FIRST_LEG: f32 = 1.0;
/// States of a thing's own begin here, in the place of [`State`]: the first word in `states` of its model is 4. An
/// open door is always the first and a shut one the second. motion.hlsl knows the same number.
const OWN: f32 = 4.0;
/// Seconds after which everything has built itself; unreal/Make/factory_parts/bake.py has the same number.
const RISES: f64 = 7.0;
/// A movement that repeats would jump when its beginning is forgotten, so that waits for as long as the clock allows.
const FORGET: f64 = 2000.0;
/// A belt this close to the ground needs none.
const LOW: f32 = 0.4;

/// A signal arm shows the same four states, so that nobody depends on colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum State {
    #[default]
    Running = 0,
    Waiting = 1,
    Blocked = 2,
    NoPower = 3,
}

/// What the arm on a machine says, in more words than [`State`]: how it moves depends on no more than that one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Sign {
    Works = 1,
    /// Nobody asks anything of it.
    Rests = 2,
    /// It lacks goods or fuel.
    Hungry = 3,
    /// What it made can't leave.
    Full = 4,
    NoPower = 5,
    /// A player switched it off, so it isn't a fault.
    Off = 6,
    /// Its pin is broken.
    Broken = 7,
    /// A player has to choose something first.
    Asks = 8,
    /// It works with less power than it needs.
    Strained = 9,
}

#[derive(Clone, Copy, Debug)]
pub struct Machine {
    /// Place in the list of models.
    pub model: u32,
    /// The middle of the floor.
    pub at: Vec3,
    /// Clockwise from north, in radians.
    pub turn: f32,
    /// Turns of the drive shaft per second.
    pub speed: f32,
}

/// What a batch holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Kind {
    Machine = 0,
    /// Pieces of 1 m along their way.
    Belt = 1,
    Fire = 2,
    Smoke = 3,
    Light = 4,
    /// Made for a belt 1 m above the ground, and stretched to its height.
    Leg = 5,
    Steam = 6,
    Sparks = 7,
    Dust = 8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    /// The square: its south-west corner is this many squares east and north.
    pub east: i32,
    pub north: i32,
    pub kind: Kind,
    /// Place in the list of models; for fire, smoke and light 0.
    pub model: u32,
}

/// Pieces of a belt, legs or effects that follow each other in one square; a machine is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Part {
    id: u32,
    /// Small, because there are half a million of them. No belt has 65 km.
    first: u16,
    count: u16,
}

/// One copy of a model. `data` holds
/// - for a machine, leg, fire, smoke or light: phase, cycles per second, state, and when it started or
///   stopped (4 for an open door, 5 for a shut one or other states of its own, and when that began; on the clock of [`Scene::clock`], negative when that is long ago);
/// - for a belt: phase, cycles per second, slant of its start, slant of its end.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Row {
    pub at: Vec3,
    pub facing: Facing,
    /// Stretches the model along its way, a leg upwards. 0 hides it.
    pub length: f32,
    pub data: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct Batch {
    pub key: Key,
    /// Whether anything stands elsewhere than before; if not, only `data` changed. No rows: it is gone.
    pub moved: bool,
    pub rows: Vec<Row>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Good {
    pub at: Vec3,
    /// In the picture before this one, for clean edges on moving things.
    pub before: Vec3,
    pub facing: Facing,
    /// How much it glows, 0 to 1.
    pub hot: f32,
}

struct Standing {
    is: Machine,
    state: State,
    /// See [`Sign`], 0 while nobody told.
    sign: u8,
    /// How full it is while it may turn, in steps of [`LEVELS`] from 1 on: one byte, for there are many machines. 0: not told.
    fill: u8,
    cycle: Cycle,
    switched: f32,
    /// When it began to build itself, and until when it does.
    rises: Option<(f32, f64)>,
    settles: f64,
    raised: Option<f32>,
    inside: Inside,
    seen: u64,
}

/// Their model, and place on the ground, height and turn of each.
type Legs = (u32, Vec<(Vec3, f32, f32)>);

struct Line {
    path: Path,
    model: u32,
    speed: f32,
    legs: Legs,
    cycle: Cycle,
    moving: bool,
    /// All of it turns as one, instead of running along.
    shaft: bool,
    goods: Vec<OnBelt>,
    seen: u64,
    source: Source,
    /// The [`Scene::building`] for which `source` was looked up.
    source_from: u64,
    crossing: Option<Box<Crossing>>,
}

/// A signal rope: one copy of its model, stretched from one end to the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rope {
    /// Another one while it says "on", so that nothing has to be known about it.
    pub model: u32,
    pub from: Vec3,
    pub to: Vec3,
}

/// A belt that begins at a splitter or merger. In the simulation goods get from belt to belt at once. Here they ride
/// over the table first, and are a little faster after it until they are where they belong.
struct Crossing {
    junction: u32,
    /// The opening it begins at.
    out: usize,
    /// For each good the opening it came in at.
    from: Vec<u8>,
}

/// A good, at the end of the last tick.
struct Sliding {
    good: u32,
    at: Vec3,
    moved: Vec3,
    facing: Facing,
    hot: f32,
}

#[derive(Default)]
pub struct Scene {
    models: Vec<Model>,
    /// Where nought is, in squares east and north, and how far away all is gone.
    origin: [i32; 2],
    end: f32,
    machines: BTreeMap<u32, Standing>,
    lines: BTreeMap<u32, Line>,
    /// Under what hangs over uneven land.
    feet: BTreeMap<u32, Legs>,
    /// By what they lead to and their number there. No line has the number of something with a switch.
    ropes: BTreeMap<(u32, u32), Rope>,
    /// The longer model of each model, if there is one.
    long: Vec<Option<u32>>,
    /// Each model with its other versions, called like it with `_2`, `_3` and so on behind it.
    versions: Vec<Vec<u32>>,
    batches: BTreeMap<Key, BTreeSet<Part>>,
    /// Whether something in it stands elsewhere.
    changed: BTreeMap<Key, bool>,
    /// What the engine has rows of.
    given: BTreeSet<Key>,
    /// Every square in which something was built, and behind how many of [`FAR`], [`SMALL_GONE`] and
    /// [`ALL_GONE`] it lies.
    squares: BTreeMap<(i32, i32), u8>,
    eye: Option<Vec3>,
    /// Machines that forget soon that they switched.
    settling: BTreeSet<u32>,
    /// The models that close a belt where it begins and where it ends free, for each model of a belt: `belt_2_start`
    /// and `belt_2_end` for `belt_2`, or else `belt_start` and `belt_end`. Without the first, the end is turned round and runs backwards.
    ends_of: Vec<Option<[u32; 2]>>,
    /// Those for its corners to the left and to the right: `belt_2_corner_left` or else `belt_corner_left`, and so on.
    corners_of: Vec<Option<[u32; 2]>>,
    /// What covers the bends of a pipe: `pipe_1_joint`, or `pipe_joint` for all.
    joint_of: Vec<Option<u32>>,
    /// The liquid in the glass of a tank, a metre high.
    gauge: Option<u32>,
    /// Where belts begin and end and where machines have openings for them, by the [`mark`] of their [`cell`], and whose they are.
    tips: BTreeSet<(u32, u32)>,
    /// The ways out of machines, by the metre they are in.
    openings: BTreeMap<[i32; 3], Vec<(u32, Vec3, f32)>>,
    /// Counts what was built and removed.
    building: u64,
    ticks: u64,
    now: f64,
    ticked: f64,
    sliding: Vec<Sliding>,
    /// The towers of lifts, which are lines too.
    lifts: BTreeMap<u32, Lift>,
    /// All pipes, with the colour of the liquid in them as 0xrrggbb, 0 for an empty one.
    pipes: BTreeMap<u32, u32>,
    /// How full the tanks near the player are, 0 to 1, and the colour of what is in them.
    levels: BTreeMap<u32, (f32, u32)>,
    /// What each door, trap or bell is: the number of the word in `states` of its model.
    own: BTreeMap<u32, u8>,
    /// Splitters and mergers.
    junctions: BTreeSet<u32>,
    /// What left a belt at its end in this tick, and the belts behind junctions with the way of each good on them.
    left: BTreeMap<u32, Vec<u32>>,
    crossings: Vec<(u32, Vec<f32>)>,
    moving: Moving,
    goods: BTreeMap<u32, Vec<Good>>,
    /// Goods that lie on the ground, see [`Self::loose`].
    loose: Vec<(u32, Good)>,
}

fn metre(p: Vec3) -> [i32; 3] {
    [p.x, p.y, p.z].map(|v| v.floor() as i32)
}

/// Places in the middle and at the edge of a metre are well inside such a cell, so that few have to be searched.
fn cell(p: Vec3) -> [i32; 3] {
    [p.x, p.y, p.z].map(|v| (v - 0.25).floor() as i32)
}

/// A cell as one number. Two cells may have the same, so who searches has to look at the place too.
fn mark([x, y, z]: [i32; 3]) -> u32 {
    (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ (z as u32).wrapping_mul(0xc2b2_ae3d)
}

fn key(kind: Kind, model: u32, at: Vec3) -> Key {
    Key { kind, model, east: (at.x / SQUARE).floor() as i32, north: (at.z / SQUARE).floor() as i32 }
}

/// The same places one after the other become one part.
fn parts(id: u32, keys: impl Iterator<Item = Key>) -> Vec<(Key, Part)> {
    let mut out: Vec<(Key, Part)> = vec![];
    for (n, key) in keys.enumerate() {
        match out.last_mut().filter(|o| o.0 == key) {
            Some(o) => o.1.count += 1,
            None => out.push((key, Part { id, first: n as u16, count: 1 })),
        }
    }
    out
}

/// A number that every player gets for this place, whatever was built there before or in what order.
fn dice(at: Vec3, origin: [i32; 2]) -> u64 {
    let mut out = 0u64;
    let squares = |n: i32| i64::from(n) * (SQUARE * 100.0) as i64;
    for (v, from) in [(at.x, squares(origin[0])), (at.y, 0), (at.z, squares(origin[1]))] {
        out = (out ^ ((v * 100.0).round() as i64 + from) as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        out ^= out >> 29;
    }
    out >> 8
}

/// Metres over the ground from the eye to the nearest place in a square.
fn distance(eye: Vec3, square: (i32, i32)) -> f32 {
    let beside = |eye: f32, n: i32| {
        let low = n as f32 * SQUARE;
        (low - eye).max(eye - low - SQUARE).max(0.0)
    };
    beside(eye.x, square.0).hypot(beside(eye.z, square.1))
}

/// Behind how many borders a square is, that was behind `was` of them: going away takes [`FAR_AGAIN`] longer.
/// The last one is at `end`.
fn step(away: f32, was: u8, end: f32) -> u8 {
    let borders = [FAR, SMALL_GONE, end].into_iter().enumerate();
    borders.filter(|&(n, at)| away > at + if usize::from(was) > n { 0.0 } else { FAR_AGAIN }).count() as u8
}

/// An even spread between 0 and 1, so that machines beside each other don't move in step.
fn scatter(id: u32) -> f64 {
    (id as f64 * 0.618_033_988_749_895).fract()
}

impl Line {
    fn data(&self, p: &Piece) -> [f32; 4] {
        let behind = if self.shaft { 0.0 } else { p.far / BELT_CYCLE };
        [(self.cycle.phase - behind).rem_euclid(1.0), self.cycle.rate, p.slant[0], p.slant[1]]
    }
}

impl Scene {
    pub fn new(models: Vec<Model>) -> Self {
        let long = |m: &Model| models.iter().position(|l| l.name == format!("{}_x{LONG}", m.name));
        let long = models.iter().map(|m| long(m).map(|i| i as u32)).collect();
        let named = |name: String| models.iter().position(|m| m.name == name).map(|i| i as u32);
        let others = |m: &Model| (2..).map_while(|n| named(format!("{}_{n}", m.name))).collect::<Vec<_>>();
        let versions = (0..).zip(&models).map(|(i, m)| [vec![i], others(m)].concat()).collect();
        // A better belt's own piece, such as `belt_2_end`, or the one that all of them share.
        let part = |m: &Model, what: &str| {
            let kind = m.name.rsplit_once('_')?.0;
            named(format!("{}_{what}", m.name)).or_else(|| named(format!("{kind}_{what}")))
        };
        let ends = |m: &Model| {
            let end = part(m, "end")?;
            Some([part(m, "start").unwrap_or(end), end])
        };
        let ends_of = models.iter().map(ends).collect();
        let corners = |m: &Model| Some([part(m, "corner_left")?, part(m, "corner_right")?]);
        let corners_of = models.iter().map(corners).collect();
        let joint_of = models.iter().map(|m| part(m, "joint")).collect();
        let gauge = named("gauge".into());
        Self { models, long, versions, ends_of, corners_of, joint_of, gauge, end: ALL_GONE, ..Default::default() }
    }

    /// Forgets everything that stands, and begins anew with nought this many squares east and north, so that places
    /// far out in a large world stay exact. Nothing is given from `end` metres on.
    pub fn begin(&mut self, origin: [i32; 2], end: f32) {
        *self = Self { origin, end, ..Self::new(std::mem::take(&mut self.models)) };
    }

    /// Where the eye is, for every picture. Without it nothing is far.
    pub fn look(&mut self, eye: Vec3) {
        if self.eye.is_some_and(|e| (e - eye).length() < EYE_MOVES) {
            return;
        }
        let mut turns: Vec<_> = (self.squares.iter())
            .map(|(&square, &was)| {
                let away = distance(eye, square);
                (away, square, was, step(away, was, self.end))
            })
            .filter(|&(_, _, was, is)| was != is)
            .collect();
        turns.sort_by(|a, b| a.0.total_cmp(&b.0));
        let all = self.eye.is_none();
        if all || turns.len() <= SQUARES_AT_ONCE {
            // Otherwise the rest follows with the next picture.
            self.eye = Some(eye);
        }
        for (_, square, was, is) in turns.into_iter().take(if all { usize::MAX } else { SQUARES_AT_ONCE }) {
            self.squares.insert(square, is);
            let first = Key { east: square.0, north: square.1, kind: Kind::Machine, model: 0 };
            let here = self.batches.range(first..).map(|b| *b.0).take_while(|k| (k.east, k.north) == square);
            // Machines and legs are the same near and far.
            let gone = was.max(is) > 1;
            let here = here.filter(|k| gone || !matches!(k.kind, Kind::Machine | Kind::Leg));
            self.changed.extend(here.map(|k| (k, true)));
        }
    }

    fn is_far(&self, key: &Key) -> bool {
        self.squares.get(&(key.east, key.north)).is_some_and(|&step| step > 0)
    }

    fn join(&mut self, key: Key, part: Part) {
        let square = (key.east, key.north);
        let (eye, end) = (self.eye, self.end);
        // As if it came from farthest away, so that it starts exactly by the borders.
        self.squares.entry(square).or_insert_with(|| eye.map_or(0, |e| step(distance(e, square), 3, end)));
        self.batches.entry(key).or_default().insert(part);
        self.changed.insert(key, true);
    }

    /// The clock that phases, speeds and switching times belong to; the material needs it.
    pub fn clock(&self) -> f32 {
        wrapped(self.now) as f32
    }

    /// The number of a model, or `None` if there is none of this name yet.
    pub fn model(&self, name: &str) -> Option<u32> {
        self.models.iter().position(|m| m.name == name).map(|i| i as u32)
    }

    /// Its openings for belts, or its beginning and its end.
    fn tips(&self, id: u32) -> Vec<Vec3> {
        if let Some(m) = self.machines.get(&id) {
            let ways = self.models.get(m.is.model as usize).map(|m| &m.ways);
            let all =
                ways.into_iter().flat_map(|w| w.into.iter().map(Way::start).chain(w.out.iter().map(|w| w.end().0)));
            return all.map(|at| m.is.at + at.turned(m.is.turn)).collect();
        }
        self.lines.get(&id).map_or(vec![], |l| vec![l.path.start(), l.path.end()])
    }

    /// Everything else that touches this place.
    fn touching(&self, id: u32, at: Vec3) -> Vec<u32> {
        let ([a, b, c], [d, e, f]) =
            (cell(at - Vec3::new(TOUCHES, TOUCHES, TOUCHES)), cell(at + Vec3::new(TOUCHES, TOUCHES, TOUCHES)));
        let cells = (a..=d).flat_map(|x| (b..=e).flat_map(move |y| (c..=f).map(move |z| [x, y, z])));
        let mut found: Vec<u32> =
            cells.flat_map(|c| self.tips.range((mark(c), 0)..=(mark(c), u32::MAX))).map(|t| t.1).collect();
        found.retain(|&o| o != id && self.tips(o).iter().any(|t| (*t - at).length() < TOUCHES));
        found
    }

    /// The batches of the pieces that close a belt at its beginning and its end, 0 and 1, of its corners, which count
    /// from 2, and of the ends of the belt before and behind them, [`BEFORE`] and [`BEHIND`].
    fn closing(&self, id: u32) -> Vec<(Key, Part)> {
        let Some(l) = self.lines.get(&id) else { return vec![] };
        let part = |first: usize| Part { id, first: first as u16, count: 1 };
        let mut out = vec![];
        if let Some([start, end]) = self.ends_of.get(l.model as usize).copied().flatten() {
            let ends = [(start, l.path.start()), (end, l.path.end())].into_iter().enumerate();
            out.extend(ends.map(|(n, (model, at))| (key(Kind::Belt, model, at), part(n))));
            let noses = (0..l.path.points()).flat_map(|i| {
                let [before, behind] = l.path.noses(i);
                [(before, end, BEFORE), (behind, start, BEHIND)].map(|(nose, model, side)| (nose, model, side | i))
            });
            out.extend(noses.filter_map(|(nose, model, n)| Some((key(Kind::Belt, model, nose?.at), part(n)))));
        }
        if let Some(joint) = self.joint_of.get(l.model as usize).copied().flatten() {
            let bends = l.path.bends().map(|(i, at, _)| (key(Kind::Belt, joint, at), part(i + 1)));
            out.extend(bends);
        } else if let Some(models) = self.corners_of.get(l.model as usize).copied().flatten() {
            let corners = l.path.corners();
            out.extend(corners.map(|(i, c)| (key(Kind::Belt, models[usize::from(c.right)], c.at), part(i + 1))));
        }
        out
    }

    /// A pipe. It is empty until [`Self::pipe_state`].
    pub fn build_pipe(&mut self, id: u32, model: u32, points: &[Vec3]) {
        self.build_line(id, model, points, 0.0);
        if self.lines.contains_key(&id) {
            self.pipes.insert(id, 0);
        }
    }

    /// The colour of the liquid in a pipe as 0xrrggbb, 0 for none, and how fast it runs, in metres per second.
    pub fn pipe_state(&mut self, id: u32, colour: u32, speed: f32) {
        let (Some(l), Some(now)) = (self.lines.get_mut(&id), self.pipes.get_mut(&id)) else { return };
        if (*now, l.speed) != (colour, speed) {
            (*now, l.speed) = (colour, speed);
            self.set_rate(id, f64::from(speed / BELT_CYCLE));
        }
    }

    /// How full a tank is, 0 to 1, and the colour of what is in it as 0xrrggbb.
    pub fn tank_level(&mut self, id: u32, full: f32, colour: u32) {
        // Steps that nobody sees would cost a new batch every second.
        let full = (full.clamp(0.0, 1.0) * LEVELS).ceil() / LEVELS;
        let Some(key) = self.machines.get(&id).and_then(|m| self.gauge_of(&m.is)) else { return };
        if self.levels.insert(id, (full, colour)) != Some((full, colour)) {
            self.changed.insert(key, true);
        }
    }

    /// How full a store is, 0 to 1, for a pointer on it. A store doesn't work, so its phase says that.
    pub fn stock(&mut self, id: u32, full: f32) {
        let full = (full.clamp(0.0, 1.0) * LEVELS).round() / LEVELS;
        let Some(m) = self.machines.get_mut(&id) else { return };
        let cycle = Cycle { phase: full, rate: 0.0 };
        if m.cycle != cycle {
            (m.cycle, m.is.speed) = (cycle, 0.0);
            self.data_changed(id, false);
        }
    }

    /// How full something is that turns meanwhile, 0 to 1: a wheel with its force, an engine with its wood.
    pub fn fill(&mut self, id: u32, full: f32) {
        let full = 1 + (full.clamp(0.0, 1.0) * LEVELS).round() as u8;
        let Some(m) = self.machines.get_mut(&id).filter(|m| m.fill != full) else { return };
        m.fill = full;
        self.data_changed(id, false);
    }

    /// What the arm on a machine says, also on one whose model has states of its own.
    pub fn sign(&mut self, id: u32, sign: Sign) {
        let Some(m) = self.machines.get_mut(&id).filter(|m| m.sign != sign as u8) else { return };
        m.sign = sign as u8;
        self.data_changed(id, false);
    }

    /// A door or gate opens or shuts. `at_once`: it stood so before anybody looked.
    pub fn door(&mut self, id: u32, shut: bool, at_once: bool) {
        // Whoever walks through a door that was just placed sees it move, and no longer how it builds itself.
        let moves = !at_once && self.own.get(&id) != Some(&shut.into());
        if let Some(m) = self.machines.get_mut(&id).filter(|_| moves) {
            m.rises = None;
        }
        self.own_state(id, shut.into(), (!at_once).then_some(self.now), 10.0);
    }

    /// Something gets into a state that its model names, such as a bell that rings, so many seconds `ago`, or `None`
    /// for long ago. False when its model doesn't know the word.
    pub fn becomes(&mut self, id: u32, state: &str, ago: Option<f64>) -> bool {
        let Some(m) = self.machines.get(&id) else { return false };
        let states = self.models.get(m.is.model as usize).map_or(&[][..], |m| &m.states);
        let Some(n) = states.iter().position(|s| s == state) else { return false };
        self.own_state(id, n as u8, ago.map(|ago| self.now - ago), FORGET);
        true
    }

    fn own_state(&mut self, id: u32, n: u8, began: Option<f64>, forget: f64) {
        let Some(m) = self.machines.get_mut(&id) else { return };
        if self.own.insert(id, n) == Some(n) {
            return;
        }
        match began.filter(|b| b + forget > self.now) {
            None => m.switched = -1.0,
            Some(began) => {
                (m.switched, m.settles) = (wrapped(began) as f32, began + forget);
                self.settling.insert(id);
            }
        }
        self.data_changed(id, false);
    }

    /// The numbers of a piece of pipe: like a machine that runs, and the colour of the liquid.
    fn liquid(&self, id: u32, l: &Line, far: f32) -> [f32; 4] {
        let phase = (l.cycle.phase - far / BELT_CYCLE).rem_euclid(1.0);
        [phase, l.cycle.rate, 0.0, self.pipes.get(&id).map_or(0.0, |&c| c as f32)]
    }

    fn gauge_of(&self, is: &Machine) -> Option<Key> {
        let (at, _) = self.models.get(is.model as usize)?.gauge?;
        Some(key(Kind::Leg, self.gauge?, is.at + at.turned(is.turn)))
    }

    /// All batches of a belt or shaft without its legs.
    fn laid(&self, id: u32) -> Vec<(Key, Part)> {
        let mut out = self.pieces(id);
        out.extend(self.closing(id));
        out
    }

    /// A belt stops with a round end at a splitter or merger, and goods on it may come from there.
    fn join_junctions(&mut self, id: u32) {
        let Some(l) = self.lines.get(&id).filter(|l| !l.shaft) else { return };
        let (start, end, speed) = (l.path.start(), l.path.end(), l.speed);
        let at = |at: Vec3| self.touching(id, at).into_iter().find(|o| self.junctions.contains(o));
        let (from, to) = (at(start), at(end));
        let crossing = from.filter(|_| !self.lifts.contains_key(&id)).and_then(|junction| {
            let m = self.machines.get(&junction)?;
            let ways = &self.models.get(m.is.model as usize)?.ways;
            let near = |w: &Way| (m.is.at + w.end().0.turned(m.is.turn) - start).length() < TOUCHES;
            let out = ways.out.iter().position(near).filter(|_| !ways.into.is_empty())?;
            Some(Box::new(Crossing { junction, out, from: vec![] }))
        });
        // Its table runs with its belts.
        for j in [from, to].into_iter().flatten() {
            if let Some(m) = self.machines.get_mut(&j) {
                m.is.speed = speed * TURNS as f32 / BELT_CYCLE;
                m.cycle = m.cycle.with_rate(self.now, f64::from(m.is.speed) / TURNS);
            }
            self.data_changed(j, false);
        }
        let before = self.laid(id);
        let Some(l) = self.lines.get_mut(&id) else { return };
        l.crossing = crossing;
        if l.path.stopping([from.is_some(), to.is_some()]) {
            before.into_iter().for_each(|(key, part)| self.leave(key, part));
            self.laid(id).into_iter().for_each(|(key, part)| self.join(key, part));
        }
    }

    /// After something was built, or before it goes: what it touches gets or loses its closing piece.
    fn meet(&mut self, id: u32, comes: bool) {
        let mut beside = vec![];
        for at in self.tips(id) {
            for other in self.touching(id, at) {
                beside.push(other);
                self.changed.extend(self.closing(other).into_iter().map(|(key, _)| (key, true)));
            }
            let tip = (mark(cell(at)), id);
            if comes {
                self.tips.insert(tip);
            } else {
                self.tips.remove(&tip);
            }
        }
        for (key, part) in self.closing(id) {
            if comes {
                self.join(key, part);
            } else {
                self.leave(key, part);
            }
        }
        if self.junctions.contains(&id) {
            beside.into_iter().for_each(|line| self.join_junctions(line));
        } else if comes && !self.junctions.is_empty() {
            self.join_junctions(id);
        }
    }

    /// A splitter or merger. Its table runs as fast as the belts at it.
    pub fn build_junction(&mut self, id: u32, model: u32, at: Vec3, turn: f32) {
        self.remove(id);
        self.junctions.insert(id);
        self.build(id, Machine { model, at, turn, speed: 0.0 }, Cycle::default());
    }

    /// Something that has this number already is replaced.
    pub fn build_machine(&mut self, id: u32, is: Machine) {
        self.remove(id);
        self.build(id, is, Cycle::new(scatter(id), is.speed as f64 / TURNS));
    }

    /// A floor, wall, stair or door: like a machine, but every part of it rests at its beginning.
    /// Of several versions of a model the place decides which one stands there.
    pub fn build_structure(&mut self, id: u32, model: u32, at: Vec3, turn: f32) {
        self.remove(id);
        let versions = self.versions.get(model as usize);
        let model = versions.map_or(model, |v| v[(dice(at, self.origin) % v.len() as u64) as usize]);
        self.build(id, Machine { model, at, turn, speed: 0.0 }, Cycle::default());
    }

    /// Whatever had this number must be gone.
    fn build(&mut self, id: u32, is: Machine, cycle: Cycle) {
        for (key, part) in self.places(id, &is) {
            self.join(key, part);
        }
        for (at, hot) in self.ends(&is) {
            self.openings.entry(metre(at)).or_default().push((id, at, hot));
        }
        self.building += 1;
        let state = State::Running;
        let inside = Inside::default();
        let new = Standing {
            is,
            state,
            sign: 0,
            fill: 0,
            cycle,
            switched: -1.0,
            settles: 0.0,
            rises: None,
            raised: Some(0.0),
            inside,
            seen: 0,
        };
        self.machines.insert(id, new);
        self.meet(id, true);
    }

    /// The ways out of a machine, and how hot goods are there.
    fn ends(&self, is: &Machine) -> Vec<(Vec3, f32)> {
        let ways = self.models.get(is.model as usize).into_iter().flat_map(|m| &m.ways.out);
        ways.map(|w| w.end()).map(|(at, hot)| (is.at + at.turned(is.turn), hot)).collect()
    }

    /// A lift, as a tower with trays. The numbers of its models are looked up by the name of `model`: `lift_2` stands
    /// between `lift_2_foot` and `lift_2_head`, or those of `lift_1`, and has `belt_2` at its foot. Without them it is
    /// laid like a belt.
    pub fn build_lift(&mut self, id: u32, model: u32, points: &[Vec3], speed: f32) {
        self.build_line(id, model, points, speed);
        let name = |n: u32| self.models.get(n as usize).map(|m| m.name.as_str());
        let Some(lift) = name(model).filter(|_| self.lines.contains_key(&id)) else { return };
        let one = |end: &str| {
            let found = self.model(&format!("{lift}{end}")).or_else(|| self.model(&format!("lift_1{end}")))?;
            Some((found, &self.models[found as usize]))
        };
        let belt = self.model(&lift.replacen("lift", "belt", 1)).or_else(|| self.model("belt_1"));
        let (Some(foot), Some(head), Some(belt)) = (one("_foot"), one("_head"), belt) else { return };
        let Some(lift) = Lift::new(points, Parts { tower: model, foot, head, belt }) else { return };
        for (key, part) in self.pieces(id) {
            self.leave(key, part);
        }
        self.lifts.insert(id, lift);
        for (key, part) in self.pieces(id) {
            self.join(key, part);
        }
        if let Some(l) = self.lines.get_mut(&id) {
            l.crossing = None;
        }
    }

    /// A belt or lift, laid from copies of `model`. Without any length nothing is built.
    pub fn build_line(&mut self, id: u32, model: u32, points: &[Vec3], speed: f32) {
        self.remove(id);
        let round = self.corners_of.get(model as usize).is_some_and(Option::is_some);
        let ends = self.ends_of.get(model as usize).is_some_and(Option::is_some);
        let Some(path) = Path::new(points).map(|p| p.rounded(round).nosed(ends)) else { return };
        let new = Line {
            path,
            model,
            speed,
            legs: (0, vec![]),
            cycle: Cycle::default(),
            moving: false,
            shaft: false,
            goods: vec![],
            seen: 0,
            source: Source::default(),
            source_from: u64::MAX,
            crossing: None,
        };
        self.lines.insert(id, new);
        for (key, part) in self.pieces(id) {
            self.join(key, part);
        }
        self.meet(id, true);
    }

    /// The batches of a line without its legs and what closes it.
    fn pieces(&self, id: u32) -> Vec<(Key, Part)> {
        if let Some(lift) = self.lifts.get(&id) {
            return parts(id, lift.copies.iter().map(|c| key(Kind::Belt, c.model, c.at)));
        }
        let Some(l) = self.lines.get(&id) else { return vec![] };
        parts(id, l.path.pieces().map(|p| key(Kind::Belt, l.model, p.at)))
    }

    /// A drive shaft. It stands still until [`Self::shaft_turns`].
    pub fn build_shaft(&mut self, id: u32, model: u32, points: &[Vec3]) {
        self.build_line(id, model, points, 0.0);
        if let Some(l) = self.lines.get_mut(&id) {
            l.shaft = true;
        }
    }

    /// Turns of a shaft per second; less than 0 when its power comes from the end. This also matters far away.
    pub fn shaft_turns(&mut self, id: u32, speed: f32) {
        if let Some(l) = self.lines.get_mut(&id).filter(|l| l.shaft && l.speed != speed) {
            l.speed = speed;
            self.set_rate(id, speed as f64 / TURNS);
        }
    }

    /// All signal ropes that are to be seen, each named by what it leads to and its number there. Only what is not
    /// as at the last call is given again.
    pub fn ropes(&mut self, all: impl IntoIterator<Item = ((u32, u32), Rope)>) {
        let new: BTreeMap<(u32, u32), Rope> = all.into_iter().collect();
        let old = std::mem::replace(&mut self.ropes, new);
        let place = |&(id, n): &(u32, u32), r: &Rope| {
            let middle = r.from + (r.to - r.from) * 0.5;
            (key(Kind::Belt, r.model, middle), Part { id, first: n as u16, count: 1 })
        };
        for (name, rope) in &old {
            if self.ropes.get(name) != Some(rope) {
                let (key, part) = place(name, rope);
                self.leave(key, part);
            }
        }
        let came: Vec<(Key, Part)> = (self.ropes.iter())
            .filter(|(name, rope)| old.get(name) != Some(rope))
            .map(|(name, rope)| place(name, rope))
            .collect();
        came.into_iter().for_each(|(key, part)| self.join(key, part));
    }

    /// One piece of rope. It is thin, so far away it is left out.
    fn rope_row(rope: &Rope, far: bool) -> Option<Row> {
        let way = rope.to - rope.from;
        let length = way.length();
        (!far && length > 0.0).then(|| Row { at: rope.from, facing: Facing::along(way), length, data: [0.0; 4] })
    }

    /// Puts legs under a belt or shaft, again after the ground changed. `ground` gives the height of what
    /// is below a place, or `None` where no leg may stand. The model is made for something `made` metres up.
    pub fn stand_line(&mut self, id: u32, model: u32, made: f32, ground: impl Fn(Vec3) -> Option<f32>) {
        self.take_legs(id);
        let Some(l) = self.lines.get_mut(&id) else { return };
        // A lift stands by itself, and only the belt at its foot needs legs.
        let path = match self.lifts.get(&id) {
            Some(lift) => match &lift.run {
                Some(run) => run,
                None => return,
            },
            None => &l.path,
        };
        let mut far = FIRST_LEG.min(path.length() / 2.0);
        let mut last = f32::MIN;
        while far < path.length() {
            // A corner hangs between the legs of the belts beside it.
            let corner =
                |far: f32| path.corners().map(|(_, c)| c.far + ROUND).find(|p| (far - p).abs() < ROUND + NOSE - 1e-3);
            let round = corner(far);
            let beside = round.map_or(far, |p| {
                let before = p - ROUND - NOSE;
                if before > last + ROUND {
                    before
                } else {
                    (p + ROUND + NOSE).min(path.length())
                }
            });
            far += LEGS;
            if corner(beside).is_some() {
                continue;
            }
            last = beside;
            let (at, way) = path.at(beside);
            let facing = Facing::along(way);
            // What is nearly upright stands by itself.
            if facing.rise.abs() > std::f32::consts::FRAC_PI_4 {
                continue;
            }
            if let Some(height) = ground(at).map(|g| at.y - g).filter(|&h| h > LOW) {
                l.legs.1.push((at - Vec3::up(height), height / made, facing.turn));
            }
        }
        l.legs.0 = model;
        l.legs.1.shrink_to_fit();
        for (key, part) in parts(id, l.legs.1.iter().map(|leg| key(Kind::Leg, model, leg.0))) {
            self.join(key, part);
        }
    }

    fn take_legs(&mut self, id: u32) {
        let Some(l) = self.lines.get_mut(&id) else { return };
        let (model, legs) = std::mem::take(&mut l.legs);
        for (key, part) in parts(id, legs.iter().map(|leg| key(Kind::Leg, model, leg.0))) {
            self.leave(key, part);
        }
    }

    /// Puts feet under something: where each stands, and how high it is. They are things of their own, so `id` is that
    /// of nothing else. The model is made `made` metres high.
    pub fn feet(&mut self, id: u32, model: u32, made: f32, at: impl IntoIterator<Item = (Vec3, f32)>) {
        self.remove(id);
        // No two in a row are turned alike.
        let quarter = |n: usize| (n % 4) as f32 * std::f32::consts::FRAC_PI_2;
        let feet: Vec<_> = at.into_iter().enumerate().map(|(n, (at, high))| (at, high / made, quarter(n))).collect();
        for (key, part) in parts(id, feet.iter().map(|foot| key(Kind::Leg, model, foot.0))) {
            self.join(key, part);
        }
        if !feet.is_empty() {
            self.feet.insert(id, (model, feet));
        }
    }

    pub fn remove(&mut self, id: u32) {
        self.take_legs(id);
        if let Some((model, feet)) = self.feet.remove(&id) {
            for (key, part) in parts(id, feet.iter().map(|foot| key(Kind::Leg, model, foot.0))) {
                self.leave(key, part);
            }
        }
        self.meet(id, false);
        self.junctions.remove(&id);
        self.pipes.remove(&id);
        self.levels.remove(&id);
        self.own.remove(&id);
        if let Some(m) = self.machines.remove(&id) {
            for (key, part) in self.places(id, &m.is) {
                self.leave(key, part);
            }
            for (at, _) in self.ends(&m.is) {
                let at = metre(at);
                if let Some(here) = self.openings.get_mut(&at) {
                    here.retain(|o| o.0 != id);
                    if here.is_empty() {
                        self.openings.remove(&at);
                    }
                }
            }
            self.settling.remove(&id);
            self.building += 1;
        }
        for (key, part) in self.pieces(id) {
            self.leave(key, part);
        }
        self.lines.remove(&id);
        self.lifts.remove(&id);
    }

    fn leave(&mut self, key: Key, part: Part) {
        if let Some(b) = self.batches.get_mut(&key) {
            b.remove(&part);
            if b.is_empty() {
                self.batches.remove(&key);
            }
        }
        self.changed.insert(key, true);
    }

    /// The batches a machine is in: itself, then its fires, smoke and lights by their number.
    fn places(&self, id: u32, is: &Machine) -> Vec<(Key, Part)> {
        let part = |first| Part { id, first, count: 1 };
        let mut out = vec![(key(Kind::Machine, is.model, is.at), part(0))];
        for (n, e) in self.models.get(is.model as usize).iter().flat_map(|m| m.effects.iter().enumerate()) {
            let kind = match e.kind {
                EffectKind::Fire => Kind::Fire,
                EffectKind::Smoke => Kind::Smoke,
                EffectKind::Light => Kind::Light,
                EffectKind::Steam => Kind::Steam,
                EffectKind::Sparks => Kind::Sparks,
                EffectKind::Dust => Kind::Dust,
            };
            out.push((key(kind, 0, is.at + e.at.turned(is.turn)), part(n as u16)));
        }
        out.extend(self.gauge_of(is).map(|key| (key, part(0))));
        out
    }

    fn data_changed(&mut self, id: u32, elsewhere: bool) {
        let Some(m) = self.machines.get(&id) else { return };
        for (key, _) in self.places(id, &m.is) {
            *self.changed.entry(key).or_default() |= elsewhere;
        }
    }

    /// Holds a machine this many metres above its place while it is put down or taken away. `None`
    /// hides it.
    pub fn raise(&mut self, id: u32, by: Option<f32>) {
        if let Some(m) = self.machines.get_mut(&id).filter(|m| m.raised != by) {
            m.raised = by;
            self.data_changed(id, true);
        }
    }

    /// Ends the last tick. After this comes one call for everything near the player, then [`Self::frame`].
    pub fn tick(&mut self, now: f64) {
        (self.now, self.ticked) = (now, now);
        self.ticks += 1;
        self.sliding.clear();
        self.left.clear();
        self.crossings.clear();
        let settled: Vec<u32> =
            self.settling.iter().copied().filter(|id| self.machines.get(id).is_none_or(|m| m.over(now))).collect();
        for id in settled {
            if let Some(m) = self.machines.get_mut(&id) {
                // Its effects come out of hiding: that is their size, not only their numbers.
                let stands = m.rises.is_some_and(|(_, until)| until <= now);
                if stands {
                    m.rises = None;
                }
                if m.settles <= now {
                    m.switched = -1.0;
                }
                if m.rises.is_some() || m.settles > now {
                    self.data_changed(id, stands);
                    continue;
                }
                self.data_changed(id, stands);
            }
            self.settling.remove(&id);
        }
    }

    /// It was just built: its pieces come flying and it builds itself. Only the shader moves them, see `rises` in
    /// unreal/Make/factory_parts/bake.py.
    pub fn stands_up(&mut self, id: u32) {
        let now = self.now;
        let Some(m) = self.machines.get_mut(&id) else { return };
        m.rises = Some((wrapped(now) as f32, now + RISES));
        self.settling.insert(id);
        self.data_changed(id, true);
    }

    pub fn machine_state(&mut self, id: u32, state: State) {
        let now = self.now;
        let Some(m) = self.machines.get_mut(&id).filter(|m| m.state != state) else { return };
        if (m.state == State::Running) != (state == State::Running) {
            let speed = if state == State::Running { m.is.speed as f64 / TURNS } else { 0.0 };
            m.cycle = m.cycle.with_rate(now, speed);
            m.switched = wrapped(now) as f32;
            // By then every movement that starts with a switch is over.
            m.settles = now + 10.0;
            self.settling.insert(id);
        }
        m.state = state;
        self.data_changed(id, false);
    }

    /// How fast the wheels of a machine turn while it runs, in turns of the drive shaft per second. A player sets it
    /// slower or faster.
    pub fn machine_speed(&mut self, id: u32, speed: f32) {
        let now = self.now;
        let Some(m) = self.machines.get_mut(&id).filter(|m| m.is.speed != speed) else { return };
        m.is.speed = speed;
        if m.state == State::Running {
            m.cycle = m.cycle.with_rate(now, f64::from(speed) / TURNS);
            self.data_changed(id, false);
        }
    }

    /// How a machine moves right now, so that its sound can keep step with it.
    pub fn machine_cycle(&self, id: u32) -> Option<Cycle> {
        self.machines.get(&id).map(|m| m.cycle)
    }

    /// The work in a machine near the player, once per tick.
    pub fn machine_work(&mut self, id: u32, work: &Work) {
        let Some(m) = self.machines.get_mut(&id) else { return };
        let Some(model) = self.models.get(m.is.model as usize) else { return };
        if m.seen + 1 != self.ticks {
            m.inside = Inside::default();
        }
        m.seen = self.ticks;
        m.inside.tick(&model.ways, work, INSIDE_SPEED * TICK as f32);
        for c in &m.inside.carried {
            self.sliding.push(Sliding {
                good: c.good as u32,
                at: m.is.at + c.at.turned(m.is.turn),
                moved: c.moved.turned(m.is.turn),
                facing: Facing::carried(c.forward.turned(m.is.turn)),
                hot: c.hot,
            });
        }
    }

    /// Whether a belt runs. This also matters for belts far away.
    pub fn line_state(&mut self, id: u32, moving: bool) {
        let Some(l) = self.lines.get_mut(&id).filter(|l| l.moving != moving && !l.shaft) else { return };
        l.moving = moving;
        let pace = self.lifts.get(&id).map_or(1.0, |lift| lift.pace);
        let rate = if moving { f64::from(l.speed * pace / BELT_CYCLE) } else { 0.0 };
        self.set_rate(id, rate);
    }

    fn set_rate(&mut self, id: u32, rate: f64) {
        let now = self.now;
        let Some(l) = self.lines.get_mut(&id) else { return };
        l.cycle = l.cycle.with_rate(now, rate);
        for (key, _) in self.pieces(id) {
            // Nobody sees it move there; it is told when the square comes near.
            if !self.is_far(&key) {
                self.changed.entry(key).or_default();
            }
        }
        for (key, _) in self.closing(id) {
            if !self.is_far(&key) {
                self.changed.entry(key).or_default();
            }
        }
    }

    /// The goods on a belt near the player, from its end to its start, once per tick.
    pub fn line_goods(&mut self, id: u32, goods: &[OnBelt]) {
        let Some(l) = self.lines.get_mut(&id) else { return };
        if l.source_from != self.building {
            l.source_from = self.building;
            l.source = source(&self.openings, l.path.start());
        }
        if l.seen + 1 != self.ticks {
            l.goods.clear();
        }
        l.seen = self.ticks;
        let (left, moved) = moved(&l.goods, goods, l.speed * TICK as f32);
        if left > 0 && !self.junctions.is_empty() {
            self.left.insert(id, l.goods[..left].iter().map(|g| g.good).collect());
        }
        let known = l.goods.len();
        l.goods.clear();
        l.goods.extend_from_slice(goods);
        if let Some(lift) = self.lifts.get_mut(&id) {
            let chain = l.cycle.at(self.now) as f32 * BELT_CYCLE;
            let ran = l.cycle.rate * BELT_CYCLE * TICK as f32;
            if known == 0 {
                lift.forget();
            }
            for (g, one) in goods.iter().zip(lift.tick(goods, &moved, left, chain, ran)) {
                let hot = l.source.heat(g.at);
                self.sliding.push(Sliding { good: g.good, at: one.at, moved: one.moved, facing: one.facing, hot });
            }
            return;
        }
        if let Some(c) = &mut l.crossing {
            c.from.truncate(known);
            c.from = (left..left + goods.len()).map(|n| c.from.get(n).copied().unwrap_or(NEW)).collect();
            // They may come from a belt that is told after this one.
            self.crossings.push((id, moved));
            return;
        }
        for (g, moved) in goods.iter().zip(moved) {
            let ((at, way), (was, _)) = (l.path.at(g.at), l.path.at(g.at - moved));
            // Nothing may hang in the air on a stopped belt.
            let falls = moved > 0.0 || g.at <= 0.0;
            let above = |far| Vec3::up(if falls { l.source.above(far) } else { 0.0 });
            let at = at + above(g.at);
            let moved = at - (was + above(g.at - moved));
            let hot = l.source.heat(g.at);
            self.sliding.push(Sliding { good: g.good, at, moved, facing: Facing::carried(way), hot });
        }
    }

    /// The goods on belts behind splitters and mergers, once all belts of this tick are told.
    fn cross(&mut self) {
        for (id, moved) in std::mem::take(&mut self.crossings) {
            let Some(c) = self.lines.get_mut(&id).and_then(|l| l.crossing.as_mut()) else { continue };
            let (junction, out, mut from) = (c.junction, c.out, std::mem::take(&mut c.from));
            let Some((is, l)) = self.machines.get(&junction).map(|m| m.is).zip(self.lines.get(&id)) else { continue };
            let Some(ways) = self.models.get(is.model as usize).map(|m| &m.ways) else { continue };
            // The belts at the openings into it.
            let before: Vec<Vec<u32>> =
                ways.into.iter().map(|w| self.touching(junction, is.at + w.start().turned(is.turn))).collect();
            let mut hot = 0.0f32;
            for line in before.iter().flatten().filter_map(|b| self.lines.get(b)) {
                hot = hot.max(line.source.heat(line.path.length()));
            }
            for (n, from) in from.iter_mut().enumerate().filter(|(_, f)| **f == NEW) {
                let came = before.iter().position(|lines| {
                    lines.iter().any(|b| {
                        let left = self.left.get_mut(b);
                        left.is_some_and(|l2| {
                            let at = l2.iter().position(|&g| g == l.goods[n].good);
                            at.map(|at| l2.swap_remove(at)).is_some()
                        })
                    })
                });
                *from = came.unwrap_or(0) as u8;
            }
            let source = Source { drop: 0.0, hot };
            for ((g, moved), &from) in l.goods.iter().zip(moved).zip(&from) {
                let (into, out) = (&ways.into[usize::from(from)], &ways.out[out]);
                let (a, b) = (into.end().0, out.start());
                let joint = (b - a).length();
                let through = into.length() + joint + out.length();
                let makes_up = l.path.length().min(MAKES_UP * through);
                // Place and way when the simulation has it so far on the belt.
                let shown = |far: f32| {
                    let on = if far < makes_up { far * (1.0 + through / makes_up) - through } else { far };
                    if on >= 0.0 {
                        return l.path.at(on);
                    }
                    let inside = on + through;
                    let (at, way) = if inside < into.length() {
                        let (at, way, _) = into.at(inside);
                        (at, way)
                    } else if inside < into.length() + joint {
                        (a.lerp(b, (inside - into.length()) / joint), b - a)
                    } else {
                        let (at, way, _) = out.at(inside - into.length() - joint);
                        (at, way)
                    };
                    (is.at + at.turned(is.turn), way.turned(is.turn))
                };
                let ((at, way), (was, _)) = (shown(g.at), shown(g.at - moved));
                let (facing, hot) = (Facing::carried(way), source.heat(g.at));
                self.sliding.push(Sliding { good: g.good, at, moved: at - was, facing, hot });
            }
            if let Some(l) = self.lines.get_mut(&id) {
                l.source = source;
                if let Some(c) = &mut l.crossing {
                    c.from = from;
                }
            }
        }
    }

    /// All goods for a picture at `now`. They are shown one tick late, so their way is known.
    pub fn frame(&mut self, now: f64) -> &BTreeMap<u32, Vec<Good>> {
        self.cross();
        let since = (now - self.now).clamp(0.0, TICK);
        self.now = now;
        let left = (1.0 - (now - self.ticked) / TICK).clamp(0.0, 1.0) as f32;
        self.goods.values_mut().for_each(Vec::clear);
        for s in &self.sliding {
            let at = s.at - s.moved * left;
            let before = at - s.moved * (since / TICK) as f32;
            self.goods.entry(s.good).or_default().push(Good { at, before, facing: s.facing, hot: s.hot });
        }
        for &(good, lies) in self.moving.goods.iter().chain(&self.loose) {
            self.goods.entry(good).or_default().push(lies);
        }
        &self.goods
    }

    /// Goods on the ground, for every picture, before [`Self::frame`]: each heap has its place and what
    /// lies there as (good, amount). A heap shows a few pieces, at least one of each good.
    pub fn loose(&mut self, heaps: impl IntoIterator<Item = (Vec3, Vec<(u32, u32)>)>) {
        self.loose.clear();
        for (place, holds) in heaps {
            let each = (HEAP / holds.len().max(1)).max(1);
            let pieces = holds.iter().flat_map(|&(good, n)| std::iter::repeat_n(good, (n as usize).min(each)));
            for (n, good) in pieces.take(HEAP).enumerate() {
                // Three by three, then a second layer.
                let (row, column, layer) = (n / 3 % 3, n % 3, n / 9);
                let off = |i: usize| (i as f32 - 1.0) * HEAP_APART;
                let at = place + Vec3::new(off(column), layer as f32 * HEAP_APART * 0.6, off(row));
                let facing = Facing { turn: n as f32 * 2.4, rise: 0.0 };
                self.loose.push((good, Good { at, before: at, facing, hot: 0.0 }));
            }
        }
    }

    /// All horses and carts, for every picture, before [`Self::frame`]. `ground` is the height at a place.
    pub fn moving(&mut self, now: f64, eye: Vec3, movers: &[Mover], ground: impl Fn(Vec3) -> f32) {
        self.moving.show(now, eye, movers, ground);
    }

    /// The copies of horses and carts for this picture, the nearest first.
    pub fn moved(&self) -> &[Moved] {
        &self.moving.copies
    }

    /// Every batch that is not the same as at the last call. After much changed far away, the rest of it
    /// comes with the next calls, whole squares at a time.
    pub fn changes(&mut self) -> Vec<Batch> {
        let (mut far, near): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.changed).into_iter().partition(|(key, _)| self.is_far(key));
        let mut out = vec![];
        for (key, moved) in near {
            self.give(key, moved, &mut out);
        }
        let eye = self.eye.unwrap_or(Vec3::ZERO);
        // Equal distances keep their order, so a square stays together.
        far.sort_by_cached_key(|(k, _)| (distance(eye, (k.east, k.north)) as u32, k.east, k.north));
        let (mut rows, mut square) = (0, None);
        for (key, moved) in far {
            if square != Some((key.east, key.north)) && rows >= FAR_ROWS_AT_ONCE {
                self.changed.insert(key, moved);
                continue;
            }
            square = Some((key.east, key.north));
            let first = out.len();
            self.give(key, moved, &mut out);
            rows += out[first..].iter().map(|b| b.rows.len()).sum::<usize>();
        }
        out
    }

    /// Adds a batch, and for a belt the one with its longer pieces.
    fn give(&mut self, key: Key, moved: bool, out: &mut Vec<Batch>) {
        let far = self.is_far(&key);
        let long = if key.kind == Kind::Belt { self.long.get(key.model as usize).copied().flatten() } else { None };
        let (mut rows, mut longer) = (vec![], vec![]);
        let step = self.squares.get(&(key.east, key.north)).copied().unwrap_or(0);
        let gone = step > 2 || (step > 1 && key.kind != Kind::Machine);
        for part in self.batches.get(&key).filter(|_| !gone).into_iter().flatten() {
            let name = (part.id, u32::from(part.first));
            match key.kind {
                Kind::Belt if self.ropes.get(&name).is_some_and(|r| r.model == key.model) => {
                    rows.extend(Self::rope_row(&self.ropes[&name], far));
                }
                Kind::Belt if self.closes(key.model) => rows.extend(self.closing_row(part, far)),
                Kind::Belt => self.belt_rows(part, far && long.is_some(), &mut rows, &mut longer),
                Kind::Fire | Kind::Smoke | Kind::Light | Kind::Steam | Kind::Sparks | Kind::Dust if far => {}
                Kind::Leg if far && self.gauge == Some(key.model) => {}
                _ => rows.extend(self.row(key.kind, part)),
            }
        }
        let long = long.map(|model| (Key { model, ..key }, longer));
        for (key, rows) in [(key, rows)].into_iter().chain(long) {
            // The engine hears of an empty batch only if it had one.
            let had = if rows.is_empty() { self.given.remove(&key) } else { !self.given.insert(key) };
            if had || !rows.is_empty() {
                out.push(Batch { key, moved, rows });
            }
        }
    }

    fn closes(&self, model: u32) -> bool {
        self.ends_of.iter().flatten().any(|e| e.contains(&model))
            || self.corners_of.iter().flatten().any(|c| c.contains(&model))
            || self.joint_of.contains(&Some(model))
    }

    /// A corner, a round end of the belt beside it, or one that closes a belt where nothing else is. Far away nobody
    /// sees that a belt isn't closed.
    fn closing_row(&self, part: &Part, far: bool) -> Option<Row> {
        let l = self.lines.get(&part.id)?;
        let first = usize::from(part.first);
        // A round end belongs behind the belt. Before it, it is turned round, and if there is no other for the
        // beginning it runs backwards, which leaves a small gap between two slats.
        let same = self.ends_of.get(l.model as usize).copied().flatten().is_some_and(|[start, end]| start == end);
        let round = |at: Vec3, way: Vec3, along: f32, length: f32, before: bool| {
            let Facing { turn, rise } = Facing::along(way);
            let phase = l.cycle.phase - along / BELT_CYCLE;
            let (facing, phase, rate) = if before {
                let back = if same { -1.0 } else { 1.0 };
                (Facing { turn: turn + std::f32::consts::PI, rise: -rise }, back * phase, back * l.cycle.rate)
            } else {
                (Facing { turn, rise }, phase, l.cycle.rate)
            };
            Row { at, facing, length, data: [phase.rem_euclid(1.0), rate, 0.0, 0.0] }
        };
        if first >= BEFORE {
            let behind = first >= BEHIND;
            let n = l.path.noses(first & (BEFORE - 1))[usize::from(behind)]?;
            return Some(round(n.at, n.way, n.far, n.long, behind));
        }
        if first > 1 && self.pipes.contains_key(&part.id) {
            let (_, at, way) = l.path.bends().find(|b| b.0 + 1 == first).filter(|_| !far)?;
            return Some(Row { at, facing: Facing::along(way), length: 1.0, data: self.liquid(part.id, l, 0.0) });
        }
        if first > 1 {
            let c = l.path.corner(first - 1)?;
            let phase = (l.cycle.phase - c.far / BELT_CYCLE).rem_euclid(1.0);
            return Some(Row { at: c.at, facing: c.facing, length: 1.0, data: [phase, l.cycle.rate, 0.0, 0.0] });
        }
        if far {
            return None;
        }
        let along = if first == 0 { 0.0 } else { l.path.length() };
        let (at, way) = l.path.at(along);
        self.touching(part.id, at).is_empty().then(|| round(at, way, along, 1.0, first == 0))
    }

    /// Straight pieces of one length become longer ones where they can.
    fn belt_rows(&self, part: &Part, far: bool, rows: &mut Vec<Row>, longer: &mut Vec<Row>) {
        let Some(l) = self.lines.get(&part.id) else { return };
        if let Some(lift) = self.lifts.get(&part.id) {
            let copies = lift.copies.iter().skip(part.first as usize).take(part.count as usize);
            rows.extend(copies.map(|c| {
                let data = lift.data(c, l.cycle.phase, l.cycle.rate);
                Row { at: c.at, facing: c.facing, length: c.length, data }
            }));
            return;
        }
        let row = |p: &Piece| {
            let data = if self.pipes.contains_key(&part.id) { self.liquid(part.id, l, p.far) } else { l.data(p) };
            Row { at: p.at, facing: p.facing, length: p.length, data }
        };
        let pieces = l.path.pieces().skip(part.first as usize).take(part.count as usize);
        if !far {
            rows.extend(pieces.map(|p| row(&p)));
            return;
        }
        let pieces: Vec<Piece> = pieces.collect();
        let mut left = &pieces[..];
        while let Some(first) = left.first() {
            let on = |p: &&Piece| p.facing == first.facing && p.length == first.length && p.slant == [0.0; 2];
            let run = left.iter().take(LONG as usize).take_while(on).count();
            if run == LONG as usize {
                longer.push(row(first));
                left = &left[run..];
            } else {
                rows.push(row(first));
                left = &left[1..];
            }
        }
    }

    fn row(&self, kind: Kind, part: &Part) -> Vec<Row> {
        if kind == Kind::Leg && self.machines.contains_key(&part.id) {
            return self.glass(part.id).into_iter().collect();
        }
        if kind == Kind::Leg {
            let feet = || self.feet.get(&part.id).map_or(&[][..], |f| &f.1);
            let legs = self.lines.get(&part.id).map_or_else(feet, |l| &l.legs.1);
            let legs = legs.iter().skip(part.first as usize).take(part.count as usize);
            let still = [0.0, 0.0, 0.0, -1.0];
            return legs
                .map(|&(at, length, turn)| Row { at, facing: Facing { turn, rise: 0.0 }, length, data: still })
                .collect();
        }
        self.standing(kind, part).into_iter().collect()
    }

    /// The liquid in the glass of a tank.
    fn glass(&self, id: u32) -> Option<Row> {
        let m = self.machines.get(&id)?;
        let (foot, high) = self.models.get(m.is.model as usize)?.gauge?;
        let &(full, colour) = self.levels.get(&id)?;
        let at = m.is.at + foot.turned(m.is.turn) + Vec3::up(m.raised?);
        let facing = Facing { turn: m.is.turn, rise: 0.0 };
        (full > 0.0).then_some(Row { at, facing, length: full * high, data: [0.0, 0.0, 0.0, colour as f32] })
    }

    fn standing(&self, kind: Kind, part: &Part) -> Option<Row> {
        let m = self.machines.get(&part.id)?;
        let effect = match kind {
            Kind::Machine => None,
            _ => Some(self.models.get(m.is.model as usize)?.effects.get(part.first as usize)?),
        };
        let mut cycle = m.cycle;
        if let Some(e) = effect.filter(|e| e.kind == EffectKind::Sparks) {
            // Its phase counts strokes, and is 0 when one lands. What was a whole cycle stays one.
            let (per, lands) = (f64::from(e.strokes.0), f64::from(e.strokes.1));
            cycle = Cycle {
                phase: (f64::from(cycle.phase) * per - lands).rem_euclid(1.0) as f32,
                rate: cycle.rate * e.strokes.0,
            };
        }
        let (from, size) = effect.map_or((Vec3::ZERO, 1.0), |e| (e.at, e.size));
        let plain = m.state as u32 as f32;
        let state = self.own.get(&part.id).map_or(plain, |&n| OWN + f32::from(n));
        // What works smokes while it works, whatever its model calls that.
        let state = if effect.is_some() && m.sign > 0 { plain } else { state };
        let more = m.fill.checked_sub(1).map_or(0.0, |f| FILLED[0] + FILLED[1] * f32::from(f) / LEVELS)
            + SIGNS * f32::from(m.sign);
        let state = if effect.is_none() { state + more } else { state };
        Some(Row {
            at: m.is.at + from.turned(m.is.turn) + Vec3::up(m.raised.unwrap_or(0.0)),
            facing: Facing { turn: m.is.turn, rise: 0.0 },
            // Nothing smokes before it stands.
            length: if m.raised.is_some() && (m.rises.is_none() || effect.is_none()) { size } else { 0.0 },
            // Below -1 it says when it began to build itself.
            data: [cycle.phase, cycle.rate, state, m.rises.map_or(m.switched, |(began, _)| -2.0 - began)],
        })
    }
}

impl Standing {
    /// Whether something that it is told for a while is over.
    fn over(&self, now: f64) -> bool {
        self.rises.map_or(self.settles <= now, |(_, until)| until <= now || self.switched >= 0.0 && self.settles <= now)
    }
}

fn source(openings: &BTreeMap<[i32; 3], Vec<(u32, Vec3, f32)>>, start: Vec3) -> Source {
    let [x, y, z] = metre(start);
    let around = (-1..=1).flat_map(|i| (-1..=1).flat_map(move |j| (-1..=1).map(move |k| [x + i, y + j, z + k])));
    let near = around.filter_map(|m| openings.get(&m)).flatten().filter(|o| (o.1 - start).length() < JOINED);
    let nearest = near.min_by(|a, b| (a.1 - start).length().total_cmp(&(b.1 - start).length()));
    nearest.map_or(Source::default(), |o| Source { drop: (o.1.y - start.y).max(0.0), hot: o.2 })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inside::Store;

    const HEARTH: &str = "model hearth
port_belt_in_1 0 1 -2.5
way_in_1_1 0 1 -1 wait
way_in_1_2 0 1.1 0 at 0.4 hot 1
port_belt_out_1 0 1 2.5
way_out_1_1 0 1.1 0 hot 1
way_out_1_2 0 1.1 2 hot 0.9
fire_1 0 1.1 0
model belt
";

    fn scene() -> Scene {
        let mut s = Scene::new(crate::marks::read(HEARTH).expect("readable"));
        s.build_machine(1, Machine { model: 0, at: Vec3::new(10.0, 0.0, 10.0), turn: 0.0, speed: 0.5 });
        s.build_line(2, 1, &[Vec3::new(10.0, 1.0, 12.5), Vec3::new(10.0, 1.0, 22.5)], 1.2);
        s
    }

    #[test]
    fn belts_go_first_then_machines_and_both_come_back() {
        let mut s = scene();
        s.look(Vec3::ZERO);
        let mut engine = BTreeMap::new();
        copy(&mut engine, &mut s);
        let kinds = |engine: &BTreeMap<Key, Vec<Row>>| {
            (engine.keys().any(|k| k.kind == Kind::Machine), engine.keys().any(|k| k.kind == Kind::Belt))
        };
        for (away, seen) in
            [(SMALL_GONE + 100.0, (true, false)), (ALL_GONE + 100.0, (false, false)), (0.0, (true, true))]
        {
            s.look(Vec3::new(10.0, 0.0, -away));
            copy(&mut engine, &mut s);
            assert_eq!(kinds(&engine), seen, "from {away} m");
        }
    }

    #[test]
    fn one_number_tells_state_fill_and_sign() {
        let mut s = scene();
        s.changes();
        let of = |s: &mut Scene| s.changes().iter().map(|b| b.rows[0].data).collect::<Vec<_>>();
        s.machine_state(1, State::Waiting);
        s.sign(1, Sign::Hungry);
        s.fill(1, 1.0);
        let told = of(&mut s);
        // The machine has it all, what it gives off only whether it works.
        assert!((told[0][2] - (1.0 + 3.0 * 16.0 + 0.48)).abs() < 1e-4, "{told:?}");
        assert!(told.len() == 2 && told[1][2] == 1.0, "{told:?}");
        assert_eq!((told[0][2] % SIGNS).round(), 1.0);
        s.sign(1, Sign::Hungry);
        s.fill(1, 0.999);
        assert!(s.changes().is_empty(), "nothing new");
    }

    #[test]
    fn a_batch_comes_once_and_again_when_it_changes() {
        let mut s = scene();
        let all = s.changes();
        assert_eq!(all.iter().map(|b| b.rows.len()).collect::<Vec<_>>(), [1, 10, 1]);
        assert!(s.changes().is_empty());

        s.tick(0.05);
        s.machine_state(1, State::Blocked);
        s.machine_state(1, State::Blocked);
        let some = s.changes();
        assert_eq!(some.len(), 2);
        assert!(some.iter().all(|b| !b.moved && b.rows[0].data[2] == 2.0 && b.rows[0].data[3] >= 0.0));
        s.tick(11.0);
        assert!(s.changes().iter().all(|b| b.rows[0].data[3] == -1.0));
        // Just built, it says since when, and for the shader nothing else in between.
        s.stands_up(1);
        s.machine_state(1, State::Running);
        assert!(s.changes().iter().any(|b| b.rows[0].data[3] == -13.0));
        s.tick(18.5);
        assert!(s.changes().iter().any(|b| b.rows[0].data[3] == 11.0));
        s.tick(22.0);
        assert!(s.changes().iter().any(|b| b.rows[0].data[3] == -1.0) && s.settling.is_empty());

        s.remove(1);
        s.remove(2);
        let gone = s.changes();
        assert!(gone.len() == 3 && gone.iter().all(|b| b.moved && b.rows.is_empty()));
        assert!(s.batches.is_empty() && s.openings.is_empty());
    }

    #[test]
    fn a_door_moves_once_and_then_rests() {
        let mut s = scene();
        s.build_structure(5, 0, Vec3::ZERO, 0.0);
        s.door(5, true, true);
        s.changes();
        let data = |s: &mut Scene| -> Vec<[f32; 4]> {
            let machines = |b: &Batch| b.key.kind == Kind::Machine;
            s.changes().iter().filter(|b| machines(b)).flat_map(|b| b.rows.iter().map(|r| r.data)).collect()
        };
        s.tick(3.0);
        s.door(5, true, false);
        assert!(data(&mut s).is_empty(), "nothing new");
        s.door(5, false, false);
        assert!(data(&mut s).contains(&[0.0, 0.0, OWN, 3.0]));
        s.tick(14.0);
        assert!(data(&mut s).contains(&[0.0, 0.0, OWN, -1.0]));
        s.stock(1, 0.5);
        assert!(data(&mut s).iter().any(|d| d[..2] == [0.5, 0.0]));
        s.stock(1, 0.501);
        assert!(data(&mut s).is_empty(), "too little to see");
    }

    #[test]
    fn a_faster_machine_turns_faster() {
        let mut s = scene();
        s.build_machine(5, Machine { model: 0, at: Vec3::ZERO, turn: 0.0, speed: 0.5 });
        s.machine_state(5, State::Running);
        let rate = |s: &Scene| s.machine_cycle(5).expect("it is there").rate;
        let normal = rate(&s);
        s.machine_speed(5, 1.0);
        assert!((rate(&s) - 2.0 * normal).abs() < 1e-3);
        s.machine_state(5, State::Waiting);
        s.machine_speed(5, 0.25);
        assert_eq!(rate(&s), 0.0);
        s.machine_state(5, State::Running);
        assert!((rate(&s) - 0.5 * normal).abs() < 1e-3);
    }

    #[test]
    fn a_bell_rings_until_it_hangs_still() {
        let mut s = Scene::new(crate::marks::read("model alarm_bell\nstates ready ringing cut\n").expect("readable"));
        s.build_structure(5, 0, Vec3::ZERO, 0.0);
        let bell = |s: &mut Scene| s.changes().iter().flat_map(|b| b.rows.iter().map(|r| r.data)).next();
        assert_eq!(bell(&mut s), Some([0.0, 0.0, 0.0, -1.0]));
        s.tick(5.0);
        assert!(s.becomes(5, "ringing", Some(2.0)) && !s.becomes(5, "flying", None) && !s.becomes(6, "ready", None));
        assert_eq!(bell(&mut s), Some([0.0, 0.0, OWN + 1.0, 3.0]));
        s.tick(600.0);
        assert_eq!(bell(&mut s), None, "it rings on without news");
        assert!(s.becomes(5, "cut", None));
        assert_eq!(bell(&mut s), Some([0.0, 0.0, OWN + 2.0, -1.0]));
    }

    #[test]
    fn a_belt_stands_on_the_ground_until_it_is_removed() {
        let mut s = scene();
        s.changes();
        // The ground falls away, and something is in the way from 18 to 20 m.
        s.stand_line(2, 4, 1.0, |p| (!(18.0..20.0).contains(&p.z)).then_some((13.0 - p.z) * 0.1));
        let legs = s.changes();
        assert_eq!(legs.len(), 1);
        assert_eq!((legs[0].key.kind, legs[0].key.model), (Kind::Leg, 4));
        let found: Vec<_> = legs[0].rows.iter().map(|r| (r.at.z, r.length)).collect();
        assert_eq!(found.iter().map(|f| f.0).collect::<Vec<_>>(), [13.5, 16.5]);
        for r in &legs[0].rows {
            assert!((r.at.y + r.length - 1.0).abs() < 1e-5, "{r:?}");
        }
        s.stand_line(2, 4, 1.0, |_| Some(0.7));
        assert!(s.changes().iter().all(|b| b.rows.is_empty()), "too low for legs");
        s.stand_line(2, 4, 1.0, |_| Some(0.0));
        assert_eq!(s.changes()[0].rows.len(), 3);
        s.remove(2);
        assert!(s.changes().iter().all(|b| b.rows.is_empty()));
    }

    #[test]
    fn a_belt_is_closed_where_it_ends_free() {
        let models = "model hearth\nport_belt_in_1 0 1 -2.5\nport_belt_out_1 0 1 2.5\nmodel belt_1\nmodel belt_end\nmodel lift_1\n";
        let mut s = Scene::new(crate::marks::read(models).unwrap());
        let mut engine = BTreeMap::new();
        let mut closed = |s: &mut Scene| {
            for b in s.changes() {
                engine.insert(b.key, b.rows);
            }
            let ends = engine.iter().filter(|(k, _)| k.model == 2).flat_map(|(_, rows)| rows.clone());
            let mut at: Vec<_> = ends.map(|r| (r.at.z, (r.facing.turn.cos() * 10.0).round())).collect();
            at.sort_by(|a, b| a.0.total_cmp(&b.0));
            at
        };
        let at = |z| Vec3::new(10.0, 1.0, z);
        // To the north, so the piece at its beginning looks south.
        s.build_line(2, 1, &[at(12.5), at(22.0)], 1.2);
        assert_eq!(closed(&mut s), [(12.5, -10.0), (22.0, 10.0)]);
        // The hearth comes, another belt goes on from the end, a third one only passes near.
        s.build_machine(1, Machine { model: 0, at: Vec3::new(10.0, 0.0, 10.0), turn: 0.0, speed: 0.5 });
        assert_eq!(closed(&mut s), [(22.0, 10.0)]);
        s.build_line(3, 1, &[at(22.0), at(30.0)], 1.2);
        s.build_line(4, 1, &[at(30.5), at(40.0)], 1.2);
        assert_eq!(closed(&mut s), [(30.0, 10.0), (30.5, -10.0), (40.0, 10.0)]);
        // Lifts have their own ends.
        s.build_line(5, 3, &[at(50.0), at(60.0)], 1.2);
        s.remove(4);
        assert_eq!(closed(&mut s), [(30.0, 10.0)]);
        s.remove(1);
        s.remove(3);
        assert_eq!(closed(&mut s), [(12.5, -10.0), (22.0, 10.0)]);

        // It runs with the belt: the end as if it were its next piece, the beginning the other way.
        s.tick(3.0);
        s.line_state(2, true);
        let rows: Vec<Row> = s.changes().into_iter().filter(|b| b.key.model == 2).flat_map(|b| b.rows).collect();
        let rates: Vec<f32> = rows.iter().map(|r| r.data[1]).collect();
        assert!(rates.len() == 2 && rates[0] == -rates[1] && rates[0].abs() > 0.29, "{rates:?}");
        // Nobody sees them from far away.
        s.look(at(2000.0));
        assert_eq!(closed(&mut s), []);
        s.look(at(20.0));
        assert_eq!(closed(&mut s).len(), 2);
        (2..=5).for_each(|id| s.remove(id));
        assert!(closed(&mut s).is_empty() && s.batches.is_empty() && s.tips.is_empty());
    }

    #[test]
    fn a_belt_has_a_piece_for_each_corner() {
        let models = "model belt_1\nmodel belt_corner_left\nmodel belt_corner_right\n";
        let mut s = Scene::new(crate::marks::read(models).unwrap());
        let at = |x, z| Vec3::new(x, 1.0, z);
        s.build_line(2, 0, &[at(1.0, 1.0), at(1.0, 5.0), at(5.0, 5.0), at(5.0, 9.0)], 1.2);
        let rows = |s: &mut Scene| -> Vec<(u32, Vec<Row>)> {
            s.changes().into_iter().filter(|b| b.key.model > 0).map(|b| (b.key.model, b.rows)).collect()
        };
        let all = rows(&mut s);
        let places: Vec<_> = all.iter().map(|(m, r)| (*m, r.len(), r[0].at)).collect();
        assert_eq!(places, [(1, 1, at(5.0, 5.0)), (2, 1, at(1.0, 5.0))]);
        assert!((all[0].1[0].facing.turn - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
        // They run and stop with the belt, are still there far away, and go with it.
        s.line_state(2, true);
        assert!(rows(&mut s).iter().all(|(_, r)| r[0].data[1] > 0.29));
        s.look(at(0.0, FAR + 200.0));
        assert_eq!(rows(&mut s).len(), 2);
        s.remove(2);
        assert!(rows(&mut s).iter().all(|(_, r)| r.is_empty()) && s.batches.is_empty());
    }

    #[test]
    fn round_ends_lie_beside_a_corner() {
        let models = "model belt_1\nmodel belt_end\nmodel belt_corner_left\nmodel belt_corner_right\nmodel leg\n";
        let at = |x, z| Vec3::new(x, 1.0, z);
        // Along x after the corner at z = 5: pieces and round ends as from, to and how long they are drawn.
        let laid = |wide: f32| {
            let mut s = Scene::new(crate::marks::read(models).unwrap());
            s.build_line(2, 0, &[at(0.0, 0.0), at(0.0, 5.0), at(wide, 5.0), at(wide, 9.0)], 1.2);
            s.stand_line(2, 4, 1.0, |_| Some(0.0));
            s.line_state(2, true);
            // They stay when the belt is far away: without them there would be a gap.
            s.look(at(0.0, FAR + 200.0));
            let all = s.changes();
            let rows = |model| all.iter().filter(move |b| b.key.model == model).flat_map(|b| b.rows.clone());
            let on = |r: &Row| (r.at.z - 5.0).abs() < 1e-3 && r.facing.turn.sin().abs() > 0.9;
            let span = |r: Row, long: f32| {
                let to = r.at.x + r.facing.turn.sin() * r.length * long;
                (r.at.x.min(to), r.at.x.max(to), r.data[1] * r.facing.turn.sin())
            };
            let mut found: Vec<_> = rows(1).filter(on).map(|r| span(r, crate::belt::NOSE)).collect();
            let ends = found.len();
            found.extend(rows(0).filter(on).map(|r| span(r, 1.0)));
            found.sort_by(|a, b| a.0.total_cmp(&b.0));
            // No gap and nothing twice between the two corners, and all of it runs the same way.
            assert!(
                (found[0].0 - 0.5).abs() < 1e-3 && (found[found.len() - 1].1 - (wide - 0.5)).abs() < 1e-3,
                "{found:?}"
            );
            assert!(found.windows(2).all(|w| (w[0].1 - w[1].0).abs() < 1e-3), "{found:?}");
            assert!(found.iter().all(|f| f.2 > 0.29), "{found:?}");
            for leg in all.iter().filter(|b| b.key.kind == Kind::Leg).flat_map(|b| b.rows.clone()) {
                let away = |x: f32| (leg.at.x - x).abs().max((leg.at.z - 5.0).abs());
                assert!(away(0.0).min(away(wide)) > 1.1, "a leg under a corner: {leg:?}");
            }
            s.remove(2);
            assert!(s.batches.is_empty());
            ends
        };
        // Wide enough; a little shorter or longer ends; no room for them.
        assert_eq!([12.0, 4.0, 3.0, 2.3, 2.0, 1.2].map(laid), [2, 2, 2, 2, 2, 0]);
    }

    #[test]
    fn a_better_belt_is_closed_by_its_own_pieces() {
        let models = "model belt_1\nmodel belt_2\nmodel belt_3\nmodel belt_end\nmodel belt_2_end\nmodel belt_2_start\n";
        let s = Scene::new(crate::marks::read(models).unwrap());
        assert_eq!(s.ends_of[..3], [Some([3, 3]), Some([5, 4]), Some([3, 3])]);
    }

    /// Goods from two belts ride through a merger onto the third, and one through a splitter. No picture misses
    /// one, none jumps, and in the end each is where the simulation has it.
    #[test]
    fn goods_ride_through_a_junction() {
        let models =
            "model merger\nport_belt_in_1 -1 1 0\nway_in_1_1 -0.3 1 0.2\nport_belt_in_2 0 1 1\nway_in_2_1 -0.2 1 0.3\n\
            port_belt_out_1 0 1 -1\nway_out_1_1 0 1 -0.3\nmodel belt_1\nmodel belt_end\nmodel belt_start\n";
        let mut s = Scene::new(crate::marks::read(models).unwrap());
        let read = &s.models[0].ways;
        let (west, south, north) = (read.into[0].start(), read.into[1].start(), read.out[0].end().0);
        let middle = Vec3::new(20.0, 0.0, 20.0);
        let away = |v: Vec3| Vec3::new(v.x * 6.0, v.y, v.z * 6.0);
        for (id, from, to) in [(2, away(west), west), (3, away(south), south), (4, north, away(north))] {
            s.build_line(id, 1, &[middle + from, middle + to], 1.2);
            s.line_state(id, true);
        }
        let noses = |s: &mut Scene| -> usize {
            // Free ends lie outside of the belts, those at the merger inside.
            let near = |r: &&Row| (r.at - middle - Vec3::up(1.0)).length() < 2.0;
            s.changes().iter().filter(|b| b.key.model > 1).map(|b| b.rows.iter().filter(near).count()).sum()
        };
        let before = s.batches.clone();
        assert_eq!(noses(&mut s), 3);
        s.build_junction(1, 0, middle, 0.0);
        assert_eq!(noses(&mut s), 3);
        assert!(s.lines.values().all(|l| l.path.pieces().map(|p| p.length).sum::<f32>() < 4.5));
        s.remove(1);
        assert_eq!(s.batches, before, "the belts lie as if it had never been there");
        s.build_junction(1, 0, middle, 0.0);

        // The simulation: a good comes onto each belt, and at its end at once onto the third.
        let mut goods: Vec<(u32, u32, f32)> = vec![(2, 7, 0.0), (3, 8, 1.0)];
        let mut last: BTreeMap<u32, Vec3> = BTreeMap::new();
        for t in 1..140 {
            s.tick(t as f64 * TICK);
            for g in &mut goods {
                g.2 += 0.06;
                if g.0 < 4 && g.2 > 5.0 {
                    (g.0, g.2) = (4, 0.0);
                }
            }
            // The third is told first.
            for id in [4, 2, 3] {
                let mut on: Vec<OnBelt> =
                    goods.iter().filter(|g| g.0 == id).map(|g| OnBelt { good: g.1, at: g.2 }).collect();
                on.sort_by(|a, b| b.at.total_cmp(&a.at));
                s.line_goods(id, &on);
            }
            let shown: BTreeMap<u32, Vec3> = (s.frame((t + 1) as f64 * TICK).iter())
                .flat_map(|(&good, all)| all.iter().map(move |g| (good, g.at)))
                .collect();
            assert_eq!(shown.len(), 2, "tick {t}");
            for (good, at) in &shown {
                let step = last.get(good).map_or(0.0, |l| (*at - *l).length());
                assert!(step < 0.12, "tick {t}: good {good} jumps {step} m to {at:?}");
            }
            last = shown;
        }
        // The one from the west was never in the south, and both are where they belong.
        for g in goods.iter().filter(|g| g.2 < 5.0) {
            let should = middle + north + Vec3::new(0.0, 0.0, g.2 * (away(north) - north).z.signum());
            let made_up = MAKES_UP * 2.2;
            assert!(
                (last[&g.1] - should).length() < 2.0 * (1.0 - g.2 / made_up).max(0.0) + 0.1,
                "{g:?} {:?}",
                last[&g.1]
            );
        }
        (1..=4).for_each(|id| s.remove(id));
        assert!(s.batches.is_empty() && s.junctions.is_empty() && s.tips.is_empty());
    }

    #[test]
    fn pipes_and_tanks_show_what_is_in_them() {
        let models =
            "model pipe_1\nmodel pipe_joint\nmodel cistern\ngauge_1 2 0.5 -3 high 4\nmodel gauge\nmodel belt_1\n";
        let mut s = Scene::new(crate::marks::read(models).unwrap());
        let at = |x, y, z| Vec3::new(x, y, z);
        // Along, straight on, and up a slope.
        s.build_pipe(2, 0, &[at(1.0, 2.5, 1.0), at(1.0, 2.5, 4.0), at(1.0, 2.5, 6.0), at(4.0, 4.5, 9.0)]);
        s.build_machine(3, Machine { model: 2, at: at(20.0, 0.0, 20.0), turn: 0.0, speed: 0.0 });
        let rows = |all: &[Batch], model| -> Vec<Row> {
            all.iter().filter(|b| b.key.model == model).flat_map(|b| b.rows.clone()).collect()
        };
        let all = s.changes();
        assert_eq!((rows(&all, 0).len(), rows(&all, 1).len(), rows(&all, 3).len()), (10, 1, 0));
        assert_eq!(rows(&all, 1)[0].at, at(1.0, 2.5, 6.0));
        assert!(rows(&all, 0).iter().all(|r| r.data[1..] == [0.0; 3]), "empty");

        s.pipe_state(2, 0x3f_6f8f, 1.0);
        s.tank_level(3, 0.5, 0x20_1810);
        let all = s.changes();
        let pipe = rows(&all, 0);
        assert!(pipe.len() == 10 && pipe.iter().all(|r| r.data[1] == 0.25 && r.data[3] == 4_157_327.0), "{pipe:?}");
        // The next metre shows what this one had before.
        assert!((pipe[0].data[0] - pipe[1].data[0] - 0.25).rem_euclid(1.0) < 1e-4);
        let glass = rows(&all, 3)[0];
        assert_eq!((glass.at, glass.length), (at(22.0, 0.5, 17.0), 2.0));
        // A few litres more change nothing, and the same news neither.
        s.pipe_state(2, 0x3f_6f8f, 1.0);
        s.tank_level(3, 0.499, 0x20_1810);
        assert!(s.changes().is_empty());
        s.tank_level(3, 0.0, 0);
        assert!(rows(&s.changes(), 3).is_empty() && s.batches.len() > 3);
        s.remove(2);
        s.remove(3);
        assert!(s.batches.is_empty());
    }

    #[test]
    fn walls_stand_still_and_share_a_batch() {
        let mut s = Scene::new(crate::marks::read("model missing\nmodel timber_wall\n").expect("readable"));
        assert_eq!((s.model("timber_wall"), s.model("timber_door")), (Some(1), None));
        for i in 0..4 {
            s.build_structure(i, 1, Vec3::new(4.0 * i as f32, 0.0, 0.0), 0.0);
        }
        let all = s.changes();
        assert_eq!((all.len(), all[0].key.model, all[0].rows.len()), (1, 1, 4));
        assert!(all[0].rows.iter().all(|r| r.data == [0.0, 0.0, 0.0, -1.0]));
        s.tick(60.0);
        assert!(s.changes().is_empty(), "they cost nothing once they stand");
        s.remove(2);
        assert_eq!(s.changes()[0].rows.len(), 3);
    }

    #[test]
    fn the_place_decides_which_floor_lies_there() {
        let read = |text| Scene::new(crate::marks::read(text).expect("readable"));
        let text = "model plank_floor_2\nmodel plank_floor\nmodel plank_floor_3\nmodel belt_1\nmodel belt_2\n";
        // Two players: one was there from the beginning, the other gets it all the other way round.
        let (mut one, mut two) = (read(text), read(text));
        let place = |i: u32| Vec3::new((i % 20) as f32 * 2.0, (i / 200) as f32 * 3.0, (i / 20 % 10) as f32 * 2.0 - 7.0);
        for i in 0..400 {
            one.build_structure(i, 1, place(i), 0.0);
            two.build_structure(9_000 - i, 1, place(399 - i), 0.0);
        }
        let laid = |s: &mut Scene| {
            let all = s.changes().into_iter().flat_map(|b| b.rows.into_iter().map(move |r| (b.key.model, r.at)));
            let mut all: Vec<_> = all.map(|(m, at)| ([at.x, at.y, at.z].map(|v| v as i32), m)).collect();
            all.sort();
            all
        };
        let (one, two) = (laid(&mut one), laid(&mut two));
        assert_eq!(one, two);
        for model in 0..3 {
            let count = one.iter().filter(|f| f.1 == model).count();
            assert!((100..=170).contains(&count), "{count} of 400 are version {model}");
        }
        // No rows of one version: beside each other they are alike about once in three.
        let alike = one.windows(2).filter(|w| w[0].1 == w[1].1).count();
        assert!((90..=175).contains(&alike), "{alike}");
    }

    #[test]
    fn building_twice_with_one_number_replaces() {
        let mut s = scene();
        s.build_machine(1, Machine { model: 0, at: Vec3::new(-10.0, 0.0, 10.0), turn: 0.0, speed: 0.5 });
        assert_eq!(s.changes().iter().filter(|b| b.key.kind == Kind::Machine).map(|b| b.rows.len()).sum::<usize>(), 1);
    }

    #[test]
    fn a_belt_does_not_jump_when_it_stops() {
        let mut s = scene();
        s.line_state(2, true);
        s.tick(7.35);
        let phase = |s: &mut Scene, now: f64| {
            let batches = s.changes();
            let d = batches.iter().find(|b| b.key.kind == Kind::Belt).expect("the belt").rows[3].data;
            (d[0] as f64 + d[1] as f64 * now).rem_euclid(1.0)
        };
        let before = phase(&mut s, 7.35);
        s.line_state(2, false);
        assert!((phase(&mut s, 7.35) - before).abs() < 1e-3);
    }

    /// What an engine holds after it copied every batch.
    fn copy(engine: &mut BTreeMap<Key, Vec<Row>>, s: &mut Scene) -> usize {
        let all = s.changes();
        for b in &all {
            if b.rows.is_empty() {
                assert!(engine.remove(&b.key).is_some(), "{:?} was never given", b.key);
            } else {
                engine.insert(b.key, b.rows.clone());
            }
        }
        all.len()
    }

    /// Every piece of belt, with the longer ones taken apart, in millimetres.
    fn metres(engine: &BTreeMap<Key, Vec<Row>>) -> Vec<[i32; 4]> {
        let mut out = vec![];
        for (key, rows) in engine.iter().filter(|b| b.0.kind == Kind::Belt) {
            for r in rows {
                let way = Vec3::new(r.facing.turn.sin(), 0.0, r.facing.turn.cos()) * r.length;
                for n in 0..if key.model == 2 { LONG } else { 1 } {
                    let at = r.at + way * n as f32;
                    out.push([at.x, at.y, at.z, r.length].map(|v| (v * 1000.0).round() as i32));
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn far_away_the_same_belts_are_fewer_copies() {
        let marks = format!("{}\nmodel belt_x8\n", HEARTH.trim_end());
        let mut s = Scene::new(crate::marks::read(&marks).expect("readable"));
        s.look(Vec3::ZERO);
        s.build_machine(1, Machine { model: 0, at: Vec3::new(10.0, 0.0, 10.0), turn: 0.0, speed: 0.5 });
        // Over two squares, around a corner and with a bend, and no whole number of metres long.
        let points = [[10.0, 12.5], [10.0, 40.3], [80.0, 40.3], [90.0, 44.0]].map(|p| Vec3::new(p[0], 1.0, p[1]));
        s.build_line(2, 1, &points, 1.2);
        let mut engine = BTreeMap::new();
        copy(&mut engine, &mut s);
        let near = metres(&engine);
        assert!(engine.keys().any(|k| k.kind == Kind::Fire) && engine.keys().all(|k| k.model != 2));

        // Within the border and just behind it nothing changes.
        s.look(Vec3::new(10.0, 0.0, -FAR - 20.0));
        assert_eq!(copy(&mut engine, &mut s), 0);
        s.look(Vec3::new(10.0, 0.0, -FAR - 60.0));
        copy(&mut engine, &mut s);
        assert_eq!(metres(&engine), near);
        assert!(engine.keys().all(|k| k.kind != Kind::Fire));
        let copies: usize = engine.iter().filter(|b| b.0.kind == Kind::Belt).map(|b| b.1.len()).sum();
        assert!(copies * 3 < near.len(), "{copies} copies for {} pieces", near.len());

        // A belt that starts out there is not told before somebody comes near.
        s.tick(5.0);
        s.line_state(2, true);
        assert_eq!(copy(&mut engine, &mut s), 0);
        s.look(Vec3::ZERO);
        copy(&mut engine, &mut s);
        assert_eq!(metres(&engine), near);
        let belts = engine.iter().filter(|b| b.0.kind == Kind::Belt);
        assert!(belts.flat_map(|b| b.1).all(|r| r.data[1] > 0.0));
        assert!(engine.keys().any(|k| k.kind == Kind::Fire) && engine.keys().all(|k| k.model != 2));

        s.look(Vec3::new(900.0, 0.0, 0.0));
        copy(&mut engine, &mut s);
        s.remove(1);
        s.remove(2);
        copy(&mut engine, &mut s);
        assert!(engine.is_empty() && s.given.is_empty());
    }

    /// Ore goes in, a hot bar comes out and rides away; in no picture does anything jump.
    #[test]
    fn a_bar_rides_out_of_the_machine_onto_the_belt() {
        let mut s = scene();
        let (mut last, mut far): (Option<Good>, f32) = (None, 0.0);
        for t in 1..200 {
            let now = t as f64 * TICK;
            s.tick(now);
            let progress = t as f32 / 80.0;
            let store = |good, count| vec![Store { good, count, per_work: 1 }];
            let work = Work { busy: t < 80, progress: progress.min(1.0), takes: store(1, 0), gives: store(2, 0) };
            s.machine_work(1, &work);
            if t >= 80 {
                s.line_goods(2, &[OnBelt { good: 2, at: (t - 80) as f32 * 0.06 }]);
            }
            for part in 0..3 {
                let bars = s.frame(now + part as f64 * TICK / 3.0).get(&2).cloned().unwrap_or_default();
                assert!(bars.len() <= 1, "tick {t}: {bars:?}");
                if let (Some(a), Some(b)) = (last, bars.first()) {
                    assert!((a.at - b.at).length() < 0.12, "tick {t}: {a:?} {b:?}");
                    far += (a.at - b.at).length();
                }
                assert!(last.is_none() || !bars.is_empty(), "tick {t}: it vanished");
                last = bars.first().copied().or(last);
            }
        }
        let last = last.expect("a bar");
        assert!(far > 8.0 && last.at.z > 18.0 && last.at.y == 1.0 && last.hot < 0.3, "{far} {last:?}");
    }
}
