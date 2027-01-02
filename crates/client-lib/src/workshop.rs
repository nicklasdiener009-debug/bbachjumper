//! The workshop for components, docs/plan/GEAR.md: what fits into the sockets of a piece, what would come of a choice,
//! and the wishes that make, change and put on pieces.

use ff_api::{CraftAct, GearAct, Piece, PlayerCommand};
use ff_client_core::{base_names, Client};
use ff_content::{
    is_of_the_piece, Act, Component, Content, ItemId, Pattern, Stats, Sum, Works, Worn, MOST_SOCKETS, PLACES, STATS,
    WHILES,
};
use serde_json::{json, Value};

fn name_of(content: &Content, item: ItemId) -> &str {
    content.item(item).map_or("", |i| i.id.as_str())
}

/// What a piece is made of, as the world has it too.
fn as_worn(content: &Content, item: ItemId, base: u32, works: Works) -> Worn {
    let mut names = base_names(content, item, base);
    if names.is_empty() {
        names.push(format!("base_{}", name_of(content, item)));
    }
    Worn { item, base: names, works }
}

fn works_of(parts: &[u16]) -> Works {
    let mut works = Works::default();
    works.parts.iter_mut().zip(parts).for_each(|(to, from)| *to = *from);
    works
}

fn numbers(value: &Value) -> Vec<u16> {
    let all = value.as_array().into_iter().flatten().take(MOST_SOCKETS);
    all.map(|n| n.as_u64().and_then(|n| u16::try_from(n).ok()).unwrap_or(0)).collect()
}

/// Traits and their strength, the strongest first.
fn traits(content: &Content, all: &[(u8, i32)]) -> Vec<Value> {
    let mut all: Vec<_> = all.iter().filter(|t| t.1 > 0).collect();
    all.sort_by_key(|(_, n)| -n);
    let name = |t: u8| content.gear.traits.get(usize::from(t)).map_or("", |t| t.id.as_str());
    all.into_iter().map(|(t, n)| json!([name(*t), n])).collect()
}

/// Whether so many percent of this number are good news.
fn good(content: &Content, stat: &str, n: i32) -> bool {
    i64::from(n) * content.balance.get(&format!("works_point_{stat}")).copied().unwrap_or(0) > 0
}

fn acts(content: &Content, all: impl Iterator<Item = Act>) -> Vec<Value> {
    let one = |a: Act| {
        let good = content.balance.get(&format!("works_point_act_{}", a.does.id())).is_none_or(|p| *p > 0);
        json!({"when": a.when.id(), "does": a.does.id(), "amount": a.amount, "seconds": a.seconds,
               "rest": a.rest_s, "good": good})
    };
    all.map(one).collect()
}

fn whiles(content: &Content, all: &[(ff_content::While, ff_content::Stat, i32)]) -> Vec<Value> {
    let one = |(when, stat, n): &(ff_content::While, ff_content::Stat, i32)| {
        let when = WHILES[*when as usize].1;
        json!({"while": when, "stat": stat.id(), "n": n, "good": good(content, stat.id(), *n)})
    };
    all.iter().map(one).collect()
}

fn goods(content: &Content, client: &Client, cost: &[(ItemId, u32)]) -> Vec<Value> {
    let bag = client.bag();
    let one = |(item, n): &(ItemId, u32)| json!({"item": name_of(content, *item), "need": n, "have": bag.get(item).copied().unwrap_or(0)});
    cost.iter().map(one).collect()
}

/// Why this player can't fit it yet: "skill" or "stage", or "".
fn locked(client: &Client, part: &Component) -> &'static str {
    let content = client.content();
    let order = |stage| content.stage(stage).map_or(1, |s| s.order);
    if order(part.stage) > order(client.progress().stage) {
        "stage"
    } else if part.skill.is_some_and(|a| !client.has_ability(a)) {
        "skill"
    } else {
        ""
    }
}

