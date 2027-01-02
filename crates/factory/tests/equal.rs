//! The factory against the slow reference, with random changes in between.

mod common;

use common::{
    assert_busy, assert_conserved, bytes, content, fast, nonsense, rebalanced, slow::Slow, with_wide_tanks, Maker,
};
use ff_api::*;
use ff_base::{Reader, Rng};
use ff_content::*;
use ff_factory::{Factory, State};
use std::collections::BTreeSet;

#[derive(Default)]
struct Seen {
    made: BTreeSet<ff_content::ItemId>,
    pct: BTreeSet<u8>,
    burnt: u64,
    blocked: u64,
    changes: u64,
    full_belts: u64,
    looks: u64,
    states: BTreeSet<String>,
    /// How much of the last minute machines have worked.
    shares: BTreeSet<u8>,
    speeds: BTreeSet<u8>,
    /// The tier of machines at work, and whether the key part was missing.
    grades: BTreeSet<(u8, bool)>,
    refused: u64,
    parked: u64,
    old_runs: u64,
    /// Liquids that came through a pipe, and how often a tank held some.
    piped: BTreeSet<ff_content::ItemId>,
    tanks: u64,
    /// How often an engine ran that needs more than its fuel.
    needy: u64,
    /// How warm the ovens got, and how often a part had nothing to eat.
    warm: BTreeSet<u8>,
    hungry: u64,
}

/// The same change to both, which have to agree on whether it is allowed.
fn change_both(f: &mut Factory, s: &mut Slow, c: &Content, change: &SiteChange, when: &str) -> Option<Vec<Stack>> {
    let allowed = s.allows(change);
    match f.change(c, SiteId(0), change) {
        Ok(out) => {
            assert!(allowed, "{when}: only the slow one refuses {change:?}");
            assert_eq!(out, s.change(change), "{when}: {change:?}");
            Some(out)
        }
        Err(e) => {
            assert!(!allowed, "{when}: only the fast one refuses {change:?}: {e:?}");
            None
        }
    }
}

fn compare(f: &Factory, s: &Slow, m: &Maker, when: &str, seen: &mut Seen) {
    for e in s.entities() {
        let view = f.view(m.c, e);
        assert_eq!(view, s.view(e), "{e:?} {when}");
        assert_eq!(f.worked(e), s.worked(e), "{e:?} {when}");
        // The slow one takes long for this, so each time others are asked.
        seen.looks += 1;
        if seen.looks.is_multiple_of(13) {
            assert_eq!(f.power(e), s.power(e), "{e:?} {when}");
        }
        seen.shares.extend(f.worked(e));
        assert_eq!(f.contents(m.c, e), s.contents(e), "{e:?} {when}");
        let items = f.belt_items(e);
        assert_eq!(items, s.belt_items(e), "{e:?} {when}");
        seen.full_belts += u64::from(items.len() > 5);
        seen.piped.extend(f.pipe_view(e).filter(|p| p.litres > 0).and_then(|p| p.liquid));
        if let Some(v) = view {
            seen.pct.insert(v.power_pct);
            seen.speeds.insert(v.speed);
            seen.warm.extend(v.warm_pct);
            seen.hungry += u64::from(v.hungry.is_some());
            if v.progress.is_some() {
                seen.grades.insert((v.tier, v.part_missing));
            }
            seen.states.insert(format!("{:?}", v.state));
            let liquid = |i: &Stack| m.c.item(i.item).unwrap().form == Form::Liquid;
            seen.tanks += u64::from(v.state == State::Rests && v.inside.iter().any(liquid));
            seen.needy += u64::from(v.state == State::Runs && s.needs_more(e));
            seen.blocked += u64::from(v.progress == Some(1000));
        }
    }
    let flows: Vec<_> = f.flows().iter().collect();
    assert_eq!(flows, s.flows.iter().collect::<Vec<_>>(), "{when}");
}

