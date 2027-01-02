//! Single rules, each in a factory small enough to check by hand.

mod common;

use common::{assert_conserved, bytes, lab::Lab, port};
use ff_api::*;
use ff_content::*;
use ff_factory::{Factory, State};

#[test]
fn extraction_is_exact_over_time() {
    // 50 per minute at 77%: 38.5 items in 1200 ticks, one every 31.17 ticks.
    let mut l = Lab::new();
    l.extractor(1, "mine_head_1", "iron_ore", 77).unwrap();
    l.machine(2, "water_wheel");
    l.shaft(3, (1, 1), (2, 0)).unwrap();
    let mut got = 0;
    for minutes in 1..=40 {
        l.run(1200);
        let n = l.count(1, "iron_ore");
        l.take(1, "iron_ore", n).unwrap();
        got += n;
        // The first tick only starts the machine.
        assert_eq!(u64::from(got), (minutes * 1200 - 1) * 50 * 77 / 120_000, "after {minutes} minutes");
    }
    // The output is limited, and the machine starts again when somebody empties it.
    l.run(20_000);
    let stack = l.c.item(l.item("iron_ore")).unwrap().stack;
    assert_eq!(l.count(1, "iron_ore"), stack);
    assert_eq!(l.progress(1), Some(1000));
    l.take(1, "iron_ore", stack).unwrap();
    l.run(100);
    assert!((3..=5).contains(&l.count(1, "iron_ore")));
    assert_conserved(&l.f, "at the end");
}

#[test]
fn a_crafter_works_at_the_speed_of_its_recipe() {
    let mut l = Lab::new();
    l.machine(1, "hearth");
    l.machine(2, "water_wheel");
    l.recipe(1, "iron_bar").unwrap();
    l.put(1, "iron_ore", 7).unwrap();
    // No network: nothing starts.
    l.run(100);
    assert_eq!((l.progress(1), l.pct(1), l.count(1, "iron_ore")), (None, 0, 7));
    l.shaft(3, (1, 2), (2, 0)).unwrap();
    l.run(1);
    assert_eq!((l.progress(1), l.pct(1), l.count(1, "iron_ore")), (Some(0), 100, 4));
    l.run(40);
    assert_eq!(l.progress(1), Some(500));
    // The run being worked on is in `contents`, not in `view`.
    let iron = l.item("iron_ore");
    assert_eq!(l.f.contents(&l.c, EntityId(1)), [Stack { item: iron, amount: 7 }]);
    l.run(39);
    assert_eq!(l.count(1, "iron_bar"), 0);
    l.run(1);
    assert_eq!((l.count(1, "iron_bar"), l.count(1, "iron_ore")), (2, 1));
    l.run(80);
    assert_eq!((l.count(1, "iron_bar"), l.count(1, "iron_ore"), l.progress(1)), (4, 1, None));
    let bar = l.item("iron_bar");
    let mut all = vec![Stack { item: iron, amount: 1 }, Stack { item: bar, amount: 4 }];
    all.sort();
    assert_eq!(l.recipe(1, "copper_bar").unwrap(), all);
    assert_conserved(&l.f, "at the end");
}

/// A water wheel, 1, gives 40 kW. Joiner's benches, from 200 on, draw 12 kW each and have
/// work for an hour. Each hangs on its own gearbox, from 100 on.
fn benches(count: u32) -> Lab {
    let mut l = Lab::new();
    l.machine(1, "water_wheel");
    for i in 0..count {
        l.bench(i);
    }
    l
}

impl Lab {
    fn bench(&mut self, i: u32) {
        let (gear, bench, line) = (100 + i, 200 + i, 300 + 2 * i);
        self.junction(gear, "gearbox_1").unwrap();
        self.shaft(line, if i == 0 { (1, 0) } else { (gear - 1, 1) }, (gear, 0)).unwrap();
        self.machine(bench, "joiner_bench");
        self.recipe(bench, "mortar").unwrap();
        self.put(bench, "quicklime", 40).unwrap();
        self.put(bench, "sand", 50).unwrap();
        self.shaft(line + 1, (gear, 2), (bench, 3)).unwrap();
    }
    fn online(&mut self, team: u16, online: bool) {
        self.change(SiteChange::Online { team: TeamId(team), online });
    }
    fn switch(&mut self, e: u32, on: bool) {
        self.change(SiteChange::SetSwitch { entity: EntityId(e), on });
    }
    fn reset(&mut self, e: u32) -> Result<Vec<Stack>, Refusal> {
        self.try_change(SiteChange::ResetPin { entity: EntityId(e) })
    }
    fn state(&self, e: u32) -> State {
        self.f.view(&self.c, EntityId(e)).unwrap().state
    }
    /// The same factory from its save.
    fn loaded(&self) -> Factory {
        let mut f = Factory::new(&self.c, 1);
        f.read_site(&self.c, SiteId(0), &mut ff_base::Reader::new(&bytes(&self.f, 0))).unwrap();
        f
    }
    /// Ticks until the pin of machine `e` breaks.
    fn breaks_after(&mut self, e: u32, most: u32) -> Option<u32> {
        (1..=most).find(|_| {
            self.run(1);
            self.state(e) == State::PinBroken
        })
    }
}

/// While nobody of the team is online, that is all that happens.
#[test]
fn too_little_power_slows_all_machines_evenly() {
    let mut l = benches(0);
    l.online(7, true);
    let mut slowest = 100;
    for i in 0..20 {
        l.bench(i);
        l.run(21);
        let pct = (40_000 * 100 / (12_000 * (i + 1))).min(100) as u8;
        let state = if pct < 100 { State::Slowed } else { State::Runs };
        for e in 200..=200 + i {
            assert_eq!((l.pct(e), l.state(e)), (pct, state), "{} benches", i + 1);
        }
        slowest = slowest.min(pct);
    }
    assert_eq!(slowest, 16);
    let before = l.progress(200);
    l.run(500);
    assert_ne!(l.progress(200), before);
    // Switching off 17 benches gives the others full power again.
    (203..220).for_each(|e| l.switch(e, false));
    let stopped = l.progress(219);
    l.run(60);
    assert_eq!((l.pct(200), l.state(200), l.progress(219)), (100, State::Runs, stopped));
}

#[test]
fn a_pin_breaks_after_15_seconds_with_too_little_power() {
    // 5 benches get 66%.
    let mut l = benches(5);
    l.online(0, true);
    l.run(14 * 20);
    assert_eq!((l.pct(204), l.state(204), l.state(100)), (66, State::Slowed, State::Rests));
    // A second with enough power, and the time begins anew.
    (203..205).for_each(|e| l.switch(e, false));
    l.run(20);
    assert_eq!(l.state(200), State::Runs);
    (203..205).for_each(|e| l.switch(e, true));
    let ticks = l.breaks_after(200, 1000).unwrap();
    assert!((15 * 20..=16 * 20).contains(&ticks), "{ticks} ticks");
    // Everything stands still, says why, and keeps its work.
    assert_eq!([1, 100, 104, 204].map(|e| l.state(e)), [State::PinBroken; 4]);
    let before = l.progress(200);
    l.run(500);
    assert_eq!((l.pct(200), l.progress(200), before.is_some()), (0, before, true));
}

#[test]
fn a_pin_breaks_at_once_with_far_too_little_power() {
    let mut l = benches(16);
    l.online(0, true);
    l.run(200);
    assert_eq!((l.pct(200), l.state(200)), (20, State::Slowed));
    l.bench(16);
    assert!(l.breaks_after(200, 21).is_some());
}

