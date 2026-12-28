//! Tools that are put together from parts, docs/plan/TOOLS.md: a head that says how it works, the metal of it, a handle
//! and what is bound around that. Which parts there are and what each is good for is data (`tool_parts`).

use crate::*;

/// Where a part belongs. In this order they are packed in `Piece::parts`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum ToolSlot {
    Head,
    Metal,
    Haft,
    Binding,
}

impl ToolSlot {
    pub const ALL: [(Self, &'static str); 4] =
        [(Self::Head, "head"), (Self::Metal, "metal"), (Self::Haft, "haft"), (Self::Binding, "binding")];
    pub fn id(self) -> &'static str {
        Self::ALL[self as usize].1
    }
}

/// Beside what is on in each of [`PLACES`], a kit keeps from this place on which tool of each kind somebody has chosen,
/// in the order of [`ToolKind`].
pub const CHOSEN_TOOLS: u8 = 16;

/// The bits of each slot in `Piece::parts`, from the lowest on.
const BITS: [u32; 4] = [3, 4, 3, 3];

/// What a head does that no other does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Trick {
    /// Nothing: it is only quick.
    Plain,
    /// As soon as there is enough of what it got, that becomes these goods, as the recipe has it whose only input it is.
    Makes { into: ItemId },
    /// A tree that comes down gives so many percent of its pieces more.
    Crown { pct: u32 },
    /// A tree comes down after so many percent of its pieces, the rest comes with it, and nothing more.
    Notch { pct: u32 },
    /// Gets what is so many levels too hard for its metal, at this pace.
    Deeper { levels: u8, pace_pct: u32 },
    /// Two pieces at once, of what needs no better tool than this level, and nothing harder.
    Twice { upto: u8 },
    /// Every so manieth piece brings one of something else with it, if its metal is hard enough for that.
    Finds { every: u32, what: Vec<(ItemId, ItemId)> },
    /// Whoever goes on without a break gets faster, up to this pace after so many pieces.
    Swing { to_pct: u32, pieces: u32 },
    /// A rod that hears only what its metal calls, so much further.
    Needle { reach_pct: u32 },
    /// A rod whose rings are so much narrower, and that listens so much longer.
    Fine { ring_pct: u32, time_pct: u32 },
}

/// What a metal hears as the tip of a rod.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Hears {
    pub level: u8,
    pub reach_pct: u32,
    /// Like calls to like: these it hears from further off.
    pub calls: Vec<ItemId>,
}

#[derive(Clone, Debug)]
pub struct ToolPart {
    pub id: String,
    pub slot: ToolSlot,
    /// How saves and messages call it, together with its slot, and a head with its tool too. Number 0 is what the
    /// factory uses.
    pub number: u8,
    pub stage: StageId,
    /// The tools that it fits. Empty: all of them. A head fits one.
    pub tools: Vec<ToolKind>,
    /// What it is of. A head is of its metal, and an empty binding of nothing.
    pub item: Option<ItemId>,
    pub amount: u32,
    pub pace_pct: u32,
    pub wear_pct: u32,
    /// How often it finds something, and how fast the tool takes on habits.
    pub luck_pct: u32,
    pub learn_pct: u32,
    /// How hard a metal is, as `ByTool` counts.
    pub level: u8,
    pub hears: Option<Hears>,
    /// What a head is good for that hands would get without any tool.
    pub goods: Vec<ItemId>,
    pub trick: Trick,
    /// The first part that it is for the reactions of gear.
    pub base: Option<String>,
}

/// The numbers of the parts, in the order of [`ToolSlot`].
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct ToolMake(pub [u8; 4]);

impl ToolMake {
    pub fn packed(self) -> u32 {
        let (mut all, mut at) = (0, 0);
        for (n, bits) in self.0.into_iter().zip(BITS) {
            all |= u32::from(n) << at;
            at += bits;
        }
        all
    }
    pub fn from_packed(packed: u32) -> Option<Self> {
        let (mut new, mut rest) = ([0; 4], packed);
        for (n, bits) in new.iter_mut().zip(BITS) {
            *n = (rest & ((1 << bits) - 1)) as u8;
            rest >>= bits;
        }
        (rest == 0).then_some(Self(new))
    }
    /// Whether a part of this number can be kept in this slot.
    pub(crate) fn has_room(slot: ToolSlot, number: u8) -> bool {
        u32::from(number) < 1 << BITS[slot as usize]
    }
}

