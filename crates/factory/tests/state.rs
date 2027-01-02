//! Saving, loading, mirroring, damaged bytes, independent sites.

mod common;

use common::{assert_busy, assert_conserved, bytes, content, fast, nonsense, port, rebalanced, with_wide_tanks, Maker};
use ff_api::*;
use ff_base::{Bad, Reader, Rng, Wire};
use ff_content::*;
use ff_factory::Factory;

const SITES: u16 = 3;

fn load(c: &Content, into: &mut Factory, site: u16, bytes: &[u8]) {
    let mut r = Reader::new(bytes);
    into.read_site(c, SiteId(site), &mut r).unwrap();
    r.end().unwrap();
}

fn all_bytes(f: &Factory) -> Vec<Vec<u8>> {
    (0..SITES).map(|s| bytes(f, s)).collect()
}

/// Three sites with a maker each, run for a while.
fn world<'a>(c: &'a Content, seed: u64, size: usize, grid: bool) -> (Factory, Vec<Maker<'a>>) {
    let mut f = Factory::new(c, SITES);
    let mut makers: Vec<_> = (0..SITES).map(|s| Maker::new(c, seed * 10 + u64::from(s), s)).collect();
    makers.iter_mut().for_each(|m| m.grid = grid);
    makers.iter_mut().for_each(|m| m.build(&mut f, size, &mut |_, _| ()));
    (f, makers)
}

/// The same random changes to all of them.
fn change(c: &Content, m: &mut Maker, all: &mut [&mut Factory]) {
    let Some(change) = m.random(all[0]) else { return };
    let results: Vec<_> = all.iter_mut().map(|f| f.change(c, m.site, &change)).collect();
    assert!(results.iter().all(|r| *r == results[0]), "{change:?}: {results:?}");
    if results[0].is_ok() {
        m.done(&change);
    }
}

#[test]
fn loading_changes_nothing_that_follows() {
    let c = fast(with_wide_tanks());
    for seed in 0..8 {
        let (mut never, mut makers) = world(&c, seed, 30, true);
        let (mut often, mut mirror) = (never.clone(), never.clone());
        for tick in 1..=2500 {
            never.tick(&c);
            often.tick(&c);
            // The mirror knows only site 1.
            mirror.tick_site(&c, SiteId(1));
            for m in &mut makers {
                if m.rng.below(8) > 0 {
                    continue;
                }
                if m.site == SiteId(1) {
                    change(&c, m, &mut [&mut never, &mut often, &mut mirror]);
                } else {
                    change(&c, m, &mut [&mut never, &mut often]);
                }
            }
            if makers[0].rng.below(40) == 0 {
                // Into a new factory, as after a restart, and one site into a running one.
                let saved = all_bytes(&often);
                often = Factory::new(&c, SITES);
                saved.iter().enumerate().for_each(|(s, b)| load(&c, &mut often, s as u16, b));
                assert_eq!(all_bytes(&often), saved);
                load(&c, &mut mirror, 1, &saved[1]);
            }
            if tick % 25 == 0 {
                assert_eq!(all_bytes(&never), all_bytes(&often), "seed {seed}, tick {tick}");
                assert_eq!(bytes(&never, 1), bytes(&mirror, 1), "seed {seed}, tick {tick}");
                assert_eq!(never.flows(), often.flows());
            }
        }
        assert_conserved(&never, "never loaded");
        assert_conserved(&often, "often loaded");
        assert_busy(&never, 100);
    }
}

#[test]
fn the_order_of_building_does_not_show() {
    let c = with_wide_tanks();
    for seed in 0..10 {
        let mut a = Factory::new(&c, 1);
        let mut log = vec![];
        Maker::new(&c, seed, 0).build(&mut a, 40, &mut |change, _| log.push(change.clone()));
        let step = |c: &SiteChange| match c {
            SiteChange::AddMachine { .. } | SiteChange::AddJunction { .. } => 0,
            SiteChange::SetRecipe { .. } => 1,
            _ => 2,
        };
        // Other places in memory: backwards, and with things that come and go again.
        let mut b = Factory::new(&c, 1);
        let chest = SiteChange::AddMachine {
            entity: EntityId(9_999_999),
            kind: c.find_machine("chest").unwrap(),
            deposit: None,
            team: TeamId(0),
        };
        b.change(&c, SiteId(0), &chest).unwrap();
        log.reverse();
        log.sort_by_key(step);
        for change in &log {
            b.change(&c, SiteId(0), change).unwrap();
        }
        b.change(&c, SiteId(0), &SiteChange::Remove { entity: EntityId(9_999_999) }).unwrap();
        for tick in 0..1500 {
            if tick % 500 == 499 {
                // Somebody puts the broken pins back.
                for change in &log {
                    if let SiteChange::AddMachine { entity, .. } | SiteChange::AddJunction { entity, .. } = *change {
                        let pin = SiteChange::ResetPin { entity };
                        assert_eq!(a.change(&c, SiteId(0), &pin), b.change(&c, SiteId(0), &pin));
                    }
                }
            }
            assert_eq!(bytes(&a, 0), bytes(&b, 0), "seed {seed}, tick {tick}");
            a.tick(&c);
            b.tick(&c);
        }
        assert_busy(&a, 50);
    }
}

