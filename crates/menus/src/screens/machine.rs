//! One machine: what it does now, what goes in and comes out, its recipe, speed, parts and
//! tier. Extractors and engines use the same window without the parts they don't have.

use super::{gate, glance, power, refine};
use crate::fine::{self, NAME};
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::record::Record;
use crate::{Door, Next};
use egui::{pos2, vec2, Align, Align2, Color32, Rect, Response, Sense, Ui, Vec2};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// The place of the lever that costs nothing extra.
const USUAL: f64 = 100.0;
/// So large is the picture of a place for a part, in a column at the right edge.
const PLACE: f32 = 64.0;
/// What to make, as pictures: so many beside each other, and how high a row is.
const COLUMNS: usize = 4;
const ROW: f32 = 102.0;

#[derive(Default)]
pub struct Machine {
    entity: u64,
    about: Value,
    carried: BTreeMap<String, f64>,
    /// The slot whose parts are being chosen.
    picking: Option<String>,
    /// Where the lever is while the player moves it.
    lever: Option<usize>,
    /// The list has been moved to the chosen recipe.
    seen: bool,
    /// Kind, recipe and speed of the machine whose settings were copied last.
    copied: Option<(String, String, f64)>,
    /// The side of a station that was chosen. None: by hand, unless the machine has work of its own.
    hand: Option<bool>,
    crafting: super::craft::Crafting,
    /// What is shown at the left.
    side: Side,
    star: refine::Star,
    /// What it would make with one step more, while the pointer is on the button for that.
    then: Option<Value>,
    /// The shaft network it hangs on.
    net: Value,
}

/// What stands at the left of a machine: what it can make, its tier with all that belongs to that, or how it is refined.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Side {
    #[default]
    Recipes,
    /// What it gets and makes beside what it could, and the next steps.
    Flow,
    Tier,
    Refine,
    /// The whole shaft network, in a window of its own.
    Power,
}

/// The colour of a state; the words are in machine.json.
fn tint(state: &str) -> Color32 {
    match state {
        "blocked" | "pump_blocked" | "no_power" | "pin_broken" => BAD,
        "waiting" | "pump_waiting" | "pump_slowed" | "off" | "no_recipe" => m::DIM,
        _ => m::BONE,
    }
}

impl Machine {
    /// Looks at another machine. What was copied from the last one stays.
    pub fn turn_to(&mut self, entity: u64) {
        *self = Self { copied: self.copied.take(), ..Self::about(entity) };
    }

    pub fn about(entity: u64) -> Self {
        Self { entity, ..Self::default() }
    }

    pub fn refresh(&mut self, door: &dyn Door, followed: &Value) {
        self.crafting.refresh(door, followed);
        self.about = door.ask(&json!({"ask": "machine", "entity": self.entity}));
        self.net = door.ask(&json!({"ask": "network", "entity": self.entity}));
        self.carried.clear();
        for s in list(&door.ask(&json!({"ask": "bag"}))["stacks"]) {
            *self.carried.entry(text_of(&s["item"]).to_owned()).or_default() += num(&s["amount"]);
        }
    }

    fn wish(&self, mut what: Value) -> Next {
        what["entity"] = json!(self.entity);
        Next::Wish(what)
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, record: &Record) -> Next {
        let a = self.about.clone();
        if a["error"].is_string() {
            let w = kit.window(ui, &kit.say("machine.gone.title"), vec2(560.0, 230.0));
            inside(ui, w.room, "gone", |ui| kit.text(ui, kit.say("machine.gone"), BODY, TEXT, Weight::Regular));
            return if w.closed { Next::Close } else { Next::Stay };
        }
        if self.side == Side::Power {
            let (next, back) = power::show(ui, kit, &self.net);
            if back {
                self.side = Side::Recipes;
            }
            return next;
        }
        if !a["clutch"].is_null() {
            return self.clutch(ui, kit, &a);
        }
        if !a["pump"].is_null() {
            return self.pump(ui, kit, &a);
        }
        if !a["sorter"].is_null() {
            return self.sorter(ui, kit, &a);
        }
        if !a["signal"].is_null() {
            return self.signal(ui, kit, &a);
        }
        if !a["gate"].is_null() {
            return gate::show(ui, kit, &a["gate"], &self.carried);
        }
        let id = text_of(&a["machine"]);
        let mut title = kit.words.name("machine", id);
        if let Some(share) = record.uptime([self.entity]) {
            title = kit.words.with("machine.uptime", &[("machine", &title), ("n", &share.to_string())]);
        }
        // The market is two long lists.
        if !a["market"].is_null() {
            let mut w = kit.window(ui, &title, vec2(1100.0, 690.0));
            let on = cut_top(&mut w.room, 54.0);
            let stay = if w.closed { Next::Close } else { Next::Stay };
            return first(self.state(ui, kit, &a, on), first(self.market(ui, kit, &a["market"], w.room), stay));
        }
        // A station one can work at has two sides: one's own hands, and the machine that goes by itself.
        let hand = list(&a["by_hand"]);
        let names = [kit.say("machine.by_hand"), kit.say("machine.by_itself")];
        let by_hand = self.hand.unwrap_or(text_of(&a["work"]).is_empty());
        if !hand.is_empty() && by_hand {
            let done = self.crafting.show(ui, kit, &title, Some((0, names)), hand);
            if let Some(n) = done.side {
                self.hand = Some(n == 0);
            }
            // From every bench to the one screen with all of it.
            let all = kit.say("craft.everything");
            if m::word_button(ui, kit, done.top, &all, m::ITEM, false, true).clicked() {
                return Next::Open(crate::Screen::Craft);
            }
            return done.next.unwrap_or(if done.close { Next::Close } else { Next::Stay });
        }
        let w = kit.beside(ui, &title);
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut at = w.top.min;
        if !hand.is_empty() {
            for (n, name) in names.iter().enumerate() {
                let r = m::word_button(ui, kit, at, name, m::ITEM, n == 1 && self.side == Side::Recipes, true);
                if r.clicked() {
                    (self.hand, self.side, self.picking) = (Some(n == 0), Side::Recipes, None);
                }
                at.x = r.rect.right() + 20.0;
            }
        }
        let choices = !list(&a["choices"]).is_empty();
        let refines = a["refine"].is_object();
        let side = match self.side {
            // A stolen key part is what matters now.
            _ if yes(&a["key_part_gone"]) => Side::Tier,
            Side::Refine if !refines => Side::Recipes,
            s => s,
        };
        let side = if side == Side::Recipes && !choices { Side::Tier } else { side };
        let flows = !list(&a["flows"]["inputs"]).is_empty() || !list(&a["flows"]["outputs"]).is_empty();
        let side = if side == Side::Flow && !flows { Side::Tier } else { side };
        let powered = self.powered();
        if !yes(&a["key_part_gone"]) && (choices || refines || flows || powered) {
            let sides = [
                (Side::Flow, "machine.flow", flows),
                (Side::Power, "power.title", powered),
                (Side::Tier, "machine.tier_heading", true),
                (Side::Refine, "refine.title", refines),
            ];
            for (to, key, _) in sides.into_iter().filter(|s| s.2) {
                let r = m::word_button(ui, kit, at, &kit.say(key), m::ITEM, side == to, true);
                if r.clicked() {
                    // Pressed again it goes back to the recipes.
                    self.side = if side == to { Side::Recipes } else { to };
                    self.picking = None;
                }
                at.x = r.rect.right() + 20.0;
            }
        }
        let left = w.room;
        self.then = None;
        next = first(
            match self.picking.clone() {
                Some(slot) => self.picker(ui, kit, &a, &slot, left),
                None if side == Side::Flow => {
                    self.flow(ui, kit, &a, left);
                    Next::Stay
                }
                None if side == Side::Tier => self.about_it(ui, kit, &a, left),
                None if side == Side::Refine => {
                    let asked = self.star.show(ui, kit, id, &a["refine"], left);
                    self.then = asked.then.filter(|t| !t.is_null());
                    asked.wish.map_or(Next::Stay, |wish| self.wish(wish))
                }
                None => self.recipes(ui, kit, &a, left),
            },
            next,
        );
        // What it makes, in the middle of what is left, and its parts at the edge.
        let mut on = w.on;
        let edge = cut_right(&mut on, PLACE + 60.0);
        self.slots(ui, kit, &a, Rect::from_min_size(edge.min + vec2(0.0, 104.0), vec2(PLACE, edge.height() - 160.0)));
        let head = Rect::from_min_max(pos2(on.left(), on.top() + 36.0), pos2(w.on.right() - 60.0, on.top() + 90.0));
        next = first(self.state(ui, kit, &a, head), next);
        if !a["now"].is_null() {
            next = first(self.run(ui, kit, &a, on), next);
            if list(&a["speeds"]).len() > 1 {
                next = first(self.speed(ui, kit, &a, pos2(on.center().x, on.bottom() - 74.0)), next);
            }
        } else {
            let side = (on.width() * 0.6).min(on.height() * 0.5);
            m::thing(kit, ui.painter(), pos2(on.center().x, on.center().y - 20.0), side, &format!("machine.{id}"), 1.0);
        }
        next
    }