/// A tool of somebody's own, that is, a piece of gear.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OwnTool {
    /// Which of the pieces it is.
    pub n: usize,
    pub item: ItemId,
    /// As `Piece::parts` has them.
    pub parts: u32,
    /// The one of its kind that they had in the hand last.
    pub chosen: bool,
}

/// What a tool of certain parts can do.
#[derive(Clone, Copy, Debug)]
pub struct Made<'a> {
    pub kind: ToolKind,
    pub parts: [&'a ToolPart; 4],
}

/// How a rod hears.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RodHears {
    pub item: ItemId,
    /// Which of the own pieces it is, if it is one.
    pub own: Option<usize>,
    pub level: u8,
    pub reach_pct: u32,
    pub ring_pct: u32,
    pub time_pct: u32,
    /// What it hears from further off than anything else.
    pub calls: Vec<ItemId>,
    pub calls_pct: u32,
    /// It hears nothing else.
    pub only: bool,
}

impl RodHears {
    fn plain(item: ItemId, tool: Tool) -> Self {
        let (own, calls) = (None, vec![]);
        let (level, reach_pct) = (tool.level, tool.pace_pct);
        Self { item, own, level, reach_pct, ring_pct: 100, time_pct: 100, calls, calls_pct: 100, only: false }
    }
    /// How far it hears this ore, in percent. `None`: not at all.
    pub fn reach(&self, ore: ItemId, level: u8) -> Option<u32> {
        let calls = self.calls.contains(&ore);
        let hears = level <= self.level && (calls || !self.only);
        hears.then_some(if calls { self.reach_pct * self.calls_pct / 100 } else { self.reach_pct })
    }
}

fn of(all: u32, pct: u32) -> u32 {
    (all * pct + 50) / 100
}

