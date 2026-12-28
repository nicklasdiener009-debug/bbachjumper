//! The factory planner. Plan a new line for a product, or see what a line that stands makes and
//! where it falls short. All sums come from the core; this only lays them out.

use super::sheet::{Sheet, Step};
use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::{Door, Next};
use egui::{pos2, vec2, Align2, Color32, Rect, Response, Sense, Stroke, Ui, Vec2};
use serde_json::{json, Value};
use std::collections::BTreeMap;

const SIDE: f32 = 284.0;
const MOST: f64 = 100_000.0;
/// So many looks at the core without a change from the player before a plan is asked for again.
const REST: u32 = 12;

/// What the player asked for stays from one opening to the next.
pub struct Planner {
    checking: bool,
    /// The third tab: the recipe book.
    reading: bool,
    book: super::book::Book,
    as_list: bool,
    // A new line
    product: String,
    per_min: f64,
    pins: BTreeMap<String, String>,
    bring: Vec<String>,
    fewer: bool,
    /// Everything up to the end of this stage, not only what is unlocked.
    whole_stage: bool,
    search: String,
    products: Value,
    // A line that stands
    lines: Value,
    line: String,
    wanted: f64,

    answer: Value,
    steps: Vec<Step>,
    chosen: Option<usize>,
    sheet: Sheet,
    /// What the sheet shows: another line gets a fresh view, a small change doesn't.
    drawn: String,
    amount: String,
    typing: bool,
    changed: bool,
    /// The question of the plan shown, and of the one that stays on the screen during play.
    asked: Value,
    pub followed: Value,
    rest: u32,
    fit: bool,
}

impl Default for Planner {
    fn default() -> Self {
        Self {
            checking: false,
            reading: false,
            book: Default::default(),
            as_list: false,
            product: String::new(),
            per_min: 0.0,
            pins: BTreeMap::new(),
            bring: vec![],
            fewer: true,
            whole_stage: false,
            search: String::new(),
            products: Value::Null,
            lines: Value::Null,
            line: String::new(),
            wanted: 0.0,
            answer: Value::Null,
            steps: vec![],
            chosen: None,
            sheet: Sheet::default(),
            drawn: String::new(),
            amount: String::new(),
            typing: false,
            changed: true,
            asked: Value::Null,
            followed: Value::Null,
            rest: 0,
            fit: false,
        }
    }
}

impl Planner {
    pub fn opened(&mut self) {
        self.changed = true;
        self.search.clear();
    }

    pub fn refresh(&mut self, door: &dyn Door, kit: &Kit) {
        if self.reading {
            self.book.refresh(door);
            return;
        }
        self.rest += 1;
        if !self.changed && self.rest < REST {
            return;
        }
        self.changed = false;
        self.rest = 0;
        self.answer = Value::Null;
        if self.checking {
            self.lines = door.ask(&json!({"ask": "lines"}))["lines"].take();
            if !list(&self.lines).iter().any(|l| l["id"] == self.line.as_str()) {
                self.line = text_of(&self.lines[0]["id"]).to_owned();
            }
            if !self.line.is_empty() {
                self.answer = door.ask(&json!({"ask": "line", "id": self.line, "per_min": self.wanted}));
            }
        } else {
            let reach = if self.whole_stage {
                format!("stage:{}", text_of(&door.ask(&json!({"ask": "stage"}))["stage"]))
            } else {
                "now".to_owned()
            };
            if self.product.is_empty() {
                self.products = door.ask(&json!({"ask": "products", "reach": reach}))["products"].take();
            } else {
                self.ask_plan(door, &reach);
            }
        }
        if !self.answer["error"].is_null() {
            self.answer = Value::Null;
        }
        self.steps = list(&self.answer["steps"]).iter().map(|s| self.step(kit, s)).collect();
        self.chosen = self.chosen.filter(|c| *c < self.steps.len());
        let about = format!("{} {} {}", self.checking, self.line, text_of(&self.answer["product"]));
        self.sheet.place(&self.steps, list(&self.answer["flows"]), about != self.drawn);
        self.drawn = about;
        if !self.typing {
            let now = &self.answer[if self.checking { "wanted" } else { "per_min" }];
            self.amount = format!("{}", (num(now) * 100.0).round() / 100.0);
        }
    }

    fn ask_plan(&mut self, door: &dyn Door, reach: &str) {
        let question = |per_min: f64| {
            json!({"ask": "plan", "reach": reach, "wish": {
                "product": self.product, "per_min": per_min, "pins": self.pins, "bring": self.bring, "fewer": self.fewer}})
        };
        let ask = |per_min: f64| door.ask(&question(per_min));
        if self.per_min <= 0.0 {
            // Start with what one machine makes.
            let first = ask(1.0);
            self.per_min = self.one_machine(&first).unwrap_or(10.0);
        }
        self.asked = question(self.per_min);
        self.answer = door.ask(&self.asked);
    }

    /// What one machine at the end of the line makes a minute.
    fn one_machine(&self, answer: &Value) -> Option<f64> {
        let last = list(&answer["steps"]).iter().find(|s| s["process"]["main"] == self.product.as_str())?;
        Some(made(last, 1.0)).filter(|n| *n > 0.0)
    }

    /// Something the player changed: the core is asked at once.
    fn change(&mut self) -> Next {
        self.changed = true;
        self.chosen = None;
        Next::Ask
    }

