//! Stops the computer at every single file operation, restarts, recovers, compares.

use crate::common::{Toy, BUILD, CONTENT};
use crate::disk::Disk;
use crate::sim::{Crash, Sim};
use crate::store::recover_on;
use crate::{Error, Recovered, Recovery, State, Store, KEPT_SAVES};
use ff_base::Rng;
use std::io::ErrorKind;
use std::sync::Arc;
use std::time::Duration;

const CRASHES: [Crash; 4] = [Crash::Killed, Crash::PowerCut, Crash::PowerCutMixed, Crash::PowerCutSectors];

fn how() -> Recovery {
    Recovery::new(BUILD, CONTENT)
}

fn open(disk: &Sim, how: &Recovery) -> Result<Recovered<Toy>, Error> {
    recover_on(Arc::new(disk.clone()), how, Toy::load)
}

fn is_full(e: &Error) -> bool {
    matches!(e, Error::File { error, .. } if error.kind() == ErrorKind::StorageFull)
}

fn toy() -> Toy {
    Toy::new(3, 8)
}

/// One world and what must be true of it.
struct Life {
    disk: Sim,
    /// All commands that count: those a recovery brought back, and those given since.
    commands: Vec<(u64, Vec<u8>)>,
    /// How many commands, and which step, a flush has promised.
    promised: (usize, u64),
    epochs: Vec<u32>,
    rng: Rng,
    /// Saves are written by a real thread instead of at a chosen step.
    threads: bool,
    /// Nobody waits for a flush. Without `threads` the disk does its work at chosen moments.
    soon: bool,
    /// The longest command, in bytes.
    longest: u64,
    /// Saves that found no space while play went on.
    failed_saves: u32,
}

/// How far a session comes, and what it does at the end.
struct Session {
    steps: u64,
    save_every: u64,
    finish: bool,
}

impl Life {
    fn new(seed: u64) -> Self {
        let rng = Rng::new(seed, "life");
        Self {
            disk: Sim::new(),
            commands: vec![],
            promised: (0, 0),
            epochs: vec![],
            rng,
            threads: false,
            soon: false,
            longest: 4,
            failed_saves: 0,
        }
    }

    fn new_epoch(&mut self, epoch: u32) {
        assert!(self.epochs.last().is_none_or(|&last| epoch > last), "epoch {epoch} after {:?}", self.epochs);
        self.epochs.push(epoch);
    }

    /// Recovers and checks all promises.
    fn recover(&mut self) -> Result<Option<(Toy, Store)>, Error> {
        let recovered = match open(&self.disk, &how()) {
            Err(Error::NoSave) => {
                assert_eq!(self.promised, (0, 0), "the world is gone");
                return Ok(None);
            }
            other => other?,
        };
        self.new_epoch(recovered.epoch());
        let state = recovered.state();
        let applied = state.applied as usize;
        assert!(applied >= self.promised.0 && state.step >= self.promised.1, "a flushed step is lost");
        assert!(recovered.report().differs.is_none(), "{:?}", recovered.report());
        assert_eq!(*state, toy().straight(&self.commands[..applied], state.step));
        self.commands.truncate(applied);
        self.promised = (applied, state.step);
        recovered.start().map(Some)
    }

    /// Opens the world and plays. An error is only allowed when the computer is off or the
    /// disk was full.
    fn play(&mut self, session: &Session) {
        match self.try_play(session) {
            Ok(()) => {}
            Err(e) => {
                assert!(self.disk.is_off() || self.disk.has_failed() || (is_full(&e) && self.disk.was_full()), "{e}")
            }
        }
    }

