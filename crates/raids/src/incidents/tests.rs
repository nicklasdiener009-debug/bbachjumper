use super::*;
use crate::KeyPart;
use ff_api::{EntityId, PlayerId, TeamId};
use ff_base::{Reader, Rng, Wire, TICKS_PER_SECOND};
use ff_content::{Content, ItemId};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const A: TeamId = TeamId(1);
const B: TeamId = TeamId(2);
const C: TeamId = TeamId(3);
const D: TeamId = TeamId(4);
const HOMES: [TeamId; 4] = [A, B, C, D];

/// Short times in ticks, so that a test can play through weeks of them.
fn terms() -> Terms {
    Terms {
        breach: 2000,
        stop: 1000,
        idle: 30,
        length: 100,
        answer: 40,
        grace: 9,
        respite: 300,
        same: 600,
        again: 50,
        lies: 12,
        back: 20,
        tier: 3,
        worth: [1000, 2000, 3000],
    }
}

/// Two players a home and three machines: numbers 11, 12 and 13 in home 1, of tier 4, 3 and 5. The last one stands idle.
struct World {
    private: bool,
    pause: Option<u64>,
    owners: BTreeMap<TeamId, Vec<PlayerId>>,
    away: BTreeSet<PlayerId>,
    friends: BTreeSet<(TeamId, TeamId)>,
    fitted: BTreeMap<TeamId, Vec<Fitted>>,
}

impl Homes for World {
    fn is_private(&self) -> bool {
        self.private
    }
    fn owners(&self, team: TeamId) -> Vec<PlayerId> {
        self.owners.get(&team).cloned().unwrap_or_default()
    }
    fn is_here(&self, player: PlayerId) -> bool {
        !self.away.contains(&player)
    }
    fn fitted(&self, team: TeamId) -> Vec<Fitted> {
        self.fitted.get(&team).cloned().unwrap_or_default()
    }
    fn were_together(&self, one: TeamId, other: TeamId) -> bool {
        self.friends.contains(&(one.min(other), one.max(other)))
    }
    fn pause_in(&self) -> Option<u64> {
        self.pause
    }
}

fn one(team: TeamId) -> PlayerId {
    PlayerId(u32::from(team.0) * 10 + 1)
}
fn two(team: TeamId) -> PlayerId {
    PlayerId(u32::from(team.0) * 10 + 2)
}
/// `which`: 1 is the best working one, 2 a smaller one, 3 a great one that stands idle.
fn machine(team: TeamId, which: u32) -> EntityId {
    EntityId(u32::from(team.0) * 10 + which)
}
fn part(team: TeamId, which: u32) -> KeyPart {
    KeyPart { number: u64::from(machine(team, which).0), item: ItemId(1), tier: [4, 3, 5][which as usize - 1] }
}

/// The rules, the world around them, and what they told it to do.
struct Play {
    terms: Terms,
    now: u64,
    world: World,
    rules: Incidents,
    told: Vec<Settled>,
}

impl Play {
    /// Four homes, all open.
    fn new() -> Self {
        let fitted = |t| [1, 2, 3].map(|n| Fitted { machine: machine(t, n), part: part(t, n), works: n != 3 }).to_vec();
        let world = World {
            private: false,
            pause: None,
            owners: HOMES.map(|t| (t, vec![one(t), two(t)])).into(),
            away: BTreeSet::new(),
            friends: BTreeSet::new(),
            fitted: HOMES.map(|t| (t, fitted(t))).into(),
        };
        let mut play = Self { terms: terms(), now: 1000, world, rules: Incidents::default(), told: vec![] };
        for t in HOMES {
            assert_eq!(play.rules.agree(&play.world, t, one(t)), Ok(false));
            assert_eq!(play.rules.agree(&play.world, t, two(t)), Ok(true));
        }
        play
    }

    /// Calls the rules, and checks what has to hold after every call.
    fn call<T>(&mut self, f: impl FnOnce(&mut Incidents, &Terms, u64, &World) -> Result<T, No>) -> Result<T, No> {
        let before = self.rules.clone();
        let result = f(&mut self.rules, &self.terms, self.now, &self.world);
        if result.is_err() {
            assert_eq!(self.rules, before, "a refused call changed something");
        }
        self.rules.check(self.now).unwrap();
        let mut saved = vec![];
        self.rules.put(&mut saved);
        let mut reader = Reader::new(&saved);
        assert_eq!(Incidents::get(&mut reader).unwrap(), self.rules);
        reader.end().unwrap();
        result
    }

    fn hear(&mut self, settled: Vec<Settled>) {
        for s in &settled {
            match s {
                Settled::Taken { home, machine, .. } | Settled::Forfeit { home, machine, .. } => {
                    let fitted = self.world.fitted.get_mut(home).unwrap();
                    let at = fitted.iter().position(|f| f.machine == *machine).expect("a part that is not there");
                    fitted.remove(at);
                }
                Settled::Back { home, machine, part } => {
                    self.world.fitted.get_mut(home).unwrap().push(Fitted {
                        machine: *machine,
                        part: *part,
                        works: part.tier != 5,
                    });
                }
                _ => {}
            }
        }
        self.told.extend(settled);
    }

