//! Opening games over client connections and whole campaigns through the server action log.
//! The campaigns supply repeat batches of proven goods. See docs/playthrough.md.
//!
//! The land is not in git, so it is asked for by name:
//!
//!     FF_MAP=... cargo test --release -p ff-server --test whole_game -- --ignored --nocapture

#[path = "whole_game/campaign.rs"]
mod campaign;
#[path = "common/clocked.rs"]
mod clocked;
mod common;
#[path = "whole_game/shops.rs"]
mod shops;

use common::*;
use ff_api::{Axis, BuildKind, EntityId, Ground, PlayerCommand, Refusal};
use ff_base::Pos;
use ff_client_core::{key, Choice, Felt, Fingers, Shape, Sight, State, Use};
use ff_content::{ItemId, PortKind};
use ff_server::Options;
use ff_terrain::Map;
use std::sync::Arc;

struct Two {
    s: Stage,
    /// Where each thing was put; a client only knows what is near.
    put: std::collections::BTreeMap<EntityId, Pos>,
    /// Where the team starts.
    home: Pos,
    /// The machine and its mill that the two make each sort of thing in.
    shops: std::collections::BTreeMap<String, shops::Shop>,
    /// The benches that things are made at by hand.
    benches: std::collections::BTreeMap<String, EntityId>,
}

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The real content, without what comes out of the dark: these are about building, and who stands about here for
/// hours would be struck down over and over. Strays and wolves have tests of their own.
fn quiet_nights() -> ff_content::Content {
    let mut c = ff_client_core::content().unwrap();
    c.balance.insert("stray_most_per_player".into(), 0);
    c.balance.insert("wolf_every_seconds".into(), 0);
    c
}

fn pack(name: &str) -> Vec<u8> {
    let file = std::env::var(name).unwrap_or_else(|_| panic!("{name} names the map pack"));
    std::fs::read(root().join(file)).unwrap()
}

impl Two {
    fn new(name: &str, content: ff_content::Content, who: &[&str]) -> Self {
        let mut s = Stage::with(name, std::time::Duration::ZERO, content).on_the_clock();
        s.server.take().unwrap().stop().unwrap();
        s.folder = Folder::new(&format!("{name}-real"));
        s.map = Arc::new(Map::from_pack(&s.content, &pack("FF_MAP")).unwrap());
        s.start(Options { new: Some(7), ..open() });
        for who in who {
            s.join(who, 0);
        }
        let home = s.players[0].client.me().pos;
        Self { s, put: Default::default(), home, shops: Default::default(), benches: Default::default() }
    }

    fn feet(&self, who: usize) -> Pos {
        self.s.players[who].client.me().pos
    }

    /// Looks at a place and has the fingers on these keys for one picture.
    fn press(&mut self, who: usize, at: Pos, keys: u32) -> (Sight, Vec<Felt>) {
        let feet = self.feet(who);
        let eye = [f64::from(feet.x), f64::from(feet.y) + 1600.0, f64::from(feet.z)];
        let way = [f64::from(at.x) - eye[0], f64::from(at.y) - eye[1], f64::from(at.z) - eye[2]];
        let long = way.iter().map(|v| v * v).sum::<f64>().sqrt();
        self.s.players[who].client.handle(
            eye,
            way.map(|v| v / long),
            Some(Fingers { held: keys, pressed: keys, raise: 0 }),
            0.017,
        )
    }

    /// Walks as with the keys: straight there, and around what is in the way.
    fn go(&mut self, who: usize, to: Pos, near: i32) {
        let (mut last, mut around) = (self.feet(who), 0);
        for step in 0..60 * 120 {
            // Half a minute and still not there: look for the way round.
            if step % 1800 == 1799 {
                self.way_round(who, to);
            }
            let from = self.feet(who);
            if step % 30 == 29 {
                around = if around == 0 && from.distance(last) < 300 { 4 } else { (around - 1).max(0) };
                last = from;
            }
            let (x, z) = (f64::from(to.x - from.x), f64::from(to.z - from.z));
            let there = x.hypot(z) < f64::from(near);
            if there || step % 6 == 0 {
                let turn = (x.atan2(z) / std::f64::consts::TAU * 65536.0).round() as i32 as u16;
                let turn = if around > 0 { turn.wrapping_add(16384) } else { turn };
                let forward = Axis::new(if there { 0 } else { 127 });
                let go = PlayerCommand::Move { right: Axis::new(0), forward, turn, jump: false, sprint: true };
                self.s.players[who].client.send(go);
            }
            if there {
                return self.s.run(20);
            }
            self.s.frame();
        }
        panic!("{who} never gets from {:?} to {to:?}", self.feet(who));
    }