#[test]
fn a_player_puts_the_pin_back() {
    let mut l = benches(17);
    l.online(0, true);
    assert_eq!(l.reset(100), Err(Refusal::NotPossibleHere {}));
    l.breaks_after(200, 40).unwrap();
    assert_eq!(l.reset(200), Err(Refusal::NotPossibleHere {}), "not at a machine");
    assert_eq!(l.reset(300), Err(Refusal::NotPossibleHere {}), "not at a shaft");
    assert_eq!(l.reset(999), Err(Refusal::NoSuchThing {}));
    // At any gearbox. With the same load it breaks again.
    assert_eq!(l.reset(116), Ok(vec![]));
    assert_eq!(l.reset(116), Err(Refusal::NotPossibleHere {}));
    assert!(l.breaks_after(200, 21).is_some());
    // At the wheel, with less load.
    (203..217).for_each(|e| l.switch(e, false));
    assert_eq!(l.reset(1), Ok(vec![]));
    let before = l.progress(200);
    l.run(5);
    assert_eq!((l.pct(200), l.state(200), l.state(1), l.state(116)), (100, State::Runs, State::Runs, State::Rests));
    assert!(l.progress(200) > before);
}

#[test]
fn pins_hold_while_nobody_of_the_team_is_online() {
    let mut l = benches(17);
    l.online(1, true);
    assert_eq!(l.breaks_after(200, 1000), None);
    assert_eq!((l.pct(200), l.state(200)), (19, State::Slowed));
    assert_eq!(
        l.try_change(SiteChange::Online { team: TeamId(1), online: true }),
        Err(Refusal::Invalid {}),
        "nothing new"
    );
    // The seconds of last night don't count.
    (205..217).for_each(|e| l.switch(e, false));
    assert_eq!(l.breaks_after(200, 1000), None);
    l.online(0, true);
    assert!(l.breaks_after(200, 1000).unwrap() >= 300);
    // Once broken it stays so.
    l.online(0, false);
    l.run(100);
    assert_eq!(l.state(200), State::PinBroken);
}

#[test]
fn without_any_supply_no_pin_breaks() {
    let mut l = Lab::new();
    l.online(0, true);
    l.machine(1, "horse_mill");
    l.machine(2, "hearth");
    l.recipe(2, "iron_bar").unwrap();
    l.put(2, "iron_ore", 30).unwrap();
    l.shaft(3, (1, 1), (2, 2)).unwrap();
    assert_eq!(l.breaks_after(2, 1000), None);
    assert_eq!((l.state(2), l.state(1)), (State::NoPower, State::NoFuel));
    // It starts again by itself.
    l.put(1, "barley", 1).unwrap();
    l.run(30);
    assert_eq!((l.state(2), l.state(1)), (State::Runs, State::Runs));
}

#[test]
fn networks_share_a_broken_pin() {
    let mut l = benches(17);
    l.online(0, true);
    l.breaks_after(200, 40).unwrap();
    // A second wheel with a hearth runs, until it is joined to the broken network.
    l.machine(2, "water_wheel");
    l.machine(3, "hearth");
    l.junction(4, "gearbox_1").unwrap();
    l.recipe(3, "iron_bar").unwrap();
    l.put(3, "iron_ore", 90).unwrap();
    l.shaft(10, (2, 0), (4, 0)).unwrap();
    l.shaft(11, (3, 2), (4, 1)).unwrap();
    l.run(30);
    assert_eq!(l.state(3), State::Runs);
    l.shaft(12, (4, 2), (116, 1)).unwrap();
    l.run(1);
    assert_eq!([2, 3, 4, 200].map(|e| l.state(e)), [State::PinBroken; 4]);
    // Cut apart again, each part has a broken pin of its own.
    l.change(SiteChange::Remove { entity: EntityId(12) });
    assert_eq!(l.reset(4), Ok(vec![]));
    l.run(1);
    assert_eq!([3, 200].map(|e| l.state(e)), [State::Runs, State::PinBroken]);
    // Who hangs on no shaft any more has no pin.
    l.change(SiteChange::Remove { entity: EntityId(333) });
    l.run(1);
    assert_eq!(l.state(216), State::NotConnected);
}

/// The pin that was about to break counts no longer, and the game can still be loaded.
#[test]
fn a_strained_network_joins_a_broken_one() {
    let mut l = benches(17);
    l.online(0, true);
    l.breaks_after(200, 40).unwrap();
    l.machine(2, "water_wheel");
    l.junction(149, "gearbox_1").unwrap();
    l.shaft(3, (2, 0), (149, 0)).unwrap();
    (50..54).for_each(|i| l.bench(i));
    l.run(100);
    assert_eq!((l.state(250), l.pct(250)), (State::Slowed, 83));
    l.shaft(4, (149, 2), (116, 1)).unwrap();
    for _ in 0..30 {
        l.run(1);
        assert_eq!([250, 200].map(|e| l.state(e)), [State::PinBroken; 2]);
        assert!(bytes(&l.f, 0) == bytes(&l.loaded(), 0));
    }
    l.reset(149).unwrap();
    assert!(bytes(&l.f, 0) == bytes(&l.loaded(), 0));
}

/// Between two ticks a new machine can get the place in the list of one that has just gone.
#[test]
fn what_replaces_a_machine_belongs_to_its_own_network() {
    let mut l = benches(3);
    for (wheel, gear, line) in [(10, 11, 12), (20, 21, 22)] {
        l.machine(wheel, "water_wheel");
        l.junction(gear, "gearbox_1").unwrap();
        l.shaft(line, (wheel, 0), (gear, 0)).unwrap();
    }
    l.run(30);
    // First the shaft of a bench, then the bench.
    for e in [305, 202] {
        l.change(SiteChange::Remove { entity: EntityId(e) });
    }
    l.machine(30, "hearth");
    l.recipe(30, "iron_bar").unwrap();
    l.put(30, "iron_ore", 30).unwrap();
    l.shaft(31, (30, 2), (21, 1)).unwrap();
    let mut loaded = l.loaded();
    l.run(30);
    assert_eq!((l.state(30), l.pct(30)), (State::Runs, 100));
    (0..30).for_each(|_| loaded.tick(&l.c));
    assert!(bytes(&l.f, 0) == bytes(&loaded, 0), "saving and loading made a difference");
}

#[test]
fn shafts_join_only_what_belongs_to_one_team() {
    let mut l = benches(1);
    let kind = l.c.find_transport("gearbox_1").unwrap();
    l.change(SiteChange::AddJunction { entity: EntityId(2), kind, team: TeamId(1) });
    assert_eq!(l.shaft(3, (100, 1), (2, 0)), Err(Refusal::NotYours {}));
}

#[test]
fn a_cut_shaft_stops_at_once() {
    let mut l = Lab::new();
    l.machine(1, "water_wheel");
    l.machine(2, "hearth");
    l.recipe(2, "iron_bar").unwrap();
    l.put(2, "iron_ore", 30).unwrap();
    l.shaft(3, (1, 0), (2, 2)).unwrap();
    l.run(30);
    let progress = l.progress(2);
    l.change(SiteChange::Remove { entity: EntityId(3) });
    l.run(10);
    assert_eq!((l.pct(2), l.progress(2)), (0, progress));
    l.shaft(4, (1, 0), (2, 2)).unwrap();
    l.run(10);
    assert!(l.pct(2) == 100 && l.progress(2) > progress);
}

