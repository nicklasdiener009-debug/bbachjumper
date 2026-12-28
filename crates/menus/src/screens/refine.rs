//! Refining a machine: it stands in the middle of a star with a ray for each line, light as far as it is refined, so that
//! no two machines look alike here. Under it what one step more in the chosen line gives and takes.

use super::gains;
use crate::kit::*;
use crate::look::*;
use crate::measured as m;
use egui::{pos2, vec2, Align, Color32, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use serde_json::{json, Value};
use std::f32::consts::{FRAC_PI_2, TAU};

/// How high what is said about the chosen line is, and how wide its goods and its button.
const TOLD: f32 = 122.0;
const PAYS: f32 = 176.0;

#[derive(Default)]
pub struct Star {
    line: String,
}

/// What the player asks for, and what the machine would make then while the pointer is on the button.
#[derive(Default)]
pub struct Asked {
    pub wish: Option<Value>,
    pub then: Option<Value>,
}

impl Star {
    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, machine: &str, refine: &Value, room: Rect) -> Asked {
        let lines = list(&refine["lines"]);
        if !lines.iter().any(|l| l["id"] == self.line.as_str()) {
            // The one a player most likely comes for: one that can go on now.
            let first = lines.iter().find(|l| text_of(&l["why"]).is_empty());
            let first = first.or_else(|| lines.iter().find(|l| l["why"] != "useless")).or(lines.first());
            self.line = first.map_or("", |l| text_of(&l["id"])).to_owned();
        }
        let p = ui.painter().clone();
        let each = num(&refine["each"]).max(1.0) as f32;
        let mut sky = room;
        let told = cut_bottom(&mut sky, TOLD);
        let far = (sky.width() / 2.0 - 58.0).min((sky.height() - 64.0) / 2.0).min(156.0);
        let near = far * 0.36;
        let middle = pos2(sky.center().x, sky.top() + far + 30.0);
        // Where so many steps lie on a ray.
        let way = |n: usize| Vec2::angled(n as f32 / lines.len().max(1) as f32 * TAU - FRAC_PI_2);
        let place = |n: usize, steps: f32| middle + way(n) * (near + (far - near) * steps / each);
        let reached: Vec<f32> = (lines.iter().enumerate())
            .map(|(n, l)| {
                ui.ctx().animate_value_with_time(ui.scope_id().with(("ray", n)), num(&l["steps"]) as f32, 0.45)
            })
            .collect();

        shape(&p, middle, &reached.iter().enumerate().map(|(n, steps)| place(n, *steps)).collect::<Vec<_>>());
        m::thing(kit, &p, middle, near * 1.7, &format!("machine.{machine}"), 1.0);
        for (n, line) in lines.iter().enumerate() {
            let (id, why) = (text_of(&line["id"]), text_of(&line["why"]));
            let here = self.line == id;
            let (from, end) = (place(n, 0.0), place(n, each));
            let useful = why != "useless";
            let faint = if useful { 0.42 } else { 0.16 };
            p.line_segment([from, end], Stroke::new(1.0, m::faded(m::BONE, faint)));
            for step in 1..=each as usize {
                // A short cross line for every step there is.
                let (at, across) = (place(n, step as f32), way(n).rot90() * 4.0);
                p.line_segment([at - across, at + across], Stroke::new(1.0, m::faded(m::BONE, faint)));
            }
            if reached[n] > 0.0 {
                m::glows(&p, from, place(n, reached[n]), m::STROKE, m::LIT);
                p.circle_filled(place(n, reached[n]), 4.0, m::LIT);
            }
            // The name at its end; the ray itself can be pressed as well.
            let name = kit.say(&format!("refine.{id}"));
            let long = p.layout_no_wrap(name.clone(), Weight::Title.font(m::ITEM), m::BONE).size();
            let out = end + way(n) * 12.0 + vec2(way(n).x * long.x * 0.5, way(n).y * 12.0);
            let r = m::word_button(ui, kit, out - vec2(long.x * 0.5, 12.0), &name, m::ITEM, here, useful);
            let ray = Rect::from_two_pos(from, end).expand(9.0);
            let ray =
                ui.interact(ray, ui.scope_id().with(("ray", id)), if useful { Sense::CLICK } else { Sense::hover() });
            let on_it = ray.interact_pointer_pos().is_some_and(|at| near_line(at, from, end) < 14.0);
            if r.clicked() || ray.clicked() && on_it {
                self.line = id.to_owned();
            }
        }
        let gaps = [("n", &*num(&refine["used"]).to_string()), ("of", &*num(&refine["most"]).to_string())];
        let steps = kit.words.with("refine.steps", &gaps);
        m::words(&p, room.min, Align::Min, &steps, m::SENTENCE, m::DIM, Weight::Medium, false);

        let line = lines.iter().find(|l| l["id"] == self.line.as_str()).cloned();
        line.map_or_else(Asked::default, |line| self.told(ui, kit, &line, told))
    }

    /// What one step more gives and takes, the button for it, and a way back.
    fn told(&self, ui: &mut Ui, kit: &Kit, line: &Value, on: Rect) -> Asked {
        let mut asked = Asked::default();
        let p = ui.painter().clone();
        let mut left = on;
        let right = cut_right(&mut left, PAYS);
        left.max.x -= 14.0;
        let end = gains::short(ui, kit, left, list(&line["gives"]));
        if num(&line["steps"]) > 0.0 {
            let at = pos2(left.left(), end + 6.0);
            if m::word_button(ui, kit, at, &kit.say("refine.less"), m::SENTENCE, false, true).clicked() {
                asked.wish = Some(json!({"do": "refine", "line": self.line, "less": true}));
            }
        }
        let why = text_of(&line["why"]);
        if matches!(why, "useless" | "most" | "full") {
            let words = kit.say(&format!("refine.why.{why}"));
            m::wrapped(&p, right.min, right.width(), &words, m::SENTENCE, m::DIM, Weight::Medium, false);
            return asked;
        }
        let middle = pos2(right.center().x, right.top() + 26.0);
        m::costs_in(&p, kit, middle, right.width(), list(&line["cost"]), 1.0);
        let button =
            Rect::from_min_max(pos2(right.left(), right.bottom() - 48.0), pos2(right.right(), right.bottom() - 4.0));
        let r = m::main_button(ui, kit, button, &kit.say("refine.do"), why.is_empty());
        if r.hovered() || r.has_focus() {
            asked.then = Some(line["then"].clone());
        }
        if r.clicked() {
            asked.wish = Some(json!({"do": "refine", "line": self.line}));
        }
        asked
    }
}

