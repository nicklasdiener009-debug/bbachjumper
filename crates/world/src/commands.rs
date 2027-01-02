//! What commands do. Each one checks everything first and only then changes anything, so a
//! refused command leaves no trace.

use crate::apprentice::Chore;
use crate::watch::WINDING_KEY;
use crate::{stacks, World};
use ff_api::{
    Audience, Box3, BuildKind, Command, Deposit, DepositId, EntityId, Event, Look, PlayerCommand, PlayerId, PortRef,
    Refusal, ServerCommand, SiteChange, SiteId, Solids, Stack, TeamId, GATHER_REACH_MM, MOST_ARRANGED,
};
use ff_base::Pos;
use ff_building::Shape;
use ff_content::{
    Ability, Amounts, ClockId, Form, ItemId, Machine, MachineId, MachineKind, RecipeId, Source, TransportId,
    TransportKind, UnlockId,
};
use ff_players::{body, Bag, Input};
use ff_progress::{Bonus, Done, Goal};
use ff_terrain::OrePlace;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// How far hands reach (starting value).
pub(crate) const HAND_REACH_MM: u64 = 6000;
/// A guild clock is a tower: it is reached from anywhere round it.
const CLOCK_REACH_MM: u64 = 20_000;
/// How far away something can be put up or taken down (starting value).
pub(crate) const BUILD_REACH_MM: u64 = 25_000;
/// Between two items on a belt (starting value).
const ITEM_SPACING_MM: u64 = 600;
/// An extractor stands at most this far above or below its deposit. Less than the height
/// of an extractor, so two of them can't share one.
const DEPOSIT_DEPTH_MM: u32 = 3000;
/// The machine at which goods are sold and bought.
pub(crate) const MARKET: &str = "market_hall";

/// The player who gave the command.
#[derive(Clone, Copy)]
pub(crate) struct Who {
    pub id: PlayerId,
    pub team: TeamId,
    pub pos: Pos,
}

/// Buildings that go together. Two machines may share a line, and it goes only once.
#[derive(Default)]
pub(crate) struct Going {
    lines: BTreeSet<EntityId>,
    blocks: BTreeSet<EntityId>,
    /// What is only being raised.
    pub(crate) outlines: BTreeSet<EntityId>,
}

impl Going {
    /// One building, with nothing joined to it.
    pub(crate) fn blocks(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.blocks.iter().copied()
    }

    pub(crate) fn only_one_block(&self) -> bool {
        self.lines.is_empty() && self.blocks.len() == 1
    }
}

const HOLLOW_HEART: &str = "hollow_heart";

impl World {
    /// Carries out one command at the start of a step, or changes nothing. Gives the new player's number for `Join`.
    pub fn apply(&mut self, command: &Command) -> Result<Option<PlayerId>, Refusal> {
        match command {
            Command::Server { command } => self.server(command),
            Command::Player { player, command } => {
                let rod = self.listens(*player).map(|_| self.rod(*player));
                self.watch_homing(|world| world.player(*player, command))?;
                // nobody begins with a quick rod and hears the answer with a fine one
                if rod.is_some_and(|rod| rod != self.rod(*player)) {
                    self.stop_listening(*player);
                }
                Ok(None)
            }
        }
    }

    fn server(&mut self, command: &ServerCommand) -> Result<Option<PlayerId>, Refusal> {
        use ServerCommand::*;
        if self.expedition.is_some()
            && !matches!(
                command,
                Started { .. }
                    | Join { .. }
                    | Leave { .. }
                    | Admit { .. }
                    | TurnAway { .. }
                    | Settled { .. }
                    | CarryPieces { .. }
                    | TeamAhead { .. }
                    | TeamWants { .. }
            )
        {
            return Err(Refusal::NotPossibleHere {});
        }
        match command {
            OpenRound { size } => self.open_round(*size).map(|()| None),
            Admit { group } => self.admit(group).map(|()| None),
            TurnAway { trip } => {
                self.expedition.as_mut().ok_or(Refusal::NotPossibleHere {})?.round.turn_away(*trip).map(|()| None)
            }
            Settled { trip } => {
                self.expedition.as_mut().ok_or(Refusal::NotPossibleHere {})?.settled(*trip);
                self.carried.remove(trip);
                Ok(None)
            }
            ServerCommand::Depart { player, home, host } => self.depart(*player, *home, *host).map(|()| None),
            ServerCommand::TripOpened { trip } => {
                if let Some(t) = &mut self.travel {
                    t.trips.opened(*trip);
                }
                Ok(None)
            }
            ServerCommand::TripEnded { trip, goods } => self.trip_ended(*trip, goods).map(|()| None),
            ServerCommand::Started { epoch } => {
                if *epoch <= self.epoch {
                    return Err(Refusal::Invalid {});
                }
                if let Some(travel) = &mut self.travel {
                    travel.trips.start(*epoch);
                }
                self.epoch = *epoch;
                let here: Vec<PlayerId> = self.players.all().filter(|(_, p)| p.here).map(|(id, _)| id).collect();
                here.into_iter().try_for_each(|id| self.leave(id))?;
                Ok(None)
            }
            ServerCommand::Join { name, team } => self.join(name, *team).map(Some),
            ServerCommand::Leave { player } => self.leave(*player).map(|()| None),
            ServerCommand::HourAhead { hour, in_ticks } => self.hour_ahead(*hour, *in_ticks).map(|()| None),
            ServerCommand::RaidOpens { raid, hour, team, side, raiders } => {
                self.raid_opens(*raid, *hour, *team, *side, *raiders).map(|()| None)
            }
            ServerCommand::NoRaid { team, hour } => self.no_raid(*team, *hour).map(|()| None),
            ServerCommand::RaidCloses { raid, called_off } => self.raid_closes(*raid, *called_off).map(|()| None),
            ServerCommand::VisitRaid { raid, name, trip, goods } => self.visit(*raid, name, *trip, goods).map(Some),
            ServerCommand::CarryPieces { trip, pieces } => {
                self.carry_pieces(*trip, pieces);
                Ok(None)
            }
            ServerCommand::NeverWent { trip } => {
                self.never_went(*trip);
                Ok(None)
            }
            ServerCommand::RaidedThere { trip, deeds } => {
                self.raided_there(*trip, *deeds);
                Ok(None)
            }
            ServerCommand::TeamWants { team, kinds } => self.team_wants(*team, kinds).map(|()| None),
            ServerCommand::TeamAhead { team, stage, makes } => self.team_ahead(*team, *stage, makes).map(|()| None),
            ServerCommand::VisitSettled { trip } => self.visit_settled(*trip).map(|()| None),
            ServerCommand::MatchHere { hour } => self.match_here(*hour).map(|()| None),
        }
    }

    /// A known name comes back as the same player, in the team it has always been in.
    fn join(&mut self, name: &str, team: TeamId) -> Result<PlayerId, Refusal> {
        if self.players.all().any(|(id, p)| p.name == name && self.trips().is_some_and(|t| t.away(id).is_some())) {
            return Err(Refusal::Busy {});
        }
        if self.players.all().any(|(id, p)| p.name == name && self.round().is_some_and(|r| r.finished(id))) {
            return Err(Refusal::Busy {});
        }
        let known = self.players.all().find(|(id, p)| p.name == name && p.team.0 < 1 << 15 && !self.is_guest(*id));
        let team = known.map_or(team, |(_, p)| p.team);
        let new_team = match self.progress.team(team) {
            Some(_) => None,
            None => {
                let mut progress = self.progress.clone();
                progress.add_team(&self.content, team, self.delivery_pct(1))?;
                Some(progress)
            }
        };
        let first = !self.is_online(team);
        let player = self.players.join(name, team, self.map.start(team), self.most_players())?;
        if let Some(e) = &mut self.expedition {
            e.round.connected(player);
        }
        self.left.remove(&player);
        if self.round().is_none() {
            self.begin_ground(team);
        }
        self.raider_is_back(player);
        self.stand_free(player);
        self.tag_pieces(player);
        self.retune(player);
        if let Some(progress) = new_team {
            self.progress = progress;
        }
        if first {
            self.tell_sites(team, true);
        }
        // Everybody who ever joined counts, here or not: nobody gains by staying away.
        let members = self.players.all().filter(|(_, p)| p.team == team).count();
        self.progress.set_delivery_pct(team, self.delivery_pct(members))?;
        self.settle_crest(team);
        self.events.push((Audience::World {}, Event::Joined { player, name: name.into(), team }));
        self.tell_homecoming(player);
        self.tell_absence(player, team);
        self.tell_contest(player);
        Ok(player)
    }

    pub(crate) fn is_online(&self, team: TeamId) -> bool {
        self.players.all().any(|(_, p)| p.here && p.team == team)
    }

    /// A team can build on every site.
    pub(crate) fn tell_sites(&mut self, team: TeamId, online: bool) {
        for site in 0..self.map.sites() {
            self.change(SiteId(site), SiteChange::Online { team, online });
        }
    }

    /// What a team of so many delivers of the full amount for a stage.
    pub(crate) fn delivery_pct(&self, members: usize) -> u16 {
        self.number(&format!("team_delivery_pct_{members}"), 100).clamp(1, 100) as u16
    }

    /// Something may have been built where a body was put away or a new one appears. Then
    /// it stands on top.
    pub(crate) fn stand_free(&mut self, player: PlayerId) {
        let Some(old) = self.players.get(player).map(|p| p.pos) else { return };
        let (mut pos, factor) = (old, self.factor(player));
        loop {
            let mut top = pos.y;
            (&self.woods.cleared(&self.map), &self.building)
                .solids(&body(pos, factor), &mut |b| top = top.max(b.high.y));
            if top == pos.y {
                break;
            }
            pos.y = top;
        }
        if pos != old {
            self.players.put(player, pos);
        }
    }

