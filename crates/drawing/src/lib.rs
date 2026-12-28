//! Turns what the simulation says about a factory into lists of things to draw. No engine in here:
//! an engine module only copies the lists of [`Scene`] into its own meshes.
//!
//! Places are x east, y up, z north in metres; turns go clockwise from north. Decimals are fine,
//! because nothing flows back into the simulation.

mod belt;
mod clock;
mod inside;
mod lift;
mod marks;
mod moving;
mod scene;
pub mod shade;
mod table;
mod vec3;

pub use belt::{Corner, OnBelt, Path, Piece, Source};
pub use clock::{wrapped, Cycle, PERIOD};
pub use inside::{Carried, Inside, Stop, Store, Way, Ways, Work};
pub use marks::{read, Effect, EffectKind, Model};
pub use moving::{Load, Moved, Mover, What, SEEN, WHEEL};
pub use scene::*;
pub use table::{BatchHead, Pile, Table};
pub use vec3::{Facing, Vec3};
