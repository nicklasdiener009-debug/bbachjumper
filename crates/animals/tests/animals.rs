//! Horses and hand carts on made-up lands, with the numbers of the real content.

use ff_animals::{body, ride, Animals, Luggage, Mount, Outcome, Reins, Rules, POINT};
use ff_api::{Box3, EntityId, Ground, PlayerId, Refusal, Solids, TeamId};
use ff_base::{Pos, Reader, Rng};
use ff_content::{Content, ItemId, TransportId};
use std::path::Path;

struct Land {
    height: fn(i32, i32) -> i32,
    solids: Vec<Box3>,
    water: Option<i32>,
    soft: bool,
}

impl Ground for Land {
    fn height(&self, x: i32, z: i32) -> i32 {
        (self.height)(x, z)
    }
    fn inside(&self, x: i32, z: i32) -> bool {
        x.abs() <= 200_000 && z.abs() <= 200_000
    }
    fn soft(&self, _: Pos) -> bool {
        self.soft
    }
    fn water(&self, x: i32, z: i32) -> Option<i32> {
        self.water.filter(|w| self.height(x, z) < *w)
    }
}

impl Solids for Land {
    fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
        self.solids.iter().filter(|b| b.overlaps(area)).for_each(each);
    }
}

const WATER: i32 = -500;

/// A river from west to east, 40 to 80 m north: 5 m deep, with banks that a horse climbs.
fn river(_: i32, z: i32) -> i32 {
    match z {
        40_000..=80_000 => -((z - 40_000).min(80_000 - z) / 2).min(5500),
        _ => 0,
    }
}

fn flat(solids: Vec<Box3>) -> Land {
    Land { height: |_, _| 0, solids, water: None, soft: false }
}

fn wall(low: (i32, i32, i32), high: (i32, i32, i32)) -> Box3 {
    Box3 { low: Pos::new(low.0, low.1, low.2), high: Pos::new(high.0, high.1, high.2) }
}

fn content() -> Content {
    Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap()
}

fn kind(c: &Content, id: &str) -> TransportId {
    c.find_transport(id).unwrap()
}

const HORSE: EntityId = EntityId(7);
const CART: EntityId = EntityId(8);
const ANN: PlayerId = PlayerId(1);
const BEN: PlayerId = PlayerId(2);
const RED: TeamId = TeamId(1);
const BLUE: TeamId = TeamId(2);
/// To the north, at a gallop.
const GALLOP: Reins = Reins { right: 0, forward: 127, turn: 0, sprint: true, climb: 0, pct: 100 };
const TROT: Reins = Reins { sprint: false, ..GALLOP };

/// A horse in the middle and a hand cart 5 m to the east.
struct Game {
    c: Content,
    land: Land,
    a: Animals,
    now: u64,
}

impl Game {
    fn new(land: Land) -> Self {
        let c = content();
        let mut a = Animals::new(Rules::new(&c, 1).unwrap());
        a.add(&c, HORSE, kind(&c, "riding_horse"), RED, Pos::new(0, land.height(0, 0), 0), 0);
        a.add(&c, CART, kind(&c, "cargo_rope"), RED, Pos::new(5000, land.height(5000, 0), 0), 0);
        Self { c, land, a, now: 0 }
    }
    fn mount(
        &mut self,
        entity: EntityId,
        player: PlayerId,
        team: TeamId,
        pos: Pos,
    ) -> Result<Option<(PlayerId, Pos)>, Refusal> {
        self.a.mount(entity, (player, team, pos), &|_| true, &self.land, &self.land)
    }
    fn ridden(land: Land) -> Self {
        let mut g = Self::new(land);
        assert_eq!(g.mount(HORSE, ANN, RED, g.horse().pos), Ok(None));
        g
    }
    fn hurt(&mut self, entity: EntityId, points: u32) -> Option<Outcome> {
        self.a.hurt(&self.c, entity, points, &self.land, &self.land)
    }
    fn run(&mut self, steps: u32, reins: Reins) -> Vec<Outcome> {
        let mut all = vec![];
        for _ in 0..steps {
            all.extend(self.a.step(&self.c, self.now, &|_| Some(reins), &self.land, &self.land));
            self.now += 1;
        }
        all
    }
    fn horse(&self) -> &Mount {
        self.a.get(HORSE).unwrap()
    }
}

#[test]
fn gallops_trots_and_stops() {
    let mut g = Game::ridden(flat(vec![]));
    for (reins, metres) in [(GALLOP, 14), (TROT, 7)] {
        g.run(240, reins);
        let before = g.horse().pos;
        g.run(60, reins);
        let way = g.horse().pos.z - before.z;
        assert!((way - metres * 1000).abs() <= 10, "{way}");
        assert_eq!(g.horse().pos.x, 0);
    }
    g.run(240, GALLOP);
    let before = g.horse().pos;
    g.run(180, Reins::default());
    let way = g.horse().pos.z - before.z;
    assert!((8000..14_000).contains(&way), "from a gallop to a stand in {way} mm");
    assert_eq!(g.horse().gait.speed, 0);
}

