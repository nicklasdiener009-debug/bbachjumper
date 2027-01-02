//! Between the places of the world and those of a fight.
//!
//! The world counts whole millimetres from the middle of the map, x to the east and z to the north. A fight counts
//! 1/100 mm from its own middle, and x to the LEFT of somebody who looks along z. So x turns round on the way.
//!
//! Where the land has more steps of a place than one to the millimetre, a fight still counts in the millimetres of who
//! fights: weapons, bodies and ways are the same there, and only the field knows how many steps one of them has.
use crate::contact::{self, Contact, Ghost, Pairs};
use crate::feet::{Around, Reach};
use crate::fight::{Event, Fight};
use crate::fighter::{Fighter, Input, HZ};
use crate::maths::{turn, v, MM, TURN, V3};
use crate::numbers::Rules;
use crate::walls::Wall;
use ff_api::{Box3, Ground, Solids};
use ff_base::Pos;
use std::collections::BTreeSet;

/// A whole turn of the world.
const WHOLE: i64 = 65_536;
/// How far from its middle a fight can reach, in mm. A fighter's own numbers end at 200 m.
const REACH: i64 = 190_000;

/// Further out nothing of a fight can be: longer walls are cut there.
const CUT: i64 = (REACH + 60_000) * MM;
/// Where in the world a fight takes place.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Field {
    pub middle: Pos,
    /// Steps of a place in one millimetre of who fights.
    pub scale: i32,
}

