//! What the window of a machine says: why it stands still, how much of its time it works, and
//! what its power network gives and needs.

mod common;

use common::lab::Lab;
use common::{bytes, content};
use ff_api::*;
use ff_base::Reader;
use ff_factory::{Factory, Power, Seen, State};

const MINUTE: u32 = 1200;
const IT: EntityId = EntityId(1);

impl Lab {
    /// Hearth 1 makes iron bars with the power of `engine` 2, on shaft 3.
    fn hearth(engine: &str) -> Self {
        let mut l = Lab::new();
        l.machine(1, "hearth");
        l.recipe(1, "iron_bar").unwrap();
        l.machine(2, engine);
        l.shaft(3, (1, 2), (2, u8::from(engine == "horse_mill"))).unwrap();
        l
    }
    fn why(&self, e: u32) -> (State, Option<&str>) {
        let view = self.f.view(&self.c, EntityId(e)).unwrap();
        // The table for drawing says the same.
        self.f.look(&self.c, SiteId(0), [EntityId(e)], |_, seen| {
            let Seen::Machine(m) = seen else { panic!("no machine") };
            assert_eq!((m.state, m.about), (view.state, view.about));
        });
        (view.state, view.about.map(|i| self.c.item(i).unwrap().id.as_str()))
    }
    fn switch(&mut self, e: u32, on: bool) {
        self.change(SiteChange::SetSwitch { entity: EntityId(e), on });
    }
    fn power(&self, e: u32) -> [u64; 3] {
        let Power { supply, demand, most } = self.f.power(EntityId(e)).unwrap();
        [supply, demand, most]
    }
}

#[test]
fn it_works() {
    let mut l = Lab::hearth("water_wheel");
    l.put(1, "iron_ore", 30).unwrap();
    l.run(21);
    assert_eq!(l.why(1), (State::Runs, None));
    assert_eq!(l.why(2), (State::Runs, None));
}

#[test]
fn it_waits_for_a_named_product() {
    let mut l = Lab::hearth("water_wheel");
    // Two of the three it needs are not enough.
    l.put(1, "iron_ore", 2).unwrap();
    l.run(1);
    assert_eq!(l.why(1), (State::WaitsForInput, Some("iron_ore")));
    // Of two ingredients it names the one that isn't there.
    let mut l = Lab::new();
    l.machine(1, "joiner_bench");
    l.recipe(1, "cog_wheel").unwrap();
    l.machine(2, "water_wheel");
    let bench = l.c.machine(l.c.find_machine("joiner_bench").unwrap()).unwrap();
    let drive = bench.ports.iter().position(|p| p.kind == ff_content::PortKind::Shaft).unwrap();
    l.shaft(3, (1, drive as u8), (2, 0)).unwrap();
    l.run(1);
    let two = l.c.recipe(l.c.find_recipe("cog_wheel").unwrap()).unwrap().clone();
    let [first, second] = [0, 1].map(|i| l.c.item(two.inputs[i].0).unwrap().id.clone());
    assert_eq!(l.why(1), (State::WaitsForInput, Some(first.as_str())));
    l.put(1, &first, two.inputs[0].1).unwrap();
    assert_eq!(l.why(1), (State::WaitsForInput, Some(second.as_str())));
}

#[test]
fn it_is_full_of_a_named_product() {
    let mut l = Lab::hearth("water_wheel");
    while l.why(1).0 != State::OutputFull {
        let missing = 30 - l.count(1, "iron_ore").min(30);
        l.put(1, "iron_ore", missing).unwrap();
        l.run(100);
        assert!(l.count(1, "iron_bar") < 1000);
    }
    assert_eq!(l.why(1), (State::OutputFull, Some("iron_bar")));
    let bars = l.count(1, "iron_bar");
    l.take(1, "iron_bar", bars).unwrap();
    l.run(2);
    assert_eq!(l.why(1), (State::Runs, None));
}

#[test]
fn it_has_no_recipe() {
    let mut l = Lab::new();
    l.machine(1, "hearth");
    assert_eq!(l.why(1), (State::NoRecipe, None));
}

#[test]
fn it_is_switched_off() {
    let mut l = Lab::hearth("water_wheel");
    l.switch(1, false);
    l.switch(2, false);
    l.run(1);
    assert_eq!([1, 2].map(|e| l.why(e)), [(State::SwitchedOff, None); 2]);
}

#[test]
fn it_is_not_connected() {
    let mut l = Lab::hearth("water_wheel");
    l.run(1);
    l.change(SiteChange::Remove { entity: EntityId(3) });
    l.run(1);
    assert_eq!(l.why(1), (State::NotConnected, None));
    assert_eq!(l.f.power(IT), None);
    // On a shaft without a generator it is connected, but has no power.
    l.machine(4, "hearth");
    l.shaft(5, (1, 2), (4, 2)).unwrap();
    l.run(1);
    assert_eq!(l.why(1), (State::NoPower, None));
}

