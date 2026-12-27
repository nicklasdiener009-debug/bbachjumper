//! Everything the team can build, by group. Picking one puts it into the player's hands.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use crate::screens::ground;
use crate::{Door, Next, Want};
use egui::{pos2, vec2, Align, Align2, Color32, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

/// The column with the groups and their buildings.
const LIST: f32 = 300.0;
const ROW: f32 = 50.0;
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

    /// The bench: the groups and the buildings of one at the left, the chosen one in the middle on
    /// the ground it takes, and everything about it at the right.
    pub fn show(&mut self, ui: &mut Ui, kit: &Kit) -> Next {
        let screen = ui.ctx().content_rect();
        let margin = margin(screen);
        let p = ui.painter().clone();
        m::bench(kit, &p, screen);
        let left = screen.left() + margin;
        let title = kit.say("build.title");
        m::words(&p, pos2(left, screen.top() + 30.0), Align::Min, &title, m::PLACE, m::BONE, Weight::Fell, false);
        let leave = pos2(left, screen.bottom() - 44.0);
        let closed = m::leave(ui, kit, leave, &kit.say("kit.close")).clicked();
        let mut next = if closed { Next::Close } else { Next::Stay };
        let mut list_room =
            Rect::from_min_max(pos2(left, screen.top() + 86.0), pos2(left + LIST, screen.bottom() - 62.0));
        self.head(ui, kit, &mut list_room);
        let words = self.search.trim().to_lowercase();
        let by_parts = words.is_empty() && self.group == PARTS;
        if by_parts {
            self.put_together(ui, kit, &mut list_room);
        }
        let entries: Vec<Value> = match (by_parts, words.is_empty()) {
            (true, _) => self.of_parts(),
            (_, true) => self.of_group(),
            _ => self.fitting(kit, &words),
        };
        self.chosen = self.chosen.min(entries.len().saturating_sub(1));
        let column = Rect::from_min_max(
            pos2(screen.right() - margin - m::COLUMN, screen.top() + 36.0),
            pos2(screen.right() - margin, screen.bottom() - 44.0),
        );
        let middle =
            Rect::from_min_max(pos2(left + LIST + 20.0, screen.top()), pos2(column.left() - 20.0, screen.bottom()));
        if entries.is_empty() {
            self.nothing(ui, kit, middle);
            return next;
        }
        if !words.is_empty() {
            let line = cut_top(&mut list_room, 18.0);
            let key = if entries.len() == 1 { "build.found_one" } else { "build.found" };
            let words = kit.words.with(key, &[("n", &entries.len().to_string()), ("words", self.search.trim())]);
            kit.write_in(ui.painter(), line.min, line.width(), &words, SMALL, SOFT, Weight::Medium);
        }
        let mut shown = self.chosen;
        let mut take = None;
        scrolled(ui, list_room, "cards", |ui| {
            let size = vec2(list_room.width() - 14.0, entries.len() as f32 * ROW);
            let all = ui.allocate_exact_size(size, Sense::hover()).0;
            let rail = all.left() + 2.5;
            let ink = m::faded(m::BONE, 0.4);
            let ends = [all.top() + ROW / 2.0, all.bottom() - ROW / 2.0];
            m::line(ui.painter(), pos2(rail, ends[0]), pos2(rail, ends[1]), 1.0, ink, false);
            for (i, e) in entries.iter().enumerate() {
                let place = Rect::from_min_size(all.min + vec2(2.0, i as f32 * ROW), vec2(all.width() - 2.0, ROW));
                let mark = pos2(rail, place.center().y);
                m::line(ui.painter(), mark - vec2(5.0, 0.0), mark, 1.0, ink, false);
                let locked = !text_of(&e["locked_by"]).is_empty();
                let kind = if i == self.chosen { Card::Chosen } else { Card::Plain };
                let row = kit.entry(ui, place, ui.scope_id().with(text_of(&e["id"])), &name(kit, e), kind);
                if row.hovered() {
                    shown = i;
                }
                if row.clicked() || row.gained_focus() {
                    self.chosen = i;
                }
                if row.gained_focus() {
                    row.scroll_to_me(None);
                }
                if row.double_clicked() {
                    take = Some(i);
                }
                show_row(ui, kit, place, e, &words, locked, i == self.chosen || row.hovered());
            }
        });
        let chosen = &entries[shown];
        stage(ui, kit, middle, chosen);
        if about(ui, kit, column, chosen) {
            take = Some(shown);
        }
        if ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            take = Some(self.chosen);
        }
        if let Some(e) = take.map(|i| &entries[i]) {
            next = if !text_of(&e["locked_by"]).is_empty() {
                Next::Refused("not_unlocked".into())
            } else if !ready(e) {
                Next::Refused("not_enough_items".into())
            } else {
                Next::Want(Want::Hold { kind: text_of(&e["kind"]).into(), id: text_of(&e["id"]).into() })
            };
        }
        next
    }

    /// The groups as words, one of them open, and the search.
    fn head(&mut self, ui: &mut Ui, kit: &Kit, room: &mut Rect) {
        let mut ids: Vec<&str> = list(&self.groups).iter().map(|g| text_of(&g["id"])).collect();
        ids.push(PARTS);
        let open = ids.iter().position(|id| self.search.is_empty() && self.group == *id);
        let mut at = room.min;
        let mut pressed = None;
        for (i, id) in ids.iter().enumerate() {
            let name = kit.say(&format!("build.group.{id}"));
            let long = ui.painter().layout_no_wrap(name.clone(), Weight::Fell.font(m::ITEM), m::BONE).size().x;
            if at.x > room.left() && at.x + long > room.right() {
                at = pos2(room.left(), at.y + 30.0);
            }
            if m::word_button(ui, kit, at, &name, m::ITEM, open == Some(i), true).clicked() {
                pressed = Some(i);
            }
            at.x += long + 18.0;
        }
        if let Some(i) = pressed {
            self.group = ids[i].to_owned();
            self.parts.clear();
            self.search.clear();
            self.chosen = 0;
        }
        room.min.y = at.y + 38.0;
        let field = cut_top(room, 32.0);
        let under = field.bottom() - 1.0;
        let ink = m::faded(m::BONE, 0.45);
        m::line(ui.painter(), pos2(field.left(), under), pos2(field.right(), under), 1.0, ink, false);
        fine::lens(ui.painter(), field.left_center() + vec2(10.0, 0.0));
        let empty = self.search.is_empty();
        let edit = egui::TextEdit::singleline(&mut self.search)
            .font(Weight::Regular.font(BODY))
            .text_color(TEXT)
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER);
        let inside = Rect::from_min_max(field.min + vec2(26.0, 2.0), field.max - vec2(4.0, 4.0));
        if empty {
            kit.write(
                ui.painter(),
                field.left_center() + vec2(28.0, 0.0),
                Align2::LEFT_CENTER,
                &kit.say("build.search"),
                BODY,
                SOFT,
                Weight::Regular,
            );
        }
        if ui.put(inside, edit).changed() {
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

/// One line of the list: a small picture and the name, and under it why it can't be built or what
/// the search found in it.
fn show_row(ui: &Ui, kit: &Kit, place: Rect, e: &Value, words: &str, locked: bool, lit: bool) {
    let p = ui.painter();
    let picture = Rect::from_center_size(place.left_center() + vec2(34.0, 0.0), Vec2::splat(44.0));
    let strength = if locked { Color32::from_white_alpha(97) } else { Color32::WHITE };
    kit.draw_icon(p, &icon(e), picture, strength);
    let left = place.left() + 66.0;
    let wide = place.right() - left - 4.0;
    let found = product_that_fits(kit, e, words).filter(|_| !words.is_empty());
    let note = if locked {
        let unlock = kit.words.name("unlock", text_of(&e["locked_by"]));
        Some((kit.words.with("build.locked_card", &[("unlock", &unlock)]), m::OFF))
    } else if let Some(found) = found {
        Some((found, m::DIM))
    } else if !ready(e) {
        Some((kit.say("build.do_poor"), BAD))
    } else {
        None
    };
    // What tells the tiers of belts, lifts, pipes and shafts apart.
    let carried = (e["kind"] == "line").then(|| carries(kit, &e["facts"])).flatten();
    let note = match (carried, note) {
        (Some(carried), Some((note, ink))) => Some((format!("{carried} · {note}"), ink)),
        (Some(carried), None) => Some((carried, m::DIM)),
        (None, note) => note,
    };
    let ink = match (locked, lit) {
        (true, _) => m::OFF,
        (false, true) => m::BONE,
        (false, false) => m::DIM,
    };
    let top = if note.is_some() { place.top() + 6.0 } else { place.top() + 14.0 };
    m::fitted(p, pos2(left, top), wide, &name(kit, e), m::ITEM, ink, Weight::Fell);
    if let Some((note, ink)) = note {
        kit.write_in(p, pos2(left, place.top() + 29.0), wide, &note, m::LEAST, ink, Weight::Regular);
    }
}

/// The middle of the bench: the building on its ground plan, and under it what it can do.
fn stage(ui: &mut Ui, kit: &Kit, room: Rect, e: &Value) {
    let facts = &e["facts"];
    let metres = |i: usize| num(&facts["size_cm"][i]) / 100.0;
    let said = |n: f64| kit.words.with("build.metres", &[("n", &kit.words.number(n, 1))]);
    let plan =
        facts["size_cm"].is_array().then(|| ([metres(0) as f32, metres(2) as f32], [said(metres(0)), said(metres(2))]));
    let side = (room.width() * 0.76).min(400.0);
    let middle = pos2(room.center().x, room.top() + room.height() * 0.43);
    ground::stand(kit, ui.painter(), middle, side, &icon(e), plan);
    let lists: Vec<(&str, &str, &str)> =
        [("build.can_make", "makes", "recipe"), ("build.can_dig", "digs", "item"), ("build.can_burn", "burns", "item")]
            .into_iter()
            .filter(|(_, what, _)| !list(&facts[*what]).is_empty())
            .collect();
    if lists.is_empty() {
        return;
    }
    let place = Rect::from_min_max(pos2(room.left(), room.bottom() - 128.0), pos2(room.right(), room.bottom() - 22.0));
    scrolled(ui, place, "can", |ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(4.0);
        for (title, what, kind) in lists {
            ui.horizontal_top(|ui| {
                let (at, _) = ui.allocate_exact_size(vec2(96.0, 36.0), Sense::hover());
                kit.write(
                    ui.painter(),
                    at.left_center(),
                    Align2::LEFT_CENTER,
                    &kit.say(title),
                    SMALL,
                    SOFT,
                    Weight::Medium,
                );
                ui.horizontal_wrapped(|ui| {
                    for id in list(&facts[what]) {
                        let id = text_of(id);
                        let item = if kind == "recipe" { kit.words.product_of(id) } else { id };
                        let slot = kit.slot(ui, item, None, 36.0, "button");
                        kit.tip(slot, &kit.words.name(kind, id));
                    }
                });
            });
        }
    });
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

/// Everything about one building. True when the player wants to build it.
fn about(ui: &mut Ui, kit: &Kit, place: Rect, e: &Value) -> bool {
    let w = &kit.words;
    let mut room = place;
    let facts = &e["facts"];
    let cost = list(&e["cost"]);
    let locked = text_of(&e["locked_by"]);
    let can = locked.is_empty() && ready(e);
    let pays = yes(&e["can_pay"]);
    let reason = if can && pays { 0.0 } else { 44.0 };
    let foot = cut_bottom(&mut room, 38.0 + cost.len() as f32 * 28.0 + reason + 66.0);
    scrolled(ui, room, "about", |ui| {
        ui.set_max_width(room.width() - 10.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        kit.text(ui, name(kit, e), 40.0, m::BONE, Weight::Fell);
        kit.text(ui, kit.say(&format!("build.kind.{}", text_of(&e["kind"]))), SMALL, SOFT, Weight::Regular);
        ui.add_space(8.0);
        kit.text(
            ui,
            w.text(text_of(&e["text"]), text_of(&e["id"]), "description"),
            m::SENTENCE,
            m::DIM,
            Weight::Regular,
        );
        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        for (what, value) in fact_table(kit, facts) {
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 23.0), Sense::hover());
            let p = ui.painter();
            kit.write(p, line.left_center(), Align2::LEFT_CENTER, &kit.say(what), BODY, SOFT, Weight::Regular);
            kit.write(p, line.right_center(), Align2::RIGHT_CENTER, &value, BODY, TEXT, Weight::Bold);
        }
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
        if !can || !pays {
            let words = if can {
                kit.say("build.fitted_later")
            } else if locked.is_empty() {
                kit.say("build.cannot_pay")
            } else {
                w.with("build.locked", &[("unlock", &w.name("unlock", locked))])
            };
            ui.add_space(6.0);
            kit.text(ui, words, SMALL, SOFT, Weight::Regular);
        }
    });
    let key = if can {
        if pays {
            "build.do"
        } else {
            "build.do_outline"
        }
    } else if locked.is_empty() {
        "build.do_poor"
    } else {
        "build.do_locked"
    };
    let button = Rect::from_min_max(pos2(foot.left(), foot.bottom() - 54.0), foot.max);
    m::main_button(ui, kit, button, &kit.say(key), can).clicked()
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
