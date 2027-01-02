//! Raids between two teams of this world. They need no portal and no ledger: raiders walk
//! onto the raided team's land, and are home again when they walk off it. Until then what
//! they took is in their sack, which belongs to nobody yet.

use crate::commands::{Who, HAND_REACH_MM};
use crate::signs::Keeper;
use crate::World;
use ff_api::{Audience, Box3, BuildKind, EntityId, Event, PlayerId, RaidSide, Refusal, SiteChange, Stack, TeamId};
use ff_base::{wire_struct, Pos, STEPS_PER_TICK, TICKS_PER_SECOND};
use ff_building::Shape;
use ff_content::{Amounts, Content, Form, ItemId, StructureId};
use ff_factory::Factory;
use ff_players::{body, Bag, Player};
use ff_raids::{KeyPart, RaidId, Side, Tool, WallNow};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Ids that a lobby gives out are below this.
pub(crate) const OWN_RAIDS: u64 = 1 << 63;
/// Defenders this near to a wall fight for it.
const GUARD_MM: u64 = 5000;
/// A raider this near to a cart of the raided team on the road is in the raid, wherever that
/// is, and stays in it until this far from all of them and off the raided land.
const AMBUSH_MM: u64 = 30_000;
const AWAY_MM: u64 = 120_000;
/// Eyes above the ground.
pub(crate) const EYES_MM: i32 = 1600;
/// After the raid a broken wall waits this long for people to step out of it.
const STEP_OUT: u64 = 60 * TICKS_PER_SECOND;

type Goods = BTreeMap<ItemId, u64>;

wire_struct! {
    /// The other half of a raid inside this world.
    #[derive(Copy)]
    pub struct Match { pub raiding: u64, pub raiders: TeamId, pub raided: TeamId }
}

wire_struct! {
    #[derive(Default)]
    pub struct Raiders {
        /// By the raid of the raided team.
        pub matches: BTreeMap<u64, Match>,
        pub sacks: BTreeMap<PlayerId, Goods>,
        /// What waits for a player or team until somebody has room for it.
        pub brought: BTreeMap<PlayerId, Goods>,
        pub returned: BTreeMap<TeamId, Goods>,
        /// Walls that lie open, until their raid is over and nobody stands in them. With the
        /// tick from which they don't wait for anybody any more, 0 while the raid goes on.
        pub broken: BTreeMap<EntityId, u64>,
    }
}

fn add(to: &mut Goods, goods: Goods) {
    for (item, n) in goods {
        let sum = to.entry(item).or_default();
        *sum = sum.saturating_add(n);
    }
}

/// The key part that is in this machine.
pub(crate) fn part_in(content: &Content, factory: &Factory, machine: EntityId) -> Option<KeyPart> {
    let item = factory.key_part(content, machine)?;
    let view = factory.view(content, machine)?;
    (!view.part_missing).then_some(KeyPart { number: machine.0.into(), item, tier: view.shown_tier() })
}

fn as_much_as_fits(content: &Content, bag: &mut Bag, item: ItemId, amount: u64) -> u32 {
    let mut left = u32::try_from(amount).unwrap_or(u32::MAX);
    let (mut fits, mut try_now) = (0, left);
    while try_now > 0 {
        if bag.add(content, &[Stack { item, amount: try_now }]).is_ok() {
            fits += try_now;
            left -= try_now;
            try_now = left.min(try_now);
        } else {
            try_now /= 2;
        }
    }
    fits
}

impl Raiders {
    /// Everything that is in no bag and no store.
    pub fn goods(&self) -> impl Iterator<Item = (ItemId, u64)> + '_ {
        let all = self.sacks.values().chain(self.brought.values()).chain(self.returned.values());
        all.flatten().map(|(item, n)| (*item, *n))
    }

    pub fn sound(&self) -> bool {
        self.goods().all(|(_, n)| n > 0)
    }

    fn sack_to_team(&mut self, team: TeamId, player: PlayerId) {
        if let Some(sack) = self.sacks.remove(&player) {
            add(self.returned.entry(team).or_default(), sack);
        }
    }

    fn sack_to_player(&mut self, player: PlayerId) {
        if let Some(sack) = self.sacks.remove(&player) {
            add(self.brought.entry(player).or_default(), sack);
        }
    }
}

/// Opening.
impl Raiders {
    /// Whether this team raids another team of this world.
    pub(crate) fn plays_here(&self, team: TeamId) -> bool {
        self.matches.values().any(|m| m.raiding != 0 && m.raiders == team)
    }
}

