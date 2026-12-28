use crate::*;
use ff_base::{wire_enum, Pos};
use std::collections::BTreeMap;

pub type Amounts = Vec<(ItemId, u32)>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Solid,
    Liquid,
    Gas,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub form: Form,
    /// Pieces in one slot; 0 for liquids and gases.
    pub stack: u32,
    /// Of a liquid, 0xRRGGBB; otherwise 0.
    pub color: u32,
    pub stage: StageId,
    pub raw: bool,
    /// The trees of the map that give it when they are felled, and after how many pieces one falls.
    pub felled: BTreeMap<String, u16>,
    /// What the market pays for one piece; 0 = it doesn't take this.
    pub value: u32,
    pub tool: Option<Tool>,
    pub by_tool: Option<ByTool>,
}

/// What hands fell trees or break rock with, or hold over the ground to hear what lies in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToolKind {
    Axe,
    Pick,
    Rod,
}

/// An item that hands gather with. The best one in the bag is used by itself. The pace of a rod is how far it hears.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tool {
    pub kind: ToolKind,
    pub level: u8,
    pub pace_pct: u32,
}

/// Hands get an item only with a tool of this kind and at least this level. Otherwise `without` comes loose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ByTool {
    pub kind: ToolKind,
    pub level: u8,
    pub without: ItemId,
}

/// What somebody's hands get where an item is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ByHand {
    pub item: ItemId,
    /// The tool they use.
    pub tool: Option<ItemId>,
    pub pace_pct: u32,
    /// The simplest tool that would get what is really here, if they have none that does.
    pub lacks: Option<ItemId>,
}

#[derive(Clone, Debug)]
pub struct Recipe {
    pub id: String,
    pub stage: StageId,
    /// In rising order.
    pub machines: Vec<MachineId>,
    pub inputs: Amounts,
    pub outputs: Amounts,
    pub ticks: u32,
    pub by_hand: bool,
    /// Hands make it only near a machine of this kind. None: anywhere.
    pub hand_at: Option<MachineId>,
    /// Works only on the ground of this region (its place in `Content::regions`), and only from this height on.
    pub region: Option<u16>,
    pub from_mm: Option<i32>,
    pub power_w: Option<u32>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PortKind {
    Belt,
    Pipe,
    Shaft,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flow {
    In,
    Out,
    /// Only on what joins pipes.
    Both,
}

impl Flow {
    /// Whether a line from an exit to an entrance can begin or end here.
    pub fn fits(self, side: Self) -> bool {
        self == side || self == Self::Both
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Port {
    pub kind: PortKind,
    pub flow: Flow,
    /// From the middle of the floor, in millimetres, before turning.
    pub pos: Pos,
    /// One unit step out of the machine.
    pub out: Pos,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MachineKind {
    Extractor,
    Crafter,
    Generator,
    Storage,
    PowerStorage,
    Special,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Fuel,
    Water,
    Wind,
    Animal,
}

#[derive(Clone, Debug)]
pub struct Fuel {
    pub item: ItemId,
    pub ticks: u32,
    /// What is left of it. The factory doesn't make it yet.
    pub leaves: Vec<Leftover>,
}

/// `amount` of `item` after every `per_fuel` pieces that burnt.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Leftover {
    pub item: ItemId,
    pub amount: u32,
    pub per_fuel: u32,
}

/// A machine has one slot of each of these: tool, drive and mount.
pub const PART_SLOTS: usize = 3;
/// Then slots for speed parts, each of which raises the highest speed that can be set.
pub const BOOST_SLOTS: usize = 3;

/// A part for a slot. It gives something and takes something.
#[derive(Clone, Debug)]
pub struct SlotPart {
    pub item: ItemId,
    /// Below `PART_SLOTS`, or `PART_SLOTS` itself for a speed part.
    pub slot: u8,
    /// The machines that take it, each from which tier on.
    pub fits: Vec<(MachineId, u8)>,
    /// Of the machine without it.
    pub speed_pct: u32,
    pub power_pct: u32,
    /// Every so many runs one takes nothing. 0: never.
    pub free_run_every: u8,
    /// The speed setting can't go above this. 0: no limit.
    pub max_setting_pct: u32,
    /// What comes out besides the first product.
    pub by_product_pct: u32,
    /// Room for goods inside.
    pub buffer_pct: u32,
    /// How long raiders need to pull the key part out.
    pub pull_pct: u32,
    /// It rings when somebody goes for the key part.
    pub bell: bool,
    /// Of an engine: what it gives, and how long its fuel lasts.
    pub output_pct: u32,
    pub fuel_time_pct: u32,
    /// Uses up so much of a solid item in a minute of work at the plain speed. Without it
    /// only what the part takes stays.
    pub supply: Option<(ItemId, u32)>,
}

/// A machine that works faster the longer it goes on without a pause, and cools in one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Warmth {
    /// From cold to hot, and back.
    pub ticks: u32,
    /// Speed in percent of the plain machine.
    pub cold_pct: u32,
    pub hot_pct: u32,
}

/// A windmill that turns better up on the hills.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct High {
    pub from_mm: i32,
    /// So much more force from there on up.
    pub speed_pct: u32,
}

/// A machine that is faster beside others that are at work.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Neighbours {
    pub kinds: Vec<MachineId>,
    /// What each of them adds, and how many count.
    pub speed_pct: u32,
    pub most: u32,
    /// No further than this from wall to wall.
    pub reach_mm: i32,
}

/// A better version of a machine that stands already. The first one in `Machine::tiers`
/// is the second tier, because the plain machine is the first.
#[derive(Clone, Debug)]
pub struct Tier {
    /// The name for people.
    pub name: String,
    pub stage: StageId,
    /// Of the plain machine; for a generator what it makes. Always more than the tier before.
    pub speed_pct: u32,
    /// Of the plain machine; for a generator the fuel and running supplies it uses.
    pub power_pct: u32,
    pub build_cost: Amounts,
    /// Has to be put in as well. Without it the machine works like one tier less.
    pub key_part: Option<ItemId>,
}

/// Every piece that a machine digs lets so much of a liquid in. It stands below the opening
/// for pipes, so somebody has to lift it out, and without room for more the machine stops.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Flood {
    pub item: ItemId,
    pub litres_per_item: u32,
    /// So far below the opening.
    pub deep_mm: i32,
}