#[test]
fn equals_the_slow_reference() {
    let c = fast(with_wide_tanks());
    let mut seen = Seen::default();
    let mut rng = Rng::new(3, "updates");
    let mut updates = [rebalanced(&c, &mut rng), rebalanced(&c, &mut rng)];
    // The second one slows down what is too fast now.
    updates[1].balance.insert("speed_pct_without_parts".into(), 120);
    // In game 0 the few machines are torn down before they have made much. The last one
    // has a sorter with two exits for what is too much.
    // Games 2, 4 and 16 build too little to tell anything, and 105 now makes a recipe with two liquids, which the
    // reference can't follow: changes of the content shuffled them.
    // 42 and 56 buy a second tier, which none of the others does since the content grew. 57 was added for a second tier
    // without its key part, which the others no longer reach since the content grew again.
    for seed in [1, 3].into_iter().chain(5..16).chain(17..21).chain([102, 26, 131, 42, 56, 57]) {
        let (mut f, mut s) = (Factory::new(&c, 1), Slow::new(&c));
        let mut m = Maker::new(&c, seed, 0);
        m.grid = true;
        m.build(&mut f, 22 + seed as usize % 16 * 3 + seed as usize % 2 * 20, &mut |change, _| {
            s.change(change);
        });
        for tick in 1..=4000 {
            // The game is updated twice, and then back to where it began.
            if tick % 1100 == 0 {
                m.c = updates.get(tick / 1100 - 1).unwrap_or(&c);
                let saved = bytes(&f, 0);
                f = Factory::new(m.c, 1);
                f.read_site(m.c, SiteId(0), &mut Reader::new(&saved)).unwrap();
                s.new_content(m.c);
                assert_conserved(&f, &format!("seed {seed}, after the update at tick {tick}"));
                let left = s.leftovers();
                (seen.parked, seen.old_runs) = (seen.parked + left.0, seen.old_runs + left.1);
                m.feed(&mut f, &mut |change, _| {
                    s.change(change);
                });
            }
            f.tick(m.c);
            s.tick();
            if tick % 7 == 0 || tick < 200 {
                compare(&f, &s, &m, &format!("seed {seed}, tick {tick}"), &mut seen);
            }
            // Quiet and busy times take turns, so that things also run their course.
            if tick % 1000 < 500 && m.rng.below(3) == 0 {
                // Often several in one tick.
                for _ in 0..1 + m.rng.below(4) {
                    let planned = if m.rng.below(4) > 0 { m.random(&f) } else { None };
                    let change = planned.unwrap_or_else(|| nonsense(&mut m.rng));
                    let when = format!("seed {seed}, tick {tick}");
                    if change_both(&mut f, &mut s, m.c, &change, &when).is_some() {
                        m.done(&change);
                        seen.changes += 1;
                    } else {
                        seen.refused += 1;
                    }
                }
            }
        }
        assert_conserved(&f, &format!("seed {seed}"));
        assert_busy(&f, 50);
        for (item, w) in f.flows() {
            seen.burnt += w.burnt;
            if w.made > 0 {
                seen.made.insert(*item);
            }
        }
    }
    // The comparison is worth nothing if little happened.
    println!(
        "{} items made, percents {:?}, {} burnt, {} blocked, {} changes, {} belts with over 5 items, \
         {} refused, {} parked, {} runs with old amounts, {} liquids through pipes, {} tanks, {} engines with water, {} warmths, {} hungry",
        seen.made.len(),
        seen.pct,
        seen.burnt,
        seen.blocked,
        seen.changes,
        seen.full_belts,
        seen.refused,
        seen.parked,
        seen.old_runs,
        seen.piped.len(),
        seen.tanks,
        seen.needy,
        seen.warm.len(),
        seen.hungry
    );
    assert!(seen.warm.len() > 10 && seen.hungry > 100);
    assert!(seen.piped.len() >= 4 && seen.tanks > 1000 && seen.needy > 100);
    assert!(seen.made.len() > 15 && seen.pct.len() > 5 && seen.burnt > 50 && seen.changes > 1000);
    assert!(seen.blocked > 100 && seen.full_belts > 1000);
    assert!(seen.shares.len() > 50 && seen.shares.contains(&0) && seen.shares.contains(&100), "{:?}", seen.shares);
    assert_eq!(seen.states.len(), 12, "{:?}", seen.states);
    assert!(seen.speeds.len() > 12, "{:?}", seen.speeds);
    assert!(seen.grades.len() > 4, "{:?}", seen.grades);
    assert!(seen.refused > 1000 && seen.parked > 100 && seen.old_runs > 5);
}

