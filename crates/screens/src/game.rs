//! What the player's side knows of the running world, as far as screens need it.
//! The client core fills this from its mirror. All ids are the text ids of the content.

use crate::map::{Around, Land};
use crate::{Catalogue, PerMin, Setup, Touch};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Stack {
    pub item: String,
    pub amount: u32,
}

/// What a horse was bred to, in percent of a bought one.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct Horse {
    pub pace: u8,
    pub hardy: u8,
    pub load: u8,
    /// A foal: nobody rides or loads it yet.
    pub young: bool,
}

/// How far a machine is refined, and what the next step in each line takes and does.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Refine {
    /// As many steps as go in, with what the own hands add to that.
    pub most: u8,
    pub lines: Vec<RefineLine>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct RefineLine {
    pub id: String,
    pub steps: u8,
    /// Whether it does anything for a machine of this kind.
    pub useful: bool,
    /// What one step more takes, and what the machine would be like then.
    pub cost: Vec<Stack>,
    pub then: Touch,
}

/// The room around a machine, docs/plan/HALLS.md.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Hall {
    /// The machine it is told for.
    pub machine: String,
    /// Light, air and calm.
    pub parts: Vec<HallPart>,
    /// The walls are closed all round, and enough of the roof is.
    pub closed: bool,
    pub roof_pct: u8,
    /// What is still open lies above the walls of the ground floor.
    pub high: bool,
    /// The guild whose craft all machines in it are; empty for none.
    pub kin: String,
    pub plan: HallPlan,
}

/// One of the qualities of a room: what it gives a machine now, and one step further.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct HallPart {
    pub id: String,
    /// How far it is now, and how far it will be as soon as the room is closed.
    pub step: u8,
    pub promise: u8,
    /// How much of the shell gives it, in percent, and from how much on each step counts.
    pub share: u8,
    pub from: Vec<u8>,
    /// How much the machine makes of it, up to 3.
    pub likes: u8,
    /// What the machine gets from the step that is promised, and from the one after it.
    pub gives: Touch,
    pub then: Touch,
}

/// A room from above. Squares are half a metre wide: so many in a row, from this one on.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct HallPlan {
    /// `[row, first, count]`: the floor, and what of it lies under the open sky.
    pub floor: Vec<[i32; 3]>,
    pub bare: Vec<[i32; 3]>,
    pub walls: Vec<HallWall>,
    /// Where a wall is missing: a line in metres.
    pub openings: Vec<[f64; 4]>,
    pub machines: Vec<HallMachine>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct HallWall {
    /// West, south, east and north, in metres.
    pub at: [f64; 4],
    /// Light, air and calm, in percent.
    pub gives: [u8; 3],
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct HallMachine {
    pub at: [f64; 4],
    /// The one that the room is told for.
    pub own: bool,
    /// It makes something of the room.
    pub likes: bool,
}

/// A machine that stands in the world.
#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Standing {
    pub entity: u64,
    pub machine: String,
    /// Its recipe, resource or fuel; empty when none is chosen.
    pub work: String,
    /// The recipes a pattern takes in turn; empty for every other machine.
    pub pattern: Vec<String>,
    pub setup: Setup,
    /// The key part of its tier has been stolen, so it works one tier lower.
    pub key_part_gone: bool,
    /// The guild whose craft it carries; empty for none.
    pub craft: String,
    /// The master works of that craft, one for each rank from the first on, and who has it from: empty where nobody knows.
    pub craft_works: Vec<String>,
    pub maker: String,
    /// How far it is refined; `None` for everything that can't be.
    pub refine: Option<Refine>,
    /// The room it stands in; `None` for what belongs outdoors, and where nobody asked.
    pub hall: Option<Hall>,
    /// Whether the own player can lend it a hand.
    pub may_drive: bool,
    /// The region it stands in; empty where that isn't known.
    pub country: String,
    pub height_m: f64,
    /// How rich its vein is; 100 for everything that isn't an extractor.
    pub richness_pct: f64,
    pub on: bool,
    /// `working`, `waiting`, `blocked`, `no_power`, `off` or `no_recipe`.
    pub state: String,
    /// The item it waits for or is blocked by.
    pub about: String,
    /// How far the current run is.
    pub done_pct: f64,
    /// How much of the last minute it has worked, in percent; `None` where the core doesn't say.
    pub worked: Option<u8>,
    /// What lies inside. A chest has one entry for each slot in use.
    pub holds: Vec<Stack>,
    /// Where it stands, metres east and north. `None` where the core doesn't say.
    pub at: Option<[f64; 2]>,
    /// Set when this is a horse's saddlebags.
    pub horse: Option<Horse>,
    /// Of a machine that makes noise at work.
    pub noise: Option<Noise>,
}