impl<'a> Made<'a> {
    pub fn head(&self) -> &'a ToolPart {
        self.parts[ToolSlot::Head as usize]
    }
    pub fn metal(&self) -> &'a ToolPart {
        self.parts[ToolSlot::Metal as usize]
    }
    pub fn trick(&self) -> &'a Trick {
        &self.head().trick
    }
    fn all(&self, pct: impl Fn(&ToolPart) -> u32) -> u32 {
        self.parts.iter().fold(100, |sum, p| of(sum, pct(p)))
    }
    pub fn pace_pct(&self) -> u32 {
        self.all(|p| p.pace_pct)
    }
    pub fn wear_pct(&self) -> u32 {
        self.all(|p| p.wear_pct).max(1)
    }
    pub fn luck_pct(&self) -> u32 {
        self.all(|p| p.luck_pct)
    }
    pub fn learn_pct(&self) -> u32 {
        self.all(|p| p.learn_pct)
    }
    pub fn level(&self) -> u8 {
        self.metal().level
    }
    /// How fast it gets something, in percent of bare hands; `over_pct` for each level that its metal is harder than it
    /// has to be. `None`: it can't.
    pub fn pace_at(&self, content: &Content, item: ItemId) -> Option<u32> {
        let needs = content.item(item)?.by_tool;
        let (level, pace) = (self.level(), self.pace_pct());
        let least = match needs {
            Some(needs) if needs.kind == self.kind => needs.level,
            _ => return self.head().goods.contains(&item).then_some(pace),
        };
        match self.trick() {
            Trick::Twice { upto } if least > *upto => return None,
            Trick::Deeper { levels, pace_pct } if least > level => {
                return (least <= level + levels).then_some(of(pace, *pace_pct));
            }
            _ if least > level => return None,
            _ => {}
        }
        let over_pct = content.balance.get("tool_over_pct").map_or(0, |n| (*n).clamp(0, 50) as u32);
        Some(of(pace, 100 + over_pct * u32::from(level - least)))
    }
    /// After how many pieces of this something else comes along, and what. `None`: it never does.
    pub fn finds(&self, content: &Content, item: ItemId) -> Option<(u32, ItemId)> {
        let Trick::Finds { every, what } = self.trick() else { return None };
        let found = what.iter().find(|(of, _)| *of == item)?.1;
        let hard = content.item(found)?.by_tool.map_or(0, |t| t.level);
        (hard <= self.level()).then(|| ((every * 100).div_ceil(self.luck_pct().max(1)).max(2), found))
    }
    /// What it is made of, each of the goods once.
    pub fn cost(&self) -> Amounts {
        self.cost_of(|_| true)
    }
    fn cost_of(&self, which: impl Fn(ToolSlot) -> bool) -> Amounts {
        let mut cost: Amounts = vec![];
        for p in self.parts.into_iter().filter(|p| which(p.slot)) {
            let item = if p.slot == ToolSlot::Head { self.metal().item } else { p.item };
            // how much of the metal it takes says the head
            let amount = if p.slot == ToolSlot::Metal { 0 } else { p.amount };
            let Some(item) = item.filter(|_| amount > 0) else { continue };
            match cost.iter_mut().find(|(i, _)| *i == item) {
                Some((_, n)) => *n += amount,
                None => cost.push((item, amount)),
            }
        }
        cost
    }
    /// What it takes to turn `old` into this: every part that is another one. A new head and new metal are one piece.
    pub fn cost_from(&self, old: &Made) -> Amounts {
        let new = |slot: ToolSlot| self.parts[slot as usize].number != old.parts[slot as usize].number;
        let head = new(ToolSlot::Head) || new(ToolSlot::Metal);
        self.cost_of(|slot| if slot == ToolSlot::Head { head } else { new(slot) })
    }
    /// The first parts for the reactions of gear.
    pub fn base(&self) -> Vec<String> {
        self.parts.iter().filter_map(|p| p.base.clone()).collect()
    }
    fn as_rod(&self, item: ItemId, own: usize) -> Option<RodHears> {
        let metal = self.metal().hears.as_ref().filter(|_| self.kind == ToolKind::Rod)?;
        let mut rod = RodHears::plain(item, Tool { kind: self.kind, level: metal.level, pace_pct: metal.reach_pct });
        (rod.own, rod.calls) = (Some(own), metal.calls.clone());
        // the metal says how far, everything else how soon
        let pace = self.all(|p| if p.slot == ToolSlot::Metal { 100 } else { p.pace_pct });
        rod.time_pct = 100 * 100 / pace.max(1);
        rod.calls_pct = 125;
        match self.trick() {
            Trick::Needle { reach_pct } => (rod.only, rod.calls_pct) = (true, *reach_pct),
            Trick::Fine { ring_pct, time_pct } => {
                (rod.ring_pct, rod.time_pct) = (*ring_pct, of(rod.time_pct, *time_pct));
            }
            Trick::Deeper { levels, pace_pct } => {
                (rod.level, rod.reach_pct) = (rod.level + levels, of(rod.reach_pct, *pace_pct));
            }
            _ => {}
        }
        Some(rod)
    }
}

impl Content {
    /// The part of this number in this slot of a tool.
    pub fn tool_part(&self, kind: ToolKind, slot: ToolSlot, number: u8) -> Option<&ToolPart> {
        self.tool_parts.iter().find(|p| p.slot == slot && p.number == number && p.fits(kind))
    }

