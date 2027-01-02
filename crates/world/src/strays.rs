//! The strays: clockwork guards of a time long gone that somebody once wound up and nobody ever stopped. At night they
//! walk the land of the factories and come out of the dark at whoever is outside. They dread light: none comes near a
//! lamp post or a brazier, and one that waits at the edge of the light goes no further. Walls keep them out like
//! anybody. They touch no building, and whoever they strike down loses nothing but the way back.
//! The traps of a base catch them and its clockwork guard keeps them off, see `defences.rs` and `watch.rs`.
//!
//! Like the other guards of the home world they remember nothing that would have to be saved: a stray always has its
//! sword drawn, so it is where its fight has it, and one that is in no fight any more is gone. Its number tells when it
//! came.

use crate::commands::Who;
use crate::fights::{Body, Wish};
use crate::guards::{between, draw, flat, towards, UP_MM};
use crate::sparring::{Drill, CLOSE_MM, STRIKE_MM};
use crate::World;
use ff_api::{Audience, Axis, Box3, BuildKind, EntityId, Event, Ground, PlayerId, Stack, BASE_GUARDS, STRAYS};
use ff_base::{cos, sin, Pos, STEPS_PER_SECOND, TICKS_PER_SECOND};
use ff_building::Shape;

/// Strays are one team, and not that of the other guards: their blades don't touch each other.
const TEAM: i64 = 99_999;
/// So many at most in the whole world.
const MOST: usize = 12;
/// It chooses its way so often.
const LOOK: u64 = STEPS_PER_SECOND / 4;
/// Further from everybody than this it is gone.
const LOST_MM: u64 = 90_000;
/// It comes no nearer to anything built.
const BUILT_MM: i32 = 12_000;
/// Nor where the land is steeper.
const STEEPEST: i32 = 500;
/// So many places are tried for one.
const TRIES: u64 = 4;
/// Nobody sees one appear who looks within 70 degrees of it.
const IN_VIEW: u16 = 12_700;
/// So far a stray that hasn't noticed anybody pushes the stick: it wanders.
const WANDERS: i8 = 60;
const EYES_MM: i32 = 1600;
/// Nearer to a noise than this one that wanders is after people again.
const CLOSE_NOISE_MM: u64 = 15_000;
/// What keeps strays away, by its light.
const LIGHTS: [&str; 2] = ["lamp_post", "brazier"];

pub(crate) fn is_stray(id: PlayerId) -> bool {
    (STRAYS..BASE_GUARDS).contains(&id.0)
}

/// One for each second of a world, over again after more than ten years.
fn stray_of(second: u64) -> PlayerId {
    PlayerId(STRAYS + (second % u64::from(BASE_GUARDS - STRAYS)) as u32)
}

/// Somebody outside whom strays may come for.
pub(crate) struct Prey {
    pub(crate) id: PlayerId,
    pub(crate) pos: Pos,
    turn: u16,
}

