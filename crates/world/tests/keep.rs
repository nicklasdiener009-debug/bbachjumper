//! Plates, habits, tools and scars, docs/plan/GEAR.md package B, each with two players.

mod common;

use common::*;
use ff_api::*;
use ff_base::Pos;
use ff_combat::{Tuned, POWER};
use ff_content::{Content, Habit, Stat};
use ff_world::{Piece, World};

const SOUTH: u16 = 32_768;
const LEFT: (i32, i32) = (-70_000, 30_000);

/// `g.me` to the south of `bo`, who is of the other team and faces them. Everything wounds.
fn duel(change: impl FnOnce(&mut Content)) -> (Game, PlayerId) {
    let mut c = easy_content(true);
    c.balance.insert("fight_wounds_at_home".into(), 1);
    change(&mut c);
    let mut g = Game::new(c);
    let bo = g.join("Bo", 1);
    (g, bo)
}

fn conjure(g: &mut Game, who: PlayerId, items: &[&str]) {
    for id in items {
        let recipe = g.recipe(&format!("~{id}"));
        g.try_as(who, PlayerCommand::CraftByHand { recipe, times: 1 }).unwrap();
        g.run(5);
    }
}

fn keep(act: KeepAct) -> PlayerCommand {
    PlayerCommand::Gear { act: GearAct::Keep { act } }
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

/// `g.me` takes a sword, comes near and strikes once. All that happened.
fn strike(g: &mut Game, bo: PlayerId) -> Vec<(Audience, Event)> {
    let at = pos(&g.w, g.me);
    if !g.w.fights().is_armed(bo) {
        walk(&mut g.w, bo, at.x, at.z + 1100);
    }
    if !g.w.fights().is_armed(g.me) {
        g.act(PlayerCommand::Draw {});
        g.run(60);
    }
    g.w.take_events();
    let mut all = vec![];
    for n in 0..110 {
        let command = PlayerCommand::Fight {
            seen: g.w.step() + 1,
            yaw: LEFT.0,
            pitch: LEFT.1,
            turn: 0,
            reach: 0,
            buttons: if n < 20 { POWER } else { 0 },
            right: Axis::new(0),
            forward: Axis::new(0),
        };
        g.act(command);
        g.w.advance();
        all.extend(g.w.take_events_with_audience());
    }
    let _ = SOUTH;
    all
}

fn plates_lost(events: &[(Audience, Event)]) -> Vec<(Audience, u8, u8)> {
    let lost = |(to, e): &(Audience, Event)| match e {
        Event::Gear { sign: GearSign::Keep { sign: KeepSign::PlateLost { part, plate } }, .. } => {
            Some((to.clone(), *part, *plate))
        }
        _ => None,
    };
    events.iter().filter_map(lost).collect()
}

fn gone(w: &World, who: PlayerId) -> u32 {
    w.pieces(who).iter().map(|p| p.works.lost.count_ones()).sum()
}

#[test]
fn a_plate_falls_is_seen_survives_a_save_and_is_put_back() {
    let (mut g, bo) = duel(|c| {
        c.balance.insert("gear_plate_tears_pct".into(), 1);
    });
    let me = g.me;
    conjure(&mut g, bo, &["padded_cap", "riveted_shirt", "riveted_hose"]);
    let worn = GearCode([0, 1, 2, 2, 0]);
    g.try_as(bo, PlayerCommand::Equip { gear: worn }).unwrap();
    let whole = g.w.fights().gear(bo).tuned;
    let events = strike(&mut g, bo);
    let lost = plates_lost(&events);
    assert_eq!(lost.len(), 1, "{events:?}");
    assert!(matches!(lost[0].0, Audience::Place { .. }), "whoever is near sees it");
    assert_eq!(gone(&g.w, bo), 1);
    let bare = g.w.fights().gear(bo).tuned;
    assert!(bare != whole, "it lets more through: {bare:?}");
    assert_eq!(g.w.fights().gear(me).tuned, Tuned::default());

    let mut again = loaded(&g.w, &g.w.sections()).unwrap();
    assert!(again.sections() == g.w.sections());
    assert_eq!((gone(&again, bo), again.fights().gear(bo)), (1, g.w.fights().gear(bo)));
    (0..100).for_each(|_| again.advance());

    let piece: Piece = *g.w.pieces(bo).iter().find(|p| p.works.lost > 0).unwrap();
    let plate = piece.works.lost.trailing_zeros() as u8;
    let put = keep(KeepAct::Plate { piece: piece.works.tag, plate });
    // not while in a fight
    assert_eq!(g.try_as(bo, put.clone()), Err(Refusal::Busy {}));
    g.act(PlayerCommand::Sheathe {});
    g.run(1200);
    let wrong = keep(KeepAct::Plate { piece: piece.works.tag, plate: plate + 1 });
    assert_eq!(g.try_as(bo, wrong), Err(Refusal::Invalid {}));
    assert_eq!(g.try_as(me, put.clone()), Err(Refusal::NoSuchThing {}), "not somebody else's");
    assert_eq!(g.try_as(bo, put.clone()), Err(Refusal::NotEnoughItems {}));
    conjure(&mut g, bo, &["iron_strap", "linen_cloth", "linen_thread"]);
    g.try_as(bo, put).unwrap();
    assert_eq!(gone(&g.w, bo), 0);
    assert_eq!(g.w.fights().gear(bo).tuned, whole);
    g.assert_balanced();
}

#[test]
fn a_habit_grows_is_told_and_an_old_piece_starts_at_nothing() {
    let (mut g, bo) = duel(|c| {
        let levels = &mut c.gear.habits.get_mut(&Habit::Cutting).unwrap();
        levels[0].at = 2;
    });
    let me = g.me;
    conjure(&mut g, me, &["fine_longsword"]);
    g.act(PlayerCommand::Equip { gear: GearCode([0; 5]) });
    g.act(PlayerCommand::Draw {});
    g.run(60);
    assert!(g.w.pieces(me).iter().all(|p| p.works.past == Default::default()), "a new one has done nothing");
    let cutting = |w: &World| w.pieces(me)[0].works.past.habits[0];
    let first = strike(&mut g, bo);
    assert_eq!(cutting(&g.w), (Habit::Cutting as u8, 1));
    let grown = |events: &[(Audience, Event)]| {
        events.iter().any(|(to, e)| {
            *to == Audience::Player { player: me }
                && matches!(e, Event::Gear { sign: GearSign::Keep { sign: KeepSign::Grown { level: 1, .. } }, .. })
        })
    };
    assert!(!grown(&first));
    assert!(grown(&strike(&mut g, bo)), "the second blow is told");
    assert!(g.w.fights().gear(me).tuned.get(Stat::Harm) > 0);
}

/// What a piece has learned: a weaker habit is worn off before it gives way to a stronger one.
#[test]
fn a_new_habit_pushes_out_the_weakest() {
    let mut past = ff_content::Past::default();
    for (habit, times) in [(Habit::Cutting, 5), (Habit::Bearing, 4), (Habit::Parrying, 1)] {
        past.used(habit, times);
    }
    past.used(Habit::Travelling, 3);
    assert_eq!(past.habits[2], (Habit::Travelling as u8, 3));
}

#[test]
fn the_fallen_lose_a_piece_once_and_half_of_what_it_learned() {
    let (mut g, bo) = duel(|_| ());
    let me = g.me;
    conjure(&mut g, bo, &["riveted_shirt"]);
    conjure(&mut g, me, &["fine_longsword"]);
    g.try_as(bo, PlayerCommand::Equip { gear: GearCode([0, 0, 2, 0, 0]) }).unwrap();
    g.act(PlayerCommand::Equip { gear: GearCode([0; 5]) });
    let mut uses = 0;
    for _ in 0..30 {
        if g.w.pieces(bo).is_empty() {
            break;
        }
        uses = g.w.pieces(bo)[0].works.past.habits[0].1;
        strike(&mut g, bo);
    }
    let shirts: Vec<Piece> = g.w.pieces(me).iter().filter(|p| p.item == g.item("riveted_shirt")).copied().collect();
    assert_eq!((shirts.len(), g.w.pieces(bo).len()), (1, 0), "it goes over once");
    let past = shirts[0].works.past;
    assert_eq!(past.hands, 1);
    // the blow that struck them down may have counted too, or not
    assert!(uses >= 2 && (uses / 2..=uses.div_ceil(2)).contains(&past.habits[0].1), "{uses} became {past:?}");
}

#[test]
fn a_tool_is_a_piece_that_gathers_faster_and_learns() {
    let (mut g, bo) = duel(|c| {
        c.gear.habits.get_mut(&Habit::Mining).unwrap()[0].at = 3;
        c.balance.insert("tools_needed".into(), 1);
    });
    let me = g.me;
    let ore = g.item("iron_ore");
    let (deposit, at) = g.deposit(ore).unwrap();
    g.walk(at.x, at.z);
    let gathered = |g: &mut Game| {
        g.act(PlayerCommand::Mine { deposit });
        let before = g.has("iron_ore");
        g.run(600);
        let got = g.has("iron_ore") - before;
        g.act(stand());
        got
    };
    conjure(&mut g, me, &["iron_pick"]);
    let by_iron = gathered(&mut g);
    conjure(&mut g, me, &["miners_pick"]);
    let pick = g.item("miners_pick");
    let make = CraftAct::Make { item: pick, base: 0, parts: vec![], work: [85, 128, 128, 128, 128, 128] };
    g.act(PlayerCommand::Gear { act: GearAct::Craft { act: make } });
    assert_eq!(g.w.wears(me).iter().map(|(place, _)| *place).collect::<Vec<_>>(), [8]);
    let fresh = g.w.pieces(me)[0];
    let with_pick = gathered(&mut g);
    assert!(with_pick > by_iron, "{with_pick} against {by_iron}");
    let used = g.w.pieces(me)[0];
    assert_eq!(used.works.past.habits[0], (Habit::Mining as u8, with_pick as u16));
    assert!(used.left < fresh.left, "a tool wears");
    assert!(g.w.fights().gear(me).tuned.get(Stat::Harm) < 0, "and is worse at fighting");
    assert!(g.w.pieces(bo).is_empty() && g.w.fights().gear(bo).tuned == Tuned::default());
    assert!(loaded(&g.w, &g.w.sections()).unwrap().sections() == g.w.sections());
    g.assert_balanced();
}

#[test]
fn a_mended_piece_is_scarred_and_easier_to_mend() {
    let (mut g, bo) = duel(|_| ());
    let me = g.me;
    conjure(&mut g, me, &["fine_longsword"]);
    g.act(PlayerCommand::Equip { gear: GearCode([0; 5]) });
    strike(&mut g, bo);
    g.act(PlayerCommand::Sheathe {});
    g.run(1200);
    let sword = g.w.pieces(me)[0];
    assert_eq!(sword.left, 59);
    conjure(&mut g, me, &["steel_bar", "timber_beam", "leather", "plank", "oak_log"]);
    g.act(keep(KeepAct::Mend { piece: sword.works.tag }));
    let mended = g.w.pieces(me)[0];
    assert_eq!((mended.works.past.mends, mended.left), (1, 57), "never quite as whole again");
    let sum = g.w.fights().sum(me).unwrap();
    let scarred = g.w.content().gear.traits.iter().position(|t| t.id == "scarred").unwrap();
    assert!(sum.traits[scarred] > 0, "{sum:?}");
    let again = g.attempt(keep(KeepAct::Mend { piece: sword.works.tag }));
    assert_eq!(again, Err(Refusal::NotPossibleHere {}), "nothing is worn off");
    g.assert_balanced();
}
