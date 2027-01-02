//! Everything the engine needs to know, and the only thing it talks to
//! (docs/plan/INTERFACES.md section 6). Engines in Rust use [`Client`], all others the C
//! interface in `include/ff_client.h`, which offers the same.
//!
//! Once a frame: `send` what the player wants, `update` with the time that has passed,
//! then read what there is to draw. Nothing here waits, and nothing calls back.
//!
//! [`Client::offline`] is a small made-up land without a server, to build the engine side
//! and to film. Its walking, building and machines are the real ones; its bag never gets
//! empty and nothing is locked.

mod apprentices;
mod blockers;
#[doc(hidden)]
pub mod c;
mod camera;
mod catalogue;
mod doings;
mod feel;
mod feet;
mod fights;
mod flasks;
mod floating;
mod gathers;
mod gear;
mod gear_hands;
mod grasp;
mod grip;
mod hands;
mod land;
mod layout;
mod mirror;
mod near;
mod offline;
mod online;
mod sizes;
#[cfg(test)]
mod speed;
mod stores;
mod swords;
mod texts;
mod times;
mod trees;
pub mod tunnel;
mod view;
mod voices;
mod walker;
mod work;

pub use ff_animals::{Traits, DECK_MM};
pub use ff_api::{Calling, Guild, GuildAct};
pub use ff_building::{Building, Built, Foot, Kind as BuiltKind, Shape};
pub use ff_combat::{base_names, Shown, FINE};
pub use ff_factory::{
    Beginning, BeltView, Drive, Joined, Network, Power, Signals, Stands, State as MachineState, Strength, Traces,
    View as MachineView, Why, STRENGTHS,
};
pub use ff_hands::{
    key, Choice, End, Eyes, Felt, Fingers, Fittings, Ghost, Grip, Hit, Part, Rope, Run, Section, Setting, Tie, Unread,
};
pub use ff_protocol::{
    ApprenticeSeen, Begins, BodyNews, BuiltAt, CallSeen, DamSeen, DamTouch, Delivery, Doing, FactoryOverview, FindSeen,
    HeardSeen, LodeSeen, MarkSeen, MarketGood, MarketNews, Mate, Moving, Offer, RaidAttack, RaidLoot, RaidReport,
    RaidSight, RaidTaker, SignSeen, SignSold, SpiderSeen, Stopped, SwordDoing, TallSeen, TeamNews, TeamShare,
    VillageNews, WallStoreSeen, WheelSeen, BUILT_SQUARE_M,
};
pub use ff_protocol::{End as Parting, TeamCount};
pub use fights::{Health, Sword, Touch};
pub use gathers::Gathers;
pub use gear::Kit;
pub use gear::{Further, OwnSecond};
pub use hands::{Planned, Sight, Use};
pub use near::{Near, NearBelt, NearGood, NearMachine, NearPipe, NearStore, Roped};
pub use sizes::SizeSeen;
pub use trees::Leans;
pub use view::{
    Alarm, AlarmKind, Animal, Cart, Happened, KnownGround, Me, Note, Other, Outline, OwnRod, Parcel, Party, Point,
    Rockfall, RoundNews, Said, State, TeamMap, Vehicle, POINT_US,
};
pub use voices::{Speaker, VoicePiece};

use crate::view::DrawnCart;
use ff_animals::way::{self, Land, Spot, Ways};
use ff_api::{EntityId, Filter, Piece, PlayerCommand, Refusal, RouteStop, SignedOn, SiteId, Stack, TeamId};
use ff_base::{Pos, StateHash};
use ff_combat::{Gear, DEEP};
use ff_content::{Ability, Amounts, Content, Craft, ItemId, RodHears, ToolKind, EXTRA_POINTS};
use ff_factory::{Factory, Seen};
pub use ff_hands::{name_of, named, tidy_name, LONGEST_NAME};
use ff_protocol::Swing;
use ff_protocol::{ClientMessage, SWINGS_AT_NOTHING};
use ff_terrain::{Flood, FloodRules, Map};
use offline::Offline;
use online::{Address, Online};
use std::any::Any;
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use view::View;
pub use work::Left;

include!(concat!(env!("OUT_DIR"), "/files.rs"));

/// How far a machine is refined.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Refined {
    /// As many steps as the own hands could bring it to, in all lines together.
    pub most: u8,
    /// As in the content.
    pub lines: Vec<RefinedLine>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RefinedLine {
    pub steps: u8,
    /// Whether it does anything for a machine of this kind.
    pub useful: bool,
    /// What one step more takes, and what craft and refining make of the machine then.
    pub cost: Amounts,
    pub then: ff_content::Touch,
}

/// The shape of all structs of the C interface, for tests.
#[doc(hidden)]
pub fn layout() -> impl Iterator<Item = &'static layout::Layout> {
    c::LAYOUT
        .iter()
        .chain(grip::LAYOUT)
        .chain(near::LAYOUT)
        .chain(land::LAYOUT)
        .chain(catalogue::LAYOUT)
        .chain(swords::LAYOUT)
}

/// The content this library was built with.
pub fn content() -> Result<Content, String> {
    Content::from_files(&FILES.iter().map(|(n, b)| (n.to_string(), b.to_vec())).collect())
}

/// An item on a belt.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct OnBelt {
    pub item: ItemId,
    /// How far it is from the start of the belt: 0 to 1.
    pub along: f32,
}

/// How a copy of a site is doing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MirrorReport {
    pub site: SiteId,
    /// The tick that is drawn. `None` while the site is still arriving.
    pub shown_tick: Option<u64>,
    /// How often the server's hash was the same.
    pub confirmed: u64,
}

/// One choice on the gear screen that takes goods: which of the four it sets (the weapon, head, body, limbs) and to what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Armed {
    pub sets: u8,
    pub choice: u8,
    /// Goods of it in the bag.
    pub bag: u32,
    /// Own pieces of it, and the blows the one in use has left.
    pub own: u32,
    pub left: u16,
    /// The number, from 1, of the team whose mark the piece in use carries, when it is not the own.
    pub mark: u16,
    pub item: ItemId,
}

/// A weapon that the player owns, counted as `ff_combat` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnWeapon {
    pub weapon: u8,
    /// As `Piece::parts`.
    pub parts: u32,
    /// The blows it has left, and those of a new one.
    pub left: u16,
    pub full: u16,
    /// See `Armed`.
    pub mark: u16,
    pub held: bool,
}

/// The item that looks like any key part in a machine and is none.
pub(crate) const HOLLOW_HEART: &str = "hollow_heart";

/// The overview of the factory is asked for no more often.
const LOOK_OVER_US: u64 = 1_000_000;

pub struct Client {
    view: View,
    source: Source,
    /// Ways for those who are only drawn.
    ways: Ways,
    /// Where others find this server.
    address: String,
    /// One word for the menus, about how this game began.
    remark: Option<&'static str>,
    /// Where the player keeps blueprints, if anywhere.
    blueprints: Option<PathBuf>,
    /// Somebody looks at the overview of the factory; and when the server was asked last, in microseconds
    /// ago.
    look_over: Cell<bool>,
    looked_over_us: u64,
    /// See `keep`.
    theirs: Option<Arc<dyn Any + Send + Sync>>,
}

enum Source {
    Offline(Box<Offline>),
    Online(Box<Online>),
}

impl Source {
    fn moment(&self) -> (u64, f32) {
        match self {
            Source::Offline(s) => s.moment(),
            Source::Online(s) => s.moment(),
        }
    }

    fn wish(&mut self, view: &mut View, command: PlayerCommand) -> u32 {
        match self {
            Source::Offline(s) => s.send(command),
            Source::Online(s) => s.send(view, command),
        }
    }

    fn factory(&self, view: &View, entity: EntityId) -> Option<(&Factory, f32)> {
        let site = view.site_of(entity)?;
        match self {
            Source::Offline(s) => Some(s.factory()),
            Source::Online(s) => s.factory(site),
        }
    }
}

impl work::Game for Source {
    fn send(&mut self, view: &mut View, command: PlayerCommand) -> u32 {
        self.wish(view, command)
    }

    fn setting(&self, view: &View, entity: EntityId) -> Setting {
        let Some((factory, _)) = self.factory(view, entity) else { return Setting::default() };
        // What a new watcher or gate waits for needs no saying.
        let signal =
            factory.waits_for(entity).filter(|s| !matches!(s, ff_api::Signal::Full {} | ff_api::Signal::All {}));
        let tied = factory.inputs(entity).map(|i| i.0).collect();
        let Some(seen) = factory.view(&view.content, entity) else {
            return Setting { signal, tied, ..Setting::default() };
        };
        let set = |f: &(u8, Filter)| !matches!(f.1, Filter::Anything {});
        Setting {
            recipe: seen.recipe,
            speed: Some(seen.speed).filter(|s| *s != 100 && *s != 0),
            filters: seen.filters.into_iter().filter(set).collect(),
            signal,
            tied,
        }
    }
}

/// Hands that do this may strike at nothing in between. What is crafted goes on meanwhile.
fn may_swing(doing: Doing) -> bool {
    matches!(doing, Doing::Idle {} | Doing::Swinging {} | Doing::Crafting {}) || doing.lasts().is_some()
}

