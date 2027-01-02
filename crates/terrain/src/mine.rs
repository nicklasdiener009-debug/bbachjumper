//! The mines under the places where teams live: three levels of galleries below each other, a shaft down to them, and
//! veins that are richer the deeper they lie. The land above is as before; who is below stands on the floor of a level.
//!
//! A mine is as big as what is built in it: its measures are in steps of `Pos` at every scale of the land. Only where its
//! mouth comes up and how high the land is there follow the scale.
//!
//! Which veins lie on which level is balance data: `mine_vein_<level>_<resource>` is the purity in percent.

use crate::{Block, Blocks, Land, OrePlace, Pack, Spot};
use ff_api::{Box3, SiteId};
use ff_base::Pos;
use ff_content::{Content, Machine};

const M: i32 = 1000;
/// Sites of these kinds have a mine under them.
const HOMES: [&str; 2] = ["home", "start"];
/// The shaft comes up this far east and south of the middle of its site: still on the level ground there, and not
/// where a team builds first.
const MOUTH: (i32, i32) = (14 * M, 14 * M);
/// How far the floor of each level lies under the middle of the site.
const DEPTHS: [i32; 3] = [30 * M, 56 * M, 82 * M];
pub const LEVELS: u8 = DEPTHS.len() as u8;
/// From the floor of a level to its roof.
const ROOF: i32 = 22 * M;
/// A level reaches this far east and west, and north and south, of the middle.
const HALF: (i32, i32) = (30 * M, 22 * M);
/// The shaft, from the middle of the mine to the east, and half its width.
const SHAFT_X: i32 = -24 * M;
const SHAFT_HALF: i32 = 4 * M;
/// So near to the middle of the shaft a belt, shaft or pipe can begin to lead up or down, and the cage be ridden.
pub const SHAFT_REACH_MM: u64 = 8000;
/// Where the veins of a level lie, from the middle.
const VEINS: [(i32, i32); 6] =
    [(-20 * M, 14 * M), (0, 14 * M), (20 * M, 14 * M), (-20 * M, -14 * M), (0, -14 * M), (20 * M, -14 * M)];
/// The kinds of blocks of a mine, as the engine draws them.
const KINDS: [&str; 4] = ["stone", "crag", "timber", "floor"];
const STONE: u8 = 0;
const CRAG: u8 = 1;
const TIMBER: u8 = 2;
const FLOOR: u8 = 3;

/// One mine: where its middle lies, at the height of the land at its shaft.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mine {
    pub site: SiteId,
    pub middle: Pos,
}

impl Mine {
    /// The floor of a level, 1 the highest.
    pub fn floor_of(&self, level: u8) -> i32 {
        self.middle.y - DEPTHS[usize::from(level - 1)]
    }

    /// The middle of the shaft, at a height.
    pub fn shaft_at(&self, y: i32) -> Pos {
        Pos::new(self.middle.x + SHAFT_X, y, self.middle.z)
    }

    fn holds(&self, x: i32, z: i32) -> bool {
        (x - self.middle.x).abs() <= HALF.0 && (z - self.middle.z).abs() <= HALF.1
    }

    fn in_shaft(&self, x: i32, z: i32) -> bool {
        (x - self.middle.x - SHAFT_X).abs() <= SHAFT_HALF && (z - self.middle.z).abs() <= SHAFT_HALF
    }

    /// The level a place lies on; 0 above the mine or beside it.
    pub(crate) fn level(&self, at: Pos) -> u8 {
        if !self.holds(at.x, at.z) {
            return 0;
        }
        // From the floor of a level up to the floor of the one above, and a little under it.
        let band = |l: &u8| (self.floor_of(*l) - M..self.floor_of(*l) + DEPTHS[1] - DEPTHS[0] - M).contains(&at.y);
        (1..=LEVELS).find(band).unwrap_or(0)
    }

    pub(crate) fn hollow(&self, space: &Box3) -> bool {
        let (low, high) = (space.low, space.high);
        let level = (1..=LEVELS).any(|l| {
            let floor = self.floor_of(l);
            low.y >= floor - M && high.y <= floor + ROOF + M
        });
        let hall = level && self.holds(low.x, low.z) && self.holds(high.x, high.z);
        let shaft = self.in_shaft((low.x + high.x) / 2, (low.z + high.z) / 2) && low.y >= self.floor_of(LEVELS) - M;
        hall || shaft
    }
}