#[test]
fn taking_from_every_kind_of_thing() {
    let c = content();
    let find = |name: &str| c.find_machine(name).unwrap();
    let solid = |list: &Amounts| list.iter().all(|(i, _)| c.item(*i).unwrap().form == Form::Solid);
    let (mut taken, mut full, mut empty) = (vec![], vec![], vec![]);
    for (id, m) in c.machines.iter().enumerate() {
        let (mut f, mut s) = (Factory::new(&c, 1), Slow::new(&c));
        let (it, kind) = (EntityId(1), MachineId(id as u16));
        let deposits = m.extracts.iter().map(|r| Deposit { item: c.resource(*r).unwrap().item, purity_pct: 100 });
        let deposit = deposits.into_iter().find(|d| solid(&vec![(d.item, 1)]));
        if change_both(
            &mut f,
            &mut s,
            &c,
            &SiteChange::AddMachine { entity: it, kind, deposit, team: TeamId(0) },
            &m.id,
        )
        .is_none()
        {
            continue;
        }
        let change = |f: &mut Factory, s: &mut Slow, change| change_both(f, s, &c, &change, &m.id);
        // Three runs of its first recipe, or some fuel, or some planks.
        let recipe = c.recipes.iter().position(|r| r.machines.contains(&kind) && solid(&r.inputs) && solid(&r.outputs));
        let recipe = recipe.map(|r| RecipeId(r as u16));
        let mut goods = match m.kind {
            MachineKind::Crafter => {
                change(&mut f, &mut s, SiteChange::SetRecipe { entity: it, recipe });
                recipe.map_or(vec![], |r| c.recipe(r).unwrap().inputs.iter().map(|i| (i.0, 2 * i.1)).collect())
            }
            _ => m.fuels.iter().map(|f| (f.item, 2)).collect(),
        };
        goods.push((c.find_item("plank").unwrap(), 5));
        for (item, amount) in goods {
            change(&mut f, &mut s, SiteChange::Put { entity: it, item, amount });
        }
        change(
            &mut f,
            &mut s,
            SiteChange::AddMachine { entity: EntityId(2), kind: find("water_wheel"), deposit: None, team: TeamId(0) },
        );
        if let Some(p) = m.ports.iter().position(|p| p.kind == PortKind::Shaft) {
            let (a, b) = (PortRef { entity: EntityId(2), port: 0 }, PortRef { entity: it, port: p as u8 });
            let kind = c.find_transport("shaft_1").unwrap();
            change(&mut f, &mut s, SiteChange::AddShaft { entity: EntityId(3), kind, a, b }).unwrap();
        }
        // Until there is a product; then products, inputs and a run are inside.
        let ticks = recipe.map_or(100, |r| c.recipe(r).unwrap().ticks * 3 / 2);
        for _ in 0..ticks {
            f.tick(&c);
            s.tick();
        }
        let inside = f.view(&c, it).unwrap().inside;
        if inside.is_empty() { &mut empty } else { &mut full }.push(m.kind);
        for item in (0..c.items.len() as u16 + 1).map(ItemId) {
            let have = inside.iter().find(|i| i.item == item).map_or(0, |i| i.amount);
            for amount in [0, have + 1, u32::MAX, have.div_ceil(3), have - have.div_ceil(3), 1] {
                let out = change(&mut f, &mut s, SiteChange::Take { entity: it, item, amount });
                if let Some(out) = out {
                    assert_eq!(out, [Stack { item, amount }]);
                    taken.push(m.kind);
                }
            }
        }
        // Nobody takes out by hand what runs into a mine.
        let mut inside = f.view(&c, it).unwrap().inside;
        inside.retain(|i| m.floods.is_none_or(|f| f.item != i.item));
        assert_eq!(inside, [], "{}", m.id);
        assert_eq!(f.contents(&c, it), s.contents(it));
        assert_conserved(&f, &m.id);
    }
    for kind in [MachineKind::Extractor, MachineKind::Crafter, MachineKind::Generator, MachineKind::Storage] {
        assert!(full.contains(&kind) && taken.contains(&kind), "{kind:?}");
    }
    for kind in [MachineKind::PowerStorage, MachineKind::Special] {
        assert!(empty.contains(&kind) && !taken.contains(&kind), "{kind:?}");
    }
    // What is no machine.
    let (mut f, mut s) = (Factory::new(&c, 1), Slow::new(&c));
    let plank = c.find_item("plank").unwrap();
    let port = |e, port| PortRef { entity: EntityId(e), port };
    let belt = c.find_transport("belt_1").unwrap();
    let gap = c.transport(belt).unwrap().gap_ticks;
    let (chest, junction) = (find("chest"), |name| c.find_transport(name).unwrap());
    for change in [
        SiteChange::AddMachine { entity: EntityId(1), kind: chest, deposit: None, team: TeamId(0) },
        SiteChange::AddJunction { entity: EntityId(2), kind: junction("splitter"), team: TeamId(0) },
        SiteChange::AddJunction { entity: EntityId(3), kind: junction("gearbox_1"), team: TeamId(0) },
        SiteChange::AddJunction { entity: EntityId(4), kind: junction("gearbox_1"), team: TeamId(0) },
        SiteChange::AddBelt { entity: EntityId(5), kind: belt, from: port(1, 1), to: port(2, 0), travel: 5 * gap, gap },
        SiteChange::AddShaft { entity: EntityId(6), kind: junction("shaft_1"), a: port(3, 0), b: port(4, 0) },
        SiteChange::Put { entity: EntityId(1), item: plank, amount: 50 },
    ] {
        change_both(&mut f, &mut s, &c, &change, "no machine").unwrap();
    }
    for _ in 0..10 * gap {
        f.tick(&c);
        s.tick();
    }
    assert!(!f.belt_items(EntityId(5)).is_empty());
    for entity in [2, 3, 4, 6, 7].map(EntityId) {
        let take = SiteChange::Take { entity, item: plank, amount: 1 };
        assert_eq!(change_both(&mut f, &mut s, &c, &take, "no machine"), None);
    }
    // Goods come off a belt, those nearest its end first, and the rest moves up.
    let riding = f.belt_items(EntityId(5)).len() as u32;
    let take = |amount| SiteChange::Take { entity: EntityId(5), item: plank, amount };
    assert_eq!(change_both(&mut f, &mut s, &c, &take(riding + 1), "too many"), None);
    for amount in [1, riding / 2] {
        let out = change_both(&mut f, &mut s, &c, &take(amount), "off the belt").unwrap();
        assert_eq!(out, [Stack { item: plank, amount }]);
        assert_eq!(f.belt_items(EntityId(5)).len() as u32, riding - amount);
        for tick in 0..2 * gap {
            f.tick(&c);
            s.tick();
            assert_eq!(f.contents(&c, EntityId(5)), s.contents(EntityId(5)), "tick {tick}");
        }
    }
    assert_conserved(&f, "after goods were taken off a belt");
}

