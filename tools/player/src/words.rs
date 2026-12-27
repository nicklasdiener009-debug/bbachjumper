//! Between JSON with the names of the content and the game's own types.

use ff_api::{
    BuildKind, DepositId, EntityId, Event, Filter, Ground, Marked, PlayerCommand, PortRef, QuarterTurn, Stack,
};
use ff_base::Pos;
use ff_client_core::{Client, MachineView, Note, Shape, State};
use ff_content::Content;
use serde_json::{json, Map, Value};

pub type Read<T> = Result<T, String>;

pub fn whole(v: &Value) -> Read<u32> {
    v.as_u64().and_then(|n| n.try_into().ok()).ok_or(format!("{v} is no fitting number"))
}

fn number<T: TryFrom<u64>>(from: &Value, key: &str) -> Read<T> {
    from[key].as_u64().and_then(|n| n.try_into().ok()).ok_or(format!("{key} is missing or not a fitting number"))
}

fn pos(from: &Value) -> Read<Pos> {
    let at = |i: usize| from[i].as_i64().and_then(|n| i32::try_from(n).ok()).ok_or("a place is [x, y, z]");
    Ok(Pos::new(at(0)?, at(1)?, at(2)?))
}

fn port(from: &Value) -> Read<PortRef> {
    let at = |i: usize| from[i].as_u64().ok_or("a port is [entity, number]");
    let (entity, port) = (at(0)?.try_into(), at(1)?.try_into());
    Ok(PortRef { entity: EntityId(entity.map_err(|_| "no such entity")?), port: port.map_err(|_| "no such port")? })
}