    /// What tool these goods are when somebody has them as a piece of gear that is put together from such parts.
    pub fn made(&self, item: ItemId, parts: u32) -> Option<Made<'_>> {
        let kind = self.item(item)?.tool?.kind;
        self.gear.pattern(item)?;
        let make = ToolMake::from_packed(parts)?.0;
        let mut all = ToolSlot::ALL.into_iter().map(|(slot, _)| self.tool_part(kind, slot, make[slot as usize]));
        let mut next = || all.next().flatten();
        Some(Made { kind, parts: [next()?, next()?, next()?, next()?] })
    }

    /// The tools among somebody's pieces, each given as its goods, first parts and tag. `on` says the tag of what is on
    /// in a place, see [`CHOSEN_TOOLS`].
    pub fn own_tools(
        &self,
        pieces: impl Iterator<Item = (ItemId, u32, u16)>,
        on: impl Fn(u8) -> Option<u16>,
    ) -> Vec<OwnTool> {
        let own = |(n, (item, parts, tag)): (usize, (ItemId, u32, u16))| {
            let kind = self.made(item, parts)?.kind;
            Some(OwnTool { n, item, parts, chosen: tag > 0 && on(CHOSEN_TOOLS + kind as u8) == Some(tag) })
        };
        pieces.enumerate().filter_map(own).collect()
    }

    /// The goods that count as a tool of this kind which is put together from parts.
    pub fn tool_goods(&self, kind: ToolKind) -> Option<ItemId> {
        let is = |i: &Item| i.tool.is_some_and(|t| t.kind == kind);
        let mut all = self.items.iter().enumerate().filter(|(_, i)| is(i)).map(|(n, _)| ItemId(n as u16));
        all.find(|i| self.gear.pattern(*i).is_some())
    }

    /// How fast goods in a bag get something, if they are a tool for it. One that is also made from parts works like the
    /// plain one of them.
    fn bag_tool_at(&self, tool: ItemId, item: ItemId) -> Option<u32> {
        let is = self.item(tool)?.tool?;
        match self.item(item)?.by_tool {
            Some(needs) => (needs.kind == is.kind && is.level >= needs.level).then_some(is.pace_pct),
            None => {
                let head = self.tool_part(is.kind, ToolSlot::Head, 0)?;
                head.goods.contains(&item).then_some(is.pace_pct)
            }
        }
    }

    /// What hands get where `item` is, with what is in the bag and the tools of one's own. Of those the chosen one goes
    /// first if it can do it, and then the fastest of all.
    pub fn by_hand(&self, item: ItemId, in_bag: impl Fn(ItemId) -> u32, own: &[OwnTool]) -> ByHand {
        let plain = ByHand { item, tool: None, own: None, pace_pct: 100, lacks: None };
        if self.balance.get("tools_needed").is_none_or(|n| *n == 0) || self.item(item).is_none() {
            return plain;
        }
        let mut best: Option<(bool, u32, ByHand)> = None;
        let mut better = |chosen: bool, pace_pct: u32, tool: ItemId, own: Option<usize>| {
            if best.as_ref().is_none_or(|b| (chosen, pace_pct) > (b.0, b.1)) {
                best = Some((chosen, pace_pct, ByHand { tool: Some(tool), own, pace_pct, ..plain }));
            }
        };
        for o in own {
            if let Some(pace) = self.made(o.item, o.parts).and_then(|m| m.pace_at(self, item)) {
                better(o.chosen, pace, o.item, Some(o.n));
            }
        }
        let tools = || self.items.iter().enumerate().filter(|(_, i)| i.tool.is_some()).map(|(n, _)| ItemId(n as u16));
        for tool in tools().filter(|t| in_bag(*t) > 0) {
            if let Some(pace) = self.bag_tool_at(tool, item) {
                better(false, pace, tool, None);
            }
        }
        if let Some((_, _, best)) = best {
            return best;
        }
        let Some(needs) = self.item(item).and_then(|i| i.by_tool) else { return plain };
        let good = tools().filter_map(|t| Some((t, self.item(t)?.tool?)));
        let good = good.filter(|(_, t)| t.kind == needs.kind && t.level >= needs.level);
        let lacks = good.min_by_key(|(_, t)| t.level).map(|(i, _)| i);
        ByHand { item: needs.without, lacks, ..plain }
    }

    /// The rod that somebody hears with: of their own ones the chosen one, or else the best of all. `ore` is what they
    /// look for; a rod that can hear it goes before others.
    pub fn best_rod(
        &self,
        ore: Option<ItemId>,
        bag: impl Iterator<Item = ItemId>,
        own: &[OwnTool],
    ) -> Option<RodHears> {
        let made = own.iter().filter_map(|o| {
            let rod = self.made(o.item, o.parts)?.as_rod(o.item, o.n)?;
            Some((o.chosen, rod))
        });
        let plain = bag.filter_map(|item| {
            let tool = self.item(item)?.tool.filter(|t| t.kind == ToolKind::Rod)?;
            Some((false, RodHears::plain(item, tool)))
        });
        let hears = |rod: &RodHears| ore.is_none_or(|o| rod.reach(o, self.rod_for(o)).is_some());
        made.chain(plain).max_by_key(|(chosen, r)| (hears(r), *chosen, r.level, r.reach_pct, r.item)).map(|(_, r)| r)
    }

    /// The recipe by which a head turns what it got into something else, from the goods of this one kind alone.
    pub fn makes(&self, from: ItemId, into: ItemId) -> Option<(RecipeId, &Recipe)> {
        let all = (0..).map(RecipeId).zip(&self.recipes);
        all.into_iter().find(|(_, r)| {
            r.by_hand
                && r.region.is_none()
                && matches!(r.inputs[..], [(i, _)] if i == from)
                && r.outputs.len() == 1
                && r.outputs[0].0 == into
        })
    }
}