    /// Tries short runs in eight directions by the players' own walking rules,
    /// best first, and then runs the ones that lead nearer.
    fn way_round(&mut self, who: usize, to: Pos) {
        let world = &self.s.server().game().world;
        let from = self.feet(who);
        // The player of this client is the one that stands where it does.
        let near = world.players().all().min_by_key(|(_, p)| p.pos.distance(from)).unwrap().0;
        let motion = world.players().motion(near).unwrap();
        let far = |p: Pos| p.distance(Pos::new(to.x, p.y, to.z));
        let mut paths = vec![(from, motion, Vec::<u16>::new())];
        let mut queue = std::collections::BinaryHeap::from([(std::cmp::Reverse(far(from)), 0)]);
        let mut seen = std::collections::BTreeSet::new();
        let mut found = vec![];
        while let Some((_, k)) = queue.pop() {
            let (at, motion, path) = paths[k].clone();
            if far(at) + 3000 < far(from) || far(at) < 1500 {
                found = path;
                break;
            }
            if paths.len() > 10_000 {
                break;
            }
            for turn in (0..8).map(|i| i * 8192) {
                let input = ff_players::Input { forward: 127, turn, jump: true, sprint: true, right: 0, crouch: false };
                let (mut p, mut m) = (at, motion);
                for _ in 0..30 {
                    let solid = (&*self.s.map, world.building());
                    ff_players::walk(1, &mut p, &mut m, &input, 100, &*self.s.map, &solid);
                }
                if seen.insert((p.x / 2000, p.z / 2000)) {
                    let mut next = path.clone();
                    next.push(turn);
                    queue.push((std::cmp::Reverse(far(p) + next.len() as u64 * 1800), paths.len()));
                    paths.push((p, m, next));
                }
            }
        }
        for turn in found {
            let forward = Axis::new(127);
            let go = PlayerCommand::Move { right: Axis::new(0), forward, turn, jump: true, sprint: true };
            self.s.players[who].client.send(go);
            self.s.run(30);
        }
    }

    /// How far the nearest place of this kind is.
    fn away(&self, who: usize, kind: &str) -> u64 {
        let resource = self.s.content.find_resource(kind).unwrap();
        let of_kind = self.s.map.surface_deposits().filter(|(_, d)| d.resource == resource);
        of_kind.map(|(_, d)| d.pos.distance(self.feet(who))).min().unwrap_or(u64::MAX)
    }

    /// Gathers by hand with the use key.
    fn gather(&mut self, who: usize, kind: &str, item: &str, amount: u32) {
        let from = self.feet(who);
        let resource = self.s.content.find_resource(kind).unwrap();
        let near = self.s.map.surface_deposits().filter(|(_, d)| d.resource == resource);
        // Not where the player's own machines stand on it.
        let free = near.map(|(_, d)| d.pos).filter(|p| self.put.values().all(|b| b.distance(*p) > 12_000));
        let at = free.min_by_key(|p| p.distance(from)).unwrap();
        println!("{who}: {item} is {} m away", at.distance(from) / 1000);
        self.go(who, at, 2000);
        let (mut sight, _) = self.press(who, at, key::USE);
        // What lies on top is taken up first, as by every player.
        for _ in 0..5 {
            if sight.use_would != Use::PickFind {
                break;
            }
            self.press(who, at, 0);
            self.s.run(60);
            sight = self.press(who, at, key::USE).0;
        }
        assert_eq!(sight.use_would, Use::Gather);
        self.s.until(3600, item, |s| s.players[who].has(item) >= amount);
        println!("{who}: has {item}, tick {}", self.s.server().game().world.tick());
    }

