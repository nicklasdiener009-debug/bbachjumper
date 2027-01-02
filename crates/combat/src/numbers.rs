//! Every number of a fight, read from the balance data. Nothing is written in the code.
use crate::crossbow::{is_stave, Crossbow, CROSSBOW};
use crate::fighter::{Fighter, Gear, Parts, Plies, WIND};
use crate::strike::{LOOSED_LONG, LOOSED_QUICK};
use ff_content::{Content, ItemId, Stat};
use std::borrow::Cow;

macro_rules! numbers {
    ($($(#[$doc:meta])* $group:ident $id:literal { $($field:ident),* $(,)? })*) => {
        $($(#[$doc])* #[derive(Clone, Default, PartialEq, Eq, Debug)] pub struct $group { $(pub $field: i64),* }
        impl $group {
            #[allow(dead_code)] // some are only read under other names
            fn read(content: &Content) -> Result<Self, String> {
                Self::read_as(content, $id)
            }
            fn read_as(content: &Content, id: &str) -> Result<Self, String> {
                Ok(Self { $($field: number(content, &format!("{id}_{}", stringify!($field)))?),* })
            }
        })*
    };
}

fn number(content: &Content, id: &str) -> Result<i64, String> {
    let id = format!("fight_{id}");
    content.balance.get(&id).copied().ok_or(format!("the balance data has no {id}"))
}

numbers! {
    /// What the further pieces of armour cover, in percent of what lies under them: shoulders of the chest, a belt of
    /// the belly, hands of each arm and feet of each leg. Arms of their own cover the arms in place of the limbs.
    Places "place" { shoulders_pct, belt_pct, hands_pct, feet_pct }
    /// One weapon: lengths in mm, turning in degrees a second.
    Weapon "weapon" {
        length,
        accel,
        top_speed,
        inertia,
        full_damage,
        // 1 when it beats instead of cutting and stabbing
        blunt,
        // how long wind-ups and recoveries take, in percent
        pace_pct,
        // how fast somebody walks in a fight with it, in percent
        step_pct,
        // breath: what a blow with it takes from a guard, and what holding one off with it takes, in percent
        crush_pct,
        cover_pct,
        // how long before a blow lands a press of strike still parries it
        beat_steps,
        // damage from behind, in percent
        back_pct,
        // after a blow that landed, so long the next strike comes as quickly as after a parry
        flow_steps,
        // so much longer whoever it struck takes to come round
        shake_steps,
        // breath of a strike, in percent
        cost_pct,
    }
    /// What the head of a made weapon is of, or the limbs of a bow, in percent of the plain weapon's: harm, how long
    /// wind-ups take, breath of a strike, breath it takes from a guard, and blows until it is worn out.
    Head "head" {
        damage_pct,
        pace_pct,
        cost_pct,
        crush_pct,
        wear_pct,
    }
    /// What its handle or its fitting is of, or what is wound around the handle, in percent of the usual: how long
    /// wind-ups take, breath of a strike, breath it takes from a guard and that a guard with it takes, and wear.
    Stuff "haft" {
        pace_pct,
        cost_pct,
        crush_pct,
        cover_pct,
        wear_pct,
    }
    /// How good a material is, from 1 to 5, and how heavy, in percent of steel in a head and of oak in a handle.
    Worth "worth" {
        tier,
        weight,
    }
    /// What the weight of all its parts makes of a weapon, in percent of one of middling weight.
    Class "class" {
        damage_pct,
        length_pct,
        pace_pct,
        cost_pct,
        crush_pct,
        step_pct,
    }
    /// How it is gripped, in percent: length, or the speed of arrows; how heavy it is to turn; how fast one walks with it.
    Grip "grip" {
        length_pct,
        pace_pct,
        cost_pct,
        inertia_pct,
        step_pct,
    }
    /// What is fitted to it. The last three are for bows and staves: the time until the next, until it gives the most,
    /// and the breath of holding it ready.
    Fitting "fitting" {
        beat_steps,
        crush_pct,
        shake_steps,
        cover_pct,
        cost_pct,
        reload_pct,
        long_pct,
        tire_pct,
    }
    /// The bow: how long it is drawn and nocked again, how its arrows fly, and what a shot costs in breath.
    Bow "bow" {
        draw_steps,
        reload_steps,
        speed_mm_s,
        drop_mm_s2,
        life_steps,
        cost,
        // let go after `quick_steps` but before it is full, and held full for `steady_steps`: speed and harm in percent
        quick_steps,
        quick_pct,
        quick_reload_steps,
        steady_steps,
        steady_pct,
        tire_per_s,
    }
    /// One spell: how long it takes to call, how long its mark warns, how wide it bursts, how hard it pushes, for how
    /// long it staggers, and what it costs in breath and casting salt.
    Spell "spell" {
        cast_steps,
        warn_steps,
        radius_mm,
        push_mm_s,
        chill_steps,
        cost,
        salt,
    }
    /// What all spells share: how far off they can be laid, how long it takes to begin the next, and what holding a
    /// ready one does: after `deep_steps` it bursts wider for more salt, and it takes breath.
    Casting "spell" {
        range_mm,
        reload_steps,
        deep_steps,
        deep_radius_pct,
        deep_salt_pct,
        tire_per_s,
        // 1 when gale and frost act on embers that lie within them
        stirs,
    }
    /// A thrust with bare fists: no guard stops it, and it throws whoever has stood long enough off their balance.
    Grab "grab" {
        harm_pct,
        throw_steps,
        push_mm_s,
        footing_steps,
    }
    /// Being knocked down, and getting up again.
    Floor "ground" {
        // a throw puts on the ground who has less breath than this, in percent
        below_pct,
        // nothing but covering works before that, and after the other they get up by themselves
        stun_steps,
        lie_steps,
        rise_steps,
        rise_cost,
        roll_steps,
        roll_mm_s,
        roll_cost,
        // what gets through to somebody who covers up, and the most of a whole life that one fall can take, in percent
        cover_pct,
        most_pct,
        // so long after getting up nothing puts them down or staggers them again
        steady_steps,
    }
    /// Kicks and the shove, see `kick`.
    Kick "kick" {
        // 0: nobody kicks
        wind_steps,
        recover_steps,
        reach_mm,
        damage,
        low_damage,
        cost,
        shove_cost,
        push_mm_s,
        shove_mm_s,
        stagger_steps,
        guard_pct,
        guard_breath,
    }
    /// Ducking and leaning.
    Duck "duck" {
        // steps all the way down; 0: nobody ducks
        steps,
        tall_pct,
        step_pct,
        lean_mm,
        tire_per_s,
    }
    /// What a punch does beyond its wound.
    Punch "punch" {
        // breath that one to the body takes
        body_breath,
        // held back this long after the arm is ready, it is a heavy one: harder, dearer and slower to come back from
        heavy_steps,
        heavy_harm_pct,
        heavy_cost,
        heavy_recover_pct,
    }
    /// Punches that are more than a quick or a heavy one. All 0 in a world without them.
    Arm "arm" {
        // so much more takes a punch from below of one who is ducked or reels
        uppercut_more_pct,
        // so much more takes a heavy punch from above, and so much longer it is to come back from
        overhand_more_pct,
        overhand_slow_pct,
        // bodies so close are struck with the elbow, which takes breath as well
        elbow_mm,
        elbow_breath,
    }
    /// Two bodies that are joined, see `hold`.
    Joined "hold" {
        // 0 in a world without holds
        most_steps,
        carry_steps,
        pin_steps,
        gap_mm,
        push_mm_s,
        carry_mm_s,
        // a grab at this speed is run into somebody; with so much force it carries them back or brings both down
        rush_mm_s,
        drive_mm_s,
        fell_mm_s,
        ready_pct,
        aside_pct,
        // so long stands open whose run failed or who was pushed off
        fail_steps,
        off_steps,
        rest_steps,
        punch_steps,
        punch_cost,
        punch_harm_pct,
        knee_steps,
        knee_cost,
        knee_harm_pct,
        knee_breath,
        fell_steps,
        fell_cost,
        free_steps,
        free_cost,
        turn_cost,
        wall_harm_pct,
    }
    /// What a piece of armour lets through of each kind of blow, and what its weight costs in speed and breath,
    /// all in percent.
    Make "armour" {
        cut_pct,
        blunt_pct,
        stab_pct,
        weight_pct,
    }
    /// What a lining changes: of what gets through, in percent, and what it weighs more.
    Line "line" {
        cut_pct,
        blunt_pct,
        stab_pct,
        weight_pct,
    }
    /// What another material than the usual changes in a piece of armour: of what gets through, in percent, what it
    /// weighs more, and how many blows it takes, in percent.
    Shell "shell" {
        cut_pct,
        blunt_pct,
        stab_pct,
        weight_pct,
        wear_pct,
    }
    /// How strong and fast the arms are, in percent of the weapon's own numbers.
    Strength "strength_pct" {
        power,
        light,
        brace_inertia,
        tired,
        arm_hurt,
        leg_hurt,
        follow,
    }
    /// How far the arms can turn the blade, in degrees.
    Limits "limits" {
        yaw,
        pitch_low,
        pitch_high,
        turn_per_s,
    }
    /// Where the hands go, in mm.
    Arms "arms" {
        shoulder_height,
        hand_distance,
        hand_yaw_pct,
        hand_pitch_pct,
        hand_pitch_offset,
        pull_back,
        thrust,
        reach_accel,
        reach_speed,
        cut,
        lift,
        sink,
        lift_speed,
    }
    /// Blades against blades and bodies.
    Touch "contact" {
        blade_gap,
        bounce_pct,
        bind_drag_pct,
        bite,
        bite_keep_pct,
        body_kg,
    }
    /// Breath, in points of 100.
    Stamina "stamina" {
        clash_min,
        clash_max,
        back_per_s,
        back_after_steps,
        dodge,
    }
    /// A strike runs through fixed parts: wind-up, then committed. Steps of 1/60 s, degrees, points.
    Strike "strike" {
        wind,
        wind_next,
        wind_answer,
        wind_redirect,
        hang,
        cut,
        recover,
        recover_miss,
        next_after,
        guard_after,
        open,
        broken,
        flinch,
        adjust,
        redirect,
        swing_accel,
        swing_top,
        swing_inertia,
        open_pct,
        stab_pct,
        cost,
        cost_redirect,
        cost_cancel,
        together,
        live,
        recover_stab,
    }
    /// A guard covers `width` degrees to each side, `width_stab` against a thrust, from strikers up to `front` degrees
    /// to each side of where the body faces.
    Guard "guard" {
        width,
        width_stab,
        front,
        up,
        beat,
        beat_miss,
        beat_cost,
        again,
        turn_per_step,
        reach,
        cost,
        parry_gain,
        answer,
        lift,
        sink,
        seek,
    }
    /// Feet, in mm and mm a second.
    Move "move" {
        forward,
        back,
        side,
        accel,
        dodge_speed,
        dodge_steps,
        dodge_rest_steps,
        body_gap,
        knock_mm_s,
        knock_keep_pct,
        knock_top,
        most_per_step,
        arena_radius,
        start_gap,
    }
    /// What is allowed for a slow connection, in steps and mm.
    Net "net" {
        wait_cap_steps,
        jitter_steps,
        evade_gap,
        share_pct,
    }
    /// Walls and door posts, in mm.
    Walls "wall" {
        body,
        scrape,
    }
    /// New breath: what comes back to whoever strikes an enemy down, in percent of a whole life and a full stamina.
    Breath "breath" {
        life_pct,
        stamina_pct,
    }
}

/// The seven parts of a body, in the order used everywhere.
pub const PARTS_OF_BODY: [&str; 7] = ["head", "chest", "belly", "left_arm", "right_arm", "left_leg", "right_leg"];

/// The weapons, as `Gear::weapon` counts them, by their names in the balance data.
pub const WEAPONS: [&str; 11] =
    ["weapon", "axe", "mace", "dagger", "fists", "bow", "shield", "gale", "frost", "ember", "crossbow"];
/// Those that do more than strike.
pub const FISTS: u8 = 4;
pub const BOW: u8 = 5;
pub const SHIELD: u8 = 6;
/// The first of the three staves; each casts its own spell.
pub const GALE: u8 = 7;
/// A spell with this added is a deep one, called by holding a ready staff for longer.
pub const DEEP: u8 = 3;
/// The makes of armour, as `Gear::armour` counts them.
pub const MAKES: [&str; 4] = ["work", "padded", "riveted", "plate"];
/// What armour is lined with. The first is as the factory makes it.
pub const LINES: [&str; 6] = ["plain", "leather", "quilted", "strapped", "wool", "silk"];
/// A piece of armour in one number: its make, and above that what it is of, see `Plies::packed`.
pub fn worn_as(make: u8, plies: u32) -> u16 {
    u16::from(make & 3) | (plies as u16) << 2
}
pub fn make_of(worn: u16) -> u8 {
    (worn & 3) as u8
}
/// As `Piece::parts` of it is.
pub fn plies_of(worn: u16) -> u32 {
    (worn >> 2).into()
}
/// What made weapons are put together from, as `Parts` counts them, by their names in the balance data. The first of each
/// is what the factory uses. New ones only at the end: saves keep the places.
pub const HEADS: [&str; 14] = [
    "steel", "oak", "iron", "bronze", "crucible", "damask", "sky", "copper", "brass", "lead", "silver", "gold",
    "birch", "pine",
];
pub const GRIPS: [&str; 4] = ["plain", "shaped", "long", "short"];
pub const HAFTS: [&str; 7] = ["oak", "carved", "iron", "steel", "brass", "birch", "pine"];
pub const WRAPS: [&str; 8] = ["plain", "leather", "rope", "linen", "wool", "silk", "silver", "sky"];
pub const FITTINGS: [&str; 4] = ["plain", "counterweight", "heavy", "broad"];
pub const METALS: [&str; 8] = ["iron", "lead", "copper", "bronze", "brass", "steel", "silver", "gold"];
/// What plate and rings are of, and what padded armour is sewn from.
pub const SHELLS: [&str; 10] =
    ["steel", "iron", "bronze", "crucible", "damask", "sky", "copper", "brass", "silver", "gold"];
pub const CLOTHS: [&str; 4] = ["linen", "wool", "silk", "leather"];
/// What the weight of a weapon makes of it.
pub const CLASSES: [&str; 3] = ["light", "middling", "heavy"];
/// The goods for each of them.
const OF_HEADS: [&str; 14] = [
    "steel_bar",
    "oak_log",
    "iron_bar",
    "bronze_bar",
    "crucible_steel",
    "damask_steel",
    "sky_steel",
    "copper_bar",
    "brass_bar",
    "lead_bar",
    "silver_bar",
    "gold_bar",
    "birch_log",
    "pine_log",
];
const OF_HAFTS: [&str; 7] = ["plank", "carved_oak", "iron_bar", "steel_shaft", "brass_tube", "birch_log", "pine_log"];
const OF_WRAPS: [&str; 8] =
    ["", "leather", "rope", "linen_cloth", "wool_cloth", "silk_cloth", "silver_wire", "sky_wire"];
const OF_METALS: [&str; 8] =
    ["iron_bar", "lead_bar", "copper_bar", "bronze_bar", "brass_bar", "steel_bar", "silver_bar", "gold_bar"];
const OF_SHELLS: [&str; 10] = [
    "steel_bar",
    "iron_bar",
    "bronze_bar",
    "crucible_steel",
    "damask_steel",
    "sky_steel",
    "copper_bar",
    "brass_bar",
    "silver_bar",
    "gold_bar",
];
const OF_CLOTHS: [&str; 4] = ["linen_cloth", "wool_cloth", "silk_cloth", "leather"];
const OF_LINES: [&str; 6] = ["", "leather", "linen_cloth", "iron_strap", "wool_cloth", "silk_cloth"];
/// What a staff calls its spells with.
const OF_STAVES: &str = "casting_salt";

/// The goods for each head, haft, wrap and metal of a fitting, what a staff takes besides, and then for each shell,
/// cloth and lining of armour. An empty name: it takes nothing.
pub fn part_goods() -> [&'static [&'static str]; 8] {
    [&OF_HEADS, &OF_HAFTS, &OF_WRAPS, &OF_METALS, &[OF_STAVES], &OF_SHELLS, &OF_CLOTHS, &OF_LINES]
}

/// The bit of a weapon's byte that says that it is a made one.
pub const FINE: u8 = 0x80;

/// The goods from which a piece of armour is put on, by head, body or limbs and by make. Work clothes are free.
pub fn armour_item(part: usize, make: u8) -> Option<&'static str> {
    // in the order of `PLACES_OF_ARMOUR`
    const ITEMS: [[&str; 3]; 8] = [
        ["padded_cap", "riveted_coif", "plate_helm"],
        ["padded_jack", "riveted_shirt", "plate_breast"],
        ["padded_hose", "riveted_hose", "plate_legs"],
        ["padded_mantle", "riveted_mantle", "plate_pauldrons"],
        ["padded_sleeves", "riveted_sleeves", "plate_bracers"],
        ["padded_gloves", "riveted_mitts", "plate_gauntlets"],
        ["padded_belt", "riveted_skirt", "plate_tassets"],
        ["padded_shoes", "riveted_shoes", "plate_sabatons"],
    ];
    ITEMS.get(part)?.get(usize::from(make).checked_sub(1)?).copied()
}
/// The piece of armour that goods are, if they are one: its place in `PLACES_OF_ARMOUR` and its make.
pub fn armour_of(content: &Content, item: ItemId) -> Option<(usize, u8)> {
    let id = &content.item(item)?.id;
    (0..PLACES_OF_ARMOUR.len())
        .flat_map(|part| (1..4).map(move |make| (part, make)))
        .find(|(p, m)| armour_item(*p, *m) == Some(id))
}

/// What is smithed by hand, in one number: a weapon as `Gear` counts it, or from 16 on armour, 4 for each place of
/// armour and in it the make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Smithed {
    Weapon(u8),
    Armour { part: usize, make: u8 },
}

