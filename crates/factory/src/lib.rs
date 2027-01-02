//! Machines, belts, pipes, power, carts and routes.
//!
//! A `Factory` holds all sites. It changes only in two ways: `change` between two ticks
//! and `tick`. The same content, changes and ticks always give the same state and hash,
//! also after saving and loading in between.
//!
//! What a machine does:
//! - A belt fills an input only up to two runs. A player can put in a whole stack, and
//!   products pile up to a stack (or two runs, if that is more). Then the machine stops.
//! - Output k of a recipe leaves through belt exit k modulo the number of belt exits. Of
//!   several at one exit the first in the recipe goes first. A chest gives its lowest item.
//! - Inputs count as inside until the products are there; `used` and `made` rise together.
//!   Fuel is `burnt` when it is lit.
//! - A machine that needs power starts only on a network. Each network is weighed once a
//!   second, and at the start of the next tick when a shaft comes or goes. A switch and a
//!   new speed work at once.
//! - With too little power all machines of a network slow down evenly. When that lasts, or
//!   is far too little, its safety pin breaks and it stands still until a player puts the
//!   pin back. A shaft that can't carry what has to go through it slows them too, but wears no
//!   pin: see `slip.rs`. While nobody of the team is online, pins hold. Joined networks share a
//!   broken pin, and both halves of a cut one keep it.
//! - Levers, watchers and signal gates work the switches of others: see `signals.rs`.
//! - A splitter, merger or sorter takes in one item a tick, from its entrances in turn, for
//!   the exit that has waited longest. Each exit has a place for one item, where it waits for
//!   room on the belt. It keeps its place there when the belt goes or the filter changes.
//! - After an update of the content, a machine whose items no longer fit its recipe loses
//!   the recipe, and everything inside is parked: it waits for a player and hinders nothing.
//!   A run goes on with what it took. A belt keeps the speed it was built with.
//!
//! - Liquids count in litres and never leave a machine by hand. How pipes work is in
//!   `pipes.rs`. Whoever takes down a machine or changes its recipe loses the liquid in it.
//!
//! - What runs into a mine while it digs is a product that has to go out through pipes: without
//!   room for it the digging stops.
//!
//! Not there yet, and refused: gases, carts, and machines other than engines with a second
//! supply.

mod belt;
mod clock;
mod drain;
mod fields;
mod flow;
mod look;
mod network;
mod node;
mod pipes;
mod power;
mod share;
mod sharing;
mod signals;
mod site;
mod slab;
mod slip;
mod state;
mod tally;
mod why;

pub use fields::{BedView, Line, STRENGTHS};
pub use look::{Goods, MachineLook, Seen, State, Store, NO_PORT};
pub use network::{Drive, Joined, Load, Network, Strength};
pub use signals::Signals;
pub use site::takes;
pub use slip::Slip;
pub use why::{Beginning, Overview, Root, Short, Stands, Survey, Traces, Why};

use ff_api::{EntityId, Filter, PlayerId, PortRef, Refusal, SiteChange, SiteId, Stack};
use ff_base::{Bad, Reader};
use ff_content::{Amounts, Content, Craft, Guild, ItemId, Lines, Machine, MachineId, RecipeId, Tier, Touch};
pub use node::{Aid, MOST_WATER};
use node::{Grade, Kind, Node, Slots};
use site::{Built, Site};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// What goes in and out of the world through factories, for the proof that nothing
/// appears or vanishes: extracted + made + put = used + burnt + taken + inside.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Flows {
    pub extracted: u64,
    pub made: u64,
    pub used: u64,
    pub burnt: u64,
    pub put: u64,
    /// By `Take`, and everything handed back by `Remove` and `SetRecipe`.
    pub taken: u64,
}

