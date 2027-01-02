//! What is refused, who gets the last one, coming and going, saves.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, Rng, Section, Wire};
use ff_content::*;
use ff_terrain::{Map, Pack};
use ff_world::World;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// Everything unlocked, and one player with a chest, a bench and some goods beside them.
struct Yard {
    g: Game,
    x: i32,
    z: i32,
    chest: EntityId,
    bench: EntityId,
}

fn yard() -> Yard {
    let mut g = Game::new(easy_content(true));
    g.conjure(&["plank", "peg", "rope", "iron_bar", "nail", "timber_beam", "iron_strap", "barley"]);
    let (x, z) = (g.pos().x, g.pos().z);
    let chest = g.place("chest", x + 4000, z, 0);
    let bench = g.place("shaping_bench", x - 5000, z, 0);
    Yard { g, x, z, chest, bench }
}

#[test]
fn sites_know_which_teams_are_online() {
    let mut w = common::world(common::easy_content(true));
    let known = |w: &World, team: u16| {
        let says = |site, online| {
            let news = SiteChange::Online { team: TeamId(team), online };
            w.factory().check(w.content(), SiteId(site), &news).is_err()
        };
        let online = says(0, true);
        assert!((0..w.map().sites()).all(|site| says(site, true) == online && says(site, false) != online));
        online
    };
    w.apply(&common::started(1)).unwrap();
    let ada = w.apply(&common::join("Ada", 0)).unwrap().unwrap();
    assert_eq!([0, 1].map(|t| known(&w, t)), [true, false]);
    let cleo = w.apply(&common::join("Cleo", 0)).unwrap().unwrap();
    w.apply(&common::join("Bob", 1)).unwrap();
    // Somebody who is there already can't come twice, and that tells the sites nothing.
    let before = w.sections();
    assert_eq!(w.apply(&common::join("Ada", 0)), Err(Refusal::Busy {}));
    assert!(w.sections() == before);
    let leave = |player| Command::Server { command: ServerCommand::Leave { player } };
    w.apply(&leave(ada)).unwrap();
    assert_eq!([0, 1].map(|t| known(&w, t)), [true, true], "Cleo is still there");
    let before = w.sections();
    w.apply(&leave(cleo)).unwrap();
    assert_eq!([0, 1].map(|t| known(&w, t)), [false, true]);
    // A save in which players and sites don't agree.
    let mut mixed = w.sections();
    assert!(common::loaded(&w, &mixed).is_ok());
    let mut old = before.iter().filter(|s| s.id == ff_world::SITE);
    for site in mixed.iter_mut().filter(|s| s.id == ff_world::SITE) {
        site.clone_from(old.next().unwrap());
    }
    assert!(common::loaded(&w, &mixed).is_err());
    // After a restart nobody is there.
    w.apply(&common::started(2)).unwrap();
    assert_eq!([0, 1].map(|t| known(&w, t)), [false, false]);
}

