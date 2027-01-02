//! What the engine reads: filled by a server connection or by the made-up land.

use crate::apprentices::Shown;
use crate::fights::{Health, Sword};
use crate::floating::Drift;
use crate::hands::Hands;
use crate::near::{around, Index};
use crate::walker::Walker;
use ff_animals::carts::{self, Built as _};
use ff_api::{
    ApprenticeDoes, BodySize, Box3, BuildKind, Calling, Deposit, DepositId, EntityId, Event, GroundAct, Guild,
    GuildAct, PlayerCommand, PlayerId, PortRef, Refusal, RouteStop, SiteId, Solids as _, Stack, TeamId,
    APPRENTICE_STAND, GATHER_REACH_MM, MILL_DAM, SLUICE_STEP,
};
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_building::{Building, Built, Plan, Shape};
use ff_content::{Ability, Does, Gift, Knack, Skill};
use ff_content::{
    Amounts, Content, ItemId, MachineId, MachineKind, Source, TransportId, TransportKind, Unlock, UnlockId,
};
use ff_hands::{Section, What};
use ff_protocol::{
    ApprenticeSeen, BodyNews, CallSeen, CartTrip, DamSeen, End, FactoryOverview, FindSeen, FolkNews, HeardSeen,
    JoinCode, LodeSeen, MarkSeen, Mate, Moving, OfferSeen, RaidReport, RaidSight, SignSeen, SignSold, SpiderSeen,
    Swing, TallSeen, TeamCount, TeamNews, WallStoreSeen, WheelSeen, LOOK_UP_DEGREES,
};
use ff_terrain::{Cleared, Felled, Map};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

// The world has the last word on these; here they only let the ghost say it early. They
// must be those of `crates/world/src/commands.rs`.
pub(crate) const HAND_REACH_MM: u64 = 6000;
const BUILD_REACH_MM: u64 = 25_000;
const DEPOSIT_DEPTH_MM: u32 = 3000;
/// Nothing real is farther outside the map, higher or longer.
const MARGIN_MM: i64 = 100_000;
const HIGHEST_MM: i64 = 2_000_000;
const LONGEST_LINE_MM: u64 = 1_000_000;

/// How the connection is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum State {
    Connecting,
    /// Everything that is there from the beginning has arrived: body, bag, what is near.
    Playing,
    /// Over, and why, for a person to read.
    Ended(String),
}

/// What [`Client::happened`](crate::Client::happened) tells.
#[derive(Clone, Debug)]
pub enum Happened {
    Event(Event),
    /// A wish of the own player that was carried out.
    Did(PlayerCommand),
}

/// What happened. The engine reads them once, in order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Note {
    /// Something built came into sight, or was just built.
    Built {
        entity: EntityId,
        team: TeamId,
        shape: Shape,
    },
    /// It is out of sight or gone.
    Gone {
        entity: EntityId,
    },
    /// A door or gate has moved. New ones are open.
    Door {
        entity: EntityId,
        shut: bool,
    },
    /// The wish with this number was carried out.
    Done {
        number: u32,
    },
    /// It was not, and nothing has changed.
    Refused {
        number: u32,
        why: Refusal,
    },
    /// Nobody can say whether the wish with this number was carried out: the same player
    /// has played from another place meanwhile. It is not tried again.
    NotKnown {
        number: u32,
    },
    Event(Event),
}

/// At home, before setting off into a round.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Party {
    /// Those of the own team who want to set off.
    pub ready: Vec<PlayerId>,
    /// Why they can't although they want to.
    pub why: Option<Refusal>,
    pub open: Vec<ff_base::StateHash>,
}

/// What the server tells of the round one is in.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RoundNews {
    /// Steps of the round's world, as in `Health`.
    pub exits_open: u64,
    pub ends: u64,
    /// When the exit lets this player out.
    pub leaves: Option<u64>,
    /// How much the guards are after this player's group, 0 to 3.
    pub danger: u8,
    /// Those within 10 m: number, item and how many. `PlayerCommand::Take` takes from one.
    pub chests: Vec<(EntityId, ItemId, u32)>,
    /// What is in the safe pocket. `PlayerCommand::Pocket` moves things there and back.
    pub pocket: Vec<(ItemId, u32)>,
}

/// The own body.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Me {
    /// `None` until the server has let us in.
    pub player: Option<PlayerId>,
    /// Where to draw the feet right now, in millimetres: x east, y up, z north.
    pub feet: [f64; 3],
    /// Where they are in the simulation, at the end of the last step.
    pub pos: Pos,
    /// Millimetres per second.
    pub speed: Pos,
    pub on_ground: bool,
    /// 1/65536 of a turn, clockwise from north.
    pub turn: u16,
    /// What the player rides or pushes. It is where the player is.
    pub riding: Option<EntityId>,
    /// Degrees, below 0 down: as others see it.
    pub look_up: f32,
    /// What others see the player do, at the same moment as theirs.
    pub does: BodyNews,
}

/// A horse or a hand cart.
#[derive(Clone, PartialEq, Debug)]
pub struct Vehicle {
    pub entity: EntityId,
    pub kind: TransportId,
    pub team: TeamId,
    /// Where to draw its feet or wheels right now, in millimetres.
    pub feet: [f64; 3],
    /// In the simulation, as far as we know.
    pub pos: Pos,
    /// 1/65536 of a turn, clockwise from north.
    pub heading: u16,
    /// Millimetres per second, below 0 when it goes back.
    pub speed: i32,
    pub rider: Option<PlayerId>,
    /// The rider dropped out: a teammate may take it over.
    pub rider_away: bool,
    pub health_pct: u8,
    /// It lies there. Everybody may open it, nobody can ride it.
    pub down: bool,
    /// What a horse was bred to, and whether it is still a foal.
    pub traits: ff_animals::Traits,
    pub young: bool,
    /// What a clockwork hound has in mind.
    pub hound: Option<ff_protocol::HoundSeen>,
    /// `None` when it isn't ours to look into.
    pub luggage: Option<Vec<Stack>>,
}

/// A deer, boar or hare (`kind` 0, 1, 2). `feet` in millimetres, `heading` in 1/65536 of a turn.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Animal {
    pub id: u16,
    pub kind: u8,
    pub feet: [f64; 3],
    pub heading: u16,
    pub fleeing: bool,
}

/// A horse cart on a route, with its driver and horse.
#[derive(Clone, PartialEq, Debug)]
pub struct Cart {
    pub entity: EntityId,
    pub kind: TransportId,
    pub team: TeamId,
    /// Where to draw its wheels right now, in millimetres.
    pub feet: [f64; 3],
    pub heading: u16,
    /// Millimetres per second.
    pub speed: f64,
    /// It stands longer than it has to.
    pub waits: bool,
    /// For the own team: route, stop and load.
    pub trip: Option<CartTrip>,
}

/// Somebody else's body.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Other {
    pub player: PlayerId,
    pub team: TeamId,
    pub feet: [f64; 3],
    pub turn: u16,
    pub moving: Moving,
    /// Degrees, below 0 down.
    pub look_up: f32,
    /// What they do, hold and wear. `since` is a tick, never later than that of `Client::moment`.
    pub does: BodyNews,
}

impl Other {
    /// Where they are, in whole millimetres.
    pub(crate) fn spot(&self) -> Pos {
        Pos::new(self.feet[0] as i32, self.feet[1] as i32, self.feet[2] as i32)
    }
}

/// A line of chat of the own team. `serial` rises with each one.
#[derive(Clone, Debug)]
pub struct Said {
    pub serial: u32,
    pub player: PlayerId,
    pub name: String,
    pub text: String,
    /// Microseconds since it came.
    pub age_us: u64,
}

/// A place somebody of the own team points at, in millimetres.
#[derive(Clone, Debug)]
pub struct Point {
    pub player: PlayerId,
    pub name: String,
    pub pos: Pos,
    pub age_us: u64,
}

/// Players whose pointing shows at once.
const MOST_POINTED: usize = 16;
/// Lines of chat that are kept.
const MOST_LINES: usize = 50;
/// A place pointed at shows for so long.
pub const POINT_US: u64 = 12_000_000;

/// Something happened at an own thing that can't wait. In millimetres.
#[derive(Clone, Copy, Debug)]
pub struct Alarm {
    pub kind: AlarmKind,
    pub thing: EntityId,
    pub pos: Pos,
    pub age_us: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AlarmKind {
    /// A wall is struck.
    Wall,
    /// A wall is broken: there is a way through.
    Breach,
    /// A defence tool rang.
    Rang,
    /// The key part was pulled out of this machine.
    Stolen,
}

/// An alarm shows in the world for so long.
const ALARM_US: u64 = 25_000_000;
const MOST_ALARMS: usize = 8;

/// What the own team said and pointed at, and the alarms at its base.
#[derive(Default)]
pub struct Talk {
    pub alarms: Vec<Alarm>,
    pub lines: Vec<Said>,
    /// At most one for each player and name: the newest.
    pub points: Vec<Point>,
    /// The own skills that rest, with the time left.
    pub rests: BTreeMap<u8, u64>,
    /// How long the own hands rest that were lent to a machine.
    pub hands_rest: u64,
    heard: u32,
}

impl Talk {
    pub fn said(&mut self, player: PlayerId, name: String, text: String) {
        if self.lines.len() >= MOST_LINES {
            self.lines.remove(0);
        }
        self.heard = self.heard.wrapping_add(1);
        self.lines.push(Said { serial: self.heard, player, name, text, age_us: 0 });
    }

    pub fn pointed(&mut self, player: PlayerId, name: String, pos: Pos) {
        // What the own senses find has names of its own, so that one doesn't wipe out the other.
        self.points.retain(|p| p.player != player || p.name != name);
        // A server can name any number of players.
        if self.points.len() >= MOST_POINTED {
            self.points.remove(0);
        }
        self.points.push(Point { player, name, pos, age_us: 0 });
    }

    pub fn alarm(&mut self, kind: AlarmKind, thing: EntityId, pos: Pos) {
        self.alarms.retain(|a| (a.kind, a.thing) != (kind, thing));
        // What is broken is no longer only struck.
        if kind == AlarmKind::Breach {
            self.alarms.retain(|a| (a.kind, a.thing) != (AlarmKind::Wall, thing));
        }
        if self.alarms.len() >= MOST_ALARMS {
            self.alarms.remove(0);
        }
        self.alarms.push(Alarm { kind, thing, pos, age_us: 0 });
    }

    pub fn pass(&mut self, us: u64) {
        for alarm in &mut self.alarms {
            alarm.age_us = alarm.age_us.saturating_add(us);
        }
        self.alarms.retain(|a| a.age_us < ALARM_US);
        for line in &mut self.lines {
            line.age_us = line.age_us.saturating_add(us);
        }
        for point in &mut self.points {
            point.age_us = point.age_us.saturating_add(us);
        }
        self.points.retain(|p| p.age_us < POINT_US);
        self.rests.values_mut().for_each(|left| *left = left.saturating_sub(us));
        self.rests.retain(|_, left| *left > 0);
        self.hands_rest = self.hands_rest.saturating_sub(us);
    }
}

/// The own team's map as the server last told it. Places in millimetres.
#[derive(Clone, Default, Debug)]
pub struct TeamMap {
    pub marks: Vec<MarkSeen>,
    pub found: Vec<(i32, i32)>,
    /// By squares of `BUILT_SQUARE_M` metres.
    pub built: Vec<(i16, i16)>,
}

/// What the own team knows of the ground, as the server last told it.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct KnownGround {
    /// The veins it has found, and whether it knows how rich each is.
    pub veins: BTreeMap<DepositId, bool>,
    pub lodes: Vec<LodeSeen>,
    /// The oldest first.
    pub heard: Vec<HeardSeen>,
}

/// The own rod.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct OwnRod {
    pub seeks: Option<ItemId>,
    /// While the player stands and listens: until which tick.
    pub until: Option<u64>,
}

/// Something of the own team that is being raised by hand.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Outline {
    pub kind: BuildKind,
    /// The middle of its floor.
    pub pos: Pos,
    pub turn: u8,
    pub fitted: BTreeMap<ItemId, u32>,
}

/// Goods on the ground that wait to be taken.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Parcel {
    pub pos: Pos,
    /// Item and amount, in rising order.
    pub items: Vec<(ItemId, u32)>,
}

/// Rocks that come down a chute: from where, how far, and the tick at which the first begin to run.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rockfall {
    pub top: Pos,
    pub to: Pos,
    pub begins: u64,
}

/// The size of one player as last told.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Sized {
    pub small: bool,
    pub before: bool,
    /// The tick of the last change seen, 0 for never.
    pub changed: u64,
}

