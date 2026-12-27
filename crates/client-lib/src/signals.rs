//! The window of a lever, watcher or signal gate: what it says, and the ropes that it has or could have.

use crate::glance::{placed, way_to};
use crate::real::{metres, nameable};
use ff_api::{BuildKind, EntityId, PlayerCommand, Signal};
use ff_base::Pos;
use ff_client_core::{Built, Client, Shape};
use ff_content::Content;
use serde_json::{json, Value};

/// So many things that could be tied are shown, the nearest first.
const MOST_NEAR: usize = 24;

const NAMES: [(&str, Signal); 6] = [
    ("full", Signal::Full {}),
    ("empty", Signal::Empty {}),
    ("works", Signal::Works {}),
    ("all", Signal::All {}),
    ("any", Signal::Any {}),
    ("neither", Signal::Neither {}),
];

/// `None` for everything that gives no signal.
pub fn answer(client: &Client, entity: EntityId) -> Option<Value> {
    let content = client.content();
    let Shape::Block { kind: BuildKind::Junction { id }, pos, .. } = client.building().get(entity)?.shape else {
        return None;
    };
    let kind = content.transport(id).filter(|t| t.kind.is_signal())?;
    let now = client.signals(entity)?;
    let set = now.signal.map_or("", |s| match s {
        Signal::Carries { .. } => "carries",
        s => NAMES.iter().find(|n| n.1 == s).map_or("", |n| n.0),
    });
    let item = match now.signal {
        Some(Signal::Carries { item: Some(item) }) => content.item(item).map_or("", |i| i.id.as_str()),
        _ => "",
    };
    let (sets, takes): (&[&str], bool) = match kind.kind {
        ff_content::TransportKind::Sensor => (&["full", "empty", "carries", "works"], true),
        ff_content::TransportKind::Gate => (&["all", "any", "neither"], true),
        _ => (&[], false),
    };
    let choices = if set == "carries" { nameable(client) } else { vec![] };
    let mut near = near(client, pos);
    near.retain(|(_, e)| *e != entity);
    let list = |tied: &[EntityId], out: bool| -> Vec<Value> {
        let could = |e: &EntityId| {
            let (from, to) = if out { (entity, *e) } else { (*e, entity) };
            !tied.contains(e) && client.may_wire(from, to)
        };
        let new = near.iter().map(|n| n.1).filter(could).take(MOST_NEAR);
        let row = |e: EntityId, on: bool| {
            let mut row = seen(client, content, e)?;
            row["tied"] = json!(on);
            Some(row)
        };
        tied.iter().map(|e| (*e, true)).chain(new.map(|e| (e, false))).filter_map(|(e, on)| row(e, on)).collect()
    };
    let inputs = if takes { list(&now.inputs, false) } else { vec![] };
    Some(json!({"machine": kind.id, "signal": {
        "on": now.on, "set": set, "sets": sets, "item": item, "choices": choices,
        "inputs": inputs, "outputs": list(&now.outputs, true),
    }}))
}

/// Everything of the team that a rope from here could reach, the nearest first.
fn near(client: &Client, from: Pos) -> Vec<(u64, EntityId)> {
    let (building, reach) = (client.building(), client.signal_reach());
    // One long belt can end far from where it passes, so lines are always measured.
    let could = |b: &Built| match &b.shape {
        Shape::Block { pos, .. } => {
            let far = |a: i32, b: i32| u64::from(a.abs_diff(b)) > reach + 20_000;
            !far(pos.x, from.x) && !far(pos.z, from.z)
        }
        Shape::Line { .. } => true,
    };
    let ours = building.all().filter(|(_, b)| b.team == client.team() && could(b));
    let mut near: Vec<(u64, EntityId)> = ours
        .filter_map(|(e, _)| building.distance(client.content(), e, from).map(|far| (far, e)))
        .filter(|(far, _)| *far <= reach)
        .collect();
    near.sort_unstable();
    near
}

/// Its name, and where it is from the player.
fn seen(client: &Client, content: &Content, entity: EntityId) -> Option<Value> {
    let (kind, id) = match &client.building().get(entity)?.shape {
        Shape::Block { kind: BuildKind::Machine { id }, .. } => ("machine", &content.machine(*id)?.id),
        Shape::Block { kind: BuildKind::Junction { id }, .. } => ("transport", &content.transport(*id)?.id),
        Shape::Line { kind, points, .. } => {
            let middle = points.get(points.len() / 2)?;
            let (m, eighth) = way_to(client, metres(middle.x), metres(middle.z));
            let id = &content.transport(*kind)?.id;
            return Some(json!({"entity": entity.0, "kind": "transport", "id": id, "m": m, "eighth": eighth}));
        }
        Shape::Block { .. } => return None,
    };
    Some(placed(client, entity, (kind, id.clone())))
}

/// `wire`: to or from `with`. `set_signal`: with the goods that `carries` looks for, or none for any.
pub fn command(content: &Content, entity: EntityId, wish: &Value) -> Option<PlayerCommand> {
    if wish["do"] == "wire" {
        let with = EntityId(u32::try_from(wish["with"].as_u64()?).ok()?);
        let (from, to) = if wish["out"].as_bool()? { (entity, with) } else { (with, entity) };
        return Some(PlayerCommand::Wire { from, to, on: wish["on"].as_bool()? });
    }
    let signal = match wish["signal"].as_str()? {
        "carries" => Signal::Carries {
            item: match wish["item"].as_str().unwrap_or("") {
                "" => None,
                id => Some(content.find_item(id)?),
            },
        },
        name => NAMES.iter().find(|n| n.0 == name)?.1,
    };
    Some(PlayerCommand::SetSignal { entity, signal })
}