/// `Game::act` and `attempt` compare all state bytes around each refusal.
#[test]
fn refusals_change_nothing() {
    let Yard { mut g, x, z, chest, bench } = yard();
    let c = g.w.content().clone();
    let (plank, nail, water) = (g.item("plank"), g.item("nail"), g.item("water"));
    let bob = g.join("Bob", 2); // another team that starts elsewhere on the same site
    let here = |x: i32, z: i32| floor(&g.w, Pos::new(3000, 3000, 3000), x, z, 0);
    let place = |id: &str, pos, turn| PlayerCommand::Place { kind: kind(&c, id), pos, turn: QuarterTurn::new(turn) };
    let belt = c.find_transport("belt_1").unwrap();
    let line = |kind, from, to| PlayerCommand::PlaceLine { kind, from, to, via: vec![] };
    let far = Pos::new(x + 40_000, 0, z);
    let near = here(x, z + 6000);
    let gone = EntityId(999);
    let (item, amount, recipe) = (plank, 1, Some(c.find_recipe("nail").unwrap()));
    let me = g.me;
    let sky = Pos::new(near.x, near.y + 9000, near.z);

    use PlayerCommand::*;
    let no = |id| ItemId(id);
    let cases: Vec<(PlayerId, PlayerCommand, Refusal)> = vec![
        (
            me,
            Place { kind: BuildKind::Machine { id: MachineId(9999) }, pos: near, turn: QuarterTurn::default() },
            Refusal::NoSuchThing {},
        ),
        (me, place("chest", far, 0), Refusal::TooFar {}),
        (me, place("chest", here(x + 4000, z), 0), Refusal::Blocked {}),
        (me, place("chest", here(x, z), 0), Refusal::Blocked {}), // the player stands there
        (me, place("chest", sky, 0), Refusal::NotPossibleHere {}),
        (me, place("chest", Pos::new(near.x, near.y - 900, near.z), 0), Refusal::TooSteep {}),
        (me, place("mine_head_1", here(x, z + 9000), 0), Refusal::NotPossibleHere {}), // no deposit
        (me, place("water_wheel", here(x, z + 9000), 0), Refusal::NotPossibleHere {}),
        (me, place("windmill", here(x, z + 12_000), 0), Refusal::NotEnoughItems {}),
        (me, place("belt_1", near, 0), Refusal::NotPossibleHere {}),
        (me, place("storehouse", here(x, z + 9000), 0), Refusal::NotEnoughItems {}),
        (bob, place("chest", here(-140_000, 15_000), 0), Refusal::NotYours {}),
        (me, line(TransportId(999), port(chest, 1), port(bench, 0)), Refusal::NoSuchThing {}),
        (me, line(belt, port(chest, 1), port(gone, 0)), Refusal::NoSuchThing {}),
        (me, line(belt, port(chest, 0), port(bench, 0)), Refusal::WrongPort {}),
        (me, line(belt, port(chest, 1), port(chest, 1)), Refusal::Invalid {}),
        (me, line(c.find_transport("splitter").unwrap(), port(chest, 1), port(bench, 0)), Refusal::NotPossibleHere {}),
        (bob, line(belt, port(chest, 1), port(bench, 0)), Refusal::NotYours {}),
        (me, Remove { entity: gone }, Refusal::NoSuchThing {}),
        (bob, Remove { entity: chest }, Refusal::NotYours {}),
        (me, SetRecipe { entity: chest, recipe }, Refusal::NotPossibleHere {}),
        (me, SetRecipe { entity: bench, recipe: c.find_recipe("iron_bar") }, Refusal::NotPossibleHere {}),
        (me, SetRecipe { entity: bench, recipe: Some(RecipeId(9999)) }, Refusal::NoSuchThing {}),
        (bob, SetRecipe { entity: bench, recipe }, Refusal::NotYours {}),
        (me, SetSwitch { entity: chest, on: false }, Refusal::NotPossibleHere {}),
        (bob, SetSwitch { entity: bench, on: false }, Refusal::NotYours {}),
        (bob, SetFilter { entity: bench, port: 1, filter: Filter::Nothing {} }, Refusal::NotYours {}),
        (me, SetFilter { entity: bench, port: 1, filter: Filter::Nothing {} }, Refusal::NotPossibleHere {}),
        (bob, ResetPin { entity: bench }, Refusal::NotYours {}),
        (me, ResetPin { entity: bench }, Refusal::NotPossibleHere {}),
        (bob, SetSpeed { entity: bench, speed: 50 }, Refusal::NotYours {}),
        (me, SetSpeed { entity: bench, speed: 101 }, Refusal::Invalid {}),
        (me, SetSpeed { entity: bench, speed: 0 }, Refusal::Invalid {}),
        (me, SetSpeed { entity: chest, speed: 50 }, Refusal::NotPossibleHere {}),
        (me, SetSpeed { entity: gone, speed: 50 }, Refusal::NoSuchThing {}),
        (me, ResetPin { entity: gone }, Refusal::NoSuchThing {}),
        (me, SetFilter { entity: gone, port: 255, filter: Filter::Anything {} }, Refusal::NoSuchThing {}),
        (me, Take { entity: chest, item, amount }, Refusal::NotEnoughItems {}),
        (me, Take { entity: chest, item, amount: 0 }, Refusal::Invalid {}),
        (bob, Take { entity: chest, item, amount }, Refusal::NotYours {}),
        (me, Put { entity: chest, item: no(9999), amount }, Refusal::NoSuchThing {}),
        (me, Put { entity: chest, item: water, amount }, Refusal::NotPossibleHere {}),
        (me, Put { entity: chest, item, amount: 5000 }, Refusal::NoRoom {}),
        (me, Put { entity: chest, item, amount: 200 }, Refusal::NotEnoughItems {}),
        (me, Put { entity: bench, item, amount }, Refusal::NotPossibleHere {}),
        (me, Mine { deposit: DepositId(999) }, Refusal::NoSuchThing {}),
        (me, Mine { deposit: DepositId(0) }, Refusal::TooFar {}),
        (me, CraftByHand { recipe: RecipeId(9999), times: 1 }, Refusal::NoSuchThing {}),
        (me, CraftByHand { recipe: c.find_recipe("windlass").unwrap(), times: 1 }, Refusal::NotPossibleHere {}),
        (me, CraftByHand { recipe: recipe.unwrap(), times: 0 }, Refusal::Invalid {}),
        (me, GiveForUnlock { unlock: UnlockId(9999), item, amount }, Refusal::NoSuchThing {}),
        (me, GiveForUnlock { unlock: UnlockId(0), item, amount }, Refusal::Invalid {}), // has it already
        (me, GiveForStage { item, amount }, Refusal::Invalid {}),                       // isn't wanted
        (me, GiveForStage { item: nail, amount: 0 }, Refusal::Invalid {}),
        (bob, GiveForStage { item: c.find_item("builders_hoist").unwrap(), amount }, Refusal::NotEnoughItems {}),
        (me, Sell { market: chest, item, amount }, Refusal::NotPossibleHere {}),
        (me, Buy { market: gone, item, amount }, Refusal::NoSuchThing {}),
        (PlayerId(77), Mine { deposit: DepositId(0) }, Refusal::NotInGame {}),
    ];
    for (player, command, expected) in cases {
        assert_eq!(g.try_as(player, command.clone()), Err(expected), "{command:?}");
    }

    // Too far for hands, near enough for building.
    g.walk(x + 4000, z + 11_000);
    assert_eq!(g.attempt(Put { entity: chest, item, amount }), Err(Refusal::TooFar {}));
    assert_eq!(g.attempt(SetSwitch { entity: bench, on: false }), Err(Refusal::TooFar {}));
    g.act(SetRecipe { entity: bench, recipe });
    // Speed and exit rules go as far as the recipe does: they come with a pasted copy.
    g.act(SetSpeed { entity: bench, speed: 50 });
    assert_eq!(g.attempt(ResetPin { entity: bench }), Err(Refusal::TooFar {}));
    let nothing = Filter::Nothing {};
    let far_filter = SetFilter { entity: bench, port: 1, filter: nothing };
    assert_eq!(g.attempt(far_filter.clone()), Err(Refusal::NotPossibleHere {}));
    g.act(Remove { entity: chest });
    g.walk(x + 4000, z + 40_000);
    assert_eq!(g.attempt(SetRecipe { entity: bench, recipe }), Err(Refusal::TooFar {}));
    assert_eq!(g.attempt(Remove { entity: bench }), Err(Refusal::TooFar {}));
    assert_eq!(g.attempt(SetSpeed { entity: bench, speed: 50 }), Err(Refusal::TooFar {}));
    assert_eq!(g.attempt(far_filter), Err(Refusal::TooFar {}));

    let gone = Command::Server { command: ServerCommand::Leave { player: me } };
    g.w.apply(&gone).unwrap();
    assert_eq!(act(&mut g.w, &gone), Err(Refusal::NotInGame {}));
    for command in [stand(), CraftByHand { recipe: recipe.unwrap(), times: 1 }, Remove { entity: bench }] {
        assert_eq!(g.attempt(command), Err(Refusal::NotInGame {}));
    }
    g.assert_balanced();
}

#[test]
fn locked_things_are_refused() {
    let mut g = Game::new(easy_content(false));
    g.conjure(&["plank", "peg", "rope", "iron_bar"]);
    let (x, z) = (g.pos().x, g.pos().z);
    let locked = Err(Refusal::NotUnlocked {});
    for id in ["chest", "shaping_bench", "splitter", "plank_floor"] {
        assert_eq!(g.try_place(id, x + 5000, z, 0).map(|_| ()), locked, "{id}");
    }
    assert_eq!(g.attempt(PlayerCommand::CraftByHand { recipe: g.recipe("nail"), times: 1 }), locked);
    let give =
        |g: &Game, unlock| PlayerCommand::GiveForUnlock { unlock: g.unlock(unlock), item: g.item("plank"), amount: 1 };
    assert_eq!(g.attempt(give(&g, "the_first_field")), locked, "the one before is missing");
    assert_eq!(g.attempt(give(&g, "find_riven_beam")), Err(Refusal::NotPossibleHere {}), "only found");

    g.act(give(&g, "first_tools"));
    assert_eq!(g.attempt(give(&g, "first_tools")), Err(Refusal::Invalid {}), "planks are complete");
    let iron = g.item("iron_bar");
    g.act(PlayerCommand::GiveForUnlock { unlock: g.unlock("first_tools"), item: iron, amount: 1 });
    let bench = g.place("shaping_bench", x + 5000, z, 0);
    let strap = Some(g.recipe("iron_strap"));
    assert_eq!(g.attempt(PlayerCommand::SetRecipe { entity: bench, recipe: strap }), locked);
    let line =
        PlayerCommand::PlaceLine { kind: g.line("lift_1"), from: port(bench, 1), to: port(bench, 0), via: vec![] };
    assert_eq!(g.attempt(line), locked);
    g.assert_balanced();
}

