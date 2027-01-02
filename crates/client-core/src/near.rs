//! Machines at work, goods on belts and liquids in pipes around a place, in flat tables that an engine can
//! hand on as they are.

use crate::layout::c_structs;
use crate::view::View;
use ff_api::{Box3, EntityId, SiteId};
use ff_base::Pos;
use ff_building::Shape;
use ff_content::{Content, TransportKind};
use ff_factory::{Factory, Seen};
use std::collections::BTreeMap;

/// Side of the squares in which things are looked up.
const CELL_MM: i32 = 16_000;

/// Everything around a place, all of it at the same tick. Machines and belts are in rising
/// order of site and entity.
#[derive(Clone, Default, Debug)]
pub struct Near {
    pub tick: u64,
    /// The way to the next tick, 0 to 1.
    pub part: f32,
    /// So many sites stand still because their copy isn't at this tick, for example while
    /// it is sent again. What belongs to them is drawn as it was.
    pub waiting: u32,
    pub machines: Vec<NearMachine>,
    /// How fast a player lets each of `machines` work, in percent.
    pub speeds: Vec<u32>,
    pub stores: Vec<NearStore>,
    pub belts: Vec<NearBelt>,
    pub goods: Vec<NearGood>,
    pub pipes: Vec<NearPipe>,
}

c_structs! {
    LAYOUT

    // These are the structs of `ff_client.h`, so that nothing has to be copied.

    #[derive(Clone, Copy, PartialEq, Debug)]
    pub struct NearMachine {
        pub entity: u32,
        /// `ff_factory::State` as a number.
        pub state: u32,
        /// 0 to 1000, -1 when it isn't working.
        pub progress: i32,
        /// 0 to 100.
        pub power: u32,
        /// -1 for none.
        pub recipe: i32,
        /// Its part of `stores`.
        pub first_store: u32,
        pub store_count: u32,
    }

    #[derive(Clone, Copy, PartialEq, Debug)]
    pub struct NearStore {
        pub port: u32,
        pub item: i32,
        pub amount: u32,
        /// 0 when it depends on what else is inside.
        pub most: u32,
    }

    #[derive(Clone, Copy, PartialEq, Debug)]
    pub struct NearBelt {
        pub entity: u32,
        /// Its part of `goods`.
        pub first_good: u32,
        pub good_count: u32,
        /// Metres.
        pub length: f32,
    }

    /// See `ff_factory::PipeView`.
    #[derive(Clone, Copy, PartialEq, Debug)]
    pub struct NearPipe {
        pub entity: u32,
        pub network: u32,
        /// -1 for none.
        pub liquid: i32,
        pub litres: u32,
    }

    /// Lies `along + (along_next - along) * part` metres behind the start of its belt.
    #[derive(Clone, Copy, PartialEq, Debug)]
    pub struct NearGood {
        pub item: i32,
        pub along: f32,
        pub along_next: f32,
    }
}

/// A signal rope of the own team.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Roped {
    pub from: EntityId,
    pub to: EntityId,
    /// Which of the ropes to `to`, from 0.
    pub nth: u32,
    pub on: bool,
}

#[derive(Clone, Copy)]
struct Entry {
    site: SiteId,
    entity: EntityId,
    bounds: Box3,
    /// Of a belt, in metres.
    length: f32,
}

/// Where the parts of factories are.
#[derive(Default)]
pub struct Index {
    cells: BTreeMap<(i32, i32), Vec<Entry>>,
}

