//! What the hands still have to do, piece by piece, and what they can take back.
//!
//! A row, a pasted section and an undone step are many wishes. They go out a few at a
//! time, each checked by the server like any other: a wall waits for the floor under it, a
//! belt for its machines, and everything for the player to be near enough and to have the
//! materials. Nothing here can do more than a player who clicks fast.

use crate::view::{Note, Outline, View};
use ff_api::{BuildKind, EntityId, Filter, Marked, PlayerCommand, PortRef, QuarterTurn, Refusal};
use ff_base::Pos;
use ff_content::{Amounts, TransportId};
use ff_hands::{End, Part, Run, Section, Setting, Tie, What};
use std::collections::{BTreeMap, BTreeSet};

/// Wishes a second, how many may go at once, and how many may be without an answer. The
/// server carries out 40 a second.
const A_SECOND: f64 = 35.0;
const AT_ONCE: f64 = 40.0;
const OPEN: usize = 40;
/// How many steps can be taken back.
const STEPS: usize = 100;
/// What has to wait is looked at again after so many seconds.
const AGAIN: f64 = 0.25;
/// Something in the way may go away, a body for example. After so many seconds it won't.
const BLOCKED: f64 = 10.0;
/// So often the server may say no to one piece.
const TRIES: u8 = 4;
/// The speed of a machine that nobody has set.
const FULL: u8 = 100;
/// What was built shows with the answer or a moment later.
const SHOWS_WITHIN: f64 = 5.0;
/// Where nothing has happened for so long, nothing will by itself.
const STUCK: f64 = 1.0;
/// A team sees its own things at least this far. The server shows them up to 300 m.
const SURELY_SEEN_MM: u64 = 250_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum How {
    New,
    Undo,
    Redo,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Do {
    Part(usize),
    Run(usize),
    Recipe(usize),
    Speed(usize),
    /// Of a part, the exit of this number in its list.
    Filter(usize, usize),
    /// Of a part, what it waits for.
    Signal(usize),
    /// Ties the rope of this number in the section.
    Wire(usize),
    Take(EntityId),
    /// Lays this run of the section anew, in the kind that it names.
    Swap(usize),
    /// Lays the belt whole again that a junction had cut in two.
    Heal,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    /// Until it can be asked for, not before so many seconds have passed.
    Waits(f64),
    Asked(u32),
    /// The server did it, or may have. It has to show within this time.
    Shows {
        left: f64,
        sure: bool,
    },
    /// Its outline is there, and somebody has to raise it.
    Raises,
    Done(EntityId),
    Failed,
}

impl State {
    fn over(self) -> bool {
        matches!(self, State::Done(_) | State::Failed)
    }
}

struct Task {
    what: Do,
    state: State,
    tries: u8,
    blocked: f64,
    why: Option<Refusal>,
    /// Taken down by [`PlayerCommand::RemoveMany`], see [`Task::leaves_a_parcel`].
    whole: bool,
}

/// One click, or one step back.
struct Job {
    how: How,
    /// Counts the clicks. A step back keeps the number of what it takes back.
    number: u64,
    /// What is built, or what was there before it is taken away.
    section: Section,
    tasks: Vec<Task>,
    /// Asks for nothing more.
    stops: bool,
    /// Seconds since something last happened in it.
    still: f64,
    /// Something new was built meanwhile, so nobody can do this again.
    late: bool,
    /// For a swap, the kind that the lines were before.
    was: Option<TransportId>,
    /// The belt that the only part of the section, a junction, goes into or comes out of.
    cut: Option<Run>,
    /// Of what is set down elsewhere, what each part was. It waits until that is taken away.
    origin: Option<Vec<EntityId>>,
}

/// Something done. The parts and lines carry the names that they have, or had.
struct Step {
    number: u64,
    built: bool,
    section: Section,
    /// A swap of belts or lifts: the kind that taking it back (or doing it again) lays.
    swap: Option<TransportId>,
    /// The belt, whole, that the only part of the section was set into.
    cut: Option<Run>,
    /// How things were set before and are now. Then there is no section.
    sets: Vec<(EntityId, Setting, Setting)>,
}

impl Step {
    fn new(number: u64, built: bool, section: Section) -> Self {
        Self { number, built, section, swap: None, cut: None, sets: vec![] }
    }
}

/// What the work needs from the game besides what is in view.
pub trait Game {
    /// Sends a wish and gives its number.
    fn send(&mut self, view: &mut View, command: PlayerCommand) -> u32;
    /// What a machine makes, as far as that is known.
    fn setting(&self, view: &View, entity: EntityId) -> Setting;
}

#[derive(Default)]
pub struct Work {
    jobs: Vec<Job>,
    past: Vec<Step>,
    future: Vec<Step>,
    /// Steps back (or on again, when true) that wait for the one before them. With a number: the
    /// rest of one click that was several steps.
    wanted: Vec<(bool, Option<u64>)>,
    allowance: f64,
    clicks: u64,
    /// Why a step back did nothing, or not all of it.
    pub said: Option<Refusal>,
}

/// What is still to come.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Left {
    /// To be drawn as ghosts. The numbers in the runs mean nothing here.
    pub parts: Vec<Part>,
    pub runs: Vec<Run>,
    /// What is still to be taken away.
    pub going: Vec<EntityId>,
    /// What most of it waits for.
    pub why: Option<Refusal>,
}

impl Work {
    pub fn idle(&self) -> bool {
        self.jobs.is_empty() && self.wanted.is_empty()
    }

    /// Builds all of this, the lowest and nearest first.
    pub fn build(&mut self, view: &View, section: &Section) {
        let number = self.click();
        self.start_building(view, section.clone(), How::New, number);
    }

    fn click(&mut self) -> u64 {
        self.future.clear();
        self.jobs.iter_mut().for_each(|j| j.late = true);
        self.clicks += 1;
        self.clicks
    }

    fn start(&mut self, how: How, number: u64, section: Section, tasks: Vec<Task>) {
        self.jobs.push(Job {
            how,
            number,
            section,
            tasks,
            stops: false,
            still: 0.0,
            late: false,
            was: None,
            cut: None,
            origin: None,
        });
    }

