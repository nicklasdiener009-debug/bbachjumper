//! The player's blueprints: kept in one file in their own folder, the same in every world.
//! That file is there twice, see `twice.rs`. What one is, is `ff_hands`' text; here they are listed, read, saved and handed to the menus.

use crate::twice;
use ff_api::{BuildKind, PlayerCommand, LONGEST_TEAM_BLUEPRINT};
use ff_client_core::{name_of, named, tidy_name, Client, Fittings, Section};
use ff_content::{Content, ItemId, TransportId, TransportKind, UnlockId};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE: &str = "blueprints.json";
/// So many at most.
pub const MOST: usize = 200;
/// A file that is longer than this is not ours.
const LARGEST_FILE: u64 = 8 << 20;

#[derive(Clone)]
struct Kept {
    id: u64,
    name: String,
    /// What the player filed it under; empty for none.
    category: String,
    text: String,
    pieces: usize,
}

#[derive(Default)]
pub struct Shelf {
    /// Read the first time it is wanted. `None` until then, or without a file.
    file: Option<PathBuf>,
    list: Vec<Kept>,
    next: u64,
    /// The file can't be read: it is left as it is.
    damaged: bool,
}

impl Shelf {
    fn open(&mut self, client: &Client) {
        let file = client.blueprint_file();
        if self.file.as_deref() == file {
            return;
        }
        *self = Self { file: file.map(Path::to_owned), ..Self::default() };
        let Some(file) = file else { return };
        match twice::read(file, LARGEST_FILE, read) {
            Ok(Some((next, list))) => {
                self.next = next;
                self.list = list
                    .into_iter()
                    .map(|(id, name, category, text)| {
                        let pieces = client.read_blueprint(&text).map_or(0, |s| s.len());
                        Kept { id, name, category, text, pieces }
                    })
                    .collect();
            }
            Ok(None) => {}
            Err(why) => {
                eprintln!("{why}");
                self.damaged = true;
            }
        }
    }

    /// The answer to `{"ask": "blueprints", "chosen": id}`.
    pub fn answer(&mut self, client: &Client, chosen: Option<u64>) -> Value {
        self.open(client);
        let mine =
            self.list.iter().map(|k| json!({"id": k.id, "name": k.name, "category": k.category, "pieces": k.pieces}));
        let team = client.team_blueprints().iter().map(|(name, text)| {
            let pieces = client.read_blueprint(text).map_or(0, |s| s.len());
            json!({"id": team_id(name), "name": name, "category": "", "pieces": pieces, "team": true})
        });
        let entries: Vec<Value> = mine.chain(team).collect();
        let found = chosen.and_then(|id| {
            let own = self.list.iter().find(|k| k.id == id).map(|k| (id, k.name.as_str(), k.text.as_str(), false));
            own.or_else(|| shared(client, id).map(|(n, t)| (id, n, t, true)))
        });
        let chosen = found.map(|(id, name, text, team)| {
            let mut about = match client.read_blueprint(text) {
                Ok(section) => about(client, &section),
                Err(_) => json!({"unreadable": true}),
            };
            about["id"] = json!(id);
            about["name"] = json!(name);
            about["text"] = json!(named(text, name));
            about["team"] = json!(team);
            about
        });
        let hand = client.blueprint().and_then(|t| client.read_blueprint(&t).ok()).map(|s| about(client, &s));
        json!({
            "keeps": self.file.is_some() && !self.damaged,
            "damaged": self.damaged,
            "full": self.list.len() >= MOST,
            "entries": entries,
            "chosen": chosen,
            "hand": hand,
        })
    }