pub struct View {
    pub content: Arc<Content>,
    pub land: Arc<Map>,
    pub state: State,
    /// Once it is over: why, for a program.
    pub over: Option<End>,
    /// The player was in the world, so a broken line is one that was lost.
    pub came_in: bool,
    /// Who is small or was: only those the server named.
    pub(crate) sizes: BTreeMap<PlayerId, Sized>,
    /// Its name and its teams, as the server told before it let us in.
    pub world: Option<(String, Vec<TeamCount>)>,
    /// It is the home of one team for good. Told with its name.
    pub private: bool,
    pub player: Option<PlayerId>,
    pub team: TeamId,
    pub walker: Walker,
    /// What the player wants to do with a sword in the hand: the last `Fight`, unless a `Move` came after it.
    pub swing: Option<Swing>,
    /// Buttons that were down since the last step, also those that no longer are.
    pub pressed: u8,
    /// The own sword is in the hand.
    pub armed: bool,
    pub swords: Vec<Sword>,
    pub health: Health,
    /// Food and water, 0 to 100.
    pub needs: (u8, u8),
    /// What the own player fights with and wears: weapon, head, body, limbs, as `ff_combat` counts them.
    pub gear: ff_api::GearCode,
    /// The pieces of gear the own player owns.
    pub pieces: Vec<ff_api::Piece>,
    /// What is fitted to gear, and the clouds near by.
    pub kit: crate::Kit,
    /// In steps of 3 degrees, as in `ff_protocol::Move`.
    pub look_up: i8,
    /// Of the own player.
    pub does: BodyNews,
    pub others: Vec<Other>,
    /// All in sight, the own one included.
    pub vehicles: Vec<Vehicle>,
    pub carts: Vec<Cart>,
    /// Where the pictures have the carts, trains and barges: feet in millimetres and heading. They are
    /// drawn a little behind their news, and who rides along is shown with what is seen.
    pub drawn_carts: BTreeMap<EntityId, DrawnCart>,
    /// The game in the wild that is near.
    pub animals: Vec<Animal>,
    /// Of the own team.
    pub routes: BTreeMap<EntityId, Vec<RouteStop>>,
    /// Barter offers of all teams, by yard.
    pub offers: BTreeMap<EntityId, OfferSeen>,
    /// Those of the own team in sight.
    pub parcels: BTreeMap<EntityId, Parcel>,
    pub outlines: BTreeMap<EntityId, Outline>,
    pub drifts: Vec<Drift>,
    /// The tall buildings of all teams, however far.
    pub skyline: Vec<TallSeen>,
    pub overview: Option<FactoryOverview>,
    /// The Mill Dams it knows of, and the own wheels that dams touch.
    pub dams: BTreeMap<EntityId, DamSeen>,
    /// The clockwork apprentices it knows of, by their stands.
    pub apprentices: BTreeMap<EntityId, Shown>,
    pub wheels: BTreeMap<EntityId, WheelSeen>,
    /// Factories of others that are heard.
    pub noises: Vec<ff_protocol::NoiseSeen>,
    /// On the made-up land without a server, where everything is set up at once.
    pub alone: bool,
    /// The old machines the team has learned from, by x and z.
    pub searched: BTreeSet<(i32, i32)>,
    /// The one the player stands at, and how far the search is in percent.
    pub searching: Option<((i32, i32), u8)>,
    pub clocks_seen: BTreeSet<(ff_content::ClockId, bool)>,
    pub places_seen: BTreeMap<(i32, i32), u8>,
    pub building: Building,
    pub camera: crate::camera::Camera,
    /// The same things to point at, and what the player holds.
    pub hands: Hands,
    /// Where to find machines and belts quickly.
    pub index: Index,
    pub slots: Vec<Option<Stack>>,
    /// What the team has unlocked. `None` on the made-up land: everything.
    pub unlocks: Option<BTreeSet<UnlockId>>,
    /// Coins, stage, deliveries and offers of the team.
    pub progress: TeamNews,
    /// The very rare finds there are just now.
    pub finds: Vec<FindSeen>,
    /// The great fair, plague or siege there is just now.
    pub calls: Vec<CallSeen>,
    /// Where a key part lies on the ground, as the raid news last told it.
    pub part_lies: Option<Pos>,
    /// The others of the own team, wherever they are.
    pub mates: Vec<Mate>,
    pub team_map: TeamMap,
    /// `None`: there is nothing to find here, and every vein is on the map.
    pub ground: Option<KnownGround>,
    pub rod: OwnRod,
    pub talk: Talk,
    pub voices: crate::voices::Voices,
    /// What the player heals a wound with now, on which part, and the step at which it works.
    pub treating: Option<(ItemId, u8, u64)>,
    /// Which mate the player treats now, with what, on which part, and the step at which it works.
    pub nursing: Option<(PlayerId, ItemId, u8, u64)>,
    /// What lifted along at the last heave at something heavy.
    pub heaved: Option<(EntityId, ff_api::Help)>,
    /// Lets others into the team. Empty before the server has let us in, and without one.
    pub join_code: JoinCode,
    /// Where the server says others find it. Empty when it doesn't.
    pub places: Vec<String>,
    /// The newest address of this server for the next time, once it told one.
    pub found: Arc<Mutex<Option<String>>>,
    /// Counts the changes of `unlocks`, `progress` and `join_code`.
    pub learned: u64,
    /// At home: who of the team wants to set off.
    pub party: Option<Party>,
    /// In a round.
    pub round: Option<RoundNews>,
    /// Where the chests of the big map stand that are empty, as far as the server told.
    pub empty_chests: Vec<Pos>,
    /// Trees and rocks that are down, as far as we were told, and where each fell to.
    pub fallen: BTreeMap<(i32, i32, i32), u8>,
    /// Their feet.
    pub felled: Felled,
    /// The feet of those whose trunks lie there and can be sawn up.
    pub trunks: Felled,
    /// Rocks that come down near by, or lie there since a moment ago.
    pub rockfalls: Vec<Rockfall>,
    /// Grass that burns or is burnt near by, by the number of the square of 8 m: the tick at which it goes out.
    pub burnt: BTreeMap<(i32, i32), u64>,
    /// Patches of 2 m near by that carts have worn, by their number: how deep, 1 to 4.
    pub tracks: BTreeMap<(i32, i32), u8>,
    /// How the hour of the world was turned, and whether the own team may.
    pub hour: ff_protocol::HourSeen,
    /// What the wall stores of the own team feed and guard.
    pub wall_stores: Vec<WallStoreSeen>,
    /// What lies in the cellars of the own team, by the floor above. Of others nobody is told.
    pub cellars: BTreeMap<EntityId, Vec<(ItemId, u32)>>,
    /// The clockwork spider that runs or waits for this player.
    pub spider: Option<SpiderSeen>,
    /// The other spiders in sight.
    pub spiders: Vec<Other>,
    /// The own guard posts that are wound up.
    pub wound: BTreeSet<EntityId>,
    /// The signs of other teams that this player sees on what was stolen.
    pub signs: Vec<SignSeen>,
    /// The last signed goods that were sold at a Market Hall, the newest first.
    pub signs_sold: Vec<SignSold>,
    /// The people of the teams whose signs those are.
    pub makers: BTreeMap<TeamId, Vec<String>>,
    /// Floors of others that sounded solid, or were emptied, in the raid that goes on.
    pub solid: BTreeSet<EntityId>,
    /// How the last raid hour went, once there has been one.
    pub raid_report: Option<RaidReport>,
    /// The raid that goes on now, as this player sees it.
    pub raid_sight: Option<RaidSight>,
    /// The bedroll this player wakes beside, and all of the own team.
    pub waking: (Option<EntityId>, Vec<(EntityId, Pos)>),
    pub deals: Vec<ff_protocol::DealSeen>,
    pub works: Vec<ff_protocol::WorkSeen>,
    /// The team's shelf of blueprints, as the server last told it: name and text.
    pub team_blueprints: BTreeMap<String, String>,
    /// Who struck this player down the last time.
    pub fell_by: Option<PlayerId>,
    pub notes: Vec<Note>,
    /// Wishes not yet answered, by their numbers.
    pub asked: BTreeMap<u32, PlayerCommand>,
    /// What happened in the last update, for whoever must not take the notes away.
    pub happened: Vec<Happened>,
}

/// Who shows this apprentice its round just now.
fn teacher(a: &ApprenticeSeen) -> Option<PlayerId> {
    match a.does {
        ApprenticeDoes::Watches { player } => Some(player),
        _ => None,
    }
}

impl View {
    /// A length of the own body, in steps.
    pub(crate) fn own(&self, mm: u64) -> u64 {
        mm * self.walker.factor(&self.land) as u64
    }

    pub fn new(content: Arc<Content>, land: Arc<Map>) -> Self {
        Self {
            content,
            land,
            state: State::Connecting,
            over: None,
            came_in: false,
            sizes: BTreeMap::new(),
            world: None,
            private: false,
            player: None,
            team: TeamId(0),
            walker: Walker::default(),
            swing: None,
            pressed: 0,
            armed: false,
            swords: vec![],
            health: Health::default(),
            needs: (100, 100),
            gear: <_>::default(),
            pieces: vec![],
            kit: <_>::default(),
            look_up: 0,
            does: BodyNews::nothing(PlayerId(0)),
            others: vec![],
            carts: vec![],
            drawn_carts: BTreeMap::new(),
            routes: BTreeMap::new(),
            offers: BTreeMap::new(),
            parcels: BTreeMap::new(),
            outlines: BTreeMap::new(),
            drifts: vec![],
            skyline: vec![],
            overview: None,
            dams: BTreeMap::new(),
            apprentices: BTreeMap::new(),
            wheels: BTreeMap::new(),
            noises: vec![],
            alone: false,
            searched: BTreeSet::new(),
            clocks_seen: BTreeSet::new(),
            places_seen: BTreeMap::new(),
            searching: None,
            vehicles: vec![],
            animals: vec![],
            building: Building::new(),
            camera: Default::default(),
            hands: Hands::default(),
            index: Index::default(),
            slots: vec![],
            unlocks: Some(BTreeSet::new()),
            progress: TeamNews::default(),
            finds: vec![],
            calls: vec![],
            part_lies: None,
            mates: vec![],
            team_map: TeamMap::default(),
            ground: None,
            rod: OwnRod::default(),
            talk: Talk::default(),
            voices: Default::default(),
            treating: None,
            nursing: None,
            heaved: None,
            join_code: JoinCode::default(),
            places: vec![],
            found: Arc::default(),
            learned: 0,
            party: None,
            round: None,
            empty_chests: Vec::new(),
            fallen: BTreeMap::new(),
            burnt: BTreeMap::new(),
            tracks: BTreeMap::new(),
            hour: Default::default(),
            rockfalls: vec![],
            felled: Felled::new(),
            trunks: Felled::new(),
            wall_stores: Vec::new(),
            cellars: BTreeMap::new(),
            spider: None,
            spiders: Vec::new(),
            wound: BTreeSet::new(),
            solid: BTreeSet::new(),
            signs: Vec::new(),
            signs_sold: Vec::new(),
            makers: BTreeMap::new(),
            raid_report: None,
            raid_sight: None,
            waking: Default::default(),
            deals: Vec::new(),
            works: Vec::new(),
            team_blueprints: BTreeMap::new(),
            fell_by: None,
            notes: vec![],
            asked: BTreeMap::new(),
            happened: vec![],
        }
    }

    /// The player is in another world now. What was built has been hidden already; what
    /// the keys hold stays.
    pub fn leave_world(&mut self) {
        let input = self.walker.input;
        let fresh = Self::new(self.content.clone(), self.land.clone());
        self.walker = fresh.walker;
        self.walker.input = input;
        self.sizes.clear();
        (self.swing, self.pressed, self.armed) = (None, 0, false);
        (self.swords, self.others, self.vehicles, self.carts) = (vec![], vec![], vec![], vec![]);
        (self.hands, self.index, self.slots, self.routes) = (fresh.hands, fresh.index, vec![], fresh.routes);
        (self.health, self.does, self.part_lies) = (fresh.health, fresh.does, None);
        (self.treating, self.nursing, self.heaved) = (None, None, None);
        self.parcels = fresh.parcels;
        self.outlines = fresh.outlines;
        self.drifts = fresh.drifts;
        self.skyline = fresh.skyline;
        self.overview = None;
        (self.unlocks, self.progress) = (fresh.unlocks, fresh.progress);
        (self.party, self.round) = (None, None);
        self.empty_chests.clear();
        self.stand_again();
        self.wall_stores.clear();
        self.forget_hidden();
        (self.raid_report, self.raid_sight) = (None, None);
        (self.waking, self.fell_by) = Default::default();
        (self.ground, self.rod) = Default::default();
        self.deals.clear();
        self.works.clear();
        self.team_blueprints.clear();
        self.talk.alarms.clear();
        self.learned += 1;
    }

