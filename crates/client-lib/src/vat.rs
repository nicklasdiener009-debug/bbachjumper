//! What the screen of a Blending Vat shows and what it sends. docs/plan/GEAR.md, package D.

use ff_api::{BrewAct, EntityId, GearAct, Mix, PlayerCommand};
use ff_client_core::Client;
use ff_content::{Content, Works, Worn};
use serde_json::{json, Value};

/// The names of the components of a mix, one for each socket, "" for an empty one.
fn names(content: &Content, mix: &Mix) -> Vec<String> {
    let name = |n: &u16| content.gear.component(*n).map_or(String::new(), |c| c.id.clone());
    mix.parts.iter().map(name).collect()
}

fn works(parts: &[u16]) -> Works {
    let mut new = Works::default();
    new.parts.iter_mut().zip(parts).for_each(|(to, from)| *to = *from);
    new
}

/// `draft` is what the player is putting together, a component number for each socket.
pub fn answer(client: &Client, here: EntityId, draft: &Value) -> Value {
    let content = client.content();
    let Some(flask) = content.find_item("flask").filter(|_| client.is_vat(here)) else { return Value::Null };
    let Some(pattern) = content.gear.pattern(flask) else { return Value::Null };
    let sockets: Vec<Value> = pattern
        .sockets
        .iter()
        .map(|s| {
            let fit = content.gear.components.iter().filter(|c| c.suits(pattern, s));
            let choices: Vec<Value> = fit.map(|c| json!({"number": c.number, "id": c.id})).collect();
            let needed = ["brew", "fuse", "vessel"].contains(&s.takes.as_str());
            json!({"socket": s.id, "needed": needed, "choices": choices})
        })
        .collect();
    let parts: Vec<u16> = draft.as_array().into_iter().flatten().map(|n| n.as_u64().unwrap_or(0) as u16).collect();
    let sum = content.sum(&[Worn { item: flask, base: vec![], works: works(&parts) }], 0);
    let reactions: Vec<&str> =
        sum.reactions.iter().filter_map(|(n, _)| content.gear.reaction(*n)).map(|r| r.id.as_str()).collect();
    let mut cost = vec![(flask, 1)];
    for c in parts.iter().filter_map(|n| content.gear.component(*n)) {
        for (item, n) in &c.cost {
            match cost.iter_mut().find(|(i, _)| i == item) {
                Some((_, all)) => *all += n,
                None => cost.push((*item, *n)),
            }
        }
    }
    let item = |i| content.item(i).map_or("", |i| i.id.as_str());
    let cost: Vec<Value> = cost.into_iter().map(|(i, n)| json!({"item": item(i), "n": n})).collect();
    let book: Vec<Value> = client
        .recipes()
        .iter()
        .map(|(page, (name, mix))| json!({"page": page, "name": name, "parts": names(content, mix)}))
        .collect();
    let chosen = client.flask().map(|p| p.works.tag);
    let flasks: Vec<Value> = client
        .flasks()
        .map(|p| {
            let parts = names(content, &Mix { parts: p.works.parts.to_vec() });
            json!({"tag": p.works.tag, "left": p.left, "parts": parts, "chosen": chosen == Some(p.works.tag)})
        })
        .collect();
    let vat = client.vat(here);
    let most = content.balance.get("brew_flask_most").copied().unwrap_or(12);
    json!({"sockets": sockets, "reactions": reactions, "cost": cost, "book": book, "flasks": flasks,
           "page": vat.and_then(|v| v.page), "made": vat.map_or(0, |v| v.made), "most": most})
}

/// The command that a wish of the screen is, if it is one of its own.
pub fn command(client: &Client, wish: &Value) -> Option<PlayerCommand> {
    let entity = || wish["entity"].as_u64().and_then(|n| u32::try_from(n).ok()).map(EntityId);
    let page = || wish["page"].as_u64().and_then(|n| u8::try_from(n).ok());
    let act = match wish["do"].as_str()? {
        "brew_write" => {
            let list = wish["parts"].as_array()?.iter().map(|n| u16::try_from(n.as_u64()?).ok());
            let mut parts: Vec<u16> = list.collect::<Option<_>>()?;
            while parts.last() == Some(&0) {
                parts.pop();
            }
            // the first page that is free
            let used = |p: &u8| client.recipes().iter().any(|(q, _)| q == p);
            let page = (0..ff_api::MOST_RECIPES).find(|p| !used(p)).unwrap_or(ff_api::MOST_RECIPES);
            BrewAct::Write { page, name: wish["name"].as_str()?.to_owned(), mix: Some(Mix { parts }) }
        }
        "brew_tear" => BrewAct::Write { page: page()?, name: String::new(), mix: None },
        "brew_set" => BrewAct::Set { vat: entity()?, page: page() },
        "brew_fill" => BrewAct::Fill { vat: entity()?, amount: u16::try_from(wish["amount"].as_u64()?).ok()? },
        _ => return None,
    };
    Some(PlayerCommand::Gear { act: GearAct::Brew { act } })
}
