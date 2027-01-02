//! What there is to see of a site: what each machine does, and the goods on the belts.

use crate::belt::Belt;
use crate::node::{boosts, effects, fastest, Job, Kind, Node, Part, What, Works, NONE};
use crate::site::{each_held, held, ports_of, to_stacks, Built, Site};
use crate::Counted;
use crate::{PipeView, View};
use ff_api::EntityId;
use ff_content::{Content, Flow, ItemId, PortKind, RecipeId};

/// The port of a store that no belt or pipe can reach, and of a tank, which gives and takes
/// everywhere.
pub const NO_PORT: u8 = u8::MAX;

/// What a machine is doing, or the first thing that keeps it from working.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// Nothing to do by itself: chests, splitters, gearboxes, and an engine whose power
    /// nobody needs.
    Rests,
    Runs,
    WaitsForInput,
    OutputFull,
    /// It hangs on shafts, but no generator there is switched on and has anything to run on.
    NoPower,
    SwitchedOff,
    NoRecipe,
    /// Works, but its network has too little power: `power_pct` of what it needs. If that
    /// lasts, the pin breaks.
    Slowed,
    /// The network was overloaded. It stands still until somebody puts its safety pin back
    /// at a generator or gearbox.
    PinBroken,
    /// Something has arrived at a sorter that none of its exits is for.
    NoExit,
    /// It needs power and no shaft leads to it.
    NotConnected,
    /// A generator without anything to burn.
    NoFuel,
}

#[derive(Clone, Copy)]
pub struct MachineLook<'a> {
    pub recipe: Option<RecipeId>,
    pub state: State,
    /// See `View::about`.
    pub about: Option<ItemId>,
    /// 0 to 1000; `None` when it isn't working.
    pub progress: Option<u16>,
    /// 0 to 100; 100 for things that need no power.
    pub power_pct: u8,
    /// Set by a player, in percent; 100 for things that have only one speed.
    pub speed: u8,
    node: &'a Node,
    content: &'a Content,
}

/// Goods of one kind behind an opening for belts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Store {
    /// Place in the content's list of ports. Product k leaves through exit k modulo the
    /// number of exits; ingredients are shared out over the entrances the same way, though
    /// they may come in anywhere.
    pub port: u8,
    pub item: ItemId,
    pub amount: u32,
    /// Most that can lie there; 0 when it depends on what else is inside.
    pub most: u32,
}

/// The goods on a belt.
#[derive(Clone, Copy)]
pub struct Goods<'a> {
    /// Ticks from one end to the other.
    pub travel: u32,
    belt: &'a Belt,
    now: u64,
}

pub enum Seen<'a> {
    Machine(MachineLook<'a>),
    Belt(Goods<'a>),
    Pipe(PipeView),
}

impl Goods<'_> {
    /// From the end to the start: item, ticks travelled so far, and ticks travelled one tick
    /// later. An item starts at 0 and is gone in the tick in which it gets to `travel`,
    /// unless there is no room for it behind the end.
    pub fn each(&self) -> impl Iterator<Item = (ItemId, u32, u32)> + '_ {
        let next = self.belt.items(self.now + 1);
        self.belt.items(self.now).zip(next).map(|((item, a), (_, b))| (item, a, b))
    }
}

fn share(left: u64, all: u64) -> Option<u16> {
    Some((all.saturating_sub(left) * 1000 / all.max(1)) as u16)
}

/// What a machine draws unless its recipe says something else.
fn watts(content: &Content, kind: Kind) -> u32 {
    match kind {
        Kind::Machine(id) => content.machine(id).map_or(0, |m| m.power_w),
        Kind::Junction(id) => content.transport(id).map_or(0, |t| t.power_w),
    }
}

fn state_of(w: &Works, node: &Node, power_pct: u8, broken: bool) -> State {
    match w.job {
        _ if !node.on => State::SwitchedOff,
        _ if w.work == 0 => State::NoRecipe,
        Job::Blocked if !w.has_room() => State::OutputFull,
        _ if broken && w.watts > 0 => State::PinBroken,
        _ if power_pct == 0 && node.net == NONE => State::NotConnected,
        _ if power_pct == 0 => State::NoPower,
        // Also what starts with the next tick, or nothing would ever run without a pause.
        _ if w.job != Job::Idle || w.supplied() => match power_pct {
            100 => State::Runs,
            _ => State::Slowed,
        },
        _ => State::WaitsForInput,
    }
}

/// How many items can be named for one exit of a sorter.
pub fn rules(content: &Content, kind: Kind) -> u32 {
    match kind {
        Kind::Junction(id) => content.transport(id).map_or(0, |t| t.rules_per_exit),
        Kind::Machine(_) => 0,
    }
}