    /// What it does, or what it lacks, in few words, and the switch at the right.
    fn state(&self, ui: &mut Ui, kit: &Kit, a: &Value, place: Rect) -> Next {
        let state = match text_of(&a["state"]) {
            "" => "working",
            s => s,
        };
        let p = ui.painter().clone();
        let item = text_of(&a["about"]);
        let any = if item.is_empty() && matches!(state, "waiting" | "blocked") { ".any" } else { "" };
        let name = kit.words.name("item", item);
        let words = kit.words.with(&format!("machine.state.{state}{any}"), &[("item", &name)]);
        let x = place.left() + (place.width() - PLACE) / 2.0;
        let on =
            m::words(&p, pos2(x, place.top() + 5.0), Align::Center, &words, m::NAME, tint(state), Weight::Title, true);
        // Everything else there is to know about it comes under the pointer.
        let mut more = vec![kit.words.with(&format!("machine.state.{state}{any}.more"), &[("item", &name)])];
        if let Some(n) = a["worked_pct"].as_f64() {
            more.push(kit.words.with("machine.worked", &[("n", &percent(kit, n))]));
        }
        let craft = text_of(&a["craft"]);
        if !craft.is_empty() {
            more.push(kit.words.with("guild.craft", &[("guild", &kit.words.name("guild", craft))]));
        }
        let faster = if text_of(&a["kind"]) == "generator" { "machine.aid_output" } else { "machine.aid_speed" };
        for (key, words) in [("aid_speed", faster), ("aid_force", "machine.aid_force")] {
            if num(&a[key]) > 0.0 {
                more.push(kit.words.with(words, &[("n", &kit.words.number(num(&a[key]), 0))]));
            }
        }
        let r = ui.interact(on, ui.scope_id().with("state"), Sense::hover());
        kit.tip(r, &more.join("\n"));

        // One line of what is special about it now.
        let because = glance::because(kit, &a["why"]);
        let hungry = text_of(&a["hungry"]);
        let horse = &a["horse"];
        let season = text_of(&a["season"]["season"]);
        let mut lines = vec![];
        if !horse.is_null() {
            // Saddlebags say what the horse was bred to.
            let [pace, hardy, load] = ["pace", "hardy", "load"].map(|t| percent(kit, num(&horse[t])));
            let key = if yes(&horse["young"]) { "machine.foal" } else { "machine.horse" };
            lines.push((kit.words.with(key, &[("pace", &pace), ("hardy", &hardy), ("load", &load)]), m::DIM));
        } else if !because.is_empty() {
            // Where the trouble begins says more than that there is some.
            lines.push((because, m::DIM));
        } else if yes(&a["wound"]) {
            lines.push((kit.say("machine.wound"), m::DIM));
        } else if state == "working" && !hungry.is_empty() {
            lines.push((kit.words.with("machine.hungry", &[("item", &kit.words.name("item", hungry))]), m::DIM));
        } else if let Some(n) = a["warm_pct"].as_f64().filter(|_| state == "working") {
            lines.push((kit.words.with("machine.warm", &[("n", &percent(kit, n))]), m::DIM));
        } else if state == "working" && !season.is_empty() {
            let season = kit.say(&format!("season.{season}"));
            let pct = format!("{} %", kit.words.number(num(&a["season"]["pct"]), 0));
            lines.push((kit.words.with("machine.season", &[("season", &season), ("pct", &pct)]), m::DIM));
        }
        if text_of(&self.net["state"]) == "tight" {
            lines.push((kit.say("power.tight"), m::DIM));
        }
        // What to do about it. All the steps stand on the page of its flow.
        if let Some(step) = list(&a["steps"]).first() {
            lines.push((self.step(kit, step), m::BONE));
        }
        if let Some(stored) = a["stored_pct"].as_f64() {
            lines.push((format!("{} {}", kit.say("machine.stored"), percent(kit, stored)), m::BONE));
        }
        if !a["river"].is_null() {
            lines.extend(river(&kit.words, &a["river"]));
        }
        for (n, (words, colour)) in lines.iter().enumerate() {
            let at = pos2(x, place.top() + 36.0 + 20.0 * n as f32);
            m::words(&p, at, Align::Center, words, m::SENTENCE, *colour, Weight::Medium, true);
        }
        let on = yes(&a["on"]);
        let (key, wish) = match (state == "pin_broken", on) {
            (true, _) => ("machine.reset_pin", json!({"do": "reset_pin"})),
            (_, true) => ("machine.switch_off", json!({"do": "set_switch", "on": false})),
            _ => ("machine.switch_on", json!({"do": "set_switch", "on": true})),
        };
        let words = kit.say(key);
        let long = p.layout_no_wrap(words.clone(), Weight::Title.font(m::ITEM), m::BONE).size().x;
        let at = pos2(place.right() - long, place.top() + 11.0);
        if m::word_button(ui, kit, at, &words, m::ITEM, key != "machine.switch_off", true).clicked() {
            return self.wish(wish);
        }
        // Whoever is of its craft can help it along for a while.
        if yes(&a["may_drive"]) {
            let rests = num(&a["hands_rest"]);
            let words = match rests > 0.0 {
                true => kit.words.with("machine.hands_rest", &[("n", &kit.words.number(rests, 0))]),
                false => kit.say("machine.lend_hand"),
            };
            let long = p.layout_no_wrap(words.clone(), Weight::Title.font(m::ITEM), m::BONE).size().x;
            let at = pos2(place.right() - long, place.top() + 41.0);
            if m::word_button(ui, kit, at, &words, m::ITEM, false, rests <= 0.0).clicked() {
                return self.wish(json!({"do": "lend_hand"}));
            }
        }
        Next::Stay
    }