#[test]
fn fuel_burns_only_while_somebody_draws_power() {
    let mut l = Lab::new();
    l.machine(1, "horse_mill");
    l.machine(2, "hearth");
    l.recipe(2, "iron_bar").unwrap();
    l.shaft(3, (1, 1), (2, 2)).unwrap();
    l.put(1, "barley", 3).unwrap();
    assert_eq!(l.put(1, "iron_ore", 1), Err(Refusal::NotPossibleHere {}));
    l.run(2000);
    assert_eq!((l.count(1, "barley"), l.pct(1)), (3, 100));
    // Ten bars take 5 runs of 80 ticks. A barley lasts 120 ticks at full force, and the hearth asks
    // for 5 of 24 kW: a quarter, in steps of a twentieth.
    l.put(2, "iron_ore", 15).unwrap();
    l.run(2000);
    let burnt = l.f.flows()[&l.item("barley")].burnt;
    assert_eq!((l.count(2, "iron_bar"), burnt), (10, 1));
    assert_conserved(&l.f, "at the end");
}

fn shaft_of(c: &Content, machine: &str) -> u8 {
    let m = c.machine(c.find_machine(machine).unwrap()).unwrap();
    m.ports.iter().position(|p| p.kind == PortKind::Shaft).unwrap() as u8
}

/// What the river gives costs nothing, so it goes first, and the fire burns for the rest.
#[test]
fn water_gives_before_the_fire() {
    let burnt = |watts: u32, wheel: bool| {
        let mut l = Lab::new();
        l.c.recipes.iter_mut().for_each(|r| r.power_w = Some(watts));
        l.machine(1, "wood_engine");
        l.machine(2, "hearth");
        l.recipe(2, "iron_bar").unwrap();
        let shaft = shaft_of(&l.c, "wood_engine");
        l.shaft(3, (1, shaft), (2, 2)).unwrap();
        if wheel {
            l.machine(4, "water_wheel");
            l.shaft(5, (4, shaft_of(&l.c, "water_wheel")), (2, 3)).unwrap();
        }
        l.put(1, "oak_log", 50).unwrap();
        l.put(2, "iron_ore", 100).unwrap();
        l.run(30 * 80);
        assert_eq!(l.pct(2), 100);
        l.f.flows().get(&l.item("oak_log")).map_or(0, |f| f.burnt)
    };
    // 120 seconds, and a log burns 8 at full force.
    assert_eq!((burnt(15_000, false), burnt(7_500, false)), (15, 8));
    assert_eq!((burnt(15_000, true), burnt(47_500, true)), (0, 8));
}

#[test]
fn outputs_go_to_the_ports_in_turn() {
    // The mill has two ways out: fibre goes to the first, chaff to the second.
    let mut l = Lab::new();
    l.machine(1, "mill");
    l.machine(2, "water_wheel");
    l.shaft(3, (1, 3), (2, 0)).unwrap();
    l.recipe(1, "flax_fibre").unwrap();
    l.put(1, "flax", 50).unwrap();
    for (chest, out) in [(4, 1), (5, 2)] {
        l.machine(chest, "chest");
        l.belt(chest + 10, (1, out), (chest, 0), 1).unwrap();
    }
    l.run(3000);
    assert_eq!((l.count(4, "flax_fibre"), l.count(4, "chaff")), (40, 0));
    assert_eq!((l.count(5, "flax_fibre"), l.count(5, "chaff")), (0, 20));
}

#[test]
fn chests_hold_their_slots_and_give_the_lowest_item_first() {
    let mut l = Lab::new();
    l.machine(1, "chest");
    let stack = l.c.item(l.item("plank")).unwrap().stack;
    assert_eq!(l.put(1, "plank", 20 * stack + 1), Err(Refusal::NoRoom {}));
    l.put(1, "plank", 19 * stack + 1).unwrap();
    assert_eq!(l.put(1, "iron_ore", 1), Err(Refusal::NoRoom {}));
    l.put(1, "plank", stack - 1).unwrap();
    l.take(1, "plank", 19 * stack).unwrap();
    l.put(1, "iron_ore", 3).unwrap();
    assert_eq!(l.take(1, "iron_ore", 4), Err(Refusal::NotEnoughItems {}));
    l.machine(2, "chest");
    l.belt(3, (1, 1), (2, 0), 10).unwrap();
    l.run(7 * l.gap() + 1);
    let mut first = [l.item("plank"), l.item("iron_ore")];
    first.sort();
    let on_belt: Vec<_> = l.f.belt_items(EntityId(3)).iter().map(|i| i.0).collect();
    assert_eq!(on_belt[..3], [first[0]; 3]);
    let back = l.change(SiteChange::Remove { entity: EntityId(3) });
    assert_eq!(back.iter().map(|s| s.amount).sum::<u32>(), 8);
    assert!(!l.f.port_used(port(1, 1)));
}

#[test]
fn splitters_and_mergers_take_turns() {
    let mut l = Lab::new();
    for chest in [1, 2, 3, 4, 5] {
        l.machine(chest, "chest");
    }
    l.junction(10, "splitter").unwrap();
    l.junction(11, "merger").unwrap();
    l.put(1, "plank", 90).unwrap();
    l.belt(20, (1, 1), (10, 0), 1).unwrap();
    l.belt(21, (10, 1), (2, 0), 1).unwrap();
    l.belt(22, (10, 2), (3, 0), 1).unwrap();
    l.belt(23, (10, 3), (4, 0), 1).unwrap();
    l.run(100 * l.gap());
    assert_eq!([2, 3, 4].map(|e| l.count(e, "plank")), [30, 30, 30]);
    l.belt(24, (2, 1), (11, 1), 1).unwrap();
    l.belt(25, (3, 1), (11, 2), 1).unwrap();
    l.belt(26, (4, 1), (11, 3), 1).unwrap();
    l.belt(27, (11, 0), (5, 0), 1).unwrap();
    l.run(50 * l.gap());
    let left = [2, 3, 4].map(|e| l.count(e, "plank"));
    assert!(left[0].abs_diff(left[2]) <= 1 && left[0].abs_diff(left[1]) <= 1, "{left:?}");
    l.run(60 * l.gap());
    assert_eq!(l.count(5, "plank"), 90);
}

#[test]
fn a_splitter_shares_out_exactly() {
    let mut l = Lab::new();
    for chest in [1, 2, 3] {
        l.machine(chest, "chest");
    }
    l.junction(10, "splitter").unwrap();
    l.put(1, "plank", 80).unwrap();
    l.belt(20, (1, 1), (10, 0), 1).unwrap();
    l.belt(21, (10, 1), (2, 0), 1).unwrap();
    l.belt(22, (10, 2), (3, 0), 1).unwrap();
    let entity = EntityId(10);
    let share = |port, filter| SiteChange::SetFilter { entity, port, filter };
    l.change(share(1, Filter::Share { parts: 3 }));
    assert_eq!(l.f.view(&l.c, entity).unwrap().filters.len(), 3);
    l.run(40 * l.gap());
    // Saved and read back in the middle of a round, it goes on alike.
    let mut bytes = vec![];
    l.f.write_site(SiteId(0), &mut bytes);
    let mut again = ff_factory::Factory::new(&l.c, 1);
    again.read_site(&l.c, SiteId(0), &mut ff_base::Reader::new(&bytes)).unwrap();
    let mut twice = vec![];
    again.write_site(SiteId(0), &mut twice);
    assert_eq!(bytes, twice);
    l.run(80 * l.gap());
    assert_eq!([2, 3].map(|e| l.count(e, "plank")), [60, 20]);
    // Without shares it is a plain splitter again.
    l.change(share(1, Filter::Anything {}));
    assert_eq!(l.f.view(&l.c, entity).unwrap().filters, vec![]);
}

