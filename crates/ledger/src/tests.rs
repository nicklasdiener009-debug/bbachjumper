use crate::{Asker, Ledger, OpenError, Repaired};
use ff_base::{Rng, Wire};
use ff_protocol::{Deeds, HandOverName, LedgerAnswer, LedgerNo, LedgerRequest, Line, LineState, NamedGoods, TripId};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

const HOME: u64 = 1;
const OTHER_HOME: u64 = 2;
const HOST: u64 = 9;
const CONTENT: [u8; 32] = [7; 32];

/// Two folders of its own, gone afterwards.
struct Disks(PathBuf);

impl Disks {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let name = format!("ff-ledger-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed));
        let disks = Self(std::env::temp_dir().join(name));
        disks.folders().iter().for_each(|f| fs::create_dir_all(f).unwrap());
        disks
    }

    fn made() -> Self {
        let disks = Self::new();
        let [a, b] = disks.folders();
        Ledger::create([&a, &b], 77).unwrap();
        disks
    }

    fn folders(&self) -> [PathBuf; 2] {
        [self.0.join("a"), self.0.join("b")]
    }

    fn open(&self) -> Result<(Ledger, Repaired), OpenError> {
        let [a, b] = self.folders();
        Ledger::open([&a, &b])
    }

    fn file(&self, copy: usize) -> PathBuf {
        self.folders()[copy].join("ledger.log")
    }

    fn write(&self, copy: usize, bytes: &[u8]) {
        fs::write(self.file(copy), bytes).unwrap();
    }

    /// Also while a ledger is open: Windows lets nobody else read a locked file.
    fn len(&self, copy: usize) -> usize {
        fs::metadata(self.file(copy)).unwrap().len() as usize
    }

    fn read(&self, copy: usize) -> Vec<u8> {
        fs::read(self.file(copy)).unwrap()
    }
}

impl Drop for Disks {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn goods(list: &[(&str, u64)]) -> NamedGoods {
    list.iter().map(|(id, n)| ((*id).to_string(), *n)).collect()
}

fn trip(home: u64, counter: u32) -> TripId {
    TripId { home, epoch: 1, counter }
}

fn open(trip: TripId, brought: &[(&str, u64)]) -> LedgerRequest {
    LedgerRequest::Open { trip, player: "Ada".into(), host: HOST, content: CONTENT, goods: goods(brought) }
}

fn hand(number: u64, from: TripId, to: Option<TripId>, what: &[(&str, u64)]) -> LedgerRequest {
    LedgerRequest::HandOver { name: HandOverName { epoch: 1, number }, from, to, goods: goods(what) }
}

fn close(trip: TripId, home: &[(&str, u64)]) -> LedgerRequest {
    LedgerRequest::Close { trip, home: goods(home) }
}

struct Desk {
    ledger: Ledger,
    _disks: Disks,
}

impl Desk {
    fn new() -> Self {
        let disks = Disks::made();
        Self { ledger: disks.open().unwrap().0, _disks: disks }
    }

    fn ask(&mut self, world: u64, request: &LedgerRequest) -> LedgerAnswer {
        self.ledger.handle(Asker::World { id: world }, request).unwrap()
    }

    fn line(&mut self, world: u64, request: &LedgerRequest) -> Line {
        match self.ask(world, request) {
            LedgerAnswer::Now { line } => line,
            other => panic!("{other:?}"),
        }
    }

    fn no(&mut self, world: u64, request: &LedgerRequest) -> LedgerNo {
        match self.ask(world, request) {
            LedgerAnswer::No { why } => why,
            other => panic!("{other:?}"),
        }
    }

    fn handed(&mut self, request: &LedgerRequest) -> bool {
        match self.ask(HOST, request) {
            LedgerAnswer::HandedOver { yes, .. } => yes,
            other => panic!("{other:?}"),
        }
    }