    fn try_play(&mut self, session: &Session) -> Result<(), Error> {
        let (mut world, mut store) = match self.recover()? {
            Some(open) => open,
            None => {
                let (world, disk) = (toy(), Arc::new(self.disk.clone()));
                let store = Store::create_on(disk, BUILD, &world.head(), &world.sections())?;
                self.new_epoch(store.epoch());
                (world, store)
            }
        };
        store.hold_saves = !self.threads;
        store.writer.hold = !self.threads;
        let mut write_at = None;
        let end = world.step + session.steps;
        while world.step < end {
            if world.step.is_multiple_of(session.save_every) && !store.is_saving() {
                if self.soon {
                    store.begin_save_soon(world.head(), world.sections())?;
                } else {
                    store.begin_save(world.head(), world.sections())?;
                    self.promised = (self.commands.len(), world.step);
                }
                write_at = Some(world.step + self.rng.below(session.save_every));
            }
            for _ in 0..self.rng.below(3) {
                let command: Vec<u8> =
                    (0..1 + self.rng.below(self.longest)).map(|_| self.rng.next_u64() as u8).collect();
                store.command(world.step, 1, &command)?;
                world.apply(&command);
                self.commands.push((world.step, command));
            }
            world.advance();
            if self.rng.below(12) == 0 {
                store.hash(world.step, world.head().hash)?;
            }
            if self.soon {
                if self.rng.below(3) == 0 {
                    store.flush_soon(world.step)?;
                }
                if self.rng.below(3) == 0 {
                    store.writer.let_go();
                }
                store.wait_flushed(Duration::ZERO)?;
                let safe = store.flushed_up_to();
                assert!(safe <= world.step && safe >= self.promised.1);
                self.promised = (self.commands.iter().filter(|c| c.0 < safe).count(), safe);
            } else if self.rng.below(5) == 0 {
                store.flush(world.step)?;
                assert!(store.may_leave(world.step - 1) && !store.may_leave(world.step));
                self.promised = (self.commands.len(), world.step);
            }
            if !self.threads && write_at.is_some_and(|at| at <= world.step) {
                write_at = None;
                while let Some(result) = store.wait_save() {
                    match result {
                        // Only the save has failed: play goes on.
                        Err(e) if (is_full(&e) || self.disk.has_failed()) && !self.disk.is_off() => {
                            self.failed_saves += 1
                        }
                        result => result?.cleaning.map_or(Ok(()), Err)?,
                    }
                }
            }
        }
        if session.finish {
            store.finish(world.step, world.head().hash)?;
            self.promised = (self.commands.len(), world.step);
        }
        Ok(())
    }

    /// After a session that wasn't stopped: nothing is left lying around.
    fn check_few_files(&self) {
        let names = self.disk.names();
        let count = |end: &str| names.iter().filter(|n| n.ends_with(end)).count();
        assert!(count(".save") <= KEPT_SAVES + 1 && count(".tmp") == 0, "{names:?}");
        // The newest few, and one for each span; the spans double: 10 steps in tests.
        assert!(count(".older") <= 8 + crate::store::KEPT_OLDER, "{names:?}");
    }

    /// Every way of falling back to an older save ends in the same state.
    fn check_older_saves(&self) {
        let saves: Vec<String> = self.disk.names().into_iter().filter(|n| n.ends_with(".save")).collect();
        let mut expected = None;
        for bad in 0..saves.len() {
            let disk = self.disk.copy();
            for name in saves.iter().rev().take(bad) {
                disk.change(name, |f| f[100] ^= 1);
            }
            let r = open(&disk, &how()).unwrap();
            assert_eq!(r.report().refused.len(), bad);
            assert!(r.report().differs.is_none(), "{bad} of {saves:?} bad: {:?}", r.report());
            assert_eq!(expected.get_or_insert_with(|| r.state().clone()), r.state(), "{bad} of {saves:?} bad");
        }
        // With all of them bad, going back finds the best of the older ones.
        let disk = self.disk.copy();
        saves.iter().for_each(|name| disk.change(name, |f| f[100] ^= 1));
        let older = steps_of_older(&disk);
        let back = Recovery { up_to: Some(u64::MAX), ..how() };
        for &step in older.iter().rev() {
            let r = open(&disk, &back).unwrap();
            assert!(r.report().is_older && r.report().save_step == step, "{step} {:?}", r.report());
            let applied = r.state().applied as usize;
            assert_eq!(*r.state(), toy().straight(&self.commands[..applied], step));
            let name = disk.names().into_iter().rfind(|n| n.ends_with(".older")).unwrap();
            drop(r);
            disk.remove(&name).unwrap();
        }
        assert!(matches!(open(&disk, &back), Err(Error::NoGoodSave { .. } | Error::NoSave)));
    }
}

const LONG: Session = Session { steps: 75, save_every: 12, finish: true };
const SHORT: Session = Session { steps: 10, save_every: 6, finish: false };

fn waiting_or_not(seed: u64, soon: bool) -> Life {
    Life { soon, ..Life::new(seed) }
}

#[test]
fn stopped_at_every_operation() {
    stops_at_every_operation(false);
}

