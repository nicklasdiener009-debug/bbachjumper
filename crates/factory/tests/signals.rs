//! Levers, watchers and signal gates: what they see, what they throw, and that nothing of it depends on an
//! order, on saving, or on who looks.

mod common;

use common::lab::Lab;
use common::{bytes, content, with_wide_tanks, Maker};
use ff_api::*;
use ff_base::{Reader, Rng};
use ff_factory::{Factory, State};
use std::collections::{BTreeMap, BTreeSet};

/// Longer than one step of the signals.
const STEP: u32 = 5;

impl Lab {
    fn wire(&mut self, from: u32, to: u32) -> Result<(), Refusal> {
        self.try_change(SiteChange::Wire { from: EntityId(from), to: EntityId(to), on: true }).map(|_| ())
    }
    fn cut(&mut self, from: u32, to: u32) -> Result<(), Refusal> {
        self.try_change(SiteChange::Wire { from: EntityId(from), to: EntityId(to), on: false }).map(|_| ())
    }
    fn signal(&mut self, e: u32, signal: Signal) -> Result<(), Refusal> {
        self.try_change(SiteChange::SetSignal { entity: EntityId(e), signal }).map(|_| ())
    }
    fn throw(&mut self, e: u32, on: bool) {
        self.change(SiteChange::SetSwitch { entity: EntityId(e), on });
    }
    fn on(&self, e: u32) -> bool {
        self.f.signals(EntityId(e)).unwrap().on
    }
    /// Hearth 1 on wheel 2.
    fn hearth() -> Self {
        let mut l = Lab::new();
        l.machine(1, "hearth");
        l.recipe(1, "iron_bar").unwrap();
        l.machine(2, "water_wheel");
        l.shaft(3, (1, 2), (2, 0)).unwrap();
        l
    }
}

#[test]
fn a_lever_works_the_switch_of_what_hangs_on_it() {
    let mut l = Lab::hearth();
    l.put(1, "iron_ore", 30).unwrap();
    l.junction(10, "signal_lever").unwrap();
    l.wire(10, 1).unwrap();
    l.run(20);
    assert!(l.on(10) && l.on(1), "a new lever is on, so nothing stops when it is tied");
    l.throw(10, false);
    l.run(STEP);
    assert_eq!(l.f.view(&l.c, EntityId(1)).unwrap().state, State::SwitchedOff);
    let before = l.progress(1);
    l.run(100);
    assert_eq!(l.progress(1), before);
    // By hand it goes on only until the signal comes again.
    l.throw(1, true);
    l.run(STEP);
    assert!(!l.on(1));
    // Cut loose it stays as it is, and is its own master again.
    l.cut(10, 1).unwrap();
    l.run(20);
    assert!(!l.on(1));
    l.throw(1, true);
    l.run(20);
    assert!(l.on(1));
}

/// The case it is made for: the hearth rests while the chest is full, and works again when there is room.
#[test]
fn a_full_store_stops_the_machine_that_fills_it() {
    let mut l = Lab::hearth();
    l.machine(4, "chest");
    l.junction(10, "signal_sensor").unwrap();
    l.junction(11, "signal_gate").unwrap();
    l.signal(11, Signal::Neither {}).unwrap();
    l.wire(4, 10).unwrap();
    l.wire(10, 11).unwrap();
    l.wire(11, 1).unwrap();
    l.put(1, "iron_ore", 30).unwrap();
    l.run(3 * STEP);
    assert!(!l.on(10) && l.on(11) && l.on(1));
    let room = l.f.room(&l.c, EntityId(4), l.item("plank")).unwrap();
    // One place is still free.
    let stack = l.c.item(l.item("plank")).unwrap().stack;
    l.put(4, "plank", room - stack).unwrap();
    l.run(3 * STEP);
    assert!(l.on(1));
    l.put(4, "plank", 1).unwrap();
    l.run(3 * STEP);
    assert!(l.on(10) && !l.on(11) && !l.on(1), "the last place is in use");
    l.take(4, "plank", 1).unwrap();
    l.run(3 * STEP);
    assert!(l.on(1));
}

