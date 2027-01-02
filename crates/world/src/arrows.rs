//! Arrows in the air: the server flies them, and they stop in what they meet. A shield held towards them stops them.

use crate::beasts::is_beast;
use crate::guards::is_guard;
use crate::watch::is_watch;
use crate::wounds::Edge;
use crate::World;
use ff_api::{Audience, Box3, Event, Ground, PlayerId, Solids};
use ff_base::{wire_struct, Pos, STEPS_PER_SECOND};
use ff_combat::{
    arrow_damage, faces, is_stave, maths, wound, Field, Fighter, Reach, Wall, BOW, CROSSBOW, GALE, LOOSED, RECOVER,
    SHIELD,
};
use ff_content::{Ability, When};

wire_struct! {
    /// An arrow that flies. `speed` is in mm in a second.
    #[derive(Copy)]
    pub struct Arrow {
        pub by: PlayerId,
        pub at: Pos,
        pub speed: Pos,
        pub born: u64,
    }
}

/// More than this never fly at once; the oldest gives way.
pub(crate) const MOST_ARROWS: usize = 256;
/// It leaves the string at the height of the shoulder, so far in front of the body.
pub(crate) const UP_MM: i32 = 1500;
const OUT_MM: i64 = 450;
/// A body as an arrow meets it.
const HALF_MM: i32 = 250;
const TALL_MM: i32 = 1800;

/// Where the line from `a` to `b` first enters the box, as parts of 2^20 of the line.
pub(crate) fn enters(a: Pos, b: Pos, low: Pos, high: Pos) -> Option<i64> {
    let v = |p: Pos| {
        let near = |p: i32, from: i32| (i64::from(p) - i64::from(from)).clamp(-1_000_000, 1_000_000) * 100;
        maths::v(near(p.x, a.x), near(p.y, a.y), near(p.z, a.z))
    };
    let at = Wall { low: v(low), high: v(high) }.enters(v(a), v(b))?;
    let (d, hit) = (v(b), at);
    let long = [(hit.x, d.x), (hit.y, d.y), (hit.z, d.z)].into_iter().max_by_key(|(_, d)| d.abs())?;
    Some(if long.1 == 0 { 0 } else { long.0 * (1 << 20) / long.1 })
}

pub(crate) fn along(a: Pos, b: Pos, part: i64) -> Pos {
    let go = |a: i32, b: i32| (i64::from(a) + (i64::from(b) - i64::from(a)) * part / (1 << 20)) as i32;
    Pos::new(go(a.x, b.x), go(a.y, b.y), go(a.z, b.z))
}

const ARROW: &str = "arrow";

impl World {
    /// Whoever let go of a drawn bow in this step sends an arrow.
    pub(crate) fn loose(&mut self, shots: Vec<(PlayerId, Field, Fighter, i64, i64)>) {
        for (by, field, f, yaw, pitch) in shots {
            // a visitor who fell in this step is gone
            if self.body_of(by).is_none() {
                continue;
            }
            if is_stave(f.gear.weapon) {
                self.cast(by, field, f, yaw, pitch);
                self.happens(by, ff_content::When::Shoot, None, 0);
                continue;
            }
            let speed = self.sent(&f, yaw, pitch, self.arm(by, self.fights.rules.arrow_speed(&f)));
            // a bolt takes a turn of the spring, an arrow one from the bag
            if f.gear.weapon == CROSSBOW {
                if !self.takes_bolt(by) {
                    continue;
                }
            } else if let Some(item) = self.content.find_item(ARROW).filter(|_| !is_guard(by)) {
                // content from before there were arrows asks for none
                if self.players.bag_mut(by).is_none_or(|bag| bag.take(&vec![(item, 1)]).is_err()) {
                    continue;
                }
                self.count(|b| &mut b.used, &[(item, 1)]);
            }
            self.let_fly(by, field, &f, speed);
            self.happens(by, ff_content::When::Shoot, None, 0);
        }
    }

