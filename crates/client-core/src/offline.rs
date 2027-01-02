//! The made-up land: one player, no server. Building, walking and machines are the real
//! ones; what is easier than in the game is said in `lib.rs`.

use crate::view::{Note, State, Vehicle, View};
use crate::walker::{reins, Riding, Walker};
use ff_animals::{Animals, Outcome, Rules};
use ff_api::{
    ApprenticeDoes, Box3, BuildKind, EntityId, Event, Ground, PlayerCommand, PlayerId, Refusal, SiteChange, SiteId,
    Stack, TeamId,
};
use ff_base::{Pos, STEPS_PER_TICK, TICKS_PER_SECOND};
use ff_building::Shape;
use ff_content::{Content, Form, ItemId, MachineId, TransportId, TransportKind};
use ff_factory::Factory;
use ff_protocol::{ApprenticeSeen, BodyNews, Doing, ONE_ACT_TICKS};
use ff_terrain::Cleared;
use std::collections::VecDeque;

/// A bag that never gets empty: this much of everything solid.
const PLENTY: u32 = 5000;

pub struct Offline {
    factory: Factory,
    /// `None` only with content in which their numbers are missing.
    animals: Option<Animals>,
    step: u64,
    next_entity: u32,
    next_number: u32,
    waiting: VecDeque<(u32, PlayerCommand)>,
    part: f32,
    /// The tick from which the last act no longer shows.
    act_ends: u64,
}

fn plenty(content: &Content) -> Vec<Option<Stack>> {
    let solid = (0u16..).zip(&content.items).filter(|(_, i)| i.form == Form::Solid);
    solid.map(|(i, _)| Some(Stack { item: ff_content::ItemId(i), amount: PLENTY })).collect()
}

/// Ticks along a belt, with an item every 60 cm when it is full, as in the world.
fn travel(length_mm: u32, gap: u32) -> u32 {
    length_mm.saturating_mul(gap).div_ceil(600).max(gap)
}

impl Offline {
    pub fn new(view: &mut View) -> Self {
        view.state = State::Playing;
        view.player = Some(PlayerId(1));
        view.does.player = PlayerId(1);
        view.walker = Walker::at(view.land.start(TeamId(0)));
        view.slots = plenty(&view.content);
        view.unlocks = None;
        let first = (0u16..).zip(&view.content.stages).min_by_key(|(_, s)| s.order);
        view.progress.stage = ff_content::StageId(first.map_or(0, |(i, _)| i));
        let mut factory = Factory::new(&view.content, view.land.sites());
        for site in (0..view.land.sites()).map(SiteId) {
            let online = SiteChange::Online { team: view.team, online: true };
            // Nobody else has said so before.
            let _ = factory.change(&view.content, site, &online);
        }
        let animals = Rules::new(&view.content, view.land.scale()).ok().map(Animals::new);
        Self {
            factory,
            animals,
            step: 0,
            next_entity: 1,
            next_number: 1,
            waiting: VecDeque::new(),
            part: 0.0,
            act_ends: 0,
        }
    }

    pub fn send(&mut self, command: PlayerCommand) -> u32 {
        let number = self.next_number;
        self.next_number += 1;
        self.waiting.push_back((number, command));
        number
    }

    pub fn factory(&self) -> (&Factory, f32) {
        (&self.factory, self.part)
    }

    /// For measurements.
    #[cfg(test)]
    pub fn replace(&mut self, factory: Factory) {
        self.factory = factory;
    }

    pub fn moment(&self) -> (u64, f32) {
        (self.step / STEPS_PER_TICK, self.part)
    }