#[test]
fn a_marsh_halves_a_gallop() {
    let mut g = Game::ridden(Land { soft: true, ..flat(vec![]) });
    g.run(240, GALLOP);
    let before = g.horse().pos;
    g.run(60, GALLOP);
    assert!((g.horse().pos.z - before.z - 7000).abs() <= 10);
}

#[test]
fn turns_wider_the_faster_it_goes() {
    let width = |reins: Reins| {
        let mut g = Game::ridden(flat(vec![]));
        g.a.remove(CART);
        g.run(300, reins);
        let (mut low, mut high) = (i32::MAX, i32::MIN);
        for _ in 0..2000 {
            // The rider keeps looking to the right of the head.
            let turn = g.horse().gait.heading.wrapping_add(7000);
            g.run(1, Reins { turn, ..reins });
            low = low.min(g.horse().pos.x);
            high = high.max(g.horse().pos.x);
        }
        high - low
    };
    let (trot, gallop) = (width(TROT), width(GALLOP));
    assert!(trot > 3000 && gallop > 2 * trot && gallop < 60_000, "{trot} {gallop}");
}

#[test]
fn nothing_thin_is_jumped_over_and_stairs_are_too_high() {
    for (what, solid, passes) in [
        ("a thin wall", wall((-3000, 0, 40_000), (3000, 3000, 40_050)), false),
        ("stairs", wall((-3000, 0, 40_000), (3000, 500, 50_000)), false),
        ("a kerb", wall((-3000, 0, 40_000), (3000, 250, 50_000)), true),
        ("a low bridge", wall((-3000, 2300, 40_000), (3000, 2500, 50_000)), false),
        ("a high bridge", wall((-3000, 2400, 40_000), (3000, 2600, 50_000)), true),
    ] {
        let mut g = Game::ridden(flat(vec![solid]));
        g.run(600, GALLOP);
        let z = g.horse().pos.z;
        assert_eq!(z > 60_000, passes, "{what}: {z}");
        assert!(passes || (39_800..=40_000).contains(&(z + 700)), "{what}: {z}");
    }
}

#[test]
fn steep_land_stops_it() {
    let mut g = Game::ridden(Land { height: |_, z| (z - 20_000).max(0) * 2, solids: vec![], water: None, soft: false });
    g.run(600, GALLOP);
    assert!(g.horse().pos.z < 21_000, "{:?}", g.horse().pos);
    let mut g = Game::ridden(Land { height: |_, z| (z - 20_000).max(0) / 2, solids: vec![], water: None, soft: false });
    g.run(600, GALLOP);
    assert!(g.horse().pos.z > 60_000, "{:?}", g.horse().pos);
}

#[test]
fn who_may_mount() {
    let mut g = Game::new(flat(vec![wall((1500, 0, -5000), (1600, 3000, 5000))]));
    let near = Pos::new(-1000, 0, 0);
    assert_eq!(g.mount(HORSE, ANN, BLUE, near), Err(Refusal::NotYours {}));
    assert_eq!(g.mount(EntityId(99), ANN, RED, near), Err(Refusal::NoSuchThing {}));
    assert_eq!(g.mount(HORSE, ANN, RED, Pos::new(0, 0, 3001)), Err(Refusal::TooFar {}));
    assert_eq!(g.mount(HORSE, ANN, RED, Pos::new(2000, 0, 0)), Err(Refusal::Blocked {}));
    assert_eq!(g.mount(HORSE, ANN, RED, near), Ok(None));
    assert_eq!(g.a.held_by(ANN), Some(HORSE));
    assert_eq!(g.mount(HORSE, BEN, RED, near), Err(Refusal::Busy {}));
    assert_eq!(g.mount(CART, ANN, RED, Pos::new(5000, 0, 0)), Err(Refusal::Busy {}));
    assert_eq!(g.a.check_remove(&g.c, HORSE, RED), Err(Refusal::Busy {}));
    // Ann's connection is gone: a teammate takes the horse, and she stands beside it.
    let taken = g.a.mount(HORSE, (BEN, RED, near), &|p| p != ANN, &g.land, &g.land);
    assert_eq!(taken, Ok(Some((ANN, Pos::new(-1100, 0, 0)))));
    assert_eq!((g.a.held_by(ANN), g.a.held_by(BEN)), (None, Some(HORSE)));
}

#[test]
fn getting_off_never_leads_through_a_wall() {
    // Walls close by on the left and the right, a thin one behind.
    let mut walls = vec![
        wall((-900, 0, -3000), (-800, 3000, 3000)),
        wall((800, 0, -3000), (900, 3000, 3000)),
        wall((-900, 0, -900), (900, 3000, -800)),
    ];
    let mut g = Game::ridden(flat(walls.clone()));
    assert_eq!(g.a.dismount(ANN, &g.land, &g.land), Ok(Pos::new(0, 0, 1100)));
    assert_eq!(g.a.dismount(ANN, &g.land, &g.land), Err(Refusal::NotPossibleHere {}));
    // Closed on all sides: right where the horse stands.
    walls.push(wall((-900, 0, 800), (900, 3000, 900)));
    let mut g = Game::ridden(flat(walls));
    assert_eq!(g.a.dismount(ANN, &g.land, &g.land), Ok(Pos::default()));
}

