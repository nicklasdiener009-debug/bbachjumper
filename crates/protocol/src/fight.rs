//! Fights on the wire: what somebody with a sword in the hand wants, and what they see of the others.

use crate::packed::{self, Packed};
use crate::{ServerMessage, LARGEST_LOSSY};
use ff_api::{Axis, GearCode, PlayerCommand, PlayerId, TeamId};
use ff_base::{wire_struct, Bad, Pos, Reader, Wire};
use ff_combat::{
    Field, Fighter, DOWN, FREE, FRONT, HOLD, HOLDS, KICK_PHASE, LIES, OPEN, PINNED, RECOVER, RISES, SHOVE, SWING,
    TURNS, WAITS, WIND,
};

/// The parts of a body that can be hurt.
pub const PARTS: usize = ff_combat::PARTS_OF_BODY.len();

/// What a part of the body can have, as one bit each in `Health`.
pub mod wound {
    pub const BLEEDS: u8 = 1;
    pub const BLEEDS_HEAVILY: u8 = 2;
    pub const BROKEN: u8 = 4;
    pub const SPLINTED: u8 = 8;
    /// A leg that holds its owner back.
    pub const LIMPS: u8 = 16;
    /// The head swims.
    pub const DIZZY: u8 = 32;
}
/// Room for the own fighter and what stands beside it. A test holds the largest one there can be against it.
pub(crate) const OWN_BYTES: usize = 420;
const MOST_BLADES: usize = 32;

wire_struct! {
    /// The input of one step with a sword in the hand; see `PlayerCommand::Fight`. Takes the place of the `Move` of
    /// that step, and has its number.
    #[derive(Copy)]
    pub struct Swing {
        pub number: u32,
        pub seen: u64,
        pub yaw: i32,
        pub pitch: i32,
        pub turn: u16,
        pub reach: i8,
        pub buttons: u8,
        /// -127 to 127, relative to the view.
        pub right: i8,
        pub forward: i8,
    }
}

impl Swing {
    /// Nothing else can come from the real client. What a fighter can really do is decided by the fight.
    pub(crate) fn possible(&self) -> bool {
        let angle = |a: i32| (-180_000..=180_000).contains(&a);
        angle(self.yaw)
            && angle(self.pitch)
            && (-1..=1).contains(&self.reach)
            && self.buttons < 32
            && self.right > i8::MIN
            && self.forward > i8::MIN
    }

    /// What the simulation gets. Somebody without a sword in the hand walks: the client can't know at which step the
    /// server has put it away.
    pub fn command(&self, armed: bool) -> PlayerCommand {
        let Self { seen, yaw, pitch, turn, reach, buttons, right, forward, .. } = *self;
        let (right, forward) = (Axis::new(right), Axis::new(forward));
        if armed {
            PlayerCommand::Fight { seen, yaw, pitch, turn, reach, buttons, right, forward }
        } else {
            PlayerCommand::Move { right, forward, turn, jump: false, sprint: false }
        }
    }
}

/// The own fighter with everything that is needed to go on from there, as `ff_combat` counts: from `middle`, and
/// x to the left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OwnFighter {
    pub middle: Pos,
    pub fighter: Fighter,
}

/// Most of a fighter's numbers are zero, so they are told squeezed.
impl Wire for OwnFighter {
    fn put(&self, out: &mut Vec<u8>) {
        self.middle.put(out);
        packed::squeeze(&self.fighter.to_bytes(), out);
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let middle = Pos::get(r)?;
        let fighter = Fighter::from_bytes(&packed::unsqueeze(r, OWN_BYTES)?)?;
        Ok(Self { middle, fighter })
    }
}

wire_struct! {
    /// Somebody else with a sword in the hand: as much as can be seen of them. How tired or hurt they are is not told.
    #[derive(Copy)]
    pub struct Blade {
        pub player: PlayerId,
        pub team: TeamId,
        /// The feet.
        pub pos: Pos,
        /// Where the body faces.
        pub turn: u16,
        /// Millimetres per second, to the east and to the north.
        pub going: (i16, i16),
        /// Where the blade points as seen from the body, in 1/100 degree, `yaw` to the right, and how many degrees
        /// that changes in a second.
        pub yaw: i16,
        pub pitch: i16,
        pub yaw_speed: i16,
        pub pitch_speed: i16,
        /// How much further out and higher the hands are, in millimetres.
        pub reach: i16,
        pub lift: i16,
        pub doing: SwordDoing,
        /// The steps since that began.
        pub since: u16,
        /// From where on the clock a strike comes or a guard covers, in degrees: 0 above, 90 right, -90 left.
        pub side: i16,
        /// What they fight with and wear, as `ff_combat::Gear::bytes` gives it.
        pub gear: GearCode,
    }
}

