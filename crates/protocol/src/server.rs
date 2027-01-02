use crate::doing::{good_look, NEWS_BYTES};
use crate::kinds::{messages, split, HEAD};
use crate::packed::{self, Packed};
use crate::snapshot::{MOST_PARTS, PART_BYTES};
use crate::{
    Blade, BodyNews, GearNews, GearSight, JoinCode, OwnFighter, LARGEST_LOSSY, LONGEST_NAME_BYTES, MOST_COMMANDS,
    MOST_POINTS,
};
use ff_api::{
    Aim, ApprenticeDoes, Barter, BuildKind, Calling, DepositId, EntityId, Event, GearCode, Piece, PlayerId, PortRef,
    QuarterTurn, Reading, Refusal, RouteStop, SignedOn, SiteChange, SiteId, Stack, TeamId, Trade,
};
use ff_base::{wire_enum, wire_struct, Bad, Pos, Reader, StateHash, Wire};
use ff_content::{ClockId, ItemId, MachineId, ResourceId, StageId, StructureId, TransportId, UnlockId};

pub const MOST_SLOTS: usize = 256;
const LIST_BYTES: usize = 64 * 1024;
/// Three of every kind of piece there is.
const MOST_PIECES: usize = 128;
const MOST_ENTRIES: usize = 4096;
pub const MOST_APPRENTICES: usize = 64;
/// Mill Dams told at once, wheels that they touch, and dams told of one wheel.
pub const MOST_DAMS: usize = 64;
pub const MOST_WHEELS: usize = 256;
pub const MOST_TOUCHES: usize = 4;
/// Loads of logs of one team in the rivers: a hundred, and all sorts of the last one.
pub const MOST_DRIFTS: usize = 256;
/// Tall buildings in `Skyline`: of one team, and of all.
pub const MOST_TALL_OF_TEAM: usize = 64;
pub const MOST_TALL: usize = 512;
/// Noises of other teams that one player hears at once.
pub const MOST_NOISES: usize = 3;
/// More bedrolls than any content lets a team have.
const MOST_BEDS: usize = 32;
/// So many of other teams can stand at one hall and be told about.
pub const MOST_DEALS: usize = 32;
/// No list of public works is longer, and no stage of one asks for more kinds.
pub const MOST_WORKS: usize = 16;
pub const MOST_WORK_GOODS: usize = 8;
const MOST_BODIES: usize = 128;
/// A road has at most 16 points between two yards.
const MOST_WAY: usize = 18;
const MOST_STOPS: usize = 8;
const MOST_WANTED: usize = 256;
const LONGEST_REASON: usize = 1000;
/// Metres along a side of the squares in `TeamMap::built`.
pub const BUILT_SQUARE_M: i32 = 8;
pub const MOST_BUILT_SQUARES: usize = 8000;
const MOST_MATES: usize = 64;
const MOST_FOUND: usize = 1024;
/// Wall stores of a team that are told of.
pub const MOST_STORES: usize = 64;
const MOST_LOOT: usize = 256;
const MOST_FOES: usize = 8;
const MOST_TAKERS: usize = 16;
const MOST_TAKEN: usize = 32;
/// Of the own team in `Hidden`; more are not told.
pub const MOST_CELLARS: usize = 8;
pub const MOST_WOUND: usize = 64;
/// Veins and lodes that a team has found, and what its rods said.
pub const MOST_VEINS: usize = 2048;
pub const MOST_LODES: usize = 256;
pub const MOST_HEARD: usize = 64;
/// Signs of other teams that one player is told of at once, sales on the board of the halls, and teams with their people.
pub const MOST_SIGNS: usize = 64;
pub const MOST_SOLD: usize = 8;
pub const MOST_MAKERS: usize = 16;
/// Bytes.
pub const LONGEST_WORLD_NAME: usize = 120;
pub const MOST_TEAMS_TOLD: usize = 64;
/// More than a team can have online.
pub const MOST_PARTY: usize = 16;
/// Chests told at once.
pub const MOST_CHESTS: usize = 64;
/// So far off a player is told which trees and rocks are down, over the ground.
pub const FALLEN_MM: i32 = 600_000;
/// So many at most in one `Fallen`.
pub const MOST_FALLEN: usize = 4000;
/// So far off a player is told what grass burns or is burnt, and so many squares at most.
pub const BURNT_MM: i32 = 400_000;
pub const MOST_BURNT: usize = 1000;
/// So far around them a player is told of worn tracks, and of no more patches than this.
pub const TRACKS_MM: i32 = 100_000;
pub const MOST_TRACKS: usize = 1500;
/// The safe pocket of an expedition holds no more kinds.
pub const MOST_IN_POCKET: usize = 8;

