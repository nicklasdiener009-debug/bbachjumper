//! Plays the client core until the real one is there: holds one sample game and carries out
//! wishes in the simplest way. Its rules are only good enough to try the screens.

use crate::start::Link;
use crate::{Amount, OwnWeapon, Screens, Stack};
use serde_json::{json, Value};

/// The name of a refusal, the same words as `Refusal` in `ff-api`.
type Refused = &'static str;

fn take(stacks: &mut Vec<Stack>, item: &str, mut amount: u32) {
    for s in stacks.iter_mut().rev().filter(|s| s.item == item) {
        let part = s.amount.min(amount);
        s.amount -= part;
        amount -= part;
    }
    stacks.retain(|s| s.amount > 0);
}

/// Puts in what fits and says how much that was.
fn put(stacks: &mut Vec<Stack>, slots: usize, stack: u32, item: &str, amount: u32) -> u32 {
    let mut left = amount;
    for s in stacks.iter_mut().filter(|s| s.item == item) {
        let part = stack.saturating_sub(s.amount).min(left);
        s.amount += part;
        left -= part;
    }
    while left > 0 && stacks.len() < slots {
        let part = left.min(stack.max(1));
        stacks.push(Stack { item: item.to_owned(), amount: part });
        left -= part;
    }
    amount - left
}

impl Screens {
    fn stack_of(&self, item: &str) -> u32 {
        self.all.items.get(item).map_or(1, |i| i.stack)
    }

    fn pay(&mut self, cost: &[Amount]) -> Result<(), Refused> {
        if cost.iter().any(|a| f64::from(self.game.carries(&a.item)) < a.amount) {
            return Err("not_enough_items");
        }
        cost.iter().for_each(|a| take(&mut self.game.bag, &a.item, a.amount as u32));
        Ok(())
    }

    pub(crate) fn take_from_bag(&mut self, item: &str, amount: u32) {
        take(&mut self.game.bag, item, amount);
    }

    fn put_in_bag(&mut self, item: &str, amount: u32) -> u32 {
        let stack = self.stack_of(item);
        put(&mut self.game.bag, self.game.bag_slots, stack, item, amount)
    }

    /// Carries out `{"do": "...", ...}`; answers `{"ok": true}` or `{"refused": "..."}`.
    pub fn send(&mut self, wish: &Value) -> Value {
        match self.carry_out(wish) {
            Ok(()) => {
                self.tick();
                json!({"ok": true})
            }
            Err(why) => json!({"refused": why}),
        }
    }

    /// Before the game. The line then stays as it is until somebody changes `start.link`.
    fn begin(&mut self, wish: &Value) -> Option<Result<(), Refused>> {
        if wish["do"] == "stop_joining" {
            self.start.link = Link::default();
            return Some(Ok(()));
        }
        let n = self.start.book.worlds.len();
        let done = self.start.send(wish, &mut || format!("a secret for world {n}"))?;
        Some(done.map(|enter| {
            let Some(enter) = enter else { return };
            let world = self.start.book.worlds.iter().find(|w| w.id == enter.world);
            let name = world.map(|w| w.name.clone()).unwrap_or_default();
            self.start.link = Link { state: "connecting".into(), name, ..Link::default() };
        }))
    }

