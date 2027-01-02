//! The tool arm on the back, with a hook, a claw or a drill. Package C of docs/plan/GEAR.md.
//!
//! The arm has a spring of its own: every act takes turns of it, and they come back one by one while it rests. What the
//! claw carries stays where it is kept (a parcel, a heap, a body) and only moves along. A chest is the exception: it is
//! taken down, and what was in it is in the arm until it is set down again.

use super::World;
use crate::commands::Who;
use crate::Piece;
use ff_api::Ground;
use ff_api::OWN_MAKER;
use ff_api::{ArmAct, ArmSign, Audience, BuildKind, EntityId, Event, GearSign, PlayerId, Refusal, SiteChange, Stack};
use ff_api::{CARRIED_MATES, PILES};
use ff_base::{cos, sin, wire_struct, Pos, STEPS_PER_SECOND, UNIT};
use ff_building::Shape;
use ff_content::{Ability, Habit, ItemId, MachineId, Stat, When, Works};

/// The goods that are heads of the arm.
pub const ARM_HEADS: [&str; 3] = ["arm_hook", "arm_claw", "arm_drill"];
/// The heads cross to other worlds as pieces do. What is left of such a piece says which of the two it is.
const HEAD_ON: u16 = 1;
const HEAD_SPARE: u16 = 2;
/// The pull looks at the way so finely, in millimetres: less than half a body is wide.
const SAMPLE_MM: i32 = 200;
/// The pull gives up when the body is farther than this from where the rope has it.
const SLIPPED_MM: u64 = 2000;
/// Who has the feet so far under water is in it.
const WADING_MM: i32 = 400;
/// Between the middle of a body and the near side of a chest that is set down.
const CLEAR_MM: i32 = 700;
/// What the hook sets somebody down on is at most so far below.
const STAND_MM: i32 = 300;
/// A thing that is carried hangs so far behind its owner.
const BEHIND_MM: i32 = 700;

wire_struct! {
    #[derive(Default)]
    pub struct Arm {
        pub head: Option<ItemId>,
        /// The second head, for those with Two Heads.
        pub spare: Option<ItemId>,
        /// Where the hook holds.
        pub hook: Option<Pos>,
        /// Where the pull began.
        pub from: Pos,
        pub holds: Option<EntityId>,
        /// What it drills into, and the step of the next blow, or of being through a chest.
        pub drills: Option<(EntityId, u64)>,
        /// The step at which the drill was set on.
        pub since: u64,
        /// Turns of its spring that are used up, and the step at which the next comes back.
        pub spent: u8,
        pub winds: u64,
        /// Until when it reaches out, and until when it comes back.
        pub out: u64,
        pub back: u64,
        /// Where it last reached.
        pub at: Pos,
        /// A chest that the claw carries, and what is in it.
        pub chest: Option<MachineId>,
        pub load: Vec<(ItemId, u32)>,
    }
}

impl Arm {
    fn busy(&self) -> bool {
        self.hook.is_some() || self.holds.is_some() || self.drills.is_some()
    }

    /// The goods that are in the arm itself, for the books.
    pub(crate) fn goods(&self) -> impl Iterator<Item = (ItemId, u64)> + '_ {
        let heads = [self.head, self.spare].into_iter().flatten().map(|h| (h, 1));
        heads.chain(self.load.iter().map(|(item, n)| (*item, u64::from(*n))))
    }

    pub(super) fn sound(&self, longest: u64) -> bool {
        self.load.iter().all(|(_, n)| *n > 0)
            && (self.chest.is_some() || self.load.is_empty())
            && (self.chest.is_none() || self.holds.is_some())
            && [self.out, self.back, self.winds, self.since].iter().all(|s| *s <= longest)
    }
}

/// How far the whole way of a pull is, and where one is after `gone` of it: up beside the start, across, and down.
fn way(from: Pos, to: Pos, gone: i64) -> (i64, Pos) {
    let lift = from.y.max(to.y);
    let across = Pos::new(to.x, lift, to.z);
    let legs = [(from, Pos { y: lift, ..from }), (Pos { y: lift, ..from }, across), (across, to)];
    let long = |a: Pos, b: Pos| a.distance(b) as i64;
    let all = legs.iter().map(|(a, b)| long(*a, *b)).sum();
    let mut left = gone.max(0);
    for (a, b) in legs {
        let far = long(a, b);
        if left < far {
            let part = |a: i32, b: i32| a + ((i64::from(b - a) * left) / far.max(1)) as i32;
            return (all, Pos::new(part(a.x, b.x), part(a.y, b.y), part(a.z, b.z)));
        }
        left -= far;
    }
    (all, to)
}

