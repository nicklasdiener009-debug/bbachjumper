//! The graphics page: how large and how fine the picture is, and what it is allowed to cost. Like the
//! settings it shows only what the engine passes in, and every change is said at once.

use crate::kit::*;
use crate::look::*;
use crate::{fine, Next, Want};
use egui::{pos2, vec2, Align2, Id, Key, Rect, Sense, Ui};
use serde_json::{json, Map, Value};

/// What can stand in a row that is turned from one to the next.
enum Choice {
    /// Numbers with a text of their own each: this and ".<number>".
    Named(&'static [i64], &'static str),
    /// Numbers in this text, unless `settings.<name>.<number>` says it in words.
    Counted(&'static [i64], &'static str),
    /// The words in the list that the engine passes in under this name.
    Given(&'static str),
}

struct Row {
    name: &'static str,
    /// Nothing: on or off.
    choice: Option<Choice>,
}

const fn row(name: &'static str, choice: Choice) -> Row {
    Row { name, choice: Some(choice) }
}

const fn on_off(name: &'static str) -> Row {
    Row { name, choice: None }
}

const LEVELS: Choice = Choice::Named(&[-1, 0, 1, 2], "settings.part");

const SCREEN: &[Row] = &[
    on_off("fullscreen"),
    row("window", Choice::Given("windows")),
    row(
        "drawn",
        Choice::Counted(&[0, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100], "settings.percent"),
    ),
    on_off("ease"),
    on_off("vsync"),
    row("cap", Choice::Counted(&[0, 30, 40, 60, 75, 90, 120, 144, 165, 240], "settings.per_second")),
    on_off("counter"),
    row(
        "brightness",
        Choice::Counted(&[50, 60, 70, 80, 90, 95, 100, 105, 110, 120, 130, 140, 150], "settings.percent"),
    ),
    row("colour_blind", Choice::Named(&[0, 1, 2, 3], "settings.colours")),
];

const DETAIL: &[Row] = &[
    row("quality", Choice::Named(&[-1, 0, 1, 2], "settings.quality")),
    row("shadows", LEVELS),
    row("light", LEVELS),
    row("reflections", LEVELS),
    row("textures", LEVELS),
    row("effects", LEVELS),
    row("plants", LEVELS),
    row("distance", LEVELS),
    row("edges", LEVELS),
];

/// Whether there is anything to show here.
pub fn has(values: &Map<String, Value>) -> bool {
    SCREEN.iter().chain(DETAIL).any(|r| values.contains_key(r.name))
}

/// `open` is where it is kept that this page is open.
pub fn show(ui: &mut Ui, kit: &Kit, values: &mut Map<String, Value>, open: Id) -> Next {
    let w = kit.window(ui, &kit.say("settings.graphics"), vec2(1040.0, 690.0));
    let mut room = w.room;
    let mut foot = cut_bottom(&mut room, 38.0);
    let back = cut_left(&mut foot, 96.0);
    if kit.button_at(ui, back, &kit.say("machine.back"), Kind::Plain, true).clicked() || w.closed {
        ui.data_mut(|d| d.insert_temp(open, false));
    }
    let usual = Rect::from_min_size(pos2(back.right() + 14.0, back.top()), vec2(190.0, back.height()));
    let mut next = Next::Stay;
    if kit.button_at(ui, usual, &kit.say("settings.usual_picture"), Kind::Plain, true).clicked() {
        next = Next::Want(Want::Set { what: "usual_picture".into(), to: json!(true) });
    }
    let half = (room.width() - 36.0) / 2.0;
    let left = cut_left(&mut room, half);
    room.min.x += 36.0;
    for (on, headline, rows, hint) in [
        (left, "settings.screen", SCREEN, "settings.screen_hint"),
        (room, "settings.detail", DETAIL, "settings.detail_hint"),
    ] {
        scrolled(ui, on, headline, |ui| {
            kit.heading(ui, &kit.say(headline));
            ui.spacing_mut().item_spacing.y = 4.0;
            for row in rows {
                let given = match &row.choice {
                    Some(Choice::Given(from)) => values.get(*from).cloned(),
                    _ => None,
                };
                let Some(now) = values.get_mut(row.name) else { continue };
                if turn(ui, kit, row, given.as_ref(), now) {
                    next = Next::Want(Want::Set { what: row.name.into(), to: now.clone() });
                }
            }
            ui.add_space(8.0);
            kit.text(ui, kit.say(hint), SMALL, SOFT, Weight::Regular);
        });
    }
    next
}

/// A row that is turned through the words in the list that the engine passes in under `from`, as the
/// sound devices on the settings page. Says whether it was changed.
pub(crate) fn chooser(ui: &mut Ui, kit: &Kit, name: &'static str, list: Option<&Value>, now: &mut Value) -> bool {
    turn(ui, kit, &row(name, Choice::Given("")), list, now)
}

/// More letters than this don't fit between the arrows.
const FITS: usize = 22;

/// The words of a list from the engine as they are shown. No word stands for the usual device.
fn shown(kit: &Kit, words: &str) -> String {
    match words.chars().count() {
        0 => kit.say("settings.usual_device"),
        1..=FITS => words.to_owned(),
        _ => words.chars().take(FITS - 1).chain(['…']).collect(),
    }
}

/// Shows one row, and says whether it was changed.
fn turn(ui: &mut Ui, kit: &Kit, row: &Row, given: Option<&Value>, now: &mut Value) -> bool {
    let words = kit.say(&format!("settings.{}", row.name));
    let Some(choice) = &row.choice else {
        let on = yes(now);
        let clicked = kit.check(ui, &words, on).clicked();
        if clicked {
            *now = json!(!on);
        }
        return clicked;
    };
    let all: Vec<(Value, String)> = match choice {
        Choice::Named(numbers, of) => numbers.iter().map(|n| (json!(n), kit.say(&format!("{of}.{n}")))).collect(),
        Choice::Counted(numbers, unit) => numbers
            .iter()
            .map(|n| {
                let own = format!("settings.{}.{n}", row.name);
                let words = if kit.words.knows(&own) {
                    kit.say(&own)
                } else {
                    kit.words.with(unit, &[("n", &kit.words.number(*n as f64, 0))])
                };
                (json!(n), words)
            })
            .collect(),
        Choice::Given(_) => {
            given.map(list).unwrap_or(&[]).iter().map(|v| (v.clone(), shown(kit, text_of(v)))).collect()
        }
    };
    // A number that came from the file may lie between two of ours.
    let here = all
        .iter()
        .position(|(v, _)| if v.is_number() { num(v) >= num(now) } else { v == now })
        .unwrap_or(all.len().saturating_sub(1));
    let (on, whole) = ui.allocate_exact_size(vec2(ui.available_width() - 8.0, 34.0), Sense::focusable_noninteractive());
    let near = whole.has_focus();
    let mut step = 0i64;
    if near {
        let arrows = egui::EventFilter { horizontal_arrows: true, ..Default::default() };
        ui.memory_mut(|m| m.set_focus_lock_filter(whole.id, arrows));
        step = ui.input(|i| i.num_presses(Key::ArrowRight) as i64 - i.num_presses(Key::ArrowLeft) as i64);
    }
    let field = Rect::from_min_max(pos2(on.right() - 236.0, on.top() + 2.0), on.max - vec2(0.0, 2.0));
    let ink = if near { fine::OPEN } else { TEXT };
    kit.write(ui.painter(), on.left_center(), Align2::LEFT_CENTER, &words, BODY, ink, Weight::Regular);
    for (way, can) in [(-1i64, here > 0), (1, here + 1 < all.len())] {
        let x = if way < 0 { field.left() } else { field.right() - 34.0 };
        let place = Rect::from_min_size(pos2(x, field.top()), vec2(34.0, field.height()));
        let sense = if can { Sense::click() } else { Sense::hover() };
        let r = ui.interact(place, whole.id.with(way), sense);
        let colour = match (can, r.hovered() || r.has_focus()) {
            (false, _) => SOFT.gamma_multiply(0.4),
            (_, true) => fine::OPEN,
            _ => GOLD,
        };
        let tip = place.center() + vec2(4.0 * way as f32, 0.0);
        let back = -8.0 * way as f32;
        let points = vec![tip, tip + vec2(back, -6.5), tip + vec2(back, 6.5)];
        ui.painter().add(egui::Shape::convex_polygon(points, colour, egui::Stroke::NONE));
        let way_words = kit.say(if way < 0 { "settings.less" } else { "settings.more" });
        kit.speak(&r, &format!("{words}: {way_words}"), can);
        if r.clicked() {
            step += way;
        }
    }
    let Some((_, label)) = all.get(here) else { return false };
    kit.write(ui.painter(), field.center(), Align2::CENTER_CENTER, label, BODY, HEAD, Weight::Bold);
    kit.speak(&whole, &format!("{words} {label}"), true);
    let to = (here as i64 + step).clamp(0, all.len() as i64 - 1) as usize;
    if to != here {
        *now = all[to].0.clone();
    }
    to != here
}

/// How many pictures there are in a second, counted from the pictures themselves.
#[derive(Default)]
pub struct Counter {
    since: f64,
    pictures: u32,
    last: f64,
    longest: f64,
    shown: Option<(f64, f64)>,
}

impl Counter {
    /// Once a picture.
    pub fn picture(&mut self, now: f64) {
        self.longest = self.longest.max(now - self.last);
        self.last = now;
        self.pictures += 1;
        let took = now - self.since;
        if took >= 0.5 {
            // After a pause the first count would say nothing.
            self.shown = (took < 2.0).then_some((f64::from(self.pictures) / took, self.longest * 1000.0));
            (self.since, self.pictures, self.longest) = (now, 0, 0.0);
        }
    }

