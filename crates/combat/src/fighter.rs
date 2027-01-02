//! One fighter: what is known about it, and where its blade and body are.
use crate::hold::{PINNED, PINS};
use crate::maths::*;
use crate::numbers::Rules;
use crate::numbers::{make_of, CLOTHS, FITTINGS, GRIPS, HAFTS, HEADS, LINES, MAKES, METALS, SHELLS, WEAPONS, WRAPS};
use crate::{fine_item, Tuned, FINE};
use ff_api::GearCode;
use ff_base::{Bad, Reader, Wire};

pub const HZ: i64 = 60;
pub const PARTS: i64 = 4;
pub const POWER: u8 = 1;
pub const BRACE: u8 = 2;
pub const DODGE: u8 = 4;
/// Head and chest go down under what comes high, and with a step to a side they lean out of its way.
pub const DUCK: u8 = 8;
/// A kick; ducked it goes low, and with the guard up it is a shove.
pub const KICK: u8 = 16;
/// What a client may send for one step. `seen` = the enemy step its screen showed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Input {
    pub seen: u32,
    pub yaw: i32,
    pub pitch: i32,
    pub face: i32,
    pub reach: i8,
    pub buttons: u8,
    pub left: i8,
    pub forward: i8,
}
impl Input {
    /// Anything a client sends is forced into the allowed range here.
    pub fn clean(mut self, r: &Rules) -> Input {
        let l = &r.limits;
        self.yaw = self.yaw.clamp(-(l.yaw * 1000) as i32, (l.yaw * 1000) as i32);
        self.pitch = self.pitch.clamp((l.pitch_low * 1000) as i32, (l.pitch_high * 1000) as i32);
        self.face = (self.face as i64).rem_euclid(TURN) as i32;
        self.reach = self.reach.clamp(-1, 1);
        self.buttons &= 31;
        self.left = self.left.clamp(-100, 100);
        self.forward = self.forward.clamp(-100, 100);
        self
    }
    /// The same steps, but the weapon only breaks off what it had begun, so that it can be put away.
    pub fn calmed(mut self, phase: i64) -> Input {
        self.buttons = if phase == WIND { BRACE } else { 0 };
        self
    }
}

/// A weapon and a piece of armour for head, body and limbs, numbered as `WEAPONS` and `MAKES` are. Nothing is a
/// longsword and work clothes. What a piece of armour is of stands above its make, see `worn_as`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Gear {
    pub weapon: u8,
    pub armour: [u16; 3],
    /// The weapon is a made one, a piece that the player owns, and not a plain one.
    pub fine: bool,
    /// What it is made of. Only of a made one.
    pub parts: Parts,
    /// What all the gear together adds, see `Tuned`. Told apart from the rest: it is not in the code of a gear.
    pub tuned: Tuned,
}

/// What a made weapon is put together from: places in `HEADS`, `GRIPS`, `HAFTS`, `WRAPS`, `FITTINGS` and `METALS`. All
/// zero is what the factory makes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Parts {
    pub head: u8,
    /// The shape of the handle, what it is of, and what is wound around it.
    pub grip: u8,
    pub haft: u8,
    pub wrap: u8,
    /// What is fitted to it, and of which metal.
    pub fitting: u8,
    pub metal: u8,
}

impl Parts {
    /// In 17 bits, as pieces of gear have it. The lowest 7 are from before every part could be of many materials.
    pub fn packed(self) -> u32 {
        let [head, grip, haft, wrap, fitting, metal] =
            [self.head, self.grip, self.haft, self.wrap, self.fitting, self.metal].map(u32::from);
        head & 7 | grip << 3 | fitting << 5 | (head >> 3) << 7 | haft << 8 | wrap << 11 | metal << 14
    }

    pub fn from_packed(n: u32) -> Option<Self> {
        let bits = |from: u32, many: u32| (n >> from & ((1 << many) - 1)) as u8;
        let parts = Self {
            head: bits(0, 3) | bits(7, 1) << 3,
            grip: bits(3, 2),
            fitting: bits(5, 2),
            haft: bits(8, 3),
            wrap: bits(11, 3),
            metal: bits(14, 3),
        };
        (n >> 17 == 0 && parts.exist()).then_some(parts)
    }

