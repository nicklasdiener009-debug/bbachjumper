//! What a cheating client can ask for that no honest one would, and what it must not get.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Bad, Pos, Rng, Wire, STEPS_PER_TICK};
use ff_content::*;
use ff_world::World;
use std::collections::BTreeSet;

/// A hollow heart stands for a key part. Whatever is done to the machine, it never turns into one.
#[test]
fn a_hollow_heart_never_becomes_a_real_one() {
    let mut part = String::new();
    let mut c = easy_content(true);
    let first = c.stages.iter().position(|s| s.order == 1).unwrap();
    for id in ["mine_head_1", "mine_head_2"] {
        let mine = c.find_machine(id).unwrap();
        c.machines[usize::from(mine.0)].tiers[0].stage = StageId(first as u16);
    }
    let mine = c.machine(c.find_machine("mine_head_1").unwrap()).unwrap();
    part.push_str(&c.item(mine.tiers[0].key_part.unwrap()).unwrap().id);
    let costs: Vec<String> = mine.tiers[0].build_cost.iter().map(|(i, _)| c.item(*i).unwrap().id.clone()).collect();
    c.balance.insert("raid_steal_tier".into(), 1);
    let mut g = Game::new(c);
    g.conjure(&["plank", "peg", "rope", "timber_beam", "iron_strap", "hollow_heart"]);
    let costs: Vec<&str> = costs.iter().map(String::as_str).collect();
    g.conjure(&costs);
    let (_, ore) = g.deposit(g.item("iron_ore")).unwrap();
    g.walk(ore.x, ore.z + 6000);
    let mine = g.place("mine_head_1", ore.x, ore.z, 0);
    g.act(PlayerCommand::Upgrade { entity: mine });
    g.act(PlayerCommand::SetSwitch { entity: mine, on: false });
    let (hollow, hearts) = (g.item("hollow_heart"), g.has("hollow_heart"));
    g.act(PlayerCommand::PlacePart { machine: mine, item: hollow });
    assert_eq!((g.has("hollow_heart"), g.has(&part)), (hearts - 1, 0));

    g.conjure(&["braced_frame", "steel_bar", "windlass"]);
    let kind = MachineId(g.w.content().find_machine("mine_head_2").unwrap().0);
    let _ = g.attempt(PlayerCommand::Refit { entity: mine, kind });
    assert_eq!(g.has(&part), 0, "a hollow heart became a real one");
    g.assert_balanced();
    let _ = g.attempt(PlayerCommand::Remove { entity: mine });
    assert_eq!((g.has("hollow_heart"), g.has(&part)), (hearts, 0));
    g.assert_balanced();
}

/// Everything that belongs to a team and that nobody else may change.
fn belongings(w: &World, team: TeamId) -> String {
    let c = w.content();
    let mut all = String::new();
    let mut add = |what: &dyn std::fmt::Debug| all += &format!("{what:?}\n");
    for (id, p) in w.players().all().filter(|(_, p)| p.team == team) {
        add(&(id, p.pos, p.bag.slots(), w.look(id)));
        add(&(w.folk(id), w.guild_of(id), w.pieces(id), w.fights().gear(id)));
    }
    for (id, b) in w.building().all().filter(|(_, b)| b.team == team) {
        let view = w.factory().view(c, id).map(|v| (v.tier, v.part_missing, v.recipe, v.on, v.rank, v.inside));
        add(&(id, b.site, &b.shape, w.building().shut(id), view, w.factory().parts(id)));
    }
    for (id, m) in w.animals().all().filter(|(_, m)| m.team == team) {
        add(&(id, m.pos, m.rider, &m.luggage, m.health));
    }
    for (id, r) in w.carts().routes().filter(|(_, r)| r.team == team) {
        add(&(id, &r.stops, w.carts().all().filter(|(_, c)| c.route == id).collect::<Vec<_>>()));
    }
    for (id, p) in w.parcels().iter().filter(|(_, p)| p.team == team) {
        add(&(id, &p.items, p.pos));
    }
    for (id, o) in w.outlines().iter().filter(|(_, o)| o.team == team) {
        add(&(id, o));
    }
    add(&(w.cellars_of(team).collect::<Vec<_>>(), w.wound_up(team).collect::<Vec<_>>()));
    let t = w.progress().team(team).unwrap();
    add(&(t.coins(), t.unlocked(), t.begun(c), t.delivery(c), w.trade_offers().filter(|o| o.1.team == team).count()));
    add(&w.crests().find(|(t, _)| *t == team));
    add(&w.team_marks(team).map(|t| &t.marks));
    all
}