    /// In the corner during play, and above a page in the middle, where it covers nothing.
    pub fn show(&self, ui: &Ui, kit: &Kit, over_page: bool) {
        let Some((pictures, longest)) = self.shown else { return };
        let words = kit.words.with(
            "settings.counted",
            &[("n", &kit.words.number(pictures.round(), 0)), ("ms", &kit.words.number(longest.round(), 0))],
        );
        let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("counter")));
        let galley = p.layout_no_wrap(words, Weight::Medium.font(SMALL), TEXT);
        let screen = ui.ctx().content_rect();
        let at = if over_page {
            screen.center_top() + vec2(-galley.size().x / 2.0 - 6.0, 2.0)
        } else {
            screen.left_top() + vec2(8.0, 6.0)
        };
        p.rect_filled(
            Rect::from_min_size(at, galley.size() + vec2(12.0, 4.0)),
            4.0,
            egui::Color32::from_black_alpha(150),
        );
        p.galley(at + vec2(6.0, 3.0), galley, TEXT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_counter_counts_pictures_and_the_longest_wait() {
        let mut c = Counter::default();
        for i in 0..=40 {
            c.picture(100.0 + f64::from(i) / 60.0);
        }
        c.picture(100.0 + 41.0 / 60.0 + 0.05);
        for i in 0..40 {
            c.picture(100.8 + f64::from(i) / 60.0);
        }
        let (pictures, longest) = c.shown.expect("a second has passed");
        assert!((40.0..65.0).contains(&pictures), "{pictures}");
        assert!((60.0..90.0).contains(&longest), "{longest}");
    }

    /// Every part of the quality that the engine knows has its row here, and its words.
    #[test]
    fn every_part_of_the_quality_has_its_row() {
        let file: Value = serde_json::from_str(include_str!("../../../../unreal/Data/quality.json")).expect("levels");
        let parts: Vec<&str> = file["parts"].as_object().expect("parts").keys().map(String::as_str).collect();
        let rows: Vec<&str> = DETAIL.iter().skip(1).map(|r| r.name).collect();
        assert_eq!(rows.len(), parts.len());
        let words = include_str!("../../text/settings.json");
        for name in rows {
            assert!(parts.contains(&name), "the engine doesn't know {name}");
            assert!(words.contains(&format!("\"settings.{name}\"")), "no words for {name}");
        }
    }
}
