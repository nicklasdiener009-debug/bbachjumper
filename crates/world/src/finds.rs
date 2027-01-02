//! Very rare finds: something comes down in the world, everybody learns where, and the team
//! that holds the place long enough gets plans and key parts nobody can make yet.
//!
//! Only time with somebody in the world counts. When, where and what follow from the seed of
//! the world alone. Holding the place takes no command: one stands there. Two teams there
//! hold each other up, so it is fought for, but not for longer than it stays.
//!
//! What is in it becomes goods only when it reaches a bag, and counts as gathered then.

use crate::state::LAST_STEP;
use crate::{LoadError, World};
use ff_api::{Audience, Box3, Event, Ground, PlayerId, Solids, Stack, TeamId};
use ff_base::{isqrt, wire_struct, Pos, Rng, STEPS_PER_SECOND, STEPS_PER_TICK};
use ff_building::Shape;
use ff_content::{Content, ItemId, UnlockId};
use std::collections::{BTreeMap, BTreeSet};

const TICKS_PER_SECOND: u64 = STEPS_PER_SECOND / STEPS_PER_TICK;
/// So many opened ones with something left in them can lie around. The oldest goes first.
const MOST_OPENED: usize = 3;
/// A missing plan is made up for with so many key parts.
const PARTS_FOR_A_DRAWING: u32 = 3;
/// Steeper ground than this, in millimetres over one metre, is no place to come down.
const STEEPEST: i32 = 350;
/// Places tried before the plainest one is taken.
const TRIES: u32 = 200;
/// No save holds more ticks of holding, or more of one thing in a find.
const MOST_HELD: u32 = 1_000_000;

wire_struct! {
    pub struct Find {
        /// Counted from 1, never used twice in a world.
        pub number: u32,
        /// The text id of its kind in the content.
        pub kind: String,
        pub pos: Pos,
        /// When it comes down, in ticks of play.
        pub lands: u64,
        /// When it is gone if nobody has it, in ticks of play.
        pub ends: u64,
        /// Who is on the way to open it, and how far: ticks, once for each who holds the place.
        pub holder: Option<TeamId>,
        pub held: u32,
        /// Whose it is now.
        pub opened: Option<TeamId>,
        /// What still waits in it for that team.
        pub left: BTreeMap<ItemId, u32>,
    }
}

wire_struct! {
    #[derive(Default)]
    pub struct Finds {
        /// Ticks so far with somebody in the world.
        pub played: u64,
        /// When the next one is foretold, in ticks of play. 0: not drawn yet.
        pub next: u64,
        /// How many there have been.
        pub count: u32,
        pub list: Vec<Find>,
    }
}

/// The numbers of the balance files.
struct Rules {
    gap: (u64, u64),
    warning: u64,
    open: u64,
    most_helpers: u32,
    radius_mm: i64,
    near_mm: i64,
    far_mm: i64,
    /// Nothing is built this close, so that nobody walls it in.
    clear_mm: i64,
}

fn rules(content: &Content, scale: i32) -> Rules {
    let metre = 1000 * i64::from(scale);
    let n = |id: &str, else_: i64| content.balance.get(id).copied().unwrap_or(else_).clamp(0, 1_000_000) as u64;
    let minutes = |id, else_| n(id, else_) * 60 * TICKS_PER_SECOND;
    let shortest = minutes("find_gap_min_minutes", 1200).max(1);
    Rules {
        gap: (shortest, minutes("find_gap_max_minutes", 1800).max(shortest)),
        warning: minutes("find_warning_minutes", 10),
        open: n("find_open_seconds", 90).max(1) * TICKS_PER_SECOND,
        most_helpers: n("find_most_helpers", 4).max(1) as u32,
        radius_mm: n("find_radius_m", 6).max(1) as i64 * metre,
        near_mm: n("find_near_m", 250) as i64 * metre,
        far_mm: n("find_far_m", 900).max(1) as i64 * metre,
        clear_mm: n("find_clear_m", 120) as i64 * metre,
    }
}