#[test]
fn a_priority_merger_serves_its_first_entrance_first() {
    let mut l = Lab::new();
    for chest in [1, 2, 3] {
        l.machine(chest, "chest");
    }
    l.junction(10, "priority_merger").unwrap();
    l.put(1, "plank", 30).unwrap();
    l.put(2, "iron_bar", 30).unwrap();
    // The goods that wait are already there when the merger starts to take them.
    l.belt(20, (1, 1), (10, 1), 1).unwrap();
    l.belt(21, (2, 1), (10, 2), 1).unwrap();
    l.run(20 * l.gap());
    l.belt(22, (10, 0), (3, 0), 1).unwrap();
    l.run(25 * l.gap());
    // Both belts are full all the time, and only the first one gets through, apart from one
    // item that took the empty place while the first belt moved up.
    assert!(l.count(3, "plank") >= 20, "{}", l.count(3, "plank"));
    assert!(l.count(3, "iron_bar") <= 1, "{}", l.count(3, "iron_bar"));
    // When the first has nothing left, the second goes on.
    l.run(80 * l.gap());
    assert_eq!((l.count(3, "plank"), l.count(3, "iron_bar")), (30, 30));
}

#[test]
fn a_belt_waits_with_an_item_nobody_needs() {
    let mut l = Lab::new();
    l.machine(1, "chest");
    l.machine(2, "hearth");
    l.recipe(2, "iron_bar").unwrap();
    l.put(1, "copper_ore", 5).unwrap();
    let gap = l.gap();
    l.belt(3, (1, 1), (2, 0), 2).unwrap();
    l.run(300);
    assert_eq!(l.f.belt_items(EntityId(3)).iter().map(|i| i.1).collect::<Vec<_>>(), [2 * gap, gap, 0]);
    l.recipe(2, "copper_bar").unwrap();
    l.run(300);
    // All arrive: a belt fills up to two runs, 6 pieces.
    assert_eq!(l.count(2, "copper_ore"), 5);
    l.put(1, "copper_ore", 50).unwrap();
    l.run(300);
    assert_eq!(l.count(2, "copper_ore"), 6);
    l.put(2, "copper_ore", 20).unwrap();
    assert_eq!(l.count(2, "copper_ore"), 26);
}

#[test]
fn nonsense_is_refused() {
    use Refusal::*;
    let mut l = Lab::new();
    let gap = l.gap();
    l.machine(1, "chest");
    l.machine(2, "chest");
    l.machine(3, "hearth");
    l.junction(4, "gearbox_1").unwrap();
    assert_eq!(l.any_belt(9, (1, 1), (2, 0), gap, 0), Err(Invalid {}));
    assert_eq!(l.any_belt(9, (1, 1), (2, 0), gap - 1, gap), Err(Invalid {}));
    // The speed of another belt.
    assert_eq!(l.any_belt(9, (1, 1), (2, 0), 10 * gap, gap - 1), Err(Invalid {}));
    assert_eq!(l.any_belt(9, (1, 1), (2, 0), 10 * gap, gap + 1), Err(Invalid {}));
    assert_eq!(l.any_belt(9, (1, 1), (2, 0), 100_001, gap), Err(Invalid {}));
    assert_eq!(l.belt(9, (1, 0), (2, 0), 1), Err(WrongPort {}));
    assert_eq!(l.belt(9, (1, 1), (2, 1), 1), Err(WrongPort {}));
    assert_eq!(l.belt(9, (1, 7), (2, 0), 1), Err(WrongPort {}));
    assert_eq!(l.belt(9, (1, 1), (3, 2), 1), Err(WrongPort {}));
    assert_eq!(l.belt(9, (1, 1), (77, 0), 1), Err(NoSuchThing {}));
    assert_eq!(l.belt(2, (1, 1), (2, 0), 1), Err(Invalid {}));
    l.any_belt(5, (1, 1), (2, 0), 100_000, gap).unwrap();
    assert_eq!(l.belt(9, (1, 1), (3, 0), 1), Err(PortTaken {}));
    assert_eq!(l.belt(9, (5, 0), (3, 0), 1), Err(WrongPort {}));
    assert_eq!(l.try_change(SiteChange::Remove { entity: EntityId(1) }), Err(PortTaken {}));
    assert_eq!(l.shaft(9, (4, 0), (4, 0)), Err(WrongPort {}));
    assert_eq!(l.shaft(9, (4, 0), (1, 0)), Err(WrongPort {}));
    l.shaft(6, (4, 0), (3, 2)).unwrap();
    assert_eq!(l.shaft(9, (4, 0), (4, 1)), Err(PortTaken {}));
    assert_eq!(l.try_change(SiteChange::Remove { entity: EntityId(3) }), Err(PortTaken {}));
    assert_eq!(l.put(1, "plank", 0), Err(Invalid {}));
    assert_eq!(l.take(1, "plank", 0), Err(Invalid {}));
    assert_eq!(l.put(1, "water", 1), Err(NotPossibleHere {}));
    assert_eq!(l.put(3, "plank", 1), Err(NotPossibleHere {}));
    assert_eq!(l.put(5, "plank", 1), Err(NotPossibleHere {}));
    assert_eq!(l.recipe(3, "plank"), Err(NotPossibleHere {}));
    assert_eq!(l.recipe(1, "plank"), Err(NotPossibleHere {}));
    assert_eq!(l.recipe(77, "plank"), Err(NoSuchThing {}));
    let unknown = SiteChange::SetRecipe { entity: EntityId(3), recipe: Some(RecipeId(u16::MAX)) };
    assert_eq!(l.try_change(unknown), Err(NoSuchThing {}));
    assert_eq!(l.extractor(9, "mine_head_1", "oak_log", 100), Err(NotPossibleHere {}));
    assert_eq!(l.extractor(9, "mine_head_1", "iron_ore", 0), Err(Invalid {}));
    assert_eq!(l.extractor(9, "mine_head_1", "iron_ore", u16::MAX), Err(Invalid {}));
    assert_eq!(l.extractor(9, "chest", "iron_ore", 100), Err(Invalid {}));
    assert_eq!(l.junction(9, "belt_1"), Err(NotPossibleHere {}));
}

#[test]
fn what_cannot_work_yet_is_refused() {
    let mut l = Lab::new();
    let refused = Err(Refusal::NotPossibleHere {});
    // Belts carry away what a fuel leaves, so a liquid can't be left.
    let (great, water) = (l.c.find_machine("great_engine").unwrap(), l.item("water"));
    l.c.machines[usize::from(great.0)].fuels[0].leaves[0].item = water;
    let add = SiteChange::AddMachine { entity: EntityId(1), kind: great, deposit: None, team: TeamId(0) };
    assert_eq!(l.try_change(add), refused);
    l.junction(1, "merger").unwrap();
}