impl Field {
    /// The rules for a fight in the open: without the small ring of the tests.
    pub fn rules(mut rules: Rules) -> Rules {
        rules.mv.arena_radius = REACH;
        rules
    }
    /// A field around this place. Its middle lies on a whole millimetre of who fights: then what stands at a wall still
    /// stands at it, to the last 1/100 mm, when a fight goes over from one field to another.
    pub fn around(at: Pos, scale: i32) -> Self {
        let whole = |n: i32| n.div_euclid(scale) * scale;
        Self { middle: Pos::new(whole(at.x), whole(at.y), whole(at.z)), scale }
    }
    /// Is this place near enough to take part?
    pub fn holds(&self, at: Pos) -> bool {
        let (x, z) = self.away(at);
        let up = i64::from(at.y) - i64::from(self.middle.y);
        let reach = REACH * i64::from(self.scale);
        up.abs() <= reach && x.abs() <= reach && z.abs() <= reach && x * x + z * z <= reach * reach
    }
    /// A length of the world in a fight, to the nearest 1/100 mm.
    fn fine(&self, steps: i64) -> i64 {
        let scale = i64::from(self.scale);
        (2 * steps * MM + scale).div_euclid(2 * scale)
    }
    fn away(&self, at: Pos) -> (i64, i64) {
        (i64::from(at.x) - i64::from(self.middle.x), i64::from(at.z) - i64::from(self.middle.z))
    }
    /// Puts a fighter where a player of the world stands and looks. Too far from the middle, nothing changes and the
    /// answer is false.
    #[must_use]
    pub fn put(&self, fighter: &mut Fighter, at: Pos, looks: u16) -> bool {
        if !self.holds(at) {
            return false;
        }
        let (x, z) = self.away(at);
        (fighter.floor, fighter.sunk, fighter.fall) = (self.up(at.y), 0, 0);
        fighter.x = self.fine(-x);
        fighter.z = self.fine(z);
        fighter.body = Self::angle(looks);
        true
    }
    /// Whoever has no sword in the hand is moved by something else: during the next step they get to this place.
    pub fn follow(&self, fighter: &mut Fighter, at: Pos, looks: u16) {
        let old = (fighter.x, fighter.z);
        if !self.put(fighter, at, looks) {
            (fighter.vx, fighter.vz) = (0, 0);
            return;
        }
        let way = (fighter.x - old.0, fighter.z - old.1);
        // further than anybody walks in a step: they were put there. No fighter may have a higher speed than this one,
        // or a save could not be read again.
        if way.0.abs().max(way.1.abs()) > 300 * MM {
            (fighter.vx, fighter.vz) = (0, 0);
            return;
        }
        (fighter.x, fighter.z) = old;
        (fighter.vx, fighter.vz) = (way.0 * HZ, way.1 * HZ);
    }
    /// What has to be added to places of a fight in this field for one whose middle is elsewhere.
    pub fn shift(&self, to: &Field) -> V3 {
        let (x, z) = to.away(self.middle);
        v(self.fine(-x), self.fine(i64::from(self.middle.y) - i64::from(to.middle.y)), self.fine(z))
    }
    /// Where the feet of a fighter are in the world, and where the body looks.
    pub fn stands(&self, fighter: &Fighter) -> (Pos, u16) {
        (self.place(v(fighter.x, fighter.floor, fighter.z)), Self::looks(fighter.body))
    }
    /// One step of a fight in the world: walls stop, and feet follow stairs, floors and the land.
    pub fn step(
        &self,
        fight: &mut Fight,
        rules: &Rules,
        ground: &dyn Ground,
        solids: &dyn Solids,
        reach: &dyn Fn(usize, usize) -> Reach,
        input: &[Input],
    ) -> Vec<Event> {
        let walls = self.walls(solids, &fight.fighters);
        let land = |p: V3| {
            let at = self.place(p);
            (self.up(ground.floor(at)), ground.inside(at.x, at.z))
        };
        fight.step(rules, &Around { walls: &walls, land: &land, reach }, input)
    }
    /// One step of a client for its own fighter alone: the server's word on what a blow does comes later. `ghosts` are
    /// the others as the screen shows them, before and after this step.
    #[allow(clippy::too_many_arguments)]
    pub fn foresee(
        &self,
        own: &mut Fighter,
        pairs: &mut Pairs,
        rules: &Rules,
        ground: &dyn Ground,
        solids: &dyn Solids,
        ghosts: &[Ghost],
        input: &Input,
    ) -> Vec<Contact> {
        let mut all: Vec<Fighter> = [*own].into_iter().chain(ghosts.iter().map(|g| g.0)).collect();
        // a ghost that isn't alive is not near, and nothing around it matters
        let near: Vec<Fighter> = [*own].into_iter().chain(ghosts.iter().map(|g| g.0).filter(|g| g.alive)).collect();
        let walls = self.walls(solids, &near);
        let land = |p: V3| {
            let at = self.place(p);
            (self.up(ground.floor(at)), ground.inside(at.x, at.z))
        };
        let around = Around { walls: &walls, land: &land, reach: &|_, _| Reach::Pushes };
        let mut out = vec![];
        contact::step(rules, &mut all, pairs, &[input.clean(rules)], Some(ghosts), &around, &mut out);
        *own = all[0];
        out
    }
    /// A height of the world in the fight. Nothing of a fight can be further away than the limit.
    fn up(&self, y: i32) -> i64 {
        self.fine(i64::from(y) - i64::from(self.middle.y)).clamp(-CUT, CUT)
    }
    /// A place of the fight, such as where a blow landed, in the world.
    pub fn place(&self, p: V3) -> Pos {
        // to the nearest step
        let scale = i64::from(self.scale);
        let mm = |n: i64| ((n * scale + MM / 2).div_euclid(MM)).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        self.middle.plus(Pos::new(mm(-p.x), mm(p.y), mm(p.z)))
    }
    /// Everything solid that these fighters can touch in the next step, each once and always in the same order.
    pub fn walls(&self, solids: &dyn Solids, fighters: &[Fighter]) -> Vec<Wall> {
        // far enough up for whoever is lifted by something that is built around them, and down for a fall during a strike
        let room = Pos::new(3000 * self.scale, 8000 * self.scale, 3000 * self.scale);
        let mut found = BTreeSet::new();
        for f in fighters {
            let at = self.stands(f).0;
            let area = Box3 { low: at.plus(Pos::new(-room.x, -6000 * self.scale, -room.z)), high: at.plus(room) };
            solids.solids(&area, &mut |solid| {
                found.extend(self.wall(solid));
            });
        }
        found.into_iter().collect()
    }
    /// Only the part near the fight, and nothing for a box without any room in it.
    fn wall(&self, solid: &Box3) -> Option<Wall> {
        let (low, high) = (self.away(solid.low), self.away(solid.high));
        let cut = |p: V3| {
            let near = |p: i64| p.clamp(-CUT, CUT);
            v(near(p.x), near(p.y), near(p.z))
        };
        let low_corner = cut(v(self.fine(-high.0), self.up(solid.low.y), self.fine(low.1)));
        let high_corner = cut(v(self.fine(-low.0), self.up(solid.high.y), self.fine(high.1)));
        let room = high_corner - low_corner;
        (room.x > 0 && room.y > 0 && room.z > 0).then_some(Wall { low: low_corner, high: high_corner })
    }
    /// The angle of a fight for a turn of the world.
    pub fn angle(looks: u16) -> i64 {
        turn(-(i64::from(looks) * TURN + WHOLE / 2).div_euclid(WHOLE), 0)
    }
    /// The turn of the world for an angle of a fight.
    pub fn looks(angle: i64) -> u16 {
        ((-angle * WHOLE + TURN / 2).div_euclid(TURN)).rem_euclid(WHOLE) as u16
    }
}