impl ToolPart {
    pub fn fits(&self, kind: ToolKind) -> bool {
        self.tools.is_empty() || self.tools.contains(&kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn real() -> Content {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/data");
        Content::load(std::path::Path::new(root)).unwrap()
    }

    /// A tool of the parts with these names.
    fn make(c: &Content, names: [&str; 4]) -> (ItemId, u32) {
        let part = |id: &str| c.tool_parts.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("{id}"));
        let kind = part(names[0]).tools[0];
        (c.tool_goods(kind).unwrap(), ToolMake(names.map(|n| part(n).number)).packed())
    }

    #[test]
    fn parts_are_packed_and_come_back() {
        for make in [[0, 0, 0, 0], [7, 15, 7, 7], [3, 9, 1, 0], [0, 0, 0, 5]] {
            assert_eq!(ToolMake::from_packed(ToolMake(make).packed()), Some(ToolMake(make)));
        }
        assert_eq!(ToolMake::from_packed(1 << 13), None);
        assert!(ToolMake([7, 15, 7, 7]).packed() < 1 << 23, "a piece keeps no more bits");
    }

    #[test]
    fn a_plain_tool_from_parts_is_what_the_factory_makes() {
        let c = real();
        for kind in [ToolKind::Axe, ToolKind::Pick, ToolKind::Spade, ToolKind::Sickle] {
            let item = c.tool_goods(kind).unwrap();
            let (made, tool) = (c.made(item, 0).unwrap(), c.item(item).unwrap().tool.unwrap());
            assert_eq!((made.level(), made.pace_pct(), made.wear_pct()), (tool.level, tool.pace_pct, 100), "{kind:?}");
        }
        let rod = c.tool_goods(ToolKind::Rod).unwrap();
        let (own, tool) = ([OwnTool { n: 0, item: rod, parts: 0, chosen: false }], c.item(rod).unwrap().tool.unwrap());
        let hears = c.best_rod(None, std::iter::empty(), &own).unwrap();
        assert_eq!((hears.level, hears.reach_pct, hears.own), (tool.level, tool.pace_pct, Some(0)));
    }

    #[test]
    fn each_head_gets_what_it_is_for() {
        let c = real();
        let item = |id: &str| c.find_item(id).unwrap();
        let pace = |names: [&str; 4], of: &str| {
            let (tool, parts) = make(&c, names);
            c.made(tool, parts).unwrap().pace_at(&c, item(of))
        };
        let iron = |head: &'static str| [head, "metal_iron", "haft_oak", "bare"];
        // iron breaks tin but no gold; the gad does, slowly
        assert!(pace(iron("mining"), "tin_ore").is_some() && pace(iron("mining"), "gold_ore").is_none());
        let slow = pace(iron("gad"), "gold_ore").unwrap();
        assert!(slow < pace(iron("gad"), "tin_ore").unwrap() / 2);
        assert_eq!(pace(["gad", "metal_copper", "haft_oak", "bare"], "gold_ore"), None);
        // two at once, but only of what is soft
        assert!(pace(iron("breaking"), "iron_ore").is_some() && pace(iron("breaking"), "tin_ore").is_none());
        // harder than it has to be is quicker
        assert!(
            pace(["mining", "metal_sky", "haft_oak", "bare"], "iron_ore")
                > pace(["mining", "metal_sky", "haft_oak", "bare"], "gold_ore")
        );
        // no axe breaks rock, and no pick reaps
        assert!(pace(iron("felling"), "oak_log").is_some() && pace(iron("felling"), "iron_ore").is_none());
        assert!(pace(iron("mining"), "clay").is_none() && pace(iron("digging_head"), "clay").is_some());
        assert!(pace(iron("herding"), "wool").is_some() && pace(iron("reaping_head"), "wool").is_none());
        // what a seam holds has to be soft enough for the metal
        let finds = |metal: &str, of: &str| {
            let (tool, parts) = make(&c, ["feather", metal, "haft_oak", "bare"]);
            c.made(tool, parts).unwrap().finds(&c, item(of))
        };
        assert_eq!(finds("metal_iron", "iron_ore"), None);
        assert_eq!(finds("metal_steel", "iron_ore"), Some((24, item("sky_iron"))));
    }

    #[test]
    fn the_chosen_tool_goes_first_and_the_one_that_can_do_it_before_that() {
        let c = real();
        let [log, gold] = ["oak_log", "gold_ore"].map(|i| c.find_item(i).unwrap());
        let own = |n: usize, names: [&str; 4], chosen: bool| {
            let (item, parts) = make(&c, names);
            OwnTool { n, item, parts, chosen }
        };
        let [fast, split] =
            [["felling", "metal_sky", "haft_oak", "bare"], ["splitting", "metal_iron", "haft_oak", "bare"]];
        let nothing = |_: ItemId| 0;
        assert_eq!(c.by_hand(log, nothing, &[own(0, fast, false), own(1, split, true)]).own, Some(1));
        assert_eq!(c.by_hand(log, nothing, &[own(0, fast, false), own(1, split, false)]).own, Some(0));
        let picks = [
            own(0, ["mining", "metal_iron", "haft_oak", "bare"], true),
            own(1, ["mining", "metal_steel", "haft_oak", "bare"], false),
        ];
        assert_eq!(c.by_hand(gold, nothing, &picks).own, Some(1), "the chosen one is too soft");
        let steel = c.find_item("steel_axe").unwrap();
        let bag = |i: ItemId| u32::from(i == steel);
        assert_eq!(c.by_hand(log, bag, &[own(0, split, false)]).tool, Some(steel), "the faster one, when nobody chose");
        assert_eq!(c.by_hand(gold, nothing, &[]).lacks, c.find_item("steel_pick"));
        assert_eq!(c.by_hand(c.find_item("clay").unwrap(), nothing, &[]).pace_pct, 100, "hands dig clay");
    }

    #[test]
    fn a_needle_hears_only_what_its_tip_calls() {
        let c = real();
        let [copper, coal, tin, gold] = ["copper_ore", "coal", "tin_ore", "gold_ore"].map(|i| c.find_item(i).unwrap());
        let rod = |names: [&str; 4]| {
            let (item, parts) = make(&c, names);
            c.best_rod(None, std::iter::empty(), &[OwnTool { n: 0, item, parts, chosen: true }]).unwrap()
        };
        let reach = |r: &RodHears, ore| r.reach(ore, c.rod_for(ore));
        let forked = rod(["forked", "metal_copper", "haft_oak", "bare"]);
        let needle = rod(["needle", "metal_copper", "haft_oak", "bare"]);
        assert_eq!((reach(&forked, copper), reach(&forked, coal), reach(&forked, gold)), (Some(125), Some(100), None));
        assert_eq!((reach(&needle, copper), reach(&needle, tin), reach(&needle, coal)), (Some(190), Some(190), None));
        let bell = rod(["bell", "metal_copper", "haft_oak", "bare"]);
        assert_eq!(reach(&bell, gold), Some(60));
        let fine = rod(["pendulum", "metal_copper", "haft_oak", "bare"]);
        assert_eq!((fine.ring_pct, fine.time_pct), (55, 220));
    }

    /// Whatever somebody chooses is good at something: no head, haft or binding beats another one of its slot in
    /// everything. Of the metals the later ones are better, and each still has something that another does better.
    #[test]
    fn no_part_is_simply_the_best() {
        let c = real();
        let numbers = |p: &ToolPart| {
            let hears = p.hears.as_ref().map_or((0, 0), |h| (h.level, h.reach_pct));
            [p.pace_pct, p.wear_pct, p.luck_pct, p.learn_pct, p.level.into(), hears.0.into(), hears.1]
        };
        for a in &c.tool_parts {
            for b in c.tool_parts.iter().filter(|b| b.slot == a.slot && b.id != a.id) {
                let same = b.tools == a.tools && b.trick == Trick::Plain && b.goods == a.goods;
                let calls = |p: &ToolPart| p.hears.as_ref().map(|h| h.calls.clone());
                let beaten = same && calls(a) == calls(b) && numbers(a).iter().zip(numbers(b)).all(|(a, b)| *a >= b);
                assert!(!beaten || a.trick != Trick::Plain, "{} beats {}", a.id, b.id);
            }
        }
    }
}
