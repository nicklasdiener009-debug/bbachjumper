//! Horse carts, rail carts and river barges that drive a fixed route by themselves.
//!
//! A route goes round through two to eight stops, each at a yard where they load or
//! unload. All yards of a route are of one kind: cart yards, rail yards or river docks.
//! A yard is a store of the factory, so belts fill and empty it all the time, and
//! the whole load changes hands at the end of a short stop.
//!
//! Nothing here asks whether a player is near. A cart on the road has only the tick at
//! which it arrives, so it costs nothing until then, and a trip takes as long as it says.
//! Two yards are always at least `LEAST_TICKS` apart, so that later each site can be
//! computed that far ahead of the others.

use crate::{gait, Luggage};
use ff_api::{Barter, EntityId, Ground, Refusal, RouteStop, Solids, Stack, TeamId, LONGEST_WAIT, TILL_FULL};
use ff_base::{wire_enum, Bad, Pos, Reader, Wire, TICKS_PER_SECOND};
use ff_content::{Amounts, Content, Form, ItemId, MachineId, TransportId, TransportKind};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// The shortest way between two yards takes 20 seconds. See docs/plan/SIMULATION.md.
pub const LEAST_TICKS: u64 = 20 * TICKS_PER_SECOND;
/// A cart that waits looks this often whether it can go on.
const LOOK_TICKS: u64 = TICKS_PER_SECOND;
/// One that finds its road blocked looks less often, because that costs more. All carts
/// that wait at a stop look in the same tick, so one look is enough for them.
const ROAD_TICKS: u64 = 10 * TICKS_PER_SECOND;
pub const MOST_STOPS: usize = 8;
/// Points between two yards.
pub const MOST_VIA: usize = 16;
/// All the way round.
pub const LONGEST_MM: u64 = 10_000_000;
/// The road is checked this often. Less than the length of a cart, so nothing is missed.
const LOOK_MM: u64 = 1000;
/// The machine at which horse carts load and unload.
pub const YARD: &str = "cart_stop";
/// Each kind of vehicle, and the machine at which it loads and unloads.
pub const YARDS: [(TransportKind, &str); 3] =
    [(TransportKind::Cart, YARD), (TransportKind::Rail, "rail_station"), (TransportKind::Boat, "river_dock")];
/// How steep the way may be, as height for 100 of length: about 40 degrees for a horse, 14 for rails.
const STEEPEST_ROAD: u64 = 84;
const STEEPEST_RAIL: u64 = 25;
/// Around a yard nothing is in the way: carts find their place there.
const YARD_ROOM_MM: u64 = 3000;
/// A barge gets this far over land to and from its dock: the water begins a little way out.
const DOCK_ROOM_MM: u64 = 12_000;

/// What was built, for those who plan or check a road.
pub trait Built {
    /// Where a yard of the asking team stands, or why it can't be used.
    fn yard(&self, entity: EntityId) -> Result<Pos, Refusal>;
    fn distance(&self, entity: EntityId, from: Pos) -> u64;
    /// Which vehicles load there.
    fn way(&self, entity: EntityId) -> TransportKind;
    /// How high the water stands at this place, if there is any.
    fn water(&self, x: i32, z: i32) -> Option<i32>;
}

/// Which vehicles load at this machine, if any do.
pub fn yard_kind(content: &Content, machine: MachineId) -> Option<TransportKind> {
    YARDS.iter().find(|(_, id)| content.find_machine(id) == Some(machine)).map(|y| y.0)
}

/// The numbers from the content's balance.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Rules {
    routes_each_team: usize,
    each_route: usize,
    stop_ticks: u64,
    wait_ticks: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Route {
    pub team: TeamId,
    pub stops: Vec<RouteStop>,
    /// From each stop to the next: the yard, the points between, the next yard.
    pub roads: Vec<Vec<Pos>>,
}

/// An offer on a yard, and whose yard it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Offer {
    pub team: TeamId,
    pub barter: Barter,
}