    /// By hand, with everything it is made of.
    fn obtain(&mut self, who: usize, item: &str, amount: u32) {
        let had = self.s.players[who].has(item);
        if had >= amount {
            return;
        }
        let c = self.s.content.clone();
        let id = c.find_item(item).unwrap();
        let ground = c.resources.iter().filter(|r| r.item == id).map(|r| r.id.clone()).next();
        if let Some(kind) = ground {
            let has = |i: ItemId| self.s.players[who].has(&c.item(i).unwrap().id);
            if let Some(tool) = c.by_hand(id, has, &[]).lacks {
                self.obtain(who, &c.item(tool).unwrap().id, 1);
            }
            return self.gather(who, &kind, item, amount);
        }
        // What comes loose where there is no tool yet.
        let loose = |r: &&ff_content::Resource| {
            let has = |i: ItemId| self.s.players[who].has(&c.item(i).unwrap().id);
            c.item(r.item).unwrap().by_tool.is_some_and(|t| t.without == id)
                && c.by_hand(r.item, has, &[]).lacks.is_some()
        };
        let near = c.resources.iter().filter(loose).min_by_key(|r| self.away(who, &r.id));
        if let Some(from) = near.map(|r| r.id.clone()) {
            return self.gather(who, &from, item, amount);
        }
        // The plain recipe carries the name of what it makes: planks of oak, not those of another wood.
        let mut by_hand = c.recipes.iter().filter(|r| r.by_hand && r.outputs[0].0 == id);
        let Some(recipe) = by_hand.clone().find(|r| r.id == item).or_else(|| by_hand.next()) else {
            return self.make(who, item, amount);
        };
        let times = (amount - had).div_ceil(recipe.outputs[0].1);
        self.hold(who, recipe.inputs.iter().map(|(input, n)| (*input, n * times)));
        if let Some(kind) = recipe.hand_at {
            self.walk_to_bench(who, &c.machine(kind).unwrap().id);
            self.hold(who, recipe.inputs.iter().map(|(input, n)| (*input, n * times)));
            self.walk_to_bench(who, &c.machine(kind).unwrap().id);
        }
        let recipe = c.find_recipe(&recipe.id).unwrap();
        self.s.act(who, PlayerCommand::CraftByHand { recipe, times: times as u16 });
        // Skilled hands can have enough before the last one is made. That one would wait for its bench, and all
        // that is made elsewhere after it.
        self.s.until(3600, item, |s| {
            let me = s.players[who].client.player().unwrap();
            s.players[who].has(item) >= amount && s.server().game().world.players().crafting(me).next().is_none()
        });
        println!("{who}: made {amount} {item}, tick {}", self.s.server().game().world.tick());
    }

    /// Some things are made only near their bench: the team's first one of a kind, put up when first needed.
    fn walk_to_bench(&mut self, who: usize, kind: &str) {
        let bench = match self.benches.get(kind) {
            Some(bench) => *bench,
            None => {
                self.pay_for(who, kind);
                self.go(who, self.home, 3000);
                let bench = self.put(who, kind);
                self.benches.insert(kind.into(), bench);
                bench
            }
        };
        self.go(who, self.stands(bench), 5000);
    }

    /// All of these at once: making one can use up another that was already there.
    fn hold(&mut self, who: usize, all: impl IntoIterator<Item = (ItemId, u32)>) {
        let c = self.s.content.clone();
        let all: Vec<_> = all.into_iter().map(|(item, n)| (c.item(item).unwrap().id.clone(), n)).collect();
        while all.iter().any(|(item, n)| self.s.players[who].has(item) < *n) {
            for (item, n) in &all {
                self.obtain(who, item, *n);
            }
        }
    }

    fn pay(&mut self, who: usize, unlock: &str) {
        let c = self.s.content.clone();
        let id = c.find_unlock(unlock).unwrap();
        let cost = &c.unlock(id).unwrap().cost;
        self.hold(who, cost.iter().copied());
        for (item, amount) in cost {
            self.s.act(who, PlayerCommand::GiveForUnlock { unlock: id, item: *item, amount: *amount });
        }
        self.s.until(20, unlock, |s| s.players.iter().all(|p| p.client.unlocks().contains(&id)));
        println!("unlocked {unlock}, tick {}", self.s.server().game().world.tick());
    }