/// Fills every slot of the bag with something the bench doesn't hold.
fn fill(g: &mut Game) {
    while g.w.players().get(g.me).unwrap().bag.slots().iter().any(Option::is_none) {
        g.conjure(&["cut_stone"]);
    }
}

#[test]
fn a_full_bag_takes_nothing_back() {
    let Yard { mut g, chest, bench, .. } = yard();
    let (iron, nail) = (g.item("iron_bar"), g.recipe("nail"));
    g.act(PlayerCommand::SetRecipe { entity: bench, recipe: Some(nail) });
    let amount = g.has("iron_bar");
    g.act(PlayerCommand::Put { entity: bench, item: iron, amount: amount / 2 });
    g.act(PlayerCommand::Put { entity: chest, item: iron, amount: amount - amount / 2 });
    fill(&mut g);
    let full = Err(Refusal::NoRoom {});
    assert_eq!(g.attempt(PlayerCommand::Take { entity: chest, item: iron, amount: 1 }), full);
    assert_eq!(g.attempt(PlayerCommand::SetRecipe { entity: bench, recipe: None }), full);
    assert_eq!(g.attempt(PlayerCommand::Remove { entity: bench }), full);
    assert_eq!(g.attempt(PlayerCommand::Remove { entity: chest }), full);
    g.assert_balanced();
}

#[test]
fn the_last_item_goes_to_one_of_two() {
    let Yard { mut g, chest, .. } = yard();
    let item = g.item("plank");
    let eve = g.join("Eve", 0);
    g.act(PlayerCommand::Put { entity: chest, item, amount: 1 });
    let take = PlayerCommand::Take { entity: chest, item, amount: 1 };
    let before = g.has("plank");
    // Eve starts where Ada stands, so both reach it. Same step, one after the other.
    assert_eq!(g.try_as(eve, take.clone()), Ok(()));
    assert_eq!(g.attempt(take), Err(Refusal::NotEnoughItems {}));
    assert_eq!((g.w.players().get(eve).unwrap().bag.count(item), g.has("plank")), (1, before));
    g.assert_balanced();
}

#[test]
fn removing_hands_back_everything() {
    let Yard { mut g, chest, bench, .. } = yard();
    let bag = |g: &Game| ["plank", "peg", "rope", "iron_bar", "nail"].map(|i| g.has(i));
    let before = bag(&g);
    let item = g.item("peg");
    g.connect("belt_1", port(chest, 1), port(bench, 0));
    g.act(PlayerCommand::Put { entity: chest, item, amount: 10 });
    g.run(300); // the bench wants no pegs, so they queue on the belt
    let belt = g.newest();
    assert!(!g.w.factory().belt_items(belt).is_empty());
    g.w.take_events();
    g.w.apply(&Command::Player { player: g.me, command: PlayerCommand::Remove { entity: chest } }).unwrap();
    let removed: Vec<EntityId> =
        g.w.take_events()
            .iter()
            .filter_map(|e| if let Event::Removed { entity, .. } = e { Some(*entity) } else { None })
            .collect();
    assert_eq!(removed, [belt, chest]);
    let chest_cost = [10, 10, 0, 0, 0];
    assert_eq!(bag(&g), std::array::from_fn(|i| before[i] + chest_cost[i]));
    g.assert_balanced();
}

#[test]
fn a_line_goes_on_over_a_post() {
    let Yard { mut g, x, z, chest, .. } = yard();
    let post = g.place("goods_post", x + 1000, z + 6000, 0);
    let far = g.place("chest", x - 4000, z + 8000, 0);
    g.connect("belt_1", port(chest, 1), port(post, 0));
    g.connect("belt_1", port(post, 1), port(far, 0));
    let item = g.item("peg");
    g.act(PlayerCommand::Put { entity: chest, item, amount: 10 });
    g.run(3000);
    assert_eq!(g.w.factory().view(g.w.content(), far).unwrap().inside[0].amount, 10);
    g.assert_balanced();
}

/// A better machine: paid from the bag, its key part put in by hand, and all of it comes
/// back when the machine goes.
#[test]
fn a_machine_gets_better() {
    let mut c = easy_content(true);
    let bench = c.find_machine("shaping_bench").unwrap();
    let first = c.stages.iter().position(|s| s.order == 1).unwrap();
    c.machines[usize::from(bench.0)].tiers[0].stage = StageId(first as u16);
    let part = c.item(tiers_part(&c, bench)).unwrap().id.clone();
    let mut g = Game::new(c);
    g.conjure(&["plank", "iron_bar", "steel_frame", "iron_strap", "brick_panel", &part]);
    let (x, z) = (g.pos().x, g.pos().z);
    let machine = g.place("shaping_bench", x - 5000, z, 0);
    let bag = |g: &Game| ["steel_frame", "iron_strap", "brick_panel", &part].map(|i| g.has(i));
    let before = bag(&g);
    let item = g.item(&part);
    let put = PlayerCommand::PlacePart { machine, item };
    assert_eq!(g.attempt(put.clone()), Err(Refusal::NotPossibleHere {}));

    g.act(PlayerCommand::Upgrade { entity: machine });
    let paid = |i: usize| before[i] - [2, 20, 10, 0][i];
    assert_eq!(bag(&g), std::array::from_fn(paid));
    let view = |g: &Game| g.w.factory().view(g.w.content(), machine).unwrap();
    assert_eq!((view(&g).tier, view(&g).part_missing), (1, true));
    // One after the other, and only the right part.
    assert_eq!(g.attempt(PlayerCommand::Upgrade { entity: machine }), Err(Refusal::NotEnoughItems {}));
    let wrong = PlayerCommand::PlacePart { machine, item: g.item("plank") };
    assert_eq!(g.attempt(wrong), Err(Refusal::NotPossibleHere {}));
    let other = g.join("Bea", 1);
    assert!(g.try_as(other, put.clone()).is_err());
    g.act(put.clone());
    assert_eq!(bag(&g)[3], before[3] - 1);
    assert!(!view(&g).part_missing);
    assert!(g.attempt(put).is_err());
    // The next tier belongs to a later stage.
    assert_eq!(g.attempt(PlayerCommand::Upgrade { entity: machine }), Err(Refusal::NotUnlocked {}));
    g.assert_balanced();

    g.act(PlayerCommand::Remove { entity: machine });
    assert_eq!(bag(&g), before);
    g.assert_balanced();
}