#[test]
fn stopped_at_every_operation_while_nobody_waits_for_the_disk() {
    stops_at_every_operation(true);
}

fn stops_at_every_operation(soon: bool) {
    let mut whole = waiting_or_not(1, soon);
    whole.play(&LONG);
    let all = whole.disk.changes();
    assert!(all > 100, "{all}");
    for at in 1..=all {
        for crash in CRASHES {
            let mut life = waiting_or_not(1, soon);
            life.disk.stop_in(at, at);
            life.play(&LONG);
            assert!(life.disk.is_off());
            life.disk.restart(crash);
            life.play(&SHORT);
            // `SHORT` leaves without a word, like a killed server.
            life.disk.restart(crash);
            life.check_older_saves();
            life.play(&SHORT);
            life.check_few_files();
            assert!(life.epochs.len() >= 2);
        }
    }
}

#[test]
fn stopped_again_during_every_operation_of_the_recovery() {
    // The first crash: long ago, right after a new log, in the middle of a save.
    let mut whole = Life::new(2);
    whole.play(&LONG);
    let all = whole.disk.changes();
    for first in (1..=all).step_by(7) {
        for second in 1..=22 {
            for crash in CRASHES {
                let mut life = Life::new(2);
                for at in [first, second, second] {
                    life.disk.stop_in(at, at * 3 + second);
                    life.play(&LONG);
                    assert!(life.disk.is_off());
                    life.disk.restart(crash);
                }
                life.play(&SHORT);
            }
        }
    }
}

#[test]
fn many_random_lives() {
    for seed in 0..400 {
        let mut life = Life::new(seed);
        // Every fourth with real threads, so that log and save are written at once.
        life.threads = seed % 4 == 0;
        life.soon = seed % 5 < 3;
        life.longest = [4, 4, 60][seed as usize % 3];
        for _ in 0..6 {
            let at = 1 + life.rng.below(150);
            life.disk.stop_in(at, seed);
            if seed % 3 == 0 {
                life.disk.leave_space(life.rng.below(3000) as usize);
            }
            let session = Session {
                steps: 20 + life.rng.below(80),
                save_every: 3 * (1 + life.rng.below(8)),
                finish: life.rng.below(3) == 0,
            };
            life.play(&session);
            life.disk.restart(CRASHES[life.rng.below(CRASHES.len() as u64) as usize]);
            life.disk.leave_space(usize::MAX);
        }
        life.check_older_saves();
        life.play(&SHORT);
        life.check_few_files();
    }
}

#[test]
fn every_operation_may_fail() {
    for soon in [false, true] {
        let mut whole = waiting_or_not(1, soon);
        whole.play(&LONG);
        for at in 1..=whole.disk.changes() {
            for crash in CRASHES {
                let mut life = waiting_or_not(1, soon);
                life.disk.fail_in(at);
                life.play(&LONG);
                life.disk.restart(crash);
                life.check_older_saves();
                life.play(&SHORT);
            }
        }
    }
}

/// The new log is there, but its flush was refused, so the old one goes on.
#[test]
fn a_started_log_that_was_given_up_is_passed_over() {
    // After the hash in the old log: create, write, flush, flush the name.
    for fails in [5, 6] {
        let (mut world, disk) = (toy(), Sim::new());
        let mut store = Store::create_on(Arc::new(disk.clone()), BUILD, &world.head(), &world.sections()).unwrap();
        store.wait_save().unwrap().unwrap();
        disk.stick("0000000002.log");
        disk.fail_in(fails);
        store.begin_save(world.head(), world.sections()).unwrap();
        assert!(store.wait_save().unwrap().is_err());
        store.command(0, 1, &[1, 2]).unwrap();
        world.apply(&[1, 2]);
        store.finish(0, world.head().hash).unwrap();
        disk.restart(Crash::Killed);
        assert!(disk.names().contains(&"0000000002.log".into()));
        let r = open(&disk, &how()).unwrap();
        assert_eq!((r.state(), r.report().differs), (&world, None));
    }
}

#[test]
fn a_full_disk_at_every_byte() {
    let mut played_on = 0;
    for space in (0..6000).step_by(11) {
        for crash in CRASHES {
            let mut life = waiting_or_not(4, space % 2 == 0);
            life.play(&SHORT);
            life.disk.leave_space(space);
            life.play(&LONG);
            played_on += life.failed_saves;
            life.disk.restart(crash);
            life.disk.leave_space(usize::MAX);
            life.play(&SHORT);
            life.check_older_saves();
        }
    }
    assert!(played_on > 100, "{played_on}");
}

