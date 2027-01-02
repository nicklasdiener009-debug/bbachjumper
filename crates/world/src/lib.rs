//! One world: all parts together, driven only by commands. See docs/plan/INTERFACES.md.
//!
//! `lib.rs` holds the world and its clock, `commands.rs` what commands do, `mounts.rs`
//! those for horses and hand carts, `carts.rs` those for carts on routes, `parcels.rs`
//! taking down many things at once and what waits then, `sites.rs` whose site is whose,
//! `blueprints.rs` old machines that give plans,
//! `raids.rs` the raid hours, `raiders.rs` raids between two teams of this world,
//! `market.rs` the prices at the Market Hall, `guilds.rs` the guild of each player, `fights.rs` who fights whom,
//! `finds.rs` the very rare finds, `wild.rs` the game to hunt, `calls.rs` the great fair, the plague and the siege,
//! `state.rs` how a world is written and read, and the proof
//! that no item appears or vanishes.

mod abbey;
mod abilities;
mod aid;
mod aims;
mod apprentice;
mod arrows;
mod beasts;
mod blueprints;
mod breeding;
mod caches;
mod calls;
mod carried;
mod carts;
mod cellars;
mod clockhound;
mod commands;
mod covers;
mod crank;
mod crests;
mod dams;
mod danger;
mod deals;
mod deeds;
mod defences;
mod falls;
mod fights;
mod finds;
mod fires;
mod flocks;
mod floods;
mod folk;
mod gear;
mod ground;
mod grown;
mod guards;
mod guests;
mod guilds;
mod hounds;
mod hour;
mod keepsakes;
mod kit;
mod lessons;
mod market;
mod marks;
mod mines;
mod mounts;
mod needs;
mod noise;
mod nursing;
mod orders;
mod parcels;
mod raid_sight;
mod raiders;
mod raids;
mod raising;
mod reports;
mod river;
mod round;
mod seasons;
mod signs;
mod sites;
mod size;
mod skills;
mod sparring;
mod spells;
mod spiders;
mod spoils;
mod state;
mod stores;
mod strays;
mod tend;
mod tools;
mod traces;

mod tracks;
mod travel;
mod veins;
mod village;
mod wagons;
mod waking;
mod walls;
mod watch;
mod ways;
mod wharf;
mod wild;
mod woods;
mod works;
mod wounds;

pub use arrows::Arrow;
pub use blueprints::Hunt;
pub use calls::{Call, Calls, Share};
pub use carried::Carried;
pub use covers::{Weave, Weaving};
pub use danger::MOST_DANGER;
pub use deals::{DealView, Deals, Stall};
pub use ff_factory::{Beginning, Overview, State as MachineState, Survey};
pub use fights::{Fights, Group, Hurt, Wish, LEGS};
pub use finds::{Find, Finds};
pub use gear::Piece;
pub use guards::Kind as GuardKind;
pub use guests::{Guest, Guests};
pub use hour::Hour;
pub use kit::brews::{Brews, Cloud, Recipe, Vat};
pub use kit::{Kit, Kits};
pub use market::{MarketGood, MarketView};
pub use noise::{Noisy, MOST_HEARD};
pub use parcels::Parcel;
pub use raid_sight::{RaidAttack, RaidSight, MOST_WALLS as MOST_DAMAGED_WALLS};
pub use raiders::{Match, Raiders};
pub use raids::{Bound, RaidNews};
pub use raising::Outline;
pub use reports::{RaidReport, Taken, Taker, MOST_LINES as MOST_REPORT_LINES, MOST_NAMES as MOST_REPORT_NAMES};
pub use signs::{Keeper, SignSeen, Signs, Sold, MOST_SIGNS, MOST_SOLD};
pub use spiders::Spider;
pub use state::{Balance, SITE};
pub use tracks::Track;
pub use walls::StoreLook;

pub use apprentice::ApprenticeView;
pub use dams::{DamView, Touch};
use ff_animals::{Animals, Carts};
use ff_api::{Aim, Audience, EntityId, Event, Look, PlayerId, SiteChange, SiteId, Stack, TeamId};
use ff_base::{STEPS_PER_SECOND, STEPS_PER_TICK};
use ff_building::{Above, Building};
use ff_content::{Content, ItemId, RecipeId, UnlockId};
use ff_factory::Factory;
use ff_players::{Done, Player, Players};
#[cfg(not(feature = "campaign-test"))]
use ff_progress::Progress;
/// The whole-game test plans its way round the clocks with them.
#[cfg(feature = "campaign-test")]
pub use ff_progress::{Goal, Progress};
use ff_terrain::Map;
pub use ground::{Heard, TeamGround, Under, MOST_READINGS};
pub use marks::{Mark, TeamMarks};
pub use orders::OrderView;
use raids::RaidHours;
use sites::Sites;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
pub use traces::TeamTraces;
pub use village::{VillageGood, VillageView, Villages};
pub use wharf::Book;
pub use works::WorkView;
pub use wounds::{Gait, Wounds, BLEEDS, BLEEDS_HEAVILY, BROKEN, SPLINTED};

