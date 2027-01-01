use ff_base::TICKS_PER_SECOND;
use ff_content::Content;

/// One whole opening, or one whole stop of a line, as harm is counted.
pub const WHOLE: u32 = 1000;
/// No number may stand for more than ten years, so no sum of two can overflow.
const LONGEST: u64 = 10 * 366 * 86_400;
/// No time in a save lies further ahead. Not the numbers of today: those may be smaller than when it was saved.
pub(super) const FAR: u64 = 2 * LONGEST * TICKS_PER_SECOND;

/// The numbers of incidents, times in ticks. All from `content/source/raids.json`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Terms {
    /// So much harm to walls a home takes within `respite`, from all attackers together.
    pub breach: u32,
    /// And so much to lines and defences that are put out of work.
    pub stop: u32,
    /// An incident without a new act of weight ends after this, and at the latest after `length`.
    pub idle: u64,
    pub length: u64,
    /// How long the raiders' own home stays open afterwards.
    pub answer: u64,
    /// Once in an incident nobody of the raiders' home may be there for so long.
    pub grace: u64,
    /// How long a home is left alone after real harm, and in which it loses one key part at most.
    pub respite: u64,
    /// The same attackers stay away from it for this long, and for `again` when nothing came of it.
    pub same: u64,
    pub again: u64,
    /// A part that lies on the ground goes back after this.
    pub lies: u64,
    /// All times run so much longer after the server was away, and nobody counts as gone.
    pub back: u64,
    /// The lowest tier whose key part can be taken or be at stake.
    pub tier: u8,
    /// The most a home gets for harm out of a forfeited part of tier 3, 4 and 5.
    pub worth: [u32; 3],
}

impl Terms {
    /// `Err` names the number that is missing or makes no sense.
    pub fn read(content: &Content) -> Result<Self, String> {
        let some = |name: &str| {
            let value = content.balance.get(name).and_then(|v| u64::try_from(*v).ok());
            value.filter(|v| (1..=LONGEST).contains(v)).ok_or(name.to_string())
        };
        let small = |name: &str| some(name).and_then(|v| u32::try_from(v).map_err(|_| name.to_string()));
        let time = |name: &str| some(name).map(|v| v * TICKS_PER_SECOND);
        let terms = Self {
            breach: small("incident_breach_permille")?,
            stop: small("incident_stop_permille")?,
            idle: time("incident_idle_seconds")?,
            length: time("incident_length_seconds")?,
            answer: time("incident_answer_seconds")?,
            grace: time("incident_grace_seconds")?,
            respite: time("incident_respite_seconds")?,
            same: time("incident_same_seconds")?,
            again: time("incident_again_seconds")?,
            lies: time("raid_dropped_returns_seconds")?,
            back: time("incident_back_seconds")?,
            tier: u8::try_from(some("raid_steal_tier")?).map_err(|_| "raid_steal_tier")?,
            worth: [small("incident_worth_tier_3")?, small("incident_worth_tier_4")?, small("incident_worth_tier_5")?],
        };
        if terms.idle > terms.length {
            return Err("incident_idle_seconds".into());
        }
        if terms.same < terms.respite {
            return Err("incident_same_seconds".into());
        }
        Ok(terms)
    }

    /// A raid and the time to answer it. So that is how long before an alert that pauses raids nothing new begins.
    pub fn settles_within(&self) -> u64 {
        self.length + self.answer
    }

    pub(crate) fn worth(&self, tier: u8) -> u32 {
        self.worth[usize::from(tier.clamp(3, 5)) - 3]
    }
}