    fn exist(self) -> bool {
        let lists = [
            (self.head, HEADS.len()),
            (self.grip, GRIPS.len()),
            (self.haft, HAFTS.len()),
            (self.wrap, WRAPS.len()),
            (self.fitting, FITTINGS.len()),
            (self.metal, METALS.len()),
        ];
        // nothing fitted is of no metal
        lists.into_iter().all(|(n, of)| usize::from(n) < of) && (self.fitting > 0 || self.metal == 0)
    }
}

/// What a piece of armour is of: a place in `SHELLS`, or in `CLOTHS` for padded armour, and its lining in `LINES`. All
/// zero is what the factory makes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Plies {
    pub shell: u8,
    pub line: u8,
}

impl Plies {
    /// In 7 bits, as pieces of gear have it.
    pub fn packed(self) -> u32 {
        u32::from(self.line) | u32::from(self.shell) << 3
    }

    /// `None` when armour of this make can't be of that.
    pub fn from_packed(make: u8, n: u32) -> Option<Self> {
        let plies = Self { shell: (n >> 3 & 15) as u8, line: (n & 7) as u8 };
        let shells = if make == 1 { CLOTHS.len() } else { SHELLS.len() };
        let good = usize::from(plies.shell) < shells && usize::from(plies.line) < LINES.len();
        ((1..MAKES.len() as u8).contains(&make) && good && n >> 7 == 0).then_some(plies)
    }
}

impl Gear {
    /// What is on an armour part, as `worn_as` says it: one of `PLACES_OF_ARMOUR`. 0: nothing.
    pub fn worn(&self, piece: usize) -> u16 {
        self.armour.get(piece).copied().unwrap_or_else(|| self.tuned.extra(piece))
    }

    /// How it goes into messages and saves. Nothing when there is no such thing. The highest bit of the weapon says that
    /// it is a made one.
    pub fn from_code(GearCode([weapon, head, body, limbs, parts]): GearCode) -> Option<Self> {
        let (weapon, fine) = (u8::try_from(weapon).ok()? & !FINE, weapon & u32::from(FINE) != 0);
        let parts = Parts::from_packed(parts)?;
        if !fine && parts != Parts::default() {
            return None;
        }
        // work clothes are of nothing else
        let good =
            |worn: u32| worn == 0 || worn < 1 << 9 && Plies::from_packed(make_of(worn as u16), worn >> 2).is_some();
        let known = usize::from(weapon) < WEAPONS.len() && [head, body, limbs].into_iter().all(good);
        let armour = [head, body, limbs].map(|n| n as u16);
        (known && (!fine || fine_item(weapon).is_some())).then_some(Self {
            weapon,
            armour,
            fine,
            parts,
            tuned: Tuned::default(),
        })
    }

    pub fn code(self) -> GearCode {
        let [head, body, limbs] = self.armour.map(u32::from);
        let (fine, parts) = if self.fine { (FINE, self.parts) } else { (0, Parts::default()) };
        GearCode([(self.weapon | fine).into(), head, body, limbs, parts.packed()])
    }
}

