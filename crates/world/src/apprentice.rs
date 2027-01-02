//! The clockwork apprentice. A player winds it up, shows it a round of work once, from its stand and back to it, and
//! from then on it walks the same way and does the same: takes, puts, gathers and makes by hand, slower than a player
//! and as long as its spring lasts. It carries goods in an apron of its own, takes only what its team owns, and waits
//! where something is missing, so nothing is lost and nothing comes from nowhere.
//!
//! Numbers: `apprentice_*` in the balance data.

use crate::commands::{Who, HAND_REACH_MM};
use crate::signs::Keeper;
use crate::World;
use ff_api::{
    ApprenticeDoes, ApprenticeSign, BuildKind, EntityId, Event, PlayerId, Refusal, SiteChange, Solids as _, Stack,
    TeamId, APPRENTICE_STAND,
};
use ff_base::{wire_enum, wire_struct, Pos, TICKS_PER_SECOND};
use ff_building::{Kind, Shape};
use ff_content::{ItemId, RecipeId};
use ff_players::body;
use std::collections::BTreeMap;
use std::sync::Arc;

/// No round has more legs than this.
pub(crate) const MOST_LEGS: usize = 240;
/// A leg on the way is at most this long, and the way bends when it leaves the straight line by this much.
const LONGEST_LEG_MM: u64 = 6000;
const BEND_MM: u64 = 250;
/// It looks again after so long whether it can go on.
const LOOKS_AGAIN: u32 = TICKS_PER_SECOND as u32;

wire_enum! {
    /// What it does where a leg ends.
    #[derive(Copy)]
    pub enum Chore {
        1 Walk {},
        2 Take { entity: EntityId, item: ItemId, amount: u32 },
        3 Put { entity: EntityId, item: ItemId, amount: u32 },
        /// From an ore patch or a grove, or from the tree with this foot.
        4 Gather { item: ItemId, amount: u32, tree: Option<Pos> },
        5 Craft { recipe: RecipeId, times: u32 },
    }
}

wire_enum! {
    /// How far it is with the leg it is on.
    #[derive(Copy)]
    pub enum Phase {
        1 Going {},
        2 Working {},
        /// Its chore is done, and it wants to go on.
        3 Done {},
    }
}

wire_struct! {
    #[derive(Copy)]
    pub struct Leg {
        pub to: Pos,
        pub chore: Chore,
    }
}

wire_struct! {
    /// What it is being shown.
    pub struct Showing {
        pub by: PlayerId,
        pub legs: Vec<Leg>,
    }
}

wire_struct! {
    pub struct Apprentice {
        /// What it has learned, and who showed it.
        pub legs: Vec<Leg>,
        pub by: Option<PlayerId>,
        pub showing: Option<Showing>,
        /// The leg it is on, and the ticks left of what it does now.
        pub at: u16,
        pub phase: Phase,
        pub left: u32,
        /// What keeps it from going on.
        pub waits: Option<ApprenticeDoes>,
        /// Never 0 of something, in the order of the items.
        pub apron: BTreeMap<ItemId, u32>,
        /// Ticks for which the spring still lasts.
        pub wound: u32,
    }
}

impl Apprentice {
    fn new() -> Self {
        Self {
            legs: vec![],
            by: None,
            showing: None,
            at: 0,
            // It begins at the stand, where the first leg ends.
            phase: Phase::Going {},
            left: 0,
            waits: None,
            apron: BTreeMap::new(),
            wound: 0,
        }
    }
}

pub(crate) type Apprentices = BTreeMap<EntityId, Apprentice>;

/// An apprentice as the players near it see it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ApprenticeView {
    pub stand: EntityId,
    pub team: TeamId,
    /// It goes from one place to the other between these two ticks. When they are equal it stands at `to` and faces
    /// `from`.
    pub from: Pos,
    pub to: Pos,
    pub since: u64,
    pub until: u64,
    pub does: ApprenticeDoes,
    /// What it holds.
    pub holds: Option<ItemId>,
    pub legs: u16,
    /// Minutes for which the spring still lasts, begun ones count.
    pub minutes: u16,
}

