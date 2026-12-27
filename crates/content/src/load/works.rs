//! Reads what gear can be put together from: traits, patterns, components, reactions and habits.

use super::{raw, Entry, Names};
use crate::*;
use std::collections::{BTreeMap, BTreeSet};

type Entries = Vec<(String, Entry)>;
type Traits = BTreeMap<String, u8>;

/// Nothing is stronger, so that sums stay small.
const STRONGEST: i32 = 9;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSocket {
    id: String,
    /// The same as `id` unless it is said.
    takes: Option<String>,
    skill: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAct {
    when: String,
    does: String,
    amount: u32,
    #[serde(default)]
    seconds: u32,
    #[serde(default)]
    rest_s: u32,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWhile {
    #[serde(rename = "while")]
    when: String,
    stats: BTreeMap<String, i32>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLevel {
    at: u16,
    #[serde(default)]
    traits: BTreeMap<String, i32>,
    #[serde(default)]
    stats: BTreeMap<String, i32>,
    #[serde(default)]
    acts: Vec<RawAct>,
    #[serde(default)]
    whiles: Vec<RawWhile>,
}

fn known<T>(at: &str, what: &str, id: &str, found: Option<T>) -> Result<T, String> {
    found.ok_or(format!("{at}: {id} is no {what}"))
}

fn ability(at: &str, id: Option<String>) -> Result<Option<Ability>, String> {
    let find = |id: String| known(at, "ability", &id, Ability::ALL.iter().find(|(n, _)| *n == id).map(|(_, a)| *a));
    id.map(find).transpose()
}

fn strengths(at: &str, traits: &Traits, list: BTreeMap<String, i32>) -> Result<Vec<(u8, i32)>, String> {
    let one = |(id, n): (String, i32)| {
        if !(1..=STRONGEST).contains(&n) {
            return Err(format!("{at}: {id} must be from 1 to {STRONGEST}"));
        }
        Ok((*known(at, "trait", &id, traits.get(&id))?, n))
    };
    list.into_iter().map(one).collect()
}

fn percent(at: &str, id: &str, n: i32) -> Result<(Stat, i32), String> {
    if n == 0 || !(-60..=60).contains(&n) {
        return Err(format!("{at}: {id} must be from -60 to 60 and not 0"));
    }
    Ok((known(at, "stat", id, Stat::from_id(id))?, n))
}

fn acts(at: &str, list: Vec<RawAct>) -> Result<Vec<Act>, String> {
    let one = |a: RawAct| {
        if !(1..=1000).contains(&a.amount) || a.seconds > 600 || a.rest_s > 3600 {
            return Err(format!("{at}: an act is out of range"));
        }
        Ok(Act {
            when: known(at, "moment", &a.when, When::from_id(&a.when))?,
            does: known(at, "act", &a.does, Does::from_id(&a.does))?,
            amount: a.amount,
            seconds: a.seconds,
            rest_s: a.rest_s,
        })
    };
    list.into_iter().map(one).collect()
}

fn gives(at: &str, traits: &Traits, raw: RawLevel) -> Result<Gives, String> {
    let mut new = Gives { traits: strengths(at, traits, raw.traits)?, acts: acts(at, raw.acts)?, ..Gives::default() };
    for (id, n) in raw.stats {
        let (stat, n) = percent(at, &id, n)?;
        new.stats[stat as usize] = n;
    }
    for w in raw.whiles {
        let so = known(at, "situation", &w.when, While::from_id(&w.when))?;
        for (id, n) in w.stats {
            let (stat, n) = percent(at, &id, n)?;
            new.whiles.push((so, stat, n));
        }
    }
    Ok(new)
}

fn gives_of(e: &mut Entry, traits: &Traits) -> Result<Gives, String> {
    let raw = RawLevel {
        at: 0,
        traits: e.or("traits")?,
        stats: e.or("stats")?,
        acts: e.or("acts")?,
        whiles: e.or("whiles")?,
    };
    gives(&e.at, traits, raw)
}

fn numbered<T>(kind: &str, mut list: Vec<T>, number: fn(&T) -> u16) -> Result<Vec<T>, String> {
    list.sort_by_key(number);
    match list.windows(2).find(|w| number(&w[0]) == number(&w[1])) {
        Some(w) => Err(format!("{kind}: the number {} is there twice", number(&w[0]))),
        None => Ok(list),
    }
}

/// Everything about gear, in the order of `KINDS`: traits, patterns, components, reactions, habits.
pub(super) fn read(
    n: &Names,
    [traits, patterns, components, reactions, habits]: [Entries; 5],
) -> Result<GearRules, String> {
    let names: Traits = traits.iter().enumerate().map(|(i, (id, _))| (id.clone(), i as u8)).collect();
    if traits.len() > 200 {
        return Err("too many traits".into());
    }
    let mut rules = GearRules::default();
    for (id, mut e) in traits {
        let against: Option<String> = e.maybe("against")?;
        let against = against.map(|a| known(&e.at, "trait", &a, names.get(&a)).copied()).transpose()?;
        e.skip(&["name", "description"]);
        e.done()?;
        rules.traits.push(Trait { id, against });
    }
    for (i, t) in rules.traits.iter().enumerate() {
        if t.against.is_some_and(|a| rules.traits[usize::from(a)].against != Some(i as u8) || usize::from(a) == i) {
            return Err(format!("traits/{}: its opposite must name it too", t.id));
        }
    }

    let mut goods = BTreeSet::new();
    for (id, mut e) in patterns {
        let place: Option<String> = e.maybe("place")?;
        let place = place.map(|p| known(&e.at, "place", &p, PLACES.iter().position(|q| *q == p))).transpose()?;
        let sockets: Vec<RawSocket> = e.need("sockets")?;
        let at = e.at.clone();
        let sockets = sockets.into_iter().map(|s| {
            let skill = ability(&at, s.skill)?;
            Ok(Socket { takes: s.takes.unwrap_or_else(|| s.id.clone()), id: s.id, skill })
        });
        let new = Pattern {
            id,
            goods: n.all(&at, "items", e.need("goods")?, ItemId)?,
            place: place.map(|p| p as u8),
            plates: e.or("plates")?,
            sockets: sockets.collect::<Result<_, String>>()?,
        };
        let twice = (1..new.sockets.len()).any(|i| new.sockets[..i].iter().any(|s| s.id == new.sockets[i].id));
        if new.sockets.len() > MOST_SOCKETS || twice || new.plates > MOST_PLATES {
            return e.wrong("has too many sockets or plates, or two sockets of one name");
        }
        if !new.goods.iter().all(|i| goods.insert(*i)) {
            return e.wrong("goods that another pattern has already");
        }
        e.skip(&["name", "description"]);
        e.done()?;
        rules.patterns.push(new);
    }

    for (id, mut e) in components {
        let at = e.at.clone();
        let new = Component {
            number: e.need("number")?,
            id,
            socket: e.need("socket")?,
            fits: e.or("fits")?,
            stage: StageId(n.find(&at, "stages", &e.need::<String>("stage")?)?),
            skill: ability(&at, e.maybe("skill")?)?,
            cost: n.amounts(&at, e.maybe::<Vec<raw::Amount>>("cost")?.unwrap_or_default())?,
            gives: gives_of(&mut e, &names)?,
        };
        let known = |fit: &String| rules.patterns.iter().any(|p| p.id == *fit);
        if new.number == 0 || !new.fits.iter().all(known) {
            return e.wrong("has no number, or fits a pattern that there is not");
        }
        if new.socket != "base" && !rules.patterns.iter().any(|p| p.sockets.iter().any(|s| new.suits(p, s))) {
            return e.wrong("fits nowhere");
        }
        e.skip(&["name", "description", "look"]);
        e.done()?;
        rules.components.push(new);
    }
    rules.components = numbered("components", rules.components, |c| c.number)?;

    for (id, mut e) in reactions {
        let scope: String = e.need("scope")?;
        if scope != "piece" && scope != "worn" {
            return e.wrong("scope is piece or worn");
        }
        let at = e.at.clone();
        let without: Vec<String> = e.or("without")?;
        let without = without.iter().map(|t| known(&at, "trait", t, names.get(t)).copied());
        let new = Reaction {
            number: e.need("number")?,
            id,
            worn: scope == "worn",
            needs: strengths(&at, &names, e.need("needs")?)?,
            without: without.collect::<Result<_, _>>()?,
            eats: strengths(&at, &names, e.or("eats")?)?,
            gives: gives_of(&mut e, &names)?,
        };
        if new.number == 0 || new.needs.is_empty() {
            return e.wrong("has no number or needs nothing");
        }
        if new.worn && STATS.iter().any(|(s, _)| new.gives.stats[*s as usize] != 0 && is_of_the_piece(*s)) {
            return e.wrong("all pieces together can't change what is about one piece");
        }
        e.skip(&["name", "description"]);
        e.done()?;
        rules.reactions.push(new);
    }
    rules.reactions = numbered("reactions", rules.reactions, |r| r.number)?;

    for (id, mut e) in habits {
        let habit = known(&e.at, "habit", &id, Habit::from_id(&id))?;
        let levels: Vec<RawLevel> = e.need("levels")?;
        let level = |l: RawLevel| Ok(Level { at: l.at, gives: gives(&e.at, &names, l)? });
        let levels = levels.into_iter().map(level).collect::<Result<Vec<_>, String>>()?;
        if levels.is_empty() || levels[0].at == 0 || levels.windows(2).any(|w| w[0].at >= w[1].at) {
            return e.wrong("levels must rise");
        }
        e.skip(&["name", "description"]);
        e.done()?;
        rules.habits.insert(habit, levels);
    }
    Ok(rules)
}

/// Every strength costs something: whatever gives also takes, and all together lies within the budget. Only traits
/// are free, for what comes of them pays in its reaction.
pub(super) fn fair(content: &Content) -> Result<(), String> {
    let budget = |id: &str| content.balance.get(id).copied().unwrap_or(0);
    let (usual, flaw) = (budget("works_budget"), budget("works_budget_flaw"));
    let one = |at: String, gives: &Gives, flawed: bool| {
        let (good, bad) = content.gives_and_takes(gives);
        let worth = content.worth_of(gives);
        let range = if flawed { -flaw..=0 } else { -usual..=usual };
        if (good != bad && !flawed) || !range.contains(&worth) {
            return Err(format!(
                "{at}: must give and take, worth {} to {} points in all; it is {worth}",
                range.start(),
                range.end()
            ));
        }
        Ok(())
    };
    let rules = &content.gear;
    for c in &rules.components {
        one(format!("components/{}", c.id), &c.gives, c.socket == "flaw")?;
    }
    for r in &rules.reactions {
        one(format!("reactions/{}", r.id), &r.gives, false)?;
    }
    for (habit, levels) in &rules.habits {
        levels.iter().try_for_each(|l| one(format!("habits/{} from {}", habit.id(), l.at), &l.gives, false))?;
    }
    Ok(())
}
