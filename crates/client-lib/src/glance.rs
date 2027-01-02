//! What a look at something built tells: what it does, what a belt carries, and why a thing
//! stands still, back to where the trouble begins.

use crate::real::{metres, standing};
use crate::signs;
use ff_api::{ApprenticeDoes, BuildKind, EntityId, Filter, PortRef, SignedOn};
use ff_base::Pos;
use ff_client_core::{Beginning, Begins, BuiltAt, Client, MachineState, Shape, Stopped, Strength, Traces, Why};
use ff_content::{ItemId, MachineKind, Source, TransportKind};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const TICKS_PER_MINUTE: u64 = 60 * ff_base::TICKS_PER_SECOND;
/// So many kinds of goods are named.
const MOST_NAMED: usize = 4;
/// So many machines are followed to their trouble for the page of the whole factory, and so many
/// troubles are told.
const MOST_FOLLOWED: usize = 2000;
const MOST_ROOTS: usize = 6;
/// So many things are looked at for goods that are on their way to a machine.
const MOST_PASSED: usize = 60;

fn item(client: &Client, item: ItemId) -> String {
    client.content().item(item).map(|i| i.id.clone()).unwrap_or_default()
}

/// Kind and id of something built, as the words name it.
fn id_of(client: &Client, entity: EntityId) -> Option<(&'static str, String)> {
    let content = client.content();
    Some(match &client.building().get(entity)?.shape {
        Shape::Block { kind: BuildKind::Machine { id }, .. } => ("machine", content.machine(*id)?.id.clone()),
        Shape::Block { kind: BuildKind::Junction { id }, .. } => ("transport", content.transport(*id)?.id.clone()),
        Shape::Line { kind, .. } => ("transport", content.transport(*kind)?.id.clone()),
        Shape::Block { .. } => return None,
    })
}

/// Its name, and how far off in which direction from the player. Null for walls and what else is a structure.
pub fn place(client: &Client, entity: EntityId) -> Value {
    id_of(client, entity).map_or(Value::Null, |named| placed(client, entity, named))
}

/// Like [`place`], also for structures: what the news are about is mostly a wall or a trap.
pub fn place_of_any(client: &Client, entity: EntityId) -> Value {
    let structure = || match client.building().get(entity)?.shape {
        Shape::Block { kind: BuildKind::Structure { id }, .. } => {
            Some(("structure", client.content().structure(id)?.id.clone()))
        }
        _ => None,
    };
    let named = id_of(client, entity).or_else(structure);
    named.map_or(Value::Null, |named| placed(client, entity, named))
}

/// How far off in which direction from the player this place is.
pub fn place_at(client: &Client, at: Pos) -> Value {
    let (m, eighth) = way_to(client, metres(at.x), metres(at.z));
    json!({"m": m, "eighth": eighth})
}

pub(crate) fn way_to(client: &Client, x: f64, z: f64) -> (f64, u8) {
    let feet = client.me().feet;
    let (east, north) = (x - feet[0] / FEET, z - feet[2] / FEET);
    let eighth = (east.atan2(north) / std::f64::consts::FRAC_PI_4).round().rem_euclid(8.0);
    (east.hypot(north), eighth as u8)
}

