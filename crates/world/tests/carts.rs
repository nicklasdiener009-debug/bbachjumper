//! Horse carts between two yards: what they carry in an hour, what they do when a yard is
//! full or the road is blocked, and that no item is ever copied or lost.

mod common;

use common::*;
use ff_animals::carts::{Cart, Phase, Wait, LEAST_TICKS};
use ff_api::*;
use ff_base::{Pos, Rng};
use ff_content::TransportId;

/// A yard where carts load, one 60 m to the east where they unload, and a chest that a
/// belt fills from there.
struct Farm {
    g: Game,
    mine: EntityId,
    home: EntityId,
}

fn afford(g: &mut Game, kind: &BuildKind) {
    let c = g.w.content().clone();
    let cost = match *kind {
        BuildKind::Machine { id } => &c.machine(id).unwrap().build_cost,
        BuildKind::Junction { id } | BuildKind::Vehicle { id } => &c.transport(id).unwrap().build_cost,
        BuildKind::Structure { id } => &c.structure(id).unwrap().build_cost,
    };
    for (item, n) in cost {
        let id = &c.item(*item).unwrap().id;
        while g.has(id) < *n {
            g.conjure(&[id]);
        }
    }
}

fn build(g: &mut Game, id: &str, x: i32, z: i32) -> EntityId {
    let kind = kind(g.w.content(), id);
    afford(g, &kind);
    g.place(id, x, z, 0)
}

const ROAD_MM: i32 = 60_000;

fn farm() -> Farm {
    farm_in(Game::new(easy_content(true)))
}

fn farm_in(mut g: Game) -> Farm {
    let at = g.pos();
    let mine = build(&mut g, "cart_stop", at.x - 30_000 + 12_000, at.z + 14_000);
    g.walk(at.x + 30_000, at.z);
    let home = build(&mut g, "cart_stop", at.x + 12_000 + 30_000, at.z + 14_000);
    let far = |e| g.w.building().solid(e).unwrap().low.x;
    assert_eq!(far(home) - far(mine), ROAD_MM);
    Farm { g, mine, home }
}

fn stop(yard: EntityId, load: bool) -> RouteStop {
    RouteStop { yard, load, only: None, via: vec![], wait: None }
}

impl Farm {
    fn stops(&self) -> Vec<RouteStop> {
        vec![stop(self.mine, true), stop(self.home, false)]
    }
    fn set(&mut self, stops: Vec<RouteStop>) -> Result<EntityId, Refusal> {
        self.g.attempt(PlayerCommand::SetRoute { route: None, stops })?;
        Ok(self.g.w.carts().routes().last().unwrap().0)
    }
    fn cart(&mut self, route: EntityId) -> Result<EntityId, Refusal> {
        let kind = self.g.line("cart");
        afford(&mut self.g, &BuildKind::Vehicle { id: kind });
        self.g.attempt(PlayerCommand::AssignCart { route, kind })?;
        Ok(self.g.w.carts().all().last().unwrap().0)
    }
    fn at(&mut self, yard: EntityId) {
        let low = self.g.w.building().solid(yard).unwrap().low;
        self.g.walk(low.x + 5500, low.z - 3000);
    }
    fn fill(&mut self, yard: EntityId, id: &str, amount: u32) {
        let mut left = amount;
        while left > 0 {
            if self.g.has(id) == 0 {
                self.g.conjure(&[id]);
            }
            let n = self.g.has(id).min(left);
            self.g.act(PlayerCommand::Put { entity: yard, item: self.g.item(id), amount: n });
            left -= n;
        }
    }
    fn get(&self, cart: EntityId) -> &Cart {
        self.g.w.carts().get(cart).unwrap()
    }
    /// Until this holds, but not longer than so many ticks. Every tick, all items are there.
    fn until(&mut self, most: u64, what: &str, good: impl Fn(&Self) -> bool) -> u64 {
        let start = self.g.w.tick();
        while !good(self) {
            assert!(self.g.w.tick() < start + most, "{what}");
            self.g.run(3);
            self.g.assert_balanced();
        }
        self.g.w.tick() - start
    }
}

