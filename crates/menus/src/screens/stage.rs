//! Where the team stands: the stages on one line, the great delivery of this one as far as it is brought, and its unlocks.

use crate::kit::*;
use crate::look::*;
use crate::measured;
use crate::{Door, Next};
use egui::{pos2, vec2, Align2, Color32, Painter, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

const CARD: Vec2 = vec2(236.0, 86.0);
const GAP_: f32 = 8.0;
/// So many goods of a price side by side.
const COSTS: usize = 3;
/// The most pictures on a card.
const PICTURES: usize = 4;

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
        let top = cut_top(&mut room, 40.0);
        self.stages(ui.painter(), kit, top);

        // Less where the letters are large and the room small.
        let tall = if ui.ctx().content_rect().height() < 680.0 { 118.0 } else { 150.0 };
        let mut strip = cut_top(&mut room, 24.0 + tall);
        let head = cut_top(&mut strip, 24.0);
        self.great_clock(ui.painter(), kit, head);
        season_contest(ui.painter(), kit, head, contest);
        // Side by side, what can be seen at a glance; the rest is in the tip of each.
        let all = list(&self.about["delivery"]);
        let wide = (strip.width() + 10.0) / all.len().max(3) as f32 - 10.0;
        for (i, d) in all.iter().enumerate() {
            let on = Rect::from_min_size(strip.min + vec2(i as f32 * (wide + 10.0), 0.0), vec2(wide, tall));
            if delivery(ui, kit, d, on) {
                next = Next::Wish(json!({"do": "deliver", "item": d["item"]}));
            }
        }
        room.min.y += 6.0;

        let wide = 380.0_f32.min(room.width() * 0.4);
        let detail = cut_right(&mut room, wide);
        room.max.x -= 14.0;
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

    /// One line with a part for every stage, and light as far as the team has come.
    fn stages(&self, p: &Painter, kit: &Kit, on: Rect) {
        let all = list(&kit.words.catalogue()["stages"]);
        let now = num(&self.about["order"]) as usize;
        let count = all.len().max(1);
        let from = on.left_top() + vec2(0.0, 10.0);
        measured::rule(p, from, on.width(), 0.55, false);
        let delivery = list(&self.about["delivery"]);
        let share = |d: &Value| (num(&d["done"]) / num(&d["need"]).max(1.0)).min(1.0);
        let here = delivery.iter().map(share).sum::<f64>() / delivery.len().max(1) as f64;
        let come = if yes(&self.about["finished"]) { count as f64 } else { now.saturating_sub(1) as f64 + here };
        let long = on.width() * (come / count as f64).clamp(0.0, 1.0) as f32;
        measured::lit_line(p, from, from + vec2(long, 0.0), measured::STROKE, 1.0);
        let wide = on.width() / count as f32;
        for (i, id) in all.iter().enumerate() {
            let middle = pos2(on.left() + (i as f32 + 0.5) * wide, from.y);
            let state = match (i + 1).cmp(&now) {
                std::cmp::Ordering::Less => "done",
                std::cmp::Ordering::Equal => "open",
                std::cmp::Ordering::Greater => "locked",
            };
            let words = kit.words.name("stage", text_of(id));
            let colour = match state {
                "open" => HEAD,
                "done" => measured::DIM,
                _ => SOFT,
            };
            kit.write(
                p,
                middle + vec2(0.0, 21.0),
                Align2::CENTER_CENTER,
                &words,
                measured::ITEM,
                colour,
                Weight::Title,
            );
        }
    }

    /// The unlocks of the stage side by side, each with its state and pictures of what it opens.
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
                let card = kit.entry(ui, on, ui.scope_id().with(id), &name, kind);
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
                let sign = Rect::from_center_size(on.right_top() + vec2(-17.0, 17.0), Vec2::splat(16.0));
                match state {
                    "done" => kit.draw_icon(p, "ui.tick", sign, Color32::WHITE),
                    "locked" => kit.draw_icon(p, "ui.lock", sign, Color32::from_white_alpha(170)),
                    _ => {}
                }
                kit.write_in(p, on.min + vec2(11.0, 8.0), size.x - 46.0, &name, BODY, colour, weight);
                let tint = if state == "locked" { Color32::from_white_alpha(80) } else { Color32::WHITE };
                for (n, (kind, id)) in unlocks(&step["gives"]).take(PICTURES).enumerate() {
                    let at = on.left_bottom() + vec2(9.0 + n as f32 * 45.0, -48.0);
                    let picture = Rect::from_min_size(at, Vec2::splat(44.0));
                    kit.draw_icon(p, &picture_of(kit, kind, id), picture, tint);
                }
                if ready {
                    let at = on.right_top() + vec2(-10.0, 17.0);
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
        let name = kit.words.name("unlock", id);
        kit.write_in(&p, head.min + vec2(0.0, 1.0), head.width(), &name, 27.0, HEAD, Weight::Title);

        let mut bought = false;
        if state != "done" {
            let rows = list(&step["cost"]).len().div_ceil(COSTS) as f32;
            let foot = cut_bottom(&mut room, 62.0 + rows * 62.0);
            bought = self.price(ui, kit, step, foot);
        }
        // Each step starts at its own top.
        scrolled(ui, room, &format!("step {id}"), |ui| {
            gives(ui, kit, &step["gives"]);
        });
        bought
    }

    fn price(&self, ui: &mut Ui, kit: &Kit, step: &Value, mut place: Rect) -> bool {
        let foot = cut_bottom(&mut place, 36.0);
        for (i, some) in list(&step["cost"]).chunks(COSTS).enumerate() {
            let middle = pos2(place.center().x, place.top() + 40.0 + i as f32 * 62.0);
            measured::costs(ui.painter(), kit, middle, some, 1.0);
        }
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
        kit.button_at(ui, foot, &kit.say("stage.unlock"), Kind::Main, can).clicked()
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
    let at = pos2(head.left(), head.top() + 9.0);
    kit.write(p, at, Align2::LEFT_CENTER, &kit.words.with(key, &args), SMALL, HEAD, Weight::Medium);
}

/// One product of the great delivery. True when the player hands over what they carry.
fn delivery(ui: &mut Ui, kit: &Kit, d: &Value, on: Rect) -> bool {
    let item = text_of(&d["item"]);
    let (need, done, carried) = (num(&d["need"]), num(&d["done"]), num(&d["carried"]));
    let response = ui.interact(on, ui.scope_id().with(("delivery", item)), Sense::hover());
    let p = ui.painter().clone();
    let picture = Rect::from_min_size(on.min + vec2(0.0, 4.0), Vec2::splat(on.height() - 26.0));
    let middle = picture.center().y;
    // What was brought is there, the rest of it only as a line of light.
    let (key, share) = (format!("item.{item}"), (done / need.max(1.0)) as f32);
    if !kit.look.pieces.still(&p, &key, picture, share, 0.8) {
        kit.draw_icon(&p, &key, picture, Color32::from_white_alpha((90.0 + 165.0 * share.min(1.0)) as u8));
    }
    let (left, right) = (picture.right() + 16.0, on.right() - 10.0);
    let name = kit.words.name("item", item);
    kit.write_in(&p, pos2(left, middle - 26.0), right - left, &name, BODY, HEAD, Weight::Bold);
    let count = kit.words.have_of_need(done, need);
    kit.write(&p, pos2(left, middle + 7.0), Align2::LEFT_CENTER, &count, BODY, TEXT, Weight::Medium);
    let bar = Rect::from_min_max(pos2(on.left(), on.bottom() - 17.0), pos2(on.right() - 10.0, on.bottom() - 9.0));
    kit.bar(&p, bar, share, GOLD);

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
        let at = Rect::from_center_size(pos2(right - 10.0, middle + 7.0), Vec2::splat(18.0));
        kit.draw_icon(&p, "ui.tick", at, Color32::WHITE);
        return false;
    }
    // The button shows once there is something to hand over.
    if carried < 1.0 {
        return false;
    }
    let give = Rect::from_min_size(pos2(left, middle + 22.0), vec2(96.0, 30.0));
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

/// What an unlock opens, as large pictures.
pub(super) fn gives(ui: &mut Ui, kit: &Kit, gives: &Value) {
    let all: Vec<(&str, &str)> = unlocks(gives).collect();
    if all.is_empty() {
        return;
    }
    // Large pictures; each says its name and what it is good for when pointed at.
    const COLUMNS: usize = 5;
    let wide = (ui.available_width() / COLUMNS as f32).min(92.0);
    let rows = all.len().div_ceil(COLUMNS);
    let place = ui.allocate_exact_size(vec2(ui.available_width(), rows as f32 * wide), Sense::hover()).0;
    for (i, (kind, id)) in all.iter().enumerate() {
        let at = place.min + vec2((i % COLUMNS) as f32, (i / COLUMNS) as f32) * wide;
        let on = Rect::from_min_size(at, Vec2::splat(wide)).shrink(3.0);
        let product = kit.words.product_of(id);
        let (key, about) = if *kind == "recipe" {
            (format!("item.{product}"), kit.words.text("item", product, "description"))
        } else {
            (format!("{kind}.{id}"), kit.words.text(kind, id, "description"))
        };
        kit.draw_icon(ui.painter(), &key, on, Color32::WHITE);
        let name = kit.words.name(kind, id);
        let r = ui.interact(on, ui.scope_id().with((kind, id)), Sense::hover());
        kit.tip(r, format!("{name}\n{about}").trim_end());
    }
}
