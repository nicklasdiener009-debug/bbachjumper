//! The notebook: a page with the rule for each step taken, the achievements, and the factory as
//! it stands.

use crate::kit::*;
use crate::look::*;
use crate::measured;
use crate::record::{Record, KEPT};
use crate::{Door, Next};
use egui::{vec2, Align2, Color32, Rect, Sense, Stroke, Ui, Vec2};
use serde_json::{json, Value};

/// The page about the factory as it stands.
const FACTORY: &str = "factory";
const AWARDS: &str = "awards";

#[derive(Default)]
pub struct Notebook {
    pages: Value,
    factory: Value,
    /// The next step of the factory page that is being put together again, one a picture.
    step: Option<u64>,
    chosen: String,
    awards: Value,
    seen: bool,
}

impl Notebook {
    pub fn refresh(&mut self, door: &dyn Door) {
        let mut answer = door.ask(&json!({"ask": "notebook"}));
        self.pages = answer["pages"].take();
        self.awards = answer["awards"].take();
        if self.chosen.is_empty() {
            // The page of the lesson that runs, else the newest.
            let lesson = door.ask(&json!({"ask": "lesson"}));
            let newest = list(&self.pages).last().map_or("", |p| text_of(&p["unlock"]));
            let now = text_of(&lesson["unlock"]);
            self.chosen = if now.is_empty() { newest } else { now }.to_owned();
        }
        if self.chosen != FACTORY {
            self.step = None;
        } else if self.factory.is_null() {
            self.factory = door.ask(&json!({"ask": "factory"}));
        } else if self.step.is_none() {
            self.step = Some(0);
        }
    }

    /// Asked every picture: one step of the page that is being put together. In one piece it was
    /// felt in a large factory.
    pub fn stride(&mut self, door: &dyn Door) {
        let Some(step) = self.step else { return };
        let answer = door.ask(&json!({"ask": "factory", "step": step}));
        if answer["more"] == true {
            self.step = Some(step + 1);
        } else {
            (self.factory, self.step) = (answer, None);
        }
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, record: &Record) -> Next {
        let w = kit.window(ui, &kit.say("notebook.title"), vec2(1080.0, 664.0));
        let mut room = w.room;
        // The second column of the menus starts 376 to the right of the first.
        let left = cut_left(&mut room, 300.0);
        self.contents(ui, kit, left);
        room.min.x = left.left() + 376.0;
        self.page(ui, kit, record, room);
        if w.closed {
            Next::Close
        } else {
            Next::Stay
        }
    }