    /// So far in a second goes what this fighter sends off with that speed, looking there.
    pub(crate) fn sent(&self, f: &Fighter, yaw: i64, pitch: i64, speed: i64) -> Pos {
        // no further than the arm goes, whatever a client says
        let limits = &self.fights.rules.limits;
        let yaw = yaw.clamp(-limits.yaw * 1000, limits.yaw * 1000);
        let pitch = pitch.clamp(limits.pitch_low * 1000, limits.pitch_high * 1000);
        let d = maths::dir(f.body + yaw, pitch);
        // the world counts to the right, a fight to the left
        let way = |n: i64| ((n * speed) >> 20) as i32;
        Pos::new(-way(d.x), way(d.y), way(d.z))
    }

    pub(crate) fn let_fly(&mut self, by: PlayerId, field: Field, f: &Fighter, speed: Pos) {
        let long = maths::hyp(maths::hyp(speed.x.into(), speed.z.into()), speed.y.into()).max(1);
        let out = |n: i32| (i64::from(n) * self.arm(by, OUT_MM) / long) as i32;
        let shoulder = field.stands(f).0.plus(Pos::new(0, self.arm(by, UP_MM), 0));
        let at = shoulder.plus(Pos::new(out(speed.x), out(speed.y), out(speed.z)));
        if self.fights.arrows.len() >= MOST_ARROWS {
            self.fights.arrows.remove(0);
        }
        self.events.push((Audience::Place { pos: at }, Event::Loosed { by, pos: at, speed }));
        // from the shoulder on: nobody shoots through the wall they stand against
        let arrow = Arrow { by, at: shoulder, speed, born: self.step };
        if !self.meets(arrow, at) {
            self.fights.arrows.push(Arrow { at, ..arrow });
        }
    }

    /// Everybody in the fight who has just let go.
    pub(crate) fn shots(
        field: Field,
        f: &Fighter,
        by: PlayerId,
        yaw: i64,
        pitch: i64,
    ) -> Option<(PlayerId, Field, Fighter, i64, i64)> {
        let now = (f.gear.weapon == BOW || f.gear.weapon >= GALE)
            && !f.bare
            && f.spent >= LOOSED
            && f.t == 0
            && f.phase == RECOVER;
        (now).then_some((by, field, *f, yaw, pitch))
    }

    /// One step of every arrow, after everybody has walked and fought.
    pub(crate) fn fly(&mut self) {
        let steps = STEPS_PER_SECOND as i32;
        let (drop, life) = (self.fights.rules.bow.drop_mm_s2 as i32 / steps, self.fights.rules.bow.life_steps as u64);
        for mut arrow in std::mem::take(&mut self.fights.arrows) {
            // an arrow before this one may have sent them home
            if self.body_of(arrow.by).is_none() {
                continue;
            }
            arrow.speed.y -= self.arm(arrow.by, drop);
            let s = arrow.speed;
            let to = arrow.at.plus(Pos::new(s.x / steps, s.y / steps, s.z / steps));
            // A guest who fell in this step has gone home, arrows and all.
            if !self.meets(arrow, to) && self.step < arrow.born + life && self.body_of(arrow.by).is_some() {
                arrow.at = to;
                self.fights.arrows.push(arrow);
            }
        }
    }

    /// Whether the arrow is stopped on its way to `to`, with all that follows from it.
    fn meets(&mut self, arrow: Arrow, to: Pos) -> bool {
        let from = arrow.at;
        let (mut first, mut hit) = self.first_met(arrow.by, from, to);
        let mut game = None;
        if self.expedition.is_none() {
            for a in self.game_near(self.step, &[(from.x, from.z)], self.far(5000)) {
                // only those the arrow can reach in this step are looked at closely
                if !Pos::new(a.x, 0, a.z).within(Pos::new(from.x, 0, from.z), self.far(5000))
                    || self.is_spared(a.id, arrow.by)
                {
                    continue;
                }
                let (half, tall) = ff_animals::Wild::size(a.kind, self.scale());
                let feet = Pos::new(a.x, self.map.height(a.x, a.z) + a.up, a.z);
                let low = feet.plus(Pos::new(-half, 0, -half));
                let high = feet.plus(Pos::new(half, tall, half));
                if let Some(part) = enters(from, to, low, high).filter(|part| first.is_none_or(|f| *part < f)) {
                    first = Some(part);
                    hit = None;
                    game = Some(a.id);
                }
            }
        }
        let at = match first {
            Some(part) => along(from, to, part),
            None if to.y <= self.map.floor(to) => to,
            None => return false,
        };
        if let Some(id) = game {
            self.hit_game(id, arrow.by);
        }
        if let Some(who) = hit {
            self.strikes(arrow, who, at);
        }
        self.events.push((Audience::Place { pos: at }, Event::ArrowStopped { by: arrow.by, pos: at }));
        true
    }