#[test]
fn without_a_connection_or_a_rider_it_stops_and_waits() {
    let mut g = Game::ridden(flat(vec![]));
    g.run(240, GALLOP);
    for _ in 0..180 {
        g.a.step(&g.c, g.now, &|_| None, &g.land, &g.land);
        g.now += 1;
    }
    assert_eq!((g.horse().gait.speed, g.horse().rider), (0, Some(ANN)));
    let waits = g.horse().pos;
    g.a.dismount(ANN, &g.land, &g.land).unwrap();
    g.run(600, GALLOP);
    assert_eq!(g.horse().pos, waits);
}

#[test]
fn a_hurt_horse_lies_down_and_gets_up() {
    let mut g = Game::ridden(flat(vec![]));
    assert_eq!(g.a.may_open(HORSE, BLUE), Err(Refusal::NotYours {}));
    assert_eq!(g.hurt(HORSE, 100), None);
    g.run(60 * 60, Reins::default());
    // 50 points were left, and 15 heal in a minute.
    assert_eq!(g.horse().health, 65 * POINT);
    let down = Outcome::Down { entity: HORSE, rider: Some((ANN, Pos::new(-1100, 0, 0))) };
    assert_eq!(g.hurt(HORSE, 100), Some(down));
    assert_eq!(g.hurt(HORSE, 100), None);
    assert_eq!(g.a.may_open(HORSE, BLUE), Ok(()));
    assert_eq!(g.mount(HORSE, ANN, RED, Pos::default()), Err(Refusal::Busy {}));
    assert_eq!(g.a.check_remove(&g.c, HORSE, RED), Err(Refusal::Busy {}));
    assert_eq!(g.run(60 * 60 - 1, GALLOP), []);
    assert_eq!(g.run(1, GALLOP), [Outcome::Up { entity: HORSE }]);
    assert_eq!((g.horse().health, g.horse().down), (150 * POINT, 0));
    assert_eq!(g.a.may_open(HORSE, BLUE), Err(Refusal::NotYours {}));
    // A hand cart can't be hurt.
    assert_eq!(g.hurt(CART, 1000), None);
}

#[test]
fn a_deep_fall_throws_the_rider() {
    let ledge = |deep: i32| wall((-5000, -deep, -5000), (5000, 0, 5000));
    let mut g = Game::new(Land { height: |_, _| -3000, solids: vec![ledge(3000)], water: None, soft: false });
    // Starts on the ledge and not on the land below it.
    let on = |g: &mut Game| {
        g.a.remove(HORSE);
        g.a.add(&g.c, HORSE, kind(&g.c, "riding_horse"), RED, Pos::default(), 0);
        g.mount(HORSE, ANN, RED, Pos::default()).unwrap();
    };
    on(&mut g);
    assert_eq!(g.run(600, GALLOP), []);
    assert_eq!((g.horse().pos.y, g.horse().health), (-3000, 150 * POINT));
    let mut g = Game::new(Land { height: |_, _| -30_000, solids: vec![ledge(30_000)], water: None, soft: false });
    on(&mut g);
    let outcomes = g.run(600, GALLOP);
    assert!(matches!(outcomes[..], [Outcome::Down { rider: Some((ANN, _)), .. }]), "{outcomes:?}");
}

#[test]
fn a_horse_swims_and_a_cart_walks_on_the_bed() {
    let mut g = Game::new(Land { height: river, solids: vec![], water: Some(WATER), soft: false });
    g.mount(HORSE, ANN, RED, g.a.get(HORSE).unwrap().pos).unwrap();
    g.mount(CART, BEN, RED, g.a.get(CART).unwrap().pos).unwrap();
    let (mut swam, mut deepest, mut fastest) = (0, 0, 0);
    for _ in 0..60 * 60 {
        assert!(g.run(1, GALLOP).is_empty(), "nobody is hurt");
        let (horse, cart) = (g.a.get(HORSE).unwrap(), g.a.get(CART).unwrap());
        if horse.pos.z > 60_000 && horse.pos.z < 65_000 {
            (swam, fastest) = (swam + 1, fastest.max(horse.gait.mm_per_s(1)));
            assert_eq!(horse.pos.y, WATER - 1500);
        }
        deepest = deepest.min(cart.pos.y);
    }
    let there = g.a.get(HORSE).unwrap().pos;
    assert!(there.z > 90_000 && there.y == 0, "{there:?}");
    assert!(swam > 60 && fastest <= 3000, "{swam} steps at {fastest}");
    assert_eq!(deepest, -5500);
}

