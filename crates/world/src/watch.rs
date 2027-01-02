//! The clockwork guard of a base. It rests at its post until a raider comes into its sight, steps off and fights by
//! itself, no further from the post than its leash reaches. Struck down, or with its post wound back by a key, it is out
//! of order until the raid is over.
//!
//! Whoever plays alone can wind it up with a winding key before the raid hour: then it gets up once more when raiders
//! have struck it down. A raider's key winds it back all the way, so that one is still the short way past it.
//!
//! While its team is not raided it keeps the strays of the night off in the same way. Struck down by one, it lies there
//! for a moment and is at its post again. While its team is raided it has eyes for raiders only, and it and the strays
//! can't hurt each other, so that no stray ever helps a raider past it.
//!
//! Its post is a machine that stands in the way of whoever comes from the front: it looks where it faces, and a raider
//! behind it is only noticed from near, or in soft boots not at all. So where it stands and what is behind it matters.
//!
//! Like the sparring guard it remembers nothing that would have to be saved: one with its sword drawn is where its fight
//! has it, and any other is at its post.

use crate::commands::{Who, HAND_REACH_MM};
use crate::defences::SOFT_BOOTS;
use crate::fights::{Body, Wish};
use crate::guards::{between, flat, towards, UP_MM};
use crate::sparring::{Drill, CLOSE_MM, STRIKE_MM};
use crate::strays::is_stray;
use crate::World;
use ff_api::{Audience, Axis, BuildKind, EntityId, Event, Ground, PlayerId, Refusal, TeamId, BASE_GUARDS};
use ff_base::{Pos, STEPS_PER_SECOND};
use ff_building::{Kind, Shape};
use ff_content::{ItemId, MachineId};
use ff_raids::{Standing, Tool};
use std::collections::{BTreeMap, BTreeSet};

/// The machine that is its post.
pub(crate) const WATCH_POST: &str = "clockwork_guard";
/// Winds a guard up for its own team, and back for raiders.
pub(crate) const WINDING_KEY: &str = "winding_key";
/// From the side of its post to the middle of a guard that has stepped off it.
const STEP_MM: i32 = 500;
/// It looks this far to each side of where it faces: 77 degrees.
const SIDEWAYS: u16 = 14_000;
/// It chooses its way so often.
const LOOK: u64 = STEPS_PER_SECOND / 4;
const EYES_MM: i32 = 1600;

pub(crate) fn is_watch(id: PlayerId) -> bool {
    id.0 >= BASE_GUARDS
}

fn post_of(id: PlayerId) -> EntityId {
    EntityId(id.0 - BASE_GUARDS)
}

fn guard_of(post: EntityId) -> Option<PlayerId> {
    post.0.checked_add(BASE_GUARDS).map(PlayerId)
}

/// Where a guard belongs.
struct Post {
    /// Where it stands when it has stepped off.
    home: Pos,
    faces: u16,
    on: Standing,
}

/// Whom a guard may go for: a raider on the land of its team, or else a stray.
struct Foe {
    id: PlayerId,
    pos: Pos,
    soft: bool,
    /// From so many percent of the usual distance they are noticed.
    seen: u64,
}

struct Numbers {
    notice: u64,
    feels: u64,
    leash: u64,
    drill: Drill,
}

impl World {
    pub fn is_watch_post(&self, kind: &BuildKind) -> bool {
        matches!(*kind, BuildKind::Machine { id } if self.content.find_machine(WATCH_POST) == Some(id))
    }

