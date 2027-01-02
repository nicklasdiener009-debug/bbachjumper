//! The running game behind the menus: what the client core knows, in the words of the screens,
//! and the wishes of the screens as commands.
//!
//! What the client core doesn't tell yet stays empty: the body, the report of a raid,
//! expeditions. Such a wish is refused, and the server has the last word on all others.

use crate::fallen;
use crate::host::{Host, Open};
use crate::raid;
use crate::shelf::Shelf;
use crate::signals;
use crate::village;
use crate::{glance, signs, spider, steps};
use ff_api::{
    Aim, Barter, BuildKind, EntityId, Filter, GroundAct, GuildAct, PlayerCommand, PlayerId, Refusal, RouteStop, SiteId,
    Stack,
};
use ff_client_core::carts::{yard_kind, YARDS};
use ff_client_core::{
    BuiltKind, Client, MachineState, MachineView, MarkSeen, Parting as End, Said, Shape, Speaker, State,
    BUILT_SQUARE_M, STRENGTHS,
};
use ff_content::{
    Condition, Content, Form, ItemId, Machine, MachineId, MachineKind, SlotPart, Source, StructureId, TransportKind,
    Yield, BOOST_SLOTS, PART_SLOTS,
};
use ff_menus::relief::{Shape as Relief, Spot};
use ff_menus::Door;
use ff_protocol::wound;
use ff_screens::road::DELIVERY;
use ff_screens::start::{clean, Invitation};
use ff_screens::{map, Catalogue, Deeds, Files, Game, Screens, Setup, Standing};
use ff_server::Rights;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// `content/extra`: what only the screens need. The client core has the rest.
const EXTRA: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/extra.rs"));

/// What the screens know of the game between two looks at it.
pub struct Known {
    screens: RefCell<Screens>,
    /// Wishes the server hasn't answered yet, by number.
    sent: BTreeSet<u32>,
    shelf: RefCell<Shelf>,
    /// The machines gathered so far for the factory page, which is put together over several pictures.
    page: RefCell<Vec<Standing>>,
    /// The page made of them, until the last step adds to it and hands it out.
    ready: RefCell<Value>,
}

impl Known {
    pub fn new(language: &str) -> Result<Self, String> {
        Ok(Self {
            screens: RefCell::new(screens(language)?),
            sent: BTreeSet::new(),
            shelf: Default::default(),
            page: Default::default(),
            ready: Default::default(),
        })
    }

    /// The name of a thing in the content, as the screens write it.
    pub fn name(&self, kind: &str, id: &str) -> String {
        self.screens.borrow().all.name(kind, id)
    }

    /// The door for a call of [`ff_menus::Menus`].
    pub fn door<'a>(&'a mut self, client: &'a mut Client) -> Real<'a> {
        Real { known: self, client }
    }

    /// Whether the menus sent the wish with this number. Says so once.
    pub fn sent(&mut self, number: u32) -> bool {
        self.sent.remove(&number)
    }
}

/// In so many parts the machines of the factory page are gathered, one a picture.
const PAGE_PARTS: u64 = 8;

pub struct Real<'a> {
    known: &'a mut Known,
    client: &'a mut Client,
}

impl Real<'_> {
    /// One step of the factory page, so that a large factory is not felt while the page lies
    /// open: the machines part by part, then what is made of them, then where the trouble
    /// begins. `{"more": true}` until the last step, which gives the whole answer.
    fn factory_step(&self, step: u64) -> Value {
        let mut screens = self.known.screens.borrow_mut();
        let mut page = self.known.page.borrow_mut();
        let more = json!({"more": true});
        if step == 0 {
            page.clear();
        }
        if step < PAGE_PARTS {
            let part = json!({"ask": "factory", "part": step, "parts": PAGE_PARTS});
            look(&mut screens.game, self.client, &part, &BTreeSet::new());
            page.append(&mut screens.game.machines);
            return more;
        }
        if step == PAGE_PARTS {
            screens.game.machines = std::mem::take(&mut *page);
            screens.game.around = around(self.client);
            screens.game.noise = factory_noise(self.client);
            *self.known.ready.borrow_mut() = screens.ask(&json!({"ask": "factory"}));
            return more;
        }
        let mut answer = self.known.ready.take();
        answer["roots"] = glance::roots(self.client);
        answer
    }

    /// Puts a drawn weapon away. The server says no in a fight.
    fn sheathe(&mut self) {
        if self.client.can(&PlayerCommand::Sheathe {}).is_ok() {
            let number = self.client.send(PlayerCommand::Sheathe {});
            self.known.sent.insert(number);
        }
    }
}

impl Door for Real<'_> {
    fn ask(&self, question: &Value) -> Value {
        if question["ask"] == "link" {
            return link(self.client);
        }
        if question["ask"] == "errors" {
            return json!(crate::crash::report());
        }
        if question["ask"] == "talk" {
            return talk(self.client);
        }
        if question["ask"] == "voices" {
            return speaks(self.client);
        }
        if question["ask"] == "sights" {
            return sights(self.client);
        }
        if question["ask"] == "raid_sight" {
            return raid::sight(self.client);
        }
        if question["ask"] == "fallen" {
            return fallen::answer(self.client);
        }
        if question["ask"] == "expedition" {
            return self.client.round_times().map_or(Value::Null, |(ends, exits, leaves)| {
                json!({"ends_s": ends.ceil(), "exits_s": exits.ceil(), "leaves_s": leaves.map(f64::ceil),
                    "danger": self.client.danger(), "pocket": pocket(self.client)})
            });
        }
        if question["ask"] == "invite" {
            return invite(self.client);
        }
        if question["ask"] == "soft" {
            return ff_api::Ground::soft(&**self.client.land(), self.client.me().pos).into();
        }
        if question["ask"] == "glance" {
            return glance::glance(self.client);
        }
        if question["ask"] == "overview" {
            return glance::overview(self.client);
        }
        if question["ask"] == "network" {
            return entity(question).map_or(Value::Null, |e| glance::network(self.client, e, &question["with"]));
        }
        if question["ask"] == "village" {
            return entity(question).map_or(Value::Null, |e| village::answer(self.client, e));
        }
        if question["ask"] == "vat" {
            return entity(question).map_or(Value::Null, |e| crate::vat::answer(self.client, e, &question["draft"]));
        }
        if question["ask"] == "spider" {
            return spider::spider(self.client);
        }
        if question["ask"] == "exhibit_near" {
            return near_to_show(self.client);
        }
        if question["ask"] == "exhibits" {
            return exhibits(self.client);
        }
        if question["ask"] == "season" {
            return season(self.client);
        }
        if question["ask"] == "parts" {
            return crate::workshop::answer(self.client, question);
        }
        if question["ask"] == "blueprints" {
            return self.known.shelf.borrow_mut().answer(self.client, question["chosen"].as_u64());
        }
        if question["ask"] == "machine" {
            if let Some(sorter) = entity(question).and_then(|e| sorter(self.client, e)) {
                return sorter;
            }
            if let Some(clutch) = entity(question).and_then(|e| clutch(self.client, e)) {
                return clutch;
            }
            if let Some(pump) = entity(question).and_then(|e| pump(self.client, e)) {
                return pump;
            }
            if let Some(signal) = entity(question).and_then(|e| signals::answer(self.client, e)) {
                return signal;
            }
        }
        if let (Some("factory"), Some(step)) = (question["ask"].as_str(), question["step"].as_u64()) {
            return self.factory_step(step);
        }
        let mut screens = self.known.screens.borrow_mut();
        let asked = if question["ask"] == "lesson" { screens.lesson_machines() } else { BTreeSet::new() };
        // The look that the menus take every few seconds must not be felt: only what it keeps is worked out.
        let record = question["for"] == "record";
        match question["ask"].as_str() {
            Some("land") => screens.game.land = land(self.client),
            Some("ground") => screens.game.ground = ground(self.client),
            Some("map") if !record => screens.game.around = around(self.client),
            Some("factory") if !record => {
                screens.game.around = around(self.client);
                screens.game.noise = factory_noise(self.client);
            }
            Some("old_machine") => screens.game.old_machine = old_machine(self.client),
            // A lesson points the way to veins and fields.
            Some("lesson") => {
                screens.game.ground = ground(self.client);
                screens.game.around.me = somebody(self.client.me().feet, self.client.me().turn);
            }
            Some("finds") => {
                screens.game.around.me = around_me(self.client);
                screens.game.finds = finds(self.client);
                screens.game.calls = calls(self.client);
            }
            _ => {}
        }
        look(&mut screens.game, self.client, question, &asked);
        let mut answer = screens.ask(question);
        if question["ask"] == "chest" && YARDS.iter().any(|y| answer["machine"] == y.1) {
            if let Some(here) = entity(question) {
                let mut rounds = rounds(self.client, here);
                if let (Some(all), Some(stacks)) = (rounds.as_object_mut(), answer["stacks"].as_array()) {
                    all.insert("held".into(), stacks.iter().map(|s| s["item"].clone()).collect());
                }
                answer["rounds"] = rounds;
            }
        }
        if let (Some("chest"), Some(here)) = (question["ask"].as_str(), entity(question)) {
            answer["village"] = json!(village::open_here(self.client, here));
            answer["vat"] = json!(self.client.is_vat(here));
        }
        if question["ask"] == "gear" {
            let one = |asked: &Value| {
                let (what, parts) = (asked[0].as_u64()? as u8, asked[1].as_u64()? as u32);
                like(self.client.shown(what, parts))
            };
            answer["shown"] = question["show"].as_array().into_iter().flatten().map(one).collect();
            answer["held"] = json!(like(self.client.shown_held()));
        }
        if question["ask"] == "factory" && !record {
            answer["roots"] = glance::roots(self.client);
        }
        if record && !question["part"].is_null() {
            answer["part"] = question["part"].clone();
        }
        if question["ask"] == "bag" {
            answer["signs"] = signs::in_bag(self.client);
            let content = self.client.content();
            answer["tool"] = json!(self.client.tool_in_hand().and_then(|t| content.item(t)).map(|i| &i.id));
            // making by hand takes from the chests in reach what the bag lacks
            let near = self.client.goods_in_reach().into_iter();
            let near = near.filter_map(|(item, n)| Some((content.item(item)?.id.clone(), json!(n))));
            answer["near"] = Value::Object(near.collect());
            for recipe in answer["by_hand"].as_array_mut().into_iter().flatten() {
                if !recipe["bench"].is_null() {
                    recipe["near"] = json!(self.client.bench_near(recipe["recipe"].as_str().unwrap_or_default()));
                }
            }
        }
        if question["ask"] == "chest" && !answer.is_null() {
            answer["signs"] = entity(question)
                .map_or(Value::Null, |entity| signs::on(self.client, ff_api::SignedOn::Thing { entity }));
        }
        if question["ask"] == "machine" {
            if !answer["market"].is_null() {
                answer["market"]["signs"] = signs::sold(self.client);
            }
            answer["wound"] = json!(entity(question).is_some_and(|e| self.client.wound().contains(&e)));
            answer["why"] = entity(question).map_or(Value::Null, |e| glance::why(self.client, e));
            if let Some(e) = entity(question).filter(|_| !answer["now"].is_null()) {
                answer["shafts"] = steps::force(self.client, e);
                answer["steps"] = steps::steps(&screens, self.client, e).into();
            }
            answer["river"] = entity(question).map_or(Value::Null, |e| glance::river(self.client, e));
            fit_to_this_world(&mut answer, self.client, entity(question));
            if answer["machine"] == GATE {
                answer["gate"] = gate(self.client);
            }
            if let Some(season) = entity(question).and_then(|e| season_of(self.client, e)) {
                answer["season"] = season;
            }
        }
        answer
    }

    fn land(&self) -> Option<Arc<Relief>> {
        let map = Arc::clone(self.client.land());
        let side = metres(-2 * map.land().corner_mm());
        let at = move |x: f32, z: f32| {
            let (x, z) = ((x * 1000.0) as i32, (z * 1000.0) as i32);
            let land = map.land();
            Spot {
                height: metres(land.height(x, z)) as f32,
                ground: land.ground(x, z) as u8,
                water: land.water(x, z).is_some(),
            }
        };
        Some(Arc::new(Relief { side: side as f32, at: Box::new(at) }))
    }

    fn send(&mut self, wish: &Value) -> Value {
        // Talking changes nothing in the world, so it is no command.
        let talked = match wish["do"].as_str() {
            Some("hold_tool") => {
                // The tool doesn't fit beside a drawn weapon, which goes away for it.
                let tool = self.client.content().find_item(wish["item"].as_str().unwrap_or_default());
                let holds = tool.is_some_and(|tool| self.client.hold_tool(tool));
                if holds {
                    self.sheathe();
                }
                Some(holds)
            }
            Some("say") => Some(say(self.client, wish["text"].as_str().unwrap_or_default())),
            Some("point") => Some(self.client.point()),
            Some("emote") => {
                let kind = wish["kind"].as_u64().and_then(|n| u8::try_from(n).ok());
                Some(kind.is_some_and(|kind| self.client.emote(kind)))
            }
            Some("mute") => {
                self.client.mute(wish["name"].as_str().unwrap_or_default(), wish["yes"] == true);
                Some(true)
            }
            Some("brew_pick") => {
                self.client.pick_flask(wish["tag"].as_u64().and_then(|n| u16::try_from(n).ok()).unwrap_or(0));
                Some(true)
            }
            _ => None,
        };
        if let Some(told) = talked {
            return if told { json!({"ok": true}) } else { json!({"refused": "not_possible_here"}) };
        }
        if let Some(done) = as_host(self.client, wish) {
            return done.map_or_else(|why| json!({"refused": why}), |()| json!({"ok": true}));
        }
        // Not a command of the world: the server gathers who wants to go.
        if wish["do"] == "destination" {
            let ok = wish["index"]
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .is_some_and(|i| self.client.select_destination(i));
            return json!({"ok": ok});
        }
        if wish["do"] == "commission" {
            self.client.want(wish["kind"].as_u64().and_then(|n| u8::try_from(n).ok()).unwrap_or(0));
            return json!({"ok": true});
        }
        if wish["do"] == "set_off" {
            self.client.ready(wish["on"].as_bool().unwrap_or(false));
            return json!({"ok": true});
        }
        if let Some(done) = self.known.shelf.get_mut().send(self.client, wish) {
            return done.unwrap_or_else(|why| json!({"refused": why}));
        }
        // From a quick slot: whatever is in the hands goes away, the weapon is put on if it isn't yet, and drawn.
        if wish["do"] == "take_weapon" {
            let gear = serde_json::from_value(wish["gear"].clone()).ok().map(ff_api::GearCode);
            // Without it the server would say no to putting it on, and the one before would be drawn.
            let weapon = gear.unwrap_or(self.client.gear()).0[0] & 0x7f;
            let has = |a: &ff_client_core::Armed| a.sets == 0 && u32::from(a.choice) == weapon && a.bag + a.own > 0;
            if !self.client.armory().iter().any(has) {
                return json!({"refused": "not_enough_items"});
            }
            self.client.hold(None);
            self.sheathe();
            let all = gear.map(|gear| PlayerCommand::Equip { gear }).into_iter().chain([PlayerCommand::Draw {}]);
            for command in all {
                let number = self.client.send(command);
                self.known.sent.insert(number);
            }
            return json!({"ok": true});
        }
        if wish["do"] == "sheathe" {
            self.sheathe();
            return json!({"ok": true});
        }
        let sent = commands(self.client, wish).and_then(|mut all| {
            // Whoever chooses something on a page has done with the sword: it goes away by itself. With it
            // drawn, every page said that something else was going on.
            let drawn = self.client.can(&PlayerCommand::Sheathe {}).is_ok();
            if drawn && all.iter().any(|c| matches!(self.client.can(c), Err(Refusal::Busy {}))) {
                all.insert(0, PlayerCommand::Sheathe {});
                return Ok(all.into_iter().map(|c| self.client.send(c)).collect::<Vec<_>>());
            }
            // Said at once when it is clear already.
            all.iter().try_for_each(|c| self.client.can(c).map(drop)).map_err(|why| word(&why))?;
            Ok(all.into_iter().map(|c| self.client.send(c)).collect::<Vec<_>>())
        });
        match sent {
            Ok(numbers) => {
                self.known.sent.extend(numbers);
                json!({"ok": true})
            }
            Err(why) => json!({"refused": why}),
        }
    }
}