#[test]
fn a_skiff_is_rowed_on_water_and_pushed_on_land() {
    let mut g = Game::new(Land { height: river, solids: vec![], water: Some(WATER), soft: false });
    let (skiff, id) = (kind(&g.c, "skiff"), EntityId(9));
    let limits = g.a.limits(&g.c, skiff);
    let put = |z| ff_animals::put_down(&g.c, &limits, skiff, Pos::new(-50_000, -5500, z), &g.land);
    assert_eq!(put(0), None, "not on dry land");
    let pos = put(60_000).unwrap();
    assert_eq!(pos.y, WATER - 250);
    g.a.add(&g.c, id, skiff, RED, pos, 16_384);
    // From the bed below, but not from the bank.
    let bed = Pos { y: -5500, ..pos };
    assert_eq!(g.mount(id, ANN, RED, Pos { z: 50_000, ..bed }), Err(Refusal::TooFar {}));
    assert_eq!(g.mount(id, ANN, RED, bed), Ok(None));
    g.run(600, Reins { turn: 16_384, ..GALLOP });
    let rowed = g.a.get(id).unwrap();
    assert_eq!((rowed.pos.y, rowed.gait.mm_per_s(1)), (WATER - 250, 6999));
    // Onto the bank it runs aground and is only pushed from there.
    g.run(1200, GALLOP);
    let aground = g.a.get(id).unwrap();
    assert!(aground.pos.z > 79_000 && aground.gait.mm_per_s(1) <= 800, "{aground:?}");
    assert_eq!(aground.pos.y, river(0, aground.pos.z));
}

#[test]
fn a_called_horse_comes_around_corners() {
    let mut g = Game::new(flat(vec![]));
    let corners = |_| vec![(20_000, 0), (20_000, 30_000), (0, 30_000)];
    let me = Pos::new(0, 0, 30_000);
    assert_eq!(g.a.call(&g.c, BLUE, me, 100_000, &corners), Err(Refusal::NoSuchThing {}));
    assert_eq!(g.a.call(&g.c, RED, me, 20_000, &corners), Err(Refusal::TooFar {}));
    assert_eq!(g.a.call(&g.c, RED, me, 100_000, &corners), Ok(HORSE));
    let mut east = 0;
    for _ in 0..60 * 30 {
        g.run(1, Reins::default());
        east = east.max(g.a.get(HORSE).unwrap().pos.x);
    }
    let horse = g.a.get(HORSE).unwrap();
    assert!(east > 18_000 && horse.pos.within(me, 4000) && horse.gait.speed == 0, "{east}: {horse:?}");
    // Whoever gets on it in between has it.
    g.a.call(&g.c, RED, Pos::new(0, 0, 0), 100_000, &|_| vec![(0, 0)]).unwrap();
    g.mount(HORSE, ANN, RED, g.a.get(HORSE).unwrap().pos).unwrap();
    let before = g.a.get(HORSE).unwrap().pos;
    g.run(120, Reins::default());
    assert!(g.a.get(HORSE).unwrap().pos.within(before, 1000));
}

#[test]
fn four_ride_along() {
    let mut g = Game::new(flat(vec![]));
    let train = EntityId(50);
    for n in 0..4 {
        assert_eq!(g.a.board(PlayerId(10 + n), train), Ok(()));
    }
    assert_eq!(g.a.board(PlayerId(14), train), Err(Refusal::NoRoom {}));
    assert_eq!(g.a.board(PlayerId(12), EntityId(51)), Err(Refusal::Busy {}));
    let seats: Vec<_> = g.a.aboard().map(|(p, _, seat)| (p.0, seat)).collect();
    assert_eq!(seats, [(10, 0), (11, 1), (12, 2), (13, 3)]);
    assert_eq!(g.a.leave(PlayerId(11)), Some(train));
    assert_eq!(g.a.board(PlayerId(11), train), Err(Refusal::Busy {}), "not in the same moment");
    assert!(!g.a.carries(PlayerId(11)) && g.a.carries(PlayerId(12)));
}

#[test]
fn a_new_one_needs_free_ground() {
    let mut g = Game::new(flat(vec![wall((9000, 0, 9000), (9500, 3000, 9500))]));
    let horse = kind(&g.c, "riding_horse");
    let check = |g: &Game, kind, pos| g.a.check_add(&g.c, kind, RED, pos, &g.land, &g.land);
    let free = Pos::new(20_000, 0, 0);
    assert_eq!(check(&g, horse, free), Ok(()));
    for taken in [(1000, 0, 1000), (9800, 0, 9200), (20_000, -1, 0), (200_001, 0, 0)] {
        let pos = Pos::new(taken.0, taken.1, taken.2);
        assert_eq!(check(&g, horse, pos), Err(Refusal::Blocked {}), "{taken:?}");
    }
    assert_eq!(check(&g, TransportId(999), free), Err(Refusal::NoSuchThing {}));
    for (n, t) in g.c.transports.iter().enumerate() {
        let mount = ["riding_horse", "cargo_rope", "skiff", "clockwork_hound", "steam_wagon", "airship"]
            .contains(&t.id.as_str());
        assert_eq!(check(&g, TransportId(n as u16), free).is_ok(), mount, "{}", t.id);
    }
    assert_eq!(g.a.remove(HORSE).map(|m| m.team), Some(RED));
    assert_eq!(check(&g, horse, Pos::new(1000, 0, 1000)), Ok(()));
    // A team can have only so many. That doesn't count against others.
    for n in 0..15 {
        g.a.add(&g.c, EntityId(100 + n), horse, RED, Pos::new(0, 0, 50_000), 0);
    }
    assert_eq!(check(&g, horse, free), Err(Refusal::NoRoom {}));
    assert_eq!(g.a.check_add(&g.c, horse, BLUE, free, &g.land, &g.land), Ok(()));
}

