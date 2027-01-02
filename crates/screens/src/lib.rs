//! What the screens show: the factory planner, build menu, machine window, bag and chests,
//! stage, and body. No engine code and no drawing.
//!
//! A screen asks a [`Screens`] a question in JSON and gets JSON back, which is what `ff_query`
//! carries. The questions are listed in `README.md`. The answers come from two things:
//! [`Catalogue`], the content folder, and [`Game`], what the player's side knows of the world.
//! The client core fills `Game` from its mirror; until then `standin` plays one from a file.
//!
//! Decimals are fine here, because nothing flows back into the simulation.

mod answers;
mod awards;
mod catalogue;
mod factory;
mod game;
mod hint;
mod lesson;
mod line;
pub mod map;
mod plan;
pub mod road;
mod simplex;
mod skills;
pub mod standin;
pub mod start;
mod tools;

pub use answers::{Flow, Screens, BITE};
pub use catalogue::*;
pub use game::*;
pub use line::{line, LineAnswer};
pub use plan::*;
pub use tools::{OwnTool, Pattern, ToolPart, TOOL_SLOTS};