#[derive(Clone, Debug)]
pub struct Machine {
    pub id: String,
    pub kind: MachineKind,
    pub stage: StageId,
    /// Millimetres.
    pub size: Pos,
    pub ports: Vec<Port>,
    pub build_cost: Amounts,
    /// What it draws while working.
    pub power_w: u32,
    pub generates_w: u32,
    pub source: Option<Source>,
    pub fuels: Vec<Fuel>,
    /// A second supply such as water: item and amount per minute.
    pub needs: Amounts,
    pub extracts: Vec<ResourceId>,
    pub extract_per_min: u32,
    /// Of a machine that digs: what runs in while it does.
    pub floods: Option<Flood>,
    pub warms: Option<Warmth>,
    pub neighbours: Option<Neighbours>,
    pub high: Option<High>,
    /// Speed and the power it takes, both in percent and rising, with 100 and 100 among
    /// them. In between it goes in straight lines. Empty: it has only one speed.
    pub speed_curve: Vec<(u32, u32)>,
    pub slots: u16,
    /// Room for one liquid, in litres.
    pub tank_l: u32,
    /// Of a power store.
    pub stores_kj: u32,
    pub max_in_w: u32,
    pub max_out_w: u32,
    /// Of a wall store: walls this near use up what is in it. 0 for everything else.
    pub upkeep_range_mm: u32,
    /// Of a store: every minute the goods in it become this, for their worth.
    pub gives_for_worth: Option<ItemId>,
    /// A table: the hungry and thirsty of its team take servings out of it by themselves.
    pub serves: bool,
    /// How many recipes it works through in turn; 0 or 1: one recipe. A machine that saves
    /// already hold must keep having it or not: the save says more for one that has it.
    pub pattern: u8,
    /// Placing it and gathering what it brings is practice in farming.
    pub farm: bool,
    /// How loud it is while it works. 0: not heard at all.
    pub loudness: u32,
    pub tiers: Vec<Tier>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TransportKind {
    Belt,
    Lift,
    Splitter,
    Merger,
    Sorter,
    Pipe,
    Pump,
    Shaft,
    Gearbox,
    /// A gearbox that can be switched off.
    Clutch,
    Cart,
    Rail,
    Boat,
    /// An animal that a player rides.
    Mount,
    /// A cart that a player pushes.
    HandCart,
    /// Joins pipes.
    PipeCross,
    /// Carries a belt on: one way in, one way out. Makes a line as long as anybody likes.
    Post,
    /// A boat that a player rows.
    Skiff,
    /// A clockwork hound: it walks by itself and carries a little.
    Hound,
    /// A switch that a player throws, for whatever hangs on its signal ropes.
    Lever,
    /// Watches one thing nearby and gives a signal.
    Sensor,
    /// Makes one signal out of several.
    Gate,
    /// A wagon that a player drives, moved by a fire that burns what it carries.
    SteamWagon,
    /// Flies, on fuel like the steam wagon.
    Airship,
}

impl Machine {
    /// Whether goods go in and out here by belt, as in a chest or a yard, and not into the ground,
    /// a wall or an animal.
    pub fn is_open_store(&self) -> bool {
        self.kind == MachineKind::Storage
            && self.slots > 0
            && self.ports.iter().any(|p| p.kind == PortKind::Belt && p.flow == Flow::Out)
    }
}

impl TransportKind {
    /// Stands at one place, with openings on its sides. The others are lines, or move.
    pub fn is_junction(self) -> bool {
        use TransportKind::{Clutch, Gearbox, Merger, PipeCross, Post, Pump, Sorter, Splitter};
        matches!(self, Splitter | Merger | Sorter | Post | Gearbox | Clutch | PipeCross | Pump) || self.is_signal()
    }

