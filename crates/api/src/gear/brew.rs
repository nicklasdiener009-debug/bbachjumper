use crate::EntityId;
use ff_base::{wire_enum, wire_struct, Pos};

/// Components of one mix, the flask and its fuse included.
pub const MOST_MIX: usize = 8;
/// Pages in the recipe book of a team.
pub const MOST_RECIPES: u8 = 12;

wire_struct! {
    /// What a flask is mixed from: numbers of components in the order of the sockets of the pattern `flask`.
    #[derive(Default)]
    pub struct Mix { pub parts: Vec<u16> }
}

wire_enum! {
    /// Flasks and bombs of the team's own recipes.
    pub enum BrewAct {
        /// Writes a recipe on a page of the team's book, from 0, or tears it out.
        1 Write { page: u8, name: String, mix: Option<Mix> },
        /// What a Blending Vat makes from now on.
        2 Set { vat: EntityId, page: Option<u8> },
        /// Fills flasks from a vat for the own belt. They are one piece, with `left` throws.
        3 Fill { vat: EntityId, amount: u16 },
        /// Throws one. Angles in 1/1000 degree, as in `Fight`.
        4 Throw { piece: u16, yaw: i32, pitch: i32 },
        /// Lays one at the own feet. It bursts when somebody of another team comes near.
        5 Lay { piece: u16 },
    }
}

wire_enum! {
    /// To whoever is near.
    pub enum BrewSign {
        1 Thrown { to: Pos },
        /// `base` is the number of the component in the first socket: it says what the cloud looks like.
        2 Burst { base: u16, radius_cm: u16 },
    }
}
