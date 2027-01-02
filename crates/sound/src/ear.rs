//! Decides once a picture what the player hears, out of what stands and happens around.
//!
//! Costs nothing for machines far away: they lie in cells of 32 m, and only the cells around the
//! player are looked at. What runs beyond is one low murmur, from counts per tile of 128 m.

use crate::book::{Book, By, Group};
use crate::mixer::{Bed, Head, Room, Strike};
use crate::{apart, Dice, Place, RATE};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// The lands of `lands.json` that are an inside themselves: the salt mine, the inn and the
/// rooms. A roof takes nothing away from them.
/// Sounds kept for the subtitles between two looks.
const HEARD: usize = 32;
const INSIDE: [usize; 7] = [7, 9, 11, 12, 13, 14, 15];
const CELL: f32 = 32.0;
const TILE: f32 = 128.0;
/// As far as a single machine is heard, also one that stops.
const EARSHOT: f32 = 40.0;
/// Machines that sound by themselves.
pub const NEAREST: usize = 24;
/// Strikes are handed over this long before, so that they come exactly in time.
const AHEAD: f64 = 0.06;
/// The clock of the drawing starts again after this many seconds.
const PERIOD: f64 = 4096.0;
/// Turns of the drive shaft in a round, the same as in `ff-drawing`.
pub const TURNS: f64 = 24.0;
/// After this many seconds a stopped machine is silent.
const NAGS: f64 = 600.0;
/// Stopped machines that sound at once, or a broken line would drown the ones that run.
const STOPPED: usize = 6;
/// A machine that stopped less than so many seconds ago comes before all others.
const NEWS: f64 = 10.0;
/// So many machines near the player without power, or with it again, are one event.
const OUTAGE: usize = 5;
/// Turns of the drive shaft a second at ordinary speed, `SHAFT` in `ff-client-lib`.
const ORDINARY: f32 = 0.5;
/// Levels that sound different; higher ones sound like the last.
const LEVELS: u8 = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum State {
    #[default]
    Running = 0,
    Waiting = 1,
    Blocked = 2,
    NoPower = 3,
}

/// As the drawing shows it: its phase and rounds per second are those of `ff_drawing::Row`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Machine {
    /// Place in [`Book::kinds`].
    pub kind: usize,
    pub at: Place,
    pub phase: f32,
    pub rate: f32,
    pub state: State,
    /// Its upgrade level, 0 as first built. A higher one sounds lower, more even and of iron.
    pub level: u8,
}

impl Machine {
    /// How fast it runs, against ordinary speed.
    fn speed(&self) -> f32 {
        (self.rate * TURNS as f32 / ORDINARY).clamp(0.25, 4.0)
    }

    /// Pitch against an ordinary new machine: a little up with speed, a little down with level.
    /// A semitone or two at most, so that it stays pleasant.
    fn tune(&self) -> f32 {
        self.speed().powf(0.08) * (1.0 - 0.025 * f32::from(self.level.min(LEVELS)))
    }
}

struct Standing {
    is: Machine,
    /// When it changed its state in the player's hearing range or not; `None`: it stood so before.
    since: Option<f64>,
}

/// Somebody on foot near the player, or the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walker {
    pub key: u64,
    pub at: Place,
    /// Metres of the simulation in one of this body's own: whoever is so much larger has longer steps, heard farther.
    pub size: f32,
    /// Place in [`Book::grounds`].
    pub ground: usize,
    pub in_air: bool,
    /// 0 cloth to 1 plate.
    pub armour: f32,
    /// The player, or one of the team: their steps don't turn the factory down.
    pub own: bool,
    pub friend: bool,
}

struct Walk {
    at: Place,
    /// Metres since the last step, the body's own, and so a second in `pace`.
    went: f32,
    pace: f32,
    in_air: bool,
    /// Seconds since the ground was left.
    air: f32,
    seen: u64,
}

/// The surroundings, 0 to 1 each.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Air {
    pub wind: f32,
    pub trees: f32,
    pub night: f32,
    pub room: Room,
    /// The nearest place with running water.
    pub water: Option<Place>,
}