macro_rules! fighter {
    ($($(#[$doc:meta])* $($field:ident)* [$low:literal $high:literal]),* ; $($(#[$list_doc:meta])* $list:ident $n:literal [$least:literal $most:literal]),* ; $($(#[$flag_doc:meta])* $flag:ident),*) => {
        /// Places in 1/100 mm, angles in 1/1000 degree, speeds in these a second, points in thousandths, time in steps.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub struct Fighter {
            $($(#[$doc])* $(pub $field: i64,)*)*
            $($(#[$list_doc])* pub $list: [i64; $n],)*
            $($(#[$flag_doc])* pub $flag: bool,)*
            /// Steps left after getting up in which nothing puts them on the ground or staggers them again.
            pub steady: i64,
            /// Steps since they were knocked down.
            pub down: i64,
            /// What they have lost since then, in hundredths of a point.
            pub taken: i64,
            /// Whom they have hold of or who has hold of them, as their number in the list and one more; 0 is nobody.
            pub with: i64,
            /// What they are about to do in a hold, see `hold`.
            pub act: i64,
            /// Steps into a duck, up to what the rules say.
            pub low: i64,
            /// How far head and chest are out of line, in mm to the left of the fighter.
            pub lean: i64,
            /// What they fight with and wear. It belongs to the player, not to the fight: it is not in the bytes, and
            /// whoever reads a fight gives it again with `Fight::arm`.
            pub gear: Gear,
            /// What a trade or a meal adds to how fast breath comes back and to how far blows push, in percent over
            /// the usual. Like the gear it is not in the bytes.
            pub breath_more: i64,
            pub knock_more: i64,
            /// The next deadly blow leaves them a little life instead, and takes this away. Not in the bytes either.
            pub spare: bool,
        }
        impl Fighter {
            /// The bytes of one whose numbers are all as long as they can be, for the limits of messages.
            pub fn extremes(out: &mut Vec<u8>) {
                $($(let _ = stringify!($field); longest($low, $high).put(out);)*)*
                $((0..$n).for_each(|_| longest($least, $most).put(out));)*
                $(let _ = stringify!($flag); true.put(out);)*
                out.pop();
                LATER.put(out);
                LATE.iter().for_each(|(low, high)| longest(*low, *high).put(out));
            }
        }
        /// The least and most of every number, in the order of the bytes.
        #[cfg(test)]
        pub(crate) fn ranges() -> Vec<(i64, i64)> {
            let mut all = vec![];
            $($(let _ = stringify!($field); all.push(($low, $high));)*)*
            $(all.extend([($least, $most); $n]);)*
            all
        }
        impl Wire for Fighter {
            fn put(&self, out: &mut Vec<u8>) {
                $($(self.$field.put(out);)*)*
                $(self.$list.iter().for_each(|n| n.put(out));)*
                $(self.$flag.put(out);)*
                let late = [self.steady, self.down, self.taken, self.with, self.act, self.low, self.lean];
                if late != [0; LATE.len()] {
                    // the last flag carries the news that more follows
                    out.pop();
                    (LATER + u8::from(self.bare)).put(out);
                    late.iter().for_each(|n| n.put(out));
                }
            }
            /// Bytes may come from a damaged file: a number that no fight can lead to is refused.
            fn get(r: &mut Reader) -> Result<Self, Bad> {
                let mut f = Self::default();
                $($(f.$field = within(r, $low, $high)?;)*)*
                $(for n in &mut f.$list { *n = within(r, $least, $most)?; })*
                let mut flag;
                $(flag = u8::get(r)?; f.$flag = flag & 1 == 1; if flag > 1 && stringify!($flag) != "bare" { return Err(Bad::Value) })*
                if flag > LATER + 1 {
                    return Err(Bad::Value);
                }
                if flag >= LATER {
                    let mut late = [0; LATE.len()];
                    for (n, (low, high)) in late.iter_mut().zip(LATE) { *n = within(r, low, high)?; }
                    if late == [0; LATE.len()] {
                        return Err(Bad::Value);
                    }
                    [f.steady, f.down, f.taken, f.with, f.act, f.low, f.lean] = late;
                }
                // the gear stays the plain one
                Ok(f)
            }
        }
    };
}

/// Saves from before fighters could be knocked down lack seven numbers. They only follow when one of them isn't zero,
/// and then the last flag says so.
const LATER: u8 = 2;
/// The least and most of `steady`, `down`, `taken`, `with`, `act`, `low` and `lean`.
pub(crate) const LATE: [(i64, i64); 7] =
    [(0, 1000), (0, 10_000), (0, 1_000_000), (0, 64), (0, 5), (0, 1000), (-1000, 1000)];

fn longest(low: i64, high: i64) -> i64 {
    if low.abs() > high {
        low
    } else {
        high
    }
}

pub(crate) fn within(r: &mut Reader, low: i64, high: i64) -> Result<i64, Bad> {
    let n = i64::get(r)?;
    if (low..=high).contains(&n) {
        Ok(n)
    } else {
        Err(Bad::Value)
    }
}

fighter! {
    /// Place: at most 200 m from the middle of the fight.
    x z [-20_000_000 20_000_000],
    /// Height of what they stand on, over the middle of the fight.
    floor [-25_000_000 25_000_000],
    /// How much lower than that the body still is on its way up a stair; below 0 on its way down.
    sunk [-50_000 50_000],
    /// How fast they fall.
    fall [0 5_000_000],
    /// Own speed.
    vx vz [-2_000_000 2_000_000],
    /// The speed of being pushed.
    kx kz [-2_000_000 2_000_000],
    /// Where the body faces.
    body [-180_000 180_000],
    /// How fast it turns.
    turning [-2_000_000 2_000_000],
    /// Where the blade points, seen from the body.
    yaw pitch [-180_000 180_000],
    /// How fast that changes.
    wy wp [-10_000_000 10_000_000],
    /// Where the hand wants the blade.
    aim_y aim_p [-180_000 180_000],
    /// How fast that place moves.
    aim_vy aim_vp [-20_000_000 20_000_000],
    /// Hands further out.
    reach [-100_000 100_000],
    /// How fast they move out.
    wr [-2_000_000 2_000_000],
    /// Hands higher.
    lift [-100_000 100_000],
    stamina [0 100_000],
    /// Steps without effort.
    rest [0 1_000_000],
    life [0 1_000_000],
    /// Above 0 while dodging, below 0 while resting from it.
    dodge [-200 200],
    /// The way of the dodge, in percent.
    dodge_x dodge_z [-100 100],
    /// Which part of a strike this is: `FREE` to `KICK_PHASE`.
    phase [0 7],
    /// For how many steps.
    t [-100 1_000_000],
    /// From where on the clock it comes.
    side [-180_000 180_000],
    /// 1 once this strike has met something. During the wind-up: minus its length. More after a shot, see `LOOSED`.
    spent [-600 5],
    /// Steps left in which a stopped blade waits to hear what became of it.
    caught [0 100],
    /// Steps left in which no strike can begin, because the other one is still waiting.
    locked [0 100],
    /// Steps the guard is up. Below 0 it was let go a moment ago.
    guard [-100 1_000_000],
    guard_side [-180_000 180_000],
    /// Steps since the guard began to beat the coming blade away. Below 0 until the button is let go.
    beat [-1 100],
    /// Fighters of one team don't touch each other with their blades.
    team [0 100_000],
    /// Steps left for a quick answer after a parry.
    quick [0 200];
    /// What is left of each part of the body, in hundredths of a point.
    health 7 [0 100_000],
    /// Where the path of the hand began, and how fast it was there.
    from 4 [-400_000 400_000],
    /// The wish when the strike was committed.
    at_commit 2 [-180_000 180_000];
    /// A thrust, not a cut.
    stab, braced, power, alive,
    /// The sword is put away: there is no blade, and something else moves the body. It can still be struck.
    bare
}

/// The phases of a fighter.
pub const FREE: i64 = 0;
pub const WIND: i64 = 1;
pub const SWING: i64 = 2;
pub const RECOVER: i64 = 3;
pub const OPEN: i64 = 4;
/// Knocked down. What they do there is in `spent`, from `LIES` to `RISES`; `down` counts all steps of it.
pub const DOWN: i64 = 5;
/// Joined to somebody else, see `hold`. What they are in it is in `spent`.
pub const HOLD: i64 = 6;
/// Kicking or shoving, see `kick`. Which is in `spent`.
pub const KICK_PHASE: i64 = 7;
pub const LIES: i64 = 0;
pub const COVERS: i64 = 1;
pub const ROLLS: i64 = 2;
pub const RISES: i64 = 3;
/// A body takes this long to fall, and is then this high, in percent.
const FALLS: i64 = 12;
const FLAT: i64 = 40;
/// So high is somebody who kneels over another one.
const KNEELS: i64 = 65;
/// Where on the clock a blade direction lies: 0 above, 90 left, -90 right, 180 below. None in the middle.
pub fn side_of(yaw: i64, pitch: i64) -> Option<i64> {
    let y = pitch - 30_000;
    if hyp(yaw, y) < 10_000 {
        None
    } else {
        Some(atan2(yaw, y))
    }
}
impl Fighter {
    pub(crate) fn enter(&mut self, phase: i64) {
        self.phase = phase;
        self.t = 0;
        self.caught = 0;
        self.from = [self.aim_y, self.aim_p, self.aim_vy / HZ, self.aim_vp / HZ];
    }
    /// Adds to the speed of being pushed, which has a limit.
    pub(crate) fn push(&mut self, r: &Rules, x: i64, z: i64) {
        self.kx += x;
        self.kz += z;
        let (h, top) = (hyp(self.kx, self.kz), r.mv.knock_top * MM);
        if h > top {
            self.kx = self.kx * top / h;
            self.kz = self.kz * top / h;
        }
    }
    /// Takes the sword in the hand; see `Fight::draw`.
    pub(crate) fn draw(&mut self) {
        if self.bare && self.alive {
            self.bare = false;
            self.enter(RECOVER);
            self.spent = 1;
        }
    }
    /// Puts the sword away. Only for somebody who is doing nothing with it; see `Fight::sheathe`.
    pub(crate) fn put_away(&mut self) {
        self.bare = true;
        (self.guard, self.beat, self.quick, self.dodge) = (0, 0, 0, 0);
        (self.kx, self.kz, self.sunk, self.fall) = (0, 0, 0, 0);
        (self.braced, self.power) = (false, false);
    }
    /// How high the body is, in percent: less for somebody on the ground.
    pub fn tall(&self, r: &Rules) -> i64 {
        match self.phase {
            DOWN if self.spent == RISES => {
                FLAT + (100 - FLAT) * self.t.clamp(0, r.ground.rise_steps) / r.ground.rise_steps.max(1)
            }
            DOWN => 100 - (100 - FLAT) * self.down.min(FALLS) / FALLS,
            HOLD if self.spent == PINNED => 100 - (100 - FLAT) * self.down.min(FALLS) / FALLS,
            HOLD if self.spent == PINS => 100 - (100 - KNEELS) * self.down.min(FALLS) / FALLS,
            _ if self.low > 0 && r.duck.steps > 0 => {
                100 - (100 - r.duck.tall_pct) * self.low.min(r.duck.steps) / r.duck.steps
            }
            _ => 100,
        }
    }
    /// The height at which the feet are seen.
    pub fn feet(&self) -> i64 {
        self.floor - self.sunk
    }
    /// Can be hurt more: beaten back, exhausted, or after a heavy miss.
    pub fn is_open(&self) -> bool {
        self.phase == OPEN || self.phase == RECOVER && self.spent == 0
    }
    /// Between two places on a round path: starts with the speed the hand has, arrives with speed `tv` (per step).
    pub(crate) fn path(&self, to: [i64; 2], tv: [i64; 2], n: i64) -> [i64; 2] {
        let n = n.max(1);
        let u = (self.t.min(n) << 12) / n;
        let (u2, u3) = ((u * u) >> 12, (((u * u) >> 12) * u) >> 12);
        let one = 4096;
        [0, 1].map(|k| {
            (self.from[k] * (2 * u3 - 3 * u2 + one)
                + self.from[k + 2] * n * (u3 - 2 * u2 + u)
                + to[k] * (3 * u2 - 2 * u3)
                + tv[k] * n * (u3 - u2))
                >> 12
        })
    }
}
pub struct Pose {
    pub hand: V3,
    pub tip: V3,
    pub hand_dir: V3,
}
impl Fighter {
    /// The first or the second of a duel, each for a team of their own.
    pub fn new(r: &Rules, who: usize) -> Fighter {
        let s = if who == 0 { -1 } else { 1 };
        let mut f = Fighter {
            z: s * r.mv.start_gap * MM / 2,
            body: if who == 0 { 0 } else { 180_000 },
            team: who as i64,
            pitch: 50_000,
            aim_p: 50_000,
            stamina: 100_000,
            alive: true,
            life: r.life * 1000,
            ..Default::default()
        };
        for i in 0..7 {
            f.health[i] = r.health[i] * 100
        }
        f
    }
    pub fn pose_at(&self, r: &Rules, yaw: i64, pitch: i64) -> Pose {
        let a = &r.arms;
        let hd =
            dir(self.body + yaw * a.hand_yaw_pct / 100, pitch * a.hand_pitch_pct / 100 + a.hand_pitch_offset * 1000);
        let hand = v(self.x, self.feet() + a.shoulder_height * self.tall(r) / 100 * MM + self.lift, self.z)
            + hd.mul(a.hand_distance * MM + self.reach, Q);
        Pose { hand, tip: hand + dir(self.body + yaw, pitch).mul(r.weapon(self).length * MM, Q), hand_dir: hd }
    }
    pub fn pose(&self, r: &Rules) -> Pose {
        self.pose_at(r, self.yaw, self.pitch)
    }
    pub fn tip_speed(&self) -> i64 {
        hyp((self.wy * cos(self.pitch)) >> 20, self.wp) / 1000 * 1745 * 13 / 10
    }
    pub fn arm(&self, r: &Rules) -> i64 {
        let m = (self.health[3] * 100 / (r.health[3] * 100)).min(self.health[4] * 100 / (r.health[4] * 100)).max(0);
        r.strength_pct.arm_hurt + (100 - r.strength_pct.arm_hurt) * m / 100
    }
    pub fn leg(&self, r: &Rules) -> i64 {
        let m = (self.health[5] * 100 / (r.health[5] * 100)).min(self.health[6] * 100 / (r.health[6] * 100)).max(0);
        r.strength_pct.leg_hurt + (100 - r.strength_pct.leg_hurt) * m / 100
    }
    fn local(&self, left: i64, up: i64, front: i64, tall: i64) -> V3 {
        let (s, c) = (sin(self.body), cos(self.body));
        v(
            self.x + ((left * MM * c + front * MM * s) >> 20),
            self.feet() + up * tall / 100 * MM,
            self.z + ((-left * MM * s + front * MM * c) >> 20),
        )
    }
    /// Seven hit parts: start, end, radius in mm.
    pub fn part(&self, r: &Rules, i: usize) -> (V3, V3, i64) {
        self.part_with(&self.pose(r), i, self.tall(r))
    }
    pub(crate) fn part_with(&self, pose: &Pose, i: usize, tall: i64) -> (V3, V3, i64) {
        // head, chest and shoulders go out of line
        let out = if matches!(i, 0 | 1 | 3 | 4) { self.lean } else { 0 };
        let part = match i {
            0 => (self.local(0, 1610, 30, tall), self.local(0, 1720, 30, tall), 105),
            1 => (self.local(0, 1200, 0, tall), self.local(0, 1420, 0, tall), 165),
            2 => (self.local(0, 960, 0, tall), self.local(0, 1130, 0, tall), 150),
            3 => {
                let d = (pose.hand - pose.tip).unit();
                let s = self.local(190, 1420, 0, tall);
                (s, s.lerp(pose.hand + d.mul(160 * MM, Q), 4, 5), 50)
            }
            4 => {
                let s = self.local(-190, 1420, 0, tall);
                (s, s.lerp(pose.hand, 4, 5), 50)
            }
            5 => (self.local(100, 880, 0, tall), self.local(130, 90, 170, tall), 75),
            _ => (self.local(-100, 880, 0, tall), self.local(-140, 90, -150, tall), 75),
        };
        let side = self.local(out, 0, 0, 100) - self.local(0, 0, 0, 100);
        (part.0 + side, part.1 + side, part.2)
    }
}

pub fn mix(a: &Fighter, b: &Fighter, n: i64, d: i64) -> Fighter {
    let l = |p: i64, q: i64| p + (q - p) * n / d;
    let mut f = *b;
    f.x = l(a.x, b.x);
    (f.floor, f.sunk) = (l(a.floor, b.floor), l(a.sunk, b.sunk));
    f.z = l(a.z, b.z);
    f.body = a.body + turn(b.body, a.body) * n / d;
    f.yaw = l(a.yaw, b.yaw);
    f.pitch = l(a.pitch, b.pitch);
    f.reach = l(a.reach, b.reach);
    f.lift = l(a.lift, b.lift);
    f.aim_y = l(a.aim_y, b.aim_y);
    f.aim_p = l(a.aim_p, b.aim_p);
    f
}
pub fn blend(a: &Fighter, b: &Fighter, n: i64, d: i64) -> Fighter {
    let mut f = mix(a, b, n, d);
    if a.alive {
        f.alive = if n >= d { b.alive } else { a.alive }
    }
    f
}
