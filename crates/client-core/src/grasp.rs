//! Gathering by hand lasts as long as the key that began it is held, and no longer. Whatever ends it, the next thing
//! takes a new press.

use crate::view::View;
use crate::Client;
use ff_api::{PlayerCommand, Refusal, Stack};
use ff_content::{ByHand, ItemId};
use ff_hands::Fingers;
use ff_protocol::Doing;

/// So many seconds the look may slip off what is being gathered: a head moves while the hands work.
const SLIPS: f64 = 0.25;

/// The news of the hands comes late: work seen before this many seconds may still be that of the last press, unless
/// they were seen at rest in between.
const LATE: f64 = 1.0;

/// What the hands gather while a key is held.
#[derive(Clone, Debug)]
pub(crate) struct Grasp {
    /// The key it began with, and what it began at.
    key: u32,
    at: PlayerCommand,
    /// The server was asked. Before that the player still comes to a stop.
    asked: bool,
    /// The hands were seen at work, and before that at rest.
    works: bool,
    rested: bool,
    /// Seconds since the press.
    lasts: f64,
    /// Seconds for which the look has been elsewhere.
    away: f64,
    /// What comes into the bag, how much of it was there, the seconds since the last piece and how long a piece takes.
    item: Option<ItemId>,
    had: u32,
    spent: f64,
    takes: f64,
}

impl Grasp {
    pub(crate) fn new(key: u32, at: PlayerCommand, by: Option<ByHand>) -> Self {
        let (item, pace_pct) = (by.map(|b| b.item), by.map_or(100, |b| b.pace_pct));
        let takes = 100.0 / f64::from(pace_pct.max(1));
        Self {
            key,
            at,
            asked: false,
            works: false,
            rested: false,
            lasts: 0.0,
            away: 0.0,
            item,
            had: 0,
            spent: 0.0,
            takes,
        }
    }

    /// 0 to 1: how far the next piece has come.
    pub(crate) fn done(&self) -> f64 {
        if self.works {
            (self.spent / self.takes).min(1.0)
        } else {
            0.0
        }
    }

    /// One frame. `seen`: what the look would gather now. False when it is over.
    fn goes_on(&mut self, view: &View, fingers: Fingers, seen: Option<&PlayerCommand>, seconds: f64) -> bool {
        let stands = view.walker.input.still();
        self.away = if seen == Some(&self.at) { 0.0 } else { self.away + seconds };
        if fingers.held & self.key == 0 || self.away > SLIPS || (self.asked && !stands) {
            return false;
        }
        self.lasts += seconds;
        let sees = view.does.doing == Doing::Gathering {};
        self.rested |= !sees;
        // A meal at the table is served while the hands go on.
        let meal = matches!(view.does.doing, Doing::Eating {} | Doing::Drinking {});
        if self.works && !sees && !meal {
            // The last piece, a full bag, a blow from somebody: the server has ended it.
            return false;
        }
        let has = self.item.map_or(0, |item| view.count(item));
        if sees && !self.works && (self.rested || self.lasts > LATE) {
            (self.works, self.spent, self.had) = (true, if self.rested { 0.0 } else { self.lasts }, has);
        }
        self.spent += seconds;
        if has > self.had && self.works {
            // Gear and meals make hands faster than the tool alone says, so the last piece tells how long one takes.
            (self.takes, self.spent) = (self.spent.max(0.1), 0.0);
        }
        self.had = has;
        true
    }
}

impl View {
    /// Whether one more of these has a place in the bag.
    fn has_room(&self, item: ItemId) -> bool {
        ff_players::Bag::with_slots(self.slots.clone()).fits(&self.content, &[Stack { item, amount: 1 }])
    }
}

impl Client {
    /// The hands let go of what they gather. The next piece needs a new press.
    pub(crate) fn let_go(&mut self) {
        if self.view.hands.grasp.take().is_some_and(|g| g.asked) {
            self.send(PlayerCommand::StopGathering {});
        }
    }

    /// One frame with the fingers free. `seen`: what the look would gather now, with empty hands. Gives why the hands
    /// stop, if the player can't see it.
    pub(crate) fn grasp_on(&mut self, fingers: Fingers, seen: Option<&PlayerCommand>, seconds: f64) -> Option<Refusal> {
        let mut grasp = self.view.hands.grasp.take()?;
        let goes_on = grasp.goes_on(&self.view, fingers, seen, seconds);
        let begins = goes_on && !grasp.asked && self.view.walker.input.still();
        grasp.asked |= begins;
        let at = begins.then(|| grasp.at.clone());
        let full = grasp.works && grasp.item.is_some_and(|item| !self.view.has_room(item));
        self.view.hands.grasp = Some(grasp);
        if !goes_on {
            self.let_go();
            return full.then_some(Refusal::NoRoom {});
        }
        if let Some(at) = at {
            self.send(at);
        }
        None
    }

    /// 0 to 1: how far taking something away has come, or the next piece that is gathered.
    pub(crate) fn hands_progress(&self) -> f64 {
        let hands = &self.view.hands;
        hands.grasp.as_ref().map_or(hands.grip.removing(), Grasp::done)
    }
}
