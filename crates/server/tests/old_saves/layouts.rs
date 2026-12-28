//! A section whose bytes changed has another version, and every version has a kept save.

use crate::keep::{self, name, Kept, SECTIONS};
use crate::summary;
use ff_base::Section;
use ff_save::{section_version, State};
use ff_server::Game;
use ff_terrain::Map;
use std::collections::BTreeMap;
use std::sync::Arc;

const RECORD: &str = "cargo test -p ff-server --test old_saves record -- --ignored";

fn what_to_do(section: &str, version: u16) -> String {
    let place = match section {
        "people" => "PEOPLE_VERSION in crates/server/src/game.rs",
        _ => "LAYOUTS in crates/world/src/state.rs",
    };
    format!(
        "Worlds that people play in would be lost. If you changed how `{section}` is written:\n\
         1. raise its version to {} in {place},\n\
         2. add a step to UPGRADES in crates/save/src/upgrade.rs that makes the new bytes out of the old ones,\n\
         3. keep a save with the new version: {RECORD}\n\
         More is in tests/saves/README.md. If you changed nothing there, then loading changes the world: a bug.",
        version + 1
    )
}

/// Compares what a save holds with what this build writes for the same state. Sections that
/// were brought from an older version are left out.
fn differences(kept: &Kept, old: &[Section], new: &[Section]) -> Vec<String> {
    let versions = kept.versions();
    let mut found = BTreeMap::new();
    for o in old {
        let (section, version) = (name(o.id), versions[&o.id]);
        let n = new.iter().find(|n| (n.id, n.instance) == (o.id, o.instance));
        if n.is_none_or(|n| n.version != version || n.bytes == o.bytes) {
            continue;
        }
        let n = n.unwrap();
        let at = o.bytes.iter().zip(&n.bytes).position(|(a, b)| a != b).unwrap_or(o.bytes.len().min(n.bytes.len()));
        let near = |s: &Section| s.bytes[at..s.bytes.len().min(at + 12)].to_vec();
        found.entry(o.id).or_insert(format!(
            "Section `{section}` ({}/{}) of {}.save is still version {version}, but this build writes other bytes for \
             the same state: {} instead of {}, the first difference at byte {at}: {:?} instead of {:?}.\n{}",
            o.id,
            o.instance,
            kept.number,
            n.bytes.len(),
            o.bytes.len(),
            near(n),
            near(o),
            what_to_do(section, version)
        ));
    }
    found.into_values().collect()
}

/// Read and written with the content of its own day, a save comes out as it was. So a new
/// recipe or price never counts as a change here.
#[test]
fn bytes_change_only_with_the_version() {
    let all = keep::all();
    let newest = all.last().expect("a kept save").number;
    let mut problems = vec![];
    for kept in &all {
        let content = match kept.content() {
            Ok(content) => Arc::new(content),
            // The format of the content went on. The newest save must not depend on that.
            Err(e) if kept.number == newest => {
                panic!("{newest}.content can't be read any more: {e}\nKeep another save: {RECORD}")
            }
            Err(_) => continue,
        };
        let (head, old) = kept.decode();
        assert_eq!(content.hash, head.content, "{}.content is not the one of the save", kept.number);
        let game = match keep::load(&content, old.clone()) {
            Ok(game) => game,
            Err(e) => {
                // Mostly it begins with the name of the section.
                let section = SECTIONS.iter().find(|(_, name)| e.starts_with(&format!("{name}: ")));
                let advice = section.map_or(
                    "If a version was raised, UPGRADES in crates/save/src/upgrade.rs needs a step for it. See \
                     tests/saves/README.md."
                        .to_string(),
                    |(id, name)| what_to_do(name, kept.versions()[id]),
                );
                problems.push(format!(
                    "{}.save can't be read any more with the content of its own day: {e}\n{advice}",
                    kept.number
                ));
                continue;
            }
        };
        problems.extend(differences(kept, &old, &game.sections()));
        // Two numbers that changed places give the same bytes, but another meaning.
        let [_, always, that_day] = summary::parts(&kept.text);
        let now = [summary::always(&game), summary::that_day(&game)].concat();
        let lost = summary::lost(&[always, that_day].concat(), &now);
        if !lost.is_empty() {
            let lost = lost.join("\n");
            problems.push(format!(
                "{}.save is read, but means something else now. No longer true:\n{lost}\n\
                 Did two fields of a section change places? Then its version must be raised, see tests/saves/README.md.",
                kept.number
            ));
        }
    }
    assert!(problems.is_empty(), "\n\n{}\n", problems.join("\n\n"));
}

/// The numbers that the world and the server write are those that `ff-save` brings old
/// saves to. Without this a new world could be saved and never opened again.
#[test]
fn everybody_means_the_same_version() {
    let content = Arc::new(keep::today());
    let game = Game::new(content.clone(), Arc::new(Map::test_map(&content)), 1).unwrap();
    // The full home and the round have mutually exclusive sections.
    let all = keep::all();
    let latest = |round: bool| {
        let kept = all.iter().rev().find(|k| {
            let versions = k.versions();
            // Of the whole script or of the expedition, and none of the small worlds.
            ![30, 48, 60, 64, 69, 70].iter().any(|id| versions.contains_key(id)) && versions.contains_key(&14) == round
        });
        let kept = kept.expect("a kept save of each kind");
        // With the content of its day: a changed number starts the market anew.
        keep::load(&Arc::new(kept.content().unwrap()), kept.decode().1).unwrap()
    };
    let written: BTreeMap<u32, u16> = game
        .sections()
        .iter()
        .chain(&latest(false).sections())
        .chain(&latest(true).sections())
        .chain(&latest_with(&all, 30))
        .chain(&latest_with(&all, 48))
        .chain(&latest_with(&all, 60))
        .chain(&latest_with(&all, 64))
        .chain(&latest_with(&all, 66))
        .chain(&latest_with(&all, 69))
        .chain(&latest_with(&all, 70))
        .map(|s| (s.id, s.version))
        .collect();
    assert_eq!(
        written.keys().copied().collect::<Vec<_>>(),
        SECTIONS.map(|(id, _)| id),
        "a new section: name it in keep.rs"
    );
    for (id, version) in written {
        let known = section_version(id);
        assert_eq!(
            version,
            known,
            "section `{}` is written in version {version}, but UPGRADES in crates/save/src/upgrade.rs ends at {known}",
            name(id)
        );
    }
}

/// The sections of the newest save that has this one (30: raiders from another world, 48: felled trees, 60: a cellar,
/// 64: gear, 66: brews, 69: stolen goods, 70: clockwork spiders), read with its content.
fn latest_with(all: &[Kept], id: u32) -> Vec<Section> {
    let kept = all.iter().rev().find(|k| k.versions().contains_key(&id)).expect("a kept save with it");
    keep::load(&Arc::new(kept.content().unwrap()), kept.decode().1).unwrap().sections()
}

#[test]
fn every_version_has_a_kept_save() {
    let kept: Vec<_> = keep::all().iter().map(Kept::versions).collect();
    for (id, section) in SECTIONS {
        for version in 1..=section_version(id) {
            let there = kept.iter().any(|versions| versions.get(&id) == Some(&version));
            assert!(there, "no kept save has section `{section}` in version {version}. Keep one: {RECORD}");
        }
    }
}
