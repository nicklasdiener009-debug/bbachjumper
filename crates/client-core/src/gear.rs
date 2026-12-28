//! What the player knows of gear, docs/plan/GEAR.md: as the server told it last, whole. The screens and the engine read
//! it from `View::kit`; what a piece comes to they work out with `ff_content::Content::sum`.

use ff_api::{GearSign, Mix, Piece, PlayerId};
use ff_base::Pos;
use ff_content::{Content, ItemId, OwnTool, RodHears, CHOSEN_TOOLS};
use ff_protocol::{ArmSeen, CloudSeen, GearLook, GearNews, GearSight, VatSeen};

/// The place of the tool, see `ff_content::PLACES`.
const TOOL: u8 = 8;

/// Signs that nobody has taken are forgotten from so many on.
const MOST_SIGNS: usize = 100;

/// The goods that are heads of the tool arm, in the order of `Shown::arm`, from 1.
const ARM_HEADS: [&str; 3] = ["arm_hook", "arm_claw", "arm_drill"];

/// What everybody sees of somebody's gear, as the engine gets it (`ff_client.h`).
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Shown {
    /// Two bits each for head, body and limbs: 0 whole, 1 dented, 2 some plates gone, 3 most gone.
    pub plates: u8,
    /// 0 none, 1 hook, 2 claw, 3 drill.
    pub arm: u8,
    /// 0 rests, 1 reaches out, 2 holds on or works, 3 comes back.
    pub arm_does: u8,
    pub arm_at: Pos,
    pub arm_goods: Option<ItemId>,
}

#[derive(Default)]
pub struct Kit {
    /// The tag of the flask that the throw key takes, as chosen here.
    pub flask: u16,
    /// The tag of the piece that is on in each place.
    pub on: Vec<(u8, u16)>,
    /// The tags of the tools that go before faster ones, by their kind, see `ff_content::CHOSEN_TOOLS`.
    pub chosen: Vec<(u8, u16)>,
    /// The bits of `ff_content::WHILES` that are so.
    pub now: u32,
    /// Reactions that the own team has had, rising.
    pub found: Vec<u16>,
    pub under: Vec<(u8, u32, u64)>,
    pub winding: Option<(u16, u64)>,
    pub arm: ArmSeen,
    /// The head that was on the arm before this one.
    pub arm_before: Option<ItemId>,
    pub book: Vec<(u8, (String, Mix))>,
    pub vats: Vec<VatSeen>,
    pub looks: Vec<GearLook>,
    pub clouds: Vec<CloudSeen>,
    /// What happened with gear since somebody last took them.
    pub signs: Vec<(PlayerId, Pos, GearSign)>,
}

/// The parts of a tool as the engine gets them: each one more than its number in the content.
fn shown_make(content: &Content, item: ItemId, parts: u32) -> Option<[u8; 4]> {
    Some(content.made(item, parts)?.parts.map(|part| part.number + 1))
}

impl Kit {
    /// What the tool that somebody holds is put together from, if it is one of theirs that is.
    pub fn make_of(&self, content: &Content, player: PlayerId, item: ItemId) -> Option<[u8; 4]> {
        let look = self.looks.iter().find(|l| l.player == player)?;
        let tool = look.pieces.iter().find(|p| p.place == TOOL && p.item == item)?;
        shown_make(content, item, tool.parts)
    }

    pub(crate) fn hear(&mut self, news: GearNews) {
        match news {
            // the numbers for the fight go to `Fights::tune`
            GearNews::Kit { on, now, tuned: _ } => {
                (self.on, self.chosen) = on.into_iter().partition(|(place, _)| *place < CHOSEN_TOOLS);
                self.now = now;
            }
            GearNews::Found { reactions } => self.found = reactions,
            GearNews::Under { list } => self.under = list,
            GearNews::Winding { piece } => self.winding = piece,
            GearNews::Arm { arm } => {
                if arm.head != self.arm.head {
                    self.arm_before = self.arm.head;
                }
                self.arm = arm;
            }
            GearNews::Recipes { book, vats } => (self.book, self.vats) = (book, vats),
        }
    }

