//! Turns a question into an answer. `README.md` lists them.

use crate::catalogue::{Gift, Guild, Knack, Region, Touch, Work, BRANCHES, GUILD_RANKS, WORKS_PER_RANK};
use crate::start::Start;
use crate::{
    count, line, plan, process, Amount, Catalogue, Clock, ClockState, Game, Open, Setup, Standing, Transport, Wish,
};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet};

pub struct Screens {
    pub all: Catalogue,
    pub game: Game,
    /// What comes before the game. Only the stand-in keeps it here.
    pub start: Start,
}

/// Stages opened by what the player asks to plan with.
fn until(reach: &str) -> Option<&str> {
    reach.strip_prefix("stage:")
}

/// The one machine where goods are sold and bought.
const MARKET: &str = "market_hall";

/// What skills give that waits for the skill key.
const ON_KEY: [&str; 5] = ["cry", "hurl", "raise_wall", "hold_walls", "scan"];

impl Screens {
    pub fn new(all: Catalogue, game: Game) -> Self {
        Self { all, game, start: Start::default() }
    }

    /// Answers `{"ask": "...", ...}`. An unknown or broken question gets `{"error": "..."}`.
    pub fn ask(&self, question: &Value) -> Value {
        let entity = question["entity"].as_u64().unwrap_or(0);
        let answer = match question["ask"].as_str().unwrap_or_default() {
            "catalogue" => Some(self.catalogue()),
            "build_menu" => Some(self.build_menu()),
            "machine" => self.game.signals.get(&entity).cloned().or_else(|| self.machine(entity)),
            "overview" => Some(self.game.overview.clone()).filter(|o| !o.is_null()),
            "bag" => Some(self.bag()),
            "chest" => self.chest(entity),
            "stage" => Some(self.stage()),
            "guild" => Some(self.guild()),
            "lesson" => Some(self.lesson()),
            "notebook" => Some(self.notebook()),
            "factory" => Some(self.factory(question["for"] == "record")),
            "body" => Some(self.body()),
            "gear" => Some(json!({"gear": self.game.gear, "armory": self.game.armory, "numbers": self.all.fights,
                "weapons": self.game.weapons, "goods": self.game.weapon_goods, "held": self.like(0, 0),
                "shown": question["show"].as_array().into_iter().flatten().map(|asked| {
                    self.like(asked[0].as_u64().unwrap_or(0), asked[1].as_u64().unwrap_or(0))
                }).collect::<Vec<_>>()})),
            "team" => Some(json!({"members": self.members(), "mark": self.game.mark,
                "marks_taken": self.game.marks_taken, "join_code": self.game.join_code})),
            "character" => Some(json!({"look": self.game.look})),
            "trades" => Some(self.trades()),
            "skills" => Some(self.skills()),
            "raid" => {
                let mut answer = json!(self.game.raid);
                answer["report"] = json!(self.game.raid_report.is_some());
                Some(answer)
            }
            "contract" => Some(json!(self.game.contract)),
            "deals" => Some(json!({"partners": self.game.deals, "bag": self.stacks(&self.game.bag)})),
            "raid_report" => self.game.raid_report.as_ref().map(|r| json!(r)),
            "clocks" => Some(self.clocks()),
            "old_machine" => Some(json!(self.game.old_machine)),
            "land" => Some(json!(self.game.land)),
            "map" => Some(json!(self.game.around)),
            "finds" => Some(json!({"me": self.game.around.me, "list": self.game.finds, "calls": self.game.calls})),
            "wall_store" => self.wall_store(entity),
            "products" => Some(self.products(question["reach"].as_str().unwrap_or_default())),
            "plan" => self.plan(question),
            "book" => Some(self.book(question["item"].as_str())),
            "lines" => Some(json!({"lines": self.game.lines.iter()
                .map(|l| json!({"id": l.id, "name": l.name, "product": l.product})).collect::<Vec<_>>()})),
            "line" => {
                let id = question["id"].as_str().unwrap_or_default();
                let wanted = question["per_min"].as_f64().unwrap_or(0.0);
                line(&self.all, &self.game, &self.open("now"), id, wanted).map(|a| json!(a))
            }
            _ => self.start.ask(question),
        };
        answer.unwrap_or_else(|| json!({"error": "unknown question or thing"}))
    }

    /// `now`, or `stage:<id>` for everything up to the end of that stage.
    fn open(&self, reach: &str) -> Open {
        match until(reach) {
            Some(stage) => {
                let mut unlocks = self.all.unlocks_until(stage);
                unlocks.extend(self.game.unlocked.iter().cloned());
                self.all.open(&unlocks)
            }
            None => self.all.open(&self.game.unlocked),
        }
    }

    /// Names, texts and what an icon or unit needs. Asked once.
    fn catalogue(&self) -> Value {
        let all = &self.all;
        let mut texts: Map<String, Value> = all.texts.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
        let mut names = |kind: &str, ids: Vec<&String>| {
            for id in ids {
                texts.insert(format!("{kind}.{id}.name"), json!(all.name(kind, id)));
            }
        };
        names("item", all.items.keys().collect());
        names("recipe", all.recipes.keys().collect());
        names("machine", all.machines.keys().collect());
        names("transport", all.transports.keys().collect());
        names("structure", all.structures.keys().collect());
        names("resource", all.resources.keys().collect());
        names("region", all.regions.keys().collect());
        names("stage", all.stages.keys().collect());
        names("guild", all.guilds.keys().collect());
        names("unlock", all.unlocks.keys().collect());
        names("skill", all.skills.keys().collect());
        for w in all.guilds.values().flat_map(|g| &g.works) {
            let id = &w.gift.knack.id;
            texts.insert(format!("work.{id}.name"), json!(w.gift.knack.name));
            texts.insert(format!("work.{id}.like"), json!(w.like));
        }
        for u in all.unlocks.values() {
            let from_data = format!("unlock.{}.name", u.id);
            texts.entry(from_data).or_insert(json!(u.name));
        }
        let items: Map<String, Value> = all
            .items
            .values()
            .map(|i| (i.id.clone(), json!({"form": i.form, "category": i.category, "stack": i.stack})))
            .collect();
        let makes: Map<String, Value> =
            all.recipes.values().filter_map(|r| Some((r.id.clone(), json!(r.outputs.first()?.item)))).collect();
        let mut stages: Vec<_> = all.stages.values().collect();
        stages.sort_by_key(|s| s.order);
        json!({"texts": texts, "items": items, "makes": makes, "stages": stages.iter().map(|s| &s.id).collect::<Vec<_>>()})
    }

