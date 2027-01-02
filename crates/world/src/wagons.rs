//! The king's wagons. On a map with halts for them they set out some minutes into a round, one behind the other along
//! the main road, each with guards on foot. A wagon stands at the halts, while its guards have to do with somebody, and
//! for good once all of them are down. Only a wagon that stands can be robbed. What reaches the end of the road is gone.

use crate::guards::{flat, towards, Guard, Kind, GUARDS};
use crate::World;
use ff_api::{Audience, Box3, EntityId, Event, PlayerId, Solids, MOST_WAGONS, WAGONS};
use ff_base::{cos, sin, wire_struct, Pos, TICKS_PER_SECOND};
use ff_content::TransportKind;
use ff_terrain::Map;
use std::collections::BTreeMap;

/// From the front of one wagon to the front of the next, and from the end of the road to where one appears or is gone.
const GAP_MM: u64 = 14_000;
const EDGE_MM: u64 = 6_000;
/// The guards of wagons are numbered from here on, 16 for each.
const CREWS: u32 = GUARDS + (1 << 20);
/// The wagon waits for a guard that is further from its place than this.
/// A guard that has to fall in behind is not that far from where it walked.
pub(crate) const BESIDE_MM: u64 = 6000;
/// Where they walk: to the right of the front of the wagon, and ahead of it.
const BESIDE: [(i64, i64); 3] = [(-2300, -500), (2300, -1500), (0, -6500)];
/// Clients are told of the way this far ahead, and that often.
const AHEAD_TICKS: u64 = 10;
const TELL_TICKS: u64 = 5;

wire_struct! {
    #[derive(Copy)]
    pub struct Wagon {
        /// How far along the road its front is.
        pub at: u64,
        /// The halts it has been at, and the tick until which it waits there.
        pub halts: u8,
        pub waits: u64,
        /// Whether it stands, and the first tick in which it stood, or drove.
        pub stands: bool,
        pub since: u64,
    }
}

pub(crate) type Wagons = BTreeMap<u8, Wagon>;

/// A wagon as it is seen: its number, where it is, and its way in the next moment, in ticks.
pub struct WagonSeen {
    pub entity: EntityId,
    pub pos: Pos,
    pub way: Vec<(u64, Pos)>,
    pub stands: bool,
}

/// Whether this guard walks beside a wagon, and beside which.
pub(crate) fn crew_of(id: PlayerId) -> Option<(u8, usize)> {
    let n = id.0.checked_sub(CREWS).filter(|n| *n < 16 * MOST_WAGONS)?;
    Some(((n / 16) as u8, n as usize % 16))
}

fn crew(wagon: u8) -> &'static [Kind] {
    // the middle one carries the best
    match wagon % 3 {
        0 => &[Kind::Sentinel, Kind::Skirmisher],
        1 => &[Kind::Breaker, Kind::Archer, Kind::Captain],
        _ => &[Kind::Sentinel, Kind::Archer],
    }
}

fn crew_id(wagon: u8, n: usize) -> PlayerId {
    PlayerId(CREWS + u32::from(wagon) * 16 + n as u32)
}

pub(crate) fn crew_kind(id: PlayerId) -> Option<Kind> {
    let (wagon, n) = crew_of(id)?;
    crew(wagon).get(n).copied()
}

fn crate_id(wagon: u8, n: u8) -> EntityId {
    EntityId(WAGONS + u32::from(wagon) * 16 + 1 + u32::from(n))
}

/// The wagon and the place on it of a crate.
pub(crate) fn crate_of(chest: EntityId) -> Option<u8> {
    ff_api::wagon_of(chest).map(|w| ((w.0 - WAGONS) / 16) as u8)
}

/// The way of the wagons, with the way to each of its points.
pub(crate) struct Road {
    points: Vec<(i32, i32)>,
    long: Vec<u64>,
    halts: Vec<u64>,
}

