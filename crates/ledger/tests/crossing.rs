//! Whole trips with the real parts: two home worlds, rounds that come and go, and the ledger.
//! Each of them is killed at random moments and falls back to what was on its disk. Messages
//! come late, twice or never. Afterwards everything is counted.

use ff_api::{PlayerId, TripId};
use ff_base::{Pos, Reader, Rng};
use ff_content::{Content, ItemId};
use ff_expeditions::{Arrival, Bags, Goods, Outcome, PileId, Round, Rules, Settle, Size};
use ff_ledger::{Asker, Ledger};
use ff_protocol::{HandOverName, LedgerAnswer, LedgerNo, LedgerRequest, Line, LineState, NamedGoods};
use ff_trips::{Stage, Trips};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const KINDS: [&str; 3] = ["coal", "iron_ore", "plank"];
const PLAYERS: u32 = 8;
const ROOM: u32 = 60;
const CONTENT: [u8; 32] = [3; 32];

struct Know {
    content: Content,
    rules: Rules,
    items: Vec<ItemId>,
}

impl Know {
    fn new() -> Self {
        let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
        let content = Content::load(&data).unwrap();
        let mut rules = Rules::read(&content).unwrap();
        // Rounds of a few hundred steps, so that many begin and end.
        (rules.length, rules.arrive, rules.first_exit, rules.exit) = (400, 150, 60, 5);
        (rules.body_stays, rules.pocket_after_hit) = (30, 5);
        let items = KINDS.iter().map(|k| content.find_item(k).unwrap()).collect();
        Self { content, rules, items }
    }
    fn named(&self, goods: impl Iterator<Item = (ItemId, u64)>) -> NamedGoods {
        goods.map(|(i, n)| (KINDS[self.items.iter().position(|x| *x == i).unwrap()].to_string(), n)).collect()
    }
    fn numbered(&self, goods: &NamedGoods) -> impl Iterator<Item = (ItemId, u64)> + '_ {
        let own: Vec<_> = goods.iter().map(|(id, n)| (self.content.find_item(id).unwrap(), *n)).collect();
        own.into_iter()
    }
}

fn plus(goods: &mut Goods, item: ItemId, n: u32) {
    if n > 0 {
        *goods.entry(item).or_default() += n;
    }
}

fn minus(goods: &mut Goods, item: ItemId, n: u32) {
    let left = goods.get(&item).copied().unwrap_or(0).checked_sub(n).expect("nobody gives what they don't have");
    goods.insert(item, left);
    goods.retain(|_, n| *n > 0);
}

/// The bags of a world.
#[derive(Clone, Default)]
struct Held(BTreeMap<PlayerId, Goods>);

impl Held {
    fn of(&mut self, player: PlayerId) -> &mut Goods {
        self.0.entry(player).or_default()
    }
}

impl Bags for Held {
    fn all(&self, player: PlayerId) -> Goods {
        self.0.get(&player).cloned().unwrap_or_default()
    }
    fn has_room(&self, player: PlayerId, _: ItemId, amount: u32) -> bool {
        self.0.get(&player).is_some_and(|g| g.values().sum::<u32>() + amount <= ROOM)
    }
}

#[derive(Clone)]
struct Home {
    trips: Trips,
    bags: Held,
}

#[derive(Clone)]
struct Host {
    round: Round,
    bags: Held,
    now: u64,
    /// The last change in the ledger that this round has dealt with.
    since: u64,
    /// What was found here, part of the state: a crash takes it back with everything else.
    found: BTreeMap<ItemId, u64>,
}

/// A program with a disk. Only what is on the disk may be told to the ledger.
struct Kept<T> {
    now: T,
    disk: T,
    epoch: u32,
}

impl<T: Clone> Kept<T> {
    fn new(state: T) -> Self {
        Self { disk: state.clone(), now: state, epoch: 1 }
    }
    fn flush(&mut self) {
        self.disk = self.now.clone();
    }
    fn crash(&mut self) {
        self.now = self.disk.clone();
        self.epoch += 1;
    }
}