impl World {
    /// Teams at the same stage or one apart raid each other in a ring, so that with three or
    /// more nobody is raided by the team they raid. Each hour the ring is another one.
    pub(crate) fn match_here(&mut self, hour: u32) -> Result<(), Refusal> {
        let now = self.tick();
        if self.hours.raids.needs_match(now) != Some(hour) {
            return Err(Refusal::Invalid {});
        }
        let mut teams: Vec<(u32, TeamId)> = Vec::new();
        let mut alone: Vec<TeamId> = Vec::new();
        // Nobody raids while the plague is about, also those who agreed before it came.
        if self.raids_paused() {
            alone = self.hours.raids.bound_teams().collect();
            return alone.into_iter().try_for_each(|team| self.no_raid(team, hour));
        }
        for team in self.hours.raids.bound_teams() {
            match self.raid_stage(team) {
                Ok(stage) if self.hours.raids.can_be_raided(&self.hours.rules, team, hour) => teams.push((stage, team)),
                _ => alone.push(team),
            }
        }
        // Of two teams as far on as each other, the louder one comes first.
        teams.sort_by_cached_key(|(stage, team)| (*stage, std::cmp::Reverse(self.team_noise(*team)), *team));
        let mut number = 0;
        for ring in rings(&teams) {
            if ring.len() < 2 {
                alone.extend(ring.iter().map(|(_, team)| *team));
                continue;
            }
            let turn = turn(ring.len(), hour);
            for (n, (_, team)) in ring.iter().enumerate() {
                let (_, raided) = ring[(n + turn) % ring.len()];
                self.open_here(hour, number, *team, raided)?;
                number += 1;
            }
        }
        alone.into_iter().try_for_each(|team| self.no_raid(team, hour))
    }

    pub(crate) fn expect_guests(&mut self, raid: u64, raided: TeamId, most: u8) -> Result<(), Refusal> {
        let raiders = crate::guests::guest_team(raid);
        if self.progress.team(raiders).is_none() {
            let delivers = self.delivery_pct(1);
            self.progress.add_team(&self.content, raiders, delivers)?;
        }
        self.hours.raids.let_in_up_to(RaidId(raid), most);
        self.hours.raiders.matches.insert(raid, Match { raiding: 0, raiders, raided });
        Ok(())
    }

    fn open_here(&mut self, hour: u32, number: u64, raiders: TeamId, raided: TeamId) -> Result<(), Refusal> {
        let id = OWN_RAIDS | u64::from(hour) << 16 | number << 1;
        // Never more of them than there are to defend. It rises when more defenders come.
        let most = self.online(raided);
        self.raid_opens(id, hour, raided, RaidSide::Raided {}, most)?;
        self.raid_opens(id | 1, hour, raiders, RaidSide::Raiding {}, most)?;
        self.hours.raiders.matches.insert(id, Match { raiding: id | 1, raiders, raided });
        self.report_names(raiders, raided);
        Ok(())
    }
}

/// How far on in a ring of two or more each team finds the one it raids.
fn turn(len: usize, hour: u32) -> usize {
    // Halfway around an even ring two teams would raid each other.
    let turns: Vec<usize> = (1..len).filter(|t| t * 2 != len || len == 2).collect();
    turns[hour as usize % turns.len()]
}

/// Cuts sorted teams into groups whose stages lie at most one apart. Nobody is left alone who
/// could have joined the last of a group of three or more.
fn rings(teams: &[(u32, TeamId)]) -> Vec<&[(u32, TeamId)]> {
    let mut starts = vec![0];
    while let Some((lowest, _)) = teams.get(starts[starts.len() - 1]) {
        starts.push(teams.partition_point(|(stage, _)| *stage <= lowest + 1));
    }
    for n in 1..starts.len().saturating_sub(1) {
        let (before, start, end) = (starts[n - 1], starts[n], starts[n + 1]);
        if end - start == 1 && start - before > 2 && teams[start - 1].0 + 1 >= teams[start].0 {
            starts[n] -= 1;
        }
    }
    starts.windows(2).map(|w| &teams[w[0]..w[1]]).collect()
}

/// Coming and going.
impl World {
    /// Once every tick.
    pub(crate) fn tick_raiders(&mut self) {
        let now = self.tick();
        let raids = &self.hours.raids;
        self.hours.raiders.matches.retain(|id, m| raids.is_running(RaidId(*id)) || raids.is_running(RaidId(m.raiding)));
        if now.is_multiple_of(TICKS_PER_SECOND) {
            for (id, m) in &self.hours.raiders.matches.clone() {
                let most = self.online(m.raided);
                self.hours.raids.let_in_up_to(RaidId(*id), most);
            }
        }
        self.let_in_and_out(now);
        self.send_guests_home();
        self.knocks_fade();
        self.ring_alarms();
        self.work_gates();
        if now.is_multiple_of(TICKS_PER_SECOND) {
            self.mend_walls();
            self.feed_walls();
            self.hand_out();
        }
        self.aid_machines();
    }

    fn online(&self, team: TeamId) -> u8 {
        self.players.all().filter(|(_, p)| p.here && p.team == team).count().clamp(1, 255) as u8
    }

    pub(crate) fn stands_on_land_of(&self, player: PlayerId, team: TeamId) -> bool {
        let pos = self.players.get(player).map(|p| p.pos);
        pos.is_some_and(|p| self.owner(self.map.site_at(p.x, p.z)) == Some(team))
    }

    fn let_in_and_out(&mut self, now: u64) {
        let inside: BTreeMap<PlayerId, (RaidId, TeamId)> =
            self.hours.raids.visitors().map(|(player, raid, team)| (player, (raid, team))).collect();
        for (id, m) in self.hours.raiders.matches.clone() {
            if !self.hours.raids.is_running(RaidId(id)) {
                continue;
            }
            let theirs = self.players.all().filter(|(_, p)| p.team == m.raiders && p.here);
            for player in theirs.map(|(player, _)| player).collect::<Vec<_>>() {
                let reach = if inside.contains_key(&player) { self.far(AWAY_MM) } else { self.far(AMBUSH_MM) };
                let pos = self.players.get(player).map(|p| p.pos);
                let there = self.stands_on_land_of(player, m.raided)
                    // Somebody at home isn't drawn in by a cart that is driven past.
                    || !self.stands_on_land_of(player, m.raiders)
                        && pos.is_some_and(|pos| self.caravan_near(m.raided, pos, reach));
                match (there, inside.contains_key(&player)) {
                    (true, false) => self.raider_comes(now, player, m, RaidId(id)),
                    (false, true) => self.raider_goes(now, player),
                    _ => {}
                }
            }
        }
    }

