//! The folder of one world, and how nothing in it gets lost.
//!
//! ```text
//! lock                 held by the one server that has the world open
//! epoch                see epoch.rs
//! 0000000007.save      a save
//! 0000000007.log       everything that happened after it
//! 0000000008.save.tmp  a save that is still being written
//! 0000000003.000000648000.older  an older save and its step, only for going back
//! *.dropped            set aside when an operator went back; never read or deleted here
//! ```
//!
//! A save and the log that starts from it share a number. Numbers only rise.
//!
//! **Making a save** (`begin_save`), at step S, between two ticks:
//!
//! 1. Log 7 gets the state hash at S and is flushed. It now covers everything up to S.
//! 2. Log 8 is created, with the same hash as its first record, and flushed, name included.
//!    From here on new commands go into log 8.
//! 3. Another thread packs save 8, writes it as `.tmp`, flushes, renames, flushes the
//!    folder. Then it deletes what is no longer needed, see below.
//!
//! `begin_save` waits for steps 1 and 2 (three flushes) and never for step 3.
//! `begin_save_soon` waits for nothing: one thread, the writer, does steps 1 and 2 in the
//! same order. What is noted in the meantime waits in memory, and goes into whichever log
//! goes on after step 2. In the same way `flush_soon` is a `flush` that nobody waits for.
//! At most one thing is with the writer at any time, so the disk sees the same order of
//! operations either way, and `flushed_up_to` rises only when one has come back.
//!
//! **What is kept:** the newest five readable saves with different steps, and all logs from
//! the oldest of them on. A server that is restarted again and again without getting
//! anywhere so never pushes out the older saves.
//!
//! **Older saves:** one that is no longer among those is renamed to `.older`, and thinned out
//! by how much was played since: the newest four stay, because after going back the player may
//! want to go one step further. Of those before them stay the oldest from half an hour, one from
//! up to an hour, up to two, four, eight and so on. So a world of any age has a few, and a
//! mistake that nobody noticed for hours can still be undone. They have no logs. Only going back
//! uses them, when no save above will do. When the disk is full they are the first to go.
//!
//! **Recovery** takes the newest save it can read, say 7, and replays *all* logs from 7
//! on, in order. So it makes no difference how far step 3 came: without save 8, logs 7
//! and 8 are replayed; with it, only log 8. The same rule serves when save 8 turns out to
//! be unreadable. A crash inside step 2 leaves log 8 empty or without a readable start;
//! nothing was accepted into it yet, so skipping it loses nothing. Where one log ends and
//! the next starts, the first hash of the next one proves that nothing is missing.
//!
//! **After recovery** the last log may end in half a record, so it is never written to
//! again. `Recovered::start` writes a new save first and then its log. A crash between the
//! two leaves a save without a log, which is as good as one with an empty log.
//!
//! The recovered state may not be changed between recovery and `start`, because no log
//! would know of the change and falling back to an older save would lose it. Therefore
//! `Recovered` only shows the state. The new epoch enters the world as the first command
//! after `start`.
//!
//! **Other build, other content:** a replay with them may come to another state without
//! anybody noticing. So a log that has work in it is refused then, unless accepted.
//!
//! **Going back** (`Recovery::up_to`) is for an operator, when a log is damaged or something
//! went badly wrong. `start` writes the new save first, makes the saves of before that step older
//! ones, so that one can go back further, and then sets all other files aside,
//! because replaying them would bring back what was dropped. If that is cut short, the next save
//! finishes it for the saves: they have a lower number and a higher step.
//!
//! **What waits for what:** `command` only writes into memory. `flush(step)` returns when
//! everything is on disk. A message that the world sent out at step S may leave the server
//! once `may_leave(S)` is true.
//!
//! After a failed write or flush of a log, the store accepts nothing more: what the disk
//! then holds is unknown. The server has to stop and recover. A failed save is harmless:
//! the older saves and all logs are still there. Two cases of a full disk:
//!
//! * The log can't grow while a save is written: it waits for the save, which deletes its
//!   `.tmp` when it fails, and tries once more.
//! * Log 8 can't be created: log 7 goes on, and there is no save. A start of log 8 may be
//!   left behind; the replay passes over it, because log 7 has the same hash inside.

use crate::disk::{doing, Disk, Folder};
use crate::file::{check, check_writable, step_of, HEADER};
use crate::log::{read_parts, Batch, LogWriter, Parts, MAX_LOG};
use crate::replay::{advance_to, belongs_to, is_before, Replay};
use crate::writer::{Next, Work, Writer};
use crate::{decode, encode, epoch, hash_sections, Difference, Ending, Error, Head, LogHead, Record, State, MAX_FILE};
use ff_base::{Section, StateHash, STEPS_PER_SECOND, STEPS_PER_TICK};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::{self, Display};
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

/// How many saves with different steps are kept, with all logs back to the oldest of them.
pub const KEPT_SAVES: usize = 5;

/// Of older saves, one is kept from the last so many steps, one from up to twice as many ago,
/// and so on. Tests play only a few steps.
const FIRST_SPAN: u64 = if cfg!(test) { 10 } else { 30 * 60 * STEPS_PER_SECOND };

/// The newest of the older saves stay, whatever their span.
pub(crate) const KEPT_OLDER: usize = 4;

fn save_name(number: u64) -> String {
    format!("{number:010}.save")
}

fn log_name(number: u64) -> String {
    format!("{number:010}.log")
}

