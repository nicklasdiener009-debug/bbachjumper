//! The tasks of the lessons. A done task stays done, also when the goods are spent.

use crate::team::Counts;
use crate::Done;
use ff_base::{Bad, Reader, Wire};
use ff_content::{Condition, Content, ItemId, MachineId, RecipeId, UnlockId};
use std::collections::{BTreeMap, BTreeSet};

/// Runs of a recipe that just finished.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Work {
    Machine { machine: MachineId, recipe: RecipeId, runs: u32 },
    Hand { recipe: RecipeId, runs: u32 },
}

/// How far a team is with one lesson.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LessonLook {
    pub unlock: UnlockId,
    /// One bit per task.
    pub done: u32,
    /// For each condition of the open tasks, in order: how many were made, or runs finished,
    /// since the lesson began. Never more than it takes. 0 for what isn't counted like that.
    pub have: Vec<u32>,
}

/// One lesson of a team.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
struct Lesson {
    /// One bit per task, by its place in the list: content may only add tasks at the end.
    done: u32,
    /// Since the lesson began. Empty once all its tasks are done.
    made: Counts,
    by_hand: Counts,
    runs: BTreeMap<(MachineId, RecipeId), u32>,
}

fn add<K: Ord>(to: &mut BTreeMap<K, u32>, key: K, n: u32) {
    let sum = to.entry(key).or_default();
    *sum = sum.saturating_add(n);
}

/// The bits of so many tasks.
fn all(tasks: usize) -> u32 {
    u32::MAX.checked_shr(32u32.saturating_sub(tasks as u32)).unwrap_or(0)
}

impl Lesson {
    fn counted(&self, c: &Condition) -> Option<bool> {
        self.count(c).map(|(have, want)| have >= want)
    }

    /// How many there are since the lesson began, and how many it takes.
    fn count(&self, c: &Condition) -> Option<(u32, u32)> {
        let reached = |have: Option<&u32>, want: u32| Some((have.copied().unwrap_or(0), want));
        match c {
            Condition::Make { item, amount } => reached(self.made.get(item), *amount),
            Condition::ByHand { item, amount } => reached(self.by_hand.get(item), *amount),
            Condition::Run { machine, recipe, runs } => reached(self.runs.get(&(*machine, *recipe)), *runs),
            Condition::Hold { .. }
            | Condition::Build { .. }
            | Condition::Join { .. }
            | Condition::Feed { .. }
            | Condition::Drive { .. }
            | Condition::Driven { .. } => None,
        }
    }

    /// Counts are only kept for what an open task asks.
    fn forget(&mut self, tasks: &[Vec<Condition>]) {
        let done = self.done;
        let open = || tasks.iter().enumerate().filter(|(i, _)| done & (1 << i) == 0).flat_map(|(_, t)| t);
        self.made.retain(|i, _| open().any(|c| matches!(c, Condition::Make { item, .. } if item == i)));
        self.by_hand.retain(|i, _| open().any(|c| matches!(c, Condition::ByHand { item, .. } if item == i)));
        let asks =
            |c: &Condition, m, r| matches!(c, Condition::Run { machine, recipe, .. } if (*machine, *recipe) == (m, r));
        self.runs.retain(|(m, r), _| open().any(|c| asks(c, *m, *r)));
    }
}

/// The lessons a team has begun. A lesson begins when its unlock is reached.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub(crate) struct Lessons(BTreeMap<UnlockId, Lesson>);

impl Lessons {
    pub fn is_done(&self, unlock: UnlockId, task: u8) -> bool {
        self.0.get(&unlock).is_some_and(|l| l.done.checked_shr(task.into()).unwrap_or(0) & 1 == 1)
    }