fn pick<T: Clone>(rng: &mut Rng, list: &[T]) -> Option<T> {
    (!list.is_empty()).then(|| list[rng.below(list.len() as u64) as usize].clone())
}

/// Every kind of command, aimed at things that are there, with numbers of every size.
fn aimed(w: &World, player: PlayerId, rng: &mut Rng) -> PlayerCommand {
    use PlayerCommand as C;
    let (c, me) = (w.content(), w.players().get(player).unwrap());
    let things = w.building().all().map(|(e, _)| e).chain(w.animals().all().map(|(e, _)| e));
    let things = things.chain(w.carts().routes().map(|(e, _)| e)).chain(w.carts().all().map(|(e, _)| e));
    let things: Vec<EntityId> = things.chain(w.parcels().keys().copied()).chain(w.outlines().keys().copied()).collect();
    let mut entity = || match rng.below(30) {
        0 => EntityId(rng.below(u64::from(u32::MAX) + 1) as u32),
        _ => pick(rng, &things).unwrap_or_default(),
    };
    let (entity, other) = (entity(), entity());
    // Something that lies in it or in the own bag, or anything.
    let inside = w.factory().contents(c, entity).into_iter().chain(me.bag.slots().iter().flatten().copied());
    let known: Vec<ItemId> = inside.map(|s| s.item).chain(c.find_item("hollow_heart")).collect();
    let item = match rng.below(8) {
        0 => ItemId(rng.below(c.items.len() as u64 + 2) as u16),
        1..5 => known[0],
        _ => pick(rng, &known).unwrap(),
    };
    let amount = pick(rng, &[0, 1, 1, 2, 5, 10, 60, 1000, u32::MAX, u32::MAX - 1]).unwrap();
    let around = |rng: &mut Rng, mm: u64| rng.below(2 * mm) as i32 - mm as i32;
    let pos = Pos::new(me.pos.x + around(rng, 12_000), me.pos.y + around(rng, 600), me.pos.z + around(rng, 12_000));
    let small = rng.below(6) as u8;
    let any = |rng: &mut Rng, n: usize| rng.below(n as u64 + 1) as u16;
    let line = TransportId(any(rng, c.transports.len()));
    let port = |entity, rng: &mut Rng| PortRef { entity, port: rng.below(5) as u8 };
    let yes = rng.below(2) == 0;
    let trades: Vec<Trade> = c.trades.iter().map(|t| t.0).collect();
    let guilds: Vec<Guild> = c.guilds.iter().map(|g| g.guild).collect();
    let marks = [0, 1].into_iter().filter_map(|t| w.team_marks(TeamId(t))).flat_map(|t| &t.marks);
    let marks: Vec<EntityId> = marks.map(|m| m.id).collect();
    // Now and then the hour that is really coming.
    let hour = w.raids().next_hour().filter(|_| yes).map_or(amount, |h| h.0);
    let clock = ClockId(rng.below(4) as u16);
    match rng.below(87) {
        0 => C::Place {
            kind: BuildKind::Machine { id: MachineId(any(rng, c.machines.len())) },
            pos,
            turn: QuarterTurn::new(small),
        },
        1 => C::Place { kind: BuildKind::Junction { id: line }, pos, turn: QuarterTurn::new(small) },
        2 => C::Place {
            kind: BuildKind::Structure { id: StructureId(any(rng, c.structures.len())) },
            pos,
            turn: QuarterTurn::new(small),
        },
        3 => C::Place { kind: BuildKind::Vehicle { id: line }, pos, turn: QuarterTurn::new(small) },
        4 => C::PlaceLine {
            kind: line,
            from: port(entity, rng),
            to: port(other, rng),
            via: if yes { vec![] } else { vec![pos] },
        },
        5 => C::Remove { entity },
        6 => C::SetRecipe { entity, recipe: yes.then(|| RecipeId(any(rng, c.recipes.len()))) },
        7 => C::SetSwitch { entity, on: yes },
        8..12 => C::Take { entity, item, amount },
        12..15 => C::Put { entity, item, amount },
        15 => C::CraftByHand { recipe: RecipeId(any(rng, c.recipes.len())), times: amount as u16 },
        16 => C::GiveForUnlock { unlock: UnlockId(any(rng, c.unlocks.len())), item, amount },
        17 => C::GiveForStage { item, amount },
        18 => C::Sell { market: entity, item, amount },
        19 => C::Buy { market: entity, item, amount },
        20 => C::StopCrafting {},
        21 => C::SetSpeed { entity, speed: amount as u8 },
        22 => C::ResetPin { entity },
        23 => C::SetFilter { entity, port: small, filter: Filter::Share { parts: amount as u8 } },
        24 => C::SetRank { entity, rank: small },
        25 => C::Damage { structure: entity },
        26 => C::Steal { machine: entity },
        27 => C::DropPart {},
        28 => C::PickUpPart {},
        29 | 30 => C::PlacePart { machine: entity, item },
        31 => C::Cross { raid: w.raids().visitors().next().map_or(1, |(_, raid, _)| raid.0) },
        32 => C::Exit {},
        33 => C::BeatTool { structure: entity, item },
        34 => C::Mount { entity },
        35 => C::Dismount {},
        36 => {
            let stop = |yard| RouteStop { yard, load: yes, only: None, via: vec![], wait: None };
            C::SetRoute { route: (small == 0).then_some(entity), stops: vec![stop(entity), stop(other)] }
        }
        37 => C::AssignCart { route: entity, kind: line },
        38 => C::SetDoor { entity, shut: yes },
        39 | 40 => C::Upgrade { entity },
        41 => C::Repair { structure: entity },
        42 => C::SetPart { machine: entity, slot: small, item: yes.then_some(item) },
        43 => C::Replace { entity, kind: line },
        44 => C::Refit { entity, kind: MachineId(any(rng, c.machines.len())) },
        45 => match Marked::new(&[entity, other]) {
            Some(entities) => C::RemoveMany { entities },
            None => C::UseHomingStone {},
        },
        46 => C::OfferTrade {
            yard: entity,
            offer: yes.then_some(Barter { give: Stack { item, amount }, want: Stack { item: known[0], amount } }),
        },
        47 => C::RobCart { cart: entity },
        48 => C::SetCrest { crest: small },
        49 => C::Eat { item },
        50 => C::ChooseTrades { first: pick(rng, &trades), second: pick(rng, &trades).filter(|_| yes) },
        51 => C::ChooseGuild { guild: pick(rng, &guilds).unwrap() },
        52 => C::Equip { gear: [small, rng.below(4) as u8, rng.below(4) as u8, rng.below(4) as u8].into() },
        53 => C::Mark { x: pos.x, z: pos.z, kind: small },
        54 => C::Unmark { mark: pick(rng, &marks).unwrap_or(entity) },
        55 => C::Mine { deposit: DepositId(any(rng, w.map().deposits().count())) },
        56 => C::SignUp { hour },
        57 => C::CancelSignUp {},
        58 => C::Treat { item, part: small },
        59 | 60 => C::GiveForClock { clock, bonus: small, item, amount },
        61 => C::KeepDrawing { clock, unlock: UnlockId(any(rng, c.unlocks.len())) },
        62 => C::Mend { item },
        63 | 64 => C::RobStore { store: entity },
        65 => C::SetLook { look: Look::from_bytes([small, rng.below(256) as u8, small]).unwrap_or_default() },
        66 if yes => C::CallHorse {},
        66 => C::Heel { hound: entity },
        67 => {
            let (mut feet, reach) = (vec![], Pos::new(4000, 4000, 4000));
            let low = me.pos.plus(Pos::new(-4000, -4000, -4000));
            w.map().land().standing(&Box3 { low, high: me.pos.plus(reach) }, &mut |_, foot, _| feet.push(foot));
            C::Chop { at: pick(rng, &feet).unwrap_or(pos) }
        }
        68 => C::Forge { what: small, parts: u32::from(small) << rng.below(12), work: [small; 6] },
        69 => C::Quench { fire: entity },
        70 => C::Raise { outline: entity },
        71 => C::Release { entity },
        72 => C::WakeAt { bed: yes.then_some(entity) },
        73 => C::DigCellar { floor: entity },
        74 => C::SteerSpider { on: yes && rng.below(3) == 0 },
        75 => C::TakeSpider { spider: PlayerId(SPIDERS + rng.below(6) as u32) },
        76 => C::Arrange { entity: yes.then_some(entity), order: known.clone() },
        77 => C::Sluice { dam: entity, held: small * 5 },
        78 => C::Muffle { machine: entity, on: rng.below(2) == 0 },
        79..=82 => C::Gear { act: gear(w, player, rng, (entity, item, pos), amount) },
        83 => C::PickUpFind { at: pos },
        84 => C::Teach { stand: entity, on: yes },
        85 => C::Wind { stand: entity, spring: yes },
        _ => match small {
            0 => C::AcceptOrder { market: entity, item },
            1 => C::DeliverOrder { market: entity, item, amount },
            2 => C::AskVillage { store: entity, item: yes.then_some(item) },
            3 if rng.below(4) == 0 => C::Draw {},
            3 if yes => C::Creep { right: Axis::new(127), forward: Axis::new(-127), turn: amount as u16 },
            4 => match rng.below(4) {
                0 => C::UseSkill {},
                1 => C::SetSkill { skill: rng.below(50) as u8, on: yes },
                2 => C::Pocket { item, amount, out: yes },
                _ => C::DropItems { item, amount },
            },
            5 => C::SplitStack { item, stack: amount.saturating_add(u32::from(small)), amount },
            _ => C::Sheathe {},
        },
    }
}