/// Home and round go through their own save format at every crash.
fn reread_home(home: &mut Home) {
    let mut bytes = Vec::new();
    home.trips.write(&mut bytes);
    let mut r = Reader::new(&bytes);
    let back = Trips::read(&mut r).unwrap();
    r.end().unwrap();
    assert_eq!(back, home.trips);
    home.trips = back;
}

fn reread_round(host: &mut Host) {
    let mut bytes = Vec::new();
    host.round.write(&mut bytes);
    let mut r = Reader::new(&bytes);
    let back = Round::read(&mut r).unwrap();
    r.end().unwrap();
    assert_eq!(back, host.round);
    host.round = back;
}

#[derive(Clone)]
enum Letter {
    To { from: u64, request: LedgerRequest },
    Back { to: u64, request: LedgerRequest, answer: LedgerAnswer },
}

struct Play {
    know: Know,
    rng: Rng,
    folder: PathBuf,
    ledger: Option<Ledger>,
    homes: BTreeMap<u64, Kept<Home>>,
    hosts: BTreeMap<u64, Kept<Host>>,
    next_host: u64,
    letters: Vec<Letter>,
    /// Goods on the ground of rounds that were deleted, and what was found there.
    left: BTreeMap<ItemId, u64>,
    found: BTreeMap<ItemId, u64>,
    crashes: u32,
    lost_hosts: BTreeSet<u64>,
    /// What was left of them. Some come back later.
    ruins: Vec<(u64, Kept<Host>)>,
    returned: u32,
    lose_hosts: bool,
    calm: bool,
}

/// Home worlds have low numbers, rounds high ones.
const FIRST_HOST: u64 = 100;

impl Play {
    fn new(seed: u64, lose_hosts: bool) -> Self {
        let folder = std::env::temp_dir().join(format!("ff-crossing-{}-{seed}-{lose_hosts}", std::process::id()));
        for copy in ["a", "b"] {
            std::fs::create_dir_all(folder.join(copy)).unwrap();
        }
        Ledger::create([&folder.join("a"), &folder.join("b")], seed).unwrap();
        let know = Know::new();
        let homes = [1, 2].into_iter().map(|id| {
            let mut trips = Trips::new(id);
            trips.start(1);
            let mut bags = Held::default();
            for player in 1..=PLAYERS {
                know.items.iter().for_each(|i| plus(bags.of(PlayerId(player)), *i, 20));
            }
            (id, Kept::new(Home { trips, bags }))
        });
        let homes = homes.collect();
        let mut play = Self {
            know,
            rng: Rng::new(seed, "crossing"),
            folder,
            ledger: None,
            homes,
            hosts: BTreeMap::new(),
            next_host: FIRST_HOST,
            letters: Vec::new(),
            left: BTreeMap::new(),
            found: BTreeMap::new(),
            crashes: 0,
            lost_hosts: BTreeSet::new(),
            ruins: Vec::new(),
            returned: 0,
            lose_hosts,
            calm: false,
        };
        play.open_ledger();
        play
    }

    fn open_ledger(&mut self) {
        self.ledger = None;
        let folders = [&*self.folder.join("a"), &*self.folder.join("b")];
        self.ledger = Some(Ledger::open(folders).unwrap().0);
    }

