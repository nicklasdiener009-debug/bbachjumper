//! Raids without an hour: somebody finds an open home and acts.
//!
//! The first hostile act that counts begins an incident, and in the same step a key part of the raiders' own home is
//! at stake. An incident goes `Out` (the raiders may go on), `Answer` (their own home stays open for a while), and is
//! then settled. Whoever gives up or stays away returns the prize and forfeits the stake, if they did real harm.
//!
//! Three rules keep parts from being paid twice or lost:
//! - A part that was taken is in one [`Place`]; every end of it is one [`Settled`].
//! - What somebody has in their hands is settled before what another home still waits for. An incident only waits for
//!   attacks on the raiders' home that are `Out`, and being `Out` waits for nothing but the clock. So no circle of
//!   homes ever waits for itself.
//! - A home loses one key part at most within the respite, whether it is stolen or forfeited.
//!
//! Nothing in the world uses this yet; until then raid hours go on as they are. An operation is done as a whole or
//! refused, and a refused one changes nothing. Time is counted in ticks, which stand still with the server.

mod consent;
mod course;
mod state;
mod terms;

pub use course::Done;
pub use state::{
    Act, Deed, Fitted, Grace, Harm, Homes, Incident, IncidentId, Incidents, No, Phase, Place, Prize, Settled, Stake,
    Standing,
};
pub use terms::{Terms, WHOLE};

#[cfg(test)]
mod tests;