/// The ports at which belts lead away.
fn exits_of(content: &Content, kind: Kind) -> impl Iterator<Item = u8> + '_ {
    let ports = (0u8..).zip(ports_of(content, kind));
    ports.filter(|(_, p)| p.kind == PortKind::Belt && p.flow == Flow::Out).map(|(i, _)| i)
}

impl MachineLook<'_> {
    /// All that lies inside, as `View::inside` has it, but one pile at a time: an item may come more than once.
    pub fn inside(&self, mut each: impl FnMut(ItemId, u32)) {
        each_held(self.node, false, &mut each);
    }

    /// Ingredients, fuels and products, of a chest what leaves next at each exit, and of a
    /// splitter, merger or sorter what waits there.
    pub fn stores(&self, mut each: impl FnMut(Store)) {
        let Node { kind, what, .. } = self.node;
        let mut find = |flow: Flow, parts: &mut dyn Iterator<Item = &Part>| {
            let open = |kind_of: PortKind| {
                let ports = (0u8..).zip(ports_of(self.content, *kind));
                ports.filter(move |(_, p)| p.kind == kind_of && p.flow == flow).map(|p| p.0).cycle()
            };
            let (mut belts, mut pipes) = (open(PortKind::Belt), open(PortKind::Pipe));
            for p in parts {
                let port = if p.liquid { pipes.next() } else { belts.next() }.unwrap_or(NO_PORT);
                each(Store { port, item: p.item, amount: p.have, most: p.holds() });
            }
        };
        match what {
            What::Works(w) => {
                find(Flow::In, &mut w.inputs.iter());
                find(Flow::Out, &mut w.outputs.iter());
            }
            What::Engine(e) => find(Flow::In, &mut e.parts()),
            What::Store(s) => {
                if s.tank.have > 0 {
                    each(Store { port: NO_PORT, item: s.tank.item, amount: s.tank.have, most: s.tank.litres });
                }
                let Some(&(item, amount)) = s.items.first() else { return };
                exits_of(self.content, *kind).for_each(|port| each(Store { port, item, amount, most: 0 }));
            }
            What::Junction(j) => {
                for (exit, item) in exits_of(self.content, *kind).zip(&j.held) {
                    if let Some(item) = *item {
                        each(Store { port: exit, item, amount: 1, most: 1 });
                    }
                }
            }
            What::Tank(t) if t.have > 0 => {
                each(Store { port: NO_PORT, item: t.item, amount: t.have, most: t.litres });
            }
            What::Nothing | What::Tank(_) | What::Tower(_) | What::Clutch(_) | What::Pump(_) => {}
            What::Lever | What::Watcher(_) | What::Gate(_) => {}
        }
    }
}