    fn start_building(&mut self, view: &View, section: Section, how: How, number: u64) {
        let me = view.walker.pos;
        let mut parts: Vec<usize> = (0..section.parts.len()).collect();
        parts.sort_by_key(|i| (section.parts[*i].pos.y, section.parts[*i].pos.distance(me), *i));
        let settings = parts.iter().copied().flat_map(|i| settings_of(i, &section.parts[i].set));
        let runs = (0..section.runs.len()).map(Do::Run);
        // Ropes last: some watch a belt.
        let ropes = (0..section.ropes.len()).map(Do::Wire);
        let all = parts.iter().copied().map(Do::Part).chain(settings).chain(runs).chain(ropes);
        let tasks = all.map(Task::new).collect();
        self.start(how, number, section, tasks);
    }

    /// Takes all of these away that are ours, and the lines that hang on them.
    pub fn take(&mut self, view: &View, game: &dyn Game, entities: &[EntityId]) {
        let number = self.click();
        self.start_taking(view, game, entities, How::New, number);
    }

    fn start_taking(&mut self, view: &View, game: &dyn Game, entities: &[EntityId], how: How, number: u64) {
        let raised = |e: &EntityId| view.outlines.contains_key(e);
        let ours = |e: &EntityId| raised(e) || view.building.get(*e).is_some_and(|b| b.team == view.team);
        let mut order: Vec<EntityId> = entities.iter().copied().filter(ours).collect();
        let all: BTreeSet<EntityId> = order.iter().flat_map(|e| view.building.removal(*e)).collect();
        let setting = |e| game.setting(view, e);
        let mut section = Section::of(&view.hands.scene, &all, &setting).unwrap_or_default();
        section.parts.extend(order.iter().filter_map(|e| {
            let o = view.outlines.get(e)?;
            Some(Part { kind: o.kind.clone(), pos: o.pos, turn: o.turn, set: Setting::default(), was: Some(*e) })
        }));
        if section.is_empty() {
            return;
        }
        // Lines first: they would go with their machine, and then be missing. What stands
        // on something else goes before it.
        let height = |e: &EntityId| match view.hands.scene.get(*e).map(|t| &t.what) {
            Some(What::Block { pos, .. }) => pos.y,
            _ => i32::MAX,
        };
        order.sort_by_key(|e| std::cmp::Reverse(height(e)));
        let tasks = order.into_iter().map(|e| Task::new(Do::Take(e))).collect();
        self.start(how, number, section, tasks);
    }

    /// Takes these away and builds them as `section`, each part of it what was one of them.
    pub fn carry(&mut self, view: &View, game: &dyn Game, section: &Section, from: &[EntityId]) {
        let number = self.click();
        let before = self.jobs.len();
        self.start_taking(view, game, from, How::New, number);
        if self.jobs.len() > before {
            self.start_building(view, section.clone(), How::New, number);
            if let Some(job) = self.jobs.last_mut() {
                job.origin = Some(from.to_vec());
            }
        }
    }

    /// Lays belts or lifts anew in another kind, where they stand. Each list is of one kind.
    pub fn swap(&mut self, view: &View, kinds: &[Vec<EntityId>], kind: TransportId) {
        let number = self.click();
        kinds.iter().for_each(|all| self.start_swapping(view, all, kind, How::New, number));
    }

    /// Remembers how things were set, before these wishes to set them go out.
    pub fn sets(&mut self, view: &View, game: &dyn Game, commands: &[PlayerCommand]) {
        let mut sets: Vec<(EntityId, Setting, Setting)> = vec![];
        for command in commands {
            let Some(entity) = set_by(command).filter(|e| view.can(command).is_ok() && view.building.get(*e).is_some())
            else {
                continue;
            };
            let at = sets.iter().position(|s| s.0 == entity).unwrap_or_else(|| {
                let now = Setting { tied: vec![], ..game.setting(view, entity) };
                sets.push((entity, now.clone(), now));
                sets.len() - 1
            });
            put(&mut sets[at].2, command);
        }
        if !sets.is_empty() {
            let number = self.click();
            keep(&mut self.past, false, Step { sets, ..Step::new(number, true, Section::default()) });
        }
    }

    /// Sets everything back to how it was, or as it was set then. What somebody has set in a third
    /// way since stays so.
    fn set_back(&mut self, view: &mut View, game: &mut dyn Game, again: bool, step: Step) {
        let (mut done, mut far) = (vec![], vec![]);
        for (entity, was, new) in step.sets {
            let (from, to) = if again { (&was, &new) } else { (&new, &was) };
            // Ropes are not a setting that is taken back.
            let now = Setting { tied: vec![], ..game.setting(view, entity) };
            if view.building.get(entity).is_none() || (now != *from && now != *to) {
                continue;
            }
            // From what it will be when every wish that is under way has arrived.
            let commands = changes(entity, from, to);
            if commands.iter().any(|c| view.can(c) == Err(Refusal::TooFar {})) {
                far.push((entity, was, new));
                continue;
            }
            commands.into_iter().for_each(|c| _ = game.send(view, c));
            done.push((entity, was, new));
        }
        let (from, to) = if again { (&mut self.future, &mut self.past) } else { (&mut self.past, &mut self.future) };
        let part = |sets| Step { sets, ..Step::new(step.number, true, Section::default()) };
        if !done.is_empty() {
            keep(to, !again, part(done));
        }
        if !far.is_empty() {
            self.said = Some(Refusal::TooFar {});
            keep(from, again, part(far));
        }
    }

    fn start_swapping(&mut self, view: &View, entities: &[EntityId], kind: TransportId, how: How, number: u64) {
        let mut section = Section::default();
        let mut before = None;
        for entity in entities {
            let Some(run) = run_of(view, *entity).filter(|r| *before.get_or_insert(r.kind) == r.kind) else {
                continue;
            };
            section.runs.push(Run { kind, ..run });
        }
        let Some(before) = before else { return };
        let tasks = (0..section.runs.len()).map(|i| Task::new(Do::Swap(i))).collect();
        self.start(how, number, section, tasks);
        if let Some(job) = self.jobs.last_mut() {
            job.was = Some(before);
        }
    }

    /// Sets a junction, the only part of `section`, into a belt.
    pub fn cut(&mut self, view: &View, section: &Section, belt: EntityId) {
        let number = self.click();
        self.start_building(view, section.clone(), How::New, number);
        if let Some(job) = self.jobs.last_mut() {
            job.cut = run_of(view, belt);
        }
    }