/// Two players of a team and one part slot: who fits pays, whoever swaps gets the old one.
#[test]
fn a_part_goes_into_a_slot_and_comes_back() {
    let mut g = Game::new(easy_content(true));
    g.conjure(&["plank", "iron_bar", "broad_cutter", "fine_cutter"]);
    let (x, z) = (g.pos().x, g.pos().z);
    let machine = g.place("shaping_bench", x - 5000, z, 0);
    let (broad, fine) = (g.item("broad_cutter"), g.item("fine_cutter"));
    let bag = |g: &Game| ["broad_cutter", "fine_cutter"].map(|i| g.has(i));
    let before = bag(&g);
    let fit = |item| PlayerCommand::SetPart { machine, slot: 0, item };

    g.act(fit(Some(broad)));
    assert_eq!(bag(&g), [before[0] - 1, before[1]]);
    assert_eq!(g.w.factory().parts(machine)[0], Some(broad));
    // A stranger can't touch it, and a teammate without the part has nothing to fit.
    let other = g.join("Bea", 1);
    assert!(g.try_as(other, fit(None)).is_err());
    let friend = g.join("Cy", 0);
    assert!(g.try_as(friend, fit(Some(fine))).is_err());
    g.act(fit(Some(fine)));
    assert_eq!(bag(&g), [before[0], before[1] - 1]);
    g.try_as(friend, fit(None)).unwrap();
    assert_eq!(g.w.factory().parts(machine), [None; 6]);
    g.assert_balanced();
    g.act(fit(Some(broad)));
    g.act(PlayerCommand::Remove { entity: machine });
    assert_eq!(bag(&g)[0], before[0]);
    g.assert_balanced();
}

fn tiers_part(c: &Content, machine: MachineId) -> ItemId {
    c.machine(machine).unwrap().tiers[0].key_part.unwrap()
}

#[test]
fn the_market_sells_and_buys() {
    // Only later stages may buy, so deliver up to there first.
    let mut g = Game::new(easy_content(true));
    let c = g.w.content().clone();
    let goal = ff_progress::Goal::Stage;
    while g.w.progress().offers(&c, TeamId(0), 0).unwrap().is_empty() {
        let (item, n) = g.w.progress().wants(&c, TeamId(0), goal).unwrap()[0];
        let id = &c.item(item).unwrap().id;
        if g.has(id) == 0 {
            g.conjure(&[id]);
        }
        g.act(PlayerCommand::GiveForStage { item, amount: n.min(g.has(id)) });
    }
    g.conjure(&["braced_frame", "brick", "linen_cloth", "builders_hoist"]);
    let (x, z) = (g.pos().x, g.pos().z);
    let market = g.place("market_hall", x + 10_000, z, 0);
    let (item, offer) = (g.item("builders_hoist"), g.w.progress().offers(&c, TeamId(0), 0).unwrap()[0]);
    let buy = |amount| PlayerCommand::Buy { market, item: offer.item, amount };
    assert_eq!(g.attempt(buy(1)), Err(Refusal::NotEnoughItems {}), "no coins yet");
    let amount = g.has("builders_hoist");
    let full = g.w.market_view(TeamId(0)).full_left;
    g.act(PlayerCommand::Sell { market, item, amount });
    let coins = g.w.progress().team(TeamId(0)).unwrap().coins();
    // In full up to what the market pays between two bells, and a fifth of the rest.
    let value = u64::from(amount) * u64::from(c.item(item).unwrap().value);
    assert!(full > 0 && value > full);
    // `full_left` leaves out the last part of a coin.
    let least = full + (value - full) / 5;
    assert!((least..=least + 1).contains(&coins), "{coins} coins, not {least}");
    assert_eq!(g.attempt(buy(offer.left + 1)), Err(Refusal::NoRoom {}), "more than a bag holds");
    g.act(buy(1));
    assert_eq!(g.w.progress().team(TeamId(0)).unwrap().coins(), coins - offer.price);
    assert_eq!(g.has(&c.item(offer.item).unwrap().id), 1);
    let b = g.w.balance();
    assert_eq!((b[&item].sold, b[&offer.item].bought), (u64::from(amount), 1));
    // The shop takes coins out of the world, and a save remembers how many.
    assert_eq!(g.w.money(), (coins, offer.price));
    let later = World::from_sections(g.w.content().clone(), g.w.map().clone(), &g.w.sections()).unwrap();
    assert_eq!(later.money(), g.w.money());
    g.assert_balanced();
}

#[test]
fn the_market_moves_its_prices_and_keeps_them_in_a_save() {
    let mut g = Game::new(easy_content(true));
    g.conjure(&["braced_frame", "brick", "linen_cloth"]);
    let market = g.place("market_hall", g.pos().x + 10_000, g.pos().z, 0);
    let (plank, bell) = (g.item("plank"), g.w.market_view(TeamId(0)).next_bell);
    g.conjure(&["plank"]);
    let amount = g.has("plank");
    let full = g.w.market_view(TeamId(0)).full_left;
    g.act(PlayerCommand::Sell { market, item: plank, amount });
    assert!(g.w.market_view(TeamId(0)).full_left < full);
    while g.w.tick() < bell {
        g.w.advance();
    }
    // Some were brought to market and none made: the price has moved, and a save keeps it.
    let view = g.w.market_view(TeamId(0));
    let good = view.goods.iter().find(|good| good.item == plank).unwrap();
    assert!(good.percent != 100, "{view:?}");
    let back = loaded(&g.w, &g.w.sections()).unwrap();
    assert_eq!(back.market_view(TeamId(0)), view);
}