pub fn command(content: &Content, what: &str, from: &Value) -> Read<PlayerCommand> {
    macro_rules! id {
        ($find:ident $key:expr) => {{
            let name = from[$key].as_str().ok_or(format!("{} is missing", $key))?;
            content.$find(name).ok_or(format!("{name} is unknown"))?
        }};
    }
    let entity = || number(from, "entity").map(EntityId);
    let amount = || number(from, "amount");
    Ok(match what {
        "Place" => {
            let kind = if !from["machine"].is_null() {
                BuildKind::Machine { id: id!(find_machine "machine") }
            } else if !from["junction"].is_null() {
                BuildKind::Junction { id: id!(find_transport "junction") }
            } else {
                BuildKind::Structure { id: id!(find_structure "structure") }
            };
            PlayerCommand::Place { kind, pos: pos(&from["pos"])?, turn: QuarterTurn::new(number(from, "turn")?) }
        }
        "PlaceLine" => PlayerCommand::PlaceLine {
            kind: id!(find_transport "transport"),
            from: port(&from["from"])?,
            to: port(&from["to"])?,
            via: from["via"].as_array().into_iter().flatten().map(pos).collect::<Read<_>>()?,
        },
        "Raise" => PlayerCommand::Raise { outline: EntityId(number(from, "outline")?) },
        "Remove" => PlayerCommand::Remove { entity: entity()? },
        "RemoveMany" => {
            let one = |e: &Value| e.as_u64().and_then(|e| u32::try_from(e).ok()).map(EntityId);
            let all = from["entities"].as_array().ok_or("entities is missing")?.iter().map(one);
            let all: Vec<EntityId> = all.collect::<Option<_>>().ok_or("an entity is a number")?;
            let entities = Marked::new(&all).ok_or("entities are 1 to 50, and none twice")?;
            PlayerCommand::RemoveMany { entities }
        }
        "SetRecipe" => {
            let recipe = if from["recipe"].is_null() { None } else { Some(id!(find_recipe "recipe")) };
            PlayerCommand::SetRecipe { entity: entity()?, recipe }
        }
        "SetSwitch" => PlayerCommand::SetSwitch { entity: entity()?, on: from["on"] == true },
        "SetSpeed" => PlayerCommand::SetSpeed { entity: entity()?, speed: number(from, "speed")? },
        "SetFilter" => {
            let filter = match (from["lets"].as_str(), from["items"].as_array()) {
                (None, Some(names)) => {
                    let item =
                        |n: &Value| n.as_str().and_then(|n| content.find_item(n)).ok_or(format!("{n} is unknown"));
                    Filter::Items { items: names.iter().map(item).collect::<Read<_>>()? }
                }
                (Some("nothing"), _) => Filter::Nothing {},
                (Some("anything"), _) => Filter::Anything {},
                (Some("unnamed"), _) => Filter::Unnamed {},
                (Some("overflow"), _) => Filter::Overflow {},
                _ => return Err("lets is nothing, anything, unnamed or overflow, or there are items".into()),
            };
            PlayerCommand::SetFilter { entity: entity()?, port: number(from, "port")?, filter }
        }
        "Upgrade" => PlayerCommand::Upgrade { entity: entity()? },
        "Muffle" => PlayerCommand::Muffle { machine: entity()?, on: true },
        "Unmuffle" => PlayerCommand::Muffle { machine: entity()?, on: false },
        "Replace" => PlayerCommand::Replace { entity: entity()?, kind: id!(find_transport "transport") },
        "PlacePart" => PlayerCommand::PlacePart { machine: entity()?, item: id!(find_item "item") },
        "ResetPin" => PlayerCommand::ResetPin { entity: entity()? },
        "Take" => PlayerCommand::Take { entity: entity()?, item: id!(find_item "item"), amount: amount()? },
        "Put" => PlayerCommand::Put { entity: entity()?, item: id!(find_item "item"), amount: amount()? },
        "Mine" => PlayerCommand::Mine { deposit: DepositId(number(from, "deposit")?) },
        "CraftByHand" => {
            PlayerCommand::CraftByHand { recipe: id!(find_recipe "recipe"), times: number(from, "times")? }
        }
        "StopCrafting" => PlayerCommand::StopCrafting {},
        "SignUp" => PlayerCommand::SignUp { hour: number(from, "hour")? },
        "Damage" => PlayerCommand::Damage { structure: entity()? },
        "Draw" => PlayerCommand::Draw {},
        "Forge" => PlayerCommand::Forge { what: number(from, "make")?, parts: number(from, "parts")?, work: [0; 6] },
        "Sheathe" => PlayerCommand::Sheathe {},
        "GiveForUnlock" => PlayerCommand::GiveForUnlock {
            unlock: id!(find_unlock "unlock"),
            item: id!(find_item "item"),
            amount: amount()?,
        },
        "GiveForStage" => PlayerCommand::GiveForStage { item: id!(find_item "item"), amount: amount()? },
        "Sell" => PlayerCommand::Sell { market: entity()?, item: id!(find_item "item"), amount: amount()? },
        "Buy" => PlayerCommand::Buy { market: entity()?, item: id!(find_item "item"), amount: amount()? },
        "SetDoor" => PlayerCommand::SetDoor { entity: entity()?, shut: from["shut"] == true },
        _ => return Err(format!("{what} is no command")),
    })
}

pub fn place(p: Pos) -> Value {
    json!([p.x, p.y, p.z])
}

pub fn stacks<'a>(c: &Content, all: impl Iterator<Item = &'a Stack>) -> Value {
    let mut sum = Map::new();
    for s in all {
        let name = c.item(s.item).map_or("?", |i| &i.id);
        let old = sum.get(name).and_then(Value::as_u64).unwrap_or(0);
        sum.insert(name.into(), json!(old + u64::from(s.amount)));
    }
    Value::Object(sum)
}

pub fn event(c: &Content, e: &Event) -> Value {
    let item = |i| c.item(i).map(|i| &i.id);
    match e {
        Event::Joined { player, name, team } => {
            json!({"event": "Joined", "player": player.0, "name": name, "team": team.0})
        }
        Event::Left { player } => json!({"event": "Left", "player": player.0}),
        Event::Placed { entity, by, .. } => json!({"event": "Placed", "entity": entity.0, "by": by.0}),
        Event::Removed { entity, by, .. } => json!({"event": "Removed", "entity": entity.0, "by": by.0}),
        Event::GotItems { item: i, amount } => json!({"event": "GotItems", "item": item(*i), "amount": amount}),
        Event::Crafted { item: i, amount } => json!({"event": "Crafted", "item": item(*i), "amount": amount}),
        Event::Unlocked { unlock } => json!({"event": "Unlocked", "unlock": c.unlock(*unlock).map(|u| &u.id)}),
        other => json!({"event": format!("{other:?}")}),
    }
}