/// How far a machine is heard, and what muffling it does.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Noise {
    pub muffled: bool,
    /// So many metres off it is heard by itself while it works.
    pub heard_m: u32,
    /// Its part of all the noise of its site now, in percent.
    pub share_pct: u8,
    /// How far its whole site is heard now.
    pub site_m: u32,
    /// What muffling takes, which comes back when it is taken off.
    pub cost: Vec<Stack>,
    /// A muffled machine works this fast, in percent.
    pub speed_pct: u32,
}

/// How far the factory is heard now, and its loudest machines.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct FactoryNoise {
    pub heard_m: u32,
    /// The three loudest, each with how far it is heard by itself.
    pub loudest: Vec<(String, u32)>,
}

impl Default for Standing {
    fn default() -> Self {
        Self {
            entity: 0,
            machine: String::new(),
            work: String::new(),
            pattern: Vec::new(),
            setup: Setup::default(),
            key_part_gone: false,
            craft: String::new(),
            craft_works: Vec::new(),
            maker: String::new(),
            refine: None,
            hall: None,
            may_drive: false,
            country: String::new(),
            height_m: 0.0,
            richness_pct: 100.0,
            on: true,
            state: "working".to_owned(),
            about: String::new(),
            done_pct: 0.0,
            worked: None,
            holds: Vec::new(),
            at: None,
            horse: None,
            noise: None,
        }
    }
}

impl Standing {
    /// The tier it works at: one lower while its key part is gone.
    pub fn tier(&self) -> usize {
        self.setup.tier.saturating_sub(usize::from(self.key_part_gone))
    }
    /// The setting it really works with. Slots that came with a lost tier sleep.
    pub fn works_as(&self, all: &Catalogue) -> Setup {
        let tier = self.tier();
        let awake = |part: &&String| {
            all.parts.get(*part).is_some_and(|p| {
                all.slots.iter().any(|s| s.machine == self.machine && s.slot == p.slot && s.from_tier <= tier)
            })
        };
        let parts = self.setup.parts.iter().filter(awake).cloned().collect();
        Setup { tier, parts, ..self.setup.clone() }
    }
}

/// Machines that are joined by belts and make one product together.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Line {
    pub id: String,
    pub name: String,
    pub product: String,
    pub machines: BTreeSet<u64>,
    /// What comes in from outside the line.
    pub brought: Vec<PerMin>,
    /// The most its belts carry of an item a minute, where belts are the limit.
    pub belts: BTreeMap<String, f64>,
    /// Force its shaft gives.
    pub power_kw: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct BodyPart {
    pub id: String,
    pub health: f64,
    pub most: f64,
    /// `bleeding`, `heavy_bleeding`, `broken`, `ruined`, `splinted`, `limping`, `dizzy`.
    pub wounds: BTreeSet<String>,
    pub armour: String,
}

/// One choice on the gear screen that takes goods: which of the four it sets (the weapon, head, body, limbs) and to
/// what. For a weapon it is the fine one.
#[derive(Clone, Debug, Default, Deserialize, serde::Serialize)]
#[serde(default)]
pub struct Armed {
    pub sets: u8,
    pub choice: u8,
    /// Goods of it in the bag.
    pub bag: u32,
    /// Own pieces of it, and the blows the one in use has left.
    pub own: u32,
    pub left: u16,
    /// The number, from 1, of the team whose mark the piece in use carries, when it is not the own.
    pub mark: u16,
    /// The goods, and what mending the piece in use costs: empty when there is nothing to mend.
    pub item: String,
    pub cost: Vec<Stack>,
}

/// A weapon that the player owns, counted as `ff-combat` does.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct OwnWeapon {
    pub weapon: u8,
    /// What it is put together from, as `Piece::parts` of `ff-api` has it.
    pub parts: u32,
    /// Light, middling or heavy, which says what it is called, and how good it is, from 1 to 5.
    pub class: u8,
    pub tier: u8,
    /// The blows it has left, and those of a new one.
    pub left: u16,
    pub full: u16,
    /// The number, from 1, of the team whose mark it carries, when it is not the own.
    pub mark: u16,
    pub held: bool,
}

/// A treatment that is going on.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Treating {
    pub item: String,
    pub part: String,
    pub left_s: f64,
}