    /// Everything it can make as pictures, with light under what it makes.
    fn recipes(&mut self, ui: &mut Ui, kit: &Kit, a: &Value, mut place: Rect) -> Next {
        let mut next = Next::Stay;
        // A loom holds several, in turn: choosing one of them again takes it out.
        if a["turns"].as_u64().unwrap_or(0) > 1 {
            let line = cut_top(&mut place, 28.0);
            m::words(
                ui.painter(),
                line.min,
                Align::Min,
                &kit.say("machine.turns"),
                m::SENTENCE,
                m::DIM,
                Weight::Medium,
                false,
            );
        }
        // Recipe and speed, carried from one machine of a kind to the next.
        let mine = (text_of(&a["machine"]).to_owned(), text_of(&a["work"]).to_owned(), num(&a["speed"]));
        let mut at = pos2(place.left() + 120.0, place.bottom() + 14.0);
        if !mine.1.is_empty() {
            let r = m::word_button(ui, kit, at, &kit.say("machine.copy"), m::SENTENCE, false, true);
            if r.clicked() {
                self.copied = Some(mine.clone());
            }
            at.x = r.rect.right() + 20.0;
        }
        if let Some((_, recipe, speed)) =
            self.copied.as_ref().filter(|c| c.0 == mine.0 && (&c.1, c.2) != (&mine.1, mine.2))
        {
            if m::word_button(ui, kit, at, &kit.say("machine.paste"), m::SENTENCE, true, true).clicked() {
                next = self.wish(json!({"do": "set_like", "recipe": recipe, "speed": speed}));
            }
        }
        inside(ui, place, "recipes", |ui| {
            ui.set_clip_rect(place.expand2(vec2(12.0, 0.0)));
            let area = egui::ScrollArea::vertical()
                .id_salt("recipes")
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden);
            area.show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let choices = list(&a["choices"]);
                let step = place.width() / COLUMNS as f32;
                let rows = choices.len().div_ceil(COLUMNS) as f32;
                let all = ui.allocate_exact_size(vec2(place.width(), rows * ROW), Sense::hover()).0;
                for (i, c) in choices.iter().enumerate() {
                    let corner = vec2((i % COLUMNS) as f32 * step, (i / COLUMNS) as f32 * ROW);
                    let cell = Rect::from_min_size(all.min + corner, vec2(step, ROW));
                    let id = text_of(&c["recipe"]);
                    let held = list(&a["pattern"]).iter().any(|r| r == id);
                    let chosen = a["work"] == id || held;
                    // It comes out right only in another country, or higher up.
                    let elsewhere = yes(&c["elsewhere"]);
                    let r = ui.interact(cell, ui.scope_id().with(id), Sense::click());
                    if a["work"] == id && !self.seen {
                        r.scroll_to_me(Some(Align::Center));
                    } else if r.gained_focus() {
                        r.scroll_to_me(None);
                    }
                    let near = r.hovered() || r.has_focus();
                    let grown = ui.ctx().animate_bool_with_time(r.id.with("size"), chosen || near, 0.1);
                    let clear = ((place.bottom() - cell.top()) / ROW).min((cell.bottom() - place.top()) / ROW);
                    let clear = clear.clamp(0.0, 1.0);
                    let mut p = ui.painter().clone();
                    p.multiply_opacity(clear * clear);
                    let picture =
                        Rect::from_center_size(cell.center() - vec2(0.0, 6.0), Vec2::splat(74.0 + 12.0 * grown));
                    let tint = if elsewhere { Color32::from_gray(80) } else { Color32::WHITE };
                    kit.draw_icon(&p, &format!("item.{}", text_of(&c["outputs"][0]["item"])), picture, tint);
                    if chosen {
                        let middle = pos2(cell.center().x, cell.bottom() - 7.0);
                        m::lit_line(&p, middle - vec2(15.0, 0.0), middle + vec2(15.0, 0.0), 2.0, 1.0);
                    }
                    let name = kit.words.name("recipe", id);
                    kit.speak(&r, &name, !elsewhere);
                    if r.clicked() && !elsewhere && (held || !chosen) {
                        next = self.wish(json!({"do": "set_recipe", "recipe": id}));
                    }
                    let tip = kit.words.with(
                        "machine.recipe_tip",
                        &[("inputs", &spoken(kit, &c["inputs"])), ("outputs", &spoken(kit, &c["outputs"]))],
                    );
                    let only = kit.only_at(c).map(|place| format!("\n{place}")).unwrap_or_default();
                    kit.tip(r, &format!("{name}\n{tip}{only}"));
                }
            });
        });
        self.seen = true;
        next
    }

    /// The amounts at the place where the lever stands, also while it moves.
    fn amounts<'a>(&self, a: &'a Value) -> &'a Value {
        self.lever.and_then(|i| list(&a["speeds"]).get(i)).unwrap_or(&a["now"])
    }

    /// The same, or while the pointer is on the button for one step more what it would be with that.
    fn shown(&self, a: &Value) -> Value {
        self.then.clone().unwrap_or_else(|| self.amounts(a).clone())
    }

    /// What it makes, put together from its own pieces as far as the run is, and under it what goes in and comes out.
    fn run(&self, ui: &mut Ui, kit: &Kit, a: &Value, on: Rect) -> Next {
        let p = ui.painter().clone();
        let kind = text_of(&a["kind"]);
        let work = text_of(&a["work"]);
        let now = self.shown(a);
        let (inputs, outputs) = (list(&now["inputs"]), list(&now["outputs"]));
        let ink = if self.then.is_some() { m::LIT } else { m::BONE };
        let working = a["state"] == "working" || text_of(&a["state"]).is_empty();
        let x = on.center().x;
        let side = (on.width() * 0.6).min(on.height() * 0.4);
        let middle = pos2(x, on.top() + on.height() * 0.355);
        let place = Rect::from_center_size(middle, Vec2::splat(side));
        let first_out = text_of(&outputs.first().unwrap_or(&Value::Null)["item"]);
        let (of, id) = match kind {
            "extractor" => ("resource", work),
            "generator" => ("item", work),
            _ => ("recipe", work),
        };
        if kind == "generator" || first_out.is_empty() {
            m::thing(kit, &p, middle, side, &format!("machine.{}", text_of(&a["machine"])), 1.0);
        } else {
            let key = format!("item.{first_out}");
            // What has no runs is always whole while it works.
            let share = a["done_pct"].as_f64().map_or(if working { 1.0 } else { 0.0 }, |n| n / 100.0) as f32;
            // Between two answers of the server it goes on by itself.
            let share = ui.ctx().animate_value_with_time(ui.scope_id().with("run"), share, 0.5);
            if !kit.look.pieces.paint(&p, &key, place, share, if working { 1.0 } else { 0.6 }) {
                super::craft::fills(kit, &p, &key, place, share);
            }
        }
        let mut y = middle.y + side * 0.5 + 12.0;
        let name = if id.is_empty() { String::new() } else { kit.words.name(of, id) };
        let name = m::words(&p, pos2(x, y), Align::Center, &name, 31.0, m::BONE, Weight::Title, true);
        if let Some(s) = a["seconds"].as_f64() {
            let words = kit.words.with("machine.one_run", &[("n", &kit.words.number(s, 1))]);
            let r = ui.interact(name, ui.scope_id().with("run name"), Sense::hover());
            kit.tip(r, &words);
        }
        y += 78.0;

        // What goes in, an arrow, and what comes out: pictures with how much there is, and how much a minute.
        let gives = num(&a["now"]["gives_kw"]);
        let many = inputs.len() + outputs.len() + usize::from(gives > 0.0);
        let (picture, gap) = if many > 4 { (46.0, 12.0) } else { (58.0, 26.0) };
        let text = |words: &str| p.layout_no_wrap(words.to_owned(), Weight::Title.font(m::ITEM), m::BONE).size().x;
        let rate = |amount: &Value| kit.words.per_min(text_of(&amount["item"]), num(&amount["per_min"]));
        let wide = |amount: &Value| picture + 8.0 + text(&rate(amount));
        let force = kit.words.force(gives);
        let goods: f32 = inputs.iter().chain(outputs).map(wide).sum::<f32>() + gap * many.saturating_sub(1) as f32;
        let arrow = if inputs.is_empty() || many == inputs.len() { 0.0 } else { 34.0 };
        let engine = if gives > 0.0 { picture + 8.0 + text(&force) } else { 0.0 };
        let mut at = x - (goods + arrow + engine) / 2.0;
        let mut next = Next::Stay;
        for (goes_in, amounts) in [(true, inputs), (false, outputs)] {
            for amount in amounts {
                let item = text_of(&amount["item"]);
                let slot = Rect::from_min_size(pos2(at, y - picture / 2.0), Vec2::splat(picture));
                let stuck = a["about"] == item && a["state"] == if goes_in { "waiting" } else { "blocked" };
                let held = list(&a["holds"]).iter().filter(|s| s["item"] == item).map(|s| num(&s["amount"])).sum();
                next = first(self.goods(ui, kit, slot, item, held, goes_in, stuck), next);
                let colour = if stuck { BAD } else { ink };
                let words = pos2(slot.right() + 8.0, y - m::ITEM * 0.62);
                m::words(&p, words, Align::Min, &rate(amount), m::ITEM, colour, Weight::Title, true);
                at += wide(amount) + gap;
            }
            if goes_in && arrow > 0.0 {
                kit.arrow(&p, pos2(at + (arrow - gap) / 2.0, y), 20.0);
                at += arrow;
            }
        }
        if gives > 0.0 {
            kit.draw_icon(
                &p,
                "ui.power",
                Rect::from_min_size(pos2(at, y - picture / 2.0), Vec2::splat(picture)).shrink(8.0),
                Color32::WHITE,
            );
            let words = pos2(at + picture + 4.0, y - m::ITEM * 0.62);
            m::words(&p, words, Align::Min, &force, m::ITEM, m::BONE, Weight::Title, true);
        }

        // What the parts eat has its place here too, also when there is none.
        let eaten = |item: &Value| eats(a).any(|i| i == item);
        let empty: Vec<Value> = eats(a)
            .filter(|i| !list(&a["holds"]).iter().any(|s| s["item"] == **i))
            .map(|i| json!({"item": i, "amount": 0}))
            .collect();
        let rest: Vec<&Value> = list(&a["holds"])
            .iter()
            .chain(&empty)
            .filter(|s| !inputs.iter().chain(outputs).any(|x| x["item"] == s["item"]))
            .collect();
        const SMALL_ONE: f32 = 40.0;
        let mut at = x - (rest.len() as f32 * (SMALL_ONE + 12.0) - 12.0) / 2.0;
        for s in rest {
            let slot = Rect::from_min_size(pos2(at, y + 38.0), Vec2::splat(SMALL_ONE));
            let goes_in = eaten(&s["item"]);
            next = first(self.goods(ui, kit, slot, text_of(&s["item"]), num(&s["amount"]), goes_in, false), next);
            at += SMALL_ONE + 12.0;
        }
        next
    }

    /// Goods inside as a picture with how many there are. A press moves them.
    #[allow(clippy::too_many_arguments)]
    fn goods(&self, ui: &Ui, kit: &Kit, on: Rect, item: &str, held: f64, goes_in: bool, stuck: bool) -> Next {
        let r = ui.interact(on, ui.scope_id().with(("goods", item, goes_in)), Sense::click());
        let near = r.hovered() || r.has_focus();
        let p = ui.painter();
        kit.draw_icon(p, &format!("item.{item}"), on.expand(if near { 3.0 } else { 0.0 }), Color32::WHITE);
        let amount = kit.words.amount(item, held);
        let colour = if stuck { BAD } else { m::BONE };
        m::words(p, on.right_bottom() - vec2(0.0, 16.0), Align::Max, &amount, m::SENTENCE, colour, Weight::Title, true);
        self.move_goods(kit, r, item, held, goes_in).unwrap_or(Next::Stay)
    }

    /// A press takes out what lies inside, or puts in what the player carries.
    fn move_goods(&self, kit: &Kit, slot: Response, item: &str, held: f64, goes_in: bool) -> Option<Next> {
        let carried = self.carried.get(item).copied().unwrap_or(0.0);
        let mut tip = format!(
            "{}\n{}",
            kit.words.name("item", item),
            kit.words.with("machine.holds", &[("amount", &kit.words.amount(item, held))])
        );
        let (what, amount) = if goes_in { ("put", carried) } else { ("take", held) };
        let can = kit.words.solid(item) && amount > 0.0;
        if can {
            tip += "\n";
            tip += &kit.words.with(&format!("machine.{what}"), &[("amount", &kit.words.amount(item, amount))]);
        }
        kit.speak(&slot, &format!("inside {item}"), can);
        (kit.tip(slot, &tip).clicked() && can).then(|| self.wish(json!({"do": what, "item": item, "amount": amount})))
    }

    /// How fast it goes, on one line: the share, the lever, and the force it takes.
    fn speed(&mut self, ui: &mut Ui, kit: &Kit, a: &Value, middle: egui::Pos2) -> Next {
        let speeds = list(&a["speeds"]);
        let speed = |i: usize| num(&speeds[i]["speed"]);
        let nearest = |to: f64| {
            (0..speeds.len()).min_by(|x, y| (speed(*x) - to).abs().total_cmp(&(speed(*y) - to).abs())).unwrap_or(0)
        };
        let kept = nearest(num(&a["speed"]));
        let usual = nearest(USUAL);
        let here = self.lever.unwrap_or(kept);
        let p = ui.painter().clone();
        let track = Rect::from_center_size(middle, vec2(300.0, 14.0));
        let (low, high) = (speed(0), speed(speeds.len() - 1));
        let part = |s: f64| ((s - low) / (high - low)) as f32;
        let lever = ui.interact(track.expand2(vec2(12.0, 14.0)), ui.scope_id().with("lever"), Sense::click_and_drag());
        kit.speak(&lever, "speed", true);
        let near = lever.hovered() || lever.has_focus() || lever.is_pointer_button_down_on();
        if high > USUAL {
            // Up to here it costs nothing extra.
            let x = track.left() + track.width() * part(speed(usual));
            p.circle_filled(pos2(x, middle.y), 3.0, m::BONE);
        }
        fine::lever(&p, track, part(speed(here)), part(speed(usual)), near);
        let up = m::ITEM * 0.62;
        let share = percent(kit, speed(here));
        m::words(
            &p,
            pos2(track.left() - 22.0, middle.y - up),
            Align::Max,
            &share,
            m::ITEM,
            m::BONE,
            Weight::Title,
            true,
        );
        let shown = &speeds[here];
        let icon = Rect::from_center_size(pos2(track.right() + 34.0, middle.y), Vec2::splat(24.0));
        kit.draw_icon(&p, "ui.power", icon, Color32::WHITE);
        let force = kit.words.force(num(&shown["power_kw"]));
        let colour = if here > usual { BAD } else { m::BONE };
        m::words(&p, pos2(icon.right() + 6.0, middle.y - up), Align::Min, &force, m::ITEM, colour, Weight::Title, true);
        let extra = num(&shown["power_kw"]) - num(&speeds[usual]["power_kw"]);
        let key = match here.cmp(&usual) {
            std::cmp::Ordering::Greater => "machine.speed_above",
            std::cmp::Ordering::Less => "machine.speed_below",
            // The way to more is easy to miss among the parts.
            std::cmp::Ordering::Equal if high <= USUAL && can_be_wound(a) => "machine.speed_wind",
            std::cmp::Ordering::Equal => "machine.speed_usual",
        };
        kit.tip(lever.clone(), &kit.words.with(key, &[("force", &kit.words.force(extra.abs()))]));

        if lever.dragged() || lever.is_pointer_button_down_on() {
            if let Some(to) = lever.interact_pointer_pos() {
                let part = ((to.x - track.left()) / track.width()).clamp(0.0, 1.0);
                self.lever = Some(nearest(low + f64::from(part) * (high - low)));
            }
        } else if let Some(i) = self.lever.take() {
            if i != kept {
                self.about["speed"] = json!(speed(i));
                return self.wish(json!({"do": "set_speed", "speed": speed(i)}));
            }
        }
        if lever.has_focus() {
            let step = ui.input(|i| {
                i32::from(i.key_pressed(egui::Key::ArrowRight)) - i32::from(i.key_pressed(egui::Key::ArrowLeft))
            });
            if let Some(to) = kept.checked_add_signed(step as isize).filter(|to| step != 0 && *to < speeds.len()) {
                return self.wish(json!({"do": "set_speed", "speed": speed(to)}));
            }
        }
        Next::Stay
    }

    /// The market hall: what the bag holds goes out for coins, and coins buy raw materials.
    fn market(&mut self, ui: &mut Ui, kit: &Kit, m: &Value, mut place: Rect) -> Next {
        let mut next = Next::Stay;
        let coins = kit.words.number(num(&m["coins"]), 0);
        let head = cut_top(&mut place, 34.0);
        inside(ui, head, "coins", |ui| {
            kit.text(ui, kit.words.with("machine.market.coins", &[("n", &coins)]), BIG, HEAD, Weight::Bold);
        });
        if !m["bell"].is_null() {
            let full = kit.words.number(num(&m["bell"]["full_left"]), 0);
            let minutes = kit.words.number((num(&m["bell"]["next_s"]) / 60.0).ceil(), 0);
            let line = cut_top(&mut place, 28.0);
            inside(ui, line, "bell", |ui| {
                let words = kit.words.with("machine.market.bell", &[("n", &full), ("min", &minutes)]);
                kit.text(ui, words, SMALL, SOFT, Weight::Regular);
            });
        }
        let marked = list(&m["signs"]);
        if !marked.is_empty() {
            // Three lines are seen, the others by scrolling.
            let mut board = cut_bottom(&mut place, 34.0 + marked.len().min(3) as f32 * 31.0);
            let head = Rect::from_min_size(board.min, vec2(board.width(), 26.0));
            board.min.y += 32.0;
            inside(ui, head, "marked", |ui| kit.heading(ui, &kit.say("machine.market.marked")));
            scrolled(ui, board, "marked lines", |ui| {
                for sign in marked {
                    let (on, line) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), egui::Sense::hover());
                    super::signs::draw(ui.painter(), on.left_center() + vec2(11.0, 0.0), sign, 20.0);
                    let (words, colour) = (super::signs::words(kit, "sign.sold", sign), super::signs::colour(sign));
                    kit.speak(&line, &words, true);
                    let at = on.left_top() + vec2(30.0, 2.0);
                    kit.write_in(ui.painter(), at, on.width() - 34.0, &words, SMALL, colour, Weight::Medium);
                }
            });
        }
        let half = place.width() / 2.0 - 8.0;
        let left = cut_left(&mut place, half);
        cut_left(&mut place, 16.0);
        for (side, place, key) in [("sell", left, "machine.market.sell"), ("buy", place, "machine.market.buy")] {
            let mut room = place;
            let head = cut_top(&mut room, 30.0);
            inside(ui, head, key, |ui| kit.heading(ui, &kit.say(key)));
            scrolled(ui, room, side, |ui| {
                let rows = list(&m[side]);
                if rows.is_empty() {
                    let none = kit.say(&format!("machine.market.no_{side}"));
                    kit.text(ui, none, BODY, SOFT, Weight::Regular);
                }
                for row in rows {
                    let wish = ui.push_id(text_of(&row["item"]), |ui| deal(ui, kit, side, row, num(&m["coins"]))).inner;
                    if let Some(amount) = wish {
                        next = self.wish(json!({"do": side, "item": row["item"], "amount": amount}));
                    }
                }
            });
        }
        next
    }

    /// Whether it has anything to do with force, and so a page for it.
    fn powered(&self) -> bool {
        !matches!(text_of(&self.net["state"]), "" | "none")
    }

    /// The way to that page from a window that has no sides.
    fn power_button(&mut self, ui: &Ui, kit: &Kit, at: egui::Pos2) {
        if self.powered() && m::word_button(ui, kit, at, &kit.say("power.title"), m::ITEM, false, true).clicked() {
            self.side = Side::Power;
        }
    }

    /// A clutch: open or close the line, and when it opens by itself.
    fn clutch(&mut self, ui: &mut Ui, kit: &Kit, a: &Value) -> Next {
        let w = kit.window(ui, &kit.words.name("transport", text_of(&a["machine"])), vec2(760.0, 320.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let clutch = &a["clutch"];
        let on = yes(&clutch["on"]);
        let head = cut_top(&mut room, 60.0);
        let words = if on { "machine.clutch.closed" } else { "machine.clutch.open" };
        let at = pos2(head.left(), head.top() + 8.0);
        kit.write_in(ui.painter(), at, head.width() - 200.0, &kit.say(words), BODY, TEXT, Weight::Regular);
        let switch = Rect::from_min_size(pos2(head.right() - 180.0, head.top()), vec2(180.0, 40.0));
        if yes(&clutch["broken"]) {
            if kit.button_at(ui, switch, &kit.say("machine.reset_pin"), Kind::Main, true).clicked() {
                next = self.wish(json!({"do": "reset_pin"}));
            }
        } else {
            let (key, kind) = if on { ("machine.switch_off", Kind::Plain) } else { ("machine.switch_on", Kind::Main) };
            if kit.button_at(ui, switch, &kit.say(key), kind, true).clicked() {
                next = self.wish(json!({"do": "set_switch", "on": !on}));
            }
        }
        cut_top(&mut room, 20.0);
        let note = cut_top(&mut room, 56.0);
        let at = pos2(note.left(), note.top());
        kit.write_in(ui.painter(), at, note.width(), &kit.say("machine.clutch.rank"), BODY, SOFT, Weight::Regular);
        let rank = num(&clutch["rank"]) as u64;
        let row = cut_top(&mut room, 44.0);
        for n in 0..=3u64 {
            let place = Rect::from_min_size(pos2(row.left() + n as f32 * 150.0, row.top()), vec2(140.0, 40.0));
            let kind = if n == rank { Kind::Chosen } else { Kind::Plain };
            if kit.button_at(ui, place, &kit.say(&format!("machine.clutch.rank_{n}")), kind, true).clicked()
                && n != rank
            {
                next = self.wish(json!({"do": "set_rank", "rank": n}));
            }
        }
        cut_top(&mut room, 16.0);
        self.power_button(ui, kit, room.min);
        next
    }

    /// A pump: whether it runs, what it could do, and what it lacks for that.
    fn pump(&mut self, ui: &mut Ui, kit: &Kit, a: &Value) -> Next {
        let w = kit.window(ui, &kit.words.name("transport", text_of(&a["machine"])), vec2(1000.0, 330.0));
        let mut room = w.room;
        let next = self.state(ui, kit, a, cut_top(&mut room, 60.0));
        cut_top(&mut room, 20.0);
        let (pump, words) = (&a["pump"], &kit.words);
        let n = |what: &str| words.number(num(&pump[what]), 1);
        let most = words.with("machine.pump.most", &[("m", &n("lifts_m")), ("litres", &n("litres_per_min"))]);
        let force = words.with("machine.pump.force", &[("pct", &n("force_pct"))]);
        for line in [most, force] {
            let row = cut_top(&mut room, 56.0);
            kit.write_in(ui.painter(), row.min, row.width(), &line, BODY, SOFT, Weight::Regular);
        }
        self.power_button(ui, kit, room.min);
        if w.closed {
            return Next::Close;
        }
        next
    }

    /// A lever, watcher or signal gate: the thing itself with what it says, and beside it when it
    /// says so and its ropes.
    fn signal(&mut self, ui: &mut Ui, kit: &Kit, a: &Value) -> Next {
        let id = text_of(&a["machine"]);
        let w = kit.window(ui, &kit.words.name("transport", id), vec2(1212.0, 720.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let signal = &a["signal"];
        let on = yes(&signal["on"]);
        let sets = list(&signal["sets"]);

        // At the left what it says: its line is full while it is on.
        let mut left = cut_left(&mut room, 260.0);
        room.min.x += 56.0;
        let says = cut_top(&mut left, 62.0);
        let words = kit.say(if on { "machine.signal.on" } else { "machine.signal.off" });
        let p = ui.painter();
        m::words(p, says.min, Align::Min, &words, m::PLACE, m::BONE, Weight::Title, false);
        let from = says.min + vec2(0.0, 52.0);
        let long = 220.0;
        m::rule(p, from, long, 0.4, false);
        // Only a lever is thrown by hand, and there the line is where one is.
        if sets.is_empty() {
            if on {
                m::lit_line(p, from, from + vec2(long, 0.0), m::STROKE, 1.0);
            }
            let switch = Rect::from_min_size(from + vec2(0.0, 28.0), vec2(long, 40.0));
            let key = if on { "machine.switch_off" } else { "machine.switch_on" };
            if m::main_button(ui, kit, switch, &kit.say(key), true).clicked() {
                next = self.wish(json!({"do": "set_switch", "on": !on}));
            }
        } else {
            if on {
                m::line(p, from, from + vec2(long, 0.0), m::STROKE, m::BONE, false);
            }
            let under = cut_top(&mut room, 46.0);
            inside(ui, under, "sets", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for set in sets.iter().map(text_of) {
                        let label = kit.say(&format!("machine.signal.set_{set}"));
                        let chosen = signal["set"] == set;
                        if choice(ui, kit, &label, m::ITEM, chosen) && !chosen {
                            next = self.wish(json!({"do": "set_signal", "signal": set}));
                        }
                    }
                });
            });
        }
        if signal["set"] == "carries" {
            let mut goods = cut_top(&mut room, 80.0);
            goods.max.y -= 8.0;
            scrolled(ui, goods, "goods", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for item in std::iter::once("").chain(list(&signal["choices"]).iter().map(text_of)) {
                        let name = match item {
                            "" => kit.say("machine.signal.anything"),
                            item => kit.words.name("item", item),
                        };
                        let chosen = signal["item"] == item;
                        if choice(ui, kit, &name, m::SENTENCE, chosen) && !chosen {
                            next = self.wish(json!({"do": "set_signal", "signal": "carries", "item": item}));
                        }
                    }
                });
            });
        }
        let watches = signal["set"].as_str().is_some_and(|s| matches!(s, "full" | "empty" | "carries" | "works"));
        let sides: &[(&str, &str)] = match (sets.is_empty(), watches) {
            (true, _) => &[("outputs", "machine.signal.outputs")],
            (_, true) => &[("inputs", "machine.signal.watches"), ("outputs", "machine.signal.outputs")],
            _ => &[("inputs", "machine.signal.inputs"), ("outputs", "machine.signal.outputs")],
        };
        let wide = (room.width() - 42.0 * (sides.len() - 1) as f32) / sides.len() as f32;
        for (n, (side, title)) in sides.iter().enumerate() {
            let at = room.min + vec2(n as f32 * (wide + 42.0), 0.0);
            let mut place = Rect::from_min_max(at, pos2(at.x + wide, room.bottom()));
            let top = cut_top(&mut place, 38.0);
            let p = ui.painter();
            m::fitted(p, top.min, wide, &kit.say(title), m::ITEM, m::BONE, Weight::Title);
            m::rule(p, pos2(at.x, at.y + 30.0), wide, 0.55, false);
            scrolled(ui, place, side, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let rows = list(&signal[*side]);
                if rows.is_empty() {
                    ui.add_space(6.0);
                    kit.text(ui, kit.say("machine.signal.nothing_near"), m::SENTENCE, m::DIM, Weight::Regular);
                }
                for row in rows {
                    if rope(ui, kit, row) {
                        let (out, tied) = (*side == "outputs", yes(&row["tied"]));
                        next = self.wish(json!({"do": "wire", "with": row["entity"], "out": out, "on": !tied}));
                    }
                }
            });
        }
        next
    }

    /// A sorting gate: one rule for each exit, and the products that it names.
    fn sorter(&mut self, ui: &mut Ui, kit: &Kit, a: &Value) -> Next {
        let w = kit.window(ui, &kit.words.name("transport", text_of(&a["machine"])), vec2(1000.0, 620.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let gate = &a["sorter"];
        let exits = list(&gate["exits"]);
        // The exit whose products are being named.
        if let Some(port) = self.picking.clone() {
            let Some(exit) = exits.iter().find(|e| e["port"].as_u64() == port.parse().ok()) else {
                self.picking = None;
                return next;
            };
            let named: Vec<&str> = list(&exit["items"]).iter().map(text_of).collect();
            let head = cut_top(&mut room, 38.0);
            let back = Rect::from_min_size(head.min, vec2(84.0, 36.0));
            if kit.button_at(ui, back, &kit.say("machine.back"), Kind::Plain, true).clicked() {
                self.picking = None;
            }
            let most = num(&gate["most"]) as usize;
            let note = kit.words.with("machine.sorter.pick", &[("n", &most.to_string())]);
            kit.write_in(
                ui.painter(),
                pos2(back.right() + 18.0, head.top() + 8.0),
                700.0,
                &note,
                BODY,
                SOFT,
                Weight::Regular,
            );
            scrolled(ui, room, "products", |ui| {
                ui.horizontal_wrapped(|ui| {
                    for item in list(&gate["choices"]).iter().map(text_of) {
                        let on = named.contains(&item);
                        let kind = if on { Kind::Chosen } else { Kind::Plain };
                        let name = kit.words.name("item", item);
                        // One rule takes the place of another when there is room for only one.
                        let can = on || most == 1 || named.len() < most;
                        if kit.button(ui, &name, kind, can, vec2(228.0, 34.0)).clicked() {
                            let items: Vec<&str> = if on {
                                named.iter().copied().filter(|i| *i != item).collect()
                            } else if most == 1 {
                                vec![item]
                            } else {
                                named.iter().copied().chain([item]).collect()
                            };
                            let rule = if items.is_empty() { "nothing" } else { "items" };
                            next = self
                                .wish(json!({"do": "set_filter", "port": exit["port"], "rule": rule, "items": items}));
                        }
                    }
                });
            });
            return next;
        }
        scrolled(ui, room, "exits", |ui| {
            for (n, exit) in exits.iter().enumerate() {
                let number = (n + 1).to_string();
                let rule = text_of(&exit["rule"]);
                let names: Vec<String> =
                    list(&exit["items"]).iter().map(|i| kit.words.name("item", text_of(i))).collect();
                let now = match rule {
                    "items" => names.join(&kit.say("machine.comma")),
                    _ => kit.say(&format!("machine.sorter.{rule}")),
                };
                kit.heading(ui, &kit.words.with("machine.sorter.exit", &[("n", &number), ("rule", &now)]));
                ui.push_id(n, |ui| {
                    ui.horizontal(|ui| {
                        for choice in ["items", "anything", "unnamed", "overflow", "nothing"] {
                            let kind = if choice == rule { Kind::Chosen } else { Kind::Plain };
                            let label = kit.say(&format!("machine.sorter.set_{choice}"));
                            let button = kit.button(ui, &label, kind, true, vec2(180.0, 34.0));
                            kit.speak(&button, &format!("{number}: {label}"), true);
                            if !button.clicked() {
                                continue;
                            }
                            if choice == "items" {
                                self.picking = Some(exit["port"].to_string());
                            } else {
                                next = self.wish(json!({"do": "set_filter", "port": exit["port"], "rule": choice}));
                            }
                        }
                    });
                });
                ui.add_space(8.0);
            }
        });
        next
    }

    /// Its tier, its ground and its noise, where else the recipes are.
    fn about_it(&mut self, ui: &mut Ui, kit: &Kit, a: &Value, place: Rect) -> Next {
        let mut next = Next::Stay;
        scrolled(ui, place, "about it", |ui| {
            let gone = yes(&a["key_part_gone"]);
            if !gone && !a["field"].is_null() {
                ground(ui, kit, &a["field"]);
                ui.add_space(14.0);
            }
            next = self.tier(ui, kit, a);
            refine::craft(ui, kit, a);
            if !a["noise"].is_null() {
                ui.add_space(14.0);
                next = first(self.noise(ui, kit, &a["noise"]), next.clone());
            }
        });
        next
    }

    /// The places for parts in a column: what is in them, a plus where something can go, and a lock before their tier.
    fn slots(&mut self, ui: &Ui, kit: &Kit, a: &Value, on: Rect) {
        let p = ui.painter().clone();
        let slots = list(&a["slots"]);
        let step = (on.height() / slots.len().max(1) as f32).min(PLACE + 26.0);
        for (n, s) in slots.iter().enumerate() {
            let (id, part, open) = (text_of(&s["slot"]), text_of(&s["part"]), yes(&s["open"]));
            let slot = Rect::from_min_size(on.min + vec2(0.0, n as f32 * step), Vec2::splat(PLACE));
            let sense = if open { Sense::click() } else { Sense::hover() };
            let r = ui.interact(slot, ui.scope_id().with(("slot", id)), sense);
            let near = r.hovered() || r.has_focus();
            let kind = kit.say(&format!("machine.slot.{}", kind_of(id)));
            let mut tip = vec![];
            if !open {
                kit.draw_icon(&p, "ui.lock", slot.shrink(22.0), Color32::from_white_alpha(110));
                let tier = tier(kit, num(&s["from_tier"]));
                tip.push(format!("{kind}. {}", kit.words.with("machine.slot_locked", &[("tier", &tier)])));
            } else if part.is_empty() {
                kit.draw_icon(
                    &p,
                    "ui.plus",
                    slot.shrink(20.0),
                    Color32::from_white_alpha(if near { 255 } else { 180 }),
                );
                tip.push(kind.clone());
            } else {
                kit.draw_icon(&p, &format!("item.{part}"), slot.expand(if near { 3.0 } else { 0.0 }), Color32::WHITE);
                tip.push(format!("{kind}: {}", kit.words.name("item", part)));
                if let Some(c) = list(&s["choices"]).iter().find(|c| c["part"] == part) {
                    let (good, bad) = effects(kit, &c["effects"]);
                    tip.extend(good.into_iter().chain(bad));
                }
            }
            if self.picking.as_deref() == Some(id) {
                let middle = pos2(slot.center().x, slot.bottom() + 5.0);
                m::lit_line(&p, middle - vec2(15.0, 0.0), middle + vec2(15.0, 0.0), 2.0, 1.0);
            }
            if open {
                tip.push(kit.say(&format!("machine.slot_tip.{}", kind_of(id))));
            }
            kit.speak(&r, &kind, open);
            if open && r.clicked() {
                self.picking = if self.picking.as_deref() == Some(id) { None } else { Some(id.to_owned()) };
            }
            kit.tip(r, &tip.join("\n"));
        }
    }

    /// A next step in one sentence, with what was seen that speaks for it.
    fn step(&self, kit: &Kit, step: &Value) -> String {
        let here = num(&step["at"]["entity"]) as u64 == self.entity;
        let item = text_of(&step["item"]);
        let mut key = format!("machine.step.{}", text_of(&step["do"]));
        for (more, is) in [("any", item.is_empty()), ("there", !here)] {
            let longer = format!("{key}.{more}");
            if is && kit.words.knows(&longer) {
                key = longer;
            }
        }
        let rate = |key: &str| kit.words.per_min(item, num(&step[key]));
        kit.words.with(
            &key,
            &[
                ("at", &glance::placed(kit, &step["at"])),
                ("machine", &kit.words.name(text_of(&step["at"]["kind"]), text_of(&step["at"]["id"]))),
                ("item", &kit.words.name("item", item)),
                ("n", &kit.words.number(num(&step["n"]), 0)),
                ("worked", &percent(kit, num(&step["worked"]))),
                ("makes", &rate("makes")),
                ("needs", &rate("needs")),
                ("kw", &kit.words.force(num(&step["kw"]))),
            ],
        )
    }

    /// What it got and made in the last minute beside what it could, the force of its shafts, and the next steps.
    fn flow(&self, ui: &mut Ui, kit: &Kit, a: &Value, place: Rect) {
        scrolled(ui, place, "flow", |ui| {
            let steps = list(&a["steps"]);
            if !steps.is_empty() {
                kit.heading(ui, &kit.say("machine.flow.steps"));
                for step in steps {
                    kit.text(ui, self.step(kit, step), m::SENTENCE, m::BONE, Weight::Medium);
                    ui.add_space(4.0);
                }
                ui.add_space(12.0);
            }
            for (key, title) in [("inputs", "machine.flow.in"), ("outputs", "machine.flow.out")] {
                let goods = list(&a["flows"][key]);
                if goods.is_empty() {
                    continue;
                }
                kit.heading(ui, &kit.say(title));
                for good in goods {
                    flowing(ui, kit, good);
                }
                ui.add_space(12.0);
            }
            let (takes, shafts) = (num(&a["now"]["power_kw"]), &a["shafts"]);
            if takes > 0.0 || !shafts.is_null() {
                kit.heading(ui, &kit.say("machine.force"));
            }
            if takes > 0.0 {
                let pct = if shafts.is_null() { None } else { Some(num(&shafts["pct"])) };
                let gaps = [("kw", kit.words.force(takes)), ("pct", percent(kit, pct.unwrap_or(0.0)))];
                let gaps = gaps.each_ref().map(|(k, v)| (*k, v.as_str()));
                let key = if pct.is_some() { "machine.flow.gets" } else { "machine.flow.takes" };
                let ink = if pct.is_some_and(|n| n < 100.0) { BAD } else { m::BONE };
                kit.text(ui, kit.words.with(key, &gaps), m::SENTENCE, ink, Weight::Medium);
            }
            if !shafts.is_null() {
                let force = |key: &str| kit.words.force(num(&shafts[key]));
                let words = [("supply", force("supply_kw")), ("demand", force("demand_kw"))];
                let words = words.each_ref().map(|(k, v)| (*k, v.as_str()));
                kit.text(ui, kit.words.with("machine.flow.shafts", &words), m::SENTENCE, m::DIM, Weight::Regular);
            }
            if let Some(n) = a["worked_pct"].as_f64() {
                ui.add_space(12.0);
                let words = kit.words.with("machine.flow.worked", &[("n", &percent(kit, n))]);
                kit.text(ui, words, m::SENTENCE, m::DIM, Weight::Regular);
            }
            let counted = &a["counted"];
            if !counted.is_null() {
                ui.add_space(12.0);
                kit.heading(ui, &kit.say("machine.flow.five"));
                for key in ["made", "arrived", "left"] {
                    if let Some(n) = counted[key].as_f64() {
                        let n = kit.words.number(n, 0);
                        let words = kit.words.with(&format!("machine.flow.five.{key}"), &[("n", &n)]);
                        kit.text(ui, words, m::SENTENCE, m::DIM, Weight::Regular);
                    }
                }
            }
        });
    }

    /// How far it is heard, and the wool and grease that make it quieter.
    fn noise(&self, ui: &mut Ui, kit: &Kit, n: &Value) -> Next {
        let w = &kit.words;
        let muffled = yes(&n["muffled"]);
        kit.heading(ui, &kit.say("machine.noise_heading"));
        let number = |key: &str| w.number(num(&n[key]), 0);
        let heard = w.with("machine.heard", &[("m", &number("heard_m"))]);
        kit.text(ui, heard, BODY, TEXT, Weight::Bold);
        let share = w.with("machine.heard_share", &[("n", &number("share_pct")), ("m", &number("site_m"))]);
        kit.text(ui, share, SMALL, SOFT, Weight::Regular);
        let key = if muffled { "machine.muffled" } else { "machine.muffle_loses" };
        kit.text(ui, w.with(key, &[("n", &number("slower_pct"))]), SMALL, SOFT, Weight::Regular);
        if !muffled {
            for c in list(&n["cost"]) {
                kit.price_line(ui, c);
            }
        }
        ui.add_space(2.0);
        let wide = ui.available_width() - 8.0;
        let words = kit.say(if muffled { "machine.unmuffle" } else { "machine.muffle" });
        let can = muffled || yes(&n["can_pay"]);
        if kit.button(ui, &words, Kind::Plain, can, vec2(wide, 38.0)).clicked() {
            return self.wish(json!({"do": "muffle", "on": !muffled}));
        }
        Next::Stay
    }

    fn tier(&self, ui: &mut Ui, kit: &Kit, a: &Value) -> Next {
        let mut next = Next::Stay;
        let w = &kit.words;
        let now = num(&a["tier"]);
        let title = match a["tier_name"].as_str() {
            Some(name) => w.with("machine.tier_named", &[("tier", &tier(kit, now)), ("name", name)]),
            None => tier(kit, now),
        };
        kit.text(ui, title, m::NAME, m::BONE, Weight::Title);
        ui.spacing_mut().item_spacing.y = 5.0;
        let gone = yes(&a["key_part_gone"]);
        if let Some(key) = a["key_part"].as_str() {
            let name = w.name("item", key);
            let built = tier(kit, num(&a["built_tier"]));
            ui.horizontal(|ui| {
                let (on, _) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::hover());
                if !gone {
                    // The heart of a machine glows twice and rests, like the one in the world.
                    fine::glow(
                        ui.painter(),
                        on.center(),
                        Vec2::splat(34.0),
                        EMBER.gamma_multiply(0.15 + 0.35 * beat(ui.input(|i| i.time))),
                    );
                }
                kit.draw_icon(
                    ui.painter(),
                    &format!("item.{key}"),
                    on,
                    Color32::from_white_alpha(if gone { 90 } else { 255 }),
                );
                let (key, colour) = if gone { ("machine.key_part_gone", BAD) } else { ("machine.key_part_in", SOFT) };
                kit.text(ui, w.with(key, &[("part", &name)]), SMALL, colour, Weight::Regular);
            });
            if gone {
                kit.text(
                    ui,
                    w.with("machine.key_part_need", &[("part", &name), ("built", &built)]),
                    SMALL,
                    SOFT,
                    Weight::Regular,
                );
                let have = num(&a["key_part_have"]);
                kit.price_line(ui, &json!({"item": key, "need": 1, "have": have}));
                let wide = ui.available_width() - 8.0;
                if kit
                    .button(ui, &kit.say("machine.key_part_place"), Kind::Main, have >= 1.0, vec2(wide, 38.0))
                    .clicked()
                {
                    next = self.wish(json!({"do": "place_key_part"}));
                }
                return next;
            }
        }
        let up = &a["next_tier"];
        if up.is_null() {
            kit.text(ui, kit.say("machine.no_next_tier"), SMALL, SOFT, Weight::Regular);
            return next;
        }
        kit.text(ui, w.with("machine.next_tier", &[("name", text_of(&up["name"]))]), SMALL, SOFT, Weight::Regular);
        let (good, bad) = effects(kit, &json!({"speed_pct": up["speed_pct"], "power_pct": up["power_pct"]}));
        let comma = kit.say("machine.comma");
        for (l, key, colour) in [(good, "machine.gain_line", NAME), (bad, "machine.price_line", BAD)] {
            if !l.is_empty() {
                kit.text(ui, w.with(key, &[("list", &l.join(&comma))]), SMALL, colour, Weight::Regular);
            }
        }
        for c in list(&up["cost"]) {
            kit.price_line(ui, c);
        }
        ui.add_space(2.0);
        let wide = ui.available_width() - 8.0;
        if kit.button(ui, &kit.say("machine.upgrade"), Kind::Main, yes(&up["can_pay"]), vec2(wide, 38.0)).clicked() {
            next = self.wish(json!({"do": "upgrade"}));
        }
        next
    }

    fn picker(&mut self, ui: &mut Ui, kit: &Kit, a: &Value, slot: &str, mut place: Rect) -> Next {
        let Some(s) = list(&a["slots"]).iter().find(|s| s["slot"] == slot) else {
            self.picking = None;
            return Next::Stay;
        };
        let head = cut_top(&mut place, 44.0);
        let words = kit.say(&format!("machine.choose.{}", kind_of(slot)));
        m::fitted(ui.painter(), head.min, head.width() - 80.0, &words, m::NAME, m::BONE, Weight::Title);
        let at = pos2(head.right() - 50.0, head.top() + 4.0);
        if m::word_button(ui, kit, at, &kit.say("machine.back"), m::ITEM, false, true).clicked() {
            self.picking = None;
        }
        let fitted = text_of(&s["part"]);
        let name = |c: &Value| kit.words.name("item", text_of(&c["part"]));
        let mut choices: Vec<&Value> = list(&s["choices"]).iter().collect();
        choices.sort_by_key(|c| {
            let rank = if c["part"] == fitted {
                0
            } else if num(&c["have"]) > 0.0 {
                1
            } else if yes(&c["known"]) {
                2
            } else {
                3
            };
            (rank, name(c))
        });
        let mut next = Next::Stay;
        const TALL: f32 = 96.0;
        scrolled(ui, place, "picker", |ui| {
            let size = vec2(place.width() - 14.0, choices.len() as f32 * (TALL + 10.0));
            let all = ui.allocate_exact_size(size, Sense::hover()).0;
            for (i, c) in choices.iter().enumerate() {
                let step = vec2(0.0, i as f32 * (TALL + 10.0));
                let on = Rect::from_min_size(all.min + step, vec2(size.x, TALL));
                if let Some(part) = part_card(ui, kit, c, on, fitted) {
                    next = self.wish(json!({"do": "place_part", "slot": slot, "part": part}));
                }
            }
        });
        if next != Next::Stay {
            self.picking = None;
        }
        next
    }
}

