//! The character: how one looks, which others see, and how strong one is now.

use crate::figure::{BEARDED, DYE, HAIR, SKIN};
use crate::kit::*;
use crate::look::*;
use crate::measured;
use crate::{Door, Next};
use egui::{pos2, vec2, Align2, Color32, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use serde_json::{json, Value};

/// Room for the name of a row, before its choices.
const NAMES: f32 = 104.0;
/// Where the head is in the bust, as parts of its picture.
const HEAD_AT: Rect = Rect { min: pos2(0.24, 0.08), max: pos2(0.80, 0.53) };

#[derive(Default)]
pub struct Character {
    look: [u8; 8],
    /// Chosen here and not yet heard back, so that a quick second choice keeps the first.
    wished: Option<[u8; 8]>,
    parts: Value,
    /// The team has won a season contest, so its players may wear gold.
    champion: bool,
}

impl Character {
    pub fn refresh(&mut self, door: &dyn Door) {
        let answer = door.ask(&json!({"ask": "character"}));
        let told = std::array::from_fn(|i| answer["look"][i].as_u64().unwrap_or(0) as u8);
        if self.wished == Some(told) {
            self.wished = None;
        }
        self.look = self.wished.unwrap_or(told);
        self.parts = door.ask(&json!({"ask": "body"}))["parts"].take();
    }

    pub fn show(&mut self, ui: &mut Ui, kit: &Kit, champion: bool) -> Next {
        self.champion = champion;
        let w = kit.window(ui, &kit.say("character.title"), vec2(1140.0, 676.0));
        let mut next = if w.closed { Next::Close } else { Next::Stay };
        let mut room = w.room;
        let whole = room.width();
        let figure = cut_left(&mut room, whole * 0.36);
        room.min.x += 24.0;
        let side = cut_right(&mut room, whole * 0.24);
        kit.look.plate(ui.painter(), "sunk", figure);
        let on = kit.look.bust.place(figure.shrink(6.0));
        crate::fine::glow(ui.painter(), on.center(), on.size() * 0.62, GOLD.gamma_multiply(0.16));
        kit.look.bust.paint(ui.painter(), on, self.look, [0; 3], 1.0);
        if let Some(look) = self.choices(ui, kit, room) {
            (self.look, self.wished) = (look, Some(look));
            next = Next::Wish(json!({"do": "look", "look": look}));
        }
        self.strengths(ui, kit, side);
        next
    }

    /// The rows of choices. Gives the whole new look when one was pressed.
    fn choices(&self, ui: &mut Ui, kit: &Kit, room: Rect) -> Option<[u8; 8]> {
        let p = ui.painter().clone();
        let at = room.min;
        kit.write(&p, at, Align2::LEFT_TOP, &kit.say("character.look"), 22.0, HEAD, Weight::Title);
        let about = p.layout(kit.say("character.about"), Weight::Regular.font(SMALL), SOFT, room.width() - 20.0);
        p.galley(at + vec2(0.0, 28.0), about, SOFT);
        let mut row =
            Row { ui, kit, p, at: pos2(at.x, at.y + 72.0), wide: room.width() - 16.0, look: self.look, chosen: None };
        row.colours("skin", 0, &SKIN);
        row.faces("face", 3, 0..5);
        row.words("build", 4, &[("character.slim", 1), ("character.usual", 0), ("character.broad", 2)]);
        row.words("head", 1, &[("character.cap", 0), ("character.bare", 1)]);
        row.faces("hair", 5, 0..5);
        row.colours("tint", 6, &HAIR);
        if BEARDED.contains(&self.look[3]) {
            row.faces("beard", 7, 0..4);
        }
        // The champion's gold, the last of the dyes, shows once a season contest was won.
        let gold = self.champion || self.look[2] as usize == DYE.len() - 1;
        row.colours("dye", 2, &DYE[..DYE.len() - usize::from(!gold)]);
        row.chosen
    }

    /// Life and armour of every part of the body.
    fn strengths(&self, ui: &mut Ui, kit: &Kit, place: Rect) {
        let room = kit.hollow(ui.painter(), place);
        let p = ui.painter().clone();
        kit.write(&p, room.min, Align2::LEFT_TOP, &kit.say("character.strengths"), 22.0, HEAD, Weight::Title);
        let mut y = room.top() + 38.0;
        for part in list(&self.parts) {
            let name = kit.say(&format!("health.part.{}", text_of(&part["id"])));
            let armour = match text_of(&part["armour"]) {
                "" => kit.say("character.no_armour"),
                item => kit.words.name("item", item),
            };
            let points = kit.words.have_of_need(num(&part["health"]), num(&part["most"]));
            kit.write(&p, pos2(room.left(), y), Align2::LEFT_TOP, &name, BODY, TEXT, Weight::Bold);
            kit.write(&p, pos2(room.right(), y), Align2::RIGHT_TOP, &points, BODY, TEXT, Weight::Medium);
            kit.write(&p, pos2(room.left(), y + 20.0), Align2::LEFT_TOP, &armour, SMALL, SOFT, Weight::Regular);
            y += 46.0;
        }
        let how = p.layout(kit.say("character.how"), Weight::Regular.font(SMALL), SOFT, room.width());
        p.galley(pos2(room.left(), y + 6.0), how, SOFT);
    }
}

/// Rows of choices under each other.
struct Row<'a> {
    ui: &'a mut Ui,
    kit: &'a Kit,
    p: egui::Painter,
    at: egui::Pos2,
    wide: f32,
    look: [u8; 8],
    chosen: Option<[u8; 8]>,
}