fn choice(client: &Client, part: &Component) -> Value {
    let content = client.content();
    let own: Vec<(u8, i32)> = part.gives.traits.clone();
    let stats = STATS.iter().filter(|(s, _)| part.gives.stats[*s as usize] != 0).map(|(s, id)| {
        let n = part.gives.stats[*s as usize];
        json!({"stat": id, "n": n, "good": good(content, id, n)})
    });
    json!({"number": part.number, "name": part.id, "traits": traits(content, &own),
           "stats": stats.collect::<Vec<_>>(), "acts": acts(content, part.gives.acts.iter().copied()),
           "whiles": whiles(content, &part.gives.whiles), "cost": goods(content, client, &part.cost),
           "skill": part.skill.and_then(|a| ff_content::Ability::ALL.iter().find(|(_, b)| *b == a)).map(|(n, _)| *n),
           "locked": locked(client, part)})
}

/// Everything that is on, with `new` in the place of its pattern. The number of `new` among them.
fn put_on(client: &Client, place: Option<u8>, new: Option<Worn>) -> (Vec<Worn>, usize) {
    let content = client.content();
    let (pieces, kit) = client.own_gear();
    let tagged = |tag: u16| pieces.iter().find(|p| p.works.tag == tag);
    let mut all: Vec<Worn> = kit
        .on
        .iter()
        .filter(|(at, _)| Some(*at) != place)
        .filter_map(|(_, tag)| tagged(*tag))
        .map(|p| as_worn(content, p.item, p.parts, p.works))
        .collect();
    let at = all.len();
    all.extend(new);
    (all, at)
}

/// What is on at this place now.
fn on_at(client: &Client, place: Option<u8>) -> Option<Piece> {
    let (pieces, kit) = client.own_gear();
    let tag = kit.on.iter().find(|(at, _)| Some(*at) == place)?.1;
    pieces.iter().find(|p| p.works.tag == tag).copied()
}

/// The numbers that a piece has its part in: those of all that is on, and those that are only about itself.
fn felt(sum: &Sum, at: Option<usize>) -> Stats {
    let mut all = sum.stats;
    if let Some(own) = at.and_then(|at| sum.each.get(at)) {
        for (stat, _) in STATS.iter().filter(|(s, _)| is_of_the_piece(*s)) {
            all[*stat as usize] = own[*stat as usize];
        }
    }
    all
}

/// What would come of these parts: traits, reactions, acts and numbers, beside what is on there now.
fn outcome(client: &Client, pattern: &Pattern, new: Worn) -> Value {
    let content = client.content();
    let place = pattern.place;
    let alone = content.sum(std::slice::from_ref(&new), 0);
    let (all, at) = put_on(client, place, Some(new));
    let sum = content.sum(&all, 0);
    let worn = on_at(client, place).map(|p| as_worn(content, p.item, p.parts, p.works));
    let (old, old_at) = put_on(client, place, worn.clone());
    let before = felt(&content.sum(&old, 0), worn.is_some().then_some(old_at));
    let now = felt(&sum, Some(at));
    let stats = STATS.iter().filter_map(|(stat, id)| {
        let (n, was) = (now[*stat as usize], before[*stat as usize]);
        let points = content.balance.get(&format!("works_point_{id}")).copied().unwrap_or(0);
        (n != 0 || was != 0).then(|| {
            json!({"stat": id, "n": n, "was": was, "good": i64::from(n) * points > 0,
                   "better": (i64::from(n) - i64::from(was)) * points})
        })
    });
    let team = &client.own_gear().1.found;
    let reaction = |number: u16, worn: bool| {
        let r = content.gear.reaction(number)?;
        let known = team.binary_search(&number).is_ok();
        Some(json!({"name": if known { r.id.as_str() } else { "" }, "worn": worn}))
    };
    let own = alone.reactions.iter().filter(|(_, of)| of.is_some()).filter_map(|(n, _)| reaction(*n, false));
    let sets = sum.reactions.iter().filter(|(_, of)| of.is_none()).filter_map(|(n, _)| reaction(*n, true));
    let mine: Vec<(u8, i32)> = alone.traits.iter().enumerate().map(|(t, n)| (t as u8, *n)).collect();
    let mine_acts = sum.acts.iter().filter(|(of, _)| of.is_none_or(|of| of == at)).map(|(_, a)| *a);
    json!({"traits": traits(content, &mine), "reactions": own.chain(sets).collect::<Vec<_>>(),
           "acts": acts(content, mine_acts), "stats": stats.collect::<Vec<_>>(),
           "lacks": lacks(client, &alone)})
}

