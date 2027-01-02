//! What a shaft network says of itself, and what a shaft would do before it is laid.

mod common;
use common::lab::Lab;
use ff_api::{EntityId, PortRef, SiteChange, TeamId};
use ff_content::PortKind;
use ff_factory::{Network, Slip, Strength};

fn shaft_at(l: &Lab, e: u32, machine: &str, nth: usize) -> (u32, u8) {
    let ports = &l.c.machine(l.c.find_machine(machine).unwrap()).unwrap().ports;
    let mut shafts = (0..).zip(ports).filter(|(_, p)| p.kind == PortKind::Shaft);
    (e, shafts.nth(nth).unwrap().0)
}

fn net(l: &Lab, e: u32) -> Network {
    l.f.network(&l.c, EntityId(e)).unwrap()
}

/// An engine 1 and hearths from 2 on in a row, each at work.
fn row(hearths: u32) -> Lab {
    let mut l = Lab::new();
    l.machine(1, "wood_engine");
    l.put(1, "oak_log", 20).unwrap();
    for h in 2..2 + hearths {
        l.machine(h, "hearth");
        l.recipe(h, "iron_bar").unwrap();
        l.put(h, "iron_ore", 100).unwrap();
        let from = if h == 2 { shaft_at(&l, 1, "wood_engine", 0) } else { shaft_at(&l, h - 1, "hearth", 1) };
        let to = shaft_at(&l, h, "hearth", 0);
        l.shaft(100 + h, from, to).unwrap();
    }
    l
}

#[test]
fn the_fuel_lasts_as_long_as_it_says() {
    let mut l = row(2);
    l.run(41);
    let n = net(&l, 3);
    assert_eq!((n.made, n.asked, n.most, n.strength), (15_000, 10_000, 10_000, Strength::Enough));
    assert_eq!((n.drives.len(), n.loads.len(), n.newest), (1, 2, Some(EntityId(3))));
    // Two thirds of its force, in steps of a twentieth: 70 percent. 20 logs of 8 seconds.
    assert_eq!(n.drives[0].fire_pct, 70);
    let says = n.fuel_s.unwrap();
    assert!((225..=229).contains(&says), "{says}");
    for h in [2, 3] {
        l.put(h, "iron_ore", 50).unwrap_or_default();
    }
    let mut lasted = 0;
    while net(&l, 1).strength != Strength::Still {
        l.run(20);
        lasted += 1;
        for h in [2, 3] {
            let _ = l.put(h, "iron_ore", 3);
            let n = l.count(h, "iron_bar");
            if n > 0 {
                l.take(h, "iron_bar", n).unwrap();
            }
        }
        assert!(lasted < 400);
    }
    assert!(u64::abs_diff(lasted, says) <= 2, "{lasted} seconds, it said {says}");
}

#[test]
fn a_shaft_is_judged_before_it_is_laid() {
    let mut l = row(2);
    l.change(SiteChange::Online { team: TeamId(0), online: true });
    for h in [10, 11] {
        l.machine(h, "hearth");
        l.recipe(h, "iron_bar").unwrap();
        l.put(h, "iron_ore", 100).unwrap();
    }
    let (from, to) = (shaft_at(&l, 10, "hearth", 1), shaft_at(&l, 11, "hearth", 0));
    l.shaft(110, from, to).unwrap();
    l.run(41);
    let ask = |l: &Lab, a, b| l.f.if_joined(&l.c, EntityId(a), EntityId(b));
    assert!(ask(&l, 1, 3).is_none(), "they hang together already");
    // The ore lies ready in the other row, so all four ask for 20 of 15 kW at once.
    let joined = ask(&l, 3, 10).unwrap();
    assert_eq!((joined.strength, joined.breaks_in_s), (Strength::Short, Some(16)));
    assert_eq!((joined.power.supply, joined.power.most), (15_000, 20_000));
    let (from, to) = (shaft_at(&l, 3, "hearth", 1), shaft_at(&l, 10, "hearth", 0));
    l.shaft(111, from, to).unwrap();
    l.run(41);
    let n = net(&l, 1);
    assert_eq!((n.strength, n.asked, n.newest), (Strength::Short, 20_000, Some(EntityId(11))));
    assert_eq!((n.strained_s, n.breaks_after_s), (2, 15));
    l.run(20 * 16);
    assert_eq!(net(&l, 1).strength, Strength::Broken);
}

