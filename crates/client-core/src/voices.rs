//! Who speaks and what came of it. The sound itself passes through unread: `ff-voice` makes it and
//! plays it, and this is only what lies between that and the line.

use ff_api::PlayerId;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Whoever was silent for so long doesn't speak any more.
const SPOKE_US: u64 = 300_000;
/// Pieces that wait for the one who plays them. Without sound nobody takes them.
const MOST_PIECES: usize = 128;
/// Those heard lately are remembered, so that they can be muted after they said something.
const MOST_SPEAKERS: usize = 12;
/// Muted names that are kept, and how much of their file is read.
const MOST_MUTED: usize = 200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Speaker {
    pub player: PlayerId,
    /// On the same map, so that `player` is one of [`Client::others`](crate::Client::others) when in sight.
    pub here: bool,
    /// Of the own team.
    pub mate: bool,
    /// Empty until it was told. Another computer's words.
    pub name: String,
    /// Microseconds since their last piece.
    pub age_us: u64,
}

impl Speaker {
    pub fn speaks(&self) -> bool {
        self.age_us < SPOKE_US
    }

    fn is(&self, player: PlayerId, here: bool, mate: bool) -> bool {
        (self.player, self.here, self.mate) == (player, here, mate)
    }
}

/// 40 ms of a voice, or that they stopped if `sound` is empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoicePiece {
    pub player: PlayerId,
    pub here: bool,
    pub mate: bool,
    pub number: u16,
    pub sound: Vec<u8>,
}

#[derive(Default)]
pub struct Voices {
    /// The latest first.
    pub speakers: Vec<Speaker>,
    pub pieces: Vec<VoicePiece>,
    /// By name, because numbers are different on other maps. In small letters.
    muted: BTreeSet<String>,
    /// Where the muted names are kept, one a line.
    file: Option<PathBuf>,
    /// Since the own last piece.
    pub own_us: Option<u64>,
    /// The player talks, and the microphone gives nothing.
    pub deaf: bool,
}

impl Voices {
    pub fn came(&mut self, name: String, piece: VoicePiece) {
        let VoicePiece { player, here, mate, .. } = piece;
        let mut who = match self.speakers.iter().position(|s| s.is(player, here, mate)) {
            // Another one with the same number took their place.
            Some(n) if name.is_empty() || self.speakers[n].name.is_empty() || self.speakers[n].name == name => {
                self.speakers.remove(n)
            }
            _ => Speaker { player, here, mate, name: String::new(), age_us: 0 },
        };
        if !name.is_empty() {
            // They went to another map, or came back.
            self.speakers.retain(|s| s.name != name && !s.is(player, here, mate));
            who.name = name;
        }
        // Somebody unknown may be one of those who are muted, until the name is told.
        let unsure = who.name.is_empty() && !self.muted.is_empty();
        let muted = unsure || self.is_muted(&who.name);
        // Silence is no news of somebody who speaks.
        who.age_us = if piece.sound.is_empty() || muted { SPOKE_US } else { 0 };
        self.speakers.insert(0, who);
        self.speakers.truncate(MOST_SPEAKERS);
        if !muted && self.pieces.len() < MOST_PIECES {
            self.pieces.push(piece);
        }
    }

    pub fn pass(&mut self, us: u64) {
        for s in &mut self.speakers {
            s.age_us = s.age_us.saturating_add(us);
        }
        self.own_us = self.own_us.map(|age| age + us).filter(|age| *age < SPOKE_US);
    }

    pub fn mute(&mut self, name: &str, yes: bool) {
        let name = name.to_lowercase();
        if yes && !name.is_empty() && !name.contains('\n') && self.muted.len() < MOST_MUTED {
            self.muted.insert(name);
        } else if !yes {
            self.muted.remove(&name);
        }
        let Some(file) = &self.file else { return };
        let all: String = self.muted.iter().map(|n| format!("{n}\n")).collect();
        if let Err(e) = std::fs::write(file, all) {
            eprintln!("{}: {e}", file.display());
        }
    }

    pub fn is_muted(&self, name: &str) -> bool {
        self.muted.contains(&name.to_lowercase())
    }

    /// Reads who was muted before, and notes every change there from now on.
    pub fn keep_in(&mut self, file: PathBuf) {
        let kept = std::fs::read_to_string(&file).unwrap_or_default();
        self.muted.extend(kept.lines().filter(|n| !n.is_empty()).take(MOST_MUTED).map(str::to_lowercase));
        self.file = Some(file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(player: u32, here: bool, n: u16) -> VoicePiece {
        VoicePiece { player: PlayerId(player), here, mate: true, number: n, sound: vec![1] }
    }

    #[test]
    fn a_name_told_once_stays_and_can_be_muted() {
        let mut v = Voices::default();
        v.came("Ada".into(), says(1, true, 1));
        v.came(String::new(), says(1, true, 2));
        assert_eq!((v.speakers.len(), v.speakers[0].name.as_str(), v.pieces.len()), (1, "Ada", 2));
        assert!(v.speakers[0].speaks());
        v.pass(SPOKE_US);
        assert!(!v.speakers[0].speaks());
        v.mute("Ada", true);
        v.came(String::new(), says(1, true, 3));
        assert_eq!((v.pieces.len(), v.speakers[0].speaks()), (2, false));
        // In a round she has another number, and is still muted.
        v.came("Ada".into(), says(7, false, 4));
        assert_eq!((v.pieces.len(), v.speakers.len()), (2, 1));
        // Nobody knows yet who this is, so it could be her.
        v.came(String::new(), says(9, true, 1));
        assert_eq!(v.pieces.len(), 2);
        // Somebody else gets her old number.
        v.came("Bo".into(), says(7, false, 5));
        assert_eq!((v.pieces.len(), v.speakers[0].name.as_str()), (3, "Bo"));
        v.mute("Ada", false);
        v.came("Ada".into(), says(1, true, 6));
        assert_eq!(v.pieces.len(), 4);
    }

    #[test]
    fn muted_names_are_there_again() {
        let file = std::env::temp_dir().join(format!("ff-muted-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut v = Voices::default();
        v.keep_in(file.clone());
        v.mute("Big Bo", true);
        let mut again = Voices::default();
        again.keep_in(file.clone());
        assert!(again.is_muted("big bo") && !again.is_muted("Ada"));
        again.mute("BIG BO", false);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "");
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn nobody_fills_the_memory() {
        let mut v = Voices::default();
        for n in 0..1000 {
            v.came(format!("{n}"), says(n, true, 1));
        }
        assert_eq!((v.speakers.len(), v.pieces.len()), (MOST_SPEAKERS, MOST_PIECES));
    }
}