#[test]
fn a_cart_brings_load_after_load_with_nobody_near() {
    let mut f = farm();
    let mine = f.mine;
    f.at(mine);
    let route = f.set(f.stops()).unwrap();
    let item = f.g.item("iron_ore");
    let load = 40 * f.g.w.content().item(item).unwrap().stack;
    f.fill(mine, "iron_ore", 2 * load);
    let cart = f.cart(route).unwrap();
    let mut mirror = Mirror::new(&f.g.w);
    // The mirror begins with the sites as they are.
    let ticks = f.g.w.tick();
    mirror.start(&f.g.w);
    f.g.w.take_changes();
    f.g.w.apply(&leave(f.g.me)).unwrap();
    let speed = 8000;
    let way = u64::from((ROAD_MM as u64 * 20).div_ceil(speed) < LEAST_TICKS) * LEAST_TICKS;
    assert_eq!(way, 400);
    // 10 s to load, 20 s on the way, 10 s to unload.
    let (inside, home) = (f.g.inside(mine, "iron_ore"), f.home);
    f.until(300, "it doesn't leave", |f| matches!(f.get(cart).phase, Phase::Road { .. }));
    assert_eq!(f.get(cart).luggage.count(item), load);
    assert_eq!(f.g.inside(mine, "iron_ore"), inside - load);
    let took = f.until(1000, "it doesn't arrive", |f| f.g.inside(home, "iron_ore") == load);
    assert_eq!(took, way + 200);
    // From then on one full load for each round: twice the way and two stops.
    let round = f.until(3000, "no second load", |f| f.g.inside(home, "iron_ore") == 2 * load);
    assert_eq!(round, 2 * way + 2 * 200);
    let changes = f.g.w.take_changes();
    assert!(changes.len() >= 4 && f.g.w.tick() > ticks);
    mirror.follow(&f.g.w, changes);
}

#[test]
fn a_save_at_any_moment_changes_nothing() {
    let mut f = farm();
    let mine = f.mine;
    f.at(mine);
    let route = f.set(f.stops()).unwrap();
    f.fill(mine, "iron_ore", 3000);
    f.fill(mine, "plank", 150);
    f.cart(route).unwrap();
    f.g.run(150);
    f.cart(route).unwrap();
    let mut other = loaded(&f.g.w, &f.g.w.sections()).unwrap();
    for step in 0..60 * 130 {
        f.g.w.advance();
        other.advance();
        if step % 97 == 0 {
            other = loaded(&other, &other.sections()).unwrap();
            assert!(other.sections() == f.g.w.sections(), "step {step}");
        }
    }
    assert_eq!(f.g.inside(f.home, "plank"), 150);
    f.g.assert_balanced();
}

#[test]
fn a_full_yard_makes_it_wait_and_nothing_is_lost() {
    let mut f = farm();
    let (mine, home) = (f.mine, f.home);
    f.at(home);
    // One slot is left at home.
    let stack = |f: &Farm, id| f.g.w.content().item(f.g.item(id)).unwrap().stack;
    let planks = 79 * stack(&f, "plank");
    f.fill(home, "plank", planks);
    f.at(mine);
    let route = f.set(f.stops()).unwrap();
    f.fill(mine, "iron_ore", 500);
    let cart = f.cart(route).unwrap();
    let (item, ore) = (f.g.item("iron_ore"), stack(&f, "iron_ore"));
    // It waits a minute to get full, then goes with what it has.
    let waits = f.until(2000, "it doesn't leave", |f| matches!(f.get(cart).phase, Phase::Road { .. }));
    assert!((1400..=1430).contains(&waits), "{waits}");
    f.until(1000, "it doesn't arrive", |f| f.g.inside(home, "iron_ore") == ore);
    f.g.run(60 * 60);
    assert_eq!(f.get(cart).luggage.count(item), 500 - ore);
    assert!(matches!(f.get(cart).phase, Phase::Stop { .. }));
    // Somebody makes room.
    f.at(home);
    f.g.act(PlayerCommand::Take { entity: home, item, amount: ore });
    f.g.act(PlayerCommand::Put { entity: home, item, amount: 1 });
    f.until(200, "it doesn't unload", |f| f.g.inside(home, "iron_ore") == ore);
    f.g.assert_balanced();
}