    fn void(&mut self, host: u64) -> u32 {
        match self.ledger.handle(Asker::Operator {}, &LedgerRequest::Void { host }).unwrap() {
            LedgerAnswer::Voided { trips } => trips,
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_trip_opens_and_ends_once() {
    let mut desk = Desk::new();
    let t = trip(HOME, 1);
    let line = desk.line(HOME, &open(t, &[("sword", 1)]));
    assert_eq!((line.state, line.changed), (LineState::Open {}, 1));
    assert_eq!(desk.line(HOME, &open(t, &[("sword", 1)])).changed, 1, "the same again changes nothing");
    assert_eq!(desk.no(HOME, &open(t, &[("sword", 2)])), LedgerNo::Different {});

    let closed = desk.line(HOST, &close(t, &[("bread", 3)]));
    assert_eq!(closed.state, LineState::Closed { home: goods(&[("bread", 3)]) });
    assert_eq!(desk.line(HOST, &close(t, &[("bread", 3)])), closed);
    assert_eq!(desk.no(HOST, &close(t, &[("bread", 4)])), LedgerNo::Different {});
    assert_eq!(desk.no(HOST, &LedgerRequest::Cancel { trip: t }), LedgerNo::Different {});
    assert_eq!(desk.line(HOME, &open(t, &[("sword", 1)])), closed, "a late copy of the opening shows the end");
}

/// The host says once what the raider did, and only the host. It is still known after a start from the disks.
#[test]
fn what_a_raider_did_is_kept_with_the_trip() {
    let disks = Disks::made();
    let (home, host) = (Asker::World { id: HOME }, Asker::World { id: HOST });
    let (mut ledger, _) = disks.open().unwrap();
    let id = trip(HOME, 1);
    ledger.handle(home, &open(id, &[("axe", 1)])).unwrap();
    let deeds = Deeds { attacked: true, fell: false, walls: 3 };
    let told = |deeds| LedgerRequest::CloseRaid { trip: id, home: goods(&[("axe", 1)]), deeds };
    for no in [home, Asker::World { id: OTHER_HOME }, Asker::Operator {}] {
        assert_eq!(ledger.handle(no, &told(deeds)).unwrap(), LedgerAnswer::No { why: LedgerNo::NotYours {} });
    }
    let answer = ledger.handle(host, &told(deeds)).unwrap();
    let LedgerAnswer::Now { line } = &answer else { panic!("{answer:?}") };
    assert_eq!(line.state, LineState::Raided { home: goods(&[("axe", 1)]), deeds });
    drop(ledger);
    let (mut ledger, _) = disks.open().unwrap();
    assert_eq!(ledger.handle(host, &told(deeds)).unwrap(), answer);
    assert_eq!(ledger.handle(home, &LedgerRequest::Get { trip: id }).unwrap(), answer);
    for other in [told(Deeds { walls: 4, ..deeds }), close(id, &[("axe", 1)]), LedgerRequest::Cancel { trip: id }] {
        assert_eq!(ledger.handle(host, &other).unwrap(), LedgerAnswer::No { why: LedgerNo::Different {} });
    }
}

/// Lines in the ledgers of today must be readable for ever.
#[test]
fn a_trip_ends_in_the_same_bytes_as_ever() {
    let bytes = |state: LineState| {
        assert_eq!(LineState::from_bytes(&state.to_bytes()), Ok(state.clone()));
        state.to_bytes()
    };
    assert_eq!(bytes(LineState::Open {}), [1]);
    assert_eq!(bytes(LineState::Closed { home: goods(&[("a", 2)]) }), [2, 1, 1, 97, 2]);
    assert_eq!(bytes(LineState::Cancelled {}), [3]);
    assert_eq!(bytes(LineState::Void {}), [4]);
    let deeds = Deeds { attacked: true, fell: false, walls: 3 };
    assert_eq!(bytes(LineState::Raided { home: goods(&[("a", 2)]), deeds }), [5, 1, 1, 97, 2, 1, 0, 3]);
    let request = LedgerRequest::CloseRaid { trip: trip(1, 2), home: goods(&[]), deeds };
    assert_eq!(request.to_bytes(), [9, 1, 1, 2, 0, 1, 0, 3]);
}

#[test]
fn everybody_does_only_their_own_part() {
    let mut desk = Desk::new();
    let t = trip(HOME, 1);
    assert_eq!(desk.no(OTHER_HOME, &open(t, &[])), LedgerNo::NotYours {});
    assert_eq!(desk.no(HOST, &LedgerRequest::Cancel { trip: t }), LedgerNo::Unknown {});
    desk.line(HOME, &open(t, &[("sword", 1)]));
    let not_yours = [
        (HOME, LedgerRequest::Cancel { trip: t }),
        (HOME, close(t, &[("sword", 99)])),
        (OTHER_HOME, LedgerRequest::Get { trip: t }),
        (OTHER_HOME, hand(1, t, None, &[("sword", 1)])),
        (HOST, LedgerRequest::Void { host: HOST }),
    ];
    for (world, request) in not_yours {
        assert_eq!(desk.no(world, &request), LedgerNo::NotYours {}, "{request:?}");
    }
    let operator = desk.ledger.handle(Asker::Operator {}, &close(t, &[])).unwrap();
    assert_eq!(operator, LedgerAnswer::No { why: LedgerNo::NotYours {} });
    assert_eq!(desk.line(HOST, &LedgerRequest::Get { trip: t }).owns, goods(&[("sword", 1)]));
}

#[test]
fn nonsense_is_refused() {
    let mut desk = Desk::new();
    let long = "x".repeat(ff_protocol::LONGEST_ID + 1);
    for bad in [goods(&[("sword", 0)]), goods(&[("", 1)]), goods(&[(&long, 1)])] {
        let request =
            LedgerRequest::Open { trip: trip(HOME, 1), player: "Ada".into(), host: HOST, content: CONTENT, goods: bad };
        assert_eq!(desk.no(HOME, &request), LedgerNo::Invalid {});
    }
    assert_eq!(desk.no(HOST, &open(trip(HOST, 1), &[])), LedgerNo::Invalid {}, "a trip to its own home");
    let t = trip(HOME, 1);
    desk.line(HOME, &open(t, &[("sword", 1)]));
    assert_eq!(desk.no(HOST, &hand(1, t, Some(t), &[("sword", 1)])), LedgerNo::Invalid {});
    assert_eq!(desk.no(HOST, &hand(1, t, None, &[])), LedgerNo::Invalid {});
}

#[test]
fn a_hand_over_moves_goods_once() {
    let mut desk = Desk::new();
    let (a, b) = (trip(HOME, 1), trip(OTHER_HOME, 1));
    desk.line(HOME, &open(a, &[("coal", 10), ("sword", 1)]));
    desk.line(OTHER_HOME, &open(b, &[("coal", 1)]));
    let first = hand(1, a, Some(b), &[("coal", 4)]);
    assert!(desk.handed(&first));
    assert!(desk.handed(&first), "the lost answer is given again");
    assert_eq!(desk.line(HOST, &LedgerRequest::Get { trip: a }).owns, goods(&[("coal", 6), ("sword", 1)]));
    assert_eq!(desk.line(HOST, &LedgerRequest::Get { trip: b }).owns, goods(&[("coal", 5)]));

    let too_much = hand(2, a, None, &[("coal", 7)]);
    assert!(!desk.handed(&too_much));
    assert!(desk.handed(&hand(3, a, None, &[("coal", 6)])));
    assert_eq!(desk.no(HOST, &too_much), LedgerNo::TooOld {});
    assert_eq!(desk.no(HOST, &first), LedgerNo::TooOld {});
    assert_eq!(desk.no(HOST, &LedgerRequest::Cancel { trip: a }), LedgerNo::Different {}, "that trip came in");

    desk.line(HOST, &close(b, &[]));
    assert!(!desk.handed(&hand(4, a, Some(b), &[("sword", 1)])), "nothing goes to somebody who left");
    assert!(!desk.handed(&hand(5, b, Some(a), &[("coal", 1)])), "or comes from there");
    let line = desk.line(HOST, &LedgerRequest::Get { trip: a });
    assert_eq!(line.owns, goods(&[("sword", 1)]));
    assert_eq!(line.brought, goods(&[("coal", 10), ("sword", 1)]), "what was brought is never forgotten");
}

#[test]
fn a_no_stays_a_no() {
    let mut desk = Desk::new();
    let (a, b) = (trip(HOME, 1), trip(OTHER_HOME, 1));
    desk.line(HOME, &open(a, &[("sword", 1)]));
    let early = hand(1, a, Some(b), &[("sword", 1)]);
    assert!(!desk.handed(&early));
    desk.line(OTHER_HOME, &open(b, &[]));
    assert!(!desk.handed(&early), "the host may have acted on the first answer");
}

#[test]
fn an_amount_that_is_too_large_is_a_no() {
    let mut desk = Desk::new();
    let (a, b) = (trip(HOME, 1), trip(OTHER_HOME, 1));
    desk.line(HOME, &open(a, &[("coal", u64::MAX)]));
    desk.line(OTHER_HOME, &open(b, &[("coal", 1)]));
    assert!(!desk.handed(&hand(1, a, Some(b), &[("coal", u64::MAX)])));
}

#[test]
fn a_lost_host_gives_back_what_its_guests_still_own() {
    let mut desk = Desk::new();
    let (a, b, gone) = (trip(HOME, 1), trip(OTHER_HOME, 1), trip(HOME, 2));
    desk.line(HOME, &open(a, &[("sword", 1), ("coal", 5)]));
    desk.line(OTHER_HOME, &open(b, &[]));
    desk.line(HOME, &open(gone, &[]));
    desk.line(HOST, &close(gone, &[]));
    assert!(desk.handed(&hand(1, a, Some(b), &[("sword", 1)])));
    assert_eq!(desk.void(HOST), 2);
    assert_eq!(desk.void(HOST), 0);
    let line = desk.line(HOME, &LedgerRequest::Get { trip: a });
    assert_eq!((line.state, line.owns), (LineState::Void {}, goods(&[("coal", 5)])));
    assert_eq!(desk.line(OTHER_HOME, &LedgerRequest::Get { trip: b }).owns, goods(&[("sword", 1)]));
    assert_eq!(desk.no(HOME, &open(trip(HOME, 3), &[])), LedgerNo::HostGone {});
    assert_eq!(desk.no(HOST, &close(a, &[("sword", 1)])), LedgerNo::Different {}, "it returned after all");
}

#[test]
fn a_host_that_shuts_gets_nobody_new() {
    let mut desk = Desk::new();
    let t = trip(HOME, 1);
    desk.line(HOME, &open(t, &[]));
    assert_eq!(desk.ask(HOST, &LedgerRequest::Shut {}), LedgerAnswer::Shut { open: 1 });
    assert_eq!(desk.no(HOME, &open(trip(HOME, 2), &[])), LedgerNo::HostGone {});
    desk.line(HOME, &open(t, &[]));
    desk.line(HOST, &close(t, &[]));
    assert_eq!(desk.ask(HOST, &LedgerRequest::Shut {}), LedgerAnswer::Shut { open: 0 });
}

#[test]
fn a_world_gets_every_later_change_and_only_its_own() {
    let mut desk = Desk::new();
    for n in 1..=250 {
        desk.line(HOME, &open(trip(HOME, n), &[]));
        desk.line(OTHER_HOME, &open(trip(OTHER_HOME, n), &[]));
    }
    desk.line(HOST, &close(trip(HOME, 3), &[]));
    let (mut since, mut seen) = (0, Vec::new());
    loop {
        let LedgerAnswer::Lines { lines } = desk.ask(HOME, &LedgerRequest::ListFor { since }) else { panic!() };
        let Some(last) = lines.last() else { break };
        since = last.changed;
        assert!(lines.len() <= ff_protocol::MOST_LINES);
        seen.extend(lines.into_iter().map(|l| l.trip));
    }
    assert_eq!(seen.len(), 250);
    assert!(seen.iter().all(|t| t.home == HOME));
    assert_eq!(seen.last(), Some(&trip(HOME, 3)), "the newest change comes last");
    assert_eq!(desk.ask(HOME, &LedgerRequest::ListFor { since: u64::MAX }), LedgerAnswer::Lines { lines: vec![] });
}

/// A few changes, the length of the file after each, and what the book said then.
fn story(disks: &Disks) -> Vec<(usize, crate::Book)> {
    let (mut ledger, _) = disks.open().unwrap();
    let (a, b) = (trip(HOME, 1), trip(OTHER_HOME, 1));
    let requests = [
        (HOME, open(a, &[("sword", 1)])),
        (OTHER_HOME, open(b, &[("coal", 3)])),
        (HOST, hand(1, a, Some(b), &[("sword", 1)])),
        (HOST, close(b, &[("sword", 1)])),
    ];
    let mut after = vec![(disks.len(0), ledger.book().clone())];
    for (world, request) in requests {
        ledger.handle(Asker::World { id: world }, &request).unwrap();
        after.push((disks.len(0), ledger.book().clone()));
    }
    after
}

#[test]
fn a_crash_at_any_byte_loses_nothing_that_was_answered() {
    let disks = Disks::made();
    let after = story(&disks);
    let whole = disks.read(0);
    assert_eq!(whole, disks.read(1), "both copies are the same");
    // The first copy is written before the second. Each may have got any part of an entry.
    for pair in after.windows(2) {
        let ((old, before), (new, now)) = (&pair[0], &pair[1]);
        for cut in *old..=*new {
            for (first, second) in [(cut, *old), (*new, cut)] {
                disks.write(0, &whole[..first]);
                disks.write(1, &whole[..second]);
                let (ledger, _) = disks.open().unwrap();
                let expected = if first == *new { now } else { before };
                assert_eq!(ledger.book(), expected, "{first} {second}");
                drop(ledger);
                assert_eq!(disks.read(0), disks.read(1));
                assert_eq!(disks.open().unwrap().1, Repaired::default(), "mended once, whole from then on");
            }
        }
    }
}

#[test]
fn one_bad_disk_is_mended_from_the_other() {
    let disks = Disks::made();
    let after = story(&disks);
    let whole = disks.read(0);
    for copy in 0..2 {
        for at in 20..whole.len() {
            let mut bad = whole.clone();
            bad[at] ^= 0x10;
            disks.write(copy, &bad);
            let (ledger, repaired) = disks.open().unwrap();
            assert_eq!(ledger.book(), &after[4].1);
            assert!(repaired.mended > 0);
            drop(ledger);
            assert_eq!(disks.read(copy), whole);
        }
    }
}

#[test]
fn different_bad_places_are_mended_from_each_other() {
    let disks = Disks::made();
    let after = story(&disks);
    let whole = disks.read(0);
    for (first, second) in [(1, 4), (4, 1), (2, 3), (4, 3)] {
        for (copy, entry) in [(0, first), (1, second)] {
            let mut bad = whole.clone();
            bad[after[entry - 1].0 + 15] ^= 1;
            disks.write(copy, &bad);
        }
        let (ledger, repaired) = disks.open().unwrap();
        assert_eq!((ledger.book(), repaired), (&after[4].1, Repaired { mended: 2, cut: false }));
        drop(ledger);
        assert_eq!((disks.read(0), disks.read(1)), (whole.clone(), whole.clone()));
    }
    // An old copy and a new one that is bad further back.
    let mut bad = whole.clone();
    bad[after[0].0 + 15] ^= 1;
    disks.write(0, &bad);
    disks.write(1, &whole[..after[1].0]);
    assert_eq!(disks.open().unwrap().0.book(), &after[4].1);
}

/// Whoever had an answer about the last entry must not find it gone.
#[test]
fn a_bad_end_in_both_copies_is_no_crash() {
    let disks = Disks::made();
    let after = story(&disks);
    let whole = disks.read(0);
    let mut bad = whole.clone();
    *bad.last_mut().unwrap() ^= 1;
    for (first, second) in [
        (&bad[..], &bad[..]),
        (&bad[..], &whole[..after[3].0 + 9]),
        (&bad[..], &whole[..after[1].0]),
        (&whole[..after[3].0], &bad[..]),
        (&whole[..after[1].0], &bad[..]),
    ] {
        disks.write(0, first);
        disks.write(1, second);
        let opened = disks.open();
        if first.len() == after[1].0 || second.len() == after[1].0 {
            // The third entry is still in one of them, the last in none.
            assert!(matches!(opened, Err(OpenError::Damaged { good_entries: 3 })));
        } else {
            assert!(matches!(opened, Err(OpenError::Damaged { .. })));
        }
        assert_eq!((&disks.read(0)[..], &disks.read(1)[..]), (first, second), "nothing was touched");
    }
}

#[test]
fn a_name_stands_for_one_request() {
    let mut desk = Desk::new();
    let (a, b) = (trip(HOME, 1), trip(OTHER_HOME, 1));
    desk.line(HOME, &open(a, &[("coal", 1), ("sword", 1)]));
    desk.line(OTHER_HOME, &open(b, &[]));
    assert!(desk.handed(&hand(1, a, Some(b), &[("coal", 1)])));
    assert_eq!(desk.no(HOST, &hand(1, a, Some(b), &[("sword", 1)])), LedgerNo::Different {});
}

/// What a trip owns has to fit into its closing.
#[test]
fn no_trip_gets_more_kinds_than_it_can_bring_home() {
    let mut desk = Desk::new();
    let (a, b) = (trip(HOME, 1), trip(OTHER_HOME, 1));
    let kinds = |from: usize, n: usize| -> NamedGoods { (from..from + n).map(|i| (format!("k{i}"), 1)).collect() };
    for (home, trip, goods) in [(HOME, a, kinds(0, 200)), (OTHER_HOME, b, kinds(200, 200))] {
        desk.line(home, &LedgerRequest::Open { trip, player: "Ada".into(), host: HOST, content: CONTENT, goods });
    }
    let hand = |number, n| LedgerRequest::HandOver {
        name: HandOverName { epoch: 1, number },
        from: a,
        to: Some(b),
        goods: kinds(0, n),
    };
    assert!(!desk.handed(&hand(1, 57)));
    assert!(desk.handed(&hand(2, 56)));
}

#[test]
fn damage_that_no_crash_explains_is_not_passed_over() {
    let disks = Disks::made();
    let after = story(&disks);
    let whole = disks.read(0);
    let mut bad = whole.clone();
    bad[after[1].0 + 20] ^= 1;
    // The second copy is an old one, so nobody has the second entry any more.
    disks.write(0, &bad);
    disks.write(1, &whole[..after[1].0]);
    assert!(matches!(disks.open(), Err(OpenError::Damaged { good_entries: 1 })));
    let mut bad = whole.clone();
    bad[after[1].0] ^= 1;
    disks.write(0, &bad);
    assert!(matches!(disks.open(), Err(OpenError::Damaged { good_entries: 1 })), "a wrong length hides nothing");
    assert_eq!(disks.read(0), bad, "and nothing was touched");

    let other = Disks::new();
    let [a, b] = other.folders();
    Ledger::create([&a, &b], 78).unwrap();
    disks.write(0, &whole);
    disks.write(1, &other.read(0));
    assert!(matches!(disks.open(), Err(OpenError::CopiesDiffer)));
}

#[test]
fn a_missing_copy_needs_an_operator() {
    let disks = Disks::made();
    let after = story(&disks);
    let [a, b] = disks.folders();
    assert!(matches!(Ledger::create([&a, &b], 1), Err(OpenError::Exists(_))));
    let whole = disks.read(0);
    fs::remove_file(disks.file(1)).unwrap();
    assert!(matches!(disks.open(), Err(OpenError::Missing(_))));

    let mut bad = whole.clone();
    *bad.last_mut().unwrap() ^= 1;
    disks.write(0, &bad);
    assert!(matches!(Ledger::replace_copy(&a, &b), Err(OpenError::Damaged { good_entries: 3 })));
    disks.write(0, &whole);
    Ledger::replace_copy(&a, &b).unwrap();
    assert_eq!(disks.open().unwrap().0.book(), &after[4].1);
}

#[test]
fn only_one_process_writes() {
    let disks = Disks::made();
    let _first = disks.open().unwrap();
    assert!(matches!(disks.open(), Err(OpenError::InUse(_))));
}

#[test]
fn after_a_failed_write_nobody_gets_an_answer() {
    let disks = Disks::made();
    let (mut ledger, _) = disks.open().unwrap();
    let ask = |ledger: &mut Ledger, r: &LedgerRequest| ledger.handle(Asker::World { id: HOME }, r);
    ask(&mut ledger, &open(trip(HOME, 1), &[])).unwrap();
    ledger.break_second_disk();
    ask(&mut ledger, &open(trip(HOME, 2), &[])).unwrap_err();
    ask(&mut ledger, &LedgerRequest::Get { trip: trip(HOME, 1) }).unwrap_err();
    drop(ledger);
    let (mut ledger, repaired) = disks.open().unwrap();
    assert_eq!(repaired.mended, 1, "it was on one disk, and nobody was told that it wasn't");
    ask(&mut ledger, &open(trip(HOME, 2), &[])).unwrap();
}

/// Thousands of requests, many repeated or late, with a restart now and then. Counted beside
/// it: no trip owns what nobody brought.
#[test]
fn goods_never_multiply() {
    let disks = Disks::made();
    let mut ledger = disks.open().unwrap().0;
    let mut rng = Rng::new(5, "ledger");
    let mut sent: Vec<(u64, LedgerRequest)> = Vec::new();
    let mut taken: BTreeMap<String, u64> = BTreeMap::new();
    let mut number = 0;
    let mut done = 0;
    for step in 0..3000 {
        let some = |rng: &mut Rng| trip(1 + rng.below(3), 1 + u32::try_from(rng.below(12)).unwrap());
        let (world, request) = if !sent.is_empty() && rng.below(4) == 0 {
            sent[usize::try_from(rng.below(sent.len() as u64)).unwrap()].clone()
        } else {
            let t = some(&mut rng);
            let part = [("coal", 1 + rng.below(6))];
            match rng.below(8) {
                0..=2 => (t.home, open(t, &[("coal", 10)])),
                3 => (HOST, close(t, &part)),
                4 => (HOST, LedgerRequest::Cancel { trip: t }),
                _ => {
                    number += 1;
                    let to = (rng.below(3) > 0).then(|| some(&mut rng));
                    (HOST, hand(number, t, to, &part))
                }
            }
        };
        let fresh = !sent.contains(&(world, request.clone()));
        let answer = ledger.handle(Asker::World { id: world }, &request).unwrap();
        if let (true, LedgerRequest::HandOver { to: None, goods, .. }, LedgerAnswer::HandedOver { yes: true, .. }) =
            (fresh, &request, &answer)
        {
            goods.iter().for_each(|(id, n)| *taken.entry(id.clone()).or_default() += n);
            done += 1;
        }
        sent.push((world, request));
        let sum =
            |what: fn(&Line) -> &NamedGoods| -> u64 { ledger.book().lines().filter_map(|l| what(l).get("coal")).sum() };
        assert_eq!(sum(|l| &l.owns) + taken.get("coal").unwrap_or(&0), sum(|l| &l.brought), "step {step}");
        if step % 100 == 99 {
            let before = ledger.book().clone();
            drop(ledger);
            ledger = disks.open().unwrap().0;
            assert_eq!(ledger.book(), &before);
        }
    }
    assert!(done > 20, "{done}");
}

#[test]
fn requests_survive_the_wire() {
    let request = hand(3, trip(HOME, 1), None, &[("coal", 2)]);
    assert_eq!(LedgerRequest::from_bytes(&request.to_bytes()), Ok(request));
}
