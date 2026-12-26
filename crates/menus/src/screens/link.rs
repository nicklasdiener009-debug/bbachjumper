//! How the line to the world is doing: a page before the game, a quiet plate over everything while
//! a lost connection comes back, and the reason when it doesn't.

use crate::fine;
use crate::kit::*;
use crate::look::*;
use crate::measured;
use crate::{Door, Next, Want};
use egui::{pos2, vec2, Align2, Color32, Painter, Pos2, Rect, Ui, Vec2};
use serde_json::{json, Value};

/// A hiccup shorter than this is never mentioned.
const PATIENCE: f64 = 0.8;
/// Seconds that "connected again" stays.
const BACK: f64 = 3.0;
/// Of coming into a world, `link.step.1` to this.
const STEPS: u64 = 4;

/// Watches the line during play.
#[derive(Default)]
pub struct Link {
    now: Value,
    /// Since when the line is broken.
    lost: Option<f64>,
    /// When it came back after it had been seen broken.
    back: Option<f64>,
}

impl Link {
    pub fn refresh(&mut self, door: &dyn Door, now: f64) {
        self.now = door.ask(&json!({"ask": "link"}));
        match text_of(&self.now["state"]) {
            "connecting" => drop(self.lost.get_or_insert(now)),
            "playing" => {
                if self.lost.take().is_some_and(|since| now - since > PATIENCE) {
                    self.back = Some(now);
                }
            }
            _ => self.lost = None,
        }
    }

    /// The game is over, so nothing else can be done.
    pub fn ended(&self) -> bool {
        self.now["state"] == "ended"
    }

    /// Lies over the game and every open screen.
    pub fn show(&self, ui: &mut Ui, kit: &Kit, now: f64) -> Option<Next> {
        let screen = ui.ctx().content_rect();
        if self.ended() {
            ui.painter().rect_filled(screen, 0.0, Color32::from_rgba_unmultiplied(5, 5, 6, 165));
            return page(ui, kit, Rect::from_center_size(screen.center(), vec2(600.0, 330.0)), &self.now, true);
        }
        let p = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("link")));
        if let Some(since) = self.lost.filter(|since| now - since > PATIENCE) {
            let seen = ((now - since - PATIENCE) / 0.3).clamp(0.0, 1.0) as f32;
            let on = plate(&p, screen, vec2(430.0, 78.0), seen);
            let p = faded(&p, seen);
            searching(&p, on.left_center() + vec2(42.0, 0.0), 22.0, now);
            let left = on.left() + 82.0;
            let before = yes(&self.now["before"]);
            let title = if before { kit.say("link.lost") } else { looking(kit, &self.now) };
            kit.write(&p, pos2(left, on.top() + 25.0), Align2::LEFT_CENTER, &title, 19.0, HEAD, Weight::Bold);
            let try_ = trying(kit, &self.now, "link.lost_trying", "link.lost_again");
            let line = if before { format!("{try_} {}", kit.say("link.lost_calm")) } else { try_ };
            kit.write(&p, pos2(left, on.top() + 50.0), Align2::LEFT_CENTER, &line, SMALL, TEXT, Weight::Regular);
        } else if let Some(left) = self.back.map(|b| b + BACK - now).filter(|left| *left > 0.0) {
            let seen = (left / 0.5).min(1.0) as f32;
            let on = plate(&p, screen, vec2(250.0, 46.0), seen);
            let p = faded(&p, seen);
            fine::tick(&p, on.left_center() + vec2(30.0, 0.0), 18.0);
            let at = on.left_center() + vec2(54.0, 0.0);
            kit.write(&p, at, Align2::LEFT_CENTER, &kit.say("link.back"), BODY, HEAD, Weight::Bold);
        }
        None
    }
}

