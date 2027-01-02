//! One site: what is built on it, and how it changes.

use crate::belt::{Belt, LONGEST_TRAVEL};
use crate::drain;
use crate::fields;
use crate::look::rules;
use crate::node::{
    boosts, effects, fastest, fits, needed, Aid, Clutch, Engine, Feed, Floor, Grade, Job, Junction, Kind, Leaving,
    Node, Part, Pump, Run, Slots, Store, Tank, Tower, Turn, What, Works, MOST_EXITS, MOST_RANK, MOST_SHARE, MOST_SPEED,
    MOST_WATER, NONE,
};
use crate::pipes::Main;
use crate::power::{Net, Pin};
use crate::share::Share;
use crate::signals;
use crate::slab::Slab;
use crate::tally::Tally;
use ff_api::{
    fits_label, Deposit, EntityId, Filter, PlayerId, PortRef, Refusal, Signal, SiteChange, Stack, TeamId,
    MOST_ARRANGED, MOST_LIMITS,
};
use ff_base::TICKS_PER_SECOND;
use ff_content::{
    Content, Craft, Flow, Form, Guild, ItemId, Lines, Machine, MachineId, MachineKind, Port, PortKind, RecipeId,
    Source, Transport, TransportId, TransportKind, EXTRA_POINTS, REFINE_LINES,
};
use std::collections::{BTreeMap, BTreeSet};

/// Power, speed and tier, all in percent.
const FULL: u64 = 100 * 100 * 100;
/// Work of one extracted item: a tick does `FULL` times the items per minute times the
/// purity in percent.
const ITEM_WORK: u64 = 1200 * 100 * FULL;
/// No real deposit is richer than this.
const RICHEST_PCT: u16 = 1000;

#[derive(Clone)]
pub enum Built {
    /// A machine or junction, by its place in `nodes`.
    Node(u32),
    /// `at` is the place in `floor.belts`.
    Belt {
        at: u32,
        kind: TransportId,
        from: PortRef,
        to: PortRef,
    },
    Shaft {
        kind: TransportId,
        a: PortRef,
        b: PortRef,
    },
    Pipe {
        kind: TransportId,
        from: PortRef,
        to: PortRef,
        /// Of both ends, in millimetres.
        heights: (i32, i32),
    },
}

/// Places in the lists depend on the order of building. Nothing that can be seen from
/// outside may depend on them: what is written goes by entity.
#[derive(Clone, Default)]
pub struct Site {
    pub built: BTreeMap<EntityId, Built>,
    /// The line at each port in use.
    pub ports: BTreeMap<PortRef, EntityId>,
    pub nodes: Slab<Node>,
    pub nets: Slab<Net>,
    pub mains: Slab<Main>,
    /// The main of each opening that has a pipe. See `pipes.rs`.
    pub mains_at: BTreeMap<PortRef, u32>,
    /// While a site is read, pipes are laid without looking at the liquids: they are looked at
    /// once, when all pipes lie.
    pub loading: bool,
    pub floor: Floor,
    /// Runs that ended in the last tick. News, not part of the state.
    pub finished: BTreeMap<(MachineId, RecipeId), u32>,
    /// What each thing on a signal rope hangs on, or a watcher watches. Never an empty set.
    pub ropes: BTreeMap<EntityId, BTreeSet<EntityId>>,
    pub wiring: Option<signals::Wiring>,
    /// Teams with somebody in the game.
    pub online: BTreeSet<TeamId>,
}

/// A change that has been checked completely and can't fail any more.
pub enum Plan {
    Arrange(u32, Vec<ItemId>),
    Limit(u32, Option<ItemId>, Option<u32>),
    Label(u32, String),
    Drain(u32, Vec<drain::Move>),
    Node(EntityId, Box<Node>),
    Part(u32, Slots, Box<What>),
    Belt {
        entity: EntityId,
        kind: TransportId,
        ends: [End; 2],
        travel: u32,
        gap: u32,
    },
    Shaft {
        entity: EntityId,
        kind: TransportId,
        ends: [End; 2],
    },
    Pipe {
        entity: EntityId,
        kind: TransportId,
        ends: [End; 2],
        heights: (i32, i32),
    },
    Remove(EntityId),
    Beside(EntityId, Vec<EntityId>),
    /// Old id, new id, kind, travel, gap.
    Relay(EntityId, EntityId, TransportId, u32, u32),
    /// The old belt, the junction, the two belts in its place, and their travel times.
    Split {
        old: EntityId,
        node: Box<Node>,
        halves: [(EntityId, u32); 2],
        ports: [PortRef; 2],
        slots: [usize; 2],
    },
    TakeBelt(u32, Stack),
    /// Node, what it becomes, and the goods that don't fit into it.
    Refit(u32, Box<Node>, Vec<Stack>),
    Recipe(u32, Box<Works>),
    Switch(u32, bool),
    /// From, to, and whether it is tied.
    Wire(EntityId, EntityId, bool),
    Signal(u32, Signal),
    Rank(u32, u8),
    Speed(u32, Box<Works>),
    Grade(u32, Grade, Box<What>),
    Aid(u32, Aid, Box<What>),
    Water(u32, u8),
    Muffle(u32, bool, Box<What>),
    Craft(Vec<(u32, Option<Craft>)>, Option<PlayerId>),
    Refine(u32, Lines, Box<What>),
    Pin(u32),
    BreakPin(u32),
    Online(TeamId, bool),
    /// Node and number of the exit.
    Filter {
        node: u32,
        exit: usize,
        filter: Filter,
        splits: bool,
    },
    Take(u32, Stack),
    Put(u32, Stack),
    /// Of its tank. Into it with `false`.
    Pour(u32, Stack, bool),
}

/// A port, its node, and its number among the belt ports of the same direction.
#[derive(Clone, Copy)]
pub struct End {
    port: PortRef,
    node: u32,
    slot: usize,
}

pub fn ports_of(content: &Content, kind: Kind) -> &[Port] {
    match kind {
        Kind::Machine(id) => content.machine(id).map_or(&[], |m| &m.ports),
        Kind::Junction(id) => content.transport(id).map_or(&[], |t| &t.ports),
    }
}

/// The amounts of a recipe, with an item that is listed twice added up.
/// The gap of a belt is that of its kind, or the closer one of a belt that a carter lays.
fn gap_fits(content: &Content, kind: &Transport, gap: u32) -> bool {
    let carters = content.guild(Guild::Carters {});
    kind.gap_ticks == gap || carters.is_some_and(|g| g.belt_gaps(kind.gap_ticks).contains(&gap))
}

fn parts(content: &Content, amounts: &[(ItemId, u32)], ticks: u64) -> Vec<Part> {
    let mut sums: Vec<(ItemId, u32)> = vec![];
    for (item, n) in amounts {
        match sums.iter_mut().find(|s| s.0 == *item) {
            Some(s) => s.1 = s.1.saturating_add(*n),
            None => sums.push((*item, *n)),
        }
    }
    sums.into_iter().map(|(item, n)| Part::new(content, item, n).lasting(ticks, 1)).collect()
}

/// Without anything to do.
pub fn works(watts: u32) -> Works {
    Works {
        recipe: None,
        turns: vec![],
        turn: 0,
        pattern: false,
        deposit: None,
        inputs: vec![],
        outputs: vec![],
        work: 0,
        rate: 0,
        gain: 100,
        free_every: 0,
        runs: 0,
        extra_every: 0,
        extras: 0,
        total: 0,
        care: None,
        watts,
        draw: watts,
        speed: 100,
        job: Job::Idle,
        run: Run::default(),
        share: Share::default(),
        made: Tally::default(),
    }
}

fn deposit_of(node: &Node) -> Option<Deposit> {
    match &node.what {
        What::Works(w) => w.deposit,
        _ => None,
    }
}

