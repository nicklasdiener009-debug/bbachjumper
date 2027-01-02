//! The C interface. `include/ff_client.h` says what each part means; the structs here must
//! have the same fields in the same order (`tests/c_face.rs` compares them).
//!
//! The only place with unsafe code. Callers promise what the header says about pointers.
#![allow(unsafe_code)]

use crate::apprentices::APPRENTICES;
use crate::camera::Behind;
use crate::catalogue::{Catalogue, FfCatalogue};
use crate::feel::{Feel, Now};
use crate::grip::{camera, eyes, FfCamera, FfEyes, FfFingers, FfHands, Hands};
pub use crate::land::FfOre;
use crate::land::{FfLand, FfTile, Land, Tile};
use crate::layout::c_structs;
use crate::swords::Swords;
pub use crate::swords::{FfBlow, FfFights, FfSpell, FfSword};
use crate::texts::{text, Lists};
use crate::{
    Choice, Client, Delivery, Ghost, Me, Moving, Near, NearBelt, NearGood, NearMachine, NearPipe, NearStore, Note,
    Offer, Part, Run, Shape, Sight, SizeSeen, State, SwordDoing, Unread,
};
use ff_animals::carts;
use ff_api::{
    Axis, BuildKind, DepositId, EntityId, Event, Filter, Ground, Guild, Marked, PlayerCommand, PlayerId, PortRef,
    QuarterTurn, RaidSide, Refusal, RouteStop, SignedOn, SpiderEnd, Stack, TeamId,
};
use ff_base::{Pos, Wire};
use ff_content::{ClockId, Content, ItemId, MachineId, RecipeId, StructureId, TransportId, UnlockId};
use ff_terrain::Map;
use std::ffi::{c_char, CStr, CString};
use std::mem::{offset_of, MaybeUninit};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::{null, null_mut};
use std::sync::Arc;

pub const VERSION: u32 = 8;
const BAD_CALL: i32 = -1;
/// `FF_TURNS_BACK` and `FF_REMOVER`.
pub(crate) const TURNS_BACK: i32 = 100;
pub(crate) const REMOVER: u32 = 100;
pub(crate) const COPIER: u32 = 101;
pub(crate) const SECTION: u32 = 102;
/// More points than any line may have.
const MOST_VIA: usize = 1024;
const MOST_ITEMS: usize = 1024;

/// Ticks of the simulation in one second.
const TICKS_PER_SECOND: f32 = (ff_base::STEPS_PER_SECOND / ff_base::STEPS_PER_TICK) as f32;

c_structs! {
    LAYOUT

    /// One skin of a Hedgeweaver, without its arrays.
    pub struct FfSkin {
        pub loom: u32,
        pub change: u32,
        pub low_x: i32,
        pub low_z: i32,
        pub rows: i32,
        pub columns: i32,
        pub part: i32,
    }

    pub struct FfRoundMap {
        pub data: *const u8,
        pub size: usize,
    }

    pub struct FfOpen {
        pub size: u32,
        pub team: u32,
        pub address: *const c_char,
        pub name: *const c_char,
        pub token: *const c_char,
        pub map: *const u8,
        pub map_size: usize,
        pub code: *const c_char,
        pub round_map: *const u8,
        pub round_map_size: usize,
        pub round_maps: *const FfRoundMap,
        pub round_map_count: usize,
    }

    #[derive(Clone, Copy, Default)]
    pub struct FfPos {
        pub x: i32,
        pub y: i32,
        pub z: i32,
    }

    #[derive(Clone, Copy, Default)]
    pub struct FfPoint {
        pub x: f64,
        pub y: f64,
        pub z: f64,
    }

    #[derive(Clone, Copy, Default)]
    pub struct FfPort {
        pub entity: u32,
        pub port: u32,
    }

    #[derive(Clone, Copy)]
    pub struct FfStack {
        pub item: i32,
        pub amount: u32,
    }

    pub struct FfStop {
        pub yard: u32,
        pub load: u32,
        pub only: i32,
        pub reserved: u32,
        pub via: *const FfPos,
        pub via_count: usize,
    }

    pub struct FfSettlement {
        pub x: i32,
        pub z: i32,
        pub town: u32,
    }

    pub struct FfVehicle {
        pub entity: u32,
        pub team: u32,
        pub id: i32,
        pub heading: u32,
        pub speed: f32,
        pub health: u32,
        pub down: u32,
        pub rider_away: u32,
        pub rider: i64,
        pub feet: FfPoint,
        pub pos: FfPos,
        /// 1 for a foal, drawn small.
        pub young: u32,
        pub hound: u32,
        pub wound: u32,
        pub growls: u32,
        pub minder: i64,
    }

    pub struct FfAnimal {
        pub id: u32,
        /// 0 a deer, 1 a boar, 2 a hare.
        pub kind: u32,
        pub feet: FfPoint,
        pub heading: u32,
        pub fleeing: u32,
    }

    #[derive(Clone, Copy, Default)]
    pub struct FfTool {
        pub player: u32,
        pub head: u8,
        pub metal: u8,
        pub haft: u8,
        pub binding: u8,
    }

    pub struct FfSpider {
        pub spider: u32,
        pub team: u32,
        pub turn: u32,
        /// 1: it has stopped for good.
        pub lies: u32,
        pub feet: FfPoint,
    }

    pub struct FfCart {
        pub entity: u32,
        pub team: u32,
        pub id: i32,
        pub heading: u32,
        pub speed: f32,
        pub waits: u32,
        pub route: u32,
        pub stop: u32,
        pub feet: FfPoint,
    }

    pub struct FfFind {
        pub number: u32,
        pub kind: u32,
        pub pos: FfPos,
        pub falls_in: f32,
        pub gone_in: f32,
        pub percent: u32,
        pub holder: u32,
        pub opened: u32,
        pub left: u32,
    }

    pub struct FfCall {
        pub number: u32,
        pub kind: u32,
        pub pos: FfPos,
        pub begins_in: f32,
        pub ends_in: f32,
        pub given: u32,
        pub answered: u32,
        pub left: u32,
    }

    pub struct FfRoute {
        pub entity: u32,
        pub reserved: u32,
        pub stops: *const FfStop,
        pub stop_count: usize,
    }

    pub struct FfParcel {
        pub entity: u32,
        pub pos: FfPos,
        pub items: *const FfStack,
        pub item_count: usize,
    }

    pub struct FfWish {
        pub size: u32,
        pub what: u32,
        pub right: i32,
        pub forward: i32,
        pub turn: u32,
        pub jump: u32,
        pub sprint: u32,
        pub on: u32,
        pub entity: u32,
        pub list: u32,
        pub id: i32,
        pub amount: u32,
        pub pos: FfPos,
        pub from: FfPort,
        pub to: FfPort,
        pub via: *const FfPos,
        pub via_count: usize,
        pub item: i32,
        pub stops: *const FfStop,
        pub stop_count: usize,
        pub items: *const i32,
        pub item_count: usize,
        pub yaw: f32,
        pub pitch: f32,
        pub reach: i32,
        pub buttons: u32,
    }

    pub struct FfMe {
        pub player: i64,
        pub feet: FfPoint,
        pub speed: FfPoint,
        pub pos: FfPos,
        pub turn: u32,
        pub on_ground: u32,
        pub look_up: f32,
        pub doing: u32,
        pub doing_since: u64,
        pub at: u32,
        pub in_hand: i32,
        pub worn: [i32; 7],
        pub look: u32,
        pub arm_at: FfPos,
        pub arm_carries: i32,
        pub plates: u8,
        pub arm: u8,
        pub arm_does: u8,
        pub arm_reserved: u8,
        pub body: f32,
        pub body_before: f32,
        pub body_changed: u64,
    }

    pub struct FfBody {
        pub player: u32,
        pub turn: u32,
        pub moving: u32,
        pub team: u32,
        pub feet: FfPoint,
        pub look_up: f32,
        pub doing: u32,
        pub doing_since: u64,
        pub at: u32,
        pub in_hand: i32,
        pub worn: [i32; 7],
        pub look: u32,
        pub arm_at: FfPos,
        pub arm_carries: i32,
        pub plates: u8,
        pub arm: u8,
        pub arm_does: u8,
        pub arm_reserved: u8,
        pub body: f32,
        pub body_before: f32,
        pub body_changed: u64,
    }

    pub struct FfBuilt {
        pub entity: u32,
        pub team: u32,
        pub list: u32,
        pub id: i32,
        pub turn: u32,
        pub pos: FfPos,
        pub from: FfPort,
        pub to: FfPort,
        pub points: *const FfPos,
        pub point_count: usize,
    }

    pub struct FfNote {
        pub what: u32,
        pub number: u32,
        pub why: i32,
        pub player: u32,
        pub entity: u32,
        pub item: i32,
        pub amount: u32,
        pub reserved: u32,
        pub text: *const c_char,
    }

    pub struct FfFrame {
        pub size: u32,
        pub state: i32,
        pub ended: *const c_char,
        pub me: FfMe,
        pub bodies: *const FfBody,
        pub body_count: usize,
        pub built: *const FfBuilt,
        pub built_count: usize,
        pub gone: *const u32,
        pub gone_count: usize,
        pub notes: *const FfNote,
        pub note_count: usize,
        pub slots: *const FfStack,
        pub slot_count: usize,
        pub tick: u64,
        pub tick_part: f32,
        pub reserved: u32,
        pub team: *const FfTeam,
        pub vehicles: *const FfVehicle,
        pub vehicle_count: usize,
        pub riding: u32,
        pub moving: u32,
        pub carts: *const FfCart,
        pub cart_count: usize,
        pub routes: *const FfRoute,
        pub route_count: usize,
        pub doors: *const FfDoor,
        pub door_count: usize,
        pub end: u32,
        pub came_in: u32,
        pub next_try: f32,
        pub reserved3: u32,
        pub fights: *const FfFights,
        pub parcels: *const FfParcel,
        pub parcel_count: usize,
        pub land: u32,
        pub destination: u32,
        pub finds: *const FfFind,
        pub find_count: usize,
        /// The game in the wild that is near.
        pub animals: *const FfAnimal,
        pub animal_count: usize,
        pub calls: *const FfCall,
        pub call_count: usize,
        pub spiders: *const FfSpider,
        pub spider_count: usize,
        /// 1: the player steers a clockwork spider, and `me` is where it is.
        pub steers: u32,
        /// See `Client::waits_in_hand`.
        pub waits_in_hand: u32,
        /// What the tools that the others hold are put together from, and the own one.
        pub tools: *const FfTool,
        pub tool_count: usize,
        pub own_tool: FfTool,
        pub scale: u32,
    }

    pub struct FfDoor {
        pub entity: u32,
        pub shut: u32,
    }

    pub struct FfDelivery {
        pub item: i32,
        pub all: u32,
        pub missing: u32,
    }

    pub struct FfBegun {
        pub unlock: i32,
        pub reserved: u32,
        pub missing: *const FfStack,
        pub missing_count: usize,
    }

    pub struct FfOffer {
        pub item: i32,
        pub left: u32,
        pub price: u64,
    }

    pub struct FfTeam {
        pub size: u32,
        pub team: u32,
        pub stage: i32,
        pub finished: u32,
        pub coins: u64,
        pub delivery: *const FfDelivery,
        pub delivery_count: usize,
        pub begun: *const FfBegun,
        pub begun_count: usize,
        pub offers: *const FfOffer,
        pub offer_count: usize,
        pub join_code: *const c_char,
    }

    pub struct FfLook {
        pub size: u32,
        pub hit: u32,
        pub entity: u32,
        pub ore: i32,
        pub point: FfPoint,
        pub distance: f64,
        pub ghost: u32,
        pub list: u32,
        pub id: i32,
        pub turn: u32,
        pub pos: FfPos,
        pub extent: FfPos,
        pub points: *const FfPos,
        pub point_count: usize,
        pub from: FfPort,
        pub to: FfPort,
        pub ready: u32,
        pub why: i32,
        pub cost: *const FfStack,
        pub cost_count: usize,
        pub marked: *const u32,
        pub marked_count: usize,
        pub pieces: *const FfPiece,
        pub piece_count: usize,
        pub feet: *const FfFoot,
        pub foot_count: usize,
        pub steep: FfPos,
        pub steep_mm: i32,
        pub steep_most_mm: i32,
        pub leans: u32,
        pub leans_at: FfPos,
        pub bend: u32,
        pub bend_at: FfPos,
        pub bend_end: FfPos,
    }

    #[derive(Clone, Copy)]
    pub struct FfFoot {
        pub pos: FfPos,
        pub high_mm: i32,
    }

    pub struct FfPiece {
        pub list: u32,
        pub id: i32,
        pub turn: u32,
        pub reserved: u32,
        pub pos: FfPos,
        pub extent: FfPos,
        pub points: *const FfPos,
        pub point_count: usize,
    }

    pub struct FfMachine {
        pub recipe: i32,
        pub on: u32,
        pub progress: i32,
        pub power: u32,
        pub state: u32,
    }

    pub struct FfOnBelt {
        pub item: i32,
        pub along: f32,
    }

    pub struct FfNear {
        pub size: u32,
        pub waiting: u32,
        pub tick: u64,
        pub tick_part: f32,
        pub reserved: u32,
        pub machines: *const NearMachine,
        pub machine_count: usize,
        pub stores: *const NearStore,
        pub store_count: usize,
        pub belts: *const NearBelt,
        pub belt_count: usize,
        pub goods: *const NearGood,
        pub good_count: usize,
        pub speeds: *const u32,
        pub pipes: *const NearPipe,
        pub pipe_count: usize,
    }

    pub struct FfSettings {
        pub size: u32,
        pub on: u32,
        pub speed: u32,
        pub fastest: u32,
        pub watts: u32,
        pub most_items: u32,
        pub tier: u32,
        pub tiers: u32,
        pub key_part: i32,
        pub part_missing: u32,
        pub exits: *const FfExit,
        pub exit_count: usize,
        pub about: i32,
        pub worked: i32,
        pub supply: u64,
        pub demand: u64,
        pub most: u64,
    }

    pub struct FfExit {
        pub port: u32,
        pub lets: u32,
        pub items: *const i32,
        pub item_count: usize,
    }
}

