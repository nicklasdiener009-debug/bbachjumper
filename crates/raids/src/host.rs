use crate::state::{At, Away, LastBlow, Loose, Pull, Raid, Shut, Visitor};
use crate::{KeyPart, Outcome, People, RaidId, Raids, Rules, Side, Standing, Tool};
use ff_api::{EntityId, PlayerId, Refusal, TeamId};
use ff_base::{Pos, TICKS_PER_SECOND};
use ff_content::ItemId;

/// A wall as it stands at this moment.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WallNow {
    /// What is left of its health after hunger, see `Walls::health`.
    pub health: u32,
    pub fed: bool,
    /// Defenders who stand at this wall and fight for it.
    pub guards: u8,
}

/// What a blow did to a wall.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Blow {
    /// Nobody struck this wall before in this raid.
    pub first: bool,
    /// It lies open until the raid is over. Then it stands again.
    pub breaks: bool,
}

pub(crate) fn since(now: u64, then: Option<u64>, wait: u64) -> bool {
    then.is_none_or(|t| now >= t.saturating_add(wait))
}

/// Going through the portal, seen from home.
impl Raids {
    /// A raider leaves home. The trip may not hold a key part; the world checks that.
    pub fn cross(
        &mut self,
        rules: &Rules,
        now: u64,
        raid: RaidId,
        player: PlayerId,
        team: TeamId,
    ) -> Result<(), Refusal> {
        if self.away.contains_key(&player) {
            return Err(Refusal::Busy {});
        }
        let r = self.raids.get_mut(&raid).ok_or(Refusal::NoSuchThing {})?;
        if r.side != (Side::Raiding {}) || r.team != team {
            return Err(Refusal::NotYours {});
        }
        if now >= r.ends || r.dead.contains(&player) {
            return Err(Refusal::NotPossibleHere {});
        }
        if let Some(p) = self.people.get(&player) {
            if !since(now, p.back, rules.cross_wait) || !since(now, p.hit, rules.no_cross_after_hit) {
                return Err(Refusal::Busy {});
            }
        }
        self.away.insert(player, Away { raid, since: now });
        Ok(())
    }

    /// The trip is settled and the player is home. Repeating it changes nothing.
    pub fn home_again(&mut self, rules: &Rules, now: u64, player: PlayerId, alive: bool) {
        let Some(away) = self.away.remove(&player) else { return };
        if let Some(r) = self.raids.get_mut(&away.raid) {
            if !alive {
                r.dead.insert(player);
            }
            if !alive || since(now, Some(away.since), rules.leave_counts) {
                r.went.insert(player);
            }
        }
        // Nobody is over there any more of whom there could be news.
        if !self.away.values().any(|a| a.raid == away.raid) {
            self.late.remove(&away.raid);
        }
        self.people.entry(player).or_default().back = Some(now);
    }

    /// The raider set off and was never let in over there: they were on no raid. A bonus that was
    /// given for them already goes down to what it is without them. Repeating it changes nothing.
    pub fn never_went(&mut self, rules: &Rules, now: u64, player: PlayerId) {
        let Some(away) = self.away.remove(&player) else { return };
        if let Some(late) = self.late.get_mut(&away.raid) {
            let before = late.bonus(rules);
            if late.went.remove(&player) {
                let (team, after) = (late.team, late.bonus(rules));
                self.teams.entry(team).or_default().take_back(before, after);
            }
        }
        if !self.away.values().any(|a| a.raid == away.raid) {
            self.late.remove(&away.raid);
        }
        self.people.entry(player).or_default().back = Some(now);
    }

    /// The other world says that this raider really attacked the base there. It comes over the
    /// line between the two servers when the trip is closed, often just after the raid here is over: then
    /// the bonus is what it would have been.
    pub fn attacked_there(&mut self, rules: &Rules, raid: RaidId, player: PlayerId) {
        // Kept for everybody: `account` counts only those who really went.
        if let Some(r) = self.raids.get_mut(&raid).filter(|r| r.side == Side::Raiding {}) {
            r.attacked.insert(player);
        }
        let Some(late) = self.late.get_mut(&raid) else { return };
        if late.attacked.insert(player) {
            let (pct, days) = (late.bonus(rules), late.days);
            self.teams.entry(late.team).or_default().reward_late(pct, days);
        }
    }