impl Air {
    fn share(&self, by: &[By], rain: f32, snow: f32) -> f32 {
        let one = |b: &By| match b {
            By::Wind => self.wind,
            By::Calm => (1.0 - 0.8 * self.wind) * (1.0 - 0.9 * rain),
            By::Trees => self.trees,
            By::Day => 1.0 - self.night,
            By::Night => self.night,
            By::Warm => 1.0 - 0.92 * snow,
        };
        by.iter().map(one).product()
    }
}

type Square = (i32, i32);

fn square(at: Place, side: f32) -> Square {
    ((at[0] / side).floor() as i32, (at[2] / side).floor() as i32)
}

/// Sounds that this file names itself.
struct Own {
    waiting: usize,
    blocked: usize,
    creak: usize,
    no_power: usize,
    murmur: usize,
    belt: usize,
    pipe: usize,
    /// Cloth, leather, mail and plate.
    gear: [usize; 4],
    jump: usize,
    land: usize,
    land_water: usize,
    wade: usize,
    blackout: usize,
    power_back: usize,
    water: usize,
    cave: usize,
    drip: usize,
    rain: usize,
    rain_roof: usize,
    /// A blow on wood, and what takes its place on an upgraded machine.
    iron: [(usize, usize); 3],
}

/// Remembers a sound for the subtitles, unless it is too far off to be heard.
fn note(heard: &mut Vec<(usize, bool)>, book: &Book, head: Place, sound: usize, at: Option<Place>, size: f32) {
    let reach = book.sounds[sound].reach;
    let near = at.is_none_or(|at| reach <= 0.0 || apart(at, head) < reach * size);
    // Nobody reads more than this between two looks; without a reader nothing piles up.
    if near && heard.len() < HEARD && !heard.contains(&(sound, at.is_none())) {
        heard.push((sound, at.is_none()));
    }
}

pub struct Ear {
    scale: f32,
    book: Arc<Book>,
    own: Own,
    machines: HashMap<u64, Standing>,
    cells: HashMap<Square, Vec<u64>>,
    /// Running machines, and the sum of their places.
    tiles: BTreeMap<Square, (u32, [f64; 3])>,
    /// Metres of moving belt in squares of 8 m, by the square of the drawing that they came with.
    belts: HashMap<Square, Vec<(Place, f32)>>,
    /// Every metre of filled pipe close by.
    pipes: Vec<Place>,
    walks: HashMap<u64, Walk>,
    /// The take that each sound of feet and armour had last.
    stepped: HashMap<usize, usize>,
    head: Head,
    air: Air,
    /// Place in [`Book::lands`].
    land: usize,
    /// 0 to 1.
    rain: f32,
    snow: f32,
    /// The clock of the drawing, never set back.
    now: f64,
    clock: Option<f64>,
    looks: u64,
    chosen: Vec<u64>,
    next_choice: f64,
    next_drip: f64,
    /// Places of machines that lost their power since the last look, and that got it back.
    power: [Vec<Place>; 2],
    /// Until then a machine without power says nothing by itself: the outage was heard.
    outage: f64,
    dice: Dice,
    /// Samples played when the clock stood at 0.
    offset: Option<f64>,
    pub strikes: Vec<Strike>,
    /// The sounds that happened within earshot, for subtitles: see [`Ear::take_heard`].
    heard: Vec<(usize, bool)>,
    pub beds: Vec<Bed>,
}

impl Ear {
    pub fn new(book: Arc<Book>) -> Result<Self, String> {
        let own = Own {
            waiting: book.need("waiting")?,
            blocked: book.need("blocked")?,
            creak: book.need("creak")?,
            no_power: book.need("no_power")?,
            murmur: book.need("murmur")?,
            belt: book.need("belt")?,
            pipe: book.need("pipe_flows")?,
            gear: [
                book.need("armour_cloth")?,
                book.need("armour_leather")?,
                book.need("armour_mail")?,
                book.need("armour_plate")?,
            ],
            jump: book.need("jump")?,
            land: book.need("land")?,
            land_water: book.need("land_water")?,
            wade: book.need("wade")?,
            blackout: book.need("blackout")?,
            power_back: book.need("power_back")?,
            water: book.need("water")?,
            cave: book.need("cave")?,
            drip: book.need("drip")?,
            rain: book.need("rain")?,
            rain_roof: book.need("rain_roof")?,
            iron: [
                (book.need("knock")?, book.need("iron_knock")?),
                (book.need("knock_low")?, book.need("iron_knock_low")?),
                (book.need("cog")?, book.need("iron_cog")?),
            ],
        };
        Ok(Self {
            scale: 1.0,
            book,
            own,
            machines: HashMap::new(),
            cells: HashMap::new(),
            tiles: BTreeMap::new(),
            belts: HashMap::new(),
            pipes: vec![],
            walks: HashMap::new(),
            stepped: HashMap::new(),
            head: Head::default(),
            air: Air::default(),
            land: 0,
            rain: 0.0,
            snow: 0.0,
            now: 0.0,
            clock: None,
            looks: 0,
            chosen: vec![],
            next_choice: 0.0,
            next_drip: 4.0,
            power: [vec![], vec![]],
            outage: 0.0,
            dice: Dice(12),
            offset: None,
            strikes: vec![],
            heard: vec![],
            beds: vec![],
        })
    }

