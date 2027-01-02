//! A small card beside the middle of the screen: what the thing looked at does, what a belt
//! carries, and why something stands still, back to where that begins.

use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::words::Words;
use egui::{pos2, vec2, Align, Color32, Painter, Rect};
use serde_json::Value;
use std::collections::BTreeMap;

const WIDE: f32 = 320.0;
/// The most lines about marks.
const SIGNS: usize = 5;

/// "Steam engine, 40 m north".
pub fn placed(kit: &Kit, thing: &Value) -> String {
    let name = kit.words.name(text_of(&thing["kind"]), text_of(&thing["id"]));
    if thing["m"].is_null() {
        return name;
    }
    let way = kit.say(&format!("notebook.way.{}", num(&thing["eighth"])));
    kit.words.with("glance.place", &[("name", &name), ("m", &kit.words.number(num(&thing["m"]), 0)), ("way", &way)])
}

/// The state of a thing in a few words.
pub fn state(kit: &Kit, thing: &Value) -> String {
    let (state, about) = (text_of(&thing["state"]), text_of(&thing["about"]));
    let any = if about.is_empty() && matches!(state, "waiting" | "blocked") { ".any" } else { "" };
    let lacks = num(&thing["lacks"]);
    if state == "waiting" && any.is_empty() && lacks >= 1.0 {
        let item = kit.words.name("item", about);
        return kit.words.with("glance.state.lacks", &[("n", &kit.words.number(lacks, 0)), ("item", &item)]);
    }
    let key =
        if state == "no_exit" { "glance.state.no_exit".to_owned() } else { format!("machine.state.{state}{any}") };
    kit.words.with(&key, &[("item", &kit.words.name("item", about))])
}

/// What lies behind the last thing of the chain. Empty when its state says it all.
pub fn beginning(kit: &Kit, why: &Value) -> String {
    let (key, about) = (text_of(&why["beginning"]), text_of(&why["about"]));
    if key.is_empty() {
        return String::new();
    }
    let any = if about.is_empty() && matches!(key, "nobody_brings" | "nobody_takes") { ".any" } else { "" };
    let item = kit.words.name("item", about);
    let goods = kit.words.name("item", text_of(&why["goods"]));
    kit.words.with(
        &format!("glance.{key}{any}"),
        &[("item", &item), ("goods", &goods), ("other", &placed(kit, &why["other"]))],
    )
}

/// Why it stands, in one sentence: what is missing here, or where that begins. Empty when there is nothing more to say than its state.
pub fn because(kit: &Kit, why: &Value) -> String {
    if num(&why["steps"]) < 2.0 {
        return beginning(kit, why);
    }
    kit.words.with("glance.begins", &[("root", &placed(kit, why)), ("state", &state(kit, why))])
}

/// One line of the page of the whole factory: where something begins, and how much it holds up.
pub fn root(kit: &Kit, why: &Value) -> String {
    let mut line = kit.words.with("notebook.root", &[("root", &placed(kit, why)), ("state", &state(kit, why))]);
    let more = beginning(kit, why);
    if !more.is_empty() {
        line = format!("{line}. {}", more.trim_end_matches('.'));
    }
    let others = num(&why["others"]);
    if others >= 1.0 {
        line = kit.words.with("notebook.root_holds", &[("line", &line), ("n", &kit.words.number(others, 0))]);
    }
    line
}

/// The lines under the name, each with its colour.
fn lines(kit: &Kit, a: &Value) -> Vec<(String, Color32)> {
    // One's own first: those one looks for.
    let mut signs: Vec<&Value> = list(&a["signs"]).iter().collect();
    signs.sort_by_key(|s| !yes(&s["own"]));
    let more = signs.len().saturating_sub(SIGNS);
    let marked = signs.into_iter().take(SIGNS).map(|s| {
        let key = if yes(&s["worn"]) { "sign.worn" } else { "sign.goods" };
        (super::signs::words(kit, key, s), super::signs::colour(s))
    });
    // What others have is a closed book, but for the marks on it.
    let mut all = if yes(&a["theirs"]) { vec![] } else { own_lines(kit, a) };
    all.extend(marked);
    if more > 0 {
        all.push((kit.words.with("sign.more", &[("n", &more.to_string())]), SOFT));
    }
    all
}