    fn act(&mut self, by: PlayerId, on: TeamId, what: Deed) -> Result<u32, No> {
        let of = TeamId((by.0 / 10) as _);
        let act = Act { by, of, on, small: true, what };
        let may = self.rules.may(&self.terms, self.now, &self.world, &act);
        let done = self.call(|r, t, now, w| r.act(t, now, w, &act));
        assert_eq!(may, done.as_ref().map(|_| ()).map_err(|no| *no));
        let done = done?;
        self.hear(done.settled);
        Ok(done.harm)
    }
    fn open(&mut self, by: PlayerId, on: TeamId) -> Result<u32, No> {
        self.act(by, on, Deed::Breach { harm: 1000, opens: true })
    }
    fn scratch(&mut self, by: PlayerId, on: TeamId, harm: u32) -> Result<u32, No> {
        self.act(by, on, Deed::Breach { harm, opens: false })
    }
    fn take(&mut self, by: PlayerId, on: TeamId, which: u32) -> Result<u32, No> {
        self.act(by, on, Deed::Take { machine: machine(on, which) })
    }
    fn escape(&mut self, by: PlayerId) -> Result<(), No> {
        let settled = self.call(|r, t, now, _| r.escape(t, now, by))?;
        self.hear(settled);
        Ok(())
    }
    fn drop_part(&mut self, by: PlayerId) -> Result<(), No> {
        let settled = self.call(|r, t, now, _| r.drop_part(t, now, by))?;
        self.hear(settled);
        Ok(())
    }
    fn give_up(&mut self, team: TeamId) -> Result<(), No> {
        let settled = self.call(|r, t, now, w| r.give_up(t, now, w, team, one(team)))?;
        self.hear(settled);
        Ok(())
    }
    fn ask_peace(&mut self, by: PlayerId) -> Result<(), No> {
        let settled = self.call(|r, _, _, w| r.ask_peace(w, TeamId((by.0 / 10) as _), by))?;
        self.hear(settled);
        Ok(())
    }
    fn wait(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.now += 1;
            let settled = self.call(|r, t, now, w| Ok(r.tick(t, now, w))).unwrap();
            self.hear(settled);
        }
    }
    fn restart(&mut self) {
        let server_is_back = |r: &mut Incidents, t: &Terms, now, _: &World| {
            r.server_is_back(t, now);
            Ok(())
        };
        self.call(server_is_back).unwrap();
    }
    fn leaves(&mut self, team: TeamId) {
        self.world.away.extend([one(team), two(team)]);
    }
    fn comes_back(&mut self, team: TeamId) {
        self.world.away.remove(&one(team));
    }

    /// Robs `on` and gets away with its smaller or best part.
    fn rob(&mut self, by: PlayerId, on: TeamId, which: u32) {
        self.take(by, on, which).unwrap();
        self.escape(by).unwrap();
    }
    fn id(&self, of: TeamId) -> IncidentId {
        self.rules.backs(of).unwrap().0
    }
    fn won(&self) -> Vec<(TeamId, u64)> {
        let won = |s: &Settled| if let Settled::Won { team, part } = s { Some((*team, part.number)) } else { None };
        self.told.iter().filter_map(won).collect()
    }
    /// Who lost a stake, to whom, and what it mends.
    fn forfeits(&self) -> Vec<(TeamId, TeamId, u32)> {
        let lost = |s: &Settled| match s {
            Settled::Forfeit { home, to, worth, .. } => Some((*home, *to, *worth)),
            _ => None,
        };
        self.told.iter().filter_map(lost).collect()
    }
    fn is_quiet(&self) -> bool {
        self.rules.running().next().is_none()
    }
}

#[test]
fn the_games_own_numbers_make_sense() {
    let content = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
    let terms = Terms::read(&content).unwrap();
    assert_eq!(terms.settles_within(), 40 * 60 * TICKS_PER_SECOND);
    for name in ["incident_grace_seconds", "incident_breach_permille", "raid_steal_tier"] {
        let mut without = content.clone();
        without.balance.remove(name);
        assert_eq!(Terms::read(&without), Err(name.to_string()));
    }
}

#[test]
fn a_theft_is_paid_once_when_nobody_answered() {
    let mut p = Play::new();
    p.act(one(A), B, Deed::Pull { machine: machine(B, 1) }).unwrap();
    assert!(p.rules.is_held(B, machine(B, 1)) && p.rules.is_held(A, machine(A, 1)));
    assert!(!p.rules.is_held(A, machine(A, 2)), "only one part is at stake");
    p.take(one(A), B, 1).unwrap();
    assert!(p.rules.is_bound(one(A)) && !p.rules.is_bound(two(A)));
    p.escape(one(A)).unwrap();
    assert_eq!(p.escape(one(A)), Err(No::Nothing));
    p.wait(39);
    assert_eq!(p.won(), []);
    p.wait(1);
    assert_eq!(p.won(), [(A, 21)]);
    assert!(p.is_quiet() && !p.rules.is_held(A, machine(A, 1)));
    p.wait(700);
    assert_eq!(p.won().len(), 1);
    assert_eq!(p.forfeits(), []);
}

#[test]
fn who_may_not_act() {
    let mut p = Play::new();
    let act = Act { by: one(A), of: A, on: B, small: false, what: Deed::Breach { harm: 100, opens: false } };
    let asks = |p: &Play, act: Act| p.rules.may(&p.terms, p.now, &p.world, &act);
    assert_eq!(asks(&p, act), Err(No::TooTall));
    let act = Act { small: true, ..act };
    assert_eq!(asks(&p, act), Ok(()));
    assert_eq!(asks(&p, Act { on: A, ..act }), Err(No::Nothing));
    assert_eq!(asks(&p, Act { of: C, ..act }), Err(No::Nothing), "nobody risks the home of others");
    assert_eq!(asks(&p, Act { on: TeamId(9), ..act }), Err(No::Protected));
    p.world.private = true;
    assert_eq!(asks(&p, act), Err(No::Private));
    assert_eq!(p.rules.agree(&p.world, A, one(A)), Err(No::Private));
    p.world.private = false;
    p.leaves(B);
    assert_eq!(asks(&p, act), Err(No::Protected), "nobody is there to defend it");
    p.comes_back(B);
    for what in [Deed::Breach { harm: 0, opens: true }, Deed::Stop { harm: 0 }] {
        assert_eq!(asks(&p, Act { what, ..act }), Err(No::Nothing));
    }
    assert_eq!(asks(&p, Act { what: Deed::Take { machine: machine(C, 1) }, ..act }), Err(No::NotThis));
}