    /// The land without what is felled.
    pub fn cleared(&self) -> Cleared<'_> {
        Cleared { map: &self.land, felled: &self.felled }
    }

    /// The server tells anew what is hidden.
    pub fn forget_hidden(&mut self) {
        self.cellars.clear();
        (self.spider, self.walker.crawls) = (None, None);
        self.spiders.clear();
        self.wound.clear();
        self.solid.clear();
        self.signs.clear();
        self.signs_sold.clear();
        self.makers.clear();
    }

    /// Whether a cellar could lie under this, as everybody can see.
    pub(crate) fn could_hide(&self, shape: &Shape) -> bool {
        ff_building::may_hide_cellar(&self.content, &*self.land, shape)
    }

    /// Nothing is known to be down any more.
    pub fn stand_again(&mut self) {
        self.fallen.clear();
        self.rockfalls.clear();
        self.burnt.clear();
        self.tracks.clear();
        self.hour = Default::default();
        self.felled.clear();
        self.trunks.clear();
    }

    pub fn end(&mut self, why: End, words: String) {
        (self.over, self.state) = (Some(why), State::Ended(words));
    }

    /// The guild of the own player, and those of the others in the team.
    pub fn guilds(&self) -> (Option<Guild>, Vec<Guild>) {
        let mine = self.player.and_then(|p| self.guild_of(p));
        let others = self.progress.guilds.iter().filter(|(p, _)| Some(*p) != self.player);
        (mine, others.filter_map(|(_, c)| c.main).collect())
    }

    /// The guild of the own player, or of a teammate.
    pub fn guild_of(&self, player: PlayerId) -> Option<Guild> {
        self.calling_of(player)?.main
    }

    /// The guilds and master works of the own player, or of a teammate. `None`: they never joined one.
    pub fn calling_of(&self, player: PlayerId) -> Option<&Calling> {
        self.progress.guilds.iter().find(|(p, _)| *p == player).map(|(_, c)| c)
    }

    /// What the guilds of the own player and their master works give, as the world has it.
    fn gifts(&self) -> impl Iterator<Item = &Gift> {
        let side_rank = self.content.balance.get("guild_side_rank").map_or(3, |n| (*n).clamp(0, 5) as u8);
        let crafts = self.player.and_then(|p| self.calling_of(p)).into_iter().flat_map(move |c| c.crafts(side_rank));
        crafts.filter_map(|c| Some(self.content.guild(c.guild)?.gifts(c.marks))).flatten()
    }

    /// Where the own seat on a cart is drawn: with the cart, not where the last news put us.
    fn seat(&self) -> Option<[f64; 3]> {
        let ride = self.walker.riding?;
        let (feet, heading) = self.cart_drawn(self.carts.iter().find(|c| c.entity == ride.entity)?);
        Some(on_deck(feet, heading, ride.seat?.into()))
    }

    pub(crate) fn cart_drawn(&self, cart: &Cart) -> ([f64; 3], u16) {
        self.drawn_carts.get(&cart.entity).map_or((cart.feet, cart.heading), |d| (d.feet, d.heading))
    }

    /// The server puts who rides along on the seats its cart has by the news. They are moved to the
    /// same seat of the cart as it is drawn. Deck height tells them from who stands beside it.
    pub(crate) fn seat_others(&mut self) {
        let own = self.carts.iter().filter(|c| c.team == self.team);
        let carts: Vec<_> = own.map(|c| (c.feet, c.heading, self.cart_drawn(c))).collect();
        for other in self.others.iter_mut().filter(|o| o.team == self.team) {
            let at = other.feet;
            let seat = carts.iter().find_map(|&(feet, heading, drawn)| {
                let near = |seat: &u16| {
                    let s = on_deck(feet, heading, (*seat).into());
                    (s[0] - at[0]).hypot(s[2] - at[2]) < 400.0 && (s[1] - at[1]).abs() < 400.0
                };
                (0..ff_animals::SEATS as u16).find(near).map(|seat| on_deck(drawn.0, drawn.1, seat.into()))
            });
            other.feet = seat.unwrap_or(at);
        }
    }

    pub fn me(&self) -> Me {
        let w = &self.walker;
        let speed = |a: i32, b: i32| (b - a) * STEPS_PER_SECOND as i32;
        Me {
            player: self.player,
            feet: self.seat().unwrap_or_else(|| w.feet()),
            pos: w.pos,
            speed: Pos::new(speed(w.before.x, w.pos.x), speed(w.before.y, w.pos.y), speed(w.before.z, w.pos.z)),
            on_ground: match &w.riding {
                Some(r) => r.gait.up == 0 && r.gait.y == 0,
                // Whoever grabbed a ladder in a jump keeps a part of a millimetre of it.
                None => w.motion.up == 0,
            },
            turn: w.input.turn,
            riding: w.riding.map(|r| r.entity),
            look_up: (self.look_up * LOOK_UP_DEGREES).into(),
            does: self.does,
        }
    }

    pub fn show(&mut self, entity: EntityId, built: Built) {
        let (team, site, shape) = (built.team, built.site, built.shape.clone());
        if !self.believable(&shape) {
            return;
        }
        self.hide(entity);
        if self.building.show(&self.content, entity, built) {
            self.index.add(&self.content, site, entity, &shape);
            let what = match shape.clone() {
                Shape::Block { kind, pos, turn } => What::Block { kind, pos, turn },
                Shape::Line { kind, from, to, points } => What::Line { kind, from, to, points },
            };
            self.hands.scene.add(&self.content, entity, what);
            self.notes.push(Note::Built { entity, team, shape });
        }
    }

    /// Farther out nothing can be, and sums would no longer fit their numbers.
    pub fn in_the_world(&self, p: Pos) -> bool {
        let edge = i64::from(self.land.land().corner_mm().unsigned_abs()) + MARGIN_MM;
        [p.x, p.y, p.z].iter().all(|v| i64::from(*v).abs() <= edge.max(HIGHEST_MM))
    }

    /// A hostile server could otherwise let us fill the memory with one endless belt.
    fn believable(&self, shape: &Shape) -> bool {
        let near = |p: &Pos| self.in_the_world(*p);
        match shape {
            Shape::Block { pos, .. } => near(pos),
            Shape::Line { points, .. } => {
                let long = around(points).is_some_and(|b| b.low.distance(b.high) > LONGEST_LINE_MM);
                points.iter().all(near) && !long
            }
        }
    }

    pub fn hide(&mut self, entity: EntityId) {
        if let Some(built) = self.building.get(entity) {
            self.index.remove(&self.content, entity, &built.shape);
            self.hands.scene.remove(entity);
            self.hands.grip.forget(entity);
        }
        if self.building.remove(&self.content, entity).is_some() {
            self.notes.push(Note::Gone { entity });
        }
    }

    /// A wall that is open is a broken one.
    pub fn set_door(&mut self, entity: EntityId, shut: bool) {
        let changed = if self.building.is_door(entity) {
            self.building.set_door(entity, shut)
        } else {
            self.building.set_broken(entity, !shut)
        };
        if changed {
            self.notes.push(Note::Door { entity, shut });
        }
    }

    /// What nothing may be built into, as far as it is known here: everybody's body, and horses
    /// and hand carts of the own team or with a rider.
    pub(crate) fn bodies(&self) -> Vec<Box3> {
        let feet = |o: &Other| Pos::new(o.feet[0] as i32, o.feet[1] as i32, o.feet[2] as i32);
        let others = self.others.iter().map(feet);
        let ours = |v: &&Vehicle| v.team == self.team || v.rider.is_some();
        let vehicles = self.vehicles.iter().filter(ours).map(|v| ff_animals::body(v.pos, self.land.scale()));
        others.chain([self.walker.pos]).map(|at| ff_players::body(at, self.land.scale())).chain(vehicles).collect()
    }

    pub fn count(&self, item: ItemId) -> u32 {
        self.slots.iter().flatten().filter(|s| s.item == item).map(|s| s.amount).sum()
    }

    pub fn unlocked(&mut self, list: &[UnlockId]) {
        self.unlocks = Some(list.iter().copied().collect());
        self.learned += 1;
    }

    /// What the trades, the skills, the guilds, the meal and the drink of the own player change.
    pub(crate) fn own_knack(&self) -> Knack {
        let mut knack = self.folk_knack();
        if self.kit.arm.holds.is_some() {
            // as the world has it: slower with something in the claw
            let pct = self.content.balance.get("arm_claw_walk_pct").map_or(100, |v| (*v).clamp(0, 100) as u32);
            knack.walk_pct = knack.walk_pct * pct / 100;
        }
        // haste and chill as the world counts them, for as long as it says they last
        let under = |does: Does| self.kit.under.iter().find(|u| u.0 == does as u8).map_or(0, |u| u.1);
        let paced = (100 + under(Does::Haste).min(100)).saturating_sub(under(Does::Chill).min(80));
        knack.walk_pct = knack.walk_pct * paced / 100;
        // hungry or thirsty, as the world counts it: the fight ahead of the server has to see the slow breath too
        let number = |name: &str, or: i64| self.content.balance.get(name).map_or(or, |v| *v);
        if i64::from(self.needs.0.min(self.needs.1)) < number("needs_low_pct", 25) {
            knack.breath_pct = knack.breath_pct * number("needs_low_breath_pct", 70) as u32 / 100;
        }
        knack
    }

    fn folk_knack(&self) -> Knack {
        // In the order of the world, as each step rounds down.
        let folk = self.own_folk();
        let trades = folk.into_iter().flat_map(|f| &f.trades).filter_map(|t| self.content.trade(*t));
        let fare = folk.into_iter().flat_map(|f| [f.meal, f.drink]).flatten();
        let fare = fare.filter_map(|(item, _)| Some(&self.content.fare(item)?.knack));
        let skills = self.own_skills().map(|s| s.knack(|| self.own_grade(s.number)));
        let guilds = self.gifts().map(|g| &g.knack);
        let mut all = trades.chain(fare).chain(skills).chain(guilds).fold(Knack::default(), |all, one| all.and(one));
        all.walk_pct = all.walk_pct * self.feet_pct() / 100;
        all
    }

    /// The own gear or what is on has changed: the own body may walk at another pace.
    pub(crate) fn refit(&mut self) {
        self.walker.knack = self.own_knack();
    }

    pub fn team_news(&mut self, news: TeamNews) {
        self.progress = news;
        self.walker.knack = self.own_knack();
        self.learned += 1;
    }

    pub fn join_code(&mut self, code: JoinCode) {
        self.join_code = code;
        self.learned += 1;
    }

    /// Does something that the team has unlocked give this?
    fn may(&self, gives: impl Fn(&Unlock) -> bool) -> Result<(), Refusal> {
        let Some(have) = &self.unlocks else { return Ok(()) };
        let found = have.iter().filter_map(|u| self.content.unlock(*u)).any(gives);
        found.then_some(()).ok_or(Refusal::NotUnlocked {})
    }

    fn may_have(&self, kind: &BuildKind) -> Result<(), Refusal> {
        self.may(|u| match kind {
            BuildKind::Machine { id } => u.machines.contains(id),
            BuildKind::Junction { id } | BuildKind::Vehicle { id } => u.transports.contains(id),
            BuildKind::Structure { id } => u.structures.contains(id),
        })
    }

    /// Something of the own team, close enough to touch.
    /// How far a signal rope reaches, in millimetres.
    pub fn signal_reach(&self) -> u64 {
        self.content.balance.get("signal_reach").map_or(40, |n| (*n).max(0) as u64) * 1000
    }

    /// Whether this is a hand crank.
    pub(crate) fn is_crank(&self, entity: EntityId) -> bool {
        let built = self.building.get(entity).map(|b| &b.shape);
        let Some(Shape::Block { kind: BuildKind::Machine { id }, .. }) = built else { return false };
        self.content.machine(*id).is_some_and(|m| m.source == Some(ff_content::Source::Hand))
    }

    fn touch(&self, entity: EntityId, reach_mm: u64) -> Result<&Built, Refusal> {
        let built = self.building.get(entity).ok_or(Refusal::NoSuchThing {})?;
        if built.team != self.team {
            return Err(Refusal::NotYours {});
        }
        match self.building.distance(&self.content, entity, self.walker.pos) {
            Some(far) if far <= reach_mm => Ok(built),
            _ => Err(Refusal::TooFar {}),
        }
    }

    /// As the world has it: so many floors' worth of what the floor is made of.
    fn cellar_price(&self, floor: EntityId) -> Amounts {
        let times = self.most("cellar_costs_floors") as u32;
        let floor = self.building.cost(&self.content, floor).unwrap_or_default();
        floor.into_iter().map(|(item, n)| (item, n.saturating_mul(times))).collect()
    }

    pub(crate) fn is_dam(&self, entity: EntityId) -> bool {
        self.is_structure(entity, MILL_DAM)
    }

    pub(crate) fn is_apprentice_stand(&self, entity: EntityId) -> bool {
        self.is_structure(entity, APPRENTICE_STAND)
    }

    fn is_structure(&self, entity: EntityId, id_of: &str) -> bool {
        self.building.get(entity).is_some_and(|b| {
            let Shape::Block { kind: BuildKind::Structure { id }, .. } = b.shape else { return false };
            self.content.structure(id).is_some_and(|s| s.id == id_of)
        })
    }

    /// Where this block stands, and its quarter turns.
    pub(crate) fn stands_at(&self, entity: EntityId) -> Option<(Pos, u8)> {
        match self.building.get(entity)?.shape {
            Shape::Block { pos, turn, .. } => Some((pos, turn)),
            Shape::Line { .. } => None,
        }
    }

    /// The apprentice of an own stand in reach, if it was told.
    fn own_apprentice(&self, stand: EntityId) -> Result<Option<ApprenticeSeen>, Refusal> {
        self.touch(stand, self.own(HAND_REACH_MM))?;
        if !self.is_apprentice_stand(stand) || self.building.is_broken(stand) {
            return Err(Refusal::NotPossibleHere {});
        }
        Ok(self.apprentices.get(&stand).map(|a| a.now))
    }

    /// What the use key asks of the apprentice of this stand: that it watches, or that it has seen enough.
    pub(crate) fn teaching(&self, stand: EntityId) -> PlayerCommand {
        let shows =
            self.apprentices.get(&stand).and_then(|a| teacher(&a.now)).is_some_and(|by| Some(by) == self.player);
        PlayerCommand::Teach { stand, on: !shows }
    }

    /// Winds it with a Winding Spring out of the bag where there is one and room for it, else by hand.
    pub(crate) fn winding(&self, stand: EntityId) -> PlayerCommand {
        let lasts = self.content.balance.get("apprentice_spring_minutes").map_or(60, |n| *n as u16);
        let room = self.apprentices.get(&stand).is_none_or(|a| a.now.minutes <= lasts);
        let spring = self.content.find_item("speed_spring").is_some_and(|i| self.count(i) > 0);
        PlayerCommand::Wind { stand, spring: spring && room }
    }

    /// So much a Mill Dam can hold back, in percent.
    pub(crate) fn dam_most(&self) -> u8 {
        self.content.balance.get("dam_most_pct").map_or(75, |n| (*n).clamp(0, 100) as u8)
    }

    /// What one press of a key asks of the sluice of this dam: a step up or down, and of another team's dam, down
    /// means all the way open.
    pub(crate) fn sluice_step(&self, dam: EntityId, up: bool) -> PlayerCommand {
        let held = self.dams.get(&dam).map_or(0, |d| d.held);
        let most = self.dam_most();
        let own = self.building.get(dam).is_some_and(|b| b.team == self.team);
        let held = match up {
            true => held.saturating_add(SLUICE_STEP).min(most),
            false if own => held.saturating_sub(SLUICE_STEP),
            false => 0,
        };
        PlayerCommand::Sluice { dam, held }
    }

    /// As in the world, but for what only the server knows: whose land it stands on.
    fn sluice(&self, dam: EntityId, held: u8) -> Result<(), Refusal> {
        let built = self.building.get(dam).filter(|_| self.is_dam(dam)).ok_or(Refusal::NoSuchThing {})?;
        if self.building.distance(&self.content, dam, self.walker.pos).is_none_or(|far| far > self.own(HAND_REACH_MM)) {
            return Err(Refusal::TooFar {});
        }
        if held > self.dam_most() || !held.is_multiple_of(SLUICE_STEP) {
            return Err(Refusal::Invalid {});
        }
        if self.building.is_broken(dam) {
            return Err(Refusal::NotPossibleHere {});
        }
        let seen = self.dams.get(&dam).ok_or(Refusal::NoSuchThing {})?;
        if seen.held == held {
            return Err(Refusal::Invalid {});
        }
        if built.team == self.team {
            if held > seen.held && (seen.forced_until != 0 || self.progress.raid.raided) {
                return Err(Refusal::Busy {});
            }
            return Ok(());
        }
        if held != 0 {
            return Err(Refusal::NotYours {});
        }
        let takes = |w: &WheelSeen| w.by.iter().any(|t| t.dam == dam && !t.helps);
        self.wheels.values().any(takes).then_some(()).ok_or(Refusal::NotPossibleHere {})
    }

    pub(crate) fn size(&self, kind: &BuildKind) -> Result<Pos, Refusal> {
        let c = &self.content;
        let size = match *kind {
            BuildKind::Machine { id } => c.machine(id).map(|m| m.size),
            BuildKind::Junction { id } => c.transport(id).map(|t| t.size),
            BuildKind::Vehicle { .. } => return Err(Refusal::NotPossibleHere {}),
            BuildKind::Structure { id } => c.structure(id).map(|s| s.size),
        };
        size.ok_or(Refusal::NoSuchThing {})
    }

    /// Checks something to build and says what it takes.
    pub fn plan(&self, command: &PlayerCommand) -> Result<Plan, Refusal> {
        let (content, land) = (&*self.content, &*self.land);
        match command {
            PlayerCommand::Place { kind, pos, turn } => {
                let space = Box3::standing(*pos, self.size(kind)?, turn.get());
                if space.distance(self.walker.pos) > self.build_reach() {
                    return Err(Refusal::TooFar {});
                }
                self.may_have(kind)?;
                if let Some(work) = ff_terrain::VeinWork::of(content, kind) {
                    land.vein_to_work(content, work, *pos).ok_or(Refusal::NotPossibleHere {})?;
                }
                if !land.has_its_river(content, kind, *pos) {
                    return Err(Refusal::NotPossibleHere {});
                }
                let bodies = self.bodies();
                let site = land.site_at(pos.x, pos.z);
                let plan = self.building.plan_block(
                    content,
                    &self.cleared(),
                    &bodies,
                    self.team,
                    site,
                    kind,
                    *pos,
                    turn.get(),
                );
                let plan = match (plan, kind) {
                    // Onto a belt: what it shows and costs is the junction.
                    (Err(Refusal::Blocked {}), BuildKind::Junction { id }) => {
                        let (on, new) = ((self.team, site), EntityId(u32::MAX));
                        self.building
                            .plan_onto_belt(content, &self.cleared(), &bodies, on, *id, *pos, turn.get(), new)?
                            .block
                    }
                    (plan, _) => plan?,
                };
                self.deposit(kind, &space)?;
                if let BuildKind::Machine { id } = kind {
                    ff_factory::takes(content, *id)?;
                    let machine = content.machine(*id).ok_or(Refusal::NoSuchThing {})?;
                    if machine.source == Some(Source::Water) && !land.turns_a_wheel(&space) {
                        return Err(Refusal::NotPossibleHere {});
                    }
                }
                Ok(plan)
            }
            PlayerCommand::PlaceLine { kind, from, to, via } => {
                self.may(|u| u.transports.contains(kind))?;
                let plan = self.building.plan_line(content, &self.cleared(), self.team, *kind, *from, *to, via)?;
                let near = |end: &PortRef| {
                    let port = self.building.port(content, *end);
                    port.is_some_and(|p| p.pos.within(self.walker.pos, self.build_reach()))
                };
                if !near(from) && !near(to) {
                    return Err(Refusal::TooFar {});
                }
                if self.taken(*from) || self.taken(*to) {
                    return Err(Refusal::PortTaken {});
                }
                Ok(plan)
            }
            _ => Err(Refusal::Invalid {}),
        }
    }

    /// The own one is already where the player is.
    pub fn add_vehicle(&mut self, mut v: Vehicle) {
        match &self.walker.riding {
            Some(r) if r.entity == v.entity => {
                (v.feet, v.pos, v.rider) = (self.walker.feet(), self.walker.pos, self.player);
                (v.heading, v.speed, v.rider_away) = (r.gait.heading, r.gait.mm_per_s(self.land.scale()), false);
            }
            // Got off a moment ago.
            _ if v.rider == self.player => v.rider = None,
            _ => {}
        }
        self.vehicles.push(v);
    }

    pub fn vehicle(&self, entity: EntityId) -> Option<&Vehicle> {
        self.vehicles.iter().find(|v| v.entity == entity)
    }

    /// Whether a horse or hand cart can be put here, and what it costs.
    fn new_vehicle(&self, kind: TransportId, pos: Pos) -> Result<Amounts, Refusal> {
        let known = self.content.transport(kind).ok_or(Refusal::NoSuchThing {})?;
        if ff_animals::body(pos, self.land.scale()).distance(self.walker.pos) > self.own(BUILD_REACH_MM) {
            return Err(Refusal::TooFar {});
        }
        self.may(|u| u.transports.contains(&kind))?;
        if !ff_animals::is_mount(&self.content, kind) {
            return Err(Refusal::NotPossibleHere {});
        }
        let limits = ff_animals::Rules::new(&self.content, self.land.scale())
            .map_err(|_| Refusal::NotPossibleHere {})?
            .limits(&self.content, kind);
        let pos =
            ff_animals::put_down(&self.content, &limits, kind, pos, &*self.land).ok_or(Refusal::NotPossibleHere {})?;
        let space = ff_animals::body(pos, self.land.scale());
        let free = self.vehicles.iter().all(|v| !ff_animals::body(v.pos, self.land.scale()).overlaps(&space));
        if !free
            || !ff_animals::fits(pos, &limits, &*self.land, &(&self.cleared(), &self.building))
            || !ff_animals::free_way(self.walker.pos, pos, self.land.scale(), &(&self.cleared(), &self.building))
        {
            return Err(Refusal::Blocked {});
        }
        Ok(known.build_cost.clone())
    }

    /// The same for something to do with one that is there. `None` if it is no such thing.
    fn use_vehicle(&self, command: &PlayerCommand) -> Option<Result<(), Refusal>> {
        let (entity, reach) = match *command {
            PlayerCommand::Mount { entity } => (entity, 0),
            PlayerCommand::Heel { hound } => (hound, self.own(HAND_REACH_MM)),
            PlayerCommand::Remove { entity } => (entity, self.build_reach()),
            PlayerCommand::Take { entity, .. } | PlayerCommand::Put { entity, .. } => (entity, self.own(HAND_REACH_MM)),
            _ => return None,
        };
        let mount = matches!(command, PlayerCommand::Mount { .. });
        if let Some(cart) = self.carts.iter().find(|c| mount && c.entity == entity) {
            return Some(self.board(cart));
        }
        let Some(v) = self.vehicle(entity) else {
            let bids = mount || matches!(command, PlayerCommand::Heel { .. });
            return bids.then_some(Err(Refusal::NoSuchThing {}));
        };
        let hands = matches!(command, PlayerCommand::Take { .. } | PlayerCommand::Put { .. });
        let me = self.walker.pos;
        let far = if mount {
            !ff_animals::in_reach(me, v.pos, &*self.land)
        } else {
            ff_animals::body(v.pos, self.land.scale()).distance(me) > reach
        };
        // On an expedition only whoever brought it may, and the server says so.
        Some(if mount && v.hound.is_some() || v.hound.is_none() && matches!(command, PlayerCommand::Heel { .. }) {
            Err(Refusal::NotPossibleHere {})
        } else if v.team != self.team && !(hands && v.down) {
            Err(Refusal::NotYours {})
        } else if far {
            Err(Refusal::TooFar {})
        } else if matches!(command, PlayerCommand::Put { .. }) && v.young {
            Err(Refusal::NotPossibleHere {})
        } else if !hands && (v.down || v.rider.is_some() && !(mount && v.rider_away))
            || mount && v.young
            || mount && self.walker.riding.is_some()
            || matches!(command, PlayerCommand::Remove { .. }) && v.health_pct < 100
        {
            Err(Refusal::Busy {})
        } else {
            match *command {
                PlayerCommand::Put { item, amount, .. } => self.hold(item, amount),
                PlayerCommand::Take { item, amount, .. } => {
                    let inside = v.luggage.iter().flatten().find(|s| s.item == item).map_or(0, |s| s.amount);
                    (inside >= amount).then_some(()).ok_or(Refusal::NotEnoughItems {})
                }
                _ => Ok(()),
            }
        })
    }

    /// Whether we can ride along on it.
    fn board(&self, cart: &Cart) -> Result<(), Refusal> {
        self.reach_cart(cart, ff_animals::BOARD_MM)?;
        let round = cart.trip.as_ref().and_then(|t| self.routes.get(&t.route)).ok_or(Refusal::NotYours {})?;
        if round.iter().any(|s| self.foreign(s.yard)) {
            return Err(Refusal::NotPossibleHere {});
        }
        self.walker.riding.is_none().then_some(()).ok_or(Refusal::Busy {})
    }

    /// The own player used a skill. What it found is pointed out.
    pub fn skill_used(&mut self, skill: u8, pos: Pos, rest: u16) {
        self.talk.rests.insert(skill, u64::from(rest) * 1_000_000);
        let finds = self.content.skill(skill).is_some_and(|s| s.ability == Some(Ability::Scan));
        if let Some(player) = self.player.filter(|_| finds && self.in_the_world(pos)) {
            self.talk.pointed(player, "an old machine".into(), pos);
        }
    }

    /// The own player lent a machine a hand for so many seconds. After that the hands rest.
    pub fn hand_lent(&mut self, seconds: u16) {
        let rest = self.far("lend_hand_rest_s", 90);
        self.talk.hands_rest = (u64::from(seconds) + rest) * 1_000_000;
    }

    /// The own skills.
    fn own_skills(&self) -> impl Iterator<Item = &Skill> {
        self.own_folk().into_iter().flat_map(|f| &f.skills).filter_map(|n| self.content.skill(*n))
    }

    /// How far a skill of the own player has grown.
    fn own_grade(&self, skill: u8) -> u8 {
        self.own_folk().and_then(|f| f.grown.iter().find(|g| g.0 == skill)).map_or(0, |g| g.1 / 10)
    }

    fn own_folk(&self) -> Option<&FolkNews> {
        self.player.and_then(|p| self.progress.folk.iter().find(|f| f.player == p))
    }

    /// Whether the own player has a skill or a master work that gives this.
    pub fn able(&self, ability: Ability) -> bool {
        self.own_skills().any(|s| s.ability == Some(ability)) || self.gifts().any(|g| g.ability == Some(ability))
    }

    /// A balance number that is a length, or the usual one.
    fn far(&self, number: &str, usual: u64) -> u64 {
        self.content.balance.get(number).map_or(usual, |n| *n as u64)
    }

    /// The same as the own skills change it.
    fn own_number(&self, number: &str, usual: u64) -> u64 {
        Content::tuned(self.own_skills(), |n| self.own_grade(n), number, self.far(number, usual))
    }

    /// How far off the own player builds, as in the world.
    pub fn build_reach(&self) -> u64 {
        let more = if self.able(Ability::LongArm) { self.own(self.own_number("skill_reach_mm", 0)) } else { 0 };
        more.max(self.own(BUILD_REACH_MM))
    }

    /// Whether one of our horses would hear a call.
    fn call_horse(&self) -> Result<(), Refusal> {
        if self.walker.riding.is_some() {
            return Err(Refusal::Busy {});
        }
        // The own hound may have something to do, too; that only the server knows.
        if self.vehicles.iter().any(|v| v.hound.is_some_and(|h| h.minder == self.player && h.wound_pct > 0)) {
            return Ok(());
        }
        // A folded one comes out of the bag.
        let hounds = self.content.transports.iter().filter(|t| t.kind == TransportKind::Hound);
        if hounds.flat_map(|t| &t.build_cost).any(|(item, n)| self.count(*item) >= *n) {
            return Ok(());
        }
        let horse = |v: &&Vehicle| self.content.transport(v.kind).is_some_and(|t| t.kind == TransportKind::Mount);
        let own = self
            .vehicles
            .iter()
            .filter(horse)
            .filter(|v| v.team == self.team && v.rider.is_none() && !v.down && !v.young);
        let near = own.map(|v| v.pos.distance(self.walker.pos)).min().ok_or(Refusal::NoSuchThing {})?;
        let more = if self.able(Ability::LongWhistle) { self.own_number("skill_whistle_mm", 0) } else { 0 };
        let reach = self.far("horse_call_mm", ff_animals::CALL_MM).max(more);
        (near <= reach).then_some(()).ok_or(Refusal::TooFar {})
    }

    pub fn carries_treatment(&self) -> bool {
        self.content.treatments.iter().any(|t| self.count(t.item) > 0)
    }

    /// Whether this is heaved up when all its goods are in it.
    pub fn is_heavy(&self, kind: &BuildKind) -> bool {
        let number = |name| self.content.balance.get(name).copied().unwrap_or(0);
        let from = number("raise_heavy_m3").max(0) as u64;
        number("raise_heaves") > number("raise_blows_machine") && ff_building::is_heavy(&self.content, kind, from)
    }

    /// Whether placing this may only set out an outline, for which nothing is paid yet.
    pub fn raises(&self, kind: &BuildKind) -> bool {
        self.by_hand() && ff_building::is_raised(&self.content, kind)
    }

    pub fn by_hand(&self) -> bool {
        !self.alone && self.content.balance.get("raise_by_hand").is_some_and(|n| *n > 0)
    }

    /// Working on an outline or taking it away. `None` if it is none.
    fn use_outline(&self, command: &PlayerCommand) -> Option<Result<(), Refusal>> {
        let (entity, reach) = match *command {
            PlayerCommand::Raise { outline } => (outline, self.own(HAND_REACH_MM)),
            PlayerCommand::Remove { entity } => (entity, self.own(BUILD_REACH_MM)),
            _ => return None,
        };
        let Some(o) = self.outlines.get(&entity) else {
            return matches!(command, PlayerCommand::Raise { .. }).then_some(Err(Refusal::NoSuchThing {}));
        };
        let space = ff_building::outline_space(&self.content, &o.kind, o.pos, o.turn);
        if space.is_none_or(|s| s.distance(self.walker.pos) > reach) {
            return Some(Err(Refusal::TooFar {}));
        }
        let missing = ff_building::still_missing(&self.content, &o.kind, &o.fitted);
        let helps = missing.is_empty() || missing.iter().any(|(item, _)| self.count(*item) > 0);
        let raises = matches!(command, PlayerCommand::Raise { .. });
        Some(if raises && !helps { Err(Refusal::NotEnoughItems {}) } else { Ok(()) })
    }

    /// Taking out of a parcel. `None` if it is no parcel.
    fn use_parcel(&self, command: &PlayerCommand) -> Option<Result<(), Refusal>> {
        let PlayerCommand::Take { entity, item, amount } = *command else { return None };
        let parcel = self.parcels.get(&entity)?;
        // As in the world: what has been built over it counts as a part of it.
        let mut far = parcel.pos.distance(self.walker.pos);
        self.building.solids(&ff_players::body(parcel.pos, 1), &mut |b| far = far.min(b.distance(self.walker.pos)));
        let there = parcel.items.iter().find(|i| i.0 == item).map_or(0, |i| i.1);
        Some(if far > self.own(HAND_REACH_MM) {
            Err(Refusal::TooFar {})
        } else if amount == 0 {
            Err(Refusal::Invalid {})
        } else if there < amount {
            Err(Refusal::NotEnoughItems {})
        } else {
            self.room(&[Stack { item, amount }]).map(|_| ())
        })
    }

    /// The load of a cart, if it is ours and near enough.
    /// Whether this yard belongs to another team that offers a trade there.
    pub(crate) fn foreign(&self, yard: EntityId) -> bool {
        self.offers.get(&yard).is_some_and(|o| o.team != self.team)
    }

    fn reach_cart(&self, cart: &Cart, reach: u64) -> Result<Vec<Stack>, Refusal> {
        let trip = cart.trip.as_ref().ok_or(Refusal::NotYours {})?;
        let [x, y, z] = cart.feet.map(|v| v as i32);
        let feet = Pos::new(x, y, z);
        // In a yard, the yard counts. News of leaving comes before it is seen.
        let yard = self.routes.get(&trip.route).and_then(|r| r.get(usize::from(trip.stop)));
        let far = match yard.filter(|s| cart.speed == 0.0 && carts::Built::distance(self, s.yard, feet) == 0) {
            Some(stop) => carts::Built::distance(self, stop.yard, self.walker.pos),
            None => feet.distance(self.walker.pos),
        };
        if far > reach {
            return Err(Refusal::TooFar {});
        }
        Ok(trip.luggage.iter().map(|&(item, amount)| Stack { item, amount }).collect())
    }

    /// Whether all of this fits into the bag. Costs nothing.
    fn room(&self, items: &[Stack]) -> Result<Amounts, Refusal> {
        ff_players::Bag::with_slots(self.slots.clone()).add(&self.content, items).map(|_| vec![])
    }

    /// What lies in the chests of an expedition within reach. The server tells of the chests around; the land says where
    /// each stands.
    pub(crate) fn chests_near(&self) -> impl Iterator<Item = &(EntityId, ItemId, u32)> {
        self.round.iter().flat_map(|r| &r.chests).filter(|(chest, ..)| {
            let spot =
                || (chest.0 as usize).checked_sub(1).and_then(|n| self.land.blocks().spots.get(n)).map(|s| s.pos);
            let at = match ff_api::wagon_of(*chest) {
                Some(wagon) => {
                    let feet = self.carts.iter().find(|c| c.entity == wagon).map(|c| c.feet);
                    feet.map(|f| Pos::new(f[0] as i32, f[1] as i32, f[2] as i32))
                }
                None => spot(),
            };
            at.is_some_and(|at| at.distance(self.walker.pos) <= self.own(HAND_REACH_MM))
        })
    }

    /// The wishes that empty the first of them that holds something for the bag, as far as it has room.
    pub(crate) fn loot_near(&self) -> Vec<PlayerCommand> {
        let mut bag = ff_players::Bag::with_slots(self.slots.clone());
        let mut all = vec![];
        let mut from = None;
        for &(entity, item, amount) in self.chests_near() {
            if from.is_some_and(|f| f != entity) {
                continue;
            }
            let rest = bag.fill(&self.content, &[Stack { item, amount }]);
            let left = rest.map_or(amount, |r| r.iter().map(|s| s.amount).sum());
            if left < amount {
                from = Some(entity);
                all.push(PlayerCommand::Take { entity, item, amount: amount - left });
            }
        }
        all
    }

    /// A limit from the balance.
    /// In percent of how fast people walk.
    pub(crate) fn spider_pace(&self) -> u32 {
        self.most("spider_pace_pct").min(400) as u32
    }

    /// The spider that this player let go of, if it is near enough to be steered again.
    pub(crate) fn waiting_spider(&self) -> Option<&SpiderSeen> {
        let (me, range) = (self.walker.pos, self.most("spider_range_mm") as u64);
        let near = |s: &&SpiderSeen| Pos::new(s.pos.x, me.y, s.pos.z).within(me, range);
        self.spider.as_ref().filter(|s| s.until.is_none()).filter(near)
    }

    pub(crate) fn most(&self, id: &str) -> usize {
        self.content.balance.get(id).map_or(0, |n| *n as usize)
    }

    /// The same for horse carts and their routes. `None` if it is about something else.
    fn use_carts(&self, command: &PlayerCommand) -> Option<Result<Amounts, Refusal>> {
        let near = |stops: &[RouteStop]| {
            let near =
                stops.iter().any(|s| carts::Built::distance(self, s.yard, self.walker.pos) <= self.own(BUILD_REACH_MM));
            near.then_some(()).ok_or(Refusal::TooFar {})
        };
        let count = |route| self.carts.iter().filter(|c| c.trip.as_ref().is_some_and(|t| t.route == route)).count();
        let free = |route: &EntityId| {
            self.routes.get(route).ok_or(Refusal::NoSuchThing {})?;
            (count(*route) == 0).then_some(vec![]).ok_or(Refusal::Busy {})
        };
        Some(match command {
            PlayerCommand::SetRoute { route, stops } => (|| {
                if route.is_none() && self.routes.len() >= self.most("cart_routes_each_team") {
                    return Err(Refusal::NoRoom {});
                }
                if stops.iter().any(|s| s.only.is_some_and(|i| self.content.item(i).is_none())) {
                    return Err(Refusal::NoSuchThing {});
                }
                // Carts stay on it while it only changes what is done at the same yards.
                let same = |a: &RouteStop, b: &RouteStop| a.yard == b.yard && (b.via.is_empty() || a.via == b.via);
                let old = route.as_ref().and_then(|r| self.routes.get(r));
                let driven = route.is_some_and(|r| count(r) > 0);
                if driven && old.is_some_and(|o| o.len() == stops.len() && o.iter().zip(stops).all(|(a, b)| same(a, b)))
                {
                    let both = stops.iter().any(|s| s.load) && stops.iter().any(|s| !s.load);
                    both.then_some(()).ok_or(Refusal::Invalid {})?;
                    let own: Vec<RouteStop> = stops.iter().filter(|s| !self.foreign(s.yard)).cloned().collect();
                    return near(&own).map(|()| vec![]);
                }
                route.iter().try_for_each(|r| free(r).map(|_| ()))?;
                stops.iter().try_for_each(|s| self.yard(s.yard).map(|_| ()))?;
                let own: Vec<RouteStop> = stops.iter().filter(|s| !self.foreign(s.yard)).cloned().collect();
                near(&own)?;
                carts::plan(stops, self, &*self.land, &(&*self.land, &self.building)).map(|_| vec![])
            })(),
            PlayerCommand::AssignCart { route, kind } => (|| {
                let known = self.content.transport(*kind).ok_or(Refusal::NoSuchThing {})?;
                // A barge needs docks, a rail cart rail yards.
                let yard = self.routes.get(route).and_then(|s| s.first()).map(|s| carts::Built::way(self, s.yard));
                if !carts::is_cart(&self.content, *kind) || yard.is_some_and(|w| w != known.kind) {
                    return Err(Refusal::NotPossibleHere {});
                }
                near(self.routes.get(route).ok_or(Refusal::NoSuchThing {})?)?;
                if count(*route) >= self.most("carts_each_route") {
                    return Err(Refusal::NoRoom {});
                }
                self.may(|u| u.transports.contains(kind))?;
                known.build_cost.iter().try_for_each(|(item, n)| self.hold(*item, *n))?;
                Ok(known.build_cost.clone())
            })(),
            // Only the server knows whether a raid is on.
            PlayerCommand::RobCart { cart } => {
                let cart = self.carts.iter().find(|c| c.entity == *cart)?;
                (cart.team != self.team).then_some(vec![]).ok_or(Refusal::NotPossibleHere {})
            }
            PlayerCommand::OfferTrade { yard, .. } => {
                let near = carts::Built::distance(self, *yard, self.walker.pos) <= self.own(BUILD_REACH_MM);
                let own = self.building.get(*yard).is_some_and(|b| b.team == self.team);
                own.then_some(())
                    .ok_or(Refusal::NotPossibleHere {})
                    .and(near.then_some(vec![]).ok_or(Refusal::TooFar {}))
            }
            PlayerCommand::Take { entity, item, amount } => {
                let cart = self.carts.iter().find(|c| c.entity == *entity)?;
                self.reach_cart(cart, self.own(HAND_REACH_MM)).and_then(|load| {
                    let inside = load.iter().find(|s| s.item == *item).map_or(0, |s| s.amount);
                    if inside < *amount {
                        return Err(Refusal::NotEnoughItems {});
                    }
                    self.room(&[Stack { item: *item, amount: *amount }])
                })
            }
            PlayerCommand::Remove { entity } if self.routes.contains_key(entity) => free(entity),
            PlayerCommand::Remove { entity } => {
                if self.routes.values().flatten().any(|s| s.yard == *entity) {
                    return Some(Err(Refusal::Busy {}));
                }
                let cart = self.carts.iter().find(|c| c.entity == *entity)?;
                self.reach_cart(cart, self.own(BUILD_REACH_MM)).and_then(|mut back| {
                    // What is in its tank runs out.
                    back.retain(|s| self.content.item(s.item).is_some_and(|i| i.form == ff_content::Form::Solid));
                    let cost = self.content.transport(cart.kind).into_iter().flat_map(|t| &t.build_cost);
                    back.extend(cost.map(|&(item, amount)| Stack { item, amount }));
                    self.room(&back)
                })
            }
            _ => return None,
        })
    }

    /// Does a line hang on this port already?
    fn taken(&self, port: PortRef) -> bool {
        self.building.removal(port.entity).iter().any(|e| match self.building.get(*e).map(|b| &b.shape) {
            Some(Shape::Line { from, to, .. }) => *from == port || *to == port,
            _ => false,
        })
    }

    /// What an extractor would dig out here. `None` for everything else.
    pub fn deposit(&self, kind: &BuildKind, space: &Box3) -> Result<Option<Deposit>, Refusal> {
        let BuildKind::Machine { id } = kind else { return Ok(None) };
        let machine = self.content.machine(*id).ok_or(Refusal::NoSuchThing {})?;
        if machine.kind != MachineKind::Extractor {
            return Ok(None);
        }
        let (low, high) = (space.low, space.high);
        let under = |p: Pos| {
            (low.x..high.x).contains(&p.x) && (low.z..high.z).contains(&p.z) && p.y.abs_diff(low.y) <= DEPOSIT_DEPTH_MM
        };
        let middle = Pos::new(low.x + (high.x - low.x) / 2, 0, low.z + (high.z - low.z) / 2);
        let digs = |d: &ff_terrain::OrePlace| {
            machine.extracts.contains(&d.resource) && self.land.digs(&self.content, machine, d)
        };
        let fitting = self.land.deposits().filter(|(_, d)| under(d.pos) && digs(d));
        let fitting = fitting.map(|(_, d)| (d.pos, d.resource, d.purity_pct));
        // What lies deep wants as strong a machine as the second level of a mine.
        let strong = u64::from(machine.extract_per_min) >= self.far("mine_level_2_rate", 0);
        let lodes = self.ground.iter().flat_map(|g| &g.lodes);
        let lodes = lodes.filter(|d| strong && under(d.pos) && machine.extracts.contains(&d.resource));
        let all = fitting.chain(lodes.map(|d| (d.pos, d.resource, d.purity_pct)));
        let near = all.min_by_key(|(pos, ..)| Pos { y: 0, ..*pos }.distance2(middle));
        let (_, resource, purity_pct) = near.ok_or(Refusal::NotPossibleHere {})?;
        let item = self.content.resource(resource).ok_or(Refusal::NoSuchThing {})?.item;
        Ok(Some(Deposit { item, purity_pct }))
    }

    pub(crate) fn hold(&self, item: ItemId, amount: u32) -> Result<(), Refusal> {
        (self.count(item) >= amount).then_some(()).ok_or(Refusal::NotEnoughItems {})
    }

    pub fn block_price(&self, kind: &BuildKind) -> Option<Amounts> {
        match *kind {
            BuildKind::Machine { id } => self.content.machine(id).map(|m| m.build_cost.clone()),
            BuildKind::Junction { id } | BuildKind::Vehicle { id } => {
                self.content.transport(id).map(|t| t.build_cost.clone())
            }
            BuildKind::Structure { id } => self.content.structure(id).map(|s| s.build_cost.clone()),
        }
    }

    /// Whether a whole section could stand here, and its price. What is out of reach or can't be
    /// paid yet is built later, so only the nearest part has to be near.
    pub fn ask_section(&self, section: &Section) -> (Result<(), Refusal>, Amounts) {
        self.ask_section_without(section, &BTreeSet::new())
    }

    /// The same as if everything in `gone` had been taken away already.
    pub fn ask_section_without(&self, section: &Section, gone: &BTreeSet<EntityId>) -> (Result<(), Refusal>, Amounts) {
        let mut sum: BTreeMap<ItemId, u32> = BTreeMap::new();
        let mut add = |list: Amounts| {
            list.into_iter().for_each(|(item, n)| {
                let all = sum.entry(item).or_default();
                *all = all.saturating_add(n);
            });
        };
        section.parts.iter().for_each(|p| add(self.block_price(&p.kind).unwrap_or_default()));
        section.runs.iter().for_each(|r| add(self.line_price(r.kind, &r.points)));
        (self.may_build(section, gone), sum.into_iter().collect())
    }

    fn may_build(&self, section: &Section, gone: &BTreeSet<EntityId>) -> Result<(), Refusal> {
        let (content, me) = (&*self.content, self.walker.pos);
        for part in &section.parts {
            self.may_have(&part.kind)?;
        }
        for run in &section.runs {
            self.may(|u| u.transports.contains(&run.kind))?;
        }
        let near = |i| section.space(content, i).is_some_and(|b: Box3| b.distance(me) <= self.build_reach());
        if !section.parts.is_empty() && !(0..section.parts.len()).any(near) {
            return Err(Refusal::TooFar {});
        }
        let bodies = self.bodies();
        let all: Vec<usize> = (0..section.parts.len()).collect();
        for (i, p) in section.parts.iter().enumerate() {
            let stands = |carried| {
                self.building.may_stand_without(
                    content,
                    &self.cleared(),
                    &bodies,
                    &p.kind,
                    p.pos,
                    p.turn,
                    carried,
                    gone,
                )
            };
            // Looking for what carries it takes longer.
            stands(false).or_else(|why| match why {
                Refusal::NotPossibleHere {} | Refusal::TooSteep {} if section.carried_by(content, i, &all) => {
                    stands(true)
                }
                _ => Err(why),
            })?;
            let space = section.space(content, i).ok_or(Refusal::NoSuchThing {})?;
            self.deposit(&p.kind, &space)?;
        }
        section.runs.iter().try_for_each(|r| {
            let ends = [r.from, r.to].map(standing);
            self.building.way_free_without(&self.cleared(), &r.points, ends, gone)
        })
    }

    /// Whether a line may come along by itself: of a kind that is known, to things of the own team,
    /// and with nothing in its way once everything in `gone` has been taken away.
    pub(crate) fn line_may_come(
        &self,
        kind: TransportId,
        points: &[Pos],
        ends: [Option<EntityId>; 2],
        gone: &BTreeSet<EntityId>,
    ) -> bool {
        let ours = |e: &EntityId| self.building.get(*e).is_some_and(|b| b.team == self.team);
        self.may(|u| u.transports.contains(&kind)).is_ok()
            && ends.iter().flatten().all(ours)
            && self.building.line_fits(&self.content, &self.cleared(), kind, points, ends, gone).is_ok()
    }

    /// The price of a line of this way. For ghosts of lines that can't be built or aren't
    /// complete; the price that counts comes with the plan.
    /// What laying a belt or lift anew takes from the bag and gives back to it. What both
    /// prices share stays where it is.
    pub fn swap_price(&self, entity: EntityId, kind: TransportId) -> Result<(Amounts, Amounts), Refusal> {
        let mut due = self.building.plan_relay(&self.content, entity, kind)?.cost;
        let mut back = self.building.cost(&self.content, entity).unwrap_or_default();
        for (item, n) in &mut due {
            for (_, r) in back.iter_mut().filter(|(i, _)| i == item) {
                let shared = (*n).min(*r);
                (*n, *r) = (*n - shared, *r - shared);
            }
        }
        due.retain(|(_, n)| *n > 0);
        back.retain(|(_, n)| *n > 0);
        Ok((due, back))
    }

    /// The belt that this wish cuts in two by setting a junction into it.
    pub fn cut_by(&self, command: &PlayerCommand) -> Option<EntityId> {
        let PlayerCommand::Place { kind: BuildKind::Junction { id }, pos, turn } = command else { return None };
        let on = (self.team, self.land.site_at(pos.x, pos.z));
        let (bodies, new) = (self.bodies(), EntityId(u32::MAX));
        let split =
            self.building.plan_onto_belt(&self.content, &self.cleared(), &bodies, on, *id, *pos, turn.get(), new);
        split.ok().map(|s| s.belt)
    }

    /// What setting another mine over one costs: the difference of the two machines. The
    /// belts to it may change the price by a little.
    pub fn refit_price(&self, entity: EntityId, kind: MachineId) -> Amounts {
        let mut due = self.content.machine(kind).map(|m| m.build_cost.clone()).unwrap_or_default();
        for (item, n) in &mut due {
            for (_, r) in
                self.building.cost(&self.content, entity).unwrap_or_default().iter().filter(|(i, _)| i == item)
            {
                *n = n.saturating_sub(*r);
            }
        }
        due.retain(|(_, n)| *n > 0);
        due
    }

    pub fn line_price(&self, kind: TransportId, points: &[Pos]) -> Amounts {
        let Some(t) = self.content.transport(kind) else { return vec![] };
        let long: u64 = points.windows(2).map(|p| p[0].distance(p[1])).sum();
        let times = if t.cost_per_mm == 0 { 1 } else { long.div_ceil(t.cost_per_mm.into()) };
        let times = u32::try_from(times).unwrap_or(u32::MAX);
        t.build_cost.iter().map(|(item, n)| (*item, n.saturating_mul(times))).collect()
    }

    /// Like `can` for something to build, but with the price also when it is refused, if
    /// it is known.
    pub fn ask(&self, command: &PlayerCommand) -> (Result<(), Refusal>, Option<Amounts>) {
        if let PlayerCommand::Place { kind: BuildKind::Vehicle { id }, pos, .. } = command {
            let cost = self.content.transport(*id).map(|t| t.build_cost.clone());
            let paid = |c: Amounts| c.iter().try_for_each(|(item, n)| self.hold(*item, *n));
            return (self.new_vehicle(*id, *pos).and_then(paid), cost);
        }
        match (self.plan(command), command) {
            (Ok(plan), _) => {
                let paid = plan.cost.iter().try_for_each(|(item, n)| self.hold(*item, *n));
                // What isn't paid at once is an outline first, and its goods are fitted later.
                let answer = match command {
                    PlayerCommand::Place { kind, pos, turn } if self.raises(kind) => {
                        let new = (kind, *pos, turn.get());
                        let most = || self.content.balance.get("raise_most").map_or(100, |n| (*n).max(0) as u64);
                        let clash =
                            |o: &Outline| ff_building::outlines_clash(&self.content, new, (&o.kind, o.pos, o.turn));
                        if self.outlines.values().any(clash) {
                            Err(Refusal::Blocked {})
                        } else if self.outlines.len() as u64 >= most() {
                            Err(Refusal::NoRoom {})
                        } else {
                            Ok(())
                        }
                    }
                    _ => paid,
                };
                (answer, Some(plan.cost))
            }
            (Err(why), PlayerCommand::Place { kind, .. }) => (Err(why), self.block_price(kind)),
            (Err(why), _) => (Err(why), None),
        }
    }

    /// Lies on the ground, as far as we know.
    pub fn lies(&self) -> bool {
        self.health.lies_until.is_some()
    }

    /// Are the hands free for this? The same rule as in the world; only the middle of a blow is not known here.
    fn hands_free(&self, command: &PlayerCommand) -> bool {
        // Who steers a spider has eyes and hands for nothing else.
        if self.walker.crawls.is_some() {
            use PlayerCommand::{
                CancelSignUp, Creep, DropBlueprint, Mark, Move, ShareBlueprint, SignUp, SteerSpider, Unmark,
            };
            return matches!(command, Move { .. } | Creep { .. } | SteerSpider { on: false })
                || matches!(command, Mark { .. } | Unmark { .. } | SignUp { .. } | CancelSignUp {})
                || matches!(command, ShareBlueprint { .. } | DropBlueprint { .. });
        }
        use PlayerCommand::{
            CancelSignUp, Creep, Draw, Fight, Move, SetCrest, SetLook, Sheathe, SignUp, StopCrafting, StopGathering,
        };
        match command {
            Move { .. }
            | Creep { .. }
            | Fight { .. }
            | StopCrafting {}
            | StopGathering {}
            | SignUp { .. }
            | CancelSignUp {}
            | PlayerCommand::WakeAt { .. }
            | SetCrest { .. }
            | PlayerCommand::ShareBlueprint { .. }
            | PlayerCommand::DropBlueprint { .. }
            | PlayerCommand::Aim { .. }
            | SetLook { .. } => true,
            Draw {} | Sheathe {} => !self.lies() && self.armed == matches!(command, Sheathe {}),
            // The weapon is put away for these; whether the fight allows it only the server knows.
            _ if command.from_menu() => !self.lies(),
            _ => !self.lies() && !self.armed,
        }
    }

    /// Whether the own team may turn the hour of the world from here, looking at the house of the great clock.
    pub(crate) fn at_great_clock(&self, eye: [f64; 3], way: [f64; 3]) -> bool {
        let house = self.land.great_clock_foundations().filter(|_| self.hour.leads);
        house.is_some_and(|h| {
            let to = |low: i32, high: i32, eye: f64| (f64::from(low) + f64::from(high)) / 2.0 - eye;
            let (east, north) = (to(h.low.x, h.high.x, eye[0]), to(h.low.z, h.high.z, eye[2]));
            // within 45 degrees of its middle
            let ahead = east * way[0] + north * way[2];
            h.distance(self.walker.pos) <= self.most("hour_reach_mm") as u64
                && ahead > 0.7 * east.hypot(north) * way[0].hypot(way[2])
        })
    }

    /// What the great event that is on and where the player stands would take out of the bag now: the item, how many,
    /// and how many stay in the bag.
    pub(crate) fn call_takes(&self, tick: u64) -> Option<(ItemId, u32, u32)> {
        // Who rides gets off first: that is what the use key does then.
        if self.walker.riding.is_some() {
            return None;
        }
        let near = self.content.balance.get("call_radius_m").map_or(12_000, |m| (*m).max(1) as u64 * 1000);
        let at = self.walker.pos;
        let here = |c: &&CallSeen| {
            let (x, z) = (f64::from(c.pos.x) - f64::from(at.x), f64::from(c.pos.z) - f64::from(at.z));
            (c.begins..c.ends).contains(&tick) && !c.answered && x.hypot(z) <= near as f64
        };
        let call = self.calls.iter().find(here)?;
        let kind = self.content.calls.get(usize::from(call.kind))?;
        let has = self.count(kind.wants);
        let takes = has.min(kind.amount.saturating_sub(call.given));
        (takes > 0).then_some((kind.wants, takes, has - takes))
    }

    /// Whether a wild animal can be fed from here.
    pub(crate) fn near_animal(&self, a: &Animal) -> bool {
        let at = Pos::new(a.feet[0] as i32, a.feet[1] as i32, a.feet[2] as i32);
        self.walker.pos.within(at, self.most("coax_reach_mm") as u64)
    }

    pub fn can(&self, command: &PlayerCommand) -> Result<Amounts, Refusal> {
        // As the server: what is built is worked by small hands, where the sizes differ.
        let loose = matches!(command, PlayerCommand::Take { entity, .. } if self.parcels.contains_key(entity));
        if self.land.scale() > 1 && command.needs_small() && !loose && self.walker.size != BodySize::Small {
            return Err(Refusal::OnlySmall {});
        }
        if !self.hands_free(command) {
            return Err(Refusal::Busy {});
        }
        if let Some(answer) = self.use_carts(command) {
            return answer;
        }
        if let Some(answer) = self.use_vehicle(command) {
            return answer.map(|()| vec![]);
        }
        if let Some(answer) = self.use_outline(command) {
            return answer.map(|()| vec![]);
        }
        if let Some(answer) = self.use_parcel(command) {
            return answer.map(|()| vec![]);
        }
        match command {
            PlayerCommand::Place { kind: BuildKind::Vehicle { id }, pos, .. } => {
                let cost = self.new_vehicle(*id, *pos)?;
                cost.iter().try_for_each(|(item, n)| self.hold(*item, *n))?;
                return Ok(cost);
            }
            PlayerCommand::CallHorse {} => return self.call_horse().map(|()| vec![]),
            // Which skill it is, and whether it rests, the server knows.
            PlayerCommand::UseSkill {} => return Ok(vec![]),
            PlayerCommand::Dismount {} => {
                return self.walker.riding.map(|_| vec![]).ok_or(Refusal::NotPossibleHere {});
            }
            // Answered above.
            PlayerCommand::Mount { .. }
            | PlayerCommand::Heel { .. }
            | PlayerCommand::SetRoute { .. }
            | PlayerCommand::AssignCart { .. }
            | PlayerCommand::OfferTrade { .. }
            | PlayerCommand::DealOffer { .. }
            | PlayerCommand::DealAgree { .. }
            | PlayerCommand::DealEnd { .. }
            | PlayerCommand::RobCart { .. }
            | PlayerCommand::RobStore { .. } => {
                return Err(Refusal::NoSuchThing {});
            }
            PlayerCommand::Place { .. } | PlayerCommand::PlaceLine { .. } => {
                let (answer, cost) = self.ask(command);
                return answer.map(|()| cost.unwrap_or_default());
            }
            PlayerCommand::Remove { entity } => {
                self.touch(*entity, self.build_reach())?;
            }
            PlayerCommand::RemoveMany { entities } => {
                for entity in entities.iter() {
                    if self.routes.contains_key(&entity) || self.carts.iter().any(|c| c.entity == entity) {
                        return Err(Refusal::NotPossibleHere {});
                    }
                    self.can(&PlayerCommand::Remove { entity })?;
                }
            }
            PlayerCommand::SetRecipe { entity, recipe } => {
                self.touch(*entity, self.build_reach())?;
                if let Some(recipe) = recipe {
                    self.may(|u| u.recipes.contains(recipe))?;
                }
            }
            PlayerCommand::ChooseGuild { guild } => {
                let rules = self.content.guild(*guild).ok_or(Refusal::NotPossibleHere {})?;
                let before = self.player.and_then(|p| self.guild_of(p));
                if before == Some(*guild) {
                    return Err(Refusal::Invalid {});
                }
                let stage = self.content.stage(self.progress.stage).map_or(1, |s| s.order);
                if before.is_some() && stage > 1 {
                    for (item, amount) in &rules.change_cost {
                        self.hold(*item, *amount)?;
                    }
                }
            }
            PlayerCommand::Guild { act: GuildAct::LendHand { machine } } => {
                self.touch(*machine, self.own(HAND_REACH_MM))?;
                if self.talk.hands_rest > 0 {
                    return Err(Refusal::Busy {});
                }
            }
            PlayerCommand::Guild { act: GuildAct::Work { guild, rank, pick } } => {
                let rules = self.content.guild(*guild).ok_or(Refusal::NotPossibleHere {})?;
                let work = rules.work(*rank, *pick).ok_or(Refusal::NoSuchThing {})?;
                let worked = self.player.and_then(|p| self.calling_of(p)?.worked(*guild));
                if !worked.is_some_and(|w| w.has(*rank, *pick)) {
                    work.price.iter().try_for_each(|(item, amount)| self.hold(*item, *amount))?;
                }
            }
            // Who else holds it, the server knows.
            PlayerCommand::Crank { machine, on: true } => {
                self.touch(*machine, HAND_REACH_MM)?;
                if !self.is_crank(*machine) {
                    return Err(Refusal::NotPossibleHere {});
                }
            }
            PlayerCommand::Crank { .. } => {}
            // What it costs depends on the hands, and the server knows better.
            PlayerCommand::Guild { act: GuildAct::Side { .. } } => {}
            PlayerCommand::Ground { act } => {
                if self.ground.is_none() || !self.able(Ability::Dowse) {
                    return Err(Refusal::NotPossibleHere {});
                }
                if *act == (GroundAct::Listen {}) {
                    let rod = self.rod_for(self.rod.seeks).ok_or(Refusal::NotEnoughItems {})?;
                    if self.rod.seeks.is_some_and(|ore| rod.reach(ore, self.content.rod_for(ore)).is_none()) {
                        return Err(Refusal::NotUnlocked {});
                    }
                    if self.rod.until.is_some() || self.armed || self.walker.riding.is_some() {
                        return Err(Refusal::Busy {});
                    }
                }
            }
            PlayerCommand::Refine { machine, .. } => {
                self.touch(*machine, self.own(HAND_REACH_MM))?;
            }
            PlayerCommand::SetSpeed { entity, .. }
            | PlayerCommand::SetFilter { entity, .. }
            | PlayerCommand::SetStoreLimit { entity, .. }
            | PlayerCommand::SetSignal { entity, .. } => {
                self.touch(*entity, self.build_reach())?;
            }
            PlayerCommand::SetSwitch { entity, .. }
            | PlayerCommand::ResetPin { entity }
            | PlayerCommand::SetRank { entity, .. }
            | PlayerCommand::Take { entity, .. }
            | PlayerCommand::Upgrade { entity } => {
                self.touch(*entity, self.own(HAND_REACH_MM))?;
            }
            PlayerCommand::Wire { from, to, on } => {
                self.touch(*from, u64::MAX)?;
                self.touch(*to, u64::MAX)?;
                let near = if *on { self.build_reach() } else { self.own(HAND_REACH_MM) };
                self.touch(*from, near).or_else(|_| self.touch(*to, near))?;
                let reach = self.signal_reach();
                if *on && self.building.apart(&self.content, *from, *to).is_none_or(|far| far > reach) {
                    return Err(Refusal::TooFar {});
                }
            }
            PlayerCommand::Replace { entity, kind } => {
                self.touch(*entity, self.build_reach())?;
                self.may(|u| u.transports.contains(kind))?;
                let (due, _) = self.swap_price(*entity, *kind)?;
                due.iter().try_for_each(|(item, n)| self.hold(*item, *n))?;
            }
            // Whether the bigger one has room, only the server's check of the ground tells.
            PlayerCommand::Refit { entity, kind } => {
                self.touch(*entity, self.build_reach())?;
                self.may(|u| u.machines.contains(kind))?;
            }
            PlayerCommand::PlacePart { machine, item } => {
                self.touch(*machine, self.own(HAND_REACH_MM))?;
                self.hold(*item, 1)?;
            }
            PlayerCommand::SetPart { machine, item, .. } => {
                self.touch(*machine, self.own(HAND_REACH_MM))?;
                if let Some(item) = item {
                    self.hold(*item, 1)?;
                }
            }
            PlayerCommand::Sluice { dam, held } => self.sluice(*dam, *held)?,
            PlayerCommand::Teach { stand, on } => {
                let shown_by = self.own_apprentice(*stand)?.and_then(|a| teacher(&a));
                match (on, shown_by) {
                    (true, Some(_)) => return Err(Refusal::Busy {}),
                    (false, None) => return Err(Refusal::Invalid {}),
                    (false, by) if by != self.player => return Err(Refusal::Busy {}),
                    _ => {}
                }
            }
            PlayerCommand::Wind { stand, spring } => {
                self.own_apprentice(*stand)?;
                if *spring {
                    let part = self.content.find_item("speed_spring").ok_or(Refusal::NoSuchThing {})?;
                    self.hold(part, 1)?;
                }
            }
            PlayerCommand::Coax { animal } => {
                let at = self.animals.iter().find(|a| a.id == *animal).ok_or(Refusal::NoSuchThing {})?;
                if !self.near_animal(at) {
                    return Err(Refusal::TooFar {});
                }
                let costs = if at.kind == ff_animals::wild::HORSE { "wild_horse_fodder" } else { "flock_fodder" };
                let fodder = self.content.find_item("fodder").ok_or(Refusal::NoSuchThing {})?;
                self.hold(fodder, self.most(costs) as u32)?;
            }
            PlayerCommand::DrinkWater {} => {
                if self.round.is_some() || !ff_players::at_water(self.walker.pos, self.walker.factor(&self.land), &*self.land) {
                    return Err(Refusal::NotPossibleHere {});
                }
                if self.needs.1 >= 100 {
                    return Err(Refusal::Invalid {});
                }
            }
            PlayerCommand::TurnHour { .. } => {
                if self.hour.rests {
                    return Err(Refusal::Busy {});
                }
            }
            PlayerCommand::PickUpFind { at } => {
                if !self.walker.pos.within(*at, self.own(HAND_REACH_MM)) {
                    return Err(Refusal::TooFar {});
                }
            }
            PlayerCommand::Muffle { machine, on } => {
                self.touch(*machine, self.own(HAND_REACH_MM))?;
                let id = match self.building.get(*machine).map(|b| &b.shape) {
                    Some(Shape::Block { kind: BuildKind::Machine { id }, .. }) => *id,
                    _ => return Err(Refusal::NotPossibleHere {}),
                };
                if self.content.machine(id).is_none_or(|m| m.loudness == 0) {
                    return Err(Refusal::NotPossibleHere {});
                }
                if *on {
                    let cost = self.content.muffle_cost(id);
                    cost.iter().try_for_each(|(item, n)| self.hold(*item, *n))?;
                    return Ok(cost);
                }
            }
            PlayerCommand::SetDoor { entity, shut } => {
                self.touch(*entity, self.own(HAND_REACH_MM))?;
                self.building.may_set_door(*entity, *shut, &self.bodies())?;
            }
            PlayerCommand::Buy { market, .. }
            | PlayerCommand::AcceptOrder { market, .. }
            | PlayerCommand::AskVillage { store: market, .. } => {
                self.touch(*market, self.own(HAND_REACH_MM))?;
            }
            PlayerCommand::Arrange { entity: Some(entity), .. } => {
                self.touch(*entity, self.own(HAND_REACH_MM))?;
            }
            PlayerCommand::Arrange { entity: None, .. } => {}
            PlayerCommand::Put { entity, item, amount }
            | PlayerCommand::Sell { market: entity, item, amount }
            | PlayerCommand::DeliverOrder { market: entity, item, amount }
            | PlayerCommand::GiveForWork { market: entity, item, amount, .. } => {
                self.touch(*entity, self.own(HAND_REACH_MM))?;
                self.hold(*item, *amount)?;
            }
            PlayerCommand::GiveForUnlock { item, amount, .. }
            | PlayerCommand::GiveForClock { item, amount, .. }
            | PlayerCommand::GiveForStage { item, amount } => {
                self.hold(*item, *amount)?;
            }
            // Where the clock stands is checked by the server.
            PlayerCommand::KeepDrawing { .. } => {}
            PlayerCommand::Mine { deposit } => {
                let ore = self.land.deposit(*deposit).ok_or(Refusal::NoSuchThing {})?;
                if !self.walker.pos.within(ore.pos, self.own(GATHER_REACH_MM)) {
                    return Err(Refusal::TooFar {});
                }
            }
            PlayerCommand::Chop { at } => {
                if !self.reaches_tree(*at) {
                    return Err(Refusal::TooFar {});
                }
            }
            PlayerCommand::CraftByHand { recipe, .. } => self.may(|u| u.recipes.contains(recipe))?,
            PlayerCommand::Draw {} if self.walker.riding.is_some() => return Err(Refusal::NotPossibleHere {}),
            PlayerCommand::Draw {} | PlayerCommand::Sheathe {} | PlayerCommand::Fight { .. } => {}
            PlayerCommand::Equip { .. } | PlayerCommand::Mend { .. } | PlayerCommand::Forge { .. } => {}
            // The server knows the pieces and what is near.
            PlayerCommand::Gear { .. } => {}
            PlayerCommand::Move { .. }
            | PlayerCommand::Creep { .. }
            | PlayerCommand::StopCrafting {}
            | PlayerCommand::StopGathering {}
            | PlayerCommand::Grow {}
            | PlayerCommand::SetCrest { .. }
            | PlayerCommand::Aim { .. } => {}
            PlayerCommand::Mark { .. } | PlayerCommand::Unmark { .. } => {}
            // The server's shelf.
            PlayerCommand::ShareBlueprint { .. } | PlayerCommand::DropBlueprint { .. } => {}
            PlayerCommand::SetLook { look } => {
                ff_api::Look::from_bytes(look.bytes()).ok_or(Refusal::Invalid {})?;
            }
            // Only the server knows the raid: it decides.
            PlayerCommand::SignUp { .. }
            | PlayerCommand::CancelSignUp {}
            | PlayerCommand::WakeAt { .. }
            | PlayerCommand::Damage { .. }
            | PlayerCommand::Steal { .. }
            | PlayerCommand::DropPart {}
            | PlayerCommand::Repair { .. }
            | PlayerCommand::Quench { .. }
            | PlayerCommand::Release { .. }
            // Answered above.
            | PlayerCommand::Raise { .. }
            | PlayerCommand::PickUpPart {}
            | PlayerCommand::UseHomingStone {}
            | PlayerCommand::Cross { .. } => {}
            // Only the server knows whose land this is.
            PlayerCommand::ChooseTrades { .. } | PlayerCommand::SetSkill { .. } => {}
            PlayerCommand::Eat { item } => {
                // The bite is no meal: it shrinks, where that means something.
                if self.land.scale() > 1 && self.content.find_item("millcap_bite") == Some(*item) {
                    if self.walker.size == BodySize::Small {
                        return Err(Refusal::AlreadySmall {});
                    }
                } else {
                    self.content.fare(*item).ok_or(Refusal::NotPossibleHere {})?;
                }
                self.hold(*item, 1)?;
            }
            // Whether it would help there, the server knows better.
            PlayerCommand::Treat { item, part } => {
                self.content.treatment(*item).ok_or(Refusal::NotPossibleHere {})?;
                if usize::from(*part) >= ff_protocol::PARTS {
                    return Err(Refusal::Invalid {});
                }
                if self.treating.is_some() || self.nursing.is_some() || self.walker.riding.is_some() {
                    return Err(Refusal::Busy {});
                }
                self.hold(*item, 1)?;
            }
            // Who is hurt, and what helps them, too.
            PlayerCommand::TreatMate { mate } => {
                if self.treating.is_some() || self.nursing.is_some() || self.walker.riding.is_some() {
                    return Err(Refusal::Busy {});
                }
                let other = self.others.iter().find(|o| o.player == *mate).ok_or(Refusal::NoSuchThing {})?;
                if other.team != self.team {
                    return Err(Refusal::NotYours {});
                }
                if !self.carries_treatment() {
                    return Err(Refusal::NotEnoughItems {});
                }
            }
            PlayerCommand::SteerSpider { on } => {
                if !on {
                    return self.walker.crawls.map(|_| vec![]).ok_or(Refusal::NotPossibleHere {});
                }
                if self.round.is_some() {
                    return Err(Refusal::NotPossibleHere {});
                }
                if self.walker.riding.is_some() || ff_players::swims(self.walker.pos, self.walker.factor(&self.land), &*self.land) {
                    return Err(Refusal::Busy {});
                }
                if self.waiting_spider().is_none() {
                    self.hold(self.content.find_item("clockwork_spider").ok_or(Refusal::NoSuchThing {})?, 1)?;
                }
            }
            PlayerCommand::TakeSpider { spider } => {
                let there = self.spiders.iter().find(|s| s.player == *spider).ok_or(Refusal::NoSuchThing {})?;
                if !self.walker.pos.within(there.spot(), self.own(HAND_REACH_MM)) {
                    return Err(Refusal::TooFar {});
                }
            }
            PlayerCommand::DigCellar { floor } => {
                let built = self.touch(*floor, self.own(HAND_REACH_MM))?;
                if !self.could_hide(&built.shape) || self.cellars.contains_key(floor) {
                    return Err(Refusal::NotPossibleHere {});
                }
                if self.cellars.len() >= self.most("cellars_per_team") {
                    return Err(Refusal::NoRoom {});
                }
                let cost = self.cellar_price(*floor);
                cost.iter().try_for_each(|(item, n)| self.hold(*item, *n))?;
                return Ok(cost);
            }
            // Whether a raid is on, and what stands above a wall, the server knows.
            PlayerCommand::BeatTool { item, .. } => self.hold(*item, 1)?,
            // Key parts, and how long the last blow is ago, are for the server to judge.
            PlayerCommand::Pocket { item, amount, out } => {
                let round = self.round.as_ref().ok_or(Refusal::NotPossibleHere {})?;
                if !out {
                    self.hold(*item, *amount)?;
                } else if round.pocket.iter().find(|p| p.0 == *item).is_none_or(|p| p.1 < *amount) {
                    return Err(Refusal::NotEnoughItems {});
                } else {
                    self.room(&[Stack { item: *item, amount: *amount }])?;
                }
            }
            // How many parcels lie around, and a coming raid, the server knows.
            PlayerCommand::DropItems { item, amount } => self.hold(*item, *amount)?,
            PlayerCommand::GiveToCall { item, amount } => self.hold(*item, *amount)?,
            // Which stack it is, the server looks up.
            PlayerCommand::SplitStack { item, amount, .. } => {
                self.hold(*item, *amount)?;
            }
            // Not part of the world yet.
            PlayerCommand::Exit {} => return Err(Refusal::NotPossibleHere {}),
        }
        Ok(vec![])
    }

    pub fn site_of(&self, entity: EntityId) -> Option<SiteId> {
        self.building.get(entity).map(|b| b.site)
    }
}

