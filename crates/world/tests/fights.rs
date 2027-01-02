//! Swords in the world: who can strike whom, what it costs, and that it is all saved.

mod common;

use common::*;
use ff_api::*;
use ff_api::{CraftAct, GearAct};
use ff_base::Pos;
use ff_combat::{side_of, BOW, BRACE, DODGE, GALE, OPEN, POWER, RECOVER, SHIELD, SWING};
use ff_world::World;
use std::collections::BTreeSet;

/// Two people of different teams who face each other, `a` to the south of `b`.
use ff_content::Content;

struct Duel {
    w: World,
    a: PlayerId,
    b: PlayerId,
    events: Vec<Event>,
}

const SOUTH: u16 = 32_768;
const LEFT: (i32, i32) = (-70_000, 30_000);

fn wish(w: &World, turn: u16, hand: (i32, i32), buttons: u8, forward: i8) -> PlayerCommand {
    PlayerCommand::Fight {
        seen: w.step() + 1,
        yaw: hand.0,
        pitch: hand.1,
        turn,
        reach: 0,
        buttons,
        right: Axis::new(0),
        forward: Axis::new(forward),
    }
}

fn pos(w: &World, player: PlayerId) -> Pos {
    w.players().get(player).unwrap().pos
}

/// Walks somebody there, to within a few centimetres.
fn walk(w: &mut World, player: PlayerId, x: i32, z: i32) {
    for _ in 0..60 * 600 {
        let (dx, dz) = (x - pos(w, player).x, z - pos(w, player).z);
        let most = dx.abs().max(dz.abs());
        if most < 100 {
            w.apply(&Command::Player { player, command: stand() }).unwrap();
            w.advance();
            return;
        }
        let part = |d: i32| Axis::new((i64::from(d) * 127 / i64::from(most)) as i8);
        let command =
            PlayerCommand::Move { right: part(dx), forward: part(dz), turn: 0, jump: false, sprint: most > 500 };
        w.apply(&Command::Player { player, command }).unwrap();
        w.advance();
    }
    panic!("stuck at {:?}", pos(w, player));
}