#[test]
fn a_world_that_turns_private_is_at_peace() {
    let mut p = Play::new();
    p.world.private = true;
    p.wait(1);
    assert!(HOMES.iter().all(|t| !p.rules.is_open(*t)));
}

#[test]
fn an_empty_shed_or_a_small_mill_risks_too_little() {
    let mut p = Play::new();
    assert_eq!(p.take(one(A), B, 3), Err(No::StakeTooSmall));
    for f in p.world.fitted.get_mut(&A).unwrap() {
        f.works &= f.part.tier == 3;
    }
    assert_eq!(p.take(one(A), B, 1), Err(No::StakeTooSmall));
    assert_eq!(p.take(one(A), B, 2), Ok(0), "but it can raid at its own level");
    for f in p.world.fitted.get_mut(&C).unwrap() {
        f.works = false;
    }
    assert_eq!(p.scratch(one(C), D, 10), Err(No::NothingAtStake));
    p.world.fitted.get_mut(&C).unwrap().clear();
    assert_eq!(p.scratch(one(C), D, 10), Err(No::NothingAtStake));
}

#[test]
fn one_home_backs_one_incident_for_all_its_members() {
    let mut p = Play::new();
    p.open(one(A), B).unwrap();
    assert_eq!(p.open(two(A), C), Err(No::Busy));
    p.open(two(A), B).unwrap();
    assert_eq!(p.rules.running().count(), 1);
    p.wait(30);
    assert!(matches!(p.rules.backs(A).unwrap().1.phase, Phase::Answer { .. }));
    assert_eq!(p.scratch(one(A), B, 10), Err(No::Busy), "it is over and not settled");
    p.wait(40);
    assert!(p.is_quiet());
    p.wait(300);
    assert_eq!(p.open(one(A), B), Err(No::Protected), "not the same attackers again");
    assert_eq!(p.open(one(C), B), Ok(1000), "but others");
}

#[test]
fn who_changed_teams_stays_the_same_attacker() {
    let mut p = Play::new();
    p.open(one(A), B).unwrap();
    p.wait(400);
    p.world.owners.insert(A, vec![two(A)]);
    p.world.owners.insert(C, vec![one(C), two(C), one(A)]);
    p.rules.agree(&p.world, C, one(A)).unwrap();
    let act = Act { by: one(A), of: C, on: B, small: true, what: Deed::Stop { harm: 100 } };
    assert_eq!(p.rules.may(&p.terms, p.now, &p.world, &act), Err(No::Protected));
    assert_eq!(p.rules.may(&p.terms, p.now, &p.world, &Act { by: one(C), ..act }), Ok(()));
}

#[test]
fn all_attackers_share_what_a_home_takes() {
    let mut p = Play::new();
    p.scratch(one(C), B, 500).unwrap();
    p.open(one(A), B).unwrap();
    assert_eq!(p.scratch(one(D), B, 10), Err(No::Protected), "respite holds from the first opening");
    assert_eq!(p.open(one(A), B), Err(No::Holds));
    assert_eq!(p.scratch(one(C), B, 900), Ok(500), "only what is left");
    assert_eq!(p.scratch(one(A), B, 10), Err(No::Holds));
    assert_eq!(p.act(one(A), B, Deed::Stop { harm: 1001 }), Err(No::Holds));
    p.act(one(A), B, Deed::Stop { harm: 1000 }).unwrap();
    assert_eq!(p.act(one(C), B, Deed::Stop { harm: 1 }), Err(No::Holds));
}

#[test]
fn scratches_give_no_protection_and_cost_nothing() {
    let mut p = Play::new();
    p.scratch(one(A), B, 999).unwrap();
    p.scratch(one(C), B, 999).unwrap();
    p.give_up(A).unwrap();
    p.give_up(C).unwrap();
    assert!(p.is_quiet());
    assert_eq!((p.won(), p.forfeits()), (vec![], vec![]));
    assert_eq!(p.scratch(one(A), B, 10), Err(No::Protected), "the same ones wait a little");
    assert_eq!(p.act(one(D), B, Deed::Breach { harm: 2000, opens: true }), Ok(2000), "all of it is there for others");
    p.wait(50);
    assert_eq!(p.scratch(one(A), B, 10), Err(No::Protected), "now it has its respite");
}

#[test]
fn much_scratching_is_a_breach() {
    let mut p = Play::new();
    p.scratch(one(A), B, 999).unwrap();
    assert_eq!(p.rules.standing(B).unwrap().respite, 0);
    p.scratch(one(A), B, 1).unwrap();
    assert!(p.rules.standing(B).unwrap().respite > p.now);
    p.give_up(A).unwrap();
    assert_eq!(p.forfeits(), [(A, B, 1000)]);
}