#[test]
fn a_wall_across_the_road_stops_it_until_it_is_gone() {
    let mut f = farm();
    let (mine, home) = (f.mine, f.home);
    f.at(mine);
    let route = f.set(f.stops()).unwrap();
    let (a, b) = (f.g.w.building().solid(mine).unwrap(), f.g.w.building().solid(home).unwrap());
    let (x, z) = ((a.high.x + b.low.x) / 2, (a.low.z + a.high.z) / 2);
    f.g.walk(x - 4000, z - 9000);
    let kind = kind(f.g.w.content(), "timber_wall");
    afford(&mut f.g, &kind);
    let wall = f.g.place("timber_wall", x, z, 1);
    // A new route doesn't go through it, but around it. Points that a player chose stay.
    f.at(mine);
    let mut through = f.stops();
    through[0].via = vec![Pos::new(x, 0, z)];
    assert_eq!(f.set(through), Err(Refusal::Blocked {}));
    let found = f.set(f.stops()).unwrap();
    assert!(!f.g.w.carts().route(found).unwrap().stops[0].via.is_empty());
    let mut around = f.stops();
    let point = |z| Pos::new(x, -5, z);
    around[0].via = vec![point(z + 12_000)];
    around[1].via = vec![point(z + 12_000)];
    let second = f.set(around).unwrap();
    let height = f.g.w.map().height(x, z + 12_000);
    assert_eq!(f.g.w.carts().route(second).unwrap().stops[0].via[0].y, height);
    // The cart on the old one loads and waits.
    f.fill(mine, "iron_ore", 6000);
    let cart = f.cart(route).unwrap();
    f.g.run(60 * 40);
    assert!(matches!(f.get(cart).phase, Phase::Stop { done: true, .. }), "{:?}", f.get(cart).phase);
    f.g.walk(x - 4000, z - 9000);
    f.g.act(PlayerCommand::Remove { entity: wall });
    f.until(210, "it doesn't go on", |f| matches!(f.get(cart).phase, Phase::Road { .. }));
}

/// The answer to a route must not tell where others have built. The cart finds out.
#[test]
fn a_route_tells_nothing_about_the_walls_of_others() {
    let mut f = farm();
    let (mine, home) = (f.mine, f.home);
    let eve = f.g.join("Eve", 1);
    f.at(mine);
    let (a, b) = (f.g.w.building().solid(mine).unwrap(), f.g.w.building().solid(home).unwrap());
    let (x, z) = ((a.high.x + b.low.x) / 2, (a.low.z + a.high.z) / 2);
    let kind = kind(f.g.w.content(), "timber_wall");
    let ada = std::mem::replace(&mut f.g.me, eve);
    f.g.walk(x - 4000, z - 9000);
    afford(&mut f.g, &kind);
    let wall = f.g.place("timber_wall", x, z, 1);
    f.g.me = ada;
    let route = f.set(f.stops()).unwrap();
    f.fill(mine, "iron_ore", 6000);
    let cart = f.cart(route).unwrap();
    f.g.run(60 * 40);
    assert!(matches!(f.get(cart).phase, Phase::Stop { done: true, .. }), "{:?}", f.get(cart).phase);
    assert_eq!(f.g.try_as(eve, PlayerCommand::Remove { entity: wall }), Ok(()));
    f.until(210, "it doesn't go on", |f| matches!(f.get(cart).phase, Phase::Road { .. }));
    let nothing = PlayerCommand::Take { entity: cart, item: f.g.item("iron_ore"), amount: 0 };
    assert_eq!(f.g.attempt(nothing), Err(Refusal::Invalid {}));
}

