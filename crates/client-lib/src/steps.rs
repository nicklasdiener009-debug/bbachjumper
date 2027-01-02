//! What to do about a machine that stands still, or that gets or makes too little: the next steps, each with what was
//! seen that speaks for it. Only what the sight supports is told, and nothing is laid out for the player.

use crate::glance::place;
use crate::real::standing;
use ff_api::EntityId;
use ff_client_core::{Beginning, Client, MachineState, Shape, Traces};
use ff_content::{ItemId, MachineKind, TransportKind};
use ff_screens::{Flow, Screens, Standing};
use serde_json::{json, Value};

const TICKS_PER_MINUTE: u64 = 60 * ff_base::TICKS_PER_SECOND;
/// Whoever worked more of the last minute than this had no lack of anything.
const BUSY_PCT: u8 = 90;

/// The force that the shafts of a machine give and want, in kW, and how much of its own it gets. Null without shafts.
pub fn force(client: &Client, entity: EntityId) -> Value {
    let (Some(view), Some(net)) = (client.machine(entity), client.power(entity)) else { return Value::Null };
    json!({"pct": view.power_pct, "supply_kw": net.supply as f64 / 1000.0, "demand_kw": net.demand as f64 / 1000.0})
}

/// The next steps for this machine, what helps most first.
pub fn steps(screens: &Screens, client: &Client, entity: EntityId) -> Vec<Value> {
    let why = client.why(entity, &mut Traces::default());
    let Some(why) = why else { return slow(client, entity).into_iter().collect() };
    let Some(root) = why.chain.last() else { return vec![] };
    let about = root.about.map(|i| name(client, i)).unwrap_or_default();
    let one = |what: &str| vec![step(client, what, root.entity, &about)];
    match root.state {
        MachineState::SwitchedOff => one("switch_on"),
        MachineState::NoRecipe => one("choose"),
        MachineState::NotConnected => one("join_shaft"),
        MachineState::NoPower => one("turn_shaft"),
        MachineState::NoExit => one("sorter"),
        MachineState::PinBroken => {
            let mut all = one("pin");
            // Put back it breaks again as long as the shafts are asked for too much.
            all.extend(lacks_force(client, root.entity));
            all
        }
        MachineState::WaitsForInput | MachineState::NoFuel | MachineState::OutputFull => {
            let beginning = why.beginning;
            match beginning {
                Beginning::WrongGoods(goods) => vec![step(client, "clear_belt", root.entity, &name(client, goods))],
                Beginning::NobodyBrings => one("bring"),
                Beginning::NobodyTakes => one("lead_away"),
                Beginning::FullStore(store) => vec![step(client, "empty_store", store, &about)],
                Beginning::TakesTooLittle(by) => vec![step(client, "enough", by, &about)],
                Beginning::TooLittle(from) => match root.about {
                    Some(item) => too_little(screens, client, root.entity, from, item),
                    None => vec![],
                },
                Beginning::TooHigh => one("pump_it_up"),
                Beginning::SlowPiece(into) => vec![step(client, "slow_belt", into, &about)],
                Beginning::Itself => vec![],
            }
        }
        MachineState::Rests | MachineState::Runs | MachineState::Slowed => vec![],
    }
}

fn name(client: &Client, item: ItemId) -> String {
    client.content().item(item).map(|i| i.id.clone()).unwrap_or_default()
}

fn step(client: &Client, what: &str, at: EntityId, item: &str) -> Value {
    json!({"do": what, "at": place(client, at), "item": item})
}

/// It works, but its shafts give too little.
fn slow(client: &Client, entity: EntityId) -> Option<Value> {
    (client.machine(entity)?.state == MachineState::Slowed).then(|| lacks_force(client, entity))?
}

fn lacks_force(client: &Client, entity: EntityId) -> Option<Value> {
    let net = client.power(entity)?;
    let lacks = net.demand.checked_sub(net.supply).filter(|n| *n > 0)?;
    let mut one = step(client, "more_force", entity, "");
    one["kw"] = json!(lacks as f64 / 1000.0);
    Some(one)
}

/// `from` runs or holds what `to` waits for, but too little of it comes. Why: seen from there, back to here.
fn too_little(screens: &Screens, client: &Client, to: EntityId, from: EntityId, item: ItemId) -> Vec<Value> {
    let id = name(client, item);
    let rate = |of: &[Flow]| of.iter().filter(|f| f.item == id).map(|f| f.rated).sum::<f64>();
    let Some(taker) = standing(client, to) else { return vec![] };
    let needs = rate(&screens.flows(&taker).0);
    let mut all = vec![];
    let maker = standing(client, from).filter(|s| !is_store(client, s));
    if let Some(maker) = &maker {
        if let Some(force) = slow(client, from) {
            return vec![force];
        }
        if let Some(worked) = maker.worked.filter(|n| *n < BUSY_PCT) {
            let mut one = step(client, "look_there", from, &id);
            one["worked"] = json!(worked);
            return vec![one];
        }
        let makes = rate(&screens.flows(maker).1);
        // It works all the time and still gives less than is asked for.
        if makes > 0.0 && makes < needs {
            let numbers = |one: &mut Value| {
                one["makes"] = json!(makes);
                one["needs"] = json!(needs);
            };
            if maker.worked.is_some() {
                let mut one = step(client, "another", from, &id);
                one["n"] = json!(((needs - makes) / makes - 1e-6).ceil().max(1.0));
                numbers(&mut one);
                all.push(one);
                let most = client.machine(from).and_then(|v| v.fastest).unwrap_or(0);
                if maker.setup.speed < f64::from(most) {
                    let mut one = step(client, "faster", from, &id);
                    numbers(&mut one);
                    // Below its usual speed that is easier than to build.
                    all.insert(if maker.setup.speed < 100.0 { 0 } else { 1 }, one);
                }
            }
        }
    }
    if let Some(carries) = belts_to(client, to).filter(|n| (*n as f64) < needs) {
        let mut one = step(client, "faster_belt", to, &id);
        (one["makes"], one["needs"]) = (json!(carries), json!(needs));
        all.push(one);
    }
    if all.is_empty() {
        all.push(step(client, if maker.is_some() { "shared" } else { "on_the_way" }, from, &id));
    }
    all
}

fn is_store(client: &Client, s: &Standing) -> bool {
    let kind = client.content().find_machine(&s.machine).and_then(|m| client.content().machine(m));
    kind.is_some_and(|m| m.kind == MachineKind::Storage)
}

/// How much all belts that end here can bring a minute together. `None` without any.
fn belts_to(client: &Client, entity: EntityId) -> Option<u64> {
    let content = client.content();
    let brings = client.building().all().filter_map(|(_, b)| {
        let Shape::Line { kind, to, .. } = &b.shape else { return None };
        let line = content.transport(*kind).filter(|t| matches!(t.kind, TransportKind::Belt | TransportKind::Lift))?;
        (to.entity == entity).then(|| TICKS_PER_MINUTE / u64::from(line.gap_ticks.max(1)))
    });
    brings.reduce(|a, b| a + b)
}