#[test]
fn small_blows_do_not_hold_a_home_for_ever() {
    let mut p = Play::new();
    for _ in 0..30 {
        p.scratch(one(A), B, 1).unwrap();
        p.wait(1);
    }
    assert!(p.is_quiet(), "no act of weight");

    // And acts of weight only until the longest time is up.
    let mut p = Play::new();
    for _ in 0..10 {
        let _ = p.scratch(one(A), B, 150);
        p.wait(10);
    }
    assert!(matches!(p.rules.backs(A).unwrap().1.phase, Phase::Answer { .. }));
}

#[test]
fn a_third_home_finds_the_thiefs_home() {
    let mut p = Play::new();
    p.rob(one(A), B, 1);
    p.wait(20);
    assert_eq!(p.take(one(C), A, 2), Err(No::NotThis), "only what is at stake");
    p.take(one(C), A, 1).unwrap();
    assert!(!p.rules.backs(A).unwrap().1.answered);
    p.wait(25);
    assert_eq!(p.won(), [], "first who has a part in hand");
    p.escape(one(C)).unwrap();
    p.wait(1);
    assert_eq!(p.won(), [(A, 21)], "what got away before is paid");
    p.wait(40);
    assert_eq!(p.won(), [(A, 21), (C, 11)]);
    assert_eq!(p.forfeits(), []);
}

#[test]
fn others_end_no_raid_before_the_stake_is_lost() {
    let mut p = Play::new();
    p.take(one(A), B, 1).unwrap();
    p.open(one(D), A).unwrap();
    assert!(p.rules.carries(one(A)).is_some(), "a break-in by others ends nothing");
    p.take(one(D), A, 1).unwrap();
    p.escape(one(D)).unwrap();
    p.wait(39);
    assert!(p.rules.carries(one(A)).is_some());
    p.wait(1);
    assert_eq!(p.won(), [(D, 11)]);
    assert!(p.rules.carries(one(A)).is_none(), "now it has paid");
    p.leaves(A);
    p.wait(100);
    assert_eq!((p.won().len(), p.forfeits()), (1, vec![]));
}

#[test]
fn a_break_in_by_others_shields_nobody_from_the_robbed() {
    let mut p = Play::new();
    p.rob(one(A), B, 1);
    p.open(one(C), A).unwrap();
    p.open(one(C), A).unwrap();
    assert_eq!(p.scratch(one(D), A, 10), Err(No::Protected));
    p.take(one(B), A, 1).unwrap();
    assert!(p.rules.backs(A).unwrap().1.answered);
}

#[test]
fn friends_stage_nothing_for_each_other() {
    let mut p = Play::new();
    p.world.friends.insert((A, C));
    assert_eq!(p.open(one(C), A), Err(No::Protected));
    p.rob(one(A), B, 1);
    assert_eq!(p.take(one(C), A, 1), Err(No::Protected));
    p.world.friends.insert((A, B));
    assert_eq!(p.take(one(B), A, 1), Ok(0), "no new friendship keeps the robbed away");

    // Friends only since it runs: what they take ends nothing early either.
    let mut p = Play::new();
    p.take(one(A), B, 1).unwrap();
    p.take(one(C), A, 1).unwrap();
    p.escape(one(C)).unwrap();
    p.world.friends.insert((A, C));
    p.wait(40);
    assert_eq!(p.won(), [(C, 11)]);
    assert!(p.rules.carries(one(A)).is_some());
}

#[test]
fn a_stake_that_comes_back_is_still_forfeited() {
    let mut p = Play::new();
    p.rob(one(A), B, 1);
    p.take(one(C), A, 1).unwrap();
    p.escape(one(C)).unwrap();
    p.give_up(A).unwrap();
    p.wait(20);
    assert_eq!(p.forfeits(), []);
    p.give_up(C).unwrap();
    p.wait(1);
    assert_eq!(p.forfeits().iter().filter(|f| f.0 == A).count(), 1);
    assert!(p.is_quiet());
}

#[test]
fn a_stake_that_comes_back_in_the_same_tick_is_forfeited() {
    let mut p = Play::new();
    p.rob(one(A), B, 1);
    p.take(one(C), A, 1).unwrap();
    p.give_up(A).unwrap();
    p.wait(100);
    assert_eq!(p.forfeits().iter().filter(|f| f.0 == A).count(), 1);
    assert_eq!(p.world.fitted[&A].len(), 2);
}

#[test]
fn what_the_raiders_win_does_not_end_the_answer() {
    let mut p = Play::new();
    p.rob(one(A), B, 1);
    p.wait(39);
    p.scratch(one(B), A, 900).unwrap();
    p.wait(1);
    assert_eq!(p.won(), [(A, 21)]);
    assert_eq!(p.take(one(B), A, 1), Ok(0));
}

#[test]
fn an_accomplice_keeps_nobody_from_answering() {
    let mut p = Play::new();
    p.scratch(one(D), B, 10).unwrap();
    p.rob(one(A), B, 1);
    p.open(one(D), B).unwrap();
    p.open(one(C), A).unwrap();
    p.open(one(C), A).unwrap();
    assert_eq!(p.open(one(C), A), Err(No::Holds));
    assert_eq!(p.open(one(B), A), Ok(1000), "one opening is always left for the robbed");
    assert_eq!(p.open(one(B), A), Err(No::Holds));
}

#[test]
fn nobody_has_to_stay_after_the_time_to_answer() {
    let mut p = Play::new();
    p.rob(one(A), B, 1);
    p.wait(35);
    p.open(one(C), A).unwrap();
    p.wait(6);
    p.leaves(A);
    p.wait(40);
    assert_eq!((p.won(), p.forfeits()), (vec![(A, 21)], vec![]));
}

