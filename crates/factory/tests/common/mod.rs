#![allow(dead_code)] // every test file uses another part of this

pub mod lab;
pub mod slow;

use ff_api::*;
use ff_base::Rng;
use ff_content::*;
use ff_factory::{Factory, State};
use std::path::Path;

pub fn content() -> Content {
    Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap()
}

/// The same with speeds up to 250%.
pub fn fast(mut c: Content) -> Content {
    c.balance.insert("speed_pct_without_parts".into(), 250);
    // The slow reference knows one recipe to a machine; `pattern.rs` tests the turns.
    c.machines.iter_mut().for_each(|m| m.pattern = 0);
    c
}

/// Tanks with two more ways in and one more out, so that several machines hang on one.
pub fn with_wide_tanks() -> Content {
    let mut c = content();
    for m in c.machines.iter_mut().filter(|m| m.slots == 0 && m.tank_l > 0) {
        let find = |flow| *m.ports.iter().find(|p| p.kind == PortKind::Pipe && p.flow == flow).unwrap();
        let more = [find(Flow::In), find(Flow::In), find(Flow::Out)];
        m.ports.extend(more);
    }
    c
}

pub fn port(entity: u32, port: u8) -> PortRef {
    PortRef { entity: EntityId(entity), port }
}

pub fn bytes(f: &Factory, site: u16) -> Vec<u8> {
    let mut out = vec![];
    f.write_site(SiteId(site), &mut out);
    out
}

/// extracted + made + put = used + burnt + taken + inside, for every item.
pub fn assert_conserved(f: &Factory, when: &str) {
    let mut inside = f.inside();
    for (item, w) in f.flows() {
        let now = inside.remove(item).unwrap_or(0);
        assert_eq!(w.extracted + w.made + w.put, w.used + w.burnt + w.taken + now, "{item:?} {when}: {w:?}");
    }
    assert!(inside.is_empty(), "{when}: out of nowhere: {inside:?}");
}

/// Has at least this much been made and mined? Otherwise a test of a random world proves
/// nothing.
pub fn assert_busy(f: &Factory, least: u64) {
    let done: u64 = f.flows().values().map(|w| w.made + w.extracted).sum();
    assert!(done >= least, "only {done} pieces made");
}

/// Gear, hooks, arrows, meat and what can be eaten or drunk are goods like any other. Left out of the random choices, so that adding one does not change which
/// lines every seed builds.
fn gear(c: &Content, item: ItemId) -> bool {
    let id = &c.item(item).unwrap().id;
    id == "arrow"
        || id == "raw_meat"
        || id == "smoked_meat"
        || id == "grappling_hook"
        || id == "folded_hound"
        || id == "folded_hedgeweaver"
        || [
            "barley_bread",
            "barley_pottage",
            "small_beer",
            "padded_",
            "riveted_",
            "plate_helm",
            "plate_breast",
            "plate_legs",
            "fine_longsword",
            "fine_axe",
            "fine_mace",
            "fine_dagger",
            "fine_bow",
            "fine_shield",
            "felling_hatchet",
            "miners_pick",
            "field_sickle",
            "flask",
            "repeating_crossbow",
            "spring_gauntlet",
            "sprint_greaves",
            "arm_",
        ]
        .iter()
        .any(|p| id.starts_with(p))
}

/// Content after an update that changes the balance in many places.
pub fn rebalanced(c: &Content, rng: &mut Rng) -> Content {
    let mut new = c.clone();
    let solid: Vec<ItemId> = (0..c.items.len() as u16)
        .map(ItemId)
        .filter(|i| c.item(*i).unwrap().form == Form::Solid && !gear(c, *i))
        .collect();
    let crafters: Vec<MachineId> = (0..c.machines.len() as u16)
        .map(MachineId)
        .filter(|m| c.machine(*m).unwrap().kind == MachineKind::Crafter)
        .collect();
    // The pipe works that every made factory starts with stay buildable.
    let vat = c.find_machine("boiling_vat").unwrap();
    for r in new.recipes.iter_mut().filter(|r| !gear(c, r.outputs[0].0)) {
        let needed = r.id == "coke" || r.machines.contains(&vat);
        let list = if rng.below(2) == 0 { &mut r.inputs } else { &mut r.outputs };
        let other = solid[rng.below(solid.len() as u64) as usize];
        match rng.below(12) {
            0..=3 => list.iter_mut().for_each(|a| a.1 = 1 + rng.below(6) as u32),
            4 if list.iter().all(|a| a.0 != other) => list[0].0 = other,
            5 if list.iter().all(|a| a.0 != other) => list.push((other, 2)),
            6 if !needed => r.machines = vec![crafters[rng.below(crafters.len() as u64) as usize]],
            7 => r.ticks = 1 + rng.below(u64::from(r.ticks) * 2) as u32,
            8 => r.power_w = Some(rng.below(30_000) as u32),
            _ => {}
        }
    }
    // The shaft, the stock pen, the blending vat, the crank and the Hedgeweaver are in none of these factories, and one more would change this draw.
    let later = |id: &str| ["deep_shaft", "stock_pen", "blending_vat", "hand_crank", "hedgeweaver"].contains(&id);
    for m in new.machines.iter_mut().filter(|m| !later(&m.id)) {
        match rng.below(6) {
            0 => m.tiers.truncate(1),
            1 => m.tiers.iter_mut().for_each(|t| t.speed_pct += 7),
            2 => m.tiers.iter_mut().for_each(|t| t.key_part = None),
            _ => {}
        }
    }
    for m in new.machines.iter_mut().filter(|m| m.kind == MachineKind::Generator) {
        m.fuels.iter_mut().for_each(|f| f.ticks = 1 + rng.below(u64::from(f.ticks) * 2) as u32);
        if m.fuels.len() > 1 && rng.below(2) == 0 {
            m.fuels.remove(0);
        }
        m.needs.iter_mut().for_each(|n| n.1 = 1 + rng.below(u64::from(n.1) * 2) as u32);
        // Engines that need nothing any more, or another liquid.
        match rng.below(3) {
            0 => m.needs.clear(),
            1 => m.needs.iter_mut().for_each(|n| n.0 = c.find_item("coal_tar").unwrap()),
            _ => {}
        }
    }
    new
}