    fn step(&self, kit: &Kit, s: &Value) -> Step {
        let (w, p) = (&kit.words, &s["process"]);
        let main = text_of(&p["main"]);
        let machine = text_of(&p["machine"]);
        let power = p["kind"] == "power";
        let line = |n: &Value| {
            w.with("planner.step_machines", &[("n", &w.number(num(n), 1)), ("machine", &w.name("machine", machine))])
        };
        let mut step = Step {
            machine: machine.to_owned(),
            icon: if power { format!("machine.{machine}") } else { format!("item.{main}") },
            title: if power { kit.say("planner.force") } else { w.name("item", main) },
            line: line(&s[if self.checking { "have" } else { "count" }]),
            foot: String::new(),
            tag: String::new(),
            bad: false,
            rank: num(&s["rank"]) as usize,
            load: 1.0,
        };
        if self.checking {
            let (add, worth, need) = (num(&s["add"]), num(&s["worth"]), num(&s["need"]));
            step.bad = add > 0.0;
            if step.bad {
                step.tag = w.with("planner.add_tag", &[("n", &w.number(add, 1))]);
            }
            step.foot = if num(&s["idle"]) > 0.0 { why(kit, s) } else { w.per_min(main, made(s, need)) };
            if worth > 0.0 {
                step.load = (need / worth) as f32;
            }
        } else {
            let exact = num(&s["exact"]);
            let makes = if power { w.force(num(&p["gives_kw"]) * exact) } else { w.per_min(main, made(s, exact)) };
            let busy = w.with("planner.busy", &[("n", &w.number(num(&s["load_pct"]), 0))]);
            step.foot = format!("{makes} · {busy}");
            let (have, need) = (num(&s["have"]), num(&s["count"]));
            if have > 0.0 {
                let parts = [
                    ("have", &w.number(have, 0)[..]),
                    ("need", &w.number(need, 0)),
                    ("machine", &w.name("machine", machine)),
                ];
                step.line = w.with("planner.have_need", &parts);
            }
            step.load = num(&s["load_pct"]) as f32 / 100.0;
        }
        step
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.window(ui, &kit.say("planner.title"), vec2(1224.0, 676.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let names = ["planner.new", "planner.check", "planner.book"].map(|key| kit.say(key));
        let open = if self.reading { 2 } else { usize::from(self.checking) };
        if let Some(i) = kit.tabs(ui, w.top, &names, Some(open)).filter(|i| *i != open) {
            self.reading = i == 2;
            if !self.reading {
                self.checking = i == 1;
                next = self.change();
            }
        }
        let mut room = w.room;
        if self.reading {
            self.book.show(ui, kit, room);
            return next;
        }
        // With no line to check there is nothing to say at the side.
        let empty = self.checking && list(&self.lines).is_empty();
        let side = (!empty).then(|| cut_right(&mut room, SIDE));
        let turn = |a: Next, b: Next| if b == Next::Stay { a } else { b };
        next = turn(next, self.left(ui, kit, room));
        if let Some(side) = side {
            next = turn(next, self.right(ui, kit, side));
        }
        next
    }

    // Product, amount, drawing or list

    fn left(&mut self, ui: &mut Ui, kit: &Kit, mut room: Rect) -> Next {
        let mut next = Next::Stay;
        if self.checking {
            if list(&self.lines).is_empty() {
                inside(ui, room, "no lines", |ui| {
                    kit.text(ui, kit.say("planner.no_lines"), BODY, SOFT, Weight::Regular);
                });
                return next;
            }
            let row = cut_top(&mut room, 36.0);
            next = self.line_picker(ui, kit, row);
        } else if self.product.is_empty() {
            return self.product_picker(ui, kit, room);
        }
        if self.answer.is_null() {
            return next;
        }
        let top = cut_top(&mut room, 40.0);
        let bar = self.top_bar(ui, kit, top);
        if bar != Next::Stay {
            next = bar;
        }
        if !list(&self.answer["missing"]).is_empty() {
            if self.missing(ui, kit, room) {
                self.whole_stage = true;
                next = self.change();
            }
        } else if self.as_list {
            self.rows(ui, kit, room);
        } else {
            let under = cut_bottom(&mut room, 28.0);
            room.max.y += 4.0;
            let hint = kit.say("planner.hint");
            kit.write(ui.painter(), under.left_center(), Align2::LEFT_CENTER, &hint, SMALL, SOFT, Weight::Regular);
            let fit = Rect::from_min_max(pos2(under.right() - 104.0, under.top()), under.max);
            self.fit = kit.button_at(ui, fit, &kit.say("planner.fit"), Kind::Plain, true).clicked();
            let flows = list(&self.answer["flows"]);
            if let Some(chosen) = self.sheet.show(ui, kit, room, &self.steps, flows, self.chosen, self.fit) {
                self.chosen = chosen;
            }
        }
        next
    }

    fn line_picker(&mut self, ui: &mut Ui, kit: &Kit, row: Rect) -> Next {
        let mut picked = None;
        let mut x = row.left();
        for l in list(&self.lines) {
            let (id, name) = (text_of(&l["id"]), text_of(&l["name"]));
            let galley = ui.painter().layout_no_wrap(name.to_owned(), Weight::Medium.font(BODY), TEXT);
            let on = Rect::from_min_size(pos2(x, row.top()), vec2(galley.size().x + 56.0, row.height()));
            if chip(ui, kit, on, &format!("item.{}", text_of(&l["product"])), name, id == self.line).clicked() {
                picked = Some(id.to_owned());
            }
            x = on.right() + 9.0;
        }
        match picked {
            Some(id) if id != self.line => {
                self.line = id;
                self.wanted = 0.0;
                self.change()
            }
            _ => Next::Stay,
        }
    }

    fn top_bar(&mut self, ui: &mut Ui, kit: &Kit, on: Rect) -> Next {
        let mut next = Next::Stay;
        let product = text_of(&self.answer["product"]).to_owned();
        let p = ui.painter().clone();
        let picture = Rect::from_center_size(on.left_center() + vec2(22.0, 0.0), Vec2::splat(48.0));
        kit.draw_icon(&p, &format!("item.{product}"), picture, Color32::WHITE);
        let name = kit.words.name("item", &product);
        let at = on.left_center() + vec2(56.0, 0.0);
        // What stands right of the name takes this much.
        let room = on.width() - 56.0 - if self.checking { 480.0 } else { 512.0 };
        let long = |size: f32| p.layout_no_wrap(name.clone(), Weight::Bold.font(size), fine::NAME).size();
        let size = if long(23.0).x > room { 18.0 } else { 23.0 };
        let wide = long(size).x.min(room);
        kit.write_in(&p, at - vec2(0.0, long(size).y / 2.0 - 2.0), room, &name, size, fine::NAME, Weight::Bold);
        let mid = |x: f32, wide: f32| Rect::from_min_size(pos2(x, on.center().y - 17.0), vec2(wide, 34.0));
        if !self.checking {
            let words = kit.say("planner.change");
            if kit.button_at(ui, mid(at.x + wide + 14.0, 128.0), &words, Kind::Plain, true).clicked() {
                self.product.clear();
                next = self.change();
            }
        }
        // The amount, from the right: drawing or list, a minute, more, field, less.
        let mut x = on.right() - 64.0;
        for (key, as_list, wide) in [("planner.list", true, 64.0), ("planner.drawing", false, 86.0)] {
            if toggle(ui, kit, mid(x, wide), &kit.say(key), self.as_list == as_list).clicked() {
                self.as_list = as_list;
            }
            x -= 86.0;
        }
        x += 86.0 - 18.0;
        let words = kit.say("planner.per_min");
        x -= kit.write(&p, pos2(x, on.center().y), Align2::RIGHT_CENTER, &words, BODY, TEXT, Weight::Regular) + 42.0;
        let now = num(&self.answer[if self.checking { "wanted" } else { "per_min" }]);
        let one = if self.checking { (now / 10.0).max(1.0) } else { self.one_machine(&self.answer).unwrap_or(1.0) };
        let mut set = None;
        let more = kit.button_at(ui, mid(x, 34.0), "+", Kind::Plain, true);
        if more.clicked() {
            set = Some(next_step(now, one, 1.0));
        }
        let field = mid(x - 70.0, 70.0);
        let less = kit.button_at(ui, mid(x - 104.0, 34.0), "−", Kind::Plain, true);
        if less.clicked() {
            set = Some(next_step(now, one, -1.0));
        }
        if !self.checking {
            kit.tip(more, &kit.say("planner.more"));
            kit.tip(less, &kit.say("planner.less"));
        }
        if self.checking {
            let words = kit.say("planner.wanted");
            let at = pos2(x - 116.0, on.center().y);
            kit.write(&p, at, Align2::RIGHT_CENTER, &words, BODY, SOFT, Weight::Regular);
        }
        kit.look.plate(&p, "field", field);
        let edit = egui::TextEdit::singleline(&mut self.amount)
            .font(Weight::Bold.font(BODY))
            .text_color(TEXT)
            .frame(egui::Frame::NONE)
            .align(Align2::RIGHT_CENTER);
        let r = ui.put(field.shrink2(vec2(9.0, 4.0)), edit);
        kit.spoken.borrow_mut().push(("amount".to_owned(), field, true));
        self.typing = r.has_focus();
        if r.lost_focus() {
            let typed = self.amount.replace(',', ".").parse::<f64>().ok();
            set = typed.filter(|n| *n > 0.0 && (n - now).abs() > 0.005).or(set);
            self.rest = REST;
        }
        if let Some(n) = set {
            let n = n.min(MOST);
            *(if self.checking { &mut self.wanted } else { &mut self.per_min }) = n;
            self.changed = true;
            next = Next::Ask;
        }
        next
    }

    /// The same plan as rows. It reads better when a line is long.
    fn rows(&mut self, ui: &mut Ui, kit: &Kit, mut room: Rect) {
        let head = cut_top(&mut room, 16.0);
        let keys = if self.checking {
            ["planner.col_product", "planner.have_line", "planner.need_line", "planner.keeps_up"]
        } else {
            ["planner.col_product", "planner.col_machines", "planner.col_makes", "planner.col_uses"]
        };
        let at = [0.0, 0.27, 0.54, 0.70].map(|part| room.left() + 10.0 + part * (room.width() - 24.0));
        let end = [at[1], at[2], at[3], room.right() - 20.0];
        for (key, x) in keys.iter().zip(at) {
            kit.write(ui.painter(), pos2(x, head.top()), Align2::LEFT_TOP, &kit.say(key), SMALL, SOFT, Weight::Medium);
        }
        let mut chosen = None;
        scrolled(ui, room, "rows", |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (i, (s, step)) in list(&self.answer["steps"]).iter().zip(&self.steps).enumerate() {
                let (on, r) = ui.allocate_exact_size(vec2(ui.available_width() - 6.0, 37.0), Sense::click());
                let hot = self.chosen == Some(i);
                let p = ui.painter();
                if hot || r.hovered() || r.has_focus() {
                    p.rect_filled(on, 3.0, GOLD.gamma_multiply(if hot { 0.17 } else { 0.07 }));
                }
                p.hline(on.x_range(), on.bottom(), Stroke::new(1.0, SOFT.gamma_multiply(0.16)));
                let picture = Rect::from_center_size(pos2(at[0] + 13.0, on.center().y), Vec2::splat(27.0));
                kit.draw_icon(p, &step.icon, picture, Color32::WHITE);
                let cell = |n: usize, by: f32, words: &str, colour: Color32, weight: Weight| {
                    let from = pos2(at[n] + by, on.top() + 8.0);
                    kit.write_in(p, from, end[n] - from.x - 8.0, words, BODY, colour, weight);
                };
                cell(0, 34.0, &step.title, TEXT, Weight::Bold);
                cell(1, 0.0, &step.line, TEXT, Weight::Regular);
                let main = text_of(&s["process"]["main"]);
                if self.checking {
                    cell(2, 0.0, &kit.words.number(num(&s["need"]), 1), TEXT, Weight::Regular);
                    let mut keeps = kit.words.per_min(text_of(&self.answer["product"]), num(&s["keeps_up_with"]));
                    if step.bad {
                        keeps = format!("{keeps} · {}", step.tag);
                    }
                    let weight = if step.bad { Weight::Bold } else { Weight::Regular };
                    cell(3, 0.0, &keeps, if step.bad { BAD } else { TEXT }, weight);
                } else {
                    let exact = num(&s["exact"]);
                    cell(2, 0.0, &kit.words.per_min(main, made(s, exact)), TEXT, Weight::Regular);
                    let uses: Vec<String> = list(&s["process"]["inputs"])
                        .iter()
                        .map(|i| {
                            let item = text_of(&i["item"]);
                            let amount = kit.words.amount(item, num(&i["per_min"]) * exact);
                            format!("{amount} {}", kit.words.name("item", item))
                        })
                        .collect();
                    cell(3, 0.0, &uses.join(", "), TEXT, Weight::Regular);
                }
                kit.speak(&r, &step.title, true);
                if r.clicked() {
                    chosen = Some(i);
                }
            }
        });
        self.chosen = chosen.or(self.chosen);
    }

    /// What isn't unlocked yet. True when the player wants to plan with the whole stage.
    fn missing(&self, ui: &mut Ui, kit: &Kit, room: Rect) -> bool {
        let room = kit.hollow(ui.painter(), room).shrink(8.0);
        inside(ui, room, "missing", |ui| {
            kit.text(ui, kit.say("planner.missing"), BIG, BAD, Weight::Bold);
            for m in list(&self.answer["missing"]) {
                let (item, unlock) = (text_of(&m["item"]), text_of(&m["unlock"]));
                let key = if unlock.is_empty() { "planner.missing_other" } else { "planner.missing_item" };
                let names = [kit.words.name("item", item), kit.words.name("unlock", unlock)];
                let words = kit.words.with(key, &[("item", &names[0]), ("unlock", &names[1])]);
                entry(ui, kit, &format!("item.{item}"), &words, "", TEXT);
            }
            ui.add_space(8.0);
            let words = kit.say("planner.missing_stage");
            !self.whole_stage && kit.button(ui, &words, Kind::Main, true, vec2(270.0, 38.0)).clicked()
        })
    }

    /// All products, to choose one.
    fn product_picker(&mut self, ui: &mut Ui, kit: &Kit, mut room: Rect) -> Next {
        let mut next = Next::Stay;
        let mut top = cut_top(&mut room, 36.0);
        // With large text there is only room for the search, which says the same.
        if top.width() > 700.0 {
            let words = kit.say("planner.choose");
            let at = top.left_center();
            top.min.x += kit.write(ui.painter(), at, Align2::LEFT_CENTER, &words, BIG, HEAD, Weight::Bold) + 18.0;
        }
        for (key, whole, wide) in [("planner.reach_stage", true, 150.0), ("planner.reach_now", false, 186.0)] {
            let on = Rect::from_min_max(pos2(top.right() - wide, top.top()), top.max);
            top.max.x = on.left() - 9.0;
            if toggle(ui, kit, on, &kit.say(key), self.whole_stage == whole).clicked() && self.whole_stage != whole {
                self.whole_stage = whole;
                next = self.change();
            }
        }
        kit.look.plate(ui.painter(), "field", top);
        fine::lens(ui.painter(), top.left_center() + vec2(18.0, 0.0));
        if self.search.is_empty() {
            let at = top.left_center() + vec2(36.0, 0.0);
            let words = kit.say("planner.search");
            kit.write(ui.painter(), at, Align2::LEFT_CENTER, &words, BODY, SOFT, Weight::Regular);
        }
        let edit = egui::TextEdit::singleline(&mut self.search)
            .font(Weight::Regular.font(BODY))
            .text_color(TEXT)
            .frame(egui::Frame::NONE)
            .align(Align2::LEFT_CENTER);
        ui.put(Rect::from_min_max(top.min + vec2(34.0, 4.0), top.max - vec2(8.0, 4.0)), edit);

        let part = self.search.trim().to_lowercase();
        let fits = |p: &&Value| kit.words.name("item", text_of(&p["item"])).to_lowercase().contains(&part);
        let found: Vec<&Value> = list(&self.products).iter().filter(fits).collect();
        let mut picked = None;
        scrolled(ui, room, "products", |ui| {
            if found.is_empty() {
                let why = if part.is_empty() { "planner.none_yet" } else { "planner.none_found" };
                kit.text(ui, kit.say(why), BODY, SOFT, Weight::Regular);
            }
            for (title, goal) in [("planner.for_stage", true), ("planner.rest", false)] {
                let of: Vec<&str> =
                    found.iter().filter(|p| yes(&p["goal"]) == goal).map(|p| text_of(&p["item"])).collect();
                if of.is_empty() {
                    continue;
                }
                kit.heading(ui, &kit.say(title));
                let wide = (ui.available_width() - 14.0) / 4.0;
                let size = vec2(ui.available_width(), of.len().div_ceil(4) as f32 * 52.0 + 6.0);
                let all = ui.allocate_exact_size(size, Sense::hover()).0;
                for (i, item) in of.iter().enumerate() {
                    let at = all.min + vec2((i % 4) as f32 * wide + 4.0, (i / 4) as f32 * 52.0 + 3.0);
                    let on = Rect::from_min_size(at, vec2(wide - 10.0, 43.0));
                    let name = kit.words.name("item", item);
                    if chip(ui, kit, on, &format!("item.{item}"), &name, false).clicked() {
                        picked = Some((*item).to_owned());
                    }
                }
            }
        });
        if let Some(item) = picked {
            self.product = item;
            self.per_min = 0.0;
            self.pins.clear();
            self.bring.clear();
            next = self.change();
        }
        next
    }

    // Totals, or the chosen machine

    fn right(&mut self, ui: &mut Ui, kit: &Kit, place: Rect) -> Next {
        let room = kit.hollow(ui.painter(), place);
        let mut asked = None;
        let about = self.chosen.map_or(0, |c| c + 1);
        scrolled(ui, room, &format!("side {about}"), |ui| {
            ui.spacing_mut().item_spacing.y = 5.0;
            if self.answer.is_null() {
                if !self.checking {
                    kit.text(ui, kit.say("planner.start"), BODY, SOFT, Weight::Regular);
                }
            } else if !list(&self.answer["missing"]).is_empty() {
            } else if let Some(s) = self.chosen.and_then(|c| self.answer["steps"].get(c)) {
                asked = self.about_step(ui, kit, s);
            } else if self.checking {
                self.about_line(ui, kit);
            } else {
                asked = self.about_plan(ui, kit);
            }
        });
        match asked {
            None => return Next::Stay,
            Some(Asked::Back) => {
                self.chosen = None;
                return Next::Stay;
            }
            Some(Asked::Follow(on)) => {
                self.followed = if on { self.asked.clone() } else { Value::Null };
                return Next::Stay;
            }
            Some(Asked::Fewer) => self.fewer = !self.fewer,
            Some(Asked::Pin(item, way)) => drop(self.pins.insert(item, way)),
            Some(Asked::Bring(item)) => self.bring.push(item),
            Some(Asked::MakeHere(item)) => self.bring.retain(|b| *b != item),
            Some(Asked::Lay(recipe, machine, count)) => {
                let wish = json!({"do": "blueprint_row", "recipe": recipe, "machine": machine, "count": count});
                return Next::Then(wish, kit.say("planner.laid"));
            }
        }
        self.change()
    }

    fn about_plan(&self, ui: &mut Ui, kit: &Kit) -> Option<Asked> {
        let (a, w) = (&self.answer, &kit.words);
        let mut asked = None;
        let mut machines: Vec<(&str, f64)> = vec![];
        for s in list(&a["steps"]) {
            let (id, n) = (text_of(&s["process"]["machine"]), num(&s["count"]));
            match machines.iter_mut().find(|m| m.0 == id) {
                Some(m) => m.1 += n,
                None => machines.push((id, n)),
            }
        }
        let count: f64 = machines.iter().map(|m| m.1).sum();
        let key = if count == 1.0 { "planner.one_building" } else { "planner.buildings" };
        title(ui, kit, &w.with(key, &[("n", &w.number(count, 0))]));
        let on = !self.followed.is_null() && self.followed == self.asked;
        let words = kit.say(if on { "planner.unfollow" } else { "planner.follow" });
        let wide = ui.available_width() - 8.0;
        if kit.button(ui, &words, Kind::Plain, true, vec2(wide, 32.0)).clicked() {
            asked = Some(Asked::Follow(!on));
        }
        for (id, n) in machines {
            entry(ui, kit, &format!("machine.{id}"), &w.name("machine", id), &w.number(n, 1), TEXT);
        }
        let r = kit.check(ui, &kit.say("planner.fewer"), self.fewer);
        if kit.tip(r, &kit.say("planner.fewer_tip")).clicked() {
            asked = Some(Asked::Fewer);
        }

        title(ui, kit, &kit.say("planner.force"));
        self.force(ui, kit);
        let mut engines: Vec<&str> = vec![];
        for e in list(&a["engines"]) {
            let id = text_of(&e["machine"]);
            if engines.is_empty() {
                kit.text(ui, kit.say("planner.engines"), SMALL, SOFT, Weight::Regular);
            }
            if !engines.contains(&id) {
                engines.push(id);
                entry(ui, kit, &format!("machine.{id}"), &w.name("machine", id), &w.number(num(&e["count"]), 0), TEXT);
            }
        }

        self.raw(ui, kit);
        if !list(&a["brought"]).is_empty() {
            title(ui, kit, &kit.say("planner.elsewhere"));
            for r in list(&a["brought"]) {
                amount(ui, kit, r, TEXT);
                let item = text_of(&r["item"]);
                let words = kit.say("planner.make_here");
                let wide = ui.available_width() - 8.0;
                if ui.push_id(item, |ui| kit.button(ui, &words, Kind::Plain, true, vec2(wide, 32.0)).clicked()).inner {
                    asked = Some(Asked::MakeHere(item.to_owned()));
                }
            }
        }
        let over = list(&a["left_over"]);
        if !over.is_empty() {
            title(ui, kit, &kit.say("planner.left_over"));
            for r in over {
                amount(ui, kit, r, if yes(&r["blocks"]) { BAD } else { TEXT });
            }
            let blocks = over.iter().any(|r| yes(&r["blocks"]));
            let (key, colour) =
                if blocks { ("planner.left_over_blocks", BAD) } else { ("planner.left_over_fine", SOFT) };
            kit.text(ui, kit.say(key), SMALL, colour, Weight::Regular);
        }
        title(ui, kit, &kit.say("planner.cost"));
        for c in list(&a["cost"]) {
            kit.price_line(ui, &json!({"item": c["item"], "need": c["amount"], "have": c["stock"]}));
        }
        asked
    }

    /// The hand stands on what is used on average, the light mark on the peak.
    fn force(&self, ui: &mut Ui, kit: &Kit) {
        let (peak, mean) = (num(&self.answer["peak_kw"]), num(&self.answer["power_kw"]));
        let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 92.0), Sense::hover());
        let p = ui.painter();
        // The scale ends a little above the peak, on a round number.
        let round = 10f64.powf(peak.max(1.0).log10().floor());
        let end = [1.2, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0].map(|n| n * round).into_iter().find(|n| *n > peak * 1.05);
        let end = end.unwrap_or(peak * 1.2);
        fine::gauge(p, on.min + vec2(50.0, 56.0), 40.0, (mean / end) as f32, (peak / end) as f32);
        let left = on.left() + 112.0;
        let wide = on.right() - left;
        let first = p.layout(kit.words.force(peak), Weight::Bold.font(BODY), TEXT, wide);
        let about = p.layout(kit.say("planner.force_peak"), Weight::Regular.font(SMALL), SOFT, wide);
        let then = p.layout(
            kit.words.with("planner.force_mean", &[("n", &kit.words.force(mean))]),
            Weight::Regular.font(SMALL),
            SOFT,
            wide,
        );
        let top = on.top() + 6.0;
        let middle = top + first.size().y;
        let below = middle + about.size().y + 5.0;
        p.galley(pos2(left, top), first, TEXT);
        p.galley(pos2(left, middle), about, SOFT);
        p.galley(pos2(left, below), then, SOFT);
    }

    fn raw(&self, ui: &mut Ui, kit: &Kit) {
        let raw = list(&self.answer["raw"]);
        if !raw.is_empty() {
            title(ui, kit, &kit.say("planner.raw"));
        }
        for r in raw {
            amount(ui, kit, r, TEXT);
        }
    }

    fn about_step(&self, ui: &mut Ui, kit: &Kit, s: &Value) -> Option<Asked> {
        let (w, p) = (&kit.words, &s["process"]);
        let mut asked = None;
        let wide = ui.available_width() - 8.0;
        if kit.button(ui, &kit.say("planner.back"), Kind::Plain, true, vec2(wide, 34.0)).clicked() {
            asked = Some(Asked::Back);
        }
        let step = &self.steps[self.chosen?];
        let main = text_of(&p["main"]);
        let machine = text_of(&p["machine"]);
        title(ui, kit, &step.title);
        entry(ui, kit, &format!("machine.{machine}"), &step.line, "", TEXT);
        let machines = num(&s[if self.checking { "need" } else { "exact" }]);
        if self.checking {
            pair(ui, kit, "planner.need_line", &w.number(num(&s["need"]), 1));
            let keeps = w.per_min(text_of(&self.answer["product"]), num(&s["keeps_up_with"]));
            pair(ui, kit, "planner.keeps_up", &keeps);
            if step.bad {
                kit.text(ui, add_words(kit, s), BODY, BAD, Weight::Bold);
            }
            if num(&s["idle"]) > 0.0 {
                kit.text(ui, why(kit, s), BODY, BAD, Weight::Regular);
            }
        } else {
            let (on, _) = ui.allocate_exact_size(vec2(wide, 22.0), Sense::hover());
            let words = w.with("planner.busy", &[("n", &w.number(num(&s["load_pct"]), 0))]);
            let used =
                kit.write(ui.painter(), on.right_center(), Align2::RIGHT_CENTER, &words, SMALL, TEXT, Weight::Medium);
            let bar = Rect::from_min_max(on.min + vec2(0.0, 6.0), on.max - vec2(used + 12.0, 6.0));
            kit.bar(ui.painter(), bar, step.load, GOLD);
        }
        pair(ui, kit, "planner.force_step", &w.force(num(&p["power_kw"]) * machines));
        for (side, key) in [("outputs", "planner.step_makes"), ("inputs", "planner.step_uses")] {
            if list(&p[side]).is_empty() {
                continue;
            }
            title(ui, kit, &kit.say(key));
            for x in list(&p[side]) {
                let item = text_of(&x["item"]);
                let rate = w.per_min(item, num(&x["per_min"]) * machines);
                entry(ui, kit, &format!("item.{item}"), &w.name("item", item), &rate, TEXT);
                if let Some(words) = self.carrier(kit, item) {
                    kit.text(ui, words, SMALL, SOFT, Weight::Regular);
                }
            }
        }
        if self.checking || p["kind"] == "power" {
            return asked;
        }
        if p["kind"] != "extract" {
            let (of, on) = text_of(&p["id"]).split_once('@').unwrap_or_default();
            let count = num(&s["count"]).max(1.0);
            ui.add_space(6.0);
            let words = w.with("planner.lay", &[("n", &w.number(count, 0))]);
            let r = kit.button(ui, &words, Kind::Main, true, vec2(wide, 34.0));
            if kit.tip(r, &kit.say("planner.lay_tip")).clicked() {
                asked = Some(Asked::Lay(of.to_owned(), on.to_owned(), count));
            }
        }
        let ways = list(&self.answer["choices"][main]);
        if ways.len() > 1 {
            title(ui, kit, &kit.say("planner.ways"));
            for way in ways {
                let way = text_of(way);
                let (of, machine) = way.split_once('@').unwrap_or((way, ""));
                let words = if p["kind"] == "extract" { w.name("machine", machine) } else { w.name("recipe", of) };
                let (on, _) = ui.allocate_exact_size(vec2(wide, 40.0), Sense::hover());
                let here = p["id"] == way;
                let r = chip(ui, kit, on.shrink2(vec2(4.0, 2.0)), &format!("machine.{machine}"), &words, here);
                if r.clicked() && !here {
                    asked = Some(Asked::Pin(main.to_owned(), way.to_owned()));
                }
            }
        }
        if main != self.product {
            ui.add_space(6.0);
            let r = kit.button(ui, &kit.say("planner.bring"), Kind::Plain, true, vec2(wide, 34.0));
            if kit.tip(r, &kit.say("planner.bring_tip")).clicked() {
                asked = Some(Asked::Bring(main.to_owned()));
            }
        }
        asked
    }

    fn carrier(&self, kit: &Kit, item: &str) -> Option<String> {
        let with = |f: &&Value| f["item"] == item && !text_of(&f["carrier"]).is_empty();
        let flow = list(&self.answer["flows"]).iter().find(with)?;
        let lanes = num(&flow["lanes"]);
        let belt = kit.words.name("transport", text_of(&flow["carrier"]));
        let key = if lanes > 1.0 { "planner.on_many" } else { "planner.on" };
        Some(kit.words.with(key, &[("n", &kit.words.number(lanes, 1)), ("belt", &belt)]))
    }

    fn about_line(&self, ui: &mut Ui, kit: &Kit) {
        let (a, w) = (&self.answer, &kit.words);
        let product = text_of(&a["product"]);
        let (makes, wanted) = (num(&a["makes"]), num(&a["wanted"]));
        let narrow = list(&a["narrow"]);
        kit.text(ui, w.with("planner.makes_now", &[("n", &w.per_min(product, makes))]), BIG, HEAD, Weight::Bold);
        let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 14.0), Sense::hover());
        let colour = if narrow.is_empty() { GOLD } else { BAD };
        kit.bar(ui.painter(), on, (makes / wanted.max(0.001)) as f32, colour);
        if narrow.is_empty() {
            entry(ui, kit, "ui.tick", &kit.say("planner.enough"), "", TEXT);
        } else {
            title(ui, kit, &kit.say("planner.falls_short"));
        }
        for n in narrow {
            let enough = w.per_min(product, num(&n["keeps_up_with"]));
            let about = text_of(&n["about"]);
            let words = |key: &str, item: &str| w.with(key, &[("item", &w.name("item", item)), ("n", &enough)]);
            match text_of(&n["kind"]) {
                "power" => entry(ui, kit, "ui.power", &words("planner.narrow_power", ""), "", TEXT),
                "belt" => entry(ui, kit, "ui.belt", &words("planner.narrow_belt", about), "", TEXT),
                _ => {
                    if let Some(s) = list(&a["steps"]).iter().find(|s| s["process"]["id"] == about) {
                        let main = text_of(&s["process"]["main"]);
                        let words = words("planner.narrow_machines", main);
                        entry(ui, kit, &format!("item.{main}"), &words, "", TEXT);
                        kit.text(ui, add_words(kit, s), SMALL, BAD, Weight::Bold);
                    }
                }
            }
        }
        if !narrow.is_empty() && makes <= 0.0 {
            kit.text(ui, kit.say("planner.stops"), BODY, BAD, Weight::Regular);
        }
        title(ui, kit, &kit.say("planner.force"));
        pair(ui, kit, "planner.force_have", &w.force(num(&a["power_have_kw"])));
        pair(ui, kit, "planner.force_need", &w.force(num(&a["power_need_kw"])));
        self.raw(ui, kit);
    }
}

