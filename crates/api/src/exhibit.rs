//! A team's exhibit: a small arrangement of its own buildings, shown to others as kinds and relative places only.

use crate::command::BuildKind;
use ff_base::{wire_enum, wire_struct, Pos};
use ff_content::TransportId;

wire_enum! {
    /// One piece of an exhibit. Places are from the low corner of all that was picked, so they tell nothing about where
    /// it stands; there are no ids, names or contents.
    pub enum ShowPiece {
        1 Block { kind: BuildKind, at: Pos, turn: u8 },
        2 Line { kind: TransportId, points: Vec<Pos> },
    }
}

wire_struct! {
    /// An exhibit as one player may see it. It names no team: `crest` is there only when its maker chose to sign it.
    pub struct ShowSeen {
        pub own: bool,
        pub open: bool,
        pub crest: Option<u8>,
        /// The piece the maker wants looked at, as a place in `pieces`.
        pub detail: u8,
        pub pieces: Vec<ShowPiece>,
    }
}
