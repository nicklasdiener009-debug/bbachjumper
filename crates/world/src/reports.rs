//! How the last raid hour went for each team: who came, whom they went to, what was lost, won and left behind.
//! Written along while the raid goes on; the server tells it once it is over.

use crate::World;
use ff_api::{BuildKind, EntityId, TeamId};
use ff_base::wire_struct;
use ff_building::Shape;
use ff_content::{ItemId, MachineId};
use ff_raids::KeyPart;
use std::collections::BTreeMap;

/// Lines in one list. What comes after them is not told.
pub const MOST_LINES: usize = 256;
/// Names of the other team that are kept.
pub const MOST_NAMES: usize = 8;
/// Raiders whose loot is told one by one, and lines for each.
pub const MOST_TAKERS: usize = 16;
pub const MOST_TAKEN: usize = 32;
/// Teams that stand for those of other worlds have no report.
const OWN_TEAMS: u16 = 1 << 15;

wire_struct! {
    /// One kind of goods. A key part has a line of its own.
    pub struct Taken {
        pub item: ItemId,
        pub amount: u64,
        pub part: bool,
        /// The own machine that a lost key part was pulled out of, and the tier it works at since.
        pub from: Option<(MachineId, u8)>,
    }
}

wire_struct! {
    /// A raider, and all that they got home with. A key part of theirs has the machine it came from.
    pub struct Taker { pub name: String, pub goods: Vec<Taken> }
}

wire_struct! {
    #[derive(Default)]
    pub struct RaidReport {
        pub hour: u32,
        /// The people of the team that raided this one, or none when nobody did. An empty list: a team of another
        /// world, of whom nobody has come yet.
        pub by: Option<Vec<String>>,
        /// The people of the team that this one raided. An empty list: a team of another world.
        pub at: Option<Vec<String>>,
        pub lost: Vec<Taken>,
        pub won: Vec<Taken>,
        /// What the own raiders had in their hands and didn't bring home.
        pub dropped: Vec<Taken>,
        pub walls_broken: u32,
    }
}

fn note(list: &mut Vec<Taken>, new: Taken) {
    if !new.part {
        if let Some(old) = list.iter_mut().find(|t| !t.part && t.item == new.item) {
            old.amount = old.amount.saturating_add(new.amount);
            return;
        }
    }
    if new.amount > 0 && list.len() < MOST_LINES {
        list.push(new);
    }
}

pub(crate) type Goods = BTreeMap<ItemId, u64>;

fn note_goods(list: &mut Vec<Taken>, goods: &Goods) {
    goods.iter().for_each(|(&item, &amount)| note(list, Taken { item, amount, part: false, from: None }));
}

fn one_part(item: ItemId, from: Option<(MachineId, u8)>) -> Taken {
    Taken { item, amount: 1, part: true, from }
}

impl World {
    /// Of the last raid hour in which this team was matched, also while it goes on.
    pub fn raid_report(&self, team: TeamId) -> Option<&RaidReport> {
        self.reports.get(&team)
    }

    /// What each raider got home with in that hour, in the order in which they first came home. Without what they lost
    /// on the way.
    pub fn raid_takers(&self, team: TeamId) -> &[Taker] {
        self.takers.get(&team).map_or(&[], |all| all)
    }

    fn report(&mut self, team: TeamId) -> Option<&mut RaidReport> {
        self.reports.get_mut(&team)
    }

    pub(crate) fn report_hour(&self, team: TeamId) -> Option<u32> {
        self.reports.get(&team).map(|r| r.hour)
    }

    /// A raid begins for this team. The first of an hour puts away the report of the one before.
    pub(crate) fn report_begins(&mut self, team: TeamId, hour: u32, raided: bool) {
        if team.0 >= OWN_TEAMS {
            return;
        }
        let report = self.reports.entry(team).or_default();
        if report.hour != hour {
            *report = RaidReport { hour, ..RaidReport::default() };
            self.deeds.walls.remove(&team);
            self.takers.remove(&team);
        }
        *(if raided { &mut report.by } else { &mut report.at }) = Some(vec![]);
    }

    /// Two teams of this world have met.
    pub(crate) fn report_names(&mut self, raiders: TeamId, raided: TeamId) {
        let people = |team| {
            let all = self.players.all().filter(|(_, p)| p.team == team);
            all.map(|(_, p)| p.name.clone()).take(MOST_NAMES).collect::<Vec<_>>()
        };
        let (they, we) = (people(raiders), people(raided));
        self.report(raided).into_iter().for_each(|r| r.by = Some(they.clone()));
        self.report(raiders).into_iter().for_each(|r| r.at = Some(we.clone()));
    }

