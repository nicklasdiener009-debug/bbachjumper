//! FF_ABBEY points at the output of world/build_abbey.py. The regular suite also
//! runs the crossing on a small pack without requiring a Python map build.
use ff_api::{Arrival, Axis, Command, PlayerCommand as P, PlayerId, ServerCommand as S, Size, TeamId};
use ff_base::{Pos, STEPS_PER_SECOND, STEPS_PER_TICK};
use ff_content::{Content, How, Recipe, RecipeId, StageId};
use ff_expeditions::Settle;
use ff_ledger::{Asker, Ledger};
use ff_protocol::{LedgerAnswer, LedgerRequest as Request, Line, LineState};
use ff_terrain::{Blocks, Map, Pack, Place, Spot};
use ff_world::World;
use std::{fs, path::Path, sync::Arc};

fn server(w: &mut World, command: S) -> Option<PlayerId> {
    let answer = w.apply(&Command::Server { command }).unwrap();
    reload(w);
    answer
}

fn reload(w: &mut World) {
    assert_eq!(w.imbalance(), []);
    let sections = w.sections();
    *w = World::from_sections(w.content().clone(), w.map().clone(), &sections).unwrap();
    assert!(sections == w.sections());
}

fn act(w: &mut World, player: PlayerId, command: P) {
    w.apply(&Command::Player { player, command }).unwrap();
}

fn ask(ledger: &mut Ledger, id: u64, req: Request) -> Line {
    let send = |l: &mut Ledger| l.handle(Asker::World { id }, &req).unwrap();
    let answer = send(ledger);
    assert_eq!(answer, send(ledger));
    let LedgerAnswer::Now { line } = answer else { panic!("{answer:?}") };
    line
}

fn pack(c: &Content) -> Map {
    if let Some(path) = std::env::var_os("FF_ABBEY") {
        let map = Map::from_pack(c, &fs::read(path).unwrap()).unwrap();
        assert!(!map.blocks().all().is_empty());
        return map;
    }
    let map = Map::test_map(c);
    let at = map.start(TeamId(0));
    let mut pack = Pack::read(&map.to_pack()).unwrap();
    let place = |kind: &str, x| Place { kind: kind.into(), x: at.x + x, z: at.z };
    pack.places.extend([place("entrance", 0), place("entrance", 3000), place("exit", 3000)]);
    let spot = |kind: &str, pos| Spot { kind: kind.into(), place: "yard".into(), tier: 1, pos };
    // The guard stands well out of the way: this is about the crossing, `ff-world` tests the guards.
    let aside = map.land().on_ground(at.x + 60_000, at.z);
    pack.blocks = Blocks::new(vec![], vec![], vec![spot("guard", aside), spot("chest", at)]).unwrap();
    Map::from_pack(c, &pack.write()).unwrap()
}

fn at(w: &World, id: PlayerId) -> Pos {
    w.players().get(id).unwrap().pos
}

fn walk(w: &mut World, id: PlayerId, x: i32, z: i32) {
    let mut stuck = 0;
    for _ in 0..6000 {
        let p = at(w, id);
        let (dx, dz) = (x - p.x, z - p.z);
        let far = dx.abs().max(dz.abs());
        let axis = |n: i32| Axis::new(if far < 100 { 0 } else { (n * 127 / far) as i8 });
        act(w, id, P::Move { right: axis(dx), forward: axis(dz), turn: 0, jump: false, sprint: far > 500 });
        w.advance();
        if far < 100 {
            return;
        }
        stuck = if p == at(w, id) { stuck + 1 } else { 0 };
        assert!(stuck < 30, "stuck at {p:?} going to {x} {z}");
    }
    panic!("at {:?} going to {x} {z}", at(w, id));
}

fn duel(w: &mut World, a: PlayerId, b: PlayerId) {
    act(w, a, P::Draw {});
    for _ in 0..12 {
        let pos = at(w, a);
        walk(w, b, pos.x, pos.z + 1100);
        for n in 0..110 {
            act(
                w,
                a,
                P::Fight {
                    seen: w.step() + 1,
                    yaw: -70000,
                    pitch: 30000,
                    turn: 0,
                    reach: 0,
                    buttons: u8::from(n < 20),
                    right: Axis::new(0),
                    forward: Axis::new(0),
                },
            );
            w.advance();
            if w.round().unwrap().pocket(b).is_none() {
                for _ in 0..120 {
                    w.advance();
                }
                act(w, a, P::Sheathe {});
                return;
            }
        }
    }
    panic!("still standing");
}