    /// As `pay`, but each of the two brings half.
    fn pay_both(&mut self, unlock: &str) {
        let c = self.s.content.clone();
        let id = c.find_unlock(unlock).unwrap();
        let cost = &c.unlock(id).unwrap().cost;
        for who in 0..2 {
            let part: Vec<_> = cost.iter().map(|(item, n)| (*item, (n + 1 - who as u32) / 2)).collect();
            self.hold(who, part.iter().copied());
            for (item, amount) in part {
                self.s.act(who, PlayerCommand::GiveForUnlock { unlock: id, item, amount });
            }
        }
        self.s.until(20, unlock, |s| s.players.iter().all(|p| p.client.unlocks().contains(&id)));
        println!("unlocked {unlock}, tick {}", self.s.server().game().world.tick());
    }

    fn pay_for(&mut self, who: usize, machine: &str) {
        let c = self.s.content.clone();
        self.hold(who, c.machine(c.find_machine(machine).unwrap()).unwrap().build_cost.iter().copied());
    }

    /// Puts something down with a click, a few metres before the feet, wherever it may stand.
    fn put(&mut self, who: usize, id: &str) -> EntityId {
        self.put_where(who, id, |_| true)
    }

    /// A machine is set out first: whoever put it down walks up to it and raises it by hand.
    fn raise(&mut self, who: usize) {
        let newest = |s: &Stage| s.server().game().world.outlines().last_key_value().map(|(e, o)| (*e, o.pos));
        let Some((outline, at)) = newest(&self.s) else { return };
        self.go(who, at, 6000);
        let mut aside = 0;
        for _ in 0..600 {
            if newest(&self.s).is_none_or(|(e, _)| e != outline) {
                return;
            }
            let raise = PlayerCommand::Raise { outline };
            match self.s.attempt(who, raise) {
                Ok(()) | Err(Refusal::Busy {}) => {}
                // Somebody stands where it is to go: they step aside.
                Err(Refusal::Blocked {}) => {
                    for (other, feet) in [0, 1].map(|p| (p, self.s.players.get(p).map(|p| p.client.me().pos))) {
                        if feet.is_some_and(|f| f.distance(at) < 9000) {
                            let (x, z) = [(10_000, 0), (-10_000, 0), (0, 10_000), (0, -10_000)][(aside + other) % 4];
                            self.go(other, at.plus(Pos::new(x, 0, z)), 1500);
                        }
                    }
                    aside += 1;
                    let (x, z) = [(0, -1), (1, 0), (0, 1), (-1, 0)][aside % 4];
                    let far = 9000 + 1000 * (aside as i32 / 4).min(3);
                    self.go(who, at.plus(Pos::new(x * far, 0, z * far)), 1500);
                }
                Err(why) => panic!("raising at {at:?} from {:?}: {why:?}", self.feet(who)),
            }
            self.s.run(10);
        }
        let left = self.s.server().game().world.outlines().get(&outline).cloned();
        panic!(
            "it does not get raised: {left:?} from {:?}, {:?}",
            self.feet(who),
            self.s.attempt(who, PlayerCommand::Raise { outline })
        );
    }

    fn put_where(&mut self, who: usize, id: &str, fits: impl Fn(Pos) -> bool) -> EntityId {
        let c = self.s.content.clone();
        let kind = BuildKind::Machine { id: c.find_machine(id).unwrap() };
        let before = self.s.server().game().world.building().all().count();
        self.s.players[who].client.hold(Some(Choice::Block(kind)));
        let mut said = vec![];
        for far in [6000, 8000, 10_000, 12_000] {
            for around in 0..12 {
                let angle = f64::from(around) / 12.0 * std::f64::consts::TAU;
                let feet = self.feet(who);
                let (x, z) =
                    (feet.x + (angle.sin() * f64::from(far)) as i32, feet.z + (angle.cos() * f64::from(far)) as i32);
                let at = Pos::new(x, self.s.map.height(x, z), z);
                if !fits(at) {
                    continue;
                }
                let (sight, _) = self.press(who, at, 0);
                let Some(ghost) = sight.ghost else { continue };
                if let Err(why) = ghost.allowed {
                    said.push(why);
                    continue;
                }
                self.press(who, at, key::PLACE);
                self.press(who, at, 0);
                self.s.run(60);
                self.raise(who);
                let world = &self.s.server().game().world;
                let (now, last) = (world.building().all().count(), world.building().all().last().map(|b| b.0));
                if now > before {
                    self.s.players[who].client.hold(None);
                    let new = last.unwrap();
                    self.put.insert(new, at);
                    return new;
                }
                let notes = &self.s.players[who].notes;
                println!("{id}: clicked but nothing stands: {:?}", &notes[notes.len().saturating_sub(3)..]);
            }
        }
        panic!("{id} can stand nowhere: {said:?}");
    }

