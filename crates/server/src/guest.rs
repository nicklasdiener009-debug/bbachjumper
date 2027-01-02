//! One connection: what it may send, what it may see, and what it has been told already.

use crate::cart_news::{glimpse, CartNews};
use crate::doing::Doings;
use crate::fights;
use crate::game::{Game, KEPT_ANSWERS};
use ff_animals::Gait;
use ff_api::{
    ApprenticeDoes, BodySize, BuildKind, EntityId, Event, Ground, GuildAct, PlayerCommand, PlayerId, SignedOn,
    SiteChange, SiteId, Stack, TeamId,
};
use ff_base::{Pos, Section, StateHash, STEPS_PER_SECOND, STEPS_PER_TICK, TICKS_PER_SECOND};
use ff_building::{Built, Kind as BuiltKind};
use ff_content::{ItemId, MachineId};
use ff_players::Player;
use ff_protocol::{
    Answer, Answered, ApprenticeSeen, Body, BodyNews, BurntSeen, CallSeen, CartSeen, ClockNews, DamSeen, DamTouch,
    DealSeen, Delivery, DriftSeen, Fallen, FindSeen, FolkNews, GameSeen, HeardSeen, HoundSeen, HourSeen, LessonNews,
    LodeSeen, MarkSeen, MarketGood, MarketNews, Mate, Mount, MountPlace, MoveInbox, Moving, NoiseSeen, Numbered, Offer,
    OfferSeen, OrderNews, OutlineSeen, OwnBody, ParcelSeen, Placed, RaidAttack, RaidLoot, RaidNews, RaidReport,
    RaidSight, RaidTaker, Ride, RouteSeen, ServerMessage, Shape, SignSeen, SignSold, SizeNews, SpiderSeen, TallSeen,
    TeamNews, TeamShare, TrackSeen, VillageGood, VillageNews, WallStoreSeen, WheelSeen, BUILT_SQUARE_M, BURNT_MM,
    FALLEN_MM, MOST_APPRENTICES, MOST_BUILT_SQUARES, MOST_BURNT, MOST_CELLARS, MOST_CHESTS, MOST_DAMS, MOST_DRIFTS,
    MOST_FALLEN, MOST_GAME, MOST_IN_POCKET, MOST_MAKERS, MOST_NOISES, MOST_STORES, MOST_TALL, MOST_TALL_OF_TEAM,
    MOST_TOUCHES, MOST_TRACKS, MOST_VEINS, MOST_WHEELS, MOST_WOUND, TRACKS_MM,
};
use ff_world::{ApprenticeView, Spider, TeamGround, Touch, Under, World};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// What `world/guards.rs` gives the guards as a team, cut to the size of a team's number.
const GUARD_TEAM: TeamId = TeamId(100_000u32 as u16);

/// How far a team sees its own things, and those of others (starting values).
const OWN_SIGHT_MM: u64 = 300_000;
const SIGHT_MM: u64 = 80_000;
/// So near the clockwork spider of another team is seen, and only half as far when it creeps.
const SPIDER_SIGHT_MM: u64 = 30_000;
/// What is in sight goes out of it only this much farther away, so nothing flickers.
const MARGIN_MM: u64 = 20_000;
/// Looking around is not done every tick, and the players take turns. What is newly built
/// shows at once. Nothing may show later than half a second after it comes into sight, and
/// the way to the client is part of that.
const LOOK_EVERY_TICKS: u64 = 8;
/// A second.
const MATES_EVERY_TICKS: u64 = 20;
/// Five seconds.
const BUILT_EVERY_STEPS: u64 = 300;
/// A machine at least this tall stands out over the trees: everybody sees it from any distance.
const TALL_MM: i32 = 12_000;
/// Where the game in the wild is, is told this often.
const GAME_EVERY_TICKS: u64 = 2;
/// So many who have just come look around for the first time in one tick. The others wait.
const FIRST_LOOKS: u32 = 4;
/// Commands a second, and how many may come at once.
const COMMANDS_PER_SECOND: u64 = 40;
const MOST_AT_ONCE: u64 = 40;
/// See `Guest::takes_down_many`.
const MANY: usize = 6;
/// Kilometres of road are looked at for a route, so there may be one a second, and never
/// two at once.
const ROUTE_COUNTS_AS: u64 = MOST_AT_ONCE;
/// A way for a horse is looked for: two a second are enough.
const CALL_COUNTS_AS: u64 = MOST_AT_ONCE / 2;
/// Nobody who keeps to `KEPT_ANSWERS` has more waiting.
const MOST_WAITING: usize = KEPT_ANSWERS;
/// A command waits so long for the movement that came before it: movements get lost.
const WAIT_FOR_MOVE_STEPS: u64 = STEPS_PER_SECOND / 2;
/// Ticks between two parts of a snapshot, so that other messages get in between. About
/// 330 kB a second, and less on a line that is slower.
const PART_EVERY_TICKS: u64 = 2;
/// From so near one sees what is in the luggage of a stranger's horse that lies there. A
/// little more than hands reach.
const LOOK_INTO_MM: u64 = 10_000;
/// So near a chest is told to somebody in a round.
const CHESTS_MM: u64 = 10_000;
/// Where a horse stands is told again so often although nothing changed.
const PLACE_AGAIN_TICKS: u64 = TICKS_PER_SECOND;
/// A body of which nothing is new is told so often all the same, because the news of it may have got lost. The client
/// takes it for gone after `GONE_AFTER_STEPS`, which is five times as long.
const BODY_AGAIN_TICKS: u64 = 8;
/// Whatever is new of a body is told in so many ticks in a row.
const BODY_NEW_TICKS: u8 = 3;
/// A site is sent anew at most this often.
const SITE_AGAIN_STEPS: u64 = 10 * STEPS_PER_SECOND;

/// A site this client computes along.
struct Mirrored {
    /// Parts of the snapshot that still have to go out.
    parts: VecDeque<ServerMessage>,
    since: u64,
}

/// What this client knows of a horse or hand cart.
struct Told {
    young: bool,
    place: MountPlace,
    luggage: Option<Vec<(ItemId, u32)>>,
    hound: Option<HoundSeen>,
}

impl Mirrored {
    fn next_part(&mut self, tick: u64, room: bool) -> Option<ServerMessage> {
        (room && tick.is_multiple_of(PART_EVERY_TICKS)).then(|| self.parts.pop_front())?
    }
}

/// What happened in the last tick, for everybody.
#[derive(Default)]
pub struct News {
    /// Each with those who may know.
    pub events: Vec<(ff_api::Audience, Event)>,
    pub changes: Vec<(SiteId, u64, SiteChange)>,
    /// States of sites somebody asked for in this tick.
    states: BTreeMap<SiteId, Vec<u8>>,
    /// And their hashes, also of sites whose state nobody needs.
    hashes: BTreeMap<SiteId, StateHash>,
    first_looks: u32,
    /// How the teams of the guests are doing in this tick.
    teams: BTreeMap<TeamId, TeamNews>,
    /// Where the things of a team stand, and the step when that was last looked at.
    built: BTreeMap<TeamId, (u64, Vec<(i16, i16)>)>,
    /// The tall buildings of all teams, and the step when they were last looked for.
    skyline: Option<(u64, Vec<TallSeen>)>,
    /// What everybody was told of horse carts, and what is new.
    carts: CartNews,
    /// How everybody's gear looks in this step.
    gear: crate::gear_news::Looks,
    /// What everybody is doing. It goes on from tick to tick.
    pub doings: Doings,
}

impl News {
    /// Everybody has been told.
    pub fn forget(&mut self) {
        self.events.clear();
        self.changes.clear();
        self.states.clear();
        self.hashes.clear();
        self.first_looks = 0;
        self.teams.clear();
        self.carts.forget();
    }

    fn team(&mut self, game: &Game, team: TeamId) -> &TeamNews {
        self.teams.entry(team).or_insert_with(|| team_news(game, team))
    }

    /// The state of the world, if somebody has written it in this tick already.
    pub fn learn(&mut self, sections: &[Section]) {
        let sites = sections.iter().filter(|s| s.id == ff_world::SITE);
        self.hashes = sites.map(|s| (SiteId(s.instance as u16), StateHash::of(&s.bytes))).collect();
    }

    /// The tall buildings of all teams, looked for only every few seconds.
    fn skyline(&mut self, game: &Game) -> &[TallSeen] {
        let now = game.world.step();
        if self.skyline.as_ref().is_none_or(|(at, _)| now >= at + BUILT_EVERY_STEPS) {
            self.skyline = Some((now, skyline(game)));
        }
        self.skyline.as_ref().map_or(&[], |(_, list)| list)
    }

    /// The squares of the map with something of the team in them, looked at only every few
    /// seconds, so that building doesn't send the whole list again at every step.
    fn built(&mut self, game: &Game, team: TeamId) -> &[(i16, i16)] {
        let now = game.world.step();
        let old = self.built.get(&team).is_none_or(|(at, _)| now >= at + BUILT_EVERY_STEPS);
        if old {
            self.built.insert(team, (now, built_squares(game, team)));
        }
        self.built.get(&team).map_or(&[], |(_, list)| list)
    }

    fn hash(&mut self, game: &Game, site: SiteId) -> StateHash {
        if let Some(hash) = self.hashes.get(&site) {
            return *hash;
        }
        let hash = StateHash::of(self.state(game, site));
        self.hashes.insert(site, hash);
        hash
    }

    pub fn state(&mut self, game: &Game, site: SiteId) -> &[u8] {
        self.states.entry(site).or_insert_with(|| {
            let mut bytes = Vec::new();
            game.world.factory().write_site(site, &mut bytes);
            bytes
        })
    }
}

pub struct Guest {
    pub player: PlayerId,
    pub team: TeamId,
    pub name: String,
    /// The round this one is in, `None` at home.
    pub at: Option<u64>,
    /// Of the ways in that the server counts, the last this player was told.
    pub way_told: u64,
    /// How finely the land of the world is built on: everything seen of the land is seen this much farther.
    scale: u32,
    /// Wants to set off, with the hash of the map of the rounds that the client has.
    pub ready: Option<StateHash>,
    /// What the player asks for out there, see `ClientMessage::Ready`.
    pub wants: u8,
    /// What the client is to know of the party, and what it was told.
    pub party: Option<ServerMessage>,
    party_told: Option<ServerMessage>,
    round_told: Option<ServerMessage>,
    pub moves: MoveInbox,
    pub voice: crate::voice::Voice,
    /// Each with the step at which it came.
    waiting: VecDeque<(u64, Numbered)>,
    /// The number of the last command that came in.
    last: u32,
    /// Counts in parts of a command, `STEPS_PER_SECOND` for each.
    allowance: u64,
    answers: Vec<Answered>,
    welcome: Option<ServerMessage>,
    /// Everything the client knows of, with the site if it is part of the own team's factory.
    seen: BTreeMap<EntityId, Option<SiteId>>,
    /// How many of them there are on each site.
    own: BTreeMap<SiteId, u32>,
    /// From where it looked around the last time. `seen` is always what can be seen from there.
    looked: Option<Pos>,
    /// The own team's yards for carts, rail carts and barges. All of them are known, however far, because routes go far.
    yards: BTreeSet<EntityId>,
    /// The sites of those that are near enough to look into.
    yard_sites: BTreeSet<SiteId>,
    /// A yard came or went since the last look at them.
    yards_new: bool,
    /// The closed skins of others that this client looks at from outside, and what they hide.
    veiled: Vec<(EntityId, BTreeSet<EntityId>)>,
    mounts: BTreeMap<EntityId, Told>,
    /// The bodies it sees, as they were in the last tick, and in how many more ticks they are told.
    bodies: BTreeMap<PlayerId, (Body, u8)>,
    /// Parcels of its team, and heaps of the fallen, that it sees, as it was told.
    parcels: BTreeMap<EntityId, ParcelSeen>,
    /// What its team is raising, as it was told.
    outlines: BTreeMap<EntityId, OutlineSeen>,
    /// The logs of its team in the rivers, as it was told.
    drifts: Vec<DriftSeen>,
    /// The Mill Dams and the wheels they touch, as it was told.
    dams: (Vec<DamSeen>, Vec<WheelSeen>),
    /// The clockwork apprentices, as they were told.
    apprentices: Vec<ApprenticeSeen>,
    noises: Vec<NoiseSeen>,
    /// Its team's carts and routes have been told, so from now on only what is new.
    knows_carts: bool,
    /// The barter offers last told.
    offers: Vec<OfferSeen>,
    /// Carts of other teams that it sees.
    carts: BTreeMap<EntityId, CartSeen>,
    /// What the bodies in sight do, the own one too: as it is, and as this client was told.
    doings: BTreeMap<PlayerId, (BodyNews, BodyNews)>,
    /// Whom this one was told to be small.
    small: BTreeSet<PlayerId>,
    sites: BTreeMap<SiteId, Mirrored>,
    bag: Option<Vec<Option<Stack>>>,
    /// Where the empty chests near by stand, as last told.
    empty_chests: Vec<Pos>,
    fallen: FallenTold,
    burnt: BurntTold,
    skins: crate::skin_news::SkinsTold,
    tracks: TracksTold,
    hour: HourSeen,
    /// The wall stores of the team and its last raid hour, as last told.
    wall_stores: Vec<WallStoreSeen>,
    raid_report: Option<RaidReport>,
    hidden: Hidden,
    /// What was last told of the ground, and of the own rod.
    ground_told: Option<TeamGround>,
    rod: (Option<ItemId>, Option<u64>),
    /// Their clockwork spider, as last told.
    spider: Option<SpiderSeen>,
    /// The signs of others it sees and those on the board of the halls, as last told.
    signs: Signs,
    /// Where the player was told that the sign of their own team is. Coming by again is no news.
    own_signs: BTreeSet<(SignedOn, ItemId)>,
    /// The raid that goes on, as last told.
    raid_sight: Option<RaidSight>,
    /// The bedroll they wake beside, and all of their team, as they were last told.
    waking: (Option<EntityId>, Vec<(EntityId, Pos)>),
    /// What it was last told about trading face to face.
    deals: Vec<DealSeen>,
    works: Vec<ff_protocol::WorkSeen>,
    unlocks: usize,
    told: Option<TeamNews>,
    /// The finds, as it was told.
    finds: Vec<FindSeen>,
    /// What was told of old machines.
    old_machines: ServerMessage,
    /// What was told of the things the team has seen.
    discoveries: ServerMessage,
    /// Whether the client was last told of somebody else of the team.
    mates_told: bool,
    /// The team's map as the client was told.
    map_told: Option<ServerMessage>,
    skyline_told: Vec<TallSeen>,
    /// The calls, as it was told.
    calls: Vec<CallSeen>,
    /// See `fights::fighters`.
    fights_over: u32,
    swords_told: fights::Told,
    /// Who was in the last list of game.
    game_told: Vec<u16>,
    /// The last `Health`; none yet is a whole one.
    health: Option<ServerMessage>,
    /// Food and water as last told.
    needs: (u8, u8),
    /// What was last said in `Gear`.
    gear: ff_api::GearCode,
    /// And of all that is fitted to gear.
    gear_told: crate::gear_news::Told,
    /// What was last said in `Pieces`.
    pieces: Vec<ff_api::Piece>,
}