/// The machine from which a team sets off on an expedition.
const GATE: &str = "expedition_gate";

/// Who of the team wants to go. The core knows no names of others.
fn gate(client: &Client) -> Value {
    let me = client.player();
    let party = client.party();
    let ready = party.is_some_and(|p| me.is_some_and(|me| p.ready.contains(&me)));
    let others = party.map_or(0, |p| p.ready.iter().filter(|r| Some(**r) != me).count());
    let why = if !client.has_round_land() { "no_land" } else { party.and_then(|p| p.why.as_ref()).map_or("", word) };
    let (destinations, selected) = client.destinations();
    json!({"open": client.round_open(), "destinations": destinations, "selected": selected, "ready": ready, "others_ready": others, "why": why,
        "kinds": client.content().expedition_loot().map(|l| l.kinds().to_vec()), "wants": client.wants()})
}

/// The screens know more than the game carries out. The speed lever ends where the machine does,
/// only parts that work are offered, and a slot with none is left out.
fn fit_to_this_world(machine: &mut Value, client: &Client, entity: Option<EntityId>) {
    let content = client.content();
    // A weight tower or a mill pond says how full it is.
    let stores = content.find_machine(machine["machine"].as_str().unwrap_or_default());
    if stores.and_then(|m| content.machine(m)).is_some_and(|m| m.kind == MachineKind::PowerStorage) {
        let full = entity.and_then(|e| client.machine(e)).and_then(|m| m.progress);
        machine["stored_pct"] = json!(f64::from(full.unwrap_or(0)) / 10.0);
    }
    let fastest = entity.and_then(|e| client.machine(e)).and_then(|m| m.fastest);
    if let (Some(most), Some(speeds)) = (fastest, machine["speeds"].as_array_mut()) {
        speeds.retain(|s| s["speed"].as_f64().is_some_and(|speed| speed <= f64::from(most)));
    }
    if let Some(view) = entity.and_then(|e| client.machine(e)) {
        machine["warm_pct"] = json!(view.warm_pct);
        machine["hungry"] = json!(view.hungry.and_then(|i| content.item(i)).map(|i| &i.id));
        machine["field"] = field(content, &view);
    }
    let known = |c: &Value| c["part"].as_str().is_some_and(|p| part(content, p).is_some());
    let Some(slots) = machine["slots"].as_array_mut() else { return };
    for slot in slots.iter_mut() {
        if let Some(choices) = slot["choices"].as_array_mut() {
            choices.retain(known);
        }
    }
    slots.retain(|s| s["choices"].as_array().is_some_and(|c| !c.is_empty()));
    slots.extend(entity.into_iter().flat_map(|e| boost_slots(client, e)));
}

/// The ground of a bed, its neighbours, what its crop does to the ground and which crop would like it best.
/// Null for all else.
fn field(content: &Content, view: &MachineView) -> Value {
    let Some(bed) = &view.bed else { return Value::Null };
    let strength = |at: Option<u8>| at.map(|i| STRENGTHS[usize::from(i)]);
    let crop = view.recipe.and_then(|r| content.item(content.recipe(r)?.outputs.first()?.0));
    let richest = (0..STRENGTHS.len()).max_by_key(|i| (bed.soil[*i], std::cmp::Reverse(*i))).unwrap_or(0);
    let draws = |id: &str| content.balance.get(&format!("soil_{id}_{}", STRENGTHS[richest])).is_some_and(|n| *n < 0);
    json!({
        "soil": bed.soil.map(|s| f64::from(s) / 10.0),
        "pace_pct": bed.pace,
        "draws": strength(bed.draws),
        "gives": strength(bed.gives),
        "crop": crop.filter(|_| bed.draws.is_some()).map(|i| &i.id),
        "best": content.items.iter().find(|i| draws(&i.id)).map(|i| &i.id),
        "bounty": bed.line.bounty, "hardy": bed.line.hardy,
        "beds": bed.beds, "pens": bed.pens,
    })
}

/// The season of now, with what it does to fields, water and wind. Null without seasons.
fn season(client: &Client) -> Value {
    let content = client.content();
    let tick = client.moment().0;
    let Some(left) = content.season_left(tick) else { return Value::Null };
    let now = content.season(tick);
    let pct = |of| content.season_pct(now, of);
    // 20 factory ticks a second.
    json!({"season": now.id(), "next": now.next().id(), "left_min": left.div_ceil(20 * 60),
        "field": pct(Yield::Field), "water": pct(Yield::Water), "wind": pct(Yield::Wind)})
}

/// Whether the season changes how this machine works, and how much.
fn season_of(client: &Client, entity: EntityId) -> Option<Value> {
    let content = client.content();
    let Shape::Block { kind: BuildKind::Machine { id }, .. } = client.building().get(entity)?.shape else {
        return None;
    };
    let machine = content.machine(id)?;
    let grows = |r: &ff_content::ResourceId| content.resource(*r).is_some_and(|r| content.grows(r.item));
    let of = match machine.source {
        Some(Source::Water) => Yield::Water,
        Some(Source::Wind) => Yield::Wind,
        _ if machine.extracts.iter().any(grows) => Yield::Field,
        _ => return None,
    };
    let now = content.season(client.moment().0);
    let pct = content.season_pct(now, of);
    (pct != 100).then(|| json!({"season": now.id(), "pct": pct}))
}

/// The slots for parts that let the speed lever go higher. The screens' own data has none.
fn boost_slots(client: &Client, entity: EntityId) -> Vec<Value> {
    let content = client.content();
    let of = |e| match client.building().get(e)?.shape {
        Shape::Block { kind: BuildKind::Machine { id }, .. } => Some((id, client.machine(e)?)),
        _ => None,
    };
    let Some((machine, view)) = of(entity) else { return vec![] };
    let fits =
        content.parts.iter().filter(|p| usize::from(p.slot) == PART_SLOTS && p.fits.iter().any(|f| f.0 == machine));
    let carried = client.bag();
    let choices: Vec<Value> = fits
        .filter_map(|p| {
            let item = &content.item(p.item)?.id;
            let have = carried.get(&p.item).copied().unwrap_or(0);
            let effects = json!({"top_speed_pct": content.balance.get("speed_pct_per_part")});
            Some(json!({"part": item, "have": have, "known": true, "effects": effects}))
        })
        .collect();
    if choices.is_empty() {
        return vec![];
    }
    let inside = |n: usize| view.parts.get(n).copied().flatten().and_then(|i| content.item(i)).map_or("", |i| &i.id);
    (0..BOOST_SLOTS)
        .map(|n| json!({"slot": SLOTS[PART_SLOTS + n], "open": true, "from_tier": 0, "part": inside(PART_SLOTS + n), "choices": choices}))
        .collect()
}

/// The slots by the number the game gives them.
const SLOTS: [&str; PART_SLOTS + BOOST_SLOTS] = ["tool", "drive", "mount", "boost1", "boost2", "boost3"];

/// What a player calls the first slot of an engine.
const WORKS: &str = "works";

fn part<'a>(content: &'a Content, id: &str) -> Option<&'a SlotPart> {
    content.part(content.find_item(id)?)
}

/// What a friend needs to come into the own team, as one line, and for whoever holds the world who may
/// come in and who was here. The line is empty without a server and when friends may not come in.
/// The line for friends, when there is one to give.
pub(crate) fn invite_line(client: &Client) -> Option<String> {
    invite(client)["line"].as_str().filter(|line| !line.is_empty()).map(str::to_owned)
}

fn invite(client: &Client) -> Value {
    let host = client.kept::<Host>();
    let mut about = host.map_or_else(|| json!({}), Host::about);
    let shut = host.is_some_and(|h| !h.open().friends) || client.address().is_empty();
    let code = client.join_code().unwrap_or_default().to_owned();
    let line = Invitation { address: client.address(), code }.to_string();
    let line_of = |code: &str| json!(Invitation { address: client.address(), code: code.to_owned() }.to_string());
    // Whoever was sent out comes back with the code of their own team. In a private home only an invitation lets them.
    for one in about["people"].as_array_mut().into_iter().flatten() {
        let code = one["code"].take();
        if let Some(code) = code.as_str().filter(|_| !shut) {
            one["line"] = line_of(code);
        }
    }
    // One line for one person each.
    for one in about["invited"].as_array_mut().into_iter().flatten() {
        let code = one["code"].take();
        if let Some(code) = code.as_str().filter(|_| !shut) {
            one["line"] = line_of(code);
        }
    }
    about["private"] = json!(client.is_private());
    // The code of the team opens no private home.
    about["line"] = json!(if shut || client.is_private() { "" } else { &line });
    about["online"] = json!(client.join_code().is_some());
    about["mine"] = json!(host.is_some());
    about
}

/// What the owner of the world wishes. `None`: it is not one of these.
fn as_host(client: &Client, wish: &Value) -> Option<Result<(), &'static str>> {
    let what = wish["do"]
        .as_str()
        .filter(|what| matches!(*what, "let_friends_in" | "send_out" | "invite" | "revoke" | "set_rights"))?;
    let Some(host) = client.kept::<Host>() else { return Some(Err("not_possible_here")) };
    if what != "let_friends_in" {
        let Some(name) = wish["name"].as_str().map(str::to_owned) else { return Some(Err("no_such_thing")) };
        if what != "send_out" && !client.is_private() {
            return Some(Err("not_possible_here"));
        }
        // What isn't said is allowed to a member.
        let may = |key: &str| wish[key].as_bool().unwrap_or(true);
        let rights = Rights::new(may("store"), may("dismantle"), may("trade"));
        // Long enough to pass on, short enough not to lie around.
        let hours = wish["hours"].as_u64().map_or(72, |h| h.min(24 * 30) as u32);
        host.owner.wish(match what {
            "invite" => ff_server::Wish::Invite { name, rights, hours },
            "revoke" => ff_server::Wish::Revoke(name),
            "set_rights" => ff_server::Wish::SetRights { name, rights },
            _ => ff_server::Wish::SendOut(name),
        });
        return Some(Ok(()));
    }
    let now = host.open();
    let yes = |key: &str, now| wish[key].as_bool().unwrap_or(now);
    host.let_in(Open { friends: yes("friends", now.friends), far: yes("far", now.far) });
    Some(Ok(()))
}

/// What was written into the chat. `/mute NAME` and `/unmute NAME` stay on this computer;
/// everything else goes to the server, which also takes `/report NAME`.
fn say(client: &mut Client, text: &str) -> bool {
    let (word, name) = text.trim().split_once(' ').unwrap_or((text.trim(), ""));
    let (word, name) = (word.to_lowercase(), name.trim());
    match word.as_str() {
        // A command without a name is nothing to show the team either.
        "/mute" | "/unmute" | "/report" if name.is_empty() => true,
        "/mute" | "/unmute" => {
            client.mute(name, word == "/mute");
            client.note(&word, name);
            true
        }
        "/report" => client.say(&format!("/report {name}")),
        _ => client.say(text),
    }
}

/// The lines of chat of the team, and who spoke lately. Their words are data from other computers.
fn talk(client: &Client) -> Value {
    let line = |l: &Said| {
        let (name, text) = (clean(&l.name, LONGEST_NAME), clean(&l.text, LONGEST_TEXT));
        json!({"name": name, "text": text, "age": l.age_us / 1_000_000})
    };
    // `name` as it came, so that muting it finds them again.
    let speaker = |s: &Speaker| {
        let shown = clean(&s.name, LONGEST_NAME);
        json!({"name": s.name, "shown": shown, "mate": s.mate, "muted": client.is_muted(&s.name)})
    };
    let speakers = client.speakers().iter().filter(|s| !s.name.is_empty()).map(speaker).collect::<Vec<_>>();
    let lines = client.said().iter().filter(|l| !client.is_muted(&l.name)).map(line);
    json!({"lines": lines.collect::<Vec<_>>(), "speakers": speakers})
}

/// Who speaks right now, the player first.
fn speaks(client: &Client) -> Value {
    let own = match () {
        () if client.is_microphone_deaf() => json!("deaf"),
        () if client.speaks() => json!("yes"),
        () => Value::Null,
    };
    let mut who: Vec<_> = client.speakers().iter().filter(|s| s.speaks() && !s.name.is_empty()).collect();
    // In the order of their names, or they would change places all the time.
    who.sort_by_key(|s| (!s.mate, &s.name));
    let who = who.iter().map(|s| json!({"name": clean(&s.name, LONGEST_NAME), "mate": s.mate}));
    json!({"own": own, "who": who.collect::<Vec<_>>()})
}

/// The eye and the look in metres, and what of the team shows in the world: marks and
/// places pointed at.
fn sights(client: &Client) -> Value {
    let Some((eye, way)) = client.looking() else { return Value::Null };
    let mut items: Vec<Value> = vec![];
    for m in &client.team_map().marks {
        let Some(kind) = map::MARKS.get(usize::from(m.kind)) else { continue };
        let high = client.land().land().height(m.x, m.z).saturating_add(MARK_ABOVE_MM);
        items.push(json!({"kind": kind, "at": [metres(m.x), metres(high), metres(m.z)]}));
    }
    for p in client.points() {
        let at = [metres(p.pos.x), metres(p.pos.y), metres(p.pos.z)];
        items.push(json!({"kind": "point", "name": clean(&p.name, LONGEST_NAME), "at": at}));
    }
    items.extend(way_out(client));
    items.extend(raid::signs(client));
    items.extend(rare_signs(client));
    let heard: Vec<Value> = client.noises().iter().map(|n| json!({"way": n.way, "strength": n.strength})).collect();
    json!({"eye": eye.map(|v| v / 1000.0), "way": way, "items": items, "noises": heard})
}

/// The safe pocket of an expedition, the way a bag is told.
fn pocket(client: &Client) -> Value {
    let content = client.content();
    let mut stacks = vec![];
    for &(item, amount) in client.round().map_or(&[][..], |r| &r.pocket) {
        let Some(i) = content.item(item) else { continue };
        let most = i.stack.max(1);
        let mut left = amount;
        while left > 0 && stacks.len() < MOST_POCKETS {
            stacks.push(json!({"item": i.id, "amount": left.min(most), "stack": most}));
            left = left.saturating_sub(most);
        }
    }
    json!({"slots": content.balance.get("expedition_pocket_slots"), "stacks": stacks})
}

const MOST_POCKETS: usize = 64;

/// On an expedition the nearest way out. Whoever is below the ground is shown the way up first: the halls lie beside
/// the map, so there the stairs are nearer than any exit.
fn way_out(client: &Client) -> Option<Value> {
    client.round()?;
    let land = client.land();
    let me = client.me().pos;
    let ways = land.places().iter().filter_map(|p| {
        let kind = match p.kind.as_str() {
            "exit" | "deep_exit" => "exit",
            "stairs_down" => "up",
            _ => return None,
        };
        Some((kind, land.land().on_ground(p.x, p.z)))
    });
    let (kind, at) = ways.min_by_key(|(_, at)| at.distance(me))?;
    Some(json!({"kind": kind, "at": [metres(at.x), metres(at.y.saturating_add(MARK_ABOVE_MM)), metres(at.z)]}))
}

/// A mark of the map floats so high over the land.
const MARK_ABOVE_MM: i32 = 2000;
/// The sign of a rare find or a great event stands over its smoke and tents.
const RARE_ABOVE_MM: i32 = 8000;
/// Of what a server says, in letters.
const LONGEST_TEXT: usize = 300;
/// Of the name of somebody else on the map.
const LONGEST_NAME: usize = 24;