#[test]
fn watchers_see_what_is_there() {
    let mut l = Lab::hearth();
    l.machine(4, "chest");
    l.machine(5, "chest");
    l.belt(6, (4, 1), (5, 0), 10).unwrap();
    for (e, of, signal) in [
        (10, 4, Signal::Empty {}),
        (11, 4, Signal::Carries { item: Some(l.item("plank")) }),
        (12, 6, Signal::Carries { item: Some(l.item("plank")) }),
        (13, 6, Signal::Carries { item: None }),
        (14, 6, Signal::Empty {}),
        (15, 1, Signal::Empty {}),
        (16, 1, Signal::Works {}),
        (17, 2, Signal::Works {}),
    ] {
        l.junction(e, "signal_sensor").unwrap();
        l.wire(of, e).unwrap();
        l.signal(e, signal).unwrap();
    }
    let all = |l: &Lab| (10..18).map(|e| l.on(e)).collect::<Vec<_>>();
    l.run(2 * STEP);
    assert_eq!(all(&l), [true, false, false, false, true, true, false, true]);
    l.put(1, "iron_ore", 30).unwrap();
    l.put(4, "nail", 5).unwrap();
    l.run(2 * STEP);
    // Nails: something is on the belt, but no plank.
    assert_eq!(all(&l)[2..], [false, true, false, false, true, true]);
    l.put(4, "plank", 60).unwrap();
    l.run(STEP);
    assert!(l.on(11));
    // The nails go first.
    l.run(6 * l.gap());
    assert!(l.on(12));
}

/// A belt that is only busy is not full; one that stands is, as soon as it is backed up to its start.
#[test]
fn a_belt_is_full_when_it_stands() {
    let mut l = Lab::new();
    l.machine(4, "chest");
    l.machine(5, "chest");
    l.belt(6, (4, 1), (5, 0), 4).unwrap();
    l.junction(10, "signal_sensor").unwrap();
    l.wire(6, 10).unwrap();
    l.put(4, "nail", 50).unwrap();
    for _ in 0..300 {
        l.run(1);
        assert!(!l.on(10));
    }
    let room = l.f.room(&l.c, EntityId(5), l.item("plank")).unwrap();
    l.put(5, "plank", room).unwrap();
    let nails = l.f.room(&l.c, EntityId(5), l.item("nail")).unwrap();
    if nails > 0 {
        l.put(5, "nail", nails).unwrap();
    }
    l.put(4, "nail", 50).unwrap();
    l.run(20 * l.gap());
    assert!(l.on(10));
}

#[test]
fn gates_say_what_their_table_says() {
    let mut l = Lab::new();
    for e in 1..=3 {
        l.junction(e, "signal_lever").unwrap();
    }
    for (e, signal) in [(10, None), (11, Some(Signal::Any {})), (12, Some(Signal::Neither {}))] {
        l.junction(e, "signal_gate").unwrap();
        signal.into_iter().for_each(|s| l.signal(e, s).unwrap());
        l.run(STEP);
        assert!(!l.on(e), "without an input it says nothing");
        (1..=3).for_each(|from| l.wire(from, e).unwrap());
    }
    for bits in 0..8u32 {
        (1..=3).for_each(|e| l.throw(e, bits >> (e - 1) & 1 == 1));
        l.run(STEP);
        assert_eq!([l.on(10), l.on(11), l.on(12)], [bits == 7, bits != 0, bits == 0], "{bits:03b}");
    }
    // Takes all three from the last one: it is off again, whatever none of them would say.
    (1..=3).for_each(|e| l.throw(e, false));
    l.run(STEP);
    assert!(l.on(12));
    (1..=3).for_each(|from| l.cut(from, 12).unwrap());
    l.run(STEP);
    assert!(!l.on(12));
}

#[test]
fn a_circle_blinks_and_never_hangs() {
    let mut l = Lab::new();
    l.junction(1, "signal_gate").unwrap();
    l.junction(2, "signal_gate").unwrap();
    l.signal(1, Signal::Neither {}).unwrap();
    l.wire(1, 2).unwrap();
    l.wire(2, 1).unwrap();
    let mut seen = vec![];
    for _ in 0..8 {
        l.run(STEP);
        seen.push(l.on(1));
    }
    assert_eq!(seen, [true, true, false, false, true, true, false, false]);
}