/// Looking for a world, or why it can't be entered. `play`: the game runs already, and leaving it
/// is all that is left.
pub fn page(ui: &mut Ui, kit: &Kit, place: Rect, link: &Value, play: bool) -> Option<Next> {
    let ended = link["state"] == "ended";
    let before = yes(&link["before"]);
    let p = ui.painter();
    let sign = pos2(place.center().x, place.top() + 74.0);
    let title = if ended {
        fine::seal(p, sign, 44.0);
        kit.say(if before { "link.ended" } else { "link.not_in" })
    } else {
        // While it looks without steps to show, one line across the foot of the screen.
        if link["step"].is_null() {
            let screen = ui.ctx().content_rect();
            searching(
                p,
                pos2(screen.center().x, screen.bottom() - 26.0),
                screen.width() / 2.0 - 72.0,
                ui.input(|i| i.time),
            );
        }
        looking(kit, link)
    };
    // How far it has really got: a part of the line for each step done, and the name of this one.
    if let Some(step) = link["step"].as_u64().filter(|_| !ended) {
        let step = step.min(STEPS) as usize;
        let (wide, y) = (320.0, place.bottom() - 112.0);
        let from = pos2(place.center().x - wide / 2.0, y);
        measured::rule(p, from, wide, STEPS as usize, 6.0, 0.5, false);
        let done = wide * step.saturating_sub(1) as f32 / STEPS as f32;
        if done > 0.0 {
            measured::chalk(kit, p, from, from + vec2(done, 0.0), measured::STROKE, 1.0);
        }
        // A small mark runs along the step under way: it is waited for, not stuck.
        if step > 0 {
            let part = wide / STEPS as f32;
            let time = ui.input(|i| i.time);
            let along = (time * 0.9).fract() as f32 * (part - 12.0);
            let at = from + vec2(done + along, 0.0);
            measured::line(p, at, at + vec2(12.0, 0.0), measured::STROKE, measured::BONE, false);
            ui.ctx().request_repaint();
        }
        let words = kit.say(&format!("link.step.{step}"));
        kit.write(p, pos2(place.center().x, y - 20.0), Align2::CENTER_CENTER, &words, SMALL, SOFT, Weight::Regular);
    }
    let at = pos2(place.center().x, place.top() + 144.0);
    kit.write(p, at, Align2::CENTER_CENTER, &title, 34.0, HEAD, Weight::Fell);
    let line = if ended {
        let key = format!("link.why.{}", text_of(&link["why"]));
        match text_of(&link["text"]) {
            "" if !kit.words.knows(&key) => kit.say("link.why.other"),
            _ if kit.words.knows(&key) => kit.say(&key),
            text => text.to_owned(),
        }
    } else {
        trying(kit, link, "link.trying", "link.again")
    };
    // A friend's world that never answered: the usual reasons.
    let hint = !ended && !before && yes(&link["friend"]);
    let line = if hint { format!("{line}\n{}", kit.say("link.hint")) } else { line };
    let mend = ended && yes(&link["mend"]);
    let line = if mend { format!("{line}\n{}", kit.say("link.mend_about")) } else { line };
    let mut job = egui::text::LayoutJob::simple(line, Weight::Regular.font(BODY), TEXT, place.width() - 90.0);
    job.halign = egui::Align::Center;
    let galley = p.layout_job(job);
    p.galley(at + vec2(0.0, 28.0), galley, TEXT);
    let mut button = Rect::from_center_size(pos2(place.center().x, place.bottom() - 56.0), vec2(220.0, 42.0));
    if mend {
        let left = button.translate(vec2(-118.0, 0.0));
        if kit.button_at(ui, left, &kit.say("link.mend"), Kind::Plain, true).clicked() {
            return Some(Next::Wish(json!({"do": "play_world", "world": link["world"], "mend": true})));
        }
        button = button.translate(vec2(118.0, 0.0));
    }
    let words = kit.say(match (ended, play) {
        (true, true) => "link.home",
        (true, false) => "link.fine",
        _ => "link.stop",
    });
    let kind = if ended { Kind::Main } else { Kind::Plain };
    let clicked = kit.button_at(ui, button, &words, kind, true).clicked();
    clicked.then(|| if play { Next::Want(Want::Home) } else { Next::Wish(json!({"do": "stop_joining"})) })
}

fn looking(kit: &Kit, link: &Value) -> String {
    let name = match text_of(&link["name"]) {
        "" => kit.say("link.a_world"),
        name => name.to_owned(),
    };
    kit.words.with("link.looking", &[("name", &name)])
}

fn trying(kit: &Kit, link: &Value, now: &str, later: &str) -> String {
    let wait = num(&link["wait_s"]).ceil();
    if wait < 1.0 {
        return kit.say(now);
    }
    kit.words.with(later, &[("n", &kit.words.number(wait, 0))])
}

/// A measured line, `half` to both sides, with a stroke of chalk that travels along it.
fn searching(p: &Painter, middle: Pos2, half: f32, time: f64) {
    let from = middle - vec2(half, 0.0);
    measured::rule(p, from, 2.0 * half, 12, 4.0, 0.45, false);
    let long = half * 0.22;
    let at = (time * 0.45).fract() as f32 * (2.0 * half + long) - long;
    let ends = |x: f32| from + vec2(x.clamp(0.0, 2.0 * half), 0.0);
    measured::line(p, ends(at), ends(at + long), measured::STROKE, measured::CHALK, false);
    p.ctx().request_repaint();
}

fn faded(p: &Painter, seen: f32) -> Painter {
    let mut p = p.clone();
    p.multiply_opacity(seen);
    p
}

/// At the top in the middle, where nothing else of the game stands.
fn plate(p: &Painter, screen: Rect, size: Vec2, seen: f32) -> Rect {
    let on = Rect::from_min_size(pos2(screen.center().x - size.x / 2.0, screen.top() + 22.0), size);
    let p = faded(p, seen);
    let shadow = egui::epaint::Shadow { offset: [0, 0], blur: 40, spread: 8, color: measured::shade(0.9) };
    p.add(shadow.as_shape(on, 8.0));
    on
}