impl Site {
    fn look_at<'a>(&'a self, content: &'a Content, node: &'a Node) -> MachineLook<'a> {
        let now = self.floor.clock.now;
        let power = |watts: u32| match node.net {
            _ if watts == 0 => 100,
            NONE => 0,
            k => self.nets[k].pct,
        };
        let power_pct = power(watts(content, node.kind));
        let broken = self.pin(node).broken;
        let state = if broken { State::PinBroken } else { State::Rests };
        let look =
            MachineLook { recipe: None, state, about: None, progress: None, power_pct, speed: 100, node, content };
        match &node.what {
            What::Works(w) => {
                let power_pct = power(w.watts);
                let progress = match w.job {
                    Job::Idle => None,
                    Job::Working => share(w.run.left(now), w.total),
                    Job::Blocked => Some(1000),
                };
                let state = state_of(w, node, power_pct, broken);
                let about = match state {
                    State::WaitsForInput => w.missing(),
                    State::OutputFull => w.too_much(),
                    _ => None,
                };
                MachineLook { recipe: w.recipe, state, about, progress, power_pct, speed: w.speed, ..look }
            }
            What::Engine(e) => {
                let state = match (node.on, e.fuelled()) {
                    (false, _) => State::SwitchedOff,
                    _ if broken => State::PinBroken,
                    (_, false) if e.fuels.iter().all(|(p, _)| p.have == 0) => State::NoFuel,
                    (_, false) => State::WaitsForInput,
                    _ if e.free || e.run.pace > 0 => State::Runs,
                    _ => State::Rests,
                };
                let all = e.burning.and_then(|i| e.fuels.get(usize::from(i))).map(|f| u64::from(f.1) * 100);
                MachineLook { state, progress: all.and_then(|all| share(e.run.left(now), all)), ..look }
            }
            What::Junction(j) if !j.filters.is_empty() => {
                let belts = node.ins.iter().filter(|b| **b != NONE).map(|b| &self.floor.belts[*b]);
                let mut arrived = belts.filter(|b| b.ready() <= now).filter_map(Belt::first);
                let about = arrived.find(|item| j.is_lost(*item, &node.outs));
                MachineLook { state: if about.is_some() { State::NoExit } else { State::Rests }, about, ..look }
            }
            What::Tower(t) => {
                let state = match (node.on, broken) {
                    (false, _) => State::SwitchedOff,
                    (_, true) => State::PinBroken,
                    _ if t.flow != 0 || t.gives() > 0 => State::Runs,
                    _ => State::Rests,
                };
                // How full it is.
                let full = (t.at(now).saturating_mul(1000)).checked_div(t.most).map(|f| f as u16);
                MachineLook { state, progress: full, ..look }
            }
            What::Pump(p) => {
                let state = match power_pct {
                    _ if !node.on => State::SwitchedOff,
                    _ if broken => State::PinBroken,
                    0 if node.net == NONE => State::NotConnected,
                    0 => State::NoPower,
                    100 if p.moved > 0 => State::Runs,
                    _ if p.moved > 0 => State::Slowed,
                    // It gets nobody who takes the liquid, or not so high.
                    _ if p.waits => State::OutputFull,
                    _ => State::WaitsForInput,
                };
                let about = p.item.filter(|_| state == State::OutputFull);
                MachineLook { state, about, ..look }
            }
            What::Clutch(_) | What::Lever | What::Watcher(_) | What::Gate(_) if !node.on => {
                MachineLook { state: State::SwitchedOff, ..look }
            }
            What::Store(_) | What::Tank(_) | What::Junction(_) | What::Nothing | What::Clutch(_) => look,
            What::Lever | What::Watcher(_) | What::Gate(_) => look,
        }
    }

    /// Walks once along both lists: with thousands of things that is much faster than to
    /// look each of them up.
    pub(crate) fn look<'a>(
        &'a self,
        content: &'a Content,
        wanted: impl Iterator<Item = EntityId>,
        mut each: impl FnMut(usize, Seen<'a>),
    ) {
        let mut wanted = wanted.enumerate().peekable();
        let Some((_, first)) = wanted.peek().copied() else { return };
        for (entity, built) in self.built.range(first..) {
            while wanted.next_if(|(_, w)| w < entity).is_some() {}
            let Some((_, next)) = wanted.peek() else { return };
            if next > entity {
                continue;
            }
            let Some((i, _)) = wanted.next() else { return };
            match built {
                Built::Node(n) => each(i, Seen::Machine(self.look_at(content, &self.nodes[*n]))),
                Built::Belt { at, .. } => {
                    let belt = &self.floor.belts[*at];
                    each(i, Seen::Belt(Goods { travel: belt.travel, belt, now: self.floor.clock.now }));
                }
                Built::Pipe { from, .. } => each(i, Seen::Pipe(self.pipe_view(*from))),
                Built::Shaft { .. } => {}
            }
        }
    }

    pub(crate) fn counted(&self, entity: EntityId) -> Option<Counted> {
        let node = &self.nodes[self.node(entity).ok()?];
        let now = self.floor.clock.now;
        let made = match &node.what {
            What::Works(w) => Some(w.made.over(now)),
            _ => None,
        };
        let sum = |belts: &[u32], got: bool| {
            belts.iter().filter(|b| **b != NONE).fold((0, u64::MAX), |(n, span): (u32, u64), b| {
                let belt = &self.floor.belts[*b];
                let (more, over) = if got { belt.got.over(now) } else { belt.sent.over(now) };
                (n + more, span.min(over))
            })
        };
        let ((left, out_span), (arrived, in_span)) = (sum(&node.outs, false), sum(&node.ins, true));
        let span = made.map_or(u64::MAX, |m| m.1).min(out_span).min(in_span);
        let span = if span == u64::MAX { 0 } else { span };
        Some(Counted { made: made.map(|m| m.0), left, arrived, ticks: span as u32, whole: span >= crate::tally::WHOLE })
    }

    pub(crate) fn label(&self, entity: EntityId) -> &str {
        match self.built.get(&entity) {
            Some(Built::Node(n)) => match &self.nodes[*n].what {
                What::Store(s) => &s.label,
                _ => "",
            },
            _ => "",
        }
    }

    pub(crate) fn limits(&self, entity: EntityId) -> &[(Option<ItemId>, u32)] {
        match self.node(entity).ok().map(|n| &self.nodes[n].what) {
            Some(What::Store(s)) => &s.limits,
            _ => &[],
        }
    }

    pub(crate) fn worked(&self, entity: EntityId) -> Option<u8> {
        match &self.nodes[self.node(entity).ok()?].what {
            What::Works(w) if w.work > 0 => w.share.percent(self.floor.clock.now),
            _ => None,
        }
    }

    /// `State::Runs` or `Slowed`, without looking at anything else.
    pub(crate) fn is_at_work(&self, entity: EntityId) -> bool {
        self.node(entity).is_ok_and(|n| self.works_now(&self.nodes[n]))
    }

    pub(crate) fn works_now(&self, node: &Node) -> bool {
        let What::Works(w) = &node.what else { return false };
        let power_pct = match node.net {
            _ if w.watts == 0 => 100,
            NONE => 0,
            k => self.nets[k].pct,
        };
        matches!(state_of(w, node, power_pct, self.pin(node).broken), State::Runs | State::Slowed)
    }

    /// Every machine that is at work and heard, and how loud it is in hundredths.
    pub(crate) fn each_noise(&self, content: &Content, mut each: impl FnMut(EntityId, u64)) {
        for n in 0..self.nodes.len() {
            let node = &self.nodes[n];
            let at_work = match &node.what {
                What::Works(w) => {
                    let power_pct = match node.net {
                        _ if w.watts == 0 => 100,
                        NONE => 0,
                        k => self.nets[k].pct,
                    };
                    matches!(state_of(w, node, power_pct, self.pin(node).broken), State::Runs | State::Slowed)
                }
                // A wheel turns with whatever hangs on it, and an engine that burns is heard.
                What::Engine(e) => node.on && e.watts > 0 && node.net != NONE && (e.free || e.burning.is_some()),
                _ => false,
            };
            let Kind::Machine(id) = node.kind else { continue };
            let loud = if at_work { content.noise_of(id, node.muffled) } else { 0 };
            let quiet = |m| node.make().touch(content, id, m).noise_pct;
            let loud = loud * content.machine(id).filter(|_| loud > 0).map_or(100, |m| u64::from(quiet(m))) / 100;
            if loud > 0 {
                each(node.entity, loud);
            }
        }
    }

    pub(crate) fn noise(&self, content: &Content) -> (u64, Option<EntityId>) {
        let (mut sum, mut loudest) = (0u64, None::<(u64, EntityId)>);
        self.each_noise(content, |entity, loud| {
            sum = sum.saturating_add(loud);
            if loudest.is_none_or(|(most, first)| (loud, first) > (most, entity)) {
                loudest = Some((loud, entity));
            }
        });
        (sum, loudest.map(|l| l.1))
    }

    pub(crate) fn glimpse<'a>(&'a self, content: &'a Content, entity: EntityId) -> Option<MachineLook<'a>> {
        Some(self.look_at(content, &self.nodes[self.node(entity).ok()?]))
    }

    pub(crate) fn view(&self, content: &Content, entity: EntityId) -> Option<View> {
        let node = &self.nodes[self.node(entity).ok()?];
        let MachineLook { recipe, state, about, progress, power_pct, speed, .. } = self.look_at(content, node);
        let watts = match &node.what {
            What::Works(w) => w.draw,
            _ => watts(content, node.kind),
        };
        let mut fastest = fastest(content, node.kind, boosts(&node.parts));
        if let Kind::Machine(id) = node.kind {
            if let Some(m) = content.machine(id) {
                let most = effects(content, id, m, &node.make()).most_setting;
                fastest = fastest.map(|f| f.min(most));
            }
        }
        let filters = match &node.what {
            What::Junction(j) => exits_of(content, node.kind).zip(j.filters.iter().cloned()).collect(),
            _ => vec![],
        };
        let machine = match node.kind {
            Kind::Machine(id) => content.machine(id),
            Kind::Junction(_) => None,
        };
        let pattern = match &node.what {
            What::Works(w) if w.pattern => w.chosen(),
            _ => vec![],
        };
        Some(View {
            pattern,
            warm_pct: match &node.what {
                What::Works(w) => w.care.as_ref().and_then(|c| {
                    let mut c = c.clone();
                    c.pass(self.floor.clock.now, w.is_working());
                    let ticks = c.warms?.ticks;
                    Some((u64::from(c.heat) * 100 / u64::from(ticks)) as u8)
                }),
                _ => None,
            },
            hungry: match &node.what {
                What::Works(w) if w.work > 0 => w.care.as_ref().and_then(|c| c.hungry(w.work, w.rate)),
                _ => None,
            },
            bed: self.bed_view(content, node),
            tier: node.grade.tier,
            craft: node.craft,
            lines: node.lines,
            aid: node.aid,
            muffled: node.muffled,
            tiers: machine.map_or(0, |m| m.tiers.len().min(255) as u8),
            key_part: machine.and_then(|m| node.grade.key_part(m)),
            part_missing: machine.is_some_and(|m| node.grade.is_missing(m)),
            recipe,
            on: node.on,
            rank: match node.what {
                What::Clutch(c) => c.rank,
                _ => 0,
            },
            state,
            about,
            inside: to_stacks(held(node, false)),
            progress,
            power_pct,
            speed,
            fastest,
            parts: node.parts,
            watts,
            most_items: rules(content, node.kind),
            filters,
        })
    }
}
