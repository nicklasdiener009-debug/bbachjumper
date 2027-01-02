//! Where the team stands: the road through all stages, and beside it the chosen step or great delivery, with what it takes,
//! what the team has of that, and the goal that the team can make of it.

use super::guild::{comes, heading, missing};
use super::road::{brought, delivered, house, partly, Look, Road};
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::{Door, Next};
use egui::{pos2, vec2, Align, Align2, Color32, Painter, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};
use std::collections::BTreeSet;

/// What a great delivery is called as a goal, before the id of its stage.
pub const DELIVERY: &str = "delivery:";
/// The most steps of a way that are shown beside each other.
const WAY: usize = 7;

pub fn gate(stage: &str) -> String {
    format!("{DELIVERY}{stage}")
}

/// The great deliveries between the team and this step or great delivery, itself among them.
pub fn gates<'a>(about: &'a Value, to: &str) -> impl Iterator<Item = &'a Value> {
    let chapters = list(&about["chapters"]);
    let of = |stage: &str| chapters.iter().position(|c| c["id"] == stage);
    let step = || list(&about["steps"]).iter().find(|s| s["id"] == to);
    let before = match to.strip_prefix(DELIVERY) {
        Some(stage) => of(stage).map(|n| n + 1),
        None => step().and_then(|s| of(text_of(&s["stage"]))),
    };
    chapters.iter().take(before.unwrap_or(0)).filter(|c| c["state"] != "done")
}

/// What the team has not reached yet of all that a step or a great delivery needs, in the order of the road. The goods
/// of a great delivery have to be learned too.
pub fn way<'a>(about: &'a Value, to: &str) -> Vec<&'a str> {
    let steps = list(&about["steps"]);
    let of = |id: &str| steps.iter().find(|s| s["id"] == id);
    let mut left: BTreeSet<&str> = BTreeSet::new();
    let mut open: Vec<&str> = of(to).into_iter().flat_map(|s| list(&s["needs"])).map(text_of).collect();
    open.extend(gates(about, to).flat_map(|c| list(&c["teach"])).map(text_of));
    while let Some(id) = open.pop() {
        if let Some(step) = of(id).filter(|s| s["state"] != "done") {
            if left.insert(text_of(&step["id"])) {
                open.extend(list(&step["needs"]).iter().map(text_of));
            }
        }
    }
    steps.iter().map(|s| text_of(&s["id"])).filter(|id| left.contains(id)).collect()
}

/// Where the road glides to: a step, or a place on it in steps from its beginning.
enum To {
    Step(String),
    Place(f32),
}

#[derive(Default)]
pub struct Stage {
    about: Value,
    chosen: String,
    road: Road,
    /// How far the road is moved, and where it is on its way to.
    moved: Option<f32>,
    to: Option<To>,
    since: Option<f64>,
    /// The steps that were reached a moment ago, and when that was first seen here.
    new: Vec<(String, Option<f64>)>,
    /// The subject whose branches stand out on the road.
    subject: String,
}