    fn chance(&mut self, one_in: u64) -> bool {
        self.rng.below(one_in) == 0
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> Option<T> {
        let n = self.rng.below(from.len().max(1) as u64);
        from.get(usize::try_from(n).unwrap()).copied()
    }

    fn step(&mut self) {
        if !self.calm {
            self.at_home();
            self.crash_somebody();
        }
        self.in_rounds();
        self.compare();
        self.send();
        self.deliver();
    }

    fn at_home(&mut self) {
        while self.hosts.len() < 2 {
            let round = Round::new(&self.know.rules, 0, Size::Squad {});
            let host = Host { round, bags: Held::default(), now: 0, since: 0, found: BTreeMap::new() };
            self.hosts.insert(self.next_host, Kept::new(host));
            self.next_host += 1;
        }
        let home = 1 + self.rng.below(2);
        let player = PlayerId(1 + u32::try_from(self.rng.below(PLAYERS.into())).unwrap());
        // Now and then to a round that is gone or full: that has to end well too.
        let to = self.next_host - 1 - self.rng.below(3).min(self.next_host - 1 - FIRST_HOST);
        let item = self.pick(&self.know.items.clone()).unwrap();
        let amount = 1 + u32::try_from(self.rng.below(9)).unwrap();
        let home = &mut self.homes.get_mut(&home).unwrap().now;
        let amount = amount.min(home.bags.all(player).get(&item).copied().unwrap_or(0));
        let goods = (amount > 0).then_some((item, u64::from(amount)));
        if home.trips.depart(player, to, goods.into_iter().collect()).is_ok() {
            minus(home.bags.of(player), item, amount);
        }
    }

    fn crash_somebody(&mut self) {
        if self.chance(40) {
            let id = 1 + self.rng.below(2);
            let home = self.homes.get_mut(&id).unwrap();
            home.crash();
            reread_home(&mut home.now);
            home.now.trips.start(home.epoch);
            home.flush();
            self.crashes += 1;
        }
        let hosts: Vec<u64> = self.hosts.keys().copied().collect();
        if self.chance(40) {
            let id = self.pick(&hosts).unwrap();
            let host = self.hosts.get_mut(&id).unwrap();
            host.crash();
            reread_round(&mut host.now);
            self.crashes += 1;
        }
        if self.chance(60) {
            self.open_ledger();
            self.crashes += 1;
        }
        if self.lose_hosts && self.chance(500) {
            let id = self.pick(&hosts).unwrap();
            let mut host = self.hosts.remove(&id).unwrap();
            host.crash();
            self.ruins.push((id, host));
            self.lost_hosts.insert(id);
        }
        // An operator sees to it later.
        if self.chance(100) {
            self.void_lost();
            // One of them was not lost after all, and goes on where it stopped.
            if let Some((id, host)) = self.ruins.pop() {
                self.returned += 1;
                self.hosts.insert(id, host);
            }
        }
    }

    fn void_lost(&mut self) {
        for host in self.lost_hosts.clone() {
            self.ledger.as_mut().unwrap().handle(Asker::Operator {}, &LedgerRequest::Void { host }).unwrap();
        }
    }

    fn in_rounds(&mut self) {
        let ids: Vec<u64> = self.hosts.keys().copied().collect();
        for id in ids {
            let inside: Vec<PlayerId> = self.hosts[&id].now.bags.0.keys().copied().collect();
            let (who, what, dice) =
                (self.pick(&inside), self.pick(&self.know.items.clone()).unwrap(), self.rng.below(100));
            let piles: Vec<PileId> = self.hosts[&id].now.round.piles().map(|(p, _)| p).collect();
            let pile = self.pick(&piles);
            let flush = self.chance(4);
            let know = &self.know;
            let kept = self.hosts.get_mut(&id).unwrap();
            let epoch = kept.epoch;
            let host = &mut kept.now;
            host.now += 1;
            let mut out = Vec::new();
            if let Some(player) = who {
                let has = host.bags.all(player).get(&what).copied().unwrap_or(0);
                match dice {
                    0..=9 if host.bags.has_room(player, what, 2) => {
                        plus(host.bags.of(player), what, 2);
                        *host.found.entry(what).or_default() += 2;
                    }
                    10..=24 if has > 0 => {
                        // Refused when time is up; then nothing has left the bag. What lies there may just have grown.
                        let laid = host.round.drop(host.now, player, what, 1 + has / 2, Pos::default(), &host.bags);
                        if laid.is_ok() {
                            minus(host.bags.of(player), what, 1 + has / 2);
                        }
                    }
                    25..=59 => {
                        if let Some(Ok(got)) = pile.map(|p| host.round.take(host.now, epoch, player, p, &host.bags)) {
                            out.extend(got);
                        }
                    }
                    60..=64
                        if host
                            .round
                            .stash(&know.rules, &know.content, host.now, player, what, 1, &host.bags)
                            .is_ok() =>
                    {
                        minus(host.bags.of(player), what, 1);
                    }
                    65..=69 if host.round.unstash(host.now, player, what, 1, &host.bags).is_ok() => {
                        plus(host.bags.of(player), what, 1);
                    }
                    70..=71 => out.extend(host.round.died(player, Pos::default(), &host.bags)),
                    72..=80 => drop(host.round.start_leaving(&know.rules, host.now, player)),
                    81 => host.round.disconnected(host.now, player),
                    82..=85 => host.round.connected(player),
                    _ => {}
                }
            }
            out.extend(host.round.tick(&know.rules, host.now, &host.bags, &|_| Pos::default()));
            host.carry_out(out);
            if flush {
                kept.flush();
            }
        }
        for id in [1, 2] {
            let flush = self.chance(4);
            let home = self.homes.get_mut(&id).unwrap();
            let Home { trips, bags } = &mut home.now;
            for player in (1..=PLAYERS).map(PlayerId).filter(|p| trips.away(*p).is_none()).collect::<Vec<_>>() {
                trips.collect(player, |item, n| {
                    let some = u32::try_from(n).unwrap().min(7);
                    plus(bags.of(player), item, some);
                    some.into()
                });
            }
            if flush {
                home.flush();
            }
        }
    }

    /// What a round holds back for a trip belongs to that trip in the ledger too.
    fn compare(&self) {
        let book = self.ledger.as_ref().unwrap().book();
        for kind in KINDS {
            let (owns, brought) =
                book.lines().fold((0, 0), |(o, b), l| (o + sum(&l.owns, kind), b + sum(&l.brought, kind)));
            assert_eq!(owns, brought, "{kind}: a hand-over moves goods and makes none");
        }
        for host in self.hosts.values().map(|h| &h.disk).filter(|h| h.round.to_ask().is_none()) {
            let mut held: BTreeMap<(TripId, ItemId), u64> = BTreeMap::new();
            for (_, pile) in host.round.piles() {
                if let Some(of) = pile.of.filter(|of| host.round.to_settle().all(|(t, _)| t != *of)) {
                    *held.entry((of, pile.item)).or_default() += u64::from(pile.amount);
                }
            }
            for ((trip, item), n) in held {
                let owns = self.know.numbered(&book.line(trip).unwrap().owns).find(|(i, _)| *i == item);
                assert!(owns.is_some_and(|(_, m)| n <= m), "{trip:?} has {n} lying there and owns {owns:?}");
            }
        }
    }

    fn send(&mut self) {
        let mut new = Vec::new();
        for (id, home) in &self.homes {
            for (_, away) in home.disk.trips.to_open() {
                let goods = self.know.named(away.goods.iter().map(|(i, n)| (*i, *n)));
                let player = format!("player of {id}");
                let request = LedgerRequest::Open { trip: away.trip, player, host: away.host, content: CONTENT, goods };
                new.push((*id, request));
            }
            // What the home world waits for.
            for player in (1..=PLAYERS).map(PlayerId) {
                if let Some(away) = home.disk.trips.away(player).filter(|a| a.stage == Stage::Open {}) {
                    new.push((*id, LedgerRequest::Get { trip: away.trip }));
                }
            }
        }
        for (id, host) in &self.hosts {
            for (trip, settle) in host.disk.round.to_settle() {
                let request = match settle {
                    Settle::Close { home } => {
                        let home = self.know.named(home.iter().map(|(i, n)| (*i, u64::from(*n))));
                        LedgerRequest::Close { trip, home }
                    }
                    Settle::Cancel {} => LedgerRequest::Cancel { trip },
                };
                new.push((*id, request));
            }
            if let Some(ask) = host.disk.round.to_ask() {
                let name = HandOverName { epoch: ask.epoch, number: ask.number };
                let goods = self.know.named([(ask.item, u64::from(ask.amount))].into_iter());
                new.push((*id, LedgerRequest::HandOver { name, from: ask.from, to: Some(ask.to), goods }));
            }
            new.push((*id, LedgerRequest::ListFor { since: host.disk.since }));
            if host.disk.round.is_done(host.disk.now) {
                new.push((*id, LedgerRequest::Shut {}));
            }
        }
        for (from, request) in new {
            if self.calm || self.chance(3) {
                self.letters.push(Letter::To { from, request });
            }
        }
    }

    fn deliver(&mut self) {
        for _ in 0..if self.calm { 400 } else { 12 } {
            if self.letters.is_empty() {
                return;
            }
            let n = usize::try_from(self.rng.below(self.letters.len() as u64)).unwrap();
            let letter =
                if !self.calm && self.chance(5) { self.letters[n].clone() } else { self.letters.swap_remove(n) };
            if !self.calm && self.chance(6) {
                continue;
            }
            match letter {
                Letter::To { from, request } => {
                    let answer = self.ledger.as_mut().unwrap().handle(Asker::World { id: from }, &request).unwrap();
                    self.letters.push(Letter::Back { to: from, request, answer });
                }
                Letter::Back { to, request, answer } if to < FIRST_HOST => self.tell_home(to, &request, answer),
                Letter::Back { to, request, answer } => self.tell_host(to, &request, answer),
            }
        }
        // A letter may be old, but not endlessly many wait.
        while self.letters.len() > 300 {
            let n = usize::try_from(self.rng.below(self.letters.len() as u64)).unwrap();
            self.letters.swap_remove(n);
        }
    }

    fn tell_home(&mut self, to: u64, request: &LedgerRequest, answer: LedgerAnswer) {
        let know = &self.know;
        let trips = &mut self.homes.get_mut(&to).unwrap().now.trips;
        match (request, answer) {
            (_, LedgerAnswer::Now { line }) => {
                let back = match &line.state {
                    LineState::Open {} => {
                        trips.opened(line.trip);
                        return;
                    }
                    LineState::Closed { home } | LineState::Raided { home, .. } => home,
                    LineState::Cancelled {} => &line.brought,
                    LineState::Void {} => &line.owns,
                };
                trips.ended(line.trip, know.numbered(back).collect());
            }
            (LedgerRequest::Open { trip, .. }, LedgerAnswer::No { why: LedgerNo::HostGone {} }) => {
                trips.never_opened(*trip);
            }
            // A crash took back that the trip began, or that it opened.
            (LedgerRequest::Get { .. }, LedgerAnswer::No { why: LedgerNo::Unknown {} }) => {}
            other => panic!("{other:?}"),
        }
    }

    fn tell_host(&mut self, to: u64, request: &LedgerRequest, answer: LedgerAnswer) {
        let know = &self.know;
        let Some(kept) = self.hosts.get_mut(&to) else { return };
        let host = &mut kept.now;
        match (request, answer) {
            (LedgerRequest::Close { trip, .. } | LedgerRequest::Cancel { trip }, LedgerAnswer::Now { .. }) => {
                host.round.settled(*trip);
            }
            // Its trips were ended without it: it was given up as lost. The round is over.
            (
                LedgerRequest::Close { .. } | LedgerRequest::Cancel { .. },
                LedgerAnswer::No { why: LedgerNo::Different {} },
            ) => {
                assert!(self.lost_hosts.contains(&to));
                self.delete(to);
            }
            (LedgerRequest::HandOver { .. }, LedgerAnswer::HandedOver { name, yes }) => {
                let got = host.round.answer(host.now, name.number, yes, &host.bags);
                host.carry_out(got);
            }
            // An old copy: it was answered long ago.
            (LedgerRequest::HandOver { .. }, LedgerAnswer::No { why: LedgerNo::TooOld {} }) => {}
            // Only the list that follows what is done already, or something would be skipped.
            (LedgerRequest::ListFor { since }, LedgerAnswer::Lines { lines }) => {
                if *since == host.since {
                    lines.iter().for_each(|line| host.maybe_arrives(know, line));
                    host.since = lines.last().map_or(host.since, |l| l.changed);
                }
            }
            (_, LedgerAnswer::Shut { open: 0 }) if kept.disk.round.is_done(kept.disk.now) => self.delete(to),
            (_, LedgerAnswer::Shut { .. }) => {}
            other => panic!("{other:?}"),
        }
    }

    /// The round is over and settled: what lies there is gone from the game.
    fn delete(&mut self, id: u64) {
        let host = self.hosts.remove(&id).unwrap().disk;
        for (_, pile) in host.round.piles() {
            assert!(pile.of.is_none() || self.lost_hosts.contains(&id));
            *self.left.entry(pile.item).or_default() += u64::from(pile.amount);
        }
        host.found.iter().for_each(|(item, n)| *self.found.entry(*item).or_default() += n);
    }

    /// Nobody departs any more, everything works, and all trips come to their end.
    fn finish(&mut self) {
        self.calm = true;
        self.void_lost();
        for _ in 0..4000 {
            self.step();
            let away = self.homes.values().any(|h| (1..=PLAYERS).any(|p| h.disk.trips.away(PlayerId(p)).is_some()));
            if !away && self.hosts.is_empty() {
                break;
            }
        }
        let stuck: Vec<_> = self.hosts.iter().map(|(id, h)| (id, h.disk.now, h.disk.since, &h.disk.round)).collect();
        assert!(stuck.is_empty(), "every round can end: {stuck:?}");
        for home in self.homes.values_mut() {
            home.flush();
            assert!((1..=PLAYERS).all(|p| home.disk.trips.away(PlayerId(p)).is_none()), "everybody comes home");
        }
    }

    fn lines(&self) -> Vec<Line> {
        self.ledger.as_ref().unwrap().book().lines().cloned().collect()
    }

    /// In the bags and parcels of the home worlds.
    fn at_homes(&self, item: ItemId) -> u64 {
        let bags = |h: &Home| h.bags.0.values().filter_map(|g| g.get(&item)).map(|n| u64::from(*n)).sum::<u64>();
        self.homes.values().map(|h| bags(&h.disk) + h.disk.trips.count(item)).sum()
    }
}

impl Drop for Play {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

impl Host {
    fn carry_out(&mut self, outcomes: impl IntoIterator<Item = Outcome>) {
        for outcome in outcomes {
            match outcome {
                Outcome::Got { player, item, amount } => plus(self.bags.of(player), item, amount),
                Outcome::GotOut { player, .. } | Outcome::Lost { player, .. } => drop(self.bags.0.remove(&player)),
            }
        }
    }