/// One metre or so in the way somebody looks.
fn ahead(pos: Pos, turn: u16, mm: i32) -> Pos {
    let part = |unit: i32| (i64::from(unit) * i64::from(mm) / i64::from(UNIT)) as i32;
    pos.plus(Pos::new(part(sin(turn)), 0, part(cos(turn))))
}

impl World {
    pub(super) fn arm_act(&mut self, who: Who, act: &ArmAct) -> Result<(), Refusal> {
        let arm = self.fights.kit(who.id).map(|k| k.arm.clone()).unwrap_or_default();
        match act {
            ArmAct::Head { head } => self.arm_head(who, &arm, *head),
            ArmAct::LetGo {} => self.arm_let_go(who, &arm),
            ArmAct::Hook { .. } if arm.hook.is_some() => self.arm_let_go(who, &arm),
            ArmAct::Hook { at } => self.arm_hook(who, &arm, *at),
            ArmAct::Claw { entity } if arm.holds == Some(*entity) => self.arm_let_go(who, &arm),
            ArmAct::Claw { entity } => self.arm_claw(who, &arm, *entity),
            ArmAct::Drill { entity } => self.arm_drill(who, &arm, *entity),
        }
    }

    /// The heads on the arm, as they go along to another world.
    pub(crate) fn head_pieces(&self, id: PlayerId) -> Vec<Piece> {
        let Some(arm) = self.fights.kit(id).map(|k| &k.arm) else { return vec![] };
        let one = |(head, left): (Option<ItemId>, u16)| {
            Some(Piece { item: head?, maker: OWN_MAKER, left, parts: 0, works: Works::default() })
        };
        [(arm.head, HEAD_ON), (arm.spare, HEAD_SPARE)].into_iter().filter_map(one).collect()
    }

    /// Takes off the arm the heads that are among `took`. They leave this world, so the books lose them.
    pub(crate) fn take_heads(&mut self, id: PlayerId, took: &[Piece]) {
        for piece in self.head_pieces(id) {
            if !took.contains(&piece) {
                continue;
            }
            let arm = self.arm_of(id);
            *(if piece.left == HEAD_ON { &mut arm.head } else { &mut arm.spare }) = None;
            self.count(|b| &mut b.used, &[(piece.item, 1)]);
        }
    }

    /// Puts a head that has crossed onto the arm. False when this is no head.
    pub(crate) fn unpack_head(&mut self, id: PlayerId, piece: &Piece) -> bool {
        if !ARM_HEADS.iter().any(|name| self.is_head(piece.item, name)) {
            return false;
        }
        let arm = self.arm_of(id);
        let place = if piece.left == HEAD_SPARE { &mut arm.spare } else { &mut arm.head };
        if place.is_none() {
            *place = Some(piece.item);
            self.count(|b| &mut b.refunded, &[(piece.item, 1)]);
        }
        true
    }

    /// Whether something is in the claw.
    pub(crate) fn claw_holds(&self, id: PlayerId) -> bool {
        self.fights.kits.of.get(&id).is_some_and(|k| k.arm.holds.is_some())
    }

    fn arm_of(&mut self, id: PlayerId) -> &mut Arm {
        &mut self.fights.kit_mut(id).arm
    }

    fn is_head(&self, item: ItemId, name: &str) -> bool {
        self.content.item(item).is_some_and(|i| i.id == name)
    }

    /// Whether a thing can be done with this head just now, with so many turns.
    fn arm_ready(&self, who: Who, arm: &Arm, name: &str, turns: u64) -> Result<(), Refusal> {
        if !arm.head.is_some_and(|h| self.is_head(h, name)) {
            return Err(Refusal::NotPossibleHere {});
        }
        // never two things at once
        let armed = self.fights.held().any(|p| p == who.id);
        let key = self.hours.raids.carries(who.id).is_some();
        if arm.busy() || armed || key || self.is_snared(who.id) {
            return Err(Refusal::Busy {});
        }
        if self.animals.carries(who.id) || self.in_deep_water(who.pos) {
            return Err(Refusal::NotPossibleHere {});
        }
        if u64::from(arm.spent) + turns > self.number("arm_turns", 0) {
            return Err(Refusal::Busy {});
        }
        Ok(())
    }

