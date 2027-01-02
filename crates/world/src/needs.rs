//! Food and water. Both drain while a player is in the own world, faster at hard work. Low, breath comes back slower;
//! with none left, rest heals nothing and health sinks, though never far and it never kills. Meals and drinks fill
//! them, out of the bag or served at a Trencher Table, and so does open water. See `docs/decisions/depth.md`.

use crate::commands::Who;
use crate::folk::within;
use crate::World;
use ff_api::{EntityId, Event, PlayerId, SiteChange, SiteId};
use ff_base::{wire_struct, TICKS_PER_SECOND};
use ff_building::{Kind, Shape};
use ff_content::{ItemId, MachineId};
use std::collections::{BTreeMap, BTreeSet};

wire_struct! {
    /// What is gone of each, in percent of a second: full is `100 * 60 * minutes`. Nobody here: full.
    #[derive(Copy, Default)]
    pub struct Needs {
        pub food: u32,
        pub water: u32,
    }
}

pub(crate) type AllNeeds = BTreeMap<PlayerId, Needs>;

impl World {
    /// Food and water of a player, 0 to 100.
    pub fn needs(&self, player: PlayerId) -> (u8, u8) {
        let n = self.needs.get(&player).copied().unwrap_or_default();
        let level = |spent: u32, full: u64| {
            // rounded up: 0 only when nothing at all is left
            (((full - u64::from(spent).min(full)) * 100).div_ceil(full)) as u8
        };
        (level(n.food, self.full_food()), level(n.water, self.full_water()))
    }

    fn full_food(&self) -> u64 {
        self.number("needs_food_minutes", 60).max(1) * 60 * 100
    }

    fn full_water(&self) -> u64 {
        self.number("needs_water_minutes", 40).max(1) * 60 * 100
    }

    /// How much of the usual breath comes back to somebody who is hungry or thirsty, in percent.
    pub(crate) fn needs_breath_pct(&self, player: PlayerId) -> u32 {
        if !self.needs.contains_key(&player) {
            return 100;
        }
        let (food, water) = self.needs(player);
        if u64::from(food.min(water)) < self.number("needs_low_pct", 25) {
            self.number("needs_low_breath_pct", 70) as u32
        } else {
            100
        }
    }

    /// Those with nothing left of one of the two.
    pub(crate) fn starving(&self) -> BTreeSet<PlayerId> {
        let empty = |id: &PlayerId| {
            let (food, water) = self.needs(*id);
            food == 0 || water == 0
        };
        self.needs.keys().copied().filter(empty).collect()
    }

    fn works_hard(&self, id: PlayerId) -> bool {
        let runs = self.players.get(id).is_some_and(|p| {
            let i = p.input;
            i.sprint && (i.right != 0 || i.forward != 0)
        });
        runs || self.fights.stands(id).is_some()
            || self.players.gathering(id).is_some()
            || self.chopping_at(id).is_some()
            || self.hours.raids.carries(id).is_some()
    }

    /// Once a second, in the own world.
    pub(crate) fn tick_needs(&mut self) {
        let visitors: BTreeSet<PlayerId> = self.hours.raids.visitors().map(|(player, ..)| player).collect();
        let here = self.players.all().filter(|(id, p)| p.here && !visitors.contains(id) && !self.is_guest(*id));
        let here: Vec<PlayerId> = here.map(|(id, _)| id).collect();
        let busy = self.number("needs_busy_pct", 200) as u32;
        let low = self.number("needs_low_pct", 25) as u8;
        let (full_food, full_water) = (self.full_food() as u32, self.full_water() as u32);
        for id in here {
            let spends = if self.works_hard(id) { busy } else { 100 };
            let spends = (u64::from(spends) * self.pct_of(id, "needs_spend_pct") / 100).max(1) as u32;
            let before = self.needs(id);
            let n = self.needs.entry(id).or_default();
            n.food = n.food.saturating_add(spends).min(full_food);
            n.water = n.water.saturating_add(spends).min(full_water);
            let after = self.needs(id);
            for (drink, was, is) in [(false, before.0, after.0), (true, before.1, after.1)] {
                if was >= low && is < low || was > 0 && is == 0 {
                    self.tell(id, Event::Needy { drink, empty: is == 0 });
                }
            }
        }
        self.sink();
    }

    /// With nothing left, health sinks a little every second, down to the floor.
    fn sink(&mut self) {
        let floor = self.number("needs_floor_pct", 30);
        let seconds = self.number("needs_floor_minutes", 5).max(1) * 60;
        let here = |id: &PlayerId| self.players.get(*id).is_some_and(|p| p.here);
        let starving: Vec<PlayerId> = self.starving().into_iter().filter(here).collect();
        for id in starving {
            self.fights.sink(id, floor, seconds);
        }
    }

    /// Fills food and water by so much of the 100.
    pub(crate) fn fill(&mut self, player: PlayerId, food: u32, water: u32) {
        let (full_food, full_water) = (self.full_food(), self.full_water());
        if let Some(n) = self.needs.get_mut(&player) {
            let less = |spent: u32, full: u64, pct: u32| spent.saturating_sub((full * u64::from(pct) / 100) as u32);
            n.food = less(n.food, full_food, food);
            n.water = less(n.water, full_water, water);
        }
    }

