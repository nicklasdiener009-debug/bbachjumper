//! Teams, sign-up, raid hours, what can be stolen, walls and what they eat.
//!
//! Every world keeps its own side of a raid. The world of the raided team is the host:
//! the raiders are visitors there, and here it is decided what they break, pull out and
//! carry. The raiders' own world only decides who may cross and who died.
//!
//! This crate says who may do what and when. The world around it checks reach and moves
//! the things, and carries out every [`Outcome`] in the same step. An operation is done
//! as a whole or refused, and a refused one changes nothing.
//!
//! There is no clock here. The server says when the next full hour begins ([`Raids::hour_ahead`]).

mod alarms;
mod host;
pub mod incidents;
mod rules;
mod signup;
mod state;
mod walls;

pub use alarms::{Alarm, Beating, Sign, Standing, Tool, Trick};
pub use host::{Blow, Visit, WallNow};
pub use rules::Rules;
pub use signup::{Asking, Opening};
pub use state::{KeyPart, Late, Outcome, RaidId, Raids, HOURS_PER_DAY};
pub use walls::Walls;

pub use ff_api::RaidSide as Side;
use ff_api::{PlayerId, TeamId};

/// Who is there. The world answers.
pub trait People {
    /// Members who played in the last days, see `Rules::active_days`.
    fn active(&self, team: TeamId) -> u8;
    /// Members who are connected, also those who are in another world on a raid.
    fn online(&self, team: TeamId) -> u8;
    /// True while this player is connected and still in this team.
    fn is_online(&self, player: PlayerId, team: TeamId) -> bool;
}

#[cfg(test)]
mod tests;