#[test]
fn only_the_own_team_and_only_at_a_yard() {
    let mut f = farm();
    let (mine, home) = (f.mine, f.home);
    let eve = f.g.join("Eve", 1);
    f.at(mine);
    let stops = f.stops();
    let set = |stops: &[RouteStop]| PlayerCommand::SetRoute { route: None, stops: stops.to_vec() };
    assert_eq!(f.g.try_as(eve, set(&stops)), Err(Refusal::NotYours {}));
    assert_eq!(f.set(vec![stops[0].clone()]), Err(Refusal::Invalid {}));
    assert_eq!(f.set(vec![stops[0].clone(), stop(mine, false)]), Err(Refusal::Invalid {}));
    assert_eq!(f.set(vec![stops[0].clone(), stop(EntityId(999), false)]), Err(Refusal::NoSuchThing {}));
    assert_eq!(f.set(vec![stops[0].clone(); 9]), Err(Refusal::Invalid {}));
    let mut far = stops.clone();
    far[0].via = vec![Pos::new(i32::MAX, 0, i32::MIN)];
    assert_eq!(f.set(far), Err(Refusal::Blocked {}));
    let here = f.g.pos();
    let chest = build(&mut f.g, "chest", here.x, here.z - 8000);
    assert_eq!(f.set(vec![stops[0].clone(), stop(chest, false)]), Err(Refusal::NotPossibleHere {}));
    let back = f.g.pos();
    f.g.walk(back.x + 6000, back.z);
    f.g.walk(back.x + 6000, back.z - 40_000);
    assert_eq!(f.set(stops.clone()), Err(Refusal::TooFar {}));
    f.g.walk(back.x + 6000, back.z);
    f.at(mine);

    let route = f.set(stops.clone()).unwrap();
    let kind = f.g.line("cart");
    assert_eq!(f.g.try_as(eve, PlayerCommand::AssignCart { route, kind }), Err(Refusal::NotYours {}));
    assert_eq!(f.g.try_as(eve, PlayerCommand::Remove { entity: route }), Err(Refusal::NotYours {}));
    let horse = f.g.line("riding_horse");
    assert_eq!(f.g.attempt(PlayerCommand::AssignCart { route, kind: horse }), Err(Refusal::NotPossibleHere {}));
    let cart = f.cart(route).unwrap();
    // While something depends on it, it stays.
    let other_way = vec![stops[1].clone(), stops[0].clone()];
    let change = PlayerCommand::SetRoute { route: Some(route), stops: other_way };
    for command in [PlayerCommand::Remove { entity: route }, PlayerCommand::Remove { entity: mine }, change.clone()] {
        assert_eq!(f.g.attempt(command.clone()), Err(Refusal::Busy {}), "{command:?}");
    }
    // What is done at the same yards can change while it drives, but only by its own team.
    let mut picky = stops.clone();
    picky[0].wait = Some(5);
    picky[1].wait = Some(LONGEST_WAIT + 1);
    let same_way = |stops: &[RouteStop]| PlayerCommand::SetRoute { route: Some(route), stops: stops.to_vec() };
    assert_eq!(f.g.attempt(same_way(&picky)), Err(Refusal::Invalid {}));
    picky[1].wait = Some(TILL_FULL);
    assert_eq!(f.g.try_as(eve, same_way(&picky)), Err(Refusal::NotYours {}));
    f.g.act(same_way(&picky));
    f.g.act(same_way(&stops));
    assert_eq!(f.g.try_as(eve, PlayerCommand::Remove { entity: cart }), Err(Refusal::NotYours {}));
    for (entity, why) in
        [(mine, Refusal::Busy {}), (route, Refusal::NotPossibleHere {}), (cart, Refusal::NotPossibleHere {})]
    {
        let many = PlayerCommand::RemoveMany { entities: Marked::new(&[entity]).unwrap() };
        assert_eq!(f.g.attempt(many), Err(why));
    }

    // Giving back a loaded cart gives the load.
    let before = f.g.has("copper_ore");
    f.fill(mine, "copper_ore", 70);
    f.until(300, "it doesn't load", |f| f.get(cart).luggage.items().count() == 1);
    f.g.act(PlayerCommand::Remove { entity: cart });
    assert!(f.g.has("copper_ore") >= before + 70 && f.g.has("goods_cart") > 0);
    f.g.act(change);
    f.g.act(PlayerCommand::Remove { entity: route });
    f.g.act(PlayerCommand::Remove { entity: mine });
    f.at(home);
    f.g.act(PlayerCommand::Remove { entity: home });
    f.g.assert_balanced();
}

#[test]
fn one_yard_can_unload_and_load() {
    // Full barrels one way, empty ones back.
    let mut f = farm();
    let (mine, home) = (f.mine, f.home);
    let (ore, plank) = (f.g.item("iron_ore"), f.g.item("plank"));
    let only = |yard, load, item| RouteStop { only: Some(item), ..stop(yard, load) };
    f.at(home);
    f.fill(home, "plank", 90);
    f.at(mine);
    f.fill(mine, "iron_ore", 80);
    let stops = vec![only(mine, true, ore), only(home, false, ore), only(home, true, plank), only(mine, false, plank)];
    let route = f.set(stops).unwrap();
    f.cart(route).unwrap();
    f.until(9000, "planks don't come back", |f| f.g.inside(mine, "plank") == 90);
    assert_eq!((f.g.inside(home, "iron_ore"), f.g.inside(home, "plank")), (80, 0));
}