    /// What this meal or drink gives back, at so many percent.
    pub(crate) fn nourish(&mut self, player: PlayerId, item: ItemId, pct: u32) {
        if let Some(f) = self.content.fare(item) {
            let (food, water) = (u32::from(f.food) * pct / 100, u32::from(f.water) * pct / 100);
            self.fill(player, food, water);
        }
    }

    /// A few handfuls of open water.
    pub(crate) fn drink_water(&mut self, who: Who) -> Result<(), ff_api::Refusal> {
        if self.expedition.is_some() || !ff_players::at_water(who.pos, self.factor(who.id), &*self.map) {
            return Err(ff_api::Refusal::NotPossibleHere {});
        }
        if self.needs(who.id).1 >= 100 {
            return Err(ff_api::Refusal::Invalid {});
        }
        let sip = self.number("needs_sip_pct", 25) as u32;
        self.fill(who.id, 0, sip);
        Ok(())
    }

    /// The tables serve whoever of their team is close and hungry or thirsty. The sites take turns, like the
    /// Keepsake Houses, away from the tick in which the players compare their copies.
    pub(crate) fn tick_tables(&mut self) {
        let every = self.number("table_every_seconds", 5).max(1) * TICKS_PER_SECOND;
        let tick = self.tick();
        let turn = |site: SiteId| (tick + u64::from(site.0)) % every == TICKS_PER_SECOND / 2;
        let below = self.number("table_below_pct", 60) as u8;
        let hungry: Vec<PlayerId> = (self.needs.keys().copied())
            .filter(|id| {
                let (food, water) = self.needs(*id);
                food < below || water < below
            })
            .filter(|id| self.players.get(*id).is_some_and(|p| p.here))
            // nobody eats lying struck down or with a weapon out
            .filter(|id| !self.fights.has_fallen(*id) && !self.fights.is_armed(*id))
            .collect();
        if hungry.is_empty() {
            return;
        }
        let content = std::sync::Arc::clone(&self.content);
        let kinds = content.machines.iter().zip(0..).filter(|(m, _)| m.serves);
        let tables: Vec<_> = self
            .standing(kinds.map(|(_, n)| Kind::Machine(MachineId(n))))
            .filter(|(_, built)| turn(built.site))
            .filter_map(|(id, built)| match built.shape {
                Shape::Block { pos, .. } => Some((id, built.site, built.team, pos)),
                _ => None,
            })
            .collect();
        if tables.is_empty() {
            return;
        }
        let reach = self.number("table_reach_mm", 4000) as i64;
        let company = self.number("table_company_pct", 125) as u32;
        let mut served = BTreeSet::new();
        for (table, site, team, at) in tables {
            let near = |id: &PlayerId| {
                self.players.get(*id).is_some_and(|p| p.here && p.team == team && within(p.pos, at, reach))
            };
            let guests: Vec<PlayerId> = hungry.iter().copied().filter(|id| near(id)).collect();
            if guests.is_empty() {
                continue;
            }
            let at_it = self.players.all().filter(|(id, _)| near(id)).count();
            for id in guests {
                if !served.contains(&id) && self.serve(id, table, site, below, if at_it > 1 { company } else { 100 }) {
                    served.insert(id);
                }
            }
        }
    }

    /// One serving off this table, of what helps the most. False when it has nothing that helps.
    fn serve(&mut self, player: PlayerId, table: EntityId, site: SiteId, below: u8, pct: u32) -> bool {
        let Some(view) = self.factory.view(&self.content, table) else { return false };
        let (food, water) = self.needs(player);
        let gives = |item: ItemId| {
            let f = self.content.fare(item)?;
            // What goes over the brim doesn't count, and nobody is served a beer for the little food in it: the
            // smaller side of a serving counts only when it is at least half of the larger.
            let main = u16::from(f.food.max(f.water));
            let part = |gives: u8, has: u8| {
                let counts = has < below && u16::from(gives) * 2 >= main;
                if counts {
                    gives.min(100 - has)
                } else {
                    0
                }
            };
            let all = u16::from(part(f.food, food)) + u16::from(part(f.water, water));
            (all > 0).then_some(all)
        };
        let best = view.inside.iter().filter_map(|s| Some((gives(s.item)?, std::cmp::Reverse(s.item)))).max();
        let Some((_, std::cmp::Reverse(item))) = best else { return false };
        self.change(site, SiteChange::Take { entity: table, item, amount: 1 });
        self.count(|b| &mut b.used, &[(item, 1)]);
        self.nourish(player, item, pct);
        self.take_in(player, item, false);
        self.tell(player, Event::Served { item });
        true
    }

    /// Only players that there are have needs.
    pub(crate) fn forget_stray_needs(&mut self) {
        let players = &self.players;
        self.needs.retain(|id, _| players.get(*id).is_some());
    }
}
