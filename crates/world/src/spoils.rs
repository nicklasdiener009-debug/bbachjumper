//! What is to be had on an expedition. A chest stays sealed until somebody takes from it. What is in it follows from the
//! round, the chest and the stage of the team that opens it, so a team finds goods of its own time, and what a player
//! is shown is what they get. Then it is drawn for good, and what they leave is there for the next.
//!
//! Drawings are the finds that count at home: each teaches the team one recipe or plan that nobody can research.

use crate::guards::{flat, Kind};
use crate::wagons::crate_of;
use crate::World;
use ff_api::{EntityId, Event, PlayerId, Refusal, ServerCommand, Stack, TeamId};
use ff_base::{wire_struct, Pos, Rng};
use ff_content::{Content, ItemId, Loot, Rare, StageId, UnlockId, DRAWING, SURVEY_MAP};
use ff_terrain::Spot;
use std::collections::{BTreeMap, BTreeSet};

/// The chances of the tables are of so many.
const ALL: u64 = 10_000;
/// Arrows that an archer has left.
const QUIVER: u32 = 10;

wire_struct! {
    /// How far a team is at home.
    pub struct Ahead {
        pub stage: StageId,
        /// What it can make already, of all that lies in chests.
        pub makes: BTreeSet<ItemId>,
    }
}

wire_struct! {
    /// The chests of a round.
    #[derive(Default)]
    pub struct Spoils {
        /// Those that nobody has taken from.
        pub sealed: BTreeSet<EntityId>,
        /// What is left in the others. An empty one is in neither.
        pub open: BTreeMap<EntityId, Vec<Stack>>,
        pub teams: BTreeMap<TeamId, Ahead>,
    }
}

fn order(content: &Content, stage: StageId) -> u32 {
    content.stage(stage).map_or(0, |s| s.order)
}

/// What is certain to be in a crate, and how likely a key part is.
type Sure<'a> = (&'a str, u32);

fn all_sealed(spots: &[Spot]) -> impl Iterator<Item = (EntityId, &Spot)> {
    (1..).map(EntityId).zip(spots).filter(|(_, s)| s.kind == "chest")
}

impl World {
    pub(crate) fn seal_chests(&self, loot: &Loot) -> Result<Spoils, Refusal> {
        let first = self.first_stage().ok_or(Refusal::Invalid {})?;
        let mut sealed = BTreeSet::new();
        for (id, spot) in all_sealed(&self.map.blocks().spots) {
            loot.of(first, spot.tier).ok_or(Refusal::Invalid {})?;
            sealed.insert(id);
        }
        Ok(Spoils { sealed, ..Spoils::default() })
    }

    /// Whether these can be the chests of the round that the world holds.
    pub(crate) fn spoils_fit(&self, spoils: &Spoils) -> bool {
        let spots = &self.map.blocks().spots;
        let chest = |id: &EntityId| {
            let spot = (id.0 as usize).checked_sub(1).and_then(|n| spots.get(n));
            spot.is_some_and(|s| s.kind == "chest")
                || self.expedition.as_ref().is_some_and(|e| self.is_crate(&e.loot, *id))
        };
        let good = |s: &Stack| s.amount > 0 && self.content.item(s.item).is_some();
        spoils.sealed.iter().all(chest)
            && spoils
                .open
                .iter()
                .all(|(id, left)| chest(id) && !spoils.sealed.contains(id) && !left.is_empty() && left.iter().all(good))
            && spoils.teams.values().all(|t| self.content.stage(t.stage).is_some())
    }

    fn first_stage(&self) -> Option<StageId> {
        (0..self.content.stages.len()).map(|n| StageId(n as u16)).min_by_key(|s| order(&self.content, *s))
    }

    /// What the server of a round has to know of a team that sets off to it.
    pub fn ahead(&self, team: TeamId) -> Option<ServerCommand> {
        let progress = self.progress.team(team)?;
        let loot = self.content.expedition_loot()?;
        let goods: BTreeSet<ItemId> = loot.crates().flat_map(|(_, _, c)| &c.goods).map(|(item, _)| *item).collect();
        let known = (0u16..).zip(&self.content.recipes).filter(|(n, _)| progress.may_make(ff_content::RecipeId(*n)));
        let made: BTreeSet<ItemId> = known.flat_map(|(_, r)| &r.outputs).map(|(item, _)| *item).collect();
        Some(ServerCommand::TeamAhead {
            team,
            stage: progress.stage(),
            makes: goods.intersection(&made).copied().collect(),
        })
    }