    /// Who may not come in, because they died in this raid or were here a moment ago, can walk
    /// around there and do nothing.
    fn raider_comes(&mut self, now: u64, player: PlayerId, m: Match, raid: RaidId) {
        // One from another world has crossed already: their own world saw to that.
        if m.raiding == 0 {
            let _ = self.hours.raids.admit(now, raid, player);
            return;
        }
        let hours = &mut self.hours;
        // First, because going out and back in costs a wait.
        if hours.raids.may_admit(now, raid, player).is_err()
            || hours.raids.cross(&hours.rules, now, RaidId(m.raiding), player, m.raiders).is_err()
        {
            return;
        }
        if hours.raids.admit(now, raid, player).is_err() {
            hours.raids.home_again(&hours.rules, now, player, true);
        }
    }

    /// Refused for a while after a hit: then the raider is still a raider, also out there.
    fn raider_goes(&mut self, now: u64, player: PlayerId) {
        let raided = self.hours.raids.visitors().find(|(p, ..)| *p == player).map(|(.., team)| team);
        let hours = &mut self.hours;
        let Ok(part) = hours.raids.leave(&hours.rules, now, player) else { return };
        hours.raids.home_again(&hours.rules, now, player, true);
        let sack = hours.raiders.sacks.get(&player).cloned().unwrap_or_default();
        hours.raiders.sack_to_player(player);
        if let (Some(part), Some(team)) = (part, raided) {
            add(hours.raiders.brought.entry(player).or_default(), Goods::from([(part.item, 1)]));
            self.tell_team(team, Event::PartLost { machine: EntityId(part.number as u32), item: part.item });
        }
        if let (Some(raided), Some(p)) = (raided, self.players.get(player)) {
            let name = p.name.clone();
            self.report_loot((p.team, name), raided, &sack, part);
            self.signs_home(player, raided, &sack, part.map(|p| (EntityId(p.number as u32), p.item)));
        }
        // Off the raided land is home.
        self.guest_leaves(player, true);
    }

    /// The raid is over for them, dead or alive, and the sack stays with those it came from.
    pub(crate) fn raider_is_out(&mut self, raid: RaidId, player: PlayerId, alive: bool) {
        let Some(m) = self.hours.raiders.matches.get(&raid.0).copied() else { return };
        let now = self.tick();
        let sack = self.hours.raiders.sacks.get(&player).cloned().unwrap_or_default();
        self.report_dropped(m.raiders, &sack);
        self.hours.raiders.sack_to_team(m.raided, player);
        self.signs_return(player, m.raided);
        let hours = &mut self.hours;
        hours.raids.home_again(&hours.rules, now, player, alive);
        if self.is_guest(player) {
            return self.guest_leaves(player, alive);
        }
        // a fight would carry their body back to where it was
        self.fights.send_off(player);
        let Some(team) = self.players.get(player).map(|p| p.team) else { return };
        self.animals.leave(player);
        let _ = self.animals.dismount(
            player,
            &*self.map,
            &(&(&self.woods.cleared(&self.map), &self.skins), &self.building),
        );
        self.players.put(player, self.map.start(team));
        self.stand_free(player);
    }

    /// A blade has wounded somebody: a raider can't go out and back in for a while.
    pub(crate) fn hit_in_raid(&mut self, player: PlayerId) {
        let now = self.tick();
        self.hours.raids.hit(now, player);
    }

    /// The step at which somebody who falls now may stand up again: late for those who defend,
    /// or a raid would never end. A raider is sent home and can defend there.
    pub(crate) fn back_after_raid(&self, player: PlayerId) -> u64 {
        if self.hours.raids.visitors().any(|(visitor, ..)| visitor == player) {
            return self.step;
        }
        let Some(team) = self.players.get(player).map(|p| p.team) else { return self.step };
        self.hours.raids.back_on_feet(&self.hours.rules, self.tick(), team) * STEPS_PER_TICK
    }

    /// A raider who falls is out of the raid at once: the sack stays, however the raid goes on.
    pub(crate) fn raider_fell(&mut self, player: PlayerId) {
        let now = self.tick();
        let Some(pos) = self.players.get(player).map(|p| p.pos) else { return };
        let mut out = Vec::new();
        self.hours.raids.died(now, player, pos, &mut out);
        self.carry_out(out);
    }

    pub(crate) fn raider_is_gone(&mut self, player: PlayerId) {
        let now = self.tick();
        if let Some(pos) = self.players.get(player).map(|p| p.pos) {
            let dropped = self.hours.raids.disconnected(now, player, pos);
            self.carry_out(dropped.into_iter().collect());
        }
    }

    pub(crate) fn raider_is_back(&mut self, player: PlayerId) {
        self.hours.raids.connected(player);
    }