impl World {
    pub(crate) fn is_apprentice_stand(&self, kind: &BuildKind) -> bool {
        matches!(kind, BuildKind::Structure { id }
            if self.content.structure(*id).is_some_and(|s| s.id == APPRENTICE_STAND))
    }

    /// The stands of all apprentices, each with its team and where it stands.
    fn stands(&self) -> Vec<(EntityId, TeamId, Pos)> {
        let kind = self.structure_of(APPRENTICE_STAND).map(Kind::Structure);
        let at = |(id, b): (EntityId, &ff_building::Built)| match b.shape {
            Shape::Block { pos, .. } => Some((id, b.team, pos)),
            _ => None,
        };
        self.standing(kind.into_iter()).filter_map(at).collect()
    }

    /// Whether this team may put up one more. `but`: the outline that this one was.
    pub(crate) fn room_for_apprentice(&self, team: TeamId, kind: &BuildKind, but: Option<EntityId>) -> bool {
        if !self.is_apprentice_stand(kind) {
            return true;
        }
        let standing = self.stands().iter().filter(|(_, t, _)| *t == team).count();
        let planned = self
            .outlines
            .iter()
            .filter(|(id, o)| Some(**id) != but && o.team == team && self.is_apprentice_stand(&o.kind))
            .count();
        ((standing + planned) as u64) < self.number("apprentice_most", 4)
    }

    /// The stand, which is the player's own and in reach.
    fn own_stand(&self, who: Who, stand: EntityId) -> Result<Pos, Refusal> {
        self.own(who, stand, HAND_REACH_MM)?;
        match self.building.get(stand).map(|b| &b.shape) {
            Some(Shape::Block { kind, pos, .. }) if self.is_apprentice_stand(kind) => Ok(*pos),
            _ => Err(Refusal::NotPossibleHere {}),
        }
    }

    /// See `PlayerCommand::Teach`.
    pub(crate) fn teach(&mut self, who: Who, stand: EntityId, on: bool) -> Result<(), Refusal> {
        self.own_stand(who, stand)?;
        if self.building.is_broken(stand) {
            return Err(Refusal::NotPossibleHere {});
        }
        let known = self.apprentices.get(&stand);
        if !on {
            let showing = known.and_then(|a| a.showing.as_ref()).ok_or(Refusal::Invalid {})?;
            if showing.by != who.id {
                return Err(Refusal::Busy {});
            }
            let mut legs = showing.legs.clone();
            if legs.iter().all(|l| l.chore == Chore::Walk {}) {
                return Err(Refusal::Invalid {});
            }
            walked(&mut legs, who.pos);
            let Some(a) = self.apprentices.get_mut(&stand) else { return Ok(()) };
            let count = legs.len() as u16;
            *a = Apprentice { legs, by: Some(who.id), wound: a.wound, ..Apprentice::new() };
            self.tell_team(who.team, Event::Apprentice { stand, sign: ApprenticeSign::Learned { legs: count } });
            return Ok(());
        }
        let shows_already = |a: &Apprentice| a.showing.as_ref().is_some_and(|s| s.by == who.id);
        if known.is_some_and(|a| a.showing.is_some()) || self.apprentices.values().any(shows_already) {
            return Err(Refusal::Busy {});
        }
        // What it still carries goes to its teacher.
        let apron: Vec<Stack> = known.map_or(vec![], |a| in_stacks(&a.apron));
        if !apron.is_empty() {
            let bag = self.bag_with(who, |bag| bag.add(&self.content, &apron))?;
            self.set_bag(who, bag);
            self.got(who, &apron);
        }
        let a = self.apprentices.entry(stand).or_insert_with(Apprentice::new);
        a.apron.clear();
        a.showing = Some(Showing { by: who.id, legs: vec![Leg { to: who.pos, chore: Chore::Walk {} }] });
        Ok(())
    }

