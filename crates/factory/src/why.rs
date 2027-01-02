//! Why something stands still, followed along belts, pipes and shafts to where the trouble
//! begins: a row of benches waits for planks, because the saw has no force, because the engine
//! has no coal. And the same for a whole team at once, a little in each tick: [`Survey`].

use crate::node::Kind;
use crate::site::{is_solid, Built, Site};
use crate::{Factory, MachineLook, State};
use ff_api::{EntityId, PortRef, TeamId};
use ff_base::TICKS_PER_SECOND;
use ff_content::{Content, ItemId, Machine, MachineKind, TransportKind};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// So many things are looked at to find one maker or taker, and so many steps are followed.
const MOST_SEEN: usize = 400;
const MOST_STEPS: usize = 12;

/// Something that stands still, and why.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Stands {
    pub entity: EntityId,
    pub state: State,
    /// What it waits for or has no room for.
    pub about: Option<ItemId>,
}

/// What is true of the last thing of the chain, besides its state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Beginning {
    /// Its own state says all.
    Itself,
    /// No belt or pipe comes from anything that makes or holds what it waits for.
    NobodyBrings,
    /// This runs, and makes what is waited for, but not enough or not here yet.
    TooLittle(EntityId),
    /// No belt or pipe leads to anything that uses what it is full of.
    NobodyTakes,
    /// This runs, and uses it, but not as fast as it comes.
    TakesTooLittle(EntityId),
    /// This chest or tank is full and nothing leads away from it.
    FullStore(EntityId),
    /// This lies at the end of its belt, and it has no use for it.
    WrongGoods(ItemId),
    /// Its liquid is there, but nothing brings it as high as its opening.
    TooHigh,
    /// The belt or lift that ends at this is slower than others on the way and is at its limit.
    SlowPiece(EntityId),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Why {
    /// From the thing that was asked about to where the trouble begins.
    pub chain: Vec<Stands>,
    pub beginning: Beginning,
}

/// What was found out already. Keep one for many questions about the same moment.
#[derive(Default)]
pub struct Traces {
    done: BTreeMap<EntityId, Why>,
    /// How many things were looked at for it: what it cost.
    looks: usize,
}

/// Which way along the lines.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Makers,
    Takers,
    /// Along shafts, both ways.
    Engines,
}

enum Found {
    Next(Stands),
    End(Beginning),
}

fn stopped(state: State) -> bool {
    !matches!(state, State::Rests | State::Runs | State::Slowed)
}

/// Whether any of these lies in it.
fn holds(look: &MachineLook, items: &[ItemId]) -> bool {
    let mut found = false;
    look.inside(|item, amount| found |= amount > 0 && items.contains(&item));
    found
}

impl Factory {
    /// Why this stands still. `None` when it doesn't, or isn't here.
    pub fn why(&self, content: &Content, entity: EntityId, known: &mut Traces) -> Option<Why> {
        Look { site: self.site_of(entity)?, content }.why(entity, known)
    }
}

/// One site, looked at with the content it was built with.
#[derive(Clone, Copy)]
struct Look<'a> {
    site: &'a Site,
    content: &'a Content,
}

