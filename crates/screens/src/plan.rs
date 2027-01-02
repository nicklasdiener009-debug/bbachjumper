//! The factory planner: which machines make so much of a product, and what they need.
//!
//! It solves the same sums as `tools/content-checker`, and `tests/agrees_with_checker.py`
//! compares the two: the fewest machines that make the amount, with every by-product used up
//! unless it can be sold or thrown away.

use crate::simplex::{solve, Is, Row};
use crate::{Amount, Catalogue, Machine, Open, PerMin, Touch};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// The row for force. No item has this id.
pub const POWER: &str = "$power";
const TINY: f64 = 1e-6;
/// How many rounds, and steps in a round, the search for fewer buildings takes.
const TRIES: usize = 12;

/// How a machine is set: speed setting, tier and chosen parts.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Setup {
    pub speed: f64,
    pub tier: usize,
    pub parts: Vec<String>,
    /// What the craft it carries and its refining make of it.
    pub touch: Touch,
    /// What guild clocks nearby and a raid its team went out on give it: percent faster, and percent less force.
    pub aid_speed: f64,
    pub aid_force: f64,
    /// What a muffled machine does of its speed, and a muffled engine of its force, in percent.
    pub muffle_pct: f64,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            speed: 100.0,
            tier: 0,
            parts: Vec::new(),
            touch: Touch::default(),
            aid_speed: 0.0,
            aid_force: 0.0,
            muffle_pct: 100.0,
        }
    }
}

/// One way to use one machine, with amounts for one machine that never waits.
#[derive(Clone, Debug, Serialize)]
pub struct Process {
    /// `<recipe>@<machine>`, `<resource>@<machine>` or `<fuel>@<machine>`.
    pub id: String,
    /// `recipe`, `extract` or `power`.
    pub kind: &'static str,
    /// The recipe, resource or fuel.
    pub of: String,
    pub machine: String,
    pub inputs: Vec<PerMin>,
    pub outputs: Vec<PerMin>,
    /// The item it is run for.
    pub main: String,
    pub power_kw: f64,
    pub gives_kw: f64,
    /// Percent of a plain machine at the normal setting.
    pub speed_pct: f64,
}

struct Factors {
    speed: f64,
    power: f64,
    by_product: f64,
    inputs: f64,
    free_every: f64,
    output: f64,
    fuel_time: f64,
    supply: Vec<PerMin>,
}

fn factors(all: &Catalogue, machine: &Machine, setup: &Setup) -> Factors {
    let mut f = Factors {
        speed: setup.speed,
        power: machine.power_at(setup.speed),
        by_product: 1.0,
        inputs: 1.0,
        free_every: f64::INFINITY,
        output: 1.0,
        fuel_time: 1.0,
        supply: Vec::new(),
    };
    if let Some(tier) = setup.tier.checked_sub(1).and_then(|t| machine.tiers.get(t)) {
        f.speed *= tier.speed_pct / 100.0;
        f.power *= tier.power_pct / 100.0;
    }
    for e in setup.parts.iter().filter_map(|p| all.parts.get(p)).map(|p| &p.effects) {
        f.speed *= e.speed_pct / 100.0;
        f.power *= e.power_pct / 100.0;
        f.by_product *= e.by_product_pct / 100.0;
        f.output *= e.output_pct / 100.0;
        f.fuel_time *= e.fuel_time_pct / 100.0;
        if e.free_run_every > 0.0 {
            f.free_every = f.free_every.min(e.free_run_every);
        }
        f.supply.extend(e.supply.iter().cloned());
    }
    let t = &setup.touch;
    f.speed *= t.speed_pct / 100.0;
    f.power *= t.power_pct / 100.0;
    f.by_product *= t.waste_pct / 100.0;
    f.output *= t.force_pct / 100.0;
    f.fuel_time *= t.fuel_pct / 100.0;
    if t.free_every > 0.0 {
        f.free_every = f.free_every.min(t.free_every);
    }
    // One run in so many takes nothing, and only the most frequent of all counts.
    f.inputs = 1.0 - 1.0 / f.free_every;
    f.speed *= 1.0 + setup.aid_speed / 100.0;
    if machine.kind == "generator" {
        f.output *= 1.0 + setup.aid_speed / 100.0;
    }
    f.power *= 1.0 - setup.aid_force / 100.0;
    if machine.kind == "generator" {
        f.output *= setup.muffle_pct / 100.0;
    } else {
        f.speed *= setup.muffle_pct / 100.0;
    }
    // Rounded down once, at the end. The small extra keeps 70 from becoming 69.99.
    f.speed = (f.speed + TINY).floor().max(1.0);
    f.power = (f.power + TINY).floor();
    f
}

