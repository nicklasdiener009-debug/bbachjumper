//! Clockwork apprentices: what one is shown it does again, with real goods, as long as its spring lasts.

mod common;

use common::*;
use ff_api::*;
use ff_terrain::Map;
use ff_world::World;
use std::sync::Arc;

struct Yard {
    g: Game,
    stand: EntityId,
    from: EntityId,
    to: EntityId,
}

/// A stand with a chest of planks on one side and an empty one on the other, wound up by hand.
fn yard() -> Yard {
    let mut g = Game::new(easy_content(true));
    goods(&mut g);
    let at = g.pos();
    let stand = g.place("apprentice_stand", at.x, at.z + 3000, 0);
    let from = g.place("chest", at.x + 8000, at.z + 3000, 0);
    let to = g.place("chest", at.x - 8000, at.z + 3000, 0);
    g.walk(at.x + 8000, at.z);
    g.conjure(&["plank"]);
    let item = g.item("plank");
    g.act(PlayerCommand::Put { entity: from, item, amount: 50 });
    g.walk(at.x, at.z);
    Yard { g, stand, from, to }
}

fn goods(g: &mut Game) {
    for _ in 0..2 {
        g.conjure(&["timber_frame", "steel_bar", "gear_pair", "bronze_bearing", "plank", "nail", "iron_strap", "peg"]);
    }
}

fn teach(stand: EntityId, on: bool) -> PlayerCommand {
    PlayerCommand::Teach { stand, on }
}
fn wind(stand: EntityId, spring: bool) -> PlayerCommand {
    PlayerCommand::Wind { stand, spring }
}

impl Yard {
    /// Shows it to carry ten planks from one chest to the other.
    fn show(&mut self) {
        let at = self.g.pos();
        let g = &mut self.g;
        let item = g.item("plank");
        g.act(teach(self.stand, true));
        g.walk(at.x + 8000, at.z);
        g.act(PlayerCommand::Take { entity: self.from, item, amount: 10 });
        g.walk(at.x - 8000, at.z);
        g.act(PlayerCommand::Put { entity: self.to, item, amount: 10 });
        g.walk(at.x, at.z);
        g.act(teach(self.stand, false));
    }
    fn view(&self) -> ff_world::ApprenticeView {
        self.g.w.apprentice_views()[0].clone()
    }
    fn planks(&self) -> (u32, u32) {
        (self.g.inside(self.from, "plank"), self.g.inside(self.to, "plank"))
    }
    fn signs(&mut self) -> Vec<ApprenticeSign> {
        let sign = |e| match e {
            Event::Apprentice { sign, .. } => Some(sign),
            _ => None,
        };
        self.g.w.take_events().into_iter().filter_map(sign).collect()
    }
}

#[test]
fn it_repeats_what_it_was_shown() {
    let mut y = yard();
    assert_eq!(y.view().does, ApprenticeDoes::Idle {});
    y.show();
    assert_eq!(y.planks(), (40, 10));
    assert!(matches!(y.signs()[..], [ApprenticeSign::Learned { legs }] if legs < 20), "a straight way has few legs");
    assert_eq!(y.view().does, ApprenticeDoes::RunDown {}, "nobody has wound it up");
    y.g.run(60 * 30);
    assert_eq!(y.planks(), (40, 10));

    y.g.act(wind(y.stand, false));
    assert_eq!(y.g.attempt(wind(y.stand, false)), Err(Refusal::NoRoom {}), "it is wound");
    // The round is about 32 m long and two chores: twenty seconds.
    y.g.run(60 * 25);
    assert_eq!(y.planks(), (30, 20));
    y.g.run(60 * 80);
    assert_eq!(y.planks(), (0, 50));
    y.g.run(60 * 15);
    assert_eq!(y.view().does, ApprenticeDoes::Lacks { item: y.g.item("plank") });
    y.g.assert_balanced();

    // Its spring rests while it waits.
    let before = y.view().minutes;
    y.g.run(60 * 130);
    assert_eq!(y.view().minutes, before);
    // And it goes on by itself when there is more.
    let (at, item) = (y.g.pos(), y.g.item("plank"));
    y.g.walk(at.x + 8000, at.z);
    y.g.act(PlayerCommand::Put { entity: y.from, item, amount: 10 });
    y.g.run(60 * 25);
    assert_eq!(y.planks(), (0, 60));
    y.g.assert_balanced();
}