    /// See `PlayerCommand::Wind`.
    pub(crate) fn wind(&mut self, who: Who, stand: EntityId, spring: bool) -> Result<(), Refusal> {
        self.own_stand(who, stand)?;
        let minutes = |n: u64| u32::try_from(n * 60 * TICKS_PER_SECOND).unwrap_or(u32::MAX);
        let by_hand = minutes(self.number("apprentice_hand_minutes", 5));
        let by_spring = minutes(self.number("apprentice_spring_minutes", 60));
        let wound = self.apprentices.get(&stand).map_or(0, |a| a.wound);
        let wound = if spring {
            if wound > by_spring {
                return Err(Refusal::NoRoom {});
            }
            let part = self.content.find_item("speed_spring").ok_or(Refusal::NoSuchThing {})?;
            let cost = vec![(part, 1)];
            let bag = self.bag_with(who, |bag| bag.take(&cost))?;
            self.set_bag(who, bag);
            self.count(|b| &mut b.spent, &cost);
            wound + by_spring
        } else {
            // Not for a few seconds more.
            if wound + 10 * TICKS_PER_SECOND as u32 > by_hand {
                return Err(Refusal::NoRoom {});
            }
            by_hand
        };
        self.apprentices.entry(stand).or_insert_with(Apprentice::new).wound = wound;
        Ok(())
    }

    /// A player has made this by hand. What only their own skill lets them make, or makes without its bench, is
    /// nothing for an apprentice.
    pub(crate) fn shows_making(&mut self, player: PlayerId, recipe: RecipeId) {
        let Some(who) = self.players.get(player).map(|p| Who { id: player, team: p.team, pos: p.pos }) else { return };
        if self.content.recipe(recipe).is_some_and(|r| r.by_hand) && self.at_its_bench(&who, recipe).is_ok() {
            self.shows(player, Chore::Craft { recipe, times: 1 });
        }
    }

    /// A player has done this with their hands. Whoever shows an apprentice its round shows it this too.
    pub(crate) fn shows(&mut self, player: PlayerId, chore: Chore) {
        let Some(pos) = self.players.get(player).map(|p| p.pos) else { return };
        // No chore is more than its apron holds.
        let holds = |item: ItemId| {
            let stack = self.content.item(item).map_or(1, |i| i.stack.max(1));
            stack.saturating_mul(self.number("apprentice_apron_stacks", 6) as u32)
        };
        let most = match chore {
            Chore::Take { item, .. } | Chore::Put { item, .. } | Chore::Gather { item, .. } => holds(item),
            Chore::Walk {} | Chore::Craft { .. } => u32::MAX,
        };
        let chore = match chore {
            Chore::Take { entity, item, amount } => Chore::Take { entity, item, amount: amount.min(most) },
            Chore::Put { entity, item, amount } => Chore::Put { entity, item, amount: amount.min(most) },
            other => other,
        };
        let Some(legs) = self.shown_by(player) else { return };
        // The same again at the same place is one chore.
        if let Some(last) = legs.last_mut().filter(|l| l.to == pos) {
            match (&mut last.chore, chore) {
                (Chore::Gather { item, amount, tree }, Chore::Gather { item: i, amount: n, tree: t })
                    if (*item, *tree) == (i, t) =>
                {
                    *amount = amount.saturating_add(n).min(most);
                    return;
                }
                (Chore::Craft { recipe, times }, Chore::Craft { recipe: r, times: n }) if *recipe == r => {
                    *times = times.saturating_add(n);
                    return;
                }
                _ => {}
            }
        }
        if legs.len() < MOST_LEGS {
            legs.push(Leg { to: pos, chore });
        }
    }

    fn shown_by(&mut self, player: PlayerId) -> Option<&mut Vec<Leg>> {
        let showing = self.apprentices.values_mut().filter_map(|a| a.showing.as_mut()).find(|s| s.by == player);
        showing.map(|s| &mut s.legs)
    }

    /// Before the factories, once a tick.
    pub(crate) fn tick_apprentices(&mut self) {
        if self.apprentices.is_empty() {
            return;
        }
        for (stand, team, home) in self.stands() {
            if let Some(mut a) = self.apprentices.remove(&stand) {
                self.watch_teacher(stand, team, home, &mut a);
                if a.showing.is_none() {
                    self.work_on(stand, team, &mut a);
                }
                self.apprentices.insert(stand, a);
            }
        }
    }