#[test]
fn sites_are_independent() {
    let c = content();
    let (mut whole, _) = world(&c, 80, 60, false);
    let mut backwards = whole.clone();
    let parts: Vec<Factory> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..SITES)
            .map(|site| {
                let (mut f, c) = (whole.clone(), &c);
                s.spawn(move || {
                    (0..3000).for_each(|_| f.tick_site(c, SiteId(site)));
                    f
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    for _ in 0..3000 {
        whole.tick(&c);
        (0..SITES).rev().for_each(|s| backwards.tick_site(&c, SiteId(s)));
    }
    assert_eq!(all_bytes(&whole), all_bytes(&backwards));
    for (site, f) in parts.iter().enumerate() {
        assert_eq!(bytes(&whole, site as u16), bytes(f, site as u16));
    }
    for f in &parts {
        assert_busy(f, 100);
    }
}

#[test]
fn a_refused_change_leaves_no_trace() {
    let c = fast(content());
    let mut reasons = std::collections::BTreeSet::new();
    let mut accepted = 0;
    for seed in 0..6 {
        let mut f = Factory::new(&c, 1);
        let mut m = Maker::new(&c, seed, 0);
        m.build(&mut f, 40, &mut |_, _| ());
        let mut before = bytes(&f, 0);
        for i in 0..6000 {
            let change = if i % 4 == 0 { m.random(&f) } else { None }.unwrap_or_else(|| nonsense(&mut m.rng));
            let checked = f.check(&c, SiteId(0), &change);
            let inside = match change {
                SiteChange::Remove { entity } | SiteChange::SetRecipe { entity, .. } => Some(f.contents(&c, entity)),
                _ => None,
            };
            assert_eq!(bytes(&f, 0), before);
            match f.change(&c, SiteId(0), &change) {
                Ok(out) => {
                    accepted += 1;
                    assert_eq!(checked, Ok(()));
                    assert!(inside.is_none_or(|i| i == out), "{change:?}");
                    m.done(&change);
                }
                Err(e) => {
                    reasons.insert(format!("{e:?}"));
                    assert_eq!(checked, Err(e));
                    assert_eq!(bytes(&f, 0), before, "{change:?}");
                }
            }
            if i % 5 == 0 {
                f.tick(&c);
            }
            before = bytes(&f, 0);
        }
        assert_conserved(&f, "after nonsense");
        assert_busy(&f, 10);
    }
    println!("{accepted} accepted, refusals {reasons:?}");
    assert!(accepted > 1000 && reasons.len() >= 7, "{accepted} {reasons:?}");
}

#[test]
fn damaged_bytes_never_panic() {
    let c = content();
    let mut rng = Rng::new(5, "damage");
    let (mut accepted, mut refused) = (0, 0);
    for seed in 0..6 {
        // Half of the sites come from other content, with parked items and old runs.
        let old = if seed % 2 == 0 { c.clone() } else { rebalanced(&c, &mut rng) };
        let (mut f, _) = world(&old, 200 + seed, 14, true);
        (0..400 * seed).for_each(|_| f.tick(&old));
        let saved = all_bytes(&f);
        saved.iter().enumerate().for_each(|(s, b)| load(&c, &mut f, s as u16, b));
        let mut maker = Maker::new(&c, seed, 0);
        if seed > 0 {
            assert_busy(&f, 10);
        }
        let good = bytes(&f, 0);
        for round in 0..1500 {
            let mut bad = good.clone();
            if round % 10 == 0 {
                bad = (0..rng.below(60)).map(|_| [0, 1, 2, 3, 20, 127, 128, 255][rng.below(8) as usize]).collect();
            }
            // Mostly one small change: with more, hardly anything is accepted.
            let small = rng.below(4) > 0;
            for _ in 0..if small { 1 } else { 1 + rng.below(3) } {
                let at = rng.below(bad.len().max(1) as u64) as usize;
                let byte = rng.next_u64() as u8;
                match rng.below(8) {
                    _ if small && at < bad.len() => bad[at] ^= 1 << rng.below(3),
                    0 => bad.truncate(at),
                    1 => bad.insert(at.min(bad.len()), byte),
                    2 if at < bad.len() => drop(bad.remove(at)),
                    3 if at < bad.len() => bad[at] = 0,
                    4 if at < bad.len() => bad[at] ^= 1 << (byte % 7),
                    // A number near the largest there is.
                    5 => drop(bad.splice(at..at, [255, 255, 255, 255, 15])),
                    6 if at < bad.len() => bad[at] = 100,
                    _ if at < bad.len() => bad[at] = byte,
                    _ => {}
                }
            }
            let before = bytes(&f, 0);
            let mut g = f.clone();
            if g.read_site(&c, SiteId(0), &mut Reader::new(&bad)).is_err() {
                refused += 1;
                assert_eq!(bytes(&g, 0), before, "a refused site must stay as it was");
                continue;
            }
            accepted += 1;
            // What was accepted has one clean form, which loads again.
            let clean = bytes(&g, 0);
            let mut again = f.clone();
            load(&c, &mut again, 0, &clean);
            assert_eq!(bytes(&again, 0), clean);
            for tick in 0..200 {
                g.tick(&c);
                again.tick(&c);
                if tick % 20 == 0 {
                    if let Some(change) = Some(nonsense(&mut maker.rng)) {
                        assert_eq!(g.change(&c, SiteId(0), &change), again.change(&c, SiteId(0), &change));
                    }
                }
            }
            assert_eq!(bytes(&g, 0), bytes(&again, 0));
            g.inside();
            g.flows();
            for e in 0..200 {
                g.view(&c, EntityId(e));
                g.contents(&c, EntityId(e));
                g.belt_items(EntityId(e));
            }
        }
    }
    println!("{accepted} accepted, {refused} refused");
    assert!(accepted > 500 && refused > 500, "{accepted} {refused}");
}

#[test]
fn an_entity_cannot_be_on_two_sites() {
    let c = content();
    let mut f = Factory::new(&c, 2);
    let chest = SiteChange::AddMachine {
        entity: EntityId(1),
        kind: c.find_machine("chest").unwrap(),
        deposit: None,
        team: TeamId(0),
    };
    f.change(&c, SiteId(0), &chest).unwrap();
    assert_eq!(f.change(&c, SiteId(1), &chest), Err(Refusal::Invalid {}));
    let saved = bytes(&f, 0);
    assert!(f.read_site(&c, SiteId(1), &mut Reader::new(&saved)).is_err());
    assert!(f.read_site(&c, SiteId(2), &mut Reader::new(&saved)).is_err());
    assert_eq!(f.change(&c, SiteId(2), &chest), Err(Refusal::NoSuchThing {}));
    assert_eq!(f.change(&c, SiteId(1), &SiteChange::Remove { entity: EntityId(1) }), Err(Refusal::NoSuchThing {}));
}

/// These bytes are in saves: another result means a new version of the section.
#[test]
fn golden_site() {
    let c = content();
    let mut f = Factory::new(&c, 1);
    let machine = |entity, name: &str| SiteChange::AddMachine {
        entity: EntityId(entity),
        kind: c.find_machine(name).unwrap(),
        deposit: None,
        team: TeamId(0),
    };
    let (oak, chest) = (c.find_item("oak_log").unwrap(), c.find_machine("chest").unwrap());
    let belt = c.find_transport("belt_1").unwrap();
    for change in [
        machine(1, "chest"),
        machine(2, "chest"),
        SiteChange::AddBelt { entity: EntityId(3), kind: belt, from: port(1, 1), to: port(2, 0), travel: 30, gap: 20 },
        SiteChange::Put { entity: EntityId(1), item: oak, amount: 5 },
    ] {
        f.change(&c, SiteId(0), &change).unwrap();
    }
    (0..25).for_each(|_| f.tick(&c));
    let id = |n: u16| n.to_bytes();
    let expected = [
        vec![25, 0, 2],
        // Each chest: entity, "machine", kind, team, tier, key part, items.
        [vec![1, 0], id(chest.0), vec![0, 0, 0, 1], id(oak.0), vec![3]].concat(),
        [vec![2, 0], id(chest.0), vec![0, 0, 0, 0]].concat(),
        // One belt with two items: 6 ticks before the end, and as close behind as can be.
        [vec![1, 3], id(belt.0), vec![1, 1, 2, 0, 30, 20, 2], id(oak.0), vec![6], id(oak.0), vec![0]].concat(),
        // No shafts, networks and pins, one item with what became of it: 5 put in.
        [vec![0, 0, 0, 1], id(oak.0), vec![0, 0, 0, 0, 5, 0]].concat(),
        // No pipes.
        vec![0],
    ]
    .concat();
    assert_eq!(bytes(&f, 0), expected);
}

/// The same for a machine at work, with items that an update left without a use.
#[test]
fn golden_machine() {
    let c = content();
    let id = |n: u16| n.to_bytes();
    let hearth = c.find_machine("hearth").unwrap();
    let (recipe, plank) = (c.find_recipe("iron_bar").unwrap(), c.find_item("plank").unwrap());
    let (ore, bar) = (c.find_item("iron_ore").unwrap(), c.find_item("iron_bar").unwrap());
    let expected = [
        // Teams 1 and 5 are in the game.
        vec![9, 2, 1, 5, 1],
        // Entity, "machine", kind, team, second tier, key part in, recipe, switched on, speed.
        [vec![1, 0], id(hearth.0), vec![5, 2, 1, 1], id(recipe.0), vec![1, 60]].concat(),
        // 7 ore inside, 1 bar ready, 2 planks parked.
        [vec![1], id(ore.0), vec![7, 1], id(bar.0), vec![1, 1], id(plank.0), vec![2]].concat(),
        // A run that took 4 ore and has 100 left to do.
        [vec![1, 1], id(ore.0), vec![4, 100]].concat(),
        // No belts, shafts, networks, pins and flows.
        vec![0; 5],
    ]
    .concat();
    let mut f = Factory::new(&c, 1);
    // A save from before there were pipes. Now it ends with how many there are.
    load(&c, &mut f, 0, &expected);
    assert_eq!(bytes(&f, 0), [expected, vec![0]].concat());
    let stack = |item, amount| Stack { item, amount };
    let mut all = vec![stack(ore, 11), stack(bar, 1), stack(plank, 2)];
    all.sort();
    assert_eq!(f.contents(&c, EntityId(1)), all);
    assert_eq!(f.change(&c, SiteId(0), &SiteChange::Remove { entity: EntityId(1) }), Ok(all));
}

#[test]
fn golden_sorter() {
    let c = content();
    let id = |n: u16| n.to_bytes();
    let sorter = c.find_transport("sorter").unwrap();
    let [plank, clay, water] = ["plank", "clay", "water"].map(|n| id(c.find_item(n).unwrap().0));
    let read = |inside: Vec<Vec<u8>>| {
        // Entity, "junction", kind, team, and then what is `inside`. Nothing else is there.
        let bytes = [vec![9, 0, 1, 1, 1], id(sorter.0), vec![3], inside.concat(), vec![0; 6]].concat();
        let mut f = Factory::new(&c, 1);
        let result = f.read_site(&c, SiteId(0), &mut Reader::new(&bytes));
        assert!(result.is_err() || self::bytes(&f, 0) == bytes);
        result
    };
    // The entrance whose turn it is, and the exits by how long they have waited.
    let order = || vec![0, 3, 2, 0, 1];
    // An item waits at the second exit.
    let held = |item: &[u8]| [&[3, 0, 1], item, &[0]].concat();
    // Nothing, one named item, overflow.
    let filters = |item: &[u8]| [&[3, 1, 3, 1], item, &[5]].concat();
    assert_eq!(read(vec![order(), held(&clay), filters(&plank)]), Ok(()));
    for (what, inside) in [
        ("no such entrance", vec![vec![1, 3, 2, 0, 1], held(&clay), filters(&plank)]),
        ("an exit twice", vec![vec![0, 3, 2, 0, 0], held(&clay), filters(&plank)]),
        ("an exit too few", vec![vec![0, 2, 1, 0], held(&clay), filters(&plank)]),
        ("a place too few", vec![order(), vec![2, 0, 0], filters(&plank)]),
        ("water on a belt", vec![order(), held(&water), filters(&plank)]),
        ("water in a filter", vec![order(), held(&clay), filters(&water)]),
        ("a filter that names nothing", vec![order(), held(&clay), vec![3, 1, 3, 0, 5]]),
        ("no filters", vec![order(), held(&clay), vec![0]]),
    ] {
        assert_eq!(read(inside), Err(Bad::Value), "{what}");
    }
}

/// Two gearboxes on a shaft, with their network settled or not.
#[test]
fn golden_network() {
    let c = content();
    let id = |n: u16| n.to_bytes();
    let (gear, shaft) = (c.find_transport("gearbox_1").unwrap(), c.find_transport("shaft_1").unwrap());
    let read = |nets: Vec<u8>| {
        let bytes = [
            vec![9, 0, 2],
            // Each: entity, "junction", kind, team.
            [vec![1, 1], id(gear.0), vec![3, 2, 1], id(gear.0), vec![3]].concat(),
            // No belts, one shaft.
            [vec![0, 1, 3], id(shaft.0), vec![1, 0, 2, 0]].concat(),
            nets,
            // No flows and no pipes.
            vec![0; 2],
        ]
        .concat();
        let mut f = Factory::new(&c, 1);
        let result = f.read_site(&c, SiteId(0), &mut Reader::new(&bytes));
        assert!(result.is_err() || self::bytes(&f, 0) == bytes);
        result
    };
    // The first entity of the network, percent, somebody draws, 7 seconds of strain, pin whole.
    assert_eq!(read(vec![1, 1, 40, 1, 7, 0, 0]), Ok(()));
    assert_eq!(read(vec![1, 1, 0, 0, 0, 1, 0]), Ok(()));
    // Not settled: only what each node remembers of its pin.
    assert_eq!(read(vec![0, 2, 1, 7, 0, 2, 0, 1]), Ok(()));
    for (what, nets) in [
        ("turns with a broken pin", vec![1, 1, 40, 0, 0, 1, 0]),
        ("strains with a broken pin", vec![1, 1, 0, 0, 7, 1, 0]),
        ("more than everything", vec![1, 1, 101, 0, 0, 0, 0]),
        ("another first entity", vec![1, 2, 40, 1, 7, 0, 0]),
        ("a whole pin is left out", vec![0, 1, 1, 0, 0]),
        ("the network knows it already", vec![1, 1, 40, 1, 7, 0, 1, 1, 7, 0]),
        ("no such node", vec![0, 1, 3, 7, 0]),
    ] {
        assert_eq!(read(nets), Err(Bad::Value), "{what}");
    }
}

/// A save from before an update of the content, in which every number was another one.
#[test]
fn a_save_from_other_content_goes_on() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
    let mut files = std::collections::BTreeMap::new();
    files.insert("format.json".to_string(), std::fs::read(folder.join("format.json")).unwrap());
    for kind in std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap()).filter(|e| e.path().is_dir()) {
        for file in std::fs::read_dir(kind.path()).unwrap().map(|e| e.unwrap()) {
            let name = format!("{}/{}", kind.file_name().to_string_lossy(), file.file_name().to_string_lossy());
            files.insert(name, std::fs::read(file.path()).unwrap());
        }
    }
    let first = br#"[{"id": "aaa", "name": "A", "form": "solid", "stack": 9, "stage": "settlement", "category": "x"}]"#;
    files.insert("items/new.json".into(), first.to_vec());
    let (old, new) = (content(), Content::from_files(&files).unwrap());
    let (to_new, to_old) = (new.renumber(&old.names()), old.renumber(&new.names()));
    assert_ne!(old.find_item("plank"), new.find_item("plank"));

    let (mut f, _) = world(&old, 4, 50, true);
    (0..700).for_each(|_| f.tick(&old));
    let mut g = Factory::new(&new, 1);
    g.read_site(&new, SiteId(0), &mut Reader::renumbered(&bytes(&f, 0), &to_new)).unwrap();
    assert_ne!(bytes(&f, 0), bytes(&g, 0));
    for _ in 0..2000 {
        f.tick(&old);
        g.tick(&new);
    }
    assert_busy(&g, 50);
    let mut back = Factory::new(&old, 1);
    back.read_site(&old, SiteId(0), &mut Reader::renumbered(&bytes(&g, 0), &to_old)).unwrap();
    assert_eq!(bytes(&back, 0), bytes(&f, 0));
}

/// One machine on its own wheel, saved under one content and loaded under another.
struct Update {
    old: Content,
    f: Factory,
}

const IT: EntityId = EntityId(1);

impl Update {
    fn machine(name: &str, deposit: Option<Deposit>) -> Self {
        let old = content();
        let mut u = Self { f: Factory::new(&old, 1), old };
        let kind = |u: &Self, name: &str| u.old.find_machine(name).unwrap();
        let m = u.old.machine(kind(&u, name)).unwrap();
        let drive = m.ports.iter().position(|p| p.kind == PortKind::Shaft).unwrap() as u8;
        u.change(SiteChange::AddMachine { entity: IT, kind: kind(&u, name), deposit, team: TeamId(0) });
        u.change(SiteChange::AddMachine {
            entity: EntityId(2),
            kind: kind(&u, "water_wheel"),
            deposit: None,
            team: TeamId(0),
        });
        let shaft = u.old.find_transport("shaft_1").unwrap();
        u.change(SiteChange::AddShaft { entity: EntityId(3), kind: shaft, a: port(2, 0), b: port(1, drive) });
        u
    }
    /// A hearth that has made some bars and is in the middle of the next.
    fn hearth() -> Self {
        let mut u = Self::machine("hearth", None);
        u.change(SiteChange::SetRecipe { entity: IT, recipe: u.old.find_recipe("iron_bar") });
        u.change(SiteChange::Put { entity: IT, item: u.item("iron_ore"), amount: 20 });
        let r = u.old.recipe(u.old.find_recipe("iron_bar").unwrap()).unwrap();
        (0..r.ticks * 5 / 2).for_each(|_| u.f.tick(&u.old));
        assert!(u.f.view(&u.old, IT).unwrap().progress.is_some_and(|p| (400..600).contains(&p)));
        u
    }
    fn item(&self, name: &str) -> ItemId {
        self.old.find_item(name).unwrap()
    }
    fn change(&mut self, change: SiteChange) -> Vec<Stack> {
        self.f.change(&self.old, SiteId(0), &change).unwrap()
    }
    /// The factory after the update; nothing may have appeared or vanished.
    fn load(&self, new: &Content) -> Factory {
        let mut g = Factory::new(new, 1);
        load(new, &mut g, 0, &bytes(&self.f, 0));
        assert_eq!(g.inside(), self.f.inside());
        assert_eq!(g.contents(new, IT), self.f.contents(&self.old, IT));
        assert_conserved(&g, "after the update");
        let mut again = Factory::new(new, 1);
        load(new, &mut again, 0, &bytes(&g, 0));
        assert_eq!(bytes(&again, 0), bytes(&g, 0));
        g
    }
}

fn recipe<'a>(c: &'a mut Content, name: &str) -> &'a mut Recipe {
    let id = c.find_recipe(name).unwrap();
    &mut c.recipes[usize::from(id.0)]
}