/// The mines of a land.
pub(crate) fn mines(pack: &Pack) -> Vec<Mine> {
    let home = |kind: u8| pack.site_kinds.get(usize::from(kind)).is_some_and(|k| HOMES.contains(&k.as_str()));
    (0u16..)
        .zip(&pack.sites)
        .filter(|(_, s)| home(s.kind))
        .map(|(i, s)| {
            let scale = pack.land.scale();
            let (x, z) = (s.x.saturating_add(MOUTH.0 * scale), s.z.saturating_sub(MOUTH.1 * scale));
            // As high as the land at its shaft.
            Mine { site: SiteId(i), middle: Pos::new(x.saturating_sub(SHAFT_X), pack.land.height(x, z), z) }
        })
        .collect()
}

/// The veins in the mines, level by level.
pub(crate) fn veins(content: &Content, mines: &[Mine]) -> Vec<OrePlace> {
    let mut of_level: Vec<Vec<_>> = vec![vec![]; usize::from(LEVELS)];
    for (level, list) in (1..).zip(&mut of_level) {
        let prefix = format!("mine_vein_{level}_");
        for (key, purity) in &content.balance {
            let resource = key.strip_prefix(&prefix).and_then(|r| content.find_resource(r));
            if let (Some(resource), Ok(purity)) = (resource, u16::try_from(*purity)) {
                list.push((resource, purity));
            }
        }
    }
    let mut all = Vec::new();
    for mine in mines {
        for (level, list) in (1..).zip(&of_level) {
            for (&(resource, purity_pct), (x, z)) in list.iter().zip(VEINS) {
                let pos = Pos::new(mine.middle.x + x, mine.floor_of(level), mine.middle.z + z);
                all.push(OrePlace { pos, resource, purity_pct, site: mine.site });
            }
        }
    }
    all
}

/// Whether a machine can dig a vein on this level: the second level is hard rock that wants a strong machine, the third
/// is wet and wants one that lifts its water.
pub(crate) fn digs(content: &Content, machine: &Machine, level: u8) -> bool {
    let strong = content.balance.get("mine_level_2_rate").copied().unwrap_or(0);
    match level {
        2 => i64::from(machine.extract_per_min) >= strong,
        3 => machine.floods.is_some(),
        _ => true,
    }
}