/// Around all of something built, and the length of a belt. `None` for what isn't drawn
/// with the factory: walls, shafts.
fn entry(content: &Content, site: SiteId, entity: EntityId, shape: &Shape) -> Option<Entry> {
    let (bounds, length) = match shape {
        Shape::Block { kind, pos, turn } => {
            let size = match kind {
                ff_api::BuildKind::Machine { id } => content.machine(*id)?.size,
                ff_api::BuildKind::Junction { id } => content.transport(*id)?.size,
                ff_api::BuildKind::Structure { .. } | ff_api::BuildKind::Vehicle { .. } => return None,
            };
            (Box3::standing(*pos, size, *turn), 0.0)
        }
        Shape::Line { kind, points, .. } => {
            if !matches!(
                content.transport(*kind)?.kind,
                TransportKind::Belt | TransportKind::Lift | TransportKind::Pipe
            ) {
                return None;
            }
            let length = |w: &[Pos]| {
                let d = [w[1].x - w[0].x, w[1].y - w[0].y, w[1].z - w[0].z].map(f64::from);
                d.iter().map(|v| v * v).sum::<f64>().sqrt()
            };
            (around(points)?, (points.windows(2).map(length).sum::<f64>() / 1000.0) as f32)
        }
    };
    Some(Entry { site, entity, bounds, length })
}

pub fn around(points: &[Pos]) -> Option<Box3> {
    let first = *points.first()?;
    Some(points.iter().fold(Box3 { low: first, high: first }, |b, p| Box3 {
        low: Pos::new(b.low.x.min(p.x), b.low.y.min(p.y), b.low.z.min(p.z)),
        high: Pos::new(b.high.x.max(p.x), b.high.y.max(p.y), b.high.z.max(p.z)),
    }))
}

fn cells(b: &Box3) -> impl Iterator<Item = (i32, i32)> {
    let side = |low: i32, high: i32| low.div_euclid(CELL_MM)..=high.div_euclid(CELL_MM);
    let z = side(b.low.z, b.high.z);
    side(b.low.x, b.high.x).flat_map(move |x| z.clone().map(move |z| (x, z)))
}

impl Index {
    pub fn add(&mut self, content: &Content, site: SiteId, entity: EntityId, shape: &Shape) {
        if let Some(entry) = entry(content, site, entity, shape) {
            cells(&entry.bounds).for_each(|c| self.cells.entry(c).or_default().push(entry));
        }
    }

    pub fn remove(&mut self, content: &Content, entity: EntityId, shape: &Shape) {
        let Some(entry) = entry(content, SiteId(0), entity, shape) else { return };
        for cell in cells(&entry.bounds) {
            if let Some(there) = self.cells.get_mut(&cell) {
                there.retain(|e| e.entity != entity);
                if there.is_empty() {
                    self.cells.remove(&cell);
                }
            }
        }
    }

    /// Everything that reaches into a ball, sorted by site and entity.
    fn within(&self, middle: [f64; 3], radius: f64) -> Vec<Entry> {
        let gap = |v: f64, low: i32, high: i32| (f64::from(low) - v).max(v - f64::from(high)).max(0.0);
        let near = |b: &Box3| {
            let [x, y, z] = middle;
            let d = [gap(x, b.low.x, b.high.x), gap(y, b.low.y, b.high.y), gap(z, b.low.z, b.high.z)];
            d.iter().map(|v| v * v).sum::<f64>() <= radius * radius
        };
        let cell = |v: f64| (v as i32).div_euclid(CELL_MM);
        let mut found: Vec<Entry> = vec![];
        let (west, east) = (cell(middle[0] - radius), cell(middle[0] + radius));
        let (south, north) = (cell(middle[2] - radius), cell(middle[2] + radius));
        // Goes through the columns that hold something, so a huge radius costs nothing.
        let mut at = (west, south);
        while let Some((&(x, z), there)) = self.cells.range(at..).next().filter(|((x, _), _)| *x <= east) {
            if z < south {
                at = (x, south);
            } else if z > north {
                at = (x + 1, south);
            } else {
                found.extend(there.iter().filter(|e| near(&e.bounds)));
                at = (x, z + 1);
            }
        }
        found.sort_unstable_by_key(|e| (e.site, e.entity));
        found.dedup_by_key(|e| (e.site, e.entity));
        found
    }
}