    /// What a straight line from `from` to `to` meets first of what is built and who stands there, `by` apart, as parts
    /// of 2^20 of the line; and who that is, if it is somebody.
    pub(crate) fn first_met(&self, by: PlayerId, from: Pos, to: Pos) -> (Option<i64>, Option<PlayerId>) {
        let (low, high) = (
            Pos::new(from.x.min(to.x), from.y.min(to.y), from.z.min(to.z)),
            Pos::new(from.x.max(to.x), from.y.max(to.y), from.z.max(to.z)),
        );
        let mut first = None::<i64>;
        (&self.woods.cleared(&self.map), &self.building).solids(&Box3 { low, high }, &mut |solid| {
            if let Some(part) = enters(from, to, solid.low, solid.high) {
                first = Some(first.map_or(part, |f| f.min(part)));
            }
        });
        let mut hit = None;
        // it flies past those who have no part in the fight
        for (id, pos) in self.targets(by).into_iter().filter(|(id, _)| self.reach(by, *id) != Reach::Nothing) {
            let [half, tall] = [HALF_MM, TALL_MM].map(|mm| self.arm(id, mm));
            let low = pos.plus(Pos::new(-half, 0, -half));
            let high = pos.plus(Pos::new(half, tall, half));
            if let Some(part) = enters(from, to, low, high).filter(|part| first.is_none_or(|f| *part < f)) {
                first = Some(part);
                hit = Some(id);
            }
        }
        (first, hit)
    }

    /// Everybody whom a shot or a spell of `by` can meet, and where they stand. Those of guards spare other guards.
    pub(crate) fn targets(&self, by: PlayerId) -> Vec<(PlayerId, Pos)> {
        let riders: Vec<PlayerId> = self.animals.carried().collect();
        let players = self.players.all().filter(|(id, p)| {
            let outside = self.expedition.as_ref().is_some_and(|e| e.round.pocket(*id).is_none());
            !(p.put_away || outside || self.fights.has_fallen(*id) || riders.contains(id))
        });
        let guards = self.guards().filter(|_| !is_guard(by)).map(|(id, pos, _)| (id, pos));
        players.map(|(id, p)| (id, p.pos)).chain(guards).filter(|(id, _)| *id != by).collect()
    }

    /// Whoever a shot or a spell meets: their place in a fight, if they are in one, and how they stand.
    pub(crate) fn meet(&self, who: PlayerId) -> Option<(Option<(usize, usize)>, Fighter)> {
        let body = self.body_of(who)?;
        let place = self.fights.place(who);
        let mut struck = match place {
            Some((g, i)) => self.fights.groups[g].fight.fighters[i],
            None => self.fights.newcomer(who, body, &self.field_at(body.pos)),
        };
        struck.spare = self.ready(who, Ability::LastChance);
        Some((place, struck))
    }