/// Everything that can be done with gear, docs/plan/GEAR.md: with own pieces, and with things of others.
fn gear(w: &World, me: PlayerId, rng: &mut Rng, at: (EntityId, ItemId, Pos), amount: u32) -> GearAct {
    let (entity, item, at) = at;
    let rules = &w.content().gear;
    let tags: Vec<u16> = w.pieces(me).iter().map(|p| p.works.tag).chain([rng.below(5) as u16]).collect();
    let piece = pick(rng, &tags).unwrap();
    let numbers: Vec<u16> = rules.components.iter().map(|c| c.number).chain([0, 0, 0, 9999]).collect();
    let goods: Vec<ItemId> = rules.patterns.iter().flat_map(|p| p.goods.iter().copied()).collect();
    let mut parts = vec![];
    for _ in 0..rng.below(4) {
        parts.push(pick(rng, &numbers).unwrap());
    }
    let (small, yes) = (rng.below(12) as u8, rng.below(2) == 0);
    match rng.below(19) {
        0..=2 => {
            let act = CraftAct::Make { item: pick(rng, &goods).unwrap_or(item), base: 0, parts, work: [100; 6] };
            GearAct::Craft { act }
        }
        3 => GearAct::Craft { act: CraftAct::Swap { piece, socket: small, part: pick(rng, &numbers).unwrap() } },
        4 | 5 => GearAct::Craft { act: CraftAct::Wear { piece, on: yes } },
        6 => GearAct::Keep { act: KeepAct::Plate { piece, plate: small } },
        7 => GearAct::Keep { act: KeepAct::Mend { piece } },
        8 => GearAct::Wind { act: WindAct::Begin { piece } },
        9 => GearAct::Wind { act: if yes { WindAct::Stop {} } else { WindAct::Loose { piece } } },
        10 => GearAct::Arm { act: ArmAct::Head { head: yes.then_some(item) } },
        11 => GearAct::Arm { act: ArmAct::Hook { at } },
        12 => GearAct::Arm { act: ArmAct::Claw { entity } },
        13 => GearAct::Arm { act: ArmAct::Drill { entity } },
        14 => GearAct::Arm { act: ArmAct::LetGo {} },
        15 => {
            let act = BrewAct::Write { page: small, name: "Fog".into(), mix: yes.then_some(Mix { parts }) };
            GearAct::Brew { act }
        }
        16 => GearAct::Brew { act: BrewAct::Set { vat: entity, page: yes.then_some(small) } },
        17 => GearAct::Brew { act: BrewAct::Fill { vat: entity, amount: amount as u16 } },
        _ if yes => GearAct::Brew { act: BrewAct::Lay { piece } },
        _ => GearAct::Brew { act: BrewAct::Throw { piece, yaw: amount as i32, pitch: 0 } },
    }
}

