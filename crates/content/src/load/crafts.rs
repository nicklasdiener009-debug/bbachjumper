//! Reads the guilds with their master works, the lines in which machines are refined, and what halls give.

use super::{some_knack, Entry, Json, Names};
use crate::*;

type Entries = Vec<(String, Entry)>;
type Price<'a> = &'a dyn Fn(&mut Entry, &str) -> Result<Amounts, String>;

/// What a field names, in rising order.
fn named<T>(names: &Names, e: &mut Entry, field: &str, kind: &str, make: fn(u16) -> T) -> Result<Vec<T>, String> {
    let ids = e.or(field)?;
    names.all(&e.at, kind, ids, make)
}

fn touch(names: &Names, e: &mut Entry, craft: &[MachineId]) -> Result<Touch, String> {
    let machines = named(names, e, "machines", "machines", MachineId)?;
    if machines.iter().any(|m| !craft.contains(m)) {
        return e.wrong("touches a machine that is not of the craft");
    }
    let each = match e.maybe::<String>("each")? {
        None => Each::Once,
        Some(id) => match Each::ALL.iter().find(|(name, _)| *name == id) {
            Some((_, each)) => *each,
            None => return e.wrong("each is unknown"),
        },
    };
    let (free_every, extra_every) = (e.or("free_every")?, e.or("extra_every")?);
    let mut touch = Touch { machines, each, free_every, extra_every, ..Touch::default() };
    for (name, to) in Touch::NAMES.into_iter().zip(touch.numbers_mut()) {
        if let Some(pct) = e.maybe(name)? {
            *to = pct;
            if !(40..=200).contains(&pct) {
                return e.wrong("a percentage of a machine is out of range");
            }
        }
    }
    if [free_every, extra_every].contains(&1) {
        return e.wrong("not every run can be free");
    }
    Ok(touch)
}

fn gift(names: &Names, e: &mut Entry, craft: &[MachineId]) -> Result<Gift, String> {
    let mut touches = Vec::new();
    for fields in e.or::<Vec<Json>>("touches")? {
        let mut t = Entry { at: e.at.clone(), fields };
        touches.push(touch(names, &mut t, craft)?);
        if touches.iter().any(Touch::is_nothing) {
            return e.wrong("a touch does nothing");
        }
        t.done()?;
    }
    let knack = some_knack(e)?;
    let ability = match e.maybe::<String>("ability")? {
        None => None,
        Some(id) => match Ability::ALL.iter().find(|(name, _)| *name == id) {
            Some((_, ability)) => Some(*ability),
            None => return e.wrong("ability is unknown"),
        },
    };
    let by_hand = named(names, e, "by_hand", "recipes", RecipeId)?;
    let gift = Gift { touches, knack, ability, by_hand, carry_pct: e.or("carry_pct")?, gap_pct: e.or("belt_gap_pct")? };
    let plain = gift.touches.is_empty() && gift.knack == Knack::default() && gift.by_hand.is_empty();
    if plain && ability.is_none() && gift.carry_pct == 0 && gift.gap_pct == 0 {
        return e.wrong("gives nothing");
    }
    // What a member has only gives; a machine may pay for what it gets.
    if gift.knack.gives_and_takes().1 {
        return e.wrong("a guild takes nothing from its members");
    }
    let (carry, gap) = (gift.carry_pct, gift.gap_pct);
    if carry != 0 && !(100..=200).contains(&carry) || gap != 0 && !(50..=100).contains(&gap) {
        return e.wrong("room and gaps change by at most double and half");
    }
    Ok(gift)
}

