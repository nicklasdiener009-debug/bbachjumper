use crate::{EntityId, PlayerId, TeamId};
use ff_base::{id, wire_enum, wire_struct, Pos};
use ff_content::{Craft, ItemId, Lines, MachineId, RecipeId, TransportId};
use std::collections::BTreeSet;

wire_struct! {
    #[derive(PartialOrd, Ord, Copy)]
    pub struct Stack { pub item: ItemId, pub amount: u32 }
}

wire_struct! {
    /// A port of something built, by its place in the content's list of ports.
    #[derive(PartialOrd, Ord, Copy)]
    pub struct PortRef { pub entity: EntityId, pub port: u8 }
}

wire_struct! {
    /// What an extractor stands on.
    #[derive(Copy)]
    pub struct Deposit { pub item: ItemId, pub purity_pct: u16 }
}

/// The most items that an order of a bag or chest can name.
pub const MOST_ARRANGED: usize = 256;
/// So many signs the label of a store has at most.
pub const MOST_LABEL: usize = 24;

/// May this be written on a store: short, on one line, and nothing that turns the writing around or can't be
/// seen. Empty takes the label off.
pub fn fits_label(label: &str) -> bool {
    let seen = |c: char| {
        !(c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'))
    };
    label.trim() == label && label.chars().count() <= MOST_LABEL && label.chars().all(seen)
}

/// The most limits that one store holds.
pub const MOST_LIMITS: usize = 64;

/// The longest time that a stop of a round can ask a cart to wait, in seconds.
pub const LONGEST_WAIT: u16 = 3600;
/// A cart leaves this stop only when nothing more fits.
pub const TILL_FULL: u16 = u16::MAX;

wire_struct! {
    /// One stop of a horse cart's round.
    pub struct RouteStop {
        pub yard: EntityId,
        /// Load here, or unload.
        pub load: bool,
        /// Only this item; `None` is everything.
        pub only: Option<ItemId>,
        /// The road from here to the next stop goes through these points.
        pub via: Vec<Pos>,
        /// How many seconds it waits here to be full, at most `LONGEST_WAIT`. `None` is the
        /// usual time, `TILL_FULL` as long as it takes. Says nothing where it unloads.
        pub wait: Option<u16>,
    }
}

wire_struct! {
    /// A standing barter offer on a cart yard: for each `want` that another team's cart
    /// brings, it takes away one `give`.
    #[derive(Copy)]
    pub struct Barter {
        pub give: Stack,
        pub want: Stack,
    }
}

wire_enum! {
    /// What an exit of a sorter lets through, or how much of everything one of a splitter gets.
    #[derive(PartialOrd, Ord)]
    pub enum Filter {
        1 Nothing {},
        2 Anything {},
        /// At least one, and at most as many as the content allows for an exit.
        3 Items { items: BTreeSet<ItemId> },
        /// What no exit of the sorter names in `Items`.
        4 Unnamed {},
        /// What no other exit has room for at this moment, or ever.
        5 Overflow {},
        /// Of a splitter only: this many items in each round, where an exit without a share
        /// gets one.
        6 Share { parts: u8 },
    }
}

wire_enum! {
    /// When a watcher or a signal gate says yes.
    #[derive(Copy, PartialOrd, Ord)]
    pub enum Signal {
        /// Of a watcher: no place is left in the store or tank, the belt is backed up to its start, or what the
        /// machine makes has no room.
        1 Full {},
        /// Nothing is in it, or the machine waits for goods.
        2 Empty {},
        /// This lies in it or on it; `None` is anything.
        3 Carries { item: Option<ItemId> },
        /// The machine is at work.
        4 Works {},
        /// Of a gate: when all of its inputs are on, any of them, or none.
        5 All {},
        6 Any {},
        7 Neither {},
    }
}

/// So many signals can come together at one thing.
pub const MOST_INPUTS: usize = 8;

wire_enum! {
    /// The only way to change a factory from outside. The world checks and applies it;
    /// the server sends the applied ones to clients that mirror the site. The same
    /// changes at the same ticks give the same site, so a mirror needs nothing else.
    pub enum SiteChange {
        1 AddMachine { entity: EntityId, kind: MachineId, deposit: Option<Deposit>, team: TeamId },
        /// Splitter, merger, sorter or gearbox. A new sorter lets anything through.
        2 AddJunction { entity: EntityId, kind: TransportId, team: TeamId },
        /// `travel` and `gap` in ticks: the way along the belt, and between two items.
        3 AddBelt { entity: EntityId, kind: TransportId, from: PortRef, to: PortRef, travel: u32, gap: u32 },
        /// Joins only what belongs to one team.
        4 AddShaft { entity: EntityId, kind: TransportId, a: PortRef, b: PortRef },
        /// Takes it out. Refused with `PortTaken` while a belt or shaft still hangs on it.
        /// Everything inside comes back, see `Factory::contents`.
        5 Remove { entity: EntityId },
        /// Everything inside comes back, also the inputs being worked on.
        6 SetRecipe { entity: EntityId, recipe: Option<RecipeId> },
        7 SetSwitch { entity: EntityId, on: bool },
        8 Take { entity: EntityId, item: ItemId, amount: u32 },
        9 Put { entity: EntityId, item: ItemId, amount: u32 },
        /// `heights` of both ends, in millimetres.
        10 AddPipe { entity: EntityId, kind: TransportId, from: PortRef, to: PortRef, heights: (i32, i32) },
        /// In percent, of a crafter or extractor.
        11 SetSpeed { entity: EntityId, speed: u8 },
        /// Puts the broken safety pin of a shaft network back, at a generator or gearbox.
        12 ResetPin { entity: EntityId },
        /// Something fell on a machine or shaft: the safety pin of its network breaks. Nothing else happens to it.
        /// Refused where it hangs on no shaft, while the pin is broken already, and where nobody could put one back.
        35 BreakPin { entity: EntityId },
        /// The order in which the goods of a store are shown: see `PlayerCommand::Arrange`.
        30 Arrange { entity: EntityId, order: Vec<ItemId> },
        /// See `PlayerCommand::SetStoreLimit`.
        39 SetStoreLimit { entity: EntityId, item: Option<ItemId>, most: Option<u32> },
        /// See `PlayerCommand::SetStoreLabel`.
        40 SetStoreLabel { entity: EntityId, label: String },
        /// Liquid in this goes into joined tanks with room, as far as it fits. The world does this before
        /// something would lose it. What `going` names takes none: it is taken down as well.
        41 Drain { entity: EntityId, going: Vec<EntityId> },
        /// Somebody of the team is in the game now, or nobody any more. Every site gets it.
        /// Refused when it is so already.
        13 Online { team: TeamId, online: bool },
        /// Of the exit `port` of a sorter. What already waits at that exit still goes out there.
        14 SetFilter { entity: EntityId, port: u8, filter: Filter },
        /// Of a clutch: see `PlayerCommand::SetRank`.
        22 SetRank { entity: EntityId, rank: u8 },
        /// The machine becomes one tier better. If that tier asks for a key part, it goes on
        /// like before until the part is in.
        15 Upgrade { entity: EntityId },
        /// The key part of its tier goes in, or comes out: a player's or a thief's.
        16 KeyPart { entity: EntityId, inside: bool },
        /// Puts a part into a slot (0 tool, 1 drive, 2 mount), or takes it out.
        17 SetPart { entity: EntityId, slot: u8, item: Option<ItemId> },
        /// A belt or lift becomes another kind under the id `new`. Its goods stay where they are.
        18 Relay { entity: EntityId, new: EntityId, kind: TransportId, travel: u32, gap: u32 },
        /// A machine that digs becomes another kind. Its ground, shafts and belts stay.
        19 Refit { entity: EntityId, kind: MachineId },
        /// Which craft a machine carries from now on, with the master works of its maker, and who that is.
        20 Craft { entity: EntityId, craft: Option<Craft>, maker: Option<PlayerId> },
        /// The maker has other master works in use: so have the machines here that carry their craft of this guild. What
        /// these have in ranks above it, they keep.
        36 Learnt { maker: PlayerId, craft: Craft },
        /// How far a machine is refined from now on, in all lines.
        37 Refine { entity: EntityId, lines: Lines },
        /// What guild clocks nearby and a raid that its team went out on give a machine that works: so many percent
        /// more speed and less force.
        23 Aid { entity: EntityId, speed: u8, force: u8 },
        /// How much of its water the river gives a water wheel or mill pond, in percent of its own: less below
        /// the Mill Dams upstream, more in the pond of one.
        31 Flow { entity: EntityId, percent: u8 },
        /// Liquid out of the tank of a yard into a wagon or barge (`out`), or the other way.
        28 Pour { entity: EntityId, item: ItemId, litres: u32, out: bool },
        /// Beds and animal pens that stand beside `entity`, itself a bed or pen: their ground mixes from now on.
        29 Beside { entity: EntityId, others: Vec<EntityId> },
        /// A machine is muffled, or the muffling comes off.
        32 Muffle { entity: EntityId, on: bool },
        /// Ties or cuts a signal rope: see `PlayerCommand::Wire`.
        33 Wire { from: EntityId, to: EntityId, on: bool },
        /// Of a watcher or signal gate.
        34 SetSignal { entity: EntityId, signal: Signal },
        /// A junction goes onto the belt `entity`: the belt `first` ends at its port `inlet`
        /// and `second` starts at its port `outlet`. The goods stay where they are.
        21 Split { entity: EntityId, junction: EntityId, kind: TransportId, inlet: u8, outlet: u8,
            first: EntityId, second: EntityId, travel_first: u32, travel_second: u32 },
    }
}

id! {
    /// Number of ticks since the world began.
    Tick(u64);
}