    /// Whether a blow of one player may take life from another: only between raiders and the
    /// team they raid.
    pub fn may_hurt(&self, from: PlayerId, to: PlayerId) -> bool {
        let raids = |raider, other| {
            let raided = self.hours.raids.visitors().find(|(player, ..)| *player == raider).map(|(_, _, team)| team);
            raided.is_some() && raided == self.players.get(other).map(|p| p.team)
        };
        raids(from, to) || raids(to, from)
    }

    /// What was brought or came back goes into the bags of those it belongs to, as it fits.
    fn hand_out(&mut self) {
        let brought = self.hours.raiders.brought.keys().copied();
        let mut to: Vec<(PlayerId, Option<TeamId>)> = brought.map(|player| (player, None)).collect();
        for team in self.hours.raiders.returned.keys().filter(|team| !self.hours.raids.is_raided(**team)) {
            let members = self.players.all().filter(|(_, p)| p.here && p.team == *team);
            to.extend(members.filter(|(id, _)| self.stands_on_land_of(*id, *team)).map(|(id, _)| (id, Some(*team))));
        }
        for (player, team) in to {
            let Some(p) = self.players.get(player).filter(|p| p.here) else { continue };
            let raiders = &mut self.hours.raiders;
            let goods = match team {
                Some(team) => raiders.returned.get(&team),
                None => raiders.brought.get(&player),
            };
            let goods = goods.cloned().unwrap_or_default();
            let (mut bag, mut left, mut got) = (p.bag.clone(), Goods::new(), Vec::new());
            for (item, n) in &goods {
                let fits = as_much_as_fits(&self.content, &mut bag, *item, *n);
                if fits > 0 {
                    got.push(Stack { item: *item, amount: fits });
                }
                if *n > fits.into() {
                    left.insert(*item, n - u64::from(fits));
                }
            }
            let who = Who { id: player, team: p.team, pos: p.pos };
            match (team, left.is_empty()) {
                (Some(team), true) => drop(raiders.returned.remove(&team)),
                (Some(team), false) => drop(raiders.returned.insert(team, left)),
                (None, true) => drop(raiders.brought.remove(&player)),
                (None, false) => drop(raiders.brought.insert(player, left)),
            }
            if !got.is_empty() {
                self.set_bag(who, bag);
                self.got(who, &got);
                let from = team.map_or(Keeper::Brought { player }, |team| Keeper::Returned { team });
                for s in got {
                    let had = goods.get(&s.item).copied().unwrap_or(0);
                    self.signs_go(from, Some(Keeper::Bag { player }), (s.item, s.amount.into(), had), None);
                }
            }
        }
    }
}

/// What raiders do there.
impl World {
    /// Our own raider goes through to a raid on another world. The server then has the trip
    /// opened.
    pub(crate) fn cross_over(&mut self, who: Who, raid: u64) -> Result<(), Refusal> {
        if raid >= OWN_RAIDS || self.hours.raiders.matches.values().any(|m| m.raiding == raid) {
            return Err(Refusal::NotPossibleHere {});
        }
        self.may_go(who.id, true)?;
        let now = self.tick();
        let hours = &mut self.hours;
        hours.raids.cross(&hours.rules, now, RaidId(raid), who.id, who.team)
    }

    /// A guest who never went onto the land, or is off it, goes home.
    pub(crate) fn guest_exit(&mut self, player: PlayerId) -> Result<(), Refusal> {
        if !self.is_guest(player) || self.hours.raids.visitors().any(|(v, ..)| v == player) {
            return Err(Refusal::NotPossibleHere {});
        }
        self.guest_leaves(player, true);
        Ok(())
    }

    /// Whether this player is raiding the team that this belongs to.
    pub(crate) fn raids_at(&self, who: Who, entity: EntityId) -> bool {
        let owner = self.building.get(entity).map(|b| b.team);
        owner.is_some() && self.hours.raids.visitors().any(|(player, _, team)| player == who.id && Some(team) == owner)
    }

    pub(crate) fn is_mounted(&self, player: PlayerId) -> bool {
        self.animals.carries(player)
    }

    pub(crate) fn within_reach(&self, who: Who, entity: EntityId) -> Result<(), Refusal> {
        let far = self.building.distance(&self.content, entity, who.pos).ok_or(Refusal::NoSuchThing {})?;
        (far <= self.arm(who.id, HAND_REACH_MM) && !self.is_covered(who, entity))
            .then_some(())
            .ok_or(Refusal::TooFar {})
    }

    /// Within reach, and no wall is in the way of hand and eye. A client that says otherwise lies.
    pub(crate) fn within_grasp(&self, who: Who, entity: EntityId) -> Result<(), Refusal> {
        self.within_reach(who, entity)?;
        self.nothing_between(who, entity)
    }