/// The finds as a member of `team` learns of them.
fn finds_for(world: &World, team: TeamId) -> Vec<FindSeen> {
    let tick = world.step() / STEPS_PER_TICK;
    // While somebody is here, their clock of play runs with the world's.
    let at = |played: u64| (tick + played).saturating_sub(world.play_ticks());
    let kind = |id: &str| world.content().finds.iter().position(|k| k.id == id);
    let seen = |f: &ff_world::Find| {
        Some(FindSeen {
            number: f.number,
            kind: kind(&f.kind)? as u16,
            pos: f.pos,
            lands: at(f.lands),
            ends: at(f.ends),
            holder: f.holder,
            percent: world.find_percent(f),
            opened: f.opened,
            left: if f.opened == Some(team) { f.left.values().sum() } else { 0 },
        })
    };
    world.finds().iter().filter_map(seen).collect()
}

/// The calls as a member of `team` learns of them.
fn calls_for(world: &World, team: TeamId) -> Vec<CallSeen> {
    let tick = world.step() / STEPS_PER_TICK;
    let at = |played: u64| (tick + played).saturating_sub(world.call_ticks());
    let kind = |id: &str| world.content().calls.iter().position(|k| k.id == id);
    let seen = |c: &ff_world::Call| {
        let share = c.teams.get(&team);
        Some(CallSeen {
            number: c.number,
            kind: kind(&c.kind)? as u16,
            pos: c.pos,
            begins: at(c.begins),
            ends: at(c.ends),
            given: share.map_or(0, |s| s.given),
            answered: share.is_some_and(|s| s.answered),
            left: share.map_or(0, |s| s.left.values().sum()),
            fresh: world.book(team).and_then(|b| b.fresh).filter(|f| f.0 == c.number).map_or(0, |f| f.1),
        })
    };
    world.calls().iter().filter_map(seen).collect()
}

/// The wall stores of the team. Their looks change with every meal of the walls at most.
fn stores_for(world: &World, team: TeamId) -> Vec<WallStoreSeen> {
    let seen = |s: &ff_world::StoreLook| WallStoreSeen {
        store: s.store,
        health_pct: s.health_pct,
        walls: s.walls.iter().map(|(id, n)| (*id, *n)).collect(),
        eats: s.eats.iter().map(|(id, n)| (*id, *n)).collect(),
        pct: s.pct,
        parts: s.parts.iter().map(|(tier, n)| (*tier, *n)).collect(),
        joined: s.joined,
        tools: s.tools.clone(),
    };
    world.store_looks(team).take(MOST_STORES).map(seen).collect()
}

/// What only its own team is told of a base.
type Hidden = (Vec<(EntityId, Vec<(ItemId, u32)>)>, Vec<EntityId>);

fn hidden(world: &World, team: TeamId) -> Hidden {
    let cellars = world.cellars_of(team).map(|(floor, goods)| (floor, goods.iter().map(|(i, n)| (*i, *n)).collect()));
    (cellars.take(MOST_CELLARS).collect(), world.wound_up(team).take(MOST_WOUND).collect())
}

/// What the team knows of the ground, for its map.
fn ground_seen(world: &World, ground: &TeamGround) -> ServerMessage {
    let lode = |n: &u16| {
        let d = world.lode(*n)?;
        Some(LodeSeen { place: *n, pos: d.pos, resource: d.resource, purity_pct: d.purity_pct, site: d.site })
    };
    // The readings about one ore sound alike.
    let mut voices: Vec<&Under> = vec![];
    let mut heard = vec![];
    for h in &ground.heard {
        let new = |of: &Under| voices.iter().all(|v| *v != of);
        if let Some(of) = h.of.as_ref().filter(|of| new(of)) {
            voices.push(of);
        }
        let voice = voices.iter().position(|v| h.of.as_ref() == Some(*v)).map_or(0, |n| n as u8 + 1);
        heard.push(HeardSeen { reading: h.reading, voice });
    }
    let veins = ground.veins.iter().map(|(vein, rich)| (*vein, *rich)).take(MOST_VEINS).collect();
    ServerMessage::GroundSeen { veins, lodes: ground.lodes.iter().filter_map(lode).collect(), heard }
}

/// The signs a player sees, the last sales of signed goods, and the people of their teams.
type Signs = (Vec<SignSeen>, Vec<SignSold>, Vec<(TeamId, Vec<String>)>);

fn signs(world: &World, player: PlayerId) -> Signs {
    let seen = world.signs_in_sight(player).into_iter();
    let seen: Vec<SignSeen> =
        seen.map(|s| SignSeen { on: s.on, item: s.item, amount: s.amount, maker: s.maker }).collect();
    let name = |id: PlayerId| world.players().get(id).map_or_else(String::new, |p| p.name.clone());
    let sold = world.signs().sold.iter();
    let sold: Vec<SignSold> = sold
        .map(|s| SignSold { item: s.item, amount: s.amount, maker: s.maker, by: name(s.by), tick: s.tick })
        .collect();
    let makers: BTreeSet<TeamId> = seen.iter().map(|s| s.maker).chain(sold.iter().map(|s| s.maker)).collect();
    let makers = makers.into_iter().take(MOST_MAKERS).map(|team| (team, world.people_of(team))).collect();
    (seen, sold, makers)
}

/// The clockwork spider that runs or waits for this player.
fn spider_of(world: &World, player: PlayerId) -> Option<SpiderSeen> {
    let (spider, s) = world.own_spider(player)?;
    let steps = u64::from(s.left);
    let (until, left) = if s.steered { (Some(world.step() + steps), 0) } else { (None, s.left) };
    let pos = if s.steered { world.players().get(player)?.pos } else { s.pos };
    Some(SpiderSeen { spider, until, left, pos })
}

fn deals_for(world: &World, player: PlayerId) -> Vec<DealSeen> {
    let lot = |l: Option<BTreeMap<ItemId, u32>>| l.map(|l| l.into_iter().collect());
    let all = world.deals_for(player).into_iter().take(ff_protocol::MOST_DEALS);
    all.map(|d| DealSeen {
        with: d.with,
        team: d.team,
        name: d.name,
        mine: lot(d.mine),
        theirs: lot(d.theirs),
        their_number: d.their_number,
        agreed: d.agreed,
        they_agreed: d.they_agreed,
    })
    .collect()
}

fn works_seen(world: &World) -> Vec<ff_protocol::WorkSeen> {
    let all = world.works_view().into_iter().take(ff_protocol::MOST_WORKS);
    all.map(|w| ff_protocol::WorkSeen { work: w.work, stage: w.stage, stages: w.stages, goods: w.goods }).collect()
}

/// How the last raid hour went, but not while one goes on: what is in a sack may still come back.
fn raid_report(world: &World, team: TeamId) -> Option<RaidReport> {
    let raids = world.raids();
    let r = world.raid_report(team).filter(|_| !raids.is_raided(team) && !raids.is_raiding(team))?;
    let loot = |list: &[ff_world::Taken]| {
        list.iter().map(|t| RaidLoot { item: t.item, amount: t.amount, part: t.part, from: t.from }).collect()
    };
    let takers = world.raid_takers(team).iter();
    let (bonus_pct, bonus_days) = raids.bonus_left(team).unwrap_or((0, 0));
    Some(RaidReport {
        by: r.by.clone(),
        at: r.at.clone(),
        lost: loot(&r.lost),
        won: loot(&r.won),
        dropped: loot(&r.dropped),
        takers: takers.map(|t| RaidTaker { name: t.name.clone(), goods: loot(&t.goods) }).collect(),
        walls_broken: r.walls_broken,
        walls_there: world.walls_broken_there(team),
        bonus_pct,
        bonus_days,
    })
}

/// What a player was told of felled trees and broken rocks.
#[derive(Default)]
struct FallenTold {
    /// The square of the land they were in then, and `World::felled_changes`.
    at: Option<(i32, i32, u64)>,
    /// The feet, by x, y and z.
    /// Their feet, and whether their trunks lie there.
    told: BTreeMap<(i32, i32, i32), bool>,
}

impl FallenTold {
    /// So wide are the squares: only on the way from one into the next the reach moves.
    const SQUARE_MM: i32 = 64_000;

    /// Looks only when a tree fell, came back or was sawn up, or the player is in another square.
    fn news(&mut self, world: &World, me: Pos) -> Option<ServerMessage> {
        let [x, z] = [me.x, me.z].map(|v| v.div_euclid(Self::SQUARE_MM));
        let now = Some((x, z, world.felled_changes()));
        if self.at == now {
            return None;
        }
        self.at = now;
        let half = Self::SQUARE_MM / 2;
        let middle = Pos::new(x * Self::SQUARE_MM + half, me.y, z * Self::SQUARE_MM + half);
        let near: BTreeMap<_, _> = world
            .felled_around(middle, FALLEN_MM * world.map().scale())
            .map(|(at, turn)| ((at.x, at.y, at.z), (turn, world.trunk_lies(at))))
            .collect();
        let up: Vec<_> =
            self.told.keys().filter(|foot| !near.contains_key(foot)).take(MOST_FALLEN / 2).copied().collect();
        let new: Vec<_> = near
            .iter()
            .filter(|(foot, (_, lies))| self.told.get(foot) != Some(lies))
            .take(MOST_FALLEN / 2)
            .map(|(f, t)| (*f, *t))
            .collect();
        if up.len().max(new.len()) == MOST_FALLEN / 2 {
            self.at = None; // the rest comes next time
        }
        if up.is_empty() && new.is_empty() {
            return None;
        }
        up.iter().for_each(|foot| _ = self.told.remove(foot));
        self.told.extend(new.iter().map(|(foot, (_, lies))| (*foot, *lies)));
        let pos = |(x, y, z): (i32, i32, i32)| Pos::new(x, y, z);
        Some(ServerMessage::Fallen {
            list: new.into_iter().map(|(foot, (turn, lies))| Fallen { at: pos(foot), turn, lies }).collect(),
            up: up.into_iter().map(pos).collect(),
        })
    }
}

/// What a player was told of burning grass.
#[derive(Default)]
struct BurntTold {
    /// The square of the land they were in then, and `World::burnt_changes`.
    at: Option<(i32, i32, u64)>,
    any: bool,
}

impl BurntTold {
    fn news(&mut self, world: &World, me: Pos) -> Option<ServerMessage> {
        let [x, z] = [me.x, me.z].map(|v| v.div_euclid(FallenTold::SQUARE_MM));
        let now = Some((x, z, world.burnt_changes()));
        if self.at == now {
            return None;
        }
        self.at = now;
        let seen =
            world.burnt_around(me, BURNT_MM * world.map().scale()).map(|((x, z), left)| BurntSeen { x, z, left });
        let mut list: Vec<_> = seen.collect();
        // what burns comes first when there is too much
        list.sort_by_key(|b| std::cmp::Reverse(b.left));
        list.truncate(MOST_BURNT);
        let any = !list.is_empty();
        (std::mem::replace(&mut self.any, any) || any).then_some(ServerMessage::Burnt { list })
    }
}

/// What a player was told of the tracks that carts wear.
#[derive(Default)]
struct TracksTold {
    /// The part of the land they were in then, their team then, and `World::track_changes`.
    at: Option<(i32, i32, TeamId, u64)>,
    any: bool,
}

impl TracksTold {
    /// Somebody who walks this far is told again.
    const SQUARE_MM: i32 = 32_000;

    fn news(&mut self, world: &World, me: Pos, team: TeamId) -> Option<ServerMessage> {
        let [x, z] = [me.x, me.z].map(|v| v.div_euclid(Self::SQUARE_MM));
        let now = Some((x, z, team, world.track_changes()));
        if self.at == now {
            return None;
        }
        self.at = now;
        let seen = world.tracks_around(me, TRACKS_MM, team).map(|((x, z), wear)| TrackSeen { x, z, wear });
        let mut list: Vec<_> = seen.collect();
        // the deepest come first when there are too many
        list.sort_by_key(|t| std::cmp::Reverse(t.wear));
        list.truncate(MOST_TRACKS);
        let any = !list.is_empty();
        (std::mem::replace(&mut self.any, any) || any).then_some(ServerMessage::Tracks { list })
    }
}

/// The raid that goes on, as this player sees it.
fn raid_sight(world: &World, (player, team): (PlayerId, TeamId), from: Pos) -> Option<RaidSight> {
    let s = world.raid_sight(player)?;
    let attack = s.attack.map(|a| {
        let ff_world::RaidAttack { land, inside, fell, full, from, sack, most, pulled, carries } = a;
        RaidAttack { land, inside, fell, full, from, sack, most, pulled, carries }
    });
    let ff_world::RaidSight { ends, foes, raided, stolen, mut lying, mut walls, .. } = s;
    // A raider outside a skin learns nothing of what is under it.
    lying.retain(|(pos, _)| !world.hides(team, from, *pos));
    walls.retain(|(wall, _)| !world.hides_thing(team, from, *wall));
    Some(RaidSight { ends, foes, attack, raided, stolen, lying, walls })
}

fn old_machines(hunt: Option<&ff_world::Hunt>, at: Option<((i32, i32), u8)>) -> ServerMessage {
    let searched = hunt.map_or(vec![], |h| h.searched.iter().copied().collect());
    ServerMessage::OldMachines { searched, at: at.map(|a| a.0), percent: at.map_or(0, |a| a.1) }
}

fn discoveries(traces: Option<&ff_world::TeamTraces>) -> ServerMessage {
    let clocks = traces.map_or(vec![], |t| t.clocks.iter().copied().collect());
    let places = traces.map_or(vec![], |t| t.seen.iter().map(|(at, season)| (at.0, at.1, *season)).collect());
    ServerMessage::Discoveries { clocks, places }
}

fn team_news(game: &Game, team: TeamId) -> TeamNews {
    let (world, content) = (&game.world, game.world.content());
    let Some(t) = world.progress().team(team) else { return TeamNews::default() };
    let delivery = t.delivery(content).into_iter().map(|(item, all, missing)| Delivery { item, all, missing });
    let offers = world.progress().offers(content, team, world.tick()).unwrap_or_default();
    let lessons = world.lessons(team);
    let great = world.progress().great_clock(content);
    TeamNews {
        stage: t.stage(),
        finished: t.finished(),
        coins: t.coins(),
        delivery: delivery.collect(),
        begun: t.begun(content),
        offers: offers.iter().map(|o| Offer { item: o.item, price: o.price, left: o.left }).collect(),
        market: market_news(world.market_view(team)),
        lessons: lessons.map(|l| LessonNews { unlock: l.unlock, done: l.done, have: l.have }).collect(),
        raid: raid_news(world.raid_news(team)),
        order: world.order_view(team).map(order_news),
        clocks: (world.progress().clock_looks(content, team).into_iter())
            .map(|c| ClockNews {
                clock: c.clock,
                mended: c.mended,
                bonus: c.bonus,
                missing: c.missing,
                drawings: c.drawings,
            })
            .collect(),
        crests: world.crests().collect(),
        aim: world.team_aim(team),
        great_clock: great.built,
        great_shares: (great.shares.into_iter().zip(great.stages))
            .map(|((team, pct), (_, built))| TeamShare { team, pct, built })
            .collect(),
        folk: folk_news(world, team),
        guilds: world
            .players()
            .all()
            .filter(|(_, p)| p.team == team)
            .filter_map(|(id, _)| Some((id, world.calling(id)?.clone())))
            .collect(),
        members: world.players().all().filter(|(_, p)| p.team == team).count().min(255) as u8,
        village: village_news(world.village_view(team)),
    }
}

