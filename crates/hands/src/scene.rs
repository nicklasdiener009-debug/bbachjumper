use ff_api::{Box3, BuildKind, EntityId, Ground, PortRef};
use ff_base::Pos;
use ff_content::{Content, Flow, Port, PortKind, TransportId};
use std::collections::{BTreeMap, BTreeSet};

/// Side of the squares in which things are looked up.
const CELL: i32 = 8000;
/// A line is as thick as this when pointing at it.
const LINE_MM: f64 = 500.0;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum What {
    Block { kind: BuildKind, pos: Pos, turn: u8 },
    Line { kind: TransportId, from: PortRef, to: PortRef, points: Vec<Pos> },
}

/// Something built, as the hands see it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Thing {
    pub what: What,
    /// Around all of it.
    pub bounds: Box3,
    /// Ports in world places.
    pub ports: Vec<Port>,
}

/// A port that a line could go to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Socket {
    pub port: PortRef,
    pub kind: PortKind,
    pub flow: Flow,
    pub pos: Pos,
    pub out: Pos,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hit {
    /// Where the look ends, in millimetres.
    pub point: [f64; 3],
    /// The side that was hit, as a unit step; up for the land.
    pub side: Pos,
    pub entity: Option<EntityId>,
    pub distance: f64,
}

/// Everything built nearby, ready to be pointed at. Filled from what the client core shows.
#[derive(Default)]
pub struct Scene {
    things: BTreeMap<EntityId, Thing>,
    cells: BTreeMap<(i32, i32), BTreeSet<EntityId>>,
    used: BTreeSet<PortRef>,
}

/// Size and ports of a kind of block; `None` for an id that doesn't exist.
pub fn body_of<'a>(content: &'a Content, kind: &BuildKind) -> Option<(Pos, &'a [Port])> {
    match kind {
        BuildKind::Machine { id } => content.machine(*id).map(|m| (m.size, m.ports.as_slice())),
        BuildKind::Junction { id } | BuildKind::Vehicle { id } => {
            content.transport(*id).map(|t| (t.size, t.ports.as_slice()))
        }
        BuildKind::Structure { id } => content.structure(*id).map(|s| (s.size, [].as_slice())),
    }
}

pub fn size_of(content: &Content, kind: &BuildKind) -> Option<Pos> {
    body_of(content, kind).map(|(size, _)| size)
}

pub(crate) fn mm(p: [f64; 3]) -> Pos {
    Pos::new(p[0].round() as i32, p[1].round() as i32, p[2].round() as i32)
}

pub(crate) fn real(p: Pos) -> [f64; 3] {
    [f64::from(p.x), f64::from(p.y), f64::from(p.z)]
}

impl Scene {
    pub fn add(&mut self, content: &Content, entity: EntityId, what: What) {
        self.remove(entity);
        let (bounds, ports) = match &what {
            What::Block { kind, pos, turn } => {
                let Some((size, ports)) = body_of(content, kind) else { return };
                let ports = ports
                    .iter()
                    .map(|p| Port { pos: pos.plus(p.pos.quarter_turns(*turn)), out: p.out.quarter_turns(*turn), ..*p })
                    .collect();
                (Box3::standing(*pos, size, *turn), ports)
            }
            What::Line { from, to, points, .. } => {
                let Some(first) = points.first() else { return };
                let (mut low, mut high) = (*first, *first);
                for p in points {
                    low = Pos::new(low.x.min(p.x), low.y.min(p.y), low.z.min(p.z));
                    high = Pos::new(high.x.max(p.x), high.y.max(p.y), high.z.max(p.z));
                }
                let edge = LINE_MM as i32;
                self.used.extend([*from, *to]);
                let bounds =
                    Box3 { low: low.plus(Pos::new(-edge, -edge, -edge)), high: high.plus(Pos::new(edge, edge, edge)) };
                (bounds, vec![])
            }
        };
        for cell in cells(&bounds) {
            self.cells.entry(cell).or_default().insert(entity);
        }
        self.things.insert(entity, Thing { what, bounds, ports });
    }

    pub fn remove(&mut self, entity: EntityId) {
        let Some(thing) = self.things.remove(&entity) else { return };
        if let What::Line { from, to, .. } = &thing.what {
            self.used.remove(from);
            self.used.remove(to);
        }
        for cell in cells(&thing.bounds) {
            if let Some(there) = self.cells.get_mut(&cell) {
                there.remove(&entity);
                if there.is_empty() {
                    self.cells.remove(&cell);
                }
            }
        }
    }

    pub fn get(&self, entity: EntityId) -> Option<&Thing> {
        self.things.get(&entity)
    }

    pub fn len(&self) -> usize {
        self.things.len()
    }

    pub fn is_empty(&self) -> bool {
        self.things.is_empty()
    }

    /// Everything whose squares touch `area`.
    pub fn near(&self, area: &Box3) -> BTreeSet<EntityId> {
        cells(area).filter_map(|c| self.cells.get(&c)).flatten().copied().collect()
    }

    /// No line hangs on this port.
    pub(crate) fn is_free(&self, port: PortRef) -> bool {
        !self.used.contains(&port)
    }

    /// Free ports of one kind in `area`.
    pub fn sockets(&self, area: &Box3, kind: PortKind) -> Vec<Socket> {
        let mut found = vec![];
        for entity in self.near(area) {
            for (i, p) in self.things[&entity].ports.iter().enumerate() {
                let port = PortRef { entity, port: i as u8 };
                if p.kind == kind && !self.used.contains(&port) {
                    found.push(Socket { port, kind, flow: p.flow, pos: p.pos, out: p.out });
                }
            }
        }
        found
    }

