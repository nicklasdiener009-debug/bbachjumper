use crate::blood::Traits;
use crate::gait::{per_step, Limits};
use ff_base::STEPS_PER_SECOND;
use ff_content::{Content, TransportId, TransportKind};

/// Parts of a point of health: as many as there are steps in a minute, so that healing by
/// whole points a minute is exact.
pub const POINT: u32 = 60 * STEPS_PER_SECOND as u32;

/// The numbers of one kind.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Kind {
    pub limits: Limits,
    /// In parts of a point (`POINT`).
    pub health: u32,
    pub heals_per_step: u32,
    pub down_steps: u32,
    pub safe_fall_mm_per_s: u32,
    pub fall_points_per_m_per_s: u32,
}

impl Kind {
    pub(crate) fn with(self, traits: Traits) -> Self {
        let health = u64::from(self.health) * u64::from(traits.hardy) / 100;
        Self { limits: self.limits.paced(traits.pace), health: health.min(u64::from(u32::MAX)) as u32, ..self }
    }
}

/// All numbers from the content's balance.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rules {
    /// Steps of `Pos` in one millimetre of the land.
    pub(crate) scale: i32,
    /// Horses and hand carts together.
    pub(crate) each_team: usize,
    /// From getting off to getting on again. At least 1.
    pub(crate) again_steps: u32,
    horse: Kind,
    cart: Kind,
    skiff: Kind,
    hound: Kind,
    /// `None` in contents from before there were wagons.
    wagon: Option<Kind>,
    airship: Option<Kind>,
}

