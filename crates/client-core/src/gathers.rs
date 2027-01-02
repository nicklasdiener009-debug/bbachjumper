//! What somebody gathers with, worked out from what is nearest: the server only says that they gather.

use crate::Client;
use ff_api::{Box3, GATHER_REACH_MM};
use ff_base::Pos;
use ff_content::{ItemId, ToolKind};
use ff_protocol::Doing;

/// What waits in the hand, as `FfFrame.waits_in_hand` counts it: 0 nothing, or this, or an item from `TOOLS` on.
const HAMMER: u32 = 1;
const TOOLS: u32 = 2;

/// In the order of the sounds of `PlayerCommand.Mine`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gathers {
    Pick,
    Axe,
    Spade,
    Sickle,
    Shears,
    Bucket,
}

fn tool_for(resource: &str) -> Gathers {
    match resource {
        _ if resource.ends_with("_grove") => Gathers::Axe,
        "clay_vein" | "sand_vein" => Gathers::Spade,
        _ if resource.ends_with("_field") => Gathers::Sickle,
        _ if resource.ends_with("_pasture") => Gathers::Shears,
        "water_spring" | "rock_oil_seep" => Gathers::Bucket,
        _ => Gathers::Pick,
    }
}

fn whole([x, y, z]: [f64; 3]) -> Pos {
    Pos::new(x as i32, y as i32, z as i32)
}

impl Client {
    /// What it sounds like: bare hands don't sound like an axe or a pickaxe.
    pub fn heard_gathering(&self, feet: [f64; 3], in_hand: Option<ItemId>) -> Gathers {
        match self.gathers_with(feet) {
            Gathers::Axe if in_hand.is_none() => Gathers::Sickle,
            Gathers::Pick if in_hand.is_none() => Gathers::Spade,
            with => with,
        }
    }

    /// For somebody who stands here, in mm: by the nearest deposit within reach, or else the nearest tree or rock.
    pub fn gathers_with(&self, feet: [f64; 3]) -> Gathers {
        let at = whole(feet);
        let flat = |p: &Pos| Pos::new(p.x, at.y, p.z).distance(at);
        let level = ff_api::Ground::storey(&**self.land(), at);
        let here = |p: Pos| ff_api::Ground::storey(&**self.land(), p) == level;
        let nearest = self.land().deposits().filter(|(_, ore)| here(ore.pos)).min_by_key(|(_, ore)| flat(&ore.pos));
        let within = nearest.filter(|(_, ore)| flat(&ore.pos) <= self.view.own(GATHER_REACH_MM));
        let is = within.and_then(|(_, ore)| self.content().resources.get(usize::from(ore.resource.0)));
        is.map(|r| tool_for(&r.id)).or_else(|| self.tool_for_standing(at)).unwrap_or(Gathers::Axe)
    }

    /// The tool for the tree or rock nearest to this place, within arm's reach.
    pub fn tool_for_standing(&self, at: Pos) -> Option<Gathers> {
        let far = |d: i32| Pos::new(at.x + d, at.y + d, at.z + d);
        let mut nearest: Option<(u64, Gathers)> = None;
        self.land().land().standing(&Box3 { low: far(-3000), high: far(3000) }, &mut |kind, foot, _| {
            let away = foot.distance(at);
            let gives = self.content().felled(&kind.name).map(|(item, _)| item);
            if let Some(item) = gives.filter(|_| nearest.is_none_or(|(n, _)| away < n)) {
                // What is only ever felled comes from no grove or vein, and is wood.
                let from = self.content().resources.iter().find(|r| r.item == item);
                nearest = Some((away, from.map_or(Gathers::Axe, |r| tool_for(&r.id))));
            }
        });
        nearest.map(|(_, tool)| tool)
    }

    /// Whether it is a bush that grows at this place.
    pub fn is_bush(&self, at: Pos) -> bool {
        let mut found = false;
        self.land().land().growing(&Box3 { low: at, high: at }, &mut |_, _| found = true);
        found
    }

    /// What the own right hand holds while it has nothing to do, as the header counts it: the hammer while there is
    /// something to build in hand, otherwise the tool that worked last, or the first one in the bag. Whoever has no tool
    /// yet has empty hands.
    pub(crate) fn waits_in_hand(&mut self) -> u32 {
        // A tool that is made or picked up is only a thing.
        let does = &self.view.does;
        let last = does.in_hand.filter(|_| matches!(does.doing, Doing::Gathering {} | Doing::Swinging {}));
        let hands = &self.view.hands;
        let tool = self.view.tool_waiting(last.or(hands.tool));
        let builds = hands.grip.choice().is_some();
        self.view.hands.tool = tool;
        if builds {
            HAMMER
        } else {
            tool.map_or(0, |item| TOOLS + u32::from(item.0))
        }
    }