fn new_name(number: u64) -> String {
    format!("{number:010}.save.tmp")
}

fn older_name(number: u64, step: u64) -> String {
    format!("{number:010}.{step:012}.older")
}

/// The older saves, by step and number.
fn older_saves(files: &[String]) -> BTreeSet<(u64, u64)> {
    let read = |f: &String| {
        let mut parts = f.split('.').map(|part| part.parse().ok());
        let (number, step) = (parts.next()??, parts.next()??);
        (older_name(number, step) == *f).then_some((step, number))
    };
    files.iter().filter_map(read).collect()
}

/// Which of them stay: the newest few, and of the others the oldest one of each span before those.
fn thinned(older: &BTreeSet<(u64, u64)>) -> BTreeSet<(u64, u64)> {
    // After going back there may be two of one step, which are one to go back to.
    let one_each: BTreeMap<u64, u64> = older.iter().copied().collect();
    let (mut newest, mut spans) = (BTreeSet::from_iter(one_each), BTreeMap::new());
    let others: Vec<_> = (KEPT_OLDER..newest.len()).filter_map(|_| newest.pop_first()).collect();
    let now = newest.first().map_or(0, |save| save.0);
    for save in &others {
        let spans_ago = now.saturating_sub(save.0) / FIRST_SPAN;
        spans.entry(spans_ago.checked_ilog2().map_or(0, |n| n + 1)).or_insert(*save);
    }
    spans.into_values().chain(newest).collect()
}

#[test]
fn the_newest_older_saves_stay() {
    // All of one span, as after going back behind a few saves of five minutes each.
    let mut older: BTreeSet<(u64, u64)> = (1..=8).map(|n| (n, n)).collect();
    older.insert((7, 9));
    let stay: Vec<u64> = thinned(&older).into_iter().map(|(step, _)| step).collect();
    assert_eq!(stay, [1, 5, 6, 7, 8]);
}

/// Saves that somebody went back behind, when setting them aside was cut short: numbers only
/// rise, and so do the steps of one history. Given and told by number.
fn undone(steps: &BTreeMap<u64, u64>) -> BTreeSet<u64> {
    let mut lowest = u64::MAX;
    let mut is_undone = |step| {
        lowest = lowest.min(step);
        step > lowest
    };
    steps.iter().rev().filter(|(_, &step)| is_undone(step)).map(|(&number, _)| number).collect()
}

/// Deletes the oldest of the older saves, for the space. Says whether there was one.
fn give_up_oldest(disk: &dyn Disk) -> bool {
    let oldest = disk.list().ok().and_then(|files| older_saves(&files).pop_first());
    oldest.is_some_and(|(step, number)| disk.remove(&older_name(number, step)).is_ok())
}

fn is_full(result: &Result<(), Error>) -> bool {
    matches!(result, Err(Error::File { error, .. }) if error.kind() == ErrorKind::StorageFull)
}

/// The numbers of all files that are named by `name`.
fn numbers(files: &[String], name: fn(u64) -> String) -> BTreeSet<u64> {
    let number = |f: &String| f.split('.').next()?.parse().ok().filter(|&n| name(n) == *f);
    files.iter().filter_map(number).collect()
}

/// A finished save.
#[derive(Debug)]
pub struct Saved {
    pub number: u64,
    pub step: u64,
    /// Size of the file.
    pub bytes: u64,
    /// Deleting older files, or setting them aside, failed. The save itself is good; the
    /// next one tries again.
    pub cleaning: Option<Error>,
}

fn write_save(disk: &dyn Disk, number: u64, head: &Head, sections: &[Section]) -> Result<Saved, Error> {
    let found = hash_sections(sections);
    if found != head.hash {
        return Err(Error::WrongHash { stated: head.hash, found });
    }
    let data = encode(head, sections);
    let bytes = data.len() as u64;
    if bytes > MAX_FILE {
        return Err(Error::TooLarge { bytes, limit: MAX_FILE });
    }
    let (name, new) = (save_name(number), new_name(number));
    let write = || {
        let mut file = doing(disk.create(&new), "creating", &new)?;
        doing(file.write(0, &data).and_then(|()| file.sync()), "writing", &new)?;
        drop(file);
        doing(disk.rename(&new, &name), "renaming", &new)
    };
    loop {
        let result = write();
        if result.is_ok() {
            break;
        }
        // The log needs the space.
        let _ = disk.remove(&new);
        if !is_full(&result) || !give_up_oldest(disk) {
            result?;
        }
    }
    doing(disk.sync_folder(), "flushing the folder of", &name)?;
    Ok(Saved { number, step: head.step, bytes, cleaning: None })
}

/// Deletes what is left of saves that were never finished. Not while one is written.
fn sweep(disk: &dyn Disk, files: &[String]) -> Result<(), Error> {
    let remove = |&n: &u64| doing(disk.remove(&new_name(n)), "deleting", &new_name(n));
    numbers(files, new_name).iter().map(remove).fold(Ok(()), Result::and)
}