#[test]
fn luggage_is_all_or_nothing() {
    let c = content();
    let item = |id| c.find_item(id).unwrap();
    let (iron, water) = (item("iron_bar"), item("water"));
    let stack = c.item(iron).unwrap().stack;
    let mut l = Luggage::new(2);
    assert_eq!(l.put(&c, &vec![(iron, stack), (iron, stack)]), Ok(()));
    let full = l.clone();
    assert_eq!(l.put(&c, &vec![(iron, 1)]), Err(Refusal::NoRoom {}));
    assert_eq!(l.put(&c, &vec![(iron, u32::MAX)]), Err(Refusal::NoRoom {}));
    assert_eq!(l.put(&c, &vec![(water, 1)]), Err(Refusal::NotPossibleHere {}));
    assert_eq!(l.put(&c, &vec![(ItemId(u16::MAX), 1)]), Err(Refusal::NoSuchThing {}));
    assert_eq!(l.take(&vec![(iron, stack), (iron, stack + 1)]), Err(Refusal::NotEnoughItems {}));
    assert_eq!(l, full);
    assert_eq!(l.take(&vec![(iron, stack), (iron, stack - 1)]), Ok(()));
    assert_eq!((l.count(iron), l.used(&c)), (1, 1));
    assert_eq!(l.take(&vec![(iron, 1)]), Ok(()));
    assert_eq!((l.items().count(), l.used(&c)), (0, 0));
}

/// Steps and slopes, with boxes of all sizes on, in and above them.
fn wild(rng: &mut Rng) -> Land {
    fn height(x: i32, z: i32) -> i32 {
        i32::from(x.abs() > 8000 || z.abs() > 8000) * ((x / 300 % 7 * 60) + z / 9).max(0)
    }
    let mut v = |low: i32, high: i32| low + rng.below((high - low) as u64) as i32;
    let mut solids = vec![];
    for _ in 0..120 {
        let (x, y, z) = (v(-30_000, 30_000), v(-1000, 5000), v(-30_000, 30_000));
        solids.push(wall((x, y, z), (x + v(20, 6000), y + v(100, 3000), z + v(20, 6000))));
    }
    let starts = [body(Pos::default(), 1), body(Pos::new(5000, 0, 0), 1)];
    solids.retain(|b| starts.iter().all(|s| !b.overlaps(s)));
    Land { height, solids, water: None, soft: false }
}

/// After every step nothing stands in a solid or below the land, and a save in between
/// changes nothing.
#[test]
fn random_rides_stay_out_of_everything() {
    let mut far = 0;
    for seed in 0..30 {
        let mut rng = Rng::new(seed, "rides");
        let mut g = Game::ridden(wild(&mut rng));
        g.mount(CART, BEN, RED, Pos::new(5000, 0, 0)).unwrap();
        let mut reins = GALLOP;
        for step in 0..3000 {
            if rng.below(40) == 0 {
                reins = Reins {
                    climb: 0,
                    pct: 100,
                    right: rng.below(256) as u8 as i8,
                    forward: rng.below(128) as i8,
                    turn: rng.below(65_536) as u16,
                    sprint: rng.below(3) > 0,
                };
            }
            let free = |space: &Box3| {
                g.land.solids(space, &mut |b| panic!("seed {seed} step {step}: {space:?} inside {b:?}"));
            };
            let outcomes = g.a.step(&g.c, step, &|_| Some(reins), &g.land, &g.land);
            for outcome in outcomes {
                if let Outcome::Down { rider: Some((_, p)), .. } = outcome {
                    free(&wall((p.x - 300, p.y, p.z - 300), (p.x + 300, p.y + 1800, p.z + 300)));
                }
            }
            for (id, m) in g.a.all() {
                assert!(m.pos.y >= g.land.height(m.pos.x, m.pos.z), "seed {seed} step {step} {id:?}");
                free(&body(m.pos, 1));
            }
            if step % 500 == 0 {
                let mut bytes = vec![];
                g.a.write(&mut bytes);
                assert_eq!(read(&g.c, &bytes).as_ref(), Ok(&g.a));
            }
        }
        let p = g.horse().pos;
        far += i32::from(p.x.abs().max(p.z.abs()) > 10_000);
    }
    assert!(far > 10, "only {far} of 30 horses got away from their start");
}

fn read(c: &Content, bytes: &[u8]) -> Result<Animals, ff_base::Bad> {
    let mut r = Reader::new(bytes);
    let animals = Animals::read(Rules::new(c, 1).unwrap(), c, 9, &mut r)?;
    r.end().map(|()| animals)
}