/// What was pressed on the right side.
enum Asked {
    Back,
    Follow(bool),
    Fewer,
    Pin(String, String),
    Bring(String),
    MakeHere(String),
    /// This many machines of a recipe come into the hands as a ready row.
    Lay(String, String, f64),
}

/// What so many machines of a step make of their main product.
fn made(s: &Value, machines: f64) -> f64 {
    let main = |o: &&Value| o["item"] == s["process"]["main"];
    list(&s["process"]["outputs"]).iter().find(main).map_or(0.0, |o| num(&o["per_min"]) * machines)
}

/// The next whole number of machines, up or down.
fn next_step(amount: f64, one: f64, way: f64) -> f64 {
    let machines = amount / one;
    let next = if way > 0.0 { (machines + 0.001).floor() + 1.0 } else { (machines - 0.001).ceil() - 1.0 };
    next.max(1.0) * one
}

fn why(kit: &Kit, s: &Value) -> String {
    let key = format!("planner.why_{}", text_of(&s["why"]));
    let key = if kit.words.knows(&key) { key.as_str() } else { "planner.standing_still" };
    kit.words.with(key, &[("n", &kit.words.number(num(&s["idle"]), 1))])
}

fn add_words(kit: &Kit, s: &Value) -> String {
    let machine = kit.words.name("machine", text_of(&s["process"]["machine"]));
    kit.words.with("planner.add", &[("n", &kit.words.number(num(&s["add"]), 1)), ("machine", &machine)])
}