impl FfFrame {
    /// The lists may have been half made when something went wrong: nobody reads them.
    fn empty(&mut self) {
        (self.bodies, self.body_count) = (null(), 0);
        (self.built, self.built_count) = (null(), 0);
        (self.gone, self.gone_count) = (null(), 0);
        (self.doors, self.door_count) = (null(), 0);
        (self.notes, self.note_count) = (null(), 0);
        (self.slots, self.slot_count) = (null(), 0);
        (self.vehicles, self.vehicle_count) = (null(), 0);
        (self.carts, self.cart_count) = (null(), 0);
        (self.routes, self.route_count) = (null(), 0);
        (self.parcels, self.parcel_count) = (null(), 0);
        (self.finds, self.find_count) = (null(), 0);
        (self.calls, self.call_count) = (null(), 0);
    }
}

/// The handle. Everything a frame points to lives here until the next update.
pub struct FfClient {
    pub client: Client,
    /// What the library around this one keeps with the handle. Goes with it.
    pub guest: Option<Box<dyn std::any::Any>>,
    /// What happened before the engine had the handle: news of its first update.
    early: Vec<Note>,
    frame: FfFrame,
    ended: CString,
    bodies: Vec<FfBody>,
    built: Vec<FfBuilt>,
    /// The ways of all new lines. Moving one of these lists doesn't move its points.
    ways: Vec<Vec<FfPos>>,
    gone: Vec<u32>,
    doors: Vec<FfDoor>,
    swords: Swords,
    feel: Feel,
    notes: Vec<FfNote>,
    /// What happened since the last update, for whoever shares this library and wants more than a note.
    pub events: Vec<Event>,
    /// What was heard, for the subtitles of the menus, until they take it.
    pub captions: Vec<String>,
    texts: Vec<CString>,
    slots: Vec<FfStack>,
    near: Near,
    near_face: FfNear,
    settings: Option<Box<Settings>>,
    team: Team,
    look: Look,
    hands: Hands,
    waits_in_hand: u32,
    tools: Vec<FfTool>,
    eyes: Option<Box<FfEyes>>,
    camera: Option<Box<FfCamera>>,
    /// Made when somebody asks for them.
    catalogue: Option<Catalogue>,
    land: Option<Land>,
    tile: Tile,
    /// The map that was stood on at the last frame: another one after a crossing.
    stood_on: Arc<Map>,
    vehicles: Vec<FfVehicle>,
    animals: Vec<FfAnimal>,
    spiders: Vec<FfSpider>,
    carts: Vec<FfCart>,
    routes: Vec<FfRoute>,
    finds: Vec<FfFind>,
    calls: Vec<FfCall>,
    /// What `routes` point to.
    stops: Vec<Vec<FfStop>>,
    via: Vec<Vec<FfPos>>,
    parcels: Vec<FfParcel>,
    /// What `parcels` point to.
    contents: Vec<Vec<FfStack>>,
    /// Something went wrong inside. The handle can only be closed.
    broken: bool,
}

/// Holds what the frame says about the team.
struct Team {
    learned: Option<u64>,
    delivery: Vec<FfDelivery>,
    missing: Lists<FfStack>,
    begun: Vec<FfBegun>,
    offers: Vec<FfOffer>,
    join_code: CString,
    face: Box<FfTeam>,
}

/// Holds what an `FfLook` points to.
struct Look {
    points: Vec<FfPos>,
    cost: Vec<FfStack>,
    marked: Vec<u32>,
    pieces: Pieces,
    feet: Vec<FfFoot>,
    face: FfLook,
}

/// A list of things to draw as ghosts.
#[derive(Default)]
pub(crate) struct Pieces {
    /// Moving one of these lists doesn't move its points.
    points: Vec<Vec<FfPos>>,
    pub list: Vec<FfPiece>,
}

impl Pieces {
    pub fn new(content: &Content, parts: &[Part], runs: &[Run]) -> Self {
        let mut new = Self::default();
        for part in parts {
            let (list, id) = numbers(&part.kind);
            let extent = ff_hands::size_of(content, &part.kind).unwrap_or_default();
            let (pos, extent) = ((&part.pos).into(), (&extent).into());
            let turn = part.turn.into();
            new.list.push(FfPiece { list, id, turn, reserved: 0, pos, extent, points: null(), point_count: 0 });
        }
        for run in runs {
            let points: Vec<FfPos> = run.points.iter().map(FfPos::from).collect();
            new.list.push(FfPiece {
                list: 4,
                id: run.kind.0.into(),
                turn: 0,
                reserved: 0,
                pos: points.first().copied().unwrap_or_default(),
                extent: FfPos::default(),
                points: points.as_ptr(),
                point_count: points.len(),
            });
            new.points.push(points);
        }
        new
    }
}

impl Default for Team {
    fn default() -> Self {
        let face = FfTeam {
            size: size_of::<FfTeam>() as u32,
            team: 0,
            stage: 0,
            finished: 0,
            coins: 0,
            delivery: null(),
            delivery_count: 0,
            begun: null(),
            begun_count: 0,
            offers: null(),
            offer_count: 0,
            join_code: null(),
        };
        let (missing, begun) = (Lists::default(), vec![]);
        Self {
            learned: None,
            delivery: vec![],
            missing,
            begun,
            offers: vec![],
            join_code: CString::default(),
            face: Box::new(face),
        }
    }
}

impl Team {
    fn fill(&mut self, client: &Client) {
        let learned = Some(client.view.learned);
        if self.learned == learned {
            return;
        }
        self.learned = learned;
        let news = client.progress();
        let delivery = |d: &Delivery| FfDelivery { item: d.item.0.into(), all: d.all, missing: d.missing };
        self.delivery = news.delivery.iter().map(delivery).collect();
        self.missing = Lists::default();
        self.begun.clear();
        for (unlock, missing) in &news.begun {
            let (missing, missing_count) = self.missing.keep(missing.iter().map(amount));
            self.begun.push(FfBegun { unlock: unlock.0.into(), reserved: 0, missing, missing_count });
        }
        let offer = |o: &Offer| FfOffer { item: o.item.0.into(), left: o.left, price: o.price };
        self.offers = news.offers.iter().map(offer).collect();
        self.join_code = text(client.join_code().unwrap_or_default());
        *self.face = FfTeam {
            team: client.view.team.0.into(),
            stage: news.stage.0.into(),
            finished: news.finished.into(),
            coins: news.coins,
            delivery: self.delivery.as_ptr(),
            delivery_count: self.delivery.len(),
            begun: self.begun.as_ptr(),
            begun_count: self.begun.len(),
            offers: self.offers.as_ptr(),
            offer_count: self.offers.len(),
            join_code: client.join_code().map_or(null(), |_| self.join_code.as_ptr()),
            ..*self.face
        };
    }
}

impl Default for Look {
    fn default() -> Self {
        let face = FfLook {
            size: size_of::<FfLook>() as u32,
            hit: 0,
            entity: 0,
            ore: -1,
            point: FfPoint::default(),
            distance: 0.0,
            ghost: 0,
            list: 0,
            id: -1,
            turn: 0,
            pos: FfPos::default(),
            extent: FfPos::default(),
            points: null(),
            point_count: 0,
            from: FfPort::default(),
            to: FfPort::default(),
            ready: 0,
            why: 0,
            cost: null(),
            cost_count: 0,
            marked: null(),
            marked_count: 0,
            pieces: null(),
            piece_count: 0,
            feet: null(),
            foot_count: 0,
            steep: FfPos::default(),
            steep_mm: 0,
            steep_most_mm: 0,
            leans: 0,
            leans_at: FfPos::default(),
            bend: 0,
            bend_at: FfPos::default(),
            bend_end: FfPos::default(),
        };
        Self { points: vec![], cost: vec![], marked: vec![], pieces: Pieces::default(), feet: vec![], face }
    }
}