#[test]
fn coming_and_going() {
    let mut w = world(easy_content(true));
    assert_eq!(act(&mut w, &started(0)), Err(Refusal::Invalid {}));
    assert_eq!(act(&mut w, &started(3)), Ok(None));
    let ada = act(&mut w, &join("Ada", 0)).unwrap().unwrap();
    let bob = act(&mut w, &join("Bob", 1)).unwrap().unwrap();
    assert_ne!(ada, bob);
    assert_eq!(act(&mut w, &join("Ada", 0)), Err(Refusal::Busy {}));
    // A refused join doesn't leave a new team behind.
    assert_eq!(act(&mut w, &join("", 5)), Err(Refusal::Invalid {}));
    assert!(w.progress().team(TeamId(5)).is_none());
    for name in ["b", "c", "d"] {
        act(&mut w, &join(name, 0)).unwrap();
    }
    assert_eq!(act(&mut w, &join("e", 0)), Err(Refusal::NoRoom {}));
    let map = w.map().clone();
    assert_eq!(w.players().get(ada).unwrap().pos, map.start(TeamId(0)));
    assert_eq!(w.players().get(bob).unwrap().pos, map.start(TeamId(1)));

    w.take_events();
    assert_eq!(act(&mut w, &started(3)), Err(Refusal::Invalid {}), "the epoch has to rise");
    w.apply(&started(4)).unwrap();
    assert_eq!(w.take_events().len(), 5, "everyone has left");
    assert!(w.players().all().all(|(_, p)| !p.here));
    // The name alone tells players apart: another team in the command changes nothing.
    assert_eq!(act(&mut w, &join("Ada", 3)), Ok(Some(ada)));
    assert_eq!(w.players().get(ada).unwrap().team, TeamId(0));
    assert_eq!((w.epoch(), w.step()), (4, 0));
}

#[test]
fn any_tree_gives_wood_and_a_grove_does_so_all_over() {
    let content = std::sync::Arc::new(easy_content(true));
    let mut map = ff_terrain::Map::test_map(&content);
    map.plant("pine", 20_000, 20_000);
    map.plant("boulder", 30_000, 20_000);
    let map = std::sync::Arc::new(map);
    let w = ff_world::World::new(content, map.clone(), 7).unwrap();
    let mut g = Game::on(w);
    let foot = map.land().on_ground(20_000, 20_000);
    g.walk(foot.x, foot.z - 9000);
    assert_eq!(g.attempt(PlayerCommand::Chop { at: foot }), Err(Refusal::TooFar {}));
    g.walk(foot.x, foot.z - 2000);
    for at in [map.land().on_ground(35_000, 20_000), foot.plus(ff_base::Pos::new(10, 0, 0))] {
        assert_eq!(g.attempt(PlayerCommand::Chop { at }), Err(Refusal::NoSuchThing {}));
    }
    g.act(PlayerCommand::Chop { at: foot });
    g.run(60 * 3);
    assert_eq!((g.has("pine_log"), g.has("oak_log")), (3, 0), "each tree gives its own wood");
    let (deposit, at) = g.deposit(g.item("oak_log")).unwrap();
    g.walk(at.x, at.z - 11_000);
    g.act(PlayerCommand::Mine { deposit });
    g.run(60 * 2);
    assert_eq!(g.has("oak_log"), 2);
    g.assert_balanced();
}

#[test]
fn hands_that_do_something_else_stop_mining() {
    let mut g = Game::new(easy_content(true));
    g.conjure(&["plank", "peg"]);
    let log = g.item("oak_log");
    let (deposit, at) = g.deposit(log).unwrap();
    g.walk(at.x, at.z - 3000);
    g.act(PlayerCommand::Mine { deposit });
    g.run(60 * 3);
    assert_eq!(g.has("oak_log"), 3);
    let refused = g.attempt(PlayerCommand::Remove { entity: EntityId(9) });
    assert_eq!(refused, Err(Refusal::NoSuchThing {}));
    g.run(60);
    assert_eq!(g.has("oak_log"), 4, "a refused command doesn't disturb");
    g.place("chest", at.x + 4000, at.z - 3000, 0);
    g.run(60 * 3);
    assert_eq!(g.has("oak_log"), 4);
    g.assert_balanced();
}

fn files() -> BTreeMap<String, Vec<u8>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
    let mut files = BTreeMap::from([("format.json".to_string(), std::fs::read(root.join("format.json")).unwrap())]);
    for kind in std::fs::read_dir(&root).unwrap().map(|f| f.unwrap().path()).filter(|p| p.is_dir()) {
        for f in std::fs::read_dir(&kind).unwrap().map(|f| f.unwrap().path()) {
            let name = |p: &Path| p.file_name().unwrap().to_string_lossy().into_owned();
            files.insert(format!("{}/{}", name(&kind), name(&f)), std::fs::read(&f).unwrap());
        }
    }
    files
}

/// Mines, builds, carries and delivers a little, with the real content.
fn busy_world(mut c: Content) -> Game {
    // Benches and tools have their own tests.
    c.balance.insert("tools_needed".into(), 0);
    c.balance.insert("craft_at_bench".into(), 0);
    let mut g = Game::new(c);
    for id in ["oak_log", "iron_ore"] {
        let (deposit, at) = g.deposit(g.item(id)).unwrap();
        g.walk(at.x, at.z);
        g.act(PlayerCommand::Mine { deposit });
        g.run(60 * 80);
        g.act(stand());
    }
    for (id, times) in [("plank", 25), ("iron_bar", 20), ("peg", 4)] {
        g.act(PlayerCommand::CraftByHand { recipe: g.recipe(id), times });
        g.run(60 * 6 * u32::from(times) + 60);
    }
    for (unlock, id, amount) in
        [("first_tools", "plank", 20), ("first_tools", "iron_bar", 10), ("the_first_field", "plank", 2)]
    {
        let unlock = g.unlock(unlock);
        // With everything unlocked there is nothing to give for.
        if !g.w.progress().team(TeamId(0)).unwrap().unlocked().contains(&unlock) {
            g.act(PlayerCommand::GiveForUnlock { unlock, item: g.item(id), amount });
        }
    }
    let (x, z) = (g.pos().x, g.pos().z);
    let bench = g.place("shaping_bench", x + 5000, z, 0);
    g.act(PlayerCommand::SetRecipe { entity: bench, recipe: Some(g.recipe("nail")) });
    g.act(PlayerCommand::Put { entity: bench, item: g.item("iron_bar"), amount: 7 });
    g.act(PlayerCommand::CraftByHand { recipe: g.recipe("peg"), times: 3 }); // a hand order that needs no bench: the new content keeps that rule on
    g.run(100);
    g
}

