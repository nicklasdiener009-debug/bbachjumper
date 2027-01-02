//! Fights with steered blades, of two or of many: strikes, guards, stamina, hits.
//!
//! `Fight` decides on the server. `step` is the same fight without the waiting for slow connections; a client uses it
//! to show its own fighter at once.

mod bytes;
mod contact;
mod crossbow;
mod feet;
mod fight;
mod fighter;
mod hold;
mod kick;
pub mod maths;
mod numbers;
mod place;
mod strike;
mod tuned;
mod walls;

pub use contact::{reached, step, Contact, Ghost, Kind, Pairs};
pub use crossbow::{is_stave, Crossbow, CROSSBOW};
pub use feet::{Around, Reach};
pub use fight::{Event, Fight, What, MOST_FIGHTERS};
pub use fighter::{
    blend, side_of, Fighter, Gear, Input, Parts, Plies, Pose, BRACE, COVERS, DODGE, DOWN, DUCK, FREE, HOLD, KICK,
    KICK_PHASE, LIES, OPEN, POWER, RECOVER, RISES, ROLLS, SWING, WIND,
};
pub use hold::{rush, Rush, CARRIED, CARRIES, FELLS, FREES, HELD, HOLDS, KNEES, PINNED, PINS, PUNCHES, TURNS, WAITS};
pub use kick::{FRONT, LOW, SHOVE};
pub use numbers::{
    armour_item, armour_of, fine_item, forge_cost, full_wear, good_work, make_of, mend_cost, most_wear, part_goods,
    plies_of, scarred_full, scarred_mend_cost, under, weapon_of, worn_as, Rules, Shown, Smithed, Spell, BLOWS, BOW,
    CLASSES, CLOTHS, DEEP, FINE, FISTS, FITTINGS, GALE, GRIPS, HAFTS, HEADS, LINES, MAKES, METALS, PARTS_OF_BODY,
    PIECE, PLACES_OF_ARMOUR, PLACE_OF_ARMOUR, SHELLS, SHIELD, WEAPONS, WRAPS,
};
pub use place::Field;
pub use strike::{
    arrow_damage, burst, covers, faces, guard_pose, guarding, lunge, punch, spell_damage, wound, LOOSED, LOOSED_LONG,
};
pub use tuned::{base_names, worn_parts, Tuned};
pub use walls::Wall;

#[cfg(test)]
mod tests;