    /// Moves nothing and only gives signals to others.
    pub fn is_signal(self) -> bool {
        matches!(self, Self::Lever | Self::Sensor | Self::Gate)
    }
}

#[derive(Clone, Debug)]
pub struct Transport {
    pub id: String,
    pub kind: TransportKind,
    pub stage: StageId,
    pub build_cost: Amounts,
    /// One `build_cost` for each started piece of this length; 0 = once.
    pub cost_per_mm: u32,
    pub max_length_mm: u32,
    pub max_slope_pct: u32,
    /// Ticks between two items at full speed; 0 when it carries no items.
    pub gap_ticks: u32,
    pub max_power_w: u32,
    /// What it draws itself: pumps.
    pub power_w: u32,
    /// The most that goes through a pipe or a pump.
    pub litres_per_min: u32,
    /// How high above itself a pump lifts with all its force.
    pub lift_mm: u32,
    /// Of a sorter: how many items can be named for one exit.
    pub rules_per_exit: u32,
    /// Of what moves by itself; 0 for the rest.
    pub speed_mm_per_s: u32,
    /// Of a wagon or barge: litres of one liquid that it carries besides its goods.
    pub tank_l: u32,
    /// Room for goods, in stacks.
    pub slots: u16,
    /// Prefers one of its sides.
    pub priority: bool,
    /// Of a steam wagon: what it burns, and how long one piece drives it.
    pub fuels: Vec<Fuel>,
    /// Junctions without ports in the data get the usual ones: see `load.rs`.
    pub ports: Vec<Port>,
    /// Millimetres; only junctions have a body of their own.
    pub size: Pos,
}

#[derive(Clone, Debug)]
pub struct Structure {
    pub id: String,
    pub stage: StageId,
    pub size: Pos,
    /// Lowest and highest corner of each solid part, from the middle of the floor and
    /// before turning. Empty: the whole size is one solid box.
    pub boxes: Vec<(Pos, Pos)>,
    /// What fills the opening of a door or gate while it is shut, measured like `boxes`.
    pub leaf: Option<(Pos, Pos)>,
    /// Set up by hand piece by piece, as walls, floors, stairs, roofs and doors are.
    pub raised: bool,
    /// A ladder: who walks against it climbs it.
    pub climb: bool,
    /// A wall, gate, trap or alarm: placing one is practice in defending.
    pub defends: bool,
    pub build_cost: Amounts,
    pub health: u32,
    /// Pieces a day from the wall store, before the raid rules make them more or fewer.
    pub upkeep: Amounts,
}

#[derive(Clone, Debug)]
pub struct Resource {
    pub id: String,
    pub item: ItemId,
    /// Every region has it. The others lie in some regions only.
    pub basic: bool,
    pub purity_pct: Vec<u16>,
    /// Sorts of trees and rocks on the map that give this item by hand, wherever they stand, and after how many
    /// pieces one falls.
    pub felled: BTreeMap<String, u16>,
    /// From so many metres away somebody who walks by notices it.
    pub seen_m: u16,
    /// How often a lode deep down is of this, against the others; 0 never.
    pub lode: u8,
}

#[derive(Clone, Debug)]
pub struct Stage {
    pub id: String,
    pub order: u32,
    pub delivery: Amounts,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    Start,
    Milestone,
    Research,
    Found,
}

#[derive(Clone, Debug)]
pub struct Unlock {
    pub id: String,
    pub stage: StageId,
    pub how: How,
    pub order: u32,
    pub cost: Amounts,
    pub needs: Vec<UnlockId>,
    pub recipes: Vec<RecipeId>,
    pub machines: Vec<MachineId>,
    pub transports: Vec<TransportId>,
    pub structures: Vec<StructureId>,
    /// The tasks of its lesson, at most 32. Each is done when all its conditions are true
    /// at the same moment. New ones may only be added at the end, see `FORMAT.md`.
    pub tasks: Vec<Vec<Condition>>,
}

impl Unlock {
    /// Paid for with goods. The others are there from the start or found.
    pub fn is_bought(&self) -> bool {
        matches!(self.how, How::Milestone | How::Research)
    }
}

/// Something that has to be true before a task of a lesson counts as done.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Condition {
    /// The team has so many in its bags and chests.
    Hold {
        item: ItemId,
        amount: u32,
    },
    /// Made since the lesson began, by hand or by a machine.
    Make {
        item: ItemId,
        amount: u32,
    },
    ByHand {
        item: ItemId,
        amount: u32,
    },
    Build {
        machine: MachineId,
        amount: u32,
    },
    /// Belts or shafts lead from one of these to one of those.
    Join {
        from: MachineId,
        to: Vec<MachineId>,
    },
    /// Runs since the lesson began.
    Run {
        machine: MachineId,
        recipe: RecipeId,
        runs: u32,
    },
    /// The item lies in such a machine.
    Feed {
        machine: MachineId,
        item: ItemId,
    },
}

/// A country of the world. The machines that go well on its ground run faster there.
#[derive(Clone, Debug)]
pub struct Region {
    pub id: String,
    pub favours: Vec<MachineId>,
    pub speed_pct: u32,
}

/// A stopped guild clock in the world. A team mends it with `goods`; then it helps
/// everything within its reach.
#[derive(Clone, Debug)]
pub struct Clock {
    pub id: String,
    /// How far a team usually is when it can make the goods. Not a rule: goods from trade
    /// or an expedition mend it earlier.
    pub stage: StageId,
    /// Millimetres in the world. The height comes from the ground there.
    pub x: i32,
    pub z: i32,
    pub reach_mm: u32,
    pub strength_pct: u16,
    pub goods: Amounts,
}

/// Something rare that comes down somewhere in the world, for whoever gets there and holds
/// the place. Saves name it by its text id.
#[derive(Clone, Debug)]
pub struct FindKind {
    pub id: String,
    /// Key parts for machine slots in it.
    pub parts: u32,
    /// Plans and recipes in it, out of those that are only ever found.
    pub drawings: u32,
    /// So long it lies there, in minutes of play, before it is gone.
    pub stays_minutes: u32,
}

/// A great fair, a plague or a siege: far rarer than a find. Whoever comes gets a gift, and
/// a team that brings the goods there gets the prize. Saves name it by its text id.
#[derive(Clone, Debug)]
pub struct CallKind {
    pub id: String,
    /// The goods a team must bring, and how many.
    pub wants: ItemId,
    pub amount: u32,
    /// The prize: plans that are only ever found, key parts and coins.
    pub drawings: u32,
    pub parts: u32,
    pub coins: u32,
    /// The gift for having come: one plan and so many key parts.
    pub gift_parts: u32,
    pub stays_minutes: u32,
    /// Nobody signs up for a raid while it lasts.
    pub pauses_raids: bool,
}