/// One line of the market with its two buttons. Returns how much to sell or buy.
/// What the river gives a water wheel, and by whose dams.
fn river(w: &crate::words::Words, river: &Value) -> Vec<(String, Color32)> {
    let n = |v: &Value| w.number(num(v), 0);
    let percent = num(&river["percent"]);
    let colour = if percent < 90.0 { BAD } else { TEXT };
    let mut all = vec![(w.with("machine.river", &[("n", &n(&river["percent"]))]), colour)];
    for dam in list(&river["dams"]) {
        let kind = if dam["helps"] == true { "machine.river.helps" } else { "machine.river.takes" };
        let key = if dam["own"] == true { format!("{kind}_own") } else { kind.to_owned() };
        let team = num(&dam["team"]).to_string();
        all.push((w.with(&key, &[("team", &team), ("n", &n(&dam["percent"]))]), SOFT));
    }
    all
}

fn deal(ui: &mut Ui, kit: &Kit, side: &str, row: &Value, coins: f64) -> Option<f64> {
    let item = text_of(&row["item"]);
    let name = kit.words.name("item", item);
    let selling = side == "sell";
    let (most, each) = if selling {
        (num(&row["have"]), num(&row["price"]))
    } else {
        let price = num(&row["price"]);
        ((coins / price).floor().min(num(&row["left"])), price)
    };
    let number = |n: f64| kit.words.number(n, 0);
    let count = number(if selling { num(&row["have"]) } else { num(&row["left"]) });
    // Sale prices move in steps of a hundredth of the value.
    let price = kit.words.number(each, if selling && each.fract() != 0.0 { 1 } else { 0 });
    let moving = if row["percent"].is_null() { "" } else { "_moving" };
    let percent = number(num(&row["percent"]));
    // A sale is paid at the price of the next piece or less, for the price only falls while one sells.
    let pay = number((most.min(100.0) * each).ceil());
    let lot = number(most.min(100.0));
    let about = kit.words.with(
        &format!("machine.market.{side}_line{moving}"),
        &[("n", &count), ("price", &price), ("percent", &percent), ("lot", &lot), ("pay", &pay)],
    );
    let mut chosen = None;
    let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, 52.0), Sense::hover());
    let p = ui.painter().clone();
    kit.look.plate(&p, "card", on.expand(1.0));
    let icon = Rect::from_center_size(pos2(on.left() + 26.0, on.center().y), Vec2::splat(36.0));
    kit.draw_icon(&p, &format!("item.{item}"), icon, Color32::WHITE);
    let x = on.left() + 52.0;
    let wide = on.right() - x - 196.0;
    kit.write_in(&p, pos2(x, on.top() + 8.0), wide, &name, BODY, TEXT, Weight::Bold);
    kit.write_in(&p, pos2(x, on.top() + 29.0), wide, &about, SMALL, SOFT, Weight::Regular);
    // One, or a whole load: a hundred at most.
    let load = most.min(100.0);
    for (n, (key, amount)) in [("one", 1.0), ("many", load)].into_iter().enumerate() {
        // With one to deal in, the second button would only say the same again.
        if key == "many" && load <= 1.0 {
            continue;
        }
        let label = kit.words.with(&format!("machine.market.{side}_{key}"), &[("n", &number(amount.max(1.0)))]);
        let place = Rect::from_min_size(pos2(on.right() - 190.0 + n as f32 * 94.0, on.top() + 10.0), vec2(88.0, 32.0));
        let can = most >= 1.0;
        let button = kit.button_at(ui, place, &label, Kind::Plain, can);
        kit.speak(&button, &format!("{label} {name}"), can);
        if button.clicked() {
            chosen = Some(amount);
        }
    }
    ui.add_space(6.0);
    chosen
}

