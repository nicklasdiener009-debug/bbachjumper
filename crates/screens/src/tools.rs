//! Tools that are put together from parts: what each of them would come to, and what it costs. The rules are those of
//! `ff-content`, `tools.rs`, which a test in `ff-client-lib` compares this with; the server has the last word.

use crate::Screens;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The slots of a tool in the order in which its parts are kept, and how many bits each of them has there.
pub const TOOL_SLOTS: [(&str, u32); 4] = [("head", 3), ("metal", 4), ("haft", 3), ("binding", 3)];
/// The kinds of tools, in the order in which one needs them.
const KINDS: [&str; 5] = ["axe", "pick", "spade", "sickle", "rod"];
/// So many of a kind somebody can own.
const MOST: usize = 4;

/// Something that a tool is put together from.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct ToolPart {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(rename = "part")]
    pub slot: String,
    pub number: u32,
    pub stage: String,
    /// Empty: it fits every tool.
    pub tools: Vec<String>,
    pub item: String,
    pub amount: u32,
    pace_pct: Option<u32>,
    wear_pct: Option<u32>,
    luck_pct: Option<u32>,
    learn_pct: Option<u32>,
    level: u32,
    hears: Hears,
    good_for: Vec<String>,
    trick: Trick,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Hears {
    level: u32,
    reach_pct: u32,
    calls: Vec<String>,
}

/// What a head does that no other does, with the numbers that this one needs.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
struct Trick {
    does: String,
    into: String,
    pct: u32,
    levels: u32,
    pace_pct: u32,
    upto: u32,
    every: u32,
    what: BTreeMap<String, String>,
    to_pct: u32,
    pieces: u32,
    reach_pct: u32,
    ring_pct: u32,
    time_pct: u32,
}

/// Goods that can be put together from parts, as `patterns` have them.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Pattern {
    pub goods: Vec<String>,
}

/// A tool that the player owns: `parts` packed as the server keeps them.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct OwnTool {
    pub tag: u32,
    pub item: String,
    pub parts: u32,
    /// The blows it still has, and those of a new one.
    pub left: u32,
    pub full: u32,
    /// The one of its kind that is taken into the hand.
    pub on: bool,
    /// Components in its sockets.
    pub fitted: u32,
    /// What it costs to mend. Only the most worn one of its kind has a price.
    pub mend: Vec<crate::Stack>,
}

/// The parts of a tool by their numbers.
type Make = [u32; 4];

fn unpacked(parts: u32) -> Make {
    let mut rest = parts;
    TOOL_SLOTS.map(|(_, bits)| {
        let n = rest & ((1 << bits) - 1);
        rest >>= bits;
        n
    })
}

fn packed(make: Make) -> u32 {
    let mut at = 0;
    make.into_iter().zip(TOOL_SLOTS).fold(0, |all, (n, (_, bits))| {
        at += bits;
        all | n << (at - bits)
    })
}

fn of(all: u32, pct: u32) -> u32 {
    (all * pct + 50) / 100
}

/// What a tool of certain parts can do.
struct Made<'a> {
    of: &'a Screens,
    kind: &'a str,
    parts: [&'a ToolPart; 4],
}

