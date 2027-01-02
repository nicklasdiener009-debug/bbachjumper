//! What a team has on its map beside what it built: the marks its players set, and the places
//! it has found by going there.

use crate::World;
use ff_api::{EntityId, Refusal, TeamId, MARK_KINDS, MOST_MARKS};
use ff_base::{wire_struct, Pos, STEPS_PER_SECOND};
use std::collections::{BTreeMap, BTreeSet};

/// Who comes this close to a place has found it (starting value).
const FOUND_MM: u64 = 80_000;
/// A team remembers no more places, so that they always fit into one message.
const MOST_FOUND: usize = 1024;
/// Places that everybody knows of from the start, so there is nothing to find.
const KNOWN: [&str; 3] = ["town", "visitor_gate", "raid_camp"];
/// Those, and the villages that every map shows: nobody needs a survey map for them.
const EVERYBODY_KNOWS: [&str; 4] = ["town", "visitor_gate", "raid_camp", "village"];

wire_struct! {
    #[derive(Copy)]
    pub struct Mark { pub id: EntityId, pub x: i32, pub z: i32, pub kind: u8 }
}

wire_struct! {
    #[derive(Default)]
    pub struct TeamMarks {
        /// In the order in which they were set.
        pub marks: Vec<Mark>,
        /// Where the found places lie, x and z.
        pub found: BTreeSet<(i32, i32)>,
    }
}

pub(crate) type Marks = BTreeMap<TeamId, TeamMarks>;

impl World {
    pub fn team_marks(&self, team: TeamId) -> Option<&TeamMarks> {
        self.marks.get(&team)
    }

    pub(crate) fn set_mark(&mut self, team: TeamId, x: i32, z: i32, kind: u8) -> Result<(), Refusal> {
        if kind >= MARK_KINDS || !self.on_land(x, z) {
            return Err(Refusal::Invalid {});
        }
        if self.marks.get(&team).is_some_and(|t| t.marks.len() >= MOST_MARKS) {
            return Err(Refusal::NoRoom {});
        }
        let id = EntityId(self.next_entity);
        self.next_entity += 1;
        self.marks.entry(team).or_default().marks.push(Mark { id, x, z, kind });
        Ok(())
    }

    pub(crate) fn unmark(&mut self, team: TeamId, mark: EntityId) -> Result<(), Refusal> {
        let marks = &mut self.marks.get_mut(&team).ok_or(Refusal::NoSuchThing {})?.marks;
        let at = marks.iter().position(|m| m.id == mark).ok_or(Refusal::NoSuchThing {})?;
        marks.remove(at);
        Ok(())
    }

    fn on_land(&self, x: i32, z: i32) -> bool {
        let edge = self.map.land().corner_mm().saturating_neg();
        (-edge..=edge).contains(&x) && (-edge..=edge).contains(&z)
    }

    /// Once a second: what somebody who is there has come close to.
    pub(crate) fn find_places(&mut self) {
        if !self.step.is_multiple_of(STEPS_PER_SECOND) {
            return;
        }
        // A length of the landscape, whoever looks.
        let reach = FOUND_MM * self.map.scale().unsigned_abs() as u64;
        let mut seen = Vec::new();
        for place in self.map.places().iter().filter(|p| !KNOWN.contains(&p.kind.as_str())) {
            let at = (place.x, place.z);
            for (_, p) in self.players.all().filter(|(_, p)| p.here && !p.put_away) {
                let flat = Pos::new(place.x, p.pos.y, place.z);
                if p.pos.within(flat, reach) {
                    let found = &mut self.marks.entry(p.team).or_default().found;
                    if found.len() < MOST_FOUND {
                        found.insert(at);
                    }
                    seen.push((p.team, at));
                }
            }
        }
        for (team, at) in seen {
            self.saw_place(team, at);
        }
        self.look_at_traces();
    }

    /// Puts the nearest places that the team does not know yet on its map. Says how many.
    pub(crate) fn show_places(&mut self, team: TeamId, most: usize) -> u8 {
        let home = self.map.start(team);
        let known = self.marks.get(&team).map(|m| &m.found);
        let unknown = |p: &&ff_terrain::Place| {
            !EVERYBODY_KNOWS.contains(&p.kind.as_str()) && known.is_none_or(|k| !k.contains(&(p.x, p.z)))
        };
        let mut all: Vec<(u64, (i32, i32))> = (self.map.places().iter().filter(unknown))
            .map(|p| (Pos::new(p.x, home.y, p.z).distance(home), (p.x, p.z)))
            .collect();
        all.sort_unstable();
        all.dedup();
        let room = MOST_FOUND.saturating_sub(known.map_or(0, BTreeSet::len));
        all.truncate(most.min(room).min(usize::from(u8::MAX)));
        if !all.is_empty() {
            self.marks.entry(team).or_default().found.extend(all.iter().map(|p| p.1));
        }
        all.len() as u8
    }

    /// For a save: marks only of teams that exist, on the land, and numbers already given out.
    pub(crate) fn marks_fit(&self) -> bool {
        self.marks.iter().all(|(team, t)| {
            self.progress.team(*team).is_some()
                && t.marks.len() <= MOST_MARKS
                && t.found.len() <= MOST_FOUND
                && t.marks.iter().all(|m| m.kind < MARK_KINDS && m.id.0 < self.next_entity && self.on_land(m.x, m.z))
        })
    }
}