    fn put_in(&mut self, who: usize, entity: EntityId, item: &str, amount: u32) {
        let put = self.s.players[who].put(entity, item, amount);
        self.s.act(who, put);
    }

    fn block(&self, entity: EntityId) -> (BuildKind, Pos, u8) {
        match &self.s.players[0].client.building().get(entity).unwrap().shape {
            Shape::Block { kind, pos, turn } => (kind.clone(), *pos, *turn),
            Shape::Line { .. } => panic!("a line"),
        }
    }

    fn stands(&self, entity: EntityId) -> Pos {
        self.put[&entity]
    }

    /// Where a line of this sort joins a machine, in the world, and a place to stand before that.
    fn openings(&self, entity: EntityId, sort: PortKind) -> Vec<(Pos, Pos)> {
        let (BuildKind::Machine { id }, pos, turn) = self.block(entity) else { panic!("no machine") };
        let ports = self.s.content.machine(id).unwrap().ports.iter();
        ports
            .filter(|p| p.kind == sort)
            .map(|p| {
                let (at, out) = (pos.plus(p.pos.quarter_turns(turn)), p.out.quarter_turns(turn));
                (at, at.plus(Pos::new(out.x * 3000, 0, out.z * 3000)))
            })
            .collect()
    }

    fn shaft(&mut self, who: usize, from: EntityId, to: EntityId) {
        self.line(who, "shaft_1", PortKind::Shaft, from, to);
    }

    /// Two clicks: on an opening of the one, and on one of the other.
    fn line(&mut self, who: usize, id: &str, sort: PortKind, from: EntityId, to: EntityId) {
        let kind = self.s.content.find_transport(id).unwrap();
        let before = self.s.server().game().world.building().all().count();
        for (start, before_start) in self.openings(from, sort) {
            // The nearest opening first: the far one may have to be walked round to.
            let mut ends = self.openings(to, sort);
            ends.sort_by_key(|(end, _)| end.distance(start));
            for (end, before_end) in ends {
                self.s.players[who].client.hold(Some(Choice::Line(kind)));
                let mut said = None;
                for (at, stand) in [(start, before_start), (end, before_end)] {
                    self.go(who, stand, 1000);
                    // The ghost comes back a moment after a click.
                    for _ in 0..60 {
                        said = self.press(who, at, 0).0.ghost.map(|g| g.allowed);
                    }
                    self.press(who, at, key::PLACE);
                    self.press(who, at, 0);
                }
                self.s.run(60);
                self.s.players[who].client.hold(None);
                if self.s.server().game().world.building().all().count() > before {
                    return;
                }
                println!("no {id} from {start:?} to {end:?}: {said:?}");
            }
        }
        panic!("no {id} at all");
    }

    /// The place of this kind in the ground that is nearest to here.
    fn ground(&self, from: Pos, kind: &str) -> Pos {
        let resource = self.s.content.find_resource(kind).unwrap();
        let near = self.s.map.surface_deposits().filter(|(_, d)| d.resource == resource);
        near.map(|(_, d)| d.pos).min_by_key(|p| p.distance(from)).unwrap()
    }