    /// `None` when there is no such post, or no free place beside it.
    fn post(&self, id: PlayerId) -> Option<Post> {
        let entity = post_of(id);
        let built = self.building.get(entity)?;
        let Shape::Block { ref kind, pos, turn } = built.shape else { return None };
        let BuildKind::Machine { id: machine } = *kind else { return None };
        if !self.is_watch_post(kind) {
            return None;
        }
        let size = self.content.machine(machine)?.size;
        let beside = |way: u8| {
            let deep = if way.is_multiple_of(2) { size.z } else { size.x };
            let step = Pos::new(0, 0, deep / 2 + self.far(STEP_MM)).quarter_turns(turn + way);
            let at = pos.plus(step);
            Pos::new(at.x, at.y.max(self.map.height(at.x, at.z)), at.z)
        };
        // To the front, or where there is room.
        let home = [0, 1, 3, 2].map(beside).into_iter().find(|at| self.is_free(*at, self.scale()))?;
        let faces = towards(pos, pos.plus(Pos::new(0, 0, 1000).quarter_turns(turn)));
        let on = Standing { id: entity, tool: Tool::Clockwork {}, site: built.site, owner: built.team };
        Some(Post { home, faces, on })
    }

    /// Those that have stepped off their posts: where each is and where it looks.
    pub(crate) fn watch_guards(&self) -> impl Iterator<Item = (PlayerId, Pos, u16)> + '_ {
        let out = self.fights.held().filter(|id| is_watch(*id));
        out.filter_map(|id| self.fights.stands(id).map(|(pos, turn)| (id, pos, turn)))
    }

    pub(crate) fn watch_body(&self, id: PlayerId) -> Option<Body> {
        let built = self.building.get(post_of(id))?;
        let Shape::Block { pos, .. } = built.shape else { return None };
        let at_home = || self.post(id).map_or((pos, 0), |p| (p.home, p.faces));
        let (pos, turn) = self.fights.stands(id).unwrap_or_else(at_home);
        Some(Body { pos, turn, team: built.team.0.into(), scale: self.scale() })
    }

    /// Whether this is a guard, and that one a raider on the land of its team.
    pub(crate) fn watch_against(&self, guard: PlayerId, raider: PlayerId) -> bool {
        is_watch(guard)
            && self.building.get(post_of(guard)).is_some_and(|b| {
                self.hours.raids.visitors().any(|(player, _, team)| player == raider && team == b.team)
            })
    }

    /// Whether this is a guard and that one a stray which it keeps off: only while its team is not raided.
    pub(crate) fn watch_meets_stray(&self, guard: PlayerId, stray: PlayerId) -> bool {
        is_watch(guard)
            && is_stray(stray)
            && self.building.get(post_of(guard)).is_some_and(|b| !self.hours.raids.is_raided(b.team))
    }

    /// The posts from whose leash one of these can be seen at all.
    fn posts_near(&self, kind: MachineId, foes: &[Foe], reach: u64) -> Vec<PlayerId> {
        if foes.is_empty() {
            return Vec::new();
        }
        let near = |at: Pos| foes.iter().any(|f| flat(at, f.pos) <= reach);
        let posts = self.standing(std::iter::once(Kind::Machine(kind)));
        posts.filter(|(id, _)| self.block_at(*id).is_some_and(near)).filter_map(|(id, _)| guard_of(id)).collect()
    }

    /// Struck down. It lies there for a moment, see `Fights::fallen`, and in a raid it stays out of order. One that was
    /// wound up stands whole at its post again instead, once.
    pub(crate) fn watch_fell(&mut self, id: PlayerId) {
        let Some(post) = self.building.get(post_of(id)) else { return };
        let (site, owner) = (post.site, post.team);
        // The key is for whoever has nobody to stand beside them, also when it turns.
        let rises = self.hours.raids.is_raided(owner) && self.wound.contains(&post_of(id)) && self.plays_alone(owner);
        if rises {
            self.wound.remove(&post_of(id));
            return self.tell_team(owner, Event::GuardRises { post: post_of(id) });
        }
        self.hours.raids.struck_down(Standing { id: post_of(id), tool: Tool::Clockwork {}, site, owner });
    }

    /// The key is used up. It holds until the guard needs it, also through raid hours without a raid.
    pub(crate) fn wind_up(&mut self, who: Who, post: EntityId, key: ItemId) -> Result<(), Refusal> {
        let site = self.own(who, post, HAND_REACH_MM)?;
        let shape = self.building.get(post).map(|b| &b.shape);
        let is_post = matches!(shape, Some(Shape::Block { kind, .. }) if self.is_watch_post(kind));
        if !is_post || self.wound.contains(&post) || !self.plays_alone(who.team) {
            return Err(Refusal::NotPossibleHere {});
        }
        self.may_change_walls(who.team, site)?;
        let cost = vec![(key, 1)];
        let bag = self.bag_with(who, |bag| bag.take(&cost))?;

        self.set_bag(who, bag);
        self.count(|b| &mut b.spent, &cost);
        self.wound.insert(post);
        Ok(())
    }

    /// The guard posts of this team that are wound up. Only that team may be told.
    pub fn wound_up(&self, team: TeamId) -> impl Iterator<Item = EntityId> + '_ {
        self.wound.iter().copied().filter(move |post| self.building.get(*post).is_some_and(|b| b.team == team))
    }

    /// The key that is in this post, if it is wound up: taking the post down gives it back.
    pub(crate) fn wound_with(&self, post: EntityId) -> Option<ItemId> {
        self.wound.get(&post).and_then(|_| self.content.find_item(WINDING_KEY))
    }

    /// After loading.
    pub(crate) fn wound_fits(&self) -> bool {
        self.wound.iter().all(|post| {
            let shape = self.building.get(*post).map(|b| &b.shape);
            matches!(shape, Some(Shape::Block { kind, .. }) if self.is_watch_post(kind))
        })
    }

    /// Every guard of this team stands whole at its post again.
    pub(crate) fn watch_rests(&mut self, team: TeamId) {
        let owned = |id: &PlayerId| is_watch(*id) && self.building.get(post_of(*id)).is_some_and(|b| b.team == team);
        let guards: Vec<PlayerId> = self.fights.everybody().filter(owned).collect();
        guards.into_iter().for_each(|id| self.fights.forget(id));
    }

    /// Its post was taken down.
    pub(crate) fn watch_gone(&mut self, post: EntityId) {
        if let Some(id) = guard_of(post) {
            self.fights.forget(id);
        }
    }

    /// What each wants in this step, before the fights.
    pub(crate) fn watch_think(&mut self) {
        let known: BTreeSet<PlayerId> = self.fights.everybody().filter(|id| is_watch(*id)).collect();
        let mut raiders: BTreeMap<TeamId, Vec<Foe>> = BTreeMap::new();
        let boots = self.content.find_item(SOFT_BOOTS);
        for (id, _, team) in self.hours.raids.visitors() {
            let Some(p) = self.players.get(id).filter(|p| !p.put_away && !self.fights.has_fallen(id)) else { continue };
            let soft = boots.is_some_and(|b| p.bag.count(b) > 0);
            let seen = if p.input.crouch { self.number("creep_notice_pct", 55) } else { 100 };
            let seen = seen * self.pct_of(id, "skill_seen_pct") / 100;
            raiders.entry(team).or_default().push(Foe { id, pos: p.pos, soft, seen });
        }
        let out = self.stray_guards().filter(|(id, ..)| !self.fights.has_fallen(*id));
        let strays: Vec<Foe> = out.map(|(id, pos, _)| Foe { id, pos, soft: false, seen: 100 }).collect();
        if known.is_empty() && raiders.is_empty() && strays.is_empty() {
            return;
        }
        let Some(kind) = self.content.find_machine(WATCH_POST) else { return };
        let posts = raiders.keys().flat_map(|team| self.building.of_team(*team, Kind::Machine(kind)));
        let mut all: BTreeSet<PlayerId> = posts.filter_map(guard_of).chain(known).collect();
        let n = Numbers {
            notice: self.length("clockwork_guard_notice_mm", 14_000),
            feels: self.length("clockwork_guard_feels_mm", 4500),
            leash: self.length("clockwork_guard_leash_mm", 25_000),
            drill: Drill {
                every: self.number("clockwork_guard_strike_every_steps", 120).max(1),
                blocks: self.number("clockwork_guard_blocks_of_ten", 5),
            },
        };
        all.extend(self.posts_near(kind, &strays, n.leash + n.notice));
        for id in all {
            if self.fights.has_fallen(id) {
                continue;
            }
            let post = self.post(id).filter(|p| self.hours.raids.works(self.tick(), p.on.id));
            // Out of order: it is at its post again, and whole.
            let Some(post) = post else {
                self.fights.forget(id);
                continue;
            };
            let raided = self.hours.raids.is_raided(post.on.owner);
            let there = match raided {
                true => raiders.get(&post.on.owner).map_or(&[][..], |all| all),
                false => &strays[..],
            };
            // Nothing to keep off and back at its post: whole again. One that is still out walks back first.
            let idle = || !there.iter().any(|f| flat(f.pos, post.home) <= n.leash);
            if !raided && self.fights.stands(id).is_none() && idle() {
                self.fights.forget(id);
                continue;
            }
            self.watch_acts(id, &post, there, &n);
        }
    }

    /// Neither land nor a wall between the eyes of the two.
    fn watch_sees(&self, id: PlayerId, from: Pos, to: Pos) -> bool {
        let eyes = Pos::new(0, self.far(EYES_MM), 0);
        self.sees(from, to) && !self.building.wall_between(from.plus(eyes), to.plus(eyes), post_of(id))
    }

    fn watch_acts(&mut self, id: PlayerId, post: &Post, foes: &[Foe], n: &Numbers) {
        let look = (self.step + u64::from(id.0 % 64) * 7).is_multiple_of(LOOK);
        let out = self.fights.stands(id);
        let (pos, looks) = out.unwrap_or((post.home, post.faces));
        // At its post it has to see them; once it is out it follows whoever is near.
        let notices = |r: &&Foe| {
            let away = flat(pos, r.pos);
            let ahead = || between(towards(pos, r.pos), post.faces).unsigned_abs() < SIDEWAYS;
            r.pos.y.abs_diff(pos.y) <= self.far(UP_MM)
                && flat(r.pos, post.home) <= n.leash
                && away <= n.notice * if out.is_some() { 100 } else { r.seen } / 100
                && (out.is_some()
                    || (ahead() || !r.soft && away <= n.feels * r.seen / 100) && self.watch_sees(id, pos, r.pos))
        };
        if out.is_none() {
            if !look {
                return;
            }
            let Some(r) = foes.iter().filter(notices).min_by_key(|r| (flat(pos, r.pos), r.id)) else { return };
            if self.draw_for(id).is_ok() {
                self.events.push((Audience::Place { pos }, Event::Noticed { by: id, who: r.id, pos }));
            }
            return;
        }
        let after = foes.iter().filter(notices).min_by_key(|r| (flat(pos, r.pos), r.id));
        let goal = after.map_or(post.home, |r| r.pos);
        let away = flat(pos, goal);
        if after.is_none() && away <= self.far(600) {
            // Whatever it was about to do, it lets go of: a sword held back or up is not put away.
            let wish = Wish { seen: self.step + 1, turn: looks, pitch: 50_000, ..Wish::default() };
            self.fights.wish_for(id, wish);
            return self.guard_rests(id);
        }
        let near = after.filter(|r| away <= 2 * self.far(STRIKE_MM) && self.watch_sees(id, pos, r.pos));
        let (turn, walks) = match near {
            Some(_) => (towards(pos, goal), away > self.far(CLOSE_MM)),
            // From one look to the next it goes on as it was.
            None if !look => return,
            None if self.walks_straight(pos, goal) => (towards(pos, goal), away > self.far(300)),
            None => match self.way(pos, goal).into_iter().find(|corner| flat(pos, *corner) > self.far(350)) {
                Some(corner) => (towards(pos, corner), true),
                None => (towards(pos, goal), false),
            },
        };
        let ((yaw, pitch), buttons) = self.drilled(id, near.map(|r| r.id), away, &n.drill);
        let forward = Axis::new(if walks { 127 } else { 0 });
        let wish = Wish { seen: self.step + 1, yaw, pitch, turn, reach: 0, buttons, right: Axis::new(0), forward };
        self.fights.wish_for(id, wish);
    }
}