/// What a treatment is good for.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Treatment {
    pub item: String,
    pub cures: BTreeSet<String>,
    /// What it leaves behind, such as `splinted`.
    pub leaves: BTreeSet<String>,
    pub heals: f64,
    /// What it gives back of the life of the whole body, of 100.
    pub life: f64,
    /// It heals neither the part nor the life above so many percent; 0 = it has no such limit.
    pub most_pct: f64,
    pub seconds: f64,
    /// Which parts it works on; empty = all.
    pub parts: BTreeSet<String>,
}

/// Goods on the ground that no bag could hold.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Parcel {
    pub entity: u64,
    pub holds: Vec<Stack>,
}

/// What the team has done, for the tasks of the lessons.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Deeds {
    /// Made by hand, by item.
    pub by_hand: BTreeMap<String, u32>,
    /// Made by hand or machine since the lesson of now began, by item.
    pub made: BTreeMap<String, u32>,
    /// Finished runs, by machine and recipe.
    pub runs: BTreeMap<String, BTreeMap<String, u32>>,
    /// Kinds of machine with a belt or shaft path from the first to the second.
    pub joined: BTreeSet<(String, String)>,
    /// Kinds of machine and an item that lies in one of them.
    pub fed: BTreeSet<(String, String)>,
    /// Items of which the team carries as many as an open task asks.
    pub held: BTreeSet<String>,
    /// Tasks that were done once, as `<unlock>.<number>`. They stay done when the goods are spent.
    pub ticked: BTreeSet<String>,
}

/// One of the team, for the sign-up to a raid hour.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Member {
    pub name: String,
    /// It is the player who looks at the screen.
    pub me: bool,
    pub online: bool,
    /// Counts for how many must agree.
    pub active: bool,
    pub agrees: bool,
    /// In another world right now.
    pub abroad: bool,
}

/// Somebody of the own team who is in the world right now.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Mate {
    /// Empty for the player who looks at the screen.
    pub name: String,
    pub me: bool,
    pub guild: String,
    pub side_guild: String,
    pub trades: Vec<String>,
    /// Metres from the player to the east and to the north.
    pub to: [f64; 2],
    /// In sight, so that `look` and `worn` are known: the makes on head, body and limbs.
    pub seen: bool,
    pub look: [u8; 8],
    pub worn: [u8; 3],
}

/// A guild clock as the team knows it. One that isn't here was not found by the game.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ClockState {
    pub id: String,
    /// Metres from the player.
    pub away_m: f64,
    /// Near enough to bring goods and choose.
    pub here: bool,
    /// The team has mended it.
    pub mended: bool,
    /// 1 to 4 for what it helps with, 0 while the team has not chosen.
    pub bonus: u8,
    /// What another bonus still costs.
    pub other_bonus: Vec<Stack>,
    /// How strongly it helps, and how far.
    pub strength_pct: f64,
    pub reach_m: f64,
    /// What is still to be brought, when the team has begun.
    pub missing: Option<Vec<Stack>>,
    /// The drawings to choose one of, as ids of unlocks.
    pub drawings: Vec<String>,
}

/// The raid hour of now or the next one. The rules fill it; the screens only show it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Raid {
    /// `open`: members may agree. `signed`: enough did when signing up closed, and the team is
    /// bound. `nobody`: no other team was found. `running`. Empty when there is none.
    pub phase: String,
    /// Seconds to the start, to the end of signing up, and to the end of the hour.
    pub starts_s: f64,
    pub closes_s: f64,
    pub ends_s: f64,
    pub members: Vec<Member>,
    pub agree_need: usize,
    /// The raid in another world that the member can go over to, 0 when there is none.
    pub abroad: u64,
    /// Why the team can't sign up: `stage`, `hours`, `absent`, `suffered` or `busy`. Empty when it can.
    pub refused: String,
    /// The great event that lets nobody raid at that hour, by its kind. Empty when there is none.
    pub paused: String,
    /// Faster machines for going out, and for how many played days that still holds.
    pub bonus_pct: f64,
    pub bonus_days: f64,
}

/// Somebody of another team at the same Market Hall, and what is laid out between them and the player.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Deal {
    pub with: u32,
    pub name: String,
    /// What the player has laid out for them. `None`: nothing yet.
    pub mine: Option<Vec<Stack>>,
    pub theirs: Option<Vec<Stack>>,
    /// To be named when agreeing.
    pub their_number: u64,
    pub agreed: bool,
    pub they_agreed: bool,
}

