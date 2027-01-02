//! Several players do sensible and nonsensical things at random. Whatever they do: no
//! panic, no item appears or vanishes, a refusal changes nothing, a replay gives the same
//! world, a save in between makes no difference, and mirrored sites stay equal.

mod common;

use common::*;
use ff_api::*;
use ff_base::{Pos, Rng, StateHash};
use ff_content::*;
use ff_progress::Goal;
use ff_world::World;
use std::collections::{BTreeMap, BTreeSet};

// Two teams have a start site on the test map. The third one finds no place to build.
const NAMES: [(&str, u16); 7] = [("a", 0), ("b", 0), ("c", 1), ("d", 1), ("e", 0), ("f", 1), ("g", 2)];

fn pick<'a, T>(rng: &mut Rng, list: &'a [T]) -> Option<&'a T> {
    (!list.is_empty()).then(|| &list[rng.below(list.len() as u64) as usize])
}

/// Gear and arrows have tests of their own. Left out of the recipe choices here, so that they don't crowd out
/// the rarer things.
fn gear(c: &Content, recipe: RecipeId) -> bool {
    let made = ["arrow", "padded_", "riveted_", "plate_helm", "plate_breast", "plate_legs", "fine_longsword"];
    let fine = ["fine_axe", "fine_mace", "fine_dagger", "fine_bow", "fine_shield"];
    let id = &c.recipe(recipe).unwrap().id;
    made.iter().chain(&fine).any(|start| id.starts_with(start))
}

/// Anything at all, with numbers that sometimes mean something.
fn nonsense(rng: &mut Rng) -> PlayerCommand {
    let r = rng;
    let small = |r: &mut Rng| match r.below(8) {
        0 => u32::MAX,
        1 => 0,
        _ => r.below(300) as u32,
    };
    let coordinate = |r: &mut Rng| match r.below(10) {
        0 => i32::MIN,
        1 => i32::MAX,
        _ => r.below(300_000) as i32 - 150_000,
    };
    let entity = EntityId(small(r));
    let item = ItemId(small(r) as u16);
    let amount = small(r);
    let pos = Pos::new(coordinate(r), coordinate(r), coordinate(r));
    let id = small(r) as u16;
    match r.below(26) {
        0 => PlayerCommand::Place {
            kind: BuildKind::Machine { id: MachineId(id) },
            pos,
            turn: QuarterTurn::new(r.below(6) as u8),
        },
        1 => PlayerCommand::Place { kind: BuildKind::Junction { id: TransportId(id) }, pos, turn: QuarterTurn::new(1) },
        2 => {
            PlayerCommand::Place { kind: BuildKind::Structure { id: StructureId(id) }, pos, turn: QuarterTurn::new(2) }
        }
        3 => {
            let (from, to) = (port(entity, r.below(5) as u8), port(EntityId(small(r)), r.below(5) as u8));
            PlayerCommand::PlaceLine {
                kind: TransportId(r.below(20) as u16),
                from,
                to,
                via: vec![pos; r.below(40) as usize],
            }
        }
        4 if id.is_multiple_of(2) => {
            let more = (0..id % 60).map(|n| EntityId(entity.0.wrapping_add(n.into())));
            match Marked::new(&more.collect::<Vec<_>>()) {
                Some(entities) => PlayerCommand::RemoveMany { entities },
                None => PlayerCommand::Remove { entity },
            }
        }
        4 => PlayerCommand::Remove { entity },
        5 => PlayerCommand::SetRecipe { entity, recipe: (id > 9).then_some(RecipeId(id)) },
        6 => PlayerCommand::SetSwitch { entity, on: id > 100 },
        7 => PlayerCommand::Take { entity, item, amount },
        8 => PlayerCommand::Put { entity, item, amount },
        9 => PlayerCommand::Mine { deposit: DepositId(id) },
        10 => PlayerCommand::CraftByHand { recipe: RecipeId(id), times: amount as u16 },
        11 => PlayerCommand::GiveForUnlock { unlock: UnlockId(id), item, amount },
        12 => PlayerCommand::GiveForStage { item, amount },
        13 => PlayerCommand::Sell { market: entity, item, amount },
        14 => PlayerCommand::StopCrafting {},
        15 => PlayerCommand::SetSpeed { entity, speed: id as u8 },
        16 => PlayerCommand::ResetPin { entity },
        17 => PlayerCommand::SetFilter { entity, port: small(r) as u8, filter: Filter::Items { items: [item].into() } },
        18 => PlayerCommand::Place {
            kind: BuildKind::Vehicle { id: TransportId(id) },
            pos,
            turn: QuarterTurn::new(r.below(6) as u8),
        },
        19 => PlayerCommand::Mount { entity },
        20 if id.is_multiple_of(3) => PlayerCommand::AssignCart { route: entity, kind: TransportId(id) },
        20 if id % 3 == 1 => {
            let stop = |yard, load| RouteStop {
                yard,
                load,
                only: Some(item),
                via: vec![pos; usize::from(id % 20)],
                wait: None,
            };
            let stops = vec![stop(entity, true), stop(EntityId(amount), false)];
            PlayerCommand::SetRoute { route: (id > 150).then_some(entity), stops }
        }
        20 if amount.is_multiple_of(2) => PlayerCommand::Upgrade { entity },
        20 if amount % 4 == 1 => PlayerCommand::PlacePart { machine: entity, item },
        20 if amount % 4 == 3 => PlayerCommand::SetPart {
            machine: entity,
            slot: (id % 4) as u8,
            item: (!id.is_multiple_of(5)).then_some(item),
        },
        20 => PlayerCommand::Dismount {},
        21 if amount.is_multiple_of(4) => PlayerCommand::PullWeaver { entity, weave: id > 100 },
        21 => PlayerCommand::SetDoor { entity, shut: id > 100 },
        22 => PlayerCommand::Fight {
            seen: [0, 1, u64::MAX, u64::from(amount)][r.below(4) as usize],
            yaw: coordinate(r),
            pitch: coordinate(r),
            turn: r.next_u64() as u16,
            reach: r.next_u64() as i8,
            buttons: r.next_u64() as u8,
            right: Axis::new(r.next_u64() as i8),
            forward: Axis::new(r.next_u64() as i8),
        },
        23 if id > 280 => PlayerCommand::Draw {},
        23 => PlayerCommand::Sheathe {},
        _ => PlayerCommand::Buy { market: entity, item, amount },
    }
}

