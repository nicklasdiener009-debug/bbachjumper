use crate::{Aim, EntityId, GearSign, PlayerId, RaidSide, Reading, SiteId, TeamId};
use ff_base::{wire_enum, Pos};
use ff_content::{ClockId, Guild, ItemId, StageId, UnlockId};

/// Why an expedition was lost: struck down by a guard, by a player, drowned, the round ended, or away too long.
pub const LOST_GUARD: u8 = 0;
pub const LOST_PLAYER: u8 = 1;
pub const LOST_DROWNED: u8 = 2;
pub const LOST_TIME: u8 = 3;
pub const LOST_AWAY: u8 = 4;

wire_enum! {
    /// Who may learn about an event.
    pub enum Audience {
        1 Player { player: PlayerId },
        2 Team { team: TeamId },
        /// Everybody who can see this place.
        3 Place { pos: Pos },
        4 World {},
    }
}

wire_enum! {
    /// What happened. Events never change the world.
    pub enum Event {
        1 Joined { player: PlayerId, name: String, team: TeamId },
        2 Left { player: PlayerId },
        3 Placed { entity: EntityId, site: SiteId, by: PlayerId },
        4 Removed { entity: EntityId, site: SiteId, by: PlayerId },
        5 GotItems { item: ItemId, amount: u32 },
        6 Crafted { item: ItemId, amount: u32 },
        7 Unlocked { unlock: UnlockId },
        /// The team is now in this stage.
        8 StageReached { stage: StageId },
        /// The team has made the last delivery of the last stage.
        9 Finished {},
        10 DoorMoved { entity: EntityId, shut: bool, by: PlayerId },
        20 SignedUp { hour: u32, agreed: u8, needed: u8 },
        /// `enough`: the team is bound to the hour now.
        21 SignUpClosed { hour: u32, enough: bool },
        22 NoRaid { hour: u32 },
        23 RaidStarted { raid: u64, side: RaidSide },
        /// `counted`: enough of the team stayed long enough.
        24 RaidEnded { raid: u64, counted: bool },
        /// The first blow against this wall in this raid.
        25 WallAttacked { structure: EntityId },
        26 WallBroken { structure: EntityId },
        27 PartStolen { machine: EntityId, item: ItemId },
        28 PartDropped { pos: Pos },
        29 PartBack { machine: EntityId },
        /// It was carried out alive.
        30 PartLost { machine: EntityId, item: ItemId },
        /// For the raided team, also for members in another world when the tool is that loud.
        /// Only a mirror tower knows the site and how many raiders it sees.
        31 AlarmRang { tool: EntityId, site: Option<SiteId>, raiders: Option<u8> },
        /// To the raider: the defence tool they worked on is out of order.
        59 ToolBeaten { tool: EntityId },
        /// To the raider: what they pulled at was a false key part.
        60 WasFalse { machine: EntityId },
        /// To the raider: their touchstone says that this machine is real.
        61 WasReal { machine: EntityId },
        /// To the raider: the homing stone of their team takes them home after this many ticks,
        /// if they keep still and nothing hits them.
        68 HomingBegun { ticks: u32 },
        /// To the raider: the way home by stone broke off.
        69 HomingBroken {},
        /// To the raider: home, beside the stone.
        70 CameHome {},
        /// It was hurt too much and lies down for a while. Until then anybody can open its
        /// luggage. `thrown` rode it.
        40 HorseDown { entity: EntityId, thrown: Option<PlayerId> },
        41 HorseUp { entity: EntityId },
        /// A foal was born in a stud fold of the team.
        106 Foaled { entity: EntityId },
        /// A new route for horse carts, or new stops for an old one.
        42 RouteSet { route: EntityId, by: PlayerId },
        43 RouteGone { route: EntityId, by: PlayerId },
        /// A broken wall stands again: the raid is over and nobody is in the way.
        44 WallStands { structure: EntityId },
        /// Taken from the raided team's stores. `room` is what the sack still holds, in value.
        45 InSack { item: ItemId, amount: u32, room: u64 },
        /// To the raider alone: they knocked on a floor of the raided team. `hollow`: goods lie under it.
        113 FloorTried { floor: EntityId, hollow: bool },
        /// To the raided team: its clockwork guard was struck down, and gets up again because it was wound up.
        114 GuardRises { post: EntityId },
        /// To the player alone: goods or gear close by bear the sign of the own team. Told once for each place.
        120 SignSeen { item: ItemId, amount: u32, on: SignedOn },
        /// To the raider alone: so many of what they have just taken bear the sign of their own team.
        121 SignBack { item: ItemId, amount: u32 },
        /// To the team whose sign it is: somebody has sold goods with it at a Market Hall.
        124 SignSold { item: ItemId, amount: u32, by: PlayerId },
        /// A clockwork spider of `team` is steered no longer, though nobody let go of it. To who steered it, and to the
        /// team that caught it.
        122 SpiderStopped { spider: PlayerId, team: TeamId, pos: Pos, why: SpiderEnd },
        /// To both teams: `by` took a spider of `team` apart. `learned`: what their team got out of it.
        123 SpiderApart { by: PlayerId, team: TeamId, learned: Option<UnlockId> },
        /// A blade hurt somebody. `part`: 0 head, 1 chest, 2 stomach, 3 and 4 the left and right
        /// arm, 5 and 6 the left and right leg. `damage` in hundredths of a point; a whole life
        /// is 100 points. 0 where nobody can be wounded: then it was only a push.
        50 Struck { by: PlayerId, who: PlayerId, part: u8, damage: u32, pos: Pos },
        /// A guard stopped a strike; `parry`: it was beaten away and the striker stands open.
        51 Blocked { by: PlayerId, who: PlayerId, parry: bool, pos: Pos },
        /// This blade met another one, or a wall.
        52 Clashed { by: PlayerId, pos: Pos },
        /// The team's trade contract for this good: `news` is 1 posted, 2 taken, 3 filled
        /// and paid, 4 missed.
        75 OrderNews { item: ItemId, news: u8 },
        /// No life left: they lie there for a while.
        53 Fell { who: PlayerId, by: PlayerId },
        /// They stand again.
        54 GotUp { who: PlayerId },
        /// Whoever struck somebody down gets back so much life, in hundredths of a point.
        55 NewBreath { who: PlayerId, life: u32 },
        /// The team's guild clock runs again, or has another bonus.
        62 ClockChanged { clock: ClockId },
        63 GuildChosen { player: PlayerId, guild: Guild },
        /// Somebody of the team has made a master work, or puts another one of a rank in use.
        136 WorkMade { player: PlayerId, guild: Guild, rank: u8, pick: u8, new: bool },
        /// Somebody lends this machine a hand: for so many seconds it is so much faster, in percent.
        137 HandLent { by: PlayerId, entity: EntityId, percent: u8, seconds: u16 },
        /// Somebody of the team has taken a second guild to their side, or let it go.
        138 SideChosen { player: PlayerId, guild: Option<Guild> },
        /// The rod of somebody of the team has answered.
        139 Listened { player: PlayerId, reading: Reading },
        /// Somebody of the team has put a vein on its map: by coming close to it, or by the rod. `first`: the team knew of
        /// no other one of this ore. `lode`: a rich one deep down that no map shows.
        140 VeinFound { player: PlayerId, ore: ItemId, first: bool, by_rod: bool, lode: bool },
        /// Told to its player: a skill that they wear has grown to this grade, 1 to 3.
        141 SkillGrew { skill: u8, grade: u8 },
        /// Somebody has set or taken away the goal of the team.
        142 AimSet { player: PlayerId, at: Option<Aim> },
        /// An arrow left a bow at this place. `speed` is in mm in a second; it falls as the content says.
        71 Loosed { by: PlayerId, pos: Pos, speed: Pos },
        /// The oldest arrow of `by` near this place is gone: it met a wall, the ground or somebody.
        72 ArrowStopped { by: PlayerId, pos: Pos },
        /// Somebody at this place has begun to call a spell.
        76 Chanting { by: PlayerId, pos: Pos },
        /// A spell is on its way: its mark lies at this place and bursts in so many steps. `spell` counts the staves,
        /// from the first.
        77 SpellAimed { by: PlayerId, pos: Pos, spell: u8, steps: u16 },
        /// The mark of `by` at this place has burst and met so many.
        78 SpellBurst { by: PlayerId, pos: Pos, spell: u8, met: u8 },
        /// A spell that was begun is lost: broken off, or there was no casting salt for it.
        79 SpellBroken { by: PlayerId, pos: Pos },
        /// To the player alone: they treat themselves until this step; 0: it was broken off, and nothing is used up.
        84 Treating { item: ItemId, part: u8, until: u64 },
        /// To the player alone: the treatment has worked.
        85 Treated { item: ItemId, part: u8 },
        /// To both: `by` treats a player of their team until this step. 0: that is over, and it `worked` or was broken
        /// off with nothing used up.
        112 TreatingMate { by: PlayerId, mate: PlayerId, item: ItemId, part: u8, until: u64, worked: bool },
        /// To the raided team: raiders hold up one of its carts.
        73 CartRobbed { cart: EntityId, pos: Pos },
        /// A player's trip into a round is over: `out` alive, or else lost. Told only to them,
        /// before they are sent home.
        74 TripOver { out: bool },
        /// To the player alone, before `TripOver { out: false }`: why the trip was lost, one of the `LOST_*`, and what
        /// was carried and now lies out there. The safe pocket is not in it.
        146 TripLost { why: u8, goods: Vec<(ItemId, u32)> },
        /// To the player alone, back after so long away: what the team's machines made meanwhile, the most first,
        /// what raiders took, walls broken, and machines that stand behind a broken pin.
        126 WhileAway { minutes: u32, made: Vec<(ItemId, u32)>, lost: Vec<(ItemId, u32)>, walls: u32, pins: u32 },
        /// How the season's contest stands: its good, how many a team must have made to win, how many seconds are left, and for each team its score and the contests it has won before.
        127 Contest { item: ItemId, bar: u32, left_s: u32, teams: Vec<(TeamId, u32, u32)> },
        /// A team has won a season's contest. Without a prize it was paid in coins.
        128 ContestWon { team: TeamId, item: ItemId, prize: Option<UnlockId> },
        /// To the player alone, at home after an expedition: what they came back with and did not take along, and what
        /// old drawings have taught the team, and how many places survey maps have put on its map.
        102 BroughtHome { goods: Vec<(ItemId, u32)>, learnt: Vec<UnlockId>, places: u8 },
        /// The king's wagons drive in on this expedition.
        105 WagonsSetOut {},
        /// A part of this expedition fills with water in so many seconds, 0: now. Part 0 floods first.
        109 FloodRises { part: u8, seconds: u16 },
        /// Something rare will come down at this place soon. `kind` is its place in the content.
        64 FindForetold { kind: u16, pos: Pos },
        65 FindFell { kind: u16, pos: Pos },
        /// This team held the place long enough, and it is theirs.
        66 FindOpened { kind: u16, pos: Pos, team: TeamId },
        /// Nobody came for it in time.
        67 FindGone { kind: u16 },
        /// A great fair, plague or siege. `kind` is its place among the calls of the content.
        80 CallForetold { kind: u16, pos: Pos },
        81 CallBegan { kind: u16, pos: Pos },
        /// A team has brought all that was asked and has the prize.
        82 CallAnswered { kind: u16, team: TeamId },
        83 CallOver { kind: u16 },
        /// On an expedition: a guard at this place has seen somebody and calls the others.
        86 Noticed { by: PlayerId, who: PlayerId, pos: Pos },
        /// To a group on an expedition: what they have found draws the guards, from level 1 to 3. `hunted`: some have
        /// just set off after them.
        87 Danger { level: u8, hunted: bool },
        /// To the player alone: practice has brought this rank in a branch of skills, by its place in the content.
        101 Ranked { branch: u8, rank: u8 },
        /// Somebody used a skill, or it worked by itself. It rests for so many seconds. `pos`: where they are, or what
        /// they found; then only they are told.
        107 SkillUsed { by: PlayerId, skill: u8, pos: Pos, rest: u16 },
        /// Something of the gear of `by`, see `GearSign` for who is told.
        118 Gear { by: PlayerId, pos: Pos, sign: GearSign },
        /// A tree falls or a rock breaks: the one whose foot is here. `turn` is where to, 0 north and 64 east.
        103 Felled { by: PlayerId, pos: Pos, turn: u8 },
        /// A tree or rocks come down at `pos` in so many seconds; with none, now. `to` is where the top of the tree
        /// comes to lie, or how far the rocks come.
        130 Falls { pos: Pos, to: Pos, rocks: bool, seconds: u8 },
        /// Dry grass has taken fire here.
        131 GrassFire { pos: Pos },
        /// A wild animal of this kind took fodder from somebody here: sheep follow, a horse is theirs.
        132 Coaxed { by: PlayerId, kind: u8, pos: Pos },
        /// A team has called a storm, or else an early night, over the whole world. It begins in so many seconds.
        133 HourTurned { by: TeamId, storm: bool, seconds: u8 },
        /// To a player: a Trencher Table has served them this.
        134 Served { item: ItemId },
        /// To a player: they are getting thirsty (`drink`) or hungry, or have nothing left at all (`empty`).
        135 Needy { drink: bool, empty: bool },
        /// To a team: what happens where it works a vein with fire, or looks for its heart.
        104 Vein { entity: EntityId, sign: VeinSign },
        /// About a Mill Dam: to its team, and to a team it takes water from or that breaks it. `owner` is whose
        /// it is.
        115 Dam { dam: EntityId, owner: TeamId, sign: DamSign },
        /// To a team: one of its factories is heard further than ever before, `level` times `noise_hint_metres`.
        116 Heard { level: u8, metres: u16 },
        /// To a team: an apprentice of theirs.
        117 Apprentice { stand: EntityId, sign: ApprenticeSign },
        /// To a team: how the raising of something goes on. `pos` is the middle of its floor.
        108 Raised { entity: EntityId, pos: Pos, sign: RaiseSign },
        /// To a team: a clockwork hound of theirs.
        119 Hound { entity: EntityId, sign: HoundSign },
        /// To one player: the trade with `with`, face to face. `sign` is one of `DEAL_ASKED`, `DEAL_STRUCK` and `DEAL_OFF`.
        129 Deal { with: PlayerId, sign: u8 },
    }
}

