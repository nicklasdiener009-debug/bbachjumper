//! A fight through the server: two players, each on their own connection, and what both are told about it.

use crate::common::*;
use crate::raw::Raw;
use ff_api::*;
use ff_combat::{Fighter, BRACE, POWER};
use ff_protocol::{Answer, Blade, ClientMessage, OwnFighter, ServerMessage, Swing, SwordDoing, LAST_MOVES};
use ff_server::Options;

/// Somebody who sends one swing a step, each repeated as the real client does.
struct Sword {
    raw: Raw,
    id: PlayerId,
    sent: Vec<Swing>,
    /// 1 for thrusts.
    reach: i8,
}

impl Sword {
    fn join(s: &mut Stage, name: &str, team: u16) -> Self {
        let raw = Raw::join(s, name, team);
        let id = s.server().game().person(name).unwrap().player;
        Self { raw, id, sent: vec![], reach: 0 }
    }

    /// The newest thing that was said about swords here.
    fn told(&self) -> Option<(u64, u32, Option<OwnFighter>, Vec<Blade>)> {
        self.raw.heard.iter().rev().find_map(|m| match m {
            ServerMessage::Fighters { step, your_move, you, list, .. } => {
                Some((*step, *your_move, *you, list.to_vec()))
            }
            _ => None,
        })
    }

    fn health(&self) -> Option<(u8, Option<u64>)> {
        self.raw.heard.iter().rev().find_map(|m| match m {
            ServerMessage::Health { life, lies, .. } => Some((*life, *lies)),
            _ => None,
        })
    }

    fn heard(&self, so: impl Fn(&Event) -> bool) -> bool {
        self.raw.heard.iter().any(|m| matches!(m, ServerMessage::Events { list } if list.iter().any(&so)))
    }

    /// Looks at the other one, and goes on until they are an arm and a sword apart.
    fn swing(&mut self, s: &Stage, other: PlayerId, (yaw, pitch): (i32, i32), buttons: u8) {
        let world = &s.server().game().world;
        let at = |id| world.players().get(id).unwrap().pos;
        let (me, them) = (at(self.id), at(other));
        let (east, north) = (f64::from(them.x - me.x), f64::from(them.z - me.z));
        let turn = (east.atan2(north) / std::f64::consts::TAU * 65_536.0).round() as i32 as u16;
        let forward = if east.hypot(north) > 1150.0 { 127 } else { 0 };
        let seen = self.told().map_or(0, |t| t.0);
        let number = self.sent.len() as u32 + 1;
        self.sent.push(Swing { number, seen, yaw, pitch, turn, reach: self.reach, buttons, right: 0, forward });
        let list = self.sent[self.sent.len().saturating_sub(LAST_MOVES)..].to_vec();
        self.raw.say(&ClientMessage::Swings { list });
    }
}

const REST: (i32, i32) = (0, 50_000);
/// Far out to the left.
const LEFT: (i32, i32) = (-60_000, 40_000);

fn both(s: &mut Stage, a: &mut Sword, b: &mut Sword, one: ((i32, i32), u8), two: ((i32, i32), u8)) {
    a.swing(s, b.id, one.0, one.1);
    b.swing(s, a.id, two.0, two.1);
    s.frame();
    a.raw.poll();
    b.raw.poll();
}

/// Ada and Eve of two teams, with their swords drawn and within reach.
fn duel(name: &str) -> (Stage, Sword, Sword) {
    let mut content = easy_content();
    content.balance.insert("fight_wounds_at_home".into(), 1);
    content.balance.insert("fight_weapons_are_made".into(), 0);
    let mut s = Stage::with(name, FAST, content).on_the_clock();
    let (mut a, mut b) = (Sword::join(&mut s, "Ada", 0), Sword::join(&mut s, "Eve", 2));
    a.raw.command(1, PlayerCommand::Draw {});
    b.raw.command(1, PlayerCommand::Draw {});
    for _ in 0..3000 {
        both(&mut s, &mut a, &mut b, (REST, 0), (REST, 0));
        let world = &s.server().game().world;
        let at = |id| world.players().get(id).unwrap().pos;
        if at(a.id).distance(at(b.id)) < 1250 && world.fights().is_armed(a.id) && world.fights().is_armed(b.id) {
            return (s, a, b);
        }
    }
    panic!("they never met");
}