impl Rules {
    /// For land of this scale. Names the first number that is missing or impossible.
    pub fn new(content: &Content, scale: i32) -> Result<Self, String> {
        let number = |id: &str, most: u32| {
            let value = content.balance.get(id).ok_or(format!("balance: {id} is missing"))?;
            u32::try_from(*value).ok().filter(|v| *v <= most).ok_or(format!("balance: {id} is out of range"))
        };
        // A number that contents from before horses swam don't have.
        let newer = |id: &str, most: u32, before: u32| match content.balance.get(id) {
            Some(_) => number(id, most),
            None => Ok(before),
        };
        let limits = |who: &str| {
            let get = |what: &str, most| number(&format!("{who}_{what}"), most);
            Ok::<_, String>(Limits {
                scale: 1,
                spurred: who == "horse",
                fastest: 0,
                afloat: 0,
                draught: i32::MAX,
                easy_pct: get("easy_pct", 100)?,
                back: per_step(get("back_mm_per_s", 5000)?),
                gain: per_step(get("gain_mm_per_s2", 100_000)?) / STEPS_PER_SECOND as i32,
                brake: per_step(get("brake_mm_per_s2", 100_000)?) / STEPS_PER_SECOND as i32,
                turn_slow: turn(get("turn_slow_deg_per_s", 720)?),
                turn_fast: turn(get("turn_fast_deg_per_s", 720)?),
                climb: 0,
                sink: 0,
                ceiling: 0,
            })
        };
        let without_health = |limits| Kind {
            limits,
            health: 0,
            heals_per_step: 0,
            down_steps: 0,
            safe_fall_mm_per_s: 0,
            fall_points_per_m_per_s: 0,
        };
        let mut horse = limits("horse")?;
        horse.afloat = per_step(newer("horse_swim_mm_per_s", 10_000, 3000)?);
        horse.draught = newer("horse_draught_mm", 2000, 1500)? as i32;
        let skiff = Limits {
            scale: 1,
            spurred: false,
            // On land it is only pushed.
            fastest: per_step(newer("skiff_push_mm_per_s", 3000, 800)?),
            afloat: 0,
            draught: newer("skiff_draught_mm", 1000, 250)? as i32,
            easy_pct: newer("skiff_easy_pct", 100, 70)?,
            back: per_step(newer("skiff_back_mm_per_s", 5000, 1500)?),
            gain: per_step(newer("skiff_gain_mm_per_s2", 100_000, 2500)?) / STEPS_PER_SECOND as i32,
            brake: per_step(newer("skiff_brake_mm_per_s2", 100_000, 2500)?) / STEPS_PER_SECOND as i32,
            turn_slow: turn(newer("skiff_turn_slow_deg_per_s", 720, 90)?),
            turn_fast: turn(newer("skiff_turn_fast_deg_per_s", 720, 45)?),
            climb: 0,
            sink: 0,
            ceiling: 0,
        };
        let steps = STEPS_PER_SECOND as u32;
        let wagon = match content.balance.get("steam_wagon_health") {
            None => None,
            Some(_) => Some(Kind {
                limits: limits("steam_wagon")?,
                health: number("steam_wagon_health", 10_000)? * POINT,
                heals_per_step: number("steam_wagon_heals_per_minute", 60_000)?,
                down_steps: number("steam_wagon_down_seconds", 3600)? * steps,
                safe_fall_mm_per_s: number("steam_wagon_safe_fall_mm_per_s", 50_000)?,
                fall_points_per_m_per_s: number("steam_wagon_fall_points", 1000)?,
            }),
        };
        let airship = match content.balance.get("airship_health") {
            None => None,
            Some(_) => Some(Kind {
                limits: Limits {
                    climb: per_step(number("airship_climb_mm_per_s", 10_000)?),
                    sink: per_step(number("airship_sink_mm_per_s", 10_000)?.max(1)),
                    ceiling: number("airship_ceiling_mm", 200_000)? as i32,
                    // It settles on water as a boat does.
                    draught: 300,
                    ..limits("airship")?
                },
                health: number("airship_health", 10_000)? * POINT,
                heals_per_step: number("airship_heals_per_minute", 60_000)?,
                down_steps: number("airship_down_seconds", 3600)? * steps,
                safe_fall_mm_per_s: 0,
                fall_points_per_m_per_s: 0,
            }),
        };
        let hound = Limits {
            scale: 1,
            spurred: false,
            fastest: 0,
            // It is heavy, but the bellows in its belly keep it up.
            afloat: per_step(newer("clock_hound_swim_mm_per_s", 10_000, 2500)?),
            draught: newer("clock_hound_draught_mm", 2000, 500)? as i32,
            easy_pct: 100,
            back: 0,
            gain: per_step(newer("clock_hound_gain_mm_per_s2", 100_000, 9000)?) / STEPS_PER_SECOND as i32,
            brake: per_step(newer("clock_hound_brake_mm_per_s2", 100_000, 14_000)?) / STEPS_PER_SECOND as i32,
            turn_slow: turn(newer("clock_hound_turn_slow_deg_per_s", 720, 300)?),
            turn_fast: turn(newer("clock_hound_turn_fast_deg_per_s", 720, 160)?),
            climb: 0,
            sink: 0,
            ceiling: 0,
        };
        let again = number("mount_again_ms", 60_000)?;
        Ok(Self {
            scale,
            each_team: number("mounts_each_team", 1000)? as usize,
            again_steps: (again * steps / 1000).max(1),
            horse: Kind {
                limits: horse,
                health: number("horse_health", 10_000)? * POINT,
                heals_per_step: number("horse_heals_per_minute", 60_000)?,
                down_steps: number("horse_down_seconds", 3600)? * steps,
                safe_fall_mm_per_s: number("horse_safe_fall_mm_per_s", 50_000)?,
                fall_points_per_m_per_s: number("horse_fall_points", 1000)?,
            },
            cart: without_health(limits("hand_cart")?),
            skiff: without_health(skiff),
            hound: without_health(hound),
            wagon,
            airship,
        })
    }

    pub(crate) fn of(&self, content: &Content, kind: TransportId) -> Kind {
        let transport = content.transport(kind);
        let mut rules = match transport.map(|t| t.kind) {
            Some(TransportKind::Mount) => self.horse,
            Some(TransportKind::Skiff) => self.skiff,
            Some(TransportKind::Hound) => self.hound,
            Some(TransportKind::SteamWagon) => self.wagon.unwrap_or(self.cart),
            Some(TransportKind::Airship) => self.airship.unwrap_or(self.cart),
            _ => self.cart,
        };
        let speed = per_step(transport.map_or(0, |t| t.speed_mm_per_s).min(40_000));
        match transport.map(|t| t.kind) {
            Some(TransportKind::Skiff) => rules.limits.afloat = speed,
            Some(TransportKind::Airship) => (rules.limits.fastest, rules.limits.afloat) = (speed, speed),
            _ => rules.limits.fastest = speed,
        }
        rules.limits = rules.limits.at_scale(self.scale);
        rules
    }

    /// For the client, which works out its own steps ahead of the server.
    pub fn limits(&self, content: &Content, kind: TransportId) -> Limits {
        self.of(content, kind).limits
    }
}

/// Degrees a second to parts of a full turn in one step.
fn turn(degrees: u32) -> i32 {
    (degrees * ff_base::TURN / 360 / STEPS_PER_SECOND as u32) as i32
}