/// One part to choose: its picture, what it gives and what it takes. Returns what comes into the slot when its button is
/// pressed.
fn part_card(ui: &mut Ui, kit: &Kit, c: &Value, on: Rect, fitted: &str) -> Option<String> {
    let (part, have, known) = (text_of(&c["part"]), num(&c["have"]), yes(&c["known"]));
    let here = part == fitted;
    let p = ui.painter().clone();
    let picture = Rect::from_min_size(on.min + vec2(0.0, 6.0), Vec2::splat(76.0));
    let can = here || have >= 1.0;
    let tint = if can { Color32::WHITE } else { Color32::from_gray(if known { 110 } else { 60 }) };
    kit.draw_icon(&p, &format!("item.{part}"), picture, tint);
    if have > 0.0 {
        let amount = kit.words.number(have, 0);
        let at = picture.right_bottom() - vec2(0.0, 16.0);
        m::words(&p, at, Align::Max, &amount, m::SENTENCE, m::BONE, Weight::Title, true);
    }
    let left = picture.right() + 16.0;
    let key = match (here, fitted.is_empty()) {
        (true, _) => "machine.take_out",
        (_, true) => "machine.put_in",
        _ => "machine.swap_in",
    };
    let words = kit.say(key);
    let long = p.layout_no_wrap(words.clone(), Weight::Title.font(m::ITEM), m::BONE).size().x;
    let at = pos2(on.right() - long, on.top() + 8.0);
    let pressed = ui.push_id(part, |ui| m::word_button(ui, kit, at, &words, m::ITEM, false, can).clicked()).inner;
    let name = kit.words.name("item", part);
    let ink = if can { m::BONE } else { m::DIM };
    m::fitted(&p, pos2(left, on.top() + 8.0), at.x - left - 14.0, &name, m::ITEM, ink, Weight::Title);
    let (good, bad) = effects(kit, &c["effects"]);
    let mut y = on.top() + 34.0;
    for (lines, colour) in [(good, NAME), (bad, BAD)] {
        if !lines.is_empty() {
            let words = lines.join(&kit.say("machine.comma"));
            y += m::wrapped(&p, pos2(left, y), on.right() - left, &words, m::SENTENCE, colour, Weight::Medium, false)
                .height();
        }
    }
    let wish = if here { String::new() } else { part.to_owned() };
    pressed.then_some(wish)
}

