//! Chests at the places of the big map: ruins, caves, villages and so on (spots of the kind
//! "cache" in the map). Whoever walks up to a full one gets what it holds, and it fills
//! again after a while. Reaching for it does the same.
//!
//! Small finds all over the land work the same way (spots of the kind "forage"): herbs, fallen
//! branches, a bundle that somebody lost. They are back sooner.

use crate::commands::{Who, HAND_REACH_MM};
use crate::World;
use ff_api::{Event, PlayerId, Refusal, Stack};
use ff_base::{Pos, Rng, STEPS_PER_SECOND};
use std::collections::BTreeMap;

/// How near to a chest one has to come, over the ground and in height.
const REACH_MM: u32 = 1600;
const HIGHER_MM: u32 = 1500;

/// The emptied chests, by where they are, with the step at which each is full again.
pub(crate) type Emptied = BTreeMap<(i32, i32, i32), u64>;

impl World {
    /// Whether the chest at this spot is waiting to be filled again.
    pub fn cache_is_empty(&self, at: Pos) -> bool {
        self.emptied.get(&(at.x, at.y, at.z)).is_some_and(|full| *full > self.step)
    }

    /// Whether a full chest is here, and not just something that grows or lies about.
    pub(crate) fn cache_gives(&self, at: Pos, place: &str) -> bool {
        let kind = place.rsplit_once('_').map_or(place, |(kind, _)| kind);
        let content = &self.content;
        !self.cache_is_empty(at)
            && !content.cache_goods(kind).is_empty()
            && content.cache_refill_minutes(kind) >= content.cache_refill_minutes("")
    }

    /// Once a second.
    pub(crate) fn open_caches(&mut self) {
        if !self.step.is_multiple_of(STEPS_PER_SECOND) {
            return;
        }
        let step = self.step;
        self.emptied.retain(|_, full| *full > step);
        let map = std::sync::Arc::clone(&self.map);
        // Who is on a raid takes nothing on the way.
        let there: Vec<(PlayerId, Pos)> = self
            .players
            .all()
            .filter(|(id, p)| p.here && !p.put_away && !self.fights.has_fallen(*id))
            .filter(|(id, _)| !self.hours.raids.visitors().any(|(visitor, ..)| visitor == *id))
            .map(|(id, p)| (id, p.pos))
            .collect();
        for (player, pos) in there {
            for spot in map.blocks().finds_near(pos, REACH_MM) {
                let at = spot.pos;
                if pos.y.abs_diff(at.y) <= HIGHER_MM && !self.cache_is_empty(at) {
                    _ = self.open_cache(player, at, &spot.place, spot.tier);
                }
            }
        }
    }

    /// The same for whoever reaches for it, from a little further away.
    pub(crate) fn pick_up_find(&mut self, who: Who, at: Pos) -> Result<(), Refusal> {
        if !who.pos.within(at, HAND_REACH_MM) {
            return Err(Refusal::TooFar {});
        }
        if self.hours.raids.visitors().any(|(visitor, ..)| visitor == who.id) {
            return Err(Refusal::NotPossibleHere {});
        }
        let map = std::sync::Arc::clone(&self.map);
        let spot = map.blocks().finds_near(at, 0).find(|s| s.pos == at).ok_or(Refusal::NoSuchThing {})?;
        if self.cache_is_empty(at) {
            return Err(Refusal::NoSuchThing {});
        }
        self.open_cache(who.id, at, &spot.place, spot.tier)
    }

    /// What the find at a place holds, if that is always the same.
    pub fn goods_at(&self, at: Pos) -> Option<ff_content::ItemId> {
        let spot = self.map.blocks().finds_near(at, 0).find(|s| s.pos == at)?;
        let kind = spot.place.rsplit_once('_').map_or(&*spot.place, |(kind, _)| kind);
        match self.content.cache_goods(kind)[..] {
            [(item, _)] => Some(item),
            _ => None,
        }
    }

    /// The chest stays full when the bag has no room for all of it.
    fn open_cache(&mut self, player: PlayerId, at: Pos, place: &str, tier: u8) -> Result<(), Refusal> {
        let content = std::sync::Arc::clone(&self.content);
        let kind = place.rsplit_once('_').map_or(place, |(kind, _)| kind);
        let goods = content.cache_goods(kind);
        if goods.is_empty() {
            return Err(Refusal::NoSuchThing {});
        }
        let refill = u64::from(content.cache_refill_minutes(kind)) * 60 * STEPS_PER_SECOND;
        // Another lot after every filling.
        let mut rng = Rng::new(self.seed, &format!("cache {} {} {} {}", at.x, at.y, at.z, self.step / refill));
        let (item, amount) = goods[rng.below(goods.len() as u64) as usize];
        let amount = amount.saturating_mul(u32::from(tier) + 1) / 2;
        let more = self.able(player, ff_content::Ability::Thorough);
        let amount = if more { amount * self.number_of(player, "skill_chest_pct", 100) as u32 / 100 } else { amount };
        let Some(bag) = self.players.bag_mut(player) else { return Err(Refusal::NotInGame {}) };
        bag.add(&content, &[Stack { item, amount }]).map_err(|_| Refusal::NoRoom {})?;
        self.emptied.insert((at.x, at.y, at.z), self.step + refill);
        self.count(|b| &mut b.gathered, &[(item, amount)]);
        self.practise(player, crate::skills::EXPLORING, "skill_for_chest");
        self.read_old_map(player, at);
        self.tell(player, Event::GotItems { item, amount });
        Ok(())
    }
}
