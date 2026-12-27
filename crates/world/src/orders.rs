//! Trade contracts: at each bell one order for each team that has a Market Hall, filled there.

use crate::commands::{Who, MARKET};
use crate::World;
use ff_api::{EntityId, Event, Refusal, Stack, TeamId};
use ff_base::{Bad, Reader, Wire};
use ff_content::{ItemId, MachineId, RecipeId, UnlockId};
use ff_economy::orders::{Candidate, Order, Passed, Refused, Seat, Terms};
use std::collections::{BTreeMap, BTreeSet};

const POSTED: u8 = 1;
const TAKEN: u8 = 2;
const FILLED: u8 = 3;
const MISSED: u8 = 4;

/// The order as its team sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderView {
    pub order: Order,
    pub coins: u64,
    pub drawing: bool,
    pub half_ends: u64,
    pub second: bool,
    pub accept_ends: u64,
    /// The line whose filled order, one bell ago, brought this one.
    pub follows: Option<ItemId>,
    /// The line that filling this one can open.
    pub then: Option<ItemId>,
    /// Put in the bag of whoever fills it.
    pub export: Option<(ItemId, u32)>,
    /// Sold at the Hall while the order runs, it earns extra parts.
    pub import: Option<(ItemId, u32)>,
    pub imported: u32,
    /// Different calls the team has answered.
    pub honours: u32,
}

#[derive(Clone, Default)]
pub(crate) struct Contracts {
    pub(crate) books: BTreeMap<TeamId, crate::Book>,
    pub(crate) seats: BTreeMap<TeamId, Seat>,
}

impl Contracts {
    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        (self.seats.len() as u32).put(out);
        for (team, seat) in &self.seats {
            team.put(out);
            seat.write(out);
        }
    }

    pub(crate) fn read(&mut self, r: &mut Reader) -> Result<(), Bad> {
        for _ in 0..u32::get(r)? {
            let team = TeamId::get(r)?;
            if self.seats.keys().next_back().is_some_and(|&last| last >= team) {
                return Err(Bad::Value);
            }
            self.seats.insert(team, Seat::read(r)?);
        }
        Ok(())
    }
}

fn refusal(why: Refused) -> Refusal {
    match why {
        Refused::NoOrder | Refused::NotAccepted => Refusal::NotPossibleHere {},
        Refused::TooLate | Refused::AlreadyAccepted => Refusal::Busy {},
        Refused::TooMany => Refusal::Invalid {},
        Refused::NotFresh => Refusal::NotEnoughItems {},
    }
}

impl World {
    fn posted_terms(&self, team: TeamId) -> Option<Terms> {
        self.book(team).and_then(|b| b.terms).or_else(|| Terms::load(&self.content))
    }

    /// The order of this team, if the wharf has one for it.
    pub fn order(&self, team: TeamId) -> Option<&Order> {
        self.contracts.seats.get(&team)?.order.as_ref()
    }

    /// Ticks from one bell to the next; 0 without a market, and then nothing is ordered.
    fn bell_ticks(&self) -> u64 {
        self.market.as_ref().map_or(0, |m| m.bell_ticks())
    }

    pub fn order_view(&self, team: TeamId) -> Option<OrderView> {
        let seat = self.contracts.seats.get(&team)?;
        let order = seat.order.clone()?;
        let terms = self.posted_terms(team)?;
        let bell = self.bell_ticks().max(4);
        let receipt = self.contracts.books.get(&team).filter(|b| b.bell == order.bell && order.complete());
        let coins = if let Some(book) = receipt {
            book.paid
        } else if let Some(m) = self.market.as_ref().filter(|m| !order.complete() && m.full_left(team).is_some()) {
            m.order_credit(team, order.gross()).ok()?
        } else {
            u64::try_from(order.gross() / 100).ok()?
        };
        let book = self.book(team);
        let port = self.port(team);
        let follows = self.market.as_ref().and_then(|m| m.commission(order.item)).map(|row| row.after);
        let follows = follows.filter(|i| seat.done.get(i).and_then(|b| b.checked_add(1)) == Some(order.bell));
        Some(OrderView {
            follows,
            then: self.market.as_ref().and_then(|m| m.leads_to(order.item)),
            export: port.map(|p| p.export),
            import: port.map(|p| p.import),
            imported: book.filter(|b| b.bell == order.bell).map_or(0, |b| b.imported),
            honours: book.map_or(0, |b| b.honours.len() as u32),
            coins,
            drawing: receipt.map_or_else(
                || !order.complete() && self.reward(team, &terms, seat.wins.saturating_add(1)).0.is_some(),
                |b| b.drawing,
            ),
            half_ends: (self.tick() / (bell / 2) + 1) * (bell / 2),
            second: self.second_half(),
            accept_ends: order.bell.saturating_mul(bell).saturating_add(bell / 4),
            order,
        })
    }