    /// No wall is between their eyes and this.
    pub(crate) fn nothing_between(&self, who: Who, entity: EntityId) -> Result<(), Refusal> {
        let Some(Shape::Block { kind, pos, turn }) = self.building.get(entity).map(|b| &b.shape) else {
            return Ok(());
        };
        if self.is_covered(who, entity) {
            return Err(Refusal::Blocked {});
        }
        let size = match *kind {
            BuildKind::Machine { id } => self.content.machine(id).map(|m| m.size),
            BuildKind::Junction { id } | BuildKind::Vehicle { id } => self.content.transport(id).map(|t| t.size),
            BuildKind::Structure { id } => self.content.structure(id).map(|s| s.size),
        };
        let space = Box3::standing(*pos, size.unwrap_or_default(), *turn);
        let eye = who.pos.plus(Pos::new(0, self.arm(who.id, EYES_MM), 0));
        let near = |y: i32| Pos::new(eye.x.clamp(space.low.x, space.high.x), y, eye.z.clamp(space.low.z, space.high.z));
        let middle = |y: i32| Pos::new(space.low.x.midpoint(space.high.x), y, space.low.z.midpoint(space.high.z));
        let (level, half) = (eye.y.clamp(space.low.y, space.high.y), space.low.y.midpoint(space.high.y));
        let spots = [near(level), near(half), middle(level), middle(half)];
        self.not_behind_a_wall(who, &spots, entity)
    }

    /// One of these places is free to the eye. `but`: a thing that is not in the way.
    pub(crate) fn not_behind_a_wall(&self, who: Who, spots: &[Pos], but: EntityId) -> Result<(), Refusal> {
        let eye = who.pos.plus(Pos::new(0, self.arm(who.id, EYES_MM), 0));
        let free = spots.iter().any(|spot| !self.building.wall_between(eye, *spot, but));
        free.then_some(()).ok_or(Refusal::Blocked {})
    }

    /// The same for what lies or stands at a place without being built there.
    pub(crate) fn sees_there(&self, who: Who, pos: Pos) -> Result<(), Refusal> {
        // Nor through the skin of a Hedgeweaver.
        if self.hides(who.team, who.pos, pos) {
            return Err(Refusal::Blocked {});
        }
        let spots = [300, EYES_MM].map(|up| self.arm(who.id, up)).map(|up| pos.plus(Pos::new(0, up, 0)));
        self.not_behind_a_wall(who, &spots, EntityId::default())
    }

    /// What a wall can take just now, with the defenders beside it.
    pub(crate) fn wall_state(&self, wall: EntityId, owner: TeamId, id: StructureId) -> Option<WallNow> {
        let near = |pos| self.building.distance(&self.content, wall, pos).is_some_and(|far| far <= self.far(GUARD_MM));
        let by = self.players.all().filter(|(_, p)| p.here && p.team == owner && near(p.pos));
        let by: Vec<PlayerId> = by.map(|(id, _)| id).collect();
        let health = self.content.structure(id)?.health.saturating_mul(self.wall_pct(&by)) / 100;
        let (health, fed) = self.wall_now(wall, health);
        Some(WallNow { health, fed, guards: by.len().min(255) as u8 })
    }

    /// One blow against a wall, floor, door or gate of the raided team.
    pub(crate) fn strike_wall(&mut self, who: Who, wall: EntityId) -> Result<(), Refusal> {
        self.strike_wall_with(who, wall, 100)
    }

    /// The same with a blow of `pct` percent of the harm, as the drill of the tool arm does it.
    pub(crate) fn strike_wall_with(&mut self, who: Who, wall: EntityId, pct: u64) -> Result<(), Refusal> {
        let built = self.building.get(wall).ok_or(Refusal::NoSuchThing {})?;
        let owner = built.team;
        let Shape::Block { kind: BuildKind::Structure { id }, .. } = built.shape else {
            return Err(Refusal::NotPossibleHere {});
        };
        self.within_reach(who, wall)?;
        if self.building.is_broken(wall) {
            return Err(Refusal::NotPossibleHere {});
        }
        let within = |pos, mm| self.building.distance(&self.content, wall, pos).is_some_and(|far| far <= mm);
        if self.held_fast(owner, &within) {
            return Err(Refusal::Blocked {});
        }
        let state = self.wall_state(wall, owner, id).ok_or(Refusal::NoSuchThing {})?;
        let now = self.tick();
        let hours = &mut self.hours;
        let mut rules = hours.rules.clone();
        rules.ram = rules.ram.map(|harm| harm * pct / 100);
        let blow = hours.raids.strike_wall(&rules, now, who.id, wall, owner, state)?;
        if blow.first {
            self.tell_team(owner, Event::WallAttacked { structure: wall });
        }
        if let Some(site) = self.building.get(wall).map(|b| b.site) {
            self.bells_ring(who.id, owner, site);
        }
        if blow.breaks {
            self.hours.raiders.broken.insert(wall, 0);
            self.building.set_broken(wall, true);
            self.report_wall(owner);
            self.felled_wall(who.id, who.team);
            self.tell_team(owner, Event::WallBroken { structure: wall });
            self.tell_team(who.team, Event::WallBroken { structure: wall });
            self.dam_broken(wall, owner, who.team);
        }
        Ok(())
    }

    /// The owner mends the whole wall with one blow and pays the share of its price that the
    /// damage is of its health, rounded up: never more than building it anew.
    pub(crate) fn repair(&mut self, who: Who, wall: EntityId) -> Result<(), Refusal> {
        self.mend_wall(who, wall, true)?;
        self.mend_round(who);
        Ok(())
    }