impl Client {
    /// The made-up land, without a server.
    pub fn offline(content: Arc<Content>) -> Self {
        let land = Arc::new(Map::test_map(&content));
        Self::offline_on(content, land)
    }

    /// The same on a land of your choice.
    pub fn offline_on(content: Arc<Content>, land: Arc<Map>) -> Self {
        let mut view = View::new(content, land);
        view.alone = true;
        let source = Source::Offline(Box::new(Offline::new(&mut view)));
        Self {
            view,
            source,
            address: String::new(),
            remark: None,
            blueprints: None,
            look_over: Cell::new(false),
            looked_over_us: 0,
            theirs: None,
            ways: Ways::default(),
        }
    }

    /// Connects to a server, in the background: see `state`. `address` is what the server
    /// prints when it starts, `host:port#fingerprint`. `token` is a secret of at least 16
    /// letters that proves who `name` is: the first one to use a name keeps it. A broken
    /// line is opened again by itself, and nothing that was wished gets lost or done twice. Only when
    /// the same player has played from another place meanwhile, `Note::NotKnown` answers
    /// what was under way.
    pub fn connect(
        content: Arc<Content>,
        land: Arc<Map>,
        address: &str,
        name: &str,
        team: TeamId,
        token: &str,
    ) -> Result<Self, String> {
        Self::connect_with_code(content, land, address, name, team, token, "")
    }

    /// The same for a new player in a team that has members already. One of them reads
    /// out their `join_code`; small letters, spaces and dashes don't matter. It is needed
    /// only once, and a known player may pass anything.
    pub fn connect_with_code(
        content: Arc<Content>,
        land: Arc<Map>,
        address: &str,
        name: &str,
        team: TeamId,
        token: &str,
        code: &str,
    ) -> Result<Self, String> {
        let view = View::new(content, land);
        let (place, address): (Address, _) = (address.parse()?, address.to_owned());
        let source = Source::Online(Box::new(Online::new(&view, place, name, team, token, code)?));
        Ok(Self {
            view,
            source,
            address,
            remark: None,
            blueprints: None,
            look_over: Cell::new(false),
            looked_over_us: 0,
            theirs: None,
            ways: Ways::default(),
        })
    }

    /// Append a destination in gate order. Each pack must match a server `--round-map`. Without
    /// it a game that is sent into a round ends with `Parting::Map`.
    pub fn with_round_land(mut self, land: Arc<Map>) -> Self {
        if let Source::Online(s) = &mut self.source {
            s.set_round_land(land);
        }
        self
    }

    /// Whether the land of the rounds was given, so that this game can follow into one.
    pub fn has_round_land(&self) -> bool {
        matches!(&self.source, Source::Online(s) if s.has_round_land())
    }

    /// In a round: seconds until it ends, until the exits open, and until the exit lets
    /// this player out.
    pub fn round_times(&self) -> Option<(f64, f64, Option<f64>)> {
        let (Some(round), Source::Online(s)) = (&self.view.round, &self.source) else { return None };
        let left = |step: u64| (step as f64 - s.shown_steps()).max(0.0) / ff_base::STEPS_PER_SECOND as f64;
        Some((left(round.ends), left(round.exits_open), round.leaves.map(left)))
    }

    /// The step of the round that is drawn, 0 anywhere else.
    fn round_step(&self) -> u64 {
        let (Some(round), Source::Online(s)) = (&self.view.round, &self.source) else { return 0 };
        let long = self.content().balance.get("expedition_length_seconds").map_or(0, |v| (*v).max(0) as u64);
        let began = round.ends.saturating_sub(long * ff_base::STEPS_PER_SECOND);
        (s.shown_steps().max(0.0) as u64).saturating_sub(began)
    }

    /// The halls of an expedition that fill with water now, and how high it stands there.
    pub fn floods(&self) -> Vec<(Flood, i32)> {
        let rules = FloodRules::of(self.content());
        let step = self.round_step();
        let floods = self.land().floods(&rules).into_iter();
        floods.filter_map(|f| f.level(step, &rules).map(|level| (f, level))).collect()
    }

    /// The water at this place, a flood too.
    pub fn water(&self, x: i32, z: i32) -> Option<i32> {
        self.land().water_at(x, z, self.round_step(), &FloodRules::of(self.content()))
    }

    /// In a round: how much the guards are after this player's group, 0 to 3.
    pub fn danger(&self) -> u8 {
        self.view.round.as_ref().map_or(0, |r| r.danger)
    }

    /// The number of the world the server has let the player into. It changes when the
    /// player crosses over; then `land` is another, too.
    pub fn world_id(&self) -> Option<u64> {
        match &self.source {
            Source::Offline(_) => None,
            Source::Online(s) => s.world(),
        }
    }

    /// At home: whether this player wants to set off into a round. The team sets off when
    /// all of it who are online want to. Lost while the line is down.
    pub fn ready(&mut self, yes: bool) {
        if let Source::Online(s) = &mut self.source {
            s.ready(yes);
        }
    }

    /// In registration order, with the current gate selection.
    pub fn destinations(&self) -> (Vec<&str>, usize) {
        let Source::Online(s) = &self.source else { return (vec![], 0) };
        (
            s.rounds.iter().map(|(map, _)| map.site(ff_api::SiteId(0)).map_or("", |site| site.id.as_str())).collect(),
            s.selected,
        )
    }

    /// Whether a round at the selected destination has room for our team.
    pub fn round_open(&self) -> bool {
        let Source::Online(s) = &self.source else { return false };
        s.rounds.get(s.selected).is_some_and(|(_, hash)| self.party().is_some_and(|p| p.open.contains(hash)))
    }

    /// Changing plans withdraws a previous Ready, including one still on the wire.
    pub fn select_destination(&mut self, index: usize) -> bool {
        let Source::Online(s) = &mut self.source else { return false };
        if index >= s.rounds.len() {
            return false;
        }
        if index != s.selected {
            s.ready(false);
            s.selected = index;
        }
        true
    }

    /// The kind of thing this player hopes to find, as the loot tables count them from 1; 0 for none in particular.
    pub fn wants(&self) -> u8 {
        if let Source::Online(s) = &self.source {
            s.wants
        } else {
            0
        }
    }

    /// Changing it withdraws a previous Ready, as with the destination.
    pub fn want(&mut self, kind: u8) {
        if let Source::Online(s) = &mut self.source {
            if s.wants != kind {
                s.ready(false);
                s.wants = kind;
            }
        }
    }

    /// The pack the server actually welcomed us onto, also on reconnect.
    fn active_destination(&self) -> u32 {
        let Source::Online(s) = &self.source else { return 0 };
        s.rounds.iter().position(|(map, _)| Arc::ptr_eq(map, self.land())).map_or(0, |i| i as u32 + 1)
    }

    /// Who of the team wants to set off, at home.
    pub fn party(&self) -> Option<&Party> {
        self.view.party.as_ref()
    }

    /// Trees and rocks near by that are down: the foot of each, by x, y and z, and where it fell to: 0 north, 64 east.
    /// One that is near when it comes in falls just now.
    pub fn fallen(&self) -> &BTreeMap<(i32, i32, i32), u8> {
        &self.view.fallen
    }

    /// Rocks that come down near by, or lie there since a moment ago.
    pub fn rockfalls(&self) -> &[Rockfall] {
        &self.view.rockfalls
    }

    /// How the hour of the world was turned.
    pub fn hour(&self) -> &ff_protocol::HourSeen {
        &self.view.hour
    }

    /// Grass near by that burns or is burnt: squares of 8 m, by their number east and north, and the tick at which
    /// each goes out or went out.
    pub fn burnt(&self) -> &BTreeMap<(i32, i32), u64> {
        &self.view.burnt
    }

    /// Patches near by that carts have worn: squares of 2 m, by their number, and how deep, 1 to 4.
    pub fn tracks(&self) -> &BTreeMap<(i32, i32), u8> {
        &self.view.tracks
    }

    /// Where the chests of the big map stand that are empty, near the player.
    pub fn empty_chests(&self) -> &[Pos] {
        &self.view.empty_chests
    }

    /// What the wall stores of the own team feed and guard, as the server told.
    pub fn wall_stores(&self) -> &[WallStoreSeen] {
        &self.view.wall_stores
    }

    /// What lies in the cellars of the own team, by the floor above. Nobody is told of the cellars of others.
    pub fn cellars(&self) -> &BTreeMap<EntityId, Vec<(ItemId, u32)>> {
        &self.view.cellars
    }

    /// The signs of other teams that this player sees on stolen goods and gear: on their own things, and on those of
    /// others close by.
    pub fn signs(&self) -> &[SignSeen] {
        &self.view.signs
    }

    /// The last goods with the sign of another team that were sold at a Market Hall, the newest first.
    pub fn signs_sold(&self) -> &[SignSold] {
        &self.view.signs_sold
    }

    /// The people of a team whose sign is in one of these lists.
    pub fn people_of(&self, team: ff_api::TeamId) -> &[String] {
        self.view.makers.get(&team).map_or(&[], Vec::as_slice)
    }

    /// Of the things and people with the sign of another team, the one that is looked at with empty hands: something
    /// built, a horse or cart, or somebody (`Bag`, also for what they wear).
    pub fn signs_ahead(&self) -> Option<SignedOn> {
        hands::signs_ahead(&self.view)
    }