#[test]
fn a_machine_whose_recipe_no_longer_fits_parks_everything() {
    let u = Update::hearth();
    let (ore, bar, copper) = (u.item("iron_ore"), u.item("iron_bar"), u.item("copper_ore"));
    let mill = u.old.find_machine("mill").unwrap();
    type Edit<'a> = &'a dyn Fn(&mut Recipe);
    let edits: [(&str, Edit); 3] = [
        ("another input", &|r| r.inputs[0].0 = copper),
        ("another product", &|r| r.outputs[0].0 = copper),
        ("on another machine", &|r| r.machines = vec![mill]),
    ];
    for (what, edit) in edits {
        let mut new = u.old.clone();
        edit(recipe(&mut new, "iron_bar"));
        let mut g = u.load(&new);
        let all = g.contents(&new, IT);
        let view = g.view(&new, IT).unwrap();
        assert_eq!((view.recipe, view.progress), (None, None), "{what}");
        assert_eq!(view.inside, all, "{what}: all can be seen");
        // Removing hands everything back.
        let mut h = g.clone();
        h.change(&new, SiteId(0), &SiteChange::Remove { entity: EntityId(3) }).unwrap();
        assert_eq!(h.change(&new, SiteId(0), &SiteChange::Remove { entity: IT }), Ok(all.clone()), "{what}");
        // Taken by hand, in parts.
        let bars = all.iter().find(|s| s.item == bar).unwrap().amount;
        for (amount, ok) in [(1, true), (bars, false), (bars - 1, true), (1, false)] {
            let took = g.change(&new, SiteId(0), &SiteChange::Take { entity: IT, item: bar, amount });
            assert_eq!(took.is_ok(), ok, "{what}: {amount} of {bars}");
        }
        assert!(all.iter().any(|s| s.item == ore));
        assert_conserved(&g, what);
        // A new recipe hands back the rest and works.
        let rest = g.contents(&new, IT);
        let other = SiteChange::SetRecipe { entity: IT, recipe: new.find_recipe("copper_bar") };
        assert_eq!(g.change(&new, SiteId(0), &other), Ok(rest), "{what}");
        g.change(&new, SiteId(0), &SiteChange::Put { entity: IT, item: copper, amount: 30 }).unwrap();
        (0..1000).for_each(|_| g.tick(&new));
        assert!(g.flows()[&new.find_item("copper_bar").unwrap()].made > 0, "{what}");
        assert_conserved(&g, what);
    }
}

