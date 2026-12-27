//! What a blow leaves behind besides lost health: bleeding, broken arms and legs, a dizzy head; and how somebody with
//! a bad leg walks. Which treatment ends what is in `content/source/treatments.json`, all numbers are `wound_*` in
//! `content/source/fights.json`.
//!
//! Nothing here is left to chance: the same blow always does the same. Bleeding never takes the last of a life, and
//! only the worst wound of a body bleeds, so one cut more is never the beginning of the end. Only players have wounds:
//! guards are clockwork.

use crate::fights::{Fights, Hurt, LEGS};
use crate::guards::is_guard;
use crate::World;
use ff_api::PlayerId;
use ff_base::{wire_struct, STEPS_PER_SECOND};
use ff_combat::{Fighter, FISTS, PARTS_OF_BODY};
use ff_content::Treatment;

/// The first arm. Before it come head, chest and belly.
pub(crate) const LIMBS_FROM: usize = 3;
const HEAD: usize = 0;

/// How a part bleeds.
pub const BLEEDS: u8 = 1;
pub const BLEEDS_HEAVILY: u8 = 2;
/// How the bone of an arm or leg is.
pub const BROKEN: u8 = 1;
pub const SPLINTED: u8 = 2;

wire_struct! {
    /// The wounds of somebody who has some.
    pub struct Wounds {
        /// For each part of the body: 0, `BLEEDS` or `BLEEDS_HEAVILY`.
        pub bleeds: Vec<u8>,
        /// For each part of the body: 0, `BROKEN` or `SPLINTED`.
        pub bones: Vec<u8>,
        /// Dizzy until this step.
        pub dizzy: u64,
        /// Feels no pain in the legs until this step.
        pub numb: u64,
    }
}

impl Default for Wounds {
    fn default() -> Self {
        let none = vec![0; PARTS_OF_BODY.len()];
        Self { bleeds: none.clone(), bones: none, dizzy: 0, numb: 0 }
    }
}

impl Wounds {
    pub fn bleeding(&self) -> bool {
        self.bleeds.iter().any(|b| *b > 0)
    }
    /// Does something here wait for a treatment?
    pub(crate) fn open(&self) -> bool {
        self.bleeding() || self.bones.contains(&BROKEN)
    }
    /// Rest at home closes every cut and sets every bone.
    pub(crate) fn rest(&mut self) {
        self.bleeds.fill(0);
        self.bones.iter_mut().filter(|b| **b == BROKEN).for_each(|b| *b = SPLINTED);
    }
    /// A bone whose limb is whole again needs no splint.
    pub(crate) fn mend(&mut self, whole: impl Fn(usize) -> bool) {
        let mended = |(i, b): &(usize, &mut u8)| **b == SPLINTED && whole(*i);
        self.bones.iter_mut().enumerate().filter(mended).for_each(|(_, b)| *b = 0);
    }
    fn over(&self, step: u64) -> bool {
        !self.open() && !self.bones.contains(&SPLINTED) && self.dizzy <= step && self.numb <= step
    }
    /// Bytes may come from a damaged file.
    pub(crate) fn possible(&self, step: u64) -> bool {
        let soon = step.saturating_add(3600 * STEPS_PER_SECOND);
        self.bleeds.len() == PARTS_OF_BODY.len()
            && self.bones.len() == PARTS_OF_BODY.len()
            && self.bleeds.iter().all(|b| *b <= BLEEDS_HEAVILY)
            && self.bones.iter().all(|b| *b <= SPLINTED)
            && self.bones[..LIMBS_FROM].iter().all(|b| *b == 0)
            && self.dizzy.max(self.numb) <= soon
    }
}

/// How somebody walks outside a fight.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Gait {
    /// In percent of their usual speed.
    pub pct: u32,
    pub runs: bool,
}

impl Default for Gait {
    fn default() -> Self {
        Self { pct: 100, runs: true }
    }
}

/// With what somebody was hurt.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Edge {
    /// Blades, points, teeth and tusks: they make a wound that bleeds.
    Sharp,
    /// Maces, fists and the ground: they break bones.
    Blunt,
}

impl Fights {
    /// The wounds of this player, if there are any.
    pub fn wounds(&self, player: PlayerId) -> Option<&Wounds> {
        self.wounds.get(&player)
    }