/// Everything from the content folder. An id is the place in its list.
#[derive(Clone, Debug)]
pub struct Content {
    pub items: Vec<Item>,
    pub recipes: Vec<Recipe>,
    pub machines: Vec<Machine>,
    pub transports: Vec<Transport>,
    pub structures: Vec<Structure>,
    pub resources: Vec<Resource>,
    pub stages: Vec<Stage>,
    pub unlocks: Vec<Unlock>,
    pub clocks: Vec<Clock>,
    pub regions: Vec<Region>,
    pub finds: Vec<FindKind>,
    pub calls: Vec<CallKind>,
    /// What a player can put into the slots of a machine, by item.
    pub parts: Vec<SlotPart>,
    /// What each trade changes, in the order of [`Trade`].
    pub trades: Vec<(Trade, Knack)>,
    /// What can be eaten and drunk, by item.
    pub fare: Vec<Fare>,
    /// What players learn by doing, by number.
    pub skills: Vec<Skill>,
    /// What heals wounds, by item.
    pub treatments: Vec<Treatment>,
    /// What each guild gives, in the order of [`Guild`].
    pub guilds: Vec<GuildRules>,
    /// The lines in which a machine can be refined.
    pub refining: Vec<Refining>,
    /// What gear can be put together from and what comes of it.
    pub gear: crate::GearRules,
    /// The names for people of each list, by the name of its folder. See `title`.
    pub titles: BTreeMap<&'static str, Vec<String>>,
    pub balance: BTreeMap<String, i64>,
    /// Over all files. Server and client must agree on it.
    pub hash: [u8; 32],
}

macro_rules! lookup {
    ($($list:ident, $one:ident, $find:ident, $id:ident, $t:ident;)*) => {
        impl Content {$(
            /// `None` for a number that doesn't exist, for example from a forged command.
            pub fn $one(&self, id: $id) -> Option<&$t> { self.$list.get(usize::from(id.0)) }
            pub fn $find(&self, name: &str) -> Option<$id> {
                self.$list.binary_search_by(|e| e.id.as_str().cmp(name)).ok().map(|i| $id(i as u16))
            }
        )*}
    };
}
impl Content {
    /// What a tree or rock of this sort on the map gives by hand, and after how many pieces it falls, if it is one
    /// that is felled.
    pub fn felled(&self, sort: &str) -> Option<(ItemId, u16)> {
        let logs = self.items.iter().enumerate().find_map(|(n, i)| i.felled.get(sort).map(|f| (ItemId(n as u16), *f)));
        logs.or_else(|| self.resources.iter().find_map(|r| r.felled.get(sort).map(|f| (r.item, *f))))
    }

    /// What hands get where `item` is, with what is in the bag.
    pub fn by_hand(&self, item: ItemId, in_bag: impl Fn(ItemId) -> u32) -> ByHand {
        let plain = ByHand { item, tool: None, pace_pct: 100, lacks: None };
        let switched_on = self.balance.get("tools_needed").is_some_and(|n| *n > 0);
        let Some(needs) = self.item(item).and_then(|i| i.by_tool).filter(|_| switched_on) else { return plain };
        let tools = self.items.iter().enumerate().filter_map(|(n, i)| Some((ItemId(n as u16), i.tool?)));
        let good = || tools.clone().filter(|(_, t)| t.kind == needs.kind && t.level >= needs.level);
        match good().filter(|(i, _)| in_bag(*i) > 0).max_by_key(|(_, t)| (t.pace_pct, t.level)) {
            Some((tool, t)) => ByHand { item, tool: Some(tool), pace_pct: t.pace_pct, lacks: None },
            None => {
                let lacks = good().min_by_key(|(_, t)| t.level).map(|(i, _)| i);
                ByHand { item: needs.without, tool: None, pace_pct: 100, lacks }
            }
        }
    }

    /// The level that a rod needs to hear this ore: that of the pick which breaks it.
    pub fn rod_for(&self, ore: ItemId) -> u8 {
        self.item(ore).and_then(|i| i.by_tool).filter(|t| t.kind == ToolKind::Pick).map_or(1, |t| t.level.min(200))
    }

    /// The tool that waits in the hand: the one that worked last if it is still in the bag, or else the first one there.
    pub fn tool_at_hand(&self, last: Option<ItemId>, bag: impl Iterator<Item = ItemId> + Clone) -> Option<ItemId> {
        let is_tool = |item: &ItemId| self.item(*item).is_some_and(|i| i.tool.is_some());
        let mut tools = bag.filter(is_tool);
        let first = tools.clone().next();
        tools.find(|t| Some(*t) == last).or(first)
    }

    /// The best rod among these goods: its level, how far it hears, in percent, and what it is.
    pub fn best_rod(&self, bag: impl Iterator<Item = ItemId>) -> Option<(u8, u32, ItemId)> {
        let rods = bag.filter_map(|item| Some((self.item(item)?.tool.filter(|t| t.kind == ToolKind::Rod)?, item)));
        rods.map(|(tool, item)| (tool.level, tool.pace_pct, item)).max()
    }

    pub fn trade(&self, trade: Trade) -> Option<&Knack> {
        self.trades.iter().find(|(t, _)| *t == trade).map(|(_, k)| k)
    }

    pub fn skill(&self, number: u8) -> Option<&Skill> {
        self.skills.binary_search_by_key(&number, |s| s.number).ok().map(|i| &self.skills[i])
    }

    /// The rank that so much practice in a branch gives, and how far the next one is, in tenths.
    pub fn skill_rank(&self, practice: u32) -> (u8, u8) {
        const NAMES: [&str; RANKS as usize] = [
            "skill_rank_1",
            "skill_rank_2",
            "skill_rank_3",
            "skill_rank_4",
            "skill_rank_5",
            "skill_rank_6",
            "skill_rank_7",
            "skill_rank_8",
        ];
        self.reached(practice, &NAMES)
    }

