//! Game in the wild: deer, boar and hares to hunt with a bow, and what lives in one country only: grey geese in the
//! marsh, goats in the hills, stags in the great wood, a lost flock and wild horses.
//!
//! An animal has a home and wanders around it on a path that depends only on the seed and
//! the step, so it costs nothing while nobody is near. What has to be remembered is who was
//! scared off, who was hit and who is gone for a while. Its ways go round what stands (see
//! `way`); where it would live may be built over, and then it lives beside that, or is gone.

use crate::way::{self, Land, Spot, Ways};
use ff_base::{wire_struct, Bad, Pos, Reader, Wire, STEPS_PER_SECOND};
use ff_content::Content;
use std::collections::BTreeMap;

/// The kinds, in the order of their numbers. Their numbers are in the balance (`wild_...`). Wolves and hounds are
/// counted with them, but have ways of their own.
pub const KINDS: [&str; ff_api::GAME_KINDS as usize] =
    ["deer", "boar", "hare", "wolf", "hound", "goose", "goat", "stag", "sheep", "horse"];
pub const GOOSE: u8 = 5;
pub const GOAT: u8 = 6;
pub const STAG: u8 = 7;
pub const SHEEP: u8 = 8;
pub const HORSE: u8 = 9;
/// What lives in one country only is numbered from here on.
pub const LOCALS: u16 = 10_000;
/// Geese that are startled fly this high, and rise and come down over this part of the way.
const FLY_MM: i64 = 7000;
const RISE: u64 = 4;
/// Which kind the animal with a number is: the numbers go round through this list.
const MIX: [u8; 5] = [0, 0, 1, 2, 2];
/// One leg of a wander: walking for the first part, grazing for the rest.
const LEG: u64 = 10 * STEPS_PER_SECOND;
const WALK: u64 = 6 * STEPS_PER_SECOND;
/// How far from home it wanders, each way.
const ROAM_MM: i64 = 6000;
/// After a flight it stands this long, then walks home.
const CALM: u64 = 8 * STEPS_PER_SECOND;
const HOMEWARD_MM_PER_S: u64 = 1500;
/// How far a home or a resting place gives way to what was built on it.
const HOME_GIVES_MM: i32 = 12_000;
const REST_GIVES_MM: i32 = 3000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Kind {
    pub hits: u8,
    pub meat: u32,
    pub hide: u32,
    pub run_mm_per_s: u64,
    /// How far off it notices somebody, in percent of what the others do, and how far it runs.
    pub wary_pct: u64,
    pub flee_mm: u64,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct WildRules {
    /// Steps of `Pos` in one millimetre of the land. All lengths and speeds here are in steps already.
    pub scale: i32,
    pub animals: u16,
    pub kinds: [Option<Kind>; KINDS.len()],
    pub respawn_steps: u64,
    /// How near somebody may come who stands, walks or runs.
    pub wary_still_mm: u64,
    pub wary_walk_mm: u64,
    pub wary_run_mm: u64,
}

impl WildRules {
    /// For land of this scale. A content without the numbers has no game.
    pub fn new(content: &Content, scale: i32) -> Self {
        let far = |mm: u64| mm * scale as u64;
        let n = |id: &str| content.balance.get(id).map_or(0, |v| (*v).clamp(0, 1_000_000) as u64);
        let kind = |name: &str| {
            let get = |what: &str| n(&format!("wild_{name}_{what}"));
            let hits = get("hits").min(255) as u8;
            (hits > 0).then(|| Kind {
                hits,
                meat: get("meat") as u32,
                hide: get("hide") as u32,
                run_mm_per_s: far(get("run_mm_per_s").max(1)),
                wary_pct: Some(get("wary_pct")).filter(|p| *p > 0).unwrap_or(100),
                flee_mm: far(Some(get("flee_mm")).filter(|f| *f > 0).unwrap_or(n("wild_flee_mm"))),
            })
        };
        Self {
            scale,
            animals: n("wild_animals").min(1000) as u16,
            kinds: KINDS.map(kind),
            respawn_steps: n("wild_respawn_seconds") * STEPS_PER_SECOND,
            wary_still_mm: far(n("wild_wary_still_mm")),
            wary_walk_mm: far(n("wild_wary_walk_mm")),
            wary_run_mm: far(n("wild_wary_run_mm")),
        }
    }
}

wire_struct! {
    /// A flight from one place to another, and when it began.
    #[derive(Copy)]
    pub struct Scare { pub fx: i32, pub fz: i32, pub tx: i32, pub tz: i32, pub at: u64 }
}

/// What the game did that the world has to act on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shot {
    Hit,
    Killed { meat: u32, hide: u32 },
}