fn rates(amounts: &[Amount], runs: f64, by_product: f64) -> Vec<PerMin> {
    let times = |a: &Amount| if a.by_product { by_product } else { 1.0 };
    amounts.iter().map(|a| PerMin { item: a.item.clone(), per_min: a.amount * runs * times(a) }).collect()
}

/// `of` is a recipe, a resource or a fuel, whichever the machine uses.
pub fn process(all: &Catalogue, of: &str, machine: &str, setup: &Setup) -> Option<Process> {
    let m = all.machines.get(machine)?;
    let f = factors(all, m, setup);
    let mut p = Process {
        id: format!("{of}@{machine}"),
        kind: "recipe",
        of: of.to_owned(),
        machine: machine.to_owned(),
        inputs: Vec::new(),
        outputs: Vec::new(),
        main: String::new(),
        power_kw: m.power_w / 1000.0 * f.power / 100.0,
        gives_kw: 0.0,
        speed_pct: f.speed,
    };
    match m.kind.as_str() {
        "extractor" => {
            m.extracts.iter().find(|r| *r == of)?;
            let item = &all.resources.get(of)?.item;
            p.kind = "extract";
            p.main.clone_from(item);
            p.outputs.push(PerMin { item: item.clone(), per_min: m.extract_per_min * f.speed / 100.0 });
        }
        "generator" => {
            p.kind = "power";
            p.main = POWER.to_owned();
            p.power_kw = 0.0;
            p.speed_pct = 100.0;
            p.gives_kw = m.generates_w / 1000.0 * f.output;
            p.inputs = m.needs.clone();
            if m.fuels.is_empty() {
                (of.is_empty()).then_some(())?;
            } else {
                let fuel = m.fuels.iter().find(|x| x.item == of)?;
                let burnt = 60_000.0 / (fuel.duration_ms * f.fuel_time);
                p.inputs.push(PerMin { item: of.to_owned(), per_min: burnt });
                p.outputs = fuel
                    .leaves
                    .iter()
                    .map(|l| PerMin { item: l.item.clone(), per_min: burnt * l.amount / l.per_fuel })
                    .collect();
            }
        }
        _ => {
            let r = all.recipes.get(of).filter(|r| r.machines.iter().any(|x| x == machine))?;
            let runs = 60_000.0 / r.duration_ms * f.speed / 100.0;
            p.main = r.main().to_owned();
            p.inputs = rates(&r.inputs, runs * f.inputs, 1.0);
            p.outputs = rates(&r.outputs, runs, f.by_product);
            // A craft that gets more out of what leaves something over.
            let extra = setup.touch.extra_every;
            if extra > 0.0 && p.outputs.len() > 1 {
                p.outputs[0].per_min *= 1.0 + 1.0 / extra;
            }
            p.power_kw = r.power_w.unwrap_or(m.power_w) / 1000.0 * f.power / 100.0;
        }
    }
    p.inputs.extend(f.supply);
    Some(p)
}