    /// Somebody of another world has come to raid.
    pub(crate) fn report_guest(&mut self, raided: TeamId, name: &str) {
        let names = self.report(raided).and_then(|r| r.by.as_mut());
        if let Some(names) = names.filter(|n| n.len() < MOST_NAMES && !n.iter().any(|had| had == name)) {
            names.push(name.into());
        }
    }

    pub(crate) fn report_wall(&mut self, raided: TeamId) {
        self.tally_wall(raided);
        self.report(raided).into_iter().for_each(|r| r.walls_broken = r.walls_broken.saturating_add(1));
    }

    /// A raider got home with this.
    pub(crate) fn report_loot(
        &mut self,
        (raiders, name): (TeamId, String),
        raided: TeamId,
        sack: &Goods,
        part: Option<KeyPart>,
    ) {
        let from = part.and_then(|p| {
            let machine = EntityId(p.number as u32);
            let Shape::Block { kind: BuildKind::Machine { id }, .. } = self.building.get(machine)?.shape else {
                return None;
            };
            // Without its part it works like the tier below, so this is its tier now, counted from 1.
            Some((id, self.factory.view(&self.content, machine)?.tier))
        });
        if self.reports.contains_key(&raided) && (part.is_some() || !sack.is_empty()) {
            let all = self.takers.entry(raided).or_default();
            if all.iter().all(|t| t.name != name) && all.len() < MOST_TAKERS {
                all.push(Taker { name: name.clone(), goods: vec![] });
            }
            if let Some(taker) = all.iter_mut().find(|t| t.name == name) {
                part.into_iter().for_each(|p| note(&mut taker.goods, one_part(p.item, from)));
                note_goods(&mut taker.goods, sack);
                taker.goods.truncate(MOST_TAKEN);
            }
        }
        sack.iter().for_each(|(&item, &n)| self.tally_lost(raided, item, n));
        if let Some(p) = part {
            self.tally_lost(raided, p.item, 1);
        }
        if let Some(r) = self.report(raided) {
            part.into_iter().for_each(|p| note(&mut r.lost, one_part(p.item, from)));
            note_goods(&mut r.lost, sack);
        }
        if let Some(r) = self.report(raiders) {
            part.into_iter().for_each(|p| note(&mut r.won, one_part(p.item, None)));
            note_goods(&mut r.won, sack);
        }
    }

    /// Somebody came home from a raid in another world with so much more than they took along.
    pub(crate) fn report_gain(&mut self, team: TeamId, gain: Goods) {
        let (parts, sack): (Goods, Goods) = gain.into_iter().partition(|(item, _)| self.is_key_part(*item));
        let Some(r) = self.report(team) else { return };
        parts.into_keys().for_each(|item| note(&mut r.won, one_part(item, None)));
        note_goods(&mut r.won, &sack);
    }

    pub(crate) fn report_dropped(&mut self, raiders: TeamId, sack: &Goods) {
        self.report(raiders).into_iter().for_each(|r| note_goods(&mut r.dropped, sack));
    }

    /// A key part that was pulled out is in its machine again.
    pub(crate) fn report_part_back(&mut self, raiders: TeamId, item: ItemId) {
        self.report(raiders).into_iter().for_each(|r| note(&mut r.dropped, one_part(item, None)));
    }

    /// After loading. Teams never go, but a save may say anything.
    pub(crate) fn forget_unknown_reports(&mut self) {
        let (progress, content, reports) = (&self.progress, &self.content, &self.reports);
        self.takers.retain(|team, all| {
            let known = |t: &Taken| {
                content.item(t.item).is_some() && t.from.is_none_or(|(machine, _)| content.machine(machine).is_some())
            };
            let good = |t: &Taker| t.name.len() <= 4 * ff_api::LONGEST_NAME && t.goods.len() <= MOST_TAKEN;
            reports.contains_key(team)
                && all.len() <= MOST_TAKERS
                && all.iter().all(|t| good(t) && t.goods.iter().all(known))
        });
        self.reports.retain(|team, r| {
            let names =
                r.by.iter()
                    .chain(&r.at)
                    .all(|n| n.len() <= MOST_NAMES && n.iter().all(|name| name.len() <= 4 * ff_api::LONGEST_NAME));
            let lines = [&r.lost, &r.won, &r.dropped];
            let known = |t: &Taken| {
                content.item(t.item).is_some() && t.from.is_none_or(|(machine, _)| content.machine(machine).is_some())
            };
            progress.team(*team).is_some()
                && names
                && lines.into_iter().all(|list| list.len() <= MOST_LINES && list.iter().all(known))
        });
    }
}