    pub(crate) fn team_ahead(&mut self, team: TeamId, stage: StageId, makes: &[ItemId]) -> Result<(), Refusal> {
        self.content.stage(stage).ok_or(Refusal::Invalid {})?;
        let e = self.expedition.as_mut().ok_or(Refusal::NotPossibleHere {})?;
        e.spoils.teams.insert(team, Ahead { stage, makes: makes.iter().copied().collect() });
        Ok(())
    }

    pub(crate) fn team_wants(&mut self, team: TeamId, kinds: &[u8]) -> Result<(), Refusal> {
        let e = self.expedition.as_mut().ok_or(Refusal::NotPossibleHere {})?;
        if kinds.iter().any(|k| *k == 0 || usize::from(*k) > e.loot.kinds().len()) {
            return Err(Refusal::Invalid {});
        }
        e.wants.entry(team).or_default().extend(kinds);
        Ok(())
    }

    /// Draws what lies in a chest of this tier for a team. `rare_pct`: how much more likely rare things are.
    fn draw_loot(&self, team: TeamId, tier: u8, rare_pct: u64, sure: Option<Sure>, rng: &mut Rng) -> Vec<Stack> {
        let Some(e) = &self.expedition else { return vec![] };
        let ahead = e.spoils.teams.get(&team);
        let Some(stage) = ahead.map(|a| a.stage).or_else(|| self.first_stage()) else { return vec![] };
        // the goods of the latest stage of which the team makes something: it never finds what it has yet to learn
        let mut stages: Vec<StageId> = e.loot.crates().filter(|c| c.1 == tier).map(|c| c.0).collect();
        stages.retain(|s| order(&self.content, *s) <= order(&self.content, stage));
        stages.sort_by_key(|s| std::cmp::Reverse(order(&self.content, *s)));
        let choices = |s: &StageId| {
            let goods = e.loot.of(*s, tier).into_iter().flat_map(|c| c.goods.iter().copied());
            goods.filter(|(item, _)| ahead.is_none_or(|a| a.makes.contains(item))).collect::<Vec<_>>()
        };
        let goods = stages.iter().map(choices).find(|c| !c.is_empty());
        // a team that can make none of it yet finds the plainest
        let plainest = || Some(e.loot.of(*stages.last()?, tier)?.goods.clone());
        let mut found: BTreeMap<ItemId, u32> = BTreeMap::new();
        if let Some(goods) = goods.or_else(plainest) {
            let (item, amount) = goods[rng.below(goods.len() as u64) as usize];
            found.insert(item, amount);
        }
        let map = self.map.site(ff_api::SiteId(0)).map_or("", |s| s.id.as_str());
        let wants = e.wants.get(&team).cloned().unwrap_or_default();
        let is_sure = |r: &Rare| sure.is_some_and(|(kind, _)| r.kind == kind);
        let mut rares: Vec<&Rare> = e.loot.of(stage, tier).into_iter().flat_map(|c| &c.rare).collect();
        if sure.is_some() && !rares.iter().any(|r| is_sure(r)) {
            // of the first stage that has any
            let mut later: Vec<_> = e.loot.crates().filter(|c| c.1 == tier).collect();
            later.sort_by_key(|c| order(&self.content, c.0));
            rares.extend(later.iter().flat_map(|(.., c)| &c.rare).find(|r| is_sure(r)));
        }
        for rare in rares {
            let pct = u64::from(e.loot.strength(map, rare.kind)) * u64::from(e.loot.asked(&wants, rare.kind));
            let chance = u64::from(rare.chance) * pct * rare_pct / 1_000_000;
            let key = sure.filter(|_| rare.kind == "key_part").map_or(0, |(_, pct)| u64::from(pct) * ALL / 100);
            let hit = rng.below(ALL) < chance.max(key) || is_sure(rare);
            let mut at = rng.below(rare.one_of.iter().map(|(.., w)| u64::from(*w)).sum::<u64>().max(1));
            for &(item, amount, weight) in rare.one_of.iter().filter(|_| hit) {
                if at < u64::from(weight) {
                    *found.entry(item).or_default() += amount;
                    break;
                }
                at -= u64::from(weight);
            }
        }
        found.into_iter().map(|(item, amount)| Stack { item, amount }).collect()
    }

    fn in_chest(&self, team: TeamId, chest: EntityId) -> Option<Vec<Stack>> {
        let e = self.expedition.as_ref()?;
        if !e.spoils.sealed.contains(&chest) {
            return e.spoils.open.get(&chest).cloned();
        }
        let wagon = crate_of(chest).and_then(|n| e.loot.wagons.get(usize::from(n)));
        let (tier, sure) = match wagon {
            Some(w) => (w.tier, Some((w.sure.as_str(), w.key_part_chance_pct))),
            None => (self.map.blocks().spots[chest.0 as usize - 1].tier, None),
        };
        let stage = e.spoils.teams.get(&team).map_or(0, |a| order(&self.content, a.stage));
        let mut rng = Rng::new(self.seed, &format!("chest {} {stage}", chest.0));
        Some(self.draw_loot(team, tier, 100, sure, &mut rng))
    }

