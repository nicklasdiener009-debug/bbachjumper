//! What the servers say to the ledger, and what it answers (docs/plan/INTERFACES.md,
//! sections 8 and 9). Every request can be repeated safely.

use ff_api::{Deeds, TripId};
use ff_base::{wire_enum, wire_struct};
use std::collections::BTreeMap;

/// Goods by the text ids of the content, because worlds number them differently.
pub type NamedGoods = BTreeMap<String, u64>;

/// The most kinds of goods in one list, and the longest text id in it, in bytes. A bag has
/// 40 slots.
pub const MOST_KINDS: usize = 256;
/// A piece of gear with much fitted to it is written into its name, see `add_pieces` in the server.
pub const LONGEST_ID: usize = 192;

wire_enum! {
    pub enum LedgerRequest {
        /// From the home world, once the goods are out of the bag and that is on its disk.
        1 Open { trip: TripId, player: String, host: u64, content: [u8; 32], goods: NamedGoods },
        /// From the host: it never let the player in, and never will.
        2 Cancel { trip: TripId },
        /// From the host: these goods belong to another trip from now on, or to the host
        /// itself. A repeated name gets the same answer, a lower one none. So one at a time.
        3 HandOver { name: HandOverName, from: TripId, to: Option<TripId>, goods: NamedGoods },
        /// From the host: the trip is over, and this comes home.
        4 Close { trip: TripId, home: NamedGoods },
        5 Get { trip: TripId },
        /// The lines of the trips that the asking world is the home or the host of, and that
        /// changed after this change. Never more than `MOST_LINES`, the oldest change first.
        6 ListFor { since: u64 },
        /// Only from an operator: the machine of this world is gone for good.
        7 Void { host: u64 },
        /// From the host: nobody comes here any more. A round is deleted only after this, or
        /// a trip that is opened late would wait for it for ever.
        8 Shut {},
        /// `Close` for a raider who did something over there that their home has to know.
        9 CloseRaid { trip: TripId, home: NamedGoods, deeds: Deeds },
    }
}

/// So many lines come at once. Whoever gets as many asks again from the last one.
pub const MOST_LINES: usize = 100;

wire_struct! {
    /// The epoch in which it was made and a number that rises in it. Both stay the same when
    /// it is sent again later.
    #[derive(Copy, PartialOrd, Ord)]
    pub struct HandOverName { pub epoch: u32, pub number: u64 }
}

wire_enum! {
    pub enum LineState {
        1 Open {},
        /// These goods come home.
        2 Closed { home: NamedGoods },
        /// What was brought comes back.
        3 Cancelled {},
        /// The host is lost. What the trip still owned comes back.
        4 Void {},
        /// `Closed`, and what the raider did over there.
        5 Raided { home: NamedGoods, deeds: Deeds },
    }
}

wire_struct! {
    /// What the ledger knows about a trip.
    pub struct Line {
        pub trip: TripId,
        pub player: String,
        pub host: u64,
        pub content: [u8; 32],
        /// As the home world wrote it.
        pub brought: NamedGoods,
        /// What belongs to the trip after all hand-overs.
        pub owns: NamedGoods,
        pub state: LineState,
        /// The number of its last change. It rises over all lines.
        pub changed: u64,
    }
}

wire_enum! {
    pub enum LedgerAnswer {
        /// The line as it now stands.
        1 Now { line: Line },
        2 HandedOver { name: HandOverName, yes: bool },
        3 Lines { lines: Vec<Line> },
        4 Voided { trips: u32 },
        5 No { why: LedgerNo },
        /// The host opens to nobody new. So many trips are still open to it.
        6 Shut { open: u32 },
    }
}

wire_enum! {
    #[derive(Copy)]
    pub enum LedgerNo {
        1 Unknown {},
        /// Only the home opens, only the host ends, only an operator voids.
        2 NotYours {},
        /// This trip exists with other contents, or it ended in another way.
        3 Different {},
        /// Overtaken by a later hand-over of the same host.
        4 TooOld {},
        /// Too long, too much, or a trip to where it comes from.
        5 Invalid {},
        /// That host takes nobody any more, or is lost for good. This trip was never opened
        /// and never will be.
        6 HostGone {},
    }
}