#[test]
fn it_has_too_little_power_and_then_the_pin_breaks() {
    let mut l = Lab::hearth("water_wheel");
    l.change(SiteChange::Online { team: TeamId(0), online: true });
    // Eight more: 45 kW from a wheel of 40.
    for i in 0..8 {
        l.machine(10 + i, "hearth");
        l.recipe(10 + i, "iron_bar").unwrap();
        l.put(10 + i, "iron_ore", 100).unwrap();
        let before = if i == 0 { 1 } else { 9 + i };
        l.shaft(30 + i, (before, 3), (10 + i, 2)).unwrap();
    }
    l.put(1, "iron_ore", 100).unwrap();
    l.run(40);
    assert_eq!(l.why(1), (State::Slowed, None));
    l.run(16 * 20);
    assert_eq!([1, 2, 17].map(|e| l.why(e)), [(State::PinBroken, None); 3]);
    // What it would take, for whoever puts the pin back.
    assert_eq!(l.power(2), [40_000, 45_000, 45_000]);
}

#[test]
fn a_generator_has_no_fuel() {
    let mut l = Lab::hearth("horse_mill");
    assert_eq!(l.why(2), (State::NoFuel, None));
    l.put(2, "barley", 1).unwrap();
    assert_eq!(l.why(2), (State::Rests, None));
}

/// It goes on one tier lower, so it is no reason to stand still.
#[test]
fn a_missing_key_part_is_no_reason() {
    let mut l = Lab::hearth("water_wheel");
    l.put(1, "iron_ore", 30).unwrap();
    l.change(SiteChange::Upgrade { entity: IT });
    l.run(21);
    assert!(l.f.view(&l.c, IT).unwrap().part_missing);
    assert_eq!(l.why(1), (State::Runs, None));
}

#[test]
fn a_network_says_what_it_gives_and_needs() {
    let mut l = Lab::hearth("water_wheel");
    l.machine(4, "horse_mill");
    l.machine(5, "hearth");
    l.shaft(6, (1, 3), (5, 2)).unwrap();
    l.shaft(7, (5, 3), (4, 1)).unwrap();
    // The horses have nothing to eat. Hearth 5 has no recipe, but could work.
    l.run(21);
    assert_eq!(l.power(1), [40_000, 0, 10_000]);
    l.put(4, "barley", 5).unwrap();
    l.put(1, "iron_ore", 30).unwrap();
    l.run(21);
    assert_eq!(l.power(1), [64_000, 5_000, 10_000]);
    // Half the speed takes 44% of the power: 2,200 W.
    l.change(SiteChange::SetSpeed { entity: IT, speed: 50 });
    assert_eq!([1, 2, 4, 5].map(|e| l.power(e)), [[64_000, 2_200, 7_200]; 4]);
    l.switch(2, false);
    l.switch(1, false);
    assert_eq!(l.power(1), [24_000, 0, 7_200]);
    // It counts what hangs together now, also before the next tick has weighed it.
    l.change(SiteChange::Remove { entity: EntityId(7) });
    assert_eq!(l.power(1), [0, 0, 7_200]);
}

/// Runs a hearth for four minutes, with ore for so many ticks of work every 1000 ticks, and
/// compares with looking every tick. Gives back all that it said after the first two minutes.
fn shares(work_ticks: u32) -> Vec<u8> {
    let mut l = Lab::hearth("water_wheel");
    let bars = l.c.recipe(l.c.find_recipe("iron_bar").unwrap()).unwrap().ticks;
    // The network has to be there first.
    l.run(1);
    let mut worked = vec![];
    let mut said = vec![];
    for tick in 0..4 * MINUTE {
        if tick % 1000 == 0 && work_ticks > 0 {
            l.put(1, "iron_ore", 3 * work_ticks / bars).unwrap();
            let bars = l.count(1, "iron_bar");
            if bars > 0 {
                l.take(1, "iron_bar", bars).unwrap();
            }
        }
        // The tick says what happens until the next one, so look before it.
        worked.push(l.why(1).0 == State::Runs && l.progress(1).is_some());
        l.run(1);
        let now = tick + 2; // with the one at the beginning
        let begin = (now / 200).saturating_sub(6) * 200;
        let recent = &worked[begin.saturating_sub(1) as usize..];
        let share = l.f.worked(IT).unwrap();
        // The first tick isn't in the list, but in what the hearth counts.
        let all = now - begin;
        assert_eq!(u32::from(share), recent.iter().filter(|w| **w).count() as u32 * 100 / all, "tick {tick}");
        if tick > 2 * MINUTE {
            said.push(share);
        }
    }
    said
}

#[test]
fn the_share_of_time_is_that_of_looking_every_tick() {
    assert!(shares(0).iter().all(|s| *s == 0));
    assert!(shares(1200).iter().all(|s| *s == 100));
    // Bursts of 25 seconds in 50: the minute sees more or less of them.
    let half = shares(480);
    let mean = half.iter().map(|s| u32::from(*s)).sum::<u32>() / half.len() as u32;
    assert!((44..=52).contains(&mean) && half.iter().all(|s| (30..=70).contains(s)), "{mean}: {half:?}");
}

