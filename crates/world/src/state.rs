//! How a world is written and read, and where every item went.

use crate::fires::Fires;
use crate::tracks::Tracks;
use crate::woods::Woods;
use crate::{Fights, LoadError, World};
use ff_animals::{Animals, Carts, Rules};
use ff_api::{BodySize, Box3, BuildKind, Look, PlayerId, Refusal, SiteChange, SiteId, Solids};
use ff_base::{wire_struct, Bad, Reader, Renumber, Section, Wire};
use ff_building::{Building, Shape};
use ff_content::{Content, ItemId};
use ff_players::Players;
use ff_progress::Progress;
use ff_terrain::Map;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub(crate) struct Foundations<'a>(pub(crate) &'a Map);

impl Solids for Foundations<'_> {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        if let Some(house) = self.0.great_clock_foundations().filter(|h| h.overlaps(area)) {
            each(&house);
        }
    }
}

// Section numbers are in every save. One is never used again for something else.
/// Seed, epoch, step, next id, balance, when machines last worked on start sites, who left when.
const CORE: u32 = 1;
/// The text ids behind all numbers of the content.
const NAMES: u32 = 2;
const PLAYERS: u32 = 3;
const PROGRESS: u32 = 4;
const BUILDING: u32 = 5;
/// One for each site, told apart by `instance`.
pub const SITE: u32 = 6;
const ANIMALS: u32 = 7;
/// Horse carts and their routes.
const CARTS: u32 = 8;
/// Raid hours, who was seen when, how long teams have played.
const RAIDS: u32 = 9;
/// Who fights whom, and who is hurt. Worlds from before that have none.
const FIGHTS: u32 = 10;
/// What waits in parcels. Only there when there are some, as in saves from before.
const PARCELS: u32 = 11;
/// The very rare finds and the clock of play they go by. Worlds from before have none.
const FINDS: u32 = 17;
/// Who of the game is gone, hit or on the run. Only there when there is something to say.
const WILD: u32 = 29;
/// The great fair, plague and siege. Worlds from before have none.
const CALLS: u32 = 32;
/// How the last raid hour went for each team. Only there once there has been one.
const REPORTS: u32 = 42;
/// Fires and stakes at veins. Only there when there are some, or a heart was found.
const VEINS: u32 = 49;
/// What is being raised by hand. Only there when there is something.
const OUTLINES: u32 = 51;
/// Logs on their way down a river. Only there when there are some.
const DRIFTS: u32 = 53;
/// The sluices of the Mill Dams. Only there when one holds water back, or a team was told of one.
const DAMS: u32 = 61;
const TRIPS: u32 = 12;
const ROUND: u32 = 14;
const GUESTS: u32 = 30;
/// The marks on the teams' maps and the places they have found. Only there when there are some.
const MARKS: u32 = 18;
/// The market's prices and what was made and sold since its last bell. Only there once
/// somebody has.
const MARKET: u32 = 20;
/// What teams have seen with their own eyes. Only there when somebody has.
const TRACES: u32 = 86;
/// Chosen maker's marks. Only there when a team has chosen one.
const CRESTS: u32 = 22;
/// Chests at places that were taken from. Only there when there are some.
const CACHES: u32 = 27;
/// How players have chosen to look. Only there when somebody has chosen.
const LOOKS: u32 = 26;
/// What teams have learned from old machines. Worlds from before have none.
const BLUEPRINTS: u32 = 24;
/// Trade contracts. Only there once an order was posted.
const ORDERS: u32 = 21;
/// Which bedroll each player wakes beside. Only there when somebody has chosen one.
const WAKING: u32 = 47;
/// Import lots, settled receipts and honours. Absent in older worlds.
const WHARF: u32 = 40;
/// Trades, meals and drinks. Only there when somebody has some.
const FOLK: u32 = 25;
/// Treatments under way. Only there when there are some.
const TENDING: u32 = 33;
/// Players who treat another one. Only there when there are some.
const NURSING: u32 = 58;
/// The guild of each player and the carts of carters. Only there when there are some.
const GUILDS: u32 = 16;
/// The second guild and the master works of each player, and whose hands help which machine. Only there when there is
/// more to say than the section before.
const CALLINGS: u32 = 77;
/// The lodes of the world, and what each team knows of the ground. Only there once somebody has played.
const GROUND: u32 = 78;
/// How far the skills of players have grown. Only there once somebody has worn one.
const GROWN: u32 = 79;
/// What teams work towards. Only there while one has a goal.
const AIMS: u32 = 80;
/// Patches that carts have worn. Only there when there are some.
const TRACKS: u32 = 87;
/// What players have marked in their bags. Only there when somebody has.
const KEEPS: u32 = 92;
/// Who makes by the piece, and the pieces they are owed. Only there when somebody does or is.
const PORTIONS: u32 = 94;
/// Who holds which hand crank. Only there when somebody does.
const CRANKS: u32 = 95;
/// What players have chosen to fight with and wear. Only there when somebody has chosen.
const GEAR: u32 = 15;
/// Arrows in the air. Only there when there are some.
const ARROWS: u32 = 19;
/// Spells on their way. Only there when there are some.
const SPELLS: u32 = 23;
/// The pieces of gear that players own. Only there when somebody owns one.
const PIECES: u32 = 28;
/// The pieces of gear that are between worlds. Only there while some are.
const CARRIED: u32 = 36;
/// What players practised and learned. Only there once somebody has.
const SKILLS: u32 = 44;
/// What the guards of a round have in mind, and the danger of its groups. Rounds from before that have none.
const ALARM: u32 = 35;
/// What the villages make for small teams. Only there once a team has asked for something.
const VILLAGES: u32 = 41;
/// Felled trees and broken rocks. Only there when there are some.
const WOODS: u32 = 48;
/// What is left in the trunks that lie there. Only there while one does.
const TRUNKS: u32 = 85;
/// The chests of a round and how far its teams are. Rounds from before that have goods in the round itself.
const SPOILS: u32 = 43;
/// Wolves and angry boar. Only there while some are.
const BEASTS: u32 = 52;
/// What players came home with from an expedition and have not heard yet. Only there while there is some.
const HOMECOMINGS: u32 = 45;
/// What the teams of a round hope to find there. Only there while one has asked for something.
const WANTS: u32 = 46;
/// The wagons on the road of a round. Only there while there are some.
const WAGONS: u32 = 50;
const HOUNDS: u32 = 54;
/// What clockwork hounds have in mind. Only there while one stands somewhere.
const CLOCK_HOUNDS: u32 = 68;
/// Lots laid out face to face, and the number of the latest. Only there once somebody has.
const DEALS: u32 = 72;
/// What raiders did in other worlds. Only there when there is something to say.
const DEEDS: u32 = 55;
/// What players have on beyond their code of gear, and the reactions of gear that teams have had. Only there when there
/// is something, as the next one.
const KITS: u32 = 64;
/// Recipes for flasks, vats and clouds.
const BREWS: u32 = 66;
/// What teams made and lost, and the contests. Only there once there is something.
const SEASONS: u32 = 71;
/// Who bleeds, what is broken, who is dizzy or numb. Only there while somebody is.
const WOUNDS: u32 = 59;
/// How loud the sites are. Only there while one is heard or its team has been told.
const NOISES: u32 = 62;
/// Guard posts that were wound up, cellars, and what each raider took home. Only there when there is some of it.
const HIDDEN: u32 = 60;
/// Whose sign is on what was stolen. Only there while something bears one.
const SIGNS: u32 = 69;
/// Clockwork spiders that are out. Only there once somebody has set one down.
const SPIDERS: u32 = 70;
/// Clockwork apprentices that were shown something or wound up. Only there when there are some.
const APPRENTICES: u32 = 63;
/// Grass that burns or is burnt. Only there when there is some.
const FIRES: u32 = 73;
/// Sheep that follow somebody. Only there when some do.
const FLOCKS: u32 = 74;
/// How the great clock was turned. Only there once it was.
const HOUR: u32 = 75;
const NEEDS: u32 = 76;
/// The steps of a place in a millimetre of the land, and who is small. Only where one of the two is not as usual.
const SCALE: u32 = 83;
/// Public works that somebody brought goods for. Only there once somebody has.
const WORKS: u32 = 88;
/// Coins the shop has taken. Only there once somebody has bought.
const RETIRED: u32 = 93;
/// Each section with the version of its layout, in the order in which they are written; one
/// for each site where `SITE` stands, then optional sections. To change a layout raise only
/// its own version here, and tell `ff-save` how the old bytes become the new ones: see
/// `tests/saves/README.md`.
const LAYOUTS: [(u32, u16); 79] = [
    (CORE, 1),
    (NAMES, 1),
    (PLAYERS, 1),
    (PROGRESS, 1),
    (BUILDING, 1),
    (ANIMALS, 3),
    (CARTS, 3),
    (RAIDS, 3),
    (FIGHTS, 1),
    (SITE, 1),
    (PARCELS, 1),
    (TRIPS, 1),
    (ROUND, 2),
    (MARKET, 1),
    (CRESTS, 1),
    (CACHES, 1),
    (LOOKS, 1),
    (FINDS, 1),
    (BLUEPRINTS, 1),
    (GUESTS, 1),
    (ORDERS, 1),
    (FOLK, 1),
    (GUILDS, 1),
    (GEAR, 1),
    (ARROWS, 1),
    (SPELLS, 1),
    (PIECES, 1),
    (MARKS, 1),
    (TRACES, 1),
    (CARRIED, 1),
    (WILD, 2),
    (ALARM, 1),
    (TENDING, 1),
    (CALLS, 1),
    (VILLAGES, 1),
    (REPORTS, 1),
    (WHARF, 1),
    (SPOILS, 1),
    (HOMECOMINGS, 1),
    (WANTS, 1),
    (WAGONS, 1),
    (SKILLS, 1),
    (WOODS, 1),
    (VEINS, 1),
    (OUTLINES, 1),
    (DRIFTS, 1),
    (WAKING, 1),
    (BEASTS, 1),
    (HOUNDS, 1),
    (DEEDS, 1),
    (KITS, 1),
    (BREWS, 1),
    (CLOCK_HOUNDS, 1),
    (SEASONS, 1),
    (DAMS, 1),
    (NOISES, 1),
    (HIDDEN, 1),
    (SIGNS, 1),
    (SPIDERS, 1),
    (APPRENTICES, 1),
    (NURSING, 1),
    (DEALS, 1),
    (WOUNDS, 1),
    (FIRES, 1),
    (FLOCKS, 1),
    (HOUR, 1),
    (NEEDS, 1),
    (CALLINGS, 1),
    (GROUND, 1),
    (GROWN, 1),
    (AIMS, 1),
    (TRACKS, 1),
    (WORKS, 1),
    (TRUNKS, 1),
    (KEEPS, 1),
    (PORTIONS, 1),
    (CRANKS, 1),
    (SCALE, 1),
    (RETIRED, 1),
];
/// The place of `SITE` in `LAYOUTS`.
const SITES_FROM: usize = 9;

