//! Everything the team can build, over the running game: the groups beside the title, their buildings as a grid of
//! pictures, and at the right what the pointer is on, with its price. A press puts it into the player's hands; dragged
//! onto a quick slot it waits there.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::screens::quick::{self, Thing};
use crate::{Door, Next, Want};
use egui::{pos2, vec2, Align2, Color32, Pos2, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

const SIZE: Vec2 = vec2(1080.0, 580.0);
/// The column that says everything about one.
const ABOUT: f32 = 300.0;
/// One building in the grid, at least so wide.
const TILE: Vec2 = vec2(128.0, 140.0);
#[derive(Default)]
pub struct Build {
    groups: Value,
    /// Stays, so that the menu opens where the player left it.
    group: String,
    search: String,
    chosen: usize,
    /// What the player has put together on the page of parts.
    parts: Vec<String>,
}

/// The page that finds a machine by the parts it is put together from.
const PARTS: &str = "parts";

impl Build {
    pub fn refresh(&mut self, door: &dyn Door) {
        self.groups = door.ask(&json!({"ask": "build_menu"}))["groups"].take();
        let known = self.group == PARTS || list(&self.groups).iter().any(|g| g["id"] == self.group.as_str());
        if !known {
            self.group = text_of(&self.groups[0]["id"]).to_owned();
        }
    }

    pub fn opened(&mut self) {
        self.search.clear();
        self.parts.clear();
        self.chosen = 0;
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let w = kit.over(ui, &kit.say("build.title"), SIZE);
        let next = if w.closed { Next::Close } else { Next::Stay };
        self.head(ui, kit, w.top);
        let mut room = w.room;
        let column = cut_right(&mut room, ABOUT);
        room.max.x -= 28.0;
        let mut line = cut_top(&mut room, 32.0);
        self.find(ui, kit, cut_left(&mut line, 300.0));
        room.min.y += 10.0;
        let words = self.search.trim().to_lowercase();
        let by_parts = words.is_empty() && self.group == PARTS;
        if by_parts {
            self.put_together(ui, kit, &mut room);
        }
        let entries: Vec<Value> = match (by_parts, words.is_empty()) {
            (true, _) => self.of_parts(),
            (_, true) => self.of_group(),
            _ => self.fitting(kit, &words),
        };
        self.chosen = self.chosen.min(entries.len().saturating_sub(1));
        if entries.is_empty() {
            self.nothing(ui, kit, room);
            return next;
        }
        if !words.is_empty() {
            let key = if entries.len() == 1 { "build.found_one" } else { "build.found" };
            let words = kit.words.with(key, &[("n", &entries.len().to_string()), ("words", self.search.trim())]);
            let at = line.min + vec2(18.0, 8.0);
            kit.write_in(ui.painter(), at, line.width() - 18.0, &words, SMALL, SOFT, Weight::Medium);
        }
        let mut shown = self.chosen;
        let mut take = None;
        scrolled(ui, room, "cards", |ui| {
            let columns = ((room.width() - 12.0) / TILE.x).floor().max(1.0) as usize;
            let tile = vec2((room.width() - 12.0) / columns as f32, TILE.y);
            let high = entries.len().div_ceil(columns) as f32 * tile.y;
            let all = ui.allocate_exact_size(vec2(room.width() - 12.0, high), Sense::hover()).0;
            let mut places = vec![];
            for (i, e) in entries.iter().enumerate() {
                let corner = vec2((i % columns) as f32 * tile.x, (i / columns) as f32 * tile.y);
                let place = Rect::from_min_size(all.min + corner, tile - Vec2::splat(6.0));
                let (kind, id) = (text_of(&e["kind"]), text_of(&e["id"]));
                let r = ui.interact(place, ui.scope_id().with(id), Sense::click_and_drag());
                kit.speak(&r, &name(kit, e), true);
                if r.gained_focus() {
                    r.scroll_to_me(None);
                }
                if r.clicked() {
                    take = Some(i);
                }
                if r.clicked() || r.gained_focus() {
                    (self.chosen, shown) = (i, i);
                }
                if r.hovered() {
                    shown = i;
                    *kit.near.borrow_mut() = Some(Thing::new(kind, id));
                }
                quick::drags(ui, kit, &r, || Thing::new(kind, id), &icon(e));
                places.push(place);
            }
            // Only now it is known which one is looked at.
            for (i, place) in places.into_iter().enumerate() {
                show_tile(ui, kit, place, &entries[i], &words, i == shown);
            }
        });
        about(ui, kit, column, &entries[shown]);
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            take = Some(self.chosen);
        }
        match take.map(|i| &entries[i]) {
            None => next,
            Some(e) if !text_of(&e["locked_by"]).is_empty() => Next::Refused("not_unlocked".into()),
            Some(e) if !ready(e) => Next::Refused("not_enough_items".into()),
            Some(e) => Next::Want(Want::Hold { kind: text_of(&e["kind"]).into(), id: text_of(&e["id"]).into() }),
        }
    }

    /// The groups as words beside the title, one of them open.
    fn head(&mut self, ui: &mut Ui, kit: &Kit, top: Rect) {
        let mut ids: Vec<&str> = list(&self.groups).iter().map(|g| text_of(&g["id"])).collect();
        ids.push(PARTS);
        let open = ids.iter().position(|id| self.search.is_empty() && self.group == *id);
        let names: Vec<String> = ids.iter().map(|id| kit.say(&format!("build.group.{id}"))).collect();
        if let Some(i) = kit.tabs(ui, top, &names, open) {
            self.group = ids[i].to_owned();
            self.parts.clear();
            self.search.clear();
            self.chosen = 0;
        }
    }

    fn find(&mut self, ui: &mut Ui, kit: &Kit, field: Rect) {
        let under = field.bottom() - 1.0;
        let ink = m::faded(m::BONE, 0.45);
        m::line(ui.painter(), pos2(field.left(), under), pos2(field.right(), under), 1.0, ink, false);
        fine::lens(ui.painter(), field.left_center() + vec2(10.0, 0.0));
        let hint = kit.say("build.search");
        if self.search.is_empty() {
            let at = field.left_center() + vec2(28.0, 0.0);
            kit.write(ui.painter(), at, Align2::LEFT_CENTER, &hint, BODY, SOFT, Weight::Regular);
        }
        let edit = egui::TextEdit::singleline(&mut self.search)
            .font(Weight::Regular.font(BODY))
            .text_color(TEXT)
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER);
        let inside = Rect::from_min_max(field.min + vec2(26.0, 2.0), field.max - vec2(4.0, 4.0));
        let r = ui.put(inside, edit);
        kit.spoken.borrow_mut().push((hint, r.rect, true));
        if r.changed() {
            self.chosen = 0;
        }
    }

    fn machines(&self) -> impl Iterator<Item = &Value> {
        let all = list(&self.groups).iter().flat_map(|g| list(&g["entries"]));
        all.filter(|e| e["kind"] == "machine" && text_of(&e["locked_by"]).is_empty())
    }

    /// The machines that all chosen parts go into. What the bag is nearest to comes first.
    fn of_parts(&self) -> Vec<Value> {
        let fits = |e: &&Value| self.parts.iter().all(|part| needs(e, part).is_some());
        let mut found: Vec<Value> = self.machines().filter(fits).cloned().collect();
        found.sort_by_key(|e| (missing(e), list(&e["cost"]).len()));
        found
    }

    /// The parts to put together: the chosen ones, then what still goes with them, the player's own first.
    fn put_together(&mut self, ui: &mut Ui, kit: &Kit, room: &mut Rect) {
        const SLOT: f32 = 40.0;
        let mut others: Vec<(String, f64)> = vec![];
        for c in self.of_parts().iter().flat_map(|e| list(&e["cost"])) {
            let item = text_of(&c["item"]);
            if !self.parts.iter().any(|p| p == item) && !others.iter().any(|(id, _)| id == item) {
                others.push((item.to_owned(), num(&c["have"])));
            }
        }
        others.sort_by_key(|(_, have)| *have <= 0.0);
        let key = if self.parts.is_empty() { "build.parts_hint" } else { "build.parts_more" };
        let hint =
            m::wrapped(ui.painter(), room.min, room.width(), &kit.say(key), SMALL, m::DIM, Weight::Regular, false);
        room.min.y = hint.bottom() + 8.0;
        let all: Vec<(String, f64)> = self.parts.iter().map(|p| (p.clone(), -1.0)).chain(others).collect();
        let columns = ((room.width() - 8.0) / (SLOT + 4.0)) as usize;
        let high = (all.len().div_ceil(columns.max(1)).clamp(1, 3)) as f32 * (SLOT + 4.0);
        let line = cut_top(room, high);
        let pressed = scrolled(ui, line, "parts", |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            ui.horizontal_wrapped(|ui| {
                let mut pressed = None;
                for (i, (item, have)) in all.iter().enumerate() {
                    let slot = kit.slot(ui, item, Some(*have), SLOT, "slot");
                    if i < self.parts.len() {
                        let (from, to) = (slot.rect.left_bottom(), slot.rect.right_bottom());
                        m::chalk(kit, ui.painter(), from, to, m::STROKE, 1.0);
                    } else if *have <= 0.0 {
                        ui.painter().rect_filled(slot.rect, 0.0, Color32::from_black_alpha(120));
                    }
                    if kit.tip(slot, &kit.words.name("item", item)).clicked() {
                        pressed = Some(i);
                    }
                }
                pressed
            })
            .inner
        });
        if let Some(i) = pressed {
            self.chosen = 0;
            if i < self.parts.len() {
                self.parts.remove(i);
            } else {
                self.parts.push(all[i].0.clone());
            }
        }
    }

    fn of_group(&self) -> Vec<Value> {
        let open = list(&self.groups).iter().find(|g| g["id"] == self.group.as_str());
        open.map_or(vec![], |g| list(&g["entries"]).to_vec())
    }

    /// Names that fit come first, then what digs, makes or burns something that fits.
    fn fitting(&self, kit: &Kit, words: &str) -> Vec<Value> {
        let all = || list(&self.groups).iter().flat_map(|g| list(&g["entries"]));
        let named = |e: &&Value| name(kit, e).to_lowercase().contains(words);
        let products = all().filter(|e| !named(e) && product_that_fits(kit, e, words).is_some());
        all().filter(named).chain(products).cloned().collect()
    }

    fn nothing(&mut self, ui: &mut Ui, kit: &Kit, room: Rect) {
        let box_ = Rect::from_center_size(room.center(), vec2(440.0_f32.min(room.width()), 220.0));
        let again = inside(ui, box_, "nothing", |ui| {
            ui.vertical_centered(|ui| {
                kit.text(
                    ui,
                    kit.words.with("build.none", &[("words", self.search.trim())]),
                    m::NAME,
                    HEAD,
                    Weight::Fell,
                );
                kit.text(ui, kit.say("build.none_why"), BODY, TEXT, Weight::Regular);
                ui.add_space(10.0);
                kit.button(ui, &kit.say("build.clear"), Kind::Plain, true, vec2(180.0, 36.0)).clicked()
            })
            .inner
        });
        if again {
            self.search.clear();
        }
    }
}