impl Smithed {
    pub fn from_number(n: u8) -> Option<Self> {
        match n {
            0..=15 => fine_item(n).map(|_| Self::Weapon(n)),
            16..=47 => Some(Self::Armour { part: usize::from(n - 16) / 4, make: n & 3 }).filter(|s| s.item().is_some()),
            _ => None,
        }
    }
    pub fn number(self) -> u8 {
        match self {
            Self::Weapon(n) => n,
            Self::Armour { part, make } => 16 + ((part as u8) << 2) + make,
        }
    }
    /// The goods that it counts as.
    pub fn item(self) -> Option<&'static str> {
        match self {
            Self::Weapon(n) => fine_item(n),
            Self::Armour { part, make } => armour_item(part, make),
        }
    }
    /// Can it have these parts? They are packed as a piece keeps them; of armour see `Plies`.
    pub fn has(self, parts: u32) -> bool {
        match self {
            Self::Weapon(_) => Parts::from_packed(parts).is_some(),
            Self::Armour { make, .. } => Plies::from_packed(make, parts).is_some(),
        }
    }
    /// The goods that it takes, each kind once. `None` when this content doesn't know how.
    pub fn cost(self, content: &Content, parts: u32) -> Option<Vec<(ItemId, u32)>> {
        let (part, make) = match self {
            Self::Weapon(weapon) => return forge_cost(content, weapon, Parts::from_packed(parts)?),
            Self::Armour { part, make } => (part, make),
        };
        self.item().and_then(|item| content.find_item(item))?;
        let place = PLACES_OF_ARMOUR.get(part)?;
        let plies = Plies::from_packed(make, parts)?;
        let line = OF_LINES[usize::from(plies.line)];
        let shell = if make == 1 { OF_CLOTHS[usize::from(plies.shell)] } else { OF_SHELLS[usize::from(plies.shell)] };
        let kind = format!("forge_{}_{place}", MAKES[usize::from(make)]);
        let mut cost = vec![(content.find_item(shell)?, forge_amount(content, &kind)?)];
        if !line.is_empty() {
            let (item, more) = (content.find_item(line)?, forge_amount(content, "forge_lining")?);
            match cost.iter_mut().find(|(i, _)| *i == item) {
                Some((_, n)) => *n += more,
                None => cost.push((item, more)),
            }
        }
        Some(cost)
    }
}