/// Longer than any world lives (74,000 years), and small enough to count on from it.
pub(crate) const LAST_STEP: u64 = 1 << 47;

wire_struct! {
    /// What became of one item outside the factories, since the world began.
    #[derive(Copy, Default)]
    pub struct Balance {
        /// From the ground, by hand.
        pub gathered: u64,
        pub crafted: u64,
        /// By crafting by hand.
        pub used: u64,
        /// On buildings.
        pub spent: u64,
        pub refunded: u64,
        /// For unlocks and stages.
        pub delivered: u64,
        pub sold: u64,
        pub bought: u64,
    }
}

/// Reads one section completely and checks that nothing follows.
fn read<T>(
    what: &str,
    bytes: &[u8],
    names: Option<&Renumber>,
    get: impl FnOnce(&mut Reader) -> Result<T, Bad>,
) -> Result<T, LoadError> {
    let mut r = names.map_or(Reader::new(bytes), |n| Reader::renumbered(bytes, n));
    let value = get(&mut r).and_then(|v| r.end().map(|()| v));
    value.map_err(|e| format!("{what}: {e}"))
}

impl World {
    fn small(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.players.all().filter(|(_, p)| p.size == BodySize::Small).map(|(id, _)| id)
    }

    /// The whole state. Events and changes that nobody has taken yet are not in it.
    pub fn sections(&self) -> Vec<Section> {
        (0..self.section_count()).map(|n| self.section(n)).collect()
    }

