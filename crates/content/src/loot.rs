//! What a chest of an expedition may hold, from `content/extra/loot.json`: always some goods, and now and then rare
//! things, each kind drawn on its own. What is really in one is drawn by `crates/world/src/spoils.rs`.
use crate::{Amounts, Content, Form, ItemId, StageId};
use serde::Deserialize;
use std::collections::BTreeMap;

/// The recipes and plans that a chest holds come home as this.
pub const DRAWING: &str = "old_drawing";
/// Comes home as places on the map of the team.
pub const SURVEY_MAP: &str = "survey_map";

#[derive(Deserialize)]
struct Tables {
    crates: Vec<Row>,
    maps: BTreeMap<String, serde_json::Value>,
    weapon_kinds_pct: BTreeMap<String, u32>,
    commission: Commission,
    #[serde(default)]
    wagons: Vec<Wagon>,
}

/// What is on one of the wagons that drive through an expedition map with halts for them.
#[derive(Clone, Debug, Deserialize)]
pub struct Wagon {
    pub tier: u8,
    pub crates: u8,
    /// The kind of rare thing that is in every crate of it.
    pub sure: String,
    /// Also on a map whose chests have none.
    #[serde(default)]
    pub key_part_chance_pct: u32,
}

#[derive(Clone, Debug, Deserialize)]
struct Commission {
    kinds: Vec<String>,
    /// No chest follows a wish any more; the tables still name the number.
    #[allow(dead_code)]
    chance_pct: u32,
}

#[derive(Deserialize)]
struct Row {
    stage: String,
    tier: u8,
    one_of: Vec<Choice>,
    recipe_chance_pct: u32,
    paper_chance_pct: u32,
    special_raw: Option<Kind>,
    machine_part: Option<Kind>,
    treatment: Option<Kind>,
    rare: Option<KeyPart>,
    plan: Option<Plan>,
    weapon: Option<Weapon>,
}

#[derive(Deserialize)]
struct Choice {
    item: String,
    amount: u32,
}

#[derive(Deserialize)]
struct Kind {
    items: Vec<String>,
    amount: u32,
    chance_pct: u32,
}

#[derive(Deserialize)]
struct KeyPart {
    item: String,
    amount: u32,
    chance_pct: u32,
}

#[derive(Deserialize)]
struct Plan {
    chance_pct: u32,
}

#[derive(Deserialize)]
struct Weapon {
    chance_pct: u32,
    colour_pct: BTreeMap<String, u32>,
}

/// One kind of rare thing in a chest.
#[derive(Clone, Debug)]
pub struct Rare {
    /// The name by which a map makes it more or less likely.
    pub kind: &'static str,
    /// Of ten thousand chests, before the strength of the map.
    pub chance: u32,
    /// What it may be, and how much of it, each with its weight.
    pub one_of: Vec<(ItemId, u32, u32)>,
}

/// The chests of one tier in one stage.
#[derive(Clone, Debug)]
pub struct Crate {
    /// One of these is always in it.
    pub goods: Amounts,
    pub rare: Vec<Rare>,
}

#[derive(Clone, Debug)]
pub struct Loot {
    crates: BTreeMap<(StageId, u8), Crate>,
    /// How strong each map is in each kind, in percent.
    maps: BTreeMap<String, BTreeMap<String, u32>>,
    commission: Commission,
    pub wagons: Vec<Wagon>,
}

impl Loot {
    pub fn of(&self, stage: StageId, tier: u8) -> Option<&Crate> {
        self.crates.get(&(stage, tier))
    }

    pub fn crates(&self) -> impl Iterator<Item = (StageId, u8, &Crate)> {
        self.crates.iter().map(|((stage, tier), c)| (*stage, *tier, c))
    }

    /// The kinds that a player may ask for before leaving. The first is number 1; 0 stands for none.
    pub fn kinds(&self) -> &[String] {
        &self.commission.kinds
    }

    /// Of these chests, as (place, tier), the places where `kind` is likeliest, four at most.
    pub fn places_with<'a>(&self, kind: &str, chests: impl Iterator<Item = (&'a str, u8)>) -> Vec<&'a str> {
        // the best chance that a chest of this tier has at any stage
        let chance = |tier| {
            let of = self.crates.iter().filter(|((_, t), _)| *t == tier).flat_map(|(_, c)| &c.rare);
            of.filter(|r| r.kind == kind).map(|r| u64::from(r.chance)).max().unwrap_or(0)
        };
        let mut places: BTreeMap<&str, u64> = BTreeMap::new();
        for (place, tier) in chests {
            *places.entry(place).or_default() += chance(tier);
        }
        let mut places: Vec<(&str, u64)> = places.into_iter().filter(|(_, n)| *n > 0).collect();
        places.sort_by_key(|(place, n)| (std::cmp::Reverse(*n), *place));
        places.into_iter().take(4).map(|(place, _)| place).collect()
    }

    /// In percent of the usual chance. Several maps are parts of the same place, so `map` only has to end in the name.
    pub fn strength(&self, map: &str, kind: &str) -> u32 {
        let known = self.maps.iter().find(|(name, _)| map.ends_with(name.as_str()));
        known.and_then(|(_, kinds)| kinds.get(kind)).copied().unwrap_or(100)
    }
}

