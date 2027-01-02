//! Clockwork spiders. A player sets one down, and as long as they steer it their own body stands where it is. Being
//! where it is, they are told what somebody who stands there would be told, and nothing else: it is no more than a pair
//! of eyes, and has no hands. So whatever is told to the own team alone, such as a cellar or which key part is hollow,
//! stays as hidden from it as from any visitor.
//!
//! It moves by `ff_players::crawl`: no solid lets it through, but it climbs, and gets through any gap as big as itself.
//! So a shut and roofed room keeps it out. A trap, a clockwork guard or fed dogs of another team catch it also while
//! nobody of that team is there, a hand catches it, and a door shut on it does.
//!
//! One that lies there belongs to whoever gets to it: its own team has it back, another team takes it apart and learns
//! how something is made that its owners can make.

use crate::commands::{Who, HAND_REACH_MM};
use crate::guards::flat;
use crate::watch::WATCH_POST;
use crate::World;
use ff_api::{Audience, Box3, Event, Ground, PlayerId, Refusal, Solids, SpiderEnd, Stack, TeamId, SPIDERS};
use ff_base::{wire_struct, Pos, Rng, STEPS_PER_SECOND};
use ff_building::{Kind, Shape};
use ff_content::{Amounts, ItemId, UnlockId};
use ff_players::{crawl, spider as space, Input, Motion};
use std::collections::BTreeMap;

pub(crate) const SPIDER: &str = "clockwork_spider";
/// Half the height of its body.
pub(crate) const MIDDLE_UP_MM: i32 = 200;
const PLAN: &str = "plan_clockwork_spider";
/// Of one player lie at most so many. The one that has lain longest goes.
const MOST_OF_ONE: usize = 3;
/// Deeper water than this stops the works.
const WET_MM: i32 = 300;
/// What feels it looks so often, in steps.
const FEEL: u64 = STEPS_PER_SECOND / 4;
/// The middle of it above its feet.
const MIDDLE_MM: i32 = 200;

wire_struct! {
    pub struct Spider {
        /// Who set it down. Nobody else steers it.
        pub owner: PlayerId,
        pub team: TeamId,
        pub pos: Pos,
        pub motion: Motion,
        pub turn: u16,
        pub right: i8,
        pub forward: i8,
        pub crouch: bool,
        pub steered: bool,
        /// So many steps its spring lasts. 0: it lies there.
        pub left: u32,
        /// The last step in which it was steered.
        pub since: u64,
    }
}

wire_struct! {
    #[derive(Default)]
    pub struct Spiders {
        /// How many there have been. The number of one is never used again.
        pub count: u32,
        pub all: BTreeMap<u32, Spider>,
    }
}

impl Spiders {
    pub(crate) fn is_empty(&self) -> bool {
        self.count == 0
    }

    fn of(&self, player: PlayerId) -> impl Iterator<Item = (u32, &Spider)> {
        self.all.iter().filter(move |(_, s)| s.owner == player).map(|(n, s)| (*n, s))
    }
}

impl Spider {
    pub fn lies(&self) -> bool {
        self.left == 0
    }

    fn input(&self) -> Input {
        Input { right: self.right, forward: self.forward, turn: self.turn, crouch: self.crouch, ..Input::default() }
    }

    fn stand(&mut self) {
        (self.right, self.forward, self.crouch, self.steered) = (0, 0, false, false);
    }
}

/// The number by which a spider is told of among the bodies.
fn told_as(number: u32) -> PlayerId {
    PlayerId(SPIDERS + number % SPIDERS_FIT)
}

/// From there on the guards of an expedition are numbered.
const SPIDERS_FIT: u32 = crate::guards::GUARDS - SPIDERS;

impl World {
    /// All that are out, each with the number by which it is told of.
    pub fn spiders(&self) -> impl Iterator<Item = (PlayerId, &Spider)> {
        self.spiders.all.iter().map(|(n, s)| (told_as(*n), s))
    }

    /// The spider this player steers now.
    pub fn steers(&self, player: PlayerId) -> Option<&Spider> {
        self.spiders.of(player).map(|(_, s)| s).find(|s| s.steered)
    }

    /// The one of this player that runs or waits for them.
    pub fn own_spider(&self, player: PlayerId) -> Option<(PlayerId, &Spider)> {
        self.spiders.of(player).find(|(_, s)| !s.lies()).map(|(n, s)| (told_as(n), s))
    }