impl Stage {
    pub fn refresh(&mut self, door: &dyn Door) {
        let old = std::mem::replace(&mut self.about, door.ask(&json!({"ask": "stage"})));
        let steps = list(&self.about["steps"]);
        if self.road.places.is_empty() {
            self.road = Road::new(&self.about);
        }
        let done = |all: &Value| -> BTreeSet<String> {
            let done = list(&all["steps"]).iter().filter(|s| s["state"] == "done");
            done.map(|s| text_of(&s["id"]).to_owned()).collect()
        };
        if !old.is_null() {
            let had = done(&old);
            self.new.extend(done(&self.about).into_iter().filter(|id| !had.contains(id)).map(|id| (id, None)));
        }
        let gate = gate(text_of(&self.about["stage"]));
        if !self.road.places.contains_key(&self.chosen) {
            // The step a player most likely came for: one that can be paid, else one that can be begun or the first open
            // one, and with none of them left the great delivery.
            let open = || steps.iter().filter(|s| s["state"] == "open");
            let best = ["can_pay", "can_bring"].iter().find_map(|can| open().find(|s| yes(&s[*can])));
            self.chosen = best.or_else(|| open().next()).map_or(gate, |s| text_of(&s["id"]).to_owned());
        }
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, contest: &Value) -> Next {
        let w = kit.window(ui, &kit.say("stage.title"), vec2(1240.0, 690.0));
        let screen = ui.ctx().content_rect();
        let edge = margin(screen);
        let now = ui.input(|i| i.time);
        season_contest(ui.painter(), kit, w.top, contest);

        let side = Rect::from_min_max(
            pos2(screen.right() - edge - m::COLUMN, screen.top() + 44.0),
            pos2(screen.right() - edge, screen.bottom() - 62.0),
        );
        // The road runs in from the left edge of the screen and ends softly before the chosen one.
        let road = Rect::from_min_max(
            pos2(screen.left(), screen.top() + 142.0),
            pos2(side.left() - 24.0, screen.bottom() - 52.0),
        );
        let since = *self.since.get_or_insert(now);
        let goal = self.moved_to(ui, road.width());
        let aim = text_of(&self.about["aim"]).to_owned();
        let shown = {
            let mut look = Look {
                about: &self.about,
                chosen: &self.chosen,
                aim: &aim,
                subject: &self.subject,
                time: now,
                since,
                new: &mut self.new,
            };
            self.road.show(ui, kit, road, &mut look, goal)
        };
        self.moved = Some(shown.moved);
        let p = ui.painter().clone();
        let shade = [(road.right() - 90.0, 0.0), (road.right(), 0.62), (screen.right(), 0.3)];
        m::fade_across(&p, screen, &shade);
        let strip =
            Rect::from_min_max(pos2(screen.left() + edge, screen.top() + 92.0), pos2(road.right() - 30.0, road.top()));
        if let Some(stage) = self.stages(ui, kit, strip, shown.moved, road.width(), shown.long, &aim) {
            self.to = Some(stage);
        }
        if let Some(id) = shown.pressed {
            self.to = Some(To::Step(id.clone()));
            self.chosen = id;
        }

        let id = self.chosen.clone();
        let about = std::mem::take(&mut self.about);
        let next = match id.strip_prefix(DELIVERY) {
            Some(stage) => self.delivery(ui, kit, side, &about, stage),
            None => match list(&about["steps"]).iter().find(|s| s["id"] == id.as_str()) {
                Some(step) => self.told(ui, kit, side, &about, step, now),
                None => None,
            },
        };
        self.about = about;
        next.unwrap_or(if w.closed { Next::Close } else { Next::Stay })
    }

    /// Where the road moves to now: at first the chosen one stands in the middle, later it glides to what was pressed.
    fn moved_to(&mut self, ui: &Ui, wide: f32) -> Option<f32> {
        let Some(now) = self.moved else { return Some(self.road.moved_to(&self.chosen, wide)) };
        let (to, held) = match self.to.as_ref()? {
            To::Step(id) => (self.road.moved_to(id, wide), false),
            To::Place(at) => (self.road.moved_over(*at, wide), true),
        };
        // The player takes it into their own hands.
        let taken = ui.input(|i| i.smooth_scroll_delta != Vec2::ZERO || !held && i.pointer.is_decidedly_dragging());
        if taken || (to - now).abs() < 1.0 {
            self.to = None;
            return None;
        }
        ui.ctx().request_repaint();
        let part = 1.0 - (-ui.input(|i| i.stable_dt.min(0.1)) * 9.0).exp();
        Some(now + (to - now) * part)
    }