#[test]
fn force_passes_through_machines() {
    // A wheel, then hearths in a row, each on the shaft that comes out of the one before.
    let mut l = Lab::new();
    let hearth = l.c.machine(l.c.find_machine("hearth").unwrap()).unwrap();
    let side = |x| hearth.ports.iter().position(|p| p.kind == PortKind::Shaft && p.out.x == x).unwrap() as u8;
    let (west, east) = (side(-1), side(1));
    l.machine(1, "water_wheel");
    for e in [2, 3, 4] {
        l.machine(e, "hearth");
        l.recipe(e, "iron_bar").unwrap();
        l.put(e, "iron_ore", 30).unwrap();
    }
    l.shaft(10, (1, 0), (2, west)).unwrap();
    l.shaft(11, (2, east), (3, west)).unwrap();
    // The other way round it is the same.
    l.shaft(12, (3, east), (4, east)).unwrap();
    l.run(50);
    for e in [2, 3, 4] {
        assert_eq!((l.pct(e), l.progress(e).is_some_and(|p| p > 0)), (100, true), "hearth {e}");
    }
    // Also through one that is switched off, but not through one that is cut off.
    l.change(SiteChange::SetSwitch { entity: EntityId(2), on: false });
    l.run(30);
    assert_eq!([2, 3, 4].map(|e| l.pct(e)), [100, 100, 100]);
    l.change(SiteChange::Remove { entity: EntityId(11) });
    l.run(1);
    assert_eq!([2, 3, 4].map(|e| l.pct(e)), [100, 0, 0]);
}

/// Runs of hearth 1 in an hour at each speed, one speed after the other.
#[test]
fn every_speed_is_exact_over_an_hour() {
    let mut l = Lab::new();
    l.c = common::fast(l.c);
    l.machine(1, "hearth");
    l.recipe(1, "iron_bar").unwrap();
    for (e, from) in [(2, (2, 0)), (4, (4, 0))] {
        l.machine(e, "water_wheel");
        l.shaft(e + 1, from, (1, e as u8 / 2 + 1)).unwrap();
    }
    let ticks = u64::from(l.c.recipe(l.c.find_recipe("iron_bar").unwrap()).unwrap().ticks);
    let (ore, bar) = (l.item("iron_ore"), l.item("iron_bar"));
    let mut work = 0;
    for speed in [37, 133, 250, 1, 100] {
        l.change(SiteChange::SetSpeed { entity: EntityId(1), speed });
        for _ in 0..720 {
            let have = l.count(1, "iron_bar");
            if have > 0 {
                l.take(1, "iron_bar", have).unwrap();
            }
            let missing = 90 - l.count(1, "iron_ore");
            if missing > 0 {
                l.put(1, "iron_ore", missing).unwrap();
            }
            l.run(100);
        }
        // The very first tick only starts the machine.
        work += 72_000 * u64::from(speed);
        let runs = (work - 37) / (ticks * 100);
        let per = 2;
        assert_eq!(l.f.flows()[&bar].made, per * runs, "after {speed}%");
        assert_eq!(l.f.flows()[&ore].used, 3 * runs);
    }
    assert_conserved(&l.f, "at the end");
}

#[test]
fn power_follows_the_curve() {
    // Two wheels give 80 kW. At 100% a hearth draws 5 kW, so 16 of them draw it all.
    let mut l = Lab::new();
    l.c = common::fast(l.c);
    let (mut free, mut hearths) = ((1, 0), vec![]);
    l.machine(1, "water_wheel");
    for i in 0..16 {
        let (gear, hearth) = (100 + i, 200 + i);
        l.junction(gear, "gearbox_1").unwrap();
        l.shaft(300 + 3 * i, free, (gear, 0)).unwrap();
        free = (gear, 1);
        l.machine(hearth, "hearth");
        l.recipe(hearth, "iron_bar").unwrap();
        l.put(hearth, "iron_ore", 90).unwrap();
        l.shaft(301 + 3 * i, (gear, 2), (hearth, 2)).unwrap();
        hearths.push(hearth);
    }
    l.machine(2, "water_wheel");
    l.shaft(400, free, (2, 0)).unwrap();
    // Speed, and what it takes: points of the curve and one between two of them.
    for (speed, power) in [(100, 100), (25, 20), (50, 44), (75, 72), (125, 133), (150, 165), (200, 240), (250, 330)] {
        for e in &hearths {
            l.change(SiteChange::SetSpeed { entity: EntityId(*e), speed });
            let missing = 90 - l.count(*e, "iron_ore");
            if missing > 0 {
                l.put(*e, "iron_ore", missing).unwrap();
            }
        }
        l.run(41);
        let watts = (5000 * power as u32).div_ceil(100);
        // 125% lies half way between 100 and 165.
        let watts = if speed == 125 { 6625 } else { watts };
        assert_eq!(u32::from(l.pct(200)), (80_000 * 100 / (16 * watts)).min(100), "{speed}%");
    }
}

#[test]
fn a_speed_changes_only_the_pace() {
    let mut l = Lab::new();
    l.machine(1, "hearth");
    l.machine(2, "water_wheel");
    l.shaft(3, (1, 2), (2, 0)).unwrap();
    l.recipe(1, "iron_bar").unwrap();
    l.put(1, "iron_ore", 3).unwrap();
    let speed = |entity, speed| SiteChange::SetSpeed { entity: EntityId(entity), speed };
    // More than 100% needs parts, and there are none yet.
    for wrong in [0, 101, 250, 255] {
        assert_eq!(l.try_change(speed(1, wrong)), Err(Refusal::Invalid {}), "{wrong}%");
    }
    assert_eq!(l.try_change(speed(2, 50)), Err(Refusal::NotPossibleHere {}));
    assert_eq!(l.try_change(speed(9, 50)), Err(Refusal::NoSuchThing {}));
    // Half a run at full speed, and the other half in twice the time.
    l.run(41);
    assert_eq!(l.progress(1), Some(500));
    l.change(speed(1, 50));
    assert_eq!(l.progress(1), Some(500));
    l.run(40);
    assert_eq!(l.progress(1), Some(750));
    l.run(40);
    assert_eq!((l.progress(1), l.count(1, "iron_bar")), (None, 2));
    // The speed stays with a new recipe.
    l.recipe(1, "copper_bar").unwrap();
    assert_eq!(l.f.view(&l.c, EntityId(1)).unwrap().speed, 50);
}

/// Tiers of a hearth at the horse mill: speed, power and the work begun follow at once.
#[test]
fn a_better_tier_is_faster_and_draws_more() {
    let mut l = Lab::new();
    let hearth = l.c.find_machine("hearth").unwrap();
    let recipe = l.c.find_recipe("iron_bar").unwrap();
    let ticks = {
        let r = &mut l.c.recipes[usize::from(recipe.0)];
        (r.ticks, r.power_w) = (1300, Some(10_000));
        r.ticks
    };
    let tiers: Vec<(u32, u32)> =
        l.c.machine(hearth).unwrap().tiers.iter().map(|t| (t.speed_pct, t.power_pct)).collect();
    let wheel = l.c.find_machine("water_wheel").unwrap();
    l.c.machines[usize::from(wheel.0)].generates_w = 1_000_000;
    l.machine(1, "water_wheel");
    l.machine(2, "hearth");
    l.recipe(2, "iron_bar").unwrap();
    l.shaft(3, (1, 0), (2, 2)).unwrap();
    let ore = l.item("iron_ore");
    let entity = EntityId(2);
    let run_time = |l: &mut Lab| {
        l.change(SiteChange::SetRecipe { entity, recipe: None });
        l.change(SiteChange::SetRecipe { entity, recipe: Some(recipe) });
        l.change(SiteChange::Put { entity, item: ore, amount: 20 });
        let bar = l.item("iron_bar");
        let made = |l: &Lab| l.f.flows().get(&bar).map_or(0, |f| f.made);
        let before = made(l);
        (0..=ticks + 25).find(|_| {
            l.f.tick(&l.c);
            made(l) > before
        })
    };
    let near = |time: Option<u32>, pct: u32| time.unwrap().abs_diff(ticks * 100 / pct) <= 21;
    assert!(near(run_time(&mut l), 100));
    assert_eq!(l.try_change(SiteChange::KeyPart { entity, inside: true }), Err(Refusal::NotPossibleHere {}));
    let mut before = (100, 100);
    for now in tiers {
        l.change(SiteChange::Upgrade { entity });
        // Until the part is in, it is like the tier before.
        assert!(l.f.view(&l.c, entity).unwrap().part_missing);
        assert!(near(run_time(&mut l), before.0));
        assert_eq!(l.f.view(&l.c, entity).unwrap().watts, 100 * before.1);
        assert_eq!(l.try_change(SiteChange::Upgrade { entity }), Err(Refusal::NotEnoughItems {}));
        let without = l.f.built_in(&l.c, entity);
        l.change(SiteChange::KeyPart { entity, inside: true });
        assert_eq!(l.f.built_in(&l.c, entity).len(), without.len() + 1);
        assert!(near(run_time(&mut l), now.0));
        assert_eq!(l.f.view(&l.c, entity).unwrap().watts, 100 * now.1);
        // A thief takes it: one tier back, and nothing stands still.
        l.change(SiteChange::KeyPart { entity, inside: false });
        assert!(near(run_time(&mut l), before.0));
        l.change(SiteChange::KeyPart { entity, inside: true });
        before = now;
    }
    assert_eq!(l.try_change(SiteChange::Upgrade { entity }), Err(Refusal::NotPossibleHere {}));
    // A chest has no tiers.
    l.machine(9, "chest");
    assert_eq!(l.try_change(SiteChange::Upgrade { entity: EntityId(9) }), Err(Refusal::NotPossibleHere {}));
}