#[test]
fn a_duel_through_the_server() {
    let (mut s, mut a, mut b) = duel("duel");
    for one in [&mut a, &mut b] {
        one.raw.until(&mut s, "answer", |r| r.answer(1).is_some());
        assert_eq!(one.raw.answer(1), Some(Answer::Done {}));
    }

    // What each is told is what is so: all of the own fighter, and what can be seen of the other.
    let (mut same, mut wound_up) = (0, false);
    for n in 0..400 {
        let strikes = if n % 130 < 20 { POWER } else { 0 };
        both(&mut s, &mut a, &mut b, (LEFT, strikes), (REST, 0));
        let game = s.server().game();
        for (me, other) in [(&a, &b), (&b, &a)] {
            let (step, your_move, you, list) = me.told().unwrap();
            assert!(your_move <= me.sent.len() as u32 && your_move + 30 > me.sent.len() as u32);
            assert_eq!(list.iter().map(|b| b.player).collect::<Vec<_>>(), [other.id]);
            wound_up |= matches!(list[0].doing, SwordDoing::WindsUp { stab: false, steps: 15.. });
            if step != game.world.step() {
                continue;
            }
            let group = &game.world.fights().groups()[0];
            let there = |id| -> Fighter { *game.world.fights().fighter(id).unwrap() };
            assert_eq!(you, Some(OwnFighter { middle: group.field.middle, fighter: there(me.id) }));
            let (pos, turn) = group.field.stands(&there(other.id));
            assert_eq!((list[0].pos, list[0].turn), (pos, turn));
            same += 1;
        }
    }
    assert!(same > 50 && wound_up, "{same}");
    assert!(a.heard(|e| matches!(e, Event::Struck { .. })) && b.heard(|e| matches!(e, Event::Struck { .. })));
    let (life, lies) = b.health().unwrap();
    assert!((1..100).contains(&life) && lies.is_none() && a.health().is_none(), "{life}");

    // A server that ended without a word knows it all again: the swords, the wounds and every blow under way.
    while !s.server().game().world.step().is_multiple_of(ff_base::STEPS_PER_TICK) {
        s.frame();
    }
    // the last buttons are let go of, as for anybody who has left
    let fights = |s: &Stage| {
        let fights = s.server().game().world.fights();
        [a.id, b.id].map(|id| (fights.fighter(id).copied(), fights.hurt(id).cloned(), fights.is_armed(id)))
    };
    let before = fights(&s);
    drop(s.server.take());
    s.start(Options { new: None, ..open() });
    assert!(fights(&s) == before && before[0].2);
}

/// A guard that is held against the blow reaches the server and holds.
#[test]
fn a_guard_travels_too() {
    let (mut s, mut a, mut b) = duel("guard");
    for n in 0..260 {
        let strikes = if n % 130 < 20 { POWER } else { 0 };
        // the blow comes from the striker's left, and that is right for whoever looks at them
        both(&mut s, &mut a, &mut b, (LEFT, strikes), ((-LEFT.0, LEFT.1), BRACE));
    }
    assert!(a.heard(|e| matches!(e, Event::Blocked { parry: false, .. })));
    assert!(b.health().is_none(), "{:?}", b.health());
    assert!(matches!(a.told().unwrap().3[0].doing, SwordDoing::Guards {}));
}

/// Swings without a sword are steps, and a fight can't be had on the channel of the other commands.
#[test]
fn without_a_sword_one_walks() {
    let mut s = Stage::new("unarmed", FAST).on_the_clock();
    let (mut a, b) = (Sword::join(&mut s, "Ada", 0), Sword::join(&mut s, "Eve", 2));
    let at = |s: &Stage, id| s.server().game().world.players().get(id).unwrap().pos;
    let start = at(&s, a.id).distance(at(&s, b.id));
    for _ in 0..60 {
        a.swing(&s, b.id, LEFT, POWER);
        s.frame();
        a.raw.poll();
    }
    assert!(at(&s, a.id).distance(at(&s, b.id)) + 300 < start || start < 1300);
    assert!(s.server().game().world.fights().groups().is_empty() && a.told().is_none());
}