    /// It remembers the way its teacher goes, and gives up when they go too far, fall or leave.
    fn watch_teacher(&mut self, stand: EntityId, team: TeamId, home: Pos, a: &mut Apprentice) {
        let far = self.number("apprentice_metres", 120) * 1000;
        let Some(showing) = &mut a.showing else { return };
        let teacher = self.players.get(showing.by).filter(|p| p.here && p.team == team && p.pos.within(home, far));
        let pos = teacher.filter(|_| !self.fights.has_fallen(showing.by)).map(|p| p.pos);
        match pos {
            Some(pos) if showing.legs.len() < MOST_LEGS => walked(&mut showing.legs, pos),
            _ => {
                a.showing = None;
                self.tell_team(team, Event::Apprentice { stand, sign: ApprenticeSign::LostSight {} });
            }
        }
    }

    fn work_on(&mut self, stand: EntityId, team: TeamId, a: &mut Apprentice) {
        if a.legs.is_empty() || a.wound == 0 {
            return;
        }
        let Some(site) = self.building.get(stand).map(|b| b.site) else { return };
        // While it waits its spring rests.
        if a.waits.is_none() {
            a.wound -= 1;
            if a.wound == 0 {
                self.tell_team(team, Event::Apprentice { stand, sign: ApprenticeSign::RunDown {} });
            }
        }
        a.left = a.left.saturating_sub(1);
        if a.left > 0 {
            return;
        }
        if self.building.is_broken(stand) || self.may_change_walls(team, site).is_err() {
            (a.waits, a.left) = (Some(ApprenticeDoes::Hides {}), LOOKS_AGAIN);
            return;
        }
        // It goes round a bend without stopping: every walk takes a tick at least, so this ends.
        while a.left == 0 {
            self.next_step(stand, team, a);
        }
    }

    fn next_step(&mut self, stand: EntityId, team: TeamId, a: &mut Apprentice) {
        let Some(leg) = a.legs.get(usize::from(a.at)).copied() else {
            a.left = LOOKS_AGAIN;
            return;
        };
        let next = (usize::from(a.at) + 1) % a.legs.len();
        let to = a.legs[next].to;
        let went = match a.phase {
            Phase::Going {} => {
                (a.phase, a.left) = (Phase::Working {}, self.lasts(&leg.chore));
                Ok(())
            }
            Phase::Working {} => self.do_chore(stand, team, a, &leg).map(|()| a.phase = Phase::Done {}),
            Phase::Done {} if self.shut_off(to) => Err(ApprenticeDoes::Blocked {}),
            Phase::Done {} => {
                (a.at, a.phase, a.left) = (next as u16, Phase::Going {}, self.walks(leg.to, to));
                Ok(())
            }
        };
        a.waits = went.err();
        if a.waits.is_some() {
            a.left = LOOKS_AGAIN;
        }
    }

    /// The ticks it takes to walk so far.
    fn walks(&self, from: Pos, to: Pos) -> u32 {
        let speed = self.number("apprentice_walk_mm_s", 1800).max(1);
        u32::try_from((from.distance(to) * TICKS_PER_SECOND).div_ceil(speed)).unwrap_or(u32::MAX).max(1)
    }

    /// The ticks a chore takes.
    fn lasts(&self, chore: &Chore) -> u32 {
        let ticks = match *chore {
            Chore::Walk {} => 0,
            Chore::Take { .. } | Chore::Put { .. } => TICKS_PER_SECOND,
            Chore::Gather { amount, .. } => {
                u64::from(amount) * self.number("apprentice_piece_seconds", 3) * TICKS_PER_SECOND
            }
            Chore::Craft { recipe, times } => {
                let one = self.content.recipe(recipe).map_or(0, |r| u64::from(r.ticks));
                one * u64::from(times) * 100 / self.number("apprentice_craft_pct", 50).max(1)
            }
        };
        u32::try_from(ticks).unwrap_or(u32::MAX)
    }

    /// Whether something stands now where its teacher stood. A step up is no hindrance.
    fn shut_off(&self, at: Pos) -> bool {
        let mut shut = false;
        let mut space = body(at, self.scale());
        space.low.y += 600 * self.scale();
        self.building.solids(&space, &mut |_| shut = true);
        shut
    }