/// What a player sees when looking at a machine.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct View {
    /// The recipes of a pattern, the one being worked on first; empty for every other machine.
    pub pattern: Vec<RecipeId>,
    /// Of an oven that warms up: 0 cold, 100 hot.
    pub warm_pct: Option<u8>,
    /// What a part of it uses up and lacks for the next run: the part only takes until then.
    pub hungry: Option<ItemId>,
    /// Of a bed in which crops grow.
    pub bed: Option<BedView>,
    /// Whose craft it carries.
    pub craft: Option<Craft>,
    /// How far it is refined.
    pub lines: Lines,
    /// What guild clocks and a raid give it.
    pub aid: Aid,
    /// Wrapped in wool and greased: quieter, but slower.
    pub muffled: bool,
    /// How often it has been improved: the first tier of `Machine::tiers` is 1.
    pub tier: u8,
    /// How many tiers there are for this machine.
    pub tiers: u8,
    /// What its tier asks for, whether it is in or not.
    pub key_part: Option<ItemId>,
    /// The key part of its tier isn't in, so it works like the tier before.
    pub part_missing: bool,
    pub recipe: Option<RecipeId>,
    pub on: bool,
    /// Of a clutch: when it opens by itself, 1 first, 0 never.
    pub rank: u8,
    pub state: State,
    /// What it waits for, what there is no room for, or what no exit is for: the first one if
    /// there are several. Set with `WaitsForInput`, `OutputFull` and `NoExit` only.
    pub about: Option<ItemId>,
    /// Everything inside, without what is being worked on.
    pub inside: Vec<Stack>,
    /// 0 to 1000; `None` when it isn't working.
    pub progress: Option<u16>,
    /// 0 to 100; 100 for things that need no power.
    pub power_pct: u8,
    /// Set by a player, in percent; 100 for things that have only one speed.
    pub speed: u8,
    /// The highest speed that can be set; `None` for things that have only one.
    pub fastest: Option<u8>,
    /// What is in the slots: tool, drive, mount, then three for speed parts.
    pub parts: Slots,
    /// What it draws while it works, at this speed.
    pub watts: u32,
    /// Of a sorter: each exit, as a port, and what it lets through.
    pub filters: Vec<(u8, Filter)>,
    /// How many items one of them can name; 0 when it is no sorter.
    pub most_items: u32,
}

impl View {
    /// The tier as players and the raid rules count it: a plain machine is tier 1.
    pub fn shown_tier(&self) -> u8 {
        self.tier.saturating_add(1)
    }
}

/// A belt with everything on it, to draw it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct BeltView {
    /// Ticks from one end to the other.
    pub travel: u32,
    /// From the end to the start: item, ticks travelled so far, and ticks travelled one
    /// tick later if nothing leaves the belt until then.
    pub items: Vec<(ItemId, u32, u32)>,
}

/// The power network of a machine, in watts.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Power {
    /// What its generators can give now: those that are switched on and have fuel.
    pub supply: u64,
    /// What the machines ask for that are at work now. If it is more than `supply`, all of them
    /// slow down; behind a broken pin it is what they would ask for.
    pub demand: u64,
    /// If all its machines worked at once, each at the speed that is set. Also those that are
    /// switched off or have no recipe.
    pub most: u64,
}

/// What a pipe and all that hangs together with it does, to draw it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PipeView {
    /// The same for all pipes that hang together: the first machine or tank on them.
    pub network: EntityId,
    /// What ran through in the last second, or else what waits in the tanks.
    pub liquid: Option<ItemId>,
    /// Through all of them in the last second. 0 right after loading or building.
    pub litres: u32,
}

/// See `Factory::counted`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counted {
    /// Pieces of its first product that came out of finished runs; `None` for what makes nothing.
    pub made: Option<u32>,
    /// Items it put on belts, and items that arrived to it from belts.
    pub left: u32,
    pub arrived: u32,
    /// Over how many ticks, and whether that is the whole five minutes. Until then the numbers
    /// are those of the start and no rate should be read from them.
    pub ticks: u32,
    pub whole: bool,
}

#[derive(Clone)]
pub struct Factory {
    sites: Vec<Site>,
    /// Sum over all sites, made when somebody asks for it.
    totals: OnceLock<BTreeMap<ItemId, Flows>>,
}

impl Factory {
    pub fn new(_content: &Content, sites: u16) -> Self {
        let site = Site::default();
        Self { sites: vec![site; usize::from(sites)], totals: OnceLock::new() }
    }