wire_enum! {
    #[derive(Copy)]
    pub enum HoundSign {
        /// Somebody who is no friend is here.
        1 Growls { foe: Pos },
        /// It has taken this into its bags.
        2 Took { item: ItemId, amount: u32 },
        3 Wound {},
        /// Its spring has run down, and it stands still.
        4 RunDown {},
    }
}

wire_enum! {
    /// What bears the sign of a team although it is another one's now: goods in a thing or a bag, or gear on a body.
    #[derive(Copy, PartialOrd, Ord)]
    pub enum SignedOn {
        1 Thing { entity: EntityId },
        2 Bag { player: PlayerId },
        3 Worn { player: PlayerId },
    }
}

wire_enum! {
    #[derive(Copy)]
    pub enum RaiseSign {
        /// Its outline is there.
        1 SetOut {},
        /// These goods went in.
        2 Fitted { item: ItemId, amount: u32 },
        /// Everything is in, and so many blows are left.
        3 Hammered { left: u8 },
        /// It stands, with the same id.
        4 Stands {},
        /// Everything is in, it is heavy, and so much is left to heave.
        5 Heaved { left: u8, help: Help },
    }
}

wire_enum! {
    /// What lifts along with whoever heaves something heavy.
    #[derive(Copy)]
    pub enum Help {
        1 Nobody {},
        /// A horse or a hand cart.
        2 Beast {},
        /// The counterweight of a Raising Crane.
        3 Crane {},
        4 Mate {},
        /// A crane with somebody at it.
        5 CraneAndMate {},
    }
}