    pub fn update(&mut self, view: &mut View, microseconds: u64) {
        for _ in 0..view.walker.steps(microseconds) {
            while let Some((number, command)) = self.waiting.pop_front() {
                let act = Doing::of(&command);
                let done = self.run(view, command.clone());
                if let (Ok(()), Some((doing, at))) = (&done, act) {
                    let drinks = |item| view.content.fare(item).is_some_and(|f| f.drink);
                    let doing = match command {
                        PlayerCommand::Eat { item } if drinks(item) => Doing::Drinking {},
                        _ => doing,
                    };
                    self.show_act(view, doing, at);
                    view.does.in_hand = match command {
                        PlayerCommand::Eat { item } | PlayerCommand::Treat { item, .. } => Some(item),
                        _ => None,
                    };
                }
                view.notes.push(done.map_or_else(|why| Note::Refused { number, why }, |()| Note::Done { number }));
            }
            self.ride(view);
            let View { walker, land, felled, building, .. } = view;
            walker.step(Cleared { map: land, felled }, building);
            self.step += 1;
            if self.step.is_multiple_of(STEPS_PER_TICK) {
                self.factory.tick(&view.content);
                self.show_apprentices(view, self.step / STEPS_PER_TICK);
            }
        }
        self.show_vehicles(view);
        let tick = self.step / STEPS_PER_TICK;
        if view.does.doing != (Doing::Idle {}) && tick >= self.act_ends {
            view.does = BodyNews { since: tick, look: view.does.look, ..BodyNews::nothing(view.does.player) };
        }
        let steps = (self.step % STEPS_PER_TICK) as f32 + view.walker.part() as f32 / 1000.0;
        self.part = steps / STEPS_PER_TICK as f32;
    }

    /// Here everything is a single act, also gathering and crafting, which give nothing.
    fn show_act(&mut self, view: &mut View, doing: Doing, at: Option<EntityId>) {
        let tick = self.step / STEPS_PER_TICK;
        let newest = (doing == Doing::Building {}).then(|| EntityId(self.next_entity - 1));
        let since = if view.does.doing == doing && tick < self.act_ends && doing.takes() == ONE_ACT_TICKS {
            view.does.since
        } else {
            tick
        };
        view.does = BodyNews { doing, since, at: at.or(newest), ..view.does };
        self.act_ends = tick + doing.takes();
    }