impl Look {
    fn new(client: &Client, sight: &Sight) -> Self {
        let content = client.content();
        let mut new = Self::default();
        let f = &mut new.face;
        if let Some(hit) = &sight.hit {
            (f.hit, f.point, f.distance) = (1, metres(hit.point), hit.distance / 1000.0);
            f.entity = hit.entity.map_or(0, |e| e.0);
        }
        f.ore = sight.ore.map_or(-1, |o| o.0.into());
        let Some(plan) = &sight.ghost else { return new };
        match &plan.ghost {
            Ghost::Block { kind, places, turn, size } => {
                (f.list, f.id) = numbers(kind);
                (f.ghost, f.turn, f.extent) = (1, (*turn).into(), size.into());
                f.pos = places.first().map_or(FfPos::default(), FfPos::from);
                new.points = places.iter().map(FfPos::from).collect();
                if matches!(plan.allowed, Err(ff_api::Refusal::Blocked {})) {
                    new.marked = client.in_the_way(kind, places, *turn, *size).iter().map(|e| e.0).collect();
                }
            }
            Ghost::Line { kind, points, from, to } => {
                (f.ghost, f.list, f.id) = (2, 4, kind.0.into());
                let end = |s: &Option<ff_hands::Socket>| s.map_or(FfPort::default(), |s| port(&s.port));
                (f.from, f.to) = (end(from), end(to));
                new.points = points.iter().map(FfPos::from).collect();
            }
            Ghost::Mark { entities, area } => {
                f.ghost = 3;
                new.marked = entities.iter().map(|e| e.0).collect();
                new.points = area.iter().flatten().map(FfPos::from).collect();
            }
            Ghost::Section { section, pos, turn } => {
                (f.ghost, f.list, f.turn, f.pos) = (4, SECTION, (*turn).into(), pos.into());
                new.pieces = Pieces::new(content, &section.parts, &section.runs);
                new.marked = plan.goes.iter().map(|e| e.0).collect();
            }
        }
        f.ready = plan.ready.into();
        f.why = match &plan.allowed {
            _ if plan.turns_back => TURNS_BACK,
            Ok(()) => 0,
            Err(why) => code(why),
        };
        if let Some((at, end)) = &plan.bend {
            (f.bend, f.bend_at) = (1 + u32::from(end.is_some()), at.into());
            f.bend_end = end.map_or_else(FfPos::default, |end| (&end).into());
        }
        new.cost = plan.cost.iter().map(amount).collect();
        let (feet, steep) = client.footing(plan);
        new.feet = feet.iter().map(|foot| FfFoot { pos: (&foot.at).into(), high_mm: foot.high_mm }).collect();
        if let Some(s) = steep {
            (f.steep, f.steep_mm, f.steep_most_mm) = ((&s.at).into(), s.rises_mm, s.most_mm);
        }
        (f.feet, f.foot_count) = (new.feet.as_ptr(), new.feet.len());
        (f.leans, f.leans_at) = match client.leaning(plan) {
            Some(crate::trees::Leans::Through(at)) => (1, (&at).into()),
            Some(crate::trees::Leans::Beside(at)) => (2, (&at).into()),
            None => (0, FfPos::default()),
        };
        (f.points, f.point_count) = (new.points.as_ptr(), new.points.len());
        (f.cost, f.cost_count) = (new.cost.as_ptr(), new.cost.len());
        (f.marked, f.marked_count) = (new.marked.as_ptr(), new.marked.len());
        (f.pieces, f.piece_count) = (new.pieces.list.as_ptr(), new.pieces.list.len());
        new
    }
}

/// Does the work for a handle. No panic ever gets across the border: the handle is then
/// marked as broken and answers `bad` from there on.
///
/// # Safety
/// `client` comes from `ff_open`, isn't closed and not in use, or is null.
pub unsafe fn with<T: Copy>(client: *mut FfClient, bad: T, work: impl FnOnce(&mut FfClient) -> T) -> T {
    // SAFETY: the caller passes a handle from `ff_open` that isn't closed or in use, or null.
    let Some(c) = (unsafe { client.as_mut() }) else { return bad };
    if c.broken {
        return bad;
    }
    catch_unwind(AssertUnwindSafe(|| work(c))).unwrap_or_else(|_| {
        c.broken = true;
        c.frame.state = 2;
        c.ended = text("a mistake inside the client core");
        c.frame.ended = c.ended.as_ptr();
        c.frame.empty();
        *c.team.face = *Team::default().face;
        bad
    })
}

/// Copies as much as fits, and always ends with a zero.
///
/// # Safety
/// There are `size` bytes at `to`, or it is null.
#[doc(hidden)]
pub unsafe fn write_text(s: &str, to: *mut c_char, size: usize) {
    if to.is_null() || size == 0 {
        return;
    }
    let mut end = s.len().min(size - 1);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    // SAFETY: the caller has `size` bytes at `to`; `end` is less.
    unsafe {
        std::ptr::copy_nonoverlapping(s.as_ptr().cast(), to, end);
        *to.add(end) = 0;
    }
}

/// Reads a struct that begins with its size. A shorter one comes from an engine built with
/// an older header: what it doesn't have is 0. `least` is its size in the first version.
pub unsafe fn read_sized<T>(from: *const T, least: usize) -> Option<T> {
    // SAFETY: the caller passes a struct whose first field says how large it is, or null.
    let size = unsafe { from.cast::<u32>().as_ref() }.map(|size| *size as usize)?;
    if !(least..=size_of::<T>()).contains(&size) {
        return None;
    }
    let mut out = MaybeUninit::<T>::zeroed();
    // SAFETY: `size` bytes are there on both sides. The structs hold only numbers and
    // pointers, for which 0 is valid.
    unsafe {
        std::ptr::copy_nonoverlapping(from.cast::<u8>(), out.as_mut_ptr().cast(), size);
        Some(out.assume_init())
    }
}

pub unsafe fn read_text<'a>(from: *const c_char) -> Option<&'a str> {
    // SAFETY: the caller passes a text that ends with a zero, or null.
    (!from.is_null()).then(|| unsafe { CStr::from_ptr(from) })?.to_str().ok()
}

/// Copies up to `room` entries.
unsafe fn write_list<T>(list: impl Iterator<Item = T>, to: *mut T, room: usize) -> usize {
    let mut n = 0;
    for entry in list {
        if n < room && !to.is_null() {
            // SAFETY: the caller has room for `room` entries at `to`.
            unsafe { to.add(n).write(entry) };
        }
        n += 1;
    }
    n
}

fn stack(s: &Stack) -> FfStack {
    FfStack { item: s.item.0.into(), amount: s.amount }
}

fn amount((item, amount): &(ItemId, u32)) -> FfStack {
    FfStack { item: item.0.into(), amount: *amount }
}

fn port(p: &PortRef) -> FfPort {
    FfPort { entity: p.entity.0, port: p.port.into() }
}

fn item_or_none(item: Option<ItemId>) -> i32 {
    item.map_or(-1, |i| i.0.into())
}

fn tool(player: u32, make: Option<[u8; 4]>) -> FfTool {
    let [head, metal, haft, binding] = make.unwrap_or_default();
    FfTool { player, head, metal, haft, binding }
}

/// How large a body is beside the land, in this picture and before its last change, and the tick of that.
fn body(client: &Client, size: SizeSeen) -> (f32, f32, u64) {
    let (tick, part) = client.moment();
    let scale = f64::from(client.scale());
    let drawn = size.drawn(tick as f64 + f64::from(part)) / scale;
    (drawn as f32, (f64::from(size.before) / scale) as f32, size.changed)
}

/// `FF_CLIMBING` of the header.
const CLIMBING: u32 = 8;

fn me(client: &Client, me: &Me) -> FfMe {
    let gear = me.player.map_or_else(Default::default, |p| client.view.kit.shown(&client.view.content, p));
    let (body, body_before, body_changed) = body(client, client.size_of(None));
    FfMe {
        body,
        body_before,
        body_changed,
        arm_at: (&gear.arm_at).into(),
        arm_carries: item_or_none(gear.arm_goods),
        plates: gear.plates,
        arm: gear.arm,
        arm_does: gear.arm_does,
        arm_reserved: 0,
        player: me.player.map_or(-1, |p| p.0.into()),
        feet: metres(me.feet),
        speed: metres([me.speed.x.into(), me.speed.y.into(), me.speed.z.into()]),
        pos: (&me.pos).into(),
        turn: me.turn.into(),
        on_ground: me.on_ground.into(),
        look_up: me.look_up,
        doing: client.doing_shown(me.does.doing, me.does.in_hand),
        doing_since: me.does.since,
        at: me.does.at.map_or(0, |e| e.0),
        in_hand: item_or_none(me.does.in_hand),
        worn: me.does.worn.0.map(item_or_none),
        look: me.does.look.packed(),
    }
}

/// `FF_MACHINE` and so on, and the number in that list.
pub(crate) fn numbers(kind: &BuildKind) -> (u32, i32) {
    match kind {
        BuildKind::Machine { id } => (3, id.0.into()),
        BuildKind::Junction { id } | BuildKind::Vehicle { id } => (4, id.0.into()),
        BuildKind::Structure { id } => (5, id.0.into()),
    }
}

impl From<&Pos> for FfPos {
    fn from(p: &Pos) -> Self {
        Self { x: p.x, y: p.y, z: p.z }
    }
}

pub(crate) fn metres(mm: [f64; 3]) -> FfPoint {
    FfPoint { x: mm[0] / 1000.0, y: mm[1] / 1000.0, z: mm[2] / 1000.0 }
}

/// The numbers of the refusals are those of the encoding.
pub(crate) fn code(why: &Refusal) -> i32 {
    why.to_bytes().first().map_or(BAD_CALL, |b| i32::from(*b))
}