impl<'a> Look<'a> {
    fn glimpse(self, entity: EntityId) -> Option<MachineLook<'a>> {
        self.site.glimpse(self.content, entity)
    }

    fn why(self, entity: EntityId, known: &mut Traces) -> Option<Why> {
        let mut chain = vec![self.stands(entity)?];
        let beginning = loop {
            let last = &chain[chain.len() - 1];
            if let Some(more) = known.done.get(&last.entity) {
                // A circle that leads back to where we are would never end.
                if more.chain.iter().skip(1).all(|m| chain.iter().all(|c| c.entity != m.entity)) {
                    let more = more.clone();
                    chain.extend(more.chain.into_iter().skip(1));
                    break more.beginning;
                }
            }
            let next = match last.state {
                State::WaitsForInput | State::NoFuel => {
                    if let Some(item) = self.wrong_goods(last.entity) {
                        break Beginning::WrongGoods(item);
                    }
                    // Only for a liquid; a look at a large body of pipes counts like many.
                    let liquid = |i: &ItemId| !is_solid(self.content, *i);
                    if self.wanted(last).iter().any(liquid)
                        && self.site.too_high(self.content, last.entity, &mut known.looks)
                    {
                        break Beginning::TooHigh;
                    }
                    self.search(last.entity, Way::Makers, &self.wanted(last), &mut known.looks)
                }
                State::OutputFull => self.search(last.entity, Way::Takers, last.about.as_slice(), &mut known.looks),
                State::NoPower => self.search(last.entity, Way::Engines, &[], &mut known.looks),
                _ => Found::End(Beginning::Itself),
            };
            match next {
                Found::End(why) => break why,
                Found::Next(next) => {
                    if chain.len() >= MOST_STEPS || chain.iter().any(|c| c.entity == next.entity) {
                        break Beginning::Itself;
                    }
                    chain.push(next);
                }
            }
        };
        for i in 0..chain.len() {
            let rest = || Why { chain: chain[i..].to_vec(), beginning };
            known.done.entry(chain[i].entity).or_insert_with(rest);
        }
        Some(Why { chain, beginning })
    }

    fn stands(self, entity: EntityId) -> Option<Stands> {
        let view = self.glimpse(entity).filter(|v| stopped(v.state))?;
        Some(Stands { entity, state: view.state, about: view.about })
    }

    fn kind_of(self, entity: EntityId) -> Option<&'a Machine> {
        match self.site.nodes[self.site.node(entity).ok()?].kind {
            Kind::Machine(id) => self.content.machine(id),
            Kind::Junction(_) => None,
        }
    }

    /// The lines at the ports of this.
    fn lines(self, entity: EntityId) -> impl Iterator<Item = &'a Built> {
        let ports = PortRef { entity, port: 0 }..=PortRef { entity, port: u8::MAX };
        self.site.ports.range(ports).filter_map(move |(_, line)| self.site.built.get(line))
    }

    /// What would help something that waits: the item it names, or any fuel.
    fn wanted(self, s: &Stands) -> Vec<ItemId> {
        if let Some(item) = s.about {
            return vec![item];
        }
        let Some(machine) = self.kind_of(s.entity) else { return vec![] };
        let has = |item: ItemId| self.glimpse(s.entity).is_some_and(|look| holds(&look, &[item]));
        // With fuel inside it is the second supply that is missing, such as water.
        if machine.fuels.iter().any(|f| has(f.item)) {
            machine.needs.iter().map(|n| n.0).filter(|i| !has(*i)).collect()
        } else {
            machine.fuels.iter().map(|f| f.item).collect()
        }
    }

    /// What lies at the end of a belt to this machine and will never go in.
    fn wrong_goods(self, entity: EntityId) -> Option<ItemId> {
        let (machine, recipe) = (self.kind_of(entity)?, self.glimpse(entity)?.recipe);
        let now = self.site.floor.clock.now;
        let mut arrived = self.lines(entity).filter_map(|line| {
            let Built::Belt { at, to, .. } = line else { return None };
            let belt = Some(&self.site.floor.belts[*at]).filter(|b| to.entity == entity && b.ready() <= now)?;
            belt.first()
        });
        arrived.find(|item| !self.uses(machine, recipe, &[*item]))
    }

    /// The nearest thing along the lines that explains it. One that runs counts before one that
    /// stands: then goods do come, or are taken away.
    fn search(self, from: EntityId, way: Way, items: &[ItemId], looks: &mut usize) -> Found {
        if way == Way::Makers && items.is_empty() {
            return Found::End(Beginning::Itself);
        }
        let mut seen = BTreeSet::from([from]);
        let mut open = VecDeque::from([from]);
        let mut standing = None;
        let mut full = None;
        // Looked for once: the walk it takes is as long as this one.
        let mut sought = false;
        let mut slow = |maker, taker, looks: &mut usize| {
            (!std::mem::replace(&mut sought, true)).then(|| self.slow_piece(maker, taker, looks)).flatten()
        };
        while let Some(at) = open.pop_front() {
            for (next, solid) in self.beside(at, way) {
                if seen.len() >= MOST_SEEN || !seen.insert(next) {
                    continue;
                }
                *looks += 1;
                let Some(view) = self.glimpse(next) else { continue };
                let Some(machine) = self.kind_of(next) else {
                    // A clutch that is open lets no force through, a pump that stands no liquid, and
                    // what no exit of a sorter is for holds up all that comes behind it.
                    let blocks = match view.state {
                        State::SwitchedOff | State::NoExit => true,
                        state => way == Way::Makers && !solid && stopped(state),
                    };
                    if blocks {
                        let new = Stands { entity: next, state: view.state, about: view.about };
                        standing.get_or_insert(new);
                    } else {
                        open.push_back(next);
                    }
                    continue;
                };
                let stands = || Stands { entity: next, state: view.state, about: view.about };
                match way {
                    Way::Engines => {
                        if machine.kind == MachineKind::Generator {
                            // One that runs or rests can't be why there is no force at all.
                            if stopped(view.state) {
                                standing.get_or_insert_with(stands);
                            }
                        }
                        open.push_back(next);
                    }
                    Way::Makers => {
                        if machine.kind == MachineKind::Storage {
                            if holds(&view, items) {
                                return Found::End(Beginning::TooLittle(next));
                            }
                            open.push_back(next);
                        } else if self.makes(machine, view.recipe, items) {
                            // A maker that is backed up may be so for want of a faster way.
                            if view.state == State::OutputFull {
                                if let Some(end) = slow(next, from, looks) {
                                    return Found::End(Beginning::SlowPiece(end));
                                }
                            }
                            if !stopped(view.state) {
                                return Found::End(Beginning::TooLittle(next));
                            }
                            standing.get_or_insert_with(stands);
                        }
                    }
                    Way::Takers => {
                        if machine.kind == MachineKind::Storage {
                            full = full.or(self.beside(next, way).is_empty().then_some(next));
                            open.push_back(next);
                        } else if self.uses(machine, view.recipe, items) {
                            if !stopped(view.state) || view.state == State::WaitsForInput {
                                if let Some(end) = slow(from, next, looks) {
                                    return Found::End(Beginning::SlowPiece(end));
                                }
                            }
                            if !stopped(view.state) {
                                return Found::End(Beginning::TakesTooLittle(next));
                            }
                            standing.get_or_insert_with(stands);
                        }
                    }
                }
            }
        }
        match (standing, full, way) {
            (Some(next), ..) => Found::Next(next),
            (None, Some(store), _) => Found::End(Beginning::FullStore(store)),
            (None, None, Way::Makers) => Found::End(Beginning::NobodyBrings),
            (None, None, Way::Takers) => Found::End(Beginning::NobodyTakes),
            (None, None, Way::Engines) => Found::End(Beginning::Itself),
        }
    }

    /// Where the slowest belt or lift leads on the shortest way from `maker` to `taker`, if it is slower than another on that way
    /// and carried nearly all it can in the last minutes.
    fn slow_piece(self, maker: EntityId, taker: EntityId, looks: &mut usize) -> Option<EntityId> {
        // Backwards from the taker; each place remembers the belt that leads on from it.
        let mut on: BTreeMap<EntityId, Option<(EntityId, EntityId)>> = BTreeMap::from([(taker, None)]);
        let mut open = VecDeque::from([taker]);
        while let Some(at) = open.pop_front().filter(|_| !on.contains_key(&maker) && on.len() < MOST_SEEN) {
            let ports = PortRef { entity: at, port: 0 }..=PortRef { entity: at, port: u8::MAX };
            for (_, line) in self.site.ports.range(ports) {
                let Some(Built::Belt { from, to, .. }) = self.site.built.get(line) else { continue };
                if to.entity == at && !on.contains_key(&from.entity) {
                    on.insert(from.entity, Some((*line, at)));
                    open.push_back(from.entity);
                }
            }
        }
        *looks += on.len();
        let mut way = vec![];
        let mut at = maker;
        while let Some(Some((line, next))) = on.get(&at) {
            let Some(Built::Belt { kind, at: belt, .. }) = self.site.built.get(line) else { break };
            way.push((self.content.transport(*kind)?.gap_ticks, *next, *belt));
            at = *next;
        }
        // The longer the gap between two items, the slower.
        let fastest = way.iter().map(|w| w.0).min()?;
        let (gap, end, belt) = way.into_iter().max()?;
        let (sent, ticks) = self.site.floor.belts[belt].sent.over(self.site.floor.clock.now);
        // A minute or more, so that a burst is not taken for its pace.
        let minute = 60 * TICKS_PER_SECOND;
        let full = u64::from(sent) * u64::from(gap) * 10 >= ticks * 9;
        (gap > fastest && ticks >= minute && full).then_some(end)
    }

    /// What hangs on the other ends of the lines that go this way, and whether solid goods run there.
    fn beside(self, entity: EntityId, way: Way) -> Vec<(EntityId, bool)> {
        let other = |line: &Built| {
            let (kind, from, to) = match line {
                Built::Belt { kind, from, to, .. } | Built::Pipe { kind, from, to, .. } => (kind, from, to),
                Built::Shaft { kind, a, b } => (kind, a, b),
                Built::Node(_) => return None,
            };
            let kind = self.content.transport(*kind)?.kind;
            let (here, there) = if from.entity == entity { (from, to) } else { (to, from) };
            let goes = match (kind, way) {
                (TransportKind::Shaft, Way::Engines) => true,
                (TransportKind::Pipe, Way::Makers | Way::Takers) => true,
                (TransportKind::Belt | TransportKind::Lift, Way::Makers) => here == to,
                (TransportKind::Belt | TransportKind::Lift, Way::Takers) => here == from,
                _ => false,
            };
            goes.then_some((there.entity, kind != TransportKind::Pipe))
        };
        self.lines(entity).filter_map(other).collect()
    }

    fn makes(self, machine: &Machine, recipe: Option<ff_content::RecipeId>, items: &[ItemId]) -> bool {
        let content = self.content;
        let made = recipe.and_then(|r| content.recipe(r)).map_or(&[][..], |r| &r.outputs);
        let digs = |r: &ff_content::ResourceId| content.resource(*r).is_some_and(|r| items.contains(&r.item));
        // A machine without a recipe may be meant for it, but nobody knows.
        made.iter().any(|(item, _)| items.contains(item)) || machine.extracts.iter().any(digs)
    }

    fn uses(self, machine: &Machine, recipe: Option<ff_content::RecipeId>, items: &[ItemId]) -> bool {
        let used = recipe.and_then(|r| self.content.recipe(r)).map_or(&[][..], |r| &r.inputs);
        let more = machine.needs.iter().map(|n| n.0).chain(machine.fuels.iter().map(|f| f.item));
        used.iter().map(|i| i.0).chain(more).any(|item| items.contains(&item))
    }
}

