//! The headless server (docs/plan/INTERFACES.md section 5). `server.rs` holds one world
//! and its connections, `guest.rs` what one client may send and see, `doing.rs` what people
//! see each other do, `fights.rs` what one is told about fights, `guesses.rs` slows down who
//! guesses join codes, `hours.rs` tells the
//! full hour, `clerk.rs` the ledger on its own thread, `abroad.rs` and `matchmaking.rs` raids with other
//! worlds and the talk with the lobby, `owner.rs` what the owner may do, `game.rs` what is
//! saved, `run.rs` the clock, `keep.rs` a server that stays on by itself, `say.rs` what the
//! person who runs it reads, `program.rs` the command line.

mod abroad;
mod cart_news;
mod clerk;
mod doing;
mod fights;
mod files;
mod game;
mod gear_news;
mod guesses;
mod guest;
mod hours;
mod invite;
mod keep;
mod matchmaking;
mod names;
mod overview;
mod owner;
mod place;
pub mod program;
mod reports;
mod rounds;
mod run;
mod say;
mod server;
mod skin_news;
mod talk;
mod voice;

pub use game::{Entry, Game};
pub use invite::Rights;
pub use owner::{Invited, Owner, Person, Wish};
pub use run::{run, Speed, Stop};
pub use server::{Options, Server};