    pub fn book(&self) -> &Arc<Book> {
        &self.book
    }

    /// Something new, something changed, or `None`: it is gone.
    pub fn machine(&mut self, key: u64, is: Option<Machine>) {
        let is = is.filter(|m| m.kind < self.book.kinds.len());
        let before = self.machines.get(&key).map(|m| (m.is, m.since));
        if let Some((old, _)) = before {
            self.count(&old, -1);
            if is.is_none_or(|new| square(new.at, CELL) != square(old.at, CELL)) {
                let cell = square(old.at, CELL);
                if let Some(keys) = self.cells.get_mut(&cell) {
                    keys.retain(|k| *k != key);
                    if keys.is_empty() {
                        self.cells.remove(&cell);
                    }
                }
            }
        }
        let Some(is) = is else {
            self.machines.remove(&key);
            return;
        };
        self.count(&is, 1);
        if let Some((old, _)) = before.filter(|(old, _)| old.state != is.state) {
            if is.state == State::NoPower {
                self.power[0].push(is.at);
            } else if old.state == State::NoPower {
                self.power[1].push(is.at);
            }
        }
        if before.is_none_or(|(old, _)| square(old.at, CELL) != square(is.at, CELL)) {
            self.cells.entry(square(is.at, CELL)).or_default().push(key);
        }
        let since = match before {
            Some((old, since)) if old.state == is.state => since,
            Some(_) => Some(self.now),
            None => None,
        };
        self.machines.insert(key, Standing { is, since });
    }

    fn count(&mut self, m: &Machine, by: i32) {
        if m.state != State::Running || self.book.kinds[m.kind].silent() {
            return;
        }
        let tile = self.tiles.entry(square(m.at, TILE)).or_default();
        tile.0 = tile.0.wrapping_add_signed(by);
        (0..3).for_each(|n| tile.1[n] += f64::from(m.at[n]) * f64::from(by));
        if tile.0 == 0 {
            self.tiles.remove(&square(m.at, TILE));
        }
    }

    /// The moving belts in one square of the drawing: the place of every metre.
    pub fn belts(&mut self, of: Square, metres: impl IntoIterator<Item = Place>) {
        let mut parts: BTreeMap<Square, ([f32; 3], f32)> = BTreeMap::new();
        for at in metres {
            let p = parts.entry(square(at, 8.0)).or_default();
            (0..3).for_each(|n| p.0[n] += at[n]);
            p.1 += 1.0;
        }
        if parts.is_empty() {
            self.belts.remove(&of);
        } else {
            self.belts.insert(of, parts.into_values().map(|(sum, n)| (sum.map(|s| s / n), n)).collect());
        }
    }

    /// All filled pipes close by: the place of every metre.
    pub fn pipes(&mut self, metres: Vec<Place>) {
        self.pipes = metres;
    }

    pub fn head(&mut self, head: Head) {
        self.head = head;
    }

    pub fn air(&mut self, air: Air) {
        self.air = air;
    }

    /// Whose land it is: 0 the wild, then the regions in the order of the content, then the
    /// expedition places: abbey, salt mine, king's road; then single places inside them, in the
    /// order of `data/lands.json`. Under a roof or rock the lands of outside fall quiet.
    pub fn land(&mut self, land: usize) {
        self.land = land;
    }

    /// How hard it rains, 0 to 1.
    pub fn rain(&mut self, rain: f32) {
        self.rain = if rain.is_finite() { rain.clamp(0.0, 1.0) } else { 0.0 };
    }