    pub fn section_count(&self) -> usize {
        self.parcels_at() + self.extras().len()
    }

    /// The place behind the sites.
    fn parcels_at(&self) -> usize {
        SITES_FROM + usize::from(self.map.sites())
    }

    /// The entries of `LAYOUTS` behind the sites that this world has something for.
    fn extras(&self) -> Vec<usize> {
        let there = [
            !self.parcels.is_empty(),
            self.travel.is_some(),
            self.expedition.is_some(),
            self.market_state().is_some(),
            !self.crests.is_empty(),
            !self.emptied.is_empty(),
            !self.looks.is_empty(),
            self.finds != Default::default(),
            !self.hunts.is_empty(),
            !self.guests.is_empty(),
            !self.contracts.seats.is_empty(),
            !self.folk.is_empty(),
            !self.guilds.is_empty(),
            self.fights.has_gear(),
            !self.fights.arrows().is_empty(),
            !self.fights.spells().is_empty(),
            self.fights.has_pieces(),
            !self.marks.is_empty(),
            !self.traces.is_empty(),
            !self.carried.is_empty(),
            !self.wild.is_quiet(),
            self.expedition.is_some(),
            !self.tending.is_empty(),
            self.calls != Default::default(),
            !self.villages.is_empty(),
            !self.reports.is_empty(),
            !self.contracts.books.is_empty() || self.market.as_ref().is_some_and(|m| !m.spot_rows().is_empty()),
            self.expedition.is_some(),
            !self.homecomings.is_empty(),
            self.expedition.as_ref().is_some_and(|e| !e.wants.is_empty()),
            self.expedition.as_ref().is_some_and(|e| !e.wagons.is_empty()),
            !self.learners.is_empty(),
            !self.woods.is_empty(),
            !self.veins.is_quiet(),
            !self.outlines.is_empty(),
            !self.drifts.is_empty(),
            !self.waking.is_empty(),
            !self.beasts.is_empty(),
            !self.hounds.is_empty(),
            self.has_deeds(),
            !self.fights.kits.is_empty(),
            self.brews != Default::default(),
            !self.clock_hounds.is_empty(),
            !self.seasons.is_empty(),
            !self.dams.is_empty(),
            !self.noises.is_empty(),
            !self.wound.is_empty() || !self.cellars.is_empty() || !self.takers.is_empty(),
            !self.signs.is_empty(),
            !self.spiders.is_empty(),
            !self.apprentices.is_empty(),
            !self.nursing.is_empty(),
            !self.deals.untouched(),
            !self.fights.wounds.is_empty(),
            !self.fires.is_empty(),
            !self.flocks.is_empty(),
            self.hour != Default::default(),
            !self.needs.is_empty(),
            self.guilds.has_more(),
            self.grounds != Default::default(),
            !self.grown.is_empty(),
            !self.aims.is_empty(),
            !self.tracks.is_empty(),
            !self.built.is_empty(),
            !self.woods.trunks().is_empty(),
            !self.keeps.is_empty(),
            !self.players.portions().is_empty(),
            !self.cranks.is_empty(),
            self.scale() != 1 || self.small().next().is_some(),
            self.retired > 0,
        ];
        (SITES_FROM + 1..).zip(there).filter_map(|(entry, there)| there.then_some(entry)).collect()
    }

    /// One of `sections`, by its place. So several threads can share the writing.
    pub fn section(&self, place: usize) -> Section {
        let mut bytes = Vec::new();
        let out = &mut bytes;
        let (entry, site) = if place < self.parcels_at() {
            (place.min(SITES_FROM), place.saturating_sub(SITES_FROM) as u16)
        } else {
            (self.extras()[place - self.parcels_at()], 0)
        };
        let (id, version) = LAYOUTS[entry];
        match id {
            CORE => {
                (self.seed, self.epoch, self.step, self.next_entity).put(out);
                self.balance.put(out);
                self.sites.worked.put(out);
                self.left.put(out);
            }
            NAMES => self.content.names().put(out),
            PLAYERS => self.players.write(out),
            PROGRESS => self.progress.write(out),
            BUILDING => self.building.write(out),
            ANIMALS => self.animals.write(out),
            CARTS => self.carts.write(out),
            RAIDS => self.hours.write(out),
            FIGHTS => self.fights.write(out),
            ORDERS => self.contracts.write(out),
            GEAR => self.fights.write_gear(out),
            PIECES => self.fights.write_pieces(out),
            ARROWS => self.fights.write_arrows(out),
            SPELLS => self.fights.write_spells(out),
            WILD => self.wild.write(out),
            BEASTS => self.beasts.write(out),
            HOUNDS => self.hounds.write(out),
            CLOCK_HOUNDS => self.clock_hounds.put(out),
            DEEDS => self.write_deeds(out),
            KITS => self.fights.kits.put(out),
            BREWS => self.brews.put(out),
            WOUNDS => self.fights.write_wounds(out),
            HIDDEN => {
                self.wound.put(out);
                self.cellars.put(out);
                self.takers.put(out);
            }
            SIGNS => self.signs.put(out),
            SPIDERS => self.spiders.put(out),
            ROUND => self.expedition.as_ref().expect("round section").write(out),
            GUESTS => self.guests.put(out),
            ALARM => self.expedition.as_ref().expect("round section").alarm.put(out),
            SPOILS => self.expedition.as_ref().expect("round section").spoils.put(out),
            TRIPS => self.travel.as_ref().expect("trips section").write(out),
            PARCELS => self.parcels.put(out),
            MARKET => out.extend(self.market_state().expect("market section")),
            CRESTS => self.crests.put(out),
            CACHES => self.emptied.put(out),
            WOODS => self.woods.write(out),
            TRUNKS => self.woods.trunks().put(out),
            LOOKS => self.looks.iter().map(|(p, look)| (*p, look.bytes())).collect::<BTreeMap<_, _>>().put(out),
            FINDS => self.finds.put(out),
            BLUEPRINTS => self.hunts.put(out),
            FOLK => self.folk.put(out),
            SKILLS => self.learners.put(out),
            TENDING => self.tending.put(out),
            NURSING => self.nursing.put(out),
            GUILDS => self.guilds.write(out),
            CALLINGS => self.guilds.write_more(out),
            GROUND => self.grounds.put(out),
            GROWN => self.grown.put(out),
            AIMS => self.aims.put(out),
            TRACKS => self.tracks.squares().put(out),
            KEEPS => self.keeps.put(out),
            PORTIONS => self.players.portions().put(out),
            CRANKS => self.cranks.put(out),
            SCALE => (self.scale(), self.small().collect::<BTreeSet<_>>()).put(out),
            MARKS => self.marks.put(out),
            TRACES => self.traces.put(out),
            CARRIED => self.carried.put(out),
            WANTS => self.expedition.as_ref().expect("round section").wants.put(out),
            WAGONS => self.expedition.as_ref().expect("round section").wagons.put(out),
            HOMECOMINGS => self.homecomings.put(out),
            SEASONS => self.seasons.put(out),
            CALLS => self.calls.put(out),
            WHARF => {
                self.contracts.books.put(out);
                self.market.as_ref().map(|m| m.spot_rows()).unwrap_or_default().put(out);
            }
            VILLAGES => self.villages.put(out),
            REPORTS => self.reports.put(out),
            VEINS => self.veins.put(out),
            OUTLINES => self.outlines.put(out),
            DRIFTS => self.drifts.put(out),
            DAMS => self.dams.put(out),
            NOISES => self.noises.put(out),
            APPRENTICES => self.apprentices.put(out),
            FIRES => self.fires.squares().put(out),
            FLOCKS => self.flocks.write(out),
            HOUR => self.hour.put(out),
            WORKS => self.built.put(out),
            RETIRED => self.retired.put(out),
            NEEDS => self.needs.put(out),
            WAKING => self.waking.put(out),
            DEALS => self.deals.put(out),
            _ => self.factory.write_site(SiteId(site), out),
        }
        Section { id, instance: site.into(), version, bytes }
    }