fn title(ui: &mut Ui, kit: &Kit, words: &str) {
    ui.add_space(5.0);
    kit.heading(ui, words);
    ui.spacing_mut().item_spacing.y = 5.0;
}

fn pair(ui: &mut Ui, kit: &Kit, key: &str, value: &str) {
    let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 22.0), Sense::hover());
    let p = ui.painter();
    kit.write(p, on.left_center(), Align2::LEFT_CENTER, &kit.say(key), BODY, SOFT, Weight::Regular);
    kit.write(p, on.right_center(), Align2::RIGHT_CENTER, value, BODY, TEXT, Weight::Bold);
}

fn amount(ui: &mut Ui, kit: &Kit, r: &Value, colour: Color32) {
    let item = text_of(&r["item"]);
    let rate = kit.words.amount(item, num(&r["per_min"]));
    entry(ui, kit, &format!("item.{item}"), &kit.words.name("item", item), &rate, colour);
}

/// A picture, words that may take several lines, and a number.
fn entry(ui: &mut Ui, kit: &Kit, icon: &str, words: &str, value: &str, colour: Color32) {
    let wide = ui.available_width() - 8.0;
    let p = ui.painter().clone();
    let number = p.layout_no_wrap(value.to_owned(), Weight::Bold.font(BODY), colour);
    let room = wide - 36.0 - if value.is_empty() { 0.0 } else { number.size().x + 10.0 };
    let galley = p.layout(words.to_owned(), Weight::Regular.font(BODY), TEXT, room);
    let (on, _) = ui.allocate_exact_size(vec2(wide, galley.size().y.max(29.0)), Sense::hover());
    let picture = Rect::from_center_size(on.left_center() + vec2(14.0, 0.0), Vec2::splat(28.0));
    kit.draw_icon(&p, icon, picture, Color32::WHITE);
    p.galley(on.left_center() + vec2(36.0, 1.0 - galley.size().y / 2.0), galley, TEXT);
    p.galley(on.right_center() + vec2(-number.size().x, 1.0 - number.size().y / 2.0), number, colour);
}