/// Two players and a stranger load, empty, build and take away at random, while carts drive
/// between three yards. After every command all items are there; a copy that is saved and
/// loaded all the time, and mirrors of the sites, stay equal.
#[test]
fn whatever_players_do_with_carts() {
    let (mut trips, mut done) = (0, 0);
    for seed in 0..6 {
        let mut rng = Rng::new(seed, "carts");
        let mut f = farm();
        let start = f.g.pos();
        let third = build(&mut f.g, "cart_stop", start.x - 14_000, start.z - 12_000);
        let yards = [f.mine, f.home, third];
        let ben = f.g.join("Ben", 0);
        let eve = f.g.join("Eve", 1);
        let players = [f.g.me, ben, eve];
        let kind: TransportId = f.g.line("cart");
        let goods = ["iron_ore", "plank", "goods_cart", "rope", "charcoal"].map(|id| f.g.item(id));
        let mut mirror = Mirror::new(&f.g.w);
        mirror.start(&f.g.w);
        f.g.w.take_changes();
        let mut copy = f.g.w.clone();
        let mut changes = vec![];
        for n in 0..4000 {
            let player = players[rng.below(20) as usize % 3];
            let pick = |rng: &mut Rng, all: &[EntityId]| all.get(rng.below(all.len().max(1) as u64) as usize).copied();
            let yard = yards[rng.below(3) as usize];
            let item = goods[rng.below(5) as usize];
            let amount = 1 + rng.below(400) as u32;
            let routes: Vec<EntityId> = f.g.w.carts().routes().map(|(e, _)| e).collect();
            let carts: Vec<EntityId> = f.g.w.carts().all().map(|(e, _)| e).collect();
            let command = match rng.below(24) {
                0..=5 => PlayerCommand::Put { entity: yard, item, amount },
                6 | 7 => PlayerCommand::Take { entity: yard, item, amount },
                8 | 9 => {
                    let stops = (0..2 + rng.below(3)).map(|_| RouteStop {
                        yard: yards[rng.below(3) as usize],
                        load: rng.below(2) == 0,
                        only: (rng.below(3) == 0).then_some(goods[rng.below(5) as usize]),
                        via: vec![],
                        wait: None,
                    });
                    let stops = stops.collect();
                    let old = pick(&mut rng, &routes).filter(|_| n % 3 == 0);
                    PlayerCommand::SetRoute { route: old, stops }
                }
                10..=12 => match pick(&mut rng, &routes) {
                    Some(route) => PlayerCommand::AssignCart { route, kind },
                    None => stand(),
                },
                13 => match pick(&mut rng, if n % 4 == 0 { &routes } else { &carts }) {
                    Some(entity) => PlayerCommand::Remove { entity },
                    None => stand(),
                },
                14 => PlayerCommand::Remove { entity: yard },
                15 | 16 => {
                    // On to the next yard.
                    let me = f.g.w.players().get(player).unwrap().pos;
                    let part = |d: i32| (d / 200).clamp(-127, 127) as i8;
                    let to = f.g.w.building().solid(yard).map_or(me, |b| b.low.plus(Pos::new(5000, 0, -2500)));
                    PlayerCommand::Move {
                        right: Axis::new(part(to.x - me.x)),
                        forward: Axis::new(part(to.z - me.z)),
                        turn: 0,
                        jump: false,
                        sprint: true,
                    }
                }
                _ => {
                    let id = &f.g.w.content().item(item).unwrap().id;
                    PlayerCommand::CraftByHand { recipe: f.g.recipe(&format!("~{id}")), times: 1 }
                }
            };
            let command = Command::Player { player, command };
            let answer = f.g.w.apply(&command);
            assert_eq!(copy.apply(&command), answer);
            done += i32::from(answer.is_ok());
            for _ in 0..rng.below(40) {
                f.g.w.advance();
                copy.advance();
            }
            assert_eq!(f.g.w.imbalance(), [], "seed {seed}: {command:?}");
            changes.extend(f.g.w.take_changes());
            if n % 50 == 0 {
                mirror.follow(&f.g.w, std::mem::take(&mut changes));
                copy = loaded(&copy, &copy.sections()).unwrap();
                assert!(copy.sections() == f.g.w.sections(), "seed {seed}, command {n}");
                trips += f.g.w.carts().all().filter(|(_, c)| matches!(c.phase, Phase::Road { .. })).count();
            }
        }
    }

    assert!(done > 5000 && trips > 3000, "{done} {trips}");
}

/// Whatever is in a damaged save: it is refused, or can be played on.
#[test]
fn damaged_carts_never_panic() {
    let mut f = farm();
    let mine = f.mine;
    f.at(mine);
    let route = f.set(f.stops()).unwrap();
    f.fill(mine, "iron_ore", 300);
    f.cart(route).unwrap();
    f.g.run(60 * 75);
    f.cart(route).unwrap();
    let good = f.g.w.sections();
    let at = good.iter().position(|s| s.id == 8).unwrap();
    let mut rng = Rng::new(3, "damage");
    let mut accepted = 0;
    for _ in 0..4000 {
        let mut sections = good.clone();
        let bytes = &mut sections[at].bytes;
        for _ in 0..=rng.below(2) {
            let i = rng.below(bytes.len() as u64) as usize;
            bytes[i] = rng.below(256) as u8;
        }
        if let Ok(mut w) = loaded(&f.g.w, &sections) {
            accepted += 1;
            let all: Vec<Cart> = w.carts().all().map(|(_, c)| c.clone()).collect();
            all.iter().for_each(|c| _ = w.carts().place(c, w.tick(), &**w.map()));
            (0..40).for_each(|_| w.advance());
        }
    }
    assert!(accepted > 100, "{accepted}");
}

