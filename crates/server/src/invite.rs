//! Who may come into a private home, and what they may do there. The owner invites one person by
//! the name they will play under. The code of the invitation works once, until it ends or is taken
//! back, and in a private home no other code lets anybody new in.

use ff_api::PlayerCommand;
use ff_base::wire_struct;
use ff_protocol::JoinCode;

/// What somebody may do. A member may do all but what is taken from them; a guest only looks around.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rights(pub u8);

impl Rights {
    const MEMBER: u8 = 1;
    const STORE: u8 = 2;
    const DISMANTLE: u8 = 4;
    const TRADE: u8 = 8;
    pub const GUEST: Rights = Rights(0);
    /// What everybody has who was never told otherwise.
    pub const ALL: Rights = Rights(Self::MEMBER | Self::STORE | Self::DISMANTLE | Self::TRADE);

    /// A member with these of the rights that can be given one by one.
    pub fn member(store: bool, dismantle: bool, trade: bool) -> Self {
        let bit = |yes: bool, bit| if yes { bit } else { 0 };
        Rights(Self::MEMBER | bit(store, Self::STORE) | bit(dismantle, Self::DISMANTLE) | bit(trade, Self::TRADE))
    }

    pub fn is_member(self) -> bool {
        self.0 & Self::MEMBER != 0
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

    /// Whether these rights are enough for this command. A guest walks and shows their clothes.
    pub fn allow(self, command: &PlayerCommand) -> bool {
        use PlayerCommand as C;
        if !self.is_member() {
            return matches!(command, C::Move { .. } | C::Creep { .. } | C::SetLook { .. });
        }
        match command {
            C::Remove { .. } | C::RemoveMany { .. } | C::Replace { .. } | C::Damage { .. } => self.may_dismantle(),
            C::Take { .. } | C::Put { .. } | C::RobStore { .. } | C::RobCart { .. } => self.may_store(),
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