/// Deletes saves that aren't needed or makes them older ones, then deletes the logs that no kept
/// save needs. `unusable` are saves with good checksums that could not be loaded.
fn clean(disk: &dyn Disk, unusable: &BTreeSet<u64>) -> Result<(), Error> {
    let files = doing(disk.list(), "listing", "the world folder")?;
    let swept = sweep(disk, &files);
    let mut there = older_saves(&files);
    let mut good: BTreeMap<u64, u64> = there.iter().map(|&(step, number)| (number, step)).collect();
    for &number in numbers(&files, save_name).iter().filter(|n| !unusable.contains(n)) {
        good.extend(readable(disk, number).map(|head| (number, head.step)));
    }
    let undone = undone(&good);
    let left: Vec<String> = numbers(&files, save_name).intersection(&undone).map(|&n| save_name(n)).collect();
    let older = there.iter().filter(|(_, number)| undone.contains(number)).map(|&(step, n)| older_name(n, step));
    let left: Vec<String> = left.into_iter().chain(older).collect();
    if !left.is_empty() {
        set_aside(disk, &left, &[])?;
        there.retain(|(_, number)| !undone.contains(number));
    }
    let (mut steps, mut oldest, mut old_saves, mut leaving) = (BTreeSet::new(), 0, Vec::new(), BTreeSet::new());
    for number in (&numbers(&files, save_name) - &undone).into_iter().rev() {
        match good.get(&number) {
            Some(step) if steps.len() == KEPT_SAVES && !steps.contains(step) => {
                leaving.insert((*step, number));
            }
            Some(step) if steps.insert(*step) => oldest = number,
            None if steps.len() < KEPT_SAVES => {}
            _ => old_saves.push(save_name(number)),
        }
    }
    let all = steps.len() == KEPT_SAVES;
    let stay = thinned(&(&there | &leaving));
    old_saves.extend(leaving.difference(&stay).map(|&(_, number)| save_name(number)));
    old_saves.extend(there.difference(&stay).map(|&(step, number)| older_name(number, step)));
    for &(step, number) in leaving.intersection(&stay) {
        doing(disk.rename(&save_name(number), &older_name(number, step)), "renaming", &save_name(number))?;
    }
    let old_logs = numbers(&files, log_name).range(..oldest).filter(|_| all).map(|&n| log_name(n)).collect();
    // Saves first, for good, so that no save is ever left without its log.
    for (group, renamed) in [(old_saves, !leaving.is_empty()), (old_logs, false)] {
        for name in &group {
            doing(disk.remove(name), "deleting", name)?;
        }
        if renamed || !group.is_empty() {
            doing(disk.sync_folder(), "flushing", "the world folder")?;
        }
    }
    swept
}

fn readable(disk: &dyn Disk, number: u64) -> Option<Head> {
    check(&disk.read(&save_name(number), MAX_FILE).ok()?).ok()
}

/// Renames files, so that nothing here reads them any more.
fn set_aside(disk: &dyn Disk, files: &[String], earlier: &[(u64, u64)]) -> Result<(), Error> {
    // Without their logs they are older saves. First, because a save without its log must not stay under its name.
    for &(step, number) in earlier {
        let name = save_name(number);
        doing(disk.rename(&name, &older_name(number, step)), "renaming", &name)?;
    }
    for name in files {
        doing(disk.rename(name, &format!("{name}.dropped")), "renaming", name)?;
    }
    doing(disk.sync_folder(), "flushing", "the world folder")
}

type Job = Box<dyn FnOnce() -> Result<Saved, Error> + Send>;

enum Saving {
    Thread(JoinHandle<Result<Saved, Error>>),
    /// Tests decide when the work is done.
    #[cfg(test)]
    Held(Job),
}

/// Takes the result of the running save, if it is done or if `wait` says so.
fn collect(saving: &mut Option<Saving>, finished: &mut VecDeque<Result<Saved, Error>>, wait: bool) {
    let done = match saving {
        None => false,
        Some(Saving::Thread(thread)) => wait || thread.is_finished(),
        #[cfg(test)]
        Some(Saving::Held(_)) => wait,
    };
    if !done {
        return;
    }
    finished.push_back(match saving.take() {
        None => return,
        Some(Saving::Thread(thread)) => thread.join().unwrap_or(Err(Error::SaveThread)),
        #[cfg(test)]
        Some(Saving::Held(job)) => job(),
    });
}

/// A save that waits until its log exists.
struct Turn {
    number: u64,
    head: Head,
    sections: Vec<Section>,
    /// The end of the old log, until the writer has it.
    end: Option<Batch>,
}

/// How long to wait for the writer.
#[derive(Clone, Copy)]
enum Wait {
    No,
    Until(Instant),
    /// Then nobody else needs to write.
    ToTheEnd,
}

/// A world folder that is open for playing.
pub struct Store {
    disk: Arc<dyn Disk>,
    _lock: Box<dyn Send>,
    epoch: u32,
    build: [u8; 20],
    /// The highest number that any file has had.
    number: u64,
    log: LogWriter,
    pub(crate) writer: Writer,
    /// What waits shall go to disk as soon as the writer is free.
    asked: bool,
    turn: Option<Turn>,
    /// A save was being written when the writer got its work.
    save_beside: bool,
    /// The log can't go on, and nobody has been told why.
    failed: Option<Error>,
    last_flush: Duration,
    slow: Duration,
    saving: Option<Saving>,
    finished: VecDeque<Result<Saved, Error>>,
    unusable: Arc<BTreeSet<u64>>,
    #[cfg(test)]
    pub(crate) hold_saves: bool,
}

/// Takes the lock before anything is read or changed.
fn lock(disk: &dyn Disk) -> Result<Box<dyn Send>, Error> {
    doing(disk.lock(), "locking", "the world folder")?.ok_or(Error::Locked)
}