messages! {
    /// From server to client.
    pub enum ServerMessage {
        /// You are in. Never carries the world seed. A known name comes back into its old
        /// `team`. `done` is the number of the last command of this player that was carried
        /// out, 0 if none. `same_run`: no other program of this player has given commands
        /// since the last connection, so the numbers up to `done` mean the same to both
        /// sides. `map` is the hash of the map pack: walking is only predicted
        /// rightly on the same land. `code` lets others into this team. `world` is the number of
        /// the world this is: when it is another than before, the player has crossed over. `scale`
        /// is how many steps of `Pos` a millimetre of the land is in this world.
        1 Welcome {
            player: PlayerId, team: TeamId, step: u64, done: u32, same_run: bool, map: StateHash, code: JoinCode,
            world: u64, scale: u8,
        } Reliable 128;
        /// What became of commands. Sent only when it is safely on the server's disk.
        2 Answers { list: Vec<Answered> } Reliable 2048;
        /// One part of the full state of a site at a tick. See `SnapshotParts`.
        3 SiteSnapshot { site: SiteId, tick: u64, part: u16, parts: u16, bytes: Blob } Reliable PART_BYTES + HEAD;
        /// What was really changed from outside, in the order in which it was done.
        4 SiteChanges { site: SiteId, list: Vec<(u64, SiteChange)> } Reliable LIST_BYTES;
        5 SiteHash { site: SiteId, tick: u64, hash: StateHash } Reliable 32;
        /// Placed things, new to this client, and those that are gone.
        6 Buildings { placed: Vec<Placed>, removed: Vec<EntityId> } Reliable LIST_BYTES;
        /// The whole bag of this player.
        7 Bag { slots: Vec<Option<Stack>> } Reliable 4096;
        /// Bodies at the end of a step. More than fit are spread over several messages, so
        /// keep the newest step of each body. `your_move` is the last number of this
        /// client's `Moves` that is inside `you`, the own body, which is not in the list.
        8 Bodies { step: u64, your_move: u32, you: OwnBody, list: Packed<Body> } Lossy LARGEST_LOSSY;
        9 Events { list: Vec<Event> } Reliable LIST_BYTES;
        /// Everything this team has unlocked, in rising order.
        10 Unlocks { list: Vec<UnlockId> } Reliable 16 * 1024;
        11 Pong { id: u64, step: u64 } Lossy 32;
        /// The server ends the connection, and why, for a person to read. `again`: the
        /// client may come back by itself, for example after a restart.
        /// `end` is the same reason for the program.
        12 Bye { reason: String, again: bool, end: End } Reliable 1024;
        /// No more news of this site: too far away, or nothing of the team is left there.
        13 SiteLeft { site: SiteId } Reliable 8;
        /// How the own team is doing, whenever that changes.
        14 Team { news: TeamNews } Reliable 32 * 1024;
        /// Whether doors and gates are shut now: all that came into sight, right after
        /// `Buildings`, and those that have moved.
        15 Doors { list: Vec<(EntityId, bool)> } Reliable LIST_BYTES;
        /// The answer to `Ask`. Strangers can ask, too, so it holds no names of players. `teams`
        /// are those that were founded, at most `MOST_TEAMS_TOLD`. `private`: the home of one team for good.
        16 World { name: String, teams: Vec<TeamCount>, private: bool } Reliable 512;
        /// Horses and hand carts that came into sight, whose luggage or rider changed, or that
        /// lay down or got up, and those that are gone.
        20 Mounts { step: u64, list: Vec<Mount>, gone: Vec<EntityId> } Reliable LIST_BYTES;
        /// Where those in sight are at the end of a step: the ones that changed, and each
        /// of the others once a second, in case news got lost.
        21 Rides { step: u64, list: Vec<MountPlace> } Lossy LARGEST_LOSSY;
        /// Horse carts on routes: all of the own team, others in sight. New ones, those that
        /// left, arrived, loaded or unloaded, and those that are gone.
        22 Carts { list: Vec<CartSeen>, gone: Vec<EntityId> } Reliable LIST_BYTES;
        /// Routes of the own team: new or changed ones, and those that are gone.
        23 Routes { list: Vec<RouteSeen>, gone: Vec<EntityId> } Reliable LIST_BYTES;
        /// What the players in `Bodies` do, hold and wear, the own one included: all that
        /// came into sight, also those that came back, and those that changed. `step` is when
        /// it became so. In the order of the players.
        24 Doing { step: u64, list: Vec<BodyNews> } Reliable NEWS_BYTES;
        /// Those in sight who have a sword in the hand, at the end of a step, and `you` if there is
        /// a fight around you, with a sword or without. More than fit are spread over several
        /// messages, and `you` is in the one with `part` 0. When the last fight is over, that is said
        /// for another second. `your_move` is the last number of this client's `Moves` and
        /// `Swings` that is inside `you`.
        30 Fighters { step: u64, your_move: u32, part: u8, you: Option<OwnFighter>, list: Packed<Blade> } Lossy LARGEST_LOSSY;
        /// How this player is, whenever that changes: life and the parts of the body, in
        /// hundredths of what is whole. `lies` is the step at which they get up again. `wounds` are the sums of
        /// the `wound` numbers for each part. They walk at `walk_pct` of their usual speed outside a fight, and
        /// run only if `runs`.
        31 Health {
            life: u8, parts: Vec<u8>, lies: Option<u64>, wounds: Vec<u8>, walk_pct: u8, runs: bool,
        } Reliable 48;
        /// Parcels of the own team in sight: those that are new, fell or had something
        /// taken out, and those that are gone.
        32 Parcels { list: Vec<ParcelSeen>, gone: Vec<EntityId> } Reliable LIST_BYTES;
        /// How much food and water the player still has, 0 to 100. Whenever that changes; full until told.
        78 Needs { food: u8, water: u8 } Reliable 8;
        /// What this player fights with and wears, see `PlayerCommand::Equip`. Whenever it changes, and after
        /// `Welcome` unless it is the plain sword and clothes.
        33 Gear { gear: GearCode } Reliable 24;
        /// All the pieces of gear this player owns. Whenever that changes, and after `Welcome` unless there are none.
        43 Pieces { list: Vec<Piece> } Reliable 8 * 1024;
        /// Where the others of the own team are, wherever that is, once a second. Never
        /// anybody of another team. Reliable, so that the last one is never lost.
        35 Mates { list: Vec<Mate> } Reliable 8 * 1024;
        /// The own team's map, whenever something on it changes: the marks, the places that
        /// were found, and the squares of `BUILT_SQUARE_M` metres with something built in them.
        36 TeamMap { marks: Vec<MarkSeen>, found: Vec<(i32, i32)>, built: Vec<(i16, i16)> } Reliable LIST_BYTES;
        /// All barter offers of all teams, whenever they change. The list replaces the one before.
        37 TradeOffers { list: Vec<OfferSeen> } Reliable LIST_BYTES;
        /// At home, to the members of a team, whenever it changes: who of them wants to set
        /// off, why they cannot, and destinations with room for this team.
        38 Party { ready: Vec<PlayerId>, why: Option<Refusal>, open: Vec<StateHash> } Reliable LIST_BYTES;
        /// In a round, whenever it changes. `exits_open` and `ends` are steps of this world,
        /// `leaves` the step at which the exit lets this player out. `chests` are those
        /// within reach of the eye, 10 m: number, item and how many. `danger` is that of the player's group, 0 to 3.
        /// `pocket` is what this player has in the safe pocket.
        39 Round { exits_open: u64, ends: u64, leaves: Option<u64>, danger: u8, chests: Vec<(EntityId, ItemId, u32)>, pocket: Vec<(ItemId, u32)> } Reliable 1024;
        /// All the very rare finds there are just now, whenever anything about them changes.
        /// Everybody learns of them, wherever they are.
        34 Finds { list: Vec<FindSeen> } Reliable 512;
        /// The old machines the team has learned from, by x and z, and the one this player
        /// stands at with how far the search is in percent, whenever that changes.
        40 OldMachines { searched: Vec<(i32, i32)>, at: Option<(i32, i32)>, percent: u8 } Reliable 16 * 1024;
        /// What the own team has seen with its own eyes: the clocks looked at closely, each with whether the eye was
        /// a small one, and for each place it had to find the season it was last there, 0 to 3 from spring.
        82 Discoveries { clocks: Vec<(ClockId, bool)>, places: Vec<(i32, i32, u8)> } Reliable 16 * 1024;
        /// Before a `Bye` with `Crossing`: the other world's server is at `address`, and
        /// `ticket` is the token to come in with. Its next `Bye` with `Crossing` means home.
        45 Abroad { address: String, ticket: String } Reliable 512;
        /// Somebody of the own team said something, the own lines included.
        41 Said { player: PlayerId, name: String, text: String } Reliable 1024;
        /// Somebody of the own team points at a place, oneself included.
        42 Pointed { player: PlayerId, name: String, pos: Pos } Reliable 256;
        /// The game in the wild that is near, at the end of a step. One that is in none of the
        /// newer ones is out of sight or gone.
        44 Game { step: u64, list: Vec<GameSeen> } Lossy LARGEST_LOSSY;
        /// The great fair, plague or siege that is foretold or on, and what of an earlier one
        /// still waits, as the own team stands in it.
        46 Calls { list: Vec<CallSeen> } Reliable 512;
        /// The chests of the big map that are empty and near, whenever that changes: where
        /// each stands. The list replaces the one before.
        47 EmptyChests { at: Vec<Pos> } Reliable 1024;
        /// What an invitation to the own team says now, when that is something else than before: the
        /// code after somebody was sent out, and each `host:port` where this server is found. No places
        /// means that the server doesn't know them, and the player keeps the one they came by.
        53 WayIn { code: JoinCode, places: Vec<String> } Reliable 2048;
        /// What the wall stores of the own team feed and guard, whenever that changes. The list
        /// replaces the one before.
        54 WallStores { list: Vec<WallStoreSeen> } Reliable 32 * 1024;
        /// How the last raid hour went for the own team, once it is over.
        55 RaidReport { report: RaidReport } Reliable 32 * 1024;
        /// The raid of the own team as this player sees it, whenever that changes, and `None` once it is over.
        56 RaidSight { sight: Option<RaidSight> } Reliable 2048;
        /// What only the own team knows of its base, whenever that changes: the floors with a cellar under them and what
        /// lies there, and the clockwork guards that are wound up. Each list replaces the one before.
        66 Hidden { cellars: Vec<(EntityId, Vec<(ItemId, u32)>)>, wound: Vec<EntityId> } Reliable 16 * 1024;
        /// What the own team knows of the ground, whenever that changes: the veins it has found, and whether it knows how
        /// rich each is; the lodes it has found; what its rods said, the oldest first. Each list replaces the one before.
        79 GroundSeen { veins: Vec<(DepositId, bool)>, lodes: Vec<LodeSeen>, heard: Vec<HeardSeen> } Reliable 16 * 1024;
        /// The own rod: what it looks for, and while its player listens until which tick. Whenever that changes.
        80 Rod { seeks: Option<ItemId>, until: Option<u64> } Reliable 64;
        /// The shape of the skin of a Hedgeweaver near the player: the squares of the rectangle that begins at the square
        /// `low`, row by row from south to north, `width` to a row. `at` is the loom, from where it grows. The first
        /// message of a shape has `first`, all but the last `more`. `door`: the square by which this player gets in,
        /// if the passage is open to them. `mine`: a skin of the own team, which lets them under it everywhere.
        87 Cover {
            loom: EntityId, at: Pos, low: (i32, i32), width: u16, first: bool, more: bool, mine: bool,
            door: Option<(i32, i32)>, runs: Vec<SkinRun>,
        } Reliable LIST_BYTES;
        /// How far that skin is: so many of its squares are there, outwards from the loom.
        88 CoverPart { loom: EntityId, now: SkinNow, grown: u32 } Reliable 16;
        /// That skin is gone, or out of sight.
        89 CoverGone { loom: EntityId } Reliable 8;
        /// The signs of other teams on goods and gear that were stolen from them, as far as this player sees them just
        /// now; the last such goods that were sold at a Market Hall, the newest first; and who the people of each team
        /// in either list are. Whenever that changes. Each list replaces the one before.
        72 Signs { seen: Vec<SignSeen>, sold: Vec<SignSold>, makers: Vec<(TeamId, Vec<String>)> } Reliable 16 * 1024;
        /// The clockwork spider of this player that runs or waits for them, whenever that changes; not each time it
        /// moves. `None`: it is gone, or lies there.
        73 Spider { own: Option<SpiderSeen> } Reliable 64;
        /// The bedrolls of the own team, and the one this player wakes beside when struck down: `None` for
        /// where the team began. Whenever that changes, and after `Welcome` unless there are none.
        58 Waking { bed: Option<EntityId>, beds: Vec<(EntityId, Pos)> } Reliable 512;
        /// The players of other teams who stand at the same Market Hall, and what is laid out between them and you.
        74 Deals { list: Vec<DealSeen> } Reliable 16 * 1024;
        /// The public works, whenever one changes. Each list replaces the one before.
        84 Works { list: Vec<WorkSeen> } Reliable 4 * 1024;
        /// Trees and rocks within `FALLEN_MM` that are down: those that fell or came into that reach, and those that
        /// stand again or are out of it. One that is near when it is told for the first time falls just now.
        59 Fallen { list: Vec<Fallen>, up: Vec<Pos> } Reliable LIST_BYTES;
        /// All grass within `BURNT_MM` that burns or is burnt, whenever a square takes fire, goes out or is green again.
        76 Burnt { list: Vec<BurntSeen> } Reliable LIST_BYTES;
        /// All patches within `TRACKS_MM` that carts have worn and this player may know of, whenever one comes, goes
        /// or looks different, and whenever they reach another part of the land.
        83 Tracks { list: Vec<TrackSeen> } Reliable LIST_BYTES;
        /// How the hour of the world was turned, whenever that changes, and after `Welcome` unless it never was.
        77 Hour { hour: HourSeen } Reliable 64;
        /// What the own team is raising, in sight: what is new or had something fitted, and what stands now or was
        /// taken away.
        62 Outlines { list: Vec<OutlineSeen>, gone: Vec<EntityId> } Reliable LIST_BYTES;
        /// All logs of the own team in the rivers, whenever that changes.
        63 Drifts { list: Vec<DriftSeen> } Reliable 16 * 1024;
        /// The tall buildings of all teams, seen from any distance, whenever that changes: which
        /// kind and where it stands, and nothing of its state or what is in it.
        64 Skyline { list: Vec<TallSeen> } Reliable LIST_BYTES;
        /// The answer to `LookOver`, a few seconds old at most.
        75 Overview { overview: FactoryOverview } Reliable 4096;
        /// The Mill Dams in sight, the own ones, and those that change what the river gives a wheel of the own
        /// team; and those wheels. Whenever any of it changes. The lists replace the ones before.
        67 Dams { dams: Vec<DamSeen>, wheels: Vec<WheelSeen> } Reliable 24 * 1024;
        /// The factories of other teams that this player hears, the loudest first, whenever that changes. Empty once
        /// none is within hearing.
        68 Noises { list: Vec<NoiseSeen> } Reliable 32;
        /// Who in sight is small, and who of them just became something else: only what is new to this player. Whoever
        /// was never named is full size.
        85 Sizes { step: u64, list: Vec<SizeNews> } Reliable 4096;
        /// The clockwork apprentices of the own team and those in sight, whenever one of them does something else.
        /// The list replaces the one before.
        69 Apprentices { list: Vec<ApprenticeSeen> } Reliable 8 * 1024;
        /// What somebody says, as in `ClientMessage::Voice`. `here`: on the same map, so `player` is one of
        /// the bodies there; else it is only a number to tell them apart by. `name` comes with the first ones and then now and again, else it is empty.
        60 Voice { player: PlayerId, here: bool, mate: bool, number: u16, name: String, sound: Vec<u8> } Lossy 320;
        /// What is new about the own gear, docs/plan/GEAR.md.
        70 GearNews { news: GearNews } Reliable 8 * 1024;
        /// The gear of others near by, cloth and clouds, whenever one of them changes.
        71 GearSight { sight: GearSight } Reliable 32 * 1024;
    }
}

