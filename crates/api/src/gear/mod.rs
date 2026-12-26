//! Everything that is done with gear beyond choosing it, docs/plan/GEAR.md. One command, one event: what is meant
//! stands in an enum of its own for each area, in a file of its own, so that areas don't meet in one place.
//!
//! A `piece` is always `Works::tag` of one of the own pieces.

mod arm;
mod brew;
mod cloth;
mod craft;
mod keep;
mod wind;

pub use arm::{ArmAct, ArmSign};
pub use brew::{BrewAct, BrewSign, Mix, MOST_MIX, MOST_RECIPES};
pub use cloth::{Cloth, ClothAct, ClothSign, MOST_PATTERNS};
pub use craft::{CraftAct, CraftSign};
pub use keep::{KeepAct, KeepSign};
pub use wind::{WindAct, WindSign};

use ff_base::wire_enum;

wire_enum! {
    /// What a player wants with their gear.
    pub enum GearAct {
        1 Craft { act: CraftAct },
        2 Keep { act: KeepAct },
        3 Wind { act: WindAct },
        4 Arm { act: ArmAct },
        5 Brew { act: BrewAct },
        6 Cloth { act: ClothAct },
    }
}

wire_enum! {
    /// What happened to or with gear.
    pub enum GearSign {
        1 Craft { sign: CraftSign },
        2 Keep { sign: KeepSign },
        3 Wind { sign: WindSign },
        4 Arm { sign: ArmSign },
        5 Brew { sign: BrewSign },
        6 Cloth { sign: ClothSign },
    }
}

impl GearAct {
    /// Whether it can be done with a weapon in the hand or in a fight.
    pub fn in_a_fight(&self) -> bool {
        match self {
            Self::Wind { .. } | Self::Arm { .. } => true,
            Self::Brew { act } => matches!(act, BrewAct::Throw { .. } | BrewAct::Lay { .. }),
            Self::Craft { .. } | Self::Keep { .. } | Self::Cloth { .. } => false,
        }
    }

    /// Whether it can be done on an expedition, or by a raider in another world. What needs a workshop can't.
    pub fn away(&self) -> bool {
        match self {
            Self::Craft { act } => matches!(act, CraftAct::Wear { .. }),
            Self::Keep { act } => matches!(act, KeepAct::Plate { .. }),
            Self::Cloth { .. } => false,
            _ => self.in_a_fight(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;
    use ff_base::{Pos, Wire};
    use ff_content::ItemId;

    /// One of each, there and back. While the areas are being built the bytes may still change; once this has been in
    /// a release, a change needs a new version of the action log.
    #[test]
    fn acts_and_signs_come_back() {
        let pos = Pos::new(1, -2, 3);
        let entity = EntityId(300);
        let mix = Mix { parts: vec![301, 310, 311] };
        let cloth = Cloth { pattern: 2, first: 340, second: 341 };
        let acts = vec![
            GearAct::Craft {
                act: CraftAct::Make { item: ItemId(4), base: 9, parts: vec![0, 20, 300], work: [1, 2, 3, 4, 5, 6] },
            },
            GearAct::Craft { act: CraftAct::Swap { piece: 3, socket: 1, part: 24 } },
            GearAct::Craft { act: CraftAct::Wear { piece: 3, on: true } },
            GearAct::Keep { act: KeepAct::Plate { piece: 3, plate: 1 } },
            GearAct::Keep { act: KeepAct::Mend { piece: 3 } },
            GearAct::Wind { act: WindAct::Begin { piece: 3 } },
            GearAct::Wind { act: WindAct::Stop {} },
            GearAct::Wind { act: WindAct::Loose { piece: 3 } },
            GearAct::Arm { act: ArmAct::Head { head: Some(ItemId(3)) } },
            GearAct::Arm { act: ArmAct::Hook { at: pos } },
            GearAct::Arm { act: ArmAct::Claw { entity } },
            GearAct::Arm { act: ArmAct::Drill { entity } },
            GearAct::Arm { act: ArmAct::LetGo {} },
            GearAct::Brew { act: BrewAct::Write { page: 1, name: "Fog".into(), mix: Some(mix) } },
            GearAct::Brew { act: BrewAct::Set { vat: entity, page: Some(1) } },
            GearAct::Brew { act: BrewAct::Fill { vat: entity, amount: 4 } },
            GearAct::Brew { act: BrewAct::Throw { piece: 3, yaw: -5, pitch: 7 } },
            GearAct::Brew { act: BrewAct::Lay { piece: 3 } },
            GearAct::Cloth { act: ClothAct::Choose { cloth } },
            GearAct::Cloth { act: ClothAct::Dress { entity, on: true } },
        ];
        for act in acts {
            assert_eq!(GearAct::from_bytes(&act.to_bytes()), Ok(act));
        }
        let signs = vec![
            GearSign::Craft { sign: CraftSign::Made { piece: 3, flaw: 150 } },
            GearSign::Craft { sign: CraftSign::Found { reaction: 7 } },
            GearSign::Craft { sign: CraftSign::Acted { reaction: 7, does: 3 } },
            GearSign::Keep { sign: KeepSign::PlateLost { part: 1, plate: 2 } },
            GearSign::Keep { sign: KeepSign::Grown { piece: 3, habit: 1, level: 2 } },
            GearSign::Wind { sign: WindSign::Full { piece: 3 } },
            GearSign::Wind { sign: WindSign::Empty { piece: 3 } },
            GearSign::Wind { sign: WindSign::Loosed { place: 4 } },
            GearSign::Arm { sign: ArmSign::Hooked { at: pos } },
            GearSign::Arm { sign: ArmSign::Broke { entity } },
            GearSign::Arm { sign: ArmSign::LetGo {} },
            GearSign::Brew { sign: BrewSign::Thrown { to: pos } },
            GearSign::Brew { sign: BrewSign::Burst { base: 301, radius_cm: 400 } },
            GearSign::Cloth { sign: ClothSign::Chosen { cloth } },
        ];
        for sign in signs {
            assert_eq!(GearSign::from_bytes(&sign.to_bytes()), Ok(sign));
        }
    }
}