/// What a loaded world can't be: damaged, or made with something that no longer exists.
pub type LoadError = String;

#[derive(Clone)]
pub struct World {
    content: Arc<Content>,
    map: Arc<Map>,
    seed: u64,
    epoch: u32,
    step: u64,
    /// The next id for something built.
    next_entity: u32,
    progress: Progress,
    players: Players,
    building: Building,
    /// What the Hedgeweavers weave, see `covers.rs`, and the closed skins. The second is not part of the state.
    weaves: covers::Weaves,
    skins: ff_building::Skins,
    factory: Factory,
    animals: Animals,
    wild: ff_animals::Wild,
    beasts: beasts::Beasts,
    hounds: hounds::Hounds,
    /// The flasks and vats, see `kit/`.
    brews: kit::brews::Brews,
    clock_hounds: BTreeMap<EntityId, clockhound::ClockHound>,
    carts: Carts,
    fights: Fights,
    folk: folk::AllFolk,
    needs: needs::AllNeeds,
    learners: skills::AllLearners,
    grown: grown::AllGrown,
    tending: tend::AllTending,
    nursing: nursing::AllNursing,
    parcels: BTreeMap<EntityId, Parcel>,
    outlines: BTreeMap<EntityId, Outline>,
    /// Chests at places that were taken from.
    emptied: caches::Emptied,
    woods: woods::Woods,
    /// Fires and stakes at veins, and the hearts that were found.
    veins: veins::Veins,
    /// Logs on their way down a river.
    drifts: Vec<river::Drift>,
    /// What players lay out for each other, face to face.
    deals: deals::Deals,
    /// The sluices of the Mill Dams.
    dams: dams::Dams,
    /// Which water the dams and wheels stand in. Not part of the state.
    waters: dams::Waters,
    /// How loud each site is, and what its team has been told of it.
    noises: noise::Noises,
    apprentices: apprentice::Apprentices,
    fires: fires::Fires,
    tracks: tracks::Tracks,
    flocks: flocks::Flocks,
    hour: hour::Hour,
    /// None for a content that the market's tuning doesn't fit.
    market: Option<ff_economy::Market>,
    /// What villages want built, from `ff-economy`; and how far each is.
    works: ff_economy::works::Works,
    built: works::State,
    /// Coins that the market's shop has taken out of the world.
    retired: u64,
    crests: BTreeMap<TeamId, u8>,
    /// What each team works towards, see `team_aim`.
    aims: BTreeMap<TeamId, Aim>,
    /// Who holds which hand crank.
    cranks: BTreeMap<ff_api::EntityId, ff_api::PlayerId>,
    finds: Finds,
    hunts: blueprints::Hunts,
    guilds: guilds::Guilds,
    calls: Calls,
    /// How the last raid hour went for each team.
    reports: BTreeMap<TeamId, RaidReport>,
    /// What teams made and lost, who is away since when, and the season's contest.
    seasons: seasons::Seasons,
    /// The bedroll each player wakes beside who has one.
    waking: BTreeMap<PlayerId, ff_api::EntityId>,
    /// What the wall stores feed and guard. Worked out anew after loading.
    store_looks: Vec<StoreLook>,
    sites: Sites,
    hours: RaidHours,
    guests: guests::Guests,
    carried: std::collections::BTreeMap<ff_api::TripId, carried::Carried>,
    homecomings: std::collections::BTreeMap<PlayerId, travel::Homecoming>,
    deeds: deeds::DeedBook,
    cellars: cellars::Cellars,
    spiders: spiders::Spiders,
    /// Whose sign is on what was stolen.
    signs: signs::Signs,
    /// Guard posts that were wound up, see `watch.rs`.
    wound: BTreeSet<EntityId>,
    /// Beside `reports`: what each raider took home from the raided team.
    takers: BTreeMap<TeamId, Vec<Taker>>,
    contracts: orders::Contracts,
    villages: village::AllVillages,
    expedition: Option<round::Expedition>,
    /// Guards to practise with, where the map has a spot for one.
    sparring: BTreeMap<PlayerId, ff_base::Pos>,
    /// The stray that comes just now, while it draws its sword. Not part of the state.
    stray_comes: Option<(PlayerId, ff_base::Pos, u16)>,
    /// Only those that are not how everybody starts.
    looks: BTreeMap<PlayerId, Look>,
    travel: Option<travel::Travel>,
    marks: marks::Marks,
    traces: traces::Traces,
    /// What each team knows of the ground.
    grounds: ground::Grounds,
    balance: BTreeMap<ItemId, Balance>,
    /// Everybody whose body still stands there without them, with the step at which they
    /// left.
    left: BTreeMap<PlayerId, u64>,
    /// Waiting to be taken by the server. Not part of the state.
    events: Vec<(Audience, Event)>,
    changes: Vec<(SiteId, u64, SiteChange)>,
    /// What the machines have from clocks and raids. Not part of the state.
    aided: aid::Aided,
    /// Where rocks come down, found at the first look. Not part of the state.
    chutes: Option<Arc<[Vec<ff_base::Pos>]>>,
    /// What was true at the last look at the lessons. Not part of the state.
    seen_true: BTreeMap<(TeamId, UnlockId), Vec<bool>>,
}