/// Somebody who sends hundreds of swings a second fights no faster than anybody else, and the log grows no faster.
#[test]
fn a_flood_of_swings_is_one_a_step() {
    let mut s = Stage::new("flood", FAST).on_the_clock();
    let (mut a, b) = (Sword::join(&mut s, "Ada", 0), Sword::join(&mut s, "Eve", 2));
    a.raw.command(1, PlayerCommand::Draw {});
    a.raw.until(&mut s, "a sword", |r| r.answer(1).is_some());
    let at = |s: &Stage| s.server().game().world.players().get(a.id).unwrap().pos;
    let (start, from, before) = (at(&s), s.server().game().world.step(), s.folder.bytes());
    let mut number = 0;
    for _ in 0..240 {
        // more than this, and the connection is ended
        for _ in 0..3 {
            let list = (1..=LAST_MOVES as u32).map(|n| Swing {
                number: number + n,
                seen: u64::from(number),
                yaw: number as i32,
                pitch: 0,
                turn: 32_768,
                reach: 0,
                buttons: 0,
                right: 0,
                forward: 127,
            });
            a.raw.say(&ClientMessage::Swings { list: list.collect() });
            number += LAST_MOVES as u32;
        }
        s.frame();
        a.raw.poll();
    }
    let steps = s.server().game().world.step() - from;
    let gone = at(&s).distance(start);
    assert!(gone > 1000 && gone <= steps * 116, "{gone} mm in {steps} steps");
    // one entry has about 30 bytes, and every step a few for itself
    let grown = s.folder.bytes() - before;
    assert!(grown < steps * 60, "{grown} bytes in {steps} steps");
    assert!(!a.raw.over && b.told().is_none());
}

/// Two players over the line, where nobody is given a weapon: each makes one of other parts, both see what the other has,
/// and they fight with them.
#[test]
fn two_fight_with_what_they_have_made() {
    use ff_combat::{Parts, FINE, FISTS};
    let mut content = easy_content();
    content.balance.insert("fight_weapons_are_made".into(), 1);
    content.balance.insert("fight_wounds_at_home".into(), 1);
    let mut s = Stage::with("made", FAST, content).on_the_clock();
    let (mut a, mut b) = (Sword::join(&mut s, "Ada", 0), Sword::join(&mut s, "Eve", 2));
    let gear = |one: &Sword| {
        one.raw.heard.iter().rev().find_map(|m| match m {
            ServerMessage::Gear { gear } => Some(*gear),
            _ => None,
        })
    };
    // a long sword of pine on birch against an axe of gold on iron, with sky wire and a silver counterweight
    let made = [
        (0, Parts { head: 13, grip: 2, haft: 5, ..Parts::default() }),
        (1, Parts { head: 11, grip: 1, haft: 2, wrap: 7, fitting: 1, metal: 6 }),
    ];
    // and one smiths better than the other
    let works = [[85, 128, 128, 128, 128, 128], [0; 6]];
    for ((one, (weapon, parts)), work) in [&mut a, &mut b].into_iter().zip(made).zip(works) {
        one.raw.command(1, PlayerCommand::Equip { gear: [0; 4].into() });
        let cost = ff_combat::forge_cost(s.server().game().world.content(), weapon, parts).unwrap();
        let after = 2 + cost.len() as u32;
        for (n, (item, _)) in (2..).zip(cost) {
            let content = s.server().game().world.content().clone();
            let recipe = content.find_recipe(&format!("~{}", content.item(item).unwrap().id)).unwrap();
            one.raw.command(n, PlayerCommand::CraftByHand { recipe, times: 1 });
        }
        one.raw.until(&mut s, "bare hands", |r| r.answer(1).is_some());
        assert_eq!(one.raw.answer(1), Some(Answer::Refused { why: Refusal::NotEnoughItems {} }));
        assert_eq!(gear(one), Some([FISTS, 0, 0, 0].into()));
        for _ in 0..30 {
            s.frame();
        }
        one.raw.command(after, PlayerCommand::Forge { what: weapon, parts: parts.packed(), work });
        one.raw.until(&mut s, "a weapon", |r| r.answer(after).is_some());
        assert_eq!(one.raw.answer(after), Some(Answer::Done {}));
        assert_eq!(gear(one), Some(ff_api::GearCode([(weapon | FINE).into(), 0, 0, 0, parts.packed()])));
        let world = &s.server().game().world;
        let [piece] = world.pieces(one.id) else { panic!() };
        let plain = ff_combat::full_wear(world.content(), piece.item, parts.packed());
        assert_eq!(piece.left, if work[0] == 0 { plain } else { plain * 14 / 10 });
    }
    a.raw.command(5, PlayerCommand::Draw {});
    // her axe is of two goods more
    b.raw.command(7, PlayerCommand::Draw {});
    // each strikes in turn until both have been hit
    let mut struck = [false; 2];
    for n in 0..60 * 60 {
        let turn = n / 130 % 2;
        let strikes = |who| if turn == who && n % 130 < 20 { POWER } else { 0 };
        both(&mut s, &mut a, &mut b, (LEFT, strikes(0)), (LEFT, strikes(1)));
        let fights = s.server().game().world.fights();
        struck = [struck[0] || fights.hurt(a.id).is_some(), struck[1] || fights.hurt(b.id).is_some()];
        if struck == [true; 2] {
            break;
        }
    }
    assert_eq!(struck, [true; 2]);
    assert_eq!((Some(a.told().unwrap().3[0].gear), Some(b.told().unwrap().3[0].gear)), (gear(&b), gear(&a)));
    // what has struck is a little more worn, and each is told of their own
    for ((one, (_, parts)), work) in [&a, &b].into_iter().zip(made).zip(works) {
        let world = &s.server().game().world;
        let [piece] = world.pieces(one.id) else { panic!() };
        assert!(piece.parts == parts.packed());
        let good = ff_combat::good_work(world.content(), work);
        assert!(piece.left < ff_combat::most_wear(world.content(), piece.item, parts.packed(), good));
    }
}