impl<'a> Made<'a> {
    fn trick(&self) -> &'a Trick {
        &self.parts[0].trick
    }
    fn all(&self, pct: impl Fn(&ToolPart) -> Option<u32>) -> u32 {
        self.parts.iter().fold(100, |sum, p| of(sum, pct(p).unwrap_or(100)))
    }
    fn pace(&self) -> u32 {
        self.all(|p| p.pace_pct)
    }
    fn needs(&self, item: &str) -> Option<(&'a str, u32)> {
        let needs = self.of.all.items.get(item)?.by_tool.as_ref()?;
        Some((&needs.kind, needs.level.into()))
    }
    /// How fast it gets something, in percent of bare hands. None: it can't.
    fn pace_at(&self, item: &str) -> Option<u32> {
        let (level, pace, trick) = (self.parts[1].level, self.pace(), self.trick());
        let least = match self.needs(item) {
            Some((kind, least)) if kind == self.kind => least,
            _ => return self.parts[0].good_for.iter().any(|g| g == item).then_some(pace),
        };
        match trick.does.as_str() {
            "twice" if least > trick.upto => return None,
            "deeper" if least > level => {
                return (least <= level + trick.levels).then(|| of(pace, trick.pace_pct));
            }
            _ if least > level => return None,
            _ => {}
        }
        let over = self.of.all.fights.get("tool_over_pct").map_or(0.0, |n| n.clamp(0.0, 50.0)) as u32;
        Some(of(pace, 100 + over * (level - least)))
    }
    /// How far a rod hears this, in metres. None: not at all.
    fn reach(&self, item: &str) -> Option<u32> {
        let (metal, trick) = (&self.parts[1].hears, self.trick());
        let level = self.needs(item).map_or(1, |n| n.1);
        let calls = metal.calls.iter().any(|c| c == item);
        let (mut far, mut hears, mut called) = (metal.reach_pct, metal.level, 125);
        match trick.does.as_str() {
            "needle" if !calls => return None,
            "needle" => called = trick.reach_pct,
            "deeper" => (hears, far) = (hears + trick.levels, of(far, trick.pace_pct)),
            _ => {}
        }
        let far = if calls { far * called / 100 } else { far };
        let usual = self.of.all.fights.get("dowse_reach_mm").copied().unwrap_or(250_000.0) as u32 / 1000;
        (level <= hears).then_some(usual * far / 100)
    }
    /// Pieces or answers until it is worn out, for one of good work.
    fn lasts(&self) -> u32 {
        let number = |id: &str, usual: f64| self.of.all.fights.get(id).copied().unwrap_or(usual).max(1.0) as u32;
        let blows = number(&format!("gear_wear_{}", if self.kind == "axe" { "hatchet" } else { self.kind }), 60.0);
        let every = if self.kind == "rod" { "tool_readings_per_wear" } else { "gear_tool_gathers_per_wear" };
        blows * number(every, 1.0) * self.all(|p| p.wear_pct).max(1) / 100
    }
    fn luck(&self) -> u32 {
        self.all(|p| p.luck_pct)
    }
    /// Seconds that a rod listens, in percent of the usual ones.
    fn time(&self) -> u32 {
        // The metal says how far, everything else how soon.
        let rest = [0, 2, 3].map(|slot| self.parts[slot].pace_pct.unwrap_or(100));
        let pace = rest.into_iter().fold(100, of);
        let time = 100 * 100 / pace.max(1);
        if self.trick().does == "fine" {
            of(time, self.trick().time_pct)
        } else {
            time
        }
    }
    /// What else comes of getting this: the goods, and after how many pieces.
    fn finds(&self, item: &str) -> Option<(&'a str, u32)> {
        let found = self.trick().what.get(item)?;
        let hard = self.needs(found).map_or(0, |n| n.1);
        let every = (self.trick().every * 100).div_ceil(self.luck().max(1)).max(2);
        (hard <= self.parts[1].level).then_some((found, every))
    }
    /// The head and its metal are one piece, so that any slot can say whether it is new.
    fn cost(&self, new: impl Fn(usize) -> bool) -> Vec<(&'a str, u32)> {
        let mut cost: Vec<(&str, u32)> = vec![];
        for (n, p) in self.parts.iter().enumerate().filter(|(n, _)| *n != 1) {
            let (item, new) = if n == 0 { (&self.parts[1].item, new(0) || new(1)) } else { (&p.item, new(n)) };
            if !new || p.amount == 0 || item.is_empty() {
                continue;
            }
            match cost.iter_mut().find(|(i, _)| i == item) {
                Some((_, all)) => *all += p.amount,
                None => cost.push((item, p.amount)),
            }
        }
        cost
    }
}

