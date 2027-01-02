//! Tells the lessons what a team does, and looks once a second which tasks are done by that.

use crate::World;
use ff_api::{EntityId, PlayerId, SiteId, TeamId};
use ff_base::TICKS_PER_SECOND;
use ff_building::Kind;
use ff_content::{Condition, ItemId, Machine, MachineId, MachineKind, RecipeId};
use ff_progress::{LessonLook, Work};
use std::collections::BTreeMap;

impl World {
    pub(crate) fn learn_by_hand(&mut self, player: PlayerId, recipe: RecipeId) {
        if let Some(team) = self.players.get(player).map(|p| p.team) {
            // A player's team always has progress.
            let _ = self.progress.note(&self.content, team, Work::Hand { recipe, runs: 1 });
        }
    }

    /// After each tick of the factories.
    pub(crate) fn learn(&mut self) {
        for (site, (team, _)) in &self.sites.held {
            if self.progress.learns(&self.content, *team) {
                for (machine, recipe, runs) in self.factory.finished(*site) {
                    let _ = self.progress.note(&self.content, *team, Work::Machine { machine, recipe, runs });
                }
            }
        }
        // Teams take turns, so that no tick has all the work.
        let now = self.tick();
        let due = |t: &TeamId| (now + u64::from(t.0)).is_multiple_of(TICKS_PER_SECOND);
        let teams: Vec<TeamId> = self.progress.teams().filter(due).collect();
        for team in teams {
            if self.progress.learns(&self.content, team) {
                let asked: Vec<Condition> = self
                    .progress
                    .lessons(&self.content, team)
                    .flat_map(|lesson| self.open_conditions(&lesson).cloned().collect::<Vec<_>>())
                    .collect();
                let items = self.items_of(team, &asked);
                let mut progress = std::mem::take(&mut self.progress);
                // Each question once: some go through the whole factory, and they are asked twice.
                let known: Vec<bool> = asked.iter().map(|c| self.holds(team, &items, c)).collect();
                let holds = |c: &Condition| {
                    let at = asked.iter().position(|a| a == c);
                    at.map_or_else(|| self.holds(team, &items, c), |i| known[i])
                };
                // Ticked tasks are part of what the team is told about its progress.
                let _ = progress.look(&self.content, team, holds);
                let open: Vec<_> = progress.lessons(&self.content, team).collect();
                let truths: Vec<(_, Vec<bool>)> = open
                    .iter()
                    .map(|lesson| (lesson.unlock, self.open_conditions(lesson).map(holds).collect()))
                    .collect();
                self.progress = progress;
                for (unlock, truths) in truths {
                    self.seen_true.insert((team, unlock), truths);
                }
            }
        }
    }

    fn open_conditions(&self, lesson: &LessonLook) -> impl Iterator<Item = &Condition> {
        let tasks = self.content.unlock(lesson.unlock).map_or(&[][..], |u| &u.tasks);
        let done = lesson.done;
        tasks.iter().enumerate().filter(move |(i, _)| done & (1 << i) == 0).flat_map(|(_, t)| t)
    }

    /// The lessons a team has begun, for showing them. `have` is 1 for everything else that was
    /// true when it was last looked at.
    pub fn lessons(&self, team: TeamId) -> impl Iterator<Item = LessonLook> + '_ {
        self.progress.lessons(&self.content, team).map(move |mut lesson| {
            // A task that was done since then has taken its conditions away.
            let truths = self.seen_true.get(&(team, lesson.unlock)).filter(|t| t.len() == lesson.have.len());
            for (have, truth) in lesson.have.iter_mut().zip(truths.into_iter().flatten()) {
                *have = (*have).max(u32::from(*truth));
            }
            lesson
        })
    }

    /// How much a team has in all bags and chests of the items that its open tasks ask for.
    fn items_of(&self, team: TeamId, asked: &[Condition]) -> BTreeMap<ItemId, u32> {
        let hold = |c: &Condition| match c {
            Condition::Hold { item, .. } => Some((*item, 0)),
            _ => None,
        };
        let mut items: BTreeMap<ItemId, u32> = asked.iter().filter_map(hold).collect();
        if items.is_empty() {
            return items;
        }
        let mut add = |item: ItemId, amount: u32| {
            if let Some(sum) = items.get_mut(&item) {
                *sum = sum.saturating_add(amount);
            }
        };
        for (_, player) in self.players.all().filter(|(_, p)| p.team == team) {
            player.bag.slots().iter().flatten().for_each(|s| add(s.item, s.amount));
        }
        let chests = self.content.machines.iter().zip(0..).filter(|(m, _)| m.kind == MachineKind::Storage);
        for (site, chest) in chests.flat_map(|(_, id)| self.machines_of(team, MachineId(id))) {
            self.factory.each_inside(&self.content, site, chest, &mut add);
        }
        items
    }

    /// All kinds that give force.
    fn drives(&self) -> impl Iterator<Item = (MachineId, &Machine)> {
        let kinds = self.content.machines.iter().zip(0..);
        kinds.filter(|(m, _)| m.kind == MachineKind::Generator).map(|(m, id)| (MachineId(id), m))
    }

    fn machines_of(&self, team: TeamId, kind: MachineId) -> impl Iterator<Item = (SiteId, EntityId)> + '_ {
        self.building.of_team(team, Kind::Machine(kind)).filter_map(|e| Some((self.building.get(e)?.site, e)))
    }

    /// Is it true now? Of what is counted since the lesson began the progress knows itself.
    fn holds(&self, team: TeamId, items: &BTreeMap<ItemId, u32>, condition: &Condition) -> bool {
        match condition {
            Condition::Hold { item, amount } => items.get(item).is_some_and(|n| *n > 0 && n >= amount),
            Condition::Build { machine, amount } => {
                self.building.of_team(team, Kind::Machine(*machine)).len() as u64 >= u64::from(*amount)
            }
            Condition::Feed { machine, item } => self.machines_of(team, *machine).any(|(site, entity)| {
                let mut found = false;
                self.factory.each_inside(&self.content, site, entity, |i, _| found |= i == *item);
                found
            }),
            Condition::Join { from, to } => self.building.leads(&self.content, team, *from, to),
            Condition::Drive { amount, .. } => {
                let mut ready = 0;
                for (kind, m) in self.drives() {
                    for (site, entity) in self.machines_of(team, kind) {
                        let mut fed = m.fuels.is_empty();
                        self.factory.each_inside(&self.content, site, entity, |i, _| {
                            fed |= m.fuels.iter().any(|f| f.item == i);
                        });
                        ready += u32::from(fed);
                    }
                }
                ready >= *amount
            }
            Condition::Driven { machine, .. } => {
                self.drives().any(|(kind, _)| self.building.leads(&self.content, team, kind, &[*machine]))
            }
            Condition::Make { .. } | Condition::ByHand { .. } | Condition::Run { .. } => false,
        }
    }
}

/// Only linked by tests. Bulk supplies never count as work towards a lesson.
#[cfg(feature = "campaign-test")]
impl World {
    pub fn stock_bag(&mut self, player: PlayerId, stacks: &[ff_api::Stack]) {
        let bag = self.players.bag_mut(player).unwrap();
        let mut next = ff_players::Bag::new(bag.slots().len() as u16);
        next.add(&self.content, stacks).unwrap();
        *bag = next;
    }

    pub fn stock_tank(&mut self, tank: EntityId, item: ItemId) {
        assert_eq!(self.content.item(item).unwrap().form, ff_content::Form::Liquid);
        self.factory.stock_tank(tank, item);
    }
}
