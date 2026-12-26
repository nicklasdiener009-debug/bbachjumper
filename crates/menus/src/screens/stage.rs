//! Where the team stands: the stages, the great delivery of this one, and its unlocks as cards.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::{Door, Next};
use egui::{pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use serde_json::{json, Value};

const DELIVERY: f32 = 76.0;
const CARD: Vec2 = vec2(200.0, 72.0);
const GAP_: f32 = 8.0;
/// The most pictures on a card.
const PICTURES: usize = 5;

#[derive(Default)]
pub struct Stage {
    about: Value,
    chosen: String,
    /// The chosen step was scrolled into sight once.
    seen: bool,
}

impl Stage {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.about = door.ask(&json!({"ask": "stage"}));
        if self.step(&self.chosen).is_none() {
            self.chosen = self.likely();
        }
    }

    fn step(&self, id: &str) -> Option<&Value> {
        list(&self.about["steps"]).iter().find(|s| s["id"] == id)
    }

    /// The step a player most likely came for: one that can be paid, else the first open one.
    fn likely(&self) -> String {
        let steps = list(&self.about["steps"]);
        let open = || steps.iter().filter(|s| s["state"] == "open");
        let best = open().find(|s| yes(&s["can_pay"])).or_else(|| open().next()).or(steps.last());
        best.map_or("", |s| text_of(&s["id"])).to_owned()
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, contest: &Value) -> Next {
        let w = kit.window(ui, &kit.say("stage.title"), vec2(1230.0, 684.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let top = cut_top(&mut room, 72.0);
        self.stages(ui.painter(), kit, top);

        room.min.y += 10.0;
        let mut strip = cut_top(&mut room, 30.0 + DELIVERY);
        let head = cut_top(&mut strip, 30.0);
        inside(ui, head, "delivery head", |ui| kit.heading(ui, &kit.say("stage.delivery")));
        self.great_clock(ui.painter(), kit, head);
        season_contest(ui.painter(), kit, head, contest);
        // Side by side, what can be seen at a glance; the rest is in the tip of each.
        let all = list(&self.about["delivery"]);
        let wide = (strip.width() + 10.0) / all.len().max(3) as f32 - 10.0;
        for (i, d) in all.iter().enumerate() {
            let on = Rect::from_min_size(strip.min + vec2(i as f32 * (wide + 10.0), 0.0), vec2(wide, DELIVERY));
            if delivery(ui, kit, d, on) {
                next = Next::Wish(json!({"do": "deliver", "item": d["item"]}));
            }
        }
        room.min.y += 14.0;

        let wide = 380.0_f32.min(room.width() * 0.4);
        let detail = cut_right(&mut room, wide);
        room.max.x -= 14.0;
        let head = cut_top(&mut room, 30.0);
        inside(ui, head, "path head", |ui| kit.heading(ui, &kit.say("stage.unlocks")));
        self.path(ui, kit, room);
        let room = detail;

        if let Some(step) = self.step(&self.chosen) {
            if self.detail(ui, kit, step, room) {
                next = Next::Wish(json!({"do": "buy_unlock", "unlock": self.chosen}));
            }
        }
        next
    }

    /// How far the house of the great clock is, or that it runs.
    fn great_clock(&self, p: &Painter, kit: &Kit, head: Rect) {
        let built = num(&self.about["great_clock"]) as usize;
        let all = num(&self.about["stages"]) as usize;
        let key = if all > 0 && built >= all { "stage.clock_runs" } else { "stage.clock" };
        let share = (num(&self.about["great_share"]) as usize).to_string();
        let words = kit.words.with(key, &[("n", &built.to_string()), ("of", &all.to_string()), ("pct", &share)]);
        kit.write(
            p,
            pos2(head.right() - 8.0, head.top() + 9.0),
            Align2::RIGHT_CENTER,
            &words,
            SMALL,
            SOFT,
            Weight::Regular,
        );
    }

    fn stages(&self, p: &Painter, kit: &Kit, on: Rect) {
        let all = list(&kit.words.catalogue()["stages"]);
        let now = num(&self.about["order"]) as usize;
        kit.look.plate(p, "sunk", on);
        let wide = on.width() / all.len().max(1) as f32;
        for (i, id) in all.iter().enumerate() {
            let middle = pos2(on.left() + (i as f32 + 0.5) * wide, on.top() + 16.0);
            let state = match (i + 1).cmp(&now) {
                std::cmp::Ordering::Less => "done",
                std::cmp::Ordering::Equal => "open",
                std::cmp::Ordering::Greater => "locked",
            };
            if i > 0 {
                let from = middle - vec2(wide - 13.0, 0.0);
                road(p, from, middle - vec2(13.0, 0.0), i < now);
            }
            mark(kit, p, middle, state);
            let words = kit.words.name("stage", text_of(id));
            let (colour, weight) = match state {
                "open" => (HEAD, Weight::Bold),
                "done" => (TEXT, Weight::Medium),
                _ => (SOFT, Weight::Regular),
            };
            kit.write(p, middle + vec2(0.0, 23.0), Align2::CENTER_CENTER, &words, BODY, colour, weight);
            let state = kit
                .words
                .with(&format!("stage.is_{state}"), &[("n", &(i + 1).to_string()), ("of", &all.len().to_string())]);
            kit.write(p, middle + vec2(0.0, 42.0), Align2::CENTER_CENTER, &state, SMALL, SOFT, Weight::Regular);
        }
    }

    /// The unlocks of the stage as cards, each with its state and pictures of what it opens.
    fn path(&mut self, ui: &mut Ui, kit: &Kit, place: Rect) {
        let mut chosen = None;
        scrolled(ui, place, "path", |ui| {
            let steps = list(&self.about["steps"]);
            let room = place.width() - 12.0;
            let columns = ((room + GAP_) / (CARD.x + GAP_)).floor().max(2.0) as usize;
            let size = vec2((room + GAP_) / columns as f32 - GAP_, CARD.y);
            let rows = steps.len().div_ceil(columns) as f32;
            let all = ui.allocate_exact_size(vec2(room, rows * (size.y + GAP_)), Sense::hover()).0;
            for (i, step) in steps.iter().enumerate() {
                let at = vec2((i % columns) as f32 * (size.x + GAP_), (i / columns) as f32 * (size.y + GAP_));
                let on = Rect::from_min_size(all.min + at, size);
                let (id, state) = (text_of(&step["id"]), text_of(&step["state"]));
                let hot = id == self.chosen;
                let name = kit.words.name("unlock", id);
                let kind = if hot { Card::Chosen } else { Card::Plain };
                let card = kit.card(ui, on, ui.scope_id().with(id), &name, kind);
                if hot && !self.seen {
                    card.scroll_to_me(Some(egui::Align::Center));
                }
                if card.clicked() {
                    chosen = Some(id.to_owned());
                }
                let p = ui.painter();
                let ready = state == "open" && yes(&step["can_pay"]);
                let (colour, weight) = match state {
                    "locked" => (SOFT, Weight::Regular),
                    "open" => (HEAD, Weight::Bold),
                    _ => (TEXT, Weight::Medium),
                };
                mark(kit, p, on.right_top() + vec2(-17.0, 17.0), state);
                kit.write_in(p, on.min + vec2(11.0, 8.0), size.x - 46.0, &name, BODY, colour, weight);
                let tint = if state == "locked" { Color32::from_white_alpha(80) } else { Color32::WHITE };
                for (n, (kind, id)) in unlocks(&step["gives"]).take(PICTURES).enumerate() {
                    let at = on.left_bottom() + vec2(9.0 + n as f32 * 32.0, -38.0);
                    let picture = Rect::from_min_size(at, Vec2::splat(30.0));
                    kit.draw_icon(p, &picture_of(kit, kind, id), picture, tint);
                }
                if ready {
                    let at = on.right_bottom() - vec2(10.0, 14.0);
                    let words = kit.say("stage.step.payable");
                    kit.write(p, at, Align2::RIGHT_CENTER, &words, SMALL, GOLD, Weight::Bold);
                }
            }
        });
        self.seen = true;
        if let Some(id) = chosen {
            self.chosen = id;
        }
    }

    /// One unlock: its lesson, what it gives and what it costs. True when it is bought.
    fn detail(&self, ui: &mut Ui, kit: &Kit, step: &Value, place: Rect) -> bool {
        let mut room = kit.hollow(ui.painter(), place);
        let (id, state) = (text_of(&step["id"]), text_of(&step["state"]));
        let head = cut_top(&mut room, 34.0);
        let p = ui.painter().clone();
        let icon = match state {
            "done" => "ui.tick",
            "locked" => "ui.lock",
            _ => "ui.hammer",
        };
        let at = Rect::from_center_size(head.left_center() + vec2(15.0, 0.0), Vec2::splat(30.0));
        kit.draw_icon(&p, icon, at, Color32::WHITE);
        let words = kit.say(&format!("stage.detail.{state}"));
        let wide = kit.write(&p, head.right_center(), Align2::RIGHT_CENTER, &words, BODY, SOFT, Weight::Medium);
        let name = kit.words.name("unlock", id);
        kit.write_in(&p, head.min + vec2(40.0, 1.0), head.width() - wide - 54.0, &name, 27.0, HEAD, Weight::Title);

        let mut bought = false;
        if state != "done" {
            let cost = list(&step["cost"]);
            let foot = cut_bottom(&mut room, 76.0 + cost.len() as f32 * 31.0);
            bought = self.price(ui, kit, step, foot);
        }
        // Each step starts at its own top.
        scrolled(ui, room, &format!("step {id}"), |ui| {
            let tasks: Vec<String> = ["1", "2", "3"]
                .iter()
                .map(|n| kit.words.text("unlock", id, &format!("task_{n}")).to_owned())
                .take_while(|t| !t.is_empty())
                .collect();
            if !tasks.is_empty() {
                kit.heading(ui, &kit.say("stage.tasks"));
            }
            for (i, task) in tasks.iter().enumerate() {
                let start = ui.cursor().min;
                let number = kit.words.with("stage.task", &[("n", &(i + 1).to_string())]);
                kit.write(ui.painter(), start, Align2::LEFT_TOP, &number, BODY, HEAD, Weight::Bold);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    kit.text(ui, task.clone(), BODY, TEXT, Weight::Regular);
                });
            }
            gives(ui, kit, &step["gives"]);
            // The story of it comes after what one can act on.
            let lesson = kit.words.text("unlock", id, "lesson").to_owned();
            if !lesson.is_empty() {
                ui.add_space(6.0);
                kit.text(ui, lesson, SMALL, SOFT, Weight::Regular);
            }
        });
        bought
    }

    fn price(&self, ui: &mut Ui, kit: &Kit, step: &Value, mut place: Rect) -> bool {
        let foot = cut_bottom(&mut place, 36.0);
        inside(ui, place, "price", |ui| {
            kit.heading(ui, &kit.say("stage.cost"));
            ui.spacing_mut().item_spacing.y = 4.0;
            for c in list(&step["cost"]) {
                kit.price_line(ui, c);
            }
        });
        let p = ui.painter().clone();
        if step["state"] == "locked" {
            let names: Vec<String> = list(&step["needs"])
                .iter()
                .map(text_of)
                .filter(|id| self.step(id).is_none_or(|s| s["state"] != "done"))
                .map(|id| kit.words.name("unlock", id))
                .collect();
            let words = kit.words.with("stage.first", &[("names", &names.join(&kit.say("stage.and")))]);
            let lock = Rect::from_center_size(foot.left_center() + vec2(12.0, 0.0), Vec2::splat(24.0));
            kit.draw_icon(&p, "ui.lock", lock, Color32::WHITE);
            let galley = p.layout(words, Weight::Medium.font(BODY), TEXT, foot.width() - 32.0);
            p.galley(foot.left_center() + vec2(32.0, -galley.size().y / 2.0), galley, TEXT);
            return false;
        }
        let can = yes(&step["can_pay"]);
        let button = Rect::from_min_max(pos2(foot.right() - 150.0, foot.top()), foot.max);
        let words = kit.say(if can { "stage.can_pay" } else { "stage.cannot_pay" });
        let galley = p.layout(words, Weight::Regular.font(SMALL), SOFT, foot.width() - 164.0);
        p.galley(foot.left_center() - vec2(0.0, galley.size().y / 2.0), galley, SOFT);
        kit.button_at(ui, button, &kit.say("stage.unlock"), Kind::Main, can).clicked()
    }
}

