//! The content folder as the screens need it, with names and texts.
//!
//! `ff-content` keeps only what the simulation uses. Screens also show categories, tiers,
//! speed curves and texts, so they read the files themselves. `check_content.py` has already
//! refused a badly formed folder, so whatever is missing here falls back to nothing.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Amount {
    pub item: String,
    pub amount: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub by_product: bool,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub form: String,
    pub category: String,
    pub stage: String,
    #[serde(default)]
    pub stack: u32,
    #[serde(default)]
    pub raw: bool,
    #[serde(default)]
    pub disposable: bool,
    pub value: Option<f64>,
    /// Of one piece, in grams. 0 for what can't be carried as a piece.
    #[serde(default)]
    pub weight_g: u32,
    /// What this item does as a tool in the bag.
    pub tool: Option<ItemTool>,
    /// The tool hands need to get it.
    pub by_tool: Option<ByTool>,
}

/// An axe or a pickaxe, of a level.
#[derive(Clone, Debug, Deserialize)]
pub struct ItemTool {
    pub kind: String,
    pub level: u8,
}

/// Hands get an item only with such a tool. Without one, `without` comes loose.
#[derive(Clone, Debug, Deserialize)]
pub struct ByTool {
    pub kind: String,
    pub level: u8,
    pub without: String,
}