    /// Where this player sees the world from.
    pub fn eyes_of(&self, player: PlayerId) -> Option<Pos> {
        self.steers(player).map(|s| s.pos).or_else(|| self.players.get(player).map(|p| p.pos))
    }

    pub(crate) fn steer_spider(&mut self, who: Who, on: bool) -> Result<(), Refusal> {
        if !on {
            let Some(s) = self.spiders.all.values_mut().find(|s| s.owner == who.id && s.steered) else {
                return Err(Refusal::NotPossibleHere {});
            };
            s.stand();
            return Ok(());
        }
        let input = self.players.get(who.id).map(|p| p.input).ok_or(Refusal::NotInGame {})?;
        // Two hands and a quiet place: not from the saddle, on the run, in the water or with a key part in the arms.
        let busy = self.is_mounted(who.id) || self.hours.raids.carries(who.id).is_some() || !input.still();
        if busy || ff_players::swims(who.pos, self.factor(who.id), &*self.map) {
            return Err(Refusal::Busy {});
        }
        let range = self.number("spider_range_mm", 250_000);
        let own = self.spiders.all.iter_mut().find(|(_, s)| s.owner == who.id && !s.lies());
        if let Some((_, s)) = own.filter(|(_, s)| flat(who.pos, s.pos) <= range) {
            s.steered = true;
        } else {
            let item = self.content.find_item(SPIDER).ok_or(Refusal::NoSuchThing {})?;
            let bag = self.bag_with(who, |bag| bag.take(&vec![(item, 1)]))?;
            // Whoever leaves the last one behind too far off to steer it gives it up.
            self.spiders.all.values_mut().filter(|s| s.owner == who.id).for_each(|s| s.left = 0);
            self.set_bag(who, bag);
            self.count(|b| &mut b.spent, &[(item, 1)]);
            let spring = self.number("spider_spring_seconds", 240).saturating_mul(STEPS_PER_SECOND);
            let new = Spider {
                owner: who.id,
                team: who.team,
                pos: who.pos,
                motion: Motion::default(),
                turn: input.turn,
                right: 0,
                forward: 0,
                crouch: false,
                steered: true,
                left: u32::try_from(spring).unwrap_or(u32::MAX).max(1),
                since: self.step,
            };
            self.spiders.count = self.spiders.count.wrapping_add(1).max(1);
            self.spiders.all.insert(self.spiders.count, new);
            while self.spiders.of(who.id).count() > MOST_OF_ONE {
                let Some((_, oldest)) = self.spiders.of(who.id).map(|(n, s)| (s.since, n)).min() else { break };
                self.spiders.all.remove(&oldest);
            }
        }
        // Nobody pulls at a key part while they look through another eye.
        self.hours.raids.stop_pulling(who.id);
        // The body only turns its head from now on.
        self.players.set_input(who.id, Input { turn: input.turn, ..Input::default() })
    }

    /// What somebody who steers one holds down.
    pub(crate) fn spider_goes(&mut self, player: PlayerId, input: Input) {
        if let Some(s) = self.spiders.all.values_mut().find(|s| s.owner == player && s.steered) {
            (s.right, s.forward, s.turn, s.crouch) = (input.right, input.forward, input.turn, input.crouch);
        }
    }

    /// Who steers is gone: it waits where it is.
    pub(crate) fn let_spider_go(&mut self, player: PlayerId) {
        self.spiders.all.values_mut().filter(|s| s.owner == player).for_each(Spider::stand);
    }

    /// Every step, after everybody has moved.
    pub(crate) fn spiders_step(&mut self) {
        if self.spiders.all.is_empty() {
            return;
        }
        let lies = self.number("spider_lies_hours", 72).saturating_mul(3600 * STEPS_PER_SECOND);
        let step = self.step;
        self.spiders.all.retain(|_, s| s.steered || step < s.since.saturating_add(lies));
        let running: Vec<u32> = self.spiders.all.iter().filter(|(_, s)| !s.lies()).map(|(n, _)| *n).collect();
        for number in running {
            self.spider_step(number);
        }
    }