    fn do_chore(&mut self, stand: EntityId, team: TeamId, a: &mut Apprentice, leg: &Leg) -> Result<(), ApprenticeDoes> {
        // Nobody: only the team and the place count.
        let who = Who { id: PlayerId(0), team, pos: leg.to };
        let content = Arc::clone(&self.content);
        // The signs on stolen goods go along: its stand keeps those of the apron.
        let apron = Keeper::Thing { entity: stand };
        match leg.chore {
            Chore::Walk {} => {}
            Chore::Take { entity, item, amount } => {
                let site = self.own(who, entity, HAND_REACH_MM).map_err(|_| ApprenticeDoes::Gone {})?;
                // Nothing goes out of the reach of raiders once they are signed up.
                if self.raids().parts_locked(team) {
                    return Err(ApprenticeDoes::Hides {});
                }
                let inside = self.factory.contents(&content, entity);
                let there: u32 = inside.iter().filter(|s| s.item == item).map(|s| s.amount).sum();
                // A belt never holds all of it at once.
                let line = matches!(self.building.get(entity).map(|b| &b.shape), Some(Shape::Line { .. }));
                let amount = if line { amount.min(there) } else { amount };
                if amount == 0 || there < amount {
                    return Err(ApprenticeDoes::Lacks { item });
                }
                self.room_in_apron(a, &[(item, amount)])?;
                let change = SiteChange::Take { entity, item, amount };
                self.factory.check(&content, site, &change).map_err(|_| ApprenticeDoes::Lacks { item })?;
                self.signs_go(Keeper::Thing { entity }, Some(apron), (item, amount.into(), there.into()), None);
                self.change(site, change);
                *a.apron.entry(item).or_default() += amount;
            }
            Chore::Put { entity, item, amount } => {
                let had = a.apron.get(&item).copied().unwrap_or(0);
                let amount = amount.min(had);
                if amount == 0 {
                    return Ok(()); // it had none to bring this time
                }
                let site = self.own(who, entity, HAND_REACH_MM).map_err(|_| ApprenticeDoes::Gone {})?;
                let change = SiteChange::Put { entity, item, amount };
                self.factory.check(&content, site, &change).map_err(|_| ApprenticeDoes::NoRoom { item })?;
                let line = matches!(self.building.get(entity).map(|b| &b.shape), Some(Shape::Line { .. }));
                let to = (!line).then_some(Keeper::Thing { entity });
                self.signs_go(apron, to, (item, amount.into(), had.into()), None);
                self.change(site, change);
                from_apron(a, item, amount);
            }
            Chore::Gather { item, amount, tree } => {
                // A tree gives no more than is left of it.
                let left = tree.map_or(amount, |foot| self.left_of(foot, item));
                let amount = amount.min(left);
                if amount == 0 {
                    return Err(ApprenticeDoes::Lacks { item });
                }
                self.room_in_apron(a, &[(item, amount)])?;
                if let Some(foot) = tree {
                    self.cuts(foot, leg.to, a.by.unwrap_or_default(), amount);
                }
                *a.apron.entry(item).or_default() += amount;
                self.count(|b| &mut b.gathered, &[(item, amount)]);
            }
            Chore::Craft { recipe, times } => {
                let Some(r) = content.recipe(recipe) else { return Ok(()) };
                let most = r.inputs.iter().map(|(i, n)| a.apron.get(i).copied().unwrap_or(0) / (*n).max(1)).min();
                let times = times.min(most.unwrap_or(times));
                if times == 0 {
                    return Ok(());
                }
                self.at_its_bench(&who, recipe).map_err(|_| ApprenticeDoes::Gone {})?;
                let all = |list: &[(ItemId, u32)]| -> Vec<(ItemId, u32)> {
                    list.iter().map(|(i, n)| (*i, n.saturating_mul(times))).collect()
                };
                let (used, made) = (all(&r.inputs), all(&r.outputs));
                let mut without = Apprentice { apron: a.apron.clone(), ..Apprentice::new() };
                used.iter().for_each(|(item, n)| from_apron(&mut without, *item, *n));
                self.room_in_apron(&without, &made)?;
                a.apron = without.apron;
                made.iter().for_each(|(item, n)| *a.apron.entry(*item).or_default() += n);
                self.count(|b| &mut b.used, &used);
                self.count(|b| &mut b.crafted, &made);
            }
        }
        Ok(())
    }