    fn run(&mut self, view: &mut View, command: PlayerCommand) -> Result<(), Refusal> {
        // The cage of a mine needs no server: the films are made without one.
        if command == (PlayerCommand::Exit {}) {
            let to = view.land.cage_ride(view.walker.pos).flatten().ok_or(Refusal::NotPossibleHere {})?;
            view.walker.put(to);
            return Ok(());
        }
        view.can(&command)?;
        if let Some(done) = self.use_vehicle(view, &command) {
            return done;
        }
        let one = |v: &View, e| Ok((v.site_of(e).ok_or(Refusal::NoSuchThing {})?, e));
        let (site, change) = match command {
            PlayerCommand::Place { .. } | PlayerCommand::PlaceLine { .. } => return self.build(view, &command),
            PlayerCommand::SetLook { look } => {
                view.does.look = look;
                return Ok(());
            }
            PlayerCommand::Remove { entity } | PlayerCommand::RemoveSpilling { entity } => {
                return self.remove(view, entity)
            }
            PlayerCommand::Replace { entity, kind } => return self.relay(view, entity, kind),
            PlayerCommand::Refit { entity, kind } => return self.refit(view, entity, kind),
            PlayerCommand::RemoveMany { entities } => {
                // All have been looked at above. A line may have gone already with its machine.
                for entity in entities.iter() {
                    let _ = self.run(view, PlayerCommand::Remove { entity });
                }
                return Ok(());
            }
            PlayerCommand::SetRecipe { entity, recipe } | PlayerCommand::SetRecipeSpilling { entity, recipe } => {
                let (site, entity) = one(view, entity)?;
                (site, SiteChange::SetRecipe { entity, recipe })
            }
            PlayerCommand::SetSwitch { entity, on } => {
                let (site, entity) = one(view, entity)?;
                (site, SiteChange::SetSwitch { entity, on })
            }
            PlayerCommand::Arrange { entity: Some(entity), order } => {
                let (site, entity) = one(view, entity)?;
                (site, SiteChange::Arrange { entity, order })
            }
            PlayerCommand::Arrange { entity: None, .. } | PlayerCommand::SplitStack { .. } => return Ok(()),
            PlayerCommand::SetRank { entity, rank } => {
                let (site, entity) = one(view, entity)?;
                (site, SiteChange::SetRank { entity, rank })
            }
            PlayerCommand::Wire { from, to, on } => {
                let (site, from) = one(view, from)?;
                (site, SiteChange::Wire { from, to, on })
            }
            PlayerCommand::SetSignal { entity, signal } => {
                let (site, entity) = one(view, entity)?;
                (site, SiteChange::SetSignal { entity, signal })
            }
            PlayerCommand::SetSpeed { entity, speed } => {
                let (site, entity) = one(view, entity)?;
                (site, SiteChange::SetSpeed { entity, speed })
            }
            PlayerCommand::ResetPin { entity } => {
                let (site, entity) = one(view, entity)?;
                (site, SiteChange::ResetPin { entity })
            }
            PlayerCommand::SetFilter { entity, port, filter } => {
                let (site, entity) = one(view, entity)?;
                (site, SiteChange::SetFilter { entity, port, filter })
            }
            PlayerCommand::SetStoreLimit { entity, item, most } => {
                let (site, entity) = one(view, entity)?;
                (site, SiteChange::SetStoreLimit { entity, item, most })
            }
            PlayerCommand::SetStoreLabel { entity, label } => {
                let (site, entity) = one(view, entity)?;
                (site, SiteChange::SetStoreLabel { entity, label })
            }
            PlayerCommand::Upgrade { entity } => {
                let (site, entity) = one(view, entity)?;
                (site, SiteChange::Upgrade { entity })
            }
            PlayerCommand::PlacePart { machine, item } => {
                let (site, entity) = one(view, machine)?;
                if self.factory.key_part(&view.content, entity) != Some(item) {
                    return Err(Refusal::NotPossibleHere {});
                }
                (site, SiteChange::KeyPart { entity, inside: true })
            }
            PlayerCommand::SetPart { machine, slot, item } => {
                let (site, entity) = one(view, machine)?;
                (site, SiteChange::SetPart { entity, slot, item })
            }
            PlayerCommand::Refine { machine, lines } => {
                let (site, entity) = one(view, machine)?;
                (site, SiteChange::Refine { entity, lines })
            }
            PlayerCommand::Muffle { machine, on } => {
                let (site, entity) = one(view, machine)?;
                (site, SiteChange::Muffle { entity, on })
            }
            PlayerCommand::SetDoor { entity, shut } => {
                view.set_door(entity, shut);
                return Ok(());
            }
            PlayerCommand::Take { entity, item, amount } => {
                let (site, entity) = one(view, entity)?;
                (site, SiteChange::Take { entity, item, amount })
            }
            PlayerCommand::Put { entity, item, amount } => {
                let (site, entity) = one(view, entity)?;
                (site, SiteChange::Put { entity, item, amount })
            }
            // The bag already holds everything, and nothing is locked.
            PlayerCommand::Mine { .. }
            | PlayerCommand::Chop { .. }
            | PlayerCommand::ChooseTrades { .. }
            | PlayerCommand::SetSkill { .. }
            | PlayerCommand::Eat { .. }
            | PlayerCommand::DrinkWater {}
            | PlayerCommand::Treat { .. }
            | PlayerCommand::ChooseGuild { .. }
            | PlayerCommand::Guild { .. }
            | PlayerCommand::Ground { .. }
            | PlayerCommand::CraftByHand { .. }
            | PlayerCommand::StopCrafting {}
            | PlayerCommand::StopGathering {}
            | PlayerCommand::Grow {}
            | PlayerCommand::GiveForUnlock { .. }
            | PlayerCommand::GiveForStage { .. }
            | PlayerCommand::GiveForClock { .. }
            | PlayerCommand::KeepDrawing { .. }
            | PlayerCommand::Sell { .. }
            | PlayerCommand::Buy { .. }
            | PlayerCommand::AcceptOrder { .. }
            | PlayerCommand::AskVillage { .. }
            | PlayerCommand::DeliverOrder { .. }
            | PlayerCommand::GiveForWork { .. } => return Ok(()),
            // There is no other team, so every mark is free.
            PlayerCommand::SetCrest { crest } => {
                if !(1..=ff_api::CRESTS).contains(&crest) {
                    return Err(Refusal::Invalid {});
                }
                view.progress.crests = vec![(view.team, crest)];
                return Ok(());
            }
            PlayerCommand::Aim { at } => {
                view.progress.aim = at;
                return Ok(());
            }
            // Nobody raids on the made-up land.
            PlayerCommand::SignUp { .. }
            | PlayerCommand::CancelSignUp {}
            | PlayerCommand::WakeAt { .. }
            | PlayerCommand::Damage { .. }
            | PlayerCommand::Steal { .. }
            | PlayerCommand::DropPart {}
            | PlayerCommand::PickUpPart {}
            | PlayerCommand::Cross { .. }
            | PlayerCommand::Exit {}
            | PlayerCommand::BeatTool { .. }
            | PlayerCommand::Repair { .. }
            | PlayerCommand::Quench { .. }
            | PlayerCommand::Coax { .. }
            | PlayerCommand::TurnHour { .. }
            | PlayerCommand::Release { .. }
            | PlayerCommand::Sluice { .. }
            | PlayerCommand::Teach { .. }
            | PlayerCommand::Wind { .. }
            | PlayerCommand::PickUpFind { .. }
            | PlayerCommand::Raise { .. }
            | PlayerCommand::TreatMate { .. }
            | PlayerCommand::DigCellar { .. }
            | PlayerCommand::SteerSpider { .. }
            | PlayerCommand::TakeSpider { .. }
            | PlayerCommand::UseHomingStone {}
            // Nor is there anybody to fight.
            | PlayerCommand::Draw {}
            | PlayerCommand::Sheathe {}
            | PlayerCommand::Equip { .. }
            | PlayerCommand::Mend { .. }
            | PlayerCommand::Forge { .. }
            | PlayerCommand::Gear { .. }
            | PlayerCommand::Fight { .. } => return Err(Refusal::NotPossibleHere {}),
            // Done above.
            PlayerCommand::Mount { .. }
            | PlayerCommand::Dismount {}
            // Nothing walks by itself without a server.
            | PlayerCommand::CallHorse {}
            | PlayerCommand::Heel { .. }
            | PlayerCommand::UseSkill {}
            // Nor is there an expedition.
            | PlayerCommand::Pocket { .. }
            | PlayerCommand::DropItems { .. }
            // Carts drive on a server only.
            | PlayerCommand::SetRoute { .. }
            | PlayerCommand::AssignCart { .. }
            // A team's map is the server's.
            | PlayerCommand::Mark { .. }
            | PlayerCommand::Unmark { .. }
            | PlayerCommand::OfferTrade { .. }
            // There is nobody to trade with.
            | PlayerCommand::DealOffer { .. }
            | PlayerCommand::DealAgree { .. }
            | PlayerCommand::DealEnd { .. }
            // Nor anything great that calls.
            | PlayerCommand::GiveToCall { .. }
            // Nor hands that hold a crank.
            | PlayerCommand::Crank { .. }
            | PlayerCommand::RobCart { .. }
            | PlayerCommand::RobStore { .. } => return Err(Refusal::NotPossibleHere {}),
            PlayerCommand::Move { .. } | PlayerCommand::Creep { .. } => return Err(Refusal::Invalid {}),
        };
        self.factory.change(&view.content, site, &change).map(|_| ())
    }