    fn open<'a>(
        &'a mut self,
        content: &'a Content,
    ) -> impl Iterator<Item = (UnlockId, &'a mut Lesson, &'a [Vec<Condition>])> {
        let known = self.0.iter_mut().filter_map(|(u, l)| Some((*u, l, content.unlock(*u)?.tasks.as_slice())));
        known.filter(|(_, l, tasks)| l.done != all(tasks.len()))
    }

    pub fn is_open(&self, content: &Content) -> bool {
        let tasks = |u: &UnlockId| content.unlock(*u).map_or(0, |u| u.tasks.len());
        self.0.iter().any(|(u, l)| l.done != all(tasks(u)))
    }

    pub fn look_at<'a>(&'a self, content: &'a Content) -> impl Iterator<Item = LessonLook> + 'a {
        self.0.iter().filter_map(|(unlock, l)| {
            let tasks = &content.unlock(*unlock)?.tasks;
            let open = tasks.iter().enumerate().filter(|(i, _)| l.done & (1 << i) == 0).flat_map(|(_, t)| t);
            let have = open.map(|c| l.count(c).map_or(0, |(have, want)| have.min(want)));
            Some(LessonLook { unlock: *unlock, done: l.done, have: have.collect() })
        })
    }

    pub fn begin(&mut self, content: &Content, unlock: UnlockId) {
        if content.unlock(unlock).is_some_and(|u| !u.tasks.is_empty()) {
            self.0.entry(unlock).or_default();
        }
    }

    pub fn note(&mut self, content: &Content, work: Work) {
        let (Work::Machine { recipe, runs, .. } | Work::Hand { recipe, runs }) = work;
        if runs == 0 {
            return;
        }
        let Some(made) = content.recipe(recipe).map(|r| &r.outputs) else { return };
        for (_, lesson, tasks) in self.open(content) {
            for (item, n) in made {
                let n = n.saturating_mul(runs);
                add(&mut lesson.made, *item, n);
                if matches!(work, Work::Hand { .. }) {
                    add(&mut lesson.by_hand, *item, n);
                }
            }
            if let Work::Machine { machine, .. } = work {
                add(&mut lesson.runs, (machine, recipe), runs);
            }
            lesson.forget(tasks);
        }
    }

    /// Marks every task whose conditions are all true now.
    pub fn look(&mut self, content: &Content, mut holds: impl FnMut(&Condition) -> bool) -> Vec<Done> {
        let mut news = Vec::new();
        for (unlock, lesson, tasks) in self.open(content) {
            for (i, task) in tasks.iter().enumerate().filter(|(i, _)| lesson.done & (1 << i) == 0).collect::<Vec<_>>() {
                if task.iter().all(|c| lesson.counted(c).unwrap_or_else(|| holds(c))) {
                    lesson.done |= 1 << i;
                    news.push(Done::Task { unlock, task: i as u8 });
                }
            }
            lesson.forget(tasks);
        }
        news
    }

    /// Fits what was read to the content as it is now.
    pub fn settle(&mut self, content: &Content, unlocked: &BTreeSet<UnlockId>) {
        self.0.retain(|u, _| unlocked.contains(u) && content.unlock(*u).is_some_and(|u| !u.tasks.is_empty()));
        unlocked.iter().for_each(|u| self.begin(content, *u));
        for (u, lesson) in &mut self.0 {
            let tasks = content.unlock(*u).map_or(&[][..], |u| &u.tasks);
            lesson.done &= all(tasks.len());
            lesson.forget(tasks);
        }
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        (self.0.len() as u32).put(out);
        for (u, l) in &self.0 {
            u.put(out);
            l.done.put(out);
            l.made.put(out);
            l.by_hand.put(out);
            l.runs.put(out);
        }
    }
    /// Two lessons, items or recipes that became one in new content are added up.
    pub fn read(r: &mut Reader) -> Result<Self, Bad> {
        let mut all = BTreeMap::<UnlockId, Lesson>::new();
        for _ in 0..u32::get(r)? {
            let lesson = all.entry(UnlockId::get(r)?).or_default();
            lesson.done |= u32::get(r)?;
            for counts in [&mut lesson.made, &mut lesson.by_hand] {
                for (item, n) in Vec::<(ItemId, u32)>::get(r)? {
                    add(counts, item, n);
                }
            }
            for (key, n) in Vec::<((MachineId, RecipeId), u32)>::get(r)? {
                add(&mut lesson.runs, key, n);
            }
        }
        Ok(Self(all))
    }
}