    /// Its apron holds so many stacks and no more.
    fn room_in_apron(&self, a: &Apprentice, more: &[(ItemId, u32)]) -> Result<(), ApprenticeDoes> {
        let mut all = a.apron.clone();
        for (item, n) in more {
            let has = all.entry(*item).or_default();
            *has = has.saturating_add(*n);
        }
        let stack = |item: &ItemId| self.content.item(*item).map_or(1, |i| i.stack.max(1));
        let stacks: u64 = all.iter().map(|(item, n)| u64::from(n.div_ceil(stack(item)))).sum();
        match more.first() {
            Some((item, _)) if stacks > self.number("apprentice_apron_stacks", 6) => {
                Err(ApprenticeDoes::Full { item: *item })
            }
            _ => Ok(()),
        }
    }

    /// What it carries, for whoever takes the stand away.
    pub(crate) fn in_apron(&self, stand: EntityId) -> Vec<Stack> {
        self.apprentices.get(&stand).map_or(vec![], |a| in_stacks(&a.apron))
    }
    pub(crate) fn in_aprons(&self) -> impl Iterator<Item = (ItemId, u32)> + '_ {
        self.apprentices.values().flat_map(|a| &a.apron).map(|(item, n)| (*item, *n))
    }

    fn middle_of(&self, entity: EntityId) -> Option<Pos> {
        if let Some(b) = self.building.solid(entity) {
            let half = |low: i32, high: i32| low + (high - low) / 2;
            return Some(Pos::new(half(b.low.x, b.high.x), b.low.y, half(b.low.z, b.high.z)));
        }
        match &self.building.get(entity)?.shape {
            Shape::Line { points, .. } => points.get(points.len() / 2).copied(),
            _ => None,
        }
    }

    /// All apprentices as they are now.
    pub fn apprentice_views(&self) -> Vec<ApprenticeView> {
        let now = self.tick();
        let view = |(stand, team, home): (EntityId, TeamId, Pos)| {
            let known = self.apprentices.get(&stand);
            let still = |pos: Pos, does| ApprenticeView {
                stand,
                team,
                from: pos,
                to: pos,
                since: 0,
                until: 0,
                does,
                holds: None,
                legs: known.map_or(0, |a| a.legs.len() as u16),
                minutes: known.map_or(0, |a| a.wound.div_ceil(60 * TICKS_PER_SECOND as u32) as u16),
            };
            let Some(a) = known else { return still(home, ApprenticeDoes::Idle {}) };
            if let Some(s) = &a.showing {
                return still(home, ApprenticeDoes::Watches { player: s.by });
            }
            let Some(leg) = a.legs.get(usize::from(a.at)) else { return still(home, ApprenticeDoes::Idle {}) };
            let holds = a.apron.keys().next().copied();
            if a.phase != (Phase::Going {}) {
                let does = match (a.waits, leg.chore) {
                    _ if a.wound == 0 => ApprenticeDoes::RunDown {},
                    (Some(why), _) => why,
                    (None, Chore::Gather { item, .. }) => ApprenticeDoes::Gathers { item },
                    (None, Chore::Craft { .. }) => ApprenticeDoes::Crafts {},
                    (None, Chore::Take { .. } | Chore::Put { .. }) => ApprenticeDoes::Handles {},
                    (None, Chore::Walk {}) => ApprenticeDoes::Walks {},
                };
                // It turns to what it works at.
                let from = match leg.chore {
                    Chore::Gather { tree: Some(foot), .. } => foot,
                    Chore::Take { entity, .. } | Chore::Put { entity, .. } => self.middle_of(entity).unwrap_or(leg.to),
                    _ => leg.to,
                };
                return ApprenticeView { holds, from, ..still(leg.to, does) };
            }
            let from = a.legs[(usize::from(a.at) + a.legs.len() - 1) % a.legs.len()].to;
            let all = self.walks(from, leg.to).max(a.left);
            let gone = all - a.left;
            if a.wound == 0 || a.waits.is_some() {
                let part = |from: i32, to: i32| {
                    let far = (i64::from(to) - i64::from(from)) * i64::from(gone) / i64::from(all.max(1));
                    (i64::from(from) + far) as i32
                };
                let pos = Pos::new(part(from.x, leg.to.x), part(from.y, leg.to.y), part(from.z, leg.to.z));
                let does = a.waits.filter(|_| a.wound > 0).unwrap_or(ApprenticeDoes::RunDown {});
                return ApprenticeView { holds, ..still(pos, does) };
            }
            let (since, until) = (now.saturating_sub(gone.into()), now + u64::from(a.left));
            let does = ApprenticeDoes::Walks {};
            ApprenticeView { from, to: leg.to, since, until, holds, ..still(home, does) }
        };
        self.stands().into_iter().map(view).collect()
    }

    pub(crate) fn apprentices_fit(&self) -> bool {
        let stands: BTreeMap<EntityId, Pos> = self.stands().iter().map(|(id, _, pos)| (*id, *pos)).collect();
        self.apprentices.iter().all(|(id, a)| {
            let shown = a.showing.iter().flat_map(|s| &s.legs);
            let Some(home) = stands.get(id) else { return false };
            a.legs.len() <= MOST_LEGS
                && a.showing.as_ref().is_none_or(|s| !s.legs.is_empty() && s.legs.len() <= MOST_LEGS)
                && a.legs.iter().chain(shown).all(|l| l.to.within(*home, 1_000_000))
                && usize::from(a.at) < a.legs.len().max(1)
                && a.apron.values().all(|n| *n > 0)
                && a.wound <= u32::MAX / 2
        })
    }
}