    pub(crate) fn leave(&mut self, player: PlayerId) -> Result<(), Refusal> {
        self.players.leave(player)?;
        let now = self.tick();
        if let Some(e) = &mut self.expedition {
            e.round.disconnected(now, player);
        }
        if let Some(team) = self.players.get(player).map(|p| p.team).filter(|t| !self.is_online(*t)) {
            self.tell_sites(team, false);
        }
        self.let_go(player);
        self.let_cranks_of(player);
        self.let_spider_go(player);
        if let Some(team) = self.players.get(player).map(|p| p.team) {
            self.note_absence(player, team);
        }
        self.left.insert(player, self.step);
        self.raider_is_gone(player);
        self.watch_deals();
        self.events.push((Audience::World {}, Event::Left { player }));
        Ok(())
    }

    pub(crate) fn player(&mut self, id: PlayerId, command: &PlayerCommand) -> Result<(), Refusal> {
        let player = self.players.get(id).filter(|p| p.here).ok_or(Refusal::NotInGame {})?;
        let who = Who { id, team: player.team, pos: player.pos };
        // A raider from another world only walks, fights and raids.
        // Of taking things, only what goes into a raider's sack.
        let elsewhere = matches!(command, PlayerCommand::Take { entity, .. } if !self.raids_at(who, *entity));
        if self.is_guest(id) && (!guests_may(command) || elsewhere) {
            return Err(Refusal::NotYours {});
        }
        // Building and working what is built is for small hands, where the sizes differ.
        // A dropped parcel is picked up at any size, and what raiders may do is ruled with the raids.
        let loose = matches!(command, PlayerCommand::Take { entity, .. }
            if self.parcels().contains_key(entity) || self.dropped().any(|(pile, _)| pile == *entity));
        if self.scale() > 1 && command.needs_small() && !loose && !self.is_guest(id) && !self.is_small(id) {
            return Err(Refusal::OnlySmall {});
        }
        use PlayerCommand::{
            CancelSignUp, Creep, Draw, Fight, Mount, Move, SetCrest, SetLook, Sheathe, SignUp, StopCrafting,
            StopGathering,
        };
        // Making, eating and sorting things from a menu puts the weapon away first. In the middle of a blow or a guard
        // that fails, and so does the command.
        if command.from_menu() && self.fights.is_armed(id) && self.steers(id).is_none() {
            return self.hands_free_for(who, command);
        }
        if let Some(r) = self.round() {
            if r.pocket(id).is_none() {
                return Err(Refusal::NotInGame {});
            }
            match command {
                Move { .. }
                | Creep { .. }
                | Fight { .. }
                | Draw {}
                | Sheathe {}
                | PlayerCommand::Equip { .. }
                | PlayerCommand::Mend { .. }
                | PlayerCommand::Treat { .. }
                | PlayerCommand::TreatMate { .. }
                | PlayerCommand::Arrange { entity: None, .. }
                | PlayerCommand::SplitStack { .. }
                | PlayerCommand::Forge { .. } => {}
                PlayerCommand::Gear { act } if act.away() => {}
                PlayerCommand::Exit {} => return self.exit(id, who.pos),
                // The clockwork hound comes along, and needs a free hand as at home.
                PlayerCommand::Place { kind: BuildKind::Vehicle { id }, .. }
                    if ff_animals::is_hound(&self.content, *id) => {}
                PlayerCommand::Heel { .. } => {}
                PlayerCommand::CallHorse {} if !self.fights.has_fallen(id) => {
                    return self.whistle_hound(who).then_some(()).ok_or(Refusal::NoSuchThing {});
                }
                PlayerCommand::Take { entity, .. }
                | PlayerCommand::Put { entity, .. }
                | PlayerCommand::Remove { entity }
                    if self.clock_hounds.contains_key(entity) => {}
                PlayerCommand::Take { entity, item, amount } if !self.fights.is_armed(id) => {
                    let stack = Stack { item: *item, amount: *amount };
                    if self.dropped().any(|(pile, _)| pile == *entity) {
                        return self.take_pile(id, who.pos, *entity, stack);
                    }
                    return self.take_chest(id, who.pos, *entity, stack);
                }
                PlayerCommand::Pocket { .. } | PlayerCommand::DropItems { .. } if self.fights.is_armed(id) => {
                    return Err(Refusal::Busy {});
                }
                PlayerCommand::Pocket { item, amount, out } => {
                    return self.pocket(id, Stack { item: *item, amount: *amount }, *out);
                }
                PlayerCommand::DropItems { item, amount } => {
                    return self.drop_items(id, who.pos, Stack { item: *item, amount: *amount });
                }
                _ => return Err(Refusal::NotPossibleHere {}),
            }
        }
        // Who steers a spider has eyes and hands for nothing else.
        if self.steers(id).is_some() {
            let (right, forward, turn, crouch) = match *command {
                Move { right, forward, turn, .. } => (right, forward, turn, false),
                Creep { right, forward, turn } => (right, forward, turn, true),
                PlayerCommand::SteerSpider { on: false } => return self.steer_spider(who, false),
                PlayerCommand::Crank { machine, on: false } => return self.crank(who, machine, false),
                PlayerCommand::Mark { x, z, kind } => return self.set_mark(who.team, x, z, kind),
                PlayerCommand::Unmark { mark } => return self.unmark(who.team, mark),
                PlayerCommand::SignUp { hour } => return self.sign_up(who, hour),
                PlayerCommand::CancelSignUp {} => return self.cancel_sign_up(who),
                _ => return Err(Refusal::Busy {}),
            };
            self.spider_goes(
                id,
                Input { right: right.get(), forward: forward.get(), turn, crouch, ..Input::default() },
            );
            return Ok(());
        }
        let needs_hands = match command {
            Move { .. }
            | Creep { .. }
            | Fight { .. }
            | StopCrafting {}
            | StopGathering {}
            | SignUp { .. }
            | CancelSignUp {}
            | PlayerCommand::WakeAt { .. }
            | SetCrest { .. }
            | PlayerCommand::Aim { .. }
            | SetLook { .. }
            | PlayerCommand::DealEnd { .. }
            // Letting go is always possible.
            | PlayerCommand::Crank { on: false, .. } => false,
            PlayerCommand::Mark { .. } | PlayerCommand::Unmark { .. } => false,
            PlayerCommand::Gear { act } if act.in_a_fight() => self.fights.has_fallen(id),
            // some skills are for whoever has a weapon in the hand
            Draw {} | Sheathe {} | PlayerCommand::UseSkill {} => self.fights.has_fallen(id),
            // riders are in no fight, so that would be a way out of a blow that has landed
            Mount { .. } if self.fights.is_open(id) => true,
            _ => self.fights.has_fallen(id) || self.fights.is_armed(id),
        };
        if needs_hands {
            return Err(Refusal::Busy {});
        }
        let built = EntityId(self.next_entity);
        match *command {
            PlayerCommand::SetCrest { crest } => self.set_crest(who.team, crest),
            PlayerCommand::ChooseGuild { guild } => self.choose_guild(who, guild),
            PlayerCommand::Guild { ref act } => self.guild_act(who, act),
            PlayerCommand::Ground { ref act } => self.ground_act(who, act),
            PlayerCommand::Aim { at } => self.set_aim(who, at),
            PlayerCommand::Refine { machine, lines } => self.refine(who, machine, lines),
            PlayerCommand::Draw {} => {
                self.hours.raids.stop_pulling(id); // both hands are on the weapon
                self.draw(who)?;
                // No hand is left for it: the sword takes both, and a key part falls.
                if self.hours.raids.carries(id).is_some() {
                    self.drop_part(who)?;
                }
                Ok(())
            }
            PlayerCommand::Equip { gear } => self.equip(who, gear),
            PlayerCommand::Mend { item } => self.mend(who, item),
            PlayerCommand::Forge { what, parts, work } => self.forge(who, what, parts, work),
            PlayerCommand::Gear { ref act } => self.gear_act(who, act),
            PlayerCommand::Sheathe {} => self.sheathe(who),
            PlayerCommand::Fight { seen, yaw, pitch, turn, reach, buttons, right, forward } => {
                let (right, forward) = if self.is_snared(id) {
                    (ff_api::Axis::default(), ff_api::Axis::default())
                } else {
                    (right, forward)
                };
                self.wish(who, (seen, turn), (yaw, pitch), (reach, buttons), (right, forward))
            }
            // `Fight` moves them
            PlayerCommand::Move { .. } | PlayerCommand::Creep { .. }
                if self.fights.is_armed(id) || self.fights.has_fallen(id) =>
            {
                return Ok(())
            }
            PlayerCommand::Move { right, forward, turn, jump, sprint } => {
                let (right, forward) = (right.get(), forward.get());
                if (right != 0 || forward != 0 || jump) && !self.able(id, Ability::SteadyTreating) {
                    self.stop_tending(id);
                }
                if right != 0 || forward != 0 {
                    self.hours.raids.stop_pulling(id); // pulling a part takes both hands and standing still
                }
                let (right, forward, jump) = if self.is_snared(id) { (0, 0, false) } else { (right, forward, jump) };
                // Nobody runs with a key part in both arms.
                let sprint = sprint && self.hours.raids.carries(id).is_none();
                return self.players.set_input(id, Input { right, forward, turn, jump, sprint, crouch: false });
            }
            PlayerCommand::Creep { right, forward, turn } => {
                self.player(id, &PlayerCommand::Move { right, forward, turn, jump: false, sprint: false })?;
                let Some(held) = self.players.get(id).map(|p| p.input) else { return Ok(()) };
                return self.players.set_input(id, Input { crouch: true, ..held });
            }
            PlayerCommand::Mine { deposit } => return self.mine(who, deposit),
            PlayerCommand::Coax { animal } => return self.coax(who, animal),
            PlayerCommand::TurnHour { storm } => return self.turn_hour(who, storm),
            PlayerCommand::Quench { fire } => return self.quench(who, fire),
            PlayerCommand::Release { entity } => self.flood(who, entity).or_else(|why| match why {
                Refusal::NoSuchThing {} => self.drive_logs(who, entity),
                why => Err(why),
            }),
            PlayerCommand::Raise { outline } => self.raise_outline(who, outline),
            PlayerCommand::Chop { at } => return self.chop(who, at),
            PlayerCommand::ChooseTrades { first, second } => self.choose_trades(who, [first, second]),
            PlayerCommand::Eat { item } if self.scale() > 1 && self.is_bite(item) => self.eat_bite(who, item),
            PlayerCommand::Eat { item } => self.eat(who, item),
            PlayerCommand::Grow {} => self.grow(who),
            PlayerCommand::DrinkWater {} => self.drink_water(who),
            PlayerCommand::SetSkill { skill, on } => self.set_skill(who, skill, on),
            PlayerCommand::UseSkill {} => self.use_skill(who),
            PlayerCommand::Treat { item, part } => self.treat(who, item, part),
            PlayerCommand::TreatMate { mate } => self.treat_mate(who, mate),
            // Nor builds.
            // Nor rides, or nobody could catch them.
            PlayerCommand::Mount { .. } if self.hours.raids.carries(id).is_some() => Err(Refusal::Busy {}),
            PlayerCommand::Place { .. } | PlayerCommand::PlaceLine { .. } if self.hours.raids.carries(id).is_some() => {
                Err(Refusal::Busy {})
            }
            PlayerCommand::Place { ref kind, pos, turn } => self.place(who, kind, pos, turn.get()),
            PlayerCommand::PlaceLine { kind, from, to, ref via } => self.place_line(who, kind, from, to, via),
            PlayerCommand::Remove { entity } => self.remove(who, entity, false),
            PlayerCommand::RemoveMany { ref entities } => self.remove_many(who, entities),
            PlayerCommand::SetRecipe { entity, recipe } => self.set_recipe(who, entity, recipe, false),
            PlayerCommand::SetSwitch { entity, on: true } if self.hours.decoys.contains(&entity) => {
                self.take_heart_out(who, entity)
            }
            PlayerCommand::SetSwitch { entity, on } => self.set(who, entity, SiteChange::SetSwitch { entity, on }),
            PlayerCommand::SetRank { entity, rank } => self.set(who, entity, SiteChange::SetRank { entity, rank }),
            PlayerCommand::Wire { from, to, on } => self.wire(who, from, to, on),
            PlayerCommand::SetSignal { entity, signal } => {
                let change = SiteChange::SetSignal { entity, signal };
                self.set_from(who, entity, change, self.build_reach(who.id))
            }
            PlayerCommand::Arrange { entity: Some(entity), ref order } => {
                self.set(who, entity, SiteChange::Arrange { entity, order: order.clone() })
            }
            PlayerCommand::Arrange { entity: None, ref order } => self.arrange_bag(who, order),
            // Speed and exit rules are part of a copy, like the recipe: as far as building goes.
            PlayerCommand::SetSpeed { entity, speed } => {
                self.set_from(who, entity, SiteChange::SetSpeed { entity, speed }, self.build_reach(who.id))
            }
            PlayerCommand::ResetPin { entity } => self.reset_pin(who, entity),
            PlayerCommand::SetStoreLimit { entity, item, most } => {
                self.set(who, entity, SiteChange::SetStoreLimit { entity, item, most })
            }
            PlayerCommand::SetStoreLabel { entity, ref label } => {
                self.set(who, entity, SiteChange::SetStoreLabel { entity, label: label.clone() })
            }
            PlayerCommand::RemoveSpilling { entity } => self.remove(who, entity, true),
            PlayerCommand::SetRecipeSpilling { entity, recipe } => self.set_recipe(who, entity, recipe, true),
            PlayerCommand::SetFilter { entity, port, ref filter } => {
                let change = SiteChange::SetFilter { entity, port, filter: filter.clone() };
                self.set_from(who, entity, change, self.build_reach(who.id))
            }
            PlayerCommand::SetDoor { entity, shut } => self.set_door(who, entity, shut),
            PlayerCommand::SetLook { look } => self.set_look(id, look),
            PlayerCommand::Take { entity, item, amount } => self.take(who, entity, Stack { item, amount }),
            PlayerCommand::Put { entity, item, amount } => self.put(who, entity, Stack { item, amount }),
            PlayerCommand::CraftByHand { recipe, times } => {
                self.may_make(who, recipe)?;
                let skilled = self.handy(id, recipe);
                if !skilled {
                    self.at_its_bench(&who, recipe)?;
                }
                self.players.craft(&self.content, id, recipe, times, skilled)
            }
            // Says nothing about what the hands do now, so gathering goes on.
            PlayerCommand::StopCrafting {} => {
                self.players.stop_crafting(id);
                return Ok(());
            }
            PlayerCommand::StopGathering {} => {
                self.players.stop_mining(id);
                self.chops(id, None);
                return Ok(());
            }
            PlayerCommand::GiveForUnlock { unlock, item, amount } => {
                self.give(who, Goal::Unlock(unlock), Stack { item, amount })
            }
            PlayerCommand::GiveForStage { item, amount } => self.give(who, Goal::Stage, Stack { item, amount }),
            PlayerCommand::GiveForClock { clock, bonus, item, amount } => {
                self.give_for_clock(who, clock, bonus, Stack { item, amount })
            }
            PlayerCommand::KeepDrawing { clock, unlock } => self.keep_drawing(who, clock, unlock),
            PlayerCommand::Sell { market, item, amount } => self.sell(who, market, Stack { item, amount }),
            PlayerCommand::Buy { market, item, amount } => self.buy(who, market, Stack { item, amount }),
            PlayerCommand::DealOffer { with, ref goods } => self.lay_out(who, with, goods),
            PlayerCommand::DealAgree { with, seen } => self.agree(who, with, seen),
            PlayerCommand::DealEnd { with } => self.call_off(id, with),
            PlayerCommand::GiveToCall { item, amount } => self.give_to_call(who, item, amount),
            PlayerCommand::Crank { machine, on } => self.crank(who, machine, on),
            PlayerCommand::AcceptOrder { market, item } => self.accept_order(who, market, item),
            PlayerCommand::AskVillage { store, item } => self.ask_village(who, store, item),
            PlayerCommand::GiveForWork { market, work, item, amount } => {
                self.give_for_work(who, market, work, Stack { item, amount })
            }
            PlayerCommand::DeliverOrder { market, item, amount } => {
                self.deliver_order(who, market, Stack { item, amount })
            }
            // Words, not work: whatever the hands do goes on.
            PlayerCommand::Mark { x, z, kind } => return self.set_mark(who.team, x, z, kind),
            PlayerCommand::Unmark { mark } => return self.unmark(who.team, mark),
            PlayerCommand::SignUp { hour } => return self.sign_up(who, hour),
            PlayerCommand::CancelSignUp {} => return self.cancel_sign_up(who),
            PlayerCommand::WakeAt { bed } => return self.wake_at(who, bed),
            PlayerCommand::Damage { structure } => self.strike_wall(who, structure),
            PlayerCommand::UseHomingStone {} => self.use_homing_stone(who),
            PlayerCommand::BeatTool { structure, item } => self.beat_tool(who, structure, item),
            PlayerCommand::Cross { raid } => self.cross_over(who, raid),
            PlayerCommand::Exit {} => self.ride_cage(who).unwrap_or_else(|| self.guest_exit(id)),
            PlayerCommand::SplitStack { item, stack, amount } => {
                self.bag_with(who, |bag| bag.split(item, stack, amount)).map(|bag| self.set_bag(who, bag))
            }
            // Only on an expedition, see above.
            PlayerCommand::Pocket { .. } => Err(Refusal::NotPossibleHere {}),
            PlayerCommand::DropItems { item, amount } => self.drop_from_bag(who, Stack { item, amount }),
            PlayerCommand::Upgrade { entity } => self.upgrade(who, entity),
            PlayerCommand::Replace { entity, kind } => self.replace(who, entity, kind),
            PlayerCommand::Refit { entity, kind } => self.refit(who, entity, kind),
            PlayerCommand::PlacePart { machine, item } => self.place_part(who, machine, item),
            PlayerCommand::Steal { machine } => self.steal(who, machine),
            PlayerCommand::DropPart {} => self.drop_part(who),
            PlayerCommand::Repair { structure } => self.repair(who, structure),
            PlayerCommand::PickUpPart {} => self.pick_up_part(who),
            PlayerCommand::SetPart { machine, slot, item } => self.set_part(who, machine, slot, item),
            PlayerCommand::Muffle { machine, on } => self.muffle(who, machine, on),
            PlayerCommand::Mount { entity } => self.mount(who, entity),
            PlayerCommand::Dismount {} => self.dismount(who),
            PlayerCommand::CallHorse {} => self.call_horse(who),
            PlayerCommand::Heel { hound } => self.heel(who, hound),
            PlayerCommand::Sluice { dam, held } => self.set_sluice(who, dam, held),
            PlayerCommand::Teach { stand, on } => self.teach(who, stand, on),
            PlayerCommand::Wind { stand, spring } => self.wind(who, stand, spring),
            PlayerCommand::PickUpFind { at } => self.pick_up_find(who, at),
            PlayerCommand::SetRoute { route, ref stops } => self.set_route(who, route, stops),
            PlayerCommand::AssignCart { route, kind } => self.assign_cart(who, route, kind),
            PlayerCommand::OfferTrade { yard, offer } => self.offer_trade(who, yard, offer),
            PlayerCommand::RobCart { cart } => self.rob_cart(who, cart),
            PlayerCommand::RobStore { store } => self.rob_store(who, store),
            PlayerCommand::DigCellar { floor } => self.dig_cellar(who, floor),
            PlayerCommand::SteerSpider { on } => self.steer_spider(who, on),
            PlayerCommand::TakeSpider { spider } => self.take_spider(who, spider),
        }?;
        self.mark_craft(id, command, built);
        self.practise_by(id, command);
        self.players.stop_mining(id);
        if !matches!(command, PlayerCommand::Gear { .. }) {
            self.stop_winding(id);
        }
        if !matches!(command, PlayerCommand::Treat { .. } | PlayerCommand::TreatMate { .. }) {
            self.stop_tending(id); // the hands do something else now
        }
        Ok(())
    }

