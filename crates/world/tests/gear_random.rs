//! Two teams do anything at all with their gear, docs/plan/GEAR.md: nothing panics, what is refused changes nothing,
//! no goods come or go, and a save at any moment goes on as the world does.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, Rng};
use ff_content::{ItemId, Socket, Works};
use ff_world::World;
use std::collections::{BTreeMap, BTreeSet};

const SKILLS: [&str; 5] = ["second_nature", "good_mistake", "past_the_stop", "two_heads", "long_fuse"];

fn pick<T: Copy>(rng: &mut Rng, list: &[T]) -> Option<T> {
    (!list.is_empty()).then(|| list[rng.below(list.len() as u64) as usize])
}

/// A component for each socket, now and then none or one that doesn't belong there.
fn parts(w: &World, item: ItemId, rng: &mut Rng) -> Vec<u16> {
    let rules = &w.content().gear;
    let Some(pattern) = rules.pattern(item) else { return vec![rng.below(400) as u16] };
    let mut one = |s: &Socket| {
        let suits: Vec<u16> = rules.components.iter().filter(|c| c.suits(pattern, s)).map(|c| c.number).collect();
        let needed = ["brew", "fuse", "vessel"].contains(&s.takes.as_str());
        if s.skill.is_some() || s.takes == "flaw" || !needed && rng.below(2) == 0 {
            0
        } else {
            pick(rng, &suits).unwrap_or(0)
        }
    };
    let mut parts: Vec<u16> = pattern.sockets.iter().map(&mut one).collect();
    while parts.last() == Some(&0) {
        parts.pop();
    }
    parts
}