/// The trade contract of this bell. The rules fill it; the screens only show it.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Contract {
    /// Empty when the wharf has none for the team.
    pub item: String,
    pub need: f64,
    pub first: f64,
    pub delivered: f64,
    /// Fresh from the machines, and so may be handed over.
    pub ready: f64,
    /// Of the good, in the own bag.
    pub have: f64,
    pub accepted: bool,
    pub rank: u32,
    pub coins: f64,
    pub drawing: bool,
    pub second: bool,
    /// Seconds to the end of this half, and to the end of taking it.
    pub half_s: f64,
    pub accept_s: f64,
    /// A Market Hall of the team is within reach.
    pub at_market: bool,
    /// Item ids, empty when there is none: the line that brought this order, and the one it opens.
    pub follows: String,
    pub then: String,
    /// What filling it puts in the bag.
    pub export: String,
    pub export_amount: u32,
    /// Selling this many meanwhile earns extra parts.
    pub import: String,
    pub import_amount: u32,
    pub imported: u32,
    pub honours: u32,
}

/// Something taken in a raid hour, by us or from us.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Loot {
    pub item: String,
    pub amount: u32,
    /// `part`, `sack` or `mine`.
    pub how: String,
    /// Where a key part was pulled out, and the tier that machine works at since.
    pub machine: String,
    pub tier: usize,
}

/// One raider, and what they brought home.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Taker {
    pub name: String,
    pub goods: Vec<Loot>,
}