#[test]
fn a_spring_makes_it_last_and_then_it_runs_down() {
    let mut y = yard();
    y.show();
    y.g.act(wind(y.stand, false));
    assert_eq!(y.g.attempt(wind(y.stand, true)), Err(Refusal::NotEnoughItems {}));
    y.g.conjure(&["speed_spring"]);
    y.g.act(wind(y.stand, true));
    assert_eq!(y.view().minutes, 65);
    assert_eq!(y.g.attempt(wind(y.stand, true)), Err(Refusal::NoRoom {}));
    y.g.assert_balanced();

    let mut y = yard();
    let (at, item) = (y.g.pos(), y.g.item("plank"));
    // Out and back to the same chest, for ever.
    y.g.act(teach(y.stand, true));
    y.g.walk(at.x + 8000, at.z);
    y.g.act(PlayerCommand::Take { entity: y.from, item, amount: 10 });
    y.g.act(PlayerCommand::Put { entity: y.from, item, amount: 10 });
    y.g.walk(at.x, at.z);
    y.g.act(teach(y.stand, false));
    y.g.act(wind(y.stand, false));
    y.signs();
    y.g.run(60 * 60 * 5 + 120);
    assert_eq!(y.signs(), [ApprenticeSign::RunDown {}]);
    let still = y.view();
    assert_eq!((still.does, still.from), (ApprenticeDoes::RunDown {}, still.to));
    y.g.run(600);
    assert_eq!(y.view(), still);
}

#[test]
fn only_its_own_team_and_only_beside_it() {
    let mut y = yard();
    let eve = y.g.join("Eve", 1);
    assert!(y.g.try_as(eve, teach(y.stand, true)).is_err());
    let at = y.g.pos();
    y.g.walk(at.x + 8000, at.z);
    assert_eq!(y.g.attempt(teach(y.from, true)), Err(Refusal::NotPossibleHere {}));
    y.g.walk(at.x, at.z);
    assert_eq!(y.g.attempt(teach(y.stand, false)), Err(Refusal::Invalid {}), "it isn't shown anything");
    y.g.act(teach(y.stand, true));
    assert_eq!(y.g.attempt(teach(y.stand, true)), Err(Refusal::Busy {}));
    assert_eq!(y.g.attempt(teach(y.stand, false)), Err(Refusal::Invalid {}), "nothing done yet");
    let at = y.g.pos();
    y.g.walk(at.x + 30_000, at.z);
    assert_eq!(y.g.attempt(teach(y.stand, false)), Err(Refusal::TooFar {}));
    // Too far away it loses sight.
    assert_eq!(y.view().does, ApprenticeDoes::Watches { player: y.g.me });
    y.g.walk(at.x + 125_000, at.z);
    assert_eq!(y.view().does, ApprenticeDoes::Idle {});

    let mut c = easy_content(true);
    c.balance.insert("apprentice_most".into(), 1);
    let mut g = Game::new(c);
    goods(&mut g);
    let at = g.pos();
    g.place("apprentice_stand", at.x, at.z + 3000, 0);
    assert_eq!(g.try_place("apprentice_stand", at.x + 5000, at.z + 3000, 0), Err(Refusal::NoRoom {}));
}