    /// What a player sees in the chests that are this near, one line for each thing.
    pub fn chests(&self, player: PlayerId, within_mm: u64) -> impl Iterator<Item = (EntityId, Pos, Stack)> + '_ {
        let me = self.players.get(player).map(|p| (p.team, p.pos));
        let all = self.expedition.iter().flat_map(|e| e.spoils.sealed.iter().chain(e.spoils.open.keys()));
        let spots = all.filter_map(|id| Some((*id, self.chest_at(*id)?)));
        spots.flat_map(move |(id, at)| {
            let near = me.filter(|(_, pos)| at.within(*pos, within_mm));
            let what = near.and_then(|(team, _)| self.in_chest(team, id)).unwrap_or_default();
            what.into_iter().map(move |stack| (id, at, stack))
        })
    }

    /// Where the chests of the round stand from which the last thing was taken, so that their lids can be shown
    /// open.
    pub fn emptied_round_chests(&self, near: Pos, within_mm: u64) -> impl Iterator<Item = Pos> + '_ {
        let spots = self.expedition.iter().flat_map(|e| {
            let gone = |id| !e.spoils.sealed.contains(&id) && !e.spoils.open.contains_key(&id);
            all_sealed(&self.map.blocks().spots).filter(move |(id, _)| gone(*id))
        });
        spots.map(|(_, s)| s.pos).filter(move |at| at.within(near, within_mm))
    }

    /// `None` for a crate while its wagon drives.
    fn chest_at(&self, id: EntityId) -> Option<Pos> {
        if crate_of(id).is_some() {
            return self.crate_at(id);
        }
        (id.0 as usize).checked_sub(1).and_then(|n| self.map.blocks().spots.get(n)).map(|s| s.pos)
    }

    pub(crate) fn take_chest(
        &mut self,
        player: PlayerId,
        pos: Pos,
        entity: EntityId,
        stack: Stack,
    ) -> Result<(), Refusal> {
        let team = self.players.get(player).ok_or(Refusal::NotInGame {})?.team;
        let mut inside = self.in_chest(team, entity).ok_or(Refusal::NoSuchThing {})?;
        // before anything else, or the answers would tell what lies in a chest far away
        self.reaches(player, pos, self.chest_at(entity).ok_or(Refusal::Busy {})?)?;
        let line = inside.iter_mut().find(|s| s.item == stack.item && stack.amount > 0 && s.amount >= stack.amount);
        line.ok_or(Refusal::NotEnoughItems {})?.amount -= stack.amount;
        self.players.bag_mut(player).expect("present").add(&self.content, &[stack])?;
        let e = self.expedition.as_mut().expect("a round");
        if e.spoils.sealed.remove(&entity) {
            // from here on it is really there
            for s in &inside {
                e.found(s.item, s.amount);
            }
            e.found(stack.item, stack.amount);
        }
        inside.retain(|s| s.amount > 0);
        if inside.is_empty() {
            e.spoils.open.remove(&entity);
        } else {
            e.spoils.open.insert(entity, inside);
        }
        self.tell(player, Event::GotItems { item: stack.item, amount: stack.amount });
        Ok(())
    }

    /// What a chest of the round is worth to a team on average, rare things too.
    pub(crate) fn chest_worth(&self, loot: &Loot, stage: StageId) -> u64 {
        let value = |item: ItemId| u64::from(self.content.item(item).map_or(0, |i| i.value));
        let map = self.map.site(ff_api::SiteId(0)).map_or("", |s| s.id.as_str());
        let of = |spot: &Spot| {
            let Some(c) = loot.of(stage, spot.tier) else { return 0 };
            let goods = c.goods.iter().map(|(i, n)| value(*i) * u64::from(*n)).sum::<u64>();
            let rare = c.rare.iter().map(|r| {
                let weights = r.one_of.iter().map(|(.., w)| u64::from(*w)).sum::<u64>().max(1);
                let worth = r.one_of.iter().map(|(i, n, w)| value(*i) * u64::from(*n * *w)).sum::<u64>();
                let chance = (u64::from(r.chance) * u64::from(loot.strength(map, r.kind)) / 100).min(ALL);
                worth * chance / (weights * ALL)
            });
            goods / (c.goods.len().max(1) as u64) + rare.sum::<u64>()
        };
        let chests: Vec<u64> = all_sealed(&self.map.blocks().spots).map(|(_, s)| of(s)).collect();
        chests.iter().sum::<u64>().div_ceil(chests.len().max(1) as u64)
    }

    /// 0 where there are no chests: then there is no danger either.
    pub(crate) fn plain_chest_worth(&self, loot: &Loot) -> u64 {
        self.first_stage().map_or(0, |stage| self.chest_worth(loot, stage))
    }

    /// The same for the team of this player, or `else_` when nobody has told how far it is.
    pub(crate) fn chest_worth_for(&self, player: PlayerId, else_: u64) -> u64 {
        let Some(e) = &self.expedition else { return else_ };
        let team = self.players.get(player).map(|p| p.team);
        let ahead = team.and_then(|t| e.spoils.teams.get(&t));
        ahead.map_or(else_, |a| self.chest_worth(&e.loot, a.stage).max(1))
    }

    /// What a guard leaves when it falls for the first time, for the team of whoever stands nearest: a captain a
    /// chest's worth of its building with better luck, another now and then something small.
    pub(crate) fn guard_leaves(&self, id: PlayerId) -> Vec<Stack> {
        let Some(e) = &self.expedition else { return vec![] };
        let Some(at) = e.guards.get(&id).map(|g| g.pos) else { return vec![] };
        let near = e.round.inside_players().filter_map(|p| self.players.get(p));
        let Some(team) = near.min_by_key(|p| flat(p.pos, at)).map(|p| p.team) else { return vec![] };
        let of_wagon = crate::wagons::crew_of(id).and_then(|(n, _)| e.loot.wagons.get(usize::from(n))).map(|w| w.tier);
        let of_spot = || self.guard_places().find(|(other, _)| *other == id).map(|(_, spot)| spot.tier);
        let Some(tier) = of_wagon.or_else(of_spot) else { return vec![] };
        let mut rng = Rng::new(self.seed, &format!("guard {}", id.0));
        let kind = self.guard_kind(id);
        if kind == Kind::Captain {
            return self.draw_loot(team, tier, self.number("expedition_captain_rare_pct", 300), None, &mut rng);
        }
        if rng.below(100) >= self.number("expedition_guard_leaves_pct", 30) {
            return vec![];
        }
        if kind == Kind::Archer {
            return self.content.find_item("arrow").map(|item| Stack { item, amount: QUIVER }).into_iter().collect();
        }
        let stage = e.spoils.teams.get(&team).map(|a| a.stage).or_else(|| self.first_stage());
        let of = stage.and_then(|s| e.loot.of(s, tier));
        let Some(cures) = of.and_then(|c| c.rare.iter().find(|r| r.kind == "treatment")) else { return vec![] };
        let (item, ..) = cures.one_of[rng.below(cures.one_of.len() as u64) as usize];
        vec![Stack { item, amount: 1 }]
    }

    /// Survey maps that somebody brings home: each puts the nearest places that nobody of the team has been to on its
    /// map, and gives their number. When there is none left, a map is an old drawing.
    pub(crate) fn read_maps(&mut self, player: PlayerId, goods: &mut BTreeMap<ItemId, u64>) -> u8 {
        let Some(maps) = self.content.find_item(SURVEY_MAP).and_then(|item| goods.remove(&item)) else { return 0 };
        let Some(team) = self.players.get(player).map(|p| p.team) else { return 0 };
        let each = self.number("expedition_map_places", 4) as usize;
        let mut shown = 0u8;
        for _ in 0..maps.min(1000) {
            let new = self.show_places(team, each);
            shown = shown.saturating_add(new);
            if let Some(drawing) = self.content.find_item(DRAWING).filter(|_| new == 0) {
                *goods.entry(drawing).or_default() += 1;
            }
        }
        shown
    }

    /// Old drawings that somebody brings home: each teaches the team something it could only find. When there is nothing
    /// left for it to find, a drawing is worth a key part.
    pub(crate) fn read_drawings(&mut self, player: PlayerId, goods: &mut BTreeMap<ItemId, u64>) -> Vec<UnlockId> {
        let Some(count) = self.content.find_item(DRAWING).and_then(|item| goods.remove(&item)) else {
            return vec![];
        };
        let Some(team) = self.players.get(player).map(|p| p.team) else { return vec![] };
        let known = |w: &Self| w.progress.team(team).map(|t| t.unlocked().clone()).unwrap_or_default();
        let before = known(self);
        let mut rng = Rng::new(self.seed, &format!("drawings {} {}", player.0, self.step));
        // no bag holds more
        for _ in 0..count.min(1000) {
            let any = self.progress.could_find(&self.content, team).next().is_some();
            for (part, n) in self.rare_goods(team, &mut rng, any.into(), (!any).into()) {
                *goods.entry(part).or_default() += u64::from(n);
            }
        }
        known(self).difference(&before).copied().collect()
    }
}