#[test]
fn a_floor_that_goes_away_is_noticed() {
    let mut g = Game::new(flat(vec![wall((-2000, 0, -2000), (2000, 2000, 2000))]));
    let horse = kind(&g.c, "riding_horse");
    g.a.add(&g.c, HORSE, horse, RED, Pos::new(0, 2000, 0), 0);
    g.run(100, Reins::default());
    assert_eq!(g.horse().pos.y, 2000);
    g.land.solids.clear();
    g.run(120, Reins::default());
    assert_eq!(g.horse().pos.y, 0);
}

#[test]
fn damaged_bytes_are_refused_or_read_but_never_panic() {
    let mut g = Game::ridden(flat(vec![]));
    let mut luggage = g.horse().luggage.clone();
    luggage.put(&g.c, &vec![(g.c.find_item("iron_bar").unwrap(), 250)]).unwrap();
    g.a.set_luggage(HORSE, luggage);
    g.run(50, GALLOP);
    assert_eq!(g.a.inside().values().sum::<u64>(), 250);
    let mut good = vec![];
    g.a.write(&mut good);
    assert_eq!(read(&g.c, &good).as_ref(), Ok(&g.a));
    for n in 0..good.len() {
        assert!(read(&g.c, &good[..n]).is_err());
    }
    let mut rng = Rng::new(5, "damage");
    let mut accepted = 0;
    for _ in 0..20_000 {
        let mut bytes = good.clone();
        for _ in 0..=rng.below(3) {
            let at = rng.below(bytes.len() as u64) as usize;
            bytes[at] = rng.below(256) as u8;
        }
        if let Ok(mut a) = read(&g.c, &bytes) {
            // Whatever is accepted can be written the same way and played on.
            accepted += 1;
            let mut again = vec![];
            a.write(&mut again);
            assert_eq!(read(&g.c, &again).as_ref(), Ok(&a));
            for now in 0..40 {
                a.step(&g.c, now, &|_| Some(GALLOP), &g.land, &g.land);
            }
        }
    }
    assert!(accepted > 100, "{accepted}");
}

#[test]
fn a_missing_number_is_named() {
    let mut c = content();
    c.balance.remove("horse_health");
    assert!(Rules::new(&c, 1).unwrap_err().contains("horse_health"));
    c.balance.insert("horse_health".into(), -1);
    assert!(Rules::new(&c, 1).unwrap_err().contains("horse_health"));
}

/// A client takes the same steps ahead of the server's answer.
#[test]
fn the_riders_own_steps_are_the_servers() {
    let mut g = Game::ridden(flat(vec![wall((-9000, 0, 30_000), (3000, 3000, 30_500))]));
    let limits = Rules::new(&g.c, 1).unwrap().limits(&g.c, g.horse().kind);
    let (mut pos, mut gait) = (g.horse().pos, g.horse().gait);
    for step in 0..600_u16 {
        let reins = Reins { turn: step * 40, ..GALLOP };
        g.run(1, reins);
        ride(&mut pos, &mut gait, &reins, &limits, &g.land, &g.land);
        assert_eq!((pos, gait), (g.horse().pos, g.horse().gait));
    }
}

/// At a gallop down (and up) land of all slopes, with things standing on it.
#[test]
fn a_gallop_on_steep_land_never_ends_in_a_solid() {
    struct Hill(i32, Vec<Box3>);
    impl Ground for Hill {
        fn height(&self, _: i32, z: i32) -> i32 {
            100_000 - (i64::from(z) * i64::from(self.0) / 1000) as i32
        }
        fn inside(&self, _: i32, _: i32) -> bool {
            true
        }
    }
    impl Solids for Hill {
        fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
            self.1.iter().filter(|b| b.overlaps(area)).for_each(each);
        }
    }
    let c = content();
    let mut limits = Rules::new(&c, 1).unwrap().limits(&c, kind(&c, "riding_horse"));
    let mut rng = Rng::new(5, "hills");
    for run in 0..6000 {
        // Also at the most that the rules allow, 40 m/s.
        limits.fastest = [15_291_733, 43_690_666][run % 2];
        let slope = [-800, -300, 0, 500, 1000, 1500, 2000, 3000, 3800][rng.below(9) as usize];
        let mut v = |low: i32, high: i32| low + rng.below((high - low) as u64) as i32;
        let mut hill = Hill(slope, vec![]);
        for _ in 0..12 {
            let (x, z) = (v(-2000, 2000), v(1500, 13_500));
            let y = hill.height(x, z) + v(-900, 600);
            hill.1.push(Box3::standing(Pos::new(x, y, z), Pos::new(2000, v(200, 1400), v(200, 1700)), 0));
        }
        let mut pos = Pos::new(0, hill.height(0, 0), 0);
        let mut gait = ff_animals::Gait { speed: limits.fastest, ..Default::default() };
        for step in 0..70 {
            ride(&mut pos, &mut gait, &GALLOP, &limits, &hill, &hill);
            let inside = hill.1.iter().any(|b| b.overlaps(&body(pos, 1))) || pos.y < hill.height(pos.x, pos.z);
            assert!(!inside, "slope {slope} run {run} step {step}: {pos:?}");
        }
    }
}