wire_enum! {
    /// All times are ticks since the world began.
    #[derive(Copy)]
    pub enum Phase {
        /// On the way to its stop.
        1 Road { left: u64, arrives: u64 },
        /// At its stop. `next` is when it does something again.
        2 Stop { since: u64, next: u64, done: bool },
        /// Stopped on the road by raiders, since `since` and until `until`. Then it drives
        /// on as if the time between had not been.
        3 Held { left: u64, arrives: u64, since: u64, until: u64 },
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cart {
    pub kind: TransportId,
    pub route: EntityId,
    /// The stop where it is, or to which it drives.
    pub stop: u8,
    pub phase: Phase,
    pub luggage: Luggage,
    /// In the tank of a wagon or barge: one liquid at a time, never 0 litres.
    pub liquid: Option<(ItemId, u32)>,
}

/// Why a cart stands longer than it has to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wait {
    /// For goods to load.
    Goods,
    /// For room in the yard.
    Room,
    /// Something stands in its way.
    Way,
    /// A train is still on the stretch ahead.
    Train,
}

/// What a cart needs of the factories. The world gives it.
pub trait Yards {
    /// Its slots and what is in it. `None` when this team has no such yard.
    fn look(&self, yard: EntityId, team: TeamId) -> Option<(u16, Vec<Stack>)>;
    /// Take out or put in. All or nothing: `false` when nothing happened.
    fn take(&mut self, yard: EntityId, stack: Stack) -> bool;
    fn put(&mut self, yard: EntityId, stack: Stack) -> bool;
    /// The most of this good that its team lets the yard hold; `None` without a limit.
    fn limit(&self, yard: EntityId, item: ItemId) -> Option<u32>;
    /// These goods went from a yard to a cart or back, out of `had` of them, for whoever keeps count of single pieces.
    fn passed(&mut self, _from: EntityId, _to: EntityId, _stack: Stack, _had: u32) {}
    /// The liquid in the tank of a yard, and how much of which one it would take: `None` for
    /// any. `None` for yards without a tank.
    fn tank(&self, yard: EntityId, team: TeamId) -> Option<(Option<(ItemId, u32)>, u32)>;
    /// Liquid out of that tank with `out`, or into it. All or nothing.
    fn pour(&mut self, yard: EntityId, liquid: Stack, out: bool) -> bool;
    /// Whether only one vehicle of a route may be between two of its stops. A train can't pass.
    fn one_at_a_time(&self, yard: EntityId) -> bool;
    /// How fast what leaves from this yard to that one travels, in percent of its usual speed.
    fn pace(&self, ends: [EntityId; 2], team: TeamId) -> u32;
    /// Whether a cart gets from one yard to the other today.
    fn road_free(&self, road: &[Pos], ends: [EntityId; 2]) -> bool;
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Carts {
    rules: Rules,
    routes: BTreeMap<EntityId, Route>,
    all: BTreeMap<EntityId, Cart>,
    /// By yard.
    offers: BTreeMap<EntityId, Offer>,
    /// What a team agreed to when it set up a stop at another team's yard: by route and
    /// stop. A cart only swaps while the offer there is still this one.
    terms: BTreeMap<(EntityId, u8), Barter>,
}

/// Whether this drives routes: a cart, a rail cart or a barge.
pub fn is_cart(content: &Content, kind: TransportId) -> bool {
    content.transport(kind).is_some_and(|t| YARDS.iter().any(|y| y.0 == t.kind))
}

fn length(road: &[Pos]) -> u64 {
    road.windows(2).map(|p| p[0].distance(p[1])).sum()
}

/// The place this far along a road, and the way it points there.
fn along(road: &[Pos], mut mm: u64) -> (Pos, Pos) {
    for p in road.windows(2) {
        let long = p[0].distance(p[1]);
        let way = |a: i32, b: i32| i64::from(b) - i64::from(a);
        let (x, y, z) = (way(p[0].x, p[1].x), way(p[0].y, p[1].y), way(p[0].z, p[1].z));
        if mm <= long && long > 0 {
            let part = |a: i32, d: i64| (i64::from(a) + d * mm as i64 / long as i64) as i32;
            let there = Pos::new(part(p[0].x, x), part(p[0].y, y), part(p[0].z, z));
            return (there, Pos::new(x as i32, y as i32, z as i32));
        }
        mm = mm.saturating_sub(long);
    }
    (road.last().copied().unwrap_or_default(), Pos::default())
}

/// Whether the vehicle of these yards gets from one to the other: inside the map, not too
/// steep, past everything that is built, and for a barge on water all the way.
pub fn road_free(
    road: &[Pos],
    ends: [EntityId; 2],
    built: &dyn Built,
    ground: &dyn Ground,
    solids: &dyn Solids,
) -> bool {
    // Two docks side by side on dry land are no river.
    let floats = built.way(ends[0]) == TransportKind::Boat && ends[0] != ends[1];
    let wet = |k: u64| {
        let (p, _) = along(road, k * LOOK_MM);
        built.water(p.x, p.z).is_some()
    };
    piece_free(road, ends, built, ground, solids) && (!floats || (0..=length(road) / LOOK_MM).any(wet))
}

/// The same for a piece of a road, which may lie wholly beside the water.
fn piece_free(road: &[Pos], ends: [EntityId; 2], built: &dyn Built, ground: &dyn Ground, solids: &dyn Solids) -> bool {
    let way = built.way(ends[0]);
    let room = if way == TransportKind::Boat { DOCK_ROOM_MM } else { YARD_ROOM_MM };
    let skip = |p| ends.iter().any(|e| built.distance(*e, p) <= room);
    let steepest = if way == TransportKind::Rail { STEEPEST_RAIL } else { STEEPEST_ROAD };
    let mut before: Option<Pos> = None;
    // Each straight piece is looked at from its own start, so that a road is free exactly
    // when its pieces are: the search for a way goes piece by piece.
    let samples = road.windows(2).flat_map(|piece| {
        let long = length(piece);
        (0..=long.div_ceil(LOOK_MM)).map(move |k| along(piece, (k * LOOK_MM).min(long)).0)
    });
    samples.chain(road.first().copied().filter(|_| road.len() == 1)).all(|p| {
        if !ground.inside(p.x, p.z) {
            return false;
        }
        let water = built.water(p.x, p.z);
        let under = Pos { y: ground.height(p.x, p.z), ..p };
        if way == TransportKind::Boat && water.is_none() && !skip(under) {
            return false;
        }
        // A barge floats, and a track crosses water on trestles.
        let here = match way {
            TransportKind::Boat => Pos { y: water.unwrap_or(under.y), ..p },
            TransportKind::Rail => Pos { y: water.map_or(under.y, |w| w.max(under.y)), ..p },
            _ => under,
        };
        // Water has no slope that would stop a barge.
        let flat = way == TransportKind::Boat
            || before.is_none_or(|b| {
                let far = Pos { y: 0, ..b }.distance(Pos { y: 0, ..here }).max(LOOK_MM / 2);
                u64::from(b.y.abs_diff(here.y)) * 100 <= far * steepest
            });
        before = Some(here);
        // Kerbs and floors that lie on the ground don't stop it.
        flat && (skip(here) || gait::room(Pos { y: here.y.saturating_add(gait::STAIR_MM), ..here }, solids))
    })
}

/// The way is searched on points this far apart, so many of them at most, and no farther
/// from the straight line's surroundings than this.
const GRID_MM: i64 = 8000;
const MOST_LOOKED: usize = 12_000;
const ASIDE_MM: i64 = 600_000;

/// Points to steer by, where the straight line from one yard to the next is not free: around
/// hills, along a river, past what stands there. `None` when no way was found.
fn find_way(
    [from, to]: [Pos; 2],
    ends: [EntityId; 2],
    built: &dyn Built,
    ground: &dyn Ground,
    solids: &dyn Solids,
) -> Option<Vec<Pos>> {
    let free = |a: Pos, b: Pos| piece_free(&[a, b], ends, built, ground, solids);
    let at = |(x, z): (i64, i64)| {
        let (x, z) = ((i64::from(from.x) + x * GRID_MM) as i32, (i64::from(from.z) + z * GRID_MM) as i32);
        Pos::new(x, ground.height(x, z), z)
    };
    let flat = |a: Pos, b: Pos| Pos { y: 0, ..a }.distance(Pos { y: 0, ..b });
    let within = |a: i32, b: i32, p: i32| {
        (i64::from(a.min(b)) - ASIDE_MM..=i64::from(a.max(b)) + ASIDE_MM).contains(&i64::from(p))
    };
    // For each point: how far from the start, and from where.
    let mut known: BTreeMap<(i64, i64), (u64, (i64, i64))> = BTreeMap::from([((0, 0), (0, (0, 0)))]);
    let mut open = BinaryHeap::from([Reverse((flat(from, to), 0, (0i64, 0i64)))]);
    let mut looked = 0;
    let last = loop {
        let Reverse((_, gone, spot)) = open.pop()?;
        if known.get(&spot).is_some_and(|k| k.0 < gone) {
            continue;
        }
        let here = at(spot);
        if flat(here, to) <= 2 * GRID_MM as u64 && free(here, to) {
            break spot;
        }
        looked += 1;
        if looked > MOST_LOOKED {
            return None;
        }
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let next = (spot.0 + dx, spot.1 + dz);
            let there = at(next);
            let far = gone + flat(here, there);
            if known.get(&next).is_some_and(|k| k.0 <= far)
                || !within(from.x, to.x, there.x)
                || !within(from.z, to.z, there.z)
            {
                continue;
            }
            if free(here, there) {
                known.insert(next, (far, spot));
                open.push(Reverse((far + flat(there, to), far, next)));
            }
        }
    };
    let mut path = vec![to];
    let mut spot = last;
    while spot != (0, 0) {
        path.push(at(spot));
        spot = known.get(&spot)?.1;
    }
    path.push(from);
    path.reverse();
    // Only the corners stay.
    let (mut via, mut corner) = (Vec::new(), path[0]);
    for k in 2..path.len() {
        if !free(corner, path[k]) {
            corner = path[k - 1];
            via.push(corner);
        }
        if via.len() > MOST_VIA {
            return None;
        }
    }
    Some(via)
}

/// Checks a round of stops and gives it with its roads. The points of its roads lie on the
/// land, whatever height was sent.
pub fn plan(
    stops: &[RouteStop],
    built: &dyn Built,
    ground: &dyn Ground,
    solids: &dyn Solids,
) -> Result<(Vec<RouteStop>, Vec<Vec<Pos>>), Refusal> {
    let mut stops = stops.to_vec();
    if stops.len() > MOST_STOPS || stops.iter().any(|s| s.via.len() > MOST_VIA || !possible_wait(s.wait)) {
        return Err(Refusal::Invalid {});
    }
    for p in stops.iter_mut().flat_map(|s| &mut s.via) {
        if !ground.inside(p.x, p.z) {
            return Err(Refusal::Blocked {});
        }
        p.y = ground.height(p.x, p.z);
    }
    let mut roads = Carts::roads(&stops, &|yard| built.yard(yard))?;
    // One round is for one kind of vehicle.
    let one = stops.first().map(|s| built.way(s.yard));
    if stops.iter().any(|s| Some(built.way(s.yard)) != one) {
        return Err(Refusal::NotPossibleHere {});
    }
    for i in 0..stops.len() {
        let ends = [stops[i].yard, stops[(i + 1) % stops.len()].yard];
        if road_free(&roads[i], ends, built, ground, solids) {
            continue;
        }
        // Points that a player chose stay as they are.
        if !stops[i].via.is_empty() || roads[i].len() != 2 {
            return Err(Refusal::Blocked {});
        }
        let found = find_way([roads[i][0], roads[i][1]], ends, built, ground, solids);
        stops[i].via = found.ok_or(Refusal::Blocked {})?;
        roads = Carts::roads(&stops, &|yard| built.yard(yard))?;
        if !road_free(&roads[i], ends, built, ground, solids) {
            return Err(Refusal::Blocked {});
        }
    }
    Ok((stops, roads))
}

impl Carts {
    /// Names the first number that is missing or impossible.
    pub fn new(content: &Content) -> Result<Self, String> {
        let number = |id: &str, least: u64, most: u64| {
            let value = content.balance.get(id).ok_or(format!("balance: {id} is missing"))?;
            u64::try_from(*value)
                .ok()
                .filter(|v| (least..=most).contains(v))
                .ok_or(format!("balance: {id} is out of range"))
        };
        let rules = Rules {
            routes_each_team: number("cart_routes_each_team", 1, 1000)? as usize,
            each_route: number("carts_each_route", 1, 100)? as usize,
            stop_ticks: number("cart_stop_seconds", 1, 600)? * TICKS_PER_SECOND,
            wait_ticks: number("cart_wait_seconds", 0, 3600)? * TICKS_PER_SECOND,
        };
        Ok(Self {
            rules,
            routes: BTreeMap::new(),
            all: BTreeMap::new(),
            offers: BTreeMap::new(),
            terms: BTreeMap::new(),
        })
    }

    /// All of them, leaving none behind, so that they can `step` while the world gives them
    /// its yards.
    pub fn take_out(&mut self) -> Self {
        let (routes, all) = (std::mem::take(&mut self.routes), std::mem::take(&mut self.all));
        let (offers, terms) = (std::mem::take(&mut self.offers), std::mem::take(&mut self.terms));
        Self { rules: self.rules.clone(), routes, all, offers, terms }
    }

    pub fn route(&self, route: EntityId) -> Option<&Route> {
        self.routes.get(&route)
    }
    pub fn routes(&self) -> impl Iterator<Item = (EntityId, &Route)> {
        self.routes.iter().map(|(id, r)| (*id, r))
    }
    pub fn get(&self, cart: EntityId) -> Option<&Cart> {
        self.all.get(&cart)
    }
    pub fn all(&self) -> impl Iterator<Item = (EntityId, &Cart)> {
        self.all.iter().map(|(id, c)| (*id, c))
    }
    /// Whether a route of this team stops at this yard. Such a yard stays; the carts of
    /// other teams that trade there find it gone and drive on.
    pub fn stops_at(&self, yard: EntityId, team: TeamId) -> bool {
        self.routes.values().any(|r| r.team == team && r.stops.iter().any(|s| s.yard == yard))
    }
    pub fn offer(&self, yard: EntityId) -> Option<&Offer> {
        self.offers.get(&yard)
    }
    pub fn offers(&self) -> impl Iterator<Item = (EntityId, &Offer)> {
        self.offers.iter().map(|(id, o)| (*id, o))
    }
    pub fn set_offer(&mut self, yard: EntityId, offer: Option<Offer>) {
        match offer {
            Some(offer) => self.offers.insert(yard, offer),
            None => self.offers.remove(&yard),
        };
    }
    pub fn terms(&self, route: EntityId, stop: u8) -> Option<Barter> {
        self.terms.get(&(route, stop)).copied()
    }
    fn on(&self, route: EntityId) -> usize {
        self.all.values().filter(|c| c.route == route).count()
    }

    /// The roads of a route through these stops, with a yard's place from `place`.
    fn roads(stops: &[RouteStop], place: &dyn Fn(EntityId) -> Result<Pos, Refusal>) -> Result<Vec<Vec<Pos>>, Refusal> {
        if !(2..=MOST_STOPS).contains(&stops.len()) || stops.iter().any(|s| s.via.len() > MOST_VIA) {
            return Err(Refusal::Invalid {});
        }
        // Without both, a cart would only ever fill up or stay empty.
        if stops.iter().all(|s| s.load) || !stops.iter().any(|s| s.load) {
            return Err(Refusal::Invalid {});
        }
        let next = stops.iter().cycle().skip(1);
        let mut roads = Vec::new();
        for (stop, next) in stops.iter().zip(next) {
            let (from, to) = (place(stop.yard)?, place(next.yard)?);
            // Two stops at one yard: unload one thing, then load another.
            let stays = stop.yard == next.yard;
            if stays && !stop.via.is_empty() {
                return Err(Refusal::Invalid {});
            }
            let ends = if stays { vec![from] } else { vec![to] };
            roads.push([from].into_iter().filter(|_| !stays).chain(stop.via.iter().copied()).chain(ends).collect());
        }
        if roads.iter().all(|r: &Vec<Pos>| r.len() == 1) {
            return Err(Refusal::Invalid {});
        }
        if roads.iter().map(|r| length(r)).sum::<u64>() > LONGEST_MM {
            return Err(Refusal::TooLong {});
        }
        Ok(roads)
    }

    /// Whether a team can have this route, new or in place of an old one.
    pub fn check_route(&self, id: Option<EntityId>, team: TeamId, stops: &[RouteStop]) -> Result<(), Refusal> {
        match id {
            None if self.routes.values().filter(|r| r.team == team).count() >= self.rules.routes_each_team => {
                Err(Refusal::NoRoom {})
            }
            None => Ok(()),
            // While carts are on it, they go on to the same yards on the same roads.
            Some(id) if self.same_way(id, stops) => {
                let theirs = self.routes.get(&id).is_some_and(|r| r.team != team);
                (!theirs).then_some(()).ok_or(Refusal::NotYours {})
            }
            Some(id) => self.check_remove_route(id, team),
        }
    }
    /// Whether carts are on this route and these stops only change what is done at its yards.
    /// Points between them can be left out. Without carts, its roads are found anew.
    pub fn same_way(&self, id: EntityId, stops: &[RouteStop]) -> bool {
        let same = |a: &RouteStop, b: &RouteStop| a.yard == b.yard && (b.via.is_empty() || a.via == b.via);
        self.routes
            .get(&id)
            .filter(|_| self.on(id) > 0)
            .is_some_and(|r| r.stops.len() == stops.len() && r.stops.iter().zip(stops).all(|(old, new)| same(old, new)))
    }
    pub fn check_remove_route(&self, id: EntityId, team: TeamId) -> Result<(), Refusal> {
        let route = self.routes.get(&id).ok_or(Refusal::NoSuchThing {})?;
        if route.team != team {
            return Err(Refusal::NotYours {});
        }
        (self.on(id) == 0).then_some(()).ok_or(Refusal::Busy {})
    }
    /// Stops at other teams' yards are agreed to with the offers that are there now.
    pub fn set_route(&mut self, id: EntityId, route: Route) {
        self.terms.retain(|(of, _), _| *of != id);
        for (n, stop) in route.stops.iter().enumerate() {
            let offer = self.offers.get(&stop.yard).filter(|o| o.team != route.team);
            if let Some(offer) = offer {
                self.terms.insert((id, n as u8), offer.barter);
            }
        }
        self.routes.insert(id, route);
    }
    /// The same yards on the same roads. What was agreed to with other teams stays: a new
    /// price needs a new look at the offer.
    pub fn change_route(&mut self, id: EntityId, route: Route) {
        self.routes.insert(id, route);
    }
    pub fn remove_route(&mut self, id: EntityId) {
        self.terms.retain(|(of, _), _| *of != id);
        self.routes.remove(&id);
    }

    /// Stops a cart on the road until this tick; one that is held already is held longer.
    /// A cart at a stop is left as it is.
    pub fn hold(&mut self, cart: EntityId, now: u64, until: u64) {
        let Some(cart) = self.all.get_mut(&cart) else { return };
        cart.phase = match cart.phase {
            Phase::Road { left, arrives } => Phase::Held { left, arrives, since: now, until },
            Phase::Held { left, arrives, since, .. } => Phase::Held { left, arrives, since, until },
            stop => stop,
        };
    }

    pub fn check_add(
        &self,
        content: &Content,
        route: EntityId,
        kind: TransportId,
        team: TeamId,
    ) -> Result<&Route, Refusal> {
        content.transport(kind).ok_or(Refusal::NoSuchThing {})?;
        if !is_cart(content, kind) {
            return Err(Refusal::NotPossibleHere {});
        }
        let there = self.routes.get(&route).ok_or(Refusal::NoSuchThing {})?;
        if there.team != team {
            return Err(Refusal::NotYours {});
        }
        (self.on(route) < self.rules.each_route).then_some(there).ok_or(Refusal::NoRoom {})
    }
    /// A new cart begins at this stop. The caller has checked and paid.
    /// Room for more: what a carter's has.
    pub fn widen(&mut self, id: EntityId, slots: u16) {
        if let Some(cart) = self.all.get_mut(&id) {
            cart.luggage.set_slots(slots);
        }
    }

    pub fn add(&mut self, content: &Content, id: EntityId, route: EntityId, kind: TransportId, stop: u8, now: u64) {
        let slots = content.transport(kind).map_or(0, |t| t.slots);
        let phase = Phase::Stop { since: now, next: now + self.rules.stop_ticks, done: false };
        self.all.insert(id, Cart { kind, route, stop, phase, luggage: Luggage::new(slots), liquid: None });
    }
    pub fn check_remove(&self, id: EntityId, team: TeamId) -> Result<&Cart, Refusal> {
        let cart = self.all.get(&id).ok_or(Refusal::NoSuchThing {})?;
        let yours = self.routes.get(&cart.route).is_some_and(|r| r.team == team);
        yours.then_some(cart).ok_or(Refusal::NotYours {})
    }
    /// Takes something off a cart by hand. The caller has checked whose it is.
    pub fn unload(&mut self, id: EntityId, items: &Amounts) -> Result<(), Refusal> {
        self.all.get_mut(&id).ok_or(Refusal::NoSuchThing {})?.luggage.take(items)
    }
    pub fn remove(&mut self, id: EntityId) -> Option<Cart> {
        self.all.remove(&id)
    }

    /// Where a cart stands or drives at this tick, on the land.
    pub fn place(&self, cart: &Cart, now: u64, ground: &dyn Ground) -> Pos {
        let p = self.on_line(cart, now);
        Pos { y: ground.height(p.x, p.z), ..p }
    }

    /// The same on the straight lines between the points of its road.
    fn on_line(&self, cart: &Cart, now: u64) -> Pos {
        let Some(route) = self.routes.get(&cart.route) else { return Pos::default() };
        let at = usize::from(cart.stop);
        match cart.phase {
            Phase::Stop { .. } => route.roads.get(at).and_then(|r| r.first()).copied().unwrap_or_default(),
            Phase::Road { left, arrives } => self.between(cart, left, arrives, now),
            Phase::Held { left, arrives, since, .. } => self.between(cart, left, arrives, since),
        }
    }

    fn between(&self, cart: &Cart, left: u64, arrives: u64, now: u64) -> Pos {
        let Some(road) = self.road_to(cart) else { return Pos::default() };
        let (gone, all) = (now.saturating_sub(left).min(arrives - left), (arrives - left).max(1));
        along(road, length(road) * gone / all).0
    }

    /// Which way it goes at this tick, as steps east and north; none while it stands.
    pub fn heads(&self, cart: &Cart, now: u64) -> Pos {
        let Phase::Road { left, arrives } = cart.phase else { return Pos::default() };
        let Some(road) = self.road_to(cart) else { return Pos::default() };
        let (gone, all) = (now.saturating_sub(left).min(arrives - left), (arrives - left).max(1));
        along(road, length(road) * gone / all).1
    }

    /// Where a cart is and will be: ticks and places, with straight lines in between. Cut to
    /// what lies between two ticks, so that others don't learn where it goes.
    pub fn way(&self, cart: &Cart, from: u64, to: u64) -> Vec<(u64, Pos)> {
        let (left, arrives) = match cart.phase {
            Phase::Stop { since, .. } | Phase::Held { since, .. } => {
                return vec![(since.max(from), self.on_line(cart, since))]
            }
            Phase::Road { left, arrives } => (left, arrives),
        };
        let (from, to) = (from.clamp(left, arrives), to.clamp(left, arrives));
        let Some(road) = self.road_to(cart) else { return vec![] };
        let (long, mut gone) = (length(road).max(1), 0);
        let mut way = vec![(from, self.on_line(cart, from))];
        for p in road.windows(2) {
            gone += p[0].distance(p[1]);
            let tick = left + gone * (arrives - left) / long;
            if tick > from && tick < to {
                way.push((tick, p[1]));
            }
        }
        if to > from {
            way.push((to, self.on_line(cart, to)));
        }
        way
    }

    /// The road that ends at the stop to which it drives.
    fn road_to(&self, cart: &Cart) -> Option<&Vec<Pos>> {
        let roads = &self.routes.get(&cart.route)?.roads;
        roads.get(usize::from(cart.stop).checked_sub(1).unwrap_or(roads.len().checked_sub(1)?))
    }

    /// Whether it stands longer than it has to: a full yard, nothing to load, a blocked road.
    pub fn waits(&self, cart: &Cart) -> bool {
        matches!(cart.phase, Phase::Stop { since, next, .. } if next > since + self.rules.stop_ticks)
    }

    /// Why, if it does.
    pub fn why(&self, cart: &Cart) -> Option<Wait> {
        let Phase::Stop { done, .. } = cart.phase else { return None };
        let route = self.routes.get(&cart.route).filter(|_| self.waits(cart))?;
        let at = usize::from(cart.stop);
        if !done {
            return Some(if route.stops.get(at)?.load { Wait::Goods } else { Wait::Room });
        }
        let next = ((at + 1) % route.stops.len()) as u8;
        let ahead = |c: &Cart| c.route == cart.route && c.stop == next && !matches!(c.phase, Phase::Stop { .. });
        Some(if self.all.values().any(ahead) { Wait::Train } else { Wait::Way })
    }

    /// One tick. Gives the carts whose phase or load has changed.
    pub fn step(&mut self, content: &Content, now: u64, yards: &mut dyn Yards) -> Vec<EntityId> {
        let mut changed = Vec::new();
        // For each road that was wanted in this tick: is it free, and how many carts took it.
        let mut wanted: BTreeMap<(EntityId, usize), (bool, u64)> = BTreeMap::new();
        // The stretches that carts are on, named by the stop at their end.
        let mut taken: BTreeSet<(EntityId, u8)> =
            self.all.values().filter(|c| !matches!(c.phase, Phase::Stop { .. })).map(|c| (c.route, c.stop)).collect();
        for (&id, cart) in &mut self.all {
            let Some(route) = self.routes.get(&cart.route) else { continue };
            let before = cart.phase;
            match cart.phase {
                Phase::Held { left, arrives, since, until } if until <= now => {
                    let shift = now - since;
                    cart.phase = Phase::Road { left: left + shift, arrives: arrives + shift };
                }
                Phase::Road { arrives, .. } if arrives <= now => {
                    cart.phase = Phase::Stop { since: now, next: now + self.rules.stop_ticks, done: false };
                }
                Phase::Stop { since, next, done } if next <= now => {
                    let at = usize::from(cart.stop);
                    let Some((stop, road)) = route.stops.get(at).zip(route.roads.get(at)) else { continue };
                    let mut moved = false;
                    let wait = stop.wait.map_or(self.rules.wait_ticks, |s| u64::from(s) * TICKS_PER_SECOND);
                    let waited = stop.wait != Some(TILL_FULL) && now - since >= self.rules.stop_ticks + wait;
                    let terms = self.terms.get(&(cart.route, cart.stop));
                    let ready = done || {
                        let (any, ready) = match terms {
                            Some(terms) => {
                                barter(content, (id, cart), stop.yard, self.offers.get(&stop.yard), *terms, yards)
                            }
                            None => trade(content, (id, cart), stop, route.team, yards),
                        };
                        moved = any;
                        // It never waits for ever for a yard that gives it nothing.
                        ready || (stop.load || terms.is_some()) && waited
                    };
                    let ends = [stop.yard, route.stops[(at + 1) % route.stops.len()].yard];
                    // Different routes look in different ticks. When a road is free, one cart
                    // after the other leaves, a second apart.
                    let mut wait = None;
                    let onward = (cart.route, ((at + 1) % route.stops.len()) as u8);
                    if ready && taken.contains(&onward) && yards.one_at_a_time(stop.yard) {
                        wait = Some(LOOK_TICKS);
                    } else if ready {
                        let look = || (yards.road_free(road, ends), 0);
                        let (free, before) = wanted.entry((cart.route, at)).or_insert_with(look);
                        let turn = (now + u64::from(cart.route.0)) % ROAD_TICKS;
                        wait = match (*free, *before) {
                            (false, _) => Some(ROAD_TICKS - turn),
                            (true, 0) => None,
                            (true, n) => Some(n * TICKS_PER_SECOND),
                        };
                        *before += 1;
                    }
                    cart.phase = if !ready {
                        Phase::Stop { since, next: now + LOOK_TICKS, done: false }
                    } else if let Some(wait) = wait {
                        Phase::Stop { since, next: now + wait, done: true }
                    } else {
                        cart.stop = ((at + 1) % route.stops.len()) as u8;
                        if road.len() > 1 {
                            taken.insert(onward);
                        }
                        leave(content, cart.kind, road, now, self.rules.stop_ticks, yards.pace(ends, route.team))
                    };
                    if moved {
                        changed.push(id);
                        continue;
                    }
                }
                _ => {}
            }
            let same_wait =
                matches!((before, cart.phase), (Phase::Stop { done: a, .. }, Phase::Stop { done: b, .. }) if a == b);
            if before != cart.phase && !same_wait {
                changed.push(id);
            }
        }
        changed
    }

    /// Everything on all carts, for the proof that no item appears or vanishes.
    pub fn inside(&self) -> BTreeMap<ItemId, u64> {
        let mut sum = BTreeMap::new();
        for (item, n) in self.all.values().flat_map(|c| c.luggage.items()) {
            *sum.entry(item).or_default() += u64::from(n);
        }
        for (item, litres) in self.all.values().filter_map(|c| c.liquid) {
            *sum.entry(item).or_default() += u64::from(litres);
        }
        sum
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        (self.routes.len() as u64).put(out);
        for (id, r) in &self.routes {
            (*id, r.team).put(out);
            let stops: Vec<_> = r.stops.iter().map(|s| (s.yard, s.load, s.only, s.via.clone())).collect();
            (stops, r.roads.clone()).put(out);
        }
        (self.all.len() as u64).put(out);
        for (id, c) in &self.all {
            (*id, c.kind, c.route).put(out);
            (c.stop, c.phase).put(out);
            c.luggage.write(out);
        }
        (self.offers.len() as u64).put(out);
        for (yard, o) in &self.offers {
            (*yard, o.team, o.barter).put(out);
        }
        (self.terms.len() as u64).put(out);
        for ((route, stop), barter) in &self.terms {
            (*route, *stop, *barter).put(out);
        }
        let waits: Vec<(EntityId, u8, u16)> = self
            .routes
            .iter()
            .flat_map(|(id, r)| (0u8..).zip(&r.stops).filter_map(|(n, s)| Some((*id, n, s.wait?))))
            .collect();
        let liquids: Vec<(EntityId, ItemId, u32)> =
            self.all.iter().filter_map(|(id, c)| c.liquid.map(|(item, n)| (*id, item, n))).collect();
        (waits, liquids).put(out);
    }

    /// Bytes may come from a damaged file: they are checked and never cause a panic.
    /// `next` is the id that the world gives out next, `now` its tick.
    pub fn read(content: &Content, next: u32, now: u64, r: &mut Reader) -> Result<Self, Bad> {
        let mut new = Self::new(content).map_err(|_| Bad::Value)?;
        let good = |yes: bool| yes.then_some(()).ok_or(Bad::Value);
        for _ in 0..r.length()? {
            let (id, team) = <(EntityId, TeamId)>::get(r)?;
            type Stop = (EntityId, bool, Option<ItemId>, Vec<Pos>);
            let (stops, roads) = <(Vec<Stop>, Vec<Vec<Pos>>)>::get(r)?;
            let stop = |(yard, load, only, via)| RouteStop { yard, load, only, via, wait: None };
            let stops: Vec<RouteStop> = stops.into_iter().map(stop).collect();
            good(new.routes.last_key_value().is_none_or(|(before, _)| *before < id) && id.0 < next)?;
            // The same roads as when it was made, with the places of the yards they begin at.
            let begins = |yard| stops.iter().zip(&roads).find(|(s, _)| s.yard == yard).and_then(|(_, r)| r.first());
            good(Self::roads(&stops, &|yard| begins(yard).copied().ok_or(Refusal::Invalid {})).as_ref() == Ok(&roads))?;
            good(stops.iter().all(|s| s.only.is_none_or(|i| content.item(i).is_some())))?;
            new.routes.insert(id, Route { team, stops, roads });
        }
        for _ in 0..r.length()? {
            let (id, kind, route) = <(EntityId, TransportId, EntityId)>::get(r)?;
            let (stop, phase) = <(u8, Phase)>::get(r)?;
            let slots = content.transport(kind).filter(|_| is_cart(content, kind)).ok_or(Bad::Value)?.slots;
            let luggage = Luggage::read(content, slots, r)?;
            good(new.all.last_key_value().is_none_or(|(before, _)| *before < id) && id.0 < next)?;
            good(new.routes.get(&route).is_some_and(|r| usize::from(stop) < r.stops.len()))?;
            // No trip or wait is longer than this, so nothing hangs because of a wrong number.
            let soon = now + LONGEST_MM;
            good(match phase {
                Phase::Road { left, arrives } => {
                    left <= now && left <= arrives && arrives <= soon && arrives - left <= LONGEST_MM
                }
                Phase::Stop { since, next, .. } => since <= now && since <= next && next <= soon,
                Phase::Held { left, arrives, since, until } => {
                    left <= since && since <= now && since <= arrives && arrives - left <= LONGEST_MM && until <= soon
                }
            })?;
            new.all.insert(id, Cart { kind, route, stop, phase, luggage, liquid: None });
        }
        let fair = |b: &Barter| {
            [b.give, b.want].iter().all(|s| s.amount > 0 && content.item(s.item).is_some())
                && b.give.item != b.want.item
        };
        for _ in 0..r.length()? {
            let (yard, team, barter) = <(EntityId, TeamId, Barter)>::get(r)?;
            good(new.offers.last_key_value().is_none_or(|(before, _)| *before < yard) && yard.0 < next)?;
            good(fair(&barter))?;
            new.offers.insert(yard, Offer { team, barter });
        }
        for _ in 0..r.length()? {
            let (route, stop, barter) = <(EntityId, u8, Barter)>::get(r)?;
            good(new.terms.last_key_value().is_none_or(|(before, _)| *before < (route, stop)))?;
            good(new.routes.get(&route).is_some_and(|r| usize::from(stop) < r.stops.len()) && fair(&barter))?;
            new.terms.insert((route, stop), barter);
        }
        let (waits, liquids) = <(Vec<(EntityId, u8, u16)>, Vec<(EntityId, ItemId, u32)>)>::get(r)?;
        good(waits.is_sorted_by_key(|w| (w.0, w.1)) && liquids.is_sorted_by_key(|l| l.0))?;
        for (route, stop, wait) in waits {
            let stop = new.routes.get_mut(&route).and_then(|r| r.stops.get_mut(usize::from(stop)));
            let stop = stop.filter(|s| s.wait.is_none() && possible_wait(Some(wait))).ok_or(Bad::Value)?;
            stop.wait = Some(wait);
        }
        for (cart, item, litres) in liquids {
            let cart = new.all.get_mut(&cart).filter(|c| c.liquid.is_none()).ok_or(Bad::Value)?;
            good(litres > 0 && content.item(item).is_some_and(|i| i.form == Form::Liquid))?;
            // Also when the content has made the tank smaller: it goes out as it came in.
            cart.liquid = Some((item, litres));
        }
        Ok(new)
    }
}

/// Whether a stop can ask for this time.
pub fn possible_wait(wait: Option<u16>) -> bool {
    wait.is_none_or(|s| s <= LONGEST_WAIT || s == TILL_FULL)
}

/// On the way along this road, or straight on to the next stop at the same yard.
fn leave(content: &Content, kind: TransportId, road: &[Pos], now: u64, stop_ticks: u64, pace: u32) -> Phase {
    if road.len() < 2 {
        return Phase::Stop { since: now, next: now + stop_ticks, done: false };
    }
    let speed = u64::from(content.transport(kind).map_or(1, |t| t.speed_mm_per_s).max(1));
    let ticks = (length(road) * TICKS_PER_SECOND * 100).div_ceil(speed * u64::from(pace.max(1))).max(LEAST_TICKS);
    Phase::Road { left: now, arrives: now + ticks }
}

/// Swaps whole lots at another team's yard, as long as the offer there is the one agreed to.
/// Tells whether anything moved, and whether the cart has no lot left to pay with.
fn barter(
    content: &Content,
    (id, cart): (EntityId, &mut Cart),
    yard: EntityId,
    offer: Option<&Offer>,
    terms: Barter,
    yards: &mut dyn Yards,
) -> (bool, bool) {
    let mut moved = false;
    let Barter { give, want } = terms;
    let there_now = offer.filter(|o| o.barter == terms).and_then(|o| yards.look(yard, o.team));
    if let Some((slots, inside)) = there_now {
        let mut there = Luggage::new(slots);
        for s in &inside {
            there.lay(s.item, s.amount);
        }
        // As many lots as both sides have, halved until they fit: one take and one put.
        let mut lots = (cart.luggage.count(want.item) / want.amount).min(there.count(give.item) / give.amount);
        while lots > 0 {
            // Both at most what is there, so neither overflows.
            let (paid, got) = (want.amount * lots, give.amount.saturating_mul(lots));
            let (mut luggage, mut after) = (cart.luggage.clone(), there.clone());
            let fits = luggage.take(&vec![(want.item, paid)]).is_ok()
                && luggage.put(content, &vec![(give.item, got)]).is_ok()
                && after.take(&vec![(give.item, got)]).is_ok()
                && after.room(content, want.item) >= paid
                // Checked before anything is taken: what is taken may not be able to go back.
                && yards.limit(yard, want.item).is_none_or(|l| there.count(want.item).saturating_add(paid) <= l);
            if fits && yards.take(yard, Stack { item: give.item, amount: got }) {
                let pays = Stack { item: want.item, amount: paid };
                if yards.put(yard, pays) {
                    yards.passed(yard, id, Stack { item: give.item, amount: got }, there.count(give.item));
                    yards.passed(id, yard, pays, cart.luggage.count(want.item));
                    cart.luggage = luggage;
                    moved = true;
                    break;
                }
                // The yard didn't take it after all: its goods go back.
                yards.put(yard, Stack { item: give.item, amount: got });
            }
            lots /= 2;
        }
    }
    (moved, cart.luggage.count(want.item) < want.amount)
}

/// Moves as much as possible between a cart and the yard. Tells whether anything moved,
/// and whether the cart has done here what it came for.
fn trade(
    content: &Content,
    (id, cart): (EntityId, &mut Cart),
    stop: &RouteStop,
    team: TeamId,
    yards: &mut dyn Yards,
) -> (bool, bool) {
    let Some((slots, inside)) = yards.look(stop.yard, team) else { return (false, false) };
    let mut yard = Luggage::new(slots);
    for s in &inside {
        yard.lay(s.item, s.amount);
    }
    let wanted = |item: ItemId| stop.only.is_none_or(|only| only == item);
    let mut moved = false;
    let (from, to) = if stop.load { (&yard, &cart.luggage) } else { (&cart.luggage, &yard) };
    let (mut to, mut left_over) = (to.clone(), false);
    let items: Vec<(ItemId, u32)> = from.items().filter(|(i, _)| wanted(*i)).collect();
    for (item, there) in items {
        let mut amount = there.min(to.room(content, item));
        if let Some(limit) = (!stop.load).then(|| yards.limit(stop.yard, item)).flatten() {
            amount = amount.min(limit.saturating_sub(to.count(item)));
        }
        left_over |= amount < there;
        if amount == 0 {
            continue;
        }
        let stack = Stack { item, amount };
        let mut luggage = cart.luggage.clone();
        let done = if stop.load {
            luggage.put(content, &vec![(item, amount)]).is_ok() && yards.take(stop.yard, stack)
        } else {
            luggage.take(&vec![(item, amount)]).is_ok() && yards.put(stop.yard, stack)
        };
        if done {
            let ends = if stop.load { (stop.yard, id) } else { (id, stop.yard) };
            yards.passed(ends.0, ends.1, stack, there);
            cart.luggage = luggage;
            to.lay(item, amount);
            moved = true;
        } else {
            left_over = true;
        }
    }
    let (poured, tank_done) = pour(content, cart, stop, team, yards);
    // A cart leaves full, and an unloaded one leaves when nothing of it is left to unload.
    let full = left_over || cart.luggage.full(content);
    let liquid = stop.only.and_then(|i| content.item(i)).is_some_and(|i| i.form == Form::Liquid);
    let done = match (stop.load, liquid) {
        (false, _) => !left_over && tank_done,
        (true, true) => tank_done,
        (true, false) => full,
    };
    (moved || poured, done)
}

/// The same for the liquid in its tank. A stop loads it only when it names it: on a round for
/// goods, a liquid that nobody asked for would hold up the unloading. It is done when the tank is full, or empty where it
/// unloads.
fn pour(content: &Content, cart: &mut Cart, stop: &RouteStop, team: TeamId, yards: &mut dyn Yards) -> (bool, bool) {
    let most = content.transport(cart.kind).map_or(0, |t| t.tank_l);
    let wanted = |item: ItemId| stop.only.is_none_or(|only| only == item);
    let Some((inside, room)) = yards.tank(stop.yard, team) else {
        return (false, !stop.load && cart.liquid.is_none());
    };
    if stop.load {
        let have = cart.liquid.map_or(0, |l| l.1);
        let Some((item, there)) = inside.filter(|l| stop.only == Some(l.0) && cart.liquid.is_none_or(|c| c.0 == l.0))
        else {
            return (false, most > 0 && have >= most);
        };
        let litres = there.min(most.saturating_sub(have));
        let moved = litres > 0 && yards.pour(stop.yard, Stack { item, amount: litres }, true);
        if moved {
            cart.liquid = Some((item, have + litres));
        }
        return (moved, most > 0 && cart.liquid.is_some_and(|l| l.1 >= most));
    }
    let Some((item, have)) = cart.liquid.filter(|l| wanted(l.0)) else { return (false, true) };
    let litres = have.min(room);
    let moved = litres > 0 && yards.pour(stop.yard, Stack { item, amount: litres }, false);
    if moved {
        cart.liquid = Some((item, have - litres)).filter(|l| l.1 > 0);
    }
    (moved, moved && litres == have)
}