    fn mine(&mut self, who: Who, deposit: DepositId) -> Result<(), Refusal> {
        let ore = self.map.deposit(deposit).ok_or(Refusal::NoSuchThing {})?;
        if !who.pos.within(ore.pos, self.arm(who.id, GATHER_REACH_MM)) {
            return Err(Refusal::TooFar {});
        }
        let item = self.content.resource(ore.resource).ok_or(Refusal::NoSuchThing {})?.item;
        self.gather(who, self.by_hand(who.id, item).item)?;
        self.chops(who.id, None);
        Ok(())
    }

    fn chop(&mut self, who: Who, at: Pos) -> Result<(), Refusal> {
        let (item, _) = self.trunk_gives(at).or_else(|| self.to_fell(at)).ok_or(Refusal::NoSuchThing {})?;
        if !self.reaches_tree(who.id, at, 0) {
            return Err(Refusal::TooFar {});
        }
        // Breaking off sticks takes nothing from the tree.
        let gets = self.by_hand(who.id, item).item;
        self.gather(who, gets)?;
        self.chops(who.id, (gets == item).then_some(at));
        Ok(())
    }

    fn gather(&mut self, who: Who, item: ItemId) -> Result<(), Refusal> {
        if self.content.item(item).is_none_or(|i| i.form != Form::Solid) {
            return Err(Refusal::NotPossibleHere {});
        }
        let bag = self.players.get(who.id).map(|p| &p.bag);
        if !bag.is_some_and(|bag| bag.fits(&self.content, &[Stack { item, amount: 1 }])) {
            return Err(Refusal::NoRoom {});
        }
        self.players.mine(who.id, item)?;
        self.stop_tending(who.id);
        Ok(())
    }