    fn second_half(&self) -> bool {
        let bell = self.bell_ticks().max(2);
        self.tick() % bell >= bell / 2
    }

    /// The family of a good is the machine that makes it.
    fn family(&self, item: ItemId) -> Option<MachineId> {
        let makes = self.content.recipes.iter().find(|r| r.outputs.iter().any(|(i, _)| *i == item))?;
        makes.machines.first().copied()
    }

    /// Whether the team knows how to get this item from what lies in the ground.
    fn can_make(&self, team: TeamId, item: ItemId, seen: &mut BTreeSet<ItemId>) -> bool {
        if self.content.item(item).is_some_and(|i| i.raw) {
            return self.map.deposits().any(|(_, d)| self.content.resource(d.resource).is_some_and(|r| r.item == item))
                || self
                    .progress
                    .offers(&self.content, team, self.tick())
                    .is_ok_and(|offers| offers.iter().any(|o| o.item == item && o.left > 0));
        }
        if !seen.insert(item) {
            return false;
        }
        let Some(known) = self.progress.team(team) else { return false };
        let recipes = self.content.recipes.iter().enumerate();
        let found = recipes
            .filter(|(i, r)| {
                known.may_make(RecipeId(*i as u16))
                    && r.machines.iter().any(|m| known.may_build_machine(*m))
                    && r.outputs.iter().any(|(o, _)| *o == item)
            })
            .any(|(_, r)| r.inputs.iter().all(|(input, _)| self.can_make(team, *input, seen)));
        seen.remove(&item);
        found
    }

    /// The goods of the market that the team can make, at the prices of this bell.
    fn candidates(&self, team: TeamId) -> Vec<Candidate> {
        let Some(market) = &self.market else { return vec![] };
        let one = |item| {
            let price = market.price(item)?;
            let value = self.content.item(item)?.value;
            let family = self.family(item)?;
            self.can_make(team, item, &mut BTreeSet::new()).then_some(Candidate {
                item,
                family,
                index: price.index.try_into().ok()?,
                last_load: price.last_load.try_into().ok()?,
                quota: market.quota(item)?.try_into().ok()?,
                value,
            })
        };
        market.goods().filter_map(one).collect()
    }

    /// A timely completion gets first refusal on the next step of the chain.
    /// Closed lines and cooled goods fall through to normal shortage ranking.
    fn post_contract(&self, team: TeamId, seat: &mut Seat, terms: &Terms, bell: u64, stage: u32, pct: u32) -> bool {
        let Some(market) = &self.market else { return false };
        let reserved = self
            .calls
            .list
            .iter()
            .find(|call| call.ends > self.calls.played)
            .and_then(|call| self.content.calls.iter().find(|kind| kind.id == call.kind))
            .map(|k| k.wants);
        let mut open = self.candidates(team);
        open.retain(|c| Some(c.item) != reserved && market.commission(c.item).is_none_or(|row| seat.wins >= row.wins));
        let mut chain = Vec::new();
        for c in &open {
            if let Some(row) = market.commission(c.item) {
                if seat.done.get(&row.after).and_then(|b| b.checked_add(1)) == Some(bell) {
                    let mut next = *c;
                    next.index += row.bonus;
                    chain.push(next);
                }
            }
        }
        if seat.post(terms, bell, stage, pct, &chain) {
            return true;
        }
        // A persistent shortage buys a larger load. The adjusted quota
        // is fixed in the writ and leaves the reusable spot bid alone.
        let threshold = self.number("order_shortage_price_pct", u32::MAX.into());
        for c in &mut open {
            if u64::from(c.index) >= threshold && c.last_load < 100 {
                c.quota = c.quota.saturating_mul(self.number("order_restock_load_pct", 100)).div_ceil(100);
                c.index = c.index.saturating_add(self.number("order_restock_bonus_pct", 0) as u32);
            }
        }
        seat.post(terms, bell, stage, pct, &open)
    }

