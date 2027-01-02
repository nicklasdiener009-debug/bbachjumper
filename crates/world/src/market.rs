//! The Market Hall's prices (`ff-economy`): what the machines of each team make moves them,
//! and so does what is sold.

use crate::World;
use ff_api::{Refusal, SiteChange, TeamId};
use ff_content::{Amounts, Content, ItemId};
use ff_economy::{Error, Market, Rules, DATA};
use ff_terrain::Map;

/// The seats of the book: one for each team the land has room for, four or five.
pub(crate) fn new(content: &Content, map: &Map) -> Option<Market> {
    let teams: Vec<TeamId> = (0..map.starts().clamp(4, 5)).map(TeamId).collect();
    Market::new(Rules::load(content, DATA).ok()?, &teams).ok()
}

/// A good whose price moves, as one team sees it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MarketGood {
    pub item: ItemId,
    /// Percent of the good's value.
    pub percent: u8,
    /// Pieces that still sell above 100 percent: made by this team since the last bell.
    pub fresh: u32,
}

#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct MarketView {
    /// The tick of the next bell. Zero without a market.
    pub next_bell: u64,
    /// Coins the team still gets in full until then; after that only a part.
    pub full_left: u64,
    pub goods: Vec<MarketGood>,
}

impl World {
    pub fn market_view(&self, team: TeamId) -> MarketView {
        let Some(m) = &self.market else { return MarketView::default() };
        let Some(full_left) = m.full_left(team) else { return MarketView::default() };
        let good = |item| {
            let percent = m.price(item)?.index.clamp(0, 255) as u8;
            Some(MarketGood { item, percent, fresh: m.fresh(team, item).min(u32::MAX.into()) as u32 })
        };
        MarketView { next_bell: m.next_bell(), full_left, goods: m.goods().filter_map(good).collect() }
    }

    /// All coins made so far (what every team has, and what was spent), and those taken out again by buying. Nothing
    /// else moves or removes coins: teams trade goods, never money.
    pub fn money(&self) -> (u64, u64) {
        let teams = self.progress.teams().filter_map(|t| self.progress.team(t));
        let held = teams.fold(0u64, |sum, t| sum.saturating_add(t.coins()));
        (held.saturating_add(self.retired), self.retired)
    }

    /// After the factories have computed a tick: the bell, and what their machines made.
    pub(crate) fn tick_market(&mut self) {
        let tick = self.tick();
        let Some(market) = &mut self.market else { return };
        // The factory just finished [tick-1, tick). Drain it before closing
        // either the price book or the order half at this boundary.
        let terms = ff_economy::orders::Terms::load(&self.content);
        let bell = market.bell();
        let call = self
            .calls
            .list
            .iter()
            .find(|c| self.calls.played < c.ends)
            .and_then(|c| self.content.calls.iter().find(|k| k.id == c.kind).map(|k| (c, k)));
        for (site, (team, _)) in &self.sites.held {
            for (machine, recipe, runs) in self.factory.finished(*site) {
                let Some(recipe) = self.content.recipe(recipe) else { continue };
                for (item, amount) in &recipe.outputs {
                    if market.price(*item).is_none() {
                        continue;
                    }
                    let n = u64::from(*amount) * u64::from(runs);
                    let reserved = terms.as_ref().is_some_and(|terms| {
                        let terms = self.contracts.books.get(team).and_then(|b| b.terms.as_ref()).unwrap_or(terms);
                        self.contracts.seats.entry(*team).or_default().made(terms, *item, Some(machine), n)
                    });
                    let held = if reserved {
                        n
                    } else if let Some((c, k)) =
                        call.filter(|(c, k)| k.wants == *item && c.teams.get(team).is_none_or(|s| !s.answered))
                    {
                        self.contracts.books.entry(*team).or_default().reserve(c.number, k.amount, n)
                    } else {
                        0
                    };
                    let _ = market.batch(bell, *team, *item, n, held);
                }
            }
        }
        self.sell_arrivals();
        if let Some(market) = &mut self.market {
            let _ = market.advance_to(tick);
        }
    }

