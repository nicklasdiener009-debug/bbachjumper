//! What people see of each other beside place and movement.

use crate::kinds::{rising, split, HEAD};
use crate::ServerMessage;
use ff_api::Look;
use ff_api::{EntityId, PlayerCommand, PlayerId};
use ff_base::{wire_enum, wire_struct, Bad, Reader, Wire, STEPS_PER_TICK};
use ff_content::ItemId;

/// `look_up` counts in steps of so many degrees. Finer nobody sees it on somebody else.
pub const LOOK_UP_DEGREES: i8 = 3;
/// Straight up. Straight down is the same below 0.
pub const MOST_LOOK_UP: i8 = 90 / LOOK_UP_DEGREES;
/// A single act, such as putting something into a chest, shows for so many ticks: a second.
pub const ONE_ACT_TICKS: u64 = 20;

/// Entries in one message, and its bytes. The largest entry has 48.
const MOST_NEWS: usize = 128;
pub(crate) const NEWS_BYTES: usize = 8 * 1024;

pub(crate) fn good_look(look_up: i8) -> bool {
    (-MOST_LOOK_UP..=MOST_LOOK_UP).contains(&look_up)
}

wire_enum! {
    #[derive(Copy)]
    pub enum Doing {
        0 Idle {},
        1 Building {},
        2 TakingAway {},
        /// Sets a machine: a recipe, a speed, a pin put back.
        3 Working {},
        4 Carrying {},
        5 Gathering {},
        6 Crafting {},
        // 7 to 10 are the library's and the drawing's own: mends, climbs, chops, mines.
        /// A door or gate.
        11 Opening {},
        /// A lever, a switch or a gate of the water.
        12 Switching {},
        /// Takes out of or puts into a chest, machine, cart or stall.
        13 Handling {},
        14 Eating {},
        15 Drinking {},
        /// From here to 24 gestures, as somebody chose them. Hands that work go first.
        16 Waves {},
        17 Beckons {},
        18 Cheers {},
        19 Claps {},
        20 Nods {},
        21 ShakesHead {},
        22 Bows {},
        /// Until they walk or do something else.
        23 Dances {},
        /// Ahead of them. Comes with `ClientMessage::Point` and can't be chosen by itself.
        24 Points {},
        /// A wound, on the left forearm.
        25 Treating {},
        /// Into the saddle, onto a cart or into a boat.
        26 Mounting {},
        27 Dismounting {},
        /// Picks something up from the ground or lays it down.
        28 Stooping {},
        /// Puts on, or changes what is carried.
        29 Dressing {},
        30 Unsheathing {},
        31 Sheathing {},
        /// Calls a horse with two fingers.
        32 Whistling {},
        /// Smiths or mends a piece with the hammer.
        33 Smithing {},
        /// At nothing: with the tool that waits in the hand, or else the bare fist. Comes with `SWINGS_AT_NOTHING`.
        34 Swinging {},
        /// Stands still with a dowsing rod in both hands until it answers.
        35 Listening {},
        /// Bites into a Millcap Bite and shrinks, 0.8 s in.
        36 Shrinking {},
    }
}

/// The gestures that can be chosen, in the order of the page: `ClientMessage::Emote` counts them from 1.
pub const EMOTES: [Doing; 8] = [
    Doing::Waves {},
    Doing::Beckons {},
    Doing::Cheers {},
    Doing::Claps {},
    Doing::Nods {},
    Doing::ShakesHead {},
    Doing::Bows {},
    Doing::Dances {},
];

/// `ClientMessage::Emote` with this number is no gesture of the page: hands strike where nothing is.
pub const SWINGS_AT_NOTHING: u8 = 255;

impl Default for Doing {
    fn default() -> Self {
        Self::Idle {}
    }
}