fn forge_amount(content: &Content, id: &str) -> Option<u32> {
    content.balance.get(id).map(|n| (*n).clamp(0, 1000) as u32)
}

/// The hammer blows on a piece.
pub const BLOWS: usize = 5;

/// How well somebody has worked, from 0 to 100. First how hot the piece was when it came out of the fire, in percent of
/// white heat, then for each blow how far off the beat it fell, in steps with 128 for right on it. Bad work gives the piece too.
pub fn good_work(content: &Content, work: [u8; BLOWS + 1]) -> u32 {
    let of = |id: &str, else_: i64| content.balance.get(id).copied().unwrap_or(else_).max(1);
    let [heat, blows @ ..] = work;
    let off = (i64::from(heat) - of("smith_heat_pct", 85)).abs();
    let heat = (100 - (off - of("smith_heat_near_pct", 8)).max(0) * 4).max(0);
    let (near, wide) = (of("smith_beat_near_steps", 4), of("smith_beat_wide_steps", 16));
    let one = |b: u8| 100 - ((i64::from(b) - 128).abs() - near).clamp(0, wide) * 100 / wide;
    let blows = blows.into_iter().map(one).sum::<i64>() / BLOWS as i64;
    ((heat + 3 * blows) / 4) as u32
}

/// The goods that a made weapon counts as. Bare hands are nobody's work.
pub fn fine_item(weapon: u8) -> Option<&'static str> {
    const ITEMS: [&str; 11] = [
        "fine_longsword",
        "fine_axe",
        "fine_mace",
        "fine_dagger",
        "",
        "fine_bow",
        "fine_shield",
        "gale_staff",
        "frost_staff",
        "ember_staff",
        "repeating_crossbow",
    ];
    ITEMS.get(usize::from(weapon)).copied().filter(|item| !item.is_empty())
}
/// The weapon that goods are, if they are one.
pub fn weapon_of(content: &Content, item: ItemId) -> Option<u8> {
    let id = &content.item(item)?.id;
    (0..WEAPONS.len() as u8).find(|w| fine_item(*w) == Some(id))
}

/// More blows than any piece lasts: a piece keeps its number in 9 bits.
const MOST_BLOWS: i64 = 500;

/// The blows that a new piece made of these goods takes or gives. `parts` as `Piece::parts`.
pub fn full_wear(content: &Content, item: ItemId, parts: u32) -> u16 {
    let of = |id: String| content.balance.get(&format!("fight_{id}_wear_pct")).copied().unwrap_or(100);
    // tools, and whatever else has no first parts of its own
    let plain = armour_of(content, item).is_none() && weapon_of(content, item).is_none();
    if let Some(kind) = content.gear.pattern(item).filter(|_| plain) {
        let blows = content.balance.get(&format!("gear_wear_{}", kind.id)).copied().unwrap_or(60);
        return blows.clamp(1, MOST_BLOWS) as u16;
    }
    let (blows, pct, tier) = match armour_of(content, item) {
        Some((_, make)) => {
            let shell = shell_name(make, Plies::from_packed(make, parts).unwrap_or_default());
            let blows = content.balance.get("gear_wear_armour").copied().unwrap_or(30);
            (blows, of(shell), armour_tier(content, make, parts))
        }
        None => {
            let p = Parts::from_packed(parts).unwrap_or_default();
            let blows = content.balance.get("gear_wear_weapon").copied().unwrap_or(60);
            let head = of(format!("head_{}", HEADS[usize::from(p.head)]));
            let (haft, wrap) = (HAFTS[usize::from(p.haft)], WRAPS[usize::from(p.wrap)]);
            let metal = if p.fitting == 0 { 100 } else { of(format!("metal_{}", METALS[usize::from(p.metal)])) };
            let pct = head * of(format!("haft_{haft}")) / 100 * of(format!("wrap_{wrap}")) / 100 * metal / 100;
            (blows, pct, weapon_tier(content, p))
        }
    };
    (blows * pct / 100 * of(format!("tier_{tier}")) / 100).clamp(1, MOST_BLOWS) as u16
}

