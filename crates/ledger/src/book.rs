use ff_base::{hash32, wire_enum, wire_struct, Wire};
use ff_protocol::{
    HandOverName, LedgerAnswer, LedgerNo, LedgerRequest, Line, LineState, NamedGoods, TripId, LONGEST_ID,
    LONGEST_NAME_BYTES, MOST_KINDS, MOST_LINES,
};
use std::collections::{BTreeMap, BTreeSet};

wire_enum! {
    /// Who asks. The connection proves it, never the message.
    #[derive(Copy)]
    pub enum Asker {
        1 World { id: u64 },
        2 Operator {},
    }
}

wire_struct! {
    /// The last hand-over of a host, a hash of the whole request, and what it was told.
    #[derive(Copy)]
    pub struct Last { pub host: u64, pub name: HandOverName, pub request: [u8; 32], pub yes: bool }
}

wire_struct! {
    /// What one request does to the book. This is written down, and not the request, so that
    /// a later version with other rules still reads the same past.
    pub struct Change {
        /// The lines as they are from now on.
        pub lines: Vec<Line>,
        pub last: Option<Last>,
        /// No trip goes to this host any more.
        pub shut: Option<u64>,
    }
}

/// All lines, and the rules by which they change.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Book {
    lines: BTreeMap<TripId, Line>,
    /// Which line changed when, by home and by host, for `ListFor`.
    changes: BTreeMap<(u64, u64), TripId>,
    /// The open trips to each host.
    open: BTreeMap<u64, BTreeSet<TripId>>,
    last: BTreeMap<u64, Last>,
    shut: BTreeSet<u64>,
    /// The number of the newest change.
    changed: u64,
}

/// The answer, and what has to be on disk before anybody hears it.
type Done = Result<(LedgerAnswer, Option<Change>), LedgerNo>;

fn fits(goods: &NamedGoods) -> bool {
    goods.len() <= MOST_KINDS && goods.iter().all(|(id, n)| !id.is_empty() && id.len() <= LONGEST_ID && *n > 0)
}

/// `None` when not all of it is there.
fn less(goods: &NamedGoods, part: &NamedGoods) -> Option<NamedGoods> {
    let mut rest = goods.clone();
    for (id, n) in part {
        let left = rest.get(id)?.checked_sub(*n)?;
        if left == 0 {
            rest.remove(id);
        } else {
            rest.insert(id.clone(), left);
        }
    }
    Some(rest)
}

/// `None` when the sum doesn't fit into a line.
fn more(goods: &NamedGoods, part: &NamedGoods) -> Option<NamedGoods> {
    let mut sum = goods.clone();
    for (id, n) in part {
        let there = sum.entry(id.clone()).or_default();
        *there = there.checked_add(*n)?;
    }
    (sum.len() <= MOST_KINDS).then_some(sum)
}

impl Book {
    /// Judges one request. The change is not in the book until [`Book::apply`].
    pub fn judge(&self, asker: Asker, request: &LedgerRequest) -> (LedgerAnswer, Option<Change>) {
        self.decide(asker, request).unwrap_or_else(|why| (LedgerAnswer::No { why }, None))
    }

    pub fn apply(&mut self, change: Change) {
        for line in change.lines {
            if let Some(old) = self.lines.get(&line.trip) {
                self.changes.remove(&(old.trip.home, old.changed));
                self.changes.remove(&(old.host, old.changed));
            }
            self.changed = self.changed.max(line.changed);
            self.changes.insert((line.trip.home, line.changed), line.trip);
            self.changes.insert((line.host, line.changed), line.trip);
            let open = self.open.entry(line.host).or_default();
            if line.state == (LineState::Open {}) {
                open.insert(line.trip);
            } else {
                open.remove(&line.trip);
            }
            if open.is_empty() {
                self.open.remove(&line.host);
            }
            self.lines.insert(line.trip, line);
        }
        if let Some(last) = change.last {
            self.last.insert(last.host, last);
        }
        self.shut.extend(change.shut);
    }