    /// Reads what `sections` gave, also when the content has changed in between. Bytes may
    /// come from a damaged file: they are checked and never cause a panic.
    pub fn from_sections(content: Arc<Content>, map: Arc<Map>, sections: &[Section]) -> Result<Self, LoadError> {
        let mut parts = BTreeMap::new();
        for s in sections {
            // An id that nobody knows is told below. Old versions never come here: `ff-save`
            // has brought them to today's.
            if LAYOUTS.iter().any(|(id, version)| *id == s.id && *version != s.version) {
                return Err(format!("section {}/{} has the unknown version {}", s.id, s.instance, s.version));
            }
            if parts.insert((s.id, s.instance), s.bytes.as_slice()).is_some() {
                return Err(format!("section {}/{} is there twice", s.id, s.instance));
            }
        }
        // The land comes at the scale of its pack; the world says how much finer it is built on.
        let (scale, small) = match parts.remove(&(SCALE, 0)) {
            Some(bytes) => read::<(i32, BTreeSet<PlayerId>)>("scale", bytes, None, Wire::get)?,
            None => (1, BTreeSet::new()),
        };
        let map = match map.scale() == scale {
            true => map,
            false => Arc::new(map.at_scale(&content, scale).map_err(|e| format!("scale: {e}"))?),
        };
        let round = parts.remove(&(ROUND, 0));
        let trips = parts.remove(&(TRIPS, 0));
        let alarm = parts.remove(&(ALARM, 0));
        let spoils = parts.remove(&(SPOILS, 0));
        let parcels = parts.remove(&(PARCELS, 0));
        let guests = parts.remove(&(GUESTS, 0));
        let market = parts.remove(&(MARKET, 0));
        let crests = parts.remove(&(CRESTS, 0));
        let emptied = parts.remove(&(CACHES, 0));
        let woods = parts.remove(&(WOODS, 0));
        let trunks = parts.remove(&(TRUNKS, 0));
        let looks = parts.remove(&(LOOKS, 0));
        let finds = parts.remove(&(FINDS, 0));
        let hunts = parts.remove(&(BLUEPRINTS, 0));
        let orders = parts.remove(&(ORDERS, 0));
        let folk = parts.remove(&(FOLK, 0));
        let learners = parts.remove(&(SKILLS, 0));
        let guilds = parts.remove(&(GUILDS, 0));
        let callings = parts.remove(&(CALLINGS, 0));
        let ground = parts.remove(&(GROUND, 0));
        let grown = parts.remove(&(GROWN, 0));
        let aims = parts.remove(&(AIMS, 0));
        let tracks = parts.remove(&(TRACKS, 0));
        let keeps = parts.remove(&(KEEPS, 0));
        let portions = parts.remove(&(PORTIONS, 0));
        let cranks = parts.remove(&(CRANKS, 0));
        let gear = parts.remove(&(GEAR, 0));
        let pieces = parts.remove(&(PIECES, 0));
        let arrows = parts.remove(&(ARROWS, 0));
        let spells = parts.remove(&(SPELLS, 0));
        let marks = parts.remove(&(MARKS, 0));
        let traces = parts.remove(&(TRACES, 0));
        let carried = parts.remove(&(CARRIED, 0));
        let homecomings = parts.remove(&(HOMECOMINGS, 0));
        let wants = parts.remove(&(WANTS, 0));
        let wagons = parts.remove(&(WAGONS, 0));
        let wild = parts.remove(&(WILD, 0));
        let beasts = parts.remove(&(BEASTS, 0));
        let hounds = parts.remove(&(HOUNDS, 0));
        let clock_hounds = parts.remove(&(CLOCK_HOUNDS, 0));
        let deeds = parts.remove(&(DEEDS, 0));
        let kits = parts.remove(&(KITS, 0));
        let brews = parts.remove(&(BREWS, 0));
        let seasons = parts.remove(&(SEASONS, 0));
        let wounds = parts.remove(&(WOUNDS, 0));
        let hidden = parts.remove(&(HIDDEN, 0));
        let spiders = parts.remove(&(SPIDERS, 0));
        let signs = parts.remove(&(SIGNS, 0));
        let tending = parts.remove(&(TENDING, 0));
        let nursing = parts.remove(&(NURSING, 0));
        let calls = parts.remove(&(CALLS, 0));
        let wharf = parts.remove(&(WHARF, 0));
        let villages = parts.remove(&(VILLAGES, 0));
        let reports = parts.remove(&(REPORTS, 0));
        let veins = parts.remove(&(VEINS, 0));
        let outlines = parts.remove(&(OUTLINES, 0));
        let drifts = parts.remove(&(DRIFTS, 0));
        let dams = parts.remove(&(DAMS, 0));
        let noises = parts.remove(&(NOISES, 0));
        let apprentices = parts.remove(&(APPRENTICES, 0));
        let fires = parts.remove(&(FIRES, 0));
        let flocks = parts.remove(&(FLOCKS, 0));
        let hour = parts.remove(&(HOUR, 0));
        let needs = parts.remove(&(NEEDS, 0));
        let built = parts.remove(&(WORKS, 0));
        let retired = parts.remove(&(RETIRED, 0));
        let waking = parts.remove(&(WAKING, 0));
        let deals = parts.remove(&(DEALS, 0));
        let mut part =
            |id: u32, instance: u32| parts.remove(&(id, instance)).ok_or(format!("section {id}/{instance} is missing"));

        let old: BTreeMap<u8, Vec<String>> = read("names", part(NAMES, 0)?, None, Wire::get)?;
        let table = (old != content.names()).then(|| content.renumber(&old));
        let names = table.as_ref();
        type Core = ((u64, u32, u64, u32), BTreeMap<ItemId, Balance>, BTreeMap<SiteId, u64>, BTreeMap<PlayerId, u64>);
        let ((seed, epoch, step, next_entity), balance, worked, left) =
            read::<Core>("core", part(CORE, 0)?, names, Wire::get)?;
        let mut world = Self { epoch, step, next_entity, balance, left, ..Self::new(content, map, seed)? };
        world.sites.worked = worked;
        let later = |(site, tick): (&SiteId, &u64)| site.0 >= world.map.sites() || *tick > world.tick();
        if step > LAST_STEP
            || world.sites.worked.iter().any(later)
            || world.balance.keys().any(|i| world.content.item(*i).is_none())
        {
            return Err("core: a number is out of range".into());
        }
        let c = Arc::clone(&world.content);
        let scale = world.scale();
        world.players = read("players", part(PLAYERS, 0)?, names, |r| Players::read(&c, scale, r))?;
        for player in small {
            if world.players.get(player).is_none() {
                return Err("scale: a player that there is not".into());
            }
            world.players.set_size(player, BodySize::Small);
        }
        // The reader already gives today's numbers, so progress needs no table of its own.
        let now = world.tick();
        world.progress = read("progress", part(PROGRESS, 0)?, names, |r| Progress::read(&c, now, r))?;
        world.building = read("building", part(BUILDING, 0)?, names, |r| Building::read(&c, r))?;
        let rules = Rules::new(&c, world.scale())?;
        world.animals = read("animals", part(ANIMALS, 0)?, names, |r| Animals::read(rules, &c, next_entity, r))?;
        world.carts = read("carts", part(CARTS, 0)?, names, |r| Carts::read(&c, next_entity, now, r))?;
        let new = world.hours.clone();
        world.hours = read("raids", part(RAIDS, 0)?, names, |r| new.read(now, r))?;
        if let Ok(bytes) = part(FIGHTS, 0) {
            world.fights = read("fights", bytes, None, |r| Fights::read(&c, scale, step, r))?;
        }
        if let Some(bytes) = gear {
            read("gear", bytes, None, |r| world.fights.read_gear(r))?;
        }
        if let Some(bytes) = pieces {
            read("pieces", bytes, names, |r| world.fights.read_pieces(&c, r))?;
        }
        if let Some(bytes) = kits {
            world.fights.kits = read("kits", bytes, names, Wire::get)?;
            if !world.fights.kits_fit(&c, step) {
                return Err("kits: not possible".into());
            }
        }
        if let Some(bytes) = brews {
            world.brews = read("brews", bytes, names, Wire::get)?;
            if !world.brews_fit() {
                return Err("brews: not possible".into());
            }
        }
        if let Some(bytes) = wild {
            let fresh = world.wild.clone();
            world.wild = read("wild", bytes, None, |r| fresh.read(step, r))?;
        }
        if let Some(bytes) = hounds {
            world.hounds = read("hounds", bytes, None, |r| crate::hounds::Hounds::read(step, r))?;
        }
        if let Some(bytes) = beasts {
            world.beasts = read("beasts", bytes, None, |r| crate::beasts::Beasts::read(step, r))?;
        }
        if let Some(bytes) = arrows {
            read("arrows", bytes, None, |r| world.fights.read_arrows(step, r))?;
        }
        if let Some(bytes) = spells {
            read("spells", bytes, None, |r| world.fights.read_spells(step, r))?;
        }
        if let Some(bytes) = looks {
            for (player, look) in read::<BTreeMap<PlayerId, [u8; 3]>>("looks", bytes, None, Wire::get)? {
                let look = Look::from_bytes(look).filter(|_| world.players.get(player).is_some());
                world.looks.insert(player, look.ok_or("looks: a choice or a player that there is not")?);
            }
        }
        world.break_again();
        // A save from before the foundations of the great clock may have a horse inside them.
        world.animals.make_way(&Foundations(&world.map));
        if let Some(bytes) = trips {
            world.travel = Some(read("trips", bytes, names, |r| crate::travel::Travel::read(&world, r))?);
        }
        if let Some(bytes) = round {
            world.expedition = Some(read("round", bytes, names, |r| crate::round::Expedition::read(&world, r))?);
        }
        if let Some(bytes) = alarm {
            let alarm = read::<crate::danger::Alarm>("alarm", bytes, None, Wire::get)?;
            if !world.alarm_fits(&alarm) {
                return Err("alarm: it doesn't fit to the round".into());
            }
            world.expedition.as_mut().expect("checked").alarm = alarm;
        }
        if let Some(bytes) = spoils {
            let spoils = read("chests", bytes, names, Wire::get)?;
            if world.expedition.is_none() || !world.spoils_fit(&spoils) {
                return Err("chests: they don't fit to the round".into());
            }
            world.expedition.as_mut().expect("checked").spoils = spoils;
        }
        if let Some(bytes) = guests {
            world.guests = read("guests", bytes, names, |r| crate::guests::Guests::read(&world, r))?;
        }
        if let Some(bytes) = deeds {
            read("deeds", bytes, None, |r| world.read_deeds(r))?;
        }
        if let Some(bytes) = carried {
            world.carried = read("carried", bytes, names, Wire::get)?;
        }
        if let Some(bytes) = wagons {
            let wagons = read("wagons", bytes, None, Wire::get)?;
            if !world.wagons_fit(&wagons) {
                return Err("wagons: they don't fit to the round".into());
            }
            world.expedition.as_mut().expect("checked").wagons = wagons;
        }
        if let Some(bytes) = wants {
            let wants = read("commissions", bytes, names, Wire::get)?;
            world.expedition.as_mut().ok_or("commissions without a round")?.wants = wants;
        }
        if let Some(bytes) = seasons {
            world.seasons = read("seasons", bytes, names, Wire::get)?;
        }
        if let Some(bytes) = homecomings {
            world.homecomings = read("homecomings", bytes, names, Wire::get)?;
        }
        if let Some(bytes) = parcels {
            world.parcels = read("parcels", bytes, names, Wire::get)?;
        }
        let same_market = world.read_market(market).map_err(|e| format!("market: {e}"))?;
        if let Some(bytes) = crests {
            world.crests = read("crests", bytes, None, Wire::get)?;
            if world.crests.values().any(|c| !(1..=ff_api::CRESTS).contains(c)) {
                return Err("crests: a number is out of range".into());
            }
        }
        if let Some(bytes) = emptied {
            world.emptied = read("caches", bytes, None, Wire::get)?;
        }
        if let Some(bytes) = woods {
            world.woods = Woods::new(read("woods", bytes, None, Wire::get)?);
            if let Some(bytes) = trunks {
                world.woods.lay(read("trunks", bytes, None, Wire::get)?);
            }
            if !world.woods_fit() {
                return Err("woods: not possible".into());
            }
        }
        if let Some(bytes) = finds {
            world.finds = read("finds", bytes, names, Wire::get)?;
            world.forget_unknown_finds();
        }
        if let Some(bytes) = hunts {
            world.hunts = read("blueprints", bytes, names, Wire::get)?;
        }
        if let Some(bytes) = orders {
            read("orders", bytes, names, |r| world.contracts.read(r))?;
        }
        if let Some(bytes) = built {
            world.built = read("works", bytes, names, Wire::get)?;
            world.settle_works();
        }
        if let Some(bytes) = retired {
            world.retired = read("money", bytes, None, Wire::get)?;
        }
        if let Some(bytes) = folk {
            world.folk = read("folk", bytes, names, Wire::get)?;
            world.forget_old_fare();
            if !world.folk_fits() {
                return Err("folk: not possible".into());
            }
        }
        if let Some(bytes) = needs {
            world.needs = read("needs", bytes, None, Wire::get)?;
            world.forget_stray_needs();
        }
        if let Some(bytes) = aims {
            world.aims = read("aims", bytes, names, Wire::get)?;
            // Content may have changed since then.
            world.settle_aims();
        }
        if let Some(bytes) = keeps {
            world.keeps = read("keeps", bytes, names, Wire::get)?;
            let odd = |marks: &crate::keeps::Marks| {
                marks.is_empty()
                    || marks.values().any(|m| !(crate::keeps::FAVOURITE..=crate::keeps::LOCKED).contains(m))
            };
            if world.keeps.values().any(odd) {
                return Err("keeps: not a mark".into());
            }
        }
        if let Some(bytes) = portions {
            let portions = read("portions", bytes, names, Wire::get)?;
            if !world.players.set_portions(&world.content, portions) {
                return Err("portions: they don't fit the players".into());
            }
        }
        if let Some(bytes) = cranks {
            world.cranks = read("cranks", bytes, None, Wire::get)?;
        }
        if let Some(bytes) = grown {
            world.grown = read("grown", bytes, None, Wire::get)?;
            if !world.grown_fits() {
                return Err("grown: not possible".into());
            }
        }
        if let Some(bytes) = learners {
            world.learners = read("skills", bytes, None, Wire::get)?;
            if !world.learners_fit() {
                return Err("skills: not possible".into());
            }
            world.forget_old_skills();
        }
        if let Some(bytes) = marks {
            world.marks = read("marks", bytes, None, Wire::get)?;
        }
        if let Some(bytes) = traces {
            world.traces = read("traces", bytes, names, Wire::get)?;
        }
        if let Some(bytes) = wounds {
            read("wounds", bytes, None, |r| world.fights.read_wounds(step, r))?;
        }
        if let Some(bytes) = tending {
            world.tending = read("treatments", bytes, names, Wire::get)?;
            world.forget_old_treatments();
            if !world.tending_fits() {
                return Err("treatments: not possible".into());
            }
        }
        if let Some(bytes) = nursing {
            world.nursing = read("nursing", bytes, names, Wire::get)?;
            world.forget_old_nursing();
            if !world.nursing_fits() {
                return Err("nursing: not possible".into());
            }
        }
        if let Some(bytes) = calls {
            world.calls = read("calls", bytes, names, Wire::get)?;
            world.forget_unknown_calls();
        }
        if let Some(bytes) = wharf {
            let (books, spot) = read("wharf", bytes, names, |r| Ok((Wire::get(r)?, Wire::get(r)?)))?;
            world.contracts.books = books;
            if let Some(m) = world.market.as_mut().filter(|_| same_market) {
                m.restore_spot(spot).map_err(|e| format!("wharf: {e}"))?;
            }
            world.check_books()?;
        }
        if !same_market {
            world.retire_orders()?;
        }
        if let Some(bytes) = villages {
            world.villages = read("villages", bytes, names, Wire::get)?;
            world.forget_old_village_goods();
            if !world.villages_fit() {
                return Err("villages: not possible".into());
            }
        }
        if let Some(bytes) = waking {
            world.waking = read("waking", bytes, names, Wire::get)?;
            if world.waking.is_empty() || !world.waking_fits() {
                return Err("waking: a player or bedroll is unknown".into());
            }
        }
        if let Some(bytes) = deals {
            world.deals = read("deals", bytes, names, Wire::get)?;
            if world.deals.untouched() || !world.deals_fit() {
                return Err("deals: they don't fit to the rest".into());
            }
        }
        if let Some(bytes) = reports {
            world.reports = read("reports", bytes, names, Wire::get)?;
        }
        if let Some(bytes) = hidden {
            (world.wound, world.cellars, world.takers) =
                read("hidden", bytes, names, |r| Ok((Wire::get(r)?, Wire::get(r)?, Wire::get(r)?)))?;
        }
        world.forget_unknown_reports();
        if let Some(bytes) = spiders {
            world.spiders = read("spiders", bytes, names, Wire::get)?;
        }
        if let Some(bytes) = outlines {
            world.outlines = read("outlines", bytes, names, Wire::get)?;
        }
        if let Some(bytes) = drifts {
            world.drifts = read("drifts", bytes, names, Wire::get)?;
            if !world.drifts_fit() {
                return Err("drifts: not possible".into());
            }
        }
        if let Some(bytes) = dams {
            world.dams = read("dams", bytes, names, Wire::get)?;
            if world.dams.is_empty() || !world.dams_fit() {
                return Err("dams: not possible".into());
            }
        }
        if let Some(bytes) = noises {
            world.noises = read("noises", bytes, names, Wire::get)?;
            if world.noises.is_empty() || !world.noises_fit() {
                return Err("noises: not possible".into());
            }
        }
        if let Some(bytes) = apprentices {
            world.apprentices = read("apprentices", bytes, names, Wire::get)?;
            if world.apprentices.is_empty() || !world.apprentices_fit() {
                return Err("apprentices: not possible".into());
            }
        }
        if let Some(bytes) = hour {
            world.hour = read("hour", bytes, None, Wire::get)?;
            if !world.hour_fits(step) {
                return Err("hour: not possible".into());
            }
        }
        if let Some(bytes) = flocks {
            let longest = world.led_longest();
            world.flocks = read("flocks", bytes, None, |r| crate::flocks::Flocks::read(step, longest, &world.wild, r))?;
        }
        if let Some(bytes) = tracks {
            world.tracks = Tracks::new(read("tracks", bytes, None, Wire::get)?);
            if world.tracks.is_empty() || !world.tracks_fit() {
                return Err("tracks: not possible".into());
            }
        }
        if let Some(bytes) = fires {
            world.fires = Fires::new(read("fires", bytes, None, Wire::get)?);
            if world.fires.is_empty() || !world.fires_fit() {
                return Err("fires: not possible".into());
            }
        }
        if let Some(bytes) = veins {
            world.veins = read("veins", bytes, None, Wire::get)?;
            if !world.veins_fit() {
                return Err("veins: not possible".into());
            }
        }
        for site in 0..world.map.sites() {
            let bytes = part(SITE, site.into())?;
            read("site", bytes, names, |r| world.factory.read_site(&c, SiteId(site), r))?;
            let building = &world.building;
            world.factory.level_pipes(SiteId(site), |port| building.port(&c, port).map(|p| p.pos.y));
        }
        if let Some((id, instance)) = parts.keys().next() {
            return Err(format!("section {id}/{instance} is unknown"));
        }
        if let Some(bytes) = guilds {
            world.guilds = read("guilds", bytes, None, crate::guilds::Guilds::read)?;
            if world.guilds.is_empty() {
                return Err("guilds: there are none".into());
            }
        }
        if let Some(bytes) = callings {
            read("callings", bytes, None, |r| world.guilds.read_more(r))?;
        }
        if !world.guilds_fit() {
            return Err("guilds: they don't fit to the rest".into());
        }
        if !world.sites.read(&world.building) {
            return Err("building: two teams on one site".into());
        }
        if let Some(bytes) = clock_hounds {
            world.clock_hounds = read("clockwork hounds", bytes, None, Wire::get)?;
        }
        if !world.clock_hounds_fit() {
            return Err("clockwork hounds: they don't fit to the rest".into());
        }
        if let Some(bytes) = signs {
            world.signs = read("signs", bytes, names, Wire::get)?;
            world.forget_unknown_signs();
        }
        match ground {
            Some(bytes) => {
                world.grounds = read("ground", bytes, names, Wire::get)?;
                if !world.ground_fits() {
                    return Err("ground: not possible".into());
                }
            }
            // From before there was anything to find.
            None if world.expedition.is_none() => world.know_all_ground(),
            None => {}
        }
        world.fits_together()?;
        // Gear chosen before it took goods is left off. On an expedition it may be worn from the pocket, and is looked at
        // again when a sword is drawn.
        if world.expedition.is_none() {
            let chosen: Vec<PlayerId> = world.fights.gear.keys().copied().collect();
            chosen.into_iter().for_each(|id| world.take_off_missing(id));
        }
        let mut owners: BTreeSet<PlayerId> = world.fights.pieces.keys().copied().collect();
        owners.extend(world.fights.kits.of.keys());
        owners.into_iter().for_each(|id| world.retune(id));
        world.fights.arm_all();
        world.lock_bags();
        if world.expedition.is_some() && !world.imbalance().is_empty() {
            return Err("round: goods do not balance".into());
        }
        Ok(world)
    }