/// Something this player could reasonably want now. `None` when nothing comes to mind.
/// `swords`: in this game people fight. A game with fights builds less, so only every second one has them.
fn sensible(w: &World, id: PlayerId, rng: &mut Rng, swords: bool) -> Option<PlayerCommand> {
    let c = w.content();
    let me = w.players().get(id).filter(|p| p.here)?;
    let team = w.progress().team(me.team)?;
    let near = |mm| {
        let mine = w
            .building()
            .all()
            .filter(move |(e, b)| b.team == me.team && w.building().distance(c, *e, me.pos).is_some_and(|d| d <= mm));
        mine.map(|(e, _)| e).collect::<Vec<EntityId>>()
    };
    let conjure = |item: ItemId| {
        let recipe = c.find_recipe(&format!("~{}", c.item(item)?.id))?;
        Some(PlayerCommand::CraftByHand { recipe, times: 1 })
    };
    // Gives what is there, otherwise gets it first.
    let give = |goal: Goal, rng: &mut Rng| {
        let (item, n) = *pick(rng, &w.progress().wants(c, me.team, goal).ok()?)?;
        let amount = n.min(me.bag.count(item)).min(1 + rng.below(20) as u32);
        match (amount, goal) {
            (0, _) | (_, Goal::Clock(_) | Goal::Bonus(..)) => conjure(item),
            (_, Goal::Unlock(unlock)) => Some(PlayerCommand::GiveForUnlock { unlock, item, amount }),
            (_, Goal::Stage) => Some(PlayerCommand::GiveForStage { item, amount }),
        }
    };
    // Fires need a recipe, goods and fuel all together, so half of the time one of them is chosen.
    let burns = |e: &EntityId| machine_of(w, *e).is_some_and(|m| !c.machine(m).unwrap().fuels.is_empty());
    let one_of = |all: &[EntityId], rng: &mut Rng| {
        let fires: Vec<EntityId> = all.iter().copied().filter(burns).collect();
        let fire = pick(rng, &fires).copied().filter(|_| rng.below(2) == 0);
        fire.or_else(|| pick(rng, all).copied())
    };
    let slot = |rng: &mut Rng| pick(rng, &me.bag.slots().iter().flatten().copied().collect::<Vec<Stack>>()).copied();
    let market = |rng: &mut Rng| {
        let hall = c.find_machine("market_hall");
        pick(rng, &near(6000).into_iter().filter(|e| machine_of(w, *e) == hall).collect::<Vec<_>>()).copied()
    };

    let hall = |team: TeamId| {
        let all = w
            .building()
            .all()
            .filter(move |(e, b)| b.team == team && machine_of(w, *e) == c.find_machine("market_hall"));
        all.filter_map(|(e, _)| w.building().solid(e)).map(|b| b.low).next()
    };
    let place = |kind: BuildKind, rng: &mut Rng| {
        let (cost, extracts): (&Amounts, &[ResourceId]) = match kind {
            BuildKind::Machine { id } => (&c.machine(id)?.build_cost, &c.machine(id)?.extracts),
            BuildKind::Junction { id } => (&c.transport(id)?.build_cost, &[]),
            BuildKind::Structure { id } => (&c.structure(id)?.build_cost, &[]),
            BuildKind::Vehicle { id } => (&c.transport(id)?.build_cost, &[]),
        };
        if let Some((item, _)) = cost.iter().find(|(i, n)| me.bag.count(*i) < *n) {
            return conjure(*item);
        }
        let mut around = |v: i32| v + rng.below(24_000) as i32 - 12_000;
        let (mut x, mut z) = (around(me.pos.x), around(me.pos.z));
        if !extracts.is_empty() {
            let fits = w.map().surface_deposits().filter(|(_, d)| extracts.contains(&d.resource));
            let near = fits.map(|(_, d)| (d.pos.x, d.pos.z));
            (x, z) = near.min_by_key(|(x, z)| me.pos.distance2(Pos::new(*x, me.pos.y, *z)))?;
        }
        let turn = rng.below(4) as u8;
        let pos = floor(w, size(c, &kind)?, x, z, turn);
        Some(PlayerCommand::Place { kind, pos, turn: QuarterTurn::new(turn) })
    };

    // Now and then somebody takes a sword and goes for the nearest enemy, or only waves it.
    if w.fights().is_armed(id) {
        if !swords || rng.below(40) == 0 {
            return Some(PlayerCommand::Sheathe {});
        }
        let others = w.bodies().filter(|(_, p)| p.team != me.team).map(|(_, p)| p.pos);
        let to = others.min_by_key(|p| p.distance2(me.pos)).map_or((0, 1), |p| (p.x - me.pos.x, p.z - me.pos.z));
        return Some(PlayerCommand::Fight {
            seen: w.step().saturating_sub(rng.below(20)),
            yaw: rng.below(220_000) as i32 - 110_000,
            pitch: rng.below(180_000) as i32 - 70_000,
            turn: ff_combat::Field::looks(ff_combat::maths::atan2(i64::from(-to.0), i64::from(to.1))),
            reach: rng.below(3) as i8 - 1,
            buttons: [0, 0, 1, 1, 2, 4][rng.below(6) as usize],
            right: Axis::default(),
            forward: Axis::new(if to.0.abs().max(to.1.abs()) > 1200 { 127 } else { 0 }),
        });
    }
    if swords && rng.below(300) == 0 {
        return Some(PlayerCommand::Draw {});
    }

    // A full bag goes into a chest.
    let free = me.bag.slots().iter().filter(|s| s.is_none()).count();
    if free < 8 && rng.below(2) == 0 {
        let chest = c.find_machine("chest")?;
        if let Some(entity) = near(6000).into_iter().rev().find(|e| machine_of(w, *e) == Some(chest)) {
            return slot(rng).map(|s| PlayerCommand::Put { entity, item: s.item, amount: s.amount });
        } else if team.may_build_machine(chest) {
            return place(BuildKind::Machine { id: chest }, rng);
        }
    }

    // Whoever stands beside a parcel mostly takes something out.
    if rng.below(8) == 0 {
        let near = w.parcels().iter().filter(|(_, p)| p.team == me.team && p.pos.within(me.pos, 6000));
        if let Some((entity, parcel)) = pick(rng, &near.collect::<Vec<_>>()) {
            let items: Vec<(ItemId, u32)> = parcel.items.iter().map(|(i, n)| (*i, *n)).collect();
            let (item, amount) = *pick(rng, &items)?;
            return Some(PlayerCommand::Take { entity: **entity, item, amount: amount.min(c.item(item)?.stack) });
        }
    }

    // Horses and hand carts: riding, loading and unloading, also what lies there of others.
    if rng.below(8) == 0 {
        let near = |mm| {
            let all = w.animals().all().filter(move |(_, m)| m.pos.within(me.pos, mm));
            all.map(|(e, _)| e).collect::<Vec<EntityId>>()
        };
        if w.animals().held_by(id).is_some() && rng.below(12) == 0 {
            return Some(PlayerCommand::Dismount {});
        }
        let kinds = ["riding_horse", "cargo_rope"].map(|id| c.find_transport(id).unwrap());
        let kinds: Vec<TransportId> = kinds.into_iter().filter(|t| team.may_build_transport(*t)).collect();
        return match rng.below(8) {
            0 => place(BuildKind::Vehicle { id: *pick(rng, &kinds)? }, rng),
            1 | 2 => Some(PlayerCommand::Mount { entity: *pick(rng, &near(3000))? }),
            3 if rng.below(3) == 0 => Some(PlayerCommand::Remove { entity: *pick(rng, &near(25_000))? }),
            3..=5 => {
                let Stack { item, amount } = slot(rng)?;
                let amount = 1 + rng.below(amount.into()) as u32;
                Some(PlayerCommand::Put { entity: *pick(rng, &near(6000))?, item, amount })
            }
            _ => {
                let entity = *pick(rng, &near(6000))?;
                let inside: Vec<(ItemId, u32)> = w.animals().get(entity)?.luggage.items().collect();
                let (item, amount) = *pick(rng, &inside)?;
                Some(PlayerCommand::Take { entity, item, amount: 1 + rng.below(amount.into()) as u32 })
            }
        };
    }

    // Rare, so whoever stands beside one mostly sees to it.
    if rng.below(12) == 0 {
        let broken = |e: &EntityId| {
            w.factory().check(c, w.building().get(*e).unwrap().site, &SiteChange::ResetPin { entity: *e }).is_ok()
        };
        let all: Vec<EntityId> = near(6000).into_iter().filter(broken).collect();
        if let Some(entity) = pick(rng, &all) {
            return Some(PlayerCommand::ResetPin { entity: *entity });
        }
    }

    match rng.below(25) {
        0 => {
            let mut axis = || Axis::new(rng.below(256) as u8 as i8);
            let (right, forward) = (axis(), axis());
            let turn = rng.below(65536) as u16;
            Some(PlayerCommand::Move { right, forward, turn, jump: rng.below(4) == 0, sprint: false })
        }
        // From one place to the next: a deposit of the own site, home, or the market.
        1 | 2 => {
            let site = w.map().site_at(me.pos.x, me.pos.z);
            let deposits = w.map().surface_deposits().filter(|(_, d)| w.map().site_at(d.pos.x, d.pos.z) == site);
            let places = deposits.map(|(_, d)| d.pos).chain([w.map().start(me.team)]).chain(hall(me.team));
            let places: Vec<Pos> = places.collect();
            let to = places[((w.step() / 2000) as usize + (id.0 as usize - 1) * 3) % places.len()];
            let (dx, dz) = (to.x - me.pos.x, to.z - me.pos.z);
            let most = dx.abs().max(dz.abs());
            if most < 5000 {
                return Some(stand());
            }
            let part = |d: i32| Axis::new((i64::from(d) * 127 / i64::from(most)) as i8);
            Some(PlayerCommand::Move { right: part(dx), forward: part(dz), turn: 0, jump: false, sprint: true })
        }
        3 => Some(stand()),
        4..=6 => {
            let open: Vec<UnlockId> = (0..c.unlocks.len() as u16).map(UnlockId).collect();
            let open: Vec<UnlockId> =
                open.into_iter().filter(|u| w.progress().wants(c, me.team, Goal::Unlock(*u)).is_ok()).collect();
            give(Goal::Unlock(*pick(rng, &open)?), rng)
        }
        7 => give(Goal::Stage, rng),
        8..=11 => {
            let machines = (0..c.machines.len() as u16).map(MachineId).filter(|m| team.may_build_machine(*m));
            let machines = machines.map(|id| BuildKind::Machine { id });
            // Posts have tests of their own. More of them here only makes rare things, such as a
            // broken pin, rarer still.
            let post = c.find_transport("goods_post").unwrap();
            let junctions = (0..c.transports.len() as u16).map(TransportId).filter(|t| team.may_build_transport(*t));
            let junctions = junctions.filter(|t| *t != post);
            let junctions = junctions.map(|id| BuildKind::Junction { id });
            let structures = (0..c.structures.len() as u16).map(StructureId).filter(|s| team.may_build_structure(*s));
            // Nor the pieces with an opening, for the same reason: they have their own test.
            let structures = structures.filter(|s| !c.structure(*s).unwrap().id.contains("_belt_"));
            let structures = structures.map(|id| BuildKind::Structure { id });
            let all: Vec<BuildKind> = machines.chain(junctions).chain(structures).collect();
            let market = common::kind(c, "market_hall");
            if all.contains(&market) && hall(me.team).is_none() {
                return place(market, rng);
            }
            let kind = pick(rng, &all)?.clone();
            place(kind, rng)
        }
        12..=14 => {
            let lines = (0..c.transports.len() as u16).map(TransportId).filter(|t| {
                use TransportKind::{Belt, Lift, Pipe, Shaft};
                team.may_build_transport(*t) && matches!(c.transport(*t).unwrap().kind, Belt | Lift | Pipe | Shaft)
            });
            let port_kind = |t: &TransportId| match c.transport(*t).unwrap().kind {
                TransportKind::Shaft => PortKind::Shaft,
                TransportKind::Pipe => PortKind::Pipe,
                _ => PortKind::Belt,
            };
            let wanted = *pick(rng, &[PortKind::Shaft, PortKind::Belt, PortKind::Pipe])?;
            let kind = *pick(rng, &lines.filter(|t| port_kind(t) == wanted).collect::<Vec<_>>())?;
            let missing = c.transport(kind)?.build_cost.iter().find(|(i, _)| me.bag.count(*i) < 20);
            if let Some((item, _)) = missing {
                return conjure(*item);
            }
            let blocks = near(25_000);
            let free = |flow: Flow| {
                let ports = blocks.iter().flat_map(|e| (0..12).map(|p| port(*e, p)));
                let fits = |p: &PortRef| {
                    let known = w.building().port(c, *p);
                    known.is_some_and(|k| k.kind == wanted && k.flow == flow) && !w.factory().port_used(*p)
                };
                ports.filter(fits).collect::<Vec<PortRef>>()
            };
            let (from, to) = (*pick(rng, &free(Flow::Out))?, *pick(rng, &free(Flow::In))?);
            Some(PlayerCommand::PlaceLine { kind, from, to, via: way(w, kind, from, to) })
        }
        15 if rng.below(12) == 0 => {
            // Rare, and mostly few, or nothing would ever get finished.
            let (all, most) = (near(25_000), if rng.below(10) == 0 { 50 } else { 2 });
            let from = rng.below(all.len().max(1) as u64) as usize;
            let some: Vec<EntityId> = all.into_iter().skip(from).take(most).collect();
            Some(PlayerCommand::RemoveMany { entities: Marked::new(&some)? })
        }
        15 if rng.below(3) == 0 => Some(PlayerCommand::Remove { entity: *pick(rng, &near(25_000))? }),
        15..=17 => {
            let crafter =
                |e: &EntityId| machine_of(w, *e).filter(|m| c.machine(*m).unwrap().kind == MachineKind::Crafter);
            let crafters: Vec<EntityId> = near(6000).into_iter().filter(|e| crafter(e).is_some()).collect();
            let entity = one_of(&crafters, rng)?;
            let machine = crafter(&entity)?;
            let fits = (0..c.recipes.len() as u16)
                .map(RecipeId)
                .filter(|r| team.may_make(*r) && c.recipe(*r).unwrap().machines.contains(&machine))
                .filter(|r| !gear(c, *r));
            Some(PlayerCommand::SetRecipe { entity, recipe: pick(rng, &fits.collect::<Vec<_>>()).copied() })
        }
        18 if rng.below(2) == 0 => {
            let sorts = |e: &EntityId| w.factory().view(c, *e).is_some_and(|v| v.most_items > 0);
            let entity = *pick(rng, &near(6000).into_iter().filter(sorts).collect::<Vec<_>>())?;
            let filter = match rng.below(4) {
                0 => Filter::Unnamed {},
                1 => Filter::Overflow {},
                2 => Filter::Anything {},
                _ => Filter::Items { items: [slot(rng)?.item].into() },
            };
            Some(PlayerCommand::SetFilter { entity, port: 1 + rng.below(3) as u8, filter })
        }
        23 => {
            // A better tier, or the key part that one is still waiting for.
            let views = near(6000).into_iter().filter_map(|e| w.factory().view(c, e).map(|v| (e, v)));
            let better: Vec<_> = views.filter(|(_, v)| v.part_missing || v.tier < v.tiers).collect();
            let waiting: Vec<_> = better.iter().filter(|(_, v)| v.part_missing).cloned().collect();
            let (entity, view) = pick(rng, &waiting).or_else(|| pick(rng, &better)).cloned()?;
            if let Some(item) = view.key_part.filter(|_| view.part_missing) {
                let wish = PlayerCommand::PlacePart { machine: entity, item };
                return if me.bag.count(item) == 0 { conjure(item) } else { Some(wish) };
            }
            let cost = &w.factory().next_tier(c, entity)?.build_cost;
            match cost.iter().find(|(i, n)| me.bag.count(*i) < *n) {
                Some((item, _)) => conjure(*item),
                None => Some(PlayerCommand::Upgrade { entity }),
            }
        }
        18 if rng.below(6) == 0 => {
            let price = |price: &Amounts| price.iter().find(|(i, n)| me.bag.count(*i) < *n).map(|(i, _)| *i);
            let guilds = [Guild::Smiths {}, Guild::Weavers {}, Guild::Clockmakers {}, Guild::Growers {}];
            let machines = || near(6000).into_iter().filter(|e| machine_of(w, *e).is_some()).collect::<Vec<_>>();
            let own = w.calling(id).and_then(|c| c.main);
            let guild = own.unwrap_or(*pick(rng, &guilds)?);
            match rng.below(6) {
                _ if own.is_none() => Some(PlayerCommand::ChooseGuild { guild }),
                0 if rng.below(3) == 0 => Some(PlayerCommand::ChooseGuild { guild: *pick(rng, &guilds)? }),
                0 => Some(PlayerCommand::Guild { act: GuildAct::Side { guild: pick(rng, &guilds).copied() } }),
                1 | 2 => {
                    let marks = w.calling(id)?.marks(guild);
                    let (rank, pick) = (1 + rng.below(u64::from(marks.rank()) + 1) as u8, 1 + rng.below(3) as u8);
                    match price(&c.guild(guild)?.work(rank, pick)?.price) {
                        Some(item) => conjure(item),
                        None => Some(PlayerCommand::Guild { act: GuildAct::Work { guild, rank, pick } }),
                    }
                }
                3 => Some(PlayerCommand::Guild { act: GuildAct::LendHand { machine: *pick(rng, &machines())? } }),
                _ => {
                    let machine = *pick(rng, &machines())?;
                    let (had, line) = (w.factory().lines(machine), rng.below(7) as usize);
                    let lines = had.with(line, had.steps(line) + 1).unwrap_or_default();
                    let tier = w.factory().view(c, machine)?.tier;
                    match price(&c.refine_cost(machine_of(w, machine)?, tier, had, lines, 100)) {
                        Some(item) => conjure(item),
                        None => Some(PlayerCommand::Refine { machine, lines }),
                    }
                }
            }
        }
        18 if rng.below(3) == 0 => {
            Some(PlayerCommand::SetSpeed { entity: *pick(rng, &near(6000))?, speed: 1 + rng.below(100) as u8 })
        }
        18 if rng.below(2) == 0 => {
            let doors = near(6000).into_iter().filter(|e| w.building().shut(*e).is_some());
            Some(PlayerCommand::SetDoor { entity: *pick(rng, &doors.collect::<Vec<_>>())?, shut: rng.below(2) == 0 })
        }
        18 => Some(PlayerCommand::SetSwitch { entity: *pick(rng, &near(6000))?, on: rng.below(3) > 0 }),
        19 => {
            let entity = *pick(rng, &near(6000))?;
            let Stack { item, amount } = *pick(rng, &w.factory().view(c, entity)?.inside)?;
            Some(PlayerCommand::Take { entity, item, amount: 1 + rng.below(amount.into()) as u32 })
        }
        20 | 21 => {
            // Mostly what a machine can use, otherwise anything anywhere.
            let useful = |e: EntityId| -> Vec<ItemId> {
                let recipe = w.factory().view(c, e).and_then(|v| c.recipe(v.recipe?));
                let fuels = machine_of(w, e).into_iter().flat_map(|m| &c.machine(m).unwrap().fuels).map(|f| f.item);
                recipe.into_iter().flat_map(|r| &r.inputs).map(|(i, _)| *i).chain(fuels).collect()
            };
            let hungry: Vec<EntityId> = near(6000).into_iter().filter(|e| !useful(*e).is_empty()).collect();
            let entity = match one_of(&hungry, rng) {
                Some(e) if rng.below(5) > 0 => e,
                _ => *pick(rng, &near(6000))?,
            };
            let item = match pick(rng, &useful(entity)) {
                Some(item) if me.bag.count(*item) == 0 => return conjure(*item),
                Some(item) => *item,
                None => slot(rng)?.item,
            };
            let amount = 1 + rng.below(me.bag.count(item).into()) as u32;
            Some(PlayerCommand::Put { entity, item, amount })
        }
        22 => {
            let (deposit, _) = w.map().surface_deposits().min_by_key(|(_, d)| d.pos.distance2(me.pos))?;
            Some(PlayerCommand::Mine { deposit })
        }
        _ => {
            let market = market(rng)?;
            let offers = w.progress().offers(c, me.team, w.tick()).ok()?;
            match pick(rng, &offers) {
                Some(offer) if rng.below(3) == 0 => Some(PlayerCommand::Buy { market, item: offer.item, amount: 1 }),
                _ => slot(rng).map(|s| PlayerCommand::Sell { market, item: s.item, amount: s.amount }),
            }
        }
    }
}