    pub(crate) fn edge(&self, weapon: u8) -> Edge {
        let blunt = self.rules.weapons.get(usize::from(weapon)).is_some_and(|w| w.blunt > 0);
        if blunt || weapon == FISTS {
            Edge::Blunt
        } else {
            Edge::Sharp
        }
    }

    /// The wounds as they would be after that treatment.
    pub(crate) fn dressed(&self, id: PlayerId, t: &Treatment, part: usize, step: u64) -> Wounds {
        let mut new = self.wounds.get(&id).cloned().unwrap_or_default();
        for i in (0..PARTS_OF_BODY.len()).filter(|i| t.all_parts || *i == part) {
            if new.bleeds[i] <= t.stops {
                new.bleeds[i] = 0;
            }
            if t.sets_bone && new.bones[i] == BROKEN {
                new.bones[i] = SPLINTED;
            }
        }
        if t.numbs_s > 0 {
            new.numb = step + u64::from(t.numbs_s) * STEPS_PER_SECOND;
        }
        new
    }

    pub(crate) fn set_wounds(&mut self, id: PlayerId, new: Wounds, step: u64) {
        if new.over(step) {
            self.wounds.remove(&id);
        } else {
            self.wounds.insert(id, new);
        }
    }

    /// Takes a second's blood from all who bleed.
    fn bleed(&mut self, [light, heavy]: [i64; 2], least: i64) {
        for (id, wounds) in &self.wounds {
            let takes = match wounds.bleeds.iter().max() {
                Some(&BLEEDS) => light,
                Some(&BLEEDS_HEAVILY) => heavy,
                _ => continue,
            };
            let Some(hurt) = self.hurt.get_mut(id).filter(|h| h.life > least) else { continue };
            if self.fallen.contains_key(id) {
                continue;
            }
            hurt.life = (hurt.life - takes).max(least);
            let at = self.groups.iter_mut().find_map(|g| Some((g.who.binary_search(id).ok()?, g)));
            if let Some((i, g)) = at {
                g.fight.fighters[i].life = hurt.life;
            }
        }
    }
}

impl World {
    /// So many hundredths of a point are this percentage of a whole life. 0 or nothing in the content: never.
    fn wound_from(&self, id: &str) -> i64 {
        match self.number(id, 0) {
            0 => i64::MAX,
            pct => self.fights.rules.life.saturating_mul(pct as i64),
        }
    }

    /// What a blow that took `damage` from this part leaves behind. Comes after `wound` and before `note`.
    pub(crate) fn harm(&mut self, who: PlayerId, f: &mut Fighter, part: usize, damage: i64, edge: Edge) {
        if is_guard(who) || !f.alive || damage <= 0 || part >= PARTS_OF_BODY.len() {
            return;
        }
        let limb = part >= LIMBS_FROM;
        let mut wounds = self.fights.wounds.get(&who).cloned().unwrap_or_default();
        if edge == Edge::Sharp {
            // no strap goes round a neck or a belly, so nothing there bleeds as heavily as that
            let deep = if limb && damage >= self.wound_from("wound_heavy_from_pct") {
                BLEEDS_HEAVILY
            } else {
                u8::from(damage >= self.wound_from("wound_bleeds_from_pct"))
            };
            wounds.bleeds[part] = wounds.bleeds[part].max(deep);
        }
        // Worlds with the content of an older day know of no broken bones.
        let breaks = self.wound_from("wound_breaks_from_pct");
        if limb && breaks < i64::MAX && (f.health[part] == 0 || edge == Edge::Blunt && damage >= breaks) {
            wounds.bones[part] = BROKEN;
            f.health[part] = 0;
        }
        // Whoever is dizzy already isn't for any longer.
        if part == HEAD && wounds.dizzy <= self.step && damage >= self.wound_from("wound_dizzy_from_pct") {
            wounds.dizzy = self.step + self.number("wound_dizzy_s", 0) * STEPS_PER_SECOND;
        }
        self.fights.set_wounds(who, wounds, self.step);
    }

    /// Once a second.
    pub(crate) fn bleed(&mut self) {
        let step = self.step;
        self.fights.wounds.retain(|_, w| !w.over(step));
        let takes = ["wound_bleed_per_s_milli", "wound_heavy_per_s_milli"].map(|id| self.number(id, 0) as i64);
        // life is counted in thousandths of a point
        let least = self.fights.rules.life * 10 * self.number("wound_bleed_least_pct", 10) as i64;
        self.fights.bleed(takes, least);
    }