impl World {
    /// Refused only for content in which a number is missing.
    pub fn new(content: Arc<Content>, map: Arc<Map>, seed: u64) -> Result<Self, LoadError> {
        let animals = Animals::new(ff_animals::Rules::new(&content, map.scale())?);
        let carts = Carts::new(&content)?;
        let factory = Factory::new(&content, map.sites());
        let fights = Fights::new(&content, map.scale())?;
        let sites = Sites::new(&map);
        let hours = RaidHours::new(&content)?;
        let wild = wild::wild(&content, &map, seed);
        let works = works::new(&content);
        let market = market::new(&content, &map);
        let sparring = sparring::sparring(&map);
        Ok(Self {
            content,
            map,
            seed,
            epoch: 0,
            step: 0,
            next_entity: 1,
            progress: Progress::new(),
            players: Players::new(),
            building: Building::new(),
            weaves: Default::default(),
            skins: Default::default(),
            factory,
            animals,
            wild,
            carts,
            fights,
            folk: Default::default(),
            needs: Default::default(),
            learners: Default::default(),
            grown: Default::default(),
            tending: Default::default(),
            nursing: Default::default(),
            aided: Default::default(),
            parcels: BTreeMap::new(),
            outlines: BTreeMap::new(),
            deals: Default::default(),
            market,
            works,
            built: Default::default(),
            retired: 0,
            crests: BTreeMap::new(),
            aims: BTreeMap::new(),
            cranks: BTreeMap::new(),
            finds: Finds::default(),
            hunts: BTreeMap::new(),
            guilds: guilds::Guilds::default(),
            calls: Calls::default(),
            reports: BTreeMap::new(),
            seasons: Default::default(),
            waking: BTreeMap::new(),
            store_looks: Vec::new(),
            sites,
            hours,
            guests: Default::default(),
            carried: Default::default(),
            homecomings: Default::default(),
            deeds: Default::default(),
            cellars: Default::default(),
            spiders: Default::default(),
            signs: Default::default(),
            wound: BTreeSet::new(),
            takers: BTreeMap::new(),
            contracts: Default::default(),
            villages: Default::default(),
            expedition: None,
            sparring,
            stray_comes: None,
            beasts: Default::default(),
            hounds: Default::default(),
            brews: Default::default(),
            clock_hounds: Default::default(),
            looks: BTreeMap::new(),
            travel: None,
            marks: BTreeMap::new(),
            traces: BTreeMap::new(),
            grounds: ground::Grounds::default(),
            emptied: BTreeMap::new(),
            woods: Default::default(),
            veins: Default::default(),
            drifts: vec![],
            dams: Default::default(),
            waters: Default::default(),
            noises: Default::default(),
            apprentices: Default::default(),
            fires: Default::default(),
            tracks: Default::default(),
            flocks: Default::default(),
            hour: Default::default(),
            balance: BTreeMap::new(),
            left: BTreeMap::new(),
            events: vec![],
            changes: vec![],
            chutes: None,
            seen_true: BTreeMap::new(),
        })
    }

    /// One step of a 60th of a second.
    pub fn advance(&mut self) {
        self.watch_homing(Self::advance_by_one);
    }

