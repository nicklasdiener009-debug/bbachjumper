//! What the server tells of gear beyond `Gear` and `Pieces`, docs/plan/GEAR.md: to its owner (`GearNews`), and of what
//! is near or of all teams (`GearSight`). Each entry is told whole, whenever it has changed.

use ff_api::{Cloth, EntityId, Mix, PlayerId, TeamId, MOST_MIX, MOST_PATTERNS, MOST_RECIPES};
use ff_base::{wire_enum, wire_struct, Pos};
use ff_combat::Tuned;
use ff_content::{ItemId, DOES, PLACES, WHILES};

/// So many of each kind of thing at once.
pub const MOST_GEAR_SEEN: usize = 128;
/// Bytes of the name of a recipe.
pub const LONGEST_RECIPE_NAME: usize = 64;
const MOST_UNDER: usize = 32;
const MOST_FOUND_REACTIONS: usize = 1000;

wire_struct! {
    /// The tool arm of its owner.
    #[derive(Default)]
    pub struct ArmSeen { pub head: Option<ItemId>, pub hook: Option<Pos>, pub holds: Option<EntityId>, pub drills: Option<EntityId> }
}

wire_struct! {
    /// One worn piece as others see it.
    #[derive(Copy)]
    pub struct PieceLook {
        /// As `ff_content::PLACES` counts.
        pub place: u8,
        pub item: ItemId,
        /// The plates that are gone, one bit each.
        pub lost: u8,
        /// How whole it is: 0 falls apart, 3 like new.
        pub whole: u8,
        /// Numbers of the components in its sockets `shape`, `cloth` and `dye`, 0 for none.
        pub shape: u16,
        pub cloth: u16,
        pub dye: u16,
    }
}

wire_struct! {
    pub struct GearLook {
        pub player: PlayerId,
        pub pieces: Vec<PieceLook>,
        /// The head of the tool arm.
        pub arm: Option<ItemId>,
        /// 0 rests, 1 reaches out, 2 holds on or works, 3 comes back.
        pub arm_does: u8,
        /// Where the head is or goes, unless it rests.
        pub arm_at: Pos,
        /// What the claw carries.
        pub arm_goods: Option<ItemId>,
    }
}

wire_struct! {
    pub struct CloudSeen {
        pub team: TeamId,
        /// The component in the first socket of the flask, and its dye.
        pub base: u16,
        pub at: Pos,
        /// In millimetres a second. Only while it flies.
        pub speed: Pos,
        /// 0 flies, 1 lies in wait and only its own team sees it, 2 is a cloud.
        pub state: u8,
        pub until: u64,
        /// How far the cloud reaches.
        pub radius_mm: u32,
    }
}

wire_struct! {
    pub struct VatSeen { pub vat: EntityId, pub page: Option<u8>, pub made: u16 }
}

wire_enum! {
    /// To the owner, or to each of a team what the team has.
    pub enum GearNews {
        /// Which piece is on in each place by its tag, which `ff_content::WHILES` are so, and what all of it adds in a
        /// fight. The client works out everything else with `Content::sum`.
        1 Kit { on: Vec<(u8, u16)>, now: u32, tuned: Tuned },
        /// The reactions that the own team has had, rising.
        2 Found { reactions: Vec<u16> },
        /// What lasts on them for a time: `ff_content::DOES`, how much, and until which step.
        3 Under { list: Vec<(u8, u32, u64)> },
        /// The piece that is being wound, and the step at which the next turn is done.
        4 Winding { piece: Option<(u16, u64)> },
        5 Arm { arm: ArmSeen },
        /// The team's recipes by their pages, and its vats.
        6 Recipes { book: Vec<(u8, (String, Mix))>, vats: Vec<VatSeen> },
    }
}

wire_enum! {
    /// Everything of one kind that this player can see.
    pub enum GearSight {
        1 Looks { list: Vec<GearLook> },
        /// Of all teams, and what near by has its team's cloth on.
        2 Cloths { of: Vec<(TeamId, Cloth)>, dressed: Vec<EntityId> },
        3 Clouds { list: Vec<CloudSeen> },
    }
}

impl GearNews {
    pub(crate) fn fits(&self) -> bool {
        match self {
            Self::Kit { on, now, .. } => {
                on.iter().all(|(place, _)| usize::from(*place) < PLACES.len())
                    && on.windows(2).all(|w| w[0].0 < w[1].0)
                    && now >> WHILES.len() == 0
            }
            Self::Found { reactions } => {
                reactions.len() <= MOST_FOUND_REACTIONS && reactions.windows(2).all(|w| w[0] < w[1])
            }
            Self::Under { list } => list.len() <= MOST_UNDER && list.iter().all(|u| usize::from(u.0) < DOES.len()),
            Self::Winding { .. } | Self::Arm { .. } => true,
            Self::Recipes { book, vats } => {
                let good = |(page, (name, mix)): &(u8, (String, Mix))| {
                    *page < MOST_RECIPES && name.len() <= LONGEST_RECIPE_NAME && mix.parts.len() <= MOST_MIX
                };
                book.iter().all(good) && book.windows(2).all(|w| w[0].0 < w[1].0) && vats.len() <= MOST_GEAR_SEEN
            }
        }
    }
}

impl GearSight {
    pub(crate) fn fits(&self) -> bool {
        match self {
            Self::Looks { list } => {
                let good = |p: &PieceLook| usize::from(p.place) < PLACES.len() && p.whole <= 3;
                let good =
                    |l: &GearLook| l.pieces.len() <= PLACES.len() && l.arm_does <= 3 && l.pieces.iter().all(good);
                list.len() <= MOST_GEAR_SEEN && list.iter().all(good)
            }
            Self::Cloths { of, dressed } => {
                of.len() <= crate::server::MOST_TEAMS_TOLD
                    && of.iter().all(|(_, c)| c.pattern < MOST_PATTERNS)
                    && dressed.len() <= MOST_DRESSED
            }
            Self::Clouds { list } => list.len() <= MOST_GEAR_SEEN && list.iter().all(|c| c.state <= 2),
        }
    }
}

/// Things with cloth on that are told of at once.
pub const MOST_DRESSED: usize = 1000;
