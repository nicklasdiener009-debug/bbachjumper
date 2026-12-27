//! One machine: what it does now, what goes in and comes out, its recipe, speed, parts and
//! tier. Extractors and engines use the same window without the parts they don't have.

use super::{gate, glance};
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
const LIST: f32 = 316.0;
const SIDE: f32 = 306.0;
/// Narrower than this, with large letters, the lists at the sides give way.
const WIDE: f32 = 1100.0;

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
    crafting: super::bag::Crafting,
}

/// The sign and the colour of a state; the words are in machine.json.
fn sign(state: &str) -> (&'static str, Color32) {
    match state {
        "waiting" | "pump_waiting" => ("ui.clock", SOFT),
        "pump_slowed" => ("ui.power", SOFT),
        "blocked" | "pump_blocked" => ("ui.warning", BAD),
        "no_power" => ("ui.power", BAD),
        "pin_broken" => ("ui.warning", BAD),
        "off" => ("ui.minus", SOFT),
        "no_recipe" => ("ui.hammer", SOFT),
        _ => ("ui.tick", GOLD),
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

    pub fn refresh(&mut self, door: &dyn Door) {
        self.about = door.ask(&json!({"ask": "machine", "entity": self.entity}));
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
        let crafts = a["kind"] == "crafter";
        let speeds = list(&a["speeds"]).len();
        let size = match (crafts, speeds) {
            (true, _) => vec2(1240.0, 690.0),
            (_, 0..=1) => vec2(1000.0, 500.0),
            _ => vec2(1000.0, if a["next_tier"].is_null() { 610.0 } else { 690.0 }),
        };
        // The market is two long lists.
        let size = if a["market"].is_null() { size } else { vec2(1100.0, 690.0) };
        let mut title = kit.words.name("machine", id);
        let craft = text_of(&a["craft"]);
        if !craft.is_empty() {
            let guild = kit.words.name("guild", craft);
            title = kit.words.with("guild.craft", &[("machine", &title), ("guild", &guild)]);
        }
        let more = if text_of(&a["kind"]) == "generator" { "machine.aid_output" } else { "machine.aid_speed" };
        for (key, words) in [("aid_speed", more), ("aid_force", "machine.aid_force")] {
            if num(&a[key]) > 0.0 {
                title = kit.words.with(words, &[("machine", &title), ("n", &kit.words.number(num(&a[key]), 0))]);
            }
        }
        if let Some(share) = record.uptime([self.entity]) {
            title = kit.words.with("machine.uptime", &[("machine", &title), ("n", &share.to_string())]);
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
            let screen = ui.ctx().content_rect();
            let at = pos2(screen.left() + m::MARGIN + 130.0, screen.bottom() - 65.0);
            if m::word_button(ui, kit, at, &kit.say("craft.everything"), m::SENTENCE, false, true).clicked() {
                return Next::Open(crate::Screen::Craft);
            }
            return done.next.unwrap_or(if done.close { Next::Close } else { Next::Stay });
        }
        // A station keeps the look of its bench on both sides.
        let (mut room, closed) = if hand.is_empty() {
            let w = kit.window(ui, &title, size);
            (w.room, w.closed)
        } else {
            let (room, closed, side) = m::page(ui, kit, &title, 1, &names);
            if let Some(n) = side {
                self.hand = Some(n == 0);
            }
            (room, closed)
        };
        let mut next = if closed { Next::Close } else { Next::Stay };
        let mut say = |n: Next| {
            if n != Next::Stay {
                next = n;
            }
        };
        say(self.state(ui, kit, &a, cut_top(&mut room, 74.0)));
        if !a["river"].is_null() {
            let lines = river(&kit.words, &a["river"]);
            let place = cut_top(&mut room, 24.0 * lines.len() as f32 + 8.0);
            for (n, (words, colour)) in lines.iter().enumerate() {
                let at = place.min + vec2(0.0, 24.0 * n as f32);
                kit.write_in(ui.painter(), at, place.width(), words, BODY, *colour, Weight::Regular);
            }
        }
        if let Some(slot) = self.picking.clone() {
            say(self.picker(ui, kit, &a, &slot, room));
            return next;
        }
        if !a["market"].is_null() {
            say(self.market(ui, kit, &a["market"], room));
            return next;
        }
        let give = if crafts && room.width() < WIDE { 50.0 } else { 0.0 };
        let side = cut_right(&mut room, SIDE - give);
        if !list(&a["choices"]).is_empty() {
            let left = if a["now"].is_null() { room } else { cut_left(&mut room, LIST - give) };
            say(self.recipes(ui, kit, &a, left));
        }
        if !a["now"].is_null() {
            if speeds > 1 {
                let foot = cut_bottom(&mut room, 184.0);
                say(self.speed(ui, kit, &a, foot));
            }
            say(self.run(ui, kit, &a, room));
        }
        say(self.parts(ui, kit, &a, side));
        next
    }

    fn state(&self, ui: &mut Ui, kit: &Kit, a: &Value, place: Rect) -> Next {
        let state = match text_of(&a["state"]) {
            "" => "working",
            s => s,
        };
        let (icon, tint) = sign(state);
        let p = ui.painter().clone();
        kit.look.plate(&p, "card", place.expand(3.0));
        let lamp = place.left_center() + vec2(44.0, 0.0);
        fine::glow(&p, lamp, Vec2::splat(54.0), tint.gamma_multiply(0.22));
        kit.draw_icon(&p, icon, Rect::from_center_size(lamp, Vec2::splat(30.0)), Color32::WHITE);
        let item = text_of(&a["about"]);
        let any = if item.is_empty() && matches!(state, "waiting" | "blocked") { ".any" } else { "" };
        let name = kit.words.name("item", item);
        let words = |more: &str| kit.words.with(&format!("machine.state.{state}{any}{more}"), &[("item", &name)]);
        let switch = Rect::from_center_size(place.right_center() - vec2(70.0, 0.0), vec2(112.0, 38.0));
        let left = place.left() + 88.0;
        // Saddlebags say what the horse was bred to instead.
        let horse = &a["horse"];
        let bred = (!horse.is_null()).then(|| {
            let [pace, hardy, load] = ["pace", "hardy", "load"].map(|t| percent(kit, num(&horse[t])));
            let key = if yes(&horse["young"]) { "machine.foal" } else { "machine.horse" };
            kit.words.with(key, &[("pace", &pace), ("hardy", &hardy), ("load", &load)])
        });
        kit.write_in(&p, pos2(left, place.top() + 9.0), 480.0, &words(""), 27.0, TEXT, Weight::Bold);
        let because = glance::because(kit, &a["why"]);
        // An oven that is warm, or a part that got nothing to eat, says why the pace is what it is.
        let hungry = text_of(&a["hungry"]);
        let care = if !hungry.is_empty() {
            Some(kit.words.with("machine.hungry", &[("item", &kit.words.name("item", hungry))]))
        } else {
            a["warm_pct"].as_f64().map(|n| kit.words.with("machine.warm", &[("n", &percent(kit, n))]))
        };
        kit.write_in(
            &p,
            pos2(left, place.top() + 42.0),
            switch.left() - left - 190.0,
            &match text_of(&a["season"]["season"]) {
                _ if bred.is_some() => bred.unwrap_or_default(),
                // Where the trouble begins says more than that there is some.
                _ if !because.is_empty() => because,
                _ if yes(&a["wound"]) => kit.say("machine.wound"),
                _ if state == "working" && care.is_some() => care.unwrap_or_default(),
                // While all is well, what the season does is the thing to know.
                season if state == "working" && !season.is_empty() => {
                    let season = kit.say(&format!("season.{season}"));
                    let pct = format!("{} %", kit.words.number(num(&a["season"]["pct"]), 0));
                    kit.words.with("machine.season", &[("season", &season), ("pct", &pct)])
                }
                _ => match a["worked_pct"].as_f64() {
                    Some(n) => {
                        let share = kit.words.with("machine.worked", &[("n", &percent(kit, n))]);
                        format!("{}  ·  {share}", words(".more"))
                    }
                    None => words(".more"),
                },
            },
            BODY,
            SOFT,
            Weight::Regular,
        );
        if let Some(stored) = a["stored_pct"].as_f64() {
            let x = switch.left() - 156.0;
            kit.draw_icon(
                &p,
                "ui.power",
                Rect::from_center_size(pos2(x, place.center().y), Vec2::splat(38.0)),
                Color32::WHITE,
            );
            let at = pos2(x + 28.0, place.top() + 13.0);
            kit.write(&p, at, Align2::LEFT_TOP, &kit.say("machine.stored"), SMALL, SOFT, Weight::Regular);
            let at = pos2(x + 28.0, place.top() + 31.0);
            kit.write(&p, at, Align2::LEFT_TOP, &percent(kit, stored), BIG, TEXT, Weight::Bold);
        }
        let (gives, takes) = (num(&a["now"]["gives_kw"]), num(&a["now"]["power_kw"]));
        if gives > 0.0 || takes > 0.0 {
            let x = switch.left() - 156.0;
            kit.draw_icon(
                &p,
                "ui.power",
                Rect::from_center_size(pos2(x, place.center().y), Vec2::splat(38.0)),
                Color32::WHITE,
            );
            let (key, kw) = if gives > 0.0 { ("machine.gives", gives) } else { ("machine.takes", takes) };
            kit.write(
                &p,
                pos2(x + 28.0, place.top() + 13.0),
                Align2::LEFT_TOP,
                &kit.say(key),
                SMALL,
                SOFT,
                Weight::Regular,
            );
            kit.write(
                &p,
                pos2(x + 28.0, place.top() + 31.0),
                Align2::LEFT_TOP,
                &kit.words.force(kw),
                BIG,
                TEXT,
                Weight::Bold,
            );
        }
        if state == "pin_broken" {
            if kit.button_at(ui, switch, &kit.say("machine.reset_pin"), Kind::Main, true).clicked() {
                return self.wish(json!({"do": "reset_pin"}));
            }
            return Next::Stay;
        }
        let on = yes(&a["on"]);
        let (key, kind) = if on { ("machine.switch_off", Kind::Plain) } else { ("machine.switch_on", Kind::Main) };
        if kit.button_at(ui, switch, &kit.say(key), kind, true).clicked() {
            return self.wish(json!({"do": "set_switch", "on": !on}));
        }
        Next::Stay
    }

    fn recipes(&mut self, ui: &mut Ui, kit: &Kit, a: &Value, mut place: Rect) -> Next {
        let head = cut_top(&mut place, 30.0);
        // The name makes room for the words beside it.
        let p = ui.painter();
        let words = kit.say("machine.recipes");
        m::fitted(p, head.min, head.width() - 100.0, &words, m::ITEM, m::BONE, Weight::Fell);
        let under = head.left_bottom() - vec2(0.0, 2.0);
        m::rule(p, under, head.width() - 8.0, 1, -4.0, 0.45, false);
        let mut next = Next::Stay;
        // A loom holds several, in turn: choosing one of them again takes it out.
        let turns = a["turns"].as_u64().unwrap_or(0);
        if turns > 1 {
            let line = cut_top(&mut place, 22.0);
            inside(ui, line, "recipes turns", |ui| {
                ui.label(egui::RichText::new(kit.say("machine.turns")).size(BODY).color(TEXT));
            });
        }
        // Recipe and speed, carried from one machine of a kind to the next.
        let mine = (text_of(&a["machine"]).to_owned(), text_of(&a["work"]).to_owned(), num(&a["speed"]));
        let mut at = Rect::from_min_size(pos2(head.right() - 96.0, head.top() - 6.0), vec2(88.0, 28.0));
        if !mine.1.is_empty() && kit.button_at(ui, at, &kit.say("machine.copy"), Kind::Plain, true).clicked() {
            self.copied = Some(mine.clone());
        }
        at = at.translate(vec2(-96.0, 0.0));
        if let Some((_, recipe, speed)) =
            self.copied.as_ref().filter(|c| c.0 == mine.0 && (&c.1, c.2) != (&mine.1, mine.2))
        {
            if kit.button_at(ui, at, &kit.say("machine.paste"), Kind::Main, true).clicked() {
                next = self.wish(json!({"do": "set_like", "recipe": recipe, "speed": speed}));
            }
        }
        // Beside each other when nothing else stands in the middle.
        let columns = if place.width() > 640.0 { 2 } else { 1 };
        scrolled(ui, place, "recipes", |ui| {
            let wide = (place.width() - 26.0 - 12.0 * (columns - 1) as f32) / columns as f32;
            let choices = list(&a["choices"]);
            let rows = choices.len().div_ceil(columns);
            let all = ui.allocate_exact_size(vec2(place.width() - 14.0, rows as f32 * 70.0 + 4.0), Sense::hover()).0;
            for (i, c) in choices.iter().enumerate() {
                let id = text_of(&c["recipe"]);
                let held = list(&a["pattern"]).iter().any(|r| r == id);
                let chosen = a["work"] == id || held;
                let step = vec2((i % columns) as f32 * (wide + 12.0), (i / columns) as f32 * 70.0);
                let on = Rect::from_min_size(all.min + vec2(0.0, 1.0) + step, vec2(wide, 60.0));
                let name = kit.words.name("recipe", id);
                // It comes out right only in another country, or higher up.
                let elsewhere = yes(&c["elsewhere"]);
                let look = match (elsewhere, chosen) {
                    (true, _) => Card::Off,
                    (_, true) => Card::Chosen,
                    _ => Card::Plain,
                };
                let card = kit.card(ui, on, ui.scope_id().with(id), &name, look);
                if a["work"] == id && !self.seen {
                    card.scroll_to_me(Some(egui::Align::Center));
                }
                let p = ui.painter();
                let first = &c["outputs"][0];
                kit.draw_icon(
                    p,
                    &format!("item.{}", text_of(&first["item"])),
                    Rect::from_center_size(on.left_center() + vec2(29.0, 0.0), Vec2::splat(42.0)),
                    Color32::WHITE,
                );
                let mut room = wide - 66.0;
                if let Some(place) = kit.only_at(c) {
                    let colour = if elsewhere { BAD } else { SOFT };
                    let words = p.layout_no_wrap(place, Weight::Regular.font(SMALL), colour);
                    room -= words.size().x + 10.0;
                    p.galley(pos2(on.right() - 10.0 - words.size().x, on.top() + 9.0), words, colour);
                }
                kit.write_in(p, on.min + vec2(58.0, 7.0), room, &name, BODY, TEXT, Weight::Bold);
                let tight = list(&c["inputs"]).len() + list(&c["outputs"]).len() > 4;
                let mut at = on.min + vec2(if tight { 50.0 } else { 58.0 }, 31.0);
                for amount in list(&c["inputs"]) {
                    at.x += small_amount(kit, p, at, amount, tight);
                }
                let arrow = if tight { 10.0 } else { 14.0 };
                kit.arrow(p, at + vec2(arrow / 2.0, 11.0), arrow);
                at.x += arrow * 1.5;
                for amount in list(&c["outputs"]) {
                    at.x += small_amount(kit, p, at, amount, tight);
                }
                let tip = kit.words.with(
                    "machine.recipe_tip",
                    &[("inputs", &spoken(kit, &c["inputs"])), ("outputs", &spoken(kit, &c["outputs"]))],
                );
                if kit.tip(card, &tip).clicked() && !elsewhere && (held || !chosen) {
                    next = self.wish(json!({"do": "set_recipe", "recipe": id}));
                }
            }
        });
        self.seen = true;
        next
    }

    /// The amounts at the place where the lever stands, also while it moves.
    fn amounts<'a>(&self, a: &'a Value) -> &'a Value {
        self.lever.and_then(|i| list(&a["speeds"]).get(i)).unwrap_or(&a["now"])
    }

    fn run(&self, ui: &mut Ui, kit: &Kit, a: &Value, place: Rect) -> Next {
        let room = kit.hollow(ui.painter(), place);
        let p = ui.painter().clone();
        let kind = text_of(&a["kind"]);
        let work = text_of(&a["work"]);
        let named = kit.words.name(
            match kind {
                "extractor" => "resource",
                "generator" => "item",
                _ => "recipe",
            },
            work,
        );
        kit.write_in(
            &p,
            room.min,
            room.width(),
            &kit.words.with(&format!("machine.run.{kind}"), &[("name", &named)]),
            BIG,
            HEAD,
            Weight::Bold,
        );
        let about = kit.words.text("machine", text_of(&a["machine"]), "description");
        let galley = p.layout(about.to_owned(), Weight::Regular.font(SMALL), SOFT, room.width());
        // The goods and the dial come first when it is tight.
        let tight = room.height() < 240.0;
        let foot = room.bottom() - if tight { 0.0 } else { galley.size().y };
        if !tight {
            p.galley(pos2(room.left(), foot), galley, SOFT);
        }

        let now = self.amounts(a);
        let (inputs, outputs) = (list(&now["inputs"]), list(&now["outputs"]));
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
        let middle = pos2(
            room.center().x,
            (room.top() + if tight { 14.0 } else { 24.0 } + foot - if rest.is_empty() { 0.0 } else { 52.0 }) / 2.0,
        );
        let mut next = Next::Stay;
        // What comes in stands left of the dial, what goes out right of it.
        let reach = if tight { 84.0 } else { 94.0 };
        let wide = room.width() / 2.0 - reach;
        let mut side = |ui: &mut Ui, amounts: &[Value], x: f32, goes_in: bool| {
            let step = if amounts.len() > 3 { 58.0 } else { 68.0 };
            for (i, amount) in amounts.iter().enumerate() {
                let y = middle.y + (i as f32 - (amounts.len() as f32 - 1.0) / 2.0) * step;
                let n =
                    self.thing(ui, kit, a, amount, Rect::from_min_size(pos2(x, y - 29.0), vec2(wide, 58.0)), goes_in);
                if n != Next::Stay {
                    next = n;
                }
            }
        };
        side(ui, inputs, room.left(), true);
        side(ui, outputs, room.center().x + reach, false);
        if inputs.is_empty() && kind == "extractor" {
            let item = text_of(&outputs.first().unwrap_or(&Value::Null)["item"]).to_owned();
            let on = Rect::from_center_size(pos2(room.left() + 29.0, middle.y), Vec2::splat(52.0));
            kit.draw_icon(&p, &format!("item.{item}"), on, Color32::WHITE);
            two_lines(&p, pos2(on.right() + 10.0, middle.y), wide - 70.0, &named, &kit.say("machine.source"));
        }
        let gives = num(&a["now"]["gives_kw"]);
        if gives > 0.0 {
            let on = Rect::from_center_size(pos2(room.center().x + reach + 29.0, middle.y), Vec2::splat(52.0));
            kit.draw_icon(&p, "ui.power", on, Color32::WHITE);
            two_lines(
                &p,
                pos2(on.right() + 10.0, middle.y),
                wide - 70.0,
                &kit.say("machine.force"),
                &kit.words.force(gives),
            );
        }
        kit.arrow(&p, middle - vec2(reach - 18.0, 0.0), 20.0);
        kit.arrow(&p, middle + vec2(reach - 20.0, 0.0), 20.0);
        let working = a["state"] == "working" || text_of(&a["state"]).is_empty();
        let done = num(&a["done_pct"]);
        let seconds = a["seconds"].as_f64();
        let tint = sign(text_of(&a["state"])).1;
        if kind == "generator" {
            dial(ui, middle, reach, if working { 1.0 } else { 0.0 }, tint, working);
            kit.draw_icon(
                &p,
                &format!("machine.{}", text_of(&a["machine"])),
                Rect::from_center_size(middle, Vec2::splat(76.0)),
                Color32::WHITE,
            );
        } else {
            dial(ui, middle, reach, done as f32 / 100.0, tint, working);
            kit.write(&p, middle, Align2::CENTER_CENTER, &percent(kit, done), BIG, TEXT, Weight::Bold);
        }
        if let Some(s) = seconds.filter(|_| self.lever.is_none()) {
            let words = kit.words.with("machine.one_run", &[("n", &kit.words.number(s, 1))]);
            kit.write(&p, middle + vec2(0.0, reach - 22.0), Align2::CENTER_TOP, &words, SMALL, SOFT, Weight::Regular);
        }
        if !rest.is_empty() {
            let line = Rect::from_min_size(pos2(room.left(), foot - 52.0), vec2(room.width(), 46.0));
            let n = inside(ui, line, "also inside", |ui| {
                ui.horizontal_centered(|ui| {
                    kit.line(ui, kit.say("machine.also_inside"), SMALL, SOFT, Weight::Regular);
                    let mut next = Next::Stay;
                    for s in rest {
                        let item = text_of(&s["item"]);
                        let held = num(&s["amount"]);
                        let slot = kit.slot(ui, item, Some(held), 44.0, "slot");
                        if let Some(n) = self.move_goods(kit, slot, item, held, eaten(&s["item"])) {
                            next = n;
                        }
                    }
                    next
                })
                .inner
            });
            if n != Next::Stay {
                next = n;
            }
        }
        next
    }

    fn thing(&self, ui: &mut Ui, kit: &Kit, a: &Value, amount: &Value, place: Rect, goes_in: bool) -> Next {
        let item = text_of(&amount["item"]);
        let held = list(&a["holds"]).iter().filter(|s| s["item"] == item).map(|s| num(&s["amount"])).sum();
        let stuck = a["about"] == item && a["state"] == if goes_in { "waiting" } else { "blocked" };
        let slot = inside(ui, Rect::from_min_size(place.min, Vec2::splat(58.0)), &format!("{item}{goes_in}"), |ui| {
            kit.slot(ui, item, Some(held), 58.0, if stuck { "slot_bad" } else { "slot" })
        });
        let p = ui.painter();
        let left = pos2(place.left() + 68.0, place.center().y - if stuck { 9.0 } else { 0.0 });
        let end = two_lines(
            p,
            left,
            place.width() - 70.0,
            &kit.words.name("item", item),
            &kit.words.per_min(item, num(&amount["per_min"])),
        );
        if stuck {
            let words = kit.say(if goes_in { "machine.missing" } else { "machine.full" });
            kit.write(p, pos2(left.x, end), Align2::LEFT_TOP, &words, SMALL, BAD, Weight::Bold);
        }
        self.move_goods(kit, slot, item, held, goes_in).unwrap_or(Next::Stay)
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

    fn speed(&mut self, ui: &mut Ui, kit: &Kit, a: &Value, place: Rect) -> Next {
        let room = kit.hollow(ui.painter(), place);
        let speeds = list(&a["speeds"]);
        let speed = |i: usize| num(&speeds[i]["speed"]);
        let nearest = |to: f64| {
            (0..speeds.len()).min_by(|x, y| (speed(*x) - to).abs().total_cmp(&(speed(*y) - to).abs())).unwrap_or(0)
        };
        let kept = nearest(num(&a["speed"]));
        let usual = nearest(USUAL);
        let here = self.lever.unwrap_or(kept);
        let p = ui.painter().clone();
        kit.write(&p, room.min, Align2::LEFT_TOP, &kit.say("machine.speed"), BIG, HEAD, Weight::Bold);
        kit.write(
            &p,
            room.right_top() - vec2(0.0, 5.0),
            Align2::RIGHT_TOP,
            &percent(kit, speed(here)),
            30.0,
            TEXT,
            Weight::Bold,
        );

        let track = Rect::from_min_max(
            pos2(room.left() + 12.0, room.top() + 45.0),
            pos2(room.right() - 12.0, room.top() + 59.0),
        );
        let (low, high) = (speed(0), speed(speeds.len() - 1));
        let x_of = |s: f64| track.left() + track.width() * ((s - low) / (high - low)) as f32;
        let lever = ui.interact(track.expand2(vec2(12.0, 14.0)), ui.scope_id().with("lever"), Sense::click_and_drag());
        kit.speak(&lever, "speed", true);
        let part = |s: f64| ((s - low) / (high - low)) as f32;
        fine::marks(&p, pos2(track.left(), track.bottom()), track.width(), track.width() / 45.0, 5);
        let near = lever.hovered() || lever.has_focus() || lever.is_pointer_button_down_on();
        fine::lever(&p, track, part(speed(here)), part(speed(usual)), near);
        for s in [25.0, 50.0, 100.0, 150.0, 200.0, 250.0] {
            if s < low - 0.1 || s > high + 0.1 {
                continue;
            }
            let strong = s == USUAL;
            let (colour, weight) = if strong { (TEXT, Weight::Bold) } else { (SOFT, Weight::Regular) };
            kit.write(
                &p,
                pos2(x_of(s), track.bottom() + 11.0),
                Align2::CENTER_TOP,
                &percent(kit, s),
                SMALL,
                colour,
                weight,
            );
        }
        let usual_now = &speeds[usual];
        let shown = &speeds[here];
        let mut at = pos2(room.left(), track.bottom() + 36.0);
        let at_usual =
            |value: String| kit.words.with("machine.at_usual", &[("value", &value), ("at", &percent(kit, USUAL))]);
        // Says where it ends, so that long amounts push the next one along.
        let compare = |at: egui::Pos2, icon: &str, value: String, before: String| {
            kit.draw_icon(&p, icon, Rect::from_min_size(at, Vec2::splat(34.0)), Color32::WHITE);
            let wide = kit.write(&p, at + vec2(43.0, 17.0), Align2::LEFT_CENTER, &value, BIG, TEXT, Weight::Bold);
            let mut end = at.x + 43.0 + wide;
            if room.width() > 480.0 {
                let beside = at + vec2(53.0 + wide, 18.0);
                let words = at_usual(before);
                end = beside.x + kit.write(&p, beside, Align2::LEFT_CENTER, &words, SMALL, SOFT, Weight::Regular);
            }
            end
        };
        if let Some(out) = list(&shown["outputs"]).first() {
            let item = text_of(&out["item"]);
            let end = compare(
                at,
                &format!("item.{item}"),
                kit.words.per_min(item, num(&out["per_min"])),
                kit.words.per_min(item, num(&usual_now["outputs"][0]["per_min"])),
            );
            at.x = (at.x + room.width() / 2.0).max(end + 16.0);
        }
        compare(at, "ui.power", kit.words.force(num(&shown["power_kw"])), kit.words.force(num(&usual_now["power_kw"])));
        let extra = num(&shown["power_kw"]) - num(&usual_now["power_kw"]);
        let (key, icon, colour) = match here.cmp(&usual) {
            std::cmp::Ordering::Greater => ("machine.speed_above", "ui.warning", BAD),
            std::cmp::Ordering::Less => ("machine.speed_below", "ui.tick", SOFT),
            // The way to more is easy to miss among the parts.
            std::cmp::Ordering::Equal if high <= USUAL && can_be_wound(a) => ("machine.speed_wind", "ui.tick", SOFT),
            std::cmp::Ordering::Equal => ("machine.speed_usual", "ui.tick", SOFT),
        };
        let line = pos2(room.left(), room.bottom() - 9.0);
        kit.draw_icon(&p, icon, Rect::from_center_size(line + vec2(10.0, 0.0), Vec2::splat(20.0)), Color32::WHITE);
        kit.write(
            &p,
            line + vec2(27.0, 0.0),
            Align2::LEFT_CENTER,
            &kit.words.with(key, &[("force", &kit.words.force(extra.abs()))]),
            SMALL,
            colour,
            Weight::Regular,
        );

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

    /// A clutch: open or close the line, and when it opens by itself.
    fn clutch(&self, ui: &mut Ui, kit: &Kit, a: &Value) -> Next {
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
        next
    }

    /// A pump: whether it runs, what it could do, and what it lacks for that.
    fn pump(&self, ui: &mut Ui, kit: &Kit, a: &Value) -> Next {
        let w = kit.window(ui, &kit.words.name("transport", text_of(&a["machine"])), vec2(1000.0, 330.0));
        let mut room = w.room;
        let next = self.state(ui, kit, a, cut_top(&mut room, 74.0));
        cut_top(&mut room, 20.0);
        let (pump, words) = (&a["pump"], &kit.words);
        let n = |what: &str| words.number(num(&pump[what]), 1);
        let most = words.with("machine.pump.most", &[("m", &n("lifts_m")), ("litres", &n("litres_per_min"))]);
        let force = words.with("machine.pump.force", &[("pct", &n("force_pct"))]);
        for line in [most, force] {
            let row = cut_top(&mut room, 56.0);
            kit.write_in(ui.painter(), row.min, row.width(), &line, BODY, SOFT, Weight::Regular);
        }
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
        m::words(p, says.min, Align::Min, &words, m::PLACE, m::BONE, Weight::Fell, false);
        let from = says.min + vec2(0.0, 52.0);
        let long = 220.0;
        m::rule(p, from, long, 1, 6.0, 0.4, false);
        // Only a lever is thrown by hand, and there the line is where one is.
        if sets.is_empty() {
            if on {
                m::chalk(kit, p, from, from + vec2(long, 0.0), m::STROKE, 1.0);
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
            m::fitted(p, top.min, wide, &kit.say(title), m::ITEM, m::BONE, Weight::Fell);
            m::rule(p, pos2(at.x, at.y + 30.0), wide, 1, 5.0, 0.55, false);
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

    fn parts(&mut self, ui: &mut Ui, kit: &Kit, a: &Value, place: Rect) -> Next {
        let mut next = Next::Stay;
        scrolled(ui, place, "parts", |ui| {
            // A stolen key part is what matters now.
            let gone = yes(&a["key_part_gone"]);
            if gone {
                kit.heading(ui, &kit.say("machine.tier_heading"));
                next = self.tier(ui, kit, a);
                ui.spacing_mut().item_spacing.y = GAP;
            }
            if !a["field"].is_null() {
                ground(ui, kit, &a["field"]);
            }
            let slots = list(&a["slots"]);
            if !slots.is_empty() {
                kit.heading(ui, &kit.say("machine.parts"));
                for s in slots {
                    self.slot_card(ui, kit, s);
                }
            }
            if !gone {
                kit.heading(ui, &kit.say("machine.tier_heading"));
                next = self.tier(ui, kit, a);
            }
            if !a["noise"].is_null() {
                let muffled = self.noise(ui, kit, &a["noise"]);
                if muffled != Next::Stay {
                    next = muffled;
                }
            }
        });
        next
    }

    fn slot_card(&mut self, ui: &mut Ui, kit: &Kit, s: &Value) {
        let (id, part, open) = (text_of(&s["slot"]), text_of(&s["part"]), yes(&s["open"]));
        let choice = list(&s["choices"]).iter().find(|c| c["part"] == part && !part.is_empty());
        let (good, bad) = choice.map_or((vec![], vec![]), |c| effects(kit, &c["effects"]));
        let wide = ui.available_width() - 12.0;
        let comma = kit.say("machine.comma");
        let lines: Vec<_> = [(good, "machine.gain_line", NAME), (bad, "machine.price_line", BAD)]
            .into_iter()
            .filter(|(l, ..)| !l.is_empty())
            .map(|(l, key, colour)| {
                ui.painter().layout(
                    kit.words.with(key, &[("list", &l.join(&comma))]),
                    Weight::Regular.font(SMALL),
                    colour,
                    wide - 90.0,
                )
            })
            .collect();
        let height = 54.0 + lines.iter().map(|g| g.size().y).sum::<f32>();
        let (space, _) = ui.allocate_exact_size(vec2(ui.available_width(), height + 4.0), Sense::hover());
        let on = Rect::from_min_size(space.min + vec2(0.0, 1.0), vec2(wide, height));
        let kind = kit.say(&format!("machine.slot.{}", kind_of(id)));
        let card =
            kit.card(ui, on, ui.scope_id().with(("slot", id)), &kind, if open { Card::Plain } else { Card::Off });
        let p = ui.painter();
        let icon = match (open, part) {
            (false, _) => "ui.lock".to_owned(),
            (_, "") => "ui.plus".to_owned(),
            _ => format!("item.{part}"),
        };
        let size = if part.is_empty() { 24.0 } else { 44.0 };
        kit.draw_icon(
            p,
            &icon,
            Rect::from_center_size(on.left_center() + vec2(30.0, 0.0), Vec2::splat(size)),
            Color32::WHITE,
        );
        let words = if !open {
            kit.words.with("machine.slot_locked", &[("tier", &tier(kit, num(&s["from_tier"])))])
        } else if part.is_empty() {
            kit.say("machine.slot_empty")
        } else {
            kit.words.name("item", part)
        };
        let at = on.min + vec2(60.0, 7.0);
        kit.write_in(p, at, wide - 86.0, &kind, SMALL, SOFT, Weight::Regular);
        kit.write_in(p, at + vec2(0.0, 18.0), wide - 86.0, &words, BODY, if open { TEXT } else { SOFT }, Weight::Bold);
        let mut y = at.y + 40.0;
        for g in lines {
            let tall = g.size().y;
            p.galley(pos2(at.x, y), g, TEXT);
            y += tall;
        }
        if open {
            kit.arrow(p, on.right_center() - vec2(17.0, 0.0), 14.0);
            if kit.tip(card, &kit.say(&format!("machine.slot_tip.{id}"))).clicked() {
                self.picking = Some(id.to_owned());
            }
        }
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
        kit.text(ui, title, BODY, TEXT, Weight::Bold);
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
        let head = cut_top(&mut place, 38.0);
        let back = Rect::from_min_size(head.min + vec2(4.0, 1.0), vec2(84.0, 36.0));
        if kit.button_at(ui, back, &kit.say("machine.back"), Kind::Plain, true).clicked() {
            self.picking = None;
        }
        let p = ui.painter().clone();
        let wide = kit.write(
            &p,
            pos2(back.right() + 18.0, head.center().y),
            Align2::LEFT_CENTER,
            &kit.say(&format!("machine.choose.{}", kind_of(slot))),
            27.0,
            HEAD,
            Weight::Bold,
        );
        let tip = kit.say(&format!("machine.slot_tip.{}", kind_of(slot)));
        kit.write_in(
            &p,
            pos2(back.right() + 44.0 + wide, head.center().y - 9.0),
            head.right() - back.right() - 48.0 - wide,
            &tip,
            BODY,
            SOFT,
            Weight::Regular,
        );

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
        let columns = if place.width() > 1000.0 { 3 } else { 2 };
        let (wide, tall) = ((place.width() - 22.0 - 14.0 * (columns - 1) as f32) / columns as f32, 214.0);
        scrolled(ui, place, "picker", |ui| {
            let rows = choices.len().div_ceil(columns) as f32;
            let all = ui.allocate_exact_size(vec2(place.width() - 14.0, rows * (tall + 14.0)), Sense::hover()).0;
            for (i, c) in choices.iter().enumerate() {
                let step = vec2((i % columns) as f32 * (wide + 14.0), (i / columns) as f32 * (tall + 14.0));
                let on = Rect::from_min_size(all.min + vec2(5.0, 5.0) + step, vec2(wide, tall));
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
    let about = kit.words.with(
        &format!("machine.market.{side}_line{moving}"),
        &[("n", &count), ("price", &price), ("percent", &percent)],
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

/// One part to choose. Returns what comes into the slot when its button is pressed.
fn part_card(ui: &mut Ui, kit: &Kit, c: &Value, on: Rect, fitted: &str) -> Option<String> {
    let (part, have, known) = (text_of(&c["part"]), num(&c["have"]), yes(&c["known"]));
    let here = part == fitted;
    let p = ui.painter().clone();
    kit.look.plate(
        &p,
        if here {
            "card_hot"
        } else if known {
            "card"
        } else {
            "card_off"
        },
        on.expand(if here { 5.5 } else { 3.0 }),
    );
    let room = on.shrink(13.0);
    let picture = Rect::from_min_size(room.min, Vec2::splat(50.0));
    kit.draw_icon(&p, &format!("item.{part}"), picture, Color32::from_white_alpha(if known { 255 } else { 110 }));
    let state = match (here, known, have > 0.0) {
        (true, ..) => "machine.part_fitted",
        (_, false, _) => "machine.part_unknown",
        (.., true) => "machine.part_have",
        _ => "machine.part_none",
    };
    kit.write_in(
        &p,
        room.min + vec2(60.0, 3.0),
        room.width() - 60.0,
        &kit.words.name("item", part),
        BIG,
        TEXT,
        Weight::Bold,
    );
    let colour = if here || have > 0.0 { NAME } else { SOFT };
    kit.write(
        &p,
        room.min + vec2(60.0, 28.0),
        Align2::LEFT_TOP,
        &kit.words.with(state, &[("n", &kit.words.number(have, 0))]),
        SMALL,
        colour,
        Weight::Medium,
    );
    let (good, bad) = effects(kit, &c["effects"]);
    let half = room.width() / 2.0 - 6.0;
    for (lines, key, x, colour) in
        [(good, "machine.gains", room.left(), NAME), (bad, "machine.gives_up", room.center().x + 6.0, BAD)]
    {
        kit.write(&p, pos2(x, room.top() + 60.0), Align2::LEFT_TOP, &kit.say(key), SMALL, colour, Weight::Bold);
        let (words, ink) = if lines.is_empty() { (kit.say("machine.nothing"), SOFT) } else { (lines.join("\n"), TEXT) };
        p.galley(pos2(x, room.top() + 79.0), p.layout(words, Weight::Regular.font(SMALL), ink, half), ink);
    }
    let button = Rect::from_min_max(pos2(room.left(), room.bottom() - 34.0), room.max);
    if here {
        return kit.button_at(ui, button, &kit.say("machine.take_out"), Kind::Plain, true).clicked().then(String::new);
    }
    let key = if fitted.is_empty() { "machine.put_in" } else { "machine.swap_in" };
    let pressed =
        ui.push_id(part, |ui| kit.button_at(ui, button, &kit.say(key), Kind::Main, have >= 1.0).clicked()).inner;
    pressed.then(|| part.to_owned())
}

fn percent(kit: &Kit, n: f64) -> String {
    kit.words.with("machine.percent", &[("n", &kit.words.number(n, 0))])
}

fn tier(kit: &Kit, n: f64) -> String {
    kit.words.with("machine.tier", &[("n", &kit.words.number(n + 1.0, 0))])
}

/// A name, on two lines if it is long, with a value below it. Returns where that ends.
fn two_lines(p: &egui::Painter, left: egui::Pos2, width: f32, name: &str, value: &str) -> f32 {
    let mut job = egui::text::LayoutJob::simple(name.to_owned(), Weight::Regular.font(SMALL), SOFT, width);
    job.wrap.max_rows = 2;
    let name = p.layout_job(job);
    let value = p.layout_no_wrap(value.to_owned(), Weight::Bold.font(BODY), TEXT);
    let top = left.y - (name.size().y + value.size().y) / 2.0;
    let below = top + name.size().y;
    p.galley(pos2(left.x, top), name, SOFT);
    let end = below + value.size().y;
    p.galley(pos2(left.x, below), value, TEXT);
    end
}

/// Returns how wide it was.
fn small_amount(kit: &Kit, p: &egui::Painter, at: egui::Pos2, amount: &Value, tight: bool) -> f32 {
    let (size, gap) = if tight { (17.0, 3.0) } else { (22.0, 9.0) };
    kit.draw_icon(
        p,
        &format!("item.{}", text_of(&amount["item"])),
        Rect::from_center_size(at + vec2(size / 2.0, 11.0), Vec2::splat(size)),
        Color32::WHITE,
    );
    let wide = kit.write(
        p,
        at + vec2(size + 2.0, 11.0),
        Align2::LEFT_CENTER,
        &kit.words.number(num(&amount["per_min"]), 1),
        SMALL,
        TEXT,
        Weight::Regular,
    );
    wide + size + 2.0 + gap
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

/// The dial of a run, with the light of the fire behind it while the machine works.
fn dial(ui: &Ui, middle: egui::Pos2, reach: f32, done: f32, tint: Color32, working: bool) {
    let p = ui.painter();
    if working {
        fine::glow(p, middle, Vec2::splat(96.0), EMBER.gamma_multiply(0.16));
    }
    fine::dial(p, middle, reach - 44.0, 6.0, done, tint);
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
    let weight = if size >= m::ITEM { Weight::Fell } else { Weight::Medium };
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