/// Nobody else opens the world in this folder until the result is dropped.
pub fn hold(folder: &Path) -> Result<Box<dyn Send>, Error> {
    lock(&Folder::new(folder))
}

/// Is there a world in this folder, or what is left of one? Then nobody may begin a new one here.
/// A start that was cut off before the first save leaves nothing that counts.
pub fn has_world(folder: &Path) -> bool {
    match std::fs::read_dir(folder) {
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
        Ok(files) => files.flatten().any(|file| {
            let name = file.file_name().to_string_lossy().into_owned();
            let whole = name.strip_suffix(".dropped").unwrap_or(&name).to_owned();
            let file = std::slice::from_ref(&whole);
            !numbers(file, save_name).is_empty() || !numbers(file, log_name).is_empty() || !older_saves(file).is_empty()
        }),
    }
}

/// A save that a world can go back to, with `Recovery::up_to` its step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Moment {
    pub step: u64,
    pub written: SystemTime,
}

/// All of them, the newest first. Reads only the start of each file, so one may still turn out
/// to be damaged; then the best one before it serves.
pub fn moments(folder: &Path) -> Vec<Moment> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let read = |file: std::fs::DirEntry| {
        let name = [file.file_name().into_string().ok()?];
        if numbers(&name, save_name).is_empty() && older_saves(&name).is_empty() {
            return None;
        }
        let mut start = [0; HEADER];
        std::fs::File::open(file.path()).ok()?.read_exact(&mut start).ok()?;
        Some((step_of(&start)?, file.metadata().ok()?.modified().ok()?))
    };
    let mut all = BTreeMap::new();
    for (step, written) in files.filter_map(read) {
        // The first one of a step tells when the world was there; a start writes it again.
        all.entry(step).and_modify(|w: &mut SystemTime| *w = written.min(*w)).or_insert(written);
    }
    all.into_iter().rev().map(|(step, written)| Moment { step, written }).collect()
}

impl Store {
    /// Starts a new world in a folder that has none, and writes its first save. Try
    /// `recover` first; it says `NoSave` if there is nothing yet.
    pub fn create(folder: &Path, build: [u8; 20], head: &Head, sections: &[Section]) -> Result<Self, Error> {
        let disk = doing(Folder::make(folder), "creating", &folder.to_string_lossy())?;
        Self::create_on(Arc::new(disk), build, head, sections)
    }

    pub(crate) fn create_on(
        disk: Arc<dyn Disk>,
        build: [u8; 20],
        head: &Head,
        sections: &[Section],
    ) -> Result<Self, Error> {
        let lock = lock(&*disk)?;
        let files = doing(disk.list(), "listing", "the world folder")?;
        let older = older_saves(&files);
        if !numbers(&files, save_name).is_empty() || !numbers(&files, log_name).is_empty() || !older.is_empty() {
            return Err(Error::NotEmpty);
        }
        check_writable(head, sections)?;
        let epoch = epoch::raise(&*disk, true)?;
        Self::open(disk, lock, epoch, build, 1, head, sections, Leftover::default())
    }

    /// Writes save `number`, then its log.
    fn open(
        disk: Arc<dyn Disk>,
        lock: Box<dyn Send>,
        epoch: u32,
        build: [u8; 20],
        number: u64,
        head: &Head,
        sections: &[Section],
        old: Leftover,
    ) -> Result<Self, Error> {
        check_writable(head, sections)?;
        let mut saved = write_save(&*disk, number, head, sections)?;
        // Before the log: a full disk may need the space.
        saved.cleaning = if old.dropped.is_empty() {
            clean(&*disk, &old.unusable)
        } else {
            set_aside(&*disk, &old.dropped, &old.earlier)
        }
        .err();
        let log_head = LogHead { build, content: head.content, state: head.hash };
        let log = LogWriter::start(&*disk, &log_name(number), &log_head, head.step)?;
        Ok(Self {
            disk,
            _lock: lock,
            epoch,
            build,
            number,
            log,
            writer: Writer::default(),
            asked: false,
            turn: None,
            save_beside: false,
            failed: None,
            last_flush: Duration::ZERO,
            slow: Duration::ZERO,
            saving: None,
            finished: VecDeque::from([Ok(saved)]),
            unusable: Arc::new(old.unusable),
            #[cfg(test)]
            hold_saves: false,
        })
    }

    /// Higher than at every earlier start of this world.
    pub fn epoch(&self) -> u32 {
        self.epoch
    }

    /// Notes a command, before or after the world carries it out at `step`. It is safe
    /// only after the next `flush`. `player` is a note for tools; the bytes alone are what
    /// a recovery gives to `State::apply`.
    pub fn command(&mut self, step: u64, player: u32, bytes: &[u8]) -> Result<(), Error> {
        self.check_log()?;
        self.log.command(step, player, bytes)
    }

    /// Notes the state hash at `step`, once a second.
    pub fn hash(&mut self, step: u64, hash: StateHash) -> Result<(), Error> {
        self.check_log()?;
        self.log.hash(step, hash)
    }

    /// Puts everything noted so far on disk. `step` is where the world is now. At least
    /// once a second, and whenever a message waits to leave.
    pub fn flush(&mut self, step: u64) -> Result<(), Error> {
        self.note_step(step)?;
        self.go_on(Wait::ToTheEnd).map(drop)
    }

    /// Like `flush`, but another thread does it, and nobody waits. `flushed_up_to` says when
    /// it is done, if `wait_flushed` is called now and then.
    pub fn flush_soon(&mut self, step: u64) -> Result<(), Error> {
        self.note_step(step)?;
        self.go_on(Wait::No).map(drop)
    }