pub(crate) fn placed(client: &Client, entity: EntityId, (kind, id): (&'static str, String)) -> Value {
    let there = client.building().solid(entity).map(|b| {
        let middle = |a: i32, b: i32| (metres(a) + metres(b)) / 2.0;
        way_to(client, middle(b.low.x, b.high.x), middle(b.low.z, b.high.z))
    });
    json!({"entity": entity.0, "kind": kind, "id": id, "m": there.map(|t| t.0), "eighth": there.map(|t| t.1)})
}

/// `Me::feet` are millimetres.
const FEET: f64 = 1000.0;

/// The state of something in the words of the screens, and the item it is about.
fn state(client: &Client, entity: EntityId) -> Option<(String, String)> {
    if let Some(s) = standing(client, entity) {
        return Some((s.state, s.about));
    }
    let view = client.machine(entity)?;
    let state = match view.state {
        MachineState::Rests | MachineState::Runs | MachineState::Slowed => "working",
        MachineState::WaitsForInput | MachineState::NoFuel => "waiting",
        MachineState::OutputFull => "blocked",
        MachineState::NoPower | MachineState::NotConnected => "no_power",
        MachineState::SwitchedOff => "off",
        MachineState::NoRecipe => "no_recipe",
        MachineState::PinBroken => "pin_broken",
        MachineState::NoExit => "no_exit",
    };
    Some((state.to_owned(), view.about.map(|i| item(client, i)).unwrap_or_default()))
}

/// How many more of this a machine waits for before its next run. `None` when it has enough, or has no recipe with it.
fn lacks(client: &Client, entity: EntityId, about: ItemId) -> Option<u32> {
    let view = client.machine(entity)?;
    let needs = client.content().recipe(view.recipe?)?.inputs.iter().find(|(i, _)| *i == about)?.1;
    let has: u32 = view.inside.iter().filter(|s| s.item == about).map(|s| s.amount).sum();
    needs.checked_sub(has).filter(|n| *n > 0)
}

/// Writes down state and item, and how many of it are missing where that is known.
fn write_state(client: &Client, entity: EntityId, (state, about): (String, String), answer: &mut Value) {
    let waits = (state == "waiting").then(|| client.content().find_item(&about)).flatten();
    if let Some(n) = waits.and_then(|i| lacks(client, entity, i)) {
        answer["lacks"] = json!(n);
    }
    answer["state"] = json!(state);
    answer["about"] = json!(about);
}

/// Whether what comes out of this opening is sure to be let through there: it is the only way on, or a sorter names it.
fn sure_to_leave(client: &Client, from: PortRef, goods: ItemId) -> bool {
    let Some(view) = client.machine(from.entity) else { return false };
    if matches!(view.state, MachineState::SwitchedOff | MachineState::NoExit) {
        return false;
    }
    let names = |f: &Filter| matches!(f, Filter::Items { items } if items.contains(&goods));
    match view.filters.iter().find(|(port, _)| *port == from.port).map(|(_, f)| f) {
        Some(Filter::Items { items }) => return items.contains(&goods),
        Some(Filter::Unnamed {}) => return !view.filters.iter().any(|(_, f)| names(f)),
        Some(Filter::Nothing {}) => return false,
        _ => {}
    }
    let building = client.building();
    let out = |line: &EntityId| {
        let shape = building.get(*line).map(|b| &b.shape);
        matches!(shape, Some(Shape::Line { from: f, .. }) if f.entity == from.entity)
            && client.belt_view(*line).is_some()
    };
    building.removal(from.entity).iter().skip(1).filter(|l| out(l)).count() == 1
}

/// Whether some of these goods already ride towards this machine and nothing can lead them elsewhere.
fn on_way(client: &Client, entity: EntityId, goods: ItemId) -> bool {
    let (content, building) = (client.content(), client.building());
    let passes = |e: EntityId| match building.get(e).map(|b| &b.shape) {
        Some(Shape::Block { kind: BuildKind::Junction { .. }, .. }) => true,
        Some(Shape::Block { kind: BuildKind::Machine { id }, .. }) => {
            content.machine(*id).is_some_and(|m| m.kind == MachineKind::Storage)
        }
        _ => false,
    };
    let (mut seen, mut open) = (BTreeSet::from([entity]), vec![entity]);
    while let Some(at) = open.pop() {
        for line in building.removal(at).into_iter().skip(1) {
            let Some(Shape::Line { from, to, .. }) = building.get(line).map(|b| &b.shape) else { continue };
            let Some(belt) = client.belt_view(line).filter(|_| to.entity == at) else { continue };
            // Behind goods that stand at its end nothing arrives.
            if belt.items.first().is_some_and(|(_, now, next)| now == next) {
                continue;
            }
            if belt.items.iter().any(|(i, ..)| *i == goods) {
                return true;
            }
            let goes_on = seen.len() < MOST_PASSED && passes(from.entity) && sure_to_leave(client, *from, goods);
            if goes_on && seen.insert(from.entity) {
                open.push(from.entity);
            }
        }
    }
    false
}

fn told(client: &Client, why: &Why) -> Value {
    let Some(root) = why.chain.last() else { return Value::Null };
    let mut answer = place(client, root.entity);
    let Some(state) = state(client, root.entity) else { return Value::Null };
    let (beginning, other) = match why.beginning {
        Beginning::Itself => ("", None),
        Beginning::NobodyBrings => ("nobody_brings", None),
        Beginning::TooLittle(e) => ("too_little", Some(e)),
        Beginning::NobodyTakes => ("nobody_takes", None),
        Beginning::TakesTooLittle(e) => ("takes_too_little", Some(e)),
        Beginning::FullStore(e) => ("full_store", Some(e)),
        Beginning::WrongGoods(_) => ("wrong_goods", None),
        Beginning::TooHigh => ("too_high", None),
        Beginning::SlowPiece(e) => ("slow_piece", Some(e)),
    };
    write_state(client, root.entity, state, &mut answer);
    answer["steps"] = json!(why.chain.len());
    answer["beginning"] = json!(beginning);
    answer["other"] = other.map_or(Value::Null, |e| place(client, e));
    if let Beginning::WrongGoods(i) = why.beginning {
        answer["goods"] = json!(item(client, i));
    }
    answer
}

/// Why this one stands still. Null when it doesn't.
pub fn why(client: &Client, entity: EntityId) -> Value {
    client.why(entity, &mut Traces::default()).map_or(Value::Null, |w| told(client, &w))
}

/// The places where the trouble of the whole factory begins, those that hold up most first.
pub fn roots(client: &Client) -> Value {
    let mut known = Traces::default();
    let mut held: BTreeMap<EntityId, (u32, Why)> = BTreeMap::new();
    let own = client.building().all().filter(|(_, b)| {
        let Shape::Block { kind: BuildKind::Machine { id }, .. } = b.shape else { return false };
        b.team == client.team() && client.content().machine(id).is_some_and(|m| m.kind != MachineKind::Storage)
    });
    for (entity, _) in own.take(MOST_FOLLOWED) {
        let Some(why) = client.why(entity, &mut known) else { continue };
        let Some(root) = why.chain.last().map(|s| s.entity) else { continue };
        held.entry(root).or_insert((0, why)).0 += 1;
    }
    let mut all: Vec<(u32, Why)> = held.into_values().collect();
    all.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    let told = |(n, why): &(u32, Why)| {
        let mut one = told(client, why);
        // The place itself is counted, too, when it is a machine.
        one["others"] = json!(n - u32::from(one["kind"] == "machine"));
        one
    };
    all.iter().take(MOST_ROOTS).map(told).collect()
}

/// The same for the whole factory of the team, from the server: also what is out of sight. Null
/// until it has answered.
pub fn overview(client: &Client) -> Value {
    let Some(all) = client.overview() else { return Value::Null };
    let content = client.content();
    let seen = |b: &BuiltAt| {
        let (kind, id) = match b.kind {
            BuildKind::Machine { id } => ("machine", content.machine(id).map(|m| m.id.as_str())),
            BuildKind::Junction { id } => ("transport", content.transport(id).map(|t| t.id.as_str())),
            _ => ("", None),
        };
        let (m, eighth) = way_to(client, metres(b.pos.x), metres(b.pos.z));
        json!({"entity": b.entity.0, "kind": kind, "id": id.unwrap_or_default(), "m": m, "eighth": eighth})
    };
    let short: Vec<Value> = (all.short.iter())
        .map(|s| json!({"item": item(client, s.item), "waiting": s.waiting, "stored": s.stored, "from": seen(&s.from)}))
        .collect();
    let stuck = all.stuck.iter().map(|t| {
        let mut one = seen(&t.at);
        one["state"] = json!(match t.state {
            Stopped::Waits {} => "waiting",
            Stopped::Full {} => "blocked",
            Stopped::NoForce {} => "no_power",
            Stopped::Off {} => "off",
            Stopped::NoRecipe {} => "no_recipe",
            Stopped::PinBroken {} => "pin_broken",
            Stopped::NoExit {} => "no_exit",
        });
        one["about"] = json!(t.about.map(|i| item(client, i)).unwrap_or_default());
        one["others"] = json!(t.holds);
        let (begins, other) = match &t.begins {
            Begins::Itself {} => ("", None),
            Begins::NobodyBrings {} => ("nobody_brings", None),
            Begins::TooLittle { from } => ("too_little", Some(from)),
            Begins::NobodyTakes {} => ("nobody_takes", None),
            Begins::TakesTooLittle { by } => ("takes_too_little", Some(by)),
            Begins::FullStore { store } => ("full_store", Some(store)),
            Begins::WrongGoods { item: goods } => {
                one["goods"] = json!(item(client, *goods));
                ("wrong_goods", None)
            }
            Begins::TooHigh {} => ("too_high", None),
            Begins::SlowPiece { into } => ("slow_piece", Some(into)),
        };
        one["beginning"] = json!(begins);
        one["other"] = other.map_or(Value::Null, seen);
        one
    });
    let stuck: Vec<Value> = stuck.collect();
    json!({"machines": all.machines, "working": all.working, "short": short, "stuck": stuck})
}

/// So many drives and so many machines of a shaft network are told.
const MOST_ON_SHAFTS: usize = 16;

/// Something on the shafts as [`place`] tells it, or only its number where it is out of sight.
fn on_shafts(client: &Client, entity: EntityId) -> Value {
    match place(client, entity) {
        Value::Null => json!({"entity": entity.0}),
        there => there,
    }
}

/// The shaft network that something hangs on, in kilowatts, kilojoules and seconds, and what a shaft from there to `with`
/// would do. `state` is broken, still, short, slips, tight, enough, or none for what has to do with no force. Free is what
/// is left of all there is: less than nothing when too much is asked. First in the lists stand the fires that go out
/// soonest, and the machines that ask for most.
pub fn network(client: &Client, of: EntityId, with: &Value) -> Value {
    let kw = |w: u64| w as f64 / 1000.0;
    let left = |made: u64, asked: u64| kw(made) - kw(asked);
    let word = |s: Strength| match s {
        Strength::Broken => "broken",
        Strength::Still => "still",
        Strength::Short => "short",
        Strength::Slips => "slips",
        Strength::Tight => "tight",
        Strength::Enough => "enough",
    };
    let with = with.as_u64().and_then(|e| u32::try_from(e).ok()).map(EntityId);
    let joined = with.and_then(|w| client.if_joined(of, w)).map(|j| {
        let p = j.power;
        json!({"state": word(j.strength), "made_kw": kw(p.supply), "asked_kw": kw(p.demand), "most_kw": kw(p.most),
            "free_kw": left(p.supply, p.demand), "free_at_most_kw": left(p.supply, p.most), "breaks_in_s": j.breaks_in_s})
    });
    let Some(mut n) = client.network(of) else { return json!({"state": "none", "joined": joined}) };
    let all = n.made + n.stored;
    let lasts = |d: &ff_client_core::Drive| d.piece_s.zip(d.stock_s).map(|(piece, stock)| piece + stock);
    n.drives.sort_by_key(|d| (d.gives > 0, lasts(d).unwrap_or(u64::MAX)));
    let drives = n.drives.iter().take(MOST_ON_SHAFTS).map(|d| {
        let mut one = on_shafts(client, d.entity);
        (one["gives_kw"], one["could_kw"]) = (json!(kw(d.gives)), json!(kw(d.could)));
        (one["fire_pct"], one["lasts_s"]) = (json!(d.fire_pct), json!(lasts(d)));
        one
    });
    let loads = n.loads.iter().take(MOST_ON_SHAFTS).map(|l| {
        let mut one = on_shafts(client, l.entity);
        (one["asks_kw"], one["most_kw"]) = (json!(kw(l.asks)), json!(kw(l.most)));
        one
    });
    let slip = n.slip.map(|s| {
        let mut one = on_shafts(client, s.shaft);
        (one["needs_kw"], one["carries_kw"], one["pct"]) = (json!(kw(s.needs)), json!(kw(s.carries)), json!(s.pct));
        one
    });
    let (drives, loads): (Vec<Value>, Vec<Value>) = (drives.collect(), loads.collect());
    let open: Vec<Value> = n.open.iter().take(MOST_ON_SHAFTS).map(|e| on_shafts(client, *e)).collect();
    json!({"state": word(n.strength), "made_kw": kw(n.made), "stored_kw": kw(n.stored), "asked_kw": kw(n.asked),
        "most_kw": kw(n.most), "free_kw": left(all, n.asked), "free_at_most_kw": left(all, n.most),
        "strained_s": n.strained_s, "breaks_after_s": n.breaks_after_s, "slip": slip, "fuel_s": n.fuel_s,
        "charge_kj": kw(n.charge), "most_charge_kj": kw(n.most_charge), "charge_s": n.charge_s,
        "all_drives": n.drives.len(), "all_loads": n.loads.len(),
        "working": n.loads.iter().filter(|l| l.asks > 0).count(), "drives": drives, "loads": loads,
        "newest": n.newest.map(|e| on_shafts(client, e)), "open": open, "joined": joined})
}

/// What is looked at with empty hands. Null for land, walls and what isn't ours, unless goods there bear a sign.
pub fn glance(client: &Client) -> Value {
    let Some(entity) = client.looks_at() else { return signs::ahead(client) };
    // A Mill Dam tells everybody what it holds.
    if client.is_dam(entity) {
        return dam(client, entity);
    }
    if client.building().get(entity).is_none_or(|b| b.team != client.team()) {
        return signs::ahead(client);
    }
    if client.is_apprentice_stand(entity) {
        return apprentice(client, entity);
    }
    let mut answer = place(client, entity);
    if answer.is_null() {
        return answer;
    }
    if let Some(Shape::Line { kind, .. }) = client.building().get(entity).map(|b| &b.shape) {
        let Some(line) = client.content().transport(*kind) else { return Value::Null };
        return match line.kind {
            TransportKind::Belt | TransportKind::Lift => {
                answer["belt"] = belt(client, entity, line.gap_ticks);
                answer
            }
            _ => Value::Null,
        };
    }
    let Some(state) = state(client, entity) else { return Value::Null };
    write_state(client, entity, state, &mut answer);
    let awaited = Some(&answer).filter(|a| a["state"] == "waiting").and_then(|a| a["about"].as_str());
    if awaited.and_then(|i| client.content().find_item(i)).is_some_and(|i| on_way(client, entity, i)) {
        answer["on_way"] = json!(true);
    }
    if let Some(s) = standing(client, entity) {
        answer["work"] = json!(s.work);
        answer["worked_pct"] = json!(s.worked);
        let store = client.content().find_machine(&s.machine).and_then(|m| client.content().machine(m));
        if store.is_some_and(|m| m.kind == MachineKind::Storage) {
            let mut sums: BTreeMap<String, u32> = BTreeMap::new();
            s.holds.iter().for_each(|h| *sums.entry(h.item.clone()).or_default() += h.amount);
            answer["holds"] = most(sums);
        }
    }
    answer["why"] = why(client, entity);
    answer["signs"] = signs::on(client, SignedOn::Thing { entity });
    answer
}

/// What the apprentice of an own stand does, how long it still runs and what the keys would do.
fn apprentice(client: &Client, stand: EntityId) -> Value {
    let Some(seen) = client.apprentice(stand) else { return Value::Null };
    let mut answer = place_of_any(client, stand);
    if answer.is_null() {
        return answer;
    }
    let name = |item: ItemId| client.content().item(item).map(|i| i.id.clone());
    let (does, item) = match seen.does {
        ApprenticeDoes::Idle {} => ("idle", None),
        ApprenticeDoes::Watches { player } if Some(player) == client.player() => ("watches_you", None),
        ApprenticeDoes::Watches { .. } => ("watches", None),
        ApprenticeDoes::Walks {} => ("walks", None),
        ApprenticeDoes::Handles {} => ("handles", None),
        ApprenticeDoes::Gathers { item } => ("gathers", name(item)),
        ApprenticeDoes::Crafts {} => ("crafts", None),
        ApprenticeDoes::RunDown {} => ("run_down", None),
        ApprenticeDoes::Lacks { item } => ("lacks", name(item)),
        ApprenticeDoes::NoRoom { item } => ("no_room", name(item)),
        ApprenticeDoes::Full { item } => ("full", name(item)),
        ApprenticeDoes::Gone {} => ("gone", None),
        ApprenticeDoes::Blocked {} => ("blocked", None),
        ApprenticeDoes::Hides {} => ("hides", None),
    };
    let spring = client.content().find_item("speed_spring").is_some_and(|i| client.bag().contains_key(&i));
    answer["apprentice"] = json!({
        "does": does, "item": item, "knows": seen.legs > 0, "minutes": seen.minutes, "spring": spring,
    });
    answer
}

/// Whose dam it is, what it holds, and what the keys would do.
fn dam(client: &Client, entity: EntityId) -> Value {
    let Some(seen) = client.dams().get(&entity) else { return Value::Null };
    let mut answer = place_of_any(client, entity);
    if answer.is_null() {
        return answer;
    }
    let takes = client.wheels().values().any(|w| w.by.iter().any(|t| t.dam == entity && !t.helps));
    answer["dam"] = json!({
        "held": seen.held, "most": client.dam_most(), "team": seen.team.0, "own": seen.team == client.team(),
        "broken": client.building().is_broken(entity), "forced": seen.forced_until != 0, "takes": takes,
    });
    answer
}

/// What the river gives this water wheel and which dams make it so; null for everything else.
pub fn river(client: &Client, entity: EntityId) -> Value {
    let turned = client.building().get(entity).filter(|b| b.team == client.team()).is_some_and(|b| {
        let Shape::Block { kind: BuildKind::Machine { id }, .. } = b.shape else { return false };
        client.content().machine(id).is_some_and(|m| m.source == Some(Source::Water))
    });
    if !turned {
        return Value::Null;
    }
    let Some(wheel) = client.wheels().get(&entity) else { return json!({"percent": 100, "dams": []}) };
    let dams: Vec<Value> = wheel
        .by
        .iter()
        .map(|t| json!({"team": t.team.0, "own": t.team == client.team(), "helps": t.helps, "percent": t.percent}))
        .collect();
    json!({"percent": wheel.percent, "dams": dams})
}

/// The goods there is most of.
fn most(sums: BTreeMap<String, u32>) -> Value {
    let mut all: Vec<_> = sums.into_iter().collect();
    all.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    all.into_iter().take(MOST_NAMED).map(|(item, amount)| json!({"item": item, "amount": amount})).collect()
}

/// What runs on a belt: how much a minute, or that it is backed up.
fn belt(client: &Client, entity: EntityId, gap: u32) -> Value {
    let Some(view) = client.belt_view(entity) else { return Value::Null };
    let mut sums: BTreeMap<String, u32> = BTreeMap::new();
    view.items.iter().for_each(|(i, ..)| *sums.entry(item(client, *i)).or_default() += 1);
    // The goods at the end find no room, and the next ones touch them.
    let stands = |n: usize| view.items.get(n).is_none_or(|(_, now, next)| now == next);
    let backed_up = !view.items.is_empty() && stands(0) && stands(1);
    let per_min = view.items.len() as u64 * TICKS_PER_MINUTE / u64::from(view.travel.max(1));
    let top = TICKS_PER_MINUTE / u64::from(gap.max(1));
    json!({"per_min": per_min.min(top), "most": top, "backed_up": backed_up, "goods": most(sums)})
}
