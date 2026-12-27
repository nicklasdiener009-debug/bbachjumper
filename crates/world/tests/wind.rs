//! Springs, docs/plan/GEAR.md: winding and running down, the gauntlet, the greaves and the crossbow, with two players.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, STEPS_PER_TICK};
use ff_combat::{BRACE, OPEN, POWER};
use ff_content::Content;
use ff_world::World;

const SOUTH: u16 = 32_768;
/// Steps for one turn by hand with the content of these tests.
const TURN_STEPS: u32 = 54;

fn content() -> Content {
    let mut c = easy_content(true);
    skilled(&mut c);
    c.balance.insert("fight_weapons_are_made".into(), 1);
    c.balance.insert("spring_keep_s".into(), 20);
    c
}

/// Two of different teams; `b` stands so far north of `a`.
struct Two {
    w: World,
    a: PlayerId,
    b: PlayerId,
    events: Vec<Event>,
}

impl Two {
    fn new(c: Content, apart: i32) -> Self {
        let mut w = world(c);
        w.apply(&started(1)).unwrap();
        let a = w.apply(&join("Ada", 0)).unwrap().unwrap();
        let b = w.apply(&join("Bo", 1)).unwrap().unwrap();
        let mut two = Self { w, a, b, events: vec![] };
        let at = two.pos(a);
        two.walk(b, at.x, at.z + apart);
        two.w.take_events();
        two
    }
    fn pos(&self, player: PlayerId) -> Pos {
        self.w.players().get(player).unwrap().pos
    }
    fn walk(&mut self, player: PlayerId, x: i32, z: i32) {
        for _ in 0..60 * 600 {
            let (dx, dz) = (x - self.pos(player).x, z - self.pos(player).z);
            let most = dx.abs().max(dz.abs());
            if most < 100 {
                self.w.apply(&Command::Player { player, command: stand() }).unwrap();
                self.w.advance();
                return;
            }
            let part = |d: i32| Axis::new((i64::from(d) * 127 / i64::from(most)) as i8);
            let command =
                PlayerCommand::Move { right: part(dx), forward: part(dz), turn: 0, jump: false, sprint: most > 500 };
            self.w.apply(&Command::Player { player, command }).unwrap();
            self.w.advance();
        }
        panic!("stuck at {:?}", self.pos(player));
    }
    /// Skills are learned at home.
    fn learn(&mut self, who: PlayerId, skills: &[&str]) {
        let (at, team) = (self.pos(who), self.w.players().get(who).unwrap().team);
        let home = self.w.map().start(team);
        self.walk(who, home.x, home.z);
        learns(&mut self.w, who, skills);
        self.walk(who, at.x, at.z);
    }
    fn act(&mut self, player: PlayerId, command: PlayerCommand) -> Result<(), Refusal> {
        act(&mut self.w, &Command::Player { player, command }).map(|_| ())
    }
    fn run(&mut self, steps: u32) {
        for _ in 0..steps {
            self.w.advance();
            self.events.extend(self.w.take_events());
        }
    }
    /// Makes one of these goods by hand and puts it on. Gives its tag.
    fn make(&mut self, who: PlayerId, good: &str, fine_weapon: bool) -> u16 {
        let item = self.w.content().find_item(good).unwrap();
        let goods: &[&str] = if fine_weapon { &["oak_log", "plank", "steel_bar"] } else { &[good] };
        for id in goods {
            let recipe = self.w.content().find_recipe(&format!("~{id}")).unwrap();
            self.act(who, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
            self.run(STEPS_PER_TICK as u32);
        }
        let base = u32::from(fine_weapon);
        let make = CraftAct::Make { item, base, parts: vec![], work: [85, 128, 128, 128, 128, 128] };
        self.act(who, PlayerCommand::Gear { act: GearAct::Craft { act: make } }).unwrap();
        self.w.pieces(who).iter().find(|p| p.item == item).unwrap().works.tag
    }
    fn gear(&mut self, who: PlayerId, act: WindAct) -> Result<(), Refusal> {
        self.act(who, PlayerCommand::Gear { act: GearAct::Wind { act } })
    }
    fn turns(&self, who: PlayerId, tag: u16) -> u16 {
        self.w.pieces(who).iter().find(|p| p.works.tag == tag).unwrap().works.charge
    }
    /// Winds until it is full.
    fn wind(&mut self, who: PlayerId, tag: u16, turns: u16) {
        self.gear(who, WindAct::Begin { piece: tag }).unwrap();
        self.run(u32::from(turns) * TURN_STEPS + 1);
        assert_eq!(self.turns(who, tag), turns);
    }
    fn saved_and_back(&mut self) {
        let again = loaded(&self.w, &self.w.sections()).unwrap();
        assert!(again.sections() == self.w.sections());
        self.w = again;
    }
    fn wish(&mut self, who: PlayerId, turn: u16, hand: (i32, i32), buttons: u8, steps: u32) {
        for _ in 0..steps {
            let command = PlayerCommand::Fight {
                seen: self.w.step() + 1,
                yaw: hand.0,
                pitch: hand.1,
                turn,
                reach: 0,
                buttons,
                right: Axis::new(0),
                forward: Axis::new(0),
            };
            self.act(who, command).unwrap();
            self.run(1);
        }
    }
    fn life(&self, who: PlayerId) -> i64 {
        self.w.fights().hurt(who).map_or(100_000, |h| h.life)
    }
}

fn signs(events: &[Event], who: PlayerId) -> Vec<WindSign> {
    let of = |e: &Event| match e {
        Event::Gear { by, sign: GearSign::Wind { sign }, .. } if *by == who => Some(sign.clone()),
        _ => None,
    };
    events.iter().filter_map(of).collect()
}

/// Both wind by hand, turn by turn, and what is wound runs down again. A save in the middle goes on alike.
#[test]
fn a_spring_is_wound_by_hand_and_runs_down() {
    let mut t = Two::new(content(), 3000);
    let (a, b) = (t.a, t.b);
    let mine = t.make(a, "spring_gauntlet", false);
    let theirs = t.make(b, "sprint_greaves", false);
    assert_eq!(t.gear(a, WindAct::Begin { piece: 99 }), Err(Refusal::NoSuchThing {}));
    t.events.clear();
    t.gear(a, WindAct::Begin { piece: mine }).unwrap();
    t.gear(b, WindAct::Begin { piece: theirs }).unwrap();
    t.run(2 * TURN_STEPS + 1);
    assert_eq!((t.turns(a, mine), t.turns(b, theirs)), (2, 2));
    t.saved_and_back();
    t.run(4 * TURN_STEPS);
    assert_eq!((t.turns(a, mine), t.turns(b, theirs)), (5, 6));
    assert_eq!(signs(&t.events, a), [WindSign::Full { piece: mine }]);
    assert_eq!(signs(&t.events, b), [WindSign::Full { piece: theirs }]);
    assert_eq!(t.gear(a, WindAct::Begin { piece: mine }), Err(Refusal::Invalid {}), "full is full");
    t.saved_and_back();
    t.events.clear();
    // 20 seconds a turn
    t.run(20 * 60);
    assert_eq!((t.turns(a, mine), t.turns(b, theirs)), (4, 5));
    t.run(5 * 20 * 60);
    assert_eq!((t.turns(a, mine), t.turns(b, theirs)), (0, 0));
    assert_eq!(signs(&t.events, a), [WindSign::Empty { piece: mine }]);
}

#[test]
fn running_stopping_and_blows_break_off_winding() {
    let mut c = content();
    c.balance.insert("fight_wounds_at_home".into(), 1);
    let mut t = Two::new(c, 1100);
    let (a, b) = (t.a, t.b);
    let tag = t.make(b, "spring_gauntlet", false);
    let winds = |t: &Two| t.w.fights().kit(b).is_some_and(|k| k.winds.is_some());
    t.gear(b, WindAct::Begin { piece: tag }).unwrap();
    t.gear(b, WindAct::Stop {}).unwrap();
    assert!(!winds(&t));
    t.gear(b, WindAct::Begin { piece: tag }).unwrap();
    let run =
        PlayerCommand::Move { right: Axis::new(127), forward: Axis::default(), turn: 0, jump: false, sprint: true };
    t.act(b, run).unwrap();
    t.run(1);
    assert!(!winds(&t));
    assert_eq!(t.gear(b, WindAct::Begin { piece: tag }), Err(Refusal::Busy {}));
    t.act(b, stand()).unwrap();
    let at = t.pos(a);
    t.walk(b, at.x, at.z + 1100);
    // a blow of the other one
    t.make(a, "fine_longsword", true);
    t.act(a, PlayerCommand::Draw {}).unwrap();
    t.gear(b, WindAct::Begin { piece: tag }).unwrap();
    let life = t.life(b);
    t.wish(a, 0, (-70_000, 30_000), POWER, 20);
    t.wish(a, 0, (-70_000, 30_000), 0, 90);
    assert!(t.life(b) < life, "{:?}", t.events);
    assert!(!winds(&t) && t.turns(b, tag) < 5);
}

/// The punch goes through a guard. Who is out of reach is not met, and the turns are gone either way.
#[test]
fn a_gauntlet_breaks_a_guard() {
    let mut c = content();
    c.balance.insert("fight_wounds_at_home".into(), 1);
    let mut t = Two::new(c, 1100);
    let (a, b) = (t.a, t.b);
    let tag = t.make(a, "spring_gauntlet", false);
    assert_eq!(t.gear(a, WindAct::Loose { piece: tag }), Err(Refusal::NotPossibleHere {}), "nothing wound");
    t.wind(a, tag, 5);
    t.act(b, PlayerCommand::Draw {}).unwrap();
    t.wish(b, SOUTH, (0, 30_000), BRACE, 90);
    let life = t.life(b);
    t.events.clear();
    t.gear(a, WindAct::Loose { piece: tag }).unwrap();
    assert!(life - t.life(b) >= 20_000, "five turns: {}", life - t.life(b));
    assert_eq!(t.w.fights().fighter(b).unwrap().phase, OPEN);
    assert_eq!(t.turns(a, tag), 0);
    t.run(1);
    assert!(signs(&t.events, a).contains(&WindSign::Loosed { place: 4 }));

    // its counter: stay out of reach
    let mut t = Two::new(content(), 6000);
    let (a, b) = (t.a, t.b);
    let tag = t.make(a, "spring_gauntlet", false);
    t.wind(a, tag, 5);
    t.gear(a, WindAct::Loose { piece: tag }).unwrap();
    assert_eq!((t.life(b), t.turns(a, tag)), (100_000, 0));
}

/// Wound greaves walk faster for their wearer only, and loosed they leap.
#[test]
fn greaves_run_while_wound_and_leap() {
    let mut t = Two::new(content(), 3000);
    let (a, b) = (t.a, t.b);
    let tag = t.make(a, "sprint_greaves", false);
    let far = |t: &mut Two, who: PlayerId| {
        let from = t.pos(who);
        let go = |forward| PlayerCommand::Move {
            right: Axis::default(),
            forward: Axis::new(forward),
            turn: SOUTH,
            jump: false,
            sprint: true,
        };
        t.act(who, go(127)).unwrap();
        t.run(60);
        t.act(who, stand()).unwrap();
        (from.z - t.pos(who).z).abs()
    };
    let (slow, other) = (far(&mut t, a), far(&mut t, b));
    t.wind(a, tag, 6);
    let fast = far(&mut t, a);
    assert!(fast > slow * 6 / 5 && far(&mut t, b) == other, "{fast} {slow}");
    let ground = t.pos(a).y;
    t.gear(a, WindAct::Loose { piece: tag }).unwrap();
    t.run(20);
    assert!(t.pos(a).y > ground + 1200, "{} {ground}", t.pos(a).y);
    t.saved_and_back();
    t.run(120);
    let after = far(&mut t, a);
    assert!((after - slow).abs() < 100, "unwound as before: {after} {slow}");
}

/// Each bolt takes a turn and needs no draw and no arrows. Run down it shoots nothing.
#[test]
fn a_wound_crossbow_shoots_without_a_draw() {
    let mut c = content();
    c.balance.insert("fight_wounds_at_home".into(), 1);
    let mut t = Two::new(c, 5000);
    let (a, b) = (t.a, t.b);
    let tag = t.make(a, "repeating_crossbow", true);
    t.wind(a, tag, 8);
    t.act(a, PlayerCommand::Draw {}).unwrap();
    t.run(60);
    t.events.clear();
    let loosed = |events: &[Event]| events.iter().filter(|e| matches!(e, Event::Loosed { .. })).count();
    let shoot = |t: &mut Two| {
        t.wish(a, 0, (0, 0), POWER, 10);
        t.wish(a, 0, (0, 0), 0, 60);
    };
    shoot(&mut t);
    assert_eq!((loosed(&t.events), t.turns(a, tag)), (1, 7), "{:?}", t.events);
    let struck = |e: &Event| matches!(e, Event::Struck { by, who, .. } if (*by, *who) == (a, b));
    assert!(t.events.iter().any(struck), "{:?}", t.events);
    (0..7).for_each(|_| shoot(&mut t));
    assert_eq!((loosed(&t.events), t.turns(a, tag)), (8, 0));
    t.saved_and_back();
    shoot(&mut t);
    assert_eq!(loosed(&t.events), 8, "unwound it is a club");
}

#[test]
fn parries_wind_and_past_the_stop_may_snap() {
    let mut c = content();
    c.balance.insert("fight_wounds_at_home".into(), 1);
    c.balance.insert("overwind_snap_pct".into(), 0);
    let mut t = Two::new(c.clone(), 5000);
    let (a, b) = (t.a, t.b);
    t.learn(b, &["quick_ratchet", "past_the_stop"]);
    let tag = t.make(b, "spring_gauntlet", false);
    let other = t.make(a, "spring_gauntlet", false);
    // seven turns for the one who has learned it
    t.wind(b, tag, 7);
    t.wind(a, other, 5);
    t.gear(a, WindAct::Begin { piece: other }).unwrap_err();

    c.balance.insert("overwind_snap_pct".into(), 100);
    let mut t = Two::new(c, 5000);
    let (a, b) = (t.a, t.b);
    t.learn(b, &["quick_ratchet", "past_the_stop"]);
    t.make(a, "fine_longsword", true);
    t.make(b, "fine_longsword", true);
    let tag = t.make(b, "spring_gauntlet", false);
    let worn = |t: &Two| t.w.pieces(b).iter().find(|p| p.works.tag == tag).unwrap().left;
    let left = worn(&t);
    t.gear(b, WindAct::Begin { piece: tag }).unwrap();
    t.run(6 * TURN_STEPS + 1);
    assert_eq!((t.turns(b, tag), worn(&t)), (0, left - 5));
    // a parry winds a turn
    let at = t.pos(a);
    t.walk(b, at.x, at.z + 1100);
    t.act(b, PlayerCommand::Draw {}).unwrap();
    t.act(a, PlayerCommand::Draw {}).unwrap();
    t.run(60);
    let ready = t.w.sections();
    let mut wound = 0;
    // the blade is beaten away at another moment each time, until it is the right one
    for when in (22..100).step_by(3) {
        t.w = loaded(&t.w, &ready).unwrap();
        for n in 0..110 {
            let strikes = if n < 20 { POWER } else { 0 };
            let command = |turn, hand: (i32, i32), buttons, step| PlayerCommand::Fight {
                seen: step,
                yaw: hand.0,
                pitch: hand.1,
                turn,
                reach: 0,
                buttons,
                right: Axis::new(0),
                forward: Axis::new(0),
            };
            let step = t.w.step() + 1;
            t.act(a, command(0, (-70_000, 30_000), strikes, step)).unwrap();
            let parry = if n >= when && n < when + 3 { BRACE | POWER } else { BRACE };
            t.act(b, command(SOUTH, (70_000, 30_000), parry, step)).unwrap();
            t.run(1);
        }
        wound = t.turns(b, tag);
        if wound > 0 {
            break;
        }
    }
    assert!(
        wound > 0,
        "no parry wound the spring: {:?}",
        t.events.iter().filter(|e| matches!(e, Event::Blocked { .. })).count()
    );
}

#[test]
fn turns_from_another_world_are_no_more_than_a_spring_holds() {
    let mut t = Two::new(content(), 2000);
    let a = t.a;
    let tag = t.make(a, "spring_gauntlet", false);
    let server = |w: &mut World, command| act(w, &Command::Server { command }).unwrap();
    server(&mut t.w, ServerCommand::Depart { player: a, home: 1, host: 2 });
    let away = t.w.trips().unwrap().away(a).unwrap();
    let (trip, goods) = (away.trip, away.goods.clone());
    let mut pieces = t.w.taken_pieces(trip).to_vec();
    pieces.iter_mut().for_each(|p| p.works.charge = 500);
    server(&mut t.w, ServerCommand::CarryPieces { trip, pieces });
    server(&mut t.w, ServerCommand::TripEnded { trip, goods });
    assert_eq!(t.turns(a, tag), 20);
}
