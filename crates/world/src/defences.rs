//! The defence tools of a raided team as they stand in the world: which of them notice
//! raiders, what raiders can do against them, and the portcullis and homing stone.
//! What a tool does is decided in `ff-raids`; this finds reach, position and items.

use crate::commands::Who;
use crate::watch::{WATCH_POST, WINDING_KEY};
use crate::World;
use ff_api::{
    Audience, Box3, BuildKind, EntityId, Event, Ground, PlayerId, Refusal, SiteChange, SiteId, Solids, TeamId,
};
use ff_base::{Pos, STEPS_PER_SECOND, TICKS_PER_SECOND};
use ff_building::{Built, Kind, Shape};
use ff_content::{ItemId, MachineId, StructureId};
use ff_players::body;
use ff_raids::{Beating, Sign, Standing, Tool, Trick};
use std::collections::BTreeSet;

/// So near to the middle of a tripwire one has walked into it.
const WIRE_MM: u64 = 2500;
/// Where geese and dogs live.
const ANIMAL_HOMES: [&str; 2] = ["goose_pen", "kennel"];
const FALSE_HEART: &str = "false_heart";
/// What geese and dogs eat.
const FODDER: &str = "fodder";
/// From the middle of a homing stone to where one arrives beside it.
const BESIDE_MM: i32 = 1500;
/// Who wears them gets closer to geese and clockwork guards.
pub(crate) const SOFT_BOOTS: &str = "soft_boots";
/// The mirrors of a tower are so far below its top.
const MIRRORS_MM: i32 = 1500;
const HEAD_MM: i32 = 1600;
/// What is lower than this nobody needs a hook for.
const CLIMBED_MM: i32 = 1500;
/// Whoever climbs a wall stands so far in from its edge.
const ONTO_MM: i32 = 400;
/// The way from the rope onto the wall is looked at in so many steps, each shorter than a body is wide.
const ACROSS_STEPS: i32 = 24;
/// So far above or below the top of a trap feet still tread on it.
const TREAD_MM: i32 = 200;

pub(crate) struct Placed {
    pub on: Standing,
    pos: Pos,
}

fn trick(item: &str) -> Option<Trick> {
    Some(match item {
        "wire_cutters" => Trick::Cutters {},
        "plank" => Trick::Board {},
        "clapper_felt" => Trick::Felt {},
        "smoke_pot" => Trick::Smoke {},
        "drowsy_bait" => Trick::Bait {},
        "iron_wedge" => Trick::Wedge {},
        WINDING_KEY => Trick::Key {},
        "touchstone" => Trick::Touchstone {},
        "grappling_hook" => Trick::Hook {},
        _ => return None,
    })
}

fn structure_tool(id: &str) -> Option<Tool> {
    Some(match id {
        "tripwire" => Tool::Tripwire {},
        "alarm_bell" => Tool::Bell {},
        "mirror_tower" => Tool::Mirror {},
        "portcullis" => Tool::Portcullis {},
        "spike_bed" => Tool::SpikeBed {},
        "snare" => Tool::Snare {},
        _ => return None,
    })
}

impl World {
    /// Whether a thing of this kind is a defence tool, of which a site holds only so many.
    pub(crate) fn is_defence(&self, kind: &BuildKind) -> bool {
        match *kind {
            BuildKind::Structure { id } => self
                .content
                .structure(id)
                .is_some_and(|s| matches!(s.id.as_str(), "tripwire" | "alarm_bell" | "mirror_tower" | "portcullis")),
            BuildKind::Machine { id } => {
                self.content.machine(id).is_some_and(|m| matches!(m.id.as_str(), "goose_pen" | "kennel" | WATCH_POST))
            }
            _ => false,
        }
    }

    pub(crate) fn tools_at(&self, site: SiteId) -> u32 {
        // A false key part counts too.
        let standing = self.building.all().filter(|(id, b)| {
            b.site == site
                && (self.hours.decoys.contains(id)
                    || matches!(b.shape, Shape::Block { ref kind, .. } if self.is_defence(kind)))
        });
        standing.count() as u32
    }