#[test]
fn what_each_chose_reaches_both_and_stays() {
    let mut s = Stage::with("gear", FAST, easy_content()).on_the_clock();
    let (mut a, mut b) = (Sword::join(&mut s, "Ada", 0), Sword::join(&mut s, "Eve", 2));
    let axe_in_plate = ff_api::GearCode::from([1, 3, 3, 3]);
    // Ada makes three pieces of plate
    for (n, piece) in ["~plate_helm", "~plate_breast", "~plate_legs"].into_iter().enumerate() {
        let recipe = s.server().game().world.content().find_recipe(piece).unwrap();
        a.raw.command(1 + n as u32, PlayerCommand::CraftByHand { recipe, times: 1 });
    }
    for _ in 0..30 {
        s.frame();
    }
    a.raw.command(4, PlayerCommand::Equip { gear: axe_in_plate });
    a.raw.command(5, PlayerCommand::Draw {});
    a.raw.command(6, PlayerCommand::Equip { gear: [2, 0, 0, 0].into() });
    a.raw.until(&mut s, "answers", |r| r.answer(6).is_some());
    assert_eq!(a.raw.answer(4), Some(Answer::Done {}));
    // not with a sword drawn
    assert_eq!(a.raw.answer(6), Some(Answer::Refused { why: Refusal::Busy {} }));
    // three pieces of her own, and nobody else is told of them
    let pieces = |one: &Sword| {
        one.raw.heard.iter().rev().find_map(|m| match m {
            ServerMessage::Pieces { list } => Some(list.iter().map(|p| (p.maker, p.left)).collect::<Vec<_>>()),
            _ => None,
        })
    };
    let team = s.server().game().world.players().get(a.id).unwrap().team;
    assert_eq!((pieces(&a), pieces(&b)), (Some(vec![(team, 30); 3]), None));
    let gear = |one: &Sword| {
        one.raw.heard.iter().rev().find_map(|m| match m {
            ServerMessage::Gear { gear } => Some(*gear),
            _ => None,
        })
    };
    assert_eq!((gear(&a), gear(&b)), (Some(axe_in_plate), None));

    b.raw.command(1, PlayerCommand::Draw {});
    for _ in 0..200 {
        both(&mut s, &mut a, &mut b, (REST, 0), (REST, 0));
    }
    assert_eq!(b.told().unwrap().3[0].gear, axe_in_plate);
    let fighter = *s.server().game().world.fights().fighter(a.id).unwrap();
    assert_eq!(fighter.gear.code(), axe_in_plate);

    // a server that starts again knows it, also the fighter in the middle of the fight
    while !s.server().game().world.step().is_multiple_of(ff_base::STEPS_PER_TICK) {
        s.frame();
    }
    drop(s.server.take());
    s.start(Options { new: None, ..open() });
    let world = &s.server().game().world;
    assert_eq!(world.fights().gear(a.id).code(), axe_in_plate);
    assert_eq!(world.fights().fighter(a.id).unwrap().gear.code(), axe_in_plate);
    assert_eq!(world.pieces(a.id).len(), 3);
}