impl Content {
    /// The tables with the item numbers of this world. Rare things that this content lacks are left out; without goods
    /// for a chest there are none.
    pub fn expedition_loot(&self) -> Option<Loot> {
        let tables: Tables = serde_json::from_slice(include_bytes!("../../../content/extra/loot.json")).ok()?;
        let solid = |name: &str| {
            let item = self.find_item(name)?;
            (self.item(item)?.form == Form::Solid).then_some(item)
        };
        let mut crates = BTreeMap::new();
        for row in &tables.crates {
            let Some(stage) = self.find_stage(&row.stage) else { continue };
            let goods = row.one_of.iter().filter(|c| c.amount > 0).filter_map(|c| Some((solid(&c.item)?, c.amount)));
            let goods: Amounts = goods.collect();
            if goods.is_empty() {
                return None;
            }
            let mut rare: Vec<Rare> = vec![];
            let mut add = |kind, chance, one_of: Vec<(&str, u32, u32)>| {
                let one_of: Vec<_> = one_of.into_iter().filter_map(|(i, n, w)| Some((solid(i)?, n, w))).collect();
                if chance > 0 && one_of.iter().any(|(_, n, w)| *n > 0 && *w > 0) {
                    rare.push(Rare { kind, chance, one_of });
                }
            };
            add("recipe", row.recipe_chance_pct * 100, vec![(DRAWING, 1, 1)]);
            add("paper", row.paper_chance_pct * 100, vec![(SURVEY_MAP, 1, 1)]);
            if let Some(p) = &row.plan {
                add("plan", p.chance_pct * 100, vec![(DRAWING, 1, 1)]);
            }
            if let Some(k) = &row.rare {
                add("key_part", k.chance_pct * 100, vec![(&k.item, k.amount, 1)]);
            }
            let kinds =
                [("machine_part", &row.machine_part), ("special_raw", &row.special_raw), ("treatment", &row.treatment)];
            for (kind, k) in kinds.into_iter().filter_map(|(kind, k)| Some((kind, k.as_ref()?))) {
                add(kind, k.chance_pct * 100, k.items.iter().map(|i| (i.as_str(), k.amount, 1)).collect());
            }
            if let Some(w) = &row.weapon {
                let good: u32 = ["fine", "masterwork", "royal"].iter().filter_map(|c| w.colour_pct.get(*c)).sum();
                let one_of = tables.weapon_kinds_pct.iter().map(|(i, weight)| (i.as_str(), 1, *weight)).collect();
                add("weapon", w.chance_pct * good, one_of);
            }
            if crates.insert((stage, row.tier), Crate { goods, rare }).is_some() {
                return None;
            }
        }
        let kinds = |v: serde_json::Value| serde_json::from_value(v).ok();
        let maps = tables.maps.into_iter().filter_map(|(name, v)| Some((name, kinds(v)?))).collect();
        Some(Loot { crates, maps, commission: tables.commission, wagons: tables.wagons })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn every_chest_can_be_filled() {
        let content = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
        let loot = content.expedition_loot().unwrap();
        assert_eq!(loot.crates().count(), 5 * content.stages.len());
        let of = |stage: &str, tier| {
            let stage = content.find_stage(stage).unwrap();
            let kinds = loot.of(stage, tier).unwrap().rare.iter().map(|r| (r.kind, r.one_of.len()));
            kinds.collect::<BTreeMap<_, _>>()
        };
        // nothing in the tables is left out because its name is wrong
        let best = of("heavens", 5);
        assert_eq!((best["recipe"], best["plan"], best["key_part"], best["weapon"]), (1, 1, 1, 5));
        assert!(best["special_raw"] > 9 && best["machine_part"] > 1 && best["treatment"] > 3);
        assert!(!of("settlement", 1).contains_key("recipe"));
        // each kind that somebody can ask for is in the best chest
        assert_eq!(loot.kinds().iter().filter(|k| best.contains_key(k.as_str())).count(), 8);
        let chests = [("yard", 1), ("crypt", 5), ("crypt", 5), ("mill", 5)];
        assert_eq!(loot.places_with("recipe", chests.into_iter()), ["crypt", "mill"]);
        assert_eq!((loot.strength("kings_road", "key_part"), loot.strength("sunken_abbey", "recipe")), (0, 200));
        assert_eq!(loot.strength("somewhere", "recipe"), 100);
    }
}