/// Every process a team can run with what it has unlocked.
pub fn processes(all: &Catalogue, open: &Open, setups: &BTreeMap<String, Setup>) -> Vec<Process> {
    let plain = Setup::default();
    let mut out = Vec::new();
    let mut add = |of: &str, machine: &str| {
        let setup = setups.get(&format!("{of}@{machine}")).unwrap_or(&plain);
        out.extend(process(all, of, machine, setup));
    };
    for r in open.recipes.iter().filter_map(|r| all.recipes.get(r)) {
        r.machines.iter().filter(|m| open.machines.contains(*m)).for_each(|m| add(&r.id, m));
    }
    for m in open.machines.iter().filter_map(|m| all.machines.get(m)) {
        m.extracts.iter().for_each(|r| add(r, &m.id));
        m.fuels.iter().for_each(|f| add(&f.item, &m.id));
        if m.kind == "generator" && m.fuels.is_empty() {
            add("", &m.id);
        }
    }
    out
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wish {
    pub product: String,
    pub per_min: f64,
    /// Which process makes an item, where the player chose one.
    pub pins: BTreeMap<String, String>,
    /// Items that come from elsewhere, such as another site or a chest.
    pub bring: BTreeSet<String>,
    pub setups: BTreeMap<String, Setup>,
    /// `""` leaves the making of force out, `any` picks the engines, else a process id.
    pub power: String,
    /// Look for a plan with fewer buildings, even if they are a little busier.
    pub fewer: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Step {
    pub process: Process,
    /// Machines at work, not rounded.
    pub exact: f64,
    /// Machines to build.
    pub count: f64,
    /// How busy they are.
    pub load_pct: f64,
    /// Steps between this one and the product; the product itself is 0.
    pub rank: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct End {
    /// Place in `steps`.
    pub step: usize,
    pub per_min: f64,
}

/// One product on its way from its makers to its users.
#[derive(Clone, Debug, Serialize)]
pub struct Flow {
    pub item: String,
    pub per_min: f64,
    pub from: Vec<End>,
    pub to: Vec<End>,
    /// The slowest belt or pipe that can carry it, and how many side by side.
    pub carrier: String,
    pub lanes: f64,
}

#[derive(Clone, Debug, Serialize)]
pub struct LeftOver {
    pub item: String,
    pub per_min: f64,
    /// It can't be sold or thrown away, so the line stops when the store is full.
    pub blocks: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Missing {
    pub item: String,
    /// What would open it; empty when nothing does.
    pub unlock: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Plan {
    pub product: String,
    pub per_min: f64,
    pub steps: Vec<Step>,
    pub flows: Vec<Flow>,
    pub raw: Vec<PerMin>,
    pub brought: Vec<PerMin>,
    pub left_over: Vec<LeftOver>,
    /// Not empty when it can't be made yet.
    pub missing: Vec<Missing>,
    /// Force on average, and with every machine working at once.
    pub power_kw: f64,
    pub peak_kw: f64,
    pub cost: Vec<Amount>,
}

/// Net amount of an item one machine adds a minute.
fn net(p: &Process, item: &str) -> f64 {
    let sum = |list: &[PerMin]| list.iter().filter(|x| x.item == item).map(|x| x.per_min).sum::<f64>();
    sum(&p.outputs) - sum(&p.inputs)
}

pub(crate) struct Limits<'a> {
    /// At most this many of a process, by place in the list.
    pub at_most: &'a BTreeMap<usize, f64>,
    /// At most this much force.
    pub force_kw: Option<f64>,
    /// At most this much of an item a minute on its belts.
    pub belts: &'a BTreeMap<String, f64>,
    /// At most this much of an item brought in.
    pub brought: &'a BTreeMap<String, f64>,
}

pub(crate) enum Goal {
    Make(f64),
    /// As much as the limits allow.
    Most,
}

pub(crate) struct Answer {
    /// Machines per process.
    pub machines: Vec<f64>,
    pub made: f64,
    pub brought: BTreeMap<String, f64>,
}

/// The heart of the planner. Every item gets a row: what is made must cover what is used.
/// `waste` allows left-overs that would block the line, but as few as possible.
pub(crate) fn balance(
    all: &Catalogue,
    list: &[Process],
    product: &str,
    goal: &Goal,
    bring: &BTreeSet<String>,
    with_power: bool,
    limits: Option<&Limits>,
    waste: bool,
) -> Option<Answer> {
    let mut cells: BTreeMap<&str, Vec<(usize, f64)>> = BTreeMap::new();
    for (n, p) in list.iter().enumerate() {
        let used: BTreeSet<&str> = p.inputs.iter().chain(&p.outputs).map(|x| x.item.as_str()).collect();
        for item in used {
            cells.entry(item).or_default().push((n, net(p, item)));
        }
        if with_power {
            cells.entry(POWER).or_default().push((n, p.gives_kw - p.power_kw));
        }
    }
    cells.entry(product).or_default();
    let mut cost: Vec<f64> = vec![if matches!(goal, Goal::Most) { TINY } else { 1.0 }; list.len()];
    let mut supplied = Vec::new();
    for item in bring {
        if let Some(row) = cells.get_mut(item.as_str()) {
            row.push((cost.len(), 1.0));
            supplied.push((item, cost.len()));
            cost.push(0.0);
        }
    }
    let made = cost.len();
    let least = if let Goal::Make(n) = goal { *n } else { 0.0 };
    cost.push(if matches!(goal, Goal::Most) { -1.0 } else { 0.0 });
    cells.entry(product).or_default().push((made, -1.0));

    let mut rows = vec![Row { cells: vec![(made, 1.0)], is: Is::AtLeast, limit: least }];
    if let Goal::Make(n) = goal {
        rows[0] = Row { cells: vec![(made, 1.0)], is: Is::Exactly, limit: *n };
    }
    let mut too_much = Vec::new();
    for (&item, row) in &cells {
        let mut row = row.clone();
        let free = item == POWER || all.items.get(item).is_none_or(|i| i.may_be_left_over());
        if !free && waste {
            row.push((cost.len(), -1.0));
            too_much.push(cost.len());
            cost.push(0.0);
        }
        rows.push(Row { cells: row, is: if free { Is::AtLeast } else { Is::Exactly }, limit: 0.0 });
    }
    if let Some(l) = limits {
        for (&n, &most) in l.at_most {
            rows.push(Row { cells: vec![(n, 1.0)], is: Is::AtMost, limit: most });
        }
        for (item, &most) in l.belts {
            let out = |p: &Process| p.outputs.iter().filter(|x| x.item == *item).map(|x| x.per_min).sum::<f64>();
            let carried = list.iter().enumerate().map(|(n, p)| (n, out(p))).filter(|c| c.1 > 0.0).collect();
            rows.push(Row { cells: carried, is: Is::AtMost, limit: most });
        }
        for (item, col) in &supplied {
            if let Some(&most) = l.brought.get(*item) {
                rows.push(Row { cells: vec![(*col, 1.0)], is: Is::AtMost, limit: most });
            }
        }
        if let Some(kw) = l.force_kw {
            let used = list.iter().enumerate().map(|(n, p)| (n, p.power_kw)).collect();
            rows.push(Row { cells: used, is: Is::AtMost, limit: kw });
        }
    }
    let x = if waste {
        let mut only = vec![0.0; cost.len()];
        too_much.iter().for_each(|&c| only[c] = 1.0);
        let least = solve(&only, &rows)?;
        let sum: f64 = too_much.iter().map(|&c| least[c]).sum();
        let row = too_much.iter().map(|&c| (c, 1.0)).collect();
        rows.push(Row { cells: row, is: Is::AtMost, limit: sum * (1.0 + TINY) + TINY });
        solve(&cost, &rows)?
    } else {
        solve(&cost, &rows)?
    };
    Some(Answer {
        machines: x[..list.len()].to_vec(),
        made: x[made],
        brought: supplied.iter().map(|(i, c)| ((*i).clone(), x[*c])).filter(|b| b.1 > TINY).collect(),
    })
}

/// Drops everything that can't matter: what is neither needed, nor uses up something that
/// may not be left over.
fn relevant(all: &Catalogue, list: Vec<Process>, wish: &Wish) -> Vec<Process> {
    let mut need = BTreeSet::from([wish.product.clone()]);
    if !wish.power.is_empty() {
        need.insert(POWER.to_owned());
    }
    let mut rest = list;
    let mut kept = Vec::new();
    let mut clear: BTreeSet<String> = BTreeSet::new();
    loop {
        let (now, later): (Vec<_>, Vec<_>) = rest.into_iter().partition(|p| {
            (p.gives_kw > 0.0 && need.contains(POWER))
                || p.outputs.iter().any(|o| need.contains(&o.item))
                || p.inputs.iter().any(|i| clear.contains(&i.item))
        });
        rest = later;
        if now.is_empty() {
            return kept;
        }
        for p in &now {
            need.extend(p.inputs.iter().map(|i| i.item.clone()).filter(|i| !wish.bring.contains(i)));
            let stuck = |o: &&PerMin| all.items.get(&o.item).is_some_and(|i| !i.may_be_left_over());
            clear.extend(p.outputs.iter().filter(stuck).map(|o| o.item.clone()));
        }
        kept.extend(now);
    }
}

/// What the team can make at all from the ground up.
fn makeable(list: &[Process], bring: &BTreeSet<String>) -> BTreeSet<String> {
    let mut have = bring.clone();
    loop {
        let before = have.len();
        for p in list {
            if p.inputs.iter().all(|i| have.contains(&i.item)) {
                have.extend(p.outputs.iter().map(|o| o.item.clone()));
            }
        }
        if have.len() == before {
            return have;
        }
    }
}

/// The items at the bottom of "can't be made yet", with what opens them.
fn missing(all: &Catalogue, list: &[Process], wish: &Wish) -> Vec<Missing> {
    let have = makeable(list, &wish.bring);
    let (mut out, mut seen, mut todo) = (Vec::new(), BTreeSet::new(), vec![wish.product.clone()]);
    while let Some(item) = todo.pop() {
        if have.contains(&item) || !seen.insert(item.clone()) {
            continue;
        }
        let makers: Vec<_> = list.iter().filter(|p| p.outputs.iter().any(|o| o.item == item)).collect();
        if makers.is_empty() {
            // no machine ever digs what is only gathered by hand, and there is another way to make the rest
            let by_hand = all.items.get(&item).is_some_and(|i| i.raw) && all.resources.values().all(|r| r.item != item);
            if by_hand && item != wish.product {
                continue;
            }
            let steps = all
                .recipes
                .values()
                .filter(|r| r.outputs.iter().any(|o| o.item == item) && !r.alternate)
                .flat_map(|r| r.machines.iter().map(|m| ("machine", m.as_str())).chain([("recipe", r.id.as_str())]))
                .chain(all.machines.values().flat_map(|m| {
                    let digs = m.extracts.iter().any(|x| all.resources.get(x).is_some_and(|x| x.item == item));
                    digs.then_some(("machine", m.id.as_str()))
                }));
            let known: BTreeSet<&str> =
                list.iter().map(|p| p.of.as_str()).chain(list.iter().map(|p| p.machine.as_str())).collect();
            let unlock = steps
                .filter(|(_, id)| !known.contains(id))
                .filter_map(|(kind, id)| all.given_by(kind, id))
                .min_by_key(|u| (all.stage_order(&u.stage), u.order))
                .map_or(String::new(), |u| u.id.clone());
            out.push(Missing { item, unlock });
        } else {
            todo.extend(makers.iter().flat_map(|p| p.inputs.iter().map(|i| i.item.clone())));
        }
    }
    out
}

/// Machines to build for so much work.
fn whole(exact: f64) -> f64 {
    (exact - 1e-4).ceil().max(1.0)
}

/// Works out a plan for a team that has unlocked `open`.
pub fn plan(all: &Catalogue, open: &Open, wish: &Wish) -> Plan {
    let every = processes(all, open, &wish.setups);
    let mut plan = Plan { product: wish.product.clone(), per_min: wish.per_min, ..Plan::default() };
    let pinned = |p: &Process| wish.pins.get(&p.main).is_none_or(|id| *id == p.id);
    let powered = |p: &Process| p.kind != "power" || wish.power == "any" || wish.power == p.id;
    // What comes out right in one country only is not counted on, unless it is what is asked for or chosen.
    let anywhere = |p: &Process| {
        let bound = all.recipes.get(&p.of).is_some_and(|r| r.region.is_some() || r.from_m.is_some());
        !bound || p.outputs.iter().any(|o| o.item == wish.product) || wish.pins.get(&p.main) == Some(&p.id)
    };
    // A patch that gives back more of what was sown in it is for starting by hand: where there is another way to get
    // the same, no plan counts on it unless chosen.
    let sows = |p: &Process| p.inputs.iter().any(|i| i.item == p.main);
    let sown = |p: &Process| {
        sows(p) && wish.pins.get(&p.main) != Some(&p.id) && every.iter().any(|q| q.main == p.main && !sows(q))
    };
    let allowed: Vec<Process> = every
        .iter()
        .filter(|p| {
            anywhere(p)
                && !sown(p)
                && pinned(p)
                && powered(p)
                && !(wish.bring.contains(&p.main) && p.main != wish.product)
        })
        .cloned()
        .collect();
    let mut list = relevant(all, allowed, wish);
    let make = Goal::Make(wish.per_min.max(0.0));
    let power = !wish.power.is_empty();
    let answer = |list: &[Process]| {
        let one = |waste| balance(all, list, &wish.product, &make, &wish.bring, power, None, waste);
        one(false).or_else(|| one(true))
    };
    let Some(mut best) = answer(&list) else {
        plan.missing = missing(all, &list, wish);
        if plan.missing.is_empty() {
            plan.missing.push(Missing { item: wish.product.clone(), unlock: String::new() });
        }
        return plan;
    };
    if wish.fewer {
        // Building a whole machine for a hundredth of its work is a waste. Try without each of
        // the least busy ones, and keep what needs fewer buildings.
        for _ in 0..TRIES {
            let mut idle: Vec<_> =
                best.machines.iter().copied().enumerate().filter(|x| x.1 > TINY && x.1 < 0.5).collect();
            idle.sort_by(|a, b| a.1.total_cmp(&b.1));
            let buildings = |a: &Answer| a.machines.iter().filter(|&&x| x > TINY).map(|&x| whole(x)).sum::<f64>();
            let better = idle.iter().take(TRIES).find_map(|&(n, _)| {
                let used = |k: usize| k != n && best.machines[k] > TINY;
                let or_other = |k: usize| k != n && (used(k) || list[k].main == list[n].main);
                let fewer: Vec<Process> =
                    list.iter().enumerate().filter(|(k, _)| or_other(*k)).map(|(_, p)| p.clone()).collect();
                let other = balance(all, &fewer, &wish.product, &make, &wish.bring, power, None, false)?;
                (buildings(&other) < buildings(&best)).then_some((fewer, other))
            });
            let Some((fewer, other)) = better else { break };
            (list, best) = (fewer, other);
        }
    }
    for (p, &exact) in list.iter().zip(&best.machines).filter(|(_, &x)| x > TINY) {
        let count = whole(exact);
        plan.steps.push(Step { process: p.clone(), exact, count, load_pct: exact / count * 100.0, rank: 0 });
    }
    plan.brought = best.brought.into_iter().map(|(item, per_min)| PerMin { item, per_min }).collect();
    finish(all, open, &mut plan);
    plan
}

fn finish(all: &Catalogue, open: &Open, plan: &mut Plan) {
    let mut flows: BTreeMap<String, (Vec<End>, Vec<End>)> = BTreeMap::new();
    let mut cost: BTreeMap<&str, f64> = BTreeMap::new();
    for (step, s) in plan.steps.iter().enumerate() {
        for o in &s.process.outputs {
            flows.entry(o.item.clone()).or_default().0.push(End { step, per_min: o.per_min * s.exact });
        }
        for i in &s.process.inputs {
            flows.entry(i.item.clone()).or_default().1.push(End { step, per_min: i.per_min * s.exact });
        }
        plan.power_kw += s.process.power_kw * s.exact;
        plan.peak_kw += s.process.power_kw * s.count;
        for a in all.machines.get(&s.process.machine).into_iter().flat_map(|m| &m.build_cost) {
            *cost.entry(&a.item).or_default() += a.amount * s.count;
        }
    }
    plan.cost = cost.into_iter().map(|(i, amount)| Amount { item: i.to_owned(), amount, by_product: false }).collect();
    for (item, (from, to)) in flows {
        let sum = |ends: &[End]| ends.iter().map(|e| e.per_min).sum::<f64>();
        let brought = plan.brought.iter().filter(|b| b.item == item).map(|b| b.per_min).sum::<f64>();
        let wanted = if item == plan.product { plan.per_min } else { 0.0 };
        let made = sum(&from) + brought;
        let over = made - sum(&to) - wanted;
        let known = all.items.get(&item);
        if over > 1e-4 * made.max(1.0) {
            let blocks = known.is_some_and(|i| !i.may_be_left_over());
            plan.left_over.push(LeftOver { item: item.clone(), per_min: over, blocks });
        }
        if known.is_some_and(|i| i.raw) {
            plan.raw.push(PerMin { item: item.clone(), per_min: made });
        }
        let (carrier, lanes) = carrier(all, open, known.is_none_or(|i| i.solid()), made);
        plan.flows.push(Flow { item, per_min: made, from, to, carrier, lanes });
    }
    plan.raw.sort_by(|a, b| b.per_min.total_cmp(&a.per_min));
    rank(plan);
    let mut place: Vec<usize> = (0..plan.steps.len()).collect();
    place.sort_by(|&a, &b| {
        let key = |n: usize| (plan.steps[n].rank, plan.steps[n].process.kind == "power");
        key(a).cmp(&key(b)).then(plan.steps[a].process.id.cmp(&plan.steps[b].process.id))
    });
    let mut new = vec![0; place.len()];
    place.iter().enumerate().for_each(|(n, &old)| new[old] = n);
    plan.steps = place.iter().map(|&n| plan.steps[n].clone()).collect();
    for f in &mut plan.flows {
        f.from.iter_mut().chain(&mut f.to).for_each(|e| e.step = new[e.step]);
    }
}

/// The slowest belt or pipe that is fast enough, else several of the fastest.
pub(crate) fn carrier(all: &Catalogue, open: &Open, solid: bool, per_min: f64) -> (String, f64) {
    let kind = if solid { "belt" } else { "pipe" };
    let speed = |t: &&crate::Transport| if solid { t.per_min } else { t.litres_per_min };
    let mut fit: Vec<_> =
        all.transports.values().filter(|t| t.kind == kind && open.transports.contains(&t.id)).collect();
    fit.sort_by(|a, b| speed(a).total_cmp(&speed(b)));
    let enough = fit.iter().find(|t| speed(t) + TINY >= per_min).or(fit.last());
    enough.map_or((String::new(), 0.0), |t| (t.id.clone(), (per_min / speed(t) - TINY).ceil().max(1.0)))
}

/// Steps between a machine and the product. Where goods go round in a circle, the piece that
/// leads back towards the start is left out.
fn rank(plan: &mut Plan) {
    let n = plan.steps.len();
    let mut makers = vec![BTreeSet::new(); n];
    for f in &plan.flows {
        for b in &f.to {
            makers[b.step].extend(f.from.iter().map(|a| a.step).filter(|&a| a != b.step));
        }
    }
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by_key(|&s| plan.steps[s].process.main != plan.product);
    // Walk from the product back to the ground.
    let (mut seen, mut on_way, mut edges) = (vec![false; n], vec![false; n], Vec::new());
    for root in order {
        let mut todo = vec![(root, false)];
        while let Some((at, closing)) = todo.pop() {
            if closing {
                on_way[at] = false;
            } else if !seen[at] {
                (seen[at], on_way[at]) = (true, true);
                todo.push((at, true));
                for &m in &makers[at] {
                    todo.push((m, false));
                    if !on_way[m] {
                        edges.push((at, m));
                    }
                }
            }
        }
    }
    let mut ranks = vec![0; n];
    for _ in 0..n {
        for &(user, maker) in &edges {
            ranks[maker] = ranks[maker].max(ranks[user] + 1).min(n);
        }
    }
    for s in 0..n {
        let has_user = edges.iter().any(|e| e.1 == s);
        if !has_user && plan.steps[s].process.main != plan.product {
            // It only clears away a left-over: stand beside whoever makes that.
            let near = makers[s].iter().map(|&m| ranks[m]).min().unwrap_or(1);
            ranks[s] = near.saturating_sub(1);
        }
    }
    plan.steps.iter_mut().zip(ranks).for_each(|(s, r)| s.rank = r);
}