wire_struct! {
    /// `changed`: it happened just now before this player's eyes, so it is shown as a change.
    #[derive(Copy)]
    pub struct SizeNews { pub player: PlayerId, pub small: bool, pub changed: bool }
}

wire_struct! {
    /// Rich ore deep down that no map shows. `place`: its number in this world.
    pub struct LodeSeen { pub place: u16, pub pos: Pos, pub resource: ResourceId, pub purity_pct: u16, pub site: SiteId }
}

wire_struct! {
    /// What a rod said. Readings with the same `voice` are about the same ore; 0: nothing answered.
    pub struct HeardSeen { pub reading: Reading, pub voice: u8 }
}

/// `FactoryOverview` holds no more lines in each of its lists.
pub const MOST_TROUBLES: usize = 12;

wire_struct! {
    /// A machine or junction of the own team, wherever it stands: it may be out of sight.
    pub struct BuiltAt { pub entity: EntityId, pub kind: BuildKind, pub pos: Pos }
}

wire_enum! {
    /// Why something stands still.
    #[derive(Copy)]
    pub enum Stopped {
        /// For goods or fuel.
        1 Waits {},
        /// Has no room for what it made.
        2 Full {},
        3 NoForce {},
        4 Off {},
        5 NoRecipe {},
        6 PinBroken {},
        /// Of a sorter: no exit is for what has come.
        7 NoExit {},
    }
}

wire_enum! {
    /// What lies behind the last thing that stands.
    pub enum Begins {
        /// Its own state says all.
        1 Itself {},
        2 NobodyBrings {},
        3 TooLittle { from: BuiltAt },
        4 NobodyTakes {},
        5 TakesTooLittle { by: BuiltAt },
        6 FullStore { store: BuiltAt },
        7 WrongGoods { item: ItemId },
        /// Its liquid is there, but nothing brings it as high as its opening.
        8 TooHigh {},
        /// The belt or lift that ends here is slower than others on the way and is at its limit.
        9 SlowPiece { into: BuiltAt },
    }
}

wire_struct! {
    /// A place where trouble begins, and how many machines stand still for it besides itself.
    pub struct TroubleSeen {
        pub at: BuiltAt,
        pub state: Stopped,
        pub about: Option<ItemId>,
        pub begins: Begins,
        pub holds: u32,
    }
}

wire_struct! {
    /// Goods that so many machines wait for, how much of them lies in the stores of the team, and where
    /// the want begins for most.
    pub struct ShortSeen { pub item: ItemId, pub waiting: u32, pub stored: u64, pub from: BuiltAt }
}

wire_struct! {
    /// The whole factory of the own team. In both lists stands first what holds up most.
    #[derive(Default)]
    pub struct FactoryOverview {
        /// All but stores, and those that work now.
        pub machines: u32,
        pub working: u32,
        pub short: Vec<ShortSeen>,
        pub stuck: Vec<TroubleSeen>,
    }
}

wire_struct! {
    /// The apprentice of this stand. It walks from `from` to `to` between the ticks `since` and `until`, or stands
    /// at `to` and faces `from` when they are equal. `legs`, how long its round is, and `minutes`, for which the spring still
    /// lasts, are 0 for other teams, and what it waits for is not told to them either.
    #[derive(Copy)]
    pub struct ApprenticeSeen {
        pub stand: EntityId,
        pub team: TeamId,
        pub from: Pos,
        pub to: Pos,
        pub since: u64,
        pub until: u64,
        pub does: ApprenticeDoes,
        pub holds: Option<ItemId>,
        pub legs: u16,
        pub minutes: u16,
    }
}

wire_struct! {
    #[derive(Copy)]
    pub struct SignSeen { pub on: SignedOn, pub item: ItemId, pub amount: u32, pub maker: TeamId }
}

wire_struct! {
    /// `tick`: when the last of them was sold.
    pub struct SignSold { pub item: ItemId, pub amount: u64, pub maker: TeamId, pub by: String, pub tick: u64 }
}

wire_struct! {
    /// A Mill Dam. `held` is what its sluice holds back, in percent. `forced_until`: the step until which its
    /// team cannot close it again, 0 when it can.
    #[derive(Copy)]
    pub struct DamSeen {
        pub dam: EntityId,
        pub team: TeamId,
        pub held: u8,
        pub forced_until: u64,
    }
}

wire_struct! {
    /// A wheel of the own team that a dam touches, how much of its river it has, in percent, and by which dams:
    /// how much each takes, or gives where `helps`.
    pub struct WheelSeen {
        pub wheel: EntityId,
        pub percent: u8,
        pub by: Vec<DamTouch>,
    }
}