    fn in_deep_water(&self, pos: Pos) -> bool {
        self.map.water(pos.x, pos.z).is_some_and(|w| w > pos.y.saturating_add(self.far(WADING_MM)))
    }

    /// What gear says about the arm, in percent of the usual: `Climb` for how far the hook reaches, `Haul` for how
    /// much of a load is not felt, `Drill` for how hard the drill bites.
    fn arm_pct(&self, id: PlayerId, stat: Stat) -> u64 {
        let more = self.fights.sum(id).map_or(0, |s| i64::from(s.stats[stat as usize]));
        (100 + more).max(10) as u64
    }

    fn arm_spend(&mut self, id: PlayerId, turns: u64) {
        let every = self.number("arm_wind_seconds", 5) * STEPS_PER_SECOND;
        let step = self.step;
        let arm = self.arm_of(id);
        if arm.spent == 0 {
            arm.winds = step + every;
        }
        arm.spent = arm.spent.saturating_add(turns.min(255) as u8);
    }

    fn arm_reaches(&mut self, id: PlayerId, at: Pos, steps: u64) {
        let step = self.step;
        let arm = self.arm_of(id);
        (arm.at, arm.out, arm.back) = (at, step + steps, 0);
    }

    fn arm_comes_back(&mut self, id: PlayerId) {
        let until = self.step + self.number("arm_back_steps", 18);
        let arm = self.arm_of(id);
        (arm.out, arm.back) = (0, until);
    }