/// A better burner gives more and eats more.
#[test]
fn a_better_generator_burns_faster() {
    let mut l = Lab::new();
    let mill = l.c.find_machine("horse_mill").unwrap();
    let hearth = &l.c.machines[usize::from(l.c.find_machine("hearth").unwrap().0)];
    let tiers = hearth.tiers.clone();
    l.c.machines[usize::from(mill.0)].tiers = tiers;
    let burnt = |upgraded: bool| {
        let mut l = Lab { f: Factory::new(&l.c, 1), c: l.c.clone() };
        l.machine(1, "horse_mill");
        l.machine(2, "hearth");
        l.recipe(2, "iron_bar").unwrap();
        l.shaft(3, (1, 1), (2, 2)).unwrap();
        l.c.recipes.iter_mut().for_each(|r| r.power_w = Some(30_000));
        l.change(SiteChange::SetRecipe { entity: EntityId(2), recipe: None });
        l.recipe(2, "iron_bar").unwrap();
        if upgraded {
            l.change(SiteChange::Upgrade { entity: EntityId(1) });
            l.change(SiteChange::KeyPart { entity: EntityId(1), inside: true });
        }
        let (barley, ore) = (l.item("barley"), l.item("iron_ore"));
        l.change(SiteChange::Put { entity: EntityId(1), item: barley, amount: 50 });
        l.change(SiteChange::Put { entity: EntityId(2), item: ore, amount: 50 });
        (0..100).for_each(|_| l.f.tick(&l.c));
        let pct = l.f.view(&l.c, EntityId(2)).unwrap().power_pct;
        // The hearth has work for longer.
        (0..1100).for_each(|_| l.f.tick(&l.c));
        (pct, l.f.flows()[&barley].burnt)
    };
    let (plain, better) = (burnt(false), burnt(true));
    assert_eq!((plain.0, better.0), (80, 100));
    // Barley lasts 120 ticks, and then 120 / 1.4.
    assert_eq!((plain.1, better.1), (10, 14));
}

#[test]
fn quick_fuel_burns_to_the_drop() {
    let mut l = Lab::new();
    let engine = usize::from(l.c.find_machine("oil_engine").unwrap().0);
    let oil = l.item("heavy_oil");
    // So that it can be put in by hand.
    l.c.items[usize::from(oil.0)].form = Form::Solid;
    let ticks = l.c.machines[engine].fuels.iter().find(|f| f.item == oil).unwrap().ticks;
    l.c.machines[engine].fuels.retain(|f| f.item == oil);
    // At its best it gives just what the hearth asks for, so it burns as fast as it can.
    l.c.machines[engine].generates_w = 1_500;
    let tiers = l.c.machines[engine].tiers.clone();
    l.machine(1, "oil_engine");
    l.machine(2, "hearth");
    l.c.recipes.iter_mut().for_each(|r| r.ticks = 1_000_000);
    l.recipe(2, "iron_bar").unwrap();
    let shaft = |c: &Content, id: &str| {
        let m = c.machine(c.find_machine(id).unwrap()).unwrap();
        m.ports.iter().position(|p| p.kind == PortKind::Shaft).unwrap() as u8
    };
    l.shaft(3, (1, shaft(&l.c, "oil_engine")), (2, shaft(&l.c, "hearth"))).unwrap();
    for tier in &tiers {
        l.change(SiteChange::Upgrade { entity: EntityId(1) });
        if tier.key_part.is_some() {
            l.change(SiteChange::KeyPart { entity: EntityId(1), inside: true });
        }
    }
    let ore = l.item("iron_ore");
    l.change(SiteChange::Put { entity: EntityId(2), item: ore, amount: 50 });
    let hand = |l: &mut Lab, n: u32| {
        for _ in 0..n {
            while l.put(1, "heavy_oil", 1).is_ok() {}
            l.f.tick(&l.c);
        }
        l.f.flows()[&oil].burnt
    };
    let before = hand(&mut l, 100);
    let burnt = hand(&mut l, 2000) - before;
    let right = 2000 * u64::from(tiers.last().unwrap().power_pct) / (100 * u64::from(ticks));
    assert!(burnt.abs_diff(right) <= 1, "{burnt} of {right}");
}

/// Parts in a hearth: slower but every tenth run takes no ore, faster for more force, asleep
/// without the tier that gives their slot, kept by a save and handed back with the machine.
#[test]
fn parts_give_something_and_take_something() {
    let mut l = Lab::new();
    let wheel = l.c.find_machine("water_wheel").unwrap();
    l.c.machines[usize::from(wheel.0)].generates_w = 1_000_000;
    let recipe = l.c.find_recipe("iron_bar").unwrap();
    let (ticks, per) = {
        let r = &mut l.c.recipes[usize::from(recipe.0)];
        (r.ticks, r.power_w) = (100, Some(10_000));
        (100, r.inputs[0].1)
    };
    l.machine(1, "water_wheel");
    l.machine(2, "hearth");
    l.recipe(2, "iron_bar").unwrap();
    l.shaft(3, (1, 0), (2, 2)).unwrap();
    let entity = EntityId(2);
    let (lining, gears) = (l.item("thick_lining"), l.item("brisk_gears"));
    let part = |slot, item| SiteChange::SetPart { entity, slot, item };
    // Not in the wrong slot, and the drive comes with the first better tier.
    assert_eq!(l.try_change(part(1, Some(lining))), Err(Refusal::NotPossibleHere {}));
    assert_eq!(l.try_change(part(1, Some(gears))), Err(Refusal::NotPossibleHere {}));
    assert_eq!(l.try_change(part(0, None)), Err(Refusal::Invalid {}));
    l.change(part(0, Some(lining)));
    assert_eq!(l.try_change(part(0, Some(lining))), Err(Refusal::Invalid {}));
    l.put(2, "iron_ore", per * 20).unwrap();
    let bar = l.item("iron_bar");
    l.run(ticks * 100 / 75 * 9 + ticks);
    // Halfway through the tenth run, which took nothing: saved and read back it goes on alike.
    let mut bytes = vec![];
    l.f.write_site(SiteId(0), &mut bytes);
    let mut again = ff_factory::Factory::new(&l.c, 1);
    again.read_site(&l.c, SiteId(0), &mut ff_base::Reader::new(&bytes)).unwrap();
    let mut twice = vec![];
    again.write_site(SiteId(0), &mut twice);
    assert_eq!(bytes, twice);
    assert_eq!(again.parts(entity)[0], Some(lining));
    l.run(ticks * 100 / 75 * 2);
    (0..ticks * 100 / 75 * 2).for_each(|_| again.tick(&l.c));
    // Twelve runs have begun, and the tenth of them left its ore where it was.
    assert_eq!(l.count(2, "iron_ore"), per * 20 - per * 11);
    let made = |f: &ff_factory::Factory| f.flows().get(&bar).map_or(0, |f| f.made);
    assert_eq!(made(&l.f), made(&again));
    assert!(made(&l.f) > 0);
    assert_eq!(l.f.built_in(&l.c, entity), vec![(lining, 1)]);
    // A drive part works from tier 1 with its key part, and sleeps without it.
    l.change(SiteChange::Upgrade { entity });
    l.change(SiteChange::KeyPart { entity, inside: true });
    let plain = l.f.view(&l.c, entity).unwrap().watts;
    l.change(part(1, Some(gears)));
    assert!(l.f.view(&l.c, entity).unwrap().watts > plain);
    l.change(SiteChange::KeyPart { entity, inside: false });
    assert_eq!(l.f.view(&l.c, entity).unwrap().watts, 10_000);
    l.change(part(1, None));
    l.change(part(0, None));
    assert_eq!(l.f.parts(entity), [None; 6]);
}