wire_enum! {
    /// What ended the steps of a clockwork spider. After `Far` and `Hurt` it waits, after the others it lies there.
    #[derive(Copy)]
    pub enum SpiderEnd {
        /// Somebody's hand.
        1 Caught { by: PlayerId },
        /// A trap, or what keeps watch.
        2 Trapped {},
        /// Something shut on it or was built over it.
        3 Crushed {},
        4 Drowned {},
        /// Its spring has run down.
        5 Spent {},
        /// It got too far away from who steers it.
        6 Far {},
        /// Who steers it was hurt.
        7 Hurt {},
    }
}

wire_enum! {
    #[derive(Copy)]
    pub enum DamSign {
        /// Its team has set it to hold this much.
        1 Set { held: u8 },
        /// `by` has forced it open.
        2 Forced { by: TeamId },
        /// Raiders have broken it: it holds nothing until it stands again.
        3 Broken {},
        /// To a team one of whose wheels has begun to lose more than a tenth: so much, mostly to `owner`.
        4 Drier { lost: u8 },
    }
}

wire_enum! {
    #[derive(Copy)]
    pub enum VeinSign {
        /// A Fire Stack burns against the rock.
        1 Lit {},
        /// Now is the time for water.
        2 Glows {},
        3 Cools {},
        /// The rock has burst, and this lies there.
        4 Cracked { item: ItemId, amount: u32 },
        /// A Sounding Stake: so far off lies the heart of the vein.
        5 Rings { metres: u8 },
        /// Found, and this lies there.
        6 Heart { item: ItemId, amount: u32 },
        /// The heart was found not long ago, and there is no new one yet.
        7 Silent {},
        /// A Flood Gate has filled up.
        8 Full {},
        /// It was opened, and the water has left this lying there.
        9 Flooded { item: ItemId, amount: u32 },
        /// Logs are on their way down the river, and get to the boom in so many seconds.
        10 Adrift { item: ItemId, amount: u32, seconds: u16 },
        /// They lie at the boom.
        11 Landed { item: ItemId, amount: u32 },
    }
}

/// The structure an apprentice belongs to.
pub const APPRENTICE_STAND: &str = "apprentice_stand";

wire_enum! {
    #[derive(Copy)]
    pub enum ApprenticeSign {
        /// It knows its round, of so many legs, and begins.
        1 Learned { legs: u16 },
        /// Its teacher went too far, fell or left, and it has learned nothing new.
        2 LostSight {},
        3 RunDown {},
    }
}

wire_enum! {
    /// What an apprentice does, or what it waits for.
    #[derive(Copy)]
    pub enum ApprenticeDoes {
        /// Nobody has shown it anything yet.
        1 Idle {},
        2 Watches { player: PlayerId },
        3 Walks {},
        4 Handles {},
        5 Gathers { item: ItemId },
        6 Crafts {},
        7 RunDown {},
        /// Where it takes this, there is not enough of it.
        10 Lacks { item: ItemId },
        /// Where it brings this, there is no room.
        11 NoRoom { item: ItemId },
        /// Its apron is full.
        12 Full { item: ItemId },
        /// What it worked at is gone or was moved.
        13 Gone {},
        /// Something stands in its way.
        14 Blocked {},
        /// A raid is on, or its stand is broken.
        15 Hides {},
    }
}