wire_struct! {
    #[derive(Copy)]
    pub struct DamTouch {
        pub dam: EntityId,
        pub team: TeamId,
        pub helps: bool,
        pub percent: u8,
    }
}

wire_struct! {
    /// How the hour of the world was turned: the first four as in `ff_weather::Turned`.
    #[derive(Copy, Default)]
    pub struct HourSeen {
        pub ahead: u64,
        pub run: u64,
        pub from: u64,
        pub storm: u64,
        /// Whether the own team is furthest with the great clock and may turn it, and whether it still rests.
        pub leads: bool,
        pub rests: bool,
    }
}

wire_struct! {
    /// A square of the land, 8 m wide, by its number east and north, and for how many more seconds it burns: 0 is burnt.
    #[derive(Copy)]
    pub struct BurntSeen {
        pub x: i32,
        pub z: i32,
        pub left: u8,
    }
}

wire_struct! {
    /// A patch of 2 m that carts have worn, by its number east and north, and how deep: 1 to 4.
    #[derive(Copy)]
    pub struct TrackSeen {
        pub x: i32,
        pub z: i32,
        pub wear: u8,
    }
}

wire_struct! {
    /// A felled tree or broken rock by its foot, and where it fell to: 0 north, 64 east. `lies`: its trunk is still
    /// there and can be sawn up. Told again when that changes.
    #[derive(Copy)]
    pub struct Fallen {
        pub at: Pos,
        pub turn: u8,
        pub lies: bool,
    }
}

/// Most runs of squares in one message of a skin; a larger skin comes in several.
pub const MOST_SKIN_RUNS: usize = 8000;
/// Most squares across and along the rectangle around a skin.
pub const WIDEST_SKIN: u16 = 1000;

wire_struct! {
    /// Squares side by side in a row of a skin that are alike. `kind`: 0 no skin, 1 skin at `top`, 2 fringe.
    #[derive(Copy)]
    pub struct SkinRun {
        pub count: u16,
        pub kind: u8,
        pub top: i32,
    }
}

wire_enum! {
    #[derive(Copy)]
    pub enum SkinNow {
        1 Grows {},
        2 Woven {},
        3 Opens {},
    }
}

wire_struct! {
    pub struct WallStoreSeen {
        pub store: EntityId,
        /// How strong its walls are: new ones grow while they are fed, hungry ones crumble.
        pub health_pct: u8,
        pub walls: Vec<(StructureId, u32)>,
        /// Hundredths of a piece a day, with `pct` in it.
        pub eats: Vec<(ItemId, u64)>,
        /// 100 is what the walls eat by themselves. The rest is because of the key parts.
        pub pct: u64,
        /// Tier, counted from 1, and how many key parts of it there are.
        pub parts: Vec<(u8, u32)>,
        /// Stores that count as one with this one, itself included.
        pub joined: u32,
        /// The defence tools of its land, and whether each works now.
        pub tools: Vec<(BuildKind, bool)>,
    }
}

wire_struct! {
    /// A key part has a line of its own. `from` is the own machine that lost it, and the tier it works at since.
    #[derive(Copy)]
    pub struct RaidLoot { pub item: ItemId, pub amount: u64, pub part: bool, pub from: Option<(MachineId, u8)> }
}

wire_struct! {
    /// A raider, and what they got home with.
    pub struct RaidTaker { pub name: String, pub goods: Vec<RaidLoot> }
}

wire_struct! {
    #[derive(Default)]
    pub struct RaidReport {
        /// The names of those who raided this team, `None` when nobody did; empty when they never came from their
        /// world.
        pub by: Option<Vec<String>>,
        /// The names of those this team raided; empty when that was in another world.
        pub at: Option<Vec<String>>,
        pub lost: Vec<RaidLoot>,
        pub won: Vec<RaidLoot>,
        /// What the own raiders had in their hands and didn't bring home.
        pub dropped: Vec<RaidLoot>,
        /// Who of the raiders took what of `lost`.
        pub takers: Vec<RaidTaker>,
        pub walls_broken: u32,
        /// Pieces of wall that the own team broke at those it raided.
        pub walls_there: u32,
        /// How much faster the high tiers of the team run now, and for how many more days of play.
        pub bonus_pct: u8,
        pub bonus_days: u8,
    }
}

wire_struct! {
    /// The own team's raid on another. Times are ticks.
    #[derive(Copy, Default)]
    pub struct RaidAttack {
        /// The middle of the raided team's nearest site, at height 0; `None` while it is in another world.
        pub land: Option<Pos>,
        /// This player is a raider there now.
        pub inside: bool,
        /// They fell in this raid and can't go back.
        pub fell: bool,
        /// As many raiders are there as there are defenders, so nobody else gets in now.
        pub full: bool,
        /// From when they may go in, or while inside, may leave.
        pub from: u64,
        /// The value of what they have taken, and the most they can take in this raid.
        pub sack: u64,
        pub most: u64,
        /// When the key part they pull at comes out.
        pub pulled: Option<u64>,
        /// The key part in their hands.
        pub carries: Option<ItemId>,
    }
}

wire_struct! {
    #[derive(Default)]
    pub struct RaidSight {
        pub ends: u64,
        /// The people of the raided team, empty when they are of another world.
        pub foes: Vec<String>,
        pub attack: Option<RaidAttack>,
        /// The own team is raided, and its key part that is out of its machine.
        pub raided: bool,
        pub stolen: Option<ItemId>,
        /// Where a key part lies, and when it goes back by itself.
        pub lying: Vec<(Pos, u64)>,
        /// Damaged walls close by, and what is left of each in percent.
        pub walls: Vec<(EntityId, u8)>,
    }
}

/// So many damaged walls are told at once.
pub const MOST_WALLS: usize = 16;

wire_struct! {
    /// A deer, boar or hare (`kind` 0, 1, 2). `pos` is between its feet, `heading` in 1/65536 of a turn.
    #[derive(Copy)]
    pub struct GameSeen { pub id: u16, pub kind: u8, pub pos: Pos, pub heading: u16, pub fleeing: bool }
}

/// More places than this one server isn't found in.
pub const MOST_PLACES: usize = 8;
const LONGEST_PLACE: usize = 200;

/// `host:port`, with nothing in it that could change an invitation it is copied into.
pub fn is_place(text: &str) -> bool {
    let host = |h: &str| !h.is_empty() && h.bytes().all(|c| c.is_ascii_alphanumeric() || b".-:[]".contains(&c));
    text.len() <= LONGEST_PLACE
        && text.rsplit_once(':').is_some_and(|(h, port)| host(h) && port.parse::<u16>().is_ok_and(|p| p > 0))
}

/// No more of the game is told at once.
pub const MOST_GAME: usize = 48;

wire_struct! {
    pub struct Mate {
        pub player: PlayerId,
        pub name: String,
        pub x: i32,
        pub z: i32,
        pub turn: u16,
        /// How whole they are, in percent: their life or the worst part of their body, whichever is less.
        pub well: u8,
    }
}

wire_struct! {
    /// Places in millimetres. `kind` is one of `ff_api::MARK_KINDS`.
    #[derive(Copy)]
    pub struct MarkSeen { pub id: EntityId, pub x: i32, pub z: i32, pub kind: u8 }
}

wire_struct! {
    #[derive(Copy)]
    pub struct TeamCount { pub members: u8, pub online: u8, pub places: u8 }
}

wire_enum! {
    /// Why a connection ended, for a program to put into its own words. Those from 20 on only a
    /// client finds out by itself; no server sends them.
    #[derive(Copy)]
    pub enum End {
        /// Something else: `Bye::reason` says it.
        1 Other {},
        2 Closed {},
        3 SentAway {},
        4 Elsewhere {},
        5 WorldFull {},
        6 NotYou {},
        7 BadName {},
        8 NoSuchTeam {},
        9 NeedsCode {},
        10 WrongCode {},
        11 TeamFull {},
        20 Version {},
        21 Map {},
        22 Stranger {},
        /// The player goes to another world of this server: connect again at once, with the
        /// same `Hello`.
        23 Crossing {},
    }
}

impl End {
    pub fn number(self) -> u8 {
        self.to_bytes()[0]
    }
}