/// The contest of the season, beside the heading of the delivery, while one runs.
fn season_contest(p: &Painter, kit: &Kit, head: Rect, contest: &Value) {
    if contest.is_null() {
        return;
    }
    let n = |key: &str| kit.words.number(num(&contest[key]), 0);
    let item = kit.words.name("item", text_of(&contest["item"]));
    let minutes = kit.words.number((num(&contest["left_s"]) / 60.0).ceil(), 0);
    let key = if contest["best"].is_null() { "stage.contest_alone" } else { "stage.contest" };
    let args =
        [("item", item.as_str()), ("time", &minutes), ("n", &n("mine")), ("best", &n("best")), ("bar", &n("bar"))];
    let at = pos2(head.left() + 190.0, head.top() + 9.0);
    kit.write(p, at, Align2::LEFT_CENTER, &kit.words.with(key, &args), SMALL, HEAD, Weight::Medium);
}

/// A piece of the way between two marks.
fn road(p: &Painter, from: Pos2, to: Pos2, walked: bool) {
    p.line_segment([from, to], Stroke::new(5.0, COAL));
    p.line_segment([from, to], Stroke::new(2.0, if walked { HEAD } else { SOFT.gamma_multiply(0.35) }));
}

/// Done, open or locked, by its picture as well as its colour.
fn mark(kit: &Kit, p: &Painter, at: Pos2, state: &str) {
    if state == "open" {
        fine::glow(p, at, Vec2::splat(24.0), EMBER.gamma_multiply(0.4));
    }
    p.circle_filled(at, 12.0, COAL);
    let rim = match state {
        "done" => HEAD,
        "open" => GOLD,
        _ => SOFT.gamma_multiply(0.5),
    };
    p.circle_stroke(at, 11.0, Stroke::new(2.0, rim));
    let on = |size: f32| Rect::from_center_size(at, Vec2::splat(size));
    match state {
        "done" => kit.draw_icon(p, "ui.tick", on(16.0), Color32::WHITE),
        "open" => drop(p.circle_filled(at, 5.0, GOLD)),
        _ => kit.draw_icon(p, "ui.lock", on(13.0), Color32::from_white_alpha(170)),
    }
}