#[test]
fn an_extraction_and_a_death() {
    let mut c = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
    // With the real abbey the walk below leads past its guards, who see nobody here.
    c.balance.insert("expedition_guard_notice_mm".into(), 0);
    // Whoever strikes here has the sword that everybody had once.
    c.balance.insert("fight_weapons_are_made".into(), 0);
    // Give both home players one stack through ordinary crafting and accounting.
    let item = c.find_item("plank").unwrap();
    let recipe = RecipeId(c.recipes.len() as u16);
    c.recipes.push(Recipe {
        id: "test_supplies".into(),
        stage: StageId(0),
        machines: vec![],
        inputs: vec![],
        outputs: vec![(item, 2)],
        ticks: 1,
        by_hand: true,
        hand_at: None,
        region: None,
        from_mm: None,
        power_w: None,
    });
    for u in &mut c.unlocks {
        if u.how == How::Start {
            u.recipes.push(recipe);
        }
    }
    let c = Arc::new(c);
    let home = &mut World::new(c.clone(), Arc::new(Map::test_map(&c)), 1).unwrap();
    let host = &mut World::new(c.clone(), Arc::new(pack(&c)), 2).unwrap();
    let dir = std::env::temp_dir().join(format!("ff-crossing-{}", std::process::id()));
    let folders = [dir.join("a"), dir.join("b")];
    for path in &folders {
        fs::create_dir_all(path).unwrap();
    }
    let disks = folders.each_ref().map(|p| p.as_path());
    Ledger::create(disks, 1).unwrap();
    let (mut ledger, _) = Ledger::open(disks).unwrap();
    server(home, S::Started { epoch: 1 });
    server(host, S::Started { epoch: 1 });
    server(host, S::OpenRound { size: Size::Solo {} });
    assert!(host.guard_spots().count() > 0);
    let mut ids = vec![];
    for (team, name) in [(0, "red"), (1, "blue")] {
        let join = S::Join { name: name.into(), team: TeamId(team) };
        let here = server(home, join.clone()).unwrap();
        act(home, here, P::CraftByHand { recipe, times: 1 });
        for _ in 0..STEPS_PER_TICK {
            home.advance();
        }
        server(home, S::Depart { player: here, home: 1, host: 2 });
        let away = home.trips().unwrap().away(here).unwrap();
        let trip = away.trip;
        let goods = away.goods.iter().map(|(i, n)| (c.item(*i).unwrap().id.clone(), *n)).collect();
        let line =
            ask(&mut ledger, 1, Request::Open { trip, player: name.into(), host: away.host, content: c.hash, goods });
        assert_eq!(line.state, LineState::Open {});
        assert_eq!(line.content, host.content().hash);
        server(home, S::TripOpened { trip });
        let player = server(host, join.clone()).unwrap();
        let goods = line.brought.iter().map(|(i, n)| (c.find_item(i).unwrap(), u32::try_from(*n).unwrap())).collect();
        server(host, S::Admit { group: vec![Arrival { player, trip, goods }] });
        ids.push((here, player, trip, join));
    }
    let (a, b) = (ids[1].1, ids[0].1);
    let abbey = std::env::var_os("FF_ABBEY").is_some();
    duel(host, a, b);
    reload(host);
    assert_eq!(host.bodies().count(), 1);
    if abbey {
        for (x, z) in [(162, 170), (162, 130), (189, 130), (189, 138), (198, 138)] {
            walk(host, a, x * 1000, z * 1000);
        }
    }
    let (entity, _, loot) = host.chests(a, u64::MAX).min_by_key(|(_, pos, _)| pos.distance(at(host, a))).unwrap();
    let take = P::Take { entity, item: loot.item, amount: loot.amount };
    act(host, a, take.clone());
    reload(host);
    assert!(host.apply(&Command::Player { player: a, command: take }).is_err());
    if abbey {
        for (x, z) in [(189, 138), (189, 130), (162, 130), (162, 170), (192, 192), (205, 205)] {
            walk(host, a, x * 1000, z * 1000);
        }
    }
    while host.step() < c.balance["expedition_first_exit_seconds"] as u64 * STEPS_PER_SECOND {
        host.advance();
    }
    act(host, a, P::Exit {});
    for _ in 0..=c.balance["expedition_exit_seconds"] as u64 * STEPS_PER_SECOND {
        host.advance();
    }
    reload(host);
    let out: Vec<_> = host.round().unwrap().to_settle().map(|(t, s)| (t, s.clone())).collect();
    assert_eq!(out.len(), 2);
    for (trip, s) in out {
        let Settle::Close { home: goods } = s else { panic!("cancelled") };
        let goods = goods.iter().map(|(i, n)| (c.item(*i).unwrap().id.clone(), u64::from(*n))).collect();
        let line = ask(&mut ledger, 2, Request::Close { trip, home: goods });
        let LineState::Closed { home: returned } = line.state else { panic!("not closed") };
        server(host, S::Settled { trip });
        let goods = returned.into_iter().map(|(id, n)| (c.find_item(&id).unwrap(), n)).collect();
        let end = S::TripEnded { trip, goods };
        server(home, end.clone());
        server(home, end);
    }
    for (here, player, _, join) in ids {
        assert_eq!(server(home, join), Some(here));
        let bag = &home.players().get(here).unwrap().bag;
        if player == a {
            assert_eq!(bag.count(item), 2 + if loot.item == item { loot.amount } else { 0 });
            assert_eq!(bag.slots().iter().flatten().map(|s| s.amount).sum::<u32>(), 2 + loot.amount);
            assert!(bag.count(loot.item) >= loot.amount);
        } else {
            assert!(bag.slots().iter().all(Option::is_none));
        }
    }
    let piles: Vec<_> = host.round().unwrap().piles().collect();
    assert_eq!(piles.len(), 1);
    assert_eq!((piles[0].1.item, piles[0].1.amount, piles[0].1.of), (item, 2, None));
    assert_eq!(host.round().unwrap().to_settle().count(), 0);
    assert_eq!(home.trips().unwrap().travellers().count(), 0);
    drop(ledger);
    fs::remove_dir_all(dir).unwrap();
}