/// Eve sends nearly every command at the things of Ada's team, at peace and in a raid. Nothing
/// is ever made out of nothing, and what is Ada's changes only by what a raider may do.
#[test]
fn a_stranger_changes_nothing_that_is_not_theirs() {
    let (mut tried, mut sent, mut raids) = (BTreeSet::new(), BTreeSet::new(), 0);
    for seed in 0..18 {
        let mut c = easy_content(true);
        let first = c.stages.iter().position(|s| s.order == 1).unwrap();
        c.machines.iter_mut().flat_map(|m| &mut m.tiers).for_each(|t| t.stage = StageId(first as u16));
        for (id, value) in [
            ("raid_length_seconds", 600),
            ("raid_present_seconds", 30),
            ("raid_opens_within_seconds", 5),
            ("raid_sign_up_closes_seconds", 10),
            ("raid_first_stage", 1),
            ("raid_first_played_hours", 0),
            ("raid_steal_tier", 1),
            ("raid_pull_seconds", 1),
            ("raid_cross_wait_seconds", 1),
        ] {
            assert!(c.balance.insert(id.into(), value).is_some(), "{id}");
        }
        let mut g = Game::new(c);
        let (ada, eve) = (g.me, g.join("Eve", 1));
        let (home, peace) = (g.pos(), seed % 3 == 0);
        let things = [
            ("chest", -4, 0),
            ("shaping_bench", -4, 5),
            ("cart_stop", 15, -10),
            ("shaping_bench", 2, 5),
            ("timber_wall", 0, -6),
            ("cart_stop", 15, 12),
            ("bedroll", -8, 3),
            ("plank_floor", -4, -6),
        ];
        g.conjure(&["plank", "peg", "nail", "rope", "iron_bar", "timber_beam", "iron_strap", "steel_frame"]);
        g.conjure(&["brick_panel", "workshop_heart", "hollow_heart", "cut_stone", "cut_stone"]);
        g.conjure(&["braced_frame", "goods_cart", "gear_shaft", "linen_thread", "flax_fibre"]);
        let built = things.map(|(id, x, z)| g.place(id, home.x + x * 1000, home.z + z * 1000, 0));
        let (whole, false_one) = (built[1], built[3]);
        for bench in [whole, false_one] {
            g.act(PlayerCommand::Upgrade { entity: bench });
        }
        g.act(PlayerCommand::PlacePart { machine: whole, item: g.item("workshop_heart") });
        g.act(PlayerCommand::SetSwitch { entity: false_one, on: false });
        g.act(PlayerCommand::PlacePart { machine: false_one, item: g.item("hollow_heart") });
        let plank = g.item("plank");
        g.act(PlayerCommand::Put { entity: built[0], item: plank, amount: 40 });
        g.conjure(&["plank", "peg"]);
        g.act(PlayerCommand::DigCellar { floor: built[7] });
        g.act(PlayerCommand::Put { entity: built[7], item: plank, amount: 10 });
        let stop = |yard, load| RouteStop { yard, load, only: None, via: vec![], wait: None };
        g.walk(home.x + 6000, home.z);
        g.conjure(&["plank"]);
        g.act(PlayerCommand::Put { entity: built[2], item: plank, amount: 20 });
        g.act(PlayerCommand::SetRoute { route: None, stops: vec![stop(built[2], true), stop(built[5], false)] });
        let route = g.w.carts().routes().next().unwrap().0;
        g.act(PlayerCommand::AssignCart { route, kind: g.line("cart") });
        // And one that Ada has only begun to raise, as from now on.
        let mut c = g.w.content().as_ref().clone();
        c.balance.insert("raise_by_hand".into(), 1);
        c.balance.insert("tools_needed".into(), 0);
        g.w = World::from_sections(c.into(), g.w.map().clone(), &g.w.sections()).unwrap();
        let bench = kind(g.w.content(), "shaping_bench");
        let pos = floor(&g.w, size(g.w.content(), &bench).unwrap(), home.x + 6000, home.z - 4000, 0);
        g.act(PlayerCommand::Place { kind: bench, pos, turn: QuarterTurn::new(0) });
        let outline = *g.w.outlines().keys().next().unwrap();
        g.act(PlayerCommand::Raise { outline });
        let mut rng = Rng::new(seed, "cheats");
        if !peace {
            let ahead = ServerCommand::HourAhead { hour: 500_000, in_ticks: 400 };
            g.w.apply(&Command::Server { command: ahead }).unwrap();
            for player in [ada, eve] {
                g.try_as(player, PlayerCommand::SignUp { hour: 500_000 }).unwrap();
            }
            g.run(400 * STEPS_PER_TICK as u32);
            let command = ServerCommand::MatchHere { hour: 500_000 };
            g.w.apply(&Command::Server { command }).unwrap();
        }
        for player in [ada, eve] {
            g.me = player;
            let (jack, axe, meal) = ("padded_jack", "fine_axe", "bread");
            for id in ["plank", "wedge", "touchstone", "cutters", "clockwork_spider", jack, axe, meal] {
                if g.w.content().find_item(id).is_some() {
                    g.conjure(&[id]);
                }
            }
        }
        for n in 0..4000 {
            if n % 40 == 0 {
                // Whatever things cost, now and then somebody has it.
                let c = g.w.content().clone();
                let costs = c.machines.iter().map(|m| &m.build_cost).chain(c.transports.iter().map(|t| &t.build_cost));
                let cost = pick(&mut rng, &costs.collect::<Vec<_>>()).unwrap();
                for (item, _) in cost {
                    let recipe = g.recipe(&format!("~{}", c.item(*item).unwrap().id));
                    let craft = PlayerCommand::CraftByHand { recipe, times: 1 };
                    let _ = g.w.apply(&Command::Player { player: eve, command: craft });
                }
                g.run(20);
            }
            // Ada's team goes on with its own work.
            if n % 5 == 0 {
                let command = aimed(&g.w, ada, &mut rng);
                if matches!(command, PlayerCommand::Remove { .. } | PlayerCommand::RemoveMany { .. }) && n % 8 != 0 {
                    continue; // or soon nothing would be left
                }
                let text = format!("{command:?}");
                let _ = g.w.apply(&Command::Player { player: ada, command });
                assert_eq!(g.w.imbalance(), [], "seed {seed}: at home {text}");
            }
            if n % 60 == 0 && g.w.players().get(eve).unwrap().here {
                // To another spot around Ada's things, as far as the way is free.
                let (x, z) = (home.x + rng.below(24_000) as i32 - 12_000, home.z + rng.below(24_000) as i32 - 12_000);
                for _ in 0..900 {
                    let (dx, dz) = (x - g.pos().x, z - g.pos().z);
                    let part = |d: i32| Axis::new((d / 20).clamp(-127, 127) as i8);
                    let go = PlayerCommand::Move {
                        right: part(dx),
                        forward: part(dz),
                        turn: 0,
                        jump: n % 7 == 0,
                        sprint: true,
                    };
                    let _ = g.w.apply(&Command::Player { player: eve, command: go });
                    g.run(1);
                }
                let _ = g.w.apply(&Command::Player { player: eve, command: stand() });
                raids += u32::from(g.w.raids().visitors().any(|(p, ..)| p == eve));
            }
            let command = aimed(&g.w, eve, &mut rng);
            sent.insert(command.to_bytes()[0]);
            let before = belongings(&g.w, TeamId(0));
            let raider = g.w.raids().visitors().any(|(p, ..)| p == eve);
            let text = format!("{command:?}");
            let name = text.split([' ', '{']).next().unwrap().to_string();
            let done = g.w.apply(&Command::Player { player: eve, command });
            let loot = raider && ["Take", "Damage", "RobCart", "RobStore"].contains(&name.as_str());
            if !loot || done.is_err() {
                let after = belongings(&g.w, TeamId(0));
                assert!(before == after, "seed {seed}: {text} gave {done:?}\n{before}\n{after}");
            }
            assert_eq!(g.w.imbalance(), [], "seed {seed}: {text}");
            if done.is_ok() {
                tried.insert(name);
            }
            if rng.below(4) == 0 {
                g.run(rng.below(40) as u32);
                assert_eq!(g.w.imbalance(), [], "seed {seed}: a while after {text}");
            }
        }
        let saved = g.w.sections();
        assert!(loaded(&g.w, &saved).unwrap().sections() == saved);
    }
    println!("{raids} looks as a raider, done: {tried:?}");
    // Whoever adds a command adds it to `aimed`. Movements are sent all along, and those of a fight are tried in
    // `crates/combat`.
    let known = |tag: &u8| PlayerCommand::from_bytes(&[*tag]) != Err(Bad::Value);
    let not_aimed = [1, 38];
    let missing: Vec<u8> = (0..=255).filter(known).filter(|t| !sent.contains(t) && !not_aimed.contains(t)).collect();
    assert!(missing.is_empty(), "no stranger tries the commands with these numbers: {missing:?}");
    assert!(raids > 20 && tried.contains("Damage") && tried.contains("Steal"), "{raids} {tried:?}");
}