wire_struct! {
    #[derive(Copy)]
    pub struct FindSeen {
        /// Counted from 1, never used twice in a world.
        pub number: u32,
        /// Its place among the finds of the content.
        pub kind: u16,
        pub pos: Pos,
        /// The tick of the world at which it comes down, and at which it is gone if nobody
        /// has it.
        pub lands: u64,
        pub ends: u64,
        /// Who is on the way to open it, and how far in percent.
        pub holder: Option<TeamId>,
        pub percent: u8,
        /// Whose it is, and for that team how many things still wait in it.
        pub opened: Option<TeamId>,
        pub left: u32,
    }
}

wire_struct! {
    #[derive(Copy)]
    pub struct CallSeen {
        /// Counted from 1, never used twice in a world.
        pub number: u32,
        /// Its place among the calls of the content.
        pub kind: u16,
        pub pos: Pos,
        /// The tick of the world at which it begins and at which it is over.
        pub begins: u64,
        pub ends: u64,
        /// How many of the wanted goods the own team has brought.
        pub given: u32,
        /// Whether the prize is theirs.
        pub answered: bool,
        /// How many things still wait there for them.
        pub left: u32,
        /// Of the wanted goods, made since it was foretold. A whole load earns more.
        pub fresh: u32,
    }
}

/// More calls than this there never are at once.
pub const MOST_CALLS: usize = 4;

/// More finds than this there never are at once.
pub const MOST_FINDS: usize = 8;

wire_struct! {
    /// `step` is when the command was carried out or refused, also for an old answer.
    pub struct Answered { pub number: u32, pub step: u64, pub answer: Answer }
}

wire_struct! {
    /// The own body with everything that is needed to walk on from there.
    #[derive(Copy, Default)]
    pub struct OwnBody {
        pub pos: Pos,
        /// Parts of a millimetre (1/65536) beyond `pos`, and the speed upwards.
        pub rest: (u16, u16, u16),
        pub up: i32,
        /// On a horse or at a hand cart. `pos` is then its place, and it is what moves.
        pub ride: Option<Ride>,
        /// `pos` is that of the clockwork spider they steer, and it is what moves. The body stands at `SpiderSeen::pos`.
        pub crawls: bool,
    }
}

wire_struct! {
    /// The clockwork spider of a player while its spring holds.
    pub struct SpiderSeen {
        /// Its number among the bodies.
        pub spider: PlayerId,
        /// The step in which the spring runs down, as long as it is steered. `None`: it waits.
        pub until: Option<u64>,
        /// How many steps of its spring are left. 0 while it is steered.
        pub left: u32,
        /// Where the own body stands while it is steered, else where the spider waits.
        pub pos: Pos,
    }
}

wire_struct! {
    /// What the player rides or pushes, with all that is needed to move on from there. The
    /// units are those of `ff_animals::Gait`.
    #[derive(Copy)]
    pub struct Ride {
        pub entity: EntityId,
        pub kind: TransportId,
        pub heading: u16,
        pub speed: i32,
        pub rest: (u16, u16, u16),
        pub up: i32,
    }
}

wire_struct! {
    pub struct Mount {
        pub kind: TransportId,
        pub team: TeamId,
        pub place: MountPlace,
        /// Item and amount, in rising order. Only for those who may open it.
        pub luggage: Option<Vec<(ItemId, u32)>>,
        /// Pace, hardiness and room of a horse, in percent of a bought one.
        pub traits: (u8, u8, u8),
        /// A foal: nobody rides or loads it yet.
        pub young: bool,
        /// Only of a clockwork hound.
        pub hound: Option<HoundSeen>,
    }
}

wire_struct! {
    /// What can be seen of what a clockwork hound has in mind.
    #[derive(Copy)]
    pub struct HoundSeen {
        /// Whom it belongs with.
        pub minder: Option<PlayerId>,
        /// 0 it stays, 1 it follows, 2 it fetches.
        pub order: u8,
        /// What is left of its spring, in percent. At 0 it stands still.
        pub wound_pct: u8,
        /// It stands and growls.
        pub growls: bool,
    }
}

wire_struct! {
    /// A factory of another team that is heard: only the eighth of the compass it comes from (0 north, 2 east) and
    /// how strong it is here, 1 to 3. Neither where it is nor whose.
    #[derive(Copy)]
    pub struct NoiseSeen {
        pub way: u8,
        pub strength: u8,
    }
}

wire_struct! {
    /// Logs on their way down a river.
    pub struct DriftSeen {
        /// The slide where they were let go, or the boom if that slide is gone.
        pub from: Pos,
        /// The boom that catches them.
        pub to: Pos,
        pub item: ItemId,
        pub amount: u32,
        /// The step in which they get there. After it they wait at the boom.
        pub there: u64,
    }
}

wire_struct! {
    #[derive(Copy)]
    pub struct TallSeen {
        pub entity: EntityId,
        pub machine: MachineId,
        /// The middle of its floor.
        pub pos: Pos,
        pub turn: u8,
    }
}

wire_struct! {
    pub struct OutlineSeen {
        pub entity: EntityId,
        pub kind: BuildKind,
        /// The middle of its floor.
        pub pos: Pos,
        pub turn: QuarterTurn,
        pub fitted: Vec<(ItemId, u32)>,
    }
}

wire_struct! {
    pub struct ParcelSeen {
        pub entity: EntityId,
        pub pos: Pos,
        /// Item and amount, in rising order.
        pub items: Vec<(ItemId, u32)>,
    }
}

wire_struct! {
    pub struct CartSeen {
        pub entity: EntityId,
        pub kind: TransportId,
        pub team: TeamId,
        /// Ticks and places, with straight lines in between; it stands before the first and
        /// after the last. The own team gets the whole trip, others the next few seconds.
        pub way: Vec<(u64, Pos)>,
        /// It stands longer than it has to.
        pub waits: bool,
        /// Only for the own team, like the next one.
        pub trip: Option<CartTrip>,
    }
}

wire_struct! {
    pub struct CartTrip {
        pub route: EntityId,
        /// The stop where it is, or to which it drives.
        pub stop: u8,
        /// Why it waits: 1 for goods, 2 for room, 3 for what stands in its way, 4 for the train
        /// ahead, 5 for the force of its yard. 0 when it doesn't.
        pub why: u8,
        /// Its goods, and the liquid in its tank last.
        pub luggage: Vec<(ItemId, u32)>,
    }
}

wire_struct! {
    pub struct RouteSeen { pub entity: EntityId, pub stops: Vec<RouteStop> }
}

wire_struct! {
    #[derive(Copy)]
    pub struct OfferSeen { pub yard: EntityId, pub team: TeamId, pub pos: Pos, pub barter: Barter }
}

wire_struct! {
    pub struct DealSeen {
        pub with: PlayerId,
        pub team: TeamId,
        pub name: String,
        /// What the client has laid out for them. `None`: nothing yet.
        pub mine: Option<Vec<(ItemId, u32)>>,
        pub theirs: Option<Vec<(ItemId, u32)>>,
        /// To be named when agreeing.
        pub their_number: u64,
        pub agreed: bool,
        pub they_agreed: bool,
    }
}

wire_struct! {
    #[derive(Copy)]
    pub struct MountPlace {
        pub entity: EntityId,
        pub pos: Pos,
        pub heading: u16,
        /// Millimetres per second along the heading, below 0 when it goes back.
        pub speed: i16,
        pub rider: Option<PlayerId>,
        /// Its rider dropped out: a teammate may take it over.
        pub rider_away: bool,
        pub health_pct: u8,
        /// It lies there and can't be ridden for a while.
        pub down: bool,
    }
}

wire_struct! {
    #[derive(Default)]
    pub struct TeamNews {
        pub stage: StageId,
        /// The last delivery of the last stage is made.
        pub finished: bool,
        pub coins: u64,
        /// The big delivery that ends the stage.
        pub delivery: Vec<Delivery>,
        /// Unlocks for which something was brought, in rising order, with what is still
        /// missing. The others cost what the content says.
        pub begun: Vec<(UnlockId, Vec<(ItemId, u32)>)>,
        /// What the market sells to this team.
        pub offers: Vec<Offer>,
        pub market: MarketNews,
        /// The lessons this team has begun.
        pub lessons: Vec<LessonNews>,
        pub raid: RaidNews,
        /// The trade contract the wharf has for the team.
        pub order: Option<OrderNews>,
        /// The guild clocks this team has brought goods to or mended, in rising order.
        pub clocks: Vec<ClockNews>,
        /// The maker's mark of every team in the world.
        pub crests: Vec<(TeamId, u8)>,
        /// How many parts of the house of the great clock stand in this world, 0 to 5: as many
        /// stages as the leading team has completed. With the fifth the clock runs.
        pub great_clock: u8,
        /// Each team's part of all that was brought to the great clock, in whole percent.
        pub great_shares: Vec<TeamShare>,
        /// Who of the team has trades or has eaten, by player in rising order.
        pub folk: Vec<FolkNews>,
        /// The guilds of everybody in the team who has joined one and their master works, by player in rising order.
        pub guilds: Vec<(PlayerId, Calling)>,
        /// How many belong to the team, whether they are here or not.
        pub members: u8,
        /// What the villages make for the team.
        pub village: VillageNews,
        /// What the team works towards.
        pub aim: Option<Aim>,
    }
}