    /// What the tool in the own hand is put together from, at work or while it waits there.
    pub(crate) fn own_make_shown(&self) -> Option<[u8; 4]> {
        self.view.own_make(self.view.does.in_hand.or(self.view.hands.tool)?)
    }

    /// The number of the header for what somebody does. Felling and breaking rock with a tool have their own.
    pub(crate) fn doing_shown(&self, doing: Doing, in_hand: Option<ItemId>) -> u32 {
        let tool = in_hand.and_then(|i| self.content().item(i)).and_then(|i| i.tool);
        match (doing, tool.map(|t| t.kind)) {
            (Doing::Gathering {}, Some(ToolKind::Axe)) => 9,
            (Doing::Gathering {}, Some(ToolKind::Pick)) => 10,
            _ => doing.number().into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_api::{BuildKind, Stack};
    use ff_hands::Choice;
    use std::sync::Arc;

    #[test]
    fn everything_gathered_has_its_tool() {
        let of = ["iron_ore_vein", "oak_log_grove", "sand_vein", "flax_field", "wool_pasture", "water_spring"];
        assert_eq!(of.map(|r| tool_for(r) as usize), [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn empty_hands_stay_empty_until_there_is_a_tool() {
        let mut c = Client::offline(Arc::new(crate::content().unwrap()));
        let [axe, pick, log] = ["stone_axe", "iron_pick", "oak_log"].map(|id| c.content().find_item(id).unwrap());
        let bag = |c: &mut Client, items: &[ItemId]| {
            c.view.slots = items.iter().map(|&item| Some(Stack { item, amount: 1 })).collect();
        };
        bag(&mut c, &[log]);
        assert_eq!(c.waits_in_hand(), 0);
        bag(&mut c, &[log, axe, pick]);
        assert_eq!(c.waits_in_hand(), TOOLS + u32::from(axe.0));
        let id = c.content().find_machine("chest").unwrap();
        for (doing, in_hand) in
            [(Doing::Gathering {}, Some(pick)), (Doing::Stooping {}, Some(axe)), (Doing::Idle {}, None)]
        {
            (c.view.does.doing, c.view.does.in_hand) = (doing, in_hand);
            assert_eq!(c.waits_in_hand(), TOOLS + u32::from(pick.0), "the last one stays");
        }
        c.hold(Some(Choice::Block(BuildKind::Machine { id })));
        assert_eq!(c.waits_in_hand(), HAMMER);
        c.hold(None);
        assert_eq!(c.waits_in_hand(), TOOLS + u32::from(pick.0), "and is back after building");
        assert_eq!(c.own_make_shown(), None, "it comes from the bench as one thing");
    }

    #[test]
    fn a_tool_of_parts_shows_what_it_is_of() {
        let mut c = Client::offline(Arc::new(crate::content().unwrap()));
        let hatchet = c.content().find_item("felling_hatchet").unwrap();
        // a splitting head of copper on birch with rope, and beside it a plain one
        let make = ff_content::ToolMake([1, 1, 1, 1]);
        let piece = |tag, parts| {
            let works = ff_api::Works { tag, ..Default::default() };
            ff_api::Piece { item: hatchet, maker: ff_api::TeamId(0), left: 9, parts, works }
        };
        (c.view.slots, c.view.pieces) = (vec![], vec![piece(4, 0), piece(5, make.packed())]);
        assert_eq!((c.waits_in_hand(), c.own_make_shown()), (0, None), "nothing is taken up yet");
        c.view.kit.on = vec![(8, 5)];
        assert_eq!(c.waits_in_hand(), TOOLS + u32::from(hatchet.0));
        assert_eq!(c.own_make_shown(), Some([2, 2, 2, 2]));
        // the one that goes before others of its kind, while another kind is in the hand
        (c.view.kit.on, c.view.kit.chosen) = (vec![], vec![(ff_content::CHOSEN_TOOLS, 5)]);
        assert_eq!(c.view.own_make(hatchet), Some([2, 2, 2, 2]));
        c.view.kit.chosen.clear();
        assert_eq!(c.view.own_make(hatchet), Some([1, 1, 1, 1]));
    }
}
