use ff_api::{EntityId, PlayerId, RaidSide as Side, TeamId};
use ff_base::{id, wire_enum, wire_struct, Bad, Pos, Reader, Wire, TICKS_PER_SECOND};
use ff_content::ItemId;
use std::collections::{BTreeMap, BTreeSet};

/// Hours are counted from one fixed hour, the same in every world. 24 of them are a day.
pub const HOURS_PER_DAY: u32 = 24;
/// The next full hour is never further away than this. Room for clocks that disagree.
pub(crate) const LONGEST_AHEAD: u64 = 2 * 60 * 60 * TICKS_PER_SECOND;
/// No raid may be longer, whatever the content says. Saves are held against it.
pub(crate) const LONGEST_RAID: u64 = 4 * 60 * 60 * TICKS_PER_SECOND;

id! {
    /// One team raids one other team. When both raid each other, that is two raids.
    /// Given out by the lobby, never twice.
    RaidId(u64);
}

wire_struct! {
    /// A machine's key part. `number` belongs to this one piece for ever.
    #[derive(Copy)]
    pub struct KeyPart { pub number: u64, pub item: ItemId, pub tier: u8 }
}

/// What the world has to carry out, in the same step.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// `enough` agreed and are there. Then the team can be matched and is bound to the hour.
    SignUpClosed {
        team: TeamId,
        hour: u32,
        enough: bool,
    },
    /// Take this part out of the machine. It is in the raider's hands now.
    PartPulled {
        raid: RaidId,
        player: PlayerId,
        machine: EntityId,
        part: KeyPart,
    },
    PartDropped {
        raid: RaidId,
        part: KeyPart,
        pos: Pos,
    },
    /// Put this part back into its machine. When the machine is gone or holds another part by
    /// now, it goes into the team's parcel: a part is never overwritten.
    PartBack {
        raid: RaidId,
        machine: EntityId,
        part: KeyPart,
    },
    /// The visitor's trip ends with nothing.
    SentHome {
        raid: RaidId,
        player: PlayerId,
    },
    /// This raider really attacked the base, and did not just stand outside. Tell their home.
    Attacked {
        raid: RaidId,
        player: PlayerId,
    },
    /// This defence tool is out of order until then.
    ToolBeaten {
        raid: RaidId,
        player: PlayerId,
        tool: EntityId,
        until: u64,
    },
    /// What this raider pulled at was a false heart. There is nothing in their hands.
    WasFalse {
        raid: RaidId,
        player: PlayerId,
        machine: EntityId,
    },
    /// The touchstone says that this machine is real.
    WasReal {
        raid: RaidId,
        player: PlayerId,
        machine: EntityId,
    },
    /// The homing stone took this visitor home, alive and with an empty sack.
    WentHome {
        raid: RaidId,
        player: PlayerId,
    },
    /// Nobody was found for this team, or the lobby never answered.
    NoRaid {
        team: TeamId,
        hour: u32,
    },
    RaidEnded {
        raid: RaidId,
        team: TeamId,
        counted: bool,
    },
}

wire_struct! {
    #[derive(Copy)]
    pub struct Hour { pub hour: u32, pub starts: u64, pub closed: bool }
}

wire_struct! {
    /// The hours in which something happened, for limits like "once a day".
    #[derive(Default)]
    pub struct Lately { pub hours: Vec<u32> }
}

impl Lately {
    /// How often it happened in the 24 hours before the end of `hour`.
    pub fn count(&self, hour: u32) -> u64 {
        self.hours.iter().filter(|h| h.saturating_add(HOURS_PER_DAY) > hour).count() as u64
    }

    pub fn add(&mut self, hour: u32) {
        self.hours.retain(|h| h.saturating_add(HOURS_PER_DAY) > hour);
        self.hours.push(hour);
    }
}

wire_struct! {
    #[derive(Default)]
    pub struct Team {
        /// Who agreed to the hour that is ahead.
        pub agreed: BTreeSet<PlayerId>,
        /// Enough agreed when sign-up closed.
        pub bound: bool,
        pub raided: Lately,
        pub lost: Lately,
        /// No raids before this hour, after leaving a raid hour early.
        pub banned_until: u32,
        /// The last hour in which this team had somebody to raid.
        pub went_out: u32,
        /// The last raid hour found no other team.
        pub unmatched: bool,
        pub bonus_pct: u8,
        /// Played days the bonus still lasts.
        pub bonus_days: u8,
    }
}