    pub fn line(&self, trip: TripId) -> Option<&Line> {
        self.lines.get(&trip)
    }

    pub fn lines(&self) -> impl Iterator<Item = &Line> {
        self.lines.values()
    }

    fn decide(&self, asker: Asker, request: &LedgerRequest) -> Done {
        let world = match (asker, request) {
            (Asker::Operator {}, LedgerRequest::Void { host }) => return Ok(self.void(*host)),
            (Asker::Operator {}, LedgerRequest::Get { trip }) => return self.show(*trip),
            (Asker::World { id }, _) => id,
            _ => return Err(LedgerNo::NotYours {}),
        };
        match request {
            LedgerRequest::Open { trip, player, host, content, goods } => {
                self.open(world, *trip, player, *host, *content, goods)
            }
            LedgerRequest::Cancel { trip } => self.end(world, *trip, LineState::Cancelled {}),
            LedgerRequest::Close { trip, home } if fits(home) => {
                self.end(world, *trip, LineState::Closed { home: home.clone() })
            }
            LedgerRequest::CloseRaid { trip, home, deeds } if fits(home) => {
                self.end(world, *trip, LineState::Raided { home: home.clone(), deeds: *deeds })
            }
            LedgerRequest::Close { .. } | LedgerRequest::CloseRaid { .. } => Err(LedgerNo::Invalid {}),
            LedgerRequest::HandOver { name, from, to, goods } => {
                let last = Last { host: world, name: *name, request: hash32(&request.to_bytes()), yes: false };
                self.hand_over(last, *from, *to, goods)
            }
            LedgerRequest::Get { trip } => {
                let line = self.lines.get(trip).ok_or(LedgerNo::Unknown {})?;
                if trip.home != world && line.host != world {
                    return Err(LedgerNo::NotYours {});
                }
                self.show(*trip)
            }
            LedgerRequest::ListFor { since } => {
                let later = self.changes.range((world, since.saturating_add(1))..=(world, u64::MAX));
                let lines = later.filter_map(|(_, t)| self.lines.get(t)).take(MOST_LINES).cloned().collect();
                Ok((LedgerAnswer::Lines { lines }, None))
            }
            LedgerRequest::Shut {} => Ok(self.shut(world)),
            LedgerRequest::Void { .. } => Err(LedgerNo::NotYours {}),
        }
    }

    fn show(&self, trip: TripId) -> Done {
        let line = self.lines.get(&trip).ok_or(LedgerNo::Unknown {})?.clone();
        Ok((LedgerAnswer::Now { line }, None))
    }

    /// Gives changed lines the next numbers.
    fn numbered(&self, lines: Vec<Line>) -> Vec<Line> {
        lines.into_iter().zip(self.changed + 1..).map(|(line, changed)| Line { changed, ..line }).collect()
    }

    fn now(&self, line: Line) -> Done {
        let lines = self.numbered(vec![line]);
        let line = lines[0].clone();
        Ok((LedgerAnswer::Now { line }, Some(Change { lines, last: None, shut: None })))
    }

    fn open(&self, world: u64, trip: TripId, player: &str, host: u64, content: [u8; 32], goods: &NamedGoods) -> Done {
        if trip.home != world {
            return Err(LedgerNo::NotYours {});
        }
        if let Some(l) = self.lines.get(&trip) {
            let same = l.player == player && l.host == host && l.content == content && l.brought == *goods;
            return if same { self.show(trip) } else { Err(LedgerNo::Different {}) };
        }
        if host == world || player.is_empty() || player.len() > LONGEST_NAME_BYTES || !fits(goods) {
            return Err(LedgerNo::Invalid {});
        }
        if self.shut.contains(&host) {
            return Err(LedgerNo::HostGone {});
        }
        let (brought, owns) = (goods.clone(), goods.clone());
        let state = LineState::Open {};
        self.now(Line { trip, player: player.into(), host, content, brought, owns, state, changed: 0 })
    }