    /// How much snow lies, 0 to 1: insects, frogs and the birds of summer are gone.
    pub fn snow(&mut self, snow: f32) {
        self.snow = if snow.is_finite() { snow.clamp(0.0, 1.0) } else { 0.0 };
    }

    /// How many times larger the land is than what is built. Places stay in metres of what is built.
    pub fn scale(&mut self, scale: f32) {
        self.scale = scale;
    }

    /// Something that just happened. `strength`: 0 to 1, but no limit. What is built, and its menus, sound at their
    /// size; people and the land at that of the land.
    pub fn happen(&mut self, sound: usize, at: Option<Place>, strength: f32) {
        let of_land = self.book.sounds.get(sound).is_some_and(|s| matches!(s.group, Group::People | Group::Around));
        self.happen_as(sound, at, strength, if of_land { self.scale } else { 1.0 });
    }

    /// The same of something that is `size` times as large as what is built.
    pub fn happen_as(&mut self, sound: usize, at: Option<Place>, strength: f32, size: f32) {
        let Some(s) = self.book.sounds.get(sound) else { return };
        let takes = s.takes.len();
        let new = Strike {
            sound,
            take: self.dice.next() as usize % takes,
            when: 0,
            at,
            gain: strength,
            pitch: self.dice.between(0.96, 1.04),
            reach: 1.0,
            size,
            warns: true,
        };
        self.strikes.push(new);
        note(&mut self.heard, &self.book, self.head.at, sound, at, size);
    }

    /// The names of the sounds that happened within earshot since the last call, each with
    /// whether it has no place in the world. Every one once.
    pub fn take_heard(&mut self) -> Vec<(String, bool)> {
        let heard = std::mem::take(&mut self.heard);
        let name = |n: usize| self.book.names().find(|(_, s)| std::ptr::eq(*s, &self.book.sounds[n]));
        heard.into_iter().filter_map(|(n, placeless)| Some((name(n)?.0.to_owned(), placeless))).collect()
    }

    /// A game event by its name in `data/events.json`; `which` of its sounds, when it has several.
    /// `false`: it has none.
    pub fn event(&mut self, name: &str, which: usize, at: Option<Place>) -> bool {
        self.sound_of(name, which).inspect(|&s| self.happen(s, at, 1.0)).is_some()
    }

    /// The same of something that is `size` times as large as what is built.
    pub fn event_as(&mut self, name: &str, which: usize, at: Option<Place>, size: f32) -> bool {
        self.sound_of(name, which).inspect(|&s| self.happen_as(s, at, 1.0, size)).is_some()
    }

    fn sound_of(&self, name: &str, which: usize) -> Option<usize> {
        let sounds = self.book.event(name);
        sounds.get(which).or_else(|| sounds.first()).copied()
    }

    /// Everybody on foot who may be heard, for this picture.
    pub fn walkers(&mut self, all: &[Walker], seconds: f32) {
        for w in all {
            let old = self.walks.get(&w.key);
            let (from, went) = old.map_or((w.at, 0.0), |o| (o.at, o.went));
            // Off the ground and upwards is a jump; a ledge walked off is not.
            let jumped = w.in_air && old.is_some_and(|o| !o.in_air) && w.at[1] > from[1] + 0.005 * w.size;
            // A stair or a bump that lifts the feet for a moment is no landing.
            let fell = !w.in_air && old.is_some_and(|o| o.in_air && o.air >= 0.15);
            let air = if w.in_air { old.map_or(0.0, |o| o.air) + seconds } else { 0.0 };
            let moved = apart([w.at[0], 0.0, w.at[2]], [from[0], 0.0, from[2]]) / w.size;
            let fast = if seconds > 0.0 { moved / seconds } else { 0.0 };
            // Somebody who is suddenly elsewhere didn't walk there.
            let (moved, fast) = if fast > 15.0 { (0.0, 0.0) } else { (moved, fast) };
            let pace = old.map_or(fast, |o| o.pace + (fast - o.pace) * (seconds * 8.0).min(1.0));
            let mut went = if w.in_air { 0.0 } else { went + moved };
            // Longer steps when running.
            let stride = 0.55 + 0.14 * pace;
            if went >= stride {
                went %= stride;
                self.step(w, pace);
            }
            if jumped {
                self.jump(w);
            }
            if fell {
                self.land_on(w);
            }
            self.walks.insert(w.key, Walk { at: w.at, went, pace, in_air: w.in_air, air, seen: self.looks });
        }
        let looks = self.looks;
        self.walks.retain(|_, w| w.seen == looks);
    }

