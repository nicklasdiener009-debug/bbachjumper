use crate::doing::good_look;
use crate::kinds::{messages, rising, split, HEAD};
use crate::{JoinCode, Swing, LARGEST_LOSSY, LONGEST_NAME_BYTES, MOST_POINTS};
use ff_api::{Axis, PlayerCommand, SiteId, TeamId};
use ff_base::{wire_struct, Bad, Pos, Reader, StateHash, Wire};
use ff_content::ItemId;

/// Commands in one message.
pub const MOST_COMMANDS: usize = 64;
/// Movement inputs in one message: one lost packet does no harm.
pub const LAST_MOVES: usize = 6;
const LONGEST_TOKEN: usize = 512;
/// No line of chat is longer.
pub const MOST_SAID_BYTES: usize = 480;
/// Nor is 40 ms of a voice larger.
pub const MOST_VOICE_BYTES: usize = 160;

/// In `Hello`: the team that the join code belongs to, or without a code one that nobody has founded.
pub const ANY_TEAM: TeamId = TeamId(u16::MAX - 1);

messages! {
    /// From client to server. Nothing in here is believed, it is only what somebody wants.
    pub enum ClientMessage {
        /// The first after the opening. The server decides whether name, team and token
        /// belong together. `run` is a random number that this program made when it started:
        /// two programs of one player must not take each other's answers for their own.
        /// `code` is for a new player in a team that has members already, else empty.
        /// `team` may be `ANY_TEAM`.
        1 Hello { name: String, team: TeamId, token: Token, run: u64, code: JoinCode } Reliable 1024;
        /// Wishes, each with its number. The numbers of a player rise by one, across all
        /// connections: the first new one comes after `Welcome::done`. Whoever comes back
        /// repeats everything that was not answered, with the same numbers, if
        /// `Welcome::same_run`. A number that was carried out before gets its old answer
        /// and is not carried out again.
        /// `PlayerCommand::Move`, `Creep` and `Fight` are refused here: they go through `Moves` and `Swings`.
        2 Commands { list: Vec<Numbered> } Reliable 32 * 1024;
        /// The last few movement inputs, oldest first. See `MoveInbox`. The largest one has
        /// 92 bytes.
        3 Moves { list: Vec<Move> } Lossy 128;
        /// "My copy of this site differs."
        4 RequestSite { site: SiteId } Reliable 8;
        /// `id` comes back in the `Pong`.
        5 Ping { id: u64 } Lossy 16;
        /// I leave.
        6 Bye {} Reliable 1;
        /// "What world is this?" At most once on a connection, before `Hello`.
        7 Ask {} Reliable 1;
        /// In place of `Moves` for whoever has a sword in the hand, or is about to have one. Both
        /// count the same steps, so each number is in one of the two.
        8 Swings { list: Vec<Swing> } Lossy 256;
        /// At home: whether this player wants to set off into a round now. `map` is the hash
        /// of the map of the rounds that the client has. It is not saved: whoever comes back
        /// says it again. `wants` is the kind of thing this player asks for out there, as the loot tables count them
        /// from 1, or 0.
        9 Ready { yes: bool, map: StateHash, wants: u8 } Reliable 32;
        /// A line of chat for the own team, at most `MOST_SAID_BYTES`. It is no part of the
        /// world: in no log and no save.
        10 Say { text: String } Reliable 1024;
        /// "Look here": shows the own team a place for a few seconds.
        11 Point { pos: Pos } Reliable 16;
        /// A gesture for all who see this player: one of `EMOTES`, counted from 1. 0 ends it. Or
        /// `SWINGS_AT_NOTHING`. It is no part of the world, as `Say`.
        12 Emote { kind: u8 } Reliable 8;
        /// 40 ms of what this player says, as Opus. `number` goes up by one with each and starts again after
        /// the largest. Empty: they stop talking for now. The server passes it on and never looks into it.
        13 Voice { number: u16, sound: Vec<u8> } Lossy 192;
        /// Whose voices the server shall send: of the own team, wherever they are, and of others nearby.
        /// Whoever lets no others in isn't heard by them either. Until it comes: only the own team.
        14 Hears { team: bool, others: bool } Reliable 8;
        /// "How does our factory stand?" The answer is `Overview`, a moment later. Asked again and again while
        /// that page is open.
        15 LookOver {} Reliable 1;
        /// This tool waits in the hand from now on, chosen from a quick slot. The server takes it only if it is one and
        /// lies in the bag. It is no part of the world, as `Emote`: gathering still takes the tool that fits.
        16 Holds { tool: ItemId } Reliable 8;
    }
}