    fn spider_step(&mut self, number: u32) {
        let Some(mut s) = self.spiders.all.get(&number).cloned() else { return };
        let solids = (&(&self.woods.cleared(&self.map), &self.skins.from(s.pos)), &self.building);
        // Checked before it moves: what shuts on somebody else lifts them on top, and that would be a way through.
        let mut free = true;
        solids.solids(&space(s.pos), &mut |_| free = false);
        if !free {
            return self.stop_spider(number, SpiderEnd::Crushed {}, self.builder_there(&space(s.pos)));
        }
        let pace = self.number("spider_pace_pct", 75).min(400) as u32;
        let input = s.input();
        crawl(&mut s.pos, &mut s.motion, &input, pace, &*self.map, &solids);
        if s.steered {
            (s.left, s.since) = (s.left - 1, self.step);
        }
        let (pos, team, spent, low) = (s.pos, s.team, s.lies(), s.crouch);
        let owner = s.steered.then_some(s.owner);
        self.spiders.all.insert(number, s);
        if self.map.water(pos.x, pos.z).is_some_and(|water| pos.y < water.saturating_sub(WET_MM)) {
            return self.stop_spider(number, SpiderEnd::Drowned {}, None);
        }
        if let Some(catcher) = self.felt_by(pos, team, number, low) {
            return self.stop_spider(number, SpiderEnd::Trapped {}, Some(catcher));
        }
        if spent {
            return self.stop_spider(number, SpiderEnd::Spent {}, None);
        }
        let Some(owner) = owner else { return };
        // The blow is of this very step, or of the one before.
        let struck = self.fights.hurt(owner).is_some_and(|h| h.since.saturating_add(1) >= self.step);
        if struck || self.fights.has_fallen(owner) {
            self.lose_spider(number, SpiderEnd::Hurt {});
        } else if self.players.get(owner).is_none_or(|p| flat(p.pos, pos) > self.number("spider_range_mm", 250_000)) {
            self.lose_spider(number, SpiderEnd::Far {});
        }
    }

    /// The team whose trap it treads on, or whose clockwork guard or fed dogs feel it.
    fn felt_by(&self, pos: Pos, team: TeamId, number: u32, low: bool) -> Option<TeamId> {
        let foreign = |id| self.building.get(id).map(|b| b.team).filter(|t| *t != team);
        if let Some(owner) = self.trap_under(pos).and_then(|(trap, _)| foreign(trap)) {
            return Some(owner);
        }
        if !(self.step + u64::from(number)).is_multiple_of(FEEL) {
            return None;
        }
        // Creeping, it ticks so softly that it gets twice as near.
        let far = self.number("spider_felt_mm", 4500) / if low { 2 } else { 1 };
        let middle = pos.plus(Pos::new(0, MIDDLE_MM, 0));
        let kinds = [WATCH_POST, "kennel"].iter().filter_map(|id| self.content.find_machine(id)).map(Kind::Machine);
        let near = self.standing(kinds).filter(|(id, b)| {
            let Shape::Block { pos: at, .. } = b.shape else { return false };
            let post = matches!(b.shape, Shape::Block { ref kind, .. } if self.is_watch_post(kind));
            let awake = || self.kennel(*id).is_some() || post && self.hours.raids.works(self.tick(), *id);
            let eyes = at.plus(Pos::new(0, 1000, 0));
            b.team != team && at.within(pos, far) && awake() && !self.building.wall_between(eyes, middle, *id)
        });
        near.map(|(_, b)| b.team).next()
    }

    /// Whose the thing is that fills this place.
    fn builder_there(&self, space: &Box3) -> Option<TeamId> {
        self.building.blocks_near(space).filter_map(|id| self.building.get(id)).map(|b| b.team).next()
    }

    /// It is steered no longer, but its spring still holds.
    fn lose_spider(&mut self, number: u32, why: SpiderEnd) {
        let Some(s) = self.spiders.all.get_mut(&number) else { return };
        let (owner, team, pos) = (s.owner, s.team, s.pos);
        s.stand();
        self.tell(owner, Event::SpiderStopped { spider: told_as(number), team, pos, why });
    }

    /// It lies there from now on.
    fn stop_spider(&mut self, number: u32, why: SpiderEnd, catcher: Option<TeamId>) {
        let Some(s) = self.spiders.all.get_mut(&number) else { return };
        (s.left, s.since, s.motion) = (0, self.step, Motion::default());
        let team = s.team;
        self.lose_spider(number, why);
        let Some(pos) = self.spiders.all.get(&number).map(|s| s.pos) else { return };
        if let Some(catcher) = catcher.filter(|t| *t != team) {
            let event = Event::SpiderStopped { spider: told_as(number), team, pos, why };
            self.events.push((Audience::Team { team: catcher }, event));
        }
    }