    /// Asked once a second for every team without orders, so it goes by the kind and not
    /// through all that the team has.
    fn has_market(&self, team: TeamId) -> bool {
        let Some(hall) = self.content.find_machine(MARKET) else { return false };
        let mut halls = self.building.of_team(team, ff_building::Kind::Machine(hall));
        halls.any(|e| self.building.get(e).is_some_and(|b| self.sites.held.get(&b.site).is_some_and(|h| h.0 == team)))
    }

    /// After each tick of the factories: counts machine output and passes time.
    pub(crate) fn tick_orders(&mut self) {
        let bell_ticks = self.bell_ticks();
        if bell_ticks < 2 {
            return;
        }
        // Once a second is soon enough for the bell.
        if !self.tick().is_multiple_of(ff_base::TICKS_PER_SECOND) {
            return;
        }
        let Some(terms) = Terms::load(&self.content) else { return };
        let half = self.tick() / (bell_ticks / 2);
        let second = self.second_half();
        let teams: Vec<TeamId> = self.progress.teams().collect();
        for team in teams {
            let Some(known) = self.progress.team(team) else { continue };
            let stage = self.content.stage(known.stage()).map_or(1, |s| s.order);
            let pct = u32::from(known.delivery_pct());
            // The wharf starts to send orders once a team has a Market Hall.
            if self.contracts.seats.get(&team).is_none_or(|s| s.seen == 0) && !self.has_market(team) {
                continue;
            }
            let mut seat = self.contracts.seats.remove(&team).unwrap_or_default();
            if let Some(order) = &mut seat.order {
                order.grow(&self.posted_terms(team).unwrap_or(terms), pct, second);
            }
            let passed = seat.advance(half, |seat, bell| self.post_contract(team, seat, &terms, bell, stage, pct));
            self.contracts.seats.insert(team, seat);
            for what in passed {
                let (item, news) = match what {
                    Passed::Posted(item) => {
                        let book = self.contracts.books.entry(team).or_default();
                        *book = crate::Book {
                            bell: half / 2,
                            terms: Some(terms),
                            fresh: book.fresh,
                            honours: std::mem::take(&mut book.honours),
                            ..Default::default()
                        };
                        (item, POSTED)
                    }
                    Passed::Missed(item) => (item, MISSED),
                };
                self.tell_team(team, Event::OrderNews { item, news });
            }
        }
    }

    pub(crate) fn accept_order(&mut self, who: Who, market: EntityId, item: ItemId) -> Result<(), Refusal> {
        self.at_market(who, market)?;
        let bell = self.bell_ticks().max(4);
        // A quarter of the bell to decide.
        let early = self.tick() % bell < bell / 4;
        let seat = self.contracts.seats.get_mut(&who.team).ok_or(Refusal::NotPossibleHere {})?;
        if seat.order.as_ref().is_none_or(|o| o.item != item) {
            return Err(Refusal::NotPossibleHere {});
        }
        seat.accept(early).map_err(refusal)?;
        let book = self.contracts.books.entry(who.team).or_default();
        book.bell = seat.order.as_ref().expect("accepted").bell;
        book.imported = 0;
        book.paid = 0;
        book.drawing = false;
        self.tell_team(who.team, Event::OrderNews { item, news: TAKEN });
        Ok(())
    }