    /// Takes the junction out again and lays the belt whole.
    fn start_healing(&mut self, junction: EntityId, step: Step, how: How) {
        let tasks = vec![Task::new(Do::Take(junction)), Task::new(Do::Heal)];
        self.start(how, step.number, step.section, tasks);
        if let Some(job) = self.jobs.last_mut() {
            job.cut = step.cut;
        }
    }

    /// Takes the last step back, or does it again. False when there is none.
    pub fn back(&mut self, again: bool) -> bool {
        // One that can't go on must not hold up the next one.
        for job in self.jobs.iter_mut().filter(|j| j.how != How::New && j.still > STUCK && !j.raises()) {
            job.stops = true;
        }
        let open = |new: bool| self.jobs.iter().filter(|j| (j.how == How::New) == new).count();
        let steps = if again { self.future.len() } else { self.past.len() + open(true) };
        let waiting = self.wanted.iter().filter(|w| w.0 == again).count();
        let any = steps + open(false) > waiting;
        if any && self.wanted.len() < STEPS {
            self.wanted.push((again, None));
        }
        any
    }

    /// Begins the next step back that is wanted, when the one before it is over.
    fn go_back(&mut self, view: &mut View, game: &mut dyn Game) {
        let Some((again, rest_of)) = self.wanted.first().copied() else { return };
        if self.jobs.iter().any(|j| j.stops || j.how != How::New && !j.raises()) {
            return;
        }
        if again && rest_of.is_none() {
            // What was given back as an outline goes again, the latest first.
            if let Some(job) = self.jobs.iter_mut().rev().find(|j| j.how == How::Undo) {
                job.stops = true;
                return;
            }
        }
        if !again && rest_of.is_none() {
            // What is still being built may be the last step: it ends here, and then goes back.
            let last = self.past.last().map_or(0, |s| s.number);
            let open = self.jobs.iter_mut().filter(|j| j.how != How::Undo && j.number >= last).max_by_key(|j| j.number);
            if let Some(job) = open {
                job.stops = true;
                return;
            }
        }
        self.wanted.remove(0);
        let how = if again { How::Redo } else { How::Undo };
        let steps = if again { &mut self.future } else { &mut self.past };
        let at = match rest_of {
            Some(number) => steps.iter().rposition(|s| s.number == number),
            None => steps.len().checked_sub(1),
        };
        let Some(step) = at.map(|i| steps.remove(i)) else { return };
        let number = step.number;
        if rest_of.is_none() {
            // One click goes back at once, also when it was several steps.
            let others = steps.iter().filter(|s| s.number == number).count();
            self.wanted.splice(0..0, vec![(again, Some(number)); others]);
        }
        if !step.sets.is_empty() {
            return self.set_back(view, game, again, step);
        }
        if let Some(kind) = step.swap {
            // Only what still lies there as this step left it. Out of sight it may still lie there.
            let s = &step.section;
            let seen = |i: &usize| s.runs[*i].was.and_then(|e| view.hands.scene.get(e)).map(|t| &t.what);
            let far = |i: usize| {
                let start = s.runs[i].points.first();
                seen(&i).is_none() && start.is_some_and(|p| !p.within(view.walker.pos, SURELY_SEEN_MM))
            };
            let same = |i: &usize| {
                matches!(seen(i), Some(What::Line { kind, points, .. })
                    if (kind, points) == (&s.runs[*i].kind, &s.runs[*i].points))
            };
            let all: Vec<EntityId> = (0..s.runs.len()).filter(same).filter_map(|i| s.runs[i].was).collect();
            if let Some(rest) = s.only(&|_| false, &far) {
                self.said = Some(Refusal::TooFar {});
                let steps = if again { &mut self.future } else { &mut self.past };
                keep(steps, again, Step { section: rest, ..step });
            }
            if !all.is_empty() {
                self.start_swapping(view, &all, kind, how, number);
            }
            return;
        }
        if step.cut.is_some() {
            let Some(part) = step.section.parts.first() else { return };
            if !step.built {
                let cut = step.cut.clone();
                self.start_building(view, step.section, how, step.number);
                if let Some(job) = self.jobs.last_mut() {
                    job.cut = cut;
                }
                return;
            }
            let Some(junction) = part.was else { return };
            match view.hands.scene.get(junction).map(|t| &t.what) {
                Some(What::Block { kind, pos, turn }) if (kind, pos, turn) == (&part.kind, &part.pos, &part.turn) => {
                    self.start_healing(junction, step, how);
                }
                None if !part.pos.within(view.walker.pos, SURELY_SEEN_MM) => {
                    self.said = Some(Refusal::TooFar {});
                    keep(if again { &mut self.future } else { &mut self.past }, again, step);
                }
                _ => {}
            }
            return;
        }
        if !step.built {
            return self.start_building(view, step.section, how, step.number);
        }
        // Only what is still the same, whoever has built there since. What is out of sight
        // may still stand.
        let s = &step.section;
        let far = |p: Pos| !p.within(view.walker.pos, SURELY_SEEN_MM);
        let away = |e: Option<EntityId>, at: Option<&Pos>| {
            e.is_some_and(|e| view.building.get(e).is_none()) && at.is_some_and(|p| far(*p))
        };
        let part_away = |i: usize| away(s.parts[i].was, Some(&s.parts[i].pos));
        let run_away = |i: usize| away(s.runs[i].was, s.runs[i].points.first());
        if let Some(rest) = s.only(&part_away, &run_away) {
            self.said = Some(Refusal::TooFar {});
            keep(if again { &mut self.future } else { &mut self.past }, again, Step { section: rest, ..step });
        }
        let is = |e: EntityId| view.hands.scene.get(e).map(|t| &t.what);
        let parts = s.parts.iter().filter_map(|p| {
            let same = |w: &What| matches!(w, What::Block { kind, pos, turn } if (kind, pos, turn) == (&p.kind, &p.pos, &p.turn));
            p.was.filter(|e| is(*e).is_some_and(same)).or_else(|| set_out(view, p))
        });
        let runs = s.runs.iter().filter_map(|r| {
            let same =
                |w: &What| matches!(w, What::Line { kind, points, .. } if (kind, points) == (&r.kind, &r.points));
            r.was.filter(|e| is(*e).is_some_and(same))
        });
        let entities: Vec<EntityId> = parts.chain(runs).collect();
        self.start_taking(view, game, &entities, how, step.number);
    }