    /// All stages on one line, light as far as the team has come, and over it the part of the road that is in sight. A
    /// name that is pressed is where the road moves to, and the line itself moves it like a handle.
    #[allow(clippy::too_many_arguments)]
    fn stages(&self, ui: &Ui, kit: &Kit, on: Rect, moved: f32, wide: f32, long: f32, aim: &str) -> Option<To> {
        let p = ui.painter();
        let stages = list(&self.about["chapters"]);
        let names: Vec<String> = self.road.stages.iter().map(|(id, ..)| kit.words.name("stage", id)).collect();
        let widths = |size: f32| -> Vec<f32> {
            let of = |n: &String| p.layout_no_wrap(n.clone(), Weight::Title.font(size), m::BONE).size().x;
            names.iter().map(of).collect()
        };
        // Every name has its room, with the same gap after it: a stage may be short and its name long.
        let mut size = m::SENTENCE;
        while size > m::LEAST && widths(size).iter().map(|w| w + 18.0).sum::<f32>() > on.width() {
            size -= 1.0;
        }
        let own = widths(size);
        let gap = (on.width() - own.iter().sum::<f32>()) / own.len().max(1) as f32;
        let mut ends = vec![on.left()];
        for wide in &own {
            ends.push(ends[ends.len() - 1] + wide + gap);
        }
        let x = |at: f32| {
            let stage = self.road.stages.iter().position(|s| at <= s.2).unwrap_or(names.len().saturating_sub(1));
            let Some((_, from, to)) = self.road.stages.get(stage) else { return on.left() };
            ends[stage] + (ends[stage + 1] - ends[stage]) * ((at - from) / (to - from)).clamp(0.0, 1.0)
        };
        let y = on.top() + 30.0;
        m::rule(p, pos2(on.left(), y), on.width(), 0.35, false);
        let mut pressed = None;
        for (n, (stage, (id, ..))) in stages.iter().zip(&self.road.stages).enumerate() {
            let steps = list(&self.about["steps"]).iter().filter(|s| s["stage"] == id.as_str());
            let (have, of) = steps.fold((0.0, 0.0), |(have, of), s| {
                (have + if s["state"] == "done" { 1.0 } else { brought(s) }, of + 1.0)
            });
            // Every step is a part of its stage, and so is the great delivery.
            let goods = list(&stage["delivery"]);
            let part = (have + delivered(goods) * 3.0) / (of + 3.0);
            let line = [pos2(ends[n], y), pos2(ends[n + 1] - 10.0, y)];
            m::lit_line(p, line[0], line[1], m::STROKE, part);
            let state = text_of(&stage["state"]);
            let name = &names[n];
            let place = Rect::from_min_max(pos2(line[0].x, on.top()), pos2(line[1].x, y - 4.0));
            let r = ui.interact(place, ui.scope_id().with(("stage", id)), Sense::click());
            let near = r.hovered() || r.has_focus();
            let ink = if state == "open" || near {
                m::BONE
            } else if state == "done" {
                m::DIM
            } else {
                m::OFF
            };
            m::words(p, pos2(line[0].x, y - 23.0), Align::Min, name, size, ink, Weight::Title, false);
            kit.speak(&r, name, true);
            if r.clicked() {
                // Where one begins to read.
                let first =
                    list(&self.about["steps"]).iter().find(|s| s["stage"] == id.as_str() && s["state"] == "open");
                let own = list(&self.about["steps"]).iter().filter(|s| s["stage"] == id.as_str());
                pressed = first.or(own.into_iter().nth(3)).map(|s| To::Step(text_of(&s["id"]).to_owned()));
            }
        }
        let handle = Rect::from_min_max(pos2(on.left(), y - 4.0), pos2(on.right(), y + 12.0));
        let r = ui.interact(handle, ui.scope_id().with("handle"), Sense::CLICK | Sense::DRAG);
        if let Some(at) = r.interact_pointer_pos().filter(|_| r.is_pointer_button_down_on() || r.clicked()) {
            let stage = ends.iter().skip(1).position(|end| at.x < *end).unwrap_or(own.len().saturating_sub(1));
            pressed = self.road.stages.get(stage).map(|(_, from, to)| {
                let share = (at.x - ends[stage]) / (ends[stage + 1] - ends[stage]);
                To::Place(from + (to - from) * share.clamp(0.0, 1.0))
            });
        }
        // What is in sight.
        let whole = self.road.stages.last().map_or(1.0, |s| s.2);
        let seen = |at: f32| x(whole * (at / long.max(1.0)).clamp(0.0, 1.0));
        let (from, to) = (seen(moved), seen(moved + wide));
        m::line(p, pos2(from, y + 5.0), pos2(to, y + 5.0), 1.0, m::faded(m::BONE, 0.9), false);
        for end in [from, to] {
            m::line(p, pos2(end, y + 2.0), pos2(end, y + 6.0), 1.0, m::faded(m::BONE, 0.9), false);
        }
        if let Some(at) = self.road.places.get(aim) {
            p.circle_filled(pos2(x(at.x), y), 4.0, m::LIT);
            p.circle_stroke(pos2(x(at.x), y), 7.0, egui::Stroke::new(1.2, m::LIT));
        }
        pressed
    }

