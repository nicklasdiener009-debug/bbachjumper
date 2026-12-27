//! What a player points at and what the building tool makes of it.
//!
//! Client side, but without any engine: it turns a look into a wish (`PlayerCommand`)
//! and a ghost to draw. It knows no rule. Whether something may be built, and what it
//! costs, only the simulation says.

mod blueprint;
mod eyes;
mod grip;
mod join;
mod moving;
mod onto;
mod route;
mod row;
mod scene;
mod section;
mod snap;
mod tool;

pub use blueprint::{name_of, named, tidy_name, Unread, LONGEST_NAME};
pub use eyes::{Eyes, Step};
pub use grip::{key, Felt, Fingers, Grip, Shown, Sight};
pub use join::Free;
pub use moving::Moving;
pub use row::Fittings;
pub use scene::{size_of, Hit, Scene, Socket, Thing, What};
pub use section::{End, Part, Rope, Run, Section, Setting, Tie, MOST_PIECES};
pub use tool::{Choice, Ghost, Look, Proposal, Tool, MANY, REACH, ROW};