#[test]
fn a_clutch_with_a_rank_is_only_opened() {
    let mut l = Lab::new();
    l.junction(1, "clutch").unwrap();
    l.junction(2, "signal_lever").unwrap();
    l.wire(2, 1).unwrap();
    for (rank, closes) in [(0, true), (2, false)] {
        if rank > 0 {
            l.change(SiteChange::SetRank { entity: EntityId(1), rank });
        }
        l.throw(2, false);
        l.run(STEP);
        assert!(!l.on(1));
        l.throw(2, true);
        l.run(STEP);
        assert_eq!(l.on(1), closes);
    }
}

#[test]
fn what_makes_no_sense_is_refused() {
    let mut l = Lab::hearth();
    l.machine(4, "chest");
    l.machine(5, "chest");
    l.belt(6, (4, 1), (5, 0), 4).unwrap();
    l.junction(7, "splitter").unwrap();
    l.junction(8, "pipe_cross").unwrap();
    for (e, name) in [(10, "signal_lever"), (11, "signal_sensor"), (12, "signal_gate")] {
        l.junction(e, name).unwrap();
    }
    let not_here = Err(Refusal::NotPossibleHere {});
    // From, to: a chest has no switch, a lever takes nothing, and a shaft can't be watched.
    for (from, to) in [(10, 4), (4, 10), (4, 1), (4, 12), (10, 11), (3, 11), (7, 11), (8, 11), (10, 7), (10, 6)] {
        assert_eq!(l.wire(from, to), not_here, "{from} to {to}");
    }
    assert_eq!(l.wire(12, 12), Err(Refusal::Invalid {}));
    assert_eq!(l.wire(99, 12), Err(Refusal::NoSuchThing {}));
    assert_eq!(l.wire(10, 99), Err(Refusal::NoSuchThing {}));
    assert_eq!(l.cut(10, 12), Err(Refusal::Invalid {}));
    l.wire(10, 12).unwrap();
    assert_eq!(l.wire(10, 12), Err(Refusal::Invalid {}));
    assert_eq!(l.signal(10, Signal::Full {}), not_here);
    assert_eq!(l.signal(11, Signal::All {}), not_here);
    assert_eq!(l.signal(12, Signal::Full {}), not_here);
    assert_eq!(l.signal(11, Signal::Full {}), Err(Refusal::Invalid {}));
    let unknown = Signal::Carries { item: Some(ff_content::ItemId(u16::MAX)) };
    assert_eq!(l.signal(11, unknown), Err(Refusal::NoSuchThing {}));
    assert!(l.try_change(SiteChange::SetSwitch { entity: EntityId(12), on: true }).is_err());
    // Another team's.
    let kind = l.c.find_transport("signal_lever").unwrap();
    l.change(SiteChange::AddJunction { entity: EntityId(20), kind, team: TeamId(1) });
    assert_eq!(l.wire(20, 1), Err(Refusal::NotYours {}));
    // No more than so many together.
    for e in 30..30 + MOST_INPUTS as u32 {
        l.junction(e, "signal_lever").unwrap();
        l.wire(e, 1).unwrap();
    }
    assert_eq!(l.wire(10, 1), Err(Refusal::NoRoom {}));
}