/// What a new machine does. `NotPossibleHere` when it can't do it: nothing brings a solid
/// second supply yet, and nothing carries away what is left of a fuel.
pub fn machine(content: &Content, m: &Machine, kind: Kind, deposit: Option<Deposit>) -> Result<What, Refusal> {
    let liquid = |i: ItemId| flows_or_lies(content, i) && !is_solid(content, i);
    if m.kind != MachineKind::Generator && !m.needs.is_empty() {
        return Err(Refusal::NotPossibleHere {});
    }
    // What a fuel leaves goes out over a belt.
    let belt_out = m.ports.iter().any(|p| p.kind == PortKind::Belt && p.flow == Flow::Out);
    // Nor may it be something the engine burns itself: it is counted as one thing only.
    let burnt = |i: ItemId| m.fuels.iter().any(|f| f.item == i) || m.needs.iter().any(|n| n.0 == i);
    let mut left = m.fuels.iter().flat_map(|f| &f.leaves);
    let carried = left.all(|l| belt_out && is_solid(content, l.item) && !burnt(l.item));
    if m.needs.iter().any(|n| !liquid(n.0)) || !carried {
        return Err(Refusal::NotPossibleHere {});
    }
    Ok(match m.kind {
        MachineKind::Extractor => What::Works(extractor(content, m, deposit.ok_or(Refusal::NotPossibleHere {})?)?),
        MachineKind::Crafter => What::Works(crafter(content, m, kind, None)?),
        MachineKind::Generator => {
            let mut fuels: Vec<_> = m.fuels.iter().filter(|f| flows_or_lies(content, f.item)).collect();
            fuels.sort_by_key(|f| f.item);
            fuels.dedup_by_key(|f| f.item);
            fuels.truncate(usize::from(u8::MAX));
            let hungriest = m.tiers.iter().map(|t| u64::from(t.power_pct)).fold(100, u64::max);
            let times = || fuels.iter().map(|f| f.ticks.max(1));
            let (shortest, longest) = (times().min().unwrap_or(1), times().max().unwrap_or(1));
            let need = |(item, per_min): &(ItemId, u32)| {
                let part = Part::new(content, *item, needed(*per_min, longest));
                (part.lasting(u64::from(shortest) * 100, hungriest), *per_min)
            };
            let (mut outputs, mut leaves): (Vec<Part>, Vec<Leaving>) = (vec![], vec![]);
            for (i, f) in fuels.iter().enumerate() {
                for l in &f.leaves {
                    let output = outputs.iter().position(|p| p.item == l.item).unwrap_or_else(|| {
                        outputs.push(Part::new(content, l.item, l.amount));
                        outputs.len() - 1
                    });
                    // Room for two loads of whichever fuel leaves the most.
                    outputs[output].limit = outputs[output].limit.max(l.amount.saturating_mul(2));
                    let (fuel, output) = (i as u8, output as u8);
                    leaves.push(Leaving { fuel, output, amount: l.amount, per_fuel: l.per_fuel.max(1), burnt: 0 });
                }
            }
            What::Engine(Engine {
                outputs,
                leaves,
                watts: m.generates_w,
                burns: 100,
                needs: m.needs.iter().map(need).collect(),
                free: m.source != Some(Source::Fuel) && m.fuels.is_empty(),
                fuels: fuels
                    .iter()
                    .map(|f| {
                        (Part::new(content, f.item, 1).lasting(u64::from(f.ticks) * 100, hungriest), f.ticks.max(1))
                    })
                    .collect(),
                burning: None,
                run: Run::default(),
            })
        }
        MachineKind::Storage => storage(m),
        MachineKind::PowerStorage => tower(m),
        MachineKind::Special => What::Nothing,
    })
}

/// Would a factory take this machine? For whoever looks before asking for one; what lies
/// under a machine that digs is for them to find.
pub fn takes(content: &Content, id: MachineId) -> Result<(), Refusal> {
    let m = content.machine(id).ok_or(Refusal::NoSuchThing {})?;
    match m.kind {
        MachineKind::Extractor => Ok(()),
        _ => machine(content, m, Kind::Machine(id), None).map(|_| ()),
    }
}

/// The same for a machine in a save that can't do its work any more: it stands still.
pub fn idle_machine(m: &Machine, deposit: Option<Deposit>) -> What {
    match m.kind {
        MachineKind::Extractor | MachineKind::Crafter => What::Works(Works { deposit, ..works(m.power_w) }),
        MachineKind::Generator => What::Engine(Engine {
            watts: 0,
            burns: 100,
            free: false,
            fuels: vec![],
            needs: vec![],
            outputs: vec![],
            leaves: vec![],
            burning: None,
            run: Run::default(),
        }),
        MachineKind::Storage => storage(m),
        MachineKind::PowerStorage => tower(m),
        MachineKind::Special => What::Nothing,
    }
}

/// These held nothing at first and became stores later: see [`Store::later`].
const STORES_SINCE: [&str; 4] = ["rail_station", "river_dock", "goose_pen", "kennel"];

fn tower(m: &Machine) -> What {
    What::Tower(Tower {
        most: u64::from(m.stores_kj) * 1000 * TICKS_PER_SECOND,
        max_in: m.max_in_w,
        max_out: m.max_out_w,
        inflow: m.generates_w,
        ..Tower::default()
    })
}

fn storage(m: &Machine) -> What {
    match m.slots {
        0 if m.tank_l > 0 => What::Tank(Tank { litres: m.tank_l, ..Tank::default() }),
        slots => {
            let later = STORES_SINCE.contains(&m.id.as_str());
            let tank = Tank { litres: m.tank_l, ..Tank::default() };
            What::Store(Store {
                slots,
                items: vec![],
                later,
                draw: m.power_w,
                tank,
                order: vec![],
                limits: vec![],
                label: String::new(),
            })
        }
    }
}

pub fn junction(t: &Transport) -> Option<What> {
    match t.kind {
        TransportKind::Splitter | TransportKind::Merger | TransportKind::Sorter => {
            let exits = t.ports.iter().filter(|p| p.kind == PortKind::Belt && p.flow == Flow::Out).count();
            (exits <= MOST_EXITS)
                .then(|| What::Junction(Junction::new(exits, t.kind == TransportKind::Sorter, t.priority)))
        }
        // A junction with one way on, which keeps nothing: goods stay on the belts.
        TransportKind::Post => Some(What::Junction(Junction { post: true, ..Junction::new(1, false, false) })),
        TransportKind::Gearbox => Some(What::Nothing),
        TransportKind::Clutch => Some(What::Clutch(Clutch::default())),
        TransportKind::Pump => {
            let port = |flow| t.ports.iter().position(|p| p.kind == PortKind::Pipe && p.flow == flow);
            let (inlet, outlet) = (port(Flow::In)? as u8, port(Flow::Out)? as u8);
            let (most, watts, lift_mm) = (t.litres_per_min / 60, t.power_w, t.lift_mm);
            Some(What::Pump(Pump { inlet, outlet, most, watts, lift_mm, ..Pump::default() }))
        }
        // Like a tank without any room.
        TransportKind::PipeCross => Some(What::Tank(Tank::default())),
        TransportKind::Lever => Some(What::Lever),
        TransportKind::Sensor => Some(What::Watcher(Signal::Full {})),
        TransportKind::Gate => Some(What::Gate(Signal::All {})),
        _ => None,
    }
}

pub fn crafter(content: &Content, machine: &Machine, kind: Kind, recipe: Option<RecipeId>) -> Result<Works, Refusal> {
    let Some(id) = recipe else { return Ok(works(machine.power_w)) };
    let r = content.recipe(id).ok_or(Refusal::NoSuchThing {})?;
    let known = |list: &[(ItemId, u32)]| list.iter().all(|(i, _)| flows_or_lies(content, *i));
    let fits = r.machines.iter().any(|m| Kind::Machine(*m) == kind) && machine.needs.is_empty();
    if !fits || !known(&r.inputs) || !known(&r.outputs) {
        return Err(Refusal::NotPossibleHere {});
    }
    let fastest = u64::from(MOST_SPEED) * u64::from(best_tier(machine));
    let quickest = u64::from(r.ticks) * 100 * 100 / fastest;
    Ok(Works {
        recipe,
        pattern: machine.pattern > 1,
        inputs: parts(content, &r.inputs, quickest),
        outputs: parts(content, &r.outputs, quickest),
        work: u64::from(r.ticks.max(1)) * FULL,
        rate: 1,
        ..works(r.power_w.unwrap_or(machine.power_w))
    })
}

/// A crafter that works through several recipes in turn. It keeps the inputs of all of
/// them, and each run takes and makes what its own recipe says.
pub fn pattern(content: &Content, machine: &Machine, kind: Kind, chosen: &[RecipeId]) -> Result<Works, Refusal> {
    let mut each = vec![];
    for id in chosen {
        each.push(crafter(content, machine, kind, Some(*id))?);
    }
    if each.len() < 2 {
        return Ok(each.pop().unwrap_or_else(|| works(machine.power_w)));
    }
    let union = |side: fn(&Works) -> &Vec<Part>| {
        let mut all: Vec<Part> = vec![];
        for p in each.iter().flat_map(side) {
            match all.iter_mut().find(|a| a.item == p.item) {
                Some(a) => (a.limit, a.most) = (a.limit.max(p.limit), a.most.max(p.per)),
                None => all.push(Part { most: p.per, ..p.clone() }),
            }
        }
        // By item, so that the order doesn't depend on whose turn it is: a save starts there.
        all.sort_unstable_by_key(|p| p.item);
        all
    };
    let (inputs, outputs) = (union(|w| &w.inputs), union(|w| &w.outputs));
    let amounts = |all: &[Part], own: &[Part]| {
        all.iter().map(|a| own.iter().find(|p| p.item == a.item).map_or(0, |p| p.per)).collect()
    };
    let turns = each.iter().filter_map(|w| {
        let (takes, makes) = (amounts(&inputs, &w.inputs), amounts(&outputs, &w.outputs));
        Some(Turn { recipe: w.recipe?, takes, makes, work: w.work })
    });
    let turns = turns.collect();
    let mut new = Works { turns, inputs, outputs, rate: 1, pattern: true, ..works(machine.power_w) };
    new.take_turn(0);
    Ok(new)
}

/// The speed of its best tier, in percent of the plain machine.
fn best_tier(m: &Machine) -> u32 {
    m.tiers.iter().map(|t| t.speed_pct).fold(100, u32::max)
}