    /// `at_hand`: only one within reach.
    pub(crate) fn mend_wall(&mut self, who: Who, wall: EntityId, at_hand: bool) -> Result<(), Refusal> {
        let built = self.building.get(wall).ok_or(Refusal::NoSuchThing {})?;
        if built.team != who.team {
            return Err(Refusal::NotYours {});
        }
        let Shape::Block { kind: BuildKind::Structure { id }, .. } = built.shape else {
            return Err(Refusal::NotPossibleHere {});
        };
        if at_hand {
            self.within_reach(who, wall)?;
        }
        let content = Arc::clone(&self.content);
        let structure = content.structure(id).ok_or(Refusal::NoSuchThing {})?;
        let full = (u64::from(structure.health) * 100).max(1);
        let damage = self.hours.raids.mendable(&self.hours.rules, self.tick(), wall)?.min(full);
        let mortar = self.pct_of(who.id, "skill_mortar_pct");
        let share = |n: u32| (u64::from(n) * damage * mortar).div_ceil(full * 100) as u32;
        let cost: Amounts = structure.build_cost.iter().map(|(item, n)| (*item, share(*n))).collect();
        let bag = self.bag_with(who, |bag| bag.take(&cost))?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.spent, &cost);
        self.hours.raids.mended(wall);
        Ok(())
    }

    /// Broken walls stand again once the raid is over: raids cost goods, never a rebuilt base.
    fn mend_walls(&mut self) {
        let now = self.tick();
        for (wall, waits_until) in self.hours.raiders.broken.clone() {
            if self.hours.raids.is_broken(wall) {
                continue;
            }
            let waits_until = if waits_until == 0 { now + STEP_OUT } else { waits_until };
            self.hours.raiders.broken.insert(wall, waits_until);
            let shape = self.building.get(wall).map(|b| (b.team, b.shape.clone()));
            let Some((team, Shape::Block { pos, .. })) = shape else {
                self.hours.raiders.broken.remove(&wall);
                continue;
            };
            let bodies = self.in_the_way(team);
            if now < waits_until && !self.building.may_stand_again(wall, &bodies) {
                continue;
            }
            let inside = |p: &Player| !self.building.may_stand_again(wall, &[body(p.pos, p.size.factor(self.scale()))]);
            let caught: Vec<_> = self.bodies().filter(|(_, p)| inside(p)).map(|(id, _)| id).collect();
            self.hours.raiders.broken.remove(&wall);
            self.building.set_broken(wall, false);
            caught.into_iter().for_each(|player| self.stand_free(player));
            self.events.push((Audience::Place { pos }, Event::WallStands { structure: wall }));
        }
    }

    /// Goods from a machine or store of the raided team.
    pub(crate) fn fill_sack(&mut self, who: Who, entity: EntityId, stack: Stack) -> Result<(), Refusal> {
        self.within_grasp(who, entity)?;
        let built = self.building.get(entity).ok_or(Refusal::NoSuchThing {})?;
        // Goods on the move are no raider's: a sack is filled at what stands.
        if matches!(built.shape, Shape::Line { .. }) {
            return Err(Refusal::NotPossibleHere {});
        }
        let (owner, site) = (built.team, built.site);
        // Else a raider would starve the geese and dogs on the way in. Bait and boots are for that.
        if self.is_animal_home(&built.shape) {
            return Err(Refusal::NotPossibleHere {});
        }
        let item = self.content.item(stack.item).ok_or(Refusal::NoSuchThing {})?;
        if item.form != Form::Solid {
            return Err(Refusal::NotPossibleHere {});
        }
        // A key part is worth more than any sack, and has its own rules.
        if self.content.machines.iter().flat_map(|m| &m.tiers).any(|t| t.key_part == Some(stack.item)) {
            return Err(Refusal::NotPossibleHere {});
        }
        let change = SiteChange::Take { entity, item: stack.item, amount: stack.amount };
        self.factory.check(&self.content, site, &change)?;
        self.pack_sack(who, owner, stack)?;
        self.signs_to_sack(who, entity, stack.item, stack.amount);
        self.change(site, change);
        Ok(())
    }

    /// The sack takes these goods of the raided team, if it has room. The caller takes them from where they were.
    pub(crate) fn pack_sack(&mut self, who: Who, owner: TeamId, stack: Stack) -> Result<(), Refusal> {
        let value = self.worth_to_raiders(stack.item).saturating_mul(stack.amount.into());
        let now = self.tick();
        let hours = &mut self.hours;
        hours.raids.fill_sack(&hours.rules, now, who.id, owner, value, true)?;
        let room = hours.raids.room_in_sack(&hours.rules, who.id);
        let sack = hours.raiders.sacks.entry(who.id).or_default();
        add(sack, Goods::from([(stack.item, stack.amount.into())]));
        self.tell(who.id, Event::InSack { item: stack.item, amount: stack.amount, room });
        Ok(())
    }

    /// A raider empties a chest or machine as far as the sack goes, the dearest first. Their
    /// client never learns what is in there, so it can't ask for one thing.
    pub(crate) fn rob_store(&mut self, who: Who, store: EntityId) -> Result<(), Refusal> {
        if !self.raids_at(who, store) {
            return Err(Refusal::NotPossibleHere {});
        }
        // Before anything about the contents is answered.
        self.within_grasp(who, store)?;
        let built = self.building.get(store).ok_or(Refusal::NoSuchThing {})?;
        if matches!(built.shape, Shape::Line { .. }) || self.is_animal_home(&built.shape) {
            return Err(Refusal::NotPossibleHere {});
        }
        if matches!(built.shape, Shape::Block { kind: BuildKind::Structure { .. }, .. }) {
            return self.knock(who, store);
        }
        let mut there: BTreeMap<ItemId, u32> = BTreeMap::new();
        // Not what a run has already taken in: nobody can get that out of a working machine.
        for stack in self.factory.takeable(&self.content, store) {
            let sum = there.entry(stack.item).or_default();
            *sum = sum.saturating_add(stack.amount);
        }
        let mut load: Vec<(ItemId, u32)> = there.into_iter().filter(|(item, _)| !self.is_key_part(*item)).collect();
        if load.is_empty() {
            return Err(Refusal::NotEnoughItems {});
        }
        load.sort_by_key(|(item, _)| std::cmp::Reverse(self.worth_to_raiders(*item)));
        let (taken, _) = self.fits_in_sack(who, &load);
        if taken.is_empty() {
            return Err(Refusal::NoRoom {});
        }
        taken.into_iter().try_for_each(|(item, amount)| self.fill_sack(who, store, Stack { item, amount }))
    }

    /// What of this a raider's sack still holds, key parts left out, and what it is worth.
    pub(crate) fn fits_in_sack(&self, who: Who, load: &[(ItemId, u32)]) -> (Vec<(ItemId, u32)>, u64) {
        let mut room = self.hours.raids.room_in_sack(&self.hours.rules, who.id);
        let (mut taken, mut value) = (Vec::new(), 0u64);
        // A key part has its own rules, so no sack takes one.
        for &(item, there) in load.iter().filter(|(item, _)| !self.is_key_part(*item)) {
            let each = self.worth_to_raiders(item);
            // A thing without value takes no room.
            let fits = room.checked_div(each).map_or(there, |n| u32::try_from(n).unwrap_or(u32::MAX).min(there));
            if fits > 0 {
                room -= each * u64::from(fits);
                value += each * u64::from(fits);
                taken.push((item, fits));
            }
        }
        (taken, value)
    }

    /// Raids between teams of this world, what was taken in them and the walls that lie open.
    pub fn raiders(&self) -> &Raiders {
        &self.hours.raiders
    }

    /// Everything that belongs to raids and is in no bag or store.
    pub fn loot(&self) -> impl Iterator<Item = (ItemId, u64)> + '_ {
        let parts = self.hours.raids.loose_parts().map(|item| (item, 1));
        self.hours.raiders.goods().chain(parts)
    }

    /// After loading: the building doesn't remember what is broken.
    pub(crate) fn break_again(&mut self) {
        for wall in self.hours.raiders.broken.clone().into_keys() {
            self.building.set_broken(wall, true);
        }
    }

    /// Whether what a save says about raiders fits the rest of it.
    pub(crate) fn raiders_fit(&self) -> bool {
        let raiders = &self.hours.raiders;
        let players = raiders.sacks.keys().chain(raiders.brought.keys());
        let teams =
            raiders.returned.keys().copied().chain(raiders.matches.values().flat_map(|m| [m.raiders, m.raided]));
        let teams = teams.filter(|t| t.0 < 1 << 15);
        let structure = |wall: &EntityId| {
            let built = self.building.get(*wall).map(|b| &b.shape);
            matches!(built, Some(Shape::Block { kind: BuildKind::Structure { .. }, .. }))
        };
        let decoy = |id: &EntityId| self.factory.key_part(&self.content, *id).is_some();
        raiders.sound()
            && self.hours.decoys.iter().all(decoy)
            && raiders.goods().all(|(item, _)| self.content.item(item).is_some())
            && players.into_iter().all(|p| self.players.get(*p).is_some())
            && raiders.sacks.keys().all(|p| self.hours.raids.visitors().any(|(v, ..)| v == *p))
            && teams.into_iter().all(|t| self.progress.team(t).is_some())
            && raiders.broken.keys().all(structure)
            && self.hours.raids.broken_walls().all(|wall| raiders.broken.contains_key(&wall))
            && raiders.matches.iter().all(|(id, m)| {
                let is = |id, team, side| self.hours.raids.raid_of(RaidId(id)).is_none_or(|r| r == (team, side));
                is(*id, m.raided, Side::Raided {}) && is(m.raiding, m.raiders, Side::Raiding {})
            })
            && self.hours.raids.visitors().all(|(player, raid, _)| {
                let team = self.players.get(player).map(|p| p.team);
                raiders.matches.get(&raid.0).is_some_and(|m| Some(m.raiders) == team)
            })
    }
}