fn village_news(v: ff_world::VillageView) -> VillageNews {
    let good = |g: &ff_world::VillageGood| VillageGood { item: g.item, store: g.store };
    VillageNews { goods: v.goods.iter().map(good).collect(), most: v.most, next_in: v.next_in, rest: v.rest }
}

fn order_news(v: ff_world::OrderView) -> OrderNews {
    let o = v.order;
    OrderNews {
        item: o.item,
        need: o.need,
        first: o.first,
        delivered: o.delivered,
        ready: o.ready,
        accepted: o.accepted,
        rank: o.rank,
        coins: v.coins,
        drawing: v.drawing,
        half_ends: v.half_ends,
        second: v.second,
        accept_ends: v.accept_ends,
        follows: v.follows,
        then: v.then,
        export: v.export,
        import: v.import,
        imported: v.imported,
        honours: v.honours,
    }
}

/// The protocol's squares are the ones that the building counts.
const _: () = assert!(BUILT_SQUARE_M == ff_building::MARK_M);

/// Only which tall machine stands where: what a rival would see over the trees.
fn skyline(game: &Game) -> Vec<TallSeen> {
    let (world, content) = (&game.world, game.world.content());
    let (building, teams) = (world.building(), world.progress().great_clock(content).stages);
    let tall: Vec<MachineId> =
        (0u16..).zip(&content.machines).filter(|(_, m)| m.size.y >= TALL_MM).map(|(n, _)| MachineId(n)).collect();
    let of_team = |&(team, _): &(TeamId, u8)| {
        let all = tall.iter().flat_map(move |&id| building.of_team(team, BuiltKind::Machine(id)));
        all.take(MOST_TALL_OF_TEAM)
    };
    let seen = |entity| match &building.get(entity)?.shape {
        ff_building::Shape::Block { kind: BuildKind::Machine { id }, pos, turn } => {
            Some(TallSeen { entity, machine: *id, pos: *pos, turn: *turn })
        }
        _ => None,
    };
    teams.iter().flat_map(of_team).filter_map(seen).take(MOST_TALL).collect()
}

fn built_squares(game: &Game, team: TeamId) -> Vec<(i16, i16)> {
    game.world.building().marks(team).take(MOST_BUILT_SQUARES).collect()
}

fn market_news(m: ff_world::MarketView) -> MarketNews {
    let good = |g: ff_world::MarketGood| MarketGood { item: g.item, percent: g.percent, fresh: g.fresh };
    MarketNews { next_bell: m.next_bell, full_left: m.full_left, goods: m.goods.into_iter().map(good).collect() }
}

fn folk_news(world: &ff_world::World, team: TeamId) -> Vec<FolkNews> {
    let minutes = |fare: Option<(ItemId, u64)>| {
        let left = world.fare_left(fare).div_ceil(60 * STEPS_PER_SECOND);
        fare.filter(|_| left > 0).map(|(item, _)| (item, left as u16))
    };
    (world.players().all().filter(|(_, p)| p.team == team))
        .filter_map(|(player, _)| {
            let (folk, learner) = (world.folk(player), world.learner(player));
            if folk.is_none() && learner.is_none() {
                return None;
            }
            let f = folk.cloned().unwrap_or_default();
            let (skills, practice) = learner.map(|l| (l.skills.clone(), &l.practice[..])).unwrap_or_default();
            let ranks = practice.iter().map(|p| world.content().skill_rank(*p)).collect();
            let grown = world.grown_skills(player);
            let (meal, drink) = (minutes(f.meal), minutes(f.drink));
            Some(FolkNews { player, trades: f.trades, meal, drink, skills, ranks, grown })
        })
        .collect()
}

fn raid_news(n: ff_world::RaidNews) -> RaidNews {
    let ff_world::RaidNews { hour, starts, closed, agreed, needed, bound, raiding, raided, away } = n;
    RaidNews { hour, starts, closed, agreed, needed, bound, raiding, raided, away }
}

fn has_factory_part(shape: &ff_building::Shape) -> bool {
    !matches!(shape, ff_building::Shape::Block { kind: BuildKind::Structure { .. }, .. })
}

/// In millimetres of the land.
fn sight(own: bool) -> u64 {
    if own {
        OWN_SIGHT_MM
    } else {
        SIGHT_MM
    }
}

impl Guest {
    pub fn new(game: &Game, name: String, player: PlayerId, team: TeamId, welcome: ServerMessage) -> Self {
        Self {
            player,
            team,
            last: game.person(&name).map_or(0, |p| p.done),
            name,
            at: None,
            scale: game.world.map().scale().max(1) as u32,
            way_told: 0,
            ready: None,
            wants: 0,
            party: None,
            party_told: None,
            round_told: None,
            moves: MoveInbox::default(),
            voice: Default::default(),
            waiting: VecDeque::new(),
            allowance: 0,
            answers: vec![],
            welcome: Some(welcome),
            seen: BTreeMap::new(),
            own: BTreeMap::new(),
            looked: None,
            yards: BTreeSet::new(),
            yard_sites: BTreeSet::new(),
            yards_new: false,
            veiled: Vec::new(),
            mounts: BTreeMap::new(),
            bodies: BTreeMap::new(),
            parcels: BTreeMap::new(),
            outlines: BTreeMap::new(),
            drifts: Vec::new(),
            dams: Default::default(),
            apprentices: vec![],
            noises: Vec::new(),
            knows_carts: false,
            offers: Vec::new(),
            carts: BTreeMap::new(),
            doings: BTreeMap::new(),
            small: BTreeSet::new(),
            sites: BTreeMap::new(),
            bag: None,
            empty_chests: Vec::new(),
            fallen: FallenTold::default(),
            burnt: BurntTold::default(),
            skins: Default::default(),
            tracks: TracksTold::default(),
            hour: HourSeen::default(),
            wall_stores: Vec::new(),
            hidden: Hidden::default(),
            ground_told: None,
            rod: (None, None),
            spider: None,
            signs: Signs::default(),
            own_signs: BTreeSet::new(),
            raid_report: None,
            raid_sight: None,
            waking: Default::default(),
            deals: Vec::new(),
            works: Vec::new(),
            unlocks: 0,
            told: None,
            old_machines: old_machines(None, None),
            discoveries: discoveries(None),
            fights_over: 0,
            swords_told: Default::default(),
            game_told: vec![],
            health: None,
            needs: (100, 100),
            finds: vec![],
            mates_told: false,
            map_told: None,
            skyline_told: vec![],
            gear: <_>::default(),
            gear_told: <_>::default(),
            pieces: vec![],
            calls: vec![],
        }
    }