impl Item {
    pub fn solid(&self) -> bool {
        self.form == "solid"
    }
    /// Too much of it is no problem: it can be sold or thrown away.
    pub fn may_be_left_over(&self) -> bool {
        self.disposable || self.value.is_some()
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Recipe {
    pub id: String,
    pub name: String,
    pub stage: String,
    pub machines: Vec<String>,
    pub inputs: Vec<Amount>,
    pub outputs: Vec<Amount>,
    pub duration_ms: f64,
    pub power_w: Option<f64>,
    #[serde(default)]
    pub by_hand: bool,
    #[serde(default)]
    pub alternate: bool,
    /// Made by hand only near this machine.
    #[serde(default)]
    pub hand_at: Option<String>,
    /// Comes out right only in this region.
    #[serde(default)]
    pub region: Option<String>,
    /// Comes out right only at this height or above it.
    #[serde(default)]
    pub from_m: Option<f64>,
}

impl Recipe {
    /// Whether it comes out right in this country at this height. A place that isn't known counts as right.
    pub fn works_at(&self, country: &str, height_m: f64) -> bool {
        self.region.as_ref().is_none_or(|r| country.is_empty() || r == country)
            && self.from_m.is_none_or(|from| height_m >= from)
    }

    pub fn main(&self) -> &str {
        self.outputs.iter().find(|o| !o.by_product).or(self.outputs.first()).map_or("", |o| &o.item)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Fuel {
    pub item: String,
    pub duration_ms: f64,
    #[serde(default)]
    pub leaves: Vec<Leaves>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Leaves {
    pub item: String,
    pub amount: f64,
    pub per_fuel: f64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct PerMin {
    pub item: String,
    pub per_min: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Tier {
    pub name: String,
    pub stage: String,
    pub speed_pct: f64,
    pub power_pct: f64,
    #[serde(default)]
    pub build_cost: Vec<Amount>,
    pub key_part: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Machine {
    /// How many recipes it takes in turn; 0: one recipe.
    #[serde(default)]
    pub pattern: u8,
    pub id: String,
    pub name: String,
    pub stage: String,
    pub kind: String,
    pub size_cm: [f64; 3],
    #[serde(default)]
    pub build_cost: Vec<Amount>,
    #[serde(default)]
    pub power_w: f64,
    #[serde(default)]
    pub generates_w: f64,
    #[serde(default)]
    pub high: Option<High>,
    #[serde(default)]
    pub fuels: Vec<Fuel>,
    #[serde(default)]
    pub needs: Vec<PerMin>,
    #[serde(default)]
    pub extracts: Vec<String>,
    #[serde(default)]
    pub extract_per_min: f64,
    #[serde(default)]
    pub slots: usize,
    /// What the goods in it become for their worth.
    pub gives_for_worth: Option<String>,
    #[serde(default)]
    pub tank_l: f64,
    #[serde(default)]
    pub tiers: Vec<Tier>,
    #[serde(default)]
    pub speed_curve: Vec<[f64; 2]>,
}

impl Machine {
    /// Force in percent at a speed setting. Straight lines between the points of the curve.
    pub fn power_at(&self, speed: f64) -> f64 {
        self.speed_curve
            .windows(2)
            .find(|w| w[0][0] <= speed && speed <= w[1][0])
            .map_or(100.0, |w| w[0][1] + (w[1][1] - w[0][1]) * (speed - w[0][0]) / (w[1][0] - w[0][0]))
    }
    /// Lowest and highest speed setting.
    pub fn speed_range(&self) -> (f64, f64) {
        match (self.speed_curve.first(), self.speed_curve.last()) {
            (Some(a), Some(b)) => (a[0], b[0]),
            _ => (100.0, 100.0),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Transport {
    pub id: String,
    pub name: String,
    pub stage: String,
    pub kind: String,
    #[serde(default)]
    pub build_cost: Vec<Amount>,
    pub cost_per_cm: Option<f64>,
    #[serde(default)]
    pub per_min: f64,
    #[serde(default)]
    pub litres_per_min: f64,
    #[serde(default)]
    pub power_w: f64,
    #[serde(default)]
    pub lift_cm: f64,
    #[serde(default)]
    pub max_power_w: f64,
    #[serde(default)]
    pub speed_cm_per_s: f64,
    #[serde(default)]
    pub slots: usize,
    #[serde(default)]
    pub max_length_cm: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Structure {
    pub id: String,
    pub name: String,
    pub stage: String,
    pub kind: String,
    pub size_cm: [f64; 3],
    #[serde(default)]
    pub build_cost: Vec<Amount>,
    #[serde(default)]
    pub health: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Resource {
    pub id: String,
    pub name: String,
    pub item: String,
}

/// What a trade, a meal or a drink changes, each in percent of the same thing without; 0 for
/// no change. A meal or a drink has the id of its item.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Knack {
    pub id: String,
    pub name: String,
    pub description: String,
    pub drink: bool,
    pub bag_pct: f64,
    pub walk_pct: f64,
    pub breath_pct: f64,
    pub knock_pct: f64,
    pub heal_pct: f64,
    pub tend_pct: f64,
    pub hand_pct: f64,
    pub ride_pct: f64,
    pub wall_pct: f64,
    pub gather_pct: f64,
    pub fare_pct: f64,
    pub game_pct: f64,
    pub drive_pct: f64,
    pub stay_pct: f64,
    pub brew_pct: f64,
    pub trap_pct: f64,
    pub keep_pct: f64,
    pub refine_pct: f64,
    pub reach_pct: f64,
    pub sharp_pct: f64,
    pub find_pct: f64,
    pub lift_pct: f64,
}

impl Knack {
    /// Every number that changes something, as the difference in percent.
    pub fn changes(&self) -> Vec<(&'static str, f64)> {
        let all = [
            ("bag", self.bag_pct),
            ("walk", self.walk_pct),
            ("breath", self.breath_pct),
            ("knock", self.knock_pct),
            ("heal", self.heal_pct),
            ("tend", self.tend_pct),
            ("hand", self.hand_pct),
            ("ride", self.ride_pct),
            ("wall", self.wall_pct),
            ("gather", self.gather_pct),
            ("fare", self.fare_pct),
            ("game", self.game_pct),
            ("drive", self.drive_pct),
            ("stay", self.stay_pct),
            ("brew", self.brew_pct),
            ("trap", self.trap_pct),
            ("keep", self.keep_pct),
            ("refine", self.refine_pct),
            ("reach", self.reach_pct),
            ("sharp", self.sharp_pct),
            ("find", self.find_pct),
            ("lift", self.lift_pct),
        ];
        all.into_iter().filter(|(_, pct)| *pct > 0.0 && *pct != 100.0).map(|(k, pct)| (k, pct - 100.0)).collect()
    }
}

/// The branches of skills, in the order in which the game tells of them.
pub const BRANCHES: [&str; 6] = ["fighting", "farming", "building", "defending", "exploring", "tinkering"];

/// Something a player learns by doing.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Skill {
    pub number: u32,
    pub branch: String,
    /// The second branch of a crossing, or empty.
    pub with: String,
    pub stage: String,
    pub ring: u8,
    pub rank: u8,
    needs: String,
    /// What comes before it: one of each of these lists.
    #[serde(rename = "one_of")]
    pub before: Vec<Vec<String>>,
    /// The other one of a choice, or empty.
    pub not_with: String,
    /// The item or machine whose picture it has.
    pub like: String,
    /// Something new to do, and what such hands can make, also with each grade.
    pub ability: String,
    pub by_hand: Vec<String>,
    pub later: Vec<Vec<String>>,
    /// What every grade adds to a percentage, and the balance numbers that are different for such a player: by how many
    /// percent at once and with every grade.
    pub grows: BTreeMap<String, f64>,
    pub tunes: BTreeMap<String, (f64, f64)>,
    #[serde(flatten)]
    pub knack: Knack,
}

/// What something makes of a machine, in percent of the same machine without it; as `Touch` in `ff-content`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Touch {
    /// Only these machines of the craft. None: all of them.
    pub machines: Vec<String>,
    /// How often it counts: `tier`, `part`, `point` or `bare`; empty for once.
    pub each: String,
    pub speed_pct: f64,
    pub power_pct: f64,
    pub force_pct: f64,
    pub fuel_pct: f64,
    pub waste_pct: f64,
    pub room_pct: f64,
    pub noise_pct: f64,
    pub pull_pct: f64,
    pub free_every: f64,
    pub extra_every: f64,
}

impl Default for Touch {
    fn default() -> Self {
        Self {
            machines: vec![],
            each: String::new(),
            speed_pct: 100.0,
            power_pct: 100.0,
            force_pct: 100.0,
            fuel_pct: 100.0,
            waste_pct: 100.0,
            room_pct: 100.0,
            noise_pct: 100.0,
            pull_pct: 100.0,
            free_every: 0.0,
            extra_every: 0.0,
        }
    }
}

impl Touch {
    /// Every number that changes something: the difference in percent, and for `free` and `extra` every how many runs.
    pub fn changes(&self) -> Vec<(&'static str, f64)> {
        let pcts = [
            ("speed", self.speed_pct),
            ("power", self.power_pct),
            ("force", self.force_pct),
            ("fuel", self.fuel_pct),
            ("waste", self.waste_pct),
            ("room", self.room_pct),
            ("noise", self.noise_pct),
            ("pull", self.pull_pct),
        ];
        let pcts = pcts.into_iter().filter(|(_, n)| *n != 100.0).map(|(of, n)| (of, n - 100.0));
        let every = [("free", self.free_every), ("extra", self.extra_every)];
        pcts.chain(every.into_iter().filter(|(_, n)| *n > 0.0)).collect()
    }
}

/// What a guild or one of its master works gives. Its id and names are in the knack.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Gift {
    pub touches: Vec<Touch>,
    pub ability: String,
    pub by_hand: Vec<String>,
    pub carry_pct: f64,
    pub gap_pct: f64,
    #[serde(flatten)]
    pub knack: Knack,
}

/// One of the three master works of a rank.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Work {
    /// The item whose picture stands for it.
    pub like: String,
    pub price: Vec<Amount>,
    #[serde(flatten)]
    pub gift: Gift,
}

/// The ranks of a guild, each with so many master works.
pub const GUILD_RANKS: usize = 5;
pub const WORKS_PER_RANK: usize = 3;

/// One guild: what it gives, to whom and at what price.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Guild {
    pub machines: Vec<String>,
    /// Its craft is for every machine that works.
    pub every_machine: bool,
    pub hand: Vec<String>,
    pub hand_speed_pct: f64,
    pub change_cost: Vec<Amount>,
    /// Three for each rank, in order.
    pub works: Vec<Work>,
    /// What every member gets.
    #[serde(flatten)]
    pub gift: Gift,
}

/// One line in which machines are refined; the percentages are those of one step.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Refining {
    pub number: usize,
    pub name: String,
    #[serde(flatten)]
    pub touch: Touch,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Stage {
    pub id: String,
    pub name: String,
    pub order: u32,
    #[serde(default)]
    pub delivery: Vec<Amount>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Gives {
    pub recipes: Vec<String>,
    pub machines: Vec<String>,
    pub transports: Vec<String>,
    pub structures: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Unlock {
    pub id: String,
    pub name: String,
    pub stage: String,
    pub how: String,
    #[serde(default)]
    pub order: u32,
    #[serde(default)]
    pub cost: Vec<Amount>,
    #[serde(default)]
    pub needs: Vec<String>,
    #[serde(default)]
    pub gives: Gives,
    /// The one of what it gives whose picture stands for it.
    pub like: Option<String>,
    /// The word under which research knows its branch.
    #[serde(default)]
    pub subject: String,
}

/// One thing a task of a lesson asks for.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Condition {
    /// In the bags and chests of the team.
    Hold {
        item: String,
        amount: u32,
    },
    /// Made since the lesson began, by hand or by a machine.
    Make {
        item: String,
        amount: u32,
    },
    ByHand {
        item: String,
        amount: u32,
    },
    Build {
        machine: String,
        amount: u32,
    },
    /// A path of belts or shafts leads from the one to any of the others.
    Join {
        from: String,
        to: Vec<String>,
    },
    Run {
        machine: String,
        recipe: String,
        runs: u32,
    },
    Feed {
        machine: String,
        item: String,
    },
    /// So many engines, mills or wheels of any kind, each with something to burn if it burns anything. `like` is the
    /// one that the hints speak of.
    Drive {
        like: String,
        amount: u32,
    },
    /// A shaft leads from any of them to this.
    Driven {
        machine: String,
        like: String,
    },
}

#[derive(Clone, Debug, Deserialize)]
pub struct Task {
    pub done_when: Vec<Condition>,
}

/// The tasks that go with an unlock.
#[derive(Clone, Debug, Deserialize)]
pub struct Lesson {
    pub unlock: String,
    pub tasks: Vec<Task>,
}

/// What a chosen part does to its machine. 100 percent = no change.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Effects {
    pub speed_pct: f64,
    pub power_pct: f64,
    pub by_product_pct: f64,
    pub output_pct: f64,
    pub fuel_time_pct: f64,
    /// Every so many runs take no inputs; 0 = never.
    pub free_run_every: f64,
    pub max_setting_pct: Option<f64>,
    pub supply: Vec<PerMin>,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            speed_pct: 100.0,
            power_pct: 100.0,
            by_product_pct: 100.0,
            output_pct: 100.0,
            fuel_time_pct: 100.0,
            free_run_every: 0.0,
            max_setting_pct: None,
            supply: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Part {
    pub id: String,
    pub slot: String,
    pub fits: Vec<String>,
    pub effects: Effects,
    /// The same effects as written, for the screens to list.
    #[serde(skip)]
    pub listed: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Slot {
    pub machine: String,
    pub slot: String,
    pub from_tier: usize,
}

/// A windmill turns better from this height on.
#[derive(Clone, Debug, Deserialize)]
pub struct High {
    pub from_m: f64,
    pub speed_pct: f64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Region {
    pub name: String,
    #[serde(default)]
    pub favours: Option<Favours>,
}

/// What goes faster on the ground of a region.
#[derive(Clone, Debug, Deserialize)]
pub struct Favours {
    pub machines: Vec<String>,
    pub speed_pct: f64,
}

/// A stopped guild clock.
#[derive(Clone, Debug, Deserialize)]
pub struct Clock {
    pub name: String,
    pub region: String,
    pub goods: Vec<Amount>,
}

#[derive(Clone, Debug, Default)]
pub struct Catalogue {
    pub items: BTreeMap<String, Item>,
    pub recipes: BTreeMap<String, Recipe>,
    pub machines: BTreeMap<String, Machine>,
    pub transports: BTreeMap<String, Transport>,
    pub structures: BTreeMap<String, Structure>,
    pub resources: BTreeMap<String, Resource>,
    pub regions: BTreeMap<String, Region>,
    pub clocks: BTreeMap<String, Clock>,
    pub stages: BTreeMap<String, Stage>,
    pub guilds: BTreeMap<String, Guild>,
    pub refining: BTreeMap<String, Refining>,
    pub unlocks: BTreeMap<String, Unlock>,
    pub trades: BTreeMap<String, Knack>,
    pub skills: BTreeMap<String, Skill>,
    pub fare: BTreeMap<String, Knack>,
    /// What tools are put together from, and the goods that are.
    pub tool_parts: BTreeMap<String, crate::ToolPart>,
    pub patterns: BTreeMap<String, crate::Pattern>,
    pub parts: BTreeMap<String, Part>,
    pub slots: Vec<Slot>,
    pub texts: BTreeMap<String, String>,
    pub lessons: Vec<Lesson>,
    /// The balance numbers of fights and gear, for the page that compares weapons and armour, of keepsakes, tools and cellars.
    pub fights: BTreeMap<String, f64>,
    /// How many ranks a branch of skills has.
    pub skill_ranks: usize,
    /// The balance numbers that skills change, each with its unit.
    pub tuned: BTreeMap<String, (f64, String)>,
    /// Trees are felled with an axe and rock is broken with a pickaxe.
    pub tools_needed: bool,
}

#[derive(Deserialize)]
struct Told {
    name: String,
    #[serde(default)]
    description: String,
}

#[derive(Deserialize)]
struct Number {
    value: f64,
    #[serde(default)]
    unit: String,
}

/// Fills in what the content leaves to its reader: the list of one skill before another, the ring and the rank.
fn weave(skills: &mut BTreeMap<String, Skill>) {
    for s in skills.values_mut() {
        let one = std::mem::take(&mut s.needs);
        s.before.extend((!one.is_empty()).then(|| vec![one]));
        s.rank = s.rank.max(if s.with.is_empty() { 1 } else { 2 });
    }
    // Every round fixes at least the next ring, and the content lets nothing hang on itself.
    for _ in 0..skills.len() {
        let ring: BTreeMap<String, u8> = skills.iter().map(|(id, s)| (id.clone(), s.ring)).collect();
        let inner = |s: &Skill| s.before.iter().flatten().filter_map(|o| ring.get(o)).max().copied().unwrap_or(0);
        skills.values_mut().for_each(|s| s.ring = s.ring.max(inner(s) + 1));
        if skills.iter().all(|(id, s)| ring[id] == s.ring) {
            break;
        }
    }
}

/// The files of the content folder by their path in it, such as `data/items/parts.json`.
pub type Files = BTreeMap<String, Vec<u8>>;

fn read(name: &str, bytes: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("{name}: {e}"))
}

fn typed<T: serde::de::DeserializeOwned>(name: &str, value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|e| format!("{name}: {e}"))
}

fn list<T: serde::de::DeserializeOwned>(files: &Files, kind: &str) -> Result<BTreeMap<String, T>, String> {
    let folder = format!("data/{kind}/");
    let mut out = BTreeMap::new();
    for (name, bytes) in files.iter().filter(|(name, _)| name.starts_with(&folder)) {
        for entry in read(name, bytes)?.as_array().into_iter().flatten() {
            let id = entry["id"].as_str().unwrap_or_default().to_owned();
            let one = typed(&format!("{name}: {id}"), entry.clone())?;
            out.insert(id, one);
        }
    }
    if out.is_empty() {
        return Err(format!("there is nothing in {folder}"));
    }
    Ok(out)
}

fn collect(folder: &Path, under: &str, files: &mut Files) -> Result<(), String> {
    let wrong = |e: std::io::Error| format!("{}: {e}", folder.display());
    for entry in std::fs::read_dir(folder).map_err(wrong)? {
        let path = entry.map_err(wrong)?.path();
        let name = format!("{under}{}", path.file_name().unwrap_or_default().to_string_lossy());
        if path.is_dir() {
            collect(&path, &format!("{name}/"), files)?;
        } else if path.extension().is_some_and(|e| e == "json") {
            files.insert(name, std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?);
        }
    }
    Ok(())
}

impl Catalogue {
    /// `folder` holds `data/`, and may hold `extra/` with parts, lessons and texts.
    pub fn load(folder: &Path, language: &str) -> Result<Self, String> {
        let mut files = Files::new();
        collect(&folder.join("data"), "data/", &mut files)?;
        if folder.join("extra").exists() {
            collect(&folder.join("extra"), "extra/", &mut files)?;
        }
        Self::from_files(&files, language)
    }

    /// The same from memory, for a game that carries its content inside.
    pub fn from_files(files: &Files, language: &str) -> Result<Self, String> {
        let mut all = Self {
            items: list(files, "items")?,
            recipes: list(files, "recipes")?,
            machines: list(files, "machines")?,
            transports: list(files, "transports")?,
            structures: list(files, "structures")?,
            resources: list(files, "resources")?,
            regions: list(files, "regions")?,
            clocks: list(files, "clocks")?,
            stages: list(files, "stages")?,
            // A folder without guilds is a game without them.
            guilds: list(files, "guilds").unwrap_or_default(),
            refining: list(files, "refining").unwrap_or_default(),
            unlocks: list(files, "unlocks")?,
            // A folder without them is a game without trades, skills and meals.
            trades: list(files, "trades").unwrap_or_default(),
            skills: list(files, "skills").unwrap_or_default(),
            fare: list(files, "fare").unwrap_or_default(),
            tool_parts: list(files, "tool_parts").unwrap_or_default(),
            patterns: list(files, "patterns").unwrap_or_default(),
            fights: list::<Number>(files, "balance")
                .unwrap_or_default()
                .into_iter()
                .filter(|(id, _)| {
                    [
                        "fight_",
                        "gear_",
                        "forge_",
                        "smith_",
                        "keepsake_",
                        "cellar_",
                        "guild_",
                        "lend_hand_",
                        "tool_",
                        "dowse_",
                    ]
                    .iter()
                    .any(|start| id.starts_with(start))
                })
                .map(|(id, n)| (id, n.value))
                .collect(),
            ..Self::default()
        };
        weave(&mut all.skills);
        // Where benches are switched off, everything made by hand is made anywhere.
        let numbers = list::<Number>(files, "balance").unwrap_or_default();
        all.skill_ranks = (1..).take_while(|n| numbers.contains_key(&format!("skill_rank_{n}"))).count();
        let tuned = all.skills.values().flat_map(|s| s.tunes.keys());
        all.tuned = tuned.filter_map(|id| numbers.get(id).map(|n| (id.clone(), (n.value, n.unit.clone())))).collect();
        if !numbers.iter().any(|(id, n)| id == "craft_at_bench" && n.value != 0.0) {
            all.recipes.values_mut().for_each(|r| r.hand_at = None);
        }
        all.tools_needed = numbers.iter().any(|(id, n)| id == "tools_needed" && n.value != 0.0);
        let extra = |name: &str| files.get(name).map(|bytes| read(name, bytes)).transpose();
        let parts = "extra/machine_parts.json";
        if let Some(mut file) = extra(parts)? {
            all.slots = typed(parts, file["slots"].take())?;
            for entry in file["parts"].as_array().into_iter().flatten() {
                let mut part: Part = typed(parts, entry.clone())?;
                part.listed = serde_json::from_value(entry["effects"].clone()).unwrap_or_default();
                all.parts.insert(part.id.clone(), part);
            }
        }
        let hour = "extra/first_hour.json";
        if let Some(mut file) = extra(hour)? {
            all.lessons = typed(hour, file["steps"].take())?;
        }
        let texts = format!("extra/texts/{language}.json");
        if let Some(file) = extra(&texts)? {
            all.texts = typed(&texts, file)?;
        }
        // What gear is put together from is told by name; a translation goes before the name in the data.
        for (folder, kind) in [("components", "component"), ("reactions", "reaction"), ("tool_parts", "tool_part")] {
            for (id, named) in list::<Told>(files, folder).unwrap_or_default() {
                all.texts.entry(format!("{kind}.{id}.name")).or_insert(named.name);
                all.texts.entry(format!("{kind}.{id}.description")).or_insert(named.description);
            }
        }
        Ok(all)
    }

    pub fn text(&self, key: &str) -> &str {
        self.texts.get(key).map_or("", String::as_str)
    }

    /// The name in the chosen language, or the one in the data.
    pub fn name(&self, kind: &str, id: &str) -> String {
        let text = self.text(&format!("{kind}.{id}.name"));
        let plain = match kind {
            _ if !text.is_empty() => Some(text),
            "item" => self.items.get(id).map(|e| e.name.as_str()),
            "recipe" => self.recipes.get(id).map(|e| e.name.as_str()),
            "machine" => self.machines.get(id).map(|e| e.name.as_str()),
            "transport" => self.transports.get(id).map(|e| e.name.as_str()),
            "structure" => self.structures.get(id).map(|e| e.name.as_str()),
            "region" => self.regions.get(id).map(|e| e.name.as_str()),
            "stage" => self.stages.get(id).map(|e| e.name.as_str()),
            "guild" => self.guilds.get(id).map(|e| e.gift.knack.name.as_str()),
            "refining" => self.refining.get(id).map(|e| e.name.as_str()),
            "skill" => self.skills.get(id).map(|e| e.knack.name.as_str()),
            "unlock" => self.unlocks.get(id).map(|e| e.name.as_str()),
            "resource" => self.resources.get(id).map(|e| e.name.as_str()),
            _ => None,
        };
        plain.unwrap_or(id).to_owned()
    }

    pub fn stage_order(&self, stage: &str) -> u32 {
        self.stages.get(stage).map_or(0, |s| s.order)
    }

    /// Everything the given unlocks open.
    pub fn open(&self, unlocks: &BTreeSet<String>) -> Open {
        let mut open = Open::default();
        for u in unlocks.iter().filter_map(|u| self.unlocks.get(u)) {
            open.recipes.extend(u.gives.recipes.iter().cloned());
            open.machines.extend(u.gives.machines.iter().cloned());
            open.transports.extend(u.gives.transports.iter().cloned());
            open.structures.extend(u.gives.structures.iter().cloned());
        }
        open
    }

    /// Everything that is not a lucky find, up to and including a stage.
    pub fn unlocks_until(&self, stage: &str) -> BTreeSet<String> {
        let last = self.stage_order(stage);
        self.unlocks
            .values()
            .filter(|u| u.how != "found" && self.stage_order(&u.stage) <= last)
            .map(|u| u.id.clone())
            .collect()
    }

    /// The first unlock that gives something: a recipe, machine, transport or structure.
    pub fn given_by(&self, kind: &str, id: &str) -> Option<&Unlock> {
        let gives = |u: &&Unlock| {
            let list = match kind {
                "recipe" => &u.gives.recipes,
                "machine" => &u.gives.machines,
                "transport" => &u.gives.transports,
                _ => &u.gives.structures,
            };
            list.iter().any(|g| g == id)
        };
        self.unlocks.values().filter(gives).min_by_key(|u| (u.how == "found", self.stage_order(&u.stage), u.order))
    }
}

/// What a team may use.
#[derive(Clone, Debug, Default)]
pub struct Open {
    pub recipes: BTreeSet<String>,
    pub machines: BTreeSet<String>,
    pub transports: BTreeSet<String>,
    pub structures: BTreeSet<String>,
}