wire_struct! {
    #[derive(Default)]
    pub struct Person { pub back: Option<u64>, pub hit: Option<u64> }
}

wire_struct! {
    /// `part` is missing when the machine is a false heart.
    #[derive(Copy)]
    pub struct Pull { pub machine: EntityId, pub part: Option<KeyPart>, pub done: u64 }
}

wire_struct! {
    #[derive(Copy)]
    pub struct LastBlow { pub wall: EntityId, pub at: u64 }
}

wire_struct! {
    /// Busy with a defence tool. `lasts`: how long it is out of order, or until the end.
    /// `real`: a touchstone on a machine that is no false heart.
    #[derive(Copy)]
    pub struct Work { pub on: EntityId, pub done: u64, pub lasts: Option<u64>, pub real: bool }
}

wire_struct! {
    #[derive(Default)]
    pub struct Visitor {
        pub hit: Option<u64>,
        /// Since when the connection is gone.
        pub gone: Option<u64>,
        pub pull: Option<Pull>,
        pub blow: Option<LastBlow>,
        pub beating: Option<Work>,
        /// When the homing stone brings them home.
        pub homing: Option<u64>,
    }
}

wire_enum! {
    #[derive(Copy)]
    pub enum At {
        1 Hands { player: PlayerId },
        2 Ground { since: u64 },
    }
}

wire_struct! {
    /// A part that is out of its machine and not yet out of the world.
    #[derive(Copy)]
    pub struct Loose { pub part: KeyPart, pub machine: EntityId, pub at: At }
}

wire_struct! {
    /// A key part was pulled out of this machine, and portcullises at its site are down.
    #[derive(Copy)]
    pub struct Shut { pub machine: EntityId, pub until: u64 }
}

wire_struct! {
    /// A member of a team of this world who is in another one.
    #[derive(Copy)]
    pub struct Away { pub raid: RaidId, pub since: u64 }
}

wire_struct! {
    pub struct Raid {
        pub team: TeamId,
        pub side: Side,
        pub hour: u32,
        pub ends: u64,
        pub stage: u8,
        pub active: u8,
        /// Members of `team` who must be online for the hour to count.
        pub needed: u8,
        pub present: u64,
        pub counted_to: u64,
        /// Time in which this world did not run. Nobody is blamed for it.
        pub skipped: u64,
        /// Raiding: members who really went out: long enough, or until they died.
        pub went: BTreeSet<PlayerId>,
        /// Raiders who really attacked the base. Both worlds of a raid keep their own list.
        pub attacked: BTreeSet<PlayerId>,
        /// Raided: blows against walls by each raider, however often they crossed.
        pub blows: BTreeMap<PlayerId, u64>,
        pub dead: BTreeSet<PlayerId>,
        /// Raided: how many raiders may be here at once.
        pub raiders: u8,
        pub visitors: BTreeMap<PlayerId, Visitor>,
        /// Value of the goods each raider has put into sacks during this raid.
        pub sacks: BTreeMap<PlayerId, u64>,
        /// How much of that came from the base and not from an open mine.
        pub looted: BTreeMap<PlayerId, u64>,
        /// Damage to walls in hundredths of a health point.
        pub walls: BTreeMap<EntityId, u64>,
        pub broken: BTreeSet<EntityId>,
        pub loose: Option<Loose>,
        pub shut: Option<Shut>,
        /// Defence tools that raiders have beaten, and until when.
        pub beaten: BTreeMap<EntityId, u64>,
        /// When each alarm last went off.
        pub rang: BTreeMap<EntityId, u64>,
        /// The raiders' homing stone is used up for this raid.
        pub homed: bool,
        /// A key part may still leave during this raid.
        pub may_lose: bool,
    }
}

impl Visitor {
    /// Whatever the hands were busy with is broken off.
    pub fn stop(&mut self) {
        self.pull = None;
        self.beating = None;
        self.homing = None;
    }
}

impl Raid {
    /// Who has the loose key part in their hands.
    pub fn carrier(&self) -> Option<PlayerId> {
        match self.loose?.at {
            At::Hands { player } => Some(player),
            At::Ground { .. } => None,
        }
    }
}