impl Doing {
    /// What others see when this command is carried out, and at what. `None`: nothing.
    /// `Place` can't say yet what it will be at. The world may say more: what is eaten may be drunk, and what is
    /// taken may lie on the ground.
    pub fn of(command: &PlayerCommand) -> Option<(Self, Option<EntityId>)> {
        use PlayerCommand::*;
        Some(match *command {
            Place { .. } | PlaceLine { .. } => (Self::Building {}, None),
            // Mending, raising and fitting are the hammer blows of building.
            Repair { structure } | Damage { structure } => (Self::Building {}, Some(structure)),
            Raise { outline: entity }
            | Upgrade { entity }
            | Replace { entity, .. }
            | Refit { entity, .. }
            | PlacePart { machine: entity, .. }
            | SetPart { machine: entity, .. }
            | Muffle { machine: entity, .. } => (Self::Building {}, Some(entity)),
            Remove { entity } | Steal { machine: entity } => (Self::TakingAway {}, Some(entity)),
            RemoveMany { .. } => (Self::TakingAway {}, None),
            SetRecipe { entity, .. }
            | SetSpeed { entity, .. }
            | SetRank { entity, .. }
            | SetFilter { entity, .. }
            | SetStoreLimit { entity, .. }
            | SetSignal { entity, .. }
            | Wire { to: entity, .. }
            | ResetPin { entity }
            | Teach { stand: entity, .. }
            | Wind { stand: entity, .. } => (Self::Working {}, Some(entity)),
            SetDoor { entity, .. } => (Self::Opening {}, Some(entity)),
            SetSwitch { entity, .. } | Release { entity } | Sluice { dam: entity, .. } => {
                (Self::Switching {}, Some(entity))
            }
            Take { entity, .. }
            | Put { entity, .. }
            | Sell { market: entity, .. }
            | Buy { market: entity, .. }
            | DeliverOrder { market: entity, .. }
            | GiveForWork { market: entity, .. }
            | RobCart { cart: entity }
            | RobStore { store: entity }
            | Quench { fire: entity } => (Self::Handling {}, Some(entity)),
            GiveForClock { .. } | TakeSpider { .. } | Coax { .. } | TurnHour { .. } => (Self::Handling {}, None),
            Pack { .. } => (Self::Handling {}, None),
            Unpack { chest, .. } => (Self::Handling {}, Some(chest)),
            TreatMate { .. } => (Self::Working {}, None),
            Mine { .. } | Chop { .. } => (Self::Gathering {}, None),
            CraftByHand { .. } => (Self::Crafting {}, None),
            Eat { .. } => (Self::Eating {}, None),
            DrinkWater {} => (Self::Drinking {}, None),
            Treat { .. } => (Self::Treating {}, None),
            Mount { entity } => (Self::Mounting {}, Some(entity)),
            Dismount {} => (Self::Dismounting {}, None),
            CallHorse {} => (Self::Whistling {}, None),
            // It is wound up by hand.
            Heel { hound } => (Self::Working {}, Some(hound)),
            Crank { machine, on: true } => (Self::Working {}, Some(machine)),
            Crank { .. } => return None,
            DropItems { .. } | DropPart {} | PickUpPart {} | PickUpFind { .. } => (Self::Stooping {}, None),
            Equip { .. } | Pocket { .. } => (Self::Dressing {}, None),
            Draw {} => (Self::Unsheathing {}, None),
            Sheathe {} => (Self::Sheathing {}, None),
            Forge { .. } | Mend { .. } => (Self::Smithing {}, None),
            BeatTool { structure, .. } => (Self::Smithing {}, Some(structure)),
            // Done with a word or on paper, or seen by itself, as walking, riding and fighting are.
            Move { .. }
            | Creep { .. }
            | Fight { .. }
            | Gear { .. }
            | StopCrafting {}
            | StopGathering {}
            | Grow {}
            | Arrange { .. }
            | SplitStack { .. }
            | SetCrest { .. }
            | SavePacking { .. }
            | Aim { .. }
            | SetLook { .. }
            | ChooseTrades { .. }
            | ChooseGuild { .. }
            | Guild { .. }
            | Refine { .. }
            // The world says how long somebody listens to a rod.
            | Ground { .. }
            | SetSkill { .. }
            | UseSkill {}
            | GiveForUnlock { .. }
            | GiveForStage { .. }
            | KeepDrawing { .. }
            | SetRoute { .. }
            | AssignCart { .. }
            | OfferTrade { .. }
            | DealOffer { .. }
            | DealAgree { .. }
            | DealEnd { .. }
            | GiveToCall { .. }
            | AcceptOrder { .. }
            | AskVillage { .. }
            | Mark { .. }
            | Unmark { .. }
            | SignUp { .. }
            | CancelSignUp {}
            | WakeAt { .. }
            // Nobody shall see where somebody digs, nor who steers one of these.
            | SteerSpider { .. }
            | DigCellar { .. }
            | UseHomingStone {}
            | Cross { .. }
            | Exit {} => return None,
        })
    }