#[test]
fn the_robbed_answer_without_a_second_stake() {
    let mut p = Play::new();
    p.rob(one(A), B, 1);
    assert_eq!(p.scratch(one(B), C, 10), Err(No::OwnRespite), "but only the raiders");
    p.take(one(B), A, 1).unwrap();
    assert_eq!(p.rules.backs(B).unwrap().1.stake, None);
    p.escape(one(B)).unwrap();
    p.wait(1);
    let mut won = p.won();
    won.sort();
    assert_eq!(won, [(A, 21), (B, 11)]);
    assert!(p.is_quiet());
}

#[test]
fn two_homes_at_each_other_never_wait_in_a_circle() {
    let mut p = Play::new();
    p.take(one(A), B, 1).unwrap();
    assert_eq!(p.take(one(B), A, 1), Err(No::UnderAttack), "first its own home");
    p.escape(one(A)).unwrap();
    p.take(one(B), A, 1).unwrap();
    // Both have a part of the other, and both drop out.
    p.leaves(A);
    p.leaves(B);
    p.wait(200);
    assert!(p.is_quiet());
    assert_eq!(p.won(), [(A, 21)]);
    assert_eq!(p.forfeits(), []);
    assert_eq!(p.world.fitted[&A].len(), 3, "what was not out of reach went back");
}

#[test]
fn an_answer_that_had_begun_may_finish() {
    let mut p = Play::new();
    p.rob(one(A), B, 1);
    p.wait(39);
    p.open(one(C), A).unwrap();
    p.wait(29);
    assert_eq!(p.won(), []);
    p.wait(1);
    assert_eq!(p.won(), [(A, 21)]);
}

#[test]
fn a_touch_keeps_no_home_open_longer() {
    let mut p = Play::new();
    p.rob(one(A), B, 1);
    p.wait(39);
    p.act(one(C), A, Deed::Pull { machine: machine(A, 1) }).unwrap();
    p.scratch(one(C), A, 300).unwrap();
    p.wait(1);
    assert_eq!(p.won(), [(A, 21)]);
}

#[test]
fn nobodys_scratches_keep_the_robbed_from_answering() {
    let mut p = Play::new();
    // B once scratched at A itself, which would keep it away for a while.
    p.scratch(one(B), A, 1).unwrap();
    p.give_up(B).unwrap();
    p.scratch(one(C), B, 100).unwrap();
    p.rob(one(A), B, 1);
    assert_eq!(p.scratch(one(B), D, 10), Err(No::UnderAttack));
    p.scratch(one(B), A, 999).unwrap();
    p.give_up(B).unwrap();
    assert_eq!(p.scratch(one(B), A, 999), Err(No::Protected), "one answer and no more");

    let mut p = Play::new();
    p.scratch(one(B), A, 1).unwrap();
    p.give_up(B).unwrap();
    p.rob(one(A), B, 1);
    assert_eq!(p.take(one(B), A, 1), Ok(0));
}

#[test]
fn after_a_restart_a_carrier_who_stays_away_has_lost_it() {
    let mut p = Play::new();
    p.take(one(A), B, 1).unwrap();
    p.world.away.insert(one(A));
    p.restart();
    p.wait(19);
    assert!(p.rules.carries(one(A)).is_some());
    p.wait(1);
    assert!(p.rules.carries(one(A)).is_none());
    p.wait(12);
    assert_eq!(p.world.fitted[&B].len(), 3);
}

#[test]
fn who_gives_up_settles_nothing_for_others() {
    let mut p = Play::new();
    p.rob(one(A), B, 1);
    p.scratch(one(D), C, 10).unwrap();
    p.wait(20);
    p.open(one(D), C).unwrap();
    p.wait(15);
    p.leaves(A);
    p.wait(4);
    p.now += 1;
    p.give_up(D).unwrap();
    p.now -= 1;
    p.wait(1);
    assert_eq!(p.won(), []);
    assert_eq!(p.forfeits().len(), 2);
}

#[test]
fn giving_up_returns_the_prize_and_costs_the_stake_once() {
    let mut p = Play::new();
    p.act(one(A), B, Deed::Breach { harm: 700, opens: true }).unwrap();
    p.rob(one(A), B, 1);
    p.give_up(A).unwrap();
    assert!(p.is_quiet());
    assert_eq!(p.won(), []);
    assert_eq!(p.forfeits(), [(A, B, 700)], "no more than the harm");
    assert_eq!((p.world.fitted[&A].len(), p.world.fitted[&B].len()), (2, 3));
    assert_eq!(p.give_up(A), Err(No::Nothing));
    assert_eq!(p.take(one(C), A, 2), Err(No::NotThis), "a home loses one part at most");
    assert_eq!(p.open(one(C), A), Ok(1000), "but giving up protects no walls");
}

#[test]
fn a_forfeit_waits_for_the_attack_and_is_cleared_by_it() {
    for real in [false, true] {
        let mut p = Play::new();
        p.open(one(A), B).unwrap();
        p.scratch(one(C), A, 10).unwrap();
        p.give_up(A).unwrap();
        assert_eq!(p.forfeits(), []);
        assert_eq!(p.scratch(one(D), A, 10), Err(No::Protected), "nobody new");
        if real {
            p.take(one(C), A, 1).unwrap();
            p.escape(one(C)).unwrap();
        }
        p.wait(200);
        assert!(p.is_quiet());
        assert_eq!(p.forfeits().len(), usize::from(!real));
        assert_eq!(p.won().len(), usize::from(real));
        assert_eq!(p.world.fitted[&A].len(), 2, "one part gone, either way");
    }
}

