//! Who may come into a private home, and what they may do there. The owner invites one person by
//! the name they will play under. The code of the invitation works once, until it ends or is taken
//! back, and in a private home no other code lets anybody new in.

use ff_api::PlayerCommand;
use ff_base::wire_struct;
use ff_protocol::JoinCode;

/// What a member may do beyond building and working: each of these can be withheld.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rights(pub u8);

impl Rights {
    const STORE: u8 = 1;
    const DISMANTLE: u8 = 2;
    const TRADE: u8 = 4;
    /// What everybody has who was never told otherwise.
    pub const ALL: Rights = Rights(Self::STORE | Self::DISMANTLE | Self::TRADE);

    pub fn new(store: bool, dismantle: bool, trade: bool) -> Self {
        let bit = |yes: bool, bit| if yes { bit } else { 0 };
        Rights(bit(store, Self::STORE) | bit(dismantle, Self::DISMANTLE) | bit(trade, Self::TRADE))
    }

    pub fn may_store(self) -> bool {
        self.0 & Self::STORE != 0
    }

    pub fn may_dismantle(self) -> bool {
        self.0 & Self::DISMANTLE != 0
    }

    pub fn may_trade(self) -> bool {
        self.0 & Self::TRADE != 0
    }

    /// Whether these rights are enough for this command.
    pub fn allow(self, command: &PlayerCommand) -> bool {
        use PlayerCommand as C;
        match command {
            C::Remove { .. } | C::RemoveMany { .. } | C::Replace { .. } | C::Refit { .. } | C::Damage { .. } => {
                self.may_dismantle()
            }
            // What the home shows to others is for those with every right.
            C::Exhibit { .. } | C::ShowExhibit { .. } | C::EndExhibit {} => {
                self.may_store() && self.may_dismantle() && self.may_trade()
            }
            // A new recipe or part hands what was in the machine to whoever sets it.
            C::Take { .. }
            | C::Put { .. }
            | C::SetRecipe { .. }
            | C::SetPart { .. }
            | C::RobStore { .. }
            | C::RobCart { .. } => self.may_store(),
            C::Sell { .. }
            | C::Buy { .. }
            | C::OfferTrade { .. }
            | C::AcceptOrder { .. }
            | C::DeliverOrder { .. }
            | C::AskVillage { .. }
            | C::DealOffer { .. }
            | C::DealAgree { .. }
            | C::DealEnd { .. } => self.may_trade(),
            _ => true,
        }
    }
}

wire_struct! {
    /// Waits for the person it is for. Kept under their name.
    pub struct Invite {
        pub code: JoinCode,
        pub rights: u8,
        /// Seconds since 1970 by the clock of the computer that holds the world.
        pub until: u64,
    }
}