    fn step(&mut self, w: &Walker, pace: f32) {
        let Some(&(ref name, sound, carries)) = self.book.grounds.get(w.ground) else { return };
        let wading = name == "water";
        // Walking is heard at 12 m, running at 30 m, plate half as far again.
        let run = ((pace - 1.6) / 4.0).clamp(0.0, 1.0);
        let gain = 0.45 + 0.55 * run;
        let reach = (12.0 + 18.0 * run) / 30.0 * (1.0 + 0.5 * w.armour) * carries;
        // Weight presses the foot down: lower and harder.
        self.foot(w, sound, gain * (1.0 + 0.3 * w.armour), 1.0 - 0.12 * w.armour, reach);
        self.gear(w, gain, reach);
        if wading {
            self.foot(w, self.own.wade, gain, 1.0, reach);
        }
    }

    /// What is worn, moving: cloth rustles, leather creaks, mail jingles, plate clanks.
    fn gear(&mut self, w: &Walker, gain: f32, reach: f32) {
        let worn = match w.armour {
            a if a < 0.15 => 0,
            a if a < 0.45 => 1,
            a if a < 0.8 => 2,
            _ => 3,
        };
        self.foot(w, self.own.gear[worn], gain, 1.0 - 0.04 * w.armour, reach);
    }

    fn jump(&mut self, w: &Walker) {
        let reach = 0.5 * (1.0 + 0.5 * w.armour);
        self.foot(w, self.own.jump, 0.7, 1.0 - 0.1 * w.armour, reach);
        self.gear(w, 0.6, reach);
    }

    /// Both feet at once on the ground there is, the body behind them, and what is worn last.
    fn land_on(&mut self, w: &Walker) {
        let Some(&(ref name, sound, carries)) = self.book.grounds.get(w.ground) else { return };
        let body = if name == "water" || name == "marsh" { self.own.land_water } else { self.own.land };
        let reach = (1.0 + 0.5 * w.armour) * carries;
        let heavy = 1.0 - 0.15 * w.armour;
        self.foot(w, sound, 1.2, 0.82 * heavy, reach);
        self.foot(w, body, 0.6 + 0.4 * w.armour, heavy, reach);
        self.gear(w, 1.1, reach);
    }

    /// A sound of somebody's body: never the same take twice running.
    fn foot(&mut self, w: &Walker, sound: usize, gain: f32, pitch: f32, reach: f32) {
        self.happen_as(sound, (!w.own).then_some(w.at), if w.own { gain * 0.5 } else { gain }, w.size);
        let takes = self.book.sounds[sound].takes.len();
        let soft = self.dice.between(0.85, 1.1);
        let Some(s) = self.strikes.last_mut() else { return };
        if self.stepped.insert(sound, s.take) == Some(s.take) {
            s.take = (s.take + 1) % takes;
            self.stepped.insert(sound, s.take);
        }
        s.gain *= soft;
        s.pitch *= pitch;
        (s.reach, s.warns) = (reach, !w.own && !w.friend);
    }

    /// Decides. `clock`: seconds on the clock of the drawing, starting again after 4096; `played`:
    /// samples that the mixer has played. Then `strikes` and `beds` are for the mixer.
    pub fn look(&mut self, clock: f64, played: u64) {
        let passed = self.clock.map_or(0.0, |c| (clock - c).rem_euclid(PERIOD));
        // After a long pause nothing is made up for.
        let passed = if passed > 2.0 { 0.0 } else { passed };
        let first = self.clock.is_none() || passed == 0.0;
        self.clock = Some(clock);
        self.looks += 1;
        self.now += passed;

        // The sound card has a clock of its own, and hands out its samples in parts.
        let seen = played as f64 - self.now * RATE as f64;
        let offset = match self.offset {
            Some(o) if (o - seen).abs() < 0.1 * RATE as f64 => o + (seen - o) * 0.01,
            _ => seen,
        };
        self.offset = Some(offset);

        self.outages();
        if self.now >= self.next_choice || first {
            self.next_choice = self.now + 0.1;
            self.choose();
            self.lay_beds();
        }
        if !first {
            self.beats(clock, passed);
        }
        self.surprises(passed);
    }