wire_struct! {
    #[derive(Default)]
    pub struct VillageNews {
        /// In the order in which they were asked for; only the first `most` are brought.
        pub goods: Vec<VillageGood>,
        pub most: u32,
        /// Milestones and great deliveries until there is one more; 0 when there never is.
        pub next_in: u32,
        /// The ticks at which villages that were sent home can make something else.
        pub rest: Vec<u64>,
    }
}

wire_struct! {
    #[derive(Copy)]
    pub struct VillageGood {
        pub item: ItemId,
        /// The chest it is brought to.
        pub store: EntityId,
    }
}

wire_struct! {
    pub struct WorkSeen {
        /// Its number in `GiveForWork`.
        pub work: u8,
        /// Stages that stand, and all of them.
        pub stage: u8,
        pub stages: u8,
        /// Of the stage being built: item, pieces in all, pieces there, hundredths of a coin for a piece.
        pub goods: Vec<(ItemId, u32, u32, u32)>,
    }
}

wire_struct! {
    pub struct OrderNews {
        pub item: ItemId,
        /// Pieces in all, and those due by the half hour.
        pub need: u64,
        pub first: u64,
        pub delivered: u64,
        /// Pieces the machines have made that may be handed over now.
        pub ready: u64,
        pub accepted: bool,
        /// Ranks above the first.
        pub rank: u32,
        /// What the whole order pays.
        pub coins: u64,
        /// The next filled order brings a drawing instead of a part.
        pub drawing: bool,
        /// The tick at which the half that runs ends, and whether it is the second.
        pub half_ends: u64,
        pub second: bool,
        /// The tick until which it can be taken.
        pub accept_ends: u64,
        /// The line whose filled order brought this one, and the line it can open.
        pub follows: Option<ItemId>,
        pub then: Option<ItemId>,
        /// What filling it puts in the bag, and what sold meanwhile earns extra parts.
        pub export: Option<(ItemId, u32)>,
        pub import: Option<(ItemId, u32)>,
        pub imported: u32,
        /// Different calls the team has answered.
        pub honours: u32,
    }
}

wire_struct! {
    #[derive(Copy)]
    pub struct TeamShare {
        pub team: TeamId,
        pub pct: u8,
        /// Stages it has completed: what stands over its home.
        pub built: u8,
    }
}

wire_struct! {
    pub struct FolkNews {
        pub player: PlayerId,
        pub trades: Vec<Trade>,
        /// What was eaten, and the minutes it still lasts.
        pub meal: Option<(ItemId, u16)>,
        pub drink: Option<(ItemId, u16)>,
        /// The numbers of the skills they have, rising.
        pub skills: Vec<u8>,
        /// For each branch the rank, and the tenths of the way to the next one. Empty: no practice yet.
        pub ranks: Vec<(u8, u8)>,
        /// How far skills have grown, also those that were given back: the number of each, rising, and ten times its
        /// grade with the tenths of the way to the next one.
        pub grown: Vec<(u8, u8)>,
    }
}

wire_struct! {
    pub struct ClockNews {
        pub clock: ClockId,
        /// It runs, and it is this team that mended it.
        pub mended: bool,
        /// 1 to 4 as in `GiveForClock`, 0 while the team has not chosen.
        pub bonus: u8,
        /// What is still missing to mend it, or for the bonus now being paid.
        pub missing: Vec<(ItemId, u32)>,
        /// Drawings the team may keep one of. Empty when it has chosen.
        pub drawings: Vec<UnlockId>,
    }
}

wire_struct! {
    /// The raid hour as one team sees it.
    #[derive(Default)]
    pub struct RaidNews {
        /// The hour teams can sign up for or are bound to, 0 when there is none.
        pub hour: u32,
        /// The tick at which it starts.
        pub starts: u64,
        /// Sign-up for it is over.
        pub closed: bool,
        /// Members who agreed.
        pub agreed: Vec<PlayerId>,
        /// How many must agree.
        pub needed: u8,
        /// Enough did: the team takes part.
        pub bound: bool,
        pub raiding: bool,
        pub raided: bool,
        /// The raid in another world that members can cross to, 0 when there is none.
        pub away: u64,
    }
}

wire_struct! {
    pub struct LessonNews {
        pub unlock: UnlockId,
        /// One bit for each task that is done.
        pub done: u32,
        /// For each condition of the open tasks, in order: how many the team has made since
        /// the lesson began, or how many runs. For what isn't
        /// counted: 1 if it was true a moment ago.
        pub have: Vec<u32>,
    }
}

wire_struct! {
    #[derive(Copy)]
    pub struct Delivery { pub item: ItemId, pub all: u32, pub missing: u32 }
}

wire_struct! {
    /// `price` in coins for one piece; `left` pieces today.
    #[derive(Copy)]
    pub struct Offer { pub item: ItemId, pub price: u64, pub left: u32 }
}

wire_struct! {
    /// A good whose price moves: `percent` of its value, and above 100 only for the `fresh`
    /// pieces that the team has made since the last bell.
    #[derive(Copy)]
    pub struct MarketGood { pub item: ItemId, pub percent: u8, pub fresh: u32 }
}

wire_struct! {
    /// The market as one team sees it: the tick of the next bell (zero without a market),
    /// and the coins it still gets in full until then.
    #[derive(Default)]
    pub struct MarketNews { pub next_bell: u64, pub full_left: u64, pub goods: Vec<MarketGood> }
}

wire_enum! {
    pub enum Answer {
        1 Done {},
        2 Refused { why: Refusal },
        /// The number is too old: nobody knows any more what became of it.
        3 Forgotten {},
    }
}

wire_struct! {
    /// Something that was built, with all that a client needs to draw it or connect to it.
    pub struct Placed { pub entity: EntityId, pub team: TeamId, pub site: SiteId, pub shape: Shape }
}

wire_enum! {
    pub enum Shape {
        /// `pos` is the middle of the floor, `turn` counts quarter turns.
        1 Block { kind: BuildKind, pos: Pos, turn: u8 },
        /// A belt, lift or shaft. `points` holds the whole way, both ends included.
        2 Line { kind: TransportId, from: PortRef, to: PortRef, points: Vec<Pos> },
    }
}

wire_struct! {
    #[derive(Copy)]
    pub struct Body {
        pub player: PlayerId,
        pub team: TeamId,
        pub pos: Pos,
        pub turn: u16,
        pub moving: Moving,
        /// As in `Move`.
        pub look_up: i8,
    }
}

/// How a body moves, for its animation. A sum of the constants.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Moving(pub(crate) u8);

impl Moving {
    pub const STANDS: Self = Self(0);
    pub const WALKS: Self = Self(1);
    pub const SPRINTS: Self = Self(2);
    pub const IN_AIR: Self = Self(4);
    pub const CROUCHES: Self = Self(8);
    /// A clockwork spider that has stopped for good.
    pub const LIES: Self = Self(16);

    pub fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl Wire for Moving {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(self.0);
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let flags = r.byte()?;
        if flags < 32 {
            Ok(Self(flags))
        } else {
            Err(Bad::Value)
        }
    }
}

/// Raw bytes. A `Vec<u8>` would write each byte as a number, two bytes from 128 on.
#[derive(Clone, PartialEq, Eq)]
pub struct Blob(pub Vec<u8>);

impl std::fmt::Debug for Blob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Blob({} bytes)", self.0.len())
    }
}

impl Wire for Blob {
    fn put(&self, out: &mut Vec<u8>) {
        (self.0.len() as u64).put(out);
        out.extend_from_slice(&self.0);
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let n = r.length()?;
        Ok(Self(r.bytes(n)?.to_vec()))
    }
}

/// These make as many messages as a list needs, in order.
impl ServerMessage {
    pub fn answers(list: Vec<Answered>) -> impl Iterator<Item = Self> {
        split(list, MOST_COMMANDS, 2048 - HEAD).into_iter().map(|list| Self::Answers { list })
    }