    fn contents(&mut self, ui: &mut Ui, kit: &Kit, place: Rect) {
        let mut chosen = None;
        let mut place = place;
        // Stays in sight however far the pages are turned.
        let mut head = ui.new_child(egui::UiBuilder::new().max_rect(cut_top(&mut place, 37.0)));
        self.row(&mut head, kit, FACTORY, &kit.say("notebook.factory"), &mut chosen);
        let mut head = ui.new_child(egui::UiBuilder::new().max_rect(cut_top(&mut place, 37.0)));
        self.row(&mut head, kit, AWARDS, &kit.say("notebook.awards"), &mut chosen);
        scrolled(ui, place, "pages", |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let mut stage = "";
            for page in list(&self.pages) {
                if page["stage"] != stage {
                    stage = text_of(&page["stage"]);
                    ui.add_space(4.0);
                    kit.heading(ui, &kit.words.name("stage", stage));
                    ui.spacing_mut().item_spacing.y = 2.0;
                }
                let id = text_of(&page["unlock"]);
                self.row(ui, kit, id, &kit.words.name("unlock", id), &mut chosen);
            }
        });
        self.seen = true;
        if let Some(id) = chosen {
            self.chosen = id;
        }
    }

    fn row(&self, ui: &mut Ui, kit: &Kit, id: &str, words: &str, chosen: &mut Option<String>) {
        let (on, _) = ui.allocate_exact_size(vec2(ui.available_width() - 6.0, 31.0), Sense::hover());
        let hot = id == self.chosen;
        let kind = if hot { Card::Chosen } else { Card::Plain };
        let r = kit.entry(ui, on, ui.scope_id().with(id), words, kind);
        let (weight, ink) = if hot { (Weight::Bold, measured::BONE) } else { (Weight::Regular, measured::DIM) };
        kit.write_in(ui.painter(), on.min + vec2(13.0, 5.0), on.width() - 18.0, words, BODY, ink, weight);
        if hot && !self.seen && id != FACTORY && id != AWARDS {
            r.scroll_to_me(Some(egui::Align::Center));
        }
        if r.clicked() {
            *chosen = Some(id.to_owned());
        }
    }

    fn page(&self, ui: &mut Ui, kit: &Kit, record: &Record, place: Rect) {
        // Each page starts at its own top.
        scrolled(ui, place, &format!("page {}", self.chosen), |ui| {
            if self.chosen == FACTORY {
                self.factory(ui, kit, record);
                return;
            }
            if self.chosen == AWARDS {
                self.awards(ui, kit);
                return;
            }
            if self.chosen.is_empty() {
                kit.text(ui, kit.say("notebook.empty"), BODY, SOFT, Weight::Regular);
                return;
            }
            let name = kit.words.name("unlock", &self.chosen);
            kit.text(ui, name, measured::PLACE, HEAD, Weight::Title);
            ui.add_space(8.0);
            let lesson = kit.words.text("unlock", &self.chosen, "lesson");
            ui.set_max_width(ui.available_width().min(560.0));
            kit.text(ui, lesson, BIG, TEXT, Weight::Regular);
            ui.add_space(18.0);
            // What the step brought.
            if let Some(page) = list(&self.pages).iter().find(|p| p["unlock"] == self.chosen.as_str()) {
                super::stage::gives(ui, kit, &page["gives"]);
            }
        });
    }

    fn awards(&self, ui: &mut Ui, kit: &Kit) {
        let all = list(&self.awards);
        kit.heading(ui, &kit.say("notebook.awards"));
        let earned = all.iter().filter(|a| a["have"] == a["need"]).count();
        let count = [("n", earned.to_string()), ("all", all.len().to_string())];
        let count: Vec<(&str, &str)> = count.iter().map(|(k, v)| (*k, v.as_str())).collect();
        kit.text(ui, kit.words.with("notebook.awards_count", &count), BODY, TEXT, Weight::Bold);
        ui.add_space(8.0);
        for a in all {
            let id = text_of(&a["id"]);
            let done = a["have"] == a["need"];
            let (on, r) = ui.allocate_exact_size(vec2(ui.available_width() - 14.0, 66.0), Sense::hover());
            let p = ui.painter();
            let name = kit.say(&format!("award.{id}"));
            let colour = if done { HEAD } else { SOFT };
            kit.write_in(p, on.min, on.width() - 110.0, &name, measured::ITEM, colour, Weight::Title);
            let about = kit.say(&format!("award.{id}.about"));
            kit.write_in(p, on.min + vec2(0.0, 27.0), on.width(), &about, SMALL, SOFT, Weight::Regular);
            if !done {
                let n = kit.words.have_of_need(num(&a["have"]), num(&a["need"]));
                kit.write(p, on.right_top(), Align2::RIGHT_TOP, &n, BODY, SOFT, Weight::Medium);
            }
            let need = num(&a["need"]).max(1.0);
            let from = on.left_top() + vec2(0.0, 52.0);
            measured::rule(p, from, on.width(), 0.45, false);
            let part = (num(&a["have"]) / need).clamp(0.0, 1.0) as f32;
            measured::lit_line(p, from, from + vec2(on.width() * part, 0.0), measured::STROKE, 1.0);
            kit.speak(&r, &name, true);
        }
    }

    fn factory(&self, ui: &mut Ui, kit: &Kit, record: &Record) {
        let a = &self.factory;
        let line = |ui: &mut Ui, icon: &str, words: &str, colour| {
            let (on, r) = ui.allocate_exact_size(vec2(ui.available_width() - 6.0, 27.0), Sense::hover());
            let p = ui.painter();
            kit.draw_icon(p, icon, Rect::from_min_size(on.min + vec2(0.0, 2.0), Vec2::splat(23.0)), Color32::WHITE);
            kit.write_in(p, on.min + vec2(32.0, 3.0), on.width() - 34.0, words, BODY, colour, Weight::Regular);
            kit.speak(&r, words, true);
        };
        kit.heading(ui, &kit.say("notebook.factory"));
        let (all, working) = (num(&a["machines"]), num(&a["working"]));
        if all < 1.0 {
            kit.text(ui, kit.say("notebook.no_machines"), BODY, SOFT, Weight::Regular);
            return;
        }
        let count = |n: f64| kit.words.number(n, 0);
        let sum = kit.words.with("notebook.running", &[("working", &count(working)), ("all", &count(all))]);
        kit.text(ui, sum, BODY, TEXT, Weight::Bold);
        force_graph(ui, kit, record);
        let roots = list(&a["roots"]);
        if !roots.is_empty() {
            ui.add_space(8.0);
            kit.heading(ui, &kit.say("notebook.roots"));
            roots.iter().for_each(|r| line(ui, "ui.warning", &super::glance::root(kit, r), BAD));
            ui.add_space(8.0);
        }
        for t in list(&a["troubles"]) {
            line(ui, "ui.warning", &trouble(kit, t), BAD);
        }
        ui.add_space(8.0);
        kit.heading(ui, &kit.say("notebook.machines"));
        for g in list(&a["groups"]) {
            let (machine, item) = (text_of(&g["machine"]), text_of(&g["item"]));
            let name = kit.words.name("machine", machine);
            let (working, all) = (count(num(&g["working"])), count(num(&g["count"])));
            let mut words =
                kit.words.with("notebook.group", &[("machine", &name), ("working", &working), ("all", &all)]);
            // A generator makes force, which is summed up below.
            if !item.is_empty() && item != "$power" {
                let made = kit.words.per_min(item, num(&g["made"]));
                let item = kit.words.name("item", item);
                words = kit.words.with("notebook.group_makes", &[("group", &words), ("item", &item), ("made", &made)]);
            }
            if let Some(share) = record.uptime(list(&g["ids"]).iter().map(|e| num(e) as u64)) {
                let share = share.to_string();
                words = kit.words.with("notebook.uptime", &[("group", &words), ("n", &share)]);
            }
            let icon = if item.is_empty() || item == "$power" { "ui.power".to_owned() } else { format!("item.{item}") };
            line(ui, &icon, &words, TEXT);
        }
        let (used, given) = (num(&a["force_used_kw"]), num(&a["force_given_kw"]));
        let force = [("used", kit.words.force(used)), ("given", kit.words.force(given))];
        let force: Vec<(&str, &str)> = force.iter().map(|(k, v)| (*k, v.as_str())).collect();
        line(ui, "ui.power", &kit.words.with("notebook.force", &force), TEXT);
        if !a["noise"].is_null() {
            let far = |v: &Value| kit.words.number(num(v), 0);
            let words = kit.words.with("notebook.heard", &[("m", &far(&a["noise"]["heard_m"]))]);
            line(ui, "ui.warning", &words, TEXT);
            for loud in list(&a["noise"]["loudest"]) {
                let name = kit.words.name("machine", text_of(&loud[0]));
                let words = kit.words.with("notebook.loud", &[("machine", &name), ("m", &far(&loud[1]))]);
                line(ui, "ui.power", &words, SOFT);
            }
        }
        ui.add_space(8.0);
        kit.heading(ui, &kit.say("notebook.per_min"));
        for i in list(&a["items"]) {
            let item = text_of(&i["item"]);
            let (made, used) = (num(&i["made"]), num(&i["used"]));
            let short = yes(&i["short"]);
            let key = if short { "notebook.flow_short" } else { "notebook.flow" };
            let gaps = [
                ("item", kit.words.name("item", item)),
                ("made", kit.words.per_min(item, made)),
                ("used", kit.words.per_min(item, used)),
                ("can", kit.words.per_min(item, num(&i["could_make"]))),
                ("want", kit.words.per_min(item, num(&i["could_use"]))),
            ];
            let gaps: Vec<(&str, &str)> = gaps.iter().map(|(k, v)| (*k, v.as_str())).collect();
            line(ui, &format!("item.{item}"), &kit.words.with(key, &gaps), if short { BAD } else { TEXT });
            if !i["more"].is_null() {
                let machine = kit.words.name("machine", text_of(&i["more"]["machine"]));
                let more = count(num(&i["more"]["count"]));
                let words = kit.words.with("notebook.build_more", &[("count", &more), ("machine", &machine)]);
                line(ui, "ui.warning", &words, SOFT);
            }
        }
    }
}

