//! For whoever lies on the ground: who struck them down, how long it takes, and the places where they can wake.

use crate::glance::place_at;
use ff_api::{BASE_GUARDS, BEASTS, STRAYS};
use ff_base::TICKS_PER_SECOND;
use ff_client_core::Client;
use serde_json::{json, Value};

/// Null for whoever stands. On an expedition nobody wakes again, so nothing is asked there either.
pub fn answer(client: &Client) -> Value {
    let lies = client.health().lies_until.filter(|_| client.round_times().is_none());
    let Some(until) = lies else { return Value::Null };
    let by = match client.fell_by() {
        Some(by) if by.0 >= BASE_GUARDS => "guard",
        Some(by) if by.0 >= STRAYS => "stray",
        Some(by) if by.0 == BEASTS + 1 => "boar",
        Some(by) if by.0 == BEASTS + 7 => "stag",
        Some(by) if by.0 == BEASTS + 3 => "wolf",
        Some(by) if by.0 > 0 && Some(by) != client.player() => "player",
        _ => "",
    };
    let (chosen, beds) = client.waking();
    let bed = |(entity, pos): &(ff_api::EntityId, ff_base::Pos)| {
        let mut at = place_at(client, *pos);
        at["entity"] = json!(entity.0);
        at
    };
    let now = client.moment().0;
    json!({
        "lies_s": (until / ff_base::STEPS_PER_TICK).saturating_sub(now) as f64 / TICKS_PER_SECOND as f64,
        "by": by,
        "chosen": chosen.map(|e| e.0),
        "start": place_at(client, client.land().start(client.team())),
        "beds": beds.iter().map(bed).collect::<Vec<_>>(),
    })
}