/// Goods that machines wait for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Short {
    pub item: ItemId,
    /// So many machines stand still for want of it.
    pub waiting: u32,
    /// Lies in the stores of the team.
    pub stored: u64,
    /// Where it begins for most of them, or for the first of these.
    pub root: EntityId,
}

/// A place where trouble begins.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Root {
    pub at: Stands,
    pub beginning: Beginning,
    /// So many machines stand still for it, besides itself.
    pub holds: u32,
}

/// The factory of a team at one look, whatever holds up most first.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Overview {
    /// All that work, without stores, and those of them that work now.
    pub machines: u32,
    pub working: u32,
    pub short: Vec<Short>,
    pub stuck: Vec<Root>,
}

/// A machine that has worked so much of the last minute only draws breath.
const WORKS_WELL_PCT: u8 = 90;

/// Looks through all sites for the machines of one team, some in each tick, so that a very large
/// factory doesn't hold up the world. It changes nothing, and what it says may be a few seconds old.
pub struct Survey {
    team: TeamId,
    site: usize,
    /// The next one of that site.
    next: EntityId,
    known: Traces,
    held: BTreeMap<EntityId, Root>,
    /// Per item, the machines that wait, by where that begins.
    short: BTreeMap<ItemId, BTreeMap<EntityId, u32>>,
    stored: BTreeMap<ItemId, u64>,
    machines: u32,
    working: u32,
}