    /// How many of the steps with these balance numbers are behind, and the tenths of the way to the next one.
    fn reached(&self, done: u32, steps: &[&str]) -> (u8, u8) {
        let (mut below, done) = (0, i64::from(done));
        for (behind, name) in (0..).zip(steps) {
            let need = self.balance.get(*name).copied().unwrap_or(i64::MAX);
            if done < need {
                return (behind, ((done - below).max(0) * 10 / (need - below).max(1)).min(9) as u8);
            }
            below = need;
        }
        (steps.len() as u8, 0)
    }

    /// The grade of a skill that was worn for so much practice, and how far the next one is, in tenths.
    pub fn skill_grade(&self, worn: u32) -> (u8, u8) {
        const NAMES: [&str; GRADES as usize] = ["skill_grade_1", "skill_grade_2", "skill_grade_3"];
        self.reached(worn, &NAMES)
    }

    /// A balance number as it is for somebody with these skills. How far one has grown is only asked of those that change
    /// the number: this is called for everybody many times a second.
    pub fn tuned<'a>(
        skills: impl Iterator<Item = &'a Skill>,
        grade: impl Fn(u8) -> u8,
        number: &str,
        usual: u64,
    ) -> u64 {
        let of = |skill: &Skill| {
            let (first, more) = skill.tunes.get(number)?;
            Some(i64::from(first + more * i32::from(grade(skill.number))))
        };
        let pct = (100 + skills.filter_map(of).sum::<i64>()).clamp(10, 1000) as u64;
        (usual.saturating_mul(pct) + 50) / 100
    }

    pub fn fare(&self, item: ItemId) -> Option<&Fare> {
        self.fare.binary_search_by_key(&item, |f| f.item).ok().map(|i| &self.fare[i])
    }
    /// What a guild clock asks for another bonus, from the goods that mended it.
    pub fn new_bonus_price(&self, goods: &Amounts) -> Amounts {
        let pct = self.balance.get("clock_new_bonus_pct").copied().unwrap_or(10).clamp(0, 100) as u64;
        let part = |n: u32| (u64::from(n) * pct).div_ceil(100) as u32;
        goods.iter().map(|(i, n)| (*i, part(*n))).filter(|(_, n)| *n > 0).collect()
    }

    /// How the villages make this good for a small team: by its usual recipe, the one with its own id. Only solid
    /// products that something else is made of or paid with; what a great delivery asks for a team makes itself.
    /// `load.py` of the content checker counts by the same rule.
    pub fn village_recipe(&self, item: ItemId) -> Option<&Recipe> {
        let good = self.item(item).filter(|i| i.form == Form::Solid)?;
        let recipe = self.recipe(self.find_recipe(&good.id)?)?;
        let asks = |list: &Amounts| list.iter().any(|(i, _)| *i == item);
        let used = self.recipes.iter().any(|r| asks(&r.inputs))
            || self.unlocks.iter().any(|u| asks(&u.cost))
            || self.machines.iter().any(|m| asks(&m.build_cost))
            || self.transports.iter().any(|t| asks(&t.build_cost))
            || self.structures.iter().any(|s| asks(&s.build_cost));
        let makes = recipe.outputs.first().is_some_and(|(i, _)| *i == item);
        (makes && used && !self.stages.iter().any(|s| asks(&s.delivery))).then_some(recipe)
    }

    /// Pieces of it, and the ticks the villages take for them while the team is in this stage.
    pub fn village_rate(&self, item: ItemId, stage: StageId) -> Option<(u64, u64)> {
        let recipe = self.village_recipe(item)?;
        let key = format!("village_machines_stage_{}", self.stage(stage)?.order);
        let machines = self.balance.get(&key).copied().unwrap_or(0).clamp(0, 1000) as u64;
        let pieces = u64::from(recipe.outputs.first()?.1) * machines;
        (pieces > 0).then_some((pieces, u64::from(recipe.ticks.max(1))))
    }

    pub fn treatment(&self, item: ItemId) -> Option<&Treatment> {
        self.treatments.binary_search_by_key(&item, |t| t.item).ok().map(|i| &self.treatments[i])
    }

    pub fn guild(&self, guild: Guild) -> Option<&GuildRules> {
        self.guilds.iter().find(|g| g.guild == guild)
    }

    pub fn part(&self, item: ItemId) -> Option<&SlotPart> {
        self.parts.binary_search_by_key(&item, |p| p.item).ok().map(|i| &self.parts[i])
    }
}
lookup! {
    items, item, find_item, ItemId, Item;
    recipes, recipe, find_recipe, RecipeId, Recipe;
    machines, machine, find_machine, MachineId, Machine;
    transports, transport, find_transport, TransportId, Transport;
    structures, structure, find_structure, StructureId, Structure;
    resources, resource, find_resource, ResourceId, Resource;
    stages, stage, find_stage, StageId, Stage;
    unlocks, unlock, find_unlock, UnlockId, Unlock;
    clocks, clock, find_clock, ClockId, Clock;
}

impl Content {
    /// The name for people of an entry, for example of `machines`. Empty when unknown.
    pub fn title(&self, list: &str, number: u16) -> &str {
        self.titles.get(list).and_then(|l| l.get(usize::from(number))).map_or("", |t| t)
    }

    /// The text ids behind the numbers, for the `names` section of a save.
    pub fn names(&self) -> BTreeMap<u8, Vec<String>> {
        macro_rules! ids {
            ($($id:ident $list:ident),*) => {
                BTreeMap::from([$(($id::KIND, self.$list.iter().map(|e| e.id.clone()).collect())),*])
            };
        }
        ids!(ItemId items, RecipeId recipes, MachineId machines, TransportId transports,
            StructureId structures, ResourceId resources, StageId stages, UnlockId unlocks, ClockId clocks)
    }