#[test]
fn a_new_one_is_never_put_into_the_air() {
    let g = Game::new(flat(vec![wall((20_600, 0, -100), (21_000, 2000, 100))]));
    let horse = kind(&g.c, "riding_horse");
    let check = |y| g.a.check_add(&g.c, horse, RED, Pos::new(20_000, y, 0), &g.land, &g.land);
    assert_eq!([check(0), check(2000), check(2300)], [Err(Refusal::Blocked {}), Ok(()), Ok(())]);
    assert!([check(2301), check(5000)].iter().all(|c| *c == Err(Refusal::Blocked {})));
}

#[test]
fn getting_on_again_takes_a_moment_and_no_climbing() {
    let mut g = Game::ridden(flat(vec![]));
    let at = g.horse().pos;
    g.a.dismount(ANN, &g.land, &g.land).unwrap();
    for step in 0..60 {
        assert_eq!(g.mount(HORSE, ANN, RED, at), Err(Refusal::Busy {}), "{step}");
        g.run(1, Reins::default());
    }
    let above = |y| Pos { y, ..at };
    assert_eq!(g.mount(HORSE, ANN, RED, above(1001)), Err(Refusal::TooFar {}));
    assert_eq!(g.mount(HORSE, ANN, RED, above(1000)), Ok(None));
}

#[test]
fn a_hurt_one_heals_before_it_is_given_back() {
    let mut g = Game::new(flat(vec![]));
    g.hurt(HORSE, 1);
    assert_eq!(g.a.check_remove(&g.c, HORSE, RED).err(), Some(Refusal::Busy {}));
    g.run(4 * 60, Reins::default());
    assert!(g.a.check_remove(&g.c, HORSE, RED).is_ok());
}

#[test]
fn the_highest_speed_has_a_number() {
    let gait = ff_animals::Gait { speed: 43_690_666, ..Default::default() };
    assert_eq!((gait.possible(1), gait.mm_per_s(1)), (true, 39_999));
}

#[test]
fn an_airship_passes_over_walls_but_not_into_closed_air() {
    let mut g = Game::new(flat(vec![wall((-50_000, 0, 20_000), (50_000, 8000, 21_000))]));
    let ship = EntityId(9);
    g.a.remove(HORSE);
    g.a.remove(CART);
    g.a.add(&g.c, ship, kind(&g.c, "airship"), RED, Pos::new(0, 0, 0), 0);
    assert_eq!(g.mount(ship, ANN, RED, Pos::new(0, 0, 0)), Ok(None));
    let item = g.c.find_item("charcoal").unwrap();
    let mut load = Luggage::new(16);
    load.put(&g.c, &vec![(item, 20)]).unwrap();
    g.a.set_luggage(ship, load);
    g.run(900, Reins { climb: 1, ..Reins::default() });
    assert!(g.a.get(ship).unwrap().pos.y > 20_000);
    // Closed from 60 m on, for its team alone.
    let barred = |team: TeamId, _: Pos, (_, z): (i32, i32)| team == RED && z > 60_000;
    for _ in 0..1800 {
        g.a.step_fenced(&g.c, g.now, &|_| Some(GALLOP), &g.land, &g.land, &barred);
        g.now += 1;
    }
    let at = g.a.get(ship).unwrap().pos;
    assert!((55_000..=60_000).contains(&at.z), "over the wall, up to the closed air: {at:?}");
    // And never through a wall that it meets low down.
    let mut low = Game::new(flat(vec![wall((-50_000, 0, 20_000), (50_000, 8000, 21_000))]));
    low.a.remove(HORSE);
    low.a.remove(CART);
    low.a.add(&low.c, ship, kind(&low.c, "airship"), RED, Pos::new(0, 0, 0), 0);
    assert_eq!(low.mount(ship, ANN, RED, Pos::new(0, 0, 0)), Ok(None));
    let mut load = Luggage::new(16);
    load.put(&low.c, &vec![(item, 20)]).unwrap();
    low.a.set_luggage(ship, load);
    low.run(1800, GALLOP);
    assert!(low.a.get(ship).unwrap().pos.z < 20_000);
}

#[test]
fn an_airship_rests_only_where_one_may_get_off_and_building_near_it_does_not_throw_it() {
    // A block that only its envelope reaches: it comes down on it, and one gets off there.
    let block = wall((1200, 0, -500), (1500, 3000, 500));
    let mut g = Game::new(flat(vec![]));
    let ship = EntityId(9);
    g.a.remove(HORSE);
    g.a.remove(CART);
    g.a.add(&g.c, ship, kind(&g.c, "airship"), RED, Pos::new(0, 0, 0), 0);
    assert_eq!(g.mount(ship, ANN, RED, Pos::new(0, 0, 0)), Ok(None));
    // Built beside it while it lies on the ground: it stays where it is, and can leave.
    g.land.solids.push(block);
    g.run(60, Reins::default());
    assert_eq!(g.a.get(ship).unwrap().pos, Pos::new(0, 0, 0));
    assert!(!g.a.aloft(&g.c, ANN, &g.land, &g.land));
    let item = g.c.find_item("charcoal").unwrap();
    let mut load = Luggage::new(16);
    load.put(&g.c, &vec![(item, 20)]).unwrap();
    g.a.set_luggage(ship, load);
    g.run(600, Reins { climb: 1, ..Reins::default() });
    assert!(g.a.get(ship).unwrap().pos.y > 10_000);
    assert!(g.a.aloft(&g.c, ANN, &g.land, &g.land));
    g.run(1200, Reins { climb: -1, ..Reins::default() });
    assert_eq!(g.a.get(ship).unwrap().pos.y, 3000, "on the block");
    assert!(!g.a.aloft(&g.c, ANN, &g.land, &g.land), "what it rests on, one gets off at");
}

