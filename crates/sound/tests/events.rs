//! Every game event has a sound, or a reason to be silent (`data/events.json`). The events are read
//! from the source of the crates that declare them, as text: this crate depends on none of them.

use ff_sound::Book;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The files whose public enums are looked at.
const SOURCES: [&str; 8] = [
    include_str!("../../api/src/event.rs"),
    include_str!("../../api/src/command.rs"),
    include_str!("../../api/src/site.rs"),
    include_str!("../../protocol/src/server.rs"),
    include_str!("../../raids/src/alarms.rs"),
    include_str!("../../raids/src/state.rs"),
    include_str!("../../menus/src/lib.rs"),
    include_str!("../../menus/src/kit.rs"),
];

/// Enums in those files that say how something is, or only wrap another, not that something happens.
const NOT_EVENTS: [&str; 13] = [
    "Command",
    "Audience",
    "BuildKind",
    "RaidSide",
    "Filter",
    "Shape",
    "At",
    "Kind",
    "Card",
    "Signal",
    "Stopped",
    "Begins",
    "ApprenticeDoes",
];

/// The public enums of a source file with the names of their variants; also those inside
/// `wire_enum!` and `messages!`.
fn enums(source: &str) -> Vec<(String, Vec<String>)> {
    let code: String =
        source.lines().map(|l| l.split("//").next().unwrap_or_default()).fold(String::new(), |a, l| a + l + "\n");
    let mut all = vec![];
    for part in code.split("pub enum ").skip(1) {
        let name: String = part.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let body = &part[part.find('{').expect("an enum has a body") + 1..];
        let (mut deep, mut wanted, mut word, mut variants) = (0, true, String::new(), vec![]);
        for c in body.chars() {
            if wanted && deep == 0 && (c.is_alphanumeric() || c == '_') {
                word.push(c);
                continue;
            }
            // A number before a variant is its number on the wire.
            if word.starts_with(char::is_uppercase) {
                variants.push(word.clone());
                wanted = false;
            }
            word.clear();
            match c {
                '{' | '(' | '[' => deep += 1,
                '}' if deep == 0 => break,
                '}' | ')' | ']' => deep -= 1,
                ',' | ';' if deep == 0 => wanted = true,
                _ => {}
            }
        }
        all.push((name, variants));
    }
    all
}

/// What is wrong with the list, one line each.
fn faults(sources: &[&str], list: &Value, book: &Book) -> Vec<String> {
    let found: BTreeMap<String, Vec<String>> =
        sources.iter().flat_map(|s| enums(s)).filter(|(n, _)| !NOT_EVENTS.contains(&n.as_str())).collect();
    let none = serde_json::Map::new();
    let list = list.as_object().unwrap_or(&none);
    let mut wrong = vec![];
    let all: BTreeSet<&String> = found.keys().chain(list.keys()).collect();
    for name in all {
        let entries = list.get(name).and_then(Value::as_object).unwrap_or(&none);
        let variants: BTreeSet<&String> = found.get(name).into_iter().flatten().collect();
        for v in &variants {
            if !entries.contains_key(v.as_str()) {
                wrong.push(format!("{name}.{v} has no entry in events.json"));
            }
        }
        for (v, entry) in entries {
            if !variants.contains(v) {
                wrong.push(format!("{name}.{v} is in events.json but not in the code"));
            }
            let reason = entry["silent"].as_str().is_some_and(|r| !r.trim().is_empty());
            let sounds = entry.as_array().map_or_else(|| vec![entry], |a| a.iter().collect());
            let known = !sounds.is_empty() && sounds.iter().all(|s| s.as_str().is_some_and(|s| book.find(s).is_some()));
            if !reason && !known {
                wrong.push(format!("{name}.{v}: {entry} is no sound and no reason to be silent"));
            }
        }
    }
    wrong
}

fn list() -> Value {
    serde_json::from_str(include_str!("../data/events.json")).expect("events.json")
}

#[test]
fn every_event_has_a_sound_or_a_reason() {
    let wrong = faults(&SOURCES, &list(), &Book::new().unwrap());
    assert!(
        wrong.is_empty(),
        "{}\nGive each a line in crates/sound/data/events.json: a sound, or {{\"silent\": \"why\"}}. \
         Anybody who adds an event may add that line.",
        wrong.join("\n")
    );
}

#[test]
fn a_missing_entry_or_sound_is_found() {
    let source =
        "messages! { pub enum Made { /// A, B.\n 1 One { a: (u8, u8) } Reliable A + B; 2 Two {} Lossy 1; } }\n\
                  pub enum Plain { #[default] Three, Four(u8, u8), Five }";
    let names: Vec<_> = enums(source).into_iter().flat_map(|e| e.1).collect();
    assert_eq!(names, ["One", "Two", "Three", "Four", "Five"]);
    let list = serde_json::json!({"Made": {"One": "no_such_sound", "Gone": "build"}, "Plain": {"Three": {"silent": ""}, "Four": [], "Five": "build"}});
    let wrong = faults(&[source], &list, &Book::new().unwrap());
    assert_eq!(wrong.len(), 5, "{wrong:?}");
}
