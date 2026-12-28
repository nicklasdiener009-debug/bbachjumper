use crate::*;
use ff_base::{hash32, Pos, TICK_MS};
use serde::de::{DeserializeOwned, Error as _};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod crafts;
mod tools;
mod works;

const TICKS_PER_MINUTE: u32 = 1200;
/// Splitters and mergers are cubes of this size unless the data says otherwise.
const JUNCTION_MM: i32 = 2000;
/// A post is this wide.
const POST_MM: i32 = 1000;
/// Solid parts of one structure.
const MOST_BOXES: usize = 32;

/// What the files say, field by field. Unknown fields are errors.
mod raw {
    use super::*;

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Flood {
        pub item: String,
        pub litres_per_item: u32,
        pub deep_cm: i32,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Tool {
        pub kind: String,
        pub level: u8,
        pub pace_pct: u32,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct ByTool {
        pub kind: String,
        pub level: u8,
        pub without: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Warmth {
        pub seconds: u32,
        pub cold_pct: u32,
        pub hot_pct: u32,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Favours {
        pub machines: Vec<String>,
        pub speed_pct: u32,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct High {
        pub from_m: i32,
        pub speed_pct: u32,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Neighbours {
        pub kinds: Vec<String>,
        pub speed_pct: u32,
        pub most: u32,
        pub reach_cm: i32,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Supply {
        pub item: String,
        pub per_min: u32,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Amount {
        pub item: String,
        pub amount: u32,
        #[serde(default, rename = "by_product")]
        _by_product: bool,
    }

    impl Amount {
        pub fn of(item: String, amount: u32) -> Self {
            Self { item, amount, _by_product: false }
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Upkeep {
        pub item: String,
        pub per_day: u32,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Port {
        #[serde(rename = "id")]
        _id: String,
        pub kind: String,
        pub flow: String,
        pub pos_cm: [i32; 3],
        pub facing: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Solid {
        pub from: [i32; 3],
        pub to: [i32; 3],
    }

    #[derive(Deserialize)]
    #[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
    pub enum Condition {
        Hold { item: String, amount: u32 },
        Make { item: String, amount: u32 },
        ByHand { item: String, amount: u32 },
        Build { machine: String, amount: u32 },
        Join { from: String, to: Vec<String> },
        Run { machine: String, recipe: String, runs: u32 },
        Feed { machine: String, item: String },
    }
}

type Json = serde_json::Map<String, serde_json::Value>;

/// JSON in which no field may appear twice. `serde_json` alone keeps the last one, so a
/// number that somebody changed in the first place would silently not count.
struct Once(serde_json::Value);

impl<'de> Deserialize<'de> for Once {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        from.deserialize_any(OnceVisitor).map(Once)
    }
}

struct OnceVisitor;

impl<'de> serde::de::Visitor<'de> for OnceVisitor {
    type Value = serde_json::Value;

    fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("JSON with whole numbers")
    }
    fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E> {
        Ok(v.into())
    }
    fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
        Ok(v.into())
    }
    fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
        Ok(v.into())
    }
    fn visit_str<E>(self, v: &str) -> Result<Self::Value, E> {
        Ok(v.into())
    }
    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(serde_json::Value::Null)
    }
    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut list: A) -> Result<Self::Value, A::Error> {
        let mut all = Vec::new();
        while let Some(Once(v)) = list.next_element()? {
            all.push(v);
        }
        Ok(all.into())
    }
    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut all = Json::new();
        while let Some(field) = map.next_key::<String>()? {
            let Once(v) = map.next_value().map_err(|e| A::Error::custom(format!("{field}: {e}")))?;
            if all.contains_key(&field) {
                return Err(A::Error::custom(format!("field {field} appears twice")));
            }
            all.insert(field, v);
        }
        Ok(all.into())
    }
}

/// One entry on its way in: takes fields out and complains about what is left.
struct Entry {
    at: String,
    fields: Json,
}

fn tool_kind(e: &Entry, kind: &str) -> Result<ToolKind, String> {
    match kind {
        "axe" => Ok(ToolKind::Axe),
        "pick" => Ok(ToolKind::Pick),
        "rod" => Ok(ToolKind::Rod),
        "spade" => Ok(ToolKind::Spade),
        "sickle" => Ok(ToolKind::Sickle),
        k => e.wrong(&format!("tool {k}")),
    }
}

impl Entry {
    fn maybe<T: DeserializeOwned>(&mut self, field: &str) -> Result<Option<T>, String> {
        self.fields
            .remove(field)
            .map(|v| serde_json::from_value(v).map_err(|e| format!("{}: {field}: {e}", self.at)))
            .transpose()
    }
    fn need<T: DeserializeOwned>(&mut self, field: &str) -> Result<T, String> {
        let at = self.at.clone();
        self.maybe(field)?.ok_or(format!("{at}: {field} is missing"))
    }
    /// Sorts of trees or rocks that give this, each with after how many pieces it falls. `felled` is what kept saves
    /// call trees that never fell.
    fn falls_after(&mut self) -> Result<BTreeMap<String, u16>, String> {
        self.skip(&["felled"]);
        let sorts: BTreeMap<String, u16> = self.or("falls_after")?;
        if sorts.values().any(|pieces| !(1..=1000).contains(pieces)) {
            return self.wrong("falls_after needs numbers from 1 to 1000");
        }
        Ok(sorts)
    }
    fn or<T: DeserializeOwned + Default>(&mut self, field: &str) -> Result<T, String> {
        Ok(self.maybe(field)?.unwrap_or_default())
    }
    /// Fields the simulation doesn't use yet. The full check looks at them.
    fn skip(&mut self, fields: &[&str]) {
        for f in fields {
            self.fields.remove(*f);
        }
    }
    fn done(self) -> Result<(), String> {
        match self.fields.keys().next() {
            Some(f) => Err(format!("{}: {f} is not a field of format 1", self.at)),
            None => Ok(()),
        }
    }
    fn wrong<T>(&self, what: &str) -> Result<T, String> {
        Err(format!("{}: {what}", self.at))
    }
}

struct Names(BTreeMap<&'static str, BTreeMap<String, u16>>);

impl Names {
    fn find(&self, at: &str, kind: &str, id: &str) -> Result<u16, String> {
        let found = self.0.get(kind).and_then(|k| k.get(id));
        found.copied().ok_or(format!("{at}: {id} is not in {kind}"))
    }
    fn amounts(&self, at: &str, list: Vec<raw::Amount>) -> Result<Amounts, String> {
        let mut seen = BTreeSet::new();
        list.into_iter()
            .map(|a| {
                if !seen.insert(a.item.clone()) {
                    return Err(format!("{at}: {} is named twice", a.item));
                }
                if a.amount == 0 || a.amount > 1_000_000 {
                    return Err(format!("{at}: amount of {} is out of range", a.item));
                }
                Ok((ItemId(self.find(at, "items", &a.item)?), a.amount))
            })
            .collect()
    }
    fn condition(&self, at: &str, c: raw::Condition) -> Result<Condition, String> {
        use raw::Condition as Raw;
        let item = |id: &str| self.find(at, "items", id).map(ItemId);
        let machine = |id: &str| self.find(at, "machines", id).map(MachineId);
        let some = |n: u32| match n {
            1..=1_000_000 => Ok(n),
            _ => Err(format!("{at}: tasks: {n} is out of range")),
        };
        Ok(match c {
            Raw::Hold { item: i, amount } => Condition::Hold { item: item(&i)?, amount: some(amount)? },
            Raw::Make { item: i, amount } => Condition::Make { item: item(&i)?, amount: some(amount)? },
            Raw::ByHand { item: i, amount } => Condition::ByHand { item: item(&i)?, amount: some(amount)? },
            Raw::Build { machine: m, amount } => Condition::Build { machine: machine(&m)?, amount: some(amount)? },
            Raw::Join { from, to } => {
                if to.is_empty() || to.iter().collect::<BTreeSet<_>>().len() < to.len() {
                    return Err(format!("{at}: tasks: to is empty or names a machine twice"));
                }
                Condition::Join { from: machine(&from)?, to: self.all(at, "machines", to, MachineId)? }
            }
            Raw::Run { machine: m, recipe, runs } => Condition::Run {
                machine: machine(&m)?,
                recipe: RecipeId(self.find(at, "recipes", &recipe)?),
                runs: some(runs)?,
            },
            Raw::Feed { machine: m, item: i } => Condition::Feed { machine: machine(&m)?, item: item(&i)? },
        })
    }
    fn all<T>(&self, at: &str, kind: &str, ids: Vec<String>, make: fn(u16) -> T) -> Result<Vec<T>, String> {
        let mut found = ids.iter().map(|id| self.find(at, kind, id)).collect::<Result<Vec<_>, _>>()?;
        found.sort_unstable();
        Ok(found.into_iter().map(make).collect())
    }
}

fn mm(cm: [i32; 3], at: &str) -> Result<Pos, String> {
    if cm.iter().any(|v| v.unsigned_abs() > 10_000) {
        return Err(format!("{at}: a measure is over 100 m"));
    }
    Ok(Pos::new(cm[0] * 10, cm[1] * 10, cm[2] * 10))
}

fn size(cm: [i32; 3], at: &str) -> Result<Pos, String> {
    if cm.iter().any(|v| *v <= 0) {
        return Err(format!("{at}: size_cm must be above 0"));
    }
    mm(cm, at)
}

/// What a machine of this kind can't work without.
fn complete(m: &Machine, e: &Entry) -> Result<(), String> {
    let has = |kind, flow| m.ports.iter().any(|p| p.kind == kind && p.flow == flow);
    let shaft = |flow| has(PortKind::Shaft, flow);
    let missing = match m.kind {
        MachineKind::Extractor if m.extracts.is_empty() => "extracts",
        MachineKind::Extractor if !(1..=TICKS_PER_MINUTE).contains(&m.extract_per_min) => "extract_per_min up to 1200",
        MachineKind::Crafter if m.power_w == 0 && shaft(Flow::In) => "power_w",
        MachineKind::Generator if m.generates_w == 0 => "generates_w",
        MachineKind::Generator if m.source.is_none() => "source",
        MachineKind::Storage if m.slots == 0 && m.tank_l == 0 => "slots or tank_l",
        MachineKind::PowerStorage if m.stores_kj == 0 || m.max_out_w == 0 => "stores_kj and max_out_w",
        MachineKind::PowerStorage if !shaft(Flow::In) || !shaft(Flow::Out) => "a shaft port in and one out",
        MachineKind::PowerStorage if m.generates_w > 0 && m.source != Some(Source::Water) => {
            "source water to fill itself"
        }
        _ if m.power_w > 0 && !shaft(Flow::In) => "a shaft port in, because it uses power",
        _ if m.generates_w > 0 && !shaft(Flow::Out) => "a shaft port out, because it makes power",
        _ if (m.source == Some(Source::Fuel)) == m.fuels.is_empty() => "fuels and source fuel together",
        _ if m.source != Some(Source::Fuel) && !m.needs.is_empty() => "to burn fuel to have needs",
        _ => return Ok(()),
    };
    e.wrong(&format!("needs {missing}"))
}

/// Every product of a recipe has its own port at every machine that makes it.
fn enough_ports(r: &Recipe, machines: &[Machine], items: &[Item]) -> Result<(), String> {
    for m in r.machines.iter().filter_map(|m| machines.get(usize::from(m.0))) {
        if !matches!(m.kind, MachineKind::Crafter | MachineKind::Special) {
            return Err(format!("recipes/{}: {} can't run recipes", r.id, m.id));
        }
        for (list, flow) in [(&r.inputs, Flow::In), (&r.outputs, Flow::Out)] {
            for kind in [PortKind::Belt, PortKind::Pipe] {
                let solid = |i: &ItemId| items.get(usize::from(i.0)).is_some_and(|i| i.form == Form::Solid);
                let need = list.iter().filter(|(i, _)| solid(i) == (kind == PortKind::Belt)).count();
                let have = m.ports.iter().filter(|p| p.kind == kind && p.flow == flow).count();
                if have < need {
                    return Err(format!("recipes/{}: needs {need} {kind:?} ports {flow:?}, {} has {have}", r.id, m.id));
                }
            }
        }
    }
    Ok(())
}

fn ticks(ms: u64, at: &str) -> Result<u32, String> {
    if ms == 0 || !ms.is_multiple_of(TICK_MS) || ms > 86_400_000 {
        return Err(format!("{at}: {ms} ms is not a multiple of {TICK_MS} ms"));
    }
    Ok((ms / TICK_MS) as u32)
}

fn ports(list: Vec<raw::Port>, at: &str) -> Result<Vec<Port>, String> {
    list.into_iter()
        .map(|p| {
            Ok(Port {
                kind: match p.kind.as_str() {
                    "belt" => PortKind::Belt,
                    "pipe" => PortKind::Pipe,
                    "shaft" => PortKind::Shaft,
                    k => return Err(format!("{at}: port kind {k}")),
                },
                flow: match p.flow.as_str() {
                    "in" => Flow::In,
                    "out" => Flow::Out,
                    f => return Err(format!("{at}: port flow {f}")),
                },
                pos: mm(p.pos_cm, at)?,
                out: match p.facing.as_str() {
                    "north" => Pos::new(0, 0, 1),
                    "east" => Pos::new(1, 0, 0),
                    "south" => Pos::new(0, 0, -1),
                    "west" => Pos::new(-1, 0, 0),
                    "up" => Pos::new(0, 1, 0),
                    "down" => Pos::new(0, -1, 0),
                    f => return Err(format!("{at}: port facing {f}")),
                },
            })
        })
        .collect()
}

/// The solid parts of a structure. Each has some room, and none reaches out of its size.
fn boxes(list: Vec<raw::Solid>, size: Pos, at: &str) -> Result<Vec<(Pos, Pos)>, String> {
    if list.len() > MOST_BOXES {
        return Err(format!("{at}: more than {MOST_BOXES} boxes"));
    }
    let good = |low: Pos, high: Pos| {
        let inside = |low: i32, high: i32, size: i32| low < high && low >= -(size / 2) && high <= size - size / 2;
        inside(low.x, high.x, size.x)
            && inside(low.z, high.z, size.z)
            && 0 <= low.y
            && low.y < high.y
            && high.y <= size.y
    };
    list.into_iter()
        .map(|b| match (mm(b.from, at)?, mm(b.to, at)?) {
            (low, high) if good(low, high) => Ok((low, high)),
            _ => Err(format!("{at}: a box is empty or reaches out of the size")),
        })
        .collect()
}

/// A splitter has its entrance south (port 0) and exits west, north, east (1 to 3).
/// A merger is the same the other way round: exit north (0), entrances west, south,
/// east (1 to 3). A gearbox joins shafts on all four sides, and a
/// pipe cross pipes. A pump takes in at the south (0) and gives out at the north (1); a shaft
/// goes in at the west (2) and can go on at the east (3).
fn junction_ports(kind: TransportKind) -> Vec<Port> {
    let side = |x: i32, z: i32, kind, flow| Port {
        kind,
        flow,
        pos: Pos::new(x * JUNCTION_MM / 2, 1000, z * JUNCTION_MM / 2),
        out: Pos::new(x, 0, z),
    };
    let (b, s) = (PortKind::Belt, PortKind::Shaft);
    match kind {
        TransportKind::Splitter | TransportKind::Sorter => {
            vec![
                side(0, -1, b, Flow::In),
                side(-1, 0, b, Flow::Out),
                side(0, 1, b, Flow::Out),
                side(1, 0, b, Flow::Out),
            ]
        }
        TransportKind::Merger => {
            vec![side(0, 1, b, Flow::Out), side(-1, 0, b, Flow::In), side(0, -1, b, Flow::In), side(1, 0, b, Flow::In)]
        }
        // In on one side, out on the other.
        TransportKind::Post => [(-1, Flow::In), (1, Flow::Out)]
            .map(|(z, flow)| Port { pos: Pos::new(0, 1000, z * POST_MM / 2), ..side(0, z, b, flow) })
            .to_vec(),
        TransportKind::Gearbox | TransportKind::Clutch => {
            [(0, -1), (-1, 0), (0, 1), (1, 0)].map(|(x, z)| side(x, z, s, Flow::Out)).to_vec()
        }
        TransportKind::Pump => {
            let p = PortKind::Pipe;
            vec![side(0, -1, p, Flow::In), side(0, 1, p, Flow::Out), side(-1, 0, s, Flow::In), side(1, 0, s, Flow::Out)]
        }
        TransportKind::PipeCross => {
            [(0, -1), (-1, 0), (0, 1), (1, 0)].map(|(x, z)| side(x, z, PortKind::Pipe, Flow::Both)).to_vec()
        }
        _ => vec![],
    }
}

fn leaf(one: Option<raw::Solid>, size: Pos, at: &str) -> Result<Option<(Pos, Pos)>, String> {
    Ok(boxes(one.into_iter().collect(), size, &format!("{at}: leaf"))?.pop())
}

/// All entries of one kind, in the order of their ids.
fn entries(files: &BTreeMap<String, Vec<u8>>, kind: &str) -> Result<Vec<(String, Entry)>, String> {
    let mut all = BTreeMap::new();
    for (name, bytes) in files.iter().filter(|(n, _)| n.split('/').next() == Some(kind)) {
        let wrong = |e: serde_json::Error| format!("{name}: {e}");
        let Once(all_of_it) = serde_json::from_slice(bytes).map_err(wrong)?;
        let list: Vec<Json> = serde_json::from_value(all_of_it).map_err(wrong)?;
        for mut fields in list {
            let Some(serde_json::Value::String(id)) = fields.remove("id") else {
                return Err(format!("{name}: an entry has no id"));
            };
            let at = format!("{kind}/{id}");
            fields.remove("note");
            if all.insert(id, Entry { at: at.clone(), fields }).is_some() {
                return Err(format!("{at}: this id exists twice"));
            }
        }
    }
    if all.len() > usize::from(u16::MAX) {
        return Err(format!("too many {kind}"));
    }
    Ok(all.into_iter().collect())
}

const KINDS: [&str; 28] = [
    "items",
    "recipes",
    "machines",
    "transports",
    "structures",
    "resources",
    "regions",
    "stages",
    "unlocks",
    "clocks",
    "rarities",
    "balance",
    "parts",
    "finds",
    "trades",
    "fare",
    "skills",
    "treatments",
    "guilds",
    "refining",
    "halls",
    "calls",
    "traits",
    "patterns",
    "components",
    "reactions",
    "habits",
    "tool_parts",
];

/// The percentages of a trade, a meal or a drink, which must give something and take something, or of a skill,
/// which only gives.
fn knack(e: &mut Entry, takes: bool) -> Result<Knack, String> {
    let knack = some_knack(e)?;
    if knack.gives_and_takes() != (true, takes) {
        return e.wrong(if takes { "must give something and take something" } else { "a skill only gives" });
    }
    Ok(knack)
}

/// The percentages of an entry, which may have none.
fn some_knack(e: &mut Entry) -> Result<Knack, String> {
    let mut knack = Knack::default();
    for (name, to) in Knack::NAMES.into_iter().zip(knack.numbers_mut()) {
        if let Some(pct) = e.maybe(name)? {
            *to = pct;
            // a bag never gets smaller than the usual one, and two trades still fit a message
            let range = if name == "bag_pct" { 100..=250 } else { 50..=300 };
            if !range.contains(&pct) {
                return e.wrong("a percentage is out of range");
            }
        }
    }
    Ok(knack)
}

/// What a skill changes at each grade: `grows` adds so many points to a percentage with every grade.
fn grown_knacks(e: &mut Entry) -> Result<[Knack; GRADES as usize + 1], String> {
    let first = some_knack(e)?;
    let grows: BTreeMap<String, i32> = e.or("grows")?;
    if grows.keys().any(|name| !Knack::NAMES.contains(&name.as_str())) {
        return e.wrong("grows in something unknown");
    }
    let mut all = [first; GRADES as usize + 1];
    for (knack, grade) in all.iter_mut().zip(0i32..) {
        for (name, pct) in Knack::NAMES.into_iter().zip(knack.numbers_mut()) {
            let now = i64::from(*pct) + i64::from(grows.get(name).copied().unwrap_or(0)) * i64::from(grade);
            let least = if name == "bag_pct" { 100 } else { 50 };
            if !(least..=300).contains(&now) {
                return e.wrong("grows out of range");
            }
            *pct = now as u32;
        }
    }
    Ok(all)
}

/// The id of a skill, its ring if it is given, the lists of those before it, and the one it excludes.
type Threads = (String, Option<u8>, Vec<Vec<String>>, Option<String>);

/// Ties the skills to those they need. What one needs lies further in, so that nothing hangs on itself.
fn weave(skills: &mut [Skill], webs: Vec<Threads>) -> Result<(), String> {
    let places: BTreeMap<String, usize> = skills.iter().enumerate().map(|(i, s)| (s.id.clone(), i)).collect();
    for (own, (id, _, before, not_with)) in webs.iter().enumerate() {
        for list in before {
            let mut group = vec![];
            for other in list {
                let of = |o: &&usize| {
                    let (a, b) = (&skills[**o], &skills[own]);
                    b.is_of(a.branch) || a.with.is_some_and(|w| b.is_of(w))
                };
                let Some(place) = places.get(other).filter(of) else {
                    return Err(format!("skills/{id}: needs {other}, no skill of its branch"));
                };
                group.push(skills[*place].number);
            }
            if !list.iter().any(|o| skills[places[o]].stage <= skills[own].stage) {
                return Err(format!("skills/{id}: comes earlier than what it needs"));
            }
            skills[own].needs.push(group);
        }
        if let Some(other) = not_with {
            let mutual = |o: &&usize| webs[**o].3.as_ref() == Some(id) && **o != own;
            let Some(place) = places.get(other).filter(mutual) else {
                return Err(format!("skills/{id}: not_with {other}, which doesn't say so of it"));
            };
            skills[own].not_with = Some(skills[*place].number);
        }
    }
    // From the middle outwards: whatever never gets a ring hangs on itself.
    for _ in 0..skills.len() {
        for (own, (_, given, before, _)) in webs.iter().enumerate() {
            let ring = |list: &Vec<String>| list.iter().map(|o| skills[places[o]].ring).collect::<Vec<u8>>();
            let rings: Vec<Vec<u8>> = before.iter().map(ring).collect();
            if rings.iter().flatten().all(|r| *r > 0) {
                let least = |list: &Vec<u8>| list.iter().max().copied().unwrap_or(0);
                let inner = rings.iter().map(least).max().unwrap_or(0);
                skills[own].ring = given.unwrap_or(inner + 1).max(inner + 1);
            }
        }
    }
    let astray = |own: &usize| skills[*own].ring == 0 || webs[*own].1.is_some_and(|given| given != skills[*own].ring);
    let lost: Vec<&str> = (0..webs.len()).filter(astray).map(|own| webs[own].0.as_str()).collect();
    match lost.is_empty() {
        true => Ok(()),
        false => Err(format!("skills/{}: needs one that lies no further in", lost.join(", "))),
    }
}

impl Content {
    /// Reads a content folder, for example `content/data`.
    pub fn load(folder: &Path) -> Result<Self, String> {
        let mut files = BTreeMap::new();
        let read = |path: &Path| std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()));
        let list = |path: &Path| -> Result<Vec<std::path::PathBuf>, String> {
            let dir = std::fs::read_dir(path).map_err(|e| format!("{}: {e}", path.display()))?;
            dir.map(|e| e.map(|e| e.path()).map_err(|e| e.to_string())).collect()
        };
        files.insert("format.json".to_string(), read(&folder.join("format.json"))?);
        for path in list(folder)?.into_iter().filter(|p| p.is_dir()) {
            let kind = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            for file in list(&path)?.into_iter().filter(|f| f.extension().is_some_and(|e| e == "json")) {
                let name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
                files.insert(format!("{kind}/{name}"), read(&file)?);
            }
        }
        Self::from_files(&files)
    }

    /// Reads content from memory: file name with folder, and bytes.
    pub fn from_files(files: &BTreeMap<String, Vec<u8>>) -> Result<Self, String> {
        let format: serde_json::Value = files
            .get("format.json")
            .and_then(|b| serde_json::from_slice(b).ok())
            .ok_or("format.json is missing or not JSON")?;
        if format != serde_json::json!({"format": 1}) {
            return Err("format.json: this program reads format 1".into());
        }
        let mut hashed = Vec::new();
        for (name, bytes) in files {
            for part in [name.as_bytes(), bytes] {
                hashed.extend_from_slice(&(part.len() as u64).to_le_bytes());
                hashed.extend_from_slice(part);
            }
            let kind = name.split('/').next().unwrap_or_default();
            if name != "format.json" && !KINDS.contains(&kind) {
                return Err(format!("{name}: {kind} is not a kind of format 1"));
            }
        }
        let mut raw = BTreeMap::new();
        let mut names = Names(BTreeMap::new());
        let mut titles = BTreeMap::new();
        for kind in KINDS {
            let list = entries(files, kind)?;
            let title = |(id, e): &(String, Entry)| e.fields.get("name").and_then(|n| n.as_str()).unwrap_or(id).into();
            titles.insert(kind, list.iter().map(title).collect());
            names.0.insert(kind, list.iter().enumerate().map(|(i, (id, _))| (id.clone(), i as u16)).collect());
            raw.insert(kind, list);
        }
        let mut each = |kind: &str| raw.remove(kind).unwrap_or_default();
        let n = &names;
        let stage = |e: &mut Entry| -> Result<StageId, String> {
            let id: String = e.need("stage")?;
            Ok(StageId(n.find(&e.at, "stages", &id)?))
        };
        let amounts = |e: &mut Entry, field: &str| -> Result<Amounts, String> {
            let list = e.maybe::<Vec<raw::Amount>>(field)?.unwrap_or_default();
            n.amounts(&e.at, list)
        };

        let mut items = Vec::new();
        for (id, mut e) in each("items") {
            let mut item = Item {
                id,
                name: e.need("name")?,
                form: match e.need::<String>("form")?.as_str() {
                    "solid" => Form::Solid,
                    "liquid" => Form::Liquid,
                    "gas" => Form::Gas,
                    f => return e.wrong(&format!("form {f}")),
                },
                stack: e.or("stack")?,
                color: 0,
                stage: stage(&mut e)?,
                raw: e.or("raw")?,
                felled: e.falls_after()?,
                value: e.or("value")?,
                tool: match e.maybe::<raw::Tool>("tool")? {
                    Some(t) if t.level > 0 && (10..=1000).contains(&t.pace_pct) => {
                        Some(Tool { kind: tool_kind(&e, &t.kind)?, level: t.level, pace_pct: t.pace_pct })
                    }
                    Some(_) => return e.wrong("tool needs a level and a pace from 10 to 1000"),
                    None => None,
                },
                by_tool: match e.maybe::<raw::ByTool>("by_tool")? {
                    Some(t) => {
                        let without = ItemId(n.find(&e.at, "items", &t.without)?);
                        Some(ByTool { kind: tool_kind(&e, &t.kind)?, level: t.level, without })
                    }
                    None => None,
                },
            };
            if (item.form == Form::Solid) != (item.stack > 0) {
                return e.wrong("solid items need a stack, others have none");
            }
            if e.fields.contains_key("color") != (item.form == Form::Liquid) {
                return e.wrong("liquids need a color, others have none");
            }
            if item.form == Form::Liquid {
                let text: String = e.need("color")?;
                let hex =
                    text.strip_prefix('#').filter(|h| h.len() == 6 && !h.contains(|c| !"0123456789abcdef".contains(c)));
                match hex.and_then(|h| u32::from_str_radix(h, 16).ok()) {
                    Some(color) => item.color = color,
                    None => return e.wrong("color must be like #1e90ff"),
                }
            }
            e.skip(&["category", "description", "tags", "rarity", "disposable"]);
            e.done()?;
            items.push(item);
        }

        for i in &items {
            let without = i.by_tool.and_then(|t| items.get(usize::from(t.without.0)));
            if without.is_some_and(|w| w.form != Form::Solid || w.by_tool.is_some()) {
                return Err(format!("{}: what comes loose without a tool must be solid and need none", i.id));
            }
        }

        // Whatever goes through hands, bags or belts to be handed in.
        let solid = |at: &str, item: ItemId| match items.get(usize::from(item.0)) {
            Some(i) if i.form != Form::Solid => Err(format!("{at}: {} must be solid", i.id)),
            _ => Ok(item),
        };
        let all_solid = |at: &str, list: Amounts| -> Result<Amounts, String> {
            list.iter().try_for_each(|(i, _)| solid(at, *i).map(|_| ()))?;
            Ok(list)
        };
        let price = |e: &mut Entry, field: &str| amounts(e, field).and_then(|list| all_solid(&e.at, list));

        let mut recipes = Vec::new();
        for (id, mut e) in each("recipes") {
            let machines = e.need("machines")?;
            let recipe = Recipe {
                id,
                stage: stage(&mut e)?,
                machines: n.all(&e.at, "machines", machines, MachineId)?,
                inputs: amounts(&mut e, "inputs")?,
                outputs: amounts(&mut e, "outputs")?,
                ticks: ticks(e.need("duration_ms")?, &e.at)?,
                by_hand: e.or("by_hand")?,
                hand_at: match e.maybe::<String>("hand_at")? {
                    Some(name) => Some(MachineId(n.find(&e.at, "machines", &name)?)),
                    None => None,
                },
                region: e.maybe::<String>("region")?.map(|id| n.find(&e.at, "regions", &id)).transpose()?,
                from_mm: e.maybe::<u16>("from_m")?.map(|m| i32::from(m) * 1000),
                power_w: e.maybe("power_w")?,
            };
            if recipe.by_hand && (recipe.region.is_some() || recipe.from_mm.is_some()) {
                return e.wrong("region, from_m: not for hands");
            }
            if recipe.inputs.is_empty() || recipe.outputs.is_empty() || recipe.machines.is_empty() {
                return e.wrong("needs machines, inputs and outputs");
            }
            e.skip(&["name", "alternate"]);
            e.done()?;
            recipes.push(recipe);
        }

        let mut machines = Vec::new();
        for (id, mut e) in each("machines") {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct RawLeftover {
                item: String,
                amount: u32,
                per_fuel: u32,
            }
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct RawFuel {
                item: String,
                duration_ms: u64,
                #[serde(default)]
                leaves: Vec<RawLeftover>,
            }
            let mut fuels = Vec::new();
            for f in e.or::<Vec<RawFuel>>("fuels")? {
                let item = ItemId(n.find(&e.at, "items", &f.item)?);
                let mut leaves = Vec::new();
                for l in f.leaves {
                    if l.amount == 0 || l.per_fuel == 0 {
                        return e.wrong("leaves: amount and per_fuel must be above 0");
                    }
                    let item = ItemId(n.find(&e.at, "items", &l.item)?);
                    leaves.push(Leftover { item, amount: l.amount, per_fuel: l.per_fuel });
                }
                fuels.push(Fuel { item, ticks: ticks(f.duration_ms, &e.at)?, leaves });
            }
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct RawNeed {
                item: String,
                per_min: u32,
            }
            let mut needs = Vec::new();
            for f in e.or::<Vec<RawNeed>>("needs")? {
                if f.per_min == 0 {
                    return e.wrong("needs: per_min must be above 0");
                }
                let item = ItemId(n.find(&e.at, "items", &f.item)?);
                if needs.iter().any(|(i, _)| *i == item) || fuels.iter().any(|f| f.item == item) {
                    return e.wrong(&format!("needs: {} is there twice, or a fuel", f.item));
                }
                needs.push((item, f.per_min));
            }
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct RawTier {
                name: String,
                stage: String,
                speed_pct: u32,
                power_pct: u32,
                build_cost: Vec<raw::Amount>,
                key_part: Option<String>,
            }
            let mut tiers: Vec<Tier> = Vec::new();
            for t in e.or::<Vec<RawTier>>("tiers")? {
                if t.speed_pct <= tiers.last().map_or(100, |t| t.speed_pct) || t.speed_pct > 10_000 {
                    return e.wrong("tiers: speed_pct must be above the tier before, and at most 10000");
                }
                if !(1..=10_000).contains(&t.power_pct) {
                    return e.wrong("tiers: power_pct is out of range");
                }
                let key_part = t.key_part.map(|id| solid(&e.at, ItemId(n.find(&e.at, "items", &id)?))).transpose()?;
                tiers.push(Tier {
                    name: t.name,
                    stage: StageId(n.find(&e.at, "stages", &t.stage)?),
                    speed_pct: t.speed_pct,
                    power_pct: t.power_pct,
                    build_cost: all_solid(&e.at, n.amounts(&e.at, t.build_cost)?)?,
                    key_part,
                });
            }
            let extracts = e.or("extracts")?;
            let speed_curve: Vec<(u32, u32)> = e.or("speed_curve")?;
            let rising = speed_curve.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 <= w[1].1);
            let from_nothing = speed_curve.iter().any(|(speed, power)| *speed == 0 || !(1..=10_000).contains(power));
            if !speed_curve.is_empty() && (!rising || from_nothing || !speed_curve.contains(&(100, 100))) {
                return e.wrong("speed_curve has to rise from above 0 through [100, 100]");
            }
            let floods = match e.maybe::<raw::Flood>("floods")? {
                None => None,
                Some(f) => {
                    let item = ItemId(n.find(&e.at, "items", &f.item)?);
                    if !(1..=1000).contains(&f.litres_per_item) || !(0..=10_000).contains(&f.deep_cm) {
                        return e.wrong("floods: litres_per_item from 1 to 1000, deep_cm up to 10000");
                    }
                    Some(Flood { item, litres_per_item: f.litres_per_item, deep_mm: f.deep_cm * 10 })
                }
            };
            let hall: Option<[u8; 3]> = e.maybe("hall")?;
            let machine = Machine {
                id,
                kind: match e.need::<String>("kind")?.as_str() {
                    "extractor" => MachineKind::Extractor,
                    "crafter" => MachineKind::Crafter,
                    "generator" => MachineKind::Generator,
                    "storage" => MachineKind::Storage,
                    "power_storage" => MachineKind::PowerStorage,
                    "special" => MachineKind::Special,
                    k => return e.wrong(&format!("kind {k}")),
                },
                stage: stage(&mut e)?,
                size: size(e.need("size_cm")?, &e.at)?,
                ports: ports(e.need("ports")?, &e.at)?,
                build_cost: price(&mut e, "build_cost")?,
                power_w: e.or("power_w")?,
                generates_w: e.or("generates_w")?,
                source: match e.maybe::<String>("source")?.as_deref() {
                    None => None,
                    Some("fuel") => Some(Source::Fuel),
                    Some("water") => Some(Source::Water),
                    Some("wind") => Some(Source::Wind),
                    Some("animal") => Some(Source::Animal),
                    Some(s) => return e.wrong(&format!("source {s}")),
                },
                fuels,
                needs,
                extracts: n.all(&e.at, "resources", extracts, ResourceId)?,
                extract_per_min: e.or("extract_per_min")?,
                floods,
                warms: match e.maybe::<raw::Warmth>("warms")? {
                    None => None,
                    Some(w) => {
                        let pct = 10..=400;
                        let fits = pct.contains(&w.cold_pct) && pct.contains(&w.hot_pct) && w.cold_pct < w.hot_pct;
                        if !fits || !(1..=3600).contains(&w.seconds) {
                            return e.wrong("warms: 1 to 3600 seconds, cold_pct below hot_pct, both 10 to 400");
                        }
                        Some(Warmth { ticks: w.seconds * 20, cold_pct: w.cold_pct, hot_pct: w.hot_pct })
                    }
                },
                neighbours: match e.maybe::<raw::Neighbours>("neighbours")? {
                    None => None,
                    Some(b) => {
                        let fits = !b.kinds.is_empty() && (1..=4).contains(&b.most) && (0..=2000).contains(&b.reach_cm);
                        if !fits || b.speed_pct == 0 || b.speed_pct.saturating_mul(b.most) > 90 {
                            return e.wrong("neighbours: kinds, 1 to 4 of them, 90 percent in all, reach_cm to 2000");
                        }
                        let kinds = n.all(&e.at, "machines", b.kinds, MachineId)?;
                        Some(Neighbours { kinds, speed_pct: b.speed_pct, most: b.most, reach_mm: b.reach_cm * 10 })
                    }
                },
                high: match e.maybe::<raw::High>("high")? {
                    None => None,
                    Some(h) if (1..=2000).contains(&h.from_m) && (1..=50).contains(&h.speed_pct) => {
                        Some(High { from_mm: h.from_m * 1000, speed_pct: h.speed_pct })
                    }
                    Some(_) => return e.wrong("high: from_m to 2000, speed_pct 1 to 50"),
                },
                speed_curve,
                slots: e.or("slots")?,
                tank_l: e.or("tank_l")?,
                stores_kj: e.or("stores_kj")?,
                max_in_w: e.or("max_in_w")?,
                max_out_w: e.or("max_out_w")?,
                upkeep_range_mm: e.or::<u32>("upkeep_range_cm")?.saturating_mul(10),
                gives_for_worth: e
                    .maybe::<String>("gives_for_worth")?
                    .map(|i| n.find(&e.at, "items", &i).map(ItemId))
                    .transpose()?,
                serves: e.or("serves")?,
                pattern: e.or("pattern")?,
                farm: e.or("farm")?,
                loudness: e.or("loudness")?,
                hall: hall.unwrap_or_default(),
                tiers,
            };
            if machine.ports.len() > 255 {
                return e.wrong("more than 255 ports");
            }
            complete(&machine, &e)?;
            let works = matches!(machine.kind, MachineKind::Crafter | MachineKind::Generator);
            if hall.is_some_and(|h| !works || h == [0; 3] || h.iter().any(|likes| *likes > crate::LIKES_MOST)) {
                return e.wrong("hall: only what makes goods or force, and 0 to 3 of each");
            }
            if (machine.warms.is_some() || machine.neighbours.is_some()) && machine.kind != MachineKind::Crafter {
                return e.wrong("warms, neighbours: only for a crafter");
            }
            if machine.high.is_some() && machine.source != Some(Source::Wind) {
                return e.wrong("high: only for what the wind drives");
            }
            if let Some(gift) = machine.gives_for_worth {
                let solid = items.get(usize::from(gift.0)).is_some_and(|i| i.form == Form::Solid);
                if machine.kind != MachineKind::Storage || machine.slots == 0 || !solid {
                    return e.wrong("gives_for_worth: only a storage with slots, and a solid");
                }
            }
            if machine.serves && (machine.kind != MachineKind::Storage || machine.slots == 0) {
                return e.wrong("serves: only a storage with slots");
            }
            if let Some(flood) = &machine.floods {
                let form = |i: ItemId| items.get(usize::from(i.0)).map(|i| i.form);
                let pipe = machine.ports.iter().any(|p| p.kind == PortKind::Pipe && p.flow == Flow::Out);
                let digs = machine.kind == MachineKind::Extractor;
                if !digs || !pipe || form(flood.item) != Some(Form::Liquid) {
                    return e.wrong("floods: only a machine that digs, with a liquid and a pipe port out");
                }
            }
            e.skip(&["name", "description", "min_w", "max_w"]);
            e.done()?;
            machines.push(machine);
        }
        recipes.iter().try_for_each(|r| enough_ports(r, &machines, &items))?;

        let mut transports = Vec::new();
        for (id, mut e) in each("transports") {
            let kind = match e.need::<String>("kind")?.as_str() {
                "belt" => TransportKind::Belt,
                "lift" => TransportKind::Lift,
                "splitter" => TransportKind::Splitter,
                "merger" => TransportKind::Merger,
                "sorter" => TransportKind::Sorter,
                "pipe" => TransportKind::Pipe,
                "pump" => TransportKind::Pump,
                "shaft" => TransportKind::Shaft,
                "gearbox" => TransportKind::Gearbox,
                "clutch" => TransportKind::Clutch,
                "cart" => TransportKind::Cart,
                "rail" => TransportKind::Rail,
                "boat" => TransportKind::Boat,
                "mount" => TransportKind::Mount,
                "hand_cart" => TransportKind::HandCart,
                "pipe_cross" => TransportKind::PipeCross,
                "post" => TransportKind::Post,
                "skiff" => TransportKind::Skiff,
                "hound" => TransportKind::Hound,
                "lever" => TransportKind::Lever,
                "sensor" => TransportKind::Sensor,
                "gate" => TransportKind::Gate,
                "steam_wagon" => TransportKind::SteamWagon,
                "airship" => TransportKind::Airship,
                k => return e.wrong(&format!("kind {k}")),
            };
            let per_min: u32 = e.or("per_min")?;
            if per_min > 0 && !TICKS_PER_MINUTE.is_multiple_of(per_min) {
                return e.wrong("per_min must divide 1200");
            }
            use TransportKind::{Belt, Lift, Merger, Post, Sorter, Splitter};
            if per_min == 0 && matches!(kind, Belt | Lift | Splitter | Merger | Sorter | Post) {
                return e.wrong("needs per_min");
            }
            let own = ports(e.or("ports")?, &e.at)?;
            let small = |cm: Option<u32>| cm.unwrap_or(0).min(1_000_000) * 10;
            let transport = Transport {
                id,
                kind,
                stage: stage(&mut e)?,
                build_cost: price(&mut e, "build_cost")?,
                cost_per_mm: small(e.maybe("cost_per_cm")?),
                max_length_mm: small(e.maybe("max_length_cm")?),
                max_slope_pct: e.or("max_slope_pct")?,
                gap_ticks: TICKS_PER_MINUTE.checked_div(per_min).unwrap_or(0),
                max_power_w: e.or("max_power_w")?,
                power_w: e.or("power_w")?,
                litres_per_min: e.or("litres_per_min")?,
                lift_mm: small(e.maybe("lift_cm")?),
                rules_per_exit: e.or("rules_per_exit")?,
                speed_mm_per_s: small(e.maybe("speed_cm_per_s")?),
                tank_l: e.or("tank_l")?,
                slots: e.or("slots")?,
                priority: e.or("priority")?,
                fuels: {
                    #[derive(Deserialize)]
                    #[serde(deny_unknown_fields)]
                    struct Burns {
                        item: String,
                        duration_ms: u64,
                    }
                    let mut fuels = Vec::new();
                    for f in e.or::<Vec<Burns>>("fuels")? {
                        let item = ItemId(n.find(&e.at, "items", &f.item)?);
                        fuels.push(Fuel { item, ticks: ticks(f.duration_ms, &e.at)?, leaves: vec![] });
                    }
                    fuels
                },
                ports: if own.is_empty() { junction_ports(kind) } else { own },
                size: match kind {
                    k if k == Post || k.is_signal() => Pos::new(POST_MM, JUNCTION_MM, POST_MM),
                    _ => Pos::new(JUNCTION_MM, JUNCTION_MM, JUNCTION_MM),
                },
            };
            let pumps = transport.litres_per_min >= 60 && transport.power_w > 0 && transport.lift_mm > 0;
            if matches!(kind, TransportKind::SteamWagon | TransportKind::Airship) != !transport.fuels.is_empty() {
                return e.wrong("fuels belong to a steam_wagon, and it needs them");
            }
            if kind == TransportKind::Pipe && transport.litres_per_min < 60 {
                return e.wrong("a pipe needs litres_per_min from 60");
            }
            if kind == TransportKind::Pump && !pumps {
                return e.wrong("a pump needs litres_per_min from 60, power_w and lift_cm");
            }
            e.skip(&["name", "description"]);
            e.done()?;
            transports.push(transport);
        }

        let mut structures = Vec::new();
        for (id, mut e) in each("structures") {
            let size = size(e.need("size_cm")?, &e.at)?;
            let upkeep: Vec<raw::Upkeep> = e.or("upkeep")?;
            let upkeep = upkeep.into_iter().map(|u| raw::Amount::of(u.item, u.per_day)).collect();
            let kind: String = e.or("kind")?;
            let hall: Option<[u8; 3]> = e.maybe("hall")?;
            if hall.is_some_and(|h| h == [0; 3] || h.iter().any(|pct| *pct > 100))
                || hall.is_some() && !matches!(kind.as_str(), "wall" | "gate" | "roof" | "floor")
            {
                return e.wrong("hall: only a wall, gate, roof or floor, and 0 to 100 percent of each");
            }
            structures.push(Structure {
                id,
                stage: stage(&mut e)?,
                size,
                boxes: boxes(e.or("boxes_cm")?, size, &e.at)?,
                leaf: leaf(e.maybe("leaf_cm")?, size, &e.at)?,
                build_cost: price(&mut e, "build_cost")?,
                health: e.or("health")?,
                upkeep: all_solid(&e.at, n.amounts(&e.at, upkeep)?)?,
                climb: kind == "ladder",
                raised: matches!(kind.as_str(), "floor" | "stairs" | "wall" | "gate" | "roof"),
                hall,
                covers: matches!(kind.as_str(), "roof" | "floor"),
                defends: ["wall", "gate", "trap", "alarm"].contains(&kind.as_str()),
            });
            e.skip(&["name", "description"]);
            e.done()?;
        }

        let mut resources = Vec::new();
        for (id, mut e) in each("resources") {
            let item: String = e.need("item")?;
            let purity_pct: Vec<u16> = e.need("purity_pct")?;
            if purity_pct.is_empty() || purity_pct.iter().any(|p| !(1..=1000).contains(p)) {
                return e.wrong("purity_pct needs numbers from 1 to 1000");
            }
            resources.push(Resource {
                id,
                item: ItemId(n.find(&e.at, "items", &item)?),
                basic: e.need("basic")?,
                purity_pct,
                felled: e.falls_after()?,
                seen_m: e.maybe("seen_m")?.unwrap_or(35),
                lode: e.or("lode")?,
            });
            e.skip(&["name"]);
            e.done()?;
        }

        let mut stages = Vec::new();
        for (id, mut e) in each("stages") {
            stages.push(Stage { id, order: e.need("order")?, delivery: price(&mut e, "delivery")? });
            e.skip(&["name", "description", "planned_hours"]);
            e.done()?;
        }

        let mut unlocks = Vec::new();
        for (id, mut e) in each("unlocks") {
            let mut gives: BTreeMap<String, Vec<String>> = e.need("gives")?;
            // whose picture stands for it, for the menus
            if let Some(like) = e.maybe::<String>("like")?.filter(|like| !gives.values().flatten().any(|g| g == like)) {
                return e.wrong(&format!("like: it doesn't give {like}"));
            }
            let mut take = |kind: &str| gives.remove(kind).unwrap_or_default();
            let (r, m, t, s) = (take("recipes"), take("machines"), take("transports"), take("structures"));
            let needs = e.or("needs")?;
            let tasks: Vec<Vec<raw::Condition>> = e.or("tasks")?;
            if tasks.len() > 32 || tasks.iter().any(Vec::is_empty) {
                return e.wrong("tasks: at most 32, each with a condition");
            }
            let task = |t: Vec<_>| t.into_iter().map(|c| n.condition(&e.at, c)).collect::<Result<Vec<_>, _>>();
            let tasks = tasks.into_iter().map(task).collect::<Result<Vec<_>, _>>()?;
            unlocks.push(Unlock {
                id,
                stage: stage(&mut e)?,
                how: match e.need::<String>("how")?.as_str() {
                    "start" => How::Start,
                    "milestone" => How::Milestone,
                    "research" => How::Research,
                    "found" => How::Found,
                    h => return e.wrong(&format!("how {h}")),
                },
                order: e.or("order")?,
                cost: price(&mut e, "cost")?,
                needs: n.all(&e.at, "unlocks", needs, UnlockId)?,
                recipes: n.all(&e.at, "recipes", r, RecipeId)?,
                machines: n.all(&e.at, "machines", m, MachineId)?,
                transports: n.all(&e.at, "transports", t, TransportId)?,
                structures: n.all(&e.at, "structures", s, StructureId)?,
                tasks,
            });
            if let Some(kind) = gives.keys().next() {
                return e.wrong(&format!("gives: {kind} is not a kind it can give"));
            }
            e.skip(&["name", "description"]);
            e.done()?;
        }

        let mut regions = Vec::new();
        for (id, mut e) in each("regions") {
            let favours: Option<raw::Favours> = e.maybe("favours")?;
            let (kinds, speed_pct) = favours.map_or((vec![], 0), |f| (f.machines, f.speed_pct));
            if !kinds.is_empty() && !(1..=50).contains(&speed_pct) {
                return e.wrong("favours: speed_pct is 1 to 50");
            }
            let favours = n.all(&e.at, "machines", kinds, MachineId)?;
            let works = |m: &MachineId| {
                let kind = machines.get(usize::from(m.0)).map(|m| m.kind);
                matches!(kind, Some(MachineKind::Crafter | MachineKind::Extractor))
            };
            if let Some(other) = favours.iter().find(|m| !works(m)) {
                let id = &machines[usize::from(other.0)].id;
                return e.wrong(&format!("favours: only what works by itself, not {id}"));
            }
            regions.push(Region { id, favours, speed_pct });
        }

        let mut clocks = Vec::new();
        for (id, mut e) in each("clocks") {
            let [x, z]: [i32; 2] = e.need("at_m")?;
            let clock = Clock {
                id,
                stage: stage(&mut e)?,
                x: x.saturating_mul(1000),
                z: z.saturating_mul(1000),
                reach_mm: e.need::<u32>("reach_m")?.saturating_mul(1000),
                strength_pct: e.need("strength_pct")?,
                goods: price(&mut e, "goods")?,
            };
            if x.unsigned_abs().max(z.unsigned_abs()) > 100_000 || clock.goods.is_empty() {
                return e.wrong("needs goods and a place in the world");
            }
            if !(1..=1000).contains(&clock.strength_pct) || !(1000..=10_000_000).contains(&clock.reach_mm) {
                return e.wrong("reach or strength is out of range");
            }
            let region: String = e.need("region")?;
            n.find(&e.at, "regions", &region)?;
            e.skip(&["name"]);
            e.done()?;
            clocks.push(clock);
        }

        let mut finds = Vec::new();
        for (id, mut e) in each("finds") {
            let find = FindKind {
                id,
                parts: e.need("parts")?,
                drawings: e.need("drawings")?,
                stays_minutes: e.need("stays_minutes")?,
            };
            let gives = find.parts.saturating_add(find.drawings);
            if !(1..=100).contains(&gives) || !(1..=10_000).contains(&find.stays_minutes) {
                return e.wrong("parts, drawings or stays_minutes is out of range");
            }
            e.skip(&["name", "description"]);
            e.done()?;
            finds.push(find);
        }

        let mut calls = Vec::new();
        for (id, mut e) in each("calls") {
            let wants: String = e.need("wants")?;
            let call = CallKind {
                id,
                wants: ItemId(n.find(&e.at, "items", &wants)?),
                amount: e.need("amount")?,
                drawings: e.need("drawings")?,
                parts: e.need("parts")?,
                coins: e.need("coins")?,
                gift_parts: e.need("gift_parts")?,
                stays_minutes: e.need("stays_minutes")?,
                pauses_raids: e.or("pauses_raids")?,
            };
            let sizes = [call.drawings, call.parts, call.gift_parts];
            if sizes.iter().any(|n| *n > 100) || call.coins > 1_000_000 {
                return e.wrong("the prize or the gift is out of range");
            }
            if !(1..=100_000).contains(&call.amount) || !(1..=10_000).contains(&call.stays_minutes) {
                return e.wrong("amount or stays_minutes is out of range");
            }
            e.skip(&["name", "description"]);
            e.done()?;
            calls.push(call);
        }

        let mut parts = Vec::new();
        for (id, mut e) in each("parts") {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Fit {
                machine: String,
                from_tier: u8,
            }
            let item = ItemId(n.find(&e.at, "items", &id)?);
            let slot = e.need::<String>("slot")?;
            let of_engine = slot == "works";
            let slot = match slot.as_str() {
                // An engine or a wheel has only this one.
                "tool" | "works" => 0,
                "drive" => 1,
                "mount" => 2,
                "boost" => PART_SLOTS as u8,
                s => return e.wrong(&format!("slot {s}")),
            };
            let mut fits = Vec::new();
            for f in e.need::<Vec<Fit>>("fits")? {
                fits.push((MachineId(n.find(&e.at, "machines", &f.machine)?), f.from_tier));
            }
            let part = SlotPart {
                item,
                slot,
                fits,
                speed_pct: e.maybe("speed_pct")?.unwrap_or(100),
                power_pct: e.maybe("power_pct")?.unwrap_or(100),
                free_run_every: e.maybe("free_run_every")?.unwrap_or(0),
                max_setting_pct: e.maybe("max_setting_pct")?.unwrap_or(0),
                by_product_pct: e.maybe("by_product_pct")?.unwrap_or(100),
                buffer_pct: e.maybe("buffer_pct")?.unwrap_or(100),
                pull_pct: e.maybe("key_part_pull_pct")?.unwrap_or(100),
                bell: e.or("bell")?,
                output_pct: e.maybe("output_pct")?.unwrap_or(100),
                fuel_time_pct: e.maybe("fuel_time_pct")?.unwrap_or(100),
                supply: match e.maybe::<raw::Supply>("supply")? {
                    None => None,
                    Some(s) if !(1..=60).contains(&s.per_min) => return e.wrong("supply: per_min from 1 to 60"),
                    Some(s) => Some((solid(&e.at, ItemId(n.find(&e.at, "items", &s.item)?))?, s.per_min)),
                },
            };
            let more = [part.buffer_pct, part.pull_pct, part.output_pct, part.fuel_time_pct];
            if more.iter().any(|p| !(10..=1000).contains(p))
                || part.by_product_pct > 200
                || !part.buffer_pct.is_multiple_of(100)
            {
                return e.wrong("by_product_pct up to 200, buffer_pct whole hundreds, the others from 10 to 1000");
            }
            if !of_engine && (part.output_pct, part.fuel_time_pct) != (100, 100) {
                return e.wrong("output_pct, fuel_time_pct: only in the slot works");
            }
            let percent = 1..=1000;
            if !percent.contains(&part.speed_pct) || !percent.contains(&part.power_pct) || part.free_run_every == 1 {
                return e.wrong("speed_pct, power_pct or free_run_every is out of range");
            }
            let plain = (part.speed_pct, part.power_pct, part.free_run_every, part.max_setting_pct) == (100, 100, 0, 0)
                && more == [100; 4]
                && (part.by_product_pct, part.bell, part.supply) == (100, false, None);
            if usize::from(part.slot) == PART_SLOTS && !plain {
                return e.wrong("a boost part has no effects of its own");
            }
            e.done()?;
            parts.push(part);
        }
        parts.sort_by_key(|p| p.item);
        for (i, p) in parts.iter().enumerate() {
            let shares = |q: &&SlotPart| {
                let eats = p.supply.zip(q.supply).is_some_and(|(a, b)| a.0 == b.0);
                eats && p.slot != q.slot && p.fits.iter().any(|f| q.fits.iter().any(|g| f.0 == g.0))
            };
            if let Some(q) = parts[..i].iter().find(shares) {
                let name = |p: &SlotPart| items[usize::from(p.item.0)].id.clone();
                return Err(format!("parts/{}: eats the same as {} beside it", name(p), name(q)));
            }
        }

        let mut trades = Vec::new();
        for (id, mut e) in each("trades") {
            let Some(trade) = Trade::from_id(&id) else { return e.wrong("is not a trade") };
            let knack = knack(&mut e, true)?;
            e.skip(&["name", "description"]);
            e.done()?;
            trades.push((trade, knack));
        }
        trades.sort_by_key(|t| t.0);

        let mut fare = Vec::new();
        for (id, mut e) in each("fare") {
            let item = n.all(&e.at, "items", vec![id], ItemId)?[0];
            let drink = e.or("drink")?;
            let (food, water): (u8, u8) = (e.or("food")?, e.or("water")?);
            if food > 100 || water > 100 {
                return e.wrong("food, water: 0 to 100");
            }
            let knack = knack(&mut e, true)?;
            e.done()?;
            fare.push(Fare { item, drink, food, water, knack });
        }
        fare.sort_by_key(|f| f.item);

        let mut skills = Vec::new();
        let mut webs = Vec::new();
        for (id, mut e) in each("skills") {
            let number: u8 = e.need("number")?;
            let branches: [Option<String>; 2] = [Some(e.need("branch")?), e.maybe("with")?];
            let place = |b: &String| BRANCHES.iter().position(|name| name == b).map(|n| n as u8);
            let [Some(branch), with] = branches.each_ref().map(|b| b.as_ref().map(place)) else { unreachable!() };
            let (Some(branch), with) = (branch, with.flatten()) else { return e.wrong("is of no branch") };
            if branches[1].is_some() && with.is_none_or(|w| w == branch) {
                return e.wrong("with is no second branch");
            }
            let stage: String = e.need("stage")?;
            let stage = n.all(&e.at, "stages", vec![stage], StageId)?[0];
            let stage = stages[usize::from(stage.0)].order;
            let rank: u8 = e.maybe("rank")?.unwrap_or(if with.is_some() { 2 } else { 1 });
            if !(1..=250).contains(&number) || !(1..=RANKS).contains(&rank) {
                return e.wrong("number or rank is out of range");
            }
            // `needs`: the one before it, where there is only one. `one_of`: one of each of these lists.
            let one: Option<String> = e.maybe("needs")?;
            let mut before: Vec<Vec<String>> = e.or("one_of")?;
            before.extend(one.map(|id| vec![id]));
            webs.push((id.clone(), e.maybe::<u8>("ring")?, before, e.maybe::<String>("not_with")?));
            let ability = match e.maybe::<String>("ability")? {
                Some(id) => match Ability::ALL.iter().find(|(name, _)| *name == id) {
                    Some((_, ability)) => Some(*ability),
                    None => return e.wrong("ability is unknown"),
                },
                None => None,
            };
            let mut by_hand = Vec::new();
            let first: Vec<String> = e.or("by_hand")?;
            let later: Vec<Vec<String>> = e.or("later")?;
            if later.len() > GRADES.into() {
                return e.wrong("later has a list for each grade");
            }
            for (list, grade) in std::iter::once(first).chain(later).zip(0u8..) {
                by_hand.extend(n.all(&e.at, "recipes", list, RecipeId)?.into_iter().map(|r| (r, grade)));
            }
            by_hand.sort();
            let tunes: BTreeMap<String, (i32, i32)> = e.or("tunes")?;
            if tunes.values().any(|(a, b)| !(-90..=300).contains(a) || !(-30..=100).contains(b) || (*a, *b) == (0, 0)) {
                return e.wrong("tunes is out of range");
            }
            let knacks = grown_knacks(&mut e)?;
            let takes = knacks.iter().any(|k| k.gives_and_takes().1);
            let gives = knacks[0].gives_and_takes().0 || ability.is_some() || !by_hand.is_empty();
            let chosen = webs.last().is_some_and(|w| w.3.is_some());
            if takes && !chosen || !gives && tunes.values().all(|t| t.0 == 0) {
                return e.wrong("a skill only gives, unless it is one of two that exclude each other");
            }
            e.skip(&["name", "description", "like"]);
            e.done()?;
            let (ring, needs, not_with) = (0, vec![], None);
            skills.push(Skill {
                number,
                id,
                branch,
                with,
                ring,
                needs,
                not_with,
                rank,
                stage,
                knacks,
                ability,
                by_hand,
                tunes,
            });
        }
        weave(&mut skills, webs)?;
        skills.sort_by_key(|s| s.number);
        if let Some(w) = skills.windows(2).find(|w| w[0].number == w[1].number) {
            return Err(format!("skills/{} and skills/{} have the same number", w[0].id, w[1].id));
        }

        let mut treatments = Vec::new();
        for (id, mut e) in each("treatments") {
            let new = Treatment {
                item: n.all(&e.at, "items", vec![id], ItemId)?[0],
                seconds: e.need("seconds")?,
                life_pct: e.need("life_pct")?,
                part_pct: e.need("part_pct")?,
                most_pct: e.need("most_pct")?,
                limbs: e.or("limbs")?,
                all_parts: e.or("all_parts")?,
                stops: e.or("stops")?,
                sets_bone: e.or("sets_bone")?,
                numbs_s: e.or("numbs_s")?,
            };
            let share = |pct: u32| pct <= 100;
            if !(1..=60).contains(&new.seconds)
                || !share(new.life_pct)
                || !share(new.part_pct)
                || !(1..=100).contains(&new.most_pct)
                || new.life_pct + new.part_pct == 0
                || new.limbs && new.all_parts
                || new.stops > 2
                || new.numbs_s > 600
            {
                return e.wrong("must heal something, by at most 100 percent, in 1 to 60 seconds, stop bleeding of 0 to 2 and numb for at most 600");
            }
            e.done()?;
            treatments.push(new);
        }
        treatments.sort_by_key(|t| t.item);

        let guilds = crafts::guilds(n, each("guilds"), &machines, &price)?;
        let refining = crafts::refining(n, each("refining"), &price)?;
        let halls = crafts::halls(n, each("halls"))?;

        let gear = ["traits", "patterns", "components", "reactions", "habits"].map(&mut each);
        let gear = works::read(n, gear)?;
        let tool_parts = tools::read(n, each("tool_parts"))?;

        let mut balance = BTreeMap::new();
        for (id, mut e) in each("balance") {
            let (value, low, high): (i64, i64, i64) = (e.need("value")?, e.need("min")?, e.need("max")?);
            if value < low || value > high {
                return e.wrong("value lies outside min and max");
            }
            e.skip(&["unit"]);
            e.done()?;
            balance.insert(id, value);
        }
        for s in &skills {
            if let Some(number) = s.tunes.keys().find(|n| !balance.contains_key(*n)) {
                return Err(format!("skills/{}: tunes {number}, which is no balance number", s.id));
            }
        }
        if transports.iter().any(|t| t.kind.is_signal()) && !balance.contains_key("signal_reach") {
            return Err("balance: signals need signal_reach".into());
        }
        for name in ["pipe_push_cm", "pump_suck_cm"] {
            if transports.iter().any(|t| t.kind == TransportKind::Pump) && !balance.contains_key(name) {
                return Err(format!("balance: pumps need {name}"));
            }
        }

        let hash = hash32(&hashed);
        let content = Self {
            items,
            recipes,
            machines,
            transports,
            structures,
            resources,
            stages,
            unlocks,
            clocks,
            regions,
            finds,
            calls,
            parts,
            trades,
            fare,
            skills,
            treatments,
            guilds,
            refining,
            halls,
            gear,
            tool_parts,
            titles,
            balance,
            hash,
        };
        works::fair(&content)?;
        tools::whole(&content)?;
        Ok(content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(path: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)
    }

    fn example() -> BTreeMap<String, Vec<u8>> {
        let mut files = BTreeMap::new();
        let root = folder("tools/content-format/example");
        files.insert("format.json".into(), std::fs::read(root.join("format.json")).unwrap());
        for kind in KINDS {
            for f in std::fs::read_dir(root.join(kind)).unwrap() {
                let f = f.unwrap();
                files.insert(format!("{kind}/{}", f.file_name().to_string_lossy()), std::fs::read(f.path()).unwrap());
            }
        }
        files
    }

    #[test]
    fn every_guild_is_there_and_only_gains() {
        let c = Content::load(&folder("content/data")).unwrap();
        assert_eq!(c.guilds.iter().map(|g| g.guild).collect::<Vec<_>>(), Guild::ALL);
        let hearth = c.find_machine("hearth").unwrap();
        assert!(c.guild(Guild::Smiths {}).unwrap().has_machine(hearth));
        let carters = c.guild(Guild::Carters {}).unwrap();
        let none = Marks::default();
        assert_eq!((carters.belt_gap(none, 20), carters.belt_gap(none, 2), carters.room(none, 40)), (16, 2, 50));
    }

    #[test]
    fn real_content_loads() {
        let c = Content::load(&folder("content/data")).unwrap();
        let bar = c.recipe(c.find_recipe("iron_bar").unwrap()).unwrap();
        assert_eq!(bar.ticks, 80);
        assert_eq!(bar.inputs, [(c.find_item("iron_ore").unwrap(), 3)]);
        let hearth = c.machine(bar.machines[0]).unwrap();
        assert!(hearth.power_w > 0);
        // A better one: what it costs, and the part that can be stolen from it.
        assert_eq!((hearth.tiers.len(), hearth.tiers[0].speed_pct, hearth.tiers[0].power_pct), (4, 130, 140));
        assert_eq!(hearth.tiers[0].key_part, c.find_item("workshop_heart"));
        assert!(!hearth.tiers[0].build_cost.is_empty() && hearth.tiers[0].name != hearth.tiers[1].name);
        let ash = &c.machine(c.find_machine("great_engine").unwrap()).unwrap().fuels[0].leaves;
        assert_eq!(ash[..], [Leftover { item: c.find_item("clinker").unwrap(), amount: 1, per_fuel: 4 }]);
        assert_eq!(c.title("machines", bar.machines[0].0), "Smelting Hearth");
        assert_eq!(c.title("machines", u16::MAX), "");
        assert_eq!(c.item(ItemId(u16::MAX)).map(|i| &i.id), None);
        let engine = c.machine(c.find_machine("coal_engine").unwrap()).unwrap();
        assert!(engine.needs.iter().any(|(i, per_min)| *i == c.find_item("water").unwrap() && *per_min > 0));
        let hearth = c.machine(bar.machines[0]).unwrap();
        assert!(hearth.speed_curve.contains(&(100, 100)) && engine.speed_curve.is_empty());
        let rules = |id| c.transport(c.find_transport(id).unwrap()).unwrap().rules_per_exit;
        assert_eq!((rules("sorter"), rules("splitter")), (1, 0));
        let merger = |id| c.transport(c.find_transport(id).unwrap()).unwrap().priority;
        assert_eq!((merger("merger"), merger("priority_merger")), (false, true));
        let first = &c.unlock(c.find_unlock("first_camp").unwrap()).unwrap().tasks;
        assert_eq!(first[0][0], Condition::Hold { item: c.find_item("stone_axe").unwrap(), amount: 1 });
        assert_eq!(first.len(), 2);
        let clock = c.clock(c.find_clock("beacon_clock").unwrap()).unwrap();
        assert_eq!((c.clocks.len(), clock.x, clock.z, clock.reach_mm), (30, -1_169_000, 2_178_000, 350_000));
        let wall = c.structure(c.find_structure("palisade").unwrap()).unwrap();
        assert_eq!((wall.health, &wall.upkeep[..]), (1200, &[(c.find_item("timber_beam").unwrap(), 2)][..]));
        assert_eq!((c.balance["raid_pull_seconds"], c.balance["weapon_dealt_pct_royal"]), (90, 116));
        let splitter = c.transport(c.find_transport("splitter").unwrap()).unwrap();
        assert_eq!(splitter.ports.iter().filter(|p| p.flow == Flow::Out).count(), 3);
    }

    #[test]
    fn structures_have_solid_parts() {
        let c = Content::load(&folder("content/data")).unwrap();
        let get = |id| c.structure(c.find_structure(id).unwrap()).unwrap();
        assert!(get("timber_wall").boxes.is_empty());
        assert_eq!(get("timber_stairs").boxes.len(), 16);
        assert_eq!(get("timber_stairs").boxes[0], (Pos::new(-2000, 0, -2000), Pos::new(2000, 250, -1750)));
        assert_eq!(get("timber_door").boxes[1], (Pos::new(600, 0, -300), Pos::new(2000, 4000, 300)));
        assert_eq!(get("timber_door").leaf, Some((Pos::new(-600, 0, -50), Pos::new(600, 2500, 50))));
        assert_eq!(get("timber_wall").leaf, None);
    }

    #[test]
    fn numbers_of_other_content_are_translated() {
        use ff_base::{Bad, Reader, Wire};
        let old = Content::from_files(&example()).unwrap();
        let mut files = example();
        let new_item = br#"[{"id": "apple", "name": "Apple", "form": "solid", "stack": 9, "stage": "settlement", "category": "x"}]"#;
        files.insert("items/more.json".into(), new_item.to_vec());
        let new = Content::from_files(&files).unwrap();
        let mut names = old.names();
        names.get_mut(&ItemId::KIND).unwrap().push("gone".into());
        let table = new.renumber(&names);
        let bar = old.find_item("iron_bar").unwrap();
        let read = |id: ItemId| ItemId::get(&mut Reader::renumbered(&id.to_bytes(), &table));
        assert_eq!(read(bar).ok(), new.find_item("iron_bar"));
        assert_ne!(read(bar), Ok(bar));
        assert_eq!(read(ItemId(old.items.len() as u16)), Err(Bad::Value));
        assert_eq!(read(ItemId(999)), Err(Bad::Value));
    }

    #[test]
    fn hash_depends_on_every_file() {
        let mut files = example();
        let before = Content::from_files(&files).unwrap().hash;
        files.get_mut("items/basics.json").unwrap().push(b'\n');
        assert_ne!(Content::from_files(&files).unwrap().hash, before);
    }

    #[test]
    fn a_lesson_has_at_most_32_tasks() {
        let with = |n: usize| {
            let mut files = example();
            let list = files.get_mut("unlocks/basics.json").unwrap();
            let task = r#"[{"kind": "hold", "item": "log", "amount": 1}]"#;
            let text = String::from_utf8(list.clone()).unwrap();
            let start = text.find("\"tasks\": [").unwrap();
            *list = format!("{}\"tasks\": [{}]}}]", &text[..start], vec![task; n].join(",")).into_bytes();
            Content::from_files(&files)
        };
        assert_eq!(with(32).unwrap().unlocks.iter().map(|u| u.tasks.len()).max(), Some(32));
        assert!(with(33).unwrap_err().contains("at most 32"));
    }

    /// The same list as for the full check in `tools/content-format`, so that neither lets
    /// something through that the other refuses.
    #[test]
    fn the_shared_mistakes_are_refused() {
        use serde_json::Value;
        let list: Vec<Json> =
            serde_json::from_slice(&std::fs::read(folder("tools/content-format/mistakes.json")).unwrap()).unwrap();
        let mut let_through = vec![];
        for m in &list {
            let text = |field: &str| m[field].as_str().unwrap();
            let mut files = example();
            let bytes = files.get_mut(text("file")).unwrap();
            let before = bytes.clone();
            if m.contains_key("text") {
                *bytes = String::from_utf8(before.clone()).unwrap().replacen(text("text"), text("by"), 1).into_bytes();
            } else {
                let mut entries: Value = serde_json::from_slice(&before).unwrap();
                let (last, way) = m["at"].as_array().unwrap().split_last().unwrap();
                let place = way.iter().fold(&mut entries, |v, step| match step {
                    Value::String(field) => &mut v[field.as_str()],
                    number => &mut v[number.as_u64().unwrap() as usize],
                });
                match (place, m.get("to")) {
                    (Value::Object(o), Some(to)) => drop(o.insert(last.as_str().unwrap().into(), to.clone())),
                    (Value::Object(o), None) => drop(o.remove(last.as_str().unwrap()).unwrap()),
                    (Value::Array(a), Some(to)) => a[last.as_u64().unwrap() as usize] = to.clone(),
                    (Value::Array(a), None) => drop(a.remove(last.as_u64().unwrap() as usize)),
                    _ => panic!("{m:?}"),
                }
                *bytes = serde_json::to_vec(&entries).unwrap();
            }
            assert_ne!(*bytes, before);
            match Content::from_files(&files) {
                Err(why) if why.contains(text("names")) => {}
                other => let_through.push(format!("{}: {:?}", text("mistake"), other.map(|_| "no error"))),
            }
        }
        assert!(list.len() > 50 && let_through.is_empty(), "{let_through:#?}");
    }

    #[test]
    fn mistakes_are_refused() {
        for (file, from, to, expected) in [
            ("recipes", "\"duration_ms\": 6000", "\"duration_ms\": 6010", "multiple of 50"),
            ("recipes", "\"duration_ms\": 6000", "\"duration_ms\": 6000.5", "duration_ms"),
            ("recipes", "\"name\"", "\"nam\"", "not a field"),
            ("recipes", "\"item\": \"log\"", "\"item\": \"logg\"", "logg is not in items"),
            (
                "recipes",
                "\"inputs\": [",
                "\"inputs\": [{\"item\": \"log\", \"amount\": 1}, {\"item\": \"log\", \"amount\": 1}, ",
                "log is named twice",
            ),
            ("recipes", "\"smelter\"", "\"smeltr\"", "smeltr is not in machines"),
            ("items", "\"id\": \"log\"", "\"id\": \"iron_ore\"", "exists twice"),
            ("items", "\"stack\": 100, ", "", "need a stack"),
            ("transports", "\"per_min\": 60", "\"per_min\": 70", "divide 1200"),
            ("machines", "\"kind\": \"crafter\"", "\"kind\": \"carfter\"", "carfter"),
            ("balance", "900000", "1", "outside"),
            ("structures", "\"to\": [-60, 400, 30]", "\"to\": [-60, 401, 30]", "reaches out"),
            ("structures", "\"to\": [-60, 400, 30]", "\"to\": [-200, 400, 30]", "empty"),
            ("structures", "\"to\": [-60, 400, 30]", "\"to\": [-60, 400, 30], \"turn\": 1", "turn"),
            ("unlocks", "\"kind\": \"hold\"", "\"kind\": \"own\"", "tasks"),
            ("unlocks", "\"amount\": 5}", "\"amount\": 0}", "0 is out of range"),
            ("unlocks", "\"from\": \"smelter\"", "\"from\": \"smeltr\"", "smeltr is not in machines"),
            ("unlocks", "[\"water_hammer\", \"chest\"]", "[]", "to is empty"),
            ("unlocks", "[\"water_hammer\", \"chest\"]", "[\"chest\", \"chest\"]", "twice"),
            ("unlocks", "\"amount\": 5}", "\"amount\": 1000001}", "1000001 is out of range"),
            ("unlocks", "\"tasks\": [", "\"tasks\": [[], ", "at most 32"),
            ("clocks", "\"strength_pct\": 10", "\"strength_pct\": 1001", "reach or strength"),
            ("clocks", "\"reach_m\": 300", "\"reach_m\": 10001", "reach or strength"),
            ("clocks", "[120, -40]", "[200000, -40]", "a place in the world"),
            ("clocks", "{\"item\": \"iron_bar\", \"amount\": 20}", "", "needs goods"),
            ("clocks", "\"reach_m\": 300", "\"reach_m\": 0", "reach or strength"),
            ("clocks", "[120, -40]", "[120, -400000]", "a place in the world"),
            ("clocks", "\"woodland\"", "\"moon\"", "moon is not in regions"),
        ] {
            let mut files = example();
            let (_, bytes) = files.iter_mut().find(|(n, _)| n.starts_with(file)).unwrap();
            let text = String::from_utf8(bytes.clone()).unwrap();
            assert!(text.contains(from), "{from}");
            *bytes = text.replacen(from, to, 1).into_bytes();
            let error = Content::from_files(&files).unwrap_err();
            assert!(error.contains(expected), "{expected}: {error}");
        }
    }
}