fn from_server(w: &World, rng: &mut Rng) -> Command {
    let (name, team) = *pick(rng, &NAMES).unwrap();
    match rng.below(6) {
        0 => started(w.epoch() + rng.below(3) as u32),
        1 | 2 => leave(PlayerId(1 + rng.below(8) as u32)),
        _ => join(name, if rng.below(4) == 0 { 9 } else { team }),
    }
}

/// `Place`, `Join` and so on.
fn name_of(command: &Command) -> String {
    let text = match command {
        Command::Player { command, .. } => format!("{command:?}"),
        Command::Server { command } => format!("{command:?}"),
    };
    text.split([' ', '{']).next().unwrap().to_string()
}

fn hash(w: &World) -> StateHash {
    let bytes: Vec<u8> = w.sections().into_iter().flat_map(|s| s.bytes).collect();
    StateHash::of(&bytes)
}

struct Played {
    /// Every command with the step at which it came, and its answer.
    log: Vec<(u64, Command, Result<Option<PlayerId>, Refusal>)>,
    /// The state after so many commands and steps, now and then.
    hashes: BTreeMap<(usize, u64), StateHash>,
    done: BTreeMap<String, u32>,
    refused: BTreeMap<String, u32>,
    end: World,
}

/// Where every machine can become better from the start.
fn early_tiers() -> Content {
    let mut c = easy_content(false);
    let first = (0..c.stages.len()).min_by_key(|s| c.stages[*s].order).unwrap();
    c.machines.iter_mut().flat_map(|m| &mut m.tiers).for_each(|t| t.stage = StageId(first as u16));
    c
}