    pub fn site_changes(site: SiteId, list: Vec<(u64, SiteChange)>) -> impl Iterator<Item = Self> {
        let pieces = split(list, MOST_ENTRIES, LIST_BYTES - HEAD);
        pieces.into_iter().map(move |list| Self::SiteChanges { site, list })
    }

    pub fn buildings(placed: Vec<Placed>, removed: Vec<EntityId>) -> impl Iterator<Item = Self> {
        let gone = split(removed, MOST_ENTRIES, LIST_BYTES - HEAD).into_iter();
        let new = split(placed, MOST_ENTRIES, LIST_BYTES - HEAD).into_iter();
        gone.map(|removed| Self::Buildings { placed: Vec::new(), removed })
            .chain(new.map(|placed| Self::Buildings { placed, removed: Vec::new() }))
    }

    pub fn doors(list: Vec<(EntityId, bool)>) -> impl Iterator<Item = Self> {
        split(list, MOST_ENTRIES, LIST_BYTES - HEAD).into_iter().map(|list| Self::Doors { list })
    }

    /// Always at least one, because of the own body.
    pub fn bodies(step: u64, your_move: u32, you: OwnBody, list: Vec<Body>) -> impl Iterator<Item = Self> {
        let mut pieces = packed::split(list, MOST_BODIES, LARGEST_LOSSY - 2 * HEAD);
        if pieces.is_empty() {
            pieces.push(Packed::default());
        }
        pieces.into_iter().map(move |list| Self::Bodies { step, your_move, you, list })
    }

    pub fn mounts(step: u64, list: Vec<Mount>, gone: Vec<EntityId>) -> impl Iterator<Item = Self> {
        let gone = split(gone, MOST_ENTRIES, LIST_BYTES - HEAD).into_iter();
        let new = split(list, MOST_ENTRIES, LIST_BYTES - HEAD).into_iter();
        gone.map(move |gone| Self::Mounts { step, list: Vec::new(), gone }).chain(new.map(move |list| Self::Mounts {
            step,
            list,
            gone: Vec::new(),
        }))
    }

    pub fn rides(step: u64, list: Vec<MountPlace>) -> impl Iterator<Item = Self> {
        let pieces = split(list, MOST_BODIES, LARGEST_LOSSY - HEAD);
        pieces.into_iter().map(move |list| Self::Rides { step, list })
    }

    pub fn carts(list: Vec<CartSeen>, gone: Vec<EntityId>) -> impl Iterator<Item = Self> {
        let gone = split(gone, MOST_ENTRIES, LIST_BYTES - HEAD).into_iter();
        let new = split(list, MOST_ENTRIES, LIST_BYTES - HEAD).into_iter();
        gone.map(|gone| Self::Carts { list: Vec::new(), gone })
            .chain(new.map(|list| Self::Carts { list, gone: Vec::new() }))
    }

    pub fn routes(list: Vec<RouteSeen>, gone: Vec<EntityId>) -> impl Iterator<Item = Self> {
        let gone = split(gone, MOST_ENTRIES, LIST_BYTES - HEAD).into_iter();
        let new = split(list, MOST_ENTRIES, LIST_BYTES - HEAD).into_iter();
        gone.map(|gone| Self::Routes { list: Vec::new(), gone })
            .chain(new.map(|list| Self::Routes { list, gone: Vec::new() }))
    }

    pub fn parcels(list: Vec<ParcelSeen>, gone: Vec<EntityId>) -> impl Iterator<Item = Self> {
        let gone = split(gone, MOST_ENTRIES, LIST_BYTES - HEAD).into_iter();
        let new = split(list, MOST_ENTRIES, LIST_BYTES - HEAD).into_iter();
        gone.map(|gone| Self::Parcels { list: Vec::new(), gone })
            .chain(new.map(|list| Self::Parcels { list, gone: Vec::new() }))
    }

    pub fn outlines(list: Vec<OutlineSeen>, gone: Vec<EntityId>) -> impl Iterator<Item = Self> {
        let gone = split(gone, MOST_ENTRIES, LIST_BYTES - HEAD).into_iter();
        let new = split(list, MOST_ENTRIES, LIST_BYTES - HEAD).into_iter();
        gone.map(|gone| Self::Outlines { list: Vec::new(), gone })
            .chain(new.map(|list| Self::Outlines { list, gone: Vec::new() }))
    }

    pub fn events(list: Vec<Event>) -> impl Iterator<Item = Self> {
        split(list, MOST_ENTRIES, LIST_BYTES - HEAD).into_iter().map(|list| Self::Events { list })
    }