    /// A whole net that fails is one big wheel that runs down, not forty small ones.
    fn outages(&mut self) {
        for (n, sound) in [self.own.blackout, self.own.power_back].into_iter().enumerate() {
            let head = self.head.at;
            let near = self.power[n].drain(..).filter(|p| apart(*p, head) < EARSHOT).count();
            if near >= OUTAGE {
                self.happen(sound, None, 1.0);
                self.outage = self.now + 1.0;
            }
        }
    }

    /// The machines that sound by themselves: the loudest, stopped ones before others.
    fn choose(&mut self) {
        let at = self.head.at;
        let (low, high) = (
            square([at[0] - EARSHOT, 0.0, at[2] - EARSHOT], CELL),
            square([at[0] + EARSHOT, 0.0, at[2] + EARSHOT], CELL),
        );
        let mut all: Vec<(f32, u64, bool)> = vec![];
        for east in low.0..=high.0 {
            for north in low.1..=high.1 {
                for key in self.cells.get(&(east, north)).into_iter().flatten() {
                    let m = &self.machines[key];
                    let mut away = apart(m.is.at, at);
                    if away > EARSHOT {
                        continue;
                    }
                    let stopped = m.is.state != State::Running;
                    if !stopped && self.book.kinds[m.is.kind].silent() {
                        continue;
                    }
                    if stopped {
                        away *= match m.since.map(|s| self.now - s) {
                            Some(ago) if ago < NEWS => 0.2,
                            Some(ago) if ago < NAGS => 0.7,
                            _ => 4.0,
                        };
                    }
                    // Who sounds already stays, or two at the edge would take turns.
                    if self.chosen.contains(key) {
                        away *= 0.8;
                    }
                    all.push((away, *key, stopped));
                }
            }
        }
        all.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut stopped = 0;
        all.retain(|a| {
            stopped += usize::from(a.2);
            !a.2 || stopped <= STOPPED
        });
        all.truncate(NEAREST);
        self.chosen = all.into_iter().map(|a| a.1).collect();
    }

    /// The strikes from the last look to this one, a little ahead.
    fn beats(&mut self, clock: f64, passed: f64) {
        let offset = self.offset.unwrap_or_default();
        let (from, to) = (self.now - passed + AHEAD, self.now + AHEAD);
        let sample = |when: f64| (offset + when * RATE as f64).max(0.0) as u64;
        for &key in &self.chosen {
            let Some(Standing { is, since }) = self.machines.get(&key) else { continue };
            let mut dice = Dice(key);
            let pitch =
                self.book.scale.get(dice.next() as usize % self.book.scale.len().max(1)).copied().unwrap_or(1.0);
            let told = self.strikes.len();
            let mut add = |sound: usize, when: f64, gain: f32, pitch: f32, count: u64| {
                // Never the same take twice in a row, and never quite as hard or as high.
                let takes = self.book.sounds[sound].takes.len() as u64;
                let mut dice = Dice(key.wrapping_mul(31) ^ (count / takes.max(1)));
                let take = ((count + dice.next() % takes.max(1)) % takes.max(1)) as usize;
                let mut dice = Dice(key ^ count.wrapping_mul(0x9e37_79b9));
                // A better made machine strikes more evenly.
                let loose = 1.0 - 0.18 * f32::from(is.level.min(LEVELS));
                let gain = gain * (1.0 + (dice.between(0.8, 1.12) - 1.0) * loose);
                let pitch = pitch * (1.0 + (dice.between(0.985, 1.015) - 1.0) * loose);
                let at = Some(is.at);
                let warns = false;
                let when = sample(when);
                self.strikes.push(Strike { sound, take, when, at, gain, pitch, reach: 1.0, size: 1.0, warns });
            };
            if is.state == State::Running {
                let turns = f64::from(is.rate) * TURNS;
                if turns <= 0.0 {
                    continue;
                }
                // Where the shaft stands at the start of this part, as in the picture.
                let round = f64::from(is.phase) + f64::from(is.rate) * (clock + AHEAD - passed).rem_euclid(PERIOD);
                let stands = round.rem_euclid(1.0) * TURNS;
                // More blows a second are each softer: busier, not louder.
                let softer = is.speed().max(1.0).sqrt().recip();
                for b in &self.book.kinds[is.kind].beats {
                    let iron = self.own.iron.iter().find(|w| is.level > 0 && w.0 == b.sound);
                    let sound = iron.map_or(b.sound, |w| w.1);
                    let every = f64::from(b.every);
                    let mut ahead = (f64::from(b.first) - stands).rem_euclid(every);
                    while ahead < turns * passed {
                        let count = ((from + ahead / turns) * turns / every).round().max(0.0) as u64;
                        add(sound, from + ahead / turns, b.gain * softer, pitch * is.tune(), count);
                        ahead += every;
                    }
                }
                continue;
            }
            let Some(since) = *since else { continue };
            let mut once = |sound: usize, late: f64, gain: f32| {
                let when = since + AHEAD + late;
                if (from..to).contains(&when) {
                    add(sound, when, gain, 1.0, late as u64);
                }
            };
            // Said again ever more rarely, and after ten minutes no more.
            let again = |every: f64| {
                let parts = [(0.0, 30.0, every), (30.0, 120.0, every * 3.0), (120.0, NAGS, every * 8.0)];
                let next = from - since - AHEAD;
                parts.into_iter().find_map(|(start, end, every)| {
                    let n = ((next - start) / every).ceil().max(1.0);
                    Some(start + n * every).filter(|late| *late <= end && *late < NAGS)
                })
            };
            match is.state {
                State::Waiting => {
                    if let Some(late) = again(1.5) {
                        once(self.own.waiting, late, 1.0);
                    }
                }
                State::Blocked => {
                    once(self.own.blocked, 0.0, 1.0);
                    if let Some(late) = again(4.0) {
                        once(self.own.creak, late, 1.0);
                    }
                }
                // Unless the whole net went down with it.
                _ if self.outage > since && self.outage < since + 1.5 => {}
                _ => once(self.own.no_power, 0.0, 1.0),
            }
            // That a machine stands still is news, unlike the noise of those that run.
            for s in &self.strikes[told..] {
                note(&mut self.heard, &self.book, self.head.at, s.sound, s.at, s.size);
            }
        }
    }