/// New things at the front of the alphabet give everything another number.
#[test]
fn a_save_outlives_new_content() {
    let old = Arc::new(Content::from_files(&files()).unwrap());
    let mut more = files();
    let text = |s: &str| s.as_bytes().to_vec();
    more.insert(
        "items/new.json".into(),
        text(r#"[{"id": "aa", "name": "A", "form": "solid", "stack": 9, "stage": "settlement", "category": "x"}]"#),
    );
    more.insert(
        "recipes/new.json".into(),
        text(
            r#"[{"id": "aa", "name": "A", "stage": "settlement", "machines": ["aa"], "duration_ms": 1000,
                "inputs": [{"item": "plank", "amount": 1}], "outputs": [{"item": "aa", "amount": 1}]}]"#,
        ),
    );
    more.insert(
        "machines/new.json".into(),
        text(
            r#"[{"id": "aa", "name": "A", "stage": "settlement", "kind": "crafter", "size_cm": [100, 100, 100],
                "power_w": 1, "build_cost": [], "ports": [
                {"id": "a", "kind": "belt", "flow": "in", "pos_cm": [0, 50, -50], "facing": "south"},
                {"id": "b", "kind": "belt", "flow": "out", "pos_cm": [0, 50, 50], "facing": "north"},
                {"id": "c", "kind": "shaft", "flow": "in", "pos_cm": [50, 50, 0], "facing": "east"}]}]"#,
        ),
    );
    more.insert(
        "unlocks/new.json".into(),
        text(r#"[{"id": "aa", "name": "A", "stage": "settlement", "how": "found", "gives": {"recipes": ["aa"]}}]"#),
    );
    let new = Arc::new(Content::from_files(&more).unwrap());
    let g = busy_world((*old).clone());
    let saved = g.w.sections();

    let map = Arc::new(Map::test_map(&new));
    let mut w = World::from_sections(new.clone(), map, &saved).unwrap();
    assert_ne!(old.find_item("plank"), new.find_item("plank"));
    let bag = |w: &World| -> BTreeMap<String, u32> {
        let slots = w.players().get(PlayerId(1)).unwrap().bag.slots().iter().flatten();
        slots.map(|s| (w.content().item(s.item).unwrap().id.clone(), s.amount)).collect()
    };
    assert!(bag(&w).len() >= 4);
    assert_eq!(bag(&w), bag(&g.w));
    assert_eq!(w.imbalance(), []);

    // Back to the old content: the very same bytes. Then on for a minute in each.
    let back = |w: &World| World::from_sections(old.clone(), g.w.map().clone(), &w.sections()).unwrap();
    assert!(back(&w).sections() == saved);
    let mut same = g.w.clone();
    for _ in 0..3600 {
        w.advance();
        same.advance();
    }
    assert!(back(&w).sections() == same.sections());

    // Something in the save no longer exists: refused, and it says where.
    let mut fewer = saved.clone();
    let names: BTreeMap<u8, Vec<String>> = old.names();
    let mut other = names.clone();
    other.get_mut(&ItemId::KIND).unwrap()[usize::from(old.find_item("plank").unwrap().0)] = "gone".into();
    let place = fewer.iter().position(|s| s.bytes == names.to_bytes()).unwrap();
    fewer[place].bytes = other.to_bytes();
    assert!(loaded(&g.w, &fewer).is_err());
}

#[test]
fn damaged_saves_never_panic() {
    let mut g = busy_world(easy_content(true));
    let (x, z) = (g.pos().x, g.pos().z);
    g.run(60 * 20); // until the nails are made
    g.conjure(&["plank", "peg", "rope", "barley", "iron_bar", "braced_frame", "brick"]);
    let chest = g.place("chest", x, z + 10_000, 0);
    let mill = g.place("horse_mill", x - 10_000, z, 2);
    let bench = g.w.building().all().next().unwrap().0;
    g.connect("belt_1", port(bench, 1), port(chest, 0));
    g.connect("shaft_1", port(mill, 1), port(bench, 2));
    g.place("timber_wall", x - 3000, z + 9000, 1);
    // A ridden horse and a full hand cart.
    let mut mounts = vec![];
    for (id, z) in [("riding_horse", z - 2000), ("cargo_rope", z - 4500)] {
        let kind = kind(g.w.content(), id);
        let (BuildKind::Vehicle { id: number }, c) = (&kind, g.w.content().clone()) else { panic!("{id}") };
        for (item, _) in &c.transport(*number).unwrap().build_cost {
            g.conjure(&[&c.item(*item).unwrap().id]);
        }
        let pos = floor(&g.w, size(&c, &kind).unwrap(), x, z, 0);
        g.act(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(0) });
        mounts.push(g.w.animals().all().last().unwrap().0);
    }
    g.act(PlayerCommand::Put { entity: mounts[1], item: g.item("plank"), amount: 7 });
    g.act(PlayerCommand::Mount { entity: mounts[0] });
    // Two with swords in their hands, one of them in the middle of a strike.
    for name in ["Bo", "Cy"] {
        let player = g.join(name, 0);
        g.try_as(player, PlayerCommand::Draw {}).unwrap();
        g.run(20);
        let (right, forward) = (Axis::default(), Axis::default());
        let strike = PlayerCommand::Fight {
            seen: g.w.step(),
            yaw: 0,
            pitch: 90_000,
            turn: 0,
            reach: 0,
            buttons: 1,
            right,
            forward,
        };
        g.try_as(player, strike).unwrap();
    }
    g.run(25);
    let good = g.w.sections();
    assert!(loaded(&g.w, &good).unwrap().sections() == good);

    // Missing, twice, unknown, newer.
    for i in 0..good.len() {
        let mut bad = good.clone();
        let one = bad.remove(i);
        // worlds from before there were swords have no section 10, before finds 17, before calls 32, before skills 44, before the
        // season contests 71, before food and water 76, before what the ground hides 78, before skills grew 79, 29 is only there
        // while the game is disturbed, 62 while something is heard and 80 while a team has a goal
        assert_eq!(loaded(&g.w, &bad).is_err(), ![10, 17, 29, 32, 44, 62, 71, 76, 78, 79, 80].contains(&one.id));
        bad.extend([one.clone(), one.clone()]);
        assert!(loaded(&g.w, &bad).is_err());
        bad.pop();
        let last = bad.len() - 1;
        bad[last].version += 1;
        assert!(loaded(&g.w, &bad).is_err());
    }
    let mut bad = good.clone();
    bad.push(Section { id: 99, instance: 0, version: 1, bytes: vec![] });
    assert!(loaded(&g.w, &bad).is_err());

    let mut rng = Rng::new(5, "damage");
    let mut survived = 0;
    for _ in 0..12_000 {
        let mut bad = good.clone();
        // The names are long and dull: damage them less often.
        let i = [0, 0, 1, 2, 2, 2, 3, 4, 4, 4, 5, 5, 5, 6, 6, 6, 6, 7, 7, 8, 8, 8, 9][rng.below(23) as usize];
        let bytes = &mut bad[i].bytes;
        for _ in 0..=rng.below(3) {
            let at = rng.below(bytes.len().max(1) as u64) as usize;
            match rng.below(6) {
                0 => bytes.truncate(at),
                1 => bytes.insert(at.min(bytes.len()), rng.below(256) as u8),
                2 if at < bytes.len() => drop(bytes.remove(at)),
                _ if at < bytes.len() => {
                    bytes[at] = [0, 1, 2, 127, 128, 255, rng.below(256) as u8][rng.below(7) as usize]
                }
                _ => {}
            }
        }
        let Ok(mut w) = loaded(&g.w, &bad) else { continue };
        survived += 1;
        for _ in 0..40 {
            w.advance();
        }
        let _ = w.imbalance();
        let _ = w.apply(&join("Ada", 0));
        for entity in (0..8).map(EntityId).chain(mounts.iter().copied()) {
            for command in [
                PlayerCommand::SetSwitch { entity, on: false },
                PlayerCommand::Take { entity, item: g.item("nail"), amount: 1 },
                PlayerCommand::Put { entity, item: g.item("nail"), amount: 1 },
                PlayerCommand::Mount { entity },
                PlayerCommand::Dismount {},
                PlayerCommand::Remove { entity },
            ] {
                let _ = w.apply(&Command::Player { player: g.me, command });
            }
        }
        w.advance();
        let _ = w.sections();
    }
    assert!(survived > 500, "{survived} damaged worlds could still be read");
}