/// Key parts.
impl World {
    pub(crate) fn steal(&mut self, who: Who, machine: EntityId) -> Result<(), Refusal> {
        let owner = self.building.get(machine).ok_or(Refusal::NoSuchThing {})?.team;
        self.within_grasp(who, machine)?;
        if self.is_mounted(who.id) {
            return Err(Refusal::Busy {}); // nobody rides off with a part
        }
        if let Some(heart) = self.placed(machine).filter(|p| p.on.tool == Tool::FalseHeart {}) {
            // The raider sees how long it takes, so the fittings count here as at a real part.
            let (pull_pct, _) = self.factory.guard(&self.content, machine);
            let now = self.tick();
            let hours = &mut self.hours;
            return hours.raids.steal_false(&hours.rules, now, who.id, heart.on, pull_pct);
        }
        let part = part_in(&self.content, &self.factory, machine);
        let (pull_pct, bell) = self.factory.guard(&self.content, machine);
        let now = self.tick();
        let hours = &mut self.hours;
        hours.raids.steal(&hours.rules, now, who.id, machine, owner, part, pull_pct)?;
        if bell && hours.raids.hub_rings(&hours.rules, now, who.id, machine) {
            self.tell_team(owner, Event::AlarmRang { tool: machine, site: None, raiders: None });
        }
        Ok(())
    }