fn own_lines(kit: &Kit, a: &Value) -> Vec<(String, Color32)> {
    let w = &kit.words;
    let belt = &a["belt"];
    if !belt.is_null() {
        let most = w.number(num(&belt["most"]), 0);
        let goods: Vec<String> = list(&belt["goods"]).iter().map(|g| w.name("item", text_of(&g["item"]))).collect();
        let flow = if belt["backed_up"] == true {
            (w.say("glance.belt_full"), BAD)
        } else if goods.is_empty() {
            (w.with("glance.belt_empty", &[("most", &most)]), SOFT)
        } else {
            (w.with("glance.belt", &[("n", &w.number(num(&belt["per_min"]), 0)), ("most", &most)]), TEXT)
        };
        let named = Some((goods.join(", "), TEXT)).filter(|g| !g.0.is_empty());
        return named.into_iter().chain([flow]).collect();
    }
    if let Some(holds) = a["holds"].as_array() {
        if holds.is_empty() {
            return vec![(w.say("glance.store_empty"), SOFT)];
        }
        return holds
            .iter()
            .map(|h| (format!("{} × {}", w.number(num(&h["amount"]), 0), w.name("item", text_of(&h["item"]))), TEXT))
            .collect();
    }
    let mut all = vec![];
    if a["kind"] == "machine" {
        if a["why"].is_null() {
            // A field or vein is no recipe and has no product here.
            let work = text_of(&a["work"]);
            let made = w.product_of(work);
            if made != work {
                all.push((w.with("glance.makes", &[("item", &w.name("item", made))]), TEXT));
            }
        }
        all.push((state(kit, a), if a["why"].is_null() { TEXT } else { BAD }));
    } else if !a["why"].is_null() {
        all.push((state(kit, a), BAD));
    }
    // What rides towards it says more than that too little comes.
    let on_way = a["on_way"] == true;
    if on_way {
        all.push((w.with("glance.on_way", &[("item", &w.name("item", text_of(&a["about"])))]), TEXT));
    }
    let here = num(&a["why"]["steps"]) < 2.0;
    let because = if on_way && here { String::new() } else { because(kit, &a["why"]) };
    if !because.is_empty() {
        all.push((because, TEXT));
    }
    if !a["step"].is_null() {
        all.push((super::machine::step_words(kit, &a["step"], yes(&a["step"]["here"])), HEAD));
    }
    all
}

/// What a Mill Dam holds, whose it is, and what the keys do to it.
fn dam(w: &Words, dam: &Value, keys: &BTreeMap<String, String>) -> Vec<(String, Color32)> {
    let key = |name: &str| keys.get(name).cloned().unwrap_or_default();
    let (up, down) = (key("build_raise"), key("build_lower"));
    let held = w.number(num(&dam["held"]), 0);
    let team = num(&dam["team"]).to_string();
    let own = dam["own"] == true;
    let whose = if own { w.say("glance.dam.own") } else { w.with("glance.dam.theirs", &[("team", &team)]) };
    let mut all = vec![(whose, TEXT)];
    if dam["broken"] == true {
        all.push((w.say("glance.dam.broken"), BAD));
        return all;
    }
    all.push((w.with("glance.dam.held", &[("n", &held), ("of", &w.number(num(&dam["most"]), 0))]), TEXT));
    if dam["forced"] == true {
        all.push((w.say("glance.dam.forced"), BAD));
    }
    if own {
        all.push((w.with("glance.dam.keys", &[("up", &up), ("down", &down)]), SOFT));
    } else if dam["takes"] == true && num(&dam["held"]) > 0.0 {
        all.push((w.with("glance.dam.force", &[("down", &down)]), SOFT));
    }
    all
}

/// What a clockwork apprentice does or waits for, how long it still runs, and what the keys do to it.
fn apprentice(w: &Words, a: &Value, keys: &BTreeMap<String, String>) -> Vec<(String, Color32)> {
    let key = |name: &str| keys.get(name).cloned().unwrap_or_default();
    let does = text_of(&a["does"]);
    let item = w.name("item", text_of(&a["item"]));
    let stuck = matches!(does, "run_down" | "lacks" | "no_room" | "full" | "gone" | "blocked" | "hides");
    let mut all =
        vec![(w.with(&format!("glance.apprentice.{does}"), &[("item", &item)]), if stuck { BAD } else { TEXT })];
    let minutes = num(&a["minutes"]);
    if minutes > 0.0 {
        all.push((w.with("glance.apprentice.minutes", &[("n", &w.number(minutes, 0))]), TEXT));
    }
    let teach = match (does, a["knows"] == true) {
        ("watches", _) => return all,
        ("watches_you", _) => "glance.apprentice.enough",
        (_, true) => "glance.apprentice.anew",
        (_, false) => "glance.apprentice.teach",
    };
    all.push((w.with(teach, &[("key", &key("interact"))]), SOFT));
    let wind = if a["spring"] == true { "glance.apprentice.spring" } else { "glance.apprentice.wind" };
    all.push((w.with(wind, &[("key", &key("build_raise"))]), SOFT));
    all
}