    /// The horses go the same steps as the player's own copy in `walker`.
    fn ride(&mut self, view: &mut View) {
        let (Some(animals), input) = (&mut self.animals, view.walker.input) else { return };
        let outcomes = animals.step(
            &view.content,
            self.step,
            &|_| Some(reins(&input)),
            &*view.land,
            &(&view.cleared(), &view.building),
        );
        for outcome in outcomes {
            view.notes.push(Note::Event(match outcome {
                Outcome::Burnt { .. } => continue,
                Outcome::Down { entity, rider } => {
                    if let Some((_, pos)) = rider {
                        view.walker.put(pos);
                    }
                    Event::HorseDown { entity, thrown: rider.map(|(player, _)| player) }
                }
                Outcome::Up { entity } => Event::HorseUp { entity },
            }));
        }
    }

    /// `None` when the command is about something else.
    fn use_vehicle(&mut self, view: &mut View, command: &PlayerCommand) -> Option<Result<(), Refusal>> {
        let animals = self.animals.as_mut()?;
        let (me, land) = (view.player?, view.land.clone());
        let c = view.content.clone();
        Some(match *command {
            PlayerCommand::Place { kind: BuildKind::Vehicle { id }, pos, turn } => {
                let limits = animals.limits(&c, id);
                let Some(pos) = ff_animals::put_down(&c, &limits, id, pos, &*land) else {
                    return Some(Err(Refusal::NotPossibleHere {}));
                };
                let free = animals.check_add(&c, id, view.team, pos, &*land, &(&*land, &view.building));
                free.map(|()| {
                    animals.add(&c, EntityId(self.next_entity), id, view.team, pos, u16::from(turn.get()) << 14);
                    self.next_entity += 1;
                })
            }
            PlayerCommand::Mount { entity } => {
                let who = (me, view.team, view.walker.pos);
                let done = animals.mount(entity, who, &|_| true, &*land, &(&*land, &view.building));
                if let (Ok(_), Some(m)) = (&done, animals.get(entity)) {
                    view.walker.put(m.pos);
                    let mut limits = animals.limits(&c, m.kind).paced(animals.traits(entity).pace);
                    let carried: Vec<_> = m.luggage.items().collect();
                    if ff_animals::cold(&c, m.kind, &carried) {
                        limits = limits.cold();
                    }
                    view.walker.riding = Some(Riding { entity, gait: m.gait, limits, seat: None });
                }
                done.map(|_| ())
            }
            PlayerCommand::Dismount {} => {
                if animals.aloft(&c, me, &*land, &(&*land, &view.building)) {
                    return Some(Err(Refusal::NotPossibleHere {}));
                }
                animals.dismount(me, &*land, &(&*land, &view.building)).map(|pos| view.walker.put(pos))
            }
            PlayerCommand::Take { entity, item, amount } => {
                let mut luggage = animals.get(entity)?.luggage.clone();
                luggage.take(&vec![(item, amount)]).map(|()| animals.set_luggage(entity, luggage))
            }
            PlayerCommand::Put { entity, item, amount } => {
                let mut luggage = animals.get(entity)?.luggage.clone();
                luggage.put(&c, &vec![(item, amount)]).map(|()| animals.set_luggage(entity, luggage))
            }
            PlayerCommand::Remove { entity } => {
                animals.get(entity)?;
                animals.check_remove(&c, entity, view.team).map(|_| ()).map(|()| drop(animals.remove(entity)))
            }
            _ => return None,
        })
    }