/// How far two places are apart on the map, heights aside.
pub(crate) fn apart(a: Pos, b: Pos) -> i64 {
    let (x, z) = (i64::from(a.x) - i64::from(b.x), i64::from(a.z) - i64::from(b.z));
    isqrt((x * x + z * z) as u128) as i64
}

impl World {
    /// What is foretold, lies there or was opened and not yet emptied.
    pub fn finds(&self) -> &[Find] {
        &self.finds.list
    }

    /// Ticks so far with somebody in the world: what `Find::lands` and `Find::ends` count in.
    pub fn play_ticks(&self) -> u64 {
        self.finds.played
    }

    /// How far the holder of a find has come, in percent.
    pub fn find_percent(&self, find: &Find) -> u8 {
        (u64::from(find.held) * 100 / rules(&self.content, self.scale()).open).min(100) as u8
    }

    /// Whether something here would stand too close to a find: nobody may wall one in, nor
    /// keep its team from what is left in it.
    pub(crate) fn find_in_the_way(&self, pos: Pos) -> bool {
        let clear = rules(&self.content, self.scale()).clear_mm;
        let calls = self.calls.list.iter().map(|c| c.pos);
        self.finds.list.iter().map(|f| f.pos).chain(calls).any(|at| apart(at, pos) <= clear)
    }

    pub(crate) fn tick_finds(&mut self) {
        if self.content.finds.is_empty() || !self.players.all().any(|(_, p)| p.here) {
            return;
        }
        let rules = rules(&self.content, self.scale());
        self.finds.played += 1;
        if self.finds.next == 0 {
            self.draw_next(&rules);
        }
        match self.finds.list.iter().position(|f| f.opened.is_none()) {
            Some(at) => self.hold(at, &rules),
            None if self.finds.played >= self.finds.next => self.foretell(&rules),
            None => {}
        }
        self.hand_out_finds(&rules);
    }

    fn draw_next(&mut self, rules: &Rules) {
        let (low, high) = rules.gap;
        let mut rng = Rng::new(self.seed, &format!("find-gap {}", self.finds.count));
        self.finds.next = self.finds.played + low + rng.below(high - low + 1);
    }

    fn foretell(&mut self, rules: &Rules) {
        self.finds.count += 1;
        let number = self.finds.count;
        let mut rng = Rng::new(self.seed, &format!("find {number}"));
        let which = rng.below(self.content.finds.len() as u64) as usize;
        let kind = &self.content.finds[which];
        let stays = u64::from(kind.stays_minutes) * 60 * TICKS_PER_SECOND;
        let lands = self.finds.played + rules.warning;
        let kind = kind.id.clone();
        let pos = self.rare_place(&mut rng);
        self.finds.list.push(Find {
            number,
            kind,
            pos,
            lands,
            ends: lands + stays,
            holder: None,
            held: 0,
            opened: None,
            left: BTreeMap::new(),
        });
        self.events.push((Audience::World {}, Event::FindForetold { kind: which as u16, pos }));
        if rules.warning == 0 {
            self.events.push((Audience::World {}, Event::FindFell { kind: which as u16, pos }));
        }
    }

    /// Dry, level and open ground, some way from where the teams that are here began, so
    /// that no team has it at its door.
    pub(crate) fn rare_place(&self, rng: &mut Rng) -> Pos {
        let rules = rules(&self.content, self.scale());
        let teams: BTreeSet<TeamId> = self.players.all().filter(|(_, p)| p.here).map(|(_, p)| p.team).collect();
        let starts: Vec<Pos> = teams.iter().map(|t| self.map.start(*t)).collect();
        let n = starts.len().max(1) as i64;
        let mean = |of: fn(&Pos) -> i32| (starts.iter().map(|p| i64::from(of(p))).sum::<i64>() / n) as i32;
        let middle = Pos::new(mean(|p| p.x), 0, mean(|p| p.z));
        let mut spare = None;
        for _ in 0..TRIES {
            let mut off = || rng.below(2 * rules.far_mm as u64 + 1) as i64 - rules.far_mm;
            let (x, z) = (i64::from(middle.x) + off(), i64::from(middle.z) + off());
            let at = Pos::new(x as i32, self.map.height(x as i32, z as i32), z as i32);
            if !self.can_come_down(at) {
                continue;
            }
            if (rules.near_mm..=rules.far_mm).contains(&apart(at, middle)) {
                return at;
            }
            // A small map may have nothing that far out.
            spare = spare.or(Some(at));
        }
        spare.unwrap_or_else(|| Pos::new(middle.x, self.map.height(middle.x, middle.z), middle.z))
    }