    /// Waits at most this long for everything that is to go to disk. Says whether all of it is
    /// there. An error is the same as one of `flush`.
    pub fn wait_flushed(&mut self, most: Duration) -> Result<bool, Error> {
        self.check_log()?;
        self.go_on(if most.is_zero() { Wait::No } else { Wait::Until(Instant::now() + most) })
    }

    fn check_log(&mut self) -> Result<(), Error> {
        match self.failed.take() {
            Some(e) => Err(e),
            None if self.log.is_broken() => Err(Error::Broken),
            None => Ok(()),
        }
    }

    fn note_step(&mut self, step: u64) -> Result<(), Error> {
        self.check_log()?;
        self.log.reach(step)?;
        self.asked = true;
        Ok(())
    }

    /// Gives the writer one thing after the other. Says whether nothing is left to do.
    fn go_on(&mut self, wait: Wait) -> Result<bool, Error> {
        loop {
            if self.log.is_away() {
                let done = match wait {
                    Wait::No => self.writer.done(Some(Duration::ZERO)),
                    Wait::Until(end) => self.writer.done(Some(end.saturating_duration_since(Instant::now()))),
                    Wait::ToTheEnd => self.writer.done(None),
                };
                match done {
                    Ok(None) => return Ok(false),
                    Ok(Some(work)) => self.take_back(work)?,
                    Err(e) => {
                        self.log.give_up();
                        return Err(e);
                    }
                }
            }
            let Some(work) = self.next_work() else { return Ok(true) };
            // It may be over, and its space free again, before the work comes back.
            self.save_beside = self.saving.is_some();
            match wait {
                Wait::ToTheEnd => self.take_back(work.run())?,
                _ => self.writer.start(work),
            }
        }
    }

    fn next_work(&mut self) -> Option<Work> {
        if self.log.is_broken() {
            return None;
        }
        if let Some(turn) = &mut self.turn {
            let batch = turn.end.take()?;
            let head = LogHead { build: self.build, content: turn.head.content, state: turn.head.hash };
            let next = Next { disk: self.disk.clone(), name: log_name(turn.number), head, step: turn.head.step };
            return Some(Work::new(self.log.take_file()?, batch, Some(next), self.slow));
        }
        if !std::mem::take(&mut self.asked) {
            return None;
        }
        let (file, batch) = self.log.take()?;
        Some(Work::new(file, batch, None, self.slow))
    }

    fn take_back(&mut self, mut work: Work) -> Result<(), Error> {
        // A running save may give its space back.
        if work.is_full && std::mem::take(&mut self.save_beside) {
            collect(&mut self.saving, &mut self.finished, true);
            work = work.run();
        }
        while work.is_full && give_up_oldest(&*self.disk) {
            work = work.run();
        }
        self.last_flush = work.took;
        let Work { file, batch, result, turned, .. } = work;
        self.log.give(file, &batch, result.unwrap_or(Err(Error::LogThread)))?;
        match (turned, self.turn.take()) {
            (Some(Ok(())), Some(turn)) => {
                self.log.begins_anew();
                self.write_save(turn);
            }
            (Some(Err(e)), _) => self.finished.push_back(Err(e)),
            (_, turn) => self.turn = turn,
        }
        Ok(())
    }

    /// How long the last flush took the disk.
    pub fn last_flush(&self) -> Duration {
        self.last_flush
    }

    /// From now on every flush takes this much longer. For tests.
    pub fn slow_down(&mut self, by: Duration) {
        self.slow = by;
    }

    /// How long the log is that is written now. Past `MAX_LOG` nothing can be noted any more,
    /// so save before.
    pub fn log_bytes(&self) -> u64 {
        self.log.bytes()
    }

    /// See `LogWriter::flushed_up_to`.
    pub fn flushed_up_to(&self) -> u64 {
        self.log.flushed_up_to()
    }

    /// Whether a message may leave the server that the world sent out while it was at
    /// `step`, by a command or by computing the step.
    pub fn may_leave(&self, step: u64) -> bool {
        self.flushed_up_to() > step
    }

    /// Starts a save of the world as it is now, between two ticks. Returns when new
    /// commands can be noted again; the save is written by another thread. Every command
    /// carried out before must have been noted before.
    ///
    /// `SaveRunning` and a refused state leave everything as it was. If only the new log
    /// can't be created, the old one goes on and `poll_save` tells of a failed save.
    pub fn begin_save(&mut self, head: Head, sections: Vec<Section>) -> Result<(), Error> {
        self.turn_the_page(head, sections)?;
        self.go_on(Wait::ToTheEnd).map(drop)
    }

    /// Like `begin_save`, but waits for no disk.
    pub fn begin_save_soon(&mut self, head: Head, sections: Vec<Section>) -> Result<(), Error> {
        self.turn_the_page(head, sections)?;
        self.go_on(Wait::No).map(drop)
    }

    /// Ends the old log here; the writer does the rest.
    fn turn_the_page(&mut self, head: Head, sections: Vec<Section>) -> Result<(), Error> {
        self.check_log()?;
        collect(&mut self.saving, &mut self.finished, false);
        if self.turn.is_some() || self.saving.is_some() {
            return Err(Error::SaveRunning);
        }
        check_writable(&head, &sections)?;
        self.log.hash(head.step, head.hash)?;
        // Used up even if this fails: whatever is left of the file is never written again.
        self.number += 1;
        self.turn = Some(Turn { number: self.number, head, sections, end: self.log.set_aside() });
        Ok(())
    }