/// One product of the great delivery. True when the player hands over what they carry.
fn delivery(ui: &mut Ui, kit: &Kit, d: &Value, on: Rect) -> bool {
    let item = text_of(&d["item"]);
    let (need, done, carried) = (num(&d["need"]), num(&d["done"]), num(&d["carried"]));
    let response = ui.interact(on, ui.scope_id().with(("delivery", item)), Sense::hover());
    let p = ui.painter().clone();
    kit.look.plate(&p, "card", on);
    let picture = Rect::from_min_size(on.min + vec2(8.0, 8.0), Vec2::splat(40.0));
    kit.draw_icon(&p, &format!("item.{item}"), picture, Color32::WHITE);
    let (left, right) = (picture.right() + 8.0, on.right() - 10.0);
    let name = kit.words.name("item", item);
    kit.write_in(&p, pos2(left, on.top() + 7.0), right - left, &name, BODY, HEAD, Weight::Bold);
    let count = kit.words.have_of_need(done, need);
    kit.write(&p, pos2(left, on.top() + 38.0), Align2::LEFT_CENTER, &count, SMALL, TEXT, Weight::Medium);
    let bar =
        Rect::from_min_max(pos2(on.left() + 10.0, on.bottom() - 17.0), pos2(on.right() - 10.0, on.bottom() - 9.0));
    kit.bar(&p, bar, (done / need.max(1.0)) as f32, GOLD);

    let mut about = vec![];
    let rate = num(&d["per_min"]);
    if done >= need {
        about.push(kit.say("stage.complete"));
    } else if rate > 0.0 {
        let (rate_, left_) = (kit.words.number(rate, 1), time(kit, (need - done) / rate));
        about.push(kit.words.with("stage.pace", &[("rate", &rate_), ("time", &left_)]));
    } else {
        about.push(kit.say("stage.no_line"));
    }
    let words = [kit.words.number(carried, 0), kit.words.number(num(&d["stock"]), 0)];
    about.push(kit.words.with("stage.stock", &[("carried", &words[0]), ("n", &words[1])]));
    about.push(kit.words.text("item", item, "description").to_owned());
    kit.tip(response, &about.join("\n"));

    if done >= need {
        let at = Rect::from_center_size(pos2(right - 10.0, on.top() + 38.0), Vec2::splat(18.0));
        kit.draw_icon(&p, "ui.tick", at, Color32::WHITE);
        return false;
    }
    // The button shows once there is something to hand over.
    if carried < 1.0 {
        return false;
    }
    let give = Rect::from_min_size(pos2(right - 84.0, on.top() + 27.0), vec2(84.0, 24.0));
    ui.push_id(item, |ui| kit.button_at(ui, give, &kit.say("stage.deliver"), Kind::Main, true).clicked()).inner
}

