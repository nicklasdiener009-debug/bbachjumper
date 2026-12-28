use crate::EntityId;
use ff_base::{wire_enum, Pos};
use ff_content::ItemId;

wire_enum! {
    /// The tool arm on the back.
    pub enum ArmAct {
        /// Another head from the bag; the one before goes back into it. `None`: the bare arm.
        1 Head { head: Option<ItemId> },
        /// Shoots the hook at a place and pulls its owner there. Again: lets go.
        2 Hook { at: Pos },
        /// Takes up a parcel, a chest with what is in it, a fallen mate or a sack, or sets down what it holds.
        3 Claw { entity: EntityId },
        /// Drills into a door, wall or chest. It goes on until it is through, or something else is done.
        4 Drill { entity: EntityId },
        5 LetGo {},
    }
}

wire_enum! {
    /// To whoever is near.
    pub enum ArmSign {
        1 Hooked { at: Pos },
        2 Broke { entity: EntityId },
        3 LetGo {},
    }
}