impl carts::Built for View {
    fn yard(&self, entity: EntityId) -> Result<Pos, Refusal> {
        // Another team's yard with an offer, however far.
        if let Some(offer) = self.offers.get(&entity).filter(|o| o.team != self.team) {
            return Ok(offer.pos);
        }
        let built = self.building.get(entity).ok_or(Refusal::NoSuchThing {})?;
        if built.team != self.team {
            return Err(Refusal::NotYours {});
        }
        match built.shape {
            Shape::Block { kind: BuildKind::Machine { id }, pos, .. }
                if carts::yard_kind(&self.content, id).is_some() =>
            {
                Ok(pos)
            }
            _ => Err(Refusal::NotPossibleHere {}),
        }
    }
    fn distance(&self, entity: EntityId, from: Pos) -> u64 {
        self.building.distance(&self.content, entity, from).unwrap_or(u64::MAX)
    }
    fn way(&self, entity: EntityId) -> TransportKind {
        let kind = match self.building.get(entity).map(|b| &b.shape) {
            Some(Shape::Block { kind: BuildKind::Machine { id }, .. }) => carts::yard_kind(&self.content, *id),
            _ => None,
        };
        kind.unwrap_or(TransportKind::Cart)
    }
    fn water(&self, x: i32, z: i32) -> Option<i32> {
        self.land.land().water(x, z)
    }
}