/// Goods that no stop unloads fill a cart, more than a bag can hold. By hand they come off.
#[test]
fn a_stuck_load_comes_off_by_hand() {
    let mut f = farm();
    let (mine, plank) = (f.mine, f.g.item("plank"));
    f.at(mine);
    let mut stops = f.stops();
    stops[1].only = Some(f.g.item("iron_ore"));
    assert_eq!(f.set(vec![stop(mine, true), stop(f.home, true)]), Err(Refusal::Invalid {}), "it never unloads");
    let route = f.set(stops).unwrap();
    let full = 40 * f.g.w.content().item(plank).unwrap().stack;
    f.fill(mine, "plank", full);
    let cart = f.cart(route).unwrap();
    // It comes round with everything still on it.
    f.until(20 * 120, "loaded", |f| f.get(cart).luggage.count(plank) == full);
    f.until(20 * 300, "leaves", |f| matches!(f.get(cart).phase, Phase::Road { .. }) && f.get(cart).stop == 1);
    let far = PlayerCommand::Take { entity: cart, item: plank, amount: 1 };
    f.until(20 * 60, "far away", |f| {
        f.g.w.carts().place(f.get(cart), f.g.w.tick(), &**f.g.w.map()).distance(f.g.pos()) > 20_000
    });
    assert_eq!(f.g.attempt(far), Err(Refusal::TooFar {}));
    f.until(20 * 900, "back", |f| matches!(f.get(cart).phase, Phase::Stop { .. }) && f.get(cart).stop == 0);
    assert_eq!(f.g.attempt(PlayerCommand::Remove { entity: cart }), Err(Refusal::NoRoom {}));
    let low = f.g.w.building().solid(mine).unwrap().low;
    f.g.walk(low.x + 1000, low.z - 1500);
    let eve = f.g.join("Eve", 1);
    let take = |amount| PlayerCommand::Take { entity: cart, item: plank, amount };
    assert_eq!(f.g.try_as(eve, take(1)), Err(Refusal::NotYours {}));
    assert_eq!(f.g.attempt(take(full + 1)), Err(Refusal::NotEnoughItems {}));
    let before = f.g.has("plank");
    f.g.act(take(100));
    assert_eq!((f.g.has("plank"), f.get(cart).luggage.count(plank)), (before + 100, full - 100));
    f.g.assert_balanced();
}

/// Sixteen carts that waited for one road leave one after the other, on the land.
#[test]
fn carts_leave_one_by_one_and_stay_on_the_land() {
    let mut f = farm();
    f.at(f.mine);
    let mut stops = f.stops();
    stops[0].via = vec![Pos::new(-240_000, 0, 200_000), Pos::new(240_000, 0, -200_000)];
    let route = f.set(stops).unwrap();
    let carts: Vec<_> = (0..16).map(|_| f.cart(route).unwrap()).collect();
    let mut left = std::collections::BTreeSet::new();
    let on_road = |f: &Farm| carts.iter().all(|c| matches!(f.get(*c).phase, Phase::Road { .. }));
    f.until(20 * 200, "all on the road", on_road);
    for c in &carts {
        if let Phase::Road { left: tick, .. } = f.get(*c).phase {
            left.insert(tick);
        }
    }
    assert_eq!(left.len(), 16);
    for _ in 0..50 {
        f.g.run(60);
        for c in &carts {
            let (map, p) = (f.g.w.map(), f.g.w.carts().place(f.get(*c), f.g.w.tick(), &**f.g.w.map()));
            assert_eq!(p.y, map.height(p.x, p.z));
        }
    }
}