fn extractor(content: &Content, machine: &Machine, deposit: Deposit) -> Result<Works, Refusal> {
    content.item(deposit.item).ok_or(Refusal::NoSuchThing {})?;
    if deposit.purity_pct == 0 || deposit.purity_pct > RICHEST_PCT {
        return Err(Refusal::Invalid {});
    }
    let known = machine.extracts.iter().any(|r| content.resource(*r).is_some_and(|r| r.item == deposit.item));
    if !known || !flows_or_lies(content, deposit.item) {
        return Err(Refusal::NotPossibleHere {});
    }
    let rate = u64::from(machine.extract_per_min) * u64::from(deposit.purity_pct);
    // As many items per run as needed for a run to last a tick even at the highest speed.
    let fastest = u64::from(MOST_SPEED) * u64::from(best_tier(machine));
    let per = (rate * 100 * fastest).div_ceil(ITEM_WORK).max(1);
    let quickest = per * ITEM_WORK / (rate * 100 * fastest).max(1);
    let part = |item, per: u64| Part::new(content, item, per as u32).lasting(quickest, 1);
    let mut outputs = vec![part(deposit.item, per)];
    outputs.extend(machine.floods.map(|f| part(f.item, per * u64::from(f.litres_per_item))));
    Ok(Works { deposit: Some(deposit), outputs, work: per * ITEM_WORK, rate, ..works(machine.power_w) })
}

pub fn is_solid(content: &Content, item: ItemId) -> bool {
    content.item(item).is_some_and(|i| i.form == Form::Solid)
}

/// Solids go over belts and liquids through pipes. Nothing carries gases yet.
pub fn flows_or_lies(content: &Content, item: ItemId) -> bool {
    content.item(item).is_some_and(|i| i.form != Form::Gas)
}

impl Site {
    pub fn tick(&mut self, content: &Content) {
        self.finished.clear();
        self.turn_season(content);
        self.field_day(content);
        self.settle(content);
        if self.step_signals(content) {
            self.settle(content);
        }
        let list = self.floor.clock.begin();
        for &n in &list {
            if self.floor.clock.due(n) {
                let next = self.nodes[n].act(content, &mut self.floor);
                if let (Some(recipe), Kind::Machine(machine)) = (self.floor.finished.take(), self.nodes[n].kind) {
                    *self.finished.entry((machine, recipe)).or_default() += 1;
                    self.harvested(content, n, recipe);
                }
                self.floor.clock.call(n, next);
            }
        }
        self.floor.clock.end(list);
        self.weigh_due(content);
        self.share_out(content);
    }

    /// Before the tick with which a season begins: fields, wheels and sails change their pace.
    /// Work already done stays done.
    fn turn_season(&mut self, content: &Content) {
        let next = self.floor.clock.now + 1;
        if content.season_ticks().is_none_or(|long| !next.is_multiple_of(long)) {
            return;
        }
        let nodes: Vec<u32> = self
            .built
            .values()
            .filter_map(|b| match b {
                Built::Node(n) => Some(*n),
                _ => None,
            })
            .collect();
        for n in nodes {
            self.nodes[n].fit(content, next);
            let net = self.nodes[n].net;
            match self.nodes[n].what {
                // Its force may have changed: the network is weighed again.
                What::Engine(_) | What::Tower(_) if net != NONE => self.touch(net),
                _ => self.repace(n),
            }
            self.floor.clock.call(n, next);
        }
    }

    /// How much of its water the river gives this node; `None` for all that no water turns.
    pub(crate) fn water_of(&self, content: &Content, n: u32) -> Option<u8> {
        let node = &self.nodes[n];
        let Kind::Machine(id) = node.kind else { return None };
        let turned = content.machine(id).is_some_and(|m| matches!(m.source, Some(Source::Water | Source::Hand)));
        (turned && matches!(node.what, What::Engine(_) | What::Tower(_))).then_some(node.water)
    }

    pub(crate) fn room(&self, content: &Content, entity: EntityId, item: ItemId) -> Option<u32> {
        match &self.nodes[self.node(entity).ok()?].what {
            What::Store(s) => Some(s.room(content, item)),
            _ => None,
        }
    }

    pub(crate) fn node(&self, entity: EntityId) -> Result<u32, Refusal> {
        match self.built.get(&entity) {
            Some(Built::Node(n)) => Ok(*n),
            Some(_) => Err(Refusal::NotPossibleHere {}),
            None => Err(Refusal::NoSuchThing {}),
        }
    }

    fn end(&self, content: &Content, port: PortRef, kind: PortKind, flow: Option<Flow>) -> Result<End, Refusal> {
        let node = match self.built.get(&port.entity) {
            Some(Built::Node(n)) => *n,
            Some(_) => return Err(Refusal::WrongPort {}),
            None => return Err(Refusal::NoSuchThing {}),
        };
        let ports = ports_of(content, self.nodes[node].kind);
        let at = usize::from(port.port);
        let p = ports.get(at).ok_or(Refusal::WrongPort {})?;
        if p.kind != kind || flow.is_some_and(|f| !p.flow.fits(f)) {
            return Err(Refusal::WrongPort {});
        }
        if self.ports.contains_key(&port) {
            return Err(Refusal::PortTaken {});
        }
        let slot = ports[..at].iter().filter(|o| o.kind == p.kind && o.flow == p.flow).count();
        Ok(End { port, node, slot })
    }

    /// A belt with any `gap`: one from a save keeps the speed it was built with.
    pub fn belt(
        &self,
        content: &Content,
        entity: EntityId,
        kind: TransportId,
        [from, to]: [PortRef; 2],
        travel: u32,
        gap: u32,
    ) -> Result<Plan, Refusal> {
        if !matches!(
            content.transport(kind).ok_or(Refusal::NoSuchThing {})?.kind,
            TransportKind::Belt | TransportKind::Lift
        ) {
            return Err(Refusal::NotPossibleHere {});
        }
        if self.built.contains_key(&entity) || gap == 0 || travel < gap || travel > LONGEST_TRAVEL {
            return Err(Refusal::Invalid {});
        }
        let ends = [
            self.end(content, from, PortKind::Belt, Some(Flow::Out))?,
            self.end(content, to, PortKind::Belt, Some(Flow::In))?,
        ];
        Ok(Plan::Belt { entity, kind, ends, travel, gap })
    }