/// What the shell of armour is called in the balance data.
fn shell_name(make: u8, plies: Plies) -> String {
    let n = usize::from(plies.shell);
    if make == 1 {
        format!("cloth_{}", CLOTHS[n])
    } else {
        format!("shell_{}", SHELLS[n])
    }
}

fn worth(content: &Content, name: &str) -> Worth {
    // content from before materials had a worth
    Worth::read_as(content, name).unwrap_or(Worth { tier: 3, weight: 100 })
}

/// How good a weapon of these parts is, from 1 to 5: the head counts as much as three other parts, and what isn't there
/// counts nothing.
pub fn weapon_tier(content: &Content, p: Parts) -> i64 {
    let tier = |of: &str, name: &str| worth(content, &format!("{of}_{name}")).tier;
    let (mut sum, mut parts) = (3 * tier("head", HEADS[usize::from(p.head)]), 3);
    // the plain haft of oak is good enough for anything
    let haft = (p.haft > 0).then(|| tier("haft", HAFTS[usize::from(p.haft)]));
    let wrap = (p.wrap > 0).then(|| tier("wrap", WRAPS[usize::from(p.wrap)]));
    let metal = (p.fitting > 0).then(|| tier("metal", METALS[usize::from(p.metal)]));
    for tier in [haft, wrap, metal].into_iter().flatten() {
        (sum, parts) = (sum + tier, parts + 1);
    }
    ((2 * sum + parts) / (2 * parts)).clamp(1, 5)
}

/// The same for armour.
pub fn armour_tier(content: &Content, make: u8, plies: u32) -> i64 {
    let plies = Plies::from_packed(make, plies).unwrap_or_default();
    let shell = worth(content, &shell_name(make, plies)).tier;
    let line = worth(content, &format!("line_{}", LINES[usize::from(plies.line)])).tier;
    if plies.line == 0 { shell } else { (6 * shell + 2 * line + 4) / 8 }.clamp(1, 5)
}

/// The same for one that somebody has smithed so well, see `good_work`.
pub fn most_wear(content: &Content, item: ItemId, parts: u32, good: u32) -> u16 {
    let more = i64::from(good.min(100)) * content.balance.get("smith_wear_pct").map_or(0, |n| (*n).clamp(0, 100));
    (i64::from(full_wear(content, item, parts)) * (10_000 + more) / 10_000).clamp(1, MOST_BLOWS) as u16
}

/// The goods that making this weapon by hand of these parts takes, each kind once. `None` when there is no such weapon
/// or this content doesn't know how.
pub fn forge_cost(content: &Content, weapon: u8, parts: Parts) -> Option<Vec<(ItemId, u32)>> {
    fine_item(weapon).and_then(|item| content.find_item(item))?;
    let amount = |id: &str| forge_amount(content, &format!("forge_{id}"));
    let name = WEAPONS[usize::from(weapon)];
    let mut cost: Vec<(ItemId, u32)> = vec![];
    let mut add = |item: &str, amount: u32| {
        let item = content.find_item(item)?;
        match cost.iter_mut().find(|(i, _)| *i == item) {
            _ if amount == 0 => {}
            Some((_, n)) => *n += amount,
            None => cost.push((item, amount)),
        }
        Some(())
    };
    add(OF_HEADS.get(usize::from(parts.head))?, amount(&format!("{name}_head"))?)?;
    add(OF_HAFTS.get(usize::from(parts.haft))?, amount(&format!("grip_{}", GRIPS.get(usize::from(parts.grip))?))?)?;
    if parts.wrap > 0 {
        add(OF_WRAPS.get(usize::from(parts.wrap))?, amount("wrap")?)?;
    }
    if parts.fitting > 0 {
        add(OF_METALS.get(usize::from(parts.metal))?, amount("fitting")?)?;
    }
    if is_stave(weapon) {
        add(OF_STAVES, amount("salt")?)?;
    }
    Some(cost)
}

/// What it takes to mend a piece with `left` blows left: a share of what the goods are made of, in proportion to what
/// is worn off, and no less than one of each. `None` when there is nothing to mend.
pub fn mend_cost(content: &Content, item: ItemId, parts: u32, left: u16) -> Option<Vec<(ItemId, u32)>> {
    let full = u64::from(full_wear(content, item, parts));
    let worn = full.checked_sub(left.into()).filter(|n| *n > 0)?;
    let share = content.balance.get("gear_mend_pct").map_or(50, |n| (*n).clamp(1, 100) as u64);
    let weapon = weapon_of(content, item).map(Smithed::Weapon);
    // what the factory makes is mended with what the factory takes
    let armour = armour_of(content, item).filter(|_| parts != 0);
    let what = weapon.or(armour.map(|(part, make)| Smithed::Armour { part, make }));
    // a tool from parts is mended with what those are of, a plain one like all else from the factory
    let tool = || content.made(item, parts).filter(|_| parts != 0).map(|made| made.cost());
    let whole = what.and_then(|w| w.cost(content, parts)).or_else(tool).or_else(|| {
        let recipe = content.recipes.iter().find(|r| r.outputs.iter().any(|(i, _)| *i == item))?;
        Some(recipe.inputs.clone())
    })?;
    let part = |n: u32| (u64::from(n) * share * worn).div_ceil(100 * full).max(1) as u32;
    Some(whole.into_iter().map(|(i, n)| (i, part(n))).collect())
}
/// A share taken off for every mending, up to so many of them.
fn scars(content: &Content, id: &str, mends: u8) -> u64 {
    let of = |id: &str| content.balance.get(id).copied().unwrap_or(0).max(0) as u64;
    (u64::from(mends).min(of("gear_scar_most")) * of(id)).min(90)
}

/// How whole a piece can still be that was mended so often.
pub fn scarred_full(content: &Content, full: u16, mends: u8) -> u16 {
    ((u64::from(full) * (100 - scars(content, "gear_scar_wear_pct", mends)) / 100) as u16).max(1)
}

/// [`mend_cost`] for a piece with a past: only what is worn off `full`, its scarred whole, is paid for, and whoever has
/// mended it before has it easier.
pub fn scarred_mend_cost(
    content: &Content,
    item: ItemId,
    parts: u32,
    left: u16,
    full: u16,
    mends: u8,
) -> Option<Vec<(ItemId, u32)>> {
    let worn = full.checked_sub(left).filter(|n| *n > 0)?;
    let whole = most_wear(content, item, parts, 0);
    let cost = mend_cost(content, item, parts, whole.saturating_sub(worn))?;
    let pay = 100 - scars(content, "gear_scar_cheaper_pct", mends);
    Some(cost.into_iter().map(|(i, n)| (i, (u64::from(n) * pay).div_ceil(100) as u32)).collect())
}

