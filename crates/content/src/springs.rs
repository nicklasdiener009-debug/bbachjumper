//! Which pieces have a spring, and what theirs comes to. The world and the client count the same way.
//! Numbers: `content/source/gear/wind.json`.

use crate::{Content, Stat, Worn};

/// What kind of spring a piece has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sprung {
    Gauntlet,
    Greaves,
    Crossbow,
    /// Any other piece with a springy heart.
    Heart,
}

impl Sprung {
    fn name(self) -> &'static str {
        match self {
            Self::Gauntlet => "gauntlet",
            Self::Greaves => "greaves",
            Self::Crossbow => "crossbow",
            Self::Heart => "heart",
        }
    }
}

/// The spring of one piece.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Spring {
    pub kind: Sprung,
    /// Turns when it is full, without the skill that winds it further.
    pub turns: u16,
    /// Steps of a 60th of a second to wind one turn by hand.
    pub wind_steps: u64,
    /// Steps after which a wound spring has run down by one turn.
    pub keep_steps: u64,
}

impl Content {
    /// What kind of spring is in this piece, if any.
    pub fn sprung(&self, piece: &Worn) -> Option<Sprung> {
        let pattern = self.gear.pattern(piece.item)?;
        match pattern.id.as_str() {
            "gauntlet" => return Some(Sprung::Gauntlet),
            "greaves" => return Some(Sprung::Greaves),
            "crossbow" => return Some(Sprung::Crossbow),
            _ => {}
        }
        let springy = self.gear.traits.iter().position(|t| t.id == "springy")?;
        let heart = pattern.sockets.iter().position(|s| s.takes == "heart")?;
        let part = self.gear.component(piece.works.parts[heart])?;
        part.gives.traits.iter().any(|(t, n)| usize::from(*t) == springy && *n > 0).then_some(Sprung::Heart)
    }

    /// The spring of this piece, with what its own parts make of it.
    pub fn spring(&self, piece: &Worn) -> Option<Spring> {
        let kind = self.sprung(piece)?;
        let own = self.sum(std::slice::from_ref(piece), 0).each.first().copied()?;
        let number = |id: String, else_: i64| self.balance.get(&id).copied().unwrap_or(else_).max(1);
        let with = |n: i64, stat: Stat| (n * (100 + i64::from(own[stat as usize])) / 100).max(1);
        let turns = with(number(format!("spring_turns_{}", kind.name()), 4), Stat::Charge).min(30) as u16;
        let wind_steps = with(number("wind_turn_ms".into(), 900) * 60 / 1000, Stat::Wind) as u64;
        let keep_steps = with(number("spring_keep_s".into(), 90) * 60, Stat::Keep) as u64;
        Some(Spring { kind, turns, wind_steps, keep_steps })
    }

    /// How fast somebody walks and runs who has this on their feet, in percent: sprint greaves push while wound.
    pub fn spring_run_pct(&self, piece: &Worn) -> u32 {
        let wound = piece.works.charge > 0 && self.sprung(piece) == Some(Sprung::Greaves);
        let pct = self.balance.get("greaves_run_pct").map_or(100, |n| (*n).clamp(100, 150));
        if wound {
            pct as u32
        } else {
            100
        }
    }
}