    /// The parts are good each by itself. Here is what they expect of each other.
    fn fits_together(&self) -> Result<(), LoadError> {
        if self.players.all().any(|(_, p)| self.progress.team(p.team).is_none()) {
            return Err("players: a player's team has no progress".into());
        }
        let there = |p| self.body_of(p).map(|b| b.pos);
        if self.fights.everybody().any(|p| there(p).is_none()) || !self.fights.fits(there) {
            return Err("fights: they don't fit to the players".into());
        }
        for team in self.players.all().map(|(_, p)| p.team) {
            let news = SiteChange::Online { team, online: self.is_online(team) };
            let known = |site| self.factory.check(&self.content, SiteId(site), &news).is_err();
            if !(0..self.map.sites()).all(known) {
                return Err("players: a site is wrong about who is online".into());
            }
        }
        for (entity, mount) in self.animals.all() {
            let rider = mount.rider.map(|p| self.players.get(p));
            // Their place may be another one in a forged save, but only until the next step.
            let good = rider.is_none_or(|p| p.is_some_and(|p| p.team == mount.team && !p.put_away));
            if !good || self.building.get(entity).is_some() || self.progress.team(mount.team).is_none() {
                return Err(format!("horse or cart {}: it doesn't fit to the rest", entity.0));
            }
        }
        for (player, cart, _) in self.animals.aboard() {
            let team = self.carts.get(cart).and_then(|c| Some(self.carts.route(c.route)?.team));
            if team.is_none() || self.players.get(player).is_none_or(|p| Some(p.team) != team || p.put_away) {
                return Err(format!("player {} rides along on nothing", player.0));
            }
        }
        let free = |id| self.building.get(id).is_none() && self.animals.get(id).is_none();
        for (id, route) in self.carts.routes() {
            // A yard of another team, where it trades, may be gone by now.
            let traded =
                |s: &ff_api::RouteStop| !s.load && self.building.get(s.yard).is_none_or(|b| b.team != route.team);
            let yards = route.stops.iter().all(|s| self.is_yard(s.yard, route.team) || traded(s));
            if !yards || !free(id) || self.progress.team(route.team).is_none() {
                return Err(format!("route {}: it doesn't fit to the rest", id.0));
            }
        }
        for (yard, offer) in self.carts.offers() {
            if !self.is_yard(yard, offer.team) {
                return Err(format!("trade offer at {}: it doesn't fit to the rest", yard.0));
            }
        }
        if let Some((id, _)) = self.carts.all().find(|(id, _)| !free(*id) || self.carts.route(*id).is_some()) {
            return Err(format!("cart {}: its number is taken", id.0));
        }
        self.parcels_fit()?;
        if !self.cellars_fit() || !self.wound_fits() {
            return Err("hidden: a cellar or a guard post doesn't fit to the rest".into());
        }
        if !self.spiders_fit() {
            return Err("spiders: they don't fit to the rest".into());
        }
        self.outlines_fit()?;
        if !self.traces_fit() {
            return Err("traces: they don't fit to the rest".into());
        }
        if !self.marks_fit() {
            return Err("marks: they don't fit to the rest".into());
        }
        self.finds_fit()?;
        self.seasons_fit()?;
        self.hunts_fit()?;
        self.calls_fit()?;
        let standing = self.players.all().filter(|(_, p)| !p.here && !p.put_away).map(|(id, _)| id);
        if !standing.eq(self.left.keys().copied()) || self.left.values().any(|left| *left > self.step) {
            return Err("players: it is not clear who is away since when".into());
        }
        self.raids_fit()?;
        if !self.raiders_fit() {
            return Err("raids: raiders, sacks or walls that can't be".into());
        }
        for (entity, built) in self.building.all() {
            if entity.0 >= self.next_entity {
                return Err(format!("building {}: its number has not been given out yet", entity.0));
            }
            let expected = match built.shape {
                Shape::Block { kind: BuildKind::Structure { .. }, .. } => Err(Refusal::NoSuchThing {}),
                _ if self.building.removal(entity).len() > 1 => Err(Refusal::PortTaken {}),
                _ => Ok(()),
            };
            if self.factory.check(&self.content, built.site, &SiteChange::Remove { entity }) != expected {
                return Err(format!("building {}: the factory doesn't agree", entity.0));
            }
        }
        Ok(())
    }