/// The name of somebody else, as another computer told it.
pub(crate) fn name_of(name: &str) -> String {
    clean(name, LONGEST_NAME)
}

/// How the line to the world is doing.
pub(crate) fn link(client: &Client) -> Value {
    let (state, text) = match client.state() {
        State::Connecting => ("connecting", ""),
        State::Playing if client.is_silent() => ("connecting", ""),
        State::Playing => ("playing", ""),
        State::Ended(why) => ("ended", why.as_str()),
    };
    let why = client.end().map_or("", why);
    let wait = client.next_try_s().unwrap_or(0.0);
    let mut link = json!({"state": state, "before": client.came_in(), "why": why, "text": clean(text, LONGEST_TEXT), "wait_s": wait});
    // Only while coming in: a world that is silent for a moment has no steps.
    if *client.state() == State::Connecting {
        link["step"] = json!(client.coming_in() + 1);
    }
    link
}

/// By the words of `link.why.*` in the menus. "": the server's own words say more.
fn why(end: End) -> &'static str {
    match end {
        End::Other {} | End::NoSuchTeam {} => "",
        End::Closed {} => "closed",
        End::SentAway {} => "sent_away",
        End::Elsewhere {} => "elsewhere",
        End::WorldFull {} => "world_full",
        End::NotYou {} => "not_you",
        End::BadName {} => "bad_name",
        End::NeedsCode {} => "needs_code",
        End::WrongCode {} => "code",
        End::TeamFull {} => "team_full",
        End::Version {} => "version",
        End::Map {} => "map",
        End::Stranger {} => "stranger",
        // the client core crosses over by itself
        End::Crossing {} => "",
    }
}

pub(crate) fn metres(mm: i32) -> f64 {
    f64::from(mm) / 1000.0
}

/// The screens with the content of this library.
pub(crate) fn screens(language: &str) -> Result<Screens, String> {
    let data = ff_client_core::FILES.iter().map(|(name, bytes)| (format!("data/{name}"), bytes.to_vec()));
    let extra = EXTRA.iter().map(|(name, bytes)| (format!("extra/{name}"), bytes.to_vec()));
    let files: Files = data.chain(extra).collect();
    Ok(Screens::new(Catalogue::from_files(&files, language)?, Game::default()))
}

/// The kinds of ore around each site, without what lies in the mines: they are under it and not on the map.
fn dug_at(client: &Client) -> BTreeMap<SiteId, BTreeSet<ItemId>> {
    let (content, land) = (client.content(), client.land());
    let mut sites: BTreeMap<SiteId, BTreeSet<ItemId>> = BTreeMap::new();
    for (_, d) in land.deposits().filter(|(_, d)| ff_api::Ground::storey(&**land, d.pos) == 0) {
        if let Some(resource) = content.resource(d.resource) {
            sites.entry(d.site).or_default().insert(resource.item);
        }
    }
    sites
}

/// The first site of each region is its home: there its name stands. And what is dug in this region and not in every
/// other.
fn countries(client: &Client) -> Vec<(String, u8, ff_terrain::Site, BTreeSet<ItemId>)> {
    let (content, land) = (client.content(), client.land());
    let dug = dug_at(client);
    let basic = |item: &ItemId| content.resources.iter().any(|r| r.item == *item && r.basic);
    let countries = land.regions().iter().zip(1u8..).filter_map(|(id, number)| {
        let home = (0..land.sites()).filter_map(|i| land.site(SiteId(i))).find(|s| s.region == number)?;
        let here = dug.iter().filter(|(site, _)| land.site(**site).is_some_and(|s| s.region == number));
        let own = here.flat_map(|(_, items)| items).copied().filter(|i| !basic(i)).collect();
        Some((id.clone(), number, home.clone(), own))
    });
    countries.collect()
}

/// What never moves on the map.
fn land(client: &Client) -> map::Land {
    let (content, land) = (client.content(), client.land());
    let known = land.places().iter().filter(|p| map::KNOWN_PLACES.contains(&p.kind.as_str()));
    let places = known.map(|p| map::Place { kind: p.kind.clone(), x: metres(p.x), z: metres(p.z) });
    let regions = countries(client).into_iter().map(|(id, _, home, own)| {
        let own = own.iter().filter_map(|i| Some(content.item(*i)?.id.clone())).collect();
        map::Region { id, x: metres(home.x), z: metres(home.z), own }
    });
    let side = metres(-2 * land.land().corner_mm());
    map::Land { side, places: places.collect(), regions: regions.collect() }
}

/// What the own team knows of the ground.
fn ground(client: &Client) -> map::Underground {
    let (content, land) = (client.content(), client.land());
    let id = |item: ItemId| content.item(item).map(|i| i.id.clone());
    let known = client.known_ground();
    let above = land.deposits().filter(|(_, d)| ff_api::Ground::storey(&**land, d.pos) == 0);
    // Where there is nothing to find everything is on the map.
    let rich = |vein| known.map_or(Some(true), |k| k.veins.get(&vein).copied());
    let mut found: BTreeSet<(SiteId, ItemId)> = BTreeSet::new();
    let mut ore = vec![];
    for (vein, d) in above {
        let (Some(rich), Some(resource)) = (rich(vein), content.resource(d.resource)) else { continue };
        found.insert((d.site, resource.item));
        let purity = if rich { d.purity_pct.into() } else { 0 };
        ore.extend(id(resource.item).map(|item| map::Ore {
            item,
            purity,
            deep: false,
            x: metres(d.pos.x),
            z: metres(d.pos.z),
        }));
    }
    let Some(known) = known else { return map::Underground { ore, ..<_>::default() } };
    for d in &known.lodes {
        let item = content.resource(d.resource).and_then(|r| id(r.item));
        let (x, z) = (metres(d.pos.x), metres(d.pos.z));
        ore.extend(item.map(|item| map::Ore { item, purity: d.purity_pct.into(), deep: true, x, z }));
    }
    // At home and where the team has been people say what is dug at each site; of the rest one knows what every
    // country is famous for.
    let home = client.land().start(client.team());
    let own = land.site(land.site_at(home.x, home.z)).map(|s| s.region);
    let mut said = vec![];
    for (site, items) in dug_at(client) {
        let Some(at) = land.site(site) else { continue };
        if Some(at.region) != own && !found.iter().any(|(s, _)| *s == site) {
            continue;
        }
        let not_yet = items.into_iter().filter(|i| !found.contains(&(site, *i)));
        said.extend(not_yet.filter_map(id).map(|item| map::Said { item, x: metres(at.x), z: metres(at.z) }));
    }
    for (_, number, at, famous) in countries(client) {
        let in_it = |s: &SiteId| land.site(*s).is_some_and(|s| s.region == number);
        let told = famous.into_iter().filter(|i| Some(number) != own && !found.iter().any(|(s, f)| f == i && in_it(s)));
        said.extend(told.filter_map(id).map(|item| map::Said { item, x: metres(at.x), z: metres(at.z) }));
    }
    let heard = known.heard.iter().map(|h| {
        let r = h.reading;
        map::Heard {
            item: r.ore.and_then(id).unwrap_or_default(),
            x: metres(r.x),
            z: metres(r.z),
            near: f64::from(r.near_mm) / 1000.0,
            far: f64::from(r.far_mm) / 1000.0,
            quarter: r.quarter,
            deep: r.deep,
            voice: h.voice,
        }
    });
    let rod = client.dowses().then(|| {
        let own = client.own_rod();
        let best = client.rod_for(own.seeks);
        let mut hears: Vec<ItemId> = content.resources.iter().map(|r| r.item).collect();
        hears.retain(|i| client.rod_for(Some(*i)).is_some_and(|r| r.reach(*i, content.rod_for(*i)).is_some()));
        let (tick, part) = client.moment();
        let left = |until: u64| (until as f64 - tick as f64 - f64::from(part)) / ff_base::TICKS_PER_SECOND as f64;
        map::Rod {
            item: best.and_then(|r| id(r.item)).unwrap_or_default(),
            seeks: own.seeks.and_then(id).unwrap_or_default(),
            hears: hears.into_iter().filter_map(id).collect(),
            listens: own.until.map(|until| left(until).max(0.0)),
        }
    });
    map::Underground { ore, said, heard: heard.collect(), rod }
}

/// Metres within which an old machine is noticed.
const NOTICED_M: f64 = 200.0;

fn old_machine(client: &Client) -> Option<map::OldMachine> {
    let me = client.me().feet;
    let (x, z) = (me[0] / 1000.0, me[2] / 1000.0);
    let unsearched = client.land().old_machines().filter(|p| !client.searched().contains(&(p.x, p.z)));
    let apart = |p: &&ff_terrain::Place| (metres(p.x) - x).hypot(metres(p.z) - z);
    let nearest = unsearched.min_by(|a, b| apart(a).total_cmp(&apart(b)))?;
    let studied = client.searching().filter(|(at, _)| *at == (nearest.x, nearest.z));
    (studied.is_some() || apart(&nearest) <= NOTICED_M).then(|| map::OldMachine {
        kind: nearest.kind.clone(),
        dx: metres(nearest.x) - x,
        dz: metres(nearest.z) - z,
        there: studied.is_some(),
        percent: studied.map_or(0.0, |s| s.1.into()),
    })
}

fn somebody(feet: [f64; 3], turn: u16) -> map::Somebody {
    let (x, z) = (feet[0] / 1000.0, feet[2] / 1000.0);
    map::Somebody { name: String::new(), x, z, turn: f64::from(turn) / 65536.0 }
}

fn around_me(client: &Client) -> map::Somebody {
    let me = client.me();
    somebody(me.feet, me.turn)
}

fn finds(client: &Client) -> Vec<map::Find> {
    let (tick, part) = client.moment();
    let per_second = (ff_base::STEPS_PER_SECOND / ff_base::STEPS_PER_TICK) as f64;
    let until = |at: u64| ((at.saturating_sub(tick) as f64 - f64::from(part)) / per_second).max(0.0);
    let own = client.team();
    let whose = |team| match team {
        None => String::new(),
        Some(t) if t == own => "us".into(),
        Some(_) => "them".into(),
    };
    // Two teams at it hold each other up. Whoever stands there sees the others there.
    let near_mm = client.content().balance.get("find_radius_m").map_or(0.0, |m| *m as f64 * 1000.0);
    let there =
        |feet: [f64; 3], at: ff_base::Pos| (feet[0] - f64::from(at.x)).hypot(feet[2] - f64::from(at.z)) <= near_mm;
    let fought = |at: ff_base::Pos| {
        there(client.me().feet, at) && client.others().iter().any(|o| o.team != own && there(o.feet, at))
    };
    let known = |f: &ff_client_core::FindSeen| {
        Some(map::Find {
            id: client.content().finds.get(usize::from(f.kind))?.id.clone(),
            x: metres(f.pos.x),
            z: metres(f.pos.z),
            falls_s: until(f.lands),
            gone_s: if f.opened.is_some() { 0.0 } else { until(f.ends) },
            percent: f.percent.into(),
            holder: whose(f.holder),
            opened: whose(f.opened),
            contested: f.opened.is_none() && tick >= f.lands && fought(f.pos),
            left: f.left,
        })
    };
    client.finds().iter().filter_map(known).collect()
}

pub(crate) fn calls(client: &Client) -> Vec<map::Call> {
    let (tick, part) = client.moment();
    let per_second = (ff_base::STEPS_PER_SECOND / ff_base::STEPS_PER_TICK) as f64;
    let until = |at: u64| ((at.saturating_sub(tick) as f64 - f64::from(part)) / per_second).max(0.0);
    let content = client.content();
    let takes = client.call_takes();
    let known = |c: &ff_client_core::CallSeen| {
        let kind = content.calls.get(usize::from(c.kind))?;
        let takes = takes.filter(|t| t.0 == kind.wants && !c.answered);
        Some(map::Call {
            id: kind.id.clone(),
            x: metres(c.pos.x),
            z: metres(c.pos.z),
            begins_s: until(c.begins),
            ends_s: until(c.ends),
            wants: content.item(kind.wants)?.id.clone(),
            amount: kind.amount,
            given: c.given,
            answered: c.answered,
            left: c.left,
            fresh: c.fresh,
            no_raids: kind.pauses_raids,
            gives: takes.map_or(0, |t| t.1),
            keeps: takes.map_or(0, |t| t.2),
        })
    };
    client.calls().iter().filter_map(known).collect()
}

/// The great event that keeps everybody from raiding, while it is foretold or on.
pub(crate) fn no_raids(client: &Client) -> Option<String> {
    calls(client).into_iter().find(|c| c.no_raids && c.ends_s > 0.0).map(|c| c.id)
}

/// Signs in the world for the rare finds and great events that still have something for the team.
fn rare_signs(client: &Client) -> Vec<Value> {
    let sign = |kind: &str, id: &str, x: f64, z: f64| {
        let land = client.land().land();
        let high = land.height((x * 1000.0) as i32, (z * 1000.0) as i32).saturating_add(RARE_ABOVE_MM);
        json!({"kind": kind, "id": id, "at": [x, metres(high), z]})
    };
    let finds = finds(client).into_iter().filter(|f| f.opened.is_empty() || (f.opened == "us" && f.left > 0));
    let calls = calls(client).into_iter().filter(|c| c.left > 0 || (c.ends_s > 0.0 && !c.answered));
    let finds = finds.map(|f| sign("find", &f.id, f.x, f.z));
    finds.chain(calls.map(|c| sign("call", &c.id, c.x, c.z))).collect()
}

/// The player, the rest of the team, what the team built, marked and found. Strangers must
/// never be seen here, and the server tells nothing about them.
fn around(client: &Client) -> map::Around {
    let me = client.me();
    let somebody = |name: &str, x: f64, z: f64, turn: u16| map::Somebody {
        name: clean(name, LONGEST_NAME),
        x: x / 1000.0,
        z: z / 1000.0,
        turn: f64::from(turn) / 65536.0,
    };
    // Whoever is in sight stands where they are seen, which is newer.
    let seen = |player| client.others().iter().find(|o| o.player == player && o.team == client.team());
    let team = client.mates().iter().map(|m| match seen(m.player) {
        Some(o) => somebody(&m.name, o.feet[0], o.feet[2], o.turn),
        None => somebody(&m.name, m.x.into(), m.z.into(), m.turn),
    });
    let known = client.team_map();
    // The server tells of everything, every few seconds. What is in sight shows at once.
    let mut built: BTreeSet<(i16, i16)> = known.built.iter().copied().collect();
    built.extend(client.building().marks(client.team()));
    let middle = |n: i16| f64::from(i32::from(n) * BUILT_SQUARE_M + BUILT_SQUARE_M / 2);
    let mark = |m: &MarkSeen| {
        let kind = map::MARKS.get(usize::from(m.kind))?.to_string();
        Some(map::Mark { id: m.id.0, kind, x: metres(m.x), z: metres(m.z) })
    };
    let places = client.land().places();
    let found = places.iter().filter(|p| known.found.contains(&(p.x, p.z)));
    let carts = client.carts().iter().filter(|c| c.team == client.team()).map(|c| on_the_way(client, c));
    // And what waits somewhere for a rider. Whoever rides is on the map themselves.
    let waiting = client.vehicles().iter().filter(|v| v.team == client.team() && v.rider.is_none()).filter_map(|v| {
        Some(map::Vehicle {
            kind: client.content().transport(v.kind)?.id.clone(),
            x: metres(v.pos.x),
            z: metres(v.pos.z),
            why: "stands".into(),
            load: String::new(),
            way: vec![],
        })
    });
    let at_home = client.land().great_clock().is_some();
    let shares = client.progress().great_shares.iter().filter(|s| at_home && s.built > 0);
    let clocks = shares.map(|s| {
        let home = client.land().start(s.team);
        map::TeamClock { x: metres(home.x), z: metres(home.z), built: s.built, own: s.team == client.team() }
    });
    map::Around {
        clocks: clocks.collect(),
        me: somebody("", me.feet[0], me.feet[2], me.turn),
        team: team.collect(),
        points: client.points().iter().map(|p| somebody(&p.name, p.pos.x.into(), p.pos.z.into(), 0)).collect(),
        built: built.into_iter().map(|(x, z)| [middle(x), middle(z)]).collect(),
        marks: known.marks.iter().filter_map(mark).collect(),
        vehicles: carts.chain(waiting).collect(),
        found: found.map(|p| map::Place { kind: p.kind.clone(), x: metres(p.x), z: metres(p.z) }).collect(),
    }
}