const MILL_SEED: u64 = 174;

/// One random game resumes just before a safety pin trips. In a random layout a
/// mill rarely gets a shaft, a load and enough fuel to break its pin together.
/// Leave the repair to the players so it goes through the command log and both replays.
fn strained_mill() -> World {
    let mut c = early_tiers();
    // easy_content makes every other machine free of drive, in name order.
    let hearth = c.find_machine("hearth").unwrap();
    c.machines[usize::from(hearth.0)].power_w = real_content().machine(hearth).unwrap().power_w;
    let mut w = world(c);
    w.apply(&started(1)).unwrap();
    let me = w.apply(&join(NAMES[0].0, NAMES[0].1)).unwrap().unwrap();
    let mut g = Game { w, me };
    g.conjure(&["plank", "iron_bar", "nail", "timber_beam", "peg", "iron_strap", "limestone", "barley", "iron_ore"]);
    for id in ["first_tools", "the_first_field", "fire_and_iron"] {
        let unlock = g.unlock(id);
        for (item, amount) in g.w.progress().wants(g.w.content(), TeamId(0), Goal::Unlock(unlock)).unwrap() {
            g.act(PlayerCommand::GiveForUnlock { unlock, item, amount });
        }
    }
    let at = g.pos();
    let furnace = g.place("hearth", at.x - 6000, at.z + 6000, 0);
    let mill = g.place("horse_mill", at.x + 6000, at.z + 6000, 0);
    g.connect("shaft_1", port(mill, 1), port(furnace, 3));
    g.act(PlayerCommand::SetRecipe { entity: furnace, recipe: Some(g.recipe("iron_bar")) });
    g.act(PlayerCommand::Put { entity: furnace, item: g.item("iron_ore"), amount: 30 });
    g.act(PlayerCommand::Put { entity: mill, item: g.item("barley"), amount: 10 });
    // The pin trips only after the limit is exceeded. Save under load so the
    // trip, repair and further fuel use have to happen during random play.
    let seconds = g.w.content().balance["pin_breaks_after_seconds"];
    g.run(u32::try_from(seconds).unwrap() * ff_base::STEPS_PER_SECOND as u32);
    let power = g.w.factory().view(g.w.content(), furnace).unwrap().power_pct;
    assert!((1..100).contains(&power));
    g.assert_balanced();
    loaded(&g.w, &g.w.sections()).unwrap()
}