    /// Takes in commands. An error breaks the rules and ends the connection.
    pub fn receive(&mut self, game: &Game, list: Vec<Numbered>) -> Result<(), &'static str> {
        for command in list {
            let number = command.number;
            if number <= self.last {
                // Still waiting: the answer will come. Carried out before: the old answer.
                if let Some(person) = game.person(&self.name).filter(|p| number <= p.done) {
                    let forgotten = Answered { number, step: game.world.step(), answer: Answer::Forgotten {} };
                    self.answers.push(person.answer(number).cloned().unwrap_or(forgotten));
                }
                continue;
            }
            if Some(number) != self.last.checked_add(1) {
                return Err("The numbers of your game's commands don't follow each other.");
            }
            if self.waiting.len() >= MOST_WAITING {
                return Err("Your game sent too many commands.");
            }
            self.last = number;
            self.waiting.push_back((game.world.step(), command));
        }
        // More answers than anybody can have asked for with sense.
        if self.answers.len() > 4 * KEPT_ANSWERS {
            return Err("Your game sent too many commands.");
        }
        Ok(())
    }

    /// The next command takes down so much that the player may want the world of before it back.
    /// `is_ours` tells what of it stands and is the team's own: the rest would be refused.
    pub fn takes_down_many(&self, is_ours: impl Fn(EntityId) -> bool) -> bool {
        let next = self.waiting.front().map(|(_, n)| &n.command);
        matches!(next, Some(PlayerCommand::RemoveMany { entities }) if entities.iter().filter(|e| is_ours(*e)).count() >= MANY)
    }

    /// The next command that may be carried out in this step. `walked`: the number of the
    /// last movement that is inside the body already.
    pub fn next_command(&mut self, step: u64, walked: u32) -> Option<(u32, PlayerCommand)> {
        let counts = match &self.waiting.front()?.1.command {
            PlayerCommand::SetRoute { .. } => ROUTE_COUNTS_AS,
            // So does what looks for the way of a river.
            // And what moves the place one looks from by as much as 250 m.
            PlayerCommand::CallHorse {}
            | PlayerCommand::Release { .. }
            | PlayerCommand::Sluice { .. }
            | PlayerCommand::SteerSpider { .. }
            // And what goes over every machine of the team.
            | PlayerCommand::ChooseGuild { .. }
            | PlayerCommand::Guild { act: GuildAct::Side { .. } | GuildAct::Work { .. } } => CALL_COUNTS_AS,
            // Each thing counts. More than the allowance ever holds could never be done.
            PlayerCommand::RemoveMany { entities } => (entities.iter().count() as u64).min(MOST_AT_ONCE),
            _ => 1,
        };
        let allowance = self.allowance.checked_sub(counts * STEPS_PER_SECOND)?;
        let ready = |c: &mut (u64, Numbered)| c.1.after <= walked || step >= c.0 + WAIT_FOR_MOVE_STEPS;
        let (_, next) = self.waiting.pop_front_if(ready)?;
        self.allowance = allowance;
        Some((next.number, next.command))
    }

    /// Once a step.
    pub fn refill(&mut self) {
        self.allowance = (self.allowance + COMMANDS_PER_SECOND).min(MOST_AT_ONCE * STEPS_PER_SECOND);
    }

    pub fn answered(&mut self, answer: Answered) {
        self.answers.push(answer);
    }

    /// "My copy differs." True when the site will be sent again.
    pub fn ask_again(&mut self, site: SiteId, step: u64) -> bool {
        let old = self.sites.get(&site).is_some_and(|m| m.parts.is_empty() && step >= m.since + SITE_AGAIN_STEPS);
        if old {
            self.sites.remove(&site);
        }
        old
    }

    /// The marks and places as soon as they change, and once a second where the others are.
    fn look_at_map(&mut self, game: &Game, news: &mut News, tick: u64, out: &mut Vec<ServerMessage>) {
        let world = &game.world;
        let (marks, found) = world.team_marks(self.team).map_or_else(Default::default, |t| {
            let marks = t.marks.iter().map(|m| MarkSeen { id: m.id, x: m.x, z: m.z, kind: m.kind }).collect();
            (marks, t.found.iter().copied().collect())
        });
        // Where the homes are small beside the land, nobody learns from far away where another team lives.
        let small = world.map().scale() > 1;
        let shown = |t: &&TallSeen| {
            let own = world.building().get(t.entity).is_some_and(|b| b.team == self.team);
            let veiled = || {
                let from = world.players().get(self.player).map_or(t.pos, |p| p.pos);
                world.hides_thing(self.team, from, t.entity)
            };
            own || !small && !veiled()
        };
        let tall: Vec<TallSeen> = news.skyline(game).iter().filter(shown).cloned().collect();
        if self.skyline_told != tall {
            self.skyline_told = tall;
            out.push(ServerMessage::Skyline { list: self.skyline_told.clone() });
        }
        if let Some(ground) = world.team_ground(self.team).filter(|g| self.ground_told.as_ref() != Some(*g)) {
            self.ground_told = Some(ground.clone());
            out.push(ground_seen(world, ground));
        }
        let rod = (world.seeks(self.player), world.listens(self.player).map(|step| step / STEPS_PER_TICK));
        if self.rod != rod {
            self.rod = rod;
            out.push(ServerMessage::Rod { seeks: rod.0, until: rod.1 });
        }
        let built = news.built(game, self.team).to_vec();
        let map = ServerMessage::TeamMap { marks, found, built };
        if self.map_told.as_ref() != Some(&map) {
            self.map_told = Some(map.clone());
            out.push(map);
        }
        if !(tick + u64::from(self.player.0)).is_multiple_of(MATES_EVERY_TICKS) {
            return;
        }
        let from = world.players().get(self.player).map(|p| p.pos);
        // A sense doesn't reach under a skin either.
        let open = |pos: &Pos| from.is_none_or(|from| !world.hides(self.team, from, *pos));
        if let Some((name, pos)) = world.senses(self.player).filter(|(_, pos)| open(pos)) {
            out.push(ServerMessage::Pointed { player: self.player, name, pos });
        }
        let others = world.players().all().filter(|(id, p)| *id != self.player && p.team == self.team && p.here);
        let list: Vec<Mate> = others
            .filter(|(_, p)| !p.put_away)
            .map(|(player, p)| {
                let turn = p.input.turn;
                let well = fights::well(world, player);
                Mate { player, name: p.name.clone(), x: p.pos.x, z: p.pos.z, turn, well }
            })
            .collect();
        // One empty list more says that nobody is there any more.
        if !list.is_empty() || self.mates_told {
            self.mates_told = !list.is_empty();
            out.push(ServerMessage::Mates { list });
        }
    }

    /// A length of the land in steps of a place.
    fn far(&self, mm: u64) -> u64 {
        mm * u64::from(self.scale)
    }

    /// Whether this client may be told of something of this team at this place: it is near enough, and no skin of a
    /// Hedgeweaver hides it. Everything with a place goes through this or through `World::veils`.
    fn sees(&self, world: &World, me: &Player, team: TeamId, pos: Pos, more: u64) -> bool {
        me.pos.within(pos, self.far(sight(team == self.team)) + more) && !world.hides(self.team, me.pos, pos)
    }

    /// Everything new for this client after a tick, in the order in which it must arrive.
    /// `room`: the line has taken most of what was sent before.
    pub fn tell(&mut self, game: &Game, news: &mut News, room: bool) -> Vec<ServerMessage> {
        let world = &game.world;
        let Some(me) = world.players().get(self.player) else { return vec![] };
        // Whoever steers a clockwork spider is told what they would be told if they stood where it is.
        let there = world.steers(self.player).map(|s| Player { pos: s.pos, ..me.clone() });
        let me = there.as_ref().unwrap_or(me);
        let tick = world.step() / STEPS_PER_TICK;
        let first = self.welcome.is_some();
        let mut out: Vec<ServerMessage> = self.welcome.take().into_iter().collect();
        if let Some(team) = world.progress().team(self.team).filter(|t| t.unlocked().len() != self.unlocks) {
            self.unlocks = team.unlocked().len();
            out.push(ServerMessage::Unlocks { list: team.unlocked().iter().copied().collect() });
        }
        let news_of_team = news.team(game, self.team);
        if self.told.as_ref() != Some(news_of_team) {
            self.told = Some(news_of_team.clone());
            out.push(ServerMessage::Team { news: news_of_team.clone() });
        }
        let finds = finds_for(world, self.team);
        if self.finds != finds {
            self.finds.clone_from(&finds);
            out.push(ServerMessage::Finds { list: finds });
        }
        let old = old_machines(world.hunt(self.team), world.searching(self.player));
        if self.old_machines != old {
            self.old_machines = old.clone();
            out.push(old);
        }
        let seen = discoveries(world.team_traces(self.team));
        if self.discoveries != seen {
            self.discoveries = seen.clone();
            out.push(seen);
        }
        self.look_at_map(game, news, tick, &mut out);
        let calls = calls_for(world, self.team);
        if self.calls != calls {
            self.calls.clone_from(&calls);
            out.push(ServerMessage::Calls { list: calls });
        }
        let stores = stores_for(world, self.team);
        if self.wall_stores != stores {
            self.wall_stores.clone_from(&stores);
            out.push(ServerMessage::WallStores { list: stores });
        }
        let hidden = hidden(world, self.team);
        if self.hidden != hidden {
            self.hidden.clone_from(&hidden);
            out.push(ServerMessage::Hidden { cellars: hidden.0, wound: hidden.1 });
        }
        // The first time only when all else in sight has been told. A sale is told at once: its event has no name.
        let sold = news.events.iter().any(|(_, event)| matches!(event, Event::SignSold { .. }));
        let turn = (tick + u64::from(self.player.0)).is_multiple_of(LOOK_EVERY_TICKS);
        if self.looked.is_some() && (sold || turn) {
            self.look_at_signs(world, &mut out);
        }
        let report = raid_report(world, self.team).filter(|r| self.raid_report.as_ref() != Some(r));
        if let Some(report) = report {
            self.raid_report = Some(report.clone());
            out.push(ServerMessage::RaidReport { report });
        }
        // Before the events, so that both tell of the same moment.
        let sight = raid_sight(world, (self.player, self.team), me.pos);
        if self.raid_sight != sight {
            self.raid_sight.clone_from(&sight);
            out.push(ServerMessage::RaidSight { sight });
        }
        let spider = spider_of(world, self.player);
        if self.spider != spider {
            self.spider.clone_from(&spider);
            out.push(ServerMessage::Spider { own: spider });
        }
        let waking = (world.wakes_at(self.player), world.bedrolls(self.team).collect());
        if self.waking != waking {
            self.waking.clone_from(&waking);
            out.push(ServerMessage::Waking { bed: waking.0, beds: waking.1 });
        }
        let deals = deals_for(world, self.player);
        if self.deals != deals {
            self.deals.clone_from(&deals);
            out.push(ServerMessage::Deals { list: deals });
        }
        let works = works_seen(world);
        if self.works != works {
            self.works.clone_from(&works);
            out.push(ServerMessage::Works { list: works });
        }
        out.extend(ServerMessage::answers(std::mem::take(&mut self.answers)));
        let events = news.events.iter().filter(|(to, event)| self.may_know(game, me, to, event));
        out.extend(ServerMessage::events(events.map(|(_, e)| fights::as_told(e, self.player)).collect()));
        // Something that is taken away in this tick was known until now.
        news.carts.look(game, tick);
        let known: BTreeSet<EntityId> = news.doings.things().filter(|e| self.knows(news, *e)).collect();
        let turn = (tick + u64::from(self.player.0)).is_multiple_of(LOOK_EVERY_TICKS);
        out.extend(self.look(game, me, news, turn));
        if turn || self.yards_new {
            self.look_into_yards(game, me);
        }
        self.mirror(game, news, tick, room, &mut out);
        // The first bag also says: all that is in sight has been told.
        if self.looked.is_some() && self.bag.as_deref() != Some(me.bag.slots()) {
            self.bag = Some(me.bag.slots().to_vec());
            out.push(ServerMessage::Bag { slots: me.bag.slots().to_vec() });
        }
        self.look_at_mounts(game, me, tick, &mut out);
        self.look_at_parcels(game, me, &mut out);
        self.look_at_outlines(game, me, &mut out);
        self.look_at_drifts(game, &mut out);
        self.look_at_dams(game, me, turn, &mut out);
        self.look_at_noises(game, &mut out);
        self.look_at_apprentices(game, me, &mut out);
        self.look_at_carts(game, me, news, tick, &mut out);
        self.look_at_offers(game, me, &mut out);
        if tick.is_multiple_of(GAME_EVERY_TICKS) {
            let near = self.look_at_game(game, me);
            // One empty list after the last of them went, so that a shot animal is gone at once.
            if !near.is_empty() || !self.game_told.is_empty() {
                self.game_told = near.iter().map(|a| a.id).collect();
                out.push(ServerMessage::Game { step: world.step(), list: near });
            }
        }
        self.look_at_doings(game, me, news, &known, &mut out);
        let mut still = self.fights_over;
        let mut told = std::mem::take(&mut self.swords_told);
        let sees = |team, pos| self.sees(world, me, team, pos, 0);
        let (swords, armed) = fights::fighters(world, self.player, self.moves.walked(), &mut still, &mut told, sees);
        (self.fights_over, self.swords_told) = (still, told);
        out.extend(self.bodies(game, me, news, tick, &armed));
        out.extend(swords);
        let gear = world.fights().gear(self.player).code();
        if gear != self.gear {
            self.gear = gear;
            out.push(ServerMessage::Gear { gear });
        }
        let pieces = world.pieces(self.player).to_vec();
        if pieces != self.pieces {
            self.pieces.clone_from(&pieces);
            out.push(ServerMessage::Pieces { list: pieces });
        }
        let mut told = std::mem::take(&mut self.gear_told);
        out.extend(told.look(world, &mut news.gear, (self.player, self.team), tick, |team, pos| {
            self.sees(world, me, team, pos, 0)
        }));
        self.gear_told = told;
        let needs = world.needs(self.player);
        if needs != self.needs {
            out.push(ServerMessage::Needs { food: needs.0, water: needs.1 });
            self.needs = needs;
        }
        let health = fights::health(world, self.player);
        if health != self.health {
            out.push(health.clone().unwrap_or_else(fights::whole));
            self.health = health;
        }
        if self.party != self.party_told {
            out.extend(self.party.clone());
            self.party_told = self.party.clone();
        }
        let empty: Vec<Pos> = (world.map().blocks().finds_near(me.pos, self.far(SIGHT_MM) as u32))
            .filter(|s| world.cache_is_empty(s.pos))
            .map(|s| s.pos)
            .chain(world.emptied_round_chests(me.pos, self.far(SIGHT_MM)))
            .take(MOST_CHESTS)
            .collect();
        if empty != self.empty_chests {
            self.empty_chests.clone_from(&empty);
            out.push(ServerMessage::EmptyChests { at: empty });
        }
        out.extend(self.fallen.news(world, me.pos));
        out.extend(self.burnt.news(world, me.pos));
        out.extend(self.skins.news(world, (self.player, self.team), me.pos, first, self.far(SIGHT_MM)));
        out.extend(self.tracks.news(world, me.pos, self.team));
        // Who leads changes with a delivery only; a turn is told two minutes ahead.
        if first || world.step().is_multiple_of(STEPS_PER_SECOND) {
            let ff_world::Hour { turned: t, free } = *world.hour();
            let leads = world.leader() == Some(self.team);
            let hour = HourSeen {
                ahead: t.ahead,
                run: t.run,
                from: t.from,
                storm: t.storm,
                leads,
                rests: world.tick() < free,
            };
            if std::mem::replace(&mut self.hour, hour) != hour {
                out.push(ServerMessage::Hour { hour });
            }
        }
        let round = round_news(game, self.player);
        if round != self.round_told {
            out.extend(round.clone());
            self.round_told = round;
        }
        out
    }

    fn may_know(&self, game: &Game, me: &Player, to: &ff_api::Audience, event: &Event) -> bool {
        use ff_api::Audience::*;
        match to {
            Player { player } => *player == self.player,
            Team { team } => *team == self.team,
            World {} if game.world.round().is_some() => match event {
                Event::Joined { team, .. } => *team == self.team,
                Event::Left { player } => game.world.players().get(*player).is_some_and(|p| p.team == self.team),
                _ => true,
            },
            World {} => true,
            Place { pos } => {
                // Nor the name of something under a skin, said from where its builder stood.
                if let Event::Placed { entity, .. } | Event::Removed { entity, .. } | Event::DoorMoved { entity, .. } =
                    event
                {
                    if game.world.hides_thing(self.team, me.pos, *entity) {
                        return false;
                    }
                }
                let by = match event {
                    Event::HorseDown { entity, .. } | Event::HorseUp { entity } => {
                        let team = game.world.animals().get(*entity).map(|m| m.team);
                        return self.sees(&game.world, me, team.unwrap_or(TeamId(u16::MAX)), *pos, 0);
                    }
                    Event::Placed { by, .. } | Event::Removed { by, .. } | Event::DoorMoved { by, .. } => {
                        game.world.players().get(*by)
                    }
                    _ => None,
                };
                self.sees(&game.world, me, by.map_or(TeamId(u16::MAX), |p| p.team), *pos, 0)
            }
        }
    }

    /// The signs that this player sees, and an event for each new place with that of their own team.
    fn look_at_signs(&mut self, world: &World, out: &mut Vec<ServerMessage>) {
        let now = signs(world, self.player);
        if now == self.signs {
            return;
        }
        let own = now.0.iter().filter(|s| s.maker == self.team && self.own_signs.insert((s.on, s.item)));
        let events = own.map(|s| Event::SignSeen { item: s.item, amount: s.amount, on: s.on }).collect();
        self.signs.clone_from(&now);
        out.push(ServerMessage::Signs { seen: now.0, sold: now.1, makers: now.2 });
        out.extend(ServerMessage::events(events));
    }

    /// What came into sight and what went out of it: all that was built or removed in this
    /// tick, and with `turn` also what the player's own way has changed.
    fn look(&mut self, game: &Game, me: &Player, news: &mut News, turn: bool) -> impl Iterator<Item = ServerMessage> {
        let (mut placed, mut removed) = (Vec::new(), Vec::new());
        if let Some(from) = self.looked {
            for (_, event) in &news.events {
                if let Event::Placed { entity, .. } | Event::Removed { entity, .. } = event {
                    self.check(game, from, *entity, &mut placed, &mut removed);
                }
            }
            if turn && from != me.pos {
                self.look_from(game, me.pos, &mut placed, &mut removed);
            }
            self.look_at_veils(game, me, &mut placed, &mut removed);
        } else if news.first_looks < FIRST_LOOKS {
            news.first_looks += 1;
            self.look_from(game, me.pos, &mut placed, &mut removed);
            let team = self.team;
            for (entity, _) in game.world.building().all().filter(|(_, b)| is_yard(game, b, team)) {
                self.check(game, me.pos, entity, &mut placed, &mut removed);
            }
        }
        // What a line hangs on is older than the line and comes first.
        placed.sort_unstable_by_key(|p| p.entity);
        let building = game.world.building();
        let moved = news.events.iter().filter_map(|(_, event)| match event {
            Event::DoorMoved { entity, .. }
            | Event::WallBroken { structure: entity }
            | Event::WallStands { structure: entity } => Some(*entity).filter(|e| self.seen.contains_key(e)),
            _ => None,
        });
        let new = placed.iter().map(|p| p.entity).filter(|e| building.shut(*e).is_some());
        // Each once, as it is now.
        let doors: BTreeSet<EntityId> = moved.chain(new).collect();
        // A wall without a door that is back in place counts as shut.
        let doors = doors.into_iter().filter(|e| building.get(*e).is_some());
        let doors = doors.map(|e| (e, building.shut(e).unwrap_or(true))).collect();
        ServerMessage::buildings(placed, removed).chain(ServerMessage::doors(doors))
    }

    /// A skin that closes takes what is under it out of sight, and one that opens gives it back.
    fn look_at_veils(&mut self, game: &Game, me: &Player, placed: &mut Vec<Placed>, removed: &mut Vec<EntityId>) {
        let now = || game.world.veils(self.team, me.pos);
        if now().eq(self.veiled.iter().map(|(loom, hidden)| (*loom, hidden))) {
            return;
        }
        let now: Vec<(EntityId, BTreeSet<EntityId>)> =
            game.world.veils(self.team, me.pos).map(|(loom, hidden)| (loom, hidden.clone())).collect();
        let before = std::mem::replace(&mut self.veiled, now);
        let changed: BTreeSet<EntityId> = before.iter().chain(&self.veiled).flat_map(|v| v.1.iter().copied()).collect();
        for entity in changed {
            self.check(game, me.pos, entity, placed, removed);
        }
    }

    /// Looks around from a new place. Pieces of land where nothing can have changed since the
    /// last time are passed over, so this costs little however much is built.
    fn look_from(&mut self, game: &Game, pos: Pos, placed: &mut Vec<Placed>, removed: &mut Vec<EntityId>) {
        let building = game.world.building();
        let before = self.looked.replace(pos);
        let moved = before.map_or(0, |b| b.distance(pos) + 1);
        for own in [true, false] {
            let far = self.far(sight(own));
            for patch in building.around(pos, far + self.far(MARGIN_MM) + moved) {
                let (near, far_side) = (patch.space.distance(pos), patch.farthest(pos));
                let stays = before.is_some_and(|b| patch.farthest(b) <= far) && far_side <= far + self.far(MARGIN_MM);
                let out = before.is_none_or(|b| patch.space.distance(b) > far + self.far(MARGIN_MM)) && near > far;
                if stays || out {
                    continue;
                }
                for entity in &patch.things {
                    if building.get(*entity).is_some_and(|b| (b.team == self.team) == own) {
                        self.check(game, pos, *entity, placed, removed);
                    }
                }
            }
        }
    }

    /// Does this one come into sight or go out of it, looked at from here?
    fn check(
        &mut self,
        game: &Game,
        from: Pos,
        entity: EntityId,
        placed: &mut Vec<Placed>,
        removed: &mut Vec<EntityId>,
    ) {
        let building = game.world.building();
        let built = building.get(entity);
        let known = self.seen.contains_key(&entity);
        let yard = built.is_some_and(|b| is_yard(game, b, self.team));
        let reach = |b: &Built| self.far(sight(b.team == self.team) + if known { MARGIN_MM } else { 0 });
        let distance = building.distance(game.world.content(), entity, from);
        let veiled = game.world.hides_thing(self.team, from, entity);
        let visible = built.filter(|b| !veiled && (yard || distance.is_some_and(|d| d <= reach(b))));
        match visible {
            Some(b) if !known => {
                let own = (!yard && b.team == self.team && has_factory_part(&b.shape)).then_some(b.site);
                if yard {
                    self.yards_new |= self.yards.insert(entity);
                }
                if let Some(site) = own {
                    *self.own.entry(site).or_default() += 1;
                }
                self.seen.insert(entity, own);
                placed.push(shown(entity, b));
            }
            None if known => {
                self.yards_new |= self.yards.remove(&entity);
                if let Some(site) = self.seen.remove(&entity).flatten() {
                    if let Some(n) = self.own.get_mut(&site) {
                        *n -= 1;
                    }
                    self.own.retain(|_, n| *n > 0);
                }
                removed.push(entity);
            }
            _ => {}
        }
    }

    /// A yard far away is known, but nobody looks into it.
    fn look_into_yards(&mut self, game: &Game, me: &Player) {
        self.yards_new = false;
        let building = game.world.building();
        let before = std::mem::take(&mut self.yard_sites);
        for (entity, site) in self.yards.iter().filter_map(|e| Some((*e, building.get(*e)?.site))) {
            let far = self.far(OWN_SIGHT_MM + if before.contains(&site) { MARGIN_MM } else { 0 });
            let near = || building.distance(game.world.content(), entity, me.pos).is_some_and(|d| d <= far);
            if !self.yard_sites.contains(&site) && near() {
                self.yard_sites.insert(site);
            }
        }
    }

    /// Sites of the own team where this client sees something that belongs to the factory.
    /// The state of a site shows what is in every chest, so nobody else may ever get it.
    fn mirror(&mut self, game: &Game, news: &mut News, tick: u64, room: bool, out: &mut Vec<ServerMessage>) {
        let mut wanted: BTreeSet<SiteId> = self.own.keys().chain(&self.yard_sites).copied().collect();
        wanted.retain(|s| game.world.owner(*s) == Some(self.team));
        for site in self.sites.keys().filter(|s| !wanted.contains(s)) {
            out.push(ServerMessage::SiteLeft { site: *site });
        }
        self.sites.retain(|s, _| wanted.contains(s));

        for (site, m) in &mut self.sites {
            let list = news.changes.iter().filter(|c| c.0 == *site).map(|(_, tick, c)| (*tick, c.clone())).collect();
            out.extend(ServerMessage::site_changes(*site, list));
            out.extend(m.next_part(tick, room));
        }
        for site in wanted {
            self.sites.entry(site).or_insert_with(|| {
                let parts = ServerMessage::site_snapshot(site, tick, news.state(game, site)).unwrap_or_default();
                let mut parts = VecDeque::from(parts);
                out.extend(parts.pop_front());
                Mirrored { parts, since: game.world.step() }
            });
            // Once a second each, and the sites take turns: all in one tick is too much work.
            if (tick + u64::from(site.0)).is_multiple_of(TICKS_PER_SECOND) {
                let hash = news.hash(game, site);
                out.push(ServerMessage::SiteHash { site, tick, hash });
            }
        }
    }

    /// The deer, boar and hares near a player, the nearest first. Who is told of already may go a
    /// little farther, or it would come and go at the edge.
    fn look_at_game(&self, game: &Game, me: &Player) -> Vec<GameSeen> {
        let world = &game.world;
        if world.round().is_some() {
            return vec![];
        }
        let (step, map) = (world.step(), world.map());
        let here = Pos::new(me.pos.x, 0, me.pos.z);
        let mut near: Vec<_> = world
            .game_near(step, &[(here.x, here.z)], self.far(SIGHT_MM + MARGIN_MM))
            .into_iter()
            .filter(|a| {
                let more = if self.game_told.contains(&a.id) { self.far(MARGIN_MM) } else { 0 };
                let at = Pos::new(a.x, map.height(a.x, a.z) + a.up, a.z);
                Pos::new(a.x, 0, a.z).within(here, self.far(SIGHT_MM) + more) && !world.hides(self.team, me.pos, at)
            })
            .collect();
        near.sort_by_key(|a| (Pos::new(a.x, 0, a.z).distance2(here), a.id));
        near.truncate(MOST_GAME);
        let seen = |a: &ff_animals::wild::Seen| {
            // It looks where it is going; standing still it looks north.
            let next = world.game(a.id, step + u64::from(a.id % 3) + 6).unwrap_or(*a);
            let pos = Pos::new(a.x, map.height(a.x, a.z) + a.up, a.z);
            GameSeen { id: a.id, kind: a.kind, pos, heading: heading(next.x - a.x, next.z - a.z), fleeing: a.fleeing }
        };
        near.iter().map(seen).collect()
    }

    /// Horses and hand carts: new ones, their luggage, where they are, and which are gone.
    fn look_at_mounts(&mut self, game: &Game, me: &Player, tick: u64, out: &mut Vec<ServerMessage>) {
        let world = &game.world;
        let (mut new, mut places) = (Vec::new(), Vec::new());
        let mut before = std::mem::take(&mut self.mounts);
        let scale = world.map().scale();
        for (entity, m) in world.animals().all() {
            let old = before.remove(&entity);
            // Everybody knows where the own horses are, to find them again.
            if m.team != self.team
                && !self.sees(&game.world, me, m.team, m.pos, if old.is_some() { self.far(MARGIN_MM) } else { 0 })
            {
                before.extend(old.map(|o| (entity, o)));
                continue;
            }
            let near = m.team == self.team || ff_animals::body(m.pos, scale).distance(me.pos) <= self.far(LOOK_INTO_MM);
            let open = near && world.animals().may_open(entity, self.team).is_ok();
            let place = MountPlace {
                entity,
                pos: m.pos,
                heading: m.gait.heading,
                speed: m.gait.mm_per_s(scale).clamp(i16::MIN.into(), i16::MAX.into()) as i16,
                rider: m.rider,
                rider_away: m.rider.and_then(|p| world.players().get(p)).is_some_and(|p| !p.here),
                health_pct: world.animals().health_pct(world.content(), entity),
                down: m.down > 0,
            };
            let young = world.animals().is_young(entity);
            // Strangers see that it stands still, not whose it is or how long it still runs.
            let ours = m.team == self.team;
            let hound = world.clock_hounds().get(&entity).map(|h| HoundSeen {
                minder: h.minder.filter(|_| ours),
                order: h.order,
                wound_pct: if ours || h.wound == 0 { world.hound_wound_pct(h) } else { 100 },
                growls: world.step() < h.stares,
            });
            let told = Told { place, young, luggage: open.then(|| m.luggage.items().collect()), hound };
            let again = (tick + u64::from(entity.0)).is_multiple_of(PLACE_AGAIN_TICKS);
            let state = |t: &Told| (t.place.rider, t.place.rider_away, t.place.down, t.young, t.hound);
            if old.as_ref().is_none_or(|o| o.luggage != told.luggage || state(o) != state(&told)) {
                let t = world.animals().traits(entity);
                let traits = (t.pace, t.hardy, t.load);
                let (kind, team, luggage) = (m.kind, m.team, told.luggage.clone());
                new.push(Mount { kind, team, place, luggage, traits, young, hound });
            } else if again || old.is_some_and(|o| o.place != place) {
                places.push(place);
            }
            self.mounts.insert(entity, told);
        }
        out.extend(ServerMessage::mounts(world.step(), new, before.into_keys().collect()));
        out.extend(ServerMessage::rides(world.step(), places));
    }

    /// Parcels of the own team, seen as far as its other things are. No team may hold more
    /// than a few, so all are looked at in every tick.
    fn look_at_parcels(&mut self, game: &Game, me: &Player, out: &mut Vec<ServerMessage>) {
        let mut new = Vec::new();
        let mut before = std::mem::take(&mut self.parcels);
        // On an expedition, what the fallen left lies there for whoever finds it, and is shown the same way.
        let own = game.world.parcels().iter().filter(|(_, p)| p.team == self.team);
        let own = own.map(|(&entity, p)| (entity, p.team, p.pos, p.items.clone()));
        let found = game.world.heaps(self.player).map(|(entity, pos, items)| (entity, GUARD_TEAM, pos, items));
        for (entity, team, pos, items) in own.chain(found) {
            let old = before.remove(&entity);
            if !self.sees(&game.world, me, team, pos, if old.is_some() { self.far(MARGIN_MM) } else { 0 }) {
                before.extend(old.map(|o| (entity, o)));
                continue;
            }
            let seen = ParcelSeen { entity, pos, items: items.into_iter().collect() };
            if old.as_ref() != Some(&seen) {
                new.push(seen.clone());
            }
            self.parcels.insert(entity, seen);
        }
        out.extend(ServerMessage::parcels(new, before.into_keys().collect()));
    }

    /// What the own team is raising, seen as parcels are. Nobody else learns of it.
    fn look_at_outlines(&mut self, game: &Game, me: &Player, out: &mut Vec<ServerMessage>) {
        let outlines = game.world.outlines();
        if outlines.is_empty() && self.outlines.is_empty() {
            return;
        }
        let mut new = Vec::new();
        let mut before = std::mem::take(&mut self.outlines);
        for (&entity, o) in outlines.iter().filter(|(_, o)| o.team == self.team) {
            let old = before.remove(&entity);
            if !self.sees(&game.world, me, o.team, o.pos, if old.is_some() { self.far(MARGIN_MM) } else { 0 }) {
                before.extend(old.map(|o| (entity, o)));
                continue;
            }
            let fitted = o.fitted.iter().map(|(&item, &n)| (item, n)).collect();
            let seen = OutlineSeen { entity, kind: o.kind.clone(), pos: o.pos, turn: o.turn, fitted };
            if old.as_ref() != Some(&seen) {
                new.push(seen.clone());
            }
            self.outlines.insert(entity, seen);
        }
        out.extend(ServerMessage::outlines(new, before.into_keys().collect()));
    }

    /// The factories of others that this player hears.
    fn look_at_noises(&mut self, game: &Game, out: &mut Vec<ServerMessage>) {
        let heard = game.world.noises_heard(self.player);
        let heard: Vec<NoiseSeen> =
            heard.into_iter().take(MOST_NOISES).map(|(way, strength)| NoiseSeen { way, strength }).collect();
        if heard != self.noises {
            out.push(ServerMessage::Noises { list: heard.clone() });
            self.noises = heard;
        }
    }

    /// The own team's logs in the rivers, each load once with its whole way.
    fn look_at_drifts(&mut self, game: &Game, out: &mut Vec<ServerMessage>) {
        let all = game.world.drifts();
        if all.is_empty() && self.drifts.is_empty() {
            return;
        }
        let own = all.iter().filter(|d| d.team == self.team).map(|d| {
            let slide = match game.world.building().get(d.slide).map(|b| &b.shape) {
                Some(ff_building::Shape::Block { pos, .. }) => *pos,
                // Taken down since: they still float where they were seen.
                _ => {
                    let told = |t: &&DriftSeen| (t.to, t.item, t.there) == (d.to, d.item, d.there);
                    self.drifts.iter().find(told).map_or(d.to, |t| t.from)
                }
            };
            DriftSeen { from: slide, to: d.to, item: d.item, amount: d.amount, there: d.there }
        });
        let own: Vec<DriftSeen> = own.take(MOST_DRIFTS).collect();
        if own != self.drifts {
            out.push(ServerMessage::Drifts { list: own.clone() });
            self.drifts = own;
        }
    }

    /// The clockwork apprentices of the own team, and those it sees. What another team's waits for, how long its
    /// round is and how long it still runs stays theirs.
    fn look_at_apprentices(&mut self, game: &Game, me: &Player, out: &mut Vec<ServerMessage>) {
        let all = game.world.apprentice_views();
        let seen = |a: &ApprenticeView| {
            let ours = a.team == self.team;
            // Neither end of its way may lie under the skin of another team.
            let hidden = [a.from, a.to].iter().any(|&at| game.world.hides(self.team, me.pos, at));
            let near = || [a.from, a.to].iter().any(|&at| self.sees(&game.world, me, a.team, at, 0));
            if !ours && (hidden || !near()) {
                return None;
            }
            Some(ApprenticeSeen {
                stand: a.stand,
                team: a.team,
                from: a.from,
                to: a.to,
                since: a.since,
                until: a.until,
                does: match a.does {
                    does if ours => does,
                    does @ (ApprenticeDoes::Walks {}
                    | ApprenticeDoes::Handles {}
                    | ApprenticeDoes::Gathers { .. }
                    | ApprenticeDoes::Crafts {}
                    | ApprenticeDoes::RunDown {}) => does,
                    _ => ApprenticeDoes::Idle {},
                },
                holds: a.holds,
                legs: if ours { a.legs } else { 0 },
                minutes: if ours { a.minutes } else { 0 },
            })
        };
        let list: Vec<ApprenticeSeen> = all.iter().filter_map(seen).take(MOST_APPRENTICES).collect();
        if list != self.apprentices {
            out.push(ServerMessage::Apprentices { list: list.clone() });
            self.apprentices = list;
        }
    }

    /// The Mill Dams it may know of, and what they do to the wheels of its team. Never anything of the wheels of
    /// another team. The wheels are looked at again when a dam changes, and now and then.
    fn look_at_dams(&mut self, game: &Game, me: &Player, turn: bool, out: &mut Vec<ServerMessage>) {
        let world = &game.world;
        let all = world.dam_views();
        if all.is_empty() && self.dams == Default::default() {
            return;
        }
        let touched: BTreeSet<EntityId> = self.dams.1.iter().flat_map(|w| w.by.iter().map(|t| t.dam)).collect();
        let seen = |d: &&ff_world::DamView| {
            d.team == self.team || touched.contains(&d.dam) || self.sees(&game.world, me, d.team, d.pos, 0)
        };
        let dams: Vec<DamSeen> = all
            .iter()
            .filter(seen)
            .take(MOST_DAMS)
            .map(|d| DamSeen { dam: d.dam, team: d.team, held: d.held, forced_until: d.forced_until })
            .collect();
        let wheels = if turn || dams != self.dams.0 {
            let wheel = |(wheel, percent, on): (EntityId, u8, Vec<(EntityId, TeamId, Touch)>)| {
                let touch = |(dam, team, touch): (EntityId, TeamId, Touch)| match touch {
                    Touch::Takes(percent) => DamTouch { dam, team, helps: false, percent },
                    Touch::Helps(percent) => DamTouch { dam, team, helps: true, percent },
                };
                let mut by: Vec<DamTouch> = on.into_iter().map(touch).collect();
                by.sort_by_key(|t| (std::cmp::Reverse(t.percent), t.dam));
                by.truncate(MOST_TOUCHES);
                WheelSeen { wheel, percent, by }
            };
            world.touched_wheels(self.team).into_iter().take(MOST_WHEELS).map(wheel).collect()
        } else {
            self.dams.1.clone()
        };
        if (&dams, &wheels) != (&self.dams.0, &self.dams.1) {
            out.push(ServerMessage::Dams { dams: dams.clone(), wheels: wheels.clone() });
            self.dams = (dams, wheels);
        }
    }

    /// Horse carts on routes. A cart on the road is told once, with the whole trip; others
    /// than its team get only the next few seconds of it, as long as they see it.
    fn look_at_carts(&mut self, game: &Game, me: &Player, news: &mut News, tick: u64, out: &mut Vec<ServerMessage>) {
        let (carts, news) = (game.world.carts(), news.carts.look(game, tick));
        let first = !std::mem::replace(&mut self.knows_carts, true);
        let routes = news.routes(self.team, first).map(|(entity, stops)| RouteSeen { entity, stops: stops.clone() });
        let gone = news.gone_routes(self.team).filter(|_| !first).collect();
        out.extend(ServerMessage::routes(routes.collect(), gone));

        let mut new: Vec<CartSeen> = news.own(self.team, first).cloned().collect();
        let mut gone = Vec::new();
        for (entity, team) in news.gone() {
            if self.carts.remove(entity).is_some() || *team == self.team && !first {
                gone.push(*entity);
            }
        }
        for &(entity, team, pos) in news.strangers(self.team) {
            let more = if self.carts.contains_key(&entity) { self.far(MARGIN_MM) } else { 0 };
            if !self.sees(&game.world, me, team, pos, more) {
                gone.extend(self.carts.remove(&entity).map(|_| entity));
                continue;
            }
            let Some(cart) = carts.get(entity) else { continue };
            let seen = glimpse(carts, entity, cart, team, tick);
            // Nor where it will be in a moment, if that is under a skin.
            if seen.way.iter().any(|(_, at)| game.world.hides(self.team, me.pos, *at)) {
                gone.extend(self.carts.remove(&entity).map(|_| entity));
                continue;
            }
            if self.carts.get(&entity) != Some(&seen) {
                new.push(seen.clone());
                self.carts.insert(entity, seen);
            }
        }
        // The wagons of an expedition.
        let kind = game.world.wagon_kind();
        let mut wagons = game.world.wagons();
        wagons.retain(|w| {
            self.sees(
                &game.world,
                me,
                GUARD_TEAM,
                w.pos,
                if self.carts.contains_key(&w.entity) { self.far(MARGIN_MM) } else { 0 },
            )
        });
        let home = game.world.round().is_none();
        let there = |id: &EntityId| home || wagons.iter().any(|w| w.entity == *id);
        gone.extend(self.carts.keys().filter(|id| !there(id)));
        self.carts.retain(|id, _| there(id));
        for (w, kind) in wagons.into_iter().filter_map(|w| Some((w, kind?))) {
            let seen = CartSeen { entity: w.entity, kind, team: GUARD_TEAM, way: w.way, waits: false, trip: None };
            if self.carts.get(&w.entity) != Some(&seen) {
                new.push(seen.clone());
                self.carts.insert(w.entity, seen);
            }
        }
        out.extend(ServerMessage::carts(new, gone));
    }

    /// What all teams offer to barter. There are few of them.
    fn look_at_offers(&mut self, game: &Game, me: &Player, out: &mut Vec<ServerMessage>) {
        let world = &game.world;
        // Where the homes are small beside the land, the offer of another team is known to who comes by its yard:
        // from farther it would say where they live.
        let small = world.map().scale() > 1;
        let now: Vec<OfferSeen> = world
            .trade_offers()
            .filter(|(yard, o, pos)| {
                let veiled = || world.hides_thing(self.team, me.pos, *yard);
                o.team == self.team || !veiled() && (!small || self.sees(world, me, o.team, *pos, 0))
            })
            .map(|(yard, o, pos)| OfferSeen { yard, team: o.team, pos, barter: o.barter })
            .collect();
        if now != self.offers {
            self.offers.clone_from(&now);
            out.push(ServerMessage::TradeOffers { list: now });
        }
    }

    /// Whether the client was told of this thing and not yet that it is gone.
    fn knows(&self, news: &News, entity: EntityId) -> bool {
        self.seen.contains_key(&entity)
            || self.mounts.contains_key(&entity)
            || self.carts.contains_key(&entity)
            || self.knows_carts && news.carts.is_own(entity, self.team)
    }

    /// What those in sight do, by the same rule as `bodies`, and the player too. Each is told
    /// once, when it comes into sight or changes.
    fn look_at_doings(
        &mut self,
        game: &Game,
        me: &Player,
        news: &News,
        known: &BTreeSet<EntityId>,
        out: &mut Vec<ServerMessage>,
    ) {
        let mut before = std::mem::take(&mut self.doings);
        let mut new = Vec::new();
        let mut sizes = Vec::new();
        for (player, p) in game.world.bodies() {
            if player != self.player && !self.sees(&game.world, me, p.team, p.pos, 0) {
                continue;
            }
            let small = p.size == BodySize::Small;
            if small != self.small.contains(&player) {
                sizes.push(SizeNews { player, small, changed: before.contains_key(&player) });
                let _ = if small { self.small.insert(player) } else { self.small.remove(&player) };
            }
            let (is, old) = (news.doings.of(player), before.remove(&player));
            let told = match old {
                Some((was, told)) if was == is => told,
                _ => BodyNews {
                    at: is.at.filter(|e| known.contains(e) || self.knows(news, *e)),
                    // What comes out of a parcel is for the own team to know.
                    in_hand: is.in_hand.filter(|_| p.team == self.team || is.doing != ff_protocol::Doing::Stooping {}),
                    ..is
                },
            };
            if old.is_none_or(|(_, before)| before != told) {
                new.push(told);
            }
            self.doings.insert(player, (is, told));
        }
        if !sizes.is_empty() {
            out.push(ServerMessage::Sizes { step: game.world.step(), list: sizes });
        }
        out.extend(ServerMessage::doing(game.world.step(), new));
    }

    /// Everybody in sight of whom something is new. `armed`: those with a sword in the hand. The news of fights says
    /// where they are, so that is not said twice. A guard that only turns, looking around at its post, is said every
    /// other tick.
    fn bodies(
        &mut self,
        game: &Game,
        me: &Player,
        news: &News,
        tick: u64,
        armed: &BTreeSet<PlayerId>,
    ) -> impl Iterator<Item = ServerMessage> {
        let players = game.world.players();
        // Through the eyes of a clockwork spider one sees the own body, too.
        let steers = game.world.steers(self.player);
        let other = |id| id != self.player || steers.is_some();
        let near = game.world.bodies().filter(|(id, p)| other(*id) && self.sees(&game.world, me, p.team, p.pos, 0));
        let body = |(player, p): (PlayerId, &Player)| {
            let mut moving = if p.input.right == 0 && p.input.forward == 0 {
                Moving::STANDS
            } else if p.input.sprint {
                Moving::SPRINTS
            } else {
                Moving::WALKS
            };
            if players.motion(player).is_some_and(|m| m.up != 0) {
                moving = moving.and(Moving::IN_AIR);
            }
            if p.input.crouch {
                moving = moving.and(Moving::CROUCHES);
            }
            let look_up = news.doings.look_up(player);
            Body { player, team: p.team, pos: p.pos, turn: p.input.turn, moving, look_up }
        };
        let crawls = steers.is_some();
        let m = steers.map(|s| s.motion).or_else(|| players.motion(self.player)).unwrap_or_default();
        let ride = ride(game, self.player).filter(|_| !crawls);
        let you = OwnBody { pos: me.pos, rest: (m.x, m.y, m.z), up: m.up, ride, crawls };
        let spiders = game.world.spiders().filter(|(_, s)| {
            let far = match (s.team == self.team, s.crouch) {
                (true, _) => self.far(OWN_SIGHT_MM),
                (false, creeps) => self.far(SPIDER_SIGHT_MM) / if creeps { 2 } else { 1 },
            };
            let mine = s.owner == self.player && s.steered;
            !mine && me.pos.within(s.pos, far) && !game.world.hides(self.team, me.pos, s.pos)
        });
        let spider = |(player, s): (PlayerId, &Spider)| {
            let moving = match (s.lies(), s.right == 0 && s.forward == 0) {
                (true, _) => Moving::LIES,
                (_, true) => Moving::STANDS,
                _ => Moving::WALKS,
            };
            let moving = if s.crouch { moving.and(Moving::CROUCHES) } else { moving };
            Body { player, team: s.team, pos: s.pos, turn: s.turn, moving, look_up: 0 }
        };
        // The guards of an expedition are bodies like those of players, also while they only stand.
        let guards = game.world.guards().filter(|(_, pos, _)| self.sees(&game.world, me, GUARD_TEAM, *pos, 0));
        let guard = |(player, pos, turn): (PlayerId, Pos, u16)| Body {
            player,
            team: GUARD_TEAM,
            pos,
            turn,
            moving: Moving::STANDS,
            look_up: 0,
        };
        let all: Vec<Body> = near.map(body).chain(guards.map(guard)).chain(spiders.map(spider)).collect();
        let mut before = std::mem::take(&mut self.bodies);
        let mut list = Vec::new();
        for body in all {
            let known = before.remove(&body.player);
            let same = known.as_ref().is_some_and(|(old, _)| {
                let there =
                    if armed.contains(&body.player) { Body { pos: old.pos, turn: old.turn, ..body } } else { body };
                *old == there
            });
            let turns = body.team == GUARD_TEAM
                && known
                    .as_ref()
                    .is_some_and(|(old, _)| old.turn != body.turn && Body { turn: body.turn, ..*old } == body);
            let left = if same { known.map_or(0, |k| k.1) } else { BODY_NEW_TICKS };
            let again = (tick + u64::from(body.player.0)).is_multiple_of(BODY_AGAIN_TICKS);
            let waits = turns && !(tick + u64::from(body.player.0)).is_multiple_of(2);
            if !waits && (left > 0 || again) {
                list.push(body);
            }
            self.bodies.insert(body.player, (body, left.saturating_sub(1)));
        }
        ServerMessage::bodies(game.world.step(), self.moves.walked(), you, list)
    }
}