/// A guild clock with the road bonus makes the way from or to a yard near it shorter.
#[test]
fn a_clock_makes_carts_faster() {
    let way = |bonus: u8| {
        let mut c = easy_content(true);
        let cart = c.find_transport("cart").unwrap();
        // slow enough that the shortest time for a road doesn't hide it
        c.transports[usize::from(cart.0)].speed_mm_per_s = 1000;
        let spawn = Game::new(c.clone()).pos();
        let clock = &mut c.clocks[0];
        (clock.x, clock.z, clock.reach_mm, clock.strength_pct) = (spawn.x, spawn.z, 60_000, 20);
        let (item, _) = clock.goods[0];
        clock.goods = vec![(item, 1)];
        let mut g = Game::new(c);
        let name = g.w.content().item(item).unwrap().id.clone();
        g.conjure(&[&name]);
        for (bonus, amount) in [(0, 1), (bonus, 0)] {
            g.act(PlayerCommand::GiveForClock { clock: ff_content::ClockId(0), bonus, item, amount });
        }
        let mut f = farm_in(g);
        f.at(f.mine);
        let route = f.set(f.stops()).unwrap();
        f.fill(f.mine, "iron_ore", 40 * f.g.w.content().item(f.g.item("iron_ore")).unwrap().stack);
        let cart = f.cart(route).unwrap();
        f.until(1000, "it doesn't leave", |f| matches!(f.get(cart).phase, Phase::Road { .. }));
        let Phase::Road { left, arrives } = f.get(cart).phase else { unreachable!() };
        arrives - left
    };
    let (usual, quick) = (way(2), way(3));
    assert!(usual >= 1200, "60 m at 1 m/s");
    assert_eq!(quick, (usual * 100).div_ceil(120));
}

/// How long the cart stands at the first yard with so many of a thing in it.
fn stands_for(wait: Option<u16>) -> u64 {
    let mut f = farm();
    let mine = f.mine;
    f.at(mine);
    f.fill(mine, "copper_ore", 10);
    let mut stops = f.stops();
    stops[0].wait = wait;
    let route = f.set(stops).unwrap();
    let cart = f.cart(route).unwrap();
    f.until(4000, "it never leaves", |f| !matches!(f.get(cart).phase, Phase::Stop { .. }))
}

#[test]
fn each_stop_has_its_own_waiting_time() {
    let (at_once, usual, long) = (stands_for(Some(0)), stands_for(None), stands_for(Some(90)));
    assert!(at_once <= LEAST_TICKS + 3, "{at_once}");
    assert!(at_once + 100 < usual && usual + 100 < long, "{at_once} {usual} {long}");
    assert!((1800..2010).contains(&long), "{long}");
}

#[test]
fn till_full_means_till_full_and_the_change_counts_at_once() {
    let mut f = farm();
    let mine = f.mine;
    f.at(mine);
    f.fill(mine, "copper_ore", 10);
    let mut stops = f.stops();
    stops[0].wait = Some(TILL_FULL);
    let route = f.set(stops.clone()).unwrap();
    let cart = f.cart(route).unwrap();
    f.g.run(6000);
    assert!(matches!(f.get(cart).phase, Phase::Stop { .. }));
    assert_eq!(f.g.w.carts().why(f.get(cart)), Some(Wait::Goods));
    // The team thinks again: the cart that stands there leaves.
    stops[0].wait = Some(0);
    f.g.act(PlayerCommand::SetRoute { route: Some(route), stops });
    f.until(60, "it still waits", |f| !matches!(f.get(cart).phase, Phase::Stop { .. }));
}

#[test]
fn the_team_rides_along_and_gets_off_on_free_ground() {
    let mut f = farm();
    let (me, ben) = (f.g.me, f.g.join("Ben", 0));
    let eve = f.g.join("Eve", 1);
    let route = f.set(f.stops()).unwrap();
    let mine = f.mine;
    f.at(mine);
    let cart = f.cart(route).unwrap();
    let mount = PlayerCommand::Mount { entity: cart };
    assert_eq!(f.g.try_as(ben, mount.clone()), Err(Refusal::TooFar {}));
    assert_eq!(f.g.try_as(eve, mount.clone()), Err(Refusal::NotYours {}));
    f.g.act(mount.clone());
    assert_eq!(f.g.attempt(mount), Err(Refusal::Busy {}));
    // The way is that of the cart, and a save in between knows who sits there.
    f.until(4000, "it doesn't leave", |f| matches!(f.get(cart).phase, Phase::Road { .. }));
    let at = |f: &Farm, who| f.g.w.players().get(who).unwrap().pos;
    let mut seen = vec![];
    while matches!(f.get(cart).phase, Phase::Road { .. }) {
        f.g.run(3);
        let place = f.g.w.carts().place(f.get(cart), f.g.w.tick(), &**f.g.w.map());
        assert!(at(&f, me).distance(place) <= 2500, "{:?} {place:?}", at(&f, me));
        seen.push(at(&f, me).x);
    }
    assert!(seen.last().unwrap() - seen[0] > ROAD_MM - 5000, "{seen:?}");
    let saved = loaded(&f.g.w, &f.g.w.sections()).unwrap();
    assert_eq!(saved.animals().aboard().collect::<Vec<_>>(), [(me, cart, 0)]);
    f.g.act(PlayerCommand::Dismount {});
    let off = at(&f, me);
    assert_eq!(off, f.g.w.map().land().on_ground(off.x, off.z));
    let solid = f.g.w.building().solid(f.home).unwrap();
    assert!(!solid.overlaps(&ff_players::body(off, 1)), "it isn't in the fence");
}

