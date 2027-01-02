//! The team's shelf of blueprints: texts that a player put there for the others. The world keeps
//! them as they are; only the hands of a client can read one.

use crate::World;
use ff_api::{Refusal, TeamId, LONGEST_BLUEPRINT_NAME, LONGEST_TEAM_BLUEPRINT, MOST_TEAM_BLUEPRINTS};
use std::collections::BTreeMap;

/// By name, so that putting one there again replaces it.
pub(crate) type Shelves = BTreeMap<TeamId, BTreeMap<String, String>>;

impl World {
    pub fn team_blueprints(&self, team: TeamId) -> impl Iterator<Item = (&String, &String)> {
        self.shelves.get(&team).into_iter().flatten()
    }

    pub(crate) fn share_blueprint(&mut self, team: TeamId, name: &str, text: &str) -> Result<(), Refusal> {
        if !blueprint_fits(name, text) {
            return Err(Refusal::Invalid {});
        }
        let full = |s: &BTreeMap<String, String>| s.len() >= MOST_TEAM_BLUEPRINTS && !s.contains_key(name);
        if self.shelves.get(&team).is_some_and(full) {
            return Err(Refusal::NoRoom {});
        }
        self.shelves.entry(team).or_default().insert(name.to_owned(), text.to_owned());
        Ok(())
    }

    /// Anybody of the team may take one down.
    pub(crate) fn drop_blueprint(&mut self, team: TeamId, name: &str) -> Result<(), Refusal> {
        let shelf = self.shelves.get_mut(&team).ok_or(Refusal::NoSuchThing {})?;
        shelf.remove(name).ok_or(Refusal::NoSuchThing {})?;
        if shelf.is_empty() {
            self.shelves.remove(&team);
        }
        Ok(())
    }

    /// For a loaded save.
    pub(crate) fn shelves_fit(&self) -> bool {
        self.shelves.values().all(|s| s.len() <= MOST_TEAM_BLUEPRINTS && s.iter().all(|(n, t)| blueprint_fits(n, t)))
    }
}

/// A name that a screen can show, and a text of no more than a message holds.
fn blueprint_fits(name: &str, text: &str) -> bool {
    let named = !name.is_empty() && name.len() <= LONGEST_BLUEPRINT_NAME && !name.chars().any(char::is_control);
    let plain = !text.chars().any(|c| c.is_control() && c != '\n');
    named && plain && !text.is_empty() && text.len() <= LONGEST_TEAM_BLUEPRINT
}