#[test]
fn a_recipe_that_is_gone_leaves_its_items() {
    let u = Update::hearth();
    let mut new = u.old.clone();
    let gone = u.old.find_recipe("iron_bar").unwrap();
    new.recipes.remove(usize::from(gone.0));
    let table = new.renumber(&u.old.names());
    let mut g = Factory::new(&new, 1);
    g.read_site(&new, SiteId(0), &mut Reader::renumbered(&bytes(&u.f, 0), &table)).unwrap();
    let view = g.view(&new, IT).unwrap();
    assert_eq!((view.recipe, view.inside), (None, u.f.contents(&u.old, IT)));
    assert_conserved(&g, "without the recipe");
}

#[test]
fn a_run_goes_on_with_what_it_took() {
    let u = Update::hearth();
    let (ore, bar) = (u.item("iron_ore"), u.item("iron_bar"));
    let r = u.old.recipe(u.old.find_recipe("iron_bar").unwrap()).unwrap().clone();
    let (took, gave) = (r.inputs[0].1, r.outputs[0].1);
    let mut new = u.old.clone();
    let edited = recipe(&mut new, "iron_bar");
    (edited.inputs[0].1, edited.outputs[0].1) = (took + 2, gave + 3);
    let mut g = u.load(&new);
    let before = g.flows().clone();
    assert!(g.view(&new, IT).unwrap().recipe.is_some());
    (0..r.ticks / 2 + 2).for_each(|_| g.tick(&new));
    let after = g.flows().clone();
    assert_eq!(after[&ore].used - before[&ore].used, u64::from(took));
    assert_eq!(after[&bar].made - before[&bar].made, u64::from(gave + 3));
    assert_conserved(&g, "after the old run");
    (0..r.ticks).for_each(|_| g.tick(&new));
    assert_eq!(g.flows()[&ore].used - after[&ore].used, u64::from(took + 2));
    assert_conserved(&g, "after a new run");
}