    fn can_come_down(&self, at: Pos) -> bool {
        let land = self.map.land();
        let around = [(0, 0), (3, 0), (-3, 0), (0, 3), (0, -3)].map(|(x, z)| (x * self.far(1000), z * self.far(1000)));
        let dry_and_level = around.iter().all(|(dx, dz)| {
            let (x, z) = (at.x + dx, at.z + dz);
            land.inside(x, z) && land.water(x, z).is_none() && land.slope(x, z) <= STEEPEST
        });
        // Not in or by anybody's base: walls that stand already would keep others out.
        let clear = rules(&self.content, self.scale()).clear_mm;
        let close = |shape: &Shape| match shape {
            Shape::Block { pos, .. } => apart(*pos, at) <= clear,
            Shape::Line { points, .. } => points.iter().any(|p| apart(*p, at) <= clear),
        };
        if self.building.all().any(|(_, b)| close(&b.shape)) {
            return false;
        }
        // No tree, rock or building where one would stand.
        let low = Pos::new(at.x - self.far(2000), at.y + self.far(500), at.z - self.far(2000));
        let high = Pos::new(at.x + self.far(2000), at.y + self.far(2500), at.z + self.far(2000));
        let mut free = true;
        (&self.woods.cleared(&self.map), &self.building).solids(&Box3 { low, high }, &mut |_| free = false);
        dry_and_level && free
    }

    /// Those who are on their feet in the circle of `at`, by team.
    pub(crate) fn around(&self, at: Pos, radius_mm: i64) -> BTreeMap<TeamId, Vec<PlayerId>> {
        let mut teams = BTreeMap::<TeamId, Vec<PlayerId>>::new();
        for (id, p) in self.players.all() {
            let level = (i64::from(p.pos.y) - i64::from(at.y)).abs() <= radius_mm;
            if p.here && !p.put_away && level && apart(p.pos, at) <= radius_mm && !self.fights.has_fallen(id) {
                teams.entry(p.team).or_default().push(id);
            }
        }
        teams
    }

    fn kind_of(&self, find: &Find) -> Option<usize> {
        self.content.finds.iter().position(|k| k.id == find.kind)
    }

    /// The one that nobody has yet.
    fn hold(&mut self, at: usize, rules: &Rules) {
        let played = self.finds.played;
        let find = &self.finds.list[at];
        let (lands, ends, pos) = (find.lands, find.ends, find.pos);
        let which = self.kind_of(find).unwrap_or(0) as u16;
        if played < lands {
            return;
        }
        if played == lands && rules.warning > 0 {
            self.events.push((Audience::World {}, Event::FindFell { kind: which, pos }));
        }
        let there = self.around(pos, rules.radius_mm);
        let find = &mut self.finds.list[at];
        match there.iter().next() {
            Some((&team, members)) if there.len() == 1 => {
                if find.holder != Some(team) {
                    (find.holder, find.held) = (Some(team), 0);
                }
                find.held += (members.len() as u32).min(rules.most_helpers);
                if u64::from(find.held) >= rules.open {
                    self.open(at, team);
                    self.draw_next(rules);
                    return;
                }
            }
            None => {
                find.held = find.held.saturating_sub(1);
                if find.held == 0 {
                    find.holder = None;
                }
            }
            // Two teams hold each other up.
            Some(_) => {}
        }
        // A team that has begun may finish, for as long as one alone needs. Two that hold each other up have no more
        // than that either.
        if played >= ends && (there.is_empty() || played >= ends + rules.open) {
            // A draw to the end: no top prize, but one key part for each team that stayed.
            if there.len() > 1 {
                self.console(at, &there);
            }
            self.finds.list.remove(at);
            self.events.push((Audience::World {}, Event::FindGone { kind: which }));
            self.draw_next(rules);
        }
    }