    /// The foot of the column: what can be done now, and over it the goal. `rest` is left for the rest.
    fn foot(
        &self,
        ui: &Ui,
        kit: &Kit,
        on: Rect,
        about: &Value,
        id: &str,
        words: &str,
        can: bool,
    ) -> (f32, Option<Next>, bool) {
        let foot = Rect::from_min_max(pos2(on.left(), on.bottom() - 46.0), on.max);
        let pressed = !words.is_empty() && m::main_button(ui, kit, foot, words, can).clicked();
        let mine = about["aim"] == id;
        let words_ = kit.say(if mine { "stage.goal" } else { "stage.set_goal" });
        let long = ui.painter().layout_no_wrap(words_.clone(), Weight::Medium.font(m::SENTENCE), m::BONE).size().x;
        let top = if words.is_empty() { on.bottom() - 26.0 } else { foot.top() - 40.0 };
        let at = pos2(on.center().x - long / 2.0, top);
        let goal = m::word_button(ui, kit, at, &words_, m::SENTENCE, mine, true).clicked();
        let wish = goal.then(|| Next::Wish(json!({"do": "aim", "at": if mine { "" } else { id }})));
        (top - 16.0, wish, pressed)
    }

    /// The chosen step: large, with what it opens and what it takes.
    fn told(&mut self, ui: &mut Ui, kit: &Kit, on: Rect, about: &Value, step: &Value, now: f64) -> Option<Next> {
        let p = ui.painter().clone();
        let (id, state) = (text_of(&step["id"]), text_of(&step["state"]));
        let side = (on.height() * 0.27).min(210.0);
        let middle = pos2(on.center().x, on.top() + side * 0.5);
        let picture = Rect::from_center_size(middle, Vec2::splat(side));
        let key = kit.icon_key(text_of(&step["like"]));
        let mut look = Look { about, chosen: "", aim: "", subject: "", time: now, since: now, new: &mut self.new };
        match look.coming(id) {
            Some(share) => comes(kit, &p, &key, picture, share),
            None if state == "done" => m::thing(kit, &p, middle, side, &key, 1.0),
            None => partly(kit, &p, &key, picture, brought(step), 1.0),
        }
        let mut y = heading(&p, middle.x, picture.bottom() + 6.0, on.width(), &kit.words.name("unlock", id));
        let mut stage = kit.words.name("stage", text_of(&step["stage"]));
        if yes(&step["optional"]) {
            stage = format!("{stage}     {}", kit.say("stage.optional"));
        }
        y = m::words(&p, pos2(middle.x, y), Align::Center, &stage, m::SENTENCE, m::DIM, Weight::Medium, false).bottom();
        if way(about, text_of(&about["aim"])).contains(&id) {
            let leads = kit.say("stage.leads");
            let at = pos2(middle.x, y + 2.0);
            y = m::words(&p, at, Align::Center, &leads, m::SENTENCE, m::LIT, Weight::Medium, false).bottom();
        }

        let subject = text_of(&step["subject"]);
        if !subject.is_empty() {
            let words = kit.say(&format!("stage.subject.{subject}"));
            let chosen = self.subject == subject;
            let long = p.layout_no_wrap(words.clone(), Weight::Medium.font(m::SENTENCE), m::BONE).size().x;
            let r = m::word_button(ui, kit, pos2(middle.x - long / 2.0, y + 2.0), &words, m::SENTENCE, chosen, true);
            if r.clicked() {
                // Pressed again all branches are alike.
                self.subject = if chosen { String::new() } else { subject.to_owned() };
            }
            y = r.rect.bottom();
        }

        let mut next = None;
        let mut end = on.bottom();
        if state != "done" {
            let ready = yes(&step["can_pay"]);
            let bring = yes(&step["can_bring"]);
            let words = match () {
                () if state == "locked" => String::new(),
                () if ready || !bring => kit.say("stage.unlock"),
                () => kit.say("stage.bring"),
            };
            let (top, wish, pressed) = self.foot(ui, kit, on, about, id, &words, ready || bring);
            next = wish;
            end = top;
            if pressed {
                next = Some(Next::Wish(json!({"do": "buy_unlock", "unlock": id})));
            }
        }
        let way = way(about, id);
        if state == "locked" && !way.is_empty() {
            end = self.way(ui, kit, on, end, about, &way);
        }
        let place = Rect::from_min_max(pos2(on.left(), y + 12.0), pos2(on.right(), end));
        scrolled(ui, place, &format!("step {id}"), |ui| {
            if state != "done" {
                for good in list(&step["cost"]) {
                    let n = |key: &str| num(&good[key]);
                    let have = [n("brought"), n("have"), n("stock") - n("have")];
                    price(ui, kit, text_of(&good["item"]), n("need"), have, None);
                }
                ui.add_space(4.0);
            }
            gives(ui, kit, &step["gives"]);
        });
        next
    }