    /// Cost with what the player carries beside it.
    pub(crate) fn price(&self, cost: &[Amount]) -> (Vec<Value>, bool) {
        let rows = cost.iter().map(|a| {
            let have = self.game.carries(&a.item);
            json!({"item": a.item, "need": a.amount, "have": have})
        });
        (rows.collect(), cost.iter().all(|a| f64::from(self.game.carries(&a.item)) >= a.amount))
    }

    fn build_menu(&self) -> Value {
        const GROUPS: [&str; 7] = ["dig", "make", "force", "move", "store", "special", "walls"];
        let open = self.open("now");
        let last = self.all.stage_order(&self.game.stage);
        let mut groups: BTreeMap<&str, Vec<([u32; 5], Value)>> = BTreeMap::new();
        let part = |id: &str| {
            let kind = self.all.structures.get(id).map(|s| s.kind.as_str());
            matches!(kind, Some("floor" | "stairs" | "wall" | "gate" | "roof"))
        };
        let place_of = |by: &str, id: &str| {
            let unlock = self.all.given_by(by, id);
            (unlock.map_or(0, |u| self.all.stage_order(&u.stage)), unlock.map_or(0, |u| u.order))
        };
        // Every tier of these shows from the start, behind the first one, so that one sees how far they go.
        let ladder = |by: &str, id: &str| {
            let line = self.all.transports.get(id).filter(|_| by == "transport")?;
            matches!(line.kind.as_str(), "belt" | "lift" | "pipe" | "shaft").then_some(())?;
            self.all.transports.values().filter(|t| t.kind == line.kind).map(|t| place_of("transport", &t.id)).min()
        };
        let mut add = |group, kind: &str, by: &str, id: &str, is_open: bool, cost: &[Amount], facts: Value| {
            let unlock = self.all.given_by(by, id);
            let first = ladder(by, id);
            let stage = unlock.map_or(0, |u| self.all.stage_order(&u.stage));
            if !is_open && (stage > last && first.is_none() || unlock.is_none_or(|u| u.how == "found")) {
                return;
            }
            let (cost, can_pay) = self.price(cost);
            let locked_by = unlock.filter(|_| !is_open).map_or("", |u| u.id.as_str());
            let entry = json!({"kind": kind, "text": by, "id": id, "cost": cost, "can_pay": can_pay, "locked_by": locked_by, "facts": facts,
                "raised": self.game.raises && (kind == "machine" || kind == "structure" && part(id))});
            let own = place_of(by, id);
            let family = first.unwrap_or(own);
            let key = [family.0, family.1, first.is_none().into(), own.0, own.1];
            groups.entry(group).or_default().push((key, entry));
        };
        for m in self.all.machines.values() {
            let group = match m.kind.as_str() {
                "extractor" => "dig",
                "crafter" => "make",
                "generator" | "power_storage" => "force",
                "storage" => "store",
                _ => "special",
            };
            let makes: Vec<&String> = self
                .all
                .recipes
                .values()
                .filter(|r| open.recipes.contains(&r.id) && r.machines.contains(&m.id))
                .map(|r| &r.id)
                .collect();
            let digs: BTreeSet<&String> =
                m.extracts.iter().filter_map(|r| self.all.resources.get(r)).map(|r| &r.item).collect();
            let digs: Vec<_> =
                digs.into_iter().filter(|i| self.all.stage_order(&self.all.items[*i].stage) <= last).collect();
            let burns: Vec<_> = m.fuels.iter().map(|f| &f.item).collect();
            let favours = |r: &Region| r.favours.as_ref().filter(|f| f.machines.contains(&m.id)).map(|f| f.speed_pct);
            let good =
                self.all.regions.iter().find_map(|(id, r)| favours(r).map(|pct| json!({"region": id, "pct": pct})));
            let facts = json!({"good_ground": good, "high": m.high.as_ref().map(|h| json!({"m": h.from_m, "pct": h.speed_pct})), "size_cm": m.size_cm, "power_kw": m.power_w / 1000.0, "gives_kw": m.generates_w / 1000.0,
                "per_min": m.extract_per_min, "slots": m.slots, "tank_l": m.tank_l, "makes": makes, "digs": digs, "burns": burns});
            add(group, "machine", "machine", &m.id, open.machines.contains(&m.id), &m.build_cost, facts);
        }
        for t in self.all.transports.values() {
            let kind = match t.kind.as_str() {
                "belt" | "lift" | "pipe" | "shaft" | "rail" => "line",
                "cart" | "boat" => "vehicle",
                _ => "junction",
            };
            let Transport { per_min, litres_per_min, speed_cm_per_s, max_length_cm, .. } = t;
            let facts = json!({"per_min": per_min, "litres_per_min": litres_per_min, "carries_kw": t.max_power_w / 1000.0,
                "speed_m_s": speed_cm_per_s / 100.0, "slots": t.slots, "longest_m": max_length_cm / 100.0,
                "power_kw": t.power_w / 1000.0, "lifts_m": t.lift_cm / 100.0,
                "metres_per_price": t.cost_per_cm.map_or(0.0, |c| c / 100.0)});
            let group = if matches!(t.kind.as_str(), "shaft" | "gearbox" | "clutch") { "force" } else { "move" };
            add(group, kind, "transport", &t.id, open.transports.contains(&t.id), &t.build_cost, facts);
        }
        for s in self.all.structures.values() {
            let facts = json!({"size_cm": s.size_cm, "health": s.health});
            add("walls", "structure", "structure", &s.id, open.structures.contains(&s.id), &s.build_cost, facts);
        }
        let groups: Vec<Value> = GROUPS
            .iter()
            .filter_map(|g| {
                let mut list = groups.remove(g)?;
                list.sort_by_key(|e| e.0);
                Some(json!({"id": g, "entries": list.into_iter().map(|e| e.1).collect::<Vec<_>>()}))
            })
            .collect();
        json!({"groups": groups})
    }