    fn place(&mut self, who: Who, kind: &BuildKind, pos: Pos, turn: u8) -> Result<(), Refusal> {
        self.build_block(who, kind, pos, turn, None)
    }

    /// `raised`: the outline that it was until now. It keeps that id, and its goods are in it already.
    pub(crate) fn build_block(
        &mut self,
        who: Who,
        kind: &BuildKind,
        pos: Pos,
        turn: u8,
        raised: Option<EntityId>,
    ) -> Result<(), Refusal> {
        let content = Arc::clone(&self.content);
        if self.is_trap(kind) && !self.room_for_trap(who, self.map.site_at(pos.x, pos.z)) {
            return Err(Refusal::NotPossibleHere {});
        }
        if self.is_bedroll(kind) {
            if !self.may_sleep_at(who.team, self.map.site_at(pos.x, pos.z)) {
                return Err(Refusal::NotYours {});
            }
            if !self.room_for_bedroll(who.team) {
                return Err(Refusal::NoRoom {});
            }
        }
        self.may_work_vein(who.team, kind, pos)?;
        if !self.map.has_its_river(&content, kind, pos) {
            return Err(Refusal::NotPossibleHere {});
        }
        if !self.room_for_apprentice(who.team, kind, raised) {
            return Err(Refusal::NoRoom {});
        }
        if self.dam_too_near(kind, pos, raised) {
            return Err(Refusal::NoRoom {});
        }
        // Nobody walls in what everybody may come for.
        if self.find_in_the_way(pos) {
            return Err(Refusal::Blocked {});
        }
        let team = self.progress.team(who.team).ok_or(Refusal::NotUnlocked {})?;
        let (size, unlocked) = match *kind {
            BuildKind::Machine { id } => (content.machine(id).map(|m| m.size), team.may_build_machine(id)),
            BuildKind::Junction { id } => (content.transport(id).map(|t| t.size), team.may_build_transport(id)),
            BuildKind::Structure { id } => (content.structure(id).map(|s| s.size), team.may_build_structure(id)),
            BuildKind::Vehicle { id } => return self.place_mount(who, id, pos, turn),
        };
        let size = size.ok_or(Refusal::NoSuchThing {})?;
        let space = Box3::standing(pos, size, turn);
        if space.distance(who.pos) > self.arm(who.id, self.build_reach(who.id)) {
            return Err(Refusal::TooFar {});
        }
        if !unlocked {
            return Err(Refusal::NotUnlocked {});
        }
        let site = self.map.site_at(pos.x, pos.z);
        match kind {
            BuildKind::Structure { .. } => self.may_change_walls(who.team, site)?,
            _ => self.may_claim(who.team, site)?,
        }
        if self.is_watch_post(kind) {
            self.may_change_walls(who.team, site)?; // one anew would be whole at once
        }
        if self.is_defence(kind) && !self.hours.rules.room_for_tool(self.tools_at(site)) {
            return Err(Refusal::NoRoom {});
        }
        let bodies = self.in_the_way(who.team);
        let plan = self.building.plan_block(&content, &self.cleared(), &bodies, who.team, site, kind, pos, turn);
        let plan = match (plan, kind) {
            // Where a belt is in the way, a junction goes onto it.
            (Err(Refusal::Blocked {}), BuildKind::Junction { id }) => {
                return self.place_on_belt(who, site, *id, pos, turn);
            }
            (plan, _) => plan?,
        };
        let (entity, next) = match raised {
            Some(entity) => (entity, self.next_entity),
            None => self.new_entity()?,
        };
        let change = match *kind {
            BuildKind::Machine { id } => {
                let machine = content.machine(id).ok_or(Refusal::NoSuchThing {})?;
                // Wind blows everywhere.
                if machine.source == Some(Source::Water) && !self.map.turns_a_wheel(&space) {
                    return Err(Refusal::NotPossibleHere {});
                }
                let deposit = match machine.kind {
                    MachineKind::Extractor => {
                        Some(self.deposit_under(who.team, machine, &space).ok_or(Refusal::NotPossibleHere {})?)
                    }
                    _ => None,
                };
                Some(SiteChange::AddMachine { entity, kind: id, deposit, team: who.team })
            }
            BuildKind::Junction { id } => Some(SiteChange::AddJunction { entity, kind: id, team: who.team }),
            BuildKind::Structure { .. } | BuildKind::Vehicle { .. } => None,
        };
        if let Some(change) = &change {
            self.factory.check(&content, site, change)?;
        }
        match raised {
            Some(outline) => self.outline_stands(outline),
            None if self.is_raised(who, kind, pos, turn, &plan.cost)? => return self.set_out(who, kind, pos, turn),
            None => {
                let bag = self.bag_with(who, |bag| bag.take(&plan.cost))?;
                self.set_bag(who, bag);
                self.count(|b| &mut b.spent, &plan.cost);
            }
        }
        self.next_entity = next;
        self.sites.add(entity, &plan.built);
        self.building.commit(entity, plan);
        self.clear_under(entity);
        self.animals.make_way(&(&self.woods.cleared(&self.map), &self.building));
        if self.is_bedroll(kind) {
            self.bedroll_laid(who, entity);
        }
        if let Some(change) = change {
            self.change(site, change);
        }
        self.begin_at_vein(entity, who, kind);
        self.events.push((Audience::Place { pos }, Event::Placed { entity, site, by: who.id }));
        Ok(())
    }