impl Duel {
    fn new(wounds: bool) -> Self {
        let mut c = easy_content(true);
        c.balance.insert("fight_wounds_at_home".into(), wounds.into());
        // here life goes only by blows; `wounds.rs` in `src` is about what bleeds
        c.balance.insert("wound_bleeds_from_pct".into(), 0);
        c.balance.insert("wound_heavy_from_pct".into(), 0);
        Self::with(c)
    }
    fn with(c: Content) -> Self {
        let mut w = world(c);
        w.apply(&started(1)).unwrap();
        let a = w.apply(&join("Ada", 0)).unwrap().unwrap();
        let b = w.apply(&join("Bo", 1)).unwrap().unwrap();
        let at = pos(&w, a);
        walk(&mut w, b, at.x, at.z + 1100);
        w.take_events();
        Self { w, a, b, events: vec![] }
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
    /// `a` strikes once from its left, while `b` does what is said.
    fn strike(&mut self, b: Option<((i32, i32), u8)>) -> Vec<Event> {
        self.events.clear();
        for n in 0..110 {
            let buttons = if n < 20 { POWER } else { 0 };
            let command = wish(&self.w, 0, LEFT, buttons, 0);
            self.act(self.a, command).unwrap();
            if let Some((hand, buttons)) = b {
                let command = wish(&self.w, SOUTH, hand, buttons, 0);
                self.act(self.b, command).unwrap();
            }
            self.run(1);
        }
        std::mem::take(&mut self.events)
    }
    fn life(&self, player: PlayerId) -> i64 {
        self.w.fights().hurt(player).map_or(100_000, |h| h.life)
    }
    /// Back to where a strike reaches, whatever the last one has pushed.
    fn near(&mut self) {
        let at = pos(&self.w, self.a);
        if !self.w.fights().is_armed(self.b) {
            walk(&mut self.w, self.b, at.x, at.z + 1100);
            self.w.take_events();
        }
    }
}

/// The hand goes to the right for a strike from the left of the one who guards.
#[test]
fn a_sword_strikes_and_a_guard_holds() {
    let mut d = Duel::new(true);
    assert_eq!(d.act(d.a, wish(&d.w, 0, LEFT, 0, 0)), Err(Refusal::NotPossibleHere {}));
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    assert_eq!(d.act(d.a, PlayerCommand::Draw {}), Err(Refusal::Busy {}));
    assert!(d.w.fights().is_armed(d.a) && !d.w.fights().is_armed(d.b) && d.w.fights().fighter(d.b).is_some());
    // without a sword nobody can guard
    let hit = d.strike(None);
    let struck: Vec<_> = hit.iter().filter(|e| matches!(e, Event::Struck { .. })).collect();
    let [Event::Struck { by, who, damage, .. }] = struck[..] else { panic!("{hit:?}") };
    assert_eq!((*by, *who, d.life(d.b)), (d.a, d.b, 100_000 - i64::from(*damage) * 10));
    assert!(*damage > 500);

    d.near();
    d.act(d.b, PlayerCommand::Draw {}).unwrap();
    let life = d.life(d.b);
    // the guard on the side from which the blade comes: left for one is right for the other
    let held = d.strike(Some(((70_000, 30_000), BRACE)));
    assert!(held.iter().any(|e| matches!(e, Event::Blocked { by, who, .. } if (*by, *who) == (d.a, d.b))), "{held:?}");
    assert!(d.life(d.b) >= life);
    let wrong = d.strike(Some(((-70_000, 30_000), BRACE)));
    assert!(wrong.iter().any(|e| matches!(e, Event::Struck { who, .. } if *who == d.b)), "{wrong:?}");
    assert!(d.life(d.b) < life);
    assert_eq!(side_of(70_000, 30_000), Some(90_000));
}

/// Hands that hold a sword do nothing else, and it isn't put away in the middle of a strike.
#[test]
fn hands_are_full() {
    let mut d = Duel::new(true);
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.run(60);
    let recipe = d.w.content().find_recipe("~plank").unwrap();
    d.act(d.b, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
    // `Move` moves nobody who holds a sword, `Fight` does
    let before = pos(&d.w, d.a);
    let north =
        PlayerCommand::Move { right: Axis::new(0), forward: Axis::new(-127), turn: 0, jump: true, sprint: true };
    d.act(d.a, north.clone()).unwrap();
    d.run(30);
    assert!(pos(&d.w, d.a).distance(before) < 100);
    d.act(d.a, wish(&d.w, 0, LEFT, 0, -127)).unwrap();
    d.run(60);
    let back = pos(&d.w, d.a);
    assert!(back.z < before.z - 1000 && back.x.abs_diff(before.x) < 100, "{before:?} {back:?}");
    d.act(d.a, wish(&d.w, 0, LEFT, POWER, 0)).unwrap();
    d.run(20);
    d.act(d.a, wish(&d.w, 0, LEFT, 0, 0)).unwrap();
    d.run(2);
    assert_eq!(d.w.fights().fighter(d.a).unwrap().phase, SWING);
    assert_eq!(d.act(d.a, PlayerCommand::Sheathe {}), Err(Refusal::Busy {}));
    // nor does a menu put it away in the middle of a strike
    assert_eq!(d.act(d.a, PlayerCommand::CraftByHand { recipe, times: 1 }), Err(Refusal::Busy {}));
    d.run(120);
    d.act(d.a, PlayerCommand::Sheathe {}).unwrap();
    assert_eq!(d.act(d.a, PlayerCommand::Sheathe {}), Err(Refusal::NotPossibleHere {}));
    d.act(
        d.a,
        PlayerCommand::Move { right: Axis::new(0), forward: Axis::new(127), turn: 0, jump: false, sprint: false },
    )
    .unwrap();
    d.run(60);
    assert!(pos(&d.w, d.a).z > back.z + 1000);
    assert!(d.w.fights().groups().is_empty(), "no sword, no fight");
}

/// What is done from a menu puts the weapon away by itself, unless it is refused for another reason.
#[test]
fn a_menu_puts_the_weapon_away() {
    let mut d = Duel::new(true);
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.run(60);
    let recipe = d.w.content().find_recipe("~plank").unwrap();
    // there is nothing to eat: refused, and the weapon stays out
    let item = d.w.content().find_item("plank").unwrap();
    assert!(d.act(d.a, PlayerCommand::Eat { item }).is_err());
    assert!(d.w.fights().is_armed(d.a));
    d.act(d.a, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
    assert!(!d.w.fights().is_armed(d.a));
    assert_eq!(d.w.players().crafting(d.a).count(), 1);
}

/// Struck down, somebody lies there, stands at the start of the team again, and nothing is lost. Rest heals.
#[test]
fn falling_getting_up_and_healing() {
    let mut d = Duel::new(true);
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    let mut blows = 0;
    let fell = loop {
        blows += 1;
        assert!(blows < 12);
        d.near();
        let events = d.strike(None);
        if events.contains(&Event::Fell { who: d.b, by: d.a }) {
            break events;
        }
    };
    assert!(blows > 3, "nobody dies from few blows: {blows}");
    assert!(d.w.fights().has_fallen(d.b), "{fell:?}");
    let there = pos(&d.w, d.b);
    assert_eq!(d.act(d.b, PlayerCommand::Draw {}), Err(Refusal::Busy {}));
    d.act(
        d.b,
        PlayerCommand::Move { right: Axis::new(127), forward: Axis::new(0), turn: 0, jump: false, sprint: true },
    )
    .unwrap();
    d.run(100);
    assert!(pos(&d.w, d.b).distance(there) < 1500, "who lies there doesn't walk");
    d.act(d.b, stand()).unwrap();
    d.run(8 * 60);
    assert!(d.events.contains(&Event::GotUp { who: d.b }) && !d.w.fights().has_fallen(d.b));
    let start = d.w.map().start(TeamId(1));
    assert!(pos(&d.w, d.b).distance(start) < 5000 && d.life(d.b) == 100_000);
    assert!(d.w.fights().fighter(d.b).is_none(), "far away from the sword");

    // the one who is hurt heals only once the sword is put away
    let mut d = Duel::new(true);
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.act(d.b, PlayerCommand::Draw {}).unwrap();
    d.strike(Some((LEFT, 0)));
    let life = d.life(d.b);
    assert!(life < 100_000);
    d.run(15 * 60);
    assert_eq!(d.life(d.b), life);
    d.act(d.b, PlayerCommand::Sheathe {}).unwrap();
    d.run(5 * 60);
    assert!(d.life(d.b) > life);
    d.run(60 * 60);
    assert!(d.w.fights().hurt(d.b).is_none());
}

/// At home blades only push, until raids say otherwise.
#[test]
fn nobody_is_wounded_at_home() {
    let mut d = Duel::new(false);
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.act(d.b, PlayerCommand::Draw {}).unwrap();
    d.run(60);
    let hit = d.strike(None);
    assert!(hit.iter().any(|e| matches!(e, Event::Struck { damage: 0, .. })), "{hit:?}");
    assert_eq!(d.life(d.b), 100_000);
    assert_eq!(real_content().balance["fight_wounds_at_home"], 0);
}

/// Whoever has no weapon in the hand and no raid on them has no part in a fight at home: a blade, an arrow and a spell
/// change nothing for them, neither where they are nor what they are making.
#[test]
fn a_bystander_is_neither_moved_nor_interrupted() {
    for weapon in [0, BOW, GALE] {
        let mut d = Duel::new(false);
        let (a, b) = (d.a, d.b);
        d.act(a, PlayerCommand::Equip { gear: [weapon, 0, 0, 0].into() }).unwrap();
        for goods in ["~arrow", "~casting_salt"] {
            craft(&mut d, a, goods);
        }
        d.run(60);
        let plank = d.w.content().find_recipe("~plank").unwrap();
        d.act(a, PlayerCommand::Draw {}).unwrap();
        d.run(60);
        d.act(b, PlayerCommand::CraftByHand { recipe: plank, times: 99 }).unwrap();
        let (at, had) = (pos(&d.w, b), held(&d, b, "plank"));
        d.events.clear();
        for n in 0..200 {
            // a strike from the left, a shot straight on, or a spell at the feet
            let hand = [LEFT, (0, 0), DOWN][[0, BOW, GALE].iter().position(|w| *w == weapon).unwrap()];
            let command = wish(&d.w, 0, hand, if n < 110 && (weapon != 0 || n < 20) { POWER } else { 0 }, 0);
            d.act(a, command).unwrap();
            d.run(1);
        }
        let told = |e: &Event| match e {
            Event::Struck { who, .. } | Event::Blocked { who, .. } => *who == b,
            Event::SpellBurst { met, .. } => *met > 0,
            _ => false,
        };
        assert!(!d.events.iter().any(told), "{weapon}: {:?}", d.events);
        let went = |e: &Event| matches!(e, Event::Loosed { .. } | Event::SpellBurst { .. });
        assert!(weapon == 0 || d.events.iter().any(went), "{weapon} did something: {:?}", d.events);
        assert_eq!(pos(&d.w, b), at);
        assert!(d.w.fights().hurt(b).is_none());
        assert!(held(&d, b, "plank") > had, "{weapon}: still at work");
        // the same with a weapon in the hand of both reaches them, and takes no life
        d.act(b, PlayerCommand::StopCrafting {}).unwrap();
        d.act(b, PlayerCommand::Draw {}).unwrap();
        d.run(150);
        d.events.clear();
        for n in 0..200 {
            let hand = [LEFT, (0, 0), DOWN][[0, BOW, GALE].iter().position(|w| *w == weapon).unwrap()];
            let command = wish(&d.w, 0, hand, if n < 110 && (weapon != 0 || n < 20) { POWER } else { 0 }, 0);
            d.act(a, command).unwrap();
            d.run(1);
        }
        let hit = |e: &Event| matches!(e, Event::Struck { who, damage: 0, .. } if *who == b);
        assert!(d.events.iter().any(hit), "{weapon}: {:?}", d.events);
        assert_eq!(d.life(b), 100_000);
    }
}

/// A run into somebody and a hold out in the world: both are joined, a save keeps that, and it ends by itself with both at
/// places where they can stand. At home it takes no life.
#[test]
fn two_are_joined_and_part_again() {
    use ff_combat::{FISTS, FREE, HOLD};
    for forward in [0, 127] {
        let mut d = Duel::new(false);
        let (a, b) = (d.a, d.b);
        d.act(a, PlayerCommand::Equip { gear: [FISTS, 0, 0, 0].into() }).unwrap();
        d.act(a, PlayerCommand::Draw {}).unwrap();
        d.act(b, PlayerCommand::Draw {}).unwrap();
        d.run(60);
        let phase = |d: &Duel, who| d.w.fights().fighter(who).unwrap().phase;
        let (mut steps, mut n) = (0, 0);
        while n < 1200 && (steps == 0 || phase(&d, b) != FREE) {
            let near = pos(&d.w, a).distance(pos(&d.w, b)) < if forward > 0 { 2400 } else { 800 };
            let go = if near && steps == 0 && n % 60 < 20 { POWER } else { 0 };
            let PlayerCommand::Fight { seen, yaw, pitch, turn, buttons, right, forward: on, .. } =
                wish(&d.w, 0, (0, 90_000), go, if near { forward } else { 127 })
            else {
                unreachable!()
            };
            d.act(a, PlayerCommand::Fight { seen, yaw, pitch, turn, reach: 1, buttons, right, forward: on }).unwrap();
            d.run(1);
            n += 1;
            assert_eq!(phase(&d, a) == HOLD, phase(&d, b) == HOLD);
            if phase(&d, a) == HOLD {
                steps += 1;
                if steps == 5 {
                    let again = loaded(&d.w, &d.w.sections()).unwrap();
                    assert_eq!(again.sections(), d.w.sections());
                }
            }
        }
        assert!(steps > 5, "{forward}: never joined");
        assert!(phase(&d, b) == FREE && d.life(b) == 100_000, "{forward}");
        let apart = pos(&d.w, a).distance(pos(&d.w, b));
        assert!(apart < 3000, "{forward}: {apart}");
        d.act(b, PlayerCommand::Sheathe {}).unwrap();
    }
}

/// Whoever loses the connection stands there with the sword until the fight lets them put it away, and can be struck.
#[test]
fn leaving_is_no_way_out() {
    let mut d = Duel::new(true);
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.act(d.b, PlayerCommand::Draw {}).unwrap();
    d.run(60);
    d.act(d.b, wish(&d.w, SOUTH, LEFT, POWER, 0)).unwrap();
    d.run(10);
    act(&mut d.w, &leave(d.b)).unwrap();
    let hit = d.strike(None);
    assert!(hit.iter().any(|e| matches!(e, Event::Struck { who, .. } if *who == d.b)), "{hit:?}");
    d.run(120);
    assert!(!d.w.fights().is_armed(d.b));
    let life = d.life(d.b);
    act(&mut d.w, &join("Bo", 1)).unwrap();
    assert_eq!(d.life(d.b), life);
}

/// Drawn swords far apart are fights of their own, near each other they are one, and somebody who only passes by comes
/// and goes. A save at any moment changes nothing.
#[test]
fn fights_meet_and_part_and_are_saved() {
    let mut d = Duel::new(true);
    let c = d.w.apply(&join("Cy", 0)).unwrap().unwrap();
    let e = d.w.apply(&join("Di", 1)).unwrap().unwrap();
    let at = pos(&d.w, d.a);
    walk(&mut d.w, c, at.x + 25_000, at.z);
    walk(&mut d.w, e, at.x + 25_000, at.z + 1100);
    for player in [d.a, c] {
        d.act(player, PlayerCommand::Draw {}).unwrap();
    }
    d.run(30);
    let groups = |w: &World| w.fights().groups().iter().map(|g| g.who.clone()).collect::<Vec<_>>();
    assert_eq!(groups(&d.w), [vec![d.a, d.b], vec![c, e]]);
    let mut copy = loaded(&d.w, &d.w.sections()).unwrap();
    let mut seen = BTreeSet::new();
    // the two with the swords walk towards each other and strike, past each other, and apart again
    for n in 0..60 * 40u32 {
        let there = n < 60 * 20;
        let (west, east) = if there { (16_384, 49_152) } else { (49_152, 16_384) };
        let buttons = if n % 60 < 15 { POWER } else { 0 };
        for (player, turn) in [(d.a, west), (c, east)] {
            let command = Command::Player { player, command: wish(&d.w, turn, LEFT, buttons, 127) };
            assert_eq!(d.w.apply(&command), copy.apply(&command));
        }
        d.w.advance();
        copy.advance();
        assert_eq!(d.w.take_events(), copy.take_events());
        if n % 97 == 0 {
            let sections = d.w.sections();
            assert!(sections == copy.sections(), "{n}");
            copy = loaded(&copy, &sections).unwrap();
        }
        seen.insert(groups(&d.w).iter().map(Vec::len).collect::<Vec<_>>());
    }
    assert!([vec![2, 2], vec![4]].iter().all(|s| seen.contains(s)) && seen.len() > 2, "{seen:?}");
}

/// A world that was saved before there were swords.
#[test]
fn old_worlds_have_no_fights() {
    let d = Duel::new(true);
    let mut sections = d.w.sections();
    let before = sections.len();
    sections.retain(|s| s.id != 10);
    assert_eq!(sections.len() + 1, before);
    let old = loaded(&d.w, &sections).unwrap();
    assert!(old.sections() == d.w.sections());
}

/// What a fight takes from the hands: drawing is not instant.
#[test]
fn drawing_takes_a_moment() {
    let mut d = Duel::new(true);
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    assert_eq!(d.w.fights().fighter(d.a).unwrap().phase, RECOVER);
}

impl Duel {
    /// Gets what a building or a horse costs.
    fn conjure(&mut self, player: PlayerId, cost: &ff_content::Amounts) {
        for (item, _) in cost {
            let c = self.w.content();
            let recipe = c.find_recipe(&format!("~{}", c.item(*item).unwrap().id)).unwrap();
            self.act(player, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
            self.run(10);
        }
    }
    fn strike_down(&mut self) {
        for _ in 0..12 {
            self.near();
            self.strike(None);
            if self.w.fights().has_fallen(self.b) {
                return;
            }
        }
        panic!("still stands");
    }
}

/// Pressed against a wall by somebody with a sword, taking the own one leaves a body where it is.
#[test]
fn drawing_at_a_wall_lifts_nobody() {
    let mut d = Duel::new(true);
    let c = d.w.content().clone();
    let BuildKind::Structure { id } = kind(&c, "bastion_wall") else { panic!() };
    d.conjure(d.b, &c.structure(id).unwrap().build_cost);
    let at = pos(&d.w, d.b);
    let wall = |dz: i32| {
        let at = Pos::new(at.x / 1000 * 1000, at.y, (at.z + dz) / 100 * 100);
        PlayerCommand::Place { kind: BuildKind::Structure { id }, pos: at, turn: QuarterTurn::new(0) }
    };
    assert!((600..4000).step_by(50).any(|dz| d.act(d.b, wall(dz)).is_ok()));
    let north = Axis::new(127);
    d.act(d.b, PlayerCommand::Move { right: Axis::new(0), forward: north, turn: 0, jump: false, sprint: false })
        .unwrap();
    d.run(120);
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    for _ in 0..180 {
        let command = wish(&d.w, 0, (0, 30_000), 0, 127);
        d.act(d.a, command).unwrap();
        d.run(1);
    }
    let before = pos(&d.w, d.b);
    assert!(before.distance(pos(&d.w, d.a)) < 800, "close together");
    d.act(d.b, PlayerCommand::Draw {}).unwrap();
    d.run(1);
    assert!(pos(&d.w, d.b).distance(before) < 200, "{before:?} {:?}", pos(&d.w, d.b));
}

/// Whoever got up again is a whole new fighter, at once and far from the old fight, and can hurt others.
#[test]
fn getting_up_leaves_nothing_behind() {
    for wait in 0..10 {
        let mut d = Duel::new(true);
        d.act(d.a, PlayerCommand::Draw {}).unwrap();
        d.run(wait);
        d.strike_down();
        while d.w.fights().has_fallen(d.b) {
            d.run(1);
        }
        assert!(d.w.fights().fighter(d.b).is_none());
        let start = pos(&d.w, d.b);
        d.act(d.b, PlayerCommand::Draw {}).unwrap();
        d.run(1);
        assert!(pos(&d.w, d.b).distance(start) < 200);
        d.act(d.a, PlayerCommand::Sheathe {}).unwrap();
        walk(&mut d.w, d.a, start.x, start.z - 1100);
        d.w.take_events();
        for n in 0..110 {
            let command = wish(&d.w, SOUTH, LEFT, if n < 20 { POWER } else { 0 }, 0);
            d.act(d.b, command).unwrap();
            d.run(1);
        }
        assert!(d.life(d.a) < 100_000, "{:?}", d.events);
    }
}

/// A fight that says it is somewhere else than its players is no save of ours.
#[test]
fn a_fight_lies_where_its_players_are() {
    use ff_base::{Reader, Wire};
    let mut d = Duel::new(true);
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.run(5);
    let forged = |x: i32| {
        let mut sections = d.w.sections();
        let bytes = &mut sections.iter_mut().find(|s| s.id == 10).unwrap().bytes;
        let head: (u64, u64, Pos) = Wire::get(&mut Reader::new(bytes)).unwrap();
        let rest = bytes.split_off(head.to_bytes().len());
        *bytes = (head.0, head.1, head.2.plus(Pos::new(x, 0, 0))).to_bytes();
        bytes.extend(rest);
        loaded(&d.w, &sections)
    };
    assert!(forged(0).is_ok() && forged(20_000).is_err() && forged(1_000_000_000).is_err());
}

/// A blow that has landed counts, also when the one who was struck gets on a horse before the striker's slow
/// connection has said so.
#[test]
fn a_horse_is_no_way_out() {
    let mut d = Duel::new(true);
    let c = d.w.content().clone();
    let horse = kind(&c, "riding_horse");
    let BuildKind::Vehicle { id } = horse else { panic!() };
    d.conjure(d.b, &c.transport(id).unwrap().build_cost);
    let at = pos(&d.w, d.b).plus(Pos::new(2500, 0, 1000));
    d.act(d.b, PlayerCommand::Place { kind: horse, pos: at, turn: QuarterTurn::new(0) }).unwrap();
    let entity = d.w.animals().all().last().unwrap().0;
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    let mut refused = 0;
    for n in 0..110 {
        let mut command = wish(&d.w, 0, LEFT, if n < 20 { POWER } else { 0 }, 0);
        if let PlayerCommand::Fight { seen, .. } = &mut command {
            *seen -= 12;
        }
        d.act(d.a, command).unwrap();
        if d.w.fights().groups()[0].fight.is_open(1) {
            assert_eq!(d.act(d.b, PlayerCommand::Mount { entity }), Err(Refusal::Busy {}));
            refused += 1;
        }
        d.run(1);
    }
    assert!(refused > 5 && d.life(d.b) < 100_000);
    d.act(d.b, PlayerCommand::Mount { entity }).unwrap();
    // nor for a change of armour: a rider is in no fight, and could get down next to the blade again
    d.run(20);
    assert_eq!(d.act(d.b, PlayerCommand::Equip { gear: [0, 3, 3, 3].into() }), Err(Refusal::NotPossibleHere {}));
}

/// Putting the sword away and taking it again gives no second step aside, and standing by without one says nothing
/// about the connection.
#[test]
fn drawing_again_gains_nothing() {
    let back = |again: bool| {
        let mut d = Duel::new(true);
        d.act(d.a, PlayerCommand::Draw {}).unwrap();
        d.run(60);
        let from = pos(&d.w, d.a);
        for _ in 0..60 {
            if again && d.act(d.a, PlayerCommand::Sheathe {}).is_ok() {
                d.act(d.a, PlayerCommand::Draw {}).unwrap();
            }
            let command = wish(&d.w, 0, LEFT, DODGE, -127);
            d.act(d.a, command).unwrap();
            d.run(1);
        }
        from.z - pos(&d.w, d.a).z
    };
    assert!(back(true) <= back(false));
    let delay = |wait: u32| {
        let mut d = Duel::new(true);
        d.act(d.a, PlayerCommand::Draw {}).unwrap();
        d.run(wait);
        d.act(d.b, PlayerCommand::Draw {}).unwrap();
        for _ in 0..120 {
            let mut command = wish(&d.w, SOUTH, LEFT, 0, 0);
            if let PlayerCommand::Fight { seen, .. } = &mut command {
                *seen -= 12;
            }
            d.act(d.b, command).unwrap();
            d.run(1);
        }
        d.w.fights().groups()[0].fight.delay(d.w.fights().rules(), 1)
    };
    assert_eq!((delay(0), delay(120)), (12, 12));
}

/// Whoever drops out while running with a raised sword stands still when they are back, however soon that is.
#[test]
fn nobody_comes_back_running() {
    let mut d = Duel::new(true);
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    let from = pos(&d.w, d.a);
    for _ in 0..30 {
        d.act(d.a, wish(&d.w, 0, LEFT, POWER, -127)).unwrap();
        d.run(1);
    }
    assert!(from.z - pos(&d.w, d.a).z > 200);
    d.w.apply(&Command::Server { command: ServerCommand::Leave { player: d.a } }).unwrap();
    d.w.apply(&join("Ada", 0)).unwrap();
    d.run(20);
    let stopped = pos(&d.w, d.a);
    d.run(60);
    assert_eq!(pos(&d.w, d.a), stopped);
}

/// `a` draws a bow to the end and lets go, straight at `b`, who does what is said.
fn shoot(d: &mut Duel, b: Option<((i32, i32), u8)>) -> Vec<Event> {
    d.events.clear();
    for n in 0..150 {
        let buttons = if (100..).contains(&n) { 0 } else { POWER };
        let command = wish(&d.w, 0, (0, 0), buttons, 0);
        d.act(d.a, command).unwrap();
        if let Some((hand, buttons)) = b {
            let command = wish(&d.w, SOUTH, hand, buttons, 0);
            d.act(d.b, command).unwrap();
        }
        d.run(1);
    }
    std::mem::take(&mut d.events)
}

#[test]
fn an_arrow_flies_and_a_shield_stops_it() {
    let mut d = Duel::new(true);
    let at = pos(&d.w, d.a);
    walk(&mut d.w, d.b, at.x, at.z + 6000);
    d.act(d.a, PlayerCommand::Equip { gear: [BOW, 0, 0, 0].into() }).unwrap();
    d.act(d.b, PlayerCommand::Equip { gear: [SHIELD, 0, 0, 0].into() }).unwrap();
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.run(150);
    // without an arrow in the bag nothing flies
    let none = shoot(&mut d, None);
    assert!(!none.iter().any(|e| matches!(e, Event::Loosed { .. })), "{none:?}");
    d.run(120);
    d.act(d.a, PlayerCommand::Sheathe {}).unwrap();
    d.run(60);
    let who = d.a;
    craft(&mut d, who, "~arrow");
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.run(150);
    let hit = shoot(&mut d, None);
    assert!(hit.iter().any(|e| matches!(e, Event::Loosed { by, .. } if *by == d.a)), "{hit:?}");
    assert!(hit.iter().any(|e| matches!(e, Event::Struck { by, who, .. } if (*by, *who) == (d.a, d.b))), "{hit:?}");
    let life = d.life(d.b);
    assert!(life < 100_000 && life > 50_000);

    // saved while it flies, and it goes on the same
    d.act(d.b, PlayerCommand::Draw {}).unwrap();
    for n in 0..102 {
        let buttons = if n < 100 { POWER } else { 0 };
        let command = wish(&d.w, 0, (0, 0), buttons, 0);
        d.act(d.a, command).unwrap();
        let command = wish(&d.w, SOUTH, (0, 30_000), BRACE, 0);
        d.act(d.b, command).unwrap();
        d.run(1);
    }
    assert!(!d.w.fights().arrows().is_empty());
    let again = World::from_sections(d.w.content().clone(), d.w.map().clone(), &d.w.sections()).unwrap();
    assert_eq!(again.fights().arrows(), d.w.fights().arrows());
    d.events.clear();
    d.run(30);
    assert!(d.events.iter().any(|e| matches!(e, Event::Blocked { who, .. } if *who == d.b)), "{:?}", d.events);
    assert!(d.w.fights().arrows().is_empty());
    assert!(d.life(d.b) >= life);
}

/// `a` holds a staff against `b`, who stands so far north, and both have it drawn.
fn sorcery(stave: u8, salt: u32, north: i32) -> Duel {
    sorcery_in(Duel::new(true), stave, salt, north)
}
fn sorcery_in(mut d: Duel, stave: u8, salt: u32, north: i32) -> Duel {
    let at = pos(&d.w, d.a);
    walk(&mut d.w, d.b, at.x, at.z + north);
    d.act(d.a, PlayerCommand::Equip { gear: [stave, 0, 0, 0].into() }).unwrap();
    if salt > 0 {
        let c = d.w.content();
        let recipe = c.find_recipe("~casting_salt").unwrap();
        d.act(d.a, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
        d.run(60);
    }
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.act(d.b, PlayerCommand::Draw {}).unwrap();
    d.run(150);
    d.events.clear();
    d
}

/// Looks at the ground by `b`'s feet.
const DOWN: (i32, i32) = (0, -14_000);

/// `a` holds strike for `held` steps and lets go.
fn call(d: &mut Duel, held: u32, steps: u32) {
    for n in 0..steps {
        let buttons = if n < held { POWER } else { 0 };
        let command = wish(&d.w, 0, DOWN, buttons, 0);
        d.act(d.a, command).unwrap();
        d.run(1);
    }
}

fn salt_of(d: &Duel) -> u32 {
    let item = d.w.content().find_item("casting_salt").unwrap();
    d.w.players().get(d.a).unwrap().bag.count(item)
}

#[test]
fn a_spell_warns_then_bursts_and_uses_salt() {
    let mut d = sorcery(GALE + 2, 2, 6000);
    let before = salt_of(&d);
    call(&mut d, 100, 110);
    let aimed = d.events.iter().find_map(|e| match *e {
        Event::SpellAimed { by, pos, spell: 2, steps } if by == d.a => Some((pos, steps)),
        _ => None,
    });
    let (mark, warns) = aimed.unwrap_or_else(|| panic!("{:?}", d.events));
    assert!(mark.distance(pos(&d.w, d.b)) < 1500, "{mark:?} {:?}", pos(&d.w, d.b));
    assert!(d.events.iter().any(|e| matches!(e, Event::Chanting { by, .. } if *by == d.a)));
    assert_eq!(salt_of(&d), before - 2);
    assert_eq!(d.w.imbalance(), []);
    // nothing happens before the mark has warned, and it is saved while it lies
    assert_eq!(d.life(d.b), 100_000);
    assert!(!d.w.fights().spells().is_empty() && warns >= 30);
    let again = World::from_sections(d.w.content().clone(), d.w.map().clone(), &d.w.sections()).unwrap();
    assert_eq!(again.fights().spells(), d.w.fights().spells());
    d.run(u32::from(warns));
    assert!(d.events.iter().any(|e| matches!(e, Event::SpellBurst { met: 1, .. })), "{:?}", d.events);
    let life = d.life(d.b);
    assert!(life < 100_000 && life > 55_000, "{life}");
    assert!(d.w.fights().spells().is_empty());
}

#[test]
fn a_blow_breaks_the_call_and_without_salt_nothing_comes() {
    // no salt: the call is lost when let go
    let mut d = sorcery(GALE + 1, 0, 6000);
    call(&mut d, 90, 100);
    assert!(d.events.iter().any(|e| matches!(e, Event::SpellBroken { .. })), "{:?}", d.events);
    assert!(!d.events.iter().any(|e| matches!(e, Event::SpellAimed { .. })));

    // struck while calling: lost, and the salt is kept
    let mut d = sorcery(GALE, 1, 1100);
    let before = salt_of(&d);
    d.events.clear();
    for n in 0..100 {
        let buttons = if n < 20 { POWER } else { 0 };
        let command = wish(&d.w, SOUTH, LEFT, buttons, 0);
        d.act(d.b, command).unwrap();
        let command = wish(&d.w, 0, DOWN, POWER, 0);
        d.act(d.a, command).unwrap();
        d.run(1);
        if d.events.iter().any(|e| matches!(e, Event::SpellBroken { .. })) {
            break;
        }
    }
    assert!(d.events.iter().any(|e| matches!(e, Event::Struck { who, .. } if *who == d.a)), "{:?}", d.events);
    assert!(d.events.iter().any(|e| matches!(e, Event::SpellBroken { by, .. } if *by == d.a)));
    assert_eq!(salt_of(&d), before);
}

#[test]
fn gale_throws_back_and_frost_staggers() {
    for (stave, gale) in [(GALE, true), (GALE + 1, false)] {
        let mut d = sorcery(stave, 1, 6000);
        call(&mut d, 80, 85);
        let before = pos(&d.w, d.b);
        let mut reeled = 0;
        for _ in 0..180 {
            d.run(1);
            reeled += u32::from(d.w.fights().fighter(d.b).is_some_and(|f| f.phase == OPEN));
        }
        let moved = pos(&d.w, d.b).distance(before);
        if gale {
            assert!(moved > 250, "{moved}");
        }
        assert!(reeled >= if gale { 20 } else { 60 }, "{reeled}");
    }
}

#[test]
fn a_stagger_never_cuts_a_reload_short() {
    let mut d = Duel::new(true);
    let at = pos(&d.w, d.a);
    walk(&mut d.w, d.b, at.x, at.z + 6000);
    d.act(d.a, PlayerCommand::Equip { gear: [GALE, 0, 0, 0].into() }).unwrap();
    d.act(d.b, PlayerCommand::Equip { gear: [BOW, 0, 0, 0].into() }).unwrap();
    let recipe = d.w.content().find_recipe("~casting_salt").unwrap();
    d.act(d.a, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
    d.run(60);
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.act(d.b, PlayerCommand::Draw {}).unwrap();
    d.run(150);
    d.events.clear();
    // the gale is let go so that it bursts just after the archer has shot
    let mut reeled = false;
    for n in 0..220 {
        let command = wish(&d.w, 0, DOWN, if n < 80 { POWER } else { 0 }, 0);
        d.act(d.a, command).unwrap();
        let command = wish(&d.w, SOUTH, (0, 80_000), if (30..100).contains(&n) { POWER } else { 0 }, 0);
        d.act(d.b, command).unwrap();
        d.run(1);
        reeled |= d.w.fights().fighter(d.b).is_some_and(|f| f.phase == OPEN);
    }
    assert!(d.events.iter().any(|e| matches!(e, Event::SpellBurst { met: 1, .. })), "{:?}", d.events);
    assert!(!reeled);
}

fn craft(d: &mut Duel, who: PlayerId, recipe: &str) {
    let recipe = d.w.content().find_recipe(recipe).unwrap();
    d.act(who, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
    d.run(10);
}

fn held(d: &Duel, who: PlayerId, item: &str) -> u32 {
    let item = d.w.content().find_item(item).unwrap();
    let bag = &d.w.players().get(who).unwrap().bag;
    bag.slots().iter().flatten().filter(|s| s.item == item).map(|s| s.amount).sum()
}

/// Armour and fine weapons are goods until somebody puts them on; then they are that player's pieces, which wear out
/// and go to whoever strikes their wearer down.
#[test]
fn gear_is_made_owned_worn_out_and_taken() {
    let mut d = Duel::new(true);
    let want = [0, 0, 2, 0];
    assert_eq!(d.act(d.b, PlayerCommand::Equip { gear: want.into() }), Err(Refusal::NotEnoughItems {}));
    let who = d.b;
    craft(&mut d, who, "~riveted_shirt");
    let who = d.a;
    craft(&mut d, who, "~fine_longsword");
    let had = held(&d, d.b, "riveted_shirt");
    d.act(d.b, PlayerCommand::Equip { gear: want.into() }).unwrap();
    // one of them has become a piece, with the mark of the team
    assert_eq!(held(&d, d.b, "riveted_shirt"), had - 1);
    let team = d.w.players().get(d.b).unwrap().team;
    let [shirt] = d.w.pieces(d.b) else { panic!() };
    assert_eq!((shirt.maker, shirt.left), (team, 30));
    // choosing the sword takes up the fine one in the bag
    d.act(d.a, PlayerCommand::Equip { gear: [0; 4].into() }).unwrap();
    assert!(d.w.fights().gear(d.a).fine);
    // not a wish: nobody has a fine one by asking
    assert_eq!(d.act(d.b, PlayerCommand::Equip { gear: [0x80, 0, 2, 0].into() }), Ok(()));
    assert!(!d.w.fights().gear(d.b).fine);
    assert!(d.w.imbalance().is_empty());

    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.run(60);
    let mut fell = false;
    for _ in 0..30 {
        d.near();
        let hit = d.strike(None);
        if hit.iter().any(|e| matches!(e, Event::Fell { who, .. } if *who == d.b)) {
            fell = true;
            break;
        }
    }
    assert!(fell);
    // the shirt has felt the blows on the body, and is the winner's now, still with its maker's mark
    assert!(d.w.pieces(d.b).is_empty());
    assert_eq!(d.w.fights().gear(d.b).armour, [0; 3]);
    let shirt = d.w.content().find_item("riveted_shirt").unwrap();
    let taken = d.w.pieces(d.a).iter().find(|p| p.item == shirt).unwrap();
    assert!(taken.maker == team && taken.left < 30, "{taken:?}");
    let sword = d.w.content().find_item("fine_longsword").unwrap();
    assert!(d.w.pieces(d.a).iter().any(|p| p.item == sword && p.left < 60));

    let again = loaded(&d.w, &d.w.sections()).unwrap();
    assert_eq!(again.pieces(d.a), d.w.pieces(d.a));
    assert_eq!(again.fights().gear(d.a), d.w.fights().gear(d.a));
}

/// Of one kind nobody has more than three pieces, however they come, or the save could not be read again.
#[test]
fn nobody_keeps_more_than_three_weapons_of_a_kind() {
    use ff_combat::{Gear, FINE};
    let mut c = easy_content(true);
    c.balance.insert("fight_weapons_are_made".into(), 1);
    let mut d = Duel::with(c);
    let a = d.a;
    for goods in ["oak_log", "plank", "fine_longsword"] {
        craft(&mut d, a, &format!("~{goods}"));
    }
    for _ in 0..3 {
        d.act(a, PlayerCommand::Forge { what: 0, parts: 1, work: [0; 6] }).unwrap();
    }
    // the one from the factory is another sword, so it is made of the goods in the bag
    d.act(a, PlayerCommand::Equip { gear: [FINE, 0, 0, 0].into() }).unwrap();
    assert_eq!(d.w.fights().gear(a), Gear { fine: true, ..Gear::default() });
    assert_eq!(d.w.pieces(a).iter().map(|p| p.parts).collect::<Vec<_>>(), [1, 1, 0]);
    assert!(d.w.imbalance().is_empty());
    let again = loaded(&d.w, &d.w.sections()).unwrap();
    assert_eq!(again.sections(), d.w.sections());
}

/// Armour is smithed like weapons, with a lining of its own, and good work lasts longer.
#[test]
fn armour_is_smithed_and_good_work_lasts_longer() {
    use ff_combat::{worn_as, Smithed};
    let mut d = Duel::with(easy_content(true));
    let a = d.a;
    for goods in ["steel_bar", "iron_bar", "leather", "iron_strap", "riveted_shirt"] {
        craft(&mut d, a, &format!("~{goods}"));
    }
    let shirt = Smithed::Armour { part: 1, make: 2 }.number();
    let forge = |what, parts, work| PlayerCommand::Forge { what, parts, work };
    let (perfect, poor) = ([85, 128, 128, 128, 128, 128], [0, 0, 255, 0, 255, 0]);
    assert_eq!(d.act(a, forge(shirt, 7, perfect)), Err(Refusal::NotPossibleHere {}), "no such lining");
    assert_eq!(d.act(a, forge(16, 0, perfect)), Err(Refusal::NotPossibleHere {}), "work clothes are nobody's work");
    assert_eq!(d.act(a, forge(28, 0, perfect)), Err(Refusal::NotPossibleHere {}));
    assert_eq!(d.act(a, forge(shirt, 15 << 3, perfect)), Err(Refusal::NotPossibleHere {}), "no such metal");
    let bars = held(&d, a, "steel_bar");
    d.act(a, forge(shirt, 1, perfect)).unwrap();
    assert_eq!(held(&d, a, "steel_bar"), bars - 5);
    assert_eq!(d.w.fights().gear(a).armour, [0, worn_as(2, 1), 0]);
    d.act(a, forge(shirt, 3, poor)).unwrap();
    let all: Vec<_> = d.w.pieces(a).iter().map(|p| (p.parts, p.left)).collect();
    assert_eq!(all, [(1, 42), (3, 30)]);
    // one is chosen by its lining, any by none, and one that isn't there not at all
    let wear = |line| PlayerCommand::Equip { gear: ff_api::GearCode([0, 0, worn_as(2, line).into(), 0, 0]) };
    d.act(a, wear(1)).unwrap();
    assert_eq!(d.act(a, wear(2)), Err(Refusal::NotEnoughItems {}));
    let again = loaded(&d.w, &d.w.sections()).unwrap();
    assert_eq!((again.sections(), again.fights().gear(a)), (d.w.sections(), d.w.fights().gear(a)));
    d.act(a, wear(0)).unwrap();
    assert_eq!(d.w.fights().gear(a).armour[1], worn_as(2, 3), "the most worn one");
    assert!(d.w.imbalance().is_empty());
}

/// Armour in the further places goes the way of all armour: it counts in the fight and goes to who wins it.
#[test]
fn further_armour_counts_and_is_won() {
    use ff_combat::{worn_as, Smithed};
    let mut c = with_plate();
    c.balance.insert("fight_wounds_at_home".into(), 1);
    let mut d = Duel::with(c);
    let (a, b) = (d.a, d.b);
    // two for the shoulders, one for the feet
    let places = [3, 7];
    for part in [3, 3, 7] {
        let what = Smithed::Armour { part, make: 3 };
        for (item, n) in what.cost(d.w.content(), 0).unwrap() {
            let id = d.w.content().item(item).unwrap().id.clone();
            while held(&d, b, &id) < n {
                craft(&mut d, b, &format!("~{id}"));
            }
        }
        d.act(b, PlayerCommand::Forge { what: what.number(), parts: 0, work: [0; 6] }).unwrap();
    }
    assert_eq!(places.map(|p| d.w.fights().gear(b).worn(p)), [worn_as(3, 0); 2]);
    d.act(a, PlayerCommand::Draw {}).unwrap();
    d.strike_down();
    assert_eq!(d.w.pieces(a).len(), 2, "{:?}", d.w.pieces(b));
    // the other one for the shoulders comes to hand
    assert_eq!(d.w.pieces(b).len(), 1);
    assert_eq!(places.map(|p| d.w.fights().gear(b).worn(p)), [worn_as(3, 0), 0]);
    assert!(d.w.imbalance().is_empty());
}

/// A second weapon waits: it counts for nothing until it is taken in hand, and is lost with the rest.
#[test]
fn a_second_weapon_is_taken_in_hand_and_can_be_won() {
    use ff_combat::{Parts, Smithed};
    let mut d = Duel::new(true);
    let (a, b) = (d.a, d.b);
    let change = || PlayerCommand::Gear { act: GearAct::Craft { act: CraftAct::Change {} } };
    let second = |piece, on| PlayerCommand::Gear { act: GearAct::Craft { act: CraftAct::Second { piece, on } } };
    assert_eq!(d.act(b, change()), Err(Refusal::NoSuchThing {}));
    for weapon in [0, 2] {
        let what = Smithed::Weapon(weapon);
        for (item, n) in what.cost(d.w.content(), 0).unwrap() {
            let id = d.w.content().item(item).unwrap().id.clone();
            while held(&d, b, &id) < n {
                craft(&mut d, b, &format!("~{id}"));
            }
        }
        d.act(b, PlayerCommand::Forge { what: what.number(), parts: Parts::default().packed(), work: [0; 6] }).unwrap();
    }
    let [sword, other] = [0, 1].map(|n| d.w.pieces(b)[n].works.tag);
    assert_eq!(d.act(b, second(other, true)), Err(Refusal::Invalid {}), "it is in the hand");
    d.act(b, second(sword, true)).unwrap();
    assert_eq!((d.w.fights().gear(b).weapon, d.w.wears(b).len()), (2, 1));
    // With the weapon drawn, it is put away first.
    d.act(b, PlayerCommand::Draw {}).unwrap();
    d.run(120);
    d.act(b, change()).unwrap();
    d.run(120);
    assert!(!d.w.fights().is_armed(b));
    assert_eq!(d.w.fights().gear(b).weapon, 0);
    assert_eq!(d.w.wears(b).iter().map(|(_, p)| p.works.tag).collect::<Vec<_>>(), [sword]);
    let again = loaded(&d.w, &d.w.sections()).unwrap();
    assert_eq!((again.sections(), again.fights().gear(b)), (d.w.sections(), d.w.fights().gear(b)));
    // and on the way home each is where it was
    let server = |d: &mut Duel, command| act(&mut d.w, &Command::Server { command }).map(drop);
    server(&mut d, ff_api::ServerCommand::Depart { player: b, home: 1, host: 2 }).unwrap();
    let trip = d.w.trips().unwrap().away(b).unwrap().trip;
    let pieces = d.w.taken_pieces(trip).to_vec();
    // the one in the hand first, then the one that waits
    assert_eq!(pieces.iter().map(|p| p.works.tag).collect::<Vec<_>>(), [sword, other]);
    let goods = d.w.trips().unwrap().away(b).unwrap().goods.clone();
    server(&mut d, ff_api::ServerCommand::CarryPieces { trip, pieces }).unwrap();
    server(&mut d, ff_api::ServerCommand::TripEnded { trip, goods }).unwrap();
    server(&mut d, ff_api::ServerCommand::Join { name: "Bo".into(), team: TeamId(1) }).unwrap();
    assert_eq!(d.w.fights().gear(b).weapon, 0);
    let on = d.w.fights().kit(b).unwrap().on.clone();
    assert_eq!(on.len(), 2, "{on:?}");
    d.act(b, change()).unwrap();
    assert_eq!(d.w.fights().gear(b).weapon, 2);
    d.act(b, change()).unwrap();
    d.near();
    d.act(a, PlayerCommand::Draw {}).unwrap();
    d.strike_down();
    assert_eq!((d.w.pieces(a).len(), d.w.pieces(b).len()), (2, 0));
    assert!(d.w.imbalance().is_empty());
}

/// Nobody is given a weapon: it is put together by hand from parts, each of which makes it fight in its own way. It
/// wears out, goes to whoever wins it and is chosen among the others that one has.
#[test]
fn weapons_are_put_together_by_hand() {
    use ff_api::ServerCommand;
    use ff_combat::{Gear, Parts, FINE, FISTS};
    let mut c = easy_content(true);
    c.balance.insert("fight_weapons_are_made".into(), 1);
    c.balance.insert("gear_wear_weapon".into(), 5);
    let mut d = Duel::with(c);
    let oak = Parts { head: 1, grip: 2, fitting: 0, ..Parts::default() };
    let bronze = Parts { head: 3, grip: 1, haft: 0, wrap: 5, fitting: 2, metal: 7 };
    let forge = |parts: Parts| PlayerCommand::Forge { what: 0, parts: parts.packed(), work: [0; 6] };
    let (a, b) = (d.a, d.b);
    assert_eq!(d.w.fights().gear(a).weapon, FISTS);
    // bare hands are bare hands after loading too
    d.act(a, PlayerCommand::Draw {}).unwrap();
    d.run(60);
    let mut again = loaded(&d.w, &d.w.sections()).unwrap();
    assert_eq!(again.fights().fighter(a).unwrap().gear, d.w.fights().fighter(a).unwrap().gear);
    d.act(a, PlayerCommand::Sheathe {}).unwrap();
    act(&mut again, &Command::Player { player: a, command: PlayerCommand::Sheathe {} }).unwrap();
    d.run(600);
    (0..600).for_each(|_| again.advance());
    assert_eq!(again.sections(), d.w.sections());
    // a sword is neither had for the asking nor from nothing, and there are only parts that there are
    assert_eq!(d.act(a, PlayerCommand::Equip { gear: [0; 4].into() }), Err(Refusal::NotEnoughItems {}));
    assert_eq!(d.act(a, forge(oak)), Err(Refusal::NotEnoughItems {}));
    assert_eq!(
        d.act(a, PlayerCommand::Forge { what: 0, parts: 1 << 17, work: [0; 6] }),
        Err(Refusal::NotPossibleHere {})
    );
    assert_eq!(
        d.act(a, PlayerCommand::Forge { what: FISTS, parts: 0, work: [0; 6] }),
        Err(Refusal::NotPossibleHere {})
    );
    for goods in ["oak_log", "plank", "bronze_bar", "silk_cloth", "gold_bar"] {
        craft(&mut d, a, &format!("~{goods}"));
    }
    let logs = held(&d, a, "oak_log");
    d.act(a, forge(oak)).unwrap();
    assert_eq!(held(&d, a, "oak_log"), logs - 4);
    assert_eq!(d.w.fights().gear(a), Gear { weapon: 0, fine: true, parts: oak, ..Gear::default() });
    d.act(a, forge(bronze)).unwrap();
    assert!(d.w.imbalance().is_empty());
    let sword = d.w.content().find_item("fine_longsword").unwrap();
    let all: Vec<_> = d.w.pieces(a).iter().map(|p| (p.item, p.parts, p.left)).collect();
    assert_eq!(all, [(sword, oak.packed(), 1), (sword, bronze.packed(), 4)]);

    // one of the own is chosen by its parts, and one that somebody doesn't have is not to be chosen
    let choose = |parts: Parts| Gear { weapon: 0, fine: true, parts, ..Gear::default() }.code();
    d.act(a, PlayerCommand::Equip { gear: choose(oak) }).unwrap();
    let sky = Parts { head: 6, ..oak };
    assert_eq!(d.act(a, PlayerCommand::Equip { gear: choose(sky) }), Err(Refusal::NotEnoughItems {}));
    assert_eq!(d.act(b, PlayerCommand::Equip { gear: choose(oak) }), Err(Refusal::NotEnoughItems {}));
    let again = loaded(&d.w, &d.w.sections()).unwrap();
    assert_eq!((again.fights().gear(a), again.pieces(a)), (d.w.fights().gear(a), d.w.pieces(a)));
    assert_eq!(again.sections(), d.w.sections());

    // it goes along to another world and is in the hand again afterwards
    let server = |d: &mut Duel, command| act(&mut d.w, &Command::Server { command }).map(drop);
    server(&mut d, ServerCommand::Depart { player: a, home: 1, host: 2 }).unwrap();
    let trip = d.w.trips().unwrap().away(a).unwrap().trip;
    let pieces = d.w.taken_pieces(trip).to_vec();
    assert_eq!(pieces.iter().map(|p| p.parts).collect::<Vec<_>>(), [oak.packed()]);
    let goods = d.w.trips().unwrap().away(a).unwrap().goods.clone();
    server(&mut d, ServerCommand::CarryPieces { trip, pieces }).unwrap();
    server(&mut d, ServerCommand::TripEnded { trip, goods }).unwrap();
    server(&mut d, ServerCommand::Join { name: "Ada".into(), team: TeamId(0) }).unwrap();
    assert_eq!(d.w.fights().gear(a).code(), choose(oak));

    // the soft one is worn out first, then the other comes to hand, and then there are bare hands
    d.act(a, PlayerCommand::Draw {}).unwrap();
    assert_eq!(d.act(a, forge(oak)), Err(Refusal::Busy {}));
    d.run(60);
    let mut had = vec![d.w.fights().gear(a).code()];
    let mut fell = false;
    for _ in 0..30 {
        d.near();
        let hit = d.strike(None);
        fell |= hit.iter().any(|e| matches!(e, Event::Fell { who, .. } if *who == b));
        let now = d.w.fights().gear(a).code();
        if had.last() != Some(&now) {
            had.push(now);
        }
        assert_eq!(d.w.fights().fighter(a).unwrap().gear.code(), now);
        if fell || now.0[0] == u32::from(FISTS) {
            break;
        }
    }
    assert_eq!(had[..2], [choose(oak), choose(bronze)], "{had:?}");
    assert!(had.iter().all(|g| g.0[0] == u32::from(FISTS) || g.0[0] == u32::from(FINE)));
}

/// A piece that has given its last blow is gone, and so is what it did.
#[test]
fn a_worn_out_piece_is_gone() {
    let mut c = easy_content(true);
    c.balance.insert("fight_wounds_at_home".into(), 1);
    c.balance.insert("gear_wear_weapon".into(), 1);
    let mut d = Duel::with(c);
    let who = d.a;
    craft(&mut d, who, "~fine_longsword");
    d.act(d.a, PlayerCommand::Equip { gear: [0; 4].into() }).unwrap();
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.run(60);
    let hit = d.strike(None);
    assert!(hit.iter().any(|e| matches!(e, Event::Struck { .. })), "{hit:?}");
    assert!(d.w.pieces(d.a).is_empty() && !d.w.fights().gear(d.a).fine);
    assert!(!d.w.fights().fighter(d.a).unwrap().gear.fine);
}

/// A worn piece is made whole again for a part of its materials, and crosses to another world and back exactly once.
#[test]
fn gear_is_mended_and_travels() {
    use ff_api::ServerCommand;
    let mut d = Duel::new(true);
    let who = d.a;
    craft(&mut d, who, "~fine_longsword");
    d.act(d.a, PlayerCommand::Equip { gear: [0; 4].into() }).unwrap();
    let sword = d.w.content().find_item("fine_longsword").unwrap();
    // nothing to mend on a new one, and no piece of what was never made
    assert_eq!(d.act(d.a, PlayerCommand::Mend { item: sword }), Err(Refusal::NotPossibleHere {}));
    assert_eq!(d.act(d.b, PlayerCommand::Mend { item: sword }), Err(Refusal::NoSuchThing {}));
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.run(60);
    d.strike(None);
    assert_eq!(d.w.pieces(d.a)[0].left, 59);
    // not with the blade out
    assert_eq!(d.act(d.a, PlayerCommand::Mend { item: sword }), Err(Refusal::Busy {}));
    d.act(d.a, PlayerCommand::Sheathe {}).unwrap();
    d.run(600);
    let cost = ff_combat::mend_cost(d.w.content(), sword, 0, 59).unwrap();
    for &(item, n) in &cost {
        assert_eq!(n, 1);
        let name = d.w.content().item(item).unwrap().id.clone();
        let who = d.a;
        craft(&mut d, who, &format!("~{name}"));
    }
    d.act(d.a, PlayerCommand::Mend { item: sword }).unwrap();
    // a scar stays: never quite as whole again
    assert_eq!(d.w.pieces(d.a)[0].left, 57);
    assert!(d.w.imbalance().is_empty());

    // away with it: the pieces leave with the trip, and what comes back is added once, also when heard twice
    let own = d.w.pieces(d.a).to_vec();
    let server = |d: &mut Duel, command| act(&mut d.w, &Command::Server { command }).map(drop);
    let player = d.a;
    server(&mut d, ServerCommand::Depart { player, home: 1, host: 2 }).unwrap();
    assert!(d.w.pieces(d.a).is_empty());
    let trip = d.w.trips().unwrap().away(d.a).unwrap().trip;
    let took = d.w.taken_pieces(trip).to_vec();
    assert_eq!(took.iter().map(|p| (p.maker, p.left)).collect::<Vec<_>>(), [(ff_api::OWN_MAKER, 57)]);
    let goods = d.w.trips().unwrap().away(d.a).unwrap().goods.clone();
    let back = vec![ff_api::Piece { left: 41, ..took[0] }];
    for _ in 0..2 {
        server(&mut d, ServerCommand::CarryPieces { trip, pieces: back.clone() }).unwrap();
        let again = loaded(&d.w, &d.w.sections()).unwrap();
        assert_eq!(again.sections(), d.w.sections());
        server(&mut d, ServerCommand::TripEnded { trip, goods: goods.clone() }).unwrap();
        assert_eq!(d.w.pieces(d.a), [ff_world::Piece { left: 41, ..own[0] }]);
        // back in the hand
        assert!(d.w.fights().gear(d.a).fine);
    }

    // a trip that was never opened gives back what it took
    server(&mut d, ServerCommand::Join { name: "Ada".into(), team: TeamId(0) }).unwrap();
    server(&mut d, ServerCommand::Depart { player, home: 1, host: 2 }).unwrap();
    let trip = d.w.trips().unwrap().away(d.a).unwrap().trip;
    let goods = d.w.trips().unwrap().away(d.a).unwrap().goods.clone();
    server(&mut d, ServerCommand::TripEnded { trip, goods }).unwrap();
    assert_eq!(d.w.pieces(d.a), [ff_world::Piece { left: 41, ..own[0] }]);
}

/// Two of one team and somebody who has wounded one of them.
fn wounded() -> (Duel, PlayerId, usize) {
    wounded_in(Duel::new(true))
}

fn wounded_in(mut d: Duel) -> (Duel, PlayerId, usize) {
    let friend = d.w.apply(&join("Cy", 1)).unwrap().unwrap();
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.strike(None);
    let parts = &d.w.fights().hurt(d.b).unwrap().parts;
    let whole = &d.w.fights().rules().health;
    let hit = (0..parts.len()).find(|i| parts[*i] < whole[*i] * 100).unwrap();
    d.act(d.a, PlayerCommand::Sheathe {}).unwrap();
    d.run(60);
    (d, friend, hit)
}

fn give(d: &mut Duel, id: &str) -> ff_content::ItemId {
    let item = d.w.content().find_item(id).unwrap();
    let recipe = d.w.content().find_recipe(&format!("~{id}")).unwrap();
    d.act(d.b, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
    d.run(3);
    item
}

#[test]
fn a_bandage_heals_after_some_seconds_of_standing_still() {
    let (mut d, _, hit) = wounded();
    let (item, part) = (give(&mut d, "herbal_salve"), hit as u8);
    let count = |d: &Duel| d.w.players().get(d.b).unwrap().bag.count(item);
    let all = count(&d);
    let used = |d: &Duel| all - count(d);
    let treat = PlayerCommand::Treat { item, part };
    let plank = d.w.content().find_item("plank").unwrap();
    assert_eq!(d.act(d.b, PlayerCommand::Treat { item: plank, part }), Err(Refusal::NotPossibleHere {}));
    assert_eq!(d.act(d.b, PlayerCommand::Treat { item, part: 7 }), Err(Refusal::Invalid {}));
    assert!(d.act(d.a, treat.clone()).is_err(), "nothing in the bag and not hurt");

    // a step breaks it off and uses nothing up
    d.act(d.b, treat.clone()).unwrap();
    assert_eq!(d.act(d.b, treat.clone()), Err(Refusal::Busy {}));
    d.run(30);
    let step = PlayerCommand::Move { right: Axis::new(20), forward: Axis::new(0), turn: 0, jump: false, sprint: false };
    d.act(d.b, step).unwrap();
    d.act(d.b, stand()).unwrap();
    assert!(d.w.tending(d.b).is_none() && used(&d) == 0);
    // and so does other work for the hands
    let recipe = d.w.content().find_recipe("~plank").unwrap();
    d.act(d.b, treat.clone()).unwrap();
    d.act(d.b, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
    assert!(d.w.tending(d.b).is_none() && used(&d) == 0);

    let before = d.w.fights().hurt(d.b).unwrap().clone();
    d.act(d.b, treat).unwrap();
    d.w = loaded(&d.w, &d.w.sections()).unwrap();
    d.events.clear();
    d.run(4 * 60);
    assert_eq!(d.w.fights().hurt(d.b).unwrap().parts, before.parts);
    d.run(70);
    assert!(d.events.contains(&Event::Treated { item, part }), "{:?}", d.events);
    assert!(used(&d) == 1 && d.w.tending(d.b).is_none());
    assert!(d.w.fights().hurt(d.b).is_none_or(|h| h.parts[hit] > before.parts[hit]));
    assert_eq!(d.w.imbalance(), []);
}

#[test]
fn a_surgeon_nearby_is_quicker_and_a_drawn_sword_ends_it() {
    let (mut d, friend, hit) = wounded();
    d.act(friend, PlayerCommand::ChooseTrades { first: Some(Trade::Surgeon {}), second: None }).unwrap();
    let item = give(&mut d, "herbal_salve");
    let treat = PlayerCommand::Treat { item, part: hit as u8 };
    let left = |d: &Duel| d.w.tending(d.b).unwrap().until - d.w.step();
    d.act(d.b, treat.clone()).unwrap();
    let alone = left(&d);
    d.act(d.b, PlayerCommand::Draw {}).unwrap();
    d.run(60);
    assert!(d.w.tending(d.b).is_none());
    d.act(d.b, PlayerCommand::Sheathe {}).unwrap();
    d.run(60);
    let at = pos(&d.w, d.b);
    walk(&mut d.w, friend, at.x + 1500, at.z);
    // it has healed meanwhile
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.near();
    d.strike(None);
    d.act(d.a, PlayerCommand::Sheathe {}).unwrap();
    d.run(60);
    d.act(d.b, treat).unwrap();
    assert!(left(&d) < alone, "{} and {alone}", left(&d));
}

#[test]
fn a_mate_bandages_in_half_the_time() {
    // Rest alone heals nothing here.
    let mut c = easy_content(true);
    c.balance.insert("fight_wounds_at_home".into(), 1);
    c.balance.insert("fight_heal_after_s".into(), 100_000);
    let (mut d, friend, hit) = wounded_in(Duel::with(c));
    let item = give(&mut d, "herbal_salve");
    let treat = PlayerCommand::TreatMate { mate: d.b };
    let told = |d: &mut Duel| {
        d.run(1);
        let new = std::mem::take(&mut d.events).into_iter();
        new.filter(|e| matches!(e, Event::TreatingMate { .. })).collect::<Vec<_>>()
    };
    let beside = pos(&d.w, d.b);
    walk(&mut d.w, friend, beside.x + 1500, beside.z);
    // Each uses what is in the own bag.
    assert_eq!(d.act(friend, treat.clone()), Err(Refusal::NotEnoughItems {}));
    let recipe = d.w.content().find_recipe("~herbal_salve").unwrap();
    d.act(friend, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
    d.run(3);
    assert_eq!(d.act(d.a, treat.clone()), Err(Refusal::NotYours {}));
    assert_eq!(d.act(friend, PlayerCommand::TreatMate { mate: friend }), Err(Refusal::Invalid {}));
    assert_eq!(d.act(friend, PlayerCommand::TreatMate { mate: PlayerId(99) }), Err(Refusal::NoSuchThing {}));
    assert_eq!(d.act(d.b, PlayerCommand::TreatMate { mate: friend }), Err(Refusal::NotPossibleHere {}), "not hurt");
    walk(&mut d.w, friend, beside.x + 4000, beside.z);
    assert_eq!(d.act(friend, treat.clone()), Err(Refusal::TooFar {}));
    walk(&mut d.w, friend, beside.x + 1500, beside.z);

    // By oneself, for comparison.
    d.act(d.b, PlayerCommand::Treat { item, part: hit as u8 }).unwrap();
    let alone = d.w.tending(d.b).unwrap().until - d.w.step();
    assert_eq!(d.act(friend, treat.clone()), Err(Refusal::Busy {}));
    let step = PlayerCommand::Move { right: Axis::new(20), forward: Axis::new(0), turn: 0, jump: false, sprint: false };
    d.act(d.b, step.clone()).unwrap();
    d.act(d.b, stand()).unwrap();

    // A step of the one who treats breaks it off, one of the other doesn't, and nobody loses anything.
    let count = |d: &Duel, who| d.w.players().get(who).unwrap().bag.count(item);
    let had = count(&d, friend);
    d.events.clear();
    d.act(friend, treat.clone()).unwrap();
    let both = told(&mut d);
    assert!(both.len() == 2 && both[0] == both[1], "{both:?}");
    assert_eq!(d.act(d.b, PlayerCommand::Treat { item, part: hit as u8 }), Err(Refusal::Busy {}));
    d.act(d.b, step.clone()).unwrap();
    d.act(d.b, stand()).unwrap();
    d.run(5);
    assert!(d.w.nursing(friend).is_some());
    d.act(friend, step).unwrap();
    d.act(friend, stand()).unwrap();
    assert!(d.w.nursing(friend).is_none() && count(&d, friend) == had);

    // So does a blow, or walking off.
    for blow in [true, false] {
        d.act(friend, treat.clone()).unwrap();
        if blow {
            d.act(d.a, PlayerCommand::Draw {}).unwrap();
            d.near();
            d.act(friend, treat.clone()).ok();
            d.strike(None);
            d.act(d.a, PlayerCommand::Sheathe {}).unwrap();
            d.run(60);
        } else {
            let at = pos(&d.w, d.b);
            walk(&mut d.w, d.b, at.x - 5000, at.z);
        }
        assert!(d.w.nursing(friend).is_none() && count(&d, friend) == had, "{blow}");
    }

    let at = pos(&d.w, d.b);
    walk(&mut d.w, friend, at.x + 1500, at.z);
    let before = d.w.fights().hurt(d.b).unwrap().clone();
    d.events.clear();
    d.act(friend, treat).unwrap();
    let n = d.w.nursing(friend).unwrap().clone();
    assert_eq!((n.until - d.w.step()) * 2, alone);
    d.w = loaded(&d.w, &d.w.sections()).unwrap();
    assert_eq!(d.w.nursing(friend), Some(&n));
    d.run((alone / 2) as u32 + 2);
    assert!(d.w.nursing(friend).is_none() && count(&d, friend) == had - 1);
    assert!(told(&mut d).contains(&Event::TreatingMate {
        by: friend,
        mate: d.b,
        item,
        part: n.part,
        until: 0,
        worked: true
    }));
    let part = usize::from(n.part);
    assert!(d.w.fights().hurt(d.b).is_none_or(|h| h.parts[part] > before.parts[part] || h.life > before.life));
    assert_eq!(d.w.imbalance(), []);
}

/// How `a` shoots `b` after holding strike for so long: how fast the arrow left, and what it took.
fn shot_after(held: u32) -> (i64, i64) {
    let mut d = Duel::new(true);
    let at = pos(&d.w, d.a);
    walk(&mut d.w, d.b, at.x, at.z + 6000);
    d.act(d.a, PlayerCommand::Equip { gear: [BOW, 0, 0, 0].into() }).unwrap();
    let who = d.a;
    craft(&mut d, who, "~arrow");
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.run(150);
    d.events.clear();
    for n in 0..held + 40 {
        let command = wish(&d.w, 0, (0, 1000), if n < held { POWER } else { 0 }, 0);
        d.act(d.a, command).unwrap();
        d.run(1);
    }
    let speed = d.events.iter().find_map(|e| match e {
        Event::Loosed { speed, .. } => Some(i64::from(speed.z)),
        _ => None,
    });
    (speed.unwrap_or(0), 100_000 - d.life(d.b))
}

#[test]
fn a_snap_shot_is_weak_and_a_steady_one_strong() {
    let (none, snap, full, steady) = (shot_after(10), shot_after(30), shot_after(55), shot_after(100));
    assert_eq!(none, (0, 0));
    assert!(0 < snap.0 && snap.0 < full.0 && full.0 < steady.0, "{snap:?} {full:?} {steady:?}");
    assert!(0 < snap.1 && snap.1 < full.1 && full.1 < steady.1, "{snap:?} {full:?} {steady:?}");
}

#[test]
fn a_spell_held_for_long_is_a_deep_one_if_there_is_salt() {
    // what one craft by hand gives, and spells that take half of it or all
    let made = salt_of(&sorcery(GALE + 2, 1, 6000));
    for (takes, deep) in [(made / 2, true), (made, false)] {
        let mut c = easy_content(true);
        c.balance.insert("fight_wounds_at_home".into(), 1);
        c.balance.insert("fight_ember_salt".into(), takes.into());
        let mut d = sorcery_in(Duel::with(c), GALE + 2, 1, 6000);
        call(&mut d, 160, 170);
        let spell = d.events.iter().find_map(|e| match e {
            Event::SpellAimed { spell, .. } => Some(*spell),
            _ => None,
        });
        assert_eq!(spell, Some(if deep { 5 } else { 2 }));
        assert_eq!(salt_of(&d), if deep { made - 2 * takes } else { 0 });
        assert_eq!(d.w.imbalance(), []);
        // a deep one is saved like any other
        let again = World::from_sections(d.w.content().clone(), d.w.map().clone(), &d.w.sections()).unwrap();
        assert_eq!(again.fights().spells(), d.w.fights().spells());
    }
}

/// An ember lies by `b`; then `a` changes the staff for another one, whose spell bursts over it.
fn stirred(stave: u8, stirs: bool) -> Vec<Event> {
    let mut c = easy_content(true);
    c.balance.insert("fight_wounds_at_home".into(), 1);
    for (id, value) in [("gale_salt", 0), ("frost_salt", 0), ("ember_salt", 0), ("ember_warn_steps", 180)] {
        c.balance.insert(format!("fight_{id}"), value);
    }
    c.balance.insert("fight_spell_stirs".into(), stirs.into());
    let mut d = Duel::with(c);
    let at = pos(&d.w, d.a);
    let friend = d.w.apply(&join("Cy", 0)).unwrap().unwrap();
    walk(&mut d.w, d.b, at.x, at.z + 6000);
    walk(&mut d.w, friend, at.x + 1500, at.z);
    d.act(d.a, PlayerCommand::Equip { gear: [GALE + 2, 0, 0, 0].into() }).unwrap();
    d.act(friend, PlayerCommand::Equip { gear: [stave, 0, 0, 0].into() }).unwrap();
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.act(friend, PlayerCommand::Draw {}).unwrap();
    d.run(150);
    d.events.clear();
    for n in 0..260 {
        let command = wish(&d.w, 0, DOWN, if n < 95 { POWER } else { 0 }, 0);
        d.act(d.a, command).unwrap();
        // a moment later, so that it bursts while the ember still warns
        let command = wish(&d.w, 0, DOWN, if (50..130).contains(&n) { POWER } else { 0 }, 0);
        d.act(friend, command).unwrap();
        d.run(1);
    }
    d.events
}

#[test]
fn a_gale_fans_an_ember_and_frost_puts_it_out() {
    let at = |events: &[Event], find: &dyn Fn(&Event) -> bool| events.iter().position(find);
    let fanned = stirred(GALE, true);
    let gale = at(&fanned, &|e| matches!(e, Event::SpellBurst { spell: 0, .. })).unwrap();
    let ember = at(&fanned, &|e| matches!(e, Event::SpellBurst { spell: 5, .. }));
    assert_eq!(ember.map(|n| n > gale), Some(true), "{fanned:?}");
    let quenched = stirred(GALE + 1, true);
    assert!(at(&quenched, &|e| matches!(e, Event::SpellBurst { spell: 1, .. })).is_some());
    assert!(at(&quenched, &|e| matches!(e, Event::SpellBroken { .. })).is_some(), "{quenched:?}");
    assert!(at(&quenched, &|e| matches!(e, Event::SpellBurst { spell: 2.., .. })).is_none());
    // in content from before that they pass each other by
    for stave in [GALE, GALE + 1] {
        let apart = stirred(stave, false);
        assert!(!apart.iter().any(|e| matches!(e, Event::SpellBroken { .. } | Event::SpellBurst { spell: 5, .. })));
    }
}

/// Whoever leaves while drawing sends no arrow and loses none.
#[test]
fn a_bow_goes_down_when_its_archer_leaves() {
    let mut d = Duel::new(true);
    d.act(d.a, PlayerCommand::Equip { gear: [BOW, 0, 0, 0].into() }).unwrap();
    let who = d.a;
    craft(&mut d, who, "~arrow");
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.run(150);
    d.events.clear();
    for _ in 0..70 {
        let command = wish(&d.w, 0, (0, 0), POWER, 0);
        d.act(d.a, command).unwrap();
        d.run(1);
    }
    assert!(d.w.fights().rules().holds_ready(d.w.fights().fighter(d.a).unwrap()));
    d.w.apply(&Command::Server { command: ServerCommand::Leave { player: d.a } }).unwrap();
    d.run(120);
    assert!(!d.events.iter().any(|e| matches!(e, Event::Loosed { .. })), "{:?}", d.events);
}

/// A duel in which `player` knows these skills, `a` to the south.
fn skilled_duel(of_a: &[&str], of_b: &[&str]) -> Duel {
    let mut c = easy_content(true);
    skilled(&mut c);
    c.balance.insert("fight_wounds_at_home".into(), 1);
    let mut d = Duel::with(c);
    learns(&mut d.w, d.a, of_a);
    let (at, home) = (pos(&d.w, d.b), d.w.map().start(TeamId(1)));
    walk(&mut d.w, d.b, home.x, home.z);
    learns(&mut d.w, d.b, of_b);
    walk(&mut d.w, d.b, at.x, at.z);
    d.w.take_events();
    d
}

fn breath(d: &Duel, who: PlayerId) -> i64 {
    d.w.fights().fighter(who).unwrap().stamina
}

#[test]
fn whoever_strikes_somebody_down_gets_breath_and_life_and_the_mates_of_the_fallen_get_breath() {
    let mut d = skilled_duel(&["last_word"], &["second_wind", "red_thread", "blood_price"]);
    let cy = d.w.apply(&join("Cy", 0)).unwrap().unwrap();
    let home = pos(&d.w, cy);
    walk(&mut d.w, cy, home.x + 8000, home.z);
    // Bo is hurt first
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.near();
    d.strike(None);
    d.act(d.a, PlayerCommand::Sheathe {}).unwrap();
    d.run(120);
    std::mem::swap(&mut d.a, &mut d.b);
    let (bo, ada) = (d.a, d.b);
    assert_eq!((d.life(bo) < 100_000, d.w.senses(ada)), (true, None));
    d.near();
    d.act(bo, PlayerCommand::Draw {}).unwrap();
    d.strike(None);
    let (what, at) = d.w.senses(bo).expect("the thread");
    assert_eq!((what.as_str(), at), ("the one you struck", pos(&d.w, ada)));
    let again = World::from_sections(d.w.content().clone(), d.w.map().clone(), &d.w.sections()).unwrap();
    assert_eq!(again.senses(bo), d.w.senses(bo));
    let here = pos(&d.w, ada);
    walk(&mut d.w, cy, here.x + 3000, here.z);
    d.act(cy, PlayerCommand::Draw {}).unwrap();
    // Cy strikes the air all the time, and then Ada falls
    let (mut hurt, mut tired) = (0, 0);
    'fight: for _ in 0..12 {
        d.near();
        for n in 0..110 {
            let press = if n % 55 < 20 { POWER } else { 0 };
            for (who, buttons) in [(bo, if n < 20 { POWER } else { 0 }), (cy, press)] {
                let strikes = wish(&d.w, 0, LEFT, buttons, 0);
                d.act(who, strikes).unwrap();
            }
            (hurt, tired) = (d.life(bo), breath(&d, cy));
            d.run(1);
            if d.w.fights().has_fallen(ada) {
                break 'fight;
            }
        }
    }
    assert!(d.w.fights().has_fallen(ada));
    let pct = d.w.content().balance["skill_price_pct"];
    assert!(d.life(bo) >= (hurt + pct * 1000).min(100_000) - 100, "{hurt} {}", d.life(bo));
    assert!(tired < 95_000 && breath(&d, cy) >= 99_000, "{tired} {}", breath(&d, cy));
    assert!(d.w.senses(bo).is_none(), "the thread ends with whom it led to");
}

#[test]
fn a_broth_closes_wounds() {
    let mut d = skilled_duel(&[], &["broth"]);
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.near();
    d.strike(None);
    let bread = d.w.content().find_item("barley_bread").unwrap();
    d.conjure(d.b, &vec![(bread, 2)]);
    let hurt = d.life(d.b);
    assert!(hurt < 90_000);
    d.act(d.b, PlayerCommand::Eat { item: bread }).unwrap();
    let better = hurt + d.w.content().balance["skill_broth_pct"] * 1000;
    assert_eq!(d.life(d.b), better);
    // the next one is only bread for a while
    d.act(d.b, PlayerCommand::Eat { item: bread }).unwrap();
    assert_eq!((d.life(d.b), d.w.learner(d.b).unwrap().rests.len()), (better, 1));
}

#[test]
fn a_deadly_blow_leaves_a_last_bit_of_life_once() {
    let mut d = skilled_duel(&[], &["not_today", "up_again"]);
    let b = d.b;
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    let mut spared = 0;
    for _ in 0..16 {
        d.near();
        let events = d.strike(None);
        if events.iter().any(|e| matches!(e, Event::SkillUsed { by, .. } if *by == b)) {
            spared += 1;
            assert!(d.life(b) > 0 && d.life(b) <= 1000 && !d.w.fights().has_fallen(b));
            // the save knows that it is used up
            d.w = World::from_sections(d.w.content().clone(), d.w.map().clone(), &d.w.sections()).unwrap();
            assert!(d.w.learner(b).unwrap().rests.len() == 1);
        }
        if d.w.fights().has_fallen(b) {
            break;
        }
    }
    assert!(d.w.fights().has_fallen(b) && spared == 1, "{spared}");
    d.run(4 * 60);
    assert!(!d.w.fights().has_fallen(b), "back in half the time");
}

#[test]
fn a_weapon_is_thrown_at_whom_it_is_aimed_at_and_a_cry_gives_breath() {
    let mut d = skilled_duel(&["hurled_blade", "war_cry"], &[]);
    let at = pos(&d.w, d.a);
    walk(&mut d.w, d.b, at.x, at.z + 6000);
    let used = |d: &mut Duel, yaw: i32| {
        d.run(1);
        let command = wish(&d.w, 0, (yaw, 0), 0, 0);
        d.act(d.a, command).unwrap();
        let done = d.act(d.a, PlayerCommand::UseSkill {});
        d.events.clear();
        d.run(40);
        (done, std::mem::take(&mut d.events))
    };
    assert_eq!(d.act(d.a, PlayerCommand::UseSkill {}), Err(Refusal::NotPossibleHere {}), "no weapon in the hand");
    d.act(d.a, PlayerCommand::Draw {}).unwrap();
    d.act(d.b, PlayerCommand::Draw {}).unwrap();
    d.run(150);
    let (done, events) = used(&mut d, 0);
    done.unwrap();
    assert!(events.iter().any(|e| matches!(e, Event::Struck { who, .. } if *who == d.b)), "{events:?}");
    let life = d.life(d.b);
    assert!(life < 100_000 && life > 50_000, "{life}");
    // to the side of where the body faces, on either side
    let ready = d.w.sections();
    for side in [-1500, 1500] {
        let mut d = Duel {
            w: World::from_sections(d.w.content().clone(), d.w.map().clone(), &ready).unwrap(),
            a: d.a,
            b: d.b,
            events: vec![],
        };
        d.run(30 * 60);
        d.act(d.b, PlayerCommand::Sheathe {}).unwrap();
        d.run(60);
        let at = pos(&d.w, d.a);
        walk(&mut d.w, d.b, at.x + side, at.z + 5000);
        let (done, events) = used(&mut d, side.signum() * 16_700);
        done.unwrap();
        assert!(events.iter().any(|e| matches!(e, Event::Struck { who, .. } if *who == d.b)), "{side}: {events:?}");
    }
    // the throw rests: the same key is a cry
    d.strike(Some((LEFT, 0)));
    let tired = breath(&d, d.a);
    assert!(tired < 100_000);
    used(&mut d, 0).0.unwrap();
    assert_eq!(breath(&d, d.a), 100_000);
    assert_eq!(used(&mut d, 0).0, Err(Refusal::Busy {}));
    d.run(30 * 60);
    assert_eq!(used(&mut d, 0).0, Ok(()), "the throw is back before the cry");
}

#[test]
fn a_blow_stopped_in_time_gives_breath() {
    let parried = |skills: &[&str]| {
        let mut d = skilled_duel(&[], skills);
        d.act(d.a, PlayerCommand::Draw {}).unwrap();
        d.act(d.b, PlayerCommand::Draw {}).unwrap();
        d.run(60);
        let ready = d.w.sections();
        // the blade is beaten away at another moment each time, until it is the right one
        for beat in (22..100).step_by(3) {
            d.w = World::from_sections(d.w.content().clone(), d.w.map().clone(), &ready).unwrap();
            for n in 0..110 {
                let command = wish(&d.w, 0, LEFT, if n < 20 { POWER } else { 0 }, 0);
                d.act(d.a, command).unwrap();
                let buttons = if (beat..beat + 3).contains(&n) { BRACE | POWER } else { BRACE };
                let command = wish(&d.w, SOUTH, (70_000, 30_000), buttons, 0);
                d.act(d.b, command).unwrap();
                let before = d.w.fights().fighter(d.b).map(|f| f.stamina);
                d.events.clear();
                d.run(1);
                if d.events.iter().any(|e| matches!(e, Event::Blocked { parry: true, .. })) {
                    return (before.unwrap(), breath(&d, d.b));
                }
            }
        }
        panic!("no parry");
    };
    let (before, plain) = parried(&[]);
    let (same, more) = parried(&["answering_blade"]);
    assert_eq!(before, same);
    assert!(more == 100_000 || more >= plain + 30_000, "{plain} {more}");
}