    /// A machine paid for, placed here, with its own horse mill, driven and running.
    fn driven(&mut self, who: usize, id: &str, near: Pos) -> EntityId {
        let c = self.s.content.clone();
        let mut all: std::collections::BTreeMap<_, _> =
            ["plank", "peg", "barley"].map(|i| (c.find_item(i).unwrap(), 20)).into();
        for machine in ["horse_mill", id] {
            for (item, n) in &c.machine(c.find_machine(machine).unwrap()).unwrap().build_cost {
                *all.entry(*item).or_insert(0) += n;
            }
        }
        self.hold(who, all);
        self.go(who, near, 4000);
        let new = self.put(who, id);
        let mill = self.mill_for(who, new);
        self.shaft(who, mill, new);
        self.go(who, self.stands(mill), 9000);
        self.put_in(who, mill, "barley", 20);
        println!("{id} stands and is driven, tick {}", self.s.server().game().world.tick());
        new
    }

    /// A horse mill gives its force out to the west, so it goes east of what it
    /// drives: a shaft cannot run back through the mill itself.
    fn mill_for(&mut self, who: usize, machine: EntityId) -> EntityId {
        let at = self.stands(machine);
        self.go(who, at.plus(Pos::new(12_000, 0, 0)), 3000);
        // Nor may it stand where a belt has yet to come in or go out.
        let belts: Vec<_> = self.openings(machine, PortKind::Belt).into_iter().map(|(_, stand)| stand).collect();
        // And nothing may be in the way of the shaft from it: a tree, a rock.
        let east = self.openings(machine, PortKind::Shaft).into_iter().map(|(end, _)| end).max_by_key(|end| end.x);
        let east = east.unwrap();
        let (map, building) = (self.s.map.clone(), self.s.server().game().world.building().clone());
        self.put_where(who, "horse_mill", |p| {
            let way = [Pos::new(p.x - 5000, east.y, p.z), east];
            let clear = building.way_free(&*map, &way, [None, Some(machine)]).is_ok();
            p.x >= at.x + 10_000 && clear && belts.iter().all(|b| b.distance(p) >= 9000)
        })
    }

    fn feed_and_run(&mut self, who: usize, at: EntityId, recipe: &str, puts: &[(&str, u32)], out: &str, n: u32) {
        let c = self.s.content.clone();
        self.hold(who, puts.iter().map(|(i, n)| (c.find_item(i).unwrap(), *n)));
        self.go(who, self.stands(at), 6000);
        let recipe = Some(c.find_recipe(recipe).unwrap());
        self.s.act(who, PlayerCommand::SetRecipe { entity: at, recipe });
        for (item, n) in puts {
            self.put_in(who, at, item, *n);
        }
        self.s.until(200, out, |s| s.players[who].inside(at, out) >= n);
        println!("{n} {out} made, tick {}", self.s.server().game().world.tick());
    }
}

/// Everything of the first lessons, by one player who is alone.
#[test]
#[ignore = "needs the map that world/build_map.py makes; see above"]
fn one_player_alone_gets_to_a_mine_that_feeds_a_hearth() {
    let mut t = Two::new("alone", quiet_nights(), &["Ada"]);
    let home = t.feet(0);
    t.pay(0, "first_tools");
    let bench = t.driven(0, "shaping_bench", home);
    t.feed_and_run(0, bench, "plank", &[("oak_log", 10)], "plank", 5);
    t.pay(0, "the_first_field");
    let field = t.ground(home, "barley_field");
    let farm = t.driven(0, "farmstead", field);
    t.s.until(200, "harvest", |s| s.players[0].inside(farm, "barley") >= 5);
    t.pay(0, "fire_and_iron");
    let hearth = t.driven(0, "hearth", home.plus(Pos::new(0, 0, -25_000)));
    t.feed_and_run(0, hearth, "iron_bar", &[("iron_ore", 20)], "iron_bar", 5);
    t.pay(0, "first_mine");
    let vein = t.ground(home, "iron_ore_vein");
    let mine = t.driven(0, "mine_head_1", vein);
    t.s.until(200, "ore from the mine", |s| s.players[0].inside(mine, "iron_ore") >= 5);
    t.pay(0, "moving_goods");
    let hearth = t.driven(0, "hearth", vein.plus(Pos::new(0, 0, 24_000)));
    let c = t.s.content.clone();
    t.s.act(0, PlayerCommand::SetRecipe { entity: hearth, recipe: c.find_recipe("iron_bar") });
    t.hold(0, ["plank", "rope"].map(|i| (c.find_item(i).unwrap(), 40)));
    t.line(0, "belt_1", PortKind::Belt, mine, hearth);
    t.s.until(300, "iron from the belt", |s| s.players[0].inside(hearth, "iron_bar") >= 3);
    println!("one player has a mine feeding a hearth after {} s", t.s.server().game().world.tick() / 20);
}