    /// How to read numbers that were written with the names `old`.
    pub fn renumber(&self, old: &BTreeMap<u8, Vec<String>>) -> ff_base::Renumber {
        let today = self.names();
        let find = |kind: &u8, name: &String| today.get(kind)?.binary_search(name).ok().map(|i| i as u16);
        ff_base::Renumber(old.iter().map(|(k, list)| (*k, list.iter().map(|n| find(k, n)).collect())).collect())
    }
}

wire_enum! {
    /// A trade that a player has taken up. The numbers are in saves and messages.
    #[derive(Copy, PartialOrd, Ord, Hash)]
    pub enum Trade {
        1 Porter {},
        2 Scout {},
        3 Surgeon {},
        4 Mason {},
        5 Smith {},
        6 Rider {},
        7 Duellist {},
        8 Warden {},
    }
}

impl Trade {
    pub const ALL: [Self; 8] = [
        Self::Porter {},
        Self::Scout {},
        Self::Surgeon {},
        Self::Mason {},
        Self::Smith {},
        Self::Rider {},
        Self::Duellist {},
        Self::Warden {},
    ];

    /// The id in the content.
    pub fn id(self) -> &'static str {
        match self {
            Self::Porter {} => "porter",
            Self::Scout {} => "scout",
            Self::Surgeon {} => "surgeon",
            Self::Mason {} => "mason",
            Self::Smith {} => "smith",
            Self::Rider {} => "rider",
            Self::Duellist {} => "duellist",
            Self::Warden {} => "warden",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|t| t.id() == id)
    }
}

/// What a trade, a meal or a drink changes about a player, each in percent of the same thing
/// without. 100: no change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Knack {
    /// Places in the bag.
    pub bag_pct: u32,
    /// Walking and sprinting.
    pub walk_pct: u32,
    /// How fast breath comes back in a fight.
    pub breath_pct: u32,
    /// How far blows push. Less is better.
    pub knock_pct: u32,
    /// How fast own wounds close.
    pub heal_pct: u32,
    /// How fast the wounds of team mates close who rest close by.
    pub tend_pct: u32,
    /// Speed of making things by hand.
    pub hand_pct: u32,
    /// Speed of the horse that they ride.
    pub ride_pct: u32,
    /// What the walls of the own team bear while they stand by.
    pub wall_pct: u32,
    /// Speed of gathering by hand.
    pub gather_pct: u32,
    /// How long a meal or a drink lasts.
    pub fare_pct: u32,
    /// Meat and hides of an animal they bring down.
    pub game_pct: u32,
    /// How much faster a machine works that they lend a hand, and for how long.
    pub drive_pct: u32,
    pub stay_pct: u32,
    /// How long their flasks work.
    pub brew_pct: u32,
    /// What the traps of the own team do while they are there.
    pub trap_pct: u32,
    /// How long their weapons, armour and tools last.
    pub keep_pct: u32,
    /// The goods that refining a machine takes. Less is better.
    pub refine_pct: u32,
    /// How far off a dowsing rod in their hands answers, and how exactly.
    pub reach_pct: u32,
    pub sharp_pct: u32,
    /// From how far they notice ore as they walk by.
    pub find_pct: u32,
    /// What each of their heaves counts for at something heavy.
    pub lift_pct: u32,
}

impl Default for Knack {
    fn default() -> Self {
        Self {
            bag_pct: 100,
            walk_pct: 100,
            breath_pct: 100,
            knock_pct: 100,
            heal_pct: 100,
            tend_pct: 100,
            hand_pct: 100,
            ride_pct: 100,
            wall_pct: 100,
            gather_pct: 100,
            fare_pct: 100,
            game_pct: 100,
            drive_pct: 100,
            stay_pct: 100,
            brew_pct: 100,
            trap_pct: 100,
            keep_pct: 100,
            refine_pct: 100,
            reach_pct: 100,
            sharp_pct: 100,
            find_pct: 100,
            lift_pct: 100,
        }
    }
}

impl Knack {
    pub const NAMES: [&'static str; 22] = [
        "bag_pct",
        "walk_pct",
        "breath_pct",
        "knock_pct",
        "heal_pct",
        "tend_pct",
        "hand_pct",
        "ride_pct",
        "wall_pct",
        "gather_pct",
        "fare_pct",
        "game_pct",
        "drive_pct",
        "stay_pct",
        "brew_pct",
        "trap_pct",
        "keep_pct",
        "refine_pct",
        "reach_pct",
        "sharp_pct",
        "find_pct",
        "lift_pct",
    ];

    pub fn numbers_mut(&mut self) -> [&mut u32; 22] {
        let Self { bag_pct, walk_pct, breath_pct, knock_pct, heal_pct, tend_pct, hand_pct, .. } = self;
        let Self { ride_pct, wall_pct, gather_pct, fare_pct, game_pct, drive_pct, stay_pct, .. } = self;
        let Self { brew_pct, trap_pct, keep_pct, refine_pct, reach_pct, sharp_pct, find_pct, lift_pct, .. } = self;
        [
            bag_pct, walk_pct, breath_pct, knock_pct, heal_pct, tend_pct, hand_pct, ride_pct, wall_pct, gather_pct,
            fare_pct, game_pct, drive_pct, stay_pct, brew_pct, trap_pct, keep_pct, refine_pct, reach_pct, sharp_pct,
            find_pct, lift_pct,
        ]
    }

