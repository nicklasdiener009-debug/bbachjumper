//! Chat and pointing. Both only pass through the server, to the team of who sent them: they
//! are no part of the world, so they are in no log and no save.

use crate::game::Game;
use ff_api::PlayerId;
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_protocol::ServerMessage;
use std::collections::VecDeque;

/// So many lines and places may come at once, then one a second.
const AT_ONCE: u64 = 5;
const LATELY: usize = 10;
/// Nobody points at what is farther from them than this.
const FARTHEST_MM: u64 = 500_000;

#[derive(Default)]
pub struct Talk {
    /// The step up to which what was sent is paid for.
    paid_to: u64,
    /// The last lines they said, the newest last, for a report about them.
    lately: VecDeque<String>,
}

impl Talk {
    pub fn may(&mut self, now: u64) -> bool {
        let from = self.paid_to.max(now);
        if from >= now + AT_ONCE * STEPS_PER_SECOND {
            return false;
        }
        self.paid_to = from + STEPS_PER_SECOND;
        true
    }

    /// `None`: nothing to tell anybody.
    pub fn said(&mut self, now: u64, player: PlayerId, name: &str, text: &str) -> Option<ServerMessage> {
        let text: String = text.chars().filter(|c| shows(*c)).collect();
        let text = text.trim();
        if text.is_empty() || !self.may(now) {
            return None;
        }
        self.lately.push_back(text.into());
        if self.lately.len() > LATELY {
            self.lately.pop_front();
        }
        Some(ServerMessage::Said { player, name: name.into(), text: text.into() })
    }

    pub fn lately(&self) -> impl Iterator<Item = &str> {
        self.lately.iter().map(String::as_str)
    }

    pub fn pointed(&mut self, now: u64, game: &Game, player: PlayerId, name: &str, pos: Pos) -> Option<ServerMessage> {
        let at = game.world.players().get(player)?.pos;
        (at.within(pos, FARTHEST_MM) && self.may(now)).then(|| ServerMessage::Pointed {
            player,
            name: name.into(),
            pos,
        })
    }
}

/// No line breaks, and no signs that turn the writing around or can't be seen.
fn shows(c: char) -> bool {
    !(c.is_control()
        || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_lines_at_once_and_then_one_a_second() {
        let mut talk = Talk::default();
        assert_eq!((0..20).filter(|_| talk.may(1000)).count(), 5);
        assert!(talk.may(1000 + STEPS_PER_SECOND));
        assert!(!talk.may(1000 + STEPS_PER_SECOND));
    }
}
