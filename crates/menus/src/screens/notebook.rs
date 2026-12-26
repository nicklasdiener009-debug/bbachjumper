//! The notebook found in the ruins: one page for each step taken. The lesson of a page comes
//! first, because it holds the rule; the old builder's words under it hold the story.

use crate::kit::*;
use crate::look::*;
use crate::record::{Record, KEPT};
use crate::{Door, Next};
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Ui, Vec2};
use serde_json::{json, Value};

/// How the page is found that tells how a stage began.
const STAGE: &str = "stage:";
/// The page that the builder of today writes: the factory as it stands.
const FACTORY: &str = "factory";
const AWARDS: &str = "awards";

#[derive(Default)]
pub struct Notebook {
    pages: Value,
    factory: Value,
    stage: String,
    chosen: String,
    awards: Value,
    seen: bool,
}

impl Notebook {
    pub fn refresh(&mut self, door: &dyn Door) {
        let mut answer = door.ask(&json!({"ask": "notebook"}));
        self.stage = text_of(&answer["stage"]).to_owned();
        self.pages = answer["pages"].take();
        self.awards = answer["awards"].take();
        if self.chosen.is_empty() {
            // The page of the lesson that runs, else the newest.
            let lesson = door.ask(&json!({"ask": "lesson"}));
            let newest = list(&self.pages).last().map_or("", |p| text_of(&p["unlock"]));
            let now = text_of(&lesson["unlock"]);
            self.chosen = if now.is_empty() { newest } else { now }.to_owned();
        }
        if self.chosen == FACTORY {
            self.factory = door.ask(&json!({"ask": "factory"}));
        }
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, record: &Record) -> Next {
        let w = kit.window(ui, &kit.say("notebook.title"), vec2(1080.0, 664.0));
        let mut room = w.room;
        let left = cut_left(&mut room, 288.0);
        self.contents(ui, kit, left);
        let x = room.left() + 2.0;
        ui.painter().vline(x, room.y_range(), Stroke::new(1.0, SOFT.gamma_multiply(0.3)));
        room.min.x += 34.0;
        room.max.x -= 24.0;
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
                    self.row(ui, kit, &format!("{STAGE}{stage}"), &kit.say("notebook.beginning"), &mut chosen);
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
        let (on, r) = ui.allocate_exact_size(vec2(ui.available_width() - 6.0, 31.0), Sense::click());
        let hot = id == self.chosen;
        let near = r.hovered() || r.has_focus();
        let p = ui.painter();
        if hot || near {
            p.rect_filled(on, 3.0, GOLD.gamma_multiply(if hot { 0.17 } else { 0.07 }));
        }
        if hot {
            p.rect_filled(Rect::from_min_size(on.min, vec2(3.0, on.height())), 1.0, GOLD);
        }
        let weight = if hot { Weight::Bold } else { Weight::Regular };
        kit.write_in(p, on.min + vec2(13.0, 5.0), on.width() - 18.0, words, BODY, TEXT, weight);
        kit.speak(&r, words, true);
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
            let headline = |ui: &mut Ui, words: &str| {
                let (on, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
                let p = ui.painter();
                kit.write(p, on.left_center(), Align2::LEFT_CENTER, words, 38.0, HEAD, Weight::Title);
                p.hline(on.x_range(), on.bottom(), Stroke::new(1.0, HEAD.gamma_multiply(0.35)));
                ui.add_space(8.0);
            };
            // Old writing, larger and with room to breathe.
            let story = |ui: &mut Ui, words: &str| {
                kit.text(ui, words, 23.0, TEXT.gamma_multiply(0.92), Weight::Title);
                ui.add_space(8.0);
            };
            if let Some(stage) = self.chosen.strip_prefix(STAGE) {
                headline(ui, &kit.words.name("stage", stage));
                story(ui, kit.words.text("stage", stage, "goal"));
                if stage != self.stage {
                    story(ui, kit.words.text("stage", stage, "done"));
                }
                return;
            }
            headline(ui, &kit.words.name("unlock", &self.chosen));
            let lesson = kit.words.text("unlock", &self.chosen, "lesson").to_owned();
            let wide = ui.available_width() - 6.0;
            let galley = ui.painter().layout(lesson, Weight::Regular.font(19.0), TEXT, wide - 40.0);
            let (on, _) = ui.allocate_exact_size(vec2(wide, galley.size().y + 30.0), Sense::hover());
            kit.look.plate(ui.painter(), "sunk", on);
            ui.painter().galley(pos2(on.left() + 20.0, on.top() + 14.0), galley, TEXT);
            ui.add_space(12.0);
            story(ui, kit.words.text("unlock", &self.chosen, "story"));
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
            let (on, r) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 58.0), Sense::hover());
            let p = ui.painter();
            kit.look.plate(p, if done { "card_hot" } else { "card_off" }, on.shrink(2.0));
            let under = if done { GOLD } else { SOFT.gamma_multiply(0.5) };
            crate::fine::gear(p, on.left_center() + vec2(30.0, 0.0), 15.0, under, crate::fine::PLATE);
            let name = kit.say(&format!("award.{id}"));
            let x = on.left() + 62.0;
            let colour = if done { HEAD } else { SOFT };
            kit.write_in(p, pos2(x, on.top() + 8.0), on.width() - 160.0, &name, BODY, colour, Weight::Bold);
            let about = kit.say(&format!("award.{id}.about"));
            kit.write_in(p, pos2(x, on.top() + 32.0), on.width() - 160.0, &about, SMALL, SOFT, Weight::Regular);
            if !done {
                let n = kit.words.have_of_need(num(&a["have"]), num(&a["need"]));
                let at = on.right_center() - vec2(16.0, 0.0);
                kit.write(p, at, Align2::RIGHT_CENTER, &n, BODY, SOFT, Weight::Medium);
            }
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
            let (machine, state, about) = (text_of(&t["machine"]), text_of(&t["state"]), text_of(&t["about"]));
            let any = if about.is_empty() && matches!(state, "waiting" | "blocked") { ".any" } else { "" };
            let item = kit.words.name("item", about);
            let words = kit.words.with(&format!("machine.state.{state}{any}"), &[("item", &item)]);
            let name = kit.words.name("machine", machine);
            let count = count(num(&t["count"]));
            let mut words =
                kit.words.with("notebook.trouble", &[("count", &count), ("machine", &name), ("state", &words)]);
            if !t["nearest"].is_null() {
                let way = kit.say(&format!("notebook.way.{}", num(&t["nearest"]["eighth"])));
                let far = kit.words.number(num(&t["nearest"]["m"]), 0);
                words = kit.words.with("notebook.nearest", &[("trouble", &words), ("m", &far), ("way", &way)]);
            }
            line(ui, "ui.warning", &words, BAD);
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
    kit.look.plate(ui.painter(), "sunk", on);
    let inner = on.shrink2(vec2(10.0, 10.0));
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