#[test]
fn after_a_failed_flush_nothing_is_accepted() {
    let world = toy();
    let disk = Sim::new();
    let mut store = Store::create_on(Arc::new(disk.clone()), BUILD, &world.head(), &world.sections()).unwrap();
    store.command(0, 1, &[1]).unwrap();
    disk.stop_in(1, 1);
    assert!(matches!(store.flush(1), Err(Error::File { .. })));
    // The disk works again, but what it holds is unknown.
    disk.restart(Crash::Killed);
    assert!(matches!(store.flush(1), Err(Error::Broken)));
    assert!(matches!(store.command(1, 1, &[1]), Err(Error::Broken)));
    assert!(matches!(store.begin_save(world.head(), world.sections()), Err(Error::Broken)));
    assert_eq!(store.flushed_up_to(), 0);
}

#[test]
fn a_failed_save_loses_nothing() {
    let mut world = toy();
    let disk = Sim::new();
    let mut store = Store::create_on(Arc::new(disk.clone()), BUILD, &world.head(), &world.sections()).unwrap();
    store.wait_save().unwrap().unwrap();
    store.hold_saves = true;
    store.begin_save(world.head(), world.sections()).unwrap();
    assert!(matches!(store.begin_save(world.head(), world.sections()), Err(Error::SaveRunning)));
    disk.stop_in(2, 1);
    assert!(store.wait_save().unwrap().is_err());
    disk.restart(Crash::Killed);
    store.command(0, 1, &[1, 2]).unwrap();
    world.apply(&[1, 2]);
    (0..6).for_each(|_| world.advance());
    store.begin_save(world.head(), world.sections()).unwrap();
    assert_eq!(store.wait_save().unwrap().unwrap().number, 3);
    store.finish(world.step, world.head().hash).unwrap();
    disk.change("0000000003.save", |f| f.clear());
    let r = open(&disk, &how()).unwrap();
    assert_eq!((r.state(), r.report().save, r.report().logs.len()), (&world, 1, 3));
}

#[test]
fn a_missing_log_is_noticed() {
    let mut life = Life::new(3);
    life.play(&LONG);
    let disk = life.disk;
    let saves: Vec<String> = disk.names().into_iter().filter(|n| n.ends_with(".save")).collect();
    let newest = saves.last().unwrap();
    disk.change(newest, |f| f.clear());
    disk.remove(&saves[saves.len() - 2].replace("save", "log")).unwrap();
    let r = open(&disk, &how()).unwrap();
    let step = r.report().differs.unwrap().step;
    assert!(step > r.report().save_step, "{:?}", r.report());
    assert!(matches!(r.start(), Err(Error::Differs(_))));
}

/// Two hundred steps with a save every 30, and what happened in them.
fn long_life(seed: u64) -> Life {
    let mut life = Life::new(seed);
    life.play(&Session { steps: 200, save_every: 30, finish: true });
    life
}

#[test]
fn restarts_do_not_push_out_older_saves() {
    let mut life = long_life(5);
    let older = saves(&life.disk);
    for _ in 0..20 {
        life.play(&Session { steps: 0, save_every: 1, finish: false });
    }
    let kept = saves(&life.disk);
    assert_eq!(kept.len(), KEPT_SAVES);
    assert_eq!(kept[..4], older[1..], "all restarts together count as one");
    life.check_older_saves();
}

fn steps_of_older(disk: &Sim) -> Vec<u64> {
    let names = disk.names().into_iter().filter(|n| n.ends_with(".older"));
    names.map(|n| n.split('.').nth(1).unwrap().parse().unwrap()).collect()
}

/// The longer ago, the further apart, and always one from the first half of the game.
#[test]
fn a_few_older_saves_stay_from_the_whole_game() {
    let mut life = Life::new(12);
    for n in 1..=60 {
        life.play(&Session { steps: 21, save_every: 6, finish: true });
        let (now, older) = (n * 21, steps_of_older(&life.disk));
        assert!(older.len() <= 9 + crate::store::KEPT_OLDER && older.is_sorted(), "{older:?}");
        assert!(n < 4 || older[0] <= now / 2 + 21, "{older:?} at {now}");
        // No gap is much longer than the time since.
        assert!(older.windows(2).all(|w| w[1] - w[0] <= 3 * (now - w[1]) + 42), "{older:?} at {now}");
    }
    life.check_few_files();
    life.check_older_saves();
}