/// The ropes that lead to something of the own team within a ball. What rivals build they see only from outside, and
/// no rope of it: ropes are part of the state of a site, which the server sends to its team only.
pub fn ropes<'a>(
    view: &View,
    factory: impl Fn(SiteId) -> Option<(&'a Factory, u64)>,
    middle: [f64; 3],
    radius: f64,
) -> Vec<Roped> {
    let mut out = vec![];
    if !(radius >= 0.0 && middle.iter().all(|v| v.is_finite())) {
        return out;
    }
    for list in view.index.within(middle, radius).chunk_by(|a, b| a.site == b.site) {
        let Some((factory, _)) = factory(list[0].site) else { continue };
        for to in list.iter().map(|e| e.entity) {
            if view.building.get(to).is_none_or(|b| b.team != view.team) {
                continue;
            }
            let each = factory.inputs(to).zip(0..);
            out.extend(each.map(|((from, on), nth)| Roped { from, to, nth, on }));
        }
    }
    out
}

/// `factory` gives the copy of a site and its tick.
pub fn near<'a>(
    view: &View,
    moment: (u64, f32),
    factory: impl Fn(SiteId) -> Option<(&'a Factory, u64)>,
    middle: [f64; 3],
    radius: f64,
) -> Near {
    gather(view, moment, factory, middle, radius, true)
}

/// Only the machines, however far away: what a sign on a machine needs. Belts and pipes, which
/// are most of a large factory, are left out, and so is their cost.
pub fn machines<'a>(
    view: &View,
    moment: (u64, f32),
    factory: impl Fn(SiteId) -> Option<(&'a Factory, u64)>,
    middle: [f64; 3],
) -> Near {
    gather(view, moment, factory, middle, 1e12, false)
}

fn gather<'a>(
    view: &View,
    (tick, part): (u64, f32),
    factory: impl Fn(SiteId) -> Option<(&'a Factory, u64)>,
    middle: [f64; 3],
    radius: f64,
    lines: bool,
) -> Near {
    let mut out = Near { tick, part, ..Near::default() };
    // Also refuses what is no number.
    if !(radius >= 0.0 && middle.iter().all(|v| v.is_finite())) {
        return out;
    }
    let found = view.index.within(middle, radius);
    for list in found.chunk_by(|a, b| a.site == b.site) {
        let site = list[0].site;
        let Some((factory, at)) = factory(site) else { continue };
        let moves = at == tick;
        out.waiting += u32::from(!moves);
        // A belt or pipe is an entry with a length.
        let wanted = list.iter().filter(|e| lines || e.length == 0.0);
        let wanted: Vec<_> = wanted.collect();
        factory.look(&view.content, site, wanted.iter().map(|e| e.entity), |i, seen| match seen {
            Seen::Machine(m) => {
                let first = out.stores.len();
                m.stores(|s| {
                    let (port, item) = (s.port.into(), s.item.0.into());
                    out.stores.push(NearStore { port, item, amount: s.amount, most: s.most });
                });
                out.speeds.push(m.speed.into());
                out.machines.push(NearMachine {
                    entity: wanted[i].entity.0,
                    state: m.state as u32,
                    progress: m.progress.map_or(-1, i32::from),
                    power: m.power_pct.into(),
                    recipe: m.recipe.map_or(-1, |r| r.0.into()),
                    first_store: first as u32,
                    store_count: (out.stores.len() - first) as u32,
                });
            }
            Seen::Pipe(p) => out.pipes.push(NearPipe {
                entity: wanted[i].entity.0,
                network: p.network.0,
                liquid: p.liquid.map_or(-1, |i| i.0.into()),
                litres: p.litres,
            }),
            Seen::Belt(goods) => {
                let (first, length) = (out.goods.len(), wanted[i].length);
                let metres = length / goods.travel.max(1) as f32;
                // At the very end the sum must be exact, whatever the division did.
                let along = |ticks: u32| if ticks >= goods.travel { length } else { ticks as f32 * metres };
                out.goods.extend(goods.each().map(|(item, now, next)| NearGood {
                    item: item.0.into(),
                    along: along(now),
                    along_next: along(if moves { next } else { now }),
                }));
                let good_count = (out.goods.len() - first) as u32;
                out.belts.push(NearBelt { entity: wanted[i].entity.0, first_good: first as u32, good_count, length });
            }
        });
    }
    out
}