/// Whether it can be placed now: what is raised by hand gets its goods later.
fn ready(e: &Value) -> bool {
    yes(&e["can_pay"]) || yes(&e["raised"])
}

/// The line of its price for this part.
fn needs<'a>(e: &'a Value, part: &str) -> Option<&'a Value> {
    list(&e["cost"]).iter().find(|c| text_of(&c["item"]) == part)
}

/// How many sorts of its price are not in the bag yet.
fn missing(e: &Value) -> usize {
    list(&e["cost"]).iter().filter(|c| num(&c["have"]) < num(&c["need"])).count()
}

fn name(kit: &Kit, e: &Value) -> String {
    kit.words.name(text_of(&e["text"]), text_of(&e["id"]))
}

fn icon(e: &Value) -> String {
    format!("{}.{}", text_of(&e["text"]), text_of(&e["id"]))
}

/// The line "Makes Forged Nail" for the first product that fits.
fn product_that_fits(kit: &Kit, e: &Value, words: &str) -> Option<String> {
    [
        ("makes", "recipe", "build.short.makes_one"),
        ("digs", "item", "build.short.brings"),
        ("burns", "item", "build.short.burns"),
    ]
    .iter()
    .flat_map(|(what, kind, line)| {
        list(&e["facts"][what]).iter().map(move |id| (kit.words.name(kind, text_of(id)), line))
    })
    .find(|(called, _)| called.to_lowercase().contains(words))
    .map(|(called, line)| kit.words.with(line, &[("name", &called)]))
}

