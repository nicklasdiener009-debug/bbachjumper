//! How much of the sky every place around the eye sees, and how much sunlight comes back to it from what stands
//! there: the light of the picture where the sun itself doesn't reach. An engine gives its sky light and its sun
//! this shade instead of following light through the world anew for every picture.
//!
//! The space around the eye is a box of cells. Light goes through it once for each of a few directions, slice after
//! slice, and what stands in a cell takes its part away and sends back what the sun gives it. So a room is as dark
//! as its door is small, and it is dark under a crown, without anybody having said so.

/// Cells of a box to the east and to the north, and up.
pub const WIDE: usize = 96;
pub const HIGH: usize = 40;
const LAYER: usize = WIDE * WIDE;
/// Of one box.
pub const CELLS: usize = LAYER * HIGH;

/// Directions to look into: so many around the compass, at each of these heights (as a sine). More of them near the
/// horizon, because that is where light comes through doors.
const AROUND: usize = 6;
const AROUND_LOW: usize = 2 * AROUND;
const LOW: f32 = 0.26;
const STEEP: f32 = 0.77;
const DOWN: f32 = -0.57;

/// What stands in a box of cells.
pub struct Room {
    /// The corner in the south-west, below; metres.
    low: [f32; 3],
    cell: f32,
    /// The share of the light that a cell stops, by whether it comes from east or west, above or below, north or south.
    stops: Vec<[f32; 3]>,
}

/// For each cell in a texture's order (east, then north, then up): the way that the light comes from (east, up and
/// north; 128 is none), and how much of it there is.
pub struct Lit {
    /// 255 in the last number: as much as under the open sky.
    pub sky: Vec<[u8; 4]>,
    /// Sunlight that came back once. 255: all around lies in full sun.
    pub back: Vec<[u8; 4]>,
}

impl Room {
    pub fn new(low: [f32; 3], cell: f32) -> Self {
        Self { low, cell, stops: vec![[0.0; 3]; CELLS] }
    }

    fn at(x: usize, y: usize, z: usize) -> usize {
        y * LAYER + z * WIDE + x
    }

    /// The middle of a cell on one axis.
    fn middle(&self, axis: usize, i: usize) -> f32 {
        self.low[axis] + (i as f32 + 0.5) * self.cell
    }

    /// The cells that something from `low` to `high` reaches into, on one axis, and how much of each it takes.
    fn shares(&self, axis: usize, low: f32, high: f32) -> impl Iterator<Item = (usize, f32)> {
        let many = if axis == 1 { HIGH } else { WIDE };
        let (from, to) = ((low - self.low[axis]) / self.cell, (high - self.low[axis]) / self.cell);
        let first = from.floor().clamp(0.0, many as f32) as usize;
        let end = to.ceil().clamp(0.0, many as f32) as usize;
        (first..end).map(move |i| (i, (to.min(i as f32 + 1.0) - from.max(i as f32)).clamp(0.0, 1.0)))
    }

    /// The land, by its height at a place.
    pub fn ground(&mut self, height: impl Fn(f32, f32) -> f32) {
        for z in 0..WIDE {
            for x in 0..WIDE {
                let up = (height(self.middle(0, x), self.middle(2, z)) - self.low[1]) / self.cell;
                for y in 0..(up.ceil().clamp(0.0, HIGH as f32) as usize) {
                    let part = (up - y as f32).min(1.0);
                    self.stops[Self::at(x, y, z)] = [part, 1.0, part];
                }
            }
        }
    }

    /// A hollow in the land, such as the hall of a mine. After `ground` and before what stands in it.
    pub fn hollow(&mut self, hollow: impl Fn([f32; 3], [f32; 3]) -> bool) {
        for i in 0..CELLS {
            if self.stops[i][0] > 0.0 {
                let low = [i % WIDE, i / LAYER, i / WIDE % WIDE].map(|n| n as f32 * self.cell);
                let low = [0, 1, 2].map(|a| self.low[a] + low[a]);
                if hollow(low, low.map(|v| v + self.cell)) {
                    self.stops[i] = [0.0; 3];
                }
            }
        }
    }