/// The piece that covers each part of the body: head, body or limbs.
pub const PIECE: [usize; 7] = [0, 1, 1, 2, 2, 2, 2];
/// Where each armour part is worn, as `ff_content::PLACES` counts.
pub const PLACE_OF_ARMOUR: [usize; 8] = [1, 2, 3, 9, 10, 4, 7, 5];
/// Of the three pieces that covered everything once, the one under each place of armour.
pub fn under(piece: usize) -> usize {
    [0, 1, 2, 1, 2, 2, 1, 2][piece.min(7)]
}
/// The places for armour by their names in the balance data, as armour parts are numbered: first head, body and limbs,
/// then the further ones.
pub const PLACES_OF_ARMOUR: [&str; 8] = ["head", "body", "limbs", "shoulders", "arms", "hands", "belt", "feet"];

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rules {
    pub weapons: [Weapon; 11],
    pub bow: Bow,
    pub crossbow: Crossbow,
    /// Those of the staves, from `GALE` on.
    pub spells: [Spell; 3],
    pub casting: Casting,
    pub grab: Grab,
    pub ground: Floor,
    pub hold: Joined,
    pub punch: Punch,
    pub arm: Arm,
    pub duck: Duck,
    pub kick: Kick,
    pub armour: [Make; 4],
    pub places: Places,
    pub lines: [Line; 6],
    pub shells: [Shell; 10],
    pub cloths: [Shell; 4],
    pub strength_pct: Strength,
    /// What made weapons are put together from.
    pub heads: [Head; 14],
    pub grips: [Grip; 4],
    pub hafts: [Stuff; 7],
    pub wraps: [Stuff; 8],
    pub fittings: [Fitting; 4],
    pub metals: [Stuff; 8],
    /// How strong the fitting of each metal does what it does, in percent.
    metal_strength_pct: [i64; 8],
    /// How heavy each head, haft and metal of a fitting is.
    weights: ([i64; 14], [i64; 7], [i64; 8]),
    pub classes: [Class; 3],
    /// Below the first a weapon is a light one, from the second on a heavy one.
    class_from: [i64; 2],
    /// No parts make a weapon do more harm than this, in percent.
    harm_most_pct: i64,
    crush_most_pct: i64,
    /// Only bare hands are free: every other weapon has to be made.
    pub weapons_are_made: bool,
    pub limits: Limits,
    pub arms: Arms,
    pub contact: Touch,
    pub stamina: Stamina,
    pub strike: Strike,
    pub guard: Guard,
    pub mv: Move,
    pub net: Net,
    pub breath: Breath,
    pub wall: Walls,
    pub life: i64,
    /// What each part can take before it is worn out. Nobody dies from a worn part.
    pub health: [i64; 7],
    /// Damage to a part, in percent of the weapon's.
    pub part_pct: [i64; 7],
    /// Yaw and pitch of the guarding blade, for every 30 degrees of the clock.
    pub poses: [[i64; 2]; 12],
}