    fn carry_out(&mut self, wish: &Value) -> Result<(), Refused> {
        if let Some(done) = self.begin(wish) {
            return done;
        }
        let text = |key: &str| wish[key].as_str().unwrap_or_default().to_owned();
        let entity = wish["entity"].as_u64().unwrap_or(0);
        let amount = wish["amount"].as_f64().unwrap_or(1.0) as u32;
        let item = text("item");
        match text("do").as_str() {
            "choose_guild" | "side_guild" => {
                let guild = text("guild");
                if text("do") == "side_guild" {
                    self.game.had_side |= !guild.is_empty();
                    self.game.side_guild = guild;
                } else {
                    if self.game.side_guild == guild {
                        self.game.side_guild.clone_from(&self.game.guild);
                    }
                    self.game.guild = guild;
                }
            }
            "master_work" => {
                let work = text("work");
                let mut ranks = self.all.guilds.values().flat_map(|g| g.works.chunks(crate::catalogue::WORKS_PER_RANK));
                let named = |w: &crate::catalogue::Work| w.gift.knack.id.clone();
                let rank = ranks.find(|r| r.iter().any(|w| named(w) == work)).ok_or("no_such_thing")?;
                let others: Vec<String> = rank.iter().map(named).collect();
                let price = rank.iter().find(|w| named(w) == work).map(|w| w.price.clone()).unwrap_or_default();
                if !self.game.works_made.contains(&work) {
                    self.pay(&price)?;
                }
                self.game.works_used.retain(|w| !others.contains(w));
                self.game.works_used.insert(work.clone());
                self.game.works_made.insert(work);
            }
            "set_recipe" => {
                let recipe = text("recipe");
                let first = self.all.recipes.get(&recipe).and_then(|r| r.inputs.first()).map(|i| i.item.clone());
                let m = self.standing(entity).ok_or("no_such_thing")?;
                m.state = if recipe.is_empty() { "no_recipe" } else { "waiting" }.to_owned();
                m.about = first.unwrap_or_default();
                m.work = recipe;
                m.done_pct = 0.0;
                let inside = std::mem::take(&mut m.holds);
                for s in inside {
                    self.put_in_bag(&s.item, s.amount);
                }
            }
            "set_speed" => {
                let speed = wish["speed"].as_f64().unwrap_or(100.0);
                self.standing(entity).ok_or("no_such_thing")?.setup.speed = speed.round();
            }
            "set_like" => {
                let (recipe, speed) = (text("recipe"), wish["speed"].as_f64().unwrap_or(100.0));
                let m = self.standing(entity).ok_or("no_such_thing")?;
                (m.work, m.setup.speed) = (recipe, speed.round());
            }
            "set_switch" => {
                let m = self.standing(entity).ok_or("no_such_thing")?;
                m.on = wish["on"].as_bool().unwrap_or(true);
                m.state = if m.on { "working" } else { "off" }.to_owned();
            }
            "place_part" => {
                let (slot, part) = (text("slot"), text("part"));
                let old = {
                    let m = self.game.machine(entity).ok_or("no_such_thing")?;
                    let is_old = |p: &&String| self.all.parts.get(*p).is_some_and(|p| p.slot == slot);
                    m.setup.parts.iter().find(is_old).cloned()
                };
                if !part.is_empty() {
                    self.pay(&[Amount { item: part.clone(), amount: 1.0, by_product: false }])?;
                }
                let m = self.standing(entity).ok_or("no_such_thing")?;
                m.setup.parts.retain(|p| Some(p) != old.as_ref());
                m.setup.parts.extend((!part.is_empty()).then_some(part));
                if let Some(old) = old {
                    self.put_in_bag(&old, 1);
                }
            }
            "place_key_part" => {
                let m = self.game.machine(entity).filter(|m| m.key_part_gone).ok_or("not_possible_here")?;
                let tiers = self.all.machines.get(&m.machine).map(|k| &k.tiers);
                let built = tiers.zip(m.setup.tier.checked_sub(1)).and_then(|(t, n)| t.get(n));
                let part = built.and_then(|t| t.key_part.clone()).ok_or("not_possible_here")?;
                self.pay(&[Amount { item: part, amount: 1.0, by_product: false }])?;
                self.standing(entity).ok_or("no_such_thing")?.key_part_gone = false;
            }
            "upgrade" => {
                let m = self.game.machine(entity).ok_or("no_such_thing")?;
                if m.key_part_gone {
                    return Err("not_possible_here");
                }
                let next = self.all.machines.get(&m.machine).and_then(|k| k.tiers.get(m.setup.tier));
                let next = next.ok_or("not_possible_here")?;
                let mut cost = next.build_cost.clone();
                cost.extend(next.key_part.iter().map(|k| Amount { item: k.clone(), amount: 1.0, by_product: false }));
                self.pay(&cost)?;
                self.standing(entity).ok_or("no_such_thing")?.setup.tier += 1;
            }
            "arrange" => {
                let order: Vec<&str> =
                    wish["order"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                let place = |item: &str| order.iter().position(|i| *i == item).unwrap_or(order.len());
                let stacks = match wish["entity"].as_u64() {
                    Some(_) => &mut self.standing(entity).ok_or("no_such_thing")?.holds,
                    None => &mut self.game.bag,
                };
                stacks.sort_by_key(|s| place(&s.item));
            }
            "eat" if item == crate::BITE => {
                match (self.game.two_sizes, self.game.small) {
                    (false, _) => return Err("not_possible_here"),
                    (_, true) => return Err("already_small"),
                    _ => {}
                }
                self.pay(&[Amount { item, amount: 1.0, by_product: false }])?;
                self.game.small = true;
            }
            "grow" => self.game.small = false,
            "eat" => {
                let fare = self.all.fare.get(&item).ok_or("not_possible_here")?;
                let drink = fare.drink;
                self.pay(&[Amount { item: item.clone(), amount: 1.0, by_product: false }])?;
                let all = &self.all;
                self.game.fed.retain(|(id, _)| all.fare.get(id).is_some_and(|f| f.drink != drink));
                self.game.fed.push((item, 30 * 60));
            }
            "take" => {
                let have = crate::count(&self.game.machine(entity).ok_or("no_such_thing")?.holds, &item);
                let moved = self.put_in_bag(&item, amount.min(have));
                if moved == 0 {
                    return Err("no_room");
                }
                take(&mut self.standing(entity).ok_or("no_such_thing")?.holds, &item, moved);
            }
            "put" => {
                let amount = amount.min(self.game.carries(&item));
                let stack = self.stack_of(&item);
                let kind = self.game.machine(entity).ok_or("no_such_thing")?.machine.clone();
                let slots = self.all.machines.get(&kind).map_or(0, |k| k.slots);
                let moved = put(&mut self.standing(entity).ok_or("no_such_thing")?.holds, slots, stack, &item, amount);
                if moved == 0 {
                    return Err("no_room");
                }
                take(&mut self.game.bag, &item, moved);
            }
            "craft_by_hand" => {
                let r = self.all.recipes.get(&text("recipe")).ok_or("invalid")?.clone();
                let mut times = wish["times"].as_f64().unwrap_or(1.0);
                // One press makes one piece: a run that gives several is paid whole, the rest waits.
                let each = r.outputs.first().map_or(1.0, |o| o.amount).max(1.0);
                let mut outputs = r.outputs.clone();
                if wish["pieces"] == true && each > 1.0 {
                    let owed = f64::from(self.game.owed.get(&r.id).copied().unwrap_or(0));
                    let wanted = times;
                    times = ((wanted - owed).max(0.0) / each).ceil();
                    self.game.owed.insert(r.id.clone(), (owed + times * each - wanted) as u32);
                    if let Some(first) = outputs.first_mut() {
                        first.amount = wanted;
                    }
                }
                let all = |list: &[Amount]| -> Vec<Amount> {
                    list.iter().map(|a| Amount { amount: a.amount * times, ..a.clone() }).collect()
                };
                self.pay(&all(&r.inputs))?;
                let made = match outputs.first() {
                    Some(first) if wish["pieces"] == true && each > 1.0 => {
                        let mut made = all(&outputs);
                        made[0].amount = first.amount;
                        made
                    }
                    _ => all(&outputs),
                };
                for o in made {
                    for list in [&mut self.game.deeds.by_hand, &mut self.game.deeds.made] {
                        *list.entry(o.item.clone()).or_default() += o.amount as u32;
                    }
                    self.put_in_bag(&o.item, o.amount as u32);
                }
            }
            "buy_unlock" => {
                let u = self.all.unlocks.get(&text("unlock")).ok_or("invalid")?.clone();
                if !u.needs.iter().all(|n| self.game.unlocked.contains(n)) {
                    return Err("not_unlocked");
                }
                // As much of it as is carried; the others of the team may bring the rest.
                let mut left = self
                    .game
                    .begun
                    .remove(&u.id)
                    .unwrap_or_else(|| u.cost.iter().map(|a| (a.item.clone(), a.amount as u32)).collect());
                let before: u32 = left.values().sum();
                for (item, n) in &mut left {
                    let part = (*n).min(self.game.carries(item));
                    take(&mut self.game.bag, item, part);
                    *n -= part;
                }
                left.retain(|_, n| *n > 0);
                if left.is_empty() {
                    if self.game.aim == u.id {
                        self.game.aim.clear();
                    }
                    self.game.unlocked.insert(u.id);
                    self.game.deeds.made.clear();
                } else {
                    let nothing = left.values().sum::<u32>() == before;
                    self.game.begun.insert(u.id, left);
                    if nothing {
                        return Err("not_enough_items");
                    }
                }
            }
            "aim" => self.game.aim = text("at"),
            "sell" => {
                let value = self.all.items.get(&item).and_then(|i| i.value).ok_or("not_possible_here")?;
                if self.game.carries(&item) < amount || amount == 0 {
                    return Err("not_enough_items");
                }
                take(&mut self.game.bag, &item, amount);
                self.game.coins += value as u64 * u64::from(amount);
            }
            "buy" => {
                let offer = self.game.offers.iter_mut().find(|o| o.item == item).ok_or("not_possible_here")?;
                let price = offer.price * u64::from(amount);
                if amount > offer.left {
                    return Err("busy");
                }
                if price > self.game.coins {
                    return Err("not_enough_items");
                }
                offer.left -= amount;
                if self.put_in_bag(&item, amount) < amount {
                    return Err("no_room");
                }
                self.game.coins -= price;
            }
            "stop_crafting" => {}
            "reset_pin" => {
                let machine = self.standing(entity).ok_or("no_such_thing")?;
                if machine.state != "pin_broken" {
                    return Err("not_possible_here");
                }
                "working".clone_into(&mut machine.state);
            }
            "deliver" => {
                let stage = self.all.stages.get(&self.game.stage).ok_or("invalid")?;
                let need = stage.delivery.iter().find(|d| d.item == item).ok_or("invalid")?.amount as u32;
                let done = self.game.delivered.get(&item).copied().unwrap_or(0);
                let part = need.saturating_sub(done).min(self.game.carries(&item));
                if part == 0 {
                    return Err("not_enough_items");
                }
                take(&mut self.game.bag, &item, part);
                *self.game.delivered.entry(item).or_default() += part;
            }
            "hold_tool" => {
                if self.game.carries(&item) == 0 {
                    return Err("not_enough_items");
                }
                self.game.tool = Some(item);
            }
            "seek" | "listen" => {
                let rod = self.game.ground.rod.as_mut().ok_or("not_possible_here")?;
                if wish["do"] == "seek" {
                    rod.seeks = item;
                } else {
                    rod.listens = Some(3.0);
                }
            }
            "take_weapon" => {
                if let Ok(gear) = serde_json::from_value(wish["gear"].clone()) {
                    self.game.gear = gear;
                }
            }
            "sheathe" => {}
            "parts_make" | "parts_refit" | "parts_wear" => self.tool_wish(wish)?,
            "equip" => self.game.gear = serde_json::from_value(wish["gear"].clone()).map_err(|_| "invalid")?,
            // whatever it takes, the sample has it
            "forge" => {
                let number = |key: &str| wish[key].as_u64().map(|n| n as u32).ok_or("invalid");
                let (weapon, parts) = (number("weapon")? as u8, number("parts")?);
                if wish["work"].as_array().is_none_or(|work| work.len() != 6) {
                    return Err("invalid");
                }
                // armour stands above the weapons: 16, four for each place, and its make
                if weapon >= 16 {
                    let worn = self.game.gear.get_mut(usize::from(weapon >> 2 & 3) + 1).ok_or("invalid")?;
                    *worn = u32::from(weapon & 3) | parts << 2;
                } else {
                    (self.game.gear[0], self.game.gear[4]) = (u32::from(weapon) | 0x80, parts);
                }
                let alike = |w: &OwnWeapon| if weapon < 16 { w.weapon < 16 } else { w.weapon >> 2 == weapon >> 2 };
                self.game.weapons.iter_mut().filter(|w| alike(w)).for_each(|w| w.held = false);
                if let Some(a) = self.game.armory.iter_mut().find(|a| match weapon {
                    16.. => (a.sets, a.choice) == ((weapon >> 2 & 3) + 1, weapon & 3),
                    _ => (a.sets, a.choice) == (0, weapon),
                }) {
                    a.own += 1;
                }
                self.game.weapons.push(OwnWeapon {
                    weapon,
                    parts,
                    class: 1,
                    tier: 3,
                    left: 60,
                    full: 60,
                    held: true,
                    ..OwnWeapon::default()
                });
            }
            "mark" => self.game.mark = serde_json::from_value(wish["mark"].clone()).map_err(|_| "invalid")?,
            "look" => self.game.look = serde_json::from_value(wish["look"].clone()).map_err(|_| "invalid")?,
            "treat" => {
                let t = self.game.treatments.iter().find(|t| t.item == item).ok_or("invalid")?.clone();
                let on = text("part");
                self.pay(&[Amount { item, amount: 1.0, by_product: false }])?;
                let part = self.game.body.iter_mut().find(|p| p.id == on).ok_or("invalid")?;
                part.wounds.retain(|w| !t.cures.contains(w));
                part.wounds.extend(t.leaves);
                part.health = (part.health + t.heals).min(part.most);
                self.game.life = self.game.life.map(|life| (life + t.life).min(100.0));
            }
            "raid_agree" => {
                let raid = &mut self.game.raid;
                if raid.phase != "open" || !raid.refused.is_empty() {
                    return Err("not_possible_here");
                }
                let me = raid.members.iter_mut().find(|m| m.me).ok_or("invalid")?;
                me.agrees = wish["yes"].as_bool().unwrap_or(false);
            }
            "contract_accept" => {
                let c = &mut self.game.contract;
                if c.item.is_empty() || c.accepted || c.accept_s <= 0.0 {
                    return Err("not_possible_here");
                }
                c.accepted = true;
            }
            "contract_deliver" => {
                let c = &mut self.game.contract;
                let open = if c.second { c.need } else { c.first } - c.delivered;
                let n = open.min(c.ready).min(c.have);
                if !c.accepted || !c.at_market || n < 1.0 {
                    return Err("not_possible_here");
                }
                (c.delivered, c.ready, c.have) = (c.delivered + n, c.ready - n, c.have - n);
            }
            _ => return Err("invalid"),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{Catalogue, Screens};
    use serde_json::{json, Value};
    use std::path::Path;

    fn sample() -> Screens {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        let game = std::fs::read_to_string(here.join("sample/game.json")).unwrap();
        Screens::new(Catalogue::load(&here.join("../../content"), "en").unwrap(), serde_json::from_str(&game).unwrap())
    }
    fn machine(s: &Screens, entity: u64) -> Value {
        s.ask(&json!({"ask": "machine", "entity": entity}))
    }
    fn wish(s: &mut Screens, what: &str, entity: u64) -> Value {
        s.send(&json!({"do": what, "entity": entity}))
    }

    #[test]
    fn agreeing_can_be_taken_back_until_signing_up_closes() {
        let mut s = sample();
        s.game.raid.phase = "open".into();
        s.game.raid.members = vec![crate::Member { me: true, ..Default::default() }];
        let agree = |s: &mut Screens, yes: bool| s.send(&json!({"do": "raid_agree", "yes": yes}));
        let agrees = |s: &Screens| s.ask(&json!({"ask": "raid"}))["members"][0]["agrees"].clone();
        agree(&mut s, true);
        assert_eq!(agrees(&s), true);
        agree(&mut s, false);
        assert_eq!(agrees(&s), false);
        s.game.raid.phase = "signed".into();
        assert_eq!(agree(&mut s, true)["refused"], "not_possible_here");
    }

    #[test]
    fn a_wall_store_lasts_as_long_as_what_runs_out_first() {
        let mut s = sample();
        let stack = |item: &str, amount| crate::Stack { item: item.into(), amount };
        let eats = |item: &str, per_day| crate::Eats { item: item.into(), per_day };
        s.game.machines.push(crate::Standing {
            entity: 9000,
            machine: "wall_store".into(),
            holds: vec![stack("brick", 60), stack("iron_strap", 5)],
            ..Default::default()
        });
        s.game.wall_stores.push(crate::WallStore {
            entity: 9000,
            eats: vec![eats("brick", 60.0), eats("iron_strap", 20.0)],
            ..Default::default()
        });
        let ask = |s: &Screens| s.ask(&json!({"ask": "wall_store", "entity": 9000}));
        assert_eq!(ask(&s)["lasts_h"], 6.0);
        assert_eq!(ask(&s)["eats"][1]["inside"], 5);
        s.game.wall_stores[0].eats.clear();
        assert!(ask(&s)["lasts_h"].is_null(), "nothing to feed");
    }

    #[test]
    fn a_new_key_part_gives_the_tier_back() {
        let mut s = sample();
        let before = machine(&s, 128);
        assert_eq!((&before["tier"], &before["built_tier"]), (&json!(0), &json!(1)));
        assert_eq!(wish(&mut s, "upgrade", 128), json!({"refused": "not_possible_here"}));
        assert_eq!(wish(&mut s, "place_key_part", 128), json!({"ok": true}));
        let after = machine(&s, 128);
        assert_eq!((&after["tier"], &after["key_part_gone"]), (&json!(1), &json!(false)));
        assert_eq!(after["key_part_have"], before["key_part_have"].as_u64().unwrap() - 1);
        assert_eq!(wish(&mut s, "place_key_part", 128), json!({"refused": "not_possible_here"}));
    }

    #[test]
    fn a_higher_tier_is_paid_once_and_works_faster() {
        let mut s = sample();
        let before = machine(&s, 101);
        assert_eq!(wish(&mut s, "upgrade", 101), json!({"ok": true}));
        let after = machine(&s, 101);
        assert_eq!(after["tier"], 1);
        assert!(after["speed_pct"].as_f64() > before["speed_pct"].as_f64());
        assert_eq!(s.game.carries("steel_frame"), 0);
        assert_eq!(wish(&mut s, "upgrade", 102), json!({"refused": "not_enough_items"}));
    }

    #[test]
    fn a_part_goes_in_and_the_old_one_comes_back() {
        let mut s = sample();
        let place = |part: &str| json!({"do": "place_part", "entity": 128, "slot": "tool", "part": part});
        assert_eq!(s.send(&place("broad_cutter")), json!({"ok": true}));
        assert_eq!((s.game.carries("broad_cutter"), s.game.carries("fine_cutter")), (1, 2));
        assert_eq!(s.send(&place("")), json!({"ok": true}));
        assert_eq!(s.game.carries("broad_cutter"), 2);
        assert_eq!(s.send(&place("star_grinder")), json!({"refused": "not_enough_items"}));
    }
}
