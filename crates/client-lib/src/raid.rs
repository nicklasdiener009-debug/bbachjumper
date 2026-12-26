//! The raid that goes on, for the display during play: whom the team raids and how far off
//! they are, the sack, the walls, and signs in the world for what must not be missed. Before it
//! the count down for a team that is bound to the hour, and the moments of it that are heard.

use crate::real::metres;
use ff_api::BuildKind;
use ff_base::{Pos, TICKS_PER_SECOND};
use ff_client_core::Shape;
use ff_client_core::{AlarmKind, Client};
use ff_content::ItemId;
use serde_json::{json, Value};

/// Signs float so high over the ground.
const OVER_LAND_MM: i32 = 3000;
const OVER_PART_MM: i32 = 800;

/// `Me::feet` are millimetres.
const FEET: f64 = 1000.0;

/// The last minute is rung in, and its last seconds are counted.
const LAST_MINUTE: f64 = 60.0;
const COUNTED: f64 = 10.0;

/// Seconds until the hour that the own team is bound to, once signing up is over. Only the own
/// team's news: nothing about who it will meet.
pub fn starts_in(client: &Client) -> Option<f64> {
    let news = &client.progress().raid;
    let bound = news.bound && news.closed && !news.raiding && !news.raided;
    // An expedition has a clock of its own in that place.
    if !bound || client.raid_sight().is_some() || client.round_times().is_some() {
        return None;
    }
    let s = news.starts.saturating_sub(client.moment().0) as f64 / TICKS_PER_SECOND as f64;
    // A great event may keep everybody from raiding.
    let paused = crate::real::calls(client).into_iter().any(|c| c.no_raids && s < c.ends_s);
    (s > 0.0 && !paused).then_some(s)
}

/// The moments of a raid hour that are only heard. Looked at once a picture; whoever comes in
/// late hears nothing of what was before.
#[derive(Default)]
pub struct Moments {
    before: Option<f64>,
    left: Option<f64>,
    carried: bool,
}

impl Moments {
    /// `before`: seconds until the own hour. `left`: seconds of the raid that goes on.
    /// `carries`: a key part is in the player's hands. Gives back the sounds that are due.
    pub fn look(&mut self, before: Option<f64>, left: Option<f64>, carries: bool) -> Vec<&'static str> {
        let mut due = vec![];
        for (was, is) in [(self.before, before), (self.left, left)] {
            let Some((was, is)) = was.zip(is) else { continue };
            if was > LAST_MINUTE && is <= LAST_MINUTE && is > COUNTED {
                due.push("raid_minute");
            }
            if is > 0.0 && is <= COUNTED && is.ceil() < was.ceil() {
                due.push("raid_tick");
            }
        }
        if carries && !self.carried && self.left.is_some() {
            due.push("part_taken");
        }
        // The clock of the world as shown may step back a little: the same second is not counted twice.
        let keep = |was: Option<f64>, is: Option<f64>| match (was, is) {
            (Some(was), Some(is)) if is > was && is < was + 1.0 => Some(was),
            _ => is,
        };
        (self.before, self.left, self.carried) = (keep(self.before, before), keep(self.left, left), carries);
        due
    }
}