unsafe fn command(client: &Client, wish: *const FfWish) -> Option<PlayerCommand> {
    // SAFETY: the caller passes a wish whose first field says how large it is, or null.
    let w = unsafe { read_sized(wish, offset_of!(FfWish, items)) }?;
    let entity = EntityId(w.entity);
    let id = u16::try_from(w.id);
    let item = |id: i32| u16::try_from(id).ok().map(ItemId);
    let at = |p: &FfPos| Pos::new(p.x, p.y, p.z);
    let port = |p: &FfPort| Some(PortRef { entity: EntityId(p.entity), port: p.port.try_into().ok()? });
    let axis = |v: i32| Axis::new(v.clamp(-127, 127) as i8);
    Some(match w.what {
        1 if w.on != 0 && w.jump == 0 => {
            PlayerCommand::Creep { right: axis(w.right), forward: axis(w.forward), turn: w.turn as u16 }
        }
        1 => PlayerCommand::Move {
            right: axis(w.right),
            forward: axis(w.forward),
            turn: w.turn as u16,
            jump: w.jump != 0,
            sprint: w.sprint != 0,
        },
        2 => {
            let id = id.ok()?;
            let kind = match w.list {
                3 => BuildKind::Machine { id: MachineId(id) },
                4 if ff_animals::is_mount(client.content(), TransportId(id)) => {
                    BuildKind::Vehicle { id: TransportId(id) }
                }
                4 => BuildKind::Junction { id: TransportId(id) },
                5 => BuildKind::Structure { id: StructureId(id) },
                _ => return None,
            };
            PlayerCommand::Place { kind, pos: at(&w.pos), turn: QuarterTurn::new((w.turn % 4) as u8) }
        }
        3 => {
            if w.via_count > MOST_VIA || (w.via.is_null() && w.via_count > 0) {
                return None;
            }
            let via = match w.via_count {
                0 => vec![],
                // SAFETY: the caller has `via_count` points at `via`.
                n => unsafe { std::slice::from_raw_parts(w.via, n) }.iter().map(at).collect(),
            };
            PlayerCommand::PlaceLine { kind: TransportId(id.ok()?), from: port(&w.from)?, to: port(&w.to)?, via }
        }
        4 => PlayerCommand::Remove { entity },
        5 if w.id < 0 => PlayerCommand::SetRecipe { entity, recipe: None },
        5 => PlayerCommand::SetRecipe { entity, recipe: Some(RecipeId(id.ok()?)) },
        6 => PlayerCommand::SetSwitch { entity, on: w.on != 0 },
        7 => PlayerCommand::Take { entity, item: item(w.id)?, amount: w.amount },
        8 => PlayerCommand::Put { entity, item: item(w.id)?, amount: w.amount },
        9 => PlayerCommand::Mine { deposit: DepositId(id.ok()?) },
        10 => PlayerCommand::CraftByHand { recipe: RecipeId(id.ok()?), times: w.amount.try_into().ok()? },
        11 => PlayerCommand::GiveForUnlock { unlock: UnlockId(id.ok()?), item: item(w.item)?, amount: w.amount },
        12 => PlayerCommand::GiveForStage { item: item(w.id)?, amount: w.amount },
        42 => PlayerCommand::GiveForClock {
            clock: ClockId(id.ok()?),
            bonus: w.list.try_into().ok()?,
            item: item(w.item)?,
            amount: w.amount,
        },
        43 => PlayerCommand::KeepDrawing { clock: ClockId(id.ok()?), unlock: UnlockId(w.item.try_into().ok()?) },
        13 => PlayerCommand::Sell { market: entity, item: item(w.id)?, amount: w.amount },
        19 => PlayerCommand::UseHomingStone {},
        28 => PlayerCommand::Exit {},
        26 => PlayerCommand::PlacePart { machine: entity, item: item(w.id)? },
        30 => PlayerCommand::Mount { entity },
        31 => PlayerCommand::Dismount {},
        77 => PlayerCommand::CallHorse {},
        100 => PlayerCommand::Heel { hound: entity },
        81 => PlayerCommand::Pocket { item: item(w.id)?, amount: w.amount, out: w.on != 0 },
        82 => PlayerCommand::DropItems { item: item(w.id)?, amount: w.amount },
        86 => PlayerCommand::UseSkill {},
        // of gear only flasks have keys here: `on` 1 lays, 0 throws
        99 => client.flask_command(w.on == 1)?,
        32 => {
            if w.stop_count > carts::MOST_STOPS || (w.stops.is_null() && w.stop_count > 0) {
                return None;
            }
            let mut stops = Vec::new();
            for i in 0..w.stop_count {
                // SAFETY: the caller has `stop_count` stops at `stops`, each with its points.
                let s = unsafe { &*w.stops.add(i) };
                if s.via_count > carts::MOST_VIA || (s.via.is_null() && s.via_count > 0) {
                    return None;
                }
                let via = match s.via_count {
                    0 => vec![],
                    n => unsafe { std::slice::from_raw_parts(s.via, n) }.iter().map(at).collect(),
                };
                let only = if s.only < 0 { None } else { Some(item(s.only)?) };
                // The engine doesn't know of waiting times: those of the old stops stay.
                let old = client.routes().get(&entity).and_then(|r| r.get(i));
                let wait = old.filter(|o| o.yard.0 == s.yard && o.load == (s.load != 0)).and_then(|o| o.wait);
                stops.push(RouteStop { yard: EntityId(s.yard), load: s.load != 0, only, via, wait });
            }
            PlayerCommand::SetRoute { route: (w.entity != 0).then_some(entity), stops }
        }
        33 => PlayerCommand::AssignCart { route: entity, kind: TransportId(id.ok()?) },
        35 => PlayerCommand::Upgrade { entity },
        51 => PlayerCommand::RobCart { cart: entity },
        61 => PlayerCommand::RobStore { store: entity },
        93 => PlayerCommand::DigCellar { floor: entity },
        101 => PlayerCommand::SteerSpider { on: w.on != 0 },
        102 => PlayerCommand::TakeSpider { spider: PlayerId(w.entity) },
        41 => PlayerCommand::Replace { entity, kind: TransportId(id.ok()?) },
        45 => PlayerCommand::Refit { entity, kind: MachineId(id.ok()?) },
        // `id` is the guild, by its number.
        46 => PlayerCommand::ChooseGuild { guild: *Guild::ALL.get(usize::from(id.ok()?).checked_sub(1)?)? },
        14 => PlayerCommand::Buy { market: entity, item: item(w.id)?, amount: w.amount },
        15 => PlayerCommand::StopCrafting {},
        118 => PlayerCommand::StopGathering {},
        120 => PlayerCommand::Grow {},
        54 => PlayerCommand::SetCrest { crest: w.amount.try_into().ok()? },
        16 => PlayerCommand::SetSpeed { entity, speed: w.amount.try_into().ok()? },
        17 => PlayerCommand::ResetPin { entity },
        49 => PlayerCommand::SetRank { entity, rank: w.amount.try_into().ok()? },
        18 => {
            let filter = match w.id {
                1 => Filter::Nothing {},
                2 => Filter::Anything {},
                3 if !w.items.is_null() && w.item_count <= MOST_ITEMS => {
                    // SAFETY: the caller has `item_count` numbers at `items`.
                    let items = unsafe { std::slice::from_raw_parts(w.items, w.item_count) };
                    Filter::Items { items: items.iter().map(|i| item(*i)).collect::<Option<_>>()? }
                }
                4 => Filter::Unnamed {},
                5 => Filter::Overflow {},
                6 => Filter::Share { parts: w.amount.try_into().ok()? },
                _ => return None,
            };
            let PortRef { entity, port } = port(&w.from)?;
            PlayerCommand::SetFilter { entity, port, filter }
        }
        34 => PlayerCommand::SetDoor { entity, shut: w.on != 0 },
        121 => PlayerCommand::PullWeaver { entity, weave: w.on != 0 },
        36 => PlayerCommand::Draw {},
        60 => PlayerCommand::Treat { item: item(w.id)?, part: w.amount.try_into().ok()? },
        92 => PlayerCommand::TreatMate { mate: ff_api::PlayerId(w.id.try_into().ok()?) },
        // `amount` as `FfMe.look`
        58 => PlayerCommand::SetLook { look: ff_api::Look::from_packed(w.amount)? },
        37 => PlayerCommand::Sheathe {},
        38 => {
            // something that is no number becomes 0
            let angle = |degrees: f32| (degrees.clamp(-180.0, 180.0) * 1000.0) as i32;
            PlayerCommand::Fight {
                seen: 0,
                yaw: angle(w.yaw),
                pitch: angle(w.pitch),
                turn: w.turn as u16,
                reach: w.reach.clamp(-1, 1) as i8,
                buttons: (w.buttons & 31) as u8,
                right: axis(w.right),
                forward: axis(w.forward),
            }
        }
        // `id` is the weapon, `items` the armour on head, body and limbs
        44 if !w.items.is_null() && w.item_count == 3 => {
            // SAFETY: the caller has `item_count` numbers at `items`.
            let worn = unsafe { std::slice::from_raw_parts(w.items, w.item_count) };
            let byte = |n: i64| u8::try_from(n).ok();
            let worn = |i: usize| byte(worn[i].into()).map(u32::from);
            PlayerCommand::Equip {
                gear: ff_api::GearCode([byte(w.id.into())?.into(), worn(0)?, worn(1)?, worn(2)?, 0]),
            }
        }
        39 if !w.items.is_null() && w.item_count <= Marked::MOST => {
            // SAFETY: the caller has `item_count` numbers at `items`.
            let marked = unsafe { std::slice::from_raw_parts(w.items, w.item_count) };
            let marked: Vec<EntityId> = marked.iter().map(|e| EntityId(*e as u32)).collect();
            PlayerCommand::RemoveMany { entities: Marked::new(&marked)? }
        }
        _ => return None,
    })
}

/// The tables behind the pointers of `face`.
struct Settings {
    face: FfSettings,
    _exits: Vec<FfExit>,
    _items: Vec<Vec<i32>>,
}

fn named(filter: &Filter) -> Vec<i32> {
    match filter {
        Filter::Items { items } => items.iter().map(|i| i.0.into()).collect(),
        // Not an item: how many of each round.
        Filter::Share { parts } => vec![(*parts).into()],
        _ => vec![],
    }
}

fn near_face(near: &Near) -> FfNear {
    FfNear {
        size: size_of::<FfNear>() as u32,
        waiting: near.waiting,
        tick: near.tick,
        tick_part: near.part,
        reserved: 0,
        machines: near.machines.as_ptr(),
        machine_count: near.machines.len(),
        stores: near.stores.as_ptr(),
        store_count: near.stores.len(),
        belts: near.belts.as_ptr(),
        belt_count: near.belts.len(),
        goods: near.goods.as_ptr(),
        good_count: near.goods.len(),
        speeds: near.speeds.as_ptr(),
        pipes: near.pipes.as_ptr(),
        pipe_count: near.pipes.len(),
    }
}

impl FfClient {
    /// What the keys ask for goes out as the body can follow it.
    fn shape(&mut self, microseconds: u64) {
        let own = self.client.swords().iter().find(|s| Some(s.player) == self.client.player()).map(|s| s.doing);
        let now = Now {
            on_ground: self.client.me().on_ground,
            rides: self.client.view.walker.riding.is_some(),
            winds_up: matches!(own, Some(SwordDoing::WindsUp { .. })),
            steps_aside: matches!(own, Some(SwordDoing::StepsAside {})),
        };
        if let Some(wish) = self.feel.shape(now, microseconds as f64 / 1e6) {
            self.client.send(wish);
        }
    }

