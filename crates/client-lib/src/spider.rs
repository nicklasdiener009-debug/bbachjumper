//! The clockwork spider of the player, for the display while it is steered and for the bag that it is set down from.

use crate::real::metres;
use ff_client_core::Client;
use serde_json::{json, Value};

/// How long its spring still lasts, and where the own body is seen from it, or it from the own body. Null when
/// there is neither one nor any in the bag.
pub fn spider(client: &Client) -> Value {
    let content = client.content();
    let item = content.find_item("clockwork_spider");
    let have = item.map_or(0, |i| client.bag().get(&i).copied().unwrap_or(0));
    let number = |id: &str| content.balance.get(id).map_or(0.0, |n| *n as f64);
    let Some(s) = client.spider() else {
        if have == 0 {
            return Value::Null;
        }
        return json!({"steered": false, "waits": false});
    };
    let me = client.me().pos;
    let (dx, dz) = (metres(s.pos.x - me.x), metres(s.pos.z - me.z));
    // One that waits too far off is given up for the next, if there is one.
    let near = dx.hypot(dz) <= number("spider_range_mm") / 1000.0;
    if !client.steers() && !near && have == 0 {
        return Value::Null;
    }
    json!({
        "steered": client.steers(),
        "waits": !client.steers() && near,
        "left_s": client.spider_runs(),
        "lasts_s": number("spider_spring_seconds"),
        "range_m": number("spider_range_mm") / 1000.0,
        "dx": dx,
        "dz": dz,
    })
}