#[test]
fn it_gathers_and_makes_things() {
    let mut g = Game::new(easy_content(true));
    goods(&mut g);
    let (deposit, at) = g.deposit(g.item("oak_log")).unwrap();
    g.walk(at.x + 3000, at.z);
    let stand = g.place("apprentice_stand", at.x + 6000, at.z, 0);
    let chest = g.place("chest", at.x + 6000, at.z + 4000, 0);
    let (item, recipe) = (g.item("plank"), g.recipe("plank"));
    g.act(teach(stand, true));
    g.act(PlayerCommand::Mine { deposit });
    g.run(60 * 4 + 5);
    g.act(PlayerCommand::CraftByHand { recipe, times: 2 });
    g.run(60 * 10);
    let has = g.inside(chest, "plank");
    g.act(PlayerCommand::Put { entity: chest, item, amount: 6 });
    g.act(teach(stand, false));
    g.act(wind(stand, false));
    g.run(60 * 60);
    assert!(g.inside(chest, "plank") >= has + 12, "{} planks", g.inside(chest, "plank"));
    g.assert_balanced();
}

#[test]
fn it_is_kept_and_copies_stay_right() {
    let mut y = yard();
    y.show();
    y.g.act(wind(y.stand, false));
    y.g.w.take_changes();
    let mut mirror = Mirror::new(&y.g.w);
    mirror.start(&y.g.w);
    // In the middle of a leg, with planks in its apron.
    while y.view().holds.is_none() {
        y.g.run(1);
    }
    y.g.run(40);
    let mut back = loaded(&y.g.w, &y.g.w.sections()).unwrap();
    assert_eq!(back.apprentice_views(), y.g.w.apprentice_views());
    for _ in 0..60 * 60 {
        back.advance();
        y.g.w.advance();
    }
    assert!(back.sections() == y.g.w.sections());
    let changes = y.g.w.take_changes();
    assert!(!changes.is_empty());
    mirror.follow(&y.g.w, changes);

    // Whoever takes the stand away has what it carried.
    while y.view().holds.is_none() {
        y.g.run(1);
    }
    let had = y.g.has("plank");
    y.g.act(PlayerCommand::Remove { entity: y.stand });
    assert_eq!(y.g.has("plank"), had + 10);
    assert_eq!(y.g.w.apprentice_views(), []);
    y.g.assert_balanced();
    loaded(&y.g.w, &y.g.w.sections()).unwrap();
}

fn until(g: &mut Game, what: &str, step: u32, ready: impl Fn(&Game) -> bool) {
    for _ in 0..2000 {
        if ready(g) {
            return;
        }
        g.run(step);
    }
    panic!("never {what}");
}

#[test]
fn a_tree_that_was_cut_into_gives_it_only_the_rest() {
    let content = easy_content(true);
    let mut map = Map::test_map(&content);
    let start = map.start(TeamId(0));
    map.plant("dead_tree", start.x + 4000, start.z + 4000);
    let tree = map.land().on_ground(start.x + 4000, start.z + 4000);
    let (item, pieces) = content.felled("dead_tree").unwrap();
    let (id, pieces) = (content.item(item).unwrap().id.clone(), u32::from(pieces));
    let mut g = Game::on(World::new(Arc::new(content), Arc::new(map), 7).unwrap());
    goods(&mut g);
    g.walk(tree.x, tree.z - 2000);
    let stand = g.place("apprentice_stand", tree.x + 3000, tree.z - 3000, 0);
    g.act(teach(stand, true));
    let had = g.has(&id);
    g.act(PlayerCommand::Chop { at: tree });
    until(&mut g, "cut into", 5, |g| g.has(&id) >= had + pieces - 1);
    g.act(PlayerCommand::Move { right: Axis::new(0), forward: Axis::new(-60), turn: 0, jump: false, sprint: false });
    g.run(5);
    assert_eq!(g.has(&id), had + pieces - 1);
    g.act(teach(stand, false));
    g.act(wind(stand, false));
    until(&mut g, "felled by it", 20, |g| g.w.felled_around(tree, 1000).count() > 0);
    let had = g.has(&id);
    g.walk(tree.x, tree.z - 2000);
    g.act(PlayerCommand::Remove { entity: stand });
    assert_eq!(g.has(&id), had + 1, "one piece was left");
    g.assert_balanced();
}