    fn write_save(&mut self, turn: Turn) {
        let Turn { number, head, sections, .. } = turn;
        let (disk, unusable) = (self.disk.clone(), self.unusable.clone());
        let job: Job = Box::new(move || {
            let mut saved = write_save(&*disk, number, &head, &sections)?;
            saved.cleaning = clean(&*disk, &unusable).err();
            Ok(saved)
        });
        #[cfg(test)]
        if self.hold_saves {
            self.saving = Some(Saving::Held(job));
            return;
        }
        match std::thread::Builder::new().name("save".into()).spawn(job) {
            Ok(thread) => self.saving = Some(Saving::Thread(thread)),
            Err(error) => {
                let name = save_name(number);
                self.finished.push_back(Err(Error::File { doing: "starting a thread for", name, error }));
            }
        }
    }

    /// Whether a save is still being written.
    pub fn is_saving(&self) -> bool {
        if self.turn.is_some() {
            return true;
        }
        match &self.saving {
            None => false,
            Some(Saving::Thread(thread)) => !thread.is_finished(),
            #[cfg(test)]
            Some(Saving::Held(_)) => true,
        }
    }

    /// The next result of a save, without waiting. The first one is the save written when
    /// the store was opened. After a failed one, try again: nothing is lost.
    pub fn poll_save(&mut self) -> Option<Result<Saved, Error>> {
        self.turn_on(Wait::No);
        collect(&mut self.saving, &mut self.finished, false);
        self.finished.pop_front()
    }

    /// Waits for the running save. Returns the next result, if there is one.
    pub fn wait_save(&mut self) -> Option<Result<Saved, Error>> {
        self.turn_on(Wait::ToTheEnd);
        collect(&mut self.saving, &mut self.finished, true);
        self.finished.pop_front()
    }

    /// A save waits for its log first. If the old log fails at that, it is no failed save: the
    /// next flush says it.
    fn turn_on(&mut self, wait: Wait) {
        if self.turn.is_some() {
            if let Err(e) = self.go_on(wait) {
                self.failed = Some(e);
            }
        }
    }

    /// Closes the world in good order: waits for a running save, notes the last hash and
    /// the end. An error of the kind `File` about a save still leaves everything in the log. For an update of build or content, make a save at the same step first, so
    /// that the new build has nothing to replay.
    pub fn finish(mut self, step: u64, hash: StateHash) -> Result<(), Error> {
        self.check_log()?;
        self.go_on(Wait::ToTheEnd)?;
        collect(&mut self.saving, &mut self.finished, true);
        self.log.end(step, hash)?;
        self.finished.drain(..).try_for_each(|r| r.map(drop))
    }
}

/// The lock must not be free while a thread still writes.
impl Drop for Store {
    fn drop(&mut self) {
        self.writer.stop();
        if let Some(Saving::Thread(thread)) = self.saving.take() {
            let _ = thread.join();
        }
    }
}

/// How a world is to be recovered.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Recovery {
    /// Of the running server.
    pub build: [u8; 20],
    pub content: [u8; 32],
    /// An operator accepts that logs of another build or other content are replayed.
    pub accept_other_build: bool,
    /// An operator accepts the replayed state although it differs from what the server had.
    pub accept_difference: bool,
    /// An operator goes back to the start of this step, rounded down to a whole tick, or to
    /// the last batch before the first damage if that is earlier. `u64::MAX` asks only for
    /// the second. Everything later is dropped and listed in the report. When no save with a
    /// log will do, the world goes back to the best older one.
    pub up_to: Option<u64>,
    /// Only a save that was made at exactly the step of `up_to` will do, as `moments` lists them,
    /// and nothing is replayed. Fails without one, before anything is changed.
    pub only_that_save: bool,
}

impl Recovery {
    pub fn new(build: [u8; 20], content: [u8; 32]) -> Self {
        Self { build, content, accept_other_build: false, accept_difference: false, up_to: None, only_that_save: false }
    }
}

/// What recovery found.
#[derive(Debug)]
pub struct Report {
    /// Number and step of the save that was loaded.
    pub save: u64,
    pub save_step: u64,
    /// It is one of the older ones, which have no log.
    pub is_older: bool,
    /// Saves that were refused or are too new: file name and reason.
    pub refused: Vec<(String, String)>,
    pub logs: Vec<LogReport>,
    /// The first step at which the replay had another state than the server.
    pub differs: Option<Difference>,
    /// What is lost by going back. Empty without `Recovery::up_to`.
    pub dropped: Vec<Dropped>,
}

#[derive(Debug)]
pub struct LogReport {
    pub number: u64,
    /// Build and content that wrote it. Nothing if its start never reached the disk.
    pub head: Option<LogHead>,
    pub records: usize,
    pub ending: Ending,
}

/// The part of a log that is not carried out because an operator went back.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Dropped {
    pub file: String,
    /// Commands that can be read but are not carried out.
    pub commands: usize,
    /// The last step that the log knows of.
    pub last_step: Option<u64>,
    /// Why part of it can't be used at all.
    pub damage: Option<String>,
}

impl Display for Dropped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {} commands", self.file, self.commands)?;
        self.last_step.iter().try_for_each(|step| write!(f, ", up to step {step}"))?;
        self.damage.iter().try_for_each(|why| write!(f, "; {why}"))
    }
}