/// `home` is where they all stay about.
fn anything(w: &World, me: PlayerId, home: Pos, rng: &mut Rng) -> PlayerCommand {
    let c = w.content();
    let at = w.players().get(me).unwrap().pos;
    let far = |r: &mut Rng, mm: u64| r.below(2 * mm) as i32 - mm as i32;
    let tags: Vec<u16> = w.pieces(me).iter().map(|p| p.works.tag).collect();
    let piece = pick(rng, &tags).unwrap_or(rng.below(5) as u16);
    let near = Pos::new(at.x + far(rng, 9000), at.y + (rng.below(8) * 300) as i32, at.z + far(rng, 9000));
    let hostile = Pos::new(i32::MIN, i32::MAX, i32::MIN);
    let named = |id: &str| c.find_item(id).unwrap();
    let kinds: Vec<ItemId> = c.gear.patterns.iter().flat_map(|p| p.goods.iter().copied()).collect();
    let flask = named("flask");
    let mut things: Vec<EntityId> = w.building().all().map(|(e, _)| e).chain(w.parcels().keys().copied()).collect();
    things.extend(w.players().all().map(|(id, _)| EntityId(CARRIED_MATES + id.0)));
    things.extend([EntityId(0), EntityId(PILES), EntityId(u32::MAX)]);
    let entity = pick(rng, &things).unwrap();
    let vat = w.building().all().map(|(e, _)| e).next().unwrap();
    let act = match rng.below(32) {
        0 | 1 => {
            let item = pick(rng, &kinds).unwrap();
            let tool = c.made(item, 0).is_some();
            let base = match rng.below(4) {
                0 => rng.below(1 << 23) as u32,
                _ if tool => rng.below(1 << 13) as u32,
                _ => rng.below(2) as u32,
            };
            let work = std::array::from_fn(|_| rng.below(256) as u8);
            GearAct::Craft { act: CraftAct::Make { item, base, parts: parts(w, item, rng), work } }
        }
        2 => {
            let numbers: Vec<u16> = c.gear.components.iter().map(|c| c.number).chain([0, u16::MAX]).collect();
            let part = pick(rng, &numbers).unwrap();
            GearAct::Craft { act: CraftAct::Swap { piece, socket: rng.below(12) as u8, part } }
        }
        3 if rng.below(3) == 0 => {
            let (base, work) = (rng.below(1 << 13) as u32, std::array::from_fn(|_| rng.below(256) as u8));
            GearAct::Craft { act: CraftAct::Refit { piece, base, work } }
        }
        3 => GearAct::Craft { act: CraftAct::Wear { piece, on: rng.below(3) > 0 } },
        4 => GearAct::Keep { act: KeepAct::Plate { piece, plate: rng.below(9) as u8 } },
        5 => GearAct::Keep { act: KeepAct::Mend { piece } },
        6 | 7 => GearAct::Wind { act: WindAct::Begin { piece } },
        8 => GearAct::Wind { act: WindAct::Stop {} },
        9 => GearAct::Wind { act: WindAct::Loose { piece } },
        10 | 11 => {
            let head = pick(rng, &["arm_hook", "arm_claw", "arm_claw", "arm_drill", "nail"]).map(named);
            GearAct::Arm { act: ArmAct::Head { head: head.filter(|_| rng.below(8) > 0) } }
        }
        12 => GearAct::Arm { act: ArmAct::Hook { at: if rng.below(9) == 0 { hostile } else { near } } },
        13..=15 => GearAct::Arm { act: ArmAct::Claw { entity } },
        16 => GearAct::Arm { act: ArmAct::Drill { entity } },
        17 => GearAct::Arm { act: ArmAct::LetGo {} },
        18 => {
            let mix = (rng.below(6) > 0).then(|| Mix { parts: parts(w, flask, rng) });
            GearAct::Brew { act: BrewAct::Write { page: rng.below(3) as u8, name: "Mine".into(), mix } }
        }
        19 => {
            let page = (rng.below(6) > 0).then(|| rng.below(3) as u8);
            GearAct::Brew { act: BrewAct::Set { vat, page } }
        }
        20 => GearAct::Brew { act: BrewAct::Fill { vat, amount: 1 + rng.below(3) as u16 } },
        21 => GearAct::Brew { act: BrewAct::Throw { piece, yaw: far(rng, 90_000), pitch: i32::MIN } },
        22 => GearAct::Brew { act: BrewAct::Lay { piece } },
        23 => return if rng.below(6) == 0 { PlayerCommand::Draw {} } else { PlayerCommand::Sheathe {} },
        24 if rng.below(4) == 0 => {
            let fight = |buttons| PlayerCommand::Fight {
                seen: 0,
                yaw: 0,
                pitch: 0,
                turn: 0,
                reach: 0,
                buttons,
                right: Axis::new(0),
                forward: Axis::new(60),
            };
            return fight(1 << rng.below(4));
        }
        _ => {
            let back = |now: i32, home: i32, any: i32| {
                Axis::new(if now.abs_diff(home) > 2500 { (home - now).signum() * 100 } else { any } as i8)
            };
            let (right, forward) = (back(at.x, home.x, far(rng, 127)), back(at.z, home.z, far(rng, 127)));
            return PlayerCommand::Move { right, forward, turn: 0, jump: false, sprint: rng.below(2) == 0 };
        }
    };
    PlayerCommand::Gear { act }
}

