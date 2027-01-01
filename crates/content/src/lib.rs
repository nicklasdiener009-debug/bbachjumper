//! Loads and checks the data in `content/data`, format 1.
//!
//! `tools/content-format/check_content.py` is the full check of the format. This loader
//! refuses everything it can't use, and turns text ids into short numbers. The numbers
//! follow the alphabet, so they depend only on which ids exist. They are never written
//! to a save without the list of names beside them.

mod caches;
mod craft;
mod load;
mod loot;
mod noise;
mod season;
mod springs;
mod tools;
mod types;
mod works;

pub use craft::*;
pub use loot::{Crate, Loot, Rare, Wagon, DRAWING, SURVEY_MAP};
pub use season::{Season, Yield};
pub use springs::{Spring, Sprung};
pub use tools::*;
pub use types::*;
pub use works::*;

/// Content ids know their kind, so a save made with other content can be read.
macro_rules! content_ids {
    ($($(#[$m:meta])* $name:ident $kind:literal;)*) => {$(
        $(#[$m])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
        pub struct $name(pub u16);
        impl $name { pub const KIND: u8 = $kind; }
        impl ff_base::Wire for $name {
            fn put(&self, out: &mut Vec<u8>) { self.0.put(out) }
            fn get(r: &mut ff_base::Reader) -> Result<Self, ff_base::Bad> {
                let number = u16::get(r)?;
                Ok(Self(r.content_id($kind, number)?))
            }
        }
    )*};
}
content_ids! {
    ItemId 1;
    RecipeId 2;
    MachineId 3;
    TransportId 4;
    StructureId 5;
    ResourceId 6;
    /// Only a name for a stage. The order of these numbers follows the alphabet: which stage
    /// comes first stands in the list of stages.
    StageId 7;
    UnlockId 8;
    ClockId 9;
}