    /// Machines of one kind share a bed, that comes from the middle of them; it grows with their
    /// number, but less than they do.
    fn lay_beds(&mut self) {
        self.beds.clear();
        self.lay_land();
        let head = self.head.at;
        let mut sums: BTreeMap<usize, (f32, Place, f32)> = BTreeMap::new();
        let mut add = |sound: usize, at: Place, much: f32, pitch: f32| {
            let near = (much / apart(at, head).max(2.5).powi(2)).max(1e-9);
            let s = sums.entry(sound).or_default();
            s.0 += near;
            (0..3).for_each(|n| s.1[n] += at[n] * near);
            s.2 += pitch * near;
        };
        for key in &self.chosen {
            let m = &self.machines[key].is;
            if let (State::Running, Some(bed)) = (m.state, self.book.kinds[m.kind].bed) {
                add(bed, m.at, 1.0, m.tune());
            }
        }
        let (e, n) = square(head, 64.0);
        for east in e - 1..=e + 1 {
            for north in n - 1..=n + 1 {
                for (at, metres) in self.belts.get(&(east, north)).into_iter().flatten() {
                    if apart(*at, head) < 24.0 {
                        add(self.own.belt, *at, metres / 8.0, 1.0);
                    }
                }
            }
        }
        self.pipes.iter().for_each(|at| add(self.own.pipe, *at, 0.25, 1.0));
        for (sound, (near, places, pitch)) in sums {
            let at = places.map(|p| p / near);
            // As loud as all of them where they stand: the mixer takes the distance off again.
            let alone = 1.0 / apart(at, head).max(2.5).powi(2);
            let gain = (near / alone).sqrt().min(3.0);
            self.beds.push(Bed { sound, at: Some(at), gain, pitch: pitch / near, size: 1.0 });
        }

        // Everything that runs beyond, heard as one.
        let (mut loud, mut from) = (0.0, [0.0; 3]);
        for (count, places) in self.tiles.values() {
            let at = places.map(|p| (p / f64::from(*count)) as f32);
            let away = apart(at, head).max(30.0);
            let part = (*count as f32) * (30.0 / away).powi(2);
            if away < 400.0 {
                loud += part;
                (0..3).for_each(|n| from[n] += at[n] * part);
            }
        }
        if loud > 0.0 {
            let at = from.map(|f| f / loud);
            // Its place gives only the direction.
            let away = apart(at, head).max(1.0);
            let near = std::array::from_fn(|n| head[n] + (at[n] - head[n]) * (2.0 / away).min(1.0));
            let gain = (loud / 40.0).sqrt().min(1.0);
            self.beds.push(Bed { sound: self.own.murmur, at: Some(near), gain, pitch: 1.0, size: 1.0 });
        }

        if let Some(at) = self.air.water {
            self.beds.push(Bed { sound: self.own.water, at: Some(at), gain: 1.0, pitch: 1.0, size: self.scale });
        }
    }