/// One half of a switch.
fn toggle(ui: &Ui, kit: &Kit, on: Rect, words: &str, chosen: bool) -> Response {
    let r = ui.interact(on, ui.scope_id().with(words), Sense::click());
    let near = r.hovered() || r.has_focus();
    let plate = if chosen {
        "slot_hot"
    } else if near {
        "button_over"
    } else {
        "button"
    };
    kit.look.plate(ui.painter(), plate, on.expand(if chosen { 4.0 } else { 3.0 }));
    let colour = if chosen { fine::OPEN } else { SOFT };
    kit.write(ui.painter(), on.center(), Align2::CENTER_CENTER, words, BODY, colour, Weight::Medium);
    kit.speak(&r, words, true);
    r
}

/// A plate with a picture and a name.
fn chip(ui: &Ui, kit: &Kit, on: Rect, icon: &str, words: &str, chosen: bool) -> Response {
    let kind = if chosen { Card::Chosen } else { Card::Plain };
    let r = kit.card(ui, on, ui.scope_id().with((icon, words)), words, kind);
    let p = ui.painter();
    let side = on.height() - 9.0;
    let picture = Rect::from_center_size(on.left_center() + vec2(8.0 + side / 2.0, 0.0), Vec2::splat(side));
    kit.draw_icon(p, icon, picture, Color32::WHITE);
    let x = picture.right() + 7.0;
    kit.write_in(p, pos2(x, on.center().y - 9.5), on.right() - x - 6.0, words, BODY, TEXT, Weight::Medium);
    r
}