impl Road {
    /// On a map with halts for them the last road is the wagons'. `None` where none drive.
    pub fn of(map: &Map) -> Option<Self> {
        let points = map.roads().last().filter(|r| r.len() > 1)?.clone();
        let mut long = vec![0];
        for two in points.windows(2) {
            let [a, b] = [two[0], two[1]].map(|(x, z)| Pos::new(x, 0, z));
            long.push(long[long.len() - 1] + flat(a, b));
        }
        let mut road = Self { points, long, halts: vec![] };
        let halts = map.places().iter().filter(|p| p.kind == "wagon_halt").map(|p| road.nearest(p.x, p.z));
        road.halts = halts.collect();
        road.halts.sort_unstable();
        (!road.halts.is_empty()).then_some(road)
    }
    fn end(&self) -> u64 {
        self.long.last().copied().unwrap_or(0)
    }
    fn at(&self, way: u64) -> (i32, i32) {
        let n = self.long.partition_point(|l| *l <= way).clamp(1, self.points.len() - 1);
        let ((ax, az), (bx, bz)) = (self.points[n - 1], self.points[n]);
        let (part, whole) =
            (way.clamp(self.long[n - 1], self.long[n]) - self.long[n - 1], self.long[n] - self.long[n - 1]);
        let mix = |a: i32, b: i32| a + ((i64::from(b) - i64::from(a)) * part as i64 / whole.max(1) as i64) as i32;
        (mix(ax, bx), mix(az, bz))
    }
    fn nearest(&self, x: i32, z: i32) -> u64 {
        let away = |p: &(i32, i32)| flat(Pos::new(p.0, 0, p.1), Pos::new(x, 0, z));
        let nearest = (0..self.points.len()).min_by_key(|n| away(&self.points[*n]));
        nearest.map_or(0, |n| self.long[n])
    }
}

impl World {
    /// Whether somebody can stand there.
    fn has_room(&self, at: Pos) -> bool {
        let low = Pos::new(at.x - 450, at.y + 400, at.z - 450);
        let body = Box3 { low, high: Pos::new(at.x + 450, at.y + 1800, at.z + 450) };
        let mut room = true;
        self.map.solids(&body, &mut |s| room &= !body.overlaps(s));
        room
    }

    fn on_road(&self, road: &Road, way: u64) -> Pos {
        let (x, z) = road.at(way);
        self.map.land().on_ground(x, z)
    }

    fn wagon_pace(&self) -> u64 {
        (self.number("expedition_wagon_mm_per_second", 1600) / TICKS_PER_SECOND).max(1)
    }

