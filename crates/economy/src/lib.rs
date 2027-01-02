//! Shared spot market. The caller supplies committed machine completions and
//! permanent sales in log order, draining the old tick before advancing time.
//!
//! Hourly Q and full-rate hundredths are prorated separately. For rate r,
//! a bell from minute a to b gets floor(b*r/60) - floor(a*r/60). Thus 200
//! becomes 66, 67, 67 at the default cadence. Only rounding carries over,
//! never unused quota. Price step and response are per bell.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    InvalidContent,
    UnsafeConversion,
    InvalidRoster,
    WrongBell,
    UnknownTeam,
    InvalidSale,
    Overflow,
}

/// Counts stay exact even after the price signal clips.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flow {
    pub made: u64,
    pub surrendered: u64,
}

// All single-row products below fit i128 by construction (u64 counts,
// u32 values, index <= 200). Accumulations and narrowing are fallible.
impl Flow {
    fn load(self, q: i128) -> i128 {
        let cap = 2 * q;
        100 * (i128::from(self.made).min(cap) + i128::from(self.surrendered).min(cap)) / cap
    }

    fn gross(self, value: u32, units: u64, index: i128, q: i128) -> i128 {
        let n = i128::from(units);
        let fresh = (q.min(self.made.into()) - i128::from(self.surrendered)).clamp(0, n);
        i128::from(value) * (n * index.min(100) + fresh * (index - 100).max(0))
    }
}

fn prorate(hourly: i128, minutes: u32, bell: u64) -> i128 {
    let start = i128::from(bell) * i128::from(minutes);
    (start + i128::from(minutes)) * hourly / 60 - start * hourly / 60
}

/// The tuning that ships with the game.
pub const DATA: &str = include_str!("../market.json");

