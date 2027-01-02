//! The Hedgeweaver: its lever, the skin while it grows, lies and opens, and who walks on it or under it. Which
//! squares it covers and how high is reckoned in `ff_building::Cover`.
//!
//! The skin is solid only while it is woven. Somebody small whose feet are lower than it is under it, and stays so
//! until they walk out. Everybody tall, the animals and what flies meet it as blocks.

use crate::commands::{Who, HAND_REACH_MM};
use crate::{LoadError, World};
use ff_api::{Box3, BuildKind, EntityId, Event, Ground, PlayerId, Refusal, TeamId};
use ff_base::{wire_enum, wire_struct, Pos, TICKS_PER_SECOND};
use ff_building::{by_passage, Cover, NoCover, Shape, Skins, Square, Walks, Woven, MOST_SQUARES, SQUARE_MM};
use ff_players::Player;
use std::collections::{BTreeMap, BTreeSet};

const LOOM: &str = "hedgeweaver";
/// No skin of a save lies higher or lower than this.
const TOP_MM: u32 = 1 << 28;
/// A woven skin is compared with its workshop this often.
const LOOKS_EVERY: u64 = 5 * TICKS_PER_SECOND;
/// It opens so many times as fast as it grows.
const OPENS: u32 = 2;
/// No skin lies within this of the middle of a road and of an ore place, in millimetres of the landscape.
const ROAD_MM: i32 = 3000;
const ORE_MM: i32 = 3000;

wire_enum! {
    #[derive(Copy)]
    pub enum Weaving {
        1 Grows {},
        2 Woven {},
        3 Opens {},
    }
}

wire_struct! {
    /// The skin of one loom. A loom without one is open.
    pub struct Weave {
        pub cover: Cover,
        pub now: Weaving,
        /// Ticks of growth there are, of so many.
        pub done: u32,
        pub whole: u32,
        /// Ticks that it has waited for somebody tall.
        pub waits: u32,
        /// The workshop for which no new skin could be reckoned. The old one stays until something else changes.
        pub failed: BTreeSet<EntityId>,
    }
}

impl Weave {
    /// How many of its squares there are, in the order of `Cover::order`.
    pub fn grown(&self) -> usize {
        self.grown_at(self.done)
    }

    fn grown_at(&self, done: u32) -> usize {
        (self.cover.squares.len() as u64 * u64::from(done)).div_ceil(u64::from(self.whole.max(1))) as usize
    }
}

pub(crate) type Weaves = BTreeMap<EntityId, Weave>;

/// A point at `near` or less from the line between two others, seen from above.
fn beside(at: (i64, i64), a: (i32, i32), b: (i32, i32), near: i64) -> bool {
    let (ax, az) = (i64::from(a.0), i64::from(a.1));
    let (wx, wz) = (i64::from(b.0) - ax, i64::from(b.1) - az);
    let (px, pz) = (at.0 - ax, at.1 - az);
    let long = i128::from(wx).pow(2) + i128::from(wz).pow(2);
    let along = (i128::from(px) * i128::from(wx) + i128::from(pz) * i128::from(wz)).clamp(0, long);
    // Both sides times `long`, so that nothing is rounded.
    let (dx, dz) = (i128::from(px) * long - along * i128::from(wx), i128::from(pz) * long - along * i128::from(wz));
    let near = i128::from(near);
    match long {
        0 => i128::from(px).pow(2) + i128::from(pz).pow(2) <= near.pow(2),
        _ => dx.abs().max(dz.abs()) <= near * long && (dx / long).pow(2) + (dz / long).pow(2) <= near.pow(2),
    }
}

impl World {
    /// The skins that grow, lie or open.
    pub fn weaves(&self) -> &BTreeMap<EntityId, Weave> {
        &self.weaves
    }

    /// The skins that are closed.
    pub fn skins(&self) -> &Skins {
        &self.skins
    }

    /// Built to the small scale, in a world that has two.
    pub(crate) fn is_small(&self, player: PlayerId) -> bool {
        self.scale() > 1 && self.factor(player) == 1
    }