/// Going back to one of them sets everything later aside, and the world plays on.
#[test]
fn a_world_goes_on_from_an_older_save() {
    let mut life = Life::new(13);
    life.play(&Session { steps: 200, save_every: 6, finish: true });
    let older = steps_of_older(&life.disk);
    let chosen = older[older.len() / 2];
    let back = Recovery { up_to: Some(chosen + 1), ..how() };
    for crash in CRASHES {
        for at in 1..40 {
            let disk = life.disk.copy();
            disk.stop_in(at, at);
            let _ = open(&disk, &back).and_then(Recovered::start);
            disk.restart(crash);
            let step = open(&disk, &how()).unwrap().state().step;
            assert!([chosen, 201].contains(&step), "{step} {chosen}");
            if step == 201 {
                continue;
            }
            // Play goes on, and later all its saves are lost: never back into the other history.
            let mut after = Life { disk: disk.copy(), ..Life::new(at) };
            after.commands = life.commands.iter().filter(|c| c.0 < chosen).cloned().collect();
            after.play(&Session { steps: 24, save_every: 3, finish: true });
            after.check_older_saves();
        }
    }
    let r = open(&life.disk, &back).unwrap();
    assert!(r.report().is_older && r.state().step == chosen && !r.report().dropped.is_empty(), "{:?}", r.report());
    drop(r.start().unwrap());
    let set_aside = life.disk.names().iter().filter(|n| n.ends_with(".older.dropped")).count();
    assert_eq!((steps_of_older(&life.disk).last(), set_aside > 0), (Some(&chosen), true));
    life.commands.retain(|c| c.0 < chosen);
    life.promised = (0, 0);
    life.play(&Session { steps: 100, save_every: 6, finish: true });
    life.check_older_saves();
}

/// They are only a comfort: with no space left they go, and the world plays on.
#[test]
fn older_saves_make_room_on_a_full_disk() {
    let mut life = Life::new(14);
    life.play(&Session { steps: 200, save_every: 6, finish: true });
    let before = steps_of_older(&life.disk);
    life.disk.leave_space(150);
    life.try_play(&Session { steps: 9, save_every: 100, finish: true }).unwrap();
    let after = steps_of_older(&life.disk);
    // Also for the log alone, while nothing is saved.
    let disk = life.disk.copy();
    let (_, mut store) = open(&disk, &how()).unwrap().start().unwrap();
    let left = steps_of_older(&disk).len();
    disk.leave_space(100);
    store.command(store.flushed_up_to(), 1, &[7; 200]).unwrap();
    store.flush(store.flushed_up_to()).unwrap();
    assert!(left > 1 && disk.was_full() && steps_of_older(&disk).len() < left);
    drop(store);
    // With nothing else there, a new save still gets a higher number.
    let disk = life.disk.copy();
    let others = disk.names().into_iter().filter(|n| n.ends_with(".save") || n.ends_with(".log"));
    others.for_each(|n| disk.remove(&n).unwrap());
    let number = |n: &String| n[..10].parse::<u64>().unwrap();
    let last = disk.names().iter().filter(|n| n.ends_with(".older")).map(number).max().unwrap();
    drop(open(&disk, &Recovery { up_to: Some(u64::MAX), ..how() }).unwrap().start().unwrap());
    assert!(number(&saves(&disk)[0]) > last);
    // The oldest went first. What has become an older one since stands behind them, and thinning, which goes on, may
    // take one from the middle.
    let of_before: Vec<u64> = after.iter().copied().filter(|step| Some(step) <= before.last()).collect();
    assert!(life.disk.was_full() && of_before.len() < before.len(), "{before:?} {after:?}");
    assert!(after[0] > before[0] && of_before.iter().all(|step| before.contains(step)), "{before:?} {after:?}");
}

fn saves(disk: &Sim) -> Vec<String> {
    disk.names().into_iter().filter(|n| n.ends_with(".save")).collect()
}