    /// The clockwork spider that runs or waits for this player.
    pub fn spider(&self) -> Option<&SpiderSeen> {
        self.view.spider.as_ref()
    }

    /// The player steers that spider: [`Client::me`] is where it is, and the own body is among [`Client::others`].
    pub fn steers(&self) -> bool {
        self.view.walker.crawls.is_some()
    }

    /// For how many seconds more its spring lasts. 0 when there is none.
    pub fn spider_runs(&self) -> f64 {
        let (Some(s), Source::Online(online)) = (&self.view.spider, &self.source) else { return 0.0 };
        let steps = s.until.map_or(f64::from(s.left), |until| (until as f64 - online.shown_steps()).max(0.0));
        steps / ff_base::STEPS_PER_SECOND as f64
    }

    /// The clockwork spiders in sight, but not the one that the player steers. One with `Moving::LIES` has stopped.
    pub fn spiders(&self) -> &[Other] {
        &self.view.spiders
    }

    /// The own guard posts that are wound up: each gets up once again when raiders strike it down.
    pub fn wound(&self) -> &BTreeSet<EntityId> {
        &self.view.wound
    }

    /// The bedroll this player wakes beside, and all of the own team with their places.
    /// The players of other teams at the same Market Hall, and what is laid out between them and this one.
    pub fn deals(&self) -> &[ff_protocol::DealSeen] {
        &self.view.deals
    }

    /// The public works as the server last told them.
    pub fn works(&self) -> &[ff_protocol::WorkSeen] {
        &self.view.works
    }

    pub fn waking(&self) -> &(Option<EntityId>, Vec<(EntityId, Pos)>) {
        &self.view.waking
    }

    /// Who struck this player down the last time.
    pub fn fell_by(&self) -> Option<ff_api::PlayerId> {
        self.view.fell_by
    }

    /// The raid that goes on now, as this player sees it.
    pub fn raid_sight(&self) -> Option<&RaidSight> {
        self.view.raid_sight.as_ref()
    }

    /// How the last raid hour went, once there has been one.
    pub fn raid_report(&self) -> Option<&RaidReport> {
        self.view.raid_report.as_ref()
    }

    /// The round one is in, with the chests nearby.
    pub fn round(&self) -> Option<&RoundNews> {
        self.view.round.as_ref()
    }

    /// The own player, once the server has said who that is.
    pub fn player(&self) -> Option<ff_api::PlayerId> {
        self.view.player
    }

    /// The own team.
    pub fn team(&self) -> TeamId {
        self.view.team
    }

    /// Why it is over, for a program. `None` while it goes on.
    pub fn end(&self) -> Option<Parting> {
        self.view.over
    }

    /// The player was let in at least once.
    pub fn came_in(&self) -> bool {
        self.view.came_in
    }

    /// What the server told before it let us in: the name of the world, and the teams in it.
    pub fn world(&self) -> Option<(&str, &[TeamCount])> {
        self.view.world.as_ref().map(|(name, teams)| (name.as_str(), teams.as_slice()))
    }

    /// Whether it is the home of one team for good. Known with its name.
    pub fn is_private(&self) -> bool {
        self.view.private
    }

    /// `host:port#fingerprint`, for friends who want to come, too. Empty without a server.
    pub fn address(&self) -> String {
        match self.address.split_once('#') {
            Some((_, print)) if !self.view.places.is_empty() => format!("{}#{print}", self.view.places.join(",")),
            _ => self.address.clone(),
        }
    }

    /// Where the newest address of this server is noted as soon as it tells one, for whoever keeps
    /// it for the next time. It moves now and then.
    pub fn found(&self) -> Arc<Mutex<Option<String>>> {
        self.view.found.clone()
    }

    /// Something of whoever made this client, for them to find again.
    pub fn keep(&mut self, theirs: Arc<dyn Any + Send + Sync>) {
        self.theirs = Some(theirs);
    }

    pub fn kept<T: Any>(&self) -> Option<&T> {
        self.theirs.as_ref()?.downcast_ref()
    }

    /// The server is on this computer, and others find it under another address.
    pub fn found_at(&mut self, address: String) {
        self.address = address;
    }

    /// The menus say `refused.<word>` once.
    pub fn remark(&mut self, word: &'static str) {
        self.remark = Some(word);
    }