    /// For how many ticks a single act shows: as long as its movement takes.
    pub fn takes(self) -> u64 {
        match self {
            Self::Opening {} | Self::Switching {} | Self::Dismounting {} => 22,
            Self::Mounting {} => 24,
            // The same for both: which of them it is, only the world knows.
            Self::Eating {} | Self::Drinking {} => 56,
            // The world says how long a wound takes; this is for where there is none.
            Self::Treating {} => 80,
            Self::Stooping {} => 30,
            Self::Dressing {} | Self::Smithing {} => 36,
            Self::Unsheathing {} => 16,
            Self::Sheathing {} => 22,
            Self::Whistling {} => 26,
            Self::Swinging {} => 13,
            Self::Shrinking {} => 26,
            _ => ONE_ACT_TICKS,
        }
    }

    /// For how many ticks a gesture shows. `None`: it is none, or lasts until something ends it.
    pub fn lasts(self) -> Option<u64> {
        let tenths = match self {
            Self::Waves {} | Self::Beckons {} | Self::Points {} => 26,
            Self::Cheers {} | Self::Claps {} => 34,
            Self::Nods {} | Self::ShakesHead {} => 18,
            Self::Bows {} => 24,
            _ => return None,
        };
        Some(tenths * 2)
    }

    /// Done with the whole body, so whoever walks off ends it.
    pub fn stands(self) -> bool {
        matches!(self, Self::Bows {} | Self::Dances {})
    }

    /// The number that the C interface gives it, too.
    pub fn number(self) -> u8 {
        self.to_bytes().first().copied().unwrap_or(0)
    }
}

/// What somebody wears: head, chest, stomach, left arm, right arm, left leg, right leg.
/// Written as one byte that says which there are, then those.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Worn(pub [Option<ItemId>; 7]);

impl Wire for Worn {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(self.0.iter().rev().fold(0, |bits, item| bits << 1 | u8::from(item.is_some())));
        self.0.iter().flatten().for_each(|item| item.put(out));
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        let bits = r.byte()?;
        if bits >= 1 << 7 {
            return Err(Bad::Value);
        }
        let mut new = Self::default();
        for (n, item) in new.0.iter_mut().enumerate() {
            if bits >> n & 1 == 1 {
                *item = Some(ItemId::get(r)?);
            }
        }
        Ok(new)
    }
}

wire_struct! {
    /// What one player does, holds and wears. Counts until the next one about them.
    #[derive(Copy)]
    pub struct BodyNews {
        pub player: PlayerId,
        pub doing: Doing,
        /// The tick at whose end it began to show.
        pub since: u64,
        /// Only something that the receiver was told about. It may be gone already.
        pub at: Option<EntityId>,
        pub in_hand: Option<ItemId>,
        pub worn: Worn,
        pub look: Look,
    }
}

impl BodyNews {
    /// Stands there with empty hands.
    pub fn nothing(player: PlayerId) -> Self {
        Self {
            player,
            doing: Doing::default(),
            since: 0,
            at: None,
            in_hand: None,
            worn: Worn::default(),
            look: Look::default(),
        }
    }
}

pub(crate) fn fits(step: u64, list: &[BodyNews]) -> bool {
    let good = |n: &BodyNews| {
        Look::from_bytes(n.look.bytes()).is_some() && n.since <= step / STEPS_PER_TICK && n.at != Some(EntityId(0))
    };
    list.len() <= MOST_NEWS && rising(list.iter().map(|n| n.player)) && list.iter().all(good)
}

impl ServerMessage {
    /// As many messages as the list needs. It is in the order of the players.
    pub fn doing(step: u64, list: Vec<BodyNews>) -> impl Iterator<Item = Self> {
        let pieces = split(list, MOST_NEWS, NEWS_BYTES - HEAD);
        pieces.into_iter().map(move |list| Self::Doing { step, list })
    }
}