/// One building of the grid: its picture and name, and under it why it can't be built or what the search found in it.
fn show_tile(ui: &Ui, kit: &Kit, place: Rect, e: &Value, words: &str, lit: bool) {
    let p = ui.painter();
    p.rect_filled(place, 0.0, m::faded(m::BONE, if lit { 0.1 } else { 0.035 }));
    if lit {
        m::chalk(kit, p, place.left_bottom(), place.right_bottom(), m::STROKE, 1.0);
    }
    let locked = !text_of(&e["locked_by"]).is_empty();
    let picture = Rect::from_center_size(place.center_top() + vec2(0.0, 41.0), Vec2::splat(80.0));
    let strength = if locked { Color32::from_white_alpha(97) } else { Color32::WHITE };
    kit.draw_icon(p, &icon(e), picture, strength);
    let found = product_that_fits(kit, e, words).filter(|_| !words.is_empty());
    // What tells the tiers of belts, lifts, pipes and shafts apart.
    let carried = (e["kind"] == "line").then(|| carries(kit, &e["facts"])).flatten();
    let note = if locked {
        let unlock = kit.words.name("unlock", text_of(&e["locked_by"]));
        Some((kit.words.with("build.locked_card", &[("unlock", &unlock)]), m::OFF))
    } else if let Some(found) = found {
        Some((found, m::DIM))
    } else if let Some(carried) = carried {
        Some((carried, if ready(e) { m::DIM } else { BAD }))
    } else if !ready(e) {
        Some((kit.say("build.do_poor"), BAD))
    } else {
        None
    };
    let ink = match (locked, lit) {
        (true, _) => m::OFF,
        (false, true) => m::BONE,
        (false, false) => m::DIM,
    };
    let (left, wide) = (place.left() + 8.0, place.width() - 14.0);
    let name = name(kit, e);
    let long = p.layout_no_wrap(name.clone(), Weight::Fell.font(m::SENTENCE), ink).size().x;
    // Two lines only where even small letters don't fit on one.
    if long * (m::LEAST + 1.0) / m::SENTENCE > wide {
        m::wrapped(p, pos2(left, place.top() + 78.0), wide, &name, m::LEAST + 1.0, ink, Weight::Fell, false);
    } else {
        m::fitted(p, pos2(left, place.top() + 90.0), wide, &name, m::SENTENCE, ink, Weight::Fell);
    }
    if let Some((note, ink)) = note {
        kit.write_in(p, pos2(left, place.top() + 114.0), wide, &note, m::LEAST, ink, Weight::Regular);
    }
}

