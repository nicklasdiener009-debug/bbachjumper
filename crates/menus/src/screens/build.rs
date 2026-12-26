//! Everything the team can build, by group. Picking one puts it into the player's hands.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::measured;
use crate::{Door, Next, Want};
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Ui, Vec2};
use serde_json::{json, Value};

const SIDE: f32 = 308.0;
const CARD: Vec2 = vec2(194.0, 162.0);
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
        let w = kit.window(ui, &kit.say("build.title"), vec2(1224.0, 676.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        self.head(ui, kit, w.top);
        let words = self.search.trim().to_lowercase();
        let mut room = w.room;
        let by_parts = words.is_empty() && self.group == PARTS;
        if by_parts {
            let row = cut_top(&mut room, 74.0);
            self.put_together(ui, kit, row);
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
        let side = cut_right(&mut room, SIDE);
        if !words.is_empty() {
            let line = cut_top(&mut room, 18.0);
            let key = if entries.len() == 1 { "build.found_one" } else { "build.found" };
            let words = kit.words.with(key, &[("n", &entries.len().to_string()), ("words", self.search.trim())]);
            kit.write(ui.painter(), line.left_top(), Align2::LEFT_TOP, &words, BODY, SOFT, Weight::Medium);
        }
        let mut shown = self.chosen;
        let mut take = None;
        room.max.x += 6.0;
        // With large text three stand beside each other, so that a price fits.
        let columns = if room.width() > 4.0 * 176.0 { 4 } else { 3 };
        let rows = entries.len().div_ceil(columns);
        let wide = (room.width() - 18.0 - 10.0 * (columns as f32 - 1.0)) / columns as f32;
        let height = CARD.y;
        scrolled(ui, room, "cards", |ui| {
            let all = ui
                .allocate_exact_size(vec2(room.width() - 14.0, rows as f32 * (height + 10.0) - 8.0), Sense::hover())
                .0;
            for (i, e) in entries.iter().enumerate() {
                let step = vec2((i % columns) as f32 * (wide + 10.0), (i / columns) as f32 * (height + 10.0));
                let place = Rect::from_min_size(all.min + vec2(1.0, 1.0) + step, vec2(wide, height));
                let locked = !text_of(&e["locked_by"]).is_empty();
                let kind = if i == self.chosen { Card::Chosen } else { Card::Plain };
                let card = kit.card(ui, place, ui.scope_id().with(text_of(&e["id"])), &name(kit, e), kind);
                if card.hovered() {
                    shown = i;
                }
                if card.clicked() || card.gained_focus() {
                    self.chosen = i;
                }
                if card.double_clicked() {
                    take = Some(i);
                }
                show_card(ui, kit, place, e, &words, locked);
            }
        });
        if about(ui, kit, side, &entries[shown]) {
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

    /// The groups as tabs, and the search.
    fn head(&mut self, ui: &mut Ui, kit: &Kit, mut top: Rect) {
        let field = cut_right(&mut top, 240.0);
        let mut ids: Vec<&str> = list(&self.groups).iter().map(|g| text_of(&g["id"])).collect();
        ids.push(PARTS);
        let names: Vec<String> = ids.iter().map(|id| kit.say(&format!("build.group.{id}"))).collect();
        let open = ids.iter().position(|id| self.search.is_empty() && self.group == *id);
        if let Some(i) = kit.tabs(ui, top, &names, open) {
            self.group = ids[i].to_owned();
            self.parts.clear();
            self.search.clear();
            self.chosen = 0;
        }
        kit.look.plate(ui.painter(), "field", field);
        fine::lens(ui.painter(), field.left_center() + vec2(18.0, 0.0));
        let empty = self.search.is_empty();
        let edit = egui::TextEdit::singleline(&mut self.search)
            .font(Weight::Regular.font(BODY))
            .text_color(TEXT)
            .frame(egui::Frame::NONE)
            .align(egui::Align2::LEFT_CENTER);
        let inside = Rect::from_min_max(field.min + vec2(34.0, 4.0), field.max - vec2(8.0, 4.0));
        if empty {
            kit.write(
                ui.painter(),
                field.left_center() + vec2(36.0, 0.0),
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
    fn put_together(&mut self, ui: &mut Ui, kit: &Kit, row: Rect) {
        const SLOT: f32 = 46.0;
        let mut others: Vec<(String, f64)> = vec![];
        for c in self.of_parts().iter().flat_map(|e| list(&e["cost"])) {
            let item = text_of(&c["item"]);
            if !self.parts.iter().any(|p| p == item) && !others.iter().any(|(id, _)| id == item) {
                others.push((item.to_owned(), num(&c["have"])));
            }
        }
        others.sort_by_key(|(_, have)| *have <= 0.0);
        let key = if self.parts.is_empty() { "build.parts_hint" } else { "build.parts_more" };
        kit.write(ui.painter(), row.left_top(), Align2::LEFT_TOP, &kit.say(key), BODY, SOFT, Weight::Medium);
        let line = Rect::from_min_max(pos2(row.left(), row.bottom() - SLOT), row.max);
        let fit = ((row.width() + 6.0) / (SLOT + 6.0)) as usize;
        let all: Vec<(String, f64)> = self.parts.iter().map(|p| (p.clone(), -1.0)).chain(others).take(fit).collect();
        let pressed = inside(ui, line, "parts", |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let mut pressed = None;
                for (i, (item, have)) in all.iter().enumerate() {
                    let slot = kit.slot(ui, item, Some(*have), SLOT, "slot");
                    if i < self.parts.len() {
                        let edge = egui::Stroke::new(2.0, HEAD);
                        ui.painter().rect_stroke(slot.rect, 3.0, edge, egui::StrokeKind::Inside);
                    } else if *have <= 0.0 {
                        ui.painter().rect_filled(slot.rect, 3.0, Color32::from_black_alpha(120));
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
        let box_ = Rect::from_center_size(room.center(), vec2(440.0, 260.0));
        let again = inside(ui, box_, "nothing", |ui| {
            ui.vertical_centered(|ui| {
                kit.icon(ui, "ui.search", 72.0);
                kit.text(ui, kit.words.with("build.none", &[("words", self.search.trim())]), BIG, HEAD, Weight::Bold);
                kit.text(ui, kit.say("build.none_why"), BODY, TEXT, Weight::Regular);
                ui.add_space(6.0);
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

/// The thing itself, its name and its price. What it does stands at the side.
fn show_card(ui: &Ui, kit: &Kit, place: Rect, e: &Value, words: &str, locked: bool) {
    let p = ui.painter();
    let picture = Rect::from_min_size(pos2(place.center().x - 50.0, place.top() + 5.0), Vec2::splat(100.0));
    fine::glow(p, picture.center(), vec2(place.width() * 0.46, 56.0), rgb(0x6D5A3D).gamma_multiply(0.33));
    kit.draw_icon(p, &icon(e), picture, if locked { Color32::from_white_alpha(100) } else { Color32::WHITE });
    let wide = place.width() - 20.0;
    let left = place.left() + 11.0;
    let title = p.layout(name(kit, e), Weight::Bold.font(BODY), Color32::PLACEHOLDER, wide);
    // A second line of the name pushes the picture's foot, never the price.
    let lines = title.rows.len();
    let below = title.size().y;
    let foot = place.bottom() - 32.0;
    let top = if lines > 1 { foot - below - 1.0 } else { place.top() + 105.0 };
    p.galley(pos2(left, top), title, if locked { SOFT } else { fine::NAME });
    let found = product_that_fits(kit, e, words).filter(|_| !words.is_empty());
    if locked {
        let unlock = kit.words.name("unlock", text_of(&e["locked_by"]));
        let words = kit.words.with("build.locked_card", &[("unlock", &unlock)]);
        kit.write_in(p, pos2(left, foot + 3.0), wide, &words, SMALL, SOFT, Weight::Regular);
    } else if let Some(found) = found {
        kit.write_in(p, pos2(left, foot + 3.0), wide, &found, SMALL, HEAD, Weight::Medium);
    } else {
        kit.price_row(p, pos2(left - 2.0, foot), list(&e["cost"]));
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

/// Everything about one building. True when the player wants to build it.
fn about(ui: &mut Ui, kit: &Kit, place: Rect, e: &Value) -> bool {
    let w = &kit.words;
    let mut room = kit.hollow(ui.painter(), place);
    room.min.x += 2.0;
    let facts = &e["facts"];
    let cost = list(&e["cost"]);
    let locked = text_of(&e["locked_by"]);
    let can = locked.is_empty() && ready(e);
    let pays = yes(&e["can_pay"]);
    let reason = if can && pays { 0.0 } else { 46.0 };
    let foot = cut_bottom(&mut room, 38.0 + cost.len() as f32 * 31.0 + reason + 48.0);
    // Lower where the price is long, so that what it does stays in sight.
    let niche = (room.height() - 150.0).clamp(130.0, 208.0);
    scrolled(ui, room, "about", |ui| {
        let (at, _) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, niche), Sense::hover());
        let (metres, deep) = (num(&facts["size_cm"][0]) / 100.0, num(&facts["size_cm"][2]) / 100.0);
        let stands = fine::niche(ui.painter(), at, metres as f32);
        // The ground it takes: its width on the line under it, its depth on one beside it.
        if facts["size_cm"].is_array() {
            let p = ui.painter();
            let words = |n: f64| w.with("build.metres", &[("n", &w.number(n, 1))]);
            let foot = pos2(stands.center().x, at.bottom() - 9.0);
            let side = pos2(foot.x - 103.0f32.min(at.width() / 2.0 - 4.0), foot.y);
            let long = stands.height() * 0.7;
            measured::line(p, side, side - vec2(0.0, long), 1.0, measured::faded(measured::BONE, 0.6), false);
            for y in [0.0, long] {
                let tick = side - vec2(0.0, y);
                measured::line(p, tick, tick + vec2(6.0, 0.0), 1.0, measured::faded(measured::BONE, 0.6), false);
            }
            kit.write(
                p,
                side + vec2(10.0, -long / 2.0),
                Align2::LEFT_CENTER,
                &words(deep),
                SMALL,
                SOFT,
                Weight::Regular,
            );
            let right = pos2(foot.x + 103.0f32.min(at.width() / 2.0 - 4.0), foot.y - 9.0);
            kit.write(p, right, Align2::RIGHT_CENTER, &words(metres), SMALL, SOFT, Weight::Regular);
        }
        fine::glow(ui.painter(), stands.center_bottom(), vec2(62.0, 12.0), Color32::from_black_alpha(110));
        kit.draw_icon(ui.painter(), &icon(e), stands, Color32::WHITE);
        ui.spacing_mut().item_spacing.y = 4.0;
        let kind = kit.say(&format!("build.kind.{}", text_of(&e["kind"])));
        kit.text(ui, name(kit, e), 23.0, fine::NAME, Weight::Bold);
        kit.text(ui, kind, SMALL, SOFT, Weight::Regular);
        kit.text(ui, w.text(text_of(&e["text"]), text_of(&e["id"]), "description"), 16.0, TEXT, Weight::Regular);
        ui.spacing_mut().item_spacing.y = 3.0;
        for (what, value) in fact_table(kit, facts) {
            let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 21.0), Sense::hover());
            kit.write(
                ui.painter(),
                line.left_center(),
                Align2::LEFT_CENTER,
                &kit.say(what),
                BODY,
                SOFT,
                Weight::Regular,
            );
            kit.write(
                ui.painter(),
                line.right_center() - vec2(4.0, 0.0),
                Align2::RIGHT_CENTER,
                &value,
                BODY,
                TEXT,
                Weight::Bold,
            );
        }
        for (title, what, kind) in [
            ("build.can_make", "makes", "recipe"),
            ("build.can_dig", "digs", "item"),
            ("build.can_burn", "burns", "item"),
        ] {
            let ids = list(&facts[what]);
            if ids.is_empty() {
                continue;
            }
            ui.add_space(4.0);
            kit.text(ui, kit.say(title), BODY, HEAD, Weight::Bold);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(4.0);
                for id in ids {
                    let id = text_of(id);
                    let item = if kind == "recipe" { w.product_of(id) } else { id };
                    let slot = kit.slot(ui, item, None, 42.0, "slot");
                    kit.tip(slot, &w.name(kind, id));
                }
            });
        }
    });
    inside(ui, foot, "price", |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        let length = num(&facts["metres_per_price"]);
        let words = if length > 0.0 {
            w.with("build.cost_length", &[("n", &w.number(length, 1))])
        } else {
            kit.say("build.cost")
        };
        kit.heading(ui, &words);
        ui.spacing_mut().item_spacing.y = 4.0;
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
            ui.horizontal(|ui| {
                kit.icon(ui, if locked.is_empty() { "ui.warning" } else { "ui.lock" }, 24.0);
                kit.text(ui, words, SMALL, SOFT, Weight::Regular);
            });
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
    let button = Rect::from_min_max(pos2(foot.left(), foot.bottom() - 40.0), foot.max);
    kit.button_at(ui, button, &kit.say(key), Kind::Main, can).clicked()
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