#[test]
fn absence_has_one_grace() {
    let mut p = Play::new();
    p.open(one(A), B).unwrap();
    p.world.away.insert(one(A));
    p.wait(20);
    assert_eq!(p.rules.backs(A).unwrap().1.grace, Grace::Unused {}, "the mate is there");
    p.leaves(A);
    p.wait(1);
    assert_eq!(p.scratch(one(C), A, 10), Err(No::Protected), "nothing new at an empty home");
    p.wait(8);
    p.comes_back(A);
    p.wait(1);
    assert_eq!(p.rules.backs(A).unwrap().1.grace, Grace::Used {});
    p.wait(3);
    p.leaves(A);
    p.wait(1);
    assert_eq!(p.forfeits(), [(A, B, 1000)], "no second one");
}

#[test]
fn a_mate_who_never_agreed_keeps_nothing_going() {
    let mut p = Play::new();
    p.open(one(A), B).unwrap();
    let new = PlayerId(19);
    p.world.owners.get_mut(&A).unwrap().push(new);
    p.leaves(A);
    p.wait(10);
    assert_eq!(p.forfeits().len(), 1);
}

#[test]
fn absence_goes_before_the_end_of_the_same_tick() {
    let mut p = Play::new();
    p.rob(one(A), B, 1);
    p.wait(35);
    p.leaves(A);
    p.wait(5);
    assert_eq!((p.won(), p.forfeits().len()), (vec![], 1));
}

#[test]
fn both_homes_drop_out() {
    let mut p = Play::new();
    p.take(one(A), B, 1).unwrap();
    p.leaves(A);
    p.leaves(B);
    p.drop_part(one(A)).unwrap();
    p.wait(50);
    assert!(p.is_quiet());
    assert_eq!((p.won(), p.forfeits()), (vec![], vec![(A, B, 0)]));
    assert_eq!(p.world.fitted[&B].len(), 3);
}

#[test]
fn a_dropped_part_goes_back_or_on() {
    let mut p = Play::new();
    p.take(one(A), B, 1).unwrap();
    let id = p.id(A);
    p.drop_part(one(A)).unwrap();
    assert_eq!(p.call(|r, _, _, w| r.pick_up(w, id, one(C), true)), Err(No::Nothing), "not to a friend");
    assert_eq!(p.call(|r, _, _, w| r.pick_up(w, id, two(A), false)), Err(No::TooTall));
    assert_eq!(p.call(|r, t, now, _| r.recover(t, now, id, C)), Err(No::Nothing));
    p.call(|r, _, _, w| r.pick_up(w, id, two(A), true)).unwrap();
    assert!(p.rules.is_bound(two(A)));
    p.drop_part(two(A)).unwrap();
    p.wait(11);
    assert_eq!(p.world.fitted[&B].len(), 2);
    p.wait(1);
    assert_eq!(p.world.fitted[&B].len(), 3);
    assert_eq!(p.take(one(A), B, 1), Err(No::Busy), "with that the raid is over");

    let mut p = Play::new();
    p.take(one(A), B, 1).unwrap();
    let id = p.id(A);
    assert_eq!(p.call(|r, t, now, _| r.recover(t, now, id, B)), Err(No::Nothing), "first it has to fall");
    p.drop_part(one(A)).unwrap();
    let settled = p.call(|r, t, now, _| r.recover(t, now, id, B)).unwrap();
    p.hear(settled);
    assert_eq!(p.world.fitted[&B].len(), 3);
}

#[test]
fn two_thieves_at_once_get_one_part() {
    let mut p = Play::new();
    p.act(one(A), B, Deed::Pull { machine: machine(B, 1) }).unwrap();
    p.act(one(C), B, Deed::Pull { machine: machine(B, 1) }).unwrap();
    p.act(one(C), B, Deed::Pull { machine: machine(B, 2) }).unwrap();
    p.take(one(A), B, 1).unwrap();
    assert_eq!(p.take(one(C), B, 1), Err(No::NotThis));
    assert_eq!(p.take(one(C), B, 2), Err(No::NotThis), "a home loses one part at most");
    p.escape(one(A)).unwrap();
    assert_eq!(p.take(one(C), B, 2), Err(No::NotThis), "also while it is not settled");
    p.wait(200);
    assert_eq!(p.won(), [(A, 21)]);
}

#[test]
fn a_restart_is_nobodys_departure() {
    let mut p = Play::new();
    p.rob(one(A), B, 1);
    p.wait(30);
    p.leaves(A);
    p.leaves(B);
    // The server dies over and over while it starts.
    for _ in 0..1000 {
        p.restart();
    }
    p.wait(19);
    assert_eq!(p.rules.backs(A).unwrap().1.grace, Grace::Unused {});
    p.comes_back(A);
    p.wait(10);
    assert_eq!(p.won(), []);
    p.wait(1);
    assert_eq!(p.won(), [(A, 21)]);
    assert_eq!(p.forfeits(), []);
}

#[test]
fn peace_comes_when_all_is_settled() {
    let mut p = Play::new();
    p.ask_peace(one(D)).unwrap();
    assert!(!p.rules.is_open(D), "at once if nothing is pending");
    assert_eq!(p.scratch(one(A), D, 10), Err(No::Protected));
    assert_eq!(p.scratch(two(D), A, 10), Err(No::NotOpen));

    p.rob(one(A), B, 1);
    p.ask_peace(two(A)).unwrap();
    assert!(p.rules.is_open(A));
    p.wait(1);
    assert_eq!(p.scratch(one(C), A, 10), Ok(10), "it still has to answer");
    p.wait(200);
    assert!(!p.rules.is_open(A));
    assert!(p.rules.has_agreed(A, one(A)) && !p.rules.has_agreed(A, two(A)));
    assert_eq!(p.won(), [(A, 21)]);
}