/// A soft light over what lies within the ends of all rays.
fn shape(p: &egui::Painter, middle: Pos2, ends: &[Pos2]) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(middle, m::faded(m::LIT, 0.02));
    for end in ends {
        mesh.colored_vertex(*end, m::faded(m::LIT, 0.16));
    }
    let count = ends.len() as u32;
    for n in 0..count {
        mesh.add_triangle(0, 1 + n, 1 + (n + 1) % count);
    }
    p.add(Shape::mesh(mesh));
    p.add(Shape::closed_line(ends.to_vec(), Stroke::new(1.0, m::faded(m::LIT, 0.3))));
}

/// How far a point is from the line between two others.
fn near_line(at: Pos2, a: Pos2, b: Pos2) -> f32 {
    let along = b - a;
    let part = ((at - a).dot(along) / along.length_sq().max(1.0)).clamp(0.0, 1.0);
    at.distance(a + along * part)
}

/// Whose craft a machine carries: its guild, who gave it, and the master works that are in it. Returns nothing for none.
pub fn craft(ui: &mut Ui, kit: &Kit, a: &Value) {
    let guild = text_of(&a["craft"]);
    if guild.is_empty() {
        return;
    }
    ui.add_space(14.0);
    let gaps = [("guild", &*kit.words.name("guild", guild))];
    kit.text(ui, kit.words.with("guild.craft", &gaps), m::ITEM, m::BONE, Weight::Title);
    let maker = text_of(&a["maker"]);
    if !maker.is_empty() {
        kit.text(ui, kit.words.with("guild.by", &[("name", maker)]), m::SENTENCE, m::DIM, Weight::Medium);
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
        for work in list(&a["craft_works"]) {
            let (on, r) = ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
            kit.draw_icon(ui.painter(), &format!("item.{}", text_of(&work["like"])), on, Color32::WHITE);
            kit.tip(r, text_of(&work["name"]));
        }
    });
}
