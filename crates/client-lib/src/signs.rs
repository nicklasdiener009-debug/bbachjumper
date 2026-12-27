//! The signs of other teams on what was stolen from them, as the screens show them.

use crate::glance::place_of_any as place;
use ff_api::{SignedOn, TeamId};
use ff_base::TICKS_PER_SECOND;
use ff_client_core::Client;
use ff_content::ItemId;
use serde_json::{json, Value};

/// Whose sign it is: its picture, whether it is the own one, and who the people of that team are.
fn sign(client: &Client, item: ItemId, amount: u64, maker: TeamId) -> Value {
    let id = client.content().item(item).map_or("", |i| &i.id);
    json!({"item": id, "n": amount, "crest": client.crest(maker), "own": maker == client.team(),
        "people": client.people_of(maker)})
}

/// The signs that are seen on this. With a player's bag also those on what they wear.
pub fn on(client: &Client, on: SignedOn) -> Value {
    let worn = match on {
        SignedOn::Bag { player } => Some(SignedOn::Worn { player }),
        _ => None,
    };
    let there = client.signs().iter().filter(|s| s.on == on || Some(s.on) == worn);
    let told = there.map(|s| {
        let mut one = sign(client, s.item, s.amount.into(), s.maker);
        one["worn"] = json!(Some(s.on) == worn);
        one
    });
    told.collect()
}

/// The own bag has these signs in it.
pub fn in_bag(client: &Client) -> Value {
    client.player().map_or(Value::Null, |player| on(client, SignedOn::Bag { player }))
}

/// The board of the Market Halls: signed goods that were sold, by whom and how long ago.
pub fn sold(client: &Client) -> Value {
    let now = client.moment().0;
    let line = |s: &ff_client_core::SignSold| {
        let mut one = sign(client, s.item, s.amount, s.maker);
        one["by"] = json!(s.by);
        one["ago_s"] = json!(now.saturating_sub(s.tick) / TICKS_PER_SECOND);
        one
    };
    client.signs_sold().iter().map(line).collect()
}

/// What is looked at when it is nothing own that stands there: a store of others, a horse, a cart or somebody. Null
/// when it bears no sign.
pub fn ahead(client: &Client) -> Value {
    let Some(what) = client.signs_ahead() else { return Value::Null };
    let mut answer = match what {
        SignedOn::Thing { entity } => match place(client, entity) {
            Value::Null => {
                let kind = (client.vehicles().iter().find(|v| v.entity == entity).map(|v| v.kind))
                    .or_else(|| client.carts().iter().find(|c| c.entity == entity).map(|c| c.kind));
                let Some(kind) = kind.and_then(|k| client.content().transport(k)) else { return Value::Null };
                json!({"kind": "transport", "id": kind.id})
            }
            place => place,
        },
        SignedOn::Bag { .. } | SignedOn::Worn { .. } => json!({"kind": "person", "id": "person"}),
    };
    answer["theirs"] = json!(true);
    answer["signs"] = on(client, what);
    answer
}