    fn advance_by_one(&mut self) {
        let before = self.expedition.as_ref().map(|_| self.bodies().map(|(id, p)| (id, p.pos)).collect());
        self.set_paces();
        self.set_tool_paces();
        self.clock_hounds_step();
        let mut carried = self.ride();
        for player in self.fights.held() {
            if let Some(p) = self.players.get(player) {
                carried.entry(player).or_insert(p.pos);
            }
        }
        // Work that belongs to a bench waits while its maker is away from it.
        // What a guild member makes faster by hand: in percent of the usual speed. 0: it waits.
        let mut paces = BTreeMap::new();
        for (id, p) in self.bodies() {
            let who = commands::Who { id, team: p.team, pos: p.pos };
            for (recipe, _) in self.players.crafting(id) {
                let away = self.at_its_bench(&who, recipe).is_err() && !self.handy(id, recipe);
                let item = self.content.recipe(recipe).and_then(|r| r.outputs.first()).map(|(item, _)| *item);
                let speed = item.filter(|_| !away).map_or(0, |item| self.hand_speed(id, item));
                paces.insert((id, recipe), speed);
            }
        }
        self.work_from_chests(&paces, &carried);
        // Trees and rocks belong to the land.
        let nature = self.woods.cleared(&self.map);
        let (solids, hard) = ((&nature, &self.building), (&nature, &self.skins));
        let (above, hard) = (Above { land: &*self.map, skins: &self.skins }, (&hard, &self.building));
        let walks: BTreeMap<PlayerId, ff_building::Walks> = match self.skins.is_empty() {
            true => BTreeMap::new(),
            false => self.bodies().map(|(id, p)| (id, self.skin_walk(id, p))).collect(),
        };
        let around = |id: PlayerId, _: &Player| {
            let walks = walks.get(&id).copied().unwrap_or(ff_building::Walks::Under);
            walks.ground((&*self.map, &above), (&solids, &hard))
        };
        let pace = |player, id: RecipeId, _: &ff_content::Recipe| paces.get(&(player, id)).copied().unwrap_or(100);
        for done in self.players.step_where(&self.content, &carried, &around, &pace) {
            match done {
                Done::Landed { player, speed } => self.lands(player, speed),
                Done::Mined { player, item, amount } => self.mined(player, item, amount),
                Done::Crafted { player, recipe, used, made } => {
                    self.shows_making(player, recipe);
                    self.learn_by_hand(player, recipe);
                    self.practise(player, skills::BUILDING, "skill_for_making");
                    used.iter().for_each(|s| self.count(|b| &mut b.used, &[(s.item, s.amount)]));
                    for Stack { item, amount } in made {
                        self.count(|b| &mut b.crafted, &[(item, amount)]);
                        self.tell(player, Event::Crafted { item, amount });
                    }
                }
            }
        }
        self.tick_woods();
        self.tick_cranks();
        self.things_fall();
        self.grass_burns();
        self.fight();
        self.kit_step();
        self.tend();
        self.nurse();
        if let Some(before) = before {
            self.step += 1;
            self.round_step(before);
            return;
        }
        if (self.step + 1).is_multiple_of(STEPS_PER_TICK) {
            self.drive();
            self.tick_apprentices();
            self.feed_animals();
        }
        self.collect_returns();
        self.step += 1;
        if self.step.is_multiple_of(STEPS_PER_SECOND) {
            self.tick_needs();
            self.mend_slowly();
            self.refill_caches();
        }
        self.watch_deals();
        self.find_places();
        self.tick_ground();
        self.work_veins();
        self.drift();
        self.wear_tracks();
        let stays = self.number("away_body_seconds", 300) * STEPS_PER_SECOND;
        let long_gone = self.left.iter().filter(|(_, left)| self.step >= **left + stays).map(|(player, _)| *player);
        let going: Vec<PlayerId> = long_gone.filter(|player| !self.body_has_to_stay(*player)).collect();
        for player in going {
            // Who is gone for long no longer keeps a horse from the others.
            let solids = (&(&self.woods.cleared(&self.map), &self.skins), &self.building);
            if let Ok(pos) = self.animals.dismount(player, &*self.map, &solids) {
                self.players.put(player, pos);
            }
            self.left.remove(&player);
            self.players.put_away(player);
        }
        if self.step.is_multiple_of(STEPS_PER_TICK) {
            self.factory.tick(&self.content);
            self.tick_weaves();
            self.tick_market();
            self.tally_made();
            self.tick_contest();
            self.tick_orders();
            self.tick_villages();
            self.tick_keepsakes();
            self.tick_tables();
            self.tick_vats();
            self.listen();
            self.watch_sites();
            self.learn();
            self.tick_raids();
            self.tick_raiders();
            self.tick_signs();
            self.tick_finds();
            self.tick_calls();
        }
        self.hunt_blueprints();
        self.tick_wild();
        self.beasts_step();
        self.flocks_step();
        self.blades_meet_hounds();
        self.hounds_step();
        self.spiders_step();
        self.breed();
    }