/// What was pressed first: `new` if it is anything.
fn first(new: Next, old: Next) -> Next {
    if new == Next::Stay {
        old
    } else {
        new
    }
}

/// One of the goods of a machine: how much of it there was a minute of how much there could be, and that as a line.
fn flowing(ui: &mut Ui, kit: &Kit, good: &Value) {
    let item = text_of(&good["item"]);
    let (on, r) = ui.allocate_exact_size(vec2(ui.available_width() - 10.0, 48.0), Sense::hover());
    let p = ui.painter();
    kit.draw_icon(p, &format!("item.{item}"), Rect::from_min_size(on.min, Vec2::splat(38.0)), Color32::WHITE);
    let rated = num(&good["rated"]);
    let all = kit.words.per_min(item, rated);
    let measured = good["measured"].as_f64();
    let words = match measured {
        Some(n) => kit.words.with("machine.flow.of", &[("n", &kit.words.per_min(item, n)), ("all", &all)]),
        None => all,
    };
    let (left, right) = (on.left() + 48.0, on.right());
    let top = on.top() + 7.0;
    let number = m::words(p, pos2(right, top), Align::Max, &words, m::SENTENCE, m::BONE, Weight::Title, false);
    let name = kit.words.name("item", item);
    m::fitted(p, pos2(left, top), number.left() - left - 8.0, &name, m::SENTENCE, m::DIM, Weight::Medium);
    let from = pos2(left, on.top() + 33.0);
    m::rule(p, from, right - left, 0.3, false);
    if let Some(n) = measured {
        m::lit_line(p, from, pos2(right, from.y), 2.0, (n / rated.max(1e-6)).clamp(0.0, 1.0) as f32);
    }
    kit.speak(&r, &format!("{name}: {words}"), true);
}