    /// Whether this raider has done enough in this world to have attacked the base.
    pub fn has_attacked(&self, rules: &Rules, raid: RaidId, player: PlayerId) -> bool {
        self.raids.get(&raid).is_some_and(|r| r.has_attacked(rules, player))
    }

    /// A visitor of this raid is back under another number: what they did before counts on.
    pub fn same_raider(&mut self, raid: RaidId, before: PlayerId, now: PlayerId) {
        let Some(r) = self.raids.get_mut(&raid) else { return };
        for sums in [&mut r.blows, &mut r.sacks, &mut r.looted] {
            if let Some(n) = sums.remove(&before) {
                sums.insert(now, n);
            }
        }
        if r.attacked.remove(&before) {
            r.attacked.insert(now);
        }
    }

    /// A blow landed on this player, at home or as a visitor.
    pub fn hit(&mut self, now: u64, player: PlayerId) {
        match self.visitor(player) {
            Some((_, v)) => {
                v.hit = Some(now);
                v.stop();
            }
            None => self.people.entry(player).or_default().hit = Some(now),
        }
    }

    /// The key part arrived at the thieves' home. It can't be given away for a while.
    pub fn part_arrived(&mut self, rules: &Rules, now: u64, part: KeyPart) {
        self.bound.entry(part.number).or_insert(now.saturating_add(rules.bound));
    }

    pub fn part_is_bound(&self, now: u64, part: KeyPart) -> bool {
        self.bound.get(&part.number).is_some_and(|until| now < *until)
    }
}

/// What a raider in this world is busy with, for their own screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Visit {
    /// When the key part they pull at comes out. A false heart looks the same.
    pub pulled: Option<u64>,
    /// Until then nobody lets them leave, because of a blow they took.
    pub held_until: u64,
    /// The value of what they have taken, and the most they can take in this raid.
    pub sack: u64,
    pub most: u64,
    /// The key part in their hands.
    pub carries: Option<ItemId>,
}

/// Looking on.
impl Raids {
    pub fn visit(&self, rules: &Rules, player: PlayerId) -> Option<Visit> {
        let (raid, v) = self.raids.values().find_map(|r| r.visitors.get(&player).map(|v| (r, v)))?;
        Some(Visit {
            pulled: v.pull.map(|p| p.done),
            held_until: v.hit.map_or(0, |at| at.saturating_add(rules.no_cross_after_hit)),
            sack: raid.sacks.get(&player).copied().unwrap_or(0),
            most: rules.sack_value[usize::from(raid.stage.clamp(1, 5)) - 1],
            carries: raid.loose.filter(|_| raid.carrier() == Some(player)).map(|l| l.part.item),
        })
    }

    /// When this player may go out to raid, or out again.
    pub fn may_cross_from(&self, rules: &Rules, player: PlayerId) -> u64 {
        let Some(p) = self.people.get(&player) else { return 0 };
        let after = |at: Option<u64>, wait: u64| at.map_or(0, |at| at.saturating_add(wait));
        after(p.back, rules.cross_wait).max(after(p.hit, rules.no_cross_after_hit))
    }

    /// Whether this player fell in this raid and is out of it.
    pub fn fell_in(&self, raid: RaidId, player: PlayerId) -> bool {
        self.raids.get(&raid).is_some_and(|r| r.dead.contains(&player))
    }

    pub fn ends(&self, raid: RaidId) -> Option<u64> {
        self.raids.get(&raid).map(|r| r.ends)
    }

    /// The raid in which others come to this team.
    pub fn raid_on(&self, team: TeamId) -> Option<RaidId> {
        self.raids.iter().find(|(_, r)| r.team == team && r.side == Side::Raided {}).map(|(id, _)| *id)
    }

    /// The key part that is out of its machine in this raid, and when it goes back if it lies on the ground.
    pub fn loose_part(&self, rules: &Rules, raid: RaidId) -> Option<(ItemId, Option<u64>)> {
        let l = self.raids.get(&raid)?.loose?;
        let back = match l.at {
            At::Hands { .. } => None,
            At::Ground { since } => Some(since.saturating_add(rules.dropped_returns)),
        };
        Some((l.part.item, back))
    }