    pub fn step(&self) -> u64 {
        self.step
    }
    /// Ticks the factories have computed.
    pub fn tick(&self) -> u64 {
        self.step / STEPS_PER_TICK
    }
    pub fn epoch(&self) -> u32 {
        self.epoch
    }

    /// Events since the last call, in order.
    pub fn take_events(&mut self) -> Vec<Event> {
        self.take_events_with_audience().into_iter().map(|(_, event)| event).collect()
    }
    /// The same events, each with those who may learn about it.
    pub fn take_events_with_audience(&mut self) -> Vec<(Audience, Event)> {
        std::mem::take(&mut self.events)
    }
    /// Factory changes since the last call, each with the last tick that ran before it.
    /// A copy of a site that applies them at the same ticks stays equal to the site.
    pub fn take_changes(&mut self) -> Vec<(SiteId, u64, SiteChange)> {
        std::mem::take(&mut self.changes)
    }

    /// The parts, to look at only.
    pub fn factory(&self) -> &Factory {
        &self.factory
    }
    pub fn building(&self) -> &Building {
        &self.building
    }
    pub fn players(&self) -> &Players {
        &self.players
    }
    pub fn animals(&self) -> &Animals {
        &self.animals
    }
    pub fn carts(&self) -> &Carts {
        &self.carts
    }
    /// What waits on the ground because it didn't fit into a bag.
    pub fn parcels(&self) -> &BTreeMap<EntityId, Parcel> {
        &self.parcels
    }

    pub fn fights(&self) -> &Fights {
        &self.fights
    }
    /// The players whose bodies stand in the world: those who are here, and for a while
    /// those who have left. After that a body is put away. Nobody sees it or bumps into
    /// it, until its player comes back to the same place.
    pub fn bodies(&self) -> impl Iterator<Item = (PlayerId, &Player)> {
        self.players.all().filter(|(id, p)| !p.put_away && self.round().is_none_or(|r| r.pocket(*id).is_some()))
    }
    /// How many players a team can have.
    pub fn most_players(&self) -> usize {
        self.number("team_most_players", 4) as usize
    }
    /// Steps of a place in one millimetre of the landscape and of everybody tall.
    pub(crate) fn scale(&self) -> i32 {
        self.map.scale()
    }
    /// Steps of a place in one millimetre of this player. Everybody else who walks the world is tall.
    pub(crate) fn factor(&self, player: PlayerId) -> i32 {
        // The clockwork apprentice, which acts as nobody, is a thing of the small ones.
        if player == PlayerId(0) {
            return 1;
        }
        self.players.get(player).map_or(self.scale(), |p| p.size.factor(self.scale()))
    }
    /// A length as the player's own body measures it, in steps of a place.
    pub(crate) fn arm<T: std::ops::Mul<Output = T> + From<u8>>(&self, player: PlayerId, mm: T) -> T {
        mm * T::from(self.factor(player) as u8)
    }
    /// The same for a number of the content, with what the skills of the player add.
    pub(crate) fn own_length(&self, player: PlayerId, name: &str, else_: u64) -> u64 {
        self.arm(player, self.number_of(player, name, else_))
    }
    /// A length of the landscape, and of everybody tall, in steps of a place.
    pub(crate) fn far<T: std::ops::Mul<Output = T> + From<u8>>(&self, mm: T) -> T {
        mm * T::from(self.scale() as u8)
    }
    /// The same for a number of the content.
    pub(crate) fn length(&self, id: &str, else_: u64) -> u64 {
        self.far(self.number(id, else_))
    }
    /// From the balance files. The other number is for a content that lacks it.
    pub(crate) fn number(&self, id: &str, else_: u64) -> u64 {
        self.content.balance.get(id).map_or(else_, |v| (*v).clamp(0, 1 << 32) as u64)
    }
    pub fn progress(&self) -> &Progress {
        &self.progress
    }
    pub fn content(&self) -> &Arc<Content> {
        &self.content
    }
    pub fn map(&self) -> &Arc<Map> {
        &self.map
    }

    fn tell(&mut self, player: PlayerId, event: Event) {
        self.events.push((Audience::Player { player }, event));
    }

    fn count(&mut self, which: fn(&mut Balance) -> &mut u64, items: &[(ItemId, u32)]) {
        for (item, amount) in items {
            let sum = which(self.balance.entry(*item).or_default());
            *sum = sum.saturating_add(u64::from(*amount));
        }
    }
}

fn stacks(amounts: &[(ItemId, u32)]) -> impl Iterator<Item = Stack> + '_ {
    amounts.iter().map(|&(item, amount)| Stack { item, amount })
}