    /// Carries out a wish about blueprints. `None` when it is another wish.
    pub fn send(&mut self, client: &mut Client, wish: &Value) -> Option<Result<Value, &'static str>> {
        let what = wish["do"].as_str()?.strip_prefix("blueprint_")?;
        // A planner step needs no file.
        if what == "row" {
            return Some(row(client, wish));
        }
        self.open(client);
        let id = wish["id"].as_u64();
        let at = id.and_then(|id| self.list.iter().position(|k| k.id == id));
        let name = wish["name"].as_str().map(tidy_name).filter(|n| !n.is_empty());
        if let Some((name, text)) = id.and_then(|id| shared(client, id)).map(|(n, t)| (n.to_owned(), t.to_owned())) {
            return Some(match what {
                "hold" => client.hold_blueprint(&text).map(|()| json!({"ok": true})).map_err(|_| "not_possible_here"),
                "unshare" => tell(client, PlayerCommand::DropBlueprint { name }),
                _ => Err("not_possible_here"),
            });
        }
        Some(match (what, at) {
            ("share", Some(at)) => {
                let Kept { name, text, .. } = self.list[at].clone();
                if text.len() > LONGEST_TEAM_BLUEPRINT {
                    return Some(Err("too_large_to_share"));
                }
                tell(client, PlayerCommand::ShareBlueprint { name, text })
            }
            ("hold", Some(at)) => client
                .hold_blueprint(&self.list[at].text)
                .map(|()| json!({"ok": true}))
                .map_err(|_| "not_possible_here"),
            ("save", _) => match (client.blueprint(), name) {
                (Some(text), Some(name)) => self.add(client, &text, name),
                _ => Err("not_possible_here"),
            },
            ("take", _) => match wish["text"].as_str() {
                Some(text) => match client.read_blueprint(text) {
                    Ok(section) => {
                        // Written anew, so that only what the game understands is kept.
                        let again = section.text(client.content()).ok_or("no_blueprint");
                        let name = name_of(text).or(name).unwrap_or_else(|| "?".to_owned());
                        again.and_then(|again| self.add(client, &again, name))
                    }
                    Err(_) => Err("no_blueprint"),
                },
                None => Err("no_blueprint"),
            },
            ("rename", Some(at)) => match name {
                Some(name) => self.change(|list| list[at].name = name),
                None => Err("not_possible_here"),
            },
            ("file", Some(at)) => {
                let category = tidy_name(wish["category"].as_str().unwrap_or_default());
                self.change(|list| list[at].category = category)
            }
            // The copy in hand takes the place of a kept one; its name and category stay.
            ("save_over", Some(at)) => match client.blueprint() {
                Some(text) => match client.read_blueprint(&text) {
                    Ok(section) => {
                        let pieces = section.len();
                        self.change(|list| (list[at].text, list[at].pieces) = (text, pieces))
                    }
                    Err(_) => Err("no_blueprint"),
                },
                None => Err("not_possible_here"),
            },
            ("delete", Some(at)) => self.change(|list| drop(list.remove(at))),
            _ => Err("not_possible_here"),
        })
    }

    fn add(&mut self, client: &Client, text: &str, name: String) -> Result<Value, &'static str> {
        if self.list.len() >= MOST {
            return Err("shelf_full");
        }
        let pieces = client.read_blueprint(text).map_err(|_| "no_blueprint")?.len();
        let id = self.next + 1;
        let text = text.to_owned();
        self.next = id;
        self.change(|list| list.push(Kept { id, name, category: String::new(), text, pieces }))?;
        Ok(json!({"ok": true, "id": id}))
    }

    /// Changes the list and writes it. When that fails, nothing has changed.
    fn change(&mut self, act: impl FnOnce(&mut Vec<Kept>)) -> Result<Value, &'static str> {
        let Some(file) = self.file.clone().filter(|_| !self.damaged) else { return Err("not_kept") };
        let old = self.list.clone();
        act(&mut self.list);
        if let Err(why) = write(&file, self.next, &self.list) {
            eprintln!("{}: {why}", file.display());
            self.list = old;
            return Err("not_kept");
        }
        Ok(json!({"ok": true}))
    }
}

/// The number a blueprint of the team's shelf goes by: far from those of the own, and from its name, so that it stays
/// when others come and go.
fn team_id(name: &str) -> u64 {
    let hash = name.bytes().fold(0xcbf2_9ce4_u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    (1 << 40) | u64::from(hash)
}

fn shared(client: &Client, id: u64) -> Option<(&str, &str)> {
    let all = client.team_blueprints();
    all.iter().find(|(n, _)| team_id(n) == id).map(|(n, t)| (n.as_str(), t.as_str()))
}

fn tell(client: &mut Client, wish: PlayerCommand) -> Result<Value, &'static str> {
    client.can(&wish).map_err(|_| "not_possible_here")?;
    client.send(wish);
    Ok(json!({"ok": true}))
}

/// A step of the factory planner comes into the hands: its machines side by side, with the
/// best belt the team has.
fn row(client: &mut Client, wish: &Value) -> Result<Value, &'static str> {
    let content = client.content();
    let recipe = wish["recipe"].as_str().and_then(|r| content.find_recipe(r)).ok_or("no_such_thing")?;
    let machine = wish["machine"].as_str().and_then(|m| content.find_machine(m)).ok_or("no_such_thing")?;
    let count = wish["count"].as_f64().filter(|n| (1.0..=100.0).contains(n)).ok_or("row_too_long")? as usize;
    let have = client.unlocks();
    let open = |id| {
        content
            .unlocks
            .iter()
            .enumerate()
            .any(|(n, u)| u.transports.contains(&id) && have.iter().any(|h| usize::from(h.0) == n))
    };
    let best = |kind| {
        let all = content.transports.iter().enumerate().filter(|(_, t)| t.kind == kind);
        all.map(|(n, t)| (std::cmp::Reverse(t.gap_ticks), TransportId(n as u16)))
            .filter(|(_, id)| open(*id))
            .max()
            .map(|(_, id)| id)
    };
    let (Some(belt), Some(splitter), Some(merger)) =
        (best(TransportKind::Belt), best(TransportKind::Splitter), best(TransportKind::Merger))
    else {
        return Err("not_unlocked");
    };
    let with = Fittings { belt, splitter, merger };
    let section = Section::row(content, recipe, machine, count, with).ok_or("row_too_long")?;
    let text = section.text(content).ok_or("not_possible_here")?;
    client.hold_blueprint(&text).map_err(|_| "not_possible_here")?;
    Ok(json!({"ok": true}))
}