fn a_game(seed: u64) -> BTreeMap<String, u32> {
    let mut c = easy_content(true);
    skilled(&mut c);
    let first = c.find_stage("settlement").unwrap();
    // only what goes into flasks is paid for, so that much comes about
    c.gear.components.iter_mut().for_each(|c| c.stage = first);
    c.gear.components.iter_mut().filter(|c| c.number < 300 || c.number > 349).for_each(|c| c.cost.clear());
    let clay = c.find_item("clay").unwrap();
    c.gear.components.iter_mut().filter(|c| !c.cost.is_empty()).for_each(|c| c.cost = vec![(clay, 1)]);
    let mut g = Game::new(c);
    let (bo, eve) = (g.join("Bo", 0), g.join("Eve", 1));
    let at = g.pos();
    g.conjure(&["braced_frame", "copper_foil", "brick_panel", "plank", "peg"]);
    let vat = g.place("blending_vat", at.x - 5000, at.z, 0);
    let chest = g.place("chest", at.x, at.z + 3000, 0);
    g.conjure(&["nail"]);
    g.act(PlayerCommand::Put { entity: chest, item: g.item("nail"), amount: 30 });
    [g.me, bo, eve].into_iter().for_each(|who| learns(&mut g.w, who, &SKILLS));
    let me = std::mem::replace(&mut g.me, eve);
    g.walk(at.x + 2000, at.z);
    g.me = me;

    let mut rng = Rng::new(seed, "gear");
    let mut done = BTreeMap::new();
    let goods = ["flask", "flask", "clay", "clay", "oak_log", "plank", "steel_bar"].map(|id| g.item(id));
    let mut twin: Option<World> = None;
    for n in 0..1500 {
        let who = pick(&mut rng, &[me, bo, eve]).unwrap();
        let command = match rng.below(5) {
            0 => {
                let item = pick(&mut rng, &goods).unwrap();
                let recipe = g.w.content().find_recipe(&format!("~{}", g.w.content().item(item).unwrap().id));
                let held = g.w.players().get(who).unwrap().bag.count(item);
                match recipe {
                    Some(recipe) if held == 0 => PlayerCommand::CraftByHand { recipe, times: 1 },
                    _ if rng.below(3) == 0 => PlayerCommand::DropItems { item, amount: held.max(1) },
                    _ => PlayerCommand::Put { entity: vat, item, amount: held.clamp(1, 20) },
                }
            }
            _ => anything(&g.w, who, Pos { x: at.x - 1000, ..at }, &mut rng),
        };
        // often what it takes is at hand
        let wants = match &command {
            PlayerCommand::Gear { act: GearAct::Arm { act: ArmAct::Head { head } } } => *head,
            PlayerCommand::Gear { act: GearAct::Craft { act: CraftAct::Make { item, .. } } } => Some(*item),
            _ => None,
        };
        let wants = wants.filter(|item| g.w.players().get(who).unwrap().bag.count(*item) == 0);
        let got = wants.map(|item| g.w.content().find_recipe(&format!("~{}", g.w.content().item(item).unwrap().id)));
        if let Some(recipe) = got.flatten() {
            let craft = Command::Player { player: who, command: PlayerCommand::CraftByHand { recipe, times: 1 } };
            for w in twin.iter_mut().chain([&mut g.w]) {
                let _ = w.apply(&craft);
                (0..6).for_each(|_| w.advance());
            }
        }
        let command = Command::Player { player: who, command };
        let before = g.w.sections();
        let answer = g.w.apply(&command);
        if answer.is_err() {
            assert!(g.w.sections() == before, "{command:?} was refused, but changed something");
        } else if let Command::Player { command: PlayerCommand::Gear { act }, .. } = &command {
            // as in `Arm { act: Hook { ..`
            let name = format!("{act:?}").split_whitespace().nth(3).unwrap().to_string();
            *done.entry(name).or_default() += 1;
        }
        if let Some(twin) = &mut twin {
            assert_eq!(twin.apply(&command), answer, "{command:?}");
        }
        let steps = rng.below(20);
        for w in twin.iter_mut().chain([&mut g.w]) {
            (0..steps).for_each(|_| w.advance());
        }
        let now = g.w.sections();
        if let Some(twin) = &twin {
            assert!(twin.sections() == now, "a loaded world goes another way after {n}: {command:?}");
        }
        if n % 7 == 0 {
            g.assert_balanced();
            let again = loaded(&g.w, &now).unwrap_or_else(|e| panic!("{e} after {n}: {command:?}"));
            assert!(again.sections() == now);
            twin = Some(again);
        }
        let plain = |p: &ff_world::Piece| p.left > 0 && (p.works.tag > 0 || p.works == Works::default());
        assert!(g.w.pieces(who).iter().all(plain));
    }
    done
}

#[test]
fn whatever_is_done_with_gear() {
    let mut done = BTreeSet::new();
    for seed in 1..3 {
        let more = a_game(seed);
        println!("{more:?}");
        done.extend(more.into_keys());
    }
    assert!(done.len() >= 10, "too little was carried out: {done:?}");
}