    /// Proof that no item appears or vanishes: every item of which there is more or less
    /// in bags, hands, parcels and factories than came in and went out. Empty when all is well.
    /// After loading a save made with other content it can differ, because runs in
    /// machines then count with today's recipes.
    pub fn imbalance(&self) -> Vec<(ItemId, i128)> {
        let mut sum = BTreeMap::<ItemId, i128>::new();
        let mut add = |item, there: u64, came: &[u64], went: &[u64]| {
            let all = |list: &[u64]| list.iter().map(|n| i128::from(*n)).sum::<i128>();
            *sum.entry(item).or_default() += i128::from(there) + all(went) - all(came);
        };
        let bags = self.players.all().flat_map(|(_, p)| p.bag.slots().iter().flatten().copied());
        for s in bags.chain(self.players.items_in_work()) {
            add(s.item, s.amount.into(), &[], &[]);
        }
        self.animals.inside().into_iter().for_each(|(item, n)| add(item, n, &[], &[]));
        self.carts.inside().into_iter().for_each(|(item, n)| add(item, n, &[], &[]));
        self.parcels.values().flat_map(|p| &p.items).for_each(|(item, n)| add(*item, (*n).into(), &[], &[]));
        self.cellars.all.values().flatten().for_each(|(item, n)| add(*item, (*n).into(), &[], &[]));
        self.drifts.iter().for_each(|d| add(d.item, d.amount.into(), &[], &[]));
        let arms = self.fights.kits.of.values().flat_map(|k| k.arm.goods());
        arms.for_each(|(item, n)| add(item, n, &[], &[]));
        self.in_aprons().for_each(|(item, n)| add(item, n.into(), &[], &[]));
        self.outlines.values().flat_map(|o| &o.fitted).for_each(|(item, n)| add(*item, (*n).into(), &[], &[]));
        self.factory.inside().into_iter().for_each(|(item, n)| add(item, n, &[], &[]));
        self.loot().for_each(|(item, n)| add(item, n, &[], &[]));
        for (item, f) in self.factory.flows() {
            add(*item, 0, &[f.extracted, f.made], &[f.used, f.burnt]);
        }
        if let Some(e) = &self.expedition {
            e.count(&mut add);
        }
        if let Some(t) = &self.travel {
            let away = t.trips.travellers().map(|(_, a)| &a.goods);
            let waiting = t.trips.parcels().map(|(_, g)| g);
            for (item, n) in away.chain(waiting).flatten() {
                add(*item, *n, &[], &[]);
            }
            for (item, n) in &t.brought {
                add(*item, 0, &[*n], &[]);
            }
            for (item, n) in &t.left {
                add(*item, 0, &[], &[*n]);
            }
        }
        for (item, n) in &self.guests.brought {
            add(*item, 0, &[*n], &[]);
        }
        for (item, n) in &self.guests.left {
            add(*item, 0, &[], &[*n]);
        }
        for (item, b) in &self.balance {
            let came = [b.gathered, b.crafted, b.refunded, b.bought];
            add(*item, 0, &came, &[b.used, b.spent, b.delivered, b.sold]);
        }
        sum.into_iter().filter(|(_, n)| *n != 0).collect()
    }

    /// What became of each item outside the factories.
    pub fn balance(&self) -> &BTreeMap<ItemId, Balance> {
        &self.balance
    }
}