#[test]
fn a_new_owner_who_never_agreed_brings_peace() {
    let mut p = Play::new();
    p.open(one(A), B).unwrap();
    p.world.owners.get_mut(&A).unwrap().push(PlayerId(19));
    p.wait(1);
    assert!(p.rules.is_open(A), "nobody gets out of a raid that way");
    p.open(one(A), B).unwrap();
    p.wait(100);
    assert!(!p.rules.is_open(A));
    assert_eq!(p.rules.agree(&p.world, A, PlayerId(19)), Ok(true));
}

#[test]
fn a_home_handed_over_still_settles_its_raid() {
    let mut p = Play::new();
    p.rob(one(A), B, 1);
    p.world.owners.insert(A, vec![PlayerId(91)]);
    p.wait(30);
    assert!(p.is_quiet());
    assert_eq!((p.won(), p.forfeits().len()), (vec![], 1), "none of those who agreed is left");
    assert!(!p.rules.is_open(A) && !p.rules.has_agreed(A, one(A)));
    assert_eq!(p.ask_peace(one(A)), Err(No::Nothing));
    assert!(p.rules.standing(B).unwrap().respite > p.now);
}

#[test]
fn an_alert_pauses_raids() {
    let mut p = Play::new();
    p.world.pause = Some(p.terms.settles_within() - 1);
    assert_eq!(p.scratch(one(A), B, 10), Err(No::Pause));
    p.world.pause = Some(p.terms.settles_within());
    p.rob(one(A), B, 1);
    p.open(one(C), D).unwrap();
    p.world.pause = Some(1);
    assert_eq!(p.scratch(two(D), C, 10), Err(No::UnderAttack));
    assert_eq!(p.take(one(B), A, 1), Ok(0), "who raided late can still be answered");
    p.escape(one(B)).unwrap();
    p.restart();
    p.world.pause = Some(0);
    let settled = p.call(|r, t, now, w| Ok(r.call_off(t, now, w))).unwrap();
    p.hear(settled);
    assert!(p.is_quiet());
    assert_eq!(p.forfeits(), []);
    assert_eq!(p.won(), [(A, 21), (B, 11)], "answered for; what nobody answered goes back");
    assert_eq!([A, B, C, D].map(|t| p.world.fitted[&t].len()), [2, 2, 3, 3]);
    assert_eq!(p.scratch(one(D), B, 10), Err(No::Pause));
}

#[test]
fn a_save_that_cannot_be_is_refused() {
    let mut p = Play::new();
    p.rob(one(A), B, 1);
    let id = p.id(A);
    let broken: [fn(&mut Incident); 4] = [
        |i| i.on = i.of,
        |i| i.phase = Phase::Out {},
        |i| i.phase = Phase::Answer { until: u64::MAX },
        |i| i.prize.as_mut().unwrap().place = Place::Carried { by: one(A) },
    ];
    for harm in broken {
        let mut rules = p.rules.clone();
        harm(rules.running.get_mut(&id).unwrap());
        assert!(rules.check(p.now).is_err());
    }
    let broken: [fn(&mut Incidents); 5] = [
        |r| r.last = 0,
        |r| r.last = u64::MAX,
        |r| r.waking = u64::MAX,
        |r| r.homes.get_mut(&B).unwrap().harms.values_mut().for_each(|h| h.breach = u32::MAX),
        |r| {
            // A second part of the same home.
            let second = Incident { of: C, prize: None, ..r.running[&IncidentId(1)].clone() };
            let harm = Harm { of: C, ..r.homes[&B].harms[&IncidentId(1)].clone() };
            let prize = Prize { machine: machine(B, 2), part: part(B, 2), place: Place::Kept {} };
            r.last = 2;
            r.running.insert(IncidentId(2), Incident { prize: Some(prize), ..second });
            r.homes.get_mut(&B).unwrap().harms.insert(IncidentId(2), harm);
        },
    ];
    for harm in broken {
        let mut rules = p.rules.clone();
        harm(&mut rules);
        assert!(rules.check(p.now).is_err());
    }
}

/// Where each part is, followed only from what the rules tell the world.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Spot {
    In(EntityId),
    Hands(PlayerId),
    Ground,
    Kept,
    Bag(TeamId),
    Gone,
}

/// Follows every part, and how much each home suffered when.
struct Books {
    spots: BTreeMap<u64, Spot>,
    lost: BTreeMap<TeamId, Vec<u64>>,
    opened: BTreeMap<TeamId, Vec<(u64, u32)>>,
    read: usize,
}

