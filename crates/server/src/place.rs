//! One world of this server with everything that belongs to it alone: what is saved, its
//! folder, and the news of the running tick. The home world is one, each round another.

use crate::game::{Entry, Game};
use crate::guest::{Guest, News};
use crate::server::{say, Options};
use ff_api::Refusal;
use ff_base::{Section, Wire, STEPS_PER_SECOND, STEPS_PER_TICK};
use ff_net::ConnectionId;
use ff_protocol::ServerMessage;
use ff_save::{Head, State, Store};

/// The next part of a snapshot waits while more bytes than this wait for a slow line.
pub(crate) const ROOM_FOR_PARTS: usize = 256 << 10;
/// The world never runs further ahead of its log than this: 2 seconds. On a disk that is slower
/// still, everything waits for it.
const MOST_AHEAD: u64 = 2 * STEPS_PER_SECOND;

/// The save before something big may be as old as this, so that many such things in a row don't push
/// the other saves out.
const POINT_STEPS: u64 = 60 * STEPS_PER_SECOND;

/// What the guests of a place are to be told.
pub(crate) type Out = Vec<(ConnectionId, Vec<ServerMessage>)>;

pub(crate) struct Place {
    /// The number of the world, in the saves and for clients and the ledger.
    pub world: u64,
    pub game: Game,
    pub store: Store,
    /// Everything up to this step was on disk when this step of the server began.
    pub safe: u64,
    /// Something waits for the disk, so the next tick is flushed also when nobody plays here.
    pub hurry: bool,
    pub news: News,
    /// The step of the newest save of this run.
    saved: Option<u64>,
    /// Since this step saves fail, so only the log goes on.
    pub unsaved: Option<u64>,
}

impl Place {
    pub fn new(world: u64, game: Game, store: Store) -> Self {
        Self { world, game, store, safe: 0, hurry: false, news: News::default(), saved: None, unsaved: None }
    }

    /// Notes an entry, then carries it out. The outer error means that nothing is safe any
    /// more: the server has to stop.
    pub fn carry_out(&mut self, entry: &Entry) -> Result<Result<(), Refusal>, String> {
        let player = match entry {
            Entry::Act { player, .. } | Entry::Move { player, .. } => player.0,
            _ => 0,
        };
        self.store.command(self.game.step(), player, &entry.to_bytes()).map_err(|e| e.to_string())?;
        Ok(self.game.carry_out(entry))
    }

    pub fn flush(&mut self) -> Result<(), String> {
        self.store.flush(self.game.step()).map_err(|e| e.to_string())
    }

    /// Whether everything of the world as it was at `step` is on disk.
    pub fn is_safe(&self, step: u64) -> bool {
        self.store.flushed_up_to() >= step
    }

    /// One step of the world, and what happened in it is kept for the guests.
    pub fn advance(&mut self) {
        self.game.world.advance();
        self.news.changes.extend(self.game.world.take_changes());
        let events = self.game.world.take_events_with_audience();
        self.news.doings.heard(&events, self.game.step());
        self.news.events.extend(events);
    }

    /// After a tick: hashes, flushes and saves, and what the guests are to be told. It must
    /// wait until the world as it is now `is_safe`. `players`: how many play here. `room`: whether
    /// a guest's line has room for more of a snapshot. The caller forgets the news afterwards.
    pub fn after_tick<'a>(
        &mut self,
        options: &Options,
        content: [u8; 32],
        players: usize,
        guests: impl Iterator<Item = (ConnectionId, &'a mut Guest)>,
        room: impl Fn(ConnectionId) -> bool,
    ) -> Result<Out, String> {
        let step = self.game.step();
        let due = |every: u64| step.is_multiple_of(every.next_multiple_of(STEPS_PER_TICK));
        // Once a second is enough, also when a save fails again and again.
        let long = due(STEPS_PER_SECOND) && self.store.log_bytes() > options.longest_log && !self.store.is_saving();
        let (hash_due, save_due) = (due(options.hash_every_steps), due(options.save_every_steps) || long);
        // Writing the whole state is dear, so all that need it in this tick share it.
        let state = (hash_due || save_due).then(|| {
            let sections = self.game.sections();
            self.news.learn(&sections);
            (Head::new(step, self.world, content, &sections), sections)
        });
        if let Some((head, _)) = state.as_ref().filter(|_| hash_due) {
            self.store.hash(step, head.hash).map_err(|e| e.to_string())?;
        }
        if !self.is_safe(step.saturating_sub(MOST_AHEAD)) {
            self.flush()?;
        } else if std::mem::take(&mut self.hurry) || players > 0 || step.is_multiple_of(STEPS_PER_SECOND) {
            self.store.flush_soon(step).map_err(|e| e.to_string())?;
        }
        if let Some((head, sections)) = state.filter(|_| save_due) {
            self.save(head, sections)?;
        }
        while let Some(result) = self.store.poll_save() {
            self.unsaved = result.is_err().then(|| self.unsaved.unwrap_or(step));
            match result {
                Ok(s) => {
                    say(&format!("save {} written: step {}, {} bytes", s.number, s.step, s.bytes));
                    s.cleaning.iter().for_each(|e| say(&format!("old files are still there: {e}")));
                }
                Err(e) => say(&format!("WARNING: a save failed, only the log goes on. Is the disk full? {e}")),
            }
        }
        self.news.doings.tick(&self.game.world);
        let mut out = Vec::new();
        for (id, guest) in guests {
            out.push((id, guest.tell(&self.game, &mut self.news, room(id))));
        }
        Ok(out)
    }

    fn save(&mut self, head: Head, sections: Vec<Section>) -> Result<(), String> {
        let step = head.step;
        match self.store.begin_save_soon(head, sections) {
            Ok(()) => {
                self.saved = Some(step);
                Ok(())
            }
            Err(e @ ff_save::Error::SaveRunning) => {
                say(&format!("no save now: {e}"));
                Ok(())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    /// Is the newest save too old to go back to, should the next thing turn out to be a mistake?
    pub fn needs_point(&self) -> bool {
        !self.store.is_saving() && self.saved.is_none_or(|at| at + POINT_STEPS <= self.game.step())
    }

    /// A save before something big, between two ticks. It takes its turn with the others in `older`.
    pub fn save_point(&mut self, content: [u8; 32]) -> Result<(), String> {
        if !self.needs_point() {
            return Ok(());
        }
        let sections = self.game.sections();
        self.save(Head::new(self.game.step(), self.world, content, &sections), sections)
    }

    /// In good order: a last save is written and the log is closed.
    pub fn close(mut self, content: [u8; 32]) -> Result<(), String> {
        while !self.game.step().is_multiple_of(STEPS_PER_TICK) {
            self.game.world.advance();
        }
        let sections = self.game.sections();
        let step = self.game.step();
        let head = Head::new(step, self.world, content, &sections);
        let hash = head.hash;
        while self.store.wait_save().is_some() {}
        self.store.begin_save(head, sections).map_err(|e| e.to_string())?;
        self.store.finish(step, hash).map_err(|e| format!("the log or the last save could not be finished: {e}"))
    }
}