    /// The walls of this raid that are damaged and still stand, with the damage in hundredths of a health point.
    pub fn damaged_walls(&self, raid: RaidId) -> impl Iterator<Item = (EntityId, u64)> + '_ {
        let raid = self.raids.get(&raid).into_iter();
        raid.flat_map(|r| r.walls.iter().filter(|(w, d)| **d > 0 && !r.broken.contains(w)).map(|(w, d)| (*w, *d)))
    }
}

/// Raiders in this world.
impl Raids {
    fn visitor(&mut self, player: PlayerId) -> Option<(RaidId, &mut Visitor)> {
        self.raids.iter_mut().find_map(|(id, r)| r.visitors.get_mut(&player).map(|v| (*id, v)))
    }

    /// Everybody of this world who is out on a raid that goes on.
    pub fn all_away(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.away.iter().filter(|(_, a)| self.is_running(a.raid)).map(|(player, _)| *player)
    }

    /// The raid on another world that this player of ours has crossed to.
    pub fn away_in(&self, player: PlayerId) -> Option<RaidId> {
        self.away.get(&player).map(|a| a.raid)
    }

    /// Every visitor with the raid and the team they are raiding.
    pub fn visitors(&self) -> impl Iterator<Item = (PlayerId, RaidId, TeamId)> + '_ {
        self.raids.iter().flat_map(|(id, r)| r.visitors.keys().map(|p| (*p, *id, r.team)))
    }

    /// Who is on the way home by homing stone.
    pub fn homing(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.raids.values().flat_map(|r| r.visitors.iter().filter(|(_, v)| v.homing.is_some()).map(|(p, _)| *p))
    }

    pub fn is_running(&self, raid: RaidId) -> bool {
        self.raids.contains_key(&raid)
    }

    /// The raid in which this team goes over to others.
    pub fn raid_by(&self, team: TeamId) -> Option<RaidId> {
        self.raids.iter().find(|(_, r)| r.team == team && r.side == Side::Raiding {}).map(|(id, _)| *id)
    }

    /// The team of a running raid, and which side it is on.
    pub fn raid_of(&self, raid: RaidId) -> Option<(TeamId, Side)> {
        self.raids.get(&raid).map(|r| (r.team, r.side))
    }

    pub fn broken_walls(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.raids.values().flat_map(|r| r.broken.iter().copied())
    }

    /// More defenders have come, so more raiders may. The number never falls.
    pub fn let_in_up_to(&mut self, raid: RaidId, raiders: u8) {
        if let Some(r) = self.raids.get_mut(&raid) {
            r.raiders = r.raiders.max(raiders);
        }
    }

    /// Whether `admit` would say yes.
    pub fn may_admit(&self, now: u64, raid: RaidId, player: PlayerId) -> Result<(), Refusal> {
        if self.raids.values().any(|r| r.visitors.contains_key(&player)) {
            return Err(Refusal::Busy {});
        }
        let r = self.raids.get(&raid).ok_or(Refusal::NoSuchThing {})?;
        if r.side != (Side::Raided {}) || now >= r.ends || r.dead.contains(&player) {
            return Err(Refusal::NotPossibleHere {});
        }
        (r.visitors.len() < usize::from(r.raiders)).then_some(()).ok_or(Refusal::NoRoom {})
    }

    /// Key parts that are out of their machines and in nobody's bag yet.
    pub fn loose_parts(&self) -> impl Iterator<Item = ItemId> + '_ {
        self.raids.values().filter_map(|r| r.loose.map(|l| l.part.item))
    }

    /// What still fits into this raider's sack, in value.
    pub fn room_in_sack(&self, rules: &Rules, player: PlayerId) -> u64 {
        let Some(raid) = self.raids.values().find(|r| r.visitors.contains_key(&player)) else { return 0 };
        let limit = rules.sack_value[usize::from(raid.stage.clamp(1, 5)) - 1];
        raid.room_left(limit, player)
    }

    /// The raid this player is on as a visitor, while connected.
    pub(crate) fn raider(&mut self, now: u64, player: PlayerId) -> Result<(RaidId, &mut Raid), Refusal> {
        let (id, raid) =
            self.raids.iter_mut().find(|(_, r)| r.visitors.contains_key(&player)).ok_or(Refusal::NotPossibleHere {})?;
        if now >= raid.ends || raid.visitors[&player].gone.is_some() {
            return Err(Refusal::NotInGame {});
        }
        Ok((*id, raid))
    }

    /// Whether this trip may come in. The ledger has checked that it exists. The world gives
    /// the same person the same number for the whole raid, or the dead could come back.
    pub fn admit(&mut self, now: u64, raid: RaidId, player: PlayerId) -> Result<(), Refusal> {
        self.may_admit(now, raid, player)?;
        let r = self.raids.get_mut(&raid).ok_or(Refusal::NoSuchThing {})?;
        r.visitors.insert(player, Visitor::default());
        Ok(())
    }

    /// One blow against a wall of the raided team. More raiders on one wall are faster,
    /// but each adds less than the one before.
    pub fn strike_wall(
        &mut self,
        rules: &Rules,
        now: u64,
        player: PlayerId,
        wall: EntityId,
        owner: TeamId,
        state: WallNow,
    ) -> Result<Blow, Refusal> {
        let (_, raid) = self.raider(now, player)?;
        if raid.team != owner {
            return Err(Refusal::NotYours {});
        }
        if raid.broken.contains(&wall) {
            return Err(Refusal::NotPossibleHere {});
        }
        let me = raid.visitors.get_mut(&player).expect("raider() found it");
        if !since(now, me.blow.map(|b| b.at), TICKS_PER_SECOND) {
            return Err(Refusal::Busy {});
        }
        me.blow = Some(LastBlow { wall, at: now });
        me.stop();
        let blows = raid.blows.entry(player).or_default();
        *blows = blows.saturating_add(1);
        // Two seconds, because everybody strikes once a second and rarely at the same moment.
        let recent =
            |v: &&Visitor| v.blow.is_some_and(|b| b.wall == wall && now.saturating_sub(b.at) < 2 * TICKS_PER_SECOND);
        let together = raid.visitors.values().filter(recent).count().clamp(1, rules.ram.len());
        // Hundredths of a health point for this blow.
        let mut damage = rules.ram[together - 1] * rules.ram_pct[usize::from(raid.stage.clamp(1, 5)) - 1];
        if state.fed {
            damage = damage * rules.fed_pct / 100;
        }
        // Somebody who defends alone against more can still hold the wall for a while.
        if state.guards > 0 && usize::from(state.guards) < together {
            damage = damage * rules.guarded_pct / 100;
        }
        let first = !raid.walls.contains_key(&wall);
        let sum = raid.walls.entry(wall).or_default();
        *sum = sum.saturating_add((damage / together as u64).max(1));
        let breaks = *sum >= u64::from(state.health) * 100;
        if breaks {
            raid.broken.insert(wall);
        }
        Ok(Blow { first, breaks })
    }

    /// The damage of a wall that stands, in hundredths of a health point, when its owner may
    /// mend it now. `Busy` while the latest blow of a raider who is here was at this wall,
    /// less than `Rules::mend_quiet` ago.
    pub fn mendable(&self, rules: &Rules, now: u64, wall: EntityId) -> Result<u64, Refusal> {
        let of_wall = |r: &Raid| r.walls.get(&wall).copied().filter(|d| *d > 0 && !r.broken.contains(&wall));
        let (raid, damage) =
            self.raids.values().find_map(|r| of_wall(r).map(|d| (r, d))).ok_or(Refusal::NotPossibleHere {})?;
        let at_it = |v: &Visitor| v.blow.is_some_and(|b| b.wall == wall && !since(now, Some(b.at), rules.mend_quiet));
        if raid.visitors.values().any(at_it) {
            return Err(Refusal::Busy {});
        }
        Ok(damage)
    }

    /// Walls that bear the marks of blows but still stand, in rising order for each raid.
    pub fn damaged(&self) -> impl Iterator<Item = EntityId> + '_ {
        let hurt = |r: &'_ Raid| -> Vec<EntityId> {
            r.walls.iter().filter(|(w, d)| **d > 0 && !r.broken.contains(w)).map(|(w, _)| *w).collect()
        };
        self.raids.values().flat_map(hurt)
    }

    /// The wall is whole again. The entry stays, so that the next blow is not told as a new
    /// attack.
    pub fn mended(&mut self, wall: EntityId) {
        self.raids.values_mut().filter_map(|r| r.walls.get_mut(&wall)).for_each(|damage| *damage = 0);
    }

    /// A broken wall was raised again while the raid goes on. It can be broken anew.
    pub fn raised(&mut self, wall: EntityId) {
        for raid in self.raids.values_mut() {
            if raid.broken.remove(&wall) {
                raid.walls.insert(wall, 0);
            }
        }
    }

    /// True while a wall lies open. Raiders and defenders can walk through.
    pub fn is_broken(&self, wall: EntityId) -> bool {
        self.raids.values().any(|r| r.broken.contains(&wall))
    }

    /// Starts to pull the key part out of a machine. `tick` finishes it, so a client can't
    /// say that the time is over. `pull_pct` is what the machine's own fittings make of the time.
    pub fn steal(
        &mut self,
        rules: &Rules,
        now: u64,
        player: PlayerId,
        machine: EntityId,
        owner: TeamId,
        part: Option<KeyPart>,
        pull_pct: u16,
    ) -> Result<(), Refusal> {
        let (_, raid) = self.raider(now, player)?;
        if raid.team != owner {
            return Err(Refusal::NotYours {});
        }
        let part = part.ok_or(Refusal::NoSuchThing {})?;
        if u64::from(part.tier) < rules.steal_tier {
            return Err(Refusal::NotPossibleHere {});
        }
        self.pull(rules, now, player, machine, Some(part), pull_pct)
    }

    /// The same at a false heart. Nothing may tell the raider before the time is over, so
    /// every refusal is the one that a real machine would give.
    pub fn steal_false(
        &mut self,
        rules: &Rules,
        now: u64,
        player: PlayerId,
        heart: Standing,
        pull_pct: u16,
    ) -> Result<(), Refusal> {
        let (_, raid) = self.raider(now, player)?;
        if raid.team != heart.owner {
            return Err(Refusal::NotYours {});
        }
        if heart.tool != (Tool::FalseHeart {}) || !raid.works(now, heart.id) {
            return Err(Refusal::NoSuchThing {});
        }
        self.pull(rules, now, player, heart.id, None, pull_pct)
    }

    fn pull(
        &mut self,
        rules: &Rules,
        now: u64,
        player: PlayerId,
        machine: EntityId,
        part: Option<KeyPart>,
        pull_pct: u16,
    ) -> Result<(), Refusal> {
        let (_, raid) = self.raider(now, player)?;
        if !raid.may_lose {
            return Err(Refusal::NotPossibleHere {});
        }
        if raid.loose.is_some() {
            return Err(Refusal::Busy {});
        }
        let me = raid.visitors.get_mut(&player).expect("raider() found it");
        if me.pull.is_some_and(|p| p.machine == machine && p.part == part) {
            return Err(Refusal::Busy {});
        }
        let time = rules.pull * u64::from(pull_pct).max(rules.pull_least_pct) / 100;
        me.stop();
        me.pull = Some(Pull { machine, part, done: now.saturating_add(time.max(1)) });
        Ok(())
    }

    /// The raider moved away or let go.
    pub fn stop_pulling(&mut self, player: PlayerId) {
        if let Some((_, v)) = self.visitor(player) {
            v.stop();
        }
    }

    /// Goods from the raided team's stores go into the sack. `value` is what they are worth
    /// together. There is one sackful for each raider and raid, however often they come back,
    /// and throwing something away doesn't make room. All raiders together carry off no more
    /// sacks than the raided team has active members, so a bigger team gains nothing by its size
    /// from somebody who plays alone. `at_base`: the store belongs to the
    /// base and not to an open mine.
    pub fn fill_sack(
        &mut self,
        rules: &Rules,
        now: u64,
        player: PlayerId,
        owner: TeamId,
        value: u64,
        at_base: bool,
    ) -> Result<(), Refusal> {
        let (_, raid) = self.raider(now, player)?;
        if raid.team != owner {
            return Err(Refusal::NotYours {});
        }
        let limit = rules.sack_value[usize::from(raid.stage.clamp(1, 5)) - 1];
        if value > raid.room_left(limit, player) {
            return Err(Refusal::NoRoom {});
        }
        let had = raid.sacks.get(&player).copied().unwrap_or(0);
        let sum = had.saturating_add(value);
        raid.sacks.insert(player, sum);
        if at_base {
            let had = raid.looted.entry(player).or_default();
            *had = had.saturating_add(value);
        }
        raid.visitors.get_mut(&player).expect("raider() found it").stop();
        Ok(())
    }

    /// The key part this raider carries. The carrier glows, is slow and has one hand free.
    pub fn carries(&self, player: PlayerId) -> Option<KeyPart> {
        self.raids.values().filter_map(|r| r.loose).find(|l| l.at == At::Hands { player }).map(|l| l.part)
    }

    pub fn drop_part(&mut self, now: u64, player: PlayerId, pos: Pos) -> Result<Outcome, Refusal> {
        let (id, raid) = self.raider(now, player)?;
        raid.let_go(id, now, player, pos).ok_or(Refusal::NoSuchThing {})
    }

    /// Another raider, or the same one, picks it up again.
    pub fn pick_up_part(&mut self, now: u64, player: PlayerId) -> Result<KeyPart, Refusal> {
        let (_, raid) = self.raider(now, player)?;
        let loose = raid.loose.as_mut().ok_or(Refusal::NoSuchThing {})?;
        if matches!(loose.at, At::Hands { .. }) {
            return Err(Refusal::NoSuchThing {});
        }
        loose.at = At::Hands { player };
        let part = loose.part;
        raid.visitors.get_mut(&player).expect("raider() found it").stop();
        Ok(part)
    }

    /// A defender touches a part that lies on the ground. It goes back at once.
    pub fn rescue_part(&mut self, team: TeamId) -> Result<Outcome, Refusal> {
        let raided = |(_, r): &(&RaidId, &mut Raid)| r.team == team && r.side == Side::Raided {};
        let (id, raid) = self.raids.iter_mut().find(raided).ok_or(Refusal::NotPossibleHere {})?;
        match raid.loose {
            Some(Loose { at: At::Ground { .. }, .. }) => raid.part_back(*id).ok_or(Refusal::NoSuchThing {}),
            _ => Err(Refusal::NoSuchThing {}),
        }
    }

    /// Out through the portal, alive. The answer is the key part that leaves this world for
    /// good; it goes into the list with which the trip is closed.
    pub fn leave(&mut self, rules: &Rules, now: u64, player: PlayerId) -> Result<Option<KeyPart>, Refusal> {
        let (id, raid) = self.raider(now, player)?;
        if !since(now, raid.visitors[&player].hit, rules.no_cross_after_hit) {
            return Err(Refusal::Busy {});
        }
        raid.visitors.remove(&player);
        if raid.loose.is_none_or(|l| l.at != At::Hands { player }) {
            return Ok(None);
        }
        let part = raid.loose.take().map(|l| l.part);
        let (team, hour) = (raid.team, raid.hour);
        let team = self.teams.entry(team).or_default();
        team.lost.add(hour);
        let may_lose = team.lost.count(hour) < rules.parts_per_day;
        self.raids.entry(id).and_modify(|r| r.may_lose = may_lose);
        Ok(part)
    }

    /// A raider died. What they carried lies where they fell, and they can't come back.
    pub fn died(&mut self, now: u64, player: PlayerId, pos: Pos, out: &mut Vec<Outcome>) {
        let Some((id, raid)) = self.raids.iter_mut().find(|(_, r)| r.visitors.contains_key(&player)) else { return };
        out.extend(raid.let_go(*id, now, player, pos));
        raid.send_home(*id, player, out);
    }

    /// The connection is gone. A carried part falls at once, the body stays for a while.
    pub fn disconnected(&mut self, now: u64, player: PlayerId, pos: Pos) -> Option<Outcome> {
        let (id, raid) = self.raids.iter_mut().find(|(_, r)| r.visitors.contains_key(&player))?;
        let dropped = raid.let_go(*id, now, player, pos);
        let v = raid.visitors.get_mut(&player)?;
        v.gone.get_or_insert(now);
        v.stop();
        dropped
    }

    /// Call it after `disconnected` of the old connection, never before.
    pub fn connected(&mut self, player: PlayerId) {
        if let Some((_, v)) = self.visitor(player) {
            v.gone = None;
        }
    }

    /// When somebody who died at home may stand up again: late, while their team is raided.
    pub fn back_on_feet(&self, rules: &Rules, now: u64, team: TeamId) -> u64 {
        let raided = self.raids.values().find(|r| r.team == team && r.side == Side::Raided {});
        // Whoever has nobody to hold the base meanwhile is back in half the time.
        now.saturating_add(raided.map_or(0, |r| rules.defender_out / if r.active <= 1 { 2 } else { 1 }))
    }

    /// Once every tick, after the commands. `part_in` says which key part is in a machine.
    pub fn tick(
        &mut self,
        rules: &Rules,
        now: u64,
        people: &dyn People,
        part_in: &dyn Fn(EntityId) -> Option<KeyPart>,
    ) -> Vec<Outcome> {
        let mut out = Vec::new();
        self.close_sign_up(rules, now, people, &mut out);
        for (id, raid) in &mut self.raids {
            raid.count(now, people);
            if now < raid.ends {
                raid.time_passes(rules, *id, now, part_in, &mut out);
            }
        }
        let over: Vec<RaidId> = self.raids.iter().filter(|(_, r)| now >= r.ends).map(|(id, _)| *id).collect();
        for id in over {
            self.end(rules, now, id, true, &mut out);
        }
        let wait = rules.cross_wait.max(rules.no_cross_after_hit);
        self.people.retain(|_, p| !since(now, p.back, wait) || !since(now, p.hit, wait));
        self.bound.retain(|_, until| now < *until);
        out
    }

    /// The server ends a raid: its real time is over, or it is called off because a server
    /// was down. A raid that has run its full length is never called off.
    pub fn close(
        &mut self,
        rules: &Rules,
        now: u64,
        raid: RaidId,
        called_off: bool,
        people: &dyn People,
    ) -> Result<Vec<Outcome>, Refusal> {
        let r = self.raids.get_mut(&raid).ok_or(Refusal::NoSuchThing {})?;
        r.count(now, people);
        if !called_off {
            // The hour is over, but a slow world didn't get through all of its ticks.
            r.skipped = r.skipped.saturating_add(r.ends.saturating_sub(r.counted_to));
        }
        let time = !called_off || now >= r.ends;
        let mut out = Vec::new();
        self.end(rules, now, raid, time, &mut out);
        Ok(out)
    }

    fn end(&mut self, rules: &Rules, now: u64, id: RaidId, time: bool, out: &mut Vec<Outcome>) {
        let Some(mut raid) = self.raids.remove(&id) else { return };
        raid.note_attackers(rules, id, out);
        out.extend(raid.part_back(id));
        while let Some(player) = raid.visitors.keys().next().copied() {
            raid.send_home(id, player, out);
        }
        // Whoever is still over there went out too.
        let out_there = self.away.iter().filter(|(_, a)| a.raid == id && since(now, Some(a.since), rules.leave_counts));
        raid.went.extend(out_there.map(|(p, _)| *p));
        let counted = self.account(rules, id, &raid, time);
        out.push(Outcome::RaidEnded { raid: id, team: raid.team, counted });
    }
}