    /// Does this leg hold its owner back? `None`: no.
    pub fn limps(&self, who: PlayerId, leg: usize) -> Option<Gait> {
        let hurt: &Hurt = self.fights.hurt(who)?;
        let wounds = self.fights.wounds.get(&who);
        if wounds.is_some_and(|w| w.numb > self.step) {
            return None;
        }
        let pct = |id| self.number(id, 100).min(100) as u32;
        // hundredths of a point against percent of the whole
        let bad = hurt.parts[leg] < self.fights.rules.health[leg] * self.number("wound_bad_leg_pct", 0) as i64;
        match wounds.map_or(0, |w| w.bones[leg]) {
            BROKEN => Some(Gait { pct: pct("wound_limp_broken_pct"), runs: false }),
            _ if bad => Some(Gait { pct: pct("wound_limp_bad_pct"), runs: false }),
            SPLINTED => Some(Gait { pct: pct("wound_limp_splint_pct"), runs: true }),
            _ => None,
        }
    }

    /// How this player walks: as the worse leg lets them.
    pub fn gait(&self, who: PlayerId) -> Gait {
        let legs = LEGS.into_iter().filter_map(|leg| self.limps(who, leg));
        legs.fold(Gait::default(), |a, b| Gait { pct: a.pct.min(b.pct), runs: a.runs && b.runs })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_api::{Arrival, Axis, Command, PlayerCommand, Refusal, ServerCommand, Size, TeamId, TripId};
    use ff_base::Pos;
    use ff_combat::{maths, wound};
    use ff_content::Content;
    use ff_terrain::{Map, Pack, Place};
    use std::sync::Arc;

    const SWORD: Option<u8> = Some(0);
    const MACE: Option<u8> = Some(2);
    const CHEST: usize = 1;
    const ARM: usize = 3;
    const LEG: usize = LEGS[0];

    /// Ada and Bo of two teams, at home, or on an expedition with ten of every treatment.
    fn two(out: bool) -> (World, [PlayerId; 2]) {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data");
        let content = Arc::new(Content::load(&folder).unwrap());
        let mut map = Map::test_map(&content);
        if out {
            let mut pack = Pack::read(&map.to_pack()).unwrap();
            pack.places.extend(["entrance", "exit"].map(|kind| Place { kind: kind.into(), x: 0, z: 0 }));
            map = Map::from_pack(&content, &pack.write()).unwrap();
        }
        let mut w = World::new(content, Arc::new(map), 7).unwrap();
        let server = |w: &mut World, command| w.apply(&Command::Server { command }).unwrap();
        server(&mut w, ServerCommand::Started { epoch: 1 });
        if out {
            server(&mut w, ServerCommand::OpenRound { size: Size::Duo {} });
        }
        let both = [("Ada", 0), ("Bo", 1)]
            .map(|(name, team)| server(&mut w, ServerCommand::Join { name: name.into(), team: TeamId(team) }).unwrap());
        for (n, player) in (1..).zip(both) {
            if out {
                let trip = TripId { home: 1, epoch: 1, counter: n };
                let goods = w.content.treatments.iter().map(|t| (t.item, 10)).collect();
                server(&mut w, ServerCommand::Admit { group: vec![Arrival { player, trip, goods }] });
            }
        }
        (w, both)
    }

    /// Ada's weapon takes this percentage of a whole life from a part of Bo.
    fn blow(w: &mut World, [ada, bo]: [PlayerId; 2], part: usize, pct: i64, weapon: Option<u8>) {
        let (place, mut struck) = w.meet(bo).unwrap();
        let damage = w.fights.rules.life * pct;
        let died = wound(&w.fights.rules, &mut struck, part, damage, maths::v(0, 0, 0));
        w.blow_done((ada, bo, Pos::default()), (place, struck), (part, damage, died), weapon);
    }

    fn run(w: &mut World, seconds: u64) {
        (0..seconds * STEPS_PER_SECOND).for_each(|_| w.advance());
    }

    /// In thousandths of a point.
    fn life(w: &World, who: PlayerId) -> i64 {
        w.fights.hurt(who).map_or(w.fights.rules.life * 1000, |h| h.life)
    }

    fn treat(w: &mut World, who: PlayerId, id: &str, part: usize) -> Result<(), Refusal> {
        let item = w.content.find_item(id).unwrap();
        let command = PlayerCommand::Treat { item, part: part as u8 };
        w.apply(&Command::Player { player: who, command })?;
        let seconds = w.content.treatment(item).unwrap().seconds;
        run(w, u64::from(seconds) + 1);
        assert!(w.tending(who).is_none());
        Ok(())
    }

    /// How far somebody comes in a second, and whether the world has them running.
    fn strides(w: &mut World, who: PlayerId) -> (i64, bool) {
        let go = |forward, sprint| PlayerCommand::Move {
            right: Axis::new(0),
            forward: Axis::new(forward),
            turn: 0,
            jump: false,
            sprint,
        };
        w.apply(&Command::Player { player: who, command: go(127, true) }).unwrap();
        w.advance();
        let from = w.players.get(who).unwrap().pos;
        run(w, 1);
        let p = w.players.get(who).unwrap();
        let (far, runs) = (i64::from(p.pos.z - from.z), p.input.sprint);
        w.apply(&Command::Player { player: who, command: go(0, false) }).unwrap();
        w.advance();
        (far, runs)
    }

    #[test]
    fn a_cut_bleeds_until_it_is_bandaged_and_kills_nobody() {
        let (mut w, both @ [ada, bo]) = two(true);
        blow(&mut w, both, CHEST, 11, SWORD);
        assert!(w.fights.wounds(bo).is_none(), "a scratch");
        blow(&mut w, both, CHEST, 24, SWORD);
        assert_eq!(w.fights.wounds(bo).unwrap().bleeds[CHEST], BLEEDS);
        let before = life(&w, bo);
        // far longer than rest takes to begin: out here it stops no blood
        run(&mut w, 20);
        assert_eq!(before - life(&w, bo), 20 * 200);
        // more cuts don't bleed faster, unless one is worse
        blow(&mut w, both, 2, 12, SWORD);
        let before = life(&w, bo);
        run(&mut w, 10);
        assert_eq!(before - life(&w, bo), 10 * 200);
        assert!(treat(&mut w, bo, "strong_wine", CHEST).is_ok(), "it gives life and stops nothing");
        assert!(w.fights.wounds(bo).unwrap().bleeding());

        let again = World::from_sections(w.content.clone(), w.map.clone(), &w.sections()).unwrap();
        assert_eq!(again.fights.wounds, w.fights.wounds);
        assert!(again.sections() == w.sections());

        run(&mut w, 600);
        assert_eq!(life(&w, bo), 10_000, "nobody bleeds to death");
        assert!(!w.fights.has_fallen(bo));
        treat(&mut w, bo, "linen_bandage", CHEST).unwrap();
        treat(&mut w, bo, "boiled_bandage", 2).unwrap();
        assert!(w.fights.wounds(bo).is_none());
        assert!(life(&w, bo) > 10_000);
        assert!(w.fights.wounds(ada).is_none() && w.fights.hurt(ada).is_none());
    }

    #[test]
    fn only_a_tourniquet_stops_heavy_bleeding() {
        let (mut w, both @ [_, bo]) = two(true);
        blow(&mut w, both, ARM, 25, SWORD);
        assert_eq!(w.fights.wounds(bo).unwrap().bleeds[ARM], BLEEDS_HEAVILY);
        let before = life(&w, bo);
        run(&mut w, 5);
        assert_eq!(before - life(&w, bo), 5 * 600);
        treat(&mut w, bo, "linen_bandage", ARM).unwrap();
        assert!(w.fights.wounds(bo).unwrap().bleeding());
        assert!(treat(&mut w, bo, "tourniquet", CHEST).is_err());
        treat(&mut w, bo, "tourniquet", ARM).unwrap();
        assert!(w.fights.wounds(bo).is_none());
        // blunt blows and spells draw no blood
        blow(&mut w, both, CHEST, 25, MACE);
        blow(&mut w, both, CHEST, 12, None);
        assert!(w.fights.wounds(bo).is_none());
    }

    #[test]
    fn a_broken_leg_limps_until_it_is_set_and_poppy_lets_it_run() {
        let (mut w, both @ [ada, bo]) = two(true);
        let well = strides(&mut w, ada);
        assert_eq!(strides(&mut w, bo), well);
        assert!(well.1 && well.0 > 6500);
        blow(&mut w, both, LEG, 20, MACE);
        assert_eq!(w.fights.wounds(bo).unwrap().bones[LEG], BROKEN);
        assert_eq!(w.fights.hurt(bo).unwrap().parts[LEG], 0);
        let (far, runs) = strides(&mut w, bo);
        assert!((2300..2500).contains(&far) && !runs, "{far}");
        assert!(strides(&mut w, ada) == well);

        // nothing heals the limb before it is set
        treat(&mut w, bo, "herbal_salve", LEG).unwrap();
        assert_eq!(w.fights.hurt(bo).unwrap().parts[LEG], 0);
        treat(&mut w, bo, "poppy_brew", LEG).unwrap();
        assert_eq!(strides(&mut w, bo), well, "it feels no pain");
        run(&mut w, 90);
        assert!(!strides(&mut w, bo).1, "and then it does");

        treat(&mut w, bo, "splint", LEG).unwrap();
        assert_eq!(w.fights.wounds(bo).unwrap().bones[LEG], SPLINTED);
        let (far, runs) = strides(&mut w, bo);
        assert!(runs && (well.0 * 84 / 100..well.0 * 86 / 100).contains(&far), "{far}");
        // whole again, it needs no splint
        treat(&mut w, bo, "surgeon_kit", CHEST).unwrap();
        assert!(w.fights.wounds(bo).is_none() && w.fights.hurt(bo).is_none());
        assert_eq!(strides(&mut w, bo), well);
    }

    #[test]
    fn a_limb_without_health_is_broken_and_so_is_a_leg_after_a_deep_fall() {
        let (mut w, both @ [ada, bo]) = two(true);
        (0..4).for_each(|_| blow(&mut w, both, ARM, 11, SWORD));
        assert!(w.fights.wounds(bo).is_none());
        (0..2).for_each(|_| blow(&mut w, both, ARM, 11, SWORD));
        assert_eq!(w.fights.wounds(bo).unwrap().bones[ARM], BROKEN);
        assert!(w.gait(bo).runs, "nobody walks on their arms");
        w.lands(ada, 13_000);
        assert!(w.fights.wounds(ada).is_none() && w.fights.hurt(ada).is_some());
        w.lands(ada, 15_000);
        assert_eq!(w.fights.wounds(ada).unwrap().bones[LEGS[1]], BROKEN);
        assert!(!w.fights.wounds(ada).unwrap().bleeding());
    }

    #[test]
    fn a_blow_on_the_head_makes_dizzy_for_a_moment() {
        let (mut w, both @ [_, bo]) = two(true);
        blow(&mut w, both, HEAD, 15, MACE);
        let until = w.fights.wounds(bo).unwrap().dizzy;
        assert_eq!(until, w.step + 4 * STEPS_PER_SECOND);
        run(&mut w, 2);
        blow(&mut w, both, HEAD, 15, MACE);
        assert_eq!(w.fights.wounds(bo).unwrap().dizzy, until, "no longer than from the first");
        run(&mut w, 3);
        assert!(w.fights.wounds(bo).is_none());
    }

    #[test]
    fn rest_at_home_heals_everything() {
        let (mut w, both @ [_, bo]) = two(false);
        blow(&mut w, both, CHEST, 24, SWORD);
        blow(&mut w, both, LEG, 24, MACE);
        blow(&mut w, both, ARM, 24, SWORD);
        run(&mut w, 11);
        let wounds = w.fights.wounds(bo).unwrap();
        assert!(!wounds.bleeding() && wounds.bones[LEG] == SPLINTED);
        run(&mut w, 65);
        assert!(w.fights.wounds(bo).is_none() && w.fights.hurt(bo).is_none());
        assert_eq!(w.gait(bo), Gait::default());
    }

    #[test]
    fn whoever_falls_gets_up_without_wounds() {
        let (mut w, both @ [_, bo]) = two(false);
        (0..4).for_each(|_| blow(&mut w, both, LEG, 25, SWORD));
        assert!(w.fights.has_fallen(bo));
        run(&mut w, 10);
        assert!(!w.fights.has_fallen(bo) && w.fights.wounds(bo).is_none() && w.fights.hurt(bo).is_none());
    }
}