    fn plan(&self, content: &Content, site: SiteId, change: &SiteChange) -> Result<site::Plan, Refusal> {
        let s = self.sites.get(usize::from(site.0)).ok_or(Refusal::NoSuchThing {})?;
        match change {
            SiteChange::AddMachine { entity, .. }
            | SiteChange::AddJunction { entity, .. }
            | SiteChange::AddBelt { entity, .. }
            | SiteChange::AddShaft { entity, .. }
            | SiteChange::AddPipe { entity, .. }
                if self.site_of(*entity).is_some() =>
            {
                Err(Refusal::Invalid {})
            }
            _ => s.plan(content, change),
        }
    }

    fn site_of(&self, entity: EntityId) -> Option<&Site> {
        self.sites.iter().find(|s| s.built.contains_key(&entity))
    }

    /// Would `change` succeed right now? Changes nothing.
    pub fn check(&self, content: &Content, site: SiteId, change: &SiteChange) -> Result<(), Refusal> {
        self.plan(content, site, change).map(|_| ())
    }

    /// Carries out a change, or refuses and leaves everything as it was. Gives back the
    /// items that come out: taken ones, and everything that was inside something removed.
    pub fn change(&mut self, content: &Content, site: SiteId, change: &SiteChange) -> Result<Vec<Stack>, Refusal> {
        let plan = self.plan(content, site, change)?;
        self.totals.take();
        Ok(self.sites[usize::from(site.0)].apply(content, plan))
    }

    /// Computes one tick (50 ms) of every site.
    pub fn tick(&mut self, content: &Content) {
        self.totals.take();
        self.sites.iter_mut().for_each(|s| s.tick(content));
    }