/// Belts and lifts that are laid again in another kind, with goods on them, while all of it
/// runs.
#[test]
fn relaid_belts_equal_the_slow_reference() {
    let c = fast(with_wide_tanks());
    let kinds: Vec<TransportId> = (0..c.transports.len() as u16)
        .map(TransportId)
        .filter(|t| matches!(c.transport(*t).unwrap().kind, TransportKind::Belt | TransportKind::Lift))
        .collect();
    let (mut seen, mut relaid, mut full) = (Seen::default(), 0, 0);
    for seed in [1].into_iter().chain(3..9) {
        let (mut f, mut s) = (Factory::new(&c, 1), Slow::new(&c));
        let mut m = Maker::new(&c, seed, 0);
        m.grid = true;
        m.build(&mut f, 30 + seed as usize * 5, &mut |change, _| {
            s.change(change);
        });
        let mut rng = Rng::new(seed, "relay");
        let mut belts = m.lines().to_vec();
        let mut next = 90_000;
        for tick in 1..=1500 {
            f.tick(&c);
            s.tick();
            if tick % 5 == 0 {
                let at = rng.below(belts.len() as u64) as usize;
                let kind = kinds[rng.below(kinds.len() as u64) as usize];
                let gap = c.transport(kind).unwrap().gap_ticks;
                let travel = gap + rng.below(400) as u32;
                next += 1;
                let change = SiteChange::Relay { entity: belts[at], new: EntityId(next), kind, travel, gap };
                let fast_one = f.change(&c, SiteId(0), &change);
                assert_eq!(fast_one.is_ok(), s.allows(&change), "seed {seed}, tick {tick}: {change:?}");
                if fast_one.is_ok() {
                    s.change(&change);
                    belts[at] = EntityId(next);
                    relaid += 1;
                    full += u32::from(f.belt_items(EntityId(next)).len() > 1);
                }
            }
            if tick % 3 == 0 {
                compare(&f, &s, &m, &format!("seed {seed}, tick {tick}"), &mut seen);
            }
        }
        assert_conserved(&f, &format!("seed {seed}"));
    }
    assert!(relaid > 300 && full > 50, "{relaid} {full}");
}

/// Shafts that hardly carry anything slip all the time, with switches, clutches and ways round that come and go.
#[test]
fn weak_shafts_equal_the_slow_reference() {
    let mut c = fast(with_wide_tanks());
    c.transports
        .iter_mut()
        .filter(|t| t.max_power_w > 0)
        .for_each(|t| t.max_power_w = t.max_power_w.min(3_000_000) / 50);
    let (mut seen, mut slips, mut looks) = (Seen::default(), BTreeSet::new(), 0);
    for seed in 200..212 {
        let (mut f, mut s) = (Factory::new(&c, 1), Slow::new(&c));
        let mut m = Maker::new(&c, seed, 0);
        m.grid = true;
        m.build(&mut f, 60, &mut |change, _| {
            s.change(change);
        });
        for tick in 1..=1000 {
            f.tick(&c);
            s.tick();
            if tick % 9 == 0 {
                compare(&f, &s, &m, &format!("seed {seed}, tick {tick}"), &mut seen);
                for e in s.entities() {
                    looks += 1;
                    slips.extend(f.network(&c, e).and_then(|n| n.slip).map(|s| s.pct));
                }
            }
            if m.rng.below(3) == 0 {
                if let Some(change) = m.random(&f) {
                    if change_both(&mut f, &mut s, &c, &change, &format!("seed {seed}, tick {tick}")).is_some() {
                        m.done(&change);
                    }
                }
            }
        }
    }
    println!("{looks} looks, slips {slips:?}");
    assert!(slips.len() > 5, "{slips:?}");
}