/// Three hearths in a row behind one shaft ask for 15 kW of an engine that has them, and the first shaft carries 12.
#[test]
fn a_shaft_that_carries_too_much_slows_all_and_breaks_nothing() {
    let mut l = row(3);
    l.change(SiteChange::Online { team: TeamId(0), online: true });
    l.run(41);
    assert_eq!((net(&l, 1).strength, net(&l, 1).slip), (Strength::Enough, None));
    l.c.transports.iter_mut().filter(|t| t.id == "shaft_1").for_each(|t| t.max_power_w = 12_000);
    let (from, to) = (shaft_at(&l, 1, "wood_engine", 0), shaft_at(&l, 2, "hearth", 0));
    l.change(SiteChange::Remove { entity: EntityId(102) });
    l.shaft(102, from, to).unwrap();
    l.run(20 * 30);
    let n = net(&l, 1);
    let slip = Slip { shaft: EntityId(102), needs: 15_000, carries: 12_000, pct: 80 };
    assert_eq!((n.strength, n.slip, n.strained_s), (Strength::Slips, Some(slip), 0));
    // The engine burns only what gets through.
    assert_eq!((l.pct(3), n.drives[0].fire_pct), (80, 80));
    // A second engine at the far end brings its force there.
    l.machine(20, "wood_engine");
    l.put(20, "oak_log", 20).unwrap();
    let (from, to) = (shaft_at(&l, 4, "hearth", 1), shaft_at(&l, 20, "wood_engine", 0));
    l.shaft(120, from, to).unwrap();
    l.run(41);
    assert_eq!((net(&l, 1).slip, l.pct(3)), (None, 100));
}

/// A second way round carries its share, but the two together still have a limit.
#[test]
fn doubling_a_line_does_not_dodge_the_rating() {
    let mut l = row(0);
    l.junction(5, "gearbox_1").unwrap();
    // A strong shaft from the engine to a coupling, and from there a ring of weak ones through three hearths.
    let strong = l.c.find_transport("shaft_2").unwrap();
    let from = shaft_at(&l, 1, "wood_engine", 0);
    let port = |(e, port): (u32, u8)| PortRef { entity: EntityId(e), port };
    l.change(SiteChange::AddShaft { entity: EntityId(100), kind: strong, a: port(from), b: port((5, 0)) });
    l.c.transports.iter_mut().filter(|t| t.id == "shaft_1").for_each(|t| t.max_power_w = 6_000);
    for h in 2..5 {
        l.machine(h, "hearth");
        l.recipe(h, "iron_bar").unwrap();
        l.put(h, "iron_ore", 100).unwrap();
        let from = if h == 2 { (5, 1) } else { shaft_at(&l, h - 1, "hearth", 1) };
        let to = shaft_at(&l, h, "hearth", 0);
        l.shaft(100 + h, from, to).unwrap();
    }
    l.run(41);
    assert_eq!((net(&l, 1).slip.map(|s| s.needs), l.pct(3)), (Some(15_000), 40), "one way in: {:?}", net(&l, 1));
    // The second way in doubles what gets there, and it is still not enough.
    let from = shaft_at(&l, 4, "hearth", 1);
    l.shaft(120, from, (5, 2)).unwrap();
    l.run(41);
    let slip = net(&l, 1).slip.unwrap();
    assert_eq!((slip.needs, slip.carries, slip.pct, l.pct(3)), (15_000, 12_000, 80, 80), "{slip:?}");
}

/// What a flywheel holds came to it through its shaft: no more than the machines left room for.
#[test]
fn a_flywheel_takes_in_no_more_than_arrives() {
    let mut l = row(2);
    l.c.transports.iter_mut().filter(|t| t.id == "shaft_1").for_each(|t| t.max_power_w = 12_000);
    let (from, to) = (shaft_at(&l, 1, "wood_engine", 0), shaft_at(&l, 2, "hearth", 0));
    l.change(SiteChange::Remove { entity: EntityId(102) });
    l.shaft(102, from, to).unwrap();
    l.machine(20, "flywheel");
    let (from, to) = (shaft_at(&l, 3, "hearth", 1), shaft_at(&l, 20, "flywheel", 0));
    l.shaft(120, from, to).unwrap();
    l.run(41);
    let before = net(&l, 1).charge;
    l.run(20 * 5);
    // 12 kW through the first shaft, 10 of it used: 2 kW are left for the wheel.
    assert_eq!(net(&l, 1).charge - before, 10_000);
}

/// A flywheel holds the line over a short gap of its drive.
#[test]
fn a_flywheel_carries_the_line_through_a_short_gap() {
    let mut l = row(2);
    l.machine(20, "flywheel");
    let (from, to) = (shaft_at(&l, 3, "hearth", 1), shaft_at(&l, 20, "flywheel", 0));
    l.shaft(120, from, to).unwrap();
    l.run(20 * 20);
    assert_eq!(net(&l, 1).charge, 60_000);
    l.change(SiteChange::SetSwitch { entity: EntityId(1), on: false });
    l.run(20 * 5);
    assert_eq!(l.pct(2), 100);
    l.run(20 * 5);
    assert_eq!(l.pct(2), 0);
}

/// A pump has no rating of its own: the shaft to it carries what the shaft can.
#[test]
fn a_shaft_to_a_pump_doesnt_slip() {
    let mut l = row(0);
    l.junction(2, "pump_1").unwrap();
    let ports = &l.c.transport(l.c.find_transport("pump_1").unwrap()).unwrap().ports;
    let port = ports.iter().position(|p| p.kind == PortKind::Shaft).unwrap() as u8;
    let from = shaft_at(&l, 1, "wood_engine", 0);
    l.shaft(102, from, (2, port)).unwrap();
    l.run(41);
    let n = net(&l, 1);
    assert_eq!((n.slip, l.f.network(&l.c, EntityId(2)).unwrap().strength), (None, Strength::Enough), "{n:?}");
}