/// The own player and the others of the team, wherever they are. Only of those in sight it is known what they wear.
fn team_here(client: &Client) -> Vec<ff_screens::Mate> {
    let (content, news, me) = (client.content(), client.progress(), client.me());
    let one = |player: Option<PlayerId>, name: &str, at: [f64; 2], does: Option<&ff_protocol::BodyNews>| {
        let guild = news.guilds.iter().find(|(p, _)| Some(*p) == player);
        let folk = news.folk.iter().find(|f| Some(f.player) == player);
        let make = |part: usize| {
            let id = does.and_then(|d| d.worn.0[part]).and_then(|item| content.item(item)).map_or("", |i| &i.id);
            let kinds = ["padded_", "riveted_", "plate_"];
            kinds.iter().position(|kind| id.starts_with(kind)).map_or(0, |n| n as u8 + 1)
        };
        ff_screens::Mate {
            name: clean(name, LONGEST_NAME),
            me: player == client.player(),
            guild: guild.and_then(|(_, c)| c.main).map_or_else(String::new, |g| g.id().to_owned()),
            side_guild: guild.and_then(|(_, c)| c.side).map_or_else(String::new, |g| g.id().to_owned()),
            trades: folk.into_iter().flat_map(|f| &f.trades).map(|t| t.id().to_owned()).collect(),
            to: [(at[0] - me.feet[0]) / 1000.0, (at[1] - me.feet[2]) / 1000.0],
            seen: does.is_some(),
            look: does.map_or([0; 9], |d| d.look.choices()),
            worn: [make(0), make(1), make(3)],
        }
    };
    let mut team = vec![one(client.player(), "", [me.feet[0], me.feet[2]], Some(&me.does))];
    team.extend(client.mates().iter().filter(|m| Some(m.player) != client.player()).map(|m| {
        let seen = client.others().iter().find(|o| o.player == m.player && o.team == client.team());
        match seen {
            Some(o) => one(Some(m.player), &m.name, [o.feet[0], o.feet[2]], Some(&o.does)),
            None => one(Some(m.player), &m.name, [m.x.into(), m.z.into()], None),
        }
    }));
    team
}

fn on_the_way(client: &Client, cart: &ff_client_core::Cart) -> map::Vehicle {
    let seen = vehicle(client, cart);
    let name = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    map::Vehicle {
        kind: name(&seen["kind"]),
        x: cart.feet[0] / 1000.0,
        z: cart.feet[2] / 1000.0,
        why: name(&seen["why"]),
        // The most of anything, to have one picture for it.
        load: seen["load"]
            .as_array()
            .and_then(|l| l.iter().max_by_key(|s| s["amount"].as_u64()))
            .map(|s| name(&s["item"]))
            .unwrap_or_default(),
        way: client.cart_way(cart.entity).iter().map(|(_, p)| [metres(p.x), metres(p.z)]).collect(),
    }
}

/// How near a guild clock the hands reach it, in millimetres. The server has the last word.
const CLOCK_REACH_MM: f64 = 20_000.0;

/// Every guild clock of the world with what the server told the team about it.
fn clocks(client: &Client) -> Vec<ff_screens::ClockState> {
    let content = client.content();
    let me = client.me().feet;
    let one = |(n, clock): (usize, &ff_content::Clock)| {
        let news = client.progress().clocks.iter().find(|c| usize::from(c.clock.0) == n);
        let away = (f64::from(clock.x) - me[0]).hypot(f64::from(clock.z) - me[2]);
        let stack =
            |&(item, amount): &(ItemId, u32)| Some(ff_screens::Stack { item: content.item(item)?.id.clone(), amount });
        let begun = news.filter(|c| c.mended && !c.missing.is_empty());
        let other = begun.map_or_else(|| content.new_bonus_price(&clock.goods), |c| c.missing.clone());
        ff_screens::ClockState {
            id: clock.id.clone(),
            away_m: away / 1000.0,
            here: away <= CLOCK_REACH_MM,
            mended: news.is_some_and(|c| c.mended),
            bonus: news.map_or(0, |c| c.bonus),
            other_bonus: other.iter().filter_map(stack).collect(),
            strength_pct: clock.strength_pct.into(),
            reach_m: f64::from(clock.reach_mm) / 1000.0,
            // Of a clock that runs, the server tells what another bonus still needs.
            missing: news.map(|c| c.missing.iter().filter(|_| !c.mended).filter_map(stack).collect()),
            drawings: news.map_or_else(Vec::new, |c| {
                c.drawings.iter().filter_map(|u| Some(content.unlock(*u)?.id.clone())).collect()
            }),
        }
    };
    content.clocks.iter().enumerate().map(one).collect()
}

/// What a weapon or armour is like, for the gear screen.
fn like(shown: Option<ff_client_core::Shown>) -> Option<Value> {
    let ff_client_core::Shown { class, tier, facts } = shown?;
    let facts: serde_json::Map<_, _> = facts.into_iter().map(|(name, n)| (name.to_owned(), json!(n))).collect();
    Some(json!({"class": class, "tier": tier, "facts": facts}))
}

/// The parts of the body as the fights count them, by the names of the screens.
const BODY: [&str; ff_protocol::PARTS] = ["head", "chest", "stomach", "left_arm", "right_arm", "left_leg", "right_leg"];
/// The first arm.
const LIMBS_FROM: usize = 3;

/// Wounds by the names of the screens.
const WOUNDS: [(u8, &str); 6] = [
    (wound::BLEEDS, "bleeding"),
    (wound::BLEEDS_HEAVILY, "heavy_bleeding"),
    (wound::BROKEN, "broken"),
    (wound::SPLINTED, "splinted"),
    (wound::LIMPS, "limping"),
    (wound::DIZZY, "dizzy"),
];

/// The wounds that this treatment ends.
fn cures(t: &ff_content::Treatment) -> Vec<&'static str> {
    let all = [
        (t.stops > 0, "bleeding"),
        (t.stops > 1, "heavy_bleeding"),
        (t.sets_bone, "broken"),
        (t.numbs_s > 0, "limping"),
    ];
    all.into_iter().filter(|(does, _)| *does).map(|(_, wound)| wound).collect()
}

/// How the player is, and what treatments can do.
fn body(game: &mut Game, client: &Client) {
    let (content, health) = (client.content(), client.health());
    let name = |item: ItemId| content.item(item).map(|i| i.id.clone()).unwrap_or_default();
    let part = |((id, part), wounds): ((&&str, &u8), &u8)| ff_screens::BodyPart {
        id: (*id).to_owned(),
        health: (*part).into(),
        most: 100.0,
        wounds: WOUNDS.iter().filter(|(bit, _)| wounds & bit > 0).map(|(_, name)| (*name).to_owned()).collect(),
        ..Default::default()
    };
    game.body = BODY.iter().zip(&health.parts).zip(&health.wounds).map(part).collect();
    game.life = Some(health.life.into());
    let (food, water) = client.needs();
    (game.food, game.water) = (Some(food.into()), Some(water.into()));
    // At a mate's wound the player holds still as well.
    let nursing = client.nursing().map(|(_, item, part, left_s)| (item, part, left_s));
    game.treating = client.treating().or(nursing).map(|(item, part, left_s)| ff_screens::Treating {
        item: name(item),
        part: BODY.get(usize::from(part)).map(|p| (*p).to_owned()).unwrap_or_default(),
        left_s,
    });
    let treatment = |t: &ff_content::Treatment| ff_screens::Treatment {
        item: name(t.item),
        heals: t.part_pct.into(),
        life: t.life_pct.into(),
        most_pct: t.most_pct.into(),
        seconds: t.seconds.into(),
        cures: cures(t).into_iter().map(str::to_owned).collect(),
        leaves: if t.sets_bone { ["splinted".to_owned()].into() } else { BTreeSet::new() },
        parts: if t.limbs { BODY[LIMBS_FROM..].iter().map(|p| (*p).to_owned()).collect() } else { BTreeSet::new() },
    };
    game.treatments = content.treatments.iter().map(treatment).collect();
}

/// The raid hour as the server tells it to the team. The core knows no names of others, and of
/// the team only those in sight and those who agreed.
fn raid(client: &Client) -> ff_screens::Raid {
    let (content, news) = (client.content(), &client.progress().raid);
    if news.hour == 0 && !news.raiding && !news.raided {
        return Default::default();
    }
    let seconds = |ticks: u64| ticks as f64 / ff_base::TICKS_PER_SECOND as f64;
    let number = |name: &str| content.balance.get(name).map_or(0.0, |v| *v as f64);
    let now = client.moment().0;
    let starts_s = seconds(news.starts.saturating_sub(now));
    let phase = match () {
        () if news.raiding || news.raided => "running",
        () if news.closed && news.bound => "signed",
        () => "open",
    };
    let me = client.player();
    let mut team: BTreeSet<PlayerId> = news.agreed.iter().copied().collect();
    team.extend(client.others().iter().filter(|o| o.team == client.team()).map(|o| o.player));
    team.extend(me);
    let member = |player: PlayerId| ff_screens::Member {
        me: Some(player) == me,
        online: true,
        active: true,
        agrees: news.agreed.contains(&player),
        ..Default::default()
    };
    let mut members: Vec<_> = team.into_iter().map(member).collect();
    members.sort_by_key(|m| !m.me);
    let stage = content.stage(client.progress().stage).map_or(0, |s| s.order);
    // It takes no new raids for as long as it lasts, and whoever is in one plays it out.
    let paused = calls(client).into_iter().find(|c| phase != "running" && c.no_raids && starts_s < c.ends_s);
    ff_screens::Raid {
        paused: paused.map(|c| c.id).unwrap_or_default(),
        phase: phase.to_owned(),
        starts_s,
        closes_s: if news.closed { 0.0 } else { (starts_s - number("raid_sign_up_closes_seconds")).max(0.0) },
        ends_s: (number("raid_length_seconds") - seconds(now.saturating_sub(news.starts))).max(0.0),
        members,
        agree_need: news.needed.into(),
        abroad: news.away,
        bonus_pct: client.raid_report().map_or(0.0, |r| r.bonus_pct.into()),
        bonus_days: client.raid_report().map_or(0.0, |r| r.bonus_days.into()),
        refused: if f64::from(stage) < number("raid_first_stage") { "stage".to_owned() } else { String::new() },
    }
}

fn raid_report(content: &Content, r: &ff_client_core::RaidReport) -> ff_screens::RaidReport {
    let loot = |list: &[ff_client_core::RaidLoot]| {
        let one = |l: &ff_client_core::RaidLoot| {
            let from = l.from.and_then(|(machine, tier)| Some((content.machine(machine)?.id.clone(), tier)));
            let (machine, tier) = from.unwrap_or_default();
            Some(ff_screens::Loot {
                item: content.item(l.item)?.id.clone(),
                amount: u32::try_from(l.amount).unwrap_or(u32::MAX),
                how: if l.part { "part" } else { "sack" }.to_owned(),
                machine,
                tier: tier.into(),
            })
        };
        list.iter().filter_map(one).collect()
    };
    let names = |of: &Option<Vec<String>>| of.as_ref().map_or_else(String::new, |n| n.join(", "));
    let far = |of: &Option<Vec<String>>| of.as_ref().is_some_and(Vec::is_empty);
    ff_screens::RaidReport {
        raided_by: names(&r.by),
        raided: names(&r.at),
        by_far: far(&r.by),
        at_far: far(&r.at),
        lost: loot(&r.lost),
        won: loot(&r.won),
        dropped: loot(&r.dropped),
        takers: r.takers.iter().map(|t| ff_screens::Taker { name: t.name.clone(), goods: loot(&t.goods) }).collect(),
        walls_broken: r.walls_broken,
        walls_there: r.walls_there,
        bonus_pct: r.bonus_pct.into(),
        bonus_days: r.bonus_days.into(),
    }
}

/// What a wall store of the own team feeds and guards. One that the server hasn't told of yet feeds nothing.
fn wall_store(client: &Client, entity: EntityId) -> Option<ff_screens::WallStore> {
    let content = client.content();
    let built = client.building().get(entity).filter(|b| b.team == client.team())?;
    let Shape::Block { kind: BuildKind::Machine { id }, .. } = built.shape else { return None };
    content.machine(id).filter(|m| m.upkeep_range_mm > 0)?;
    let number = |name: &str| content.balance.get(name).copied().unwrap_or_default();
    let mut store = ff_screens::WallStore {
        entity: entity.0.into(),
        joined: 1,
        pct: 100.0,
        tools_most: number("raid_tools_per_site").try_into().unwrap_or_default(),
        ..Default::default()
    };
    let Some(seen) = client.wall_stores().iter().find(|s| s.store == entity) else { return Some(store) };
    let walls = |(id, count): &(StructureId, u32)| {
        let structure = content.structure(*id)?.id.clone();
        Some(ff_screens::Walls { structure, count: *count, weakest_pct: seen.health_pct.into() })
    };
    let eats = |(item, n): &(ItemId, u64)| {
        Some(ff_screens::Eats { item: content.item(*item)?.id.clone(), per_day: *n as f64 / 100.0 })
    };
    let points = |tier: u8| number(&format!("raid_part_points_tier_{tier}")).try_into().unwrap_or(0);
    let parts = |(tier, count): &(u8, u32)| ff_screens::KeyParts {
        tier: (*tier).into(),
        count: *count,
        points: count.saturating_mul(points(*tier)),
    };
    let tools = |(kind, on): &(BuildKind, bool)| {
        let (text, id) = match *kind {
            BuildKind::Machine { id } => ("machine", content.machine(id)?.id.clone()),
            BuildKind::Structure { id } => ("structure", content.structure(id)?.id.clone()),
            _ => return None,
        };
        Some(ff_screens::Tool { text: text.to_owned(), id, on: *on })
    };
    store.walls = seen.walls.iter().filter_map(walls).collect();
    store.eats = seen.eats.iter().filter_map(eats).collect();
    store.pct = seen.pct as f64;
    store.parts = seen.parts.iter().map(parts).collect();
    store.joined = seen.joined;
    store.tools = seen.tools.iter().filter_map(tools).collect();
    Some(store)
}

/// What the menus call a goal of the team.
pub(crate) fn aim_name(content: &Content, at: Aim) -> Option<String> {
    match at {
        Aim::Unlock { unlock } => Some(content.unlock(unlock)?.id.clone()),
        Aim::Delivery { stage } => Some(format!("{DELIVERY}{}", content.stage(stage)?.id)),
    }
}

/// As the server has them.
const HALL: &str = "market_hall";
const HAND_REACH_MM: u64 = 6000;

/// The Market Hall of the own team that is within reach.
fn market(client: &Client) -> Option<EntityId> {
    let content = client.content();
    let hall = content.find_machine(HALL)?;
    let me = client.me();
    let near = client.building().of_team(client.team(), BuiltKind::Machine(hall)).filter_map(|entity| {
        let far = client.building().distance(content, entity, me.pos)?;
        (far <= HAND_REACH_MM).then_some((far, entity))
    });
    near.min().map(|(_, entity)| entity)
}