/// Only in a round, and only for somebody who is inside.
fn round_news(game: &Game, player: PlayerId) -> Option<ServerMessage> {
    let world = &game.world;
    let round = world.round()?;
    let pocket = round.pocket(player)?;
    let steps = |tick: u64| tick.saturating_mul(STEPS_PER_TICK);
    let near = world.chests(player, CHESTS_MM);
    Some(ServerMessage::Round {
        exits_open: steps(world.exits_open()?),
        ends: steps(round.ends()),
        leaves: round.leaves(player).map(steps),
        danger: world.danger(player),
        chests: near.map(|(id, _, s)| (id, s.item, s.amount)).take(MOST_CHESTS).collect(),
        pocket: pocket.iter().map(|(item, n)| (*item, *n)).take(MOST_IN_POCKET).collect(),
    })
}

fn ride(game: &Game, player: PlayerId) -> Option<Ride> {
    let animals = game.world.animals();
    if let Some((_, entity, seat)) = animals.aboard().find(|(p, ..)| *p == player) {
        // Nothing to work out for the client but where the cart is that it sees anyway.
        let kind = game.world.carts().get(entity)?.kind;
        return Some(Ride { entity, kind, heading: 0, speed: 0, rest: (seat as u16, 0, 0), up: 0 });
    }
    let entity = animals.held_by(player)?;
    let mount = animals.get(entity)?;
    let Gait { heading, speed, x, y, z, up } = mount.gait;
    Some(Ride { entity, kind: mount.kind, heading, speed, rest: (x, y, z), up })
}