    /// Everything that can be wrong with a change is found here.
    pub fn plan(&self, content: &Content, change: &SiteChange) -> Result<Plan, Refusal> {
        let unused = |e: &EntityId| if self.built.contains_key(e) { Err(Refusal::Invalid {}) } else { Ok(()) };
        match change {
            SiteChange::AddMachine { entity, kind, deposit, team } => {
                unused(entity)?;
                let m = content.machine(*kind).ok_or(Refusal::NoSuchThing {})?;
                if deposit.is_some() && m.kind != MachineKind::Extractor {
                    return Err(Refusal::Invalid {});
                }
                let kind = Kind::Machine(*kind);
                let what = machine(content, m, kind, *deposit)?;
                Ok(Plan::Node(*entity, Box::new(new_node(content, *entity, kind, *team, what))))
            }
            SiteChange::AddJunction { entity, kind, team } => {
                unused(entity)?;
                let t = content.transport(*kind).ok_or(Refusal::NoSuchThing {})?;
                // Sides with a rank don't work yet.
                let what = junction(t).ok_or(Refusal::NotPossibleHere {})?;
                Ok(Plan::Node(*entity, Box::new(new_node(content, *entity, Kind::Junction(*kind), *team, what))))
            }
            SiteChange::AddBelt { entity, kind, from, to, travel, gap } => {
                if content.transport(*kind).is_some_and(|t| !gap_fits(content, t, *gap)) {
                    return Err(Refusal::Invalid {});
                }
                self.belt(content, *entity, *kind, [*from, *to], *travel, *gap)
            }
            SiteChange::Relay { entity, new, kind, travel, gap } => {
                unused(new)?;
                let Some(Built::Belt { at, kind: old, .. }) = self.built.get(entity) else {
                    return Err(Refusal::NoSuchThing {});
                };
                let t = content.transport(*kind).ok_or(Refusal::NoSuchThing {})?;
                if content.transport(*old).is_none_or(|o| o.kind != t.kind) {
                    return Err(Refusal::NotPossibleHere {});
                }
                if !gap_fits(content, t, *gap) || *gap == 0 || !(*gap..=LONGEST_TRAVEL).contains(travel) {
                    return Err(Refusal::Invalid {});
                }
                if !self.floor.belts[*at].fits(*travel, *gap) {
                    return Err(Refusal::NoRoom {});
                }
                Ok(Plan::Relay(*entity, *new, *kind, *travel, *gap))
            }
            SiteChange::Split {
                entity,
                junction: at,
                kind,
                inlet,
                outlet,
                first,
                second,
                travel_first,
                travel_second,
            } => {
                unused(at)?;
                unused(first)?;
                unused(second)?;
                if at == first || at == second || first == second {
                    return Err(Refusal::Invalid {});
                }
                let Some(Built::Belt { at: belt, .. }) = self.built.get(entity) else {
                    return Err(Refusal::NoSuchThing {});
                };
                let belt = &self.floor.belts[*belt];
                let good = |t: &u32| (belt.gap..=LONGEST_TRAVEL).contains(t);
                if !good(travel_first) || !good(travel_second) {
                    return Err(Refusal::Invalid {});
                }
                let t = content.transport(*kind).ok_or(Refusal::NoSuchThing {})?;
                let what = junction(t).ok_or(Refusal::NotPossibleHere {})?;
                let team = self.nodes[belt.from].team;
                let node = new_node(content, *at, Kind::Junction(*kind), team, what);
                // Which of the junction's belt entrances and exits these ports are.
                let slot = |port: u8, flow| {
                    let ports = ports_of(content, node.kind);
                    let p = ports.get(usize::from(port)).ok_or(Refusal::WrongPort {})?;
                    if p.kind != PortKind::Belt || p.flow != flow {
                        return Err(Refusal::WrongPort {});
                    }
                    let same = |q: &&Port| q.kind == PortKind::Belt && q.flow == flow;
                    Ok(ports[..usize::from(port)].iter().filter(same).count())
                };
                let slots = [slot(*inlet, Flow::In)?, slot(*outlet, Flow::Out)?];
                let ports = [PortRef { entity: *at, port: *inlet }, PortRef { entity: *at, port: *outlet }];
                let halves = [(*first, *travel_first), (*second, *travel_second)];
                Ok(Plan::Split { old: *entity, node: Box::new(node), halves, ports, slots })
            }
            SiteChange::Refit { entity, kind } => {
                let n = self.node(*entity)?;
                let (node, out) = self.refitted(content, n, *kind)?;
                Ok(Plan::Refit(n, Box::new(node), out))
            }
            SiteChange::AddShaft { entity, kind, a, b } => {
                unused(entity)?;
                if content.transport(*kind).ok_or(Refusal::NoSuchThing {})?.kind != TransportKind::Shaft {
                    return Err(Refusal::NotPossibleHere {});
                }
                let ends =
                    [self.end(content, *a, PortKind::Shaft, None)?, self.end(content, *b, PortKind::Shaft, None)?];
                if a == b {
                    return Err(Refusal::WrongPort {});
                }
                if self.nodes[ends[0].node].team != self.nodes[ends[1].node].team {
                    return Err(Refusal::NotYours {});
                }
                Ok(Plan::Shaft { entity: *entity, kind: *kind, ends })
            }
            SiteChange::AddPipe { entity, kind, from, to, heights } => {
                unused(entity)?;
                if content.transport(*kind).ok_or(Refusal::NoSuchThing {})?.kind != TransportKind::Pipe {
                    return Err(Refusal::NotPossibleHere {});
                }
                let ends = [
                    self.end(content, *from, PortKind::Pipe, Some(Flow::Out))?,
                    self.end(content, *to, PortKind::Pipe, Some(Flow::In))?,
                ];
                if from == to {
                    return Err(Refusal::WrongPort {});
                }
                // Two tanks with different liquids never get together.
                let liquid = |end| (!self.loading).then(|| self.stored(end)).flatten();
                if let (Some(a), Some(b)) = (liquid(*from), liquid(*to)) {
                    if a != b {
                        return Err(Refusal::NotPossibleHere {});
                    }
                }
                Ok(Plan::Pipe { entity: *entity, kind: *kind, ends, heights: *heights })
            }
            SiteChange::Remove { entity } => match self.built.get(entity) {
                None => Err(Refusal::NoSuchThing {}),
                Some(Built::Node(_)) if self.has_lines(*entity) => Err(Refusal::PortTaken {}),
                Some(_) => Ok(Plan::Remove(*entity)),
            },
            SiteChange::SetRecipe { entity, recipe } => {
                let n = self.node(*entity)?;
                let kind = self.nodes[n].kind;
                match kind {
                    Kind::Machine(id) => match content.machine(id) {
                        Some(m) if m.kind == MachineKind::Crafter => {
                            let mut new = match &self.nodes[n].what {
                                What::Works(old) if m.pattern > 1 => {
                                    let mut chosen = old.chosen();
                                    match recipe {
                                        None => chosen.clear(),
                                        // Choosing a recipe of the pattern again takes it out.
                                        Some(r) if chosen.contains(r) => chosen.retain(|c| c != r),
                                        Some(r) if chosen.len() < usize::from(m.pattern) => chosen.push(*r),
                                        Some(_) => return Err(Refusal::Invalid {}),
                                    }
                                    pattern(content, m, kind, &chosen)?
                                }
                                _ => crafter(content, m, kind, *recipe)?,
                            };
                            if let What::Works(old) = &self.nodes[n].what {
                                new.speed = old.speed;
                                let node = &self.nodes[n];
                                let bed = node.bed.as_deref();
                                new.fit(content, id, m, &node.make(), bed, self.floor.clock.now);
                            }
                            Ok(Plan::Recipe(n, Box::new(new)))
                        }
                        _ => Err(Refusal::NotPossibleHere {}),
                    },
                    Kind::Junction(_) => Err(Refusal::NotPossibleHere {}),
                }
            }
            SiteChange::SetSwitch { entity, on } => {
                let n = self.node(*entity)?;
                match &self.nodes[n].what {
                    What::Lever => Ok(Plan::Switch(n, *on)),
                    what if what.has_switch() => Ok(Plan::Switch(n, *on)),
                    _ => Err(Refusal::NotPossibleHere {}),
                }
            }
            SiteChange::Wire { from, to, on } => {
                self.may_wire(*from, *to, *on)?;
                Ok(Plan::Wire(*from, *to, *on))
            }
            SiteChange::SetSignal { entity, signal } => {
                let n = self.node(*entity)?;
                let what = &self.nodes[n].what;
                if !signals::fits(what, *signal) {
                    return Err(Refusal::NotPossibleHere {});
                }
                if let Signal::Carries { item: Some(item) } = signal {
                    content.item(*item).ok_or(Refusal::NoSuchThing {})?;
                }
                if matches!(what, What::Watcher(s) | What::Gate(s) if s == signal) {
                    return Err(Refusal::Invalid {});
                }
                Ok(Plan::Signal(n, *signal))
            }
            SiteChange::Arrange { entity, order } => {
                let n = self.node(*entity)?;
                if !matches!(self.nodes[n].what, What::Store(_)) {
                    return Err(Refusal::NotPossibleHere {});
                }
                let twice = |(i, item): (usize, &ItemId)| order[..i].contains(item) || content.item(*item).is_none();
                if order.len() > MOST_ARRANGED || order.iter().enumerate().any(twice) {
                    return Err(Refusal::Invalid {});
                }
                Ok(Plan::Arrange(n, order.clone()))
            }
            SiteChange::SetStoreLimit { entity, item, most } => {
                let n = self.node(*entity)?;
                let What::Store(s) = &self.nodes[n].what else { return Err(Refusal::NotPossibleHere {}) };
                if s.slots == 0 {
                    return Err(Refusal::NotPossibleHere {});
                }
                let solid = |i: ItemId| content.item(i).is_some_and(|i| i.form == Form::Solid);
                let listed = s.limits.iter().any(|l| l.0 == *item);
                let full = most.is_some() && !listed && s.limits.len() >= MOST_LIMITS;
                if !item.is_none_or(solid) || (most.is_none() && !listed) || full {
                    return Err(Refusal::Invalid {});
                }
                Ok(Plan::Limit(n, *item, *most))
            }
            SiteChange::SetStoreLabel { entity, label } => {
                let n = self.node(*entity)?;
                let What::Store(s) = &self.nodes[n].what else { return Err(Refusal::NotPossibleHere {}) };
                if s.slots == 0 {
                    return Err(Refusal::NotPossibleHere {});
                }
                if !fits_label(label) || s.label == *label {
                    return Err(Refusal::Invalid {});
                }
                Ok(Plan::Label(n, label.clone()))
            }
            SiteChange::Drain { entity, going } => {
                let n = self.node(*entity)?;
                let moves = self.drain_moves(content, n, going, &mut Default::default());
                if moves.is_empty() {
                    return Err(Refusal::NoRoom {});
                }
                Ok(Plan::Drain(n, moves))
            }
            SiteChange::SetRank { entity, rank } => {
                let n = self.node(*entity)?;
                match self.nodes[n].what {
                    What::Clutch(c) if *rank <= MOST_RANK && c.rank != *rank => Ok(Plan::Rank(n, *rank)),
                    What::Clutch(_) => Err(Refusal::Invalid {}),
                    _ => Err(Refusal::NotPossibleHere {}),
                }
            }
            SiteChange::SetSpeed { entity, speed } => {
                let n = self.node(*entity)?;
                let node = &self.nodes[n];
                let (What::Works(works), Kind::Machine(id)) = (&node.what, node.kind) else {
                    return Err(Refusal::NotPossibleHere {});
                };
                let most = fastest(content, node.kind, boosts(&node.parts)).ok_or(Refusal::NotPossibleHere {})?;
                let m = self.machine_at(content, n)?;
                let most = most.min(effects(content, id, m, &node.make()).most_setting);
                if !(1..=most).contains(speed) {
                    return Err(Refusal::Invalid {});
                }
                let mut works = works.clone();
                works.set_speed(content.machine(id).map_or(&[], |m| &m.speed_curve), *speed);
                Ok(Plan::Speed(n, Box::new(works)))
            }
            SiteChange::Upgrade { entity } => {
                let n = self.node(*entity)?;
                let (node, m) = (&self.nodes[n], self.machine_at(content, n)?);
                // One part at a time, or nobody could say which one is missing.
                if node.grade.is_missing(m) {
                    return Err(Refusal::NotEnoughItems {});
                }
                if usize::from(node.grade.tier) >= m.tiers.len() {
                    return Err(Refusal::NotPossibleHere {});
                }
                self.graded(content, n, Grade { tier: node.grade.tier + 1, part: false })
            }
            SiteChange::KeyPart { entity, inside } => {
                let n = self.node(*entity)?;
                let (grade, m) = (self.nodes[n].grade, self.machine_at(content, n)?);
                if grade.key_part(m).is_none() || grade.part == *inside {
                    return Err(Refusal::NotPossibleHere {});
                }
                self.graded(content, n, Grade { part: *inside, ..grade })
            }
            SiteChange::Craft { entity, craft, maker } => {
                let n = self.node(*entity)?;
                let node = &self.nodes[n];
                let Kind::Machine(id) = node.kind else { return Err(Refusal::NotPossibleHere {}) };
                let fits = |c: &Craft| content.guild(c.guild).is_some_and(|g| g.has_machine(id));
                let same = (node.craft, node.maker) == (*craft, *maker);
                if same || !craft.as_ref().is_none_or(fits) || craft.is_none() != maker.is_none() {
                    return Err(Refusal::Invalid {});
                }
                Ok(Plan::Craft(vec![(n, *craft)], *maker))
            }
            SiteChange::Learnt { maker, craft } => {
                let new = |n: u32| {
                    let node = &self.nodes[n];
                    let had = node.craft.filter(|c| node.maker == Some(*maker) && c.guild == craft.guild)?;
                    let new = Craft { marks: craft.marks.over(had.marks), ..had };
                    (new != had).then_some((n, Some(new)))
                };
                let all: Vec<_> = (0..self.nodes.len()).filter_map(new).collect();
                if all.is_empty() {
                    return Err(Refusal::Invalid {});
                }
                Ok(Plan::Craft(all, Some(*maker)))
            }
            SiteChange::Refine { entity, lines } => {
                let n = self.node(*entity)?;
                let node = &self.nodes[n];
                let Kind::Machine(id) = node.kind else { return Err(Refusal::NotPossibleHere {}) };
                let points = content.refine_points(id, node.grade.tier);
                let useful = (0..REFINE_LINES).all(|l| lines.steps(l) == 0 || content.may_refine(id, l));
                if points == 0 || !useful {
                    return Err(Refusal::NotPossibleHere {});
                }
                if node.lines == *lines || lines.points() > points + EXTRA_POINTS {
                    return Err(Refusal::Invalid {});
                }
                let mut new = Node { lines: *lines, ..node.clone() };
                new.fit(content, self.floor.clock.now);
                if let What::Works(w) = &mut new.what {
                    w.drop_free_run(self.floor.clock.now);
                }
                Ok(Plan::Refine(n, *lines, Box::new(new.what)))
            }
            SiteChange::Muffle { entity, on } => {
                let n = self.node(*entity)?;
                let node = &self.nodes[n];
                let (What::Works(_) | What::Engine(_), Kind::Machine(_)) = (&node.what, node.kind) else {
                    return Err(Refusal::NotPossibleHere {});
                };
                if self.machine_at(content, n)?.loudness == 0 {
                    return Err(Refusal::NotPossibleHere {});
                }
                if node.muffled == *on {
                    return Err(Refusal::Invalid {});
                }
                let mut new = Node { muffled: *on, ..node.clone() };
                new.fit(content, self.floor.clock.now);
                Ok(Plan::Muffle(n, *on, Box::new(new.what)))
            }
            SiteChange::Aid { entity, speed, force } => {
                let n = self.node(*entity)?;
                let (node, aid) = (&self.nodes[n], Aid { speed: *speed, force: *force });
                if !node.what.takes_aid() {
                    return Err(Refusal::NotPossibleHere {});
                }
                if node.aid == aid || !aid.is_possible() {
                    return Err(Refusal::Invalid {});
                }
                let mut new = Node { aid, ..node.clone() };
                new.fit(content, self.floor.clock.now);
                Ok(Plan::Aid(n, aid, Box::new(new.what)))
            }
            SiteChange::Flow { entity, percent } => {
                let n = self.node(*entity)?;
                let water = self.water_of(content, n).ok_or(Refusal::NotPossibleHere {})?;
                if water == *percent || *percent > MOST_WATER {
                    return Err(Refusal::Invalid {});
                }
                Ok(Plan::Water(n, *percent))
            }
            SiteChange::SetPart { entity, slot, item } => {
                let n = self.node(*entity)?;
                let node = &self.nodes[n];
                let (What::Works(_) | What::Engine(_), Kind::Machine(id)) = (&node.what, node.kind) else {
                    return Err(Refusal::NotPossibleHere {});
                };
                let slot = usize::from(*slot);
                if slot >= node.parts.len() || node.parts[slot] == *item {
                    return Err(Refusal::Invalid {});
                }
                if let Some(item) = item {
                    let tier = node.grade.tier - u8::from(node.grade.is_missing(self.machine_at(content, n)?));
                    let part = content.part(*item).and_then(|p| fits(p, slot, id));
                    if part.is_none_or(|from| from > tier) {
                        return Err(Refusal::NotPossibleHere {});
                    }
                }
                let mut new = node.clone();
                new.parts[slot] = *item;
                new.fit(content, self.floor.clock.now);
                new.slow_down(content);
                // The count to a free run begins anew, or parts swapped just before it would
                // give it without their price.
                if let What::Works(w) = &mut new.what {
                    w.runs = 0;
                    w.drop_free_run(self.floor.clock.now);
                }
                Ok(Plan::Part(n, new.parts, Box::new(new.what)))
            }
            SiteChange::ResetPin { entity } => {
                let n = self.node(*entity)?;
                if !self.holds_pin(n) || !self.pin_is_broken(n) {
                    return Err(Refusal::NotPossibleHere {});
                }
                Ok(Plan::Pin(n))
            }
            SiteChange::BreakPin { entity } => {
                let n = self.node(*entity)?;
                if self.nodes[n].net == NONE
                    || self.pin_is_broken(n)
                    || !self.joined(n).iter().any(|n| self.holds_pin(*n))
                {
                    return Err(Refusal::NotPossibleHere {});
                }
                Ok(Plan::BreakPin(n))
            }
            SiteChange::Online { team, online } => match self.online.contains(team) == *online {
                true => Err(Refusal::Invalid {}),
                false => Ok(Plan::Online(*team, *online)),
            },
            SiteChange::SetFilter { entity, port, filter } => {
                let n = self.node(*entity)?;
                let kind = self.nodes[n].kind;
                let transport = match kind {
                    Kind::Junction(id) => content.transport(id).map(|t| t.kind),
                    Kind::Machine(_) => None,
                };
                let splits = transport == Some(TransportKind::Splitter);
                let sorts = matches!(&self.nodes[n].what, What::Junction(j) if !j.filters.is_empty()) && !splits;
                if !(splits || sorts) || !matches!(self.nodes[n].what, What::Junction(_)) {
                    return Err(Refusal::NotPossibleHere {});
                }
                let at = usize::from(*port);
                let is_exit = |p: &Port| p.kind == PortKind::Belt && p.flow == Flow::Out;
                let ports = ports_of(content, kind);
                if !ports.get(at).is_some_and(is_exit) {
                    return Err(Refusal::WrongPort {});
                }
                match filter {
                    Filter::Share { parts } if splits && (1..=MOST_SHARE).contains(parts) => {}
                    Filter::Anything {} => {}
                    _ if splits => return Err(Refusal::Invalid {}),
                    Filter::Share { .. } => return Err(Refusal::Invalid {}),
                    Filter::Items { items } => {
                        let most = rules(content, kind) as usize;
                        if items.iter().any(|i| content.item(*i).is_none()) {
                            return Err(Refusal::NoSuchThing {});
                        }
                        if !(1..=most).contains(&items.len()) || !items.iter().all(|i| is_solid(content, *i)) {
                            return Err(Refusal::Invalid {});
                        }
                    }
                    _ => {}
                }
                let exit = ports[..at].iter().filter(|p| is_exit(p)).count();
                Ok(Plan::Filter { node: n, exit, filter: filter.clone(), splits })
            }
            SiteChange::Take { entity, item, amount } => {
                in_hand(content, *item)?;
                if *amount == 0 {
                    return Err(Refusal::Invalid {});
                }
                if let Some(Built::Belt { at, .. }) = self.built.get(entity) {
                    let riding = self.floor.belts[*at].items(self.floor.clock.now).filter(|r| r.0 == *item);
                    if riding.count() < *amount as usize {
                        return Err(Refusal::NotEnoughItems {});
                    }
                    return Ok(Plan::TakeBelt(*at, Stack { item: *item, amount: *amount }));
                }
                let n = self.node(*entity)?;
                let have = held(&self.nodes[n], false).get(item).copied().unwrap_or(0);
                if have < u64::from(*amount) {
                    return Err(Refusal::NotEnoughItems {});
                }
                Ok(Plan::Take(n, Stack { item: *item, amount: *amount }))
            }
            SiteChange::Put { entity, item, amount } => {
                let n = self.node(*entity)?;
                in_hand(content, *item)?;
                if *amount == 0 {
                    return Err(Refusal::Invalid {});
                }
                let part = |p: &Part| p.holds().saturating_sub(p.have);
                let room = match &self.nodes[n].what {
                    What::Works(w) => {
                        let into = w.inputs.iter().find(|p| p.item == *item).map(part);
                        let feeds = w.feeds().filter(|f| f.item == *item && f.to.is_some()).map(Feed::room);
                        into.into_iter().chain(feeds).reduce(u32::saturating_add)
                    }
                    What::Engine(e) => e.parts().find(|p| p.item == *item).map(part),
                    What::Store(s) => Some(s.room(content, *item)),
                    _ => None,
                };
                if room.ok_or(Refusal::NotPossibleHere {})? < *amount {
                    return Err(Refusal::NoRoom {});
                }
                Ok(Plan::Put(n, Stack { item: *item, amount: *amount }))
            }
            SiteChange::Beside { entity, others } => {
                self.may_stand_beside(content, *entity, others)?;
                Ok(Plan::Beside(*entity, others.clone()))
            }
            SiteChange::Pour { entity, item, litres, out } => {
                let n = self.node(*entity)?;
                content.item(*item).ok_or(Refusal::NoSuchThing {})?;
                let What::Store(Store { tank, .. }) = &self.nodes[n].what else {
                    return Err(Refusal::NotPossibleHere {});
                };
                if *litres == 0 {
                    return Err(Refusal::Invalid {});
                }
                if is_solid(content, *item) || tank.litres == 0 || !flows_or_lies(content, *item) {
                    return Err(Refusal::NotPossibleHere {});
                }
                if *out && (tank.item != *item || tank.have < *litres) {
                    return Err(Refusal::NotEnoughItems {});
                }
                // Two liquids never meet, also not in the pipes behind it.
                let other = |held: ItemId| held != *item;
                if !*out
                    && (tank.litres.saturating_sub(tank.have) < *litres
                        || tank.have > 0 && other(tank.item)
                        || self.stored(PortRef { entity: *entity, port: 0 }).is_some_and(other))
                {
                    return Err(Refusal::NoRoom {});
                }
                Ok(Plan::Pour(n, Stack { item: *item, amount: *litres }, *out))
            }
        }
    }

