//! What a team knows of the ground: docs/plan/GROUND.md.

use ff_base::{wire_enum, wire_struct};
use ff_content::ItemId;

wire_struct! {
    /// What a dowsing rod said in one place. The vein lies somewhere between the two distances, as the crow flies.
    #[derive(Copy)]
    pub struct Reading {
        /// Whose rod it was looking for. `None`: any.
        pub ore: Option<ItemId>,
        pub x: i32,
        pub z: i32,
        /// Both 0 and `far_mm`: nothing unknown lies nearer than that.
        pub near_mm: u32,
        pub far_mm: u32,
        /// 0: not known, else the quarter of the sky that it lies in: 1 for more x and more z, 2 for less x, 3 for
        /// less z, 4 for less of both.
        pub quarter: u8,
        /// A lode deep down.
        pub deep: bool,
    }
}

impl Reading {
    pub fn is_quiet(&self) -> bool {
        self.near_mm == 0
    }

    pub fn is_possible(&self) -> bool {
        self.near_mm < self.far_mm && self.quarter <= 4 && !(self.is_quiet() && (self.quarter > 0 || self.deep))
    }
}

wire_enum! {
    pub enum GroundAct {
        /// What the own rod looks for from now on.
        1 Seek { ore: Option<ItemId> },
        /// Stands still with the rod until it answers.
        2 Listen {},
    }
}
