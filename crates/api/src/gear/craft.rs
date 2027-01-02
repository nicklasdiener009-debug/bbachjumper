use ff_base::wire_enum;
use ff_content::ItemId;

wire_enum! {
    pub enum CraftAct {
        /// Makes a piece by hand and puts it on. `base` are its first parts as `Piece::parts`; `parts` are the numbers of
        /// the components for the sockets of its pattern, 0 for none, without zeros at the end; `work` as in `Forge`.
        /// Goods with first parts of their own are paid with those, all others with one of the good itself.
        1 Make { item: ItemId, base: u32, parts: Vec<u16>, work: [u8; 6] },
        /// Puts another component into one socket, or 0 for none. The piece keeps its habits.
        2 Swap { piece: u16, socket: u8, part: u16 },
        /// Puts an own piece on, or takes it off.
        3 Wear { piece: u16, on: bool },
        /// Puts other first parts into an own tool. `base` and `work` as in `Make`. The piece keeps its habits.
        4 Refit { piece: u16, base: u32, work: [u8; 6] },
        /// Makes an own weapon the second one, or no longer.
        5 Second { piece: u16, on: bool },
        /// Takes the second weapon in hand, and the one from the hand is the second then.
        6 Change {},
        /// Takes one of these goods from the bag and puts it on in its place: armour for a further place, which the
        /// gear code has no room for. It is a piece of the own from then on.
        7 Don { item: ItemId },
    }
}

wire_enum! {
    pub enum CraftSign {
        /// To the maker. `flaw` 0: none.
        1 Made { piece: u16, flaw: u16 },
        /// To the team: one of it has a reaction for the first time.
        2 Found { reaction: u16 },
        /// To whoever is near: something of `by` has acted. `does` as `ff_content::DOES` counts, `reaction` 0 when it
        /// came from a component or habit.
        3 Acted { reaction: u16, does: u8 },
    }
}