    /// Nobody can teach one here, so each apprentice goes the same round beside its stand: it gathers, crafts and
    /// comes home.
    fn show_apprentices(&self, view: &mut View, tick: u64) {
        let stands: Vec<EntityId> =
            view.building.all().map(|(id, _)| id).filter(|id| view.is_apprentice_stand(*id)).collect();
        let log = view.content.find_item("oak_log").unwrap_or(ItemId(0));
        for stand in stands {
            let Some((home, _)) = view.stands_at(stand) else { continue };
            let beside = |x: i32, z: i32| {
                let (x, z) = (home.x + x, home.z + z);
                Pos::new(x, view.land.height(x, z), z)
            };
            let (tree, bench) = (beside(-4000, -4000), beside(3000, -5000));
            let (walks, still) = (ApprenticeDoes::Walks {}, ApprenticeDoes::Handles {});
            let round = [
                (home, tree, 4, walks),
                (tree, tree, 6, ApprenticeDoes::Gathers { item: log }),
                (tree, bench, 5, walks),
                (bench, bench, 5, ApprenticeDoes::Crafts {}),
                (bench, home, 4, walks),
                (home, home, 2, still),
                (home, home, 3, ApprenticeDoes::Idle {}),
            ];
            let whole: u64 = round.iter().map(|r| r.2).sum();
            let mut since = tick - tick % (whole * TICKS_PER_SECOND);
            for (from, to, seconds, does) in round {
                let until = since + seconds * TICKS_PER_SECOND;
                if tick < until {
                    let until = if from == to { since } else { until };
                    let (team, holds) = (view.team, None);
                    let a = ApprenticeSeen { stand, team, from, to, since, until, does, holds, legs: 6, minutes: 5 };
                    let before = view.apprentices.remove(&stand);
                    let shown = view.shown_apprentice(before, a, tick);
                    view.apprentices.insert(stand, shown);
                    break;
                }
                since = until;
            }
        }
    }