    /// Every tick of a round.
    pub(crate) fn wagons_drive(&mut self) {
        let now = self.tick();
        let Some(e) = &self.expedition else { return };
        let starts = now == e.round.began() + self.number("expedition_wagons_leave_seconds", 180) * TICKS_PER_SECOND;
        if e.wagons.is_empty() && !starts {
            return;
        }
        let Some(road) = e.road.clone() else { return };
        let mut wagons = e.wagons.clone();
        let mut new = vec![];
        if starts && wagons.is_empty() {
            new = (0u8..).zip(&e.loot.wagons).take(MOST_WAGONS as usize).map(|(n, w)| (n, w.crates.min(15))).collect();
            let last = new.len() as u64;
            for (n, _) in &new {
                let at = EDGE_MM + GAP_MM * (last - u64::from(*n));
                wagons.insert(*n, Wagon { at, halts: 0, waits: 0, stands: false, since: now });
            }
        }
        let pace = self.wagon_pace();
        let wait = self.number("expedition_wagon_halt_seconds", 90) * TICKS_PER_SECOND;
        let mut most = u64::MAX;
        let mut gone = vec![];
        // the first one first, and nobody drives into the one ahead
        for (n, w) in &mut wagons {
            // all of them stand when the first is there
            let there = |h: u64| h.saturating_sub(GAP_MM * u64::from(*n));
            if road.halts.get(usize::from(w.halts)).is_some_and(|h| w.at >= there(*h)) {
                w.halts += 1;
                w.waits = now + wait;
            }
            let free = new.iter().any(|(m, _)| m == n) || self.crew_walks(*n);
            let drives = now >= w.waits && w.at + pace <= most && free;
            if w.stands == drives {
                (w.stands, w.since) = (!drives, now);
            }
            w.at += if drives { pace } else { 0 };
            most = w.at.saturating_sub(GAP_MM);
            if w.at + EDGE_MM >= road.end() {
                gone.push(*n);
                most = u64::MAX;
            }
        }
        let place = |n: u8, k: usize, w: &Wagon| {
            let (front, back) = (self.on_road(&road, w.at), self.on_road(&road, w.at.saturating_sub(1500)));
            let turn = towards(back, front);
            let (s, c, one) = (i64::from(sin(turn)), i64::from(cos(turn)), i64::from(cos(0)));
            let at = |(right, ahead): (i64, i64)| {
                let x = i64::from(front.x) + (right * c + ahead * s) / one;
                let z = i64::from(front.z) + (ahead * c - right * s) / one;
                self.map.land().on_ground(x as i32, z as i32)
            };
            let beside = at(BESIDE[k % BESIDE.len()]);
            // where it is too narrow they fall in behind
            let behind = || self.on_road(&road, w.at.saturating_sub(5000 + 1300 * k as u64));
            (crew_id(n, k), if self.has_room(beside) { beside } else { behind() }, turn)
        };
        let posts = wagons.iter().flat_map(|(n, w)| (0..crew(*n).len()).map(move |k| (*n, k, w)));
        let posts: Vec<_> = posts.map(|(n, k, w)| place(n, k, w)).collect();

        let e = self.expedition.as_mut().expect("a round");
        wagons.retain(|n, _| !gone.contains(n));
        e.wagons = wagons;
        for (id, home, turn) in posts {
            if new.iter().any(|(n, _)| crew_of(id).is_some_and(|c| c.0 == *n)) {
                e.guards.insert(id, Guard { pos: home, turn, home, after: None });
            } else if let Some(g) = e.guards.get_mut(&id) {
                g.home = home;
            }
        }
        for (n, crates) in &new {
            e.spoils.sealed.extend((0..*crates).map(|k| crate_id(*n, k)));
        }
        if !new.is_empty() {
            let crews = new.iter().flat_map(|(n, _)| (0..crew(*n).len()).map(|k| crew_id(*n, k)));
            crews.for_each(|id| self.arm_guard(id));
            self.events.push((Audience::World {}, Event::WagonsSetOut {}));
        }
        gone.into_iter().for_each(|n| self.wagon_is_gone(n));
    }

    /// Whether the wagon can go on: some of its guards stand, and all of those are at their places with nothing in mind.
    fn crew_walks(&self, wagon: u8) -> bool {
        let Some(e) = &self.expedition else { return false };
        let mut crew = e.guards.range(crew_id(wagon, 0)..crew_id(wagon, 16)).peekable();
        let calm = |(id, g): (&PlayerId, &Guard)| {
            let quiet = g.after.is_none() && e.alarm.minds.get(id).is_none_or(|m| m.lead.is_none());
            quiet && flat(g.pos, g.home) <= BESIDE_MM && !self.fights.is_armed(*id)
        };
        crew.peek().is_some() && crew.all(calm)
    }

    /// It takes along what is left on it.
    fn wagon_is_gone(&mut self, wagon: u8) {
        let ids: Vec<PlayerId> = (0..16).map(|k| crew_id(wagon, k)).collect();
        let e = self.expedition.as_mut().expect("a round");
        for chest in (0..15).map(|k| crate_id(wagon, k)) {
            e.spoils.sealed.remove(&chest);
            for s in e.spoils.open.remove(&chest).into_iter().flatten() {
                e.taken_away(s.item, s.amount);
            }
        }
        for id in &ids {
            e.guards.remove(id);
            e.alarm.minds.remove(id);
        }
        for id in ids {
            self.fights.forget(id);
            self.fights.gear.remove(&id);
        }
    }

    /// Where a crate can be opened. `None` while its wagon drives.
    pub(crate) fn crate_at(&self, chest: EntityId) -> Option<Pos> {
        let w = self.expedition.as_ref()?.wagons.get(&crate_of(chest)?)?;
        let road = self.expedition.as_ref()?.road.as_ref()?;
        w.stands.then(|| self.on_road(road, w.at))
    }