#[test]
fn nobody_sits_on_a_cart_that_is_gone_or_goes_to_others() {
    let mut f = farm();
    let (me, ben) = (f.g.me, f.g.join("Ben", 0));
    let route = f.set(f.stops()).unwrap();
    let mine = f.mine;
    f.at(mine);
    let cart = f.cart(route).unwrap();
    f.g.act(PlayerCommand::Mount { entity: cart });
    let low = f.g.w.building().solid(mine).unwrap().low;
    f.g.me = ben;
    f.g.walk(low.x + 5500, low.z - 3000);
    f.g.me = me;
    f.g.try_as(ben, PlayerCommand::Remove { entity: cart }).unwrap();
    f.g.run(3);
    assert!(f.g.w.carts().get(cart).is_none() && !f.g.w.animals().carries(me));
    // Whoever drops out is no longer on it.
    let cart = f.cart(route).unwrap();
    f.g.run(120);
    f.g.act(PlayerCommand::Mount { entity: cart });
    f.g.w.apply(&leave(me)).unwrap();
    f.g.run(3);
    assert!(!f.g.w.animals().carries(me));
}

#[test]
fn a_horse_comes_when_it_is_called() {
    let mut g = Game::new(easy_content(true));
    let ben = g.join("Ben", 0);
    let start = g.pos();
    assert_eq!(g.attempt(PlayerCommand::CallHorse {}), Err(Refusal::NoSuchThing {}));
    let kind = kind(g.w.content(), "riding_horse");
    afford(&mut g, &kind);
    let pos = floor(&g.w, size(g.w.content(), &kind).unwrap(), start.x + 2000, start.z, 0);
    g.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) });
    let horse = g.w.animals().all().last().unwrap().0;
    g.walk(start.x - 40_000, start.z);
    g.try_as(ben, PlayerCommand::CallHorse {}).unwrap();
    g.act(PlayerCommand::CallHorse {});
    g.run(60);
    let saved = loaded(&g.w, &g.w.sections());
    assert_eq!(saved.err(), None);
    g.run(60 * 25);
    let there = g.w.animals().get(horse).unwrap().pos;
    assert!(there.distance(g.pos()) <= 4000, "{there:?} {:?}", g.pos());
    g.act(PlayerCommand::Mount { entity: horse });
    assert_eq!(g.attempt(PlayerCommand::CallHorse {}), Err(Refusal::Busy {}));
}

#[test]
fn carts_wear_a_track_that_others_do_not_learn_of_and_that_grows_over() {
    let mut f = farm();
    let mine = f.mine;
    let eve = f.g.join("Eve", 1);
    f.at(mine);
    let route = f.set(f.stops()).unwrap();
    let item = f.g.item("iron_ore");
    let load = 40 * f.g.w.content().item(item).unwrap().stack;
    f.fill(mine, "iron_ore", 2 * load);
    let cart = f.cart(route).unwrap();
    let here = f.g.pos();
    let team = f.g.w.players().get(f.g.me).unwrap().team;
    let other = f.g.w.players().get(eve).unwrap().team;
    let seen = |w: &ff_world::World, team| w.tracks_around(here, 100_000, team).collect::<Vec<_>>();
    assert_eq!(seen(&f.g.w, team), []);
    // Two loads go home and the cart comes back.
    f.g.run(20 * 200);
    let own = seen(&f.g.w, team);
    let long = own.len() as i32 * TRACK_MM;
    assert!(long >= ROAD_MM * 3 / 4, "{own:?}");
    assert_eq!(seen(&f.g.w, other), []);
    let mut again = loaded(&f.g.w, &f.g.w.sections()).unwrap();
    assert!(again.sections() == f.g.w.sections());
    again.advance();
    // With the cart gone the ground grows over again.
    f.at(mine);
    f.until(2000, "it doesn't come back", |f| matches!(f.get(cart).phase, Phase::Stop { .. }) && f.get(cart).stop == 0);
    f.g.act(PlayerCommand::Remove { entity: cart });
    f.g.run(60 * 60 * 60);
    assert_eq!(seen(&f.g.w, team), []);
}
