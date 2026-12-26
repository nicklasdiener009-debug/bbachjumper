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
        /// Uses a machine, chest, door or horse.
        3 Working {},
        4 Carrying {},
        5 Gathering {},
        6 Crafting {},
        /// From here on gestures, as somebody chose them. Hands that work go first.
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

impl Default for Doing {
    fn default() -> Self {
        Self::Idle {}
    }
}

impl Doing {
    /// What others see when this command is carried out, and at what. `None`: nothing.
    /// `Place` can't say yet what it will be at.
    pub fn of(command: &PlayerCommand) -> Option<(Self, Option<EntityId>)> {
        use PlayerCommand::*;
        Some(match *command {
            Place { .. } | PlaceLine { .. } => (Self::Building {}, None),
            // Mending is the hammer blow of building.
            Repair { structure } => (Self::Building {}, Some(structure)),
            Remove { entity } => (Self::TakingAway {}, Some(entity)),
            RemoveMany { .. } => (Self::TakingAway {}, None),
            SetRecipe { entity, .. }
            | SetSwitch { entity, .. }
            | SetSpeed { entity, .. }
            | SetRank { entity, .. }
            | SetFilter { entity, .. }
            | SetDoor { entity, .. }
            | ResetPin { entity }
            | Upgrade { entity }
            | Replace { entity, .. }
            | Refit { entity, .. }
            | Take { entity, .. }
            | Put { entity, .. }
            | Sell { market: entity, .. }
            | Buy { market: entity, .. }
            | AcceptOrder { market: entity, .. }
            | DeliverOrder { market: entity, .. }
            | AskVillage { store: entity, .. }
            | PlacePart { machine: entity, .. }
            | SetPart { machine: entity, .. }
            | OfferTrade { yard: entity, .. }
            | RobCart { cart: entity }
            | Quench { fire: entity }
            | Release { entity }
            | Raise { outline: entity }
            | RobStore { store: entity } => (Self::Working {}, Some(entity)),
            TakeSpider { .. } => (Self::Working {}, None),
            Mine { .. } | Chop { .. } => (Self::Gathering {}, None),
            CraftByHand { .. } => (Self::Crafting {}, None),
            // Made with a word or on paper, or seen by itself, as walking and riding are.
            Move { .. }
            | Creep { .. }
            | StopCrafting {}
            | Arrange { .. }
            | SetCrest { .. }
            | ChooseTrades { .. }
            | SetSkill { .. }
            | Eat { .. }
            | Treat { .. }
            | GiveForUnlock { .. }
            | GiveForStage { .. }
            | GiveForClock { .. }
            | KeepDrawing { .. }
            | SetRoute { .. }
            | AssignCart { .. }
            | Mark { .. }
            | Unmark { .. }
            | Mount { .. }
            | Dismount {}
            | CallHorse {}
            | Heel { .. }
            | Pocket { .. }
            | DropItems { .. }
            | UseSkill {}
            | ChooseGuild { .. }
            // Fighters are told apart, with their swords.
            | Draw {}
            | SetLook { .. }
            | Sheathe {}
            | Equip { .. }
            | Mend { .. }
            | Forge { .. }
            | Fight { .. } => return None,
            // No world carries these out yet. What they look like comes with the raids.
            SignUp { .. }
            | CancelSignUp {}
            | WakeAt { .. }
            // Nobody shall see where somebody digs, nor who steers one of these.
            | SteerSpider { .. }
            | DigCellar { .. }
            | Damage { .. }
            | Steal { .. }
            | DropPart {}
            | PickUpPart {}
            | Cross { .. }
            | Exit {}
            | BeatTool { .. }
            | UseHomingStone {} => return None,
        })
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