/// Mines of all kinds go over each other while they dig, with their belts and shafts on them.
#[test]
fn refitted_mines_equal_the_slow_reference() {
    let c = fast(with_wide_tanks());
    let diggers: Vec<MachineId> = (0..c.machines.len() as u16)
        .map(MachineId)
        .filter(|m| c.machine(*m).unwrap().kind == MachineKind::Extractor)
        .collect();
    let (mut seen, mut refitted) = (Seen::default(), 0);
    // Later games: new machines shuffle what the first ones build.
    for seed in 1..16 {
        let (mut f, mut s) = (Factory::new(&c, 1), Slow::new(&c));
        let mut m = Maker::new(&c, seed, 0);
        m.build(&mut f, 30 + seed as usize * 5, &mut |change, _| {
            s.change(change);
        });
        let mut rng = Rng::new(seed, "refit");
        let all = s.entities();
        let digging: Vec<EntityId> = all
            .into_iter()
            .filter(|e| diggers.iter().any(|d| s.allows(&SiteChange::Refit { entity: *e, kind: *d })))
            .collect();
        for tick in 1..=1500 {
            f.tick(&c);
            s.tick();
            if tick % 40 == 0 && !digging.is_empty() {
                let entity = digging[rng.below(digging.len() as u64) as usize];
                let kind = diggers[rng.below(diggers.len() as u64) as usize];
                let change = SiteChange::Refit { entity, kind };
                let fast_one = f.change(&c, SiteId(0), &change);
                assert_eq!(fast_one.is_ok(), s.allows(&change), "seed {seed}, tick {tick}: {change:?}");
                if let Ok(out) = fast_one {
                    assert_eq!(out, s.change(&change), "seed {seed}, tick {tick}");
                    refitted += 1;
                }
            }
            if tick % 3 == 0 {
                compare(&f, &s, &m, &format!("seed {seed}, tick {tick}"), &mut seen);
            }
        }
        assert_conserved(&f, &format!("seed {seed}"));
    }
    assert!(refitted > 50, "{refitted}");
}