    pub fn new(client: Client) -> Self {
        let frame = FfFrame {
            size: size_of::<FfFrame>() as u32,
            state: 0,
            ended: null(),
            me: me(&client, &client.me()),
            bodies: null(),
            body_count: 0,
            built: null(),
            built_count: 0,
            gone: null(),
            gone_count: 0,
            notes: null(),
            note_count: 0,
            slots: null(),
            slot_count: 0,
            tick: 0,
            tick_part: 0.0,
            reserved: 0,
            team: null(),
            vehicles: null(),
            vehicle_count: 0,
            animals: null(),
            animal_count: 0,
            riding: 0,
            moving: 0,
            carts: null(),
            cart_count: 0,
            routes: null(),
            route_count: 0,
            finds: null(),
            find_count: 0,
            calls: null(),
            call_count: 0,
            spiders: null(),
            spider_count: 0,
            steers: 0,
            waits_in_hand: 0,
            tools: null(),
            tool_count: 0,
            own_tool: FfTool::default(),
            scale: client.scale().unsigned_abs(),
            doors: null(),
            door_count: 0,
            end: 0,
            came_in: 0,
            next_try: 0.0,
            reserved3: 0,
            fights: null(),
            parcels: null(),
            parcel_count: 0,
            land: 0,
            destination: client.active_destination(),
        };
        let stood_on = Arc::clone(client.land());
        let mut new = Self {
            client,
            guest: None,
            early: vec![],
            frame,
            ended: CString::default(),
            bodies: vec![],
            built: vec![],
            ways: vec![],
            gone: vec![],
            doors: vec![],
            swords: Swords::default(),
            feel: Feel::default(),
            notes: vec![],
            events: vec![],
            captions: vec![],
            texts: vec![],
            slots: vec![],
            near: Near::default(),
            near_face: near_face(&Near::default()),
            settings: None,
            team: Team::default(),
            look: Look::default(),
            hands: Hands::default(),
            waits_in_hand: 0,
            tools: vec![],
            eyes: None,
            camera: None,
            catalogue: None,
            land: None,
            tile: Tile::default(),
            stood_on,
            vehicles: vec![],
            animals: vec![],
            spiders: vec![],
            carts: vec![],
            routes: vec![],
            finds: vec![],
            calls: vec![],
            stops: vec![],
            via: vec![],
            parcels: vec![],
            contents: vec![],
            broken: false,
        };
        new.fill();
        new
    }

    /// For a client that has run already. What came into sight meanwhile isn't lost: it is told
    /// with the first `ff_update`.
    pub fn running(mut client: Client) -> Self {
        let early = client.notes();
        Self { early, ..Self::new(client) }
    }

    /// Makes the frame anew.
    fn fill(&mut self) {
        self.built.clear();
        self.ways.clear();
        self.gone.clear();
        self.doors.clear();
        self.swords.clear();
        self.swords.touch(self.client.take_touches());
        self.notes.clear();
        self.events.clear();
        self.texts.clear();
        if !Arc::ptr_eq(&self.stood_on, self.client.land()) {
            self.stood_on = Arc::clone(self.client.land());
            (self.land, self.tile) = (None, Tile::default());
            self.frame.land += 1;
            self.frame.destination = self.client.active_destination();
        }
        for note in std::mem::take(&mut self.early).into_iter().chain(self.client.notes()) {
            if let Note::Event(event) = &note {
                self.events.push(event.clone());
            }
            self.note(note);
        }
        let map: &Map = self.client.land();
        let swims =
            |[x, y, z]: [f64; 3]| ff_players::swims(Pos::new(x as i32, y as i32 - 30, z as i32), map.scale(), map);
        let view = &self.client.view;
        let shown = |p| view.kit.shown(&view.content, p);
        let other = |o: &crate::Other| {
            let gear = shown(o.player);
            let moving = u32::from(o.moving.to_bytes().first().copied().unwrap_or(0));
            let (body, body_before, body_changed) = body(&self.client, self.client.size_of(Some(o.player.0)));
            let mut body = FfBody {
                body,
                body_before,
                body_changed,
                arm_at: (&gear.arm_at).into(),
                arm_carries: item_or_none(gear.arm_goods),
                plates: gear.plates,
                arm: gear.arm,
                arm_does: gear.arm_does,
                arm_reserved: 0,
                player: o.player.0,
                turn: o.turn.into(),
                // the header has the numbers
                moving: moving | if swims(o.feet) { 16 } else { 0 },
                team: o.team.0.into(),
                feet: metres(o.feet),
                look_up: o.look_up,
                doing: self.client.doing_shown(o.does.doing, o.does.in_hand),
                doing_since: o.does.since,
                at: o.does.at.map_or(0, |e| e.0),
                in_hand: item_or_none(o.does.in_hand),
                worn: o.does.worn.0.map(item_or_none),
                look: o.does.look.packed(),
            };
            if let Some(on) = self.client.ladder_of(o) {
                (body.doing, body.at) = (CLIMBING, on.0);
            }
            body
        };
        self.bodies = self.client.others().iter().map(other).collect();
        self.bodies.extend(self.client.apprentices_drawn().map(|a| FfBody {
            player: APPRENTICES + a.stand.0,
            // Built, like their stands.
            body: 1.0 / self.client.scale() as f32,
            body_before: 1.0 / self.client.scale() as f32,
            body_changed: 0,
            turn: a.turn.into(),
            moving: 0,
            team: a.team.0.into(),
            feet: metres(a.feet),
            look_up: a.look_up,
            doing: a.doing,
            doing_since: a.since,
            at: 0,
            in_hand: item_or_none(a.holds),
            worn: [-1; 7],
            look: 0,
            arm_at: FfPos::default(),
            arm_carries: -1,
            plates: 0,
            arm: 0,
            arm_does: 0,
            arm_reserved: 0,
        }));
        let empty = FfStack { item: -1, amount: 0 };
        self.slots = self.client.slots().iter().map(|s| s.as_ref().map_or(empty, stack)).collect();
        self.waits_in_hand = self.client.waits_in_hand();
        let view = &self.client.view;
        let held = self.client.others().iter().filter_map(|o| {
            let make = view.kit.make_of(&view.content, o.player, o.does.in_hand?)?;
            Some(tool(o.player.0, Some(make)))
        });
        self.tools = held.collect();

        let vehicle = |v: &crate::Vehicle| FfVehicle {
            entity: v.entity.0,
            team: v.team.0.into(),
            id: v.kind.0.into(),
            heading: v.heading.into(),
            speed: v.speed as f32 / 1000.0,
            health: v.health_pct.into(),
            down: v.down.into(),
            rider_away: v.rider_away.into(),
            rider: v.rider.map_or(-1, |p| p.0.into()),
            feet: metres(v.feet),
            pos: (&v.pos).into(),
            young: v.young.into(),
            hound: v.hound.map_or(0, |h| u32::from(h.order) + 1),
            wound: v.hound.map_or(0, |h| h.wound_pct.into()),
            growls: v.hound.is_some_and(|h| h.growls).into(),
            minder: v.hound.and_then(|h| h.minder).map_or(-1, |p| p.0.into()),
        };
        self.vehicles = self.client.vehicles().iter().map(vehicle).collect();

        let animal = |a: &crate::Animal| FfAnimal {
            id: a.id.into(),
            kind: a.kind.into(),
            feet: metres(a.feet),
            heading: a.heading.into(),
            fleeing: a.fleeing.into(),
        };
        self.animals = self.client.animals().iter().map(animal).collect();
        let spider = |s: &crate::Other| FfSpider {
            spider: s.player.0,
            team: s.team.0.into(),
            turn: s.turn.into(),
            lies: s.moving.has(Moving::LIES).into(),
            feet: metres(s.feet),
        };
        self.spiders = self.client.spiders().iter().map(spider).collect();

        let cart = |c: &crate::Cart| FfCart {
            entity: c.entity.0,
            team: c.team.0.into(),
            id: c.kind.0.into(),
            heading: c.heading.into(),
            speed: c.speed as f32 / 1000.0,
            waits: c.waits.into(),
            route: c.trip.as_ref().map_or(0, |t| t.route.0),
            stop: c.trip.as_ref().map_or(0, |t| t.stop.into()),
            feet: metres(c.feet),
        };
        self.carts = self.client.carts().iter().map(cart).collect();
        let (tick, part) = self.client.moment();
        let own = self.client.team();
        // Seconds from the moment that is drawn.
        let until = |at: u64| ((at.saturating_sub(tick) as f32 - part) / TICKS_PER_SECOND).max(0.0);
        let whose = |team: Option<TeamId>| team.map_or(0, |t| if t == own { 1 } else { 2 });
        let finds = self.client.finds().iter().map(|f| FfFind {
            number: f.number,
            kind: f.kind.into(),
            pos: (&f.pos).into(),
            falls_in: until(f.lands),
            gone_in: if f.opened.is_some() { 0.0 } else { until(f.ends) },
            percent: f.percent.into(),
            holder: whose(f.holder),
            opened: whose(f.opened),
            left: f.left,
        });
        self.finds = finds.collect();
        let calls = self.client.calls().iter().map(|c| FfCall {
            number: c.number,
            kind: c.kind.into(),
            pos: (&c.pos).into(),
            begins_in: until(c.begins),
            ends_in: until(c.ends),
            given: c.given,
            answered: c.answered.into(),
            left: c.left,
        });
        self.calls = calls.collect();
        (self.routes, self.stops, self.via) = (vec![], vec![], vec![]);
        for (entity, stops) in self.client.routes() {
            let mut list = vec![];
            for s in stops {
                // The points stay where they are when the outer list grows.
                let via: Vec<FfPos> = s.via.iter().map(FfPos::from).collect();
                list.push(FfStop {
                    yard: s.yard.0,
                    load: s.load.into(),
                    only: s.only.map_or(-1, |i| i.0.into()),
                    reserved: 0,
                    via: via.as_ptr(),
                    via_count: via.len(),
                });
                self.via.push(via);
            }
            self.routes.push(FfRoute { entity: entity.0, reserved: 0, stops: list.as_ptr(), stop_count: list.len() });
            self.stops.push(list);
        }

        (self.parcels, self.contents) = (vec![], vec![]);
        for (entity, parcel) in self.client.parcels() {
            let items = parcel.items.iter();
            let items: Vec<FfStack> = items.map(|&(item, amount)| stack(&Stack { item, amount })).collect();
            let (entity, pos) = (entity.0, (&parcel.pos).into());
            self.parcels.push(FfParcel { entity, pos, items: items.as_ptr(), item_count: items.len() });
            // The stacks stay where they are when the outer list grows.
            self.contents.push(items);
        }

        self.team.fill(&self.client);
        self.swords.fill(&self.client);
        if let Some(catalogue) = &mut self.catalogue {
            catalogue.refresh(&self.client.view);
        }

        let now = self.client.me();
        let f = &mut self.frame;
        f.me = me(&self.client, &now);
        if let Some(on) = self.client.own_ladder() {
            (f.me.doing, f.me.at) = (CLIMBING, on.0);
        }
        (f.state, f.ended) = match self.client.state() {
            State::Connecting => (0, null()),
            State::Playing => (1, null()),
            State::Ended(why) => {
                self.ended = text(why);
                (2, self.ended.as_ptr())
            }
        };
        f.end = self.client.end().map_or(0, |end| end.number().into());
        f.came_in = self.client.came_in().into();
        f.next_try = self.client.next_try_s().unwrap_or(0.0);
        (f.tick, f.tick_part) = self.client.moment();
        f.team = &*self.team.face;
        f.fights = &*self.swords.face;
        (f.bodies, f.body_count) = (self.bodies.as_ptr(), self.bodies.len());
        (f.built, f.built_count) = (self.built.as_ptr(), self.built.len());
        (f.gone, f.gone_count) = (self.gone.as_ptr(), self.gone.len());
        (f.doors, f.door_count) = (self.doors.as_ptr(), self.doors.len());
        (f.notes, f.note_count) = (self.notes.as_ptr(), self.notes.len());
        (f.slots, f.slot_count) = (self.slots.as_ptr(), self.slots.len());
        (f.vehicles, f.vehicle_count) = (self.vehicles.as_ptr(), self.vehicles.len());
        (f.carts, f.cart_count) = (self.carts.as_ptr(), self.carts.len());
        (f.animals, f.animal_count) = (self.animals.as_ptr(), self.animals.len());
        (f.routes, f.route_count) = (self.routes.as_ptr(), self.routes.len());
        (f.parcels, f.parcel_count) = (self.parcels.as_ptr(), self.parcels.len());
        (f.finds, f.find_count) = (self.finds.as_ptr(), self.finds.len());
        (f.calls, f.call_count) = (self.calls.as_ptr(), self.calls.len());
        (f.spiders, f.spider_count) = (self.spiders.as_ptr(), self.spiders.len());
        f.steers = self.client.steers().into();
        f.waits_in_hand = self.waits_in_hand;
        (f.tools, f.tool_count) = (self.tools.as_ptr(), self.tools.len());
        f.own_tool = tool(0, self.client.own_make_shown());
        f.riding = now.riding.map_or(0, |e| e.0);
        let keys = &self.client.view.walker.input;
        let goes = now.riding.is_none() && (now.speed.x != 0 || now.speed.z != 0);
        let swims = now.riding.is_none()
            && ff_players::swims(now.pos, self.client.view.walker.factor(self.client.land()), &**self.client.land());
        f.moving = [goes, goes && keys.sprint, !now.on_ground, keys.crouch, swims]
            .iter()
            .enumerate()
            .map(|(bit, is)| u32::from(*is) << bit)
            .sum();
    }