#[test]
fn unreadable_saves_do_not_count_as_kept() {
    let mut life = long_life(6);
    let older = saves(&life.disk);
    assert_eq!(older.len(), KEPT_SAVES);
    // One is damaged, one has good checksums but can't be loaded.
    let (rotten, refused) = (&older[2], older[4].clone());
    life.disk.change(rotten, |f| f[100] ^= 1);
    let step = crate::file::check(&life.disk.read(&refused, u64::MAX).unwrap()).unwrap().step;
    let make = |head: crate::Head, sections| match Toy::load(head.clone(), sections) {
        Ok(toy) if head.step != step => Ok(toy),
        _ => Err("no"),
    };
    let r = recover_on(Arc::new(life.disk.clone()), &how(), make).unwrap();
    assert_eq!(r.report().refused, [(refused, "no".into())]);
    let (_, store) = r.start().unwrap();
    drop(store);
    assert_eq!(saves(&life.disk)[..5], older[..5], "four of these can be used, and the new one");
    life.new_epoch(2);
    life.play(&SHORT);
}

#[test]
fn a_leftover_that_cannot_be_deleted_is_in_nobodys_way() {
    let life = long_life(7);
    let next = life.disk.names().iter().filter_map(|n| n.split('.').next()?.parse::<u64>().ok()).max().unwrap() + 1;
    let name = format!("{next:010}.save.tmp");
    drop(life.disk.create(&name).unwrap());
    life.disk.stick(&name);
    let (_, mut store) = open(&life.disk, &how()).unwrap().start().unwrap();
    let saved = store.wait_save().unwrap().unwrap();
    assert!(saved.number > next && saved.cleaning.is_some());
}

/// The log goes on when only the save has no space, and it gets the space back.
#[test]
fn a_save_that_does_not_fit_gives_the_space_back_to_the_log() {
    let (mut world, disk) = (toy(), Sim::new());
    let mut store = Store::create_on(Arc::new(disk.clone()), BUILD, &world.head(), &world.sections()).unwrap();
    store.wait_save().unwrap().unwrap();
    store.hold_saves = true;
    // The new log fits, the save doesn't. The log first finds the disk full, too.
    disk.leave_space(311);
    store.begin_save(world.head(), world.sections()).unwrap();
    let command = [5; 40];
    disk.fill("0000000002.save.tmp");
    store.command(0, 1, &command).unwrap();
    world.apply(&command);
    store.flush(1).unwrap();
    assert!(disk.was_full() && is_full(&store.wait_save().unwrap().unwrap_err()));
    assert!(disk.names().iter().all(|n| !n.ends_with(".tmp")), "{:?}", disk.names());
    // Not even a new log fits.
    disk.leave_space(50);
    world.advance();
    (0..2).for_each(|_| world.advance());
    store.begin_save(world.head(), world.sections()).unwrap();
    assert!(is_full(&store.wait_save().unwrap().unwrap_err()));
    disk.leave_space(usize::MAX);
    store.command(3, 1, &[6]).unwrap();
    world.apply(&[6]);
    store.flush(3).unwrap();
    drop(store);
    disk.restart(Crash::PowerCut);
    assert_eq!(open(&disk, &how()).unwrap().state(), &world);
}

#[test]
fn a_log_of_another_build_must_be_accepted() {
    for finish in [true, false] {
        // Without a save at its end; `a_clean_stop_lets_another_layout_take_over` has one.
        let mut life = Life::new(8);
        life.play(&Session { steps: 40, save_every: 100, finish });
        for other in [Recovery::new([1; 20], CONTENT), Recovery::new(BUILD, [1; 32])] {
            let error = open(&life.disk, &other).map(drop).unwrap_err();
            assert!(
                matches!(&error, Error::In { error, .. } if matches!(**error, Error::OtherBuild { .. })),
                "{error}"
            );
            let accepted = open(&life.disk, &Recovery { accept_other_build: true, ..other }).unwrap();
            assert_eq!(accepted.state(), open(&life.disk.copy(), &how()).unwrap().state());
        }
    }
}