    pub fn shown(&self, content: &Content, player: PlayerId) -> Shown {
        let Some(look) = self.looks.iter().find(|l| l.player == player) else { return Shown::default() };
        let mut plates = 0;
        // places 1 to 3 are head, body and limbs
        for piece in look.pieces.iter().filter(|p| (1..=3).contains(&p.place)) {
            let all = content.gear.pattern(piece.item).map_or(0, |p| u32::from(p.plates));
            let gone = piece.lost.count_ones();
            let level = match () {
                () if gone * 2 > all => 3,
                () if gone > 0 => 2,
                () if piece.whole < 3 => 1,
                () => 0,
            };
            plates |= level << (2 * (piece.place - 1));
        }
        let head = look.arm.and_then(|item| content.item(item));
        let arm = head.and_then(|h| ARM_HEADS.iter().position(|n| h.id == *n)).map_or(0, |n| n as u8 + 1);
        Shown { plates, arm, arm_does: look.arm_does, arm_at: look.arm_at, arm_goods: look.arm_goods }
    }

    pub(crate) fn see(&mut self, sight: GearSight) {
        match sight {
            GearSight::Looks { list } => self.looks = list,
            GearSight::Clouds { list } => self.clouds = list,
        }
    }

    pub(crate) fn sign(&mut self, by: PlayerId, pos: Pos, sign: GearSign) {
        if self.signs.len() < MOST_SIGNS {
            self.signs.push((by, pos, sign));
        }
    }
}

/// The own tools, which the world picks from in the same way.
impl crate::view::View {
    pub(crate) fn own_tools(&self) -> Vec<OwnTool> {
        let on = |place| self.kit.chosen.iter().find(|(p, _)| *p == place).map(|(_, tag)| *tag);
        self.content.own_tools(self.pieces.iter().map(|p| (p.item, p.parts, p.works.tag)), on)
    }

    /// The rod that they would hear this ore with, or anything. See `Content::best_rod`.
    pub fn rod_for(&self, ore: Option<ItemId>) -> Option<RodHears> {
        self.content.best_rod(ore, self.slots.iter().flatten().map(|s| s.item), &self.own_tools())
    }

    /// The own tool that is on.
    pub(crate) fn held_tool(&self) -> Option<Piece> {
        let (_, tag) = self.kit.on.iter().find(|(place, _)| *place == TOOL)?;
        self.pieces.iter().find(|p| p.works.tag == *tag).copied()
    }

    /// What the own tool of these goods is put together from that is in the hand, or else would be next.
    pub(crate) fn own_make(&self, item: ItemId) -> Option<[u8; 4]> {
        let held = self.held_tool().filter(|p| p.item == item).map(|p| p.parts);
        let next = || {
            let own = self.own_tools();
            let mut own = own.iter().filter(|t| t.item == item).map(|t| (t.chosen, t.parts));
            let first = own.next()?;
            Some(own.fold(first, |best, one| if one.0 && !best.0 { one } else { best }).1)
        };
        shown_make(&self.content, item, held.or_else(next)?)
    }

    /// The tool that waits in the hand if `last` was the last one there: one from the bag, or the own one that is on.
    pub(crate) fn tool_waiting(&self, last: Option<ItemId>) -> Option<ItemId> {
        let own = self.held_tool().map(|p| p.item);
        self.content.tool_at_hand(last, own.into_iter().chain(self.slots.iter().flatten().map(|s| s.item)))
    }
}

/// What the workshop for components asks of the client.
impl crate::Client {
    /// The pieces the own player owns, and what is told of their gear.
    pub fn own_gear(&self) -> (&[ff_api::Piece], &Kit) {
        (&self.view.pieces, &self.view.kit)
    }

    /// Whether the own player has a skill that gives this.
    pub fn has_ability(&self, ability: ff_content::Ability) -> bool {
        self.view.able(ability)
    }

    /// The blows that a new piece of these goods and first parts takes or gives.
    pub fn new_wear(&self, item: ItemId, parts: u32) -> u16 {
        ff_combat::full_wear(&self.view.content, item, parts)
    }

    /// What the first parts of a new piece of these goods cost, as the world asks for them.
    pub fn first_cost(&self, item: ItemId, parts: u32) -> Vec<(ItemId, u32)> {
        let content = &self.view.content;
        let armour = || {
            let armour = ff_combat::armour_of(content, item);
            armour.map(|(part, make)| ff_combat::Smithed::Armour { part, make })
        };
        let what = ff_combat::weapon_of(content, item).map(ff_combat::Smithed::Weapon).or_else(armour);
        let made = parts != 0 || self.view.count(item) == 0;
        let tool = || content.made(item, parts).filter(|_| made).map(|made| made.cost());
        let cost = what.filter(|w| w.has(parts)).map(|w| w.cost(content, parts).unwrap_or_default());
        cost.or_else(tool).unwrap_or_else(|| vec![(item, 1)])
    }
}