mod content;
pub mod orders;
pub mod works;
mod save;
use ff_api::TeamId;
use ff_content::ItemId;
use std::collections::BTreeMap;
use Error::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commission {
    pub after: ItemId,
    pub wins: u32,
    pub bonus: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port {
    pub export: (ItemId, u32),
    pub import: (ItemId, u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    commissions: BTreeMap<ItemId, Commission>,
    ports: Vec<(String, Port)>,
    minutes: u32,
    ticks: u64,
    goods: BTreeMap<ItemId, u32>,
    values: BTreeMap<ItemId, u32>,
    low: i128,
    high: i128,
    response: i128,
    step: i128,
    hourly: i128,
    tail: i128,
    content_hash: [u8; 32],
    market_hash: [u8; 32],
}

impl Rules {
    pub fn bell_ticks(&self) -> u64 {
        self.ticks
    }
    fn price(&self, index: i128, load: i128) -> i128 {
        let target = (100 + ((100 - load) * self.response).div_euclid(100)).clamp(self.low, self.high);
        index + (target - index).clamp(-self.step, self.step)
    }

    fn allowance(&self, bell: u64) -> i128 {
        prorate(self.hourly, self.minutes, bell)
    }

    fn payable(&self, gross: i128, bell: u64) -> Result<i128, Error> {
        let full = gross.min(self.allowance(bell));
        let tail = (gross - full).checked_mul(self.tail).ok_or(Overflow)? / 100;
        full.checked_add(tail).ok_or(Overflow)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Seat {
    flows: BTreeMap<ItemId, Flow>,
    // All output and sinks move prices. Only uncommitted output and spot sales
    // enter the premium calculation. Abandoning a writ never frees its batches.
    spot: BTreeMap<ItemId, Flow>,
    gross: i128,
    dust: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Price {
    pub index: i128,
    pub last_load: i128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Market {
    rules: Rules,
    tick: u64,
    prices: BTreeMap<ItemId, Price>,
    seats: BTreeMap<TeamId, Seat>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quote {
    pub coins: u64,
    pub dust: u8,
    /// Full-rate hundredths left after the sale.
    pub remaining: i128,
}

impl Market {
    pub fn new(rules: Rules, teams: &[TeamId]) -> Result<Self, Error> {
        if !(4..=5).contains(&teams.len()) {
            return Err(InvalidRoster);
        }
        let seats: BTreeMap<_, _> = teams.iter().map(|&team| (team, Seat::default())).collect();
        if seats.len() != teams.len() {
            return Err(InvalidRoster);
        }
        let prices = rules.goods.keys().map(|&item| (item, Price { index: 100, last_load: 0 })).collect();
        Ok(Self { rules, tick: 0, prices, seats })
    }
    pub fn commission(&self, item: ItemId) -> Option<&Commission> {
        self.rules.commissions.get(&item)
    }
    /// The first line that this one opens.
    pub fn leads_to(&self, item: ItemId) -> Option<ItemId> {
        self.rules.commissions.iter().find(|(_, row)| row.after == item).map(|(&next, _)| next)
    }
    pub fn start_port(&self, team: TeamId) -> Option<Port> {
        let n = usize::from(team.0) % self.rules.ports.len().max(1);
        self.rules.ports.get(n).map(|p| p.1)
    }
    pub fn port(&self, region: &str) -> Option<Port> {
        self.rules.ports.iter().find(|p| p.0 == region).map(|p| p.1)
    }
    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn bell(&self) -> u64 {
        self.tick / self.rules.ticks
    }
    pub fn price(&self, item: ItemId) -> Option<Price> {
        self.prices.get(&item).copied()
    }
    pub fn quota(&self, item: ItemId) -> Option<i128> {
        self.rules.goods.get(&item).map(|&q| prorate(q.into(), self.rules.minutes, self.bell()))
    }
    pub fn bell_ticks(&self) -> u64 {
        self.rules.ticks
    }
    /// Order deliveries are permanent sinks, independent of spot sales.
    pub fn surrender(&mut self, team: TeamId, item: ItemId, n: u64) -> Result<(), Error> {
        let seat = self.seats.get_mut(&team).ok_or(UnknownTeam)?;
        if self.prices.contains_key(&item) {
            let flow = seat.flows.entry(item).or_default();
            flow.surrendered = flow.surrendered.checked_add(n).ok_or(Overflow)?;
        }
        Ok(())
    }
    /// Pays `gross` hundredths of a coin, earned by an order, through the same
    /// hourly allowance as sales. Returns the whole coins.
    pub fn settle(&mut self, team: TeamId, gross: u128) -> Result<u64, Error> {
        let (coins, total, dust) = self.settlement(team, gross)?;
        let seat = self.seats.get_mut(&team).ok_or(UnknownTeam)?;
        (seat.gross, seat.dust) = (total, dust);
        Ok(coins)
    }
    pub fn order_credit(&self, team: TeamId, gross: u128) -> Result<u64, Error> {
        self.settlement(team, gross).map(|s| s.0)
    }
    fn settlement(&self, team: TeamId, gross: u128) -> Result<(u64, i128, u8), Error> {
        let bell = self.bell();
        let seat = self.seats.get(&team).ok_or(UnknownTeam)?;
        let gross = i128::try_from(gross).map_err(|_| Overflow)?;
        let total = seat.gross.checked_add(gross).ok_or(Overflow)?;
        let delta = self.rules.payable(total, bell)? - self.rules.payable(seat.gross, bell)?;
        let credit = delta.checked_add(seat.dust.into()).ok_or(Overflow)?;
        let coins = (credit / 100).try_into().map_err(|_| Overflow)?;
        Ok((coins, total, (credit % 100) as u8))
    }
    /// The tick at which the next bell rings.
    pub fn next_bell(&self) -> u64 {
        (self.bell() + 1) * self.rules.ticks
    }
    /// The goods with a price of their own, in item order.
    pub fn goods(&self) -> impl Iterator<Item = ItemId> + '_ {
        self.prices.keys().copied()
    }
    /// Whole coins that a team still gets in full before the next bell.
    pub fn full_left(&self, team: TeamId) -> Option<u64> {
        let left = (self.rules.allowance(self.bell()) - self.seats.get(&team)?.gross).max(0);
        u64::try_from(left / 100).ok()
    }
    /// Pieces that may still sell above par: made this bell and not sold yet.
    pub fn fresh(&self, team: TeamId, item: ItemId) -> u64 {
        let flow = self.seats.get(&team).and_then(|s| s.spot.get(&item)).copied().unwrap_or_default();
        let most = self.quota(item).and_then(|q| u64::try_from(q).ok()).unwrap_or(0);
        most.min(flow.made).saturating_sub(flow.surrendered)
    }
    pub fn flow(&self, team: TeamId, item: ItemId) -> Result<Flow, Error> {
        Ok(self.seats.get(&team).ok_or(UnknownTeam)?.flows.get(&item).copied().unwrap_or_default())
    }

    /// The caller has drained all facts before tick. Empty intervals after
    /// the first have identical targets, so even long gaps cost two passes.
    pub fn advance_to(&mut self, tick: u64) -> Result<(), Error> {
        if tick < self.tick {
            return Err(WrongBell);
        }
        let elapsed = tick / self.rules.ticks - self.bell();
        if elapsed > 0 {
            let size = self.seats.len() as i128;
            let bell = self.bell();
            for (&item, price) in &mut self.prices {
                let q = prorate(self.rules.goods[&item].into(), self.rules.minutes, bell);
                let sum: i128 = self.seats.values().filter_map(|s| s.flows.get(&item)).map(|f| f.load(q)).sum();
                price.last_load = sum / size;
                price.index = self.rules.price(price.index, price.last_load);
                if elapsed > 1 {
                    let target = (100 + self.rules.response).min(self.rules.high);
                    let movement = i128::from(elapsed - 1) * self.rules.step;
                    price.index += (target - price.index).clamp(-movement, movement);
                    price.last_load = 0;
                }
            }
            for seat in self.seats.values_mut() {
                seat.flows.clear();
                seat.spot.clear();
                seat.gross = 0;
            }
        }
        self.tick = tick;
        Ok(())
    }

    /// Record a committed machine batch once, even if consumed downstream.
    pub fn made(&mut self, bell: u64, team: TeamId, item: ItemId, n: u64) -> Result<(), Error> {
        self.batch(bell, team, item, n, 0)
    }

    pub fn batch(&mut self, bell: u64, team: TeamId, item: ItemId, n: u64, reserved: u64) -> Result<(), Error> {
        if bell != self.bell() {
            return Err(WrongBell);
        }
        if n == 0 || reserved > n || !self.rules.values.contains_key(&item) {
            return Err(InvalidSale);
        }
        let seat = self.seats.get_mut(&team).ok_or(UnknownTeam)?;
        if self.prices.contains_key(&item) {
            let flow = seat.flows.entry(item).or_default();
            flow.made = flow.made.checked_add(n).ok_or(Overflow)?;
            if reserved < n {
                // A subset of the checked total above.
                seat.spot.entry(item).or_default().made += n - reserved;
            }
        }
        Ok(())
    }

    pub fn quote(&self, bell: u64, team: TeamId, rows: &[(ItemId, u64)]) -> Result<Quote, Error> {
        self.prepare(bell, team, rows).map(|(_, q)| q)
    }

    /// Caller validates inventory and reach first. Wallet and market commit
    /// together. Only permanent sales go here, never transfers or refunds.
    pub fn sell(&mut self, bell: u64, team: TeamId, rows: &[(ItemId, u64)], wallet: &mut u64) -> Result<Quote, Error> {
        let (seat, quote) = self.prepare(bell, team, rows)?;
        *wallet = wallet.checked_add(quote.coins).ok_or(Overflow)?;
        self.seats.insert(team, seat);
        Ok(quote)
    }

    fn prepare(&self, bell: u64, team: TeamId, rows: &[(ItemId, u64)]) -> Result<(Seat, Quote), Error> {
        if bell != self.bell() {
            return Err(WrongBell);
        }
        let mut seat = self.seats.get(&team).ok_or(UnknownTeam)?.clone();
        if rows.is_empty() {
            return Err(InvalidSale);
        }
        let mut amounts = BTreeMap::new();
        for &(item, n) in rows {
            if n == 0 {
                return Err(InvalidSale);
            }
            let total = amounts.entry(item).or_insert(0u64);
            *total = total.checked_add(n).ok_or(Overflow)?;
        }
        let before = self.rules.payable(seat.gross, bell)?;
        for (item, n) in amounts {
            let value = *self.rules.values.get(&item).filter(|&&v| v > 0).ok_or(InvalidSale)?;
            let gross = if let Some(q) = self.quota(item) {
                let flow = seat.flows.entry(item).or_default();
                let spot = seat.spot.entry(item).or_default();
                let g = spot.gross(value, n, self.prices[&item].index, q);
                spot.surrendered = spot.surrendered.checked_add(n).ok_or(Overflow)?;
                flow.surrendered = flow.surrendered.checked_add(n).ok_or(Overflow)?;
                g
            } else {
                i128::from(value) * i128::from(n) * 100
            };
            seat.gross = seat.gross.checked_add(gross).ok_or(Overflow)?;
        }
        let delta = self.rules.payable(seat.gross, bell)? - before;
        let credit = delta.checked_add(seat.dust.into()).ok_or(Overflow)?;
        seat.dust = (credit % 100) as u8;
        let quote = Quote {
            coins: (credit / 100).try_into().map_err(|_| Overflow)?,
            dust: seat.dust,
            remaining: (self.rules.allowance(bell) - seat.gross).max(0),
        };
        Ok((seat, quote))
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hourly_output_survives_rounding() {
        assert_eq!([0, 1, 2].map(|b| prorate(200, 20, b)), [66, 67, 67]);
        assert_eq!((0..60).map(|b| prorate(101, 7, b)).sum::<i128>(), 707);
    }

    #[test]
    fn stock_release() {
        let a = Flow { made: 200, surrendered: 0 };
        assert_eq!(a.gross(4, 600, 120, 200), 256000);
        assert_eq!(Flow::default().gross(4, 600, 120, 200), 240000);
        assert_eq!(a.gross(4, 600, 60, 200), 144000);
        assert_eq!(a.load(200), 50);
        assert_eq!(Flow { made: u64::MAX, surrendered: u64::MAX }.load(200), 200);
    }
}