    /// What everybody can see of the wagons.
    pub fn wagons(&self) -> Vec<WagonSeen> {
        let Some(e) = self.expedition.as_ref().filter(|e| !e.wagons.is_empty()) else { return vec![] };
        let Some(road) = &e.road else { return vec![] };
        let (now, pace) = (self.tick(), self.wagon_pace());
        let seen = |(n, w): (&u8, &Wagon)| {
            let at = |way| self.on_road(road, way);
            // in the tick before, it was there already
            let came = w.since.saturating_sub(1);
            let way = if w.stands {
                vec![(came.saturating_sub(1), at(w.at.saturating_sub(pace))), (came, at(w.at))]
            } else {
                // the same for some ticks, so that it is told once
                let early = (now % TELL_TICKS).min(now - came);
                let from = w.at.saturating_sub(early * pace);
                vec![(now - early, at(from)), (now - early + AHEAD_TICKS, at(from + AHEAD_TICKS * pace))]
            };
            let entity = EntityId(WAGONS + u32::from(*n) * 16);
            WagonSeen { entity, pos: at(w.at), way, stands: w.stands }
        };
        e.wagons.iter().map(seen).collect()
    }

    /// Whether these can be the wagons of the round that the world holds.
    pub(crate) fn wagons_fit(&self, wagons: &Wagons) -> bool {
        let Some(e) = &self.expedition else { return false };
        let Some(road) = &e.road else { return wagons.is_empty() };
        let latest = self.tick().saturating_add(3600 * TICKS_PER_SECOND);
        wagons.iter().all(|(n, w)| {
            usize::from(*n) < e.loot.wagons.len()
                && w.at <= road.end()
                && usize::from(w.halts) <= road.halts.len()
                && w.waits <= latest
                && w.since <= self.tick()
        })
    }

    /// Whether the loot tables have a wagon with this crate.
    pub(crate) fn is_crate(&self, loot: &ff_content::Loot, chest: EntityId) -> bool {
        let wagon = crate_of(chest).and_then(|n| loot.wagons.get(usize::from(n)));
        wagon.is_some_and(|w| chest.0 % 16 <= u32::from(w.crates))
    }