#[test]
fn fuel_that_burns_no_longer_is_parked() {
    let mut u = Update::machine("horse_mill", None);
    let mill = u.old.find_machine("horse_mill").unwrap();
    let fuels: Vec<ItemId> = u.old.machine(mill).unwrap().fuels.iter().map(|f| f.item).collect();
    for item in &fuels[..2] {
        u.change(SiteChange::Put { entity: IT, item: *item, amount: 4 });
    }
    let mut new = u.old.clone();
    new.machines[usize::from(mill.0)].fuels.retain(|f| f.item != fuels[0]);
    let mut g = u.load(&new);
    let put = |item| SiteChange::Put { entity: IT, item, amount: 1 };
    assert_eq!(g.change(&new, SiteId(0), &put(fuels[0])), Err(Refusal::NotPossibleHere {}));
    g.change(&new, SiteId(0), &put(fuels[1])).unwrap();
    g.change(&new, SiteId(0), &SiteChange::Take { entity: IT, item: fuels[0], amount: 4 }).unwrap();
    assert_eq!(g.contents(&new, IT), [Stack { item: fuels[1], amount: 5 }]);
    // Without any fuel left it gives no force.
    new.machines[usize::from(mill.0)].fuels.clear();
    u.load(&new);
}

#[test]
fn machines_and_belts_stand_after_other_updates() {
    let mut u = Update::machine(
        "mine_head_1",
        Some(Deposit { item: content().find_item("iron_ore").unwrap(), purity_pct: 100 }),
    );
    let (chest, belt) = (u.old.find_machine("chest").unwrap(), u.old.find_transport("belt_1").unwrap());
    let gap = u.old.transport(belt).unwrap().gap_ticks;
    u.change(SiteChange::AddMachine { entity: EntityId(4), kind: chest, deposit: None, team: TeamId(0) });
    let add =
        SiteChange::AddBelt { entity: EntityId(5), kind: belt, from: port(1, 0), to: port(4, 0), travel: 5 * gap, gap };
    u.change(add.clone());
    (0..300).for_each(|_| u.f.tick(&u.old));
    assert!(!u.f.belt_items(EntityId(5)).is_empty());

    // The belt got faster: this one keeps the speed it was built with.
    let mut new = u.old.clone();
    new.transports[usize::from(belt.0)].gap_ticks = gap / 2;
    let mut g = u.load(&new);
    assert_eq!(g.belt_items(EntityId(5)), u.f.belt_items(EntityId(5)));
    g.change(&new, SiteId(0), &SiteChange::Remove { entity: EntityId(5) }).unwrap();
    assert_eq!(g.change(&new, SiteId(0), &add), Err(Refusal::Invalid {}));

    // The mine no longer digs this, or needs a second supply: it stands, and back under
    // the old content it goes on.
    let mine = usize::from(u.old.find_machine("mine_head_1").unwrap().0);
    let (mut barren, mut thirsty) = (u.old.clone(), u.old.clone());
    barren.machines[mine].extracts.clear();
    thirsty.machines[mine].needs = vec![(u.item("water"), 10)];
    for new in [barren, thirsty] {
        let mut g = u.load(&new);
        let dug = |f: &Factory| f.flows()[&u.item("iron_ore")].extracted;
        (0..500).for_each(|_| g.tick(&new));
        assert_eq!(dug(&g), dug(&u.f));
        let saved = bytes(&g, 0);
        load(&u.old, &mut g, 0, &saved);
        (0..500).for_each(|_| g.tick(&u.old));
        assert!(dug(&g) > dug(&u.f));
        assert_conserved(&g, "back again");
    }
}