/// Whoever leaves stands there for a while, and is then put away until they come back.
#[test]
fn a_body_is_put_away_and_comes_back() {
    let mut c = easy_content(true);
    c.balance.insert("away_body_seconds".into(), 5);
    c.balance.insert("team_most_players".into(), 2);
    let mut g = Game::new(c);
    g.conjure(&["plank", "peg"]);
    let bob = g.join("Bob", 0);
    assert_eq!(act(&mut g.w, &join("Eve", 0)), Err(Refusal::NoRoom {}));
    let at = g.pos();
    g.walk(at.x + 5000, at.z);
    g.run(1);
    let seen = |w: &World| w.bodies().map(|(id, _)| id).collect::<Vec<_>>();
    let chest = PlayerCommand::Place { kind: kind(g.w.content(), "chest"), pos: at, turn: QuarterTurn::default() };

    g.w.apply(&leave(bob)).unwrap();
    g.run(5 * 60 - 1);
    assert_eq!((seen(&g.w), g.attempt(chest.clone())), (vec![g.me, bob], Err(Refusal::Blocked {})));
    g.run(1);
    assert_eq!(seen(&g.w), [g.me]);
    // A save knows how long somebody has been away.
    assert_eq!(seen(&loaded(&g.w, &g.w.sections()).unwrap()), [g.me]);
    // To the same place, if it is free, and with everything they had.
    g.join("Bob", 0);
    assert_eq!((seen(&g.w), g.w.players().get(bob).unwrap().pos), (vec![g.me, bob], at));

    // A restart counts as leaving for everybody.
    g.w.apply(&started(2)).unwrap();
    g.join("Ada", 0);
    g.run(5 * 60);
    assert_eq!(seen(&g.w), [g.me]);
    g.act(chest);
    g.join("Bob", 0);
    let top = g.w.building().all().next().map(|(e, _)| g.w.building().distance(g.w.content(), e, at)).unwrap();
    assert_eq!(top, Some(0));
    let now = g.w.players().get(bob).unwrap().pos;
    assert!((now.x, now.z) == (at.x, at.z) && now.y > at.y, "{now:?}");
    let mut inside = 0;
    g.w.building().solids(&ff_players::body(now, 1), &mut |_| inside += 1);
    assert_eq!(inside, 0);
}

/// A wheel turns only in a brook. Here one runs past the start, 1 m deep, then 6 m.
#[test]
fn a_water_wheel_needs_a_brook() {
    let mut c = easy_content(true);
    let works = usize::from(c.find_machine("shaping_bench").unwrap().0);
    c.machines[works].power_w = 12_000;
    let c = Arc::new(c);
    let mut pack = Pack::read(&Map::test_map(&c).to_pack()).unwrap();
    let start = Map::test_map(&c).start(TeamId(0));
    pack.land.set_water(|x, z| {
        let deep = if z < start.z { 100 } else { 600 };
        (x >= start.x + 8000).then_some(start.y / 10 + deep)
    });
    let map = Arc::new(Map::new(&c, pack).unwrap());
    let mut w = World::new(c, map, 7).unwrap();
    act(&mut w, &started(1)).unwrap();
    let me = act(&mut w, &join("Ada", 0)).unwrap().unwrap();
    let mut g = Game { w, me };
    let c = g.w.content().clone();
    for id in ["water_wheel", "windmill", "shaping_bench", "shaping_bench"] {
        let cost = &c.machine(c.find_machine(id).unwrap()).unwrap().build_cost;
        cost.iter().for_each(|(item, _)| g.conjure(&[&c.item(*item).unwrap().id]));
    }
    g.conjure(&["plank", "peg"]);
    let (x, z) = (start.x, start.z);
    let no = Err(Refusal::NotPossibleHere {});
    assert_eq!(g.try_place("water_wheel", x - 9000, z, 0), no, "on dry land");
    assert_eq!(g.try_place("water_wheel", x + 18_000, z + 12_000, 0), no, "the axle would be under water");
    let wheel = g.place("water_wheel", x + 18_000, z - 12_000, 0);
    let bench = g.place("shaping_bench", x + 6000, z - 12_000, 0);
    let shaft = |id: &str| {
        let ports = &c.machine(c.find_machine(id).unwrap()).unwrap().ports;
        ports.iter().rposition(|p| p.kind == PortKind::Shaft).unwrap() as u8
    };
    g.connect("shaft_1", port(wheel, shaft("water_wheel")), port(bench, shaft("shaping_bench")));
    // Its force gets there.
    g.run(120);
    let power = |g: &Game, bench| g.w.factory().view(&c, bench).unwrap().power_pct;
    assert_eq!(power(&g, bench), 100);
    g.act(PlayerCommand::Remove { entity: g.newest() });
    g.run(120);
    assert_eq!(power(&g, bench), 0);
    // Wind blows everywhere, also over dry land.
    let mill = g.place("windmill", x + 1000, z + 14_000, 0);
    let bench = g.place("shaping_bench", x - 12_000, z + 14_000, 0);
    g.connect("shaft_1", port(mill, shaft("windmill")), port(bench, shaft("shaping_bench")));
    g.run(120);
    assert_eq!(power(&g, bench), 100);
    g.assert_balanced();
}