/// The thing that stands already at this end of a planned line.
fn standing(end: ff_hands::End) -> Option<EntityId> {
    match end {
        ff_hands::End::Thing(port) => Some(port.entity),
        ff_hands::End::Part(..) => None,
    }
}

/// A cart as the last picture has it: feet in millimetres, heading, and millimetres a second.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct DrawnCart {
    pub feet: [f64; 3],
    pub heading: u16,
    pub speed: f64,
}

/// A seat of a cart that stands at `feet`, one behind the other.
fn on_deck([x, y, z]: [f64; 3], heading: u16, seat: u32) -> [f64; 3] {
    let back = f64::from(ff_animals::SEAT_MM) * f64::from(seat);
    let (sin, cos) = (f64::from(heading) / 65536.0 * std::f64::consts::TAU).sin_cos();
    [x - sin * back, y + f64::from(ff_animals::DECK_MM), z - cos * back]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_breach_takes_the_place_of_the_sign_at_a_struck_wall() {
        let mut talk = Talk::default();
        talk.alarm(AlarmKind::Wall, EntityId(1), Pos::new(0, 0, 0));
        talk.alarm(AlarmKind::Wall, EntityId(2), Pos::new(0, 0, 0));
        talk.alarm(AlarmKind::Breach, EntityId(1), Pos::new(0, 0, 0));
        let shown: Vec<_> = talk.alarms.iter().map(|a| (a.kind, a.thing.0)).collect();
        assert_eq!(shown, [(AlarmKind::Wall, 2), (AlarmKind::Breach, 1)]);
    }

    /// A server that lies must not make us fill the memory.
    #[test]
    fn endless_things_are_not_taken_in() {
        let content = Arc::new(crate::content().unwrap());
        let mut view = View::new(content.clone(), Arc::new(Map::test_map(&content)));
        let kind = content.find_transport("belt_1").unwrap();
        let port = PortRef { entity: EntityId(1), port: 0 };
        let far = Pos::new(i32::MAX, i32::MIN, i32::MAX);
        let mut line = |points: Vec<Pos>| {
            let shape = Shape::Line { kind, from: port, to: port, points };
            view.show(EntityId(9), Built { team: TeamId(0), site: SiteId(0), shape });
            view.building.get(EntityId(9)).is_some()
        };
        assert!(!line(vec![Pos::new(i32::MIN, 0, i32::MIN), far]));
        assert!(!line(vec![far, far]));
        assert!(!line(vec![Pos::new(-1_000_000, 0, 0), Pos::new(1_000_000, 0, 0)]));
        assert!(line(vec![Pos::new(0, 0, 0), Pos::new(9000, 0, 0)]));
    }

    /// The price beside an unfinished line is the one that the plan will ask for.
    #[test]
    fn lines_have_one_price() {
        let content = Arc::new(crate::content().unwrap());
        let mut view = View::new(content.clone(), Arc::new(Map::test_map(&content)));
        view.unlocks = None;
        let id = content.find_machine("chest").unwrap();
        for (n, z) in [(1, 0), (2, 20_000)] {
            let shape = Shape::Block { kind: BuildKind::Machine { id }, pos: Pos::new(-128_000, 5000, z), turn: 0 };
            view.show(EntityId(n), Built { team: TeamId(0), site: SiteId(0), shape });
        }
        view.walker = Walker::at(Pos::new(-128_000, 5000, 0));
        let port = |e, port| PortRef { entity: EntityId(e), port };
        for (kind, x) in [("belt_1", 0), ("belt_1", 3333), ("belt_2", 7777)] {
            let kind = content.find_transport(kind).unwrap();
            let via = [6000, 12_000].map(|z| Pos::new(-128_000 + x, 6000, z)).to_vec();
            let plan = view.plan(&PlayerCommand::PlaceLine { kind, from: port(1, 1), to: port(2, 0), via }).unwrap();
            let Shape::Line { points, .. } = &plan.built.shape else { panic!() };
            assert_eq!(view.line_price(kind, points), plan.cost);
        }
    }
}