#[test]
fn ropes_go_with_what_they_hang_on() {
    let mut l = Lab::hearth();
    l.machine(4, "chest");
    l.machine(5, "chest");
    l.belt(6, (4, 1), (5, 0), 30).unwrap();
    l.junction(10, "signal_sensor").unwrap();
    l.junction(11, "signal_lever").unwrap();
    l.wire(4, 10).unwrap();
    // It watches one thing: the new one takes the place of the old.
    l.wire(6, 10).unwrap();
    let watched = |l: &Lab| l.f.signals(EntityId(10)).unwrap().inputs;
    assert_eq!(watched(&l), [EntityId(6)]);
    // A better belt, and one that is cut in two, is watched on.
    let (kind, gap) = (l.c.find_transport("belt_2").unwrap(), 12);
    let travel = 30 * gap;
    l.change(SiteChange::Relay { entity: EntityId(6), new: EntityId(7), kind, travel, gap });
    assert_eq!(watched(&l), [EntityId(7)]);
    l.change(SiteChange::Split {
        entity: EntityId(7),
        junction: EntityId(20),
        kind: l.c.find_transport("splitter").unwrap(),
        inlet: 0,
        outlet: 2,
        first: EntityId(21),
        second: EntityId(22),
        travel_first: travel / 2,
        travel_second: travel / 2,
    });
    assert_eq!(watched(&l), [EntityId(22)]);
    l.signal(10, Signal::Empty {}).unwrap();
    l.wire(10, 1).unwrap();
    l.wire(11, 1).unwrap();
    l.run(2 * STEP);
    assert!(l.on(1) && l.on(10));
    l.change(SiteChange::Remove { entity: EntityId(22) });
    assert!(watched(&l).is_empty() && !l.on(10));
    l.change(SiteChange::Remove { entity: EntityId(10) });
    assert_eq!(l.f.signals(EntityId(1)).unwrap().inputs, [EntityId(11)]);
    l.change(SiteChange::Remove { entity: EntityId(11) });
    assert!(l.f.signals(EntityId(1)).unwrap().inputs.is_empty());
    // Nothing of them is left in the bytes.
    let before = bytes(&l.f, 0);
    l.junction(30, "signal_lever").unwrap();
    l.wire(30, 1).unwrap();
    assert!(bytes(&l.f, 0) != before);
    l.change(SiteChange::Remove { entity: EntityId(30) });
    assert!(bytes(&l.f, 0) == before);
}

/// Random ropes over random factories: one that never stops, one that is saved and loaded all the time, and one
/// that mirrors them say the same in every byte. And every gate and switch is what a plain look at its inputs says.
#[test]
fn random_ropes_survive_everything() {
    let c = with_wide_tanks();
    let (mut threw, mut blinks) = (0, 0);
    for seed in 0..12 {
        let mut f = Factory::new(&c, 1);
        let mut maker = Maker::new(&c, seed, 0);
        maker.build(&mut f, 30, &mut |_, _| {});
        let mut rng = Rng::new(seed, "ropes");
        let mut things: Vec<EntityId> = maker.lines().to_vec();
        let mut devices = vec![];
        let site = SiteId(0);
        for i in 0..24u32 {
            let entity = EntityId(5_000_000 + i);
            let name = ["signal_lever", "signal_sensor", "signal_gate"][i as usize % 3];
            let change = SiteChange::AddJunction { entity, kind: c.find_transport(name).unwrap(), team: TeamId(1) };
            f.change(&c, site, &change).unwrap();
            devices.push(entity);
        }
        things.extend((0..4000).map(EntityId).filter(|e| f.view(&c, *e).is_some()));
        let (mut never, mut often) = (f.clone(), f);
        for tick in 1..=2000u32 {
            let before: BTreeMap<EntityId, bool> =
                devices.iter().map(|d| (*d, never.signals(*d).unwrap().on)).collect();
            never.tick(&c);
            often.tick(&c);
            if tick % STEP == 0 {
                for d in &devices {
                    let s = never.signals(*d).unwrap();
                    blinks += u32::from(s.on != before[d]);
                    let says: BTreeSet<bool> = s.inputs.iter().filter_map(|i| before.get(i).copied()).collect();
                    let want = match s.signal {
                        Some(Signal::All {}) => !says.is_empty() && !says.contains(&false),
                        Some(Signal::Any {}) => says.contains(&true),
                        Some(Signal::Neither {}) => !says.is_empty() && !says.contains(&true),
                        _ => continue,
                    };
                    assert_eq!(s.on, want, "seed {seed}, tick {tick}, {d:?}");
                }
                for t in &things {
                    let Some(s) = never.signals(*t).filter(|s| !s.inputs.is_empty()) else { continue };
                    if s.inputs.iter().any(|i| !before[i]) {
                        assert!(!s.on, "seed {seed}, tick {tick}, {t:?}");
                        threw += 1;
                    }
                }
            }
            if rng.below(6) == 0 {
                let device = devices[rng.below(24) as usize];
                let other = if rng.below(2) == 0 {
                    devices[rng.below(24) as usize]
                } else {
                    things[rng.below(things.len() as u64) as usize]
                };
                let (from, to) = if rng.below(2) == 0 { (device, other) } else { (other, device) };
                let change = match rng.below(12) {
                    0 => SiteChange::Remove { entity: other },
                    1 | 2 => SiteChange::SetSwitch { entity: device, on: rng.below(2) == 0 },
                    3 => SiteChange::Wire { from, to, on: false },
                    4 => SiteChange::SetSignal {
                        entity: device,
                        signal: [
                            Signal::Full {},
                            Signal::Empty {},
                            Signal::Works {},
                            Signal::Carries { item: None },
                            Signal::Any {},
                            Signal::Neither {},
                            Signal::All {},
                        ][rng.below(7) as usize],
                    },
                    _ => SiteChange::Wire { from, to, on: true },
                };
                if devices.contains(&other) && matches!(change, SiteChange::Remove { .. }) {
                    continue;
                }
                let result = never.change(&c, site, &change);
                assert_eq!(often.change(&c, site, &change), result, "{change:?}");
            }
            if rng.below(30) == 0 {
                let saved = bytes(&often, 0);
                often = Factory::new(&c, 1);
                often.read_site(&c, site, &mut Reader::new(&saved)).unwrap();
                assert!(bytes(&often, 0) == saved, "seed {seed}, tick {tick}");
            }
            assert!(bytes(&never, 0) == bytes(&often, 0), "seed {seed}, tick {tick}");
        }
    }
    assert!(threw > 100 && blinks > 100, "{threw} {blinks}");
}