/// Who of other teams stands at the same Market Hall, as the server tells it.
/// The public works for the screens: the work's id is its number, as `work_give` takes it back.
fn public_works(client: &Client) -> Value {
    let content = client.content();
    let item = |i: ff_content::ItemId| content.item(i).map_or("", |i| i.id.as_str());
    let one = |w: &ff_protocol::WorkSeen| {
        let goods: Vec<Value> = (w.goods.iter())
            .map(|&(i, need, have, pay)| json!({"item": item(i), "need": need, "have": have, "pay": f64::from(pay) / 100.0}))
            .collect();
        json!({"work": w.work, "stage": w.stage, "stages": w.stages, "goods": goods})
    };
    client.works().iter().map(one).collect()
}

/// So close a thing of the own team must stand to be taken for the exhibition, in millimetres.
const SHOW_WITHIN_MM: f64 = 15_000.0;

/// The machines and structures of the own team round the player that an exhibit could take, the nearest first.
fn near_to_show(client: &Client) -> Value {
    let content = client.content();
    let machines = (0..).map(MachineId).zip(&content.machines).map(|(id, m)| (BuiltKind::Machine(id), &m.id));
    let structures = (0..).map(StructureId).zip(&content.structures).map(|(id, s)| (BuiltKind::Structure(id), &s.id));
    let feet = client.me().feet;
    let mut near = vec![];
    for (kind, id) in machines.chain(structures) {
        for entity in client.building().of_team(client.team(), kind) {
            let Some(Shape::Block { pos, .. }) = client.building().get(entity).map(|b| &b.shape) else { continue };
            let far = (f64::from(pos.x) - feet[0]).hypot(f64::from(pos.z) - feet[2]);
            if far <= SHOW_WITHIN_MM && !client.outlines().contains_key(&entity) {
                near.push((far as u64, entity.0, id));
            }
        }
    }
    near.sort();
    near.truncate(ff_api::Marked::MOST);
    near.into_iter().map(|(_, entity, id)| json!({"entity": entity, "id": id})).collect()
}

/// The exhibits for the screens and the drawing: places are millimetres from the exhibit's low corner.
fn exhibits(client: &Client) -> Value {
    use ff_api::{BuildKind, ShowPiece};
    let content = client.content();
    let machine = |m| content.machine(m).map(|m| m.id.as_str());
    let transport = |t| content.transport(t).map(|t| t.id.as_str());
    let kind = |k: &BuildKind| match *k {
        BuildKind::Machine { id } => machine(id),
        BuildKind::Junction { id } | BuildKind::Vehicle { id } => transport(id),
        BuildKind::Structure { id } => content.structure(id).map(|s| s.id.as_str()),
    };
    let piece = |p: &ShowPiece| match p {
        ShowPiece::Block { kind: k, at, turn } => json!({"kind": kind(k), "at": [at.x, at.y, at.z], "turn": turn}),
        ShowPiece::Line { kind: k, points } => {
            let points: Vec<_> = points.iter().map(|p| [p.x, p.y, p.z]).collect();
            json!({"kind": transport(*k), "points": points})
        }
    };
    let one = |s: &ff_api::ShowSeen| {
        let pieces: Vec<Value> = s.pieces.iter().map(piece).collect();
        json!({"own": s.own, "open": s.open, "crest": s.crest, "detail": s.detail, "pieces": pieces})
    };
    client.exhibits().iter().map(one).collect()
}

fn deals(client: &Client) -> Vec<ff_screens::Deal> {
    let lot = |l: &Option<Vec<(ItemId, u32)>>| {
        let stack = |(item, n): &(ItemId, u32)| {
            Some(ff_screens::Stack { item: client.content().item(*item)?.id.clone(), amount: *n })
        };
        l.as_ref().map(|l| l.iter().filter_map(stack).collect())
    };
    let one = |d: &ff_protocol::DealSeen| ff_screens::Deal {
        with: d.with.0,
        name: clean(&d.name, LONGEST_NAME),
        mine: lot(&d.mine),
        theirs: lot(&d.theirs),
        their_number: d.their_number,
        agreed: d.agreed,
        they_agreed: d.they_agreed,
    };
    client.deals().iter().map(one).collect()
}

fn deal_with(wish: &Value) -> Result<PlayerId, &'static str> {
    wish["with"].as_u64().and_then(|n| u32::try_from(n).ok()).map(PlayerId).ok_or("invalid")
}

fn contract(client: &Client) -> ff_screens::Contract {
    let Some(news) = &client.progress().order else { return Default::default() };
    let seconds = |tick: u64| tick.saturating_sub(client.moment().0) as f64 / ff_base::TICKS_PER_SECOND as f64;
    let id =
        |item: Option<ItemId>| item.and_then(|i| client.content().item(i)).map(|i| i.id.clone()).unwrap_or_default();
    ff_screens::Contract {
        item: id(Some(news.item)),
        need: news.need as f64,
        first: news.first as f64,
        delivered: news.delivered as f64,
        ready: news.ready as f64,
        have: client.bag().get(&news.item).copied().unwrap_or(0).into(),
        accepted: news.accepted,
        rank: news.rank,
        coins: news.coins as f64,
        drawing: news.drawing,
        second: news.second,
        half_s: seconds(news.half_ends),
        accept_s: seconds(news.accept_ends),
        at_market: market(client).is_some(),
        follows: id(news.follows),
        then: id(news.then),
        export: id(news.export.map(|e| e.0)),
        export_amount: news.export.map_or(0, |e| e.1),
        import: id(news.import.map(|e| e.0)),
        import_amount: news.import.map_or(0, |e| e.1),
        imported: news.imported,
        honours: news.honours,
    }
}

/// The own tools that are put together from parts.
fn tools(client: &Client) -> Vec<ff_screens::OwnTool> {
    let (pieces, kit) = client.own_gear();
    let is = |p: &&ff_api::Piece| p.works.tag > 0 && client.content().made(p.item, p.parts).is_some();
    let content = client.content();
    // Mending always takes the most worn one of these goods.
    let worst =
        |p: &ff_api::Piece| pieces.iter().filter(|o| o.item == p.item).min_by_key(|o| o.left).map(|o| o.works.tag);
    let mend = |p: &ff_api::Piece| {
        let cost = client.mend_cost(p.item).filter(|_| worst(p) == Some(p.works.tag)).unwrap_or_default();
        let one =
            |(item, amount): (ItemId, u32)| Some(ff_screens::Stack { item: content.item(item)?.id.clone(), amount });
        cost.into_iter().filter_map(one).collect()
    };
    let own = pieces.iter().filter(is).map(|p| ff_screens::OwnTool {
        full: client.new_wear(p.item, p.parts).into(),
        mend: mend(p),
        tag: p.works.tag.into(),
        item: content.item(p.item).map(|i| i.id.clone()).unwrap_or_default(),
        parts: p.parts,
        left: p.left.into(),
        on: kit.chosen.iter().any(|(_, tag)| *tag == p.works.tag),
        fitted: p.works.parts.iter().filter(|n| **n > 0).count() as u32,
    });
    own.collect()
}

/// Brings up to date what this question needs. `asked` are the machines a lesson is about: their
/// state tells what to do next.
fn look(game: &mut Game, client: &Client, question: &Value, asked: &BTreeSet<String>) {
    let content = client.content();
    let stack = |s: &Stack| Some(ff_screens::Stack { item: content.item(s.item)?.id.clone(), amount: s.amount });
    game.bag_slots = client.slots().len();
    game.bag = client.slots().iter().flatten().filter_map(stack).collect();
    game.unlocked = client.unlocks().into_iter().filter_map(|u| Some(content.unlock(u)?.id.clone())).collect();
    game.join_code = client.join_code().unwrap_or_default().to_owned();
    game.mark = client.crest(client.team());
    let others = client.progress().crests.iter().filter(|c| c.0 != client.team());
    game.marks_taken = others.map(|c| c.1).collect();
    let team = client.progress();
    game.stage = content.stage(team.stage).map(|s| s.id.clone()).unwrap_or_default();
    game.finished = team.finished;
    game.raises = client.raises();
    game.great_clock = team.great_clock;
    let own = team.great_shares.iter().find(|s| s.team == client.team());
    game.great_share = own.map_or(0, |s| s.pct);
    let brought =
        |d: &ff_client_core::Delivery| Some((content.item(d.item)?.id.clone(), d.all.saturating_sub(d.missing)));
    game.delivered = team.delivery.iter().filter_map(brought).collect();
    let pct = content.balance.get(&format!("team_delivery_pct_{}", team.members));
    game.asked_pct = pct.map(|n| (*n).clamp(1, 100) as u32);
    game.asked = team.delivery.iter().filter_map(|d| Some((content.item(d.item)?.id.clone(), d.all))).collect();
    let left = |goods: &Vec<(ItemId, u32)>| {
        goods.iter().filter_map(|(i, n)| Some((content.item(*i)?.id.clone(), *n))).collect::<BTreeMap<_, _>>()
    };
    let begun = team.begun.iter().filter_map(|(u, goods)| Some((content.unlock(*u)?.id.clone(), left(goods))));
    game.begun = begun.collect();
    game.aim = team.aim.and_then(|at| aim_name(content, at)).unwrap_or_default();
    game.coins = team.coins;
    let folk = client.player().and_then(|p| team.folk.iter().find(|f| f.player == p));
    let trades = folk.into_iter().flat_map(|f| &f.trades);
    game.trades = trades.map(|t| t.id().to_owned()).collect();
    let known = folk.into_iter().flat_map(|f| &f.skills).filter_map(|n| content.skill(*n));
    game.skills = known.map(|s| s.id.clone()).collect();
    let grown = folk.into_iter().flat_map(|f| &f.grown);
    game.grown = grown.filter_map(|(n, far)| Some((content.skill(*n)?.id.clone(), *far))).collect();
    let rests = client.rests().iter();
    game.rests = rests.filter_map(|(n, us)| Some((content.skill(*n)?.id.clone(), us.div_ceil(1_000_000)))).collect();
    game.ranks = folk.map(|f| f.ranks.clone()).unwrap_or_default();
    game.skills_most = content.balance.get("skill_most").map_or(10, |n| *n as u32);
    let fed = folk.into_iter().flat_map(|f| [f.meal, f.drink]).flatten();
    game.fed = fed.filter_map(|(item, left)| Some((content.item(item)?.id.clone(), u32::from(left)))).collect();
    let (mine, mates) = client.guilds();
    game.guild = mine.map_or_else(String::new, |g| g.id().to_owned());
    game.mates = mates.iter().map(|g| g.id().to_owned()).collect();
    if let Some(calling) = client.calling() {
        game.side_guild = calling.side.map_or_else(String::new, |g| g.id().to_owned());
        game.had_side = calling.sided;
        for worked in &calling.works {
            let Some(rules) = content.guild(worked.guild) else { continue };
            let all = (1..=ff_content::GUILD_RANKS).flat_map(|r| (1..=ff_content::WORKS_PER_RANK).map(move |p| (r, p)));
            let made = all.filter(|(r, p)| worked.has(*r, *p));
            game.works_made.extend(made.filter_map(|(r, p)| Some(rules.work(r, p)?.id.clone())));
            game.works_used.extend(works(content, ff_content::Craft { guild: worked.guild, marks: worked.marks }));
        }
    }
    game.alone = team.members <= 1;
    game.hands_rest = u32::try_from(client.hands_rest().div_ceil(1_000_000)).unwrap_or(u32::MAX);
    let offer = |o: &ff_client_core::Offer| {
        let item = content.item(o.item)?.id.clone();
        Some(ff_screens::Offer { item, price: o.price, left: o.left })
    };
    game.offers = team.offers.iter().filter_map(offer).collect();
    let price = |g: &ff_client_core::MarketGood| {
        let item = content.item(g.item)?.id.clone();
        Some(ff_screens::MarketGood { item, percent: g.percent.into(), fresh: g.fresh })
    };
    game.market_goods = team.market.goods.iter().filter_map(price).collect();
    game.market_full_left = team.market.full_left;
    let ticks = team.market.next_bell.saturating_sub(client.moment().0);
    game.market_next_s = ticks as f64 / ff_base::TICKS_PER_SECOND as f64;
    game.village_waits = team.village.most > 0 && team.village.goods.is_empty();
    game.raid = raid(client);
    game.contract = contract(client);
    game.deals = deals(client);
    game.works = public_works(client);
    game.raid_report = client.raid_report().map(|r| raid_report(content, r));
    if question["ask"] == "body" {
        body(game, client);
    }
    if question["ask"] == "team" {
        game.team = team_here(client);
    }
    if question["ask"] == "clocks" {
        game.clocks = clocks(client);
    }
    game.deeds = deeds(client);
    game.gear = client.gear().0;
    let armed = |a: ff_client_core::Armed| {
        let ff_client_core::Armed { sets, choice, bag, own, left, mark, item } = a;
        let cost = client.mend_cost(item).unwrap_or_default();
        let cost = cost.into_iter().filter_map(|(item, amount)| stack(&Stack { item, amount })).collect();
        let item = content.item(item).map_or_else(String::new, |i| i.id.clone());
        ff_screens::Armed { sets, choice, bag, own, left, mark, item, cost }
    };
    game.armory = client.armory().into_iter().map(armed).collect();
    let whole = |w: ff_client_core::OwnWeapon| {
        let ff_client_core::OwnWeapon { weapon, parts, left, full, mark, held } = w;
        let like = client.shown(weapon, parts).unwrap_or_default();
        let (class, tier) = (like.class as u8, like.tier as u8);
        ff_screens::OwnWeapon { weapon, parts, class, tier, left, full, mark, held }
    };
    game.weapons = client.own_weapons().into_iter().map(whole).collect();
    game.tools = tools(client);
    let good = |g: Option<(ItemId, u32)>| {
        let (item, amount) = g?;
        stack(&Stack { item, amount })
    };
    game.weapon_goods = client.weapon_goods().map(|list| list.into_iter().map(good).collect()).into();
    game.look = client.me().does.look.choices();
    let parcel = |(entity, p): (&EntityId, &ff_client_core::Parcel)| {
        let holds = p.items.iter().filter_map(|&(item, amount)| stack(&Stack { item, amount })).collect();
        ff_screens::Parcel { entity: entity.0.into(), holds }
    };
    game.parcels = client.parcels().iter().map(parcel).collect();
    let cellar = |(entity, goods): (&EntityId, &Vec<(ItemId, u32)>)| {
        let holds = goods.iter().filter_map(|&(item, amount)| stack(&Stack { item, amount })).collect();
        ff_screens::Parcel { entity: entity.0.into(), holds }
    };
    game.cellars = client.cellars().iter().map(cellar).collect();
    game.machines = match question["ask"].as_str().unwrap_or_default() {
        // Only this page tells of noise: summing up a site for each of thousands of machines takes too long.
        "machine" => {
            let shown = |e| standing(client, e).map(|s| Standing { noise: noise(client, e), ..s });
            entity(question).and_then(shown).into_iter().collect()
        }
        "wall_store" => {
            game.wall_stores = entity(question).and_then(|e| wall_store(client, e)).into_iter().collect();
            entity(question).and_then(|e| standing(client, e)).into_iter().collect()
        }
        "chest" => {
            entity(question).and_then(|e| standing(client, e).or_else(|| carrier(client, e))).into_iter().collect()
        }
        // All of the own machines that are in sight. The page tells nothing about stores.
        "factory" => {
            let kinds = (0..).map(MachineId).zip(&client.content().machines);
            let works = kinds.filter(|(_, m)| m.kind != MachineKind::Storage);
            let own = |(id, _)| client.building().of_team(client.team(), BuiltKind::Machine(id));
            // The look for the record comes in parts, one a picture.
            let parts = question["parts"].as_u64().unwrap_or(1).max(1);
            let part = question["part"].as_u64().unwrap_or(0);
            let asked = works.flat_map(own).filter(|e| u64::from(e.0) % parts == part);
            asked.filter_map(|e| standing(client, e)).collect()
        }
        // Everything the team has stored within sight.
        "stage" | "lesson" | "goal" if question["ask"] != "goal" || !game.aim.is_empty() => {
            let (told, at) = stores(client, asked);
            game.stores_at = at;
            told
        }
        _ => vec![],
    };
}