impl Survey {
    pub fn new(team: TeamId) -> Self {
        Self {
            team,
            site: 0,
            next: EntityId(0),
            known: Traces::default(),
            held: BTreeMap::new(),
            short: BTreeMap::new(),
            stored: BTreeMap::new(),
            machines: 0,
            working: 0,
        }
    }

    /// Goes on for about so many looks at single things. The answer comes when all is seen, with at
    /// most so many lines in each list.
    pub fn go_on(&mut self, factory: &Factory, content: &Content, looks: usize, lines: usize) -> Option<Overview> {
        let mut seen = 0;
        while let Some(site) = factory.sites.get(self.site) {
            let look = Look { site, content };
            for (entity, built) in site.built.range(self.next..) {
                if seen + self.known.looks >= looks {
                    self.known.looks = 0;
                    self.next = *entity;
                    return None;
                }
                seen += 1;
                if matches!(built, Built::Node(n) if site.nodes[*n].team == self.team) {
                    self.see(look, *entity);
                }
            }
            (self.site, self.next) = (self.site + 1, EntityId(0));
        }
        Some(self.sum_up(lines))
    }

    fn see(&mut self, look: Look, entity: EntityId) {
        let (Some(machine), Some(does)) = (look.kind_of(entity), look.glimpse(entity)) else { return };
        if machine.kind == MachineKind::Storage {
            does.inside(|item, n| *self.stored.entry(item).or_default() += u64::from(n));
            return;
        }
        if machine.kind == MachineKind::Special {
            return;
        }
        self.machines += 1;
        self.working += u32::from(matches!(does.state, State::Runs | State::Slowed));
        // What somebody has switched off stands still because they want it to.
        let breathes = matches!(does.state, State::WaitsForInput | State::OutputFull)
            && look.site.worked(entity).is_some_and(|pct| pct >= WORKS_WELL_PCT);
        if does.state == State::SwitchedOff || breathes {
            return;
        }
        let Some(why) = look.why(entity, &mut self.known) else { return };
        let (Some(first), Some(root)) = (why.chain.first(), why.chain.last()) else { return };
        if matches!(first.state, State::WaitsForInput | State::NoFuel) {
            if let Some(item) = look.wanted(first).first() {
                *self.short.entry(*item).or_default().entry(root.entity).or_default() += 1;
            }
        }
        let new = Root { at: root.clone(), beginning: why.beginning, holds: 0 };
        self.held.entry(root.entity).or_insert(new).holds += u32::from(root.entity != entity);
    }

    fn sum_up(&mut self, lines: usize) -> Overview {
        let mut stuck: Vec<Root> = std::mem::take(&mut self.held).into_values().collect();
        stuck.sort_by_key(|r| std::cmp::Reverse(r.holds));
        stuck.truncate(lines);
        let short = std::mem::take(&mut self.short).into_iter().filter_map(|(item, roots)| {
            let most = roots.iter().max_by_key(|(e, n)| (**n, std::cmp::Reverse(**e)))?;
            let stored = self.stored.get(&item).copied().unwrap_or(0);
            Some(Short { item, waiting: roots.values().sum(), stored, root: *most.0 })
        });
        let mut short: Vec<Short> = short.collect();
        short.sort_by_key(|s| std::cmp::Reverse(s.waiting));
        short.truncate(lines);
        Overview { machines: self.machines, working: self.working, short, stuck }
    }
}