fn is_yard(game: &Game, built: &Built, team: TeamId) -> bool {
    matches!(built.shape, ff_building::Shape::Block { kind: BuildKind::Machine { id }, .. }
        if built.team == team && ff_animals::carts::yard_kind(game.world.content(), id).is_some())
}

fn shown(entity: EntityId, built: &Built) -> Placed {
    let shape = match built.shape.clone() {
        ff_building::Shape::Block { kind, pos, turn } => Shape::Block { kind, pos, turn },
        ff_building::Shape::Line { kind, from, to, points } => Shape::Line { kind, from, to, points },
    };
    Placed { entity, team: built.team, site: built.site, shape }
}

/// The way of a step as the game counts angles: 0 north, a quarter turn east.
fn heading(dx: i32, dz: i32) -> u16 {
    let along = |a: u16| i64::from(dx) * i64::from(ff_base::sin(a)) + i64::from(dz) * i64::from(ff_base::cos(a));
    (0..64u16).map(|n| n * 1024).rev().max_by_key(|a| along(*a)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Entry;
    use ff_api::{Command, Ground};
    use ff_protocol::Doing;
    use std::sync::Arc;

    #[test]
    fn many_things_taken_down_at_once_count_as_many() {
        let content = Arc::new(ff_client_core::content().unwrap());
        let map = Arc::new(ff_terrain::Map::test_map(&content));
        let game = Game::new(content, map, 7).unwrap();
        let mut guest = Guest::new(&game, "Ada".into(), PlayerId(1), TeamId(0), ServerMessage::Pong { id: 0, step: 0 });
        let many = |n: u32| {
            let entities: Vec<EntityId> = (1..=n).map(EntityId).collect();
            PlayerCommand::RemoveMany { entities: ff_api::Marked::new(&entities).unwrap() }
        };
        let list = [many(50), many(30), many(30)].into_iter().zip(1..);
        let list = list.map(|(command, number)| Numbered { number, after: 0, command }).collect();
        guest.receive(&game, list).unwrap();
        let mut at = vec![];
        for step in 1..=200 {
            guest.refill();
            at.extend(guest.next_command(step, 0).map(|_| step));
        }
        // The largest needs all that is ever saved up, the next ones 30 commands' worth each.
        let second = MOST_AT_ONCE * STEPS_PER_SECOND / COMMANDS_PER_SECOND;
        let thirty = 30 * STEPS_PER_SECOND / COMMANDS_PER_SECOND;
        assert_eq!(at, [second, second + thirty, second + 2 * thirty]);
    }

    /// Two teams build and take down at random while somebody runs and jumps across the
    /// land. What they are told is what looking at every single thing would give.
    #[test]
    fn nothing_in_sight_is_missed() {
        let mut c = ff_client_core::content().unwrap();
        c.unlocks.iter_mut().for_each(|u| u.how = ff_content::How::Start);
        c.machines.iter_mut().for_each(|m| m.build_cost.clear());
        c.structures.iter_mut().for_each(|s| s.build_cost.clear());
        c.balance.insert("raise_by_hand".into(), 0);
        c.balance.insert("tools_needed".into(), 0);
        let kinds = [
            BuildKind::Machine { id: c.find_machine("chest").unwrap() },
            BuildKind::Structure { id: c.find_structure("timber_wall").unwrap() },
            BuildKind::Machine { id: c.find_machine(ff_animals::carts::YARD).unwrap() },
        ];
        let c = Arc::new(c);
        let mut game = Game::new(c.clone(), Arc::new(ff_terrain::Map::test_map(&c)), 1).unwrap();
        for (name, team) in [("Ada", 0), ("Eve", 1)] {
            game.carry_out(&Entry::Join { name: name.into(), team: TeamId(team), token: [0; 32], run: 1, code: None })
                .unwrap();
        }
        let ids: Vec<PlayerId> = game.world.players().all().map(|(id, _)| id).collect();
        let mut me = game.world.players().get(ids[0]).unwrap().clone();
        let welcome = ServerMessage::Pong { id: 0, step: 0 };
        let mut guest = Guest::new(&game, "Ada".into(), ids[0], TeamId(0), welcome);
        let (mut rng, mut news) = (ff_base::Rng::new(6, "sight"), News::default());
        let mut told = BTreeSet::new();
        let (mut came, mut went, mut looks) = (0, 0, 0);
        for tick in 0..6000u64 {
            for player in &ids {
                let pos = game.world.players().get(*player).unwrap().pos;
                let mut near = |mm: u64| rng.below(2 * mm) as i32 - mm as i32;
                let (x, z) = (pos.x + near(20_000), pos.z + near(20_000));
                let command = match near(20) {
                    0..4 => {
                        let kind = kinds[near(9).rem_euclid(3) as usize].clone();
                        let pos = Pos::new(x, game.world.map().height(x, z) + 300, z);
                        PlayerCommand::Place { kind, pos, turn: Default::default() }
                    }
                    4 => {
                        let mine = game.world.building().all().filter(|(_, b)| b.team.0 as u32 + 1 == player.0);
                        let mine: Vec<EntityId> = mine.map(|(e, _)| e).collect();
                        PlayerCommand::Remove { entity: mine.get(near(200) as usize % 97).copied().unwrap_or_default() }
                    }
                    5 => {
                        let mut axis = || ff_api::Axis::new(near(127) as i8);
                        PlayerCommand::Move { right: axis(), forward: axis(), turn: 0, jump: false, sprint: true }
                    }
                    _ => continue,
                };
                let _ = game.world.apply(&Command::Player { player: *player, command });
            }
            (0..STEPS_PER_TICK).for_each(|_| game.world.advance());
            news.events = game.world.take_events_with_audience();
            // Mostly running, sometimes standing still, and now and then somewhere else.
            let mut near = |mm: u64| rng.below(2 * mm) as i32 - mm as i32;
            match tick % 700 {
                0 => me.pos = Pos::new(near(250_000), near(50_000), near(250_000)),
                1..600 => me.pos.x += [700, -700][(tick / 700 % 2) as usize],
                _ => {}
            }
            let turn = tick.is_multiple_of(LOOK_EVERY_TICKS);
            for message in guest.look(&game, &me, &mut news, turn).collect::<Vec<_>>() {
                let ServerMessage::Buildings { placed, removed } = message else { panic!("{message:?}") };
                (came, went) = (came + placed.len(), went + removed.len());
                assert!(removed.iter().all(|e| told.remove(e)), "never told of it");
                assert!(placed.iter().all(|p| told.insert(p.entity)), "told twice");
            }
            news.forget();
            assert!(told.iter().eq(guest.seen.keys()));
            assert!(!turn || guest.looked == Some(me.pos));
            let (building, from) = (game.world.building(), guest.looked.unwrap());
            let mut own = BTreeMap::new();
            for (entity, b) in building.all() {
                let far = building.distance(&c, entity, from).unwrap();
                let sight = sight(b.team == TeamId(0));
                // The own team's cart yards are known however far they are.
                let yard = is_yard(&game, b, TeamId(0));
                assert_eq!(guest.yards.contains(&entity), yard);
                assert!(!yard || told.contains(&entity), "{entity:?} is missing, a yard");
                assert!(far > sight || told.contains(&entity), "{entity:?} is missing, {far} mm away");
                assert!(yard || far <= sight + MARGIN_MM || !told.contains(&entity), "{entity:?} stays, {far} mm away");
                if !yard && told.contains(&entity) && b.team == TeamId(0) && has_factory_part(&b.shape) {
                    *own.entry(b.site).or_insert(0) += 1;
                }
                looks += 1;
            }
            assert_eq!(guest.own, own);
            assert!(told.iter().all(|e| building.get(*e).is_some()));
        }
        assert!(came > 1000 && went > 500 && looks > 100_000, "{came} came, {went} went, {looks} looks");
    }

    /// Two players on an expedition. Both are told of a guard like of another player, long before it draws. One walks
    /// up to it and is struck, and both are told of its sword.
    #[test]
    fn two_players_see_a_guard_that_fights_and_one_takes_what_the_other_left() {
        use ff_api::{Arrival, Axis, PlayerCommand, ServerCommand, Size, TripId};
        use ff_terrain::{Blocks, Map, Pack, Place, Spot};
        let c = Arc::new(ff_client_core::content().unwrap());
        let land = Map::test_map(&c);
        let from = land.start(TeamId(0));
        let spot = land.land().on_ground(from.x, from.z + 25_000);
        let mut pack = Pack::read(&land.to_pack()).unwrap();
        pack.places.push(Place { kind: "entrance".into(), x: from.x, z: from.z });
        let guard = Spot { kind: "guard".into(), place: "yard".into(), tier: 1, pos: spot };
        pack.blocks = Blocks::new(vec![], vec![], vec![guard]).unwrap();
        let map = Arc::new(Map::from_pack(&c, &pack.write()).unwrap());
        let plank = c.find_item("plank").unwrap();
        let mut game = Game::new(c, map, 1).unwrap();
        let server = |game: &mut Game, command| game.carry_out(&Entry::Server { command }).unwrap();
        server(&mut game, ServerCommand::Started { epoch: 1 });
        server(&mut game, ServerCommand::OpenRound { size: Size::Duo {} });
        let mut group = vec![];
        for (n, name) in ["Ada", "Bo"].into_iter().enumerate() {
            let join =
                Entry::Join { name: name.into(), team: TeamId(n as u16), token: [n as u8; 32], run: 1, code: None };
            game.carry_out(&join).unwrap();
            let player = game.world.players().all().last().unwrap().0;
            let trip = TripId { home: 1, epoch: 1, counter: n as u32 + 1 };
            let goods = if n == 0 { [(plank, 6)].into() } else { Default::default() };
            group.push(Arrival { player, trip, goods });
        }
        let ids: Vec<PlayerId> = group.iter().map(|a| a.player).collect();
        server(&mut game, ServerCommand::Admit { group });
        let welcome = || ServerMessage::Pong { id: 0, step: 0 };
        let mut guests = [("Ada", 0), ("Bo", 1)]
            .map(|(name, n)| Guest::new(&game, name.into(), ids[n], TeamId(n as u16), welcome()));
        for guest in &mut guests {
            let seen = guest.tell(&game, &mut News::default(), true).into_iter().find_map(|m| match m {
                ServerMessage::Bodies { list, .. } => list.into_iter().find(|b| b.player.0 >= 1 << 31),
                _ => None,
            });
            let seen = seen.expect("the guard");
            assert_eq!((seen.pos, seen.team), (spot, GUARD_TEAM));
        }

        // Ada walks north, up to the guard, and only stands there.
        let (mut news, mut struck, mut swords) = (News::default(), [false; 2], [false; 2]);
        for tick in 0..600 {
            let near = game.world.players().get(ids[0]).unwrap().pos.z >= spot.z - 4000;
            let forward = Axis::new(if near { 0 } else { 127 });
            let command = PlayerCommand::Move { right: Axis::new(0), forward, turn: 0, jump: false, sprint: false };
            let _ = game.world.apply(&Command::Player { player: ids[0], command });
            (0..STEPS_PER_TICK).for_each(|_| game.world.advance());
            news.events = game.world.take_events_with_audience();
            for (n, guest) in guests.iter_mut().enumerate() {
                for message in guest.tell(&game, &mut news, true) {
                    match message {
                        ServerMessage::Events { list } => {
                            struck[n] |= list.iter().any(|e| matches!(e, Event::Struck { by, .. } if by.0 >= 1 << 31));
                        }
                        ServerMessage::Fighters { list, .. } => {
                            swords[n] |= list.iter().any(|b| b.player.0 >= 1 << 31 && b.team == GUARD_TEAM);
                        }
                        _ => {}
                    }
                }
            }
            news.forget();
            if struck == [true; 2] && swords == [true; 2] {
                break;
            }
            assert!(tick < 599, "struck {struck:?}, swords {swords:?}");
        }

        // She stays until she falls. What she brought shows as a heap once the ledger has closed her trip.
        let mut wait = 0;
        while game.world.dropped().next().is_none() {
            (0..STEPS_PER_TICK).for_each(|_| game.world.advance());
            wait += 1;
            assert!(wait < 1200, "she doesn't fall");
        }
        assert_eq!(game.world.heaps(ids[1]).count(), 0);
        server(&mut game, ServerCommand::Settled { trip: TripId { home: 1, epoch: 1, counter: 1 } });
        // Bo walks up until he is told of it, and takes it.
        let mut heap = None;
        for tick in 0..600 {
            for message in guests[1].tell(&game, &mut News::default(), true) {
                if let ServerMessage::Parcels { list, gone } = message {
                    heap = list.into_iter().next().or(heap.filter(|h: &ParcelSeen| !gone.contains(&h.entity)));
                }
            }
            let at = game.world.players().get(ids[1]).unwrap().pos;
            if let Some(h) = heap.as_ref().filter(|h| at.distance(h.pos) < 2500) {
                assert_eq!(h.items, vec![(plank, 6)]);
                let command = PlayerCommand::Take { entity: h.entity, item: plank, amount: 6 };
                game.world.apply(&Command::Player { player: ids[1], command }).unwrap();
                break;
            }
            let forward = Axis::new(127);
            let command = PlayerCommand::Move { right: Axis::new(0), forward, turn: 0, jump: false, sprint: false };
            let _ = game.world.apply(&Command::Player { player: ids[1], command });
            (0..STEPS_PER_TICK).for_each(|_| game.world.advance());
            assert!(tick < 599, "no heap: {heap:?}");
        }
        assert_eq!(game.world.players().get(ids[1]).unwrap().bag.count(plank), 6);
        let told = guests[1].tell(&game, &mut News::default(), true);
        assert!(told.iter().any(|m| matches!(m, ServerMessage::Parcels { gone, .. } if !gone.is_empty())));
    }

    /// Two teams with as many carts as they may have, going to and fro beside their start.
    fn many_carts(routes: usize, carts: usize) -> (Game, Vec<PlayerId>) {
        let mut c = ff_client_core::content().unwrap();
        c.unlocks.iter_mut().for_each(|u| u.how = ff_content::How::Start);
        c.machines.iter_mut().for_each(|m| m.build_cost.clear());
        c.transports.iter_mut().for_each(|t| t.build_cost.clear());
        let yard = c.find_machine(ff_animals::carts::YARD).unwrap();
        let cart = c.find_transport("cart").unwrap();
        c.balance.insert("raise_by_hand".into(), 0);
        c.balance.insert("tools_needed".into(), 0);
        let c = Arc::new(c);
        let mut game = Game::new(c.clone(), Arc::new(ff_terrain::Map::test_map(&c)), 1).unwrap();
        let mut ids = vec![];
        for (name, team) in [("Ada", 0), ("Eve", 1)] {
            game.carry_out(&Entry::Join { name: name.into(), team: TeamId(team), token: [0; 32], run: 1, code: None })
                .unwrap();
            let player = game.world.players().all().last().unwrap().0;
            ids.push(player);
            let at = game.world.players().get(player).unwrap().pos;
            let mut act = |command| game.world.apply(&Command::Player { player, command }).unwrap();
            for x in [-9000, 9000] {
                let pos = Pos::new(at.x + x, at.y + 300, at.z + 14_000);
                act(PlayerCommand::Place { kind: BuildKind::Machine { id: yard }, pos, turn: Default::default() });
            }
            let yards: Vec<EntityId> = game.world.building().all().map(|(e, _)| e).collect();
            let stop = |yard, load| ff_api::RouteStop { yard, load, only: None, via: vec![], wait: None };
            let stops = vec![stop(yards[yards.len() - 2], true), stop(yards[yards.len() - 1], false)];
            let mut act = |command| game.world.apply(&Command::Player { player, command }).unwrap();
            for _ in 0..routes {
                act(PlayerCommand::SetRoute { route: None, stops: stops.clone() });
            }
            let team = |r: &ff_animals::carts::Route| r.team == TeamId(team);
            let mine: Vec<EntityId> = game.world.carts().routes().filter(|(_, r)| team(r)).map(|(id, _)| id).collect();
            for route in mine.iter().flat_map(|r| std::iter::repeat_n(*r, carts)) {
                let command = PlayerCommand::AssignCart { route, kind: cart };
                game.world.apply(&Command::Player { player, command }).unwrap();
            }
        }
        (game, ids)
    }

    /// The own team knows at every tick exactly what looking at each cart would give, and
    /// strangers know the next seconds of all they see.
    #[test]
    fn everybody_knows_the_carts_as_they_are() {
        let (mut game, ids) = many_carts(4, 5);
        let welcome = || ServerMessage::Pong { id: 0, step: 0 };
        let mut news = News::default();
        let mut guests: Vec<_> = vec![];
        let mut told: Vec<(BTreeMap<EntityId, CartSeen>, BTreeSet<EntityId>)> = vec![];
        let mut me = game.world.players().get(ids[1]).unwrap().clone();
        let (east, west) = (me.pos, game.world.players().get(ids[0]).unwrap().pos);
        let (mut strangers, mut removed) = (0, 0);
        for tick in 1..3000u64 {
            // Ada is there from the beginning, Eve comes and goes over, Ben is late.
            for (when, name, player, team) in [(1, "Ada", 0, 0), (1, "Eve", 1, 1), (700, "Ben", 0, 0)] {
                if tick == when {
                    guests.push(Guest::new(&game, name.into(), ids[player], TeamId(team), welcome()));
                    told.push(Default::default());
                }
            }
            if tick % 500 == 250 {
                let all =
                    game.world.carts().all().find(|(_, c)| matches!(c.phase, ff_animals::carts::Phase::Stop { .. }));
                if let Some((entity, cart)) = all {
                    let team = game.world.carts().route(cart.route).unwrap().team;
                    let command = PlayerCommand::Remove { entity };
                    let done = game.world.apply(&Command::Player { player: ids[usize::from(team.0)], command });
                    removed += usize::from(done.is_ok());
                }
            }
            (0..STEPS_PER_TICK).for_each(|_| game.world.advance());
            let now = game.world.step() / STEPS_PER_TICK;
            me.pos = if (tick / 1000).is_multiple_of(2) { west } else { east };
            for (guest, (carts, routes)) in guests.iter_mut().zip(&mut told) {
                let mut out = vec![];
                let team = guest.team;
                let place = if team == TeamId(1) { &me } else { game.world.players().get(ids[0]).unwrap() };
                guest.look_at_carts(&game, place, &mut news, now, &mut out);
                for message in out {
                    match message {
                        ServerMessage::Carts { list, gone } => {
                            assert!(gone.iter().all(|e| carts.remove(e).is_some()), "never told of it");
                            carts.extend(list.into_iter().map(|c| (c.entity, c)));
                        }
                        ServerMessage::Routes { list, .. } => routes.extend(list.iter().map(|r| r.entity)),
                        other => panic!("{other:?}"),
                    }
                }
                let (all, mut left) = (game.world.carts(), carts.clone());
                assert!(routes.iter().copied().eq(all.routes().filter(|(_, r)| r.team == team).map(|(e, _)| e)));
                for (entity, cart) in all.all() {
                    let theirs = all.route(cart.route).unwrap().team;
                    let known = left.remove(&entity);
                    if theirs == team {
                        let trip = known.as_ref().and_then(|k| k.trip.clone()).expect("an own cart is missing");
                        assert_eq!((trip.route, trip.stop), (cart.route, cart.stop));
                        assert_eq!(trip.luggage, cart.luggage.items().collect::<Vec<_>>());
                        let known = known.unwrap();
                        assert_eq!((known.way, known.waits), (all.way(cart, 0, u64::MAX), all.waits(cart)));
                        continue;
                    }
                    let at = all.place(cart, now, &**game.world.map());
                    assert!(known.is_some() || !at.within(place.pos, SIGHT_MM) || tick % 1000 < 9 || tick < 9);
                    let Some(known) = known else { continue };
                    assert!(known.trip.is_none() && !known.waits);
                    let ends = known.way.last().unwrap().0;
                    match cart.phase {
                        ff_animals::carts::Phase::Road { arrives, .. } => assert!(ends >= arrives.min(now + 20)),
                        _ => assert_eq!(known.way.len(), 1),
                    }
                    strangers += 1;
                }
                assert!(left.is_empty(), "carts that are gone are still known");
            }
            news.forget();
        }
        assert!(strangers > 1000 && removed > 2, "{strangers} looks at the carts of others, {removed} removed");
    }

    /// cargo test --release -p ff-server many_carts_cost_little -- --ignored --nocapture
    #[test]
    #[ignore = "a measurement"]
    fn many_carts_cost_little() {
        let (mut game, ids) = many_carts(64, 16);
        let guest = |n: usize| {
            let welcome = ServerMessage::Pong { id: 0, step: 0 };
            Guest::new(&game, "Ada".into(), ids[n % 2], TeamId(n as u16 % 2), welcome)
        };
        let mut guests: Vec<Guest> = (0..40).map(guest).collect();
        let (mut news, mut times) = (News::default(), vec![]);
        for _ in 0..2000 {
            (0..STEPS_PER_TICK).for_each(|_| game.world.advance());
            let start = std::time::Instant::now();
            guests.iter_mut().for_each(|g| _ = g.tell(&game, &mut news, true));
            times.push(start.elapsed());
            news.forget();
        }
        times.sort_unstable();
        println!(
            "{} carts, 40 players: middle {:?}, 99% {:?}, worst {:?}",
            game.world.carts().all().count(),
            times[1000],
            times[1980],
            times[1999]
        );
    }

    /// What is sent of people's doings: once when they come into sight or change, nothing from
    /// out of sight, and no thing that the client doesn't know.
    #[test]
    fn doings_are_told_once_and_only_in_sight() {
        let c = Arc::new(ff_client_core::content().unwrap());
        let mut game = Game::new(c.clone(), Arc::new(ff_terrain::Map::test_map(&c)), 1).unwrap();
        // Both start at the same site, and see strangers up to 80 m away.
        for (name, team) in [("Ada", 0), ("Eve", 2)] {
            game.carry_out(&Entry::Join { name: name.into(), team: TeamId(team), token: [0; 32], run: 1, code: None })
                .unwrap();
        }
        let ids: Vec<PlayerId> = game.world.players().all().map(|(id, _)| id).collect();
        let (ada, eve) = (ids[0], ids[1]);
        let mut guest = Guest::new(&game, "Eve".into(), eve, TeamId(2), ServerMessage::Pong { id: 0, step: 0 });
        let mut news = News::default();
        let near = game.world.players().get(eve).unwrap().clone();
        let mut far = near.clone();
        far.pos.x += 85_000;
        // One tick, in which Ada has or hasn't done something. Gives what Eve is told.
        let mut tell = |guest: &mut Guest, me: &Player, act: Option<PlayerCommand>| {
            if let Some(act) = act {
                news.doings.did(ada, &act, game.world.step());
            }
            (0..STEPS_PER_TICK).for_each(|_| game.world.advance());
            news.doings.tick(&game.world);
            let mut out = vec![];
            guest.look_at_doings(&game, me, &news, &BTreeSet::new(), &mut out);
            let lists = out.into_iter().map(|m| match m {
                ServerMessage::Doing { list, .. } => list.into_iter().map(|n| (n.player, n.doing, n.since, n.at)),
                other => panic!("{other:?}"),
            });
            lists.flatten().collect::<Vec<_>>()
        };
        let work = |entity| Some(PlayerCommand::ResetPin { entity: EntityId(entity) });
        let (idle, works) = (Doing::Idle {}, Doing::Working {});
        guest.seen.insert(EntityId(7), None);
        assert_eq!(tell(&mut guest, &near, None), [(ada, idle, 0, None), (eve, idle, 0, None)]);
        assert_eq!(tell(&mut guest, &near, None), []);
        // At something that Eve wasn't told of, twice, then at something that she knows.
        assert_eq!(tell(&mut guest, &near, work(8)), [(ada, works, 3, None)]);
        assert_eq!(tell(&mut guest, &near, work(9)), []);
        assert_eq!(tell(&mut guest, &near, work(7)), [(ada, works, 3, Some(EntityId(7)))]);
        assert_eq!(tell(&mut guest, &near, work(7)), []);
        // Out of sight nothing is told, and back again all of it.
        assert_eq!(tell(&mut guest, &far, work(7)), []);
        assert_eq!(tell(&mut guest, &far, None), []);
        assert_eq!(tell(&mut guest, &near, None), [(ada, works, 3, Some(EntityId(7)))]);
        // The last act was in tick 7.
        for tick in 10..27 {
            assert_eq!(tell(&mut guest, &near, None), [], "{tick}");
        }
        assert_eq!(tell(&mut guest, &near, None), [(ada, idle, 27, None)]);
        assert_eq!(tell(&mut guest, &near, None), []);
    }

    /// Six people of two teams do everything at random, walk in and out of sight, quit, are put
    /// away and come back. Each client, which knows only what it was told, knows of exactly
    /// those in sight what they do, and never hears of a thing that it wasn't told of.
    #[test]
    fn whatever_people_do_is_told_right() {
        let mut c = ff_client_core::content().unwrap();
        c.unlocks.iter_mut().for_each(|u| u.how = ff_content::How::Start);
        c.machines.iter_mut().for_each(|m| m.build_cost.clear());
        c.balance.insert("away_body_seconds".into(), 4);
        let nail = c.find_item("nail").unwrap();
        // Needs nothing, so whoever makes it is at work without a break.
        let mut long = c.recipes[0].clone();
        (long.id, long.ticks, long.inputs) = ("~~long".into(), 25, vec![]);
        (long.outputs, long.by_hand) = (vec![(nail, 1)], true);
        let recipe = ff_content::RecipeId(c.recipes.len() as u16);
        c.recipes.push(long);
        c.unlocks.iter_mut().for_each(|u| u.recipes.push(recipe));
        let chest = BuildKind::Machine { id: c.find_machine("chest").unwrap() };
        let c = Arc::new(c);
        let mut game = Game::new(c.clone(), Arc::new(ff_terrain::Map::test_map(&c)), 1).unwrap();
        let (mut rng, mut news) = (ff_base::Rng::new(9, "doings"), News::default());
        let start = game.world.map().start(TeamId(0));
        let solid = |r| c.item(c.resource(r).unwrap().item).unwrap().form == ff_content::Form::Solid;
        let ores = game.world.map().surface_deposits().filter(|(_, d)| solid(d.resource)).map(|(id, d)| (id, d.pos));
        let ore = ores.min_by_key(|(_, p)| p.distance2(start)).unwrap();
        // Teams 0 and 2 start at the same site.
        let names = [("Ada", 0), ("Bob", 0), ("Cat", 0), ("Eve", 2), ("Fay", 2), ("Gus", 2)];
        type Copy = (Guest, BTreeSet<EntityId>, BTreeMap<PlayerId, BodyNews>);
        let mut guests: BTreeMap<&str, Copy> = BTreeMap::new();
        let (mut crafted, mut gathered, mut hidden, mut away, mut most) = (0, 0, 0, 0, 0);
        type Told = BTreeMap<PlayerId, (u64, Pos, u16)>;
        let mut heard_of: BTreeMap<PlayerId, Told> = BTreeMap::new();
        for tick in 0..12_000u64 {
            let mut busy = vec![];
            for _ in 0..STEPS_PER_TICK {
                for (name, team) in names {
                    let mut near = |mm: u64| rng.below(2 * mm) as i32 - mm as i32;
                    let Some((guest, ..)) = guests.get(name) else {
                        if tick == 0 || near(600) == 0 {
                            let (name, team) = (name.to_string(), TeamId(team));
                            let entry = Entry::Join { name: name.clone(), team, token: [0; 32], run: 1, code: None };
                            game.carry_out(&entry).unwrap();
                            let player = game.world.players().all().find(|(_, p)| p.name == name).unwrap().0;
                            let welcome = ServerMessage::Pong { id: 0, step: 0 };
                            let guest = Guest::new(&game, name, player, team, welcome);
                            guests.insert(
                                names.iter().find(|n| n.0 == guest.name).unwrap().0,
                                (guest, Default::default(), Default::default()),
                            );
                        }
                        continue;
                    };
                    let player = guest.player;
                    let pos = game.world.players().get(player).unwrap().pos;
                    let command = match near(300) {
                        0 => {
                            let (x, z) = (pos.x + near(5000), pos.z + near(5000));
                            let pos = Pos::new(x, game.world.map().height(x, z) + 300, z);
                            PlayerCommand::Place { kind: chest.clone(), pos, turn: Default::default() }
                        }
                        n @ (1 | 2) => {
                            let all: Vec<EntityId> = game.world.building().all().map(|(e, _)| e).collect();
                            let entity = all.get(near(200) as usize % 97).copied().unwrap_or_default();
                            match n {
                                1 => PlayerCommand::Remove { entity },
                                _ => PlayerCommand::Put { entity, item: nail, amount: 1 },
                            }
                        }
                        // To the ore, somewhere else, or nowhere.
                        n @ (3 | 4 | -9..0) => {
                            let to = |way: i32| if way.abs() < 900 { 0 } else { 127 * way.signum() };
                            let (right, forward) = match n {
                                -9 | -8 => (127 * (near(99) % 2), 127 * (near(99) % 2)),
                                -7..0 => (to(ore.1.x - pos.x), to(ore.1.z - pos.z)),
                                _ => (0, 0),
                            };
                            let axis = |v| ff_api::Axis::new(v as i8);
                            let (right, forward) = (axis(right), axis(forward));
                            PlayerCommand::Move { right, forward, turn: 0, jump: false, sprint: true }
                        }
                        5 | -14..-9 => PlayerCommand::Mine { deposit: ore.0 },
                        6..12 => PlayerCommand::CraftByHand { recipe, times: 1 + near(2).unsigned_abs() as u16 },
                        12 => PlayerCommand::StopCrafting {},
                        13 if near(9) == 0 => {
                            let command = ff_api::ServerCommand::Leave { player };
                            game.carry_out(&Entry::Server { command }).unwrap();
                            news.doings.left(player);
                            guests.remove(name);
                            heard_of.remove(&player);
                            continue;
                        }
                        _ => continue,
                    };
                    let done = game.world.apply(&Command::Player { player, command: command.clone() });
                    if done.is_ok() {
                        news.doings.did(player, &command, game.world.step());
                    }
                }
                game.world.advance();
                let events = game.world.take_events_with_audience();
                news.doings.heard(&events, game.world.step());
                for (to, event) in &events {
                    match (to, event) {
                        (ff_api::Audience::Player { player }, Event::Crafted { .. }) => {
                            crafted += 1;
                            busy.push(*player);
                        }
                        (ff_api::Audience::Player { player }, Event::GotItems { item, .. }) if *item != nail => {
                            gathered += 1;
                            busy.push(*player);
                        }
                        _ => {}
                    }
                }
                news.events.extend(events);
            }
            // Both take longer than a tick. So whoever has finished one was seen at it in the
            // last tick.
            for player in busy {
                assert_ne!(news.doings.of(player).doing, Doing::Idle {}, "tick {tick}: {player:?} was at work");
            }
            news.doings.tick(&game.world);
            let bodies: BTreeSet<PlayerId> = game.world.bodies().map(|(id, _)| id).collect();
            away += names.len() - bodies.len();
            most = most.max(game.world.building().all().count());
            for (guest, known, told) in guests.values_mut() {
                let before = known.clone();
                let mut in_sight = BTreeSet::from([guest.player]);
                let me = game.world.players().get(guest.player).unwrap();
                let near = game.world.bodies().filter(|(_, p)| guest.sees(&game.world, me, p.team, p.pos, 0));
                in_sight.extend(near.map(|(id, _)| id));
                let news_of_bodies = heard_of.entry(guest.player).or_default();
                news_of_bodies.retain(|p, _| in_sight.contains(p));
                for message in guest.tell(&game, &mut news, true) {
                    match message {
                        ServerMessage::Buildings { placed, removed } => {
                            removed.iter().for_each(|e| assert!(known.remove(e)));
                            known.extend(placed.iter().map(|p| p.entity));
                        }
                        ServerMessage::Doing { step, list } => {
                            assert!(ServerMessage::Doing { step, list: list.clone() }.encode().is_ok());
                            assert_eq!(step, game.world.step());
                            for n in list {
                                assert!(n.at.is_none_or(|e| known.contains(&e) || before.contains(&e)), "{n:?}");
                                hidden += usize::from(n.at.is_none() && news.doings.of(n.player).at.is_some());
                                assert_ne!(told.insert(n.player, n), Some(n), "told twice");
                            }
                        }
                        ServerMessage::Bodies { list, .. } => {
                            for b in list {
                                assert!(in_sight.contains(&b.player), "told of somebody out of sight");
                                news_of_bodies.insert(b.player, (tick, b.pos, b.turn));
                            }
                        }
                        _ => {}
                    }
                }
                // Whatever isn't told of a body is as it was told the last time, and that is not long ago.
                for (id, p) in game.world.bodies().filter(|(id, _)| in_sight.contains(id) && *id != guest.player) {
                    let (when, pos, turn) = news_of_bodies[&id];
                    assert_eq!((pos, turn), (p.pos, p.input.turn), "{id:?}");
                    assert!(tick - when < BODY_AGAIN_TICKS);
                }
                // Whoever goes out of sight is forgotten, here as in the client.
                told.retain(|p, _| in_sight.contains(p));
                assert!(told.keys().eq(&in_sight) && in_sight.is_subset(&bodies));
                assert!(guest.doings.keys().eq(&in_sight));
                for (player, n) in told {
                    let is = news.doings.of(*player);
                    assert_eq!(BodyNews { at: None, ..*n }, BodyNews { at: None, ..is });
                    assert!(n.at == is.at || n.at.is_none());
                }
            }
            news.forget();
        }
        println!("{crafted} made, {gathered} got, {hidden} hidden, {away} away, {most} built, {}", guests.len());
        assert!(crafted > 500 && gathered > 50 && away > 100, "{crafted} made, {gathered} got, {away} away");
    }

    #[test]
    fn parts_wait_for_a_slow_line() {
        let parts = ServerMessage::site_snapshot(SiteId(1), 1, &[7; 100_000]).unwrap();
        let mut m = Mirrored { parts: parts.clone().into(), since: 0 };
        assert!((0..100).all(|tick| m.next_part(tick, false).is_none()));
        let sent: Vec<_> = (0..100).filter_map(|tick| Some((tick, m.next_part(tick, true)?))).collect();
        assert!(sent.iter().map(|(_, part)| part).eq(&parts));
        assert!(sent.windows(2).all(|two| two[1].0 - two[0].0 == PART_EVERY_TICKS));
    }
}