/// How the last raid hour went.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct RaidReport {
    /// The team that raided us and the one we raided; empty when there was none.
    pub raided_by: String,
    pub raided: String,
    /// That was a team of another world whose people we don't know.
    pub by_far: bool,
    pub at_far: bool,
    pub lost: Vec<Loot>,
    pub won: Vec<Loot>,
    /// What we had in our hands abroad and didn't bring home.
    pub dropped: Vec<Loot>,
    /// Who of the raiders brought home what of ours.
    pub takers: Vec<Taker>,
    pub walls_broken: u32,
    /// And how many we broke at theirs.
    pub walls_there: u32,
    pub bonus_pct: f64,
    pub bonus_days: f64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Walls {
    pub structure: String,
    pub count: u32,
    /// Strength of the weakest piece: new ones grow while they are fed, hungry ones crumble.
    pub weakest_pct: f64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Eats {
    pub item: String,
    pub per_day: f64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct KeyParts {
    pub tier: usize,
    pub count: u32,
    pub points: u32,
}

/// An alarm or another defence tool.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Tool {
    /// The kind for names: machine or structure.
    pub text: String,
    pub id: String,
    pub on: bool,
}

/// What a wall store feeds. The rules fill it; what lies inside is in its `Standing`.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct WallStore {
    pub entity: u64,
    pub walls: Vec<Walls>,
    /// With `pct` already in it.
    pub eats: Vec<Eats>,
    /// Upkeep because of the key parts it guards; 100 is what the walls eat by themselves.
    pub pct: f64,
    pub parts: Vec<KeyParts>,
    /// Stores that count as one with this one, itself included.
    pub joined: u32,
    pub tools: Vec<Tool>,
    pub tools_most: usize,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Game {
    pub stage: String,
    /// The team has made the last delivery.
    pub finished: bool,
    /// Machines and parts of houses are raised by hand: they can be set out before their goods are there.
    pub raises: bool,
    /// Parts of the house of the great clock that stand in this world; with all of them it runs.
    pub great_clock: u8,
    /// The team's part of all that was brought to it, in whole percent.
    pub great_share: u8,
    /// How far the factory is heard; none while it is silent.
    pub noise: Option<FactoryNoise>,
    /// The room that is being built: none unless a wall or a roof is in hand near a machine that makes something of one.
    pub room: Option<Hall>,
    /// Lets others into the team. Empty without a server.
    pub join_code: String,
    /// Who of the team is here, the player first. Only the page of the team reads it.
    pub team: Vec<Mate>,
    /// The team's maker's mark, 1 to 12; 0 where there is none to choose.
    pub mark: u8,
    /// Marks that other teams have.
    pub marks_taken: Vec<u8>,
    /// The guild of the player, by id; empty without one.
    pub guild: String,
    /// The second one at their side; empty without one.
    pub side_guild: String,
    /// Whether they ever had one: only the first is free.
    pub had_side: bool,
    /// The master works that the player has ever made, in any guild, and those of them in use.
    pub works_made: BTreeSet<String>,
    pub works_used: BTreeSet<String>,
    /// Nobody else is in the team.
    pub alone: bool,
    /// Seconds for which the hands rest that were lent to a machine.
    pub hands_rest: u32,
    /// The guilds of the others in the team.
    pub mates: Vec<String>,
    pub unlocked: BTreeSet<String>,
    /// Unlocks for which a part was brought, with what is still missing.
    pub begun: BTreeMap<String, BTreeMap<String, u32>>,
    /// What the team works towards: an unlock, or `delivery:` with a stage. Empty without a goal.
    pub aim: String,
    pub delivered: BTreeMap<String, u32>,
    /// What the great delivery of the stage asks of this team. Without a word from the server it is what the content says.
    pub asked: BTreeMap<String, u32>,
    /// What part of the full amounts a team of this size is asked for in other stages, in percent. None: all of it.
    pub asked_pct: Option<u32>,
    pub bag_slots: usize,
    pub bag: Vec<Stack>,
    /// What the team has to spend at its market.
    pub coins: u64,
    /// What the market sells to the team today.
    pub offers: Vec<Offer>,
    /// The goods whose price moves. Empty without a market.
    pub market_goods: Vec<MarketGood>,
    /// Coins the team still gets in full until the next bell.
    pub market_full_left: u64,
    pub market_next_s: f64,
    pub machines: Vec<Standing>,
    /// Where stores stand that `machines` leaves out, metres east and north.
    pub stores_at: Vec<[f64; 2]>,
    pub lines: Vec<Line>,
    pub body: Vec<BodyPart>,
    /// Of 100; who loses all of it falls. None: not known.
    pub life: Option<f64>,
    /// Of 100. None: not known.
    pub food: Option<f64>,
    pub water: Option<f64>,
    pub treating: Option<Treating>,
    /// How the player chose to look: skin, without the cap, clothes dye.
    pub look: [u8; 8],
    /// The trades of the player, by id; at most two.
    pub trades: Vec<String>,
    /// The skills of the player, by id, and how many they can have.
    pub skills: Vec<String>,
    pub skills_most: u32,
    /// How far skills have grown, also those that were given back: ten times the grade, and the tenths to the next.
    pub grown: BTreeMap<String, u8>,
    /// Those that rest after use, with the seconds left.
    pub rests: BTreeMap<String, u64>,
    /// Of each branch the rank, and the tenths of the way to the next.
    pub ranks: Vec<(u8, u8)>,
    /// What the player has eaten or drunk, with the minutes it still lasts.
    pub fed: Vec<(String, u32)>,
    pub treatments: Vec<Treatment>,
    /// The tool that waits in the hand.
    pub tool: Option<String>,
    /// What the player fights with and wears: as `ff_api::GearCode` has it.
    pub gear: [u32; 5],
    /// What there is of every good that gear is put on from.
    pub armory: Vec<Armed>,
    pub weapons: Vec<OwnWeapon>,
    /// Their tools that are put together from parts.
    pub tools: Vec<crate::OwnTool>,
    /// The goods that weapons are put together from, with what is in the bag: in the order of
    /// `ff_combat::part_goods`. None: this one takes nothing.
    pub weapon_goods: Vec<Vec<Option<Stack>>>,
    pub deeds: Deeds,
    pub raid: Raid,
    /// The villages would make goods for this small team, and it has asked for none yet.
    pub village_waits: bool,
    pub contract: Contract,
    pub deals: Vec<Deal>,
    /// The page of the whole factory, as the client answers it.
    pub overview: serde_json::Value,
    /// The windows of levers, watchers and signal gates, by their entity.
    pub signals: BTreeMap<u64, serde_json::Value>,
    pub clocks: Vec<ClockState>,
    pub old_machine: Option<crate::map::OldMachine>,
    /// None before the first raid hour.
    pub raid_report: Option<RaidReport>,
    pub wall_stores: Vec<WallStore>,
    pub parcels: Vec<Parcel>,
    /// Those of the own team, by the floor above.
    pub cellars: Vec<Parcel>,
    pub land: Land,
    pub ground: crate::map::Underground,
    pub around: Around,
    pub finds: Vec<crate::map::Find>,
    pub calls: Vec<crate::map::Call>,
}

/// A good whose price moves: `percent` of its value, above 100 only for the `fresh` pieces.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct MarketGood {
    pub item: String,
    pub percent: u32,
    pub fresh: u32,
}

/// `price` in coins for one; `left` for today.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Offer {
    pub item: String,
    pub price: u64,
    pub left: u32,
}

impl Game {
    pub fn machine(&self, entity: u64) -> Option<&Standing> {
        self.machines.iter().find(|m| m.entity == entity)
    }
    /// How much the player carries of an item.
    pub fn carries(&self, item: &str) -> u32 {
        count(&self.bag, item)
    }
}

pub fn count(stacks: &[Stack], item: &str) -> u32 {
    stacks.iter().filter(|s| s.item == item).map(|s| s.amount).sum()
}