ff_base::wire_enum! {
    /// What somebody does with their blade.
    #[derive(Copy)]
    pub enum SwordDoing {
        0 Nothing {},
        /// Draws back for a strike that comes after `steps` in all.
        1 WindsUp { stab: bool, steps: u8 },
        /// `spent`: this strike has met something and does no more harm.
        2 Strikes { stab: bool, spent: bool },
        /// Takes the blade back.
        3 Recovers {},
        /// Beaten back or exhausted.
        4 Reels {},
        5 Guards {},
        6 StepsAside {},
        /// Lies on the ground and is out of the fight.
        7 Lies {},
        /// Was knocked down and is still in it: lies there, covers up, rolls away or gets up, as `ff_combat` counts `spent`.
        8 Down { how: u8 },
        /// Joined to the nearest other one in a hold: what they are in it, and what they are about to do, as in
        /// `ff_combat::hold`.
        9 Holds { role: u8, act: u8 },
        /// Ducked, head and chest so far to the left of the fighter, in cm.
        10 Ducks { lean: i8, guards: bool },
        /// Kicks or shoves: which, as in `ff_combat::kick`.
        11 Kicks { which: u8 },
    }
}

/// In a fight: hundredths of a millimetre in one, and thousandths of a degree in what a `Blade` counts angles in.
const MM: i64 = 100;
const ANGLE: i64 = 10;
/// Speeds are told in whole degrees: finer is not seen, and costs a byte each.
const SPEED: i64 = 1000;

impl Blade {
    /// What can be seen of a fighter. A fight counts x and angles to the left, the world to the right.
    pub fn of(player: PlayerId, field: &Field, f: &Fighter) -> Self {
        let short = |n: i64| n.clamp(i16::MIN.into(), i16::MAX.into()) as i16;
        let long = |n: i64| n.clamp(i32::MIN.into(), i32::MAX.into()) as i32;
        let whole = |n: i64| short((n + n.signum() * SPEED / 2) / SPEED);
        let (mut pos, turn) = field.stands(f);
        // on a stair the body is still on its way
        pos.y = pos.y.saturating_sub(long(f.sunk / MM));
        let doing = match f.phase {
            _ if !f.alive => SwordDoing::Lies {},
            WIND => SwordDoing::WindsUp { stab: f.stab, steps: (-f.spent).clamp(0, 255) as u8 },
            SWING => SwordDoing::Strikes { stab: f.stab, spent: f.spent != 0 },
            RECOVER => SwordDoing::Recovers {},
            OPEN => SwordDoing::Reels {},
            KICK_PHASE => SwordDoing::Kicks { which: f.spent.clamp(FRONT, SHOVE) as u8 },
            HOLD => {
                SwordDoing::Holds { role: f.spent.clamp(HOLDS, PINNED) as u8, act: f.act.clamp(WAITS, TURNS) as u8 }
            }
            DOWN => SwordDoing::Down { how: f.spent.clamp(LIES, RISES) as u8 },
            _ if f.dodge > 0 => SwordDoing::StepsAside {},
            // a guard held from a duck is told as both: the body there is what can be hit
            _ if f.low > 0 => SwordDoing::Ducks { lean: (f.lean / 10).clamp(-127, 127) as i8, guards: f.braced },
            _ if f.braced => SwordDoing::Guards {},
            _ => SwordDoing::Nothing {},
        };
        let guards = matches!(doing, SwordDoing::Guards {} | SwordDoing::Ducks { guards: true, .. });
        Self {
            gear: f.gear.code(),
            player,
            team: TeamId(f.team as u16),
            pos,
            turn,
            going: (short(-(f.vx + f.kx) / MM), short((f.vz + f.kz) / MM)),
            yaw: short(-f.yaw / ANGLE),
            pitch: short(f.pitch / ANGLE),
            yaw_speed: whole(-f.wy),
            pitch_speed: whole(f.wp),
            reach: short(f.reach / MM),
            lift: short(f.lift / MM),
            doing,
            since: if guards { f.guard } else { f.t }.clamp(0, u16::MAX.into()) as u16,
            side: short(-if guards { f.guard_side } else { f.side } / 1000),
        }
    }