    /// The defence tools on this land, and whether each would do its work now. As they are counted by `tools_at`.
    pub(crate) fn tool_states(&self, site: SiteId) -> Vec<(BuildKind, bool)> {
        let machines = (0..self.content.machines.len() as u16).map(MachineId);
        let machines = machines.filter(|id| self.is_defence(&BuildKind::Machine { id: *id })).map(Kind::Machine);
        let structures = (0..self.content.structures.len() as u16).map(StructureId);
        let structures = structures.filter(|id| self.is_defence(&BuildKind::Structure { id: *id }));
        let kinds = machines.chain(structures.map(Kind::Structure));
        let decoys = self.hours.decoys.iter().filter_map(|id| Some((*id, self.building.get(*id)?)));
        let here = self.standing(kinds).chain(decoys).filter(|(_, b)| b.site == site);
        // A pen without fodder does nothing.
        let works = |id, b: &Built| self.tool(id, b, true).is_some() && self.hours.raids.works(self.tick(), id);
        let state = |(id, b): (EntityId, &Built)| match b.shape {
            Shape::Block { ref kind, .. } => Some((kind.clone(), works(id, b))),
            Shape::Line { .. } => None,
        };
        here.filter_map(state).collect()
    }

    /// What a raider could work on, if this is such a thing. A real machine only counts
    /// with `real`: asking the factory about every machine would cost too much each tick.
    fn tool(&self, id: EntityId, built: &Built, real: bool) -> Option<Placed> {
        let Shape::Block { ref kind, pos, .. } = built.shape else { return None };
        if real && self.hours.decoys.contains(&id) {
            let on = Standing { id, tool: Tool::FalseHeart {}, site: built.site, owner: built.team };
            return Some(Placed { on, pos });
        }
        let tool = match *kind {
            BuildKind::Structure { id } => {
                let s = self.content.structure(id)?;
                let wall = s.size.y >= CLIMBED_MM;
                structure_tool(&s.id).or((real && wall).then_some(Tool::Wall {}))?
            }
            BuildKind::Machine { id: machine } => match self.content.machine(machine)?.id.as_str() {
                // A hungry animal warns nobody.
                "goose_pen" if self.is_fed(id) => Tool::Geese {},
                "kennel" if self.is_fed(id) => Tool::Dogs {},
                WATCH_POST => Tool::Clockwork {},
                FALSE_HEART => Tool::FalseHeart {},
                // To a touchstone a machine with a key part is one too.
                _ if real && self.factory.key_part(&self.content, id).is_some() => Tool::RealHeart {},
                _ => return None,
            },
            _ => return None,
        };
        Some(Placed { on: Standing { id, tool, site: built.site, owner: built.team }, pos })
    }

    /// The kennels of a team whose dogs would run now: fed, and not asleep from bait.
    pub(crate) fn kennels(&self, team: TeamId) -> Vec<(EntityId, Pos)> {
        let Some(kind) = self.content.find_machine("kennel") else { return vec![] };
        let all: BTreeSet<EntityId> = self.building.of_team(team, Kind::Machine(kind)).collect();
        all.into_iter().filter_map(|id| Some((id, self.kennel(id)?))).collect()
    }

    /// Where this kennel stands, if its dogs would run now.
    pub(crate) fn kennel(&self, id: EntityId) -> Option<Pos> {
        let placed = self.tool(id, self.building.get(id)?, false).filter(|p| p.on.tool == Tool::Dogs {})?;
        self.hours.raids.works(self.tick(), id).then_some(placed.pos)
    }

    pub(crate) fn block_at(&self, id: EntityId) -> Option<Pos> {
        match self.building.get(id)?.shape {
            Shape::Block { pos, .. } => Some(pos),
            Shape::Line { .. } => None,
        }
    }

    /// The fodder that lies in a pen or kennel.
    fn fodder_in(&self, id: EntityId) -> Option<ItemId> {
        let fodder = self.content.find_item(FODDER)?;
        let inside = self.factory.view(&self.content, id)?.inside;
        inside.iter().any(|s| s.item == fodder && s.amount > 0).then_some(fodder)
    }

    fn is_fed(&self, id: EntityId) -> bool {
        self.fodder_in(id).is_some()
    }

    pub(crate) fn is_animal_home(&self, shape: &Shape) -> bool {
        let Shape::Block { kind: BuildKind::Machine { id }, .. } = shape else { return false };
        ANIMAL_HOMES.iter().any(|home| self.content.find_machine(home) == Some(*id))
    }