    fn show_vehicles(&self, view: &mut View) {
        view.vehicles.clear();
        let Some(animals) = &self.animals else { return };
        for (entity, m) in animals.all() {
            view.add_vehicle(Vehicle {
                entity,
                kind: m.kind,
                team: m.team,
                feet: [m.pos.x.into(), m.pos.y.into(), m.pos.z.into()],
                pos: m.pos,
                heading: m.gait.heading,
                speed: m.gait.mm_per_s(view.land.scale()),
                rider: m.rider,
                rider_away: false,
                health_pct: animals.health_pct(&view.content, entity),
                down: m.down > 0,
                traits: animals.traits(entity),
                young: animals.is_young(entity),
                // Nothing walks by itself without a server.
                hound: None,
                luggage: Some(m.luggage.items().map(|(item, amount)| Stack { item, amount }).collect()),
            });
        }
    }

    fn split(&mut self, view: &mut View, kind: TransportId, pos: Pos, turn: u8) -> Result<(), Refusal> {
        let (content, land, bodies) = (view.content.clone(), view.land.clone(), view.bodies());
        let on = (view.team, land.site_at(pos.x, pos.z));
        let ids = [self.next_entity, self.next_entity + 1, self.next_entity + 2].map(EntityId);
        let split = view.building.plan_onto_belt(&content, &*land, &bodies, on, kind, pos, turn, ids[0])?;
        let [a, b] = &split.halves;
        let Shape::Line { kind: of, .. } = a.built.shape else { return Err(Refusal::Invalid {}) };
        let gap = content.transport(of).ok_or(Refusal::NoSuchThing {})?.gap_ticks.max(1);
        let change = SiteChange::Split {
            entity: split.belt,
            junction: ids[0],
            kind,
            inlet: split.sides[0],
            outlet: split.sides[1],
            first: ids[1],
            second: ids[2],
            travel_first: travel(a.length_mm, gap),
            travel_second: travel(b.length_mm, gap),
        };
        self.factory.change(&content, on.1, &change)?;
        self.next_entity += 3;
        view.hide(split.belt);
        let mut put = vec![split.block];
        put.extend(split.halves);
        for (entity, plan) in ids.into_iter().zip(put) {
            view.show(entity, plan.built);
        }
        Ok(())
    }

    fn build(&mut self, view: &mut View, command: &PlayerCommand) -> Result<(), Refusal> {
        let plan = view.plan(command)?;
        if let PlayerCommand::Place { kind: BuildKind::Junction { id }, pos, turn } = *command {
            let clear = view.building.plan_block(
                &view.content,
                &*view.land,
                &view.bodies(),
                view.team,
                plan.built.site,
                &BuildKind::Junction { id },
                pos,
                turn.get(),
            );
            if clear == Err(Refusal::Blocked {}) {
                return self.split(view, id, pos, turn.get());
            }
        }
        let entity = EntityId(self.next_entity);
        let content = &view.content;
        let change = match &plan.built.shape {
            Shape::Block { kind: BuildKind::Machine { id }, pos, turn } => {
                let size = content.machine(*id).ok_or(Refusal::NoSuchThing {})?.size;
                let deposit = view.deposit(&BuildKind::Machine { id: *id }, &Box3::standing(*pos, size, *turn))?;
                Some(SiteChange::AddMachine { entity, kind: *id, deposit, team: plan.built.team })
            }
            Shape::Block { kind: BuildKind::Junction { id }, .. } => {
                Some(SiteChange::AddJunction { entity, kind: *id, team: plan.built.team })
            }
            Shape::Block { kind: BuildKind::Structure { .. } | BuildKind::Vehicle { .. }, .. } => None,
            Shape::Line { kind, from, to, .. } => {
                let t = content.transport(*kind).ok_or(Refusal::NoSuchThing {})?;
                let (kind, from, to) = (*kind, *from, *to);
                Some(match t.kind {
                    TransportKind::Shaft => SiteChange::AddShaft { entity, kind, a: from, b: to },
                    TransportKind::Pipe => {
                        let height = |end| view.building.port(content, end).map_or(0, |p| p.pos.y);
                        SiteChange::AddPipe { entity, kind, from, to, heights: (height(from), height(to)) }
                    }
                    _ => {
                        let gap = t.gap_ticks.max(1);
                        SiteChange::AddBelt { entity, kind, from, to, travel: travel(plan.length_mm, gap), gap }
                    }
                })
            }
        };
        if let Some(change) = change {
            self.factory.change(content, plan.built.site, &change)?;
        }
        self.next_entity += 1;
        let site = plan.built.site;
        view.show(entity, plan.built);
        // As from a server, so that it builds itself and is heard.
        view.notes.push(Note::Event(Event::Placed { entity, site, by: PlayerId(1) }));
        Ok(())
    }