    /// What can be sold from the bag, and what the hall sells to the team today.
    fn market(&self) -> Value {
        let value = |item: &str| self.all.items.get(item).and_then(|i| i.value).unwrap_or(0.0);
        let mut sell: BTreeMap<&str, u32> = BTreeMap::new();
        for s in self.game.bag.iter().filter(|s| value(&s.item) > 0.0) {
            *sell.entry(&s.item).or_default() += s.amount;
        }
        // What the next piece brings: the moving price for what has one, else the value.
        let row = |(item, have): (&str, u32)| {
            let moving = self.game.market_goods.iter().find(|g| g.item == item);
            let percent = moving.map(|g| if g.fresh > 0 { g.percent } else { g.percent.min(100) });
            let price = value(item) * f64::from(percent.unwrap_or(100)) / 100.0;
            json!({"item": item, "have": have, "value": value(item), "price": price, "percent": percent,
                "fresh": moving.map_or(0, |g| g.fresh)})
        };
        let sell: Vec<Value> = sell.into_iter().map(row).collect();
        let buy: Vec<Value> =
            self.game.offers.iter().map(|o| json!({"item": o.item, "price": o.price, "left": o.left})).collect();
        let bell = (!self.game.market_goods.is_empty())
            .then(|| json!({"full_left": self.game.market_full_left, "next_s": self.game.market_next_s}));
        json!({"coins": self.game.coins, "bell": bell, "sell": sell, "buy": buy})
    }

    fn machine(&self, entity: u64) -> Option<Value> {
        let at = self.game.machine(entity)?;
        let all = &self.all;
        let m = all.machines.get(&at.machine)?;
        let open = self.open("now");
        let works = at.works_as(all);
        let now = process(all, &at.work, &at.machine, &works);
        let limit = |s: &Setup| {
            let parts = s.parts.iter().filter_map(|p| all.parts.get(p));
            parts.filter_map(|p| p.effects.max_setting_pct).fold(m.speed_range().1, f64::min)
        };
        let (low, _) = m.speed_range();
        // Every place of the speed lever, so that the window can show it while it moves.
        let mut speeds = Vec::new();
        let mut speed = low;
        while speed <= limit(&works) + 0.1 {
            let set = Setup { speed, ..works.clone() };
            if let Some(p) = process(all, &at.work, &at.machine, &set) {
                speeds.push(json!({"speed": speed, "power_kw": p.power_kw, "inputs": p.inputs, "outputs": p.outputs}));
            }
            speed += 5.0;
        }
        let mut can: Vec<&crate::Recipe> =
            open.recipes.iter().filter_map(|r| all.recipes.get(r)).filter(|r| r.machines.contains(&m.id)).collect();
        // What works in this place stands first.
        can.sort_by_key(|r| !r.works_at(&at.country, at.height_m));
        let choices: Vec<Value> = can
            .iter()
            .filter_map(|r| Some((r, process(all, &r.id, &m.id, &works)?)))
            .map(|(r, p)| {
                json!({"recipe": p.of, "inputs": p.inputs, "outputs": p.outputs, "region": r.region, "from_m": r.from_m,
                    "elsewhere": !r.works_at(&at.country, at.height_m)})
            })
            .collect();
        let tier = at.tier();
        let slots: Vec<Value> = all
            .slots
            .iter()
            .filter(|s| s.machine == m.id)
            .map(|s| {
                let fits = |p: &&crate::Part| p.slot == s.slot && p.fits.contains(&m.id);
                let inside = at.setup.parts.iter().filter_map(|p| all.parts.get(p)).find(|p| p.slot == s.slot);
                let choices: Vec<Value> = all
                    .parts
                    .values()
                    .filter(fits)
                    .map(|p| {
                        let known = all
                            .items
                            .get(&p.id)
                            .is_some_and(|i| all.stage_order(&i.stage) <= all.stage_order(&self.game.stage));
                        json!({"part": p.id, "have": self.game.carries(&p.id), "known": known, "effects": p.listed})
                    })
                    .collect();
                json!({"slot": s.slot, "open": s.from_tier <= tier, "from_tier": s.from_tier,
                    "part": inside.map_or("", |p| p.id.as_str()), "choices": choices})
            })
            .collect();
        let next =
            m.tiers.get(at.setup.tier).filter(|t| all.stage_order(&t.stage) <= all.stage_order(&self.game.stage));
        let next = next.map(|t| {
            let mut cost = t.build_cost.clone();
            cost.extend(t.key_part.iter().map(|k| Amount { item: k.clone(), amount: 1.0, by_product: false }));
            let (cost, can_pay) = self.price(&cost);
            json!({"name": t.name, "speed_pct": t.speed_pct, "power_pct": t.power_pct, "cost": cost, "can_pay": can_pay})
        });
        let key_part = at.setup.tier.checked_sub(1).and_then(|t| m.tiers.get(t)).and_then(|t| t.key_part.clone());
        let noise = at.noise.as_ref().map(|n| {
            let one = |s: &crate::Stack| Amount { item: s.item.clone(), amount: s.amount.into(), by_product: false };
            let (cost, can_pay) = self.price(&n.cost.iter().map(one).collect::<Vec<_>>());
            json!({"muffled": n.muffled, "heard_m": n.heard_m, "share_pct": n.share_pct, "site_m": n.site_m,
                "cost": cost, "can_pay": can_pay, "slower_pct": 100u32.saturating_sub(n.speed_pct)})
        });
        Some(json!({
            "noise": noise, "refine": self.refining(at), "maker": at.maker, "may_drive": at.may_drive,
            "hands_rest": self.game.hands_rest, "craft_works": at.craft_works.iter().map(|w| self.work_name(w)).collect::<Vec<_>>(),
            "entity": entity, "machine": m.id, "kind": m.kind, "tier": tier, "built_tier": at.setup.tier,
            "craft": at.craft, "aid_speed": at.setup.aid_speed, "aid_force": at.setup.aid_force, "tier_name": tier.checked_sub(1).and_then(|t| m.tiers.get(t)).map(|t| &t.name),
            "key_part_have": key_part.as_ref().map_or(0, |k| self.game.carries(k)), "key_part": key_part, "key_part_gone": at.key_part_gone, "next_tier": next,
            "work": at.work, "pattern": at.pattern, "turns": m.pattern, "worked_pct": at.worked, "on": at.on, "state": at.state, "about": at.about, "done_pct": at.done_pct,
            "seconds": all.recipes.get(&at.work).zip(now.as_ref())
                .map(|(r, p)| r.duration_ms / 1000.0 / (p.speed_pct / 100.0)),
            "speed": at.setup.speed, "speed_pct": now.as_ref().map(|p| p.speed_pct), "speeds": speeds,
            "now": now, "holds": at.holds.iter().map(|s| json!({"item": s.item, "amount": s.amount})).collect::<Vec<_>>(),
            "choices": choices, "slots": slots,
            // What can be made here with one's own hands.
            "by_hand": self.hand(Some(&m.id)),
            "market": (m.id == MARKET).then(|| self.market()),
        }))
    }