    pub(crate) fn order(&self, entity: EntityId) -> &[ItemId] {
        let Some(Built::Node(n)) = self.built.get(&entity) else { return &[] };
        match &self.nodes[*n].what {
            What::Store(s) => &s.order,
            _ => &[],
        }
    }

    fn machine_at<'a>(&self, content: &'a Content, n: u32) -> Result<&'a Machine, Refusal> {
        match self.nodes[n].kind {
            Kind::Machine(id) => content.machine(id).ok_or(Refusal::NoSuchThing {}),
            Kind::Junction(_) => Err(Refusal::NotPossibleHere {}),
        }
    }

    fn graded(&self, content: &Content, n: u32, grade: Grade) -> Result<Plan, Refusal> {
        let mut node = Node { grade, ..self.nodes[n].clone() };
        node.fit(content, self.floor.clock.now);
        if let What::Works(w) = &mut node.what {
            w.drop_free_run(self.floor.clock.now);
        }
        Ok(Plan::Grade(n, grade, Box::new(node.what)))
    }

    /// A machine that carries another craft from now on. `repace` has to follow.
    fn craft_anew(&mut self, content: &Content, n: u32, craft: Option<Craft>, maker: Option<PlayerId>) {
        let now = self.floor.clock.now;
        let node = &mut self.nodes[n];
        (node.craft, node.maker) = (craft, maker);
        if let What::Works(w) = &mut node.what {
            // The counts begin anew.
            (w.runs, w.extras) = (0, 0);
        }
        node.fit(content, now);
        node.slow_down(content);
        if let What::Works(w) = &mut node.what {
            w.drop_free_run(now);
        }
    }

    /// Whether a machine here was made by this player as a member of that guild.
    pub(crate) fn has_craft_of(&self, player: PlayerId, guild: Guild) -> bool {
        let theirs = |n: &Node| n.maker == Some(player) && n.craft.is_some_and(|c| c.guild == guild);
        (0..self.nodes.len()).any(|n| theirs(&self.nodes[n]))
    }

    /// A machine that digs as another kind of them, and the goods that have no room in it. The
    /// new one starts at the lowest tier and keeps the parts that fit it there.
    pub(crate) fn refitted(&self, content: &Content, n: u32, id: MachineId) -> Result<(Node, Vec<Stack>), Refusal> {
        let old = &self.nodes[n];
        let (m, new) = (self.machine_at(content, n)?, content.machine(id).ok_or(Refusal::NoSuchThing {})?);
        let (What::Works(was), Some(deposit)) = (&old.what, deposit_of(old)) else {
            return Err(Refusal::NotPossibleHere {});
        };
        // The same sides in the same order, or belts and shafts would hang on the wrong ones.
        let same_ports = m.ports.len() == new.ports.len()
            && m.ports.iter().zip(&new.ports).all(|(a, b)| (a.kind, a.flow) == (b.kind, b.flow));
        if old.kind == Kind::Machine(id) {
            return Err(Refusal::Invalid {});
        }
        if new.kind != MachineKind::Extractor || !same_ports {
            return Err(Refusal::NotPossibleHere {});
        }
        let mut works = extractor(content, new, deposit)?;
        works.speed = was.speed;
        // What lies ready for its parts stays; `fit` sorts it.
        works.care.clone_from(&was.care);
        let mut out = vec![];
        for (to, from) in works.outputs.iter_mut().zip(&was.outputs) {
            to.have = from.have.min(to.holds());
            if from.have > to.have {
                out.push(Stack { item: from.item, amount: from.have - to.have });
            }
        }
        let mut node =
            Node { kind: Kind::Machine(id), grade: Grade::default(), what: What::Works(works), ..old.clone() };
        // The wool is cut for the old one.
        node.muffled = false;
        for (slot, item) in node.parts.iter_mut().enumerate() {
            let stays = item.and_then(|i| content.part(i)).is_some_and(|p| fits(p, slot, id) == Some(0));
            if !stays {
                *item = None;
            }
        }
        node.fit(content, self.floor.clock.now);
        node.slow_down(content);
        Ok((node, out))
    }

    fn has_lines(&self, entity: EntityId) -> bool {
        self.ports.range(PortRef { entity, port: 0 }..=PortRef { entity, port: u8::MAX }).next().is_some()
    }

    /// Carries out what `plan` found possible. Gives back the items that come out. Liquids
    /// run into the ground, which counts as used.
    pub fn apply(&mut self, content: &Content, plan: Plan) -> Vec<Stack> {
        let next = self.floor.clock.now + 1;
        let mut out = match plan {
            Plan::Node(entity, mut node) => {
                node.fit(content, self.floor.clock.now);
                if let What::Works(w) = &mut node.what {
                    w.share = Share::starting(self.floor.clock.now);
                    w.made = Tally::starting(self.floor.clock.now);
                }
                let n = self.nodes.insert(*node);
                self.built.insert(entity, Built::Node(n));
                self.repace(n);
                self.floor.clock.call(n, next);
                vec![]
            }
            Plan::Belt { entity, kind, ends: [from, to], travel, gap } => {
                let mut belt = Belt::new(travel, gap, from.node, to.node);
                (belt.sent, belt.got) = (Tally::starting(self.floor.clock.now), Tally::starting(self.floor.clock.now));
                let at = self.floor.belts.insert(belt);
                self.nodes[from.node].outs[from.slot] = at;
                self.nodes[to.node].ins[to.slot] = at;
                self.built.insert(entity, Built::Belt { at, kind, from: from.port, to: to.port });
                for end in [from, to] {
                    self.ports.insert(end.port, entity);
                    self.floor.clock.call(end.node, next);
                }
                vec![]
            }
            Plan::Shaft { entity, kind, ends: [a, b] } => {
                self.built.insert(entity, Built::Shaft { kind, a: a.port, b: b.port });
                self.ports.insert(a.port, entity);
                self.ports.insert(b.port, entity);
                let junctions = [a.node, b.node].into_iter().filter_map(|n| match self.nodes[n].kind {
                    Kind::Junction(id) => Some(id),
                    Kind::Machine(_) => None,
                });
                let all = junctions.chain([kind]).filter_map(|id| content.transport(id)).map(|t| t.max_power_w);
                // A pump and the like have no rating: they only take force.
                let carries = all.filter(|w| *w > 0).min().unwrap_or(0);
                self.link(entity, carries, a.node, b.node);
                vec![]
            }
            Plan::Pipe { entity, kind, ends: [a, b], heights } => {
                self.built.insert(entity, Built::Pipe { kind, from: a.port, to: b.port, heights });
                self.ports.insert(a.port, entity);
                self.ports.insert(b.port, entity);
                self.link_pipe(entity, a.port, b.port);
                vec![]
            }
            Plan::Relay(old, new, kind, travel, gap) => {
                if let Some(Built::Belt { at, from, to, .. }) = self.built.remove(&old) {
                    self.floor.belts[at].retime(travel, gap, self.floor.clock.now);
                    let ends = [self.floor.belts[at].from, self.floor.belts[at].to];
                    self.built.insert(new, Built::Belt { at, kind, from, to });
                    self.untie(old, Some(new));
                    self.ports.insert(from, new);
                    self.ports.insert(to, new);
                    ends.into_iter().for_each(|n| self.floor.clock.call(n, next));
                }
                vec![]
            }
            Plan::Remove(entity) => {
                let out = self.stacks(entity, true);
                self.remove(entity);
                out
            }
            Plan::Split { old, node, halves: [(first, ta), (second, tb)], ports: [into, onward], slots } => {
                let Some(Built::Belt { at, kind, from, to }) = self.built.get(&old) else { return vec![] };
                let (at, kind, from, to) = (*at, *kind, *from, *to);
                let belt = &self.floor.belts[at];
                let (gap, ends) = (belt.gap, [belt.from, belt.to]);
                let [ahead, behind] = belt.halved(tb, self.floor.clock.now);
                let slot_of = |node: &Node, outs: bool| {
                    let list = if outs { &node.outs } else { &node.ins };
                    list.iter().position(|b| *b == at).unwrap_or(0)
                };
                let (out_slot, in_slot) = (slot_of(&self.nodes[ends[0]], true), slot_of(&self.nodes[ends[1]], false));
                // Whoever watched it watches its end now.
                self.untie(old, Some(second));
                self.remove(old);
                let n = self.nodes.insert(*node);
                self.built.insert(into.entity, Built::Node(n));
                self.repace(n);
                let mut left = vec![];
                for (entity, travel, from_end, to_end, goods) in [
                    (second, tb, (n, slots[1], onward), (ends[1], in_slot, to), ahead),
                    (first, ta, (ends[0], out_slot, from), (n, slots[0], into), behind),
                ] {
                    let mut new = Belt::new(travel, gap, from_end.0, to_end.0);
                    let now = self.floor.clock.now;
                    (new.sent, new.got) = (Tally::starting(now), Tally::starting(now));
                    left.extend(new.take_over(goods, now));
                    let at = self.floor.belts.insert(new);
                    self.nodes[from_end.0].outs[from_end.1] = at;
                    self.nodes[to_end.0].ins[to_end.1] = at;
                    self.built.insert(entity, Built::Belt { at, kind, from: from_end.2, to: to_end.2 });
                    self.ports.insert(from_end.2, entity);
                    self.ports.insert(to_end.2, entity);
                }
                for node in [ends[0], n, ends[1]] {
                    self.floor.clock.call(node, next);
                }
                left.into_iter().map(|item| Stack { item, amount: 1 }).collect()
            }
            Plan::Refit(n, mut node, out) => {
                if let What::Works(w) = &mut node.what {
                    w.share = Share::starting(self.floor.clock.now);
                    w.made = Tally::starting(self.floor.clock.now);
                }
                self.nodes[n] = *node;
                self.repace(n);
                self.floor.clock.call(n, next);
                out
            }
            Plan::Recipe(n, mut works) => {
                let out = to_stacks(held(&self.nodes[n], true));
                works.share = Share::starting(self.floor.clock.now);
                works.made = Tally::starting(self.floor.clock.now);
                self.nodes[n].what = What::Works(*works);
                self.nodes[n].parked.clear();
                self.repace(n);
                self.floor.clock.call(n, next);
                out
            }
            Plan::Label(n, label) => {
                if let What::Store(s) = &mut self.nodes[n].what {
                    s.label = label;
                }
                vec![]
            }
            Plan::Drain(n, moves) => {
                self.drain(n, moves);
                vec![]
            }
            Plan::Limit(n, item, most) => {
                if let What::Store(s) = &mut self.nodes[n].what {
                    let at = s.limits.binary_search_by_key(&item, |e| e.0);
                    match (at, most) {
                        (Ok(i), Some(m)) => s.limits[i].1 = m,
                        (Ok(i), None) => drop(s.limits.remove(i)),
                        (Err(i), Some(m)) => s.limits.insert(i, (item, m)),
                        (Err(_), None) => {}
                    }
                }
                // What waits on a belt may fit now.
                self.floor.clock.call(n, next);
                vec![]
            }
            Plan::Arrange(n, order) => {
                if let What::Store(s) = &mut self.nodes[n].what {
                    s.order = order;
                }
                vec![]
            }
            Plan::Rank(n, rank) => {
                if let What::Clutch(c) = &mut self.nodes[n].what {
                    c.rank = rank;
                }
                // It may have to open at once.
                if self.nodes[n].net != NONE {
                    self.touch(self.nodes[n].net);
                }
                vec![]
            }
            Plan::Switch(n, on) if matches!(self.nodes[n].what, What::Clutch(_)) => {
                if self.nodes[n].on != on {
                    self.nodes[n].on = on;
                    if let What::Clutch(c) = &mut self.nodes[n].what {
                        c.tripped &= !on;
                    }
                    self.coupled(n, on);
                }
                vec![]
            }
            Plan::Switch(n, on) => {
                self.nodes[n].on = on;
                self.repace(n);
                // Weighed at once, or an engine switched on for that one tick in every second
                // would give force all the time.
                let net = self.nodes[n].net;
                if net != NONE {
                    self.touch(net);
                }
                self.floor.clock.call(n, next);
                vec![]
            }
            Plan::Wire(from, to, on) => {
                self.wire(from, to, on);
                vec![]
            }
            Plan::Signal(n, new) => {
                if let What::Watcher(s) | What::Gate(s) = &mut self.nodes[n].what {
                    *s = new;
                }
                vec![]
            }
            Plan::Speed(n, works) => {
                self.nodes[n].what = What::Works(*works);
                self.repace(n);
                vec![]
            }
            Plan::Part(n, parts, what) => {
                (self.nodes[n].parts, self.nodes[n].what) = (parts, *what);
                self.repace(n);
                self.floor.clock.call(n, next);
                vec![]
            }
            Plan::Craft(all, maker) => {
                for (n, craft) in all {
                    self.craft_anew(content, n, craft, maker);
                    self.repace(n);
                    self.floor.clock.call(n, next);
                }
                vec![]
            }
            Plan::Refine(n, lines, what) => {
                (self.nodes[n].lines, self.nodes[n].what) = (lines, *what);
                self.repace(n);
                self.floor.clock.call(n, next);
                vec![]
            }
            Plan::Aid(n, aid, what) => {
                (self.nodes[n].aid, self.nodes[n].what) = (aid, *what);
                self.repace(n);
                self.floor.clock.call(n, next);
                vec![]
            }
            Plan::Water(n, percent) => {
                self.nodes[n].water = percent;
                self.nodes[n].fit(content, next);
                self.repace(n);
                // Its force has changed: the network is weighed again.
                let net = self.nodes[n].net;
                if net != NONE {
                    self.touch(net);
                }
                self.floor.clock.call(n, next);
                vec![]
            }
            Plan::Muffle(n, on, what) => {
                (self.nodes[n].muffled, self.nodes[n].what) = (on, *what);
                self.repace(n);
                self.floor.clock.call(n, next);
                vec![]
            }
            Plan::Grade(n, grade, what) => {
                (self.nodes[n].grade, self.nodes[n].what) = (grade, *what);
                self.repace(n);
                self.floor.clock.call(n, next);
                vec![]
            }
            Plan::Pin(n) => {
                self.reset_pin(n);
                vec![]
            }
            Plan::BreakPin(n) => {
                self.break_pin(n);
                vec![]
            }
            Plan::Online(team, online) => {
                if online {
                    self.online.insert(team);
                } else {
                    self.online.remove(&team);
                }
                vec![]
            }
            Plan::Filter { node: n, exit, filter, splits } => {
                if let What::Junction(j) = &mut self.nodes[n].what {
                    if j.filters.is_empty() {
                        j.filters = vec![Filter::Anything {}; usize::from(j.exits)];
                    }
                    j.filters[exit] = filter;
                    // A new round, and a splitter without shares is a plain one again.
                    j.given = [0; MOST_EXITS];
                    if splits && !j.has_shares() {
                        j.filters.clear();
                    }
                }
                self.floor.clock.call(n, next);
                vec![]
            }
            Plan::Take(n, stack) => {
                take(&mut self.nodes[n], stack);
                self.floor.clock.call(n, next);
                vec![stack]
            }
            Plan::TakeBelt(at, stack) => {
                let belt = &mut self.floor.belts[at];
                belt.take(stack.item, stack.amount, self.floor.clock.now);
                let ends = [belt.from, belt.to];
                ends.into_iter().for_each(|n| self.floor.clock.call(n, next));
                vec![stack]
            }
            Plan::Put(n, stack) => {
                put(&mut self.nodes[n], stack);
                let f = self.floor.flow(stack.item);
                f.put = f.put.saturating_add(u64::from(stack.amount));
                self.floor.clock.call(n, next);
                vec![]
            }
            Plan::Beside(entity, others) => {
                self.stand_beside(entity, &others);
                vec![]
            }
            Plan::Pour(n, s, out) => {
                if let Some(t) = self.nodes[n].what.tank_mut() {
                    t.item = s.item;
                    t.have = if out { t.have.saturating_sub(s.amount) } else { t.have.saturating_add(s.amount) };
                }
                let f = self.floor.flow(s.item);
                let sum = if out { &mut f.taken } else { &mut f.put };
                *sum = sum.saturating_add(s.amount.into());
                if !out {
                    self.poured(n, s.item);
                }
                vec![]
            }
        };
        for s in out.extract_if(.., |s| !is_solid(content, s.item)) {
            self.spill(s.item, s.amount);
        }
        for s in &out {
            let f = self.floor.flow(s.item);
            f.taken = f.taken.saturating_add(u64::from(s.amount));
        }
        out
    }

    /// Would the goods of this plan include liquid that is lost?
    pub(crate) fn would_lose_liquid(&self, content: &Content, plan: &Plan) -> bool {
        let lost = |n: u32| !self.liquids(content, n).is_empty();
        match plan {
            Plan::Recipe(n, _) => lost(*n),
            Plan::Refit(.., out) => out.iter().any(|s| !is_solid(content, s.item)),
            _ => false,
        }
    }

    pub(crate) fn spill(&mut self, item: ItemId, amount: u32) {
        let f = self.floor.flow(item);
        f.used = f.used.saturating_add(amount.into());
    }

    fn remove(&mut self, entity: EntityId) {
        let next = self.floor.clock.now + 1;
        self.untie(entity, None);
        match self.built.remove(&entity) {
            None => {}
            Some(Built::Node(n)) => {
                let old = self.nodes.remove(n);
                self.leave_beside(entity, &old.beside);
                self.nodes[n].net = NONE;
            }
            Some(Built::Belt { at, from, to, .. }) => {
                self.ports.remove(&from);
                self.ports.remove(&to);
                let belt = self.floor.belts.remove(at);
                for n in [belt.from, belt.to] {
                    let node = &mut self.nodes[n];
                    node.ins.iter_mut().chain(&mut node.outs).filter(|b| **b == at).for_each(|b| *b = NONE);
                    self.floor.clock.call(n, next);
                }
            }
            Some(Built::Shaft { a, b, .. }) => {
                self.ports.remove(&a);
                self.ports.remove(&b);
                if let (Ok(a), Ok(b)) = (self.node(a.entity), self.node(b.entity)) {
                    self.unlink(entity, a, b);
                }
            }
            Some(Built::Pipe { from, to, .. }) => {
                self.ports.remove(&from);
                self.ports.remove(&to);
                self.unlink_pipe(from);
            }
        }
    }

    /// Tells pipes without heights, as they come from older saves, where their ends are.
    pub fn level_pipes(&mut self, high: impl Fn(PortRef) -> Option<i32>) {
        let mut mains = vec![];
        for built in self.built.values_mut() {
            if let Built::Pipe { from, to, heights: heights @ (0, 0), .. } = built {
                *heights = (high(*from).unwrap_or(0), high(*to).unwrap_or(0));
                mains.push(*from);
            }
        }
        mains.into_iter().for_each(|port| self.measure(port));
    }

    /// Everything inside one thing, liquids too; `all` counts the inputs being worked on.
    pub fn stacks(&self, entity: EntityId, all: bool) -> Vec<Stack> {
        to_stacks(match self.built.get(&entity) {
            Some(Built::Node(n)) => held(&self.nodes[*n], all),
            Some(Built::Belt { at, .. }) => {
                let mut sum = BTreeMap::new();
                for (item, _) in self.floor.belts[*at].items(self.floor.clock.now) {
                    *sum.entry(item).or_default() += 1;
                }
                sum
            }
            Some(Built::Shaft { .. } | Built::Pipe { .. }) | None => BTreeMap::new(),
        })
    }
}