/// The machines that are `asked` for, and what is in all other stores of the team. This is asked for several times a
/// second, and there may be thousands of stores: so the others are told as one store with everything in it, and
/// where each of them stands.
fn stores(client: &Client, asked: &BTreeSet<String>) -> (Vec<Standing>, Vec<[f64; 2]>) {
    let content = client.content();
    let (mut told, mut others, mut kind) = (vec![], vec![], None);
    for (id, m) in (0..).map(MachineId).zip(&content.machines) {
        let own = client.building().of_team(client.team(), BuiltKind::Machine(id));
        if asked.contains(&m.id) {
            told.extend(own.filter_map(|e| standing(client, e)));
        } else if m.kind == MachineKind::Storage && own.len() > 0 {
            others.extend(own);
            kind = Some(&m.id);
        }
    }
    let Some(kind) = kind else { return (told, vec![]) };
    let place = |&e: &EntityId| match client.building().get(e)?.shape {
        Shape::Block { pos, .. } => Some([metres(pos.x), metres(pos.z)]),
        Shape::Line { .. } => None,
    };
    let at = others.iter().filter_map(place).collect();
    let named = |(item, n): (ItemId, u64)| {
        Some(ff_screens::Stack { item: content.item(item)?.id.clone(), amount: u32::try_from(n).unwrap_or(u32::MAX) })
    };
    let holds = client.inside(others).into_iter().filter_map(named).collect();
    told.push(Standing { machine: kind.clone(), holds, ..Standing::default() });
    (told, at)
}

/// What the team has done for its lessons, as the server tells it.
fn deeds(client: &Client) -> Deeds {
    let content = client.content();
    let mut deeds = Deeds::default();
    let item = |i: &ItemId| content.item(*i).map(|i| i.id.clone()).unwrap_or_default();
    let machine = |m: &ff_content::MachineId| content.machine(*m).map(|m| m.id.clone()).unwrap_or_default();
    for lesson in &client.progress().lessons {
        let Some(unlock) = content.unlock(lesson.unlock) else { continue };
        let mut have = lesson.have.iter().copied();
        for (n, task) in unlock.tasks.iter().enumerate() {
            if lesson.done.checked_shr(n as u32).unwrap_or(0) & 1 == 1 {
                deeds.ticked.insert(format!("{}.{}", unlock.id, n + 1));
                continue;
            }
            for condition in task {
                let have = have.next().unwrap_or(0);
                match condition {
                    // Each lesson counts from its own beginning. The newest one is shown.
                    Condition::Make { item: i, .. } => drop(deeds.made.insert(item(i), have)),
                    Condition::ByHand { item: i, .. } => drop(deeds.by_hand.insert(item(i), have)),
                    Condition::Run { machine: m, recipe, .. } => {
                        let recipe = content.recipe(*recipe).map(|r| r.id.clone()).unwrap_or_default();
                        deeds.runs.entry(machine(m)).or_default().insert(recipe, have);
                    }
                    // Anybody of the team may carry it, also out of sight.
                    Condition::Hold { item: i, .. } if have > 0 => drop(deeds.held.insert(item(i))),
                    Condition::Join { from, to } if have > 0 => {
                        deeds.joined.extend(to.iter().map(|t| (machine(from), machine(t))));
                    }
                    Condition::Feed { machine: m, item: i } if have > 0 => {
                        deeds.fed.insert((machine(m), item(i)));
                    }
                    Condition::Drive { amount, .. } if have > 0 => deeds.drives = deeds.drives.max(*amount),
                    Condition::Driven { machine: m, .. } if have > 0 => drop(deeds.driven.insert(machine(m))),
                    _ => {}
                }
            }
        }
    }
    deeds
}

/// What a horse or hand cart carries, shown like a chest. `None` when we may not open it.
fn carrier(client: &Client, entity: EntityId) -> Option<Standing> {
    let content = client.content();
    let vehicle = client.vehicles().iter().find(|v| v.entity == entity)?;
    let kind = content.transport(vehicle.kind)?;
    let holds = vehicle
        .luggage
        .as_ref()?
        .iter()
        .filter_map(|s| Some(ff_screens::Stack { item: content.item(s.item)?.id.clone(), amount: s.amount }));
    Some(Standing {
        entity: u64::from(entity.0),
        machine: kind.id.clone(),
        holds: holds.collect(),
        horse: (kind.kind == TransportKind::Mount).then(|| {
            let ff_client_core::Traits { pace, hardy, load } = vehicle.traits;
            ff_screens::Horse { pace, hardy, load, young: vehicle.young }
        }),
        ..Standing::default()
    })
}

/// The ids of the master works in use, from the first rank on.
fn works(content: &ff_content::Content, craft: ff_content::Craft) -> Vec<String> {
    let rules = content.guild(craft.guild).into_iter();
    let used = |g| (1..=ff_content::GUILD_RANKS).filter_map(move |r| craft_work(g, craft, r));
    rules.flat_map(used).collect()
}

fn craft_work(rules: &ff_content::GuildRules, craft: ff_content::Craft, rank: u8) -> Option<String> {
    Some(rules.work(rank, craft.marks.pick(rank)?)?.id.clone())
}

/// The name of somebody of the team who is here.
fn known_as(client: &Client, player: PlayerId) -> Option<String> {
    let name = client.mates().iter().find(|m| m.player == player).map(|m| m.name.as_str());
    name.map(|n| clean(n, LONGEST_NAME))
}

fn touch(t: &ff_content::Touch) -> ff_screens::Touch {
    ff_screens::Touch {
        speed_pct: t.speed_pct.into(),
        power_pct: t.power_pct.into(),
        force_pct: t.force_pct.into(),
        fuel_pct: t.fuel_pct.into(),
        waste_pct: t.waste_pct.into(),
        room_pct: t.room_pct.into(),
        noise_pct: t.noise_pct.into(),
        pull_pct: t.pull_pct.into(),
        free_every: t.free_every.into(),
        extra_every: t.extra_every.into(),
        ..ff_screens::Touch::default()
    }
}

fn refine(content: &ff_content::Content, r: ff_client_core::Refined) -> ff_screens::Refine {
    let stack =
        |(item, amount): (ItemId, u32)| Some(ff_screens::Stack { item: content.item(item)?.id.clone(), amount });
    let line = |(l, rules): (ff_client_core::RefinedLine, &ff_content::Refining)| ff_screens::RefineLine {
        id: rules.id.clone(),
        steps: l.steps,
        useful: l.useful,
        cost: l.cost.into_iter().filter_map(stack).collect(),
        then: touch(&l.then),
    };
    ff_screens::Refine { most: r.most, lines: r.lines.into_iter().zip(&content.refining).map(line).collect() }
}

/// A machine or chest of the own team. `None` when it is gone, too far away or not ours.
pub(crate) fn standing(client: &Client, entity: EntityId) -> Option<Standing> {
    let content = client.content();
    let Shape::Block { kind: BuildKind::Machine { id }, pos, .. } = client.building().get(entity)?.shape else {
        return None;
    };
    let (kind, view) = (content.machine(id)?, client.machine(entity)?);
    let name = |i: ItemId| content.item(i).map(|i| i.id.clone()).unwrap_or_default();
    let recipe = view.recipe.and_then(|r| content.recipe(r));
    let inside = |item: ItemId| view.inside.iter().filter(|s| s.item == item).map(|s| s.amount).sum::<u32>();
    let missing = || recipe.and_then(|r| r.inputs.iter().find(|(i, n)| inside(*i) < *n)).map(|(i, _)| *i);

    let work = match kind.kind {
        MachineKind::Crafter => recipe.map(|r| r.id.clone()),
        // It digs what lies under it, which shows as soon as something is in it.
        MachineKind::Extractor => {
            let digs = |r: &&ff_content::ResourceId| content.resource(**r).is_some_and(|r| inside(r.item) > 0);
            let found = kind.extracts.iter().find(digs).or(kind.extracts.first());
            found.and_then(|r| Some(content.resource(*r)?.id.clone()))
        }
        MachineKind::Generator => {
            let burns = kind.fuels.iter().find(|f| inside(f.item) > 0).or(kind.fuels.first());
            burns.map(|f| name(f.item))
        }
        _ => None,
    };
    let (state, about) = match view.progress {
        _ if view.state == MachineState::PinBroken => ("pin_broken", None),
        _ if kind.kind == MachineKind::Storage => ("working", None),
        _ if kind.kind == MachineKind::PowerStorage && view.on => ("working", None),
        _ if !view.on => ("off", None),
        _ if kind.kind == MachineKind::Crafter && recipe.is_none() => ("no_recipe", None),
        // A finished run that finds no room.
        Some(1000) => ("blocked", view.about.or_else(|| recipe.and_then(|r| r.outputs.first()).map(|(i, _)| *i))),
        _ if view.power_pct == 0 => ("no_power", None),
        Some(_) => ("working", None),
        // A wheel turns without any run, and an engine rests while nobody draws its force.
        None if kind.kind == MachineKind::Generator
            && !matches!(view.state, MachineState::WaitsForInput | MachineState::NoFuel) =>
        {
            ("working", None)
        }
        None if kind.kind == MachineKind::Generator => ("waiting", lacks(kind, inside)),
        None => ("waiting", missing()),
    };
    let craft = client.craft(entity);
    // One entry for each slot, as the bag has them, in the order the players put them in.
    let mut holds = vec![];
    let order = client.order(entity);
    let mut inside_: Vec<_> = view.inside.iter().collect();
    inside_.sort_by_key(|s| order.iter().position(|i| *i == s.item).unwrap_or(order.len()));
    for s in inside_ {
        let most = content.item(s.item).map_or(1, |i| i.stack.max(1));
        let mut left = s.amount;
        while left > 0 {
            let amount = if kind.slots > 0 { left.min(most) } else { left };
            holds.push(ff_screens::Stack { item: name(s.item), amount });
            left -= amount;
        }
    }
    Some(Standing {
        entity: u64::from(entity.0),
        machine: kind.id.clone(),
        work: work.unwrap_or_default(),
        pattern: view.pattern.iter().filter_map(|r| content.recipe(*r)).map(|r| r.id.clone()).collect(),
        setup: Setup {
            speed: f64::from(view.speed),
            tier: view.tier.into(),
            parts: view.parts.into_iter().flatten().map(name).collect(),
            touch: touch(&client.touch_of(entity)),
            aid_speed: view.aid.speed.into(),
            aid_force: view.aid.force.into(),
            muffle_pct: if view.muffled { content.muffled_speed_pct().into() } else { 100.0 },
        },
        craft: craft.map_or_else(String::new, |(c, _)| c.guild.id().to_owned()),
        craft_works: craft.map_or_else(Vec::new, |(c, _)| works(content, c)),
        maker: craft.and_then(|(_, maker)| known_as(client, maker?)).unwrap_or_default(),
        refine: client.refining(entity).map(|r| refine(content, r)),
        may_drive: client.may_drive(entity),
        key_part_gone: view.part_missing,
        at: Some([f64::from(pos.x) / 1000.0, f64::from(pos.z) / 1000.0]),
        richness_pct: richness(client, kind, pos),
        country: client.land().country(pos.x, pos.z).unwrap_or_default().to_owned(),
        height_m: f64::from(pos.y) / 1000.0,
        on: view.on,
        state: state.to_owned(),
        about: about.map(name).unwrap_or_default(),
        done_pct: f64::from(view.progress.unwrap_or(0)) / 10.0,
        worked: client.worked(entity),
        force_pct: view.power_pct.into(),
        holds,
        horse: None,
        noise: None,
    })
}

/// How far a machine of the own team is heard, its part in the noise of its site, and what muffling it takes.
fn noise(client: &Client, entity: EntityId) -> Option<ff_screens::Noise> {
    let content = client.content();
    let (muffled, loud) = client.muffling(entity)?;
    let Shape::Block { kind: BuildKind::Machine { id }, .. } = client.building().get(entity)?.shape else {
        return None;
    };
    let site = client.site_noises(entity);
    let sum: u64 = site.iter().map(|(_, n)| n).sum();
    let own = site.iter().find(|(e, _)| *e == entity).map_or(0, |(_, n)| *n);
    let stack =
        |(item, amount): (ItemId, u32)| Some(ff_screens::Stack { item: content.item(item)?.id.clone(), amount });
    Some(ff_screens::Noise {
        muffled,
        heard_m: content.heard_metres(loud),
        share_pct: (own * 100 / sum.max(1)) as u8,
        site_m: content.heard_metres(sum),
        cost: content.muffle_cost(id).into_iter().filter_map(stack).collect(),
        speed_pct: content.muffled_speed_pct(),
    })
}

/// How far the factory of the own team is heard now, by its loudest site, and its three loudest machines.
fn factory_noise(client: &Client) -> Option<ff_screens::FactoryNoise> {
    let content = client.content();
    let sites = client.own_noises();
    let sum = sites.iter().map(|s| s.iter().map(|(_, n)| n).sum::<u64>()).max().unwrap_or(0);
    let mut loud: Vec<(u64, EntityId)> = sites.iter().flatten().map(|(e, n)| (*n, *e)).collect();
    loud.sort_unstable_by_key(|(n, e)| (std::cmp::Reverse(*n), *e));
    let name = |(n, entity): (u64, EntityId)| {
        let Shape::Block { kind: BuildKind::Machine { id }, .. } = client.building().get(entity)?.shape else {
            return None;
        };
        Some((content.machine(id)?.id.clone(), content.heard_metres(n)))
    };
    let loudest: Vec<_> = loud.into_iter().take(3).filter_map(name).collect();
    (sum > 0).then(|| ff_screens::FactoryNoise { heard_m: content.heard_metres(sum), loudest })
}

/// A clutch of the own team: whether it is closed, and its rank.
fn clutch(client: &Client, entity: EntityId) -> Option<Value> {
    let content = client.content();
    let Shape::Block { kind: BuildKind::Junction { id }, .. } = client.building().get(entity)?.shape else {
        return None;
    };
    let clutch = content.transport(id).filter(|t| t.kind == ff_content::TransportKind::Clutch)?;
    let view = client.machine(entity)?;
    let broken = view.state == MachineState::PinBroken;
    Some(json!({"machine": clutch.id, "clutch": {"on": view.on, "rank": view.rank, "broken": broken}}))
}

/// A pump of the own team: what it does, and how high it can lift.
fn pump(client: &Client, entity: EntityId) -> Option<Value> {
    let content = client.content();
    let Shape::Block { kind: BuildKind::Junction { id }, .. } = client.building().get(entity)?.shape else {
        return None;
    };
    let pump = content.transport(id).filter(|t| t.kind == TransportKind::Pump)?;
    let view = client.machine(entity)?;
    let state = match view.state {
        MachineState::SwitchedOff => "off",
        MachineState::PinBroken => "pin_broken",
        MachineState::NotConnected | MachineState::NoPower => "no_power",
        MachineState::Slowed => "pump_slowed",
        MachineState::OutputFull => "pump_blocked",
        MachineState::WaitsForInput => "pump_waiting",
        _ => "pump_working",
    };
    let about = view.about.and_then(|i| content.item(i)).map_or("", |i| i.id.as_str());
    Some(json!({
        "machine": pump.id, "on": view.on, "state": state, "about": about,
        "now": {"power_kw": f64::from(pump.power_w) / 1000.0},
        "pump": {"force_pct": view.power_pct, "lifts_m": f64::from(pump.lift_mm) / 1000.0,
            "litres_per_min": pump.litres_per_min},
    }))
}