    /// Leaves everything as it is now. False when there was nothing left to do.
    pub fn stop(&mut self) -> bool {
        self.wanted.clear();
        let any = self.jobs.iter().any(|j| !j.stops);
        self.jobs.iter_mut().for_each(|j| j.stops = true);
        any
    }

    /// What the server said to a wish.
    pub fn hear(&mut self, note: &Note) {
        let (Note::Done { number } | Note::Refused { number, .. } | Note::NotKnown { number }) = note else { return };
        let mut tasks = self.jobs.iter_mut().flat_map(|j| &mut j.tasks);
        let Some(task) = tasks.find(|t| t.state == State::Asked(*number)) else { return };
        match note {
            Note::Refused { why, .. } if task.leaves_a_parcel(why) => task.state = State::Waits(0.0),
            // As many outlines as there may be: this one waits for its turn.
            Note::Refused { why: why @ Refusal::NoRoom {}, .. } if matches!(task.what, Do::Part(_)) => {
                task.why = Some(why.clone());
                task.state = State::Waits(4.0 * AGAIN);
            }
            Note::Refused { why, .. } => {
                task.tries += 1;
                task.why = Some(why.clone());
                let again = f64::from(1u32 << task.tries.min(4)) / 4.0;
                task.state = if task.tries >= TRIES || !passes(why) { State::Failed } else { State::Waits(again) };
            }
            Note::Done { .. } => task.state = State::Shows { left: SHOWS_WITHIN, sure: true },
            _ => task.state = State::Shows { left: SHOWS_WITHIN / 3.0, sure: false },
        }
    }

    /// Goes on with everything, once a frame.
    pub fn go_on(&mut self, view: &mut View, seconds: f64, game: &mut dyn Game) {
        self.allowance = (self.allowance + seconds * A_SECOND).min(AT_ONCE);
        if self.idle() {
            return;
        }
        let mut names = vec![];
        let mut swapped = vec![];
        for job in &mut self.jobs {
            let new = watch(view, &job.section, job.cut.as_ref(), &mut job.tasks, job.stops, seconds);
            if job.was.is_some() {
                let kind = job.section.runs.first().map(|r| r.kind);
                swapped.extend(new.iter().filter_map(|(old, _)| Some((*old, kind?))));
            }
            names.extend(new);
        }
        swapped.into_iter().for_each(|(old, kind)| self.relaid(old, kind));
        names.into_iter().for_each(|(old, new)| self.rename(old, new));

        let (mut open, mut owed) = (0, BTreeMap::new());
        for task in self.jobs.iter().flat_map(|j| &j.tasks) {
            open += usize::from(matches!(task.state, State::Asked(_)));
        }
        for job in &self.jobs {
            for task in job.tasks.iter().filter(|t| matches!(t.state, State::Asked(_))) {
                job.price(view, task.what).iter().for_each(|(item, n)| *owed.entry(*item).or_insert(0u32) += n);
            }
        }
        // What is set down elsewhere waits until it is taken away.
        let takes = |j: &&Job| j.how == How::New && j.tasks.iter().any(|t| matches!(t.what, Do::Take(_)));
        let taking: BTreeSet<u64> = self.jobs.iter().filter(takes).map(|j| j.number).collect();
        // The newest first: what the player clicks now doesn't wait behind a large plan.
        for job in self.jobs.iter_mut().rev() {
            if job.origin.is_some() && !job.stops && taking.contains(&job.number) {
                continue;
            }
            job.ask(view, seconds, &mut self.allowance, &mut open, &mut owed, game);
        }
        for i in (0..self.jobs.len()).rev() {
            if self.jobs[i].tasks.iter().all(|t| t.state.over()) {
                let job = self.jobs.remove(i);
                self.stays(&job);
                self.finish(job);
            }
        }
        self.go_back(view, game);
    }

    /// What could not be taken away is not built a second time elsewhere.
    fn stays(&mut self, job: &Job) {
        let Some(next) = self.jobs.iter_mut().find(|j| j.number == job.number && j.origin.is_some()) else { return };
        let kept = |t: &&Task| t.state == State::Failed && matches!(t.what, Do::Take(_));
        for task in job.tasks.iter().filter(kept) {
            let origin = next.origin.iter().flatten();
            let part = origin.enumerate().find(|(_, e)| task.what == Do::Take(**e)).map(|(i, _)| Do::Part(i));
            for t in next.tasks.iter_mut().filter(|t| Some(t.what) == part) {
                t.state = State::Failed;
                self.said = task.why.clone().or(self.said.take());
            }
        }
    }