impl Screens {
    fn tool_part<'a>(&'a self, kind: &str, slot: usize, number: u32) -> Option<&'a ToolPart> {
        self.tool_parts(kind, slot).into_iter().find(|p| p.number == number)
    }

    /// What fits into a slot of this tool, in the order in which it was thought of.
    fn tool_parts(&self, kind: &str, slot: usize) -> Vec<&ToolPart> {
        let fits =
            |p: &&ToolPart| p.slot == TOOL_SLOTS[slot].0 && (p.tools.is_empty() || p.tools.iter().any(|t| t == kind));
        let mut all: Vec<_> = self.all.tool_parts.values().filter(fits).collect();
        all.sort_by_key(|p| p.number);
        all
    }

    fn tool_made<'a>(&'a self, kind: &'a str, make: Make) -> Option<Made<'a>> {
        let part = |slot: usize| self.tool_part(kind, slot, make[slot]);
        Some(Made { of: self, kind, parts: [part(0)?, part(1)?, part(2)?, part(3)?] })
    }

    /// The goods of this kind that are put together from parts.
    fn tool_goods(&self, kind: &str) -> Option<&str> {
        let is = |id: &&String| self.all.items.get(*id).and_then(|i| i.tool.as_ref()).is_some_and(|t| t.kind == kind);
        self.all.patterns.values().flat_map(|p| &p.goods).find(is).map(String::as_str)
    }

    fn own_tools<'a>(&'a self, kind: &str) -> impl Iterator<Item = &'a OwnTool> + use<'a> {
        let goods = self.tool_goods(kind).unwrap_or_default().to_owned();
        self.game.tools.iter().filter(move |t| t.item == goods)
    }

    /// Everything that a tool of this kind could ever get, or a rod hear: what is easy to get first.
    fn tool_gets(&self, kind: &str) -> Vec<&str> {
        let level = |id: &str| self.all.items.get(id).and_then(|i| i.by_tool.as_ref()).map_or(0, |t| t.level);
        let by = if kind == "rod" { "pick" } else { kind };
        let of_kind = |i: &&crate::catalogue::Item| i.by_tool.as_ref().is_some_and(|t| t.kind == by);
        let mut all: Vec<&str> = self.all.items.values().filter(of_kind).map(|i| i.id.as_str()).collect();
        let more = (0..2).flat_map(|slot| self.tool_parts(kind, slot));
        for item in more.flat_map(|p| if kind == "rod" { &p.hears.calls } else { &p.good_for }) {
            if !all.contains(&item.as_str()) {
                all.push(item);
            }
        }
        let stage =
            |id: &str| self.all.items.get(id).and_then(|i| self.all.stages.get(&i.stage)).map_or(0, |s| s.order);
        all.sort_by_key(|id| (level(id), stage(id)));
        all
    }

    /// What a head makes at once of goods that it gets: how many of them become how many others.
    fn turns_into(&self, from: &str, into: &str) -> Option<(f64, f64)> {
        let recipe = self.all.recipes.values().find(|r| {
            let of = |list: &[crate::Amount], item: &str| matches!(list, [one] if one.item == item);
            r.by_hand && r.region.is_none() && of(&r.inputs, from) && of(&r.outputs, into)
        })?;
        Some((recipe.inputs[0].amount, recipe.outputs[0].amount))
    }

    /// What a tool can do, each number beside that of another one.
    fn tool_does(&self, new: &Made, old: Option<&Made>) -> (Vec<Value>, Vec<Value>) {
        let rod = new.kind == "rod";
        let n = |of: &Made, item: &str| if rod { of.reach(item) } else { of.pace_at(item) };
        let gets = self.tool_gets(new.kind).into_iter().map(|item| {
            let now = n(new, item);
            let mut one = json!({"item": item, "n": now, "was": old.and_then(|o| n(o, item))});
            if let Some((found, every)) = new.finds(item).filter(|_| now.is_some()) {
                one["with"] = json!({"item": found, "every": every});
            }
            let into = &new.trick().into;
            if let Some((from, to)) = self.turns_into(item, into).filter(|_| !into.is_empty() && now.is_some()) {
                one["into"] = json!({"item": into, "from": from, "to": to});
            }
            one
        });
        let number = |id: &str, of: &dyn Fn(&Made) -> u32, less: bool| json!({"id": id, "n": of(new), "was": old.map(of), "less": less});
        let numbers = match rod {
            true => vec![number("time", &|m| m.time(), true), number("lasts", &|m| m.lasts(), false)],
            false => vec![
                number("pace", &|m| m.pace(), false),
                number("lasts", &|m| m.lasts(), false),
                number("luck", &|m| m.luck(), false),
                number("learns", &|m| m.all(|p| p.learn_pct), false),
            ],
        };
        (gets.collect(), numbers)
    }

    /// `{"ask": "tools", "tool": "axe", "make": [head, metal, haft, binding], "piece": tag}`: all tools with the one of
    /// each kind that is taken, and what would come of these parts. Without `make` those of the piece, or the plain ones.
    pub(crate) fn tools(&self, question: &Value) -> Value {
        let kind = KINDS.into_iter().find(|k| question["tool"] == *k).unwrap_or(KINDS[0]);
        let order = |stage: &str| self.all.stages.get(stage).map_or(0, |s| s.order);
        let now = order(&self.game.stage);
        let ids = |kind: &str, make: Make| self.tool_made(kind, make).map(|m| m.parts.map(|p| p.id.clone()));
        let mend = |t: &OwnTool| -> Vec<Value> {
            let one = |s: &crate::Stack| json!({"item": s.item, "need": s.amount, "have": self.game.carries(&s.item)});
            t.mend.iter().map(one).collect()
        };
        let shown = |t: &OwnTool, kind: &str| {
            json!({"tag": t.tag, "make": unpacked(t.parts), "parts": ids(kind, unpacked(t.parts)), "left": t.left, "full": t.full,
                "on": t.on, "fitted": t.fitted, "mend": mend(t)})
        };
        let kinds: Vec<Value> = KINDS
            .iter()
            .map(|kind| {
                let at_hand = self.own_tools(kind).max_by_key(|t| t.on);
                json!({"id": kind, "item": self.tool_goods(kind), "plain": ids(kind, [0; 4]),
                    "at_hand": at_hand.map(|t| shown(t, kind))})
            })
            .collect();
        let own: Vec<&OwnTool> = self.own_tools(kind).collect();
        let piece = question["piece"].as_u64().and_then(|tag| own.iter().find(|t| u64::from(t.tag) == tag && tag > 0));
        let asked: Option<Vec<u32>> =
            question["make"].as_array().map(|m| m.iter().filter_map(|n| Some(n.as_u64()? as u32)).collect());
        let make =
            asked.and_then(|m| Make::try_from(m).ok()).unwrap_or_else(|| piece.map_or([0; 4], |t| unpacked(t.parts)));
        let Some(new) = self.tool_made(kind, make) else { return json!({"error": "no such parts"}) };
        // Beside the piece that is changed, or else the one that is used now.
        let beside = piece.or_else(|| own.iter().find(|t| t.on)).map(|t| unpacked(t.parts));
        let old = beside.and_then(|m| self.tool_made(kind, m));
        let (gets, numbers) = self.tool_does(&new, old.as_ref());
        let was = piece.map(|t| unpacked(t.parts));
        let goods = self.tool_goods(kind).unwrap_or_default();
        let cost = match was {
            Some(was) => new.cost(|slot| was[slot] != make[slot]),
            // the plain one is what the factory makes, if there is one
            None if make == [0; 4] && self.game.carries(goods) > 0 => vec![(goods, 1)],
            None => new.cost(|_| true),
        };
        let short = cost.iter().any(|(item, n)| self.game.carries(item) < *n);
        let late = new.parts.iter().map(|p| &p.stage).filter(|s| order(s) > now).max_by_key(|s| order(s));
        let why = match () {
            () if was == Some(make) => "same",
            () if late.is_some() => "stage",
            () if short => "short",
            () if was.is_none() && own.len() >= MOST => "full",
            () => "",
        };
        let slots = TOOL_SLOTS.iter().enumerate().map(|(slot, (id, _))| {
            let parts = self.tool_parts(kind, slot).into_iter().map(|p| {
                // How much of its metal a head takes says the head.
                let (item, need) = match slot {
                    0 => (&new.parts[1].item, p.amount),
                    1 => (&p.item, new.parts[0].amount),
                    _ => (&p.item, p.amount),
                };
                json!({"number": p.number, "id": p.id, "stage": if order(&p.stage) > now { p.stage.as_str() } else { "" },
                    "item": item, "need": need, "have": self.game.carries(item)})
            });
            json!({"id": id, "parts": parts.collect::<Vec<_>>()})
        });
        let trick = new.trick();
        let stacks = cost.iter().map(|(item, n)| json!({"item": item, "need": n, "have": self.game.carries(item)}));
        json!({"tools": kinds, "tool": kind, "item": goods, "make": make, "base": packed(make), "piece": piece.map_or(0, |t| t.tag),
            "parts": new.parts.map(|p| &p.id), "own": own.iter().map(|t| shown(t, kind)).collect::<Vec<_>>(),
            "slots": slots.collect::<Vec<_>>(), "gets": gets, "numbers": numbers,
            "trick": {"does": trick.does, "pct": trick.pct, "to": trick.to_pct, "pieces": trick.pieces, "ring": trick.ring_pct},
            "cost": stacks.collect::<Vec<_>>(), "why": why, "stage": late,
            "forge": was.is_none_or(|w| w[..2] != make[..2]), "most": MOST})
    }
}