    fn stacks(&self, stacks: &[crate::Stack]) -> Vec<Value> {
        let most = |i: &str| self.all.items.get(i).map_or(0, |i| i.stack);
        stacks.iter().map(|s| json!({"item": s.item, "amount": s.amount, "stack": most(&s.item)})).collect()
    }

    /// What can be made by hand, with how often what is carried reaches. Without `at`: everything,
    /// and `bench` names where one has to stand for it. With it: what one makes standing at that machine.
    fn hand(&self, at: Option<&str>) -> Vec<Value> {
        let mine = self.game.skills.iter().filter_map(|s| self.all.skills.get(s));
        let works = self.all.guilds.values().flat_map(|g| &g.works);
        let works = works.filter(|w| self.game.works_used.contains(&w.gift.knack.id));
        let skilled: Vec<&String> = mine.flat_map(|s| &s.by_hand).chain(works.flat_map(|w| &w.gift.by_hand)).collect();
        self
            .open("now")
            .recipes
            .iter()
            .filter_map(|r| self.all.recipes.get(r))
.filter(|r| {
                let skill = skilled.contains(&&r.id);
                // A skill frees the hands of the bench.
                (r.by_hand || skill)
                    && match (at, &r.hand_at) {
                        (None, _) => true,
                        (Some(m), Some(bench)) => m == bench,
                        (Some(m), None) => r.machines.iter().any(|i| i == m),
                    }
            })
            .map(|r| {
                let (inputs, _) = self.price(&r.inputs);
                let times = r.inputs.iter().map(|i| (f64::from(self.game.carries(&i.item)) / i.amount).floor());
                let category = r.outputs.first().and_then(|o| self.all.items.get(&o.item)).map(|i| &*i.category);
                let bench = r.hand_at.as_ref().filter(|_| at.is_none() && !skilled.contains(&&r.id));
                json!({"recipe": r.id, "bench": bench, "category": category, "inputs": inputs, "outputs": r.outputs, "seconds": r.duration_ms / 1000.0,
                    "times": times.fold(f64::INFINITY, f64::min)})
            })
            .collect()
    }

    fn bag(&self) -> Value {
        json!({"slots": self.game.bag_slots, "stacks": self.stacks(&self.game.bag), "by_hand": self.hand(None),
            "tool": self.game.tool})
    }

    fn chest(&self, entity: u64) -> Option<Value> {
        if let Some(parcel) = self.game.parcels.iter().find(|p| p.entity == entity) {
            let slots = parcel.holds.len();
            return Some(
                json!({"entity": entity, "parcel": true, "slots": slots, "stacks": self.stacks(&parcel.holds)}),
            );
        }
        if let Some(cellar) = self.game.cellars.iter().find(|c| c.entity == entity) {
            let slots = self.all.fights.get("cellar_slots").copied().unwrap_or(20.0);
            return Some(
                json!({"entity": entity, "cellar": true, "slots": slots, "stacks": self.stacks(&cellar.holds)}),
            );
        }
        let at = self.game.machine(entity)?;
        let Some(m) = self.all.machines.get(&at.machine) else {
            // A horse or a hand cart.
            let t = self.all.transports.get(&at.machine)?;
            return Some(
                json!({"entity": entity, "machine": t.id, "of": "transport", "slots": t.slots, "tank_l": 0.0, "stacks": self.stacks(&at.holds)}),
            );
        };
        let mut answer = json!({"entity": entity, "machine": m.id, "slots": m.slots, "tank_l": m.tank_l, "stacks": self.stacks(&at.holds)});
        if let Some(gift) = &m.gives_for_worth {
            let goods = at.holds.iter().filter(|h| h.item != *gift);
            let value = |item: &str| self.all.items.get(item).and_then(|i| i.value).unwrap_or(0.0);
            let worth: f64 = goods.map(|h| value(&h.item) * f64::from(h.amount)).sum();
            let each = self.all.fights.get("keepsake_worth").copied().unwrap_or(500.0);
            answer["gives"] = json!({"item": gift, "worth": worth, "each": each});
        }
        Some(answer)
    }

    fn wall_store(&self, entity: u64) -> Option<Value> {
        let inside = &self.game.machine(entity)?.holds;
        let store = self.game.wall_stores.iter().find(|s| s.entity == entity)?;
        let mut answer = json!(store);
        let days = |e: &crate::Eats| f64::from(count(inside, &e.item)) / e.per_day;
        // The walls go hungry as soon as one thing they eat is gone.
        answer["lasts_h"] = match store.eats.iter().filter(|e| e.per_day > 0.0).map(days).reduce(f64::min) {
            Some(days) => json!(days * 24.0),
            None => Value::Null,
        };
        for (eats, to) in store.eats.iter().zip(answer["eats"].as_array_mut()?) {
            to["inside"] = json!(count(inside, &eats.item));
            to["carried"] = json!(self.game.carries(&eats.item));
        }
        Some(answer)
    }