fn play(seed: u64, commands: usize, mut w: World) -> Played {
    let mut rng = Rng::new(seed, "players");
    let mut mirror = Mirror::new(&w);
    mirror.start(&w);
    let mut p = Played {
        log: vec![],
        hashes: BTreeMap::new(),
        done: BTreeMap::new(),
        refused: BTreeMap::new(),
        end: w.clone(),
    };
    let first = NAMES.iter().map(|(name, team)| join(name, *team));
    let mut waiting: Vec<Command> = std::iter::once(started(w.epoch() + 1)).chain(first).rev().collect();
    let mut changes = vec![];
    while p.log.len() < commands {
        let command = waiting.pop().or_else(|| match rng.below(400) {
            0 => Some(from_server(&w, &mut rng)),
            1..=60 => {
                let player = PlayerId(1 + rng.below(8) as u32);
                Some(Command::Player { player, command: nonsense(&mut rng) })
            }
            _ => {
                let player = PlayerId(1 + rng.below(7) as u32);
                match w.players().get(player) {
                    Some(p) if !p.here => Some(join(&p.name, 0)),
                    _ => sensible(&w, player, &mut rng, seed.is_multiple_of(2))
                        .map(|command| Command::Player { player, command }),
                }
            }
        });
        if let Some(command) = command {
            // Looking at the whole state twice is slow, so not every refusal is looked at.
            let before = p.log.len().is_multiple_of(4).then(|| w.sections());
            let answer = w.apply(&command);
            match (&answer, before) {
                (Ok(_), _) => *p.done.entry(name_of(&command)).or_default() += 1,
                (Err(why), before) => {
                    *p.refused.entry(format!("{} {why:?}", name_of(&command))).or_default() += 1;
                    let same = before.is_none_or(|before| w.sections() == before);
                    assert!(same, "{command:?} was refused, but changed something");
                }
            }
            p.log.push((w.step(), command, answer));
        }
        if rng.below(3) == 0 {
            for _ in 0..rng.below(12) {
                w.advance();
            }
        }
        changes.extend(w.take_changes());
        if rng.below(100) == 0 {
            mirror.follow(&w, std::mem::take(&mut changes));
            assert_eq!(w.imbalance(), [], "after {} commands", p.log.len());
            p.hashes.insert((p.log.len(), w.step()), hash(&w));
        }
    }
    p.end = w;
    p
}