/// A sorting gate of the own team: the rule of each exit, and what can be named in one.
fn sorter(client: &Client, entity: EntityId) -> Option<Value> {
    let content = client.content();
    let Shape::Block { kind: BuildKind::Junction { id }, .. } = client.building().get(entity)?.shape else {
        return None;
    };
    let gate = content.transport(id).filter(|t| t.rules_per_exit > 0)?;
    let view = client.machine(entity)?;
    let name = |i: &ItemId| content.item(*i).map_or("", |i| i.id.as_str());
    let exits: Vec<Value> = view
        .filters
        .iter()
        .map(|(port, filter)| {
            let (rule, items) = match filter {
                Filter::Nothing {} => ("nothing", vec![]),
                Filter::Anything {} => ("anything", vec![]),
                Filter::Items { items } => ("items", items.iter().map(name).collect()),
                Filter::Unnamed {} => ("unnamed", vec![]),
                Filter::Overflow {} => ("overflow", vec![]),
                // Only splitters have shares, and they are not shown here.
                Filter::Share { .. } => ("anything", vec![]),
            };
            json!({"port": port, "rule": rule, "items": items})
        })
        .collect();
    let choices = nameable(client);
    Some(json!({"machine": gate.id, "sorter": {"exits": exits, "choices": choices, "most": gate.rules_per_exit}}))
}

/// The goods that a sorter or watcher can name: what the team's machines can make or dig by now, and what is
/// carried.
pub(crate) fn nameable(client: &Client) -> Vec<&str> {
    let content = client.content();
    let name = |i: &ItemId| content.item(*i).map_or("", |i| i.id.as_str());
    let unlocked = client.unlocks();
    let mut can: BTreeSet<ItemId> = client.bag().into_keys().collect();
    for unlock in unlocked.iter().filter_map(|u| content.unlock(*u)) {
        for recipe in unlock.recipes.iter().filter_map(|r| content.recipe(*r)) {
            can.extend(recipe.inputs.iter().chain(&recipe.outputs).map(|(i, _)| *i));
        }
    }
    let solid = |i: &ItemId| content.item(*i).is_some_and(|i| i.form == Form::Solid);
    // What is carried comes first: that is most likely what one wants to name.
    let carried = client.bag();
    let mut choices: Vec<ItemId> = can.into_iter().filter(solid).collect();
    choices.sort_by_key(|i| (!carried.contains_key(i), name(i)));
    choices.iter().map(name).collect()
}

/// The cart rounds that stop at this yard, the other yards of its kind, and the carts it can build.
fn rounds(client: &Client, here: EntityId) -> Value {
    let content = client.content();
    let yard = client.building().get(here).and_then(|b| match b.shape {
        Shape::Block { kind: BuildKind::Machine { id }, .. } => Some(id),
        _ => None,
    });
    let Some(way) = yard.and_then(|id| yard_kind(content, id)) else { return Value::Null };
    let yards: BTreeMap<EntityId, ff_base::Pos> = client
        .building()
        .all()
        .filter_map(|(e, b)| match b.shape {
            Shape::Block { kind: BuildKind::Machine { id }, pos, .. }
                if b.team == client.team() && Some(id) == yard =>
            {
                Some((e, pos))
            }
            _ => None,
        })
        .collect();
    let Some(from) = yards.get(&here).copied() else { return Value::Null };
    let item_name = |i: ItemId| content.item(i).map_or("", |i| i.id.as_str());
    let terms = |b: &Barter| {
        json!({"give": item_name(b.give.item), "give_n": b.give.amount,
               "want": item_name(b.want.item), "want_n": b.want.amount})
    };
    let place = |e: EntityId| {
        let foreign = client.offers().get(&e).filter(|o| o.team != client.team()).map(|o| o.pos);
        let to = yards.get(&e).copied().or(foreign).unwrap_or(from);
        let (x, z) = (f64::from(to.x - from.x) / 1000.0, f64::from(to.z - from.z) / 1000.0);
        let eighth = (x.atan2(z) / std::f64::consts::TAU * 8.0).round().rem_euclid(8.0) as usize;
        let toward = ["n", "ne", "e", "se", "s", "sw", "w", "nw"][eighth % 8];
        let mut yard = json!({"yard": e.0, "here": e == here, "meters": x.hypot(z).round(), "toward": toward});
        if let Some(o) = client.offers().get(&e).filter(|o| o.team != client.team()) {
            yard["team"] = json!(o.team.0);
        }
        yard
    };
    let routes: Vec<Value> = client
        .routes()
        .iter()
        .filter(|(_, stops)| stops.iter().any(|s| s.yard == here))
        .map(|(route, stops)| {
            let stops: Vec<Value> = stops
                .iter()
                .map(|s| {
                    let mut stop = place(s.yard);
                    stop["load"] = json!(s.load);
                    stop["only"] = json!(s.only.map(item_name));
                    stop["wait"] = json!(s.wait);
                    stop
                })
                .collect();
            let on: Vec<Value> = client
                .carts()
                .iter()
                .filter_map(|c| {
                    let trip = c.trip.as_ref().filter(|t| t.route == *route)?;
                    let mut one = vehicle(client, c);
                    one["cart"] = json!(c.entity.0);
                    one["stop"] = json!(trip.stop);
                    // Only what stands within reach can be taken back.
                    one["near"] = json!(client.can(&PlayerCommand::Remove { entity: c.entity }).is_ok());
                    Some(one)
                })
                .collect();
            json!({"route": route.0, "stops": stops, "carts": on.len(), "on": on})
        })
        .collect();
    let unlocked = client.unlocks();
    let mut kinds: Vec<&str> = unlocked
        .iter()
        .filter_map(|u| content.unlock(*u))
        .flat_map(|u| &u.transports)
        .filter_map(|t| content.transport(*t))
        .filter(|t| t.kind == way)
        .map(|t| t.id.as_str())
        .collect();
    kinds.sort_unstable();
    kinds.dedup();
    // What a stop can be told to take: what the team makes by now, and liquids where a tank drives.
    let tank = kinds.iter().filter_map(|k| content.transport(content.find_transport(k)?)).any(|t| t.tank_l > 0);
    let made = unlocked.iter().filter_map(|u| content.unlock(*u)).flat_map(|u| &u.recipes);
    let mut goods: Vec<&str> = made
        .filter_map(|r| content.recipe(*r))
        .flat_map(|r| r.inputs.iter().chain(&r.outputs))
        .filter(|(i, _)| content.item(*i).is_some_and(|i| i.form == Form::Solid || (tank && i.form == Form::Liquid)))
        .map(|(i, _)| item_name(*i))
        .collect();
    goods.sort_unstable();
    goods.dedup();
    let others: Vec<Value> = yards.keys().filter(|e| **e != here).map(|e| place(*e)).collect();
    let offers: Vec<Value> = client
        .offers()
        .values()
        .filter(|o| o.team != client.team())
        .map(|o| {
            let mut offer = place(o.yard);
            offer["terms"] = terms(&o.barter);
            offer
        })
        .collect();
    let mine = client.offers().get(&here).map(|o| terms(&o.barter));
    // What may be asked for: whatever solid thing the team can make or finds in the ground.
    let solid = |i: ItemId| content.item(i).is_some_and(|i| i.form == Form::Solid && i.stack > 0 && i.value > 0);
    let mut wants: Vec<&str> =
        content.recipes.iter().flat_map(|r| &r.outputs).map(|o| o.0).filter(|i| solid(*i)).map(item_name).collect();
    wants.sort_unstable();
    wants.dedup();
    let way = match way {
        TransportKind::Rail => "rail",
        TransportKind::Boat => "water",
        _ => "road",
    };
    json!({"way": way, "routes": routes, "yards": others, "kinds": kinds, "offers": offers, "offer": mine, "wants": wants,
           "goods": goods, "here": here.0})
}

/// A cart, train or barge of the own team: what it has with it, and why it stands.
fn vehicle(client: &Client, cart: &ff_client_core::Cart) -> Value {
    let content = client.content();
    let trip = cart.trip.as_ref();
    let load: Vec<Value> = trip
        .iter()
        .flat_map(|t| &t.luggage)
        .filter_map(|&(item, amount)| Some(json!({"item": content.item(item)?.id, "amount": amount})))
        .collect();
    let why = trip.and_then(|t| ["goods", "room", "way", "train", "force"].get(usize::from(t.why).checked_sub(1)?));
    let kind = content.transport(cart.kind).map_or("", |t| t.id.as_str());
    let (now, part) = client.moment();
    let there = client.cart_way(cart.entity).last().map_or(0.0, |w| w.0 as f64 - now as f64 - f64::from(part));
    let left_s = (there / ff_base::TICKS_PER_SECOND as f64).max(0.0);
    json!({"kind": kind, "load": load, "why": why, "stands": cart.speed == 0.0, "left_s": left_s})
}

/// How rich the vein under a machine is that digs; 100 for every other.
fn richness(client: &Client, machine: &Machine, pos: ff_base::Pos) -> f64 {
    let level = |p: ff_base::Pos| ff_api::Ground::storey(&**client.land(), p);
    let fits =
        client.land().deposits().filter(|(_, d)| machine.extracts.contains(&d.resource) && level(d.pos) == level(pos));
    let flat = ff_base::Pos { y: 0, ..pos };
    let lodes = client.known_ground().into_iter().flat_map(|g| &g.lodes);
    let lodes = lodes.filter(|d| machine.extracts.contains(&d.resource)).map(|d| (d.pos, d.purity_pct));
    let all = fits.map(|(_, d)| (d.pos, d.purity_pct)).chain(lodes);
    let near = all.min_by_key(|(at, _)| ff_base::Pos { y: 0, ..*at }.distance2(flat));
    near.map_or(100.0, |(_, purity)| purity.into())
}

/// What an engine that stands waits for: a fuel, or else what it uses besides.
fn lacks(engine: &Machine, inside: impl Fn(ItemId) -> u32) -> Option<ItemId> {
    if engine.fuels.iter().any(|f| inside(f.item) > 0) {
        engine.needs.first().map(|n| n.0)
    } else {
        engine.fuels.first().map(|f| f.item)
    }
}

fn entity(from: &Value) -> Option<EntityId> {
    from["entity"].as_u64().and_then(|e| u32::try_from(e).ok()).map(EntityId)
}

fn route(wish: &Value) -> Result<EntityId, &'static str> {
    wish["route"].as_u64().and_then(|e| u32::try_from(e).ok()).map(EntityId).ok_or("invalid")
}