/// For whoever reads the grain: the traits that a single strength more of would set off something.
fn lacks(client: &Client, alone: &Sum) -> Vec<Value> {
    if !client.has_ability(ff_content::Ability::ReadTraits) {
        return vec![];
    }
    let content = client.content();
    let mut found: Vec<u8> = vec![];
    for r in content.gear.reactions.iter().filter(|r| !r.worn) {
        let has = |t: u8| alone.traits.get(usize::from(t)).copied().unwrap_or(0);
        let short: Vec<(u8, i32)> = r.needs.iter().map(|(t, n)| (*t, n - has(*t))).filter(|(_, n)| *n > 0).collect();
        if let [(t, 1)] = short[..] {
            if r.without.iter().all(|t| has(*t) == 0) && !found.contains(&t) {
                found.push(t);
            }
        }
    }
    found.iter().map(|t| json!(content.gear.traits.get(usize::from(*t)).map_or("", |t| t.id.as_str()))).collect()
}

/// `{"ask": "parts", "item": <goods>, "base": <first parts>, "parts": [numbers], "piece": <tag or 0>}`. With a piece,
/// its goods and first parts are taken and only what changes is paid.
pub fn answer(client: &Client, question: &Value) -> Value {
    let content = client.content();
    let (pieces, kit) = client.own_gear();
    let tag = question["piece"].as_u64().unwrap_or(0);
    let piece = pieces.iter().find(|p| tag > 0 && u64::from(p.works.tag) == tag);
    let item = piece.map(|p| p.item).or_else(|| content.find_item(question["item"].as_str()?));
    let Some((item, pattern)) = item.and_then(|i| Some((i, content.gear.pattern(i)?))) else { return Value::Null };
    let base = piece.map_or_else(|| question["base"].as_u64().unwrap_or(0) as u32, |p| p.parts);
    let parts = numbers(&question["parts"]);
    let works = works_of(&parts);
    let sockets: Vec<Value> = pattern
        .sockets
        .iter()
        .enumerate()
        // flaws come from the work; there is no decoration to choose
        .filter(|(_, s)| !["flaw"].contains(&s.takes.as_str()))
        .map(|(n, socket)| {
            let choices = content.gear.components.iter().filter(|c| c.suits(pattern, socket));
            let open = socket.skill.is_none_or(|a| client.has_ability(a));
            json!({"at": n, "id": socket.id, "locked": if open { "" } else { "skill" },
                   "choices": choices.map(|c| choice(client, c)).collect::<Vec<_>>()})
        })
        .collect();
    // what is made new is paid whole, what is changed only for what is new in it
    let mut cost: Vec<(ItemId, u32)> = vec![];
    let mut add = |item: ItemId, n: u32| match cost.iter_mut().find(|(i, _)| *i == item) {
        Some((_, all)) => *all += n,
        None => cost.push((item, n)),
    };
    for (n, number) in works.parts.iter().enumerate() {
        if piece.is_none_or(|p| p.works.parts[n] != *number) {
            content.gear.component(*number).iter().flat_map(|c| &c.cost).for_each(|(i, n)| add(*i, *n));
        }
    }
    if piece.is_none() {
        let first = client.first_cost(item, base);
        first.into_iter().for_each(|(i, n)| add(i, n));
    }
    let short = cost.iter().any(|(i, n)| client.bag().get(i).copied().unwrap_or(0) < *n);
    let own = pieces.iter().filter(|p| p.item == item && p.works.tag > 0).map(|p| {
        let on = kit.on.iter().any(|(_, tag)| *tag == p.works.tag);
        json!({"tag": p.works.tag, "on": on, "left": p.left, "parts": p.works.parts})
    });
    let worn = as_worn(content, item, base, works);
    json!({"item": name_of(content, item), "place": pattern.place.map(|p| PLACES[usize::from(p)]),
           "sockets": sockets, "cost": goods(content, client, &cost), "short": short,
           "own": own.collect::<Vec<_>>(), "recast": client.has_ability(ff_content::Ability::Recast),
           "out": outcome(client, pattern, worn)})
}