/// The next number, and of each: its number, name, category and text.
type Entries = (u64, Vec<(u64, String, String, String)>);

fn read(bytes: &[u8]) -> Result<Entries, String> {
    let book: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let next = book["next"].as_u64().ok_or("no next number")?;
    let entry = |e: &Value| {
        let category = tidy_name(e["category"].as_str().unwrap_or_default());
        Some((e["id"].as_u64()?, tidy_name(e["name"].as_str()?), category, e["text"].as_str()?.to_owned()))
    };
    let list = book["blueprints"].as_array().ok_or("no list")?.iter().map(entry).collect::<Option<_>>();
    Ok((next, list.ok_or("a broken entry")?))
}

fn write(file: &Path, next: u64, list: &[Kept]) -> std::io::Result<()> {
    let entry = |k: &Kept| json!({"id": k.id, "name": k.name, "category": k.category, "text": k.text});
    let entries: Vec<Value> = list.iter().map(entry).collect();
    let bytes = serde_json::to_vec_pretty(&json!({"next": next, "blueprints": entries}))?;
    // What couldn't be read again must not be written.
    if bytes.len() as u64 > LARGEST_FILE {
        return Err(std::io::Error::other("too large"));
    }
    twice::write(file, &bytes)
}

/// What a section is made of, for the screen.
fn about(client: &Client, section: &Section) -> Value {
    let content = client.content();
    let mut made: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for part in &section.parts {
        let (kind, id) = match part.kind {
            BuildKind::Machine { id } => ("machine", content.machine(id).map(|m| m.id.as_str())),
            BuildKind::Junction { id } => ("transport", content.transport(id).map(|t| t.id.as_str())),
            BuildKind::Structure { id } => ("structure", content.structure(id).map(|s| s.id.as_str())),
            BuildKind::Vehicle { .. } => ("transport", None),
        };
        if let Some(id) = id {
            *made.entry((kind, id)).or_default() += 1;
        }
    }
    for run in &section.runs {
        if let Some(line) = content.transport(run.kind) {
            *made.entry(("transport", &line.id)).or_default() += 1;
        }
    }
    let carried = client.bag();
    let name = |i: &ItemId| content.item(*i).map_or("", |i| i.id.as_str());
    let cost: Vec<Value> = client
        .price_of(section)
        .iter()
        .map(|(item, need)| json!({"item": name(item), "need": need, "have": carried.get(item).copied().unwrap_or(0)}))
        .collect();
    let size = section.bounds(content).map_or([0.0; 3], |b| {
        let metres = |a: i32, b: i32| f64::from(b - a) / 1000.0;
        [metres(b.low.x, b.high.x), metres(b.low.z, b.high.z), metres(b.low.y, b.high.y)]
    });
    json!({
        "pieces": section.len(),
        "made_of": made.iter().map(|((kind, id), count)| json!({"kind": kind, "id": id, "count": count})).collect::<Vec<_>>(),
        "cost": cost,
        "size": size,
        "locked": locked(client, content, section),
    })
}