wire_struct! {
    pub struct Numbered {
        pub number: u32,
        /// The number of the last movement of this connection that the player had made
        /// before, 0 for none. The two channels don't keep each other's order, so the
        /// server waits for that movement, but only for a moment.
        pub after: u32,
        pub command: PlayerCommand,
    }
}

wire_struct! {
    /// The movement input of one step.
    #[derive(Copy)]
    pub struct Move {
        /// Rises by one with each step, from 1 on each connection.
        pub number: u32,
        /// -127 to 127, relative to the view.
        pub right: i8,
        pub forward: i8,
        pub turn: u16,
        pub jump: bool,
        pub sprint: bool,
        pub crouch: bool,
        /// How far up the player looks, in steps of 3 degrees, -30 to 30. Only for others to
        /// see: it is no part of the command, so it is in no log and no save.
        pub look_up: i8,
    }
}

impl Move {
    /// What the simulation gets.
    pub fn command(&self) -> PlayerCommand {
        let Self { right, forward, turn, jump, sprint, crouch, .. } = *self;
        if crouch {
            return PlayerCommand::Creep { right: Axis::new(right), forward: Axis::new(forward), turn };
        }
        PlayerCommand::Move { right: Axis::new(right), forward: Axis::new(forward), turn, jump, sprint }
    }
}

/// Proves who somebody is. Never shown in a log.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(pub String);

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(hidden)")
    }
}

impl Wire for Token {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
    }
    fn get(r: &mut Reader) -> Result<Self, Bad> {
        Ok(Self(String::get(r)?))
    }
}

impl ClientMessage {
    /// As many messages as the commands need, in order.
    pub fn commands(list: Vec<Numbered>) -> impl Iterator<Item = Self> {
        split(list, MOST_COMMANDS, 32 * 1024 - HEAD).into_iter().map(|list| Self::Commands { list })
    }

    pub(crate) fn fits(&self) -> bool {
        match self {
            Self::Hello { name, token, code, .. } => {
                name.len() <= LONGEST_NAME_BYTES && token.0.len() <= LONGEST_TOKEN && code.fits()
            }
            Self::Commands { list } => {
                list.len() <= MOST_COMMANDS
                    && rising(list.iter().map(|c| c.number))
                    && list.iter().all(|c| match &c.command {
                        PlayerCommand::Move { .. } | PlayerCommand::Creep { .. } | PlayerCommand::Fight { .. } => false,
                        // Its two ends come on top of `via`.
                        PlayerCommand::PlaceLine { via, .. } => via.len() + 2 <= MOST_POINTS,
                        _ => true,
                    })
            }
            Self::Moves { list } => {
                (1..=LAST_MOVES).contains(&list.len())
                    && rising(list.iter().map(|m| m.number))
                    && list.iter().all(|m| m.right > i8::MIN && m.forward > i8::MIN && good_look(m.look_up))
            }
            Self::Swings { list } => {
                (1..=LAST_MOVES).contains(&list.len())
                    && rising(list.iter().map(|s| s.number))
                    && list.iter().all(Swing::possible)
            }
            Self::Say { text } => !text.is_empty() && text.len() <= MOST_SAID_BYTES,
            Self::Voice { sound, .. } => sound.len() <= crate::MOST_VOICE_BYTES,
            Self::Emote { kind } => usize::from(*kind) <= crate::EMOTES.len() || *kind == crate::SWINGS_AT_NOTHING,
            Self::RequestSite { .. }
            | Self::Ping { .. }
            | Self::Point { .. }
            | Self::Bye {}
            | Self::Ask {}
            | Self::LookOver {}
            | Self::Hears { .. }
            | Self::Holds { .. }
            | Self::Ready { .. } => true,
        }
    }
}

const _: () = assert!(128 <= LARGEST_LOSSY);