#[test]
fn what_no_update_explains_is_refused() {
    let c = content();
    let hearth = c.find_machine("hearth").unwrap().0.to_bytes();
    let recipe = c.find_recipe("iron_bar").unwrap().0.to_bytes();
    let item = |name: &str| c.find_item(name).unwrap().0.to_bytes();
    // A hearth: team, tier, key part, recipe, on, speed, inputs, products, parked, job.
    let read = |recipe: Vec<u8>, inside: Vec<u8>| {
        let bytes =
            [vec![0, 0, 1, 1, 0], hearth.clone(), vec![0; 3], recipe, vec![1, 100], inside, vec![0; 5]].concat();
        Factory::new(&c, 1).read_site(&c, SiteId(0), &mut Reader::new(&bytes))
    };
    let iron = [vec![1], recipe].concat();
    let one = |name: &str, n: u8| [vec![1], item(name), vec![n]].concat();
    let none = || vec![0];
    let ore = || one("iron_ore", 1);
    assert_eq!(read(iron.clone(), [ore(), none(), none(), none()].concat()), Ok(()));
    assert_eq!(read(iron.clone(), [ore(), none(), one("plank", 1), none()].concat()), Ok(()));
    assert_eq!(read(iron.clone(), [ore(), none(), none(), vec![1], ore(), vec![5]].concat()), Ok(()));
    for (what, recipe, inside) in [
        ("inputs without a recipe", vec![0], [ore(), none(), none(), none()].concat()),
        ("a run without a recipe", vec![0], [none(), none(), none(), vec![2], ore()].concat()),
        ("a run that took nothing", iron.clone(), [none(), none(), none(), vec![2], none()].concat()),
        ("a run without work left", iron.clone(), [none(), none(), none(), vec![1], ore(), vec![0]].concat()),
        ("an amount of 0", iron.clone(), [none(), none(), one("plank", 0), none()].concat()),
        ("a parked liquid", iron.clone(), [none(), none(), one("water", 1), none()].concat()),
        ("an unknown recipe", vec![1, 255, 255, 3], [none(), none(), none(), none()].concat()),
        ("an unknown item", iron, [vec![1, 255, 255, 3, 1], none(), none(), none()].concat()),
    ] {
        assert_eq!(read(recipe, inside), Err(Bad::Value), "{what}");
    }
}

