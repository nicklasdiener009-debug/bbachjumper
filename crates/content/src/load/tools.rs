//! Reads what tools can be put together from.

use super::{tool_kind, Entry, Names};
use crate::*;
use std::collections::BTreeMap;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHears {
    level: u8,
    reach_pct: u32,
    calls: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(tag = "does", rename_all = "snake_case", deny_unknown_fields)]
enum RawTrick {
    Makes { into: String },
    Crown { pct: u32 },
    Notch { pct: u32 },
    Deeper { levels: u8, pace_pct: u32 },
    Twice { upto: u8 },
    Finds { every: u32, what: BTreeMap<String, String> },
    Swing { to_pct: u32, pieces: u32 },
    Needle { reach_pct: u32 },
    Fine { ring_pct: u32, time_pct: u32 },
}

impl RawTrick {
    fn read(self, n: &Names, at: &str) -> Result<(Trick, bool), String> {
        let item = |id: &str| n.find(at, "items", id).map(ItemId);
        let pct = |n: &u32| (10..=400).contains(n);
        Ok(match self {
            Self::Makes { into } => (Trick::Makes { into: item(&into)? }, true),
            Self::Crown { pct } => (Trick::Crown { pct }, (1..=200).contains(&pct)),
            Self::Notch { pct } => (Trick::Notch { pct }, (10..100).contains(&pct)),
            Self::Deeper { levels, pace_pct } => {
                (Trick::Deeper { levels, pace_pct }, (1..=3).contains(&levels) && pct(&pace_pct))
            }
            Self::Twice { upto } => (Trick::Twice { upto }, upto > 0),
            Self::Finds { every, what } => {
                let what = what.iter().map(|(of, found)| Ok((item(of)?, item(found)?)));
                let what = what.collect::<Result<Vec<_>, String>>()?;
                let good = (2..=1000).contains(&every) && !what.is_empty();
                (Trick::Finds { every, what }, good)
            }
            Self::Swing { to_pct, pieces } => {
                (Trick::Swing { to_pct, pieces }, (101..=400).contains(&to_pct) && (1..=100).contains(&pieces))
            }
            Self::Needle { reach_pct } => (Trick::Needle { reach_pct }, pct(&reach_pct)),
            Self::Fine { ring_pct, time_pct } => {
                (Trick::Fine { ring_pct, time_pct }, (10..=100).contains(&ring_pct) && pct(&time_pct))
            }
        })
    }
}

pub(super) fn read(n: &Names, entries: Vec<(String, Entry)>) -> Result<Vec<ToolPart>, String> {
    let mut all: Vec<ToolPart> = vec![];
    for (id, mut e) in entries {
        let at = e.at.clone();
        let slot: String = e.need("part")?;
        let Some((slot, _)) = ToolSlot::ALL.into_iter().find(|(_, name)| *name == slot) else {
            return e.wrong(&format!("part {slot}"));
        };
        let tools: Vec<String> = e.or("tools")?;
        let tools = tools.iter().map(|kind| tool_kind(&e, kind)).collect::<Result<Vec<_>, _>>()?;
        let item: Option<String> = e.maybe("item")?;
        let hears: Option<RawHears> = e.maybe("hears")?;
        let hears = hears.map(|h| {
            let calls = n.all(&at, "items", h.calls, ItemId)?;
            Ok::<_, String>(Hears { level: h.level, reach_pct: h.reach_pct, calls })
        });
        let trick = e.maybe::<RawTrick>("trick")?.map(|t| t.read(n, &at)).transpose()?;
        let (trick, good) = trick.unwrap_or((Trick::Plain, true));
        if !good {
            return e.wrong("trick is out of range");
        }
        let mut pct = |field: &str| -> Result<u32, String> {
            let n = e.maybe::<u32>(field)?.unwrap_or(100);
            if (10..=400).contains(&n) {
                Ok(n)
            } else {
                e.wrong(&format!("{field} is from 10 to 400"))
            }
        };
        let (pace_pct, wear_pct) = (pct("pace_pct")?, pct("wear_pct")?);
        let (luck_pct, learn_pct) = (pct("luck_pct")?, pct("learn_pct")?);
        let new = ToolPart {
            id,
            slot,
            number: e.need("number")?,
            stage: StageId(n.find(&at, "stages", &e.need::<String>("stage")?)?),
            tools,
            item: item.map(|i| n.find(&at, "items", &i).map(ItemId)).transpose()?,
            amount: e.or("amount")?,
            pace_pct,
            wear_pct,
            luck_pct,
            learn_pct,
            level: e.or("level")?,
            hears: hears.transpose()?,
            goods: n.all(&at, "items", e.or("good_for")?, ItemId)?,
            trick,
            base: e.maybe("base")?,
        };
        let head = slot == ToolSlot::Head;
        let whole = match slot {
            ToolSlot::Head => new.tools.len() == 1 && new.item.is_none() && new.amount > 0,
            ToolSlot::Metal => new.item.is_some() && new.level > 0 && new.amount == 0,
            _ => new.item.is_some() == (new.amount > 0),
        };
        if !whole
            || !ToolMake::has_room(slot, new.number)
            || (!head && (new.trick != Trick::Plain || !new.goods.is_empty()))
        {
            return e
                .wrong("isn't whole: a head is of one tool and takes an amount, a metal is of goods and has a level");
        }
        let same = |p: &&ToolPart| {
            p.slot == slot
                && p.number == new.number
                && (p.tools.is_empty() || p.tools.iter().any(|k| new.fits(*k)) || new.tools.is_empty())
        };
        if let Some(other) = all.iter().find(same) {
            return e.wrong(&format!("has the number of {}", other.id));
        }
        e.skip(&["name", "description"]);
        e.done()?;
        all.push(new);
    }
    all.sort_by_key(|p| (p.slot, p.tools.first().map(|k| *k as u8), p.number));
    Ok(all)
}

/// Everything that is a tool from parts has its plain ones, and every part takes something that can be carried.
pub(super) fn whole(content: &Content) -> Result<(), String> {
    for (n, item) in content.items.iter().enumerate() {
        let id = ItemId(n as u16);
        let Some(tool) = item.tool.filter(|_| content.gear.pattern(id).is_some()) else { continue };
        if content.tool_goods(tool.kind) != Some(id) {
            return Err(format!("items/{}: there are parts for another tool of its kind already", item.id));
        }
        if content.tool_parts.is_empty() {
            continue; // from before there were parts
        }
        if content.made(id, 0).is_none() {
            return Err(format!("items/{}: has no plain parts, those with the number 0", item.id));
        }
    }
    for p in &content.tool_parts {
        let good = p.base.as_ref().is_none_or(|b| content.gear.component_named(b).is_some());
        if !good {
            return Err(format!("tool_parts/{}: there is no component of its base", p.id));
        }
        if p.item.is_some_and(|i| content.item(i).is_none_or(|i| i.form != Form::Solid)) {
            return Err(format!("tool_parts/{}: is made of something solid", p.id));
        }
    }
    Ok(())
}