/// Two who share the lessons: each brings half of every payment, and they take
/// turns at building. Ends with the gate the expeditions set off from.
#[test]
#[ignore = "needs the map that world/build_map.py makes; see above"]
fn two_players_get_from_the_first_ore_past_the_first_mine() {
    let mut t = Two::new("whole-game", quiet_nights(), &["Ada", "Bob"]);
    let home = t.feet(0);
    t.pay_both("first_tools");
    // Bob's bench and Ada's mill.
    t.pay_for(1, "shaping_bench");
    let bench = t.put(1, "shaping_bench");
    t.pay_for(0, "horse_mill");
    let mill = t.mill_for(0, bench);
    t.hold(1, [(t.s.content.find_item("plank").unwrap(), 30), (t.s.content.find_item("peg").unwrap(), 15)]);
    t.shaft(1, mill, bench);
    t.obtain(0, "barley", 20);
    t.go(0, t.stands(mill), 9000);
    t.put_in(0, mill, "barley", 20);
    t.feed_and_run(1, bench, "plank", &[("oak_log", 10)], "plank", 6);
    let had = t.s.players[1].has("plank");
    let item = t.s.content.find_item("plank").unwrap();
    t.s.act(1, PlayerCommand::Take { entity: bench, item, amount: 6 });
    t.s.until(20, "the planks", |s| s.players[1].has("plank") >= had + 6);

    t.pay_both("the_first_field");
    let field = t.ground(home, "barley_field");
    let farm = t.driven(1, "farmstead", field);
    t.s.until(200, "harvest", |s| s.players[1].inside(farm, "barley") >= 5);
    t.pay_both("fire_and_iron");
    let hearth = t.driven(0, "hearth", home.plus(Pos::new(0, 0, -25_000)));
    t.feed_and_run(0, hearth, "iron_bar", &[("iron_ore", 20)], "iron_bar", 5);
    t.pay_both("first_mine");
    let vein = t.ground(home, "iron_ore_vein");
    let mine = t.driven(1, "mine_head_1", vein);
    t.s.until(200, "ore from the mine", |s| s.players[1].inside(mine, "iron_ore") >= 5);
    t.pay_both("moving_goods");
    let smelter = t.driven(0, "hearth", vein.plus(Pos::new(0, 0, 24_000)));
    let c = t.s.content.clone();
    t.s.act(0, PlayerCommand::SetRecipe { entity: smelter, recipe: c.find_recipe("iron_bar") });
    t.hold(1, ["plank", "rope"].map(|i| (c.find_item(i).unwrap(), 40)));
    t.line(1, "belt_1", PortKind::Belt, mine, smelter);
    t.s.until(300, "iron from the belt", |s| s.players[0].inside(smelter, "iron_bar") >= 3);
    t.pay_both("flax_and_copper");
    t.pay_both("stone_and_lime");
    // From here on more and more is only made by machines.
    for unlock in [
        "joinery",
        "splitting_and_joining",
        "weaving",
        "water_wheels",
        "into_the_saddle",
        "strong_frames",
        "faster_belts",
        "choice_of_tools",
        "field_dressings",
        "great_foundations",
    ] {
        t.pay_both(unlock);
    }
    let parts: Vec<_> = c.machine(c.find_machine("expedition_gate").unwrap()).unwrap().build_cost.clone();
    t.hold(0, parts);
    t.go(0, home.plus(Pos::new(-40_000, 0, -40_000)), 6000);
    let gate = t.put(0, "expedition_gate");
    t.s.run(20);
    assert!(
        t.s.players[1].client.building().get(gate).is_some()
            || t.s.server().game().world.building().get(gate).is_some()
    );
    assert!(t.s.players.iter().all(|p| *p.client.state() == State::Playing));
    println!("two players have built the expedition gate after {} s", t.s.server().game().world.tick() / 20);
}