    /// Keeps how they are after it, and everything that follows from a blow of `by` on `who`.
    pub(crate) fn blow_done(
        &mut self,
        (by, who, at): (PlayerId, PlayerId, Pos),
        (place, mut struck): (Option<(usize, usize)>, Fighter),
        (part, damage, died): (usize, i64, bool),
        weapon: Option<u8>,
    ) {
        // a spell burns, freezes or throws back, and leaves no wound
        let edge = match weapon {
            Some(weapon) => Some(self.fights.edge(weapon)),
            None if by == PlayerId(0) => Some(Edge::Blunt),
            None => is_beast(by).then_some(Edge::Sharp),
        };
        if let Some(edge) = edge {
            self.harm(who, &mut struck, part, damage, edge);
        }
        if let Some((g, i)) = place {
            self.fights.groups[g].fight.fighters[i] = struck;
        }
        if !struck.spare && self.ready(who, Ability::LastChance) {
            self.spared(who, !died);
        }
        let damage_u32 = u32::try_from(damage).unwrap_or(0);
        self.events.push((
            Audience::Place { pos: at },
            Event::Struck { by, who, part: part as u8, damage: damage_u32, pos: at },
        ));
        if damage > 0 {
            if self.worn(by, who, part, weapon, damage_u32) && !died {
                self.give_back(&mut struck, part, damage_u32);
                if let Some((g, i)) = place {
                    self.fights.groups[g].fight.fighters[i] = struck;
                }
            }
            self.practise_blow(by, who);
            self.spin_thread(by, who);
            self.gear_hit(by, who, damage_u32);
            self.fights.note(who, &struck, self.step);
            let now = self.tick();
            match &mut self.expedition {
                Some(_) if is_guard(who) => self.guard_struck(who, by),
                Some(e) => e.round.hit(now, who),
                None => self.hit_in_raid(who),
            }
        }
        if died {
            self.happens(by, When::Kill, Some(who), 0);
            self.struck_down(by, who);
            self.looted(by, who);
            self.events.push((Audience::Place { pos: at }, Event::Fell { who, by }));
            if self.expedition.is_some() {
                self.died(who, if crate::guards::is_guard(by) { ff_api::LOST_GUARD } else { ff_api::LOST_PLAYER });
            } else {
                self.fall(who);
                if is_watch(who) {
                    return self.watch_fell(who);
                }
                self.raider_fell(who);
            }
        }
    }

    fn strikes(&mut self, arrow: Arrow, who: PlayerId, at: Pos) {
        let Some(feet) = self.body_of(who).map(|b| b.pos.y) else { return };
        let Some((place, mut struck)) = self.meet(who) else { return };
        let rules = &self.fights.rules;
        let part = match at.y.saturating_sub(feet) / self.factor(who) {
            1500.. => 0,
            1150.. => 1,
            900.. => 2,
            _ => 5,
        };
        let by = arrow.by;
        // where it comes from, seen from the one it meets
        let from = (struck.x + i64::from(arrow.speed.x), struck.z - i64::from(arrow.speed.z));
        if !struck.bare && struck.gear.weapon == SHIELD && struck.guard > 0 && faces(rules, &struck, from) {
            self.events.push((Audience::Place { pos: at }, Event::Blocked { by, who, parry: false, pos: at }));
            return;
        }
        let hurled = self.hurled_pct(by, arrow.born);
        let mut archer = Fighter::new(rules, 0);
        archer.gear = self.fights.gear(by);
        archer.gear.weapon = BOW;
        let damage = if self.takes_life(by, who) {
            let rules = &self.fights.rules;
            // no arrow takes half of a whole life
            // a slow arrow hurts less, one of a bow held long hurts more
            let (s, full) = (arrow.speed, self.arm(arrow.by, rules.bow.speed_mm_s.max(1)));
            let fast = maths::hyp(maths::hyp(s.x.into(), s.z.into()), s.y.into()) * 100 / full;
            let fast = fast.clamp(rules.bow.quick_pct.min(100), rules.bow.steady_pct.max(100));
            let bolt = if self.fights.gear(by).weapon == CROSSBOW { rules.crossbow.harm_pct } else { 100 };
            let harm = arrow_damage(rules, &archer, &struck, part) * fast * hurled.unwrap_or(100) / 10_000;
            (harm * bolt / 100).min(rules.life * 45)
        } else {
            0
        };
        let held = self.fights.gear(by).weapon;
        let used = if hurled.is_some() || held == CROSSBOW { held } else { BOW };
        let way = maths::v(-i64::from(arrow.speed.x), 0, i64::from(arrow.speed.z));
        // also one that only pushes breaks what was begun
        let died = wound(&self.fights.rules, &mut struck, part, damage, way);
        self.blow_done((by, who, at), (place, struck), (part, damage, died), Some(used));
    }
}