    /// Remembers what was done, and what is still open of a step back.
    fn finish(&mut self, job: Job) {
        if let Some(was) = job.was {
            return self.finish_swap(job, was);
        }
        if job.cut.is_some() {
            return self.finish_cut(job);
        }
        let Job { how, number, mut section, tasks, stops, late, .. } = job;
        let takes = tasks.iter().any(|t| matches!(t.what, Do::Take(_)));
        let (mut parts, mut runs) = (BTreeSet::new(), BTreeSet::new());
        if takes {
            let gone: BTreeSet<EntityId> = tasks.iter().filter_map(Task::entity).collect();
            let went = |e: Option<EntityId>| e.is_some_and(|e| gone.contains(&e));
            parts.extend((0..section.parts.len()).filter(|i| went(section.parts[*i].was)));
            // A line goes with what it hangs on.
            let end = |e: End| match e {
                End::Part(n, _) => parts.contains(&n),
                End::Thing(port) => gone.contains(&port.entity),
            };
            let run = |i: &usize| {
                let r = &section.runs[*i];
                went(r.was) || end(r.from) || end(r.to)
            };
            runs.extend((0..section.runs.len()).filter(run));
        } else {
            for task in &tasks {
                match (task.what, task.entity()) {
                    (Do::Part(i), Some(e)) => {
                        section.parts[i].was = Some(e);
                        parts.insert(i);
                    }
                    (Do::Run(i), Some(e)) => {
                        section.runs[i].was = Some(e);
                        runs.insert(i);
                    }
                    _ => {}
                }
            }
        }
        let done = section.only(&|i| parts.contains(&i), &|i| runs.contains(&i));
        // What a teammate has taken away meanwhile, for example, is nobody's step any more.
        let never = |t: &&Task| {
            use Refusal::{NotPossibleHere, TooSteep};
            let later = |why: &Refusal| passes(why) || !takes && matches!(why, NotPossibleHere {} | TooSteep {});
            t.state == State::Failed && t.why.as_ref().is_some_and(|why| !later(why))
        };
        let lost: Vec<Do> = tasks.iter().filter(never).map(|t| t.what).collect();
        let taken = |was: Option<EntityId>| was.is_some_and(|e| lost.contains(&Do::Take(e)));
        let part = |i: usize| !parts.contains(&i) && !lost.contains(&Do::Part(i)) && !taken(section.parts[i].was);
        let run = |i: usize| !runs.contains(&i) && !lost.contains(&Do::Run(i)) && !taken(section.runs[i].was);
        let rest = section.only(&part, &run);
        let any = done.is_some();
        if let Some(section) = done.filter(|_| how != How::Undo || !late) {
            let steps = if how == How::Undo { &mut self.future } else { &mut self.past };
            keep(steps, how == How::Undo, Step::new(number, !takes, section));
        }
        let Some(rest) = rest.filter(|_| how == How::Undo || how == How::Redo && !late) else { return };
        let why = tasks.iter().filter(|t| t.state == State::Failed).find_map(|t| t.why.clone());
        let can_wait = !stops && why.as_ref().is_some_and(passes);
        self.said = why.or(self.said.take());
        let steps = if how == How::Undo { &mut self.past } else { &mut self.future };
        match steps.last_mut() {
            // What stood on something that was taken away before it comes back together with that.
            Some(older) if !takes && !older.built => older.section.join(rest),
            _ if any || can_wait => keep(steps, how == How::Redo, Step::new(number, takes, rest)),
            _ => {}
        }
    }

    fn finish_swap(&mut self, job: Job, was: TransportId) {
        let Job { how, number, mut section, tasks, late, .. } = job;
        for (run, task) in section.runs.iter_mut().zip(&tasks) {
            run.was = task.entity().or(run.was);
        }
        let done = |i: usize| tasks[i].entity().is_some();
        let step = |section| Step { swap: Some(was), ..Step::new(number, true, section) };
        if let Some(section) = section.only(&|_| false, &done).filter(|_| how != How::Undo || !late) {
            let steps = if how == How::Undo { &mut self.future } else { &mut self.past };
            keep(steps, how == How::Undo, step(section));
        }
        // What didn't happen is still there to try.
        let failed = tasks.iter().filter(|t| t.entity().is_none());
        let why = failed.clone().find_map(|t| t.why.clone());
        let again = |i: usize| !done(i) && tasks[i].why.as_ref().is_none_or(passes);
        let rest = section.only(&|_| false, &again).filter(|_| how != How::New);
        if how != How::New && failed.count() > 0 {
            self.said = why.or(self.said.take());
        }
        if let Some(mut rest) = rest {
            let kind = rest.runs.first().map(|r| r.kind);
            rest.runs.iter_mut().for_each(|r| r.kind = was);
            let steps = if how == How::Undo { &mut self.past } else { &mut self.future };
            keep(steps, how == How::Redo, Step { swap: kind, ..step(rest) });
        }
    }

    /// A junction is in a belt now, or out of it and the belt whole again.
    fn finish_cut(&mut self, job: Job) {
        let Job { how, number, mut section, tasks, late, cut, .. } = job;
        let Some(task) = tasks.first() else { return };
        let healed = tasks.iter().find(|t| t.what == Do::Heal);
        let built = healed.is_none();
        let step = |section, built| Step { cut, ..Step::new(number, built, section) };
        if let Some(entity) = task.entity() {
            if let Some(part) = section.parts.first_mut() {
                part.was = Some(entity);
            }
            if let Some(why) = healed.filter(|t| t.state == State::Failed).and_then(|t| t.why.clone()) {
                self.said = Some(why);
            }
            if how != How::Undo || !late {
                let steps = if how == How::Undo { &mut self.future } else { &mut self.past };
                keep(steps, how == How::Undo, step(section, built));
            }
        } else if how != How::New {
            self.said = task.why.clone().or(self.said.take());
            if task.why.as_ref().is_none_or(passes) {
                let steps = if how == How::Undo { &mut self.past } else { &mut self.future };
                keep(steps, how == How::Redo, step(section, !built));
            }
        }
    }

    /// A line was laid anew in another kind: every step that knows it goes by what it is now.
    fn relaid(&mut self, old: EntityId, kind: TransportId) {
        let past = self.past.iter_mut().chain(&mut self.future).map(|s| &mut s.section);
        for section in past.chain(self.jobs.iter_mut().map(|j| &mut j.section)) {
            section.runs.iter_mut().filter(|r| r.was == Some(old)).for_each(|r| r.kind = kind);
        }
    }

    /// Something that came back has a new name.
    fn rename(&mut self, old: EntityId, new: EntityId) {
        let change = |e: &mut EntityId| {
            if *e == old {
                *e = new;
            }
        };
        let in_section = |s: &mut Section| {
            s.parts.iter_mut().filter_map(|p| p.was.as_mut()).for_each(change);
            for run in &mut s.runs {
                run.was.iter_mut().for_each(change);
                for end in [&mut run.from, &mut run.to] {
                    if let End::Thing(port) = end {
                        change(&mut port.entity);
                    }
                }
            }
        };
        // The belt that was cut goes by the same names.
        let in_belt = |cut: &mut Option<Run>| {
            let Some(run) = cut.take() else { return };
            let mut one = Section { runs: vec![run], ..Section::default() };
            in_section(&mut one);
            *cut = one.runs.pop();
        };
        for step in self.past.iter_mut().chain(&mut self.future) {
            step.sets.iter_mut().for_each(|s| change(&mut s.0));
            in_belt(&mut step.cut);
            in_section(&mut step.section);
        }
        for job in &mut self.jobs {
            job.origin.iter_mut().flatten().for_each(change);
            in_belt(&mut job.cut);
            in_section(&mut job.section);
        }
    }