    /// Take only the front piece at the Hall door. A refused sale stays on
    /// the belt. The ordinary Take change keeps site mirrors in lockstep.
    fn sell_arrivals(&mut self) {
        let Some(kind) = self.content.find_machine(crate::commands::MARKET) else { return };
        let halls = self.building.of_kinds(std::iter::once(ff_building::Kind::Machine(kind)));
        let mut arrivals = Vec::new();
        for hall in halls {
            for entity in self.building.removal(hall) {
                let Some(line) = self.building.get(entity) else { continue };
                let ff_building::Shape::Line { to, .. } = &line.shape else { continue };
                if to.entity != hall || self.sites.held.get(&line.site).is_none_or(|(t, _)| *t != line.team) {
                    continue;
                }
                let Some(belt) = self.factory.belt_view(entity) else { continue };
                if let Some(&(item, at, _)) = belt.items.first() {
                    if at == belt.travel {
                        arrivals.push((line.site, hall, to.port, item, entity, line.team));
                    }
                }
            }
        }
        arrivals.sort_unstable();
        for (site, _, _, item, entity, team) in arrivals {
            let change = SiteChange::Take { entity, item, amount: 1 };
            let items = vec![(item, 1)];
            if self.factory.check(&self.content, site, &change).is_ok() && self.sell_at_market(team, &items).is_ok() {
                self.change(site, change);
                self.count(|b| &mut b.sold, &items);
            }
        }
    }

    /// Pays a team for goods that have left a bag.
    pub(crate) fn sell_at_market(&mut self, team: TeamId, items: &Amounts) -> Result<(), Refusal> {
        let rows: Vec<(ItemId, u64)> = items.iter().map(|(item, n)| (*item, u64::from(*n))).collect();
        let no = |e| match e {
            Error::Overflow => Refusal::NoRoom {},
            _ if items.iter().any(|(_, n)| *n == 0) => Refusal::Invalid {},
            _ => Refusal::NotPossibleHere {},
        };
        let seated = self.market.as_ref().filter(|m| m.full_left(team).is_some());
        let Some(market) = seated else {
            // No market for this content or this team: everything is paid at its value.
            return self.progress.sell(&self.content, team, items).map(|_| ());
        };
        let bell = market.bell();
        let coins = market.quote(bell, team, &rows).map_err(no)?.coins;
        self.progress.earn(team, coins)?;
        let market = self.market.as_mut().expect("seen above");
        market.sell(bell, team, &rows, &mut 0).map_err(no)?;
        self.note_imports(team, items);
        Ok(())
    }

    /// The bytes for a save, or `None` while the market is as it would be had nobody ever
    /// made or sold anything.
    pub(crate) fn market_state(&self) -> Option<Vec<u8>> {
        let market = self.market.as_ref()?;
        let mut untouched = new(&self.content, &self.map)?;
        untouched.advance_to(market.tick()).ok()?;
        (untouched != *market).then(|| market.save_totals())
    }

    /// Takes up the market of a save. Without one, or with one from other content or other
    /// tuning, the market starts anew at the world's time.
    pub(crate) fn read_market(&mut self, bytes: Option<&[u8]>) -> Result<bool, ff_base::Bad> {
        let tick = if self.expedition.is_some() { 0 } else { self.tick() };
        let Some(market) = &mut self.market else { return Ok(false) };
        let rules = Rules::load(&self.content, DATA).map_err(|_| ff_base::Bad::Value)?;
        match bytes.filter(|b| Market::fits(&rules, b)) {
            Some(bytes) => {
                let loaded = Market::load(rules, bytes)?;
                if loaded.tick() > tick {
                    return Err(ff_base::Bad::Value);
                }
                *market = loaded;
                Ok(true)
            }
            None => {
                market.advance_to(tick).map_err(|_| ff_base::Bad::Value)?;
                Ok(false)
            }
        }
    }
}