/// The wishes of the page in the made-up game.
impl Screens {
    pub(crate) fn tool_wish(&mut self, wish: &Value) -> Result<(), &'static str> {
        let tag = wish["piece"].as_u64().unwrap_or(0);
        let base = wish["base"].as_u64().unwrap_or(0) as u32;
        let item = match self.game.tools.iter().find(|t| u64::from(t.tag) == tag) {
            Some(own) => own.item.clone(),
            None if wish["do"] == "parts_make" => wish["item"].as_str().unwrap_or_default().to_owned(),
            None => return Err("no_such_thing"),
        };
        let kind = KINDS.into_iter().find(|k| self.tool_goods(k) == Some(&item)).ok_or("invalid")?;
        let mut tag = tag as u32;
        if wish["do"] != "parts_wear" {
            let piece = if wish["do"] == "parts_make" { 0 } else { tag };
            let answer = self.tools(&json!({"tool": kind, "make": unpacked(base), "piece": piece}));
            match answer["why"].as_str() {
                Some("") => {}
                Some("short") => return Err("not_enough_items"),
                _ => return Err("not_possible_here"),
            }
            let cost = answer["cost"].as_array().into_iter().flatten();
            let cost: Vec<_> =
                cost.map(|c| (c["item"].as_str().unwrap_or_default().to_owned(), c["need"].clone())).collect();
            for (item, need) in cost {
                self.take_from_bag(&item, need.as_u64().unwrap_or(0) as u32);
            }
            if piece == 0 {
                tag = self.game.tools.iter().map(|t| t.tag).max().unwrap_or(0) + 1;
                self.game.tools.push(OwnTool { tag, item: item.clone(), left: 400, full: 400, ..OwnTool::default() });
            }
        }
        let on = wish["do"] != "parts_wear" || wish["on"] == true;
        for t in self.game.tools.iter_mut().filter(|t| t.item == item) {
            if t.tag == tag && wish["do"] != "parts_wear" {
                t.parts = base;
            }
            t.on = on && t.tag == tag;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_are_packed_and_come_back() {
        for make in [[0; 4], [7, 15, 7, 7], [3, 9, 1, 0]] {
            assert_eq!(unpacked(packed(make)), make);
        }
    }
}