    /// What the team stores and carries together.
    pub(crate) fn stock(&self, item: &str) -> u32 {
        let chests = self
            .game
            .machines
            .iter()
            .filter(|m| self.all.machines.get(&m.machine).is_some_and(|k| k.kind == "storage"));
        self.game.carries(item) + chests.map(|c| count(&c.holds, item)).sum::<u32>()
    }

    fn stage(&self) -> Value {
        let all = &self.all;
        let makes: BTreeMap<&str, f64> = self
            .game
            .lines
            .iter()
            .filter_map(|l| line(all, &self.game, &self.open("now"), &l.id, 1.0).map(|a| (l.product.as_str(), a.makes)))
            .fold(BTreeMap::new(), |mut sum, (item, n)| {
                *sum.entry(item).or_default() += n;
                sum
            });
        let delivery: Vec<Value> = all
            .stages
            .get(&self.game.stage)
            .into_iter()
            .filter(|_| !self.game.finished)
            .flat_map(|s| &s.delivery)
            .map(|d| {
                let done = self.game.delivered.get(&d.item).copied().unwrap_or(0);
                json!({"item": d.item, "need": d.amount, "done": done, "carried": self.game.carries(&d.item),
                    "stock": self.stock(&d.item), "per_min": makes.get(d.item.as_str()).copied().unwrap_or(0.0)})
            })
            .collect();
        let mut steps: Vec<_> = all
            .unlocks
            .values()
            .filter(|u| u.stage == self.game.stage && matches!(u.how.as_str(), "milestone" | "research"))
            .collect();
        steps.sort_by_key(|u| (u.how != "milestone", u.order, &u.id));
        let steps: Vec<Value> = steps
            .iter()
            .map(|u| {
                let ready = u.needs.iter().all(|n| self.game.unlocked.contains(n));
                let (mut cost, can_pay) = self.price(&u.cost);
                for c in &mut cost {
                    c["stock"] = json!(self.stock(c["item"].as_str().unwrap_or_default()));
                }
                let state = match (self.game.unlocked.contains(&u.id), ready) {
                    (true, _) => "done",
                    (_, true) => "open",
                    _ => "locked",
                };
                json!({"id": u.id, "state": state, "can_pay": can_pay, "cost": cost, "needs": u.needs,
                    "gives": {"machine": u.gives.machines, "transport": u.gives.transports,
                              "structure": u.gives.structures, "recipe": u.gives.recipes}})
            })
            .collect();
        json!({"stage": self.game.stage, "order": all.stage_order(&self.game.stage), "stages": all.stages.len(),
            "join_code": self.game.join_code, "mark": self.game.mark,
            "marks_taken": self.game.marks_taken, "delivery": delivery, "steps": steps,
            "id": self.game.stage, "finished": self.game.finished, "great_clock": self.game.great_clock,
            "great_share": self.game.great_share,
                "guild": self.game.guild, "guilds_open": self.guilds_open()})
    }

    /// Who of the team is here, with the names of their trades.
    fn members(&self) -> Value {
        let name = |id: &String| self.all.trades.get(id).map_or_else(|| id.clone(), |t| t.name.clone());
        let one = |m: &crate::Mate| {
            let mut out = json!(m);
            out["trades"] = m.trades.iter().map(name).collect();
            out
        };
        self.game.team.iter().map(one).collect()
    }

    /// The branches of skills with the player's rank in each, and for every skill whether they have it, can press it,
    /// and if not, why.
    fn skills(&self) -> Value {
        let (all, game) = (&self.all, &self.game);
        let order = |stage: &str| all.stages.get(stage).map_or(0, |s| s.order);
        let have = |id: &String| game.skills.contains(id);
        let branches: Vec<Value> = (BRANCHES.iter().enumerate())
            .map(|(b, branch)| {
                let mut skills: Vec<_> = all.skills.values().filter(|s| s.branch == *branch).collect();
                skills.sort_by_key(|s| s.number);
                let (rank, tenths) = game.ranks.get(b).copied().unwrap_or_default();
                let used = skills.iter().filter(|s| have(&s.knack.id)).count();
                let open = usize::from(rank).saturating_sub(used);
                let skills: Vec<Value> = (skills.iter())
                    .map(|s| {
                        let id = &s.knack.id;
                        let mine = have(id);
                        let why = if mine {
                            let rests = skills.iter().any(|o| o.needs == *id && have(&o.knack.id));
                            if rests {
                                "carries"
                            } else {
                                ""
                            }
                        } else if order(&game.stage) < order(&s.stage) {
                            "stage"
                        } else if !s.needs.is_empty() && !have(&s.needs) {
                            "needs"
                        } else if open == 0 {
                            "rank"
                        } else if game.skills.len() >= game.skills_most as usize {
                            "full"
                        } else {
                            ""
                        };
                        json!({"id": id, "name": s.knack.name, "description": s.knack.description, "mine": mine,
                            "why": why, "key": ON_KEY.contains(&&*s.ability), "makes": s.by_hand,
                            "new": !s.ability.is_empty() || !s.by_hand.is_empty(), "rests": game.rests.get(id), "needs": s.needs, "changes": changes(&s.knack),
                            "needs_name": all.skills.get(&s.needs).map(|n| &n.knack.name),
                            "stage": all.stages.get(&s.stage).map(|n| &n.name)})
                    })
                    .collect();
                json!({"id": branch, "rank": rank, "tenths": tenths, "open": open, "skills": skills})
            })
            .collect();
        json!({"have": game.skills.len(), "most": game.skills_most, "branches": branches})
    }

    /// The trades and what can be eaten and drunk, and what the player has of both.
    fn trades(&self) -> Value {
        let all = &self.all;
        let trades: Vec<Value> = (all.trades.values())
            .map(|t| {
                json!({"id": t.id, "name": t.name, "description": t.description,
                    "mine": self.game.trades.contains(&t.id), "changes": changes(t)})
            })
            .collect();
        let fare: Vec<Value> = (all.fare.values())
            .map(|f| {
                let left = self.game.fed.iter().find(|(id, _)| *id == f.id).map_or(0, |(_, left)| *left);
                json!({"item": f.id, "drink": f.drink, "have": self.game.carries(&f.id), "left": left,
                    "changes": changes(f)})
            })
            .collect();
        json!({"trades": trades, "fare": fare})
    }