    /// The lever at the loom.
    pub(crate) fn pull_weaver(&mut self, who: Who, loom: EntityId, weave: bool) -> Result<(), Refusal> {
        let site = self.own(who, loom, HAND_REACH_MM)?;
        if !self.is_loom(loom) || !self.is_small(who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        self.may_change_walls(who.team, site)?;
        match (self.weaves.get_mut(&loom), weave) {
            (Some(w), false) => {
                w.now = Weaving::Opens {};
                self.skins.lift(loom);
            }
            (Some(w), true) => {
                if matches!(w.now, Weaving::Opens {}) {
                    (w.now, w.waits) = (Weaving::Grows {}, 0);
                    // It grows the last step again, and closes in the usual way.
                    w.done = w.done.min(w.whole - 1);
                }
            }
            (None, false) => {}
            (None, true) => {
                let cover = self.reckon(loom).map_err(|why| match why {
                    NoCover::NotHere => Refusal::NotPossibleHere {},
                    NoCover::TooLarge => Refusal::NoRoom {},
                    NoCover::NoWayOut(pos) => Refusal::NoWayOut { pos },
                })?;
                // One workshop has one skin.
                if self.weaves.keys().any(|other| cover.hidden.contains(other) || cover.bare.contains(other)) {
                    return Err(Refusal::Busy {});
                }
                let whole = self.weaving_ticks(&cover);
                let now = Weaving::Grows {};
                self.weaves.insert(loom, Weave { cover, now, done: 0, whole, waits: 0, failed: BTreeSet::new() });
            }
        }
        Ok(())
    }

    fn is_loom(&self, entity: EntityId) -> bool {
        match self.building.get(entity).map(|b| &b.shape) {
            Some(Shape::Block { kind: BuildKind::Machine { id }, .. }) => {
                self.content.machine(*id).is_some_and(|m| m.id == LOOM)
            }
            _ => false,
        }
    }

    fn reckon(&self, loom: EntityId) -> Result<Cover, NoCover> {
        let scale = i64::from(self.scale());
        let (road, ore) = (i64::from(ROAD_MM) * scale, i64::from(ORE_MM) * scale);
        let public = |at: Square| {
            let middle = |n: i32| i64::from(n) * i64::from(SQUARE_MM) + i64::from(SQUARE_MM / 2);
            let at = (middle(at.0), middle(at.1));
            let mut roads = self.map.roads().iter().flat_map(|r| r.windows(2));
            self.map.deposits().any(|(_, d)| beside(at, (d.pos.x, d.pos.z), (d.pos.x, d.pos.z), ore))
                || roads.any(|w| beside(at, w[0], w[1], road))
        };
        self.building.cover(&self.content, &*self.map, &self.woods.cleared(&self.map), loom, &public)
    }

    fn weaving_ticks(&self, cover: &Cover) -> u32 {
        let least = self.number("weave_least_seconds", 10) * 1000;
        let most = self.number("weave_most_seconds", 60) * 1000;
        let squares = cover.squares.len() as u64 * self.number("weave_square_ms", 20);
        ((least + squares).min(most.max(least)) * TICKS_PER_SECOND / 1000).clamp(1, u64::from(u32::MAX)) as u32
    }

    /// Somebody tall who stands where the first `grown` squares of this skin are to lie.
    fn tall_under(&self, loom: EntityId, cover: &Cover, grown: usize) -> Option<Pos> {
        let Some(Shape::Block { pos, .. }) = self.building.get(loom).map(|b| &b.shape) else { return None };
        let team = self.building.get(loom).map(|b| b.team)?;
        let far = |at: &Square| {
            let (x, z) = (pos.x.div_euclid(SQUARE_MM), pos.z.div_euclid(SQUARE_MM));
            let (x, z) = (i64::from(at.0 - x), i64::from(at.1 - z));
            (x * x + z * z, *at)
        };
        let all = grown >= cover.squares.len();
        let under = |body: &Box3| {
            let span = |low: i32, high: i32| low.div_euclid(SQUARE_MM)..=(high - 1).div_euclid(SQUARE_MM);
            let touched = span(body.low.x, body.high.x)
                .flat_map(|i| cover.squares.range((i, i32::MIN)..=(i, i32::MAX)))
                .filter(|((_, k), _)| span(body.low.z, body.high.z).contains(k))
                // Who stands on something higher is not in its way.
                .filter(|(_, w)| !matches!(w, Woven::Skin { top } if *top <= body.low.y));
            let Some(first) = touched.map(|(at, _)| far(at)).min() else { return false };
            all || cover.squares.keys().filter(|at| far(at) < first).count() < grown
        };
        let found = self.tall_in_the_way(team).into_iter().find(under)?;
        Some(Pos::new(found.low.x.midpoint(found.high.x), found.low.y, found.low.z.midpoint(found.high.z)))
    }

    /// Once every tick.
    pub(crate) fn tick_weaves(&mut self) {
        let looms: Vec<EntityId> = self.weaves.keys().copied().collect();
        for loom in looms {
            let Some(mut w) = self.weaves.remove(&loom) else { continue };
            if self.goes_on(loom, &mut w) {
                self.weaves.insert(loom, w);
            }
        }
    }

    /// False once it is open.
    fn goes_on(&mut self, loom: EntityId, w: &mut Weave) -> bool {
        match w.now {
            Weaving::Opens {} => {
                w.done = w.done.saturating_sub(OPENS);
                return w.done > 0;
            }
            Weaving::Woven {} => {
                if (self.tick() + u64::from(loom.0)).is_multiple_of(LOOKS_EVERY) {
                    self.reckon_again(loom, w);
                }
            }
            Weaving::Grows {} => {
                let next = w.grown_at(w.done.saturating_add(1));
                if let Some(pos) = self.tall_under(loom, &w.cover, next) {
                    w.waits = w.waits.saturating_add(1);
                    if u64::from(w.waits) >= self.number("weave_waits_seconds", 60) * TICKS_PER_SECOND {
                        w.now = Weaving::Opens {};
                        if let Some(team) = self.building.get(loom).map(|b| b.team) {
                            self.tell_team(team, Event::WeaverGaveUp { loom, pos });
                        }
                    }
                    return true;
                }
                (w.done, w.waits) = (w.done + 1, 0);
                if w.done >= w.whole {
                    w.now = Weaving::Woven {};
                    self.lay(loom, &w.cover);
                }
            }
        }
        true
    }

    fn lay(&mut self, loom: EntityId, cover: &Cover) {
        self.skins.lay(loom, cover, &*self.map);
        self.animals.make_way(&(&(&self.woods.cleared(&self.map), &self.skins), &self.building));
    }

    /// Something was built or taken down since the skin was reckoned.
    fn reckon_again(&mut self, loom: EntityId, w: &mut Weave) {
        let Some(shop) = self.building.workshop(&*self.map, loom) else { return };
        let same = shop.things.len() == w.cover.hidden.len() + w.cover.bare.len()
            && shop.things.iter().all(|e| w.cover.hidden.contains(e) || w.cover.bare.contains(e));
        if same || shop.things == w.failed {
            return;
        }
        match self.reckon(loom) {
            // It waits for them, without giving up.
            Ok(cover) if self.tall_under(loom, &cover, usize::MAX).is_some() => {}
            Ok(cover) => {
                w.whole = self.weaving_ticks(&cover);
                (w.done, w.cover, w.failed) = (w.whole, cover, BTreeSet::new());
                let outside: Vec<(PlayerId, Pos)> = self
                    .bodies()
                    .filter(|(id, p)| self.is_small(*id) && !self.skins.beneath_of(loom, p.pos))
                    .map(|(id, p)| (id, p.pos))
                    .collect();
                self.lay(loom, &w.cover);
                // It swallows nobody who may not be under it: they are on it now.
                for (id, pos) in outside {
                    let up = self.out_of_skins(id, pos);
                    if up != pos {
                        self.players.put(id, up);
                    }
                }
            }
            Err(_) => w.failed = shop.things,
        }
    }

    /// The loom is gone, and its skin with it.
    pub(crate) fn weave_gone(&mut self, loom: EntityId) {
        if self.weaves.remove(&loom).is_some() {
            self.skins.lift(loom);
        }
    }

    /// May they go in under this skin? The own team at every place, raiders by the passage.
    fn may_go_under(&self, id: PlayerId, team: TeamId, pos: Pos, loom: EntityId) -> bool {
        let owner = self.building.get(loom).map(|b| b.team);
        if owner == Some(team) {
            return true;
        }
        let Some(w) = self.weaves.get(&loom) else { return false };
        by_passage(pos, w.cover.passage) && self.visits(id, owner)
    }

    fn visits(&self, id: PlayerId, owner: Option<TeamId>) -> bool {
        self.hours.raids.visitors().any(|(v, _, raided)| v == id && Some(raided) == owner)
    }

    /// The square by which this player gets in, if the passage of this skin is open to them.
    pub fn skin_door(&self, id: PlayerId, team: TeamId, loom: EntityId) -> Option<(i32, i32)> {
        let owner = self.building.get(loom).map(|b| b.team);
        let w = self.weaves.get(&loom)?;
        (owner == Some(team) || self.visits(id, owner)).then_some(w.cover.passage)
    }

    pub(crate) fn skin_walk(&self, id: PlayerId, p: &Player) -> Walks {
        let may = |loom| self.may_go_under(id, p.team, p.pos, loom);
        self.skins.walks(p.pos, self.map.floor(p.pos), self.is_small(id), may)
    }

    /// A body that was put somewhere stands on a skin that it may not be under.
    pub(crate) fn out_of_skins(&self, id: PlayerId, pos: Pos) -> Pos {
        let (Some((loom, top)), true) = (self.skins.over(pos.x, pos.z), self.is_small(id)) else { return pos };
        let team = self.players.get(id).map(|p| p.team);
        let in_it = top > pos.y && self.map.storey(pos) == 0;
        match in_it && !team.is_some_and(|team| self.may_go_under(id, team, pos, loom)) {
            true => Pos { y: top, ..pos },
            false => pos,
        }
    }

    /// Whether somebody of this team who stands at `from` is not told of what is at this place: it lies under a
    /// closed skin of another team, and they are not under it themselves.
    pub fn hides(&self, team: TeamId, from: Pos, pos: Pos) -> bool {
        !self.skins.is_empty()
            && self.weaves.keys().any(|&loom| {
                self.building.get(loom).is_some_and(|b| b.team != team)
                    && self.skins.beneath_of(loom, pos)
                    && !self.skins.beneath_of(loom, from)
            })
    }

    /// The same for a thing that is built: also what was put under a closed skin and isn't reckoned into it yet.
    /// What the skin leaves bare stays in sight.
    pub fn hides_thing(&self, team: TeamId, from: Pos, entity: EntityId) -> bool {
        if self.skins.is_empty() || self.weaves.values().any(|w| w.cover.bare.contains(&entity)) {
            return false;
        }
        let under = |pos: &Pos| self.hides(team, from, *pos);
        self.veils(team, from).any(|(_, hidden)| hidden.contains(&entity))
            || self.building.get(entity).is_some_and(|b| match &b.shape {
                Shape::Block { pos, .. } => under(pos),
                Shape::Line { points, .. } => points.iter().any(under),
            })
    }

    /// The closed skins that hide something from somebody of this team at `from`, and what each one hides.
    pub fn veils(&self, team: TeamId, from: Pos) -> impl Iterator<Item = (EntityId, &BTreeSet<EntityId>)> {
        self.weaves.iter().filter_map(move |(&loom, w)| {
            let closed = w.now == Weaving::Woven {};
            let foreign = self.building.get(loom).is_some_and(|b| b.team != team);
            (closed && foreign && !self.skins.beneath_of(loom, from)).then_some((loom, &w.cover.hidden))
        })
    }

    /// Something that a skin hides from this player. Nobody reaches through it.
    pub(crate) fn is_covered(&self, who: Who, entity: EntityId) -> bool {
        self.veils(who.team, who.pos).any(|(_, hidden)| hidden.contains(&entity))
    }

    /// What the skins of a save expect of the rest of it. Lays those that are closed.
    pub(crate) fn lay_after_loading(&mut self) -> Result<(), LoadError> {
        let bad = |loom: EntityId, w: &Weave| {
            let full = w.done == w.whole;
            let odd = match w.now {
                Weaving::Grows {} => full,
                Weaving::Woven {} => !full,
                Weaving::Opens {} => false,
            };
            let inside = |at: &Square| {
                let corner = |n: i32| n.checked_add(1).and_then(|n| n.checked_mul(SQUARE_MM));
                let (x, z) = (corner(at.0), corner(at.1));
                x.zip(z).is_some_and(|(x, z)| self.map.inside(x, z) && self.map.inside(x - SQUARE_MM, z - SQUARE_MM))
            };
            !self.is_loom(loom)
                || self.scale() == 1
                || w.cover.squares.is_empty()
                || w.cover.squares.len() > MOST_SQUARES
                || !w.cover.squares.keys().all(inside)
                || !w.cover.squares.contains_key(&w.cover.passage)
                || w.cover
                    .squares
                    .values()
                    .any(|woven| matches!(woven, Woven::Skin { top } if top.unsigned_abs() > TOP_MM))
                || w.whole == 0
                || w.done > w.whole
                || odd
        };
        if let Some((loom, _)) = self.weaves.iter().find(|(loom, w)| bad(**loom, w)) {
            return Err(format!("the skin of {}: not possible", loom.0));
        }
        for (loom, w) in self.weaves.iter().filter(|(_, w)| w.now == Weaving::Woven {}) {
            self.skins.lay(*loom, &w.cover, &*self.map);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ff_api::{Axis, BodySize, Command, PlayerCommand, RaidSide, ServerCommand, SiteChange, Solids};
    use ff_base::STEPS_PER_TICK;
    use ff_content::Content;
    use ff_terrain::Map;
    use std::path::Path;
    use std::sync::Arc;

    const SCALE: i32 = 12;
    const HOUR: u32 = 500_000;

    struct Yard {
        w: World,
        /// The middle of the workshop.
        at: Pos,
        loom: EntityId,
        ada: PlayerId,
        eve: PlayerId,
    }

    fn server(w: &mut World, command: ServerCommand) -> Option<PlayerId> {
        w.apply(&Command::Server { command }).unwrap()
    }

    impl Yard {
        /// Ada of team 0 is small and stands at the loom, Eve of team 1 is small and stands 20 m away.
        fn new() -> Self {
            let mut c = Content::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/data")).unwrap();
            for (id, value) in [
                ("raid_length_seconds", 600),
                ("raid_present_seconds", 1),
                ("raid_sign_up_closes_seconds", 10),
                ("raid_opens_within_seconds", 5),
                ("raid_first_stage", 1),
                ("raid_first_played_hours", 0),
            ] {
                c.balance.insert(id.into(), value);
            }
            let map = Map::test_map(&c).at_scale(&c, SCALE).unwrap();
            let mut w = World::new(Arc::new(c), Arc::new(map), 7).unwrap();
            server(&mut w, ServerCommand::Started { epoch: 1 });
            let mut join = |name: &str, team| {
                server(&mut w, ServerCommand::Join { name: name.into(), team: TeamId(team) }).unwrap()
            };
            let (ada, _, eve) = (join("Ada", 0), join("Bea", 0), join("Eve", 1));
            let at = w.map.start(TeamId(0));
            let mut y = Self { w, at, loom: EntityId(0), ada, eve };
            // Bea stays tall, and far off.
            y.w.players.put(PlayerId(2), y.land(-100_000, 0));
            y.loom = y.build("hedgeweaver", 0, 0);
            y.build("chest", 4000, 0);
            y.small(ada, 0, -1700);
            y.small(eve, 20_000, 0);
            y
        }

        fn land(&self, x: i32, z: i32) -> Pos {
            let (x, z) = (self.at.x + x, self.at.z + z);
            Pos::new(x, self.w.map.height(x, z), z)
        }

        fn small(&mut self, who: PlayerId, x: i32, z: i32) {
            self.w.players.set_size(who, BodySize::Small {});
            let pos = self.land(x, z);
            self.w.players.put(who, pos);
        }

        fn build(&mut self, id: &str, x: i32, z: i32) -> EntityId {
            let (w, pos) = (&self.w, self.land(x, z));
            let machine = w.content.find_machine(id).unwrap();
            let kind = BuildKind::Machine { id: machine };
            let site = w.map.site_at(pos.x, pos.z);
            let plan = w.building.plan_block(&w.content, &*w.map, &[], TeamId(0), site, &kind, pos, 0).unwrap();
            let entity = EntityId(w.next_entity);
            self.w.next_entity += 1;
            self.w.building.commit(entity, plan);
            let (kind, team) = (machine, TeamId(0));
            self.w.change(site, SiteChange::AddMachine { entity, kind, deposit: None, team });
            entity
        }

        fn pull(&mut self, who: PlayerId, weave: bool) -> Result<(), Refusal> {
            let command = PlayerCommand::PullWeaver { entity: self.loom, weave };
            self.w.apply(&Command::Player { player: who, command }).map(|_| ())
        }

        fn ticks(&mut self, n: u32) {
            (0..u64::from(n) * STEPS_PER_TICK).for_each(|_| self.w.advance());
        }

        fn weave(&mut self) {
            self.pull(self.ada, true).unwrap();
            let whole = self.w.weaves[&self.loom].whole;
            self.ticks(whole);
            assert_eq!(self.w.weaves[&self.loom].now, Weaving::Woven {});
        }

        fn pos(&self, who: PlayerId) -> Pos {
            self.w.players.get(who).unwrap().pos
        }

        /// Walks straight that way for so many steps, or until there.
        fn walk(&mut self, who: PlayerId, x: i32, z: i32, steps: u32) -> bool {
            for _ in 0..steps {
                let at = self.pos(who);
                let (dx, dz) = (self.at.x + x - at.x, self.at.z + z - at.z);
                let most = dx.abs().max(dz.abs());
                let there = most < 150 * self.w.factor(who);
                let part = |d: i32| Axis::new(if there { 0 } else { (i64::from(d) * 127 / i64::from(most)) as i8 });
                let (right, forward) = (part(dx), part(dz));
                let command = PlayerCommand::Move { right, forward, turn: 0, jump: false, sprint: false };
                self.w.apply(&Command::Player { player: who, command }).unwrap();
                self.w.advance();
                if there {
                    return true;
                }
            }
            false
        }
    }

    #[test]
    fn the_lever_asks_who_pulls_it_and_the_skin_grows_and_opens() {
        let mut y = Yard::new();
        let (ada, eve) = (y.ada, y.eve);
        assert_eq!(y.pull(eve, true), Err(Refusal::NotYours {}));
        y.w.players.set_size(ada, BodySize::Tall {});
        assert_eq!(y.pull(ada, true), Err(Refusal::NotPossibleHere {}));
        y.small(ada, 0, -8000);
        assert_eq!(y.pull(ada, true), Err(Refusal::TooFar {}));
        y.small(ada, 0, -1700);
        y.pull(ada, true).unwrap();
        let whole = y.w.weaves[&y.loom].whole;
        assert!((10 * 20..=60 * 20).contains(&whole));
        y.ticks(whole - 1);
        assert!(y.w.skins.is_empty(), "solid only when it is done");
        y.ticks(1);
        assert!(y.w.skins.beneath(y.pos(ada)));
        assert!(!y.w.skins.beneath(y.pos(eve)));
        y.pull(ada, true).unwrap();
        y.pull(ada, false).unwrap();
        assert!(y.w.skins.is_empty());
        // Back again from the part that is left.
        y.ticks(whole / 4);
        y.pull(ada, true).unwrap();
        y.ticks(whole / 2);
        assert!(!y.w.skins.is_empty());
        y.pull(ada, false).unwrap();
        y.ticks(whole.div_ceil(2));
        assert!(y.w.weaves.is_empty());
    }

    #[test]
    fn the_team_walks_in_and_out_and_others_walk_on_it() {
        let mut y = Yard::new();
        let (ada, eve) = (y.ada, y.eve);
        y.weave();
        assert!(y.walk(ada, 0, -12_000, 600), "{:?}", y.pos(ada));
        assert!(!y.w.skins.beneath(y.pos(ada)));
        assert!(y.walk(ada, 0, -1700, 600));
        assert!(y.w.skins.beneath(y.pos(ada)));
        assert_eq!(y.pos(ada).y, y.w.map.height(y.pos(ada).x, y.pos(ada).z));

        // From outside nobody gets under it, whatever the side.
        for (x, z) in [(20_000, 0), (-15_000, 500), (4000, 15_000), (1000, -15_000)] {
            y.small(eve, x, z);
            for _ in 0..400 {
                y.walk(eve, 2000, 0, 1);
                assert!(!y.w.skins.beneath(y.pos(eve)), "{:?}", y.pos(eve));
            }
        }
        // Put down on top, it carries.
        let mut top = y.land(2000, 0);
        top.y += 20_000;
        y.w.players.put(eve, top);
        y.walk(eve, 2000, 0, 200);
        y.ticks(60);
        assert_eq!(Some(y.pos(eve).y), y.w.skins.surface(y.pos(eve).x, y.pos(eve).z));
        // Who was under it when it closed stays so, and who comes back to the world does not.
        y.small(eve, 2000, 1500);
        assert!(y.w.skins.beneath(y.pos(eve)));
        y.w.stand_free(eve);
        assert!(!y.w.skins.beneath(y.pos(eve)));
        y.w.stand_free(ada);
        assert!(y.w.skins.beneath(y.pos(ada)));
    }

    #[test]
    fn nobody_reaches_through_it_from_outside() {
        let mut y = Yard::new();
        y.weave();
        let who = |y: &Yard, pos| Who { id: y.eve, team: TeamId(1), pos };
        let (on, under) = (y.land(0, -1700).plus(Pos::new(0, 4000, 0)), y.land(0, -1700));
        assert!(y.w.is_covered(who(&y, on), y.loom));
        assert!(y.w.within_reach(who(&y, under), y.loom).is_ok());
        assert!(y.w.within_reach(who(&y, on), y.loom).is_err());
        y.pull(y.ada, false).unwrap();
        assert!(!y.w.is_covered(who(&y, on), y.loom));
    }

    fn hidden_by_veil(y: &Yard, entity: EntityId) -> bool {
        y.w.veils(TeamId(1), y.land(20_000, 0)).any(|(_, h)| h.contains(&entity))
    }

    #[test]
    fn strangers_are_not_told_of_what_lies_under_it() {
        let mut y = Yard::new();
        let chest = y.w.building.all().map(|(e, _)| e).find(|e| *e != y.loom).unwrap();
        let (inside, outside) = (y.land(4000, 0), y.land(20_000, 0));
        let hidden = |y: &Yard, team, from| y.w.veils(TeamId(team), from).any(|(_, h)| h.contains(&chest));
        // Until all is woven, everything is still told.
        y.pull(y.ada, true).unwrap();
        y.ticks(1);
        assert!(!y.w.hides(TeamId(1), outside, inside) && !hidden(&y, 1, outside));
        y.weave();
        assert!(y.w.hides(TeamId(1), outside, inside) && hidden(&y, 1, outside));
        assert!(y.w.hides_thing(TeamId(1), outside, chest) && !y.w.hides_thing(TeamId(0), outside, chest));
        // What is built there now is hidden before the skin is reckoned again, and the eye doesn't reach in.
        let late = y.build("chest", 0, 2500);
        assert!(!hidden_by_veil(&y, late) && y.w.hides_thing(TeamId(1), outside, late));
        let eve = crate::commands::Who { id: y.eve, team: TeamId(1), pos: outside };
        assert!(y.w.sees_there(eve, inside).is_err());
        // The own team is told, and so is who stands under it. What lies beside it is told to all.
        assert!(!y.w.hides(TeamId(0), outside, inside) && !hidden(&y, 0, outside));
        assert!(!y.w.hides(TeamId(1), inside, inside) && !hidden(&y, 1, inside));
        assert!(!y.w.hides(TeamId(1), outside, outside));
        y.pull(y.ada, false).unwrap();
        assert!(!y.w.hides(TeamId(1), outside, inside) && !hidden(&y, 1, outside));
    }

    #[test]
    fn somebody_tall_holds_it_up_and_is_held_by_it() {
        let mut y = Yard::new();
        let (bea, whole) = (PlayerId(2), y.w.number("weave_waits_seconds", 0) as u32 * 20);
        let stands = y.land(2000, 5000);
        y.w.players.put(bea, stands);
        y.pull(y.ada, true).unwrap();
        y.ticks(whole + 200);
        let events = y.w.take_events();
        assert!(events.iter().any(|e| matches!(e, Event::WeaverGaveUp { loom, .. } if *loom == y.loom)));
        y.ticks(600);
        assert!(y.w.weaves.is_empty() && y.w.skins.is_empty());

        let far = y.land(-100_000, 0);
        y.w.players.put(bea, far);
        y.weave();
        for _ in 0..600 {
            y.walk(bea, 2000, 0, 1);
            let (at, scale) = (y.pos(bea), SCALE);
            let mut inside = false;
            y.w.skins.solids(&ff_players::body(at, scale), &mut |_| inside = true);
            assert!(!inside, "{at:?}");
        }
    }

    #[test]
    fn what_is_built_later_comes_under_it_and_without_the_loom_it_is_gone() {
        let mut y = Yard::new();
        y.weave();
        let shed = y.build("chest", 8000, 0);
        y.ticks(2 * LOOKS_EVERY as u32);
        assert!(y.w.weaves[&y.loom].cover.hidden.contains(&shed));
        assert!(y.w.skins.beneath(y.land(8000, 0)));
        y.w.apply(&Command::Player { player: y.ada, command: PlayerCommand::Remove { entity: y.loom } }).unwrap();
        assert!(y.w.weaves.is_empty() && y.w.skins.is_empty());
    }

    #[test]
    fn off_and_on_again_can_still_be_saved() {
        let mut y = Yard::new();
        y.weave();
        for ticks in [0, 1] {
            y.pull(y.ada, false).unwrap();
            y.pull(y.ada, true).unwrap();
            y.ticks(ticks);
            let sections = y.w.sections();
            assert!(World::from_sections(y.w.content.clone(), y.w.map.clone(), &sections).is_ok());
        }
        assert_eq!(y.w.weaves[&y.loom].now, Weaving::Woven {});
    }

    #[test]
    fn a_skin_that_grows_swallows_no_stranger() {
        let mut y = Yard::new();
        y.weave();
        let there = y.land(10_000, 0);
        y.w.players.put(y.eve, there);
        assert!(!y.w.skins.beneath(there));
        y.build("chest", 8000, 0);
        y.ticks(2 * LOOKS_EVERY as u32);
        assert!(y.w.skins.beneath(there), "the skin reaches here now");
        assert!(!y.w.skins.beneath(y.pos(y.eve)), "{:?}", y.pos(y.eve));
    }

    #[test]
    fn a_save_goes_on_as_the_world_does() {
        let mut y = Yard::new();
        y.pull(y.ada, true).unwrap();
        for ticks in [37, 2000, 3] {
            y.ticks(ticks);
            if ticks == 3 {
                y.pull(y.ada, false).unwrap();
            }
            let sections = y.w.sections();
            let mut again = World::from_sections(y.w.content.clone(), y.w.map.clone(), &sections).unwrap();
            assert!(again.sections() == sections);
            assert_eq!(again.skins.surface(y.at.x, y.at.z), y.w.skins.surface(y.at.x, y.at.z));
            again.players.set_size(y.ada, BodySize::Small {});
            again.players.set_size(y.eve, BodySize::Small {});
            for _ in 0..120 {
                y.w.advance();
                again.advance();
            }
            assert!(again.sections() == y.w.sections());
        }
        // Damaged ones are refused.
        let good = y.w.weaves[&y.loom].clone();
        for spoil in [
            |w: &mut Weave| w.done = w.whole + 1,
            |w: &mut Weave| w.cover.squares.clear(),
            |w: &mut Weave| w.now = Weaving::Woven {},
            |w: &mut Weave| w.cover.passage = (i32::MAX, 0),
            |w: &mut Weave| w.cover.squares.values_mut().for_each(|woven| *woven = Woven::Skin { top: i32::MAX }),
            |w: &mut Weave| w.cover.squares.extend([((i32::MAX, i32::MIN), Woven::Fringe {})]),
        ] {
            let mut bad = good.clone();
            spoil(&mut bad);
            y.w.weaves.insert(y.loom, bad);
            assert!(World::from_sections(y.w.content.clone(), y.w.map.clone(), &y.w.sections()).is_err());
        }
    }

    #[test]
    fn raiders_get_in_by_the_passage_only_and_the_lever_stays_as_it_is() {
        let mut y = Yard::new();
        let (ada, eve, bea) = (y.ada, y.eve, PlayerId(2));
        y.weave();
        server(&mut y.w, ServerCommand::HourAhead { hour: HOUR, in_ticks: 400 });
        for player in [ada, bea, eve] {
            y.w.apply(&Command::Player { player, command: PlayerCommand::SignUp { hour: HOUR } }).unwrap();
        }
        y.ticks(400);
        let (raid, hour, raiders) = (5, HOUR, 1);
        let (team, side) = (TeamId(0), RaidSide::Raided {});
        server(&mut y.w, ServerCommand::RaidOpens { raid, hour, team, side, raiders });
        let now = y.w.tick();
        y.w.hours.raids.admit(now, ff_raids::RaidId(raid), eve).unwrap();
        assert_eq!(y.pull(ada, false), Err(Refusal::Busy {}));

        let way = y.w.weaves[&y.loom].cover.passage;
        let gate = Pos::new(way.0 * SQUARE_MM + 500 - y.at.x, 0, way.1 * SQUARE_MM + 500 - y.at.z);
        let out = Pos::new(gate.x.signum() * 1500 * i32::from(gate.x.abs() > gate.z.abs()), 0, 0);
        let out = if out.x == 0 { Pos::new(0, 0, gate.z.signum() * 1500) } else { out };
        // At the other side nothing opens.
        y.small(eve, -3 * gate.x - 10 * out.x, -3 * gate.z - 10 * out.z);
        for _ in 0..200 {
            y.walk(eve, 0, 0, 1);
            assert!(!y.w.skins.beneath(y.pos(eve)));
        }
        y.small(eve, gate.x + out.x, gate.z + out.z);
        assert!(!y.w.skins.beneath(y.pos(eve)));
        y.walk(eve, gate.x - out.x, gate.z - out.z, 120);
        assert!(y.w.skins.beneath(y.pos(eve)), "{gate:?} {:?}", y.pos(eve));
    }
}