    /// Cuts the belt in two and sets the junction between: the price of the junction and of
    /// the new belts, less that of the old one.
    fn place_on_belt(&mut self, who: Who, site: SiteId, kind: TransportId, pos: Pos, turn: u8) -> Result<(), Refusal> {
        let content = Arc::clone(&self.content);
        let (junction, next) = self.new_entity()?;
        let bodies = self.in_the_way(who.team);
        let on = (who.team, site);
        let split = self.building.plan_onto_belt(&content, &self.cleared(), &bodies, on, kind, pos, turn, junction)?;
        let belt = split.belt;
        let ids = [EntityId(next), EntityId(next.checked_add(1).ok_or(Refusal::NoRoom {})?)];
        let after = next.checked_add(2).ok_or(Refusal::NoRoom {})?;
        let [a, b] = &split.halves;
        let Shape::Line { kind: of, .. } = a.built.shape else { return Err(Refusal::Invalid {}) };
        let gap = content.transport(of).ok_or(Refusal::NoSuchThing {})?.gap_ticks;
        let (travel_first, travel_second) = (travel(a.length_mm, gap), travel(b.length_mm, gap));
        for half in &split.halves {
            if self.sites_under(&half.built.shape).into_iter().any(|s| self.owner(s).is_some_and(|t| t != who.team)) {
                return Err(Refusal::NotYours {});
            }
        }
        let change = SiteChange::Split {
            entity: belt,
            junction,
            kind,
            inlet: split.sides[0],
            outlet: split.sides[1],
            first: ids[0],
            second: ids[1],
            travel_first,
            travel_second,
        };
        self.factory.check(&content, site, &change)?;
        let refund = self.building.cost(&content, belt).unwrap_or_default();
        let mut cost = split.block.cost.clone();
        cost.extend(a.cost.iter().chain(&b.cost).copied());
        let (due, back) = netted(refund.clone(), &cost);
        let mut back: Vec<Stack> = stacks(&back).collect();
        back.extend(self.factory.split_leaves(belt, travel_first, travel_second));
        let bag = self.bag_with(who, |bag| {
            bag.take(&due)?;
            bag.add(&content, &back)
        })?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.refunded, &refund);
        self.count(|b| &mut b.spent, &cost);
        self.next_entity = after;
        self.change(site, change);
        self.building.remove(&content, belt);
        self.sites.remove(belt, site);
        self.events.push((Audience::Place { pos }, Event::Removed { entity: belt, site, by: who.id }));
        let mut put = vec![(junction, split.block)];
        put.extend(ids.into_iter().zip(split.halves));
        for (entity, plan) in put {
            self.sites.add(entity, &plan.built);
            self.building.commit(entity, plan);
            self.clear_under(entity);
            self.events.push((Audience::Place { pos }, Event::Placed { entity, site, by: who.id }));
        }
        self.animals.make_way(&(&self.woods.cleared(&self.map), &self.building));
        self.got(who, &back);
        Ok(())
    }

    /// What an extractor in this place digs out: the nearest deposit of its kind below it.
    fn deposit_under(&self, team: TeamId, machine: &Machine, space: &Box3) -> Option<Deposit> {
        let (low, high) = (space.low, space.high);
        // Without the high sides, so that two neighbours never share a deposit between them.
        let under = |p: Pos| {
            (low.x..high.x).contains(&p.x) && (low.z..high.z).contains(&p.z) && p.y.abs_diff(low.y) <= DEPOSIT_DEPTH_MM
        };
        let middle = |p: Pos| {
            let twice = |low: i32, high: i32, v: i32| {
                (i64::from(low) + i64::from(high) - 2 * i64::from(v)).unsigned_abs() as u128
            };
            twice(low.x, high.x, p.x).pow(2) + twice(low.z, high.z, p.z).pow(2)
        };
        let digs = |d: &OrePlace| machine.extracts.contains(&d.resource) && self.map.digs(&self.content, machine, d);
        let fitting = self.map.deposits().map(|(_, d)| d).filter(|d| under(d.pos) && digs(d));
        // What lies deep wants as strong a machine as the second level of a mine.
        let strong = i64::from(machine.extract_per_min) >= self.number("mine_level_2_rate", 0) as i64;
        let lodes = self.known_lodes(team).filter(|d| strong && under(d.pos) && machine.extracts.contains(&d.resource));
        let ore = fitting.chain(lodes).min_by_key(|d| middle(d.pos))?;
        Some(Deposit { item: self.content.resource(ore.resource)?.item, purity_pct: ore.purity_pct })
    }

    /// One of the two ends has to be within reach.
    fn place_line(
        &mut self,
        who: Who,
        kind: TransportId,
        from: PortRef,
        to: PortRef,
        via: &[Pos],
    ) -> Result<(), Refusal> {
        let content = Arc::clone(&self.content);
        let transport = content.transport(kind).ok_or(Refusal::NoSuchThing {})?;
        if !self.progress.team(who.team).is_some_and(|t| t.may_build_transport(kind)) {
            return Err(Refusal::NotUnlocked {});
        }
        let plan = self.building.plan_line(&content, &self.cleared(), who.team, kind, from, to, via)?;
        let ends = [from, to].map(|end| self.building.port(&content, end).map(|p| p.pos));
        let Some(near) =
            ends.into_iter().flatten().find(|p| p.within(who.pos, self.arm(who.id, self.build_reach(who.id))))
        else {
            return Err(Refusal::TooFar {});
        };
        // Both ends stand on the own site; the way between them must not lead over another's.
        if self.sites_under(&plan.built.shape).into_iter().any(|s| self.owner(s).is_some_and(|t| t != who.team)) {
            return Err(Refusal::NotYours {});
        }
        let (entity, next) = self.new_entity()?;
        let site = plan.built.site;
        let change = match transport.kind {
            TransportKind::Belt | TransportKind::Lift => {
                let gap = self.belt_gap(who.id, transport.gap_ticks);
                let travel = travel(plan.length_mm, gap);
                SiteChange::AddBelt { entity, kind, from, to, travel, gap }
            }
            TransportKind::Shaft => SiteChange::AddShaft { entity, kind, a: from, b: to },
            TransportKind::Pipe => {
                let [a, b] = ends.map(|p| p.map_or(0, |p| p.y));
                SiteChange::AddPipe { entity, kind, from, to, heights: (a, b) }
            }
            _ => return Err(Refusal::NotPossibleHere {}),
        };
        self.factory.check(&content, site, &change)?;
        let bag = self.bag_with(who, |bag| bag.take(&plan.cost))?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.spent, &plan.cost);
        self.next_entity = next;
        self.sites.add(entity, &plan.built);
        self.building.commit(entity, plan);
        self.clear_under(entity);
        self.animals.make_way(&(&self.woods.cleared(&self.map), &self.building));
        self.change(site, change);
        self.events.push((Audience::Place { pos: near }, Event::Placed { entity, site, by: who.id }));
        Ok(())
    }

    /// Lays a belt or lift of another kind in the place of one. The old price comes back and
    /// the new one is paid in one go.
    fn replace(&mut self, who: Who, entity: EntityId, kind: TransportId) -> Result<(), Refusal> {
        let content = Arc::clone(&self.content);
        let site = self.own(who, entity, self.build_reach(who.id))?;
        if !self.progress.team(who.team).is_some_and(|t| t.may_build_transport(kind)) {
            return Err(Refusal::NotUnlocked {});
        }
        let plan = self.building.plan_relay(&content, entity, kind)?;
        let gap = self.belt_gap(who.id, content.transport(kind).ok_or(Refusal::NoSuchThing {})?.gap_ticks);
        let travel = travel(plan.length_mm, gap);
        let (new, next) = self.new_entity()?;
        let change = SiteChange::Relay { entity, new, kind, travel, gap };
        self.factory.check(&content, site, &change)?;
        let refund = self.building.cost(&content, entity).unwrap_or_default();
        let (due, back) = netted(refund.clone(), &plan.cost);
        let back: Vec<Stack> = stacks(&back).collect();
        let bag = self.bag_with(who, |bag| {
            bag.take(&due)?;
            bag.add(&content, &back)
        })?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.refunded, &refund);
        self.count(|b| &mut b.spent, &plan.cost);
        self.next_entity = next;
        self.change(site, change);
        self.building.remove(&content, entity);
        self.sites.remove(entity, site);
        self.sites.add(new, &plan.built);
        self.building.commit(new, plan);
        self.clear_under(new);
        self.events.push((Audience::Place { pos: who.pos }, Event::Removed { entity, site, by: who.id }));
        self.events.push((Audience::Place { pos: who.pos }, Event::Placed { entity: new, site, by: who.id }));
        Ok(())
    }

    /// Sets another kind of extractor over one. Belts and shafts stay, and only the
    /// difference of all prices changes hands.
    fn refit(&mut self, who: Who, entity: EntityId, kind: MachineId) -> Result<(), Refusal> {
        let content = Arc::clone(&self.content);
        let site = self.own(who, entity, self.build_reach(who.id))?;
        if !self.progress.team(who.team).is_some_and(|t| t.may_build_machine(kind)) {
            return Err(Refusal::NotUnlocked {});
        }
        if self.hours.decoys.contains(&entity) {
            return Err(Refusal::Busy {}); // the hollow heart comes out first
        }
        if self.factory.key_part(&content, entity).is_some() {
            self.may_touch_parts(who.team)?;
        }
        let change = SiteChange::Refit { entity, kind };
        self.factory.check(&content, site, &change)?;
        let bodies = self.in_the_way(who.team);
        let (block, lines) =
            self.building.plan_refit(&content, &self.woods.cleared(&self.map), &bodies, entity, kind)?;

        let (kept, out) = self.factory.refit_keeps(&content, entity, kind)?;
        let mut refund = self.building.cost(&content, entity).unwrap_or_default();
        refund.extend(self.factory.built_in(&content, entity));
        let mut cost = block.cost.clone();
        cost.extend(kept);
        // A line that got longer or shorter costs that much. A belt is also timed anew, which
        // gives it a new id; a shaft keeps its own.
        let mut next = self.next_entity;
        let mut moved = vec![];
        for (old, plan) in lines {
            if self.building.get(old).is_some_and(|b| b.shape == plan.built.shape) {
                continue;
            }
            let Shape::Line { kind, .. } = &plan.built.shape else { return Err(Refusal::Invalid {}) };
            let transport = content.transport(*kind).ok_or(Refusal::NoSuchThing {})?;
            // Both ends stand on the own site; the way between them must not lead over another's.
            if self.sites_under(&plan.built.shape).into_iter().any(|s| self.owner(s).is_some_and(|t| t != who.team)) {
                return Err(Refusal::NotYours {});
            }
            let relay = match transport.kind {
                TransportKind::Belt | TransportKind::Lift => {
                    let new = EntityId(next);
                    next = next.checked_add(1).ok_or(Refusal::NoRoom {})?;
                    let (gap, travel) = (transport.gap_ticks, travel(plan.length_mm, transport.gap_ticks));
                    let relay = SiteChange::Relay { entity: old, new, kind: *kind, travel, gap };
                    self.factory.check(&content, site, &relay)?;
                    Some((new, relay))
                }
                _ => None,
            };
            refund.extend(self.building.cost(&content, old).unwrap_or_default());
            cost.extend(plan.cost.iter().copied());
            moved.push((old, plan, relay));
        }
        let (due, back) = netted(refund.clone(), &cost);
        let mut back: Vec<Stack> = stacks(&back).collect();
        back.extend(out);
        let bag = self.bag_with(who, |bag| {
            bag.take(&due)?;
            bag.add(&content, &back)
        })?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.refunded, &refund);
        self.count(|b| &mut b.spent, &cost);
        self.next_entity = next;
        self.change(site, change);
        let pos = who.pos;
        // The new machine first: the ways of the lines start at its ports.
        self.building.commit(entity, block.clone());
        self.clear_under(entity);
        self.sites.remove(entity, site);
        self.sites.add(entity, &block.built);
        self.events.push((Audience::Place { pos }, Event::Placed { entity, site, by: who.id }));
        for (old, plan, relay) in moved {
            let new = relay.as_ref().map_or(old, |(new, _)| *new);
            if let Some((_, relay)) = relay {
                self.change(site, relay);
                self.building.remove(&content, old);
                self.events.push((Audience::Place { pos }, Event::Removed { entity: old, site, by: who.id }));
            }
            self.sites.remove(old, site);
            self.sites.add(new, &plan.built);
            self.building.commit(new, plan);
            self.clear_under(new);
            self.events.push((Audience::Place { pos }, Event::Placed { entity: new, site, by: who.id }));
        }
        self.got(who, &back);
        Ok(())
    }

    /// Takes something down together with the lines that hang on it. Everything inside and
    /// the full cost must fit into the bag.
    fn remove(&mut self, who: Who, entity: EntityId, may_spill: bool) -> Result<(), Refusal> {
        if self.animals.get(entity).is_some() {
            return self.remove_mount(who, entity);
        }
        if self.carts.get(entity).is_some() {
            return self.remove_cart(who, entity);
        }
        if self.carts.route(entity).is_some() {
            return self.remove_route(who, entity);
        }
        let mut going = Going::default();
        self.goes(who, entity, &mut going)?;
        if !may_spill {
            self.spills(&going)?;
        }
        let (costs, mut back) = self.gives_back(&going);
        back.extend(stacks(&costs));
        let flasks = self.flasks_back(who, going.blocks())?;
        let bag = self.bag_with(who, |bag| bag.add(&self.content, &back))?;

        self.signs_of_going(who, &going);
        self.set_bag(who, bag);
        self.take_flasks_back(who, flasks);
        self.count(|b| &mut b.refunded, &costs);
        self.take_down(who, going);
        self.got(who, &back);
        Ok(())
    }

    /// Refused while liquid would be lost with what goes: see `PlayerCommand::RemoveSpilling`.
    pub(crate) fn spills(&self, going: &Going) -> Result<(), Refusal> {
        let blocks: Vec<EntityId> = going.blocks.iter().copied().collect();
        let lost = self.factory.taking_down_spills(&self.content, &blocks);
        (!lost).then_some(()).ok_or(Refusal::WouldSpill {})
    }

    /// Adds to `going` what goes when this player takes down `entity`, if they may.
    pub(crate) fn goes(&self, who: Who, entity: EntityId, going: &mut Going) -> Result<(), Refusal> {
        if let Some(answer) = self.outline_goes(who, entity, going) {
            return answer;
        }
        let site = self.own(who, entity, self.build_reach(who.id))?;
        if self.carts.stops_at(entity, who.team) {
            return Err(Refusal::Busy {}); // a route goes there
        }
        let shape = self.building.get(entity).map(|b| &b.shape);
        if matches!(shape, Some(Shape::Block { kind: BuildKind::Structure { .. }, .. })) {
            self.may_change_walls(who.team, site)?;
        }
        if matches!(shape, Some(Shape::Block { kind, .. }) if self.is_watch_post(kind)) {
            self.may_change_walls(who.team, site)?;
        }
        if self.factory.key_part(&self.content, entity).is_some() {
            self.may_touch_parts(who.team)?;
        }
        for entity in self.building.removal(entity) {
            let line = matches!(self.building.get(entity).map(|b| &b.shape), Some(Shape::Line { .. }));
            if line { &mut going.lines } else { &mut going.blocks }.insert(entity);
        }
        Ok(())
    }

    /// What was paid for these buildings, and what is inside.
    pub(crate) fn gives_back(&self, going: &Going) -> (Amounts, Vec<Stack>) {
        let all = || going.lines.iter().chain(&going.blocks);
        let mut costs: Amounts = all().filter_map(|e| self.building.cost(&self.content, *e)).flatten().collect();
        for &entity in all() {
            let mut built: Amounts = self.factory.built_in(&self.content, entity).into_iter().collect();
            self.swap_heart(entity, &mut built);
            costs.extend(built);
            costs.extend(self.wound_with(entity).map(|key| (key, 1)));
        }
        let mut inside = self.fitted_into(going);
        inside.extend(going.blocks.iter().flat_map(|e| self.in_apron(*e)));
        for (&floor, goods) in self.cellars.all.iter().filter(|(floor, _)| going.blocks.contains(floor)) {
            costs.extend(self.cellar_price(floor));
            inside.extend(goods.iter().map(|(&item, &amount)| Stack { item, amount }));
        }
        inside.extend(all().flat_map(|e| self.factory.contents(&self.content, *e)));
        (costs, inside)
    }

    /// The signs on what is inside go along into the bag.
    pub(crate) fn signs_of_going(&mut self, who: Who, going: &Going) {
        going.blocks.iter().for_each(|entity| self.signs_all_to_bag(who, *entity));
    }

    /// Everything about it has been checked, and the goods are somewhere else already.
    pub(crate) fn take_down(&mut self, who: Who, going: Going) {
        let content = Arc::clone(&self.content);
        going.outlines.iter().for_each(|e| drop(self.outlines.remove(e)));
        // While the pipes still hang: liquids into tanks that stay.
        let all: Vec<EntityId> = going.blocks.iter().copied().collect();
        for &entity in &all {
            if let Some(site) = self.building.get(entity).map(|b| b.site) {
                self.change(site, SiteChange::Drain { entity, going: all.clone() });
            }
        }
        // Lines first: the factory doesn't let go of a machine that has some.
        for entity in going.lines.into_iter().chain(going.blocks) {
            let Some(built) = self.building.get(entity) else { continue };
            let site = built.site;
            let (pos, in_factory) = match &built.shape {
                Shape::Block { kind, pos, .. } => (*pos, !matches!(kind, BuildKind::Structure { .. })),
                Shape::Line { points, .. } => (points.first().copied().unwrap_or(who.pos), true),
            };
            if in_factory {
                self.change(site, SiteChange::Remove { entity });
            }
            self.building.remove(&content, entity);
            self.dams.forget(entity);
            self.apprentices.remove(&entity);
            self.hours.raiders.broken.remove(&entity);
            self.watch_gone(entity);
            self.bedroll_gone(entity);
            self.carts.set_offer(entity, None);
            self.hours.decoys.remove(&entity);
            self.cellars.all.remove(&entity);
            self.wound.remove(&entity);
            self.sites.remove(entity, site);
            self.events.push((Audience::Place { pos }, Event::Removed { entity, site, by: who.id }));
        }
        self.drop_parcels();
    }

    /// What this team can't build into or shut a door on.
    pub(crate) fn in_the_way(&self, team: TeamId) -> Vec<Box3> {
        let scale = self.scale();
        let people = self.bodies().map(|(_, p)| body(p.pos, p.size.factor(scale)));
        // A sparring guard keeps its place, also while it is away from it.
        let guards = self
            .sparring
            .iter()
            .flat_map(|(id, home)| [*home, self.fights.stands(*id).map_or(*home, |s| s.0)].map(|at| body(at, scale)));
        people.chain(guards).chain(self.animals.in_the_way(team)).collect()
    }

    /// Only the own team has a hand on the latch. An open door lets everybody through.
    /// How somebody chose to look.
    pub fn look(&self, player: PlayerId) -> Look {
        self.looks.get(&player).copied().unwrap_or_default()
    }

    fn set_look(&mut self, player: PlayerId, look: Look) -> Result<(), Refusal> {
        if Look::from_bytes(look.bytes()).is_none() {
            return Err(Refusal::Invalid {});
        }
        match look == Look::default() {
            true => self.looks.remove(&player),
            false => self.looks.insert(player, look),
        };
        Ok(())
    }

    fn set_door(&mut self, who: Who, entity: EntityId, shut: bool) -> Result<(), Refusal> {
        self.own(who, entity, HAND_REACH_MM)?;
        if !shut && self.is_dropped(entity, self.tick()) {
            return Err(Refusal::Busy {});
        }
        let bodies = self.in_the_way(who.team);
        if self.building.may_set_door(entity, shut, &bodies)? {
            self.building.set_door(entity, shut);
            let pos = match self.building.get(entity).map(|b| &b.shape) {
                Some(Shape::Block { pos, .. }) => *pos,
                _ => who.pos,
            };
            self.events.push((Audience::Place { pos }, Event::DoorMoved { entity, shut, by: who.id }));
        }
        Ok(())
    }

    fn set_recipe(
        &mut self,
        who: Who,
        entity: EntityId,
        recipe: Option<RecipeId>,
        may_spill: bool,
    ) -> Result<(), Refusal> {
        // Part of building: a copied row of machines gets its recipes from where it was built.
        let site = self.own(who, entity, self.build_reach(who.id))?;
        if let Some(recipe) = recipe {
            self.may_make(who, recipe)?;
            if !self.ripens_here(entity, recipe) {
                return Err(Refusal::NotPossibleHere {});
            }
        }
        let change = SiteChange::SetRecipe { entity, recipe };
        self.factory.check(&self.content, site, &change)?;
        if !may_spill && self.factory.recipe_spills(&self.content, site, &change) {
            return Err(Refusal::WouldSpill {});
        }
        let back = self.factory.contents(&self.content, entity);
        let bag = self.bag_with(who, |bag| bag.add(&self.content, &back))?;

        self.set_bag(who, bag);
        // Into joined tanks what would be lost; where there is nothing to drain this does nothing.
        self.change(site, SiteChange::Drain { entity, going: vec![] });
        self.change(site, change);
        self.got(who, &back);
        Ok(())
    }

    /// Everything that costs nothing and gives nothing back.
    pub(crate) fn set(&mut self, who: Who, entity: EntityId, change: SiteChange) -> Result<(), Refusal> {
        self.set_from(who, entity, change, HAND_REACH_MM)
    }

    fn set_from(&mut self, who: Who, entity: EntityId, change: SiteChange, reach_mm: u64) -> Result<(), Refusal> {
        let site = self.own(who, entity, reach_mm)?;
        self.factory.check(&self.content, site, &change)?;
        self.change(site, change);
        Ok(())
    }

    /// A signal rope between two things of the team. Tying it is part of a copy, like the recipe: the player is as
    /// near to one of them as for building. To cut it takes a hand at one of them.
    fn wire(&mut self, who: Who, from: EntityId, to: EntityId, on: bool) -> Result<(), Refusal> {
        let site = self.own(who, from, u64::MAX)?;
        let same = self.own(who, to, u64::MAX)? == site;
        let near = if on { self.build_reach(who.id) } else { HAND_REACH_MM };
        self.own(who, from, near).or_else(|_| self.own(who, to, near))?;
        let change = SiteChange::Wire { from, to, on };
        self.factory.check(&self.content, site, &change)?;
        let reach = self.number("signal_reach", 40) * 1000;
        if on && !(same && self.building.apart(&self.content, from, to).is_some_and(|far| far <= reach)) {
            return Err(Refusal::TooFar {});
        }
        self.change(site, change);
        Ok(())
    }

    /// The team pays now; the key part, if the tier has one, follows with `PlacePart`.
    fn upgrade(&mut self, who: Who, entity: EntityId) -> Result<(), Refusal> {
        let site = self.own(who, entity, HAND_REACH_MM)?;
        if self.hours.decoys.contains(&entity) {
            return Err(Refusal::Busy {}); // the hollow heart comes out first
        }
        let change = SiteChange::Upgrade { entity };
        self.factory.check(&self.content, site, &change)?;
        let content = Arc::clone(&self.content);
        let next = self.factory.next_tier(&content, entity).ok_or(Refusal::NotPossibleHere {})?;
        if !self.progress.team(who.team).is_some_and(|t| t.reached(&content, next.stage)) {
            return Err(Refusal::NotUnlocked {});
        }
        if next.key_part.is_some() || self.factory.key_part(&content, entity).is_some() {
            self.may_touch_parts(who.team)?;
        }
        let bag = self.bag_with(who, |bag| bag.take(&next.build_cost))?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.spent, &next.build_cost);
        self.change(site, change);
        Ok(())
    }

    /// From signing up for a raid until it is over, what raiders may take stays where it is.
    fn may_touch_parts(&self, team: TeamId) -> Result<(), Refusal> {
        if self.raids().parts_locked(team) {
            return Err(Refusal::Busy {});
        }
        Ok(())
    }

    fn place_part(&mut self, who: Who, entity: EntityId, item: ItemId) -> Result<(), Refusal> {
        let site = self.own(who, entity, HAND_REACH_MM)?;
        if self.content.find_item(HOLLOW_HEART) == Some(item) {
            return self.put_heart_in(who, entity, item);
        }
        if self.content.find_item(WINDING_KEY) == Some(item) {
            return self.wind_up(who, entity, item);
        }
        if self.factory.key_part(&self.content, entity) != Some(item) {
            return Err(Refusal::NotPossibleHere {});
        }
        self.may_touch_parts(who.team)?;
        if !self.hours.rules.room_for_tool(self.tools_at(site)) {
            return Err(Refusal::NoRoom {});
        }
        let change = SiteChange::KeyPart { entity, inside: true };
        self.factory.check(&self.content, site, &change)?;
        let part = vec![(item, 1)];
        let bag = self.bag_with(who, |bag| bag.take(&part))?;

        self.sign_of_part(who, entity, item);
        self.set_bag(who, bag);
        self.count(|b| &mut b.spent, &part);
        self.change(site, change);
        Ok(())
    }

    /// A false key part: a hollow heart goes where the key part belongs, into a machine that
    /// is switched off. To the factory, and so to every client, it now is a switched-off
    /// machine with its part, and the same change is sent as for a real one.
    fn put_heart_in(&mut self, who: Who, entity: EntityId, item: ItemId) -> Result<(), Refusal> {
        let site = self.own(who, entity, HAND_REACH_MM)?;
        let view = self.factory.view(&self.content, entity).ok_or(Refusal::NotPossibleHere {})?;
        // Raiders may only try it where they could try a real part, or the refusal would tell.
        let worth_taking = u64::from(view.shown_tier()) >= self.hours.rules.steal_tier;
        if view.key_part.is_none() || !view.part_missing || view.on || !worth_taking {
            return Err(Refusal::NotPossibleHere {});
        }
        self.may_touch_parts(who.team)?;
        if !self.hours.rules.room_for_tool(self.tools_at(site)) {
            return Err(Refusal::NoRoom {});
        }
        let change = SiteChange::KeyPart { entity, inside: true };
        self.factory.check(&self.content, site, &change)?;
        let heart = vec![(item, 1)];
        let bag = self.bag_with(who, |bag| bag.take(&heart))?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.spent, &heart);
        self.change(site, change);
        self.hours.decoys.insert(entity);
        Ok(())
    }

    /// Switching such a machine on gives the hollow heart back: it can't work with one.
    fn take_heart_out(&mut self, who: Who, entity: EntityId) -> Result<(), Refusal> {
        let site = self.own(who, entity, HAND_REACH_MM)?;
        self.may_touch_parts(who.team)?;
        let out = SiteChange::KeyPart { entity, inside: false };
        let on = SiteChange::SetSwitch { entity, on: true };
        self.factory.check(&self.content, site, &out)?;
        let heart = vec![(self.content.find_item(HOLLOW_HEART).ok_or(Refusal::NoSuchThing {})?, 1)];
        let content = Arc::clone(&self.content);
        let bag = self.bag_with(who, |bag| bag.add(&content, &stacks(&heart).collect::<Vec<_>>()))?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.refunded, &heart);
        self.change(site, out);
        self.change(site, on);
        self.hours.decoys.remove(&entity);
        Ok(())
    }

    /// Taking such a machine down gives back the hollow heart, not the part it stands for.
    fn swap_heart(&self, entity: EntityId, built: &mut Amounts) {
        if !self.hours.decoys.contains(&entity) {
            return;
        }
        let part = self.factory.key_part(&self.content, entity);
        let Some(heart) = self.content.find_item(HOLLOW_HEART) else { return };
        if let Some(entry) = built.iter_mut().find(|(item, n)| Some(*item) == part && *n > 0) {
            entry.1 -= 1;
            built.retain(|(_, n)| *n > 0);
            built.push((heart, 1));
        }
    }

    /// The new part leaves the bag and the old one comes into it, both or neither.
    fn set_part(&mut self, who: Who, entity: EntityId, slot: u8, item: Option<ItemId>) -> Result<(), Refusal> {
        let site = self.own(who, entity, HAND_REACH_MM)?;
        let change = SiteChange::SetPart { entity, slot, item };
        self.factory.check(&self.content, site, &change)?;
        let old = self.factory.parts(entity).get(usize::from(slot)).copied().flatten();
        let (put, got): (Vec<_>, Vec<_>) =
            (item.map(|i| (i, 1)).into_iter().collect(), old.map(|i| (i, 1)).into_iter().collect());
        let content = Arc::clone(&self.content);
        let bag = self.bag_with(who, |bag| {
            bag.take(&put)?;
            bag.add(&content, &stacks(&got).collect::<Vec<_>>())
        })?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.spent, &put);
        self.count(|b| &mut b.refunded, &got);
        self.change(site, change);
        Ok(())
    }

    fn take(&mut self, who: Who, entity: EntityId, stack: Stack) -> Result<(), Refusal> {
        if self.raids_at(who, entity) {
            return self.fill_sack(who, entity, stack);
        }
        if self.animals.get(entity).is_some() {
            return self.unload(who, entity, stack);
        }
        if self.carts.get(entity).is_some() {
            return self.unload_cart(who, entity, stack);
        }
        if self.parcels.contains_key(&entity) {
            return self.take_from_parcel(who, entity, stack);
        }
        let site = self.own(who, entity, HAND_REACH_MM)?;
        if self.cellar(entity).is_some() {
            return self.empty_cellar(who, entity, stack);
        }
        let mut stack = stack;
        // A belt moves while the wish is on its way: what is still on it comes, if not all.
        if self.building.get(entity).is_some_and(|b| matches!(b.shape, Shape::Line { .. })) {
            let riding = self
                .factory
                .contents(&self.content, entity)
                .iter()
                .find(|s| s.item == stack.item)
                .map_or(0, |s| s.amount);
            if riding > 0 {
                stack.amount = stack.amount.min(riding);
            }
        }
        let change = SiteChange::Take { entity, item: stack.item, amount: stack.amount };
        self.factory.check(&self.content, site, &change)?;
        let bag = self.bag_with(who, |bag| bag.add(&self.content, &[stack]))?;

        self.signs_to_bag(who, entity, stack.item, stack.amount);
        self.set_bag(who, bag);
        self.change(site, change);
        self.got(who, &[stack]);
        self.shows(who.id, Chore::Take { entity, item: stack.item, amount: stack.amount });
        Ok(())
    }

    fn put(&mut self, who: Who, entity: EntityId, stack: Stack) -> Result<(), Refusal> {
        if self.animals.get(entity).is_some() {
            return self.load(who, entity, stack);
        }
        let site = self.own(who, entity, HAND_REACH_MM)?;
        if self.cellar(entity).is_some() {
            return self.fill_cellar(who, entity, stack);
        }
        let change = SiteChange::Put { entity, item: stack.item, amount: stack.amount };
        self.factory.check(&self.content, site, &change)?;
        let bag = self.bag_with(who, |bag| bag.take(&vec![(stack.item, stack.amount)]))?;

        self.signs_from_bag(who, Some(entity), stack.item, stack.amount);
        self.set_bag(who, bag);
        self.change(site, change);
        self.shows(who.id, Chore::Put { entity, item: stack.item, amount: stack.amount });
        self.feed_round(who, entity, stack);
        Ok(())
    }

    /// Nothing at all can be given only when nothing is missing any more. That happens when
    /// a newer content asks for less than was already brought.
    fn give(&mut self, who: Who, goal: Goal, stack: Stack) -> Result<(), Refusal> {
        let wanted = self.progress.wants(&self.content, who.team, goal)?;
        if stack.amount == 0 && !wanted.is_empty() {
            return Err(Refusal::Invalid {});
        }
        let items: Amounts = if stack.amount == 0 { vec![] } else { vec![(stack.item, stack.amount)] };
        let bag = self.bag_with(who, |bag| bag.take(&items))?;
        let done = self.progress.give(&self.content, who.team, goal, &items)?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.delivered, &items);
        let event = match done {
            // Lessons get their own events; nothing here reaches them.
            None | Some(Done::Task { .. }) => return Ok(()),
            Some(Done::Mended(clock) | Done::BonusSet(clock)) => Event::ClockChanged { clock },
            Some(Done::Unlocked(unlock)) => Event::Unlocked { unlock },
            Some(Done::StageReached(stage)) => Event::StageReached { stage },
            Some(Done::Finished) => Event::Finished {},
        };
        self.events.push((Audience::Team { team: who.team }, event));
        self.settle_aims();
        Ok(())
    }

    fn at_clock(&self, who: Who, clock: ClockId) -> Result<(), Refusal> {
        let c = self.content.clock(clock).ok_or(Refusal::NoSuchThing {})?;
        // Over the ground: the content gives a clock no height.
        // The content knows the clock by millimetres of the land.
        let at = Pos::new(self.far(c.x), who.pos.y, self.far(c.z));
        if at.within(who.pos, self.far(CLOCK_REACH_MM)) {
            Ok(())
        } else {
            Err(Refusal::TooFar {})
        }
    }

    fn give_for_clock(&mut self, who: Who, clock: ClockId, bonus: u8, stack: Stack) -> Result<(), Refusal> {
        self.at_clock(who, clock)?;
        let goal = match bonus {
            0 => Goal::Clock(clock),
            n => Goal::Bonus(clock, *Bonus::ALL.get(usize::from(n) - 1).ok_or(Refusal::Invalid {})?),
        };
        self.give(who, goal, stack)
    }

    fn keep_drawing(&mut self, who: Who, clock: ClockId, unlock: UnlockId) -> Result<(), Refusal> {
        self.at_clock(who, clock)?;
        self.progress.keep_drawing(&self.content, who.team, clock, unlock)?;
        self.events.push((Audience::Team { team: who.team }, Event::Unlocked { unlock }));
        Ok(())
    }

    fn sell(&mut self, who: Who, market: EntityId, stack: Stack) -> Result<(), Refusal> {
        self.at_market(who, market)?;
        let items = vec![(stack.item, stack.amount)];
        let bag = self.bag_with(who, |bag| bag.take(&items))?;
        self.sell_at_market(who.team, &items)?;

        self.signs_sold(who, stack.item, stack.amount);
        self.set_bag(who, bag);
        self.count(|b| &mut b.sold, &items);
        Ok(())
    }

    fn buy(&mut self, who: Who, market: EntityId, stack: Stack) -> Result<(), Refusal> {
        self.at_market(who, market)?;
        let bag = self.bag_with(who, |bag| bag.add(&self.content, &[stack]))?;
        let paid = self.progress.buy(&self.content, who.team, self.tick(), stack.item, stack.amount)?;
        self.retired = self.retired.saturating_add(paid);

        self.set_bag(who, bag);
        self.count(|b| &mut b.bought, &[(stack.item, stack.amount)]);
        self.got(who, &[stack]);
        Ok(())
    }

    pub(crate) fn at_market(&self, who: Who, market: EntityId) -> Result<(), Refusal> {
        self.own(who, market, HAND_REACH_MM)?;
        let hall = self.content.find_machine(MARKET);
        match self.building.get(market).map(|b| &b.shape) {
            Some(Shape::Block { kind: BuildKind::Machine { id }, .. }) if Some(*id) == hall => Ok(()),
            _ => Err(Refusal::NotPossibleHere {}),
        }
    }

    /// Some goods come out right only in one country, or only high up.
    fn ripens_here(&self, entity: EntityId, recipe: RecipeId) -> bool {
        let Some(recipe) = self.content.recipe(recipe) else { return false };
        let Some(Shape::Block { pos, .. }) = self.building.get(entity).map(|b| &b.shape) else { return false };
        let region = recipe.region.and_then(|r| self.content.regions.get(usize::from(r)));
        region.is_none_or(|r| self.map.country(pos.x, pos.z) == Some(r.id.as_str()))
            && recipe.from_mm.is_none_or(|from| pos.y >= from)
    }

    fn may_make(&self, who: Who, recipe: RecipeId) -> Result<(), Refusal> {
        self.content.recipe(recipe).ok_or(Refusal::NoSuchThing {})?;
        match self.progress.team(who.team) {
            Some(team) if team.may_make(recipe) => Ok(()),
            _ => Err(Refusal::NotUnlocked {}),
        }
    }

    /// The site of something that this player's team has built and that is within reach: so far in the
    /// measure of their own body.
    pub(crate) fn own(&self, who: Who, entity: EntityId, reach_mm: u64) -> Result<SiteId, Refusal> {
        let built = self.building.get(entity).ok_or(Refusal::NoSuchThing {})?;
        if built.team != who.team {
            return Err(Refusal::NotYours {});
        }
        match self.building.distance(&self.content, entity, who.pos) {
            Some(far) if far <= reach_mm.saturating_mul(self.factor(who.id) as u64) => Ok(built.site),
            _ => Err(Refusal::TooFar {}),
        }
    }

    /// The id for something new, and the one after it.
    pub(crate) fn new_entity(&self) -> Result<(EntityId, u32), Refusal> {
        let next = self.next_entity.checked_add(1).ok_or(Refusal::NoRoom {})?;
        Ok((EntityId(self.next_entity), next))
    }

    /// The player's bag as it would be after `change`.
    pub(crate) fn bag_with(
        &self,
        who: Who,
        change: impl FnOnce(&mut Bag) -> Result<(), Refusal>,
    ) -> Result<Bag, Refusal> {
        let mut bag = self.players.get(who.id).ok_or(Refusal::NotInGame {})?.bag.clone();
        change(&mut bag)?;
        Ok(bag)
    }

    fn arrange_bag(&mut self, who: Who, order: &[ItemId]) -> Result<(), Refusal> {
        if order.len() > MOST_ARRANGED {
            return Err(Refusal::Invalid {});
        }
        let mut bag = self.players.get(who.id).ok_or(Refusal::NotInGame {})?.bag.clone();
        bag.arrange(order);
        self.set_bag(who, bag);
        Ok(())
    }

    pub(crate) fn set_bag(&mut self, who: Who, new: Bag) {
        if let Some(bag) = self.players.bag_mut(who.id) {
            *bag = new;
        }
    }

    /// Changes a factory. The caller has checked that this succeeds; only a forged save,
    /// in which buildings and factory don't fit together, could make it fail.
    pub(crate) fn change(&mut self, site: SiteId, change: SiteChange) {
        if self.factory.change(&self.content, site, &change).is_ok() {
            self.aided.note(&change);
            self.changes.push((site, self.tick(), change));
        }
    }

    pub(crate) fn got(&mut self, who: Who, items: &[Stack]) {
        let mut sum = BTreeMap::<ItemId, u32>::new();
        for s in items {
            let all = sum.entry(s.item).or_default();
            *all = all.saturating_add(s.amount);
        }
        for (item, amount) in sum {
            self.tell(who.id, Event::GotItems { item, amount });
        }
    }
}