pub fn new_node(content: &Content, entity: EntityId, kind: Kind, team: TeamId, what: What) -> Node {
    let count = |flow| ports_of(content, kind).iter().filter(|p| p.kind == PortKind::Belt && p.flow == flow).count();
    Node {
        aid: Aid::default(),
        water: 100,
        muffled: false,
        bed: fields::is_bed(content, kind).then(Box::default),
        beside: vec![],
        grade: Grade::default(),
        parts: Slots::default(),
        craft: None,
        maker: None,
        lines: Lines::default(),
        entity,
        kind,
        team,
        net: NONE,
        pin: Pin::default(),
        // What hangs on no rope says nothing.
        on: !matches!(what, What::Watcher(_) | What::Gate(_)),
        ins: vec![NONE; count(Flow::In)],
        outs: vec![NONE; count(Flow::Out)],
        links: vec![],
        parked: BTreeMap::new(),
        what,
    }
}

pub fn to_stacks(sums: BTreeMap<ItemId, u64>) -> Vec<Stack> {
    sums.into_iter().map(|(item, n)| Stack { item, amount: n.min(u64::from(u32::MAX)) as u32 }).collect()
}

/// Only solids can be carried.
fn in_hand(content: &Content, item: ItemId) -> Result<(), Refusal> {
    content.item(item).ok_or(Refusal::NoSuchThing {})?;
    is_solid(content, item).then_some(()).ok_or(Refusal::NotPossibleHere {})
}