/// With too little power it works slowly, but all the time; behind a broken pin it stands.
#[test]
fn only_standing_still_counts_as_not_working() {
    let mut l = Lab::hearth("water_wheel");
    l.run(1);
    assert_eq!((l.f.worked(EntityId(2)), l.f.worked(EntityId(9))), (None, None));
    l.put(1, "iron_ore", 100).unwrap();
    l.change(SiteChange::SetSpeed { entity: IT, speed: 20 });
    l.run(2 * MINUTE);
    assert_eq!(l.f.worked(IT), Some(100));
    l.switch(2, false);
    l.run(2 * MINUTE);
    assert_eq!((l.f.worked(IT), l.why(1).0), (Some(0), State::NoPower));
}

/// It is no part of what is saved and hashed, and starts anew.
#[test]
fn a_loaded_site_counts_from_the_beginning() {
    let c = content();
    let mut l = Lab::hearth("water_wheel");
    l.run(MINUTE);
    l.put(1, "iron_ore", 100).unwrap();
    l.run(MINUTE / 2);
    let saved = bytes(&l.f, 0);
    let mut g = Factory::new(&c, 1);
    g.read_site(&c, SiteId(0), &mut Reader::new(&saved)).unwrap();
    assert_eq!(g.worked(IT), None);
    for _ in 0..20 {
        g.tick(&c);
        l.run(1);
    }
    assert_eq!(g.worked(IT), Some(100));
    assert!(l.f.worked(IT).unwrap() < 60);
    assert_eq!(bytes(&g, 0), bytes(&l.f, 0));
}

/// Runs a survey of team 0 to its end, so many looks at a time, and says how many ticks it took.
fn overview(l: &Lab, looks: usize) -> (ff_factory::Overview, u32) {
    let mut survey = ff_factory::Survey::new(TeamId(0));
    (1..).find_map(|n| survey.go_on(&l.f, &l.c, looks, 8).map(|o| (o, n))).unwrap()
}

#[test]
fn an_overview_names_what_is_short_and_where_that_begins() {
    let mut l = Lab::hearth("horse_mill");
    l.put(1, "iron_ore", 30).unwrap();
    l.run(1300);
    let (all, _) = overview(&l, usize::MAX);
    assert_eq!((all.machines, all.working, all.stuck.len()), (2, 0, 1));
    // The hearth has no force because the mill has nothing to feed the horse.
    let root = &all.stuck[0];
    assert_eq!((root.at.entity, root.at.state, root.holds), (EntityId(2), State::NoFuel, 1));
    assert_eq!(root.beginning, ff_factory::Beginning::NobodyBrings);
    assert_eq!(all.short.len(), 1);
    assert_eq!((all.short[0].waiting, all.short[0].stored, all.short[0].root), (1, 0, EntityId(2)));

    // In small steps it says the same, and it takes several.
    let (again, steps) = overview(&l, 1);
    assert_eq!(again, all);
    assert!(steps > 2, "{steps}");
    // Another team has nothing here, and what is switched off on purpose is no trouble.
    let mut other = ff_factory::Survey::new(TeamId(1));
    assert_eq!(other.go_on(&l.f, &l.c, 1000, 8), Some(ff_factory::Overview::default()));
    l.switch(1, false);
    assert_eq!(overview(&l, usize::MAX).0.stuck[0].holds, 0);
}

/// An ore mine feeds a hearth over two belts with a junction between them, the first far slower than it could be.
#[test]
fn a_slow_belt_on_the_way_is_named() {
    let mut l = Lab::hearth("water_wheel");
    l.extractor(10, "mine_head_1", "iron_ore", 100).unwrap();
    l.machine(11, "water_wheel");
    l.shaft(12, (10, 2), (11, 0)).unwrap();
    l.junction(13, "splitter").unwrap();
    // The first belt carries one item in half a minute, the second is a usual one.
    let slow = 20 * 30;
    l.c.transports.iter_mut().filter(|t| t.id == "belt_1").for_each(|t| t.gap_ticks = slow);
    l.any_belt(14, (10, 0), (13, 0), slow, slow).unwrap();
    let kind = l.c.find_transport("belt_2").unwrap();
    let gap = l.c.transport(kind).unwrap().gap_ticks;
    let end = |e, port| PortRef { entity: EntityId(e), port };
    l.change(SiteChange::AddBelt { entity: EntityId(15), kind, from: end(13, 1), to: end(1, 0), travel: gap, gap });
    l.run(5 * 1200);
    let why = l.f.why(&l.c, IT, &mut Default::default()).unwrap();
    assert_eq!(why.beginning, ff_factory::Beginning::SlowPiece(EntityId(13)), "{why:?}");
}