/// Goods that came with fitted gear, each with a recipe of the same name.
const FITTED: [&str; 10] = [
    "felling_hatchet",
    "miners_pick",
    "field_sickle",
    "flask",
    "repeating_crossbow",
    "spring_gauntlet",
    "sprint_greaves",
    "arm_hook",
    "arm_claw",
    "arm_drill",
];

/// The number with this place among those that are not in `later`, so that a random number means the same as before
/// there were any of them.
fn as_before(n: u16, later: &mut [u16]) -> u16 {
    later.sort_unstable();
    later.iter().fold(n, |n, id| n.saturating_add(u16::from(n >= *id)))
}

fn machine_before(n: u16) -> MachineId {
    static LATER: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    let later = LATER.get_or_init(|| {
        ["deep_shaft", "blending_vat", "hand_crank", "hedgeweaver"]
            .map(|m| content().find_machine(m).unwrap().0)
            .to_vec()
    });
    MachineId(as_before(n, &mut later.clone()))
}

fn item_before(n: u16) -> ItemId {
    static LATER: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    let later = LATER.get_or_init(|| FITTED.map(|i| content().find_item(i).unwrap().0).to_vec());
    ItemId(as_before(n, &mut later.clone()))
}

fn recipe_before(n: u16) -> RecipeId {
    static LATER: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
    let later = LATER.get_or_init(|| FITTED.map(|r| content().find_recipe(r).unwrap().0).to_vec());
    RecipeId(as_before(n, &mut later.clone()))
}

/// Pumps have a test of their own. Here a pipe takes their place, which is as impossible as
/// they were, or all that comes later would be another factory.
fn no_pump(kind: TransportId) -> TransportId {
    static PUMPS: std::sync::OnceLock<Vec<TransportId>> = std::sync::OnceLock::new();
    let pumps =
        PUMPS.get_or_init(|| ["pump_1", "pump_2", "pipe_1"].map(|t| content().find_transport(t).unwrap()).to_vec());
    if pumps.contains(&kind) {
        pumps[2]
    } else {
        kind
    }
}

/// A change without any plan behind it, mostly impossible.
pub fn nonsense(rng: &mut Rng) -> SiteChange {
    // Small numbers hit existing things; the others are extreme.
    let mut n = |small: u64| match rng.below(6) {
        0 => [0, 1, 255, 65535, u64::from(u32::MAX), 100_001][rng.below(6) as usize],
        _ => rng.below(small),
    };
    let entity = EntityId(n(300) as u32);
    let mut p = || PortRef { entity: EntityId(n(300) as u32), port: n(5) as u8 };
    let (a, b) = (p(), p());
    let (kind, amount) = (TransportId(n(40) as u16), n(100) as u32);
    let item = item_before(n(200) as u16);
    let team = TeamId(n(3) as u16);
    match n(16) {
        0 => SiteChange::AddMachine {
            entity,
            kind: machine_before(n(50) as u16),
            deposit: (n(2) == 0).then(|| Deposit { item, purity_pct: n(300) as u16 }),
            team,
        },
        1 => SiteChange::AddJunction { entity, kind: no_pump(kind), team },
        2 => SiteChange::AddBelt { entity, kind, from: a, to: b, travel: n(100) as u32, gap: n(20) as u32 },
        3 => SiteChange::AddShaft { entity, kind, a, b },
        4 => SiteChange::Remove { entity },
        5 => SiteChange::SetRecipe { entity, recipe: Some(recipe_before(n(300) as u16)) },
        6 => SiteChange::SetSwitch { entity, on: n(2) == 0 },
        7 => SiteChange::Take { entity, item, amount },
        8 => SiteChange::SetSpeed { entity, speed: n(256) as u8 },
        9 => SiteChange::ResetPin { entity },
        11 => SiteChange::SetFilter {
            entity,
            port: n(6) as u8,
            filter: match n(5) {
                0 => Filter::Nothing {},
                1 => Filter::Overflow {},
                2 => Filter::Share { parts: n(10) as u8 },
                many => Filter::Items { items: (0..many.min(50)).map(|_| item_before(n(200) as u16)).collect() },
            },
        },
        13 => SiteChange::Upgrade { entity },
        14 => SiteChange::KeyPart { entity, inside: n(2) == 0 },
        10 => SiteChange::Online { team: TeamId(n(4) as u16), online: n(2) == 0 },
        12 => SiteChange::AddPipe { entity, kind, from: a, to: b, heights: (0, 0) },
        _ => SiteChange::Put { entity, item, amount },
    }
}