    /// The other way round, as far as others can touch or be touched by it. `whole` is a fighter as they begin.
    pub fn fighter(&self, field: &Field, whole: Fighter) -> Fighter {
        let mut f = whole;
        f.gear = ff_combat::Gear::from_code(self.gear).unwrap_or_default();
        // too far away from the middle to matter otherwise
        f.alive = field.put(&mut f, self.pos, self.turn) && self.doing != SwordDoing::Lies {};
        f.team = self.team.0.into();
        (f.vx, f.vz) = (-i64::from(self.going.0) * MM, i64::from(self.going.1) * MM);
        // the server may lie, and no fight has other angles and speeds than these
        let angle = |n: i16| (i64::from(n) * ANGLE).clamp(-180_000, 180_000);
        let speed = |n: i16| (i64::from(n) * SPEED).clamp(-10_000_000, 10_000_000);
        (f.yaw, f.pitch) = (-angle(self.yaw), angle(self.pitch));
        (f.wy, f.wp) = (-speed(self.yaw_speed), speed(self.pitch_speed));
        (f.aim_y, f.aim_p) = (f.yaw, f.pitch);
        let short = |n: i16| (i64::from(n) * MM).clamp(-100_000, 100_000);
        (f.reach, f.lift) = (short(self.reach), short(self.lift));
        (f.t, f.side) = (self.since.into(), -i64::from(self.side).clamp(-180, 180) * 1000);
        f.spent = 0;
        f.phase = match self.doing {
            SwordDoing::WindsUp { stab, steps } => {
                (f.stab, f.spent) = (stab, -i64::from(steps));
                WIND
            }
            SwordDoing::Strikes { stab, spent } => {
                (f.stab, f.spent) = (stab, spent.into());
                SWING
            }
            SwordDoing::Recovers {} => RECOVER,
            SwordDoing::Reels {} => OPEN,
            SwordDoing::Down { how } => {
                // only what they do now is told: whoever rolls or gets up has lain there
                let how = i64::from(how).min(RISES);
                (f.spent, f.down) = (how, if how == LIES { f.t } else { 1000 });
                DOWN
            }
            SwordDoing::Holds { role, act } => {
                (f.spent, f.act, f.down) = (i64::from(role).min(PINNED), i64::from(act).min(TURNS), 1000);
                HOLD
            }
            SwordDoing::Guards {} => {
                (f.braced, f.guard, f.guard_side) = (true, f.t, f.side);
                FREE
            }
            SwordDoing::Kicks { which } => {
                f.spent = i64::from(which).min(SHOVE);
                KICK_PHASE
            }
            SwordDoing::Ducks { lean, guards } => {
                // as low as the rules let anybody be
                (f.low, f.lean) = (1000, i64::from(lean) * 10);
                if guards {
                    (f.braced, f.guard, f.guard_side) = (true, f.t, f.side);
                }
                FREE
            }
            SwordDoing::StepsAside {} => {
                f.dodge = 1;
                FREE
            }
            SwordDoing::Nothing {} | SwordDoing::Lies {} => FREE,
        };
        f
    }
}

impl ServerMessage {
    /// As many messages as the blades need, always at least one, the own fighter in the first.
    pub fn fighters(
        step: u64,
        your_move: u32,
        mut you: Option<OwnFighter>,
        list: Vec<Blade>,
    ) -> impl Iterator<Item = Self> {
        let mut pieces = packed::split(list, MOST_BLADES, LARGEST_LOSSY - OWN_BYTES);
        if pieces.is_empty() {
            pieces.push(Packed::default());
        }
        let all = (0..).zip(pieces);
        all.map(move |(part, list)| Self::Fighters { step, your_move, part, you: you.take(), list })
    }
}

pub(crate) fn fits(list: &[Blade]) -> bool {
    list.len() <= MOST_BLADES
}
