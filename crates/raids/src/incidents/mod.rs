//! Raids without an hour: somebody finds an open home and acts.
//!
//! The first hostile act that counts begins an incident. Nothing of the raiders' own home is put at stake or opened to
//! others for it: there is no answering raid. An incident ends when the raiders carry a part out of reach, give up, stay
//! away, or run out of time.
//!
//! Two rules keep parts from being paid twice or lost:
//! - A part that was taken is in one [`Place`]; every end of it is one [`Settled`].
//! - A home loses one key part at most within the respite.
//!
//! Nothing in the world uses this yet; until then raid hours go on as they are. An operation is done as a whole or
//! refused, and a refused one changes nothing. Time is counted in ticks, which stand still with the server.

mod consent;
mod course;
mod state;
mod terms;

pub use course::Done;
pub use state::{
    Act, Deed, Fitted, Grace, Harm, Homes, Incident, IncidentId, Incidents, No, Place, Prize, Settled, Standing,
};
pub use terms::{Terms, WHOLE};

#[cfg(test)]
mod tests;