    /// The list may be old. What came in or was turned away once doesn't come in again.
    fn maybe_arrives(&mut self, know: &Know, line: &Line) {
        if line.state != (LineState::Open {}) {
            return;
        }
        // Players of different worlds are different people here.
        let player = PlayerId(line.trip.home as u32 * 10_000 + line.trip.epoch * 1000 + line.trip.counter % 1000);
        let goods: Goods = know.numbered(&line.brought).map(|(i, n)| (i, u32::try_from(n).unwrap())).collect();
        let arrival = Arrival { trip: line.trip, player, goods: goods.clone() };
        match self.round.arrive(&know.rules, self.now, &[arrival]) {
            Ok(()) => drop(self.bags.0.insert(player, goods)),
            // Changes nothing for a trip that came in before.
            Err(_) => drop(self.round.turn_away(line.trip)),
        }
    }
}

fn sum(goods: &NamedGoods, kind: &str) -> u64 {
    goods.get(kind).copied().unwrap_or(0)
}

fn back(line: &Line, kind: &str) -> u64 {
    match &line.state {
        LineState::Open {} => panic!("{line:?}"),
        LineState::Closed { home } | LineState::Raided { home, .. } => sum(home, kind),
        LineState::Cancelled {} => sum(&line.brought, kind),
        LineState::Void {} => sum(&line.owns, kind),
    }
}

fn play(seed: u64, steps: u32, lose_hosts: bool) -> Vec<Line> {
    let mut play = Play::new(seed, lose_hosts);
    let before: Vec<u64> = play.know.items.iter().map(|i| play.at_homes(*i)).collect();
    for _ in 0..steps {
        play.step();
    }
    play.finish();
    let lines = play.lines();
    for ((kind, item), before) in KINDS.iter().zip(&play.know.items.clone()).zip(before) {
        let brought: u64 = lines.iter().map(|l| sum(&l.brought, kind)).sum();
        let came: u64 = lines.iter().map(|l| back(l, kind)).sum();
        assert_eq!(play.at_homes(*item) + brought, before + came, "{kind}: each home did what the ledger says");
        let (left, found) = (play.left.get(item).unwrap_or(&0), play.found.get(item).unwrap_or(&0));
        if lose_hosts {
            let ruins = play.ruins.iter().filter_map(|(_, h)| h.disk.found.get(item)).sum::<u64>();
            assert!(came <= brought + found + ruins, "{kind}: a lost host copies nothing");
        } else {
            assert_eq!(brought + found, came + left, "{kind}: nothing copied, nothing lost");
        }
    }
    assert!(play.crashes > steps / 30);
    assert!(!lose_hosts || play.returned > 0);
    lines
}

fn ended(lines: &[Line], how: fn(&LineState) -> bool) -> usize {
    lines.iter().filter(|l| how(&l.state)).count()
}

#[test]
fn trips_with_crashes_copy_and_lose_nothing() {
    let mut lines: Vec<Line> = Vec::new();
    for seed in 0..6 {
        lines.extend(play(seed, 4000, false));
    }
    let handed = lines.iter().filter(|l| l.owns != l.brought).count();
    let closed = ended(&lines, |s| matches!(s, LineState::Closed { .. }));
    let cancelled = ended(&lines, |s| *s == LineState::Cancelled {});
    println!("{} trips, {closed} came in, {cancelled} turned away, {handed} with a hand-over", lines.len());
    assert!(closed > 300 && cancelled > 50 && handed > 50, "{closed} {cancelled} {handed}");
}

#[test]
fn a_lost_host_leaves_nobody_behind() {
    let lines: Vec<Line> = (10..14).flat_map(|seed| play(seed, 4000, true)).collect();
    let void = ended(&lines, |s| *s == LineState::Void {});
    assert!(void > 10, "{void}");
}

/// For the nightly run.
#[test]
#[ignore = "takes minutes"]
fn ten_thousand_trips() {
    let mut trips = 0;
    let mut seed = 1000;
    while trips < 10_000 {
        trips += play(seed, 20_000, seed % 4 == 0).len();
        seed += 1;
    }
}

#[test]
fn trip_ids_are_never_used_twice() {
    let mut trips = Trips::new(1);
    let mut seen: BTreeSet<TripId> = BTreeSet::new();
    let disk = trips.clone();
    for epoch in 1..=3 {
        // Each time everything since the first save is lost.
        trips = disk.clone();
        trips.start(epoch);
        for player in 1..=5 {
            assert!(seen.insert(trips.depart(PlayerId(player), 9, ff_trips::Goods::new()).unwrap()));
        }
    }
}

#[test]
fn every_id_of_the_content_fits_into_the_ledger() {
    let know = Know::new();
    assert!(know.content.items.iter().all(|i| i.id.len() <= ff_protocol::LONGEST_ID));
}