    /// What there is still to do, to draw it.
    pub fn left(&self) -> Left {
        let mut left = Left::default();
        let mut reasons: Vec<(&Refusal, usize)> = vec![];
        for job in self.jobs.iter().filter(|j| !j.stops) {
            for task in
                job.tasks.iter().filter(|t| !t.state.over() && !matches!(t.state, State::Shows { .. } | State::Raises))
            {
                match task.what {
                    Do::Part(i) => left.parts.push(job.section.parts[i].clone()),
                    Do::Run(i) => left.runs.push(job.section.runs[i].clone()),
                    Do::Take(e) => left.going.push(e),
                    Do::Swap(i) => left.runs.push(job.section.runs[i].clone()),
                    Do::Heal => left.runs.extend(job.cut.clone()),
                    Do::Recipe(_) | Do::Speed(_) | Do::Filter(..) | Do::Signal(_) => continue,
                    Do::Wire(_) => {}
                }
                if let Some(why) = &task.why {
                    match reasons.iter_mut().find(|(r, _)| *r == why) {
                        Some((_, n)) => *n += 1,
                        None => reasons.push((why, 1)),
                    }
                }
            }
        }
        left.why = reasons.into_iter().max_by_key(|(_, n)| *n).map(|(why, _)| why.clone());
        left
    }
}

/// The latest step comes last, or the earliest one when `again`.
fn keep(steps: &mut Vec<Step>, again: bool, new: Step) {
    let at = steps.partition_point(|s| if again { s.number >= new.number } else { s.number <= new.number });
    steps.insert(at, new);
    if steps.len() > STEPS {
        steps.remove(0);
    }
}

/// Finds out what has come to stand, or is gone. Gives the old and new names of what is back.
fn watch(
    view: &View,
    section: &Section,
    cut: Option<&Run>,
    tasks: &mut [Task],
    stops: bool,
    seconds: f64,
) -> Vec<(EntityId, EntityId)> {
    let mut names = vec![];
    for i in 0..tasks.len() {
        if tasks[i].state == State::Raises {
            let Do::Part(n) = tasks[i].what else { continue };
            let part = &section.parts[n];
            // Out of sight nobody can say how it goes on.
            let far = !part.pos.within(view.walker.pos, SURELY_SEEN_MM);
            if !stops && (set_out(view, part).is_some() || far) {
                continue;
            }
            tasks[i].state = State::Shows { left: SHOWS_WITHIN, sure: true };
        }
        let State::Shows { left, sure } = tasks[i].state else { continue };
        let found = match tasks[i].what {
            Do::Part(n) => {
                let outline = set_out(view, &section.parts[n]);
                // While somebody still has to raise it, what hangs on it waits.
                if outline.is_some() && !stops {
                    tasks[i].state = State::Raises;
                    continue;
                }
                stands(view, &section.parts[n]).or(outline)
            }
            Do::Run(n) => {
                let run = &section.runs[n];
                ends(tasks, run).and_then(|(from, to)| lies(view, run, from, to))
            }
            Do::Recipe(n) | Do::Speed(n) | Do::Filter(n, _) | Do::Signal(n) => entity_of(tasks, n),
            Do::Wire(n) => entity_of(tasks, section.ropes[n].to),
            Do::Take(e) => (view.building.get(e).is_none() && !view.outlines.contains_key(&e)).then_some(e),
            Do::Swap(n) => again(view, &section.runs[n]),
            Do::Heal => cut.and_then(|run| again(view, run)),
        };
        tasks[i].state = match found {
            Some(entity) => {
                let was = match tasks[i].what {
                    Do::Part(n) => section.parts[n].was,
                    Do::Run(n) => section.runs[n].was,
                    Do::Swap(n) => section.runs[n].was,
                    Do::Heal => cut.and_then(|r| r.was),
                    _ => None,
                };
                names.extend(was.map(|w| (w, entity)));
                State::Done(entity)
            }
            None if left > seconds => State::Shows { left: left - seconds, sure },
            None if sure => State::Failed,
            // It never happened.
            None => State::Waits(0.0),
        };
    }
    names
}

impl Task {
    fn new(what: Do) -> Self {
        Self { what, state: State::Waits(0.0), tries: 0, blocked: 0.0, why: None, whole: false }
    }

    fn entity(&self) -> Option<EntityId> {
        match self.state {
            State::Done(e) => Some(e),
            _ => None,
        }
    }
}

/// The part of this number, once it stands.
fn entity_of(tasks: &[Task], part: usize) -> Option<EntityId> {
    tasks.iter().find(|t| t.what == Do::Part(part)).and_then(Task::entity)
}

fn ends(tasks: &[Task], run: &Run) -> Option<(PortRef, PortRef)> {
    let end = |e: End| match e {
        End::Part(n, port) => entity_of(tasks, n).map(|entity| PortRef { entity, port }),
        End::Thing(port) => Some(port),
    };
    Some((end(run.from)?, end(run.to)?))
}

/// The outline that is exactly this part.
fn set_out(view: &View, part: &Part) -> Option<EntityId> {
    let same = |o: &Outline| (&o.kind, o.pos, o.turn) == (&part.kind, part.pos, part.turn);
    view.outlines.iter().find(|(_, o)| same(o)).map(|(e, _)| *e)
}

/// The own thing that is exactly this part.
fn stands(view: &View, part: &Part) -> Option<EntityId> {
    let around = ff_api::Box3 { low: part.pos, high: part.pos };
    let same = |e: &EntityId| {
        let what = view.hands.scene.get(*e).map(|t| &t.what);
        matches!(what, Some(What::Block { kind, pos, turn }) if (kind, pos, turn) == (&part.kind, &part.pos, &part.turn))
            && view.building.get(*e).is_some_and(|b| b.team == view.team)
    };
    view.hands.scene.near(&around).into_iter().find(same)
}

fn lies(view: &View, run: &Run, a: PortRef, b: PortRef) -> Option<EntityId> {
    let same = |e: &EntityId| {
        let what = view.hands.scene.get(*e).map(|t| &t.what);
        matches!(what, Some(What::Line { kind, from, to, .. }) if (kind, from, to) == (&run.kind, &a, &b))
    };
    view.building.removal(a.entity).into_iter().find(same)
}

/// The line that lies between the two things that this one runs between.
fn again(view: &View, run: &Run) -> Option<EntityId> {
    let (End::Thing(from), End::Thing(to)) = (run.from, run.to) else { return None };
    lies(view, run, from, to)
}