#[test]
fn belts_carry_only_solid_items() {
    let c = content();
    let chest = c.find_machine("chest").unwrap().0.to_bytes();
    let belt = c.find_transport("belt_1").unwrap().0.to_bytes();
    let read = |name: &str| {
        let bytes = [
            vec![100, 0, 2],
            [vec![1, 0], chest.clone(), vec![0; 4], vec![2, 0], chest.clone(), vec![0; 4]].concat(),
            [vec![1, 3], belt.clone(), vec![1, 1, 2, 0, 40, 20, 1]].concat(),
            c.find_item(name).unwrap().0.to_bytes(),
            vec![6, 0, 0, 0, 0],
        ];
        Factory::new(&c, 1).read_site(&c, SiteId(0), &mut Reader::new(&bytes.concat()))
    };
    assert_eq!((read("plank"), read("water")), (Ok(()), Err(Bad::Value)));
}

/// Free places in the list of networks look like the network of entity 0.
#[test]
fn the_network_of_entity_0_survives_saving() {
    let c = content();
    let mut f = Factory::new(&c, 1);
    let gear = c.find_transport("gearbox_1").unwrap();
    let kind = c.find_transport("shaft_1").unwrap();
    for e in 0..4 {
        f.change(&c, SiteId(0), &SiteChange::AddJunction { entity: EntityId(e), kind: gear, team: TeamId(0) }).unwrap();
    }
    let wheel = c.find_machine("water_wheel").unwrap();
    f.change(
        &c,
        SiteId(0),
        &SiteChange::AddMachine { entity: EntityId(5), kind: wheel, deposit: None, team: TeamId(0) },
    )
    .unwrap();
    // The first network is the smaller one, so its place becomes free.
    for (e, a, b) in [
        (10, port(0, 0), port(1, 0)),
        (11, port(2, 0), port(5, 0)),
        (12, port(2, 1), port(3, 0)),
        (13, port(1, 1), port(2, 2)),
    ] {
        f.change(&c, SiteId(0), &SiteChange::AddShaft { entity: EntityId(e), kind, a, b }).unwrap();
    }
    f.tick(&c);
    let saved = bytes(&f, 0);
    let mut g = Factory::new(&c, 1);
    load(&c, &mut g, 0, &saved);
    assert_eq!(bytes(&g, 0), saved);

    // An engine beside the wheel, whose fire is turned down, and work for both.
    let [engine, hearth] = ["wood_engine", "hearth"].map(|m| c.find_machine(m).unwrap());
    let shaft = |m: ff_content::MachineId| {
        c.machine(m).unwrap().ports.iter().position(|p| p.kind == ff_content::PortKind::Shaft).unwrap() as u8
    };
    let (log, ore) = (c.find_item("oak_log").unwrap(), c.find_item("iron_ore").unwrap());
    for change in [
        SiteChange::AddMachine { entity: EntityId(6), kind: engine, deposit: None, team: TeamId(0) },
        SiteChange::AddMachine { entity: EntityId(7), kind: hearth, deposit: None, team: TeamId(0) },
        SiteChange::AddShaft { entity: EntityId(14), kind, a: port(3, 1), b: port(6, shaft(engine)) },
        SiteChange::AddShaft { entity: EntityId(15), kind, a: port(3, 2), b: port(7, shaft(hearth)) },
        SiteChange::SetRecipe { entity: EntityId(7), recipe: c.find_recipe("iron_bar") },
        SiteChange::Put { entity: EntityId(6), item: log, amount: 9 },
        SiteChange::Put { entity: EntityId(7), item: ore, amount: 50 },
    ] {
        f.change(&c, SiteId(0), &change).unwrap();
    }
    (0..50).for_each(|_| f.tick(&c));
    let saved = bytes(&f, 0);
    let mut g = Factory::new(&c, 1);
    load(&c, &mut g, 0, &saved);
    (0..60).for_each(|_| [&mut f, &mut g].into_iter().for_each(|x| x.tick(&c)));
    assert_eq!(bytes(&g, 0), bytes(&f, 0));
    assert_eq!(f.flows().get(&log).map_or(0, |f| f.burnt), 0, "the wheel is enough");
}