/// Each Winding Spring lets a machine be set faster, and faster costs more force.
#[test]
fn speed_parts_raise_the_highest_speed() {
    let mut l = Lab::new();
    l.machine(1, "water_wheel");
    l.machine(2, "hearth");
    l.recipe(2, "iron_bar").unwrap();
    let entity = EntityId(2);
    let spring = l.item("speed_spring");
    let part = |slot, item| SiteChange::SetPart { entity, slot, item };
    let speed = |speed| SiteChange::SetSpeed { entity, speed };
    let view = |l: &Lab| l.f.view(&l.c, entity).unwrap();
    assert_eq!(view(&l).fastest, Some(100));
    assert_eq!(l.try_change(speed(150)), Err(Refusal::Invalid {}));
    // Not in the slot of a tool.
    assert_eq!(l.try_change(part(0, Some(spring))), Err(Refusal::NotPossibleHere {}));
    let plain = view(&l).watts;
    for (slot, most) in [(3, 150), (4, 200), (5, 250)] {
        l.change(part(slot, Some(spring)));
        assert_eq!(view(&l).fastest, Some(most));
    }
    l.change(speed(250));
    assert!(view(&l).watts > plain * 5 / 2, "faster costs more than its share");
    assert_eq!(l.f.built_in(&l.c, entity), vec![(spring, 1); 3]);
    // Saved and read back it is still as fast.
    let mut bytes = vec![];
    l.f.write_site(SiteId(0), &mut bytes);
    let mut again = ff_factory::Factory::new(&l.c, 1);
    again.read_site(&l.c, SiteId(0), &mut ff_base::Reader::new(&bytes)).unwrap();
    assert_eq!(again.view(&l.c, entity).unwrap().speed, 250);
    let mut twice = vec![];
    again.write_site(SiteId(0), &mut twice);
    assert_eq!(bytes, twice);
    // Content that allows less brings the setting down, and content without the spring
    // parks it.
    let mut c = l.c.clone();
    c.balance.insert("speed_pct_per_part".into(), 20);
    let mut less = ff_factory::Factory::new(&c, 1);
    less.read_site(&c, SiteId(0), &mut ff_base::Reader::new(&bytes)).unwrap();
    assert_eq!(less.view(&c, entity).unwrap().speed, 160);
    c.parts.retain(|p| p.item != spring);
    let mut none = ff_factory::Factory::new(&c, 1);
    none.read_site(&c, SiteId(0), &mut ff_base::Reader::new(&bytes)).unwrap();
    assert_eq!(none.view(&c, entity).unwrap().speed, 100);
    assert_eq!(none.contents(&c, entity), vec![Stack { item: spring, amount: 3 }]);
    // Taking a spring out slows the machine down with it.
    l.change(part(4, None));
    assert_eq!((view(&l).speed, view(&l).fastest), (200, Some(200)));
}

/// A save with parts loads into content that no longer has them: they are parked, not lost.
/// A forged one can't overflow the count.
#[test]
fn a_part_the_content_dropped_is_parked() {
    let mut l = Lab::new();
    l.machine(1, "hearth");
    let entity = EntityId(1);
    let lining = l.item("thick_lining");
    l.change(SiteChange::SetPart { entity, slot: 0, item: Some(lining) });
    let mut bytes = vec![];
    l.f.write_site(SiteId(0), &mut bytes);
    l.c.parts.retain(|p| p.item != lining);
    let mut again = ff_factory::Factory::new(&l.c, 1);
    again.read_site(&l.c, SiteId(0), &mut ff_base::Reader::new(&bytes)).unwrap();
    assert_eq!(again.parts(entity), [None; 6]);
    assert_eq!(again.contents(&l.c, entity), vec![Stack { item: lining, amount: 1 }]);
    // Cut short anywhere in the slots, it is refused and not a panic.
    for short in 1..6 {
        let cut = &bytes[..bytes.len() - short];
        let _ = ff_factory::Factory::new(&l.c, 1).read_site(&l.c, SiteId(0), &mut ff_base::Reader::new(cut));
    }
}

/// The great engine leaves a clinker for every fourth cake, stops when there is no room for
/// more, and keeps its count in a save.
#[test]
fn an_engine_leaves_something_behind() {
    let mut l = Lab::new();
    // Without its water, which would need pipes and a pump here.
    let great = l.c.find_machine("great_engine").unwrap();
    l.c.machines[usize::from(great.0)].needs.clear();
    l.c.machines[usize::from(great.0)].generates_w = 5_000;
    l.f = ff_factory::Factory::new(&l.c, 1);
    l.machine(1, "great_engine");
    l.machine(2, "hearth");
    l.recipe(2, "iron_bar").unwrap();
    l.shaft(3, (1, 3), (2, 2)).unwrap();
    let engine = EntityId(1);
    let (cake, clinker) = (l.item("blackfire_cake"), l.item("clinker"));
    l.put(2, "iron_ore", 100).unwrap();
    l.put(1, "blackfire_cake", 6).unwrap();
    l.run(65 * 6);
    let inside = |f: &ff_factory::Factory, c: &Content| f.contents(c, engine);
    assert_eq!(l.f.flows()[&cake].burnt, 6);
    assert_eq!(inside(&l.f, &l.c), vec![Stack { item: clinker, amount: 1 }]);
    let mut bytes = vec![];
    l.f.write_site(SiteId(0), &mut bytes);
    let mut again = ff_factory::Factory::new(&l.c, 1);
    again.read_site(&l.c, SiteId(0), &mut ff_base::Reader::new(&bytes)).unwrap();
    let mut twice = vec![];
    again.write_site(SiteId(0), &mut twice);
    assert_eq!(bytes, twice);
    // Two more cakes make the eighth, and so the second clinker.
    let put = SiteChange::Put { entity: engine, item: cake, amount: 2 };
    l.change(put.clone());
    again.change(&l.c, SiteId(0), &put).unwrap();
    l.run(65 * 3);
    (0..65 * 3).for_each(|_| again.tick(&l.c));
    let two = vec![Stack { item: clinker, amount: 2 }];
    assert_eq!((inside(&l.f, &l.c), inside(&again, &l.c)), (two.clone(), two));
}