/// Water works at many heights: intakes, mines that fill up, vats, cisterns, crosses and pumps,
/// while pipes, shafts and switches come and go and the site is saved and loaded.
#[test]
fn pumps_equal_the_slow_reference() {
    let mut c = fast(with_wide_tanks());
    // Everything runs, only pumps need force. Water is all there is, or a little oil.
    c.machines.iter_mut().for_each(|m| m.power_w = 0);
    // A wheel is too weak for the large pump.
    c.machines.iter_mut().filter(|m| m.id == "water_wheel").for_each(|m| m.generates_w = 6000);
    let machine = |name: &str| c.find_machine(name).unwrap();
    let line = |name: &str| c.find_transport(name).unwrap();
    let item = |name: &str| c.find_item(name).unwrap();
    let (mut seen, mut lifted, mut stuck, mut slowed, mut changed) = (Seen::default(), 0, 0, 0, 0);
    let (mut dug, mut poured, mut watered, mut fell) = (0, 0, 0, 0);
    // The later ones also lay the wider pipe. In them a way led through one pump twice, and
    // something waited behind a pump that had done all it could.
    for seed in (0..24).chain([33, 430, 505, 585]) {
        let (mut f, mut s) = (Factory::new(&c, 1), Slow::new(&c));
        let m = Maker::new(&c, seed, 0);
        let mut rng = Rng::new(seed, "pumps");
        let mut dams = Rng::new(seed, "dams");
        let (mut nodes, mut lines, mut wheels) = (vec![], vec![], vec![]);
        let mut next = 0;
        // Few and large bodies, or many small ones.
        let size = 12 + rng.below(25);
        let team = TeamId(1);
        change_both(&mut f, &mut s, &c, &SiteChange::Online { team, online: seed % 4 == 0 }, "start");
        for _ in 0..size {
            next += 1 + rng.below(3) as u32;
            let entity = EntityId(next);
            let floor = [0, 0, 0, 2000, 5000, 6000, 7000, 11_000, 14_000, 30_000][rng.below(10) as usize];
            let dig = |name: &str, what: &str| {
                let deposit = Some(Deposit { item: item(what), purity_pct: 100 });
                (SiteChange::AddMachine { entity, kind: machine(name), deposit, team }, machine(name))
            };
            let plain = |name: &str| {
                (SiteChange::AddMachine { entity, kind: machine(name), deposit: None, team }, machine(name))
            };
            let junction = |name: &str| (SiteChange::AddJunction { entity, kind: line(name), team }, line(name));
            let (change, ports) = match rng.below(16) {
                0..2 => dig("water_intake", "water"),
                2..4 => dig("deep_shaft", "iron_ore"),
                4 => dig(
                    if seed % 3 == 0 { "oil_well" } else { "water_intake" },
                    if seed % 3 == 0 { "rock_oil" } else { "water" },
                ),
                // A yard for trains has a tank, too, which they empty and fill below.
                5 if seed % 2 == 1 => plain("rail_station"),
                5..7 => plain("cistern"),
                7..9 => plain("boiling_vat"),
                9 => plain("coal_engine"),
                10 => {
                    let (change, kind) = junction("pipe_cross");
                    change_both(&mut f, &mut s, &c, &change, "start").unwrap();
                    nodes.push((entity, floor, c.transport(kind).unwrap().ports.clone()));
                    continue;
                }
                _ => {
                    let (change, kind) = junction(["pump_1", "pump_2"][rng.below(2) as usize]);
                    change_both(&mut f, &mut s, &c, &change, "start").unwrap();
                    nodes.push((entity, floor, c.transport(kind).unwrap().ports.clone()));
                    // Mostly a mill of its own, and some that several share.
                    next += 1;
                    let wheel = SiteChange::AddMachine {
                        entity: EntityId(next),
                        kind: machine("water_wheel"),
                        deposit: None,
                        team,
                    };
                    change_both(&mut f, &mut s, &c, &wheel, "start").unwrap();
                    wheels.push(EntityId(next));
                    let a = PortRef { entity: EntityId(next), port: 0 };
                    next += 1;
                    let shaft = SiteChange::AddShaft {
                        entity: EntityId(next),
                        kind: line("shaft_1"),
                        a,
                        b: PortRef { entity, port: 2 },
                    };
                    change_both(&mut f, &mut s, &c, &shaft, "start").unwrap();
                    lines.push(EntityId(next));
                    continue;
                }
            };
            change_both(&mut f, &mut s, &c, &change, "start").unwrap();
            nodes.push((entity, floor, c.machine(ports).unwrap().ports.clone()));
            if ports == machine("boiling_vat") {
                let recipe = c.find_recipe(["tannin", "paper_pulp"][rng.below(2) as usize]);
                change_both(&mut f, &mut s, &c, &SiteChange::SetRecipe { entity, recipe }, "start").unwrap();
                for (i, n) in &c.recipe(recipe.unwrap()).unwrap().inputs {
                    change_both(&mut f, &mut s, &c, &SiteChange::Put { entity, item: *i, amount: 8 * n }, "start");
                }
            }
            if ports == machine("coal_engine") {
                change_both(&mut f, &mut s, &c, &SiteChange::Put { entity, item: item("coal"), amount: 50 }, "start")
                    .unwrap();
            }
        }
        let pipe = |rng: &mut Rng, next: &mut u32| {
            let mut end = |flow: Flow| {
                let (entity, floor, ports) = &nodes[rng.below(nodes.len() as u64) as usize];
                let fits: Vec<usize> = (0..ports.len())
                    .filter(|i| ports[*i].kind == PortKind::Pipe && ports[*i].flow.fits(flow))
                    .collect();
                let port = *fits.get(rng.below(fits.len().max(1) as u64) as usize)?;
                Some((PortRef { entity: *entity, port: port as u8 }, floor + ports[port].pos.y))
            };
            let ((from, mut a), (to, mut b)) = (end(Flow::Out)?, end(Flow::In)?);
            if rng.below(60) == 0 {
                (a, b) = (i32::MAX, i32::MIN);
            }
            *next += 1;
            let kind = line(if seed < 24 { "pipe_1" } else { ["pipe_1", "pipe_2"][rng.below(2) as usize] });
            Some(SiteChange::AddPipe { entity: EntityId(*next), kind, from, to, heights: (a, b) })
        };
        let pumps: Vec<EntityId> = s.entities().into_iter().filter(|e| f.power(*e).is_some()).collect();
        for _ in 0..size * 8 {
            if let Some(change) = pipe(&mut rng, &mut next) {
                if change_both(&mut f, &mut s, &c, &change, "pipes").is_some() {
                    lines.push(EntityId(next));
                }
            }
        }
        for tick in 1..=1500 {
            let when = format!("seed {seed}, tick {tick}");
            if tick % 500 == 0 {
                let saved = bytes(&f, 0);
                f = Factory::new(&c, 1);
                f.read_site(&c, SiteId(0), &mut Reader::new(&saved)).unwrap();
                assert_eq!(bytes(&f, 0), saved, "{when}");
                s.new_content(&c);
            }
            f.tick(&c);
            s.tick();
            if tick % 20 == 0 || tick < 45 || tick % 500 > 480 {
                if tick % 500 >= 20 {
                    compare(&f, &s, &m, &when, &mut seen);
                }
                for e in &pumps {
                    let state = f.view(&c, *e).map(|v| v.state);
                    lifted += u32::from(state == Some(State::Runs));
                    slowed += u32::from(state == Some(State::Slowed));
                    stuck += u32::from(state == Some(State::OutputFull));
                }
            }
            if seed % 2 == 1 && rng.below(8) == 0 {
                let (entity, ..) = nodes[rng.below(nodes.len() as u64) as usize];
                let held = f.yard_tank(entity).and_then(|t| t.0);
                let pick = |rng: &mut Rng| item(["water", "water", "rock_oil", "plank"][rng.below(4) as usize]);
                let (item, there) = held.filter(|_| rng.below(5) > 0).unwrap_or_else(|| (pick(&mut rng), 40_000));
                let litres = rng.below(u64::from(there) + 2) as u32;
                let pour = SiteChange::Pour { entity, item, litres, out: rng.below(2) == 0 };
                poured += u32::from(change_both(&mut f, &mut s, &c, &pour, &when).is_some());
            }
            // Mill Dams take from the wheels, and help them.
            if seed % 2 == 0 && dams.below(60) == 0 && !wheels.is_empty() {
                let entity = wheels[dams.below(wheels.len() as u64) as usize];
                let percent = [0, 25, 70, 100, 145][dams.below(5) as usize];
                let flow = SiteChange::Flow { entity, percent };
                watered += u32::from(change_both(&mut f, &mut s, &c, &flow, &when).is_some());
            }
            // Something falls on a machine.
            if seed % 2 == 0 && dams.below(200) == 0 && !wheels.is_empty() {
                let entity = wheels[dams.below(wheels.len() as u64) as usize];
                fell += u32::from(change_both(&mut f, &mut s, &c, &SiteChange::BreakPin { entity }, &when).is_some());
            }
            if rng.below(25) == 0 {
                let change = match rng.below(7) {
                    6 => Some(nonsense(&mut rng)),
                    0..2 if !lines.is_empty() => {
                        Some(SiteChange::Remove { entity: lines[rng.below(lines.len() as u64) as usize] })
                    }
                    2 if !pumps.is_empty() => {
                        let entity = pumps[rng.below(pumps.len() as u64) as usize];
                        Some(SiteChange::SetSwitch { entity, on: rng.below(3) > 0 })
                    }
                    3 if pumps.len() > 3 => {
                        next += 1;
                        let mut end = |port| PortRef { entity: pumps[rng.below(pumps.len() as u64) as usize], port };
                        let (a, b) = (end(3), end(2));
                        Some(SiteChange::AddShaft { entity: EntityId(next), kind: line("shaft_1"), a, b })
                    }
                    _ => pipe(&mut rng, &mut next),
                };
                if let Some(change) = change {
                    if change_both(&mut f, &mut s, &c, &change, &when).is_some() {
                        changed += 1;
                        match change {
                            SiteChange::Remove { entity } => lines.retain(|l| *l != entity),
                            SiteChange::AddPipe { entity, .. } | SiteChange::AddShaft { entity, .. } => {
                                lines.push(entity)
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        dug += f.flows().get(&item("iron_ore")).map_or(0, |w| w.extracted);
        assert_conserved(&f, &format!("seed {seed}"));
    }
    println!("{lifted} pumps at work, {slowed} slowed, {stuck} with nobody who takes it, {changed} changes, {dug} dug");
    assert!(lifted > 1000 && stuck > 1000 && slowed > 1000 && changed > 300 && dug > 1000 && poured > 100, "{poured}");
    assert!(watered > 20, "{watered}");
    assert!(fell > 20, "{fell}");
}

/// Junctions go onto running belts.
#[test]
fn split_belts_equal_the_slow_reference() {
    let c = fast(with_wide_tanks());
    let junctions: Vec<TransportId> = (0..c.transports.len() as u16)
        .map(TransportId)
        .filter(|t| {
            use TransportKind::{Merger, Post, Sorter, Splitter};
            matches!(c.transport(*t).unwrap().kind, Splitter | Merger | Sorter | Post)
        })
        .collect();
    let (mut seen, mut split, mut full) = (Seen::default(), 0, 0);
    for seed in 1..9 {
        let (mut f, mut s) = (Factory::new(&c, 1), Slow::new(&c));
        let mut m = Maker::new(&c, seed, 0);
        m.build(&mut f, 30 + seed as usize * 5, &mut |change, _| {
            s.change(change);
        });
        let mut rng = Rng::new(seed, "split");
        let mut belts = m.lines().to_vec();
        let mut next = 90_000;
        for tick in 1..=1500 {
            f.tick(&c);
            s.tick();
            if tick % 40 == 0 {
                let at = rng.below(belts.len() as u64) as usize;
                let kind = junctions[rng.below(junctions.len() as u64) as usize];
                let t = c.transport(kind).unwrap();
                let port = |flow| t.ports.iter().position(|p| p.flow == flow).unwrap() as u8;
                let travel = |rng: &mut Rng| 40 + rng.below(100) as u32;
                let change = SiteChange::Split {
                    entity: belts[at],
                    junction: EntityId(next + 1),
                    kind,
                    inlet: port(Flow::In),
                    outlet: port(Flow::Out),
                    first: EntityId(next + 2),
                    second: EntityId(next + 3),
                    travel_first: travel(&mut rng),
                    travel_second: travel(&mut rng),
                };
                next += 3;
                let fast_one = f.change(&c, SiteId(0), &change);
                assert_eq!(fast_one.is_ok(), s.allows(&change), "seed {seed}, tick {tick}: {change:?}");
                if let Ok(out) = fast_one {
                    assert_eq!(out, s.change(&change), "seed {seed}, tick {tick}");
                    belts[at] = EntityId(next - 1);
                    belts.push(EntityId(next));
                    split += 1;
                    full += u32::from(!f.belt_items(EntityId(next)).is_empty());
                }
            }
            if tick % 3 == 0 {
                compare(&f, &s, &m, &format!("seed {seed}, tick {tick}"), &mut seen);
            }
        }
        assert_conserved(&f, &format!("seed {seed}"));
    }
    assert!(split > 50 && full > 10, "{split} {full}");
}

/// Beds and pens side by side through many field days and all seasons, with new crops, harvests taken out, some torn
/// down and saves read in between.
#[test]
fn beds_equal_the_slow_reference() {
    let mut c = content();
    c.balance.insert("field_day_seconds".into(), 45);
    c.balance.insert("season_minutes".into(), 5);
    let kinds = ["seed_field", "stock_pen"].map(|k| c.find_machine(k).unwrap());
    // Without water and drive, which other tests are for.
    let water = c.find_item("water").unwrap();
    for r in &mut c.recipes {
        r.inputs.retain(|i| i.0 != water);
        r.ticks = r.ticks.div_ceil(4);
    }
    kinds.iter().for_each(|k| c.machines[usize::from(k.0)].power_w = 0);
    let recipes: Vec<Vec<RecipeId>> = kinds
        .iter()
        .map(|k| {
            (0..c.recipes.len() as u16).map(RecipeId).filter(|r| c.recipe(*r).unwrap().machines.contains(k)).collect()
        })
        .collect();
    let compost = c.find_item("compost").unwrap();
    let (mut soils, mut learnt) = ([1000, 0], ff_factory::Line::default());
    for seed in 0..6 {
        let mut rng = Rng::new(seed, "beds");
        // Every other time without compost, which would keep the ground from ever getting poor.
        let sown: Vec<Vec<RecipeId>> = recipes
            .iter()
            .map(|list| {
                let bare =
                    |r: &&RecipeId| seed % 2 == 0 || c.recipe(**r).unwrap().inputs.iter().all(|i| i.0 != compost);
                list.iter().filter(bare).copied().collect()
            })
            .collect();
        let (mut f, mut s) = (Factory::new(&c, 1), Slow::new(&c));
        let team = TeamId(0);
        let mut standing: Vec<(EntityId, usize)> = vec![];
        let mut next = 0;
        for tick in 0..30_000u32 {
            if standing.len() < 7 && tick % 50 == 0 {
                next += 1;
                let (entity, kind) = (EntityId(next), usize::from(rng.below(4) == 0));
                let add = SiteChange::AddMachine { entity, kind: kinds[kind], deposit: None, team };
                change_both(&mut f, &mut s, &c, &add, "beds").unwrap();
                standing.push((entity, kind));
            }
            if tick % 15 == 0 {
                let [(entity, kind), (other, _)] = [0; 2].map(|_| standing[rng.below(standing.len() as u64) as usize]);
                let change = match rng.below(1200) {
                    0 => {
                        standing.retain(|t| t.0 != entity);
                        SiteChange::Remove { entity }
                    }
                    1..=60 => SiteChange::Beside { entity, others: vec![other] },
                    61..=90 => {
                        // Mostly the crop it is used to.
                        let list = &sown[kind];
                        let at =
                            if rng.below(3) == 0 { rng.below(list.len() as u64) } else { u64::from(entity.0) + seed };
                        SiteChange::SetRecipe { entity, recipe: Some(list[at as usize % list.len()]) }
                    }
                    n => match (n % 2, f.view(&c, entity).unwrap()) {
                        (0, v) if !v.inside.is_empty() => {
                            let i = v.inside[rng.below(v.inside.len() as u64) as usize];
                            SiteChange::Take { entity, item: i.item, amount: i.amount }
                        }
                        (_, v) => {
                            let Some(r) = v.recipe else { continue };
                            let inputs = &c.recipe(r).unwrap().inputs;
                            let (item, per) = inputs[rng.below(inputs.len() as u64) as usize];
                            SiteChange::Put { entity, item, amount: 8 * per }
                        }
                    },
                };
                change_both(&mut f, &mut s, &c, &change, &format!("seed {seed} tick {tick}"));
            }
            if tick % 7000 == 6999 {
                let saved = bytes(&f, 0);
                f = Factory::new(&c, 1);
                f.read_site(&c, SiteId(0), &mut Reader::new(&saved)).unwrap();
                assert_eq!(bytes(&f, 0), saved);
            }
            f.tick(&c);
            s.tick();
            for (e, _) in &standing {
                let view = f.view(&c, *e);
                assert_eq!(view, s.view(*e), "seed {seed}, {e:?} at tick {tick}");
                if let Some(bed) = view.unwrap().bed {
                    let (low, high) = (*bed.soil.iter().min().unwrap(), *bed.soil.iter().max().unwrap());
                    soils = [soils[0].min(low), soils[1].max(high)];
                    learnt.bounty = learnt.bounty.max(bed.line.bounty);
                    learnt.hardy = learnt.hardy.max(bed.line.hardy);
                }
            }
        }
    }
    assert!(soils[0] < 350 && soils[1] > 700 && learnt.bounty > 3 && learnt.hardy > 3, "{soils:?} {learnt:?}");
}