/// What `Store::open` needs to know of the files that are already there.
#[derive(Default)]
struct Leftover {
    /// Saves with good checksums that could not be loaded.
    unusable: BTreeSet<u64>,
    /// Files to set aside.
    dropped: Vec<String>,
    /// Saves of before the step that somebody went back to, by step and number.
    earlier: Vec<(u64, u64)>,
}

/// A recovered world that isn't open for playing yet.
pub struct Recovered<S> {
    disk: Arc<dyn Disk>,
    lock: Box<dyn Send>,
    epoch: u32,
    how: Recovery,
    state: S,
    world: u64,
    next: u64,
    report: Report,
    old: Leftover,
}

/// Loads the newest good save of a world and replays everything after it. `make` builds
/// the state from a save: it reads the sections and translates names.
///
/// Raises the epoch. Fails without changing anything else.
pub fn recover<S: State, E: Display>(
    folder: &Path,
    how: &Recovery,
    make: impl Fn(Head, Vec<Section>) -> Result<S, E>,
) -> Result<Recovered<S>, Error> {
    if !folder.is_dir() {
        return Err(Error::NoSave);
    }
    recover_on(Arc::new(Folder::new(folder)), how, make)
}

pub(crate) fn recover_on<S: State, E: Display>(
    disk: Arc<dyn Disk>,
    how: &Recovery,
    make: impl Fn(Head, Vec<Section>) -> Result<S, E>,
) -> Result<Recovered<S>, Error> {
    let lock = lock(&*disk)?;
    let files = doing(disk.list(), "listing", "the world folder")?;
    let (saves, logs, older) = (numbers(&files, save_name), numbers(&files, log_name), older_saves(&files));
    if saves.is_empty() && (how.up_to.is_none() || older.is_empty()) {
        return Err(Error::NoSave);
    }
    // A `.tmp` counts, too: perhaps it can't be deleted.
    let used = [&saves, &logs, &numbers(&files, new_name), &older.iter().map(|o| o.1).collect()];
    let next = used.iter().filter_map(|n| n.last()).max().map_or(1, |n| n + 1);
    let up_to = match how.up_to {
        None if how.only_that_save => return Err(Error::NoGoodSave { refused: vec![] }),
        Some(step) if !how.only_that_save => Some(step - step % STEPS_PER_TICK),
        target => target,
    };

    let (mut refused, mut unusable) = (Vec::new(), BTreeSet::new());
    let (order, later_saves) = match up_to {
        None => (saves.iter().rev().copied().collect(), false),
        Some(step) => saves_up_to(&*disk, &saves, step, how.only_that_save, &mut refused)?,
    };
    let order = order.into_iter().map(|number| (number, save_name(number), false));
    // Their steps are in their names.
    let fits = |step: u64| up_to.is_some_and(|to| if how.only_that_save { step == to } else { step <= to });
    let back = older.iter().rev().filter(|(step, _)| fits(*step));
    let back = back.map(|&(step, number)| (number, older_name(number, step), true));
    let mut loaded = None;
    for (number, name, is_older) in order.chain(back) {
        let result = match disk.read(&name, MAX_FILE) {
            Ok(bytes) => decode(&bytes),
            Err(e) => {
                refused.push((name, e.to_string()));
                continue;
            }
        };
        let why = match result {
            Ok((head, sections)) => match make(head.clone(), sections) {
                Ok(state) => {
                    loaded = Some((number, head, state, is_older));
                    break;
                }
                Err(e) => e.to_string(),
            },
            // Falling back would play on without what the newer build has done.
            Err(e @ Error::Newer { .. }) => return Err(e.within(&name)),
            Err(e) => e.to_string(),
        };
        unusable.insert(number);
        refused.push((name, why));
    }
    let Some((save, head, mut state, is_older)) = loaded else { return Err(Error::NoGoodSave { refused }) };

    let epoch = epoch::raise(&*disk, false)?;
    let mut run = Replay::new(&head);
    let (mut reports, mut dropped) = (Vec::new(), Vec::new());
    // When going back: nothing after this is carried out. The logs that followed an older save
    // are gone, so the ones that are left don't fit to it.
    let mut stopped = is_older || how.only_that_save;
    for &number in logs.range(save..) {
        let name = log_name(number);
        let damaged =
            |e: Error| Dropped { file: name.clone(), commands: 0, last_step: None, damage: Some(e.to_string()) };
        let bytes = match doing(disk.read(&name, MAX_LOG), "reading", &name) {
            Err(e) if up_to.is_some() => {
                dropped.push(damaged(e));
                stopped = true;
                continue;
            }
            other => other?,
        };
        let Parts { log, damage, later } = match read_parts(&bytes) {
            Err(Error::LogNeverStarted) => {
                reports.push(LogReport { number, head: None, records: 0, ending: Ending::Cut { at: 0 } });
                continue;
            }
            Err(e @ (Error::LogDamaged { .. } | Error::Damaged { .. } | Error::NotOurs { .. })) if up_to.is_some() => {
                dropped.push(damaged(e));
                stopped = true;
                continue;
            }
            other => other.map_err(|e| e.within(&name))?,
        };
        let mut wrong = damage.map(|(at, next)| Error::LogDamaged { at, next });
        let (mut used, mut reached) = (0, false);
        if !stopped && (wrong.is_none() || up_to.is_some()) {
            let has_work = |r: &Record| {
                is_before(r, up_to)
                    && (matches!(r, Record::Command { bytes: [_, ..], .. })
                        || r.step().is_some_and(|s| s > state.step()))
            };
            let LogHead { build, content, .. } = log.head;
            let others = (build, content) != (how.build, how.content);
            if others && !how.accept_other_build && log.records.iter().any(has_work) {
                return Err(Error::OtherBuild { build, content }.within(&name));
            }
            let first = if number == save { belongs_to(&head, &log.head) } else { Ok(()) };
            let result = first.and_then(|()| {
                let result = run.log(&mut state, &log.records, up_to);
                used = run.used;
                reached = result.is_ok() && used < log.records.len();
                result
            });
            wrong = result.err().or(wrong);
        }
        if up_to.is_none() {
            if let Some(e) = wrong {
                return Err(e.within(&name));
            }
        }
        let rest: Vec<&Record> = log.records[used..].iter().chain(&later).filter(|r| **r != Record::End).collect();
        if !rest.is_empty() || wrong.is_some() {
            if let (Some(step), true) = (up_to, reached) {
                // Something is noted for this step or a later one, so the world came here.
                advance_to(&mut state, step)?;
            }
            stopped = true;
            dropped.push(Dropped {
                file: name.clone(),
                commands: rest.iter().filter(|r| matches!(r, Record::Command { bytes: [_, ..], .. })).count(),
                last_step: rest.iter().rev().find_map(|r| r.step()),
                damage: wrong.map(|e| e.to_string()),
            });
        }
        // A killed server may have left records that are only in the memory of the
        // operating system. From here on others may rely on them.
        let flushed = disk.open(&name).and_then(|mut file| file.sync());
        doing(flushed, "flushing", &name)?;
        reports.push(LogReport { number, head: Some(log.head), records: used, ending: log.ending });
    }
    let went_back = stopped || later_saves;
    // Saves are made between two ticks. The log is at its end, so no command is missed.
    let tick = state.step().next_multiple_of(STEPS_PER_TICK);
    advance_to(&mut state, tick)?;
    let later = older.iter().filter(|(step, _)| *step > state.step()).map(|&(step, n)| older_name(n, step));
    // Somebody who didn't go back far enough can go further.
    let now = state.step();
    let earlier = |&n: &u64| {
        let head = readable(&*disk, n).filter(|h| h.step < now && !unusable.contains(&n))?;
        Some((head.step, n))
    };
    let earlier: Vec<_> = if went_back { saves.iter().filter_map(earlier).collect() } else { vec![] };
    let gone = saves.iter().filter(|n| !earlier.iter().any(|(_, e)| e == *n));
    let aside = gone.map(|&n| save_name(n)).chain(logs.iter().map(|&n| log_name(n))).chain(later);
    let old = Leftover { unusable, dropped: aside.filter(|_| went_back).collect(), earlier };
    let report = Report { save, save_step: head.step, is_older, refused, logs: reports, differs: run.differs, dropped };
    Ok(Recovered { disk, lock, epoch, how: how.clone(), state, world: head.world, next, report, old })
}

