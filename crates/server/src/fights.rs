//! What the server tells a player about fights.

use ff_api::{Event, PlayerId, TeamId};
use ff_base::{Pos, STEPS_PER_TICK};
use ff_protocol::{wound, Blade, OwnFighter, ServerMessage, SwordDoing, PARTS};
use ff_world::{World, BLEEDS, BLEEDS_HEAVILY, BROKEN, LEGS, SPLINTED};
use std::collections::{BTreeMap, BTreeSet};

/// A second: one of these messages will arrive.
const OVER_TICKS: u32 = 20;

/// So many ticks a guard's sword is told every time after it starts doing something else.
const NEW_TICKS: u8 = 3;
/// A blade that moves less than this many degrees a second moves less than a degree between two tellings.
const AT_REST: u16 = 10;

/// What was last seen of each guard's sword: what it did, from which side, and for how long that is still new.
#[derive(Default)]
pub struct Told(BTreeMap<PlayerId, (std::mem::Discriminant<SwordDoing>, i16, u8)>);

impl Told {
    /// Is this sword told in this tick? Guards are many, and one that only holds its sword still, standing or walking, looks no
    /// different for being told every other tick.
    fn due(&mut self, blade: &Blade, tick: u64) -> bool {
        // players are few, and their swords follow their hands
        if blade.player.0 < 1 << 31 {
            return true;
        }
        let kind = std::mem::discriminant(&blade.doing);
        // A blade that moves must be heard of every tick. Who walks need not: the program carries them on.
        let calm = matches!(blade.doing, SwordDoing::Nothing {} | SwordDoing::Guards {} | SwordDoing::Recovers {})
            && blade.yaw_speed.unsigned_abs() < AT_REST
            && blade.pitch_speed.unsigned_abs() < AT_REST;
        let new = match self.0.get(&blade.player) {
            Some(&(was, side, left)) if was == kind && side == blade.side => left.saturating_sub(1),
            _ => NEW_TICKS,
        };
        self.0.insert(blade.player, (kind, blade.side, new));
        !calm || new > 0 || (tick + u64::from(blade.player.0)).is_multiple_of(2)
    }
}

/// The drawn swords in sight, and the player's own fighter; and whose swords those are, also the ones that are not
/// told this time. When there are none any more, that is said for so many ticks: `still` counts them down.
pub fn fighters(
    world: &World,
    player: PlayerId,
    your_move: u32,
    still: &mut u32,
    told: &mut Told,
    sees: impl Fn(TeamId, Pos) -> bool,
) -> (Vec<ServerMessage>, BTreeSet<PlayerId>) {
    let (mut you, mut list, mut armed) = (None, Vec::new(), BTreeSet::new());
    let tick = world.step() / STEPS_PER_TICK;
    for g in world.fights().groups() {
        for (id, f) in g.who.iter().zip(&g.fight.fighters) {
            if *id == player {
                you = Some(OwnFighter { middle: g.field.middle, fighter: *f });
            } else if !f.bare {
                let blade = Blade::of(*id, &g.field, f);
                if sees(blade.team, blade.pos) {
                    armed.insert(blade.player);
                    list.extend(told.due(&blade, tick).then_some(blade));
                }
            }
        }
    }
    if you.is_some() || !armed.is_empty() {
        *still = OVER_TICKS;
    } else if *still == 0 {
        told.0.clear();
        return (vec![], armed);
    } else {
        *still -= 1;
    }
    (ServerMessage::fighters(world.step(), your_move, you, list).collect(), armed)
}

/// None for somebody who is whole and stands.
pub fn health(world: &World, player: PlayerId) -> Option<ServerMessage> {
    let (fights, rules) = (world.fights(), world.fights().rules());
    let lies = fights.lies_until(player);
    let Some(hurt) = fights.hurt(player) else {
        return lies.map(|until| unhurt(Some(until)));
    };
    // never 0 for somebody who still has a little
    let share = |n: i64, all: i64| ((n * 100 + all - 1) / all.max(1)).clamp(0, 100) as u8;
    let parts = hurt.parts.iter().zip(rules.health).map(|(p, all)| share(*p, all * 100)).collect();
    let gait = world.gait(player);
    Some(ServerMessage::Health {
        life: share(hurt.life, rules.life * 1000),
        parts,
        lies,
        wounds: wounds(world, player),
        walk_pct: gait.pct.min(100) as u8,
        runs: gait.runs,
    })
}

/// For each part of the body the sum of what is wrong with it.
fn wounds(world: &World, player: PlayerId) -> Vec<u8> {
    let has = world.fights().wounds(player);
    let sum = |part: usize| {
        let bleeds = match has.map_or(0, |w| w.bleeds[part]) {
            BLEEDS => wound::BLEEDS,
            BLEEDS_HEAVILY => wound::BLEEDS_HEAVILY,
            _ => 0,
        };
        let bone = match has.map_or(0, |w| w.bones[part]) {
            BROKEN => wound::BROKEN,
            SPLINTED => wound::SPLINTED,
            _ => 0,
        };
        let limps = LEGS.contains(&part) && world.limps(player, part).is_some();
        let dizzy = part == 0 && has.is_some_and(|w| w.dizzy > world.step());
        bleeds | bone | if limps { wound::LIMPS } else { 0 } | if dizzy { wound::DIZZY } else { 0 }
    };
    (0..PARTS).map(sum).collect()
}

/// How whole somebody is, in percent, for the others of their team.
pub fn well(world: &World, player: PlayerId) -> u8 {
    match health(world, player) {
        Some(ServerMessage::Health { life, parts, .. }) => parts.into_iter().fold(life, u8::min),
        _ => 100,
    }
}

pub fn whole() -> ServerMessage {
    unhurt(None)
}

fn unhurt(lies: Option<u64>) -> ServerMessage {
    ServerMessage::Health {
        life: 100,
        parts: vec![100; PARTS],
        lies,
        wounds: vec![0; PARTS],
        walk_pct: 100,
        runs: true,
    }
}

/// How much life somebody loses or gets back is for those whom it concerns. Everybody else sees the blow, and no number.
pub fn as_told(event: &Event, to: PlayerId) -> Event {
    let mut event = event.clone();
    match &mut event {
        Event::Struck { by, who, damage, .. } if *by != to && *who != to => *damage = 0,
        Event::NewBreath { who, life } if *who != to => *life = 0,
        _ => {}
    }
    event
}