    fn relay(&mut self, view: &mut View, entity: EntityId, kind: TransportId) -> Result<(), Refusal> {
        let plan = view.building.plan_relay(&view.content, entity, kind)?;
        let gap = view.content.transport(kind).ok_or(Refusal::NoSuchThing {})?.gap_ticks.max(1);
        let new = EntityId(self.next_entity);
        let change = SiteChange::Relay { entity, new, kind, travel: travel(plan.length_mm, gap), gap };
        self.factory.change(&view.content, plan.built.site, &change)?;
        self.next_entity += 1;
        view.hide(entity);
        view.show(new, plan.built);
        Ok(())
    }

    fn refit(&mut self, view: &mut View, entity: EntityId, kind: MachineId) -> Result<(), Refusal> {
        let site = view.site_of(entity).ok_or(Refusal::NoSuchThing {})?;
        let change = SiteChange::Refit { entity, kind };
        self.factory.check(&view.content, site, &change)?;
        let (content, land, bodies) = (view.content.clone(), view.land.clone(), view.bodies());
        let (block, lines) = view.building.plan_refit(&content, &*land, &bodies, entity, kind)?;
        let mut relays = vec![];
        for (old, plan) in lines {
            if view.building.get(old).is_some_and(|b| b.shape == plan.built.shape) {
                continue;
            }
            let Shape::Line { kind, .. } = plan.built.shape else { return Err(Refusal::Invalid {}) };
            let transport = content.transport(kind).ok_or(Refusal::NoSuchThing {})?;
            let belt = matches!(transport.kind, TransportKind::Belt | TransportKind::Lift);
            let gap = transport.gap_ticks.max(1);
            let new = if belt { EntityId(self.next_entity + relays.len() as u32) } else { old };
            let relay = SiteChange::Relay { entity: old, new, kind, travel: travel(plan.length_mm, gap), gap };
            if belt {
                self.factory.check(&content, site, &relay)?;
            }
            relays.push((old, new, plan, belt.then_some(relay)));
        }
        self.factory.change(&content, site, &change)?;
        view.show(entity, block.built);
        for (old, new, plan, relay) in relays {
            if let Some(relay) = relay {
                self.factory.change(&content, site, &relay)?;
                self.next_entity = self.next_entity.max(new.0 + 1);
                view.hide(old);
            }
            view.show(new, plan.built);
        }
        Ok(())
    }

    /// The lines that hang on it go first.
    fn remove(&mut self, view: &mut View, entity: EntityId) -> Result<(), Refusal> {
        for gone in view.building.removal(entity).into_iter().rev() {
            let site = view.site_of(gone).unwrap_or(SiteId(0));
            // Walls and floors are no part of the factory.
            let _ = self.factory.change(&view.content, site, &SiteChange::Remove { entity: gone });
            view.hide(gone);
        }
        Ok(())
    }
}