/// Null while the team is in no raid and none is about to begin.
pub fn sight(client: &Client) -> Value {
    let Some(s) = client.raid_sight() else {
        return starts_in(client).map_or(Value::Null, |s| json!({"starts_s": s}));
    };
    let content = client.content();
    let now = client.moment().0;
    let seconds = |tick: u64| tick.saturating_sub(now) as f64 / TICKS_PER_SECOND as f64;
    let item = |id: Option<ItemId>| id.and_then(|id| content.item(id)).map_or("", |i| &*i.id);
    let attack = s.attack.map(|a| {
        let feet = client.me().feet;
        let to = |p: Pos| json!({"dx": metres(p.x) - feet[0] / FEET, "dz": metres(p.z) - feet[2] / FEET});
        json!({
            "to": a.land.map(to),
            "inside": a.inside,
            "fell": a.fell,
            "full": a.full,
            "from_s": seconds(a.from),
            "sack_pct": (a.sack.saturating_mul(100)).checked_div(a.most).unwrap_or(0),
            "pull_s": a.pulled.map(seconds),
            "carries": item(a.carries),
        })
    });
    // The one looked at. Its cracks tell more than a list would.
    let wall = client.looks_at().and_then(|e| s.walls.iter().find(|w| w.0 == e)).and_then(|(entity, pct)| {
        let Shape::Block { kind: BuildKind::Structure { id }, .. } = client.building().get(*entity)?.shape else {
            return None;
        };
        Some(json!({"id": content.structure(id)?.id, "pct": pct}))
    });
    // Only for raiders: a guest who looks round a base is not told how to rob it.
    let defence = client.defence_ahead().filter(|_| s.attack.is_some_and(|a| a.inside));
    let defence = defence.map(|(entity, helps, have)| {
        let what = crate::glance::place_of_any(client, entity);
        json!({"kind": what["kind"], "id": what["id"], "helps": item(Some(helps)), "have": have})
    });
    json!({
        "ends_s": seconds(s.ends),
        // Names are data from other computers.
        "foes": s.foes.iter().map(|n| crate::real::name_of(n)).collect::<Vec<_>>().join(", "),
        "attack": attack,
        "raided": s.raided,
        "stolen": item(s.stolen),
        "lies_s": s.lying.first().map(|l| seconds(l.1)),
        "wall": wall,
        "defence": defence,
    })
}

/// Signs in the world, as `sights` lists them.
pub fn signs(client: &Client) -> Vec<Value> {
    let sign = |kind: &str, p: Pos| json!({"kind": kind, "at": [metres(p.x), metres(p.y), metres(p.z)]});
    let mut all = vec![];
    if let Some(s) = client.raid_sight() {
        let land = s.attack.filter(|a| !a.inside && !a.fell).and_then(|a| a.land);
        all.extend(land.map(|p| {
            let y = client.land().land().height(p.x, p.z).saturating_add(OVER_LAND_MM);
            sign("raid_land", Pos { y, ..p })
        }));
        let over = |p: Pos| Pos { y: p.y.saturating_add(OVER_PART_MM), ..p };
        all.extend(s.lying.iter().map(|l| sign("raid_part", over(l.0))));
    }
    all.extend(client.alarms().iter().map(|a| {
        let kind = match a.kind {
            AlarmKind::Wall => "raid_wall",
            AlarmKind::Breach => "raid_breach",
            AlarmKind::Rang => "raid_alarm",
            AlarmKind::Stolen => "raid_stolen",
        };
        sign(kind, a.pos)
    }));
    all
}

#[cfg(test)]
mod tests {
    use super::Moments;

    /// What is heard over these looks: seconds until the hour, seconds left, a part in the hands.
    fn heard(looks: &[(Option<f64>, Option<f64>, bool)]) -> Vec<&'static str> {
        let mut m = Moments::default();
        looks.iter().flat_map(|l| m.look(l.0, l.1, l.2)).collect()
    }

    #[test]
    fn the_last_minute_is_rung_in_once_and_its_end_counted() {
        let left = |s: f64| (None, Some(s), false);
        assert_eq!(heard(&[left(61.0), left(60.0), left(59.9), left(30.0)]), ["raid_minute"]);
        let ticks = heard(&[left(11.0), left(10.0), left(9.9), left(9.0), left(9.05), left(8.95), left(0.0)]);
        assert_eq!(ticks, ["raid_tick", "raid_tick"]);
        let soon = |s: f64| (Some(s), None, false);
        assert_eq!(heard(&[soon(70.0), soon(59.0), soon(12.0), soon(9.5)]), ["raid_minute", "raid_tick"]);
    }

    #[test]
    fn who_comes_late_hears_nothing_of_before() {
        assert_eq!(heard(&[(None, Some(30.0), true), (None, Some(29.0), true)]), [""; 0]);
        // Nor does the raid's own clock ring on the way from the count down.
        assert_eq!(heard(&[(Some(1.0), None, false), (None, Some(3600.0), false)]), [""; 0]);
    }

    #[test]
    fn a_key_part_in_the_hands_is_heard() {
        let at = |carries| (None, Some(900.0), carries);
        assert_eq!(heard(&[at(false), at(true), at(true), at(false), at(true)]), ["part_taken", "part_taken"]);
    }
}
