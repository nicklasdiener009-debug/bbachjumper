//! What a team works towards.

use ff_base::wire_enum;
use ff_content::{StageId, UnlockId};

wire_enum! {
    /// The goal that a team has set for itself on the road through the stages. Everybody of the team sees it.
    #[derive(Copy)]
    pub enum Aim {
        1 Unlock { unlock: UnlockId },
        /// The great delivery that ends this stage.
        2 Delivery { stage: StageId },
    }
}