    /// A balance number of the guilds; the server holds to the same.
    fn guild_number(&self, id: &str, or: u32) -> u32 {
        self.all.fights.get(id).map_or(or, |n| *n as u32)
    }

    pub(crate) fn guilds_open(&self) -> bool {
        let from = self.guild_number("guild_from_stage", 1);
        !self.all.guilds.is_empty() && self.all.stage_order(&self.game.stage) >= from
    }

    /// The guilds with what each gives and its master works, and which the player and the others are in.
    fn guild(&self) -> Value {
        let (all, game) = (&self.all, &self.game);
        let order = all.stage_order(&game.stage);
        let side_rank = self.guild_number("guild_side_rank", 3) as usize;
        let side_from = self.guild_number("guild_side_from_stage", 3);
        let mut guilds: Vec<&Guild> = all.guilds.values().collect();
        // The own ones first, and the others as the game counts them.
        let place = |g: &Guild| match &g.gift.knack.id {
            id if *id == game.guild => 0,
            id if *id == game.side_guild => 1,
            _ => 2,
        };
        guilds.sort_by_key(|g| place(g));
        let guilds: Vec<Value> = guilds
            .into_iter()
            .map(|g| {
                let id = &g.gift.knack.id;
                let used = |w: &&Work| game.works_used.contains(&w.gift.knack.id);
                let rank = g.works.chunks(WORKS_PER_RANK).take_while(|r| r.iter().any(|w| used(&w))).count();
                let most = match () {
                    () if *id == game.guild => GUILD_RANKS,
                    () if *id == game.side_guild => side_rank,
                    () => 0,
                };
                let ranks: Vec<Value> = (g.works.chunks(WORKS_PER_RANK).enumerate())
                    .map(|(at, works)| {
                        let why = match at + 1 {
                            n if most > 0 && n > most => "side",
                            n if n > order as usize => "stage",
                            n if n > rank + 1 => "rank",
                            _ => "",
                        };
                        let works: Vec<Value> =
                            works.iter().map(|w| self.work(w, most > 0 && why.is_empty())).collect();
                        json!({"why": why, "works": works})
                    })
                    .collect();
                let (cost, can_pay) = self.price(&g.change_cost);
                json!({"id": id, "description": g.gift.knack.description, "machines": g.machines,
                    "every_machine": g.every_machine, "hand": g.hand, "hand_speed_pct": g.hand_speed_pct,
                    "gives": gives(&g.gift), "rank": rank, "ranks": ranks,
                    "mates": game.mates.iter().filter(|m| *m == id).count(), "cost": cost, "can_pay": can_pay})
            })
            .collect();
        // Nothing is paid for the first one, nor by anybody while the team is in its first stage.
        json!({"mine": game.guild, "side": game.side_guild, "open": self.guilds_open(), "order": order,
            "free": order <= 1 || game.guild.is_empty(),
            "side_free": order <= 1 || game.side_guild.is_empty() && !self.has_other_works(),
            "side_open": !game.guild.is_empty() && (game.alone || order >= side_from), "side_from": side_from,
            "side_rank": side_rank, "guilds": guilds})
    }

    /// Whether the player has made anything in a guild that isn't their main one.
    fn has_other_works(&self) -> bool {
        let others = self.all.guilds.values().filter(|g| g.gift.knack.id != self.game.guild);
        others.flat_map(|g| &g.works).any(|w| self.game.works_made.contains(&w.gift.knack.id))
    }

    /// The name of a master work with its id.
    fn work_name(&self, id: &str) -> Value {
        let mut works = self.all.guilds.values().flat_map(|g| &g.works);
        let work = works.find(|w| w.gift.knack.id == id);
        json!({"id": id, "name": work.map(|w| &w.gift.knack.name), "like": work.map(|w| &w.like)})
    }

    /// One master work, and whether it can be made or put in use now.
    fn work(&self, w: &Work, open: bool) -> Value {
        let id = &w.gift.knack.id;
        let (made, used) = (self.game.works_made.contains(id), self.game.works_used.contains(id));
        let (cost, can_pay) = self.price(&w.price);
        json!({"id": id, "name": w.gift.knack.name, "like": w.like, "made": made, "used": used, "gives": gives(&w.gift),
            "cost": cost, "can": open && !used && (made || can_pay)})
    }

    /// How far a machine is refined, with what the next step in each line takes and what the machine makes then.
    fn refining(&self, at: &crate::Standing) -> Option<Value> {
        let refine = at.refine.as_ref()?;
        let used: u8 = refine.lines.iter().map(|l| l.steps).sum();
        // What an engine gives and how long its fuel lasts say nothing about any other machine, and the other way round.
        let engine = self.all.machines.get(&at.machine).is_some_and(|m| m.kind == "generator");
        let fits = |gain: &Value| match gain["of"].as_str() {
            Some("force" | "fuel") => engine,
            Some("speed" | "power" | "waste" | "free" | "extra") => !engine,
            _ => true,
        };
        let lines: Vec<Value> = (refine.lines.iter())
            .map(|l| {
                let one =
                    |s: &crate::Stack| Amount { item: s.item.clone(), amount: s.amount.into(), by_product: false };
                let (cost, can_pay) = self.price(&l.cost.iter().map(one).collect::<Vec<_>>());
                let why = match () {
                    () if !l.useful => "useless",
                    () if l.steps >= REFINE_MOST => "most",
                    () if used >= refine.most => "full",
                    () if !can_pay => "goods",
                    () => "",
                };
                let then = crate::Setup { touch: l.then.clone(), ..at.works_as(&self.all) };
                let mut step = self.all.refining.get(&l.id).map(|r| touched(&r.touch)).unwrap_or_default();
                step.retain(fits);
                json!({"id": l.id, "steps": l.steps, "why": why, "cost": cost, "can_pay": can_pay, "gives": step,
                    "then": plan::process(&self.all, &at.work, &at.machine, &then)})
            })
            .collect();
        Some(json!({"most": refine.most, "used": used, "each": REFINE_MOST, "lines": lines}))
    }