/// Damages one log of a long life and goes back to different steps.
#[test]
fn an_operator_can_go_back() {
    let life = long_life(9);
    let logs: Vec<String> = life.disk.names().into_iter().filter(|n| n.ends_with(".log")).collect();
    let whole = open(&life.disk.copy(), &how()).unwrap().report().save_step;
    assert!(whole > 170);
    for step in (90..=205).chain([u64::MAX]) {
        for damaged in [None, Some(&logs[2])] {
            let disk = life.disk.copy();
            if let Some(log) = damaged {
                // Everything after this log depends on it.
                disk.change(log, |f| f[250] ^= 1);
                saves(&disk).iter().skip(3).for_each(|s| disk.change(s, |f| f[100] ^= 1));
                assert!(open(&disk, &how()).is_err());
            }
            let r = open(&disk, &Recovery { up_to: Some(step), ..how() }).unwrap();
            let at = r.state().step;
            let wanted = (step - step % 3).min(200u64.next_multiple_of(3));
            assert!(if damaged.is_none() { at == wanted } else { at <= wanted }, "{at} {step} {damaged:?}");
            let given: Vec<_> = life.commands.iter().filter(|c| c.0 < at).cloned().collect();
            let applied = r.state().applied as usize;
            assert!(applied == given.len() || damaged.is_some(), "{applied} of {} at {at}", given.len());
            assert_eq!(*r.state(), toy().straight(&life.commands[..applied], at));
            let dropped: usize = r.report().dropped.iter().map(|d| d.commands).sum();
            let lost = life.commands.len() - applied;
            assert!(if damaged.is_none() { dropped == lost } else { dropped <= lost }, "{:?}", r.report());
            let damage = r.report().dropped.iter().any(|d| d.damage.is_some());
            assert!(if step == u64::MAX { damage == damaged.is_some() } else { !damage || damaged.is_some() });
            let state = r.state().clone();
            let went_back = lost > 0;
            let (_, store) = r.start().unwrap();
            drop(store);
            assert_eq!(open(&disk, &how()).unwrap().state(), &state);
            assert!(!went_back || saves(&disk).len() == 1, "{:?}", disk.names());
            assert!(!went_back || disk.names().contains(&format!("{}.dropped", logs[4])));
        }
    }
}

#[test]
fn exact_recovery_does_not_round_down_to_another_save() {
    let life = long_life(11);
    let back = Recovery { up_to: Some(151), only_that_save: true, ..how() };
    assert!(matches!(open(&life.disk, &back), Err(Error::NoGoodSave { .. })));
}

#[test]
fn exact_recovery_requires_a_target() {
    let life = long_life(11);
    let back = Recovery { only_that_save: true, ..how() };
    assert!(matches!(open(&life.disk, &back), Err(Error::NoGoodSave { .. })));
}

#[test]
fn failed_exact_recovery_leaves_the_epoch_alone() {
    let life = long_life(11);
    let before = life.disk.read("epoch", 8192).unwrap();
    let back = Recovery { up_to: Some(153), only_that_save: true, ..how() };
    assert!(matches!(open(&life.disk, &back), Err(Error::NoGoodSave { .. })));
    assert!(life.disk.read("epoch", 8192).unwrap() == before);
}

/// The save of the chosen moment itself is loaded: what came before it may be damaged or play
/// differently by now. When it can't be read, nothing happens.
#[test]
fn a_player_goes_back_to_one_save() {
    let life = long_life(11);
    let kept = saves(&life.disk);
    let (before, chosen) = (&kept[1], &kept[2]);
    let head = crate::file::check(&life.disk.read(chosen, crate::MAX_FILE).unwrap()).unwrap();
    let back = Recovery { up_to: Some(head.step), only_that_save: true, ..how() };
    let was = life.commands.iter().filter(|c| c.0 < head.step).count();

    let disk = life.disk.copy();
    disk.change(&before.replace(".save", ".log"), |f| f[250] ^= 1);
    let r = open(&disk, &back).unwrap();
    assert_eq!((r.report().save_step, r.state().step), (head.step, head.step));
    assert!(r.state().applied as usize >= was);
    let state = r.state().clone();
    drop(r.start().unwrap());
    assert_eq!(open(&disk, &how()).unwrap().state(), &state);
    // That was not far enough.
    let step = crate::file::check(&life.disk.read(before, crate::MAX_FILE).unwrap()).unwrap().step;
    let r = open(&disk, &Recovery { up_to: Some(step), ..back.clone() }).unwrap();
    assert_eq!((r.report().is_older, r.state().step), (true, step));
    drop(r.start().unwrap());
    assert_eq!(open(&disk, &how()).unwrap().state().step, step);

    let disk = life.disk.copy();
    disk.change(chosen, |f| *f.last_mut().unwrap() ^= 1);
    let names = disk.names();
    assert!(matches!(open(&disk, &back).map(drop), Err(Error::NoGoodSave { .. })));
    assert_eq!(disk.names(), names);
}