impl Rules {
    /// What has to hold between the numbers, whatever values the balance data gives them.
    fn sound(&self) -> Result<(), String> {
        // or a guard raised after the blow could still count
        if self.net.jitter_steps >= self.guard.up {
            return Err("fight_net_jitter_steps must be less than fight_guard_up".into());
        }
        // or a fighter could turn the blade to where no message can describe it
        if self.limits.yaw > 180 || self.limits.pitch_low < -180 || self.limits.pitch_high > 180 {
            return Err("fight_limits must stay within half a turn".into());
        }
        let open = self.strike.open_pct.max(100);
        for (w, name) in self.weapons.iter().zip(WEAPONS) {
            for (make, shells) in self.armour.iter().zip([&[][..], &self.cloths, &self.shells, &self.shells]) {
                for part in self.part_pct {
                    for stab in [false, true] {
                        // a lining only takes away from it, but soft metal lets more through
                        let of = |s: &Shell| s.lets(w, stab);
                        let worst = shells.iter().map(of).max().unwrap_or(100);
                        let taken =
                            make.lets(w, stab) * worst / 100 * if stab { self.strike.stab_pct } else { 100 } / 100;
                        // no blow takes more than 45 of 100, whoever wears whatever
                        if w.full_damage * part * taken / 100 * open / 10_000 * 100 > 45 * self.life {
                            return Err(format!("fight_{name}: one blow takes more than 45 percent of a life"));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    pub fn new(content: &Content) -> Result<Self, String> {
        if !content.balance.contains_key("fight_grab_footing_steps") {
            return Self::new(&before_gear(content));
        }
        let mut rules = Self {
            weapons: Default::default(),
            armour: Default::default(),
            // content from before there were further places has nothing to put on them
            places: match content.balance.contains_key("fight_place_shoulders_pct") {
                true => Places::read(content)?,
                false => Places::default(),
            },
            lines: Default::default(),
            shells: Default::default(),
            cloths: Default::default(),
            strength_pct: Strength::read(content)?,
            heads: Default::default(),
            grips: Default::default(),
            hafts: Default::default(),
            wraps: Default::default(),
            fittings: Default::default(),
            metals: Default::default(),
            metal_strength_pct: METALS
                .map(|name| number(content, &format!("metal_{name}_strength_pct")).unwrap_or(100)),
            weights: (
                HEADS.map(|name| worth(content, &format!("head_{name}")).weight),
                HAFTS.map(|name| worth(content, &format!("haft_{name}")).weight),
                METALS.map(|name| worth(content, &format!("metal_{name}")).weight),
            ),
            classes: Default::default(),
            class_from: [
                number(content, "class_light_below").unwrap_or(0),
                number(content, "class_heavy_from").unwrap_or(NEVER),
            ],
            harm_most_pct: number(content, "harm_most_pct").unwrap_or(112),
            crush_most_pct: number(content, "crush_most_pct").unwrap_or(1000),
            weapons_are_made: number(content, "weapons_are_made").unwrap_or(0) != 0,
            limits: Limits::read(content)?,
            arms: Arms::read(content)?,
            contact: Touch::read(content)?,
            stamina: Stamina::read(content)?,
            strike: Strike::read(content)?,
            bow: Bow::read(content)?,
            crossbow: Crossbow::read(content),
            spells: Default::default(),
            casting: Casting::read(content)?,
            grab: Grab::read(content)?,
            // the content of saves from before has none of this: nobody is knocked down there
            ground: if content.balance.contains_key("fight_ground_lie_steps") {
                Floor::read(content)?
            } else {
                Floor::default()
            },
            hold: if content.balance.contains_key("fight_hold_most_steps") {
                Joined::read(content)?
            } else {
                Joined::default()
            },
            punch: if content.balance.contains_key("fight_punch_heavy_steps") {
                Punch::read(content)?
            } else {
                Punch::default()
            },
            arm: if content.balance.contains_key("fight_arm_elbow_mm") { Arm::read(content)? } else { Arm::default() },
            duck: if content.balance.contains_key("fight_duck_steps") { Duck::read(content)? } else { Duck::default() },
            kick: if content.balance.contains_key("fight_kick_wind_steps") {
                Kick::read(content)?
            } else {
                Kick::default()
            },
            guard: Guard::read(content)?,
            mv: Move::read(content)?,
            net: Net::read(content)?,
            breath: Breath::read(content)?,
            wall: Walls::read(content)?,
            life: number(content, "life")?,
            health: [0; 7],
            part_pct: [0; 7],
            poses: [[0; 2]; 12],
        };
        for (w, name) in rules.weapons.iter_mut().zip(WEAPONS) {
            // content from before there was a crossbow has no numbers for it: it is a sword there
            let known = content.balance.contains_key(&format!("fight_{name}_length"));
            *w = Weapon::read_as(content, if known || name != "crossbow" { name } else { "weapon" })?;
        }
        for (h, name) in rules.heads.iter_mut().zip(HEADS) {
            *h = Head::read_as(content, &format!("head_{name}")).unwrap_or(Head {
                // content from before weapons had parts only knows fine ones, or not even these
                damage_pct: number(content, "fine_damage_pct").unwrap_or(100),
                pace_pct: 100,
                cost_pct: 100,
                crush_pct: 100,
                wear_pct: 100,
            });
        }
        for (g, name) in rules.grips.iter_mut().zip(GRIPS) {
            let none = Grip { length_pct: 100, pace_pct: 100, cost_pct: 100, inertia_pct: 100, step_pct: 100 };
            *g = Grip::read_as(content, &format!("grip_{name}")).unwrap_or(none);
        }
        for (f, name) in rules.fittings.iter_mut().zip(FITTINGS) {
            *f = Fitting::read_as(content, &format!("fitting_{name}")).unwrap_or(Fitting {
                beat_steps: 0,
                crush_pct: 100,
                shake_steps: 0,
                cover_pct: 100,
                cost_pct: 100,
                reload_pct: 100,
                long_pct: 100,
                tire_pct: 100,
            });
        }
        // content from before every part could be of many materials has none of these
        let none = Stuff { pace_pct: 100, cost_pct: 100, crush_pct: 100, cover_pct: 100, wear_pct: 100 };
        let stuff = |of: &str, name: &str| Stuff::read_as(content, &format!("{of}_{name}")).unwrap_or(none.clone());
        rules.hafts = HAFTS.map(|name| stuff("haft", name));
        rules.wraps = WRAPS.map(|name| stuff("wrap", name));
        rules.metals = METALS.map(|name| stuff("metal", name));
        let none = Shell { cut_pct: 100, blunt_pct: 100, stab_pct: 100, weight_pct: 0, wear_pct: 100 };
        let shell = |of: &str, name: &str| Shell::read_as(content, &format!("{of}_{name}")).unwrap_or(none.clone());
        rules.shells = SHELLS.map(|name| shell("shell", name));
        rules.cloths = CLOTHS.map(|name| shell("cloth", name));
        rules.classes = CLASSES.map(|name| {
            Class::read_as(content, &format!("class_{name}")).unwrap_or(Class {
                damage_pct: 100,
                length_pct: 100,
                pace_pct: 100,
                cost_pct: 100,
                crush_pct: 100,
                step_pct: 100,
            })
        });
        for (s, name) in rules.spells.iter_mut().zip(&WEAPONS[usize::from(GALE)..]) {
            *s = Spell::read_as(content, name)?;
        }
        for (m, name) in rules.armour.iter_mut().zip(MAKES) {
            *m = Make::read_as(content, &format!("armour_{name}"))?;
        }
        for (l, name) in rules.lines.iter_mut().zip(LINES) {
            // content from before armour was lined
            let none = Line { cut_pct: 100, blunt_pct: 100, stab_pct: 100, weight_pct: 0 };
            *l = Line::read_as(content, &format!("line_{name}")).unwrap_or(none);
        }
        for (i, part) in PARTS_OF_BODY.iter().enumerate() {
            rules.health[i] = number(content, &format!("health_{part}"))?;
            rules.part_pct[i] = number(content, &format!("part_pct_{part}"))?;
        }
        for (i, pose) in rules.poses.iter_mut().enumerate() {
            *pose = [
                number(content, &format!("pose_{}_yaw", i * 30))?,
                number(content, &format!("pose_{}_pitch", i * 30))?,
            ];
        }
        rules.sound()?;
        Ok(rules)
    }
}

/// What all the parts of a weapon change together: harm, length, pace, breath and so on, in percent.
struct Made<'a> {
    head: &'a Head,
    grip: &'a Grip,
    fitting: &'a Fitting,
    /// Haft, wrap and the metal of the fitting.
    stuff: [&'a Stuff; 3],
    class: &'a Class,
    /// How strongly the fitting does what it does, in percent.
    strength: i64,
}

impl Made<'_> {
    fn of(&self, n: i64, stuff: fn(&Stuff) -> i64, rest: [i64; 3]) -> i64 {
        // rounded once, at the end
        let all = self.stuff.into_iter().map(stuff).chain(rest);
        all.fold(n * 1000, |n, pct| n * pct / 100) / 1000
    }
    /// What the fitting changes, as strong as its metal makes it.
    fn fit(&self, pct: i64) -> i64 {
        100 + (pct - 100) * self.strength / 100
    }
    fn pace(&self, n: i64) -> i64 {
        self.of(n, |s| s.pace_pct, [self.head.pace_pct, self.grip.pace_pct, self.class.pace_pct])
    }
    fn cost(&self, n: i64) -> i64 {
        let n = n * self.fit(self.fitting.cost_pct) / 100;
        self.of(n, |s| s.cost_pct, [self.head.cost_pct, self.grip.cost_pct, self.class.cost_pct])
    }
    fn length(&self, n: i64) -> i64 {
        n * self.grip.length_pct * self.class.length_pct / 10_000
    }
}

impl Rules {
    /// Which of `CLASSES` a weapon of these parts is.
    pub fn class(&self, p: Parts) -> usize {
        let (heads, hafts, metals) = &self.weights;
        let pick = |list: &[i64], n: u8| list.get(usize::from(n)).copied().unwrap_or(100);
        let long = self.grips.get(usize::from(p.grip)).map_or(100, |g| g.length_pct);
        // a long shaft weighs much more than it reaches further
        let haft = pick(hafts, p.haft) * (100 + (long - 100) * 4).max(0) / 100;
        let fitted = if p.fitting > 0 { 15 * pick(metals, p.metal) } else { 0 };
        let all = (60 * pick(heads, p.head) + 25 * haft + fitted) / 100;
        usize::from(all >= self.class_from[0]) + usize::from(all >= self.class_from[1])
    }
    /// What the parts of the weapon in this hand change. `None` for a plain one.
    fn made(&self, f: &Fighter) -> Option<Made<'_>> {
        let p = f.gear.fine.then_some(f.gear.parts)?;
        Some(Made {
            head: self.heads.get(usize::from(p.head))?,
            grip: self.grips.get(usize::from(p.grip))?,
            fitting: self.fittings.get(usize::from(p.fitting))?,
            stuff: [
                self.hafts.get(usize::from(p.haft))?,
                self.wraps.get(usize::from(p.wrap))?,
                self.metals.get(usize::from(p.metal))?,
            ],
            class: &self.classes[self.class(p)],
            strength: self.metal_strength_pct[usize::from(p.metal) % METALS.len()],
        })
    }
    fn made_of(&self, plain: &Weapon, m: &Made) -> Weapon {
        let mut w = plain.clone();
        w.length = m.length(w.length);
        w.inertia = w.inertia * m.grip.inertia_pct / 100;
        w.step_pct = w.step_pct * m.grip.step_pct * m.class.step_pct / 10_000;
        w.pace_pct = m.pace(w.pace_pct);
        w.cost_pct = m.cost(w.cost_pct);
        w.crush_pct = m
            .of(w.crush_pct, |s| s.crush_pct, [m.head.crush_pct, m.fit(m.fitting.crush_pct), m.class.crush_pct])
            .min(self.crush_most_pct);
        w.cover_pct = m.of(w.cover_pct, |s| s.cover_pct, [m.fit(m.fitting.cover_pct), 100, 100]);
        w.beat_steps += (m.fitting.beat_steps * m.strength + 50) / 100;
        w.shake_steps += (m.fitting.shake_steps * m.strength + 50) / 100;
        w
    }
    /// The harm of a blow with it, in percent of the plain weapon's.
    pub(crate) fn harm_pct(&self, f: &Fighter) -> i64 {
        let made = self.made(f).map_or(100, |m| m.head.damage_pct * m.class.damage_pct / 100);
        f.gear.tuned.on(Stat::Harm, made).min(self.harm_most_pct)
    }
}

/// Longer than anybody holds anything.
const NEVER: i64 = 1_000_000;

/// Old saves carry the content of their day, from before there were these weapons and armour: whatever it lacks is
/// filled in so that every new weapon is the sword and no armour changes anything.
fn before_gear(content: &Content) -> Content {
    let mut content = content.clone();
    let content_beat = content.balance.get("fight_guard_beat").copied().unwrap_or(6);
    let mut put = |id: String, value| {
        content.balance.entry(id).or_insert(value);
    };
    put("fight_weapon_blunt".into(), 0);
    put("fight_weapon_pace_pct".into(), 100);
    put("fight_weapon_step_pct".into(), 100);
    // from before every weapon had its own way of fighting
    let beat = content_beat;
    for (field, value) in [("crush", 100), ("cover", 100), ("back", 100), ("cost", 100)] {
        put(format!("fight_weapon_{field}_pct"), value);
    }
    for (field, value) in [("beat", beat), ("flow", 0), ("shake", 0)] {
        put(format!("fight_weapon_{field}_steps"), value);
    }
    for field in ["harm_pct", "throw_steps", "push_mm_s", "footing_steps"] {
        put(format!("fight_grab_{field}"), 0);
    }
    for (field, value) in [("deep_steps", NEVER), ("deep_radius_pct", 100), ("deep_salt_pct", 100), ("tire_per_s", 0)] {
        put(format!("fight_spell_{field}"), value);
    }
    put("fight_spell_stirs".into(), 0);
    let held = [("quick_steps", NEVER), ("quick_pct", 100), ("quick_reload_steps", 90), ("steady_steps", NEVER)];
    for (field, value) in held.into_iter().chain([("steady_pct", 100), ("tire_per_s", 0)]) {
        put(format!("fight_bow_{field}"), value);
    }
    for make in MAKES {
        for (field, value) in [("cut", 100), ("blunt", 100), ("stab", 100), ("weight", 0)] {
            put(format!("fight_armour_{make}_{field}_pct"), value);
        }
    }
    let bow = [("draw_steps", 45), ("reload_steps", 90), ("speed_mm_s", 32_000), ("drop_mm_s2", 9810)];
    for (field, value) in bow.into_iter().chain([("life_steps", 180), ("cost", 12)]) {
        put(format!("fight_bow_{field}"), value);
    }
    put("fight_spell_range_mm".into(), 16_000);
    put("fight_spell_reload_steps".into(), 120);
    for name in &WEAPONS[usize::from(GALE)..] {
        let spell = [("cast_steps", 90), ("warn_steps", 60), ("radius_mm", 2000), ("push_mm_s", 0)];
        for (field, value) in spell.into_iter().chain([("chill_steps", 0), ("cost", 25), ("salt", 0)]) {
            put(format!("fight_{name}_{field}"), value);
        }
    }
    let sword: Vec<_> = content
        .balance
        .iter()
        .filter_map(|(id, v)| Some((id.strip_prefix("fight_weapon_")?.to_string(), *v)))
        .collect();
    for weapon in &WEAPONS[1..] {
        for (field, value) in &sword {
            content.balance.entry(format!("fight_{weapon}_{field}")).or_insert(*value);
        }
    }
    content
}

/// Steps to make a weapon ready, from when on it can be let go before that, and how long it is held ready for more;
/// the steps until the next can be begun, breath of a shot, and breath a second of holding it ready.
#[derive(Clone, Copy)]
pub(crate) struct Ready {
    pub make: i64,
    pub quick: i64,
    pub long: i64,
    pub reload: i64,
    pub quick_reload: i64,
    pub cost: i64,
    pub tire: i64,
}

impl Make {
    /// How much gets through of a blow with this weapon, in percent.
    fn lets(&self, w: &Weapon, stab: bool) -> i64 {
        match (w.blunt > 0, stab) {
            (true, _) => self.blunt_pct,
            (_, true) => self.stab_pct,
            _ => self.cut_pct,
        }
    }
}

impl Shell {
    /// The same, in percent of what gets through where it is as the factory makes it.
    fn lets(&self, w: &Weapon, stab: bool) -> i64 {
        match (w.blunt > 0, stab) {
            (true, _) => self.blunt_pct,
            (_, true) => self.stab_pct,
            _ => self.cut_pct,
        }
    }
}

impl Rules {
    /// The spell of the staff in this hand, if it is one.
    pub fn spell(&self, f: &Fighter) -> Option<&Spell> {
        self.spells.get(usize::from(f.gear.weapon.checked_sub(GALE)?))
    }
    /// How a weapon is made ready that is held and let go, a bow or a staff.
    pub(crate) fn readies(&self, f: &Fighter) -> Option<Ready> {
        let t = &f.gear.tuned;
        let mut ready = self.made_ready(f)?;
        (ready.make, ready.quick) = (t.on(Stat::Draw, ready.make), t.on(Stat::Draw, ready.quick));
        (ready.reload, ready.quick_reload) = (t.on(Stat::Reload, ready.reload), t.on(Stat::Reload, ready.quick_reload));
        ready.cost = t.on(Stat::Breath, ready.cost);
        Some(ready)
    }
    fn made_ready(&self, f: &Fighter) -> Option<Ready> {
        let plain = self.plain_ready(f)?;
        let Some(m) = self.made(f) else { return Some(plain) };
        Some(Ready {
            make: m.pace(plain.make),
            quick: m.pace(plain.quick),
            long: plain.long * m.fit(m.fitting.long_pct) / 100,
            reload: plain.reload * m.fit(m.fitting.reload_pct) / 100,
            quick_reload: plain.quick_reload * m.fit(m.fitting.reload_pct) / 100,
            cost: m.cost(plain.cost),
            tire: plain.tire * m.fit(m.fitting.tire_pct) / 100,
        })
    }
    /// The breath of the next strike, shot or spell, in thousandths of a point.
    pub fn next_cost(&self, f: &Fighter) -> i64 {
        self.readies(f).map_or_else(|| self.strike_cost(f), |ready| ready.cost * 1000)
    }
    fn plain_ready(&self, f: &Fighter) -> Option<Ready> {
        if f.gear.weapon == CROSSBOW {
            return self.crossbow_ready(f);
        }
        if let Some(s) = self.spell(f) {
            let c = &self.casting;
            return Some(Ready {
                make: s.cast_steps,
                quick: s.cast_steps,
                long: c.deep_steps,
                reload: c.reload_steps,
                quick_reload: c.reload_steps,
                cost: s.cost,
                tire: c.tire_per_s,
            });
        }
        let b = &self.bow;
        (f.gear.weapon == BOW).then_some(Ready {
            make: b.draw_steps,
            quick: b.quick_steps.min(b.draw_steps),
            long: b.steady_steps,
            reload: b.reload_steps,
            quick_reload: b.quick_reload_steps,
            cost: b.cost,
            tire: b.tire_per_s,
        })
    }
    /// Is this one making a bow or a staff ready, or holding it so?
    pub fn holds_ready(&self, f: &Fighter) -> bool {
        !f.bare && f.phase == WIND && self.readies(f).is_some()
    }
    /// For a weapon that is held ready: the steps after which it can be let go, and after which it gives the most.
    pub fn holds(&self, f: &Fighter) -> Option<(i64, i64)> {
        self.readies(f).map(|ready| (ready.quick, ready.make + ready.long))
    }
    /// How fast an arrow leaves the bow of somebody who has just let go, in mm a second.
    pub fn arrow_speed(&self, f: &Fighter) -> i64 {
        let pct = match f.spent {
            LOOSED_QUICK => self.bow.quick_pct,
            LOOSED_LONG => self.bow.steady_pct,
            _ => 100,
        };
        let long = self.made(f).map_or(100, |m| m.length(100));
        let bolt = if f.gear.weapon == CROSSBOW { self.crossbow.speed_pct } else { 100 };
        self.bow.speed_mm_s * pct / 100 * long / 100 * bolt / 100
    }
    /// A grab: no guard stops it.
    pub(crate) fn grabs(&self, f: &Fighter, stab: bool) -> bool {
        stab && f.gear.weapon == FISTS && self.grab.throw_steps > 0
    }
    /// The breath of a strike, in thousandths of a point.
    pub fn strike_cost(&self, f: &Fighter) -> i64 {
        self.strike.cost * 10 * self.weapon(f).cost_pct
    }
    /// The spell of a cast: `spell` counts the staves, and once more the deep ones, which burst wider for more salt.
    pub fn cast(&self, spell: u8) -> Option<Spell> {
        let n = self.spells.len();
        let mut s = self.spells.get(usize::from(spell) % n).filter(|_| usize::from(spell) < 2 * n)?.clone();
        if usize::from(spell) >= n {
            s.radius_mm = s.radius_mm * self.casting.deep_radius_pct / 100;
            s.salt = (s.salt * self.casting.deep_salt_pct).div_euclid(100);
        }
        Some(s)
    }
    pub fn weapon(&self, f: &Fighter) -> Cow<'_, Weapon> {
        let plain = &self.weapons[usize::from(f.gear.weapon).min(self.weapons.len() - 1)];
        // what the factory makes of steel differs from a plain one, but mostly only in its harm
        let made = self.made(f).map_or(Cow::Borrowed(plain), |m| Cow::Owned(self.made_of(plain, &m)));
        if f.gear.tuned.is_plain() {
            return made;
        }
        let (mut w, t) = (made.into_owned(), f.gear.tuned);
        w.length = t.on(Stat::Length, w.length);
        w.pace_pct = t.on(Stat::Pace, w.pace_pct);
        w.inertia = t.on(Stat::Inertia, w.inertia).max(1);
        w.step_pct = t.on(Stat::Step, w.step_pct);
        w.cost_pct = t.on(Stat::Breath, w.cost_pct);
        w.crush_pct = t.on(Stat::Crush, w.crush_pct).min(self.crush_most_pct.max(w.crush_pct));
        w.cover_pct = t.on(Stat::Cover, w.cover_pct);
        w.back_pct = t.on(Stat::Back, w.back_pct);
        Cow::Owned(w)
    }
    fn make(&self, f: &Fighter, piece: usize) -> &Make {
        &self.armour[usize::from(make_of(f.gear.worn(piece)))]
    }
    /// Its lining, and what it is of.
    fn plies(&self, f: &Fighter, piece: usize) -> (&Line, &Shell) {
        let worn = f.gear.worn(piece);
        let plies = Plies::from_packed(make_of(worn), plies_of(worn)).unwrap_or_default();
        let shell = usize::from(plies.shell);
        let shell = if make_of(worn) > 1 { &self.shells[shell] } else { &self.cloths[shell] };
        (&self.lines[usize::from(plies.line)], shell)
    }
    /// The armour parts over a part of the body: the one that covers it, and one that covers so much percent of it in
    /// its stead. Arms of their own go before what covers the limbs.
    pub fn layers(&self, gear: &Gear, part: usize) -> (usize, Option<(usize, i64)>) {
        let p = &self.places;
        let (main, extra, share) = match part {
            0 => return (0, None),
            1 => (1, 3, p.shoulders_pct),
            2 => (1, 6, p.belt_pct),
            3 | 4 if gear.worn(4) != 0 => (4, 5, p.hands_pct),
            3 | 4 => (2, 5, p.hands_pct),
            _ => (2, 7, p.feet_pct),
        };
        (main, (gear.worn(extra) != 0).then_some((extra, share.clamp(0, 100))))
    }
    /// How much of a blow of `by` gets through to this part of `struck`, in percent.
    pub(crate) fn lets(&self, by: &Fighter, struck: &Fighter, part: usize) -> i64 {
        let weapon = &self.weapons[usize::from(by.gear.weapon).min(self.weapons.len() - 1)];
        let (main, extra) = self.layers(&struck.gear, part);
        let under = self.keeps_out(struck, main, weapon, by.stab);
        let Some((piece, share)) = extra else { return under };
        (under * (100 - share) + self.keeps_out(struck, piece, weapon, by.stab) * share) / 100
    }
    fn keeps_out(&self, struck: &Fighter, piece: usize, weapon: &Weapon, stab: bool) -> i64 {
        let (line, shell) = self.plies(struck, piece);
        let (line, stat) = match (weapon.blunt > 0, stab) {
            (true, _) => (line.blunt_pct, Stat::Blunt),
            (_, true) => (line.stab_pct, Stat::Stab),
            _ => (line.cut_pct, Stat::Cut),
        };
        let plain = self.make(struck, piece).lets(weapon, stab) * line * shell.lets(weapon, stab) / 10_000;
        // no armour lets more through than none
        (plain * (100 + struck.gear.tuned.of_piece(piece, stat)) / 100).min(plain.max(100))
    }
    /// What is left of speed and breath under the weight of the armour, in percent.
    pub(crate) fn weapon_is_fists(&self, f: &Fighter) -> bool {
        f.gear.weapon == FISTS
    }
    pub(crate) fn light(&self, f: &Fighter) -> i64 {
        // The head weighs as it is. Chest and belly are each half of what is on the body, arms and legs of what is on
        // the limbs, and a further piece weighs on the share that it covers.
        let mut sum = self.weighs(f, 0) * 200;
        for part in [1, 2, 3, 5] {
            let (main, extra) = self.layers(&f.gear, part);
            let under = self.weighs(f, main);
            sum += match extra {
                Some((piece, share)) => under * (100 - share) + self.weighs(f, piece) * share,
                None => under * 100,
            };
        }
        // whatever is hung onto somebody, they can still move
        (100 - sum / 200).max(35)
    }
    /// How much of a piece's weight counts, in halves of a percent: a further one weighs on what it covers.
    fn share_of_weight(&self, piece: usize) -> i64 {
        let p = &self.places;
        match piece {
            3 => p.shoulders_pct,
            5 => p.hands_pct,
            6 => p.belt_pct,
            7 => p.feet_pct,
            4 => 100,
            _ => 200,
        }
    }
    fn weighs(&self, f: &Fighter, piece: usize) -> i64 {
        let (line, shell) = self.plies(f, piece);
        // the lightest metal still weighs nothing less than nothing
        let tuned = f.gear.tuned.of_piece(piece, Stat::Weight);
        (self.make(f, piece).weight_pct + line.weight_pct + shell.weight_pct + tuned).max(0)
    }
}

/// What a weapon or a piece of armour of certain parts is like, for whoever looks at it before making it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// A place in `CLASSES`: its weight, which says what it is called.
    pub class: usize,
    /// From 1 to 5.
    pub tier: i64,
    /// Its numbers by name, in the units of the balance data. Only those that it has.
    pub facts: Vec<(&'static str, i64)>,
}

impl Rules {
    /// The numbers of a weapon, or of armour with what it lets through. `None` for what can't be.
    pub fn shown(&self, content: &Content, what: Smithed, parts: u32) -> Option<Shown> {
        if !what.has(parts) {
            return None;
        }
        let lasts = |item: &str| content.find_item(item).map(|item| ("lasts", full_wear(content, item, parts).into()));
        match what {
            Smithed::Weapon(weapon) => {
                let parts = Parts::from_packed(parts)?;
                let mut shown = self.shown_weapon(Gear { weapon, fine: true, parts, ..Gear::default() });
                shown.tier = weapon_tier(content, parts);
                shown.facts.extend(fine_item(weapon).and_then(lasts));
                Some(shown)
            }
            Smithed::Armour { part, make } => {
                let mut f = Fighter::new(self, 0);
                match f.gear.armour.get_mut(part) {
                    Some(piece) => *piece = worn_as(make, parts),
                    None => {
                        f.gear.tuned = f.gear.tuned.with_extra(part, worn_as(make, parts), &[0; ff_content::STAT_COUNT])
                    }
                }
                let [sword, mace] = [0, 2].map(|w: usize| &self.weapons[w]);
                let mut facts = vec![
                    ("cut", 100 - self.keeps_out(&f, part, sword, false)),
                    ("stab", 100 - self.keeps_out(&f, part, sword, true)),
                    ("blunt", 100 - self.keeps_out(&f, part, mace, false)),
                    ("slows", (self.weighs(&f, part) * self.share_of_weight(part) + 100) / 200),
                ];
                facts.extend(armour_item(part, make).and_then(lasts));
                let weight = worth(content, &shell_name(make, Plies::from_packed(make, parts)?)).weight;
                let class = usize::from(weight >= 85) + usize::from(weight >= 115);
                Some(Shown { class, tier: armour_tier(content, make, parts), facts })
            }
        }
    }

    /// The same for a weapon in the hand, also for a plain one and for bare hands, but without its tier.
    pub fn shown_weapon(&self, gear: Gear) -> Shown {
        let mut f = Fighter::new(self, 0);
        f.gear = gear;
        let w = self.weapon(&f);
        let harm = w.full_damage * self.harm_pct(&f) / 100;
        let mut facts = vec![("walking", w.step_pct)];
        match (self.spell(&f), self.readies(&f)) {
            (Some(spell), Some(r)) => {
                let wide = 2 * spell.radius_mm;
                facts.extend([("call", r.make), ("wide", wide), ("breath", r.cost), ("salt", spell.salt)]);
                facts.extend([("again", r.reload), ("steady", r.long), ("holding", r.tire)]);
            }
            (_, Some(r)) => {
                facts.extend([("damage", harm), ("draw", r.make), ("again", r.reload), ("breath", r.cost)]);
                facts.extend([("arrow", self.arrow_speed(&f)), ("steady", r.long), ("holding", r.tire)]);
            }
            _ => facts.extend([
                ("damage", harm),
                ("reach", w.length),
                // a pace of 80 says that a blow takes 80 percent of the usual time
                ("fast", 10_000 / w.pace_pct.max(1)),
                ("tires", w.cost_pct),
                ("back", w.back_pct),
                ("crush", w.crush_pct),
                ("cover", w.cover_pct),
            ]),
        }
        Shown { class: if gear.fine { self.class(gear.parts) } else { 1 }, tier: 0, facts }
    }
}