fn time(kit: &Kit, minutes: f64) -> String {
    let whole = minutes.ceil().max(1.0) as u64;
    if whole < 60 {
        return kit.words.with("stage.minutes", &[("m", &whole.to_string())]);
    }
    let hours = kit.words.number((whole / 60) as f64, 0);
    kit.words.with("stage.hours", &[("h", &hours), ("m", &(whole % 60).to_string())])
}

/// What an unlock opens, as kind and id.
fn unlocks(gives: &Value) -> impl Iterator<Item = (&str, &str)> {
    ["machine", "transport", "structure", "recipe"]
        .into_iter()
        .flat_map(move |kind| list(&gives[kind]).iter().map(move |id| (kind, text_of(id))))
}

fn picture_of(kit: &Kit, kind: &str, id: &str) -> String {
    if kind == "recipe" {
        format!("item.{}", kit.words.product_of(id))
    } else {
        format!("{kind}.{id}")
    }
}

fn gives(ui: &mut Ui, kit: &Kit, gives: &Value) {
    let all: Vec<(&str, &str)> = unlocks(gives).collect();
    if all.is_empty() {
        return;
    }
    ui.add_space(4.0);
    kit.heading(ui, &kit.say("stage.gives"));
    let wide = (ui.available_width() - 14.0) / 2.0;
    let rows = all.len().div_ceil(2);
    let place = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * 37.0), Sense::hover()).0;
    for (i, (kind, id)) in all.iter().enumerate() {
        let at = place.min + vec2((i % 2) as f32 * (wide + 6.0), (i / 2) as f32 * 37.0);
        let on = Rect::from_min_size(at, vec2(wide, 34.0));
        let product = kit.words.product_of(id);
        let (key, about) = if *kind == "recipe" {
            (format!("item.{product}"), kit.words.text("item", product, "description"))
        } else {
            (format!("{kind}.{id}"), kit.words.text(kind, id, "description"))
        };
        let picture = Rect::from_min_size(on.min, Vec2::splat(33.0));
        kit.draw_icon(ui.painter(), &key, picture, Color32::WHITE);
        let name = kit.words.name(kind, id);
        kit.write_in(ui.painter(), on.min + vec2(41.0, 7.0), wide - 43.0, &name, BODY, TEXT, Weight::Regular);
        let r = ui.interact(on, ui.scope_id().with((kind, id)), Sense::hover());
        if !about.is_empty() {
            kit.tip(r, about);
        }
    }
}