/// One player alone delivers less for a stage than a whole team.
#[test]
fn small_teams_deliver_less() {
    let mut c = easy_content(true);
    for (members, pct) in [(1, 30), (2, 55)] {
        c.balance.insert(format!("team_delivery_pct_{members}"), pct);
    }
    c.balance.remove("team_delivery_pct_3");
    let mut w = world(c);
    let first = w.content().stages.iter().min_by_key(|s| s.order).unwrap();
    let full: Vec<u32> = first.delivery.iter().map(|(_, n)| *n).collect();
    assert!(full.iter().any(|n| *n > 1));
    let asked = |w: &World| {
        let team = w.progress().team(TeamId(0)).unwrap();
        team.delivery(w.content()).iter().map(|(_, all, _)| *all).collect::<Vec<_>>()
    };
    let part = |pct: u32| full.iter().map(|n| (n * pct).div_ceil(100)).collect::<Vec<_>>();
    let ada = act(&mut w, &join("Ada", 0)).unwrap().unwrap();
    assert_eq!(asked(&w), part(30));
    act(&mut w, &join("Bob", 0)).unwrap();
    act(&mut w, &join("Eve", 1)).unwrap();
    assert_eq!(asked(&w), part(55));
    // Going away or coming back changes nothing.
    w.apply(&Command::Server { command: ServerCommand::Leave { player: ada } }).unwrap();
    act(&mut w, &join("Ada", 0)).unwrap();
    assert_eq!(asked(&w), part(55));
    act(&mut w, &join("Cem", 0)).unwrap();
    assert_eq!(asked(&w), full);
}

/// A belt is laid again in a faster kind: the goods stay on it, and the price of the old one
/// comes back.
#[test]
fn a_belt_gets_faster_under_its_goods() {
    let Yard { mut g, chest, bench, .. } = yard();
    let item = g.item("peg");
    g.connect("belt_1", port(chest, 1), port(bench, 0));
    let belt = g.newest();
    g.act(PlayerCommand::Put { entity: chest, item, amount: 10 });
    g.run(900); // the bench wants no pegs, so they queue on the belt
    let goods = g.w.factory().belt_items(belt).len();
    assert!(goods > 1);
    g.conjure(&["belt_roller", "woven_belting", "belt_roller", "woven_belting", "belt_roller", "woven_belting"]);
    let kind = g.line("belt_2");
    g.act(PlayerCommand::Replace { entity: belt, kind });
    let new = g.newest();
    assert_ne!(new, belt);
    assert_eq!(g.w.factory().belt_items(new).len(), goods);
    assert!(g.w.factory().belt_items(belt).is_empty());
    assert_eq!(
        g.w.apply(&Command::Player { player: g.me, command: PlayerCommand::Replace { entity: new, kind } }),
        Err(Refusal::Invalid {})
    );
    g.assert_balanced();
}

/// A better mine head goes over the old one. Its belt stays, shorter by the difference of
/// their ports, and goes on carrying.
#[test]
fn a_better_mine_goes_over_the_old_one() {
    let mut g = Game::new(easy_content(true));
    g.conjure(&["plank", "peg", "rope", "timber_beam", "iron_strap"]);
    let (_, ore) = g.deposit(g.item("iron_ore")).unwrap();
    g.walk(ore.x, ore.z + 6000);
    let mine = g.place("mine_head_1", ore.x, ore.z, 0);
    let chest = g.place("chest", ore.x, ore.z + 9000, 0);
    g.connect("belt_1", port(mine, 0), port(chest, 0));
    let belt = g.newest();
    g.run(1800);
    let length = |g: &Game, e| g.w.factory().belt_view(e).unwrap().travel;
    let was = length(&g, belt);
    g.conjure(&["braced_frame", "steel_bar", "windlass"]);
    let kind = MachineId(g.w.content().machines.iter().position(|m| m.id == "mine_head_2").unwrap() as u16);
    g.act(PlayerCommand::Refit { entity: mine, kind });
    let new = g.newest();
    assert_ne!(new, belt);
    assert!(length(&g, new) < was);
    assert!(g.w.building().get(belt).is_none());
    g.assert_balanced();
    let there = g.inside(chest, "iron_ore");
    g.run(1800);
    assert!(g.inside(chest, "iron_ore") > there);
    g.assert_balanced();
    let again = Command::Player { player: g.me, command: PlayerCommand::Refit { entity: mine, kind } };
    assert_eq!(g.w.apply(&again), Err(Refusal::Invalid {}));
}

/// A splitter set onto a running belt cuts it in two, and the goods stay on the way.
#[test]
fn a_splitter_goes_onto_a_running_belt() {
    let Yard { mut g, chest, bench, .. } = yard();
    let item = g.item("peg");
    g.connect("belt_1", port(chest, 1), port(bench, 0));
    let belt = g.newest();
    g.act(PlayerCommand::Put { entity: chest, item, amount: 20 });
    g.run(900); // the bench wants no pegs, so they queue on the belt
    g.conjure(&["cog_wheel", "plank", "rope"]);
    let goods = g.w.factory().belt_items(belt).len();
    assert!(goods > 2);
    let had = g.has("peg");
    // On the long stretch of the belt's way.
    g.place("splitter", -128_500, -2500, 0);
    assert!(g.w.building().get(belt).is_none());
    let belts: Vec<EntityId> =
        g.w.building().all().map(|(e, _)| e).filter(|e| g.w.factory().belt_view(*e).is_some()).collect();
    assert_eq!(belts.len(), 2);
    let kept: usize = belts.iter().map(|e| g.w.factory().belt_items(*e).len()).sum();
    assert_eq!(kept + (g.has("peg") - had) as usize, goods);
    g.run(900);
    g.assert_balanced();
}

#[test]
fn some_things_are_made_only_at_their_bench() {
    let mut c = easy_content(true);
    c.balance.insert("craft_at_bench".into(), 1);
    let mut g = Game::new(c);
    g.conjure(&["plank", "iron_bar", "peg"]);
    let nail = PlayerCommand::CraftByHand { recipe: g.recipe("nail"), times: 1 };
    assert_eq!(g.attempt(nail.clone()), Err(Refusal::TooFar {}));
    let (x, z) = (g.pos().x, g.pos().z);
    g.place("work_bench", x + 2000, z, 0);
    g.act(nail.clone());
    g.run(60 * 8);
    let made = g.has("nail");
    assert!(made > 0);
    // Orders wait while their maker is away, and go on beside the bench.
    g.act(PlayerCommand::CraftByHand { recipe: g.recipe("nail"), times: 2 });
    g.walk(x - 20_000, z);
    let away = g.has("nail");
    g.run(60 * 30);
    assert_eq!(g.has("nail"), away);
    g.walk(x, z);
    g.run(60 * 20);
    assert!(g.has("nail") > away);
    g.walk(x - 20_000, z);
    assert_eq!(g.attempt(nail), Err(Refusal::TooFar {}));
}