/// The force the machines took and could have had, over the last ten minutes.
fn force_graph(ui: &mut Ui, kit: &Kit, record: &Record) {
    let Some(&(used, given)) = record.force.back() else { return };
    ui.add_space(8.0);
    kit.heading(ui, &kit.say("notebook.force_graph"));
    let now = [("used", kit.words.force(used.into())), ("given", kit.words.force(given.into()))];
    let now: Vec<(&str, &str)> = now.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let words = kit.words.with("notebook.force_now", &now);
    kit.text(ui, words.clone(), BODY, if used > given { BAD } else { TEXT }, Weight::Medium);
    let (on, r) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 120.0), Sense::hover());
    kit.speak(&r, &words, true);
    let inner = on.shrink2(vec2(0.0, 10.0));
    // A tick for every minute.
    measured::rule(ui.painter(), inner.left_bottom(), inner.width(), 0.45, false);
    let top = record.force.iter().fold(1.0f32, |top, (u, g)| top.max(*u).max(*g));
    // The newest stands at the right; an empty left is time not seen yet.
    let line = |of: fn(&(f32, f32)) -> f32, colour| {
        let way = record.force.iter().rev().enumerate().map(|(back, look)| {
            let shown = record.force.len().clamp(12, KEPT);
            let x = inner.right() - inner.width() * back as f32 / (shown - 1) as f32;
            egui::pos2(x, inner.bottom() - inner.height() * of(look) / top)
        });
        ui.painter().add(egui::Shape::line(way.collect(), Stroke::new(2.0, colour)));
    };
    line(|l| l.1, GOOD);
    line(|l| l.0, GOLD);
    ui.add_space(8.0);
}

/// One kind of trouble in words: how many of which machine, why they stand, and where the nearest is.
pub(super) fn trouble(kit: &Kit, t: &Value) -> String {
    let (machine, state, about) = (text_of(&t["machine"]), text_of(&t["state"]), text_of(&t["about"]));
    let any = if about.is_empty() && matches!(state, "waiting" | "blocked") { ".any" } else { "" };
    let item = kit.words.name("item", about);
    let words = kit.words.with(&format!("machine.state.{state}{any}"), &[("item", &item)]);
    let name = kit.words.name("machine", machine);
    let count = kit.words.number(num(&t["count"]), 0);
    let words = kit.words.with("notebook.trouble", &[("count", &count), ("machine", &name), ("state", &words)]);
    if t["nearest"].is_null() {
        return words;
    }
    let way = kit.say(&format!("notebook.way.{}", num(&t["nearest"]["eighth"])));
    let far = kit.words.number(num(&t["nearest"]["m"]), 0);
    kit.words.with("notebook.nearest", &[("trouble", &words), ("m", &far), ("way", &way)])
}