    /// The first thing or piece of land on a look from `eye` along `way` (length 1).
    pub fn aim(&self, ground: &dyn Ground, eye: [f64; 3], way: [f64; 3], reach: f64) -> Option<Hit> {
        self.aim_at(ground, eye, way, reach, &|_, _| false)
    }

    /// The same, but it looks through what `skips` says.
    pub(crate) fn aim_at(
        &self,
        ground: &dyn Ground,
        eye: [f64; 3],
        way: [f64; 3],
        reach: f64,
        skips: &dyn Fn(EntityId, &Thing) -> bool,
    ) -> Option<Hit> {
        let end: [f64; 3] = std::array::from_fn(|i| eye[i] + way[i] * reach);
        let area = Box3 {
            low: mm(std::array::from_fn(|i| eye[i].min(end[i]))),
            high: mm(std::array::from_fn(|i| eye[i].max(end[i]))),
        };
        let mut best = land(ground, eye, way, reach);
        for entity in self.near(&area) {
            let thing = &self.things[&entity];
            if skips(entity, thing) {
                continue;
            }
            let found = match &thing.what {
                What::Block { .. } => enter(&thing.bounds, eye, way),
                What::Line { .. } if !passes(&thing.bounds, eye, way) => None,
                What::Line { points, .. } => points
                    .windows(2)
                    .filter_map(|w| along(real(w[0]), real(w[1]), eye, way))
                    .min_by(f64::total_cmp)
                    .map(|d| (d, Pos::new(0, 1, 0))),
            };
            if let Some((distance, side)) = found {
                if distance <= reach && best.is_none_or(|b| distance < b.distance) {
                    let point = std::array::from_fn(|i| eye[i] + way[i] * distance);
                    best = Some(Hit { point, side, entity: Some(entity), distance });
                }
            }
        }
        best
    }
}

fn cells(b: &Box3) -> impl Iterator<Item = (i32, i32)> {
    let (x0, x1) = (b.low.x.div_euclid(CELL), b.high.x.div_euclid(CELL));
    let (z0, z1) = (b.low.z.div_euclid(CELL), b.high.z.div_euclid(CELL));
    (x0..=x1).flat_map(move |x| (z0..=z1).map(move |z| (x, z)))
}

fn land(ground: &dyn Ground, eye: [f64; 3], way: [f64; 3], reach: f64) -> Option<Hit> {
    let at = |d: f64| mm(std::array::from_fn(|i| eye[i] + way[i] * d));
    let below = |d: f64| {
        let p = at(d);
        ground.inside(p.x, p.z) && p.y <= ground.bearing(p)
    };
    let mut far = 0.0;
    while far < reach {
        let next = (far + 100.0f64).min(reach);
        if below(next) {
            let (mut a, mut b) = (far, next);
            for _ in 0..8 {
                let middle = (a + b) / 2.0;
                if below(middle) {
                    b = middle;
                } else {
                    a = middle;
                }
            }
            let point = std::array::from_fn(|i| eye[i] + way[i] * b);
            return Some(Hit { point, side: Pos::new(0, 1, 0), entity: None, distance: b });
        }
        far = next;
    }
    None
}

/// Where a look goes into a box, through which side, and where it comes out.
fn through(b: &Box3, eye: [f64; 3], way: [f64; 3]) -> Option<(f64, Pos, f64)> {
    let (low, high) = (real(b.low), real(b.high));
    let (mut start, mut end, mut side) = (f64::NEG_INFINITY, f64::INFINITY, Pos::default());
    for i in 0..3 {
        if way[i].abs() < 1e-9 {
            if eye[i] < low[i] || eye[i] > high[i] {
                return None;
            }
            continue;
        }
        let (a, b) = ((low[i] - eye[i]) / way[i], (high[i] - eye[i]) / way[i]);
        if a.min(b) > start {
            start = a.min(b);
            let sign = if way[i] > 0.0 { -1 } else { 1 };
            side = [Pos::new(sign, 0, 0), Pos::new(0, sign, 0), Pos::new(0, 0, sign)][i];
        }
        end = end.min(a.max(b));
    }
    (start <= end && end >= 0.0).then_some((start, side, end))
}

/// Where a look enters a box and through which side. A box around the eye counts as missed,
/// so nobody is stuck pointing at what they stand in.
fn enter(b: &Box3, eye: [f64; 3], way: [f64; 3]) -> Option<(f64, Pos)> {
    through(b, eye, way).filter(|t| t.0 >= 0.0).map(|t| (t.0, t.1))
}

/// The box around a line may well hold the eye: under a climbing belt, for example.
fn passes(b: &Box3, eye: [f64; 3], way: [f64; 3]) -> bool {
    through(b, eye, way).is_some()
}

/// Where a look passes a stretch of line closely enough.
fn along(a: [f64; 3], b: [f64; 3], eye: [f64; 3], way: [f64; 3]) -> Option<f64> {
    let d: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
    let w: [f64; 3] = std::array::from_fn(|i| a[i] - eye[i]);
    let dot = |p: [f64; 3], q: [f64; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
    let (dd, dw, wd, ww) = (dot(d, d), dot(d, way), dot(w, d), dot(w, way));
    let open = dd - dw * dw;
    let part = if open.abs() < 1e-6 { 0.0 } else { (dw * ww - wd) / open }.clamp(0.0, 1.0);
    let far = ww + part * dw;
    if far < 0.0 {
        return None;
    }
    let gap: [f64; 3] = std::array::from_fn(|i| w[i] + d[i] * part - way[i] * far);
    (dot(gap, gap) <= LINE_MM * LINE_MM).then_some(far)
}