impl Raid {
    /// What still goes into this raider's sack: the room in it, and what the team as a whole may lose.
    fn room_left(&self, sack: u64, player: PlayerId) -> u64 {
        let own = sack.saturating_sub(self.sacks.get(&player).copied().unwrap_or(0));
        let all = self.sacks.values().fold(0u64, |sum, v| sum.saturating_add(*v));
        own.min(sack.saturating_mul(u64::from(self.active.max(1))).saturating_sub(all))
    }

    /// Counts the time in which enough of the team are there. When this world stood still
    /// for a while, nobody knows who was there, and nobody is blamed.
    fn count(&mut self, now: u64, people: &dyn People) {
        let until = now.min(self.ends);
        let passed = until.saturating_sub(self.counted_to);
        if passed > TICKS_PER_SECOND {
            self.skipped = self.skipped.saturating_add(passed);
        } else if people.online(self.team) >= self.needed {
            self.present = self.present.saturating_add(passed);
        }
        self.counted_to = until.max(self.counted_to);
    }

    fn part_back(&mut self, raid: RaidId) -> Option<Outcome> {
        let loose = self.loose.take()?;
        self.shut = None;
        Some(Outcome::PartBack { raid, machine: loose.machine, part: loose.part })
    }

    fn let_go(&mut self, raid: RaidId, now: u64, player: PlayerId, pos: Pos) -> Option<Outcome> {
        let loose = self.loose.as_mut().filter(|l| l.at == At::Hands { player })?;
        loose.at = At::Ground { since: now };
        Some(Outcome::PartDropped { raid, part: loose.part, pos })
    }