    /// What a weapon or armour of these parts is like, roughly: the game answers this from its own rules.
    fn like(&self, what: u64, parts: u64) -> Value {
        const WEAPONS: [&str; 7] = ["weapon", "axe", "mace", "dagger", "fists", "bow", "shield"];
        let number = |id: String| self.all.fights.get(&format!("fight_{id}")).copied().unwrap_or(100.0);
        if what >= 16 {
            let make = ["work", "padded", "riveted", "plate"][(what & 3) as usize];
            let of = |id: &str| 100.0 - number(format!("armour_{make}_{id}_pct"));
            let slows = number(format!("armour_{make}_weight_pct"));
            let facts =
                json!({"cut": of("cut"), "stab": of("stab"), "blunt": of("blunt"), "slows": slows, "lasts": 30});
            return json!({"class": 1, "tier": 3, "facts": facts});
        }
        let name = WEAPONS[what as usize % 7];
        let of = |id: &str| number(format!("{name}_{id}"));
        let class = [1, 1, 2, 0][(parts >> 3 & 3) as usize];
        let lasts = self.all.fights.get("gear_wear_weapon").copied().unwrap_or(60.0);
        let facts = json!({"damage": of("full_damage"), "reach": of("length"), "fast": 10_000.0 / of("pace_pct"),
            "tires": of("cost_pct"), "walking": of("step_pct"), "back": of("back_pct"), "crush": of("crush_pct"),
            "cover": of("cover_pct"), "lasts": lasts});
        json!({"class": class, "tier": 3, "facts": facts})
    }

    fn body(&self) -> Value {
        let parts: Vec<Value> = self
            .game
            .body
            .iter()
            .map(|p| {
                let can: Vec<Value> = self
                    .game
                    .treatments
                    .iter()
                    .filter(|t| t.parts.is_empty() || t.parts.contains(&p.id))
                    .filter(|t| {
                        // a broken limb gets no health back before it is set
                        let ruined = ["ruined", "broken"].iter().any(|w| p.wounds.contains(*w) && !t.cures.contains(*w));
                        let below = |now: f64, most: f64| now < most * if t.most_pct > 0.0 { t.most_pct / 100.0 } else { 1.0 };
                        t.cures.iter().any(|c| p.wounds.contains(c))
                            || (t.heals > 0.0 && below(p.health, p.most) && !ruined)
                            || (t.life > 0.0 && self.game.life.is_some_and(|life| below(life, 100.0)))
                    })
                    .map(|t| json!({"item": t.item, "have": self.game.carries(&t.item), "seconds": t.seconds,
                        "cures": t.cures.intersection(&p.wounds).collect::<Vec<_>>(), "leaves": t.leaves, "heals": t.heals, "life": t.life}))
                    .collect();
                json!({"id": p.id, "health": p.health, "most": p.most, "wounds": p.wounds, "armour": p.armour, "treatments": can})
            })
            .collect();
        json!({"parts": parts, "life": self.game.life, "food": self.game.food, "water": self.game.water,
            "treating": self.game.treating})
    }

    /// Everything that some machine can make, for the planner's list.
    fn products(&self, reach: &str) -> Value {
        let open = self.open(reach);
        let made: BTreeSet<&str> = open
            .recipes
            .iter()
            .filter_map(|r| self.all.recipes.get(r))
            .filter(|r| r.machines.iter().any(|m| open.machines.contains(m)))
            .map(Self::made)
            .collect();
        let goals: BTreeSet<&str> = self
            .all
            .stages
            .get(&self.game.stage)
            .into_iter()
            .flat_map(|s| &s.delivery)
            .map(|d| d.item.as_str())
            .collect();
        let mut list: Vec<_> = made.iter().filter_map(|i| self.all.items.get(*i)).collect();
        list.sort_by_key(|i| (!goals.contains(i.id.as_str()), self.all.stage_order(&i.stage), &i.category, &i.name));
        json!({"products": list.iter().map(|i| json!({"item": i.id, "stage": i.stage, "goal": goals.contains(i.id.as_str())}))
            .collect::<Vec<_>>()})
    }

    /// Every thing that a recipe makes or takes, by name; or for one thing what makes it and what takes it.
    fn book(&self, item: Option<&str>) -> Value {
        let recipes = || self.all.recipes.values();
        let Some(item) = item else {
            let all: BTreeSet<&str> =
                recipes().flat_map(|r| r.inputs.iter().chain(&r.outputs)).map(|a| a.item.as_str()).collect();
            let mut all: Vec<&str> = all.into_iter().collect();
            all.sort_by_key(|i| self.all.name("item", i));
            return json!({"items": all});
        };
        let open = self.open("now");
        let ways = |of: fn(&crate::Recipe) -> &[crate::Amount]| {
            let mut found: Vec<&crate::Recipe> = recipes().filter(|r| of(r).iter().any(|a| a.item == item)).collect();
            // What can be done now stands first.
            found.sort_by_key(|r| (!open.recipes.contains(&r.id), r.alternate));
            found
                .iter()
                .map(|r| {
                    json!({"recipe": r.id, "machines": r.machines, "inputs": r.inputs, "outputs": r.outputs,
                        "seconds": r.duration_ms / 1000.0, "by_hand": r.by_hand, "hand_at": r.hand_at, "region": r.region, "from_m": r.from_m, "locked": !open.recipes.contains(&r.id)})
                })
                .collect::<Vec<_>>()
        };
        json!({"made": ways(|r| &r.outputs), "used": ways(|r| &r.inputs)})
    }

    fn made(r: &crate::Recipe) -> &str {
        r.main()
    }