    fn arm_head(&mut self, who: Who, arm: &Arm, head: Option<ItemId>) -> Result<(), Refusal> {
        if arm.busy() {
            return Err(Refusal::Busy {});
        }
        if head == arm.head {
            return Err(Refusal::Invalid {});
        }
        let two = self.able(who.id, Ability::TwinHeads);
        // the other head is on the arm already: also in a fight, and anywhere
        if two && head.is_some() && head == arm.spare {
            let mine = self.arm_of(who.id);
            std::mem::swap(&mut mine.head, &mut mine.spare);
            return Ok(());
        }
        self.may_change_gear(who.id)?;
        if self.expedition.is_some() || self.is_guest(who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        if head.is_some_and(|h| !ARM_HEADS.iter().any(|name| self.is_head(h, name))) {
            return Err(Refusal::Invalid {});
        }
        // With Two Heads the one that was on stays as the second.
        let spare = match (two, head) {
            (true, Some(_)) => arm.head.or(arm.spare),
            _ => None,
        };
        let off: Vec<Stack> = [arm.head, arm.spare]
            .into_iter()
            .flatten()
            .filter(|h| Some(*h) != spare)
            .map(|item| Stack { item, amount: 1 })
            .collect();
        let content = std::sync::Arc::clone(&self.content);
        let bag = self.bag_with(who, |bag| {
            if let Some(item) = head {
                bag.take(&vec![(item, 1)])?;
            }
            bag.add(&content, &off)
        })?;
        self.set_bag(who, bag);
        let mine = self.arm_of(who.id);
        (mine.head, mine.spare) = (head, spare);
        Ok(())
    }

    fn arm_let_go(&mut self, who: Who, arm: &Arm) -> Result<(), Refusal> {
        if !arm.busy() {
            return Err(Refusal::Invalid {});
        }
        if arm.chest.is_some() {
            self.set_chest_down(who)?;
        } else if let Some(entity) = arm.holds {
            self.set_down(who, entity);
        }
        self.arm_stops(who.id);
        Ok(())
    }

    /// The arm lets go of whatever it holds on to, and comes back. A chest has to be seen to before.
    fn arm_stops(&mut self, id: PlayerId) {
        let arm = self.arm_of(id);
        let held = arm.holds.is_some();
        (arm.hook, arm.holds, arm.drills, arm.chest) = (None, None, None, None);
        arm.load.clear();
        self.arm_comes_back(id);
        if held {
            self.set_pace_of(id);
        }
        self.gear_sign(None, id, GearSign::Arm { sign: ArmSign::LetGo {} });
    }

    /// Where the hook would set somebody down who aims at `at`: there, or a little higher and farther in, as on the
    /// top of a wall that they aim at from below.
    fn landing(&self, id: PlayerId, from: Pos, at: Pos) -> Option<Pos> {
        let up = self.own_length(id, "arm_hook_up_mm", 2500) as i32;
        let (factor, stand) = (self.factor(id), self.arm(id, STAND_MM));
        let far = (from.distance(Pos { y: from.y, ..at }) as i64).max(1);
        let inward = |mm: i32| {
            let part = |a: i32, b: i32| b + (i64::from(b - a) * i64::from(mm) / far) as i32;
            (part(from.x, at.x), part(from.z, at.z))
        };
        (0..=up).step_by(self.arm(id, 100)).find_map(|y| {
            (0..=self.arm(id, 600)).step_by(self.arm(id, 200)).find_map(|mm| {
                let (x, z) = inward(mm);
                let to = Pos::new(x, at.y.saturating_add(y), z);
                // something to stand on, or the rope would set them down in the air
                let ground = self.map.height(x, z);
                let under = to.y - ground <= stand || !self.is_free(Pos { y: to.y - stand, ..to }, factor);
                (to.y >= ground && under && self.is_free(to, factor)).then_some(to)
            })
        })
    }

    /// Whether this player may be at such a place: in peace nobody swings onto the land of another team.
    fn swings_at(&self, who: Who, pos: Pos) -> bool {
        let owner = self.owner(self.map.site_at(pos.x, pos.z));
        owner.is_none_or(|team| {
            team == who.team || self.hours.raids.visitors().any(|(p, _, raided)| p == who.id && raided == team)
        })
    }

    /// The whole way is free: no wall, roof or land is in it, and it is nobody's who wouldn't have it.
    fn free_way(&self, who: Who, from: Pos, to: Pos) -> Result<(), Refusal> {
        let (all, _) = way(from, to, 0);
        for gone in (0..all).step_by(self.arm(who.id, SAMPLE_MM) as usize).chain([all]) {
            let (_, at) = way(from, to, gone);
            if !self.swings_at(who, at) {
                return Err(Refusal::NotYours {});
            }
            if !self.map.inside(at.x, at.z)
                || at.y < self.map.height(at.x, at.z)
                || !self.is_free(at, self.factor(who.id))
            {
                return Err(Refusal::Blocked {});
            }
        }
        Ok(())
    }

    fn arm_hook(&mut self, who: Who, arm: &Arm, at: Pos) -> Result<(), Refusal> {
        let turns = self.number("arm_hook_turns", 2);
        self.arm_ready(who, arm, "arm_hook", turns)?;
        let reach = self.own_length(who.id, "arm_hook_reach_mm", 0) * self.arm_pct(who.id, Stat::Climb) / 100;
        if who.pos.distance(at) > reach {
            return Err(Refusal::TooFar {});
        }
        let to = self.landing(who.id, who.pos, at).ok_or(Refusal::Blocked {})?;
        if who.pos.distance(to) > reach {
            return Err(Refusal::TooFar {});
        }
        if self.in_deep_water(to) {
            return Err(Refusal::NotPossibleHere {});
        }
        self.free_way(who, who.pos, to)?;
        self.arm_spend(who.id, turns);
        let fly = who.pos.distance(to) * STEPS_PER_SECOND / self.own_length(who.id, "arm_fly_mm_per_s", 30_000).max(1);
        self.arm_reaches(who.id, to, fly.max(1));
        let mine = self.arm_of(who.id);
        (mine.hook, mine.from) = (Some(to), who.pos);
        self.players.stop_mining(who.id);
        self.gear_sign(None, who.id, GearSign::Arm { sign: ArmSign::Hooked { at: to } });
        Ok(())
    }

    /// Where a thing that the claw carries hangs: behind its owner, if there is room.
    fn behind(&self, who: Who) -> Pos {
        let turn = self.players.get(who.id).map_or(0, |p| p.input.turn);
        let at = ahead(who.pos, turn, -self.arm(who.id, BEHIND_MM));
        if self.is_free(at, self.factor(who.id)) {
            at
        } else {
            who.pos
        }
    }

    /// Where the thing that the claw holds is, or `None` when there is no such thing any more.
    fn held_at(&self, id: PlayerId, entity: EntityId) -> Option<Pos> {
        if let Some(parcel) = self.parcels.get(&entity) {
            return Some(parcel.pos);
        }
        if let Some(mate) = entity.0.checked_sub(CARRIED_MATES).filter(|_| entity.0 < PILES) {
            let mate = PlayerId(mate);
            return self.fights.has_fallen(mate).then(|| self.players.get(mate).map(|p| p.pos))?;
        }
        let round = self.round()?;
        self.dropped().find(|(e, p)| *e == entity && round.may_have(id, p)).map(|(_, p)| p.pos)
    }

    /// Moves what the claw holds. The chest is in the arm and goes by itself.
    fn move_held(&mut self, who: Who, entity: EntityId, to: Pos) {
        let Some(from) = self.held_at(who.id, entity) else { return };
        if from == to {
            return;
        }
        if let Some(parcel) = self.parcels.get_mut(&entity) {
            parcel.pos = to;
        } else if entity.0 >= PILES {
            if let Some(e) = self.expedition.as_mut() {
                e.round.drag(who.id, from, to);
            }
        } else if let Some(mate) = entity.0.checked_sub(CARRIED_MATES) {
            self.players.put(PlayerId(mate), to);
        }
    }

    fn set_down(&mut self, who: Who, entity: EntityId) {
        self.move_held(who, entity, who.pos);
        self.drop_parcels();
    }

    /// The chest that stands here may be taken up: one of the own team, with nothing joined to it.
    fn chest_to_take(&self, who: Who, entity: EntityId) -> Result<MachineId, Refusal> {
        let built = self.building.get(entity).ok_or(Refusal::NoSuchThing {})?;
        let chest = self.content.find_machine("chest");
        let kind = match built.shape {
            Shape::Block { kind: BuildKind::Machine { id }, .. } if Some(id) == chest => id,
            _ => return Err(Refusal::NotPossibleHere {}),
        };
        self.within_grasp(who, entity)?;
        if self.raids().parts_locked(who.team) {
            return Err(Refusal::Busy {});
        }
        let mut going = crate::commands::Going::default();
        self.goes(who, entity, &mut going)?;
        if !going.only_one_block() {
            return Err(Refusal::Busy {});
        }
        Ok(kind)
    }

    fn arm_claw(&mut self, who: Who, arm: &Arm, entity: EntityId) -> Result<(), Refusal> {
        let turns = self.number("arm_claw_turns", 1);
        self.arm_ready(who, arm, "arm_claw", turns)?;
        let held = self.fights.kits.of.values().any(|k| k.arm.holds == Some(entity));
        if held {
            return Err(Refusal::Busy {});
        }
        let reach = self.own_length(who.id, "arm_claw_reach_mm", 0);
        let near = |at: Pos| (who.pos.distance(at) <= reach).then_some(()).ok_or(Refusal::TooFar {});
        let mut chest = None;
        let at = if let Some(parcel) = self.parcels.get(&entity) {
            let (team, pos) = (parcel.team, parcel.pos);
            if team != who.team {
                return Err(Refusal::NotYours {});
            }
            near(pos)?;
            self.sees_there(who, pos)?;
            pos
        } else if let Some(mate) = entity.0.checked_sub(CARRIED_MATES).filter(|_| entity.0 < PILES) {
            let mate = PlayerId(mate);
            let body = self.players.get(mate).filter(|p| p.here).ok_or(Refusal::NoSuchThing {})?;
            if mate == who.id || body.team != who.team || !self.fights.has_fallen(mate) {
                return Err(Refusal::NotPossibleHere {});
            }
            let pos = body.pos;
            near(pos)?;
            self.sees_there(who, pos)?;
            // a fight would carry the body back to where it was
            self.fights.send_off(mate);
            pos
        } else if entity.0 >= PILES {
            let pos = self.held_at(who.id, entity).ok_or(Refusal::NoSuchThing {})?;
            near(pos)?;
            self.sees_there(who, pos)?;
            pos
        } else {
            let kind = self.chest_to_take(who, entity)?;
            // A chest is a built thing: a full-size hand leaves it where it is.
            if self.scale() > 1 && !self.is_small(who.id) {
                return Err(Refusal::OnlySmall {});
            }
            let pos = self.block_at(entity).ok_or(Refusal::NoSuchThing {})?;
            let far = self.building.distance(&self.content, entity, who.pos).ok_or(Refusal::NoSuchThing {})?;
            if far > reach {
                return Err(Refusal::TooFar {});
            }
            chest = Some(kind);
            let mut load: Vec<(ItemId, u32)> = vec![];
            for s in self.factory.contents(&self.content, entity) {
                match load.iter_mut().find(|(i, _)| *i == s.item) {
                    Some((_, n)) => *n += s.amount,
                    None => load.push((s.item, s.amount)),
                }
            }
            self.arm_of(who.id).load = load;
            let mut going = crate::commands::Going::default();
            self.goes(who, entity, &mut going)?;
            self.take_down(who, going);
            pos
        };
        self.arm_spend(who.id, turns);
        let steps = self.number("arm_reach_steps", 18);
        self.arm_reaches(who.id, at, steps);
        let mine = self.arm_of(who.id);
        (mine.holds, mine.chest) = (Some(entity), chest);
        self.players.stop_mining(who.id);
        self.set_pace_of(who.id);
        if chest.is_none() {
            self.move_held(who, entity, self.behind(who));
        }
        self.gear_worked(who.id, Habit::Hauling);
        Ok(())
    }

    /// Stands the carried chest up again in front of its owner, or beside them.
    fn set_chest_down(&mut self, who: Who) -> Result<(), Refusal> {
        let arm = self.fights.kit(who.id).map(|k| k.arm.clone()).unwrap_or_default();
        let kind = arm.chest.ok_or(Refusal::Invalid {})?;
        if self.raids().parts_locked(who.team) {
            return Err(Refusal::Busy {});
        }
        let turn = self.players.get(who.id).map_or(0, |p| p.input.turn);
        // clear of the body of whoever sets it down
        let size = self.content.machine(kind).map_or(Pos::default(), |m| m.size);
        let out = size.x.max(size.z) / 2 + self.arm(who.id, CLEAR_MM);
        let ahead_of = |quarter: u16| ahead(who.pos, turn.wrapping_add(quarter << 14), out);
        let mut why = Err(Refusal::Blocked {});
        for quarter in [0, 1, 3, 2] {
            why = self.stand_chest(who, kind, ahead_of(quarter), &arm.load);
            if why.is_ok() {
                break;
            }
        }
        why
    }

    fn stand_chest(&mut self, who: Who, kind: MachineId, at: Pos, load: &[(ItemId, u32)]) -> Result<(), Refusal> {
        let content = std::sync::Arc::clone(&self.content);
        let size = content.machine(kind).ok_or(Refusal::NoSuchThing {})?.size;
        // on the highest land under it
        let space = ff_api::Box3::standing(at, size, 0);
        let spots =
            [space.low, space.high, Pos::new(space.low.x, 0, space.high.z), Pos::new(space.high.x, 0, space.low.z), at];
        let floor = spots.iter().map(|p| self.map.height(p.x, p.z)).max().unwrap_or(at.y).max(at.y);
        let pos = Pos { y: floor, ..at };
        // as for whatever else is built
        if self.find_in_the_way(pos) {
            return Err(Refusal::Blocked {});
        }
        let site = self.map.site_at(pos.x, pos.z);
        self.may_claim(who.team, site)?;
        let build = BuildKind::Machine { id: kind };
        let bodies = self.in_the_way(who.team);
        let plan = self.building.plan_block(&content, &self.cleared(), &bodies, who.team, site, &build, pos, 0)?;
        let (entity, next) = self.new_entity()?;
        let change = SiteChange::AddMachine { entity, kind, deposit: None, team: who.team };
        self.factory.check(&content, site, &change)?;
        self.next_entity = next;
        self.sites.add(entity, &plan.built);
        self.building.commit(entity, plan);
        self.clear_under(entity);
        self.animals.make_way(&(&self.woods.cleared(&self.map), &self.building));
        self.change(site, change);
        for &(item, amount) in load {
            self.change(site, SiteChange::Put { entity, item, amount });
        }
        self.events.push((Audience::Place { pos }, Event::Placed { entity, site, by: who.id }));
        Ok(())
    }

    /// The arm has to let go, whether its owner wants to or not. A chest that can't stand here breaks up into a parcel
    /// of what it was built from and what was in it.
    fn arm_drops(&mut self, who: Who) {
        let arm = self.fights.kit(who.id).map(|k| k.arm.clone()).unwrap_or_default();
        if let Some(kind) = arm.chest {
            if self.set_chest_down(who).is_err() {
                let cost = self.content.machine(kind).map(|m| m.build_cost.clone()).unwrap_or_default();
                let mut items: std::collections::BTreeMap<ItemId, u32> = arm.load.iter().copied().collect();
                for &(item, n) in &cost {
                    *items.entry(item).or_default() += n;
                }
                if let Ok((id, next)) = self.new_entity() {
                    self.next_entity = next;
                    self.count(|b| &mut b.refunded, &cost);
                    self.parcels.insert(id, crate::Parcel { team: who.team, pos: who.pos, items });
                    self.drop_parcels();
                }
            }
        } else if let Some(entity) = arm.holds {
            self.set_down(who, entity);
        }
        if arm.busy() {
            self.arm_stops(who.id);
        }
    }

    fn arm_drill(&mut self, who: Who, arm: &Arm, entity: EntityId) -> Result<(), Refusal> {
        let turns = self.number("arm_drill_turns", 1);
        self.arm_ready(who, arm, "arm_drill", turns)?;
        if !self.raids_at(who, entity) {
            return Err(Refusal::NotPossibleHere {});
        }
        self.within_grasp(who, entity)?;
        let built = self.building.get(entity).ok_or(Refusal::NoSuchThing {})?;
        let chest = self.content.find_machine("chest");
        let at = self.block_at(entity).ok_or(Refusal::NotPossibleHere {})?;
        let steps = self.number("arm_reach_steps", 18);
        let through = match built.shape {
            Shape::Block { kind: BuildKind::Structure { .. }, .. } if !self.building.is_broken(entity) => steps,
            Shape::Block { kind: BuildKind::Machine { id }, .. } if Some(id) == chest => {
                self.number("arm_drill_chest_seconds", 8) * STEPS_PER_SECOND * 100 / self.arm_pct(who.id, Stat::Drill)
            }
            _ => return Err(Refusal::NotPossibleHere {}),
        };
        self.arm_reaches(who.id, at, steps);
        let step = self.step;
        let mine = self.arm_of(who.id);
        (mine.drills, mine.since) = (Some((entity, step + through)), step);
        self.players.stop_mining(who.id);
        Ok(())
    }

    /// One step of a drill at work. False when it is done, for whatever reason.
    fn drill_on(&mut self, who: Who, arm: &Arm) -> bool {
        let Some((entity, next)) = arm.drills else { return false };
        let struck = self.fights.hurt(who.id).is_some_and(|h| h.since > arm.since);
        let there = self.raids_at(who, entity) && self.within_reach(who, entity).is_ok();
        if struck || !there || self.building.is_broken(entity) {
            return false;
        }
        let Some((site, owner, wall)) = self
            .building
            .get(entity)
            .map(|b| (b.site, b.team, matches!(b.shape, Shape::Block { kind: BuildKind::Structure { .. }, .. })))
        else {
            return false;
        };
        let turns = self.number("arm_drill_turns", 1);
        let full = u64::from(arm.spent) + turns > self.number("arm_turns", 0);
        let second = self.step.saturating_sub(arm.since).is_multiple_of(STEPS_PER_SECOND);
        if wall {
            if self.step < next {
                return true;
            }
            let pct = self.number("arm_drill_pct", 100) * self.arm_pct(who.id, Stat::Drill) / 100;
            if full || self.strike_wall_with(who, entity, pct).is_err() {
                return false;
            }
            self.arm_spend(who.id, turns);
            self.gear_worked(who.id, Habit::Drilling);
            if self.building.is_broken(entity) {
                self.gear_sign(None, who.id, GearSign::Arm { sign: ArmSign::Broke { entity } });
                return false;
            }
            self.arm_of(who.id).drills = Some((entity, self.step + STEPS_PER_SECOND));
            return true;
        }
        if second && self.step > arm.since {
            if full {
                return false;
            }
            self.arm_spend(who.id, turns);
            self.gear_worked(who.id, Habit::Drilling);
            // loud
            self.bells_ring(who.id, owner, site);
        }
        if self.step < next {
            return true;
        }
        if self.rob_store(who, entity).is_ok() {
            self.gear_sign(None, who.id, GearSign::Arm { sign: ArmSign::Broke { entity } });
        }
        false
    }

    /// One step of the pull. False when it is over.
    fn pull(&mut self, who: Who, arm: &Arm, to: Pos) -> bool {
        if self.step < arm.out {
            return true;
        }
        let speed = self.own_length(who.id, "arm_pull_mm_per_s", 12_000);
        let along = |steps: u64| (speed * steps / STEPS_PER_SECOND) as i64;
        let steps = self.step - arm.out;
        let (all, before) = way(arm.from, to, along(steps));
        let (_, next) = way(arm.from, to, along(steps + 1));
        if who.pos.distance(before) > self.arm(who.id, SLIPPED_MM)
            || !self.swings_at(who, next)
            || !self.is_free(next, self.factor(who.id))
        {
            return false;
        }
        self.players.put(who.id, next);
        if along(steps + 1) < all {
            return true;
        }
        self.happens(who.id, When::Climb, None, 0);
        self.gear_worked(who.id, Habit::Climbing);
        false
    }

    /// How fast this one walks, in percent: slower with something in the claw.
    pub(crate) fn claw_walk_pct(&self, id: PlayerId) -> u32 {
        let holds = self.fights.kit(id).is_some_and(|k| k.arm.holds.is_some());
        if holds {
            let slowed = 100u64.saturating_sub(self.number("arm_claw_walk_pct", 100));
            (100 - slowed * 100 / self.arm_pct(id, Stat::Haul).max(100)) as u32
        } else {
            100
        }
    }

    pub(super) fn arm_step(&mut self) {
        let active = |a: &Arm| a.busy() || a.spent > 0;
        let all: Vec<PlayerId> =
            self.fights.kits.of.iter().filter(|(_, k)| active(&k.arm)).map(|(id, _)| *id).collect();
        for id in all {
            let Some(arm) = self.fights.kit(id).map(|k| k.arm.clone()) else { continue };
            if arm.spent > 0 && !arm.busy() && self.step >= arm.winds {
                let every = self.number("arm_wind_seconds", 5) * STEPS_PER_SECOND;
                let step = self.step;
                let mine = self.arm_of(id);
                mine.spent -= 1;
                mine.winds = if mine.spent > 0 { step + every } else { 0 };
            }
            if !arm.busy() {
                continue;
            }
            let Some(p) = self.players.get(id) else { continue };
            let (who, here) = (Who { id, team: p.team, pos: p.pos }, p.here);
            let armed = self.fights.held().any(|p| p == id);
            if !here
                || armed
                || self.left.contains_key(&id)
                || self.fights.has_fallen(id)
                || self.animals.carries(id)
                || self.hours.raids.carries(id).is_some()
                || self.in_deep_water(who.pos)
            {
                self.arm_drops(who);
            } else if let Some(to) = arm.hook {
                if self.is_snared(id) || !self.pull(who, &arm, to) {
                    self.arm_stops(id);
                }
            } else if arm.drills.is_some() {
                if !self.drill_on(who, &arm) {
                    self.arm_stops(id);
                }
            } else if let Some(entity) = arm.holds.filter(|_| arm.chest.is_none()) {
                match self.held_at(id, entity) {
                    Some(_) => self.move_held(who, entity, self.behind(who)),
                    None => self.arm_stops(id),
                }
            }
        }
    }

    /// What others see of the arm: what it does (0 rests, 1 reaches out, 2 holds or works, 3 comes back), where, and
    /// what the claw carries.
    pub fn arm_shown(&self, id: PlayerId) -> (u8, Pos, Option<ItemId>) {
        let Some(arm) = self.fights.kit(id).map(|k| &k.arm) else { return Default::default() };
        let goods = match arm.holds {
            Some(_) if arm.chest.is_some() => arm.load.first().map(|(i, _)| *i),
            Some(e) => match self.parcels.get(&e) {
                Some(parcel) => parcel.items.keys().next().copied(),
                None => self.dropped().find(|(d, _)| *d == e).map(|(_, p)| p.item),
            },
            None => None,
        };
        let does = match () {
            () if self.step < arm.out => 1,
            () if self.step < arm.back => 3,
            () if arm.busy() => 2,
            () => 0,
        };
        // A carried chest is in the arm and has no place of its own: the arm reaches to where it stood, then holds it
        // where every carried thing hangs.
        let held = arm.holds.map(|e| match self.players.get(id) {
            Some(p) if arm.chest.is_none() => self.held_at(id, e).unwrap_or(p.pos),
            Some(p) if does == 2 => self.behind(Who { id, team: p.team, pos: p.pos }),
            _ => arm.at,
        });
        let at = arm.hook.or(held).unwrap_or(arm.at);
        (does, if does == 0 { Pos::default() } else { at }, goods)
    }
}