    /// What the wagons look like.
    pub fn wagon_kind(&self) -> Option<ff_content::TransportId> {
        let all = (0u16..).map(ff_content::TransportId).zip(&self.content.transports);
        all.into_iter().find(|(_, t)| t.kind == TransportKind::Cart).map(|(id, _)| id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_api::{Arrival, Command, PlayerCommand, ServerCommand, Size, Stack, TeamId, TripId};
    use ff_base::STEPS_PER_SECOND;
    use ff_content::Content;
    use ff_terrain::{Blocks, Pack, Place, Spot};
    use std::path::Path;
    use std::sync::Arc;

    /// A road through a small land with a halt in its middle, and somebody who comes in far from it.
    fn round() -> (World, PlayerId) {
        let content = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
        let content = Arc::new(content);
        let map = Map::test_map(&content);
        let mut pack = Pack::read(&map.to_pack()).unwrap();
        pack.places.push(Place { kind: "entrance".into(), x: 0, z: 150_000 });
        pack.places.push(Place { kind: "wagon_halt".into(), x: 0, z: 0 });
        pack.roads = vec![(-25..=25).map(|n| (n * 10_000, 0)).collect()];
        let far = Spot { kind: "chest".into(), place: "yard".into(), tier: 1, pos: map.land().on_ground(0, 200_000) };
        pack.blocks = Blocks::new(vec![], vec![], vec![far]).unwrap();
        let map = Arc::new(Map::from_pack(&content, &pack.write()).unwrap());
        let mut w = World::new(content.clone(), map, 7).unwrap();
        let mut server = |command| w.apply(&Command::Server { command }).unwrap();
        server(ServerCommand::Started { epoch: 1 });
        server(ServerCommand::OpenRound { size: Size::Solo {} });
        let ada = server(ServerCommand::Join { name: "Ada".into(), team: TeamId(0) }).unwrap();
        let trip = TripId { home: 1, epoch: 1, counter: 1 };
        server(ServerCommand::Admit { group: vec![Arrival { player: ada, trip, goods: Default::default() }] });
        (w, ada)
    }

    fn run(w: &mut World, seconds: u64) {
        (0..seconds * STEPS_PER_SECOND).for_each(|_| w.advance());
    }

    fn checked(w: &World) -> World {
        let again = World::from_sections(w.content.clone(), w.map.clone(), &w.sections()).unwrap();
        assert!(again.sections() == w.sections());
        assert_eq!(w.imbalance(), []);
        again
    }

    fn fronts(w: &World) -> Vec<u64> {
        w.expedition.as_ref().unwrap().wagons.values().map(|w| w.at).collect()
    }

    #[test]
    fn they_set_out_halt_and_are_gone() {
        let (mut w, ada) = round();
        run(&mut w, 179);
        assert_eq!((w.wagons().len(), w.guards().count()), (0, 0));
        run(&mut w, 2);
        assert!(w.take_events_with_audience().iter().any(|(_, e)| *e == Event::WagonsSetOut {}));
        assert_eq!((w.wagons().len(), w.guards().count()), (3, 7));
        let before = fronts(&w);
        assert_eq!(before.windows(2).map(|a| a[0] - a[1]).collect::<Vec<_>>(), [GAP_MM; 2]);
        w = checked(&w);
        run(&mut w, 10);
        assert_eq!(fronts(&w), before.iter().map(|a| a + 16_000).collect::<Vec<_>>());
        // the guards go along with their swords away, and nobody gets at the crates
        for (id, g) in &w.expedition.as_ref().unwrap().guards {
            assert!(flat(g.pos, g.home) < 1000 && !w.fights.is_armed(*id), "{}", flat(g.pos, g.home));
        }
        assert!(w.chests(ada, u64::MAX).all(|c| crate_of(c.0).is_none()));
        // the first is there after 250 m less what it had when it came
        let halt = (250_000 - fronts(&w)[0]) / 1600;
        run(&mut w, halt + 2);
        assert_eq!(fronts(&w)[0] / 1000, 250);
        assert!(w.wagons().iter().all(|w| w.stands));
        let crates = w.chests(ada, u64::MAX).filter(|c| crate_of(c.0).is_some()).map(|c| c.0);
        assert_eq!(crates.collect::<std::collections::BTreeSet<_>>().len(), 12);
        run(&mut w, 80);
        assert_eq!(fronts(&w)[0] / 1000, 250);
        w = checked(&w);
        run(&mut w, 90 + 250_000 / 1600 + 30);
        assert_eq!((w.wagons().len(), w.guards().count()), (0, 0));
        assert_eq!(w.expedition.as_ref().unwrap().spoils.sealed.len(), 1);
        checked(&w);
    }

    #[test]
    fn without_its_guards_a_wagon_stands_and_can_be_robbed() {
        let (mut w, ada) = round();
        run(&mut w, 200);
        for k in 0..crew(1).len() {
            w.died(crew_id(1, k), ff_api::LOST_PLAYER);
        }
        assert!(w.dropped().next().is_some(), "a captain leaves something");
        let before = fronts(&w);
        run(&mut w, 20);
        // the one ahead drives on, the one behind can't
        let after = fronts(&w);
        assert_eq!((after[0] - before[0], after[1], after[2]), (32_000, before[1], before[2]));
        let (at, chest) = (w.wagons()[1].pos, crate_id(1, 0));
        let mine = |w: &World| w.chests(ada, 10_000).filter(|c| c.0 == chest).map(|c| c.2).collect::<Vec<_>>();
        assert!(mine(&w).is_empty());
        let take = |stack: Stack| PlayerCommand::Take { entity: chest, item: stack.item, amount: stack.amount };
        let first = w.chests(ada, u64::MAX).find(|c| c.0 == chest).unwrap().2;
        let act = |w: &mut World, command| w.apply(&Command::Player { player: ada, command });
        assert!(act(&mut w, take(first)).is_err(), "from afar");
        w.players.put(ada, at);
        let all = mine(&w);
        let loot = w.content.expedition_loot().unwrap();
        let weapons = loot.crates().flat_map(|c| &c.2.rare).filter(|r| r.kind == "weapon").flat_map(|r| &r.one_of);
        let weapons: Vec<_> = weapons.map(|w| w.0).collect();
        assert!(all.iter().any(|s| weapons.contains(&s.item)), "{all:?}");
        act(&mut w, take(all[0])).unwrap();
        assert_eq!(mine(&w).len(), all.len() - 1);
        w = checked(&w);
        // the third stops too while its guards have to do with her, and then what is left goes with the round
        w.wagon_is_gone(1);
        assert_eq!(w.imbalance(), []);
    }
}
