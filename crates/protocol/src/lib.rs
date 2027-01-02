//! Messages between client and server, their encoding and version
//! (docs/plan/INTERFACES.md section 3).
//!
//! The first reliable message each way is an [`Opening`] (client) and a [`Reply`]
//! (server). Their layout never changes, so every version can tell every other version
//! why it can't play. Everything after that is a [`ClientMessage`] or [`ServerMessage`].
//!
//! `encode` and `decode` hold every message to its channel, its largest size and the
//! limits of its lists. Whether a wish is allowed in the game is the world's decision.

mod client;
mod code;
mod doing;
mod fight;
mod gear;
mod inbox;
mod kinds;
mod ledger;
mod lobby;
mod opening;
mod packed;
mod server;
mod snapshot;

pub use client::{
    ClientMessage, Move, Numbered, Token, ANY_TEAM, LAST_MOVES, MOST_COMMANDS, MOST_SAID_BYTES, MOST_VOICE_BYTES,
};
pub use code::JoinCode;
pub use doing::{BodyNews, Doing, Worn, EMOTES, LOOK_UP_DEGREES, MOST_LOOK_UP, ONE_ACT_TICKS, SWINGS_AT_NOTHING};
pub use fight::{wound, Blade, OwnFighter, Swing, SwordDoing, PARTS};
pub use gear::{
    ArmSeen, CloudSeen, GearLook, GearNews, GearSight, PieceLook, VatSeen, LONGEST_RECIPE_NAME, MOST_GEAR_SEEN,
};
pub use inbox::{MoveInbox, Stride};
pub use kinds::{Channel, Kind, Unfit, LARGEST_LOSSY};
pub use ledger::{
    HandOverName, LedgerAnswer, LedgerNo, LedgerRequest, Line, LineState, NamedGoods, LONGEST_ID, MOST_KINDS,
    MOST_LINES,
};
pub use lobby::{Entrant, LobbyAnswer, LobbyNo, LobbyRequest, Matched, Visitor, LONGEST_ADDRESS, MOST_TEAMS};
pub use opening::{NotOurs, Opening, Reply};
pub use packed::Packed;
pub use server::{
    is_place, Answer, Answered, ApprenticeSeen, Begins, Blob, Body, BuiltAt, BurntSeen, CallSeen, CartSeen, CartTrip,
    ClockNews, DamSeen, DamTouch, DealSeen, Delivery, DriftSeen, End, FactoryOverview, Fallen, FindSeen, FolkNews,
    GameSeen, HeardSeen, HoundSeen, HourSeen, LessonNews, LodeSeen, MarkSeen, MarketGood, MarketNews, Mate, Mount,
    MountPlace, Moving, NoiseSeen, Offer, OfferSeen, OrderNews, OutlineSeen, OwnBody, ParcelSeen, Placed, RaidAttack,
    RaidLoot, RaidNews, RaidReport, RaidSight, RaidTaker, Ride, RouteSeen, ServerMessage, Shape, ShortSeen, SignSeen,
    SignSold, SizeNews, SkinNow, SkinRun, SpiderSeen, Stopped, TallSeen, TeamCount, TeamNews, TeamShare, TrackSeen,
    TroubleSeen, VillageGood, VillageNews, WallStoreSeen, WheelSeen, WorkSeen, BUILT_SQUARE_M, BURNT_MM, FALLEN_MM,
    LONGEST_WORLD_NAME, MOST_APPRENTICES, MOST_BUILT_SQUARES, MOST_BURNT, MOST_CELLARS, MOST_CHESTS, MOST_DAMS,
    MOST_DEALS, MOST_DRIFTS, MOST_FALLEN, MOST_GAME, MOST_IN_POCKET, MOST_MAKERS, MOST_NOISES, MOST_PARTY, MOST_PLACES,
    MOST_SIGNS, MOST_SKIN_RUNS, MOST_SLOTS, MOST_SOLD, MOST_STORES, MOST_TALL, MOST_TALL_OF_TEAM, MOST_TEAMS_TOLD,
    MOST_TOUCHES, MOST_TRACKS, MOST_TROUBLES, MOST_VEINS, MOST_WALLS, MOST_WHEELS, MOST_WORKS, MOST_WORK_GOODS,
    MOST_WOUND, TRACKS_MM, WIDEST_SKIN,
};
pub use snapshot::{SnapshotError, SnapshotParts, LARGEST_SNAPSHOT, MOST_PARTS, PART_BYTES};

/// Named here too for the ledger, which knows only messages.
pub use ff_api::{Deeds, TripId};

/// Goes up with every change to a message. Both sides must have the same.
pub const PROTOCOL: u16 = 261;

/// No name of a player is longer, in bytes.
pub const LONGEST_NAME_BYTES: usize = 4 * ff_api::LONGEST_NAME;
/// No line has more points, its ends included.
pub const MOST_POINTS: usize = 256;

#[cfg(test)]
mod tests;
