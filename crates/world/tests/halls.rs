//! Machines feel the walls and the roof around them. What makes a hall is tested in ff-building.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, Rng, STEPS_PER_TICK};
use ff_content::Hall;

/// A shed of three by three squares and two storeys, with a flat roof.
struct Shed {
    /// The corner of its floor.
    at: Pos,
}

impl Shed {
    /// East of the player, on a level piece of land.
    fn new(g: &Game) -> Self {
        let p = g.pos();
        let middle = floor(&g.w, Pos::new(14_000, 8000, 14_000), p.x + 9000, p.z, 0);
        Self { at: middle.plus(Pos::new(-6000, 0, -6000)) }
    }

    fn walls(&self) -> Vec<(Pos, u8)> {
        let at = |x, y, z| self.at.plus(Pos::new(x, y, z));
        let sides = [2000, 6000, 10_000].into_iter().flat_map(move |a| {
            [0, 4000]
                .into_iter()
                .flat_map(move |y| [(at(0, y, a), 1), (at(12_000, y, a), 1), (at(a, y, 0), 0), (at(a, y, 12_000), 0)])
        });
        sides.collect()
    }

    fn roof(&self) -> Vec<Pos> {
        let all = [2000, 6000, 10_000];
        all.into_iter().flat_map(|x| all.map(|z| self.at.plus(Pos::new(x, 8000, z)))).collect()
    }

    fn put(g: &mut Game, id: &str, pos: Pos, turn: u8) -> EntityId {
        let kind = kind(g.w.content(), id);
        g.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(turn) });
        g.newest()
    }

    fn build(&self, g: &mut Game, wall: &str) -> (Vec<EntityId>, Vec<EntityId>) {
        let walls = self.walls().into_iter().map(|(pos, turn)| Self::put(g, wall, pos, turn)).collect();
        let roof = self.roof().into_iter().map(|pos| Self::put(g, "plank_floor", pos, 0)).collect();
        (walls, roof)
    }
}

fn game() -> Game {
    let mut c = easy_content(true);
    // One plank for everything, so that a stack is enough.
    let plank = c.find_item("plank").unwrap();
    c.structures.iter_mut().for_each(|s| s.build_cost = vec![(plank, 1)]);
    c.machines.iter_mut().for_each(|m| m.build_cost = vec![(plank, 1)]);
    let mut g = Game::new(c);
    g.conjure(&["plank"]);
    g
}

fn hall(g: &Game, e: EntityId) -> Hall {
    g.w.factory().hall(g.w.content(), e).unwrap()
}

fn ticks(g: &mut Game, n: u32) {
    g.run(n * STEPS_PER_TICK as u32);
}

/// What the factory knows is what the walls say.
fn all_right(g: &Game) {
    let c = g.w.content();
    for (e, _) in g.w.building().all() {
        let Some(view) = g.w.building().hall(c, e) else { continue };
        assert_eq!(g.w.factory().hall(c, e), Some(view.hall), "{e:?}");
    }
}

#[test]
fn a_shed_around_a_bench_makes_it_work_better() {
    let mut g = game();
    let shed = Shed::new(&g);
    let bench = Shed::put(&mut g, "shaping_bench", shed.at.plus(Pos::new(6000, 0, 6000)), 0);
    ticks(&mut g, 3);
    assert_eq!(hall(&g, bench), Hall::default());
    let (walls, _) = shed.build(&mut g, "linen_window");
    ticks(&mut g, 3);
    assert_eq!(hall(&g, bench).steps(), [3, 0, 1]);
    let view = g.w.factory().view(g.w.content(), bench).unwrap();
    assert_eq!(view.hall, hall(&g, bench));
    // the wall goes, and with it all of it
    g.act(PlayerCommand::Remove { entity: walls[0] });
    ticks(&mut g, 3);
    assert_eq!(hall(&g, bench), Hall::default());
    g.assert_balanced();
}

