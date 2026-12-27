use ff_base::wire_enum;

wire_enum! {
    /// Springs: gauntlet, greaves, crossbow, and whatever has a spring in it.
    pub enum WindAct {
        /// Starts to wind by hand. It goes on turn by turn until it is full, `Stop`, a blow, or another act.
        1 Begin { piece: u16 },
        2 Stop {},
        /// Lets the spring of this piece go: the punch of the gauntlet, the leap of the greaves. The crossbow shoots with
        /// `Fight` as a bow does.
        3 Loose { piece: u16 },
    }
}

wire_enum! {
    pub enum WindSign {
        /// To the owner.
        1 Full { piece: u16 },
        2 Empty { piece: u16 },
        /// To whoever is near. `place` as `ff_content::PLACES` counts.
        3 Loosed { place: u8 },
    }
}