    /// What the land itself sounds like: first in the list, because it must never be cut off.
    fn lay_land(&mut self) {
        let open = match self.air.room {
            _ if INSIDE.contains(&self.land) => 1.0,
            Room::Open => 1.0,
            Room::Hall => 0.15,
            Room::Cave => 0.0,
        };
        if self.air.room == Room::Cave {
            self.beds.push(Bed { sound: self.own.cave, at: None, gain: 1.0, pitch: 1.0, size: 1.0 });
        }
        // On the ground around the player, or on the roof above.
        let falls = match self.air.room {
            Room::Open => [1.0, 0.0],
            Room::Hall => [0.12, 1.0],
            Room::Cave => [0.0, 0.0],
        };
        // While snow lies, what falls turns to snow, which makes no sound: the same share that is drawn as flakes.
        let turned = ((self.snow - 0.1) / 0.4).clamp(0.0, 1.0);
        let wet = 1.0 - turned * turned * (3.0 - 2.0 * turned);
        for (sound, much) in [self.own.rain, self.own.rain_roof].into_iter().zip(falls) {
            // Twice the drops are half as loud again; hard rain also falls in bigger drops, which sound lower.
            let gain = much * wet * self.rain.sqrt();
            if gain > 0.01 {
                self.beds.push(Bed { sound, at: None, gain, pitch: 1.1 - 0.2 * self.rain, size: 1.0 });
            }
        }
        let breath = 0.75 + 0.25 * (self.now * 0.21).sin() as f32 * (self.now * 0.083).cos() as f32;
        let Some(land) = self.book.lands.get(self.land) else { return };
        for (sound, gain, by) in &land.beds {
            let windy = by.iter().any(|b| matches!(b, By::Wind));
            let gain = gain * self.air.share(by, self.rain, self.snow) * open * if windy { breath } else { 1.0 };
            if gain > 0.01 {
                let pitch = if windy { 0.9 + 0.2 * self.air.wind } else { 1.0 };
                self.beds.push(Bed { sound: *sound, at: None, gain, pitch, size: 1.0 });
            }
        }
    }

    /// Birds, falling stones, drops in a cave.
    fn surprises(&mut self, passed: f64) {
        if self.air.room == Room::Cave && self.now >= self.next_drip {
            self.next_drip = self.now + f64::from(self.dice.between(1.5, 7.0));
            let (away, gain) = (self.dice.between(8.0, 30.0), self.dice.between(0.4, 1.0));
            self.call(self.own.drip, away, 6.0, gain);
        }
        let book = Arc::clone(&self.book);
        let Some(land) =
            book.lands.get(self.land).filter(|_| self.air.room == Room::Open || INSIDE.contains(&self.land))
        else {
            return;
        };
        for c in &land.calls {
            let chance = c.a_minute * self.air.share(&c.by, self.rain, self.snow) * (passed / 60.0) as f32;
            // Asked with a finer die than `share`, for these chances are tiny.
            if ((self.dice.next() >> 11) as f64 / (1u64 << 53) as f64) < f64::from(chance) {
                let (away, gain) = (self.dice.between(c.near, c.far), self.dice.between(0.6, 1.0));
                self.call(c.sound, away, c.high, gain);
            }
        }
    }

    /// Somewhere around the player, in metres of the land.
    fn call(&mut self, sound: usize, away: f32, high: f32, gain: f32) {
        let turn = self.dice.between(0.0, std::f32::consts::TAU);
        let ([x, y, z], scale) = (self.head.at, self.scale);
        let (away, high) = (away * scale, high * scale);
        self.happen_as(sound, Some([x + away * turn.sin(), y + high, z + away * turn.cos()]), gain, scale);
    }
}