impl Row<'_> {
    /// Writes the name of a row and goes on below it. Gives the name and where the choices begin.
    fn begin(&mut self, name: &str, high: f32) -> (String, egui::Pos2) {
        let label = self.kit.say(&format!("character.{name}"));
        let middle = pos2(self.at.x, self.at.y + high / 2.0);
        self.kit.write(&self.p, middle, Align2::LEFT_CENTER, &label, BODY, TEXT, Weight::Bold);
        let from = pos2(self.at.x + NAMES, self.at.y);
        self.at.y += high + 12.0;
        (label, from)
    }

    fn with(&self, field: usize, choice: u8) -> [u8; 8] {
        let mut look = self.look;
        look[field] = choice;
        look
    }

    /// One square to press, with what `paint` puts there.
    fn square(&mut self, on: Rect, label: &str, field: usize, choice: u8, paint: impl Fn(&Self, Rect)) {
        let r = self.ui.interact(on, self.ui.scope_id().with((label, choice)), Sense::click());
        self.kit.speak(&r, &format!("{label} {}", choice + 1), true);
        paint(self, on);
        if self.look[field] == choice {
            let y = on.bottom() + 5.0;
            measured::chalk(self.kit, &self.p, pos2(on.left(), y), pos2(on.right(), y), measured::STROKE, 1.0);
        } else if r.hovered() {
            self.p.rect_stroke(on, 0.0, Stroke::new(1.0, TEXT), StrokeKind::Outside);
        }
        if r.clicked() {
            let mut look = self.with(field, choice);
            if field == 5 {
                look[1] = 1; // who chooses hair wants to see it
            }
            self.chosen = Some(look);
        }
    }

    fn colours(&mut self, name: &str, field: usize, colours: &[u32]) {
        let step = ((self.wide - NAMES) / colours.len().max(6) as f32).min(48.0);
        let size = step - 12.0;
        let (label, from) = self.begin(name, size);
        for (i, colour) in (0..).zip(colours) {
            let on = Rect::from_min_size(from + vec2(f32::from(i) * step, 0.0), Vec2::splat(size));
            self.square(on, &label, field, i, |row, on| {
                row.p.rect_filled(on, 0.0, rgb(*colour));
            });
        }
    }

    /// The own head with each of the choices.
    fn faces(&mut self, name: &str, field: usize, choices: std::ops::Range<u8>) {
        let step = ((self.wide - NAMES) / 5.0).min(68.0);
        let size = step - 8.0;
        let (label, from) = self.begin(name, size);
        for i in choices {
            let on = Rect::from_min_size(from + vec2(f32::from(i) * step, 0.0), Vec2::splat(size));
            self.square(on, &label, field, i, |row, on| {
                let mut look = row.with(field, i);
                look[1] = 1;
                let bust = &row.kit.look.bust;
                let whole = bust.place(Rect::from_min_size(pos2(0.0, 0.0), Vec2::splat(size / HEAD_AT.height())));
                let place = whole.translate(
                    on.min - whole.min - vec2(HEAD_AT.min.x * whole.width(), HEAD_AT.min.y * whole.height()),
                );
                row.p.rect_filled(on, 0.0, Color32::from_black_alpha(110));
                bust.paint(&row.p.with_clip_rect(on.intersect(row.p.clip_rect())), place, look, [0; 3], 1.0);
            });
        }
    }

    fn words(&mut self, name: &str, field: usize, choices: &[(&str, u8)]) {
        let step = (self.wide - NAMES) / choices.len() as f32;
        let (_, from) = self.begin(name, 32.0);
        for (n, (words, choice)) in choices.iter().enumerate() {
            let on = Rect::from_min_size(from + vec2(n as f32 * step, 0.0), vec2(step - 8.0, 32.0));
            let kind = if self.look[field] == *choice { Kind::Chosen } else { Kind::Plain };
            if self.kit.button_at(self.ui, on, &self.kit.say(words), kind, true).clicked() {
                self.chosen = Some(self.with(field, *choice));
            }
        }
    }
}