    /// Something solid, upright and unturned. A wall thinner than a cell still stops what goes through it.
    pub fn block(&mut self, low: [f32; 3], high: [f32; 3]) {
        for (y, up) in self.shares(1, low[1], high[1]) {
            for (z, north) in self.shares(2, low[2], high[2]) {
                for (x, east) in self.shares(0, low[0], high[0]) {
                    let here = &mut self.stops[Self::at(x, y, z)];
                    for (stops, more) in here.iter_mut().zip([up * north, east * north, east * up]) {
                        *stops = 1.0 - (1.0 - *stops) * (1.0 - more);
                    }
                }
            }
        }
    }

    /// The crown of a tree, from `from` to `to` metres above its foot and `wide` metres to each side. `thick`: the
    /// share of the light that a metre of it stops. `pointed` for a fir.
    pub fn crown(&mut self, foot: [f32; 3], [from, to]: [f32; 2], wide: f32, thick: f32, pointed: bool) {
        let bottom = foot[1] + from;
        for (y, up) in self.shares(1, bottom, foot[1] + to) {
            let part = ((self.middle(1, y) - bottom) / (to - from)).clamp(0.0, 1.0);
            let half = if pointed { 1.0 - part } else { (1.0 - (2.0 * part - 1.0).powi(2)).max(0.0).sqrt() } * wide;
            // As much wood and leaf as a circle has, in a square.
            let half = half * 0.89;
            for (z, north) in self.shares(2, foot[2] - half, foot[2] + half) {
                for (x, east) in self.shares(0, foot[0] - half, foot[0] + half) {
                    let more = 1.0 - (-thick * self.cell * up * north * east).exp();
                    for stops in &mut self.stops[Self::at(x, y, z)] {
                        *stops = 1.0 - (1.0 - *stops) * (1.0 - more);
                    }
                }
            }
        }
    }

    /// Lets the light through. `sun`: the direction to it, east, up and north, of length 1.
    pub fn light(&self, sun: [f32; 3]) -> Lit {
        let dark = vec![0.0; CELLS];
        let mut sunny = vec![0.0; CELLS];
        if sun[1] > 0.0 {
            self.sweep(sun, &dark, 1.0, &mut |i, light| sunny[i] = light);
            // What lies flat gets less from a low sun; what stands upright makes up for some of it.
            let share = sun[1].max(0.35);
            sunny.iter_mut().for_each(|s| *s *= share);
        }
        let mut sky = Sum::new();
        let mut back = Sum::new();
        for way in ways() {
            let up = way[1] > 0.0;
            // Half of all directions look up, the other half down.
            let share = if up { 0.5 / (AROUND_LOW + AROUND + 1) as f32 } else { 0.5 / (AROUND + 1) as f32 };
            if up {
                self.sweep(way, &dark, 1.0, &mut |i, light| sky.add(i, way, light * 2.0 * share));
            }
            self.sweep(way, &sunny, 0.0, &mut |i, light| back.add(i, way, light * share));
        }
        self.spread(&mut sky);
        self.spread(&mut back);
        Lit { sky: sky.bytes(), back: back.bytes() }
    }

