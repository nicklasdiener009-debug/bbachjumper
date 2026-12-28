//! The guilds of a player and what they have made there: docs/plan/CALLINGS.md.

use crate::EntityId;
use ff_base::{wire_enum, wire_struct};
use ff_content::{Craft, Guild, Marks, GUILD_RANKS, WORKS_PER_RANK};

wire_struct! {
    /// What a player has made in one guild. It stays theirs when they leave the guild.
    #[derive(Copy)]
    pub struct Worked {
        pub guild: Guild,
        /// Every master work that they ever made, one bit for each: `3 * (rank - 1) + pick - 1`.
        pub made: u16,
        /// The ones in use, one of each rank.
        pub marks: Marks,
    }
}

impl Worked {
    pub fn has(&self, rank: u8, pick: u8) -> bool {
        bit(rank, pick).is_some_and(|b| self.made & b != 0)
    }

    pub fn is_possible(&self) -> bool {
        let all = u32::from(GUILD_RANKS * WORKS_PER_RANK);
        let used = |rank| self.marks.pick(rank).is_none_or(|pick| self.has(rank, pick));
        u32::from(self.made) >> all == 0 && self.made != 0 && (1..=GUILD_RANKS).all(used)
    }
}

fn bit(rank: u8, pick: u8) -> Option<u16> {
    let possible = (1..=GUILD_RANKS).contains(&rank) && (1..=WORKS_PER_RANK).contains(&pick);
    possible.then(|| 1 << (WORKS_PER_RANK * (rank - 1) + pick - 1))
}

wire_struct! {
    /// The guild of a player, the second one at their side, and what they have made in any.
    #[derive(Default)]
    pub struct Calling {
        pub main: Option<Guild>,
        pub side: Option<Guild>,
        /// By guild in rising order.
        pub works: Vec<Worked>,
        /// Whether they have had a second guild before: only the first one is free.
        pub sided: bool,
    }
}

impl Calling {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn worked(&self, guild: Guild) -> Option<&Worked> {
        self.works.iter().find(|w| w.guild == guild)
    }

    /// The master works in use in one guild.
    pub fn marks(&self, guild: Guild) -> Marks {
        self.worked(guild).map_or(Marks::default(), |w| w.marks)
    }

    /// The crafts that this player has now, the main one first. The guild at the side counts only to that rank.
    pub fn crafts(&self, side_rank: u8) -> impl Iterator<Item = Craft> + '_ {
        let of = |guild, rank| Craft { guild, marks: self.marks(guild).up_to(rank) };
        let side = self.side.map(move |g| of(g, side_rank));
        self.main.map(move |g| of(g, GUILD_RANKS)).into_iter().chain(side)
    }

    /// Notes a master work as made and in use. `false` when the ranks before it are not filled.
    pub fn use_work(&mut self, guild: Guild, rank: u8, pick: u8) -> bool {
        let (Some(marks), Some(bit)) = (self.marks(guild).with(rank, pick), bit(rank, pick)) else { return false };
        match self.works.iter_mut().find(|w| w.guild == guild) {
            Some(w) => (w.made, w.marks) = (w.made | bit, marks),
            None => {
                self.works.push(Worked { guild, made: bit, marks });
                self.works.sort_by_key(|w| w.guild);
            }
        }
        true
    }

    pub fn is_possible(&self) -> bool {
        self.works.iter().all(Worked::is_possible)
            && self.works.windows(2).all(|w| w[0].guild < w[1].guild)
            && (self.side.is_none() || self.sided && self.main.is_some() && self.side != self.main)
    }
}

wire_enum! {
    pub enum GuildAct {
        /// Takes a second guild to the side of the first, or lets it go. The first time is free; changing over takes that
        /// guild's price out of the bag.
        1 Side { guild: Option<Guild> },
        /// Makes a master work out of goods from the bag and puts it in use, or puts one in use that was made before.
        2 Work { guild: Guild, rank: u8, pick: u8 },
        /// Lends a hand to a machine near by that is of an own craft: it works faster for a while.
        3 LendHand { machine: EntityId },
    }
}
