//! What a team has seen with its own eyes and can look up again: the traces at the stopped clocks and the season in
//! which it last saw a public place. Nothing is told and nothing is marked beforehand: whoever comes close has looked.
//!
//! Every clock carries something to read at two heights, so it is looked at once by somebody tall and once by somebody
//! small. In a world of scale 1 there is only the tall one. What there is to see is in the land; here only who saw it.

use crate::World;
use ff_api::{BodySize, TeamId};
use ff_base::{wire_struct, Pos};
use ff_content::{ClockId, Season};
use std::collections::{BTreeMap, BTreeSet};

/// So near, in millimetres of the landscape, somebody has looked at a clock closely (starting value).
const LOOK_MM: u64 = 8_000;
/// A team remembers no more places, as on its map.
const MOST_SEEN: usize = 1024;

wire_struct! {
    #[derive(Default)]
    pub struct TeamTraces {
        /// The clock, and whether the eye that saw it was a small one.
        pub clocks: BTreeSet<(ClockId, bool)>,
        /// By x and z of a place: the season in which somebody of the team was last there, 0 to 3 from spring.
        pub seen: BTreeMap<(i32, i32), u8>,
    }
}

pub(crate) type Traces = BTreeMap<TeamId, TeamTraces>;

impl World {
    pub fn team_traces(&self, team: TeamId) -> Option<&TeamTraces> {
        self.traces.get(&team)
    }

    fn season_number(&self) -> u8 {
        let now = self.content.season(self.tick());
        Season::ALL.iter().position(|s| *s == now).unwrap_or(0) as u8
    }

    /// Somebody of the team is at this place now.
    pub(crate) fn saw_place(&mut self, team: TeamId, at: (i32, i32)) {
        let season = self.season_number();
        let seen = &mut self.traces.entry(team).or_default().seen;
        if seen.len() < MOST_SEEN || seen.contains_key(&at) {
            seen.insert(at, season);
        }
    }

    /// Once a second: which clocks somebody stands close to, and with which eyes.
    pub(crate) fn look_at_traces(&mut self) {
        // An expedition is over with its round, and nobody there is small.
        if self.expedition.is_some() {
            return;
        }
        let scale = self.map.scale();
        let reach = LOOK_MM * scale.unsigned_abs() as u64;
        let mut saw = Vec::new();
        for (id, p) in self.players.all() {
            if !p.here || p.put_away || self.fights.has_fallen(id) {
                continue;
            }
            for (n, clock) in (0..).zip(&self.content.clocks) {
                // The content gives a clock no height.
                let at = Pos::new(clock.x.saturating_mul(scale), p.pos.y, clock.z.saturating_mul(scale));
                if p.pos.within(at, reach) {
                    saw.push((p.team, (ClockId(n), p.size == BodySize::Small && scale > 1)));
                }
            }
        }
        for (team, trace) in saw {
            self.traces.entry(team).or_default().clocks.insert(trace);
        }
    }

    /// For a save: only teams that exist, clocks there are, and bounded numbers.
    pub(crate) fn traces_fit(&self) -> bool {
        self.traces.iter().all(|(team, t)| {
            self.progress.team(*team).is_some()
                && t.clocks.iter().all(|(clock, _)| self.content.clock(*clock).is_some())
                && t.seen.len() <= MOST_SEEN
                && t.seen.values().all(|season| usize::from(*season) < Season::ALL.len())
        })
    }
}