fn percent(kit: &Kit, n: f64) -> String {
    kit.words.with("machine.percent", &[("n", &kit.words.number(n, 0))])
}

fn tier(kit: &Kit, n: f64) -> String {
    kit.words.with("machine.tier", &[("n", &kit.words.number(n + 1.0, 0))])
}

fn spoken(kit: &Kit, amounts: &Value) -> String {
    let one = |a: &Value| {
        let item = text_of(&a["item"]);
        kit.words.with(
            "machine.spoken",
            &[("item", &kit.words.name("item", item)), ("amount", &kit.words.per_min(item, num(&a["per_min"])))],
        )
    };
    list(amounts).iter().map(one).collect::<Vec<_>>().join(&kit.say("machine.comma"))
}

/// Two beats and a rest, between 0 and 1.
fn beat(time: f64) -> f32 {
    let t = (time % 1.7) as f32;
    let one = |at: f32| (1.0 - ((t - at) / 0.17).abs()).max(0.0);
    one(0.17).max(one(0.5) * 0.7)
}

/// What a part gives and what it takes, in words.
/// The goods that the parts in the slots of this machine use up.
fn eats(a: &Value) -> impl Iterator<Item = &Value> {
    let inside = |s: &'_ Value| list(&s["choices"]).iter().position(|c| c["part"] == s["part"]);
    let parts = list(&a["slots"]).iter().filter_map(move |s| Some(&list(&s["choices"])[inside(s)?]));
    parts.flat_map(|c| list(&c["effects"]["supply"])).map(|eaten| &eaten["item"])
}