impl World {
    pub(crate) fn stray_guards(&self) -> impl Iterator<Item = (PlayerId, Pos, u16)> + '_ {
        let out = self.fights.held().filter(|id| is_stray(*id));
        out.filter_map(|id| self.fights.stands(id).map(|(pos, turn)| (id, pos, turn)))
    }

    pub(crate) fn stray_body(&self, id: PlayerId) -> Option<Body> {
        let comes = || self.stray_comes.filter(|(comes, ..)| *comes == id).map(|(_, pos, turn)| (pos, turn));
        let (pos, turn) = self.fights.stands(id).or_else(comes)?;
        Some(Body { pos, turn, team: TEAM, scale: self.scale() })
    }

    /// Once its fight has let go of one there is nothing left of it. A save that names one without a place couldn't be
    /// read.
    pub(crate) fn sweep_strays(&mut self) {
        let named: Vec<PlayerId> = self.fights.everybody().filter(|id| is_stray(*id)).collect();
        for id in named {
            if self.stray_body(id).is_none() {
                self.fights.forget(id);
            }
        }
    }

    /// Is this place kept safe from strays by a light? Where the nearest one stands.
    pub(crate) fn light_at(&self, pos: Pos, reach: u64) -> Option<Pos> {
        let far = Pos::new(reach as i32, reach as i32, reach as i32);
        let area = Box3 { low: pos.plus(Pos::new(-far.x, -far.y, -far.z)), high: pos.plus(far) };
        let kinds = LIGHTS.map(|id| self.content.find_structure(id));
        let lamps = self.building.blocks_near(&area).filter_map(|id| match self.building.get(id)?.shape {
            Shape::Block { kind: BuildKind::Structure { id: kind }, pos, .. } if kinds.contains(&Some(kind)) => {
                (!self.building.is_broken(id)).then_some(pos)
            }
            _ => None,
        });
        let lamps = lamps.chain(self.gear_lights(pos));
        lamps.map(|at| (flat(pos, at), at)).filter(|(away, _)| *away < reach).min().map(|(_, at)| at)
    }

    /// Everybody whom strays may be after: on foot, with no part in a raid, and in a team that has played for a while.
    pub(crate) fn stray_prey(&self) -> Vec<Prey> {
        let raids = &self.hours.raids;
        let first = self.number("stray_first_played_minutes", 90) * 60 * TICKS_PER_SECOND;
        let riders: Vec<PlayerId> = self.animals.carried().collect();
        let raiders: Vec<PlayerId> = raids.visitors().map(|(id, ..)| id).collect();
        let outside = self.players.all().filter(|(id, p)| {
            let busy = riders.contains(id) || raiders.contains(id) || raids.is_raided(p.team) || self.is_guest(*id);
            p.here && !p.put_away && !self.fights.has_fallen(*id) && !busy && self.hours.played_by(p.team) >= first
        });
        outside.map(|(id, p)| Prey { id, pos: p.pos, turn: p.input.turn }).collect()
    }

    /// What each wants in this step, before the fights. At night new ones come.
    pub(crate) fn strays_think(&mut self) {
        let second = self.step.is_multiple_of(STEPS_PER_SECOND);
        let out: Vec<(PlayerId, Pos, u16)> = self.stray_guards().collect();
        let most = self.number("stray_most_per_player", 2) as usize;
        if out.is_empty() && (!second || most == 0) {
            return;
        }
        let night = self.darkness() as u64 >= self.number("stray_dark_permille", 900);
        if out.is_empty() && !night {
            return;
        }
        let prey = self.stray_prey();
        // Looking for a way round takes long: one of them does so in a step.
        let mut may_search = true;
        for (id, pos, turn) in &out {
            self.stray_acts(*id, (*pos, *turn), &prey, night, &mut may_search);
            // In a snare it turns and strikes, but goes nowhere.
            if self.stray_snared(*id) {
                if let Some(wish) = self.fights.wishes.get_mut(id) {
                    (wish.forward, wish.right) = (Axis::new(0), Axis::new(0));
                }
            }
        }
        if second && night && out.len() < MOST {
            self.stray_appears(&prey, most);
        }
    }

    /// Now and then one comes for somebody, out of their sight.
    fn stray_appears(&mut self, prey: &[Prey], most: usize) {
        let second = self.step / STEPS_PER_SECOND;
        let every = self.number("stray_every_seconds", 90).max(1);
        let light = self.length("stray_light_mm", 14_000);
        for p in prey {
            let strays = self.stray_guards().filter(|(_, at, _)| flat(*at, p.pos) <= self.far(LOST_MM)).count();
            let near = strays + self.wolves_near(p.pos);
            // Where a loud factory is in hearing, more come, and sooner.
            let more = self.noise_draws(p.pos).0.min(self.number("stray_more_for_noise", 2) as usize);
            let every = (every / (1 + more as u64)).max(1);
            if near >= most + more || !draw(p.id, self.seed ^ second).is_multiple_of(every) {
                continue;
            }
            let places = (0..TRIES).map(|n| draw(p.id, self.seed ^ (second << 8 | 0x80 | n)));
            let Some(pos) = places.map(|n| self.stray_place(p.pos, n)).find(|at| self.stray_fits(*at, prey, light))
            else {
                continue;
            };
            let id = stray_of(second);
            self.stray_comes = Some((id, pos, towards(pos, p.pos)));
            let drawn = self.draw_for(id).is_ok();
            self.stray_comes = None;
            if drawn && self.fights.stands(id).is_some() {
                self.fights.wear_down(id, self.number("stray_life_pct", 60), self.step);
                self.events.push((Audience::Place { pos }, Event::Noticed { by: id, who: p.id, pos }));
            }
            return; // one in a second, or two would share a number
        }
    }

    /// A place around somebody, 35 to 55 metres off.
    pub(crate) fn stray_place(&self, around: Pos, drawn: u64) -> Pos {
        let (way, far) = (drawn as u16, self.far(35_000 + (drawn >> 16 & 255) as i64 * 78));
        let part = |n: i32| (i64::from(n) * far / i64::from(cos(0))) as i32;
        let (x, z) = (around.x.saturating_add(part(sin(way))), around.z.saturating_add(part(cos(way))));
        Pos::new(x, if self.map.land().inside(x, z) { self.map.height(x, z) } else { 0 }, z)
    }

    /// On dry open land, away from light and from all that is built, and nobody looks there.
    pub(crate) fn stray_fits(&self, at: Pos, prey: &[Prey], light: u64) -> bool {
        let land = self.map.land();
        let around = Pos::new(self.far(BUILT_MM), self.far(BUILT_MM), self.far(BUILT_MM));
        let area = Box3 { low: at.plus(Pos::new(-around.x, -around.y, -around.z)), high: at.plus(around) };
        land.inside(at.x, at.z)
            && land.water(at.x, at.z).is_none()
            && land.slope(at.x, at.z) <= STEEPEST
            && self.is_free(at, self.scale())
            && self.building.blocks_near(&area).next().is_none()
            && self.light_at(at, light + self.far(2000)).is_none()
            && !self.walled_in(at)
            && prey.iter().all(|p| {
                let away = flat(p.pos, at);
                let ahead = between(towards(p.pos, at), p.turn).unsigned_abs() < IN_VIEW;
                away >= self.far(30_000) && (away > self.far(70_000) || !ahead || !self.sees(p.pos, at))
            })
    }

    /// Walls to nearly every side: a yard, however large.
    fn walled_in(&self, at: Pos) -> bool {
        let eyes = at.plus(Pos::new(0, self.far(1000), 0));
        let far = |n: i32| (i64::from(n) * self.far(60_000) / i64::from(cos(0))) as i32;
        let walled = |way: &u16| {
            let turn = way * 8192;
            self.building.wall_between(eyes, eyes.plus(Pos::new(far(sin(turn)), 0, far(cos(turn)))), EntityId(0))
        };
        (0..8).filter(walled).count() >= 6
    }

    fn stray_acts(
        &mut self,
        id: PlayerId,
        (pos, looks): (Pos, u16),
        prey: &[Prey],
        night: bool,
        may_search: &mut bool,
    ) {
        if self.fights.has_fallen(id) {
            return;
        }
        let notice = self.length("stray_notice_mm", 24_000);
        let there = prey.iter().filter(|p| p.pos.y.abs_diff(pos.y) <= 4 * self.far(UP_MM));
        let after = there.map(|p| (flat(pos, p.pos), p.id, p.pos)).min();
        // The spring runs down: after a while, and with the morning, those go that are in no fight.
        let came = u64::from(id.0 - STRAYS);
        let old = (self.step / STEPS_PER_SECOND).saturating_sub(came) >= self.number("stray_stays_seconds", 300);
        let Some((away, whom, goal)) = after.filter(|(away, ..)| *away <= self.far(LOST_MM)) else {
            return self.fights.forget(id);
        };
        // A clockwork guard that has come up to it is dealt with first.
        let guards = self
            .watch_guards()
            .filter(|(guard, at, _)| at.y.abs_diff(pos.y) <= self.far(UP_MM) && self.watch_meets_stray(*guard, id));
        let guard = guards.map(|(guard, at, _)| (flat(pos, at), guard, at)).min();
        let (away, whom, goal) = match guard.filter(|g| g.0 <= away.min(2 * self.far(STRIKE_MM))) {
            Some(guard) => guard,
            None => (away, whom, goal),
        };
        let look = (self.step + u64::from(id.0 % 64) * 7).is_multiple_of(LOOK);
        let near =
            away <= 2 * self.far(STRIKE_MM) && goal.y.abs_diff(pos.y) <= self.far(UP_MM) && self.stray_sees(pos, goal);
        if (!night || old) && !near {
            return self.fights.forget(id);
        }
        // From one look to the next it goes on as it was.
        if !look && !near {
            return;
        }
        // Some are noticed later than others.
        let notice =
            if self.players.get(whom).is_some() { notice * self.pct_of(whom, "skill_seen_pct") / 100 } else { notice };
        let light = self.length("stray_light_mm", 14_000);
        let still = Wish { seen: self.step + 1, pitch: 50_000, ..Wish::default() };
        if let Some(lamp) = self.light_at(pos, light) {
            let wish = Wish { turn: towards(lamp, pos), forward: Axis::new(127), ..still };
            return self.fights.wish_for(id, wish);
        }
        // One that has noticed nobody goes towards the noise, if it hears any. It stops short of light.
        let noise =
            self.noise_draws(pos).1.filter(|at| !near && away > notice && flat(pos, *at) > self.far(CLOSE_NOISE_MM));
        if let Some(at) = noise {
            let turn = towards(pos, at);
            let step = |n: i32| (i64::from(n) * self.far(1200) / i64::from(cos(0))) as i32;
            let next = pos.plus(Pos::new(step(sin(turn)), 0, step(cos(turn))));
            let forward = if self.light_at(next, light).is_some() { 0 } else { WANDERS };
            return self.fights.wish_for(id, Wish { turn, forward: Axis::new(forward), ..still });
        }
        let (turn, walks) = if near || self.walks_straight(pos, goal) {
            (towards(pos, goal), away > self.far(CLOSE_MM))
        } else {
            if !*may_search || !(self.step / LOOK).is_multiple_of(2) {
                return;
            }
            *may_search = false;
            match self.way(pos, goal).into_iter().find(|corner| flat(pos, *corner) > self.far(350)) {
                Some(corner) => (towards(pos, corner), true),
                None => (towards(pos, goal), false),
            }
        };
        // It stops where the light begins, and looks in.
        let step = |n: i32| (i64::from(n) * self.far(1200) / i64::from(cos(0))) as i32;
        let next = pos.plus(Pos::new(step(sin(turn)), 0, step(cos(turn))));
        let lit = walks && self.light_at(next, light).is_some();
        // Shot at from inside, it goes back into the dark for a while.
        let stung = self.fights.hurt(id).is_some_and(|h| h.since + 5 * STEPS_PER_SECOND > self.step);
        if lit && stung {
            let wish = Wish { turn: turn.wrapping_add(32_768), forward: Axis::new(127), ..still };
            return self.fights.wish_for(id, wish);
        }
        let forward = match walks && !lit {
            false => 0,
            true if away <= notice => 127,
            true => WANDERS,
        };
        let drill = Drill {
            every: self.number("stray_strike_every_steps", 160).max(1),
            blocks: self.number("stray_blocks_of_ten", 2),
        };
        let ((yaw, pitch), buttons) = if near { self.drilled(id, Some(whom), away, &drill) } else { ((0, 50_000), 0) };
        let turn = if near {
            towards(pos, goal)
        } else if walks {
            turn
        } else {
            looks
        };
        let wish = Wish { yaw, pitch, turn, buttons, forward: Axis::new(forward), ..still };
        self.fights.wish_for(id, wish);
    }

    /// Neither land nor a wall between the eyes of the two.
    pub(crate) fn stray_sees(&self, from: Pos, to: Pos) -> bool {
        let eyes = Pos::new(0, self.far(EYES_MM), 0);
        self.sees(from, to) && !self.building.wall_between(from.plus(eyes), to.plus(eyes), EntityId(0))
    }

    /// What is left of one goes to whoever struck it down.
    pub(crate) fn stray_leaves(&mut self, by: PlayerId) {
        let Some(who) = self.players.get(by).map(|p| Who { id: by, team: p.team, pos: p.pos }) else { return };
        let leaves = [("cog_wheel", 2), ("iron_fitting", 2)].into_iter().filter_map(|(item, else_)| {
            let amount = self.number(&format!("stray_{item}s"), else_) as u32;
            Some(Stack { item: self.content.find_item(item)?, amount }).filter(|s| s.amount > 0)
        });
        let leaves = leaves.collect();
        self.bring_home(who, leaves);
    }
}