    /// Both together.
    pub fn and(mut self, other: &Self) -> Self {
        let mut other = *other;
        for (a, b) in self.numbers_mut().into_iter().zip(other.numbers_mut()) {
            *a = *a * *b / 100;
        }
        self
    }

    /// Whether it gives something and whether it takes something.
    pub fn gives_and_takes(&self) -> (bool, bool) {
        let mut copy = *self;
        let better = Self::NAMES.into_iter().zip(copy.numbers_mut()).filter(|(_, n)| **n != 100);
        better.fold((false, false), |(gives, takes), (name, n)| {
            let good = (*n > 100) != matches!(name, "knock_pct" | "refine_pct");
            (gives || good, takes || !good)
        })
    }
}

/// The branches of the skills, in the order in which practice in them is counted.
/// New ones only at the end: saves count them.
pub const BRANCHES: [&str; 6] = ["fighting", "farming", "building", "defending", "exploring", "tinkering"];
/// So many ranks a branch has, each worth one of its skills.
pub const RANKS: u8 = 8;
/// So many grades a skill grows while it is worn.
pub const GRADES: u8 = 3;

/// Something new that a skill lets a player do. The rules are in `crates/world/src/abilities.rs`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ability {
    /// A parry gives breath back.
    Answer,
    /// On the skill key: mates near by have their full breath again.
    Cry,
    /// On the skill key, with a weapon in the hand: it flies like an arrow.
    Hurl,
    /// A deadly blow leaves a little life, once in a long while.
    LastChance,
    /// Lies for a shorter time after a fall.
    UpAgain,
    /// Now and then gathering a crop brings much more.
    Armful,
    /// Mates near by have the same meal or drink.
    ShareFare,
    /// Sees the tracks of game without trail tea.
    Tracks,
    /// Game flees later.
    SoftStep,
    /// Builds and takes down from further away.
    LongArm,
    /// On the skill key, during a raid: the broken walls near by stand again, each at its price.
    RaiseWall,
    /// Resetting one pin resets all broken ones of the site.
    AllPins,
    /// Counts for more than one at an old machine.
    QuickStudy,
    /// The nearest raider on the own land is pointed out.
    SenseRaiders,
    /// More traps on a site.
    MoreTraps,
    /// Mending one wall mends those around it.
    MendRound,
    /// On the skill key: no blow harms the walls near by for a while.
    HoldWalls,
    /// Walking doesn't break off a treatment.
    SteadyTreating,
    /// The nearest full chest is pointed out.
    SenseChests,
    /// The horse hears the call from much further away.
    LongWhistle,
    /// On the skill key: the nearest old machine not yet searched is pointed out.
    Scan,
    /// The homing stone takes less time.
    Homing,
    /// More out of every chest.
    Thorough,
    // Tinkering, docs/plan/GEAR.md.
    /// Sees at the workbench which reactions a piece is one trait short of.
    ReadTraits,
    /// Fills the second process of a piece.
    SecondProcess,
    /// Chooses which flaw a piece gets, or keeps the one it has when it is mended.
    KeepFlaw,
    /// Changes one component of a finished piece, which keeps its habits.
    Recast,
    /// Winds a spring beyond full, for a while and at its peril.
    Overwind,
    /// Parrying and stepping aside turn the own spring a little.
    QuickWind,
    /// The tool arm carries two heads and changes them in a fight.
    TwinHeads,
    /// A mix takes one more reagent.
    FourthMeasure,
    /// On the skill key, with a flask in the belt: lays it as a trap that bursts when somebody comes near.
    LongFuse,
    /// Own clouds harm and hide mates less than others.
    SureBrew,
    /// A plate that falls off takes the whole blow with it.
    CatchPlate,
    // Of the guilds, docs/plan/CALLINGS.md.
    /// Finds ore with a dowsing rod.
    Dowse,
    /// Hears the lodes far below as well.
    DeepEar,
    /// A reading tells how rich the vein is.
    Assay,
    /// A reading tells the quarter of the sky that it comes from.
    Bearing,
    /// A machine that they refine takes one step more.
    ExtraPoint,
    /// Lending a machine a hand helps those of the craft around it, too.
    WideDrive,
    // Of the outer rings of the skill web, docs/plan/SKILLS.md.
    /// Whoever strikes somebody down has breath again.
    SecondWind,
    /// Is shown where somebody is whom they have just wounded.
    RedThread,
    /// Struck down, they give their mates near by their full breath.
    LastWord,
    /// Whoever strikes somebody down gets a part of their life back.
    BloodPrice,
    /// The nearest stray or wolf is pointed out.
    SenseStrays,
    /// One damaged wall after the other mends by itself while they are on their own land.
    SlowMending,
    /// Striking down a raider at home ends the rest of all their skills.
    Sally,
    /// The nearest own machine that stands still is pointed out.
    Overseer,
    /// What is put into a machine goes into those of its kind around it as well.
    FeedRound,
    /// Lends every machine a hand, whatever its craft.
    AnyCraft,
    /// Mending leaves no scar on a piece.
    NoScar,
    /// A meal also closes light wounds and gives life back.
    Broth,
    /// Lends the machines of a farm a hand without the guild for it.
    FarmHand,
    /// An opened chest tells of a vein that the team doesn't know yet.
    OldMaps,
    /// Striking somebody down on the own land gives breath to every mate near by.
    Rally,
    /// On the skill key, during a raid: traps and alarms that raiders have put out of order work again.
    ResetTraps,
    /// Steps taken out of a refined machine give a part of their goods back.
    Salvage,
    /// Wolves and boar leave them alone.
    BeastFriend,
    /// A crop gathered by hand also feeds.
    Forage,
}