/// What is inside; `all` counts the inputs being worked on.
pub fn held(node: &Node, all: bool) -> BTreeMap<ItemId, u64> {
    let mut sum = BTreeMap::new();
    each_held(node, all, &mut |item, n| *sum.entry(item).or_default() += u64::from(n));
    sum
}

/// The same, one pile at a time and in no promised order. An item may come more than once.
pub fn each_held(node: &Node, all: bool, each: &mut impl FnMut(ItemId, u32)) {
    let mut add = |item, n: u32| {
        if n > 0 {
            each(item, n);
        }
    };
    node.parked.iter().for_each(|(i, n)| add(*i, *n));
    match &node.what {
        What::Works(w) => {
            w.inputs.iter().chain(&w.outputs).for_each(|p| add(p.item, p.have));
            w.feeds().for_each(|f| add(f.item, f.have));
            if all {
                w.inputs.iter().for_each(|p| add(p.item, p.taken));
            }
        }
        What::Engine(e) => e.parts().chain(&e.outputs).for_each(|p| add(p.item, p.have)),
        What::Store(s) => {
            s.items.iter().for_each(|(i, n)| add(*i, *n));
            add(s.tank.item, s.tank.have);
        }
        What::Junction(j) => j.held.iter().flatten().for_each(|i| add(*i, 1)),
        What::Tank(t) => add(t.item, t.have),
        What::Nothing | What::Tower(_) | What::Clutch(_) | What::Pump(_) => {}
        What::Lever | What::Watcher(_) | What::Gate(_) => {}
    }
}

