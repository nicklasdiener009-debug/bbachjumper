//! A section as text, to keep it in a file or send it to a friend. One line for each piece,
//! with the text ids of the content, so that it outlives new content:
//!
//! ```text
//! factory fighter blueprint 1
//! machine hearth 0 0 0 1 smelt_iron
//! structure plank_floor 0 0 4000 0
//! junction sorter_1 2000 0 0 0 - f1=items:iron_ore,copper_ore f2=unnamed
//! line belt_1 0 1 1 0  0 1000 2500  0 1000 4500
//! rope 2 0
//! rope l0 3
//! ```
//!
//! A block has its place in millimetres, its quarter turns, perhaps a recipe (`-` for none) and
//! then what is set: `speed=` in percent and `f<exit>=` what an exit lets through. A line has the
//! number of the part and of the port at both ends, then the points between them. A rope has the
//! number of the part it comes from, or `l` and the number of the belt that it watches, then that of
//! the part it leads to. `signal=` says what a watcher or gate waits for. A line `name ...` says what
//! the player called it.
//!
//! Version 2 is version 1 with ropes and `signal=`. What has neither is still written as version 1,
//! so that an older game reads it.

use crate::scene::body_of;
use crate::section::{End, Part, Rope, Run, Section, Setting, Tie, MOST_PIECES};
use ff_api::BuildKind;
use ff_api::{Filter, Signal, MOST_INPUTS};
use ff_base::Pos;
use ff_content::{Content, StructureId, TransportId, TransportKind};
use std::fmt::Write;

const NAME: &str = "name ";
/// A name is cut after so many letters.
pub const LONGEST_NAME: usize = 40;
const HEAD: &str = "factory fighter blueprint ";
const VERSION: u32 = 2;
/// Without ropes and signals.
const PLAIN: u32 = 1;
/// More than any section reaches, and far from where sums would no longer fit.
const FARTHEST: i32 = 1_000_000;
/// The server takes no more points between two ports.
const MOST_VIA: usize = 60;
/// No junction has more exits.
const MOST_EXITS: usize = 8;

/// Why a text is no blueprint.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Unread {
    NoBlueprint,
    /// Made by a newer game.
    TooNew,
    TooLarge,
    /// This game doesn't know this thing.
    Unknown(String),
    /// The line of this number, from 1, makes no sense.
    Line(usize),
}

/// What the player called it, if the text says.
pub fn name_of(text: &str) -> Option<String> {
    let found = text.lines().find_map(|l| l.trim().strip_prefix(NAME))?;
    let name = tidy_name(found);
    (!name.is_empty()).then_some(name)
}

/// The text of a blueprint with this name in it.
pub fn named(text: &str, name: &str) -> String {
    let mut lines: Vec<&str> = text.lines().filter(|l| !l.trim().starts_with(NAME)).collect();
    let line = format!("{NAME}{}", tidy_name(name));
    lines.insert(1.min(lines.len()), &line);
    lines.iter().flat_map(|l| [l, "\n"]).collect()
}

/// Without what would break a line or a screen.
pub fn tidy_name(name: &str) -> String {
    let plain: String = name.chars().filter(|c| !c.is_control()).collect();
    plain.trim().chars().take(LONGEST_NAME).collect::<String>().trim_end().to_owned()
}

fn filter_text(content: &Content, filter: &Filter) -> Option<String> {
    Some(match filter {
        Filter::Nothing {} => "nothing".to_owned(),
        Filter::Anything {} => "anything".to_owned(),
        Filter::Unnamed {} => "unnamed".to_owned(),
        Filter::Overflow {} => "overflow".to_owned(),
        Filter::Share { parts } => format!("share:{parts}"),
        Filter::Items { items } => {
            let ids: Option<Vec<&str>> = items.iter().map(|i| Some(&*content.item(*i)?.id)).collect();
            format!("items:{}", ids?.join(","))
        }
    })
}

fn signal_text(content: &Content, signal: Signal) -> Option<String> {
    Some(match signal {
        Signal::Full {} => "full".to_owned(),
        Signal::Empty {} => "empty".to_owned(),
        Signal::Works {} => "works".to_owned(),
        Signal::All {} => "all".to_owned(),
        Signal::Any {} => "any".to_owned(),
        Signal::Neither {} => "neither".to_owned(),
        Signal::Carries { item: None } => "carries".to_owned(),
        Signal::Carries { item: Some(item) } => format!("carries:{}", content.item(item)?.id),
    })
}