/// Walls go up and down in any order. After a few ticks everybody has what the walls say, a copy that is fed with the
/// changes is the same, and so is a world that was saved and loaded at any moment.
#[test]
fn it_stays_right_whatever_is_built() {
    let mut g = game();
    let shed = Shed::new(&g);
    let benches = [3200, 8800].map(|x| Shed::put(&mut g, "shaping_bench", shed.at.plus(Pos::new(x, 0, 6000)), 0));
    let (walls, roof) = shed.build(&mut g, "timber_wall");
    let places: Vec<(Pos, u8)> = shed.walls().into_iter().chain(shed.roof().into_iter().map(|p| (p, 0))).collect();
    let mut there: Vec<Option<EntityId>> = walls.into_iter().chain(roof).map(Some).collect();
    ticks(&mut g, 10);
    all_right(&g);
    let mut rng = Rng::new(5, "halls");
    let mut mirror = Mirror::new(&g.w);
    mirror.start(&g.w);
    let (mut closed, mut open) = (0, 0);
    for round in 0..60 {
        let mut changes = vec![];
        let first = rng.below(places.len() as u64) as usize;
        // most of the time everything is closed again at once
        let all = rng.below(3) > 0;
        for n in [first].into_iter().chain((0..places.len()).filter(|_| all)) {
            let (pos, turn) = places[n];
            match there[n].take() {
                Some(entity) if n == first && changes.is_empty() => g.act(PlayerCommand::Remove { entity }),
                Some(entity) => there[n] = Some(entity),
                None => {
                    let kinds = ["timber_wall", "linen_window", "slatted_wall", "timber_door"];
                    let id = if n < 24 { kinds[rng.below(4) as usize] } else { "plank_floor" };
                    there[n] = Some(Shed::put(&mut g, id, pos, turn));
                }
            }
            changes.extend(g.w.take_changes());
        }
        g.run(rng.below(3) as u32);
        changes.extend(g.w.take_changes());
        let mut again = loaded(&g.w, &g.w.sections()).unwrap();
        for _ in 0..6 * STEPS_PER_TICK {
            (g.w.advance(), again.advance());
            assert!(g.w.sections() == again.sections(), "round {round}");
        }
        changes.extend(g.w.take_changes());
        mirror.follow(&g.w, changes);
        all_right(&g);
        *(if hall(&g, benches[0]).is_none() { &mut open } else { &mut closed }) += 1;
        assert_eq!(hall(&g, benches[0]), hall(&g, benches[1]));
    }
    assert!(closed > 20 && open > 5, "{closed} {open}");
}

/// Worlds from before there were halls, and those whose content gives something else now, come right by themselves.
#[test]
fn an_older_world_gets_its_halls() {
    let mut g = game();
    let shed = Shed::new(&g);
    let bench = Shed::put(&mut g, "shaping_bench", shed.at.plus(Pos::new(6000, 0, 6000)), 0);
    shed.build(&mut g, "timber_wall");
    // before the first look, and without the section that says that one is due
    let mut sections = g.w.sections();
    assert!(sections.iter().any(|s| s.id == 81));
    sections.retain(|s| s.id != 81);
    let mut again = Game { w: loaded(&g.w, &sections).unwrap(), me: g.me };
    assert_eq!(hall(&again, bench), Hall::default());
    ticks(&mut again, 3);
    assert_eq!(hall(&again, bench).steps(), [0, 0, 2]);
    ticks(&mut g, 3);
    assert!(g.w.sections().iter().all(|s| s.id != 81), "nothing is due any more");
}

/// Every so many runs in good light one takes no goods. A world that is loaded in between goes on counting where it was.
#[test]
fn the_count_to_a_free_run_is_saved() {
    let mut c = easy_content(true);
    let plank = c.find_item("plank").unwrap();
    c.structures.iter_mut().for_each(|s| s.build_cost = vec![(plank, 1)]);
    c.machines.iter_mut().for_each(|m| (m.build_cost, m.power_w) = (vec![(plank, 1)], 0));
    let mut g = Game::new(c);
    g.conjure(&["plank", "oak_log"]);
    let shed = Shed::new(&g);
    let bench = Shed::put(&mut g, "shaping_bench", shed.at.plus(Pos::new(6000, 0, 6000)), 0);
    shed.build(&mut g, "leaded_window");
    ticks(&mut g, 3);
    g.act(PlayerCommand::SetRecipe { entity: bench, recipe: Some(g.recipe("plank")) });
    let item = g.item("oak_log");
    g.act(PlayerCommand::Put { entity: bench, item, amount: 64 });
    let put = g.inside(bench, "oak_log");
    let until = |g: &mut Game, planks: u32| {
        for _ in 0..60 * 300 {
            if g.inside(bench, "plank") >= planks {
                return;
            }
            g.run(1);
        }
        panic!("only {} planks", g.inside(bench, "plank"));
    };
    until(&mut g, 3 * 10);
    let mut again = Game { w: loaded(&g.w, &g.w.sections()).unwrap(), me: g.me };
    assert!(again.w.sections() == g.w.sections());
    until(&mut g, 3 * 28);
    until(&mut again, 3 * 28);
    assert!(again.w.sections() == g.w.sections());
    // 28 runs and the one it is at would have taken two logs each
    assert_eq!(put - g.inside(bench, "oak_log"), 2 * 28, "one of them was free");
}
