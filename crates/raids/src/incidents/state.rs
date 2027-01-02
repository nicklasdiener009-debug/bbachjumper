use crate::KeyPart;
use ff_api::{EntityId, PlayerId, TeamId};
use ff_base::{id, wire_enum, wire_struct};
use std::collections::{BTreeMap, BTreeSet};

id! {
    /// Counted up in each world, never given twice.
    IncidentId(u64);
}

/// What the world knows and these rules need. One team has one home, all its sites together.
pub trait Homes {
    /// A private world: nobody is ever open there.
    fn is_private(&self) -> bool;
    /// All members of the team, also those who are away. They own its home together.
    fn owners(&self, team: TeamId) -> Vec<PlayerId>;
    /// Connected and in the shared world, wherever there.
    fn is_here(&self, player: PlayerId) -> bool;
    /// The key parts that sit in machines of this home, a pledged one too.
    fn fitted(&self, team: TeamId) -> Vec<Fitted>;
    /// Members of the two shared a team, a party or a home in the last days. They can't raid each other, so nobody
    /// stages a break-in for a friend.
    fn were_together(&self, one: TeamId, other: TeamId) -> bool;
    /// Ticks until an alert that pauses raids, 0 while it lasts.
    fn pause_in(&self) -> Option<u64>;
}

/// A key part in its machine. `works`: the machine did real work in the last days, so it is no empty shed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fitted {
    pub machine: EntityId,
    pub part: KeyPart,
    pub works: bool,
}

/// One hostile act at the home of `on`. The world has checked that the hands of `by` really reach the thing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Act {
    pub by: PlayerId,
    /// The team of `by`. Its home backs the act.
    pub of: TeamId,
    pub on: TeamId,
    /// The size `by` had when the act began, not when it lands.
    pub small: bool,
    pub what: Deed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Deed {
    /// A blow against a wall or door. `opens`: it gives way.
    Breach { harm: u32, opens: bool },
    /// A drive or a defence is put out of work.
    Stop { harm: u32 },
    /// Hands on a key part. The pull takes its time in the world.
    Pull { machine: EntityId },
    /// The pull is done.
    Take { machine: EntityId },
}

/// Why an act is refused. Only its doer is told, and nobody may tell more of a foreign home than `Protected`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum No {
    /// Only a small player can do this.
    TooTall,
    /// This is a private world.
    Private,
    /// The own home is not open, or this player has not agreed to it.
    NotOpen,
    /// The own home has just been harmed and is left alone, so nobody raids from it either.
    OwnRespite,
    /// The own home is under attack.
    UnderAttack,
    /// The own home already stands for another incident.
    Busy,
    /// No working machine at home with a key part that could be lost.
    NothingAtStake,
    /// This part is of a higher tier than the one at stake.
    StakeTooSmall,
    /// An alert pauses raids, or will before this could be settled.
    Pause,
    /// The home is not to be harmed now.
    Protected,
    /// What is left of it holds: the harm a home takes is used up.
    Holds,
    /// This key part can't be taken.
    NotThis,
    /// There is no such thing to do.
    Nothing,
}

/// What the world has to carry out, in the same step and in this order.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Settled {
    /// The part is out of its machine and in the hands of this player.
    Taken {
        incident: IncidentId,
        by: PlayerId,
        home: TeamId,
        machine: EntityId,
        part: KeyPart,
    },
    /// It fell to the ground where the carrier stood.
    Fell {
        incident: IncidentId,
        by: PlayerId,
        part: KeyPart,
    },
    /// It is out of reach and nobody's until the incident is settled.
    Kept {
        incident: IncidentId,
        part: KeyPart,
    },
    /// It goes back into its machine, or to its team if that is gone.
    Back {
        home: TeamId,
        machine: EntityId,
        part: KeyPart,
    },
    /// It belongs to this team now.
    Won {
        team: TeamId,
        part: KeyPart,
    },
    /// The part comes out of its machine for good, and `to` gets means to mend harm, of this worth and for nothing
    /// else.
    Forfeit {
        home: TeamId,
        machine: EntityId,
        part: KeyPart,
        to: TeamId,
        worth: u32,
    },
    /// Nobody attacks this home any more: make openings safe and let out whoever is shut in.
    Quiet {
        home: TeamId,
    },
    /// This home is peaceful from now on.
    Peaceful {
        team: TeamId,
    },
    Closed {
        incident: IncidentId,
    },
}

wire_struct! {
    #[derive(Default)]
    pub struct Standing {
        /// Only while all owners have agreed.
        pub open: bool,
        pub agreed: BTreeSet<PlayerId>,
        /// Who wants peace again. It comes as soon as nothing is pending.
        pub peace: BTreeSet<PlayerId>,
        /// Nobody begins anything here before this.
        pub respite: u64,
        /// When it last lost a key part for good.
        pub lost: Option<u64>,
        pub harms: BTreeMap<IncidentId, Harm>,
    }
}

wire_struct! {
    /// What one incident did to this home.
    pub struct Harm {
        pub of: TeamId,
        pub by: BTreeSet<PlayerId>,
        pub breach: u32,
        pub stop: u32,
        /// Something gave way or was put out of work.
        pub broke: bool,
        /// That, or a part was taken: no mere scratch.
        pub real: bool,
        pub at: u64,
    }
}

wire_enum! {
    #[derive(Copy)]
    pub enum Phase {
        /// The raiders may go on.
        1 Out {},
        /// Over, but their own home stays open until then.
        2 Answer { until: u64 },
        /// They gave up or stayed away. What was under way at their home at this time is settled first.
        3 Left { since: u64 },
    }
}

wire_enum! {
    #[derive(Copy)]
    pub enum Grace {
        1 Unused {},
        2 Runs { until: u64 },
        3 Used {},
    }
}

wire_enum! {
    /// Where a part that was taken is. It is in one place only, and each way out of here ends the prize.
    #[derive(Copy)]
    pub enum Place {
        1 Carried { by: PlayerId },
        2 Lies { until: u64 },
        3 Kept {},
    }
}

wire_struct! {
    #[derive(Copy)]
    pub struct Stake { pub machine: EntityId, pub part: KeyPart }
}

wire_struct! {
    #[derive(Copy)]
    pub struct Prize { pub machine: EntityId, pub part: KeyPart, pub place: Place }
}

wire_struct! {
    pub struct Incident {
        /// Whose home backs it, and whose home it is about.
        pub of: TeamId,
        pub on: TeamId,
        pub began: u64,
        pub acted: u64,
        pub phase: Phase,
        pub grace: Grace,
        /// What the raiders' home stands to lose. `None`: this answers an incident the other home began.
        pub stake: Option<Stake>,
        pub prize: Option<Prize>,
        /// Those they harmed broke into the raiders' home in return, or the stake was lost to others. So they owe
        /// nothing more.
        pub answered: bool,
        /// The machines whose part somebody had their hands on.
        pub pulled: BTreeSet<EntityId>,
    }
}

wire_struct! {
    /// Who is open, what runs, and what each home has suffered lately.
    #[derive(Default)]
    pub struct Incidents {
        pub homes: BTreeMap<TeamId, Standing>,
        pub running: BTreeMap<IncidentId, Incident>,
        pub last: u64,
        /// The server was away: until then nobody counts as gone.
        pub waking: u64,
    }
}