    pub(crate) fn drop_part(&mut self, who: Who) -> Result<(), Refusal> {
        let now = self.tick();
        let outcome = self.hours.raids.drop_part(now, who.id, who.pos)?;
        self.carry_out(vec![outcome]);
        Ok(())
    }

    /// A raider takes it up again; one of the raided team sends it back.
    pub(crate) fn pick_up_part(&mut self, who: Who) -> Result<(), Refusal> {
        let visit = self.hours.raids.visitors().find(|(player, ..)| *player == who.id).map(|(_, raid, _)| raid);
        let defends = |m: &(&u64, &Match)| m.1.raided == who.team && self.hours.lying.contains_key(m.0);
        let raid = visit.map(|r| r.0).or_else(|| self.hours.raiders.matches.iter().find(defends).map(|(id, _)| *id));
        let pos = raid.and_then(|id| self.hours.lying.get(&id)).copied().ok_or(Refusal::NoSuchThing {})?;
        if !who.pos.within(pos, self.arm(who.id, HAND_REACH_MM)) {
            return Err(Refusal::TooFar {});
        }
        match visit {
            Some(raid) => {
                self.sees_there(who, pos)?;
                if self.is_mounted(who.id) {
                    return Err(Refusal::Busy {});
                }
                let now = self.tick();
                self.hours.raids.pick_up_part(now, who.id)?;
                self.hours.lying.remove(&raid.0);
            }
            None => {
                let outcome = self.hours.raids.rescue_part(who.team)?;
                self.carry_out(vec![outcome]);
            }
        }
        Ok(())
    }

    /// Its cost counts as given back, as when a machine is taken apart.
    pub(crate) fn part_pulled(&mut self, machine: EntityId, part: KeyPart) {
        let Some((team, site)) = self.building.get(machine).map(|b| (b.team, b.site)) else { return };
        self.change(site, SiteChange::KeyPart { entity: machine, inside: false });
        self.count(|b| &mut b.refunded, &[(part.item, 1)]);
        self.tell_team(team, Event::PartStolen { machine, item: part.item });
    }

    pub(crate) fn part_dropped(&mut self, raid: RaidId, pos: Pos) {
        let Some(m) = self.hours.raiders.matches.get(&raid.0).copied() else { return };
        self.hours.lying.insert(raid.0, pos);
        self.tell_team(m.raided, Event::PartDropped { pos });
        self.tell_team(m.raiders, Event::PartDropped { pos });
    }

    /// Back into its machine. When that is gone or holds a part again, it is the team's to take.
    pub(crate) fn part_back(&mut self, raid: RaidId, machine: EntityId, part: KeyPart) {
        self.hours.lying.remove(&raid.0);
        let Some(m) = self.hours.raiders.matches.get(&raid.0).copied() else { return };
        self.report_part_back(m.raiders, part.item);
        let change = SiteChange::KeyPart { entity: machine, inside: true };
        let site = self.building.get(machine).map(|b| b.site);
        match site.filter(|site| self.factory.check(&self.content, *site, &change).is_ok()) {
            Some(site) => {
                self.change(site, change);
                self.count(|b| &mut b.spent, &[(part.item, 1)]);
            }
            None => add(self.hours.raiders.returned.entry(m.raided).or_default(), Goods::from([(part.item, 1)])),
        }
        if let Some(site) = self.building.get(machine).map(|b| b.site) {
            self.raise_gates(m.raided, site);
        }
        self.tell_team(m.raided, Event::PartBack { machine });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(stages: &[u32]) -> Vec<Vec<u32>> {
        let teams: Vec<_> = stages.iter().map(|s| (*s, TeamId(0))).collect();
        rings(&teams).iter().map(|ring| ring.iter().map(|t| t.0).collect()).collect()
    }

    #[test]
    fn teams_of_similar_stages_meet() {
        assert_eq!(cut(&[]), [[0; 0]; 0]);
        assert_eq!(cut(&[4]), [[4]]);
        assert_eq!(cut(&[1, 1, 2, 2, 2]), [[1, 1, 2, 2, 2]]);
        assert_eq!(cut(&[1, 2, 2, 3]), [[1, 2], [2, 3]]);
        assert_eq!(cut(&[1, 1, 2, 3]), [[1, 1], [2, 3]]);
        assert_eq!(cut(&[1, 2, 3]), [vec![1, 2], vec![3]]);
        assert_eq!(cut(&[1, 1, 1, 3]), [vec![1, 1, 1], vec![3]]);
        assert_eq!(cut(&[1, 2, 4, 5]), [[1, 2], [4, 5]]);
    }

    #[test]
    fn only_pairs_raid_each_other() {
        for len in 2..12 {
            for hour in 0..50 {
                let turn = turn(len, hour);
                assert!(!turn.is_multiple_of(len), "nobody raids themselves");
                assert!(len == 2 || !(2 * turn).is_multiple_of(len), "{len} teams, hour {hour}");
            }
        }
    }
}