/// What it digs, makes or burns, as pictures with their names.
fn products(ui: &mut Ui, kit: &Kit, facts: &Value) {
    for (title, what, kind) in
        [("build.can_make", "makes", "recipe"), ("build.can_dig", "digs", "item"), ("build.can_burn", "burns", "item")]
    {
        if list(&facts[what]).is_empty() {
            continue;
        }
        ui.add_space(8.0);
        kit.text(ui, kit.say(title), SMALL, SOFT, Weight::Medium);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(4.0);
            for id in list(&facts[what]) {
                let id = text_of(id);
                let item = if kind == "recipe" { kit.words.product_of(id) } else { id };
                let slot = kit.slot(ui, item, None, 34.0, "button");
                kit.tip(slot, &kit.words.name(kind, id));
            }
        });
    }
}

fn carries(kit: &Kit, facts: &Value) -> Option<String> {
    let w = &kit.words;
    if num(&facts["carries_kw"]) > 0.0 {
        Some(w.force(num(&facts["carries_kw"])))
    } else if num(&facts["litres_per_min"]) > 0.0 {
        Some(w.with("number.litres_per_min", &[("n", &w.number(num(&facts["litres_per_min"]), 1))]))
    } else if num(&facts["per_min"]) > 0.0 {
        Some(w.with("number.per_min", &[("n", &w.number(num(&facts["per_min"]), 1))]))
    } else {
        None
    }
}

fn size(kit: &Kit, facts: &Value) -> Option<String> {
    let m = |i: usize| kit.words.number(num(&facts["size_cm"][i]) / 100.0, 1);
    facts["size_cm"].is_array().then(|| kit.words.with("build.size_value", &[("w", &m(0)), ("h", &m(1)), ("d", &m(2))]))
}