/// Parked items first, then products, then inputs.
fn take(node: &mut Node, stack: Stack) {
    let mut left = stack.amount;
    let mut from = |have: &mut u32| {
        let n = left.min(*have);
        *have -= n;
        left -= n;
    };
    if let Some(n) = node.parked.get_mut(&stack.item) {
        from(n);
        node.parked.retain(|_, n| *n > 0);
    }
    match &mut node.what {
        What::Works(w) => {
            w.outputs.iter_mut().chain(&mut w.inputs).filter(|p| p.item == stack.item).for_each(|p| from(&mut p.have));
            w.feeds_mut().filter(|f| f.item == stack.item).for_each(|f| from(&mut f.have));
        }
        What::Engine(e) => {
            e.outputs.iter_mut().filter(|p| p.item == stack.item).for_each(|p| from(&mut p.have));
            e.parts_mut().filter(|p| p.item == stack.item).for_each(|p| from(&mut p.have));
        }
        What::Store(s) => {
            s.items.iter_mut().filter(|e| e.0 == stack.item).for_each(|e| from(&mut e.1));
            s.items.retain(|e| e.1 > 0);
        }
        What::Junction(j) => {
            for held in j.held.iter_mut().filter(|h| **h == Some(stack.item)) {
                let mut one = 1;
                from(&mut one);
                held.take_if(|_| one == 0);
            }
        }
        What::Nothing | What::Tank(_) | What::Tower(_) | What::Clutch(_) | What::Pump(_) => {}
        What::Lever | What::Watcher(_) | What::Gate(_) => {}
    }
}

fn put(node: &mut Node, s: Stack) {
    match &mut node.what {
        What::Works(w) => {
            let mut left = s.amount;
            for p in w.inputs.iter_mut().filter(|p| p.item == s.item) {
                let n = left.min(p.holds().saturating_sub(p.have));
                (p.have, left) = (p.have + n, left - n);
            }
            for f in w.feeds_mut().filter(|f| f.item == s.item) {
                let n = left.min(f.room());
                (f.have, left) = (f.have + n, left - n);
            }
        }
        What::Engine(e) => e.parts_mut().filter(|p| p.item == s.item).for_each(|p| p.have += s.amount),
        What::Store(store) => store.add(s.item, s.amount),
        What::Nothing | What::Tank(_) | What::Junction(_) | What::Tower(_) | What::Clutch(_) | What::Pump(_) => {}
        What::Lever | What::Watcher(_) | What::Gate(_) => {}
    }
}