/// The unlocks that would open what the team can't build yet.
fn locked<'a>(client: &Client, content: &'a Content, section: &Section) -> Vec<&'a str> {
    let have: Vec<UnlockId> = client.unlocks();
    let open = |i: usize| have.iter().any(|u| usize::from(u.0) == i);
    let mut need: Vec<&str> = vec![];
    let mut want = |gives: &dyn Fn(&ff_content::Unlock) -> bool| {
        let mut all = content.unlocks.iter().enumerate().filter(|(_, u)| gives(u)).peekable();
        let Some((_, first)) = all.peek().copied() else { return };
        if !all.any(|(i, _)| open(i)) && !need.contains(&first.id.as_str()) {
            need.push(&first.id);
        }
    };
    for part in &section.parts {
        match part.kind {
            BuildKind::Machine { id } => want(&|u| u.machines.contains(&id)),
            BuildKind::Junction { id } => want(&|u| u.transports.contains(&id)),
            BuildKind::Structure { id } => want(&|u| u.structures.contains(&id)),
            BuildKind::Vehicle { .. } => {}
        }
        if let Some(recipe) = part.set.recipe {
            want(&|u| u.recipes.contains(&recipe));
        }
    }
    for run in &section.runs {
        let kind = run.kind;
        want(&|u| u.transports.contains(&kind));
    }
    need
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("ff-shelf-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn client(file: PathBuf) -> Client {
        let mut client = Client::offline(std::sync::Arc::new(ff_client_core::content().unwrap()));
        client.keep_blueprints_in(file);
        client
    }

    const ROW: &str = "factory fighter blueprint 1\nmachine hearth 0 0 0 0 iron_bar speed=50\n";

    #[test]
    fn kept_between_games() {
        let dir = folder("kept");
        let file = dir.join(FILE);
        let mut me = client(file.clone());
        let mut shelf = Shelf::default();
        let take = |s: &mut Shelf, c: &mut Client, text: &str| {
            s.send(c, &json!({"do": "blueprint_take", "text": text})).unwrap()
        };
        let id = take(&mut shelf, &mut me, &named(ROW, "Iron")).unwrap()["id"].as_u64();
        assert_eq!(take(&mut shelf, &mut me, "rubbish"), Err("no_blueprint"));
        let rename = json!({"do": "blueprint_rename", "id": id, "name": "  Bars\n "});
        assert_eq!(shelf.send(&mut me, &rename).unwrap(), Ok(json!({"ok": true})));
        let filed = json!({"do": "blueprint_file", "id": id, "category": " Smelting "});
        assert_eq!(shelf.send(&mut me, &filed).unwrap(), Ok(json!({"ok": true})));
        // Nothing in hand to save over it with.
        let over = json!({"do": "blueprint_save_over", "id": id});
        assert_eq!(shelf.send(&mut me, &over).unwrap(), Err("not_possible_here"));

        let mut later = Shelf::default();
        let again = later.answer(&client(file.clone()), id);
        assert_eq!(again["entries"][0]["name"], "Bars");
        assert_eq!(again["entries"][0]["category"], "Smelting");
        assert_eq!(again["entries"][0]["pieces"], 1);
        assert!(again["chosen"]["text"].as_str().unwrap().contains("speed=50"));
        assert!(!again["chosen"]["cost"].as_array().unwrap().is_empty());

        let mut me = client(file.clone());
        assert_eq!(later.send(&mut me, &json!({"do": "blueprint_hold", "id": id})).unwrap(), Ok(json!({"ok": true})));
        assert!(me.blueprint().unwrap().contains("iron_bar speed=50"));
        // A changed copy replaces what was kept, under the same name and category.
        me.hold_blueprint("factory fighter blueprint 1\nmachine hearth 0 0 0 0 iron_bar speed=100\n").unwrap();
        assert_eq!(
            later.send(&mut me, &json!({"do": "blueprint_save_over", "id": id})).unwrap(),
            Ok(json!({"ok": true}))
        );
        let changed = Shelf::default().answer(&me, id);
        assert_eq!(
            (&changed["chosen"]["name"], &changed["entries"][0]["category"]),
            (&json!("Bars"), &json!("Smelting"))
        );
        assert!(changed["chosen"]["text"].as_str().unwrap().contains("speed=100"));
        assert_eq!(later.send(&mut me, &json!({"do": "blueprint_delete", "id": id})).unwrap(), Ok(json!({"ok": true})));
        assert_eq!(Shelf::default().answer(&me, None)["entries"].as_array().unwrap().len(), 0);
        _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_file_is_left_alone() {
        let dir = folder("damaged");
        let file = dir.join(FILE);
        fs::write(&file, "{ not this").unwrap();
        let mut me = client(file.clone());
        let mut shelf = Shelf::default();
        assert_eq!(shelf.answer(&me, None)["damaged"], true);
        assert_eq!(shelf.send(&mut me, &json!({"do": "blueprint_take", "text": ROW})).unwrap(), Err("not_kept"));
        assert_eq!(fs::read_to_string(&file).unwrap(), "{ not this");
        _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_second_file_serves_when_the_first_is_damaged() {
        let dir = folder("second");
        let file = dir.join(FILE);
        let mut me = client(file.clone());
        let take = json!({"do": "blueprint_take", "text": ROW});
        assert!(Shelf::default().send(&mut me, &take).unwrap().is_ok());
        fs::write(&file, "{ not this").unwrap();
        let mut shelf = Shelf::default();
        assert_eq!(shelf.answer(&me, None)["entries"].as_array().unwrap().len(), 1);
        assert_eq!(fs::read(file.with_extension("damaged.json")).unwrap(), b"{ not this");
        assert!(shelf.send(&mut me, &take).unwrap().is_ok());
        assert_eq!(Shelf::default().answer(&me, None)["entries"].as_array().unwrap().len(), 2);
        assert!(file.exists());
        _ = fs::remove_dir_all(&dir);
    }
}