    /// One key part into the bags of each team. What no bag holds is lost with the find.
    fn console(&mut self, at: usize, there: &BTreeMap<TeamId, Vec<PlayerId>>) {
        let number = self.finds.list[at].number;
        for (&team, members) in there {
            let mut rng = Rng::new(self.seed, &format!("find-draw {number} {}", team.0));
            let mut one = self.rare_goods(team, &mut rng, 0, 1);
            self.share_out(members, &mut one);
        }
    }

    /// The team gets the plans at once. The key parts wait in it for those who stand by.
    fn open(&mut self, at: usize, team: TeamId) {
        let find = &self.finds.list[at];
        let (number, pos) = (find.number, find.pos);
        let Some(which) = self.kind_of(find) else { return };
        let (parts, drawings) = (self.content.finds[which].parts, self.content.finds[which].drawings);
        let mut rng = Rng::new(self.seed, &format!("find-inside {number} {}", team.0));
        self.events.push((Audience::World {}, Event::FindOpened { kind: which as u16, pos, team }));
        let left = self.rare_goods(team, &mut rng, drawings, parts);
        // What nobody fetches is gone after as long again as it lay there.
        let ends = self.finds.played + u64::from(self.content.finds[which].stays_minutes) * 60 * TICKS_PER_SECOND;
        let find = &mut self.finds.list[at];
        (find.opened, find.holder, find.held, find.left, find.ends) = (Some(team), None, 0, left, ends);
    }

    /// Gives the team `drawings` plans that are only ever found, at once, and draws `parts`
    /// key parts, which the caller keeps for them. A plan the team can't have is made up
    /// for with parts.
    pub(crate) fn rare_goods(
        &mut self,
        team: TeamId,
        rng: &mut Rng,
        drawings: u32,
        mut parts: u32,
    ) -> BTreeMap<ItemId, u32> {
        let content = std::sync::Arc::clone(&self.content);
        for _ in 0..drawings {
            // One plan can open the way to another, so look again each time.
            let open: Vec<UnlockId> = self.progress.could_find(&content, team).collect();
            let picked = (!open.is_empty()).then(|| open[rng.below(open.len() as u64) as usize]);
            match picked.map(|unlock| (unlock, self.progress.find(&content, team, unlock))) {
                Some((unlock, Ok(_))) => {
                    self.events.push((Audience::Team { team }, Event::Unlocked { unlock }));
                }
                _ => parts = parts.saturating_add(PARTS_FOR_A_DRAWING),
            }
        }

        // Key parts up to one stage ahead of the team.
        let order = |stage| content.stage(stage).map_or(0, |s| s.order);
        let reach = self.progress.team(team).map_or(0, |t| order(t.stage())) + 1;
        let all: Vec<ItemId> = content.parts.iter().map(|p| p.item).collect();
        let near = |i: &ItemId| content.item(*i).is_some_and(|i| order(i.stage) <= reach);
        let mut pool: Vec<ItemId> = all.iter().copied().filter(near).collect();
        if pool.is_empty() {
            pool = all;
        }
        let mut left = BTreeMap::<ItemId, u32>::new();
        for _ in 0..parts {
            if !pool.is_empty() {
                *left.entry(pool[rng.below(pool.len() as u64) as usize]).or_default() += 1;
            }
        }
        left
    }

    /// What is left in opened ones goes into the bags of the team members who stand by, in
    /// equal shares as far as the bags have room.
    fn hand_out_finds(&mut self, rules: &Rules) {
        // Once a second is enough, and full bags are not tried all the time.
        if !self.finds.played.is_multiple_of(TICKS_PER_SECOND) {
            return;
        }
        for at in 0..self.finds.list.len() {
            let find = &self.finds.list[at];
            let Some(team) = find.opened else { continue };
            if find.left.is_empty() {
                continue;
            }
            let members = self.around(find.pos, rules.radius_mm).remove(&team).unwrap_or_default();
            let mut left = std::mem::take(&mut self.finds.list[at].left);
            self.share_out(&members, &mut left);
            self.finds.list[at].left = left;
        }
        let played = self.finds.played;
        self.finds.list.retain(|f| f.opened.is_none() || (!f.left.is_empty() && played < f.ends));
        while self.finds.list.iter().filter(|f| f.opened.is_some()).count() > MOST_OPENED {
            if let Some(oldest) = self.finds.list.iter().position(|f| f.opened.is_some()) {
                self.finds.list.remove(oldest);
            }
        }
    }