fn signal_from(content: &Content, text: &str, bad: &Unread) -> Result<Signal, Unread> {
    Ok(match text {
        "full" => Signal::Full {},
        "empty" => Signal::Empty {},
        "works" => Signal::Works {},
        "all" => Signal::All {},
        "any" => Signal::Any {},
        "neither" => Signal::Neither {},
        "carries" => Signal::Carries { item: None },
        _ => {
            let id = text.strip_prefix("carries:").ok_or_else(|| bad.clone())?;
            let item = content.find_item(id).ok_or_else(|| Unread::Unknown(id.to_owned()))?;
            Signal::Carries { item: Some(item) }
        }
    })
}

fn filter_from(content: &Content, text: &str, bad: &Unread) -> Result<Filter, Unread> {
    Ok(match text.split_once(':') {
        None => match text {
            "nothing" => Filter::Nothing {},
            "anything" => Filter::Anything {},
            "unnamed" => Filter::Unnamed {},
            "overflow" => Filter::Overflow {},
            _ => return Err(bad.clone()),
        },
        Some(("share", parts)) => Filter::Share { parts: parts.parse().map_err(|_| bad.clone())? },
        Some(("items", ids)) => {
            let item = |id: &str| content.find_item(id).ok_or_else(|| Unread::Unknown(id.to_owned()));
            Filter::Items { items: ids.split(',').map(item).collect::<Result<_, _>>()? }
        }
        Some(_) => return Err(bad.clone()),
    })
}

impl Section {
    /// Only for a copy in the hand, whose lines all end at its own parts. `None` otherwise.
    pub fn text(&self, content: &Content) -> Option<String> {
        let wired = !self.ropes.is_empty() || self.parts.iter().any(|p| p.set.signal.is_some());
        let mut out = format!("{HEAD}{}\n", if wired { VERSION } else { PLAIN });
        for p in &self.parts {
            let (word, id) = match p.kind {
                BuildKind::Machine { id } => ("machine", &content.machine(id)?.id),
                BuildKind::Junction { id } => ("junction", &content.transport(id)?.id),
                BuildKind::Structure { id } => ("structure", &content.structure(id)?.id),
                BuildKind::Vehicle { .. } => return None,
            };
            write!(out, "{word} {id} {} {} {} {}", p.pos.x, p.pos.y, p.pos.z, p.turn).ok()?;
            let set = &p.set;
            if set.speed.is_some() || !set.filters.is_empty() || set.recipe.is_some() || set.signal.is_some() {
                let recipe = match set.recipe {
                    Some(r) => &content.recipe(r)?.id,
                    None => "-",
                };
                write!(out, " {recipe}").ok()?;
            }
            if let Some(speed) = set.speed {
                write!(out, " speed={speed}").ok()?;
            }
            for (port, filter) in &set.filters {
                write!(out, " f{port}={}", filter_text(content, filter)?).ok()?;
            }
            if let Some(signal) = set.signal {
                write!(out, " signal={}", signal_text(content, signal)?).ok()?;
            }
            out.push('\n');
        }
        for r in &self.runs {
            let (End::Part(a, from), End::Part(b, to)) = (r.from, r.to) else { return None };
            write!(out, "line {} {a} {from} {b} {to}", content.transport(r.kind)?.id).ok()?;
            for p in r.points.get(1..r.points.len().checked_sub(1)?)? {
                write!(out, "  {} {} {}", p.x, p.y, p.z).ok()?;
            }
            out.push('\n');
        }
        for r in &self.ropes {
            let (l, n) = match r.from {
                Tie::Part(n) => ("", n),
                Tie::Run(n) => ("l", n),
            };
            writeln!(out, "rope {l}{n} {}", r.to).ok()?;
        }
        Some(out)
    }

    /// Takes any text at all: it may come from anywhere.
    pub fn from_text(content: &Content, text: &str) -> Result<Self, Unread> {
        let mut lines = text.lines().map(str::trim).enumerate().filter(|(_, l)| !l.is_empty());
        let head = lines.next().and_then(|(_, l)| l.strip_prefix(HEAD)).ok_or(Unread::NoBlueprint)?;
        match head.trim().parse::<u32>() {
            Ok(PLAIN | VERSION) => {}
            Ok(n) if n > VERSION => return Err(Unread::TooNew),
            _ => return Err(Unread::NoBlueprint),
        }
        let mut new = Self::default();
        for (n, line) in lines {
            let bad = Unread::Line(n + 1);
            if line.strip_prefix(NAME).is_some() {
                continue;
            }
            let words: Vec<&str> = line.split_whitespace().collect();
            if let ["rope", from, to] = words.as_slice() {
                new.ropes.push(new.rope(from, to).ok_or(bad)?);
                continue;
            }
            // Ropes come after the last piece and count as none, so the limit is for pieces alone.
            if new.len() >= MOST_PIECES {
                return Err(Unread::TooLarge);
            }
            let [word, id, rest @ ..] = words.as_slice() else { return Err(bad) };
            if *word == "line" {
                new.runs.push(new.line(content, id, rest, bad)?);
            } else {
                new.parts.push(block(content, word, id, rest, bad)?);
            }
        }
        if new.parts.is_empty() {
            return Err(Unread::NoBlueprint);
        }
        // Lines name only parts that came before, so nothing was cut off until here.
        new.loose(content).ok_or(Unread::NoBlueprint)
    }