/// The saves that hold nothing given at `step` or later, best first, and whether there are
/// later ones. A save made at `step` itself may hold some of that, so these come last,
/// oldest first. With `only_at` they are the only ones.
fn saves_up_to(
    disk: &dyn Disk,
    saves: &BTreeSet<u64>,
    step: u64,
    only_at: bool,
    refused: &mut Vec<(String, String)>,
) -> Result<(Vec<u64>, bool), Error> {
    let (mut before, mut at, mut later) = (Vec::new(), VecDeque::new(), false);
    for &number in saves.iter().rev() {
        let name = save_name(number);
        match doing(disk.read(&name, MAX_FILE), "reading", &name).and_then(|bytes| check(&bytes)) {
            Ok(head) if head.step < step && only_at => {}
            Ok(head) if head.step < step => before.push(number),
            Ok(head) if head.step == step => at.push_front(number),
            Ok(head) => {
                later = true;
                refused.push((name, format!("made at step {}, after step {step}", head.step)));
            }
            Err(e @ Error::Newer { .. }) => return Err(e.within(&name)),
            Err(e) => refused.push((name, e.to_string())),
        }
    }
    before.extend(at);
    Ok((before, later))
}

impl<S: State> Recovered<S> {
    pub fn state(&self) -> &S {
        &self.state
    }

    pub fn world(&self) -> u64 {
        self.world
    }

    pub fn epoch(&self) -> u32 {
        self.epoch
    }

    pub fn report(&self) -> &Report {
        &self.report
    }

    /// Opens the world for playing: writes a save of the recovered state and starts its
    /// log.
    ///
    /// Refuses if the replay differed, unless that was accepted.
    pub fn start(self) -> Result<(S, Store), Error> {
        let Recovery { build, content, accept_difference, .. } = self.how;
        if let (Some(d), false) = (self.report.differs, accept_difference) {
            return Err(Error::Differs(d));
        }
        // Only now, with everything read. A file that can't be deleted is in nobody's way.
        let files = doing(self.disk.list(), "listing", "the world folder")?;
        let _ = sweep(&*self.disk, &files);
        let sections = self.state.sections();
        let head = Head::new(self.state.step(), self.world, content, &sections);
        let store = Store::open(self.disk, self.lock, self.epoch, build, self.next, &head, &sections, self.old)?;
        Ok((self.state, store))
    }
}