    pub(crate) fn take_spider(&mut self, who: Who, spider: PlayerId) -> Result<(), Refusal> {
        let found = self.spiders.all.iter().find(|(n, _)| told_as(**n) == spider);
        let (number, s) = found.map(|(n, s)| (*n, s.clone())).ok_or(Refusal::NoSuchThing {})?;
        if !who.pos.within(s.pos, self.arm(who.id, HAND_REACH_MM)) {
            return Err(Refusal::TooFar {});
        }
        // At the spider itself: a point higher up would reach through the floor it clings under.
        let at = s.pos.plus(Pos::new(0, MIDDLE_UP_MM, 0));
        self.not_behind_a_wall(who, &[at], ff_api::EntityId::default())?;
        if s.team == who.team {
            if s.steered {
                return Err(Refusal::Busy {});
            }
            let item = self.content.find_item(SPIDER).ok_or(Refusal::NoSuchThing {})?;
            let whole = Stack { item, amount: 1 };
            let bag = self.bag_with(who, |bag| bag.add(&self.content, &[whole]))?;
            self.set_bag(who, bag);
            self.count(|b| &mut b.refunded, &[(item, 1)]);
            self.spiders.all.remove(&number);
            self.got(who, &[whole]);
            return Ok(());
        }
        if !s.lies() {
            self.stop_spider(number, SpiderEnd::Caught { by: who.id }, Some(who.team));
            return Ok(());
        }
        let parts = self.parts_of_spider();
        let stacks: Vec<Stack> = crate::stacks(&parts).collect();
        let bag = self.bag_with(who, |bag| bag.add(&self.content, &stacks))?;
        self.set_bag(who, bag);
        self.count(|b| &mut b.refunded, &parts);
        self.spiders.all.remove(&number);
        self.got(who, &stacks);
        let learned = self.learn_from_spider(number, who.team, s.team);
        for team in [who.team, s.team] {
            self.tell_team(team, Event::SpiderApart { by: who.id, team: s.team, learned });
        }
        Ok(())
    }

    /// Half of what goes into one, and of each at least one piece.
    fn parts_of_spider(&self) -> Amounts {
        let item = self.content.find_item(SPIDER);
        let recipe = self.content.recipes.iter().find(|r| r.outputs.iter().any(|(i, _)| Some(*i) == item));
        let inputs = recipe.map(|r| &r.inputs[..]).unwrap_or_default();
        inputs.iter().map(|(i, n): &(ItemId, u32)| (*i, n.div_ceil(2))).collect()
    }

    /// The plan of the spider itself, if they can't make one. Else one that is only found, whose things its owners can
    /// make and they can't, and that they could use now.
    fn learn_from_spider(&mut self, number: u32, team: TeamId, owners: TeamId) -> Option<UnlockId> {
        let content = std::sync::Arc::clone(&self.content);
        let (ours, theirs) = (self.progress.team(team)?, self.progress.team(owners)?);
        let gives = |t: &ff_progress::TeamProgress, unlock: UnlockId| {
            content.unlock(unlock).is_some_and(|u| {
                u.recipes.iter().all(|r| t.may_make(*r))
                    && u.machines.iter().all(|m| t.may_build_machine(*m))
                    && u.transports.iter().all(|l| t.may_build_transport(*l))
                    && u.structures.iter().all(|s| t.may_build_structure(*s))
            })
        };
        let own = content.find_unlock(PLAN);
        let new = self.progress.could_find(&content, team).filter(|u| !gives(ours, *u));
        let new: Vec<UnlockId> = new.filter(|u| Some(*u) == own || gives(theirs, *u)).collect();
        let unlock = own.filter(|u| new.contains(u)).or_else(|| {
            let mut rng = Rng::new(self.seed, &format!("spider {number}"));
            (!new.is_empty()).then(|| new[rng.below(new.len() as u64) as usize])
        })?;
        self.progress.find(&content, team, unlock).ok()?;
        self.tell_team(team, Event::Unlocked { unlock });
        Some(unlock)
    }

    /// After loading.
    pub(crate) fn spiders_fit(&self) -> bool {
        let good = |(n, s): (&u32, &Spider)| {
            let owner = self.players.get(s.owner);
            *n <= self.spiders.count
                && owner.is_some_and(|p| p.team == s.team && (p.here || !s.steered))
                && self.map.inside(s.pos.x, s.pos.z)
                && s.motion.possible(1)
                && s.since <= self.step
                && !(s.steered && s.lies())
        };
        let once = |s: &Spider| self.spiders.of(s.owner).filter(|(_, s)| !s.lies()).count() <= 1;
        self.spiders.all.iter().all(good) && self.spiders.all.values().all(once)
    }
}