impl Books {
    fn follow(&mut self, p: &Play) {
        let respite = p.terms.respite;
        for s in &p.told[self.read..] {
            let (part, from, to): (KeyPart, fn(Spot) -> bool, Spot) = match *s {
                Settled::Taken { part, by, machine, .. } => {
                    assert_eq!(self.spots[&part.number], Spot::In(machine));
                    (part, |s| matches!(s, Spot::In(_)), Spot::Hands(by))
                }
                Settled::Fell { part, by, .. } => {
                    assert!(matches!(self.spots[&part.number], Spot::Hands(h) if h == by));
                    (part, |_| true, Spot::Ground)
                }
                Settled::Kept { part, .. } => (part, |s| matches!(s, Spot::Hands(_)), Spot::Kept),
                Settled::Back { part, machine, .. } => {
                    (part, |s| matches!(s, Spot::Hands(_) | Spot::Ground | Spot::Kept), Spot::In(machine))
                }
                Settled::Won { part, team } => (part, |s| s == Spot::Kept, Spot::Bag(team)),
                Settled::Forfeit { part, .. } => (part, |s| matches!(s, Spot::In(_)), Spot::Gone),
                _ => continue,
            };
            let spot = self.spots.get_mut(&part.number).unwrap();
            assert!(from(*spot), "{s:?} but it was {spot:?}");
            *spot = to;
            if matches!(to, Spot::Bag(_) | Spot::Gone) {
                let lost = self.lost.entry(TeamId((part.number / 10) as _)).or_default();
                assert!(lost.last().is_none_or(|at| p.now >= at + respite), "two parts lost within the respite");
                lost.push(p.now);
            }
        }
        self.read = p.told.len();
        // And what the rules think is the same.
        for (_, i) in p.rules.running() {
            let Some(prize) = i.prize else { continue };
            let spot = match prize.place {
                Place::Carried { by } => Spot::Hands(by),
                Place::Lies { .. } => Spot::Ground,
                Place::Kept {} => Spot::Kept,
            };
            assert_eq!(self.spots[&prize.part.number], spot);
        }
        let loose = self.spots.values().filter(|s| matches!(s, Spot::Hands(_) | Spot::Ground | Spot::Kept)).count();
        assert_eq!(loose, p.rules.running().filter(|(_, i)| i.prize.is_some()).count());
    }

    fn opens(&mut self, p: &Play, home: TeamId, harm: u32) {
        let opened = self.opened.entry(home).or_default();
        opened.push((p.now, harm));
        let lately: u32 = opened.iter().filter(|(at, _)| p.now < at + p.terms.respite).map(|(_, h)| h).sum();
        assert!(lately <= p.terms.breach + WHOLE, "walls gave way for {lately} within the respite");
    }
}

/// Four homes do what they like, in any order, with people dropping out and the server stopping.
#[test]
fn whatever_happens_every_part_is_in_one_place() {
    let (mut won, mut forfeits, mut returned, mut answered) = (0, 0, 0, 0);
    for seed in 0..60 {
        let mut rng = Rng::new(seed, "incidents");
        let mut p = Play::new();
        let mut books = Books {
            spots: HOMES
                .iter()
                .flat_map(|t| [1, 2, 3].map(|n| (part(*t, n).number, Spot::In(machine(*t, n)))))
                .collect(),
            lost: BTreeMap::new(),
            opened: BTreeMap::new(),
            read: 0,
        };
        for _ in 0..1500 {
            let team = HOMES[rng.below(4) as usize];
            let on = HOMES[rng.below(4) as usize];
            let by = if rng.below(2) == 0 { one(team) } else { two(team) };
            match rng.below(40) {
                0..=3 => {
                    let harm = 1 + rng.below(900) as u32;
                    let opens = rng.below(3) == 0;
                    if p.act(by, on, Deed::Breach { harm, opens }).is_ok() && opens {
                        books.opens(&p, on, harm);
                    }
                }
                4 => drop(p.act(by, on, Deed::Stop { harm: 1 + rng.below(700) as u32 })),
                5 => drop(p.act(by, on, Deed::Pull { machine: machine(on, 1 + rng.below(3) as u32) })),
                6..=9 => drop(p.take(by, on, 1 + rng.below(3) as u32)),
                10..=12 => drop(p.escape(by)),
                13 => drop(p.drop_part(by)),
                14 | 15 => {
                    let id = IncidentId(1 + rng.below(p.rules.last + 1));
                    let _ = p.call(|r, _, _, w| r.pick_up(w, id, by, true));
                }
                16 => {
                    let id = IncidentId(1 + rng.below(p.rules.last + 1));
                    if let Ok(settled) = p.call(|r, t, now, _| r.recover(t, now, id, team)) {
                        p.hear(settled);
                    }
                }
                17 if rng.below(4) == 0 => drop(p.give_up(team)),
                18 if rng.below(4) == 0 => drop(p.ask_peace(by)),
                19..=21 => drop(p.call(|r, _, _, w| r.agree(w, team, by))),
                22 if rng.below(3) == 0 => drop(p.world.away.insert(by)),
                23 | 24 => drop(p.world.away.remove(&by)),
                25 if rng.below(20) == 0 => p.restart(),
                26 if rng.below(30) == 0 => {
                    let settled = p.call(|r, t, now, w| Ok(r.call_off(t, now, w))).unwrap();
                    p.hear(settled);
                    assert!(p.is_quiet());
                }
                28 if rng.below(5) == 0 => {
                    let pair = (team.min(on), team.max(on));
                    if !p.world.friends.remove(&pair) {
                        p.world.friends.insert(pair);
                    }
                }
                27 => {
                    let ticks = rng.below(60);
                    for _ in 0..ticks {
                        p.wait(1);
                        books.follow(&p);
                    }
                }
                _ => p.wait(1),
            }
            books.follow(&p);
            answered += usize::from(p.rules.running().any(|(_, i)| i.answered));
        }
        p.wait(p.terms.back + 2 * p.terms.settles_within());
        books.follow(&p);
        assert!(p.is_quiet(), "everything ends by itself");
        won += p.won().len();
        forfeits += p.forfeits().len();
        returned += p.told.iter().filter(|s| matches!(s, Settled::Back { .. })).count();
    }
    // Else this test would show nothing.
    assert!(won > 30 && forfeits > 30 && returned > 30 && answered > 30, "{won} {forfeits} {returned} {answered}");
}