/// Four thousand watchers, gates and switched machines on one site:
/// cargo test -p ff-factory --release --test signals -- --ignored --nocapture
#[test]
#[ignore = "a measurement, for release mode"]
fn thousands_of_signals() {
    let c = content();
    for ropes in [false, true] {
        let mut l = Lab { f: Factory::new(&c, 1), c: content() };
        for i in 0..4000 {
            let e = 10 * i;
            l.machine(e + 1, "hearth");
            l.machine(e + 2, "chest");
            l.junction(e + 3, "signal_sensor").unwrap();
            l.junction(e + 4, "signal_gate").unwrap();
            l.signal(e + 4, Signal::Neither {}).unwrap();
            if ropes {
                l.wire(e + 2, e + 3).unwrap();
                l.wire(e + 3, e + 4).unwrap();
                l.wire(e + 4, e + 1).unwrap();
            }
        }
        l.run(100);
        let mut times: Vec<f64> = (0..1000)
            .map(|_| {
                let t = std::time::Instant::now();
                l.run(1);
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        let average = times.iter().sum::<f64>() / 1000.0;
        println!("ropes {ropes}: a tick takes {average:.3} ms, 99 of 100 under {:.3} ms", times[989]);
    }
}

/// Both lists at the end of a site, the water of wheels and then the ropes, and each of them without the other.
#[test]
fn ropes_are_saved_behind_the_water_of_wheels() {
    for (water, rope) in [(100, true), (50, false), (50, true)] {
        let mut l = Lab::hearth();
        l.junction(10, "signal_lever").unwrap();
        if water != 100 {
            l.change(SiteChange::Flow { entity: EntityId(2), percent: water });
        }
        if rope {
            l.wire(10, 1).unwrap();
            l.throw(10, false);
        }
        let saved = bytes(&l.f, 0);
        let mut again = Factory::new(&l.c, 1);
        again.read_site(&l.c, SiteId(0), &mut Reader::new(&saved)).unwrap();
        assert!(bytes(&again, 0) == saved);
        (0..STEP).for_each(|_| again.tick(&l.c));
        assert_eq!(again.signals(EntityId(1)).unwrap().on, !rope);
    }
}
