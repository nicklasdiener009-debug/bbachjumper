use ff_base::wire_enum;

wire_enum! {
    /// Plates, wear and what a piece remembers.
    pub enum KeepAct {
        /// Puts a new plate from the bag where one is missing.
        1 Plate { piece: u16, plate: u8 },
        /// Mends this very piece, as `Mend` does the one in use.
        2 Mend { piece: u16 },
    }
}

wire_enum! {
    pub enum KeepSign {
        /// To whoever is near: a plate falls off. `part` 0 head, 1 body, 2 limbs, 3 the shield.
        1 PlateLost { part: u8, plate: u8 },
        /// To the owner: the piece has got used to something. `habit` as `ff_content::HABITS` counts, `level` from 1.
        2 Grown { piece: u16, habit: u8, level: u8 },
    }
}