    /// The steps that come before the chosen one, small, to press. Returns where they begin.
    fn way(&mut self, ui: &Ui, kit: &Kit, on: Rect, end: f32, about: &Value, way: &[&str]) -> f32 {
        let p = ui.painter().clone();
        let shown = way.len().min(WAY);
        let more = way.len() - shown;
        let count = shown + usize::from(more > 0);
        let step = (on.width() / count as f32).min(50.0);
        let from = on.center().x - step * (count as f32 - 1.0) / 2.0;
        for (n, id) in way.iter().take(shown).enumerate() {
            let at = pos2(from + n as f32 * step, end - 22.0);
            if n > 0 {
                m::line(&p, at - vec2(step / 2.0 + 4.0, 0.0), at - vec2(step / 2.0 - 4.0, 0.0), 1.5, m::DIM, false);
            }
            let Some(one) = list(&about["steps"]).iter().find(|s| s["id"] == *id) else { continue };
            let place = Rect::from_center_size(at, Vec2::splat((step - 8.0).min(40.0)));
            let r = ui.interact(place, ui.scope_id().with(("way", id)), Sense::click());
            let r = kit.tip(r, &kit.words.name("unlock", id));
            let near = r.hovered() || r.has_focus();
            missing(kit, &p, &kit.icon_key(text_of(&one["like"])), place, if near || n == 0 { 1.0 } else { 0.75 });
            if r.clicked() {
                self.chosen = (*id).to_owned();
                self.to = Some(To::Step(self.chosen.clone()));
            }
        }
        if more > 0 {
            let at = pos2(from + shown as f32 * step, end - 32.0);
            m::words(&p, at, Align::Center, &format!("+{more}"), m::SENTENCE, m::DIM, Weight::Title, false);
        }
        end - 52.0
    }

    /// The chosen great delivery: the house as it will stand, and each of its goods with what is there and what comes.
    fn delivery(&mut self, ui: &mut Ui, kit: &Kit, on: Rect, about: &Value, stage: &str) -> Option<Next> {
        let p = ui.painter().clone();
        let chapters = list(&about["chapters"]);
        let order = chapters.iter().position(|c| c["id"] == stage)?;
        let chapter = &chapters[order];
        let (state, goods) = (text_of(&chapter["state"]), list(&chapter["delivery"]));
        let side = (on.height() * 0.32).min(240.0);
        let middle = pos2(on.center().x, on.top() + side * 0.5);
        house(kit, &p, Rect::from_center_size(middle, Vec2::splat(side)), order + 1, delivered(goods), 1.0);
        let mut y = heading(&p, middle.x, middle.y + side * 0.5 + 6.0, on.width(), &kit.say("stage.delivery"));
        let name = kit.words.name("stage", stage);
        y = m::words(&p, pos2(middle.x, y), Align::Center, &name, m::SENTENCE, m::DIM, Weight::Medium, false).bottom();

        let own = if state == "open" { list(&about["delivery"]) } else { &[] };
        // All of it is there when a newer version asks for less than was brought: then a word is enough.
        let all = own.iter().all(|d| num(&d["done"]) >= num(&d["need"]));
        let gives: Vec<Value> = own
            .iter()
            .filter(|d| all || num(&d["carried"]) >= 1.0 && num(&d["done"]) < num(&d["need"]))
            .take(if all { 1 } else { own.len() })
            .map(|d| json!({"do": "deliver", "item": d["item"]}))
            .collect();
        let mut next = None;
        let mut end = on.bottom();
        if state != "done" {
            let words = if state == "open" { kit.say("stage.deliver") } else { String::new() };
            let (top, wish, pressed) = self.foot(ui, kit, on, about, &gate(stage), &words, !gives.is_empty());
            (next, end) = (wish, top);
            if pressed {
                next = Some(Next::Wishes(gives));
            }
        }
        let built = num(&about["great_clock"]);
        let mut words = match built > 0.0 && built >= chapters.len() as f64 {
            true => kit.say("stage.clock_runs"),
            false => kit.words.with("stage.clock", &[("pct", &kit.words.number(num(&about["great_share"]), 0))]),
        };
        if num(&chapter["plans_of"]) > 0.0 {
            let found = [
                ("n", &*kit.words.number(num(&chapter["plans"]), 0)),
                ("of", &*kit.words.number(num(&chapter["plans_of"]), 0)),
            ];
            words = format!("{words}     {}", kit.words.with("stage.plans", &found));
        }
        m::words(&p, pos2(middle.x, end - 18.0), Align::Center, &words, m::SENTENCE, m::DIM, Weight::Medium, false);
        end -= 30.0;
        let place = Rect::from_min_max(pos2(on.left(), y + 12.0), pos2(on.right(), end));
        scrolled(ui, place, &gate(stage), |ui| {
            for good in goods {
                let item = text_of(&good["item"]);
                let live = own.iter().find(|d| d["item"] == item);
                let n = |key: &str| live.map_or(0.0, |d| num(&d[key]));
                let have = [num(&good["done"]), n("carried"), n("stock") - n("carried")];
                let need = num(&good["need"]);
                // How long the lines still take.
                let left = live.filter(|_| n("per_min") > 0.0 && have[0] < need).map(|_| {
                    let rate = kit.words.number(n("per_min"), 1);
                    kit.words
                        .with("stage.pace", &[("rate", &rate), ("time", &time(kit, (need - have[0]) / n("per_min")))])
                });
                price(ui, kit, item, need, have, left);
            }
        });
        next
    }
}