/// A line that lies there, by itself.
fn run_of(view: &View, entity: EntityId) -> Option<Run> {
    let Some(What::Line { kind, from, to, points }) = view.hands.scene.get(entity).map(|t| &t.what) else {
        return None;
    };
    let (from, to) = (End::Thing(*from), End::Thing(*to));
    Some(Run { kind: *kind, from, to, points: points.clone(), was: Some(entity) })
}

/// Whether waiting can help.
fn passes(why: &Refusal) -> bool {
    use Refusal::{Blocked, Busy, NoRoom, NotEnoughItems, TooFar};
    matches!(why, Blocked {} | Busy {} | NoRoom {} | NotEnoughItems {} | TooFar {})
}

impl Job {
    /// Whether it only waits for somebody to raise something. That holds nothing else up.
    fn raises(&self) -> bool {
        self.still > STUCK && self.tasks.iter().any(|t| t.state == State::Raises)
    }

    fn price(&self, view: &View, what: Do) -> Amounts {
        match what {
            Do::Part(i) => view.block_price(&self.section.parts[i].kind).unwrap_or_default(),
            Do::Run(i) => view.line_price(self.section.runs[i].kind, &self.section.runs[i].points),
            Do::Swap(i) => {
                let run = &self.section.runs[i];
                run.was.and_then(|e| view.swap_price(e, run.kind).ok()).map_or(vec![], |(due, _)| due)
            }
            Do::Heal => self.cut.as_ref().map_or(vec![], |r| view.line_price(r.kind, &r.points)),
            _ => vec![],
        }
    }

    fn ask(
        &mut self,
        view: &mut View,
        seconds: f64,
        allowance: &mut f64,
        open: &mut usize,
        owed: &mut BTreeMap<ff_content::ItemId, u32>,
        game: &mut dyn Game,
    ) {
        let under_way = self.tasks.iter().any(|t| matches!(t.state, State::Asked(_) | State::Shows { .. }));
        self.still = if under_way { 0.0 } else { self.still + seconds };
        for i in 0..self.tasks.len() {
            let State::Waits(left) = self.tasks[i].state else { continue };
            if self.stops {
                self.tasks[i].state = State::Failed;
                continue;
            }
            if left > seconds {
                self.tasks[i].state = State::Waits(left - seconds);
                continue;
            }
            if *allowance < 1.0 || *open >= OPEN {
                // It is only somebody else's turn.
                self.still = 0.0;
                break;
            }
            let what = self.tasks[i].what;
            let command = match self.wish(view, what, self.tasks[i].whole) {
                Ok(Some(command)) => command,
                // Something it hangs on isn't there yet.
                Ok(None) => continue,
                Err(()) => {
                    self.tasks[i].state = State::Failed;
                    continue;
                }
            };
            // An outline is set out without them.
            let raised = matches!(&command, PlayerCommand::Place { kind, .. } if view.raises(kind));
            let price = if raised { Default::default() } else { self.price(view, what) };
            let can = view.can(&command).and_then(|_| {
                let enough = |(item, n): &(_, u32)| view.count(*item) >= n + owed.get(item).copied().unwrap_or(0);
                price.iter().all(enough).then_some(()).ok_or(Refusal::NotEnoughItems {})
            });
            if let Err(why) = can {
                if self.tasks[i].leaves_a_parcel(&why) {
                    continue;
                }
                let holds =
                    matches!(why, Refusal::NotPossibleHere {} | Refusal::TooSteep {}) && self.comes_under(view, what);
                let task = &mut self.tasks[i];
                task.blocked += if why == (Refusal::Blocked {}) { AGAIN } else { 0.0 };
                task.state = if (holds || passes(&why)) && task.blocked <= BLOCKED {
                    State::Waits(AGAIN)
                } else {
                    State::Failed
                };
                task.why = (!holds).then_some(why);
                continue;
            }
            price.iter().for_each(|(item, n)| *owed.entry(*item).or_insert(0) += n);
            *allowance -= 1.0;
            *open += 1;
            self.still = 0.0;
            self.tasks[i].why = None;
            self.tasks[i].state = State::Asked(game.send(view, command));
        }
    }

    /// `None` while something is missing that it hangs on, an error when that will never come.
    fn wish(&self, view: &View, what: Do, whole: bool) -> Result<Option<PlayerCommand>, ()> {
        let failed = |n: usize| self.tasks.iter().any(|t| t.what == Do::Part(n) && t.state == State::Failed);
        Ok(match what {
            Do::Part(i) => {
                let p = &self.section.parts[i];
                Some(PlayerCommand::Place { kind: p.kind.clone(), pos: p.pos, turn: QuarterTurn::new(p.turn) })
            }
            Do::Run(i) => {
                let run = &self.section.runs[i];
                if [run.from, run.to].iter().any(|e| matches!(e, End::Part(n, _) if failed(*n))) {
                    return Err(());
                }
                ends(&self.tasks, run).map(|(from, to)| {
                    let via: Vec<Pos> = run.points[1..run.points.len() - 1].to_vec();
                    PlayerCommand::PlaceLine { kind: run.kind, from, to, via }
                })
            }
            Do::Recipe(i) | Do::Speed(i) | Do::Filter(i, _) | Do::Signal(i) if failed(i) => return Err(()),
            Do::Signal(i) => {
                let signal = self.section.parts[i].set.signal.ok_or(())?;
                entity_of(&self.tasks, i).map(|entity| PlayerCommand::SetSignal { entity, signal })
            }
            Do::Wire(i) => {
                let rope = self.section.ropes[i];
                let (of, lost) = match rope.from {
                    Tie::Part(n) => (Do::Part(n), failed(n)),
                    Tie::Run(n) => {
                        (Do::Run(n), self.tasks.iter().any(|t| t.what == Do::Run(n) && t.state == State::Failed))
                    }
                };
                if lost || failed(rope.to) {
                    return Err(());
                }
                let from = self.tasks.iter().find(|t| t.what == of).and_then(Task::entity);
                let ends = from.zip(entity_of(&self.tasks, rope.to));
                // Ends farther apart than a rope reaches never will tie, wherever the player stands.
                let reach = view.signal_reach();
                if ends.is_some_and(|(a, b)| view.building.apart(&view.content, a, b).is_none_or(|far| far > reach)) {
                    return Err(());
                }
                ends.map(|(from, to)| PlayerCommand::Wire { from, to, on: true })
            }
            Do::Recipe(i) => {
                let recipe = self.section.parts[i].set.recipe;
                entity_of(&self.tasks, i).map(|entity| PlayerCommand::SetRecipe { entity, recipe })
            }
            Do::Speed(i) => {
                // Faster than usual needs parts, which a copy doesn't bring.
                let speed = self.section.parts[i].set.speed.map_or(FULL, |s| s.min(FULL));
                entity_of(&self.tasks, i).map(|entity| PlayerCommand::SetSpeed { entity, speed })
            }
            Do::Filter(i, n) => {
                let Some((port, filter)) = self.section.parts[i].set.filters.get(n).cloned() else { return Err(()) };
                entity_of(&self.tasks, i).map(|entity| PlayerCommand::SetFilter { entity, port, filter })
            }
            Do::Take(entity) if whole => {
                Some(PlayerCommand::RemoveMany { entities: Marked::new(&[entity]).ok_or(())? })
            }
            Do::Take(entity) => Some(PlayerCommand::Remove { entity }),
            Do::Swap(i) => {
                let run = &self.section.runs[i];
                let entity = run.was.ok_or(())?;
                Some(PlayerCommand::Replace { entity, kind: run.kind })
            }
            Do::Heal => match self.tasks.first().map(|t| t.state) {
                Some(State::Done(_)) => {
                    let run = self.cut.as_ref().ok_or(())?;
                    let (End::Thing(from), End::Thing(to)) = (run.from, run.to) else { return Err(()) };
                    let via: Vec<Pos> = run.points[1..run.points.len() - 1].to_vec();
                    Some(PlayerCommand::PlaceLine { kind: run.kind, from, to, via })
                }
                Some(State::Failed) | None => return Err(()),
                Some(_) => None,
            },
        })
    }