/// Makes random changes that lead to factories which really work: belts mostly go where
/// their items are needed, machines mostly hang on shafts.
pub struct Maker<'a> {
    pub c: &'a Content,
    pub rng: Rng,
    pub site: SiteId,
    next: u32,
    stage: StageId,
    /// Machines and junctions, with the items that come out of them, and whose they are.
    nodes: Vec<(EntityId, Kind, Vec<ItemId>, TeamId)>,
    lines: Vec<EntityId>,
    /// Also builds stores and clutches and sets them. Off where a test counts on what is made.
    pub grid: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Machine(MachineId),
    Junction(TransportId),
}

impl<'a> Maker<'a> {
    pub fn new(c: &'a Content, seed: u64, site: u16) -> Self {
        Self {
            c,
            rng: Rng::new(seed, "factory test"),
            site: SiteId(site),
            next: 1 + u32::from(site) * 100_000,
            // Pipes come in the second stage, machines with several liquids in the third.
            stage: c.find_stage(["settlement", "walls", "settlement", "windows"][(seed % 4) as usize]).unwrap(),
            nodes: vec![],
            lines: vec![],
            grid: false,
        }
    }

    /// The belts, shafts and pipes that have been built and are still there.
    pub fn lines(&self) -> &[EntityId] {
        &self.lines
    }

    pub fn pick<T: Copy>(&mut self, list: &[T]) -> Option<T> {
        if list.is_empty() {
            return None;
        }
        Some(list[self.rng.below(list.len() as u64) as usize])
    }
    fn new_id(&mut self) -> EntityId {
        self.next += 1 + self.rng.below(5) as u32;
        EntityId(self.next)
    }