/// The places of armour beyond head, body and limbs, as the gear screen takes them beside `armory`: one entry for
/// each place (`sets`, from 4) and make, with the own pieces of it.
pub fn further(client: &Client) -> Vec<Value> {
    let content = client.content();
    let one = |f: ff_client_core::Further| {
        // the one that is on, else the most worn one, which is put on next
        let on = f.own.iter().find(|p| Some(p.works.tag) == f.on);
        let used = on.or_else(|| f.own.iter().min_by_key(|p| p.left));
        let list = f.own.iter().map(|p| json!({"tag": p.works.tag, "parts": p.parts, "left": p.left}));
        let bag = client.bag().get(&f.item).copied().unwrap_or(0);
        json!({"sets": f.part + 1, "choice": f.make, "item": name_of(content, f.item), "bag": bag, "own": f.own.len(),
               "mark": 0, "left": used.map_or(0, |p| p.left), "tag": used.map_or(0, |p| p.works.tag),
               "parts": used.map_or(0, |p| p.parts), "on": on.is_some(), "pieces": list.collect::<Vec<_>>()})
    };
    client.further_gear().into_iter().map(one).collect()
}

/// The second weapon and the own weapons that can be it: `{"on": <tag or 0>, "own": [..]}`.
pub fn second(client: &Client) -> Value {
    let (on, own) = client.second_gear();
    let own =
        own.iter().map(|w| json!({"tag": w.tag, "weapon": w.weapon, "parts": w.parts, "left": w.left, "full": w.full}));
    json!({"on": on, "own": own.collect::<Vec<_>>()})
}

/// The wishes of the workshop. None: it is another screen's wish.
pub fn command(client: &Client, wish: &Value) -> Option<Result<PlayerCommand, &'static str>> {
    let number = |key: &str| wish[key].as_u64().unwrap_or(0);
    let act = |act: CraftAct| Ok(PlayerCommand::Gear { act: GearAct::Craft { act } });
    Some(match wish["do"].as_str()? {
        "parts_make" => (|| {
            let item = client.content().find_item(wish["item"].as_str().unwrap_or_default()).ok_or("invalid")?;
            let work = serde_json::from_value(wish["work"].clone()).map_err(|_| "invalid")?;
            let mut parts = numbers(&wish["parts"]);
            while parts.last() == Some(&0) {
                parts.pop();
            }
            act(CraftAct::Make { item, base: number("base") as u32, parts, work })
        })(),
        "parts_refit" => serde_json::from_value(wish["work"].clone())
            .map_err(|_| "invalid")
            .and_then(|work| act(CraftAct::Refit { piece: number("piece") as u16, base: number("base") as u32, work })),
        "parts_don" => {
            let item = client.content().find_item(wish["item"].as_str().unwrap_or_default()).ok_or("invalid");
            item.and_then(|item| act(CraftAct::Don { item }))
        }
        "parts_wear" => act(CraftAct::Wear { piece: number("piece") as u16, on: wish["on"] == true }),
        "parts_second" => act(CraftAct::Second { piece: number("piece") as u16, on: wish["on"] == true }),
        "parts_change" => act(CraftAct::Change {}),
        "parts_swap" => {
            let (piece, socket) = (number("piece") as u16, number("socket") as u8);
            act(CraftAct::Swap { piece, socket, part: number("part") as u16 })
        }
        _ => return None,
    })
}
