//! What a team is told of its whole factory when somebody opens that page: what is short, and where
//! trouble begins. It is worked out only while somebody asks, a little in each tick, and changes
//! nothing in the world.

use ff_api::{BuildKind, EntityId, TeamId};
use ff_net::ConnectionId;
use ff_protocol::{Begins, BuiltAt, FactoryOverview, ServerMessage, ShortSeen, Stopped, TroubleSeen, MOST_TROUBLES};
use ff_world::{Beginning, MachineState, Overview, Survey, World};
use std::collections::{BTreeMap, BTreeSet};

/// So many things of all factories are looked at in one tick.
const LOOKS: usize = 2000;
/// For so many ticks an answer is good for whoever asks next.
const FRESH_TICKS: u64 = 40;

#[derive(Default)]
struct Asked {
    by: BTreeSet<ConnectionId>,
    going: Option<Survey>,
    /// And the tick of it.
    last: Option<(u64, FactoryOverview)>,
}

#[derive(Default)]
pub(crate) struct Overviews {
    teams: BTreeMap<TeamId, Asked>,
}

impl Overviews {
    pub fn ask(&mut self, team: TeamId, by: ConnectionId) {
        self.teams.entry(team).or_default().by.insert(by);
    }

    /// Once a tick: the answers that are ready.
    pub fn tick(&mut self, world: &World) -> Vec<(ConnectionId, ServerMessage)> {
        let now = world.tick();
        let mut out = vec![];
        let waiting = self.teams.values().filter(|a| !a.by.is_empty()).count().max(1);
        for (team, asked) in self.teams.iter_mut().filter(|(_, a)| !a.by.is_empty()) {
            if asked.last.as_ref().is_none_or(|(at, _)| now >= at + FRESH_TICKS) {
                let survey = asked.going.get_or_insert_with(|| Survey::new(*team));
                let looks = (LOOKS / waiting).max(1);
                let Some(all) = survey.go_on(world.factory(), world.content(), looks, MOST_TROUBLES) else { continue };
                (asked.going, asked.last) = (None, Some((now, told(world, &all))));
            }
            if let Some((_, overview)) = &asked.last {
                let to = std::mem::take(&mut asked.by).into_iter();
                out.extend(to.map(|id| (id, ServerMessage::Overview { overview: overview.clone() })));
            }
        }
        out
    }
}

fn place(world: &World, entity: EntityId) -> Option<BuiltAt> {
    match &world.building().get(entity)?.shape {
        ff_building::Shape::Block {
            kind: kind @ (BuildKind::Machine { .. } | BuildKind::Junction { .. }),
            pos,
            ..
        } => Some(BuiltAt { entity, kind: kind.clone(), pos: *pos }),
        _ => None,
    }
}

/// What was taken down while the survey went on is left out.
fn told(world: &World, all: &Overview) -> FactoryOverview {
    let short = all.short.iter().filter_map(|s| {
        Some(ShortSeen { item: s.item, waiting: s.waiting, stored: s.stored, from: place(world, s.root)? })
    });
    let stuck = all.stuck.iter().filter_map(|r| {
        let state = match r.at.state {
            MachineState::Rests | MachineState::Runs | MachineState::Slowed => return None,
            MachineState::WaitsForInput | MachineState::NoFuel => Stopped::Waits {},
            MachineState::OutputFull => Stopped::Full {},
            MachineState::NoPower | MachineState::NotConnected => Stopped::NoForce {},
            MachineState::SwitchedOff => Stopped::Off {},
            MachineState::NoRecipe => Stopped::NoRecipe {},
            MachineState::PinBroken => Stopped::PinBroken {},
            MachineState::NoExit => Stopped::NoExit {},
        };
        let begins = match r.beginning {
            Beginning::Itself => Begins::Itself {},
            Beginning::NobodyBrings => Begins::NobodyBrings {},
            Beginning::TooLittle(e) => Begins::TooLittle { from: place(world, e)? },
            Beginning::NobodyTakes => Begins::NobodyTakes {},
            Beginning::TakesTooLittle(e) => Begins::TakesTooLittle { by: place(world, e)? },
            Beginning::FullStore(e) => Begins::FullStore { store: place(world, e)? },
            Beginning::WrongGoods(item) => Begins::WrongGoods { item },
            Beginning::TooHigh => Begins::TooHigh {},
            Beginning::SlowPiece(e) => Begins::SlowPiece { into: place(world, e)? },
        };
        Some(TroubleSeen { at: place(world, r.at.entity)?, state, about: r.at.about, begins, holds: r.holds })
    });
    FactoryOverview { machines: all.machines, working: all.working, short: short.collect(), stuck: stuck.collect() }
}