#[test]
fn an_arrow_is_told_to_both() {
    let mut content = easy_content();
    content.balance.insert("fight_wounds_at_home".into(), 1);
    content.balance.insert("fight_weapons_are_made".into(), 0);
    let mut s = Stage::with("bow", FAST, content).on_the_clock();
    let (mut a, mut b) = (Sword::join(&mut s, "Ada", 0), Sword::join(&mut s, "Eve", 2));
    let arrows = s.server().game().world.content().find_recipe("~arrow").unwrap();
    a.raw.command(1, PlayerCommand::CraftByHand { recipe: arrows, times: 1 });
    for _ in 0..30 {
        s.frame();
    }
    a.raw.command(2, PlayerCommand::Equip { gear: [ff_combat::BOW, 0, 0, 0].into() });
    a.raw.command(3, PlayerCommand::Draw {});
    b.raw.command(1, PlayerCommand::Draw {});
    // both walk towards each other, then Ada draws the bow and lets go
    for n in 0..3000 {
        let world = &s.server().game().world;
        let at = |id| world.players().get(id).unwrap().pos;
        let near = at(a.id).distance(at(b.id)) < 6000 && world.fights().is_armed(a.id);
        let buttons = if near && n % 150 < 100 { POWER } else { 0 };
        both(&mut s, &mut a, &mut b, ((0, 0), buttons), (REST, 0));
        if b.heard(|e| matches!(e, Event::Struck { .. })) {
            break;
        }
    }
    for one in [&a, &b] {
        assert!(one.heard(|e| matches!(e, Event::Loosed { by, .. } if *by == a.id)));
        assert!(one.heard(|e| matches!(e, Event::ArrowStopped { by, .. } if *by == a.id)));
        assert!(one.heard(|e| matches!(e, Event::Struck { by, who, .. } if (*by, *who) == (a.id, b.id))));
    }
}

#[test]
fn a_spell_is_seen_coming_by_both() {
    let mut content = easy_content();
    content.balance.insert("fight_wounds_at_home".into(), 1);
    content.balance.insert("fight_weapons_are_made".into(), 0);
    content.balance.insert("fight_gale_salt".into(), 0);
    let mut s = Stage::with("sorcery", FAST, content).on_the_clock();
    let (mut a, mut b) = (Sword::join(&mut s, "Ada", 0), Sword::join(&mut s, "Eve", 2));
    a.raw.command(1, PlayerCommand::Equip { gear: [ff_combat::GALE, 0, 0, 0].into() });
    a.raw.command(2, PlayerCommand::Draw {});
    b.raw.command(1, PlayerCommand::Draw {});
    // both walk towards each other, then Ada calls a spell onto the ground before Eve
    for n in 0..3000 {
        let world = &s.server().game().world;
        let at = |id| world.players().get(id).unwrap().pos;
        let near = at(a.id).distance(at(b.id)) < 6000 && world.fights().is_armed(a.id);
        let buttons = if near && n % 200 < 90 { POWER } else { 0 };
        both(&mut s, &mut a, &mut b, ((0, -14_000), buttons), (REST, 0));
        if b.heard(|e| matches!(e, Event::Struck { .. })) {
            break;
        }
    }
    for one in [&a, &b] {
        assert!(one.heard(|e| matches!(e, Event::Chanting { by, .. } if *by == a.id)));
        assert!(one.heard(|e| matches!(e, Event::SpellAimed { by, spell: 0, .. } if *by == a.id)));
        assert!(one.heard(|e| matches!(e, Event::SpellBurst { by, .. } if *by == a.id)));
        assert!(one.heard(|e| matches!(e, Event::Struck { by, who, .. } if (*by, *who) == (a.id, b.id))));
    }
}

/// One holds a guard that would stop any blow; a grab of bare fists goes past it. Both screens show who has hold of whom.
#[test]
fn a_grab_takes_hold_of_a_guard_and_both_see_it() {
    let mut content = easy_content();
    content.balance.insert("fight_wounds_at_home".into(), 1);
    content.balance.insert("fight_weapons_are_made".into(), 0);
    let mut s = Stage::with("grab", FAST, content).on_the_clock();
    let (mut a, mut b) = (Sword::join(&mut s, "Ada", 0), Sword::join(&mut s, "Eve", 2));
    a.raw.command(1, PlayerCommand::Equip { gear: [ff_combat::FISTS, 0, 0, 0].into() });
    a.raw.command(2, PlayerCommand::Draw {});
    b.raw.command(1, PlayerCommand::Draw {});
    let mut held = false;
    for n in 0..4000 {
        let world = &s.server().game().world;
        let at = |id| world.players().get(id).unwrap().pos;
        let near = at(a.id).distance(at(b.id)) < 900 && world.fights().is_armed(a.id);
        let buttons = if near && n % 120 < 20 { POWER } else { 0 };
        a.reach = 1;
        both(&mut s, &mut a, &mut b, ((0, 95_000), buttons), ((0, 95_000), BRACE));
        held |= s.server().game().world.fights().fighter(b.id).is_some_and(|f| f.phase == ff_combat::HOLD);
        if held && b.heard(|e| matches!(e, Event::Struck { .. })) {
            break;
        }
    }
    assert!(held);
    for one in [&a, &b] {
        assert!(one.heard(|e| matches!(e, Event::Struck { by, who, .. } if (*by, *who) == (a.id, b.id))));
        assert!(!one.heard(|e| matches!(e, Event::Blocked { .. })));
    }
}