    fn send_home(&mut self, raid: RaidId, player: PlayerId, out: &mut Vec<Outcome>) {
        self.visitors.remove(&player);
        self.dead.insert(player);
        out.push(Outcome::SentHome { raid, player });
    }

    fn time_passes(
        &mut self,
        rules: &Rules,
        id: RaidId,
        now: u64,
        part_in: &dyn Fn(EntityId) -> Option<KeyPart>,
        out: &mut Vec<Outcome>,
    ) {
        if matches!(self.loose, Some(Loose { at: At::Ground { since: s }, .. }) if since(now, Some(s), rules.dropped_returns))
        {
            out.extend(self.part_back(id));
        }
        let gone = |v: &Visitor| v.gone.is_some_and(|g| since(now, Some(g), rules.body_stays));
        let left: Vec<PlayerId> = self.visitors.iter().filter(|(_, v)| gone(v)).map(|(p, _)| *p).collect();
        for player in left {
            self.send_home(id, player, out);
        }
        self.beat_tools(id, now, out);
        // Two raiders can pull at two machines. Whoever is through first gets the only part.
        let mut done: Vec<(u64, PlayerId, Pull)> = Vec::new();
        for (player, v) in &mut self.visitors {
            if let Some(pull) = v.pull.take_if(|p| now >= p.done) {
                done.push((pull.done, *player, pull));
            }
        }
        done.sort_unstable_by_key(|(at, player, _)| (*at, *player));
        for (_, player, Pull { machine, part, .. }) in done {
            let Some(part) = part else {
                self.beaten.insert(machine, self.ends);
                out.push(Outcome::WasFalse { raid: id, player, machine });
                if self.attacked.insert(player) {
                    out.push(Outcome::Attacked { raid: id, player });
                }
                continue;
            };
            if self.may_lose && self.loose.is_none() && part_in(machine) == Some(part) {
                self.loose = Some(Loose { part, machine, at: At::Hands { player } });
                self.shut = Some(Shut { machine, until: now.saturating_add(rules.portcullis).min(self.ends) });
                self.visitors.values_mut().for_each(|v| v.pull = None);
                out.push(Outcome::PartPulled { raid: id, player, machine, part });
                if self.attacked.insert(player) {
                    out.push(Outcome::Attacked { raid: id, player });
                }
            }
        }
        // Enough blows, or half a sack from the base: whoever did that was not just standing outside.
        self.note_attackers(rules, id, out);
    }

    fn has_attacked(&self, rules: &Rules, player: PlayerId) -> bool {
        let sack = rules.sack_value[usize::from(self.stage.clamp(1, 5)) - 1];
        self.attacked.contains(&player)
            || self.blows.get(&player).is_some_and(|n| *n >= rules.base_blows)
            || self.looted.get(&player).is_some_and(|v| sack > 0 && *v >= sack / 2)
    }

    fn note_attackers(&mut self, rules: &Rules, id: RaidId, out: &mut Vec<Outcome>) {
        let busy = self.blows.keys().chain(self.looted.keys()).copied();
        let attackers: Vec<PlayerId> = busy.filter(|p| self.has_attacked(rules, *p)).collect();
        for player in attackers {
            if self.attacked.insert(player) {
                out.push(Outcome::Attacked { raid: id, player });
            }
        }
    }
}