/// Everything about one building, and at the foot its price and what stands in the way.
fn about(ui: &mut Ui, kit: &Kit, place: Rect, e: &Value) {
    let w = &kit.words;
    let mut room = place;
    let facts = &e["facts"];
    let cost = list(&e["cost"]);
    let locked = text_of(&e["locked_by"]);
    let foot = cut_bottom(&mut room, 30.0 + cost.len() as f32 * 28.0 + 52.0);
    let top = cut_top(&mut room, 96.0);
    let picture = Rect::from_min_size(top.min - vec2(6.0, 6.0), Vec2::splat(96.0));
    kit.draw_icon(ui.painter(), &icon(e), picture, Color32::WHITE);
    let at = pos2(picture.right() + 8.0, top.top() + 8.0);
    let wide = top.right() - at.x;
    let named = m::wrapped(ui.painter(), at, wide, &name(kit, e), 24.0, m::BONE, Weight::Fell, false);
    let kind = kit.say(&format!("build.kind.{}", text_of(&e["kind"])));
    let under = Pos2::new(at.x, named.bottom() + 2.0);
    kit.write_in(ui.painter(), under, wide, &kind, SMALL, SOFT, Weight::Regular);
    scrolled(ui, room, "about", |ui| {
        ui.set_max_width(room.width() - 10.0);
        let words = w.text(text_of(&e["text"]), text_of(&e["id"]), "description");
        kit.text(ui, words, m::SENTENCE, m::DIM, Weight::Regular);
        ui.add_space(8.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        for (what, value) in fact_table(kit, facts) {
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::hover());
            let p = ui.painter();
            kit.write(p, line.left_center(), Align2::LEFT_CENTER, &kit.say(what), BODY, SOFT, Weight::Regular);
            kit.write(p, line.right_center(), Align2::RIGHT_CENTER, &value, BODY, TEXT, Weight::Bold);
        }
        products(ui, kit, facts);
    });
    inside(ui, foot, "price", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let length = num(&facts["metres_per_price"]);
        let words = if length > 0.0 {
            w.with("build.cost_length", &[("n", &w.number(length, 1))])
        } else {
            kit.say("build.cost")
        };
        kit.heading(ui, &words);
        ui.spacing_mut().item_spacing.y = 1.0;
        for c in cost {
            kit.price_line(ui, c);
        }
        let words = if !locked.is_empty() {
            w.with("build.locked", &[("unlock", &w.name("unlock", locked))])
        } else if yes(&e["can_pay"]) {
            kit.say("build.how")
        } else if ready(e) {
            kit.say("build.fitted_later")
        } else {
            kit.say("build.cannot_pay")
        };
        ui.add_space(6.0);
        kit.text(ui, words, SMALL, SOFT, Weight::Regular);
    });
}

fn fact_table(kit: &Kit, facts: &Value) -> Vec<(&'static str, String)> {
    let w = &kit.words;
    let n = |what: &str| num(&facts[what]);
    let some = |what: &str, value: String| (n(what) > 0.0).then_some(value);
    let digs = list(&facts["digs"]).first();
    let ground = Some(&facts["good_ground"]).filter(|g| !g.is_null()).map(|g| {
        let region = w.name("region", text_of(&g["region"]));
        w.with("build.ground_value", &[("region", &region), ("n", &w.number(num(&g["pct"]), 0))])
    });
    let high = Some(&facts["high"]).filter(|h| !h.is_null()).map(|h| {
        let [m, n] = ["m", "pct"].map(|k| w.number(num(&h[k]), 0));
        w.with("build.high_value", &[("m", &m), ("n", &n)])
    });
    [
        ("build.digs", digs.map(|d| w.per_min(text_of(d), n("per_min")))),
        ("build.carries", if digs.is_none() { carries(kit, facts) } else { None }),
        ("build.uses", some("power_kw", w.force(n("power_kw")))),
        ("build.gives", some("gives_kw", w.force(n("gives_kw")))),
        ("build.ground", ground.or(high)),
        ("build.speed", some("speed_m_s", w.with("build.speed_value", &[("n", &w.number(n("speed_m_s"), 1))]))),
        ("build.slots", some("slots", w.number(n("slots"), 0))),
        ("build.tank", some("tank_l", w.with("number.litres", &[("n", &w.number(n("tank_l"), 0))]))),
        ("build.lifts", some("lifts_m", w.with("build.metres", &[("n", &w.number(n("lifts_m"), 1))]))),
        ("build.longest", some("longest_m", w.with("build.metres", &[("n", &w.number(n("longest_m"), 1))]))),
        ("build.health", some("health", w.with("build.health_value", &[("n", &w.number(n("health"), 0))]))),
        ("build.size", size(kit, facts)),
    ]
    .into_iter()
    .filter_map(|(what, value)| Some((what, value?)))
    .collect()
}