/// Does the same again. Saves and loads now and then when asked to.
fn again(p: &Played, saves: Option<u64>, mut w: World) -> World {
    let mut rng = saves.map(|seed| Rng::new(seed, "saves"));
    for (n, (step, command, answer)) in p.log.iter().enumerate() {
        loop {
            let expected = p.hashes.get(&(n, w.step()));
            assert!(expected.is_none_or(|h| *h == hash(&w)), "differs after {n} commands");
            if w.step() == *step {
                break;
            }
            w.advance();
        }
        if rng.as_mut().is_some_and(|r| r.below(150) == 0) {
            let saved = w.sections();
            w = loaded(&w, &saved).unwrap();
            assert!(w.sections() == saved);
        }
        assert_eq!(&w.apply(command), answer, "{command:?}");
    }
    while w.step() < p.end.step() {
        w.advance();
    }
    assert_eq!(w.imbalance(), []);
    w
}

/// Gives back which commands were carried out, and what machines have extracted, made, used
/// and burnt.
fn check(seed: u64, commands: usize) -> (BTreeSet<String>, [u64; 4]) {
    let start = if seed == MILL_SEED { strained_mill() } else { world(early_tiers()) };
    let p = play(seed, commands, start.clone());
    let good: u32 = p.done.values().sum();
    println!(
        "seed {seed}: {} commands, {good} done, {} steps, {} built things and {} parcels at the end\n{:?}\n{:?}",
        p.log.len(),
        p.end.step(),
        p.end.building().all().count(),
        p.end.parcels().len(),
        p.done,
        p.refused
    );
    // Only work during the random game counts, even when resuming a fed mill.
    let totals = |w: &World| {
        w.factory()
            .flows()
            .values()
            .fold([0; 4], |s, f| [s[0] + f.extracted, s[1] + f.made, s[2] + f.used, s[3] + f.burnt])
    };
    let (before, after) = (totals(&start), totals(&p.end));
    let sum = std::array::from_fn(|i| after[i] - before[i]);
    println!("extracted, made, used and burnt by machines: {sum:?}");
    let end = p.end.sections();
    assert!(again(&p, None, start.clone()).sections() == end, "a replay ends differently");
    assert!(again(&p, Some(seed), start).sections() == end, "saving and loading made a difference");
    (p.done.into_keys().collect(), sum)
}

#[test]
fn whatever_players_do() {
    // Every kind of command and of machine work must happen. No single game has all of it for
    // sure, and which one has changes with every number in the content. So a few may share it.
    let (mut done, mut worked) = (BTreeSet::new(), [0; 4]);
    // Those that do it soonest with today's content come first: a game takes 20 seconds.
    for seed in [174, 201, 219, MILL_SEED, 215, 226, 239, 106, 107, 201, 321, 211, 119, 117, 214, 197, 252]
        .into_iter()
        .chain(108..129)
    {
        let (more, sum) = check(seed, 15_000);
        done.extend(more);
        worked.iter_mut().zip(sum).for_each(|(all, n)| *all += n);
        if done.len() >= 32 && worked.iter().all(|n| *n > 0) {
            return;
        }
    }
    panic!("in 25 games only {done:?} were carried out, and machines did {worked:?}");
}

#[test]
fn whatever_other_players_do() {
    check(2, 30_000);
}

/// More of the same: cargo test -p ff-world --release --test random -- --ignored --nocapture
#[test]
#[ignore = "takes a minute"]
fn whatever_many_players_do() {
    for seed in 10..15 {
        check(seed, 50_000);
    }
}