    /// Every so often each goose pen and kennel eats one fodder.
    pub(crate) fn feed_animals(&mut self) {
        let every = self.hours.rules.fodder;
        if every == 0 || !self.tick().is_multiple_of(every) {
            return;
        }
        let homes = ANIMAL_HOMES.iter().filter_map(|id| self.content.find_machine(id)).map(Kind::Machine);
        let hungry: Vec<(EntityId, SiteId, ItemId)> =
            self.standing(homes).filter_map(|(id, b)| Some((id, b.site, self.fodder_in(id)?))).collect();
        for (entity, site, item) in hungry {
            let change = SiteChange::Take { entity, item, amount: 1 };
            if self.factory.check(&self.content, site, &change).is_ok() {
                self.change(site, change);
                self.count(|b| &mut b.used, &[(item, 1)]);
            }
        }
    }

    pub(crate) fn placed(&self, id: EntityId) -> Option<Placed> {
        self.tool(id, self.building.get(id)?, true)
    }

    /// Asked in every tick of a raid.
    fn tools_of(&self, team: TeamId) -> impl Iterator<Item = Placed> + '_ {
        let structures = self.content.structures.iter().zip(0..).filter(|(s, _)| structure_tool(&s.id).is_some());
        let machines = ANIMAL_HOMES.iter().chain([&FALSE_HEART]).filter_map(|id| self.content.find_machine(id));
        let kinds = structures.map(|(_, n)| Kind::Structure(StructureId(n))).chain(machines.map(Kind::Machine));
        // In the order of all that stands: the first bell of a site is the one that rings.
        let all: BTreeSet<EntityId> = kinds.flat_map(|kind| self.building.of_team(team, kind)).collect();
        all.into_iter().filter_map(|id| self.tool(id, self.building.get(id)?, false))
    }

    /// Traps, wires, geese and watchtowers look out for raiders. Bells hear blows, see `bells_ring`.
    pub(crate) fn ring_alarms(&mut self) {
        let raiders: Vec<(PlayerId, TeamId)> = self.hours.raids.visitors().map(|(p, _, team)| (p, team)).collect();
        let teams: BTreeSet<TeamId> = raiders.iter().map(|(_, team)| *team).collect();
        let boots = self.content.find_item(SOFT_BOOTS);
        for team in teams {
            let alarms: Vec<Placed> = self.tools_of(team).collect();
            let there: Vec<(PlayerId, Pos, bool)> = raiders
                .iter()
                .filter(|(_, t)| *t == team)
                .filter_map(|(p, _)| {
                    let player = self.players.get(*p)?;
                    // Boots count when they are carried: nothing is worn on the feet yet.
                    Some((*p, player.pos, boots.is_some_and(|b| player.bag.count(b) > 0)))
                })
                .collect();
            for alarm in &alarms {
                let tower = alarm.on.tool == Tool::Mirror {};
                // Looking far costs time, so it does that once a second.
                if tower && !self.tick().is_multiple_of(TICKS_PER_SECOND) {
                    continue;
                }
                let blind = tower && self.in_smoke(alarm.pos);
                let sees =
                    |p: Pos| alarm.pos.distance(p) <= self.far(self.hours.rules.mirror_mm) && self.tower_sees(alarm, p);
                let seen: Vec<bool> = there.iter().map(|(_, p, _)| tower && !blind && sees(*p)).collect();
                let count = seen.iter().filter(|s| **s).count().min(255) as u8;
                let bell = alarms.iter().find(|a| a.on.tool == Tool::Bell {} && a.on.site == alarm.on.site);
                for (&(player, pos, soft), &seen) in there.iter().zip(&seen) {
                    let sign = match alarm.on.tool {
                        Tool::Tripwire {} if pos.within(alarm.pos, WIRE_MM) => Sign::Through,
                        Tool::SpikeBed {} | Tool::Snare {} if self.steps_on(player, alarm.on.id) => Sign::Through,
                        Tool::Geese {} => Sign::Near { mm: alarm.pos.distance(pos) / self.far(1), soft },
                        Tool::Mirror {} if seen => {
                            Sign::Seen { mm: alarm.pos.distance(pos) / self.far(1), raiders: count }
                        }
                        Tool::Dogs {} => Sign::Scent { at: self.map.site_at(pos.x, pos.z) },
                        _ => continue,
                    };
                    if self.ring(player, alarm.on, sign, bell.map(|b| b.on.id)) {
                        self.spring(player, alarm.on.id, alarm.on.tool);
                    }
                }
            }
        }
    }

    /// Whether no wall, floor or roof hides this place from the mirrors on top of the tower.
    fn tower_sees(&self, tower: &Placed, at: Pos) -> bool {
        let shape = self.building.get(tower.on.id).map(|b| &b.shape);
        let Some(Shape::Block { kind: BuildKind::Structure { id }, .. }) = shape else { return false };
        let high = self.content.structure(*id).map_or(0, |s| s.size.y);
        let mirrors = tower.pos.plus(Pos::new(0, high - MIRRORS_MM, 0));
        !self.building.wall_between(mirrors, at.plus(Pos::new(0, self.far(HEAD_MM), 0)), tower.on.id)
    }

    /// A blow against a wall of a site is heard by its bells.
    pub(crate) fn bells_ring(&mut self, raider: PlayerId, team: TeamId, site: SiteId) {
        let bells: Vec<Standing> =
            self.tools_of(team).map(|p| p.on).filter(|on| on.tool == Tool::Bell {} && on.site == site).collect();
        for bell in bells {
            self.ring(raider, bell, Sign::Blow, None);
        }
    }

    fn ring(&mut self, raider: PlayerId, on: Standing, sign: Sign, bell: Option<EntityId>) -> bool {
        let now = self.tick();
        let hours = &mut self.hours;
        if let Some(alarm) = hours.raids.notice(&hours.rules, now, raider, on, sign, bell) {
            let event = Event::AlarmRang { tool: alarm.tool, site: alarm.site, raiders: alarm.raiders };
            self.tell_team(on.owner, event);
            return true;
        }
        false
    }

    /// Whether the player's feet are on the trap. Who jumps it or rides over it is not.
    fn steps_on(&self, player: PlayerId, trap: EntityId) -> bool {
        !self.is_mounted(player) && self.players.get(player).is_some_and(|p| self.on_trap(p.pos, trap))
    }

    /// Whether feet at this place are on the trap.
    fn on_trap(&self, at: Pos, trap: EntityId) -> bool {
        let Some(Shape::Block { kind: BuildKind::Structure { id }, pos, turn, .. }) =
            self.building.get(trap).map(|b| &b.shape)
        else {
            return false;
        };
        let Some(size) = self.content.structure(*id).map(|s| s.size) else { return false };
        let space = Box3::standing(*pos, size, *turn);
        (space.low.x..=space.high.x).contains(&at.x)
            && (space.low.z..=space.high.z).contains(&at.z)
            && (space.low.y - TREAD_MM..=space.high.y + TREAD_MM).contains(&at.y)
    }

    /// The working trap under these feet, whoever's it is: whole, and not made harmless by raiders.
    pub(crate) fn trap_under(&self, at: Pos) -> Option<(EntityId, Tool)> {
        let around = Pos::new(TREAD_MM, TREAD_MM, TREAD_MM);
        let area = Box3 { low: at.plus(Pos::new(-around.x, -around.y, -around.z)), high: at.plus(around) };
        let traps = self.building.blocks_near(&area).filter_map(|id| {
            let Shape::Block { kind: BuildKind::Structure { id: kind }, .. } = self.building.get(id)?.shape else {
                return None;
            };
            let tool = structure_tool(&self.content.structure(kind)?.id)?;
            let trap = matches!(tool, Tool::SpikeBed {} | Tool::Snare {});
            let works = trap && !self.building.is_broken(id) && self.hours.raids.works(self.tick(), id);
            (works && self.on_trap(at, id)).then_some((id, tool))
        });
        traps.min_by_key(|(id, _)| *id)
    }

    /// Strays are caught by traps like raiders, as they step onto one: `before` is where each stood before this
    /// step, so nothing has to be remembered. No alarm rings for them.
    pub(crate) fn strays_tread(&mut self, before: &[(PlayerId, Pos, u16)]) {
        for &(id, from, _) in before {
            let Some((at, _)) = self.fights.stands(id).filter(|_| !self.fights.has_fallen(id)) else { continue };
            let Some((trap, tool)) = self.trap_under(at) else { continue };
            if self.on_trap(from, trap) {
                continue;
            }
            match tool {
                Tool::SpikeBed {} => self.spiked(id, self.trap_pct(trap)),
                // The moment it was caught is that of its latest hurt, which is saved with the fights.
                _ => {
                    if let Some(f) = self.fights.fighter(id).copied() {
                        self.fights.note(id, &f, self.step);
                        self.stung(id, 0);
                    }
                }
            }
        }
    }

    /// Whether a snare has this stray by the leg now. A blow against one that still stands in it draws it tight again.
    pub(crate) fn stray_snared(&self, id: PlayerId) -> bool {
        let lasts = self.number("snare_hold_seconds", 5) * STEPS_PER_SECOND;
        let fresh = self.fights.hurt(id).is_some_and(|h| h.since + lasts > self.step);
        let at = self.fights.stands(id);
        fresh && at.is_some_and(|(at, _)| matches!(self.trap_under(at), Some((_, Tool::Snare {}))))
    }

    /// What this trap does more because one of its team who knows how is there, in percent.
    fn trap_pct(&self, trap: EntityId) -> u32 {
        let Some(team) = self.building.get(trap).map(|b| b.team) else { return 100 };
        let there = self.players.all().filter(|(_, p)| p.team == team && p.here);
        there.map(|(id, _)| self.knack(id).trap_pct).max().unwrap_or(100).max(100)
    }

    /// What a trap does to the raider who set it off.
    fn spring(&mut self, raider: PlayerId, trap: EntityId, tool: Tool) {
        match tool {
            Tool::SpikeBed {} => self.spiked(raider, self.trap_pct(trap)),
            Tool::Snare {} => {
                self.stand_still(raider);
                self.stung(raider, 0);
            }
            _ => {}
        }
    }

    /// Whether a snare or a hound has this player by the leg now. Only snares that have just gone off
    /// are looked at, so this is cheap enough to ask at every step a client sends.
    pub(crate) fn is_snared(&self, player: PlayerId) -> bool {
        let lasts = self.number("snare_hold_seconds", 5) * TICKS_PER_SECOND;
        self.hounds.hold(player, self.step)
            || self.hours.raids.rang_within(self.tick(), lasts * 3).any(|(id, ago)| {
                let snare = self.placed(id).is_some_and(|p| p.on.tool == Tool::Snare {});
                snare && self.steps_on(player, id) && ago < lasts * u64::from(self.trap_pct(id)) / 100
            })
    }

    /// Whether this structure is a trap, which a site holds only so many of.
    pub(crate) fn is_trap(&self, kind: &BuildKind) -> bool {
        let BuildKind::Structure { id } = *kind else { return false };
        self.content.structure(id).is_some_and(|s| matches!(s.id.as_str(), "spike_bed" | "snare"))
    }

    pub(crate) fn room_for_trap(&self, who: Who, site: SiteId) -> bool {
        let more = self.able(who.id, ff_content::Ability::MoreTraps);
        let more = if more { self.number_of(who.id, "skill_traps", 0) } else { 0 };
        let traps = self.building.all().filter(|(_, b)| {
            let Shape::Block { ref kind, .. } = b.shape else { return false };
            b.team == who.team && b.site == site && self.is_trap(kind)
        });
        (traps.count() as u64) < self.number("traps_per_site", 4) + more
    }

    /// The item is used up as the work starts, whatever comes of it.
    pub(crate) fn beat_tool(&mut self, who: Who, target: EntityId, item: ItemId) -> Result<(), Refusal> {
        let placed = self.placed(target).ok_or(Refusal::NotPossibleHere {})?;
        self.within_reach(who, target)?;
        if placed.on.tool == (Tool::Wall {}) {
            self.within_grasp(who, target)?;
            // An input holds until the next one: who walks on would climb from somewhere else.
            if self.is_mounted(who.id) || !self.players.get(who.id).is_some_and(|p| p.input.still()) {
                return Err(Refusal::Busy {});
            }
            self.over_the_wall(who, target).ok_or(Refusal::Blocked {})?;
        }
        let trick = self.content.item(item).and_then(|i| trick(&i.id)).ok_or(Refusal::NotPossibleHere {})?;
        let mut bag = self.players.get(who.id).ok_or(Refusal::NoSuchThing {})?.bag.clone();
        bag.take(&vec![(item, 1)])?;
        let now = self.tick();
        let mut rules = self.hours.rules.clone();
        rules.climb = self.tune(who.id, "raid_climb_seconds", rules.climb);
        rules.beat = self.tune(who.id, "raid_beat_tool_seconds", rules.beat);
        self.hours.raids.beat(&rules, now, Beating { player: who.id, trick, on: placed.on })?;
        self.set_bag(who, bag);
        self.count(|b| &mut b.used, &[(item, 1)]);
        Ok(())
    }

    pub(crate) fn tool_beaten(&mut self, player: PlayerId, tool: EntityId) {
        match self.placed(tool).map(|p| p.on.tool) {
            Some(Tool::Portcullis {}) => self.raise(tool),
            // Turned back all the way: also what was wound up beforehand.
            Some(Tool::Clockwork {}) => drop(self.wound.remove(&tool)),
            Some(Tool::Wall {}) => {
                let who = self.players.get(player).map(|p| Who { id: player, team: p.team, pos: p.pos });
                // They may have been moved, or something stands in the way by now. Then the hook is lost all the same.
                let who = who.filter(|w| !self.is_mounted(player) && self.within_grasp(*w, tool).is_ok());
                if let Some(up) = who.and_then(|w| self.over_the_wall(w, tool)) {
                    self.players.put(player, up);
                }
            }
            _ => {}
        }
        self.tell(player, Event::ToolBeaten { tool });
    }

    /// Where somebody lands who climbs this wall with a hook from here: on top of it, or on the sill of an opening
    /// above it. The rope hangs down outside, so nothing may jut out over their head, and it is only so long. Nor may
    /// anything stand between the top of the rope and that place, such as a higher wall in front.
    fn over_the_wall(&self, who: Who, wall: EntityId) -> Option<Pos> {
        let (from, factor) = (who.pos, self.factor(who.id));
        if self.building.is_broken(wall) {
            return None;
        }
        let Shape::Block { kind: BuildKind::Structure { id }, pos, turn } = self.building.get(wall)?.shape else {
            return None;
        };
        let space = Box3::standing(pos, self.content.structure(id)?.size, turn);
        let onto = |at: i32, low: i32, high: i32| {
            let edge = self.arm(who.id, ONTO_MM).min((high - low) / 2);
            at.clamp(low + edge, high - edge)
        };
        let (x, z) = (onto(from.x, space.low.x, space.high.x), onto(from.z, space.low.z, space.high.z));
        let most = from.y.saturating_add(self.arm(who.id, self.number("raid_hook_reach_mm", 9000)) as i32);
        let heights = (space.high.y.max(from.y)..=most).step_by(self.arm(who.id, 100));
        let up = heights.into_iter().map(|y| Pos::new(x, y, z)).find(|to| self.is_free(*to, factor))?;
        let top = Pos::new(from.x, up.y, from.z);
        let rope = Box3 { high: body(top, factor).high, ..body(from, factor) };
        let across = (0..=ACROSS_STEPS).map(|n| {
            let part = |a: i32, b: i32| a + (b - a) * n / ACROSS_STEPS;
            body(Pos::new(part(top.x, up.x), up.y, part(top.z, up.z)), factor)
        });
        let mut free = true;
        for space in across.chain([rope]) {
            (&(&self.woods.cleared(&self.map), &self.skins), &self.building)
                .solids(&space, &mut |b| free &= !space.overlaps(b));
        }
        free.then_some(up)
    }

    /// Where the homing stone of a team stands: the oldest one on land of its own.
    fn homing_stone(&self, team: TeamId) -> Option<Pos> {
        let stone = self.content.find_machine("homing_stone")?;
        let own = |pos: Pos| self.owner(self.map.site_at(pos.x, pos.z)) == Some(team);
        let stones = self.building.all().filter_map(|(id, b)| match b.shape {
            Shape::Block { kind: BuildKind::Machine { id: kind }, pos, .. } if kind == stone && b.team == team => {
                own(pos).then_some((id, pos))
            }
            _ => None,
        });
        stones.min_by_key(|(id, _)| *id).map(|(_, pos)| pos)
    }

    /// The team needs a homing stone standing on land of its own, and the raider keeps still.
    pub(crate) fn use_homing_stone(&mut self, who: Who) -> Result<(), Refusal> {
        if !self.hours.raids.visitors().any(|(player, ..)| player == who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        if self.homing_stone(who.team).is_none() {
            return Err(Refusal::NoSuchThing {});
        }
        // An input holds until the next one: who walks on would take the stone's time along.
        if !self.players.get(who.id).is_some_and(|p| p.input.still()) {
            return Err(Refusal::Busy {});
        }
        let now = self.tick();
        let mut rules = self.hours.rules.clone();
        if self.able(who.id, ff_content::Ability::Homing) {
            rules.homing = rules.homing * self.number_of(who.id, "skill_homing_pct", 100).clamp(1, 100) / 100;
        }
        self.hours.raids.go_home(&rules, now, who.id)?;
        let ticks = rules.homing.min(u32::MAX.into()) as u32;
        self.tell(who.id, Event::HomingBegun { ticks });
        Ok(())
    }

    /// Runs a change to the world and tells those whose way home it broke off.
    pub(crate) fn watch_homing<T>(&mut self, change: impl FnOnce(&mut Self) -> T) -> T {
        let before: Vec<PlayerId> = self.hours.raids.homing().collect();
        let done = change(self);
        for player in before {
            let raids = &self.hours.raids;
            // Who is out of the raid arrived, fell or was sent home: that is told otherwise.
            if raids.visitors().any(|(p, ..)| p == player) && raids.homing().all(|p| p != player) {
                self.tell(player, Event::HomingBroken {});
            }
        }
        done
    }

    pub(crate) fn is_free(&self, pos: Pos, factor: i32) -> bool {
        let mut free = true;
        (&(&self.woods.cleared(&self.map), &self.skins), &self.building)
            .solids(&body(pos, factor), &mut |_| free = false);
        free
    }

    /// Puts somebody who came home by stone beside it: the first side that is free.
    pub(crate) fn arrive_at_stone(&mut self, player: PlayerId) {
        let Some(team) = self.players.get(player).map(|p| p.team) else { return };
        if let Some(stone) = self.homing_stone(team) {
            let off = self.arm(player, BESIDE_MM);
            let beside = [(0, off), (off, 0), (0, -off), (-off, 0)].map(|(x, z)| {
                let (x, z) = (stone.x + x, stone.z + z);
                Pos::new(x, stone.y.max(self.map.floor(Pos::new(x, stone.y, z))), z)
            });
            let free = beside.into_iter().find(|pos| self.is_free(*pos, self.factor(player)));
            self.players.put(player, free.unwrap_or(beside[0]));
            self.stand_free(player);
        }
        self.tell(player, Event::CameHome {});
    }

    /// Whether this is a portcullis that is down now.
    pub(crate) fn is_dropped(&self, gate: EntityId, tick: u64) -> bool {
        let site_of = |id| self.building.get(id).map_or(SiteId::default(), |b| b.site);
        self.placed(gate).is_some_and(|p| self.hours.raids.is_shut(tick, p.on, &site_of))
    }

    /// Once every tick: a portcullis falls when a key part is pulled at its site, as soon as
    /// nobody stands under it, and rises when its time is over.
    pub(crate) fn work_gates(&mut self) {
        let now = self.tick();
        if !self.hours.raids.any_shut(now) {
            return;
        }
        let raided: BTreeSet<TeamId> = self.hours.raiders.matches.values().map(|m| m.raided).collect();
        let is_gate = |p: &Placed| p.on.tool == Tool::Portcullis {};
        let gates: Vec<(EntityId, TeamId)> =
            raided.iter().flat_map(|t| self.tools_of(*t).filter(is_gate).map(|p| (p.on.id, p.on.owner))).collect();
        for (gate, team) in gates {
            if self.is_dropped(gate, now) {
                let bodies = self.in_the_way(team);
                if self.building.may_set_door(gate, true, &bodies) == Ok(true) {
                    self.move_gate(gate, true);
                }
            } else if now > 0 && self.is_dropped(gate, now - 1) {
                self.raise(gate);
            }
        }
    }

    /// The key part is back in its machine, so the gates of that site rise at once.
    pub(crate) fn raise_gates(&mut self, team: TeamId, site: SiteId) {
        let here = |p: &Placed| p.on.tool == Tool::Portcullis {} && p.on.site == site;
        let gates: Vec<EntityId> = self.tools_of(team).filter(here).map(|p| p.on.id).collect();
        for gate in gates {
            self.raise(gate);
        }
    }

    fn raise(&mut self, gate: EntityId) {
        if self.building.may_set_door(gate, false, &[]) == Ok(true) {
            self.move_gate(gate, false);
        }
    }

    /// Nobody's hand moves it.
    fn move_gate(&mut self, gate: EntityId, shut: bool) {
        self.building.set_door(gate, shut);
        let Some(Shape::Block { pos, .. }) = self.building.get(gate).map(|b| &b.shape) else { return };
        let event = Event::DoorMoved { entity: gate, shut, by: PlayerId(0) };
        self.events.push((Audience::Place { pos: *pos }, event));
    }
}