/// Beside the middle of the sight: the name of what is looked at and what it does, with the
/// key that opens a machine.
pub fn show(p: &Painter, kit: &Kit, a: &Value, keys: &BTreeMap<String, String>, screen: Rect) {
    if text_of(&a["id"]).is_empty() {
        return;
    }
    let (kind, id) = (text_of(&a["kind"]), text_of(&a["id"]));
    let lines = if !a["dam"].is_null() {
        dam(&kit.words, &a["dam"], keys)
    } else if !a["apprentice"].is_null() {
        apprentice(&kit.words, &a["apprentice"], keys)
    } else {
        lines(kit, a)
    };
    let lines: Vec<_> = lines
        .into_iter()
        .map(|(words, colour)| {
            // Red for what stands, gold for one's own mark, the rest quiet.
            let colour = if colour == BAD || colour == GOLD { colour } else { m::DIM };
            (words, colour)
        })
        .collect();
    let middle = screen.center();
    let key = keys.get("interact").filter(|k| kind == "machine" && !k.is_empty());
    let left = middle.x + 58.0;
    let tall = 36.0 + lines.len() as f32 * 24.0;
    m::pool(kit, p, pos2(middle.x + 110.0, middle.y + tall / 2.0 - 16.0), vec2(260.0, tall.max(70.0)), 0.62);
    if let Some(key) = key {
        m::key(p, pos2(middle.x + 24.0, middle.y), key, m::BONE, true);
    }
    // A person wears their mark where a thing has nothing but its name.
    let name = if kind == "person" {
        super::signs::draw(p, pos2(left - 20.0, middle.y - 6.0), &a["signs"][0], 24.0);
        kit.say("glance.person")
    } else {
        kit.words.name(kind, id)
    };
    m::words(p, pos2(left, middle.y - 17.0), Align::Min, &name, 23.0, m::BONE, Weight::Title, true);
    let mut y = middle.y + 9.0;
    for (words, colour) in lines {
        let on = m::wrapped(p, pos2(left, y), WIDE, &words, 16.0, colour, Weight::Medium, true);
        y += on.height() + 3.0;
    }
}

#[cfg(test)]
mod tests {
    use super::{apprentice, dam};
    use crate::words::Words;
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn an_apprentice_tells_what_it_waits_for() {
        let w = Words::new(json!({"texts": {}}));
        let keys = BTreeMap::from([("build_raise".into(), "R".into()), ("interact".into(), "E".into())]);
        let said = |a| apprentice(&w, &a, &keys).into_iter().map(|l| l.0).collect::<Vec<_>>();
        let new = json!({"does": "idle", "item": null, "knows": false, "minutes": 0, "spring": false});
        assert_eq!(said(new), ["Knows no work yet", "E: show it a round of work", "R: wind it up by hand"]);
        let stuck = json!({"does": "gone", "item": null, "knows": true, "minutes": 7, "spring": true});
        assert_eq!(
            said(stuck),
            [
                "What it worked at is gone: show it a new round",
                "Runs for 7 more minutes",
                "E: show it another round",
                "R: put in a Winding Spring"
            ]
        );
    }

    #[test]
    fn a_dam_tells_what_the_keys_do() {
        let w = Words::new(json!({"texts": {}}));
        let keys = BTreeMap::from([("build_raise".into(), "R".into()), ("build_lower".into(), "F".into())]);
        let said = |d| dam(&w, &d, &keys).into_iter().map(|l| l.0).collect::<Vec<_>>();
        let own = json!({"held": 40, "most": 75, "team": 0, "own": true, "broken": false, "forced": false});
        assert_eq!(
            said(own),
            ["Your dam", "Holds back 40% of the river, 75% at most", "R: hold back more · F: let more through"]
        );
        let theirs = json!({"held": 40, "most": 75, "team": 1, "own": false, "broken": false, "takes": true});
        assert_eq!(said(theirs)[2], "Your wheels lose by it. F: force it open");
        let broken = json!({"held": 40, "team": 1, "own": false, "broken": true});
        assert_eq!(said(broken), ["Team 1's dam", "Broken: it holds nothing until it stands again"]);
    }
}