/// Ticks along a belt of this length.
fn travel(length_mm: u32, gap: u32) -> u32 {
    let ticks = (u64::from(length_mm) * u64::from(gap)).div_ceil(ITEM_SPACING_MM);
    u32::try_from(ticks).unwrap_or(u32::MAX).max(gap)
}

/// What has to be paid and what comes back when one thing is paid with another. What both
/// prices share stays where it is, so a full bag is no reason to refuse.
fn netted(mut back: Amounts, cost: &Amounts) -> (Amounts, Amounts) {
    let mut due = cost.clone();
    for (item, n) in &mut due {
        for (_, r) in back.iter_mut().filter(|(i, _)| i == item) {
            let shared = (*n).min(*r);
            (*n, *r) = (*n - shared, *r - shared);
        }
    }
    due.retain(|(_, n)| *n > 0);
    back.retain(|(_, n)| *n > 0);
    (due, back)
}

fn guests_may(command: &PlayerCommand) -> bool {
    use PlayerCommand as C;
    matches!(
        command,
        C::Move { .. }
            | C::Creep { .. }
            | C::Draw {}
            | C::Sheathe {}
            | C::Fight { .. }
            | C::Damage { .. }
            | C::Steal { .. }
            | C::DropPart {}
            | C::PickUpPart {}
            | C::BeatTool { .. }
            | C::Take { .. }
            | C::RobCart { .. }
            | C::RobStore { .. }
            | C::Equip { .. }
            | C::Treat { .. }
            | C::TreatMate { .. }
            | C::Exit {}
    ) || matches!(command, C::Gear { act } if act.away())
}