    /// The host ends a trip, in one of its two ways.
    fn end(&self, world: u64, trip: TripId, state: LineState) -> Done {
        let line = self.lines.get(&trip).ok_or(LedgerNo::Unknown {})?;
        if line.host != world {
            return Err(LedgerNo::NotYours {});
        }
        if line.state == state {
            return self.show(trip);
        }
        // A trip with hand-overs came in, so it can't be one that never did.
        let came_in = line.owns != line.brought;
        if line.state != (LineState::Open {}) || state == (LineState::Cancelled {}) && came_in {
            return Err(LedgerNo::Different {});
        }
        self.now(Line { state, ..line.clone() })
    }

    /// A no is written down as well: the host may hear it late, and must hear the same again.
    fn hand_over(&self, new: Last, from: TripId, to: Option<TripId>, goods: &NamedGoods) -> Done {
        let (world, name) = (new.host, new.name);
        match self.last.get(&world) {
            Some(last) if last.name > name => return Err(LedgerNo::TooOld {}),
            Some(last) if last.name == name && last.request != new.request => return Err(LedgerNo::Different {}),
            Some(last) if last.name == name => {
                return Ok((LedgerAnswer::HandedOver { name, yes: last.yes }, None));
            }
            _ => {}
        }
        let hosts = |trip: &TripId| self.lines.get(trip).is_none_or(|l| l.host == world);
        if !hosts(&from) || !to.as_ref().is_none_or(hosts) {
            return Err(LedgerNo::NotYours {});
        }
        if to == Some(from) || goods.is_empty() || !fits(goods) {
            return Err(LedgerNo::Invalid {});
        }
        let moved = self.moved(from, to, goods);
        let yes = moved.is_some();
        let lines = self.numbered(moved.unwrap_or_default());
        let last = Some(Last { yes, ..new });
        Ok((LedgerAnswer::HandedOver { name, yes }, Some(Change { lines, last, shut: None })))
    }

    /// The lines after the hand-over, or `None` when it can't be: a trip has ended, or the
    /// goods aren't its own.
    fn moved(&self, from: TripId, to: Option<TripId>, goods: &NamedGoods) -> Option<Vec<Line>> {
        let open = |trip| self.lines.get(&trip).filter(|l| l.state == LineState::Open {});
        let giver = open(from)?;
        let mut lines = vec![Line { owns: less(&giver.owns, goods)?, ..giver.clone() }];
        if let Some(to) = to {
            let taker = open(to)?;
            lines.push(Line { owns: more(&taker.owns, goods)?, ..taker.clone() });
        }
        Some(lines)
    }

    fn open_to(&self, host: u64) -> impl Iterator<Item = &Line> {
        self.open.get(&host).into_iter().flatten().filter_map(|trip| self.lines.get(trip))
    }

    fn shut(&self, host: u64) -> (LedgerAnswer, Option<Change>) {
        let open = self.open.get(&host).map_or(0, |trips| u32::try_from(trips.len()).unwrap_or(u32::MAX));
        let change = Change { lines: Vec::new(), last: None, shut: Some(host) };
        (LedgerAnswer::Shut { open }, (!self.shut.contains(&host)).then_some(change))
    }

    /// Every open trip to this host gets back what it still owns. Nothing goes there again.
    fn void(&self, host: u64) -> (LedgerAnswer, Option<Change>) {
        let void = |l: &Line| Line { state: LineState::Void {}, ..l.clone() };
        let lines = self.numbered(self.open_to(host).map(void).collect());
        let trips = u32::try_from(lines.len()).unwrap_or(u32::MAX);
        let new = !self.shut.contains(&host);
        let change = (new || trips > 0).then_some(Change { lines, last: None, shut: Some(host) });
        (LedgerAnswer::Voided { trips }, change)
    }
}