    /// The reward of the `wins`th filled order: every few times a drawing the team
    /// doesn't have, else a machine part of its stage.
    fn reward(&self, team: TeamId, terms: &Terms, wins: u32) -> (Option<UnlockId>, Option<ItemId>) {
        if wins.is_multiple_of(terms.plans_every.max(1)) {
            let drawing = self.progress.could_find(&self.content, team).next();
            if drawing.is_some() {
                return (drawing, None);
            }
        }
        (None, self.part(team, wins))
    }

    pub(crate) fn part(&self, team: TeamId, wins: u32) -> Option<ItemId> {
        let known = self.progress.team(team)?;
        let parts: Vec<ItemId> = self
            .content
            .parts
            .iter()
            .map(|p| p.item)
            .filter(|&i| self.content.item(i).is_some_and(|i| known.reached(&self.content, i.stage)))
            .collect();
        let at = (wins.max(1) - 1) as usize;
        (!parts.is_empty()).then(|| parts[at % parts.len()])
    }

    pub(crate) fn deliver_order(&mut self, who: Who, market: EntityId, stack: Stack) -> Result<(), Refusal> {
        self.at_market(who, market)?;
        let terms = self.posted_terms(who.team).ok_or(Refusal::NotPossibleHere {})?;
        let bell = self.bell_ticks().max(2);
        let second = self.second_half();
        let now = self.tick() / bell;
        // Everything is tried on copies first, so that a refusal changes nothing.
        let mut seat = self.contracts.seats.get(&who.team).ok_or(Refusal::NotPossibleHere {})?.clone();
        if seat.order.as_ref().is_none_or(|o| o.item != stack.item || o.bell != now) {
            return Err(Refusal::NotPossibleHere {});
        }
        let pct = self.progress.team(who.team).ok_or(Refusal::NotPossibleHere {})?.delivery_pct();
        if let Some(o) = &mut seat.order {
            o.grow(&terms, pct.into(), second);
        }
        let items = vec![(stack.item, stack.amount)];
        let mut bag = self.bag_with(who, |bag| bag.take(&items))?;
        let filled = seat.deliver(now, stack.amount.into(), second).map_err(refusal)?;
        let reward = filled.map(|f| self.reward(who.team, &terms, f.wins));
        let mut cargo = Vec::new();
        if let Some((_, part)) = reward {
            if let Some(item) = part {
                cargo.push(Stack { item, amount: 1 });
            }
            self.add_freight(who.team, &seat, &mut cargo);
            bag.add(&self.content, &cargo)?;
        }
        // A team with a seat at the market is paid through its hourly allowance.
        let mut market = self.market.clone().filter(|m| m.full_left(who.team).is_some());
        if let Some(m) = &mut market {
            m.surrender(who.team, stack.item, stack.amount.into()).map_err(|_| Refusal::NoRoom {})?;
        }
        if let Some(f) = filled {
            let coins = match &mut market {
                Some(m) => m.settle(who.team, f.gross).map_err(|_| Refusal::NoRoom {})?,
                None => u64::try_from(f.gross / 100).map_err(|_| Refusal::NoRoom {})?,
            };
            self.progress.earn(who.team, coins)?;
            let book = self.contracts.books.entry(who.team).or_default();
            book.bell = now;
            book.paid = coins;
            book.drawing = reward.is_some_and(|r| r.0.is_some());
        }

        if market.is_some() {
            self.market = market;
        }
        self.contracts.seats.insert(who.team, seat);
        self.signs_sold(who, stack.item, stack.amount);
        self.set_bag(who, bag);
        self.count(|b| &mut b.sold, &items);
        if let Some((drawing, _)) = reward {
            self.tell_team(who.team, Event::OrderNews { item: stack.item, news: FILLED });
            if let Some(unlock) = drawing {
                // Chosen among those the team may get.
                if self.progress.find(&self.content, who.team, unlock).is_ok() {
                    self.tell_team(who.team, Event::Unlocked { unlock });
                }
            }
            for s in &cargo {
                self.count(|b| &mut b.bought, &[(s.item, s.amount)]);
            }
            self.got(who, &cargo);
        }
        Ok(())
    }
}