    pub fn take_remark(&mut self) -> Option<&'static str> {
        self.remark.take()
    }

    /// The line stands, but nothing comes through it at the moment. The own body stands still then.
    pub fn is_silent(&self) -> bool {
        matches!(&self.source, Source::Online(s) if s.is_silent())
    }

    /// While the line is broken: seconds until the next try, or `None` while one runs.
    pub fn next_try_s(&self) -> Option<f32> {
        match &self.source {
            Source::Offline(_) => None,
            Source::Online(s) => s.wait_s(),
        }
    }

    /// How far coming into the world has got, 0 to 3, as `Online::stage` says.
    pub fn coming_in(&self) -> u8 {
        match &self.source {
            Source::Offline(_) => 3,
            Source::Online(s) => s.stage(),
        }
    }

    /// Eight letters that let others into the own team. `None` without a server, and until
    /// it has let us in.
    pub fn join_code(&self) -> Option<&str> {
        Some(self.view.join_code.text()).filter(|code| !code.is_empty())
    }

    /// Queues a wish. A `Move`, `Creep` or `Fight` holds until the next one of either; `seen` is filled in here. Gives the number under which
    /// `Note::Done`, `Note::Refused` or `Note::NotKnown` answers; 0 for these two, which nobody answers.
    pub fn send(&mut self, command: PlayerCommand) -> u32 {
        if let PlayerCommand::Move { right, forward, turn, jump, sprint } = command {
            let (right, forward) = (right.get(), forward.get());
            // As the server has it: nobody runs with a key part in both arms.
            let sprint = sprint && self.view.does.doing != (ff_protocol::Doing::Carrying {});
            self.view.walker.hold(ff_players::Input { right, forward, turn, jump, sprint, crouch: false });
            (self.view.swing, self.view.pressed) = (None, 0);
            return 0;
        }
        if let PlayerCommand::Creep { right, forward, turn } = command {
            let (right, forward) = (right.get(), forward.get());
            self.view.walker.hold(ff_players::Input { right, forward, turn, crouch: true, ..Default::default() });
            self.view.walker.input.jump = false;
            (self.view.swing, self.view.pressed) = (None, 0);
            return 0;
        }
        if let PlayerCommand::Fight { yaw, pitch, turn, reach, buttons, right, forward, .. } = command {
            let (right, forward) = (right.get(), forward.get());
            // without a sword in the hand this is walking
            self.view.walker.hold(ff_players::Input { right, forward, turn, ..Default::default() });
            self.view.walker.input.jump = false;
            // no fighter can do more, and the server refuses it
            let (yaw, pitch) = (yaw.clamp(-180_000, 180_000), pitch.clamp(-180_000, 180_000));
            let (reach, buttons) = (reach.clamp(-1, 1), buttons & 7);
            // a click between two steps doesn't get lost
            self.view.pressed |= buttons;
            self.view.swing = Some(Swing { yaw, pitch, turn, reach, buttons, right, forward, ..fights::at_rest() });
            return 0;
        }
        let number = self.source.wish(&mut self.view, command.clone());
        self.view.asked.insert(number, command);
        number
    }

    /// Events and own wishes carried out, of the last [`Client::update`].
    pub fn happened(&self) -> &[Happened] {
        &self.view.happened
    }

    /// Where the player looks, in degrees above the horizon, for others to see. Holds until the
    /// next one and is rounded to 3 degrees. No number, or an endless one, changes nothing and
    /// gives false.
    pub fn look_up(&mut self, degrees: f32) -> bool {
        if degrees.is_finite() {
            let most = f32::from(ff_protocol::MOST_LOOK_UP);
            let steps = degrees / f32::from(ff_protocol::LOOK_UP_DEGREES);
            self.view.look_up = steps.round().clamp(-most, most) as i8;
        }
        degrees.is_finite()
    }

    /// Lets time pass, once a frame. Gives how far we are on the way to the next step,
    /// 0 to 999.
    pub fn update(&mut self, microseconds: u64) -> u32 {
        let before = self.view.notes.len();
        self.view.talk.pass(microseconds);
        self.view.voices.pass(microseconds);
        match &mut self.source {
            Source::Offline(s) => s.update(&mut self.view, microseconds),
            Source::Online(s) => s.update(&mut self.view, microseconds),
        }
        self.view.happened.clear();
        for note in self.view.notes.iter().skip(before) {
            self.view.hands.work.hear(note);
            match note {
                Note::Event(event) => self.view.happened.push(Happened::Event(event.clone())),
                Note::Done { number } => {
                    self.view.happened.extend(self.view.asked.remove(number).map(Happened::Did));
                }
                Note::Refused { number, .. } | Note::NotKnown { number } => {
                    self.view.asked.remove(number);
                }
                _ => {}
            }
        }
        self.looked_over_us = self.looked_over_us.saturating_add(microseconds);
        if self.looked_over_us >= LOOK_OVER_US && self.look_over.take() {
            self.looked_over_us = 0;
            self.tell(&ClientMessage::LookOver {});
        }
        self.work(microseconds as f64 / 1e6);
        self.view.walker.part()
    }

    pub fn state(&self) -> &State {
        &self.view.state
    }

    /// What happened since the last call, in order.
    pub fn notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.view.notes)
    }

    /// Tells everything that stands once more, for a listener that comes later.
    pub fn tell_built_again(&mut self) {
        let all = self.view.building.all();
        let told =
            all.map(|(entity, b)| Note::Built { entity, team: b.team, shape: b.shape.clone() }).collect::<Vec<_>>();
        self.view.notes.extend(told);
    }

    /// The own body, already where the player wants it to be.
    pub fn me(&self) -> Me {
        let mut me = self.view.me();
        // The own hand strikes at once, not when the server has told everybody.
        if me.does.doing == (Doing::Swinging {}) {
            (me.does.doing, me.does.in_hand) = (Doing::Idle {}, None);
        }
        let swing = self.view.hands.swung.filter(|(since, _)| self.moment().0 < since + Doing::Swinging {}.takes());
        if let Some((since, tool)) = swing.filter(|_| may_swing(me.does.doing)) {
            (me.does.doing, me.does.since, me.does.in_hand) = (Doing::Swinging {}, since, tool);
        }
        me
    }

    /// Strikes at nothing, with the tool that waits in the hand or the bare fist. The server is told for everybody else.
    fn swing(&mut self) {
        let now = self.moment().0;
        let busy = self.view.hands.swung.is_some_and(|(since, _)| now < since + Doing::Swinging {}.takes());
        let me = self.view.me();
        let up = !self.steers() && !self.view.lies() && me.riding.is_none() && self.own_ladder().is_none();
        // While the line is down the server would take it for nonsense and end the visit.
        if busy || !up || !may_swing(me.does.doing) || self.state() != &State::Playing {
            return;
        }
        self.view.hands.swung = Some((now, self.view.tool_waiting(self.view.hands.tool)));
        self.emote(SWINGS_AT_NOTHING);
    }

    /// The ladder that we hold on to.
    pub fn own_ladder(&self) -> Option<EntityId> {
        let me = self.me();
        (me.riding.is_none() && me.on_ground).then(|| self.ladder(me.pos))?
    }

    /// The ladder that somebody else holds on to.
    pub fn ladder_of(&self, other: &Other) -> Option<EntityId> {
        let [x, y, z] = other.feet;
        let rides = || self.vehicles().iter().any(|v| v.rider == Some(other.player));
        (!other.moving.has(Moving::IN_AIR))
            .then(|| self.ladder(Pos::new(x as i32, y as i32, z as i32)))
            .flatten()
            .filter(|_| !rides())
    }

    fn ladder(&self, pos: Pos) -> Option<EntityId> {
        let (building, land): (_, &Map) = (self.building(), self.land());
        let at = ff_players::on_ladder(pos, land.scale(), land, building)?;
        building.blocks_near(&at).find(|e| building.solid(*e) == Some(at))
    }

    /// The other bodies in sight, a moment ago, so that they move smoothly.
    pub fn others(&self) -> &[Other] {
        &self.view.others
    }

    /// Everybody in sight with a sword in the hand; those in `others` have the same `player`. The own one comes first and is
    /// already where the player wants it to be.
    pub fn swords(&self) -> &[Sword] {
        &self.view.swords
    }

    /// Life and wounds of the player.
    /// What the player fights with and wears, as the server last said.
    pub fn gear(&self) -> ff_api::GearCode {
        self.view.gear
    }

    /// Every good from which gear is put on, with what the player has of it: in the bag and as own pieces.
    pub fn armory(&self) -> Vec<Armed> {
        let (content, own) = (&self.view.content, self.view.team);
        let armour = (0..3).flat_map(|part| {
            (1..ff_combat::MAKES.len() as u8)
                .map(move |make| (part + 1, make, ff_combat::armour_item(part.into(), make)))
        });
        let weapons = (0..ff_combat::WEAPONS.len() as u8).map(|w| (0, w, ff_combat::fine_item(w)));
        let has = |(sets, choice, name): (u8, u8, Option<&str>)| {
            let item = content.find_item(name?)?;
            let bag = self.slots().iter().flatten().filter(|s| s.item == item).map(|s| s.amount).sum();
            let pieces = self.view.pieces.iter().filter(|p| p.item == item);
            // the most worn one is in use
            let used = pieces.clone().min_by_key(|p| p.left);
            let mark = used.map_or(0, |p| if p.maker == own { 0 } else { p.maker.0 + 1 });
            let (count, left) = (pieces.count() as u32, used.map_or(0, |p| p.left));
            Some(Armed { sets, choice, bag, own: count, left, mark, item })
        };
        armour.chain(weapons).filter_map(has).collect()
    }

    /// The tag of the own piece that is on in a place.
    fn on_in(&self, place: usize) -> Option<u16> {
        self.view.kit.on.iter().find(|(p, _)| usize::from(*p) == place).map(|(_, tag)| *tag)
    }

    /// The weapons and the armour that the player owns, those of one kind beside each other.
    pub fn own_weapons(&self) -> Vec<OwnWeapon> {
        let (content, own) = (&self.view.content, self.view.team);
        let gear = Gear::from_code(self.view.gear).unwrap_or_default();
        let whole = |p: &Piece| {
            let armour = || ff_combat::armour_of(content, p.item);
            let armour = || armour().map(|(part, make)| ff_combat::Smithed::Armour { part, make }.number());
            let weapon = ff_combat::weapon_of(content, p.item).or_else(armour)?;
            let full = ff_combat::full_wear(content, p.item, p.parts);
            let mark = if p.maker == own { 0 } else { p.maker.0 + 1 };
            // what is on in a further place is told by its tag
            let further = ff_combat::armour_of(content, p.item).filter(|(part, _)| *part >= 3);
            let held =
                further.is_some_and(|(part, _)| self.on_in(ff_combat::PLACE_OF_ARMOUR[part]) == Some(p.works.tag));
            Some(OwnWeapon { weapon, parts: p.parts, left: p.left, full, mark, held })
        };
        let mut all: Vec<OwnWeapon> = self.view.pieces.iter().filter_map(whole).collect();
        all.sort_by_key(|w| (w.weapon, w.parts, w.left));
        // the most worn one of those that are alike is in use
        let armour = gear.armour.iter().enumerate().map(|(part, worn)| {
            let make = ff_combat::make_of(*worn);
            (ff_combat::Smithed::Armour { part, make }.number(), ff_combat::plies_of(*worn))
        });
        for used in armour.chain(gear.fine.then_some((gear.weapon, gear.parts.packed()))) {
            if let Some(w) = all.iter_mut().find(|w| (w.weapon, w.parts) == used) {
                w.held = true;
            }
        }
        all
    }

    /// The goods that weapons are put together from, with what is in the bag: in the order of
    /// `ff_combat::part_goods`. `None`: this one takes nothing, or this content doesn't know it.
    pub fn weapon_goods(&self) -> [Vec<Option<(ItemId, u32)>>; 8] {
        let bag = |item| self.slots().iter().flatten().filter(|s| s.item == item).map(|s| s.amount).sum();
        ff_combat::part_goods().map(|list| {
            let find = |id: &&str| self.view.content.find_item(id).map(|item| (item, bag(item)));
            list.iter().map(find).collect()
        })
    }

    /// What a weapon or a piece of armour of these parts would be like. `what` as `ff_combat::Smithed` counts, `parts`
    /// as `Piece::parts`.
    pub fn shown(&self, what: u8, parts: u32) -> Option<ff_combat::Shown> {
        let rules = ff_combat::Rules::new(&self.view.content).ok()?;
        rules.shown(&self.view.content, ff_combat::Smithed::from_number(what)?, parts)
    }

    /// What the weapon in the hand is like, also a plain one and bare hands.
    pub fn shown_held(&self) -> Option<ff_combat::Shown> {
        let gear = Gear::from_code(self.view.gear)?;
        if gear.fine {
            return self.shown(gear.weapon, gear.parts.packed());
        }
        Some(ff_combat::Rules::new(&self.view.content).ok()?.shown_weapon(gear))
    }

    /// What mending the own piece of these goods costs that is in use. `None` when there is nothing to mend.
    pub fn mend_cost(&self, item: ItemId) -> Option<Vec<(ItemId, u32)>> {
        let gear = Gear::from_code(self.view.gear).unwrap_or_default();
        let armour = ff_combat::armour_of(&self.view.content, item);
        let armour = armour.and_then(|(part, make)| Some((*gear.armour.get(part)?, make)));
        let armour = armour.filter(|(worn, make)| ff_combat::make_of(*worn) == *make);
        let armour = armour.map(|(worn, _)| ff_combat::plies_of(worn));
        let weapon = gear.fine && ff_combat::weapon_of(&self.view.content, item) == Some(gear.weapon);
        let used = armour.or(weapon.then_some(gear.parts.packed()));
        let further = ff_combat::armour_of(&self.view.content, item).filter(|(part, _)| *part >= 3);
        let on = further.and_then(|(part, _)| self.on_in(ff_combat::PLACE_OF_ARMOUR[part]));
        let held = |p: &&Piece| if further.is_some() { Some(p.works.tag) == on } else { Some(p.parts) == used };
        let kind = || self.view.pieces.iter().filter(|p| p.item == item);
        let worst = kind().min_by_key(|p| p.left)?;
        let used = kind().filter(held).min_by_key(|p| p.left).unwrap_or(worst);
        let (content, mends) = (&self.view.content, used.works.past.mends);
        let whole = ff_combat::most_wear(content, item, used.parts, 0);
        let full = ff_combat::scarred_full(content, whole, mends);
        ff_combat::scarred_mend_cost(content, item, used.parts, used.left, full, mends)
    }

    /// How fast an arrow sinks.
    pub(crate) fn arrow_drop_mm_s2(&self) -> i32 {
        self.view.content.balance.get("fight_bow_drop_mm_s2").map_or(9810, |n| *n as i32)
    }

    /// How far the burst of this spell reaches. Above the staves come their deep ones.
    pub(crate) fn spell_radius_mm(&self, spell: u8) -> i32 {
        let name = ["gale", "frost", "ember"][usize::from(spell % DEEP)];
        let number = |id: &str, else_| self.view.content.balance.get(id).map_or(else_, |n| *n as i32);
        let deep = if spell >= DEEP { number("fight_spell_deep_radius_pct", 100) } else { 100 };
        number(&format!("fight_{name}_radius_mm"), 2000) * deep / 100
    }

    /// Food and water, 0 to 100.
    pub fn needs(&self) -> (u8, u8) {
        self.view.needs
    }

    /// What the own player has marked in their bag, see `PlayerCommand::Keep`.
    pub fn marks(&self) -> &[(ItemId, u8)] {
        &self.view.marks
    }

    /// The pieces of a recipe that are made and wait for the next presses.
    pub fn owed(&self, recipe: ff_content::RecipeId) -> u16 {
        self.view.owed.iter().find(|(r, _)| *r == recipe).map_or(0, |(_, n)| *n)
    }

    pub fn health(&self) -> &Health {
        &self.view.health
    }

    /// Breath of the player and what the next strike takes, 1 is a full breath. Full and nothing without a weapon.
    pub(crate) fn breath(&self) -> (f32, f32) {
        let Source::Online(s) = &self.source else { return (1.0, 0.0) };
        s.breath().unwrap_or((1.0, 0.0))
    }

    /// What strikes have met on this screen since this was last asked; the server's word on them comes later.
    pub fn take_touches(&mut self) -> Vec<Touch> {
        let Source::Online(s) = &mut self.source else { return vec![] };
        s.take_touches()
    }

    /// See `Fights::quick_for`.
    pub(crate) fn quick_for(&self) -> f32 {
        let Source::Online(s) = &self.source else { return 0.0 };
        s.quick_for()
    }

    /// See `Fights::holds`.
    pub(crate) fn holds(&self) -> (f32, f32) {
        let Source::Online(s) = &self.source else { return (0.0, 0.0) };
        s.holds()
    }

    /// In how many seconds the player gets up again. 0 for somebody who doesn't lie there.
    pub fn gets_up_in(&self) -> f64 {
        let (Some(until), Source::Online(s)) = (self.view.health.lies_until, &self.source) else { return 0.0 };
        (until as f64 - s.shown_steps()).max(0.0) / ff_base::STEPS_PER_SECOND as f64
    }

    /// What the player heals a wound with now, on which part of the body, and for how many seconds more.
    pub fn treating(&self) -> Option<(ItemId, u8, f64)> {
        let (item, part, until) = self.view.treating?;
        Some((item, part, self.seconds_to(until)?))
    }

    /// Which mate the player treats now, with what, on which part of the body, and for how many seconds more.
    pub fn nursing(&self) -> Option<(ff_api::PlayerId, ItemId, u8, f64)> {
        let (mate, item, part, until) = self.view.nursing?;
        Some((mate, item, part, self.seconds_to(until)?))
    }

    fn seconds_to(&self, step: u64) -> Option<f64> {
        let Source::Online(s) = &self.source else { return None };
        Some((step as f64 - s.shown_steps()).max(0.0) / ff_base::STEPS_PER_SECOND as f64)
    }

    /// Horses and hand carts in sight. The one the player rides is where the player is.
    pub fn vehicles(&self) -> &[Vehicle] {
        &self.view.vehicles
    }

    /// The deer, boar and hares that are near.
    pub fn animals(&self) -> &[Animal] {
        &self.view.animals
    }

    /// Horse carts on routes: all of the own team, and those of others in sight.
    pub fn carts(&self) -> &[Cart] {
        &self.view.carts
    }

    /// Where the last picture has them, the horse before its cart: feet in millimetres, heading in radians and
    /// millimetres a second.
    pub fn set_drawn_carts(&mut self, drawn: impl Iterator<Item = (EntityId, [f64; 3], f32, f64)>) {
        let turns = |turn: f32| (f64::from(turn) / std::f64::consts::TAU * 65536.0) as i32 as u16;
        let cart = |(entity, feet, turn, speed)| (entity, DrawnCart { feet, heading: turns(turn), speed });
        self.view.drawn_carts = drawn.map(cart).collect();
    }

    /// A cart, train or barge where it is seen and as fast, which is a little behind its news. One that no
    /// picture has yet is where the news has it.
    pub fn cart_as_drawn(&self, cart: &Cart) -> ([f64; 3], f64) {
        self.view.drawn_carts.get(&cart.entity).map_or((cart.feet, cart.speed), |d| (d.feet, d.speed))
    }

    /// Where one of them drives, with the tick it is at each point; nothing in a game without them.
    pub fn cart_way(&self, cart: EntityId) -> &[(u64, Pos)] {
        match &self.source {
            Source::Offline(_) => &[],
            Source::Online(s) => s.cart_way(cart),
        }
    }

    /// Barter offers of all teams, by yard.
    pub fn offers(&self) -> &BTreeMap<EntityId, ff_protocol::OfferSeen> {
        &self.view.offers
    }

    /// The own team's routes for them.
    pub fn routes(&self) -> &BTreeMap<EntityId, Vec<RouteStop>> {
        &self.view.routes
    }

    /// The old machines the team has learned from, by x and z.
    pub fn searched(&self) -> &BTreeSet<(i32, i32)> {
        &self.view.searched
    }

    /// The old machine the player stands at, and how far the search is in percent.
    pub fn searching(&self) -> Option<((i32, i32), u8)> {
        self.view.searching
    }

    /// The clocks the own team has looked at closely, each with whether the eye was a small one.
    pub fn clocks_seen(&self) -> &BTreeSet<(ff_content::ClockId, bool)> {
        &self.view.clocks_seen
    }

    /// For each public place the team was at, by x and z: the season it was last there, 0 to 3 from spring.
    pub fn places_seen(&self) -> &BTreeMap<(i32, i32), u8> {
        &self.view.places_seen
    }

    /// What the own team is raising, in sight. `PlayerCommand::Raise` goes on with it.
    pub fn outlines(&self) -> &BTreeMap<EntityId, Outline> {
        &self.view.outlines
    }
    /// The Mill Dams it knows of, and the own wheels that they touch.
    pub fn dams(&self) -> &BTreeMap<EntityId, DamSeen> {
        &self.view.dams
    }
    pub fn wheels(&self) -> &BTreeMap<EntityId, WheelSeen> {
        &self.view.wheels
    }
    /// So much a Mill Dam can hold back, in percent.
    pub fn dam_most(&self) -> u8 {
        self.view.dam_most()
    }
    /// The clockwork apprentice of this stand.
    pub fn apprentice(&self, stand: EntityId) -> Option<&ApprenticeSeen> {
        self.view.apprentices.get(&stand).map(|a| &a.now)
    }
    pub fn is_apprentice_stand(&self, entity: EntityId) -> bool {
        self.view.is_apprentice_stand(entity)
    }
    /// Whether this is a Mill Dam.
    pub fn is_dam(&self, entity: EntityId) -> bool {
        self.view.is_dam(entity)
    }
    /// Whether machines and parts of houses are raised by hand here, so that nobody has to pay before placing.
    pub fn raises(&self) -> bool {
        self.view.by_hand()
    }
    /// What has been fitted into the outlines: it lies side by side in them, each sort in its place.
    pub fn fitted(&self) -> impl Iterator<Item = (Pos, ItemId, u32)> + '_ {
        self.view.outlines.values().flat_map(|o| {
            let price = ff_building::still_missing(&self.view.content, &o.kind, &BTreeMap::new());
            let space = ff_building::outline_space(&self.view.content, &o.kind, o.pos, o.turn);
            let many = price.len() as i32 + 1;
            price.into_iter().zip(1..).filter_map(move |((item, _), i)| {
                let (n, space) = (*o.fitted.get(&item)?, space?);
                Some((Pos { x: space.low.x + (space.high.x - space.low.x) / many * i, ..o.pos }, item, n))
            })
        })
    }

    /// The own team's logs in the rivers: where each piece of a load floats now, in metres, and what it is.
    pub fn floating(&self) -> impl Iterator<Item = ([f32; 3], ItemId)> + '_ {
        let (tick, part) = self.moment();
        let step = (tick as f64 + f64::from(part)) * ff_base::STEPS_PER_TICK as f64;
        let speed = self.content().balance.get("drift_mm_s").copied().unwrap_or(2500);
        self.view.drifts.iter().flat_map(move |d| d.pieces(step, speed as f64))
    }

    /// The own team's parcels in sight. `PlayerCommand::Take` empties them.
    pub fn parcels(&self) -> &BTreeMap<EntityId, Parcel> {
        &self.view.parcels
    }

    /// The own bag, slot by slot.
    pub fn slots(&self) -> &[Option<Stack>] {
        &self.view.slots
    }

    /// The own bag, summed up by item.
    pub fn bag(&self) -> BTreeMap<ItemId, u32> {
        let mut sum = BTreeMap::new();
        self.view.slots.iter().flatten().for_each(|s| *sum.entry(s.item).or_default() += s.amount);
        sum
    }

    /// Would this succeed right now, and what would it cost? The server has the last word.
    pub fn can(&self, command: &PlayerCommand) -> Result<Amounts, Refusal> {
        use PlayerCommand::{
            AssignCart, CallHorse, Crank, DigCellar, Draw, DropItems, Equip, Fight, Forge, Gear, GiveToCall, Heel,
            Mend, OfferTrade, Pocket, RobCart, RobStore, SetRoute, Sheathe, SteerSpider, TakeSpider, UseSkill,
        };
        use PlayerCommand::{DealAgree, DealEnd, DealOffer};
        let needs_server = matches!(
            command,
            SetRoute { .. }
                | AssignCart { .. }
                | CallHorse {}
                | DigCellar { .. }
                | SteerSpider { .. }
                | TakeSpider { .. }
                | Heel { .. }
                | Pocket { .. }
                | DropItems { .. }
                | UseSkill {}
                | OfferTrade { .. }
                | DealOffer { .. }
                | DealAgree { .. }
                | DealEnd { .. }
                | GiveToCall { .. }
                | Crank { .. }
                | RobCart { .. }
                | RobStore { .. }
                | Draw {}
                | Sheathe {}
                | Fight { .. }
                | Equip { .. }
                | Mend { .. }
                | Forge { .. }
                | Gear { .. }
        );
        if needs_server && matches!(self.source, Source::Offline(_)) {
            return Err(Refusal::NotPossibleHere {});
        }
        let cost = self.view.can(command)?;
        match *command {
            PlayerCommand::Upgrade { entity } => self.price_of_next_tier(entity),
            PlayerCommand::SetPart { machine, slot, item } => {
                let view = self.machine(machine).ok_or(Refusal::NoSuchThing {})?;
                let inside = view.parts.get(usize::from(slot)).ok_or(Refusal::Invalid {})?;
                let right = item.is_none_or(|i| {
                    self.view.content.part(i).is_some_and(|p| p.slot == slot.min(ff_content::PART_SLOTS as u8))
                });
                if *inside == item || !right {
                    return Err(Refusal::NotPossibleHere {});
                }
                Ok(item.map(|i| (i, 1)).into_iter().collect())
            }
            PlayerCommand::PlacePart { machine, item }
                if hands::winds(&self.view, machine).as_ref() == Some(command) =>
            {
                Ok(vec![(item, 1)])
            }
            PlayerCommand::Muffle { machine, on } => {
                let view = self.machine(machine).ok_or(Refusal::NoSuchThing {})?;
                (view.muffled != on).then_some(cost).ok_or(Refusal::Invalid {})
            }
            PlayerCommand::PlacePart { machine, item } => {
                let view = self.machine(machine).ok_or(Refusal::NoSuchThing {})?;
                let heart = self.view.content.find_item(HOLLOW_HEART) == Some(item) && !view.on;
                let fits = view.part_missing && view.key_part.is_some_and(|k| k == item || heart);
                fits.then(|| vec![(item, 1)]).ok_or(Refusal::NotPossibleHere {})
            }
            _ => Ok(cost),
        }
    }

    fn price_of_next_tier(&self, entity: EntityId) -> Result<Amounts, Refusal> {
        let content = &self.view.content;
        let (factory, _) = self.factory(entity).ok_or(Refusal::NoSuchThing {})?;
        let next = factory.next_tier(content, entity).ok_or(Refusal::NotPossibleHere {})?;
        if factory.view(content, entity).is_some_and(|v| v.part_missing) {
            return Err(Refusal::NotEnoughItems {});
        }
        // Without unlocks nothing is locked, as on the made-up land.
        let order = |stage| content.stage(stage).map_or(0, |s| s.order);
        if self.view.unlocks.is_some() && order(next.stage) > order(self.view.progress.stage) {
            return Err(Refusal::NotUnlocked {});
        }
        next.build_cost.iter().try_for_each(|(item, n)| self.view.hold(*item, *n))?;
        Ok(next.build_cost.clone())
    }

    /// The great fair, plague or siege that is foretold or on, and what still waits of an
    /// earlier one. Their times are ticks as in `moment`.
    /// The factories of other teams that the player hears: from which way and how strongly.
    pub fn noises(&self) -> &[ff_protocol::NoiseSeen] {
        &self.view.noises
    }

    /// Whether an own machine is muffled, and how loud it is at work, in hundredths. `None` for one that makes no
    /// noise, and for what is not in sight.
    pub fn muffling(&self, entity: EntityId) -> Option<(bool, u64)> {
        self.factory(entity)?.0.muffling(&self.view.content, entity)
    }

    /// The craft that an own machine carries, and whose it is.
    pub fn craft(&self, entity: EntityId) -> Option<(Craft, Option<ff_api::PlayerId>)> {
        self.factory(entity)?.0.craft(entity)
    }

    /// How far an own machine is refined, and what the own hands could do about it. `None` for one that can't be.
    pub fn refining(&self, entity: EntityId) -> Option<Refined> {
        let (content, factory) = (&self.view.content, self.factory(entity)?.0);
        let Shape::Block { kind: ff_api::BuildKind::Machine { id }, .. } = self.view.building.get(entity)?.shape else {
            return None;
        };
        let (tier, had) = (factory.view(content, entity)?.tier, factory.lines(entity));
        let points = Some(content.refine_points(id, tier)).filter(|n| *n > 0)?;
        let extra = if self.view.able(Ability::ExtraPoint) { EXTRA_POINTS } else { 0 };
        let pct = self.view.own_knack().refine_pct;
        let line = |line: usize| {
            let next = had.with(line, had.steps(line) + 1).unwrap_or(had);
            RefinedLine {
                steps: had.steps(line),
                useful: content.may_refine(id, line),
                cost: content.refine_cost(id, tier, had, next, pct),
                then: factory.touch(content, entity, next).unwrap_or_default(),
            }
        };
        Some(Refined { most: points + extra, lines: (0..content.refining.len()).map(line).collect() })
    }

    /// Whether the own player could lend this machine a hand, if their hands did not rest.
    pub fn may_drive(&self, entity: EntityId) -> bool {
        let content = &self.view.content;
        let Some(Shape::Block { kind: ff_api::BuildKind::Machine { id }, .. }) =
            self.view.building.get(entity).map(|b| &b.shape)
        else {
            return false;
        };
        let guilds = self.calling().into_iter().flat_map(|c| [c.main, c.side]).flatten();
        let farm = content.machine(*id).is_some_and(|m| m.farm) && self.view.able(Ability::FarmHand);
        let ours = guilds.filter_map(|g| content.guild(g)).any(|g| g.has_machine(*id));
        let ours = ours || farm || self.view.able(Ability::AnyCraft);
        ours && self.factory(entity).is_some_and(|(f, _)| f.aid(entity).is_some())
    }

    pub fn lines(&self, entity: EntityId) -> ff_content::Lines {
        self.factory(entity).map(|(f, _)| f.lines(entity)).unwrap_or_default()
    }

    /// What craft and refining make of an own machine now.
    pub fn touch_of(&self, entity: EntityId) -> ff_content::Touch {
        let factory = self.factory(entity).map(|f| f.0);
        factory.and_then(|f| f.touch(&self.view.content, entity, f.lines(entity))).unwrap_or_default()
    }

    /// How loud each working machine of the site of `entity` is, in hundredths.
    pub fn site_noises(&self, entity: EntityId) -> Vec<(EntityId, u64)> {
        let site = self.view.site_of(entity);
        let noises = |(f, _): (&Factory, f32)| Some(f.noises(&self.view.content, site?));
        self.factory(entity).and_then(noises).unwrap_or_default()
    }

    /// For each own site, how loud each of its working machines is, in hundredths.
    pub fn own_noises(&self) -> Vec<Vec<(EntityId, u64)>> {
        let mine = self.view.building.all().filter(|(_, b)| b.team == self.view.team);
        let sites: BTreeMap<SiteId, EntityId> = mine.map(|(entity, b)| (b.site, entity)).collect();
        let noises = |(site, any): (SiteId, EntityId)| Some(self.factory(any)?.0.noises(&self.view.content, site));
        sites.into_iter().filter_map(noises).collect()
    }

    pub fn calls(&self) -> &[CallSeen] {
        &self.view.calls
    }

    /// The very rare finds that are foretold, lie somewhere or wait to be emptied. Their
    /// times are ticks as in `moment`.
    pub fn finds(&self) -> &[FindSeen] {
        &self.view.finds
    }

    /// Coins, stage, deliveries and what the market offers.
    /// The others of the own team, wherever they are, as of about a second ago.
    pub fn mates(&self) -> &[Mate] {
        &self.view.mates
    }

    /// The tall buildings of all teams, however far: only the kind and the place of each.
    pub fn skyline(&self) -> &[TallSeen] {
        &self.view.skyline
    }

    /// Marks, found places and buildings of the own team.
    pub fn team_map(&self) -> &TeamMap {
        &self.view.team_map
    }

    /// What the own team knows of the ground. `None`: there is nothing to find here, and every vein is on the map.
    pub fn known_ground(&self) -> Option<&KnownGround> {
        self.view.ground.as_ref()
    }

    pub fn own_rod(&self) -> OwnRod {
        self.view.rod
    }

    /// The rod that hears this ore, or the best one for everything.
    pub fn rod_for(&self, ore: Option<ItemId>) -> Option<RodHears> {
        self.view.rod_for(ore)
    }

    /// Whether a rod answers to this player.
    pub fn dowses(&self) -> bool {
        self.view.able(Ability::Dowse) && self.view.ground.is_some()
    }

    fn rod_in_hand(&self) -> bool {
        let tool = self.tool_in_hand().and_then(|t| self.view.content.item(t)?.tool);
        tool.is_some_and(|t| t.kind == ToolKind::Rod)
    }

    /// How the whole factory of the team stood a moment ago, and asks the server for how it stands now.
    /// `None` until the first answer.
    pub fn overview(&self) -> Option<&FactoryOverview> {
        self.look_over.set(true);
        self.view.overview.as_ref()
    }

    /// Says a line to the own team. False without a server, or when it is empty or too long.
    pub fn say(&mut self, text: &str) -> bool {
        self.tell(&ClientMessage::Say { text: text.to_owned() })
    }

    /// Shows the own team where the player looks.
    pub fn point(&mut self) -> bool {
        let Some(pos) = self.pointed_at() else { return false };
        self.tell(&ClientMessage::Point { pos })
    }

    /// Shows a gesture to all around: one of `EMOTES`, counted from 1, or 0 to end it.
    pub fn emote(&mut self, kind: u8) -> bool {
        self.tell(&ClientMessage::Emote { kind })
    }

    /// Takes this tool out of the bag into the hand, where it waits. False when it is none or isn't carried, and while
    /// the line is being made: the server ends a line that says this before the player is in.
    pub fn hold_tool(&mut self, tool: ItemId) -> bool {
        if matches!(self.source, Source::Online(_)) && self.state() != &State::Playing {
            return false;
        }
        if self.view.tool_waiting(Some(tool)) != Some(tool) {
            return false;
        }
        self.hold(None);
        self.view.hands.tool = Some(tool);
        // The blow or the work before was done with another one.
        self.view.hands.swung = None;
        if matches!(self.view.does.doing, Doing::Gathering {} | Doing::Swinging {}) {
            self.view.does.in_hand = Some(tool);
        }
        self.tell(&ClientMessage::Holds { tool });
        true
    }

    /// The tool that waits in the hand, as far as nothing to build is in it.
    pub fn tool_in_hand(&self) -> Option<ItemId> {
        self.view.tool_waiting(self.view.hands.tool).filter(|_| self.view.hands.grip.choice().is_none())
    }

    /// Sends 40 ms of the own voice, or that it ended if `sound` is empty. Lost while the line is down.
    pub fn speak(&mut self, number: u16, sound: Vec<u8>) -> bool {
        let ends = sound.is_empty();
        let told = self.state() == &State::Playing && self.tell(&ClientMessage::Voice { number, sound });
        self.view.voices.own_us = (told && !ends).then_some(0);
        told
    }

    /// Whether the own voice goes out right now.
    pub fn speaks(&self) -> bool {
        self.view.voices.own_us.is_some()
    }

    /// Whether the player talks into a microphone that gives nothing.
    pub fn microphone_deaf(&mut self, deaf: bool) {
        self.view.voices.deaf = deaf;
    }

    pub fn is_microphone_deaf(&self) -> bool {
        self.view.voices.deaf
    }

    /// Whose voices are wanted: of the own team, and of others nearby. Those who are not let in don't hear
    /// this player either. It holds for every server from then on.
    pub fn hears(&mut self, team: bool, others: bool) {
        if let Source::Online(online) = &mut self.source {
            online.hears = (team, others);
        }
    }

    /// What was said since the last call, in the order in which it came.
    pub fn voices(&mut self) -> Vec<VoicePiece> {
        std::mem::take(&mut self.view.voices.pieces)
    }

    /// Who spoke lately, the latest first, also those who are muted.
    pub fn speakers(&self) -> &[Speaker] {
        &self.view.voices.speakers
    }

    pub fn mute(&mut self, name: &str, yes: bool) {
        self.view.voices.mute(name, yes);
    }

    pub fn is_muted(&self, name: &str) -> bool {
        self.view.voices.is_muted(name)
    }

    /// Muted players stay muted in the next game.
    pub fn keep_muted_in(&mut self, file: std::path::PathBuf) {
        self.view.voices.keep_in(file);
    }

    /// A line of chat that only this player sees.
    pub fn note(&mut self, name: &str, text: &str) {
        let player = self.player().unwrap_or(ff_api::PlayerId(0));
        self.view.talk.said(player, name.to_owned(), text.to_owned());
    }

    fn tell(&mut self, message: &ClientMessage) -> bool {
        let Source::Online(online) = &mut self.source else { return false };
        let fits = message.encode().is_ok();
        if fits {
            online.put(message);
        }
        fits
    }

    /// The lines of chat of the own team, oldest first.
    pub fn said(&self) -> &[Said] {
        &self.view.talk.lines
    }

    /// What rang, was struck or robbed at the own base a moment ago.
    pub fn alarms(&self) -> &[Alarm] {
        &self.view.talk.alarms
    }

    /// The places the own team points at right now.
    pub fn points(&self) -> &[Point] {
        &self.view.talk.points
    }

    /// The own skills that rest, by number, with the microseconds left.
    pub fn rests(&self) -> &BTreeMap<u8, u64> {
        &self.view.talk.rests
    }

    /// How many microseconds the own hands still rest that were lent to a machine.
    pub fn hands_rest(&self) -> u64 {
        self.view.talk.hands_rest
    }

    /// The guilds and master works of the own player. `None`: they never joined one.
    pub fn calling(&self) -> Option<&Calling> {
        self.view.calling_of(self.view.player?)
    }

    /// The maker's mark on what a team makes, 1 to `ff_api::CRESTS`.
    pub fn crest(&self, team: ff_api::TeamId) -> u8 {
        let chosen = self.progress().crests.iter().find(|c| c.0 == team);
        ff_api::crest_of(chosen.map(|c| c.1), team)
    }

    /// The guild of the own player, and those of the others in the team.
    pub fn guilds(&self) -> (Option<Guild>, Vec<Guild>) {
        self.view.guilds()
    }

    pub fn progress(&self) -> &TeamNews {
        &self.view.progress
    }

    /// What the team has unlocked, in rising order. On the made-up land that is everything.
    pub fn unlocks(&self) -> Vec<ff_content::UnlockId> {
        match &self.view.unlocks {
            Some(have) => have.iter().copied().collect(),
            None => (0..).map(ff_content::UnlockId).zip(&self.view.content.unlocks).map(|(id, _)| id).collect(),
        }
    }

    /// Everything built that this client knows, for example to aim at.
    pub fn building(&self) -> &Building {
        &self.view.building
    }

    fn factory(&self, entity: EntityId) -> Option<(&Factory, f32)> {
        self.source.factory(&self.view, entity)
    }

    /// Why this stands still. `None` when it doesn't, or can't be seen.
    pub fn why(&self, entity: EntityId, known: &mut Traces) -> Option<Why> {
        self.factory(entity)?.0.why(self.content(), entity, known)
    }

    /// The tick that is drawn, and the way from there to the next one, 0 to 1. Everything
    /// that is drawn of factories lies between these two.
    pub fn moment(&self) -> (u64, f32) {
        self.source.moment()
    }

    /// What the great event where the player stands would take out of the bag now: the item, how many, and how many
    /// stay in the bag.
    pub fn call_takes(&self) -> Option<(ItemId, u32, u32)> {
        self.view.call_takes(self.moment().0)
    }

    /// Machines and belts that reach into a ball of `radius` around `middle`, in
    /// millimetres, all at the tick of `moment`. Only of the own team: nobody hears what
    /// goes on inside the factories of others.
    pub fn near(&self, middle: [f64; 3], radius: f64) -> Near {
        let site = |site: SiteId| match &self.source {
            Source::Offline(s) => Some((s.factory().0, s.moment().0)),
            Source::Online(s) => s.mirrors.get(&site)?.shown(),
        };
        near::near(&self.view, self.moment(), site, middle, radius)
    }

    /// The machines of the own team at every distance, without belts and pipes: for the signs that
    /// are seen from a hill. Costs a look at each of them, so not for every tick.
    pub fn machine_states(&self) -> Near {
        let site = |site: SiteId| match &self.source {
            Source::Offline(s) => Some((s.factory().0, s.moment().0)),
            Source::Online(s) => s.mirrors.get(&site)?.shown(),
        };
        near::machines(&self.view, self.moment(), site, self.me().feet)
    }

    /// The signal ropes that lead to something of the own team within a ball of `radius` around `middle`, in
    /// millimetres.
    pub fn ropes(&self, middle: [f64; 3], radius: f64) -> Vec<Roped> {
        let site = |site: SiteId| match &self.source {
            Source::Offline(s) => Some((s.factory().0, s.moment().0)),
            Source::Online(s) => s.mirrors.get(&site)?.shown(),
        };
        near::ropes(&self.view, site, middle, radius)
    }

    /// The copies of sites that the client computes along with the server.
    pub fn mirrors(&self) -> Vec<MirrorReport> {
        let Source::Online(s) = &self.source else { return vec![] };
        let report = |(site, m): (&SiteId, &mirror::Mirror)| MirrorReport {
            site: *site,
            shown_tick: m.shown().map(|s| s.1),
            confirmed: m.confirmed,
        };
        s.mirrors.iter().map(report).collect()
    }

    /// The tick that is drawn of a site and the hash of its whole state, to compare it with
    /// the server's. This takes a while: for tests, not for every frame.
    pub fn mirror_hash(&self, site: SiteId) -> Option<(u64, StateHash)> {
        let Source::Online(s) = &self.source else { return None };
        let (factory, tick) = s.mirrors.get(&site)?.shown()?;
        let mut bytes = Vec::new();
        factory.write_site(site, &mut bytes);
        Some((tick, StateHash::of(&bytes)))
    }

    /// How often a copy of a site differed from the server and was sent again. Every one
    /// is a mistake in the game.
    pub fn differences(&self) -> u64 {
        match &self.source {
            Source::Offline(_) => 0,
            Source::Online(s) => s.differences,
        }
    }

    /// How often the server spoke of the own fighter, and how often that was not what was shown already. Blades that
    /// meet are known here only as they were a moment ago, so in a fight the two differ now and then.
    pub fn fight_words(&self) -> (u64, u64) {
        match &self.source {
            Source::Offline(_) => (0, 0),
            Source::Online(s) => s.words,
        }
    }

    /// The state of a machine, chest or junction. `None` when it is too far away or
    /// belongs to another team.
    pub fn machine(&self, entity: EntityId) -> Option<MachineView> {
        self.factory(entity)?.0.view(&self.view.content, entity)
    }

    /// The limits set on a store of the own team: see `PlayerCommand::SetStoreLimit`.
    pub fn store_limits(&self, entity: EntityId) -> Vec<(Option<ItemId>, u32)> {
        self.factory(entity).map_or(vec![], |(f, _)| f.limits(entity).to_vec())
    }

    /// What a lever, watcher or signal gate says, and what hangs on it. The same for whatever has a switch.
    pub fn signals(&self, entity: EntityId) -> Option<Signals> {
        self.factory(entity)?.0.signals(entity)
    }

    /// How far a signal rope reaches, in millimetres.
    pub fn signal_reach(&self) -> u64 {
        self.view.signal_reach()
    }

    /// Whether a new signal rope could lead from one to the other, wherever the player stands.
    pub fn may_wire(&self, from: EntityId, to: EntityId) -> bool {
        let (Some(site), content) = (self.view.site_of(from), &self.view.content) else { return false };
        let reaches = self.view.building.apart(content, from, to).is_some_and(|far| far <= self.signal_reach());
        let change = ff_api::SiteChange::Wire { from, to, on: true };
        reaches && self.factory(from).is_some_and(|f| f.0.check(content, site, &change).is_ok())
    }

    /// What lies in all of these together. In a large factory that is much faster than to ask
    /// [`Self::machine`] for each of them.
    pub fn inside(&self, machines: impl IntoIterator<Item = EntityId>) -> BTreeMap<ItemId, u64> {
        let mut all: Vec<(SiteId, EntityId)> =
            machines.into_iter().filter_map(|e| Some((self.view.site_of(e)?, e))).collect();
        all.sort_unstable();
        all.dedup();
        let mut sum = BTreeMap::new();
        for wanted in all.chunk_by(|a, b| a.0 == b.0) {
            let (site, first) = wanted[0];
            let Some((factory, _)) = self.factory(first) else { continue };
            factory.look(&self.view.content, site, wanted.iter().map(|w| w.1), |_, seen| {
                if let Seen::Machine(m) = seen {
                    m.inside(|item, n| *sum.entry(item).or_default() += u64::from(n));
                }
            });
        }
        sum
    }

    /// The items that stand first in a chest, as the players arranged it.
    pub fn order(&self, entity: EntityId) -> &[ItemId] {
        self.factory(entity).map_or(&[], |(factory, _)| factory.order(entity))
    }

    /// How much of the last minute a crafter or extractor has worked, in percent. It counts
    /// from when its site was last sent, so it is less than a minute at first.
    pub fn worked(&self, entity: EntityId) -> Option<u8> {
        self.factory(entity)?.0.worked(entity)
    }

    /// What the power network of a machine or gearbox gives and needs.
    pub fn power(&self, entity: EntityId) -> Option<Power> {
        self.factory(entity)?.0.power(entity)
    }

    /// All about the shaft network that something of the own team hangs on. Walks through the whole network.
    pub fn network(&self, entity: EntityId) -> Option<Network> {
        self.factory(entity)?.0.network(self.content(), entity)
    }

    /// What a shaft between these two would do, before it is laid.
    pub fn if_joined(&self, a: EntityId, b: EntityId) -> Option<Joined> {
        self.factory(a)?.0.if_joined(self.content(), a, b)
    }

    /// The goods on a belt in ticks along it, from its end to its start.
    pub fn belt_view(&self, entity: EntityId) -> Option<BeltView> {
        self.factory(entity)?.0.belt_view(entity)
    }

    /// The items on a belt as they are at this very moment, from its end to its start.
    pub fn belt(&self, entity: EntityId) -> Vec<OnBelt> {
        let Some((factory, part)) = self.factory(entity) else { return vec![] };
        let Some(belt) = factory.belt_view(entity) else { return vec![] };
        let along = |a: u32, b: u32| (a as f32 + (b as f32 - a as f32) * part) / belt.travel.max(1) as f32;
        belt.items.iter().map(|&(item, a, b)| OnBelt { item, along: along(a, b).min(1.0) }).collect()
    }

    pub fn content(&self) -> &Arc<Content> {
        &self.view.content
    }

    /// All text ids of one kind, by number. The kinds are those of `ff_content`.
    fn names(&self, kind: u32) -> Vec<&str> {
        macro_rules! ids {
            ($($id:ident $list:ident),*) => {
                match kind {
                    $(k if k == u32::from(ff_content::$id::KIND) => {
                        self.view.content.$list.iter().map(|e| e.id.as_str()).collect()
                    })*
                    _ => vec![],
                }
            };
        }
        ids!(ItemId items, RecipeId recipes, MachineId machines, TransportId transports,
            StructureId structures, ResourceId resources, UnlockId unlocks)
    }

    /// Without a server only: stands the player at a place on the ground, to film what is far away.
    pub fn stand_at(&mut self, x: i32, z: i32) {
        if let Source::Offline(_) = self.source {
            let y = ff_api::Ground::height(&*self.view.land, x, z);
            self.view.walker = walker::Walker::at(ff_base::Pos::new(x, y, z));
        }
    }

    /// Without a server only, where everything stands at once: something half raised by hand, to film it.
    pub fn show_outline(&mut self, outline: Outline) {
        if let Source::Offline(_) = self.source {
            let next = self.view.outlines.last_key_value().map_or(u32::MAX / 2, |(e, _)| e.0 + 1);
            self.view.outlines.insert(EntityId(next), outline);
        }
    }

    /// Without a server only: logs that float from one place to another for so many seconds, to film them.
    pub fn show_logs(&mut self, from: Pos, to: Pos, item: ItemId, amount: u32, seconds: u64) {
        if let Source::Offline(_) = self.source {
            let there = self.moment().0 * ff_base::STEPS_PER_TICK + seconds * ff_base::STEPS_PER_SECOND;
            let seen = ff_protocol::DriftSeen { from, to, item, amount, there };
            let new = floating::Drift::all(vec![seen], &self.view.drifts, &self.view.land);
            self.view.drifts.extend(new);
        }
    }

    /// The land: heights through `ff_api::Ground`, ore places, sites.
    pub fn land(&self) -> &Arc<Map> {
        &self.view.land
    }

    /// The corners of a way for somebody who walks on their own from one place to another,
    /// both included, round what the players have built. The straight line while nothing
    /// built is on it: the caller's own walks keep clear of what the map has. An end that
    /// was built over moves beside it. `None` when there is no way.
    pub fn way(&self, from: Spot, to: Spot) -> Option<Vec<Spot>> {
        let built = Land { ground: &*self.view.land, solids: &self.view.building };
        if way::clear(built, from, to) {
            return Some(vec![from, to]);
        }
        let solids = (&self.view.cleared(), &self.view.building);
        let land = Land { ground: &*self.view.land, solids: &solids };
        let end = |p| if way::blocked(built, p) { way::free_near(land, p, 2000) } else { Some(p) };
        self.ways.find(land, end(from)?, end(to)?)
    }
}

pub use apprentices::{Walking, APPRENTICES};
/// Which machines are yards, and for which vehicles.
pub use ff_animals::carts;