    /// How many runs of which recipe the machines of a site have finished in the last tick.
    pub fn finished(&self, site: SiteId) -> impl Iterator<Item = (MachineId, RecipeId, u32)> + '_ {
        let site = self.sites.get(usize::from(site.0));
        site.into_iter().flat_map(|s| &s.finished).map(|((machine, recipe), runs)| (*machine, *recipe, *runs))
    }

    /// The same for one site alone, for clients that mirror it.
    pub fn tick_site(&mut self, content: &Content, site: SiteId) {
        self.totals.take();
        if let Some(s) = self.sites.get_mut(usize::from(site.0)) {
            s.tick(content);
        }
    }

    pub fn view(&self, content: &Content, entity: EntityId) -> Option<View> {
        self.site_of(entity)?.view(content, entity)
    }

    /// What a machine does, without all that [`Self::view`] tells besides.
    pub fn glimpse<'a>(&'a self, content: &'a Content, entity: EntityId) -> Option<MachineLook<'a>> {
        self.site_of(entity)?.glimpse(content, entity)
    }

    /// Whether this machine is at work now, at whatever pace.
    pub fn is_at_work(&self, entity: EntityId) -> bool {
        self.site_of(entity).is_some_and(|site| site.is_at_work(entity))
    }

    /// What the working machines of a site are heard as: their loudness in hundredths, added up, and the loudest of
    /// them (of equals the first).
    pub fn noise(&self, content: &Content, site: SiteId) -> (u64, Option<EntityId>) {
        self.sites.get(usize::from(site.0)).map_or((0, None), |s| s.noise(content))
    }

    /// How loud each working machine of a site is, in hundredths, those that are heard at all.
    pub fn noises(&self, content: &Content, site: SiteId) -> Vec<(EntityId, u64)> {
        let mut all = vec![];
        if let Some(s) = self.sites.get(usize::from(site.0)) {
            s.each_noise(content, |entity, loud| all.push((entity, loud)));
        }
        all
    }

    /// Whether a machine is muffled, and how loud it is while it works, in hundredths. `None` for one that can't be
    /// muffled: one that makes no noise.
    pub fn muffling(&self, content: &Content, entity: EntityId) -> Option<(bool, u64)> {
        let site = self.site_of(entity)?;
        let Built::Node(n) = site.built.get(&entity)? else { return None };
        let node = &site.nodes[*n];
        let (Kind::Machine(id), node::What::Works(_) | node::What::Engine(_)) = (node.kind, &node.what) else {
            return None;
        };
        let loud = content.noise_of(id, node.muffled);
        (content.machine(id)?.loudness > 0).then_some((node.muffled, loud))
    }

    /// How many more of this item fit into a store; `None` for anything else.
    pub fn room(&self, content: &Content, entity: EntityId, item: ItemId) -> Option<u32> {
        self.site_of(entity)?.room(content, entity, item)
    }

    /// How much of the last minute (60 to 70 seconds) a crafter or extractor has worked, in
    /// percent, at whatever speed. A new recipe and loading start it anew, so it is the same on
    /// the server and in a mirror only if both have run for that long: it is for showing, and
    /// nothing may be decided by it. `None` without a recipe, before the first tick, and for
    /// everything else.
    pub fn worked(&self, entity: EntityId) -> Option<u8> {
        self.site_of(entity)?.worked(entity)
    }

    /// The most of this good that a player's limit lets a store hold; `None` without one. Whatever
    /// takes goods from somewhere before it puts them into a store asks this first.
    pub fn limit(&self, entity: EntityId, item: ItemId) -> Option<u32> {
        let limits = self.limits(entity);
        let of = |item| limits.iter().find(|l| l.0 == item).map(|l| l.1);
        of(Some(item)).or_else(|| of(None))
    }

    /// What a thing has made, sent on and received in the last five minutes; three things that are
    /// not the same, since a full store gives a burst and a blocked exit holds goods back. Only
    /// for showing, like `worked`. `None` for what is no machine or junction.
    pub fn counted(&self, entity: EntityId) -> Option<Counted> {
        self.site_of(entity)?.counted(entity)
    }

    /// The limits a player has set on a store: see `PlayerCommand::SetStoreLimit`. Empty for all
    /// other things.
    pub fn limits(&self, entity: EntityId) -> &[(Option<ItemId>, u32)] {
        self.site_of(entity).map_or(&[], |s| s.limits(entity))
    }

    /// What a player has written on a store: see `PlayerCommand::SetStoreLabel`. Empty without a label.
    pub fn label(&self, entity: EntityId) -> &str {
        self.site_of(entity).map_or("", |s| s.label(entity))
    }

    /// The liquids in this, and of each how much would go into joined tanks and how much would be lost, were it
    /// taken down or set to another recipe now. In litres; empty for what holds none.
    pub fn liquid_at_risk(&self, content: &Content, entity: EntityId) -> Vec<(ItemId, u32, u32)> {
        self.site_of(entity).map_or(vec![], |s| s.liquid_at_risk(content, entity, &[], &mut Default::default()))
    }

    /// Would taking all of these down together lose liquid? Their own tanks take none of it, and what one of
    /// them drains takes room from the next.
    pub fn taking_down_spills(&self, content: &Content, going: &[EntityId]) -> bool {
        let mut rooms = BTreeMap::new();
        going.iter().any(|e| {
            let Some(site) = self.sites.iter().position(|s| s.built.contains_key(e)) else { return false };
            let room = rooms.entry(site).or_default();
            self.sites[site].liquid_at_risk(content, *e, going, room).iter().any(|l| l.2 > 0)
        })
    }

    /// Would `change`, a change of recipe, lose liquid that no joined tank takes?
    pub fn recipe_spills(&self, content: &Content, site: SiteId, change: &SiteChange) -> bool {
        let SiteChange::SetRecipe { entity, .. } = change else { return false };
        let Ok(plan) = self.plan(content, site, change) else { return false };
        let s = &self.sites[usize::from(site.0)];
        s.would_lose_liquid(content, &plan) && self.liquid_at_risk(content, *entity).iter().any(|l| l.2 > 0)
    }

    /// The items that stand first when the goods of a store are shown, as the players arranged
    /// them; empty for everything else.
    pub fn order(&self, entity: EntityId) -> &[ItemId] {
        self.site_of(entity).map_or(&[], |s| s.order(entity))
    }

    /// Whether a station that works by force has all of it. True for a plain store.
    pub fn powered(&self, entity: EntityId) -> bool {
        self.site_of(entity).is_some_and(|s| s.powered(entity))
    }

    /// The liquid in the tank of a yard for wagons and barges, and how many litres more fit.
    /// `None` for everything else.
    pub fn yard_tank(&self, entity: EntityId) -> Option<(Option<(ItemId, u32)>, u32)> {
        self.site_of(entity)?.yard_tank(entity)
    }

    /// The power network that a machine or gearbox hangs on. `None` without one. Walks through
    /// the whole network, so it is for one window and not for all machines in sight.
    pub fn power(&self, entity: EntityId) -> Option<Power> {
        self.site_of(entity)?.power(entity)
    }

    /// Looks at many things of one site at once: `each` gets every machine, junction and belt
    /// of `wanted` (in rising order), with its place in that list. The rest is left out.
    pub fn look<'a>(
        &'a self,
        content: &'a Content,
        site: SiteId,
        wanted: impl IntoIterator<Item = EntityId>,
        each: impl FnMut(usize, Seen<'a>),
    ) {
        if let Some(s) = self.sites.get(usize::from(site.0)) {
            s.look(content, wanted.into_iter(), each);
        }
    }

    /// What `Remove` or a new recipe would hand back right now: everything inside, the
    /// inputs of the run being worked on included. One entry per item, in rising order.
    /// Liquids are lost and not in it.
    pub fn contents(&self, content: &Content, entity: EntityId) -> Vec<Stack> {
        let mut all = self.site_of(entity).map_or(vec![], |s| s.stacks(entity, true));
        all.retain(|s| site::is_solid(content, s.item));
        all
    }

    /// What can be taken out by hand right now: `contents` without what is being worked on.
    pub fn takeable(&self, content: &Content, entity: EntityId) -> Vec<Stack> {
        let mut all = self.site_of(entity).map_or(vec![], |s| s.stacks(entity, false));
        all.retain(|s| site::is_solid(content, s.item));
        all
    }

    /// The solids in a machine, one pile at a time: what `contents` would give, without
    /// searching the sites or making a list. For whoever looks through a whole factory.
    pub fn each_inside(&self, content: &Content, site: SiteId, entity: EntityId, mut each: impl FnMut(ItemId, u32)) {
        let Some(site) = self.sites.get(usize::from(site.0)) else { return };
        if let Some(Built::Node(n)) = site.built.get(&entity) {
            site::each_held(&site.nodes[*n], true, &mut |item, amount| {
                if site::is_solid(content, item) {
                    each(item, amount);
                }
            });
        }
    }

    /// What the tiers of a machine have cost, with the key parts that are in it.
    pub fn built_in(&self, content: &Content, entity: EntityId) -> Amounts {
        let Some((m, grade)) = self.graded(content, entity) else { return vec![] };
        let mut all: Amounts = self.parts(entity).into_iter().flatten().map(|part| (part, 1)).collect();
        if let Some((true, _)) = self.muffling(content, entity) {
            if let Some(Kind::Machine(id)) = self.kind_of(entity) {
                all.extend(content.muffle_cost(id));
            }
        }
        for (i, tier) in m.tiers.iter().take(grade.tier.into()).enumerate() {
            all.extend(&tier.build_cost);
            if i + 1 < grade.tier.into() || grade.part {
                all.extend(tier.key_part.map(|part| (part, 1)));
            }
        }
        all
    }

    fn made(&self, entity: EntityId) -> Option<&Node> {
        let site = self.site_of(entity)?;
        match site.built.get(&entity)? {
            Built::Node(n) => Some(&site.nodes[*n]),
            _ => None,
        }
    }

    /// The craft that a machine carries, and whose it is; `None` also when it is no machine.
    pub fn craft(&self, entity: EntityId) -> Option<(Craft, Option<PlayerId>)> {
        self.made(entity).and_then(|n| Some((n.craft?, n.maker)))
    }

    /// Whether a machine of this site was made by this player as a member of that guild.
    pub fn has_craft_of(&self, site: SiteId, player: PlayerId, guild: Guild) -> bool {
        self.sites.get(usize::from(site.0)).is_some_and(|s| s.has_craft_of(player, guild))
    }

    /// How far a machine is refined.
    pub fn lines(&self, entity: EntityId) -> Lines {
        self.made(entity).map_or(Lines::default(), |n| n.lines)
    }

    /// What its craft makes of a machine together with these lines, whether it has them or not.
    pub fn touch(&self, content: &Content, entity: EntityId, lines: Lines) -> Option<Touch> {
        let node = self.made(entity)?;
        let node::Kind::Machine(id) = node.kind else { return None };
        Some(node::Make { lines, ..node.make() }.touch(content, id, content.machine(id)?))
    }

    /// What a machine that works, or one that the wind or a river drives, gets from outside; `None` for everything else.
    pub fn aid(&self, entity: EntityId) -> Option<Aid> {
        let site = self.site_of(entity)?;
        match site.built.get(&entity)? {
            Built::Node(n) if site.nodes[*n].what.takes_aid() => Some(site.nodes[*n].aid),
            _ => None,
        }
    }

    /// How much of its water the river gives a water wheel or mill pond, in percent; `None` for all else.
    pub fn water(&self, content: &Content, entity: EntityId) -> Option<u8> {
        let site = self.site_of(entity)?;
        site.water_of(content, site.node(entity).ok()?)
    }

    /// What is in the slots of a machine: tool, drive, mount, then three for speed parts.
    pub fn parts(&self, entity: EntityId) -> Slots {
        let node = self.site_of(entity).and_then(|site| match site.built.get(&entity)? {
            Built::Node(n) => Some(&site.nodes[*n]),
            _ => None,
        });
        node.map_or_else(Slots::default, |n| n.parts)
    }

    /// The goods that find no room when a belt is cut into two of these travel times.
    pub fn split_leaves(&self, entity: EntityId, first: u32, second: u32) -> Vec<Stack> {
        let Some(site) = self.site_of(entity) else { return vec![] };
        let Some(site::Built::Belt { at, .. }) = site.built.get(&entity) else { return vec![] };
        let (belt, now) = (&site.floor.belts[*at], site.floor.clock.now);
        let halves = [second, first].into_iter().zip(belt.halved(second, now));
        let left = halves.flat_map(|(travel, goods)| belt::Belt::new(travel, belt.gap, 0, 0).take_over(goods, now));
        left.map(|item| Stack { item, amount: 1 }).collect()
    }

    /// What stays in a machine after `Refit`, as its part of `built_in`, and the goods that
    /// come out because they have no room.
    pub fn refit_keeps(
        &self,
        content: &Content,
        entity: EntityId,
        kind: MachineId,
    ) -> Result<(Amounts, Vec<Stack>), Refusal> {
        let site = self.site_of(entity).ok_or(Refusal::NoSuchThing {})?;
        let (node, out) = site.refitted(content, site.node(entity)?, kind)?;
        Ok((node.parts.into_iter().flatten().map(|part| (part, 1)).collect(), out))
    }

    /// The key part that the machine's tier asks for, whether it is in or not.
    pub fn key_part(&self, content: &Content, entity: EntityId) -> Option<ItemId> {
        let (m, grade) = self.graded(content, entity)?;
        grade.key_part(m)
    }

    /// What the parts of a machine do against raiders: how long its key part takes to pull out, in percent, and
    /// whether that rings a bell.
    pub fn guard(&self, content: &Content, entity: EntityId) -> (u16, bool) {
        let id = match self.site_of(entity).and_then(|site| Some((site, site.built.get(&entity)?))) {
            Some((site, Built::Node(n))) => site.nodes[*n].kind,
            _ => return (100, false),
        };
        let (Some((m, grade)), Kind::Machine(id)) = (self.graded(content, entity), id) else { return (100, false) };
        let parts = self.parts(entity);
        let awake = || node::awake(content, id, m, grade, parts);
        let own = self.made(entity).map_or(100, |n| n.make().touch(content, id, m).pull_pct);
        let pull = awake().fold(own.into(), |pct: u64, p| pct * u64::from(p.pull_pct) / 100);
        (pull.clamp(1, 1000) as u16, awake().any(|p| p.bell))
    }

    /// What `Upgrade` would make of the machine; `check` says whether it is possible now.
    pub fn next_tier<'a>(&self, content: &'a Content, entity: EntityId) -> Option<&'a Tier> {
        let (m, grade) = self.graded(content, entity)?;
        m.tiers.get(usize::from(grade.tier))
    }

    fn kind_of(&self, entity: EntityId) -> Option<Kind> {
        let site = self.site_of(entity)?;
        match site.built.get(&entity)? {
            Built::Node(n) => Some(site.nodes[*n].kind),
            _ => None,
        }
    }

    fn graded<'a>(&self, content: &'a Content, entity: EntityId) -> Option<(&'a Machine, Grade)> {
        let site = self.site_of(entity)?;
        match site.built.get(&entity)? {
            Built::Node(n) => {
                let node = &site.nodes[*n];
                let Kind::Machine(id) = node.kind else { return None };
                Some((content.machine(id)?, node.grade))
            }
            _ => None,
        }
    }

    /// Items on a belt from its end to its start: item, and ticks travelled so far.
    pub fn belt_items(&self, entity: EntityId) -> Vec<(ItemId, u32)> {
        let Some(site) = self.site_of(entity) else { return vec![] };
        match site.built.get(&entity) {
            Some(Built::Belt { at, .. }) => site.floor.belts[*at].items(site.floor.clock.now).collect(),
            _ => vec![],
        }
    }

    /// The same with what is needed to draw the items between two ticks.
    pub fn belt_view(&self, entity: EntityId) -> Option<BeltView> {
        let site = self.site_of(entity)?;
        let Built::Belt { at, .. } = site.built.get(&entity)? else { return None };
        let (belt, now) = (&site.floor.belts[*at], site.floor.clock.now);
        let items = belt.items(now).zip(belt.items(now + 1)).map(|((item, a), (_, b))| (item, a, b)).collect();
        Some(BeltView { travel: belt.travel, items })
    }

    pub fn pipe_view(&self, entity: EntityId) -> Option<PipeView> {
        let site = self.site_of(entity)?;
        let Built::Pipe { from, .. } = site.built.get(&entity)? else { return None };
        Some(site.pipe_view(*from))
    }

    /// Is something connected to this port?
    pub fn port_used(&self, port: PortRef) -> bool {
        self.sites.iter().any(|s| s.ports.contains_key(&port))
    }

    /// All items inside machines, stores and on belts, also those being worked on.
    pub fn inside(&self) -> BTreeMap<ItemId, u64> {
        let mut sum = BTreeMap::new();
        for site in &self.sites {
            for entity in site.built.keys() {
                for s in site.stacks(*entity, true) {
                    *sum.entry(s.item).or_default() += u64::from(s.amount);
                }
            }
        }
        sum
    }

    pub fn flows(&self) -> &BTreeMap<ItemId, Flows> {
        self.totals.get_or_init(|| {
            let mut sum = BTreeMap::<ItemId, Flows>::new();
            for (item, f) in self.sites.iter().flat_map(Site::flows) {
                let s = sum.entry(item).or_default();
                for (all, n) in [
                    (&mut s.extracted, f.extracted),
                    (&mut s.made, f.made),
                    (&mut s.used, f.used),
                    (&mut s.burnt, f.burnt),
                    (&mut s.put, f.put),
                    (&mut s.taken, f.taken),
                ] {
                    *all = all.saturating_add(n);
                }
            }
            sum
        })
    }

    /// The complete state of one site: for its hash, for saves and for mirrors.
    pub fn write_site(&self, site: SiteId, out: &mut Vec<u8>) {
        if let Some(s) = self.sites.get(usize::from(site.0)) {
            s.write(out);
        }
    }

    /// Tells the pipes of a site that have no heights where their ends are. Saves from before
    /// heights counted have none; for all others this changes nothing.
    pub fn level_pipes(&mut self, site: SiteId, high: impl Fn(PortRef) -> Option<i32>) {
        if let Some(s) = self.sites.get_mut(usize::from(site.0)) {
            s.level_pipes(high);
        }
    }

    /// Replaces a site by what `write_site` wrote. Bytes may come from a damaged file:
    /// they are checked, and never cause a panic now or in a later tick.
    pub fn read_site(&mut self, content: &Content, site: SiteId, r: &mut Reader) -> Result<(), Bad> {
        let at = usize::from(site.0);
        if at >= self.sites.len() {
            return Err(Bad::Value);
        }
        let new = Site::read(content, r)?;
        let elsewhere = |e: &EntityId| self.sites.iter().enumerate().any(|(i, s)| i != at && s.built.contains_key(e));
        if new.built.keys().any(elsewhere) {
            return Err(Bad::Value);
        }
        self.totals.take();
        self.sites[at] = new;
        Ok(())
    }
}