impl Ability {
    /// How the content calls them.
    pub const ALL: [(&'static str, Self); 59] = [
        ("answer", Self::Answer),
        ("cry", Self::Cry),
        ("hurl", Self::Hurl),
        ("last_chance", Self::LastChance),
        ("up_again", Self::UpAgain),
        ("armful", Self::Armful),
        ("share_fare", Self::ShareFare),
        ("tracks", Self::Tracks),
        ("soft_step", Self::SoftStep),
        ("long_arm", Self::LongArm),
        ("raise_wall", Self::RaiseWall),
        ("all_pins", Self::AllPins),
        ("quick_study", Self::QuickStudy),
        ("sense_raiders", Self::SenseRaiders),
        ("more_traps", Self::MoreTraps),
        ("mend_round", Self::MendRound),
        ("hold_walls", Self::HoldWalls),
        ("steady_treating", Self::SteadyTreating),
        ("sense_chests", Self::SenseChests),
        ("long_whistle", Self::LongWhistle),
        ("scan", Self::Scan),
        ("homing", Self::Homing),
        ("thorough", Self::Thorough),
        ("read_traits", Self::ReadTraits),
        ("second_process", Self::SecondProcess),
        ("keep_flaw", Self::KeepFlaw),
        ("recast", Self::Recast),
        ("overwind", Self::Overwind),
        ("quick_wind", Self::QuickWind),
        ("twin_heads", Self::TwinHeads),
        ("fourth_measure", Self::FourthMeasure),
        ("long_fuse", Self::LongFuse),
        ("sure_brew", Self::SureBrew),
        ("catch_plate", Self::CatchPlate),
        ("dowse", Self::Dowse),
        ("deep_ear", Self::DeepEar),
        ("assay", Self::Assay),
        ("bearing", Self::Bearing),
        ("extra_point", Self::ExtraPoint),
        ("wide_drive", Self::WideDrive),
        ("second_wind", Self::SecondWind),
        ("red_thread", Self::RedThread),
        ("last_word", Self::LastWord),
        ("blood_price", Self::BloodPrice),
        ("sense_strays", Self::SenseStrays),
        ("slow_mending", Self::SlowMending),
        ("sally", Self::Sally),
        ("overseer", Self::Overseer),
        ("feed_round", Self::FeedRound),
        ("any_craft", Self::AnyCraft),
        ("no_scar", Self::NoScar),
        ("broth", Self::Broth),
        ("farm_hand", Self::FarmHand),
        ("old_maps", Self::OldMaps),
        ("rally", Self::Rally),
        ("reset_traps", Self::ResetTraps),
        ("salvage", Self::Salvage),
        ("beast_friend", Self::BeastFriend),
        ("forage", Self::Forage),
    ];
}

/// Something that players learn by doing. See `docs/plan/SKILLS.md`.
#[derive(Clone, Debug)]
pub struct Skill {
    /// How saves and messages call it.
    pub number: u8,
    pub id: String,
    /// Its place in [`BRANCHES`].
    pub branch: u8,
    /// A crossing lies between two branches. It takes a rank in both, and uses up none of either.
    pub with: Option<u8>,
    /// How far out it lies in the web. All that it needs lies further in.
    pub ring: u8,
    /// One skill of each of these groups comes before it.
    pub needs: Vec<Vec<u8>>,
    /// Whoever has this one can't have it. Only these take something, too.
    pub not_with: Option<u8>,
    /// The least rank in its branches.
    pub rank: u8,
    /// From which stage of the team it can be learned, counted from 1.
    pub stage: u32,
    /// What it changes at each grade, from the first day on.
    pub knacks: [Knack; GRADES as usize + 1],
    pub ability: Option<Ability>,
    /// What such hands can make besides what everybody can, and with which grade.
    pub by_hand: Vec<(RecipeId, u8)>,
    /// Balance numbers that are different for such a player: in percent more or less from the first day on, and with
    /// each grade.
    pub tunes: BTreeMap<String, (i32, i32)>,
}

impl Skill {
    /// What it makes of whoever wears it. `grade` is only asked of a skill in which that makes a difference.
    pub fn knack(&self, grade: impl FnOnce() -> u8) -> &Knack {
        let grows = self.knacks[0] != self.knacks[usize::from(GRADES)];
        &self.knacks[if grows { usize::from(grade().min(GRADES)) } else { 0 }]
    }

    /// Whether hands of this grade can make it.
    pub fn makes(&self, recipe: RecipeId, grade: u8) -> bool {
        self.by_hand.iter().any(|(r, from)| *r == recipe && *from <= grade)
    }

    /// Whether practice in this branch is practice for it.
    pub fn is_of(&self, branch: u8) -> bool {
        self.branch == branch || self.with == Some(branch)
    }
}

/// Something that heals. Percentages are of a whole life and of a whole part of the body.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Treatment {
    pub item: ItemId,
    pub seconds: u32,
    pub life_pct: u32,
    pub part_pct: u32,
    /// It brings neither life nor part above this.
    pub most_pct: u32,
    /// Only for arms and legs.
    pub limbs: bool,
    /// For the whole body at once.
    pub all_parts: bool,
    /// The bleeding it stops: 1 any but a heavy one, 2 every one.
    pub stops: u8,
    /// It holds a broken bone in place.
    pub sets_bone: bool,
    /// So many seconds no leg hurts.
    pub numbs_s: u32,
}

/// A meal or a drink.
#[derive(Clone, Debug)]
pub struct Fare {
    pub item: ItemId,
    /// A player has one meal and one drink at a time.
    pub drink: bool,
    /// What it gives back of the 100 of food and of water.
    pub food: u8,
    pub water: u8,
    pub knack: Knack,
}