fn commands(client: &Client, wish: &Value) -> Result<Vec<PlayerCommand>, &'static str> {
    if let Some(command) = crate::vat::command(client, wish) {
        return Ok(vec![command]);
    }
    let content: &Content = client.content();
    let text = |key: &str| wish[key].as_str().unwrap_or_default();
    let entity = || entity(wish).ok_or("no_such_thing");
    let item = || content.find_item(text("item")).ok_or("invalid");
    // Screens count in decimals.
    let amount = wish["amount"].as_f64().unwrap_or(1.0) as u32;
    let carried = client.bag();
    let carries = |i: ItemId| carried.get(&i).copied().unwrap_or(0);
    if let Some(one) = crate::workshop::command(client, wish) {
        return Ok(vec![one?]);
    }
    let one = match text("do") {
        "look" => {
            let chosen = serde_json::from_value(wish["look"].clone()).ok().and_then(ff_api::Look::of);
            PlayerCommand::SetLook { look: chosen.ok_or("invalid")? }
        }
        "set_recipe" => {
            let recipe = match text("recipe") {
                "" => None,
                id => Some(content.find_recipe(id).ok_or("invalid")?),
            };
            PlayerCommand::SetRecipe { entity: entity()?, recipe }
        }
        "set_switch" => PlayerCommand::SetSwitch { entity: entity()?, on: wish["on"].as_bool().ok_or("invalid")? },
        "set_speed" => {
            let speed = wish["speed"].as_f64().ok_or("invalid")?;
            PlayerCommand::SetSpeed { entity: entity()?, speed: speed as u8 }
        }
        "choose_guild" => {
            let guild = ff_client_core::Guild::ALL.into_iter().find(|g| g.id() == text("guild")).ok_or("invalid")?;
            PlayerCommand::ChooseGuild { guild }
        }
        // Without one: lets the second guild go.
        "side_guild" => {
            let guild = match text("guild") {
                "" => None,
                id => Some(ff_client_core::Guild::ALL.into_iter().find(|g| g.id() == id).ok_or("invalid")?),
            };
            PlayerCommand::Guild { act: GuildAct::Side { guild } }
        }
        "master_work" => {
            let found = content.guilds.iter().find_map(|g| {
                let at = g.works.iter().position(|w| w.id == text("work"))? as u8;
                Some((g.guild, at / ff_content::WORKS_PER_RANK + 1, at % ff_content::WORKS_PER_RANK + 1))
            });
            let (guild, rank, pick) = found.ok_or("invalid")?;
            PlayerCommand::Guild { act: GuildAct::Work { guild, rank, pick } }
        }
        // "" for anything.
        "seek" => PlayerCommand::Ground { act: GroundAct::Seek { ore: item().ok() } },
        "listen" => PlayerCommand::Ground { act: GroundAct::Listen {} },
        "lend_hand" => PlayerCommand::Guild { act: GuildAct::LendHand { machine: entity()? } },
        // One step more or less in one line; the others stay as they are.
        "refine" => {
            let machine = entity()?;
            let at = content.refining.iter().position(|r| r.id == text("line")).ok_or("invalid")?;
            let had = client.lines(machine);
            let steps = match wish["less"] == true {
                true => had.steps(at).checked_sub(1),
                false => had.steps(at).checked_add(1),
            };
            let lines = steps.and_then(|n| had.with(at, n)).ok_or("not_possible_here")?;
            PlayerCommand::Refine { machine, lines }
        }
        "ask_village" => {
            let item = if text("item").is_empty() { None } else { Some(item()?) };
            PlayerCommand::AskVillage { store: entity()?, item }
        }
        "sell" => PlayerCommand::Sell { market: entity()?, item: item()?, amount },
        "buy" => PlayerCommand::Buy { market: entity()?, item: item()?, amount },
        "contract_accept" => PlayerCommand::AcceptOrder {
            market: market(client).ok_or("too_far")?,
            item: client.progress().order.as_ref().ok_or("not_possible_here")?.item,
        },
        "exhibit_pick" => {
            let list = wish["entities"].as_array().ok_or("invalid")?;
            let marked: Option<Vec<EntityId>> =
                list.iter().map(|e| u32::try_from(e.as_u64()?).ok().map(EntityId)).collect();
            let pieces = marked.and_then(|m| ff_api::Marked::new(&m)).ok_or("invalid")?;
            let detail = wish["detail"].as_u64().and_then(|e| u32::try_from(e).ok()).ok_or("invalid")?;
            PlayerCommand::Exhibit { pieces, detail: EntityId(detail) }
        }
        "exhibit_show" => PlayerCommand::ShowExhibit { open: wish["open"] == true, crest: wish["crest"] == true },
        "exhibit_end" => PlayerCommand::EndExhibit {},
        "work_give" => {
            let work = u8::try_from(wish["work"].as_u64().ok_or("invalid")?).map_err(|_| "invalid")?;
            let item = item()?;
            // No more than the stage still needs and the bag holds, as the server would take it.
            let row = client.works().iter().find(|w| w.work == work).and_then(|w| w.goods.iter().find(|g| g.0 == item));
            let missing = row.map_or(0, |g| g.1.saturating_sub(g.2));
            let amount = amount.min(missing).min(carries(item));
            PlayerCommand::GiveForWork { market: market(client).ok_or("too_far")?, work, item, amount }
        }
        "contract_deliver" => {
            let news = client.progress().order.as_ref().ok_or("not_possible_here")?;
            let open = if news.second { news.need } else { news.first }.saturating_sub(news.delivered);
            let amount = open.min(news.ready).min(carries(news.item).into());
            PlayerCommand::DeliverOrder {
                market: market(client).ok_or("too_far")?,
                item: news.item,
                amount: u32::try_from(amount).map_err(|_| "invalid")?,
            }
        }
        "deal_offer" => {
            let stack = |s: &Value| {
                let id = content.find_item(s["item"].as_str()?)?;
                Some((id, u32::try_from(s["amount"].as_u64()?).ok()?))
            };
            let goods = wish["goods"].as_array().ok_or("invalid")?.iter().map(stack).collect::<Option<_>>();
            PlayerCommand::DealOffer { with: deal_with(wish)?, goods: goods.ok_or("invalid")? }
        }
        // Takes what was on the screen: the number that stood there, not the one of now.
        "deal_agree" => {
            let with = deal_with(wish)?;
            let agree = PlayerCommand::DealAgree { with, seen: wish["seen"].as_u64().ok_or("invalid")? };
            // Whoever only takes has to lay out an empty lot first.
            if client.deals().iter().any(|d| d.with == with && d.mine.is_none()) {
                return Ok(vec![PlayerCommand::DealOffer { with, goods: Default::default() }, agree]);
            }
            agree
        }
        "deal_end" => PlayerCommand::DealEnd { with: deal_with(wish)? },
        "reset_pin" => PlayerCommand::ResetPin { entity: entity()? },
        "set_rank" => PlayerCommand::SetRank { entity: entity()?, rank: wish["rank"].as_u64().ok_or("invalid")? as u8 },
        "wire" | "set_signal" => signals::command(content, entity()?, wish).ok_or("invalid")?,
        "stop_crafting" => PlayerCommand::StopCrafting {},
        // Recipe and speed of another machine of the same kind, in one go.
        "set_like" => {
            let recipe = match text("recipe") {
                "" => None,
                id => Some(content.find_recipe(id).ok_or("invalid")?),
            };
            let speed = wish["speed"].as_f64().ok_or("invalid")? as u8;
            let entity = entity()?;
            let now = client.machine(entity).ok_or("no_such_thing")?;
            // A recipe that is set already stays, or its run would start anew.
            let recipe = (now.recipe != recipe).then_some(PlayerCommand::SetRecipe { entity, recipe });
            let speed = (now.speed != speed).then_some(PlayerCommand::SetSpeed { entity, speed });
            return Ok(recipe.into_iter().chain(speed).collect());
        }
        "choose_trades" => {
            let chosen = wish["trades"].as_array().ok_or("invalid")?;
            let trade = |v: &Value| ff_content::Trade::from_id(v.as_str()?);
            let chosen: Option<Vec<_>> = chosen.iter().map(trade).collect();
            let chosen = chosen.filter(|c| c.len() <= 2).ok_or("invalid")?;
            PlayerCommand::ChooseTrades { first: chosen.first().copied(), second: chosen.get(1).copied() }
        }
        "set_skill" => {
            let skill = content.skills.iter().find(|s| s.id == text("skill")).ok_or("invalid")?;
            PlayerCommand::SetSkill { skill: skill.number, on: wish["on"] == true }
        }
        "steer_spider" => PlayerCommand::SteerSpider { on: wish["on"] != false },
        "eat" => PlayerCommand::Eat { item: item()? },
        "split" => {
            let stack = wish["stack"].as_u64().and_then(|n| u32::try_from(n).ok()).ok_or("invalid")?;
            PlayerCommand::SplitStack { item: item()?, stack, amount }
        }
        "arrange" => {
            let named = |v: &Value| content.find_item(v.as_str()?);
            let order = wish["order"].as_array().and_then(|o| o.iter().map(named).collect()).ok_or("invalid")?;
            let entity = match wish["entity"].as_u64() {
                Some(_) => Some(entity()?),
                None => None,
            };
            PlayerCommand::Arrange { entity, order }
        }
        "treat" => {
            let part = BODY.iter().position(|p| *p == text("part")).ok_or("invalid")?;
            PlayerCommand::Treat { item: item()?, part: part as u8 }
        }
        // All that is carried and still missing, item by item. The first choice of a bonus is free.
        "clock_bonus" => {
            let n = content.clocks.iter().position(|c| c.id == text("clock")).ok_or("invalid")?;
            let bonus = wish["bonus"].as_u64().and_then(|b| u8::try_from(b).ok()).ok_or("invalid")?;
            let clock = ff_content::ClockId(n as u16);
            let give = |item, amount| PlayerCommand::GiveForClock { clock, bonus, item, amount };
            let news = client.progress().clocks.iter().find(|c| c.clock == clock).ok_or("not_possible_here")?;
            if news.bonus == 0 {
                let any = content.clocks[n].goods.first().ok_or("invalid")?.0;
                return Ok(vec![give(any, 0)]);
            }
            let whole = content.new_bonus_price(&content.clocks[n].goods);
            let missing = if news.missing.is_empty() { &whole } else { &news.missing };
            let part = |&(item, amount): &(ItemId, u32)| {
                let amount = amount.min(carries(item));
                (amount > 0).then(|| give(item, amount))
            };
            let all: Vec<_> = missing.iter().filter_map(part).collect();
            return if all.is_empty() { Err("not_enough_items") } else { Ok(all) };
        }
        // All that is carried and still missing, item by item.
        "clock_bring" => {
            let n = content.clocks.iter().position(|c| c.id == text("clock")).ok_or("invalid")?;
            let clock = ff_content::ClockId(n as u16);
            let begun = client.progress().clocks.iter().find(|c| c.clock == clock);
            let missing = begun.map_or(&content.clocks[n].goods, |c| &c.missing);
            let give = |&(item, amount): &(ItemId, u32)| {
                let amount = amount.min(carries(item));
                (amount > 0).then_some(PlayerCommand::GiveForClock { clock, bonus: 0, item, amount })
            };
            let all: Vec<_> = missing.iter().filter_map(give).collect();
            return if all.is_empty() { Err("not_enough_items") } else { Ok(all) };
        }
        "keep_drawing" => {
            let n = content.clocks.iter().position(|c| c.id == text("clock")).ok_or("invalid")?;
            let unlock = content.find_unlock(text("unlock")).ok_or("invalid")?;
            PlayerCommand::KeepDrawing { clock: ff_content::ClockId(n as u16), unlock }
        }
        "mark" => {
            let crest = wish["mark"].as_u64().and_then(|m| u8::try_from(m).ok()).ok_or("invalid")?;
            PlayerCommand::SetCrest { crest }
        }
        "raid_agree" => match wish["yes"].as_bool() {
            Some(true) => PlayerCommand::SignUp { hour: client.progress().raid.hour },
            _ => PlayerCommand::CancelSignUp {},
        },
        // Without one: where the team began.
        "wake_at" => PlayerCommand::WakeAt { bed: entity().ok() },
        "raid_cross" => PlayerCommand::Cross { raid: client.progress().raid.away },
        "set_mark" => {
            let at = |name: &str| wish[name].as_f64().map(|m| (m * 1000.0) as i32).ok_or("invalid");
            let kind = map::MARKS.iter().position(|k| Some(*k) == wish["kind"].as_str()).ok_or("invalid")?;
            PlayerCommand::Mark { x: at("x")?, z: at("z")?, kind: kind as u8 }
        }
        "unmark" => {
            let mark = wish["mark"].as_u64().and_then(|n| u32::try_from(n).ok()).ok_or("invalid")?;
            PlayerCommand::Unmark { mark: EntityId(mark) }
        }
        "set_filter" => {
            let port = wish["port"].as_u64().and_then(|p| u8::try_from(p).ok()).ok_or("invalid")?;
            let filter = match text("rule") {
                "nothing" => Filter::Nothing {},
                "anything" => Filter::Anything {},
                "unnamed" => Filter::Unnamed {},
                "overflow" => Filter::Overflow {},
                "items" => {
                    let named = wish["items"].as_array().ok_or("invalid")?;
                    let find = |v: &Value| v.as_str().and_then(|i| content.find_item(i)).ok_or("invalid");
                    Filter::Items { items: named.iter().map(find).collect::<Result<_, _>>()? }
                }
                _ => return Err("invalid"),
            };
            PlayerCommand::SetFilter { entity: entity()?, port, filter }
        }
        "limit" => {
            let item = match wish["item"].as_str() {
                Some(i) => Some(content.find_item(i).ok_or("invalid")?),
                None => None,
            };
            let most = match &wish["most"] {
                Value::Null => None,
                most => Some(most.as_u64().and_then(|m| u32::try_from(m).ok()).ok_or("invalid")?),
            };
            PlayerCommand::SetStoreLimit { entity: entity()?, item, most }
        }
        "new_round" => {
            let to = wish["to"].as_u64().and_then(|e| u32::try_from(e).ok()).map(EntityId).ok_or("invalid")?;
            let stop = |yard, load| RouteStop { yard, load, only: None, via: vec![], wait: None };
            PlayerCommand::SetRoute { route: None, stops: vec![stop(entity()?, true), stop(to, false)] }
        }
        // A round with every stop as it was put together, new or in place of an old one.
        "set_round" => {
            let old = if wish["route"].is_null() { None } else { Some(route(wish)?) };
            let stop = |s: &Value| {
                let yard = s["yard"].as_u64().and_then(|e| u32::try_from(e).ok()).map(EntityId).ok_or("invalid")?;
                let only = s["only"].as_str().map(|i| content.find_item(i).ok_or("invalid")).transpose()?;
                let wait = s["wait"].as_u64().map(|w| u16::try_from(w).map_err(|_| "invalid")).transpose()?;
                Ok::<_, &str>(RouteStop { yard, load: s["load"] == true, only, via: vec![], wait })
            };
            let stops = wish["stops"].as_array().ok_or("invalid")?.iter().map(stop).collect::<Result<_, _>>()?;
            PlayerCommand::SetRoute { route: old, stops }
        }
        "offer" => {
            let stack = |item: &str, n: &str| {
                let item = content.find_item(text(item)).ok_or("invalid")?;
                Ok::<_, &str>(Stack { item, amount: wish[n].as_f64().unwrap_or(0.0) as u32 })
            };
            let barter = Barter { give: stack("give", "give_n")?, want: stack("want", "want_n")? };
            PlayerCommand::OfferTrade { yard: entity()?, offer: Some(barter) }
        }
        "withdraw" => PlayerCommand::OfferTrade { yard: entity()?, offer: None },
        // There with what is wanted, back with what is given.
        "trade_round" => {
            let to = wish["to"].as_u64().and_then(|e| u32::try_from(e).ok()).map(EntityId).ok_or("invalid")?;
            let barter = client.offers().get(&to).ok_or("no_such_thing")?.barter;
            let stop = |yard, load, only| RouteStop { yard, load, only, via: vec![], wait: None };
            let home = entity()?;
            let stops = vec![
                stop(home, true, Some(barter.want.item)),
                stop(to, false, None),
                stop(home, false, Some(barter.give.item)),
            ];
            PlayerCommand::SetRoute { route: None, stops }
        }
        "add_cart" => {
            let kind = content.find_transport(text("kind")).ok_or("invalid")?;
            PlayerCommand::AssignCart { route: route(wish)?, kind }
        }
        // A horse, a cart and a round go the way a building goes.
        "give_back" => PlayerCommand::Remove { entity: entity()? },
        "end_round" => PlayerCommand::Remove { entity: route(wish)? },
        "equip" => PlayerCommand::Equip {
            gear: ff_api::GearCode(serde_json::from_value(wish["gear"].clone()).map_err(|_| "invalid")?),
        },
        "mend" => PlayerCommand::Mend { item: item()? },
        "forge" => {
            let number = |key: &str| wish[key].as_u64().and_then(|n| u8::try_from(n).ok()).ok_or("invalid");
            let work = serde_json::from_value(wish["work"].clone()).map_err(|_| "invalid")?;
            let parts = wish["parts"].as_u64().and_then(|n| u32::try_from(n).ok()).ok_or("invalid")?;
            PlayerCommand::Forge { what: number("weapon")?, parts, work }
        }
        "upgrade" => PlayerCommand::Upgrade { entity: entity()? },
        "muffle" => PlayerCommand::Muffle { machine: entity()?, on: wish["on"].as_bool().ok_or("invalid")? },
        "place_key_part" => {
            let machine = entity()?;
            let item = client.machine(machine).and_then(|m| m.key_part).ok_or("not_possible_here")?;
            PlayerCommand::PlacePart { machine, item }
        }
        // No part takes out what is in the slot.
        "place_part" => {
            let slot = SLOTS
                .iter()
                .position(|s| *s == text("slot") || (text("slot") == WORKS && *s == "tool"))
                .ok_or("invalid")?;
            let item = match text("part") {
                "" => None,
                _ => Some(content.find_item(text("part")).ok_or("invalid")?),
            };
            PlayerCommand::SetPart { machine: entity()?, slot: slot as u8, item }
        }
        "take" => PlayerCommand::Take { entity: entity()?, item: item()?, amount },
        "pocket" => PlayerCommand::Pocket { item: item()?, amount, out: false },
        "unpocket" => PlayerCommand::Pocket { item: item()?, amount, out: true },
        "drop" => PlayerCommand::DropItems { item: item()?, amount },
        "put" => PlayerCommand::Put { entity: entity()?, item: item()?, amount },
        "craft_by_hand" => {
            let recipe = content.find_recipe(text("recipe")).ok_or("invalid")?;
            let times = wish["times"].as_f64().unwrap_or(1.0) as u16;
            PlayerCommand::CraftByHand { recipe, times }
        }
        // All that is carried and still missing.
        "deliver" => {
            let item = item()?;
            let goods = &client.progress().delivery;
            let amount = goods.iter().find(|d| d.item == item).ok_or("invalid")?.missing.min(carries(item));
            // When it asks for less than was brought, the server only waits for a word.
            if amount == 0 && goods.iter().any(|d| d.missing > 0) {
                return Err("not_enough_items");
            }
            PlayerCommand::GiveForStage { item, amount }
        }
        "aim" => {
            let at = match (text("at"), text("at").strip_prefix(DELIVERY)) {
                ("", _) => None,
                (_, Some(stage)) => Some(Aim::Delivery { stage: content.find_stage(stage).ok_or("invalid")? }),
                (unlock, None) => Some(Aim::Unlock { unlock: content.find_unlock(unlock).ok_or("invalid")? }),
            };
            PlayerCommand::Aim { at }
        }
        // All that is carried and still missing, item by item: with the last one it is reached. The others of the team
        // may bring the rest.
        "buy_unlock" => {
            let id = content.find_unlock(text("unlock")).ok_or("invalid")?;
            let unlock = content.unlock(id).ok_or("invalid")?;
            let have = client.unlocks();
            if !unlock.needs.iter().all(|n| have.contains(n)) {
                return Err("not_unlocked");
            }
            let begun = client.progress().begun.iter().find(|(u, _)| *u == id);
            let missing = begun.map_or(&unlock.cost, |(_, left)| left);
            let part = |&(item, amount): &(ItemId, u32)| {
                let amount = amount.min(carries(item));
                (amount > 0).then_some(PlayerCommand::GiveForUnlock { unlock: id, item, amount })
            };
            let mut all: Vec<_> = missing.iter().filter_map(part).collect();
            if let (true, Some((item, _))) = (missing.is_empty(), unlock.cost.first()) {
                // It has become cheaper than what was brought: the server only waits for a word.
                all.push(PlayerCommand::GiveForUnlock { unlock: id, item: *item, amount: 0 });
            }
            return if all.is_empty() { Err("not_enough_items") } else { Ok(all) };
        }
        _ => return Err("not_possible_here"),
    };
    Ok(vec![one])
}

/// The word that the texts of the menus use.
fn word(why: &Refusal) -> &'static str {
    match why {
        Refusal::NoSuchThing {} => "no_such_thing",
        Refusal::TooFar {} => "too_far",
        Refusal::NotYours {} => "not_yours",
        Refusal::NotUnlocked {} => "not_unlocked",
        Refusal::NotEnoughItems {} => "not_enough_items",
        Refusal::NoRoom {} => "no_room",
        Refusal::NotPossibleHere {} => "not_possible_here",
        Refusal::Busy {} => "busy",
        _ => "other",
    }
}