    /// Those at hand and those begun first, then the nearest.
    fn clocks(&self) -> Value {
        let all = &self.all;
        let mut clocks: Vec<_> = self.game.clocks.iter().filter_map(|c| Some((c, all.clocks.get(&c.id)?))).collect();
        clocks.sort_by(|(a, _), (b, _)| {
            let rank = |c: &ClockState| (!c.here, !(c.mended || c.missing.is_some()));
            rank(a).cmp(&rank(b)).then(a.away_m.total_cmp(&b.away_m))
        });
        let one = |(c, clock): (&ClockState, &Clock)| {
            let wanted: Vec<(&str, u32)> = match &c.missing {
                Some(missing) => missing.iter().map(|s| (s.item.as_str(), s.amount)).collect(),
                None if c.mended => vec![],
                None => clock.goods.iter().map(|a| (a.item.as_str(), a.amount as u32)).collect(),
            };
            let line = |(item, need): (&str, u32)| json!({"item": item, "need": need, "have": self.game.carries(item)});
            let missing: Vec<Value> = wanted.into_iter().map(line).collect();
            let other: Vec<Value> = c.other_bonus.iter().map(|s| line((s.item.as_str(), s.amount))).collect();
            let drawing = |id: &String| {
                let makes = all.unlocks.get(id).map_or(&[][..], |u| &u.gives.recipes[..]);
                json!({"unlock": id, "recipes": makes})
            };
            json!({"id": c.id, "name": clock.name, "region": clock.region, "away_m": c.away_m, "here": c.here,
                "mended": c.mended, "missing": missing, "bonus": c.bonus, "other_bonus": other,
                "strength_pct": c.strength_pct, "reach_m": c.reach_m,
                "drawings": c.drawings.iter().map(drawing).collect::<Vec<_>>()})
        };
        json!({"clocks": clocks.into_iter().map(one).collect::<Vec<_>>()})
    }

    fn plan(&self, question: &Value) -> Option<Value> {
        let wish: Wish = serde_json::from_value(question["wish"].clone()).ok()?;
        self.all.items.get(&wish.product)?;
        let open = self.open(question["reach"].as_str().unwrap_or_default());
        let answer = plan(&self.all, &open, &wish);
        // The other ways to make each item, so that the player can choose.
        let every = crate::processes(&self.all, &open, &BTreeMap::new());
        let mut choices: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for s in answer.steps.iter().filter(|s| s.process.kind != "power") {
            let same = every.iter().filter(|p| p.main == s.process.main).map(|p| p.id.as_str()).collect();
            choices.insert(&s.process.main, same);
        }
        // How many of each engine would give the force.
        let engines: Vec<Value> = every
            .iter()
            .filter(|p| p.kind == "power")
            .map(|p| {
                let count = (answer.peak_kw / p.gives_kw).ceil();
                json!({"process": p.id, "machine": p.machine, "fuel": p.of, "count": count, "gives_kw": p.gives_kw,
                    "inputs": p.inputs.iter().map(|i| json!({"item": i.item, "per_min": i.per_min * answer.peak_kw / p.gives_kw})).collect::<Vec<_>>()})
            })
            .collect();
        let mut out = json!(answer);
        out["choices"] = json!(choices);
        out["engines"] = json!(engines);
        // How many of each already stand in sight and do just this.
        for s in out["steps"].as_array_mut().into_iter().flatten() {
            let (machine, of) = (&s["process"]["machine"], &s["process"]["of"]);
            let have = self.game.machines.iter().filter(|m| *machine == *m.machine && *of == *m.work).count();
            s["have"] = json!(have);
        }
        for c in out["cost"].as_array_mut().into_iter().flatten() {
            c["stock"] = json!(self.stock(c["item"].as_str().unwrap_or_default()));
        }
        Some(out)
    }

    /// The machine with this number, for `standin`.
    pub(crate) fn standing(&mut self, entity: u64) -> Option<&mut Standing> {
        self.game.machines.iter_mut().find(|m| m.entity == entity)
    }
}

/// A line of refining takes no more steps than this.
const REFINE_MOST: u8 = 5;

/// What one touch changes: how often it counts, and of which machines if not of all.
fn touched(touch: &Touch) -> Vec<Value> {
    let one = |(of, n): (&str, f64)| json!({"of": of, "n": n, "each": touch.each, "machines": touch.machines});
    touch.changes().into_iter().map(one).collect()
}

/// What a guild or a master work gives, one after the other: numbers of machines and of the player, what it lets them do
/// and what it lets them make by hand.
fn gives(gift: &Gift) -> Vec<Value> {
    let mut all: Vec<Value> = gift.touches.iter().flat_map(touched).collect();
    all.extend(changes(&gift.knack));
    if gift.carry_pct > 0.0 {
        all.push(json!({"of": "carry", "n": gift.carry_pct - 100.0}));
    }
    if gift.gap_pct > 0.0 {
        // a smaller gap: so many more goods pass
        all.push(json!({"of": "belts", "n": (10_000.0 / gift.gap_pct - 100.0).round()}));
    }
    if !gift.ability.is_empty() {
        all.push(json!({"can": gift.ability}));
    }
    if !gift.by_hand.is_empty() {
        all.push(json!({"makes": gift.by_hand}));
    }
    all
}

/// What a trade, a meal or a skill changes.
fn changes(knack: &Knack) -> Vec<Value> {
    knack.changes().iter().map(|(of, n)| json!({"of": of, "n": n})).collect()
}

#[cfg(test)]
mod tests {
    use crate::{Catalogue, Game, Screens};
    use serde_json::json;
    use std::path::Path;

    #[test]
    fn a_new_team_sees_every_belt_in_a_row_and_what_opens_it() {
        let content = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let game: Game = serde_json::from_value(json!({"stage": "settlement"})).unwrap();
        let menu = Screens::new(Catalogue::load(&content, "en").unwrap(), game).ask(&json!({"ask": "build_menu"}));
        let groups = menu["groups"].as_array().unwrap();
        let moves = groups.iter().find(|g| g["id"] == "move").unwrap()["entries"].as_array().unwrap();
        let first = moves.iter().position(|e| e["id"] == "belt_1").unwrap();
        let speeds = moves[first..first + 6].iter().map(|e| e["facts"]["per_min"].as_f64().unwrap() as u32);
        assert_eq!(speeds.collect::<Vec<_>>(), [60, 100, 150, 300, 400, 600]);
        assert!(moves[first..first + 6].iter().all(|e| e["locked_by"] != ""));
        // Other things of later stages stay a surprise.
        assert!(moves.iter().all(|e| e["id"] != "airship"));
    }
}