wire_struct! {
    /// A raid of ours that is over and has brought its bonus, while raiders are still on the way home.
    pub struct Late {
        pub team: TeamId,
        pub active: u8,
        pub went: BTreeSet<PlayerId>,
        pub attacked: BTreeSet<PlayerId>,
        /// Played days for which its bonus still lasts.
        pub days: u8,
    }
}

/// All raids of this world and what teams remember of them.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Raids {
    pub(crate) next: Option<Hour>,
    /// The last hour that is over.
    pub(crate) over: Option<u32>,
    pub(crate) teams: BTreeMap<TeamId, Team>,
    pub(crate) people: BTreeMap<PlayerId, Person>,
    pub(crate) raids: BTreeMap<RaidId, Raid>,
    /// All raids of the hour in `next`, also those that were called off.
    pub(crate) opened: BTreeSet<RaidId>,
    pub(crate) away: BTreeMap<PlayerId, Away>,
    /// Stolen parts that can't be given away yet, and until when.
    pub(crate) bound: BTreeMap<u64, u64>,
    /// Not in `write`: the world keeps it beside the trips, see [`Raids::late`].
    pub(crate) late: BTreeMap<RaidId, Late>,
}

impl Raids {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        self.next.put(out);
        self.over.put(out);
        self.teams.put(out);
        self.people.put(out);
        self.raids.put(out);
        self.opened.put(out);
        self.away.put(out);
        self.bound.put(out);
    }

    /// Reads what `write` made, at world time `now`. Damaged bytes never cause a panic or a
    /// raid that doesn't end; noticing all damage is the work of the save file's checksums.
    pub fn read(now: u64, r: &mut Reader) -> Result<Self, Bad> {
        let raids = Self {
            next: Wire::get(r)?,
            over: Wire::get(r)?,
            teams: Wire::get(r)?,
            people: Wire::get(r)?,
            raids: Wire::get(r)?,
            opened: Wire::get(r)?,
            away: Wire::get(r)?,
            bound: Wire::get(r)?,
            late: BTreeMap::new(),
        };
        if raids.sound(now) {
            Ok(raids)
        } else {
            Err(Bad::Value)
        }
    }

    /// Raids that are over while some of their raiders are not back yet.
    pub fn late(&self) -> &BTreeMap<RaidId, Late> {
        &self.late
    }

    /// After `read`. What can't be is left out.
    pub fn set_late(&mut self, mut late: BTreeMap<RaidId, Late>) {
        late.retain(|_, l| l.days > 0 && self.teams.contains_key(&l.team));
        self.late = late;
    }

    pub(crate) fn sound(&self, now: u64) -> bool {
        let mut loose = BTreeSet::new();
        let mut sides = BTreeSet::new();
        let mut visitors = BTreeSet::new();
        let latest = now.saturating_add(LONGEST_AHEAD);
        let next = self.next.is_none_or(|n| n.starts <= latest);
        next && self.raids.values().all(|raid| {
            let raided = raid.side == Side::Raided {};
            let in_hands = match raid.loose.map(|l| l.at) {
                Some(At::Hands { player }) => raid
                    .visitors
                    .get(&player)
                    .is_some_and(|v| v.gone.is_none() && v.pull.is_none() && v.homing.is_none()),
                _ => true,
            };
            sides.insert((raid.team, raided))
                && self.teams.contains_key(&raid.team)
                && in_hands
                && raid.visitors.keys().all(|p| visitors.insert(*p) && !raid.dead.contains(p))
                && raid.visitors.len() <= usize::from(raid.raiders)
                && raid.loose.is_none_or(|l| loose.insert(l.part.number))
                && raid.ends <= latest.saturating_add(LONGEST_RAID)
                && raid.counted_to <= now
                && raid.present <= LONGEST_RAID
                && raid.skipped <= LONGEST_RAID
                && raid.rang.values().all(|at| *at <= now)
                && raid.shut.is_none_or(|s| s.until <= raid.ends)
                && raid.beaten.values().all(|until| *until <= raid.ends)
                && raid.broken.iter().all(|w| raid.walls.contains_key(w))
                && (raided
                    || (raid.visitors.is_empty()
                        && raid.loose.is_none()
                        && raid.walls.is_empty()
                        && raid.blows.is_empty()))
                && (!raided || raid.went.is_empty())
        })
    }
}
