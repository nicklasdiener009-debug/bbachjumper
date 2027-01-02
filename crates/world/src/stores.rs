//! Making from chests in reach. What the bag lacks for something made by hand comes out of the own team's chests within
//! reach of the hands, straight into the work: never through the bag, and only when the work begins. Goods leave a chest
//! in the moment they are found there, and players come one after the other, so no piece is ever used twice.

use crate::commands::{Who, HAND_REACH_MM};
use crate::signs::Keeper;
use crate::World;
use ff_api::{EntityId, Event, PlayerId, Refusal, SiteChange, SiteId};
use ff_base::Pos;
use ff_content::{Amounts, ItemId, RecipeId};
use ff_players::Bag;
use std::collections::{BTreeMap, BTreeSet};

/// Work that waits for goods looks into the chests so often, in steps.
const LOOK_STEPS: u64 = 6;

/// So much of something from this chest.
type Lot = (SiteId, EntityId, ItemId, u32);

/// Where what something costs comes from.
pub(crate) struct Paid {
    bag: Bag,
    from_bag: Amounts,
    from_chests: Vec<Lot>,
}

impl World {
    /// Who may make something from chests. On an expedition nobody has any, and a raider from another world is a guest.
    fn has_chests(&self, id: PlayerId) -> bool {
        self.expedition.is_none() && !self.is_guest(id)
    }

    /// The chests somebody may use, the nearest first.
    fn own_chests(&self, who: Who) -> Vec<EntityId> {
        if !self.has_chests(who.id) {
            return vec![];
        }
        self.building.chests_near(&self.content, who.team, who.pos, HAND_REACH_MM)
    }

    /// Where all of this lies in these chests. `None` when there isn't enough.
    fn lots(&self, chests: &[EntityId], wanted: &Amounts) -> Option<Vec<Lot>> {
        let mut left: BTreeMap<ItemId, u32> = BTreeMap::new();
        for (item, n) in wanted.iter().filter(|(_, n)| *n > 0) {
            let sum = left.entry(*item).or_default();
            *sum = sum.checked_add(*n)?;
        }
        let mut lots = vec![];
        if left.is_empty() {
            return Some(lots);
        }
        for &chest in chests {
            let Some(site) = self.building.get(chest).map(|b| b.site) else { continue };
            for there in self.factory.takeable(&self.content, chest) {
                let Some(want) = left.get_mut(&there.item) else { continue };
                let amount = there.amount.min(*want);
                let change = SiteChange::Take { entity: chest, item: there.item, amount };
                if amount == 0 || self.factory.check(&self.content, site, &change).is_err() {
                    continue;
                }
                *want -= amount;
                lots.push((site, chest, there.item, amount));
            }
            left.retain(|_, n| *n > 0);
            if left.is_empty() {
                return Some(lots);
            }
        }
        None
    }

    /// The goods are somewhere else now. `lots` has just been worked out, so they are there.
    fn empty_lots(&mut self, lots: Vec<Lot>) {
        for (site, entity, item, amount) in lots {
            let had = self.kept(Keeper::Thing { entity }, item);
            self.signs_go(Keeper::Thing { entity }, None, (item, amount.into(), had), None);
            self.change(site, SiteChange::Take { entity, item, amount });
        }
    }

    /// Checks that the bag, and what it lacks the chests in reach, hold all of this.
    pub(crate) fn can_pay(&self, who: Who, cost: &Amounts) -> Result<Paid, Refusal> {
        let mut bag = self.players.get(who.id).ok_or(Refusal::NotInGame {})?.bag.clone();
        let (from_bag, lacking) = bag.share(cost);
        let chests = if lacking.is_empty() { vec![] } else { self.own_chests(who) };
        let from_chests = self.lots(&chests, &lacking).ok_or(Refusal::NotEnoughItems {})?;
        bag.take(&from_bag)?;
        Ok(Paid { bag, from_bag, from_chests })
    }

    /// Takes what `can_pay` has found, before anything else changes.
    pub(crate) fn pay(&mut self, who: Who, paid: Paid) {
        for (item, n) in &paid.from_bag {
            self.count(|b| &mut b.used, &[(*item, *n)]);
        }
        for (_, _, item, n) in &paid.from_chests {
            self.count(|b| &mut b.used, &[(*item, *n)]);
        }
        self.set_bag(who, paid.bag);
        self.empty_lots(paid.from_chests);
    }

    /// Whether a new wish to make this by hand has its goods, in the bag or in a chest in reach. A wish behind others
    /// may wait for what they make.
    pub(crate) fn has_for(&self, who: Who, recipe: RecipeId, skilled: bool) -> Result<(), Refusal> {
        // What hands can't make at all is refused for that, elsewhere.
        let by_hand = skilled || self.content.recipe(recipe).is_some_and(|r| r.by_hand);
        if !by_hand || self.players.crafting(who.id).next().is_some() {
            return Ok(());
        }
        let Some((player, made)) = self.players.get(who.id).zip(self.content.recipe(recipe)) else { return Ok(()) };
        let (_, lacking) = player.bag.share(&made.inputs);
        match self.lots(&self.own_chests(who), &lacking) {
            Some(_) => Ok(()),
            None => Err(Refusal::NotEnoughItems {}),
        }
    }

    /// Before a step of the players: begins the work for which the bag alone has too little. Not for those who couldn't
    /// take anything out of a chest now: armed, fallen, steering a spider or `carried` by something.
    pub(crate) fn work_from_chests(
        &mut self,
        paces: &BTreeMap<(PlayerId, RecipeId), u32>,
        carried: &BTreeMap<PlayerId, Pos>,
    ) {
        if self.expedition.is_some() {
            return;
        }
        let working: BTreeSet<PlayerId> = paces.keys().map(|(id, _)| *id).collect();
        for id in working {
            let busy = self.fights.is_armed(id) || self.fights.has_fallen(id) || self.steers(id).is_some();
            let Some(p) = self.players.get(id).filter(|p| p.here && !p.put_away) else { continue };
            if busy || carried.contains_key(&id) {
                continue;
            }
            let who = Who { id, team: p.team, pos: p.pos };
            let pace = |recipe| paces.get(&(id, recipe)).copied().unwrap_or(0);
            let (jobs, overtaken) = self.players.lacks(&self.content, id, &pace);
            // Now and then, each player in another step; at once when a later job is about to go first.
            let turn = (self.step + u64::from(id.0)).is_multiple_of(LOOK_STEPS);
            if jobs.is_empty() || !(turn || overtaken) {
                continue;
            }
            let chests = self.own_chests(who);
            // Every job waits for goods and nothing can go on. Goods that turn up later are not taken for an old wish.
            let mut dry = !overtaken && jobs.len() == self.players.crafting(id).count();
            for (place, lacking) in jobs {
                let Some(lots) = self.lots(&chests, &lacking) else { continue };
                dry = false;
                // false: what was begun before can't come back into the bag yet
                if self.players.begin(&self.content, id, place, &pace) {
                    self.empty_lots(lots);
                    break;
                }
            }
            if let Some(recipe) = dry.then(|| self.players.abandon(id)).flatten() {
                self.tell(id, Event::CraftStopped { recipe });
            }
        }
    }
}