fn note(c: &Content, n: &Note) -> Option<Value> {
    Some(match n {
        Note::Done { number } => json!({"ticket": number, "refused": null}),
        Note::Refused { number, why } => {
            let why = format!("{why:?}");
            json!({"ticket": number, "refused": why.split([' ', '{']).next()})
        }
        Note::NotKnown { number } => json!({"ticket": number, "refused": "NotKnown"}),
        Note::Event(e) => event(c, e),
        // What is built is all in "things".
        Note::Built { .. } | Note::Gone { .. } => return None,
        Note::Door { entity, shut } => json!({"event": "Door", "entity": entity.0, "shut": shut}),
    })
}

/// `carries` is how many items are on a belt.
pub fn thing(c: &Content, shape: &Shape, carries: usize, machine: Option<MachineView>) -> Value {
    let mut all = match shape {
        Shape::Block { kind, pos, turn } => {
            let name = match *kind {
                BuildKind::Machine { id } => c.machine(id).map(|m| &m.id),
                BuildKind::Junction { id } | BuildKind::Vehicle { id } => c.transport(id).map(|t| &t.id),
                BuildKind::Structure { id } => c.structure(id).map(|s| &s.id),
            };
            json!({"kind": name, "pos": place(*pos), "turn": turn})
        }
        Shape::Line { kind, from, to, .. } => json!({
            "kind": c.transport(*kind).map(|t| &t.id),
            "from": [from.entity.0, from.port],
            "to": [to.entity.0, to.port],
            "carries": carries,
        }),
    };
    if let Some(m) = machine {
        all["recipe"] = json!(m.recipe.and_then(|r| c.recipe(r)).map(|r| &r.id));
        all["inside"] = stacks(c, m.inside.iter());
        all["works"] = json!(m.progress.is_some());
        all["power_pct"] = json!(m.power_pct);
    }
    all
}

/// How high the land is at each [x, z].
pub fn ground(land: &ff_terrain::Map, places: &[Value]) -> Read<Value> {
    let at = |p: &Value, i: usize| p[i].as_i64().and_then(|n| i32::try_from(n).ok()).ok_or("a place is [x, z]");
    let height = |p| Ok(land.height(at(p, 0)?, at(p, 1)?));
    places.iter().map(height).collect::<Read<Vec<i32>>>().map(|all| json!(all))
}

pub fn deposits(c: &Content, land: &ff_terrain::Map) -> Vec<Value> {
    // As on the map: the veins of the mines lie under the sites, and no bot goes down.
    let all = land.surface_deposits().map(|(id, d)| {
        let item = c.resource(d.resource).and_then(|r| c.item(r.item)).map(|i| &i.id);
        json!({"id": id.0, "item": item, "pos": place(d.pos)})
    });
    all.collect()
}

pub fn look(client: &mut Client, arrived: bool) -> Value {
    let notes = client.notes();
    let c = client.content();
    let me = client.me();
    let state = match client.state() {
        State::Connecting => "connecting",
        State::Playing => "playing",
        State::Ended(_) => "ended",
    };
    let things = client
        .building()
        .all()
        .map(|(e, b)| (e.0.to_string(), thing(c, &b.shape, client.belt(e).len(), client.machine(e))));
    let sites =
        client.mirrors().into_iter().map(|m| json!({"site": m.site.0, "tick": m.shown_tick, "confirmed": m.confirmed}));
    json!({
        "state": state,
        "ended": if let State::Ended(why) = client.state() { Some(why) } else { None },
        "player": me.player.map(|p| p.0),
        "pos": place(me.pos),
        "arrived": arrived,
        "bag": stacks(c, client.slots().iter().flatten()),
        "others": client.others().iter().map(|o| json!({"player": o.player.0, "pos": o.feet})).collect::<Vec<_>>(),
        "things": things.collect::<Map<_, _>>(),
        "deposits": deposits(c, client.land()),
        "sites": sites.collect::<Vec<_>>(),
        "differences": client.differences(),
        "notes": notes.iter().filter_map(|n| note(c, n)).collect::<Vec<_>>(),
    })
}