    pub(crate) fn fits(&self) -> bool {
        match self {
            Self::WayIn { code, places } => {
                code.fits() && places.len() <= MOST_PLACES && places.iter().all(|p| is_place(p))
            }
            Self::Answers { list } => list.len() <= MOST_COMMANDS,
            Self::SiteSnapshot { part, parts, bytes, .. } => {
                part < parts && *parts <= MOST_PARTS && bytes.0.len() <= PART_BYTES
            }
            Self::SiteChanges { list, .. } => {
                list.len() <= MOST_ENTRIES && list.windows(2).all(|two| two[0].0 <= two[1].0)
            }
            Self::Buildings { placed, removed } => {
                placed.len() + removed.len() <= MOST_ENTRIES
                    && placed.iter().all(|p| match &p.shape {
                        Shape::Block { turn, .. } => *turn < 4,
                        Shape::Line { points, .. } => (2..=MOST_POINTS).contains(&points.len()),
                    })
            }
            Self::Bag { slots } => slots.len() <= MOST_SLOTS,
            Self::Pieces { list } => list.len() <= MOST_PIECES,
            Self::Sizes { list, .. } => list.len() <= MOST_BODIES,
            Self::GearNews { news } => news.fits(),
            Self::GearSight { sight } => sight.fits(),
            Self::Bodies { list, .. } => list.len() <= MOST_BODIES && list.iter().all(|b| good_look(b.look_up)),
            Self::Doing { step, list } => crate::doing::fits(*step, list),
            Self::Mounts { list, gone, .. } => {
                list.len() + gone.len() <= MOST_ENTRIES
                    && list.iter().all(|m| {
                        let slots = m.luggage.as_ref().map_or(0, Vec::len);
                        slots <= MOST_SLOTS && m.place.health_pct <= 100
                    })
            }
            Self::Carts { list, gone } => {
                let good = |c: &CartSeen| {
                    (1..=MOST_WAY).contains(&c.way.len())
                        && c.way.windows(2).all(|two| two[0].0 <= two[1].0)
                        && c.trip.as_ref().is_none_or(|t| t.luggage.len() <= MOST_SLOTS)
                };
                list.len() + gone.len() <= MOST_ENTRIES && list.iter().all(good)
            }
            Self::Routes { list, gone } => {
                let good =
                    |r: &RouteSeen| r.stops.len() <= MOST_STOPS && r.stops.iter().all(|s| s.via.len() <= MOST_WAY);
                list.len() + gone.len() <= MOST_ENTRIES && list.iter().all(good)
            }
            Self::Parcels { list, gone } => {
                list.len() + gone.len() <= MOST_ENTRIES && list.iter().all(|p| p.items.len() <= MOST_ENTRIES)
            }
            Self::Outlines { list, gone } => {
                list.len() + gone.len() <= MOST_ENTRIES && list.iter().all(|o| o.fitted.len() <= MOST_ENTRIES)
            }
            Self::Overview { overview: o } => o.short.len() <= MOST_TROUBLES && o.stuck.len() <= MOST_TROUBLES,
            Self::Drifts { list } => list.len() <= MOST_DRIFTS,
            Self::Skyline { list } => list.len() <= MOST_TALL && list.iter().all(|t| t.turn < 4),
            Self::Dams { dams, wheels } => {
                dams.len() <= MOST_DAMS
                    && dams.iter().all(|d| d.held <= 100)
                    && wheels.len() <= MOST_WHEELS
                    && wheels.iter().all(|w| w.by.len() <= MOST_TOUCHES && w.by.iter().all(|t| t.percent <= 100))
            }
            Self::Apprentices { list } => list.len() <= MOST_APPRENTICES && list.iter().all(|a| a.since <= a.until),
            Self::Noises { list } => {
                list.len() <= MOST_NOISES && list.iter().all(|n| n.way < 8 && (1..=3).contains(&n.strength))
            }
            Self::TradeOffers { list } => list.len() <= MOST_ENTRIES,
            Self::Rides { list, .. } => list.len() <= MOST_BODIES && list.iter().all(|m| m.health_pct <= 100),
            Self::Events { list } => {
                list.len() <= MOST_ENTRIES
                    && list.iter().all(|e| !matches!(e, Event::Joined { name, .. } if name.len() > LONGEST_NAME_BYTES))
            }
            Self::Fighters { list, .. } => crate::fight::fits(list),
            Self::Health { life, parts, wounds, walk_pct, .. } => {
                parts.len() == crate::PARTS
                    && wounds.len() == crate::PARTS
                    && parts.iter().chain([life, walk_pct]).all(|p| *p <= 100)
            }
            Self::Needs { food, water } => *food <= 100 && *water <= 100,
            Self::Gear { gear } => ff_combat::Gear::from_code(*gear).is_some(),
            Self::Doors { list } => list.len() <= MOST_ENTRIES,
            Self::Calls { list } => list.len() <= MOST_CALLS,
            Self::Finds { list } => list.len() <= MOST_FINDS && list.iter().all(|f| f.percent <= 100),
            Self::OldMachines { searched, percent, .. } => searched.len() <= MOST_ENTRIES && *percent <= 100,
            Self::Discoveries { clocks, places } => {
                clocks.len() <= MOST_ENTRIES && places.len() <= MOST_ENTRIES && places.iter().all(|p| p.2 < 4)
            }
            Self::Said { name, text, .. } => name.len() <= LONGEST_NAME_BYTES && text.len() <= crate::MOST_SAID_BYTES,
            Self::Pointed { name, .. } => name.len() <= LONGEST_NAME_BYTES,
            Self::Mates { list } => {
                list.len() <= MOST_MATES && list.iter().all(|m| m.name.len() <= LONGEST_NAME_BYTES && m.well <= 100)
            }
            Self::TeamMap { marks, found, built } => {
                marks.len() <= ff_api::MOST_MARKS
                    && marks.iter().all(|m| m.kind < ff_api::MARK_KINDS)
                    && found.len() <= MOST_FOUND
                    && built.len() <= MOST_BUILT_SQUARES
            }
            Self::Game { list, .. } => list.len() <= MOST_GAME && list.iter().all(|a| a.kind < ff_api::GAME_KINDS),
            Self::Unlocks { list } => list.len() <= MOST_ENTRIES && crate::kinds::rising(list.iter()),
            Self::Team { news } => {
                let n = &news;
                let lists = [
                    n.delivery.len(),
                    n.begun.len(),
                    n.offers.len(),
                    n.lessons.len(),
                    n.clocks.len(),
                    n.market.goods.len(),
                ];
                lists.iter().all(|n| *n <= MOST_WANTED)
                    && news.lessons.iter().all(|l| l.have.len() <= MOST_WANTED)
                    && crate::kinds::rising(news.lessons.iter().map(|l| l.unlock))
                    && news.begun.iter().all(|(_, missing)| missing.len() <= MOST_WANTED)
                    && crate::kinds::rising(news.begun.iter().map(|b| b.0))
                    && (news.clocks.iter())
                        .all(|c| c.bonus <= 4 && c.missing.len() <= MOST_WANTED && c.drawings.len() <= MOST_WANTED)
                    && crate::kinds::rising(news.clocks.iter().map(|c| c.clock))
                    && news.folk.len() <= MOST_WANTED
                    && (news.folk.iter()).all(|f| {
                        f.trades.len() <= 2
                            && f.skills.len() <= 250
                            && f.ranks.len() <= ff_content::BRANCHES.len()
                            && crate::kinds::rising(f.grown.iter().map(|g| g.0))
                            && f.grown.iter().all(|g| g.1 <= ff_content::GRADES * 10 + 9)
                    })
                    && crate::kinds::rising(news.folk.iter().map(|f| f.player))
                    && news.guilds.len() <= MOST_WANTED
                    && crate::kinds::rising(news.guilds.iter().map(|g| g.0))
                    && news.guilds.iter().all(|g| g.1.is_possible())
            }
            Self::Bye { reason, .. } => reason.len() <= LONGEST_REASON,
            Self::Abroad { address, ticket } => address.len() <= crate::LONGEST_ADDRESS && ticket.len() <= 128,
            Self::World { name, teams, .. } => name.len() <= LONGEST_WORLD_NAME && teams.len() <= MOST_TEAMS_TOLD,
            Self::Welcome { code, .. } => code.fits(),
            Self::Party { ready, open, .. } => ready.len() <= MOST_PARTY && crate::kinds::rising(open.iter()),
            Self::Round { chests, pocket, .. } => chests.len() <= MOST_CHESTS && pocket.len() <= MOST_IN_POCKET,
            Self::EmptyChests { at } => at.len() <= MOST_CHESTS,
            Self::Cover { width, runs, .. } => {
                (1..=WIDEST_SKIN).contains(width) && runs.len() <= MOST_SKIN_RUNS && runs.iter().all(|r| r.kind <= 2)
            }
            Self::Fallen { list, up } => list.len() + up.len() <= MOST_FALLEN,
            Self::Hour { hour: h } => [h.ahead, h.run, h.from, h.storm].iter().all(|n| *n <= 1 << 47),
            Self::Burnt { list } => list.len() <= MOST_BURNT,
            Self::Tracks { list } => list.len() <= MOST_TRACKS && list.iter().all(|t| (1..=4).contains(&t.wear)),
            Self::WallStores { list } => {
                let lists = |s: &WallStoreSeen| s.walls.len().max(s.eats.len()).max(s.parts.len()).max(s.tools.len());
                list.len() <= MOST_STORES && list.iter().all(|s| s.health_pct <= 100 && lists(s) <= MOST_WANTED)
            }
            Self::Hidden { cellars, wound } => {
                cellars.len() <= MOST_CELLARS && cellars.iter().all(|c| c.1.len() <= 256) && wound.len() <= MOST_WOUND
            }
            Self::GroundSeen { veins, lodes, heard } => {
                veins.len() <= MOST_VEINS
                    && lodes.len() <= MOST_LODES
                    && lodes.iter().all(|l| (1..=1000).contains(&l.purity_pct))
                    && heard.len() <= MOST_HEARD
                    && heard.iter().all(|h| h.reading.is_possible())
            }
            Self::Signs { seen, sold, makers } => {
                let name = |n: &String| n.len() <= LONGEST_NAME_BYTES;
                seen.len() <= MOST_SIGNS
                    && sold.len() <= MOST_SOLD
                    && sold.iter().all(|s| name(&s.by))
                    && makers.len() <= MOST_MAKERS
                    && makers.iter().all(|(_, people)| people.len() <= MOST_FOES && people.iter().all(name))
            }
            Self::Waking { beds, .. } => beds.len() <= MOST_BEDS,
            Self::Works { list } => list.len() <= MOST_WORKS && list.iter().all(|w| w.goods.len() <= MOST_WORK_GOODS),
            Self::Deals { list } => {
                let lot = |l: &Option<Vec<(ItemId, u32)>>| l.as_ref().is_none_or(|l| l.len() <= ff_api::MOST_DEALT);
                list.len() <= MOST_DEALS
                    && list.iter().all(|d| d.name.len() <= LONGEST_NAME_BYTES && lot(&d.mine) && lot(&d.theirs))
            }
            Self::RaidReport { report: r } => {
                let names = |n: &Vec<String>| n.len() <= MOST_FOES && n.iter().all(|n| n.len() <= LONGEST_NAME_BYTES);
                [&r.lost, &r.won, &r.dropped].iter().all(|l| l.len() <= MOST_LOOT)
                    && r.by.iter().chain(&r.at).all(names)
                    && r.takers.len() <= MOST_TAKERS
                    && r.takers.iter().all(|t| t.name.len() <= LONGEST_NAME_BYTES && t.goods.len() <= MOST_TAKEN)
            }
            Self::RaidSight { sight } => sight.as_ref().is_none_or(|s| {
                s.foes.len() <= MOST_FOES
                    && s.foes.iter().all(|n| n.len() <= LONGEST_NAME_BYTES)
                    && s.lying.len() <= 2
                    && s.walls.len() <= MOST_WALLS
                    && s.walls.iter().all(|w| w.1 <= 100)
            }),
            Self::Voice { name, sound, .. } => {
                name.len() <= LONGEST_NAME_BYTES && sound.len() <= crate::MOST_VOICE_BYTES
            }
            Self::Rod { .. }
            | Self::SiteHash { .. }
            | Self::Pong { .. }
            | Self::SiteLeft { .. }
            | Self::Spider { .. }
            | Self::CoverPart { .. }
            | Self::CoverGone { .. } => true,
        }
    }
}