    fn ports(&self, kind: Kind) -> &'a [Port] {
        match kind {
            Kind::Machine(m) => &self.c.machine(m).unwrap().ports,
            Kind::Junction(t) => &self.c.transport(t).unwrap().ports,
        }
    }

    /// What this node can use; `None` for everything.
    fn wants(&self, f: &Factory, n: usize) -> Option<Vec<ItemId>> {
        let (e, kind, ..) = &self.nodes[n];
        let Kind::Machine(m) = kind else { return None };
        let m = self.c.machine(*m).unwrap();
        match m.kind {
            MachineKind::Storage => None,
            MachineKind::Generator => Some(m.fuels.iter().map(|f| f.item).chain(m.needs.iter().map(|n| n.0)).collect()),
            _ => {
                let recipe = f.view(self.c, *e)?.recipe.and_then(|r| self.c.recipe(r));
                Some(recipe.map_or(vec![], |r| r.inputs.iter().map(|i| i.0).collect()))
            }
        }
    }

    fn free_ports(&self, f: &Factory, kind: PortKind, flow: Option<Flow>) -> Vec<(usize, PortRef)> {
        let mut all = vec![];
        for (n, (entity, k, ..)) in self.nodes.iter().enumerate() {
            for (i, p) in self.ports(*k).iter().enumerate() {
                let port = PortRef { entity: *entity, port: i as u8 };
                if p.kind == kind && flow.is_none_or(|f| p.flow.fits(f)) && !f.port_used(port) {
                    all.push((n, port));
                }
            }
        }
        all
    }

    pub fn add_machine(&mut self) -> SiteChange {
        let machines = (0..self.c.machines.len() as u16).map(MachineId);
        // Without the pond and the shaft, what the other tests build stays as it was before
        // there were any. Pumps and shafts have a test of their own.
        let is = |m: &MachineId, name| self.c.machine(*m).unwrap().id == name;
        let machines = machines.filter(|m| {
            !is(m, "deep_shaft")
                && !is(m, "stock_pen")
                && !is(m, "stud_fold")
                && !is(m, "trencher_table")
                && !is(m, "blending_vat")
                && !is(m, "hedgeweaver")
                && (self.grid || !is(m, "millpond_wheel"))
        });
        let machines: Vec<MachineId> = machines.collect();
        let entity = self.new_id();
        // Two teams share the site.
        let team = TeamId(1 + u16::from(self.rng.below(4) == 0));
        // Once, before the search: otherwise content of more stages means fewer machines.
        if self.rng.below(100) < 45 {
            let names = ["gearbox_1", "splitter", "merger", "gearbox_1", "gearbox_1", "goods_post", "sorter"];
            let names = if self.rng.below(8) == 0 { &["programmable_sorter"] } else { &names[..] };
            let cross = self.pipes() && self.rng.below(4) == 0;
            let mut name = if cross { "pipe_cross" } else { self.pick(names).unwrap() };
            if self.grid && name.starts_with("gearbox") && self.rng.below(4) == 0 {
                name = "clutch";
            }
            return SiteChange::AddJunction { entity, kind: self.c.find_transport(name).unwrap(), team };
        }
        // Machines of the second stage are heavy.
        if self.pipes() && self.rng.below(3) == 0 {
            let kind = self.c.find_machine("water_wheel").unwrap();
            return SiteChange::AddMachine { entity, kind, deposit: None, team };
        }
        if self.grid && self.rng.below(12) == 0 {
            let names = ["millpond_wheel", "weight_tower", "millpond_wheel"];
            let kind = self.c.find_machine(self.pick(&names).unwrap()).unwrap();
            return SiteChange::AddMachine { entity, kind, deposit: None, team };
        }
        let liquids = self.pipes() && self.rng.below(2) == 0;
        loop {
            let kind = self.pick(&machines).unwrap();
            let m = self.c.machine(kind).unwrap();
            let useful = !matches!(m.kind, MachineKind::Special) || self.rng.below(4) == 0;
            if m.stage > self.stage || !useful || (liquids && m.ports.iter().all(|p| p.kind != PortKind::Pipe)) {
                continue;
            }
            let mut deposit = None;
            if m.kind == MachineKind::Extractor {
                let resource = self.c.resource(self.pick(&m.extracts).unwrap()).unwrap();
                let item = resource.item;
                if self.c.item(item).unwrap().stage > self.stage {
                    continue;
                }
                deposit = Some(Deposit { item, purity_pct: self.pick(&[50, 100, 200, 77]).unwrap() });
            }
            return SiteChange::AddMachine { entity, kind, deposit, team };
        }
    }

    fn pipes(&self) -> bool {
        self.stage > self.c.find_stage("settlement").unwrap()
    }

    pub fn set_recipe(&mut self) -> Option<SiteChange> {
        let crafters: Vec<(EntityId, MachineId)> = self
            .nodes
            .iter()
            .filter_map(|(e, k, ..)| match k {
                Kind::Machine(m) if self.c.machine(*m).unwrap().kind == MachineKind::Crafter => Some((*e, *m)),
                _ => None,
            })
            .collect();
        let (entity, machine) = self.pick(&crafters)?;
        Some(self.recipe_for(entity, machine))
    }

    fn recipe_for(&mut self, entity: EntityId, machine: MachineId) -> SiteChange {
        let all = (0..self.c.recipes.len() as u16).map(RecipeId);
        let fitting: Vec<RecipeId> = all
            .filter(|r| {
                let r = self.c.recipe(*r).unwrap();
                r.stage <= self.stage && r.machines.contains(&machine) && !gear(self.c, r.outputs[0].0)
            })
            .collect();
        SiteChange::SetRecipe { entity, recipe: self.pick(&fitting) }
    }

    pub fn add_belt(&mut self, f: &Factory) -> Option<SiteChange> {
        let outs = self.free_ports(f, PortKind::Belt, Some(Flow::Out));
        let ins = self.free_ports(f, PortKind::Belt, Some(Flow::In));
        let (n, from) = self.pick(&outs)?;
        let carries = self.nodes[n].2.clone();
        let mut to = self.pick(&ins)?;
        for _ in 0..30 {
            if to.0 != n && self.wants(f, to.0).is_none_or(|w| w.iter().any(|i| carries.contains(i))) {
                break;
            }
            to = self.pick(&ins)?;
        }
        if matches!(self.nodes[to.0].1, Kind::Junction(_)) {
            self.nodes[to.0].2.extend(carries);
        }
        let all = (0..self.c.transports.len() as u16).map(TransportId);
        let is_belt =
            |t: &TransportId| matches!(self.c.transport(*t).unwrap().kind, TransportKind::Belt | TransportKind::Lift);
        let kind = self.pick(&all.filter(is_belt).collect::<Vec<_>>())?;
        let gap = self.c.transport(kind)?.gap_ticks;
        let travel = gap + self.rng.below(self.pick_len()) as u32;
        Some(SiteChange::AddBelt { entity: self.new_id(), kind, from, to: to.1, travel, gap })
    }
    /// Mostly from where a liquid comes out to where it is needed, or to a tank.
    pub fn add_pipe(&mut self, f: &Factory) -> Option<SiteChange> {
        let outs = self.free_ports(f, PortKind::Pipe, Some(Flow::Out));
        let ins = self.free_ports(f, PortKind::Pipe, Some(Flow::In));
        let (n, from) = self.pick(&outs)?;
        let carries = self.nodes[n].2.clone();
        let mut to = self.pick(&ins)?;
        for _ in 0..30 {
            if to.0 != n && self.wants(f, to.0).is_none_or(|w| w.iter().any(|i| carries.contains(i))) {
                break;
            }
            to = self.pick(&ins)?;
        }
        if self.wants(f, to.0).is_none() {
            self.nodes[to.0].2.extend(carries);
        }
        let kind = self.c.find_transport("pipe_1")?;
        Some(SiteChange::AddPipe { entity: self.new_id(), kind, from, to: to.1, heights: (0, 0) })
    }
    fn pick_len(&self) -> u64 {
        // Mostly short, so that much happens; some longer than the wake wheel.
        match self.next % 17 {
            0 => 1500,
            1..=5 => 1,
            _ => 90,
        }
    }

    pub fn add_shaft(&mut self, f: &Factory) -> Option<SiteChange> {
        let ports = self.free_ports(f, PortKind::Shaft, None);
        let (gears, others): (Vec<_>, Vec<_>) =
            ports.into_iter().partition(|(n, _)| matches!(self.nodes[*n].1, Kind::Junction(_)));
        let (n, a) = self.pick(&gears)?;
        let ends = if self.rng.below(4) == 0 { gears } else { others };
        let own: Vec<_> = ends.into_iter().filter(|(m, _)| self.nodes[*m].3 == self.nodes[n].3).collect();
        let b = self.pick(&own)?.1;
        Some(SiteChange::AddShaft { entity: self.new_id(), kind: self.c.find_transport("shaft_1")?, a, b })
    }

    /// Mostly names what has a way to this sorter.
    /// Any guild with any master works, or none.
    fn any_craft(&mut self) -> Option<Craft> {
        let guild = *Guild::ALL.get(self.rng.below(Guild::ALL.len() as u64 + 1) as usize)?;
        let ranks = self.rng.below(6) as u8;
        let marks = (1..=ranks).try_fold(Marks::default(), |m, rank| m.with(rank, self.rng.below(3) as u8 + 1))?;
        Some(Craft { guild, marks })
    }

    fn set_filter(&mut self, entity: EntityId, most_items: u32) -> Option<SiteChange> {
        let carries = self.nodes.iter().find(|n| n.0 == entity)?.2.clone();
        // A splitter takes only shares, or anything again.
        if most_items == 0 {
            let filter = match self.rng.below(4) {
                0 => Filter::Anything {},
                _ => Filter::Share { parts: 1 + self.rng.below(8) as u8 },
            };
            return Some(SiteChange::SetFilter { entity, port: 1 + self.rng.below(3) as u8, filter });
        }
        let filter = match self.rng.below(8) {
            0 => Filter::Nothing {},
            1 | 2 => Filter::Anything {},
            3 => Filter::Unnamed {},
            4 => Filter::Overflow {},
            _ => {
                let any = self.rng.below(1 + u64::from(most_items).min(4)) + 1;
                Filter::Items { items: (0..any).filter_map(|_| self.pick(&carries)).collect() }
            }
        };
        Some(SiteChange::SetFilter { entity, port: 1 + self.rng.below(3) as u8, filter })
    }

    pub fn random(&mut self, f: &Factory) -> Option<SiteChange> {
        let nodes: Vec<EntityId> = self.nodes.iter().map(|n| n.0).collect();
        let entity = self.pick(&nodes)?;
        let ff_factory::View { inside, most_items, .. } = f.view(self.c, entity)?;
        let amount = 1 + self.rng.below(60) as u32;
        // The teams come and go. When a pin is broken, somebody soon puts it back.
        if self.rng.below(60) == 0 {
            return Some(SiteChange::Online {
                team: TeamId(1 + self.rng.below(2) as u16),
                online: self.rng.below(3) > 0,
            });
        }
        if f.view(self.c, entity)?.state == State::PinBroken && self.rng.below(3) == 0 {
            return Some(SiteChange::ResetPin { entity });
        }
        let splits = self.nodes.iter().any(|(e, k, ..)| {
            let Kind::Junction(t) = k else { return false };
            *e == entity && self.c.transport(*t).is_some_and(|t| t.kind == TransportKind::Splitter)
        });
        if (most_items > 0 || splits) && self.rng.below(2) == 0 {
            return self.set_filter(entity, most_items);
        }
        if self.pipes() && self.rng.below(60) == 0 {
            return self.add_pipe(f);
        }
        if self.rng.below(25) == 0 {
            let maker = PlayerId(self.rng.below(2) as u32 + 1);
            let Some(craft) = self.any_craft() else {
                return Some(SiteChange::Craft { entity, craft: None, maker: None });
            };
            return Some(SiteChange::Craft { entity, craft: Some(craft), maker: Some(maker) });
        }
        if self.rng.below(40) == 0 {
            let maker = PlayerId(self.rng.below(2) as u32 + 1);
            return Some(SiteChange::Learnt { maker, craft: self.any_craft()? });
        }
        if self.rng.below(20) == 0 {
            let mut lines = Lines::default();
            for _ in 0..self.rng.below(4) {
                lines = lines.with(self.rng.below(7) as usize, self.rng.below(6) as u8)?;
            }
            return Some(SiteChange::Refine { entity, lines });
        }
        if self.rng.below(25) == 0 {
            let (speed, force) = (self.rng.below(3) as u8 * 15, self.rng.below(3) as u8 * 10);
            return Some(SiteChange::Aid { entity, speed, force });
        }
        if self.rng.below(25) == 0 {
            return Some(SiteChange::Muffle { entity, on: self.rng.below(2) == 0 });
        }
        if self.rng.below(20) == 0 {
            let parts: Vec<(u8, ItemId)> = self.c.parts.iter().map(|p| (p.slot, p.item)).collect();
            let (slot, item) = self.pick(&parts)?;
            let item = (self.rng.below(4) > 0).then_some(item);
            return Some(SiteChange::SetPart { entity, slot, item });
        }
        let clutches: Vec<EntityId> = self
            .nodes
            .iter()
            .filter(|n| matches!(n.1, Kind::Junction(t) if self.c.transport(t).unwrap().kind == TransportKind::Clutch))
            .map(|n| n.0)
            .collect();
        if !clutches.is_empty() && self.rng.below(12) == 0 {
            let entity = self.pick(&clutches)?;
            return Some(match self.rng.below(3) {
                0 => SiteChange::SetSwitch { entity, on: self.rng.below(2) == 0 },
                1 => SiteChange::SetRank { entity, rank: self.rng.below(5) as u8 },
                _ => SiteChange::SetSwitch { entity, on: true },
            });
        }
        Some(match self.rng.below(38) {
            0 => self.add_machine(),
            1 | 2 => self.add_belt(f)?,
            3 | 4 => self.add_shaft(f)?,
            5 => SiteChange::Remove { entity },
            6 | 7 => SiteChange::Remove { entity: self.pick(&self.lines.clone())? },
            8 => self.set_recipe()?,
            9 => SiteChange::SetSwitch { entity, on: false },
            10 | 11 => SiteChange::SetSwitch { entity, on: true },
            32..=34 => SiteChange::SetSpeed {
                entity,
                speed: self.pick(&[1, 25, 33, 37, 50, 77, 100, 100, 101, 133, 150, 199, 250])?,
            },
            35 => SiteChange::Upgrade { entity },
            36 | 37 => SiteChange::KeyPart { entity, inside: self.rng.below(3) > 0 },
            12..=15 => {
                let s = self.pick(&inside)?;
                SiteChange::Take {
                    entity,
                    item: s.item,
                    amount: if amount.is_multiple_of(2) { s.amount } else { amount },
                }
            }
            _ => {
                let n = self.nodes.iter().position(|n| n.0 == entity)?;
                let others = self.c.items.len() - FITTED.len();
                let any = item_before(self.rng.below(others as u64) as u16);
                let item = match self.wants(f, n) {
                    Some(w) => self.pick(&w)?,
                    None => any,
                };
                SiteChange::Put { entity, item, amount }
            }
        })
    }

    /// Keeps the books after a change went through.
    pub fn done(&mut self, change: &SiteChange) {
        match change {
            SiteChange::AddMachine { entity, kind, deposit, team } => {
                self.nodes.push((*entity, Kind::Machine(*kind), deposit.iter().map(|d| d.item).collect(), *team))
            }
            SiteChange::AddJunction { entity, kind, team } => {
                self.nodes.push((*entity, Kind::Junction(*kind), vec![], *team))
            }
            SiteChange::AddBelt { entity, .. }
            | SiteChange::AddShaft { entity, .. }
            | SiteChange::AddPipe { entity, .. } => self.lines.push(*entity),
            SiteChange::Remove { entity } => {
                self.nodes.retain(|n| n.0 != *entity);
                self.lines.retain(|n| n != entity);
            }
            SiteChange::SetRecipe { entity, recipe } => {
                let outputs = recipe.and_then(|r| self.c.recipe(r)).map_or(vec![], |r| r.outputs.clone());
                if let Some(n) = self.nodes.iter_mut().find(|n| n.0 == *entity) {
                    n.2 = outputs.iter().map(|o| o.0).collect();
                }
            }
            _ => {}
        }
    }

    /// Tries a change; true if it went through.
    pub fn apply(
        &mut self,
        f: &mut Factory,
        change: Option<SiteChange>,
        each: &mut dyn FnMut(&SiteChange, Vec<Stack>),
    ) -> bool {
        let Some(change) = change else { return false };
        let Ok(out) = f.change(self.c, self.site, &change) else { return false };
        self.done(&change);
        each(&change, out);
        true
    }

    /// A mine with a chest and a crafter, both on a wheel: something that surely works,
    /// whatever the content and the dice say.
    fn heart(&mut self, f: &mut Factory, each: &mut dyn FnMut(&SiteChange, Vec<Stack>)) {
        let (c, stage) = (self.c, self.stage);
        let solid = |i: ItemId| c.item(i).unwrap().form == Form::Solid;
        let find = |fits: &dyn Fn(&Machine) -> bool| {
            let i = c.machines.iter().position(|m| m.stage <= stage && m.needs.is_empty() && fits(m));
            MachineId(i.unwrap() as u16)
        };
        let raw = |m: &Machine| m.extracts.iter().map(|r| c.resource(*r).unwrap().item).find(|i| solid(*i));
        // One that needs no pump.
        let mine = find(&|m| m.kind == MachineKind::Extractor && raw(m).is_some() && m.floods.is_none());
        let deposit = raw(c.machine(mine).unwrap()).map(|item| Deposit { item, purity_pct: 100 });
        let is_works = |r: &&Recipe| r.stage <= stage && r.inputs.iter().chain(&r.outputs).all(|i| solid(i.0));
        let recipe = c.recipes.iter().find(is_works).unwrap();
        let wheel =
            find(&|m| m.kind == MachineKind::Generator && matches!(m.source, Some(Source::Water | Source::Wind)));
        let chest = find(&|m| {
            let belt = m.ports.iter().any(|p| p.kind == PortKind::Belt);
            m.kind == MachineKind::Storage && belt && m.id != "blending_vat"
        });
        let [w, g, m, k, b] = std::array::from_fn(|_| self.new_id());
        let port = |entity, machine: MachineId, kind| {
            let ports = &c.machine(machine).unwrap().ports;
            PortRef { entity, port: ports.iter().position(|p| p.kind == kind).unwrap() as u8 }
        };
        let name = |name: &str| c.find_transport(name).unwrap();
        let (shaft, belt) = (name("shaft_1"), name("belt_1"));
        let gap = c.transport(belt).unwrap().gap_ticks;
        let gear = |port| PortRef { entity: g, port };
        let crafter = recipe.machines[0];
        let team = TeamId(1);
        for change in [
            SiteChange::Online { team, online: true },
            SiteChange::Online { team: TeamId(2), online: true },
            SiteChange::AddMachine { entity: w, kind: wheel, deposit: None, team },
            SiteChange::AddJunction { entity: g, kind: name("gearbox_1"), team },
            SiteChange::AddMachine { entity: m, kind: mine, deposit, team },
            SiteChange::AddMachine { entity: k, kind: crafter, deposit: None, team },
            SiteChange::AddMachine { entity: b, kind: chest, deposit: None, team },
            SiteChange::SetRecipe { entity: k, recipe: c.find_recipe(&recipe.id) },
            SiteChange::AddShaft { entity: self.new_id(), kind: shaft, a: port(w, wheel, PortKind::Shaft), b: gear(0) },
            SiteChange::AddShaft { entity: self.new_id(), kind: shaft, a: gear(1), b: port(m, mine, PortKind::Shaft) },
            SiteChange::AddShaft {
                entity: self.new_id(),
                kind: shaft,
                a: gear(2),
                b: port(k, crafter, PortKind::Shaft),
            },
            SiteChange::AddBelt {
                entity: self.new_id(),
                kind: belt,
                from: port(m, mine, PortKind::Belt),
                to: port(b, chest, PortKind::Belt),
                travel: 5 * gap,
                gap,
            },
        ] {
            assert!(self.apply(f, Some(change.clone()), each), "{change:?}");
        }
    }

    /// The same with liquids: water from an intake goes through a tank into a vat, and what
    /// comes out of that and of a kiln goes into tanks of their own, for the tar through a cross.
    fn wet_heart(&mut self, f: &mut Factory, each: &mut dyn FnMut(&SiteChange, Vec<Stack>)) {
        let c = self.c;
        let machine = |name: &str| c.find_machine(name).unwrap();
        let line = |name: &str| c.find_transport(name).unwrap();
        let water = c.find_item("water").unwrap();
        let port = |entity, name: &str, kind, flow| {
            let ports = &c.machine(machine(name)).unwrap().ports;
            PortRef { entity, port: ports.iter().position(|p| p.kind == kind && p.flow == flow).unwrap() as u8 }
        };
        let team = TeamId(1);
        let names = [
            "water_wheel",
            "water_wheel",
            "water_intake",
            "boiling_vat",
            "kiln",
            "cistern",
            "cistern",
            "cistern",
            "coal_engine",
        ];
        let ids = names.map(|_| self.new_id());
        for (entity, name) in ids.into_iter().zip(names) {
            let deposit = (name == "water_intake").then_some(Deposit { item: water, purity_pct: 100 });
            let change = SiteChange::AddMachine { entity, kind: machine(name), deposit, team };
            assert!(self.apply(f, Some(change), each), "{name}");
        }
        let [wheel, wheel_2, intake, vat, kiln, tank, waste, tar, engine] = ids;
        let is_wet = |list: &Amounts| list.iter().any(|i| c.item(i.0).unwrap().form == Form::Liquid);
        let uses_water = |r: &&Recipe| {
            r.machines.contains(&machine("boiling_vat")) && r.inputs.iter().any(|i| i.0 == water) && is_wet(&r.outputs)
        };
        let boils: Vec<RecipeId> = c.recipes.iter().filter(uses_water).filter_map(|r| c.find_recipe(&r.id)).collect();
        let boil = self.pick(&boils);
        let fuel = c.machine(machine("coal_engine")).unwrap().fuels[0].item;
        let (gear, cross, branch) = (self.new_id(), self.new_id(), self.new_id());
        let mut changes = vec![
            SiteChange::AddJunction { entity: cross, kind: line("pipe_cross"), team },
            SiteChange::AddJunction { entity: branch, kind: line("pipe_cross"), team },
            SiteChange::Put { entity: engine, item: fuel, amount: 20 },
            SiteChange::SetRecipe { entity: vat, recipe: boil },
            SiteChange::SetRecipe { entity: kiln, recipe: c.find_recipe("coke") },
            SiteChange::AddJunction { entity: gear, kind: line("gearbox_1"), team },
        ];
        let ends = [(wheel, "water_wheel"), (intake, "water_intake"), (vat, "boiling_vat"), (engine, "coal_engine")];
        for ((entity, name), gear_port) in ends.into_iter().zip(0..) {
            let flow = if entity == wheel || entity == engine { Flow::Out } else { Flow::In };
            let (a, b) = (PortRef { entity: gear, port: gear_port }, port(entity, name, PortKind::Shaft, flow));
            changes.push(SiteChange::AddShaft { entity: self.new_id(), kind: line("shaft_1"), a, b });
        }
        changes.push(SiteChange::AddShaft {
            entity: self.new_id(),
            kind: line("shaft_1"),
            a: port(wheel_2, "water_wheel", PortKind::Shaft, Flow::Out),
            b: port(kiln, "kiln", PortKind::Shaft, Flow::In),
        });
        for (from, name, to, to_name) in [
            (intake, "water_intake", tank, "cistern"),
            (tank, "cistern", branch, ""),
            (branch, "", vat, "boiling_vat"),
            (branch, "", engine, "coal_engine"),
            (vat, "boiling_vat", waste, "cistern"),
            (kiln, "kiln", cross, ""),
            (cross, "", tar, "cistern"),
        ] {
            let end = |entity, name, flow, side| match name {
                "" => PortRef { entity, port: side },
                _ => port(entity, name, PortKind::Pipe, flow),
            };
            let side = if to == engine { 2 } else { 1 };
            let (from, to) = (end(from, name, Flow::Out, side), end(to, to_name, Flow::In, 0));
            changes.push(SiteChange::AddPipe {
                entity: self.new_id(),
                kind: line("pipe_1"),
                from,
                to,
                heights: (0, 0),
            });
        }
        for change in changes {
            assert!(self.apply(f, Some(change.clone()), each), "{change:?}");
        }
    }

    /// Builds a factory of about `size` machines and junctions, with goods in them.
    pub fn build(&mut self, f: &mut Factory, size: usize, each: &mut dyn FnMut(&SiteChange, Vec<Stack>)) {
        self.heart(f, each);
        if self.pipes() {
            self.wet_heart(f, each);
        }
        for _ in 0..size {
            let c = self.add_machine();
            self.apply(f, Some(c.clone()), each);
            if let SiteChange::AddMachine { entity, kind, .. } = c {
                if self.c.machine(kind).unwrap().kind == MachineKind::Crafter {
                    let c = self.recipe_for(entity, kind);
                    self.apply(f, Some(c), each);
                }
            }
        }
        for i in 0..size * 3 {
            if i % 3 > 0 {
                let c = self.add_belt(f);
                self.apply(f, c, each);
            }
            let c = self.add_shaft(f);
            self.apply(f, c, each);
            // With many, all hang together, and only one liquid flows.
            if self.pipes() && i % 60 == 0 {
                let c = self.add_pipe(f);
                self.apply(f, c, each);
            }
        }
        self.feed(f, each);
    }

    /// Fills every machine and burner and puts all pins back, so that much happens whatever
    /// the content says.
    pub fn feed(&mut self, f: &mut Factory, each: &mut dyn FnMut(&SiteChange, Vec<Stack>)) {
        for n in 0..self.nodes.len() {
            let entity = self.nodes[n].0;
            self.apply(f, Some(SiteChange::ResetPin { entity }), each);
            for item in self.wants(f, n).unwrap_or_default() {
                let amount = self.c.item(item).unwrap().stack;
                self.apply(f, Some(SiteChange::Put { entity, item, amount }), each);
            }
        }
    }
}