/// One good of a price: its picture and name, how many of how many there are, and on the line under it what was brought,
/// what the player carries and what lies in the chests, each fainter than the one before.
fn price(ui: &mut Ui, kit: &Kit, item: &str, need: f64, have: [f64; 3], more: Option<String>) {
    const ROW: f32 = 46.0;
    let wide = ui.available_width() - 8.0;
    let tall = if more.is_some() { ROW + 18.0 } else { ROW };
    let (on, _) = ui.allocate_exact_size(vec2(wide, tall), Sense::hover());
    let r = ui.interact(on, ui.scope_id().with(("good", item)), Sense::hover());
    let p = ui.painter();
    let name = kit.words.name("item", item);
    kit.draw_icon(p, &format!("item.{item}"), Rect::from_min_size(on.min, Vec2::splat(38.0)), Color32::WHITE);
    let [brought, carried, stored] = have;
    let there = (brought + carried).min(need);
    let ink = if there >= need { m::BONE } else { BAD };
    let count = kit.words.have_of_need(there, need);
    let (left, right) = (on.left() + 46.0, on.right());
    let number = m::words(p, pos2(right, on.top() + 7.0), Align::Max, &count, m::SENTENCE, ink, Weight::Title, false);
    let room = number.left() - left - 8.0;
    m::fitted(p, pos2(left, on.top() + 7.0), room, &name, m::SENTENCE, m::BONE, Weight::Medium);
    let y = on.top() + 33.0;
    m::rule(p, pos2(left, y), right - left, 0.3, false);
    let x = |n: f64| left + (right - left) * (n / need.max(1.0)).clamp(0.0, 1.0) as f32;
    let ends = [x(0.0), x(brought), x(brought + carried), x(brought + carried + stored)];
    for (n, (wide, strength)) in [(2.5, 1.0), (2.5, 0.5), (1.5, 0.28)].into_iter().enumerate().rev() {
        m::glows(p, pos2(ends[n], y), pos2(ends[n + 1], y), wide, m::faded(m::LIT, strength));
    }
    if let Some(words) = more {
        m::words(p, pos2(left, y + 6.0), Align::Min, &words, m::LEAST, m::DIM, Weight::Medium, false);
    }
    let words = [kit.words.number(carried, 0), kit.words.number(carried + stored, 0)];
    let words = kit.words.with("stage.stock", &[("carried", &words[0]), ("n", &words[1])]);
    let told = format!("{name}\n{words}\n{}", kit.words.text("item", item, "description"));
    kit.tip(r, told.trim_end());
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
    let at = pos2(head.right(), head.top() + 16.0);
    kit.write(p, at, Align2::RIGHT_CENTER, &kit.words.with(key, &args), SMALL, HEAD, Weight::Medium);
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