    /// Whether something that is still to come will carry this part.
    fn comes_under(&self, view: &View, what: Do) -> bool {
        let Do::Part(me) = what else { return false };
        let comes = |t: &Task| matches!(t.what, Do::Part(n) if n != me && !t.state.over());
        let coming: Vec<usize> = self.tasks.iter().filter(|t| comes(t)).filter_map(|t| t.part()).collect();
        self.section.carried_by(&view.content, me, &coming)
    }
}

impl Task {
    /// With a full bag, something that is taken down goes all at once: what fits into the bag does,
    /// the rest waits in a parcel. True the first time, when that is to be tried.
    fn leaves_a_parcel(&mut self, why: &Refusal) -> bool {
        let first = matches!(self.what, Do::Take(_)) && *why == Refusal::NoRoom {} && !self.whole;
        self.whole |= first;
        first
    }

    fn part(&self) -> Option<usize> {
        match self.what {
            Do::Part(n) => Some(n),
            _ => None,
        }
    }
}

/// What has to be set on a part after it stands.
fn settings_of(part: usize, set: &Setting) -> impl Iterator<Item = Do> {
    let recipe = set.recipe.map(|_| Do::Recipe(part));
    let speed = set.speed.map(|_| Do::Speed(part));
    let signal = set.signal.map(|_| Do::Signal(part));
    recipe.into_iter().chain(speed).chain(signal).chain((0..set.filters.len()).map(move |n| Do::Filter(part, n)))
}

/// What a wish sets, if it is one of those that a sample gives.
fn set_by(command: &PlayerCommand) -> Option<EntityId> {
    match command {
        PlayerCommand::SetRecipe { entity, .. }
        | PlayerCommand::SetSpeed { entity, .. }
        | PlayerCommand::SetFilter { entity, .. } => Some(*entity),
        _ => None,
    }
}

/// What such a wish makes of a setting.
fn put(set: &mut Setting, command: &PlayerCommand) {
    match command {
        PlayerCommand::SetRecipe { recipe, .. } => set.recipe = *recipe,
        PlayerCommand::SetSpeed { speed, .. } => set.speed = Some(*speed).filter(|s| *s != FULL),
        PlayerCommand::SetFilter { port, filter, .. } => {
            set.filters.retain(|f| f.0 != *port);
            if *filter != (Filter::Anything {}) {
                let at = set.filters.partition_point(|f| f.0 < *port);
                set.filters.insert(at, (*port, filter.clone()));
            }
        }
        _ => {}
    }
}

/// The wishes that make one setting into the other.
fn changes(entity: EntityId, from: &Setting, to: &Setting) -> Vec<PlayerCommand> {
    let mut all = vec![];
    if from.recipe != to.recipe {
        all.push(PlayerCommand::SetRecipe { entity, recipe: to.recipe });
    }
    if from.speed != to.speed {
        all.push(PlayerCommand::SetSpeed { entity, speed: to.speed.unwrap_or(FULL) });
    }
    let of = |s: &Setting, port| s.filters.iter().find(|f| f.0 == port).map_or(Filter::Anything {}, |f| f.1.clone());
    let ports: BTreeSet<u8> = from.filters.iter().chain(&to.filters).map(|f| f.0).collect();
    for port in ports.into_iter().filter(|p| of(from, *p) != of(to, *p)) {
        all.push(PlayerCommand::SetFilter { entity, port, filter: of(to, port) });
    }
    all
}

/// The wishes of one click as a section. `None` when they are something else: horses and
/// hand carts are nobody's step back.
pub fn section_of(view: &View, commands: &[PlayerCommand], like: &Setting) -> Option<Section> {
    let mut new = Section::default();
    for command in commands {
        match command {
            PlayerCommand::Place { kind: BuildKind::Vehicle { .. }, .. } => return None,
            PlayerCommand::Place { kind, pos, turn } => {
                let set = like.clone();
                new.parts.push(Part { kind: kind.clone(), pos: *pos, turn: turn.get(), set, was: None });
            }
            PlayerCommand::PlaceLine { kind, from, to, via } => {
                let port = |end| view.building.port(&view.content, end).map(|p| p.pos);
                let points = std::iter::once(port(*from)?).chain(via.iter().copied()).chain([port(*to)?]).collect();
                let (from, to) = (End::Thing(*from), End::Thing(*to));
                new.runs.push(Run { kind: *kind, from, to, points, was: None });
            }
            _ => return None,
        }
    }
    (!new.is_empty()).then_some(new)
}