    fn note(&mut self, note: Note) {
        let mut new =
            FfNote { what: 0, number: 0, why: 0, player: 0, entity: 0, item: -1, amount: 0, reserved: 0, text: null() };
        match note {
            Note::Built { entity, team, shape } => return self.new_thing(entity, team, &shape),
            Note::Door { entity, shut } => {
                return self.doors.push(FfDoor { entity: entity.0, shut: shut.into() });
            }
            Note::Gone { entity } => {
                self.doors.retain(|d| d.entity != entity.0);
                // Came and went within one update: nobody has to hear of it.
                let before = self.built.len();
                self.built.retain(|b| b.entity != entity.0);
                if self.built.len() == before {
                    self.gone.push(entity.0);
                }
                return;
            }
            Note::Done { number } => (new.what, new.number) = (1, number),
            Note::Refused { number, why } => (new.what, new.number, new.why) = (2, number, code(&why)),
            Note::NotKnown { number } => (new.what, new.number) = (12, number),
            Note::Event(event) if self.swords.note(&event) => return,
            Note::Event(event) => match event {
                Event::Joined { player, name, .. } => {
                    self.texts.push(text(&name));
                    let name = self.texts.last().map_or(null(), |t| t.as_ptr());
                    (new.what, new.player, new.text) = (3, player.0, name);
                }
                Event::Left { player } => (new.what, new.player) = (4, player.0),
                Event::Placed { entity, by, .. } => (new.what, new.entity, new.player) = (5, entity.0, by.0),
                Event::Removed { entity, by, .. } => (new.what, new.entity, new.player) = (6, entity.0, by.0),
                Event::GotItems { item, amount } => (new.what, new.item, new.amount) = (7, item.0.into(), amount),
                Event::Crafted { item, amount } => (new.what, new.item, new.amount) = (8, item.0.into(), amount),
                Event::Unlocked { unlock } => (new.what, new.item) = (9, unlock.0.into()),
                Event::StageReached { stage } => (new.what, new.item) = (10, stage.0.into()),
                Event::Finished {} => new.what = 11,
                // The contract itself is in the team's news.
                Event::OrderNews { .. } => return,
                // So is what a fire or a stake at a vein says.
                Event::Vein { .. } => return,
                // The screens and news tell of dams.
                Event::Dam { .. } => return,
                Event::Apprentice { .. } => return,
                // And what is heard while something is being raised.
                Event::Raised { .. } | Event::Heard { .. } => return,
                // The picture shows what a hound does.
                Event::Hound { .. } => return,
                // The menus say it.
                Event::WeaverGaveUp { .. } => return,
                // The menus show the trade and say what became of it.
                Event::Deal { .. } => return,
                Event::ClockChanged { clock } => (new.what, new.item) = (13, clock.0.into()),
                // It is in `doors`, for everybody who sees it.
                Event::DoorMoved { .. } => return,
                // The screens show who has joined what.
                Event::GuildChosen { .. } | Event::SideChosen { .. } | Event::WorkMade { .. } => return,
                Event::HandLent { by, entity, percent, seconds } => {
                    (new.what, new.player, new.entity) = (137, by.0, entity.0);
                    (new.amount, new.number) = (percent.into(), seconds.into());
                }
                // The map draws it, and the news tell it.
                Event::Listened { .. } => return,
                // The news tells it, and `Client::progress` how far each has grown.
                Event::SkillGrew { .. } => return,
                // `Client::progress` has it.
                Event::AimSet { .. } => return,
                Event::VeinFound { player, ore, lode, .. } => {
                    (new.what, new.player, new.item) = (140, player.0, ore.0.into());
                    new.amount = lode.into();
                }
                // They are in `fights`.
                // Engines learn about fights together with the fighters.
                Event::Struck { .. }
                | Event::Blocked { .. }
                | Event::Clashed { .. }
                | Event::Fell { .. }
                | Event::GotUp { .. }
                | Event::NewBreath { .. }
                | Event::Loosed { .. }
                | Event::ArrowStopped { .. }
                | Event::Chanting { .. }
                | Event::SpellAimed { .. }
                | Event::SpellBurst { .. }
                | Event::SpellBroken { .. } => return,
                // Heard, and seen by `Client::fallen` and `Client::rockfalls`.
                Event::Noticed { .. } | Event::Felled { .. } | Event::Falls { .. } | Event::GrassFire { .. } => return,
                Event::Coaxed { .. } | Event::HourTurned { .. } => return,
                // The news tells of food and water.
                Event::Served { .. } | Event::Needy { .. } => return,
                Event::Danger { level, hunted } => (new.what, new.amount, new.item) = (87, level.into(), hunted.into()),
                // The screens show it.
                Event::BroughtHome { .. }
                | Event::WagonsSetOut {}
                | Event::FloodRises { .. }
                | Event::WhileAway { .. }
                | Event::Contest { .. }
                | Event::ContestWon { .. } => return,
                Event::Ranked { branch, rank } => (new.what, new.amount, new.item) = (101, rank.into(), branch.into()),
                Event::SkillUsed { by, skill, rest, .. } => {
                    (new.what, new.player, new.item, new.amount) = (107, by.0, skill.into(), rest.into())
                }
                // It is in `Kit::signs`.
                Event::Gear { .. } => return,
                Event::TripOver { out } => (new.what, new.amount) = (70, out.into()),
                // Raid news, numbered as the events are.
                Event::SignedUp { hour, agreed, needed } => {
                    (new.what, new.item, new.amount, new.number) = (20, hour as i32, agreed.into(), needed.into())
                }
                Event::SignUpClosed { hour, enough } => {
                    (new.what, new.item, new.amount) = (21, hour as i32, enough.into())
                }
                Event::NoRaid { hour } => (new.what, new.item) = (22, hour as i32),
                Event::RaidStarted { side, .. } => {
                    (new.what, new.amount) = (23, matches!(side, RaidSide::Raided {}).into())
                }
                Event::RaidEnded { counted, .. } => (new.what, new.amount) = (24, counted.into()),
                Event::WallAttacked { structure } => (new.what, new.entity) = (25, structure.0),
                Event::WallBroken { structure } => (new.what, new.entity) = (26, structure.0),
                Event::PartStolen { machine, item } => {
                    (new.what, new.entity, new.item) = (27, machine.0, item.0.into())
                }
                Event::PartDropped { .. } => new.what = 28,
                Event::PartBack { machine } => (new.what, new.entity) = (29, machine.0),
                Event::PartLost { machine, item } => (new.what, new.entity, new.item) = (30, machine.0, item.0.into()),
                Event::AlarmRang { tool, raiders, .. } => {
                    (new.what, new.entity, new.amount) = (31, tool.0, raiders.map_or(0, u32::from))
                }
                Event::WallStands { structure } => (new.what, new.entity) = (44, structure.0),
                Event::InSack { item, amount, .. } => (new.what, new.item, new.amount) = (45, item.0.into(), amount),
                Event::ToolBeaten { tool } => (new.what, new.entity) = (59, tool.0),
                Event::WasFalse { machine } => (new.what, new.entity) = (60, machine.0),
                Event::WasReal { machine } => (new.what, new.entity) = (61, machine.0),
                Event::FloorTried { floor, hollow } => {
                    (new.what, new.entity, new.amount) = (113, floor.0, hollow.into())
                }
                Event::GuardRises { post } => (new.what, new.entity) = (114, post.0),
                Event::SignSeen { item, amount, on } => {
                    (new.what, new.item, new.amount) = (120, item.0.into(), amount);
                    if let SignedOn::Thing { entity } = on {
                        new.entity = entity.0;
                    }
                }
                Event::SignBack { item, amount } => (new.what, new.item, new.amount) = (121, item.0.into(), amount),
                Event::SignSold { item, amount, .. } => {
                    (new.what, new.item, new.amount) = (124, item.0.into(), amount);
                }
                Event::SpiderStopped { spider, team, why, .. } => {
                    let why = match why {
                        SpiderEnd::Caught { .. } => 1,
                        SpiderEnd::Trapped {} => 2,
                        SpiderEnd::Crushed {} => 3,
                        SpiderEnd::Drowned {} => 4,
                        SpiderEnd::Spent {} => 5,
                        SpiderEnd::Far {} => 6,
                        SpiderEnd::Hurt {} => 7,
                    };
                    let own = team == self.client.team();
                    (new.what, new.player, new.number, new.amount) = (122, spider.0, why, own.into());
                }
                Event::SpiderApart { by, team, learned } => {
                    let own = team == self.client.team();
                    (new.what, new.player, new.amount) = (123, by.0, own.into());
                    new.item = learned.map_or(-1, |u| u.0.into());
                }
                Event::HomingBegun { ticks } => {
                    (new.what, new.amount) = (74, u64::from(ticks).div_ceil(ff_base::TICKS_PER_SECOND) as u32);
                }
                Event::HomingBroken {} => new.what = 75,
                Event::CameHome {} => new.what = 76,
                Event::HorseDown { entity, thrown } => {
                    (new.what, new.entity, new.amount) = (40, entity.0, thrown.is_some().into());
                    new.player = thrown.map_or(0, |p| p.0);
                }
                Event::HorseUp { entity } => (new.what, new.entity) = (41, entity.0),
                Event::Foaled { entity } => (new.what, new.entity) = (106, entity.0),
                Event::RouteSet { route, by } => (new.what, new.entity, new.player) = (42, route.0, by.0),
                Event::RouteGone { route, by } => (new.what, new.entity, new.player) = (43, route.0, by.0),
                Event::CartRobbed { cart, .. } => (new.what, new.entity) = (73, cart.0),
                Event::FindForetold { kind, .. } => (new.what, new.item) = (64, kind.into()),
                Event::FindFell { kind, .. } => (new.what, new.item) = (65, kind.into()),
                Event::FindOpened { kind, team, .. } => {
                    (new.what, new.item, new.amount) = (66, kind.into(), (team == self.client.team()).into());
                }
                Event::FindGone { kind } => (new.what, new.item) = (67, kind.into()),
                Event::Treating { item, part, until } => {
                    (new.what, new.item, new.amount) = (84, item.0.into(), part.into());
                    new.number = (until > 0).into();
                }
                Event::TreatingMate { by, mate, item, part, until, worked } => {
                    let me = self.client.player();
                    let other = if Some(by) == me { mate } else { by };
                    (new.what, new.player, new.item, new.amount) = (112, other.0, item.0.into(), part.into());
                    new.number = if until > 0 { 1 } else { 2 * u32::from(worked) };
                }
                Event::Treated { item, part } => (new.what, new.item, new.amount) = (85, item.0.into(), part.into()),
                Event::CallForetold { kind, .. } => (new.what, new.item) = (80, kind.into()),
                Event::CallBegan { kind, .. } => (new.what, new.item) = (81, kind.into()),
                Event::CallAnswered { kind, team } => {
                    (new.what, new.item, new.amount) = (82, kind.into(), (team == self.client.team()).into());
                }
                Event::CallOver { kind } => (new.what, new.item) = (83, kind.into()),
            },
        }
        self.notes.push(new);
    }