/// The rock, floors and lamps of all mines, and the timber frame over each shaft.
/// The frame is only to look at: a team may build over the mouth of its shaft, and walks through between the posts.
pub(crate) fn blocks(mines: &[Mine], scale: i32) -> [Blocks; 3] {
    let mut frame = Vec::new();
    let mut rock = Vec::new();
    let mut rest = Vec::new();
    let mut lamps = Vec::new();
    for mine in mines {
        let m = mine.middle;
        let block = |kind, (x0, x1): (i32, i32), (y0, y1): (i32, i32), (z0, z1): (i32, i32)| Block {
            kind,
            low: Pos::new(m.x + x0, y0, m.z + z0),
            high: Pos::new(m.x + x1, y1, m.z + z1),
        };
        let (east, north) = HALF;
        for level in 1..=LEVELS {
            let floor = mine.floor_of(level);
            let wall = (floor, floor + ROOF);
            // The walls round the level, and between the rooms of the veins.
            rock.push(block(STONE, (-east - 3 * M, -east), wall, (-north, north)));
            rock.push(block(STONE, (east, east + 3 * M), wall, (-north, north)));
            rock.push(block(STONE, (-east - 3 * M, east + 3 * M), wall, (north, north + 3 * M)));
            rock.push(block(STONE, (-east - 3 * M, east + 3 * M), wall, (-north - 3 * M, -north)));
            for x in [-10 * M, 10 * M] {
                for z in [(7 * M, north), (-north, -7 * M)] {
                    rock.push(block(STONE, (x - M, x + M), wall, z));
                }
            }
            // Rough rock along the walls, only to look at: it stands within them.
            for i in 0..12 {
                let x = -east + i * 5 * M;
                let tall = floor + (6 + (i * 5 + i32::from(level) * 3) % 7) * M;
                rest.push(block(CRAG, (x - 2 * M, x + 4 * M), (floor, tall), (north, north + 2 * M)));
                rest.push(block(CRAG, (x, x + 5 * M), (floor, tall - 2 * M), (-north - 2 * M, -north)));
            }
            // The floor, with a hole for the shaft except at the bottom, and the roof with one everywhere.
            let slab = |kind, y: (i32, i32), hole: bool| {
                let (w, e) = (SHAFT_X - SHAFT_HALF, SHAFT_X + SHAFT_HALF);
                if hole {
                    vec![
                        block(kind, (-east, w), y, (-north, north)),
                        block(kind, (e, east), y, (-north, north)),
                        block(kind, (w, e), y, (SHAFT_HALF, north)),
                        block(kind, (w, e), y, (-north, -SHAFT_HALF)),
                    ]
                } else {
                    vec![block(kind, (-east, east), y, (-north, north))]
                }
            };
            rest.extend(slab(FLOOR, (floor - M, floor), level < LEVELS));
            rest.extend(slab(STONE, (floor + ROOF, floor + ROOF + M), true));
            // Timber props beside the gallery, and lamps on them and in the rooms.
            let gallery = [-15 * M, -5 * M, 5 * M, 15 * M, 25 * M];
            for x in gallery {
                for z in [-7 * M, 7 * M] {
                    rock.push(block(TIMBER, (x - 200, x + 200), (floor, floor + 6 * M), (z - 200, z + 200)));
                }
            }
            let lamp = |x: i32, z: i32| Spot {
                kind: "lamp".into(),
                place: "mine".into(),
                tier: 1,
                pos: Pos::new(m.x + x, floor + 5 * M, m.z + z),
            };
            lamps.extend([-20 * M, -5 * M, 10 * M, 25 * M].map(|x| lamp(x, 0)));
            lamps.extend(VEINS.map(|(x, z)| lamp(x, z + z.signum() * 6 * M)));
        }
        // The shaft is lined where it runs through rock, or one would look from it into nothing.
        for level in 1..=LEVELS {
            let top = if level == 1 { m.y - M } else { mine.floor_of(level - 1) - M };
            let y = (mine.floor_of(level) + ROOF + M, top);
            let (w, e, far) = (SHAFT_X - SHAFT_HALF, SHAFT_X + SHAFT_HALF, SHAFT_HALF);
            rest.push(block(STONE, (w - M, w), y, (-far - M, far + M)));
            rest.push(block(STONE, (e, e + M), y, (-far - M, far + M)));
            rest.push(block(STONE, (w, e), y, (far, far + M)));
            rest.push(block(STONE, (w, e), y, (-far - M, -far)));
        }
        // The frame over the shaft: four posts and the beams on them.
        let y = m.y;
        let (w, e, far) = (SHAFT_X - SHAFT_HALF, SHAFT_X + SHAFT_HALF, SHAFT_HALF);
        for x in [w, e] {
            for z in [-far, far] {
                frame.push(block(TIMBER, (x - 200, x + 200), (y - M, y + 5 * M), (z - 200, z + 200)));
            }
            frame.push(block(TIMBER, (x - 200, x + 200), (y + 5 * M, y + 5 * M + 400), (-far - 200, far + 200)));
        }
        for z in [-far, far] {
            frame.push(block(TIMBER, (w, e), (y + 5 * M, y + 5 * M + 400), (z - 200, z + 200)));
        }
    }
    let kinds: Vec<String> = KINDS.map(String::from).into();
    let fits = "a mine stands on its land";
    let of = |all, spots| Blocks::scaled(kinds.clone(), all, spots, scale).expect(fits);
    [of(rock, vec![]), of(rest, lamps), of(frame, vec![])]
}

/// The level of a place in any of the mines, if it lies under the land there.
pub(crate) fn level_of<'a>(mines: &'a [Mine], land: &Land, at: Pos) -> Option<(&'a Mine, u8)> {
    let mine = mines.iter().find(|m| m.level(at) > 0)?;
    // The land over a mine may dip: who stands on it is not below.
    (at.y < land.height(at.x, at.z).saturating_sub(4 * M)).then(|| (mine, mine.level(at)))
}