    /// Follows the light that comes from `way`: `outside` from beyond the box, and `sends` from what stands in each
    /// cell. Tells of each cell what arrives there.
    fn sweep(&self, way: [f32; 3], sends: &[f32], outside: f32, tell: &mut dyn FnMut(usize, f32)) {
        let main = (0..3).max_by(|&a, &b| way[a].abs().total_cmp(&way[b].abs())).unwrap_or(1);
        // The two others, the one that lies closer together in memory first.
        let (inner, outer) = [(2, 1), (0, 2), (0, 1)][main];
        let many = |axis: usize| if axis == 1 { HIGH } else { WIDE };
        let step = |axis: usize| [1, LAYER, WIDE][axis];
        let (n, rows, slices) = (many(inner), many(outer), many(main));
        let lean = [way[inner], way[outer]].map(|w| w / way[main].abs());
        // Light needs several slices to get past what it meets at a slant. In all of them together a full cell stops
        // all but a fiftieth.
        let aside = lean.map(|l| 1.0 - 0.02_f32.powf(l.abs()));
        // From the next slice towards the light: between which cells, and how near to the second.
        let between = |lean: f32| (lean.floor(), lean - lean.floor());
        let ((right, part), (down, low)) = (between(lean[0]), between(lean[1]));
        let (right, down) = (right as isize, down as isize);
        // With a rim, so that every look goes somewhere.
        let wide = n + 4;
        let place = |row: usize, i: usize| (row + 2) * wide + i + 2;
        let mut last = vec![outside; (rows + 4) * wide];
        let mut next = last.clone();
        for slice in 0..slices {
            let slice = if way[main] > 0.0 { slices - 1 - slice } else { slice };
            for row in 0..rows {
                let from = (place(row, 0) as isize + down * wide as isize + right) as usize;
                let (a, b) = (&last[from..from + n + 1], &last[from + wide..from + wide + n + 1]);
                let first = slice * step(main) + row * step(outer);
                let out = &mut next[place(row, 0)..place(row, 0) + n];
                for (i, out) in out.iter_mut().enumerate() {
                    let near = a[i] + (a[i + 1] - a[i]) * part;
                    let far = b[i] + (b[i + 1] - b[i]) * part;
                    let light = near + (far - near) * low;
                    let cell = first + i * step(inner);
                    tell(cell, light);
                    let s = &self.stops[cell];
                    let through = (1.0 - s[main]) * (1.0 - s[inner] * aside[0]) * (1.0 - s[outer] * aside[1]);
                    *out = light * through + sends[cell] * (1.0 - through);
                }
            }
            std::mem::swap(&mut last, &mut next);
        }
    }

    /// Cells inside of something get what their free neighbours have: what is drawn reads between cells, and
    /// would otherwise be darker near every wall.
    fn spread(&self, light: &mut Sum) {
        let full = |i: usize| self.stops[i].iter().all(|s| *s > 0.9);
        let before = light.0.clone();
        for (i, to) in light.0.iter_mut().enumerate() {
            if !full(i) {
                continue;
            }
            let (x, y, z) = (i % WIDE, i / LAYER, i / WIDE % WIDE);
            let beside = [
                (x > 0).then(|| i - 1),
                (x + 1 < WIDE).then(|| i + 1),
                (y > 0).then(|| i - LAYER),
                (y + 1 < HIGH).then(|| i + LAYER),
                (z > 0).then(|| i - WIDE),
                (z + 1 < WIDE).then(|| i + WIDE),
            ];
            let free = beside.into_iter().flatten().filter(|&b| !full(b));
            let (mut sum, mut found) = ([0.0; 4], 0.0);
            for b in free {
                sum.iter_mut().zip(before[b]).for_each(|(s, v)| *s += v);
                found += 1.0;
            }
            if found > 0.0 {
                *to = sum.map(|s| s / found);
            }
        }
    }
}

/// All directions, each of length 1.
fn ways() -> impl Iterator<Item = [f32; 3]> {
    let ring = |many: usize, up: f32, turned: f32| {
        (0..many).map(move |i| {
            let (east, north) = ((i as f32 + turned) * std::f32::consts::TAU / many as f32).sin_cos();
            let flat = (1.0 - up * up).sqrt();
            [east * flat, up, north * flat]
        })
    };
    let ends = [[0.0, 1.0, 0.0], [0.0, -1.0, 0.0]];
    ends.into_iter().chain(ring(AROUND_LOW, LOW, 0.25)).chain(ring(AROUND, STEEP, 0.75)).chain(ring(AROUND, DOWN, 0.5))
}

/// The light in every cell: the way it comes from, and how much.
struct Sum(Vec<[f32; 4]>);

impl Sum {
    fn new() -> Self {
        Self(vec![[0.0; 4]; CELLS])
    }

    fn add(&mut self, cell: usize, way: [f32; 3], light: f32) {
        let here = &mut self.0[cell];
        here[0] += way[0] * light;
        here[1] += way[1] * light;
        here[2] += way[2] * light;
        here[3] += light;
    }

    fn bytes(&self) -> Vec<[u8; 4]> {
        let side = |v: f32| (128.0 + v * 127.0).round() as u8;
        self.0.iter().map(|&[x, y, z, all]| [side(x), side(y), side(z), (all * 255.0).round() as u8]).collect()
    }
}