    /// A rope between pieces that came before. No part has more than so many, and none twice.
    fn rope(&self, from: &str, to: &str) -> Option<Rope> {
        let to = to.parse::<usize>().ok().filter(|to| *to < self.parts.len())?;
        let from = match from.strip_prefix('l') {
            Some(n) => Tie::Run(n.parse().ok().filter(|n| *n < self.runs.len())?),
            None => Tie::Part(from.parse().ok().filter(|n| *n < self.parts.len() && *n != to)?),
        };
        let rope = Rope { from, to };
        let there = self.ropes.iter().filter(|r| r.to == to).count();
        (there < MOST_INPUTS && !self.ropes.contains(&rope)).then_some(rope)
    }

    fn line(&self, content: &Content, id: &str, rest: &[&str], bad: Unread) -> Result<Run, Unread> {
        use TransportKind::{Belt, Lift, Pipe, Shaft};
        let kind = content.find_transport(id).ok_or_else(|| Unread::Unknown(id.to_owned()))?;
        if !content.transport(kind).is_some_and(|t| matches!(t.kind, Belt | Lift | Pipe | Shaft)) {
            return Err(bad);
        }
        let [a, from, b, to, points @ ..] = rest else { return Err(bad) };
        let end = |part: &str, port: &str| {
            let (part, port) = (part.parse::<usize>().ok()?, port.parse::<u8>().ok()?);
            let p = self.parts.get(part)?;
            let place = body_of(content, &p.kind)?.1.get(usize::from(port))?.pos;
            Some((End::Part(part, port), p.pos.plus(place.quarter_turns(p.turn))))
        };
        let (Some((from, first)), Some((to, last))) = (end(a, from), end(b, to)) else { return Err(bad) };
        if points.len() % 3 != 0 || points.len() / 3 > MOST_VIA {
            return Err(bad);
        }
        let via: Option<Vec<Pos>> = points.chunks(3).map(place).collect();
        let points = std::iter::once(first).chain(via.ok_or(bad)?).chain([last]).collect();
        Ok(Run { kind, from, to, points, was: None })
    }
}

fn place(words: &[&str]) -> Option<Pos> {
    let one = |i: usize| words.get(i)?.parse::<i32>().ok().filter(|v| (-FARTHEST..=FARTHEST).contains(v));
    Some(Pos::new(one(0)?, one(1)?, one(2)?))
}

fn block(content: &Content, word: &str, id: &str, rest: &[&str], bad: Unread) -> Result<Part, Unread> {
    let unknown = || Unread::Unknown(id.to_owned());
    let kind = match word {
        "machine" => BuildKind::Machine { id: content.find_machine(id).ok_or_else(unknown)? },
        "junction" => {
            let id: TransportId = content.find_transport(id).ok_or_else(unknown)?;
            if !content.transport(id).is_some_and(|t| t.kind.is_junction()) {
                return Err(bad);
            }
            BuildKind::Junction { id }
        }
        "structure" => {
            let n = content.structures.iter().position(|s| s.id == id).ok_or_else(unknown)?;
            BuildKind::Structure { id: StructureId(n as u16) }
        }
        _ => return Err(bad),
    };
    let [_, _, _, turn, after @ ..] = rest else { return Err(bad) };
    let (Some(pos), Some(turn)) = (place(rest), turn.parse::<u8>().ok().filter(|t| *t < 4)) else {
        return Err(bad);
    };
    let mut set = Setting::default();
    let mut after = after.iter();
    match after.next() {
        None | Some(&"-") => {}
        Some(_) if word != "machine" => return Err(bad),
        Some(id) => set.recipe = Some(content.find_recipe(id).ok_or_else(|| Unread::Unknown((*id).to_owned()))?),
    }
    for one in after {
        let (key, value) = one.split_once('=').ok_or_else(|| bad.clone())?;
        if key == "speed" && word == "machine" {
            set.speed = Some(value.parse().map_err(|_| bad.clone())?);
        } else if key == "signal" && word == "junction" {
            set.signal = Some(signal_from(content, value, &bad)?);
        } else if let Some(port) = key.strip_prefix('f').filter(|_| word == "junction") {
            let port = port.parse().map_err(|_| bad.clone())?;
            if set.filters.len() >= MOST_EXITS {
                return Err(bad);
            }
            set.filters.push((port, filter_from(content, value, &bad)?));
        } else {
            return Err(bad);
        }
    }
    Ok(Part { kind, pos, turn, set, was: None })
}