    /// Puts what is `left` into the bags of `members`, in equal shares as far as they have
    /// room.
    pub(crate) fn share_out(&mut self, members: &[PlayerId], left: &mut BTreeMap<ItemId, u32>) {
        for (n, id) in members.iter().enumerate() {
            let shares = (members.len() - n) as u32;
            let share: Vec<Stack> =
                left.iter().map(|(&item, &amount)| Stack { item, amount: amount.div_ceil(shares) }).collect();
            let Some(mut bag) = self.players.get(*id).map(|p| p.bag.clone()) else { continue };
            let Ok(rest) = bag.fill(&self.content, &share) else { continue };
            if let Some(own) = self.players.bag_mut(*id) {
                *own = bag;
            }
            for Stack { item, amount } in share {
                let back = rest.iter().filter(|s| s.item == item).map(|s| s.amount).sum::<u32>();
                let got = amount - back.min(amount);
                if got == 0 {
                    continue;
                }
                if let Some(left) = left.get_mut(&item) {
                    *left -= got;
                }
                self.count(|b| &mut b.gathered, &[(item, got)]);
                self.tell(*id, Event::GotItems { item, amount: got });
            }
            left.retain(|_, n| *n > 0);
        }
    }

    /// A kind that the content no longer has goes, so that the world still opens.
    pub(crate) fn forget_unknown_finds(&mut self) {
        let known = |f: &Find| self.content.finds.iter().any(|k| k.id == f.kind);
        self.finds.list.retain(known);
    }

    /// What the finds of a save expect of the rest of it. The numbers are bounded, so that
    /// counting on from them can't run over.
    pub(crate) fn finds_fit(&self) -> Result<(), LoadError> {
        let late = |t: u64| t > LAST_STEP;
        if late(self.finds.played) || late(self.finds.next) || self.finds.count > u32::MAX / 2 {
            return Err("finds: a number is out of range".into());
        }
        let bad = |f: &crate::Find| {
            let team = |t: Option<TeamId>| t.is_some_and(|t| self.progress.team(t).is_none());
            f.number > self.finds.count
                || late(f.lands)
                || late(f.ends)
                || f.held > MOST_HELD
                || f.left.len() > self.content.items.len()
                || team(f.holder)
                || team(f.opened)
                || f.left.iter().any(|(i, n)| *n == 0 || *n > MOST_HELD || self.content.item(*i).is_none())
                || !self.map.land().inside(f.pos.x, f.pos.z)
        };
        let unopened = self.finds.list.iter().filter(|f| f.opened.is_none()).count();
        if unopened > 1 || self.finds.list.len() > MOST_OPENED + 1 || self.finds.list.iter().any(bad) {
            return Err("finds: they don't fit to the rest".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_base::Wire;

    /// These bytes are in saves. If they change, the section needs a new version.
    #[test]
    fn a_save_keeps_these_bytes() {
        let find = Find {
            number: 2,
            kind: "ab".into(),
            pos: Pos::new(1, -1, 2),
            lands: 300,
            ends: 400,
            holder: Some(TeamId(1)),
            held: 5,
            opened: None,
            left: [(ItemId(3), 4)].into(),
        };
        let finds = Finds { played: 7, next: 8, count: 2, list: vec![find] };
        let bytes = [7, 8, 2, 1, 2, 2, 97, 98, 2, 1, 4, 172, 2, 144, 3, 1, 1, 5, 0, 1, 3, 4];
        assert_eq!(finds.to_bytes(), bytes);
        assert_eq!(Finds::from_bytes(&bytes), Ok(finds));
    }
}