/// How one animal is at a step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Seen {
    pub id: u16,
    pub kind: u8,
    pub x: i32,
    pub z: i32,
    pub fleeing: bool,
    /// How high above the ground.
    pub up: i32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Wild {
    rules: WildRules,
    seed: u64,
    /// Made from the seed and the map, not saved.
    homes: Vec<Spot>,
    /// The kind and the home of what lives in one country only.
    locals: Vec<(u8, Spot)>,
    gone: BTreeMap<u16, u64>,
    hurt: BTreeMap<u16, u8>,
    scares: BTreeMap<u16, Scare>,
    ways: Ways,
}

/// A number that looks like chance, the same for the same three.
pub fn mix(a: u64, b: u64, c: u64) -> u64 {
    let mut z = a ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ c.wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn length(x: i64, z: i64) -> u64 {
    Pos::new(0, 0, 0).distance(Pos::new(x as i32, 0, z as i32))
}

impl Wild {
    pub fn new(rules: WildRules, seed: u64, homes: Vec<Spot>, locals: Vec<(u8, Spot)>) -> Self {
        let (gone, hurt, scares) = Default::default();
        Self { rules, seed, homes, locals, gone, hurt, scares, ways: Ways::default() }
    }

    pub fn rules(&self) -> &WildRules {
        &self.rules
    }

    /// A length in millimetres of the land, in steps.
    fn far(&self, mm: i32) -> i32 {
        mm * self.rules.scale
    }

    pub fn kind(&self, id: u16) -> u8 {
        let local = id.checked_sub(LOCALS).and_then(|n| self.locals.get(usize::from(n)));
        local.map_or(MIX[usize::from(id) % MIX.len()], |l| l.0)
    }

    fn home(&self, id: u16) -> Option<Spot> {
        match id.checked_sub(LOCALS) {
            Some(n) => self.locals.get(usize::from(n)).map(|l| l.1),
            None => self.homes.get(usize::from(id)).copied(),
        }
    }

    /// The numbers and homes of all there are.
    fn homes(&self) -> impl Iterator<Item = (u16, Spot)> + '_ {
        let locals = self.locals.iter().enumerate().map(|(n, l)| (LOCALS + n as u16, l.1));
        self.homes.iter().enumerate().map(|(n, h)| (n as u16, *h)).chain(locals)
    }

    /// The way of a flight. Geese go straight over everything.
    fn flight(&self, land: Land, id: u16, from: Spot, to: Spot) -> Vec<Spot> {
        if self.kind(id) == GOOSE {
            return vec![from, to];
        }
        self.way(land, from, to)
    }

    /// A way for this animal. When nothing leads there any more it stays where it starts,
    /// never through a wall.
    fn way(&self, land: Land, from: Spot, to: Spot) -> Vec<Spot> {
        self.ways.find(land, from, to).unwrap_or_else(|| vec![from])
    }

    /// Where it rests between two legs of its wander: a place it can get to from home.
    fn waypoint(&self, land: Land, id: u16, leg: u64, home: Spot) -> Spot {
        let r = mix(self.seed, u64::from(id) + 1, leg);
        let span = 2 * ROAM_MM as u64 + 1;
        let off = |r: u64| ((r % span) as i64 - ROAM_MM) * i64::from(self.rules.scale);
        let at = |home: i32, off: i64| (i64::from(home) + off).clamp(i32::MIN.into(), i32::MAX.into()) as i32;
        let spot = (at(home.0, off(r)), at(home.1, off(r >> 32)));
        let spot = way::free_near(land, spot, self.far(REST_GIVES_MM));
        spot.filter(|s| self.ways.find(land, home, *s).is_some()).unwrap_or(home)
    }

    fn wander(&self, land: Land, id: u16, step: u64, home: Spot) -> Spot {
        let t = step + u64::from(id) * 97;
        let (leg, part) = (t / LEG, t % LEG);
        let (from, to) = (self.waypoint(land, id, leg, home), self.waypoint(land, id, leg + 1, home));
        let path = self.ways.find(land, from, to).unwrap_or_else(|| {
            // Too far round for one search: by way of home, to which both have a way.
            let mut path = self.way(land, from, home);
            path.extend(self.way(land, home, to));
            path
        });
        way::along(&path, part, WALK)
    }

    /// Where it is at a step, whether it is running, and how high it flies. `None` if there is no room for it.
    fn place(&self, land: Land, id: u16, step: u64) -> Option<(Spot, bool, i32)> {
        let raw = self.home(id)?;
        let home = way::free_near(land, raw, self.far(HOME_GIVES_MM))?;
        if let Some(s) = self.scares.get(&id) {
            let (from, to) = ((s.fx, s.fz), (s.tx, s.tz));
            let t = step.saturating_sub(s.at);
            let run = self.run_steps(id, s);
            if t < run {
                let part = (t.min(run - t) * RISE).min(run) as i64;
                let up = if self.kind(id) == GOOSE {
                    (FLY_MM * i64::from(self.rules.scale) * part / run as i64) as i32
                } else {
                    0
                };
                return Some((way::along(&self.flight(land, id, from, to), t, run), true, up));
            }
            let back = self.back_steps(raw, s);
            if t < run + CALM {
                return Some((to, false, 0));
            }
            if t < run + CALM + back {
                // To where the wander will be when it arrives.
                let joins = self.wander(land, id, s.at + run + CALM + back, home);
                return Some((way::along(&self.way(land, to, joins), t - run - CALM, back), false, 0));
            }
        }
        Some((self.wander(land, id, step, home), false, 0))
    }

    /// How long the walk back after a flight takes. From the home on the map, so that it
    /// does not change with what is built.
    fn back_steps(&self, home: Spot, s: &Scare) -> u64 {
        let far = length(i64::from(s.tx) - i64::from(home.0), i64::from(s.tz) - i64::from(home.1));
        (far * STEPS_PER_SECOND / (HOMEWARD_MM_PER_S * self.rules.scale as u64)).max(1)
    }

    fn run_steps(&self, id: u16, s: &Scare) -> u64 {
        let speed = self.rules.kinds[usize::from(self.kind(id))].map_or(1, |k| k.run_mm_per_s);
        length(i64::from(s.tx) - i64::from(s.fx), i64::from(s.tz) - i64::from(s.fz)) * STEPS_PER_SECOND / speed
    }

    /// The animal at a step, unless it is gone for now.
    pub fn look(&self, land: Land, id: u16, step: u64) -> Option<Seen> {
        let kind = self.kind(id);
        self.rules.kinds[usize::from(kind)]?;
        if self.gone.get(&id).is_some_and(|back| step < *back) {
            return None;
        }
        let ((x, z), fleeing, up) = self.place(land, id, step)?;
        Some(Seen { id, kind, x, z, fleeing, up })
    }

    pub fn all<'a>(&'a self, land: Land<'a>, step: u64) -> impl Iterator<Item = Seen> + 'a {
        self.homes().filter_map(move |(id, _)| self.look(land, id, step))
    }

    /// Those that may be within `reach` of one of the places. The ways of the others are
    /// not looked for, so a large world costs no more than what is near somebody.
    pub fn near<'a>(
        &'a self,
        land: Land<'a>,
        step: u64,
        places: &'a [Spot],
        reach: u64,
    ) -> impl Iterator<Item = Seen> + 'a {
        let strays = reach.saturating_add((2 * ROAM_MM as u64 + 2 * HOME_GIVES_MM as u64) * self.rules.scale as u64);
        let may = move |(id, home): &(u16, Spot)| {
            let close =
                |p: &Spot| length(i64::from(p.0) - i64::from(home.0), i64::from(p.1) - i64::from(home.1)) <= strays;
            // One that was chased may be anywhere.
            self.scares.contains_key(id) || places.iter().any(close)
        };
        self.homes().filter(may).filter_map(move |(id, _)| self.look(land, id, step))
    }

    /// Sends an animal away from a place. `fit` says where it may run.
    pub fn scare(&mut self, land: Land, id: u16, step: u64, away_from: (i32, i32), fit: impl Fn(i32, i32) -> bool) {
        let Some(seen) = self.look(land, id, step) else { return };
        self.run_off(land, id, step, (seen.x, seen.z), away_from, fit);
    }

    /// The same for one that is at `from` just now, wherever its wander would have it.
    pub fn run_off(
        &mut self,
        land: Land,
        id: u16,
        step: u64,
        from: (i32, i32),
        away_from: (i32, i32),
        fit: impl Fn(i32, i32) -> bool,
    ) {
        let (mut dx, dz) = (i64::from(from.0) - i64::from(away_from.0), i64::from(from.1) - i64::from(away_from.1));
        if (dx, dz) == (0, 0) {
            dx = 1;
        }
        let far = length(dx, dz).max(1) as i64;
        let flee = self.rules.kinds[usize::from(self.kind(id))].map_or(0, |k| k.flee_mm) as i64;
        let home = self.home(id).and_then(|h| way::free_near(land, h, self.far(HOME_GIVES_MM)));
        let Some(home) = home else { return };
        // Away if there is a way there, else to the side, else it stays.
        let ways = [(dx, dz), (-dz, dx), (dz, -dx)];
        let to = ways.into_iter().find_map(|(x, z)| {
            let to = ((i64::from(from.0) + x * flee / far) as i32, (i64::from(from.1) + z * flee / far) as i32);
            let to = way::free_near(land, to, self.far(REST_GIVES_MM)).filter(|to| fit(to.0, to.1))?;
            let path = if self.kind(id) == GOOSE { vec![from, to] } else { self.ways.find(land, from, to)? };
            // Not into a place that it could not come back from.
            let back = self.ways.find(land, to, home).is_some();
            (back && way::length(&path) <= 2 * flee as u64).then_some(to)
        });
        let to = to.unwrap_or(from);
        let s = Scare { fx: from.0, fz: from.1, tx: to.0, tz: to.1, at: step };
        self.scares.insert(id, s);
    }

    /// The box of an animal, as an arrow meets it: half its width, and its height, on land of this scale.
    pub fn size(kind: u8, scale: i32) -> (i32, i32) {
        let (half, tall) = match kind {
            0 => (450, 1500),
            1 | 3 => (450, 900),
            4 => (350, 800),
            GOOSE => (250, 700),
            GOAT => (400, 950),
            STAG => (450, 1700),
            SHEEP => (400, 900),
            HORSE => (500, 1700),
            _ => (200, 450),
        };
        (half * scale, tall * scale)
    }

    /// An arrow in an animal that is there.
    pub fn hit(&mut self, land: Land, id: u16, step: u64) -> Option<Shot> {
        let kind = self.rules.kinds[usize::from(self.kind(id))]?;
        self.look(land, id, step)?;
        let hits = self.hurt.get(&id).copied().unwrap_or(0).saturating_add(1);
        if hits < kind.hits {
            self.hurt.insert(id, hits);
            return Some(Shot::Hit);
        }
        self.hurt.remove(&id);
        self.scares.remove(&id);
        self.gone.insert(id, step + self.rules.respawn_steps);
        Some(Shot::Killed { meat: kind.meat, hide: kind.hide })
    }

    /// It is somebody's now, or has gone off by itself, and is back in the wild at a step.
    pub fn away_until(&mut self, id: u16, back: u64) {
        self.hurt.remove(&id);
        self.scares.remove(&id);
        self.gone.insert(id, back);
    }

    /// One that stands at `from`, wherever its wander would have it, stays there for a moment and walks home. False
    /// when there is no way.
    pub fn walk_home(&mut self, land: Land, id: u16, step: u64, from: Spot) -> bool {
        let home = self.home(id).and_then(|h| way::free_near(land, h, self.far(HOME_GIVES_MM)));
        if home.is_none_or(|h| self.ways.find(land, from, h).is_none()) {
            return false;
        }
        self.scares.insert(id, Scare { fx: from.0, fz: from.1, tx: from.0, tz: from.1, at: step });
        true
    }

    /// Forgets what is over.
    pub fn tidy(&mut self, step: u64) {
        self.gone.retain(|_, back| step < *back);
        let over: Vec<u16> = self
            .scares
            .iter()
            .filter(|(id, s)| {
                let back = self.home(**id).map_or(0, |home| self.back_steps(home, s));
                step >= s.at + self.run_steps(**id, s) + CALM + back
            })
            .map(|(id, _)| *id)
            .collect();
        over.iter().for_each(|id| _ = self.scares.remove(id));
    }

    /// Nothing to remember.
    pub fn is_quiet(&self) -> bool {
        self.gone.is_empty() && self.hurt.is_empty() && self.scares.is_empty()
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        self.gone.put(out);
        self.hurt.put(out);
        self.scares.put(out);
    }

    /// Takes over what a save remembers. Bytes may come from a damaged file.
    pub fn read(mut self, step: u64, r: &mut Reader) -> Result<Self, Bad> {
        self.gone = Wire::get(r)?;
        self.hurt = Wire::get(r)?;
        self.scares = Wire::get(r)?;
        let far = |v: i32| v.unsigned_abs() > 100_000_000;
        // A flight longer than any the game makes would have every look at it search for ages.
        let longest = way::LONGEST_MM * self.rules.scale as u64;
        let long = |s: &Scare| length(i64::from(s.tx) - i64::from(s.fx), i64::from(s.tz) - i64::from(s.fz));
        let wrong = |s: &Scare| s.at > step || [s.fx, s.fz, s.tx, s.tz].into_iter().any(far) || long(s) > longest;
        if self.scares.values().any(wrong) {
            return Err(Bad::Value);
        }
        // The balance may have fewer animals today than when this was saved.
        let (many, locals) = (self.homes.len(), self.locals.len());
        let is = |id: u16| usize::from(id) < many || id >= LOCALS && usize::from(id - LOCALS) < locals;
        self.gone.retain(|id, _| is(*id));
        self.hurt.retain(|id, _| is(*id));
        // Homes move when the map or the balance changes. From a flight that ended too far away it would not get home.
        // Flights of this game end where a way home was found, or on the way there, so none of those is dropped.
        let flee = self.rules.kinds.iter().flatten().map(|k| k.flee_mm).max().unwrap_or(0);
        let farthest = longest + 2 * flee + 2 * self.far(HOME_GIVES_MM) as u64;
        let mut scares = std::mem::take(&mut self.scares);
        scares.retain(|id, s| {
            let off = |h: Spot| length(i64::from(s.tx) - i64::from(h.0), i64::from(s.tz) - i64::from(h.1));
            self.home(*id).is_some_and(|h| off(h) <= farthest)
        });
        self.scares = scares;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Flat;

    impl ff_api::Ground for Flat {
        fn height(&self, _: i32, _: i32) -> i32 {
            0
        }
        fn inside(&self, _: i32, _: i32) -> bool {
            true
        }
    }

    const OPEN: Land = Land { ground: &Flat, solids: &() };

    fn wild() -> Wild {
        let kind = Kind { hits: 2, meat: 4, hide: 2, run_mm_per_s: 8000, wary_pct: 100, flee_mm: 30_000 };
        let rules = WildRules {
            scale: 1,
            animals: 5,
            kinds: [Some(kind); KINDS.len()],
            respawn_steps: 600,
            ..WildRules::default()
        };
        Wild::new(rules, 7, vec![(0, 0); 5], vec![(GOOSE, (0, 0))])
    }

    #[test]
    fn it_wanders_near_home_without_jumps() {
        let w = wild();
        let mut last = w.look(OPEN, 0, 0).unwrap();
        for step in 1..5000 {
            let now = w.look(OPEN, 0, step).unwrap();
            assert!(now.x.abs() <= ROAM_MM as i32 && now.z.abs() <= ROAM_MM as i32);
            assert!((now.x - last.x).abs() < 100 && (now.z - last.z).abs() < 100, "{step}");
            last = now;
        }
    }

    #[test]
    fn a_scare_sends_it_away_and_it_comes_back() {
        let mut w = wild();
        let before = w.look(OPEN, 0, 100).unwrap();
        w.scare(OPEN, 0, 100, (before.x - 1000, before.z), |_, _| true);
        let mut last = before;
        for step in 101..5000 {
            let now = w.look(OPEN, 0, step).unwrap();
            assert!((now.x - last.x).abs() < 250 && (now.z - last.z).abs() < 250, "{step}");
            last = now;
        }
        assert!(w.look(OPEN, 0, 400).unwrap().x - before.x > 20_000);
        w.tidy(5000);
        assert!(w.is_quiet());
    }

    #[test]
    fn a_flight_from_an_old_save_far_from_its_home_is_forgotten() {
        let mut w = wild();
        w.scare(OPEN, 0, 100, (-9000, 0), |_, _| true);
        let mut bytes = vec![];
        w.write(&mut bytes);
        assert!(!wild().read(110, &mut Reader::new(&bytes)).unwrap().is_quiet());
        let moved =
            Wild::new(w.rules.clone(), 7, vec![(900_000, 0); 5], vec![]).read(110, &mut Reader::new(&bytes)).unwrap();
        assert!(moved.is_quiet());
        // Chased on and on, as far as it goes: that one is kept.
        for n in 1..40 {
            let at = w.look(OPEN, 0, n * 300).unwrap();
            w.scare(OPEN, 0, n * 300, (at.x - 1000, at.z), |_, _| true);
        }
        assert!(w.look(OPEN, 0, 39 * 300).unwrap().x > 200_000);
        let mut bytes = vec![];
        w.write(&mut bytes);
        assert_eq!(wild().read(39 * 300, &mut Reader::new(&bytes)).unwrap(), w);
    }

    #[test]
    fn two_arrows_and_it_is_gone_for_a_while() {
        let mut w = wild();
        assert_eq!(w.hit(OPEN, 0, 10), Some(Shot::Hit));
        assert_eq!(w.hit(OPEN, 0, 70), Some(Shot::Killed { meat: 4, hide: 2 }));
        assert_eq!((w.look(OPEN, 0, 71), w.hit(OPEN, 0, 71)), (None, None));
        let mut bytes = vec![];
        w.write(&mut bytes);
        assert_eq!(wild().read(70, &mut Reader::new(&bytes)).unwrap(), w);
        assert!(w.look(OPEN, 0, 670).is_some());
    }

    #[test]
    fn it_walks_round_what_is_built_and_never_through_it() {
        struct Yard(Vec<ff_api::Box3>);
        impl ff_api::Solids for Yard {
            fn solids(&self, area: &ff_api::Box3, each: &mut dyn FnMut(&ff_api::Box3)) {
                self.0.iter().filter(|b| b.overlaps(area)).for_each(each);
            }
        }
        let wall = |x0, z0, x1, z1| ff_api::Box3 { low: Pos::new(x0, 0, z0), high: Pos::new(x1, 3000, z1) };
        // Walls across its ground, a block on its home, and a long wall in the way of a flight.
        let yard = Yard(vec![
            wall(2000, -5000, 2200, 5000),
            wall(-5000, 2500, 0, 2700),
            wall(-800, -800, 800, 800),
            wall(10_000, -8000, 10_200, 8000),
        ]);
        let land = Land { ground: &Flat, solids: &yard };
        let mut w = wild();
        let out = |s: Seen| !yard.0.iter().any(|b| s.x > b.low.x && s.x < b.high.x && s.z > b.low.z && s.z < b.high.z);
        let mut last = w.look(land, 0, 0).unwrap();
        for step in 1..6000 {
            if step == 3000 {
                w.scare(land, 0, step - 1, (last.x - 1000, last.z), |_, _| true);
            }
            let now = w.look(land, 0, step).unwrap();
            assert!(out(now), "{step}: {now:?}");
            assert!((now.x - last.x).abs() < 700 && (now.z - last.z).abs() < 700, "{step}: {last:?} {now:?}");
            last = now;
        }
        // A wall across the whole land after a flight: it waits on its side.
        let mut w = wild();
        let start = w.look(OPEN, 0, 100).unwrap();
        w.scare(OPEN, 0, 100, (start.x - 1000, start.z), |_, _| true);
        let line = Yard(vec![wall(15_000, -60_000, 15_200, 60_000)]);
        let land = Land { ground: &Flat, solids: &line };
        for step in 400..700 {
            assert!(w.look(land, 0, step).unwrap().x >= 15_200, "{step}");
        }
        // Built over far around: it is gone, and nothing else happens.
        let all = Yard(vec![wall(-20_000, -20_000, 20_000, 20_000)]);
        assert_eq!(w.look(Land { ground: &Flat, solids: &all }, 0, 100), None);
    }
}