fn from_apron(a: &mut Apprentice, item: ItemId, amount: u32) {
    let left = a.apron.get(&item).map_or(0, |n| n.saturating_sub(amount));
    if left == 0 {
        a.apron.remove(&item);
    } else {
        a.apron.insert(item, left);
    }
}

fn in_stacks(apron: &BTreeMap<ItemId, u32>) -> Vec<Stack> {
    apron.iter().map(|(&item, &amount)| Stack { item, amount }).collect()
}

/// The way goes on to here. Straight pieces stay one leg, as long as they are not too long.
fn walked(legs: &mut Vec<Leg>, pos: Pos) {
    let Some(last) = legs.last().copied() else { return };
    let before = legs.len().checked_sub(2).and_then(|n| legs.get(n)).copied();
    if last.to.within(pos, BEND_MM) {
        return;
    }
    if let Some(before) = before.filter(|_| last.chore == Chore::Walk {}) {
        if before.to.within(pos, LONGEST_LEG_MM) && off_line(before.to, pos, last.to) <= BEND_MM {
            legs[..].last_mut().into_iter().for_each(|l| l.to = pos);
            return;
        }
    }
    if legs.len() < MOST_LEGS {
        legs.push(Leg { to: pos, chore: Chore::Walk {} });
    }
}

/// How far a point is from the middle of its way: the point on the line that is as far along as it is.
fn off_line(from: Pos, to: Pos, point: Pos) -> u64 {
    let d = |a: Pos, b: Pos| [a.x - b.x, a.y - b.y, a.z - b.z].map(i64::from);
    let (way, at) = (d(to, from), d(point, from));
    let all: i64 = way.iter().map(|w| w * w).sum();
    let along = way.iter().zip(at).map(|(w, a)| w * a).sum::<i64>().clamp(0, all);
    let on = |w: i64| if all == 0 { 0 } else { (i128::from(w) * i128::from(along) / i128::from(all)) as i64 };
    let off: i64 = way.iter().zip(at).map(|(w, a)| (a - on(*w)).pow(2)).sum();
    off.unsigned_abs().isqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_round_is_longer_than_a_save_may_hold() {
        let chore = Chore::Take { entity: EntityId(1), item: ItemId(1), amount: 1 };
        let mut legs = vec![Leg { to: Pos::new(0, 0, 0), chore }; MOST_LEGS - 1];
        for x in 1..5 {
            walked(&mut legs, Pos::new(x * 10_000, 0, 0));
        }
        assert_eq!(legs.len(), MOST_LEGS);
    }
}