pub(super) fn guilds(
    names: &Names,
    list: Entries,
    machines: &[Machine],
    price: Price,
) -> Result<Vec<GuildRules>, String> {
    let mut guilds = Vec::new();
    for (id, mut e) in list {
        let Some(guild) = Guild::from_id(&id) else { return e.wrong("is not a guild") };
        let every_machine: bool = e.or("every_machine")?;
        let mut own = named(names, &mut e, "machines", "machines", MachineId)?;
        if every_machine {
            let works = [MachineKind::Crafter, MachineKind::Extractor, MachineKind::Generator];
            let all = machines.iter().zip(0..).filter(|(m, _)| works.contains(&m.kind));
            own = all.map(|(_, i)| MachineId(i)).collect();
        }
        let gift = gift(names, &mut e, &own)?;
        let mut works = Vec::new();
        for fields in e.need::<Vec<Json>>("works")? {
            let name = fields.get("id").and_then(|id| id.as_str()).unwrap_or("a work without id");
            let mut w = Entry { at: format!("{}: {name}", e.at), fields };
            let gift = self::gift(names, &mut w, &own)?;
            let work = Work { id: w.need("id")?, name: w.need("name")?, price: price(&mut w, "price")?, gift };
            if work.price.is_empty() {
                return w.wrong("is made of nothing");
            }
            w.skip(&["like"]);
            w.done()?;
            works.push(work);
        }
        if works.len() != usize::from(GUILD_RANKS * WORKS_PER_RANK) {
            return e.wrong("needs three master works for each of five ranks");
        }
        let rules = GuildRules {
            guild,
            machines: own,
            every_machine,
            gift,
            works,
            hand: named(names, &mut e, "hand", "items", ItemId)?,
            hand_speed_pct: e.maybe("hand_speed_pct")?.unwrap_or(100),
            change_cost: price(&mut e, "change_cost")?,
        };
        if !(100..=200).contains(&rules.hand_speed_pct) || rules.change_cost.is_empty() {
            return e.wrong("makes things by hand at most twice as fast, and costs something to change to");
        }
        e.skip(&["name", "description"]);
        e.done()?;
        guilds.push(rules);
    }
    guilds.sort_by_key(|g| g.guild);
    Ok(guilds)
}

pub(super) fn refining(names: &Names, list: Entries, price: Price) -> Result<Vec<Refining>, String> {
    let mut lines = Vec::new();
    for (id, mut e) in list {
        let number: usize = e.need("number")?;
        let touch = touch(names, &mut e, &[])?;
        let stages = ["stage_1", "stage_2", "stage_3", "stage_4", "stage_5"];
        let price = stages.into_iter().map(|s| price(&mut e, s)).collect::<Result<Vec<_>, _>>()?;
        if touch.is_nothing() || touch.each != Each::Once || price.iter().any(Vec::is_empty) {
            return e.wrong("a line does something at each step, and costs something in every stage");
        }
        e.skip(&["name"]);
        e.done()?;
        lines.push((number, Refining { id, touch, price }));
    }
    lines.sort_by_key(|(number, _)| *number);
    if lines.len() > REFINE_LINES || lines.iter().zip(1..).any(|((n, _), i)| *n != i) {
        return Err("refining: the numbers have to go from 1 to at most 7".into());
    }
    Ok(lines.into_iter().map(|(_, r)| r).collect())
}

/// Light, air and calm, in this order. Content without any is fine: a game without halls.
pub(super) fn halls(names: &Names, list: Entries) -> Result<Vec<HallQuality>, String> {
    let mut halls = Vec::new();
    for (id, mut e) in list {
        let number: usize = e.need("number")?;
        let from_pct: [u8; 4] = e.need("from_pct")?;
        let mut steps = Vec::new();
        for fields in e.need::<Vec<Json>>("steps")? {
            let mut t = Entry { at: e.at.clone(), fields };
            steps.push(touch(names, &mut t, &[])?);
            t.done()?;
        }
        let Ok(steps) = <[Touch; 4]>::try_from(steps) else { return e.wrong("needs four steps") };
        let rising = from_pct.windows(2).all(|w| w[0] < w[1]) && from_pct[0] > 0 && from_pct[3] <= 100;
        if !rising || steps.iter().any(|t| t.is_nothing() || t.each != Each::Once) {
            return e.wrong("each step asks for more of the walls than the one before, and gives something");
        }
        e.skip(&["name"]);
        e.done()?;
        halls.push((number, HallQuality { id, from_pct, steps }));
    }
    halls.sort_by_key(|(number, _)| *number);
    if !halls.is_empty() && !halls.iter().map(|(n, h)| (*n, h.id.as_str())).eq([(1, "light"), (2, "air"), (3, "calm")])
    {
        return Err("halls: light, air and calm have the numbers 1 to 3".into());
    }
    Ok(halls.into_iter().map(|(_, h)| h).collect())
}