    fn new_thing(&mut self, entity: EntityId, team: TeamId, shape: &Shape) {
        let mut new = FfBuilt {
            entity: entity.0,
            team: team.0.into(),
            list: 4,
            id: 0,
            turn: 0,
            pos: FfPos::default(),
            from: FfPort::default(),
            to: FfPort::default(),
            points: null(),
            point_count: 0,
        };
        match shape {
            Shape::Block { kind, pos: at, turn } => {
                (new.list, new.id) = numbers(kind);
                (new.pos, new.turn) = (at.into(), (*turn).into());
            }
            Shape::Line { kind, from, to, points } => {
                (new.id, new.from, new.to) = (kind.0.into(), port(from), port(to));
                let way: Vec<FfPos> = points.iter().map(FfPos::from).collect();
                (new.points, new.point_count) = (way.as_ptr(), way.len());
                self.ways.push(way);
            }
        }
        self.built.push(new);
    }
}

#[no_mangle]
pub extern "C" fn ff_version() -> u32 {
    VERSION
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_open(version: u32, how: *const FfOpen, why: *mut c_char, why_size: usize) -> *mut FfClient {
    let start = || -> Result<Client, String> {
        // SAFETY: the caller passes a struct whose first field says how large it is, or null.
        let how = unsafe { read_sized(how, offset_of!(FfOpen, map)) }.filter(|_| version == VERSION);
        let how = how.ok_or("the header and the library do not belong together")?;
        let content = Arc::new(crate::content()?);
        let land = Arc::new(if how.map.is_null() {
            Map::test_map(&content)
        } else {
            // SAFETY: the caller has `map_size` bytes at `map`.
            let bytes = unsafe { std::slice::from_raw_parts(how.map, how.map_size) };
            Map::from_pack(&content, bytes).map_err(|e| format!("the map can't be read: {e}"))?
        });
        if how.address.is_null() {
            return Ok(Client::offline_on(content, land));
        }
        // SAFETY: the caller passes texts that end with a zero.
        let texts = unsafe { (read_text(how.address), read_text(how.name), read_text(how.token)) };
        let (Some(address), Some(name), Some(token)) = texts else {
            return Err("address, name or token is missing".into());
        };
        // SAFETY: the same.
        let code = unsafe { read_text(how.code) }.unwrap_or_default();
        let team = TeamId(how.team.try_into().map_err(|_| "there is no such team")?);
        let client = Client::connect_with_code(content.clone(), land, address, name, team, token, code)?;
        // SAFETY: the caller supplies all listed map buffers for this call.
        let maps =
            unsafe { round_maps(&content, how.round_map, how.round_map_size, how.round_maps, how.round_map_count) }?;
        Ok(maps.into_iter().fold(client, Client::with_round_land))
    };
    let made = catch_unwind(AssertUnwindSafe(|| start().map(|c| Box::new(FfClient::new(c)))));
    match made.unwrap_or_else(|_| Err("a mistake inside the client core".into())) {
        Ok(client) => Box::into_raw(client),
        Err(text) => {
            // SAFETY: the caller has `why_size` bytes at `why`, or passes null.
            unsafe { write_text(&text, why, why_size) };
            null_mut()
        }
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_close(client: *mut FfClient) {
    if !client.is_null() {
        // SAFETY: the handle comes from `ff_open` and is closed only once.
        let client = unsafe { Box::from_raw(client) };
        let _ = catch_unwind(AssertUnwindSafe(|| drop(client)));
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_send(client: *mut FfClient, wish: *const FfWish) -> u32 {
    unsafe {
        // choosing another flask changes nothing in the world, so it is no command; what a gear key asks for follows
        // from what is worn and looked at
        let small = read_sized(wish, offset_of!(FfWish, items)).map(|w| (w.what, w.on));
        let next = small == Some((99, 2));
        if let Some((110, on)) = small {
            return with(client, 0, |c| match on {
                0 => c.client.wind_key(),
                1 => c.client.loose_key(),
                2 => c.client.arm_key(),
                3 => c.client.arm_next_head(),
                _ => 0,
            });
        }
        with(client, 0, |c| match command(&c.client, wish).filter(|_| !next) {
            None if next => {
                c.client.next_flask();
                0
            }
            // Walking and fighting go out with the next update, see `Feel`.
            Some(command) if c.feel.take(&command) => 0,
            Some(command) => c.client.send(command),
            None => 0,
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_look_up(client: *mut FfClient, degrees: f32) -> i32 {
    unsafe { with(client, 0, |c| c.client.look_up(degrees).into()) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_can(
    client: *mut FfClient,
    wish: *const FfWish,
    cost: *mut FfStack,
    room: usize,
    count: *mut usize,
) -> i32 {
    unsafe {
        with(client, BAD_CALL, |c| {
            let Some(command) = command(&c.client, wish) else { return code(&Refusal::Invalid {}) };
            let (answer, parts) = match &command {
                PlayerCommand::Place { .. } | PlayerCommand::PlaceLine { .. } => c.client.view.ask(&command),
                _ => match c.client.can(&command) {
                    Ok(cost) => (Ok(()), Some(cost)),
                    Err(why) => (Err(why), None),
                },
            };
            let (answer, parts) = (answer.map_or_else(|why| code(&why), |()| 0), parts.unwrap_or_default());
            let n = write_list(parts.iter().map(amount), cost, room);
            if let Some(count) = count.as_mut() {
                *count = n;
            }
            answer
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_update(client: *mut FfClient, microseconds: u64) {
    unsafe {
        with(client, (), |c| {
            c.shape(microseconds);
            c.client.update(microseconds);
            c.swords.pass(microseconds);
            c.fill();
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_frame(client: *mut FfClient) -> *const FfFrame {
    // Also a broken one has a frame: it says that it is over.
    unsafe { client.as_ref() }.map_or(null(), |c| &c.frame)
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_near(client: *mut FfClient, middle: *const FfPoint, metres: f64) -> *const FfNear {
    unsafe {
        with(client, null(), |c| {
            // SAFETY: the caller passes a point or null.
            let Some(m) = middle.as_ref() else { return null() };
            c.near = c.client.near([m.x, m.y, m.z].map(|v| v * 1000.0), metres * 1000.0);
            c.near_face = near_face(&c.near);
            &c.near_face as *const FfNear
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_machine(
    client: *mut FfClient,
    entity: u32,
    machine: *mut FfMachine,
    inside: *mut FfStack,
    room: usize,
    count: *mut usize,
) -> i32 {
    unsafe {
        with(client, BAD_CALL, |c| {
            let vehicle = c.client.vehicles().iter().find(|v| v.entity.0 == entity).map(|v| v.luggage.clone());
            let load = |t: &ff_protocol::CartTrip| {
                t.luggage.iter().map(|&(item, amount)| Stack { item, amount }).collect::<Vec<Stack>>()
            };
            let cart = c.client.carts().iter().find(|v| v.entity.0 == entity).map(|v| v.trip.as_ref().map(load));
            if let Some(luggage) = vehicle.or(cart) {
                let Some(luggage) = luggage else { return code(&Refusal::NotYours {}) };
                if !machine.is_null() {
                    machine.write(FfMachine { recipe: -1, on: 1, progress: -1, power: 0, state: 0 });
                }
                let n = write_list(luggage.iter().map(stack), inside, room);
                if let Some(count) = count.as_mut() {
                    *count = n;
                }
                return 0;
            }
            let Some(view) = c.client.machine(EntityId(entity)) else { return code(&Refusal::NoSuchThing {}) };
            if !machine.is_null() {
                machine.write(FfMachine {
                    recipe: view.recipe.map_or(-1, |r| r.0.into()),
                    on: view.on.into(),
                    progress: view.progress.map_or(-1, i32::from),
                    power: view.power_pct.into(),
                    state: view.state as u32,
                });
            }
            let n = write_list(view.inside.iter().map(stack), inside, room);
            if let Some(count) = count.as_mut() {
                *count = n;
            }
            0
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_settings(client: *mut FfClient, entity: u32) -> *const FfSettings {
    unsafe {
        with(client, null(), |c| {
            let entity = EntityId(entity);
            let Some(view) = c.client.machine(entity) else { return null() };
            let net = c.client.power(entity).unwrap_or_default();
            let items: Vec<Vec<i32>> = view.filters.iter().map(|(_, f)| named(f)).collect();
            let exits = view.filters.iter().zip(&items);
            let exits: Vec<FfExit> = exits
                .map(|((port, filter), items)| FfExit {
                    port: (*port).into(),
                    // The numbers are those of the encoding.
                    lets: filter.to_bytes()[0].into(),
                    items: items.as_ptr(),
                    item_count: items.len(),
                })
                .collect();
            let face = FfSettings {
                size: size_of::<FfSettings>() as u32,
                on: view.on.into(),
                speed: view.speed.into(),
                fastest: view.fastest.unwrap_or(0).into(),
                watts: view.watts,
                most_items: view.most_items,
                tier: view.tier.into(),
                tiers: view.tiers.into(),
                key_part: view.key_part.map_or(-1, |i| i.0.into()),
                part_missing: view.part_missing.into(),
                exits: exits.as_ptr(),
                exit_count: exits.len(),
                about: view.about.map_or(-1, |i| i.0.into()),
                worked: c.client.worked(entity).map_or(-1, i32::from),
                supply: net.supply,
                demand: net.demand,
                most: net.most,
            };
            &c.settings.insert(Box::new(Settings { face, _exits: exits, _items: items })).face as *const FfSettings
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_belt(client: *mut FfClient, entity: u32, items: *mut FfOnBelt, room: usize) -> usize {
    unsafe {
        with(client, 0, |c| {
            let list = c.client.belt(EntityId(entity));
            write_list(list.iter().map(|i| FfOnBelt { item: i.item.0.into(), along: i.along }), items, room)
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_land(client: *mut FfClient) -> *const FfLand {
    unsafe {
        with(client, null(), |c| {
            let land = c.land.get_or_insert_with(|| Land::new(c.client.content(), c.client.land()));
            &land.face as *const FfLand
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_tile(client: *mut FfClient, column: u32, row: u32) -> *const FfTile {
    unsafe {
        with(client, null(), |c| {
            let there = c.tile.fill(c.client.land(), column, row);
            if there {
                &c.tile.face as *const FfTile
            } else {
                null()
            }
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_buildings(client: *mut FfClient, bytes: *mut u8, room: usize) -> usize {
    unsafe { with(client, 0, |c| write_list(c.client.land().drawn_blocks().write().into_iter(), bytes, room)) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_skin(
    client: *mut FfClient,
    index: usize,
    head: *mut FfSkin,
    kinds: *mut u8,
    tops: *mut i32,
    orders: *mut u16,
    squares: usize,
    land: *mut i32,
    corners: usize,
) -> u32 {
    unsafe {
        with(client, 0, |c| {
            let view = &c.client.view;
            let field = view.covers.looms().nth(index).and_then(|loom| view.covers.field(loom, &*view.land));
            let Some(f) = field.filter(|_| !head.is_null()) else { return 0 };
            // SAFETY: `head` points to one `FfSkin`, and the arrays have the room that is said.
            head.write(FfSkin {
                loom: f.loom.0,
                change: f.change,
                low_x: f.low.0,
                low_z: f.low.1,
                rows: f.rows,
                columns: f.columns,
                part: f.part,
            });
            write_list(f.kinds.into_iter(), kinds, squares);
            write_list(f.tops.into_iter(), tops, squares);
            write_list(f.orders.into_iter(), orders, squares);
            write_list(f.land.into_iter(), land, corners);
            1
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_land_buildings(client: *mut FfClient, bytes: *mut u8, room: usize) -> usize {
    unsafe { with(client, 0, |c| write_list(c.client.land().blocks().write().into_iter(), bytes, room)) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_catalogue(client: *mut FfClient) -> *const FfCatalogue {
    unsafe {
        with(client, null(), |c| {
            let catalogue = c.catalogue.get_or_insert_with(|| Catalogue::new(c.client.content()));
            catalogue.refresh(&c.client.view);
            &catalogue.face as *const FfCatalogue
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_hold(client: *mut FfClient, list: u32, id: i32) -> i32 {
    unsafe {
        with(client, 0, |c| {
            let choice = choice(&c.client, list, id);
            let known = choice.is_some();
            (c.client.hold(choice.flatten()) && known).into()
        })
    }
}

/// `None` when there is no such thing, and `Some(None)` for empty hands.
fn choice(client: &Client, list: u32, id: i32) -> Option<Option<Choice>> {
    match (list, u16::try_from(id)) {
        (0, _) => Some(None),
        (REMOVER, _) => Some(Some(Choice::Remove)),
        (COPIER, _) => Some(Some(Choice::Copy)),
        (3, Ok(id)) => Some(Some(Choice::Block(BuildKind::Machine { id: MachineId(id) }))),
        (4, Ok(id)) => Some(Some(client.choice_of(TransportId(id)))),
        (5, Ok(id)) => Some(Some(Choice::Block(BuildKind::Structure { id: StructureId(id) }))),
        _ => None,
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_swap(client: *mut FfClient, list: u32, id: i32) -> i32 {
    unsafe {
        with(client, 0, |c| match choice(&c.client, list, id) {
            Some(Some(choice)) => c.client.swap(choice).into(),
            other => {
                c.client.hold(None);
                other.is_some().into()
            }
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_hands(
    client: *mut FfClient,
    eye: *const FfPoint,
    direction: *const FfPoint,
    fingers: *const FfFingers,
) -> *const FfHands {
    unsafe {
        with(client, null(), |c| {
            // SAFETY: the caller passes points and a struct that says how large it is, or null.
            let (Some(eye), Some(d)) = (eye.as_ref(), direction.as_ref()) else { return null() };
            let Some(fingers) = read_sized(fingers, size_of::<FfFingers>()) else { return null() };
            let eye = [eye.x, eye.y, eye.z].map(|v| v * 1000.0);
            let (sight, felt) = c.client.handle(eye, [d.x, d.y, d.z], fingers.read(), fingers.seconds);
            c.look = Look::new(&c.client, &sight);
            c.hands.fill(&c.client, &felt, &c.look.face, &sight)
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_eyes(client: *mut FfClient, seconds: f64, motion: f64, turn: u32) -> *const FfEyes {
    unsafe {
        with(client, null(), |c| {
            let (turn, feet) = (turn as u16, c.client.me().feet);
            let new = eyes(c.client.eyes(seconds, motion, turn), feet, turn);
            &**c.eyes.insert(Box::new(new)) as *const FfEyes
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_camera(
    client: *mut FfClient,
    seconds: f64,
    turn: u32,
    pitch: f64,
    distance: f64,
    shoulder: f64,
) -> *const FfCamera {
    unsafe {
        with(client, null(), |c| {
            // From where the last `ff_eyes` put the eyes.
            let Some(eye) = c.eyes.as_ref().map(|e| [e.place.x, e.place.y, e.place.z]) else { return null() };
            let finite = |v: f64, most: f64| if v.is_finite() { v.clamp(-most, most) } else { 0.0 };
            let wish = Behind { distance: finite(distance, 6.0) * 1000.0, shoulder: finite(shoulder, 1.5) * 1000.0 };
            let seen = c.client.camera(finite(seconds, 1.0), eye, turn as u16, finite(pitch, 1.6), wish);
            &**c.camera.insert(Box::new(camera(seen))) as *const FfCamera
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_rotate(client: *mut FfClient, quarters: i32) {
    unsafe { with(client, (), |c| c.client.rotate(quarters)) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_raise(client: *mut FfClient, steps: i32) {
    unsafe { with(client, (), |c| c.client.raise(steps)) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_fine_grid(client: *mut FfClient, on: u32) {
    unsafe { with(client, (), |c| c.client.fine_grid(on != 0)) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_back(client: *mut FfClient) -> i32 {
    unsafe { with(client, 0, |c| c.client.back().into()) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_look(
    client: *mut FfClient,
    eye: *const FfPoint,
    direction: *const FfPoint,
) -> *const FfLook {
    unsafe {
        with(client, null(), |c| {
            // SAFETY: the caller passes points or null.
            let (Some(eye), Some(d)) = (eye.as_ref(), direction.as_ref()) else { return null() };
            let sight = c.client.look([eye.x, eye.y, eye.z].map(|v| v * 1000.0), [d.x, d.y, d.z]);
            c.look = Look::new(&c.client, &sight);
            &c.look.face as *const FfLook
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_click(client: *mut FfClient) -> u32 {
    unsafe { with(client, 0, |c| c.client.click()) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_height(client: *mut FfClient, x: i32, z: i32) -> i32 {
    unsafe { with(client, 0, |c| c.client.land().height(x, z)) }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_settlements(client: *mut FfClient, out: *mut FfSettlement, room: usize) -> usize {
    unsafe {
        with(client, 0, |c| {
            let places =
                c.client.land().places().iter().filter(|p| matches!(p.kind.as_str(), "town" | "village" | "farmstead"));
            let mut count = 0;
            for p in places {
                if count < room && !out.is_null() {
                    out.add(count).write(FfSettlement {
                        x: p.x,
                        z: p.z,
                        town: match p.kind.as_str() {
                            "town" => 1,
                            "farmstead" => 2,
                            _ => 0,
                        },
                    });
                }
                count += 1;
            }
            count
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_way(
    client: *mut FfClient,
    from_x: i32,
    from_z: i32,
    to_x: i32,
    to_z: i32,
    points: *mut i32,
    room: usize,
) -> usize {
    unsafe {
        with(client, 0, |c| {
            let way = c.client.way((from_x, from_z), (to_x, to_z)).unwrap_or_default();
            for (i, p) in way.iter().take(room).enumerate().filter(|_| !points.is_null()) {
                points.add(2 * i).write(p.0);
                points.add(2 * i + 1).write(p.1);
            }
            way.len()
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_find(client: *mut FfClient, list: u32, id: *const c_char) -> i32 {
    unsafe {
        with(client, -1, |c| {
            let Some(id) = read_text(id) else { return -1 };
            let names = c.client.names(list);
            names.iter().position(|n| *n == id).map_or(-1, |i| i as i32)
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_name(
    client: *mut FfClient,
    list: u32,
    number: i32,
    text: *mut c_char,
    size: usize,
) -> usize {
    unsafe {
        with(client, 0, |c| {
            let names = c.client.names(list);
            let name = usize::try_from(number).ok().and_then(|n| names.get(n)).copied().unwrap_or("");
            write_text(name, text, size);
            name.len()
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_blueprint(client: *mut FfClient, text: *mut c_char, size: usize) -> usize {
    unsafe {
        with(client, 0, |c| {
            let blueprint = c.client.blueprint().unwrap_or_default();
            write_text(&blueprint, text, size);
            blueprint.len()
        })
    }
}

/// # Safety
/// See the header.
#[no_mangle]
pub unsafe extern "C" fn ff_hold_blueprint(client: *mut FfClient, text: *const c_char, line: *mut u32) -> i32 {
    unsafe {
        with(client, 0, |c| {
            if text.is_null() {
                return 0;
            }
            // SAFETY: the caller passes text that ends with 0.
            let read = std::ffi::CStr::from_ptr(text).to_str().map_err(|_| Unread::NoBlueprint);
            let (answer, at) = match read.and_then(|t| c.client.hold_blueprint(t)) {
                Ok(()) => (1, 0),
                Err(Unread::NoBlueprint) => (0, 0),
                Err(Unread::Line(n)) => (0, n as u32),
                Err(Unread::TooNew) => (-1, 0),
                Err(Unread::TooLarge) => (-2, 0),
                Err(Unread::Unknown(_)) => (-3, 0),
            };
            if let Some(line) = line.as_mut() {
                *line = at;
            }
            answer
        })
    }
}

/// Read the optional original pack and any additional packs from either start interface.
///
/// # Safety
/// The caller supplies count descriptors and each non-null buffer for its stated length.
pub unsafe fn round_maps(
    content: &Content,
    first: *const u8,
    size: usize,
    more: *const FfRoundMap,
    count: usize,
) -> Result<Vec<Arc<Map>>, String> {
    let extra = if count == 0 {
        &[][..]
    } else {
        if more.is_null() {
            return Err("missing destination list".into());
        }
        // SAFETY: the caller supplies count descriptors.
        unsafe { std::slice::from_raw_parts(more, count) }
    };
    let first = FfRoundMap { data: first, size };
    std::iter::once(&first)
        .filter(|m| !m.data.is_null())
        .chain(extra)
        .map(|m| {
            if m.data.is_null() {
                return Err("missing destination pack".into());
            }
            // SAFETY: the caller supplies the bytes for each pack.
            let bytes = unsafe { std::slice::from_raw_parts(m.data, m.size) };
            Map::from_pack(content, bytes)
                .map(Arc::new)
                .map_err(|e| format!("the map of the rounds can't be read: {e}"))
        })
        .collect()
}
