//! The one library that an engine loads: the client core (`ff_`, include/ff_client.h) and the menus
//! (`ffm_`, include/ff_menus.h) in one file, so that both work on the same running game, and what
//! needs more than one crate (include/ff_game.h).
//!
//! Naming the crates is enough: their C functions are then visible from outside, and nothing else.

#[doc(hidden)]
pub mod c;
mod clock;
mod cover;
mod crash;
mod draw;
mod fallen;
mod far;
mod feet;
mod glance;
mod host;
mod lobby;
mod looks;
mod news;
mod places;
mod prepare;
mod raid;
mod real;
mod rocks;
mod router;
mod shelf;
mod signals;
mod signs;
mod sound;
mod spider;
mod steps;
mod twice;
mod vat;
mod village;
mod weather;
mod workshop;

pub use cover::{cover, FfCover};
pub use draw::Drawing;
pub use ff_client_core as client_core;
pub use ff_menus as menus;
pub use lobby::Lobby;
pub use news::news;
pub use prepare::prepare;
pub use real::{Known, Real};
#[doc(hidden)]
pub use sound::walkers;
pub use sound::{Hears, Listening};
pub use weather::{weather, FfWeather};