/// The land twelve times finer: a horse, its way round a wall and a deer are as on the plain one, twelve times as far.
#[test]
fn on_a_finer_land_everything_goes_the_same_way() {
    use ff_animals::way::{self, Ways};
    use ff_animals::{Wild, WildRules};
    const N: i32 = 12;
    struct Fine<'a>(&'a Land);
    impl Ground for Fine<'_> {
        fn scale(&self) -> i32 {
            N
        }
        fn height(&self, x: i32, z: i32) -> i32 {
            self.0.height(x.div_euclid(N), z.div_euclid(N)) * N
        }
        fn inside(&self, x: i32, z: i32) -> bool {
            self.0.inside(x / N, z / N)
        }
        fn water(&self, x: i32, z: i32) -> Option<i32> {
            self.0.water(x.div_euclid(N), z.div_euclid(N)).map(|w| w * N)
        }
    }
    let big = |p: Pos| Pos::new(p.x * N, p.y * N, p.z * N);
    impl Solids for Fine<'_> {
        fn solids(&self, area: &Box3, each: &mut dyn FnMut(&Box3)) {
            let big = |p: Pos| Pos::new(p.x * N, p.y * N, p.z * N);
            let all = self.0.solids.iter().map(|b| Box3 { low: big(b.low), high: big(b.high) });
            all.filter(|b| b.overlaps(area)).for_each(|b| each(&b));
        }
    }
    let c = content();
    let walls = vec![wall((-3000, 0, 20_000), (6000, 2500, 20_400)), wall((-9000, 0, 9000), (-7000, 250, 12_000))];
    let plain = Land { height: river, solids: walls, water: Some(WATER), soft: false };
    let fine = Fine(&plain);

    let ride = |land: (&dyn Ground, &dyn Solids)| {
        let scale = land.0.scale();
        let mut a = Animals::new(Rules::new(&c, scale).unwrap());
        a.add(&c, HORSE, kind(&c, "riding_horse"), RED, Pos::new(0, 9000 * scale, 0), 0);
        let mut seen = vec![];
        let (mut falls, mut now) = (0, 0);
        assert_eq!(a.mount(HORSE, (ANN, RED, a.get(HORSE).unwrap().pos), &|_| true, land.0, land.1), Ok(None));
        for (steps, reins) in [
            (100, Reins::default()),
            (200, GALLOP),
            (900, Reins { turn: 49_152, ..TROT }),
            (500, GALLOP),
            (200, Reins { turn: 9000, ..GALLOP }),
        ] {
            for _ in 0..steps {
                falls += a.step(&c, now, &|_| Some(reins), land.0, land.1).len();
                now += 1;
            }
            seen.push((a.get(HORSE).unwrap().pos, a.get(HORSE).unwrap().gait.mm_per_s(scale)));
        }
        (seen, falls, a.health_pct(&c, HORSE))
    };
    let (one, other) = (ride((&plain, &plain)), ride((&fine, &fine)));
    assert_eq!((one.1, one.2), (other.1, other.2));
    assert!(one.0.iter().any(|(p, _)| p.z > 40_000), "{one:?}");
    for ((a, speed), (b, fast)) in one.0.iter().zip(&other.0) {
        assert!(big(*a).distance(*b) < 150 * N as u64 && speed.abs_diff(*fast) < 20, "{one:?} {other:?}");
    }

    let (from, to) = ((0, 15_000), (500, 26_000));
    let of = |(x, z): (i32, i32)| (x * N, z * N);
    let way = |land: way::Land, from, to| Ways::default().find(land, from, to).unwrap();
    let (near, far) = (way::Land { ground: &plain, solids: &plain }, way::Land { ground: &fine, solids: &fine });
    let round = way(near, from, to);
    assert!(round.len() > 2);
    assert_eq!(way(far, of(from), of(to)), round.iter().map(|p| of(*p)).collect::<Vec<_>>());

    let wild = |scale| Wild::new(WildRules::new(&c, scale), 7, vec![(1000 * scale, 21_000 * scale); 5], vec![]);
    let (mut few, mut many) = (wild(1), wild(N));
    for step in (0..6000).step_by(50) {
        if step == 2000 {
            few.scare(near, 0, step, (0, 9000), |_, _| true);
            many.scare(far, 0, step, of((0, 9000)), |_, _| true);
        }
        let (a, b) = (few.look(near, 0, step).unwrap(), many.look(far, 0, step).unwrap());
        assert!(a.x.abs_diff(b.x / N) < 150 && a.z.abs_diff(b.z / N) < 150 && a.fleeing == b.fleeing, "{a:?} {b:?}");
    }
}