/// Stopped at any point of going back, the next start finds either the whole old world or
/// the one that was chosen.
#[test]
fn stopped_while_going_back() {
    let life = long_life(10);
    let back = Recovery { up_to: Some(100), ..how() };
    let chosen = open(&life.disk.copy(), &back).unwrap().state().clone();
    let old = open(&life.disk.copy(), &how()).unwrap().state().clone();
    let mut seen = [0, 0];
    for at in 1..60 {
        for crash in CRASHES {
            let disk = life.disk.copy();
            disk.stop_in(at, at);
            let _ = open(&disk, &back).and_then(Recovered::start);
            disk.restart(crash);
            let r = open(&disk, &how()).unwrap();
            assert!(*r.state() == chosen || *r.state() == old);
            seen[usize::from(*r.state() == chosen)] += 1;
        }
    }
    assert!(seen[0] > 5 && seen[1] > 5, "{seen:?}");
}

/// The save gave its space back before anybody asked how the flush went.
#[test]
fn a_flush_beside_a_save_that_failed_is_tried_again() {
    let (mut world, disk) = (toy(), Sim::new());
    let mut store = Store::create_on(Arc::new(disk.clone()), BUILD, &world.head(), &world.sections()).unwrap();
    store.wait_save().unwrap().unwrap();
    store.hold_saves = true;
    store.writer.hold = true;
    disk.leave_space(311);
    store.begin_save(world.head(), world.sections()).unwrap();
    disk.fill("0000000002.save.tmp");
    let command = [5; 40];
    store.command(0, 1, &command).unwrap();
    world.apply(&command);
    store.flush_soon(1).unwrap();
    store.writer.let_go();
    assert!(disk.was_full() && is_full(&store.wait_save().unwrap().unwrap_err()));
    assert!(store.wait_flushed(Duration::ZERO).unwrap());
    drop(store);
    disk.restart(Crash::PowerCut);
    (0..3).for_each(|_| world.advance());
    assert_eq!(open(&disk, &how()).unwrap().state(), &world);
}

/// What is noted while a flush or a new log is on its way comes after it, in whichever log goes on.
#[test]
fn play_goes_on_while_the_disk_works() {
    for new_log_fails in [false, true] {
        let (mut world, disk) = (toy(), Sim::new());
        let mut store = Store::create_on(Arc::new(disk.clone()), BUILD, &world.head(), &world.sections()).unwrap();
        store.wait_save().unwrap().unwrap();
        store.writer.hold = true;
        let act = |world: &mut Toy, store: &mut Store, byte| {
            store.command(world.step, 1, &[byte]).unwrap();
            world.apply(&[byte]);
            world.advance();
        };
        act(&mut world, &mut store, 1);
        store.flush_soon(1).unwrap();
        act(&mut world, &mut store, 2);
        act(&mut world, &mut store, 3);
        store.begin_save_soon(world.head(), world.sections()).unwrap();
        assert!(store.is_saving());
        assert!(matches!(store.begin_save_soon(world.head(), world.sections()), Err(Error::SaveRunning)));
        act(&mut world, &mut store, 4);
        store.flush_soon(4).unwrap();
        assert!(!store.wait_flushed(Duration::ZERO).unwrap() && store.flushed_up_to() == 0);
        store.writer.let_go();
        assert!(!store.wait_flushed(Duration::ZERO).unwrap());
        assert_eq!(store.flushed_up_to(), 1);
        if new_log_fails {
            // After the end of the old log: create.
            disk.fail_in(3);
        }
        store.writer.let_go();
        assert!(!store.wait_flushed(Duration::ZERO).unwrap());
        assert_eq!(store.flushed_up_to(), 3);
        store.writer.let_go();
        assert!(store.wait_flushed(Duration::ZERO).unwrap());
        assert!(store.may_leave(3) && !store.may_leave(4));
        assert_eq!(store.wait_save().unwrap().is_err(), new_log_fails);
        drop(store);
        disk.restart(Crash::PowerCut);
        let r = open(&disk, &how()).unwrap();
        // A recovery ends with a whole tick.
        (0..2).for_each(|_| world.advance());
        assert_eq!((r.state(), r.report().save), (&world, if new_log_fails { 1 } else { 2 }));
    }
}