/// With no room for another clinker the great engine stops, and its cakes stay.
#[test]
fn an_engine_full_of_leftovers_stops() {
    let mut l = Lab::new();
    let great = l.c.find_machine("great_engine").unwrap();
    l.c.machines[usize::from(great.0)].needs.clear();
    l.c.machines[usize::from(great.0)].generates_w = 5_000;
    let (cake, clinker) = (l.item("blackfire_cake"), l.item("clinker"));
    l.c.items[usize::from(clinker.0)].stack = 2;
    l.f = ff_factory::Factory::new(&l.c, 1);
    l.machine(1, "great_engine");
    l.machine(2, "hearth");
    l.recipe(2, "iron_bar").unwrap();
    l.shaft(3, (1, 3), (2, 2)).unwrap();
    l.put(2, "iron_ore", 100).unwrap();
    l.put(1, "blackfire_cake", 16).unwrap();
    l.run(65 * 30);
    assert_eq!(l.f.flows()[&clinker].made, 2);
    assert_eq!(l.f.flows()[&cake].burnt, 11);
    l.take(1, "clinker", 2).unwrap();
    l.run(65 * 10);
    assert_eq!(l.f.flows()[&clinker].made, 4);
}

/// Ten belts of ten places over nine posts, from one chest to whatever takes at the end.
fn long_line(to: &str, recipe: Option<&str>, planks: u32) -> Lab {
    let mut l = Lab::new();
    l.machine(1, "chest");
    l.machine(2, to);
    if let Some(r) = recipe {
        l.recipe(2, r).unwrap();
    }
    l.put(1, "plank", planks).unwrap();
    (1..10).for_each(|post| {
        l.junction(100 + post, "goods_post").unwrap();
    });
    for n in 0..10 {
        let from = if n == 0 { (1, 1) } else { (100 + n, 1) };
        let end = if n == 9 { (2, 0) } else { (101 + n, 0) };
        l.belt(200 + n, from, end, 10).unwrap();
    }
    l
}

fn on_the_line(l: &Lab) -> Vec<usize> {
    (200..210).map(|b| l.f.belt_items(EntityId(b)).len()).collect()
}

#[test]
fn posts_make_a_line_long_and_add_no_pause() {
    let mut l = long_line("chest", None, 200);
    // The first one needs as long as on one belt of the whole length.
    l.run(100 * l.gap());
    assert_eq!(l.count(2, "plank"), 0);
    l.run(2);
    assert_eq!(l.count(2, "plank"), 1);
    l.run(50 * l.gap());
    assert_eq!(l.count(2, "plank"), 51);
}

#[test]
fn a_blocked_line_fills_every_piece_and_the_posts_hold_nothing() {
    let mut l = long_line("hearth", Some("iron_bar"), 200);
    l.run(300 * l.gap());
    assert_eq!(on_the_line(&l), vec![11; 10]);
    assert_eq!(l.count(1, "plank"), 90);
    // Whatever goes at the end, the line up to the last post keeps its goods.
    l.change(SiteChange::Remove { entity: EntityId(209) });
    l.change(SiteChange::Remove { entity: EntityId(2) });
    assert_eq!(on_the_line(&l)[..9], [11; 9]);
    assert_conserved(&l.f, "with an open end");
}

/// The second the pin breaks in, to the tick: 15 seconds of too little hold, the 16th does not.
#[test]
fn a_pin_holds_for_15_seconds_and_no_longer() {
    let mut l = benches(5);
    l.online(0, true);
    l.run(15 * 20);
    assert_eq!(l.state(200), State::Slowed);
    l.run(20);
    assert_eq!(l.state(200), State::PinBroken);
}

/// When the last piece of fuel is burnt there is no supply at all, and that strains nothing.
#[test]
fn the_last_piece_of_fuel_breaks_no_pin() {
    let mut l = Lab::new();
    l.online(0, true);
    l.machine(1, "horse_mill");
    l.machine(2, "hearth");
    l.recipe(2, "iron_bar").unwrap();
    l.put(2, "iron_ore", 90).unwrap();
    l.shaft(3, (1, 1), (2, 2)).unwrap();
    l.put(1, "barley", 1).unwrap();
    assert_eq!(l.breaks_after(2, 1000), None);
    assert_eq!((l.state(2), l.state(1)), (State::NoPower, State::NoFuel));
}

/// Made, left and arrived are three counts. What leaves a mine arrives a belt's length later.
#[test]
fn made_left_and_arrived_are_counted_apart() {
    let mut l = Lab::new();
    l.machine(1, "water_wheel");
    l.extractor(2, "mine_head_1", "iron_ore", 100).unwrap();
    l.machine(3, "chest");
    l.shaft(4, (1, 0), (2, 1)).unwrap();
    l.belt(5, (2, 0), (3, 0), 20).unwrap();
    l.run(20 * 20);
    let (mine, chest) = (l.f.counted(EntityId(2)).unwrap(), l.f.counted(EntityId(3)).unwrap());
    let (made, left) = (mine.made.unwrap(), mine.left);
    assert!(left > 0 && made >= left && chest.arrived < left, "made {made}, left {left}, arrived {}", chest.arrived);
    assert_eq!((chest.made, mine.whole, chest.arrived), (None, false, l.count(3, "iron_ore")));
    l.run(6 * 60 * 20);
    assert!(l.f.counted(EntityId(2)).unwrap().whole);
    assert_eq!(l.loaded().counted(EntityId(3)).unwrap().arrived, 0, "counting starts anew after loading");
}

/// A store takes no more of a good than its limit says, from hands and belts alike, and keeps
/// what it has. The limit is saved.
#[test]
fn a_store_takes_no_more_than_its_limit() {
    let mut l = Lab::new();
    l.machine(1, "chest");
    l.machine(2, "chest");
    let (ore, nail) = (l.item("iron_ore"), l.item("nail"));
    let limit = |item, most| SiteChange::SetStoreLimit { entity: EntityId(2), item, most };
    l.put(1, "iron_ore", 30).unwrap();
    l.change(limit(Some(ore), Some(5)));
    l.change(limit(None, Some(0)));
    assert_eq!(l.put(2, "nail", 1), Err(Refusal::NoRoom {}), "nothing else");
    assert_eq!(l.put(2, "iron_ore", 6), Err(Refusal::NoRoom {}));
    l.belt(3, (1, 1), (2, 0), 20).unwrap();
    l.run(40 * 20);
    assert_eq!(l.count(2, "iron_ore"), 5);
    assert_eq!(l.loaded().limits(EntityId(2)), [(None, 0), (Some(ore), 5)]);
    // A wider limit wakes what waits on the belt.
    l.change(limit(Some(ore), Some(8)));
    l.run(40 * 20);
    assert_eq!(l.count(2, "iron_ore"), 8);
    l.change(limit(Some(ore), Some(2)));
    assert_eq!(l.count(2, "iron_ore"), 8, "what is in it stays");
    l.change(limit(None, None));
    l.put(2, "nail", 1).unwrap();
    assert_eq!(l.try_change(limit(Some(nail), None)), Err(Refusal::Invalid {}), "there is none");
    assert_eq!(
        l.try_change(SiteChange::SetStoreLimit { entity: EntityId(3), item: None, most: Some(1) }),
        Err(Refusal::NotPossibleHere {})
    );
}