/// Whether a slot for a spring is open and empty.
fn can_be_wound(a: &Value) -> bool {
    list(&a["slots"])
        .iter()
        .any(|s| kind_of(text_of(&s["slot"])) == "boost" && yes(&s["open"]) && text_of(&s["part"]).is_empty())
}

/// `boost1` to `boost3` are three slots of one kind.
fn kind_of(slot: &str) -> &str {
    slot.trim_end_matches(|c: char| c.is_ascii_digit())
}

/// The ground of a bed: how strong it is, what the crop takes from it and leaves, and what stands beside it.
fn ground(ui: &mut Ui, kit: &Kit, f: &Value) {
    let w = &kit.words;
    kit.heading(ui, &kit.say("field.ground"));
    ui.add_space(4.0);
    for (strength, part) in ["leaf", "root", "bloom"].iter().zip(list(&f["soil"])) {
        let (place, _) = ui.allocate_exact_size(vec2(ui.available_width() - 12.0, 40.0), Sense::hover());
        let (p, part) = (ui.painter(), num(part));
        let (sign, tint) = match () {
            () if f["draws"] == *strength => ("field.draws", SOFT),
            () if f["gives"] == *strength => ("field.gives", GOOD),
            () => ("", SOFT),
        };
        kit.write(p, place.min, Align2::LEFT_TOP, &kit.say(&format!("field.{strength}")), BODY, TEXT, Weight::Bold);
        let right = place.right_top();
        let mut words = percent(kit, part);
        if !sign.is_empty() {
            words = format!("{}  ·  {words}", kit.say(sign));
        }
        kit.write(p, right, Align2::RIGHT_TOP, &words, SMALL, tint, Weight::Regular);
        let track = Rect::from_min_max(pos2(place.left(), place.top() + 24.0), pos2(right.x, place.top() + 34.0));
        kit.bar(p, track, part as f32 / 100.0, if part < 35.0 { BAD } else { GOOD });
    }
    let crop = text_of(&f["crop"]);
    let mut lines = vec![];
    if !crop.is_empty() {
        let pace = percent(kit, num(&f["pace_pct"]));
        lines.push(w.with("field.pace", &[("crop", &w.name("item", crop)), ("pct", &pace)]));
    }
    let best = text_of(&f["best"]);
    if best != crop && !best.is_empty() {
        lines.push(w.with("field.best", &[("crop", &w.name("item", best))]));
    }
    // Two percent less loss for each step of hardiness.
    for (trait_, times) in [("bounty", 1.0), ("hardy", 2.0)] {
        if num(&f[trait_]) > 0.0 {
            let n = percent(kit, num(&f[trait_]) * times);
            lines.push(w.with(&format!("field.{trait_}"), &[("n", &n)]));
        }
    }
    let [beds, pens] = ["beds", "pens"].map(|k| w.number(num(&f[k]), 0));
    let alone = num(&f["beds"]) + num(&f["pens"]) == 0.0;
    lines.push(w.with(if alone { "field.alone" } else { "field.beside" }, &[("beds", &beds), ("pens", &pens)]));
    for line in lines {
        kit.text(ui, line, SMALL, SOFT, Weight::Regular);
    }
}

fn effects(kit: &Kit, effects: &Value) -> (Vec<String>, Vec<String>) {
    let w = &kit.words;
    let (mut good, mut bad) = (vec![], vec![]);
    let change = |what: &str, pct: f64| {
        let key = if pct >= 100.0 { "machine.more" } else { "machine.less" };
        let by = w.with(key, &[("n", &w.number((pct - 100.0).abs(), 0))]);
        w.with(&format!("machine.effect.{what}"), &[("change", &by)])
    };
    for (what, value) in effects.as_object().into_iter().flatten() {
        match what.as_str() {
            "speed_pct" | "output_pct" | "fuel_time_pct" | "buffer_pct" | "key_part_pull_pct" => {
                if num(value) >= 100.0 { &mut good } else { &mut bad }.push(change(what, num(value)));
            }
            "power_pct" | "by_product_pct" => {
                if num(value) < 100.0 { &mut good } else { &mut bad }.push(change(what, num(value)));
            }
            "free_run_every" => good.push(w.with("machine.effect.free_run_every", &[("n", &w.number(num(value), 0))])),
            "bell" => good.push(w.say("machine.effect.bell")),
            "top_speed_pct" => good.push(w.with("machine.effect.top_speed_pct", &[("n", &w.number(num(value), 0))])),
            "max_setting_pct" => {
                bad.push(w.with("machine.effect.max_setting_pct", &[("at", &percent(kit, num(value)))]))
            }
            "supply" => bad.push(w.with("machine.effect.supply", &[("what", &spoken(kit, value))])),
            _ => {}
        }
    }
    // A part whose only gift is more left-overs is chosen for them.
    let left_over = num(&effects["by_product_pct"]);
    if good.is_empty() && left_over > 100.0 {
        let gift = change("by_product_pct", left_over);
        bad.retain(|b| *b != gift);
        good.push(gift);
    }
    (good, bad)
}

/// One of several words side by side, with its place in a row that wraps. Says whether it was pressed.
fn choice(ui: &mut Ui, kit: &Kit, words: &str, size: f32, chosen: bool) -> bool {
    let weight = if size >= m::ITEM { Weight::Title } else { Weight::Medium };
    let wide = ui.painter().layout_no_wrap(words.to_owned(), weight.font(size), m::BONE).size().x;
    let (place, _) = ui.allocate_exact_size(vec2(wide + 18.0, size + 14.0), Sense::hover());
    m::word_button(ui, kit, place.min, words, size, chosen, true).clicked()
}

/// Something that a rope can be tied to, on one line: a rope drawn in front of it when it is
/// tied, and what a press does at the right. Says whether it was pressed.
fn rope(ui: &mut Ui, kit: &Kit, row: &Value) -> bool {
    let tied = yes(&row["tied"]);
    let name = super::glance::placed(kit, row);
    let does = kit.say(if tied { "machine.signal.cut" } else { "machine.signal.tie" });
    let (place, r) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, 40.0), Sense::click());
    let near = r.hovered() || r.has_focus();
    let p = ui.painter();
    let y = place.center().y;
    let (from, to) = (pos2(place.left() + 1.0, y), pos2(place.left() + 34.0, y));
    let ink = m::faded(m::BONE, if tied { 1.0 } else { 0.25 });
    m::line(p, from, to, if tied { 3.0 } else { 1.0 }, ink, false);
    for x in [from.x, to.x] {
        m::line(p, pos2(x, y - 5.0), pos2(x, y + 5.0), 1.0, ink, false);
    }
    let action = if near { m::BONE } else { m::FAINT };
    let at = pos2(place.right(), place.top() + 9.0);
    let taken = m::words(p, at, Align::Max, &does, m::SENTENCE, action, Weight::Medium, false).width();
    let colour = if tied || near { m::BONE } else { m::DIM };
    let at = pos2(place.left() + 48.0, place.top() + 9.0);
    m::fitted(p, at, place.width() - 62.0 - taken, &name, m::SENTENCE, colour, Weight::Regular);
    let under = m::faded(m::BONE, if near { 0.8 } else { 0.18 });
    m::line(p, place.left_bottom(), place.right_bottom(), 1.0, under, false);
    kit.speak(&r, &format!("{does}: {name}"), true);
    r.clicked()
}

#[cfg(test)]
mod tests {
    use super::river;
    use crate::words::Words;
    use serde_json::json;

    #[test]
    fn a_wheel_tells_what_the_river_gives_it_and_why() {
        let w = Words::new(json!({"texts": {}}));
        let said = |v| river(&w, &v).into_iter().map(|l| l.0).collect::<Vec<_>>();
        assert_eq!(said(json!({"percent": 100, "dams": []})), ["The river gives 100% here"]);
        let dams = json!([{"team": 1, "own": false, "helps": false, "percent": 60}, {"team": 0, "own": true, "helps": true, "percent": 30}]);
        assert_eq!(
            said(json!({"percent": 52, "dams": dams})),
            [
                "The river gives 52% here",
                "Team 1's dam upstream holds back 60%",
                "It stands in the pond of your dam: 30% more"
            ]
        );
    }
}
